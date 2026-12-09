//! cached-final-render: a cached render copies the GOPs of an earlier export whose frames have the same PICTURE key.
//! t3335, t4139 (the picture key and the plugins' facts, D2). The byte checks with an executor skip without a wgpu
//! adapter.

use kt_engine::moment_key::{picture_key, shape};
use kt_engine::video_plan::{FramePlan, LayerInput, LayerSrc, PlanLayer};
use kt_engine::{VideoGpuExec, VideoRenderer, source_id, video_cache_idx};
use kt_media::{MediaSource, Quality};
use kt_model::*;
use kt_time::Tick;
use std::sync::Arc;

const SEC: i64 = 90_000;
/// One frame at 25 fps.
const FRAME: i64 = SEC / 25;
const Q: Quality = Quality { width: 64, height: 36 };

fn project() -> Project {
    let mut p = Project::new(ProjectSettings {
        fps: 25,
        width: 640,
        height: 360,
        sample_rate: 48000,
        pitch_engine: Default::default(),
        default_shape: Default::default(),
        conform: Default::default(),
        settings_explicit: false,
    });
    p.media.push(MediaRef::new(MediaId(1), "synth:ramp"));
    p
}

fn ev(id: u64, lane: u32, start: i64, dur: i64, media: u64) -> ClipEvent {
    ClipEvent {
        holds: Vec::new(),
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
        source_in: Tick(0),
        media: MediaId(media),
        gain_db: 0.0,
        reversed: false,
        fx: Vec::new(),
        fx_bypass: Vec::new(),
        fx_auto: Vec::new(),
        opacity: 1.0,
        fx_off: false,
        fx_in: Vec::new(),
    }
}

fn title(text: &str) -> GeneratorKind {
    let mut k = GeneratorKind::default_text();
    if let GeneratorKind::Text { text: t, size, .. } = &mut k {
        *t = text.into();
        *size = 0.4;
    }
    k
}

fn plugin(id: &str, values: &[(&str, f64)]) -> FxInstance {
    let mut f = FxInstance::plugin(id).unwrap_or_else(|| panic!("{id}"));
    for (name, v) in values {
        assert!(f.set_param(name, *v), "{id}.{name}");
    }
    f
}

/// The sources of a project as its player raises them.
fn sources(p: &Project) -> Vec<(MediaId, Box<dyn MediaSource>)> {
    let files = p.media.iter().filter_map(|m| Some((m.id, kt_media::factory::open_pseudo(&m.path)?.ok()?)));
    files.chain(kt_engine::gen_sources(p).into_iter().map(|(a, st)| (a, kt_media::factory::open_gen(&st)))).collect()
}

/// A cache that names the sources, and the renderer told of it: what an export builds since `adopt_sources`.
fn renderer(p: &Project, srcs: &[(MediaId, Box<dyn MediaSource>)]) -> (VideoRenderer, Arc<kt_cache::BurstCache>) {
    let cache = Arc::new(kt_cache::BurstCache::new(kt_cache::CacheConfig { max_audio_bytes: 1, max_video_bytes: 64 << 20 }));
    for (m, src) in srcs {
        cache.adopt(source_id(*m), src.identity().expect("a named source"));
    }
    let mut facts = kt_engine::video::SourceFacts::default();
    for (a, s) in srcs {
        facts.observe(*a, s.info());
    }
    let mut v = VideoRenderer::new_with_facts(p, &facts);
    v.set_stream_memo(Arc::new(kt_plugin_api::stream::StreamMemo::new(64 << 20)));
    v.set_source_idents(cache.ident_reader());
    (v, cache)
}

/// A dissolve under a wipe from a vignetted event into a masked one, a Pan3d event under a camera, a title and a reel
/// instance: every kind of field a kernel is given stands in one plan at 1 s.
fn scene() -> Project {
    let mut p = project();
    p.ensure_tracks(LaneKind::Video, 4);
    p.ensure_tracks(LaneKind::Camera, 1);
    let mut a = ev(1, 0, 0, 2 * SEC, 1);
    a.fx = vec![plugin("vignette", &[("strength", 0.4)])];
    let mut b = ev(2, 0, 2 * SEC, 2 * SEC, 1);
    b.source_in = Tick(SEC);
    b.masks.picture = vec![Mask::new(1, "m", MaskShape::Ellipse { cx: 0.5, cy: 0.5, w: 0.5, h: 0.5, rot: 0.0 })];
    let mut c = ev(3, 1, 0, 4 * SEC, 1);
    c.fx = vec![FxInstance::builtin("pan3d")];
    c.opacity = 0.7;
    p.media.push(MediaRef::new(MediaId(3), gen_kind_path(&title(""))));
    let mut t = ev(4, 2, 0, 4 * SEC, 3);
    t.r#gen = Some(title("KEY"));
    let mut reel = Sequence::new(MediaId(77), "reel".to_string());
    let mut inner = ev(10, 0, 0, 4 * SEC, 1);
    inner.fx = vec![plugin("color_grade", &[])];
    reel.clips = vec![inner].into();
    p.sequences.push(reel);
    let mut nested = ev(5, 3, 0, 4 * SEC, 77);
    nested.opacity = 0.5;
    p.clips = vec![a, b, c, t, nested].into();
    p.transitions.push(TransitionEvent {
        id: TransitionId(1),
        a: Some(ClipId(1)),
        b: Some(ClipId(2)),
        in_offset: Tick(SEC / 2),
        out_offset: Tick(SEC / 2),
        kind: TransitionKind::plugin_with("wipe", &[0.0, 0.0, 0.0]).unwrap(),
        audio: Default::default(),
        auto: vec![],
        invert: false,
    });
    p.cameras.push(CameraEvent {
        ease: true,
        id: CameraId(1),
        lane: 0,
        start: Tick(0),
        duration: Tick(10 * SEC),
        name: String::new(),
        cam: CameraParams::default(),
        keyframes: vec![],
        auto: vec![],
    });
    p.normalize();
    p.validate().expect("the scene is valid");
    p
}

fn srcs_of<'p, 'a>(plan: &'p mut FramePlan<'a>) -> Vec<&'p mut LayerSrc<'a>> {
    plan.layers
        .iter_mut()
        .flat_map(|l| match l {
            PlanLayer::One { src, .. } => vec![src],
            PlanLayer::Dissolve { a, b, .. } => vec![a, b],
        })
        .collect()
}

/// The first layer of a file (not a reel's, whose plan is its name).
fn file<'p, 'a>(plan: &'p mut FramePlan<'a>) -> &'p mut LayerSrc<'a> {
    srcs_of(plan).into_iter().find(|s| matches!(s.input, LayerInput::Frame(_)) && s.leaf.durable).expect("a file's layer")
}

/// Test t3335 (cached-final-render D2): every field a kernel is given moves the picture key when changed alone — a
/// file's frame, its blend pair, the resolved chain, the wiring, the masks, the decode step, the camera, the lead, the
/// blend mode, the level, a transition's progress and numbers, the size, a reel's inner frame — and no field of the
/// PLACE does (the media id, the content serial, `fx_hash`, a reel's address, revision and inner tick); the tick moves it
/// only under a chain that reads time. Then every plugin that answers `reads_time() == false` gives byte-equal cooked
/// parameters and GPU graphs at three ticks over its passport's corners (a geometry kernel is given no time at all, and
/// no kernel is given the progress), and the check has teeth: `noise`, which reads time, does not.
#[test]
fn t3335_every_field_that_makes_another_picture_moves_the_key() {
    kt_plugins_builtin::install();
    let p = scene();
    let srcs = sources(&p);
    let (video, cache) = renderer(&p, &srcs);
    let t = Tick(2 * SEC);
    let key = |f: &dyn Fn(&mut FramePlan<'_>)| {
        let mut plan = video.probe_plan(&cache, t, Q);
        f(&mut plan);
        picture_key(&plan).expect("every leaf is named")
    };
    let base = key(&|_| {});
    // scene guards: the dissolve, the camera, the masks and the reel stand in the plan
    {
        let mut plan = video.probe_plan(&cache, t, Q);
        assert!(plan.layers.iter().any(|l| matches!(l, PlanLayer::Dissolve { .. })), "scene guard: the dissolve");
        let all = srcs_of(&mut plan);
        assert!(all.iter().any(|s| s.cam3d.is_some()), "scene guard: the camera");
        assert!(all.iter().any(|s| !s.masks.is_empty()), "scene guard: the masks");
        assert!(all.iter().any(|s| matches!(s.input, LayerInput::Nest(_))), "scene guard: the reel");
    }
    let wiring: &'static [SlotInputs] = Box::leak(Box::new([SlotInputs::default(), SlotInputs::default()]));
    type Edit = Box<dyn Fn(&mut FramePlan<'_>)>;
    let moves: Vec<(&str, Edit)> = vec![
        ("the size", Box::new(|p| p.out_w += 2)),
        ("a frame's time", Box::new(|p| file(p).cache_idx += 1)),
        ("a frame's name", Box::new(|p| file(p).leaf.key ^= 1)),
        ("the blend pair", Box::new(|p| {
            let s = file(p);
            s.blend = Some(kt_engine::video_plan::LayerBlend { leaf: s.leaf, cache_idx: s.cache_idx + 1, k: 1024, content: 0 });
        })),
        ("the resolved chain", Box::new(|p| {
            for s in srcs_of(p) {
                if s.fx.iter().any(|f| f.tag() == "vignette") {
                    let mut fx = s.fx.to_vec();
                    let v = fx.iter_mut().find(|f| f.tag() == "vignette").unwrap();
                    assert!(v.set_param("strength", 0.9));
                    s.fx = kt_engine::video_plan::LayerChain::Owned(fx);
                }
            }
        })),
        ("the wiring", Box::new(move |p| file(p).fx_in = wiring)),
        ("the masks", Box::new(|p| {
            for s in srcs_of(p) {
                if let Some(m) = s.masks.first().cloned() {
                    s.masks.push(m);
                }
            }
        })),
        ("the decode step", Box::new(|p| file(p).src_scale += 1)),
        ("the camera", Box::new(|p| {
            for s in srcs_of(p) {
                if let Some(c) = &mut s.cam3d {
                    c.cam.pos_x += 0.25;
                }
            }
        })),
        ("the lead", Box::new(|p| file(p).lead = None)),
        ("the blend mode", Box::new(|p| file(p).blend_mode = BlendMode::Screen)),
        ("a level", Box::new(|p| {
            for l in &mut p.layers {
                if let PlanLayer::One { alpha_k, .. } = l {
                    *alpha_k -= 1;
                }
            }
        })),
        ("the transition's progress", Box::new(|p| {
            for l in &mut p.layers {
                if let PlanLayer::Dissolve { k, .. } = l {
                    *k += 1;
                }
            }
        })),
        ("the transition's numbers", Box::new(|p| {
            for l in &mut p.layers {
                if let PlanLayer::Dissolve { mix, .. } = l {
                    mix.p[0] += 1.0;
                }
            }
        })),
        ("a reel's inner frame", Box::new(|p| {
            for s in srcs_of(p) {
                if let LayerInput::Nest(n) = &mut s.input {
                    srcs_of(&mut n.plan)[0].cache_idx += 1;
                }
            }
        })),
    ];
    for (what, edit) in &moves {
        assert_ne!(key(edit.as_ref()), base, "{what} did not move the picture key");
    }
    let stays: Vec<(&str, Edit)> = vec![
        ("the media id", Box::new(|p| file(p).source = kt_cache::SourceId(4242))),
        ("the content serial", Box::new(|p| file(p).content ^= 7)),
        ("fx_hash", Box::new(|p| file(p).fx_hash ^= 7)),
        ("the reel's address, revision and inner tick", Box::new(|p| {
            for s in srcs_of(p) {
                if let LayerInput::Nest(n) = &mut s.input {
                    n.seq = MediaId(78);
                    n.content_hash ^= 7;
                    n.inner_t = Tick(n.inner_t.0 + FRAME);
                }
            }
        })),
    ];
    for (what, edit) in &stays {
        assert_eq!(key(edit.as_ref()), base, "{what} is the place, not the picture");
    }
    // the tick: only under a chain that reads time (the scene has none; grain reads it)
    assert_eq!(key(&|p| p.t = Tick(p.t.0 + FRAME)), base, "no chain of the scene reads time");
    let grain = [plugin("noise", &[])];
    let grained = |p: &mut FramePlan<'_>| file(p).fx = kt_engine::video_plan::LayerChain::Owned(grain.to_vec());
    assert_ne!(
        key(&|p| { grained(p); p.t = Tick(p.t.0 + FRAME) }),
        key(&|p| grained(p)),
        "a chain that reads time is keyed by the tick"
    );
    // a plan with a leaf that has no durable name has no picture key
    let mut plan = video.probe_plan(&cache, t, Q);
    file(&mut plan).leaf.durable = false;
    assert_eq!(picture_key(&plan), None, "a leaf with no durable name");

    // the plugins' facts, over their passports' corners
    let mut checked = 0;
    for pl in kt_model::plugin_slot::registry().plugins() {
        if pl.reads_time() {
            continue;
        }
        let m = pl.manifest();
        for vals in corners(m) {
            let at = |tick: i64| {
                let cooked = pl.video().map(|k| k.cook_at(&vals, &kt_plugin_api::TapCtx { stage_w: 64, stage_h: 36, burst_index: tick }));
                let graph = pl.barrier().map(|b| {
                    let mut out = Vec::new();
                    b.gpu_values(&vals, &gpu_ctx(tick), &mut out);
                    format!("{out:?}")
                });
                (cooked.map(|c| c.map(f64::to_bits)), graph)
            };
            let first = at(0);
            for tick in [3 * FRAME, 7 * SEC + 11] {
                assert_eq!(at(tick), first, "`{}` answers reads_time() == false and its kernel moved with the tick at {vals:?}", m.id);
            }
        }
        checked += 1;
    }
    assert!(checked >= 12, "scene guard: the colour and geometry families answer false ({checked})");
    // a transition's kernel is given its numbers and its progress, never the tick (review F2)
    for pl in kt_model::plugin_slot::registry().plugins().filter(|p| p.trans().is_some()) {
        assert!(!pl.reads_time(), "transition `{}` says it reads time, and its kernel is given none", pl.manifest().id);
    }
    // the check has teeth: a plugin that reads time moves with it
    let noise = kt_model::plugin_slot::registry().get(kt_plugin_api::Family::Fx, "noise").expect("noise");
    assert!(noise.reads_time(), "noise reads time");
    let vals: Vec<f64> = noise.manifest().passport.iter().map(|s| s.default).collect();
    let graph = |tick| {
        let mut out = Vec::new();
        noise.barrier().expect("noise is a barrier").gpu_values(&vals, &gpu_ctx(tick), &mut out);
        format!("{out:?}")
    };
    assert_ne!(graph(0), graph(7 * SEC + 11), "the facts' check would not see a kernel that reads time");
}

fn gpu_ctx(burst_index: i64) -> kt_plugin_api::barrier::GpuCtx {
    kt_plugin_api::barrier::GpuCtx { w: 64, h: 36, res_scale: 1, alpha: None, src_has_alpha: false, burst_index, outputs: 0, inputs: 0 }
}

/// The passport's defaults, every row at its floor and every row at its top.
fn corners(m: &kt_plugin_api::Manifest) -> Vec<Vec<f64>> {
    let p = &m.passport;
    vec![p.iter().map(|s| s.default).collect(), p.iter().map(|s| s.min).collect(), p.iter().map(|s| s.max).collect()]
}

/// Three abutting shots — colour-graded footage, footage under film grain, a title — and the same edit after the first
/// shot's tail was trimmed by two frames and the rest rippled earlier.
fn shots(trim: i64) -> Project {
    let mut p = project();
    p.ensure_tracks(LaneKind::Video, 1);
    p.media.push(MediaRef::new(MediaId(3), gen_kind_path(&title(""))));
    let mut a = ev(1, 0, 0, SEC - trim, 1);
    a.fx = vec![plugin("color_grade", &[])];
    let mut b = ev(2, 0, SEC - trim, SEC, 1);
    b.source_in = Tick(2 * SEC);
    b.fx = vec![plugin("color_grade", &[]), plugin("noise", &[])];
    let mut c = ev(3, 0, 2 * SEC - trim, SEC, 3);
    c.r#gen = Some(title("MOVED"));
    // a blurred event above, its tail trimmed the same: its frames stay where they were, only its progress moved
    p.ensure_tracks(LaneKind::Video, 2);
    let mut d = ev(4, 1, 0, SEC - trim, 1);
    d.fx = vec![plugin("blur", &[])];
    p.clips = vec![a, b, c, d].into();
    p.normalize();
    p.validate().expect("the edit is valid");
    p
}

/// Decode what the moment reads into the cache.
fn decode(video: &VideoRenderer, cache: &kt_cache::BurstCache, srcs: &mut [(MediaId, Box<dyn MediaSource>)], t: Tick) {
    for (addr, pts, dq) in video.layers_at(t, Q) {
        let Some((_, s)) = srcs.iter_mut().find(|(m, _)| *m == addr) else { continue };
        let f = s.read_video_frame(pts, Some(dq)).unwrap();
        cache.insert_video(source_id(addr), Some(dq), video_cache_idx(pts), f.into());
    }
}

fn gpu() -> Option<Arc<dyn VideoGpuExec>> {
    kt_plugin_api::compute::install(kt_gpu::compute::open);
    Some(kt_gpu::test_engine()? as Arc<dyn VideoGpuExec>)
}

/// Test t4139 (cached-final-render D2): the first shot's tail is trimmed by two frames and everything after it moves two
/// frames earlier. Every remaining frame of the trimmed shot, and every frame of the moved title, has its former picture
/// key at its new place, and (with an executor) the same composed bytes; the grain's frames, which read time, have new
/// keys. The preview's moment key, which holds the place, moves for the title.
#[test]
fn t4139_a_shot_that_moved_keeps_its_key() {
    kt_plugins_builtin::install();
    let trim = 2 * FRAME;
    let (before, after) = (shots(0), shots(trim));
    let (mut sb, mut sa) = (sources(&before), sources(&after));
    let (vb, cb) = renderer(&before, &sb);
    let (va, ca) = renderer(&after, &sa);
    let key = |v: &VideoRenderer, c: &kt_cache::BurstCache, t: i64| picture_key(&v.probe_plan(c, Tick(t), Q)).expect("named");
    // the trimmed shot where it stays, with the blurred event over it (its length moved its progress, not its picture)
    for f in 0..(SEC - trim) / FRAME {
        assert_eq!(key(&va, &ca, f * FRAME), key(&vb, &cb, f * FRAME), "frame {f} of the trimmed shot under the blurred event");
    }
    // the moved title, two frames earlier
    for f in 0..SEC / FRAME {
        let t = 2 * SEC + f * FRAME;
        assert_eq!(key(&va, &ca, t - trim), key(&vb, &cb, t), "frame {f} of the moved title");
    }
    let mk = |v: &VideoRenderer, c: &kt_cache::BurstCache, t: i64| kt_engine::moment_key::moment_key(&v.probe_plan(c, Tick(t), Q));
    assert_ne!(mk(&va, &ca, 2 * SEC - trim), mk(&vb, &cb, 2 * SEC), "scene guard: the moment key holds the place");
    // the grain reads time: its frames are new
    for f in 0..SEC / FRAME {
        let t = SEC + f * FRAME;
        assert_ne!(key(&va, &ca, t - trim), key(&vb, &cb, t), "frame {f} under grain kept its key");
    }
    // the shape is the same at the same frames, and differs at a cut
    assert_eq!(shape(&va.probe_plan(&ca, Tick(0), Q)), shape(&vb.probe_plan(&cb, Tick(0), Q)));
    assert_ne!(shape(&vb.probe_plan(&cb, Tick(0), Q)), shape(&vb.probe_plan(&cb, Tick(SEC), Q)), "a cut changes the shape");

    // the same bytes at the new place
    let Some(exec) = gpu() else { return };
    let bytes = |v: &VideoRenderer, c: &kt_cache::BurstCache, s: &mut Vec<(MediaId, Box<dyn MediaSource>)>, t: i64| {
        decode(v, c, s, Tick(t));
        let plan = v.frame_plan(c, Tick(t), Q);
        assert!(!plan.starved(), "scene guard: the frame at {t} is whole");
        let mut out = Vec::new();
        assert!(exec.execute_once(&plan, &mut out).unwrap(), "composed");
        out
    };
    for t in [SEC / 2, 2 * SEC + SEC / 2] {
        let moved = if t >= SEC { t - trim } else { t };
        assert_eq!(bytes(&va, &ca, &mut sa, moved), bytes(&vb, &cb, &mut sb, t), "the picture at {t} and its new place");
    }
}
