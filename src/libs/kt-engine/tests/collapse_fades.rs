//! Test t3655b (found-defects 1164, the owner's kkt-26.12.07 J6, spec-engine's review of J6): a video event's edge fade
//! over an outer track looks the same before and after the event is collapsed into a composition. Before J6 the fade
//! went inside AND a copy faded the instance, so the picture faded twice.

use kt_engine::VideoRenderer;
use kt_media::synthetic::{AudioPattern, SyntheticSource};
use kt_model::*;
use kt_time::Tick;

const W: u32 = 320;
const H: u32 = 180;
const SEC: i64 = 90_000;

fn event(id: u64, lane: u32, start: i64, dur: i64, source_in: i64) -> ClipEvent {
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
        kind: ClipKind::Video,
        lane,
        start: Tick(start),
        duration: Tick(dur),
        source_in: Tick(source_in),
        media: MediaId(1),
        gain_db: 0.0,
        reversed: false,
        fx_bypass: vec![],
        fx_auto: vec![],
        fx: Vec::new(),
        opacity: 1.0,
        fx_off: false,
        fx_in: Vec::new(),
    }
}

/// Every layer the plan names, warm, and the frame at `t`.
fn frame(p: &Project, t: Tick) -> Vec<u8> {
    use kt_media::MediaSource;
    let vr = VideoRenderer::new(p);
    let cache = kt_cache::BurstCache::new(kt_cache::CacheConfig::default());
    let q = kt_media::Quality::new(W, H);
    let mut synth = SyntheticSource::new(Tick(SEC * 120), AudioPattern::Silence);
    for (media, src_pts, dq) in vr.layers_at(t, q) {
        let f = synth.read_video_frame(src_pts, Some(dq)).unwrap();
        cache.insert_video(kt_engine::source_id(media), Some(dq), kt_engine::video_cache_idx(src_pts), std::sync::Arc::new(f));
    }
    let (out, complete) = kt_gpu::testkit::compose(&vr, &cache, t, q);
    assert!(complete, "frame {t:?}: all layers are warm");
    out
}

#[test]
fn t3655b_a_video_edge_fade_looks_the_same_after_the_collapse() {
    if kt_gpu::testkit::no_gpu(kt_plugins_builtin::install) {
        return;
    }
    let mut p = Project::new(ProjectSettings {
        fps: 30,
        width: W,
        height: H,
        sample_rate: 48000,
        pitch_engine: Default::default(),
        default_shape: Default::default(),
        conform: Default::default(),
        settings_explicit: false, precision: Default::default(),
    });
    p.media.push(MediaRef::new(MediaId(1), "synth:ramp"));
    // the faded event on row 0 shows another moment of the source than the outer track on row 1 under it
    p.clips.push(event(1, 0, SEC, 2 * SEC, 40 * SEC));
    p.clips.push(event(2, 1, 0, 4 * SEC, 0));
    p.ensure_tracks(LaneKind::Video, 2);
    let fade = SEC; // a fade-in of a second
    p.transitions.push(TransitionEvent {
        id: TransitionId(1),
        a: None,
        b: Some(ClipId(1)),
        in_offset: Tick::ZERO,
        out_offset: Tick(fade),
        kind: Default::default(),
        audio: Default::default(),
        auto: Vec::new(),
        invert: false,
    });
    p.validate().expect("the scene is valid");
    let mid = Tick(SEC + fade / 2);
    let before = frame(&p, mid);
    // the fade shows: half way it is neither the outer track alone nor the event at full
    assert_ne!(before, frame(&p, Tick(SEC + fade + SEC / 2)), "the scene shows no fade: the test would prove nothing");
    let mut m = TimelineModel::new(p);
    let mut n = ops::NestCounters::of(m.project());
    let (cmds, _) = ops::collapse_into_sequence(m.project(), &[ClipId(1)], "Piece", n.ids());
    m.apply_batch(cmds).expect("the collapse is applied");
    let after = frame(m.project(), mid);
    kt_gpu::assert_frames_close(&before, &after, W, H, kt_gpu::FrameTol::BILINEAR, "t3655b the fade's middle after the collapse");
}

/// The sound of `[0, frames)` rendered continuously from the start.
fn sound(p: &Project, frames: usize) -> Vec<f32> {
    use kt_engine::{AudioRenderer, DirectFetcher};
    let r = AudioRenderer::new(p);
    let mut f = DirectFetcher::new(None);
    f.add_source(MediaId(1), Box::new(SyntheticSource::new(Tick(SEC * 120), AudioPattern::Sine { hz: 330.0 })));
    let mut out = vec![0f32; frames * kt_time::AUDIO_CHANNELS];
    r.render_frames(&mut f, 0, &mut out);
    out
}

/// Test t3657b (spec-engine's review of source-cycle-exact, F1's engine case): a composition instance's fade-out over its
/// one piece looks and sounds the same after the unfolding, the picture within `FrameTol`, the sound within `AudioTol`.
#[test]
fn t3657b_an_unfolded_fade_looks_and_sounds_the_same() {
    if kt_gpu::testkit::no_gpu(kt_plugins_builtin::install) {
        return;
    }
    let mut p = Project::new(ProjectSettings {
        fps: 30,
        width: W,
        height: H,
        sample_rate: 48000,
        pitch_engine: Default::default(),
        default_shape: Default::default(),
        conform: Default::default(),
        settings_explicit: false, precision: Default::default(),
    });
    p.media.push(MediaRef::new(MediaId(1), "synth:ramp"));
    // a video and an audio event in one link group at 1..3 s over an outer track
    let mut v = event(1, 0, SEC, 2 * SEC, 40 * SEC);
    v.link_group = Some(GroupId(1));
    let mut a = event(3, 0, SEC, 2 * SEC, 40 * SEC);
    a.kind = ClipKind::Audio;
    a.link_group = Some(GroupId(1));
    p.clips.push(v);
    p.clips.push(a);
    p.clips.push(event(2, 1, 0, 4 * SEC, 0));
    p.ensure_tracks(LaneKind::Video, 2);
    p.ensure_tracks(LaneKind::Audio, 1);
    let mut m = TimelineModel::new(p);
    let mut n = ops::NestCounters::of(m.project());
    let (cmds, rep) = ops::collapse_into_sequence(m.project(), &[ClipId(1)], "Piece", n.ids());
    m.apply_batch(cmds).expect("the collapse is applied");
    let fade = SEC;
    let insts: Vec<ClipId> = m.project().clips.iter().filter(|c| Some(c.media) == rep.seq).map(|c| c.id).collect();
    for (k, id) in insts.iter().enumerate() {
        m.apply(Command::AddTransition(TransitionEvent {
            id: TransitionId(10 + k as u64),
            a: Some(*id),
            b: None,
            in_offset: Tick(fade),
            out_offset: Tick::ZERO,
            kind: Default::default(),
            audio: Default::default(),
            auto: Vec::new(),
            invert: false,
        }))
        .expect("a fade-out of the instance");
    }
    let mid = Tick(3 * SEC - fade / 2);
    let frames = (4 * SEC * 48_000 / 90_000) as usize;
    let (pic, snd) = (frame(m.project(), mid), sound(m.project(), frames));
    assert_ne!(pic, frame(m.project(), Tick(SEC + SEC / 2)), "the scene shows no fade: the test would prove nothing");
    let video = insts.iter().copied().find(|id| m.project().clips.iter().any(|c| c.id == *id && c.kind == ClipKind::Video)).unwrap();
    let mut n = ops::NestCounters::of(m.project());
    let (cmds, rep) = ops::expand_instance(m.project(), video, n.ids());
    m.apply_batch(cmds).expect("the unfolding is applied");
    kt_gpu::assert_frames_close(&pic, &frame(m.project(), mid), W, H, kt_gpu::FrameTol::BILINEAR, "t3657b the fade's middle after the unfolding");
    kt_engine::testkit::assert_audio_close(&sound(m.project(), frames), &snd, kt_engine::testkit::AudioTol::CLOSE, "t3657b the sound after the unfolding");
    assert_eq!((rep.fades_carried, rep.fade_dropped), (insts.len(), false), "{rep:?}");
}
