//! ripple-and-trim-modes D4: a rippled region cut keeps the remainders' identities, so the effects' state of the left
//! part lives on (invariant 3).

use kt_engine::{AudioRenderer, DirectFetcher, FxStateStore};
use kt_media::synthetic::{AudioPattern, SyntheticSource};
use kt_model::*;
use kt_time::{AUDIO_BURST_FRAMES, AUDIO_CHANNELS, Tick};

fn project() -> Project {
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
    let d = AUDIO_BURST_FRAMES as i64;
    p.clips.push(ClipEvent {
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
        id: ClipId(1),
        link_group: None,
        kind: ClipKind::Audio,
        lane: 0,
        start: Tick::ZERO,
        duration: Tick::from_audio_frames(24 * d),
        source_in: Tick::ZERO,
        media: MediaId(1),
        gain_db: 0.0,
        reversed: false,
        fx: vec![FxInstance::slowed_reverb(1.0, 0.9, 120.0)],
        fx_bypass: vec![],
        fx_auto: vec![],
        opacity: 1.0,
        fx_off: false,
        fx_in: Vec::new(),
    });
    p.normalize();
    p.validate().unwrap();
    p
}

fn sources() -> DirectFetcher {
    let mut f = DirectFetcher::new(None);
    f.add_source(MediaId(1), Box::new(SyntheticSource::new(Tick(90_000 * 60), AudioPattern::Sine { hz: 330.0 })));
    f
}

/// Six bursts of `first`, then six more of `then` (an edit in the middle of play), with one store.
fn play(first: &Project, then: &Project) -> Vec<f32> {
    let d = AUDIO_BURST_FRAMES as i64;
    let (a, b) = (AudioRenderer::new(first), AudioRenderer::new(then));
    let mut f = sources();
    let mut store = FxStateStore::default();
    let mut out = Vec::new();
    let mut chunk = vec![0f32; d as usize * AUDIO_CHANNELS];
    for i in 0..12 {
        let r = if i < 6 { &a } else { &b };
        // a renderer taken over diffs the effects' state by event id (invariant 3), as the render thread does
        if i == 0 || i == 6 {
            r.sync_fx(&mut store);
        }
        r.render_frames_with(&mut f, &mut store, i * d, &mut chunk);
        if i >= 6 {
            out.extend_from_slice(&chunk);
        }
    }
    out
}

/// t3421: a rippled region cut over the event's middle, made while its start plays, leaves the left part sounding on
/// as if nothing happened: its id is kept, and the render thread's diff by id keeps its reverb's state.
#[test]
fn t3421_a_rippled_region_cut_keeps_the_reverb_running() {
    kt_plugins_builtin::install();
    let d = AUDIO_BURST_FRAMES as i64;
    let p = project();
    let m = TimelineModel::new(p.clone());
    let (a, b) = (Tick::from_audio_frames(12 * d), Tick::from_audio_frames(16 * d));
    let scope = RippleScope { tracks: RippleTracks::All, refs: false };
    let (mut nc, mut ng) = (100, 1);
    let plan = rippled_region_cut(&m, a, b, &scope, None, &mut nc, &mut ng).expect("refused");
    let mut cut = TimelineModel::new(p.clone());
    cut.apply_batch(plan.cmds).unwrap();
    assert!(cut.project().clips.iter().any(|c| c.id == ClipId(1)), "the left remainder lost its id");
    let continuous = play(&p, &p);
    assert!(continuous.iter().any(|s| s.abs() > 1e-3), "scene: the event is silent, nothing is proved");
    assert_eq!(play(&p, cut.project()), continuous, "the rippled cut started the left part's reverb over");
}
