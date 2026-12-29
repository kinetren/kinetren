//! idle-cpu, stage 2: the UI never waits for a picture. The executor below holds its composite
//! until the test lets it go, so "does not wait" is a fact and not a clock: a call that waited for
//! it could never return.

use kt_engine::{FramePlan, GpuBackendInfo, GpuExecError, Player, VideoBackendStatus, VideoGpuExec};
use kt_media::synthetic::{AudioPattern, SyntheticSource};
use kt_model::*;
use kt_time::Tick;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;

/// A kernel that takes as long as the test says.
struct HeldExec {
    info: GpuBackendInfo,
    open: Mutex<bool>,
    cv: Condvar,
    started: AtomicU32,
}

impl HeldExec {
    fn new() -> Arc<HeldExec> {
        Arc::new(HeldExec {
            info: GpuBackendInfo { name: "held".into(), backend: "Test".into(), software: true, driver: String::new() },
            open: Mutex::new(false),
            cv: Condvar::new(),
            started: AtomicU32::new(0),
        })
    }

    fn release(&self) {
        *self.open.lock().unwrap() = true;
        self.cv.notify_all();
    }
}

impl VideoGpuExec for HeldExec {
    fn execute_into(&self, _p: &FramePlan<'_>, out: &mut Vec<u8>) -> Result<bool, GpuExecError> {
        self.started.fetch_add(1, Ordering::SeqCst);
        let mut g = self.open.lock().unwrap();
        while !*g {
            g = self.cv.wait(g).unwrap();
        }
        out.clear();
        out.extend_from_slice(&[1, 2, 3, 255]);
        Ok(true)
    }

    fn info(&self) -> &GpuBackendInfo {
        &self.info
    }
}

fn project() -> Project {
    let mut p = Project::new(ProjectSettings {
        fps: 25,
        width: 320,
        height: 180,
        sample_rate: 48000,
        pitch_engine: Default::default(),
        default_shape: Default::default(),
        conform: Default::default(),
        settings_explicit: true, precision: Default::default(),
    });
    p.media.push(MediaRef::new(MediaId(1), "src"));
    p
}

fn player() -> Player {
    let src = SyntheticSource::new(Tick(600_000), AudioPattern::Silence);
    Player::new(project(), vec![(MediaId(1), Box::new(src))]).0
}

fn wait_until(what: &str, mut cond: impl FnMut() -> bool) {
    let deadline = kt_time::test_deadline();
    while !cond() {
        assert!(std::time::Instant::now() < deadline, "{what}");
        std::thread::sleep(Duration::from_millis(2));
    }
}

/// Test t1840: with a composite stuck in its kernel, an ask, an edit and another ask all return;
/// the frame of the state the edit left is abandoned, the waiting asks collapse into the newest, and
/// only that one comes out.
#[test]
fn t1840_a_stuck_composite_holds_nobody() {
    let exec = HeldExec::new();
    let p = player();
    p.set_video_gpu(Some(exec.clone()));
    let first = p.ask_preview(Tick(0), None);
    wait_until("the composite never started", || exec.started.load(Ordering::SeqCst) == 1);
    assert!(p.take_composed(Duration::ZERO).is_none(), "nothing is finished");

    // everything here is what an Undo does, on the UI thread, while the kernel is stuck
    let mut edited = project();
    edited.settings.fps = 30;
    p.set_project(edited);
    // the build lands on the builder thread while the kernel is still stuck (edit-without-rebuild:
    // the UI hands the edit over and reads the last published renderer, it never builds one)
    wait_until("the edit never reached the renderer while the composite is stuck", || {
        p.video_grid().frame_step() == 3000
    });
    let mut last = first;
    for i in 1..5 {
        last = p.ask_preview(Tick(i * 3000), None);
    }
    assert!(p.missing_layers(Tick(0)).is_empty(), "a query of the renderer waits for nobody");

    exec.release();
    let mut got = None;
    wait_until("the last ask was never answered", || {
        got = p.take_composed(Duration::from_millis(5));
        got.is_some()
    });
    let done = got.unwrap();
    assert_eq!(done.seq, last, "a frame of a state the model has left came out");
    assert_eq!(done.t, Tick(4 * 3000));
    assert_eq!(done.rgba, vec![1, 2, 3, 255]);
    assert_eq!(exec.started.load(Ordering::SeqCst), 2, "the queue is one composite, not five");
}

/// Test t1840b: a finished frame wakes the UI, which has stopped asking for frames.
#[test]
fn t1840b_a_finished_frame_wakes_the_ui() {
    let exec = HeldExec::new();
    exec.release();
    let p = player();
    p.set_video_gpu(Some(exec));
    let woken = Arc::new(AtomicU32::new(0));
    let w = woken.clone();
    p.set_compose_wake(Arc::new(move || {
        w.fetch_add(1, Ordering::SeqCst);
    }));
    p.ask_preview(Tick(0), None);
    wait_until("no wake", || woken.load(Ordering::SeqCst) == 1);
    assert!(p.take_composed(Duration::ZERO).is_some());
}

/// A display executor that keeps every presented frame under one key, and whose memo answers only
/// when the test lets it: the engine's lock held by a composite.
struct KeptExec {
    info: GpuBackendInfo,
    keys_open: Mutex<bool>,
    cv: Condvar,
    asked: AtomicU32,
}

impl KeptExec {
    fn gate(&self, open: bool) {
        *self.keys_open.lock().unwrap() = open;
        self.cv.notify_all();
    }
}

impl VideoGpuExec for KeptExec {
    fn execute_into(&self, _p: &FramePlan<'_>, out: &mut Vec<u8>) -> Result<bool, GpuExecError> {
        out.clear();
        Ok(true)
    }

    fn info(&self) -> &GpuBackendInfo {
        &self.info
    }

    fn can_present(&self) -> bool {
        true
    }

    fn present(&self, _p: &FramePlan<'_>, _o: kt_engine::PresentOptions) -> Result<bool, GpuExecError> {
        Ok(true)
    }

    fn present_key(&self, _p: &FramePlan<'_>) -> Option<u64> {
        Some(7)
    }

    fn holds(&self, _key: u64) -> bool {
        self.asked.fetch_add(1, Ordering::SeqCst);
        let mut g = self.keys_open.lock().unwrap();
        while !*g {
            g = self.cv.wait(g).unwrap();
        }
        true
    }
}

/// Test t1843 (ui-never-waits): the bars' "plays without work" never waits for the executor or a
/// plan. With the executor's memo held, an edit leaves the kept moment stale: the bars' query
/// returns at once and says the check is pending, a new frame is asked, and the check runs on the
/// preview's thread when the memo answers.
#[test]
fn t1843_the_bars_never_wait_for_the_executor() {
    let exec = Arc::new(KeptExec {
        info: GpuBackendInfo { name: "kept".into(), backend: "Test".into(), software: true, driver: String::new() },
        keys_open: Mutex::new(true),
        cv: Condvar::new(),
        asked: AtomicU32::new(0),
    });
    let p = player();
    p.set_video_gpu(Some(exec.clone()));
    p.ask_preview(Tick(0), Some(kt_engine::PresentOptions::default()));
    let covers = |runs: &[std::ops::Range<i64>]| runs.iter().any(|r| r.start <= 0 && 0 < r.end);
    wait_until("the presented moment never reached the bars", || {
        let (runs, pending) = p.final_video_runs();
        !pending && covers(&runs)
    });

    // the memo stands, as the engine's lock does under a composite of seconds
    exec.gate(false);
    let asked = exec.asked.load(Ordering::SeqCst);
    let mut edited = project();
    edited.settings.width = 640;
    p.set_project(edited);
    let (runs, pending) = p.final_video_runs();
    assert!(pending && !covers(&runs), "a moment presented before the edit is still drawn as kept");
    wait_until("the check never started on the preview's thread", || exec.asked.load(Ordering::SeqCst) > asked);
    // the preview's thread now stands in the memo; everything the UI does goes on
    for _ in 0..3 {
        let (_, pending) = p.final_video_runs();
        assert!(pending);
        p.ask_preview(Tick(0), Some(kt_engine::PresentOptions::default()));
    }
    exec.gate(true);
    wait_until("the kept moment was never checked against the edit", || {
        let (runs, pending) = p.final_video_runs();
        !pending && covers(&runs)
    });
}

/// An executor that panics on its first composite.
struct PanicsOnce {
    inner: Arc<HeldExec>,
    first: std::sync::atomic::AtomicBool,
}

impl VideoGpuExec for PanicsOnce {
    fn execute_into(&self, p: &FramePlan<'_>, out: &mut Vec<u8>) -> Result<bool, GpuExecError> {
        if self.first.swap(false, Ordering::SeqCst) {
            panic!("t3723: a composite that panics");
        }
        self.inner.execute_into(p, out)
    }

    fn info(&self) -> &GpuBackendInfo {
        self.inner.info()
    }
}

/// Test t3723 (one-process-tests): a composite that panics is a frame without a picture; the preview's
/// thread answers it and composes the next one. It died, and no frame came for the rest of the run.
#[test]
fn t3723_a_composite_that_panics_does_not_end_the_preview() {
    let inner = HeldExec::new();
    inner.release();
    let p = player();
    p.set_video_gpu(Some(Arc::new(PanicsOnce { inner, first: std::sync::atomic::AtomicBool::new(true) })));
    let answer = |at: Tick| {
        let seq = p.ask_preview(at, None);
        let mut got = None;
        wait_until("the ask was never answered", || {
            got = p.take_composed(Duration::from_millis(5)).filter(|c| c.seq == seq);
            got.is_some()
        });
        got.unwrap()
    };
    assert!(!answer(Tick(0)).complete, "the panicked composite is no picture");
    let next = answer(Tick(3600));
    assert_eq!(next.rgba, vec![1, 2, 3, 255], "the next frame is composed");
}

/// An executor holding one kept composite, compiling pipelines while the test says so.
struct WarmingExec {
    info: GpuBackendInfo,
    warming: std::sync::atomic::AtomicBool,
    reads: AtomicU32,
}

impl VideoGpuExec for WarmingExec {
    fn execute_into(&self, _p: &FramePlan<'_>, out: &mut Vec<u8>) -> Result<bool, GpuExecError> {
        out.clear();
        Ok(true)
    }

    fn info(&self) -> &GpuBackendInfo {
        &self.info
    }

    fn can_present(&self) -> bool {
        true
    }

    fn present_key(&self, _p: &FramePlan<'_>) -> Option<u64> {
        Some(7)
    }

    fn warming(&self) -> bool {
        self.warming.load(Ordering::SeqCst)
    }

    fn read_kept(&self, _key: u64, out: &mut Vec<u8>) -> Option<(u32, u32)> {
        self.reads.fetch_add(1, Ordering::SeqCst);
        *out = vec![9; 4];
        Some((1, 1))
    }
}

/// Test t3643 (found-defects 1151): a poster's read of the kept composite never waits on a display device that still
/// compiles pipelines — it gives nothing at once and reads nothing; any other kept read still reads the composite.
#[test]
fn t3643_a_posters_kept_read_gives_nothing_while_the_display_warms() {
    let exec = Arc::new(WarmingExec {
        info: GpuBackendInfo { name: "warming".into(), backend: "Test".into(), software: true, driver: String::new() },
        warming: std::sync::atomic::AtomicBool::new(false),
        reads: AtomicU32::new(0),
    });
    let p = player();
    p.set_video_gpu(Some(exec.clone()));
    wait_until("the kept composite was never read", || p.poster_picture_reader(Tick(0))().is_some());

    exec.warming.store(true, Ordering::SeqCst);
    let reads = exec.reads.load(Ordering::SeqCst);
    assert!(p.poster_picture_reader(Tick(0))().is_none(), "a poster's read went on while the display warms");
    assert_eq!(exec.reads.load(Ordering::SeqCst), reads, "the device was asked to read back");
    let pic = p.kept_picture_reader(Tick(0))().expect("any other kept read still reads the composite");
    assert_eq!((pic.w, pic.h), (1, 1));
}

/// Test t5000 (video-device-recovery D1, task 3.1): the poison's reason is the error's words a
/// person can read — the `Display`, never `{:?}`. A refused executor (the device alive) and a
/// lost one are two texts; the notice's `{0}` and the preview's place carry them. The executor
/// is [`kt_engine::testkit::LostGpu`], the one fake of task 3.3.
#[test]
fn t5000_the_poison_says_its_source_in_words() {
    let info = GpuBackendInfo { name: "lost".into(), backend: "Test".into(), software: true, driver: String::new() };
    // a refused frame: the device alive, the site's name and wgpu's words
    let p = player();
    p.set_video_gpu(Some(kt_engine::testkit::LostGpu::refusing(
        "read",
        "the slot's map did not stand",
        info.clone(),
    )));
    let mut out = Vec::new();
    p.compose_preview_into(Tick(0), &mut out);
    match p.video_backend() {
        VideoBackendStatus::Poisoned { reason, .. } => {
            assert!(
                reason.contains("the frame was refused (read)"),
                "the Display's words name the source: {reason}"
            );
            assert!(
                reason.contains("the slot's map did not stand"),
                "the site's own words ride along: {reason}"
            );
            assert!(!reason.contains("Refused {"), "never the Debug form: {reason}");
        }
        other => panic!("a refused executor poisons the player: {other:?}"),
    }
    assert!(!p.video_executor_ready(), "a poisoned executor is not ready");

    // a lost device: the other text
    let p = player();
    p.set_video_gpu(Some(kt_engine::testkit::LostGpu::device_lost(info)));
    let mut out = Vec::new();
    p.compose_preview_into(Tick(0), &mut out);
    match p.video_backend() {
        VideoBackendStatus::Poisoned { reason, .. } => {
            assert!(reason.contains("the video device is lost"), "the lost device's words: {reason}");
            assert!(!reason.contains("DeviceLost"), "never the Debug form: {reason}");
        }
        other => panic!("a lost executor poisons the player: {other:?}"),
    }
}

/// Test t5003 (video-device-recovery D6, task 3.2, the unit's own door — t5002 covers it from
/// kt-app's side): `Player::note_device_lost` writes the poison under the video lock and
/// nothing else, for a loss of the display's or the preview's device; another role's loss is
/// not this poison (the slow and the ahead executors are task 4.7's); a new message replaces
/// the old reason (the callback's words replace the compose's, D6); a new executor clears it.
#[test]
fn t5003_note_device_lost_poisons_the_display_s_and_the_preview_s_device_only() {
    let info = GpuBackendInfo { name: "p".into(), backend: "Test".into(), software: true, driver: String::new() };
    let p = player();
    // an executor stands, not poisoned
    p.set_video_gpu(Some(kt_engine::testkit::LostGpu::device_lost(info.clone())));
    assert!(matches!(p.video_backend(), VideoBackendStatus::Gpu(_)), "scene: the executor stands");
    assert!(p.video_executor_ready());
    // a loss of the PREVIEW's device, said by the callback: the poison's words are its message
    p.note_device_lost("preview", "t5003: the driver reset the device");
    match p.video_backend() {
        VideoBackendStatus::Poisoned { reason, .. } => {
            assert_eq!(reason, "t5003: the driver reset the device", "the callback's message, whole");
        }
        other => panic!("a preview loss poisons the player: {other:?}"),
    }
    assert!(!p.video_executor_ready(), "a poisoned executor is not ready");
    // a new message REPLACES the old reason (the callback's words replace the compose's, D6)
    p.note_device_lost("display", "t5003: the device was pulled out");
    match p.video_backend() {
        VideoBackendStatus::Poisoned { reason, .. } => {
            assert_eq!(reason, "t5003: the device was pulled out", "the newest loss's words stand");
        }
        other => panic!("a display loss poisons the player: {other:?}"),
    }
    // another role's loss is NOT this poison (the slow and the ahead executors are task 4.7's)
    p.note_device_lost("headless", "t5003: the offline device is gone");
    match p.video_backend() {
        VideoBackendStatus::Poisoned { reason, .. } => {
            assert_eq!(reason, "t5003: the device was pulled out", "a headless loss does not write the preview's poison");
        }
        other => panic!("the poison vanished: {other:?}"),
    }
    // the poison writes NOTHING else: the epoch does not move on it (the frame key stays)
    let epoch = p.video_gpu_epoch();
    p.note_device_lost("preview", "t5003: again");
    assert_eq!(p.video_gpu_epoch(), epoch, "the poison's write moved the epoch");
    // a new executor clears it: a new engine is a new attempt (found-defects 990's door)
    p.set_video_gpu(Some(kt_engine::testkit::LostGpu::device_lost(info)));
    assert!(matches!(p.video_backend(), VideoBackendStatus::Gpu(_)), "a new executor clears the poison");
    assert!(p.video_executor_ready());
}
