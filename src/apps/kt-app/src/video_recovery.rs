//! The video device's recovery machine (video-device-recovery D2): a loss is seen, the program
//! rebuilds the preview's executor by itself — five attempts, the pauses 1, 2, 4, 8 s — and gives
//! up into the words and the button until a press. The builder is asked by the frame that steps
//! the machine (`KtApp::step_video_recovery`): in the program it is `init_video_gpu`'s build on
//! the device the start kept (`video_rs`), in the tests the seam
//! `KtApp::set_video_builder_for_tests`. No builder — no attempts: the machine gives up at once,
//! and the lost-device-words tests keep their rest after the words (D8).
//!
//! Stepped once per UI frame from three facts — `player.video_backend()`, `gpu_building.is_some()`
//! and `player.video_gpu_epoch()` — plus the frame's own "a complete picture landed" (D2). The
//! pause is the only clock the place has while the machine runs: one `request_repaint_after`, no
//! frame asked; after giving up there is no clock at all.

use std::time::{Duration, Instant};

/// Five attempts in all (D2): the first at once, then after the pauses — about fifteen seconds.
pub(crate) const ATTEMPTS: u32 = 5;

/// The pauses between the attempts (D2): after attempt `n` fails, attempt `n + 1` waits
/// `PAUSES[n - 1]`. Longer pauses would keep a broken picture in front of the person while she
/// waits, and the button is there for the rest — the design's numbers, read at the apply (D7.4).
pub(crate) const PAUSES: [Duration; ATTEMPTS as usize - 1] = [
    Duration::from_secs(1),
    Duration::from_secs(2),
    Duration::from_secs(4),
    Duration::from_secs(8),
];

/// Where the loss's source sits, read from the reason's words (D1 fixes them in
/// `Display for GpuExecError`): the player's poison is a `Display` of `GpuExecError` — or the
/// device callback's message (D6), which has no prefix and is a loss.
pub(crate) enum Source {
    /// The device is declared lost by wgpu (or the callback said its message).
    Lost,
    /// A readback's mapping did not stand while the device is alive.
    Refused,
    /// A rule of the API was broken by the frame — our bug.
    Validation,
}

/// [`source_of`] for the notice's and the Performance line's key (D7): the refused frame has its
/// own words, the rest of the poisons say "lost" with the source in `{0}`.
pub(crate) fn source_of(reason: &str) -> Source {
    if reason.starts_with("the frame was refused (") {
        Source::Refused
    } else if reason.starts_with("a rule of the API was broken by the frame: ") {
        Source::Validation
    } else {
        Source::Lost
    }
}

/// The source in words a notice carries (D7): the reason cut to ONE line — a driver's message
/// may hold more, the notice stays calm and short.
pub(crate) fn one_line(reason: &str) -> String {
    reason.lines().next().unwrap_or("").trim().to_string()
}

/// The stand-in of a live loss (D12): `KT_VIDEO_DEVICE=lost-after=N` — the executor answers
/// `DeviceLost` once after N composes and is whole after that (the picture returns by the first
/// attempt); `lost-for=K` — K executors in a row are lost (the machine gives up; the button's
/// rebuilds come plain and the picture is back). One read, in `take_video_gpu`, where the
/// executor is handed out; the wrapper is the tests' [`kt_engine::testkit::LostGpu`]. Nothing of
/// it stands without the variable.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum StandIn {
    /// No stand-in: the executor as it is.
    None,
    /// Whole for N composes, then `DeviceLost` on every ask.
    LostAfter(u32),
    /// The Kth and earlier REBUILDS answer `DeviceLost` on every ask (the start's executor is
    /// the loss itself, not counted); later rebuilds are whole.
    LostFor(u32),
    /// A value the machine cannot read: the bell says why.
    Bad(String),
}

/// The variable's read (D12: parsed in ONE place — `take_video_gpu` applies what this answers).
pub(crate) fn parse_stand_in(v: &str) -> StandIn {
    if let Some(n) = v.strip_prefix("lost-after=") {
        return n
            .parse::<u32>()
            .map(StandIn::LostAfter)
            .unwrap_or_else(|_| StandIn::Bad(format!("KT_VIDEO_DEVICE={v}: the count after 'lost-after=' is not a number")));
    }
    if let Some(k) = v.strip_prefix("lost-for=") {
        return k
            .parse::<u32>()
            .map(StandIn::LostFor)
            .unwrap_or_else(|_| StandIn::Bad(format!("KT_VIDEO_DEVICE={v}: the count after 'lost-for=' is not a number")));
    }
    match v {
        // no stand-in: `none`, and NO value at all — `take_video_gpu` hands an unset variable as
        // "" (`unwrap_or_default`), and an empty export means nothing either. Until 2026-12-31
        // "" fell to the Bad arm, and every start without the variable said «No video device, the
        // picture and the render are off» over a standing picture (the finish run of fc58ef3a9:
        // wand_flow red twice on the word in the MODE slot; t4672's line)
        "" | "none" => StandIn::None,
        other => StandIn::Bad(format!(
            "KT_VIDEO_DEVICE={other}: the value is not 'none', 'lost-after=N' or 'lost-for=K'"
        )),
    }
}

/// The trace's source code (D5, `kt_time::trace::video_lost`): the reason's words decide.
pub(crate) fn source_aux(reason: &str) -> u32 {
    match source_of(reason) {
        Source::Lost => kt_time::trace::video_lost::LOST,
        Source::Refused => kt_time::trace::video_lost::REFUSED,
        Source::Validation => kt_time::trace::video_lost::VALIDATION,
    }
}

/// The trace's role code (D5, `kt_time::trace::vrole`): the owner's role, as `errors::role`
/// names it.
pub(crate) fn role_aux(role: &str) -> u64 {
    match role {
        kt_gpu::errors::role::DISPLAY => kt_time::trace::vrole::DISPLAY,
        kt_gpu::errors::role::PREVIEW => kt_time::trace::vrole::PREVIEW,
        kt_gpu::errors::role::HEADLESS => kt_time::trace::vrole::HEADLESS,
        kt_gpu::errors::role::EXPORT => kt_time::trace::vrole::EXPORT,
        kt_gpu::errors::role::COMPUTE => kt_time::trace::vrole::COMPUTE,
        _ => kt_time::trace::vrole::PREVIEW,
    }
}

/// The block's facts (D5), gathered by the frame that saw the loss from sources that need no
/// lock of the player or of the model (the panic hook's rule): the role and the reason from the
/// backend's poison, the adapter and the driver from the device the start kept, the memory from
/// the ledger's snapshot, the work in flight from the actors and the app's three facts, the
/// errors before from the counts and the last words per role, the attempt from the machine.
pub(crate) struct BlockFacts {
    /// `kt_gpu::errors::role` — the device's owner.
    pub role: &'static str,
    /// The poison's words (the reason of the loss).
    pub reason: String,
    /// The loss's number in the process's queue (D6); 0 — a poison a compose born, no record.
    pub loss_n: u64,
    /// The adapter's words ("name (DeviceType, Backend, vendor:device)"), the device the start
    /// kept. `None` — none was kept (a loss cannot then come from a device, but the block is
    /// built for what the poison says).
    pub adapter: Option<String>,
    /// The driver's words, as the adapter names them.
    pub driver: String,
    /// The ledger's line, made from `kt_time::mem::snapshot()` by the gatherer.
    pub memory: String,
    /// The work in flight, made from `kt_time::rest::busy()` and the app's facts by the gatherer.
    pub in_flight: String,
    /// The errors before the loss: "display 3, headless 0 — the last on display: …".
    pub errors_before: String,
    /// The attempt the words count, of [`ATTEMPTS`].
    pub attempt: u32,
}

/// The kernel's release, where /proc says it (kt-time's trace reads it so): "7.0.0-44-generic".
/// Read ONCE per process and held: the block runs on the UI frame when a loss lands, and a disk
/// call there freezes the window for as long the disk stands (t3730's guard) — one read at the
/// first loss is the price, and it is /proc, not a real disk.
fn kernel() -> &'static str {
    static KERNEL: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    KERNEL.get_or_init(|| {
        std::fs::read_to_string("/proc/sys/kernel/osrelease")
            .map(|s| s.trim().to_string())
            .unwrap_or_else(|_| "?".into())
    })
}

/// One block of D5: what was in flight, on which device, from which source, at which attempt —
/// the one who reads the journal or the crash report asks "why did the device die" and this
/// answers with facts, not with a cause's guess. Built from [`BlockFacts`]; the gatherer
/// (`KtApp::gather_block_facts`) feeds it from the frame's facts.
pub(crate) fn loss_block(f: &BlockFacts) -> String {
    let source_kind = match source_of(&f.reason) {
        Source::Lost => "lost",
        Source::Refused => "refused",
        Source::Validation => "validation",
    };
    let mut out = String::with_capacity(2 * 1024);
    out.push_str("--- the video device ---\n");
    out.push_str(&format!("time: {}\n", crate::journal::stamp()));
    out.push_str(&format!("role: {}\n", f.role));
    out.push_str(&format!(
        "source: {source_kind} — {}\n",
        one_line(&f.reason)
    ));
    if let (Some(adapter), driver) = (&f.adapter, &f.driver) {
        out.push_str(&format!("adapter: {adapter}\n"));
        if !driver.is_empty() {
            out.push_str(&format!("driver: {driver}\n"));
        }
    }
    out.push_str(&format!(
        "program: {}; os: {}, kernel {}\n",
        kt_version::FULL,
        std::env::consts::OS,
        kernel()
    ));
    if !f.memory.is_empty() {
        out.push_str(&format!("memory on device: {}\n", f.memory));
    }
    out.push_str(&format!("in flight: {}\n", f.in_flight));
    if !f.errors_before.is_empty() {
        out.push_str(&format!("errors before: {}\n", f.errors_before));
    }
    out.push_str(&format!("attempt: {} of {}\n", f.attempt, ATTEMPTS));
    if f.loss_n != 0 {
        out.push_str(&format!("loss n: {}\n", f.loss_n));
    }
    out
}



/// Where the machine stands (D2).
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum State {
    /// No loss in the machine's sight.
    Idle,
    /// An attempt runs: the builder was asked, and `exec` — its executor stands (the epoch it
    /// brought) while the frame it owes has not landed yet.
    Run { attempt: u32, exec: Option<u64> },
    /// Attempt `next - 1` failed; the next runs after its pause, `since` is when it began.
    Pause { next: u32, since: Instant },
    /// The five attempts failed: the words and the notice say the picture is off, the button
    /// stands, the program rests — no clock — until the button is pressed (D2).
    GivenUp,
}

/// What the frame that stepped the machine is to do (the caller executes; the machine decides).
#[derive(Debug)]
pub(crate) enum Act {
    Rest,
    /// A loss the machine had not seen: the notice with the button is said once (D2), and
    /// attempt 1 runs at once — the caller asks the builder in the same frame.
    Loss { reason: String },
    /// The attempt's executor stands (the epoch moved onto it): the journal's "built" line.
    Built { attempt: u32, ms: u128 },
    /// Attempt `failed` failed: the journal's line, then the pause — the place's ONE clock (one
    /// `request_repaint_after`, no frame asked in the pause, D2).
    Failed { failed: u32, next: u32, after: Duration, built_ms: Option<u128>, why: String },
    /// The pause before attempt `next` is over: attempt `next` runs at once.
    Resume { next: u32 },
    /// The machine gave up: the words and the notice say the picture is off, the button stands,
    /// no clock. `no_builder` — one journal line says nobody can rebuild here (D2).
    GivenUp { reason: String, built_ms: Option<u128>, why: String, no_builder: bool },
}

/// The facts of the frame (D2's three — the backend, the build in flight, the epoch — plus
/// the frame's own "a picture landed" and the moment).
#[derive(Debug)]
pub(crate) struct Facts {
    /// The poison's words when the backend is `Poisoned`.
    pub poisoned: Option<String>,
    /// The backend is `Missing`: no executor at all.
    pub missing: bool,
    /// The backend is `Gpu`: an executor stands, not poisoned.
    pub stands: bool,
    /// A build is in flight (`gpu_building`).
    pub building: bool,
    /// `Player::video_gpu_epoch`.
    pub epoch: u64,
    /// A complete picture landed (`preview_key`'s third field).
    pub frame_landed: bool,
    pub now: Instant,
}

/// The machine (D2). The fields are the crate's: the tests rewind the pause's clock (t4667).
pub(crate) struct VideoRecovery {
    state: State,
    /// The words of the loss the machine handles, and the epoch it sat on: a poison on another
    /// epoch is a new loss (the attempt's executor died); the same executor's poison re-worded
    /// (the callback's message replacing the compose's, D6) is the same loss told better — no
    /// new run, or a loss at rest would run twice.
    seen_reason: Option<String>,
    seen_epoch: u64,
    /// When the attempt in motion was asked: the journal's "built in N ms".
    attempt_at: Option<Instant>,
    /// The ms of the landing, kept for the failure that may come in the NEXT step (the
    /// executor landed, then was lost at once — the journal says both in one line).
    landed_ms: Option<u128>,
    /// The caller reported the build ASKED (the program's `gpu_building` stands, D2): only
    /// then can a frame whose `gpu_building` is gone without an executor mean the build died
    /// — without this the machine's own arithmetic (a run the tests model without a caller)
    /// would fail every attempt the frame after it began.
    asked: bool,
}

impl VideoRecovery {
    pub(crate) const fn new() -> Self {
        Self {
            state: State::Idle,
            seen_reason: None,
            seen_epoch: 0,
            attempt_at: None,
            landed_ms: None,
            asked: false,
        }
    }

    pub(crate) fn state(&self) -> &State {
        &self.state
    }

    /// The machine is on the job: an attempt runs, or the pause between two holds.
    pub(crate) fn is_running(&self) -> bool {
        matches!(self.state, State::Run { .. } | State::Pause { .. })
    }

    /// The machine gave up: the words and the button stand, the program rests (D2). The
    /// tests walk to it; the product's words read [`Self::attempt_words`] instead.
    #[cfg(test)]
    pub(crate) fn given_up(&self) -> bool {
        matches!(self.state, State::GivenUp)
    }

    /// The words of the loss the machine handles: the journal's give-up line names it when the
    /// builder itself is missing.
    pub(crate) fn seen_reason(&self) -> Option<&str> {
        self.seen_reason.as_deref()
    }

    /// The attempt the words count (D7): the one in motion, or the last tried in the pause.
    pub(crate) fn attempt_words(&self) -> Option<u32> {
        match &self.state {
            State::Run { attempt, .. } => Some(*attempt),
            State::Pause { next, .. } => Some(next - 1),
            _ => None,
        }
    }

    /// Stepped once per UI frame (D2). Answers what this frame is to do.
    pub(crate) fn step(&mut self, f: Facts) -> Act {
        // UP (D2): an executor stands and a frame lands — the machine forgets the loss; the
        // picture is where the playhead stands (the key asks the frame anew by the epoch,
        // found-defects 990) and the disk tiers were never touched.
        if f.poisoned.is_none() && f.stands && f.frame_landed && !matches!(self.state, State::Idle) {
            self.state = State::Idle;
            self.seen_reason = None;
            self.attempt_at = None;
            return Act::Rest;
        }
        // The attempt's executor landed (the epoch moved onto it): the journal's "built" line,
        // then the machine waits for the frame it owes. A poison on the same epoch in this very
        // step means it landed and was lost at once — the landing is recorded, the failure read.
        let mut built_ms: Option<u128> = None;
        if let State::Run { attempt, exec } = &mut self.state
            && exec.is_none()
            && f.epoch != self.seen_epoch
        {
            *exec = Some(f.epoch);
            self.landed_ms = self.attempt_at.take().map(|t| t.elapsed().as_millis());
            built_ms = self.landed_ms;
            if f.poisoned.is_none() {
                let ms = self.landed_ms.take().unwrap_or(0);
                return Act::Built { attempt: *attempt, ms };
            }
        }
        let Some(reason) = f.poisoned.clone() else {
            // The executor was taken away while an attempt ran: nothing to build on — the
            // attempt failed (the place says no_device, D3).
            if f.missing && matches!(self.state, State::Run { .. }) {
                return self.fail(f.now, None, "the executor is gone", false);
            }
            return Act::Rest;
        };
        // A loss the machine has not seen (D2): the first from Idle, or the epoch moved since
        // the loss the machine handles — a NEW executor was lost again, the attempt failed.
        let fresh = match &self.state {
            State::Idle => true,
            _ => f.epoch != self.seen_epoch,
        };
        if fresh {
            match &self.state {
                State::Idle => {
                    self.seen_reason = Some(reason.clone());
                    self.seen_epoch = f.epoch;
                    self.attempt_at = Some(f.now);
                    self.state = State::Run { attempt: 1, exec: None };
                    return Act::Loss { reason };
                }
                _ => {
                    self.seen_reason = Some(reason.clone());
                    self.seen_epoch = f.epoch;
                    let why = format!("lost again — {}", one_line(&reason));
                    return self.fail(f.now, built_ms, &why, false);
                }
            }
        }
        // The same loss, maybe re-worded (the callback's message replaced the compose's, D6).
        self.seen_reason = Some(reason);
        // The attempt whose build was ASKED went away without an executor: the build answered
        // nothing (the thread died, the build ended without its answer) — the attempt failed,
        // the pause holds; without this the words of the attempt would stand for ever.
        if self.asked
            && let State::Run { exec, .. } = &self.state
            && exec.is_none()
            && !f.building
            && f.epoch == self.seen_epoch
        {
            return self.fail(f.now, None, "the build ended without an executor", false);
        }
        // The pause's clock: the frame `request_repaint_after` asked brings attempt `next`. A
        // frame that arrives in between (the mouse moved) asks nothing and starts nothing.
        if let State::Pause { next, since } = self.state
            && f.now >= since + PAUSES[(next - 2) as usize]
        {
            let n = next;
            self.state = State::Run { attempt: n, exec: None };
            self.attempt_at = Some(f.now);
            return Act::Resume { next: n };
        }
        Act::Rest
    }

    /// The attempt failed (a poison on a new executor, the executor gone). `why` is the
    /// journal's words; `built_ms` — the executor DID stand for a moment (it landed, then was
    /// lost): the journal says so before the failure.
    fn fail(&mut self, now: Instant, built_ms: Option<u128>, why: &str, no_builder: bool) -> Act {
        let (attempt, reason) = match (&self.state, self.seen_reason.clone()) {
            (State::Run { attempt, .. }, Some(r)) => (*attempt, r),
            _ => return Act::Rest,
        };
        let built_ms = built_ms.or_else(|| self.landed_ms.take());
        self.attempt_at = None;
        self.asked = false;
        if attempt >= ATTEMPTS {
            self.state = State::GivenUp;
            return Act::GivenUp { reason, built_ms, why: why.to_string(), no_builder };
        }
        let after = PAUSES[(attempt - 1) as usize];
        self.state = State::Pause { next: attempt + 1, since: now };
        Act::Failed { failed: attempt, next: attempt + 1, after, built_ms, why: why.to_string() }
    }

    /// The attempt's executor stands in the player (the caller put it there — the seam's
    /// answer): the journal's "built in N ms".
    pub(crate) fn built(&mut self, epoch: u64) -> Option<u128> {
        if let State::Run { exec, .. } = &mut self.state {
            *exec = Some(epoch);
        }
        self.asked = false;
        self.attempt_at.take().map(|t| t.elapsed().as_millis())
    }

    /// The caller reported the program's build in flight (`gpu_building` stands): arms the
    /// dead-build watch (see the field's note).
    pub(crate) fn build_asked(&mut self) {
        self.asked = true;
    }

    /// The attempt failed NOW, in the frame that asked it: the build answered no device (the
    /// seam's `None`, the build refused, the device the start kept is gone).
    pub(crate) fn build_failed(&mut self, now: Instant, why: &str) -> Option<Act> {
        matches!(self.state, State::Run { .. }).then(|| self.fail(now, None, why, false))
    }

    /// The builder was asked for and there is none (D2): the machine gives up at once, and one
    /// journal line says that nobody can rebuild here — the lost-device-words tests keep their
    /// rest after the words (D8).
    pub(crate) fn gave_up_without_builder(&mut self, reason: String) -> Act {
        self.attempt_at = None;
        self.asked = false;
        self.state = State::GivenUp;
        Act::GivenUp { reason, built_ms: None, why: String::new(), no_builder: true }
    }

    /// The button (D3): given up goes, the attempt counter to zero, the first attempt at once.
    /// With no poison (no device at all, or an executor that stands) the machine stays — the
    /// caller's own doors answer for those (a press looks for a device again as at the start).
    pub(crate) fn pressed(&mut self, now: Instant, poisoned: Option<String>, epoch: u64) -> Act {
        match poisoned {
            Some(reason) => {
                self.seen_reason = Some(reason);
                self.seen_epoch = epoch;
                self.attempt_at = Some(now);
                self.state = State::Run { attempt: 1, exec: None };
                Act::Resume { next: 1 }
            }
            None => Act::Rest,
        }
    }

    /// The tests' clock (t4667): the pause in motion began this much earlier — the clock's
    /// SHAPE is read from `request_repaint_after`, the pause is not slept through.
    #[cfg(test)]
    pub(crate) fn backdate_pause(&mut self, by: Duration) {
        if let State::Pause { since, .. } = &mut self.state {
            *since -= by;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn facts(poisoned: Option<&str>, epoch: u64, now: Instant) -> Facts {
        Facts {
            poisoned: poisoned.map(str::to_string),
            missing: false,
            stands: poisoned.is_none(),
            building: false,
            epoch,
            frame_landed: false,
            now,
        }
    }

    /// The machine's own arithmetic (t4666/t4667's contract at the unit level): a fresh loss
    /// says the notice's act and runs attempt 1 at once; a poison on the attempt's new epoch
    /// fails it into the pause; the pauses are 1, 2, 4, 8 s; the fifth failure gives up; the
    /// button starts anew; UP forgets; a re-worded poison on the same epoch is no new loss.
    #[test]
    fn the_machine_runs_five_attempts_with_the_pauses_and_gives_up() {
        let t0 = Instant::now();
        let mut m = VideoRecovery::new();
        // the first sight: the notice's act, attempt 1 at once
        match m.step(facts(Some("the video device is lost"), 7, t0)) {
            Act::Loss { reason } => assert_eq!(reason, "the video device is lost"),
            other => panic!("a fresh loss must say the notice's act, got {other:?}"),
        }
        assert_eq!(m.attempt_words(), Some(1));
        // the same poison, the same epoch: the attempt is in motion, no new act
        assert!(matches!(m.step(facts(Some("the video device is lost"), 7, t0), ), Act::Rest));
        // the attempt's executor lands (the epoch moves): Built
        match m.step(facts(None, 8, t0)) {
            Act::Built { attempt, .. } => assert_eq!(attempt, 1),
            other => panic!("the executor landed: {other:?}"),
        }
        // and it was lost again (a poison on the new epoch): attempt 1 failed, the pause 1 s.
        // The landing was a CLEAN Built act — its journal line already said "built in N ms" —
        // so the failure's built_ms is None; the SOME case is the landing and the poison in
        // one step (no Built act), which fail() reads from the machine's kept landing ms.
        match m.step(facts(Some("the video device is lost"), 8, t0 + Duration::from_millis(50))) {
            Act::Failed { failed, next, after, why, .. } => {
                assert_eq!((failed, next), (1, 2));
                assert_eq!(after, Duration::from_secs(1));
                assert!(why.starts_with("lost again"), "{why}");
            }
            other => panic!("the attempt's executor died: {other:?}"),
        }
        assert_eq!(m.attempt_words(), Some(1), "in the pause the words count the last tried");
        // the pause's clock: not yet — then the pause elapses and attempt 2 runs at once. The
        // pause began at the FAILURE (t0 + 50 ms), so its 1 s ends 50 ms past t0's second
        assert!(matches!(m.step(facts(Some("the video device is lost"), 8, t0 + Duration::from_secs(1) - Duration::from_millis(1))), Act::Rest));
        match m.step(facts(Some("the video device is lost"), 8, t0 + Duration::from_millis(1050))) {
            Act::Resume { next } => assert_eq!(next, 2),
            other => panic!("the pause elapsed: {other:?}"),
        }
        // attempts 2..5: each lands its own executor (a NEW epoch — set_video_gpu moves it
        // every time) and is lost again, each after its pause: 2, 4, 8 s
        let mut at = t0 + Duration::from_millis(1050);
        let mut epoch = 9u64;
        for (n, pause) in [(2u32, 2u64), (3, 4), (4, 8)] {
            at += Duration::from_secs(pause);
            match m.step(facts(Some("the video device is lost"), epoch, at)) {
                Act::Failed { failed, next, after, .. } => {
                    assert_eq!((failed, next), (n, n + 1), "attempt {n}");
                    assert_eq!(after, Duration::from_secs(pause));
                }
                other => panic!("attempt {n} failed: {other:?}"),
            }
            at += Duration::from_secs(pause);
            match m.step(facts(Some("the video device is lost"), epoch, at)) {
                Act::Resume { next } => assert_eq!(next, n + 1),
                other => panic!("the pause before attempt {}: {other:?}", n + 1),
            }
            epoch += 1;
        }
        // the fifth failure gives up: no clock, the words of giving up
        at += Duration::from_secs(8);
        match m.step(facts(Some("the video device is lost"), epoch, at)) {
            Act::GivenUp { reason, no_builder, .. } => {
                assert_eq!(reason, "the video device is lost");
                assert!(!no_builder);
            }
            other => panic!("the fifth failure gives up: {other:?}"),
        }
        assert!(m.given_up());
        assert_eq!(m.attempt_words(), None);
        assert!(matches!(m.step(facts(Some("the video device is lost"), epoch, at + Duration::from_secs(60))), Act::Rest), "given up: the program rests, no clock, no run");
        // the button: attempt 1 at once again
        match m.pressed(at + Duration::from_secs(60), Some("the video device is lost".into()), epoch) {
            Act::Resume { next } => assert_eq!(next, 1),
            other => panic!("the press runs attempt 1: {other:?}"),
        }
        // UP: an executor stands and a frame lands — the machine forgets the loss
        assert!(matches!(m.step(facts(None, epoch, at + Duration::from_secs(60))), Act::Rest));
        let mut f = facts(None, epoch, at + Duration::from_secs(60));
        f.frame_landed = true;
        assert!(matches!(m.step(f), Act::Rest));
        assert_eq!(m.state(), &State::Idle, "up: the machine forgets the loss");
        // a poison on the standing-again executor is a NEW loss: attempt 1 at once
        match m.step(facts(Some("the video device is lost"), epoch, at + Duration::from_secs(61))) {
            Act::Loss { .. } => {}
            other => panic!("a poison after UP is a new loss: {other:?}"),
        }
        // the callback's words REPLACING the compose's on the same executor (D6, t5002's shape):
        // the same loss told better — no new run, the attempt goes on
        assert!(matches!(m.step(facts(Some("t5002: the driver reset the device"), epoch, at + Duration::from_secs(61)), ), Act::Rest));
        assert_eq!(m.attempt_words(), Some(1));
    }

    /// No builder — no attempts (D2): the first loss gives up at once; a re-worded poison on
    /// the same executor does not run twice.
    #[test]
    fn no_builder_gives_up_at_once_and_the_reworded_poison_runs_nowhere() {
        let t0 = Instant::now();
        let mut m = VideoRecovery::new();
        match m.step(facts(Some("the video device is lost"), 3, t0)) {
            Act::Loss { .. } => {}
            other => panic!("the loss is seen: {other:?}"),
        }
        let act = m.gave_up_without_builder("the video device is lost".into());
        match act {
            Act::GivenUp { no_builder, .. } => assert!(no_builder),
            other => panic!("no builder: {other:?}"),
        }
        assert!(matches!(m.step(facts(Some("t5002: the driver reset the device"), 3, t0 + Duration::from_secs(1))), Act::Rest), "the re-worded poison is the same loss");
        // the source's words: the three kinds of D1's Display, and the callback's message
        assert!(matches!(source_of("the video device is lost"), Source::Lost));
        assert!(matches!(source_of("the frame was refused (map): no"), Source::Refused));
        assert!(matches!(source_of("a rule of the API was broken by the frame: no"), Source::Validation));
        assert!(matches!(source_of("the driver reset the device"), Source::Lost), "the callback's message has no prefix");
        assert_eq!(one_line("the words\nthe rest"), "the words");
    }

    /// The executor taken away while an attempt runs fails it; the press with no poison is the
    /// caller's door (no device at all), not a run.
    #[test]
    fn the_executor_gone_fails_the_attempt_and_the_press_without_poison_runs_nothing() {
        let t0 = Instant::now();
        let mut m = VideoRecovery::new();
        assert!(matches!(m.step(facts(Some("lost"), 1, t0)), Act::Loss { .. }));
        let mut f = facts(None, 1, t0 + Duration::from_millis(10));
        f.missing = true;
        f.stands = false;
        match m.step(f) {
            Act::Failed { failed, next, .. } => assert_eq!((failed, next), (1, 2)),
            other => panic!("the executor is gone: {other:?}"),
        }
        let mut m2 = VideoRecovery::new();
        assert!(matches!(m2.pressed(t0, None, 0), Act::Rest), "no poison: no run from the press");
        assert_eq!(m2.state(), &State::Idle);
    }
}

#[cfg(test)]
mod block_tests {
    //! t4663 (video-device-recovery D5, task 1.5): the block has every line for each of the
    //! three sources; the memory comes from the ledger, the work in flight from the actors.
    //! t4672 (D12, task 1.14): the stand-in read in one place — `lost-after`, `lost-for`, `none`,
    //! a wrong value says why.

    use super::*;

    fn facts_for(reason: &str, role: &'static str) -> BlockFacts {
        BlockFacts {
            role,
            reason: reason.to_string(),
            loss_n: 4,
            adapter: Some("NVIDIA GeForce RTX 3060 (DiscreteGpu, Vulkan, 10de:2503)".into()),
            driver: "595.71.05".into(),
            memory: "Kept 1.2 GiB, History 0 GiB, Frames 0.6 GiB — budget 4.0 GiB, free 1.8 GiB".into(),
            in_flight:
                "offline-engine (working, 118 ms); the preview: playing at 0:12:05.200; an export: none; a wand pass: none"
                    .into(),
            errors_before: "display 3 — the last on preview: nothing".into(),
            attempt: 1,
        }
    }

    #[test]
    fn t4663_the_block_has_every_line_for_each_source() {
        for (reason, kind) in [
            ("the video device is lost", "lost"),
            ("the frame was refused (map): the slot's map did not stand", "refused"),
            ("a rule of the API was broken by the frame: the uniform was wrong", "validation"),
        ] {
            let b = loss_block(&facts_for(reason, kt_gpu::errors::role::PREVIEW));
            let mut lines = b.lines();
            assert_eq!(lines.next(), Some("--- the video device ---"), "{kind}: no heading");
            assert!(b.contains("time: "), "{kind}: no time line");
            assert!(b.contains("role: preview"), "{kind}: no role line");
            let source = b.lines().find(|l| l.starts_with("source: ")).unwrap_or_else(|| panic!("{kind}: no source line"));
            assert!(source.starts_with(&format!("source: {kind} — ")), "{kind}: the source line does not name the kind: {source}");
            assert!(source.contains(one_line(reason).as_str()), "{kind}: the source line lost the reason's words: {source}");
            assert!(
                b.contains("adapter: NVIDIA GeForce RTX 3060 (DiscreteGpu, Vulkan, 10de:2503)"),
                "{kind}: no adapter line"
            );
            assert!(b.contains("driver: 595.71.05"), "{kind}: no driver line");
            assert!(b.contains("program: "), "{kind}: no program line");
            assert!(b.contains("kernel "), "{kind}: no kernel word");
            assert!(
                b.contains("memory on device: Kept 1.2 GiB") && b.contains("free 1.8 GiB"),
                "{kind}: the memory line is not the ledger's: {b}"
            );
            assert!(
                b.contains("in flight: offline-engine (working, 118 ms)") && b.contains("the preview: playing at 0:12:05.200"),
                "{kind}: the in-flight line is not the actors': {b}"
            );
            assert!(
                b.contains("errors before: display 3 — the last on preview: nothing"),
                "{kind}: no errors-before line: {b}"
            );
            assert!(b.contains("attempt: 1 of 5"), "{kind}: no attempt line");
            assert!(b.contains("loss n: 4"), "{kind}: the loss's number is not named");
        }
    }

    #[test]
    fn t4672_the_stand_in_is_parsed_in_one_place() {
        assert_eq!(parse_stand_in("none"), StandIn::None, "none as before");
        // NO variable is no stand-in: `take_video_gpu` hands an unset variable as "" — and an
        // empty export means nothing too. Until 2026-12-31 "" read as a bad value, and every
        // start without the variable said «No video device, the picture and the render are off»
        // over a standing picture (the finish run of fc58ef3a9: wand_flow red twice on it)
        assert_eq!(parse_stand_in(""), StandIn::None, "no variable, no stand-in — never a bell");
        assert_eq!(parse_stand_in("lost-after=120"), StandIn::LostAfter(120));
        assert_eq!(parse_stand_in("lost-for=5"), StandIn::LostFor(5));
        assert_eq!(parse_stand_in("lost-after=0"), StandIn::LostAfter(0));
        for bad in ["lost=x", "lost-after=abc", "lost-for=", "always"] {
            let parsed = parse_stand_in(bad);
            assert!(
                matches!(parsed, StandIn::Bad(ref why) if why.contains("KT_VIDEO_DEVICE")),
                "{bad}: the wrong value does not say why: {parsed:?}"
            );
        }
    }
}
