//! Compiled pipelines belong to the device (pipeline-prewarm D3): every engine on one device shares
//! one `Compiled` — the layouts, every pipeline, which of them are warm, the geometry shapes and the
//! device's pipeline cache. Its warm worker (one thread, started when work arrives, gone when the
//! queue is empty) draws what a project reaches (D5) and compiles the geometry shapes frames met
//! (D4), so a frame never compiles.

use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex};

use crate::context::GpuInitError;
use crate::engine::{
    COMMON, DISPLAY, GEOM_UNIFORM_BYTES, PIPE_COUNT, SHADERS, assembled_composite, assembled_shaders, geom_specialized,
    deep_texture_entry, plugin_barriers, plugin_taps, texture_entry,
};
use crate::pool::{DEEP_FORMAT, DISPLAY_FORMAT, FORMAT, WORD_FORMAT};
use crate::warm::{Kit, Layout};

/// A frame drew or dispatched a pipeline that was never warmed: its code compiled inside the
/// frame on a driver that compiles at first use (t2120).
static COLD_DRAWS: AtomicU64 = AtomicU64::new(0);
/// A pipeline created on a frame's path (a compute job compiling a text no prewarm prepared).
static IN_FRAME: AtomicU64 = AtomicU64::new(0);

/// Draws and dispatches of a never-warmed pipeline inside frames, since the process started.
pub fn cold_draws() -> u64 {
    COLD_DRAWS.load(Ordering::Relaxed)
}

/// Pipelines created on a frame's path since the process started.
pub fn pipelines_in_frame() -> u64 {
    IN_FRAME.load(Ordering::Relaxed)
}

pub(crate) fn cold_draw() {
    COLD_DRAWS.fetch_add(1, Ordering::Relaxed);
}

pub(crate) fn in_frame() {
    IN_FRAME.fetch_add(1, Ordering::Relaxed);
}

/// A geometry shape's own pipeline (D4).
enum Shape {
    /// On the worker's queue: frames run the interpreter.
    Pending,
    /// Compiled and warm; `None` — the shape has no text of its own, or its compile failed.
    Ready(Option<wgpu::RenderPipeline>),
}

enum Job {
    Slots(Vec<usize>),
    Shape([u32; 4]),
    /// A point-wise run's shape: its stages' indices in `plugin_taps()` (fused-pointwise-runs).
    Run(Vec<u16>),
}

/// A point-wise run's shape on this device (fused-pointwise-runs): its pipeline, compiled and warmed
/// by the worker, and the trial that decides whether frames run it fused.
struct RunShape {
    id: u32,
    pipe: Shape,
    trial: Option<crate::runs::Trial>,
}

/// The run shapes by their stage indices, and their keys by id.
type RunTable = (HashMap<Vec<u16>, RunShape>, Vec<Vec<u16>>);

/// How a frame runs one piece of a point-wise run (`Compiled::run_use`). The frame's OUTPUT form is
/// a function of the shape's state alone (gpu-leftovers D2, found-defects 510): its own passes until
/// the verdict, then the verdict; a trial never changes what a frame shows.
pub(crate) enum RunUse {
    /// The stages' own passes.
    Own,
    /// The shape's generated pass.
    Fused(wgpu::RenderPipeline),
    /// The own passes give the frame, and the fused pass runs beside them into a scratch target,
    /// each timed for the shape `id`'s trial.
    Trial { pipe: wgpu::RenderPipeline, id: u32 },
    /// The trial split the shape: its two halves are asked in turn.
    Split,
}

/// Every device's run forms, by revision (gpu-leftovers D2): it moves whenever a shape's output form
/// changes anywhere in the process, and the memo keys carry it, so a composite kept in one form is
/// never served for a frame that now runs in the other.
static FORMS: AtomicU64 = AtomicU64::new(0);

/// The run forms' revision now.
pub fn forms_revision() -> u64 {
    FORMS.load(Ordering::Acquire)
}

fn forms_moved() {
    FORMS.fetch_add(1, Ordering::AcqRel);
}

#[derive(Default)]
struct Work {
    queue: VecDeque<Job>,
    running: bool,
}

#[derive(Default)]
struct Asked {
    core: bool,
    ids: HashSet<String>,
}

pub(crate) struct Compiled {
    pub device: Arc<wgpu::Device>,
    pub queue: Arc<wgpu::Queue>,
    pub layout: wgpu::BindGroupLayout,
    pub pipes: [wgpu::RenderPipeline; PIPE_COUNT],
    /// The own passes of the point-wise plugins, then the barrier plugins' passes (`plugin_barriers`).
    pub plugin_pipes: Vec<wgpu::RenderPipeline>,
    /// The plugin pipes that target `WORD_FORMAT`, by the same index.
    pub plugin_word: Vec<bool>,
    /// The declaration's table count per plugin pipe, by the same index (color-wheels D2): 0 — the
    /// pipe binds as before.
    pub plugin_tables: Vec<u8>,
    /// One bind group layout and pipeline layout per distinct table count among the pipes.
    pub table_layouts: Vec<(u8, wgpu::BindGroupLayout, wgpu::PipelineLayout)>,
    /// The 1×1 float stub a table entry binds while no table is there (the warm paths, the frames
    /// before the plan's first tables).
    pub table_stub: wgpu::TextureView,
    /// The id of the plugin each plugin pipe belongs to.
    plugin_owner: Vec<&'static str>,
    pub geom_layout: wgpu::BindGroupLayout,
    geom_pipe_layout: wgpu::PipelineLayout,
    pub geom_pipe: wgpu::RenderPipeline,
    pub display_pipe: wgpu::RenderPipeline,
    /// The planes' pipes of an encoder's surface, when an export first asks (export-into-surface D3).
    plane_pipes: std::sync::OnceLock<[wgpu::RenderPipeline; 2]>,
    cache: Option<crate::pipeline_cache::DiskCache>,
    kit: Kit,
    /// Warm flags by slot: the fixed pipes, the plugin pipes, `display`, `geom_fused`.
    warm: Vec<AtomicBool>,
    shapes: Mutex<HashMap<[u32; 4], Shape>>,
    /// Point-wise run shapes by their stage indices, and their keys by id (fused-pointwise-runs).
    runs: Mutex<RunTable>,
    /// The device has timestamps: a warm run shape is tried against its parts.
    timed: bool,
    work: Mutex<Work>,
    idle: Condvar,
    asked: Mutex<Asked>,
    /// Frames composing on this device now: the worker submits nothing while one is (D2b).
    frames: Mutex<usize>,
    frame_done: Condvar,
    /// The adapter, and whether the worker warms a shadow device first (D2b).
    info: wgpu::AdapterInfo,
    shadow: bool,
    /// A shadow device itself: compiled for the driver's cache, and no frame composes on it, so a run shape it
    /// compiles moves no run form. Kept with its pipelines (found-defects 1187), it compiles a shape while the frame
    /// that asked it still composes on the watched device; a move of the revision there left that frame out of the
    /// memo, and the next one was composed again (t2515 red on lavapipe).
    cache_only: bool,
    /// The device's role, as `holds` names it (gl-context-holder).
    role: &'static str,
    /// On GL, the gate every call of ours into this device passes first (gl-context-holder D4).
    gl_gate: Option<Mutex<()>>,
    /// A CPU adapter: every LLVM use passes the process's one gate (`llvm_gate`, found-defects 1187).
    llvm_gated: bool,
    /// The shadow device (D2b), opened at the warm worker's first job and kept as long as these pipelines: opened and
    /// dropped on every run of the worker, it was a device made, compiled for and destroyed on the shared screen again
    /// and again (found-defects 1187).
    shadow_dev: std::sync::OnceLock<Option<Box<Compiled>>>,
    /// The DEEP pipes (hdr-sources-to-sdr D11): compiled when a plan of the form is first
    /// asked — an 8-bit project compiles none. `None` — the device refused them (the reason is
    /// in the trace), and the executor's deep path says so.
    deep: std::sync::OnceLock<Option<DeepPipes>>,
    /// Taken in `drop` and declared LAST: the pipelines and the shadow drop inside the LLVM gate.
    drop_pass: Option<crate::llvm_gate::Pass>,
}

/// The compiled set of the deep form: its own bind group layout (`texture_2d<f32>`, read by
/// `textureLoad` alone) and the twins compiled so far, in the tasks' order — the composite
/// first, the rest as they land.
pub(crate) struct DeepPipes {
    /// Read by the executor's deep dispatch (D11: the bind group is built of this layout, the
    /// composite pass is drawn with this pipeline).
    pub layout: wgpu::BindGroupLayout,
    pub composite: wgpu::RenderPipeline,
    /// The deep display (D13.1): `to_sdr` — the BT.2390 tone map from the project's 1000, the
    /// gamut to BT.709, into range, the encode — beside the display's own scale and
    /// premultiplied write, into `Rgba8Unorm`. One text the display and the SDR-rendition
    /// reads reuse (D12's to_sdr half).
    pub display: wgpu::RenderPipeline,
    /// The chain passes' deep twins, by `Pipe` index: `Some` where the twin is in this build —
    /// the resolve gates refuse an op whose pipe is `None`. The texts are beside the 8-bit
    /// ones (`<name>_deep.wgsl`); the mixed-coverage passes (matte, the mix by coverage) bind
    /// their own layouts below — the coverage stays 8-bit uint (D15), the main deep layout
    /// binds f32.
    pub fixed: [Option<wgpu::RenderPipeline>; PIPE_COUNT],
    /// The deep passes whose T1 is the 8-bit uint coverage (D15): the mask and the matte (the
    /// matte's T1 is unused — the 8-bit dummy binds there). Their texts read the frame as f32
    /// and the coverage as uint, so neither the 8-bit nor the deep main layout serves them.
    pub layout_cov_a: wgpu::BindGroupLayout,
    /// The mask's deep twin (`mask_deep.wgsl`, layout_cov_a, target `DEEP_FORMAT`).
    pub mask: wgpu::RenderPipeline,
    /// The Merge matte's deep twin (`matte_deep.wgsl`, layout_cov_a, target `FORMAT`: the
    /// coverage is a uint texture in both forms, D15).
    pub matte: wgpu::RenderPipeline,
    /// The deep passes whose T2 is the 8-bit uint coverage (D15): the wet/dry mix by coverage
    /// (a MaskMix, a matte's mix). The dry and wet frames are the deep f32.
    pub layout_cov_b: wgpu::BindGroupLayout,
    /// The coverage mix's deep twin (`layer_mix_cov_deep.wgsl`, layout_cov_b, target
    /// `DEEP_FORMAT`).
    pub layer_mix_cov: wgpu::RenderPipeline,
    /// The deep geometry pass's layout (D11): the shared 1024-byte uniform, the input texture
    /// f32 — the 8-bit geom layout binds u32.
    pub layout_geom: wgpu::BindGroupLayout,
    /// The deep geometry interpreter (`geom_fused_deep.wgsl` with the warp arms pasted, target
    /// `DEEP_FORMAT`). No specialized shapes for the deep pass yet: the interpreter for every
    /// program — correct everywhere; specialize after measuring (render-speed-no-card).
    pub geom: wgpu::RenderPipeline,
    /// The precision boundary's input-side layout (D15): the uniform and the 8-BIT uint input
    /// (the sub-composite of an 8-bit reel), the deep stubs past it — the deep main layout
    /// binds f32 everywhere and cannot take the from_sdr pass's input.
    pub layout_sdr_in: wgpu::BindGroupLayout,
    /// The boundary's `from_sdr` (`from_sdr.wgsl`, layout_sdr_in, target `DEEP_FORMAT`): an
    /// 8-bit reel's sub-composite decoded into the deep form. The generator leaves' upload
    /// decode (D15) runs it too.
    pub from_sdr: wgpu::RenderPipeline,
    /// The boundary's `to_sdr` (`to_sdr.wgsl`, the deep main layout, target `FORMAT`): a deep
    /// reel's sub-composite handed over as the SDR rendition. The islands' open (D12) reuses
    /// it.
    pub to_sdr: wgpu::RenderPipeline,
    /// The islands' close layout (D12): the uniform, the deep input at T0, the island's 8-bit
    /// input and output as uint at T1/T2 — the close compares the codes.
    pub layout_island: wgpu::BindGroupLayout,
    /// The islands' close (`from_sdr_island.wgsl`, layout_island, target `DEEP_FORMAT`): the
    /// island's output expanded to linear, the island's own input returning whole where its
    /// kernel changed nothing.
    pub from_sdr_island: wgpu::RenderPipeline,
    /// The extended point-wise taps' DEEP own passes (D12), by the plugin tap index: `Some`
    /// where the tap declares `Decl.extended` — the tap's text verbatim on the encoded edges.
    /// `None` past it (the planner islands those; the resolve never dispatches one deep).
    pub deep_taps: Vec<Option<wgpu::RenderPipeline>>,
    /// THE EXTENDED BARRIERS' deep passes (color-curves B.1), by the plugin barrier index, then
    /// by the pass: `Some` where `BarrierKernel::deep_shaders` gives a text — the pass runs its
    /// own deep form on the encoded edges. `None` — the planner islands that op, the dispatch
    /// never sees it.
    pub deep_barriers: Vec<Vec<Option<wgpu::RenderPipeline>>>,
    /// The DEEP table layouts, by the declared count (color-wheels D2's deep form): the uniform
    /// and three f32 frame slots, then one float table entry per table at bindings 4…
    pub deep_table_layouts: Vec<(u8, wgpu::BindGroupLayout, wgpu::PipelineLayout)>,
    /// The 1×1 deep stub an unused slot binds (the warm paths), as `table_stub` is to tables.
    pub stub: wgpu::TextureView,
}

impl Drop for Compiled {
    fn drop(&mut self) {
        self.drop_pass = Some(crate::llvm_gate::pass(self.llvm_gated, self.role));
    }
}

/// Shadow devices opened since the process started (tests, t4552).
static SHADOW_OPENS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

/// Shadow devices opened since the process started (t4552).
#[doc(hidden)]
pub fn shadow_opens() -> usize {
    SHADOW_OPENS.load(Ordering::Acquire)
}

/// A frame composing on the device (`Compiled::frame`): the warm worker waits for it to end.
pub(crate) struct FrameGuard<'a>(&'a Compiled);

impl Drop for FrameGuard<'_> {
    fn drop(&mut self) {
        let mut n = self.0.frames.lock().unwrap_or_else(|e| e.into_inner());
        *n -= 1;
        if *n == 0 {
            self.0.frame_done.notify_all();
        }
    }
}

/// A pipeline's slot in the warm flags.
#[derive(Clone, Copy)]
pub(crate) enum Slot {
    Fixed(usize),
    Plugin(usize),
    Display,
    Geom,
}

/// The kept compiled pipelines (the editor's display device, D3). Only `new_kept` asks it: a
/// `wgpu::Device` compares by its id inside its instance, so a device of another instance (a test
/// opening its own) can equal one of ours, and an ordinary engine — an export's, the offline one, a
/// test's — compiles its own and lets them go with it.
static KEPT: Mutex<Vec<Arc<Compiled>>> = Mutex::new(Vec::new());

/// Shaders assembled for this registry: (name, WGSL, word target) of the fixed pipes then of the
/// plugin pipes, the fused pass's text, and the owners of the plugin pipes; a plugin pipe also
/// carries its declaration's table count (color-wheels D2) — the pipes that name a table read one
/// more float texture per table, at bindings 4, 5, ….
struct Sources {
    fixed: Vec<(String, String)>,
    plugins: Vec<(String, String, bool, &'static str, u8)>,
    fused: String,
}

fn sources() -> Sources {
    let (fused, plugin_srcs) = assembled_shaders();
    let composite = assembled_composite();
    let fixed = SHADERS
        .iter()
        .map(|(n, b)| (n.to_string(), if *n == "composite" { composite.clone() } else { b.to_string() }))
        .collect();
    let mut plugins: Vec<(String, String, bool, &'static str, u8)> = plugin_taps()
        .iter()
        .zip(&plugin_srcs)
        .map(|((id, _), body)| (format!("plugin {id}"), body.clone(), false, *id, 0))
        .collect();
    // the barrier plugins' passes follow, in `plugin_barriers` order (`barrier_pipe_base`)
    let reg = kt_plugin_api::installed();
    let tables = |id: &str| -> u8 {
        reg.as_ref()
            .and_then(|r| r.plugins().find(|p| &*p.manifest().id == id))
            .map_or(0, |p| p.manifest().decl.tables)
    };
    for (id, shaders, words) in plugin_barriers() {
        let t = tables(id);
        for (i, body) in shaders.iter().enumerate() {
            plugins.push((format!("barrier {id} {i}"), body.to_string(), words >> i & 1 == 1, id, t));
        }
    }
    Sources { fixed, plugins, fused }
}

impl Sources {
    /// What the disk tier's key takes from the shaders (D7): every text the engine compiles.
    fn hash(&self) -> u64 {
        let mut h = xxhash_rust::xxh3::Xxh3::new();
        h.update(COMMON.as_bytes());
        h.update(DISPLAY.as_bytes());
        h.update(self.fused.as_bytes());
        for (n, b) in &self.fixed {
            h.update(n.as_bytes());
            h.update(b.as_bytes());
        }
        for (n, b, w) in self.plugins.iter().map(|p| (&p.0, &p.1, p.2)) {
            h.update(n.as_bytes());
            h.update(b.as_bytes());
            h.update(&[w as u8]);
        }
        h.digest()
    }
}

/// The ordinary passes' bindings: the 128-byte uniform and three textures.
pub(crate) fn main_layout(device: &wgpu::Device) -> wgpu::BindGroupLayout {
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("kt-gpu layout"),
        entries: &[
            wgpu::BindGroupLayoutEntry {
                binding: 0,
                // The VERTEX stage also reads the uniform (vs3d Pan3d:
                // MVP/anchor): FRAGMENT-only made create_render_pipeline fail
                // on real hardware and refused the WHOLE engine (R.31 item 1)
                visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: true,
                    min_binding_size: wgpu::BufferSize::new(128),
                },
                count: None,
            },
            texture_entry(1),
            texture_entry(2),
            texture_entry(3),
        ],
    })
}

#[allow(clippy::too_many_arguments)]
fn render_pipe(
    role: &'static str,
    llvm_gated: bool,
    device: &wgpu::Device,
    layout: &wgpu::PipelineLayout,
    cache: Option<&wgpu::PipelineCache>,
    name: &str,
    text: String,
    format: wgpu::TextureFormat,
) -> wgpu::RenderPipeline {
    // one wgpu call holding the device: on GL the context lock, through the GLSL link
    let _llvm = crate::llvm_gate::pass(llvm_gated, role);
    let _hold = crate::holds::hold(role, "create pipeline");
    let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some(name),
        source: wgpu::ShaderSource::Wgsl(text.into()),
    });
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(name),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module: &module,
            entry_point: Some("vs"),
            compilation_options: Default::default(),
            buffers: &[],
        },
        fragment: Some(wgpu::FragmentState {
            module: &module,
            entry_point: Some("fs"),
            compilation_options: Default::default(),
            targets: &[Some(wgpu::ColorTargetState { format, blend: None, write_mask: wgpu::ColorWrites::ALL })],
        }),
        primitive: Default::default(),
        depth_stencil: None,
        multisample: Default::default(),
        multiview_mask: None,
        cache,
    })
}

/// The compiled pipelines of `device`: with `keep`, the kept ones of that device if an engine made
/// them before (a project opened again) and kept from now on; else new ones. `shadow` — a software
/// device whose frames a person watches: its worker warms a shadow device first (D2b).
pub(crate) fn for_device(
    device: &Arc<wgpu::Device>,
    queue: &Arc<wgpu::Queue>,
    info: &wgpu::AdapterInfo,
    keep: bool,
    shadow: bool,
    role: &'static str,
) -> Result<Arc<Compiled>, GpuInitError> {
    if !keep {
        return Ok(Arc::new(Compiled::compile(device, queue, info, shadow, false, role)?));
    }
    let mut kept = KEPT.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(c) = kept.iter().find(|c| *c.device == **device) {
        return Ok(c.clone());
    }
    let c = Arc::new(Compiled::compile(device, queue, info, shadow, false, role)?);
    kept.push(c.clone());
    Ok(c)
}

impl Compiled {
    fn compile(
        device: &Arc<wgpu::Device>,
        queue: &Arc<wgpu::Queue>,
        info: &wgpu::AdapterInfo,
        shadow: bool,
        cache_only: bool,
        role: &'static str,
    ) -> Result<Compiled, GpuInitError> {
        let _hold = crate::holds::within(role, "compile pipelines");
        // an engine built on a thread (the editor's, the offline one, a shadow) compiles on the device:
        // the exit waits for it (D10)
        let _busy = crate::exit::busy().ok_or_else(|| GpuInitError::Unsupported("the process is exiting".into()))?;
        let src = sources();
        // outside the gate: a frame waiting for it never stands behind a disk (found-defects 835)
        let cache = crate::pipeline_cache::DiskCache::open(device, info, "engine", src.hash());
        let pc = cache.as_ref().map(|c| c.get());
        // the whole set on a CPU adapter: no other LLVM use of the process beside it (found-defects 1187)
        let llvm_gated = crate::llvm_gate::gated(info.device_type);
        let _llvm = crate::llvm_gate::pass(llvm_gated, role);
        // Two scopes: a shader the backend's compiler rejects (FXC on D3D12: "not natively
        // addressable", windows-build) is an INTERNAL error, not a validation one. With only
        // the validation scope it escaped to the default handler, which panics — a crash on
        // Windows instead of a clean error. Popped in reverse order.
        let internal_scope = device.push_error_scope(wgpu::ErrorFilter::Internal);
        let err_scope = device.push_error_scope(wgpu::ErrorFilter::Validation);
        let layout = main_layout(device);
        let pipe_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("kt-gpu pipeline layout"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        // a build stops between two pipelines once the close is bounded (found-defects 962)
        let exiting = || GpuInitError::Unsupported("the process is exiting".into());
        let pipes: Vec<wgpu::RenderPipeline> = src
            .fixed
            .iter()
            .map(|(name, body)| (!crate::exit::exiting()).then(|| render_pipe(role, llvm_gated, device, &pipe_layout, pc, name, format!("{COMMON}\n{body}"), FORMAT)))
            .collect::<Option<_>>()
            .ok_or_else(exiting)?;
        // a pipe whose graph names a table reads one float texture per declared table (color-wheels
        // D2): its layout is the shared one plus those entries, one pipeline layout per count
        let mut table_layouts: Vec<(u8, wgpu::BindGroupLayout, wgpu::PipelineLayout)> = Vec::new();
        let mut table_layout = |count: u8| -> (wgpu::BindGroupLayout, wgpu::PipelineLayout) {
            if let Some((_, bgl, pl)) = table_layouts.iter().find(|(k, ..)| *k == count) {
                return (bgl.clone(), pl.clone());
            }
            let mut entries = vec![
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: true,
                        min_binding_size: wgpu::BufferSize::new(128),
                    },
                    count: None,
                },
                texture_entry(1),
                texture_entry(2),
                texture_entry(3),
            ];
            for k in 0..count {
                entries.push(wgpu::BindGroupLayoutEntry {
                    binding: 4 + u32::from(k),
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: false },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                });
            }
            let bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some(&format!("kt-gpu table {count} layout")),
                entries: &entries,
            });
            let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some(&format!("kt-gpu table {count} pipe layout")),
                bind_group_layouts: &[Some(&bgl)],
                immediate_size: 0,
            });
            table_layouts.push((count, bgl.clone(), pl.clone()));
            (bgl, pl)
        };
        let plugin_pipes: Vec<wgpu::RenderPipeline> = src
            .plugins
            .iter()
            .map(|(name, body, word, _, tables)| {
                (!crate::exit::exiting()).then(|| {
                    if *tables > 0 {
                        let (_, pl) = table_layout(*tables);
                        render_pipe(role, llvm_gated, device, &pl, pc, name, format!("{COMMON}\n{body}"), if *word { WORD_FORMAT } else { FORMAT })
                    } else {
                        render_pipe(role, llvm_gated, device, &pipe_layout, pc, name, format!("{COMMON}\n{body}"), if *word { WORD_FORMAT } else { FORMAT })
                    }
                })
            })
            .collect::<Option<_>>()
            .ok_or_else(exiting)?;
        let display_pipe = render_pipe(role, llvm_gated, device, &pipe_layout, pc, "display", format!("{COMMON}\n{DISPLAY}"), DISPLAY_FORMAT);
        // The merged geometry pass (R.44): the GEOM_UNIFORM_BYTES uniform does not fit into
        // the shared layout (128 B) — its own layout and pipe from the same arena buffer.
        let geom_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("kt-gpu geom layout"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: true,
                        min_binding_size: wgpu::BufferSize::new(GEOM_UNIFORM_BYTES as u64),
                    },
                    count: None,
                },
                texture_entry(1),
            ],
        });
        let geom_pipe_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("kt-gpu geom pipeline layout"),
            bind_group_layouts: &[Some(&geom_layout)],
            immediate_size: 0,
        });
        let geom_pipe = render_pipe(role, llvm_gated, device, &geom_pipe_layout, pc, "geom_fused", src.fused.clone(), FORMAT);
        let validation = pollster::block_on(err_scope.pop());
        let internal = pollster::block_on(internal_scope.pop());
        if let Some(e) = validation.or(internal) {
            return Err(GpuInitError::Pipeline(e.to_string()));
        }
        let pipes: [wgpu::RenderPipeline; PIPE_COUNT] =
            pipes.try_into().map_err(|_| GpuInitError::Pipeline("pipe count".into()))?;
        let kit = Kit::new(device, &layout, &geom_layout, role);
        let slots = PIPE_COUNT + plugin_pipes.len() + 2;
        Ok(Compiled {
            device: device.clone(),
            queue: queue.clone(),
            layout,
            pipes,
            plugin_word: src.plugins.iter().map(|p| p.2).collect(),
            plugin_owner: src.plugins.iter().map(|p| p.3).collect(),
            plugin_tables: src.plugins.iter().map(|p| p.4).collect(),
            table_layouts,
            table_stub: device.create_texture(&wgpu::TextureDescriptor {
                label: Some("kt-gpu table stub"),
                size: wgpu::Extent3d { width: 1, height: 1, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba32Float,
                usage: wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            }).create_view(&Default::default()),
            plugin_pipes,
            geom_layout,
            geom_pipe_layout,
            geom_pipe,
            display_pipe,
            plane_pipes: std::sync::OnceLock::new(),
            cache,
            kit,
            warm: (0..slots).map(|_| AtomicBool::new(false)).collect(),
            shapes: Mutex::new(HashMap::new()),
            runs: Mutex::default(),
            timed: device.features().contains(wgpu::Features::TIMESTAMP_QUERY),
            work: Mutex::default(),
            idle: Condvar::new(),
            asked: Mutex::default(),
            frames: Mutex::new(0),
            frame_done: Condvar::new(),
            info: info.clone(),
            shadow,
            cache_only,
            role,
            gl_gate: (info.backend == wgpu::Backend::Gl).then(|| Mutex::new(())),
            llvm_gated,
            shadow_dev: std::sync::OnceLock::new(),
            deep: std::sync::OnceLock::new(),
            drop_pass: None,
        })
    }

    /// The deep pipes of the device (hdr-sources-to-sdr D11): compiled on the first ask, an
    /// 8-bit project never asks. `None` — the device refused them (the reason lands in the
    /// trace), and the executor's deep path answers with it.
    pub(crate) fn deep_pipes(&self) -> Option<&DeepPipes> {
        self.deep
            .get_or_init(|| self.compile_deep())
            .as_ref()
    }

    fn compile_deep(&self) -> Option<DeepPipes> {
        let role = self.role;
        // the same two scopes as the 8-bit set: a text the backend's compiler rejects is an
        // internal error, not a validation one (windows-build)
        let internal_scope = self.device.push_error_scope(wgpu::ErrorFilter::Internal);
        let err_scope = self.device.push_error_scope(wgpu::ErrorFilter::Validation);
        let layout = self.device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("kt-gpu deep layout"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: true,
                        min_binding_size: wgpu::BufferSize::new(128),
                    },
                    count: None,
                },
                deep_texture_entry(1),
                deep_texture_entry(2),
                deep_texture_entry(3),
            ],
        });
        let pipe_layout = self.device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("kt-gpu deep pipeline layout"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        // the coverage's own layouts (D15): the coverage texture stays 8-bit uint beside the
        // deep f32 frame — one where it is read at T1 (the mask, the matte), one where it is
        // read at T2 (the wet/dry mix by coverage)
        let cov_layout_entries = |t2_uint: bool| -> Vec<wgpu::BindGroupLayoutEntry> {
            vec![
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: true,
                        min_binding_size: wgpu::BufferSize::new(128),
                    },
                    count: None,
                },
                deep_texture_entry(1),
                // the T2-cov shape: the wet frame stays f32 at T1, the coverage is the uint at T2
                if t2_uint { deep_texture_entry(2) } else { texture_entry(2) },
                if t2_uint { texture_entry(3) } else { deep_texture_entry(3) },
            ]
        };
        let layout_cov_a = self.device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("kt-gpu deep cov layout (T1)"),
            entries: &cov_layout_entries(false),
        });
        let layout_cov_b = self.device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("kt-gpu deep cov layout (T2)"),
            entries: &cov_layout_entries(true),
        });
        // the deep text is self-contained (its header carries the bindings of the f32 form);
        // the disk cache is the 8-bit set's — the deep pipes join its hash when their dispatch
        // lands (the next stage), compiled fresh until then
        let composite = render_pipe(
            role,
            self.llvm_gated,
            &self.device,
            &pipe_layout,
            None,
            "composite deep",
            crate::engine::assembled_composite_deep(),
            DEEP_FORMAT,
        );
        let display = render_pipe(
            role,
            self.llvm_gated,
            &self.device,
            &pipe_layout,
            None,
            "display deep",
            include_str!("shaders/display_deep.wgsl").to_string(),
            crate::pool::DISPLAY_FORMAT,
        );
        // the coverage passes' own pipeline layout (D15): the mask's twin reads the deep frame
        // and the uint coverage; its target is the deep form
        let cov_pipe_layout =
            self.device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("kt-gpu deep cov pipeline layout"),
                bind_group_layouts: &[Some(&layout_cov_a)],
                immediate_size: 0,
            });
        let mask = render_pipe(
            role,
            self.llvm_gated,
            &self.device,
            &cov_pipe_layout,
            None,
            "mask deep",
            include_str!("shaders/mask_deep.wgsl").to_string(),
            DEEP_FORMAT,
        );
        // the matte's twin reads the deep matte frame and writes the uint coverage (FORMAT,
        // as the 8-bit matte does); the mix-by-coverage twin sits on the T2 layout
        let matte = render_pipe(
            role,
            self.llvm_gated,
            &self.device,
            &cov_pipe_layout,
            None,
            "matte deep",
            include_str!("shaders/matte_deep.wgsl").to_string(),
            crate::pool::FORMAT,
        );
        let cov_pipe_layout_t2 =
            self.device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("kt-gpu deep cov pipeline layout (T2)"),
                bind_group_layouts: &[Some(&layout_cov_b)],
                immediate_size: 0,
            });
        let layer_mix_cov = render_pipe(
            role,
            self.llvm_gated,
            &self.device,
            &cov_pipe_layout_t2,
            None,
            "layer mix deep cov",
            include_str!("shaders/layer_mix_cov_deep.wgsl").to_string(),
            DEEP_FORMAT,
        );
        // the geometry's deep twin (D11): the shared 1024-byte uniform, the f32 input, the deep
        // target — the same program encoding (`encode_geom`) as the 8-bit pass
        let layout_geom = self.device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("kt-gpu deep geom layout"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: true,
                        min_binding_size: wgpu::BufferSize::new(GEOM_UNIFORM_BYTES as u64),
                    },
                    count: None,
                },
                deep_texture_entry(1),
            ],
        });
        let geom_pipe_layout = self.device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("kt-gpu deep geom pipeline layout"),
            bind_group_layouts: &[Some(&layout_geom)],
            immediate_size: 0,
        });
        let geom = render_pipe(
            role,
            self.llvm_gated,
            &self.device,
            &geom_pipe_layout,
            None,
            "geom deep",
            crate::engine::assembled_geom_deep(),
            DEEP_FORMAT,
        );
        // the precision boundary's passes (D15): from_sdr reads the 8-bit sub-composite (its
        // own layout: the input uint), to_sdr reads the deep one over the main layout
        let layout_sdr_in =
            self.device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("kt-gpu deep sdr-in layout"),
                entries: &[
                    wgpu::BindGroupLayoutEntry {
                        binding: 0,
                        visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                        ty: wgpu::BindingType::Buffer {
                            ty: wgpu::BufferBindingType::Uniform,
                            has_dynamic_offset: true,
                            min_binding_size: wgpu::BufferSize::new(128),
                        },
                        count: None,
                    },
                    texture_entry(1),
                    deep_texture_entry(2),
                    deep_texture_entry(3),
                ],
            });
        let sdr_in_pipe_layout =
            self.device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("kt-gpu deep sdr-in pipeline layout"),
                bind_group_layouts: &[Some(&layout_sdr_in)],
                immediate_size: 0,
            });
        let from_sdr = render_pipe(
            role,
            self.llvm_gated,
            &self.device,
            &sdr_in_pipe_layout,
            None,
            "from sdr",
            include_str!("shaders/from_sdr.wgsl").to_string(),
            DEEP_FORMAT,
        );
        let to_sdr = render_pipe(
            role,
            self.llvm_gated,
            &self.device,
            &pipe_layout,
            None,
            "to sdr",
            include_str!("shaders/to_sdr.wgsl").to_string(),
            crate::pool::FORMAT,
        );
        // the islands' close (D12): the deep input beside the island's 8-bit input and output —
        // the close compares the codes and gives the input's linear value back where nothing
        // moved
        let layout_island =
            self.device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("kt-gpu deep island layout"),
                entries: &[
                    wgpu::BindGroupLayoutEntry {
                        binding: 0,
                        visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                        ty: wgpu::BindingType::Buffer {
                            ty: wgpu::BufferBindingType::Uniform,
                            has_dynamic_offset: true,
                            min_binding_size: wgpu::BufferSize::new(128),
                        },
                        count: None,
                    },
                    deep_texture_entry(1),
                    texture_entry(2),
                    texture_entry(3),
                ],
            });
        let island_pipe_layout =
            self.device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("kt-gpu deep island pipeline layout"),
                bind_group_layouts: &[Some(&layout_island)],
                immediate_size: 0,
            });
        let from_sdr_island = render_pipe(
            role,
            self.llvm_gated,
            &self.device,
            &island_pipe_layout,
            None,
            "from sdr island",
            include_str!("shaders/from_sdr_island.wgsl").to_string(),
            DEEP_FORMAT,
        );
        // the extended point-wise taps' deep own passes (D12): the tap's text verbatim on the
        // encoded edges, the deep main layout, the deep target — compiled here with the rest of
        // the set (a frame never compiles)
        let taps = crate::engine::plugin_taps();
        let reg = kt_plugin_api::installed();
        let mut deep_taps: Vec<Option<wgpu::RenderPipeline>> = Vec::with_capacity(taps.len());
        for (id, wgsl) in &taps {
            let ext = reg
                .as_ref()
                .and_then(|r| r.plugins().find(|p| &*p.manifest().id == *id))
                .map_or(false, |p| p.manifest().decl.extended);
            deep_taps.push(ext.then(|| {
                render_pipe(
                    role,
                    self.llvm_gated,
                    &self.device,
                    &pipe_layout,
                    None,
                    "deep tap",
                    crate::engine::deep_tap_text(id, wgsl),
                    DEEP_FORMAT,
                )
            }));
        }
        // THE EXTENDED BARRIERS' deep passes (color-curves B.1): the plugin's own texts, one per
        // pass that gives one, on the deep table layout of the declaration's count — a table pipe
        // of the deep form binds its float tables beside the f32 frame. A pass without its deep
        // text stays `None`: the planner islands that op (kt-fx plan), the dispatch never sees it.
        let mut deep_table_layouts: Vec<(u8, wgpu::BindGroupLayout, wgpu::PipelineLayout)> = Vec::new();
        let mut deep_table_layout = |count: u8| -> (wgpu::BindGroupLayout, wgpu::PipelineLayout) {
            if let Some((_, bgl, pl)) = deep_table_layouts.iter().find(|(k, ..)| *k == count) {
                return (bgl.clone(), pl.clone());
            }
            let mut entries = vec![
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: true,
                        min_binding_size: wgpu::BufferSize::new(128),
                    },
                    count: None,
                },
                deep_texture_entry(1),
                deep_texture_entry(2),
                deep_texture_entry(3),
            ];
            for k in 0..count {
                entries.push(wgpu::BindGroupLayoutEntry {
                    binding: 4 + u32::from(k),
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: false },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                });
            }
            let bgl = self.device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some(&format!("kt-gpu deep table {count} layout")),
                entries: &entries,
            });
            let pl = self.device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some(&format!("kt-gpu deep table {count} pipe layout")),
                bind_group_layouts: &[Some(&bgl)],
                immediate_size: 0,
            });
            deep_table_layouts.push((count, bgl.clone(), pl.clone()));
            (bgl, pl)
        };
        let barriers = crate::engine::plugin_barriers();
        let mut deep_barriers: Vec<Vec<Option<wgpu::RenderPipeline>>> = Vec::with_capacity(barriers.len());
        for (id, shaders, _) in &barriers {
            let some = reg.as_ref().and_then(|r| r.plugins().find(|p| &*p.manifest().id == *id));
            let ext = some.map_or(false, |p| p.manifest().decl.extended);
            let tables = some.map_or(0, |p| p.manifest().decl.tables);
            let texts: &[&str] = some.and_then(|p| p.barrier()).map_or(&[], |b| b.deep_shaders());
            let mut pipes = Vec::with_capacity(shaders.len());
            for (i, _) in shaders.iter().enumerate() {
                pipes.push(ext.then(|| texts.get(i)).flatten().map(|text| {
                    let pl = if tables > 0 { deep_table_layout(tables).1 } else { pipe_layout.clone() };
                    render_pipe(
                        role,
                        self.llvm_gated,
                        &self.device,
                        &pl,
                        None,
                        "deep barrier",
                        (*text).to_string(),
                        DEEP_FORMAT,
                    )
                }));
            }
            deep_barriers.push(pipes);
        }
        // the scopes pop as the 8-bit build's: any device error of the three creations refuses
        // the set, and the executor's deep path answers with it
        // reverse order of the pushes
        let validation = pollster::block_on(err_scope.pop());
        let internal = pollster::block_on(internal_scope.pop());
        let _llvm = self.llvm();
        if internal.is_some() || validation.is_some() {
            let why = internal.or(validation).map(|e| e.to_string()).unwrap_or_default();
            kt_time::trace::ev(kt_time::trace::Ev::GpuStart)
                .aux(1)
                .b(why.len() as u64)
                .emit();
            eprintln!("kt-gpu: the deep pipes refused: {why}");
            return None;
        }
        // the chain twins, by pipe: the texts beside the 8-bit ones; a missing entry is the
        // resolve gates' refusal, never a missing pipeline at draw time
        let deep_texts: [(usize, &str); 6] = [
            (0, include_str!("shaders/resample_deep.wgsl")),
            (1, include_str!("shaders/mirror_deep.wgsl")),
            (3, include_str!("shaders/layer_mix_deep.wgsl")),
            (4, include_str!("shaders/unpremul_deep.wgsl")),
            (5, include_str!("shaders/premul_deep.wgsl")),
            (6, include_str!("shaders/grid_tile_deep.wgsl")),
        ];
        let mut fixed: [Option<wgpu::RenderPipeline>; PIPE_COUNT] = Default::default();
        for (i, text) in deep_texts {
            fixed[i] = Some(render_pipe(
                role,
                self.llvm_gated,
                &self.device,
                &pipe_layout,
                None,
                "deep chain pipe",
                text.to_string(),
                DEEP_FORMAT,
            ));
        }
        let stub = crate::pool::create_tex_as(&self.device, 1, 1, DEEP_FORMAT, "kt-gpu deep stub");
        Some(DeepPipes {
            layout,
            composite,
            display,
            fixed,
            layout_cov_a,
            mask,
            matte,
            layout_cov_b,
            layer_mix_cov,
            layout_geom,
            geom,
            layout_sdr_in,
            from_sdr,
            to_sdr,
            layout_island,
            from_sdr_island,
            deep_taps,
            deep_barriers,
            deep_table_layouts,
            stub: stub.view,
        })
    }

    /// On GL, pass the device's gate (gl-context-holder D4): wgpu-hal takes the adapter's ONE context

    /// On GL, pass the device's gate (gl-context-holder D4): wgpu-hal takes the adapter's ONE context
    /// lock in every call and panics after six seconds without it, on whichever thread waits. Our
    /// threads on this device (a frame, the warm worker, the bench) queue here, with no timeout, so a
    /// call of ours stalled under the lock — a 10 s variant compile on an empty Mesa cache, a disk
    /// stall — makes the others wait instead of killing them. Elsewhere `None`: no lock to share.
    pub(crate) fn gl_gate(&self) -> Option<std::sync::MutexGuard<'_, ()>> {
        self.gl_gate.as_ref().map(|g| crate::holds::lock(g, "gl gate", Some(self.role)))
    }

    /// On a CPU adapter, pass the process's LLVM gate (found-defects 1187); elsewhere nothing.
    pub(crate) fn llvm(&self) -> crate::llvm_gate::Pass {
        crate::llvm_gate::pass(self.llvm_gated, self.role)
    }

    /// A frame starts composing on the device; it ends when the guard drops.
    pub(crate) fn frame(&self) -> FrameGuard<'_> {
        *crate::holds::lock(&self.frames, "frame count", Some(self.role)) += 1;
        FrameGuard(self)
    }

    /// Wait until no frame composes on the device: a software rasterizer runs every submission on
    /// one queue thread, so a warm draw submitted first is a draw the frame waits behind.
    /// Returns early when the process is exiting: the exit waits for this thread (D10), and a frame
    /// may never end then.
    fn wait_frames(&self) {
        let mut n = self.frames.lock().unwrap_or_else(|e| e.into_inner());
        while *n > 0 && !crate::exit::exiting() {
            n = self.frame_done.wait_timeout(n, std::time::Duration::from_millis(50)).unwrap_or_else(|e| e.into_inner()).0;
        }
    }

    /// The shadow device (D2b): the same adapter opened once more, its own queue thread. What it
    /// compiles lands in the driver's disk cache, so this device's warm draw of the same code is a
    /// load. `None` — no such device (another adapter answers, the device does not open).
    fn open_shadow(&self) -> Option<Compiled> {
        SHADOW_OPENS.fetch_add(1, Ordering::AcqRel);
        let ctx = crate::context::GpuContext::new_headless().ok()?;
        let i = &ctx.adapter_info;
        if (i.name.as_str(), i.backend, i.driver_info.as_str()) != (self.info.name.as_str(), self.info.backend, self.info.driver_info.as_str()) {
            return None;
        }
        Compiled::compile(&ctx.device, &ctx.queue, i, false, true, crate::errors::role::HEADLESS).ok()
    }

    pub(crate) fn plane_pipes(&self) -> &[wgpu::RenderPipeline; 2] {
        self.plane_pipes.get_or_init(|| {
            let _llvm = self.llvm();
            crate::surface::pipes(&self.device, &self.layout)
        })
    }

    fn index(&self, s: Slot) -> usize {
        match s {
            Slot::Fixed(i) => i,
            Slot::Plugin(i) => PIPE_COUNT + i,
            Slot::Display => PIPE_COUNT + self.plugin_pipes.len(),
            Slot::Geom => PIPE_COUNT + self.plugin_pipes.len() + 1,
        }
    }

    fn slot(&self, i: usize) -> Slot {
        let n = self.plugin_pipes.len();
        match i {
            i if i < PIPE_COUNT => Slot::Fixed(i),
            i if i < PIPE_COUNT + n => Slot::Plugin(i - PIPE_COUNT),
            i if i == PIPE_COUNT + n => Slot::Display,
            _ => Slot::Geom,
        }
    }

    /// A frame is about to draw the pipeline of `s`: a never-warmed one is a cold draw.
    pub(crate) fn drawn(&self, s: Slot) {
        let i = self.index(s);
        if !self.warm[i].swap(true, Ordering::AcqRel) {
            cold_draw();
            if kt_time::trace::on() {
                let n = kt_time::trace::name(&self.label(i));
                kt_time::trace::ev(kt_time::trace::Ev::ColdDraw).aux(n).emit();
            }
        }
    }

    /// What the trace calls a pipeline (structured-telemetry).
    fn label(&self, i: usize) -> String {
        const FIXED: [&str; PIPE_COUNT] =
            ["resample", "mirror", "composite", "layer_mix", "unpremul", "premul", "grid_tile", "mask", "yuv", "matte"];
        match self.slot(i) {
            Slot::Fixed(f) => FIXED[f].to_string(),
            Slot::Plugin(p) => format!("{}:pass{p}", self.plugin_owner[p]),
            Slot::Display => "display".into(),
            Slot::Geom => "geometry".into(),
        }
    }


    /// The warm pipeline of a geometry shape, or `None` while the interpreter runs it: a shape seen
    /// for the first time goes to the worker (D4).
    pub(crate) fn shape(self: &Arc<Self>, h: [u32; 4]) -> Option<wgpu::RenderPipeline> {
        let mut shapes = crate::holds::lock(&self.shapes, "shapes", Some(self.role));
        match shapes.get(&h) {
            Some(Shape::Ready(p)) => p.clone(),
            Some(Shape::Pending) => None,
            None => {
                shapes.insert(h, Shape::Pending);
                drop(shapes);
                self.enqueue(Job::Shape(h));
                None
            }
        }
    }

    /// How a frame runs the run shape `key` (2..=MAX_RUN_STAGES stages): a shape seen for the first
    /// time goes to the worker and runs as its parts meanwhile (the same bytes); a warm one runs fused,
    /// split, or — while its trial lasts — alternately fused and as its parts, each timed. `trial`
    /// false: a warm shape runs fused with no trial (an engine whose fusion is forced on).
    pub(crate) fn run_use(self: &Arc<Self>, key: &[u16], trial: bool) -> RunUse {
        let mut runs = crate::holds::lock(&self.runs, "runs", Some(self.role));
        let (map, ids) = &mut *runs;
        if let Some(r) = map.get_mut(key) {
            return match &r.pipe {
                Shape::Pending | Shape::Ready(None) => RunUse::Own,
                Shape::Ready(Some(p)) => {
                    let t = r.trial.get_or_insert_with(|| crate::runs::Trial::new(self.timed));
                    match (trial, t.verdict) {
                        (false, _) | (true, crate::runs::Verdict::Fused) => RunUse::Fused(p.clone()),
                        (true, crate::runs::Verdict::Split) => RunUse::Split,
                        (true, crate::runs::Verdict::Trying) => {
                            // counts the asks: a trial whose samples never come back ends fused
                            t.next_fused();
                            if t.verdict == crate::runs::Verdict::Trying {
                                RunUse::Trial { pipe: p.clone(), id: r.id }
                            } else {
                                forms_moved();
                                RunUse::Fused(p.clone())
                            }
                        }
                    }
                }
            };
        }
        let id = ids.len() as u32;
        ids.push(key.to_vec());
        map.insert(key.to_vec(), RunShape { id, pipe: Shape::Pending, trial: None });
        drop(runs);
        self.enqueue(Job::Run(key.to_vec()));
        RunUse::Own
    }

    /// The SETTLED form of a run shape (gpu-leftovers D3): its generated pass whenever the device
    /// compiles it, compiled here in the frame when the worker has not yet; `None` — the device refuses
    /// the text. No trial and no timing: an export's frame is a function of its plan and its device.
    pub(crate) fn run_settled(&self, key: &[u16]) -> Option<wgpu::RenderPipeline> {
        {
            let runs = crate::holds::lock(&self.runs, "runs", Some(self.role));
            if let Some(RunShape { pipe: Shape::Ready(p), .. }) = runs.0.get(key) {
                return p.clone();
            }
        }
        crate::compiled::in_frame();
        let pipe = self.run_pipe(key);
        let mut runs = crate::holds::lock(&self.runs, "runs", Some(self.role));
        let (map, ids) = &mut *runs;
        match map.get_mut(key) {
            Some(r) => match &r.pipe {
                Shape::Ready(p) => return p.clone(),
                Shape::Pending => r.pipe = Shape::Ready(pipe.clone()),
            },
            None => {
                let id = ids.len() as u32;
                ids.push(key.to_vec());
                map.insert(key.to_vec(), RunShape { id, pipe: Shape::Ready(pipe.clone()), trial: None });
            }
        }
        forms_moved();
        pipe
    }

    /// A timed piece of a trying shape: device ns over its pixels.
    pub(crate) fn note_run(&self, (p, ns): crate::runs::Sample) {
        let mut runs = crate::holds::lock(&self.runs, "runs", Some(self.role));
        let (map, ids) = &mut *runs;
        let Some(key) = ids.get(p.shape as usize) else { return };
        let Some(r) = map.get_mut(key) else { return };
        if let Some(t) = r.trial.as_mut() {
            let before = t.verdict;
            t.note(p.fused, ns as f64 / p.px.max(1) as f64);
            if t.verdict != before {
                forms_moved();
            }
            if t.verdict != before && kt_time::trace::on() {
                let (f, o) = t.minima();
                let n = kt_time::trace::name(&format!(
                    "run:{} {:?} fused {:.3} own {:.3} ns/px",
                    key.len(),
                    t.verdict,
                    f.unwrap_or(0.0),
                    o.unwrap_or(0.0)
                ));
                kt_time::trace::ev(kt_time::trace::Ev::Warm).aux(n).emit();
            }
        }
    }

    /// Compile and warm, on the worker, the run shapes `keys` no frame or prewarm asked before.
    pub(crate) fn prewarm_runs(self: &Arc<Self>, keys: Vec<Vec<u16>>) {
        let mut runs = crate::holds::lock(&self.runs, "runs", Some(self.role));
        let mut fresh = Vec::new();
        for key in keys {
            let (map, ids) = &mut *runs;
            if key.len() < 2 || key.len() > crate::runs::MAX_RUN_STAGES || map.contains_key(&key) {
                continue;
            }
            let id = ids.len() as u32;
            ids.push(key.clone());
            map.insert(key.clone(), RunShape { id, pipe: Shape::Pending, trial: None });
            fresh.push(key);
        }
        drop(runs);
        for key in fresh {
            self.enqueue(Job::Run(key));
        }
    }

    /// Run shapes with a warm pipeline of their own, and their verdicts (fused, split).
    pub(crate) fn runs_ready(&self) -> (usize, usize, usize) {
        let runs = crate::holds::lock(&self.runs, "runs", Some(self.role));
        let ready = runs.0.values().filter(|r| matches!(r.pipe, Shape::Ready(Some(_)))).count();
        let verdict = |v| runs.0.values().filter(|r| r.trial.as_ref().is_some_and(|t| t.verdict == v)).count();
        (ready, verdict(crate::runs::Verdict::Fused), verdict(crate::runs::Verdict::Split))
    }

    /// How many shapes have a warm pipeline of their own.
    pub(crate) fn shapes_ready(&self) -> usize {
        crate::holds::lock(&self.shapes, "shapes", Some(self.role)).values().filter(|s| matches!(s, Shape::Ready(Some(_)))).count()
    }

    /// Warm what the effects `ids` reach, and the core the first time (D5). Returns at once.
    pub(crate) fn prewarm(self: &Arc<Self>, ids: &[String]) {
        let mut asked = crate::holds::lock(&self.asked, "asked", Some(self.role));
        let mut slots = Vec::new();
        if !asked.core {
            asked.core = true;
            slots.extend((0..PIPE_COUNT).map(Slot::Fixed));
            slots.push(Slot::Display);
            slots.push(Slot::Geom);
        }
        for id in ids {
            if asked.ids.insert(id.clone()) {
                slots.extend(self.plugin_owner.iter().enumerate().filter(|(_, o)| **o == id.as_str()).map(|(i, _)| Slot::Plugin(i)));
            }
        }
        drop(asked);
        let slots: Vec<usize> = slots.into_iter().map(|s| self.index(s)).filter(|&i| !self.warm[i].load(Ordering::Acquire)).collect();
        if !slots.is_empty() {
            self.enqueue(Job::Slots(slots));
        }
    }

    /// Whether the warm worker still has work: a frame now may wait on a compile (found-defects 1151).
    pub(crate) fn warming(&self) -> bool {
        let w = self.work.lock().unwrap_or_else(|e| e.into_inner());
        w.running || !w.queue.is_empty()
    }

    /// Wait until the worker has nothing left.
    pub(crate) fn settle(&self) {
        let mut w = self.work.lock().unwrap_or_else(|e| e.into_inner());
        while w.running || !w.queue.is_empty() {
            w = self.idle.wait(w).unwrap_or_else(|e| e.into_inner());
        }
    }

    fn enqueue(self: &Arc<Self>, job: Job) {
        let mut w = self.work.lock().unwrap_or_else(|e| e.into_inner());
        w.queue.push_back(job);
        if w.running {
            return;
        }
        w.running = true;
        drop(w);
        let me = self.clone();
        if let Err(e) = std::thread::Builder::new().name("pipeline-warm".into()).spawn(move || me.run()) {
            // no thread: nothing is warmed and frames compile as before
            eprintln!("kt-gpu: no warm thread: {e}");
            let mut w = self.work.lock().unwrap_or_else(|e| e.into_inner());
            w.queue.clear();
            w.running = false;
            self.idle.notify_all();
        }
    }

    fn run(self: Arc<Self>) {
        // rest-is-said D1: it works until its queue is empty, then ends
        let _me = kt_time::rest::Actor::new("pipeline-warm");
        // the exit waits for this guard (D10); dropped after the worker's reference, which may be the pipelines' last
        let busy = crate::exit::busy();
        self.jobs(busy.is_some());
        drop(self);
        drop(busy);
    }

    /// The warm worker's jobs until its queue is empty. `busy` — the exit did not refuse the worker.
    fn jobs(&self, busy: bool) {
        // `KT_GPU_SHADOW=run`: the shadow of one run, as before found-defects 1187 (a measurement switch)
        let per_run = std::env::var("KT_GPU_SHADOW").as_deref() == Ok("run");
        let mut own: Option<Option<Box<Compiled>>> = None;
        loop {
            let job = if !busy || crate::exit::exiting() {
                // the process is exiting: drop the queue, warm nothing more
                self.work.lock().unwrap_or_else(|e| e.into_inner()).queue.clear();
                None
            } else {
                self.work.lock().unwrap_or_else(|e| e.into_inner()).queue.pop_front()
            };
            match job {
                Some(Job::Slots(slots)) => {
                    if let Some(sh) = self.shadow_for(per_run, &mut own) {
                        // one pipeline a submission there too: the exit waits for one draw, not all (D10)
                        sh.warm_slots(&slots);
                    }
                    self.warm_slots(&slots)
                }
                Some(Job::Shape(h)) => {
                    if let Some(sh) = self.shadow_for(per_run, &mut own) {
                        sh.compile_shape(h);
                    }
                    let _gate = self.gl_gate();
                    self.compile_shape(h)
                }
                Some(Job::Run(key)) => {
                    if let Some(sh) = self.shadow_for(per_run, &mut own) {
                        sh.compile_run(&key);
                    }
                    let _gate = self.gl_gate();
                    self.compile_run(&key)
                }
                None => {
                    // the queue is empty: keep what was compiled, then end unless work came meanwhile
                    if let (Some(c), false) = (&self.cache, crate::exit::exiting()) {
                        c.save();
                    }
                    let mut w = self.work.lock().unwrap_or_else(|e| e.into_inner());
                    if w.queue.is_empty() {
                        w.running = false;
                        self.idle.notify_all();
                        return;
                    }
                }
            }
        }
    }

    /// The shadow (D2b): opened at the first job that wants it and kept with these pipelines (found-defects 1187); with
    /// `per_run`, the run's own (`own`), dropped when the run ends.
    fn shadow_for<'a>(&'a self, per_run: bool, own: &'a mut Option<Option<Box<Compiled>>>) -> Option<&'a Compiled> {
        let open = || if self.shadow { self.open_shadow().map(Box::new) } else { None };
        if per_run { own.get_or_insert_with(open).as_deref() } else { self.shadow_dev.get_or_init(open).as_deref() }
    }

    /// Warm `slots` one pipeline per submission, each after the frames composing now: a frame
    /// waits behind one warm draw at most (D2b).
    fn warm_slots(&self, slots: &[usize]) {
        for &i in slots {
            if self.warm[i].load(Ordering::Acquire) {
                continue;
            }
            self.wait_frames();
            if crate::exit::exiting() {
                return;
            }
            let mut span = kt_time::trace::span(kt_time::trace::Ev::Warm);
            if kt_time::trace::on() {
                span.aux(kt_time::trace::name(&self.label(i)));
            }
            self.warm_batch(&[i]);
        }
    }

    /// Warm `slots` in one submission.
    fn warm_batch(&self, slots: &[usize]) {
        let list: Vec<(wgpu::RenderPipeline, Layout, wgpu::TextureFormat)> = slots
            .iter()
            .filter(|&&i| !self.warm[i].load(Ordering::Acquire))
            .map(|&i| match self.slot(i) {
                Slot::Fixed(f) => (self.pipes[f].clone(), Layout::Shared, FORMAT),
                Slot::Plugin(p) => {
                    (self.plugin_pipes[p].clone(), Layout::Shared, if self.plugin_word[p] { WORD_FORMAT } else { FORMAT })
                }
                Slot::Display => (self.display_pipe.clone(), Layout::Shared, DISPLAY_FORMAT),
                Slot::Geom => (self.geom_pipe.clone(), Layout::Geom, FORMAT),
            })
            .collect();
        let _hold = crate::holds::within(self.role, "warm draw");
        let _gate = self.gl_gate();
        let _llvm = self.llvm();
        self.kit.draw(&self.device, &self.queue, &list);
        for &i in slots {
            self.warm[i].store(true, Ordering::Release);
        }
    }

    /// A run shape's generated pass (fused-pointwise-runs): compiled on the geometry pass's layout,
    /// warmed by one draw after the frames composing now. A text the device refuses leaves the shape
    /// to its parts.
    /// A run shape's generated pipeline, compiled now; `None` — the device refuses its text.
    fn run_pipe(&self, key: &[u16]) -> Option<wgpu::RenderPipeline> {
        let taps = plugin_taps();
        let ids: Option<Vec<&str>> = key.iter().map(|&i| taps.get(i as usize).map(|t| t.0)).collect();
        ids.and_then(|ids| {
            let text = crate::runs::run_text(&ids, &taps);
            let internal = self.device.push_error_scope(wgpu::ErrorFilter::Internal);
            let validation = self.device.push_error_scope(wgpu::ErrorFilter::Validation);
            let p = render_pipe(self.role, self.llvm_gated, &self.device, &self.geom_pipe_layout, self.cache.as_ref().map(|c| c.get()), "point_run", text, FORMAT);
            let failed = pollster::block_on(validation.pop()).is_some() | pollster::block_on(internal.pop()).is_some();
            (!failed).then_some(p)
        })
    }

    fn compile_run(&self, key: &[u16]) {
        let hold = crate::holds::within(self.role, "compile run shape");
        let pipe = self.run_pipe(key);
        if let Some(p) = pipe.as_ref().filter(|_| !crate::exit::exiting()) {
            let mut span = kt_time::trace::span(kt_time::trace::Ev::Warm);
            span.aux(kt_time::trace::name("pointwise:run"));
            self.wait_frames();
            // after the frames: a frame never waits for the gate behind a worker that waits for it
            let _llvm = self.llvm();
            self.kit.draw(&self.device, &self.queue, &[(p.clone(), Layout::Geom, FORMAT)]);
        }
        drop(hold);
        let mut runs = crate::holds::lock(&self.runs, "runs", Some(self.role));
        let (map, ids) = &mut *runs;
        match map.get_mut(key) {
            // a settled frame compiled it first: that pipeline stands
            Some(RunShape { pipe: Shape::Ready(_), .. }) => return,
            Some(r) => r.pipe = Shape::Ready(pipe),
            // a shadow device compiles what its device was asked: the shape is new here
            None => {
                let id = ids.len() as u32;
                ids.push(key.to_vec());
                map.insert(key.to_vec(), RunShape { id, pipe: Shape::Ready(pipe), trial: None });
            }
        }
        // a frame asking the shape from now runs another form (fused, or its trial); on a shadow device no frame does
        if !self.cache_only {
            forms_moved();
        }
    }

    fn compile_shape(&self, h: [u32; 4]) {
        let hold = crate::holds::within(self.role, "compile geometry shape");
        let pipe = geom_specialized(h).and_then(|text| {
            let internal = self.device.push_error_scope(wgpu::ErrorFilter::Internal);
            let validation = self.device.push_error_scope(wgpu::ErrorFilter::Validation);
            let p = render_pipe(self.role, self.llvm_gated, &self.device, &self.geom_pipe_layout, self.cache.as_ref().map(|c| c.get()), "geom_shape", text, FORMAT);
            let failed = pollster::block_on(validation.pop()).is_some() | pollster::block_on(internal.pop()).is_some();
            (!failed).then_some(p)
        });
        if let Some(p) = pipe.as_ref().filter(|_| !crate::exit::exiting()) {
            let mut span = kt_time::trace::span(kt_time::trace::Ev::Warm);
            span.aux(kt_time::trace::name("geometry:shape"));
            self.wait_frames();
            // after the frames: a frame never waits for the gate behind a worker that waits for it
            let _llvm = self.llvm();
            self.kit.draw(&self.device, &self.queue, &[(p.clone(), Layout::Geom, FORMAT)]);
        }
        drop(hold);
        crate::holds::lock(&self.shapes, "shapes", Some(self.role)).insert(h, Shape::Ready(pipe));
    }
}
