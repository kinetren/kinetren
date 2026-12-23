//! One statement of rest (rest-is-said D1): every background thread and service of the program says whether it works,
//! is parked, or is parked with a timed wake due, and one question answers whether the program rests, and if not, who
//! does not.
//!
//! An actor says `parked` as the LAST act of its pass, after every flag, counter and hand-over of it: a test that opens its
//! window at a flag of the program measured a pass that had not ended (found-defects 828, 950, 958, 961).
//!
//! **A hand-over is addressed** ([`Hand`]): the one who hands work over marks the receiver working before it notifies,
//! so a parked receiver the system has not yet scheduled is not at rest (the review of 666d2620, finding 1: a hand-over
//! that only moved a global count left the receiver "parked" until it ran). **The park and the hand-over are said under
//! the lock of the condition the receiver waits on**: a park said outside it could land after a hand-over and stand over
//! it. So a receiver parks through [`Actor::park_wait`] (its own condvar) or a waiter that says the park under its lock
//! (kt-engine's `Wake::park_since`), and a producer hands over under the same lock. There is no bare `parked()`: a park
//! said outside the lock is the false rest this module exists against. An actor is made before its thread is spawned
//! and moved into it: a thread not yet registered reads as rest (the second reading, A).
//!
//! `KT_REST_STRETCH_MS=n` (read once) holds every actor `n` ms right before it parks (D4): a test that measures from a flag
//! is then red every run; one that asks [`reached`] is green at any `n`. An actor that parks under a lock parks through
//! [`Actor::park_wait`], which stretches with the lock released: a sleep under it held every producer (finding 5).

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, Weak};
use std::time::{Duration, Instant};

/// Moves on every change to working, every hand-over and every actor that comes or goes.
static EPOCH: AtomicU64 = AtomicU64::new(0);
static ACTORS: Mutex<Vec<Weak<Slot>>> = Mutex::new(Vec::new());

const WORKING: u64 = 0;
const PARKED: u64 = 1;

struct Slot {
    name: String,
    /// `WORKING`, `PARKED`, or the time a timed wake is due (ns since [`origin`]) plus 2.
    state: AtomicU64,
    /// Since when it is in its state, ns since [`origin`].
    since: AtomicU64,
    /// Its last wake: when, and why.
    woke: Mutex<(u64, &'static str)>,
}

impl Slot {
    /// Mark it working because of `why` (its own call or a hand-over).
    fn wake(&self, why: &'static str) {
        if self.state.swap(WORKING, Ordering::SeqCst) != WORKING {
            let t = now();
            self.since.store(t, Ordering::Release);
            *self.woke.lock().unwrap_or_else(|p| p.into_inner()) = (t, why);
        }
        EPOCH.fetch_add(1, Ordering::SeqCst);
    }

    /// Say `state` (parked or due).
    fn rest(&self, state: u64) {
        self.since.store(now(), Ordering::Release);
        self.state.store(state, Ordering::SeqCst);
    }
}

fn origin() -> Instant {
    static O: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();
    *O.get_or_init(Instant::now)
}

fn now() -> u64 {
    origin().elapsed().as_nanos() as u64
}

fn stretch() -> Option<Duration> {
    static S: std::sync::OnceLock<Option<Duration>> = std::sync::OnceLock::new();
    *S.get_or_init(|| {
        std::env::var("KT_REST_STRETCH_MS").ok().and_then(|v| v.parse::<u64>().ok()).filter(|n| *n > 0).map(Duration::from_millis)
    })
}

/// A thread or a service of the program, registered while it lives. It starts working.
pub struct Actor(Arc<Slot>);

/// The address of an actor: who hands work over to it says so through this, before the notify. It does not keep the
/// actor alive: a hand-over to one that ended is nothing.
#[derive(Clone)]
pub struct Hand(Weak<Slot>);

impl Actor {
    pub fn new(name: &str) -> Actor {
        // the fault record's catcher, when the job asked for it with `KT_FAULT_RECORD` (found-defects 860): the
        // variable is read once per process; on a system that is not Windows nothing is compiled here
        #[cfg(all(windows, target_pointer_width = "64"))]
        crate::fault::ensure();
        let t = now();
        let slot = Arc::new(Slot {
            name: name.to_string(),
            state: AtomicU64::new(WORKING),
            since: AtomicU64::new(t),
            woke: Mutex::new((t, "started")),
        });
        let mut all = ACTORS.lock().unwrap_or_else(|p| p.into_inner());
        all.retain(|w| w.strong_count() > 0);
        all.push(Arc::downgrade(&slot));
        EPOCH.fetch_add(1, Ordering::SeqCst);
        Actor(slot)
    }

    /// Its address, for those who hand work over to it.
    pub fn hand(&self) -> Hand {
        Hand(Arc::downgrade(&self.0))
    }

    /// The thread gives itself this actor's name for the fault record now: by the thread itself, as its first act,
    /// when it may end before its first park (kt-app's `audio-output`: under wine its first life was 27 ms,
    /// found-defects 860). A thread that parks names itself at its first park with no call of yours, and the first
    /// name of a thread stands. On Windows, with the catcher on, it is `fault::name_thread`; one atomic load
    /// otherwise, and nothing where that is not compiled.
    #[inline]
    pub fn name_here(&self) {
        #[cfg(all(windows, target_pointer_width = "64"))]
        crate::fault::name_thread(&self.0.name);
    }

    /// It works from now on, because of `why`.
    pub fn working(&self, why: &'static str) {
        self.0.wake(why);
    }

    /// It parks: said as the last act of its pass — by the thread itself, never by a hand-over. On Windows, with
    /// the fault record's catcher on, that thread gives itself this actor's name for the record, once
    /// (`fault::name_thread`); one atomic load otherwise.
    fn rest(&self, state: u64) {
        #[cfg(all(windows, target_pointer_width = "64"))]
        crate::fault::name_thread(&self.0.name);
        self.0.rest(state);
    }

    /// Park on `cv` under its lock: the stretch waits with the lock released, and a notify inside it ends the pass
    /// unparked (the caller looks again); then it says parked and waits.
    pub fn park_wait<'a, T>(&self, cv: &Condvar, g: MutexGuard<'a, T>) -> MutexGuard<'a, T> {
        let g = match stretch() {
            Some(d) => {
                let (g, to) = cv.wait_timeout(g, d).unwrap_or_else(|e| e.into_inner());
                if !to.timed_out() {
                    return g;
                }
                g
            }
            None => g,
        };
        self.rest(PARKED);
        cv.wait(g).unwrap_or_else(|e| e.into_inner())
    }

    /// Park before a blocking receive whose producers count what they send in `pending` (raised, then handed over, then
    /// sent): said parked, and taken back when something is still pending, so a send landing across the park keeps it
    /// working.
    pub fn park_unless(&self, pending: &AtomicU64) {
        if let Some(d) = stretch() {
            std::thread::sleep(d);
        }
        self.rest(PARKED);
        if pending.load(Ordering::SeqCst) > 0 {
            self.0.wake("pending");
        }
    }

    /// A service with no thread of its own (a queue) says it holds nothing, under the lock that guards what it holds.
    pub fn quiet(&self) {
        self.0.rest(PARKED);
    }

    /// [`Actor::park_wait`] with a timed wake of designed work due in `d`.
    pub fn due_wait<'a, T>(&self, cv: &Condvar, g: MutexGuard<'a, T>, d: Duration) -> MutexGuard<'a, T> {
        let (g, d) = match stretch() {
            Some(s) => {
                let (g, to) = cv.wait_timeout(g, s.min(d)).unwrap_or_else(|e| e.into_inner());
                if !to.timed_out() || s >= d {
                    return g;
                }
                (g, d - s)
            }
            None => (g, d),
        };
        self.rest((Instant::now() + d).saturating_duration_since(origin()).as_nanos() as u64 + 2);
        cv.wait_timeout(g, d).unwrap_or_else(|e| e.into_inner()).0
    }
}

impl Drop for Actor {
    fn drop(&mut self) {
        EPOCH.fetch_add(1, Ordering::SeqCst);
    }
}

impl Hand {
    /// Work was handed to it because of `why`: it is working until its next park, whether or not it has run yet. Called
    /// under the lock of the condition it waits on, before the notify.
    pub fn hand(&self, why: &'static str) {
        if let Some(s) = self.0.upgrade() {
            s.wake(why);
        }
    }

    /// Its name while it lives.
    pub fn name(&self) -> Option<String> {
        self.0.upgrade().map(|s| s.name.clone())
    }
}

/// An actor that does not rest: its name, what it does, since when.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Busy {
    pub name: String,
    /// "working", or "due in N ms".
    pub state: String,
    pub since: Duration,
}

fn busy_of(t: u64, s: &Slot) -> Option<Busy> {
    let state = match s.state.load(Ordering::SeqCst) {
        WORKING => "working".to_string(),
        PARKED => return None,
        at => format!("due in {} ms", (at - 2).saturating_sub(t) / 1_000_000),
    };
    Some(Busy { name: s.name.clone(), state, since: Duration::from_nanos(t.saturating_sub(s.since.load(Ordering::Acquire))) })
}

fn live() -> Vec<Arc<Slot>> {
    let all = ACTORS.lock().unwrap_or_else(|p| p.into_inner());
    all.iter().filter_map(|w| w.upgrade()).collect()
}

/// Who does not rest now.
pub fn busy() -> Vec<Busy> {
    let t = now();
    let mut out: Vec<Busy> = live().iter().filter_map(|s| busy_of(t, s)).collect();
    out.sort_by(|a, b| a.name.cmp(&b.name));
    out
}

/// The names of the registered actors that live.
pub fn actors() -> Vec<String> {
    let mut v: Vec<String> = live().iter().map(|s| s.name.clone()).collect();
    v.sort();
    v
}

/// `busy()` in one line.
pub fn said(busy: &[Busy]) -> String {
    if busy.is_empty() {
        return "nobody".into();
    }
    busy.iter().map(|b| format!("{} ({}, {} ms)", b.name, b.state, b.since.as_millis())).collect::<Vec<_>>().join(", ")
}

/// The program at rest, or the actors asked of.
#[derive(Clone)]
pub struct Rest {
    epoch: u64,
    at: u64,
    /// The actors asked of; `None` — all of them.
    only: Option<Vec<Arc<Slot>>>,
}

impl std::fmt::Debug for Rest {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let only = self.only.as_ref().map(|o| o.iter().map(|s| s.name.clone()).collect::<Vec<_>>());
        f.debug_struct("Rest").field("at", &self.at).field("only", &only).finish()
    }
}

/// An actor that woke after a rest: its name, when after the rest, and why.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Woke {
    pub name: String,
    pub after: Duration,
    pub why: &'static str,
}

/// Wait until no actor works or has a wake due, and nothing moved across the look; or say who did not rest by
/// `deadline`.
#[must_use = "Err: the program did not come to rest"]
pub fn reached(deadline: Instant) -> Result<Rest, Vec<Busy>> {
    loop {
        let before = EPOCH.load(Ordering::SeqCst);
        let at = now();
        let b = busy();
        if b.is_empty() && EPOCH.load(Ordering::SeqCst) == before {
            return Ok(Rest { epoch: before, at, only: None });
        }
        if Instant::now() >= deadline {
            return Err(b);
        }
        std::thread::sleep(Duration::from_millis(1));
    }
}

/// [`reached`] of these actors alone: a test that shares its process with others asks of what it drives, by address
/// (finding 3: two players' "audio-output" share a name in one process).
#[must_use = "Err: they did not come to rest"]
pub fn reached_for(deadline: Instant, hands: &[&Hand]) -> Result<Rest, Vec<Busy>> {
    let slots: Vec<Arc<Slot>> = hands.iter().filter_map(|h| h.0.upgrade()).collect();
    settle(deadline, slots)
}

/// [`reached`] of the live actors whose names `which` takes, as they are now (an own-process test's question).
#[must_use = "Err: they did not come to rest"]
pub fn reached_by(deadline: Instant, which: impl Fn(&str) -> bool) -> Result<Rest, Vec<Busy>> {
    settle(deadline, live().into_iter().filter(|s| which(&s.name)).collect())
}

/// Wait until no live actor whose name `which` takes is left, or say who is by `deadline`: a test that dropped an owner
/// asks that its threads ENDED, not that the drop returned (a bounded close leaves a thread behind and goes on; under the
/// stretch the prerender outlived its player and read its store in the next window).
#[must_use = "Err: they are still there"]
pub fn gone(deadline: Instant, which: impl Fn(&str) -> bool) -> Result<(), Vec<String>> {
    loop {
        let left: Vec<String> = live().iter().filter(|s| which(&s.name)).map(|s| s.name.clone()).collect();
        if left.is_empty() {
            return Ok(());
        }
        if Instant::now() >= deadline {
            return Err(left);
        }
        std::thread::sleep(Duration::from_millis(1));
    }
}

fn settle(deadline: Instant, slots: Vec<Arc<Slot>>) -> Result<Rest, Vec<Busy>> {
    loop {
        let at = now();
        let b: Vec<Busy> = slots.iter().filter_map(|s| busy_of(at, s)).collect();
        if b.is_empty() {
            return Ok(Rest { epoch: EPOCH.load(Ordering::SeqCst), at, only: Some(slots) });
        }
        if Instant::now() >= deadline {
            return Err(b);
        }
        std::thread::sleep(Duration::from_millis(1));
    }
}

impl Rest {
    /// Nothing moved since the rest; or who woke, when and why.
    pub fn still(&self) -> Result<(), Vec<Woke>> {
        let woke_of = |s: &Arc<Slot>| {
            let (t, why) = *s.woke.lock().unwrap_or_else(|p| p.into_inner());
            let not_resting = s.state.load(Ordering::SeqCst) != PARKED;
            (t > self.at || not_resting).then(|| Woke { name: s.name.clone(), after: Duration::from_nanos(t.saturating_sub(self.at)), why })
        };
        match &self.only {
            Some(slots) => {
                let woke: Vec<Woke> = slots.iter().filter_map(woke_of).collect();
                if woke.is_empty() { Ok(()) } else { Err(woke) }
            }
            None => {
                if EPOCH.load(Ordering::SeqCst) == self.epoch {
                    return Ok(());
                }
                let mut woke: Vec<Woke> = live().iter().filter_map(woke_of).collect();
                if woke.is_empty() {
                    // an actor that came or went
                    woke.push(Woke { name: "an actor came or went".into(), after: Duration::ZERO, why: "the registry moved" });
                }
                Err(woke)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Test t4118 (rest-is-said D1; the review of 666d2620, finding 1): work handed over is seen at once, before the
    /// receiver has run; a hand-over made while the receiver is held between its flag and its park keeps it working
    /// until the pass that took it parked; a wake inside a window is named with when and why. Asked of its own actor:
    /// tests of this binary share the process.
    #[test]
    fn t4118_work_handed_over_between_the_flag_and_the_park_is_seen() {
        let flag = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let queue = Arc::new((Mutex::new(Vec::<&'static str>::new()), Condvar::new()));
        let (passed, passes) = std::sync::mpsc::channel::<&'static str>();
        let me = Actor::new("t4118-worker");
        let hand = me.hand();
        let worker = {
            let (flag, queue) = (flag.clone(), queue.clone());
            std::thread::spawn(move || {
                let (m, cv) = &*queue;
                loop {
                    let why = {
                        let mut q = m.lock().unwrap();
                        loop {
                            if let Some(w) = q.pop() {
                                me.working(w);
                                break w;
                            }
                            q = me.park_wait(cv, q);
                        }
                    };
                    if why == "end" {
                        return;
                    }
                    // the flag a former test read as "done"
                    flag.store(true, Ordering::Release);
                    passed.send(why).unwrap();
                    if why == "first" {
                        // held between the flag and the park while a second pass is handed over
                        std::thread::sleep(Duration::from_millis(150));
                    }
                }
            })
        };
        let give = |why: &'static str| {
            let (m, cv) = &*queue;
            m.lock().unwrap().push(why);
            hand.hand(why);
            cv.notify_all();
        };
        let deadline = crate::test_deadline();
        let busy_now = || hand.0.upgrade().and_then(|s| busy_of(now(), &s));
        assert!(reached_for(deadline, &[&hand]).is_ok(), "{:?}", busy_now());
        // handed over: not at rest from that moment, whether or not the receiver has run
        give("first");
        assert!(busy_now().is_some(), "a hand-over the receiver has not run yet reads as rest");
        assert_eq!(passes.recv().unwrap(), "first");
        assert!(flag.load(Ordering::Acquire));
        // a hand-over while it is held between the flag and the park
        give("second");
        let rest = reached_for(deadline, &[&hand]).expect("at rest after both passes");
        assert_eq!(passes.try_recv(), Ok("second"), "a rest was said before the second pass ran");
        assert!(rest.still().is_ok());
        // a wake inside a window
        give("third");
        assert_eq!(passes.recv().unwrap(), "third");
        let woke = rest.still().expect_err("a wake in the window");
        assert!(woke.iter().any(|w| w.name == "t4118-worker" && w.why == "third"), "{woke:?}");
        give("end");
        worker.join().unwrap();
        drop((hand, rest));
        assert!(!actors().contains(&"t4118-worker".to_string()), "a thread that ended is no actor");
    }
}
