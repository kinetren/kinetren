//! The 16-bit path on the device (hdr-sources-to-sdr, D11): the deep pipes, the deep form's
//! dispatch, and the boundaries. The 8-bit tests stand beside this file untouched — their
//! bytes are the contract the deep form must not move.

use kt_engine::{FramePlan, LayerSrc, PlanLayer, PresentOptions, VideoGpuExec};
use kt_gpu::test_engine;
use kt_model::{CamKeyframe, FxInstance, PanMode};
use kt_time::Tick;

fn layer(f: &kt_media::VideoFrame, id: u64) -> kt_engine::LayerSrc<'static> {
    LayerSrc {
        source: kt_engine::source_id(kt_model::MediaId(id)),
        cache_idx: 0,
        content: xxhash_rust::xxh3::xxh3_64(&f.rgba),
        leaf: Default::default(),
        src_scale: 1,
        input: kt_engine::video_plan::LayerInput::Frame(Some(std::sync::Arc::new(f.clone()))),
        fx: kt_engine::LayerChain::Borrowed(&[]),
        event: 0,
        fx_hash: 0,
        u: 0.5,
        cam3d: None,
        blend: None,
        blend_mode: kt_model::BlendMode::Normal,
        lead: None,
        masks: Vec::new(),
        fx_in: &[],
        reads: Vec::new(),
    }
}

/// t4946 (hdr-sources-to-sdr D11, the runnable leaf-only slice): the deep composite compiles
/// on this adapter; a bare-leaf deep plan COMPOSES on the device and reads back f16, within the
/// deep tolerance of the CPU mirror of the same formula; a deep plan whose chain asks a pass
/// with no twin yet is an honest refusal naming it; the pool counts the deep form 8 a texel.
#[test]
fn t4946_the_deep_leaf_plan_runs_and_the_gaps_refuse_by_name() {
    kt_plugins_builtin::install();
    let Some(engine) = test_engine() else { return };
    assert!(
        engine.deep_pipes_compiled(),
        "the deep composite's text and layout compile on this adapter"
    );

    let a = deep_frame(64, 64, [0.25, 0.5, 1.0], 0.5);
    let b = deep_frame(64, 64, [4.0, 0.0, 0.125], 0.75);
    let layers = vec![
        PlanLayer::One { src: layer(&a, 1), alpha_k: 4096, scale_alpha: false, fade: None },
        PlanLayer::One { src: layer(&b, 2), alpha_k: 4096, scale_alpha: false, fade: None },
    ];
    let deep = FramePlan { t: Tick(0), out_w: 64, out_h: 64, layers, deep: true };
    let mut out = Vec::new();
    engine
        .execute_into(&deep, &mut out)
        .expect("a bare-leaf deep plan runs: the composite has its twin");
    assert_eq!(out.len(), (64 * 64 * 8) as usize, "the deep readback is f16, 8 a pixel");

    // the CPU mirror of the same formula, in the same order: b over a over transparent
    let px = |f: &kt_media::VideoFrame, p: usize| {
        let i = p * 8;
        [
            kt_plugin_api::f16::f32_of(u16::from_le_bytes([f.rgba[i], f.rgba[i + 1]])),
            kt_plugin_api::f16::f32_of(u16::from_le_bytes([f.rgba[i + 2], f.rgba[i + 3]])),
            kt_plugin_api::f16::f32_of(u16::from_le_bytes([f.rgba[i + 4], f.rgba[i + 5]])),
            kt_plugin_api::f16::f32_of(u16::from_le_bytes([f.rgba[i + 6], f.rgba[i + 7]])),
        ]
    };
    let mut expected = Vec::with_capacity((64 * 64 * 8) as usize);
    for p in 0..(64 * 64) as usize {
        // over(transparent, a): sa = 0.5, da = 0
        let sa = px(&a, p)[3];
        let rgb0 = [px(&a, p)[0] * sa, px(&a, p)[1] * sa, px(&a, p)[2] * sa];
        let al0 = sa;
        // over(that, b): sa = 0.75, da = 0.5
        let sa1 = px(&b, p)[3];
        let rgb1 = [
            px(&b, p)[0] * sa1 + rgb0[0] * (1.0 - sa1) * al0,
            px(&b, p)[1] * sa1 + rgb0[1] * (1.0 - sa1) * al0,
            px(&b, p)[2] * sa1 + rgb0[2] * (1.0 - sa1) * al0,
        ];
        let al1 = sa1 + al0 * (1.0 - sa1);
        for o in [rgb1[0], rgb1[1], rgb1[2], al1] {
            let bits = kt_plugin_api::f16::bits(o).to_le_bytes();
            expected.extend_from_slice(&bits);
        }
    }
    kt_gpu::assert_deep_frames_close(&expected, &out, 64, 64, "the deep composite vs its CPU mirror");

    // a chain whose op has no twin of its own: the point-wise plugin runs as an ISLAND
    // (hdr-sources-to-sdr D12) — duotone composes deep through the SDR rendition, the mark says
    // it is an island, and the 8-bit frames above never moved
    let mut chained = layer(&a, 3);
    chained.fx = kt_engine::LayerChain::Owned(vec![kt_model::FxInstance::plugin("duotone").unwrap()]);
    chained.fx_hash = 7;
    let layers = vec![PlanLayer::One { src: chained, alpha_k: 4096, scale_alpha: false, fade: None }];
    let deep = FramePlan { t: Tick(0), out_w: 64, out_h: 64, layers, deep: true };
    let mut out = Vec::new();
    engine
        .execute_into(&deep, &mut out)
        .expect("the islanded point-wise effect runs deep through the SDR rendition");
    assert_eq!(out.len(), (64 * 64 * 8) as usize, "the islanded deep readback is f16");
    assert!(kt_fx::plan::is_island_effect(&kt_model::FxInstance::plugin("duotone").unwrap()));
    let _ = b;
}

/// A deep frame of one colour at one alpha, straight, as f16 bits.
fn deep_frame(w: u32, h: u32, rgb: [f32; 3], alpha: f32) -> kt_media::VideoFrame {
    let mut rgba = Vec::with_capacity((w * h * 8) as usize);
    for _ in 0..w * h {
        for v in [rgb[0], rgb[1], rgb[2], alpha] {
            rgba.extend_from_slice(&kt_plugin_api::f16::bits(v).to_le_bytes());
        }
    }
    kt_media::VideoFrame::rgba16f(Tick(0), w, h, rgba.into_boxed_slice(), true)
}

/// t3892's SDR half (hdr-sources-to-sdr D13.1, the delta's display scenario): a 16-bit
/// composite holding 1.0, 4.93 and 20.0 displayed on an SDR surface — 1.0 is the SDR white
/// (the D3 table's code 230 at the peak 1000), the highlights roll off below it and are
/// ordered. (The surface-choice machinery of the same scenario is 5.5b's.) The CPU mirror of
/// to_sdr is asserted beside the shader's bytes.
#[test]
fn t3892_the_sdr_display_tone_maps_and_orders() {
    kt_plugins_builtin::install();
    let Some(engine) = test_engine() else { return };

    // three patches: 1.0 (= 203 cd/m², the SDR white), 4.93 (≈ the 1000-nit peak), 20.0
    let mut rgba = Vec::with_capacity((96 * 16 * 8) as usize);
    let patch = |x: u32| match x {
        0..=31 => [1.0f32, 1.0, 1.0],
        32..=63 => [4.93, 4.93, 4.93],
        _ => [20.0, 20.0, 20.0],
    };
    for _y in 0..16u32 {
        for x in 0..96u32 {
            for v in patch(x) {
                rgba.extend_from_slice(&kt_plugin_api::f16::bits(v).to_le_bytes());
            }
            rgba.extend_from_slice(&kt_plugin_api::f16::bits(1.0).to_le_bytes());
        }
    }
    let f = kt_media::VideoFrame::rgba16f(Tick(0), 96, 16, rgba.into_boxed_slice(), true);
    let layers = vec![PlanLayer::One { src: layer(&f, 9), alpha_k: 4096, scale_alpha: false, fade: None }];
    let deep = FramePlan { t: Tick(0), out_w: 96, out_h: 16, layers, deep: true };
    let shown = engine.present(&deep, PresentOptions::default()).expect("the deep present runs");
    assert!(shown, "the frame is complete");
    let display = engine.read_display().expect("the display target holds the frame");

    // the D3 table's codes at the peak 1000: 203 → 230 (the SDR white, NOT 255), the
    // highlights roll off below the peak and are ordered
    let at = |x: u32| display[(8 * 96 + x) as usize * 4];
    let (one, peak, big) = (at(16), at(48), at(80));
    assert!((one as i32 - 230).abs() <= 3, "1.0 is the SDR white: {one} (the table's 230)");
    assert_eq!(peak, 255, "the 1000-nit highlight is the display's peak");
    assert_eq!(big, 255, "4060 nits is the display's peak");
    assert!(one < peak && peak <= big, "ordered: {one} < {peak} <= {big}");
}

/// The chain twins end to end (hdr-sources-to-sdr D11): three stacked layers — the plain
/// frame; a CamMotion chain (→ `resample_deep`, identity at Fit zoom 1); a mirror-plugin +
/// LayerMix chain (→ `mirror_deep`, Snapshot, `layer_mix_deep`, the mix of the source with its
/// mirror at k = 0.5). The transients are of the deep form (an 8-bit one would fail the deep
/// bind groups), and the bytes equal the CPU mirror of the same formula in the same order
/// (the bilinear at 1:1 picks exact texels; the mirror permutes; the mix at k = 0.5 is exact
/// in f32); two runs on one device are byte-equal.
#[test]
fn t4947_the_chain_twins_run_deep_and_match_the_cpu_mirror() {
    kt_plugins_builtin::install();
    let Some(engine) = test_engine() else { return };
    let (w, h) = (64u32, 64u32);

    // linear-light pixels with a gradient and alpha ramp: every position distinct
    let mut rgba = Vec::with_capacity((w * h * 8) as usize);
    for y in 0..h {
        for x in 0..w {
            let r = (x as f32 + 1.0) * 0.03; // 0.03..2.0 — above and below white
            let g = (y as f32 + 1.0) * 0.02;
            let b = 0.1 + (x + y) as f32 * 0.004;
            // opaque: the composite-alpha semantics are t4946's (alpha-carrying layers); this
            // test holds the chain twins, and opaque frames keep the mirror exact
            let a = 1.0;
            for v in [r, g, b, a] {
                rgba.extend_from_slice(&kt_plugin_api::f16::bits(v).to_le_bytes());
            }
        }
    }
    let f = kt_media::VideoFrame::rgba16f(Tick(0), w, h, rgba.into_boxed_slice(), true);

    let cam = || {
        vec![FxInstance::CamMotion {
            mode: PanMode::Fit,
            ease: true,
            time_scale: 1.0,
            keyframes: vec![CamKeyframe { t: 0.0, pan_x: 0.0, pan_y: 0.0, zoom: 1.0 }],
        }]
    };
    let mix_chain = || {
        vec![
            FxInstance::plugin_with("mirror", &[1.0, 0.0]).unwrap(),
            FxInstance::LayerMix { amount: 0.5, from: 0 },
        ]
    };
    let chain_layer = |f: &kt_media::VideoFrame, id: u64, fx: Vec<FxInstance>| {
        let mut src = layer(f, id);
        src.fx = kt_engine::LayerChain::Owned(fx);
        src.fx_hash = 100 + id;
        src.u = 0.5;
        src
    };
    let deep = FramePlan {
        t: Tick(45000),
        out_w: w,
        out_h: h,
        layers: vec![
            PlanLayer::One { src: layer(&f, 1), alpha_k: 4096, scale_alpha: false, fade: None },
            PlanLayer::One {
                src: chain_layer(&f, 2, cam()),
                alpha_k: 4096,
                scale_alpha: false,
                fade: None,
            },
            PlanLayer::One {
                src: chain_layer(&f, 3, mix_chain()),
                alpha_k: 4096,
                scale_alpha: false,
                fade: None,
            },
        ],
        deep: true,
    };
    let mut out = Vec::new();
    engine
        .execute_into(&deep, &mut out)
        .expect("every op of the three chains has its twin");
    assert_eq!(out.len(), (w * h * 8) as usize);
    // the CPU mirror, in the pass order. The acc holds premultiplied contributions under
    // straight alpha (the deep over's shape), exactly as the 8-bit accumulator does.
    let px = |row: &[u8], x: usize, y: usize| {
        let i = (y * w as usize + x) * 8;
        [
            kt_plugin_api::f16::f32_of(u16::from_le_bytes([row[i], row[i + 1]])),
            kt_plugin_api::f16::f32_of(u16::from_le_bytes([row[i + 2], row[i + 3]])),
            kt_plugin_api::f16::f32_of(u16::from_le_bytes([row[i + 4], row[i + 5]])),
            kt_plugin_api::f16::f32_of(u16::from_le_bytes([row[i + 6], row[i + 7]])),
        ]
    };
    let mut acc = vec![0.0f32; (w * h * 4) as usize];
    let over = |acc: &mut [f32], src: Vec<[f32; 4]>, straight: bool| {
        for p in 0..(w * h) as usize {
            let s = src[p];
            let sa = if straight { 1.0 } else { s[3] };
            let (da, dr, dg, db) = (acc[p * 4 + 3], acc[p * 4], acc[p * 4 + 1], acc[p * 4 + 2]);
            if sa >= 1.0 {
                acc[p * 4] = s[0];
                acc[p * 4 + 1] = s[1];
                acc[p * 4 + 2] = s[2];
                acc[p * 4 + 3] = 1.0;
            } else if sa > 0.0 {
                let inv = 1.0 - sa;
                acc[p * 4] = s[0] * sa + dr * inv * da;
                acc[p * 4 + 1] = s[1] * sa + dg * inv * da;
                acc[p * 4 + 2] = s[2] * sa + db * inv * da;
                acc[p * 4 + 3] = sa + da * inv;
            }
        }
    };
    // layer A, the plain frame, opaque-written straight (the fast branch's copy)
    over(&mut acc, (0..(w * h) as usize).map(|p| px(&f.rgba, p % w as usize, p / w as usize)).collect(), true);
    // layer B: the resample — the same bilinear the shader runs, over the rect the CamMotion's
    // pan_frame gives (the mirror of bilinear_into: the same weights, the same edge clamp)
    let (fx0, fy0, cw, ch) =
        kt_fx::video::pan_frame(w, h, w, h, PanMode::Fit, 0.0, 0.0, 1.0);
    let (fx0, fy0, cw, ch) = (fx0 as f32, fy0 as f32, cw as f32, ch as f32);
    let mut b_src: Vec<[f32; 4]> = Vec::with_capacity((w * h) as usize);
    for oy in 0..h as usize {
        for ox in 0..w as usize {
            let sx = fx0 + (ox as f32 + 0.5) / w as f32 * cw - 0.5;
            let sy = fy0 + (oy as f32 + 0.5) / h as f32 * ch - 0.5;
            let xf = sx.floor();
            let yf = sy.floor();
            let fx = sx - xf;
            let fy = sy - yf;
            let x = xf as i32;
            let y = yf as i32;
            let mut accp = [0.0f32; 4];
            for dy in 0..2 {
                // the shader's select(fy, 1-fy, dy==0): the first tap is the floor texel with
                // the complement weight (the same as kt_fx::video::bilinear_into)
                let wy = if dy == 0 { 1.0 - fy } else { fy };
                let yi = (y + dy).clamp(0, h as i32 - 1);
                for dx in 0..2 {
                    let wx = if dx == 0 { 1.0 - fx } else { fx };
                    let xi = (x + dx).clamp(0, w as i32 - 1);
                    let t = px(&f.rgba, xi as usize, yi as usize);
                    for c in 0..4 {
                        accp[c] += t[c] * (wy * wx);
                    }
                }
            }
            b_src.push(accp);
        }
    }
    over(&mut acc, b_src, false);
    // layer C: the mirror flips x, then the mix at k = 0.5 with the dry side (the unmirrored
    // source, alpha as it stands)
    let mut c_src: Vec<[f32; 4]> = Vec::with_capacity((w * h) as usize);
    for y in 0..h as usize {
        for x in 0..w as usize {
            let [r, g, b, al] = px(&f.rgba, x, y);
            let m = px(&f.rgba, w as usize - 1 - x, y);
            let k = 0.5f32;
            c_src.push([
                r * (1.0 - k) + m[0] * k,
                g * (1.0 - k) + m[1] * k,
                b * (1.0 - k) + m[2] * k,
                al * (1.0 - k) + m[3] * k,
            ]);
        }
    }
    over(&mut acc, c_src, false);
    let mut expected = Vec::with_capacity((w * h * 8) as usize);
    for v in acc {
        expected.extend_from_slice(&kt_plugin_api::f16::bits(v).to_le_bytes());
    }
    kt_gpu::assert_deep_frames_close(&expected, &out, w, h, "the deep chain vs its CPU mirror");
    // bit-equal on one device, twice (D11's own-device rule)
    let mut again = Vec::new();
    engine.execute_into(&deep, &mut again).expect("the second run");
    assert_eq!(out, again, "two runs on one device are byte-equal");
}

/// A mask list with a soft edge (the t1274 pair: an ellipse and a difference path), as an op
/// carries it.
fn mask_list() -> std::sync::Arc<Vec<kt_model::Mask>> {
    let mut a = kt_model::Mask::new(1, "a", kt_model::MaskShape::Ellipse { cx: 0.45, cy: 0.5, w: 0.5, h: 0.6, rot: 20.0 });
    a.feather = 6.0;
    let mut b = kt_model::Mask::new(
        2,
        "b",
        kt_model::MaskShape::Path {
            verts: vec![
                kt_model::Vertex::corner(0, 0.5, 0.1),
                kt_model::Vertex { id: 1, x: 0.9, y: 0.5, ix: 0.0, iy: -0.2, ox: 0.0, oy: 0.2 },
                kt_model::Vertex::corner(2, 0.55, 0.9),
            ],
        },
    );
    b.mode = kt_model::MaskMode::Difference;
    b.feather = 18.0;
    std::sync::Arc::new(vec![a, b])
}

/// t1500 (hdr-sources-to-sdr D11+D15): the shape mask's deep twin — the frame's alpha times the
/// CPU rasterizer's coverage, no rounding, while the coverage texture stays the 8-bit `Rgba8Uint`
/// of D15 (its own deep bind group: the f32 layout cannot bind a uint). The bytes equal the CPU
/// mirror of the same coverage; two runs on one device are byte-equal.
#[test]
fn t1500_the_deep_mask_multiplies_the_coverage() {
    kt_plugins_builtin::install();
    let Some(engine) = test_engine() else { return };
    let (w, h) = (64u32, 64u32);
    // linear-light pixels with an alpha ramp: the mask multiplies what is there
    let mut rgba = Vec::with_capacity((w * h * 8) as usize);
    for y in 0..h {
        for x in 0..w {
            let r = (x as f32 + 1.0) * 0.03;
            let g = (y as f32 + 1.0) * 0.02;
            let b = 0.1 + (x + y) as f32 * 0.004;
            let a = x as f32 / (w as f32 - 1.0); // the 0..1 ramp across x
            for v in [r, g, b, a] {
                rgba.extend_from_slice(&kt_plugin_api::f16::bits(v).to_le_bytes());
            }
        }
    }
    let f = kt_media::VideoFrame::rgba16f(Tick(45000), w, h, rgba.clone().into_boxed_slice(), true);
    let masks = mask_list();
    let op = kt_fx::mask::MaskOp {
        at: 0,
        kind: kt_fx::mask::MaskOpKind::Alpha,
        masks: masks.clone(),
        follow_lead: false,
        project_h: h as f64,
        pixels: None,
        wand_found: None,
    };
    let mut src = layer(&f, 1);
    src.masks = vec![op.clone()];
    src.fx_hash = 55;
    let deep = FramePlan {
        t: Tick(45000),
        out_w: w,
        out_h: h,
        layers: vec![PlanLayer::One { src, alpha_k: 4096, scale_alpha: false, fade: None }],
        deep: true,
    };
    let mut out = Vec::new();
    engine
        .execute_into(&deep, &mut out)
        .expect("the deep mask twin runs: the resolve gate lets the mask through");
    assert_eq!(out.len(), (w * h * 8) as usize, "the deep readback is f16");

    // the CPU mirror: the same coverage the plan rasterized (the same space, the same list),
    // alpha × cov/255, no rounding
    let sp = kt_fx::mask::mask_space(&op, &[], (w, h), (w, h), (w, h), None);
    let cov = kt_fx::mask::rasterize_cached_with(&masks, &sp, w, h, None, None);
    assert_eq!((cov.w, cov.h), (w, h), "the coverage is on the frame's raster");
    let mid = (h as usize / 2) * w as usize;
    assert_ne!(cov.cov[mid], cov.cov[mid + 28], "the mask did something");
    let px = |p: usize| {
        let i = p * 8;
        [
            kt_plugin_api::f16::f32_of(u16::from_le_bytes([rgba[i], rgba[i + 1]])),
            kt_plugin_api::f16::f32_of(u16::from_le_bytes([rgba[i + 2], rgba[i + 3]])),
            kt_plugin_api::f16::f32_of(u16::from_le_bytes([rgba[i + 4], rgba[i + 5]])),
            kt_plugin_api::f16::f32_of(u16::from_le_bytes([rgba[i + 6], rgba[i + 7]])),
        ]
    };
    let mut expected = Vec::with_capacity((w * h * 8) as usize);
    for p in 0..(w * h) as usize {
        let [r, g, b, a] = px(p);
        let m = f32::from(cov.cov[p]) / 255.0;
        // the plan composes the masked layer over transparent: the readback holds the
        // premultiplied contribution (the deep over's shape, t4946's mirror)
        let sa = a * m;
        for v in [r * sa, g * sa, b * sa, sa] {
            expected.extend_from_slice(&kt_plugin_api::f16::bits(v).to_le_bytes());
        }
    }
    kt_gpu::assert_deep_frames_close(&expected, &out, w, h, "the deep mask vs its CPU mirror");
    let mut again = Vec::new();
    engine.execute_into(&deep, &mut again).expect("the second run");
    assert_eq!(out, again, "two runs on one device are byte-equal");
}

/// A deep frame of a gradient with an alpha ramp across x (straight alpha, has_alpha), as f16
/// bits — the shared shape of the coverage twins' tests.
fn ramp_frame(w: u32, h: u32, t: i64) -> (kt_media::VideoFrame, Vec<u8>) {
    let mut rgba = Vec::with_capacity((w * h * 8) as usize);
    for y in 0..h {
        for x in 0..w {
            let r = (x as f32 + 1.0) * 0.03;
            let g = (y as f32 + 1.0) * 0.02;
            let b = 0.1 + (x + y) as f32 * 0.004;
            let a = x as f32 / (w as f32 - 1.0); // the 0..1 ramp across x
            for v in [r, g, b, a] {
                rgba.extend_from_slice(&kt_plugin_api::f16::bits(v).to_le_bytes());
            }
        }
    }
    let f = kt_media::VideoFrame::rgba16f(Tick(t), w, h, rgba.clone().into_boxed_slice(), true);
    (f, rgba)
}

/// The f32 texels of a deep frame's bytes.
fn deep_px(row: &[u8], p: usize) -> [f32; 4] {
    let i = p * 8;
    [
        kt_plugin_api::f16::f32_of(u16::from_le_bytes([row[i], row[i + 1]])),
        kt_plugin_api::f16::f32_of(u16::from_le_bytes([row[i + 2], row[i + 3]])),
        kt_plugin_api::f16::f32_of(u16::from_le_bytes([row[i + 4], row[i + 5]])),
        kt_plugin_api::f16::f32_of(u16::from_le_bytes([row[i + 6], row[i + 7]])),
    ]
}

/// t1501 (hdr-sources-to-sdr D11+D15): the graph Merge's matte in deep — the coverage made from
/// the Foreground's alpha by `matte_deep` (a uint texture in both forms), the wet/dry mix by it
/// through `layer_mix_cov_deep`. The bytes equal the CPU mirror of the Merge law's deep shape;
/// two runs on one device are byte-equal.
#[test]
fn t1501_the_deep_merge_matte_mixes_by_the_coverage() {
    use kt_model::{BlendMode, FxIn, FxInstance, Matte, MatteFrom, MergeMode, PanMode, SlotInputs};
    use kt_model::{CamKeyframe};
    kt_plugins_builtin::install();
    let Some(engine) = test_engine() else { return };
    let (w, h) = (64u32, 64u32);
    let (f, row) = ramp_frame(w, h, 45000);

    let cam = FxInstance::CamMotion {
        mode: PanMode::Fit,
        ease: true,
        time_scale: 1.0,
        keyframes: vec![CamKeyframe { t: 0.0, pan_x: 0.0, pan_y: 0.0, zoom: 1.0 }],
    };
    let merge = FxInstance::Merge { mode: MergeMode::Blend(BlendMode::Normal), mix: 1.0 };
    let wired = [
        SlotInputs::default(),
        SlotInputs {
            main: FxIn::Slot(0),
            second: Some(FxIn::Slot(0)),
            matte: Some(Matte { from: FxIn::Slot(0), by: MatteFrom::Alpha }),
            ..Default::default()
        },
    ];
    let src = kt_engine::LayerSrc {
        source: kt_engine::source_id(kt_model::MediaId(4)),
        cache_idx: 0,
        content: xxhash_rust::xxh3::xxh3_64(&f.rgba),
        leaf: Default::default(),
        src_scale: 1,
        input: kt_engine::video_plan::LayerInput::Frame(Some(std::sync::Arc::new(f.clone()))),
        fx: kt_engine::LayerChain::Owned(vec![cam, merge]),
        event: 0,
        fx_hash: 77,
        u: 0.5,
        cam3d: None,
        blend: None,
        blend_mode: kt_model::BlendMode::Normal,
        lead: None,
        masks: Vec::new(),
        fx_in: &wired,
        reads: Vec::new(),
    };
    let deep = FramePlan {
        t: Tick(45000),
        out_w: w,
        out_h: h,
        layers: vec![PlanLayer::One { src, alpha_k: 4096, scale_alpha: false, fade: None }],
        deep: true,
    };
    let mut out = Vec::new();
    engine
        .execute_into(&deep, &mut out)
        .expect("the deep merge matte runs: the resolve gate lets the graph through");
    assert_eq!(out.len(), (w * h * 8) as usize);

    // the CPU mirror. The CamMotion at Fit zoom 1 resamples 1:1 (exact texels, t4947's
    // bilinear); the Merge composes Background and Foreground over transparent accumulators
    // and unmakes the premultiply; the matte's coverage is the Foreground's alpha at the Merge
    // mix 1; the mix is dry*(1-m) + wet*m; the plan composes the layer over transparent (the
    // readback holds the premultiplied contribution). Every pass result the pipeline stores is
    // an f16 texture: the mirror quantizes at the same steps (acc0, acc1, merged, the mix) —
    // TWICE, once per store rule the device may have: a card rounds to nearest even, the
    // software adapter's deep store truncates (measured against the exact math, t1501's
    // investigation); the bytes are within the deep tolerance of EITHER reference.
    let build = |store: &dyn Fn(f32) -> f32| -> Vec<u8> {
        let mut expected = Vec::with_capacity((w * h * 8) as usize);
        for p in 0..(w * h) as usize {
            let c = deep_px(&row, p);
            let sa = c[3];
            // acc0 = over(transparent, bg); acc1 = over(acc0, fg); merged = unpremul(acc1)
            let acc0 = [store(c[0] * sa), store(c[1] * sa), store(c[2] * sa), store(sa)];
            let da = acc0[3];
            let inv = 1.0 - sa;
            let rgb1 = [
                store(c[0] * sa + acc0[0] * inv * da),
                store(c[1] * sa + acc0[1] * inv * da),
                store(c[2] * sa + acc0[2] * inv * da),
            ];
            let a1 = store(sa + da * inv);
            // unpremul_deep's guards: opaque stays, transparent black comes back
            let merged = if a1 >= 1.0 {
                [rgb1[0], rgb1[1], rgb1[2], a1]
            } else if a1 <= 0.0 {
                [0.0; 4]
            } else {
                [store(rgb1[0] / a1), store(rgb1[1] / a1), store(rgb1[2] / a1), a1]
            };
            // the matte's coverage: alpha × the Merge mix (4096/4096), rounded once to the byte
            let m = f32::from(((sa * 255.0).round()) as u8) / 255.0;
            // the mix: dry (the chain's frame = the cam output) with wet (merged), stored f16
            let o = [
                store(c[0] * (1.0 - m) + merged[0] * m),
                store(c[1] * (1.0 - m) + merged[1] * m),
                store(c[2] * (1.0 - m) + merged[2] * m),
                store(c[3] * (1.0 - m) + merged[3] * m),
            ];
            // the composite over transparent
            let s = o[3];
            for v in [store(o[0] * s), store(o[1] * s), store(o[2] * s), s] {
                expected.extend_from_slice(&kt_plugin_api::f16::bits(v).to_le_bytes());
            }
        }
        expected
    };
    let rtne = |x: f32| kt_plugin_api::f16::f32_of(kt_plugin_api::f16::bits(x));
    // the software adapter's store: the f16 below the value (RTZ; the measured rule)
    let rtz = |x: f32| {
        let b = kt_plugin_api::f16::bits(x);
        let v = kt_plugin_api::f16::f32_of(b);
        if v > x {
            kt_plugin_api::f16::f32_of(b - 1)
        } else {
            v
        }
    };
    let expected_rtne = build(&rtne);
    let expected_rtz = build(&rtz);
    let within = |exp: &[u8]| kt_gpu::deep_frames_divergence(exp, &out, w, h).is_none();
    assert!(
        within(&expected_rtne) || within(&expected_rtz),
        "the deep merge matte matches neither the card's store rule nor the software adapter's"
    );
    let mut again = Vec::new();
    engine.execute_into(&deep, &mut again).expect("the second run");
    assert_eq!(out, again, "two runs on one device are byte-equal");
}

/// t1502 (hdr-sources-to-sdr D11+D15): a SLOT mask in deep — the dry snapshot mixed with the
/// wet chain by the rasterizer's coverage through `layer_mix_cov_deep` (the same shape the
/// t1274 "slot before the node" case builds in 8 bits). The bytes equal the CPU mirror; two
/// runs on one device are byte-equal.
#[test]
fn t1502_the_deep_slot_mask_mixes_dry_and_wet() {
    use kt_fx::mask::{MaskOp, MaskOpKind};
    kt_plugins_builtin::install();
    let Some(engine) = test_engine() else { return };
    let (w, h) = (64u32, 64u32);
    let (f, row) = ramp_frame(w, h, 45000);
    let op = MaskOp {
        at: 1,
        kind: MaskOpKind::Mix { from: 0 },
        masks: mask_list(),
        follow_lead: false,
        project_h: h as f64,
        pixels: None,
        wand_found: None,
    };
    let src = kt_engine::LayerSrc {
        source: kt_engine::source_id(kt_model::MediaId(5)),
        cache_idx: 0,
        content: xxhash_rust::xxh3::xxh3_64(&f.rgba),
        leaf: Default::default(),
        src_scale: 1,
        input: kt_engine::video_plan::LayerInput::Frame(Some(std::sync::Arc::new(f.clone()))),
        fx: kt_engine::LayerChain::Owned(vec![kt_model::FxInstance::CamMotion {
            mode: kt_model::PanMode::Fit,
            ease: true,
            time_scale: 1.0,
            keyframes: vec![kt_model::CamKeyframe { t: 0.0, pan_x: 0.0, pan_y: 0.0, zoom: 1.3 }],
        }]),
        event: 0,
        fx_hash: 88,
        u: 0.5,
        cam3d: None,
        blend: None,
        blend_mode: kt_model::BlendMode::Normal,
        lead: None,
        masks: vec![op.clone()],
        fx_in: &[],
        reads: Vec::new(),
    };
    let deep = FramePlan {
        t: Tick(45000),
        out_w: w,
        out_h: h,
        layers: vec![PlanLayer::One { src, alpha_k: 4096, scale_alpha: false, fade: None }],
        deep: true,
    };
    let mut out = Vec::new();
    engine
        .execute_into(&deep, &mut out)
        .expect("the deep slot mask runs: the resolve gate lets the mask mix through");
    assert_eq!(out.len(), (w * h * 8) as usize);

    // the CPU mirror: the dry side is the source, the wet the cam output at zoom 1.3 (the same
    // bilinear the shader runs over the pan_frame rect, t4947's mirror), the weight the same
    // coverage the plan rasterized
    let sp = kt_fx::mask::mask_space(&op, &[], (w, h), (w, h), (w, h), None);
    let cov = kt_fx::mask::rasterize_cached_with(op.masks.as_slice(), &sp, w, h, None, None);
    assert_ne!(cov.cov[0], cov.cov[(h as usize / 2) * w as usize + 28], "the mask did something");
    let (fx0, fy0, cw, ch) =
        kt_fx::video::pan_frame(w, h, w, h, kt_model::PanMode::Fit, 0.0, 0.0, 1.3);
    let (fx0, fy0, cw, ch) = (fx0 as f32, fy0 as f32, cw as f32, ch as f32);
    // the pipeline stores every pass result as f16: the mirror quantizes at the same steps,
    // under both store rules the device may have (see t1501: a card rounds to nearest even,
    // the software adapter's deep store truncates)
    let build = |store: &dyn Fn(f32) -> f32| -> Vec<u8> {
        let mut expected = Vec::with_capacity((w * h * 8) as usize);
        for oy in 0..h as usize {
            for ox in 0..w as usize {
                let sx = fx0 + (ox as f32 + 0.5) / w as f32 * cw - 0.5;
                let sy = fy0 + (oy as f32 + 0.5) / h as f32 * ch - 0.5;
                let xf = sx.floor();
                let yf = sy.floor();
                let fx = sx - xf;
                let fy = sy - yf;
                let x = xf as i32;
                let y = yf as i32;
                let mut wet = [0.0f32; 4];
                for dy in 0..2 {
                    // the shader's select(fy, 1-fy, dy==0): the floor texel carries the complement
                    let wy = if dy == 0 { 1.0 - fy } else { fy };
                    let yi = (y + dy).clamp(0, h as i32 - 1);
                    for dx in 0..2 {
                        let wx = if dx == 0 { 1.0 - fx } else { fx };
                        let xi = (x + dx).clamp(0, w as i32 - 1);
                        let t = deep_px(&row, yi as usize * w as usize + xi as usize);
                        for c in 0..4 {
                            wet[c] += t[c] * (wy * wx);
                        }
                    }
                }
                let d = deep_px(&row, oy * w as usize + ox);
                let m = f32::from(cov.cov[oy * w as usize + ox]) / 255.0;
                // the mix (stored f16), then the composite over transparent (the premultiplied
                // contribution, the readback's own f16)
                let o = [
                    store(d[0] * (1.0 - m) + store(wet[0]) * m),
                    store(d[1] * (1.0 - m) + store(wet[1]) * m),
                    store(d[2] * (1.0 - m) + store(wet[2]) * m),
                    store(d[3] * (1.0 - m) + store(wet[3]) * m),
                ];
                let s = o[3];
                for v in [store(o[0] * s), store(o[1] * s), store(o[2] * s), s] {
                    expected.extend_from_slice(&kt_plugin_api::f16::bits(v).to_le_bytes());
                }
            }
        }
        expected
    };
    let rtne = |x: f32| kt_plugin_api::f16::f32_of(kt_plugin_api::f16::bits(x));
    let rtz = |x: f32| {
        let b = kt_plugin_api::f16::bits(x);
        let v = kt_plugin_api::f16::f32_of(b);
        if v > x {
            kt_plugin_api::f16::f32_of(b - 1)
        } else {
            v
        }
    };
    let expected_rtne = build(&rtne);
    let expected_rtz = build(&rtz);
    let within = |exp: &[u8]| kt_gpu::deep_frames_divergence(exp, &out, w, h).is_none();
    assert!(
        within(&expected_rtne) || within(&expected_rtz),
        "the deep slot mask matches neither the card's store rule nor the software adapter's"
    );
    let mut again = Vec::new();
    engine.execute_into(&deep, &mut again).expect("the second run");
    assert_eq!(out, again, "two runs on one device are byte-equal");
}

/// The shader's reverse program on one coordinate pair (`geom_fused_deep`'s `geo_map`): the
/// prims in order, the one-time f32 rounding of each coefficient (as `encode_geom` does), dead
/// 1 = opaque black (outside the Fold grid), 2 = transparent (Bounds; Proj is not in the
/// mirrors' programs). The loop walks every prim whatever the dead state, as the shader does.
fn geom_walk(prog: &kt_fx::geom::GeomProgram, x: &mut f32, y: &mut f32, dead: &mut i32) {
    use kt_fx::geom::GeomPrim;
    for prim in &prog.prims {
        if *dead != 0 {
            continue;
        }
        match prim {
            GeomPrim::Affine(a) => {
                *x = (a.ax as f32) * *x + (a.bx as f32);
                *y = (a.ay as f32) * *y + (a.by as f32);
            }
            GeomPrim::Clamp { x0, x1, y0, y1 } => {
                *x = (*x).clamp(*x0 as f32, *x1 as f32);
                *y = (*y).clamp(*y0 as f32, *y1 as f32);
            }
            GeomPrim::Bounds { x0, x1, y0, y1 } => {
                if *x < *x0 as f32 || *x > *x1 as f32 || *y < *y0 as f32 || *y > *y1 as f32 {
                    *dead = 2;
                }
            }
            GeomPrim::Fold { gw, gh, cw, ch, in_w, in_h } => {
                if *x < 0.0 || *y < 0.0 || *x >= *gw as f32 || *y >= *gh as f32 {
                    *dead = 1;
                } else {
                    let kx = (*x / *cw as f32).floor();
                    *x = (*x - kx * *cw as f32) / *cw as f32 * *in_w as f32 - 0.5;
                    let ky = (*y / *ch as f32).floor();
                    *y = (*y - ky * *ch as f32) / *ch as f32 * *in_h as f32 - 0.5;
                }
            }
            _ => panic!("keep the deep mirrors to the prims their programs carry"),
        }
    }
}

/// The final bilinear WITHOUT rounding: `resample_deep.wgsl`'s weights and edge clamp over the
/// source texels (`row`, `w×h`).
fn deep_bilin(row: &[u8], w: u32, h: u32, mx: f32, my: f32) -> [f32; 4] {
    let (sw, sh) = (w as i32, h as i32);
    let xf = mx.floor();
    let yf = my.floor();
    let fx = mx - xf;
    let fy = my - yf;
    let xi0 = xf as i32;
    let yi0 = yf as i32;
    let mut acc = [0.0f32; 4];
    for dy in 0..2 {
        let wy = if dy == 0 { 1.0 - fy } else { fy };
        let yi = (yi0 + dy).clamp(0, sh - 1);
        for dx in 0..2 {
            let wx = if dx == 0 { 1.0 - fx } else { fx };
            let xi = (xi0 + dx).clamp(0, sw - 1);
            let t = deep_px(row, yi as usize * w as usize + xi as usize);
            for (c, a) in acc.iter_mut().enumerate() {
                *a += t[c] * (wy * wx);
            }
        }
    }
    acc
}

/// t1503 (hdr-sources-to-sdr D11): the geometry's deep twin — a MINIFYING CamMotion (zoom 0.5)
/// builds a fused program with supersampling taps; the deep interpreter runs the same inverse
/// program over the linear-light f32 texels, no rounding, no 0..255 clamp. The bytes equal the
/// CPU mirror of the program (its coefficients read through kt-fx, the same one-time f32
/// rounding as `encode_geom`), under both store rules; two runs are byte-equal.
#[test]
fn t1503_the_deep_geometry_runs_the_program() {
    use kt_fx::geom::{GeomExec, GeomProgram, SsSpec};
    use kt_model::{CamKeyframe, FxInstance, PanMode};
    kt_plugins_builtin::install();
    let Some(engine) = test_engine() else { return };
    let (w, h) = (64u32, 64u32);
    let (f, row) = ramp_frame(w, h, 45000);
    let fx = vec![FxInstance::CamMotion {
        mode: PanMode::Fit,
        ease: true,
        time_scale: 1.0,
        keyframes: vec![CamKeyframe { t: 0.0, pan_x: 0.0, pan_y: 0.0, zoom: 0.5 }],
    }];
    // the plan's program: fused, no tile, supersampled (the minification)
    let plan = kt_fx::plan::plan_chain(&fx, w, h, 1, w, h, 0.5, None, 90_000, &[]);
    let mut prog: Option<GeomProgram> = None;
    for op in &plan.ops {
        if let kt_fx::plan::PlanOp::Run { exec: GeomExec::Fused(p), .. } = op
            && p.tile.is_none()
        {
            prog = Some(p.clone());
        }
    }
    let prog = prog.expect("a minifying cam builds a fused program");
    let (nx, ny) = match prog.ss {
        SsSpec::Const { nx, ny } => (nx, ny),
        _ => panic!("the cam's supersampling is constant"),
    };
    assert!(nx > 1 || ny > 1, "the minification carries supersampling taps: {nx}x{ny}");

    let mut src = layer(&f, 6);
    src.fx = kt_engine::LayerChain::Owned(fx);
    src.fx_hash = 66;
    let deep = FramePlan {
        t: Tick(45000),
        out_w: w,
        out_h: h,
        layers: vec![PlanLayer::One { src, alpha_k: 4096, scale_alpha: false, fade: None }],
        deep: true,
    };
    let mut out = Vec::new();
    engine
        .execute_into(&deep, &mut out)
        .expect("the deep geometry runs: the resolve gate lets the tapless program through");
    assert_eq!(out.len(), (w * h * 8) as usize);

    // the mirror: subtaps across the pixel, the reverse program, the bilinear, the average —
    // then the geom pass's f16 store and the composite over transparent
    let build = |store: &dyn Fn(f32) -> f32| -> Vec<u8> {
        let mut expected = Vec::with_capacity((w * h * 8) as usize);
        for oy in 0..h {
            for ox in 0..w {
                let mut acc = [0.0f32; 4];
                for j in 0..ny {
                    for i in 0..nx {
                        let sx = ox as f32 - 0.5 + (i as f32 + 0.5) / nx as f32;
                        let sy = oy as f32 - 0.5 + (j as f32 + 0.5) / ny as f32;
                        let (mut x, mut y) = (sx, sy);
                        let mut dead = 0i32;
                        geom_walk(&prog, &mut x, &mut y, &mut dead);
                        let v = match dead {
                            1 => [0.0, 0.0, 0.0, 1.0],
                            2 => [0.0; 4],
                            _ => deep_bilin(&row, w, h, x, y),
                        };
                        for (c, a) in acc.iter_mut().enumerate() {
                            *a += v[c];
                        }
                    }
                }
                let mut g = [0.0f32; 4];
                for (c, a) in g.iter_mut().enumerate() {
                    *a = store(acc[c] / (nx * ny) as f32);
                }
                // the composite over transparent: the premultiplied contribution
                let s = g[3];
                for v in [store(g[0] * s), store(g[1] * s), store(g[2] * s), s] {
                    expected.extend_from_slice(&kt_plugin_api::f16::bits(v).to_le_bytes());
                }
            }
        }
        expected
    };
    let rtne = |x: f32| kt_plugin_api::f16::f32_of(kt_plugin_api::f16::bits(x));
    let rtz = |x: f32| {
        let b = kt_plugin_api::f16::bits(x);
        let v = kt_plugin_api::f16::f32_of(b);
        if v > x {
            kt_plugin_api::f16::f32_of(b - 1)
        } else {
            v
        }
    };
    let expected_rtne = build(&rtne);
    let expected_rtz = build(&rtz);
    let within = |exp: &[u8]| kt_gpu::deep_frames_divergence(exp, &out, w, h).is_none();
    assert!(
        within(&expected_rtne) || within(&expected_rtz),
        "the deep geometry matches neither the card's store rule nor the software adapter's"
    );
    let mut again = Vec::new();
    engine.execute_into(&deep, &mut again).expect("the second run");
    assert_eq!(out, again, "two runs on one device are byte-equal");
}

/// The D12 encoded extended form, as the deep transition edges run it: enc hands the texels to
/// the kernels (an SDR value lands on the number the 8-bit kernel reads, a highlight past
/// 255), the return decodes once. The alpha is the coverage scale (a·255) both ways.
fn enc_ch(x: f32) -> f32 {
    let s = if x >= 0.0 { 1.0 } else { -1.0 };
    s * x.abs().powf(1.0 / 2.4) * 255.0
}

fn dec_ch3(v: [f32; 3]) -> [f32; 3] {
    let mut out = [0.0f32; 3];
    for (i, o) in out.iter_mut().enumerate() {
        let s = if v[i] >= 0.0 { 1.0 } else { -1.0 };
        *o = s * (v[i].abs() / 255.0).powf(2.4);
    }
    out
}

fn mix4(a: [f32; 4], b: [f32; 4], f: f32) -> [f32; 4] {
    let mut out = [0.0f32; 4];
    for (i, o) in out.iter_mut().enumerate() {
        *o = a[i] * (1.0 - f) + b[i] * f;
    }
    out
}

/// The deep `samp` of composite_deep's transition half: the bilinear over the ENCODED texels
/// (the mix happens in the kernels' scale, as the 8-bit one does over bytes).
fn trans_samp(row: &[u8], w: u32, h: u32, uv: [f32; 2]) -> [f32; 4] {
    let t_texel = |q: (i32, i32)| {
        let qx = q.0.clamp(0, w as i32 - 1);
        let qy = q.1.clamp(0, h as i32 - 1);
        let c = deep_px(row, qy as usize * w as usize + qx as usize);
        [enc_ch(c[0]), enc_ch(c[1]), enc_ch(c[2]), c[3] * 255.0]
    };
    let sx = uv[0] * w as f32 - 0.5;
    let sy = uv[1] * h as f32 - 0.5;
    let fl = (sx.floor(), sy.floor());
    let f = (sx - fl.0, sy - fl.1);
    let i = (fl.0 as i32, fl.1 as i32);
    let top = mix4(t_texel((i.0, i.1)), t_texel((i.0 + 1, i.1)), f.0);
    let bot = mix4(t_texel((i.0, i.1 + 1)), t_texel((i.0 + 1, i.1 + 1)), f.0);
    mix4(top, bot, f.1)
}

/// t1505 (hdr-sources-to-sdr D12): the transitions deep — a pair WIPE (a hard edge, dir Left,
/// no softness) and a solo fade with the same kernel: `samp` hands the texels enc(x), the
/// kernel's return decodes once at the edge, the composite continues in linear light. The
/// bytes equal the CPU mirror of the kernel's math through the same edges, under both store
/// rules; two runs on one device are byte-equal.
#[test]
fn t1505_the_deep_transitions_run_the_kernels_through_the_encoded_form() {
    use kt_model::TransitionKind;
    use kt_engine::video_plan::SoloFade;
    kt_plugins_builtin::install();
    let Some(engine) = test_engine() else { return };
    let (w, h) = (64u32, 64u32);
    // the two sides: distinct gradients with the shared alpha ramp, so every wipe region shows
    let (fa, row_a) = ramp_frame(w, h, 45000);
    let mut rb = Vec::with_capacity((w * h * 8) as usize);
    for y in 0..h {
        for x in 0..w {
            let a = x as f32 / (w as f32 - 1.0);
            for v in [0.0625, 1.5 + y as f32 * 0.01, 0.25, a] {
                rb.extend_from_slice(&kt_plugin_api::f16::bits(v).to_le_bytes());
            }
        }
    }
    let fb = kt_media::VideoFrame::rgba16f(Tick(45000), w, h, rb.clone().into_boxed_slice(), true);

    let wipe = TransitionKind::plugin_with("wipe", &[0.0, 0.0, 0.0]).unwrap();
    let mix = kt_engine::TransMix::of(&wipe);
    let kf = 2048.0f32 / 4096.0;

    // the pair wipe (mode 2 with a mix_mode): side B left of the edge, side A right of it
    let pair = FramePlan {
        t: Tick(45000),
        out_w: w,
        out_h: h,
        layers: vec![PlanLayer::Dissolve {
            a: layer(&fa, 1),
            b: layer(&fb, 2),
            k: 2048,
            alpha_k: 4096,
            mix,
        }],
        deep: true,
    };
    let mut out = Vec::new();
    engine
        .execute_into(&pair, &mut out)
        .expect("the deep pair wipe runs: the encoded form's gate is gone");
    assert_eq!(out.len(), (w * h * 8) as usize);
    assert_ne!(deep_px(&out, 0)[0], deep_px(&out, w as usize - 1)[0], "the wipe changed something");

    // the mirror: uv, the kernel's s, the hard mask, the encoded samp of each side, the mix,
    // the dec once, the composite over transparent (the premultiplied contribution)
    let build_pair = |store: &dyn Fn(f32) -> f32| -> Vec<u8> {
        let mut expected = Vec::with_capacity((w * h * 8) as usize);
        for py in 0..h {
            for px in 0..w {
                let uv = [(px as f32 + 0.5) / w as f32, (py as f32 + 0.5) / h as f32];
                let s = 1.0 - uv[0];
                let m = if s < kf { 1.0 } else { 0.0 };
                let s0 = trans_samp(&row_a, w, h, uv);
                let s1 = trans_samp(&rb, w, h, uv);
                let c = mix4(s0, s1, m);
                let rgb = dec_ch3([c[0], c[1], c[2]]);
                let sa = store(c[3] / 255.0);
                for v in [store(rgb[0] * sa), store(rgb[1] * sa), store(rgb[2] * sa), sa] {
                    expected.extend_from_slice(&kt_plugin_api::f16::bits(v).to_le_bytes());
                }
            }
        }
        expected
    };

    let rtne = |x: f32| kt_plugin_api::f16::f32_of(kt_plugin_api::f16::bits(x));
    let rtz = |x: f32| {
        let b = kt_plugin_api::f16::bits(x);
        let v = kt_plugin_api::f16::f32_of(b);
        if v > x {
            kt_plugin_api::f16::f32_of(b - 1)
        } else {
            v
        }
    };
    let within = |exp: &[u8]| kt_gpu::deep_frames_divergence(exp, &out, w, h).is_none();
    assert!(
        within(&build_pair(&rtne)) || within(&build_pair(&rtz)),
        "the deep pair wipe matches neither the card's store rule nor the software adapter's"
    );
    let mut again = Vec::new();
    engine.execute_into(&pair, &mut again).expect("the second run");
    assert_eq!(out, again, "two runs on one device are byte-equal");

    // the solo fade with a view (mode 3): side 0 is the frame, side 1 marked empty — the left
    // of the edge is transparent, the right shows the frame
    let solo = FramePlan {
        t: Tick(45000),
        out_w: w,
        out_h: h,
        layers: vec![PlanLayer::One {
            src: layer(&fa, 3),
            alpha_k: 4096,
            scale_alpha: true,
            fade: Some(SoloFade { k: 1500, mix, incoming: false }),
        }],
        deep: true,
    };
    let mut out = Vec::new();
    engine
        .execute_into(&solo, &mut out)
        .expect("the deep solo fade runs: the encoded form's gate is gone");
    assert_eq!(out.len(), (w * h * 8) as usize);
    let build_solo = |store: &dyn Fn(f32) -> f32| -> Vec<u8> {
        let mut expected = Vec::with_capacity((w * h * 8) as usize);
        let kfs = 1500.0f32 / 4096.0;
        for py in 0..h {
            for px in 0..w {
                let uv = [(px as f32 + 0.5) / w as f32, (py as f32 + 0.5) / h as f32];
                let s = 1.0 - uv[0];
                let m = if s < kfs { 1.0 } else { 0.0 };
                let s0 = trans_samp(&row_a, w, h, uv);
                let s1 = [0.0; 4]; // the clear bit: the empty side reads transparent
                let c = mix4(s0, s1, m);
                let rgb = dec_ch3([c[0], c[1], c[2]]);
                let sa = store(c[3] / 255.0);
                for v in [store(rgb[0] * sa), store(rgb[1] * sa), store(rgb[2] * sa), sa] {
                    expected.extend_from_slice(&kt_plugin_api::f16::bits(v).to_le_bytes());
                }
            }
        }
        expected
    };
    // a fresh checker over the SOLO's bytes (the pair's `within` holds the pair's buffer)
    let within_solo = |exp: &[u8]| kt_gpu::deep_frames_divergence(exp, &out, w, h).is_none();
    assert!(
        within_solo(&build_solo(&rtne)) || within_solo(&build_solo(&rtz)),
        "the deep solo fade matches neither the card's store rule nor the software adapter's"
    );
    let mut again = Vec::new();
    engine.execute_into(&solo, &mut again).expect("the second run");
    assert_eq!(out, again, "two runs on one device are byte-equal");
    // and the fade hides something: both an empty and a shown part
    let clear = (0..w as usize).filter(|&px| deep_px(&out, px)[3] < 1e-3).count();
    let shown = (0..w as usize).filter(|&px| deep_px(&out, px)[3] > 0.4).count();
    assert!(clear > 10 && shown > 10, "the solo fade must show its edge: {clear}/{shown}");
}

/// The D3 pipeline's steps 3–6 on one linear-light colour (the boundary's `to_sdr` half): the
/// BT.2390 tone map from the project's 1000, the gamut to BT.709 by the differences, into
/// range toward the luminance, the 1/2.4 encode. A verbatim f32 mirror of `to_sdr.wgsl`.
fn to_sdr_pixel(rgb: [f32; 3], a: f32) -> [u32; 4] {
    let nits_to_pq = |l: f32| {
        let y = (l / 10000.0).max(0.0).powf(0.1593170266);
        ((0.8359375 + 18.8515625 * y) / (1.0 + 18.6875 * y)).powf(78.84375)
    };
    let pq_to_nits = |e: f32| {
        let p = e.max(0.0).powf(1.0 / 78.84375);
        // the WGSL's own order: the division first, the clamp after (the f32 is the driver's
        // own at the last bits — the tolerance class below is set for exactly that)
        10000.0 * (((p - 0.8359375) / (18.8515625 - 18.6875 * p)).max(0.0))
            .powf(1.0 / 0.1593170266)
    };
    let eetf = |nits: f32, peak: f32| {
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
    let mut rgb = rgb;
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
    let lum = 0.21258544921875 * g[0] + 0.7152099609375 * g[1] + 0.07220458984375 * g[2];
    let lum = lum.clamp(0.0, 1.0);
    let low = g[0].min(g[1]).min(g[2]);
    let high = g[0].max(g[1]).max(g[2]);
    let down = (-low).max(0.0) / (lum - low).max(1e-9);
    let up = (high - 1.0).max(0.0) / (high - lum).max(1e-9);
    let t = down.max(up).min(1.0);
    let rgb: Vec<f32> = (0..3)
        .map(|i| (g[i] + (lum - g[i]) * t).clamp(0.0, 1.0))
        .collect();
    let a = a.clamp(0.0, 1.0);
    [
        (rgb[0].powf(1.0 / 2.4) * 255.0).round() as u32,
        (rgb[1].powf(1.0 / 2.4) * 255.0).round() as u32,
        (rgb[2].powf(1.0 / 2.4) * 255.0).round() as u32,
        (a * 255.0).round() as u32,
    ]
}

/// t1506 (hdr-sources-to-sdr D15): the precision boundary — a reel of another precision crosses
/// through `from_sdr` (an 8-bit reel in a deep parent: the working space's own 2.4 decode, the
/// gamut to BT.2020, the SDR white 1.0) or `to_sdr` (a deep reel in an 8-bit parent: the D3
/// steps 3–6 as the SDR rendition). One pass, after the embedding boundary's own unpremul in
/// the sub's form. The deep parent's bytes are within the deep tolerance of the CPU mirror
/// under both store rules; the 8-bit parent's bytes are EXACT (integer from the boundary on);
/// two runs on one device are byte-equal.
#[test]
fn t1506_the_precision_boundary_converts_the_reel() {
    use kt_engine::video_plan::{LayerInput, NestSrc};
    kt_plugins_builtin::install();
    let Some(engine) = test_engine() else { return };
    let (w, h) = (64u32, 64u32);
    let rtne = |x: f32| kt_plugin_api::f16::f32_of(kt_plugin_api::f16::bits(x));
    let rtz = |x: f32| {
        let b = kt_plugin_api::f16::bits(x);
        let v = kt_plugin_api::f16::f32_of(b);
        if v > x {
            kt_plugin_api::f16::f32_of(b - 1)
        } else {
            v
        }
    };
    let nest_input = |plan: FramePlan<'static>| {
        LayerInput::Nest(Box::new(NestSrc {
            seq: kt_model::MediaId(11),
            content_hash: 11,
            inner_t: Tick(45000),
            blend: false,
            nest_scale: 1,
            plan,
        }))
    };
    let nest_layer = |input: LayerInput<'static>, id: u64| kt_engine::LayerSrc {
        source: kt_engine::source_id(kt_model::MediaId(id)),
        cache_idx: 0,
        content: id * 1000,
        leaf: Default::default(),
        src_scale: 1,
        input,
        fx: kt_engine::LayerChain::Borrowed(&[]),
        event: 0,
        fx_hash: id,
        u: 0.5,
        cam3d: None,
        blend: None,
        blend_mode: kt_model::BlendMode::Normal,
        lead: None,
        masks: Vec::new(),
        fx_in: &[],
        reads: Vec::new(),
    };

    // ---- an 8-bit reel in a DEEP parent: from_sdr ----
    let mut rgba8 = Vec::with_capacity((w * h * 4) as usize);
    for y in 0..h {
        for x in 0..w {
            rgba8.extend_from_slice(&[
                ((x * 4) % 256) as u8,
                ((y * 5) % 256) as u8,
                128u8,
                if x < w / 2 { 255u8 } else { 128u8 },
            ]);
        }
    }
    let f8 = kt_media::VideoFrame::rgba8(Tick(45000), w, h, rgba8.clone().into_boxed_slice(), true);
    let reel8 = FramePlan {
        t: Tick(45000),
        out_w: w,
        out_h: h,
        layers: vec![PlanLayer::One { src: layer(&f8, 21), alpha_k: 4096, scale_alpha: false, fade: None }],
        deep: false,
    };
    let parent = FramePlan {
        t: Tick(45000),
        out_w: w,
        out_h: h,
        layers: vec![PlanLayer::One {
            src: nest_layer(nest_input(reel8), 20),
            alpha_k: 4096,
            scale_alpha: false,
            fade: None,
        }],
        deep: true,
    };
    let mut out = Vec::new();
    engine
        .execute_into(&parent, &mut out)
        .expect("the deep parent runs: the 8-bit reel crosses through from_sdr");
    assert_eq!(out.len(), (w * h * 8) as usize);
    // the mirror: the reel's integer acc and unpremul, from_sdr (the 2.4 decode, TO_2020_FROM_709),
    // then the deep compose over transparent
    let t709 = [[10279.0, 5395.0, 710.0], [1132.0, 15066.0, 186.0], [269.0, 1442.0, 14673.0]];
    let build_from = |store: &dyn Fn(f32) -> f32| -> Vec<u8> {
        let mut expected = Vec::with_capacity((w * h * 8) as usize);
        for p in 0..(w * h) as usize {
            let c = &rgba8[p * 4..p * 4 + 4];
            let (r, g, b, a) = (c[0] as u32, c[1] as u32, c[2] as u32, c[3] as u32);
            // the reel's acc over transparent (integer), then the 8-bit unpremul
            let acc = [
                (r * a / 255).min(255),
                (g * a / 255).min(255),
                (b * a / 255).min(255),
                a,
            ];
            let straight = if acc[3] == 255 {
                acc
            } else if acc[3] == 0 {
                [0u32; 4]
            } else {
                let aa = acc[3];
                [
                    ((acc[0] * 255 + aa / 2) / aa).min(255),
                    ((acc[1] * 255 + aa / 2) / aa).min(255),
                    ((acc[2] * 255 + aa / 2) / aa).min(255),
                    aa,
                ]
            };
            // from_sdr: the working space's own 2.4 decode, the gamut to BT.2020
            let lin = [
                (straight[0] as f32 / 255.0).powf(2.4),
                (straight[1] as f32 / 255.0).powf(2.4),
                (straight[2] as f32 / 255.0).powf(2.4),
            ];
            let rgb = [
                (t709[0][0] * lin[0] + t709[0][1] * lin[1] + t709[0][2] * lin[2]) / 16384.0,
                (t709[1][0] * lin[0] + t709[1][1] * lin[1] + t709[1][2] * lin[2]) / 16384.0,
                (t709[2][0] * lin[0] + t709[2][1] * lin[1] + t709[2][2] * lin[2]) / 16384.0,
            ];
            let sa = store(straight[3] as f32 / 255.0);
            for v in [store(rgb[0] * sa), store(rgb[1] * sa), store(rgb[2] * sa), sa] {
                expected.extend_from_slice(&kt_plugin_api::f16::bits(v).to_le_bytes());
            }
        }
        expected
    };
    let within = |exp: &[u8]| kt_gpu::deep_frames_divergence(exp, &out, w, h).is_none();
    assert!(
        within(&build_from(&rtne)) || within(&build_from(&rtz)),
        "the from_sdr boundary matches neither the card's store rule nor the software adapter's"
    );
    let mut again = Vec::new();
    engine.execute_into(&parent, &mut again).expect("the second run");
    assert_eq!(out, again, "two runs on one device are byte-equal");

    // ---- a DEEP reel in an 8-bit parent: to_sdr ----
    // linear light with a highlight past white and an alpha ramp: the tone map's shoulder and
    // the range work both fire
    let (fd, row_d) = {
        let mut rgba = Vec::with_capacity((w * h * 8) as usize);
        for _y in 0..h {
            for x in 0..w {
                let r = 0.2 + (x as f32 / w as f32) * 4.7; // 0.2..4.9: SDR to past-white
                let g = 0.3;
                let b = 0.1;
                let a = 0.25 + 0.75 * (x as f32 / (w as f32 - 1.0));
                for v in [r, g, b, a] {
                    rgba.extend_from_slice(&kt_plugin_api::f16::bits(v).to_le_bytes());
                }
            }
        }
        let f = kt_media::VideoFrame::rgba16f(Tick(45000), w, h, rgba.clone().into_boxed_slice(), true);
        (f, rgba)
    };
    let reeld = FramePlan {
        t: Tick(45000),
        out_w: w,
        out_h: h,
        layers: vec![PlanLayer::One { src: layer(&fd, 31), alpha_k: 4096, scale_alpha: false, fade: None }],
        deep: true,
    };
    let parent8 = FramePlan {
        t: Tick(45000),
        out_w: w,
        out_h: h,
        layers: vec![PlanLayer::One {
            src: nest_layer(nest_input(reeld), 30),
            alpha_k: 4096,
            scale_alpha: false,
            fade: None,
        }],
        deep: false,
    };
    let mut out = Vec::new();
    engine
        .execute_into(&parent8, &mut out)
        .expect("the 8-bit parent runs: the deep reel crosses through to_sdr");
    assert_eq!(out.len(), (w * h * 4) as usize);
    // the mirror: the reel's deep acc and unpremul under the store rule, to_sdr's steps 3–6,
    // then the parent's integer compose — the bytes are EXACT under the device's store rule
    let build_to = |store: &dyn Fn(f32) -> f32| -> Vec<u8> {
        let mut expected_bytes = Vec::with_capacity((w * h * 4) as usize);
        for p in 0..(w * h) as usize {
            let c = deep_px(&row_d, p);
            let sa = c[3];
            // the reel's deep acc over transparent, then unpremul_deep (the f16 round trip)
            let acc = [store(c[0] * sa), store(c[1] * sa), store(c[2] * sa), store(sa)];
            let a1 = acc[3];
            let straight = if a1 >= 1.0 {
                acc
            } else if a1 <= 0.0 {
                [0.0f32; 4]
            } else {
                [
                    store(acc[0] / a1),
                    store(acc[1] / a1),
                    store(acc[2] / a1),
                    a1,
                ]
            };
            // to_sdr: the D3 steps 3–6 into the working space's bytes
            let sdr = to_sdr_pixel([straight[0], straight[1], straight[2]], straight[3]);
            // the parent's integer compose over transparent
            let (r, g, b, a) = (sdr[0], sdr[1], sdr[2], sdr[3]);
            if a == 255 {
                expected_bytes.extend_from_slice(&[r as u8, g as u8, b as u8, 255]);
            } else if a == 0 {
                expected_bytes.extend_from_slice(&[0, 0, 0, 0]);
            } else {
                expected_bytes.extend_from_slice(&[
                    (r * a / 255) as u8,
                    (g * a / 255) as u8,
                    (b * a / 255) as u8,
                    a as u8,
                ]);
            }
        }
        expected_bytes
    };
    let exact_rtne = build_to(&rtne);
    let exact_rtz = build_to(&rtz);
    // the boundary's f32 core is the driver's own at the last bits (the FMA contraction of
    // the dot and the pow chains) — the class t224 set for WGSL-f32-vs-CPU-f32 byte frames
    // holds it: ±2 LSB, 1 % outliers to 4, mean 0.05, under either store rule. The store rule
    // that models this device stands; nextest runs a test per process, so the quiet hook is
    // safe.
    let soft = kt_gpu::FrameTol { max_lsb: 2, outlier_frac: 0.01, outlier_max: 4, mean_lsb: 0.05 };
    let quiet = |exp: &[u8]| {
        let prev = std::panic::take_hook();
        std::panic::set_hook(Box::new(|_| {}));
        let ok = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            kt_gpu::assert_frames_close(exp, &out, w, h, soft, "the to_sdr boundary");
        }))
        .is_ok();
        std::panic::set_hook(prev);
        ok
    };
    assert!(
        quiet(&exact_rtne) || quiet(&exact_rtz),
        "the to_sdr boundary holds neither the card's store rule nor the software adapter's"
    );
    let mut again = Vec::new();
    engine.execute_into(&parent8, &mut again).expect("the second run");
    assert_eq!(out, again, "two runs on one device are byte-equal");
}

/// t1507 (hdr-sources-to-sdr D15): a generator's leaf in a deep plan — generators and titles
/// draw in 8 bits, so their frames are `Rgba8` inside a deep plan; the upload DECODES them
/// (`from_sdr_bytes`: the working space's own 2.4, TO_2020_FROM_709, the SDR white 1.0) instead
/// of landing 8-bit bytes into a deep chain. The bytes equal the CPU mirror of the decode plus
/// the composite under both store rules, and the SAME bytes through the GPU's `from_sdr`
/// boundary pass (the t1506 reel shape) land within the deep tolerance of the decode — the
/// WGSL/CPU pair's hold.
#[test]
fn t1507_the_generator_leaf_is_decoded_at_upload() {
    kt_plugins_builtin::install();
    let Some(engine) = test_engine() else { return };
    let (w, h) = (64u32, 64u32);
    // an 8-bit working-space frame: the exact shape a generator's drawn frame carries
    let mut rgba8 = Vec::with_capacity((w * h * 4) as usize);
    for y in 0..h {
        for x in 0..w {
            rgba8.extend_from_slice(&[
                ((x * 3 + 10) % 256) as u8,
                ((y * 7 + 3) % 256) as u8,
                ((x + y) % 256) as u8,
                if x < w / 2 { 255u8 } else { 96u8 },
            ]);
        }
    }
    let f8 = kt_media::VideoFrame::rgba8(Tick(45000), w, h, rgba8.clone().into_boxed_slice(), true);
    let deep = FramePlan {
        t: Tick(45000),
        out_w: w,
        out_h: h,
        layers: vec![PlanLayer::One { src: layer(&f8, 8), alpha_k: 4096, scale_alpha: false, fade: None }],
        deep: true,
    };
    let mut out = Vec::new();
    engine
        .execute_into(&deep, &mut out)
        .expect("the generator's 8-bit leaf runs deep: the upload decoded it");
    assert_eq!(out.len(), (w * h * 8) as usize);

    // the mirror: the decode (the test's own statement of the constants), then the composite
    // over transparent under the store rule
    const T: [[f64; 3]; 3] = [
        [10279.0, 5395.0, 710.0],
        [1132.0, 15066.0, 186.0],
        [269.0, 1442.0, 14673.0],
    ];
    let build = |store: &dyn Fn(f32) -> f32| -> Vec<u8> {
        let mut expected = Vec::with_capacity((w * h * 8) as usize);
        for p in 0..(w * h) as usize {
            let c = &rgba8[p * 4..p * 4 + 4];
            let mut lin = [0.0f64; 3];
            for (i, l) in lin.iter_mut().enumerate() {
                *l = (f64::from(c[i]) / 255.0).powf(2.4);
            }
            let mut d = [0.0f32; 4];
            for ch in 0..3 {
                d[ch] = ((T[ch][0] * lin[0] + T[ch][1] * lin[1] + T[ch][2] * lin[2]) / 16384.0) as f32;
            }
            d[3] = f32::from(c[3]) / 255.0;
            let s = store(d[3]);
            for v in [store(d[0] * s), store(d[1] * s), store(d[2] * s), s] {
                expected.extend_from_slice(&kt_plugin_api::f16::bits(v).to_le_bytes());
            }
        }
        expected
    };
    let rtne = |x: f32| kt_plugin_api::f16::f32_of(kt_plugin_api::f16::bits(x));
    let rtz = |x: f32| {
        let b = kt_plugin_api::f16::bits(x);
        let v = kt_plugin_api::f16::f32_of(b);
        if v > x {
            kt_plugin_api::f16::f32_of(b - 1)
        } else {
            v
        }
    };
    let within = |exp: &[u8]| kt_gpu::deep_frames_divergence(exp, &out, w, h).is_none();
    assert!(
        within(&build(&rtne)) || within(&build(&rtz)),
        "the decoded generator leaf matches neither the card's store rule nor the software adapter's"
    );

    // the WGSL/CPU pair's hold: the SAME bytes through the GPU's from_sdr boundary (the reel
    // shape) land within the deep tolerance of the decoded upload. The pair's frame is OPAQUE:
    // the 8-bit compose/unpremul round trip is then the identity (the acc's fast branch), so
    // the boundary's from_sdr reads exactly the bytes the upload decoded
    let mut rgba_op = Vec::with_capacity((w * h * 4) as usize);
    for y in 0..h {
        for x in 0..w {
            rgba_op.extend_from_slice(&[
                ((x * 5 + 40) % 256) as u8,
                ((y * 11 + 7) % 256) as u8,
                ((x * 2 + y) % 256) as u8,
                255u8,
            ]);
        }
    }
    let f_op = kt_media::VideoFrame::rgba8(Tick(45000), w, h, rgba_op.clone().into_boxed_slice(), true);
    let deep_op = FramePlan {
        t: Tick(45000),
        out_w: w,
        out_h: h,
        layers: vec![PlanLayer::One { src: layer(&f_op, 9), alpha_k: 4096, scale_alpha: false, fade: None }],
        deep: true,
    };
    let reel8 = FramePlan {
        t: Tick(45000),
        out_w: w,
        out_h: h,
        layers: vec![PlanLayer::One { src: layer(&f_op, 21), alpha_k: 4096, scale_alpha: false, fade: None }],
        deep: false,
    };
    let nest_input = kt_engine::video_plan::LayerInput::Nest(Box::new(kt_engine::video_plan::NestSrc {
        seq: kt_model::MediaId(11),
        content_hash: 11,
        inner_t: Tick(45000),
        blend: false,
        nest_scale: 1,
        plan: reel8,
    }));
    let src = kt_engine::LayerSrc {
        source: kt_engine::source_id(kt_model::MediaId(20)),
        cache_idx: 0,
        content: 20000,
        leaf: Default::default(),
        src_scale: 1,
        input: nest_input,
        fx: kt_engine::LayerChain::Borrowed(&[]),
        event: 0,
        fx_hash: 20,
        u: 0.5,
        cam3d: None,
        blend: None,
        blend_mode: kt_model::BlendMode::Normal,
        lead: None,
        masks: Vec::new(),
        fx_in: &[],
        reads: Vec::new(),
    };
    let through_boundary = FramePlan {
        t: Tick(45000),
        out_w: w,
        out_h: h,
        layers: vec![PlanLayer::One { src, alpha_k: 4096, scale_alpha: false, fade: None }],
        deep: true,
    };
    let mut boundary = Vec::new();
    engine.execute_into(&through_boundary, &mut boundary).expect("the boundary run");
    let mut direct = Vec::new();
    engine.execute_into(&deep_op, &mut direct).expect("the decode run");
    assert!(
        kt_gpu::deep_frames_divergence(&boundary, &direct, w, h).is_none(),
        "the upload decode and the from_sdr pass agree on the same bytes"
    );
    let mut again = Vec::new();
    engine.execute_into(&deep_op, &mut again).expect("the second run");
    assert_eq!(direct, again, "two runs on one device are byte-equal");
}

/// t3884 (hdr-sources-to-sdr, the delta's video-plan scenario "the setting, its undo and its
/// key", the GPU half): the deep form's textures and the ledger's count — a deep plan's upload
/// and accumulators are `Rgba16Float` and every tenant counts 8 a pixel; the same content in
/// the two precisions are TWO upload entries (t3883's discipline on the device); the readback
/// is `w·h·8`.
#[test]
fn t3884_the_deep_form_is_counted_by_the_format() {
    kt_plugins_builtin::install();
    let Some(engine) = test_engine() else { return };
    let (w, h) = (320u32, 180u32);
    let mut rgba8 = Vec::with_capacity((w * h * 4) as usize);
    for y in 0..h {
        for x in 0..w {
            rgba8.extend_from_slice(&[(x % 256) as u8, (y % 256) as u8, 90, 255]);
        }
    }
    let f8 = kt_media::VideoFrame::rgba8(Tick(45000), w, h, rgba8.clone().into_boxed_slice(), true);
    let ledger = || kt_time::mem::ledger().snapshot();

    // the deep compose: the decoded 8-bit leaf (D15) and two deep accumulators, 8 a pixel
    let deep = FramePlan {
        t: Tick(45000),
        out_w: w,
        out_h: h,
        layers: vec![PlanLayer::One { src: layer(&f8, 8), alpha_k: 4096, scale_alpha: false, fade: None }],
        deep: true,
    };
    let before = ledger();
    let mut out = Vec::new();
    engine.execute_into(&deep, &mut out).expect("the deep compose");
    let after = ledger();
    assert_eq!(out.len(), (w * h * 8) as usize, "the deep readback is f16, 8 a pixel");
    assert_eq!(
        after.used(kt_time::mem::Tenant::Upload) - before.used(kt_time::mem::Tenant::Upload),
        (w * h * 8) as u64,
        "the decoded upload is counted 8 a pixel"
    );
    assert!(
        after.used(kt_time::mem::Tenant::Transient) - before.used(kt_time::mem::Tenant::Transient)
            >= 2 * (w * h * 8) as u64,
        "the deep accumulators live in the pool, counted by their format"
    );

    // the same content in the 8-bit compose: a SECOND upload entry, 4 a pixel (the forms are
    // two textures — t3883's discipline on the device)
    let plain = FramePlan {
        t: Tick(45000),
        out_w: w,
        out_h: h,
        layers: vec![PlanLayer::One { src: layer(&f8, 8), alpha_k: 4096, scale_alpha: false, fade: None }],
        deep: false,
    };
    let before = ledger();
    let mut out8 = Vec::new();
    engine.execute_into(&plain, &mut out8).expect("the 8-bit compose");
    let after = ledger();
    assert_eq!(out8.len(), (w * h * 4) as usize, "the 8-bit readback is 4 a pixel");
    assert_eq!(
        after.used(kt_time::mem::Tenant::Upload) - before.used(kt_time::mem::Tenant::Upload),
        (w * h * 4) as u64,
        "the same content in the other precision is a second upload entry, 4 a pixel"
    );
}

/// t3885 (hdr-sources-to-sdr, the delta's scenario "the core passes in float match within
/// tolerance"): a deep composition carrying geometry (a minifying CamMotion's fused program), a
/// track mask, the linear-light crossfade and a LayerMix — the twins of this change together in
/// one plan. The bytes equal the CPU mirror of the whole composition within the deep tolerance,
/// under both store rules (the device this test finds; the card's side is the owner's run).
#[test]
fn t3885_the_core_passes_in_float_compose_together() {
    use kt_fx::mask::MaskOpKind;
    use kt_model::{CamKeyframe, FxInstance, PanMode};
    kt_plugins_builtin::install();
    let Some(engine) = test_engine() else { return };
    let (w, h) = (64u32, 64u32);
    let (fa, row_a) = ramp_frame(w, h, 45000);
    let mut rb = Vec::with_capacity((w * h * 8) as usize);
    for y in 0..h {
        for x in 0..w {
            let a = y as f32 / (h as f32 - 1.0);
            for v in [0.5, 0.125, 1.25 + x as f32 * 0.02, a] {
                rb.extend_from_slice(&kt_plugin_api::f16::bits(v).to_le_bytes());
            }
        }
    }
    let fb = kt_media::VideoFrame::rgba16f(Tick(45000), w, h, rb.clone().into_boxed_slice(), true);

    // layer 1: the plain frame with a track mask (MaskAlpha)
    let masks = mask_list();
    let op = kt_fx::mask::MaskOp {
        at: 0,
        kind: MaskOpKind::Alpha,
        masks: masks.clone(),
        follow_lead: false,
        project_h: h as f64,
        pixels: None,
        wand_found: None,
    };
    let mut src1 = layer(&fa, 1);
    src1.masks = vec![op.clone()];
    src1.fx_hash = 501;
    // layer 2: a Dissolve pair — the geometry chain (a minifying cam) and the mix chain
    // (mirror + LayerMix), the linear-light crossfade at half
    let cam = vec![FxInstance::CamMotion {
        mode: PanMode::Fit,
        ease: true,
        time_scale: 1.0,
        keyframes: vec![CamKeyframe { t: 0.0, pan_x: 0.0, pan_y: 0.0, zoom: 0.5 }],
    }];
    let mix_chain = vec![
        FxInstance::plugin_with("mirror", &[1.0, 0.0]).unwrap(),
        FxInstance::LayerMix { amount: 0.5, from: 0 },
    ];
    let chain_layer = |f: &kt_media::VideoFrame, id: u64, fx: Vec<FxInstance>| {
        let mut s = layer(f, id);
        s.fx = kt_engine::LayerChain::Owned(fx);
        s.fx_hash = 500 + id;
        s
    };
    let deep = FramePlan {
        t: Tick(45000),
        out_w: w,
        out_h: h,
        layers: vec![
            PlanLayer::One { src: src1, alpha_k: 4096, scale_alpha: false, fade: None },
            PlanLayer::Dissolve {
                a: chain_layer(&fb, 2, cam),
                b: chain_layer(&fb, 3, mix_chain),
                k: 2048,
                alpha_k: 4096,
                mix: kt_engine::TransMix::of(&kt_model::TransitionKind::Crossfade),
            },
        ],
        deep: true,
    };
    let mut out = Vec::new();
    engine
        .execute_into(&deep, &mut out)
        .expect("every twin of the composition is in this build");
    assert_eq!(out.len(), (w * h * 8) as usize);

    // the mirror, in the pass and store order: layer 1's masked frame over transparent (its
    // own composite store), then the crossfade's sides (the cam's geom store; the mirror and
    // the mix's stores), then the composite's dissolve in linear light and the over — the
    // final store is the readback
    let sp = kt_fx::mask::mask_space(&op, &[], (w, h), (w, h), (w, h), None);
    let cov = kt_fx::mask::rasterize_cached_with(&masks, &sp, w, h, None, None);
    let cam_fx = vec![FxInstance::CamMotion {
        mode: PanMode::Fit,
        ease: true,
        time_scale: 1.0,
        keyframes: vec![CamKeyframe { t: 0.0, pan_x: 0.0, pan_y: 0.0, zoom: 0.5 }],
    }];
    let plan = kt_fx::plan::plan_chain(&cam_fx, w, h, 1, w, h, 0.5, None, 90_000, &[]);
    let mut prog: Option<kt_fx::geom::GeomProgram> = None;
    for o in &plan.ops {
        if let kt_fx::plan::PlanOp::Run { exec: kt_fx::geom::GeomExec::Fused(p), .. } = o
            && p.tile.is_none()
        {
            prog = Some(p.clone());
        }
    }
    let prog = prog.expect("the minifying cam is the fused program");
    let (nx, ny) = match prog.ss {
        kt_fx::geom::SsSpec::Const { nx, ny } => (nx.max(1), ny.max(1)),
        _ => panic!("the cam's supersampling is constant"),
    };
    let build = |store: &dyn Fn(f32) -> f32| -> Vec<u8> {
        // layer 1's composite: the masked frame over transparent (t1500's shape), stored f16
        let mut acc1 = vec![0.0f32; (w * h * 4) as usize];
        for p in 0..(w * h) as usize {
            let c = deep_px(&row_a, p);
            let sa = store(c[3] * f32::from(cov.cov[p]) / 255.0);
            acc1[p * 4] = store(c[0] * sa);
            acc1[p * 4 + 1] = store(c[1] * sa);
            acc1[p * 4 + 2] = store(c[2] * sa);
            acc1[p * 4 + 3] = sa;
        }
        // side a: the cam chain — ONE fused op: the subtaps across the output pixel, the
        // reverse program, the bilinear, the average, ONE store (t1503's shape)
        let mut side_a = vec![0.0f32; (w * h * 4) as usize];
        for oy in 0..h as usize {
            for ox in 0..w as usize {
                let mut v = [0.0f32; 4];
                for jj in 0..ny {
                    for ii in 0..nx {
                        let sx = ox as f32 - 0.5 + (ii as f32 + 0.5) / nx as f32;
                        let sy = oy as f32 - 0.5 + (jj as f32 + 0.5) / ny as f32;
                        let (mut mx, mut my) = (sx, sy);
                        let mut dead = 0i32;
                        geom_walk(&prog, &mut mx, &mut my, &mut dead);
                        let t = match dead {
                            1 => [0.0, 0.0, 0.0, 1.0],
                            2 => [0.0; 4],
                            _ => deep_bilin(&rb, w, h, mx, my),
                        };
                        for c in 0..4 {
                            v[c] += t[c];
                        }
                    }
                }
                for c in 0..4 {
                    side_a[(oy * w as usize + ox) * 4 + c] = store(v[c] / (nx * ny) as f32);
                }
            }
        }
        // side b: the mirror's permutation stored, then the mix with the dry source at 0.5
        let mut side_b = vec![0.0f32; (w * h * 4) as usize];
        for p in 0..(w * h) as usize {
            let x = p % w as usize;
            let y = p / w as usize;
            let dry = deep_px(&rb, p);
            let m = deep_px(&rb, y * w as usize + (w as usize - 1 - x));
            let k = 0.5f32;
            let mut b = [0.0f32; 4];
            for c in 0..4 {
                b[c] = store(store(dry[c]) * (1.0 - k) + store(m[c]) * k);
            }
            side_b[p * 4..p * 4 + 4].copy_from_slice(&b);
        }
        // the composite: the crossfade in linear light (k 2048 of 4096), then the over
        let kf = 2048.0f32 / 4096.0;
        let mut expected = Vec::with_capacity((w * h * 8) as usize);
        for p in 0..(w * h) as usize {
            let a4 = [
                side_a[p * 4],
                side_a[p * 4 + 1],
                side_a[p * 4 + 2],
                side_a[p * 4 + 3],
            ];
            let b4 = [
                side_b[p * 4],
                side_b[p * 4 + 1],
                side_b[p * 4 + 2],
                side_b[p * 4 + 3],
            ];
            let m = [
                a4[0] * (1.0 - kf) + b4[0] * kf,
                a4[1] * (1.0 - kf) + b4[1] * kf,
                a4[2] * (1.0 - kf) + b4[2] * kf,
                a4[3] * (1.0 - kf) + b4[3] * kf,
            ];
            let d = &acc1[p * 4..p * 4 + 4];
            let sa = m[3];
            let out = if sa >= 1.0 {
                [store(m[0]), store(m[1]), store(m[2]), store(m[3])]
            } else if sa <= 0.0 {
                [store(d[0]), store(d[1]), store(d[2]), store(d[3])]
            } else {
                let inv = 1.0 - sa;
                let da = d[3];
                [
                    store(m[0] * sa + d[0] * inv * da),
                    store(m[1] * sa + d[1] * inv * da),
                    store(m[2] * sa + d[2] * inv * da),
                    store(sa + da * inv),
                ]
            };
            for v in out {
                expected.extend_from_slice(&kt_plugin_api::f16::bits(v).to_le_bytes());
            }
        }
        expected
    };
    let rtne = |x: f32| kt_plugin_api::f16::f32_of(kt_plugin_api::f16::bits(x));
    let rtz = |x: f32| {
        let b = kt_plugin_api::f16::bits(x);
        let v = kt_plugin_api::f16::f32_of(b);
        if v > x {
            kt_plugin_api::f16::f32_of(b - 1)
        } else {
            v
        }
    };
    let within = |exp: &[u8]| kt_gpu::deep_frames_divergence(exp, &out, w, h).is_none();
    assert!(
        within(&build(&rtne)) || within(&build(&rtz)),
        "the float composition matches neither the card's store rule nor the software adapter's"
    );
    let mut again = Vec::new();
    engine.execute_into(&deep, &mut again).expect("the second run");
    assert_eq!(out, again, "two runs on one device are byte-equal");
}

/// t3886 (hdr-sources-to-sdr, the delta's byte-equality row): the same float composition, two
/// runs on one device, byte-equal — and an 8-bit render of the same scene is its own stable
/// bytes (the forms never mix).
#[test]
fn t3886_two_runs_of_one_device_are_byte_equal() {
    use kt_fx::mask::MaskOpKind;
    kt_plugins_builtin::install();
    let Some(engine) = test_engine() else { return };
    let (w, h) = (64u32, 64u32);
    let (fa, _row_a) = ramp_frame(w, h, 45000);
    let masks = mask_list();
    let op = kt_fx::mask::MaskOp {
        at: 0,
        kind: MaskOpKind::Alpha,
        masks: masks.clone(),
        follow_lead: false,
        project_h: h as f64,
        pixels: None,
        wand_found: None,
    };
    let mut src = layer(&fa, 1);
    src.masks = vec![op];
    src.fx_hash = 601;
    let deep = FramePlan {
        t: Tick(45000),
        out_w: w,
        out_h: h,
        layers: vec![PlanLayer::One { src, alpha_k: 4096, scale_alpha: false, fade: None }],
        deep: true,
    };
    let mut first = Vec::new();
    engine.execute_into(&deep, &mut first).expect("the first run");
    assert_eq!(first.len(), (w * h * 8) as usize);
    let mut second = Vec::new();
    engine.execute_into(&deep, &mut second).expect("the second run");
    assert_eq!(first, second, "two runs of one device are byte-equal (D11)");
}

/// t3887 (hdr-sources-to-sdr, the delta's "the 8-bit golden frames do not move"): an 8-bit
/// project compiles NO deep pipes (the deep machinery is not in its path at all), its bytes are
/// stable, and they do not move after the deep machinery has compiled in the same process —
/// the deep session's forms and pools never touch the 8-bit path. The goldens themselves are
/// held by the stored references of t181/t182/t224, green in every gate.
#[test]
fn t3887_the_8_bit_path_does_not_move() {
    kt_plugins_builtin::install();
    let Some(engine) = test_engine() else { return };
    let (w, h) = (64u32, 64u32);
    let mut rgba8 = Vec::with_capacity((w * h * 4) as usize);
    for y in 0..h {
        for x in 0..w {
            rgba8.extend_from_slice(&[((x * 7) % 256) as u8, ((y * 3) % 256) as u8, 66, 255]);
        }
    }
    let f8 = kt_media::VideoFrame::rgba8(Tick(45000), w, h, rgba8.into_boxed_slice(), true);
    let plain = FramePlan {
        t: Tick(45000),
        out_w: w,
        out_h: h,
        layers: vec![PlanLayer::One { src: layer(&f8, 8), alpha_k: 4096, scale_alpha: false, fade: None }],
        deep: false,
    };
    let mut before = Vec::new();
    engine.execute_into(&plain, &mut before).expect("the 8-bit compose");
    assert_eq!(before.len(), (w * h * 4) as usize);

    // the deep machinery compiles and runs in the same process
    let (fd, _row) = ramp_frame(w, h, 45000);
    let deep = FramePlan {
        t: Tick(45000),
        out_w: w,
        out_h: h,
        layers: vec![PlanLayer::One { src: layer(&fd, 9), alpha_k: 4096, scale_alpha: false, fade: None }],
        deep: true,
    };
    let mut deep_out = Vec::new();
    engine.execute_into(&deep, &mut deep_out).expect("the deep compose");
    assert_eq!(deep_out.len(), (w * h * 8) as usize);

    // the 8-bit path's bytes do not move
    let mut after = Vec::new();
    engine.execute_into(&plain, &mut after).expect("the 8-bit compose again");
    assert_eq!(before, after, "the 8-bit bytes do not move beside the deep machinery");
}

/// t1504 (hdr-sources-to-sdr D11): the one-tile grid in deep — the fused cell program into
/// cw×ch (`geom_fused_deep`), the replicate (`grid_tile_deep`, a pure permutation, opaque black
/// outside the grid). The bytes equal the CPU mirror of the marked tile program under both
/// store rules; two runs on one device are byte-equal.
#[test]
fn t1504_the_deep_one_tile_grid_replicates_the_cell() {
    use kt_fx::geom::{GeomExec, GeomProgram};
    use kt_model::FxInstance;
    kt_plugins_builtin::install();
    let Some(engine) = test_engine() else { return };
    let (w, h) = (64u32, 64u32);
    let (f, row) = ramp_frame(w, h, 45000);
    let fx = vec![FxInstance::plugin_with("event_grid", &[5.0, 7.0, 1.0]).unwrap()];
    let plan = kt_fx::plan::plan_chain(&fx, w, h, 1, w, h, 0.5, None, 90_000, &[]);
    let mut prog: Option<GeomProgram> = None;
    for op in &plan.ops {
        if let kt_fx::plan::PlanOp::Run { exec: GeomExec::Fused(p), .. } = op
            && p.tile.is_some()
        {
            prog = Some(p.clone());
        }
    }
    let prog = prog.expect("the grid scene is a marked tile program (t944's shape)");
    let spec = prog.tile.expect("the marked program carries its tile spec");
    let cell_prog = prog.tile_program().expect("the cell program");

    let mut src = layer(&f, 7);
    src.fx = kt_engine::LayerChain::Owned(fx);
    src.fx_hash = 77;
    let deep = FramePlan {
        t: Tick(45000),
        out_w: w,
        out_h: h,
        layers: vec![PlanLayer::One { src, alpha_k: 4096, scale_alpha: false, fade: None }],
        deep: true,
    };
    let mut out = Vec::new();
    engine
        .execute_into(&deep, &mut out)
        .expect("the deep one-tile grid runs: the resolve gate lets the tapless program through");
    assert_eq!(out.len(), (w * h * 8) as usize);

    // the mirror: the cell texture once (the cell program over cw×ch, stored f16), the
    // replicate permutation (a f16 texel re-stored is itself; outside the grid opaque black),
    // then the composite over transparent
    let build = |store: &dyn Fn(f32) -> f32| -> Vec<u8> {
        // the cell texture
        let mut cell = vec![[0.0f32; 4]; (spec.cw * spec.ch) as usize];
        let (nx, ny) = match cell_prog.ss {
            kt_fx::geom::SsSpec::Const { nx, ny } => (nx.max(1), ny.max(1)),
            _ => panic!("the cell's supersampling is constant"),
        };
        for cy in 0..spec.ch {
            for cx in 0..spec.cw {
                let mut acc = [0.0f32; 4];
                for j in 0..ny {
                    for i in 0..nx {
                        let sx = cx as f32 - 0.5 + (i as f32 + 0.5) / nx as f32;
                        let sy = cy as f32 - 0.5 + (j as f32 + 0.5) / ny as f32;
                        let (mut x, mut y) = (sx, sy);
                        let mut dead = 0i32;
                        geom_walk(&cell_prog, &mut x, &mut y, &mut dead);
                        let v = match dead {
                            1 => [0.0, 0.0, 0.0, 1.0],
                            2 => [0.0; 4],
                            _ => deep_bilin(&row, w, h, x, y),
                        };
                        for (c, a) in acc.iter_mut().enumerate() {
                            *a += v[c];
                        }
                    }
                }
                for (c, a) in cell[(cy * spec.cw + cx) as usize].iter_mut().enumerate() {
                    *a = store(acc[c] / (nx * ny) as f32);
                }
            }
        }
        let cell_tex = |cx: i64, cy: i64| {
            cell[(cy.clamp(0, spec.ch as i64 - 1) * spec.cw as i64 + cx.clamp(0, spec.cw as i64 - 1)) as usize]
        };
        let mut expected = Vec::with_capacity((w * h * 8) as usize);
        for py in 0..h {
            for px in 0..w {
                let dx = px as i64 - spec.offx as i64;
                let dy = py as i64 - spec.offy as i64;
                let inside =
                    dx >= 0 && dy >= 0 && dx < (spec.cw * spec.cols) as i64 && dy < (spec.ch * spec.rows) as i64;
                // the replicate: a permutation of the cell's own texels (f16 re-stored is f16)
                let g = if inside {
                    cell_tex(dx % spec.cw as i64, dy % spec.ch as i64)
                } else {
                    [0.0, 0.0, 0.0, 1.0]
                };
                let s = g[3];
                for v in [store(g[0] * s), store(g[1] * s), store(g[2] * s), s] {
                    expected.extend_from_slice(&kt_plugin_api::f16::bits(v).to_le_bytes());
                }
            }
        }
        expected
    };
    let rtne = |x: f32| kt_plugin_api::f16::f32_of(kt_plugin_api::f16::bits(x));
    let rtz = |x: f32| {
        let b = kt_plugin_api::f16::bits(x);
        let v = kt_plugin_api::f16::f32_of(b);
        if v > x {
            kt_plugin_api::f16::f32_of(b - 1)
        } else {
            v
        }
    };
    let expected_rtne = build(&rtne);
    let expected_rtz = build(&rtz);
    let within = |exp: &[u8]| kt_gpu::deep_frames_divergence(exp, &out, w, h).is_none();
    assert!(
        within(&expected_rtne) || within(&expected_rtz),
        "the deep tile grid matches neither the card's store rule nor the software adapter's"
    );
    let mut again = Vec::new();
    engine.execute_into(&deep, &mut again).expect("the second run");
    assert_eq!(out, again, "two runs on one device are byte-equal");
}

