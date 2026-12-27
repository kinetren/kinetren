//! fx-graph-dag v2b (capability `video-plan`): an event's effect GRAPH through the engine — the
//! renderer hands the wiring to the one planner, the Merge is the composite's operation, and the
//! keys see the wiring.

use kt_engine::VideoRenderer;
use kt_model::fx_graph::{FxIn, Matte, MatteFrom, SlotInputs};
use kt_model::*;
use kt_time::Tick;
use std::sync::Arc;

const W: u32 = 64;
const H: u32 = 36;
const SPAN: i64 = 90_000;

fn frame() -> Arc<kt_media::VideoFrame> {
    let mut rgba = vec![0u8; (W * H * 4) as usize];
    for y in 0..H {
        for x in 0..W {
            let i = ((y * W + x) * 4) as usize;
            rgba[i] = (x * 4) as u8;
            rgba[i + 1] = (y * 7) as u8;
            rgba[i + 2] = ((x + y) * 3) as u8;
            rgba[i + 3] = 255;
        }
    }
    Arc::new(kt_media::VideoFrame { pts: Tick(0), width: W, height: H, rgba: rgba.into_boxed_slice(), has_alpha: false })
}

fn clip(id: u64, lane: u32, fx: Vec<FxInstance>, fx_in: Vec<SlotInputs>, blend: BlendMode) -> (ClipEvent, BlendMode) {
    (
        ClipEvent { holds: Vec::new(),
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
            start: Tick(0),
            duration: Tick(SPAN),
            source_in: Tick(0),
            media: MediaId(1),
            gain_db: 0.0,
            reversed: false,
            fx,
            fx_bypass: vec![],
            fx_auto: vec![],
            opacity: 1.0,
            fx_off: false,
            fx_in,
        },
        blend,
    )
}

fn project(clips: Vec<(ClipEvent, BlendMode)>) -> Project {
    let mut p = Project::new(ProjectSettings {
        fps: 30,
        width: W,
        height: H,
        sample_rate: 48000,
        pitch_engine: Default::default(),
        default_shape: Default::default(),
        conform: Default::default(),
        settings_explicit: false,
    });
    p.media.push(MediaRef::new(MediaId(1), "synth:ramp"));
    let lanes = clips.iter().map(|(c, _)| c.lane + 1).max().unwrap_or(1);
    p.ensure_tracks(LaneKind::Video, lanes);
    for (c, blend) in clips {
        let lane = c.lane;
        if let Some(i) = track_index(&p.tracks, LaneKind::Video, lane) {
            p.tracks[i].blend = blend;
        }
        p.clips.push(c);
    }
    p.validate().unwrap();
    p
}

fn warm(vr: &VideoRenderer, cache: &kt_cache::BurstCache, t: Tick) {
    let q = kt_media::Quality { width: W, height: H };
    for (media, src_pts, q) in vr.layers_at(t, q) {
        cache.insert_video(kt_engine::source_id(media), Some(q), kt_engine::video::video_cache_idx(src_pts), frame());
    }
}

fn compose(p: &Project, t: Tick) -> Vec<u8> {
    let vr = VideoRenderer::new(p);
    let cache = kt_cache::BurstCache::new(kt_cache::CacheConfig::default());
    warm(&vr, &cache, t);
    let q = kt_media::Quality { width: W, height: H };
    let (out, complete) = kt_gpu::testkit::compose(&vr, &cache, t, q);
    assert!(complete, "the frame did not compose complete");
    out
}

fn duotone() -> FxInstance {
    FxInstance::plugin("duotone").expect("duotone")
}

fn merge(mode: BlendMode, mix: f64) -> FxInstance {
    FxInstance::Merge { mode: MergeMode::Blend(mode), mix }
}

fn merged(main: FxIn, second: FxIn) -> SlotInputs {
    SlotInputs { main, second: Some(second), matte: None, ..Default::default() }
}

/// Test t3204 (fx-graph-dag D5; capability `video-plan`): for each of the nine modes, ONE event
/// whose graph merges a duotone arm over a blurred arm renders the picture of TWO copies of the event
/// stacked on adjacent tracks — the lower with the blur, the upper with the duotone and the blend
/// mode — byte for byte on one device.
#[test]
fn t3204_one_event_with_a_merge_equals_two_stacked_layers() {
    if kt_gpu::testkit::no_gpu(kt_plugins_builtin::install) {
        return;
    }
    let t = Tick(SPAN / 2);
    let blurred = compose(&project(vec![clip(1, 0, vec![FxInstance::blur(6)], vec![], BlendMode::Normal)]), t);
    for mode in BlendMode::ALL {
        let graph = project(vec![clip(
            1,
            0,
            vec![FxInstance::blur(6), duotone(), merge(mode, 1.0)],
            vec![SlotInputs::default(), SlotInputs { main: FxIn::Source, ..Default::default() }, merged(FxIn::Slot(0), FxIn::Prev)],
            BlendMode::Normal,
        )]);
        // the upper track (lane 0 is the top: "lower = higher") carries the blend mode
        let stacked = project(vec![
            clip(1, 0, vec![duotone()], vec![], mode),
            clip(2, 1, vec![FxInstance::blur(6)], vec![], BlendMode::Normal),
        ]);
        let (a, b) = (compose(&graph, t), compose(&stacked, t));
        let diff = a.iter().zip(&b).filter(|(x, y)| x != y).count();
        assert_eq!(diff, 0, "{mode:?}: the Merge differs from the two stacked layers in {diff} bytes");
        assert_ne!(a, blurred, "{mode:?}: the Foreground did nothing — the law would hold vacuously");
    }
}

/// Test t3201 (fx-graph-dag D3): the highlights blurred and laid back — a blur merged over the
/// Source by Screen through the Source's luma — composes the same bytes cold and warm, through a
/// fresh renderer, and as the one-frame chain the testkit runs; it differs from both arms alone.
#[test]
fn t3201_highlights_blurred_and_laid_back() {
    if kt_gpu::testkit::no_gpu(kt_plugins_builtin::install) {
        return;
    }
    let fx = vec![FxInstance::blur(8), merge(BlendMode::Screen, 1.0)];
    let fx_in = vec![
        SlotInputs::default(),
        SlotInputs { main: FxIn::Source, second: Some(FxIn::Prev), matte: Some(Matte { from: FxIn::Source, by: MatteFrom::Luma }), ..Default::default() },
    ];
    let p = project(vec![clip(1, 0, fx.clone(), fx_in.clone(), BlendMode::Normal)]);
    let t = Tick(SPAN / 2);
    let vr = VideoRenderer::new(&p);
    let cache = kt_cache::BurstCache::new(kt_cache::CacheConfig::default());
    warm(&vr, &cache, t);
    let q = kt_media::Quality { width: W, height: H };
    let (cold, c1) = kt_gpu::testkit::compose(&vr, &cache, t, q);
    let (again, c2) = kt_gpu::testkit::compose(&vr, &cache, t, q);
    assert!(c1 && c2);
    assert_eq!(cold, again, "the warm frame differs from the cold one");
    assert_eq!(compose(&p, t), cold, "a fresh renderer gave other bytes");
    // the engine's path is the planner's: the same graph over the same frame by the testkit
    let f = frame();
    let ctx = kt_fx::video::VideoFxCtx { out_w: W, out_h: H, u: 0.5, burst_index: t.0, cam3d: None, in_scale: 1, lead: None };
    let direct = kt_gpu::testkit::graph(
        &fx,
        &fx_in,
        kt_fx::video::Frame { w: W, h: H, rgba: f.rgba.to_vec(), has_alpha: false },
        &ctx,
    );
    assert_eq!(direct.rgba, cold, "the renderer's graph is not the planner's");
    let plain = compose(&project(vec![clip(1, 0, vec![], vec![], BlendMode::Normal)]), t);
    let blurred = compose(&project(vec![clip(1, 0, vec![FxInstance::blur(8)], vec![], BlendMode::Normal)]), t);
    assert_ne!(cold, plain, "the merge did nothing");
    assert_ne!(cold, blurred, "the matte let the whole blur through");
}

/// Test t3208 (fx-graph-dag D3; capability `video-plan`): the keys see the wiring — the same slots
/// wired as a graph, and wired otherwise, give other plan keys; a line written out as entries is
/// the line's key.
#[test]
fn t3208_the_keys_see_the_wiring() {
    let t = Tick(SPAN / 2);
    // one cache for every project: the same frame under the same name, the wiring alone differs
    let cache = kt_cache::BurstCache::new(kt_cache::CacheConfig::default());
    warm(&VideoRenderer::new(&project(vec![clip(1, 0, vec![], vec![], BlendMode::Normal)])), &cache, t);
    let key = |p: &Project| {
        let vr = VideoRenderer::new(p);
        let plan = vr.frame_plan(&cache, t, kt_media::Quality { width: W, height: H });
        kt_engine::moment_key::moment_key(&plan)
    };
    kt_plugins_builtin::install();
    let fx = vec![FxInstance::blur(6), duotone(), merge(BlendMode::Screen, 1.0)];
    let line = key(&project(vec![clip(1, 0, fx.clone(), vec![], BlendMode::Normal)]));
    let a = key(&project(vec![clip(
        1,
        0,
        fx.clone(),
        vec![SlotInputs::default(), SlotInputs { main: FxIn::Source, ..Default::default() }, merged(FxIn::Slot(0), FxIn::Prev)],
        BlendMode::Normal,
    )]));
    let b = key(&project(vec![clip(
        1,
        0,
        fx.clone(),
        vec![SlotInputs::default(), SlotInputs { main: FxIn::Source, ..Default::default() }, merged(FxIn::Prev, FxIn::Slot(0))],
        BlendMode::Normal,
    )]));
    assert_ne!(line, a, "a graph has the line's key");
    assert_ne!(a, b, "two wirings of the same slots share a key");
    let mut written = project(vec![clip(1, 0, fx, vec![], BlendMode::Normal)]);
    written.clips[0].fx_in = vec![SlotInputs::default(), SlotInputs { main: FxIn::Slot(0), ..Default::default() }];
    written.normalize();
    assert_eq!(key(&written), line, "a line written out moved the key");
}

/// Test t3202 (fx-graph-dag D3): a matte made from the picture — a blurred arm merged over the
/// Source through the Source's luma: each pixel is the integer mix of the two by the coverage
/// `luma × mix` (`matte.wgsl` then `layer_mix.wgsl`'s coverage branch), at mix 1 and 0.5; the
/// inverted luma gives the complement.
#[test]
fn t3202_a_matte_made_from_the_picture() {
    if kt_gpu::testkit::no_gpu(kt_plugins_builtin::install) {
        return;
    }
    let t = Tick(SPAN / 2);
    let src = compose(&project(vec![clip(1, 0, vec![], vec![], BlendMode::Normal)]), t);
    let blur = compose(&project(vec![clip(1, 0, vec![FxInstance::blur(8)], vec![], BlendMode::Normal)]), t);
    for (mix, by) in [(1.0, MatteFrom::Luma), (0.5, MatteFrom::Luma), (1.0, MatteFrom::InvLuma)] {
        let fx = vec![FxInstance::blur(8), merge(BlendMode::Normal, mix)];
        let fx_in = vec![
            SlotInputs::default(),
            SlotInputs { main: FxIn::Source, second: Some(FxIn::Prev), matte: Some(Matte { from: FxIn::Source, by }), ..Default::default() },
        ];
        let out = compose(&project(vec![clip(1, 0, fx, fx_in, BlendMode::Normal)]), t);
        let k = (mix * 4096.0f64).round() as u32;
        let mut wrong = 0;
        for (i, px) in out.chunks_exact(4).enumerate() {
            let s = &src[i * 4..i * 4 + 4];
            let b = &blur[i * 4..i * 4 + 4];
            let luma = (54 * s[0] as u32 + 183 * s[1] as u32 + 19 * s[2] as u32 + 128) >> 8;
            let m = if by == MatteFrom::InvLuma { 255 - luma } else { luma };
            let cov = (m * k + 2048) >> 12;
            for c in 0..4 {
                let want = (s[c] as u32 * (255 - cov) + b[c] as u32 * cov + 127) / 255;
                if px[c] as u32 != want {
                    wrong += 1;
                }
            }
        }
        assert_eq!(wrong, 0, "mix {mix}, {by:?}: {wrong} bytes are not the matte's mix");
    }
}

/// A frame that names its position: the time of a read shows in its pixels.
fn frame_at(pts: Tick) -> Arc<kt_media::VideoFrame> {
    let f = frame();
    let mut rgba = f.rgba.to_vec();
    let tint = (pts.0 / 3000 % 200) as u8;
    for px in rgba.chunks_exact_mut(4) {
        px[0] = px[0].wrapping_add(tint);
        px[2] = px[2].wrapping_sub(tint);
    }
    Arc::new(kt_media::VideoFrame { pts: Tick(0), width: W, height: H, rgba: rgba.into_boxed_slice(), has_alpha: false })
}

fn compose_timed(p: &Project, t: Tick) -> (Vec<u8>, Vec<(MediaId, Tick, kt_media::Quality)>) {
    let vr = VideoRenderer::new(p);
    let cache = kt_cache::BurstCache::new(kt_cache::CacheConfig::default());
    let q = kt_media::Quality { width: W, height: H };
    let keys = vr.layers_at(t, q);
    for (media, src_pts, dq) in &keys {
        cache.insert_video(kt_engine::source_id(*media), Some(*dq), kt_engine::video::video_cache_idx(*src_pts), frame_at(*src_pts));
    }
    let (out, complete) = kt_gpu::testkit::compose(&vr, &cache, t, q);
    assert!(complete, "the frame did not compose complete");
    (out, keys)
}

fn slowed() -> FxInstance {
    FxInstance::slowed_reverb(0.5, 0.35, 100.0)
}

/// The arm graph: blur from the Source, Slowed from the Source, Screen-merged.
fn arm_graph() -> (Vec<FxInstance>, Vec<SlotInputs>) {
    (
        vec![FxInstance::blur(6), slowed(), merge(BlendMode::Screen, 1.0)],
        vec![SlotInputs::default(), SlotInputs { main: FxIn::Source, ..Default::default() }, merged(FxIn::Slot(0), FxIn::Prev)],
    )
}

/// Test t3226 (fx-graph-dag D2; capability `video-plan`): the read law — an event that merges an
/// arm holding Slowed (0.5×) over an arm holding a blur renders the picture of two copies of the
/// event stacked, the upper slowed by its line, the lower blurred, byte for byte; the slowed read
/// shows another moment than the trunk.
#[test]
fn t3226_the_read_law() {
    if kt_gpu::testkit::no_gpu(kt_plugins_builtin::install) {
        return;
    }
    let (fx, fx_in) = arm_graph();
    let graph = project(vec![clip(1, 0, fx, fx_in, BlendMode::Normal)]);
    let stacked = project(vec![
        clip(1, 0, vec![slowed()], vec![], BlendMode::Screen),
        clip(2, 1, vec![FxInstance::blur(6)], vec![], BlendMode::Normal),
    ]);
    for t in [Tick(SPAN / 4), Tick(SPAN / 2), Tick(SPAN * 3 / 4)] {
        let (a, keys) = compose_timed(&graph, t);
        let (b, _) = compose_timed(&stacked, t);
        let pts: std::collections::BTreeSet<i64> = keys.iter().map(|k| k.1.0).collect();
        assert!(pts.len() >= 2, "at {t:?} the slowed read did not read another moment: {keys:?}");
        let diff = a.iter().zip(&b).filter(|(x, y)| x != y).count();
        assert_eq!(diff, 0, "at {t:?} the read differs from the stacked slowed layer in {diff} bytes");
    }
}

/// Test t3227 (fx-graph-dag D2): the order sees both reads — `layers_at` lists the trunk's frame
/// and the slowed arm's half-rate frame, the composite misses none (it is complete), and the line
/// without the arm orders one frame.
#[test]
fn t3227_the_order_sees_both_reads() {
    kt_plugins_builtin::install();
    let q = kt_media::Quality { width: W, height: H };
    let t = Tick(SPAN / 2);
    let (fx, fx_in) = arm_graph();
    let graph = VideoRenderer::new(&project(vec![clip(1, 0, fx, fx_in, BlendMode::Normal)]));
    let line = VideoRenderer::new(&project(vec![clip(1, 0, vec![FxInstance::blur(6)], vec![], BlendMode::Normal)]));
    let slow = VideoRenderer::new(&project(vec![clip(1, 0, vec![slowed()], vec![], BlendMode::Normal)]));
    let mut want = line.layers_at(t, q);
    want.extend(slow.layers_at(t, q));
    assert_eq!(graph.layers_at(t, q), want, "the graph's order is not its two reads'");
    assert_eq!(line.layers_at(t, q).len(), 1, "a line orders one frame");
}

/// Test t3205 (fx-graph-dag D2, D3; capability `video-plan`): a graph whose arms hold no time kind
/// reads as its line — a slowed event that branches after it asks the line's frames at every moment;
/// with the zooming lead before the branch the layer keeps the line's decode step; a zoom that stands
/// in an arm (the branch before any geometry) gives step 1.
#[test]
fn t3205_a_graph_without_a_time_kind_in_an_arm_reads_as_the_line() {
    kt_plugins_builtin::install();
    let q = kt_media::Quality { width: W, height: H };
    let natives = std::collections::HashMap::from([(MediaId(1), (W * 4, H * 4))]);
    let build = |p: &Project| VideoRenderer::new_with_natives(p, &natives);
    let zoomed = |fx: Vec<FxInstance>, w: Vec<SlotInputs>| {
        let (mut c, b) = clip(1, 0, fx, w, BlendMode::Normal);
        c.geometry.zoom = 2.0;
        project(vec![(c, b)])
    };
    let from = |j: u32| SlotInputs { main: FxIn::Slot(j), ..Default::default() };
    // Slowed on the trunk, two arms after it
    let graph = build(&zoomed(
        vec![slowed(), FxInstance::blur(6), duotone(), merge(BlendMode::Screen, 1.0)],
        vec![SlotInputs::default(), SlotInputs::default(), from(0), merged(FxIn::Slot(1), FxIn::Prev)],
    ));
    let line = build(&zoomed(vec![slowed(), FxInstance::blur(6)], vec![]));
    for k in 0..30 {
        let t = Tick(k * 3000);
        assert_eq!(graph.layers_at(t, q), line.layers_at(t, q), "at {t:?} the graph asked other frames than its line");
    }
    assert!(line.layers_at(Tick(0), q)[0].2.width > W, "scene: the zooming lead raises the decode step");
    assert!(graph.read_rows(q).is_empty(), "no arm holds a time kind: no second read");
    // the zoom in an arm: the branch stands before any geometry
    let (c, b) = clip(
        1,
        0,
        vec![FxInstance::geometry_zoom(2.0), FxInstance::blur(6), merge(BlendMode::Screen, 1.0)],
        vec![SlotInputs::default(), SlotInputs { main: FxIn::Source, ..Default::default() }, merged(FxIn::Slot(0), FxIn::Prev)],
        BlendMode::Normal,
    );
    let early = build(&project(vec![(c, b)]));
    assert_eq!(early.layers_at(Tick(0), q)[0].2, q, "a zoom in an arm raised the layer's decode step");
}

fn half_mask(x: f64) -> Mask {
    Mask::new(1, "half", MaskShape::Rect { cx: x, cy: 0.5, w: 0.5, h: 1.0, rot: 0.0, round: 0.0 })
}

/// Test t3206 (fx-graph-dag D3; capability `video-plan`): masks in a graph are the stacked layers'
/// masks — a mask on a slot of an arm takes the slot's OWN input as its dry side (not what ran before
/// it in the list), a mask of a read's slot cuts inside the read, and the picture's masks cut before
/// the branch, so every arm gets the cut frame.
#[test]
fn t3206_masks_in_a_graph_are_the_stacked_layers_masks() {
    if kt_gpu::testkit::no_gpu(kt_plugins_builtin::install) {
        return;
    }
    let t = Tick(SPAN / 2);
    let src = || SlotInputs { main: FxIn::Source, ..Default::default() };
    let same = |what: &str, lsb: u8, graph: &Project, stacked: &Project| {
        let (a, _) = compose_timed(graph, t);
        let (b, _) = compose_timed(stacked, t);
        let diff = a.iter().zip(&b).filter(|(x, y)| x != y).count();
        let worst = a.iter().zip(&b).map(|(x, y)| x.abs_diff(*y)).max().unwrap_or(0);
        assert!(diff == 0 || (worst <= lsb), "{what}: the graph differs from the stacked layers in {diff} bytes, by up to {worst}");
    };
    let masked = |c: (ClipEvent, BlendMode), slot: Option<usize>, x: f64| {
        let (mut c, b) = c;
        c.masks.list_mut(slot).push(half_mask(x));
        (c, b)
    };
    // the duotone arm's slot is masked: outside it shows the source, not the blur before it
    let fx = vec![FxInstance::blur(6), duotone(), merge(BlendMode::Screen, 1.0)];
    let w = vec![SlotInputs::default(), src(), merged(FxIn::Slot(0), FxIn::Prev)];
    let plain = project(vec![clip(1, 0, fx.clone(), w.clone(), BlendMode::Normal)]);
    let graph = project(vec![masked(clip(1, 0, fx, w, BlendMode::Normal), Some(1), 0.25)]);
    assert!(compose_timed(&graph, t).0 != compose_timed(&plain, t).0, "scene: the mask does something");
    same(
        "a masked slot of an arm",
        0,
        &graph,
        &project(vec![
            masked(clip(1, 0, vec![duotone()], vec![], BlendMode::Screen), Some(0), 0.25),
            clip(2, 1, vec![FxInstance::blur(6)], vec![], BlendMode::Normal),
        ]),
    );
    // a masked slot of a READ's line (duotone before Slowed in the arm)
    let fx = vec![FxInstance::blur(6), duotone(), slowed(), merge(BlendMode::Screen, 1.0)];
    let w = vec![SlotInputs::default(), src(), SlotInputs::default(), merged(FxIn::Slot(0), FxIn::Prev)];
    let plain = project(vec![clip(1, 0, fx.clone(), w.clone(), BlendMode::Normal)]);
    let graph = project(vec![masked(clip(1, 0, fx, w, BlendMode::Normal), Some(1), 0.75)]);
    assert!(compose_timed(&graph, t).0 != compose_timed(&plain, t).0, "scene: the read's mask does something");
    same(
        "a masked slot of a read",
        0,
        &graph,
        &project(vec![
            masked(clip(1, 0, vec![duotone(), slowed()], vec![], BlendMode::Screen), Some(0), 0.75),
            clip(2, 1, vec![FxInstance::blur(6)], vec![], BlendMode::Normal),
        ]),
    );
    // the picture's mask: every arm, the read among them
    let (fx, w) = arm_graph();
    let plain = project(vec![clip(1, 0, fx.clone(), w.clone(), BlendMode::Normal)]);
    let graph = project(vec![masked(clip(1, 0, fx, w, BlendMode::Normal), None, 0.25)]);
    assert!(compose_timed(&graph, t).0 != compose_timed(&plain, t).0, "scene: the picture's mask does something");
    same(
        "the picture's mask",
        1,
        &graph,
        &project(vec![
            masked(clip(1, 0, vec![slowed()], vec![], BlendMode::Screen), None, 0.25),
            masked(clip(2, 1, vec![FxInstance::blur(6)], vec![], BlendMode::Normal), None, 0.25),
        ]),
    );
}

/// Test t3243 (fx-graph-dag D3, 2.6): a register used again gives the picture of a register of its own —
/// a chain of five merges one after another (more held values than `MAX_HELD`, never more than that at
/// once), a slot that makes no pass between a load and the next hold, and a frame after a frame on the
/// same engine are the same bytes as the arms computed apart.
#[test]
fn t3243_a_register_used_again_gives_the_same_picture() {
    if kt_gpu::testkit::no_gpu(kt_plugins_builtin::install) {
        return;
    }
    let t = Tick(SPAN / 2);
    let src = || SlotInputs { main: FxIn::Source, ..Default::default() };
    // blur | duotone, merge | vignette, merge | … — each arm from the Source
    // (the fourth arm is a neutral geometry: a slot that makes no pass over a loaded Source)
    let slot = |id: &str| if id == "neutral" { FxInstance::geometry_zoom(1.0) } else { FxInstance::plugin(id).unwrap() };
    let arms = ["duotone", "vignette", "posterize", "neutral", "color_grade"];
    let mut fx = vec![FxInstance::blur(6)];
    let mut w = vec![SlotInputs::default()];
    for (n, id) in arms.iter().enumerate() {
        let at = fx.len() as u32;
        fx.push(slot(id));
        w.push(src());
        fx.push(merge(BlendMode::Screen, 0.5));
        w.push(merged(FxIn::Slot(if n == 0 { 0 } else { at - 1 }), FxIn::Prev));
    }
    assert!(kt_model::fx_graph::held_peak(&w, fx.len()) <= kt_model::fx_graph::MAX_HELD, "scene");
    let graph = project(vec![clip(1, 0, fx, w, BlendMode::Normal)]);
    let a = compose(&graph, t);
    // the same arms one merge deep at a time: the running result is the Background of the next
    let mut want = compose(&project(vec![clip(1, 0, vec![FxInstance::blur(6)], vec![], BlendMode::Normal)]), t);
    for id in arms {
        let arm = compose(&project(vec![clip(1, 0, vec![slot(id)], vec![], BlendMode::Normal)]), t);
        for (b, f) in want.chunks_exact_mut(4).zip(arm.chunks_exact(4)) {
            for c in 0..3 {
                let (x, y) = (b[c] as i32, f[c] as i32);
                let screen = x + y - (x * y + 127) / 255;
                b[c] = (x + (screen - x) / 2).clamp(0, 255) as u8;
            }
        }
    }
    let worst = a.iter().zip(&want).map(|(x, y)| x.abs_diff(*y)).max().unwrap();
    assert!(worst <= 4, "the chain of merges is off its arms by {worst}");
    assert!(a == compose(&graph, t), "two compositions differ");
}

/// The graph of the carriers' tests: a duotone arm over a blurred arm by Screen.
fn arms() -> (Vec<FxInstance>, Vec<SlotInputs>) {
    (
        vec![FxInstance::blur(6), duotone(), merge(BlendMode::Screen, 1.0)],
        vec![SlotInputs::default(), SlotInputs { main: FxIn::Source, ..Default::default() }, merged(FxIn::Slot(0), FxIn::Prev)],
    )
}

fn on_track(fx: Vec<FxInstance>, fx_in: Vec<SlotInputs>) -> Project {
    let mut p = project(vec![clip(1, 0, vec![], vec![], BlendMode::Normal)]);
    let i = track_index(&p.tracks, LaneKind::Video, 0).unwrap();
    p.tracks[i].fx = fx;
    p.tracks[i].fx_in = fx_in;
    p.validate().unwrap();
    p
}

/// Test t3396 (found-defects 1067; capability `video-fx`): a branched chain of a video TRACK runs its
/// graph — the picture of the same graph on the track's one event, byte for byte, not the line of its
/// slots; another wire is another picture and another key (the composite's and the stage's), and a line
/// keeps the key it had.
#[test]
fn t3396_a_tracks_chain_runs_its_graph() {
    let t = Tick(SPAN / 2);
    let cache = kt_cache::BurstCache::new(kt_cache::CacheConfig::default());
    warm(&VideoRenderer::new(&project(vec![clip(1, 0, vec![], vec![], BlendMode::Normal)])), &cache, t);
    let key = |p: &Project| {
        let vr = VideoRenderer::new(p);
        kt_engine::moment_key::moment_key(&vr.frame_plan(&cache, t, kt_media::Quality { width: W, height: H }))
    };
    kt_plugins_builtin::install();
    let (fx, wires) = arms();
    let moved = vec![wires[0], SlotInputs::default(), wires[2]];
    let (line, graph, other) = (on_track(fx.clone(), vec![]), on_track(fx.clone(), wires.clone()), on_track(fx.clone(), moved));
    assert!(key(&line) != key(&graph) && key(&graph) != key(&other) && key(&line) != key(&other), "a wire did not move the key");
    if kt_gpu::testkit::no_gpu(kt_plugins_builtin::install) {
        return;
    }
    let on_event = compose(&project(vec![clip(1, 0, fx.clone(), wires, BlendMode::Normal)]), t);
    let got = compose(&graph, t);
    assert_ne!(got, compose(&line, t), "the track rendered its graph as the line");
    assert_eq!(got, on_event, "the track's graph is not the event's");
    assert_ne!(got, compose(&other, t), "the arm moved to another output gives the same picture");
    // a switched-off slot of an arm drops out with its readers on its input, as on an event
    let mut off = graph.clone();
    let i = track_index(&off.tracks, LaneKind::Video, 0).unwrap();
    off.tracks[i].fx_bypass = vec![true];
    let mut ev = project(vec![clip(1, 0, fx, arms().1, BlendMode::Normal)]);
    ev.clips[0].fx_bypass = vec![true];
    assert_eq!(compose(&off, t), compose(&ev, t), "a bypassed slot of the track's graph");
}

/// Test t3254 (found-defects 1067's class walk; capability `video-plan`): every carrier of a chain runs
/// the same graph — an event, a composition instance, a layer over the event, a layer baked into it, a
/// track: one picture, and it is not the line's.
#[test]
fn t3254_every_carrier_of_a_chain_runs_its_graph() {
    if kt_gpu::testkit::no_gpu(kt_plugins_builtin::install) {
        return;
    }
    let t = Tick(SPAN / 2);
    let (fx, wires) = arms();
    let want = compose(&project(vec![clip(1, 0, fx.clone(), wires.clone(), BlendMode::Normal)]), t);
    let line = compose(&project(vec![clip(1, 0, fx.clone(), vec![], BlendMode::Normal)]), t);
    assert_ne!(want, line, "scene: the graph is the line");
    assert_eq!(compose(&on_track(fx.clone(), wires.clone()), t), want, "a track");
    // a composition of the plain event, its instance carrying the graph
    let mut p = project(vec![clip(1, 0, fx.clone(), wires.clone(), BlendMode::Normal)]);
    let mut reel = Sequence::new(MediaId(77), "reel".to_string());
    reel.clips = vec![clip(10, 0, vec![], vec![], BlendMode::Normal).0].into();
    p.sequences.push(reel);
    p.clips[0].media = MediaId(77);
    p.normalize();
    p.validate().unwrap();
    assert_eq!(compose(&p, t), want, "a composition instance");
    // a layer whose patch is the graph, live and baked
    let mut p = project(vec![clip(1, 0, vec![], vec![], BlendMode::Normal)]);
    p.morphers.push(MorpherEvent {
        id: MorphId(1),
        lane: 0,
        start: Tick(0),
        duration: Tick(SPAN),
        targets: MorphTargets::Clips { ids: vec![ClipId(1)] },
        patch: MorphPatch { video_fx: fx, video_in: wires, ..Default::default() },
        timed: true,
        strength: 1.0,
        fade_in: Tick::ZERO,
        fade_out: Tick::ZERO,
        enabled: true,
    });
    p.ensure_tracks(LaneKind::Morph, 1);
    p.validate().unwrap();
    assert_eq!(compose(&p, t), want, "a layer");
    let mut m = TimelineModel::new(p);
    m.apply(Command::BakeMorpher { id: MorphId(1) }).unwrap();
    assert!(m.project().morphers.is_empty());
    assert_eq!(compose(m.project(), t), want, "a baked layer");
}

/// Test t3257 (found-defects 1067's class walk; capability `morpher`): a layer's Slowed over an event
/// whose chain branches slows the event and leaves its graph. Its slot stands past the join of the arms,
/// where a read would branch; the render built that read as the LINE of the whole graph and took no speed
/// from it.
#[test]
fn t3257_a_layers_speed_over_a_branched_event() {
    if kt_gpu::testkit::no_gpu(kt_plugins_builtin::install) {
        return;
    }
    let (fx, wires) = arms();
    let slowed = FxInstance::slowed_reverb(0.5, 0.35, 100.0);
    let mut c = clip(1, 0, fx.clone(), wires.clone(), BlendMode::Normal).0;
    c.fx.push(slowed.clone());
    // what `effective_clips` hands on (a command refuses it in an event's own chain)
    let t = Tick(SPAN / 2);
    let q = kt_media::Quality { width: W, height: H };
    let with = |c: ClipEvent| {
        let mut p = project(vec![clip(1, 0, vec![], vec![], BlendMode::Normal)]);
        p.clips[0] = c;
        p
    };
    let asked = |p: &Project| VideoRenderer::new(p).layers_at(t, q).into_iter().map(|(_, pts, _)| pts).collect::<Vec<_>>();
    let mut alone = clip(1, 0, vec![slowed], vec![], BlendMode::Normal).0;
    assert_ne!(asked(&with(alone.clone())), vec![t], "scene: the event is not slowed");
    assert_eq!(asked(&with(c.clone())), asked(&with(alone.clone())), "the branched event is not slowed, or reads twice");
    alone.fx.clear();
    let want = compose(&with(ClipEvent { fx, fx_in: wires, ..alone }), t);
    assert_eq!(compose(&with(c), t), want, "the event's graph became a line (the source is one still frame)");
}

/// Test t4307 (fx-graph-outputs D4; capability `video-plan`): a greenscreen's matte OUTPUT is the keyed picture's
/// alpha in every channel — a Merge taking its Matte from that output by LUMA composes the same frame byte for byte as
/// the Merge taking it from the keyed picture by alpha (the picture's own luma is another matte), and differs from the
/// Merge with no matte.
#[test]
fn t4307_a_key_s_matte_is_an_output() {
    if kt_gpu::testkit::no_gpu(kt_plugins_builtin::install) {
        return;
    }
    let t = Tick(0);
    // 0 key ; 1 duotone of the Source ; 2 merge(bg 1, fg the Source) through a matte
    let fx = || vec![FxInstance::plugin("greenscreen").expect("greenscreen"), duotone(), merge(BlendMode::Normal, 1.0)];
    let graph = |matte: Option<(FxIn, MatteFrom)>| {
        vec![
            SlotInputs::default(),
            SlotInputs { main: FxIn::Source, ..Default::default() },
            SlotInputs { main: FxIn::Prev, second: Some(FxIn::Source), matte: matte.map(|(from, by)| Matte { from, by }), ..Default::default() },
        ]
    };
    let frame = |matte| compose(&project(vec![clip(1, 0, fx(), graph(matte), BlendMode::Normal)]), t);
    let by_picture = frame(Some((FxIn::Slot(0), MatteFrom::Alpha)));
    let by_output = frame(Some((FxIn::Out(0, 1), MatteFrom::Luma)));
    let unmatted = frame(None);
    assert!(by_picture != unmatted, "scene guard: the key's matte changes nothing");
    assert!(frame(Some((FxIn::Slot(0), MatteFrom::Luma))) != by_picture, "scene guard: the keyed picture's luma is its alpha");
    assert!(by_output == by_picture, "the matte output is not the keyed picture's alpha");
}

/// t4307c (fx-graph-outputs D4): a greenscreen's spill output is the key colour's excess in the picture as it came
/// into the key (its leading channel over the balance of the other two, 0 where it leads nothing), in every channel:
/// read by a channel join's red over a duotone, the frame's red is that excess of the duotone's own frame, pixel by
/// pixel — for the default green key with its auto balance and for a blue key at a balance of 0.3 (the permutation of
/// the channels and `w`).
#[test]
fn t4307c_a_key_s_spill_is_an_output() {
    if kt_gpu::testkit::no_gpu(kt_plugins_builtin::install) {
        return;
    }
    let t = Tick(0);
    let join = || FxInstance::plugin("channels_merge").expect("channels_merge");
    let input = compose(&project(vec![clip(1, 0, vec![duotone()], vec![], BlendMode::Normal)]), t);
    // the key, its leading channel and the other two with the balance between them (the first of the two by `w`)
    let check = |key: FxInstance, lead: usize, a: usize, b: usize, w: f32, what: &str| {
        let fx = vec![duotone(), key, join()];
        let wired = vec![SlotInputs::default(), SlotInputs::default(), SlotInputs { main: FxIn::Out(1, 2), ..Default::default() }];
        let spill = compose(&project(vec![clip(1, 0, fx, wired, BlendMode::Normal)]), t);
        let want: Vec<u8> = input
            .chunks(4)
            .map(|p| (p[lead] as f32 - w * p[a] as f32 - (1.0 - w) * p[b] as f32).clamp(0.0, 255.0).round() as u8)
            .collect();
        let got: Vec<u8> = spill.chunks(4).map(|p| p[0]).collect();
        assert!(want.iter().any(|&v| v > 8), "scene guard ({what}): the duotone has no key colour to spill");
        assert!(want.iter().any(|&v| v == 0), "scene guard ({what}): the duotone is the key colour everywhere");
        let worst = want.iter().zip(&got).map(|(x, y)| x.abs_diff(*y)).max().unwrap_or(0);
        assert!(worst <= 1, "{what}: the spill output is not the key colour's excess of the input: off by {worst}");
        assert!(spill.chunks(4).all(|p| p[1] == 0 && p[2] == 0 && p[3] == 255), "{what}: the join's unwired channels are not 0 and opaque");
    };
    // the defaults: a green key, the balance auto (0.5 between red and blue)
    check(FxInstance::plugin("greenscreen").expect("greenscreen"), 1, 0, 2, 0.5, "green, auto");
    // a blue key at a set balance: blue leads, green and red share 0.3 / 0.7 (the permutation and `w`, spec-features' A1)
    let mut blue = FxInstance::plugin("greenscreen").expect("greenscreen");
    for (n, v) in [("key_r", 0.0), ("key_g", 0.0), ("key_b", 255.0), ("balance_auto", 0.0), ("balance", 0.3)] {
        assert!(blue.set_param(n, v), "the greenscreen has no {n}");
    }
    check(blue, 2, 1, 0, 0.3, "blue, balance 0.3");
}

/// t4307d (fx-graph-outputs D11): a Y/Cb/Cr split joined back by a Y/Cb/Cr join composes the chain's frame within
/// the rounding of two 8-bit conversions (2 code values); the join with only luma wired is the picture's grey (red,
/// green and blue equal, at its BT.709 luma); the split's luma read alone is that grey too.
#[test]
fn t4307d_split_ycbcr_join_back() {
    if kt_gpu::testkit::no_gpu(kt_plugins_builtin::install) {
        return;
    }
    let t = Tick(0);
    let split = || FxInstance::plugin("channels_ycc").expect("channels_ycc");
    let join = || FxInstance::plugin("channels_ycc_merge").expect("channels_ycc_merge");
    let plain = compose(&project(vec![clip(1, 0, vec![duotone()], vec![], BlendMode::Normal)]), t);
    let joined = |second: Option<FxIn>, more: &[FxIn]| {
        let fx = vec![duotone(), split(), join()];
        let w = vec![SlotInputs::default(), SlotInputs::default(), SlotInputs { main: FxIn::Out(1, 1), second, more: More::of(more), ..Default::default() }];
        compose(&project(vec![clip(1, 0, fx, w, BlendMode::Normal)]), t)
    };
    let back = joined(Some(FxIn::Out(1, 2)), &[FxIn::Out(1, 3)]);
    let worst = plain.iter().zip(&back).map(|(a, b)| a.abs_diff(*b)).max().unwrap_or(0);
    assert!(worst <= 2, "a Y/Cb/Cr split joined back is off by {worst}");
    assert!(plain.chunks(4).any(|p| p[0].abs_diff(p[1]) > 16), "scene guard: the duotone has no colour");
    let grey = joined(None, &[]);
    let luma = |p: &[u8]| (0.2126 * p[0] as f32 + 0.7152 * p[1] as f32 + 0.0722 * p[2] as f32).round() as u8;
    for (g, p) in grey.chunks(4).zip(plain.chunks(4)) {
        assert!(g[0].abs_diff(g[1]) <= 1 && g[2].abs_diff(g[1]) <= 1, "luma alone is not grey: {g:?}");
        assert!(g[1].abs_diff(luma(p)) <= 1, "luma alone is not the picture's luma: {g:?} of {p:?}");
    }
}

/// t4307e (fx-graph-outputs D4, 3.2): an edge detector's map is an output: read by a channel join's red, it is the
/// lines' strength the detector's own line output draws in white over an opaque picture, pixel for pixel.
#[test]
fn t4307e_the_edges_map_is_an_output() {
    if kt_gpu::testkit::no_gpu(kt_plugins_builtin::install) {
        return;
    }
    let t = Tick(0);
    let edges = || FxInstance::plugin("edges").expect("edges");
    let join = || FxInstance::plugin("channels_merge").expect("channels_merge");
    let line = compose(&project(vec![clip(1, 0, vec![duotone(), edges()], vec![], BlendMode::Normal)]), t);
    let wired = vec![SlotInputs::default(), SlotInputs::default(), SlotInputs { main: FxIn::Out(1, 1), ..Default::default() }];
    let map = compose(&project(vec![clip(1, 0, vec![duotone(), edges(), join()], wired, BlendMode::Normal)]), t);
    assert!(line.chunks(4).any(|p| p[0] > 40), "scene guard: the duotone has no edges");
    let worst = line.chunks(4).zip(map.chunks(4)).map(|(a, b)| a[0].abs_diff(b[0])).max().unwrap_or(0);
    assert_eq!(worst, 0, "the edge map is not the lines' strength");
}

/// t4307f (fx-graph-outputs D4, 3.2): a glow's bloom is an output: the picture plus the bloom (an Add merge) is the
/// glow's line output within one code value (the light truncated apart from the sum), and the bloom is black with the
/// glow's strength at 0.
#[test]
fn t4307f_a_glow_s_bloom_is_an_output() {
    if kt_gpu::testkit::no_gpu(kt_plugins_builtin::install) {
        return;
    }
    let t = Tick(0);
    let glow = |strength: f64| {
        let mut g = FxInstance::plugin("glow").expect("glow");
        assert!(g.set_param("strength", strength), "the glow has no strength");
        g
    };
    let line = compose(&project(vec![clip(1, 0, vec![duotone(), glow(0.6)], vec![], BlendMode::Normal)]), t);
    let plain = compose(&project(vec![clip(1, 0, vec![duotone()], vec![], BlendMode::Normal)]), t);
    let summed = |strength: f64| {
        let fx = vec![duotone(), glow(strength), merge(BlendMode::Add, 1.0)];
        let w = vec![SlotInputs::default(), SlotInputs::default(), SlotInputs { main: FxIn::Slot(0), second: Some(FxIn::Out(1, 1)), ..Default::default() }];
        compose(&project(vec![clip(1, 0, fx, w, BlendMode::Normal)]), t)
    };
    let sum = summed(0.6);
    assert!(line != plain, "scene guard: the glow changes nothing");
    let worst = line.chunks(4).zip(sum.chunks(4)).map(|(a, b)| (0..3).map(|c| a[c].abs_diff(b[c])).max().unwrap_or(0)).max().unwrap_or(0);
    assert!(worst <= 1, "the picture plus its bloom is not the glow: off by {worst}");
    let dark = summed(0.0);
    let worst0 = plain.chunks(4).zip(dark.chunks(4)).map(|(a, b)| (0..3).map(|c| a[c].abs_diff(b[c])).max().unwrap_or(0)).max().unwrap_or(0);
    assert_eq!(worst0, 0, "a glow of strength 0 gave light");
}

/// t4307g (fx-graph-outputs D4, 3.2): a VHS tape's played-back signal gives its two halves as outputs. The luma is a
/// grey picture whose value is the line output's own BT.601 luma within two code values (where the line's colour did not
/// clip); the chroma stands on a mid
/// grey (its luma near 128) and carries colour where the tape's picture does.
#[test]
fn t4307g_a_tape_s_luma_and_chroma_are_outputs() {
    if kt_gpu::testkit::no_gpu(kt_plugins_builtin::install) {
        return;
    }
    let t = Tick(0);
    let tape = || FxInstance::plugin("vhs_tape").expect("vhs_tape");
    let line = compose(&project(vec![clip(1, 0, vec![duotone(), tape()], vec![], BlendMode::Normal)]), t);
    let half = |k: u8| {
        // the half read by a Merge at full mix over the line: the frame IS the half
        let fx = vec![duotone(), tape(), merge(BlendMode::Normal, 1.0)];
        let w = vec![SlotInputs::default(), SlotInputs::default(), SlotInputs { main: FxIn::Slot(1), second: Some(FxIn::Out(1, k)), ..Default::default() }];
        compose(&project(vec![clip(1, 0, fx, w, BlendMode::Normal)]), t)
    };
    let y601 = |p: &[u8]| 0.299 * p[0] as f32 + 0.587 * p[1] as f32 + 0.114 * p[2] as f32;
    let luma = half(1);
    let mut compared = 0;
    for (l, p) in luma.chunks(4).zip(line.chunks(4)) {
        assert!(l[0].abs_diff(l[1]) <= 1 && l[2].abs_diff(l[1]) <= 1, "the luma output is not grey: {l:?}");
        // where the line's colour clipped, its luma is not the signal's: compared only where no channel did
        if p[..3].iter().all(|&c| c > 0 && c < 255) {
            compared += 1;
            assert!((l[1] as f32 - y601(p)).abs() <= 2.0, "the luma output is not the line's luma: {l:?} against {p:?}");
        }
    }
    assert!(compared * 4 > luma.len() / 4, "scene guard: the line clipped nearly everywhere ({compared} pixels compared)");
    let chroma = half(2);
    assert!(chroma.chunks(4).all(|p| (y601(p) - 127.5).abs() <= 3.0), "the chroma output does not stand on a mid grey");
    assert!(chroma.chunks(4).any(|p| p[0].abs_diff(p[2]) > 8), "scene guard: the chroma output carries no colour");
}

/// t4307h (fx-graph-outputs D12, found-defects 938's class): a vignette's mask is an output from a barrier that runs only
/// while a wire reads it. With the mask read, the line (now the barrier's) is the tap's line byte for byte — read by a
/// channel join's red beside the mask in its green — and the mask is `255·(1 − strength·smoothstep)` at every pixel
/// within one code value; with nothing read the slot is the tap it always was.
#[test]
fn t4307h_a_vignette_s_mask_is_an_output_beside_its_tap() {
    if kt_gpu::testkit::no_gpu(kt_plugins_builtin::install) {
        return;
    }
    let t = Tick(0);
    let vignette = || FxInstance::plugin("vignette").expect("vignette");
    let join = || FxInstance::plugin("channels_merge").expect("channels_merge");
    let tap = compose(&project(vec![clip(1, 0, vec![duotone(), vignette()], vec![], BlendMode::Normal)]), t);
    let fx = vec![duotone(), vignette(), join()];
    let w = vec![SlotInputs::default(), SlotInputs::default(), SlotInputs { main: FxIn::Slot(1), second: Some(FxIn::Out(1, 1)), ..Default::default() }];
    let both = compose(&project(vec![clip(1, 0, fx, w, BlendMode::Normal)]), t);
    let worst = tap.chunks(4).zip(both.chunks(4)).map(|(a, b)| a[0].abs_diff(b[0])).max().unwrap_or(0);
    assert_eq!(worst, 0, "with its mask read, the vignette's line is not the tap's");
    let (st, ra, so) = (0.5f32, 0.7f32, 0.45f32);
    let mut dark = 0;
    for (i, p) in both.chunks(4).enumerate() {
        let (x, y) = ((i as u32 % W) as f32, (i as u32 / W) as f32);
        let (dx, dy) = ((x + 0.5) / W as f32 - 0.5, (y + 0.5) / H as f32 - 0.5);
        let r = ((2.0 * dx).powi(2) + (2.0 * dy).powi(2)).sqrt() / 2f32.sqrt();
        let tt = ((r - ra) / so).clamp(0.0, 1.0);
        let want = (255.0 * (1.0 - st * tt * tt * (3.0 - 2.0 * tt))).round() as u8;
        assert!(p[1].abs_diff(want) <= 1, "the mask at ({x}, {y}) is {} against {want}", p[1]);
        dark += usize::from(want < 250);
    }
    assert!(dark > 0, "scene guard: the vignette darkens nothing");
}

/// t4307i (fx-graph-outputs D12's fix (b), found-defects 941): reading the mask of a vignette between two geometry
/// nodes changes nothing in the picture. The mask is read by a merge at mix 0, which leaves the picture as it was, and
/// the frame is the unwired chain's byte for byte: the geometry window is not cut, and the mask is made beside it.
/// Holds when both zooms crop, and when the shrunk picture's own edge stands in the frame (where a cut window moved
/// it by up to 109). The mask stands where the vignette darkens: with no geometry after it, the picture without the
/// vignette times the mask is the picture with it.
#[test]
fn t4307i_reading_a_vignette_s_mask_inside_a_geometry_window_changes_nothing() {
    if kt_gpu::testkit::no_gpu(kt_plugins_builtin::install) {
        return;
    }
    let t = Tick(0);
    let vignette = || FxInstance::plugin("vignette").expect("vignette");
    for (first, second) in [(1.3, 1.15), (0.8, 1.15)] {
        let line = || vec![duotone(), FxInstance::geometry_at(0.05, -0.04, first), vignette(), FxInstance::geometry_zoom(second)];
        let plain = compose(&project(vec![clip(1, 0, line(), vec![], BlendMode::Normal)]), t);
        let wired = |mix: f64| {
            let fx = [line(), vec![merge(BlendMode::Normal, mix)]].concat();
            let mut w = vec![SlotInputs::default(); 4];
            w.push(merged(FxIn::Slot(3), FxIn::Out(2, 1)));
            compose(&project(vec![clip(1, 0, fx, w, BlendMode::Normal)]), t)
        };
        let read = wired(0.0);
        let worst = plain.iter().zip(&read).map(|(a, b)| a.abs_diff(*b)).max().unwrap_or(0);
        assert_eq!(worst, 0, "zooms {first}, {second}: reading the mask moved the picture by up to {worst}");
        let unvignetted = compose(
            &project(vec![clip(1, 0, vec![duotone(), FxInstance::geometry_at(0.05, -0.04, first), FxInstance::geometry_zoom(second)], vec![], BlendMode::Normal)]),
            t,
        );
        assert!(unvignetted != plain, "scene guard: the vignette changes nothing");
        assert!(wired(1.0) != plain, "scene guard: the mask read at mix 1 is the picture, its output did not run");
        // the mask stands where the vignette darkens: with no geometry after it, the picture without the vignette
        // times the mask is the picture with it
        let at_slot = |vig: bool, read: bool| {
            let mut fx = vec![duotone(), FxInstance::geometry_at(0.05, -0.04, first)];
            fx.extend(vig.then(vignette));
            let mut w = Vec::new();
            if read {
                // a channel join reads the mask as its green, as t4307h does
                fx.push(FxInstance::plugin("channels_merge").expect("channels_merge"));
                w = vec![SlotInputs::default(); 3];
                w.push(SlotInputs { main: FxIn::Slot(2), second: Some(FxIn::Out(2, 1)), ..Default::default() });
            }
            compose(&project(vec![clip(1, 0, fx, w, BlendMode::Normal)]), t)
        };
        let (dark, bare, mask) = (at_slot(true, false), at_slot(false, false), at_slot(true, true));
        let mut seen = 0;
        for ((d, b), m) in dark.chunks(4).zip(bare.chunks(4)).zip(mask.chunks(4)).filter(|((_, b), _)| b[3] == 255) {
            let want = (b[0] as f32 * m[1] as f32 / 255.0).round() as u8;
            assert!(d[0].abs_diff(want) <= 2, "zoom {first}: the vignette darkens {} → {} where the mask says {}", b[0], d[0], m[1]);
            seen += usize::from(m[1] < 250);
        }
        assert!(seen > 0, "scene guard: the mask darkens nothing at zoom {first}");
    }
}

/// t4307b (fx-graph-outputs D4, D11): a channel split's outputs joined back by a channel join — red into its main
/// input, green, blue and alpha into its further ones — compose the same frame as the chain without them, byte for
/// byte; an opaque picture joins back without its alpha wire; a channel left out of the join changes the frame.
#[test]
fn t4307b_split_channels_join_back() {
    if kt_gpu::testkit::no_gpu(kt_plugins_builtin::install) {
        return;
    }
    let t = Tick(0);
    let split = || FxInstance::plugin("channels").expect("channels");
    let join = || FxInstance::plugin("channels_merge").expect("channels_merge");
    // a picture with every channel its own: the duotone over the source
    let base = || vec![duotone()];
    let plain = compose(&project(vec![clip(1, 0, base(), vec![], BlendMode::Normal)]), t);
    let joined = |more: &[FxIn]| {
        let fx = [base(), vec![split(), join()]].concat();
        let w = vec![
            SlotInputs::default(),
            SlotInputs::default(),
            SlotInputs { main: FxIn::Out(1, 1), second: Some(FxIn::Out(1, 2)), more: More::of(more), ..Default::default() },
        ];
        compose(&project(vec![clip(1, 0, fx, w, BlendMode::Normal)]), t)
    };
    let back = joined(&[FxIn::Out(1, 3), FxIn::Out(1, 4)]);
    assert!(back == plain, "a split joined back is not the picture");
    assert!(joined(&[FxIn::Out(1, 3)]) == plain, "scene guard: an opaque picture's alpha is opaque without its wire");
    let no_blue = joined(&[]);
    assert!(no_blue != plain, "the join without blue is the picture");
}

/// A camera with `view` on the View row and its own rows `set`.
fn camera(view: f64, set: &[(&str, f64)]) -> FxInstance {
    let mut f = FxInstance::plugin("camera_isp").expect("camera_isp");
    f.set_param("view", view);
    for (k, v) in set {
        f.set_param(k, *v);
    }
    f
}

/// The camera's line with output `out` read by a Normal merge at `mix` (0: the line, 1: the output).
fn camera_read(view: f64, set: &[(&str, f64)], out: u8, mix: f64) -> Vec<u8> {
    let fx = vec![camera(view, set), merge(BlendMode::Normal, mix)];
    let w = vec![SlotInputs::default(), merged(FxIn::Slot(0), FxIn::Out(0, out))];
    compose(&project(vec![clip(1, 0, fx, w, BlendMode::Normal)]), Tick(0))
}

/// t4307k (fx-graph-outputs D13, 3.2a): a camera's stage output is that stage as its View shows it, byte for byte —
/// the scene, the sensor's well, the readout, the raw, the demosaiced RGB — and reading one changes nothing in the
/// line: with the View on Output, and with the View on an earlier stage than the one read (the line goes on to the
/// stage read and still shows the View's).
#[test]
fn t4307k_a_camera_s_stage_is_an_output_as_its_view_shows_it() {
    if kt_gpu::testkit::no_gpu(kt_plugins_builtin::install) {
        return;
    }
    let line = |view: f64| compose(&project(vec![clip(1, 0, vec![camera(view, &[])], vec![], BlendMode::Normal)]), Tick(0));
    // output → the View row's place of the same stage
    for (out, view) in [(1u8, 1.0), (2, 3.0), (3, 4.0), (4, 7.0), (5, 8.0)] {
        let shown = line(view);
        assert!(camera_read(0.0, &[], out, 1.0) == shown, "output {out} is not the View's picture of its stage");
    }
    let plain = line(0.0);
    assert!(line(1.0) != plain, "scene guard: the View changes nothing");
    for out in 1..=7u8 {
        assert!(camera_read(0.0, &[], out, 0.0) == plain, "reading output {out} changed the line");
    }
    // a View with no format of its own (demosaic, lens correction: the stage is RGB) with a later stage read: the
    // stage is kept and shown through the RGB copy, the line its View's picture byte for byte (spec-engine's K2)
    for view in [8.0, 9.0] {
        assert!(camera_read(view, &[], 6, 0.0) == line(view), "View {view} with the luma read changed the line");
    }
    // the View on the scene, the demosaiced RGB read: the line is still the scene's view
    assert!(camera_read(1.0, &[], 5, 0.0) == line(1.0), "a wired later stage changed the View's line");
    assert!(camera_read(1.0, &[], 5, 1.0) == line(8.0), "the later stage read past the View is not its picture");
}

/// t4307l (fx-graph-outputs D13.3, spec-engine's E1): the camera's luma and chroma outputs with the `yuv` row off (read
/// from the last RGB pass through the YUV pass's own matrix, the line kept RGB) equal those with it on (the YUV pass's
/// own Y'CbCr) within one code value of Y' and of Cb Cr (two in the chroma picture, which scales Cb Cr by up to 1.86).
/// With the YUV pass's filters off it holds on every pixel; with sharpen and the
/// noise reduction on (they run the YUV pass in RGB, which clips) it holds where the line's RGB did not clip — a clipped
/// pixel's Y'CbCr is no longer in the RGB the line carries. Reading them turns no YUV on in the line.
#[test]
fn t4307l_a_camera_s_luma_and_chroma_need_no_yuv_in_the_line() {
    if kt_gpu::testkit::no_gpu(kt_plugins_builtin::install) {
        return;
    }
    let bare = [("denoise", 0.0), ("fcs", 0.0), ("purple", 0.0), ("sharpen", 0.0)];
    let filtered = [("denoise", 1.0), ("luma_nr", 0.5), ("chroma_nr", 0.5), ("fcs", 0.0), ("purple", 0.0), ("sharpen", 1.0), ("sharpen_amount", 1.0)];
    for (extra, clip_free_only) in [(&bare[..], false), (&filtered[..], true)] {
        let off: Vec<(&str, f64)> = extra.iter().copied().chain([("yuv", 0.0)]).collect();
        let on: Vec<(&str, f64)> = extra.iter().copied().chain([("yuv", 1.0)]).collect();
        let plain = compose(&project(vec![clip(1, 0, vec![camera(0.0, &off)], vec![], BlendMode::Normal)]), Tick(0));
        for out in [6u8, 7] {
            let (a, b) = (camera_read(0.0, &off, out, 1.0), camera_read(0.0, &on, out, 1.0));
            let mut compared = 0usize;
            for (i, (x, y)) in a.chunks(4).zip(b.chunks(4)).enumerate() {
                let line = &plain[i * 4..i * 4 + 3];
                if clip_free_only && line.iter().any(|c| *c == 0 || *c == 255) {
                    continue;
                }
                compared += 1;
                // one code value of Cb Cr shows as up to two in the chroma picture: its decode at mid-grey scales Cb by
                // 2(1 − Kb) ≈ 1.86 and Cr by 2(1 − Kr) ≈ 1.57
                let tol = if out == 7 { 2 } else { 1 };
                let d = x[..3].iter().zip(&y[..3]).map(|(p, q)| p.abs_diff(*q)).max().unwrap_or(0);
                assert!(d <= tol, "output {out} with {extra:?} at pixel {i}: the yuv row moves it by {d}");
            }
            assert!(compared * 2 > a.len() / 4, "scene guard: most of the frame clipped ({compared} compared)");
            assert!(camera_read(0.0, &off, out, 0.0) == plain, "reading output {out} turned YUV on in the line");
        }
    }
}

/// t4307n (fx-graph-outputs D14, 3.2b): a Datamosh event whose vectors a Merge reads at mix 0 composes the unwired
/// frame byte for byte (the vectors ride beside the picture, they never re-plan it); read at mix 1, the frame is the
/// vectors picture, every pixel's B one of exact, clamped, intra (0, 128, 255) and A opaque.
#[test]
fn t4307n_reading_datamosh_s_vectors_changes_nothing() {
    if kt_gpu::testkit::no_gpu(kt_plugins_builtin::install) {
        return;
    }
    let mosh = || {
        let mut f = FxInstance::plugin("datamosh").expect("datamosh");
        for (name, v) in [("lines", 0.0), ("before", 0.0), ("mosh", 1.0), ("gop", 12.0), ("sharp", 0.0)] {
            assert!(f.set_param(name, v), "{name}");
        }
        f
    };
    let t = Tick(4 * 3000);
    let plain = compose(&project(vec![clip(1, 0, vec![mosh()], vec![], BlendMode::Normal)]), t);
    let wired = |mix: f64| {
        let fx = vec![mosh(), merge(BlendMode::Normal, mix)];
        let w = vec![SlotInputs::default(), merged(FxIn::Slot(0), FxIn::Out(0, 1))];
        compose(&project(vec![clip(1, 0, fx, w, BlendMode::Normal)]), t)
    };
    assert!(wired(0.0) == plain, "reading the vectors changed the picture");
    let v = wired(1.0);
    assert!(v != plain, "scene guard: the vectors read are the picture");
    assert!(v.chunks(4).all(|p| matches!(p[2], 0 | 128 | 255) && p[3] == 255), "the vectors picture says something else");
}
