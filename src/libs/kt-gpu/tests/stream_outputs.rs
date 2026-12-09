//! fx-graph-outputs D14 step A: a stream stage's extra output, brought beside the layer's picture, stands in the
//! register a wire reads, on the device, before the chain's ops.

use std::sync::Arc;

use kt_cache::SourceId;
use kt_engine::video_plan::LayerInput;
use kt_engine::{FramePlan, LayerSrc, PlanLayer};
use kt_media::VideoFrame;
use kt_model::{BlendMode, FxIn, FxInstance, MergeMode, SlotInputs};
use kt_plugin_api::stream::{ExtraPic, StreamExtra};
use kt_time::Tick;

const W: u32 = 48;
const H: u32 = 27;

fn run(engine: &kt_gpu::GpuFxEngine, id: u64, fx: &[FxInstance], fx_in: &[SlotInputs], input: LayerInput<'_>) -> Vec<u8> {
    let src = LayerSrc {
        source: SourceId(id),
        cache_idx: 0,
        content: id,
        leaf: Default::default(),
        src_scale: 1,
        input,
        fx: kt_engine::LayerChain::Borrowed(fx),
        fx_hash: id,
        event: 0,
        u: 0.5,
        cam3d: None,
        blend: None,
        blend_mode: BlendMode::Normal,
        lead: None,
        masks: Vec::new(),
        fx_in,
        reads: Vec::new(),
    };
    let p = FramePlan { t: Tick(0), out_w: W, out_h: H, layers: vec![PlanLayer::One { src, alpha_k: 4096, scale_alpha: false, fade: None }] };
    let mut out = Vec::new();
    engine.execute_measured(&p, &mut out).expect("GPU execute");
    out
}

/// t4307o (fx-graph-outputs D14 step A): a Datamosh slot's extra output 1, brought by the layer as bytes, is what a
/// Merge reading `Out(0, 1)` at mix 1 shows, byte for byte; at mix 0 the frame is the layer's own picture; an output
/// the layer did not bring reads as transparent black (the Merge then shows the picture under it).
#[test]
fn t4307o_a_stream_stage_s_extra_output_stands_in_its_register() {
    kt_plugins_builtin::install();
    let Some(engine) = kt_gpu::test_engine() else { return };
    let picture: Vec<u8> = (0..W * H).flat_map(|i| [(i * 3) as u8, 90, 30, 255]).collect();
    let extra: Vec<u8> = (0..W * H).flat_map(|i| [128, 128 + (i % 7) as u8, 0, 255]).collect();
    let frame = || Arc::new(VideoFrame { pts: Tick(0), width: W, height: H, rgba: picture.clone().into_boxed_slice(), has_alpha: false });
    let mosh = FxInstance::plugin("datamosh").expect("datamosh");
    let merge = |mix: f64| FxInstance::Merge { mode: MergeMode::Blend(BlendMode::Normal), mix };
    let wired = [SlotInputs::default(), SlotInputs { main: FxIn::Slot(0), second: Some(FxIn::Out(0, 1)), ..Default::default() }];
    let with = |id: u64| {
        let e = StreamExtra { out: 1, w: W, h: H, key: 77, pic: ExtraPic::Bytes(Arc::new(extra.clone())) };
        let _ = id;
        LayerInput::Outputs(Box::new(LayerInput::Frame(Some(frame()))), Arc::new(vec![e]))
    };
    let shown = run(&engine, 1, &[mosh.clone(), merge(1.0)], &wired, with(1));
    assert!(shown == extra, "the Merge does not show the extra output");
    let line = run(&engine, 2, &[mosh.clone(), merge(0.0)], &wired, with(2));
    assert!(line == picture, "reading the extra output changed the layer's picture");
    let none = run(&engine, 3, &[mosh, merge(1.0)], &wired, LayerInput::Frame(Some(frame())));
    // transparent black over the picture at mix 1 shows the picture
    assert!(none == picture, "an output not brought is not transparent");
}
