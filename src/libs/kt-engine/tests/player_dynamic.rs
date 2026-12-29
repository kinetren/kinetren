//! Test 18: adding media does NOT reset the cache
//! (regression of item 27: rebuild_player re-created the Player whole — the warmed
//! cache, transport and ring were thrown away on every file drop).

use kt_engine::Player;
use kt_media::synthetic::{AudioPattern, SyntheticSource};
use kt_model::*;
use kt_time::Tick;

fn base_project() -> Project {
    let mut p = Project::new(ProjectSettings {
        fps: 30,
        width: 640,
        height: 360,
        sample_rate: 48000,
        pitch_engine: Default::default(),

        default_shape: Default::default(),

        conform: Default::default(),

        settings_explicit: false, precision: Default::default(),
    });
    p.media.push(MediaRef::new(MediaId(1), "synth:1"));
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
        start: Tick(0),
        duration: Tick(90_000 * 4),
        source_in: Tick(0),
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
    p.validate().unwrap();
    p
}

fn synth() -> Box<SyntheticSource> {
    Box::new(SyntheticSource::new(Tick(90_000 * 60), AudioPattern::Sine { hz: 220.0 }))
}

#[test]
fn t18_add_media_preserves_cache_coverage_and_transport() {
    let project = base_project();
    let (player, _consumer) = Player::new(project.clone(), vec![(MediaId(1), synth())]);

    // warm-up: the prefetch thread fills the cache around the playhead
    let deadline = kt_time::test_deadline();
    loop {
        let cov = player.cache.coverage(
            kt_engine::source_id(MediaId(1)),
            kt_cache::BurstKind::Audio,
            0..1_000_000,
        );
        let covered: i64 = cov.iter().map(|r| r.end - r.start).sum();
        if covered >= 40 {
            break;
        }
        assert!(std::time::Instant::now() < deadline, "the cache did not warm up in 10 s");
        std::thread::sleep(std::time::Duration::from_millis(20));
    }

    let pos = Tick(90_000); // 1 c
    player.seek(pos);
    let bytes_before = player.cache.audio_bytes();
    let cov_before = player.cache.coverage(
        kt_engine::source_id(MediaId(1)),
        kt_cache::BurstKind::Audio,
        0..1_000_000,
    );
    let gen_before = player.transport.generation();
    assert!(bytes_before > 0);

    // adding a second media — incremental
    player.add_media(MediaId(2), synth());
    let mut p2 = project.clone();
    p2.media.push(MediaRef::new(MediaId(2), "synth:2"));
    p2.clips.push(ClipEvent {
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
        id: ClipId(2),
        link_group: None,
        kind: ClipKind::Audio,
        lane: 1,
        start: Tick(0),
        duration: Tick(90_000 * 4),
        source_in: Tick(0),
        media: MediaId(2),
        gain_db: 0.0,
        reversed: false,
        fx_bypass: vec![],
        fx_auto: vec![],
        fx: vec![],
        opacity: 1.0,
        fx_off: false,
        fx_in: Vec::new(),
    });
    p2.normalize(); // tracks for the content (R.62)
    p2.validate().unwrap();
    player.set_project(p2);

    // the cache and transport survived the addition
    assert_eq!(player.transport.playhead(), pos, "the playhead must not be reset");
    assert_eq!(player.transport.generation(), gen_before, "the generation must not be bumped");
    let cov_after = player.cache.coverage(
        kt_engine::source_id(MediaId(1)),
        kt_cache::BurstKind::Audio,
        0..1_000_000,
    );
    // prefetch is alive and could still WARM more — we check that coverage did not shrink
    let covered = |cov: &[std::ops::Range<i64>], x: i64| cov.iter().any(|r| r.contains(&x));
    for r in &cov_before {
        for x in [r.start, (r.start + r.end) / 2, r.end - 1] {
            assert!(
                covered(&cov_after, x),
                "burst {x} was in the cache before add_media and vanished: before {cov_before:?}, after {cov_after:?}"
            );
        }
    }
    assert!(player.cache.audio_bytes() >= bytes_before, "the cache must not shrink");

    // the new worker is alive: prefetch fills media 2
    let deadline = kt_time::test_deadline();
    loop {
        let cov = player.cache.coverage(
            kt_engine::source_id(MediaId(2)),
            kt_cache::BurstKind::Audio,
            0..1_000_000,
        );
        if !cov.is_empty() {
            break;
        }
        assert!(std::time::Instant::now() < deadline, "new media does not decode — the worker is dead");
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
}

/// Test 20 (item 1): while paused, background threads do NOT burn resources.
/// Before: audio-render spun 500 times per second, prefetch cloned the whole
/// Project and rebuilt the renderers every 100 ms — the system lagged even
/// with an empty project.
#[test]
fn t20_paused_player_is_quiescent() {
    let project = base_project();
    let (player, _consumer) = Player::new(project.clone(), vec![(MediaId(1), synth())]);
    std::thread::sleep(std::time::Duration::from_millis(400)); // warm-up / stabilization

    use std::sync::atomic::Ordering::Relaxed;
    let r0 = player.loop_stats.render_passes.load(Relaxed);
    let rb0 = player.loop_stats.prefetch_rebuilds.load(Relaxed);
    std::thread::sleep(std::time::Duration::from_secs(1));
    let render_delta = player.loop_stats.render_passes.load(Relaxed) - r0;
    let rebuild_delta = player.loop_stats.prefetch_rebuilds.load(Relaxed) - rb0;

    assert!(
        render_delta <= 8,
        "when paused the render thread must park (with no clock since one-scheduler), \
         and not spin: {render_delta} passes in 1 s (previously ~500)"
    );
    assert_eq!(rebuild_delta, 0, "prefetch must not rebuild renderers without model edits");

    // a model edit wakes and rebuilds exactly once
    player.set_project(project);
    let deadline = kt_time::test_deadline();
    while player.loop_stats.prefetch_rebuilds.load(Relaxed) == rb0 {
        assert!(std::time::Instant::now() < deadline, "after set_project prefetch must rebuild the graphs");
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
}

/// Test t2240 (one-scheduler): a pause costs nothing. Once settled, the render thread and the
/// prefetch thread make no pass at all for a second and a half (they woke every 250 ms and 100 ms
/// before); a seek, a play and a pause each wake them, and a seek right before a park is not lost.
#[test]
fn t2240_a_paused_player_parks_with_no_clock() {
    use std::sync::atomic::Ordering::Relaxed;
    let project = base_project();
    let (player, _consumer) = Player::new(project, vec![(MediaId(1), synth())]);
    let passes = |p: &Player| (p.loop_stats.render_passes.load(Relaxed), p.loop_stats.prefetch_passes.load(Relaxed));
    let settle = |p: &Player| {
        // the pause's tail passes (two of 100 ms) and the prefetch's last pass end, then nothing
        let deadline = kt_time::test_deadline();
        loop {
            let a = passes(p);
            std::thread::sleep(std::time::Duration::from_millis(1500));
            if passes(p) == a {
                return;
            }
            assert!(std::time::Instant::now() < deadline, "the paused player never parked");
        }
    };
    settle(&player);
    let quiet = passes(&player);
    std::thread::sleep(std::time::Duration::from_millis(1500));
    assert_eq!(passes(&player), quiet, "a paused player passed with nothing to do");

    // a seek wakes both threads at once, and they park again
    player.seek(Tick(90_000 * 3));
    let deadline = kt_time::test_deadline();
    while passes(&player).0 == quiet.0 || passes(&player).1 == quiet.1 {
        assert!(std::time::Instant::now() < deadline, "a seek on a pause woke nothing");
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    settle(&player);
    // seeks in a burst, each landing while the threads are about to park: the last one is seen
    for k in 0..50 {
        player.seek(Tick(90_000 * 4 + k * 1500));
    }
    let want = player.transport.playhead_frames();
    let deadline = kt_time::test_deadline();
    loop {
        let st = player.loop_stats.prefetch_passes.load(Relaxed);
        std::thread::sleep(std::time::Duration::from_millis(300));
        if player.loop_stats.prefetch_passes.load(Relaxed) == st {
            break;
        }
        assert!(std::time::Instant::now() < deadline);
    }
    assert_eq!(player.transport.playhead_frames(), want);
    // play and pause wake it
    let before = passes(&player).0;
    player.play();
    while passes(&player).0 < before + 5 {
        assert!(std::time::Instant::now() < deadline, "play did not wake the render thread");
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    player.pause();
    settle(&player);
}

/// Pause → resume: the render wakes up and the ring fills again
/// (guard against a deadlock on the condvar; t14 covers it).
#[test]
fn t20_pause_resume_still_streams() {
    let project = base_project();
    let (player, mut consumer) = Player::new(project, vec![(MediaId(1), synth())]);
    // wait for the cache warm-up, so that the render is not silent due to misses
    let deadline = kt_time::test_deadline();
    while player
        .cache
        .coverage(kt_engine::source_id(MediaId(1)), kt_cache::BurstKind::Audio, 0..40)
        .is_empty()
    {
        assert!(std::time::Instant::now() < deadline);
        std::thread::sleep(std::time::Duration::from_millis(10));
    }

    let drain = |c: &mut rtrb::Consumer<f32>| {
        let mut n = 0usize;
        while c.pop().is_ok() {
            n += 1;
        }
        n
    };

    let until_samples = |c: &mut rtrb::Consumer<f32>, what: &str| {
        let deadline = kt_time::test_deadline();
        while drain(c) == 0 {
            assert!(std::time::Instant::now() < deadline, "{what}");
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
    };

    player.play();
    until_samples(&mut consumer, "after play the ring must fill");

    player.pause();
    std::thread::sleep(std::time::Duration::from_millis(200));
    drain(&mut consumer);

    player.play();
    until_samples(&mut consumer, "after resume the render must wake up (condvar)");
}

/// Test 211 (R.33 item 10): a source returned to disk swaps its
/// placeholder ON THE FLY. Frames of the old source must leave the cache —
/// otherwise after the file came back a badge would hang in the preview for a long time.
#[test]
fn t211_replace_media_swaps_source_and_drops_its_cache() {
    let project = base_project();
    let dc = |v: f32| -> Box<SyntheticSource> {
        Box::new(SyntheticSource::new(Tick(90_000 * 60), AudioPattern::Dc { value: v }))
    };
    let (player, _consumer) = Player::new(project, vec![(MediaId(1), dc(1.0))]);

    // warming the cache of the first source
    let deadline = kt_time::test_deadline();
    loop {
        let cov = player.cache.coverage(
            kt_engine::source_id(MediaId(1)),
            kt_cache::BurstKind::Audio,
            0..1_000_000,
        );
        let covered: i64 = cov.iter().map(|r| r.end - r.start).sum();
        if covered >= 40 {
            break;
        }
        assert!(std::time::Instant::now() < deadline, "the cache did not warm up in 10 s");
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    let old = player
        .cache
        .get_audio(kt_engine::source_id(MediaId(1)), 0)
        .expect("the burst of the source must lie in the cache");
    assert!((old.data[0] - 1.0).abs() < 1e-6, "the wrong signal was warmed");

    // source swap: the cache of THIS media is discarded. What may be there right after the call is
    // the NEW source's: its worker starts with the swap and the prefetch is woken, and under load it
    // refilled burst 0 before the test looked (0.25 found, 2 of 30 at load 25) — "absent" was the
    // wrong check; no burst may hold the former value
    player.replace_media(MediaId(1), dc(0.25));
    let stale: Vec<i64> = (0..64)
        .filter(|&i| {
            player
                .cache
                .get_audio(kt_engine::source_id(MediaId(1)), i)
                .is_some_and(|b| (b.data[0] - 1.0).abs() < 1e-6)
        })
        .collect();
    assert!(
        stale.is_empty(),
        "frames of the previous source remained in the cache — the preview would show a placeholder: bursts {stale:?}"
    );

    // the new source fills the cache with its own values
    let deadline = kt_time::test_deadline();
    loop {
        if let Some(b) = player.cache.get_audio(kt_engine::source_id(MediaId(1)), 0) {
            assert!((b.data[0] - 0.25).abs() < 1e-6, "the cache holds values of the old source");
            break;
        }
        assert!(std::time::Instant::now() < deadline, "the new source did not fill the cache");
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
}

/// Test 316 (R.46, item 321): a returned file brings ITS OWN native, and the decode
/// step is recomputed on the fly. While the placeholder is in place (native smaller
/// than Quality) a clip with zoom decodes as usual; once it was swapped for a source
/// with headroom, the clip's decode quality went up, and the strips/prefetch
/// must now ask for it.
#[test]
fn t316_replace_media_updates_the_decode_stage() {
    let mut p = Project::new(ProjectSettings {
        fps: 30,
        width: 128,
        height: 72,
        sample_rate: 48000,
        pitch_engine: Default::default(),

        default_shape: Default::default(),

        conform: Default::default(),

        settings_explicit: false, precision: Default::default(),
    });
    p.media.push(MediaRef::new(MediaId(1), "checker"));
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
        kind: ClipKind::Video,
        lane: 0,
        start: Tick(0),
        duration: Tick(90_000),
        source_in: Tick(0),
        media: MediaId(1),
        gain_db: 0.0,
        reversed: false,
        fx_bypass: vec![],
        fx_auto: vec![],
        fx: vec![FxInstance::geometry_zoom(2.0)],
        opacity: 1.0,
        fx_off: false,
        fx_in: Vec::new(),
    });
    p.validate().unwrap();
    let small: Box<dyn kt_media::MediaSource> =
        Box::new(SyntheticSource::new(Tick(90_000 * 60), AudioPattern::Silence));
    let (player, _consumer) = Player::new(p, vec![(MediaId(1), small)]);
    player.set_preview_quality(kt_media::Quality::new(128, 72));
    assert_eq!(
        player.video_decode_qualities(),
        vec![(ClipId(1), kt_media::Quality::new(128, 72))],
        "a 64x36 source has no headroom above Quality — there cannot be a step"
    );

    player.replace_media(
        MediaId(1),
        Box::new(kt_media::synthetic::CheckerSource::new(Tick(90_000 * 60), 512, 288)),
    );
    // the renderer rebuild follows the project version (bumped by replace_media)
    let deadline = kt_time::test_deadline();
    loop {
        if player.video_decode_qualities()
            == vec![(ClipId(1), kt_media::Quality::new(256, 144))]
        {
            break;
        }
        assert!(std::time::Instant::now() < deadline, "the step was not recomputed after the substitution");
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
}

/// Test 500 (R.53, item 411): reconfiguring a source does NOT re-create it.
/// The decoder thread is alive (the spawn counter does not grow), the renderers are not
/// rebuilt (the project version does not grow), while the picture is new
/// — frames of the old parameters are discarded. Before this item every keypress
/// in a title field killed and raised the thread and rebuilt the renderers twice
/// (the owner's claim, R.53).
#[test]
fn t500_retune_keeps_worker_and_renderer() {
    kt_plugins_builtin::install();
    let mut project = base_project();
    // a generator clip over an audio clip of the base project
    project.media.push(MediaRef::new(MediaId(2), "gen:solid"));
    project.clips.push(ClipEvent {
        role: None, holds: Vec::new(),
        trackers: Vec::new(),
        // R.59, stage 2: values are on the EVENT, the source sits at its address
        r#gen: Some(GeneratorKind::solid(0, 0, 0)),
        gen_auto: Vec::new(),
        gen_source: None,
        overrides: Vec::new(),
        geometry: Default::default(),
        geometry_pos: 0,
        geometry_auto: Vec::new(),
        masks: Default::default(),
        id: ClipId(2),
        link_group: None,
        kind: ClipKind::Video,
        lane: 0,
        start: Tick(0),
        duration: Tick(90_000 * 4),
        source_in: Tick(0),
        media: MediaId(2),
        gain_db: 0.0,
        reversed: false,
        fx_bypass: vec![],
        fx_auto: vec![],
        fx: vec![],
        opacity: 1.0,
        fx_off: false,
        fx_in: Vec::new(),
    });
    project.validate().unwrap();

    // the generator source is raised by the player ITSELF (`sync_generators`): its
    // address is derived from the event, and the caller has nowhere to take it from
    let (player, _consumer) = Player::new(
        project,
        vec![(
            MediaId(1),
            Box::new(SyntheticSource::new(Tick(90_000 * 60), AudioPattern::Dc { value: 1.0 })),
        )],
    );
    let q = kt_media::Quality::new(64, 36);
    player.set_preview_quality(q);
    let sid = kt_engine::source_id(kt_engine::gen_source_addr(ClipId(2)));
    let idx = kt_engine::video::video_cache_idx(Tick(0));

    // we warm up a frame of the black generator
    player.cache.insert_video(
        sid,
        Some(q),
        idx,
        kt_media::VideoFrame::rgba8(Tick(0), q.width, q.height, vec![0u8; (q.width * q.height * 4) as usize].into_boxed_slice(), false)
        .into(),
    );
    // serial of the warmed record: it shows that the frame of the old
    // parameters was really DISCARDED, not surviving the reconfiguration
    let (_, warm_serial) =
        player.cache.get_video_stamped(sid, Some(q), idx).expect("warm frame");
    let spawns = player.worker_spawns();
    let pver = player.project_version();
    let cver = player.content_version();

    let orange = GeneratorKind::solid(255, 136, 0);
    assert!(
        kt_media::factory::can_retune_gen(
            &kt_model::GenState::new(GeneratorKind::solid(0, 0, 0)),
            &kt_model::GenState::new(orange.clone())
        ),
        "the colour changes without a change of passport"
    );
    assert!(player.update_gen(ClipId(2), orange, Vec::new()));

    assert_eq!(player.worker_spawns(), spawns, "the decoder stream must stay alive");
    assert_eq!(player.project_version(), pver, "there is no need to rebuild the renderers: the plan is the same");
    assert!(player.content_version() > cver, "the source content changed — prefetch wakes up");

    // the frame of the old parameters is discarded, the new one arrives with the NEW color.
    // The deadline is generous: the claim is “the reconfiguration arrives”, not “it is
    // fast”, and under a parallel run of the whole workspace the worker thread waits its turn
    // for the CPU (the same lesson as t399/t476).
    let deadline = kt_time::test_deadline();
    let got = loop {
        // “Seen empty” cannot be caught: the worker manages both to discard and
        // to fill between two polls, and under load the test turned red on correct
        // code. The assertion is the same, but deterministic —
        // the RECORD IS DIFFERENT (the serial is monotonic and is not reused, item 409),
        // so the frame of the old parameters was discarded, not surviving the edit.
        if let Some((f, serial)) = player.cache.get_video_stamped(sid, Some(q), idx)
            && serial != warm_serial
        {
            break f;
        }
        assert!(std::time::Instant::now() < deadline, "the frame of the new parameters did not arrive");
        // the preview composite itself requests the missing frames from the worker —
        // this is the product path of requesting
        let mut buf = Vec::new();
        let _ = player.compose_preview_into(Tick(0), &mut buf);
        std::thread::sleep(std::time::Duration::from_millis(20));
    };
    assert_eq!(&got.rgba[..3], &[255, 136, 0], "the new entry carries the OLD colour");
    // and throughout all this the thread was never re-created
    assert_eq!(player.worker_spawns(), spawns);
    assert_eq!(player.project_version(), pver);
}

/// Test 661 (R.59, stage 2): editing the VALUE of a generator does not rebuild
/// the renderers and does not grow the project version.
///
/// This is the whole point of the stage: the source address is computed from the EVENT, not
/// from the values, so the plan does not depend on them — while `set_project` is a clone
/// of the whole project plus a stop of the audio-render thread. Until R.53 every keypress
/// in a title field paid this price; here the same rule is pinned to the new carrier
/// of the values.
#[test]
fn t661_a_value_edit_does_not_rebuild_the_renderer() {
    kt_plugins_builtin::install();
    use kt_model::{Command, GeneratorKind, ParamCurve};

    // the law P at the level of COMMANDS: the exhaustive match in kt-model will not let
    // a new command be forgotten, while its answer is pinned here
    let set = Command::SetClipGen {
        id: ClipId(2),
        kind: Some(GeneratorKind::solid(1, 1, 1)),
    };
    let auto = Command::SetClipGenAuto { id: ClipId(2), auto: Vec::<ParamCurve>::new() };
    assert!(!set.touches_render_plan(), "the generator’s values of the plan do not touch it");
    assert!(!auto.touches_render_plan(), "the generator’s curves are resolved by the SOURCE, not by the plan");
    // but “apply to all” edits the DOCUMENT — the set of sources could have
    // changed, so it cannot be called like a value edit
    assert!(
        Command::ApplyGenToAll {
            media: MediaId(2),
            kind: GeneratorKind::solid(0, 0, 0),
            auto: vec![],
        }
        .touches_render_plan()
    );

    // and the same goes for the player: the thread is alive, the project version holds
    let mut project = base_project();
    project.media.push(MediaRef::new(MediaId(2), "gen:solid"));
    project.clips.push(ClipEvent {
        role: None, holds: Vec::new(),
        trackers: Vec::new(),
        r#gen: Some(GeneratorKind::solid(0, 0, 0)),
        gen_auto: Vec::new(),
        gen_source: None,
        overrides: Vec::new(),
        geometry: Default::default(),
        geometry_pos: 0,
        geometry_auto: Vec::new(),
        masks: Default::default(),
        id: ClipId(2),
        link_group: None,
        kind: ClipKind::Video,
        lane: 0,
        start: Tick(0),
        duration: Tick(90_000 * 4),
        source_in: Tick(0),
        media: MediaId(2),
        gain_db: 0.0,
        reversed: false,
        fx_bypass: vec![],
        fx_auto: vec![],
        fx: vec![],
        opacity: 1.0,
        fx_off: false,
        fx_in: Vec::new(),
    });
    project.validate().unwrap();
    let (player, _consumer) = Player::new(
        project,
        vec![(
            MediaId(1),
            Box::new(SyntheticSource::new(Tick(90_000 * 60), AudioPattern::Dc { value: 1.0 })),
        )],
    );
    let spawns = player.worker_spawns();
    let pver = player.project_version();
    let cver = player.content_version();
    assert!(player.update_gen(
        ClipId(2),
        GeneratorKind::solid(9, 9, 9),
        kt_model::text_anim_curves(kt_model::TextAnim::Typewriter, 1.0, 2.0),
    ));
    assert_eq!(player.worker_spawns(), spawns, "there is no need to recreate the decoder stream");
    assert_eq!(player.project_version(), pver, "there is no need to rebuild the renderers: the plan is the same");
    assert!(player.content_version() > cver, "prefetch must wake up");
    // the stored project stays truthful: it is read by export and diagnostics
    let p = player.project();
    let c = p.clips.iter().find(|c| c.id == ClipId(2)).unwrap();
    assert!(c.r#gen.as_ref().and_then(|g| g.get_param("color_r")) == Some(9.0));
    assert!(!c.gen_auto.is_empty(), "the curves must reach the stored project");
}

/// t2540 (the class of t211): a source REPLACED while a covered loop plays from the kept final mix
/// is heard at once — the mix kept from the former file goes with it. The render thread took a
/// source change by the COUNT of material lengths, and a replacement (a file that came back, a
/// changed path: the same id) keeps the count, so the loop went on replaying the former file.
#[test]
fn t2540_a_replaced_source_is_heard_through_a_covered_loop() {
    use kt_engine::preview_bench::{BenchOptions, play_range};
    let dc = |v: f32| -> Box<SyntheticSource> {
        Box::new(SyntheticSource::new(Tick(90_000 * 60), AudioPattern::Dc { value: v }))
    };
    let (player, ring) = Player::new(base_project(), vec![(MediaId(1), dc(1.0))]);
    let replays = || kt_time::work::count(kt_time::work::Work::MixReplay);
    // the bench ends a second of PLAYED sound after the swap, not after six seconds of a machine's wall (rest-is-said D3)
    let stop: &'static std::sync::atomic::AtomicBool = Box::leak(Box::new(std::sync::atomic::AtomicBool::new(false)));
    let late = std::env::var("KT_T2540_LATE_MS").ok().and_then(|v| v.parse().ok()).unwrap_or(0u64);
    let r = std::thread::scope(|s| {
        let swap = s.spawn(|| {
            // the bench ends when this thread does, a panic included: its assertion is the red, not a hang
            struct Stop(&'static std::sync::atomic::AtomicBool);
            impl Drop for Stop {
                fn drop(&mut self) {
                    self.0.store(true, std::sync::atomic::Ordering::Release);
                }
            }
            let _stop = Stop(stop);
            // the loop plays from the kept mix first
            let r0 = replays();
            let deadline = kt_time::test_deadline();
            while replays() < r0 + 40 {
                assert!(std::time::Instant::now() < deadline, "the covered loop never replayed its kept mix");
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
            std::thread::sleep(std::time::Duration::from_millis(late));
            let built0 = player.built_seq();
            player.replace_media(MediaId(1), dc(0.25));
            // the folds count from the replace's build landing, not from the call (the review of 666d2620, LOW 6): a late
            // build under load left the last half second at the old level
            while player.built_seq() <= built0 {
                assert!(std::time::Instant::now() < deadline, "the replace's build was never published");
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
            // the region is half a second: three folds are a second and more of sound after the swap
            let w0 = player.transport.wraps();
            while player.transport.wraps() < w0 + 3 {
                assert!(std::time::Instant::now() < deadline, "the loop stopped folding after the swap");
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
        });
        let r = play_range(
            &player,
            ring,
            BenchOptions {
                from: Tick(45_000),
                to: Tick(90_000),
                loop_for: Some(std::time::Duration::from_secs(6)),
                stop_when: Some(stop),
                capture: true,
                ..Default::default()
            },
        );
        assert_eq!(r.gave_up, None, "the bench gave up");
        swap.join().unwrap();
        r
    });
    let mean = |s: &[f32]| s.iter().map(|v| v.abs()).sum::<f32>() / s.len().max(1) as f32;
    let tail = &r.played[r.played.len() - 48_000..];
    let head_level = mean(&r.played[..48_000.min(r.played.len())]);
    assert!(head_level > 0.1, "scene guard: the former source was heard ({head_level})");
    let ratio = mean(tail) / head_level;
    assert!(
        (ratio - 0.25).abs() < 0.05,
        "the last half second plays at {ratio:.3} of the former level: the former file's kept mix is still replayed"
    );
}

/// t4121 (rest-is-said D3): a starved run is not a played one. A player whose source never answers is stopped from
/// outside, and the report says it gave up and who was not at rest; the dynamic loop with its swap three times later
/// than the former six seconds plays on a second past the swap and hears the new level (t2540 run so).
#[test]
fn t4121_a_starved_run_is_not_a_played_one() {
    use kt_engine::preview_bench::{BenchOptions, play_range};
    // a device that takes longer to open than the bench is let run: no first sound comes
    let (player, ring) = Player::new(
        base_project(),
        vec![(MediaId(1), Box::new(SyntheticSource::new(Tick(90_000 * 60), AudioPattern::Dc { value: 1.0 })))],
    );
    let stop: &'static std::sync::atomic::AtomicBool = Box::leak(Box::new(std::sync::atomic::AtomicBool::new(false)));
    let r = std::thread::scope(|s| {
        s.spawn(|| {
            std::thread::sleep(std::time::Duration::from_secs(2));
            stop.store(true, std::sync::atomic::Ordering::Release);
        });
        play_range(
            &player,
            ring,
            BenchOptions {
                from: Tick(45_000),
                to: Tick(90_000),
                loop_for: Some(std::time::Duration::from_secs(1)),
                stop_when: Some(stop),
                device_open: std::time::Duration::from_secs(6),
                ..Default::default()
            },
        )
    });
    let said = r.gave_up.expect("a run that never sounded read as a played one");
    assert!(said.contains("before any sound") && said.contains("not at rest: "), "{said}");
    // the late swap: t2540 in a child, its swap past the former window
    if std::env::var("KT_T2540_LATE_MS").is_err() {
        let out = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["t2540_a_replaced_source_is_heard_through_a_covered_loop", "--exact", "--nocapture"])
            .env("KT_T2540_LATE_MS", "12000")
            .output()
            .unwrap();
        let all = format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
        assert!(out.status.success() && all.contains("1 passed"), "{all}");
    }
}

/// Test t3658 (found-defects 1155, spec-engine's T1): a paused prefetch passes again once the kept mix forgot what it
/// held (a source's facts cleared it), and once the decoded-frame cache dropped a source's entries: what went is asked
/// again. An empty notify runs no pass.
#[test]
fn t3658_a_paused_prefetch_passes_after_the_kept_mix_forgot() {
    use std::sync::atomic::Ordering::Relaxed;
    let (player, _consumer) = Player::new(base_project(), vec![(MediaId(1), synth())]);
    let passes = || player.loop_stats.prefetch_passes.load(Relaxed);
    let parked = || {
        let deadline = kt_time::test_deadline();
        match kt_time::rest::reached_for(deadline, &[&player.prefetch_hand()]) {
            Ok(r) => r,
            Err(busy) => panic!("the prefetch never parked: {}", kt_time::rest::said(&busy)),
        }
    };
    let rest = parked();
    let p0 = passes();
    // a notify with nothing moved: the prefetch wakes and skips its pass
    player.wake().notify();
    let rest_again = parked();
    std::thread::sleep(std::time::Duration::from_millis(300));
    assert_eq!(passes(), p0, "an empty notify ran a pass");
    drop((rest, rest_again));
    // the kept mix forgot what it held: one pass asks the restore again, then the prefetch parks
    player.mix_coverage.disk.forget_asked();
    player.wake().notify();
    let deadline = kt_time::test_deadline();
    while passes() == p0 {
        assert!(std::time::Instant::now() < deadline, "a paused prefetch skipped its pass after the kept mix forgot");
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    let rest = parked();
    let p1 = passes();
    std::thread::sleep(std::time::Duration::from_millis(300));
    assert_eq!(passes(), p1, "the prefetch kept passing after the one pass");
    drop(rest);
    // the same for the decoded-frame cache dropping a source's entries at rest (spec-engine's K1)
    player.cache.invalidate_source(kt_engine::source_id(MediaId(1)));
    player.wake().notify();
    while passes() == p1 {
        assert!(std::time::Instant::now() < deadline, "a paused prefetch skipped its pass after the cache dropped a source");
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    let rest = parked();
    let p2 = passes();
    std::thread::sleep(std::time::Duration::from_millis(300));
    assert_eq!(passes(), p2, "the prefetch kept passing after the cache's drop");
    assert_eq!(rest.still(), Ok(()));
}

/// t3671 (found-defects 1176 P1): a Play whose sound device is still opening is no freeze. The head stands before the
/// device's first frame by design (invariant 6), and the open may take seconds in a busy sound server (49 s on the
/// live stand), so the watch counted "playback froze: picture or sound did not arrive in time" for the device's own
/// wait. Here nothing consumes the ring, so the head stands: while `device_waiting` holds no episode is counted, and
/// once it clears the same standing is one.
#[test]
fn t3671_a_device_still_opening_is_no_freeze() {
    use std::sync::atomic::Ordering;
    let (player, _ring) = Player::new(base_project(), vec![(MediaId(1), synth())]);
    player.shared.device_waiting.store(true, Ordering::Release);
    player.play();
    // longer than the watch's second: the check is that nothing was counted in it
    std::thread::sleep(std::time::Duration::from_millis(1_600));
    assert_eq!(player.flight.stalls().0, 0, "the device's open was counted as a freeze");
    // the device gave up waiting with the head still standing: that is a freeze, and the watch was running
    player.shared.device_waiting.store(false, Ordering::Release);
    let deadline = kt_time::test_deadline();
    while player.flight.stalls().0 == 0 {
        assert!(std::time::Instant::now() < deadline, "a head standing after the device's wait never counted");
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
}

/// t4534 (background-during-play D1): the player raises the play's pressure on each of its signs — the output ring
/// starved, an audio pass slower than 75 % of the time it covers (the display's skipped frame is the app's, t3756) — and
/// on none of them in a play that keeps up; the pressure holds `PRESS_HOLD` after its last sign and drops at a pause,
/// and a pass in flight at the pause does not raise it again (found-defects 1263). A render slower than its device never
/// ends its pass (the device frees room as fast as it is filled): both signs are read at each burst, not only at a
/// pass's start or end.
#[test]
fn t4534_the_play_raises_its_pressure_on_its_signs_and_only_then() {
    use kt_engine::player::press_sign;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};
    const QUANTUM: usize = 1024;
    // a long event: the play must not reach the project's end while the signs are read
    let mut project = base_project();
    project.clips[0].duration = Tick(90_000 * 50);
    let (player, mut ring) = Player::new(project, vec![(MediaId(1), synth())]);
    let shared = player.shared.clone();
    let p = &shared.pressure;
    player.play();
    // a device that keeps up: it takes a quantum whenever one is there
    let stop = Arc::new(AtomicBool::new(false));
    let feeder = {
        let (stop, shared, transport) = (stop.clone(), shared.clone(), player.transport.clone());
        // the device wakes the render thread when it takes frames, as the app's output does
        let wake = player.wake();
        // it drains flushes itself: a start writes nothing while one is pending (found-defects 946)
        shared.drains_flush.store(true, Ordering::Release);
        std::thread::spawn(move || {
            while !stop.load(Ordering::Acquire) {
                if shared.flush.swap(false, Ordering::AcqRel) {
                    while ring.pop().is_ok() {}
                }
                if transport.is_playing() && ring.slots() >= QUANTUM * 2 {
                    for _ in 0..QUANTUM * 2 {
                        let _ = ring.pop();
                    }
                    shared.consumed_frames.fetch_add(QUANTUM as i64, Ordering::AcqRel);
                    wake.notify();
                }
                std::thread::sleep(std::time::Duration::from_millis(21));
            }
        })
    };
    let deadline = kt_time::test_deadline();
    let until = |what: &str, ok: &dyn Fn() -> bool| {
        while !ok() {
            assert!(std::time::Instant::now() < deadline, "{what}");
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
    };
    // the first sound as the render thread records it when a device takes frames; or the test's own mark, so the
    // signs are read from the first pass (the chain of the first sound is t2384's)
    for _ in 0..400 {
        if shared.first_sound_us.load(Ordering::Acquire) != 0 {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    shared.first_sound_us.compare_exchange(0, 1, Ordering::AcqRel, Ordering::Acquire).ok();
    // a play that keeps up: half a second of it, no starved ring
    std::thread::sleep(std::time::Duration::from_millis(500));
    assert_eq!(p.signs(press_sign::RING), 0, "a play that keeps up starved its ring");
    // a slow pass
    kt_engine::player::hold_pass_bursts_for_tests(30);
    until("a slow pass raised the pressure", &|| p.signs(press_sign::SLOW) > 0);
    kt_engine::player::hold_pass_bursts_for_tests(0);
    assert!(p.is_up() && player.holds_background(), "the pressure did not go up");
    // the class's pause is read BEHIND the sign, not the instant the sign is counted: `raise` counts its sign first and
    // sets the vote after it (found-defects 1263 — the stand's second red read it in between)
    until(
        "the pressure did not hold the background: the class stands unpaused behind its sign (found-defects 1263)",
        &|| kt_time::sched::class_paused(kt_time::sched::Class::Background),
    );
    // a render slower than the device drains the ring: the ring's sign too
    kt_engine::player::hold_pass_bursts_for_tests(30);
    until("a starved ring raised the pressure", &|| p.signs(press_sign::RING) > 0);
    // A PAUSE BEHIND A PASS IN FLIGHT (found-defects 1263). With the bursts held a pass is one burst: its head reads the
    // play, its burst stands in the hold, its checks come behind it. The pause is made behind a pass's end — the next
    // pass's head has read the play by then, and its burst is in the hold — and the pass in flight is waited for: its
    // checks are made behind the pause and must not raise the pressure the pause released
    let passes = || player.loop_stats.render_passes.load(Ordering::Acquire);
    let ended = passes();
    until("no pass ended behind the ring's sign", &|| passes() > ended);
    player.pause();
    let at_pause = passes();
    until("the pass in flight at the pause never ended", &|| passes() > at_pause);
    kt_engine::player::hold_pass_bursts_for_tests(0);
    assert!(!p.is_up(), "the pause left the pressure up: a pass in flight at it raised it again (found-defects 1263)");
    stop.store(true, Ordering::Release);
    feeder.join().unwrap();
    // the hold: a sign keeps it up for PRESS_HOLD, then a relax takes it down
    let q = kt_engine::player::Pressure::default();
    q.raise(press_sign::SKIP);
    q.relax();
    assert!(q.is_up(), "the pressure fell before its hold");
    // the hold IS the check here: the vote must outlive a relax within PRESS_HOLD and not one after it
    std::thread::sleep(kt_engine::player::PRESS_HOLD + std::time::Duration::from_millis(50));
    q.relax();
    assert!(!q.is_up(), "the pressure held past its hold");
}

/// t4537 (background-during-play D5): a play with background work pending finishes that work during the play, and its
/// device is never short of sound. The work is the lowered pool's (jobs of the background class that check in at
/// their checkpoints); the device takes a quantum whenever one is there, and a take that finds less is an underrun.
#[test]
fn t4537_a_play_with_pending_background_finishes_it_with_no_underrun() {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
    use kt_time::sched::{Class, Lane};
    const QUANTUM: usize = 1024;
    const JOBS: u64 = 60;
    // a long event: the play lasts past the work, and "during the play" is a play still going when the work ends
    let mut project = base_project();
    project.clips[0].duration = Tick(90_000 * 50);
    let (player, mut ring) = Player::new(project, vec![(MediaId(1), synth())]);
    let shared = player.shared.clone();
    // the pending work: each job spins ~10 ms of processor and checks in every millisecond, as the real lanes do
    let lane = Lane::open("t4537", Class::Background);
    let done = Arc::new(AtomicU64::new(0));
    for _ in 0..JOBS {
        let done = done.clone();
        lane.post(move |ctx| {
            for _ in 0..10 {
                let t = std::time::Instant::now();
                while t.elapsed() < std::time::Duration::from_millis(1) {
                    std::hint::spin_loop();
                }
                ctx.checkpoint();
            }
            done.fetch_add(1, Ordering::AcqRel);
        });
    }
    player.play();
    let stop = Arc::new(AtomicBool::new(false));
    let underruns = Arc::new(AtomicU64::new(0));
    let feeder = {
        let (stop, shared, transport, underruns) = (stop.clone(), shared.clone(), player.transport.clone(), underruns.clone());
        let wake = player.wake();
        std::thread::spawn(move || {
            // counted from the ring's first fill: before the first sound the device waits by design (invariant 6)
            let mut filled = false;
            while !stop.load(Ordering::Acquire) {
                if transport.is_playing() {
                    if ring.slots() >= QUANTUM * 2 {
                        filled = true;
                        for _ in 0..QUANTUM * 2 {
                            let _ = ring.pop();
                        }
                        shared.consumed_frames.fetch_add(QUANTUM as i64, Ordering::AcqRel);
                    } else if filled {
                        underruns.fetch_add(1, Ordering::Relaxed);
                    }
                    wake.notify();
                }
                std::thread::sleep(std::time::Duration::from_millis(21));
            }
        })
    };
    let deadline = kt_time::test_deadline();
    while done.load(Ordering::Acquire) < JOBS {
        assert!(std::time::Instant::now() < deadline, "the pending work did not finish: {} of {JOBS}", done.load(Ordering::Acquire));
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    assert!(player.transport.is_playing(), "the work finished only after the play");
    // a second of play after the work: the pressure's hold is over and the ring keeps up
    std::thread::sleep(std::time::Duration::from_millis(1000));
    player.pause();
    stop.store(true, Ordering::Release);
    feeder.join().unwrap();
    assert_eq!(underruns.load(Ordering::Relaxed), 0, "the device was short of sound while the background worked");
}

/// t4816 (found-defects 1260): a slow render does not starve the ring. On the bench's device, clocked by the wall, a burst
/// that takes 17 ms of a burst's 21 is a play the ring keeps up with: the sound is whole. A running pass is cut by its
/// span (t4815) and is NOT followed by the sleep — with the 8 ms behind every cut pass a burst came 25 ms apart, the ring
/// drained in about two seconds and the device was short on every callback (measured on that variant: 7170 underruns in
/// 2.6 s). The bound leaves room for a loaded machine; the variant is three times past it. The pass's span itself is t4815's:
/// without it the old pass never ended and the ring stayed full (nought underruns on that variant's bench).
#[test]
fn t4816_a_slow_render_does_not_starve_the_ring() {
    use kt_engine::preview_bench::{BenchOptions, play_range};
    use std::sync::atomic::{AtomicBool, Ordering};
    let mut project = base_project();
    project.clips[0].duration = Tick(90_000 * 50);
    let (player, ring) = Player::new(project, vec![(MediaId(1), synth())]);
    let stop: &'static AtomicBool = Box::leak(Box::new(AtomicBool::new(false)));
    // the hold never outlivives this test, on a panic too
    struct LetGo;
    impl Drop for LetGo {
        fn drop(&mut self) {
            kt_engine::player::hold_pass_bursts_for_tests(0);
        }
    }
    let _let_go = LetGo;
    std::thread::scope(|s| {
        s.spawn(|| {
            play_range(
                &player,
                ring,
                BenchOptions {
                    from: Tick(0),
                    to: Tick(90_000 * 50),
                    quantum: 1024,
                    loop_for: Some(std::time::Duration::from_secs(60)),
                    stop_when: Some(stop),
                    ..Default::default()
                },
            );
        });
        s.spawn(|| {
            // the bench's settle and the start's sound, then the slow render
            std::thread::sleep(std::time::Duration::from_millis(2800));
            kt_engine::player::hold_pass_bursts_for_tests(17);
            std::thread::sleep(std::time::Duration::from_millis(400));
            let before = player.shared.callback_underruns.load(Ordering::Relaxed);
            std::thread::sleep(std::time::Duration::from_millis(2600));
            let short = player.shared.callback_underruns.load(Ordering::Relaxed) - before;
            stop.store(true, Ordering::Release);
            assert!(short <= 2000, "a play at 17 ms a burst was short of sound {short} times in 2.6 s: a pass cut by its span was followed by the sleep");
        });
    });
}
