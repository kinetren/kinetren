//! The GPU backend of video FX and compositing (R.29): wgpu f32/integer
//! fragment passes on top of the eframe device (preview) or headless
//! (export/kt-cli). Implements kt_engine::VideoGpuExec; kt-engine does NOT depend on
//! this crate: the executor is injected from above (kt-app,
//! kt-cli). The CPU composite is deleted (compute-kernels-render); the stored frames of its last
//! output are the reference, and the conformance is tests/parity.rs (tolerances, t181/t182/t183).

pub mod arbiter;
pub mod base;
mod binds;
pub mod compute;
pub mod errors;
pub mod holds;
pub mod memory;
pub mod pass_time;
pub mod reference;
pub mod refuse;
pub mod testkit;
mod compiled;
mod context;
mod exit;
mod held;
mod engine;
mod pipeline_cache;
mod pool;
pub mod surface;
pub mod runs;
pub mod seeds;
mod warm;
#[doc(hidden)]
pub mod llvm_gate;
#[doc(hidden)]
pub use compiled::shadow_opens;

pub use context::{trace_device, 
    AdapterFact, DrivingCard, GpuContext, GpuInitError, adapter_facts, display_power_preference, driving_cards,
    instances_created, machine_facts, power_preference_for, trace_machine,
};
pub use compiled::{cold_draws, forms_revision, pipelines_in_frame};
pub use exit::{background_gpu_work, begin as begin_exit};
#[doc(hidden)]
pub use exit::{busy, wait_background};
/// Write the pass times measured since the last write (the program's close, on a thread).
pub use seeds::flush as flush_pass_times;
pub use pipeline_cache::set_cache_dir;
pub use engine::{held_pictures, wand_pictures, wand_reads, present_checks, present_waits, DisplayTarget, GpuFxEngine, assembled_composite, assembled_shaders, plugin_taps, plugin_transitions, plugin_warps};

/// Textures, buffers and pipelines the engine and the compute host created since the process
/// started (gpu-pass-cost): after warm-up a frame creates none (t2023). Bind groups and command
/// encoders, which every pass makes by design, are not counted.
pub fn resources_created() -> u64 {
    CREATED.load(std::sync::atomic::Ordering::Relaxed)
}

pub(crate) static CREATED: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

pub(crate) fn created() {
    CREATED.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
}

/// Wait for ONE submission (datamosh-history-wait D2, found-defects 661, 693): whoever waits for
/// what it submitted names its index. A wait for "everything submitted" also waits for whatever any
/// other thread submits to the device meanwhile (the loop fill's eight lanes, a look-ahead's pieces)
/// and holds the device's lock through it, against the window's present on the display's device.
pub(crate) fn wait_for(device: &wgpu::Device, sub: wgpu::SubmissionIndex) -> Result<wgpu::PollStatus, wgpu::PollError> {
    device.poll(wgpu::PollType::Wait { submission_index: Some(sub), timeout: None })
}

/// Wait until `device` has finished everything submitted to it: only where that IS the job (a parked
/// engine, `finish_present` for tests and benches). Counted, so a test holds the frame paths off it.
pub(crate) fn wait_all(device: &wgpu::Device) -> Result<wgpu::PollStatus, wgpu::PollError> {
    WAITS_ALL.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    device.poll(wgpu::PollType::wait_indefinitely())
}

static WAITS_ALL: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// Waits for everything submitted to a device since the process started (t2864: no frame, readback,
/// compute job, calibration or warm-up makes one).
pub fn waits_for_all() -> u64 {
    WAITS_ALL.load(std::sync::atomic::Ordering::Relaxed)
}

/// A single method of comparing GPU frames with the stored ones (R.29): ad-hoc epsilons in
/// tests are forbidden; only this helper is used.
#[derive(Clone, Copy)]
pub struct FrameTol {
    /// |Δ| ≤ max_lsb for “ordinary” pixels.
    pub max_lsb: u32,
    /// The share of pixels allowed to exceed max_lsb.
    pub outlier_frac: f64,
    /// A ceiling of |Δ| even for outliers (255 = no limit: threshold
    /// effects flip 0↔255 at the threshold edge).
    pub outlier_max: u32,
    /// Mean |Δ| over all channels.
    pub mean_lsb: f64,
}

impl FrameTol {
    pub const EXACT: FrameTol =
        FrameTol { max_lsb: 0, outlier_frac: 0.0, outlier_max: 0, mean_lsb: 0.0 };
    pub const BILINEAR: FrameTol =
        FrameTol { max_lsb: 2, outlier_frac: 0.001, outlier_max: 4, mean_lsb: 0.5 };
    pub const THRESHOLD: FrameTol =
        FrameTol { max_lsb: 2, outlier_frac: 0.005, outlier_max: 255, mean_lsb: 1.0 };
    /// Merged geometry series with Pan3d (R.44): inside the quad, bilinear precision;
    /// the SILHOUETTE (the quad boundaries, test w≤0) is decided by f32 predicates against f64.
    /// Measurement (lavapipe, t181 geo3d + t187 + t301): worst |Δ| = 1–2 LSB,
    /// share of |Δ|=1 up to 6.2 %, mean ≤ 0.07, NO outliers AT ALL: the predicates
    /// agreed on all pixels. The outlier budget is left for drivers with FMA
    /// contraction of predicates (cross-backend bit-exactness is unreachable,
    /// item 308): contour pixels there flip by the full amount.
    pub const GEOM: FrameTol =
        FrameTol { max_lsb: 2, outlier_frac: 0.002, outlier_max: 255, mean_lsb: 0.5 };
    /// A signal simulation (vhs-tape-simulation, t1186): f32 filters of hundreds of taps against
    /// the same f32 text, and an FM discriminator whose impulsive "clicks" at a carrier drowned in
    /// noise flip on one ULP. Measured (lavapipe, 2026-11-01, 192×108, every preset): a clean
    /// deck |Δ| ≤ 1, mean ≤ 0.002; the clogged head (field A is snow) 1.61 % of the samples above
    /// 2, up to 153, mean 0.324. Set at ×2 of the clogged head.
    pub const SIGNAL: FrameTol =
        FrameTol { max_lsb: 2, outlier_frac: 0.033, outlier_max: 255, mean_lsb: 0.65 };
}

/// The DEEP frames' comparison (hdr-sources-to-sdr D11): |Δ| ≤ 2⁻⁹ relative, or 2⁻¹²
/// absolute below 2⁻³ — ×2 of what the software adapter and a card differ by, the rule the
/// executor's float passes are held to (two runs on one device are bit-equal). The frames
/// are f16 RGBA boxes (`w·h·8` bytes), straight alpha; a NaN on either side is a violation.
pub fn assert_deep_frames_close(cpu: &[u8], gpu: &[u8], w: u32, h: u32, label: &str) {
    if let Some((worst, x, y, ch, cv, gv, tol)) = deep_frames_divergence(cpu, gpu, w, h) {
        panic!("{label}: GPU diverged from CPU: |d|={worst} @({x},{y}) ch{ch} ({cv} vs {gv}), allowed {tol}");
    }
}

/// The worst divergence of two deep frames against the D11 rule (|Δ| ≤ 2⁻⁹ relative, or
/// 2⁻¹² absolute below 2⁻³), or `None` when the frames are within it — the non-panicking form
/// of [`assert_deep_frames_close`]. A test may hold the device's bytes against TWO references —
/// the store rule of a card (round to nearest even) and of a software adapter (its deep store
/// truncates: measured against the exact mirror, t1501's investigation, every deep store landed
/// up to one f16 step below, compounding along the chain) — and pass when either stands: each
/// reference models one adapter class, neither is a tolerance tweak.
pub fn deep_frames_divergence(
    cpu: &[u8],
    gpu: &[u8],
    w: u32,
    h: u32,
) -> Option<(f32, u32, u32, usize, f32, f32, f32)> {
    use kt_plugin_api::f16;
    assert_eq!(cpu.len(), gpu.len(), "the deep frames' buffer sizes differ");
    assert_eq!(cpu.len(), (w * h * 8) as usize, "the deep frames' size {w}x{h}");
    let mut worst = 0.0f32;
    let mut worst_at: Option<(u32, u32, usize, f32, f32, f32)> = None;
    for (i, (c, g)) in cpu.chunks_exact(8).zip(gpu.chunks_exact(8)).enumerate() {
        for ch in 0..4 {
            let (cv, gv) = (
                f16::f32_of(u16::from_le_bytes([c[ch * 2], c[ch * 2 + 1]])),
                f16::f32_of(u16::from_le_bytes([g[ch * 2], g[ch * 2 + 1]])),
            );
            assert!(cv.is_finite() && gv.is_finite(), "a NaN at pixel {i} ch{ch}");
            let tol = (cv.abs().max(gv.abs()) * (1.0 / (1 << 9) as f32)).max(2f32.powi(-12));
            let d = (cv - gv).abs();
            if d > worst {
                worst = d;
                let px = i as u32;
                worst_at = Some((px % w, px / w, ch, cv, gv, tol));
            }
        }
    }
    worst_at
        .filter(|(.., tol)| worst > *tol)
        .map(|(x, y, ch, cv, gv, tol)| (worst, x, y, ch, cv, gv, tol))
}

/// A post-mortem of the divergence: where, how many, a histogram. It panics on
/// a tolerance violation.
pub fn assert_frames_close(cpu: &[u8], gpu: &[u8], w: u32, h: u32, tol: FrameTol, label: &str) {
    assert_eq!(cpu.len(), gpu.len(), "{label}: buffer sizes differ");
    assert_eq!(cpu.len(), (w * h * 4) as usize, "{label}: size {w}x{h}");
    let mut worst = 0u32;
    let mut worst_at = (0u32, 0u32, 0usize);
    let mut over = 0usize;
    let mut sum = 0u64;
    let mut hist = [0usize; 9]; // 0,1,2,3,4,5-8,9-16,17-64,65+
    for (i, (c, g)) in cpu.iter().zip(gpu.iter()).enumerate() {
        let d = (*c as i32 - *g as i32).unsigned_abs();
        sum += d as u64;
        let bucket = match d {
            0..=4 => d as usize,
            5..=8 => 5,
            9..=16 => 6,
            17..=64 => 7,
            _ => 8,
        };
        hist[bucket] += 1;
        if d > tol.max_lsb {
            over += 1;
        }
        if d > worst {
            worst = d;
            let px = i / 4;
            worst_at = (px as u32 % w, px as u32 / w, i % 4);
        }
    }
    let total = cpu.len();
    let mean = sum as f64 / total as f64;
    let frac = over as f64 / total as f64;
    if std::env::var_os("KT_PRINT_DIFF").is_some() {
        // determinism-relaxed 1.2: what a platform, a device or the math moved, for thresholds at twice it
        let over1 = hist[2..].iter().sum::<usize>() as f64 / total as f64;
        eprintln!("KT_DIFF frame\t{label}\tworst {worst}\tover1 {:.4}%\tmean {mean:.4}", over1 * 100.0);
        if std::env::var_os("KT_PRINT_DIFF").is_some_and(|v| v == "only") {
            return;
        }
    }
    let ok = worst <= tol.outlier_max.max(tol.max_lsb)
        && frac <= tol.outlier_frac
        && mean <= tol.mean_lsb;
    assert!(
        ok,
        "{label}: GPU diverged from CPU: worst |d|={worst} @({},{}) ch{}, \
         >|{}| at {:.4}% (allowed {:.4}%), mean {:.4} (allowed {}), hist {:?}",
        worst_at.0,
        worst_at.1,
        worst_at.2,
        tol.max_lsb,
        frac * 100.0,
        tol.outlier_frac * 100.0,
        mean,
        tol.mean_lsb,
        hist
    );
}

/// The mean of |a − b| over all bytes: how far two frames lie, whatever the outliers.
pub fn mean_lsb(a: &[u8], b: &[u8]) -> f64 {
    let sum: u64 = a.iter().zip(b).map(|(x, y)| (*x as i32 - *y as i32).unsigned_abs() as u64).sum();
    sum as f64 / a.len().max(1) as f64
}

/// The export's GPU engine (export-throughput D5).
pub fn export_engine() -> Result<std::sync::Arc<GpuFxEngine>, String> {
    let ctx = GpuContext::new_headless_for_export().map_err(|e| e.to_string())?;
    GpuFxEngine::new_for_export(ctx).map_err(|e| e.to_string())
}

/// The engine of the work that is neither the preview nor an export (effect thumbnails, reel strips,
/// project posters), on its own device: it stays out of the preview's queue. Opened once, at the
/// first use — and opened AGAIN when its device is the one the callback flagged (the base holder
/// `base::Slot`, video-device-recovery D9). `None` — no device.
pub fn offline_engine() -> Option<std::sync::Arc<GpuFxEngine>> {
    OFFLINE.engine()
}

fn build_offline() -> Option<std::sync::Arc<GpuFxEngine>> {
    GpuContext::new_headless().and_then(GpuFxEngine::new).ok()
}

static OFFLINE: base::Slot = base::Slot::new(build_offline);

/// The engine of effect cells, reel strips and project posters: the offline engine's sibling, on
/// its device with its compiled pipelines but its own frame state and lock (scheduler-followups
/// D6, row 290). The offline engine itself is the preview's slow-chain route, so the frame a person
/// waits for never stands behind a cell's whole composite on a lock. `None` — no device.
pub fn side_engine() -> Option<std::sync::Arc<GpuFxEngine>> {
    SIDE.engine()
}

fn build_side() -> Option<std::sync::Arc<GpuFxEngine>> {
    offline_engine().map(|e| e.sibling())
}

static SIDE: base::Slot = base::Slot::new(build_side);

/// The engine of the wand's follow pass (wand-follow D9.1): the offline engine's sibling, as the side engine's — this one's
/// device and queue, its compiled pipelines, its own frame state and lock. Not the display engine's (its queue is the
/// person's) and not the side engine itself: the pass's many small frames, each ending in a readback, would churn the memo
/// the cells' scenes are kept in, and a cell would wait a pass frame while the pass waited its whole composite. Asked by a
/// look that has a composition's span to lay and by nothing else, so a project without a following wand on a composition
/// opens nothing. `None` — no device.
pub fn wand_engine() -> Option<std::sync::Arc<dyn kt_engine::VideoGpuExec>> {
    WAND.engine().map(|e| e as _)
}

fn build_wand() -> Option<std::sync::Arc<GpuFxEngine>> {
    offline_engine().map(|e| e.sibling())
}

static WAND: base::Slot = base::Slot::new(build_wand);

/// Whether the offline engine's device (the side engine's too: one `Compiled`) still compiles pipelines: a poster, a
/// reel strip or an effect cell composed now may wait on a compile (found-defects 1151). An offline engine not opened
/// yet is not warming (nothing is opened to ask).
pub fn offline_warming() -> bool {
    HOLD_WARMING.load(std::sync::atomic::Ordering::Acquire)
        || OFFLINE.peek().is_some_and(|e| e.warming())
}

static HOLD_WARMING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// A test holds the offline device's pipelines cold: [`offline_warming`] answers true until released.
#[doc(hidden)]
pub fn hold_warming_for_tests(on: bool) {
    HOLD_WARMING.store(on, std::sync::atomic::Ordering::Release);
}

/// The engine of the slots in front of a stream stage (stream-input-order): on the compute host's
/// device, so their output stays there for the codec's job (`execute_held`, stream-front-on-device,
/// found-defects 543); without a compute host of this crate, the offline engine's sibling (bytes).
/// Either way its own engine: a history walk's front runs wait on no composite's lock. What
/// `kt_engine::video::install_stream_front` takes. `None` — no device.
pub fn stream_front_engine() -> Option<std::sync::Arc<dyn kt_engine::VideoGpuExec>> {
    FRONT
        .get_or_init(|| front_on_compute().or_else(|| offline_engine().map(|e| e.sibling())))
        .clone()
        .map(|e| e as _)
}

static FRONT: std::sync::OnceLock<Option<std::sync::Arc<GpuFxEngine>>> = std::sync::OnceLock::new();

/// An engine on the compute host's device that leaves its frames there (`execute_held`); `None` — no
/// compute host of this crate, or no engine builds on it.
pub fn front_on_compute() -> Option<std::sync::Arc<GpuFxEngine>> {
    let e = GpuFxEngine::new(compute::host_device()?.context()).ok()?;
    e.hold_for_compute();
    Some(e)
}

/// The process is about to exit: wait for the offline engine's frame on the device and let no other
/// start. A frame on the device at exit kills the process: libLLVM's destructors run under
/// llvmpipe's threads (gpu-render-hardening, D6).
pub fn park_offline_engine() {
    for e in [SIDE.peek(), FRONT.get().cloned().flatten(), OFFLINE.peek(), WAND.peek()]
        .into_iter()
        .flatten()
    {
        e.park();
    }
    // the preview's engine off the window's device (GL): its thread may be composing at exit too
    let current = PREVIEW_NOW.lock().unwrap_or_else(|e| e.into_inner()).clone();
    if let Some(e) = current {
        e.park();
    }
}

/// Whether the window's device must be left to the UI thread alone (gl-context-holder): on GL every
/// call into a device takes its adapter's ONE context lock, held through a pipeline link, a variant
/// compile at a draw, a fence wait, a Mesa disk-cache read; and egui's paint gives up after six
/// seconds ("Could not lock adapter context") and panics. Another thread of ours on that device —
/// the preview's compose, the engine build, the warm worker — stalled by the system for six seconds
/// ended the program. On GL the preview composes on a device of its own instead
/// (`preview_engine_off_display`), and the window's device has no caller but the UI thread.
pub fn display_is_ui_only(info: &wgpu::AdapterInfo) -> bool {
    info.backend == wgpu::Backend::Gl
}

/// The preview's engine where the window's device is the UI thread's alone (`display_is_ui_only`):
/// one headless device per process, its pipelines compiled once, and a `sibling` of it per project
/// (its own frame state, nothing compiled). The preview then takes the bytes path. `None` — no device.
/// The enumeration behind the refusal (bad-gpu-is-said D1, D2): DirectX 12 and Vulkan only, WARP
/// marked, no device and no surface opened — adapter-level only. The wine seam
/// `KT_GPU_ENUM_EMPTY=1` answers empty. Linux calls nothing of this.
#[cfg(windows)]
pub fn enumerate_answers() -> Vec<refuse::AdapterAnswer> {
    use crate::context::{instance, opening};
    if std::env::var_os("KT_GPU_ENUM_EMPTY").is_some_and(|v| v == "1") {
        return Vec::new();
    }
    let g = opening();
    let backends = wgpu::Backends::DX12 | wgpu::Backends::VULKAN;
    pollster::block_on(instance(&g, backends).enumerate_adapters(backends))
        .iter()
        .map(|a| {
            let i = a.get_info();
            refuse::AdapterAnswer {
                backend: format!("{:?}", i.backend),
                name: i.name.clone(),
                driver: i.driver.clone(),
                warp: i.vendor == 0x1414 || i.name.contains("Basic Render Driver"),
            }
        })
        .collect()
}

/// One slot of a COM object's vtable (bad-gpu-is-said; the stand's r9): the object's FIRST WORD
/// is the address of its vtable — a table of pointer-sized slots — and the slot is read from THAT
/// table. The wrong forms walked the object's own bytes (`[factory + 0x60]`) or stepped in bytes
/// over `*const c_void` — both landed at 0x20007d0 in no module on the owner's stand. Compiled
/// everywhere the tests run, so Linux holds the proof (t4940 in `refuse`).
#[cfg(any(windows, test))]
pub fn com_slot(object: *mut core::ffi::c_void, slot: usize) -> *mut core::ffi::c_void {
    // SAFETY: the caller hands a live COM object's address; the read is the object's first word
    // (its vtable) and then the slot's entry in that table — the reads the protocol itself does
    unsafe {
        let table = *(object as *const *const *mut core::ffi::c_void);
        *table.add(slot)
    }
}

pub fn preview_engine_off_display() -> Option<std::sync::Arc<GpuFxEngine>> {
    let base = PREVIEW_BASE.engine()?;
    let e = base.sibling();
    e.keep_composites_for_bytes();
    // its ring fronts the person's frame, as the slow route's does (scheduler-followups D6)
    e.serve_preview();
    // the last project's sibling, when nothing else holds it, is released here, past its gate (`Drop`)
    *PREVIEW_NOW.lock().unwrap_or_else(|p| p.into_inner()) = Some(e.clone());
    Some(e)
}

fn build_preview_base() -> Option<std::sync::Arc<GpuFxEngine>> {
    // the device is the preview's: its errors, its trace description and its frames say so
    // (gl-record-preview). The attempt counts itself (bad-gpu-is-said D7): one per process, and
    // a failure's reason is remembered for the app's one warning
    refuse::DEVICE_ATTEMPTS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let built = GpuContext::new_headless_for_preview().and_then(GpuFxEngine::new);
    if let Err(e) = &built {
        refuse::remember_preview_refused(e.to_string());
    }
    built.ok()
}

static PREVIEW_BASE: base::Slot = base::Slot::new(build_preview_base);
static PREVIEW_NOW: std::sync::Mutex<Option<std::sync::Arc<GpuFxEngine>>> = std::sync::Mutex::new(None);

/// The engines an export of `w`×`h` composes on (compute-kernels-render, D4): a card gets one; a
/// software adapter runs one frame per queue, so it gets a device per worker, as many as the cores
/// and the memory allow (`memory::engines_for`). `KT_VIDEO_ENGINES` overrides it.
pub fn export_engines(w: u32, h: u32) -> Result<Vec<std::sync::Arc<GpuFxEngine>>, String> {
    // on a card, on the compute host's device while it holds a stream's pictures (stream-picture-stays
    // D4): they reach the composite where they lie, never read back
    let forced = std::env::var("KT_VIDEO_ENGINES").is_ok();
    if compute::pictures_held()
        && let Some(dev) = compute::host_device()
    {
        use kt_plugin_api::compute::ComputeHost as _;
        if compute::export_on_host(&dev.context().adapter_info, dev.holds_pictures(), forced) {
            return Ok(vec![GpuFxEngine::new_for_export(dev.context()).map_err(|e| e.to_string())?]);
        }
    }
    let first = export_engine()?;
    use kt_engine::VideoGpuExec as _;
    let cores = std::thread::available_parallelism().map_or(4, |n| n.get());
    let fit = if first.info().software { memory::engines_for(cores, memory::available(), w, h) } else { 1 };
    let n = std::env::var("KT_VIDEO_ENGINES").ok().and_then(|v| v.parse().ok()).unwrap_or(fit);
    let mut engines = vec![first];
    let more: Vec<_> = std::thread::scope(|s| {
        let open: Vec<_> = (1..n).map(|_| s.spawn(export_engine)).collect();
        open.into_iter().map(|h| h.join().expect("engine thread")).collect()
    });
    for e in more {
        engines.push(e?);
    }
    Ok(engines)
}

/// Adapter for tests: skip with a printout if there is NO wgpu adapter, or if the engine refuses the one that
/// stands (WARP — `GpuFxEngine::engine_refusal`, found-defects 858); the caller installs the
/// built-in plugin set FIRST (`kt_plugins_builtin::install()`): point-wise plugins are assembled
/// into the passes when the engine is created (plugin-api-stage1, D5);
/// `KT_REQUIRE_GPU=1` turns this skip into a failure too (a copy of
/// KT_REQUIRE_CROSS_RENDER). lavapipe/llvmpipe is a full-fledged adapter.
///
/// An adapter IS there that the engine takes, but the engine did not build (shader/pipeline): this is ALWAYS
/// a failure, not a skip. A lesson of R.31: a broken Pan3d layout dropped the
/// creation of the engine as a whole, and the tests turned vacuously green via “skip without adapter”
/// and the defect reached the user’s machine.
pub fn test_engine() -> Option<std::sync::Arc<GpuFxEngine>> {
    let opened = GpuContext::new_headless();
    // the crate's door first, for its words: no adapter, or one the engine refuses (WARP) — the same said
    // with `KT_REQUIRE_GPU=1` and without it (the review of 501c04ad, A7)
    if let Err(why) = test_door(opened.as_ref().map(|c| &c.adapter_info)) {
        eprintln!("skipped: {why}; apt install mesa-vulkan-drivers");
        return None;
    }
    let ctx = opened.expect("the door stood open: the adapter is there");
    let name = ctx.adapter_info.name.clone();
    match GpuFxEngine::new(ctx) {
        Ok(e) => Some(e),
        // not the predicate's refusal — the door asked it above: the engine took the adapter and then
        // stood down (the process is leaving); no GPU to test, as without one
        Err(err @ GpuInitError::Unsupported(_)) if std::env::var("KT_REQUIRE_GPU").as_deref() != Ok("1") => {
            eprintln!("skipped: {err}");
            None
        }
        Err(err) => {
            panic!("adapter '{name}' is present, but the GPU engine failed to build: {err}")
        }
    }
}

/// What the door of a test says of the device it opened: `Ok` — the test runs on it; `Err(why)` — the test
/// skips, and the door prints the reason. Two reasons: no adapter stands, or the engine refuses the one that
/// does (`GpuFxEngine::engine_refusal`: WARP on a runner without a card — found-defects 858, where ten
/// tests built an engine on it with `expect` and panicked). Under `KT_REQUIRE_GPU=1` neither is a skip: a
/// panic, as with no adapter.
#[doc(hidden)]
pub fn test_door(opened: Result<&wgpu::AdapterInfo, &GpuInitError>) -> Result<(), String> {
    let why = match opened {
        Err(e) => format!("wgpu adapter unavailable ({e})"),
        Ok(ai) => match GpuFxEngine::engine_refusal(ai, false) {
            Ok(()) => return Ok(()),
            Err(e) => format!("the only adapter is {}, which the engine refuses: {e}", ai.name),
        },
    };
    if std::env::var("KT_REQUIRE_GPU").as_deref() == Ok("1") {
        panic!("KT_REQUIRE_GPU=1, but {why}");
    }
    Err(why)
}

/// A headless device for a test that builds an engine on it (found-defects 858): `None` — no adapter stands,
/// or the engine refuses the only one — and the reason is printed as a `skipped:` line; under
/// `KT_REQUIRE_GPU=1` a panic. A test that needs a device and builds no engine on it asks
/// `GpuContext::new_headless` as before.
#[doc(hidden)]
pub fn headless_or_skip() -> Option<GpuContext> {
    let opened = GpuContext::new_headless();
    match test_door(opened.as_ref().map(|c| &c.adapter_info)) {
        Ok(()) => opened.ok(),
        Err(why) => {
            eprintln!("skipped: {why}");
            None
        }
    }
}

#[cfg(test)]
mod video_base_tests {
    //! Test t4662 (video-device-recovery D9, task 2.4): the offline base's device flagged lost —
    //! the next ask opens a new device and a new engine stands; an `Arc` of the old one held by
    //! the test is left whole; with the device alive the ask answers the same engine. Skips where
    //! no device stands; fails under `KT_REQUIRE_GPU=1`.

    #[test]
    fn t4662_a_lost_offline_base_is_opened_again_and_the_old_arc_lives() {
        if crate::testkit::no_gpu(|| {}) {
            assert!(
                std::env::var("KT_REQUIRE_GPU").as_deref() != Ok("1"),
                "KT_REQUIRE_GPU=1, but no video device: t4662's halves need a real one"
            );
            eprintln!("skipped: no video device — t4662 (the base is opened again) did not run");
            return;
        }
        // the loss store is process-wide: this test holds its own test lock while it drives the
        // flag and reads the asks (t4659's idiom)
        let _seq = crate::errors::tests::loss_state();
        let first = crate::offline_engine().expect("no video device: the offline base did not stand");
        let key = first.device_key();
        // the device alive: the same engine answers, and the builder is not called again
        let again = crate::offline_engine().expect("the base stood and vanished");
        assert_eq!(again.device_key(), key, "the device is alive and the ask answered a different engine");

        // THE FLAG: the base's device is the one the callback declared lost
        crate::errors::note_lost(key, "t4662: the driver reset the offline device");
        let second = crate::offline_engine()
            .expect("the device was flagged lost and the next ask opened no new base");
        assert_ne!(
            second.device_key(),
            key,
            "the ask answered the lost engine again: no new base stood"
        );
        assert!(
            crate::errors::lost_by_key(second.device_key()).is_none(),
            "the new base stands on the lost device"
        );
        // the old Arc is left whole: its key still answers the loss, the holder's engine intact
        assert_eq!(first.device_key(), key, "the old Arc's device changed under the holder");
        // the new base's device alive: the ask answers it, and the old stays out of the way
        let third = crate::offline_engine().expect("the new base vanished");
        assert_eq!(third.device_key(), second.device_key(), "the new base did not answer its own ask");
        assert_ne!(third.device_key(), key);
    }
}
