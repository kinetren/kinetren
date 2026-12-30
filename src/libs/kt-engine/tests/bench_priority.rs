//! t3638 (deadline-thread-priority D2; spec-engine's reading of the owner check 3.3): the preview bench's output clock
//! stands for the sound callback's thread and asks what the app asks for that thread. It asked nothing, so under a load
//! `kt-cli preview` gave the same numbers for `KT_THREAD_PRIORITY=nice` and `all`: the bench's own clock starved in both.
//! A file of its own: the host is installed once per process.

use kt_engine::Player;
use kt_engine::preview_bench::{BenchOptions, play_range};
use kt_media::synthetic::{AudioPattern, SyntheticSource};
use kt_model::*;
use kt_time::Tick;
use kt_time::prio::{Got, Prio, Want};
use std::sync::Mutex;

/// What the host was asked: (want, the asking thread's id).
static ASKED: Mutex<Vec<(Want, std::thread::ThreadId)>> = Mutex::new(Vec::new());

struct Recording;
impl Prio for Recording {
    fn ask(&self, want: Want, _tid: Option<i64>) -> Got {
        ASKED.lock().unwrap().push((want, std::thread::current().id()));
        Got::Granted { by: "test", level: 7 }
    }
}

#[test]
fn t3638_the_bench_clock_asks_for_the_device_priority() {
    kt_plugins_builtin::install();
    kt_time::prio::install(&Recording);
    let mut p = Project::new(ProjectSettings {
        fps: 30,
        width: 320,
        height: 180,
        sample_rate: 48000,
        pitch_engine: Default::default(),
        default_shape: Default::default(),
        conform: Default::default(),
        settings_explicit: false, precision: Default::default(),
    });
    p.media.push(MediaRef::new(MediaId(1), "synth:sine"));
    p.clips.push(ClipEvent {
        role: None, holds: Vec::new(),
        trackers: Vec::new(),
        r#gen: None,
        gen_auto: Vec::new(),
        gen_source: None,
        overrides: Vec::new(),
        geometry: Default::default(),
        geometry_pos: 0,
        geometry_auto: Vec::new(),
        masks: Default::default(),
        id: ClipId(1),
        link_group: None,
        kind: ClipKind::Audio,
        lane: 0,
        start: Tick::ZERO,
        duration: Tick(90_000 * 4),
        source_in: Tick::ZERO,
        media: MediaId(1),
        gain_db: 0.0,
        reversed: false,
        fx_bypass: vec![],
        fx_auto: vec![],
        fx: vec![],
        opacity: 1.0,
        fx_off: false,
        fx_in: Vec::new(),
    });
    p.ensure_tracks(LaneKind::Audio, 1);
    p.validate().expect("scene guard: the project is legal");
    let (player, ring) = Player::new(
        p,
        vec![(MediaId(1), Box::new(SyntheticSource::new(Tick(90_000 * 3600), AudioPattern::Sine { hz: 330.0 })) as _)],
    );
    let r = play_range(&player, ring, BenchOptions { from: Tick::ZERO, to: Tick(90_000 / 2), ..Default::default() });
    assert_eq!(r.gave_up, None, "the bench gave up");
    let me = std::thread::current().id();
    let device: Vec<_> = ASKED.lock().unwrap().iter().filter(|(w, _)| *w == Want::Device).map(|(_, t)| *t).collect();
    assert_eq!(device.len(), 1, "the bench's clock asked for the device's priority {} times", device.len());
    assert_ne!(device[0], me, "the clock's own thread asks, not the thread that started the bench");
}
