//! What the tests of other crates compose through (compute-kernels-render, D5): one engine per test
//! process, opened at the first guard. A test starts with `if no_gpu(install) { return; }`: without a
//! device it skips with a printout (`KT_REQUIRE_GPU=1` makes that a failure). An export takes engines
//! of its own (`backends`), the product's export engine.

use std::sync::atomic::AtomicBool;
use std::sync::{Arc, OnceLock};

use kt_cache::BurstCache;
use kt_cache::SourceId;
use kt_engine::export::{ExportError, ExportEvent, ExportOptions, ExportProgress, ExportStats, render_raw_video_range_with};
use kt_engine::video_plan::LayerInput;
use kt_fx::video::{Frame, VideoFxCtx};
use kt_model::FxInstance;
use kt_engine::{ExportBackends, FramePlan, LayerSrc, PlanLayer, TransMix, VideoGpuExec, VideoRenderer};
use kt_media::{MediaSource, Quality, VideoFrame};
use kt_model::{MediaId, Project};
use kt_time::Tick;

use crate::GpuFxEngine;

static ENGINE: OnceLock<Option<Arc<GpuFxEngine>>> = OnceLock::new();

/// Install the plugins (the engine assembles their shaders when it is built) and the compute door
/// (generators, Datamosh), and open the engine.
pub fn no_gpu<R>(install: impl FnOnce() -> R) -> bool {
    install();
    kt_plugin_api::compute::install(crate::compute::open);
    kt_engine::video::install_stream_front(front);
    ENGINE.get_or_init(crate::test_engine).is_none()
}

/// The slots in front of a stream stage run as in the product: on the compute host's device, their
/// output left there for the codec (stream-front-on-device); else on the test engine's sibling.
fn front() -> Option<Arc<dyn VideoGpuExec>> {
    static F: std::sync::OnceLock<Option<Arc<GpuFxEngine>>> = std::sync::OnceLock::new();
    F.get_or_init(|| {
        ENGINE.get().cloned().flatten()?;
        crate::front_on_compute().or_else(|| ENGINE.get().cloned().flatten().map(|e| e.sibling()))
    })
    .clone()
    .map(|e| e as _)
}

pub fn engine() -> Arc<GpuFxEngine> {
    ENGINE.get().and_then(Clone::clone).expect("a test that composes starts with `no_gpu`")
}

/// The engine a test's export composes on: the product's own door (`export_engine`) — no shadow device, the export's
/// role and frame state (found-defects 1199). A test that exports starts with `no_gpu`: without an adapter it skips
/// there; an adapter that is there and an engine that does not build is a failure.
fn export_engine() -> Arc<GpuFxEngine> {
    crate::export_engine().unwrap_or_else(|err| panic!("a test that exports starts with `no_gpu`: the export's engine did not open: {err}"))
}

/// An export's backends: an engine of its own, as the product's export opens it. Parallel tests would fill one
/// engine's readback ring.
pub fn backends() -> ExportBackends {
    ExportBackends { video_gpu: Some(export_engine() as Arc<dyn VideoGpuExec>), ..Default::default() }
}

/// `backends` with a device per frame worker, the path of a software adapter. The count is the test's: in the
/// program `export_engines` takes it from the cores and the memory.
pub fn backends_many(n: usize) -> ExportBackends {
    let more = (1..n).map(|_| export_engine() as Arc<dyn VideoGpuExec>);
    ExportBackends { video_gpu_more: more.collect(), ..backends() }
}

/// A composite on the shared engine and what it ran, read under the same hold: the engine is one
/// per test process, so a cost read after the composite may be another test's frame. Never through
/// the readback memo: a frame another test composed first would cost nothing.
pub fn compose_measured(
    video: &VideoRenderer,
    cache: &BurstCache,
    t: Tick,
    q: Quality,
) -> (Vec<u8>, bool, kt_fx::video::FrameCost) {
    let mut out = Vec::new();
    let (complete, cost) =
        engine().execute_measured(&video.frame_plan(cache, t, q), &mut out).expect("GPU execute");
    (out, complete, cost)
}

pub fn compose(video: &VideoRenderer, cache: &BurstCache, t: Tick, q: Quality) -> (Vec<u8>, bool) {
    let mut out = Vec::new();
    let complete = compose_into(video, cache, t, q, &mut out);
    (out, complete)
}

/// An incomplete frame has no bytes on the preview's path (no-partial-picture); the tests that read
/// what such a frame holds get the export's last-resort bytes, composed apart from the memo.
pub fn compose_into(video: &VideoRenderer, cache: &BurstCache, t: Tick, q: Quality, out: &mut Vec<u8>) -> bool {
    // one plan for both: building it again runs its stream stages again
    let plan = video.frame_plan(cache, t, q);
    if engine().execute_into(&plan, out).expect("GPU execute") {
        return true;
    }
    assert!(out.is_empty(), "the preview's path made an incomplete frame's bytes");
    let (complete, _) = engine().execute_measured(&plan, out).expect("GPU execute");
    complete
}

/// The export's video stream of the whole project.
pub fn render(
    project: &Project,
    sources: Vec<(MediaId, Box<dyn MediaSource>)>,
    quality: Quality,
    emit: impl FnMut(&[u8]) -> std::io::Result<()>,
) -> std::io::Result<ExportStats> {
    render_range(project, sources, quality, None, &Arc::new(AtomicBool::new(false)), |_| {}, emit)
}

pub fn render_range(
    project: &Project,
    sources: Vec<(MediaId, Box<dyn MediaSource>)>,
    quality: Quality,
    range: Option<(Tick, Tick)>,
    cancel: &Arc<AtomicBool>,
    progress: impl FnMut(u64),
    emit: impl FnMut(&[u8]) -> std::io::Result<()>,
) -> std::io::Result<ExportStats> {
    render_raw_video_range_with(project, sources, quality, range, &backends(), cancel, progress, emit)
}

/// The MP4 export on the testkit's export engine, reporting progress alone.
#[allow(clippy::too_many_arguments)]
pub fn export_with(
    project: &Project,
    audio: Vec<(MediaId, Box<dyn MediaSource>)>,
    video: Vec<(MediaId, Box<dyn MediaSource>)>,
    out: &str,
    range: Option<(Tick, Tick)>,
    opts: &ExportOptions,
    cancel: &Arc<AtomicBool>,
    pause: &Arc<AtomicBool>,
    progress: impl Fn(ExportProgress) + Send + Sync + 'static,
) -> Result<ExportStats, ExportError> {
    kt_engine::export_mp4_with_backends(project, audio, video, out, range, opts, &backends(), cancel, pause, move |e| {
        if let ExportEvent::Progress(p) = e {
            progress(p);
        }
    })
}

/// A transition of two frames of one size at progress `k` (0..4096), through the composite.
pub fn mix(dst: &mut Vec<u8>, a: &VideoFrame, b: &VideoFrame, k: u32, m: TransMix) {
    let side = |f: &VideoFrame, id: u64| LayerSrc {
        source: SourceId(id),
        cache_idx: 0,
        content: xxhash_rust::xxh3::xxh3_64(&f.rgba),
        leaf: Default::default(),
        src_scale: 1,
        input: LayerInput::Frame(Some(Arc::new(f.clone()))),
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
    };
    let layers = vec![PlanLayer::Dissolve { a: side(a, 1), b: side(b, 2), k, alpha_k: 4096, mix: m }];
    let plan = FramePlan { t: Tick(0), out_w: a.width, out_h: a.height, layers, deep: false };
    engine().execute_into(&plan, dst).expect("GPU execute");
}

/// A chain over one frame, through the composite.
pub fn chain(fx: &[FxInstance], frame: Frame, ctx: &VideoFxCtx) -> Frame {
    let plan = chain_plan(fx, frame, ctx);
    let mut rgba = Vec::new();
    engine().execute_into(&plan, &mut rgba).expect("GPU execute");
    let has_alpha = rgba.chunks_exact(4).any(|p| p[3] != 255);
    Frame { w: ctx.out_w, h: ctx.out_h, rgba, has_alpha }
}

/// A DEEP frame from f32 pixels (the tests of the 16-bit path): linear-light RGBA, the f16 bits of
/// the tests' own mirror (`kt_plugin_api::f16`).
pub fn deep_frame(w: u32, h: u32, px: impl Fn(u32, u32) -> [f32; 4]) -> VideoFrame {
    let mut rgba = Vec::with_capacity((w * h * 8) as usize);
    for y in 0..h {
        for x in 0..w {
            for v in px(x, y) {
                rgba.extend_from_slice(&kt_plugin_api::f16::bits(v).to_le_bytes());
            }
        }
    }
    VideoFrame::rgba16f(Tick(0), w, h, rgba.into_boxed_slice(), true)
}

/// A chain over one deep frame, through the composite (hdr-sources-to-sdr D11): the plan is DEEP,
/// the chain's own form comes back — the f16 bytes, 8 a pixel.
pub fn chain_deep(fx: &[FxInstance], frame: VideoFrame, ctx: &VideoFxCtx) -> Vec<u8> {
    let hash = xxhash_rust::xxh3::xxh3_64(format!("{fx:?}").as_bytes());
    let (w, h) = (frame.width, frame.height);
    let src = LayerSrc {
        source: SourceId(3),
        cache_idx: 0,
        content: xxhash_rust::xxh3::xxh3_64(&frame.rgba),
        leaf: Default::default(),
        src_scale: ctx.in_scale,
        input: LayerInput::Frame(Some(Arc::new(frame))),
        fx: kt_engine::LayerChain::Borrowed(fx),
        event: 0,
        fx_hash: hash,
        u: ctx.u,
        cam3d: ctx.cam3d,
        blend: None,
        blend_mode: kt_model::BlendMode::Normal,
        lead: ctx.lead,
        masks: Vec::new(),
        fx_in: &[],
        reads: Vec::new(),
    };
    let layers = vec![PlanLayer::One { src, alpha_k: 4096, scale_alpha: false, fade: None }];
    let plan = FramePlan { t: Tick(ctx.burst_index), out_w: ctx.out_w, out_h: ctx.out_h, layers, deep: true };
    let mut out = Vec::new();
    engine().execute_into(&plan, &mut out).expect("GPU execute");
    out
}

/// A chain GRAPH over one frame, through the composite (fx-graph-dag): `fx_in` aligned with `fx`.
pub fn graph(fx: &[FxInstance], fx_in: &[kt_model::SlotInputs], frame: Frame, ctx: &VideoFxCtx) -> Frame {
    let mut plan = chain_plan(fx, frame, ctx);
    if let PlanLayer::One { src, .. } = &mut plan.layers[0] {
        src.fx_in = fx_in;
        src.fx_hash = xxhash_rust::xxh3::xxh3_64(format!("{fx:?}|{fx_in:?}").as_bytes());
    }
    let mut rgba = Vec::new();
    engine().execute_into(&plan, &mut rgba).expect("GPU execute");
    let has_alpha = rgba.chunks_exact(4).any(|p| p[3] != 255);
    Frame { w: ctx.out_w, h: ctx.out_h, rgba, has_alpha }
}

/// Two layers of ONE frame stacked, each with its chain, the upper with a blend mode, both at full
/// level — the Merge law's reference (fx-graph-dag D5).
pub fn stack(lower: &[FxInstance], upper: &[FxInstance], mode: kt_model::BlendMode, frame: Frame, ctx: &VideoFxCtx) -> Frame {
    let copy = Frame { w: frame.w, h: frame.h, rgba: frame.rgba.clone(), has_alpha: frame.has_alpha };
    let mut a = chain_plan(lower, copy, ctx);
    let b = chain_plan(upper, frame, ctx);
    let PlanLayer::One { src: mut src_b, .. } = b.layers.into_iter().next().expect("one layer") else { unreachable!() };
    src_b.blend_mode = mode;
    src_b.source = SourceId(4);
    a.layers.push(PlanLayer::One { src: src_b, alpha_k: 4096, scale_alpha: false, fade: None });
    let mut rgba = Vec::new();
    engine().execute_into(&a, &mut rgba).expect("GPU execute");
    let has_alpha = rgba.chunks_exact(4).any(|p| p[3] != 255);
    Frame { w: ctx.out_w, h: ctx.out_h, rgba, has_alpha }
}

/// `chain` and what it ran, under one hold of the shared engine (see `compose_measured`).
pub fn chain_measured(fx: &[FxInstance], frame: Frame, ctx: &VideoFxCtx) -> (Frame, kt_fx::video::FrameCost) {
    let plan = chain_plan(fx, frame, ctx);
    let mut rgba = Vec::new();
    let (_, cost) = engine().execute_measured(&plan, &mut rgba).expect("GPU execute");
    let has_alpha = rgba.chunks_exact(4).any(|p| p[3] != 255);
    (Frame { w: ctx.out_w, h: ctx.out_h, rgba, has_alpha }, cost)
}

/// The one-layer plan of `chain`.
fn chain_plan<'a>(fx: &'a [FxInstance], frame: Frame, ctx: &VideoFxCtx) -> FramePlan<'a> {
    let hash = xxhash_rust::xxh3::xxh3_64(format!("{fx:?}").as_bytes());
    let content = xxhash_rust::xxh3::xxh3_64(&frame.rgba);
    let src = LayerSrc {
        source: SourceId(3),
        cache_idx: 0,
        content,
        leaf: Default::default(),
        src_scale: ctx.in_scale,
        input: LayerInput::Frame(Some(Arc::new(VideoFrame::rgba8(Tick(0), frame.w, frame.h, frame.rgba.into_boxed_slice(), frame.has_alpha)))),
        fx: kt_engine::LayerChain::Borrowed(fx),
        event: 0,
        fx_hash: hash,
        u: ctx.u,
        cam3d: ctx.cam3d,
        blend: None,
        blend_mode: kt_model::BlendMode::Normal,
        lead: ctx.lead,
        masks: Vec::new(),
        fx_in: &[],
        reads: Vec::new(),
    };
    let layers = vec![PlanLayer::One { src, alpha_k: 4096, scale_alpha: false, fade: None }];
    FramePlan { t: Tick(ctx.burst_index), out_w: ctx.out_w, out_h: ctx.out_h, layers, deep: false }
}

/// Two ordinary textures as an encoder's surface (export-into-surface): what a test draws into instead of
/// an imported one.
pub fn plain_surface(e: &GpuFxEngine, w: u32, h: u32) -> kt_engine::surface::Imported {
    Arc::new(e.with_device(|d, _| crate::surface::Surface::plain(d, w, h)))
}

/// The NV12 planes of a `plain_surface`, packed, waiting for the device.
pub fn read_surface(e: &GpuFxEngine, s: &kt_engine::surface::Imported) -> Vec<u8> {
    let s = s.downcast_ref::<crate::surface::Surface>().expect("a plain surface");
    e.with_device(|d, q| s.read(d, q))
}

/// How many surfaces live in this process.
pub fn surfaces_alive() -> usize {
    crate::surface::ALIVE.load(std::sync::atomic::Ordering::Relaxed)
}
