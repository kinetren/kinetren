//! The 16-bit path on the device (hdr-sources-to-sdr, D11): the deep pipes, the deep form's
//! dispatch, and the boundaries. The 8-bit tests stand beside this file untouched — their
//! bytes are the contract the deep form must not move.

use kt_engine::{FramePlan, LayerSrc, PlanLayer, VideoGpuExec};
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

/// t4946 (hdr-sources-to-sdr D11, the dispatch's scaffolding): the deep composite compiles on
/// this adapter — the float text and its unfilterable layout validate — and a deep plan is an
/// HONEST refusal naming its reason, never the deep bytes through an 8-bit pass. The refusal
/// narrows per pass as the twins land (the tasks' order); the 8-bit form above it is untouched.
#[test]
fn t4946_the_deep_pipes_compile_and_a_deep_plan_refuses_by_name() {
    kt_plugins_builtin::install();
    let Some(engine) = test_engine() else { return };
    assert!(
        engine.deep_pipes_compiled(),
        "the deep composite's text and layout compile on this adapter"
    );
    let a = frame(64, 64, 30);
    let b = frame(64, 64, 200);
    let layers = vec![PlanLayer::One { src: layer(&a, 1), alpha_k: 4096, scale_alpha: false, fade: None }];
    let deep = FramePlan { t: Tick(0), out_w: 64, out_h: 64, layers, deep: true };
    let mut out = Vec::new();
    let err = engine.execute_into(&deep, &mut out).expect_err("a deep plan has no runnable path yet");
    assert!(
        err.to_string().contains("deep"),
        "the refusal names its reason: {err}"
    );
    assert!(out.is_empty(), "no bytes for a refused plan");
    let _ = b;
}
