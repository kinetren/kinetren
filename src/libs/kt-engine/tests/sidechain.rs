//! Tests 769-771, 778 (R.65): a LIVE SIDECHAIN on a track.
//!
//! Ducking has stopped being a snapshot of a curve: the music is quieted by a compressor
//! whose detector listens to the speech track. Here the engine is checked — the order of
//! stages, the key window, a dead and a muted key, the cost of the branch.

use kt_engine::{AudioFetcher, AudioRenderer, DirectFetcher, FxStateStore};
use kt_media::synthetic::{AudioPattern, SyntheticSource};
use kt_model::LaneKind::Audio as A;
use kt_model::*;
use kt_time::{AUDIO_BURST_FRAMES, AUDIO_CHANNELS, Tick};

const CH: usize = AUDIO_CHANNELS;
const D: i64 = AUDIO_BURST_FRAMES as i64;

fn settings() -> ProjectSettings {
    ProjectSettings {
        fps: 30,
        width: 640,
        height: 360,
        sample_rate: 48000,
        pitch_engine: Default::default(),
        default_shape: Default::default(),
        conform: Default::default(),
        settings_explicit: false, precision: Default::default(),
    }
}

fn clip(id: u64, lane: u32, start_f: i64, dur_f: i64, media: u64) -> ClipEvent {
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
        lane,
        start: Tick::from_audio_frames(start_f),
        duration: Tick::from_audio_frames(dur_f),
        source_in: Tick::ZERO,
        media: MediaId(media),
        gain_db: 0.0,
        reversed: false,
        fx: vec![],
        fx_bypass: vec![],
        fx_auto: vec![],
        opacity: 1.0,
        fx_off: false,
        fx_in: Vec::new(),
    }
}

fn project(clips: Vec<ClipEvent>) -> Project {
    let mut p = Project::new(settings());
    let mut ids: Vec<MediaId> = clips.iter().map(|c| c.media).collect();
    ids.sort();
    ids.dedup();
    for id in ids {
        p.media.push(MediaRef::new(id, format!("synth:{}", id.0)));
    }
    p.clips = clips.into();
    p.normalize();
    p.validate().unwrap();
    p
}

fn direct(sources: &[(u64, AudioPattern)]) -> DirectFetcher {
    let mut f = DirectFetcher::new(None);
    for &(id, pat) in sources {
        f.add_source(MediaId(id), Box::new(SyntheticSource::new(Tick(90_000 * 60), pat)));
    }
    f
}

fn stream(p: &Project, f: &mut dyn AudioFetcher, bursts: i64) -> Vec<f32> {
    let r = AudioRenderer::new(p);
    let mut store = FxStateStore::default();
    r.sync_fx(&mut store);
    let mut all = Vec::new();
    let mut buf = vec![0f32; D as usize * CH];
    for i in 0..bursts {
        r.render_frames_with(f, &mut store, i * D, &mut buf);
        all.extend_from_slice(&buf);
    }
    all
}

fn rms(v: &[f32], burst: usize) -> f32 {
    let sl = &v[burst * D as usize * CH..(burst + 1) * D as usize * CH];
    (sl.iter().map(|s| (*s as f64) * (*s as f64)).sum::<f64>() / sl.len() as f64).sqrt() as f32
}

/// MUSIC SEPARATELY: the mix is linear, so the speech's contribution is subtracted by the same
/// render without the music event. This way “did the ducking shift in time” is measured on the music itself,
/// not on the sum, where the speech is louder.
fn music_only(p: &Project, bursts: i64) -> Vec<f32> {
    let full = stream(p, &mut sources(), bursts);
    let mut sp = p.clone();
    sp.clips.retain(|c| c.lane != 0);
    sp.validate().unwrap();
    let speech = stream(&sp, &mut sources(), bursts);
    full.iter().zip(speech.iter()).map(|(a, b)| a - b).collect()
}

fn ducker() -> FxInstance {
    kt_model::FxInstance::plugin_with("compressor", &[-30.0, 12.0, 3.0, 10.0, 0.0]).unwrap()
}

/// Put a chain on a track with its keyed slot's source on `key` (second-source-input: the key is the slot's
/// source, not a row of the device).
fn keyed(t: &mut Track, fx: Vec<FxInstance>, key: Option<TrackId>) {
    keyed_by(t, fx, key.map(sources::SourceOf::Track));
}

/// `keyed` with any source address.
fn keyed_by(t: &mut Track, fx: Vec<FxInstance>, key: Option<sources::SourceOf>) {
    let slot = fx.iter().position(FxInstance::has_key_socket).expect("a keyed slot");
    t.fx = fx;
    t.fx_in.clear();
    assert!(kt_model::set_key_source(&t.fx, &mut t.fx_in, slot, key.map(sources::SourceRef::new)));
}

/// Scene: the music (track 0) sounds continuously, the speech (track 1) in two
/// “lines” with a pause; on the music a compressor with the key on the speech.
fn scene(key_on_music: bool) -> (Project, TrackId, TrackId) {
    let clips = vec![
        clip(1, 0, 0, 12 * D, 1),  // music: a flat tone the whole run
        clip(2, 1, D, 2 * D, 2),   // speech: line 1
        clip(3, 1, 7 * D, 2 * D, 2), // speech: line 2
    ];
    let mut p = project(clips);
    p.ensure_tracks(A, 2);
    let music = p.track_at(A, 0).unwrap().id;
    let speech = p.track_at(A, 1).unwrap().id;
    if key_on_music {
        keyed(p.track_at_mut(A, 0).unwrap(), vec![ducker()], Some(speech));
    }
    p.validate().unwrap();
    (p, music, speech)
}

fn sources() -> DirectFetcher {
    direct(&[
        (1, AudioPattern::Dc { value: 0.30 }), // the music is quieter than the threshold on its own
        (2, AudioPattern::Dc { value: 0.90 }), // the speech is loud
    ])
}

/// Test 769 (R.65): the music dips under the speech and returns between.
///
/// The MIX is measured against the same mix WITHOUT the key: the speech is the same in both,
/// so the whole difference is the music. Measuring “the music separately” would be a
/// check of the internals, not of what is heard.
#[test]
fn t769_music_ducks_under_speech_live() {
    install();
    let (p, _, _) = scene(true);
    let out = stream(&p, &mut sources(), 12);
    let (p_plain, _, _) = scene(false);
    let plain = stream(&p_plain, &mut sources(), 12);

    // UNDER THE SPEECH: the same speech, but the mix is quieter — the music dipped
    for b in [1usize, 2, 7, 8] {
        assert!(
            rms(&out, b) < rms(&plain, b) * 0.9,
            "burst {b}: the music did not dip under the speech ({} against {})",
            rms(&out, b),
            rms(&plain, b)
        );
    }
    // BETWEEN THE SPEECH: it returned to its own level
    for b in [5usize, 6, 11] {
        assert!(
            (rms(&out, b) - rms(&plain, b)).abs() < rms(&plain, b) * 0.05,
            "burst {b}: between the lines the level must return ({} against {})",
            rms(&out, b),
            rms(&plain, b)
        );
    }
    // and before the first line there is no ducking yet
    assert!((rms(&out, 0) - rms(&plain, 0)).abs() < 1e-6, "ducking started before the speech");
}

/// Test 770 (R.65): the order of stages by key, alignment, determinism.
#[test]
fn t770_stage_order_alignment_and_determinism() {
    install();
    // a key BELOW the target by rank (speech — track 1, music — 0): the order
    // must be determined by dependency, not by the row's rank
    let (mut p, _, _speech) = scene(true);
    // the key track has ITS OWN chain — its output is heard by both the mix and the detector
    p.track_at_mut(A, 1).unwrap().fx = vec![FxInstance::gain(-2.0)];
    p.validate().unwrap();
    let a = stream(&p, &mut sources(), 12);

    // the same render with DIFFERENT chunk boundaries — byte-for-byte
    let r = AudioRenderer::new(&p);
    let mut store = FxStateStore::default();
    r.sync_fx(&mut store);
    let mut f = sources();
    let mut b = Vec::new();
    let mut half = vec![0f32; (D as usize / 2) * CH];
    for i in 0..24 {
        r.render_frames_with(&mut f, &mut store, i * (D / 2), &mut half);
        b.extend_from_slice(&half);
    }
    assert_eq!(a, b, "the render depends on chunk boundaries — this is not determinism");

    // LOOKAHEAD at the target: a limiter in the music chain shifts its input window,
    // and the key must arrive at THE SAME window — the ducking does not “drift” in time.
    // We measure the MUSIC SEPARATELY: on the sum the speech is louder and masks the dip.
    let (mut p2, _, sp2) = scene(false);
    keyed(p2.track_at_mut(A, 0).unwrap(), vec![FxInstance::builtin("limiter"), ducker()], Some(sp2));
    p2.validate().unwrap();
    let with_key = music_only(&p2, 12);
    let (mut p3, _, _) = scene(false);
    // the reference — THE SAME chain without the instrument: a compressor with a silent key
    // must be transparent, and with a speech key — quieten
    p3.track_at_mut(A, 0).unwrap().fx = vec![FxInstance::builtin("limiter")];
    p3.validate().unwrap();
    let no_key = music_only(&p3, 12);
    for b in [2usize, 8] {
        assert!(
            rms(&with_key, b) < rms(&no_key, b) * 0.5,
            "burst {b}: with lookahead in the target chain the ducking drifted from the speech ({} against {})",
            rms(&with_key, b),
            rms(&no_key, b)
        );
    }
    // …and in the pause the key is silent, and with it sounds exactly the same as without it
    assert!(
        (rms(&with_key, 6) - rms(&no_key, 6)).abs() < rms(&no_key, 6) * 0.05,
        "in a pause the key must be transparent: {} against {}",
        rms(&with_key, 6),
        rms(&no_key, 6)
    );
}

/// Test 771 (R.65): a dead and a muted key.
#[test]
fn t771_dead_and_muted_key() {
    install();
    // --- DEAD KEY: there is no track with such an id -------------------------
    let (mut p, _, _) = scene(false);
    keyed(p.track_at_mut(A, 0).unwrap(), vec![ducker()], Some(TrackId(9999)));
    p.validate().unwrap();
    let dead = stream(&p, &mut sources(), 12);
    assert!(dead.iter().all(|s| s.is_finite()), "the dead key gave non-numbers");

    // …and the instrument works as an ORDINARY compressor: its own input is above the threshold,
    // so the music is compressed in the PAUSE as well (evenly, without ducking)
    let (mut p_self, _, _) = scene(false);
    p_self.track_at_mut(A, 0).unwrap().fx = vec![ducker()];
    p_self.validate().unwrap();
    let selfkey = stream(&p_self, &mut sources(), 12);
    for b in [5usize, 6, 11] {
        assert!(
            (rms(&dead, b) - rms(&selfkey, b)).abs() < 1e-6,
            "burst {b}: with a dead key the sound must match the ordinary compressor ({} against {})",
            rms(&dead, b),
            rms(&selfkey, b)
        );
    }

    // --- MUTED KEY: no ducking -------------------------------
    let (mut p2, _, _) = scene(true);
    p2.track_at_mut(A, 1).unwrap().mute = true;
    p2.validate().unwrap();
    let muted = stream(&p2, &mut sources(), 12);
    let lvl = rms(&muted, 0);
    for b in 1..12usize {
        assert!(
            (rms(&muted, b) - lvl).abs() < lvl * 0.05,
            "burst {b}: a muted key must not duck the music ({} against {lvl})",
            rms(&muted, b)
        );
    }
}

/// Test 778 (R.65): the cost of the key branch is measured, not declared.
#[test]
fn t778_key_branch_cost_is_measured() {
    install();
    let (p_key, _, _) = scene(true);
    let (p_plain, _, _) = scene(false);
    let run = |p: &Project| {
        let t = std::time::Instant::now();
        let _ = stream(p, &mut sources(), 12);
        t.elapsed().as_secs_f64()
    };
    // warm-up (the first run pulls the decode and allocations)
    let _ = run(&p_key);
    let _ = run(&p_plain);
    let with = (0..3).map(|_| run(&p_key)).fold(f64::MAX, f64::min);
    let without = (0..3).map(|_| run(&p_plain)).fold(f64::MAX, f64::min);
    // the key branch is a second run of the speech track: the ceiling is generous —
    // the claim here is about the ORDER of cost, not about microseconds
    assert!(
        with < without * 4.0 + 0.05,
        "the key branch is too costly: {with:.4} s against {without:.4} s without the key"
    );
}

/// The plugin set of this binary: the built-ins plus `key_echo` (t995), installed once.
fn install() {
    kt_plugins_builtin::install_with(|reg| {
        reg.register_for_test(std::sync::Arc::new(KeyEcho::new())).expect("key_echo registers");
    });
}

/// A test plugin with a key input and nothing else: its output IS the key signal (silence
/// without one). The engine has no line naming it — if the key reaches it, the routing is the
/// row's role, not the kind.
struct KeyEcho {
    m: kt_plugin_api::Manifest,
}

impl KeyEcho {
    fn new() -> KeyEcho {
        use kt_plugin_api::*;
        KeyEcho {
            m: Manifest {
                id: "key_echo".into(),
                media: Media::AudioFx,
                passport: vec![],
                rows: vec![],
                decl: Decl {
                    state: true,
                    sources: &[SourceDecl { name_key: "fxsrc.key", kind: SourceKind::Sound }],
                    ..Decl::default()
                },
                ui: UiDecl { name: "Key echo", category_key: "fxreg.cat.dynamics", keywords_key: "fxreg.kw.compressor", ..UiDecl::default() },
            },
        }
    }
}

impl kt_plugin_api::Plugin for KeyEcho {
    fn manifest(&self) -> &kt_plugin_api::Manifest {
        &self.m
    }
    fn audio(&self) -> Option<&dyn kt_plugin_api::AudioKernel> {
        Some(self)
    }
}

impl kt_plugin_api::AudioKernel for KeyEcho {
    fn build(&self, _opts: &kt_plugin_api::HostOpts) -> Box<dyn kt_plugin_api::AudioState> {
        Box::new(KeyEchoState)
    }
}

struct KeyEchoState;

impl kt_plugin_api::AudioState for KeyEchoState {
    fn apply(&mut self, _k: &[f64], _structural: bool) {}
    fn process(&mut self, buf: &mut [f32], _pos: i64, key: Option<&[f32]>) {
        for (i, s) in buf.iter_mut().enumerate() {
            *s = key.and_then(|k| k.get(i).copied()).unwrap_or(0.0);
        }
    }
    fn reset(&mut self) {}
}

/// Test 995 (plugin-api-stage1, D11.4; capability `plugins`): a host-reference row routes without
/// engine code.
///
/// The compressor's key is its slot's SOUND source (second-source-input; it was a
/// `Store::Ref(RowRole::SidechainKey)` row). (1) The file holds the source on the track's wiring — the
/// track id, absent when none; the device's own text has no key — and the reopened project sounds the
/// same. (2) A second plugin with a sound source input (`key_echo`, registered by this test only) gets
/// the key signal with no engine code naming it: its track's output is the speech. (3) Deleting
/// the key track keeps the key (rule 20, t772), and a NEW track never inherits the dead id, so
/// the key does not start listening to someone else's signal.
#[test]
fn t995_a_host_reference_row_routes_without_engine_code() {
    install();
    // (1) the file form and the reopened sound
    let (p, music, speech) = scene(true);
    let wires = serde_json::to_string(&p.track(music).unwrap().fx_in).unwrap();
    assert!(wires.contains(&format!("\"source\":{{\"of\":{{\"track\":{}}}}}", speech.0)), "the key is not the slot's source: {wires}");
    let slot = serde_json::to_string(&p.track(music).unwrap().fx[0]).unwrap();
    assert!(!slot.contains("key"), "the device still writes a key: {slot}");
    let back = kt_model::project_file::from_text(&kt_model::project_file::to_text(&p, None)).expect("reopens").project;
    let t = back.track(music).unwrap();
    assert_eq!(kt_model::sidechain_keys(&t.fx, &t.fx_in), vec![speech], "the key did not survive the file");
    assert_eq!(stream(&back, &mut sources(), 12), stream(&p, &mut sources(), 12), "the reopened project sounds otherwise");

    // (2) the routing is the row's role: a plugin the engine has never heard of gets the key
    let (mut pe, music_e, speech_e) = scene(false);
    let echo = FxInstance::plugin("key_echo").expect("the test plugin is installed");
    keyed(pe.track_mut(music_e).unwrap(), vec![echo], Some(speech_e));
    pe.validate().unwrap();
    // the music track's whole output is the echo: the mix minus the same scene without the plugin
    // is the echo less the music it replaced
    let (plain, _, _) = scene(false);
    let music = music_only(&plain, 12);
    let echoed: Vec<f32> = stream(&pe, &mut sources(), 12)
        .iter()
        .zip(stream(&plain, &mut sources(), 12).iter())
        .zip(music.iter())
        .map(|((a, b), m)| a - b + m)
        .collect();
    for b in [1usize, 2, 7, 8] {
        assert!((rms(&echoed, b) - 0.9).abs() < 1e-3, "burst {b}: the key did not reach the plugin ({})", rms(&echoed, b));
    }
    for b in [0usize, 4, 5, 11] {
        assert!(rms(&echoed, b) < 1e-6, "burst {b}: a silent key came through ({})", rms(&echoed, b));
    }

    // (3) a deleted key track: its id is not handed to the next new track
    let (mut pd, music_d, speech_d) = scene(true);
    pd.clips.retain(|c| c.lane != 1);
    pd.tracks.retain(|t| t.id != speech_d);
    pd.ensure_tracks(A, 2);
    let new = pd.track_at(A, 1).unwrap().id;
    assert_ne!(new, speech_d, "a new track inherited the dead key's id — the key now listens to it");
    let t = pd.track(music_d).unwrap();
    assert_eq!(kt_model::sidechain_keys(&t.fx, &t.fx_in), vec![speech_d], "the dead key was rewritten");
}

/// t2375 (kept-mix-settle, the class walk): a seek resets the key branch too. The key track's own
/// chain (a delay here) and its events' processors live in the target's key branch; left as they
/// were, they went on across the jump as a seam and rang the old place into the new place's
/// detector. Two seeks to one place sound the same whatever was played before them.
#[test]
fn t2375_a_seek_resets_the_key_branch() {
    install();
    let (mut p, _, speech) = scene(true);
    p.track_mut(speech).unwrap().fx = vec![FxInstance::plugin_with("delay", &[40.0, 0.8, 1.0, 0.0]).unwrap()];
    p.validate().unwrap();
    let r = AudioRenderer::new(&p);
    let at = 7 * D - D / 2;
    // `before`: the bursts played before the seek
    let after_seek = |before: std::ops::Range<i64>| {
        let mut buf = vec![0f32; D as usize * CH];
        let mut store = FxStateStore::default();
        r.sync_fx(&mut store);
        let mut f = sources();
        for i in before {
            r.render_frames_with(&mut f, &mut store, i * D, &mut buf);
        }
        store.reset_all();
        let mut out = Vec::new();
        for i in 0..3 {
            r.render_frames_with(&mut f, &mut store, at + i * D, &mut buf);
            out.extend_from_slice(&buf);
        }
        out
    };
    // through line 1, the key's delay ringing / far past everything, nothing ringing
    assert!(after_seek(0..4) == after_seek(11..12), "the key branch carried the old place across the seek");
}

/// t3364 (track-stage-preroll D1 step 3): a keyed compressor's key branch pre-rolls. The speech
/// track carries a delay, so what keys the music just after a line ends is the line's echo; a
/// seek there started the key branch reset — no echo in the detector, no ducking. Now the stage
/// pre-rolls with its key branch over the key chain's reach, and the ducking at the seek point is
/// the continuous play's; within a tolerance, since the compressor's envelope declares no tail
/// and is warmed only over that reach.
#[test]
fn t3364_a_keyed_stage_prerolls_its_key_branch() {
    install();
    let (mut p, _, speech) = scene(true);
    p.track_mut(speech).unwrap().fx = vec![FxInstance::plugin_with("delay", &[60.0, 0.0, 1.0, 0.0]).unwrap()];
    p.validate().unwrap();
    let r = AudioRenderer::new(&p);
    let at = 9 * D + 200; // line 2 ended 200 frames before: its echo keys the music
    let cont = stream(&p, &mut sources(), 11);
    let mut store = FxStateStore::default();
    r.sync_fx(&mut store);
    let mut seek = vec![0f32; D as usize * CH];
    r.render_frames_with(&mut sources(), &mut store, at, &mut seek);
    let want = &cont[at as usize * CH..(at + D) as usize * CH];
    // the scene: the plain music (no key) is clearly louder than the ducked continuous play
    let (plain, _, _) = scene(false);
    let mut plain_p = plain.clone();
    plain_p.track_mut(speech).unwrap().fx = p.track(speech).unwrap().fx.clone();
    plain_p.validate().unwrap();
    let undecked = stream(&plain_p, &mut sources(), 11);
    let loud = &undecked[at as usize * CH..(at + D) as usize * CH];
    let dip = want.iter().zip(loud).map(|(a, b)| (a - b).abs()).fold(0f32, f32::max);
    assert!(dip > 0.05, "scene guard: the echo ducks the music there ({dip})");
    let err = seek.iter().zip(want).map(|(a, b)| (a - b).abs()).fold(0f32, f32::max);
    assert!(err < dip / 10.0, "the seek's ducking is not the continuous play's: {err} against a dip of {dip}");
}

/// Test t4397 (the sound half: a key from one EVENT): the music's compressor keys on the second line of speech
/// alone (its event, as made), not on its track. The music dips under that line and not under the first; a
/// key on the row below (a place) hears both lines; the event deleted, the key reads nothing.
#[test]
fn t4397_a_key_from_one_event_hears_that_event_only() {
    install();
    let (p_plain, _, _) = scene(false);
    let plain = stream(&p_plain, &mut sources(), 12);
    let (mut p, music, _) = scene(false);
    keyed_by(p.track_mut(music).unwrap(), vec![ducker()], Some(sources::SourceOf::Event(ClipId(3))));
    p.validate().unwrap();
    let out = stream(&p, &mut sources(), 12);
    for b in [7usize, 8] {
        assert!(rms(&out, b) < rms(&plain, b) * 0.9, "burst {b}: no dip under the keyed line ({} against {})", rms(&out, b), rms(&plain, b));
    }
    for b in [1usize, 2] {
        assert!(
            (rms(&out, b) - rms(&plain, b)).abs() < rms(&plain, b) * 0.05,
            "burst {b}: the other line of the same track keyed the music ({} against {})",
            rms(&out, b),
            rms(&plain, b)
        );
    }
    // the row below (a place): both lines
    let (mut q, music_q, _) = scene(false);
    keyed_by(q.track_mut(music_q).unwrap(), vec![ducker()], Some(sources::SourceOf::Place(sources::Place::Below(1))));
    q.validate().unwrap();
    let both = stream(&q, &mut sources(), 12);
    for b in [1usize, 2, 7, 8] {
        assert!(rms(&both, b) < rms(&plain, b) * 0.9, "burst {b}: the place below did not key ({})", rms(&both, b));
    }
    // the keyed event deleted: the source names nothing, the project stays valid, and the device is an
    // ordinary compressor (t771's dead key)
    let mut gone = p.clone();
    gone.clips.retain(|c| c.id != ClipId(3));
    gone.validate().expect("a deleted source is no refusal");
    let mut plain_gone = p_plain.clone();
    plain_gone.clips.retain(|c| c.id != ClipId(3));
    plain_gone.track_mut(music).unwrap().fx = vec![ducker()];
    let a = stream(&gone, &mut sources(), 12);
    let b = stream(&plain_gone, &mut sources(), 12);
    for k in [1usize, 2, 7, 8] {
        assert!((rms(&a, k) - rms(&b, k)).abs() < rms(&b, k) * 0.05, "burst {k}: a deleted key still ducks");
    }
}

/// Test t4397 (the sound half: a key from a composition INSTANCE): the speech moved into a composition, its
/// instance on audio track 2; the music's compressor keyed on the instance ducks under the composition's lines and
/// returns between them, as with the speech on the track itself.
#[test]
fn t4397_a_key_from_an_instance_hears_the_composition() {
    install();
    let (mut p, music, _) = scene(false);
    // the two lines go into a composition; its instance stands on the speech's row for the whole run
    let lines: Vec<ClipEvent> = p.clips.iter().filter(|c| c.lane == 1).cloned().collect();
    p.clips.retain(|c| c.lane != 1);
    let mut s = Sequence::new(MediaId(100), "Speech");
    for mut c in lines {
        c.lane = 0;
        s.clips.push(c);
    }
    s.ensure_tracks(A, 1);
    p.sequences.push(s);
    let mut inst = clip(9, 1, 0, 12 * D, 100);
    inst.source_in = Tick(0);
    p.clips.push(inst);
    p.validate().unwrap();
    let plain = stream(&p, &mut sources(), 12);
    keyed_by(p.track_mut(music).unwrap(), vec![ducker()], Some(sources::SourceOf::Instance(ClipId(9))));
    p.validate().unwrap();
    let out = stream(&p, &mut sources(), 12);
    for b in [1usize, 2, 7, 8] {
        assert!(rms(&out, b) < rms(&plain, b) * 0.9, "burst {b}: no dip under the composition's line ({} against {})", rms(&out, b), rms(&plain, b));
    }
    for b in [5usize, 6] {
        assert!((rms(&out, b) - rms(&plain, b)).abs() < rms(&plain, b) * 0.05, "burst {b}: the music did not return between the lines");
    }
}
