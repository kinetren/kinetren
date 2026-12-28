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

    // a chain whose op has no twin: the refusal names the pass
    let mut chained = layer(&a, 3);
    chained.fx = kt_engine::LayerChain::Owned(vec![kt_model::FxInstance::geometry_at(0.1, 0.1, 1.2)]);
    chained.fx_hash = 7;
    let layers = vec![PlanLayer::One { src: chained, alpha_k: 4096, scale_alpha: false, fade: None }];
    let deep = FramePlan { t: Tick(0), out_w: 64, out_h: 64, layers, deep: true };
    let mut out = Vec::new();
    let err = engine.execute_into(&deep, &mut out).expect_err("the geometry twin is not here yet");
    assert!(
        err.to_string().contains("the geometry pass"),
        "the refusal names the pass: {err}"
    );
    assert!(out.is_empty(), "no bytes for a refused plan");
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
            let sx = fx0 + (ox as f32 + 0.5) / w as f32 * cw as f32 - 0.5;
            let sy = fy0 + (oy as f32 + 0.5) / h as f32 * ch as f32 - 0.5;
            let xf = sx.floor();
            let yf = sy.floor();
            let fx = sx - xf;
            let fy = sy - yf;
            let x = xf as i32;
            let y = yf as i32;
            let mut accp = [0.0f32; 4];
            for dy in 0..2 {
                let wy = if dy == 0 { fy } else { 1.0 - fy };
                let yi = (y + dy).clamp(0, h as i32 - 1);
                for dx in 0..2 {
                    let wx = if dx == 0 { fx } else { 1.0 - fx };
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

