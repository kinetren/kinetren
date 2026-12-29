//! t3639 (found-defects 998): the render thread says the loop region it starts with. The live `render_ahead` read
//! "no loop region was played in this run": the thread seeded its last region from the player before its first pass
//! and said the region only when it changed, and since deadline-thread-priority its priority request (a bus call under
//! the app's host) comes first, so the app's `set_loop_region` after the open landed before the seed. Here a host holds
//! that request until the region is set. A file of its own: the host is installed once per process.

use kt_engine::Player;
use kt_media::synthetic::{AudioPattern, SyntheticSource};
use kt_model::*;
use kt_time::prio::{Got, Prio, Want};
use kt_time::{Tick, TickRange};
use std::sync::{Condvar, Mutex};

/// Whether the render thread's priority request may return.
static GO: (Mutex<bool>, Condvar) = (Mutex::new(false), Condvar::new());

struct Holding;
impl Prio for Holding {
    fn ask(&self, want: Want, _tid: Option<i64>) -> Got {
        if want == Want::Render {
            let (lock, cv) = &GO;
            let deadline = kt_time::test_deadline();
            let mut go = lock.lock().unwrap();
            while !*go {
                let left = deadline.saturating_duration_since(std::time::Instant::now());
                assert!(!left.is_zero(), "the test never let the render thread go");
                go = cv.wait_timeout(go, left).unwrap().0;
            }
        }
        Got::Granted { by: "test", level: 0 }
    }
}

#[test]
fn t3639_the_render_thread_says_the_region_it_starts_with() {
    kt_plugins_builtin::install();
    kt_time::prio::install(&Holding);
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
        gen_source: None,
        gen_auto: Vec::new(),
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
    let (player, _ring) = Player::new(
        p,
        vec![(MediaId(1), Box::new(SyntheticSource::new(Tick(90_000 * 3600), AudioPattern::Sine { hz: 330.0 })) as _)],
    );
    // the render thread is held in its priority request; the region lands first, as the app's after the open
    let region = TickRange::new(Tick(90_000), Tick(180_000));
    player.set_loop_region(Some(region));
    *GO.0.lock().unwrap() = true;
    GO.1.notify_all();
    let want = (region.start.to_audio_frames(), region.end.to_audio_frames());
    let deadline = kt_time::test_deadline();
    loop {
        let said = player.flight.records().iter().any(|r| r.kind == kt_engine::flight::Ev::Region && (r.a, r.b) == want);
        if said {
            break;
        }
        assert!(std::time::Instant::now() < deadline, "the render thread never said the region it started with");
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
}
