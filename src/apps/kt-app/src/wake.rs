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

/// A UI frame begins at `at` (`KtApp::ui`): the cadence counts from it.
pub fn frame_began(at: Instant) {
    FRAME_NS.store(since_epoch(at), Ordering::Relaxed);
}

/// The UI's frame period while something moves; `None` at rest. Set by every frame (`KtApp::ui`).
pub fn pace(period: Option<Duration>) {
    PACE_NS.store(period.map_or(0, |d| d.as_nanos() as u64), Ordering::Relaxed);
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

fn ask(c: &egui::Context, d: Duration) {
    if d.is_zero() { c.request_repaint() } else { c.request_repaint_after(d) }
}

/// A frame's own "draw again" (an ease still moving, a texture just filled): at once at rest, the next frame of
/// the cadence while something moves.
#[track_caller]
pub fn repaint(ctx: &egui::Context) {
    let d = paced(Duration::ZERO);
    if d.is_zero() { ctx.request_repaint() } else { ctx.request_repaint_after(d) }
}

/// A detached window's pass asks the main window to draw what it changed: on the cadence too while something moves.
pub fn repaint_root(ctx: &egui::Context) {
    let d = paced(Duration::ZERO);
    if d.is_zero() {
        ctx.request_repaint_of(egui::ViewportId::ROOT)
    } else {
        ctx.request_repaint_after_for(d, egui::ViewportId::ROOT)
    }
}

/// A result a person is waiting for.
pub fn now() {
    NEWS.fetch_add(1, Ordering::Relaxed);
    if let Some(c) = CTX.get() {
        ask(c, paced(Duration::ZERO));
    }
}

/// A frame after `d`, with no news.
pub fn later(d: Duration) {
    if let Some(c) = CTX.get() {
        ask(c, paced(d));
    }
}

/// One of many small results.
pub fn soon() {
    NEWS.fetch_add(1, Ordering::Relaxed);
    if let Some(c) = CTX.get() {
        ask(c, paced(SOON));
    }
}

/// Why the UI's frames ran, by the call that asked for each (egui's `repaint_causes`, `file:line` or its reason):
/// counted only for the live bench (found-defects 1177), whose dump names who drives the frames.
static CAUSES: Mutex<Vec<(String, u64)>> = Mutex::new(Vec::new());

/// Count this frame's causes (`KtApp::ui`, only with the live bench on).
pub fn note_causes(ctx: &egui::Context) {
    let causes = ctx.repaint_causes();
    let mut all = CAUSES.lock().unwrap_or_else(|e| e.into_inner());
    for c in causes {
        let key = if c.reason.is_empty() { format!("{}:{}", c.file, c.line) } else { format!("{}:{} {}", c.file, c.line, c.reason) };
        match all.iter_mut().find(|(k, _)| *k == key) {
            Some((_, n)) => *n += 1,
            None => all.push((key, 1)),
        }
    }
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
