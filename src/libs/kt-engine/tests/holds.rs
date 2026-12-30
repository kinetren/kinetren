//! frame-hold-kinds (the owner's kkt-26.12.05 H30): the engine plays a synced hold as the event's own pause — the frame
//! stands, the sound is silent, both go on from that frame after it — on a file's event and on a composition's.

use kt_engine::{AudioFetcher, AudioRenderer, DirectFetcher, VideoRenderer};
use kt_media::synthetic::{AudioPattern, SyntheticSource};
use kt_model::*;
use kt_time::{AUDIO_CHANNELS, Tick};

const SEC: i64 = 90_000;
const STEP: i64 = SEC / 30;
const Q: kt_media::Quality = kt_media::Quality::new(64, 36);

fn event(id: u64, kind: ClipKind, media: MediaId) -> ClipEvent {
    ClipEvent {
        role: None,
        holds: Vec::new(),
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
        kind,
        lane: 0,
        start: Tick(0),
        duration: Tick(6 * SEC),
        source_in: Tick(SEC),
        media,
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
    let mut p = Project::new(ProjectSettings {
        fps: 30,
        width: 64,
        height: 36,
        sample_rate: 48000,
        pitch_engine: Default::default(),
        default_shape: Default::default(),
        conform: Default::default(),
        settings_explicit: false, precision: Default::default(),
    });
    p.media.push(MediaRef::new(MediaId(1), "synth:ramp"));
    p.clips = clips.into();
    p.normalize();
    p.validate().unwrap();
    p
}

/// The source frame the picture reads at `t` (one layer).
fn frame_at(vr: &VideoRenderer, t: i64) -> i64 {
    let layers = vr.layers_at(Tick(t), Q);
    assert_eq!(layers.len(), 1, "one layer at {t}: {layers:?}");
    layers[0].1.0
}

/// t4421 (frame-hold-kinds D1): a hold of 2 s at 2 s — the picture stands on material 3 s for the hold and goes on from
/// it after, the sound is silent over the hold and goes on after it; an instance of a composition stands at its reel
/// time the same way. t1638's rule (a hold is silence) on the synced hold.
#[test]
fn t4421_the_engine_plays_a_hold_as_a_pause() {
    kt_plugins_builtin::install();
    let mut v = event(1, ClipKind::Video, MediaId(1));
    add_hold(&mut v, Tick(2 * SEC), Tick(2 * SEC));
    v.duration = Tick(6 * SEC);
    let p = project(vec![v.clone()]);
    let vr = VideoRenderer::new(&p);
    assert_eq!(frame_at(&vr, SEC), 2 * SEC, "before the hold the event plays");
    for t in [2 * SEC, 3 * SEC, 4 * SEC - STEP] {
        assert_eq!(frame_at(&vr, t), 3 * SEC, "the frame moved inside the hold at {t}");
    }
    assert_eq!(frame_at(&vr, 4 * SEC), 3 * SEC, "after the hold it goes on from the held frame");
    assert_eq!(frame_at(&vr, 5 * SEC), 4 * SEC, "after the hold the event plays on");

    // the sound: a DC source — 1.0 where it plays, silence over the hold
    let mut a = event(2, ClipKind::Audio, MediaId(1));
    add_hold(&mut a, Tick(2 * SEC), Tick(2 * SEC));
    a.duration = Tick(6 * SEC);
    let p = project(vec![a]);
    let mut f = DirectFetcher::new(None);
    f.add_source(MediaId(1), Box::new(SyntheticSource::new(Tick(SEC * 60), AudioPattern::Dc { value: 1.0 })));
    let f: &mut dyn AudioFetcher = &mut f;
    let frames = 6 * 48_000;
    let mut out = vec![0f32; frames * AUDIO_CHANNELS];
    AudioRenderer::new(&p).render_frames(f, 0, &mut out);
    let at = |s: f64| out[(s * 48_000.0) as usize * AUDIO_CHANNELS];
    assert_eq!(at(1.0), 1.0, "before the hold the sound plays");
    assert_eq!(at(3.0), 0.0, "the hold must be silent");
    assert_eq!(at(5.0), 1.0, "after the hold the sound goes on");

    // a composition: its instance stands at its reel time (reel 3 s at the hold), the reel's own event untouched
    let seq = MediaId(50);
    let mut reel = Sequence::new(seq, "inner");
    let mut inside = event(10, ClipKind::Video, MediaId(1));
    inside.source_in = Tick(0);
    inside.duration = Tick(20 * SEC);
    reel.clips = vec![inside].into();
    let mut inst = event(20, ClipKind::Video, seq);
    add_hold(&mut inst, Tick(2 * SEC), Tick(2 * SEC));
    inst.duration = Tick(6 * SEC);
    let mut p = project(vec![]);
    p.sequences.push(reel);
    p.clips = vec![inst].into();
    p.validate().unwrap();
    let flat = p.effective_clips();
    let vr = VideoRenderer::new(&p);
    for t in [2 * SEC, 3 * SEC + STEP] {
        assert_eq!(frame_at(&vr, t), 3 * SEC, "the composition's frame moved inside the hold at {t}");
    }
    assert_eq!(frame_at(&vr, 5 * SEC), 4 * SEC, "after the hold the composition plays on");
    assert!(flat.iter().any(|c| clip_warp(c).is_some_and(|w| w.used() == 0)), "the instance has no standing piece");
}
