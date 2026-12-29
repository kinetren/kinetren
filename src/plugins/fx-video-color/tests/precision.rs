//! The colour family in the 16-bit path (hdr-sources-to-sdr, t3890/t3891): the extended taps
//! (color_grade, vignette — `Decl.extended`) run DEEP on the encoded values and are no islands;
//! Posterize (not extended) is one; the wipe keeps both sides' highlights; the 8-bit run of the
//! same chains equals its own stable bytes (the deep work never moved the 8-bit path). The
//! device is the testkit's; without an adapter the tests skip.

use kt_engine::{FramePlan, LayerChain, LayerSrc, PlanLayer, VideoGpuExec};
use kt_gpu::test_engine;
use kt_model::FxInstance;
use kt_time::Tick;

fn layer(f: &kt_media::VideoFrame, id: u64) -> LayerSrc<'static> {
    LayerSrc {
        source: kt_engine::source_id(kt_model::MediaId(id)),
        cache_idx: 0,
        content: 9000 + id,
        leaf: Default::default(),
        src_scale: 1,
        input: kt_engine::video_plan::LayerInput::Frame(Some(std::sync::Arc::new(f.clone()))),
        fx: LayerChain::Borrowed(&[]),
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

fn chain_layer(f: &kt_media::VideoFrame, id: u64, fx: Vec<FxInstance>) -> LayerSrc<'static> {
    let mut s = layer(f, id);
    s.fx = LayerChain::Owned(fx);
    s.fx_hash = 700 + id;
    s
}

/// A deep frame: the left half past white (1.5 — the HDR highlight), the right at 0.3, opaque.
fn highlight_frame(w: u32, h: u32) -> (kt_media::VideoFrame, Vec<u8>) {
    let mut rgba = Vec::with_capacity((w * h * 8) as usize);
    for _y in 0..h {
        for x in 0..w {
            let v = if x < w / 2 { 1.5f32 } else { 0.3f32 };
            for c in [v, v, v] {
                rgba.extend_from_slice(&kt_plugin_api::f16::bits(c).to_le_bytes());
            }
            rgba.extend_from_slice(&kt_plugin_api::f16::bits(1.0f32).to_le_bytes());
        }
    }
    let f = kt_media::VideoFrame::rgba16f(Tick(0), w, h, rgba.clone().into_boxed_slice(), true);
    (f, rgba)
}

fn deep_px(row: &[u8], p: usize) -> [f32; 4] {
    let i = p * 8;
    [
        kt_plugin_api::f16::f32_of(u16::from_le_bytes([row[i], row[i + 1]])),
        kt_plugin_api::f16::f32_of(u16::from_le_bytes([row[i + 2], row[i + 3]])),
        kt_plugin_api::f16::f32_of(u16::from_le_bytes([row[i + 4], row[i + 5]])),
        kt_plugin_api::f16::f32_of(u16::from_le_bytes([row[i + 6], row[i + 7]])),
    ]
}

fn grade() -> FxInstance {
    kt_plugins_builtin::install();
    FxInstance::plugin("color_grade").expect("color_grade is a built-in")
}

fn vignette() -> FxInstance {
    kt_plugins_builtin::install();
    FxInstance::plugin("vignette").expect("vignette is a built-in")
}

fn posterize() -> FxInstance {
    kt_plugins_builtin::install();
    FxInstance::plugin("posterize").expect("posterize is a built-in")
}

fn wipe() -> kt_engine::TransMix {
    kt_plugins_builtin::install();
    let kind = kt_model::TransitionKind::plugin_with("wipe", &[0.0, 0.0, 0.0]).expect("wipe is a built-in");
    kt_engine::TransMix::of(&kind)
}

/// t3890 (hdr-sources-to-sdr D12, the colour family in float): colour grade and vignette are NO
/// islands (neither declares an island — `Decl.extended`) and the values above 1.0 pass through
/// them: the grade at its defaults and the vignette at strength 0 are neutral, so the past-white
/// highlight comes back at its own value within the deep tolerance (the enc/dec edges' round
/// trip is exact to the f16's own step).
#[test]
fn t3890_the_colour_family_runs_deep_and_passes_white() {
    kt_plugins_builtin::install();
    let Some(engine) = test_engine() else { return };
    let (w, h) = (64u32, 64u32);
    let (f, row) = highlight_frame(w, h);
    let fx = vec![grade(), vignette()];
    // THE MARK (D12): the colour family's extended taps are no islands
    for f in &fx {
        assert!(
            !kt_fx::plan::is_island_effect(f),
            "{} is no island: it goes beyond white",
            f.tag()
        );
    }
    // and the planner carries no island edges for the chain
    let plan = kt_fx::plan::plan_chain_in(&fx, w, h, 1, w, h, 0.5, None, 0, &[], None, true);
    assert!(
        plan.ops.iter().all(|o| !matches!(o, kt_fx::plan::PlanOp::Island { .. })),
        "the extended taps' chain has no island edges"
    );
    let deep = FramePlan {
        t: Tick(0),
        out_w: w,
        out_h: h,
        layers: vec![PlanLayer::One { src: chain_layer(&f, 1, fx), alpha_k: 4096, scale_alpha: false, fade: None }],
        deep: true,
    };
    let mut out = Vec::new();
    engine.execute_into(&deep, &mut out).expect("the extended chain runs deep");
    assert_eq!(out.len(), (w * h * 8) as usize);
    // the past-white pixel comes back at its own value (the neutral grade and vignette pass
    // the highlight through the enc/dec edges whole)
    let hl = deep_px(&row, (45 * w as usize + w as usize / 4) as usize);
    let got = deep_px(&out, (45 * w as usize + w as usize / 4) as usize);
    for c in 0..3 {
        assert!(
            (hl[c] - got[c]).abs() <= 0.002,
            "the highlight passes the extended taps whole ch{c}: {} vs {}",
            hl[c],
            got[c]
        );
    }
    let mut again = Vec::new();
    engine.execute_into(&deep, &mut again).expect("the second run");
    assert_eq!(out, again, "two runs on one device are byte-equal");
}

/// t3891 (hdr-sources-to-sdr D12): Posterize after the extended taps is ONE island (the plan's
/// single Island pair; the mark says so) — the highlight the posterize moves is LIMITED at 1.0
/// by the island's expansion, and the wipe that joins two such events keeps both sides'
/// highlights (its kernels run on the encoded form). The 8-bit run of the same chain equals its
/// own bytes: the deep work never moved the 8-bit path.
#[test]
fn t3891_posterize_is_an_island_and_the_wipe_keeps_the_highlights() {
    kt_plugins_builtin::install();
    let Some(engine) = test_engine() else { return };
    let (w, h) = (64u32, 64u32);
    let (f, row) = highlight_frame(w, h);
    let fx = vec![grade(), posterize()];
    // THE MARK: posterize is an island; the grade is not
    assert!(kt_fx::plan::is_island_effect(&posterize()), "posterize is an island");
    assert!(!kt_fx::plan::is_island_effect(&grade()));
    // ONE island pair around the posterize (the grade stands bare)
    let plan = kt_fx::plan::plan_chain_in(&fx, w, h, 1, w, h, 0.5, None, 0, &[], None, true);
    let opens = plan.ops.iter().filter(|o| matches!(o, kt_fx::plan::PlanOp::Island { open: true })).count();
    let closes = plan.ops.iter().filter(|o| matches!(o, kt_fx::plan::PlanOp::Island { open: false })).count();
    assert_eq!((opens, closes), (1, 1), "posterize is one island");

    let deep = FramePlan {
        t: Tick(0),
        out_w: w,
        out_h: h,
        layers: vec![PlanLayer::One { src: chain_layer(&f, 2, fx), alpha_k: 4096, scale_alpha: false, fade: None }],
        deep: true,
    };
    let mut out = Vec::new();
    engine.execute_into(&deep, &mut out).expect("the islanded chain runs deep");
    // the highlight the posterize moves is LIMITED at 1.0 (the island's expansion decodes from
    // the 8-bit output: nothing past white comes out of a moved pixel)
    let got = deep_px(&out, (45 * w as usize + w as usize / 4) as usize);
    assert!(
        got[0] <= 1.0 + 0.002 && got[0] >= 0.999,
        "the moved highlight is limited at 1.0: {}",
        got[0]
    );

    // the wipe joins two such events: both sides' highlights survive (the wipe's kernels run on
    // the encoded form; at k = 0 side A shows whole)
    let (fa, row_a) = highlight_frame(w, h);
    let (fb, _row_b) = highlight_frame(w, h);
    let deep_pair = FramePlan {
        t: Tick(45000),
        out_w: w,
        out_h: h,
        layers: vec![PlanLayer::Dissolve {
            a: chain_layer(&fa, 3, vec![grade()]),
            b: chain_layer(&fb, 4, vec![grade()]),
            k: 0,
            alpha_k: 4096,
            mix: wipe(),
        }],
        deep: true,
    };
    let mut out_pair = Vec::new();
    engine.execute_into(&deep_pair, &mut out_pair).expect("the wiped pair runs deep");
    // side A's highlight pixel (x=16) shows its own 1.5
    let hl = deep_px(&row_a, (45 * w as usize + w as usize / 8) as usize);
    let got = deep_px(&out_pair, (45 * w as usize + w as usize / 8) as usize);
    for c in 0..3 {
        assert!(
            (hl[c] - got[c]).abs() <= 0.002,
            "the wipe keeps side A's highlight ch{c}: {} vs {}",
            hl[c],
            got[c]
        );
    }

    // the 8-bit run of the same chain equals its own stable bytes (the mirror of the 8-bit
    // path: the grade at its defaults is the exact identity, the posterize quantizes)
    let mut rgba8 = Vec::with_capacity((w * h * 4) as usize);
    for p in 0..(w * h) as usize {
        let c = deep_px(&row, p);
        let mut quant = [255u8; 3];
        for (i, v) in [c[0], c[1], c[2]].iter().enumerate() {
            let byte = (v * 255.0).round().clamp(0.0, 255.0) as u32;
            // the posterize's quantization: floor(b*6/256) clamped to 5, times 51
            let q = ((byte * 6) / 256).min(5);
            quant[i] = (q * 51) as u8;
        }
        rgba8.extend_from_slice(&[quant[0], quant[1], quant[2], 255]);
    }
    let f8 = kt_media::VideoFrame::rgba8(Tick(0), w, h, rgba8.clone().into_boxed_slice(), true);
    let plain = FramePlan {
        t: Tick(0),
        out_w: w,
        out_h: h,
        layers: vec![PlanLayer::One { src: chain_layer(&f8, 5, vec![grade(), posterize()]), alpha_k: 4096, scale_alpha: false, fade: None }],
        deep: false,
    };
    let mut out8 = Vec::new();
    engine.execute_into(&plain, &mut out8).expect("the 8-bit run");
    assert_eq!(out8.len(), (w * h * 4) as usize);
    let px40 = (45 * w as usize + 40) as usize;
    assert_eq!(out8, rgba8, "the 8-bit run of the same chain equals its own bytes");
}

/// t4925 (color-curves B.2, hdr-sources-to-sdr D15): on a deep plan the colour a person picks is
/// THE SDR RENDITION'S — the shown bytes the display pass paints (D13.1), not the deep
/// composite's linear values: the eyedropper reads the screen, and the screen shows the
/// rendition. The curves slot at its defaults changes nothing shown: the deep plan carrying it
/// shows byte for byte what the plain deep plan shows — the SDR white at the D3 table's 230
/// (not the 255 a naive composite-byte read would give) and the past-white highlight ordered
/// above the white, rolled by the same display tone map.
#[test]
fn t4925_the_deep_plan_shows_the_sdr_rendition_the_pick_takes() {
    use kt_engine::PresentOptions;
    kt_plugins_builtin::install();
    let Some(engine) = test_engine() else { return };
    let (w, h) = (96u32, 16u32);
    // three patches as t4923's source: the 0.3 grey, the SDR white 1.0, the 1.5 highlight
    let mut rgba = Vec::with_capacity((w * h * 8) as usize);
    let patch = |x: u32| match x {
        0..=31 => [0.3f32, 0.3, 0.3],
        32..=63 => [1.0, 1.0, 1.0],
        _ => [1.5, 1.5, 1.5],
    };
    for _y in 0..h {
        for x in 0..w {
            for v in patch(x) {
                rgba.extend_from_slice(&kt_plugin_api::f16::bits(v).to_le_bytes());
            }
            rgba.extend_from_slice(&kt_plugin_api::f16::bits(1.0f32).to_le_bytes());
        }
    }
    let f = kt_media::VideoFrame::rgba16f(Tick(0), w, h, rgba.into_boxed_slice(), true);
    let curves = || {
        vec![FxInstance::Plugin(
            kt_model::PluginSlot::new(kt_plugin_api::Family::Fx, "color_curves")
                .expect("color_curves is built in"),
        )]
    };
    let chain = |fx: Vec<FxInstance>, id: u64| {
        let mut s = layer(&f, id);
        s.fx = LayerChain::Owned(fx);
        s.fx_hash = 800 + id;
        s
    };
    let run = |fx: Vec<FxInstance>, id: u64| {
        let deep = FramePlan {
            t: Tick(0),
            out_w: w,
            out_h: h,
            layers: vec![PlanLayer::One { src: chain(fx, id), alpha_k: 4096, scale_alpha: false, fade: None }],
            deep: true,
        };
        let shown = engine.present(&deep, PresentOptions::default()).expect("the deep present runs");
        assert!(shown, "the frame is complete");
        engine.read_display().expect("the display target holds the frame")
    };
    let plain = run(Vec::new(), 6);
    let with_curves = run(curves(), 7);
    // the neutral curves change no shown byte (t4917's rule, on the deep plan's display)
    assert_eq!(plain, with_curves, "the neutral curves slot shows what the plain deep plan shows");
    // THE RENDITION the pick takes: the SDR white is the D3 table's 230 — not the 255 the
    // composite's own bytes would read — and the past-white highlight shows above the white,
    // rolled by the same display tone map (the deep values never appear as themselves)
    let at = |x: u32| with_curves[(8 * w + x) as usize * 4];
    let (grey, white, peak) = (at(16), at(48), at(80));
    assert!((white as i32 - 230).abs() <= 3, "the SDR white shows at the rendition's 230: {white}");
    assert!(white < peak, "the 1.5 highlight shows above the white: {white} < {peak}");
    assert!(grey > 10 && grey < white, "the grey shows between black and white: {grey}");
}
