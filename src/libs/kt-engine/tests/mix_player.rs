//! cached-range-plays: the player through the final-mix store. t1935. A test binary of its own:
//! it reads the process-wide work counters.

use kt_engine::Player;
use kt_engine::preview_bench::{BenchOptions, play_range};
use kt_media::synthetic::{AudioPattern, SyntheticSource};
use kt_model::*;
use kt_time::Tick;

const SEC: i64 = 48_000;
/// How long the builder thread holds every rebuild: longer than the ring (341 ms), as the owner's
/// project's rebuild was (412 ms) before builder-cost-guard made it a few ms.
const BUILD_HOLD_MS: u64 = 600;

fn clip(id: u64, start: i64, dur: i64, fx: Vec<FxInstance>) -> ClipEvent {
    ClipEvent {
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
        id: ClipId(id),
        link_group: None,
        kind: ClipKind::Audio,
        lane: (id % 4) as u32,
        start: Tick::from_audio_frames(start),
        duration: Tick::from_audio_frames(dur),
        source_in: Tick::ZERO,
        media: MediaId(1),
        gain_db: 0.0,
        reversed: false,
        fx_bypass: vec![],
        fx_auto: vec![],
        fx,
        opacity: 1.0,
        fx_off: false,
        fx_in: Vec::new(),
    }
}

/// A large edit: many short events with a reverb, as the owner's 1974.
fn big_project(n: u64) -> Project {
    kt_plugins_builtin::install();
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
    let fx = vec![
        FxInstance::plugin_with("slowed_reverb", &[0.8, 0.4, 60.0, 0.4, 0.7, 1.0, 0.0, 0.0, 1.0]).unwrap(),
    ];
    p.clips = (0..n).map(|i| clip(i + 1, i as i64 * SEC / 8, SEC / 4, fx.clone())).collect();
    // a composition placed many times far from the played range, as the owner's reels
    let mut reel = Sequence::new(MediaId(100), "Reel");
    reel.clips = (0..3000u64).map(|i| clip(100_000 + i, i as i64 * SEC / 8, SEC / 4, fx.clone())).collect();
    reel.ensure_tracks(LaneKind::Audio, 4);
    p.sequences.push(reel);
    for k in 0..400u64 {
        let mut inst = clip(200_000 + k, (n as i64 + 100 + k as i64) * SEC, SEC / 2, vec![]);
        inst.media = MediaId(100);
        p.clips.push(inst);
    }
    p.ensure_tracks(LaneKind::Audio, 4);
    p.validate().expect("scene guard: the project is legal");
    p
}

fn player(p: &Project) -> (Player, rtrb::Consumer<f32>) {
    Player::new(
        p.clone(),
        vec![(MediaId(1), Box::new(SyntheticSource::new(Tick(90_000 * 3600), AudioPattern::Sine { hz: 330.0 })) as _)],
    )
}

/// t1935: a covered loop plays from the kept mix — after the first two laps no burst runs the effects —
/// and edits during the play do not stop the sound: the renderer is rebuilt off the render thread.
#[test]
fn t1935_covered_loop_replays_and_edits_do_not_stop_the_sound() {
    // the run's structured trace, on demand: what the render thread did when the sound stopped
    if let Some(d) = std::env::var_os("KT_TEST_TRACE") {
        kt_time::trace::install(kt_time::trace::Config::new(Some(d.into()), "t1935"));
    }
    let p = big_project(2000);
    // every rebuild outlasts the ring, on any machine (the seam in `spawn_renderer_build`)
    kt_engine::hold_builds_for_tests(BUILD_HOLD_MS);
    let t0 = std::time::Instant::now();
    let _ = kt_engine::AudioRenderer::new(&p);
    let build = t0.elapsed() + std::time::Duration::from_millis(BUILD_HOLD_MS);
    let (player, ring) = player(&p);
    let from = Tick::from_audio_frames(10 * SEC);
    let to = Tick::from_audio_frames(10 * SEC + SEC / 2);
    // bursts in a lap of the region
    let lap = (to.to_audio_frames() - from.to_audio_frames()) / kt_time::AUDIO_BURST_FRAMES as i64 + 1;
    static PLAYED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    let live0 = kt_time::work::count(kt_time::work::Work::AudioRender);
    let kept0 = kt_time::work::count(kt_time::work::Work::MixReplay);
    std::thread::scope(|s| {
        let edits = s.spawn(|| {
            // the bench ends when this thread does, a panic included: its assertion is the red, not a hang
            struct Stop;
            impl Drop for Stop {
                fn drop(&mut self) {
                    PLAYED.store(true, std::sync::atomic::Ordering::Release);
                }
            }
            let _stop = Stop;
            // edits of an event far from the region, once the loop SOUNDS: fired on a fixed delay
            // they landed in the paused warm-up under load, which is another case
            let head0 = player.transport.playhead_frames();
            let deadline = kt_time::test_deadline();
            while !(player.transport.is_playing() && player.transport.playhead_frames() != head0) {
                assert!(std::time::Instant::now() < deadline, "the loop never sounded");
                std::thread::sleep(std::time::Duration::from_millis(20));
            }
            std::thread::sleep(std::time::Duration::from_millis(500));
            let built0 = player.built_seq();
            for k in 0..4 {
                let mut q = p.clone();
                q.clips[1500].gain_db = -1.0 - k as f32;
                player.set_project(q);
                std::thread::sleep(std::time::Duration::from_millis(400));
            }
            // the bench ends by what was played (rest-is-said D3): the last edit's build published (builds answer the
            // newest want, whose number is the fourth after `built0`), then one whole lap more from the kept mix. Eight
            // seconds of wall were enough on an idle machine; at a load where the builds land late the window ended
            // before the claim was played
            while player.built_seq() < built0 + 4 {
                assert!(std::time::Instant::now() < deadline, "the edits' build was never published");
                std::thread::sleep(std::time::Duration::from_millis(20));
            }
            let kept = kt_time::work::count(kt_time::work::Work::MixReplay);
            while kt_time::work::count(kt_time::work::Work::MixReplay) < kept + lap as u64 {
                assert!(std::time::Instant::now() < deadline, "no lap was replayed after the edits");
                std::thread::sleep(std::time::Duration::from_millis(20));
            }
        });
        let r = play_range(
            &player,
            ring,
            BenchOptions {
                from,
                to,
                loop_for: Some(std::time::Duration::from_secs(8)),
                settle: std::time::Duration::from_millis(2000),
                stop_when: Some(&PLAYED),
                ..Default::default()
            },
        );
        assert_eq!(r.gave_up, None, "the bench gave up");
        edits.join().unwrap();
        let live = kt_time::work::count(kt_time::work::Work::AudioRender) - live0;
        let kept = kt_time::work::count(kt_time::work::Work::MixReplay) - kept0;
        let swap_ms = player.loop_stats.max_swap_us.load(std::sync::atomic::Ordering::Relaxed) as f64 / 1e3;
        eprintln!(
            "build {build:?}, live {live}, kept {kept}, callback underruns {} ({} of them the bench's \
             device thread woke past the ring, latest {:.0} ms late), render underruns {}, longest \
             swap on the render thread {swap_ms:.1} ms",
            r.callback_underruns, r.device_stall_underruns, r.device_late_max_ms, r.underruns
        );
        // the first lap is linear play, the second the lap; every later one comes from the store
        assert!(live as i64 <= 2 * lap + 2, "only two laps render live: {live} live, {kept} kept");
        // how many laps fit in the window depends on the machine; that no lap after the second
        // renders does not
        assert!(kept as i64 >= lap, "the loop plays from the kept mix: {live} live, {kept} kept");
        assert!(build > std::time::Duration::from_millis(400), "scene guard: a rebuild must outlast the ring, took {build:?}");
        kt_time::trace::testing::flush();
        assert_eq!(r.callback_underruns, 0, "the sound stopped (a rebuild took {build:?})");
        assert_eq!(r.underruns, 0);
        // the bars learn what the store holds
        let region = from.0..to.0;
        let deadline = kt_time::test_deadline();
        while !player.final_audio_runs().iter().any(|r| r.start <= region.start && r.end >= region.end) {
            assert!(std::time::Instant::now() < deadline, "the kept loop never reached the bars");
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
    });
}

