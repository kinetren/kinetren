//! t3877 (hdr-sources-to-sdr D8, kkt-26.11.20 A25): the picture precision follows the
//! setting — a plan is built for ONE precision, the plans' keys follow it, a composition
//! keeps its own against the project's, and undo returns 8-bit with the FORMER keys.
//! (The textures' form and the ledger's count are the GPU half of the same scenario:
//! t3884, `kt-gpu/tests/precision.rs`.) No device is needed here.

use kt_engine::{VideoRenderer, moment_key::moment_key};
use kt_media::Quality;
use kt_model::*;
use kt_time::Tick;

const Q: Quality = Quality::new(320, 180);

fn settings() -> ProjectSettings {
    ProjectSettings {
        fps: 30,
        width: 320,
        height: 180,
        sample_rate: 48000,
        pitch_engine: Default::default(),
        default_shape: Default::default(),
        conform: Default::default(),
        settings_explicit: false,
        precision: Precision::Eight,
    }
}

fn clip(id: u64, lane: u32, media: u64) -> ClipEvent {
    ClipEvent { role: Default::default(), holds: Vec::new(),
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
        duration: Tick(90_000),
        source_in: Tick(0),
        media: MediaId(media),
        gain_db: 0.0,
        reversed: false,
        fx: Vec::new(),
        fx_bypass: Vec::new(),
        fx_auto: vec![],
        opacity: 1.0,
        fx_off: false,
        fx_in: Vec::new(),
    }
}

#[test]
fn t3877_the_precision_follows_the_setting_and_undo_returns_the_former_keys() {
    let mut p = Project::new(settings());
    p.media.push(MediaRef::new(MediaId(1), "media/a.mp4"));
    p.clips.push(clip(1, 0, 1));
    p.validate().expect("the scene validates");

    // 8-bit: the plan says so, the order does too
    let vr8 = VideoRenderer::new(&p);
    let cache = kt_cache::BurstCache::new(kt_cache::CacheConfig::default());
    let plan8 = vr8.frame_plan(&cache, Tick(0), Q);
    assert!(!plan8.deep, "an 8-bit project builds an 8-bit plan");
    let key8 = moment_key(&plan8);
    let rows8 = vr8.layers_at(Tick(0), Q);
    assert!(rows8.iter().all(|(_, _, q)| !q.deep), "the 8-bit order is 8-bit");

    // 16-bit: another precision, another key, another order
    let mut deep = p.clone();
    deep.settings.precision = Precision::Deep;
    let vrd = VideoRenderer::new(&deep);
    let pland = vrd.frame_plan(&cache, Tick(0), Q);
    assert!(pland.deep, "a 16-bit project builds a deep plan");
    assert_ne!(moment_key(&pland), key8, "the moment key follows the precision");
    assert!(
        vrd.layers_at(Tick(0), Q).iter().all(|(_, _, q)| q.deep),
        "the deep order asks deep frames: the order is the read (invariant 4)"
    );
    assert_eq!(pland.out_w, plan8.out_w, "the precision is not a size");

    // the FORM is in the leaf's name (D8): an unnamed source keeps its serial, so the
    // constructor itself is what tells the two forms apart
    use kt_engine::video_plan::Leaf;
    let ident = Some(kt_cache::SourceIdent::of("a"));
    assert_ne!(
        Leaf::frame(ident, 64, 64, false, true).key,
        Leaf::frame(ident, 64, 64, false, false).key,
        "a deep leaf is not the 8-bit leaf's frame"
    );
    assert_eq!(
        Leaf::frame(ident, 64, 64, false, false).key,
        Leaf::frame(ident, 64, 64, false, false).key,
        "an 8-bit leaf's name is exactly the former one"
    );

    // A composition of its OWN precision inside the deep project (D8): the root's plan is
    // deep, the reel's sub-plan is its own (8-bit), and the order descends the same way
    let mut mixed = deep.clone();
    let mut reel = Sequence::new(MediaId(100), "Reel");
    reel.clips.push(clip(11, 0, 1));
    reel.precision = Some(Precision::Eight);
    mixed.sequences.push(reel);
    let mut inst = clip(2, 0, 100);
    inst.start = Tick(90_000);
    mixed.clips.push(inst);
    mixed.validate().expect("the mixed scene validates");
    let vrm = VideoRenderer::new(&mixed);
    let planm = vrm.frame_plan(&cache, Tick(90_000), Q);
    assert!(planm.deep, "the root's plan keeps the project's precision");
    let sub_deep = planm.layers.iter().find_map(|l| match l {
        kt_engine::PlanLayer::One { src, .. } => match src.input.base() {
            kt_engine::video_plan::LayerInput::Nest(n) => Some(n.plan.deep),
            _ => None,
        },
        _ => None,
    });
    assert_eq!(sub_deep, Some(false), "the reel pinned 8-bit composes 8-bit");
    assert!(
        vrm.nest_plan_at(ClipId(2), &cache, Tick(0), Q, None)
            .is_some_and(|sp| !sp.deep),
        "the reel's own order asks 8-bit frames"
    );

    // The setting is an EDIT (undo): the model returns 8-bit, and the renderer built of it
    // keys the moments as the former 8-bit one did — the other precision's frames simply
    // stay until evicted (D8).
    let mut m = TimelineModel::new(p.clone());
    let mut set = p.settings.clone();
    set.precision = Precision::Deep;
    m.apply(Command::SetSettings { settings: set }).expect("the setting applies");
    let vrd2 = VideoRenderer::new(m.project());
    let pland2 = vrd2.frame_plan(&cache, Tick(0), Q);
    assert_eq!(moment_key(&pland2), moment_key(&pland), "the same precision — the same keys");
    m.undo().expect("the setting is one edit");
    let vr8b = VideoRenderer::new(m.project());
    let plan8b = vr8b.frame_plan(&cache, Tick(0), Q);
    assert_eq!(moment_key(&plan8b), key8, "undo returns the FORMER keys");
}

/// The D3 steps 3–6 on one linear-light colour: the boundary's `to_sdr` half as the test's
/// mirror of it (the same formulas the GPU pass runs; the f32 is its own at the last bits, so
/// the byte comparisons below keep a ±1 band at the edges).
fn to_sdr_here(rgb: [f64; 3], a: f64) -> [u8; 4] {
    let nits_to_pq = |l: f64| {
        let y = (l / 10000.0).max(0.0).powf(0.1593170266);
        ((0.8359375 + 18.8515625 * y) / (1.0 + 18.6875 * y)).powf(78.84375)
    };
    let pq_to_nits = |e: f64| {
        let p = e.max(0.0).powf(1.0 / 78.84375);
        10000.0 * (((p - 0.8359375) / (18.8515625 - 18.6875 * p)).max(0.0)).powf(1.0 / 0.1593170266)
    };
    let eetf = |nits: f64, peak: f64| {
        let top = nits_to_pq(peak);
        let e = nits_to_pq(nits) / top;
        let mx = nits_to_pq(203.0) / top;
        if e >= 1.0 {
            return 203.0;
        }
        let ks = 1.5 * mx - 0.5;
        if e < ks {
            return nits;
        }
        let t = (e - ks) / (1.0 - ks);
        let t2 = t * t;
        let t3 = t2 * t;
        let p = (2.0 * t3 - 3.0 * t2 + 1.0) * ks + (t3 - 2.0 * t2 + t) * (1.0 - ks)
            + (-2.0 * t3 + 3.0 * t2) * mx;
        pq_to_nits(p * top)
    };
    let mut rgb = [rgb[0], rgb[1], rgb[2]];
    let m = rgb[0].max(rgb[1]).max(rgb[2]);
    let m_nits = m * 203.0;
    if m_nits > 0.0 {
        let ratio = eetf(m_nits, 1000.0) / m_nits;
        rgb = [rgb[0] * ratio, rgb[1] * ratio, rgb[2] * ratio];
    }
    let (cr, cg, cb) = (rgb[0], rgb[1], rgb[2]);
    let g = [
        cr + (-0.587646484375) * (cg - cr) + (-0.0728759765625) * (cb - cr),
        cg + (-0.12457275390625) * (cr - cg) + (-0.00836181640625) * (cb - cg),
        cb + (-0.01812744140625) * (cr - cb) + (-0.1005859375) * (cg - cb),
    ];
    let lum = (0.21258544921875 * g[0] + 0.7152099609375 * g[1] + 0.07220458984375 * g[2])
        .clamp(0.0, 1.0);
    let low = g[0].min(g[1]).min(g[2]);
    let high = g[0].max(g[1]).max(g[2]);
    let down = (-low).max(0.0) / (lum - low).max(1e-9);
    let up = (high - 1.0).max(0.0) / (high - lum).max(1e-9);
    let t = down.max(up).min(1.0);
    let out: Vec<f64> = (0..3).map(|i| (g[i] + (lum - g[i]) * t).clamp(0.0, 1.0)).collect();
    let aa = a.clamp(0.0, 1.0);
    [
        (out[0].powf(1.0 / 2.4) * 255.0).round() as u8,
        (out[1].powf(1.0 / 2.4) * 255.0).round() as u8,
        (out[2].powf(1.0 / 2.4) * 255.0).round() as u8,
        (aa * 255.0).round() as u8,
    ]
}

/// t3896 (hdr-sources-to-sdr, the delta's boundary scenario): compositions of two precisions
/// meet at a boundary — a DEEP reel pinned inside an 8-bit project reaches its parent
/// tone-mapped (the SDR rendition: 1.0 the SDR white, the highlights rolled and ordered), an
/// 8-bit reel inside a DEEP project is expanded to linear (the white lands at 1.0, the gamut
/// through TO_2020_FROM_709). The plans are the renderer's own (the precision propagation of
/// 5.1c); the test fills the leaves' frames and executes them through the injected executor.
/// Each reel's own bytes equal its standalone render converted by the same boundary — the
/// reel's render does not move because it lies in another precision.
#[test]
fn t3896_compositions_of_two_precisions_meet_at_the_boundary() {
    use kt_engine::video_plan::LayerInput;
    use kt_engine::VideoGpuExec;
    kt_plugins_builtin::install();
    let Some(engine) = kt_gpu::test_engine() else { return };
    let cache = kt_cache::BurstCache::new(kt_cache::CacheConfig::default());
    // the scene's own size: the reel's sub-composite must fit the parent's chain exactly
    // (a foreign size is an incomplete frame — no bytes)
    let q = kt_media::Quality::new(160, 90);
    // TO_2020_FROM_709, in 16384ths (the D3/D10 frozen matrix)
    const T709: [[f64; 3]; 3] = [
        [10279.0, 5395.0, 710.0],
        [1132.0, 15066.0, 186.0],
        [269.0, 1442.0, 14673.0],
    ];

    fn clip(id: u64, lane: u32, media: u64) -> ClipEvent {
        ClipEvent { role: Default::default(), holds: Vec::new(),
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
            duration: Tick(90_000),
            source_in: Tick(0),
            media: MediaId(media),
            gain_db: 0.0,
            reversed: false,
            fx: Vec::new(),
            fx_bypass: Vec::new(),
            fx_auto: vec![],
            opacity: 1.0,
            fx_off: false,
            fx_in: Vec::new(),
        }
    }
    fn scene(precision: Precision, reel_precision: Option<Precision>) -> Project {
        let mut p = Project::new(ProjectSettings {
            fps: 30,
            width: 160,
            height: 90,
            sample_rate: 48000,
            pitch_engine: Default::default(),
            default_shape: Default::default(),
            conform: Default::default(),
            settings_explicit: false,
            precision,
        });
        p.media.push(MediaRef::new(MediaId(1), "synth:ramp"));
        let mut reel = Sequence::new(MediaId(100), "Reel");
        reel.clips.push(clip(11, 0, 1));
        reel.precision = reel_precision;
        p.sequences.push(reel);
        p.clips.push(clip(2, 0, 100));
        p.validate().expect("the scene validates");
        p
    }
    // the leaves' frames, filled after the renderer built the plans: the deep side holds the
    // SDR white and a past-white highlight; the 8-bit side the white and a saturated red
    let (w, h) = (160u32, 90u32);
    let mut deep_bytes = Vec::with_capacity((w * h * 8) as usize);
    for _y in 0..h {
        for x in 0..w {
            let v = if x < w / 2 { 1.0f32 } else { 4.93f32 };
            for c in [v, v, v] {
                deep_bytes.extend_from_slice(&kt_plugin_api::f16::bits(c).to_le_bytes());
            }
            deep_bytes.extend_from_slice(&kt_plugin_api::f16::bits(1.0f32).to_le_bytes());
        }
    }
    let fd = kt_media::VideoFrame::rgba16f(Tick(0), w, h, deep_bytes.clone().into_boxed_slice(), true);
    let mut sdr_bytes = Vec::with_capacity((w * h * 4) as usize);
    for _y in 0..h {
        for x in 0..w {
            let (r, g, b) = if x < w / 2 { (255u8, 255u8, 255u8) } else { (255u8, 0u8, 0u8) };
            sdr_bytes.extend_from_slice(&[r, g, b, 255]);
        }
    }
    let f8 = kt_media::VideoFrame::rgba8(Tick(0), w, h, sdr_bytes.clone().into_boxed_slice(), true);

    // ---- direction A: a DEEP reel pinned inside an 8-bit project ----
    let pa = scene(Precision::Eight, Some(Precision::Deep));
    let vra = VideoRenderer::new(&pa);
    let mut plan_a = vra.frame_plan(&cache, Tick(0), q);
    assert!(!plan_a.deep, "the 8-bit parent stays 8-bit");
    // fill the reel's own leaves with the deep frame
    for l in plan_a.layers.iter_mut() {
        if let kt_engine::PlanLayer::One { src, .. } = l
            && let LayerInput::Nest(n) = &mut src.input
        {
            assert!(n.plan.deep, "the reel pinned Deep composes deep (D8)");
            for l2 in n.plan.layers.iter_mut() {
                if let kt_engine::PlanLayer::One { src, .. } = l2 {
                    src.input = LayerInput::Frame(Some(std::sync::Arc::new(fd.clone())));
                    src.content = xxhash_rust::xxh3::xxh3_64(&fd.rgba);
                                    }
            }
        }
    }
    let mut out_a = Vec::new();
    engine.execute_into(&plan_a, &mut out_a).expect("the mixed plan executes");
    assert_eq!(out_a.len(), (w * h * 4) as usize, "the 8-bit parent reads bytes");
    // tone-mapped: 1.0 is the SDR white (the D3 table's 230), the highlight rolled below the
    // peak and ordered
    let at = |x: usize| out_a[(45 * w as usize + x) * 4];
    let (white, high) = (at(w as usize / 4), at(w as usize * 3 / 4));
    assert!((i32::from(white) - 230).abs() <= 3, "1.0 is the SDR white: {white}");
    assert!(high > white, "the highlight rolls above the white and is ordered: {high}");
    // the 1000-nit highlight rides the tone map to the display's peak (the D3 table's own top)
    // the reel's own render, converted by the same boundary, is the parent's bytes
    let reel_plan_a = vra
        .nest_plan_at(ClipId(2), &cache, Tick(0), q, None)
        .expect("the reel's own plan");
    let mut standalone = reel_plan_a;
    for l in standalone.layers.iter_mut() {
        if let kt_engine::PlanLayer::One { src, .. } = l {
            src.input = LayerInput::Frame(Some(std::sync::Arc::new(fd.clone())));
            src.content = xxhash_rust::xxh3::xxh3_64(&fd.rgba);
                    }
    }
    let mut reel_bytes = Vec::new();
    engine.execute_into(&standalone, &mut reel_bytes).expect("the reel's own render");
    assert_eq!(reel_bytes.len(), (w * h * 8) as usize);
    let mut converted = Vec::with_capacity((w * h * 4) as usize);
    for p in 0..(w * h) as usize {
        let i = p * 8;
        let px = [
            kt_plugin_api::f16::f32_of(u16::from_le_bytes([reel_bytes[i], reel_bytes[i + 1]])),
            kt_plugin_api::f16::f32_of(u16::from_le_bytes([reel_bytes[i + 2], reel_bytes[i + 3]])),
            kt_plugin_api::f16::f32_of(u16::from_le_bytes([reel_bytes[i + 4], reel_bytes[i + 5]])),
            kt_plugin_api::f16::f32_of(u16::from_le_bytes([reel_bytes[i + 6], reel_bytes[i + 7]])),
        ];
        let sdr = to_sdr_here(
            [f64::from(px[0]), f64::from(px[1]), f64::from(px[2])],
            f64::from(px[3]),
        );
        converted.extend_from_slice(&sdr);
    }
    // the parent's acc composes the opaque converted reel over transparent: the same bytes,
    // within the ±1 the driver's f32 keeps at the encode's edges
    for (i, (c, m)) in out_a.chunks_exact(4).zip(converted.chunks_exact(4)).enumerate() {
        for ch in 0..4 {
            assert!(
                (i32::from(c[ch]) - i32::from(m[ch])).abs() <= 1,
                "the reel's own render, converted, is the parent's bytes at {i} ch{ch}: {} vs {}",
                c[ch],
                m[ch]
            );
        }
    }

    // ---- direction B: an 8-bit reel pinned inside a DEEP project ----
    let pb = scene(Precision::Deep, Some(Precision::Eight));
    let vrb = VideoRenderer::new(&pb);
    let mut plan_b = vrb.frame_plan(&cache, Tick(0), q);
    assert!(plan_b.deep, "the deep parent stays deep");
    for l in plan_b.layers.iter_mut() {
        if let kt_engine::PlanLayer::One { src, .. } = l
            && let LayerInput::Nest(n) = &mut src.input
        {
            assert!(!n.plan.deep, "the reel pinned 8-bit composes 8-bit (D8)");
            for l2 in n.plan.layers.iter_mut() {
                if let kt_engine::PlanLayer::One { src, .. } = l2 {
                    src.input = LayerInput::Frame(Some(std::sync::Arc::new(f8.clone())));
                    src.content = xxhash_rust::xxh3::xxh3_64(&f8.rgba);
                                    }
            }
        }
    }
    let mut out_b = Vec::new();
    engine.execute_into(&plan_b, &mut out_b).expect("the mixed plan executes");
    assert_eq!(out_b.len(), (w * h * 8) as usize, "the deep parent reads f16");
    // expanded to linear: the byte white lands at 1.0; the saturated red through
    // TO_2020_FROM_709
    let f16_of = |i: usize| {
        kt_plugin_api::f16::f32_of(u16::from_le_bytes([out_b[i], out_b[i + 1]]))
    };
    let white = (45 * w as usize + w as usize / 4) * 8;
    assert!((f16_of(white) - 1.0).abs() <= 0.002, "the byte white is expanded to 1.0");
    let red = (45 * w as usize + w as usize * 3 / 4) * 8;
    let lin = (255.0f64 / 255.0).powf(2.4);
    let expect = [
        (T709[0][0] * lin + T709[0][1] * 0.0 + T709[0][2] * 0.0) / 16384.0,
        (T709[1][0] * lin + T709[1][1] * 0.0 + T709[1][2] * 0.0) / 16384.0,
        (T709[2][0] * lin + T709[2][1] * 0.0 + T709[2][2] * 0.0) / 16384.0,
    ];
    for (i, e) in expect.iter().enumerate() {
        let got = kt_plugin_api::f16::f32_of(u16::from_le_bytes([out_b[red + i * 2], out_b[red + i * 2 + 1]]));
        assert!(
            (got - *e as f32).abs() <= 0.002,
            "the gamut to BT.2020 ch{i}: {got} vs {e}"
        );
    }
    // the reel's own render, expanded by the same boundary, is the parent's bytes
    let reel_plan_b = vrb
        .nest_plan_at(ClipId(2), &cache, Tick(0), q, None)
        .expect("the reel's own plan");
    let mut standalone_b = reel_plan_b;
    for l in standalone_b.layers.iter_mut() {
        if let kt_engine::PlanLayer::One { src, .. } = l {
            src.input = LayerInput::Frame(Some(std::sync::Arc::new(f8.clone())));
            src.content = xxhash_rust::xxh3::xxh3_64(&f8.rgba);
                    }
    }
    let mut reel8 = Vec::new();
    engine.execute_into(&standalone_b, &mut reel8).expect("the reel's own render");
    assert_eq!(reel8.len(), (w * h * 4) as usize);
    let mut expanded = Vec::with_capacity((w * h * 8) as usize);
    for px in reel8.chunks_exact(4) {
        let lin = [
            (f64::from(px[0]) / 255.0).powf(2.4),
            (f64::from(px[1]) / 255.0).powf(2.4),
            (f64::from(px[2]) / 255.0).powf(2.4),
        ];
        let r = ((T709[0][0] * lin[0] + T709[0][1] * lin[1] + T709[0][2] * lin[2]) / 16384.0) as f32;
        let g = ((T709[1][0] * lin[0] + T709[1][1] * lin[1] + T709[1][2] * lin[2]) / 16384.0) as f32;
        let b = ((T709[2][0] * lin[0] + T709[2][1] * lin[1] + T709[2][2] * lin[2]) / 16384.0) as f32;
        let a = f32::from(px[3]) / 255.0;
        for v in [r, g, b, a] {
            expanded.extend_from_slice(&kt_plugin_api::f16::bits(v).to_le_bytes());
        }
    }
    assert!(
        kt_gpu::deep_frames_divergence(&expanded, &out_b, w, h).is_none(),
        "the reel's own render, expanded, is the parent's bytes"
    );
}

/// t3888 (hdr-sources-to-sdr D12): the island keeps the picture — an 8-bit-only effect at
/// identity (the noise barrier at amount 0 writes the same bytes) in a deep chain is an island
/// (the mark says so, the plan wraps it in one Island pair): the SDR picture and the HDR
/// picture with highlights come back WHOLE (the close's own-input rule — the kernel changed
/// nothing, the input's linear value returns). The renderer built the plan; the leaves are
/// filled and the frame executes through the injected executor.
#[test]
fn t3888_the_identity_island_keeps_the_picture_and_marks_the_effect() {
    use kt_engine::VideoGpuExec;
    kt_plugins_builtin::install();
    let Some(engine) = kt_gpu::test_engine() else { return };
    let cache = kt_cache::BurstCache::new(kt_cache::CacheConfig::default());
    let q = kt_media::Quality::new(160, 90);

    let mut p = Project::new(settings());
    p.settings.precision = Precision::Deep;
    p.media.push(MediaRef::new(MediaId(1), "synth:ramp"));
    let mut c = clip(1, 0, 1);
    c.fx = vec![FxInstance::plugin_with("noise", &[0.0, 1.0, 0.0]).expect("noise is a built-in")];
    p.clips.push(c);
    p.validate().expect("the scene validates");
    // THE MARK (D12): the chain row's "8-bit" — the planner classifies the slot; the Island
    // pair around it is the executor's translation (the planner test holds it in kt-gpu)
    let noise_fx = &p.clips[0].fx[0];
    assert!(
        kt_fx::plan::is_island_effect(noise_fx),
        "the 8-bit-only effect is marked an island"
    );

    // the leaves: an SDR picture and an HDR picture with highlights (both opaque)
    let (w, h) = (q.width, q.height);
    let sdr = {
        let mut b = Vec::with_capacity((w * h * 8) as usize);
        for _y in 0..h {
            for x in 0..w {
                let v = (x as f32 / (w as f32 - 1.0)).max(0.05);
                for ch in [v, v, v] {
                    b.extend_from_slice(&kt_plugin_api::f16::bits(ch).to_le_bytes());
                }
                b.extend_from_slice(&kt_plugin_api::f16::bits(1.0f32).to_le_bytes());
            }
        }
        kt_media::VideoFrame::rgba16f(Tick(0), w, h, b.into_boxed_slice(), true)
    };
    let hdr = {
        let mut b = Vec::with_capacity((w * h * 8) as usize);
        for y in 0..h {
            for x in 0..w {
                let v = if x < w / 2 { 0.4 } else { 3.1 };
                for ch in [v, v, v] {
                    b.extend_from_slice(&kt_plugin_api::f16::bits(ch).to_le_bytes());
                }
                b.extend_from_slice(&kt_plugin_api::f16::bits(1.0f32).to_le_bytes());
            }
        }
        kt_media::VideoFrame::rgba16f(Tick(0), w, h, b.into_boxed_slice(), true)
    };
    // TWO PROJECTS: the upload cache keys the leaf by the renderer's leaf identity (the
    // source's) — one source shared by the two fills would serve the first texture to both
    for (name, media, frame) in [("sdr", "synth:ramp", sdr), ("hdr", "synth:sine:440", hdr)] {
        let mut pp = Project::new(settings());
        pp.settings.precision = Precision::Deep;
        pp.media.push(MediaRef::new(MediaId(if name == "sdr" { 1 } else { 2 }), media));
        let mut c = clip(1, 0, if name == "sdr" { 1 } else { 2 });
        c.fx = vec![FxInstance::plugin_with("noise", &[0.0, 1.0, 0.0]).expect("noise is a built-in")];
        pp.clips.push(c);
        pp.validate().expect("the scene validates");
        let vr = VideoRenderer::new(&pp);
        let mut plan = vr.frame_plan(&cache, Tick(0), q);
        assert!(plan.deep, "the deep project builds a deep plan");
        for l in plan.layers.iter_mut() {
            if let kt_engine::PlanLayer::One { src, .. } = l {
                src.input = kt_engine::video_plan::LayerInput::Frame(Some(std::sync::Arc::new(frame.clone())));
                src.content = xxhash_rust::xxh3::xxh3_64(&frame.rgba);
            }
        }
        let mut out = Vec::new();
        engine.execute_into(&plan, &mut out).expect("the islanded chain executes");
        assert_eq!(out.len(), (w * h * 8) as usize);
        // WHOLE: the identity island's close returns the input's own linear values — the bytes
        // are the leaf frame's (the acc composes the opaque frame over transparent: the fast
        // branch copies it)
        let px = |b: &[u8], i: usize| {
            let k = i * 8;
            (
                kt_plugin_api::f16::f32_of(u16::from_le_bytes([b[k], b[k + 1]])),
                kt_plugin_api::f16::f32_of(u16::from_le_bytes([b[k + 6], b[k + 7]])),
            )
        };
        for i in [0usize, (w as usize / 4), (w as usize * 3 / 4), (w as usize * (h as usize - 1) + w as usize / 2)] {
            let (v, got_a) = px(&out, i);
            let (_, want_a) = px(&frame.rgba, i);
            let want = px(&frame.rgba, i).0;
            let _ = want_a;
            assert!(
                (v - want).abs() <= 0.002 && (got_a - 1.0).abs() <= 0.002,
                "{name}: the identity island returns the input whole at {i}: {v} vs {want}"
            );
        }
    }
}

/// t3889 (hdr-sources-to-sdr D12): two identity islands in a row — adjacent islands share ONE
/// conversion (the plan's single Island pair; the passes count one conversion, not two), and
/// the bytes equal the single island's.
#[test]
fn t3889_two_adjacent_islands_share_one_conversion() {
    use kt_engine::VideoGpuExec;
    kt_plugins_builtin::install();
    let Some(engine) = kt_gpu::test_engine() else { return };
    let cache = kt_cache::BurstCache::new(kt_cache::CacheConfig::default());
    let q = kt_media::Quality::new(160, 90);

    let one = {
        let mut p = Project::new(settings());
        p.settings.precision = Precision::Deep;
        p.media.push(MediaRef::new(MediaId(1), "synth:ramp"));
        let mut c = clip(1, 0, 1);
        c.fx = vec![FxInstance::plugin_with("noise", &[0.0, 1.0, 0.0]).unwrap()];
        p.clips.push(c);
        p.validate().expect("validates");
        p
    };
    let two = {
        let mut p = Project::new(settings());
        p.settings.precision = Precision::Deep;
        p.media.push(MediaRef::new(MediaId(1), "synth:ramp"));
        let mut c = clip(1, 0, 1);
        c.fx = vec![
            FxInstance::plugin_with("noise", &[0.0, 1.0, 0.0]).unwrap(),
            FxInstance::plugin_with("noise", &[0.0, 1.0, 0.0]).unwrap(),
        ];
        p.clips.push(c);
        p.validate().expect("validates");
        p
    };
    // THE MARK on both and the planner's shared pair for the two-slot chain
    for p in [&one, &two] {
        for f in &p.clips[0].fx {
            assert!(kt_fx::plan::is_island_effect(f), "the noise is marked an island");
        }
    }
    let fx2: Vec<FxInstance> = two.clips[0].fx.clone();
    let chain_plan = kt_fx::plan::plan_chain_in(&fx2, 160, 90, 1, 160, 90, 0.5, None, 0, &[], None, true);
    let opens = chain_plan.ops.iter().filter(|o| matches!(o, kt_fx::plan::PlanOp::Island { open: true })).count();
    let closes = chain_plan.ops.iter().filter(|o| matches!(o, kt_fx::plan::PlanOp::Island { open: false })).count();
    assert_eq!((opens, closes), (1, 1), "adjacent islands share one conversion");
    let vr1 = VideoRenderer::new(&one);
    let mut plan1 = vr1.frame_plan(&cache, Tick(0), q);
    let vr2 = VideoRenderer::new(&two);
    let mut plan2 = vr2.frame_plan(&cache, Tick(0), q);
    // the leaves
    let mut b = Vec::with_capacity((q.width * q.height * 8) as usize);
    for _y in 0..q.height {
        for x in 0..q.width {
            let v = 0.2 + 0.4 * (x as f32 / (q.width as f32 - 1.0));
            for ch in [v, v, v] {
                b.extend_from_slice(&kt_plugin_api::f16::bits(ch).to_le_bytes());
            }
            b.extend_from_slice(&kt_plugin_api::f16::bits(1.0f32).to_le_bytes());
        }
    }
    let frame = kt_media::VideoFrame::rgba16f(Tick(0), q.width, q.height, b.into_boxed_slice(), true);
    for plan in [&mut plan1, &mut plan2] {
        for l in plan.layers.iter_mut() {
            if let kt_engine::PlanLayer::One { src, .. } = l {
                src.input = kt_engine::video_plan::LayerInput::Frame(Some(std::sync::Arc::new(frame.clone())));
                src.content = xxhash_rust::xxh3::xxh3_64(&frame.rgba);
            }
        }
    }
    let mut out1 = Vec::new();
    engine.execute_into(&plan1, &mut out1).expect("one island");
    let mut out2 = Vec::new();
    engine.execute_into(&plan2, &mut out2).expect("two islands, one conversion");
    assert_eq!(out1, out2, "the two-island chain's bytes equal the single island's");
}
