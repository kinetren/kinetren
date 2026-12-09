//! Waking the UI from a background thread (idle-cpu).
//!
//! The program at rest draws nothing, so nothing polls. A thread that has something to show says
//! so here; a clock the UI itself runs on is `KtApp::rest_wake`. Egui keeps the earliest repaint it
//! was asked for, so a storm of `soon` is one frame per [`SOON`].
//!
//! While something moves (a play), the UI draws at the play's frame rate and no faster (found-defects 1177):
//! [`pace`] names the period, and every wake, and every repaint a frame asks through [`repaint`], lands on the
//! next frame of that cadence instead of starting one of its own. A picture composed between two frames is shown
//! by the next; a screen with no vsync (a virtual one, llvmpipe) drew one frame per wake, ~460 a second.

use eframe::egui;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

/// What a stream of small results waits for: a thumbnail storm must not become a frame storm.
pub const SOON: Duration = Duration::from_millis(120);

static CTX: OnceLock<egui::Context> = OnceLock::new();
/// Every wake so far: something a frame may show has changed behind its back.
static NEWS: AtomicU64 = AtomicU64::new(0);

/// The count of wakes: a frame that kept something from an earlier frame asks this first.
pub fn news() -> u64 {
    // the harness's apps share a process, and another test's thread is no news to this one
    if cfg!(test) { 0 } else { NEWS.load(Ordering::Relaxed) }
}

/// Every wake so far, in a test too: a test that owns its process asks whether a waiter woke the UI (t4124).
#[cfg(test)]
pub fn count() -> u64 {
    NEWS.load(Ordering::Relaxed)
}

/// One context for the life of the process (`app::run`); the harness has none and steps by itself.
pub fn install(ctx: &egui::Context) {
    let _ = CTX.set(ctx.clone());
}

/// The play's frame period in nanoseconds; 0 is no pace (the program at rest wakes at once).
static PACE_NS: AtomicU64 = AtomicU64::new(0);
/// When the last UI frame began, in nanoseconds since [`epoch`].
static FRAME_NS: AtomicU64 = AtomicU64::new(0);

fn epoch() -> Instant {
    static E: OnceLock<Instant> = OnceLock::new();
    *E.get_or_init(Instant::now)
}

fn since_epoch(t: Instant) -> u64 {
    t.saturating_duration_since(epoch()).as_nanos() as u64
}

/// A UI frame begins at `at` (`KtApp::ui`): the cadence counts from it, egui's own asks too (`eframe::pace`).
pub fn frame_began(at: Instant) {
    FRAME_NS.store(since_epoch(at), Ordering::Relaxed);
    eframe::pace::frame_began(at);
}

/// The UI's frame period while something moves; `None` at rest. Set by every frame (`KtApp::ui`). The vendored eframe
/// holds egui's own asks to it (found-defects 1028): a floating scroll bar's fade asked a frame at once on every frame it
/// ran, ~40 back to back while playing.
pub fn pace(period: Option<Duration>) {
    PACE_NS.store(period.map_or(0, |d| d.as_nanos() as u64), Ordering::Relaxed);
    eframe::pace::set_floor(period);
}

/// How long a repaint asked `d` from `now` waits: no sooner than one period after the last frame began.
pub fn paced_at(d: Duration, now: Instant, pace_ns: u64, frame_ns: u64) -> Duration {
    if pace_ns == 0 {
        return d;
    }
    let next = Duration::from_nanos(frame_ns.saturating_add(pace_ns).saturating_sub(since_epoch(now)));
    d.max(next)
}

fn paced(d: Duration) -> Duration {
    paced_at(d, Instant::now(), PACE_NS.load(Ordering::Relaxed), FRAME_NS.load(Ordering::Relaxed))
}

#[track_caller]
fn ask(c: &egui::Context, d: Duration) {
    after(c, d)
}

/// A frame `d` from now, AS ASKED. egui takes its predicted frame time (`predicted_dt`, 1/60 s) off every delayed
/// request, "less likely to overshoot": the play's 16 ms cadence became 0, and on a screen with no vsync the frames
/// ran back to back, as fast as each was cheap (~460 a second under the full live run, found-defects 1177). The
/// prediction is added back, so the frame begins `d` from now.
#[track_caller]
pub fn after(ctx: &egui::Context, d: Duration) {
    // At rest a frame at once is egui's double repaint ("each request results in two repaints, just to give some things
    // time to settle"). While something moves the next frame of the cadence is enough: a zero there (a frame longer than
    // the period) drew one more frame right behind each, ~30 of 80 a second within 8 ms of the one before under a
    // writing loop (found-defects 1182). A delayed ask sets no second repaint, and with the prediction added back it is
    // a frame at once.
    if d.is_zero() && PACE_NS.load(Ordering::Relaxed) == 0 {
        ctx.request_repaint()
    } else {
        ctx.request_repaint_after(d + predicted(ctx))
    }
}

/// egui's predicted frame time, which it takes off a delayed request.
fn predicted(ctx: &egui::Context) -> Duration {
    Duration::try_from_secs_f32(ctx.input(|i| i.predicted_dt)).unwrap_or_default()
}

/// The next frame of the cadence while something moves: one period after this frame BEGAN (`frame_began`), so a frame
/// that took long is followed sooner, and the rate is the period's, not the period plus the frame.
pub fn cadence() -> Duration {
    paced(Duration::ZERO)
}

/// A frame's own "draw again" (an ease still moving, a texture just filled): at once at rest, the next frame of
/// the cadence while something moves.
#[track_caller]
pub fn repaint(ctx: &egui::Context) {
    after(ctx, paced(Duration::ZERO))
}

/// A detached window's pass asks the main window to draw what it changed: on the cadence too while something moves.
#[track_caller]
pub fn repaint_root(ctx: &egui::Context) {
    let d = paced(Duration::ZERO);
    if d.is_zero() && PACE_NS.load(Ordering::Relaxed) == 0 {
        ctx.request_repaint_of(egui::ViewportId::ROOT)
    } else {
        ctx.request_repaint_after_for(d + predicted(ctx), egui::ViewportId::ROOT)
    }
}

/// A result a person is waiting for.
#[track_caller]
pub fn now() {
    NEWS.fetch_add(1, Ordering::Relaxed);
    if let Some(c) = CTX.get() {
        ask(c, paced(Duration::ZERO));
    }
}

/// A frame after `d`, with no news.
#[track_caller]
pub fn later(d: Duration) {
    if let Some(c) = CTX.get() {
        ask(c, paced(d));
    }
}

/// One of many small results.
#[track_caller]
pub fn soon() {
    NEWS.fetch_add(1, Ordering::Relaxed);
    if let Some(c) = CTX.get() {
        ask(c, paced(SOON));
    }
}

/// A play's UI frames that no input started, at most this many in a second (the 16 ms cadence is ~62); the live bench
/// counts the seconds above it on every scenario (spec-engine's N1 on found-defects 1177).
pub const PLAY_FRAMES_MAX: u64 = 75;
/// The second being counted (its start, its frames), the seconds above [`PLAY_FRAMES_MAX`], the most frames in one.
static PLAY_SECOND: Mutex<(Option<Instant>, u64)> = Mutex::new((None, 0));
static PLAY_OVER: AtomicU64 = AtomicU64::new(0);
static PLAY_MOST: AtomicU64 = AtomicU64::new(0);
/// egui's extra passes of a frame, and the play's frames with no input that began within 8 ms of the one before.
static EXTRA_PASSES: AtomicU64 = AtomicU64::new(0);
static QUICK_FRAMES: AtomicU64 = AtomicU64::new(0);
static LAST_FRAME: Mutex<Option<Instant>> = Mutex::new(None);
/// Who asked the frames of the second being counted, and of the worst second above [`PLAY_FRAMES_MAX`] (its frames, its
/// causes): a red names the askers of THAT second, not the whole run's (the render_cache red of stage 28 had only totals).
static SECOND_CAUSES: Mutex<Vec<(String, u64)>> = Mutex::new(Vec::new());
static WORST_SECOND: Mutex<(u64, Vec<(String, u64)>)> = Mutex::new((0, Vec::new()));

fn tally(all: &mut Vec<(String, u64)>, key: &str) {
    match all.iter_mut().find(|(k, _)| k == key) {
        Some((_, n)) => *n += 1,
        None => all.push((key.to_string(), 1)),
    }
}

/// A UI frame began at `at` (`KtApp::ui`, only with the live bench on): counted into its second of play when playing and
/// no input started it, with the frame's `causes` (`note_causes`). A pause ends the second uncounted (a part of one says
/// nothing about the rate).
pub fn note_play_frame(at: Instant, playing: bool, input: bool, pass: usize, causes: &[String]) {
    if pass > 0 {
        // egui's second pass of one frame (a discard): not a frame of its own
        EXTRA_PASSES.fetch_add(1, Ordering::Relaxed);
        return;
    }
    let mut sec = PLAY_SECOND.lock().unwrap_or_else(|e| e.into_inner());
    let gap = LAST_FRAME.lock().unwrap_or_else(|e| e.into_inner()).replace(at).map(|l| at.saturating_duration_since(l));
    if playing && !input && gap.is_some_and(|g| g < Duration::from_millis(8)) {
        QUICK_FRAMES.fetch_add(1, Ordering::Relaxed);
    }
    let mut asked = SECOND_CAUSES.lock().unwrap_or_else(|e| e.into_inner());
    if !playing {
        *sec = (None, 0);
        asked.clear();
        return;
    }
    match sec.0 {
        Some(start) if at.saturating_duration_since(start) < Duration::from_secs(1) => {}
        Some(_) => {
            PLAY_MOST.fetch_max(sec.1, Ordering::Relaxed);
            if sec.1 > PLAY_FRAMES_MAX {
                PLAY_OVER.fetch_add(1, Ordering::Relaxed);
                let mut worst = WORST_SECOND.lock().unwrap_or_else(|e| e.into_inner());
                if sec.1 > worst.0 {
                    *worst = (sec.1, std::mem::take(&mut *asked));
                }
            }
            asked.clear();
            *sec = (Some(at), 0);
        }
        None => {
            asked.clear();
            *sec = (Some(at), 0);
        }
    }
    if !input {
        sec.1 += 1;
        for c in causes {
            tally(&mut asked, c);
        }
    }
}

/// The askers of the worst second of play above [`PLAY_FRAMES_MAX`], most first (empty when none was).
pub fn worst_second_causes() -> Vec<(String, u64)> {
    let mut all = WORST_SECOND.lock().unwrap_or_else(|e| e.into_inner()).1.clone();
    all.sort_by_key(|c| std::cmp::Reverse(c.1));
    all
}

/// The seconds of play above [`PLAY_FRAMES_MAX`] so far, and the most frames one second had.
pub fn play_frames() -> (u64, u64, u64, u64) {
    (
        PLAY_OVER.load(Ordering::Relaxed),
        PLAY_MOST.load(Ordering::Relaxed),
        EXTRA_PASSES.load(Ordering::Relaxed),
        QUICK_FRAMES.load(Ordering::Relaxed),
    )
}

/// Why the UI's frames ran, by the call that asked for each (egui's `repaint_causes`, `file:line` or its reason):
/// counted only for the live bench (found-defects 1177), whose dump names who drives the frames.
static CAUSES: Mutex<Vec<(String, u64)>> = Mutex::new(Vec::new());

/// Count this frame's causes (`KtApp::ui`, only with the live bench on); the frame's own, for its second of play.
pub fn note_causes(ctx: &egui::Context) -> Vec<String> {
    let keys: Vec<String> = ctx
        .repaint_causes()
        .iter()
        .map(|c| if c.reason.is_empty() { format!("{}:{}", c.file, c.line) } else { format!("{}:{} {}", c.file, c.line, c.reason) })
        .collect();
    let mut all = CAUSES.lock().unwrap_or_else(|e| e.into_inner());
    for k in &keys {
        tally(&mut all, k);
    }
    keys
}

/// The counted causes, most first.
pub fn causes() -> Vec<(String, u64)> {
    let mut all = CAUSES.lock().unwrap_or_else(|e| e.into_inner()).clone();
    all.sort_by_key(|c| std::cmp::Reverse(c.1));
    all
}

#[cfg(test)]
mod pace_tests {
    use super::*;

    /// t3670 (found-defects 1177): while something moves, a wake or a frame's own repaint lands on the next frame of
    /// the cadence, one period after the last frame began, instead of starting a frame of its own; a later ask keeps
    /// its own time, and at rest nothing waits.
    #[test]
    fn t3670_a_wake_while_playing_waits_for_the_next_frame_of_the_cadence() {
        let ms = |n: u64| Duration::from_millis(n);
        let began = epoch() + ms(1000);
        let frame_ns = since_epoch(began);
        let pace = ms(16).as_nanos() as u64;
        // a picture composed 4 ms into the frame: shown by the frame 16 ms after this one began, not at once
        let d = paced_at(Duration::ZERO, began + ms(4), pace, frame_ns);
        assert_eq!(d, ms(12), "a wake 4 ms into a 16 ms cadence waits 12 ms");
        // a burst of wakes in the same period all land on that one frame
        assert_eq!(paced_at(Duration::ZERO, began + ms(10), pace, frame_ns), ms(6));
        // past the period: at once
        assert_eq!(paced_at(Duration::ZERO, began + ms(20), pace, frame_ns), Duration::ZERO);
        // an ask for later than the cadence keeps its own time (a thumbnail storm's 120 ms)
        assert_eq!(paced_at(SOON, began + ms(4), pace, frame_ns), SOON);
        // at rest no pace: a wake is a frame at once
        assert_eq!(paced_at(Duration::ZERO, began + ms(4), 0, frame_ns), Duration::ZERO);
    }
}

#[cfg(test)]
mod after_tests {
    use super::*;
    use std::sync::Arc;

    /// t3676 (found-defects 1177, the ~460): egui takes its predicted frame time (1/60 s) off every delayed repaint, so
    /// a 16 ms ask reached the window as 0 and a play's frames ran back to back. `wake::after` adds it back: the delay
    /// the integration is told is the one asked, and a zero stays a frame at once.
    #[test]
    fn t3676_a_delayed_repaint_reaches_the_window_as_asked() {
        let ctx = egui::Context::default();
        let told = Arc::new(Mutex::new(Vec::<Duration>::new()));
        let t = told.clone();
        ctx.set_request_repaint_callback(move |info| t.lock().unwrap().push(info.delay));
        // a pass, so the context has its input (and its prediction) as a window's has
        // passes until the context's own first repaints are spent, so a later ask is the one told
        for _ in 0..3 {
            ctx.run_ui(egui::RawInput::default(), |_| {}).textures_delta.clear();
        }
        told.lock().unwrap().clear();
        let ask = Duration::from_millis(16);
        ctx.request_repaint_after(ask);
        let bare = told.lock().unwrap().last().copied().expect("egui told the window");
        assert!(bare + Duration::from_millis(10) < ask, "egui's subtraction is gone; {bare:?} for {ask:?}: drop the fix");
        let ctx = egui::Context::default();
        let told = Arc::new(Mutex::new(Vec::<Duration>::new()));
        let t = told.clone();
        ctx.set_request_repaint_callback(move |info| t.lock().unwrap().push(info.delay));
        // passes until the context's own first repaints are spent, so a later ask is the one told
        for _ in 0..3 {
            ctx.run_ui(egui::RawInput::default(), |_| {}).textures_delta.clear();
        }
        told.lock().unwrap().clear();
        after(&ctx, ask);
        let got = told.lock().unwrap().last().copied().expect("egui told the window");
        assert!(got.abs_diff(ask) < Duration::from_millis(1), "a 16 ms ask reached the window as {got:?}");
    }
}

#[cfg(test)]
mod single_tests {
    use super::*;

    /// t3684 (found-defects 1182): while something moves, a frame asked at once is ONE frame. egui answers an immediate ask
    /// with two repaints; at the play's cadence a frame longer than the period asked a zero every frame, and each drew a
    /// second frame right behind it (the finish of stage 28: 80 frames in a second, 30 of them within 8 ms of the one
    /// before). At rest the double repaint stays.
    #[test]
    fn t3684_a_frame_at_once_while_playing_is_one_frame() {
        // the pace is the process's (and the vendored eframe's floor with it): t3670 and t4632 set it too
        crate::alone::own_process!();
        let pass = |ctx: &egui::Context| ctx.run_ui(egui::RawInput::default(), |_| {}).textures_delta.clear();
        let ctx = egui::Context::default();
        for _ in 0..3 {
            pass(&ctx);
        }
        // at rest: the second repaint is still asked after the first pass
        after(&ctx, Duration::ZERO);
        pass(&ctx);
        assert!(ctx.has_requested_repaint(), "scene guard: at rest egui repaints twice");
        for _ in 0..3 {
            pass(&ctx);
        }
        // at the cadence: one frame, nothing asked after it
        pace(Some(Duration::from_millis(16)));
        after(&ctx, Duration::ZERO);
        pace(None);
        assert!(ctx.has_requested_repaint(), "the frame was not asked");
        pass(&ctx);
        assert!(!ctx.has_requested_repaint(), "a frame at once while playing drew a second frame behind it");
    }

    /// t4632 (found-defects 1028; spec-engine's M1 on be550dc2): the vendored eframe's floor holds the frames egui asks
    /// for itself to the play's cadence. A fade (`animate_bool`) asks a frame at once on every frame it runs; with the
    /// app's pace set, the frame it asks is due no earlier than one period after the frame began, and a later ask keeps
    /// its own time; at rest it is due when asked. `wake::pace` and `wake::frame_began` are what set the floor.
    #[test]
    fn t4632_egui_s_own_asks_wait_for_the_cadence_while_playing() {
        // the pace and the floor are the process's: t3670 and t3684 set them too
        crate::alone::own_process!();
        let period = Duration::from_millis(16);
        // the floor's arithmetic
        let t0 = Instant::now();
        eframe::pace::set_floor(None);
        eframe::pace::frame_began(t0);
        assert_eq!(eframe::pace::due(t0 + Duration::from_millis(2), Duration::ZERO), t0 + Duration::from_millis(2));
        eframe::pace::set_floor(Some(period));
        assert_eq!(eframe::pace::due(t0 + Duration::from_millis(2), Duration::ZERO), t0 + period);
        assert_eq!(eframe::pace::due(t0 + Duration::from_millis(2), Duration::from_millis(40)), t0 + Duration::from_millis(42));
        // egui's own ask: a fade under way asks its next frame through the context's repaint callback
        let asked = std::sync::Arc::new(std::sync::Mutex::new(Vec::<Duration>::new()));
        let ctx = egui::Context::default();
        let sink = asked.clone();
        ctx.set_request_repaint_callback(move |info| sink.lock().unwrap().push(info.delay));
        let fade = |ctx: &egui::Context, on: bool| {
            ctx.run_ui(egui::RawInput::default(), |ui| {
                ui.ctx().animate_bool(egui::Id::new("t4632.fade"), on);
            })
            .textures_delta
            .clear();
        };
        fade(&ctx, false);
        fade(&ctx, false);
        asked.lock().unwrap().clear();
        // playing: the app sets its pace and marks the frame's start, as `KtApp::ui` does
        let began = Instant::now();
        pace(Some(period));
        frame_began(began);
        fade(&ctx, true);
        let delays = asked.lock().unwrap().clone();
        assert!(delays.contains(&Duration::ZERO), "scene guard: the fade asked no frame at once: {delays:?}");
        assert!(eframe::pace::due(Instant::now(), Duration::ZERO) >= began + period, "egui's ask was not held to the cadence");
        // at rest nothing is held
        pace(None);
        let now = Instant::now();
        assert_eq!(eframe::pace::due(now, Duration::ZERO), now, "at rest an ask waited");
    }
}
