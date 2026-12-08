//! kinetren patch (`KINETREN.md`, found-defects 1028): a floor between the frames the app's context ASKS for.
//!
//! egui's own animations (a floating scroll bar's fade, a window's fade) ask an immediate repaint every frame while they
//! run, and a delayed ask loses egui's predicted frame time; an app that paces its own asks to a cadence cannot pace
//! these. With a floor set, an asked frame comes no earlier than the last frame's start plus the floor. Input reaches the
//! window by its own events and is never held. No floor: upstream's behaviour.

use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

/// The floor in nanoseconds, 0 — none.
static FLOOR_NS: AtomicU64 = AtomicU64::new(0);
static LAST: Mutex<Option<Instant>> = Mutex::new(None);

/// Asked frames come no earlier than `floor` after the last one began (`None`: as asked).
pub fn set_floor(floor: Option<Duration>) {
    FLOOR_NS.store(floor.map_or(0, |d| (d.as_nanos() as u64).max(1)), Ordering::Release);
}

/// A frame began at `at` (the app calls it at the top of its `ui`).
pub fn frame_began(at: Instant) {
    *LAST.lock().unwrap_or_else(|e| e.into_inner()) = Some(at);
}

/// When a frame asked at `now` for `delay` is due.
pub fn due(now: Instant, delay: Duration) -> Instant {
    let asked = now + delay;
    let floor = FLOOR_NS.load(Ordering::Acquire);
    if floor == 0 {
        return asked;
    }
    match *LAST.lock().unwrap_or_else(|e| e.into_inner()) {
        Some(last) => asked.max(last + Duration::from_nanos(floor)),
        None => asked,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// With no floor a frame is due when asked; with one, an immediate ask waits for the floor after the last frame's
    /// start, and a later ask keeps its own time.
    #[test]
    fn a_floor_holds_an_asked_frame_to_the_cadence() {
        let t0 = Instant::now();
        set_floor(None);
        frame_began(t0);
        assert_eq!(due(t0 + Duration::from_millis(2), Duration::ZERO), t0 + Duration::from_millis(2));
        set_floor(Some(Duration::from_millis(16)));
        assert_eq!(due(t0 + Duration::from_millis(2), Duration::ZERO), t0 + Duration::from_millis(16));
        assert_eq!(due(t0 + Duration::from_millis(2), Duration::from_millis(40)), t0 + Duration::from_millis(42));
        set_floor(None);
    }
}
