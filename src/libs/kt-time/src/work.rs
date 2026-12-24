//! Work counters (idle-cpu; the rule "the program at rest costs nothing" in `CLAUDE.md`): how many
//! times the program did each kind of job, process-wide. Percent of a processor depends on the
//! machine; "composites on a pause" does not, and at rest every one of these stands still.
//!
//! A relaxed atomic add and nothing else: a counter must cost less than the guard it feeds, and
//! it steers nothing (invariant 11). It lives here because every crate that does the work depends
//! on this one.

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

/// One kind of job. Append only: the journal's LOAD record and the trace name them by [`Work::name`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(usize)]
pub enum Work {
    /// A UI frame ran.
    UiFrame,
    /// The preview's composite was asked of the executor.
    Composite,
    /// A command buffer went to a device, from any engine.
    DeviceSubmit,
    /// A request reached a decoder's queue.
    DecodeRequest,
    /// A decoder delivered a picture or an audio burst.
    Decoded,
    /// The prefetch thread ran a pass.
    PrefetchPass,
    /// The audio render thread filled the ring.
    AudioRender,
    /// A file thumbnail was ordered.
    ThumbOrder,
    /// An effect picker cell was rendered.
    FxThumb,
    /// A composition's preview job started.
    ReelJob,
    /// The timeline's events were laid out and painted.
    EventPass,
    /// The model took a real edit (input-without-work: a command that changed nothing is none).
    ModelEdit,
    /// The player took a whole new project: a clone and a wake of both engine threads.
    ProjectSwap,
    /// An audio or video renderer was built for a project: the price every swap pays on the
    /// audio render thread, the prefetch thread and the UI. On the owner's project of 1974
    /// events one audio build cost 447 ms; it ran on every mouse move and no counter saw it.
    EngineBuild,
    /// The audio render thread handed out a burst of the stored final mix (cached-range-plays):
    /// no decode, no effect ran for it.
    MixReplay,
    /// The preview showed a stored composite (cached-range-plays): no layer was composed.
    CompositeReplay,
    /// The scheduler started a job (one-scheduler): a thumbnail batch, an effect cell, a poster, a
    /// reel strip, an analysis, an index pass, a save, a media open.
    SchedJob,
    /// An event's fingerprint was computed (a new version of it): counted for the whole process — the cost
    /// meter's count is the computing thread's, and the first thread to ask computes it (found-defects 1108).
    EventFingerprint,
    /// A frame of a file's event followed by the wand's pass (wand-follow D9.10): read and stepped.
    WandFile,
    /// A frame of a composition's instance followed by the wand's pass: one sub-composite, one readback and the step.
    WandReel,
    /// The wand's pass built its renderer of the project: once per laying that has a composition's span.
    WandBuild,
}

impl Work {
    pub const ALL: [Work; 21] = [
        Work::UiFrame,
        Work::Composite,
        Work::DeviceSubmit,
        Work::DecodeRequest,
        Work::Decoded,
        Work::PrefetchPass,
        Work::AudioRender,
        Work::ThumbOrder,
        Work::FxThumb,
        Work::ReelJob,
        Work::EventPass,
        Work::ModelEdit,
        Work::ProjectSwap,
        Work::EngineBuild,
        Work::MixReplay,
        Work::CompositeReplay,
        Work::SchedJob,
        Work::EventFingerprint,
        Work::WandFile,
        Work::WandReel,
        Work::WandBuild,
    ];

    pub const fn name(self) -> &'static str {
        match self {
            Work::UiFrame => "ui_frames",
            Work::Composite => "composites",
            Work::DeviceSubmit => "device_submits",
            Work::DecodeRequest => "decode_requests",
            Work::Decoded => "decoded",
            Work::PrefetchPass => "prefetch_passes",
            Work::AudioRender => "audio_renders",
            Work::ThumbOrder => "thumb_orders",
            Work::FxThumb => "fx_thumbs",
            Work::ReelJob => "reel_jobs",
            Work::EventPass => "event_passes",
            Work::ModelEdit => "model_edits",
            Work::ProjectSwap => "project_swaps",
            Work::EngineBuild => "engine_builds",
            Work::MixReplay => "mix_replays",
            Work::CompositeReplay => "composite_replays",
            Work::SchedJob => "sched_jobs",
            Work::EventFingerprint => "event_fingerprints",
            Work::WandFile => "wand_file_frames",
            Work::WandReel => "wand_reel_frames",
            Work::WandBuild => "wand_builds",
        }
    }
}

static COUNTS: [AtomicU64; Work::ALL.len()] = [const { AtomicU64::new(0) }; Work::ALL.len()];
/// The nanoseconds the kinds that keep their time took (the wand's pass, wand-follow D9.10), the same order; `0` where
/// none is kept.
static TIMES: [AtomicU64; Work::ALL.len()] = [const { AtomicU64::new(0) }; Work::ALL.len()];

#[inline]
pub fn bump(w: Work) {
    add(w, 1);
}

#[inline]
pub fn add(w: Work, n: u64) {
    COUNTS[w as usize].fetch_add(n, Ordering::Relaxed);
    if PARKED.load(Ordering::Relaxed) {
        wake_watcher();
    }
}

/// Count `n` of `w` and add the time they took: for the kinds whose cost is asked as a number (the wand's pass, D9.4).
#[inline]
pub fn timed(w: Work, n: u64, d: std::time::Duration) {
    add(w, n);
    TIMES[w as usize].fetch_add(d.as_nanos() as u64, Ordering::Relaxed);
}

/// A watcher parked until work moves (one-scheduler: the load watch at rest, row 122).
static PARKED: AtomicBool = AtomicBool::new(false);
static WATCHER: Mutex<Option<std::thread::Thread>> = Mutex::new(None);

#[cold]
fn wake_watcher() {
    if PARKED.swap(false, Ordering::AcqRel)
        && let Some(t) = WATCHER.lock().unwrap_or_else(|e| e.into_inner()).as_ref()
    {
        t.unpark();
    }
}

/// Park this thread until any counter moves: no clock. The counter that wakes it costs its
/// bumper one relaxed load while nobody is parked.
pub fn park_until_work() {
    *WATCHER.lock().unwrap_or_else(|e| e.into_inner()) = Some(std::thread::current());
    PARKED.store(true, Ordering::SeqCst);
    while PARKED.load(Ordering::Acquire) {
        std::thread::park();
    }
}

/// The running total of one kind.
pub fn count(w: Work) -> u64 {
    COUNTS[w as usize].load(Ordering::Relaxed)
}

/// The running totals, in the order of [`Work::ALL`].
pub fn totals() -> [u64; Work::ALL.len()] {
    std::array::from_fn(|i| COUNTS[i].load(Ordering::Relaxed))
}

/// The nanoseconds each kind took, in the order of [`Work::ALL`]: kept by [`timed`] alone.
pub fn times() -> [u64; Work::ALL.len()] {
    std::array::from_fn(|i| TIMES[i].load(Ordering::Relaxed))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Test t2241 (one-scheduler, row 122): a watcher parked until work moves stays parked while
    /// nothing is counted and wakes at the first count.
    #[test]
    fn t2241_a_parked_watcher_wakes_on_work_only() {
        let woke = std::sync::Arc::new(AtomicBool::new(false));
        let w = woke.clone();
        let h = std::thread::spawn(move || {
            park_until_work();
            w.store(true, Ordering::Release);
        });
        while !PARKED.load(Ordering::Acquire) {
            std::thread::yield_now();
        }
        // other tests of this binary count work too: the watcher may wake, but only for a count
        let before = totals();
        std::thread::sleep(std::time::Duration::from_millis(300));
        if woke.load(Ordering::Acquire) {
            assert_ne!(totals(), before, "the watcher woke with nothing counted");
        }
        bump(Work::SchedJob);
        h.join().unwrap();
        assert!(woke.load(Ordering::Acquire));
    }

    /// Test t4810 (wand-follow D9.10): a kind that keeps its time counts its units and their nanoseconds together — the
    /// idle check's meter and D9.4's numbers read both; a kind that keeps none shows no time.
    #[test]
    fn t4810_a_timed_kind_counts_its_units_and_their_time() {
        let (c0, t0) = (count(Work::WandReel), times());
        timed(Work::WandReel, 3, std::time::Duration::from_millis(2));
        assert_eq!(count(Work::WandReel), c0 + 3, "the units were not counted");
        assert!(times()[Work::WandReel as usize] >= t0[Work::WandReel as usize] + 2_000_000, "the time was not kept");
        bump(Work::UiFrame);
        assert_eq!(times()[Work::UiFrame as usize], 0, "a kind that keeps no time shows one");
    }
}
