//! loudness-norms (audio-render): the program stage in the player. A test binary of its own: it reads the
//! process-wide work counters.

use kt_engine::export::render_raw_audio_range;
use kt_engine::player::RenderHold;
use kt_engine::{Player, program};
use kt_media::synthetic::{AudioPattern, SyntheticSource};
use kt_model::*;
use kt_time::work::{Work, count};
use kt_time::{AUDIO_CHANNELS, Tick};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};

/// t4202 counts audio renders process-wide (`kt_time::work`): every test here builds a player and renders, so each holds
/// this, or a sibling's bursts land in its count (red beside them, green alone: found-defects 1035).
static SERIAL: std::sync::Mutex<()> = std::sync::Mutex::new(());

const CH: usize = AUDIO_CHANNELS;
const SEC: i64 = 48_000;
/// The device's callback (PipeWire's quantum).
const QUANTUM: usize = 1024;

fn source() -> Box<dyn kt_media::MediaSource> {
    Box::new(SyntheticSource::new(Tick(90_000 * 600), AudioPattern::Sine { hz: 330.0 }))
}

fn project(program: Option<ProgramStage>) -> Project {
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
    p.program = program;
    p
}

/// What the device saw, for a test that asks what was heard after a seek (t4813).
#[derive(Default)]
struct DeviceLog {
    /// Frames heard so far.
    heard: AtomicUsize,
    /// The frame in what was heard that follows the ring's last drop or the transport's last jump.
    from: AtomicUsize,
    /// Drops and jumps so far.
    resets: AtomicU64,
    /// Samples in the ring as the device last looked (sixteen bursts fill it).
    slots: AtomicUsize,
    /// Quanta the device hands out although it does not listen: counted down by the device, one a pop (a test's hand).
    by_hand: AtomicUsize,
}

/// An output device with no clock of its own: while `listen` is set it hands out whole quanta as the ring holds them
/// and keeps what it played; it drops the ring on a flush. `decoded_to` — the project's end in frames: nothing past it
/// is decoded, so its gate stops there (None — no gate).
fn device(
    player: &Player,
    ring: rtrb::Consumer<f32>,
    listen: Arc<AtomicBool>,
    stop: Arc<AtomicBool>,
    decoded_to: Option<i64>,
) -> std::thread::JoinHandle<Vec<f32>> {
    device_with_log(player, ring, listen, stop, decoded_to).0
}

/// The device of [`device`] with what it saw.
fn device_with_log(
    player: &Player,
    mut ring: rtrb::Consumer<f32>,
    listen: Arc<AtomicBool>,
    stop: Arc<AtomicBool>,
    decoded_to: Option<i64>,
) -> (std::thread::JoinHandle<Vec<f32>>, Arc<DeviceLog>) {
    let shared = player.shared.clone();
    let transport = player.transport.clone();
    let cache = player.cache.clone();
    // it has no clock of its own: it waits for the decode of what the render thread reads next (by what was heard,
    // not by the playhead: that moves once a pass, however long the pass)
    let decoded = move |frames: i64| {
        let Some(end) = decoded_to else { return true };
        // nothing past the project's end is decoded: the window stops there (i64::MAX: no end)
        let at = frames / 1024;
        let to = (at + 64).min((end + 1023) / 1024).max(at);
        let have = cache.coverage(kt_cache::SourceId(1), kt_cache::BurstKind::Audio, at..to);
        have.iter().map(|r| r.end - r.start).sum::<i64>() == to - at
    };
    // it drains flushes itself: a start writes nothing while one is pending (found-defects 946)
    shared.drains_flush.store(true, Ordering::Release);
    let log = Arc::new(DeviceLog::default());
    let seen = log.clone();
    let dev = std::thread::spawn(move || {
        let mut heard = Vec::new();
        // The timeline place of the next frame to be heard, and how much was heard since the place was taken. It is
        // taken again at a drop of the ring and at a jump of the transport: a seek moves the place, and counted from
        // what was heard before it alone, a seek back asked the decode of the place the decoder had left, for ever
        // (found-defects 857). Between them the count is by what was heard, not by the playhead (a forward play).
        let mut generation = transport.generation();
        let mut base = transport.playhead_frames();
        let mut since = 0i64;
        while !stop.load(Ordering::Acquire) {
            // the stand's drain takes the product's shape (found-defects 1264): the announce before the
            // take, the compare of generations behind the drain, the flush asked for once more when the
            // generation moved behind it
            shared.draining.store(true, Ordering::Release);
            let before = transport.generation();
            let dropped = shared.flush.swap(false, Ordering::AcqRel);
            if dropped {
                while ring.pop().is_ok() {}
            }
            shared.draining.store(false, Ordering::Release);
            let now = transport.generation();
            if now != before {
                shared.flush.store(true, Ordering::Release);
            }
            if dropped || now != generation {
                generation = now;
                base = transport.playhead_frames();
                since = 0;
                seen.from.store(heard.len() / CH, Ordering::Release);
                seen.resets.fetch_add(1, Ordering::Relaxed);
            }
            seen.slots.store(ring.slots(), Ordering::Release);
            let listening = listen.load(Ordering::Acquire);
            if !(listening || seen.by_hand.load(Ordering::Acquire) > 0)
                || !transport.is_playing()
                || ring.slots() < QUANTUM * CH
                || !decoded(base + since)
            {
                std::thread::sleep(std::time::Duration::from_millis(1));
                continue;
            }
            if !listening {
                seen.by_hand.fetch_sub(1, Ordering::AcqRel);
            }
            for _ in 0..QUANTUM * CH {
                heard.push(ring.pop().unwrap());
            }
            since += QUANTUM as i64;
            seen.heard.store(heard.len() / CH, Ordering::Release);
            shared.consumed_frames.fetch_add(QUANTUM as i64, Ordering::AcqRel);
        }
        heard
    });
    (dev, log)
}

fn wait(what: &str, mut ok: impl FnMut() -> bool) {
    let deadline = kt_time::test_deadline();
    while !ok() {
        assert!(std::time::Instant::now() < deadline, "{what}");
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
}

/// Plays from `from` (a loop — `to`) until the device heard `n` frames.
fn hear(player: &Player, ring: rtrb::Consumer<f32>, from: i64, n: usize) -> Vec<f32> {
    hear_to(player, ring, from, n, i64::MAX - 1024)
}

/// The same, with nothing decoded past `end` (the project's end, in frames).
fn hear_to(player: &Player, ring: rtrb::Consumer<f32>, from: i64, n: usize, end: i64) -> Vec<f32> {
    let (listen, stop) = (Arc::new(AtomicBool::new(false)), Arc::new(AtomicBool::new(false)));
    let dev = device(player, ring, listen.clone(), stop.clone(), Some(end));
    player.pause();
    player.seek(Tick::from_audio_frames(from));
    wait("the seek reached the device", || !player.shared.flush.load(Ordering::Acquire));
    listen.store(true, Ordering::Release);
    player.play();
    wait("the device heard the range", || player.transport.playhead_frames() >= from + n as i64);
    player.pause();
    stop.store(true, Ordering::Release);
    let heard = dev.join().unwrap();
    heard[..n * CH].to_vec()
}

/// t3919b: the forward play and the export from the same start are byte-equal through a stage whose
/// limiter acts; a stage under its ceiling gives the play without one, sample for sample.
#[test]
fn t3919b_the_play_and_the_export_are_one_sound() {
    let _g = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    let from = SEC + 696;
    let n = 2 * SEC as usize;
    let range = Some((Tick::from_audio_frames(from), Tick::from_audio_frames(from + n as i64)));
    for gain in [12.0, 0.0] {
        let p = project(Some(ProgramStage { trim_db: 0.0, measured: Some(ProgramMeasured { lufs: -20.0, dbtp: 1.0, reached: -20.0, target: -14.0, ceiling: -1.0, gain_db: gain, sound: 1 }) }));
        let (player, ring) = Player::new(p.clone(), vec![(MediaId(1), source())]);
        let heard = hear(&player, ring, from, n);
        assert_eq!(player.underruns.load(Ordering::Relaxed), 0);
        let mut export = Vec::new();
        let off = Arc::new(AtomicBool::new(false));
        let s = render_raw_audio_range(&p, vec![(MediaId(1), source())], range, program::params(&p), &off, |_| {}, |c| {
            export.extend_from_slice(c);
            Ok(())
        })
        .unwrap();
        assert!((s.program.unwrap().deepest_db > 1.0) == (gain > 0.0), "scene guard: {:?}", s.program);
        assert!((player.shared.program_cut.load(Ordering::Relaxed) > 100) == (gain > 0.0), "the stage's light");
        let export = &export[..n * CH];
        let bad = heard.iter().zip(export).position(|(a, b)| a.to_bits() != b.to_bits());
        assert_eq!(bad.map(|i| i / CH), None, "gain {gain}: the play leaves the export at that frame");
        if gain == 0.0 {
            let (player, ring) = Player::new(project(None), vec![(MediaId(1), source())]);
            assert!(heard == hear(&player, ring, from, n), "a stage under its ceiling changed the play");
        }
    }
}

/// t4202: a covered loop plays from the kept mix through a stage; its gain is changed by 3 dB, taken
/// away and given back while it plays: no burst is rendered again, the level follows with no step
/// above the material's own, and the loop goes on.
#[test]
fn t4202_a_gain_change_keeps_the_kept_mix() {
    let _g = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    let p = project(Some(ProgramStage { trim_db: 0.0, measured: Some(ProgramMeasured { lufs: -20.0, dbtp: 1.0, reached: -20.0, target: -14.0, ceiling: -1.0, gain_db: -9.0, sound: 1 }) }));
    let (player, ring) = Player::new(p.clone(), vec![(MediaId(1), source())]);
    let (listen, stop) = (Arc::new(AtomicBool::new(false)), Arc::new(AtomicBool::new(false)));
    let dev = device(&player, ring, listen.clone(), stop.clone(), None);
    // a whole number of the tone's periods, so the wrap is no step of the material
    let (from, len) = (SEC, SEC);
    player.pause();
    player.set_loop_region(Some(kt_time::TickRange {
        start: Tick::from_audio_frames(from),
        end: Tick::from_audio_frames(from + len),
    }));
    player.seek(Tick::from_audio_frames(from));
    wait("the seek reached the device", || !player.shared.flush.load(Ordering::Acquire));
    listen.store(true, Ordering::Release);
    player.play();
    // the device has no clock and runs as fast as it is fed: the laps are waited for, not the time
    let laps = |n: u64| {
        let to = player.transport.wraps() + n;
        wait("the loop went on", || player.transport.wraps() >= to);
    };
    laps(4);
    let live = count(Work::AudioRender);
    for program in [
        Some(ProgramStage { trim_db: 0.0, measured: Some(ProgramMeasured { lufs: -20.0, dbtp: 1.0, reached: -20.0, target: -14.0, ceiling: -1.0, gain_db: -6.0, sound: 1 }) }),
        None,
        Some(ProgramStage { trim_db: 0.0, measured: Some(ProgramMeasured { lufs: -20.0, dbtp: 1.0, reached: -20.0, target: -14.0, ceiling: -1.0, gain_db: -6.0, sound: 1 }) }),
    ] {
        player.set_project(project(program));
        player.wait_built();
        laps(4);
    }
    assert_eq!(count(Work::AudioRender), live, "a burst was rendered again after the stage changed");
    player.pause();
    stop.store(true, Ordering::Release);
    let heard = dev.join().unwrap();
    assert_eq!(player.underruns.load(Ordering::Relaxed), 0);
    let left: Vec<f32> = heard.chunks_exact(CH).map(|f| f[0]).collect();
    let top = |a: usize| left[a..a + 4800].iter().fold(0f32, |m, v| m.max(v.abs()));
    let (first, last) = (top(2 * len as usize), top(left.len() - 9600));
    assert!((last / first - 1.4125).abs() < 0.03, "3 dB louder: {first} → {last}");
    let loudest = (0..left.len() / 4800 - 1).map(|k| top(k * 4800)).fold(0f32, f32::max);
    assert!(loudest > first * 2.5, "with the stage away the mix is heard as it is: {loudest}");
    // the tone's own step at the loudest, and a little for the ring of the reverb at the wrap
    let own = left.windows(2).skip(SEC as usize / 2).map(|w| (w[1] - w[0]).abs() / loudest).fold(0f32, f32::max);
    let tone = 2.0 * std::f32::consts::PI * 330.0 / SEC as f32;
    assert!(own < tone * 1.5, "a step of {own} against the tone's {tone}");
}

/// t4500 (program-loudness-levels D1): the project played from its start to its end at 1× is measured live by the
/// pass's meter: the program output equals the export pass through the stage, the mix before the stage equals the
/// pass without one — integrated, LRA and true peak within 0.01; a pause holds the reading, nothing is published at
/// rest, and Reset clears it.
#[test]
fn t4500_the_live_meter_equals_the_pass() {
    let _g = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    use kt_fx::audio::loudness::LoudnessMeter;
    let p = project(Some(ProgramStage { trim_db: 0.0, measured: Some(ProgramMeasured { lufs: -20.0, dbtp: 1.0, reached: -20.0, target: -14.0, ceiling: -1.0, gain_db: 9.0, sound: 1 }) }));
    let end = kt_engine::export::project_range(&p).to_audio_frames();
    let (player, ring) = Player::new(p.clone(), vec![(MediaId(1), source())]);
    let _ = hear_to(&player, ring, 0, end as usize, end);
    wait("the meter published the whole play", || player.live.read().record.frames >= end);
    let live = player.live.read();
    let off = Arc::new(AtomicBool::new(false));
    let pass = |stage| {
        render_raw_audio_range(&p, vec![(MediaId(1), source())], None, stage, &off, |_| {}, |_| Ok(())).unwrap().loudness.unwrap()
    };
    let (after, before) = (pass(program::params(&p)), pass(None));
    assert!(after.dbtp > before.dbtp + 3.0, "scene guard: the stage acts ({} vs {})", after.dbtp, before.dbtp);
    for (what, got, want) in [("after the stage", live.post, after), ("before the stage", live.pre, before)] {
        let (g, w) = (got.integrated.unwrap(), want.lufs.unwrap());
        assert!((g - w).abs() < 0.01, "{what}: integrated {g} vs the pass's {w}");
        assert!((got.lra - want.lra).abs() < 0.01, "{what}: LRA {} vs {}", got.lra, want.lra);
        assert!((got.dbtp - want.dbtp).abs() < 0.01, "{what}: true peak {} vs {}", got.dbtp, want.dbtp);
    }
    // momentary and short-term are the pass meter's last blocks fed the same samples
    let mut meter = kt_fx::audio::loudness::LiveMeter::new();
    let mut pass_meter = LoudnessMeter::new();
    render_raw_audio_range(&p, vec![(MediaId(1), source())], None, None, &off, |_| {}, |c| {
        meter.feed(c);
        pass_meter.feed(c);
        Ok(())
    })
    .unwrap();
    let r = meter.reading();
    assert_eq!(r.momentary.map(|m| (m * 1e6).round()), live.pre.momentary.map(|m| (m * 1e6).round()), "momentary");
    assert_eq!(r.short_term.map(|m| (m * 1e6).round()), live.pre.short_term.map(|m| (m * 1e6).round()), "short-term");
    assert!((r.integrated.unwrap() - pass_meter.finish().lufs.unwrap()).abs() < 0.01);
    // paused: held, and nothing published
    let seq = player.live.read().seq;
    std::thread::sleep(std::time::Duration::from_millis(200));
    assert_eq!(player.live.read().seq, seq, "the meter published at rest");
    assert_eq!(player.live.read().post, live.post, "the pause did not hold the reading");
    player.reset_live();
    wait("Reset cleared the meter", || player.live.read().post.frames == 0);
}

/// t4501 (program-loudness-levels D4): a clean 1× play of the project from its start to its end lands the gain "Match
/// the program" lands, within 0.05 dB, and the same measured value; a play sought while playing, one at 2×, one that
/// started late, one whose sound changed and one that starved are each refused with their reason.
#[test]
fn t4501_a_clean_play_is_a_measurement() {
    let _g = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    use kt_engine::program::{PlayRefusal, play_measurement, stage_from};
    let p = project(None);
    let end = kt_engine::export::project_range(&p).to_audio_frames();
    let (player, ring) = Player::new(p.clone(), vec![(MediaId(1), source())]);
    let _ = hear_to(&player, ring, 0, end as usize, end);
    wait("the meter published the whole play", || player.live.read().record.frames >= end);
    let live = player.live.read();
    let (lufs, dbtp) = play_measurement(&live.record, &live.pre, (0, end), false, true).expect("a clean play measures");
    let by_play = stage_from(&p, lufs, dbtp).expect("under the ceiling: no second pass");
    let off = Arc::new(AtomicBool::new(false));
    let by_pass = program::match_program(&p, &mut |_| vec![(MediaId(1), source())], &off, &mut |_, _| {}).unwrap().unwrap();
    let (play_db, pass_db) = (
        by_play.measured.as_ref().map(|m| m.gain_db).unwrap_or(0.0),
        by_pass.measured.as_ref().map(|m| m.gain_db).unwrap_or(0.0),
    );
    assert!((play_db - pass_db).abs() < 0.05, "the play's gain {play_db} vs the pass's {pass_db}");
    let (a, b) = (by_play.measured.unwrap().lufs, by_pass.measured.unwrap().lufs);
    assert!((a - b).abs() < 0.05, "measured {a} vs {b}");
    // the sound changed during the play (the interface compares the fingerprints): refused
    assert_eq!(play_measurement(&live.record, &live.pre, (0, end), false, false), Err(PlayRefusal::SoundChanged));
    // a late start
    let (player, ring) = Player::new(p.clone(), vec![(MediaId(1), source())]);
    let _ = hear_to(&player, ring, SEC, (end - SEC) as usize, end);
    wait("the late play was measured", || player.live.read().record.frames > 0);
    let late = player.live.read();
    assert!(matches!(play_measurement(&late.record, &late.pre, (0, end), false, true), Err(PlayRefusal::Started(s)) if s >= SEC), "{:?}", late.record);
    // 2×
    let (player, ring) = Player::new(p.clone(), vec![(MediaId(1), source())]);
    player.set_playback_rate(2.0);
    let _ = hear_to(&player, ring, 0, SEC as usize, end);
    let fast = player.live.read();
    assert_eq!(play_measurement(&fast.record, &fast.pre, (0, end), false, true), Err(PlayRefusal::Rate), "{:?}", fast.record);
    // sought while playing
    let (player, ring) = Player::new(p.clone(), vec![(MediaId(1), source())]);
    let (listen, stop) = (Arc::new(AtomicBool::new(true)), Arc::new(AtomicBool::new(false)));
    let dev = device(&player, ring, listen, stop.clone(), Some(end));
    player.play();
    wait("it plays", || player.transport.playhead_frames() > SEC / 2);
    player.seek(Tick::from_audio_frames(2 * SEC));
    wait("the play after the seek was measured", || player.live.read().record.sought && player.live.read().record.frames > 0);
    player.pause();
    stop.store(true, Ordering::Release);
    let _ = dev.join();
    let sought = player.live.read();
    assert_eq!(play_measurement(&sought.record, &sought.pre, (0, end), false, true), Err(PlayRefusal::Sought));
    // a starve: silence went into the stream (invariant 6), the record names where
    let mut starved = live.record;
    starved.starved_at = Some(3 * SEC);
    assert_eq!(play_measurement(&starved, &live.pre, (0, end), false, true), Err(PlayRefusal::Starved(3 * SEC)));
}

/// t4813 (found-defects 857): a seek lands INSIDE a pass of the render thread — before a running pass pushes its
/// rendered burst, and before a start's pass is committed; a test's gate makes it happen on any machine. Nothing of the
/// place before the seek is heard after it: the burst is not pushed, the pass is not committed, the consumer's reset is
/// asked for once more, and the new place is fed from its first frame. The source's samples are their own positions
/// (`AudioPattern::Ramp`), so what was heard says where it is from.
///
/// **The stand has no clock (found-defects 1352).** The device takes a quantum as soon as the ring holds one, for as long
/// as the test thread takes to wake and pause: how many frames follow a mark is no count of the scene's but whatever the
/// machine's slowness left — on the CI's Windows runner 96 000 followed the last seek, the scene's last two seconds,
/// before the pause took, and the silence past the scene's end read as frame 0 (the red of run 51145633501). What a mark
/// proves is the ring's depth after it: a seek lands inside a pass, and the old place can be heard only from what the ring
/// held — a ring and two quanta, `RING + 2 * QUANTUM` frames, which `seek_inside` waits for. So no frame past the
/// SCENE'S END is judged: the check runs from each mark to the next, the last one to the scene's end, and up to there
/// every frame heard is the new place's, frame after frame — on a slow machine more of the proof, never less; past it
/// stands silence, which says nothing of a seek. The device stays listening, not as t4814's (`hear_a_ring`): this scene's
/// is the consumer that keeps up with the render thread, the condition of the half of 857 where a running pass never
/// ended and the new place never came; a device that stops taking fills the ring, and a full ring ends a pass by itself.
/// Caught by a stand of 2026-12-23, the whole crate in the neighbouring threads: on two CPUs the unfixed test was red in
/// 3 of 400 launches of the load's first minute (0 of 2 209 after it); on one CPU neither binary was red —
/// a stand that says nothing there. The numbers are in found-defects 1352.
#[test]
fn t4813_a_seek_inside_a_pass_leaves_nothing_of_the_old_place_in_the_ring() {
    use kt_engine::player::{hold_render_thread_for_tests as hold, render_thread_stands_for_tests as stands};
    let _g = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    // the gates never outlive this test, on a panic too
    struct LetGo;
    impl Drop for LetGo {
        fn drop(&mut self) {
            for at in [RenderHold::Push, RenderHold::Pushing, RenderHold::Commit, RenderHold::Committing] {
                hold(at, false);
            }
        }
    }
    let _let_go = LetGo;
    // the engine's ring, sixteen bursts (`RING_CAPACITY_FRAMES`, private to it)
    const RING: usize = 16 * 1024;
    const RAMP: f32 = 1e6;
    let end = 6 * SEC;
    let mut p = project(None);
    if let Some(c) = p.clips.edit_where(|c| c.id == ClipId(1)) {
        c.fx.clear();
    }
    let ramp = || Box::new(SyntheticSource::new(Tick(90_000 * 600), AudioPattern::Ramp)) as Box<dyn kt_media::MediaSource>;
    let (player, ring) = Player::new(p, vec![(MediaId(1), ramp())]);
    let (listen, stop) = (Arc::new(AtomicBool::new(true)), Arc::new(AtomicBool::new(false)));
    let (dev, log) = device_with_log(&player, ring, listen, stop.clone(), Some(end));
    let mut marks: Vec<(usize, i64)> = Vec::new();
    // a seek made while the render thread stands at `at`; the place it went to is then heard a ring and a quantum deep
    let mut seek_inside = |at: RenderHold, target: i64| {
        let resets = log.resets.load(Ordering::Acquire);
        player.seek(Tick::from_audio_frames(target));
        wait("the seek's flush was drained while the render thread stands", || {
            log.resets.load(Ordering::Acquire) > resets && !player.shared.flush.load(Ordering::Acquire)
        });
        let from = log.from.load(Ordering::Acquire);
        // nothing of the new place is heard while the thread stands: the count starts at the mark
        let heard = log.heard.load(Ordering::Acquire);
        hold(at, false);
        wait("the place of the seek was heard a ring deep", || log.heard.load(Ordering::Acquire) >= heard + RING + 2 * QUANTUM);
        marks.push((from, target));
    };
    // 1. inside the start's pass: its whole ring is rendered and not yet committed
    hold(RenderHold::Commit, true);
    player.play();
    wait("the render thread stands before a commit", || stands(RenderHold::Commit));
    seek_inside(RenderHold::Commit, 2 * SEC);
    // 2. inside a running pass: its burst is rendered and not yet pushed
    hold(RenderHold::Push, true);
    wait("the render thread stands before a push", || stands(RenderHold::Push));
    seek_inside(RenderHold::Push, 4 * SEC);
    player.pause();
    stop.store(true, Ordering::Release);
    let heard = dev.join().unwrap();
    // what followed each seek is its place, frame after frame — to the next seek, the last one to the scene's end: past it
    // the device hears silence, which is no evidence of a seek (found-defects 1352)
    let at = |i: usize| (heard[i * CH] * RAMP).round() as i64;
    let mut wrong = Vec::new();
    for (k, &(from, target)) in marks.iter().enumerate() {
        let to = marks.get(k + 1).map_or(heard.len() / CH, |m| m.0).min(from + (end - target) as usize);
        if let Some(i) = (from..to).find(|&i| at(i) != target + (i - from) as i64) {
            wrong.push(format!("after the seek to frame {target}: frame {} of what followed is from frame {}", i - from, at(i)));
        }
    }
    assert!(wrong.is_empty(), "the place before a seek was heard after it: {}", wrong.join("; "));
}

/// The engine's ring in samples: sixteen bursts (`RING_CAPACITY_FRAMES`, private to the engine); a quantum is a burst (t4814).
const RING_SAMPLES: usize = 16 * 1024 * CH;

/// The device hands out nothing by itself: the ring fills; the gate is set while the ring is full (the thread stands
/// nowhere then), and one quantum by hand leaves room for exactly one burst, which the render thread renders and —
/// standing at `at` — does not push: before the seek's check at `Push`, behind it at `Pushing` (t4814).
fn stand_behind_the_check(listen: &AtomicBool, log: &DeviceLog, at: RenderHold) {
    listen.store(false, Ordering::Release);
    wait("the ring is full", || log.slots.load(Ordering::Acquire) == RING_SAMPLES);
    kt_engine::player::hold_render_thread_for_tests(at, true);
    log.by_hand.store(1, Ordering::Release);
    wait("the render thread stands with a burst not pushed", || {
        kt_engine::player::render_thread_stands_for_tests(at)
    });
    assert_eq!(log.slots.load(Ordering::Acquire), RING_SAMPLES - QUANTUM * CH, "room for exactly one burst");
}

/// A seek to `target` while the render thread stands: the device drains its flush. The mark of what is heard after it,
/// and the drops so far.
fn seek_while_it_stands(log: &DeviceLog, player: &Player, target: i64) -> (usize, u64) {
    let resets = log.resets.load(Ordering::Acquire);
    player.seek(Tick::from_audio_frames(target));
    wait("the seek's flush was drained while the render thread stands", || {
        log.resets.load(Ordering::Acquire) > resets && !player.shared.flush.load(Ordering::Acquire)
    });
    (log.from.load(Ordering::Acquire), log.resets.load(Ordering::Acquire))
}

/// The thread let go: the reset the cut asks for comes, or two passes go by without it.
fn after_the_release(log: &DeviceLog, player: &Player, resets: u64) {
    let passes = player.loop_stats.render_passes.load(Ordering::Acquire);
    wait("the reset the cut asked for came, or two passes went by without it", || {
        log.resets.load(Ordering::Acquire) > resets || player.loop_stats.render_passes.load(Ordering::Acquire) >= passes + 2
    });
}

/// The device takes a ring and a quantum BY HAND — eighteen quanta, counted — and the mark is kept with the place of
/// its seek. Not by listening: the stand has no clock, so a listening device takes as fast as the render thread
/// renders for as long as the test thread takes to wake, and under a load the play ran into the project's end inside
/// a scene's range (2026-12-22: 4 of 400 launches, "frame 96000 … is from frame 0" — the silence past the end).
/// t4813 keeps its listening device and judges no frame past the scene's end instead (found-defects 1352).
fn hear_a_ring(log: &DeviceLog, marks: &mut Vec<(usize, i64)>, from: usize, target: i64) {
    let heard = log.heard.load(Ordering::Acquire);
    log.by_hand.store(RING_SAMPLES / (QUANTUM * CH) + 2, Ordering::Release);
    wait("the place of the seek was taken by hand a ring deep", || {
        log.heard.load(Ordering::Acquire) >= heard + RING_SAMPLES / CH + 2 * QUANTUM
    });
    marks.push((from, target));
}

/// t4814 (found-defects 857, the review's A2): the lines of the fix that t4813 cannot reach, each in a scene of its
/// own — the seek's check BEHIND a push, the reset the cut asks for, the check behind a commit's write, and the second
/// store of `seek_all` behind its generation. The seek lands behind the first check, and both its stores are drained
/// while the thread stands: the burst pushed then, and a start's pass written then, are of the place before the seek
/// and behind the device's reset of it. The pass's next burst is stopped before ITS check, so that check cannot drop
/// the burst one render later: only the check behind the push, with the store at its cut, asks for the reset that
/// drops it — without the check the pass goes on, without the store the burst stays, and the device's hand takes the
/// old place either way; a start's pass written behind its check stays the same way. A burst pushed between a seek's
/// two stores still reads the old generation, and the second store alone drops it. Remove any one of the lines and a
/// scene is red; t4813 stays green. The source's samples are their own positions (`AudioPattern::Ramp`), as in t4813;
/// after the first ring the device takes by hand only, counted.
#[test]
fn t4814_the_seek_is_seen_behind_a_push_behind_a_commit_and_between_the_seekers_two_stores() {
    use kt_engine::player::{
        RenderHold, a_seek_stands_for_tests as a_seek_stands, hold_a_seek_for_tests as hold_a_seek,
        hold_render_thread_for_tests as hold, render_thread_stands_for_tests as stands,
    };
    let _g = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    // the gates never outlive this test, on a panic too
    struct LetGo;
    impl Drop for LetGo {
        fn drop(&mut self) {
            for at in [RenderHold::Push, RenderHold::Pushing, RenderHold::Commit, RenderHold::Committing] {
                hold(at, false);
            }
            hold_a_seek(false);
        }
    }
    let _let_go = LetGo;
    const RAMP: f32 = 1e6;
    let end = 6 * SEC;
    let mut p = project(None);
    if let Some(c) = p.clips.edit_where(|c| c.id == ClipId(1)) {
        c.fx.clear();
    }
    let ramp = || Box::new(SyntheticSource::new(Tick(90_000 * 600), AudioPattern::Ramp)) as Box<dyn kt_media::MediaSource>;
    let (player, ring) = Player::new(p, vec![(MediaId(1), ramp())]);
    let (listen, stop) = (Arc::new(AtomicBool::new(true)), Arc::new(AtomicBool::new(false)));
    let (dev, log) = device_with_log(&player, ring, listen.clone(), stop.clone(), Some(end));
    player.play();
    wait("the start's ring was heard", || log.heard.load(Ordering::Acquire) >= RING_SAMPLES / CH + 2 * QUANTUM);
    let mut marks: Vec<(usize, i64)> = Vec::new();
    // 1. behind the check of a running pass's burst: the seek lands after it, and both its stores are drained while
    //    the thread stands — the ring is empty, and the burst is pushed behind that drain. The pass's next burst is
    //    stopped before its own check (the gate of a push): without the check behind the push the pass goes on, and
    //    the device, taking one quantum by hand, hears the old place after the seek; with the check and without the
    //    store at the cut the pass ends and the same hand takes the same burst; with both the cut asks for the reset
    //    at once, and the quantum is the new place's first.
    stand_behind_the_check(&listen, &log, RenderHold::Pushing);
    let (from, resets) = seek_while_it_stands(&log, &player, 4 * SEC);
    let passes = player.loop_stats.render_passes.load(Ordering::Acquire);
    hold(RenderHold::Push, true);
    hold(RenderHold::Pushing, false);
    wait("the cut's reset came, or the pass ended, or the thread stands before its next push", || {
        log.resets.load(Ordering::Acquire) > resets
            || player.loop_stats.render_passes.load(Ordering::Acquire) > passes
            || stands(RenderHold::Push)
    });
    let heard = log.heard.load(Ordering::Acquire);
    log.by_hand.store(1, Ordering::Release);
    wait("the device took one quantum", || log.heard.load(Ordering::Acquire) >= heard + QUANTUM);
    hold(RenderHold::Push, false);
    hear_a_ring(&log, &mut marks, from, 4 * SEC);
    // 2. behind the check of a start's pass: a first seek's start's pass is rendered and stands; a second seek lands,
    //    and the pass is written behind the device's reset of it
    hold(RenderHold::Committing, true);
    player.seek(Tick::from_audio_frames(2 * SEC));
    wait("the render thread stands with a start's pass behind its check", || stands(RenderHold::Committing));
    let (from, resets) = seek_while_it_stands(&log, &player, 4 * SEC);
    hold(RenderHold::Committing, false);
    after_the_release(&log, &player, resets);
    hear_a_ring(&log, &mut marks, from, 4 * SEC);
    // 3. between the seeker's two stores: the first is drained while the render thread stands, and the ring is empty
    //    behind it; the pass's bursts are pushed behind that reset under the generation the pass still sees as its
    //    own, until the ring is full and the pass ends — and only then does the seeker store the generation and its
    //    second flush. The seek is this thread's; a thread of the test sets the stage while it stands.
    stand_behind_the_check(&listen, &log, RenderHold::Push);
    hold_a_seek(true);
    let (seen, shared, passes) = (log.clone(), player.shared.clone(), player.loop_stats.clone());
    let stage = std::thread::spawn(move || {
        // the gates are let go on any end of this thread, a panic too
        struct LetGoToo;
        impl Drop for LetGoToo {
            fn drop(&mut self) {
                hold(RenderHold::Push, false);
                hold_a_seek(false);
            }
        }
        let _let_go_too = LetGoToo;
        wait("the seek stands between its two stores", || a_seek_stands());
        wait("the first store was drained", || !shared.flush.load(Ordering::Acquire));
        let before = passes.render_passes.load(Ordering::Acquire);
        let resets = seen.resets.load(Ordering::Acquire);
        hold(RenderHold::Push, false);
        wait("the pass that pushed behind the reset ended", || passes.render_passes.load(Ordering::Acquire) > before);
        resets
    });
    player.seek(Tick::from_audio_frames(SEC));
    let resets = stage.join().unwrap();
    let from = log.from.load(Ordering::Acquire);
    after_the_release(&log, &player, resets);
    hear_a_ring(&log, &mut marks, from, SEC);
    player.pause();
    stop.store(true, Ordering::Release);
    let heard = dev.join().unwrap();
    // what followed each seek is its place, frame after frame
    let at = |i: usize| (heard[i * CH] * RAMP).round() as i64;
    let mut wrong = Vec::new();
    for (k, &(from, target)) in marks.iter().enumerate() {
        let to = marks.get(k + 1).map_or(heard.len() / CH, |m| m.0);
        if let Some(i) = (from..to).find(|&i| at(i) != target + (i - from) as i64) {
            wrong.push(format!("scene {}: frame {} of what followed the seek to frame {target} is from frame {}", k + 1, i - from, at(i)));
        }
    }
    assert!(
        wrong.is_empty(),
        "a seek behind a check was not seen, or its reset not asked for: {} (a wrong frame five and more quanta after the seek is the stand's own race, found-defects 1264)",
        wrong.join("; ")
    );
    assert_eq!(marks.len(), 3);
}

/// t4815 (found-defects 1260): the head of the audio render loop runs between the bursts of a slow pass. A running pass
/// ended only when the ring had no room for a burst, and with a device that keeps up it never ended (before the fix of
/// 857: on 15 of 16 instrumented runs of t4813 the pass did not end — 42 000 frames and more in one pass). What only a
/// pass's head does waited for that end: the fold of the frames the device handed out (the playhead's step), the meter's
/// publish behind it, a change of the sign and a loop region set while it plays. A running pass ends by its time too now
/// (`PASS_SPAN`, the sleep's own length) and is not followed by the sleep. The test's hold makes a burst slow on any
/// machine (30 ms); the device keeps up — it has no clock — so before the cure the pass did not end at all.
#[test]
fn t4815_a_slow_pass_hands_its_head_over_between_its_bursts() {
    use kt_engine::player::{
        hold_pass_bursts_for_tests as slow_bursts, hold_render_thread_for_tests as hold,
        render_thread_stands_for_tests as stands,
    };
    let _g = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    // the hold and the gates never outlive this test, on a panic too
    struct LetGo;
    impl Drop for LetGo {
        fn drop(&mut self) {
            slow_bursts(0);
            for at in [RenderHold::Push, RenderHold::Pushing, RenderHold::Commit, RenderHold::Committing] {
                hold(at, false);
            }
        }
    }
    let _let_go = LetGo;
    const RAMP: f32 = 1e6;
    // a long event: a play must not reach the project's end
    let end = 60 * SEC;
    let mut p = project(None);
    if let Some(c) = p.clips.edit_where(|c| c.id == ClipId(1)) {
        c.fx.clear();
        c.duration = Tick::from_audio_frames(end);
    }
    let ramp = || Box::new(SyntheticSource::new(Tick(90_000 * 600), AudioPattern::Ramp)) as Box<dyn kt_media::MediaSource>;
    let (player, ring) = Player::new(p, vec![(MediaId(1), ramp())]);
    // no decode gate: the source is synthetic, and a reverse play reads a place the gate reads forward
    let (listen, stop) = (Arc::new(AtomicBool::new(true)), Arc::new(AtomicBool::new(false)));
    let (dev, log) = device_with_log(&player, ring, listen, stop.clone(), None);
    player.pause();
    player.seek(Tick::from_audio_frames(10 * SEC));
    wait("the seek reached the device", || !player.shared.flush.load(Ordering::Acquire));
    slow_bursts(30);
    player.play();
    wait("the start's ring was heard", || log.heard.load(Ordering::Acquire) >= RING_SAMPLES / CH + 4 * QUANTUM);
    // 1. a slow play: between its bursts the head folds what the device heard, and the meter publishes
    std::thread::sleep(std::time::Duration::from_millis(100));
    let (passes, seq, head) = (
        player.loop_stats.render_passes.load(Ordering::Acquire),
        player.live.read().seq,
        player.transport.playhead_frames(),
    );
    std::thread::sleep(std::time::Duration::from_millis(900));
    let passes = player.loop_stats.render_passes.load(Ordering::Acquire) - passes;
    let seq = player.live.read().seq - seq;
    let head = player.transport.playhead_frames() - head;
    assert!(passes >= 8, "a slow pass never handed its head over: {passes} passes in 900 ms");
    assert!(head >= 2 * QUANTUM as i64, "the playhead stepped by {head} frames in 900 ms of a slow play");
    assert!(seq >= 2, "the meter published {seq} times in 900 ms of a slow play");
    // 2. reverse pressed inside the pass, behind the check of its push: that burst of the old direction goes out, the
    //    pass ends behind it, and the head follows the press
    hold(RenderHold::Pushing, true);
    wait("the render thread stands behind a push's check", || stands(RenderHold::Pushing));
    let resets = log.resets.load(Ordering::Acquire);
    player.set_playback_rate(-1.0);
    hold(RenderHold::Pushing, false);
    let pressed = std::time::Instant::now();
    wait("the reverse pressed inside a slow pass was followed: the ring of the old direction was dropped", || {
        log.resets.load(Ordering::Acquire) > resets
    });
    let followed = pressed.elapsed();
    wait("the reverse was heard", || log.heard.load(Ordering::Acquire) >= log.from.load(Ordering::Acquire) + 8 * QUANTUM);
    let reverse_from = log.from.load(Ordering::Acquire);
    assert!(followed < std::time::Duration::from_millis(500), "the reverse pressed inside a slow pass was followed after {followed:?}");
    // 3. forward again; a loop region set inside the pass the same way is read by the head: the play wraps in it
    let resets = log.resets.load(Ordering::Acquire);
    player.set_playback_rate(1.0);
    wait("the ring of the reverse was dropped", || log.resets.load(Ordering::Acquire) > resets);
    let wraps = player.transport.wraps();
    hold(RenderHold::Pushing, true);
    wait("the render thread stands behind a push's check again", || stands(RenderHold::Pushing));
    let at = player.transport.playhead_frames();
    player.set_loop_region(Some(kt_time::TickRange {
        start: Tick::from_audio_frames(at - 4 * QUANTUM as i64),
        end: Tick::from_audio_frames(at + SEC / 2),
    }));
    hold(RenderHold::Pushing, false);
    let set = std::time::Instant::now();
    wait("a loop region set inside a slow pass was followed: the play wrapped in it", || player.transport.wraps() > wraps);
    let followed = set.elapsed();
    player.pause();
    stop.store(true, Ordering::Release);
    let heard = dev.join().unwrap();
    assert!(followed < std::time::Duration::from_secs(5), "a loop set inside a slow play wrapped after {followed:?}");
    // what followed the reverse is the place before it, frame after frame
    let at = |i: usize| (heard[i * CH] * RAMP).round() as i64;
    let wrong = (0..4 * QUANTUM).find(|&k| at(reverse_from + k) != at(reverse_from) - k as i64);
    assert_eq!(wrong, None, "after the reverse inside a slow pass: frame {wrong:?} of what followed is not the place before it");
}

/// t4834 (found-defects 1262): a press of reverse made behind the start's commit is caught BETWEEN the
/// halves of that commit. The start's whole pass rendered its ring while the test held the thread at
/// the commit's gate; the reverse was pressed while it stood. The commit lands the ring in two halves
/// with the head's checks between: the first half is dropped (a reset), the second never lands, and
/// what is heard afterwards is the reverse's own place — NOT one fill of the former direction. Before
/// the cure the whole ring landed and the forward-from-zero ramp sounded after the press.
#[test]
fn t4834_a_reverse_pressed_behind_the_start_s_commit_is_caught_between_its_halves() {
    use kt_engine::player::{hold_render_thread_for_tests as hold, render_thread_stands_for_tests as stands};
    let _g = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    struct LetGo;
    impl Drop for LetGo {
        fn drop(&mut self) {
            for at in [RenderHold::Push, RenderHold::Pushing, RenderHold::Commit, RenderHold::Committing] {
                hold(at, false);
            }
        }
    }
    let _let_go = LetGo;
    const RAMP: f32 = 1e6;
    let end = 60 * SEC;
    let mut p = project(None);
    if let Some(c) = p.clips.edit_where(|c| c.id == ClipId(1)) {
        c.fx.clear();
        c.duration = Tick::from_audio_frames(end);
    }
    let ramp = || Box::new(SyntheticSource::new(Tick(90_000 * 600), AudioPattern::Ramp)) as Box<dyn kt_media::MediaSource>;
    let (player, ring) = Player::new(p, vec![(MediaId(1), ramp())]);
    let (listen, stop) = (Arc::new(AtomicBool::new(true)), Arc::new(AtomicBool::new(false)));
    let (dev, log) = device_with_log(&player, ring, listen, stop.clone(), None);
    player.pause();
    // the start's pass renders its whole ring while the commit's gate stands
    hold(RenderHold::Commit, true);
    player.play();
    wait("the render thread stands before the start's commit", || stands(RenderHold::Commit));
    // the reverse pressed while the commit stands
    let resets = log.resets.load(Ordering::Acquire);
    player.set_playback_rate(-1.0);
    let _pressed = std::time::Instant::now();
    hold(RenderHold::Commit, false);
    // the press is caught between the halves: the old ring is dropped (a reset) at once — not never;
    // the wait is bounded by the test's clock (t1671), the caught assert says what a miss means
    while log.resets.load(Ordering::Acquire) == resets
        && std::time::Instant::now() < kt_time::test_deadline()
    {
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    let caught = log.resets.load(Ordering::Acquire) > resets;
    assert!(
        caught,
        "a reverse pressed behind the start's commit was not caught between the halves: no reset in 2 s"
    );
    // the reverse's own place is heard before the pause: the pass that follows the flush renders it
    wait("the reverse's own place is heard after the flush", || {
        log.heard.load(Ordering::Acquire) >= 2 * QUANTUM
    });
    player.pause();
    stop.store(true, Ordering::Release);
    let heard = dev.join().unwrap();
    let at = |i: usize| (heard[i * CH] * RAMP).round() as i64;
    // what is heard after the press is the reverse's own place (descending), never one fill of the
    // former direction: the forward ramp ascending from frame 0, past the first quantum
    let forward_fill = (QUANTUM..2 * QUANTUM).filter(|&k| at(k) == k as i64).count();
    assert_eq!(
        forward_fill, 0,
        "one fill of the former direction sounded after the press: {forward_fill} frames of the forward ramp from frame 0"
    );
}
