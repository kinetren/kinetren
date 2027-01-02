//! One scheduler for the program's background work (one-scheduler, the engine audit of 2026-11-08 §2b).
//!
//! Before it every service had a thread of its own with its own queue discipline and its own timer:
//! nothing knew what ran, nothing paused it while playing, nothing cancelled it by one rule. Here:
//!
//! - **Classes** in a fixed priority order ([`Class`]); a free worker always takes the highest
//!   runnable class first. The order is general, never tuned to a machine.
//! - **Lanes**: a producer (the thumbnail service, the poster service, Ctrl+S, …) posts to its own
//!   [`Lane`]; a lane runs ONE job at a time, in its own FIFO order, so a service keeps the
//!   serialization its thread gave it. A lane either takes one-shot jobs ([`Lane::post`]) or runs a
//!   pump ([`Lane::service`] + [`Lane::kick`]): the service's own queue drained by one function
//!   that is scheduled again while it says [`Pump::More`].
//! - **A small fixed pool**, sized at run time from this machine's cores ([`workers`]); the
//!   pausable and offline classes may hold all but one worker, so a person's answer (a save, a
//!   media open) never waits behind background work.
//! - **Pause votes** ([`Vote`]): while any vote is up the pausable classes ([`Class::pausable`])
//!   start nothing, and a running job's [`Ctx::checkpoint`] waits on a condvar — the owner's "Yes"
//!   (kkt-26.11.08 H15): thumbnails, analysis and the index pause while playing.
//! - **Cancellation tokens** ([`Token`]): a lane's own token (closed with its owner) and a job's.
//! - **Events, never timers**: a worker parks on a condvar until a post, a resume or an exit; a
//!   checkpoint waits the same way. Nothing here ever wakes on a clock.
//! - **Counted and traced**: every post, run, cancel, pause and resume is a `trace` record
//!   (`Ev::SchedQueue`/`SchedRun`/`SchedCancel`/`SchedPause`) and a per-class counter
//!   ([`stats`]); a job's records carry it as their cause.
//!
//! Decoder owners stay dedicated threads (invariant 5): a lane's job may open a short-lived source
//! of its own, and it drops it before the job returns, so a source never outlives the one thread
//! that runs the job.

use std::collections::VecDeque;
use std::panic::AssertUnwindSafe;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, OnceLock};
use std::time::{Duration, Instant};

use crate::trace::{self, Ev};
use crate::work::{self, Work};

/// A job's class, in priority order (the lower number runs first).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(u8)]
pub enum Class {
    /// Audible or visible now: what playback needs at this moment.
    Now = 0,
    /// The answer to a person's gesture: a save, a media open, a decoder released.
    Answer = 1,
    /// Near work: the look-ahead, the loop's next lap.
    Near = 2,
    /// Visible background: thumbnails on screen, effect cells of an open picker, reel strips.
    Visible = 3,
    /// Background: posters, analysis, the index, the media watch.
    Background = 4,
    /// Offline: an export.
    Offline = 5,
}

impl Class {
    pub const ALL: [Class; 6] =
        [Class::Now, Class::Answer, Class::Near, Class::Visible, Class::Background, Class::Offline];

    pub const fn name(self) -> &'static str {
        match self {
            Class::Now => "now",
            Class::Answer => "answer",
            Class::Near => "near",
            Class::Visible => "visible",
            Class::Background => "background",
            Class::Offline => "offline",
        }
    }

    /// Paused while a [`Vote`] is up (playing, an export).
    pub const fn pausable(self) -> bool {
        matches!(self, Class::Visible | Class::Background)
    }

    /// Held to all workers but one: the person's answer always finds a worker. Of the normal pool only (`offline`): the
    /// pausable classes run on the lowered pool (background-during-play D2).
    const fn capped(self) -> bool {
        matches!(self, Class::Visible | Class::Background | Class::Offline)
    }
}

/// Why the pausable classes pause (`Vote` reasons, the `SchedPause.a` mask).
pub mod why {
    /// A player is playing. Said (the trace, the bar, Diagnostics), and it pauses NOTHING since background-during-play
    /// D1 (the owner's 2026-12-06 rule: caches fill during play, "otherwise it will never build the cache in a
    /// region loop at all"): the play's pressure does, [`PRESSED`].
    pub const PLAYING: u32 = 1;
    /// An export is running.
    pub const EXPORT: u32 = 2;
    /// A test holds them.
    pub const HELD: u32 = 4;
    /// The program closes (found-defects 1150): only the `Visible` class pauses. The close pauses the player, and with the
    /// playing vote down the work it had paused (reel strips, effect cells, thumbnails) started inside the bounded exit and
    /// took the device the close's poster renders on; the poster's lane (`Background`) runs on.
    pub const CLOSING: u32 = 8;
    /// A play is short of time (background-during-play D1): its ring starved, a preview frame was skipped or an audio
    /// pass took most of its time. The player raises it on a sign and holds it a second after the last; it pauses the
    /// `visible` and `background` classes as the playing vote did.
    pub const PRESSED: u32 = 16;
    pub(super) const ALL: [u32; 5] = [PLAYING, EXPORT, HELD, CLOSING, PRESSED];

    /// The reasons that pause `class` (`CLOSING` pauses only `Visible`; `PLAYING` pauses nothing).
    pub const fn pausing(class: super::Class) -> u32 {
        match class {
            super::Class::Visible => PRESSED | EXPORT | HELD | CLOSING,
            super::Class::Background => PRESSED | EXPORT | HELD,
            _ => 0,
        }
    }
}

/// Whether `class` is paused under the `why` mask `mask`.
pub fn paused_under(class: Class, mask: u32) -> bool {
    let mut pausing = why::pausing(class);
    // the measurement's case A (background-during-play D5): a play pauses the background again, as before the change
    if pausing != 0 && play_pauses_for_measure() {
        pausing |= why::PLAYING;
    }
    mask & pausing != 0
}

/// `KT_BG_DURING_PLAY=0`, read once: background-during-play D5's measurement switch (the `KT_FULL_PAINT` precedent), not a
/// setting — case A of the measurement, where a play holds the pausable classes as one-scheduler did.
fn play_pauses_for_measure() -> bool {
    static OFF: OnceLock<bool> = OnceLock::new();
    *OFF.get_or_init(|| std::env::var("KT_BG_DURING_PLAY").as_deref() == Ok("0"))
}

/// Whether `class` is paused now.
pub fn class_paused(class: Class) -> bool {
    paused_under(class, paused())
}

/// Why a job was cancelled (`SchedCancel.aux`).
pub mod why_cancel {
    /// The lane's owner closed it (a service dropped with its project).
    pub const CLOSED: u32 = 1;
    /// Not a cancel: a lowered worker took a play-path lock (background-during-play D2, t4535), `a` the lock's name.
    pub const LOW_PLAY_LOCK: u32 = 9;
    /// A newer job replaced it.
    pub const SUPERSEDED: u32 = 2;
    /// Its token was cancelled by whoever posted it.
    pub const ASKED: u32 = 3;
}

/// What a run ended in (`SchedRun.c`).
pub mod outcome {
    pub const DONE: u64 = 0;
    /// A pump that has more: scheduled again (after higher classes, and after a pause).
    pub const MORE: u64 = 1;
    /// Its token was cancelled; it was dropped unrun.
    pub const CANCELLED: u64 = 2;
    /// It panicked; the worker lives on.
    pub const PANICKED: u64 = 3;
}

/// How many runs in a row a panicking pump gets without a kick.
const PANICS: u32 = 8;

/// What a pump says when it returns.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pump {
    /// Its queue is empty: it runs again only on [`Lane::kick`].
    Idle,
    /// It has more (or it yielded to a pause): scheduled again at once.
    More,
}

/// A cancellation token. Clones share it.
#[derive(Clone, Default, Debug)]
pub struct Token(Arc<AtomicU32>);

impl Token {
    pub fn new() -> Token {
        Token::default()
    }

    /// Cancel with a [`why_cancel`] reason. Wakes a job waiting at a checkpoint.
    pub fn cancel(&self, why: u32) {
        if self.0.compare_exchange(0, why.max(1), Ordering::AcqRel, Ordering::Acquire).is_ok() {
            let s = sched();
            let _g = s.lock();
            s.gate.notify_all();
        }
    }

    pub fn is_cancelled(&self) -> bool {
        self.0.load(Ordering::Acquire) != 0
    }

    /// The reason, 0 when live.
    pub fn reason(&self) -> u32 {
        self.0.load(Ordering::Acquire)
    }
}

static FRAME_PERIOD_NS: AtomicU64 = AtomicU64::new(40_000_000);

/// The preview's frame period (gpu-arbiter D3): the player sets it from its project's frame rate;
/// a GPU ring holds at most half of it in front of the display.
pub fn set_frame_period_ns(ns: u64) {
    FRAME_PERIOD_NS.store(ns.max(1_000_000), Ordering::Relaxed);
}

/// See [`set_frame_period_ns`]; 40 ms (25 fps) until a player says otherwise.
pub fn frame_period_ns() -> u64 {
    FRAME_PERIOD_NS.load(Ordering::Relaxed)
}

thread_local! {
    static CLASS: std::cell::Cell<Option<Class>> = const { std::cell::Cell::new(None) };
}

/// The class the work of this thread runs as (gpu-arbiter, D5): what a device's ring admits its
/// submissions by. A scheduler job runs as its lane's class; the compose thread, the prefetch thread
/// and an export set theirs. An untagged thread is [`Class::Background`]: an unknown long job must
/// not pass the frame on screen.
pub fn current_class() -> Class {
    CLASS.with(|c| c.get()).unwrap_or(Class::Background)
}

/// Run as `class` until the guard drops (the previous class comes back).
#[must_use = "the class holds while the guard lives"]
pub fn with_class(class: Class) -> ClassGuard {
    ClassGuard(CLASS.with(|c| c.replace(Some(class))))
}

/// See [`with_class`].
pub struct ClassGuard(Option<Class>);

impl Drop for ClassGuard {
    fn drop(&mut self) {
        CLASS.with(|c| c.set(self.0));
    }
}

/// What a running job sees.
#[derive(Clone)]
pub struct Ctx {
    id: u64,
    class: Class,
    lane: Token,
    job: Token,
    /// Its lane's checkpoint count ([`Lane::checkpoints`]).
    checks: Arc<AtomicU64>,
}

impl Ctx {
    /// The job's id (its records carry it as their cause).
    pub fn id(&self) -> u64 {
        self.id
    }

    pub fn class(&self) -> Class {
        self.class
    }

    /// Its lane was closed or its own token cancelled.
    pub fn cancelled(&self) -> bool {
        self.lane.is_cancelled() || self.job.is_cancelled()
    }

    /// [`Ctx::cancelled`] as a check another layer asks (a stream history's stop, close-while-busy).
    pub fn cancel_check(&self) -> impl Fn() -> bool + Send + 'static {
        let (lane, job) = (self.lane.clone(), self.job.clone());
        move || lane.is_cancelled() || job.is_cancelled()
    }

    /// Its class is paused now: a pump returns [`Pump::More`] at its next item.
    pub fn paused(&self) -> bool {
        paused_under(self.class, sched().paused.load(Ordering::Acquire))
    }

    /// "Is it time to stop?" — and while its class is paused, WAITS (a condvar, no clock) until
    /// it resumes or the job is cancelled. `true` = stop.
    pub fn checkpoint(&self) -> bool {
        // the stretch of work since the last checkpoint, for the bound a pause waits at most (2.3, t4538)
        note_stretch(self.class);
        self.checks.fetch_add(1, Ordering::Relaxed);
        let r = self.checkpoint_inner();
        LAST_CHECK.with(|l| l.set(Some(Instant::now())));
        r
    }

    fn checkpoint_inner(&self) -> bool {
        if self.cancelled() {
            return true;
        }
        if !self.paused() {
            return false;
        }
        let s = sched();
        let mut g = s.lock();
        while self.paused() && !self.cancelled() {
            g = s.gate.wait(g).unwrap_or_else(|e| e.into_inner());
        }
        drop(g);
        self.cancelled()
    }

    /// A token that is cancelled when either this job's or its lane's is (for a body that keeps
    /// its own flag, such as a `BgCtl`).
    pub fn tokens(&self) -> (Token, Token) {
        (self.lane.clone(), self.job.clone())
    }
}

thread_local! {
    /// The job this worker runs now: deep code with no `Ctx` (a decoder's packet loop, a render's passes) reaches its
    /// checkpoint through [`checkpoint_here`].
    static CURRENT: std::cell::RefCell<Option<Ctx>> = const { std::cell::RefCell::new(None) };
}

thread_local! {
    /// This thread is a worker of the lowered pool (background-during-play D2).
    static IN_LOW: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// The play-path locks a lowered pool's worker took, `"<lock> by <thread>"` (t4535 reads them).
static LOW_PLAY_LOCKS: Mutex<Vec<String>> = Mutex::new(Vec::new());

/// Whether this thread is a worker of the lowered pool.
pub fn in_lowered_pool() -> bool {
    IN_LOW.with(|l| l.get())
}

/// A lock the play's path takes (the preview's or the window's device: its engine, its GL gate, its frame state) is
/// being taken by this thread. The rule against inversion (background-during-play D2, found-defects 1165's class): a
/// lowered worker SHALL NOT hold one, or the render waits behind a thread the system runs last; it goes through an
/// aside or the arbiter. A taking by a lowered worker is recorded and traced, and t4535 requires none.
pub fn note_play_lock(what: &str) {
    if in_lowered_pool() {
        let who = std::thread::current().name().unwrap_or("?").to_string();
        trace::ev(Ev::SchedCancel).aux(why_cancel::LOW_PLAY_LOCK).a(trace::name(what) as u64).emit();
        LOW_PLAY_LOCKS.lock().unwrap_or_else(|e| e.into_inner()).push(format!("{what} by {who}"));
    }
}

/// The play-path locks lowered workers took so far.
pub fn play_locks_taken_lowered() -> Vec<String> {
    LOW_PLAY_LOCKS.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

/// The longest stretch between two checkpoints of a job so far, in µs, by class (background-during-play 2.3): the bound
/// a pressure vote waits at most before a running job of the class stops (t4538 reads it).
static LONGEST_STRETCH_US: [AtomicU64; 6] = [const { AtomicU64::new(0) }; 6];

thread_local! {
    /// When this worker's job last reached a checkpoint (or began).
    static LAST_CHECK: std::cell::Cell<Option<Instant>> = const { std::cell::Cell::new(None) };
}

/// A checkpoint of the job this thread runs, if it runs one (background-during-play D1, 2.3): a pausable class waits here
/// while it is paused, and `true` says the job was cancelled. Deep code calls it between its steps — a decoder between
/// packets, a render between passes, an analysis between blocks, a strip or a copy between frames — so a pressure vote
/// stops a long job within about 50 ms of its own work, not at its end (found-defects 1183: a poster ran 43 s and a
/// thumbnail 16 s with no checkpoint inside). Outside a job it costs a thread-local read.
pub fn checkpoint_here() -> bool {
    CURRENT.with(|c| match c.borrow().as_ref() {
        Some(ctx) => ctx.checkpoint(),
        None => false,
    })
}

fn note_stretch(class: Class) {
    LAST_CHECK.with(|l| {
        if let Some(t) = l.get() {
            LONGEST_STRETCH_US[class as usize].fetch_max(t.elapsed().as_micros() as u64, Ordering::Relaxed);
        }
    });
}

/// The longest stretch between two checkpoints of a job of `class` so far, and a reset (t4538).
pub fn longest_stretch(class: Class) -> Duration {
    Duration::from_micros(LONGEST_STRETCH_US[class as usize].load(Ordering::Relaxed))
}

#[doc(hidden)]
pub fn reset_longest_stretch_for_tests() {
    LONGEST_STRETCH_US.iter().for_each(|a| a.store(0, Ordering::Relaxed));
}

type OnceFn = Box<dyn FnOnce(&Ctx) + Send>;
type PumpFn = Arc<dyn Fn(&Ctx) -> Pump + Send + Sync>;

struct Queued {
    id: u64,
    f: OnceFn,
    token: Token,
    at: Instant,
    key: u64,
}

#[derive(Default)]
struct LaneSt {
    once: VecDeque<Queued>,
    pump: Option<PumpFn>,
    pump_due: bool,
    pump_at: Option<Instant>,
    pump_id: u64,
    /// The pump's runs that panicked one after another.
    panics: u32,
    running: bool,
    in_ready: bool,
    closed: bool,
}

impl LaneSt {
    fn has_work(&self) -> bool {
        !self.closed && (!self.once.is_empty() || (self.pump_due && self.pump.is_some()))
    }
}

/// A producer's place in the scheduler: one job at a time, FIFO. Closed when its [`LaneRef`]
/// drops.
pub struct Lane {
    name: &'static str,
    class: Class,
    token: Token,
    st: Mutex<LaneSt>,
    idle: Condvar,
    /// The checkpoints its jobs reached so far: a lane's own, so a test counts its job's and not a neighbour's of the
    /// same class (a count per class grew with every test of the process, found-defects 1022's class).
    checks: Arc<AtomicU64>,
}

/// The owner's handle of a lane: dropping it closes the lane (its queued jobs are cancelled, its
/// pump never runs again, a running job sees `Ctx::cancelled`).
pub struct LaneRef(Arc<Lane>);

impl std::ops::Deref for LaneRef {
    type Target = Lane;
    fn deref(&self) -> &Lane {
        &self.0
    }
}

impl Drop for LaneRef {
    fn drop(&mut self) {
        self.0.close();
    }
}

impl LaneRef {
    fn me(&self) -> Arc<Lane> {
        self.0.clone()
    }

    /// Post a one-shot job. Returns its id (0 when the lane is closed).
    pub fn post(&self, f: impl FnOnce(&Ctx) + Send + 'static) -> u64 {
        self.post_keyed(0, Token::new(), f)
    }

    /// Post a job with its own token; a nonzero `key` REPLACES a queued job of the same key (the
    /// older one is cancelled as superseded: a series of Ctrl+S writes the last).
    pub fn post_keyed(&self, key: u64, token: Token, f: impl FnOnce(&Ctx) + Send + 'static) -> u64 {
        let id = trace::next_id();
        let mut st = self.0.st();
        if st.closed {
            return 0;
        }
        if key != 0 {
            let lane = self.0.name;
            st.once.retain(|q| {
                let keep = q.key != key;
                if !keep {
                    cancelled(q.id, lane, self.0.class, why_cancel::SUPERSEDED);
                }
                keep
            });
        }
        st.once.push_back(Queued { id, f: Box::new(f), token, at: Instant::now(), key });
        queued(id, self.0.name, self.0.class);
        let push = !st.running && !st.in_ready;
        if push {
            st.in_ready = true;
        }
        drop(st);
        if push {
            sched().ready(self.me());
        }
        id
    }

    /// Schedule the pump (a service lane). Coalesced: a kick while one is due adds nothing, a kick
    /// while it runs runs it once more after.
    pub fn kick(&self) {
        let mut st = self.0.st();
        if st.closed || st.pump.is_none() || st.pump_due {
            return;
        }
        st.pump_due = true;
        st.pump_at = Some(Instant::now());
        st.pump_id = trace::next_id();
        queued(st.pump_id, self.0.name, self.0.class);
        let push = !st.running && !st.in_ready;
        if push {
            st.in_ready = true;
        }
        drop(st);
        if push {
            sched().ready(self.me());
        }
    }

}

impl Lane {
    /// A lane of one-shot jobs.
    pub fn open(name: &'static str, class: Class) -> LaneRef {
        LaneRef(Arc::new(Lane {
            name,
            class,
            token: Token::new(),
            st: Mutex::new(LaneSt::default()),
            idle: Condvar::new(),
            checks: Arc::new(AtomicU64::new(0)),
        }))
    }

    /// A service lane: `pump` drains the service's own queue; [`Lane::kick`] schedules it.
    pub fn service(name: &'static str, class: Class, pump: impl Fn(&Ctx) -> Pump + Send + Sync + 'static) -> LaneRef {
        let l = Lane::open(name, class);
        l.st().pump = Some(Arc::new(pump));
        l
    }

    /// The checkpoints this lane's jobs reached so far (t4538b, t4538c).
    pub fn checkpoints(&self) -> u64 {
        self.checks.load(Ordering::Relaxed)
    }

    pub fn name(&self) -> &'static str {
        self.name
    }

    pub fn class(&self) -> Class {
        self.class
    }

    fn st(&self) -> MutexGuard<'_, LaneSt> {
        self.st.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Cancel every queued one-shot job (a running one sees its token only if the poster cancels
    /// it).
    pub fn cancel_queued(&self, why: u32) {
        let mut st = self.st();
        for q in st.once.drain(..) {
            cancelled(q.id, self.name, self.class, why);
        }
        if st.pump_due {
            st.pump_due = false;
            cancelled(st.pump_id, self.name, self.class, why);
        }
        drop(st);
        self.idle.notify_all();
    }

    /// Close: the token is cancelled, queued jobs are dropped, the pump is released.
    pub fn close(&self) {
        self.token.cancel(why_cancel::CLOSED);
        let pump = {
            let mut st = self.st();
            st.closed = true;
            st.pump.take()
        };
        drop(pump);
        self.cancel_queued(why_cancel::CLOSED);
    }

    /// Wait until the lane is idle, with no bound: an owner's drop waiting for its running job (a
    /// frame on the device must end before the process does).
    pub fn wait_until_idle(&self) {
        let mut st = self.st();
        while st.running || !st.once.is_empty() || (st.pump_due && st.pump.is_some() && !st.closed) {
            st = self.idle.wait(st).unwrap_or_else(|e| e.into_inner());
        }
    }

    /// Nothing queued, due or running.
    pub fn is_idle(&self) -> bool {
        let st = self.st();
        !st.running && st.once.is_empty() && !(st.pump_due && st.pump.is_some())
    }

    /// Wait until the lane is idle, at most until `deadline`. `false` on the deadline. For an exit
    /// and for tests; never on the UI thread's frame path.
    pub fn wait_idle(&self, deadline: Instant) -> bool {
        let mut st = self.st();
        loop {
            if !st.running && st.once.is_empty() && !(st.pump_due && st.pump.is_some() && !st.closed) {
                return true;
            }
            let now = Instant::now();
            if now >= deadline {
                return false;
            }
            st = self.idle.wait_timeout(st, deadline - now).unwrap_or_else(|e| e.into_inner()).0;
        }
    }
}

fn queued(id: u64, lane: &'static str, class: Class) {
    let s = sched();
    s.counts[class as usize][0].fetch_add(1, Ordering::Relaxed);
    trace::ev(Ev::SchedQueue).id(id).aux(class as u32).a(trace::name(lane) as u64).emit();
}

fn cancelled(id: u64, lane: &'static str, class: Class, why: u32) {
    let s = sched();
    s.counts[class as usize][3].fetch_add(1, Ordering::Relaxed);
    trace::ev(Ev::SchedCancel).id(id).aux(why).a(trace::name(lane) as u64).emit();
}

// ---- the pool -------------------------------------------------------------------------------------

struct St {
    ready: [VecDeque<Arc<Lane>>; 6],
    capped_running: usize,
    running: usize,
    votes: [u32; why::ALL.len()],
    spawned: bool,
}

struct Sched {
    st: Mutex<St>,
    /// The normal pool's workers wait here for runnable work.
    work: Condvar,
    /// The lowered pool's workers wait here (background-during-play D2): the pausable classes run there.
    work_low: Condvar,
    /// Checkpoints wait here for a resume or a cancel.
    gate: Condvar,
    /// The `why` mask of the votes up now.
    paused: AtomicU32,
    workers: usize,
    /// The lowered pool's size ([`low_workers`]).
    low: usize,
    /// Per class: queued, started, done, cancelled.
    counts: [[AtomicU64; 4]; 6],
    /// The ready queue as an actor (rest-is-said, the review's finding 1): working while a runnable lane waits for a
    /// worker, said under `st`, so a post no worker has taken yet is not rest.
    queue: crate::rest::Actor,
}

fn sched() -> &'static Sched {
    static S: OnceLock<Sched> = OnceLock::new();
    S.get_or_init(|| Sched {
        st: Mutex::new(St {
            ready: Default::default(),
            capped_running: 0,
            running: 0,
            votes: [0; why::ALL.len()],
            spawned: false,
        }),
        work: Condvar::new(),
        work_low: Condvar::new(),
        gate: Condvar::new(),
        paused: AtomicU32::new(0),
        workers: workers(),
        low: low_workers(),
        counts: std::array::from_fn(|_| std::array::from_fn(|_| AtomicU64::new(0))),
        queue: crate::rest::Actor::new("sched-queue"),
    })
}

/// The pool's size, from this machine's cores at run time: a quarter of them, at least three (one
/// is always kept for the person's answers, and two background lanes may run side by side), at
/// most six (the background work is decode- and device-bound; more threads only wait).
/// Start the pool now, on the calling thread's priority (deadline-thread-priority, the review of 73b25c86, B2): a new
/// thread inherits its creator's nice, so a pool started lazily by a lowered thread's first post would run every class,
/// the person's answers too, lowered for the process's life. The hosts call it at their start; without it the first post
/// starts the pool as before.
pub fn start() {
    let s = sched();
    let mut st = s.lock();
    s.spawn_once(&mut st);
}

pub fn workers() -> usize {
    let cores = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4);
    (cores / 4).clamp(3, 6)
}

/// The lowered pool's size (background-during-play D2): a quarter of the cores, one to three. Its workers lower their
/// CPU and I/O priority first (`prio::Want::Pool`) and run the pausable classes (`visible`, `background`) only, so a
/// thumbnail, an index or an analysis loses to the play under contention and costs nothing at rest; the normal pool
/// keeps `now`, `answer`, `near` and `offline`, so the person's answers always find a worker of their own.
pub fn low_workers() -> usize {
    let cores = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4);
    (cores / 4).clamp(1, 3)
}

impl Sched {
    fn lock(&self) -> MutexGuard<'_, St> {
        self.st.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// The pool's threads, once (under `st`).
    fn spawn_once(&'static self, st: &mut St) {
        if !st.spawned {
            st.spawned = true;
            for i in 0..self.workers {
                let _ = std::thread::Builder::new().name(format!("sched-{i}")).spawn(move || self.worker(i, false));
            }
            // the lowered pool's workers are leaves: each lowers itself first, and a lowered thread creates no thread
            // (it would inherit the nice and could not raise it back, deadline-thread-priority)
            for i in 0..self.low {
                let _ = std::thread::Builder::new().name(format!("sched-low-{i}")).spawn(move || {
                    IN_LOW.with(|l| l.set(true));
                    let _ = crate::prio::ask(crate::prio::Want::Pool);
                    self.worker(i, true)
                });
            }
        }
    }

    fn ready(&'static self, lane: Arc<Lane>) {
        let mut st = self.lock();
        self.spawn_once(&mut st);
        let low = lane.class.pausable();
        st.ready[lane.class as usize].push_back(lane);
        self.queue.working("a lane ready");
        drop(st);
        self.pool(low).notify_one();
    }

    /// The condvar of the normal pool (`false`) or the lowered one (`true`).
    fn pool(&self, low: bool) -> &Condvar {
        if low { &self.work_low } else { &self.work }
    }

    /// The highest runnable lane of this worker's pool, under the lock: the lowered pool takes the pausable classes,
    /// the normal one the rest (background-during-play D2).
    fn pick(&self, st: &mut St, low: bool) -> Option<Arc<Lane>> {
        let mask = self.paused.load(Ordering::Acquire);
        for c in Class::ALL {
            if c.pausable() != low || paused_under(c, mask) {
                continue;
            }
            // the cap keeps one normal worker for the person's answers; the lowered pool has none of them to keep
            if !low && c.capped() && st.capped_running + 1 >= self.workers {
                continue;
            }
            if let Some(l) = st.ready[c as usize].pop_front() {
                if c.capped() && !low {
                    st.capped_running += 1;
                }
                st.running += 1;
                return Some(l);
            }
        }
        None
    }

    fn worker(&'static self, i: usize, low: bool) {
        let me = if low { crate::rest::Actor::new(&format!("sched-low-{i}")) } else { crate::rest::Actor::new(&format!("sched-{i}")) };
        loop {
            let lane = {
                let mut st = self.lock();
                loop {
                    if let Some(l) = self.pick(&mut st, low) {
                        me.working("a job");
                        break l;
                    }
                    // nothing runnable: the queue holds nothing a worker can take (a paused class waits for its
                    // resume, which notifies), and this worker parks after the counters of the job before, under
                    // the lock a post takes
                    self.queue.quiet();
                    st = me.park_wait(self.pool(low), st);
                }
            };
            self.run(&lane);
            let again = {
                let mut ls = lane.st();
                ls.running = false;
                let again = ls.has_work();
                ls.in_ready = again;
                again
            };
            lane.idle.notify_all();
            let mut st = self.lock();
            st.running -= 1;
            if lane.class.capped() && !lane.class.pausable() {
                st.capped_running -= 1;
            }
            if again {
                st.ready[lane.class as usize].push_back(lane);
                self.queue.working("a lane ready");
            }
            drop(st);
            // a capped slot came free, or the lane has more: another worker of this pool may take it
            self.pool(low).notify_one();
        }
    }

    /// One unit of a lane: its oldest one-shot job, else its pump.
    fn run(&self, lane: &Arc<Lane>) {
        enum Unit {
            Once(Queued),
            Pump(PumpFn, u64, Instant),
        }
        let unit = {
            let mut ls = lane.st();
            ls.running = true;
            if ls.closed {
                None
            } else if let Some(q) = ls.once.pop_front() {
                Some(Unit::Once(q))
            } else if ls.pump_due && let Some(p) = ls.pump.clone() {
                ls.pump_due = false;
                Some(Unit::Pump(p, ls.pump_id, ls.pump_at.take().unwrap_or_else(Instant::now)))
            } else {
                None
            }
        };
        let Some(unit) = unit else { return };
        let (id, at, job) = match &unit {
            Unit::Once(q) => (q.id, q.at, q.token.clone()),
            Unit::Pump(_, id, at) => (*id, *at, Token::new()),
        };
        let is_pump = matches!(unit, Unit::Pump(..));
        let counts = &self.counts[lane.class as usize];
        if job.is_cancelled() || lane.token.is_cancelled() {
            counts[3].fetch_add(1, Ordering::Relaxed);
            let why = if job.is_cancelled() { job.reason() } else { why_cancel::CLOSED };
            trace::ev(Ev::SchedCancel).id(id).aux(why).a(trace::name(lane.name) as u64).emit();
            return;
        }
        counts[1].fetch_add(1, Ordering::Relaxed);
        work::bump(Work::SchedJob);
        let ctx = Ctx { id, class: lane.class, lane: lane.token.clone(), job, checks: lane.checks.clone() };
        // the job is this thread's current one for its deep checkpoints (2.3), cleared when it ends
        struct Current;
        impl Drop for Current {
            fn drop(&mut self) {
                CURRENT.with(|c| *c.borrow_mut() = None);
                LAST_CHECK.with(|l| l.set(None));
            }
        }
        CURRENT.with(|c| *c.borrow_mut() = Some(ctx.clone()));
        LAST_CHECK.with(|l| l.set(Some(Instant::now())));
        let _current = Current;
        let mut span = trace::span(Ev::SchedRun);
        span.id(id)
            .aux(lane.class as u32)
            .a(trace::name(lane.name) as u64)
            .b(at.elapsed().as_micros() as u64);
        let _cause = trace::with_cause(id);
        // the GPU and compute work the job submits is admitted as its lane's class (gpu-arbiter)
        let _class = with_class(lane.class);
        let res = std::panic::catch_unwind(AssertUnwindSafe(|| match unit {
            Unit::Once(q) => {
                (q.f)(&ctx);
                Pump::Idle
            }
            Unit::Pump(p, _, _) => p(&ctx),
        }));
        let again = |ls: &mut LaneSt| {
            if !ls.closed && !ls.pump_due {
                ls.pump_due = true;
                ls.pump_at = Some(Instant::now());
                ls.pump_id = trace::next_id();
            }
        };
        let out = match res {
            Ok(got) => {
                let mut ls = lane.st();
                ls.panics = if is_pump { 0 } else { ls.panics };
                match got {
                    Pump::More => {
                        again(&mut ls);
                        outcome::MORE
                    }
                    Pump::Idle => outcome::DONE,
                }
            }
            Err(_) => {
                // one item's panic is not the end of the queue behind it (found-defects 843); a pump that
                // takes nothing before it panics stops after PANICS and waits for its next kick
                let mut ls = lane.st();
                if is_pump {
                    ls.panics += 1;
                    if ls.panics <= PANICS {
                        again(&mut ls);
                    } else {
                        ls.panics = 0;
                    }
                }
                outcome::PANICKED
            }
        };
        span.c(out);
        counts[2].fetch_add(1, Ordering::Relaxed);
    }

    fn vote(&'static self, why: u32, up: bool) {
        let Some(i) = why::ALL.iter().position(|w| *w == why) else { return };
        let mut st = self.lock();
        if up {
            st.votes[i] += 1;
        } else {
            st.votes[i] = st.votes[i].saturating_sub(1);
        }
        let mask = why::ALL.iter().zip(st.votes).filter(|(_, n)| *n > 0).fold(0, |m, (w, _)| m | w);
        let was = self.paused.swap(mask, Ordering::AcqRel);
        // a class that the new mask frees is a resume for it (CLOSING keeps `Visible` paused while `Background` resumes)
        let freed = Class::ALL.iter().any(|c| paused_under(*c, was) && !paused_under(*c, mask));
        // every change of the mask is said, not only the edge to and from nothing: a close while playing goes
        // PLAYING → PLAYING|CLOSING → CLOSING, and the trace must show Background resuming (spec-engine's reading, M1)
        if was != mask {
            let waiting: usize = Class::ALL
                .iter()
                .filter(|c| c.pausable())
                .map(|c| st.ready[*c as usize].len())
                .sum();
            trace::ev(Ev::SchedPause).aux((mask != 0) as u32).a(mask as u64).b(waiting as u64).emit();
        }
        // a resume makes the waiting lanes runnable before any worker has woken to take them
        if freed && st.ready.iter().any(|r| !r.is_empty()) {
            self.queue.working("a resume");
        }
        drop(st);
        if freed {
            self.work.notify_all();
            self.work_low.notify_all();
            self.gate.notify_all();
        }
        if was & !mask != 0 {
            let hear: Vec<_> = downs().iter().filter(|d| d.why & was & !mask != 0).map(|d| d.f.clone()).collect();
            hear.iter().for_each(|f| f());
        }
    }
}

struct Down {
    id: u64,
    why: u32,
    f: Arc<dyn Fn() + Send + Sync>,
}

fn downs() -> MutexGuard<'static, Vec<Down>> {
    static DOWNS: Mutex<Vec<Down>> = Mutex::new(Vec::new());
    DOWNS.lock().unwrap_or_else(|e| e.into_inner())
}

/// `f` is called whenever the last vote of `why` goes down, until the guard is dropped: a thread of its
/// own that looks at [`paused`] and parks on its own condition has no other way to hear it (the jobs of
/// the scheduler do by [`wait_gate`]). `f` notifies and returns: it runs on the voter's thread.
pub fn when_down(why: u32, f: impl Fn() + Send + Sync + 'static) -> WhenDown {
    static IDS: AtomicU64 = AtomicU64::new(0);
    let id = IDS.fetch_add(1, Ordering::Relaxed);
    downs().push(Down { id, why, f: Arc::new(f) });
    WhenDown(id)
}

/// The registration of [`when_down`].
pub struct WhenDown(u64);

impl Drop for WhenDown {
    fn drop(&mut self) {
        downs().retain(|d| d.id != self.0);
    }
}

/// A pause vote: while it is up the pausable classes start nothing and their checkpoints wait.
/// Dropping it takes it down, so a player or an export that dies never leaves the pause behind.
pub struct Vote {
    why: u32,
    up: AtomicBool,
}

impl Vote {
    pub fn new(why: u32) -> Vote {
        Vote { why, up: AtomicBool::new(false) }
    }

    /// Up or down; a repeat is nothing.
    pub fn set(&self, up: bool) {
        if self.up.swap(up, Ordering::AcqRel) != up {
            sched().vote(self.why, up);
        }
    }

    pub fn is_up(&self) -> bool {
        self.up.load(Ordering::Acquire)
    }
}

impl Drop for Vote {
    fn drop(&mut self) {
        self.set(false);
    }
}

/// Wait on the scheduler's gate (a condvar, no clock) while `still()` holds. The gate is notified by
/// every resume, every token cancel and [`notify_gate`]: a holder whose own condition is a flag
/// calls `notify_gate` when it changes the flag.
pub fn wait_gate(still: impl Fn() -> bool) {
    let s = sched();
    let mut g = s.lock();
    while still() {
        g = s.gate.wait(g).unwrap_or_else(|e| e.into_inner());
    }
}

/// Wake every [`wait_gate`] to look at its condition again.
pub fn notify_gate() {
    let s = sched();
    let _g = s.lock();
    s.gate.notify_all();
}

/// The `why` mask of the votes up now (0 = nothing paused).
pub fn paused() -> u32 {
    sched().paused.load(Ordering::Acquire)
}

/// One class's counters.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ClassStats {
    pub queued: u64,
    pub started: u64,
    pub done: u64,
    pub cancelled: u64,
}

/// What the scheduler did, per class (in [`Class::ALL`] order), and what runs now.
#[derive(Clone, Copy, Debug, Default)]
pub struct Stats {
    pub classes: [ClassStats; 6],
    pub running: usize,
    pub waiting: usize,
    pub paused: u32,
}

pub fn stats() -> Stats {
    let s = sched();
    let st = s.lock();
    let classes = std::array::from_fn(|i| {
        let c = &s.counts[i];
        ClassStats {
            queued: c[0].load(Ordering::Relaxed),
            started: c[1].load(Ordering::Relaxed),
            done: c[2].load(Ordering::Relaxed),
            cancelled: c[3].load(Ordering::Relaxed),
        }
    });
    Stats {
        classes,
        running: st.running,
        waiting: st.ready.iter().map(|q| q.len()).sum(),
        paused: s.paused.load(Ordering::Acquire),
    }
}

struct AnswerSt<T> {
    value: Option<T>,
    /// The job's side is gone: nothing more comes.
    gone: bool,
}

/// A result a job hands back to whoever asked (the UI takes it in a later frame, or waits a grace).
pub struct Answer<T> {
    slot: Arc<(Mutex<AnswerSt<T>>, Condvar)>,
}

/// The job's side of an [`Answer`].
pub struct Reply<T> {
    slot: Arc<(Mutex<AnswerSt<T>>, Condvar)>,
}

impl<T> Reply<T> {
    pub fn send(self, v: T) {
        let (m, cv) = &*self.slot;
        m.lock().unwrap_or_else(|e| e.into_inner()).value = Some(v);
        cv.notify_all();
    }
}

impl<T> Drop for Reply<T> {
    /// Sent or not, nothing more comes: a waiter of an abandoned answer (its job superseded, cancelled
    /// or panicked) is told at once.
    fn drop(&mut self) {
        let (m, cv) = &*self.slot;
        m.lock().unwrap_or_else(|e| e.into_inner()).gone = true;
        cv.notify_all();
    }
}

impl<T> Answer<T> {
    pub fn new() -> (Answer<T>, Reply<T>) {
        let slot = Arc::new((Mutex::new(AnswerSt { value: None, gone: false }), Condvar::new()));
        (Answer { slot: slot.clone() }, Reply { slot })
    }

    /// The answer if it came, waiting at most `grace` for it (a few ms on the UI thread; the
    /// harness gives seconds so a test composes in its frame, as the preview's `COMPOSE_GRACE`).
    pub fn take_within(&self, grace: Duration) -> Option<T> {
        let (m, cv) = &*self.slot;
        let mut g = m.lock().unwrap_or_else(|e| e.into_inner());
        if g.value.is_none() && !grace.is_zero() {
            let until = Instant::now() + grace;
            while g.value.is_none() && !g.gone {
                let now = Instant::now();
                if now >= until {
                    break;
                }
                g = cv.wait_timeout(g, until - now).unwrap_or_else(|e| e.into_inner()).0;
            }
        }
        g.value.take()
    }

    /// The reply was dropped unsent (the job was cancelled or panicked).
    pub fn abandoned(&self) -> bool {
        let g = self.slot.0.lock().unwrap_or_else(|e| e.into_inner());
        g.gone && g.value.is_none()
    }
}

#[cfg(test)]
mod tests;
