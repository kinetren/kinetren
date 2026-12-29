//! kept-mix-settle: the short loop's start as the output device hears it (kkt-26.11.10 J1, found-defects
//! 390). A test binary of its own: it drives a player.

use kt_engine::{AudioRenderer, DirectFetcher, FxStateStore, Player};
use kt_media::synthetic::{AudioPattern, SyntheticSource};
use kt_model::*;
use kt_time::{AUDIO_BURST_FRAMES, AUDIO_CHANNELS, Tick};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

const CH: usize = AUDIO_CHANNELS;
const BURST: i64 = AUDIO_BURST_FRAMES as i64;
const SEC: i64 = 48_000;
/// The device's callback (PipeWire's quantum).
const QUANTUM: usize = 1024;

fn source() -> Box<dyn kt_media::MediaSource> {
    Box::new(SyntheticSource::new(Tick(90_000 * 600), AudioPattern::Sine { hz: 330.0 }))
}

fn project() -> Project {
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
    p.clips = vec![ClipEvent {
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
        duration: Tick::from_audio_frames(6 * SEC),
        source_in: Tick::ZERO,
        media: MediaId(1),
        gain_db: 0.0,
        reversed: false,
        fx_bypass: vec![],
        fx_auto: vec![],
        fx: vec![FxInstance::plugin_with("slowed_reverb", &[1.0, 0.5, 60.0, 0.4, 0.7, 1.0, 0.0, 0.0, 1.0]).unwrap()],
        opacity: 1.0,
        fx_off: false,
        fx_in: Vec::new(),
    }].into();
    p.ensure_tracks(LaneKind::Audio, 1);
    p
}

/// An output device with no clock of its own: while `listen` is set it hands out whole quanta as
/// the ring holds them and keeps what it played; it drops the ring on a flush.
fn device(
    player: &Player,
    mut ring: rtrb::Consumer<f32>,
    listen: Arc<AtomicBool>,
    stop: Arc<AtomicBool>,
) -> std::thread::JoinHandle<Vec<f32>> {
    let shared = player.shared.clone();
    let transport = player.transport.clone();
    // it drains flushes itself: a start writes nothing while one is pending (found-defects 946)
    shared.drains_flush.store(true, Ordering::Release);
    std::thread::spawn(move || {
        let mut heard = Vec::new();
        while !stop.load(Ordering::Acquire) {
            if shared.flush.swap(false, Ordering::AcqRel) {
                while ring.pop().is_ok() {}
            }
            if !listen.load(Ordering::Acquire) || !transport.is_playing() || ring.slots() < QUANTUM * CH {
                std::thread::sleep(std::time::Duration::from_millis(1));
                continue;
            }
            for _ in 0..QUANTUM * CH {
                heard.push(ring.pop().unwrap());
            }
            shared.consumed_frames.fetch_add(QUANTUM as i64, Ordering::AcqRel);
        }
        heard
    })
}

/// The playhead once a pause has settled: the render thread counted all the device handed out (a pass of the reverb
/// can outlast the 50 ms, and a seek at a playhead read before it stood the play back, found-defects 946).
fn settled_head(player: &Player) -> i64 {
    let mut last = player.transport.playhead_frames();
    let deadline = kt_time::test_deadline();
    loop {
        std::thread::sleep(std::time::Duration::from_millis(50));
        let now = player.transport.playhead_frames();
        if now == last && player.shared.consumed_frames.load(Ordering::Acquire) == 0 {
            return now;
        }
        assert!(std::time::Instant::now() < deadline, "the paused playhead kept moving");
        last = now;
    }
}

fn wait(what: &str, mut ok: impl FnMut() -> bool) {
    let deadline = kt_time::test_deadline();
    while !ok() {
        assert!(std::time::Instant::now() < deadline, "{what}");
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
}

/// t2374: a 230 ms loop whose first part the store holds from an earlier play (his rendereg
/// region, J1). The device hears every lap after the first as the continuous play from the
/// loop's start gives its second lap — the kept lap rings the lap before it, not a reset — byte
/// for byte, with no underrun.
#[test]
fn t2374_a_short_loop_start_is_heard_as_the_continuous_play() {
    let p = project();
    let (player, ring) = Player::new(p.clone(), vec![(MediaId(1), source())]);
    let from = SEC + 696;
    let len = 230 * SEC / 1000;
    let (listen, stop) = (Arc::new(AtomicBool::new(false)), Arc::new(AtomicBool::new(false)));
    let dev = device(&player, ring, listen.clone(), stop.clone());

    // the earlier play: from 200 ms before the region; its first pass (a ring, 341 ms) keeps the
    // region's first ~140 ms as linear play, and the device takes nothing yet
    player.pause();
    player.seek(Tick::from_audio_frames(from - SEC / 5));
    wait("the earlier seek reached the device", || !player.shared.flush.load(Ordering::Acquire));
    let held = |player: &Player| {
        let a = Tick::from_audio_frames(from).0;
        let b = Tick::from_audio_frames(from + 4 * BURST).0;
        player.final_audio_runs().iter().any(|r| r.start <= a && r.end >= b)
    };
    // the device does not take it: the clock stands, and the start's pass is all that renders
    player.play();
    wait("the earlier play was kept", || held(&player));
    player.pause();
    let kept_end = player.final_audio_runs().iter().map(|r| r.end).max().unwrap();
    assert!(kept_end < Tick::from_audio_frames(from + len).0, "scene guard: only part of the first lap is kept");

    // the loop
    player.set_loop_region(Some(kt_time::TickRange { start: Tick::from_audio_frames(from), end: Tick::from_audio_frames(from + len) }));
    player.seek(Tick::from_audio_frames(from));
    wait("the loop's seek reached the device", || !player.shared.flush.load(Ordering::Acquire));
    let under0 = player.shared.callback_underruns.load(Ordering::Relaxed);
    listen.store(true, Ordering::Release);
    player.play();
    let laps = 8;
    wait("the device heard the laps", || player.transport.wraps() >= laps as u64);
    player.pause();
    stop.store(true, Ordering::Release);
    let heard = dev.join().unwrap();
    assert_eq!(player.shared.callback_underruns.load(Ordering::Relaxed), under0);
    assert_eq!(player.underruns.load(Ordering::Relaxed), 0);

    // the continuous play from a seek to the loop's start, in the player's chunks
    let r = AudioRenderer::new(&p);
    let mut fx = FxStateStore::new();
    r.sync_fx(&mut fx);
    let mut f = DirectFetcher::new(None);
    f.add_source(MediaId(1), source());
    let n = (2 * len / BURST + 2) as usize;
    let mut cont = vec![0f32; n * AUDIO_BURST_FRAMES * CH];
    for (i, o) in cont.chunks_exact_mut(AUDIO_BURST_FRAMES * CH).enumerate() {
        r.render_looped_with(&mut f, &mut fx, from..from + len, from + i as i64 * BURST, o);
    }
    let lap = |s: &[f32], k: i64| s[(k * len) as usize * CH..((k + 1) * len) as usize * CH].to_vec();
    assert!(heard.len() as i64 >= (laps as i64 - 1) * len * CH as i64, "heard {} frames", heard.len() / CH);
    assert!(lap(&heard, 1) == lap(&cont, 1), "the second lap is the continuous play's");
    // a lap from the store: the chunk that straddles into the third lap renders live, the rest
    // replays the second
    let head = |k: i64| {
        let a = (k * len) as usize * CH;
        heard[a..a + 480 * CH].iter().map(|v| v * v).sum::<f32>()
    };
    for k in 3..laps as i64 - 1 {
        assert!(lap(&heard, k) == lap(&heard, 3), "lap {k} is the kept lap");
        assert!(head(k) >= 0.5 * head(1), "lap {k} starts hollow: {} against {}", head(k), head(1));
    }
}

/// Test t3665 (the owner's kkt-26.12.05 H31: "a loop region played, paused, its right edge extended, played again: it plays
/// shifted forward"): what the device hears after the region's end moved on a pause goes on from where the play
/// paused, sample after sample, past the former end up to the new one.
#[test]
fn t3665_a_region_extended_on_a_pause_plays_on_from_the_pause() {
    let mut p = project();
    p.clips.edit_all().for_each(|c| c.fx = Vec::new());
    let ramp = || Box::new(SyntheticSource::new(Tick(90_000 * 600), AudioPattern::Ramp)) as Box<dyn kt_media::MediaSource>;
    let (player, mut ring) = Player::new(p, vec![(MediaId(1), ramp())]);
    // the device: a quantum a few milliseconds, while playing; what it heard, frame by frame
    let (stop, heard) = (Arc::new(AtomicBool::new(false)), Arc::new(std::sync::Mutex::new(Vec::<i64>::new())));
    let dev = {
        let (shared, transport, stop, heard) = (player.shared.clone(), player.transport.clone(), stop.clone(), heard.clone());
        // it drains flushes itself: the seek's first quanta written before its drain were lost (found-defects 946)
        shared.drains_flush.store(true, Ordering::Release);
        std::thread::spawn(move || {
            while !stop.load(Ordering::Acquire) {
                if shared.flush.swap(false, Ordering::AcqRel) {
                    while ring.pop().is_ok() {}
                }
                if !transport.is_playing() || ring.slots() < QUANTUM * CH {
                    std::thread::sleep(std::time::Duration::from_millis(1));
                    continue;
                }
                let mut h = heard.lock().unwrap();
                for k in 0..QUANTUM * CH {
                    let v = ring.pop().unwrap();
                    if k % CH == 0 {
                        h.push((v as f64 / 1e-6).round() as i64);
                    }
                }
                drop(h);
                shared.consumed_frames.fetch_add(QUANTUM as i64, Ordering::AcqRel);
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
        })
    };
    let region = |end: i64| Some(kt_time::TickRange { start: Tick::from_audio_frames(SEC), end: Tick::from_audio_frames(end) });
    let last = || heard.lock().unwrap().last().copied();
    player.set_loop_region(region(3 * SEC));
    player.pause();
    player.seek(Tick::from_audio_frames(SEC));
    wait("the seek reached the device", || !player.shared.flush.load(Ordering::Acquire));
    player.play();
    // paused 0.2 s before the former end: the sound rendered ahead crosses it
    wait("the play reached 2.8 s", || last().is_some_and(|f| (3 * SEC - SEC / 5..3 * SEC).contains(&f)));
    player.pause();
    let before = heard.lock().unwrap().len();
    let paused_at = last().unwrap();
    player.set_loop_region(region(4 * SEC));
    player.play();
    wait("the device heard the new end", || heard.lock().unwrap().iter().skip(before).any(|&f| f >= 4 * SEC - QUANTUM as i64));
    player.pause();
    stop.store(true, Ordering::Release);
    dev.join().unwrap();
    let heard = heard.lock().unwrap().clone();
    let after = &heard[before..];
    assert!((after[0] - paused_at - 1).abs() <= QUANTUM as i64, "the Play went on from {}, the play paused at {paused_at}", after[0]);
    let to_end = after.iter().position(|&f| f >= 4 * SEC - 1).unwrap_or(after.len() - 1);
    for w in after[..to_end].windows(2) {
        assert_eq!(w[1], w[0] + 1, "the sound jumped from {} to {} before the new end", w[0], w[1]);
    }
}

/// Test t4610 (found-defects 946, t3665 red under load): the quantum the device handed out as the pause came, which
/// the render thread has not counted yet, counts before an end moved on the pause renders again from where the play
/// stands. Read without it, the seek stood the play that quantum back and its generation dropped the count.
#[test]
fn t4610_a_render_from_where_the_play_stands_counts_the_last_quantum() {
    let (player, ring) = Player::new(project(), vec![(MediaId(1), source())]);
    let (listen, stop) = (Arc::new(AtomicBool::new(true)), Arc::new(AtomicBool::new(false)));
    let dev = device(&player, ring, listen.clone(), stop.clone());
    let region = |end: i64| Some(kt_time::TickRange { start: Tick::from_audio_frames(SEC), end: Tick::from_audio_frames(end) });
    player.set_loop_region(region(5 * SEC));
    player.pause();
    player.seek(Tick::from_audio_frames(SEC));
    wait("the seek reached the device", || !player.shared.flush.load(Ordering::Acquire));
    player.play();
    wait("the loop plays", || player.transport.playhead_frames() > SEC + SEC / 10);
    listen.store(false, Ordering::Release);
    player.pause();
    let head = settled_head(&player);
    let generation = player.transport.generation();
    // the callback's last quantum, counted after the render thread's last pass (it sleeps on the pause)
    player.shared.consumed_frames.fetch_add(QUANTUM as i64, Ordering::AcqRel);
    // the end past both quanta, so neither wraps
    player.set_loop_region(region(head + 2 * QUANTUM as i64 + 4 * BURST));
    assert_eq!(player.transport.generation(), generation + 1, "scene guard: the end moved into the rendered sound");
    assert_eq!(player.transport.playhead_frames(), head + QUANTUM as i64, "the play stood back by the device's last quantum");
    // a callback in flight through the seek counts after its fold, before or after the render thread meets the
    // generation: the same place, it counts (spec-engine's F1 on 946). This half races the render thread: when it meets
    // the generation before the count, the old code is green too (it was red on 7db129b5 on the first of 30 runs); only
    // a seam holding the render thread would make it deterministic
    player.shared.consumed_frames.fetch_add(QUANTUM as i64, Ordering::AcqRel);
    player.wake().notify();
    wait("the render thread counted the quantum in flight", || player.shared.consumed_frames.load(Ordering::Acquire) == 0);
    assert_eq!(player.transport.playhead_frames(), head + 2 * QUANTUM as i64, "the quantum in flight through the seek was dropped");
    stop.store(true, Ordering::Release);
    dev.join().unwrap();
}

/// Test t4611 (found-defects 946, the class): the loop switched off on a pause restarts the render at the playhead on the
/// render thread, which counts first the quantum the device handed out since its last pass.
#[test]
fn t4611_a_loop_switched_off_on_a_pause_counts_the_last_quantum() {
    let (player, ring) = Player::new(project(), vec![(MediaId(1), source())]);
    let (listen, stop) = (Arc::new(AtomicBool::new(true)), Arc::new(AtomicBool::new(false)));
    let dev = device(&player, ring, listen.clone(), stop.clone());
    player.set_loop_region(Some(kt_time::TickRange { start: Tick::from_audio_frames(SEC), end: Tick::from_audio_frames(5 * SEC) }));
    player.pause();
    player.seek(Tick::from_audio_frames(SEC));
    wait("the seek reached the device", || !player.shared.flush.load(Ordering::Acquire));
    player.play();
    wait("the loop plays", || player.transport.playhead_frames() > SEC + SEC / 10);
    listen.store(false, Ordering::Release);
    player.pause();
    // nobody takes the flush the render thread's restart asks: it says the restart ran
    stop.store(true, Ordering::Release);
    dev.join().unwrap();
    let head = settled_head(&player);
    let generation = player.transport.generation();
    player.shared.consumed_frames.fetch_add(QUANTUM as i64, Ordering::AcqRel);
    player.set_loop_region(None);
    assert_eq!(player.transport.generation(), generation, "scene guard: the region's end was far, no seek");
    wait("the render thread restarted at the playhead", || player.shared.flush.load(Ordering::Acquire));
    assert_eq!(player.transport.playhead_frames(), head + QUANTUM as i64, "the play stood back by the device's last quantum");
}

/// Test t3666 (the owner's kkt-26.12.05 H31: "moving the edges live must not restart the region's playback"): while the
/// loop plays, an end moved far past the sound rendered ahead changes nothing of the play; one moved into it renders
/// again from the playhead, which does not move.
#[test]
fn t3666_moving_an_edge_while_playing_does_not_restart_the_loop() {
    let (player, ring) = Player::new(project(), vec![(MediaId(1), source())]);
    let (listen, stop) = (Arc::new(AtomicBool::new(true)), Arc::new(AtomicBool::new(false)));
    let dev = device(&player, ring, listen.clone(), stop.clone());
    let region = |end: i64| Some(kt_time::TickRange { start: Tick::from_audio_frames(SEC), end: Tick::from_audio_frames(end) });
    player.set_loop_region(region(5 * SEC));
    player.pause();
    player.seek(Tick::from_audio_frames(SEC));
    wait("the seek reached the device", || !player.shared.flush.load(Ordering::Acquire));
    player.play();
    wait("the loop plays", || player.transport.playhead_frames() > SEC + SEC / 10);
    player.pause();
    let head = settled_head(&player);
    let generation = player.transport.generation();
    // far past what is rendered ahead: nothing of the play changes
    player.set_loop_region(region(5 * SEC + SEC / 2));
    assert_eq!(player.transport.generation(), generation, "an end moved far ahead restarted the play");
    // into it, on the pause: rendered again at once from where the play stands
    player.set_loop_region(region(head + BURST));
    assert_eq!(player.transport.generation(), generation + 1, "an end moved into the rendered sound kept the former wrap");
    assert_eq!(player.transport.playhead_frames(), head, "the playhead moved");
    stop.store(true, Ordering::Release);
    dev.join().unwrap();
}


/// Test t3668 (spec-engine's F2 of H31): an end dragged through the sound rendered ahead (thirty steps, as a drag sends
/// them) renders it again once, when the end stops, never at each step: each one flushed the ring and cut
/// the effects' tails, a stutter for as long as the edge was dragged near the playhead.
#[test]
fn t3668_an_edge_dragged_near_the_playhead_renders_again_once() {
    let (player, ring) = Player::new(project(), vec![(MediaId(1), source())]);
    let (listen, stop) = (Arc::new(AtomicBool::new(true)), Arc::new(AtomicBool::new(false)));
    let dev = device(&player, ring, listen.clone(), stop.clone());
    let region = |end: i64| Some(kt_time::TickRange { start: Tick::from_audio_frames(SEC), end: Tick::from_audio_frames(end) });
    player.set_loop_region(region(5 * SEC));
    player.pause();
    player.seek(Tick::from_audio_frames(SEC));
    wait("the seek reached the device", || !player.shared.flush.load(Ordering::Acquire));
    player.play();
    wait("the loop plays", || player.transport.playhead_frames() > SEC + SEC / 10);
    // the drag while it plays: thirty steps, each into the sound rendered ahead; each moves the settle's deadline, so
    // no pause between them is needed, and none longer than the settle can come between them on a loaded machine
    // (spec-engine's T1)
    let generation = player.transport.generation();
    for k in 0..30 {
        let head = player.transport.playhead_frames();
        player.set_loop_region(region(head + BURST + k * BURST / 8));
    }
    // one step of the generation in all: a render at each step would make thirty
    wait("the end stood still and nothing was rendered again", || player.transport.generation() > generation);
    wait("the settle is not done", || player.shared.region_due.lock().unwrap().is_none());
    assert_eq!(player.transport.generation(), generation + 1, "rendered again more than once");
    player.pause();
    stop.store(true, Ordering::Release);
    dev.join().unwrap();
}
