//! t1467 (sim-audio-pairs; capabilities `audio-fx`, `plugins`): the engine seats the audio half of a
//! simulated device on the TIMELINE. A VHS deck with a clogged head A loses the sound of field A —
//! the first 20 ms of every PAL tape frame counted from the timeline's zero — on an event that does
//! not start on a field boundary; the slot switched off gives the dry bytes; two renders agree.

use kt_engine::{AudioRenderer, DirectFetcher, FxStateStore};
use kt_media::synthetic::{AudioPattern, SyntheticSource};
use kt_model::*;
use kt_time::{AUDIO_CHANNELS, Tick};

const CH: usize = AUDIO_CHANNELS;
const FS: f64 = 48_000.0;
/// 3.01 s: half a field off the tape's grid — a clip-local seat would swap the fields.
const START: i64 = 144_480;
const DUR: i64 = 48_000;

fn project(fx: Vec<FxInstance>, bypass: Vec<bool>) -> Project {
    let mut p = Project::new(ProjectSettings {
        fps: 25,
        width: 64,
        height: 36,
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
        start: Tick::from_audio_frames(START),
        duration: Tick::from_audio_frames(DUR),
        source_in: Tick(0),
        media: MediaId(1),
        gain_db: 0.0,
        reversed: false,
        fx,
        fx_bypass: bypass,
        fx_auto: vec![],
        opacity: 1.0,
        fx_off: false,
        fx_in: Vec::new(),
    });
    p.validate().unwrap();
    p
}

fn render(p: &Project) -> Vec<f32> {
    let r = AudioRenderer::new(p);
    let mut f = DirectFetcher::new(None);
    f.add_source(MediaId(1), Box::new(SyntheticSource::new(Tick(90_000 * 600), AudioPattern::Sine { hz: 1000.0 })));
    let mut store = FxStateStore::new();
    r.sync_fx(&mut store);
    let mut out = vec![0f32; DUR as usize * CH];
    let stats = r.render_frames_with(&mut f, &mut store, START, &mut out);
    assert_eq!(stats.underruns, 0);
    out
}

#[test]
fn t1467_the_engine_seats_the_device_on_the_timeline() {
    kt_plugins_builtin::install();
    let dry = render(&project(vec![], vec![]));
    let mut tape = FxInstance::plugin("vhs_tape_sound").expect("vhs_tape_sound");
    tape.set_param("rec_a_spacing", 3.0);
    let wet = render(&project(vec![tape.clone()], vec![]));
    // the error while each head reads, on the TIMELINE's tape grid (PAL: 50 fields/s from zero; the
    // next head takes over 6.5 lines before a field's 288 active lines end — 18.016 ms in), 3 ms
    // after each switch left out (the compander's recovery)
    let t_sw = (288.0 - 6.5) * 64e-6;
    let mut e = [0f64; 2];
    let mut k = [0usize; 2];
    for i in (DUR as usize / 4)..DUR as usize {
        let t = (START + i as i64) as f64 / FS;
        let field = ((t * 50.0).floor() as i64 % 2) as usize;
        let tau = t - (t * 50.0).floor() / 50.0;
        let (head, since) = if tau >= t_sw { (1 - field, tau - t_sw) } else { (field, tau + 0.02 - t_sw) };
        if since < 0.003 {
            continue;
        }
        let d = (wet[i * CH] - dry[i * CH]) as f64;
        e[head] += d * d;
        k[head] += 1;
    }
    let rms = [(e[0] / k[0] as f64).sqrt(), (e[1] / k[1] as f64).sqrt()];
    eprintln!("head A {:.4}, head B {:.4}", rms[0], rms[1]);
    assert!(rms[0] > 8.0 * rms[1].max(1e-4), "head A's reading on the timeline's tape is not the lost one: {rms:?}");
    // the slot switched off: the dry bytes
    let off = render(&project(vec![tape.clone()], vec![true]));
    assert!(off == dry, "a switched-off sound slot changed the bytes");
    // determinism
    assert!(render(&project(vec![tape], vec![])) == wet, "two renders differ");
}

/// t2992 (fx-graph D2; capabilities `morpher`, `audio-fx`): a layer's device keeps one device state
/// and each half switches alone. Camera ISP put by a layer over a linked pair: the sound under the
/// layer is byte for byte the event carrying the same microphone half itself; the microphone half
/// switched off gives the dry bytes; the picture's effective chain is the same with the sound half
/// on or off.
#[test]
fn t2992_a_layer_s_sound_half_switches_without_touching_the_picture() {
    kt_plugins_builtin::install();
    let dry = render(&project(vec![], vec![]));
    let mut p = project(vec![], vec![]);
    let mut v = p.clips[0].clone();
    v.id = ClipId(2);
    v.kind = ClipKind::Video;
    p.clips.push(v);
    p.ensure_tracks(LaneKind::Morph, 1);
    let mut isp = FxInstance::plugin("camera_isp").expect("camera_isp");
    isp.set_param("mic_ns_strength", 0.8);
    let mut m = TimelineModel::new(p);
    let start = m.project().clips[0].start;
    let duration = m.project().clips[0].duration;
    m.apply(Command::AddMorpher(MorpherEvent {
        id: MorphId(1),
        lane: 0,
        start,
        duration,
        targets: MorphTargets::Clips { ids: vec![ClipId(1), ClipId(2)] },
        patch: MorphPatch { video_fx: vec![isp], ..Default::default() },
        timed: true,
        strength: 1.0,
        fade_in: Tick::ZERO,
        fade_out: Tick::ZERO,
        enabled: true,
    }))
    .unwrap();
    let on = m.project().clone();
    let mic = on.morphers[0].patch.audio_fx.first().cloned().expect("the layer holds no microphone half");
    assert_eq!(mic.tag(), "camera_isp_sound");
    let layered = render(&on);
    let carried = render(&project(vec![mic], vec![]));
    assert!(layered == carried, "the layer's microphone is not the device the event would carry");
    assert!(layered != dry, "the microphone half changed nothing");
    let mut ev = on.morphers[0].clone();
    ev.patch.audio_bypass = vec![true];
    m.apply(Command::SetMorpher(ev)).unwrap();
    let off = m.project().clone();
    assert!(render(&off) == dry, "the switched-off microphone half still sounds");
    let picture = |p: &Project| p.effective_clips().into_iter().find(|c| c.kind == ClipKind::Video).map(|c| c.active_fx());
    assert_eq!(picture(&on), picture(&off), "switching the sound half moved the picture");
}

/// t3232 (track-device-sound; capability `audio-fx`): the sound half of a device on a whole video
/// track runs in its sound track's stage over the track's sum, seated at timeline zero on the
/// project's grid: it reads the deck at the timeline moment, as the half on an event at the same
/// timeline place does (to float rounding); switched off, the track sounds dry.
#[test]
fn t3232_a_track_s_deck_is_heard_where_the_event_s_is() {
    kt_plugins_builtin::install();
    let mut tape = FxInstance::plugin("vhs_tape_sound").expect("vhs_tape_sound");
    tape.set_param("rec_a_spacing", 3.0);
    // 30 fps: the deck's grid is the tape standard's, not the project's, and must not move with it
    let at30 = |mut p: Project| {
        p.settings.fps = 30;
        p
    };
    let on_event = render(&at30(project(vec![tape.clone()], vec![])));
    let on_track = |bypass: Vec<bool>| {
        let mut p = at30(project(vec![], vec![]));
        let a = p.track_at(LaneKind::Audio, 0).unwrap().id;
        let t = p.track_mut(a).unwrap();
        t.fx = vec![tape.clone()];
        t.fx_bypass = bypass;
        p.validate().unwrap();
        render(&p)
    };
    let wet = on_track(vec![]);
    let dry = render(&at30(project(vec![], vec![])));
    // past the first quarter (the stage starts from silence, the event pre-rolls): the stage sums
    // and chunks the signal its own way, so the samples agree to float rounding, not to the bit
    let late = (wet.len() / 4..wet.len()).map(|i| (wet[i] - on_event[i]).abs()).fold(0f32, f32::max);
    let swing = (wet.len() / 4..wet.len()).map(|i| (on_event[i] - dry[i]).abs()).fold(0f32, f32::max);
    assert!(swing > 0.05, "the scene is degenerate: the deck's effect is {swing}");
    assert!(late < 1e-4, "the track's deck is not the event's deck at the same timeline place: {late}");
    assert_eq!(on_track(vec![true]), dry, "a switched-off half is not dry");
}
