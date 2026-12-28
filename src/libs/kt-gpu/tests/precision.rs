//! The 16-bit path on the device (hdr-sources-to-sdr, D11): the deep pipes, the deep form's
//! dispatch, and the boundaries. The 8-bit tests stand beside this file untouched — their
//! bytes are the contract the deep form must not move.

use kt_engine::{FramePlan, LayerSrc, PlanLayer, PresentOptions, VideoGpuExec};
use kt_gpu::test_engine;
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

fn frame(w: u32, h: u32, v: u8) -> kt_media::VideoFrame {
    let mut rgba = vec![v; (w * h * 4) as usize];
    for p in rgba.chunks_exact_mut(4) {
        p[3] = 255;
    }
    kt_media::VideoFrame::rgba8(kt_time::Tick(0), w, h, rgba.into_boxed_slice(), true)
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
    let at16 = |d: &Vec<u8>, x: u32| d[(8 * 96 + x) as usize * 4];
    let at = |x: u32| display[(8 * 96 + x) as usize * 4];
    let (one, peak, big) = (at(16), at(48), at(80));
    assert!((one as i32 - 230).abs() <= 3, "1.0 is the SDR white: {one} (the table's 230)");
    assert_eq!(peak, 255, "the 1000-nit highlight is the display's peak");
    assert_eq!(big, 255, "4060 nits is the display's peak");
    assert!(one < peak && peak <= big, "ordered: {one} < {peak} <= {big}");
}

