//! The GPU executor of FramePlan: fragment passes (NOT compute: the default
//! egui-wgpu device on the GL backend lives within the downlevel limits, and the live check
//! runs on llvmpipe), ping-pong composite, readback of the final frame.
//! The integer kernels are held to the stored frames of the deleted CPU composite byte for byte,
//! the bilinear ones within tolerance (t181/t182).

use std::sync::{Arc, Mutex};
use std::collections::HashMap;
use std::time::Instant;

use kt_engine::{
    Cam3d, FramePlan, GpuBackendInfo, GpuExecError, GpuStages, HeldOut, LayerSrc, PlanLayer,
    PresentOptions, TransMix, VideoGpuExec,
    video_plan::{Ahead, SoloFade},
};
use kt_model::FxInstance;
use kt_time::Tick;
use xxhash_rust::xxh3::Xxh3;

use crate::compiled::Slot;
use crate::context::{GpuContext, GpuInitError};
use crate::pass_time::{FrameMeta, PassLabel, Role, Timer};
use crate::pool::{
    FORMAT, PresentMemo, ReadbackCache, Tex, TexturePool, UploadCache, WORD_FORMAT,
    create_display_tex, create_tex,
};

const SLOT: u64 = 256; // dynamic offset alignment (the maximum per the spec)
/// Uniform of the merged geometry pass (R.44): the primitive program does not fit
/// into the shared 128 B, so it has its own bind group layout and 4 arena slots per pass.
pub(crate) const GEOM_UNIFORM_BYTES: usize = 1024;
const GEOM_SLOT_UNITS: u32 = (GEOM_UNIFORM_BYTES as u64 / SLOT) as u32;
const UPLOAD_BUDGET: u64 = 256 * 1024 * 1024;
const TRANSIENT_BUDGET: u64 = 128 * 1024 * 1024;
/// The plugins' tables an engine keeps (color-wheels D2): 768 rows of four f32 is 12 KB a table —
/// a dozen of them is nothing, and the plan that made them is the one asking for them back.
const TABLES_KEPT: usize = 32;

/// The hash of a table's bytes: the key a table is uploaded under once.
fn table_hash(rows: &[[f32; 4]]) -> u64 {
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    for r in rows {
        for c in r {
            h = (h ^ (c.to_bits() as u64)).wrapping_mul(0x100_0000_01b3);
        }
    }
    h
}
const READBACK_BUDGET: u64 = 64 * 1024 * 1024;
/// The presented composites the preview keeps (cached-range-plays): 512 MB is 560 frames at
/// 640×360 and 60 at 1920×1080. What it holds the bars show as playing without work.
const PRESENT_MEMO_BUDGET: u64 = 512 * 1024 * 1024;
/// The readback ring's bound (export-readback D1): as many frames of a size as `RING_BYTES` of
/// staging holds, at least `RING_MIN` (export-throughput D5's three: one read back, one rendered, one
/// built), at most `RING_MAX`. The depth USED follows the device: the export hands on every frame
/// the device finished and waits only on a full ring. A card that handed a 1 ms frame back 52 ms
/// after its submission made a ring of three a 57-frames-a-second export (kkt-26.11.18 T3).
const RING_MIN: usize = 3;
pub(crate) const RING_MAX: usize = 16;
const RING_BYTES: u64 = 256 * 1024 * 1024;
/// The frames whose uploads an export's device keeps (memory-ledger D7): a frame deeper in the ring
/// holds its textures by reference, and no later frame reads them again.
const KEEP_UPLOAD_FRAMES: u64 = 3;

/// The ring's bound for frames of `w`×`h` (export-readback D1).
pub(crate) fn ring_depth(w: u32, h: u32) -> usize {
    ring_depth_bytes((w * 4).next_multiple_of(256) as u64 * h as u64)
}

/// The ring's bound for frames of `bytes` each (export-host-copy D3: a frame read back as an
/// encoder's planes counts its planes' bytes).
pub(crate) fn ring_depth_bytes(bytes: u64) -> usize {
    ((RING_BYTES / bytes.max(1)) as usize).clamp(RING_MIN, RING_MAX)
}

/// The word texture's width the conversion pass writes (export-host-copy D3): 4096 texels, a row of
/// 16384 bytes — a multiple of the copy's 256, so the slot holds the planes with no gap between rows.
const YUV_TW: u32 = 4096;

/// A planes readback's size: its bytes, and the word texture's width and rows.
fn yuv_target(l: &kt_engine::yuv::YuvLayout, w: u32, h: u32) -> (usize, u32, u32) {
    let n = l.frame_bytes(w, h);
    let words = n.div_ceil(4) as u32;
    (n, YUV_TW, words.div_ceil(YUV_TW).max(1))
}

/// The pass's uniform: the layout, the size and the reference's own coefficients (shaders/yuv.wgsl).
fn yuv_uniform(l: &kt_engine::yuv::YuvLayout, w: u32, h: u32) -> UniformData {
    let k = l.coeffs();
    UniformData {
        u: [
            w,
            h,
            l.pix.code(),
            YUV_TW,
            k.y[0] as u32,
            k.y[1] as u32,
            k.y[2] as u32,
            k.off_y as u32,
        ],
        f: [
            k.cb[0] as f32,
            k.cb[1] as f32,
            k.cb[2] as f32,
            k.off_c as f32,
            k.cr[0] as f32,
            k.cr[1] as f32,
            k.cr[2] as f32,
            k.max as f32,
        ],
        ..Default::default()
    }
}

/// The uniform bytes of a conversion to `l`.
pub(crate) fn yuv_bytes(l: &kt_engine::yuv::YuvLayout, w: u32, h: u32) -> [u8; 128] {
    yuv_uniform(l, w, h).bytes()
}

/// A staging buffer of the readback ring and the map callback's verdict.
struct RingSlot {
    buf: wgpu::Buffer,
    bpr: u32,
    w: u32,
    h: u32,
    mapped: Arc<std::sync::Mutex<Option<bool>>>,
}

/// A submitted frame: on the device (with its submission) or ready without one (an empty plan).
struct InFlight {
    ticket: u64,
    /// Its staging slot in the ring (none for an empty plan); a frame drawn into a surface: its slot of
    /// `checks`, the reduction read back for the picture checks (none — unmeasured).
    slot: usize,
    complete: bool,
    gpu: Option<wgpu::SubmissionIndex>,
    out_w: u32,
    out_h: u32,
    /// A frame read back as an encoder's planes: their layout (export-host-copy D3).
    planes: Option<kt_engine::yuv::YuvLayout>,
    /// A frame drawn into an encoder's surface: nothing is read back, the device says when it is done
    /// (export-into-surface D4).
    drawn: Option<(Arc<std::sync::atomic::AtomicBool>, Arc<crate::surface::Surface>)>,
}

/// The picture checks' reduction of a `w`×`h` composite, step by step (picture-check D6): halvings while both sides
/// stay at least twice the reduction's, then the reduction itself. Every pass takes one uniform slot.
fn check_steps(w: u32, h: u32) -> Vec<(u32, u32)> {
    reduce_steps(w, h, kt_engine::picture::reduced_size(w, h))
}

/// An area-mean reduction of `w × h` to `(rw, rh)` step by step: exact halvings while both sides stay at least twice
/// the target, then the target (none when the size is already it).
fn reduce_steps(w: u32, h: u32, (rw, rh): (u32, u32)) -> Vec<(u32, u32)> {
    if (w, h) == (rw, rh) {
        return Vec::new();
    }
    let (mut w, mut h) = (w, h);
    let mut out = Vec::new();
    while w / 2 >= rw && h / 2 >= rh && w / 2 > 0 && h / 2 > 0 {
        (w, h) = (w / 2, h / 2);
        out.push((w, h));
    }
    if out.last() != Some(&(rw, rh)) {
        out.push((rw, rh));
    }
    out
}

/// Where a submitted frame goes.
#[derive(Clone, Copy)]
enum Out<'a> {
    Rgba,
    Planes(&'a kt_engine::yuv::YuvLayout),
    /// With `true` the composite is also reduced for the picture checks and that is read back (picture-check D6).
    Surface(&'a kt_engine::yuv::YuvLayout, &'a Arc<crate::surface::Surface>, bool),
}

/// An imported surface of ours that `layout` can be drawn into.
pub(crate) fn surface_of(
    layout: &kt_engine::yuv::YuvLayout,
    surface: &kt_engine::surface::Imported,
) -> Result<Arc<crate::surface::Surface>, GpuExecError> {
    if layout.pix != kt_engine::yuv::YuvPix::Nv12 {
        return Err(GpuExecError::Unsupported("a surface that is not NV12".into()));
    }
    surface.clone().downcast().map_err(|_| GpuExecError::Unsupported("another executor's surface".into()))
}

/// Frames drawn into surfaces and not yet handed to the encoder, at most (export-into-surface D4).
pub(crate) const SURFACE_RING: usize = 8;

/// Uniform of all passes: 2×vec4<u32> + 2×vec4<f32> + mat4 (see common.wgsl).
#[derive(Default, Clone, Copy)]
struct UniformData {
    u: [u32; 8],
    f: [f32; 8],
    /// MVP of the 3D passes (column-major, as WGSL mat4x4 expects).
    m: [f32; 16],
}

impl UniformData {
    fn bytes(&self) -> [u8; 128] {
        let mut b = [0u8; 128];
        for (i, v) in self.u.iter().enumerate() {
            b[i * 4..i * 4 + 4].copy_from_slice(&v.to_le_bytes());
        }
        for (i, v) in self.f.iter().enumerate() {
            b[32 + i * 4..32 + i * 4 + 4].copy_from_slice(&v.to_le_bytes());
        }
        for (i, v) in self.m.iter().enumerate() {
            b[64 + i * 4..64 + i * 4 + 4].copy_from_slice(&v.to_le_bytes());
        }
        b
    }
}

/// Uniform of geom_fused.wgsl (a mirror of the GeomParams structure): a header plus
/// vec4 primitive slots. 1024 B = GEOM_SLOT_UNITS arena slots.
struct GeomUniform {
    h: [u32; 4],
    d: [u32; 4],
    p: [[f32; 4]; 62],
}

impl GeomUniform {
    fn bytes(&self) -> [u8; GEOM_UNIFORM_BYTES] {
        let mut b = [0u8; GEOM_UNIFORM_BYTES];
        for (i, v) in self.h.iter().enumerate() {
            b[i * 4..i * 4 + 4].copy_from_slice(&v.to_le_bytes());
        }
        for (i, v) in self.d.iter().enumerate() {
            b[16 + i * 4..16 + i * 4 + 4].copy_from_slice(&v.to_le_bytes());
        }
        for (s, sl) in self.p.iter().enumerate() {
            for (c, v) in sl.iter().enumerate() {
                let o = 32 + s * 16 + c * 4;
                b[o..o + 4].copy_from_slice(&v.to_le_bytes());
            }
        }
        b
    }
}

/// Packing of the kt-fx program into the uniform: the coefficients are already multiplied in f64
/// at construction; here is a ONE-TIME rounding f64→f32 of each number.
fn encode_geom(prog: &kt_fx::geom::GeomProgram) -> GeomUniform {
    use kt_fx::geom::GeomPrim;
    let mut u = GeomUniform { h: [0; 4], d: [0; 4], p: [[0.0; 4]; 62] };
    let mut kinds: u64 = 0;
    let mut cur = 0usize;
    debug_assert!(prog.prims.len() <= kt_fx::geom::MAX_PRIMS);
    for (i, p) in prog.prims.iter().enumerate() {
        let kind: u64 = match p {
            GeomPrim::Affine(a) => {
                u.p[cur] = [a.ax as f32, a.bx as f32, a.ay as f32, a.by as f32];
                cur += 1;
                0
            }
            GeomPrim::Clamp { x0, x1, y0, y1 } => {
                u.p[cur] = [*x0 as f32, *x1 as f32, *y0 as f32, *y1 as f32];
                cur += 1;
                1
            }
            GeomPrim::Fold { gw, gh, cw, ch, in_w, in_h } => {
                u.p[cur] = [*gw as f32, *gh as f32, *cw as f32, *ch as f32];
                u.p[cur + 1] = [*in_w as f32, *in_h as f32, 0.0, 0.0];
                cur += 2;
                2
            }
            GeomPrim::Proj { m } => {
                for (r, row) in m.iter().enumerate() {
                    u.p[cur + r] = [row[0] as f32, row[1] as f32, row[2] as f32, 0.0];
                }
                cur += 3;
                3
            }
            GeomPrim::Warp { warp, p } => {
                u.p[cur] =
                    [plugin_warp_mode(warp.id) as f32, p[0] as f32, p[1] as f32, p[2] as f32];
                u.p[cur + 1] = [p[3] as f32, p[4] as f32, p[5] as f32, p[6] as f32];
                cur += 2;
                4
            }
            GeomPrim::Bounds { x0, x1, y0, y1 } => {
                u.p[cur] = [*x0 as f32, *x1 as f32, *y0 as f32, *y1 as f32];
                cur += 1;
                5
            }
        };
        kinds |= kind << (i * 4);
    }
    debug_assert!(cur <= 46, "geom prims exceed uniform slots (tap table at 46+)");
    // tap table of the absorbed pointwise ops (R.45, item 312): op i has slots
    // 46+2i; meta = kind (4 bits, R.47) | after_prim<<4 | color<<9 | special<<10
    debug_assert!(prog.tap_ops.len() <= kt_fx::geom::MAX_TAP_OPS);
    for (i, op) in prog.tap_ops.iter().enumerate() {
        let base = 46 + i * 2;
        match op.kind {
            kt_fx::geom::TapKind::Plugin(t) => {
                let kind = plugin_tap_kind(t.id);
                let meta = kind | ((op.after_prim as u32) << 4);
                let g = t.gpu();
                u.p[base] = [f32::from_bits(meta), g[0], g[1], g[2]];
                u.p[base + 1] = [g[3], g[4], g[5], g[6]];
                if t.positioned {
                    // the tap's stage size (D11.1) — the host's half of `b`
                    u.p[base + 1][2] = t.stage.stage_w as f32;
                    u.p[base + 1][3] = t.stage.stage_h as f32;
                }
            }
        }
    }
    // supersampling (item 309): the taps of the affine series are computed on the CPU and passed
    // as a number; Proj series measure the Jacobian per pixel with THE SAME formula.
    // Bits 24..31 are the counter of tap ops.
    let ss = match prog.ss {
        kt_fx::geom::SsSpec::Const { nx, ny } => (nx << 8) | (ny << 16),
        kt_fx::geom::SsSpec::PerPixel => 1,
    } | ((prog.tap_ops.len() as u32) << 24);
    u.h = [prog.prims.len() as u32, kinds as u32, (kinds >> 32) as u32, ss];
    u.d = [prog.in_w, prog.in_h, prog.out_w, prog.out_h];
    u
}

#[derive(Clone, Copy)]
enum Pipe {
    Resample,
    Mirror,
    Composite,
    /// Layer blend strength (R.38 item 12): mixing of the dry and wet sides.
    LayerMix,
    // (the pointwise R.47 kinds — color_grade, duotone, posterize, vignette — are plugins)
    // R.47 barriers Kv3
    /// Embedding boundary (R.50): straight alpha from premultiplied.
    Unpremul,
    /// Premultiplication before the mip (R.53, item 418).
    Premul,
    /// One tile, copied (morpher-event-grid-cost, D2): the replicate half.
    GridTile,
    /// Mask alpha (shape-masks): the frame's alpha × the uploaded coverage.
    MaskAlpha,
    /// The export's RGB → YUV conversion into a word texture (export-host-copy D3).
    Yuv,
    /// A Merge's matte (fx-graph-dag D3): a coverage made from a picture.
    Matte,
}

pub(crate) const PIPE_COUNT: usize = 10;

impl Pipe {
    /// What the telemetry journal's GPU record calls the pass (gpu-pass-cost).
    fn name(self) -> &'static str {
        match self {
            Pipe::Resample => "resample",
            Pipe::Mirror => "mirror",
            Pipe::Composite => "composite",
            Pipe::LayerMix => "layer_mix",
            Pipe::Unpremul => "unpremul",
            Pipe::Premul => "premul",
            Pipe::GridTile => "grid_tile",
            Pipe::MaskAlpha => "mask",
            Pipe::Yuv => "yuv",
            Pipe::Matte => "matte",
        }
    }
}

/// One chain step precomputed on the host (common maths: kt-fx:
/// pan_frame/cam_at/noise_seed). The number of passes and the sizes are known in advance.
enum FxOp {
    /// Bilinear frame (Pan/CamMotion/Blur down+up): output tw×th.
    Resample {
        tw: u32,
        th: u32,
        frame: (f64, f64, f64, f64),
    },
    Mirror {
        h: bool,
        v: bool,
    },
    /// R.47 barriers Kv3. Sharpen/DropShadow take 3 passes (mip down/up +
    /// final), the others take one.
    /// A barrier PLUGIN's graph (plugin-api-barriers, D2): the host's nodes and its passes, `base` —
    /// its first shader in `Inner::plugin_pipes`.
    PluginBarrier {
        base: usize,
        /// The plugin's index in `plugin_barriers()`: what its host nodes are named after (a barrier
        /// of host nodes alone, blur, has no pipe of its own to name it by).
        owner: usize,
        nodes: Vec<kt_plugin_api::barrier::Node>,
        /// The plugin's tables (color-wheels D2), asked from the kernel when the plan is built: one
        /// `L×1` float texture each, uploaded once per change of the bytes.
        #[allow(clippy::vec_box)]
        tables: Vec<Vec<[f32; 4]>>,
        /// The extra outputs its `Out` nodes give and the registers that keep them (fx-graph-outputs D2).
        keep: Vec<(u8, usize)>,
        /// The registers its further picture inputs are held in, by `Slot::In(k)` (fx-graph-outputs D11).
        ins: kt_fx::plan::PicIns,
    },
    /// A point-wise PLUGIN at the barrier position (plugin-api-stage1, D5): its own generated pass,
    /// `idx` — into `Inner::plugin_pipes`; `f` — `P.f0`/`P.f1` = (unused, a.yzw, b.xyzw).
    PluginTap {
        idx: usize,
        f: [f32; 8],
        /// A positioned kernel (D11.1): `b.zw` = the pass's frame size, set at execution.
        positioned: bool,
    },
    /// A point-wise RUN (fused-pointwise-runs): the stages in chain order and how this frame runs
    /// them — `pieces` is filled by `Inner::bind_runs` before the arena is sized (empty: every stage
    /// its own pass).
    TapRun {
        stages: Vec<crate::runs::Stage>,
        pieces: Vec<RunPiece>,
    },
    /// Merged geometry series (R.44): the program of inverse mappings is built in
    /// kt-fx, one pass, a 1024 B uniform.
    /// EventGrid always takes this path (the mosaic of the former 2 passes is removed).
    GeomFused {
        prog: kt_fx::geom::GeomProgram,
    },
    /// A fused series whose grid is ONE TILE, COPIED (morpher-event-grid-cost, D2): the tile
    /// program into a cw×ch target, then the replicate pass `grid_tile.wgsl`. `prog` is the
    /// full program (its sizes and its cost), `tile` the one that computes the cell.
    GeomTile {
        prog: kt_fx::geom::GeomProgram,
        tile: kt_fx::geom::GeomProgram,
    },
    /// Snapshot of the state BEFORE a layer’s contribution (R.38 item 12): the dry side
    /// of the future mix. A marker only; it spawns no passes. `alpha` is the chain's alpha fold
    /// at this point (`None`: silent, the source's) — the dry side's alpha flag.
    Snapshot {
        alpha: Option<bool>,
    },
    /// Mix the current result with the snapshot with weight `k` (0..4096).
    /// The sizes could have diverged (Pan/CamMotion resample), in which case the dry side is fitted
    /// by the `fit_into` bilinear. `alpha` is the fold here — the wet side's flag. Each
    /// side keeps its own flag, as a frame does (vhs-tape-simulation: a step that destroys
    /// alpha between the two made the end-of-chain flag wrong for the dry side, t1052).
    Mix {
        k: u32,
        alpha: Option<bool>,
    },
    /// The dry side of an effect slot's masks (shape-masks): a marker, like `Snapshot`, kept
    /// apart so a morpher snapshot and a mask snapshot never share the slot.
    MaskSnapshot,
    /// An effect slot's masks: the current result mixed with the mask snapshot per pixel by
    /// the coverage (the CPU rasterizer's bytes as a texture, `cov`).
    MaskMix {
        cov: Arc<kt_media::VideoFrame>,
        key: u64,
        /// Whether each side carries alpha (without it the byte reads as 255).
        dry_alpha: bool,
        wet_alpha: bool,
    },
    /// The picture's or the track's masks: the alpha × the coverage.
    MaskAlpha {
        cov: Arc<kt_media::VideoFrame>,
        key: u64,
        has_alpha: bool,
    },
    /// THE 8-BIT ISLAND's edge (hdr-sources-to-sdr D12): `open` — the current frame crosses into
    /// the SDR rendition (the tone map, one pass) and the ops that follow run their 8-bit
    /// kernels; `close` — the island's output expands back to linear over the island's own
    /// input (which returns whole where the kernel changed nothing).
    IslandEdge { open: bool },
    /// Keep the current frame in a register (fx-graph-dag D3): a marker, like `Snapshot`.
    Hold {
        reg: usize,
    },
    /// Put a stream stage's extra output `out` in a register (fx-graph-outputs D14): the picture the layer brought
    /// beside its own (`ChainSpec::extras`), transparent black where it brought none.
    HoldExtra {
        reg: usize,
        out: u8,
    },
    /// Make a register's frame current.
    Load {
        reg: usize,
    },
    /// Make read `k`'s finished frame current (fx-graph-dag D2): a time kind in an arm.
    Input {
        k: usize,
    },
    /// A Merge: the current frame is the Background, `fg` the Foreground's register. Two composite
    /// passes over a transparent accumulator — the Background at full level, the Foreground with
    /// the blend mode at `k` — then `Unpremul`: the layer composite's own kernels (the Merge law).
    /// With a matte the Foreground goes at full level and the result is mixed with the Background
    /// by the matte's coverage × `k`.
    Merge {
        fg: usize,
        blend_id: u32,
        k: u32,
        bg_alpha: bool,
        fg_alpha: bool,
        matte: Option<(usize, kt_model::MatteFrom, bool)>,
    },
}

/// The coverage as an uploadable frame (the byte in `.r`) and its upload key: a hash of the
/// bytes with the top bit set, so it never meets a frame serial.
fn coverage_frame(c: &kt_fx::mask::Coverage) -> (Arc<kt_media::VideoFrame>, u64) {
    let mut rgba = vec![0u8; c.cov.len() * 4];
    for (px, &m) in rgba.chunks_exact_mut(4).zip(&c.cov) {
        px[0] = m;
        px[3] = 255;
    }
    let key = xxhash_rust::xxh3::xxh3_64(&c.cov) | (1u64 << 63);
    let f = kt_media::VideoFrame::rgba8(Tick::ZERO, c.w, c.h, rgba.into_boxed_slice(), false);
    (Arc::new(f), key)
}

/// A piece of a point-wise run as one frame runs it: `stages[a..b]` fused by `pipe` or as their own
/// passes; `probe` — the shape whose trial times it (fused-pointwise-runs).
struct RunPiece {
    a: usize,
    b: usize,
    fused: Option<wgpu::RenderPipeline>,
    /// A trying shape (gpu-leftovers D2): its fused pass runs beside the own passes into a scratch
    /// target, both timed for shape `probe`; the frame shows the own passes.
    shadow: Option<wgpu::RenderPipeline>,
    probe: Option<u32>,
}

impl FxOp {
    fn passes(&self) -> u32 {
        match self {
            FxOp::TapRun { stages, pieces } if pieces.is_empty() => stages.len() as u32,
            FxOp::TapRun { pieces, .. } => pieces
                .iter()
                .map(|p| {
                    if p.fused.is_some() {
                        1
                    } else {
                        (p.b - p.a) as u32 + p.shadow.is_some() as u32
                    }
                })
                .sum(),
            // every node is a pass but `Save` (the arena prediction stays exact)
            FxOp::PluginBarrier { nodes, .. } => {
                nodes.iter().filter(|n| !matches!(n, kt_plugin_api::barrier::Node::Save(_))).count()
                    as u32
            }
            // a snapshot spawns no passes; when the sizes have diverged, mixing is completed
            // by resampling the dry side
            FxOp::Snapshot { .. }
            | FxOp::MaskSnapshot
            | FxOp::Hold { .. }
            | FxOp::HoldExtra { .. }
            | FxOp::Load { .. }
            | FxOp::Input { .. } => 0,
            FxOp::Mix { .. } | FxOp::MaskMix { .. } => 2,
            // a Merge: the Foreground's fit, two composite passes, `Unpremul`; a matte adds its fit, its
            // coverage pass and the mix (an upper bound: the fits run only when the sizes differ)
            FxOp::Merge { matte, .. } => {
                if matte.is_some() {
                    7
                } else {
                    4
                }
            }
            FxOp::GeomTile { .. } => 2,
            _ => 1,
        }
    }

    /// Uniform arena slots (SLOT = 256 B): an ordinary pass takes one slot,
    /// a merged geometry pass takes GEOM_SLOT_UNITS. The sum MUST predict EXACTLY
    /// the consumption of the arena (debug_assert in pass/pass_geom).
    fn slot_units(&self) -> u32 {
        match self {
            FxOp::GeomFused { .. } => GEOM_SLOT_UNITS,
            // the tile pass (a geometry uniform) and the replicate pass (one slot)
            FxOp::GeomTile { .. } => GEOM_SLOT_UNITS + 1,
            FxOp::TapRun { pieces, .. } if !pieces.is_empty() => pieces
                .iter()
                .map(|p| {
                    if p.fused.is_some() {
                        GEOM_SLOT_UNITS
                    } else {
                        (p.b - p.a) as u32 + if p.shadow.is_some() { GEOM_SLOT_UNITS } else { 0 }
                    }
                })
                .sum(),
            _ => self.passes(),
        }
    }
}

/// Result of chain_ops: ops, final sizes, alpha (value/known),
/// the maximum of intermediate sizes (max_dim guard, item 314).
type ChainOps = (Vec<FxOp>, (u32, u32), bool, bool, (u32, u32));

/// The chain of one layer: ops plus the predicted output sizes/alpha.
/// A mirror of the transformations of apply_video_chain_pooled (kt-fx/src/video.rs).
#[allow(clippy::too_many_arguments)]
fn chain_ops(
    fx: &[FxInstance],
    src_w: u32,
    src_h: u32,
    src_scale: u32,
    out_w: u32,
    out_h: u32,
    u: f64,
    t: Tick,
    cam3d: Option<Cam3d>,
    // Context of the leading “Geometry” node (R.62).
    lead: Option<kt_fx::conform::LeadCtx>,
    // The chain INPUT alpha (R.53, item 418). The `has_alpha_known` fold
    // says only whether some step has spoken; until someone has spoken, the frame’s alpha
    // is the source’s alpha, and the premultiplication before the mip must be decided by it,
    // otherwise titles would come out wrong.
    src_has_alpha: bool,
    // mask application points (shape-masks), at the chain positions
    masks: &[kt_fx::mask::MaskOp],
    // the picture a wand reads when its op carries none (a sub-composite read back, magic-wand-mask D3)
    wand: Option<&kt_fx::wand::WandPicture>,
    // the chain's wiring aligned with `fx` (fx-graph-dag D3): empty — a line
    fx_in: &[kt_model::SlotInputs],
    // the slots whose output is a read's frame, and each read's output (size, alpha) (D2)
    read_slots: &[usize],
    read_out: &[(u32, u32, bool)],
    // the chain's precision (hdr-sources-to-sdr D12): a deep plan wraps every run of 8-bit
    // effects in the islands' edges
    deep: bool,
) -> ChainOps {
    let (mut w, mut h) = (src_w, src_h);
    // the maximum of INTERMEDIATE sizes (K×-segments, item 314): resolve_chain
    // checks it against the device max_dim, otherwise create_texture would fail
    // validation and poison the device instead of a clean TooLarge
    let (mut mw, mut mh) = (src_w, src_h);
    let mut has_alpha_known = false; // whether an effect set the alpha explicitly
    let mut has_alpha = false;
    let mut ops = Vec::new();
    let (mow, moh) = (out_w.max(2), out_h.max(2));
    // the boundaries of layer contributions (R.38 item 12): a snapshot of the dry
    // side of the future mix is taken at them
    let froms: Vec<usize> = fx
        .iter()
        .enumerate()
        .filter_map(|(i, f)| match f {
            FxInstance::LayerMix { from, .. } => Some((*from as usize).min(i)),
            _ => None,
        })
        .collect();
    // The chain plan is built by kt-fx (R.45, item 311): the common code
    // (invariant 7); here the ops are only translated into FxOp.
    // mask points cut the chain too
    let mut stops = froms.clone();
    stops.extend(kt_fx::mask::mask_stops(masks));
    stops.sort_unstable();
    stops.dedup();
    // a graph is lowered by the one planner into a straight program (fx-graph-dag D3)
    let graph = kt_fx::plan::lower_with(fx, fx_in, read_slots);
    let input_wh: Vec<(u32, u32)> = read_out.iter().map(|r| (r.0, r.1)).collect();
    let plan = kt_fx::plan::plan_graph_in(
        fx,
        graph.as_ref(),
        &input_wh,
        src_w,
        src_h,
        src_scale,
        out_w,
        out_h,
        u,
        cam3d,
        t.0,
        &stops,
        lead,
        deep,
    );
    // a register's frame: (size, the alpha fold there)
    // the plan's count: an output made beside its window holds the window's input in one more (fx-graph-outputs D12)
    let mut regs: Vec<(u32, u32, bool, bool)> = vec![(0, 0, false, false); plan.regs];
    let s = src_scale.max(1);
    let in_logical = (src_w / s, src_h / s);
    // the chain position the next plan op starts at (mask points are emitted at positions)
    let mut pos = 0usize;
    // the alpha at the mask snapshot (the dry side's flag of the mix)
    let mut snap_alpha = false;
    // the points at `at`: `close` the masks that complete slot `at - 1` (its mix, the alpha
    // points), `open` the dry snapshot of slot `at`. A graph's steps at `at` stand between the two:
    // a Hold keeps the masked output, a Load changes the frame the snapshot takes (fx-graph-dag)
    let mask_points = |at: usize,
                       close: bool,
                       open: bool,
                       ops: &mut Vec<FxOp>,
                       w: u32,
                       h: u32,
                       cur_alpha: bool,
                       snap_alpha: &mut bool|
     -> bool {
        use kt_fx::mask::MaskOpKind;
        let mut produced = false;
        if !close {
            if open
                && masks.iter().any(|o| matches!(o.kind, MaskOpKind::Mix { from } if from == at))
            {
                ops.push(FxOp::MaskSnapshot);
                *snap_alpha = cur_alpha;
            }
            return false;
        }
        for op in masks.iter().filter(|o| o.at == at && matches!(o.kind, MaskOpKind::Mix { .. })) {
            let sp = kt_fx::mask::mask_space(op, fx, in_logical, (out_w, out_h), (w, h), lead);
            let (cov, key) = coverage_frame(&kt_fx::mask::rasterize_cached_with(
                &op.masks,
                &sp,
                w,
                h,
                op.pixels.as_ref().or(wand),
                op.wand_found.as_ref().map(|v| v.as_slice()),
            ));
            ops.push(FxOp::MaskMix { cov, key, dry_alpha: *snap_alpha, wet_alpha: cur_alpha });
            produced |= *snap_alpha;
        }
        for op in masks.iter().filter(|o| o.at == at && o.kind == MaskOpKind::Alpha) {
            let sp = kt_fx::mask::mask_space(op, fx, in_logical, (out_w, out_h), (w, h), lead);
            let (cov, key) = coverage_frame(&kt_fx::mask::rasterize_cached_with(
                &op.masks,
                &sp,
                w,
                h,
                op.pixels.as_ref().or(wand),
                op.wand_found.as_ref().map(|v| v.as_slice()),
            ));
            ops.push(FxOp::MaskAlpha { cov, key, has_alpha: cur_alpha || produced });
            produced = true;
        }
        if open && masks.iter().any(|o| matches!(o.kind, MaskOpKind::Mix { from } if from == at)) {
            ops.push(FxOp::MaskSnapshot);
            *snap_alpha = cur_alpha || produced;
        }
        produced
    };
    // position `pos` is closed but not yet opened (a graph step stood there)
    let mut half_open = false;
    // open snapshots: (op position, frame size there) — for the strength-0 skip below
    // (op index, size, the alpha fold at the snapshot)
    let mut snaps: Vec<(usize, u32, u32, Option<bool>)> = Vec::new();
    // the extra outputs each slot gives (fx-graph-outputs D2): a `Hold { out }` keeps one of the slot op just before it
    // keyed by the op's place in the plan, not by its slot: the same slot can stand twice, its output made by a side
    // program and its line by the whole plan (fx-graph-outputs D12, D13.5), and only the op a hold follows gives it
    let mut wanted: std::collections::HashMap<usize, u8> = std::collections::HashMap::new();
    {
        let mut slot = None;
        for (at, op) in plan.ops.iter().enumerate() {
            match op {
                kt_fx::plan::PlanOp::Barrier { .. } => slot = Some(at),
                kt_fx::plan::PlanOp::Hold { out, .. } if *out > 0 => {
                    if let Some(i) = slot {
                        *wanted.entry(i).or_default() |= 1 << (*out - 1);
                    }
                }
                kt_fx::plan::PlanOp::Hold { .. }
                | kt_fx::plan::PlanOp::Load { .. }
                | kt_fx::plan::PlanOp::Snapshot => {}
                _ => slot = None,
            }
        }
    }
    // the plugin barrier op of the slot just made, which a `Hold { out }` attaches its register to
    let mut last_barrier: Option<usize> = None;
    // the islands' interior (hdr-sources-to-sdr D12): an islanded slot's graph and tables take
    // the 8-BIT form — its kernel runs 8-bit on the SDR rendition, whatever the plan's
    // precision; only a slot the executor dispatches deep builds the deep form
    let mut in_island = false;
    // each slot's further picture inputs (D11)
    let pins = plan.ins.clone();
    for (op_at, op) in plan.ops.into_iter().enumerate() {
        if !matches!(
            op,
            kt_fx::plan::PlanOp::Hold { .. }
                | kt_fx::plan::PlanOp::Load { .. }
                | kt_fx::plan::PlanOp::Snapshot
        ) {
            last_barrier = None;
        }
        // where this op starts in the chain; the mask points standing there come first
        let span = match &op {
            kt_fx::plan::PlanOp::Run { i, j, .. } | kt_fx::plan::PlanOp::PointRun { i, j, .. } => {
                Some((*i, *j))
            }
            kt_fx::plan::PlanOp::Barrier { idx, .. }
            | kt_fx::plan::PlanOp::Mix { idx }
            | kt_fx::plan::PlanOp::Merge { idx, .. } => Some((*idx, *idx + 1)),
            kt_fx::plan::PlanOp::Input { at, .. } => Some((*at, *at + 1)),
            kt_fx::plan::PlanOp::Snapshot
            | kt_fx::plan::PlanOp::Hold { .. }
            | kt_fx::plan::PlanOp::Load { .. }
            | kt_fx::plan::PlanOp::Island { .. } => None,
        };
        let start = span.map(|(i, _)| i);
        // a graph step stands at the position of the next slot op: the masks completing the slot
        // before it close first, the next slot's snapshot opens after it
        let graph_at = match &op {
            kt_fx::plan::PlanOp::Hold { at, .. } | kt_fx::plan::PlanOp::Load { at, .. } => {
                Some(*at)
            }
            _ => None,
        };
        if let Some(st) = start.or(graph_at) {
            while pos <= st {
                let cur = if has_alpha_known { has_alpha } else { src_has_alpha };
                let open = start.is_some() || pos < st;
                if !masks.is_empty()
                    && mask_points(pos, !half_open, open, &mut ops, w, h, cur, &mut snap_alpha)
                {
                    // the alpha rule (R.53): a mask PRODUCES transparency
                    has_alpha_known = true;
                    has_alpha = true;
                }
                if open {
                    half_open = false;
                    pos += 1;
                } else {
                    half_open = true;
                    break;
                }
            }
        }
        match op {
            kt_fx::plan::PlanOp::Hold { reg, out, .. } if out > 0 => {
                // an extra output: the barrier op just made gives it at the frame size, alpha in it (a matte)
                regs[reg] = (w, h, true, true);
                match last_barrier.and_then(|k| ops.get_mut(k)) {
                    Some(FxOp::PluginBarrier { keep, .. }) => keep.push((out, reg)),
                    // no barrier made it: a stream stage's output, which the layer brings beside its picture (D14)
                    _ => {
                        // with alpha: an output the layer did not bring is transparent black, one it brought says its own
                        regs[reg] = (w, h, true, true);
                        ops.push(FxOp::HoldExtra { reg, out });
                    }
                }
            }
            kt_fx::plan::PlanOp::Hold { reg, .. } => {
                regs[reg] = (w, h, has_alpha_known, has_alpha);
                ops.push(FxOp::Hold { reg });
            }
            kt_fx::plan::PlanOp::Load { reg, .. } => {
                (w, h, has_alpha_known, has_alpha) = regs[reg];
                ops.push(FxOp::Load { reg });
            }
            kt_fx::plan::PlanOp::Input { k, .. } => {
                let (rw, rh, ra) = read_out[k];
                (w, h, has_alpha_known, has_alpha) = (rw, rh, true, ra);
                ops.push(FxOp::Input { k });
            }
            kt_fx::plan::PlanOp::Merge { idx, fg, matte } => {
                let FxInstance::Merge { mode, mix } = &fx[idx] else {
                    debug_assert!(false, "a merge op on a non-merge slot");
                    continue;
                };
                // a picture merge takes the layer blend modes; a sound mode on the picture lane is
                // refused by the editor, and plays as Normal
                let blend = match mode {
                    kt_model::MergeMode::Blend(b) => *b,
                    _ => kt_model::BlendMode::Normal,
                };
                let blend_id =
                    kt_model::BlendMode::ALL.iter().position(|m| *m == blend).unwrap_or(0) as u32;
                let k = (mix.clamp(0.0, 1.0) * 4096.0).round() as u32;
                let fold = |known: bool, a: bool| if known { a } else { src_has_alpha };
                let bg_alpha = fold(has_alpha_known, has_alpha);
                let (_, _, fk, fa) = regs[fg];
                let fg_alpha = fold(fk, fa);
                let matte = matte.map(|(r, by)| {
                    let (_, _, mk, ma) = regs[r];
                    (r, by, fold(mk, ma))
                });
                ops.push(FxOp::Merge { fg, blend_id, k, bg_alpha, fg_alpha, matte });
                // the merge's size is its Background's; its alpha is either side's
                has_alpha_known = true;
                has_alpha = bg_alpha || fg_alpha;
            }
            kt_fx::plan::PlanOp::Snapshot => {
                snaps.push((ops.len(), w, h, has_alpha_known.then_some(has_alpha)));
                ops.push(FxOp::Snapshot { alpha: has_alpha_known.then_some(has_alpha) })
            }
            kt_fx::plan::PlanOp::Mix { idx } => {
                let single = snaps.len() == 1;
                let snap = snaps.pop();
                if let FxInstance::LayerMix { amount, .. } = &fx[idx] {
                    let k = (amount.clamp(0.0, 1.0) * 4096.0).round() as u32;
                    // STRENGTH EXACTLY 0 (morpher-event-grid-cost, D3): the slice's ops are
                    // dropped and the mix runs on (dry, dry) — at k = 0 the wet side contributes
                    // nothing, so the bytes are those of the full path. Only for a lone open
                    // snapshot whose frame size the slice did not change (no resample in the mix);
                    // the alpha fold keeps what the slice would have declared.
                    let dry_alpha = snap.and_then(|s| s.3);
                    if let Some((at, sw, sh, _)) = snap
                        && k == 0
                        && single
                        && (sw, sh) == (w, h)
                    {
                        ops.truncate(at + 1);
                    }
                    if k < 4096 {
                        ops.push(FxOp::Mix { k, alpha: has_alpha_known.then_some(has_alpha) });
                        // the mixed frame has alpha when either side has: a step that destroyed alpha after the snapshot does
                        // not make the mix opaque (vhs-tape-simulation, t1052)
                        if snap.is_some() {
                            let wet = if has_alpha_known { has_alpha } else { src_has_alpha };
                            let dry = dry_alpha.unwrap_or(src_has_alpha);
                            has_alpha_known = true;
                            has_alpha = dry || wet;
                        }
                    }
                }
            }
            kt_fx::plan::PlanOp::Run { i, j, exec } => match exec {
                kt_fx::geom::GeomExec::Legacy => match fx[i..j]
                    .iter()
                    .find(|f| kt_fx::geom::is_geo_active(f, lead, out_w, out_h))
                    .expect("legacy run has a geo step")
                {
                    FxInstance::CamMotion { mode, ease, time_scale, keyframes } => {
                        let (px, py, z) = kt_fx::video::cam_at(keyframes, u, *ease, *time_scale);
                        let frame = kt_fx::video::pan_frame(w, h, out_w, out_h, *mode, px, py, z);
                        ops.push(FxOp::Resample { tw: mow, th: moh, frame });
                        w = mow;
                        h = moh;
                    }
                    f @ FxInstance::Plugin(_) => {
                        if let Some(kt_plugin_api::Lone::Mirror { h, v }) =
                            kt_fx::geom::plugin_lone(f)
                            && (h || v)
                        {
                            ops.push(FxOp::Mirror { h, v });
                        }
                    }
                    _ => debug_assert!(false, "legacy geo must be CamMotion/Mirror"),
                },
                kt_fx::geom::GeomExec::Fused(prog) => {
                    w = prog.out_w;
                    h = prog.out_h;
                    mw = mw.max(w);
                    mh = mh.max(h);
                    if prog.has_alpha_known {
                        has_alpha_known = true;
                        has_alpha = prog.has_alpha;
                    }
                    match prog.tile_program() {
                        Some(tile) => ops.push(FxOp::GeomTile { prog, tile }),
                        None => ops.push(FxOp::GeomFused { prog }),
                    }
                }
            },
            kt_fx::plan::PlanOp::PointRun { i, j, .. } => {
                // the run's fusable stages; the transparent slots between them run nothing
                let stages: Vec<crate::runs::Stage> = fx[i..j]
                    .iter()
                    .filter(|f| kt_fx::plan::fuses_in_runs(f))
                    .map(|f| {
                        let t = kt_fx::geom::PluginTap::of(f).expect("a fusable stage is a tap");
                        let g = t.gpu();
                        let idx = plugin_taps()
                            .iter()
                            .position(|(id, _)| *id == t.id)
                            .unwrap_or_else(|| panic!("{} is not in the assembled taps", t.id));
                        crate::runs::Stage {
                            idx,
                            f: [0.0, g[0], g[1], g[2], g[3], g[4], g[5], g[6]],
                            positioned: t.positioned,
                        }
                    })
                    .collect();
                ops.push(FxOp::TapRun { stages, pieces: Vec::new() });
            }
            // THE 8-BIT ISLAND's edges (hdr-sources-to-sdr D12): the current frame crosses into
            // the SDR rendition and back; the executor marks the form at the encoding, and the
            // slots inside the pair build their graphs and tables 8-bit
            kt_fx::plan::PlanOp::Island { open } => {
                ops.push(FxOp::IslandEdge { open });
                in_island = open;
            }
            kt_fx::plan::PlanOp::Barrier { idx, res_scale } => match &fx[idx] {
                // a barrier for outputs only (fx-graph-outputs D12) runs while a wire reads an output; else its tap
                f @ FxInstance::Plugin(slot)
                    if kt_fx::video::plugin_barrier(f).is_some()
                        && (!slot.manifest().decl.barrier_for_outputs
                            || wanted.get(&op_at).copied().unwrap_or(0) != 0) =>
                {
                    // a barrier plugin (plugin-api-barriers): its graph against the frame here; an empty
                    // graph is a passthrough (drop_shadow on an opaque frame)
                    let (b, values) = kt_fx::video::plugin_barrier(f).expect("checked");
                    let ins = pins.get(idx).copied().unwrap_or_default();
                    let g = kt_plugin_api::barrier::GpuCtx {
                        w,
                        h,
                        res_scale,
                        alpha: has_alpha_known.then_some(has_alpha),
                        src_has_alpha,
                        burst_index: t.0,
                        outputs: wanted.get(&op_at).copied().unwrap_or(0),
                        inputs: ins
                            .iter()
                            .enumerate()
                            .filter(|(_, r)| r.is_some())
                            .fold(0u8, |m, (k, _)| m | 1 << k),
                        deep: deep && !in_island,
                    };
                    let mut nodes = Vec::new();
                    // the slot's curve rows, by name (color-curves D2): None — the row is unset and
                    // the kernel maps that to its own neutral
                    let curves = |name: &str| slot.get_curve(name);
                    let curves_ref: kt_plugin_api::barrier::CurveRead = &curves;
                    b.gpu_values_curves(values, curves_ref, &g, &mut nodes);
                    let tables: Vec<Vec<[f32; 4]>> = (0..slot.manifest().decl.tables)
                        .map(|i| b.table(i as u8, values, curves_ref, &g))
                        .collect();
                    debug_assert_eq!(
                        kt_plugin_api::barrier::check_graph(
                            &nodes,
                            b.shaders().len(),
                            &g,
                            kt_fx::plan::MAX_INTER_DIM,
                            slot.manifest().decl.tables
                        ),
                        Ok(()),
                        "{}: a barrier graph the registry would refuse",
                        slot.manifest().id
                    );
                    for n in &nodes {
                        if let kt_plugin_api::barrier::Node::Resample { w: rw, h: rh }
                        | kt_plugin_api::barrier::Node::PassAt { w: rw, h: rh, .. } = n
                        {
                            mw = mw.max(*rw);
                            mh = mh.max(*rh);
                        }
                    }
                    if !nodes.is_empty() {
                        let id = &slot.manifest().id;
                        let owner = plugin_barriers()
                            .iter()
                            .position(|(p, ..)| *p == &**id)
                            .expect("assembled at engine creation");
                        last_barrier = Some(ops.len());
                        ops.push(FxOp::PluginBarrier {
                            base: barrier_pipe_base(id),
                            owner,
                            nodes,
                            tables,
                            keep: Vec::new(),
                            ins,
                        });
                    }
                    // the alpha rule (R.53, item 417): declared by the step, not matched by kind
                    match slot.manifest().decl.alpha {
                        kt_plugin_api::barrier::AlphaRel::Preserves => {}
                        kt_plugin_api::barrier::AlphaRel::Produces => {
                            has_alpha_known = true;
                            has_alpha = true;
                        }
                        kt_plugin_api::barrier::AlphaRel::Destroys => {
                            has_alpha_known = true;
                            has_alpha = false;
                        }
                    }
                }
                f @ FxInstance::Plugin(_) if kt_fx::geom::PluginTap::of(f).is_some() => {
                    let t = kt_fx::geom::PluginTap::of(f).expect("checked");
                    let g = t.gpu();
                    let idx = plugin_taps()
                        .iter()
                        .position(|(id, _)| *id == t.id)
                        .unwrap_or_else(|| panic!("{} is not in the assembled taps", t.id));
                    ops.push(FxOp::PluginTap {
                        idx,
                        f: [0.0, g[0], g[1], g[2], g[3], g[4], g[5], g[6]],
                        positioned: t.positioned,
                    });
                }
                _ => debug_assert!(false, "barrier op on non-barrier fx"),
            },
        }
        // the op consumed the chain up to its end (a run never spans a stop: no mask point
        // lies inside it)
        if let Some((_, end)) = span {
            pos = pos.max(end);
        }
    }
    // the points after the last op, the chain's end included (a track's masks)
    if !masks.is_empty() {
        while pos <= fx.len() {
            let cur = if has_alpha_known { has_alpha } else { src_has_alpha };
            if mask_points(pos, !half_open, true, &mut ops, w, h, cur, &mut snap_alpha) {
                has_alpha_known = true;
                has_alpha = true;
            }
            half_open = false;
            pos += 1;
        }
    }
    (ops, (w, h), has_alpha, has_alpha_known, (mw, mh))
}

/// Where the layer’s chain takes its input from.
enum ChainSrc {
    /// The loaded source frame.
    Tex(wgpu::TextureView),
    /// The SUBTREE of an embedding (R.50): its own jobs, its own size. It has no texture
    /// yet at parse time: it appears at encoding, so parsing and encoding
    /// had to be split: the uniform arena is allocated BEFORE the encoder,
    /// and its size depends on the whole tree.
    Nest(Vec<Job>),
    /// A stream stage's picture held on this device (stream-picture-stays D3): its planes are turned
    /// into the layer's texture by one pass at encoding.
    Held(HeldSrc),
}

/// The planes of a held stream picture on the engine's device: luma `pw` wide.
struct HeldSrc {
    bufs: [wgpu::Buffer; 3],
    pw: u32,
}

struct ChainSpec {
    ops: Vec<FxOp>,
    src: ChainSrc,
    src_w: u32,
    src_h: u32,
    has_alpha: bool, // after the chain
    /// The chain INPUT's alpha (the source frame's, or a nested reel's composite): a silent fold
    /// at a `Snapshot`/`Mix` means this.
    src_has_alpha: bool,
    /// The layer's other reads (fx-graph-dag D2), encoded before this chain; `FxOp::Input { k }`
    /// makes read `k`'s result current.
    reads: Vec<ChainSpec>,
    /// The chain's output size.
    out: (u32, u32),
    /// A stream stage's extra outputs the chain reads (fx-graph-outputs D14), by output: `FxOp::HoldExtra` puts one
    /// in its register.
    extras: Vec<(u8, ExtraSrc)>,
    /// The nested reel plan's OWN precision (hdr-sources-to-sdr D15) — the form the embedding
    /// boundary's accumulator, unpremul and dummy are of, and whether the precision boundary
    /// (`to_sdr`/`from_sdr`) stands between it and this chain. The parent's own form when the
    /// chain's input is not a reel.
    nest_deep: bool,
}

/// An extra output's picture where the executor finds it.
enum ExtraSrc {
    /// Uploaded (bytes, or read back from another device), with its size.
    Tex(wgpu::TextureView, u32, u32),
    /// Held on this device (D14): RGBA8 rows of `extra_row_bytes(w)`, copied into a texture at encoding.
    Buf { buf: wgpu::Buffer, w: u32, h: u32 },
}

impl ChainSpec {
    fn slot_units(&self) -> u32 {
        let own: u32 = self.ops.iter().map(|o| o.slot_units()).sum::<u32>()
            + self.reads.iter().map(ChainSpec::slot_units).sum::<u32>();
        match &self.src {
            ChainSrc::Tex(_) => own,
            // + 1 for the planes' conversion
            ChainSrc::Held(_) => own + 1,
            // + 1 per pass removing premultiplication at the boundary
            ChainSrc::Nest(jobs) => own + 1 + jobs.iter().map(|j| j.slot_units()).sum::<u32>(),
        }
    }
}

enum Job {
    Single {
        chain: ChainSpec,
        alpha_k: u32,
        scale: bool,
        fade: Option<SoloFade>,
        /// The blend mode of a layer downward (R.62). `Normal` is the old path
        /// byte for byte; the rest is computed by the shader’s `blend_over`, the same formula as
        /// `kt_engine::video::blend_ch`.
        blend_mode: kt_model::BlendMode,
    },
    Dissolve {
        a: ChainSpec,
        b: ChainSpec,
        k: u32,
        alpha_k: u32,
        mix: TransMix,
    },
}

/// A frame's facts for the GPU record (gpu-pass-cost): the output size, the largest decoded
/// source it reads and how many sources, nested reels included.
fn frame_meta(jobs: &[Job], out: (u32, u32)) -> FrameMeta {
    fn walk(jobs: &[Job], m: &mut FrameMeta) {
        let mut chain = |c: &ChainSpec| match &c.src {
            ChainSrc::Tex(_) | ChainSrc::Held(_) => {
                m.layers += 1;
                if c.src_w * c.src_h > m.decode.0 * m.decode.1 {
                    m.decode = (c.src_w, c.src_h);
                }
            }
            ChainSrc::Nest(sub) => walk(sub, m),
        };
        for j in jobs {
            match j {
                Job::Single { chain: c, .. } => chain(c),
                Job::Dissolve { a, b, .. } => {
                    chain(a);
                    chain(b);
                }
            }
        }
    }
    let mut m = FrameMeta { out, ..Default::default() };
    walk(jobs, &mut m);
    m
}

impl ChainSpec {
    /// What the chain runs (morpher-event-grid-cost, D1), nested reels included.
    fn cost(&self) -> kt_fx::video::FrameCost {
        let mut c = kt_fx::video::FrameCost::default();
        for op in &self.ops {
            match op {
                FxOp::GeomFused { prog } => c.add(kt_fx::video::FrameCost::geom(prog)),
                FxOp::GeomTile { prog, .. } => {
                    c.add(kt_fx::video::FrameCost::geom(prog));
                    c.passes += 1;
                }
                FxOp::Snapshot { .. } | FxOp::MaskSnapshot => c.snapshots += 1,
                FxOp::Mix { .. } | FxOp::MaskMix { .. } => {
                    c.mixes += 1;
                    c.passes += op.passes();
                }
                _ => c.passes += op.passes(),
            }
        }
        if let ChainSrc::Nest(jobs) = &self.src {
            for j in jobs {
                c.add(j.cost());
            }
        }
        c
    }
}

impl Job {
    fn cost(&self) -> kt_fx::video::FrameCost {
        match self {
            Job::Single { chain, .. } => chain.cost(),
            Job::Dissolve { a, b, .. } => {
                let mut c = a.cost();
                c.add(b.cost());
                c
            }
        }
    }

    /// Uniform arena slots per job: the composite pass plus the layer chains.
    fn slot_units(&self) -> u32 {
        1 + match self {
            Job::Single { chain, .. } => chain.slot_units(),
            Job::Dissolve { a, b, .. } => a.slot_units() + b.slot_units(),
        }
    }
}

struct Inner {
    device: Arc<wgpu::Device>,
    queue: Arc<wgpu::Queue>,
    /// The pipelines, shared by every engine on the device (pipeline-prewarm D3).
    c: Arc<crate::compiled::Compiled>,
    /// t1766: the interpreter for every shape.
    geom_interpret: bool,
    /// How point-wise runs run (fused-pointwise-runs): the device's trial, or forced either way.
    fuse: crate::runs::FuseRuns,
    /// The frame being resolved is an export's (gpu-leftovers D3): its runs take the settled form.
    settled: bool,
    /// This engine's device is the compute host's: `execute_held` leaves frames on it
    /// (stream-front-on-device), its spare buffers here.
    held: Option<Arc<crate::held::Spares>>,
    /// Tells the pieces of point-wise runs apart in the timer's probes.
    run_serial: u32,
    arena: wgpu::Buffer,
    arena_slots: u32,
    slot: u32,
    /// The frames' bind groups and the uniform bytes waiting for the submission (row 138).
    binds: crate::binds::BindCache,
    staged: crate::binds::Staged,
    /// t2313: a write and a bind group per pass, as before row 138.
    per_pass: bool,
    pool: TexturePool,
    upload: UploadCache,
    /// The plugins' tables by the hash of their bytes (color-wheels D2): a table whose bytes did
    /// not change is not uploaded again; the oldest ones go when there are more than TABLES_KEPT.
    tables: HashMap<u64, (wgpu::TextureView, u32)>,
    table_order: Vec<u64>,
    readback: ReadbackCache,
    present_memo: PresentMemo,
    /// The preview off the window's device (GL): its bytes-path frames keep their composites in
    /// `present_memo` and a kept moment is read back with no composition (gl-context-holder D5).
    keeps_bytes: bool,
    /// The device's textures are not the process's memory (not a CPU rasterizer): the present memo's
    /// growth is checked against the device's refusal (memory-ledger D8).
    memo_guard: bool,
    /// Tests: the next growth of the present memo is refused as a device would.
    refuse_next_growth: bool,
    /// The held planes' conversion (stream-picture-stays D3), made at its first use.
    held_pipe: Option<(wgpu::RenderPipeline, wgpu::BindGroupLayout)>,
    /// What the last `execute` ran (morpher-event-grid-cost, D1).
    last_cost: kt_fx::video::FrameCost,
    /// Where the last `execute` spent its time (preview-throughput).
    last_stages: GpuStages,
    /// The last frame's run pieces by form: (own, fused, trial) — tests (gpu-leftovers).
    last_runs: (u32, u32, u32),
    /// The preview's display targets (preview-throughput D2).
    display: Option<Tex>,
    /// Bumped when `display` is a new texture: the UI registers it again.
    display_generation: u64,
    glow: Option<Tex>,
    staging: Option<(wgpu::Buffer, u32, u32, u32)>, // (buf, padded_bpr, w, h)
    /// The export's readback ring (export-throughput D5): a frame submitted, its copy in flight,
    /// while the caller builds and submits the next; `RING_MAX` places, made as first used, a frame
    /// takes the first free one below `ring_depth` of its size (export-readback D1).
    ring: Vec<Option<RingSlot>>,
    /// The picture checks' reductions of frames drawn into surfaces, one per surface in flight (picture-check D6).
    checks: Vec<Option<RingSlot>>,
    /// The staging buffer a wand's sub-composite is read back into, by analysis size (magic-wand-mask D3).
    wand_buf: Option<(u32, u32, wgpu::Buffer)>,
    /// The ring's staging bytes, to the memory ledger as readback memory (made at the first slot).
    ring_account: Option<kt_time::mem::Account>,
    /// Submitted, not yet collected, in submission order.
    in_flight: std::collections::VecDeque<InFlight>,
    next_ticket: u64,
    dummy: Tex,
    /// The 1×1 deep stub an unused slot of a deep pass binds (hdr-sources-to-sdr D11): the
    /// deep layout validates every bound view's form.
    deep_dummy: Tex,
    /// The frame's FORM being encoded (D11): set by `encode_jobs`, read by the pass dispatch
    /// (the pipeline and the bind layout), the acquires (the transients of the form) and
    /// `bind_main`. The paths that must not run deep refuse before this is set.
    deep_pass: bool,
    max_dim: u32,
    /// What each pass costs on the device (gpu-pass-cost).
    timer: Timer,
    /// Inside a barrier plugin's graph: its index in `plugin_barriers()`, so a host node there is
    /// named after it.
    host_owner: Option<usize>,
    /// The ring of this device's adapter (gpu-arbiter): every submission but the present's is
    /// admitted there by the caller's class.
    arb: Arc<crate::arbiter::Ring>,
    /// The device presents to a window (the editor's display): nobody may block-wait on it.
    surface: bool,
    /// This device shows the preview: its ring bounds what stands in front of it.
    shows: Option<crate::arbiter::Registered>,
    /// This engine composes the preview's slow-chain frames (`serve_preview`): the ring bounds too.
    serves: Option<crate::arbiter::Registered>,
    /// The frame being encoded is cut into pieces on its ring (`execute`, `submit`).
    piece: Option<crate::arbiter::Piece>,
    /// This engine composes the preview's frames ahead (render-ahead D3, `ahead_tex`): its frames are
    /// the preview's, and `last_device_ns` reads them (the render window's prediction, found-defects 728).
    makes_preview: bool,
}

/// The non-blocking checks `wait_presented` made since the process started (gpu-arbiter D8, t2260).
static PRESENT_CHECKS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// The waits `wait_presented` makes between its checks for a frame whose last device time was
/// `expect_ns` (0 — never measured): the frame's time, then from a quarter of it doubling, at least a
/// millisecond each. They stop growing at the frame's own time, at least 4 ms (datamosh-history-wait
/// D4, found-defects 693): unbounded doubling noticed a frame the device ended late at up to twice its
/// lateness, and the display presented at 18 frames a second on frames of a few milliseconds.
pub fn present_waits(expect_ns: u64) -> impl Iterator<Item = std::time::Duration> {
    let ms = std::time::Duration::from_millis(1);
    let expect = if expect_ns == 0 { 2 * ms } else { std::time::Duration::from_nanos(expect_ns) };
    let cap = expect.max(4 * ms);
    let first = expect.max(ms);
    std::iter::once(first)
        .chain(std::iter::successors(Some((expect / 4).max(ms)), move |w| Some((*w * 2).min(cap))))
}

/// See [`PRESENT_CHECKS`].
pub fn present_checks() -> u64 {
    PRESENT_CHECKS.load(std::sync::atomic::Ordering::Relaxed)
}

pub struct GpuFxEngine {
    info: GpuBackendInfo,
    /// The device's pipelines, reachable without `inner` (which a composite holds whole): a prewarm
    /// asked from the UI thread never waits for a frame.
    compiled: Arc<crate::compiled::Compiled>,
    /// Dropped by `Drop` past the device's gate (found-defects 683).
    inner: std::mem::ManuallyDrop<Mutex<Inner>>,
    /// What `present` last drew into and the glow, published apart from `inner` (ui-never-waits):
    /// the UI's paint reads them, and the preview's thread holds `inner` for a whole composite.
    shown: Mutex<(Option<DisplayTarget>, Option<wgpu::TextureView>)>,
    /// The editor's display engine (`new_kept`): its frames wait out a refused reconfigure of the
    /// window's surface (gpu-errors-survive).
    display: bool,
    /// Its device's role, as `holds` and the error log name it (gl-context-holder).
    role: &'static str,
    /// The preview's engine off the window's device (`keep_composites_for_bytes`): its device's
    /// role is the preview's (gl-record-preview).
    bytes_preview: std::sync::atomic::AtomicBool,
    /// A sibling of the window's engine (the render-ahead producer's): its submissions on the window's
    /// device yield to a refused reconfigure as the display's own do.
    on_window: std::sync::atomic::AtomicBool,
    /// Its device, by address: an engine on the same device keeps a composite on the device
    /// (render-ahead D3).
    device_id: usize,
}

pub(crate) const SHADERS: [(&str, &str); PIPE_COUNT] = [
    ("resample", include_str!("shaders/resample.wgsl")),
    ("mirror", include_str!("shaders/mirror.wgsl")),
    ("composite", include_str!("shaders/composite.wgsl")),
    ("layer_mix", include_str!("shaders/layer_mix.wgsl")),
    ("unpremul", include_str!("shaders/unpremul.wgsl")),
    ("premul", include_str!("shaders/premul.wgsl")),
    ("grid_tile", include_str!("shaders/grid_tile.wgsl")),
    ("mask", include_str!("shaders/mask.wgsl")),
    ("yuv", include_str!("shaders/yuv.wgsl")),
    ("matte", include_str!("shaders/matte.wgsl")),
];

pub(crate) const COMMON: &str = include_str!("shaders/common.wgsl");
pub(crate) const DISPLAY: &str = include_str!("shaders/display.wgsl");
/// The ambient glow's target.
const GLOW_SIZE: (u32, u32) = (32, 18);

/// Where a pass's pipeline comes from.
#[derive(Clone, Copy)]
enum Which {
    Fixed(Pipe),
    Plugin(usize),
    /// THE EXTENDED BARRIER's deep pipe (color-curves B.1): `pipe` the plugin pipe index (the
    /// telemetry's name and the table count), `owner` the barrier plugin in `plugin_barriers()`
    /// order (its deep pipe list), `pass` the pass within the plugin's shaders.
    BarrierDeep { pipe: usize, owner: usize, pass: u8 },
}

/// The transition plugins of the installed registry with their `trans_<id>` WGSL, in registration
/// order (D12): a kind's mode is `MODE_PLUGIN + its index here`.
pub fn plugin_transitions() -> Vec<(&'static str, &'static str)> {
    let Some(reg) = kt_plugin_api::installed() else { return Vec::new() };
    reg.transitions()
        .into_iter()
        .filter_map(|p| {
            let m = p.manifest();
            match m.decl.gpu {
                kt_plugin_api::Gpu::Wgsl(w) => {
                    let id: &'static str = &m.id;
                    Some((id, w))
                }
                _ => None,
            }
        })
        .collect()
}

/// composite.wgsl with one arm per transition plugin and their functions appended (D12): a pure
/// function of the registry, like the fused pass's text.
pub fn assembled_composite() -> String {
    let marker = "    // @PLUGIN_TRANS_ARMS";
    let base = include_str!("shaders/composite.wgsl");
    assert!(base.contains(marker), "composite.wgsl lost its transition arm marker");
    let mut arms = String::new();
    let mut fns = String::new();
    for (i, (id, wgsl)) in plugin_transitions().iter().enumerate() {
        let mode = kt_engine::transitions::MODE_PLUGIN + i as u32;
        arms.push_str(&format!("    if (mode == {mode}u) {{ return trans_{id}(uv, k); }}\n"));
        fns.push_str(wgsl);
        fns.push('\n');
    }
    base.replacen(marker, &format!("{arms}{marker}"), 1) + "\n" + &fns
}

/// The DEEP own pass of an extended point-wise tap (hdr-sources-to-sdr D12): the tap's text
/// VERBATIM — its math reads the encoded values (`enc`: an SDR value lands on the number the
/// 8-bit kernel reads, a highlight past 255; the alpha the coverage scale) — and the return is
/// decoded once, no round, no clamp. Self-contained (the deep texts carry their own headers;
/// COMMON's bindings are u32).
pub(crate) fn deep_tap_text(id: &str, wgsl: &str) -> String {
    format!(
        "{wgsl}
\
        struct Params {{ u0: vec4<u32>, u1: vec4<u32>, f0: vec4<f32>, f1: vec4<f32>, m: mat4x4<f32> }};\
        @group(0) @binding(0) var<uniform> P: Params;\
        @group(0) @binding(1) var T0: texture_2d<f32>;\
        @vertex\nfn vs(@builtin(vertex_index) vi: u32) -> @builtin(position) vec4<f32> {{\n    let x = f32(i32(vi / 2u)) * 4.0 - 1.0;\n    let y = f32(i32(vi & 1u)) * 4.0 - 1.0;\n    return vec4<f32>(x, y, 0.0, 1.0);\n}}\n\
        fn enc_ch(x: f32) -> f32 {{ let s = select(-1.0, 1.0, x >= 0.0); return s * pow(abs(x), 1.0 / 2.4) * 255.0; }}\
        fn dec_rgb(v: vec3<f32>) -> vec3<f32> {{ let s = select(vec3<f32>(-1.0), vec3<f32>(1.0), v >= vec3<f32>(0.0)); return s * pow(abs(v) / 255.0, vec3<f32>(2.4)); }}\
        @fragment\nfn fs(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {{\n    \
        let t = textureLoad(T0, vec2<i32>(pos.xy), 0);\n    \
        let v = tap_{id}(vec4<f32>(enc_ch(t.r), enc_ch(t.g), enc_ch(t.b), t.a * 255.0), P.f0, P.f1, floor(pos.xy));\n    \
        return vec4<f32>(dec_rgb(v.rgb), v.a / 255.0);\n}}\n"
    )
}

/// composite_deep.wgsl with the SAME arms and functions (D12): the deep kernels read the
/// encoded extended form's scale — `samp` hands it, the fs decodes once at the edge — so the
/// plugin `trans_<id>` texts are the 8-bit ones verbatim, and all kinds work at once.
pub fn assembled_composite_deep() -> String {
    let marker = "    // @PLUGIN_TRANS_ARMS";
    let base = include_str!("shaders/composite_deep.wgsl");
    assert!(base.contains(marker), "composite_deep.wgsl lost its transition arm marker");
    let mut arms = String::new();
    let mut fns = String::new();
    for (i, (id, wgsl)) in plugin_transitions().iter().enumerate() {
        let mode = kt_engine::transitions::MODE_PLUGIN + i as u32;
        arms.push_str(&format!("    if (mode == {mode}u) {{ return trans_{id}(uv, k); }}\n"));
        fns.push_str(wgsl);
        fns.push('\n');
    }
    base.replacen(marker, &format!("{arms}{marker}"), 1) + "\n" + &fns
}

/// The point-wise plugins of the installed registry that offer WGSL, in registration order:
/// (id, the `tap_<id>` function). The ONE list the assembler, the uniform packing and `chain_ops`
/// read, so a dispatch number and an own-pass index can never disagree (plugin-api-stage1, D5).
pub fn plugin_taps() -> Vec<(&'static str, &'static str)> {
    let Some(reg) = kt_plugin_api::installed() else { return Vec::new() };
    reg.plugins()
        .filter_map(|p| {
            let m = p.manifest();
            match (m.media, m.decl.video_class, m.decl.gpu) {
                (
                    kt_plugin_api::Media::VideoFx,
                    Some(kt_plugin_api::VideoClass::PointWise),
                    kt_plugin_api::Gpu::Wgsl(w),
                ) => {
                    let id: &'static str = &m.id;
                    Some((id, w))
                }
                _ => None,
            }
        })
        .collect()
}

/// The barrier plugins of the installed registry with their fragment passes, in registration order
/// (plugin-api-barriers, D2). Their pipelines follow the point-wise plugins' own passes in
/// `Inner::plugin_pipes`; `barrier_pipe_base` finds a plugin's first one. A function of the registry
/// only, never hashed into a key (the chain's key carries the plugin id).
pub fn plugin_barriers() -> Vec<(&'static str, &'static [&'static str], u32)> {
    let Some(reg) = kt_plugin_api::installed() else { return Vec::new() };
    reg.plugins()
        .filter_map(|p| {
            let m = p.manifest();
            // a barrier, or a point-wise plugin with a barrier kernel of its own (noise, greenscreen)
            match (m.media, m.decl.gpu, p.barrier()) {
                (kt_plugin_api::Media::VideoFx, g, Some(b)) if g != kt_plugin_api::Gpu::None => {
                    let id: &'static str = &m.id;
                    Some((id, b.shaders(), b.word_passes()))
                }
                _ => None,
            }
        })
        .collect()
}

/// The names of `Inner::plugin_pipes` by index, and the barrier plugins' ids in `plugin_barriers()`
/// order (gpu-pass-cost): a point-wise plugin's own pass is its id, a barrier's pass `id:name`
/// (`BarrierKernel::pass_names`), a host node in a barrier's graph `id:node`.
fn plugin_pipe_names() -> (Vec<String>, Vec<String>) {
    let mut names: Vec<String> = plugin_taps().iter().map(|(id, _)| id.to_string()).collect();
    let barriers = plugin_barriers();
    let Some(reg) = kt_plugin_api::installed() else { return (names, Vec::new()) };
    for (id, shaders, _) in &barriers {
        let own = reg
            .plugins()
            .find(|p| &*p.manifest().id == *id)
            .and_then(|p| p.barrier())
            .map_or(&[][..], |b| b.pass_names());
        for i in 0..shaders.len() {
            names.push(crate::pass_time::barrier_pass_name(id, own, i));
        }
    }
    (names, barriers.iter().map(|(id, ..)| id.to_string()).collect())
}

/// The index of a barrier plugin's first pass in `Inner::plugin_pipes`.
fn barrier_pipe_base(id: &str) -> usize {
    let mut base = plugin_taps().len();
    for (p, shaders, _) in plugin_barriers() {
        if p == id {
            return base;
        }
        base += shaders.len();
    }
    panic!("a barrier of an unassembled plugin: {id}")
}

/// The geometry plugins of the installed registry that offer a warp map, in registration order:
/// (id, the `warp_<id>` function). The ONE list the assembler and the uniform packing read (D11.2).
pub fn plugin_warps() -> Vec<(&'static str, &'static str)> {
    let Some(reg) = kt_plugin_api::installed() else { return Vec::new() };
    reg.plugins()
        .filter_map(|p| {
            let m = p.manifest();
            match (m.decl.video_class, m.decl.gpu) {
                (Some(kt_plugin_api::VideoClass::Geometry), kt_plugin_api::Gpu::Warp(w)) => {
                    let id: &'static str = &m.id;
                    Some((id, w))
                }
                _ => None,
            }
        })
        .collect()
}

/// The warp dispatch number of a geometry plugin (the `mode` in the primitive's first slot): its
/// index in `plugin_warps`. A function of the registry only, never hashed into a key.
fn plugin_warp_mode(id: &str) -> u32 {
    plugin_warps().iter().position(|(p, _)| *p == id).expect("a warp of an unassembled plugin")
        as u32
}

/// The tap dispatch number of a point-wise plugin in the fused pass: after the built-in kinds
/// 0..5 (4 was Posterize). It is a function of the registry only, and NEVER hashed into a key —
/// the keys carry the plugin id (the chain's Debug form).
fn plugin_tap_kind(id: &str) -> u32 {
    let i =
        plugin_taps().iter().position(|(p, _)| *p == id).expect("a tap of an unassembled plugin");
    let kind = 6 + i as u32;
    assert!(kind < 16, "the tap kind field is 4 bits: at most 10 point-wise plugins");
    kind
}

/// The shader texts assembled from the registry (D5): the fused pass with one dispatch arm per
/// point-wise plugin and their functions appended, and one own pass per plugin. A pure function of
/// the registry — two engines of one process get the same text (t974, invariant 11).
pub fn assembled_shaders() -> (String, Vec<String>) {
    let taps = plugin_taps();
    let mut arms = String::new();
    let mut fns = String::new();
    let mut own = Vec::new();
    for (i, (id, wgsl)) in taps.iter().enumerate() {
        arms.push_str(&format!(
            "        }} else if (tap_kind == {}u) {{ v = tap_{id}(v, a, b, rec[t]);\n",
            6 + i
        ));
        fns.push_str(wgsl);
        fns.push('\n');
        own.push(format!(
            "{wgsl}\n@fragment\nfn fs(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<u32> {{\n    \
             let t = textureLoad(T0, vec2<i32>(pos.xy), 0);\n    \
             let v = tap_{id}(vec4<f32>(f32(t.x), f32(t.y), f32(t.z), f32(t.w)), P.f0, P.f1, floor(pos.xy));\n    \
             return vec4<u32>(clamp(round(v), vec4<f32>(0.0), vec4<f32>(255.0)));\n}}\n"
        ));
    }
    // the warp maps (D11.2): one arm per plugin in BOTH primitive loops, one function each
    let mut warp_arms = String::new();
    for (i, (id, wgsl)) in plugin_warps().iter().enumerate() {
        warp_arms.push_str(&format!(
            "                if (mode == {i}u) {{ let q = warp_{id}(vec2<f32>(x, y), a, b); x = q.x; y = q.y; }}\n"
        ));
        fns.push_str(wgsl);
        fns.push('\n');
    }
    let marker = "        // @PLUGIN_TAP_ARMS";
    let warp_marker = "                // @PLUGIN_WARP_ARMS";
    let base = include_str!("shaders/geom_fused.wgsl");
    assert!(base.contains(marker), "geom_fused.wgsl lost its plugin arm marker");
    assert_eq!(
        base.matches(warp_marker).count(),
        2,
        "geom_fused.wgsl lost a warp arm marker (both loops)"
    );
    let fused = base
        .replacen(marker, &format!("{arms}{marker}"), 1)
        .replace(warp_marker, &format!("{warp_arms}{warp_marker}"))
        + "\n"
        + &fns;
    (fused, own)
}

/// `geom_fused_deep.wgsl` with the warp plugins' arms pasted (D11.2) — a pure function of the
/// registry, like the 8-bit fused text. The deep pass has NO specialized shapes yet (the
/// interpreter for every program, correct everywhere; specialize after measuring,
/// render-speed-no-card), and the absorbed point-wise taps are NOT dispatched deep — their
/// encoded form (D12) is a later stage and the resolve gates refuse a program that carries any —
/// so the tap arms stay empty here.
pub fn assembled_geom_deep() -> String {
    let warp_marker = "                // @PLUGIN_WARP_ARMS";
    let base = include_str!("shaders/geom_fused_deep.wgsl");
    assert_eq!(
        base.matches(warp_marker).count(),
        2,
        "geom_fused_deep.wgsl lost a warp arm marker (both loops)"
    );
    let mut warp_fns = String::new();
    let mut warp_arms = String::new();
    for (i, (id, wgsl)) in plugin_warps().iter().enumerate() {
        warp_arms.push_str(&format!(
            "                if (mode == {i}u) {{ let q = warp_{id}(vec2<f32>(x, y), a, b); x = q.x; y = q.y; }}\n"
        ));
        warp_fns.push_str(wgsl);
        warp_fns.push('\n');
    }
    base.replace(warp_marker, &format!("{warp_arms}{warp_marker}")) + "\n" + &warp_fns
}

/// The fused pass written out for one program shape (render-speed-no-card D4): `h` is the uniform's
/// header, the shape of the program. `None` — a shape the interpreter keeps: a Fold or absorbed
/// taps. The text is the interpreter's arms in the same order with their slots known, the
/// coefficients still in the uniform, so the bytes are the same (t1766). The interpreter's loop
/// over a run-time count and its table of varying slots cost a software rasterizer up to half this
/// pass, and a camera puts this pass on nearly every frame of a project.
pub(crate) fn geom_specialized(h: [u32; 4]) -> Option<String> {    let [n, kinds_lo, kinds_hi, ss] = h;
    let (mode, nx, ny, taps) = (ss & 0xff, (ss >> 8) & 0xff, (ss >> 16) & 0xff, ss >> 24);
    if taps != 0 || (mode == 0 && (nx == 0 || ny == 0)) {
        return None;
    }
    let base = include_str!("shaders/geom_fused.wgsl");
    let section = |from: &str, to: &str| Some(&base[base.find(from)?..base.find(to)?]);
    let head = &base[..base.find("// The reverse chain of primitives")?];
    let tap = section("// The final bilinear WITHOUT rounding", "// meta of the i-th tap op")?;
    let probes = section("// The number of subtaps per axis", "@fragment")?;
    let mut warp_fns = String::new();
    let mut warp_arms = String::new();
    for (i, (id, wgsl)) in plugin_warps().iter().enumerate() {
        warp_arms.push_str(&format!(
            "if (mode == {i}u) {{ let q = warp_{id}(vec2<f32>(x, y), a, b); x = q.x; y = q.y; }}\n"
        ));
        warp_fns.push_str(wgsl);
        warp_fns.push('\n');
    }
    let mut map = String::from(
        "fn geo_map(px: f32, py: f32) -> vec3<f32> {\n    var x = px;\n    var y = py;\n    var dead = 0.0;\n",
    );
    let mut slot = 0;
    for i in 0..n {
        let kind = (if i < 8 { kinds_lo } else { kinds_hi } >> ((i % 8) * 4)) & 0xf;
        let (slots, arm) = match kind {
            0 => (1, format!("let a = G.p[{slot}]; x = a.x * x + a.y; y = a.z * y + a.w;")),
            1 => (1, format!("let c = G.p[{slot}]; x = clamp(x, c.x, c.y); y = clamp(y, c.z, c.w);")),
            3 => (
                3,
                format!(
                    "let tx = G.p[{slot}].x * x + G.p[{slot}].y * y + G.p[{slot}].z;
                     let ty = G.p[{}].x * x + G.p[{}].y * y + G.p[{}].z;
                     let tz = G.p[{}].x * x + G.p[{}].y * y + G.p[{}].z;
                     if (tz <= 0.0) {{ dead = 2.0; }} else {{
                         let qx = tx / tz;
                         let qy = ty / tz;
                         if (qx < 0.0 || qx > 1.0 || qy < 0.0 || qy > 1.0) {{ dead = 2.0; }} else {{ x = qx; y = qy; }}
                     }}",
                    slot + 1,
                    slot + 1,
                    slot + 1,
                    slot + 2,
                    slot + 2,
                    slot + 2
                ),
            ),
            4 => (2, format!("let a = G.p[{slot}]; let b = G.p[{}]; let mode = u32(a.x);\n{warp_arms}", slot + 1)),
            5 => (1, format!("let b = G.p[{slot}]; if (x < b.x || x > b.y || y < b.z || y > b.w) {{ dead = 2.0; }}")),
            _ => return None,
        };
        map += &format!("    if (dead == 0.0) {{ {arm} }}\n");
        slot += slots;
    }
    map += "    return vec3<f32>(x, y, dead);\n}\n";
    let mut fs = String::from(
        "@fragment\nfn fs(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<u32> {\n    let o = floor(pos.xy);\n    var acc = vec4<f32>(0.0);\n",
    );
    if mode == 0 {
        for j in 0..ny {
            for i in 0..nx {
                fs += &format!(
                    "    acc = acc + geo_tap(geo_map(o.x - 0.5 + {i}.5 / {nx}.0, o.y - 0.5 + {j}.5 / {ny}.0));\n"
                );
            }
        }
        fs += &format!("    acc = acc / {}.0;\n", nx * ny);
    } else {
        fs += "    let c0 = geo_map(o.x, o.y);
    let nx = ss_taps(probe_axis(c0, o.x, o.y, 1.0, 0.0));
    let ny = ss_taps(probe_axis(c0, o.x, o.y, 0.0, 1.0));
    for (var j = 0u; j < ny; j = j + 1u) {
        let sy = o.y - 0.5 + (f32(j) + 0.5) / f32(ny);
        for (var i = 0u; i < nx; i = i + 1u) {
            let sx = o.x - 0.5 + (f32(i) + 0.5) / f32(nx);
            acc = acc + geo_tap(geo_map(sx, sy));
        }
    }
    acc = acc / f32(nx * ny);
";
    }
    fs += "    return vec4<u32>(clamp(round(acc), vec4<f32>(0.0), vec4<f32>(255.0)));\n}\n";
    Some(format!("{head}{warp_fns}{tap}{probes}{map}{fs}"))
}

impl GpuFxEngine {
    /// Its device, by address: the key `errors::lost_by_key` reads (video-device-recovery D9).
    /// A base holder asks it to learn whether the device under its engine is the one the
    /// callback flagged. The lock is held for one field read, at a base ask's rate.
    pub fn device_key(&self) -> u64 {
        std::sync::Arc::as_ptr(&self.locked().device) as u64
    }

    /// Builds the pipelines; a shader/device compile error → Err
    /// (the caller shows a notice).
    pub fn new(ctx: GpuContext) -> Result<Arc<GpuFxEngine>, GpuInitError> {
        Self::build(ctx, false, false, false).map(|e| e.expect("an engine"))
    }

    /// `new` for an export's device: its warm-up is waited for before the first frame, with no
    /// frame beside it, so it warms no shadow device (pipeline-prewarm D2b).
    pub fn new_for_export(ctx: GpuContext) -> Result<Arc<GpuFxEngine>, GpuInitError> {
        Self::build(ctx, false, false, true).map(|e| e.expect("an engine"))
    }

    /// `new` for a device that lives as long as the process (the editor's display device,
    /// pipeline-prewarm D3): its compiled pipelines stay, so the next engine on it — a project
    /// opened again — takes them as they are, already warm.
    pub fn new_kept(ctx: GpuContext) -> Result<Arc<GpuFxEngine>, GpuInitError> {
        Self::build(ctx, false, true, false).map(|e| e.expect("an engine"))
    }

    /// The present memo now: (composites, bytes, bound) — tests and `kt-cli`.
    pub fn present_memo_stats(&self) -> (usize, u64, u64) {
        let g = self.locked();
        (g.present_memo.len(), g.present_memo.bytes(), g.present_memo.cap())
    }

    /// The uploads held now (tests).
    pub fn uploads_held(&self) -> usize {
        self.locked().upload.held()
    }

    /// Tests: the present memo's base (the product's is 512 MB), set before it keeps anything.
    #[doc(hidden)]
    pub fn set_present_base_for_tests(&self, bytes: u64) {
        let mut g = self.locked();
        let hook = g.present_memo.take_on_shrink();
        g.present_memo = PresentMemo::new(bytes);
        if let Some(h) = hook {
            g.present_memo.set_on_shrink(h);
        }
    }

    /// Tests: the next growth of the present memo past its base is refused, as a device out of memory
    /// would refuse it.
    #[doc(hidden)]
    pub fn refuse_next_growth_for_tests(&self) {
        self.locked().refuse_next_growth = true;
    }

    /// This engine shows the preview on a device with no window (the bench, gpu-arbiter): its ring
    /// bounds what stands in front of its presents from now on.
    pub fn register_display(&self) {
        let mut g = self.locked();
        if g.shows.is_none() {
            g.shows = Some(g.arb.register_display());
        }
    }

    /// The ring this engine's device runs on (gpu-arbiter).
    pub fn ring(&self) -> Arc<crate::arbiter::Ring> {
        self.locked().arb.clone()
    }

    /// Wait for the device and keep this engine's lock for good: whoever asks for a frame from now
    /// on waits until the process is gone.
    pub fn park(&self) {
        let inner = self.locked();
        let _ = crate::wait_all(&inner.device);
        std::mem::forget(inner);
    }

    /// Warm, on the device's worker, the pipelines the effects `ids` reach, and the core the first
    /// time (pipeline-prewarm D5). Returns at once; ids asked before are skipped.
    pub fn prewarm_effects(&self, ids: &[String]) {
        self.compiled.prewarm(ids);
    }

    /// Whether the device's warm worker still compiles: a frame composed now may wait on it.
    pub fn warming(&self) -> bool {
        self.compiled.warming()
    }

    /// Wait until the device's warm worker has nothing left (an export before its first frame,
    /// tests, `kt-cli first-frame`).
    pub fn settle(&self) {
        self.compiled.settle();
    }

    /// Compile every shader and run no frame: what t1650 asks of WARP, whose FXC is the compiler of
    /// every D3D12 machine and whose rasterizer dies running our passes.
    pub fn compile_check(ctx: GpuContext) -> Result<(), GpuInitError> {
        Self::build(ctx, true, false, false).map(|_| ())
    }

    /// What the engine says of an adapter before anything is built on it: `Unsupported` for the one it will
    /// not run on. WARP ("Microsoft Basic Render Driver", Windows' software D3D12 rasterizer) is refused: on
    /// the GPU-less Windows CI runner the engine's passes ran for minutes and then died inside it (access
    /// violations, heap corruption — windows-build). A machine with only WARP gets no engine instead of a
    /// crash. `compile_only` is the compile check of t1650, which runs on WARP too; `KT_GPU_ALLOW_WARP=1`
    /// lets it through for experiments. The tests' doors ask it before they build (`headless_or_skip`): on a
    /// runner whose only adapter is WARP a test skips with this reason instead of panicking (found-defects 858).
    pub fn engine_refusal(ai: &wgpu::AdapterInfo, compile_only: bool) -> Result<(), GpuInitError> {
        if ai.name.to_lowercase().contains("microsoft basic render")
            && !compile_only
            && std::env::var("KT_GPU_ALLOW_WARP").as_deref() != Ok("1")
        {
            return Err(GpuInitError::Unsupported(format!(
                "{} (software D3D12): no picture",
                ai.name
            )));
        }
        Ok(())
    }

    fn build(
        ctx: GpuContext,
        compile_only: bool,
        keep: bool,
        export: bool,
    ) -> Result<Option<Arc<GpuFxEngine>>, GpuInitError> {
        let device = ctx.device;
        let queue = ctx.queue;
        let ai = &ctx.adapter_info;
        let name_l = ai.name.to_lowercase();
        Self::engine_refusal(ai, compile_only)?;
        let info = GpuBackendInfo {
            name: ai.name.clone(),
            backend: format!("{:?}", ai.backend),
            driver: format!("{} {}", ai.driver, ai.driver_info),
            software: ai.device_type == wgpu::DeviceType::Cpu
                || name_l.contains("llvmpipe")
                || name_l.contains("softpipe")
                || name_l.contains("swiftshader")
                // Windows' software rasterizer (WARP)
                || name_l.contains("microsoft basic render"),
        };
        // a shadow device (pipeline-prewarm D2b) for a watched software rasterizer, on Vulkan: the gain
        // (the driver's disk cache carrying the code over) was measured there; on GL each device needs
        // an EGL instance of its own (segv-crashes), and the shadow's would buy nothing measured
        // `KT_GPU_SHADOW=0`: none, a measurement switch for the container's stands (found-defects 1187)
        let shadow = info.software
            && !export
            && ai.backend == wgpu::Backend::Vulkan
            && std::env::var("KT_GPU_SHADOW").as_deref() != Ok("0");
        let role = if keep {
            crate::errors::role::DISPLAY
        } else if export {
            crate::errors::role::EXPORT
        } else {
            crate::errors::role::HEADLESS
        };
        let c =
            crate::compiled::for_device(&device, &queue, ai, keep && !compile_only, shadow, role)?;
        if compile_only {
            return Ok(None);
        }
        let arb = crate::arbiter::ring_for(crate::arbiter::RingKey::of(ai, &device));
        let memo_guard = ai.device_type != wgpu::DeviceType::Cpu;
        Ok(Some(Self::assemble(
            device,
            queue,
            info,
            c,
            arb,
            memo_guard,
            keep,
            export,
            Some(crate::seeds::device_key(ai)),
        )))
    }

    /// An engine on this one's device and queue with its compiled pipelines, and its own frame
    /// state and lock (arena, pools, memos): work of another class composes beside this engine's
    /// frames without waiting for its lock (scheduler-followups D6, row 290). Its submissions go to
    /// the same ring. Nothing is compiled.
    pub fn sibling(&self) -> Arc<GpuFxEngine> {
        // its frame state creates textures and buffers on the device: on GL past the gate, a call of
        // ours stalled under the context lock made this thread panic (t2746 beside t2745's hold)
        let _gate = self.compiled.gl_gate();
        let (device, queue, arb, memo_guard, seed, surface) = {
            let g = self.locked();
            (
                g.device.clone(),
                g.queue.clone(),
                g.arb.clone(),
                g.memo_guard,
                g.timer.seed_key(),
                g.surface,
            )
        };
        let e = Self::assemble(
            device,
            queue,
            self.info.clone(),
            self.compiled.clone(),
            arb,
            memo_guard,
            false,
            false,
            seed,
        );
        // a sibling of the window's engine: nobody block-waits on its device either, and its frames
        // yield to the window's refused reconfigure
        if surface {
            e.inner.lock().unwrap_or_else(|e| e.into_inner()).surface = true;
        }
        if self.display || self.on_window.load(std::sync::atomic::Ordering::Relaxed) {
            e.on_window.store(true, std::sync::atomic::Ordering::Relaxed);
        }
        e
    }

    /// Keep a composite made on this engine's device by a sibling (render-ahead D3): no copy; the
    /// queue orders this memo's later display pass after the sibling's passes. `false` — not kept.
    fn keep_tex(&self, key: u64, tex: Tex) -> bool {
        let _hold = crate::holds::within(self.role(), "keep");
        let _gate = self.compiled.gl_gate();
        let mut g = self.locked();
        if g.present_memo.holds(key) {
            g.pool.release(tex);
            return true;
        }
        g.memo_keep(key, tex)
    }

    /// This engine's device is the compute host's (`compute::host_device`): `execute_held` leaves a
    /// frame there for a compute job to read (stream-front-on-device). Idempotent.
    pub fn hold_for_compute(&self) {
        let mut g = self.locked();
        if g.held.is_none() {
            g.held = Some(Arc::default());
        }
    }

    /// This engine's device shows the preview's frame from now on (the slow-chain route,
    /// scheduler-followups D6): its ring bounds what stands in front of that frame and cuts a
    /// lower-class frame while it waits, as a display's ring does. Idempotent.
    pub fn serve_preview(&self) {
        let mut g = self.locked();
        if g.serves.is_none() {
            g.serves = Some(g.arb.register_preview());
        }
    }

    /// The same compiled set as `other` (tests: a sibling compiles nothing).
    #[doc(hidden)]
    pub fn shares_compiled(&self, other: &GpuFxEngine) -> bool {
        Arc::ptr_eq(&self.compiled, &other.compiled)
    }

    #[allow(clippy::too_many_arguments)]
    fn assemble(
        device: Arc<wgpu::Device>,
        queue: Arc<wgpu::Queue>,
        info: GpuBackendInfo,
        c: Arc<crate::compiled::Compiled>,
        arb: Arc<crate::arbiter::Ring>,
        memo_guard: bool,
        keep: bool,
        export: bool,
        seed_key: Option<String>,
    ) -> Arc<GpuFxEngine> {
        let arena_slots = 256u32;
        let arena = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("kt-gpu uniforms"),
            size: SLOT * arena_slots as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let dummy = create_tex(&device, 1, 1, "kt-gpu dummy");
        let deep_dummy = crate::pool::create_tex_as(&device, 1, 1, crate::pool::DEEP_FORMAT, "kt-gpu deep dummy");
        let max_dim = device.limits().max_texture_dimension_2d;
        let (names, owners) = plugin_pipe_names();
        let mut timer = Timer::new(&device, &queue, &info.name, names, owners);
        if let Some(k) = seed_key {
            timer.seed_as(k);
        }
        // the editor's display device presents to its window (pipeline-prewarm D3: `keep` is it)
        let shows = keep.then(|| arb.register_display());
        let engine = Arc::new(GpuFxEngine {
            info,
            compiled: c.clone(),
            shown: Mutex::new((None, None)),
            display: keep,
            bytes_preview: std::sync::atomic::AtomicBool::new(false),
            on_window: std::sync::atomic::AtomicBool::new(false),
            device_id: Arc::as_ptr(&device) as usize,
            role: if keep {
                crate::errors::role::DISPLAY
            } else if export {
                crate::errors::role::EXPORT
            } else {
                crate::errors::role::HEADLESS
            },
            inner: std::mem::ManuallyDrop::new(Mutex::new(Inner {
                device,
                queue,
                c,
                geom_interpret: false,
                fuse: crate::runs::FuseRuns::from_env(),
                settled: false,
                held: None,
                run_serial: 0,
                arena,
                arena_slots,
                slot: 0,
                binds: Default::default(),
                staged: Default::default(),
                per_pass: false,
                pool: TexturePool::new(TRANSIENT_BUDGET),
                tables: HashMap::new(),
                table_order: Vec::new(),
                // an export's device keeps what its frames in flight read (memory-ledger D7); a device of
                // type CPU keeps the uploads of the frame being resolved and the one before (cache-audit
                // cut 3): its textures are the process's memory, a second copy of the decoded frames, and
                // the upload a card saves is a memcpy there
                upload: UploadCache::new(
                    UPLOAD_BUDGET,
                    if export {
                        Some(KEEP_UPLOAD_FRAMES)
                    } else if !memo_guard {
                        Some(1)
                    } else {
                        None
                    },
                ),
                readback: ReadbackCache::new(READBACK_BUDGET),
                present_memo: PresentMemo::new(PRESENT_MEMO_BUDGET),
                keeps_bytes: false,
                memo_guard,
                refuse_next_growth: false,
                held_pipe: None,
                last_cost: Default::default(),
                last_stages: Default::default(),
                last_runs: Default::default(),
                display: None,
                display_generation: 0,
                glow: None,
                staging: None,
                ring: (0..RING_MAX).map(|_| None).collect(),
                checks: (0..SURFACE_RING).map(|_| None).collect(),
                wand_buf: None,
                ring_account: None,
                in_flight: Default::default(),
                next_ticket: 0,
                dummy,
                deep_dummy,
                deep_pass: false,
                max_dim,
                timer,
                host_owner: None,
                arb,
                surface: keep,
                shows,
                serves: None,
                piece: None,
                makes_preview: false,
            })),
        });
        // a grant the ledger takes back (an export claimed the room) drops the kept composites past
        // it at once, under the engine's lock, from the claiming thread (memory-ledger D6)
        let weak = Arc::downgrade(&engine);
        engine.inner.lock().unwrap_or_else(|e| e.into_inner()).present_memo.set_on_shrink(
            Arc::new(move |_| {
                if let Some(e) = weak.upgrade() {
                    let mut g = e.inner.lock().unwrap_or_else(|p| p.into_inner());
                    let Inner { present_memo, pool, .. } = &mut *g;
                    present_memo.evict_to_cap(pool);
                }
            }),
        );
        engine
    }
}

pub(crate) fn texture_entry(binding: u32) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Uint,
            view_dimension: wgpu::TextureViewDimension::D2,
            multisampled: false,
        },
        count: None,
    }
}

/// The deep form's texture binding (hdr-sources-to-sdr D11): `texture_2d<f32>` read by
/// `textureLoad` alone — unfilterable float, the binding the pool's `DEEP_FORMAT` targets
/// answer and every native adapter renders.
pub(crate) fn deep_texture_entry(binding: u32) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable: false },
            view_dimension: wgpu::TextureViewDimension::D2,
            multisampled: false,
        },
        count: None,
    }
}

/// The preview's display target, for the UI to register with its renderer.
#[derive(Clone)]
pub struct DisplayTarget {
    pub view: wgpu::TextureView,
    pub size: (u32, u32),
    /// Changes when the target is a new texture.
    pub generation: u64,
}

impl GpuFxEngine {
    /// What `present` last drew into; `None` before the first frame.
    /// Never waits for a composite: the target is published when `present` ends.
    pub fn display_target(&self) -> Option<DisplayTarget> {
        self.shown.lock().unwrap().0.clone()
    }

    /// The deep pipes compiled on this device (hdr-sources-to-sdr D11): a test seam — the
    /// float text and its unfilterable layout validate on the adapter.
    #[doc(hidden)]
    pub fn deep_pipes_compiled(&self) -> bool {
        self.compiled.deep_pipes().is_some()
    }

    /// The 32×18 ambient glow; `None` until a `present` asked for it.
    pub fn glow_view(&self) -> Option<wgpu::TextureView> {
        self.shown.lock().unwrap().1.clone()
    }

    /// Hold the engine as a composite does, until the returned guard drops: a test of what must
    /// not wait for it (ui-never-waits).
    #[doc(hidden)]
    pub fn hold(&self) -> impl Sized + '_ {
        self.locked()
    }

    /// The display target's bytes (premultiplied, as egui samples them): tests only.
    pub fn read_display(&self) -> Option<Vec<u8>> {
        let _hold = crate::holds::within(self.role(), "read_display");
        let _gate = self.compiled.gl_gate();
        self.read_target(|i| i.display.as_ref())
    }

    /// The ambient glow's bytes: tests only.
    pub fn read_glow(&self) -> Option<Vec<u8>> {
        self.read_target(|i| i.glow.as_ref())
    }

    fn read_target(&self, pick: impl Fn(&Inner) -> Option<&Tex>) -> Option<Vec<u8>> {
        let g = self.locked();
        let t = pick(&g)?;
        let bpr = (t.w * 4).next_multiple_of(256);
        let buf = g.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("kt-gpu display read"),
            size: bpr as u64 * t.h as u64,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut enc = g.device.create_command_encoder(&Default::default());
        enc.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo {
                texture: &t.texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyBufferInfo {
                buffer: &buf,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(bpr),
                    rows_per_image: Some(t.h),
                },
            },
            wgpu::Extent3d { width: t.w, height: t.h, depth_or_array_layers: 1 },
        );
        kt_time::work::bump(kt_time::work::Work::DeviceSubmit);
        let sub = g.queue.submit([enc.finish()]);
        let slice = buf.slice(..);
        slice.map_async(wgpu::MapMode::Read, |_| {});
        crate::wait_for(&g.device, sub).ok()?;
        let data = slice.get_mapped_range().ok()?;
        let mut out = Vec::with_capacity(t.w as usize * t.h as usize * 4);
        for row in 0..t.h as usize {
            let s = row * bpr as usize;
            out.extend_from_slice(&data[s..s + t.w as usize * 4]);
        }
        Some(out)
    }
}

impl GpuFxEngine {
    /// The preview's engine off the window's device (gl-context-holder D5): its bytes-path frames
    /// keep their composites like `present` does, and a kept moment is read back, not composed.
    pub fn keep_composites_for_bytes(&self) {
        self.locked().keeps_bytes = true;
        self.bytes_preview.store(true, std::sync::atomic::Ordering::Relaxed);
    }

    /// The role of this engine's device, as `holds` and the logs name it.
    fn role(&self) -> &'static str {
        if self.bytes_preview.load(std::sync::atomic::Ordering::Relaxed) {
            crate::errors::role::PREVIEW
        } else {
            self.role
        }
    }

    /// Tests and the live bench (gl-context-holder): hold this engine's device's GL context lock
    /// until `release` returns, as a stalled GL call would; `false` on another backend.
    #[doc(hidden)]
    pub fn hold_gl_context(&self, release: impl FnOnce()) -> bool {
        // through the gate, as a call of ours stalled under the lock would hold it
        let _gate = self.compiled.gl_gate();
        let device = self.locked().device.clone();
        crate::holds::hold_gl_context(&device, release)
    }

    /// The engine's own lock; a wait for it is named in the trace (gpu-waits-named).
    fn locked(&self) -> std::sync::MutexGuard<'_, Inner> {
        crate::holds::lock(&self.inner, "engine", Some(self.role()))
    }

    /// The display engine's frame waits out a refused reconfigure of the window's surface: wgpu
    /// refuses one that finds the queue busy with another thread's work (gpu-errors-survive).
    fn yield_to_display(&self) {
        if self.display || self.on_window.load(std::sync::atomic::Ordering::Relaxed) {
            crate::errors::yield_to_display();
        }
    }

    /// Execute without the readback memo and return what the frame ran, under ONE hold of the
    /// engine: `execute_into` followed by `last_cost` is two holds, and a frame another thread
    /// composes between them is the cost read. Tests sharing one engine measure through this
    /// (t946b counted a parallel test's frame under load).
    pub fn execute_measured(
        &self,
        plan: &FramePlan<'_>,
        out: &mut Vec<u8>,
    ) -> Result<(bool, kt_fx::video::FrameCost), GpuExecError> {
        self.yield_to_display();
        let _hold = crate::holds::within(self.role(), "execute_measured");
        let _gate = self.compiled.gl_gate();
        let _frame = self.compiled.frame();
        let mut inner = self.locked();
        let complete = inner.guarded(|g| g.execute(plan, out, false, true))?;
        Ok((complete, inner.last_cost))
    }

    /// t2313: a uniform write and a new bind group per pass (the form before local-cost-queue).
    pub fn per_pass_binds(&self, on: bool) {
        self.locked().per_pass = on;
    }

    /// Bind groups made and reused, and held now (t2314).
    pub fn bind_stats(&self) -> (u64, u64, usize) {
        let g = self.locked();
        (g.binds.made, g.binds.reused, g.binds.len())
    }

    /// t1766: run every fused pass through the interpreter.
    pub fn interpret_geometry(&self, on: bool) {
        self.locked().geom_interpret = on;
    }

    /// How point-wise runs run on this engine (fused-pointwise-runs): `Measured` in the product;
    /// `Always`/`Never` for the tests and `kt-cli fuse-cost`.
    pub fn fuse_runs(&self, mode: crate::runs::FuseRuns) {
        self.locked().fuse = mode;
    }

    /// The last frame's run pieces by the form it showed: (own passes, fused, own with the trial's
    /// fused pass beside them).
    pub fn last_run_forms(&self) -> (u32, u32, u32) {
        self.locked().last_runs
    }

    /// Point-wise run shapes with a warm pass of their own, and how many the trial kept fused and split.
    pub fn run_shapes(&self) -> (usize, usize, usize) {
        self.compiled.runs_ready()
    }

    /// Compile and warm on the device's worker the point-wise run shapes `runs` (plugin ids in chain
    /// order). Returns at once; shapes asked before are skipped, a run of an unassembled id is ignored.
    /// A run longer than `MAX_RUN_STAGES` is warmed as the pieces a frame cuts it into (`bind_runs`):
    /// the whole run is no key any frame asks (class-walk-revision).
    pub fn prewarm_point_runs(&self, runs: &[Vec<String>]) {
        let taps = plugin_taps();
        let keys: Vec<Vec<u16>> = runs
            .iter()
            .filter_map(|r| {
                r.iter()
                    .map(|id| taps.iter().position(|(t, _)| t == id).map(|i| i as u16))
                    .collect::<Option<Vec<u16>>>()
            })
            .flat_map(|k| {
                k.chunks(crate::runs::MAX_RUN_STAGES).map(<[u16]>::to_vec).collect::<Vec<_>>()
            })
            .collect();
        self.compiled.prewarm_runs(keys);
    }

    /// t1766: how many program shapes have a pass of their own so far.
    pub fn geometry_shapes(&self) -> usize {
        self.locked().c.shapes_ready()
    }
}

impl VideoGpuExec for GpuFxEngine {
    fn prewarm(&self, ids: &[String]) {
        self.prewarm_effects(ids);
    }

    fn prewarm_runs(&self, runs: &[Vec<String>]) {
        self.prewarm_point_runs(runs);
    }

    fn settle_prewarm(&self) {
        self.settle();
    }

    fn sibling_exec(&self) -> Option<Arc<dyn VideoGpuExec>> {
        Some(GpuFxEngine::sibling(self))
    }

    fn as_any(&self) -> Option<&dyn std::any::Any> {
        Some(self)
    }

    fn poll_done(&self) {
        let device = self.locked().device.clone();
        let _ = device.poll(wgpu::PollType::Poll);
    }

    /// On the keeper's own device the composite goes into its memo on the device and nobody waits
    /// (render-ahead D3); otherwise by bytes.
    fn ahead(
        &self,
        plan: &FramePlan<'_>,
        keeper: &Arc<dyn VideoGpuExec>,
        buf: &mut Vec<u8>,
    ) -> Result<Ahead, GpuExecError> {
        let same = keeper
            .as_any()
            .and_then(|a| a.downcast_ref::<GpuFxEngine>())
            .filter(|k| k.device_id == self.device_id && !std::ptr::eq(*k, self));
        let Some(k) = same else {
            return kt_engine::ahead_by_bytes(self, plan, keeper, buf);
        };
        self.yield_to_display();
        let (complete, kept, sub, queue) = {
            let _hold = crate::holds::within(self.role(), "ahead");
            let _gate = self.compiled.gl_gate();
            let _frame = self.compiled.frame();
            let cold = crate::compiled::cold_draws();
            let mut g = self.locked();
            let (complete, kept, sub) = g.guarded(|g| g.ahead_tex(plan))?;
            g.last_stages.cold = (crate::compiled::cold_draws() - cold) as u32;
            (complete, kept, sub, g.queue.clone())
        };
        let done = Arc::new(std::sync::atomic::AtomicBool::new(sub.is_none()));
        if sub.is_some() {
            let flag = done.clone();
            queue.on_submitted_work_done(move || {
                flag.store(true, std::sync::atomic::Ordering::Release)
            });
        }
        // the keeper's lock is taken with this engine's released: its present never waits for ours
        let kept = kept.and_then(|(key, tex)| k.keep_tex(key, tex).then_some(key));
        Ok(Ahead { complete, kept, done: Some(done) })
    }

    fn execute_into(&self, plan: &FramePlan<'_>, out: &mut Vec<u8>) -> Result<bool, GpuExecError> {
        self.yield_to_display();
        let _hold = crate::holds::within(self.role(), "execute_into");
        let _gate = self.compiled.gl_gate();
        let _frame = self.compiled.frame();
        let cold = crate::compiled::cold_draws();
        let mut g = self.locked();
        let r = g.guarded(|g| g.execute(plan, out, true, false));
        g.last_stages.cold = (crate::compiled::cold_draws() - cold) as u32;
        r
    }

    fn execute_once(&self, plan: &FramePlan<'_>, out: &mut Vec<u8>) -> Result<bool, GpuExecError> {
        self.yield_to_display();
        let _hold = crate::holds::within(self.role(), "execute_once");
        let _gate = self.compiled.gl_gate();
        let _frame = self.compiled.frame();
        let mut g = self.locked();
        // an export's frame: its runs in the settled form (gpu-leftovers D3)
        g.settled = true;
        let r = g.guarded(|g| g.execute(plan, out, false, true));
        g.settled = false;
        r
    }

    /// The follow pass's door (wand-follow D9.1): `resolve_plan` and the same `wand_read` the live plan's nest goes
    /// through — nothing of a frame's memo, timer piece or readback ring: one submission and its wait.
    fn wand_picture(
        &self,
        plan: &FramePlan<'_>,
        id: u64,
    ) -> Result<Option<kt_fx::wand::WandPicture>, GpuExecError> {
        // the wand's contours read the composite's BYTES (magic-wand-mask D3): the deep form's
        // contours read the SDR rendition — the display's tone map is a later stage
        if plan.deep {
            return Err(GpuExecError::Unsupported(
                "a deep plan: the wand's contours read the composite's bytes in the deep form, not in this build".into(),
            ));
        }
        self.yield_to_display();
        let _hold = crate::holds::within(self.role(), "wand_picture");
        let _gate = self.compiled.gl_gate();
        let _frame = self.compiled.frame();
        let mut g = self.locked();
        g.guarded(|g| {
            let (jobs, complete) = g.resolve_plan(plan)?;
            if !complete {
                return Ok(None);
            }
            let pic = g.wand_read(&jobs, (plan.out_w, plan.out_h), id)?;
            WAND_PICTURES.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            Ok(Some(pic))
        })
    }

    fn execute_held(&self, plan: &FramePlan<'_>) -> Result<HeldOut, GpuExecError> {
        let _hold = crate::holds::within(self.role(), "execute_held");
        let _gate = self.compiled.gl_gate();
        let _frame = self.compiled.frame();
        let mut g = self.locked();
        if g.held.is_none() {
            return Ok(HeldOut::Unsupported);
        }
        // `execute_once`'s form: the settled runs (gpu-leftovers D3), so the bytes are its bytes
        g.settled = true;
        let r = g.guarded(|g| g.execute_held(plan));
        g.settled = false;
        r
    }

    fn info(&self) -> &GpuBackendInfo {
        &self.info
    }

    fn last_cost(&self) -> kt_fx::video::FrameCost {
        self.locked().last_cost
    }

    fn last_stages(&self) -> GpuStages {
        self.locked().last_stages
    }

    fn last_device_ns(&self) -> u64 {
        let g = self.locked();
        g.timer.last_frame(g.readback_role())
    }

    fn can_present(&self) -> bool {
        true
    }

    fn present(&self, plan: &FramePlan<'_>, o: PresentOptions) -> Result<bool, GpuExecError> {
        self.yield_to_display();
        let _hold = crate::holds::within(self.role(), "present");
        let _gate = self.compiled.gl_gate();
        let _frame = self.compiled.frame();
        let cold = crate::compiled::cold_draws();
        let mut g = self.locked();
        let r = g.guarded(|g| g.present(plan, o));
        g.last_stages.cold = (crate::compiled::cold_draws() - cold) as u32;
        let target = g.display.as_ref().map(|d| DisplayTarget {
            view: d.view.clone(),
            size: (d.w, d.h),
            generation: g.display_generation,
        });
        let glow = g.glow.as_ref().map(|t| t.view.clone());
        *self.shown.lock().unwrap() = (target, glow);
        r
    }

    fn wait_presented(&self) {
        let _hold = crate::holds::within(self.role(), "wait_presented");
        let _gate = self.compiled.gl_gate();
        let (device, queue, expect) = {
            let g = self.locked();
            (g.device.clone(), g.queue.clone(), g.timer.last_frame(Role::Preview))
        };
        // gpu-arbiter D8: a blocking wait would hold the device's lock against the window's present
        // (the surface takes it for writing), and a 1 ms poll was row 272. The frame's work-done
        // callback wakes the wait: any submission on the device (the UI's own frame) runs the maintain
        // that fires it. Between those, a non-blocking check after the device time the timer measured
        // for the last frame, then at waits that grow from a quarter of it: a few checks a frame.
        let done = Arc::new((Mutex::new(false), std::sync::Condvar::new()));
        let flag = done.clone();
        queue.on_submitted_work_done(move || {
            *flag.0.lock().unwrap_or_else(|e| e.into_inner()) = true;
            flag.1.notify_all();
        });
        let mut waits = present_waits(expect);
        let mut wait = waits.next().unwrap_or_default();
        loop {
            {
                let g = done.0.lock().unwrap_or_else(|e| e.into_inner());
                let (g, _) =
                    done.1.wait_timeout_while(g, wait, |d| !*d).unwrap_or_else(|e| e.into_inner());
                if *g {
                    return;
                }
            }
            PRESENT_CHECKS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            if device.poll(wgpu::PollType::Poll).is_err() {
                return;
            }
            if *done.0.lock().unwrap_or_else(|e| e.into_inner()) {
                return;
            }
            wait = waits.next().unwrap_or_default();
        }
    }

    fn finish_present(&self) {
        let _hold = crate::holds::within(self.role(), "finish_present");
        let _gate = self.compiled.gl_gate();
        let device = self.locked().device.clone();
        let _ = crate::wait_all(&device);
    }

    fn present_key(&self, plan: &FramePlan<'_>) -> Option<u64> {
        Some(plan_key(plan))
    }

    fn holds(&self, key: u64) -> bool {
        self.locked().present_memo.holds(key)
    }

    fn present_kept(&self, key: u64, o: PresentOptions) -> bool {
        self.yield_to_display();
        let _hold = crate::holds::within(self.role(), "present_kept");
        let _gate = self.compiled.gl_gate();
        let _frame = self.compiled.frame();
        let mut g = self.locked();
        // an error in the replay shows nothing, as a miss does; the next composed frame reports it
        if !g.guarded(|g| Ok(g.present_kept(key, o))).unwrap_or(false) {
            return false;
        }
        let target = g.display.as_ref().map(|d| DisplayTarget {
            view: d.view.clone(),
            size: (d.w, d.h),
            generation: g.display_generation,
        });
        let glow = g.glow.as_ref().map(|t| t.view.clone());
        *self.shown.lock().unwrap() = (target, glow);
        true
    }

    fn warming(&self) -> bool {
        self.compiled.warming()
    }

    fn read_kept(&self, key: u64, out: &mut Vec<u8>) -> Option<(u32, u32)> {
        self.yield_to_display();
        let _hold = crate::holds::within(self.role(), "read_kept");
        let _gate = self.compiled.gl_gate();
        let mut g = self.locked();
        g.guarded(|g| {
            let Some((tex, w, h)) = g.present_memo.get_texture(key) else { return Ok(None) };
            g.read_kept(&tex, w, h, out)?;
            Ok(Some((w, h)))
        })
        .ok()
        .flatten()
    }

    fn keep(&self, key: u64, w: u32, h: u32, rgba: &[u8]) {
        let _hold = crate::holds::within(self.role(), "keep");
        let _gate = self.compiled.gl_gate();
        self.locked().keep(key, w, h, rgba);
    }

    fn keep_loop(&self, moments: Option<usize>) {
        let _gate = self.compiled.gl_gate();
        let mut g = self.locked();
        let Inner { present_memo, pool, .. } = &mut *g;
        present_memo.keep_loop(moments);
        // a smaller want is its own: no hook tells it, it drops what it may no longer hold now
        present_memo.evict_to_cap(pool);
    }

    fn readback_depth(&self, w: u32, h: u32) -> usize {
        ring_depth(w, h)
    }

    fn readback_depth_yuv(&self, w: u32, h: u32, layout: &kt_engine::yuv::YuvLayout) -> usize {
        let (_, _, th) = yuv_target(layout, w, h);
        if th > self.locked().max_dim {
            0
        } else {
            ring_depth_bytes(layout.frame_bytes(w, h) as u64)
        }
    }

    fn submit_yuv(
        &self,
        plan: &FramePlan<'_>,
        layout: &kt_engine::yuv::YuvLayout,
    ) -> Result<u64, GpuExecError> {
        self.yield_to_display();
        let _hold = crate::holds::within(self.role(), "submit");
        let _gate = self.compiled.gl_gate();
        self.locked().guarded(|g| g.submit_as(plan, Out::Planes(layout)))
    }

    fn surface_depth(&self) -> usize {
        SURFACE_RING
    }

    fn submit_surface(
        &self,
        plan: &FramePlan<'_>,
        layout: &kt_engine::yuv::YuvLayout,
        surface: &kt_engine::surface::Imported,
    ) -> Result<u64, GpuExecError> {
        self.surface_frame(plan, layout, surface, false)
    }

    fn submit_surface_measured(
        &self,
        plan: &FramePlan<'_>,
        layout: &kt_engine::yuv::YuvLayout,
        surface: &kt_engine::surface::Imported,
    ) -> Result<u64, GpuExecError> {
        self.surface_frame(plan, layout, surface, true)
    }
    fn takes_surfaces(&self) -> Result<(), String> {
        if crate::surface::copies() {
            return Ok(());
        }
        let (info, features) = self.with_device(|d, _| (d.adapter_info(), d.features()));
        crate::surface::takes(&info, features)
    }

    fn surface_card(&self, node: &str) -> Result<String, String> {
        if crate::surface::copies() {
            return Ok("a copy".into());
        }
        crate::surface::same_card(
            &self.with_device(|d, _| d.adapter_info()),
            crate::surface::pci_of(node).as_deref(),
        )
    }

    fn import_surface(
        &self,
        surface: &kt_engine::surface::DmaBuf,
    ) -> Result<kt_engine::surface::Imported, String> {
        let _hold = crate::holds::within(self.role(), "import surface");
        let _gate = self.compiled.gl_gate();
        let mut why = Ok(());
        let got = self.locked().guarded(|g| match crate::surface::import(&g.device, surface) {
            Ok(s) => Ok(s),
            Err(e) => {
                why = Err(e);
                Err(GpuExecError::Unsupported("the surface".into()))
            }
        });
        why?;
        Ok(Arc::new(got.map_err(|e| format!("the surface is not imported: {e:?}"))?))
    }

    fn draw_surface(
        &self,
        rgba: &[u8],
        layout: &kt_engine::yuv::YuvLayout,
        surface: &kt_engine::surface::Imported,
    ) -> Result<(), GpuExecError> {
        let s = surface_of(layout, surface)?;
        let _hold = crate::holds::within(self.role(), "draw surface");
        let _gate = self.compiled.gl_gate();
        self.locked().guarded(|g| g.draw_surface(rgba, layout, &s))
    }

    /// A frame worker's or the serial export's frame as planes made on this device (export-host-copy
    /// D3): a submission of its own, collected at once; with frames of the ring in flight (another
    /// caller's), the reference over the RGBA instead — the same bytes.
    fn execute_once_yuv(
        &self,
        plan: &FramePlan<'_>,
        layout: &kt_engine::yuv::YuvLayout,
        out: &mut Vec<u8>,
    ) -> Result<bool, GpuExecError> {
        let (idle, max_dim) = {
            let g = self.locked();
            (g.in_flight.is_empty(), g.max_dim)
        };
        let (_, _, th) = yuv_target(layout, plan.out_w, plan.out_h);
        if !idle || th > max_dim {
            let mut rgba = Vec::new();
            let c = self.execute_once(plan, &mut rgba)?;
            if rgba.is_empty() {
                out.clear();
            } else {
                kt_engine::yuv::convert(layout, &rgba, plan.out_w, plan.out_h, out);
            }
            return Ok(c);
        }
        let ticket = self.submit_yuv(plan, layout)?;
        self.collect(ticket, out)
    }

    fn done(&self, ticket: u64) -> bool {
        let _hold = crate::holds::within(self.role(), "done");
        let _gate = self.compiled.gl_gate();
        self.locked().done(ticket)
    }

    fn submit(&self, plan: &FramePlan<'_>) -> Result<u64, GpuExecError> {
        self.yield_to_display();
        let _hold = crate::holds::within(self.role(), "submit");
        let _gate = self.compiled.gl_gate();
        self.locked().guarded(|g| g.submit(plan))
    }

    fn collect(&self, ticket: u64, out: &mut Vec<u8>) -> Result<bool, GpuExecError> {
        let _hold = crate::holds::within(self.role(), "collect");
        let _gate = self.compiled.gl_gate();
        self.locked().guarded(|g| g.collect(ticket, out))
    }
}

impl GpuFxEngine {
    /// A frame drawn into an encoder's surface, reduced for the picture checks with `measure`.
    fn surface_frame(
        &self,
        plan: &FramePlan<'_>,
        layout: &kt_engine::yuv::YuvLayout,
        surface: &kt_engine::surface::Imported,
        measure: bool,
    ) -> Result<u64, GpuExecError> {
        let s = surface_of(layout, surface)?;
        self.yield_to_display();
        let _hold = crate::holds::within(self.role(), "submit");
        let _gate = self.compiled.gl_gate();
        let mut g = self.locked();
        let before = g.in_flight.len();
        let r = g.guarded(|g| g.submit_as(plan, Out::Surface(layout, &s, measure)));
        // refused after it was put in the ring: nobody will collect it
        if r.is_err() {
            g.in_flight.truncate(before);
        }
        r
    }

    /// Run `f` on this engine's device, past its gate (tests, the proof of a surface).
    pub(crate) fn with_device<R>(&self, f: impl FnOnce(&wgpu::Device, &wgpu::Queue) -> R) -> R {
        let _gate = self.compiled.gl_gate();
        let (d, q) = {
            let g = self.locked();
            (g.device.clone(), g.queue.clone())
        };
        f(&d, &q)
    }
}

impl Drop for GpuFxEngine {
    /// The frame state's textures and buffers are destroyed past the device's gate: on GL wgpu-hal
    /// takes the context lock for each, and a call of ours stalled there for six seconds made the
    /// releasing thread panic — a project's engine released on `app-drop`, a test's at its end beside
    /// another's hold (found-defects 683, t2748). The last reference is never dropped by a thread inside
    /// this device's gate: every gated call runs on a reference its caller keeps.
    fn drop(&mut self) {
        let _gate = self.compiled.gl_gate();
        // on a CPU adapter the frame state's pipelines and textures go inside the LLVM gate (found-defects 1187)
        let _llvm = self.compiled.llvm();
        // SAFETY: dropped once, here; nothing reads `inner` after
        unsafe { std::mem::ManuallyDrop::drop(&mut self.inner) };
    }
}

impl Inner {
    /// The role of this device, as `holds` names it.
    fn role(&self) -> &'static str {
        if self.keeps_bytes {
            crate::errors::role::PREVIEW
        } else if self.surface {
            crate::errors::role::DISPLAY
        } else {
            crate::errors::role::HEADLESS
        }
    }

    /// The pass timer's role of a read-back frame: the preview's on the preview's own devices (the
    /// one off the window's on GL, or the window's under `KT_PREVIEW_READBACK`), else offline
    /// (gl-record-preview).
    fn readback_role(&self) -> Role {
        if self.keeps_bytes || self.surface || self.makes_preview {
            Role::Preview
        } else {
            Role::Offline
        }
    }

    /// Run a frame's work inside error scopes of this device: a wgpu error it raises is its
    /// `GpuExecError::Validation` (the poisoning contract), never the process's panic
    /// (gpu-errors-survive).
    fn guarded<T>(
        &mut self,
        f: impl FnOnce(&mut Inner) -> Result<T, GpuExecError>,
    ) -> Result<T, GpuExecError> {
        // the flag first (video-device-recovery D1): a device the callback declared lost is answered
        // before wgpu is called — on a really lost device wgpu's poll panics, and one panic per frame
        // is not a state of the program. The key is the device's own address (`Arc::as_ptr`).
        let key = std::sync::Arc::as_ptr(&self.device) as usize as u64;
        if let Some(_loss) = crate::errors::lost_by_key(key) {
            return Err(GpuExecError::DeviceLost);
        }
        let device = self.device.clone();
        crate::errors::scoped(&device, || f(self))
    }

    /// `execute` without the wait (export-throughput D5): the same resolve, the same passes, the
    /// copy into the ring's staging buffer, the map requested — and back to the caller. The
    /// readback memo is neither asked nor filled: an export composes every moment once, and the
    /// memo's copy of each 1080p frame (8 MB) was pure cost.
    fn submit(&mut self, plan: &FramePlan<'_>) -> Result<u64, GpuExecError> {
        self.submit_as(plan, Out::Rgba)
    }

    /// `submit`, the frame read back as RGBA or, with `planes`, converted on the device after the
    /// composite and read back as the layout's packed planes (export-host-copy D3), or drawn into an
    /// encoder's surface and not read back at all (export-into-surface D3).
    fn submit_as(&mut self, plan: &FramePlan<'_>, to: Out<'_>) -> Result<u64, GpuExecError> {
        // the export's form machinery (the readback into planes, the surface) is the 8-bit
        // one; the deep export is 5.6's stage (hdr-sources-to-sdr D14)
        if plan.deep {
            return Err(GpuExecError::Unsupported(
                "a deep plan: the export's 16-bit path is not in this build".into(),
            ));
        }
        let (ow, oh) = (plan.out_w, plan.out_h);
        let planes = match to {
            Out::Planes(l) => Some(l),
            _ => None,
        };
        if ow > self.max_dim || oh > self.max_dim {
            return Err(GpuExecError::TooLarge { w: ow, h: oh });
        }
        let depth = match to {
            Out::Planes(l) => ring_depth_bytes(l.frame_bytes(ow, oh) as u64),
            Out::Surface(_, s, _) if (s.w, s.h) != (ow, oh) => {
                return Err(GpuExecError::Refused {
                    what: "slot",
                    text: format!("a surface of {}×{} for a frame of {ow}×{oh}", s.w, s.h),
                });
            }
            Out::Surface(..) => SURFACE_RING,
            Out::Rgba => ring_depth(ow, oh),
        };
        if self.in_flight.len() >= depth {
            return Err(GpuExecError::Refused {
                what: "slot",
                text: "readback ring full: collect before submitting".into(),
            });
        }
        let ticket = self.next_ticket;
        self.next_ticket += 1;
        self.last_cost = Default::default();
        // the submit's stages, as `execute_once` reports them (render-speed D2): the export's compose
        // thread reads them after the call, and `collect` reports the wait and the copy
        self.last_stages = Default::default();
        let mark = Instant::now();
        let upload_before = (self.upload.spent_ns, self.upload.spent_bytes);
        self.upload.begin_frame();
        self.binds.begin_frame();
        self.last_runs = Default::default();
        // the export's ring: its runs in the settled form (gpu-leftovers D3)
        self.settled = true;
        let resolved = self.resolve_plan(plan);
        self.settled = false;
        let (jobs, complete) = resolved?;
        for j in &jobs {
            self.last_cost.add(j.cost());
        }
        // an empty plan is a black frame: nothing to run where nothing is drawn into
        if jobs.is_empty() && !matches!(to, Out::Surface(..)) {
            self.in_flight.push_back(InFlight {
                ticket,
                slot: usize::MAX,
                complete,
                gpu: None,
                out_w: ow,
                out_h: oh,
                planes: planes.copied(),
                drawn: None,
            });
            return Ok(ticket);
        }
        // the conversion pass takes one uniform slot, the picture checks' reduction another
        let total: u32 = jobs.iter().map(|j| j.slot_units()).sum::<u32>()
            + !matches!(to, Out::Rgba) as u32
            + match to {
                Out::Surface(_, _, true) => check_steps(ow, oh).len() as u32,
                _ => 0,
            };
        if total > self.arena_slots {
            let slots = total.next_power_of_two();
            crate::created();
            self.arena = self.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("kt-gpu uniforms"),
                size: SLOT * slots as u64,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            self.arena_slots = slots;
            self.binds.clear();
        }
        self.slot = 0;
        let meta = frame_meta(&jobs, (ow, oh));
        self.harvest();
        self.timer.begin();
        self.piece =
            Some(crate::arbiter::Piece::begin(&self.arb, self.timer.last_frame(Role::Export)));
        let mut enc = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("kt-gpu") });
        let result = self.encode_jobs(&mut enc, &jobs, ow, oh, plan.deep);
        if let Out::Surface(l, s, measure) = to {
            let check = if measure {
                self.reduce_for_checks(&mut enc, &result, ow, oh)
            } else {
                usize::MAX
            };
            return self.submit_surface_frame(
                enc,
                result,
                l,
                s,
                ticket,
                complete,
                check,
                meta,
                (mark, upload_before),
            );
        }
        // the encoder's planes made here, after the composite (export-host-copy D3): a word texture
        // of the packed bytes, copied into the slot instead of the composite
        let words = planes.map(|l| {
            let (_, tw, th) = yuv_target(l, ow, oh);
            let t = self.pool.acquire(&self.device, tw, th);
            let dummy = self.dummy.view.clone();
            self.pass(
                &mut enc,
                Pipe::Yuv,
                &t.view,
                &result.view,
                &dummy,
                &dummy,
                yuv_uniform(l, ow, oh),
            );
            t
        });
        self.timer.end(&mut enc, Role::Export, meta);
        let (copy_w, copy_h) = match &words {
            Some(t) => (t.w, t.h),
            None => (ow, oh),
        };
        let padded_bpr = (copy_w * 4).next_multiple_of(256);
        let i = (0..depth)
            .find(|i| !self.in_flight.iter().any(|f| f.slot == *i))
            .expect("fewer frames in flight than the depth leave a slot free");
        let fits = matches!(&self.ring[i], Some(r) if r.bpr == padded_bpr && r.w == copy_w && r.h == copy_h);
        if !fits {
            crate::created();
            self.ring[i] = Some(RingSlot {
                buf: self.device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("kt-gpu readback ring"),
                    size: padded_bpr as u64 * copy_h as u64,
                    usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
                    mapped_at_creation: false,
                }),
                bpr: padded_bpr,
                w: copy_w,
                h: copy_h,
                mapped: Default::default(),
            });
            let bytes: u64 = self.ring.iter().flatten().map(|r| r.buf.size()).sum();
            self.ring_account
                .get_or_insert_with(|| kt_time::mem::open(kt_time::mem::Tenant::Readback, 0))
                .set(bytes);
        }
        let slot = self.ring[i].as_ref().unwrap();
        enc.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo {
                texture: words.as_ref().map_or(&result.texture, |t| &t.texture),
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyBufferInfo {
                buffer: &slot.buf,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(padded_bpr),
                    rows_per_image: Some(copy_h),
                },
            },
            wgpu::Extent3d { width: copy_w, height: copy_h, depth_or_array_layers: 1 },
        );
        kt_time::work::bump(kt_time::work::Work::DeviceSubmit);
        self.staged.flush(&self.queue, &self.arena);
        let submit = Instant::now();
        let sub = {
            let _h = crate::holds::hold(self.role(), "submit");
            self.queue.submit([enc.finish()])
        };
        self.last_stages.submit_ns = submit.elapsed().as_nanos() as u64;
        if let Some(p) = self.piece.take() {
            p.end(&self.device, &self.queue, sub.clone(), self.surface);
        }
        self.timer.submitted(&self.queue, Role::Export, meta);
        self.last_stages.upload_ns = self.upload.spent_ns - upload_before.0;
        self.last_stages.upload_bytes = self.upload.spent_bytes - upload_before.1;
        self.last_stages.encode_ns =
            (mark.elapsed().as_nanos() as u64).saturating_sub(self.last_stages.upload_ns);
        *slot.mapped.lock().unwrap() = None;
        let mapped = slot.mapped.clone();
        slot.buf.slice(..).map_async(wgpu::MapMode::Read, move |r| {
            *mapped.lock().unwrap() = Some(r.is_ok());
        });
        // the accumulator goes back to the pool: a later frame writing it is ordered after this
        // copy on the one queue
        self.pool.release(result);
        if let Some(t) = words {
            self.pool.release(t);
        }
        self.in_flight.push_back(InFlight {
            ticket,
            slot: i,
            complete,
            gpu: Some(sub),
            out_w: ow,
            out_h: oh,
            planes: planes.copied(),
            drawn: None,
        });
        Ok(ticket)
    }

    /// The end of a frame drawn into an encoder's surface: luma, chroma, one submission.
    #[allow(clippy::too_many_arguments)]
    fn submit_surface_frame(
        &mut self,
        mut enc: wgpu::CommandEncoder,
        result: Tex,
        l: &kt_engine::yuv::YuvLayout,
        s: &Arc<crate::surface::Surface>,
        ticket: u64,
        complete: bool,
        check: usize,
        meta: crate::pass_time::FrameMeta,
        (mark, upload_before): (Instant, (u64, u64)),
    ) -> Result<u64, GpuExecError> {
        let around = crate::surface::barriers(&self.device, s)
            .map_err(|_| GpuExecError::Unsupported("the surface's barriers are not recorded".into()))?;
        self.plane_passes(&mut enc, &result.view, l, s);
        self.timer.end(&mut enc, Role::Export, meta);
        kt_time::work::bump(kt_time::work::Work::DeviceSubmit);
        self.staged.flush(&self.queue, &self.arena);
        let submit = Instant::now();
        let sub = {
            let _h = crate::holds::hold(self.role(), "submit");
            let frame = enc.finish();
            match around {
                Some([acquire, release]) => self.queue.submit([acquire, frame, release]),
                None => self.queue.submit([frame]),
            }
        };
        self.last_stages.submit_ns = submit.elapsed().as_nanos() as u64;
        if let Some(p) = self.piece.take() {
            p.end(&self.device, &self.queue, sub.clone(), self.surface);
        }
        self.timer.submitted(&self.queue, Role::Export, meta);
        self.last_stages.upload_ns = self.upload.spent_ns - upload_before.0;
        self.last_stages.upload_bytes = self.upload.spent_bytes - upload_before.1;
        self.last_stages.encode_ns =
            (mark.elapsed().as_nanos() as u64).saturating_sub(self.last_stages.upload_ns);
        let done = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let tell = done.clone();
        self.queue
            .on_submitted_work_done(move || tell.store(true, std::sync::atomic::Ordering::Release));
        self.pool.release(result);
        if let Some(c) = self.checks.get(check).and_then(|c| c.as_ref()) {
            *c.mapped.lock().unwrap() = None;
            let mapped = c.mapped.clone();
            c.buf
                .slice(..)
                .map_async(wgpu::MapMode::Read, move |r| *mapped.lock().unwrap() = Some(r.is_ok()));
        }
        let (out_w, out_h) = (s.w, s.h);
        self.in_flight.push_back(InFlight {
            ticket,
            slot: check,
            complete,
            gpu: Some(sub),
            out_w,
            out_h,
            planes: None,
            drawn: Some((done, s.clone())),
        });
        Ok(ticket)
    }

    /// A picture of the caller's through the very end a composed frame takes, waited for: the proof's
    /// (export-into-surface D6), and a frame composed again.
    fn draw_surface(
        &mut self,
        rgba: &[u8],
        l: &kt_engine::yuv::YuvLayout,
        s: &Arc<crate::surface::Surface>,
    ) -> Result<(), GpuExecError> {
        if rgba.len() != (s.w * s.h * 4) as usize {
            return Err(GpuExecError::Refused {
                what: "copy",
                text: "a picture of another size than the surface".into(),
            });
        }
        let src = self.pool.acquire(&self.device, s.w, s.h);
        self.queue.write_texture(
            src.texture.as_image_copy(),
            rgba,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(s.w * 4),
                rows_per_image: Some(s.h),
            },
            wgpu::Extent3d { width: s.w, height: s.h, depth_or_array_layers: 1 },
        );
        let ticket = self.next_ticket;
        self.next_ticket += 1;
        self.last_stages = Default::default();
        self.binds.begin_frame();
        self.slot = 0;
        let meta = crate::pass_time::FrameMeta { out: (s.w, s.h), ..Default::default() };
        self.timer.begin();
        self.piece =
            Some(crate::arbiter::Piece::begin(&self.arb, self.timer.last_frame(Role::Export)));
        let enc = self.device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("kt-gpu proof"),
        });
        let spent = (self.upload.spent_ns, self.upload.spent_bytes);
        self.submit_surface_frame(
            enc,
            src,
            l,
            s,
            ticket,
            true,
            usize::MAX,
            meta,
            (Instant::now(), spent),
        )?;
        // not one of the ring's: waited for here, whatever is in flight before it
        let sub = self.in_flight.pop_back().and_then(|f| f.gpu);
        self.device.poll(wgpu::PollType::Wait { submission_index: sub, timeout: None }).map_err(
            |_| GpuExecError::Refused {
                what: "wait",
                text: "the wait after the submission was refused".into(),
            },
        )?;
        s.copy_out(&self.device, &self.queue).map_err(|e| GpuExecError::Refused {
            what: "copy",
            text: format!("the surface's copy: {e}"),
        })
    }

    /// The composite reduced to `picture::reduced_size` by the resample pass and copied into a free slot of
    /// `checks` (picture-check D6): the picture checks of a frame drawn into a surface read 36 KB, never the
    /// frame. Its slot; the slots are made at first use and kept, one per surface in flight.
    fn reduce_for_checks(
        &mut self,
        enc: &mut wgpu::CommandEncoder,
        result: &Tex,
        ow: u32,
        oh: u32,
    ) -> usize {
        let (rw, rh) = kt_engine::picture::reduced_size(ow, oh);
        let i = (0..self.checks.len())
            .find(|i| !self.in_flight.iter().any(|f| f.drawn.is_some() && f.slot == *i))
            .expect("fewer surfaces in flight than the ring leave a slot free");
        let bpr = (rw * 4).next_multiple_of(256);
        if !matches!(&self.checks[i], Some(c) if c.w == rw && c.h == rh) {
            crate::created();
            self.checks[i] = Some(RingSlot {
                buf: self.device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("kt-gpu picture checks"),
                    size: bpr as u64 * rh as u64,
                    usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
                    mapped_at_creation: false,
                }),
                bpr,
                w: rw,
                h: rh,
                mapped: Default::default(),
            });
        }
        // an AREA mean: exact halvings (a bilinear tap at a ratio of 2 is the mean of a 2×2 cell), then one step
        // under a ratio of 2 whose taps touch every pixel left. A single resample at 15:1 read one pixel of 225, and
        // a cursor or a typed word between the sample points made changing frames hash equal (spec-features' review)
        let dummy = self.dummy.view.clone();
        let (mut w, mut h) = (ow, oh);
        let mut held: Option<Tex> = None;
        for (tw, th) in check_steps(ow, oh) {
            let t = self.pool.acquire(&self.device, tw, th);
            let u = UniformData {
                u: [tw, th, w, h, 0, 0, 0, 0],
                f: [0.0, 0.0, w as f32, h as f32, 0.0, 0.0, 0.0, 0.0],
                ..Default::default()
            };
            let src = held.as_ref().map_or_else(|| result.view.clone(), |s| s.view.clone());
            self.pass(enc, Pipe::Resample, &t.view, &src, &dummy, &dummy, u);
            if let Some(s) = held.replace(t) {
                self.pool.release(s);
            }
            (w, h) = (tw, th);
        }
        let t = held.expect("at least one step");
        let c = self.checks[i].as_ref().unwrap();
        enc.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo {
                texture: &t.texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyBufferInfo {
                buffer: &c.buf,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(bpr),
                    rows_per_image: Some(rh),
                },
            },
            wgpu::Extent3d { width: rw, height: rh, depth_or_array_layers: 1 },
        );
        self.pool.release(t);
        i
    }

    /// The composite `src` as luma and chroma of `s`. No cut point inside: the two draws and what stands
    /// around them are one submission.
    fn plane_passes(
        &mut self,
        enc: &mut wgpu::CommandEncoder,
        src: &wgpu::TextureView,
        l: &kt_engine::yuv::YuvLayout,
        s: &crate::surface::Surface,
    ) {
        let offset = self.slot as u64 * SLOT;
        debug_assert!(self.slot < self.arena_slots, "uniform arena overflow");
        self.slot += 1;
        self.stage(offset, &yuv_uniform(l, s.w, s.h).bytes());
        let dummy = self.dummy.view.clone();
        let bg = self.bind_main(src, &dummy, &dummy);
        let pipes = self.c.plane_pipes();
        for (pipe, target) in pipes.iter().zip([&s.y, &s.uv]) {
            crate::surface::draw(
                enc,
                pipe,
                &bg,
                offset as u32,
                target,
                self.timer.pass(PassLabel::Fixed("yuv")),
            );
        }
    }

    /// Has the device finished `ticket` (export-readback D1)? A non-blocking poll, then its map's
    /// verdict; a frame not in flight (or an empty plan) is done.
    fn done(&mut self, ticket: u64) -> bool {
        let Some(f) = self.in_flight.iter().find(|f| f.ticket == ticket) else { return true };
        if f.gpu.is_none() {
            return true;
        }
        if let Some((d, _)) = f.drawn.clone() {
            let done = || d.load(std::sync::atomic::Ordering::Acquire);
            if !done() {
                let _h = crate::holds::hold(self.role(), "poll");
                let _ = self.device.poll(wgpu::PollType::Poll);
            }
            return done();
        }
        let slot = f.slot;
        let Some(r) = self.ring[slot].as_ref() else { return true };
        if r.mapped.lock().unwrap().is_some() {
            return true;
        }
        {
            let _h = crate::holds::hold(self.role(), "poll");
            let _ = self.device.poll(wgpu::PollType::Poll);
        }
        self.ring[slot].as_ref().is_none_or(|r| r.mapped.lock().unwrap().is_some())
    }

    /// Wait for the OLDEST submitted frame and copy it out — the bytes `execute` returns.
    fn collect(&mut self, ticket: u64, out: &mut Vec<u8>) -> Result<bool, GpuExecError> {
        let Some(f) = self.in_flight.pop_front() else {
            return Err(GpuExecError::Refused { what: "wait", text: "nothing submitted".into() });
        };
        if f.ticket != ticket {
            return Err(GpuExecError::Refused {
                what: "wait",
                text: format!("collect {ticket}, the oldest is {}", f.ticket),
            });
        }
        let n = (f.out_w as usize) * (f.out_h as usize) * 4;
        self.last_stages = Default::default();
        let Some(sub) = f.gpu else {
            out.clear();
            out.resize(n, 0);
            // an empty plan is a black frame: its planes are the black frame's (export-host-copy D3)
            if let Some(l) = &f.planes {
                let rgba = std::mem::take(out);
                kt_engine::yuv::convert(l, &rgba, f.out_w, f.out_h, out);
            }
            return Ok(f.complete);
        };
        let mark = Instant::now();
        let waited = {
            let _h = crate::holds::hold(self.role(), "wait");
            self.device.poll(wgpu::PollType::Wait { submission_index: Some(sub), timeout: None })
        };
        waited.map_err(|_| GpuExecError::Refused {
            what: "wait",
            text: "the wait after the submission was refused".into(),
        })?;
        self.last_stages.wait_ns = mark.elapsed().as_nanos() as u64;
        // drawn into an encoder's surface: only the picture checks' reduction comes back, when asked
        if let Some((_, s)) = &f.drawn {
            s.copy_out(&self.device, &self.queue).map_err(|e| GpuExecError::Refused {
                what: "copy",
                text: format!("the surface's copy: {e}"),
            })?;
            out.clear();
            if let Some(c) = self.checks.get(f.slot).and_then(|c| c.as_ref()) {
                if *c.mapped.lock().unwrap() != Some(true) {
                    return Err(GpuExecError::Refused {
                        what: "read",
                        text: "the check slot's map did not stand".into(),
                    });
                }
                {
                    let data =
                        c.buf.slice(..).get_mapped_range().map_err(|_| GpuExecError::Refused {
                            what: "wait",
                            text: "the wait after the submission was refused".into(),
                        })?;
                    for row in 0..c.h as usize {
                        let at = row * c.bpr as usize;
                        out.extend_from_slice(&data[at..at + c.w as usize * 4]);
                    }
                }
                c.buf.unmap();
            }
            self.harvest();
            return Ok(f.complete);
        }
        let mark = Instant::now();
        let slot = self.ring[f.slot].as_ref().ok_or(GpuExecError::Refused {
            what: "read",
            text: "the frame's slot is gone from the ring".into(),
        })?;
        if *slot.mapped.lock().unwrap() != Some(true) {
            return Err(GpuExecError::Refused {
                what: "read",
                text: "the slot's map did not stand".into(),
            });
        }
        out.clear();
        {
            let slice = slot.buf.slice(..);
            let data = slice.get_mapped_range().map_err(|_| GpuExecError::Refused {
                what: "wait",
                text: "the wait after the submission was refused".into(),
            })?;
            match &f.planes {
                // the planes are packed rows of the word texture with no gap: their bytes, in one copy
                Some(l) => out.extend_from_slice(&data[..l.frame_bytes(f.out_w, f.out_h)]),
                None => {
                    out.reserve(n);
                    for row in 0..f.out_h as usize {
                        let s = row * slot.bpr as usize;
                        out.extend_from_slice(&data[s..s + f.out_w as usize * 4]);
                    }
                }
            }
        }
        slot.buf.unmap();
        self.harvest();
        self.last_stages.copy_ns = mark.elapsed().as_nanos() as u64;
        Ok(f.complete)
    }

    /// `present`'s resolve and passes without the display pass (render-ahead D3): the composite texture
    /// comes back to be kept by an engine of the same device, the submission admitted on the ring by
    /// the caller's class and cut as a lower-class frame is, nothing waited for. `(complete, the key and
    /// texture to keep, the submission)`; nothing to keep for an incomplete or empty plan, or when a
    /// run's form moved while it resolved (the key names the form).
    #[allow(clippy::type_complexity)]
    fn ahead_tex(
        &mut self,
        plan: &FramePlan<'_>,
    ) -> Result<(bool, Option<(u64, Tex)>, Option<wgpu::SubmissionIndex>), GpuExecError> {
        let (ow, oh) = (plan.out_w, plan.out_h);
        if ow > self.max_dim || oh > self.max_dim {
            return Err(GpuExecError::TooLarge { w: ow, h: oh });
        }
        self.last_cost = Default::default();
        self.last_stages = Default::default();
        let mark = Instant::now();
        self.makes_preview = true;
        let forms = crate::compiled::forms_revision();
        let key = plan_key(plan);
        // a layer without its frame: nothing of this plan reaches the device (no-partial-picture)
        if plan.starved() {
            return Ok((false, None, None));
        }
        let upload_before = (self.upload.spent_ns, self.upload.spent_bytes);
        self.upload.begin_frame();
        self.binds.begin_frame();
        self.last_runs = Default::default();
        let (jobs, complete) = self.resolve_plan(plan)?;
        if !complete || jobs.is_empty() {
            return Ok((complete, None, None));
        }
        for j in &jobs {
            self.last_cost.add(j.cost());
        }
        let total: u32 = jobs.iter().map(|j| j.slot_units()).sum();
        if total > self.arena_slots {
            let slots = total.next_power_of_two();
            crate::created();
            self.arena = self.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("kt-gpu uniforms"),
                size: SLOT * slots as u64,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            self.arena_slots = slots;
            self.binds.clear();
        }
        self.slot = 0;
        let meta = frame_meta(&jobs, (ow, oh));
        self.harvest();
        self.timer.begin();
        self.piece =
            Some(crate::arbiter::Piece::begin(&self.arb, self.timer.last_frame(Role::Preview)));
        let mut enc = self.device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("kt-gpu ahead"),
        });
        let result = self.encode_jobs(&mut enc, &jobs, ow, oh, false);
        self.timer.end(&mut enc, Role::Preview, meta);
        kt_time::work::bump(kt_time::work::Work::DeviceSubmit);
        self.staged.flush(&self.queue, &self.arena);
        let submit = Instant::now();
        let sub = {
            let _h = crate::holds::hold(self.role(), "submit");
            self.queue.submit([enc.finish()])
        };
        self.last_stages.submit_ns = submit.elapsed().as_nanos() as u64;
        if let Some(p) = self.piece.take() {
            p.end(&self.device, &self.queue, sub.clone(), self.surface);
        }
        self.timer.submitted(&self.queue, Role::Preview, meta);
        self.last_stages.upload_ns = self.upload.spent_ns - upload_before.0;
        self.last_stages.upload_bytes = self.upload.spent_bytes - upload_before.1;
        self.last_stages.encode_ns =
            (mark.elapsed().as_nanos() as u64).saturating_sub(self.last_stages.upload_ns);
        if crate::compiled::forms_revision() != forms {
            // a later frame writing the texture is ordered after this one on the queue
            self.pool.release(result);
            return Ok((true, None, Some(sub)));
        }
        Ok((true, Some((key, result)), Some(sub)))
    }

    /// `execute` that ends in the display target instead of a readback (preview-throughput D2):
    /// the same resolve and passes, then the display pass, and back without waiting. An
    /// incomplete frame is not drawn at all, nor encoded (no-partial-picture): the target keeps what
    /// it holds, and a starved plan stops before its first upload.
    fn present(&mut self, plan: &FramePlan<'_>, o: PresentOptions) -> Result<bool, GpuExecError> {
        let (ow, oh) = (plan.out_w, plan.out_h);
        if ow > self.max_dim || oh > self.max_dim {
            return Err(GpuExecError::TooLarge { w: ow, h: oh });
        }
        self.last_cost = Default::default();
        self.last_stages = Default::default();
        let mark = Instant::now();
        // a composite this memo holds is shown by the display pass alone (cached-range-plays):
        // no upload, no chain, no composite
        let forms = crate::compiled::forms_revision();
        let key = plan_key(plan);
        if self.present_kept(key, o) {
            self.last_stages.encode_ns = mark.elapsed().as_nanos() as u64;
            return Ok(true);
        }
        // a layer without its frame: nothing of this plan reaches the device (no-partial-picture)
        if plan.starved() {
            return Ok(false);
        }
        let upload_before = (self.upload.spent_ns, self.upload.spent_bytes);
        self.upload.begin_frame();
        self.binds.begin_frame();
        self.last_runs = Default::default();
        let (jobs, complete) = self.resolve_plan(plan)?;
        if complete {
            for j in &jobs {
                self.last_cost.add(j.cost());
            }
            // the arena: the jobs plus the display pass and the glow's
            let total: u32 = jobs.iter().map(|j| j.slot_units()).sum::<u32>() + 2;
            if total > self.arena_slots {
                let slots = total.next_power_of_two();
                crate::created();
                self.arena = self.device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("kt-gpu uniforms"),
                    size: SLOT * slots as u64,
                    usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                });
                self.arena_slots = slots;
                self.binds.clear();
            }
            self.slot = 0;
            self.ensure_present_targets(ow, oh, o.glow);
            let display = self.display.as_ref().unwrap().view.clone();
            let meta = frame_meta(&jobs, (ow, oh));
            self.harvest();
            self.timer.begin();
            let mut enc = self
                .device
                .create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("kt-gpu") });
            if jobs.is_empty() {
                // nothing to compose: the empty frame `execute` returns as zeros
                enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: None,
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: &display,
                        depth_slice: None,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                            store: wgpu::StoreOp::Store,
                        },
                    })],
                    depth_stencil_attachment: None,
                    timestamp_writes: self.timer.pass(PassLabel::Fixed("clear")),
                    occlusion_query_set: None,
                    multiview_mask: None,
                });
            } else {
                let result = self.encode_jobs(&mut enc, &jobs, ow, oh, plan.deep);
                // the deep composite is shown through to_sdr (D13.1); the display pass reads it
                // with the deep form's pipeline, the glow's picks the same way
                if plan.deep {
                    self.pass_display_deep(&mut enc, &result.view, &display, (ow, oh), (ow, oh));
                } else {
                    self.pass_display(&mut enc, &result.view, &display, (ow, oh), (ow, oh));
                }
                if o.glow {
                    let glow = self.glow.as_ref().unwrap().view.clone();
                    if plan.deep {
                        self.pass_display_deep(&mut enc, &result.view, &glow, (ow, oh), GLOW_SIZE);
                    } else {
                        self.pass_display(&mut enc, &result.view, &glow, (ow, oh), GLOW_SIZE);
                    }
                }
                // a later frame writing the accumulator is ordered after this one on the queue;
                // a complete one is kept whole for the next lap (cached-range-plays)
                // and only when no run changed its form while it was resolved: the key names the form
                if complete && crate::compiled::forms_revision() == forms {
                    self.last_stages.stored = self.memo_keep(key, result);
                } else {
                    self.pool.release(result);
                }
            }
            self.timer.end(&mut enc, Role::Preview, meta);
            let submit = Instant::now();
            kt_time::work::bump(kt_time::work::Work::DeviceSubmit);
            self.staged.flush(&self.queue, &self.arena);
            // counted on the ring, never admitted (gpu-throughput D1)
            let ns = self.timer.last_frame(Role::Preview);
            let ticket = self.arb.note_display(ns);
            let sub = {
                let _h = crate::holds::hold(self.role(), "submit");
                self.queue.submit([enc.finish()])
            };
            drop(ticket.submitted(&self.device, &self.queue, sub, ns, self.surface));
            self.last_stages.submit_ns = submit.elapsed().as_nanos() as u64;
            self.timer.submitted(&self.queue, Role::Preview, meta);
        }
        self.last_stages.upload_ns = self.upload.spent_ns - upload_before.0;
        self.last_stages.upload_bytes = self.upload.spent_bytes - upload_before.1;
        self.last_stages.encode_ns =
            (mark.elapsed().as_nanos() as u64).saturating_sub(self.last_stages.upload_ns);
        Ok(complete)
    }

    /// Show the composite kept under `key` with the display pass alone; `false` — it is not kept.
    fn present_kept(&mut self, key: u64, o: PresentOptions) -> bool {
        let Some((kept, ow, oh, kept_deep)) = self.present_memo.get(key) else { return false };
        self.last_cost = Default::default();
        self.last_stages = Default::default();
        self.ensure_present_targets(ow, oh, o.glow);
        self.slot = 0;
        let display = self.display.as_ref().unwrap().view.clone();
        let meta = FrameMeta { out: (ow, oh), ..Default::default() };
        self.harvest();
        self.timer.begin();
        let mut enc = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("kt-gpu") });
        if kept_deep {
            self.pass_display_deep(&mut enc, &kept, &display, (ow, oh), (ow, oh));
        } else {
            self.pass_display(&mut enc, &kept, &display, (ow, oh), (ow, oh));
        }
        if o.glow {
            let glow = self.glow.as_ref().unwrap().view.clone();
            if kept_deep {
                self.pass_display_deep(&mut enc, &kept, &glow, (ow, oh), GLOW_SIZE);
            } else {
                self.pass_display(&mut enc, &kept, &glow, (ow, oh), GLOW_SIZE);
            }
        }
        self.timer.end(&mut enc, Role::Preview, meta);
        kt_time::work::bump(kt_time::work::Work::DeviceSubmit);
        self.staged.flush(&self.queue, &self.arena);
        let ns = self.timer.predict(PassLabel::Fixed("display")).unwrap_or(0)
            * if o.glow { 2 } else { 1 };
        let ticket = self.arb.note_display(ns);
        let sub = {
            let _h = crate::holds::hold(self.role(), "submit");
            self.queue.submit([enc.finish()])
        };
        drop(ticket.submitted(&self.device, &self.queue, sub, ns, self.surface));
        self.timer.submitted(&self.queue, Role::Preview, meta);
        self.last_stages.replayed = true;
        true
    }

    /// Keep a composite another device made, as bytes, under `key` (the slow-chain route).
    fn keep(&mut self, key: u64, w: u32, h: u32, rgba: &[u8]) {
        if self.present_memo.holds(key) || rgba.len() != (w * h * 4) as usize || w == 0 || h == 0 {
            return;
        }
        let tex = self.pool.acquire(&self.device, w, h);
        self.queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &tex.texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            rgba,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(w * 4),
                rows_per_image: Some(h),
            },
            wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
        );
        self.memo_keep(key, tex);
    }

    /// Keep a complete composite in the present memo; false — not kept. Past its base on a device
    /// whose memory is its own, the texture the next frame will need instead is created first under
    /// an out-of-memory check: a refusal keeps nothing and bounds the memo (memory-ledger D8).
    /// Read a kept composite back into `out` (tightly packed RGBA), waiting for it.
    fn read_kept(
        &mut self,
        tex: &wgpu::Texture,
        ow: u32,
        oh: u32,
        out: &mut Vec<u8>,
    ) -> Result<(), GpuExecError> {
        let padded_bpr = (ow * 4).next_multiple_of(256);
        let recreate = match &self.staging {
            Some((_, bpr, w, h)) => *bpr != padded_bpr || *w != ow || *h != oh,
            None => true,
        };
        if recreate {
            crate::created();
            self.staging = Some((
                self.device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("kt-gpu staging"),
                    size: (padded_bpr as u64) * (oh as u64),
                    usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
                    mapped_at_creation: false,
                }),
                padded_bpr,
                ow,
                oh,
            ));
        }
        let (staging, _, _, _) = self.staging.as_ref().unwrap();
        let mut enc = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("kt-gpu kept") });
        enc.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo {
                texture: tex,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyBufferInfo {
                buffer: staging,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(padded_bpr),
                    rows_per_image: Some(oh),
                },
            },
            wgpu::Extent3d { width: ow, height: oh, depth_or_array_layers: 1 },
        );
        kt_time::work::bump(kt_time::work::Work::DeviceSubmit);
        let sub = {
            let _h = crate::holds::hold(self.role(), "submit");
            self.queue.submit([enc.finish()])
        };
        let slice = staging.slice(..);
        let (tx, rx) = std::sync::mpsc::channel();
        slice.map_async(wgpu::MapMode::Read, move |r| {
            let _ = tx.send(r);
        });
        let waited = {
            let _h = crate::holds::hold(self.role(), "wait");
            self.device.poll(wgpu::PollType::Wait { submission_index: Some(sub), timeout: None })
        };
        waited.map_err(|_| GpuExecError::Refused {
            what: "wait",
            text: "the wait after the submission was refused".into(),
        })?;
        if !matches!(rx.recv(), Ok(Ok(()))) {
            return Err(GpuExecError::Refused {
                what: "read",
                text: "the map's thread answered an error".into(),
            });
        }
        out.clear();
        out.reserve((ow * oh * 4) as usize);
        {
            let data = slice.get_mapped_range().map_err(|_| GpuExecError::Refused {
                what: "wait",
                text: "the wait after the submission was refused".into(),
            })?;
            for row in 0..oh as usize {
                let s = row * padded_bpr as usize;
                out.extend_from_slice(&data[s..s + ow as usize * 4]);
            }
        }
        staging.unmap();
        Ok(())
    }

    fn memo_keep(&mut self, key: u64, t: Tex) -> bool {
        let refused = std::mem::take(&mut self.refuse_next_growth);
        if (self.memo_guard || refused) && self.present_memo.grows_past_base(t.w, t.h) {
            let scope = self.device.push_error_scope(wgpu::ErrorFilter::OutOfMemory);
            let spare = create_tex(&self.device, t.w, t.h, "kt-gpu transient");
            let failed = pollster::block_on(scope.pop()).is_some();
            if failed || refused {
                drop(spare);
                self.pool.release(t);
                self.present_memo.refuse(&mut self.pool);
                return false;
            }
            self.pool.release(spare);
        }
        self.present_memo.insert(key, t, &mut self.pool)
    }

    /// The display target at the frame's size (a new texture is a new generation for the UI),
    /// and the glow's, and a uniform arena with room for the two display passes.
    fn ensure_present_targets(&mut self, ow: u32, oh: u32, glow: bool) {
        if !self.display.as_ref().is_some_and(|d| (d.w, d.h) == (ow, oh)) {
            self.display = Some(create_display_tex(&self.device, ow, oh, "kt-gpu display"));
            self.display_generation += 1;
        }
        if glow && self.glow.is_none() {
            let (w, h) = GLOW_SIZE;
            self.glow = Some(create_display_tex(&self.device, w, h, "kt-gpu glow"));
        }
    }

    /// The display pass: integer composite → the Rgba8Unorm texture egui samples.
    /// The DEEP display pass (hdr-sources-to-sdr D13.1): `to_sdr` — the tone map, the gamut,
    /// into range, the encode — beside the display's own scale and premultiplied write, into
    /// `Rgba8Unorm`. The same uniforms as the 8-bit display's.
    fn pass_display_deep(
        &mut self,
        enc: &mut wgpu::CommandEncoder,
        src: &wgpu::TextureView,
        target: &wgpu::TextureView,
        (sw, sh): (u32, u32),
        (tw, th): (u32, u32),
    ) {
        let offset = self.slot as u64 * SLOT;
        debug_assert!(self.slot < self.arena_slots, "uniform arena overflow");
        self.slot += 1;
        let u = UniformData { u: [sw, sh, tw, th, 0, 0, 0, 0], ..Default::default() };
        self.stage(offset, &u.bytes());
        let deep = self
            .c
            .deep_pipes()
            .expect("a deep display with no deep pipes: the resolve gates let one through");
        let stub = deep.stub.clone();
        let bg = self.binds.get(
            crate::binds::Layout::MainDeep,
            [Some(src), Some(&stub), Some(&stub)],
            || {
                self.device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: None,
                    layout: &deep.layout,
                    entries: &[
                        wgpu::BindGroupEntry {
                            binding: 0,
                            resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                                buffer: &self.arena,
                                offset: 0,
                                size: wgpu::BufferSize::new(128),
                            }),
                        },
                        wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(src) },
                        wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(&stub) },
                        wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::TextureView(&stub) },
                    ],
                })
            },
        );
        let mut rp = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: None,
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: target,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::DontCare(unsafe { wgpu::LoadOpDontCare::enabled() }),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: self.timer.pass(PassLabel::Fixed(if (tw, th) == GLOW_SIZE {
                "glow deep"
            } else {
                "display deep"
            })),
            occlusion_query_set: None,
            multiview_mask: None,
        });
        rp.set_pipeline(&deep.display);
        rp.set_bind_group(0, &bg, &[offset as u32]);
        rp.draw(0..3, 0..1);
    }

    fn pass_display(
        &mut self,
        enc: &mut wgpu::CommandEncoder,
        src: &wgpu::TextureView,
        target: &wgpu::TextureView,
        (sw, sh): (u32, u32),
        (tw, th): (u32, u32),
    ) {
        let offset = self.slot as u64 * SLOT;
        debug_assert!(self.slot < self.arena_slots, "uniform arena overflow");
        self.slot += 1;
        let u = UniformData { u: [sw, sh, tw, th, 0, 0, 0, 0], ..Default::default() };
        self.stage(offset, &u.bytes());
        let dummy = self.dummy.view.clone();
        let bg = self.bind_main(src, &dummy, &dummy);
        let mut rp = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: None,
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: target,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: self.timer.pass(PassLabel::Fixed(if (tw, th) == GLOW_SIZE {
                "glow"
            } else {
                "display"
            })),
            occlusion_query_set: None,
            multiview_mask: None,
        });
        self.c.drawn(Slot::Display);
        rp.set_pipeline(&self.c.display_pipe);
        rp.set_bind_group(0, &bg, &[offset as u32]);
        rp.draw(0..3, 0..1);
    }

    /// `memo`: ask and fill the readback memo. An export composes every moment once, and the
    /// memo's copy of each frame is pure cost. `partial`: an incomplete frame's bytes are wanted (an
    /// export's last resort); otherwise an incomplete frame leaves `out` empty and stops where it is
    /// known — a starved plan before its first upload, any other after the resolve
    /// (no-partial-picture).
    fn execute(
        &mut self,
        plan: &FramePlan<'_>,
        out: &mut Vec<u8>,
        memo: bool,
        partial: bool,
    ) -> Result<bool, GpuExecError> {
        let (ow, oh) = (plan.out_w, plan.out_h);
        if ow > self.max_dim || oh > self.max_dim {
            return Err(GpuExecError::TooLarge { w: ow, h: oh });
        }
        let forms = crate::compiled::forms_revision();
        let key = memo.then(|| plan_key(plan));
        self.last_cost = Default::default();
        self.last_stages = Default::default();
        let mark = Instant::now();
        if let Some(data) = key.filter(|_| !self.keeps_bytes).and_then(|k| self.readback.get(k)) {
            out.clear();
            out.extend_from_slice(data);
            self.last_stages.copy_ns = mark.elapsed().as_nanos() as u64;
            return Ok(true);
        }
        // the preview off the window's device: a kept moment is read back, nothing composed
        // (cached-range-plays on the bytes path, gl-context-holder D5)
        if let Some(k) = key.filter(|_| self.keeps_bytes)
            && let Some((tex, w, h)) = self.present_memo.get_texture(k)
            && (w, h) == (ow, oh)
        {
            // a deep kept composite is Rgba16Float; its bytes are the SDR rendition's to read
            // — the display's tone map is a later stage
            if plan.deep {
                return Err(GpuExecError::Unsupported(
                    "a deep plan: the kept composite's bytes readback is not in this build".into(),
                ));
            }
            self.read_kept(&tex, ow, oh, out)?;
            self.last_stages.replayed = true;
            self.last_stages.copy_ns = mark.elapsed().as_nanos() as u64;
            return Ok(true);
        }
        if !partial && plan.starved() {
            out.clear();
            return Ok(false);
        }
        let upload_before = (self.upload.spent_ns, self.upload.spent_bytes);

        // --- resolve: presence/size ---
        self.upload.begin_frame();
        self.binds.begin_frame();
        self.last_runs = Default::default();
        let (jobs, complete) = self.resolve_plan(plan)?;
        if !complete && !partial {
            out.clear();
            return Ok(false);
        }
        for j in &jobs {
            self.last_cost.add(j.cost());
        }

        // the readback's bytes are of the plan's FORM (hdr-sources-to-sdr D11): f16, `w·h·8`
        let deep = plan.deep;
        let cpp = if deep { 8usize } else { 4usize };
        let n = (ow as usize) * (oh as usize) * cpp;
        if jobs.is_empty() {
            out.clear();
            out.resize(n, 0);
            return Ok(complete);
        }

        // --- uniform arena for all passes (in slot units: a geometry pass = 4) ---
        let total: u32 = jobs.iter().map(|j| j.slot_units()).sum();
        if total > self.arena_slots {
            let slots = total.next_power_of_two();
            crate::created();
            self.arena = self.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("kt-gpu uniforms"),
                size: SLOT * slots as u64,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            self.arena_slots = slots;
            self.binds.clear();
        }
        self.slot = 0;

        // --- encode ---
        let meta = frame_meta(&jobs, (ow, oh));
        self.harvest();
        self.timer.begin();
        self.piece = Some(crate::arbiter::Piece::begin(
            &self.arb,
            self.timer.last_frame(self.readback_role()),
        ));
        let mut enc = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("kt-gpu") });
        let result = self.encode_jobs(&mut enc, &jobs, ow, oh, plan.deep);
        self.timer.end(&mut enc, self.readback_role(), meta);

        // --- readback ---
        let padded_bpr = (ow * cpp as u32).next_multiple_of(256);
        let need = (padded_bpr as u64) * (oh as u64);
        let recreate = match &self.staging {
            Some((_, bpr, w, h)) => *bpr != padded_bpr || *w != ow || *h != oh,
            None => true,
        };
        if recreate {
            crate::created();
            self.staging = Some((
                self.device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("kt-gpu staging"),
                    size: need,
                    usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
                    mapped_at_creation: false,
                }),
                padded_bpr,
                ow,
                oh,
            ));
        }
        let (staging, _, _, _) = self.staging.as_ref().unwrap();
        enc.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo {
                texture: &result.texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyBufferInfo {
                buffer: staging,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(padded_bpr),
                    rows_per_image: Some(oh),
                },
            },
            wgpu::Extent3d { width: ow, height: oh, depth_or_array_layers: 1 },
        );
        kt_time::work::bump(kt_time::work::Work::DeviceSubmit);
        self.staged.flush(&self.queue, &self.arena);
        let sub = {
            let _h = crate::holds::hold(self.role(), "submit");
            self.queue.submit([enc.finish()])
        };
        if let Some(p) = self.piece.take() {
            p.end(&self.device, &self.queue, sub.clone(), self.surface);
        }
        self.timer.submitted(&self.queue, self.readback_role(), meta);
        self.last_stages.upload_ns = self.upload.spent_ns - upload_before.0;
        self.last_stages.upload_bytes = self.upload.spent_bytes - upload_before.1;
        self.last_stages.encode_ns =
            (mark.elapsed().as_nanos() as u64).saturating_sub(self.last_stages.upload_ns);
        let mark = Instant::now();

        let slice = staging.slice(..);
        let (tx, rx) = std::sync::mpsc::channel();
        slice.map_async(wgpu::MapMode::Read, move |r| {
            let _ = tx.send(r);
        });
        // this frame's own submission (datamosh-history-wait D2): the loop fill's lanes and the
        // effect cells share the device, and "everything submitted" waited for their frames too
        let waited = {
            let _h = crate::holds::hold(self.role(), "wait");
            crate::wait_for(&self.device, sub).is_ok() && matches!(rx.recv(), Ok(Ok(())))
        };
        if !waited {
            return Err(GpuExecError::DeviceLost);
        }
        self.last_stages.wait_ns = mark.elapsed().as_nanos() as u64;
        let mark = Instant::now();
        out.clear();
        out.reserve(n);
        {
            let data = slice.get_mapped_range().map_err(|_| GpuExecError::Refused {
                what: "wait",
                text: "the wait after the submission was refused".into(),
            })?;
            for row in 0..oh as usize {
                let s = row * padded_bpr as usize;
                out.extend_from_slice(&data[s..s + ow as usize * cpp]);
            }
        }
        staging.unmap();
        // the frame's timestamps came back with its readback
        self.harvest();

        let same_forms = crate::compiled::forms_revision() == forms;
        match key.filter(|_| same_forms) {
            // kept whole on the device for the next lap, as `present` keeps it
            Some(k) if self.keeps_bytes && complete => {
                self.last_stages.stored = self.memo_keep(k, result)
            }
            Some(k) if fills_readback(self.keeps_bytes, self.surface, !self.memo_guard) => {
                self.pool.release(result);
                self.readback.insert(k, out.clone(), complete);
            }
            _ => self.pool.release(result),
        }
        self.last_stages.copy_ns = mark.elapsed().as_nanos() as u64;
        Ok(complete)
    }

    /// `execute` for a frame that stays on the device (stream-front-on-device): the same resolve and
    /// passes, the result copied into a buffer of tightly packed RGBA, submitted, never waited for —
    /// a compute job submitted later on the same queue reads it after the passes. Complete frames
    /// only; no memo (the caller's front memo keeps the buffer).
    fn execute_held(&mut self, plan: &FramePlan<'_>) -> Result<HeldOut, GpuExecError> {
        let (ow, oh) = (plan.out_w, plan.out_h);
        if ow > self.max_dim || oh > self.max_dim {
            return Err(GpuExecError::TooLarge { w: ow, h: oh });
        }
        let Some(spares) = self.held.clone() else { return Ok(HeldOut::Unsupported) };
        self.last_cost = Default::default();
        self.last_stages = Default::default();
        let mark = Instant::now();
        if plan.starved() {
            return Ok(HeldOut::Incomplete);
        }
        let upload_before = (self.upload.spent_ns, self.upload.spent_bytes);
        self.upload.begin_frame();
        self.binds.begin_frame();
        self.last_runs = Default::default();
        let (jobs, complete) = self.resolve_plan(plan)?;
        if !complete {
            return Ok(HeldOut::Incomplete);
        }
        if jobs.is_empty() {
            // a transparent frame: the bytes path gives it (nothing to keep on the device)
            return Ok(HeldOut::Unsupported);
        }
        for j in &jobs {
            self.last_cost.add(j.cost());
        }
        let total: u32 = jobs.iter().map(|j| j.slot_units()).sum();
        if total > self.arena_slots {
            let slots = total.next_power_of_two();
            crate::created();
            self.arena = self.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("kt-gpu uniforms"),
                size: SLOT * slots as u64,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            self.arena_slots = slots;
            self.binds.clear();
        }
        self.slot = 0;
        let meta = frame_meta(&jobs, (ow, oh));
        self.harvest();
        self.timer.begin();
        self.piece =
            Some(crate::arbiter::Piece::begin(&self.arb, self.timer.last_frame(Role::Offline)));
        let mut enc = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("kt-gpu held") });
        let result = self.encode_jobs(&mut enc, &jobs, ow, oh, false);
        self.timer.end(&mut enc, Role::Offline, meta);
        // the texture's rows are copied at the copy's alignment; a width that is not one is packed
        // row by row on the device
        let tight = ow * 4;
        let padded = tight.next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
        let len = tight as u64 * oh as u64;
        let out = spares.take(&self.device, len);
        let copy = |enc: &mut wgpu::CommandEncoder, buffer: &wgpu::Buffer, bpr: u32| {
            enc.copy_texture_to_buffer(
                wgpu::TexelCopyTextureInfo {
                    texture: &result.texture,
                    mip_level: 0,
                    origin: wgpu::Origin3d::ZERO,
                    aspect: wgpu::TextureAspect::All,
                },
                wgpu::TexelCopyBufferInfo {
                    buffer,
                    layout: wgpu::TexelCopyBufferLayout {
                        offset: 0,
                        bytes_per_row: Some(bpr),
                        rows_per_image: Some(oh),
                    },
                },
                wgpu::Extent3d { width: ow, height: oh, depth_or_array_layers: 1 },
            );
        };
        let wide = (padded != tight).then(|| spares.take(&self.device, padded as u64 * oh as u64));
        match &wide {
            None => copy(&mut enc, &out, tight),
            Some(w) => {
                copy(&mut enc, w, padded);
                for row in 0..oh as u64 {
                    enc.copy_buffer_to_buffer(
                        w,
                        row * padded as u64,
                        &out,
                        row * tight as u64,
                        tight as u64,
                    );
                }
            }
        }
        kt_time::work::bump(kt_time::work::Work::DeviceSubmit);
        self.staged.flush(&self.queue, &self.arena);
        let sub = {
            let _h = crate::holds::hold(self.role(), "submit");
            self.queue.submit([enc.finish()])
        };
        if let Some(p) = self.piece.take() {
            p.end(&self.device, &self.queue, sub, self.surface);
        }
        self.timer.submitted(&self.queue, Role::Offline, meta);
        self.last_stages.upload_ns = self.upload.spent_ns - upload_before.0;
        self.last_stages.upload_bytes = self.upload.spent_bytes - upload_before.1;
        self.last_stages.encode_ns =
            (mark.elapsed().as_nanos() as u64).saturating_sub(self.last_stages.upload_ns);
        self.pool.release(result);
        if let Some(w) = wide {
            // its copy is ordered before any later write to it on the one queue
            drop(crate::held::held(w, 0, self.device.clone(), spares.clone()));
        }
        Ok(HeldOut::Held(crate::held::held(out, len, self.device.clone(), spares)))
    }

    /// The picture a wand on a sub-composite reads (magic-wand-mask D3, the owner's 29.11: a track and a composition
    /// instance are owners like any event): the sub-plan's jobs composed on the device in a submission of their own,
    /// reduced to the analysis size by area means, read back and waited for. Called while a frame is resolved, before
    /// its own arena, timer and piece begin; only when the contour memo misses the sub-plan's key, so a held or looped
    /// range reads nothing back after its first lap (the orchestrator's condition, 2026-12-01).
    fn wand_read(
        &mut self,
        jobs: &[Job],
        (sw, sh): (u32, u32),
        id: u64,
    ) -> Result<kt_fx::wand::WandPicture, GpuExecError> {
        WAND_READS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let (aw, ah) = kt_fx::wand::analysis_size(sw, sh);
        let steps = reduce_steps(sw, sh, (aw, ah));
        let total: u32 = jobs.iter().map(|j| j.slot_units()).sum::<u32>() + steps.len() as u32;
        if total > self.arena_slots {
            let slots = total.next_power_of_two();
            crate::created();
            self.arena = self.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("kt-gpu uniforms"),
                size: SLOT * slots as u64,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            self.arena_slots = slots;
            self.binds.clear();
        }
        self.slot = 0;
        let meta = crate::pass_time::FrameMeta { out: (sw, sh), ..Default::default() };
        self.timer.begin();
        let mut enc = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("kt-gpu wand") });
        let mut cur = self.encode_jobs(&mut enc, jobs, sw, sh, false);
        let dummy = self.dummy.view.clone();
        let (mut w, mut h) = (sw, sh);
        for (tw, th) in steps {
            let t = self.pool.acquire(&self.device, tw, th);
            let u = UniformData {
                u: [tw, th, w, h, 0, 0, 0, 0],
                f: [0.0, 0.0, w as f32, h as f32, 0.0, 0.0, 0.0, 0.0],
                ..Default::default()
            };
            self.pass(&mut enc, Pipe::Resample, &t.view, &cur.view, &dummy, &dummy, u);
            self.pool.release(std::mem::replace(&mut cur, t));
            (w, h) = (tw, th);
        }
        let bpr = (aw * 4).next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
        // one buffer per analysis size, kept: a range played once misses every frame, and nothing is created per frame
        // after the first (t2023)
        if !matches!(&self.wand_buf, Some((w, h, _)) if (*w, *h) == (aw, ah)) {
            crate::created();
            let b = self.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("kt-gpu wand picture"),
                size: bpr as u64 * ah as u64,
                usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
                mapped_at_creation: false,
            });
            self.wand_buf = Some((aw, ah, b));
        }
        let buf = self.wand_buf.as_ref().map(|(_, _, b)| b.clone()).expect("made above");
        enc.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo {
                texture: &cur.texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyBufferInfo {
                buffer: &buf,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(bpr),
                    rows_per_image: Some(ah),
                },
            },
            wgpu::Extent3d { width: aw, height: ah, depth_or_array_layers: 1 },
        );
        self.timer.end(&mut enc, Role::Offline, meta);
        kt_time::work::bump(kt_time::work::Work::DeviceSubmit);
        self.staged.flush(&self.queue, &self.arena);
        let sub = {
            let _h = crate::holds::hold(self.role(), "submit");
            self.queue.submit([enc.finish()])
        };
        self.timer.submitted(&self.queue, Role::Offline, meta);
        self.pool.release(cur);
        let (tx, rx) = std::sync::mpsc::channel();
        buf.slice(..).map_async(wgpu::MapMode::Read, move |r| {
            let _ = tx.send(r);
        });
        {
            let _h = crate::holds::hold(self.role(), "wand wait");
            crate::wait_for(&self.device, sub).map_err(|_| GpuExecError::Refused {
                what: "wait",
                text: "the wait after the submission was refused".into(),
            })?;
        }
        if !matches!(rx.recv(), Ok(Ok(()))) {
            return Err(GpuExecError::Refused {
                what: "read",
                text: "the map's thread answered an error".into(),
            });
        }
        let mut rgba = Vec::with_capacity(aw as usize * ah as usize * 4);
        {
            let data = buf.slice(..).get_mapped_range().map_err(|_| GpuExecError::Refused {
                what: "wait",
                text: "the wait after the submission was refused".into(),
            })?;
            for row in 0..ah as usize {
                let at = row * bpr as usize;
                rgba.extend_from_slice(&data[at..at + aw as usize * 4]);
            }
        }
        buf.unmap();
        Ok(kt_fx::wand::WandPicture::new(aw, ah, std::sync::Arc::new(rgba), id))
    }

    /// Encodes a set of jobs into an accumulator texture. ONE code at the root and in
    /// a subtree of an embedding (R.50): otherwise the rule “the first layer writes over the
    /// transparent one” would have to be kept in sync in two places.
    fn encode_jobs(
        &mut self,
        enc: &mut wgpu::CommandEncoder,
        jobs: &[Job],
        ow: u32,
        oh: u32,
        deep: bool,
    ) -> Tex {
        // the accumulators are of the plan's FORM (hdr-sources-to-sdr D11): the deep composite
        // writes linear light into Rgba16Float
        let acc_format = if deep { crate::pool::DEEP_FORMAT } else { FORMAT };
        self.deep_pass = deep;
        let acc_a = self.pool.acquire_as(&self.device, ow, oh, acc_format);
        let acc_b = self.pool.acquire_as(&self.device, ow, oh, acc_format);
        let acc = [acc_a, acc_b];
        let mut cur = 0usize; // where the LAST composite pass wrote
        if jobs.is_empty() {
            // The pool gives back DIRTY textures (t183): an empty plan MUST
            // clear its own, otherwise the screen shows remnants of a foreign frame.
            self.clear_tex(enc, &acc[cur].view);
        }
        for (ji, job) in jobs.iter().enumerate() {
            let first = (ji == 0) as u32;
            let target = 1 - cur;
            match job {
                Job::Single { chain, alpha_k, scale, fade, blend_mode } => {
                    let (view, owned) = self.encode_chain(enc, chain, deep);
                    // BLEND MODE (R.62): its own mode of the pass: the level
                    // goes into the kernel, not into the alpha (two axes, both after
                    // alpha). Normal takes the former branches.
                    let blend_id =
                        kt_model::BlendMode::ALL.iter().position(|m| m == blend_mode).unwrap_or(0)
                            as u32;
                    let mode = if blend_id != 0 {
                        4
                    } else if fade.is_some() {
                        3
                    } else if *scale {
                        1
                    } else {
                        0
                    };
                    // a solo fade with a view: the frame stands on its own side of the
                    // pair, the second is marked empty (clear bit), and the kernel
                    // does not read it at all (a mirror of Img::Clear)
                    let has = chain.has_alpha as u32;
                    let (u0z, u0w, clear, swap) = match fade {
                        Some(f) if f.incoming => (0, has, 1u32, true),
                        Some(_) => (has, 0, 2u32, false),
                        None => (has, 0, 0, false),
                    };
                    let u = UniformData {
                        u: [
                            mode,
                            *alpha_k,
                            u0z,
                            u0w,
                            first,
                            // with mode == 4 (blend) there is no fade,
                            // and slot `k` takes the MODE NUMBER: it has
                            // no cell in the uniform, and these two things
                            // are mutually exclusive by construction
                            if mode == 4 { blend_id } else { fade.map(|f| f.k).unwrap_or(0) },
                            fade.map(|f| f.mix.mode).unwrap_or(0),
                            clear,
                        ],
                        f: fade.map(|f| f.mix.p).unwrap_or_default(),
                        // volumetric kinds (R.51, item 401): panel homographies,
                        // computed in f64 by the shared trans_ext: both backends
                        // read the same f32 bits
                        m: fade
                            .map(|f| kt_engine::transitions::trans_ext(&f.mix, f.k))
                            .unwrap_or_default(),
                    };
                    let acc_in = acc[cur].view.clone();
                    let dummy_view =
                        if deep { self.deep_dummy.view.clone() } else { self.dummy.view.clone() };
                    let (t1, t2) = if swap { (&dummy_view, &view) } else { (&view, &dummy_view) };
                    if deep {
                        self.pass_deep(enc, &acc[target].view, &acc_in, t1, t2, u);
                    } else {
                        self.pass(enc, Pipe::Composite, &acc[target].view, &acc_in, t1, t2, u);
                    }
                    for t in owned {
                        self.pool.release(t);
                    }
                }
                Job::Dissolve { a, b, k, alpha_k, mix } => {
                    let (va, oa) = self.encode_chain(enc, a, deep);
                    let (vb, ob) = self.encode_chain(enc, b, deep);
                    let u = UniformData {
                        u: [
                            2,
                            *alpha_k,
                            a.has_alpha as u32,
                            b.has_alpha as u32,
                            first,
                            *k,
                            mix.mode,
                            0,
                        ],
                        f: mix.p,
                        m: kt_engine::transitions::trans_ext(mix, *k),
                    };
                    let acc_in = acc[cur].view.clone();
                    if deep {
                        self.pass_deep(enc, &acc[target].view, &acc_in, &va, &vb, u);
                    } else {
                        self.pass(enc, Pipe::Composite, &acc[target].view, &acc_in, &va, &vb, u);
                    }
                    for t in oa.into_iter().chain(ob) {
                        self.pool.release(t);
                    }
                }
            }
            cur = target;
        }

        let [a0, a1] = acc;
        if cur == 0 {
            self.pool.release(a1);
            a0
        } else {
            self.pool.release(a0);
            a1
        }
    }

    /// A pass's uniform bytes at arena `offset`: staged for the next submission (row 138).
    fn stage(&mut self, offset: u64, data: &[u8]) {
        if self.per_pass {
            self.queue.write_buffer(&self.arena, offset, data);
        } else {
            self.staged.put(offset, data);
        }
    }

    /// An ordinary pass's bind group over three textures, kept across frames (row 138).
    /// The float `L×1` texture of a plugin table (color-wheels D2): created and uploaded once per
    /// change of the bytes — the hash of the bytes is the key — and kept to `TABLES_KEPT`.
    fn table_texture(&mut self, rows: &[[f32; 4]]) -> wgpu::TextureView {
        let hash = table_hash(rows);
        if let Some((v, _)) = self.tables.get(&hash) {
            return v.clone();
        }
        let tex = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("kt-gpu plugin table"),
            size: wgpu::Extent3d { width: rows.len() as u32, height: 1, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba32Float,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let mut bytes = Vec::with_capacity(rows.len() * 16);
        for r in rows {
            for c in r {
                bytes.extend_from_slice(&c.to_ne_bytes());
            }
        }
        self.queue.write_texture(
            wgpu::TexelCopyTextureInfo { texture: &tex, mip_level: 0, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All },
            &bytes,
            wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(rows.len() as u32 * 16), rows_per_image: Some(1) },
            wgpu::Extent3d { width: rows.len() as u32, height: 1, depth_or_array_layers: 1 },
        );
        let view = tex.create_view(&Default::default());
        if self.table_order.len() >= TABLES_KEPT {
            let oldest = self.table_order.remove(0);
            self.tables.remove(&oldest);
        }
        self.tables.insert(hash, (view.clone(), rows.len() as u32));
        self.table_order.push(hash);
        view
    }

    /// The bind group of a pipe that reads tables (color-wheels D2): the shared entries and one
    /// float texture per declared table, the 1×1 stub where the plan has none yet.
    fn bind_tables(
        &self,
        pipe: usize,
        t0: &wgpu::TextureView,
        t1: &wgpu::TextureView,
        t2: &wgpu::TextureView,
        tables: &[&wgpu::TextureView],
    ) -> wgpu::BindGroup {
        let n = self.c.plugin_tables[pipe];
        let (_, layout, _) = self
            .c
            .table_layouts
            .iter()
            .find(|(k, ..)| *k == n)
            .unwrap_or_else(|| panic!("a table pipe {pipe} of {n} without its layout"));
        let mut entries = vec![
            wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding { buffer: &self.arena, offset: 0, size: wgpu::BufferSize::new(128) }),
            },
            wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(t0) },
            wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(t1) },
            wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::TextureView(t2) },
        ];
        for k in 0..n as usize {
            let v = tables.get(k).copied().unwrap_or(&self.c.table_stub);
            entries.push(wgpu::BindGroupEntry { binding: 4 + k as u32, resource: wgpu::BindingResource::TextureView(v) });
        }
        self.device.create_bind_group(&wgpu::BindGroupDescriptor { label: None, layout, entries: &entries })
    }

    /// [`Self::bind_tables`] of the DEEP form (color-curves B.1): the deep layout's f32 frame
    /// slots beside the float tables — the same arena uniform, the same stub.
    fn bind_tables_deep(
        &self,
        pipe: usize,
        t0: &wgpu::TextureView,
        t1: &wgpu::TextureView,
        t2: &wgpu::TextureView,
        tables: &[&wgpu::TextureView],
    ) -> wgpu::BindGroup {
        let n = self.c.plugin_tables[pipe];
        let deep = self
            .c
            .deep_pipes()
            .expect("a deep barrier with no deep pipes: the resolve gates let one through");
        let (_, layout, _) = deep
            .deep_table_layouts
            .iter()
            .find(|(k, ..)| *k == n)
            .unwrap_or_else(|| panic!("a deep table pipe {pipe} of {n} without its deep layout"));
        let mut entries = vec![
            wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding { buffer: &self.arena, offset: 0, size: wgpu::BufferSize::new(128) }),
            },
            wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(t0) },
            wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(t1) },
            wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::TextureView(t2) },
        ];
        for k in 0..n as usize {
            let v = tables.get(k).copied().unwrap_or(&self.c.table_stub);
            entries.push(wgpu::BindGroupEntry { binding: 4 + k as u32, resource: wgpu::BindingResource::TextureView(v) });
        }
        self.device.create_bind_group(&wgpu::BindGroupDescriptor { label: None, layout, entries: &entries })
    }

    /// An ordinary pass's bind group over three textures, kept across frames (row 138).
    fn bind_main(
        &mut self,
        t0: &wgpu::TextureView,
        t1: &wgpu::TextureView,
        t2: &wgpu::TextureView,
    ) -> wgpu::BindGroup {
        // the frame's FORM (D11): the deep pass binds the float-unfilterable layout
        let (device, layout, arena, kind) = if self.deep_pass {
            let deep = self
                .c
                .deep_pipes()
                .expect("a deep pass with no deep pipes: the resolve gates let one through");
            (&self.device, &deep.layout, &self.arena, crate::binds::Layout::MainDeep)
        } else {
            (&self.device, &self.c.layout, &self.arena, crate::binds::Layout::Main)
        };
        if self.per_pass {
            self.binds.clear();
        }
        self.binds.get(kind, [Some(t0), Some(t1), Some(t2)], || {
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: None,
                layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                            buffer: arena,
                            offset: 0,
                            size: wgpu::BufferSize::new(128),
                        }),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::TextureView(t0),
                    },
                    wgpu::BindGroupEntry {
                        binding: 2,
                        resource: wgpu::BindingResource::TextureView(t1),
                    },
                    wgpu::BindGroupEntry {
                        binding: 3,
                        resource: wgpu::BindingResource::TextureView(t2),
                    },
                ],
            })
        })
    }

    /// The geometry pass's (and a point-wise run's) bind group over its input, kept across frames.
    /// The frame's FORM (D11): the deep pass binds the deep geom layout (the f32 input).
    fn bind_geom(&mut self, t0: &wgpu::TextureView) -> wgpu::BindGroup {
        let (device, layout, arena, kind) = if self.deep_pass {
            let deep = self
                .c
                .deep_pipes()
                .expect("a deep geometry pass with no deep pipes: the resolve gates let one through");
            (&self.device, &deep.layout_geom, &self.arena, crate::binds::Layout::GeomDeep)
        } else {
            (&self.device, &self.c.geom_layout, &self.arena, crate::binds::Layout::Geom)
        };
        if self.per_pass {
            self.binds.clear();
        }
        self.binds.get(kind, [Some(t0), None, None], || {
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: None,
                layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                            buffer: arena,
                            offset: 0,
                            size: wgpu::BufferSize::new(GEOM_UNIFORM_BYTES as u64),
                        }),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::TextureView(t0),
                    },
                ],
            })
        })
    }

    /// Before a pass of a frame being cut into pieces (gpu-arbiter D4): when the pass's measured
    /// device time would take the piece past its ring's bound (or a higher class waits), the
    /// encoder so far is submitted as a piece, waited for, and the frame goes on in a new one. The
    /// passes, their order and their targets do not change; every uniform slot is the frame's own,
    /// so a write after the cut never lands under an earlier piece. The staged uniforms of the
    /// piece go into the arena right before it is submitted.
    fn cut_point(&mut self, enc: &mut wgpu::CommandEncoder, label: PassLabel) {
        let role = self.role();
        let Some(p) = self.piece.as_mut() else { return };
        let next = self.timer.predict(label);
        if p.due(next) {
            let full = std::mem::replace(
                enc,
                self.device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
                    label: Some("kt-gpu"),
                }),
            );
            kt_time::work::bump(kt_time::work::Work::DeviceSubmit);
            self.staged.flush(&self.queue, &self.arena);
            let sub = {
                let _h = crate::holds::hold(role, "submit");
                self.queue.submit([full.finish()])
            };
            p.cut(&self.device, &self.queue, sub, self.surface, next);
        }
        p.add(next);
    }

    /// A transparent-black texture (the pool gives back dirty ones).
    fn clear_tex(&mut self, enc: &mut wgpu::CommandEncoder, target: &wgpu::TextureView) {
        self.cut_point(enc, PassLabel::Fixed("clear"));
        enc.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("kt-gpu clear"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: target,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: self.timer.pass(PassLabel::Fixed("clear")),
            occlusion_query_set: None,
            multiview_mask: None,
        });
    }

    /// Parses the PLAN into jobs (without the encoder). The recursion lives here: the
    /// uniform arena is allocated BEFORE encoding, and its size depends on the WHOLE
    /// tree (R.50, B3).
    fn resolve_plan(&mut self, plan: &FramePlan<'_>) -> Result<(Vec<Job>, bool), GpuExecError> {
        let (ow, oh) = (plan.out_w, plan.out_h);
        if ow > self.max_dim || oh > self.max_dim {
            return Err(GpuExecError::TooLarge { w: ow, h: oh });
        }
        let mut complete = true;
        let mut jobs: Vec<Job> = Vec::new();
        for layer in &plan.layers {
            match layer {
                PlanLayer::One { src, alpha_k, scale_alpha, fade } => {
                    match self.resolve_chain(src, ow, oh, plan.t, plan.deep)? {
                        None => complete = false,
                        Some((chain, fits, sub_ok)) => {
                            complete &= sub_ok;
                            if fits {
                                jobs.push(Job::Single {
                                    chain,
                                    alpha_k: *alpha_k,
                                    scale: *scale_alpha,
                                    fade: *fade,
                                    blend_mode: src.blend_mode,
                                });
                            } else {
                                // R.58, item 459: a foreign size no longer
                                // passes silently. For a reel it is our
                                // arithmetic (`NestSrc::fit_to`); for a file it is
                                // the decoder’s message; in both cases the frame
                                // is not full.
                                debug_assert!(
                                    src.input.nest().is_none(),
                                    "nest chain ends at a foreign size, plan is {ow}x{oh}"
                                );
                                complete = false;
                            }
                        }
                    }
                }
                PlanLayer::Dissolve { a, b, k, alpha_k, mix } => {
                    let ca = self.resolve_chain(a, ow, oh, plan.t, plan.deep)?;
                    let cb = self.resolve_chain(b, ow, oh, plan.t, plan.deep)?;
                    complete &= ca.as_ref().map(|c| c.2).unwrap_or(true);
                    complete &= cb.as_ref().map(|c| c.2).unwrap_or(true);
                    match (ca, cb) {
                        (Some((a, true, _)), Some((b, true, _))) => {
                            jobs.push(Job::Dissolve { a, b, k: *k, alpha_k: *alpha_k, mix: *mix });
                        }
                        (Some((c, true, _)), None) | (None, Some((c, true, _))) => {
                            jobs.push(Job::Single {
                                chain: c,
                                alpha_k: *alpha_k,
                                scale: *alpha_k < 4096,
                                fade: None,
                                // one half of a transition pair is an ordinary
                                // blend: the mode lives on the layer-track
                                blend_mode: kt_model::BlendMode::Normal,
                            });
                            complete = false;
                        }
                        _ => complete = false,
                    }
                }
            }
        }
        // THE DEEP GATES are gone (hdr-sources-to-sdr D11, D12): the chains' deep ops have
        // their twins, the extended taps run on the encoded values, and every other effect is
        // an ISLAND — the planner wrapped each run of 8-bit kernels in the islands' edges, the
        // executor converts at them. Nothing left in a chain refuses deep.
        Ok((jobs, complete))
    }

    /// None — no frame starvation; Some((chain, fits, complete)) — the chain
    /// is ready, `fits` = the final size matched Quality, `complete` —
    /// the completeness of the SUBTREE (an ordinary layer is always true).
    /// How this frame runs each point-wise run of `ops` (fused-pointwise-runs): pieces of at most
    /// `MAX_RUN_STAGES`, each fused where its shape is warm and its trial (or the engine's mode) says
    /// so, split into halves where the trial found the fused pass slower, its parts otherwise. Decided
    /// before the arena is sized, so the slot count stays exact.
    fn bind_runs(&mut self, ops: &mut [FxOp]) {
        for op in ops.iter_mut() {
            if let FxOp::TapRun { stages, pieces } = op {
                pieces.clear();
                let mut a = 0;
                while a < stages.len() {
                    let b = (a + crate::runs::MAX_RUN_STAGES).min(stages.len());
                    self.run_pieces(stages, a, b, pieces);
                    a = b;
                }
                for p in pieces.iter() {
                    match (&p.fused, &p.shadow) {
                        (Some(_), _) => self.last_runs.1 += 1,
                        (None, Some(_)) => self.last_runs.2 += 1,
                        (None, None) => self.last_runs.0 += 1,
                    }
                }
            }
        }
    }

    fn run_pieces(
        &self,
        stages: &[crate::runs::Stage],
        a: usize,
        b: usize,
        out: &mut Vec<RunPiece>,
    ) {
        use crate::compiled::RunUse;
        use crate::runs::FuseRuns;
        let own = |out: &mut Vec<RunPiece>| {
            out.push(RunPiece { a, b, fused: None, shadow: None, probe: None })
        };
        if b - a < 2 || self.fuse == FuseRuns::Never {
            own(out);
            return;
        }
        // the shape's key on the stack (frame-work-by-edit, row 364): a run is at most a few dozen stages
        let mut buf = [0u16; 64];
        let long: Vec<u16>;
        let key: &[u16] = if b - a <= buf.len() {
            for (k, st) in buf.iter_mut().zip(&stages[a..b]) {
                *k = st.idx as u16;
            }
            &buf[..b - a]
        } else {
            long = stages[a..b].iter().map(|s| s.idx as u16).collect();
            &long
        };
        if self.settled {
            match self.c.run_settled(key) {
                Some(pipe) => {
                    out.push(RunPiece { a, b, fused: Some(pipe), shadow: None, probe: None })
                }
                None => own(out),
            }
            return;
        }
        match self.c.run_use(key, self.fuse == FuseRuns::Measured) {
            RunUse::Own => own(out),
            RunUse::Fused(pipe) => {
                out.push(RunPiece { a, b, fused: Some(pipe), shadow: None, probe: None })
            }
            RunUse::Trial { pipe, id } => {
                out.push(RunPiece { a, b, fused: None, shadow: Some(pipe), probe: Some(id) })
            }
            RunUse::Split => {
                let m = a + (b - a) / 2;
                self.run_pieces(stages, a, m, out);
                self.run_pieces(stages, m, b, out);
            }
        }
    }

    /// The timestamps that came back, the run trials' samples handed to the device's shapes.
    fn harvest(&mut self) {
        let _h = crate::holds::hold(self.role(), "harvest");
        for s in self.timer.harvest(&self.device) {
            self.c.note_run(s);
        }
    }

    fn resolve_chain(
        &mut self,
        src: &LayerSrc<'_>,
        ow: u32,
        oh: u32,
        t: Tick,
        deep: bool,
    ) -> Result<Option<(ChainSpec, bool, bool)>, GpuExecError> {
        // EMBEDDING: the chain input is not a frame from the cache but a sub-composite. Its
        // texture does not exist now, and that is normal: `ChainSrc::Nest` carries
        // the jobs, and the texture appears at encoding.
        if let Some(n) = src.input.nest() {
            // A REEL OF ANOTHER PRECISION (hdr-sources-to-sdr D15) crosses at the encoding:
            // `to_sdr` (a deep reel in an 8-bit parent) or `from_sdr`'s decode (the reverse) —
            // the boundary conversion runs there; the gate is gone.
            let (jobs, sub_ok) = self.resolve_plan(&n.plan)?;
            let (sw, sh) = (n.plan.out_w, n.plan.out_h);
            // a wand reads this sub-composite (a composition instance, a track — magic-wand-mask D3): from the contour
            // memo by the sub-plan's key, read back from the device only when that key misses
            let wand = match sub_ok
                && src.masks.iter().any(|o| o.masks.iter().any(|m| m.shape.is_wand()))
            {
                false => None,
                true => {
                    let id = plan_key(&n.plan);
                    let (aw, ah) = kt_fx::wand::analysis_size(sw, sh);
                    // the contours found are carried, not asked again: another thread may evict them before the use
                    let known: Option<Vec<_>> = src
                        .masks
                        .iter()
                        .flat_map(|o| o.masks.iter())
                        .filter(|m| m.shape.is_wand())
                        .map(|m| {
                            kt_fx::wand::contours_known(id, aw, ah, &m.shape)
                                .map(|c| (kt_fx::wand::shape_key(&m.shape), c))
                        })
                        .collect();
                    Some(match known {
                        Some(k) => kt_fx::wand::WandPicture::known(id, aw, ah, k),
                        None => self.wand_read(&jobs, (sw, sh), id)?,
                    })
                }
            };
            // The REEL tier above the chain input (R.58, item 459): the sub-composite is
            // assembled larger than this instance’s chain can
            // consume. We fit it in BEFORE the chain: `Resample` to the whole
            // frame is the `fit_into` bilinear (the same as the
            // dry side of `FxOp::Mix`).
            let fit = n.fit_to(src.src_scale, ow, oh);
            let (cw, ch) = fit.unwrap_or((sw, sh));
            let (mut ops, (fw, fh), ha, ha_known, (mw, mh)) =
                // the sub-composite always has alpha (see below)
                chain_ops(&src.fx, cw, ch, src.src_scale, ow, oh, src.u, t, src.cam3d, src.lead, true, &src.masks, wand.as_ref(), src.fx_in, &[], &[], deep);
            // the islands' runs (D12): a deep TapRun stays unfused, each extended stage its
            // own deep pass; bind_runs' shapes are the 8-bit fusion's
            if !deep {
                self.bind_runs(&mut ops);
            }
            if fit.is_some() {
                ops.insert(
                    0,
                    FxOp::Resample { tw: cw, th: ch, frame: (0.0, 0.0, sw as f64, sh as f64) },
                );
            }
            if mw > self.max_dim || mh > self.max_dim {
                return Err(GpuExecError::TooLarge { w: mw, h: mh });
            }
            // the sub-composite always has alpha: where there are no layers, it is transparent
            let has_alpha = if ha_known { ha } else { true };
            return Ok(Some((
                ChainSpec {
                    ops,
                    src: ChainSrc::Nest(jobs),
                    src_w: sw,
                    src_h: sh,
                    has_alpha,
                    src_has_alpha: true,
                    reads: Vec::new(),
                    out: (fw, fh),
                    extras: Vec::new(),
                    nest_deep: n.plan.deep,
                },
                (fw, fh) == (ow, oh),
                sub_ok,
            )));
        }
        // a held stream picture stands for a frame of its size, opaque (stream-picture-stays D3)
        let (iw, ih, ialpha) = match (src.input.held(), src.input.frame()) {
            (Some(h), _) => (h.out.w, h.out.h, false),
            (None, Some(f)) => (f.width, f.height, f.has_alpha),
            (None, None) => return Ok(None),
        };
        if iw > self.max_dim || ih > self.max_dim {
            return Err(GpuExecError::TooLarge { w: iw, h: ih });
        }
        // the layer's other reads first (fx-graph-dag D2): each its own chain on its own frame; a
        // read with no picture leaves the layer with none
        let mut reads = Vec::with_capacity(src.reads.len());
        let mut read_slots = Vec::with_capacity(src.reads.len());
        let mut read_out = Vec::with_capacity(src.reads.len());
        for (slot, r) in &src.reads {
            let Some((spec, _, _)) = self.resolve_chain(r, ow, oh, t, deep)? else { return Ok(None) };
            read_slots.push(*slot);
            read_out.push((spec.out.0, spec.out.1, spec.has_alpha));
            reads.push(spec);
        }
        let (mut ops, (fw, fh), ha, ha_known, (mw, mh)) = chain_ops(
            &src.fx,
            iw,
            ih,
            src.src_scale,
            ow,
            oh,
            src.u,
            t,
            src.cam3d,
            src.lead,
            ialpha,
            &src.masks,
            None,
            src.fx_in,
            &read_slots,
            &read_out,
            deep,
        );
        // the islands' runs (D12): a deep TapRun stays unfused (see the nest arm)
        if !deep {
            self.bind_runs(&mut ops);
        }
        // The K×-gaps of the plan (item 314) MUST fit within the device texture limit;
        // if they do not, a clean TooLarge (the plan gets no picture)
        if mw > self.max_dim || mh > self.max_dim {
            return Err(GpuExecError::TooLarge { w: mw, h: mh });
        }
        let has_alpha = if ha_known { ha } else { ialpha };
        // a blended frame is not its base frame: the serial alone would show the texture of
        // another weight (t250)
        let content = src.blend.as_ref().map_or(src.content, |b| {
            let mut h = Xxh3::new();
            h.update(&src.content.to_le_bytes());
            h.update(&b.content.to_le_bytes());
            h.update(&b.k.to_le_bytes());
            h.digest()
        });
        let csrc = match (src.input.held(), src.input.frame()) {
            (Some(h), _) => match self.held_src(h, content) {
                Some(c) => c,
                None => return Ok(None),
            },
            (None, Some(frame)) => {
                // the PLAN's precision (D15): an 8-bit generator or title frame of a deep plan
                // is decoded at upload
                ChainSrc::Tex(self.upload.get_or_upload(&self.device, &self.queue, content, frame, deep))
            }
            (None, None) => return Ok(None),
        };
        let fits = (fw, fh) == (ow, oh);
        let extras = self.extra_srcs(src.input.outputs(), &ops, iw, ih, deep);
        Ok(Some((
            ChainSpec {
                ops,
                src: csrc,
                src_w: iw,
                src_h: ih,
                has_alpha,
                src_has_alpha: ialpha,
                reads,
                out: (fw, fh),
                extras,
                nest_deep: deep,
            },
            fits,
            true,
        )))
    }

    /// The extra outputs the chain's ops put in registers (fx-graph-outputs D14), each where it lies: held on this
    /// device as its buffer, else uploaded (bytes, or read back through the compute host as the held picture is when
    /// it lies elsewhere); one the layer did not bring is transparent black, at the layer's size.
    fn extra_srcs(
        &mut self,
        given: &[kt_plugin_api::stream::StreamExtra],
        ops: &[FxOp],
        w: u32,
        h: u32,
        deep: bool,
    ) -> Vec<(u8, ExtraSrc)> {
        use kt_plugin_api::stream::ExtraPic;
        let mut out = Vec::new();
        for op in ops {
            let FxOp::HoldExtra { out: k, .. } = op else { continue };
            if out.iter().any(|(o, _)| o == k) {
                continue;
            }
            let e = given.iter().find(|e| e.out == *k);
            let src = match e.map(|e| (&e.pic, e)) {
                Some((ExtraPic::Held(hb), e)) => match crate::held::on(hb, &self.device) {
                    Some(buf) => ExtraSrc::Buf { buf: buf.clone(), w: e.w, h: e.h },
                    None => {
                        let bytes = held_extra_bytes(hb, e.w, e.h)
                            .unwrap_or_else(|| vec![0; (e.w * e.h * 4) as usize]);
                        ExtraSrc::Tex(self.upload_extra(e.key, e.w, e.h, bytes, deep), e.w, e.h)
                    }
                },
                Some((ExtraPic::Bytes(b), e)) => {
                    ExtraSrc::Tex(self.upload_extra(e.key, e.w, e.h, b.to_vec(), deep), e.w, e.h)
                }
                None => ExtraSrc::Tex(
                    self.upload_extra(0x0E47_0000 ^ *k as u64, w, h, vec![0; (w * h * 4) as usize], deep),
                    w,
                    h,
                ),
            };
            out.push((*k, src));
        }
        out
    }

    /// An extra output's bytes as a texture, under its key (the upload cache's: an equal key is the same picture).
    fn upload_extra(
        &mut self,
        key: u64,
        w: u32,
        h: u32,
        rgba: Vec<u8>,
        deep: bool,
    ) -> wgpu::TextureView {
        let frame = kt_media::VideoFrame::rgba8(kt_time::Tick(0), w, h, rgba.into_boxed_slice(), true);
        // THE STREAM STAGE's output beside a deep chain's picture (hdr-sources-to-sdr D12): the
        // extras' registers are of the chain's form — the 8-bit extra decoded at the upload
        self.upload.get_or_upload(
            &self.device,
            &self.queue,
            kt_plugin_api::stream::mix(key, 0xE7_7A),
            &std::sync::Arc::new(frame),
            deep,
        )
    }

    /// The chain input of a held stream picture (stream-picture-stays D3): its planes where they lie when
    /// they lie on this device; else read back through the compute host, converted as the processor
    /// converts them, and uploaded as a frame. `None` — the planes did not come back.
    fn held_src(&mut self, h: &kt_engine::video_plan::HeldLayer, content: u64) -> Option<ChainSrc> {
        let o = &h.out;
        let on: Vec<wgpu::Buffer> =
            o.planes.iter().filter_map(|p| crate::held::on(p, &self.device).cloned()).collect();
        if let Ok(bufs) = <[wgpu::Buffer; 3]>::try_from(on) {
            HELD_ON_DEVICE.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            return Some(ChainSrc::Held(HeldSrc { bufs, pw: o.pw }));
        }
        let frame = std::sync::Arc::new(held_frame(h)?);
        HELD_READ_BACK.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        Some(ChainSrc::Tex(self.upload.get_or_upload(&self.device, &self.queue, content, &frame, false)))
    }

    /// One pass: the held planes into `target` (`w`×`h`, the engine's texture format).
    fn convert_held(
        &mut self,
        enc: &mut wgpu::CommandEncoder,
        target: &wgpu::TextureView,
        hs: &HeldSrc,
        w: u32,
        h: u32,
    ) {
        let offset = self.slot as u64 * SLOT;
        debug_assert!(self.slot < self.arena_slots, "uniform arena overflow");
        self.slot += 1;
        let mut u = UniformData::default();
        u.u[..3].copy_from_slice(&[hs.pw, w, h]);
        self.stage(offset, &u.bytes());
        if self.held_pipe.is_none() {
            let _llvm = self.c.llvm();
            self.held_pipe = Some(held_pipeline(&self.device));
        }
        let (pipe, layout) = self.held_pipe.as_ref().expect("made above");
        fn buf(b: &wgpu::Buffer) -> wgpu::BindingResource<'_> {
            wgpu::BindingResource::Buffer(wgpu::BufferBinding { buffer: b, offset: 0, size: None })
        }
        let bg = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("kt-gpu held planes"),
            layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                        buffer: &self.arena,
                        offset: 0,
                        size: wgpu::BufferSize::new(128),
                    }),
                },
                wgpu::BindGroupEntry { binding: 1, resource: buf(&hs.bufs[0]) },
                wgpu::BindGroupEntry { binding: 2, resource: buf(&hs.bufs[1]) },
                wgpu::BindGroupEntry { binding: 3, resource: buf(&hs.bufs[2]) },
            ],
        });
        let mut rp = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("kt-gpu held planes"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: target,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        rp.set_pipeline(pipe);
        rp.set_bind_group(0, &bg, &[offset as u32]);
        rp.draw(0..3, 0..1);
    }

    /// A transient of the frame's FORM being encoded (D11): the deep plan's transients are
    /// `Rgba16Float`, the 8-bit plan's are `Rgba8Uint`.
    fn acquire_form(&mut self, w: u32, h: u32) -> Tex {
        if self.deep_pass {
            self.pool.acquire_as(&self.device, w, h, crate::pool::DEEP_FORMAT)
        } else {
            self.pool.acquire(&self.device, w, h)
        }
    }

    /// Encodes the layer chain; returns the view of the result plus the transients,
    /// which cannot be returned to the pool before the composite pass.
    fn encode_chain(
        &mut self,
        enc: &mut wgpu::CommandEncoder,
        chain: &ChainSpec,
        deep: bool,
    ) -> (wgpu::TextureView, Vec<Tex>) {
        let mut owned: Option<Tex> = None;
        let mut retired: Vec<Tex> = Vec::new();
        let (mut w, mut h) = (chain.src_w, chain.src_h);
        // The chain INPUT: a frame from the cache or the sub-composite of an embedding (R.50).
        let mut view = match &chain.src {
            ChainSrc::Tex(v) => v.clone(),
            ChainSrc::Held(hs) => {
                if deep {
                    // THE STREAM FRONT (hdr-sources-to-sdr D12): the stage's picture enters the
                    // deep chain by from_sdr's decode — the planes' RGBA is the working space's
                    // 8-bit bytes (the stage read the SDR rendition anyway)
                    let sdr = self.pool.acquire(&self.device, w, h);
                    self.convert_held(enc, &sdr.view, hs, w, h);
                    let deep_tex = self.acquire_form(w, h);
                    self.pass_from_sdr(enc, &deep_tex.view, &sdr.view);
                    self.pool.release(sdr);
                    let v = deep_tex.view.clone();
                    retired.push(deep_tex);
                    v
                } else {
                    let t = self.acquire_form(w, h);
                    self.convert_held(enc, &t.view, hs, w, h);
                    let v = t.view.clone();
                    retired.push(t);
                    v
                }
            }
            ChainSrc::Nest(jobs) => {
                // THE REEL'S OWN FORM (D15): the jobs were resolved from the reel's plan — the
                // accumulators, the passes and the dummy of the embedding boundary are of it,
                // not of the parent's
                let sub = self.encode_jobs(enc, jobs, w, h, chain.nest_deep);
                // THE EMBEDDING BOUNDARY: the composite accumulator is premultiplied
                // while the alpha is straight: exactly one conversion, a mirror of
                // `kt_engine::video::unpremultiply` (shaders/unpremul.wgsl), in the sub's form
                self.deep_pass = chain.nest_deep;
                let straight =
                    if chain.nest_deep { self.acquire_form(w, h) } else { self.pool.acquire(&self.device, w, h) };
                let dummy_sub = if chain.nest_deep {
                    self.deep_dummy.view.clone()
                } else {
                    self.dummy.view.clone()
                };
                self.pass(
                    enc,
                    Pipe::Unpremul,
                    &straight.view,
                    &sub.view,
                    &dummy_sub,
                    &dummy_sub,
                    UniformData::default(),
                );
                self.pool.release(sub);
                // THE PRECISION BOUNDARY (hdr-sources-to-sdr D15): a reel of another precision
                // crosses through `to_sdr` (a deep reel in an 8-bit parent) or `from_sdr`'s
                // decode (an 8-bit reel in a deep parent: the SDR white 1.0) — one pass
                if deep != chain.nest_deep {
                    self.deep_pass = true; // the boundary passes are the deep set's
                    let conv = if deep {
                        self.acquire_form(w, h)
                    } else {
                        self.pool.acquire(&self.device, w, h)
                    };
                    if deep {
                        self.pass_from_sdr(enc, &conv.view, &straight.view);
                    } else {
                        self.pass_to_sdr(enc, &conv.view, &straight.view);
                    }
                    self.pool.release(straight);
                    self.deep_pass = deep;
                    let v = conv.view.clone();
                    retired.push(conv);
                    v
                } else {
                    self.deep_pass = deep;
                    let v = straight.view.clone();
                    retired.push(straight);
                    v
                }
            }
        };
        // the dummy of the FRAME'S FORM (D11): the deep bind groups validate every bound
        // view's form — an 8-bit dummy in a deep pass is a validation error. The islands
        // (D12) switch the working form at their edges: the dummy follows.
        let mut dummy = if deep { self.deep_dummy.view.clone() } else { self.dummy.view.clone() };
        // THE 8-BIT ISLAND's state (D12): the island's deep input (held for the close; the Tex
        // travels out of `owned` when the current frame is the chain's own), the island's SDR
        // rendition (the close's T1) and the 8-bit output (T2)
        let mut island_input: Option<(wgpu::TextureView, Option<Tex>)> = None;
        let mut island_sdr: Option<Tex> = None;
        // the dry side of the mix (R.38 item 12): the snapshot of the state BEFORE the contribution
        // of the layer. The snapshot texture cannot go back to the pool before the mix itself.
        let mut snap: Option<(wgpu::TextureView, u32, u32, bool)> = None;
        // the dry side of an effect slot's masks (shape-masks), kept apart from the morpher's
        let mut msnap: Option<(wgpu::TextureView, u32, u32)> = None;
        // the graph's held frames (fx-graph-dag D3): a register's texture stays out of the pool until the
        // register takes another value — its last reader is encoded by then (`plan::lower` frees a register
        // after it), so a layer holds at most `MAX_HELD` of them
        let mut held: Vec<Option<(wgpu::TextureView, u32, u32)>> = Vec::new();
        let mut held_tex: Vec<Option<Tex>> = Vec::new();
        // a held frame stands in two registers (a slot that made no pass): no early release any more
        let mut shared = false;
        // the reads' results (D2), encoded first and kept to the end of the chain
        let mut read_views: Vec<(wgpu::TextureView, u32, u32)> =
            Vec::with_capacity(chain.reads.len());
        for r in &chain.reads {
            let (v, transients) = self.encode_chain(enc, r, deep);
            retired.extend(transients);
            read_views.push((v, r.out.0, r.out.1));
        }
        for op in &chain.ops {
            match op {
                // THE 8-BIT ISLAND's edges (hdr-sources-to-sdr D12): the current frame crosses
                // into the SDR rendition and back, the working form and the dummy with it
                FxOp::IslandEdge { open: true } => {
                    // the deep input held for the close (its Tex travels out of `owned` when
                    // the current frame is the chain's own; else the view is a longer-lived
                    // texture — the upload's, a register's, the source's)
                    let snap_tex = owned.take();
                    island_input = Some((view.clone(), snap_tex));
                    // the SDR rendition: the display's tone map into the straight working space
                    let sdr = self.pool.acquire(&self.device, w, h);
                    self.deep_pass = true;
                    self.pass_to_sdr(enc, &sdr.view, &view);
                    self.deep_pass = false;
                    dummy = self.dummy.view.clone();
                    view = sdr.view.clone();
                    island_sdr = Some(sdr);
                }
                FxOp::IslandEdge { open: false } => {
                    let Some((in_view, in_tex)) = island_input.take() else { continue };
                    let sdr = island_sdr.take().expect("the island's SDR rendition");
                    // the island's output: the last 8-bit op's result, or the rendition itself
                    // (a conversion-only island — every pixel then reads as unmoved)
                    let (out_view, out_tex) = match owned.take() {
                        Some(t) => (t.view.clone(), Some(t)),
                        None => (sdr.view.clone(), None),
                    };
                    self.deep_pass = true;
                    let dst = self.acquire_form(w, h);
                    self.pass_from_sdr_island(enc, &dst.view, &in_view, &sdr.view, &out_view);
                    if let Some(t) = out_tex {
                        self.pool.release(t);
                    }
                    self.pool.release(sdr);
                    if let Some(t) = in_tex {
                        self.pool.release(t);
                    }
                    dummy = self.deep_dummy.view.clone();
                    view = dst.view.clone();
                    owned = Some(dst);
                }
                FxOp::Input { k } => {
                    let Some((v, rw, rh)) = read_views.get(*k).cloned() else { continue };
                    if let Some(t) = owned.take() {
                        self.pool.release(t);
                    }
                    view = v;
                    (w, h) = (rw, rh);
                }
                FxOp::Hold { reg } => {
                    if held.len() <= *reg {
                        held.resize(*reg + 1, None);
                        held_tex.resize_with(*reg + 1, || None);
                    }
                    // a dry side still open may be the old value's own view: it waits for the chain's end
                    if let Some(old) = held_tex[*reg].take() {
                        if snap.is_some() || msnap.is_some() || shared {
                            retired.push(old);
                        } else {
                            self.pool.release(old);
                        }
                    }
                    if let Some(t) = owned.take() {
                        held[*reg] = Some((t.view.clone(), w, h));
                        held_tex[*reg] = Some(t);
                    } else {
                        shared |= held.iter().flatten().any(|(v, ..)| *v == view);
                        held[*reg] = Some((view.clone(), w, h));
                    }
                }
                FxOp::HoldExtra { reg, out } => {
                    if held.len() <= *reg {
                        held.resize(*reg + 1, None);
                        held_tex.resize_with(*reg + 1, || None);
                    }
                    if let Some(old) = held_tex[*reg].take() {
                        retired.push(old);
                    }
                    match chain.extras.iter().find(|(o, _)| o == out).map(|(_, x)| x) {
                        Some(ExtraSrc::Tex(v, ew, eh)) => held[*reg] = Some((v.clone(), *ew, *eh)),
                        // held on this device: its rows copied into a texture, nothing read back (D14, E4).
                        // THE STAGE's output beside a deep chain's picture (hdr-sources-to-sdr
                        // D12): the RGBA bytes land in the working space's 8 bits first, then
                        // cross by from_sdr's decode — the register is of the chain's form
                        Some(ExtraSrc::Buf { buf, w: ew, h: eh }) => {
                            let sdr = self.pool.acquire(&self.device, *ew, *eh);
                            let t = if self.deep_pass {
                                let d = self.acquire_form(*ew, *eh);
                                enc.copy_buffer_to_texture(
                                    wgpu::TexelCopyBufferInfo {
                                        buffer: buf,
                                        layout: wgpu::TexelCopyBufferLayout {
                                            offset: 0,
                                            bytes_per_row: Some(
                                                kt_plugin_api::stream::extra_row_bytes(*ew),
                                            ),
                                            rows_per_image: Some(*eh),
                                        },
                                    },
                                    wgpu::TexelCopyTextureInfo {
                                        texture: &sdr.texture,
                                        mip_level: 0,
                                        origin: wgpu::Origin3d::ZERO,
                                        aspect: wgpu::TextureAspect::All,
                                    },
                                    wgpu::Extent3d {
                                        width: *ew,
                                        height: *eh,
                                        depth_or_array_layers: 1,
                                    },
                                );
                                self.pass_from_sdr(enc, &d.view, &sdr.view);
                                self.pool.release(sdr);
                                d
                            } else {
                                enc.copy_buffer_to_texture(
                                    wgpu::TexelCopyBufferInfo {
                                        buffer: buf,
                                        layout: wgpu::TexelCopyBufferLayout {
                                            offset: 0,
                                            bytes_per_row: Some(
                                                kt_plugin_api::stream::extra_row_bytes(*ew),
                                            ),
                                            rows_per_image: Some(*eh),
                                        },
                                    },
                                    wgpu::TexelCopyTextureInfo {
                                        texture: &sdr.texture,
                                        mip_level: 0,
                                        origin: wgpu::Origin3d::ZERO,
                                        aspect: wgpu::TextureAspect::All,
                                    },
                                    wgpu::Extent3d {
                                        width: *ew,
                                        height: *eh,
                                        depth_or_array_layers: 1,
                                    },
                                );
                                sdr
                            };
                            held[*reg] = Some((t.view.clone(), *ew, *eh));
                            held_tex[*reg] = Some(t);
                        }
                        None => {}
                    }
                }
                FxOp::Load { reg } => {
                    let Some(Some((v, hw, hh))) = held.get(*reg).cloned() else { continue };
                    if let Some(t) = owned.take() {
                        self.pool.release(t);
                    }
                    view = v;
                    (w, h) = (hw, hh);
                }
                FxOp::Merge { fg, blend_id, k, bg_alpha, fg_alpha, matte } => {
                    let Some(Some((fv, fw, fh))) = held.get(*fg).cloned() else { continue };
                    // a frame fitted to the Background's size by the `fit_into` bilinear
                    let mut fit = |this: &mut Self,
                                   retired: &mut Vec<Tex>,
                                   v: wgpu::TextureView,
                                   sw: u32,
                                   sh: u32| {
                        if (sw, sh) == (w, h) {
                            return v;
                        }
                        // the frame's FORM (D11): the fit's target is of the chain's form — an
                        // 8-bit texture in a deep chain would fail the deep bind groups
                        let t = this.acquire_form(w, h);
                        let u = UniformData {
                            u: [w, h, sw, sh, 0, 0, 0, 0],
                            f: [0.0, 0.0, sw as f32, sh as f32, 0.0, 0.0, 0.0, 0.0],
                            ..Default::default()
                        };
                        this.pass(enc, Pipe::Resample, &t.view, &v, &dummy, &dummy, u);
                        let out = t.view.clone();
                        retired.push(t);
                        out
                    };
                    let fg_view = fit(self, &mut retired, fv, fw, fh);
                    let matte_view = matte.and_then(|(r, by, ma)| {
                        held.get(r)
                            .cloned()
                            .flatten()
                            .map(|(mv, mw, mh)| (fit(self, &mut retired, mv, mw, mh), by, ma))
                    });
                    // the Background at full level over a transparent accumulator, then the Foreground
                    // by its mode at its level: the composite's own passes (the Merge law). The
                    // frame's FORM (D11): the deep chain draws the deep composite
                    let acc0 = self.acquire_form(w, h);
                    let u = UniformData {
                        u: [0, 4096, *bg_alpha as u32, 0, 1, 0, 0, 0],
                        ..Default::default()
                    };
                    if self.deep_pass {
                        self.pass_deep(enc, &acc0.view, &dummy, &view, &dummy, u);
                    } else {
                        self.pass(enc, Pipe::Composite, &acc0.view, &dummy, &view, &dummy, u);
                    }
                    let level = if matte_view.is_some() { 4096 } else { *k };
                    let mode = if *blend_id != 0 {
                        4
                    } else if level < 4096 {
                        1
                    } else {
                        0
                    };
                    let acc1 = self.acquire_form(w, h);
                    let u = UniformData {
                        u: [
                            mode,
                            level,
                            *fg_alpha as u32,
                            0,
                            0,
                            if mode == 4 { *blend_id } else { 0 },
                            0,
                            0,
                        ],
                        ..Default::default()
                    };
                    if self.deep_pass {
                        self.pass_deep(enc, &acc1.view, &acc0.view, &fg_view, &dummy, u);
                    } else {
                        self.pass(enc, Pipe::Composite, &acc1.view, &acc0.view, &fg_view, &dummy, u);
                    }
                    let merged = self.acquire_form(w, h);
                    self.pass(
                        enc,
                        Pipe::Unpremul,
                        &merged.view,
                        &acc1.view,
                        &dummy,
                        &dummy,
                        UniformData::default(),
                    );
                    self.pool.release(acc0);
                    self.pool.release(acc1);
                    let dst = match matte_view {
                        None => merged,
                        Some((mv, by, ma)) => {
                            let by = match by {
                                kt_model::MatteFrom::Alpha => 0,
                                kt_model::MatteFrom::Luma => 1,
                                kt_model::MatteFrom::InvAlpha => 2,
                                kt_model::MatteFrom::InvLuma => 3,
                            };
                            // the COVERAGE is 8-bit uint in both forms (D15): `pool.acquire`,
                            // never the chain's form
                            let cov = self.pool.acquire(&self.device, w, h);
                            let u = UniformData {
                                u: [by, ma as u32, *k, 0, 0, 0, 0, 0],
                                ..Default::default()
                            };
                            if self.deep_pass {
                                let pipe = self
                                    .c
                                    .deep_pipes()
                                    .expect(
                                        "a deep matte with no deep pipes: the resolve gates let one through",
                                    )
                                    .matte
                                    .clone();
                                // the coverage's uint slot takes the 8-bit dummy (unused)
                                let dummy8 = self.dummy.view.clone();
                                self.pass_deep_cov_t1(
                                    enc,
                                    &pipe,
                                    "matte deep",
                                    Pipe::Matte as usize,
                                    &cov.view,
                                    &mv,
                                    &dummy8,
                                    u,
                                );
                            } else {
                                self.pass(enc, Pipe::Matte, &cov.view, &mv, &dummy, &dummy, u);
                            }
                            let out = self.acquire_form(w, h);
                            let u = UniformData {
                                u: [0, *bg_alpha as u32, 1, 1, 0, 0, 0, 0],
                                ..Default::default()
                            };
                            if self.deep_pass {
                                let pipe = self
                                    .c
                                    .deep_pipes()
                                    .expect(
                                        "a deep matte mix with no deep pipes: the resolve gates let one through",
                                    )
                                    .layer_mix_cov
                                    .clone();
                                self.pass_deep_cov_t2(
                                    enc,
                                    &pipe,
                                    "layer mix deep cov",
                                    Pipe::LayerMix as usize,
                                    &out.view,
                                    &view,
                                    &merged.view,
                                    &cov.view,
                                    u,
                                );
                            } else {
                                self.pass(
                                    enc,
                                    Pipe::LayerMix,
                                    &out.view,
                                    &view,
                                    &merged.view,
                                    &cov.view,
                                    u,
                                );
                            }
                            self.pool.release(cov);
                            self.pool.release(merged);
                            out
                        }
                    };
                    if let Some(t) = owned.take() {
                        self.pool.release(t);
                    }
                    view = dst.view.clone();
                    owned = Some(dst);
                }
                FxOp::Snapshot { alpha } => {
                    let dry_alpha = alpha.unwrap_or(chain.src_has_alpha);
                    // the current result still lives in `owned` (or it is the source
                    // itself): we hold it until the end of the chain
                    if let Some(t) = owned.take() {
                        snap = Some((t.view.clone(), w, h, dry_alpha));
                        retired.push(t);
                    } else {
                        snap = Some((view.clone(), w, h, dry_alpha));
                    }
                }
                FxOp::MaskSnapshot => {
                    if let Some(t) = owned.take() {
                        msnap = Some((t.view.clone(), w, h));
                        retired.push(t);
                    } else {
                        msnap = Some((view.clone(), w, h));
                    }
                }
                FxOp::MaskAlpha { cov, key, has_alpha } => {
                    // the COVERAGE stays 8-bit uint in both forms (D15): the upload never decodes it
                    let cov_view = self.upload.get_or_upload(&self.device, &self.queue, *key, cov, false);
                    let dst = self.acquire_form(w, h);
                    let u = UniformData {
                        u: [*has_alpha as u32, 0, 0, 0, 0, 0, 0, 0],
                        ..Default::default()
                    };
                    if self.deep_pass {
                        // the coverage stays the 8-bit uint texture (D15): its own deep bind group
                        let pipe = self
                            .c
                            .deep_pipes()
                            .expect("a deep mask with no deep pipes: the resolve gates let one through")
                            .mask
                            .clone();
                        self.pass_deep_cov_t1(
                            enc,
                            &pipe,
                            "mask deep",
                            Pipe::MaskAlpha as usize,
                            &dst.view,
                            &view,
                            &cov_view,
                            u,
                        );
                    } else {
                        self.pass(enc, Pipe::MaskAlpha, &dst.view, &view, &cov_view, &dummy, u);
                    }
                    if let Some(t) = owned.take() {
                        retired.push(t);
                    }
                    view = dst.view.clone();
                    owned = Some(dst);
                }
                FxOp::MaskMix { cov, key, dry_alpha, wet_alpha } => {
                    let Some((dry_view, dw, dh)) = msnap.take() else { continue };
                    let dry_fit = if (dw, dh) == (w, h) {
                        dry_view
                    } else {
                        let fit = self.acquire_form(w, h);
                        let u = UniformData {
                            u: [w, h, dw, dh, 0, 0, 0, 0],
                            f: [0.0, 0.0, dw as f32, dh as f32, 0.0, 0.0, 0.0, 0.0],
                            ..Default::default()
                        };
                        self.pass(enc, Pipe::Resample, &fit.view, &dry_view, &dummy, &dummy, u);
                        let v = fit.view.clone();
                        retired.push(fit);
                        v
                    };
                    // the COVERAGE stays 8-bit uint in both forms (D15): the upload never decodes it
                    let cov_view = self.upload.get_or_upload(&self.device, &self.queue, *key, cov, false);
                    let dst = self.acquire_form(w, h);
                    let u = UniformData {
                        u: [0, *dry_alpha as u32, *wet_alpha as u32, 1, 0, 0, 0, 0],
                        ..Default::default()
                    };
                    if self.deep_pass {
                        // the coverage stays the 8-bit uint texture (D15): its own deep bind group
                        let pipe = self
                            .c
                            .deep_pipes()
                            .expect("a deep mask mix with no deep pipes: the resolve gates let one through")
                            .layer_mix_cov
                            .clone();
                        self.pass_deep_cov_t2(
                            enc,
                            &pipe,
                            "layer mix deep cov",
                            Pipe::LayerMix as usize,
                            &dst.view,
                            &dry_fit,
                            &view,
                            &cov_view,
                            u,
                        );
                    } else {
                        self.pass(enc, Pipe::LayerMix, &dst.view, &dry_fit, &view, &cov_view, u);
                    }
                    if let Some(t) = owned.take() {
                        retired.push(t);
                    }
                    view = dst.view.clone();
                    owned = Some(dst);
                }
                FxOp::Mix { k, alpha } => {
                    let Some((dry_view, dw, dh, dry_alpha)) = snap.clone() else { continue };
                    let wet_alpha = alpha.unwrap_or(chain.src_has_alpha);
                    // the sizes may have diverged: we fit the dry side in
                    // the `fit_into` bilinear
                    let dry_fit = if (dw, dh) == (w, h) {
                        dry_view
                    } else {
                        let fit = self.acquire_form(w, h);
                        let u = UniformData {
                            u: [w, h, dw, dh, 0, 0, 0, 0],
                            f: [0.0, 0.0, dw as f32, dh as f32, 0.0, 0.0, 0.0, 0.0],
                            ..Default::default()
                        };
                        self.pass(enc, Pipe::Resample, &fit.view, &dry_view, &dummy, &dummy, u);
                        let v = fit.view.clone();
                        retired.push(fit);
                        v
                    };
                    let dst = self.acquire_form(w, h);
                    let u = UniformData {
                        u: [*k, dry_alpha as u32, wet_alpha as u32, 0, 0, 0, 0, 0],
                        ..Default::default()
                    };
                    self.pass(enc, Pipe::LayerMix, &dst.view, &dry_fit, &view, &dummy, u);
                    if let Some(t) = owned.take() {
                        retired.push(t);
                    }
                    view = dst.view.clone();
                    owned = Some(dst);
                }
                FxOp::Resample { tw, th, frame } => {
                    let dst = self.acquire_form(*tw, *th);
                    let u = UniformData {
                        u: [*tw, *th, w, h, 0, 0, 0, 0],
                        f: [
                            frame.0 as f32,
                            frame.1 as f32,
                            frame.2 as f32,
                            frame.3 as f32,
                            0.0,
                            0.0,
                            0.0,
                            0.0,
                        ],
                        ..Default::default()
                    };
                    self.pass(enc, Pipe::Resample, &dst.view, &view, &dummy, &dummy, u);
                    if let Some(t) = owned.take() {
                        self.pool.release(t);
                    }
                    view = dst.view.clone();
                    w = *tw;
                    h = *th;
                    owned = Some(dst);
                }
                FxOp::Mirror { h: fh, v: fv } => {
                    let dst = self.acquire_form(w, h);
                    let u = UniformData {
                        u: [w, h, *fh as u32, *fv as u32, 0, 0, 0, 0],
                        ..Default::default()
                    };
                    self.pass(enc, Pipe::Mirror, &dst.view, &view, &dummy, &dummy, u);
                    if let Some(t) = owned.take() {
                        self.pool.release(t);
                    }
                    view = dst.view.clone();
                    owned = Some(dst);
                }
                FxOp::PluginBarrier { base, owner, nodes, tables, keep, ins } => {
                    use kt_plugin_api::barrier::{Node, Slot};
                    self.host_owner = Some(*owner);
                    // its further picture inputs (D11), fitted to the frame here as a Merge's Foreground is
                    let mut in_views: [Option<wgpu::TextureView>; 4] = Default::default();
                    for (k, r) in ins.iter().enumerate() {
                        let Some(Some((v, iw, ih))) = r.and_then(|r| held.get(r).cloned()) else {
                            continue;
                        };
                        in_views[k] = Some(if (iw, ih) == (w, h) {
                            v
                        } else {
                            let t = self.acquire_form(w, h);
                            let u = UniformData {
                                u: [w, h, iw, ih, 0, 0, 0, 0],
                                f: [0.0, 0.0, iw as f32, ih as f32, 0.0, 0.0, 0.0, 0.0],
                                ..Default::default()
                            };
                            self.pass(enc, Pipe::Resample, &t.view, &v, &dummy, &dummy, u);
                            let out = t.view.clone();
                            retired.push(t);
                            out
                        });
                    }
                    // `src` — the barrier's input, `prev` — the last node's output, `saved` — kept ones;
                    // textures the graph made are released when nothing reads them any more
                    let src = view.clone();
                    let (mut pw, mut ph) = (w, h);
                    let mut prev = view.clone();
                    let mut prev_tex: Option<Tex> = None;
                    let mut saved: Vec<(u8, wgpu::TextureView, Option<Tex>)> = Vec::new();
                    // the extra outputs its `Out` nodes gave (fx-graph-outputs D2)
                    let mut outs: Vec<(u8, Tex)> = Vec::new();
                    // the plugin's tables (color-wheels D2): one float L×1 texture each, uploaded once
                    // per change of the bytes — the hash of the bytes is the key
                    let mut table_views: Vec<wgpu::TextureView> = Vec::with_capacity(tables.len());
                    for rows in tables.iter() {
                        table_views.push(self.table_texture(rows));
                    }
                    for n in nodes.iter() {
                        let pick = |s: &Slot, prev: &wgpu::TextureView| -> wgpu::TextureView {
                            match s {
                                Slot::Src => src.clone(),
                                Slot::Prev => prev.clone(),
                                Slot::Saved(i) => saved
                                    .iter()
                                    .find(|(k, ..)| k == i)
                                    .expect("checked graph")
                                    .1
                                    .clone(),
                                Slot::In(k) => in_views
                                    .get(*k as usize)
                                    .cloned()
                                    .flatten()
                                    .unwrap_or_else(|| dummy.clone()),
                                // the table rides binding 4+ (`bind_tables`), never the uint
                                // main triple: a float view in T1/T2 is a validation error
                                Slot::Table(_) => dummy.clone(),
                                Slot::None => dummy.clone(),
                            }
                        };
                        let (tw, th, which, t0, t1, t2, u) = match n {
                            Node::Save(i) => {
                                saved.push((*i, prev.clone(), prev_tex.take()));
                                continue;
                            }
                            Node::Out { out, shader, inputs, u, f } => {
                                let i = *base + *shader as usize;
                                // THE EXTENDED BARRIER's deep pass (color-curves B.1): its deep
                                // texts run with the chain's own form as the target — the deep
                                // pipe of THIS pass, as a `Node::Pass` dispatches (the planner
                                // only lets a pass with its deep text through, kt-fx plan)
                                let which = if self.deep_pass {
                                    Which::BarrierDeep { pipe: i, owner: *owner, pass: *shader }
                                } else {
                                    Which::Plugin(i)
                                };
                                let dst = if self.deep_pass {
                                    self.acquire_form(w, h)
                                } else {
                                    self.pool.acquire_as(
                                        &self.device,
                                        w,
                                        h,
                                        if self.c.plugin_word[i] { WORD_FORMAT } else { FORMAT },
                                    )
                                };
                                let (a, b, c) = (
                                    pick(&inputs[0], &prev),
                                    pick(&inputs[1], &prev),
                                    pick(&inputs[2], &prev),
                                );
                                let views: Vec<&wgpu::TextureView> = table_views.iter().collect();
                                self.pass_which_tables(
                                    enc,
                                    which,
                                    &dst.view,
                                    &a,
                                    &b,
                                    &c,
                                    UniformData { u: *u, f: *f, ..Default::default() },
                                    &views,
                                );
                                outs.push((*out, dst));
                                continue;
                            }
                            Node::Premul => (
                                pw,
                                ph,
                                Which::Fixed(Pipe::Premul),
                                prev.clone(),
                                dummy.clone(),
                                dummy.clone(),
                                UniformData::default(),
                            ),
                            Node::Unpremul => (
                                pw,
                                ph,
                                Which::Fixed(Pipe::Unpremul),
                                prev.clone(),
                                dummy.clone(),
                                dummy.clone(),
                                UniformData::default(),
                            ),
                            Node::Resample { w: rw, h: rh } => (
                                *rw,
                                *rh,
                                Which::Fixed(Pipe::Resample),
                                prev.clone(),
                                dummy.clone(),
                                dummy.clone(),
                                UniformData {
                                    u: [*rw, *rh, pw, ph, 0, 0, 0, 0],
                                    f: [0.0, 0.0, pw as f32, ph as f32, 0.0, 0.0, 0.0, 0.0],
                                    ..Default::default()
                                },
                            ),
                            Node::Pass { shader, inputs, u, f }
                            | Node::PassAt { shader, inputs, u, f, .. } => (
                                match n {
                                    Node::PassAt { w: tw, .. } => *tw,
                                    _ => w,
                                },
                                match n {
                                    Node::PassAt { h: th, .. } => *th,
                                    _ => h,
                                },
                                // THE EXTENDED BARRIER's deep dispatch (color-curves B.1): the
                                // deep pipe of THIS pass when the form is deep — the planner only
                                // lets a pass with its deep text through (kt-fx plan)
                                if self.deep_pass {
                                    Which::BarrierDeep { pipe: *base + *shader as usize, owner: *owner, pass: *shader }
                                } else {
                                    Which::Plugin(*base + *shader as usize)
                                },
                                pick(&inputs[0], &prev),
                                pick(&inputs[1], &prev),
                                pick(&inputs[2], &prev),
                                UniformData { u: *u, f: *f, ..Default::default() },
                            ),
                        };
                        let word = matches!(which, Which::Plugin(i) if self.c.plugin_word[i]);
                        // the deep form's own pipe (color-curves B.1): the chain's form as the
                        // target; the 8-bit word passes keep theirs
                        let dst = if self.deep_pass {
                            self.acquire_form(tw, th)
                        } else {
                            self.pool.acquire_as(&self.device, tw, th, if word { WORD_FORMAT } else { FORMAT })
                        };
                        let which_tables = match &which {
                            Which::Plugin(i) if self.c.plugin_tables.get(*i).copied().unwrap_or(0) > 0 => {
                                Some(table_views.iter().collect::<Vec<&wgpu::TextureView>>())
                            }
                            Which::BarrierDeep { pipe, .. }
                                if self.c.plugin_tables.get(*pipe).copied().unwrap_or(0) > 0 =>
                            {
                                Some(table_views.iter().collect::<Vec<&wgpu::TextureView>>())
                            }
                            _ => None,
                        };
                        match which_tables {
                            Some(views) => self.pass_which_tables(enc, which, &dst.view, &t0, &t1, &t2, u, &views),
                            None => self.pass_which(enc, which, &dst.view, &t0, &t1, &t2, u),
                        }
                        if let Some(t) = prev_tex.take() {
                            self.pool.release(t);
                        }
                        prev = dst.view.clone();
                        prev_tex = Some(dst);
                        pw = tw;
                        ph = th;
                    }
                    self.host_owner = None;
                    debug_assert_eq!((pw, ph), (w, h), "a barrier graph ends off the frame size");
                    // each kept output goes into its register, as a `Hold` keeps the current frame
                    for (out, tex) in outs {
                        let Some(&(_, reg)) = keep.iter().find(|(k, _)| *k == out) else {
                            self.pool.release(tex);
                            continue;
                        };
                        if held.len() <= reg {
                            held.resize(reg + 1, None);
                            held_tex.resize_with(reg + 1, || None);
                        }
                        if let Some(old) = held_tex[reg].take() {
                            if snap.is_some() || msnap.is_some() || shared {
                                retired.push(old);
                            } else {
                                self.pool.release(old);
                            }
                        }
                        held[reg] = Some((tex.view.clone(), w, h));
                        held_tex[reg] = Some(tex);
                    }
                    for (_, _, t) in saved {
                        if let Some(t) = t {
                            self.pool.release(t);
                        }
                    }
                    if let Some(t) = prev_tex {
                        if let Some(o) = owned.take() {
                            self.pool.release(o);
                        }
                        view = prev;
                        owned = Some(t);
                    }
                }
                FxOp::PluginTap { idx, f, positioned } => {
                    let dst = self.acquire_form(w, h);
                    let mut f = *f;
                    if *positioned {
                        // the barrier's stage is the pass's frame (D11.1)
                        f[6] = w as f32;
                        f[7] = h as f32;
                    }
                    let u = UniformData { f, ..Default::default() };
                    self.pass_which(enc, Which::Plugin(*idx), &dst.view, &view, &dummy, &dummy, u);
                    if let Some(t) = owned.take() {
                        self.pool.release(t);
                    }
                    view = dst.view.clone();
                    owned = Some(dst);
                }
                FxOp::TapRun { stages, pieces } => {
                    if pieces.is_empty() {
                        // THE DEEP FORM (hdr-sources-to-sdr D12): each extended stage its own
                        // deep pass on the encoded edges (the run's fusion is measured for the
                        // 8 bits; deep runs unfused until measured). `bind_runs` left the
                        // pieces empty for exactly this.
                        for st in stages {
                            let dst = self.acquire_form(w, h);
                            let mut f = st.f;
                            if st.positioned {
                                f[6] = w as f32;
                                f[7] = h as f32;
                            }
                            let u = UniformData { f, ..Default::default() };
                            self.pass_which(enc, Which::Plugin(st.idx), &dst.view, &view, &dummy, &dummy, u);
                            if let Some(t) = owned.take() {
                                self.pool.release(t);
                            }
                            view = dst.view.clone();
                            owned = Some(dst);
                        }
                        continue;
                    }
                    for p in pieces {
                        let serial = self.run_serial;
                        self.run_serial = self.run_serial.wrapping_add(1);
                        let probe = |fused: bool| {
                            p.probe.map(|shape| crate::runs::Probe {
                                shape,
                                fused,
                                piece: serial,
                                px: w as u64 * h as u64,
                            })
                        };
                        // the trial's fused pass, beside the frame's own passes (gpu-leftovers D2)
                        if let Some(pipe) = &p.shadow {
                            let scratch = self.acquire_form(w, h);
                            if let Some(pr) = probe(true) {
                                self.timer.probe(pr);
                            }
                            let u = crate::runs::uniform(&stages[p.a..p.b], w, h);
                            self.pass_run(enc, pipe, p.b - p.a, &scratch.view, &view, &u);
                            self.pool.release(scratch);
                        }
                        if let Some(pipe) = &p.fused {
                            let dst = self.acquire_form(w, h);
                            let u = crate::runs::uniform(&stages[p.a..p.b], w, h);
                            self.pass_run(enc, pipe, p.b - p.a, &dst.view, &view, &u);
                            if let Some(t) = owned.take() {
                                self.pool.release(t);
                            }
                            view = dst.view.clone();
                            owned = Some(dst);
                            continue;
                        }
                        for st in &stages[p.a..p.b] {
                            let dst = self.acquire_form(w, h);
                            let mut f = st.f;
                            if st.positioned {
                                f[6] = w as f32;
                                f[7] = h as f32;
                            }
                            if let Some(pr) = probe(false) {
                                self.timer.probe(pr);
                            }
                            let u = UniformData { f, ..Default::default() };
                            self.pass_which(
                                enc,
                                Which::Plugin(st.idx),
                                &dst.view,
                                &view,
                                &dummy,
                                &dummy,
                                u,
                            );
                            if let Some(t) = owned.take() {
                                self.pool.release(t);
                            }
                            view = dst.view.clone();
                            owned = Some(dst);
                        }
                    }
                }
                FxOp::GeomFused { prog } => {
                    debug_assert_eq!((prog.in_w, prog.in_h), (w, h), "geom run input dims");
                    let dst = self.acquire_form(prog.out_w, prog.out_h);
                    let u = encode_geom(prog);
                    self.pass_geom(enc, &dst.view, &view, &u);
                    if let Some(t) = owned.take() {
                        self.pool.release(t);
                    }
                    view = dst.view.clone();
                    w = prog.out_w;
                    h = prog.out_h;
                    owned = Some(dst);
                }
                FxOp::GeomTile { prog, tile } => {
                    debug_assert_eq!((prog.in_w, prog.in_h), (w, h), "geom run input dims");
                    let spec = prog.tile.expect("a tile op carries a marked program");
                    let cell = self.acquire_form(tile.out_w, tile.out_h);
                    let u = encode_geom(tile);
                    self.pass_geom(enc, &cell.view, &view, &u);
                    let dst = self.acquire_form(prog.out_w, prog.out_h);
                    let u = UniformData {
                        u: [spec.offx, spec.offy, spec.cw, spec.ch, spec.cols, spec.rows, 0, 0],
                        ..Default::default()
                    };
                    self.pass(enc, Pipe::GridTile, &dst.view, &cell.view, &dummy, &dummy, u);
                    self.pool.release(cell);
                    if let Some(t) = owned.take() {
                        self.pool.release(t);
                    }
                    view = dst.view.clone();
                    w = prog.out_w;
                    h = prog.out_h;
                    owned = Some(dst);
                }
            }
        }
        if let Some(t) = owned {
            retired.push(t);
        }
        retired.extend(held_tex.into_iter().flatten());
        (view, retired)
    }

    /// A point-wise run's generated pass (fused-pointwise-runs): the geometry pass's layout, its
    /// 1024-byte uniform (4 arena slots); warm by construction (`Compiled::run_use` hands out only
    /// pipelines the worker drew).
    fn pass_run(
        &mut self,
        enc: &mut wgpu::CommandEncoder,
        pipe: &wgpu::RenderPipeline,
        n: usize,
        target: &wgpu::TextureView,
        t0: &wgpu::TextureView,
        u: &[u8; GEOM_UNIFORM_BYTES],
    ) {
        self.cut_point(enc, PassLabel::Run(n));
        let offset = self.slot as u64 * SLOT;
        debug_assert!(
            self.slot + GEOM_SLOT_UNITS <= self.arena_slots,
            "uniform arena overflow (run)"
        );
        self.slot += GEOM_SLOT_UNITS;
        self.stage(offset, u);
        let bg = self.bind_geom(t0);
        let mut rp = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: None,
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: target,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    // SAFETY: the fullscreen triangle of `vs` writes every pixel of the target
                    load: wgpu::LoadOp::DontCare(unsafe { wgpu::LoadOpDontCare::enabled() }),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: self.timer.pass(PassLabel::Run(n)),
            occlusion_query_set: None,
            multiview_mask: None,
        });
        rp.set_pipeline(pipe);
        rp.set_bind_group(0, &bg, &[offset as u32]);
        rp.draw(0..3, 0..1);
    }

    /// The merged geometry-series pass: GEOM_UNIFORM_BYTES uniform (4 arena slots),
    /// its own layout; the rest of the mechanics is as in `pass`.
    fn pass_geom(
        &mut self,
        enc: &mut wgpu::CommandEncoder,
        target: &wgpu::TextureView,
        t0: &wgpu::TextureView,
        u: &GeomUniform,
    ) {
        let label: &'static str = if self.deep_pass { "geometry deep" } else { "geometry" };
        self.cut_point(enc, PassLabel::Fixed(label));
        let offset = self.slot as u64 * SLOT;
        debug_assert!(
            self.slot + GEOM_SLOT_UNITS <= self.arena_slots,
            "uniform arena overflow (geom)"
        );
        self.slot += GEOM_SLOT_UNITS;
        self.stage(offset, &u.bytes());
        // a shape without a warm pipeline of its own runs the interpreter, the same bytes (t1766),
        // while the device's worker compiles it (pipeline-prewarm D4): a frame never compiles.
        // The DEEP pass (D11) has no specialized shapes yet — the interpreter for every program,
        // correct everywhere; specialize after measuring (render-speed-no-card).
        let shaped = if self.deep_pass || self.geom_interpret { None } else { self.c.shape(u.h) };
        if shaped.is_none() {
            self.c.drawn(Slot::Geom);
        }
        let bg = self.bind_geom(t0);
        let mut rp = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: None,
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: target,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: self.timer.pass(PassLabel::Fixed(label)),
            occlusion_query_set: None,
            multiview_mask: None,
        });
        if self.deep_pass {
            let deep = self
                .c
                .deep_pipes()
                .expect("a deep geometry pass with no deep pipes: the resolve gates let one through");
            rp.set_pipeline(&deep.geom);
        } else {
            rp.set_pipeline(shaped.as_ref().unwrap_or(&self.c.geom_pipe));
        }
        rp.set_bind_group(0, &bg, &[offset as u32]);
        rp.draw(0..3, 0..1);
    }

    #[allow(clippy::too_many_arguments)]
    fn pass(
        &mut self,
        enc: &mut wgpu::CommandEncoder,
        pipe: Pipe,
        target: &wgpu::TextureView,
        t0: &wgpu::TextureView,
        t1: &wgpu::TextureView,
        t2: &wgpu::TextureView,
        u: UniformData,
    ) {
        self.pass_which(enc, Which::Fixed(pipe), target, t0, t1, t2, u)
    }

    /// The DEEP composite pass (hdr-sources-to-sdr D11): the same uniforms, the deep form's
    /// pipeline (`composite_deep`, target `Rgba16Float`) and its own bind group over the
    /// float-unfilterable layout.
    fn pass_deep(
        &mut self,
        enc: &mut wgpu::CommandEncoder,
        target: &wgpu::TextureView,
        t0: &wgpu::TextureView,
        t1: &wgpu::TextureView,
        t2: &wgpu::TextureView,
        u: UniformData,
    ) {
        self.cut_point(enc, PassLabel::Fixed("composite deep"));
        let offset = self.slot as u64 * SLOT;
        debug_assert!(self.slot < self.arena_slots, "uniform arena overflow");
        self.slot += 1;
        self.stage(offset, &u.bytes());
        let deep = self
            .c
            .deep_pipes()
            .expect("a deep pass with no deep pipes: the resolve gates let one through");
        let bg = self.binds.get(
            crate::binds::Layout::MainDeep,
            [Some(t0), Some(t1), Some(t2)],
            || {
                self.device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: None,
                    layout: &deep.layout,
                    entries: &[
                        wgpu::BindGroupEntry {
                            binding: 0,
                            resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                                buffer: &self.arena,
                                offset: 0,
                                size: wgpu::BufferSize::new(128),
                            }),
                        },
                        wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(t0) },
                        wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(t1) },
                        wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::TextureView(t2) },
                    ],
                })
            },
        );
        let mut rp = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: None,
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: target,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::DontCare(unsafe { wgpu::LoadOpDontCare::enabled() }),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: self.timer.pass(PassLabel::Fixed("composite deep")),
            occlusion_query_set: None,
            multiview_mask: None,
        });
        self.c.drawn(Slot::Fixed(Pipe::Composite as usize));
        rp.set_pipeline(&deep.composite);
        rp.set_bind_group(0, &bg, &[offset as u32]);
        rp.draw(0..3, 0..1);
    }

    /// THE 8-BIT ISLAND's close (hdr-sources-to-sdr D12): the island's output expanded back to
    /// linear over the island's own deep input — where the island's kernel changed nothing (no
    /// channel moved by more than one code), the input's linear value comes back whole. The
    /// bind: the deep input at T0, the island's 8-bit input at T1, its output at T2.
    fn pass_from_sdr_island(
        &mut self,
        enc: &mut wgpu::CommandEncoder,
        target: &wgpu::TextureView,
        deep_in: &wgpu::TextureView,
        sdr_in: &wgpu::TextureView,
        sdr_out: &wgpu::TextureView,
    ) {
        self.cut_point(enc, PassLabel::Fixed("from sdr island"));
        let offset = self.slot as u64 * SLOT;
        debug_assert!(self.slot < self.arena_slots, "uniform arena overflow");
        self.slot += 1;
        self.stage(offset, &UniformData::default().bytes());
        let deep = self
            .c
            .deep_pipes()
            .expect("an island close with no deep pipes: the resolve gates let one through");
        let layout = &deep.layout_island;
        let device = &self.device;
        let arena = &self.arena;
        let bg = self.binds.get(
            crate::binds::Layout::Island,
            [Some(deep_in), Some(sdr_in), Some(sdr_out)],
            || {
                device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: None,
                    layout,
                    entries: &[
                        wgpu::BindGroupEntry {
                            binding: 0,
                            resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                                buffer: arena,
                                offset: 0,
                                size: wgpu::BufferSize::new(128),
                            }),
                        },
                        wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(deep_in) },
                        wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(sdr_in) },
                        wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::TextureView(sdr_out) },
                    ],
                })
            },
        );
        let mut rp = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: None,
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: target,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::DontCare(unsafe { wgpu::LoadOpDontCare::enabled() }),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: self.timer.pass(PassLabel::Fixed("from sdr island")),
            occlusion_query_set: None,
            multiview_mask: None,
        });
        self.c.drawn(Slot::Fixed(Pipe::Unpremul as usize));
        rp.set_pipeline(&deep.from_sdr_island);
        rp.set_bind_group(0, &bg, &[offset as u32]);
        rp.draw(0..3, 0..1);
    }

    /// THE PRECISION BOUNDARY's `from_sdr` (hdr-sources-to-sdr D15): an 8-bit reel's
    /// sub-composite (straight bytes) decoded into the deep form — 1:1, over the sdr-in layout
    /// (the input binds uint; the deep main layout binds f32 everywhere).
    fn pass_from_sdr(
        &mut self,
        enc: &mut wgpu::CommandEncoder,
        target: &wgpu::TextureView,
        input: &wgpu::TextureView,
    ) {
        self.cut_point(enc, PassLabel::Fixed("from sdr"));
        let offset = self.slot as u64 * SLOT;
        debug_assert!(self.slot < self.arena_slots, "uniform arena overflow");
        self.slot += 1;
        self.stage(offset, &UniformData::default().bytes());
        let deep = self
            .c
            .deep_pipes()
            .expect("a deep boundary pass with no deep pipes: the resolve gates let one through");
        let layout = &deep.layout_sdr_in;
        let stub = deep.stub.clone();
        let device = &self.device;
        let arena = &self.arena;
        let bg = self.binds.get(
            crate::binds::Layout::SdrIn,
            [Some(input), Some(&stub), Some(&stub)],
            || {
                device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: None,
                    layout,
                    entries: &[
                        wgpu::BindGroupEntry {
                            binding: 0,
                            resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                                buffer: arena,
                                offset: 0,
                                size: wgpu::BufferSize::new(128),
                            }),
                        },
                        wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(input) },
                        wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(&stub) },
                        wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::TextureView(&stub) },
                    ],
                })
            },
        );
        let mut rp = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: None,
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: target,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::DontCare(unsafe { wgpu::LoadOpDontCare::enabled() }),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: self.timer.pass(PassLabel::Fixed("from sdr")),
            occlusion_query_set: None,
            multiview_mask: None,
        });
        self.c.drawn(Slot::Fixed(Pipe::Unpremul as usize));
        rp.set_pipeline(&deep.from_sdr);
        rp.set_bind_group(0, &bg, &[offset as u32]);
        rp.draw(0..3, 0..1);
    }

    /// THE PRECISION BOUNDARY's `to_sdr` (hdr-sources-to-sdr D15): a deep reel's sub-composite
    /// handed over as the SDR rendition — 1:1 into the straight 8-bit working space, over the
    /// deep main layout (the input binds f32).
    fn pass_to_sdr(
        &mut self,
        enc: &mut wgpu::CommandEncoder,
        target: &wgpu::TextureView,
        input: &wgpu::TextureView,
    ) {
        self.cut_point(enc, PassLabel::Fixed("to sdr"));
        let offset = self.slot as u64 * SLOT;
        debug_assert!(self.slot < self.arena_slots, "uniform arena overflow");
        self.slot += 1;
        self.stage(offset, &UniformData::default().bytes());
        let deep = self
            .c
            .deep_pipes()
            .expect("a deep boundary pass with no deep pipes: the resolve gates let one through");
        let stub = deep.stub.clone();
        let device = &self.device;
        let arena = &self.arena;
        let bg = self.binds.get(
            crate::binds::Layout::MainDeep,
            [Some(input), Some(&stub), Some(&stub)],
            || {
                device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: None,
                    layout: &deep.layout,
                    entries: &[
                        wgpu::BindGroupEntry {
                            binding: 0,
                            resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                                buffer: arena,
                                offset: 0,
                                size: wgpu::BufferSize::new(128),
                            }),
                        },
                        wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(input) },
                        wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(&stub) },
                        wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::TextureView(&stub) },
                    ],
                })
            },
        );
        let mut rp = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: None,
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: target,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::DontCare(unsafe { wgpu::LoadOpDontCare::enabled() }),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: self.timer.pass(PassLabel::Fixed("to sdr")),
            occlusion_query_set: None,
            multiview_mask: None,
        });
        self.c.drawn(Slot::Fixed(Pipe::Unpremul as usize));
        rp.set_pipeline(&deep.to_sdr);
        rp.set_bind_group(0, &bg, &[offset as u32]);
        rp.draw(0..3, 0..1);
    }

    /// A DEEP chain pass whose T1 is the 8-bit uint coverage (hdr-sources-to-sdr D15): the frame
    /// is the deep f32, the coverage stays the CPU rasterizer's `Rgba8Uint` — the deep layout
    /// binds f32 everywhere, so the pass binds `DeepPipes::layout_cov_a` (the deep stub at the
    /// unused T2; the layout validates every bound view's form). `pipe` is the twin's pipeline
    /// (cloned: an `Arc` under the hood), `slot` its `Pipe` for the warm flags.
    #[allow(clippy::too_many_arguments)]
    fn pass_deep_cov_t1(
        &mut self,
        enc: &mut wgpu::CommandEncoder,
        pipe: &wgpu::RenderPipeline,
        label: &'static str,
        slot: usize,
        target: &wgpu::TextureView,
        frame: &wgpu::TextureView,
        cov: &wgpu::TextureView,
        u: UniformData,
    ) {
        self.cut_point(enc, PassLabel::Fixed(label));
        let offset = self.slot as u64 * SLOT;
        debug_assert!(self.slot < self.arena_slots, "uniform arena overflow");
        self.slot += 1;
        self.stage(offset, &u.bytes());
        let deep = self
            .c
            .deep_pipes()
            .expect("a deep pass with no deep pipes: the resolve gates let one through");
        let layout = &deep.layout_cov_a;
        let stub = deep.stub.clone();
        let device = &self.device;
        let arena = &self.arena;
        let bg = self.binds.get(
            crate::binds::Layout::DeepCovT1,
            [Some(frame), Some(cov), Some(&stub)],
            || {
                device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: None,
                    layout,
                    entries: &[
                        wgpu::BindGroupEntry {
                            binding: 0,
                            resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                                buffer: arena,
                                offset: 0,
                                size: wgpu::BufferSize::new(128),
                            }),
                        },
                        wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(frame) },
                        wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(cov) },
                        wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::TextureView(&stub) },
                    ],
                })
            },
        );
        let mut rp = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: None,
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: target,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::DontCare(unsafe { wgpu::LoadOpDontCare::enabled() }),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: self.timer.pass(PassLabel::Fixed(label)),
            occlusion_query_set: None,
            multiview_mask: None,
        });
        self.c.drawn(Slot::Fixed(slot));
        rp.set_pipeline(pipe);
        rp.set_bind_group(0, &bg, &[offset as u32]);
        rp.draw(0..3, 0..1);
    }

    /// The T2 shape of [`Self::pass_deep_cov_t1`]: the coverage's uint texture binds at T2 (the
    /// wet/dry mix by coverage — a MaskMix, a matte's mix).
    #[allow(clippy::too_many_arguments)]
    fn pass_deep_cov_t2(
        &mut self,
        enc: &mut wgpu::CommandEncoder,
        pipe: &wgpu::RenderPipeline,
        label: &'static str,
        slot: usize,
        target: &wgpu::TextureView,
        dry: &wgpu::TextureView,
        wet: &wgpu::TextureView,
        cov: &wgpu::TextureView,
        u: UniformData,
    ) {
        self.cut_point(enc, PassLabel::Fixed(label));
        let offset = self.slot as u64 * SLOT;
        debug_assert!(self.slot < self.arena_slots, "uniform arena overflow");
        self.slot += 1;
        self.stage(offset, &u.bytes());
        let deep = self
            .c
            .deep_pipes()
            .expect("a deep pass with no deep pipes: the resolve gates let one through");
        let layout = &deep.layout_cov_b;
        let device = &self.device;
        let arena = &self.arena;
        let bg = self.binds.get(
            crate::binds::Layout::DeepCovT2,
            [Some(dry), Some(wet), Some(cov)],
            || {
                device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: None,
                    layout,
                    entries: &[
                        wgpu::BindGroupEntry {
                            binding: 0,
                            resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                                buffer: arena,
                                offset: 0,
                                size: wgpu::BufferSize::new(128),
                            }),
                        },
                        wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(dry) },
                        wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(wet) },
                        wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::TextureView(cov) },
                    ],
                })
            },
        );
        let mut rp = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: None,
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: target,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::DontCare(unsafe { wgpu::LoadOpDontCare::enabled() }),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: self.timer.pass(PassLabel::Fixed(label)),
            occlusion_query_set: None,
            multiview_mask: None,
        });
        self.c.drawn(Slot::Fixed(slot));
        rp.set_pipeline(pipe);
        rp.set_bind_group(0, &bg, &[offset as u32]);
        rp.draw(0..3, 0..1);
    }

    /// `pass` over a fixed pipe or an assembled plugin pipe (plugin-api-stage1, D5).
    #[allow(clippy::too_many_arguments)]
    fn pass_which(
        &mut self,
        enc: &mut wgpu::CommandEncoder,
        which: Which,
        target: &wgpu::TextureView,
        t0: &wgpu::TextureView,
        t1: &wgpu::TextureView,
        t2: &wgpu::TextureView,
        u: UniformData,
    ) {
        self.pass_which_tables(enc, which, target, t0, t1, t2, u, &[]);
    }

    /// [`Self::pass_which`] with the pipe's tables bound (color-wheels D2): a table pipe reads one
    /// float texture per declared table, the 1×1 stub where none is handed over (the warm paths).
    #[allow(clippy::too_many_arguments)]
    fn pass_which_tables(
        &mut self,
        enc: &mut wgpu::CommandEncoder,
        which: Which,
        target: &wgpu::TextureView,
        t0: &wgpu::TextureView,
        t1: &wgpu::TextureView,
        t2: &wgpu::TextureView,
        u: UniformData,
        tables: &[&wgpu::TextureView],
    ) {
        let label = match (which, self.host_owner) {
            (Which::Fixed(pipe), Some(owner)) => PassLabel::Host(owner, pipe.name()),
            (Which::Fixed(pipe), None) => PassLabel::Fixed(pipe.name()),
            (Which::Plugin(i), _) => PassLabel::Plugin(i),
            (Which::BarrierDeep { pipe, .. }, _) => PassLabel::Plugin(pipe),
        };
        self.cut_point(enc, label);
        let offset = self.slot as u64 * SLOT;
        debug_assert!(self.slot < self.arena_slots, "uniform arena overflow");
        self.slot += 1;
        self.stage(offset, &u.bytes());
        let bg = match which {
            Which::Plugin(i) if self.c.plugin_tables.get(i).copied().unwrap_or(0) > 0 => {
                self.bind_tables(i, t0, t1, t2, tables)
            }
            Which::BarrierDeep { pipe, .. } if self.c.plugin_tables.get(pipe).copied().unwrap_or(0) > 0 => {
                self.bind_tables_deep(pipe, t0, t1, t2, tables)
            }
            _ => self.bind_main(t0, t1, t2),
        };
        let mut rp = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: None,
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: target,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    // SAFETY: the fullscreen triangle of `vs` writes every pixel of the target
                    load: wgpu::LoadOp::DontCare(unsafe { wgpu::LoadOpDontCare::enabled() }),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: self.timer.pass(label),
            occlusion_query_set: None,
            multiview_mask: None,
        });
        match which {
            Which::Fixed(pipe) => {
                self.c.drawn(Slot::Fixed(pipe as usize));
                // the frame's FORM (hdr-sources-to-sdr D11): the deep pass draws the twin from
                // DeepPipes — the resolve gates refused any op whose twin is missing
                if self.deep_pass {
                    let deep = self
                        .c
                        .deep_pipes()
                        .expect("a deep pass with no deep pipes: the resolve gates let one through");
                    rp.set_pipeline(
                        deep.fixed[pipe as usize]
                            .as_ref()
                            .expect("the resolve gates refused an op whose twin is missing"),
                    );
                } else {
                    rp.set_pipeline(&self.c.pipes[pipe as usize])
                }
            }
            Which::Plugin(i) => {
                self.c.drawn(Slot::Plugin(i));
                if self.deep_pass {
                    // THE EXTENDED TAP's deep own pass (hdr-sources-to-sdr D12): the tap's text
                    // on the encoded edges — the planner islands every non-extended one, and
                    // the deep set compiled a pipe for each extended tap
                    let deep = self
                        .c
                        .deep_pipes()
                        .expect("a deep pass with no deep pipes: the resolve gates let one through");
                    rp.set_pipeline(
                        deep.deep_taps.get(i)
                            .and_then(|t| t.as_ref())
                            .expect("an extended tap has its deep pipe: the planner islands the rest"),
                    );
                } else {
                    rp.set_pipeline(&self.c.plugin_pipes[i])
                }
            }
            Which::BarrierDeep { pipe, owner, pass } => {
                self.c.drawn(Slot::Plugin(pipe));
                debug_assert!(self.deep_pass, "a deep barrier pipe outside the deep form");
                // THE EXTENDED BARRIER's deep own pass (color-curves B.1): the plugin's deep
                // text on the encoded edges — the planner islands every pass without one
                let deep = self
                    .c
                    .deep_pipes()
                    .expect("a deep pass with no deep pipes: the resolve gates let one through");
                rp.set_pipeline(
                    deep.deep_barriers.get(owner)
                        .and_then(|p| p.get(pass as usize))
                        .and_then(|p| p.as_ref())
                        .expect("an extended barrier's pass has its deep text: the planner islands the rest"),
                );
            }
        }
        rp.set_bind_group(0, &bg, &[offset as u32]);
        rp.draw(0..3, 0..1);
    }
}

/// The memo key of a plan: the moment's one key (kt-engine `moment_key`) and the run forms' revision (gpu-leftovers D2, found-defects 510):
/// a composite kept while a run ran in one form is not served once it runs in the other.
fn plan_key(plan: &FramePlan<'_>) -> u64 {
    kt_engine::moment_key::moment_key(plan)
        ^ crate::compiled::forms_revision().wrapping_mul(0x9E37_79B9_7F4A_7C15)
}

/// Sub-composites read back for a wand (magic-wand-mask D3): counted, so a test holds them to the changes of the picture.
static WAND_READS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// How many sub-composites were read back for a wand since the process started.
pub fn wand_reads() -> u64 {
    WAND_READS.load(std::sync::atomic::Ordering::Relaxed)
}

/// Pictures the follow pass took through its door (`VideoGpuExec::wand_picture`, wand-follow D9.1): counted beside `WAND_READS`, so a test
/// holds the pass to one readback a frame.
static WAND_PICTURES: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// How many pictures the follow pass composed and read back since the process started.
pub fn wand_pictures() -> u64 {
    WAND_PICTURES.load(std::sync::atomic::Ordering::Relaxed)
}

/// Held stream pictures an engine converted on its device, and read back from another (tests,
/// stream-picture-stays D3).
static HELD_ON_DEVICE: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
static HELD_READ_BACK: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// (held pictures converted on the device, held pictures read back) since the process started.
pub fn held_pictures() -> (u64, u64) {
    use std::sync::atomic::Ordering::Relaxed;
    (HELD_ON_DEVICE.load(Relaxed), HELD_READ_BACK.load(Relaxed))
}

/// The held planes' conversion pipeline and its layout: the arena's uniform, three storage buffers.
fn held_pipeline(device: &wgpu::Device) -> (wgpu::RenderPipeline, wgpu::BindGroupLayout) {
    let storage = |binding: u32| wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Storage { read_only: true },
            has_dynamic_offset: false,
            min_binding_size: None,
        },
        count: None,
    };
    let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("kt-gpu held planes"),
        entries: &[
            wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: true,
                    min_binding_size: wgpu::BufferSize::new(16),
                },
                count: None,
            },
            storage(1),
            storage(2),
            storage(3),
        ],
    });
    let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("kt-gpu held planes"),
        bind_group_layouts: &[Some(&layout)],
        immediate_size: 0,
    });
    let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("held_planes.wgsl"),
        source: wgpu::ShaderSource::Wgsl(include_str!("shaders/held_planes.wgsl").into()),
    });
    let pipe = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("kt-gpu held planes"),
        layout: Some(&pl),
        vertex: wgpu::VertexState {
            module: &module,
            entry_point: Some("vs"),
            buffers: &[],
            compilation_options: Default::default(),
        },
        fragment: Some(wgpu::FragmentState {
            module: &module,
            entry_point: Some("fs"),
            targets: &[Some(wgpu::ColorTargetState {
                format: crate::pool::FORMAT,
                blend: None,
                write_mask: wgpu::ColorWrites::ALL,
            })],
            compilation_options: Default::default(),
        }),
        primitive: wgpu::PrimitiveState::default(),
        depth_stencil: None,
        multisample: wgpu::MultisampleState::default(),
        multiview_mask: None,
        cache: None,
    });
    (pipe, layout)
}

/// A held stream picture read back through the compute host and converted on the processor
/// (`kt_plugin_api::stream::planes_to_rgba`): an executor on another device. `None` — no host, or the
/// job failed.
fn held_frame(h: &kt_engine::video_plan::HeldLayer) -> Option<kt_media::VideoFrame> {
    use kt_plugin_api::compute::{Buf, Init, Job, Step};
    let host = kt_plugin_api::compute::host()?;
    let o = &h.out;
    let lens: Vec<u64> = o.planes.iter().map(|p| p.len).collect();
    let uniform: Vec<u8> = lens
        .iter()
        .flat_map(|n| ((n / 4) as u32).to_le_bytes())
        .chain(0u32.to_le_bytes())
        .collect();
    let max = *lens.iter().max()?;
    let steps = [Step {
        name: "held:copy",
        shader: COPY3,
        uniform: &uniform,
        read: &[Buf(0), Buf(1), Buf(2)],
        write: &[Buf(3), Buf(4), Buf(5)],
        groups: [((max / 4) as u32).div_ceil(64), 1, 1],
    }];
    let buffers = [
        Init::Held(&o.planes[0]),
        Init::Held(&o.planes[1]),
        Init::Held(&o.planes[2]),
        Init::Zero(lens[0]),
        Init::Zero(lens[1]),
        Init::Zero(lens[2]),
    ];
    let mut got = host
        .run(&Job { buffers: &buffers, steps: &steps, reads: &[Buf(3), Buf(4), Buf(5)] })
        .ok()?
        .into_iter();
    let (y, cb, cr) = (got.next()?, got.next()?, got.next()?);
    let mut rgba = Vec::new();
    let _cross = kt_plugin_api::stream::cross(
        lens.iter().sum(),
        o.w as u64 * o.h as u64 * 4,
        kt_time::trace::cross::EXECUTOR,
    );
    kt_plugin_api::stream::planes_to_rgba(
        &y,
        &cb,
        &cr,
        o.pw as usize,
        o.w as usize,
        o.h as usize,
        &mut rgba,
    );
    Some(kt_media::VideoFrame::rgba8(h.pts, o.w, o.h, rgba.into_boxed_slice(), false))
}

/// A held extra output read back through the compute host (fx-graph-outputs D14), its rows unpadded: the not-shared
/// fallback, as `held_frame` is the held picture's.
fn held_extra_bytes(h: &kt_plugin_api::compute::Held, w: u32, hh: u32) -> Option<Vec<u8>> {
    use kt_plugin_api::compute::{Buf, Init, Job, Step};
    let host = kt_plugin_api::compute::host()?;
    let words = (h.len / 4) as u32;
    let uniform: Vec<u8> = [words, 0, 0, 0].iter().flat_map(|n| n.to_le_bytes()).collect();
    let steps = [Step {
        name: "held:copy",
        shader: COPY3,
        uniform: &uniform,
        read: &[Buf(0), Buf(0), Buf(0)],
        write: &[Buf(1), Buf(2), Buf(3)],
        groups: [words.div_ceil(64), 1, 1],
    }];
    let buffers = [Init::Held(h), Init::Zero(h.len), Init::Zero(4), Init::Zero(4)];
    let got = host
        .run(&Job { buffers: &buffers, steps: &steps, reads: &[Buf(1)] })
        .ok()?
        .into_iter()
        .next()?;
    let stride = kt_plugin_api::stream::extra_row_bytes(w) as usize;
    let row = (w * 4) as usize;
    let mut out = Vec::with_capacity(row * hh as usize);
    for y in 0..hh as usize {
        out.extend_from_slice(got.get(y * stride..y * stride + row)?);
    }
    Some(out)
}

/// Three buffers copied word by word (the held planes' read back).
const COPY3: &str = "@group(0) @binding(0) var<uniform> u: vec4<u32>;\n\
    @group(0) @binding(1) var<storage, read> a: array<u32>;\n\
    @group(0) @binding(2) var<storage, read> b: array<u32>;\n\
    @group(0) @binding(3) var<storage, read> c: array<u32>;\n\
    @group(0) @binding(4) var<storage, read_write> x: array<u32>;\n\
    @group(0) @binding(5) var<storage, read_write> y: array<u32>;\n\
    @group(0) @binding(6) var<storage, read_write> z: array<u32>;\n\
    @compute @workgroup_size(64) fn main(@builtin(global_invocation_id) id: vec3<u32>) {\n\
    if id.x < u.x { x[id.x] = a[id.x]; }\n\
    if id.x < u.y { y[id.x] = b[id.x]; }\n\
    if id.x < u.z { z[id.x] = c[id.x]; }\n}\n";

/// Whether a read-back frame goes into the read-back memo (cache-audit cut 4): not on an engine that
/// keeps its bytes-path composites on the device (`keeps_bytes`, the present memo holds them), and not
/// on the window's engine on a card, whose present memo holds the same moments and whose read-backs
/// are rare (an eyedropper, a meter); a CPU device's window engine, and every other engine — reel
/// strips, posters, cells, the slow route — keep it.
pub(crate) fn fills_readback(keeps_bytes: bool, window: bool, cpu: bool) -> bool {
    !keeps_bytes && !(window && !cpu)
}

#[cfg(test)]
mod readback_tests {
    /// t3607 (cache-audit cut 4): the window's engine on a card does not fill the read-back memo; on a
    /// CPU device it does, every other engine does, and an engine keeping its bytes on the device never.
    #[test]
    fn t3607_the_window_on_a_card_fills_no_readback_memo() {
        use super::fills_readback;
        assert!(!fills_readback(false, true, false), "the window's engine on a card");
        assert!(fills_readback(false, true, true), "the window's engine on a CPU device");
        assert!(fills_readback(false, false, false), "an offline engine on a card");
        assert!(fills_readback(false, false, true), "an offline engine on a CPU device");
        assert!(!fills_readback(true, false, true), "the bytes path keeping its composites");
    }
}

#[cfg(test)]
mod refusal_tests {
    use crate::GpuFxEngine;
    use crate::GpuInitError;

    /// An assembled adapter: a name on the given type and backend, the rest as wgpu's own default.
    fn adapter(
        name: &str,
        device_type: wgpu::DeviceType,
        backend: wgpu::Backend,
    ) -> wgpu::AdapterInfo {
        wgpu::AdapterInfo { name: name.to_string(), ..wgpu::AdapterInfo::new(device_type, backend) }
    }

    const WARP: fn() -> wgpu::AdapterInfo =
        || adapter("Microsoft Basic Render Driver", wgpu::DeviceType::Cpu, wgpu::Backend::Dx12);

    /// The words of the door for WARP: the adapter's name and the engine's.
    const REFUSED: &str = "the only adapter is Microsoft Basic Render Driver, which the engine refuses: \
                           unsupported adapter: Microsoft Basic Render Driver (software D3D12): no picture";

    /// t4656 (found-defects 858): the engine's refusal of an adapter, on assembled facts — the real runner's
    /// WARP is refused, by its name whatever its case; llvmpipe, a card and a GL adapter are not; the compile
    /// check runs on WARP too. The machine's own adapter is not asked: no device is opened here, and no flag
    /// of a job is read: a job that requires its GPU runs this test as it is. Under `KT_GPU_ALLOW_WARP=1`
    /// the refusal is not the predicate's to give — the flag lets WARP through — and the test says so and
    /// ends, as a door does (the review of 501c04ad, A8).
    #[test]
    fn t4656_the_engine_refuses_warp_alone() {
        if std::env::var("KT_GPU_ALLOW_WARP").as_deref() == Ok("1") {
            eprintln!(
                "skipped: KT_GPU_ALLOW_WARP=1 stands, and the predicate reads it: WARP is let through, so the refusal cannot be read here"
            );
            return;
        }
        let refused = GpuFxEngine::engine_refusal(&WARP(), false).expect_err("WARP is refused");
        assert!(
            matches!(&refused, GpuInitError::Unsupported(t) if t == "Microsoft Basic Render Driver (software D3D12): no picture"),
            "{refused:?}"
        );
        assert!(
            GpuFxEngine::engine_refusal(&WARP(), true).is_ok(),
            "the compile check runs on WARP (t1650)"
        );
        let lower =
            adapter("microsoft basic render driver", wgpu::DeviceType::Cpu, wgpu::Backend::Dx12);
        assert!(
            GpuFxEngine::engine_refusal(&lower, false).is_err(),
            "the name is read without its case"
        );
        let lava = adapter(
            "llvmpipe (LLVM 20.1.2, 256 bits)",
            wgpu::DeviceType::Cpu,
            wgpu::Backend::Vulkan,
        );
        assert!(
            GpuFxEngine::engine_refusal(&lava, false).is_ok(),
            "lavapipe is a full-fledged adapter"
        );
        let card = adapter(
            "NVIDIA GeForce RTX 3060",
            wgpu::DeviceType::DiscreteGpu,
            wgpu::Backend::Vulkan,
        );
        assert!(GpuFxEngine::engine_refusal(&card, false).is_ok(), "a card");
        let gl = adapter(
            "ANGLE (Intel, Mesa Intel(R) Graphics, OpenGL 4.6)",
            wgpu::DeviceType::IntegratedGpu,
            wgpu::Backend::Gl,
        );
        assert!(GpuFxEngine::engine_refusal(&gl, false).is_ok(), "a GL adapter");
    }

    /// t4657: what a test's door says, and the two flags of the refusal — in children of this test, each with
    /// the two variables of its own: with neither, WARP is refused and the door skips with the adapter's name,
    /// llvmpipe stands open and no adapter skips as before; `KT_GPU_ALLOW_WARP=1` lets WARP through and the
    /// door stands open; `KT_REQUIRE_GPU=1` turns a door's skip into a panic that names the adapter. The
    /// parent reads its children's ends alone: a job that requires its GPU runs this test as it is. No device
    /// is opened.
    #[test]
    fn t4657_the_door_and_the_flags_of_the_refusal() {
        const CHILD: &str = "KT_T4657_CHILD";
        use crate::test_door;
        let lava = adapter(
            "llvmpipe (LLVM 20.1.2, 256 bits)",
            wgpu::DeviceType::Cpu,
            wgpu::Backend::Vulkan,
        );
        if let Ok(mode) = std::env::var(CHILD) {
            match mode.as_str() {
                "plain" => {
                    assert!(
                        GpuFxEngine::engine_refusal(&WARP(), false).is_err(),
                        "without a flag WARP is refused"
                    );
                    assert_eq!(test_door(Ok(&WARP())).unwrap_err(), REFUSED);
                    assert!(test_door(Ok(&lava)).is_ok(), "lavapipe stands open");
                    let none = GpuInitError::NoAdapter(
                        "vulkan drivers/libraries could not be loaded".into(),
                    );
                    assert_eq!(
                        test_door(Err(&none)).unwrap_err(),
                        "wgpu adapter unavailable (no wgpu adapter: vulkan drivers/libraries could not be loaded)"
                    );
                }
                "allow" => {
                    assert!(
                        GpuFxEngine::engine_refusal(&WARP(), false).is_ok(),
                        "KT_GPU_ALLOW_WARP=1 lets WARP through"
                    );
                    assert!(test_door(Ok(&WARP())).is_ok(), "and a door stands open on it");
                }
                _ => {
                    let said = std::panic::catch_unwind(|| test_door(Ok(&WARP())))
                        .expect_err("KT_REQUIRE_GPU=1: a door does not skip");
                    let said = said
                        .downcast_ref::<String>()
                        .cloned()
                        .or_else(|| said.downcast_ref::<&str>().map(|s| s.to_string()));
                    assert!(
                        said.as_deref().is_some_and(|s| s.starts_with("KT_REQUIRE_GPU=1, but the only adapter is Microsoft Basic Render Driver")),
                        "the panic names the adapter: {said:?}"
                    );
                }
            }
            return;
        }
        let children: [(&str, Vec<(&str, &str)>); 3] = [
            ("plain", Vec::new()),
            ("allow", vec![("KT_GPU_ALLOW_WARP", "1")]),
            ("require", vec![("KT_REQUIRE_GPU", "1")]),
        ];
        for (mode, vars) in children {
            let out = std::process::Command::new(std::env::current_exe().unwrap())
                .args([
                    "--exact",
                    "engine::refusal_tests::t4657_the_door_and_the_flags_of_the_refusal",
                    "--nocapture",
                ])
                .env(CHILD, mode)
                .env_remove("KT_REQUIRE_GPU")
                .env_remove("KT_GPU_ALLOW_WARP")
                .envs(vars)
                .output()
                .expect("the child runs");
            let said = format!(
                "{}{}",
                String::from_utf8_lossy(&out.stdout),
                String::from_utf8_lossy(&out.stderr)
            );
            assert!(out.status.success(), "the child `{mode}` ended by {:?}\n{said}", out.status);
        }
    }
}

#[cfg(test)]
mod lost_refusal_tests {
    use super::{InFlight, RingSlot};
    use kt_engine::{GpuExecError, VideoGpuExec};
    use std::sync::{Arc, Mutex};

    /// t4659 (video-device-recovery D1, task 1.1): a mapping refused while the device is alive is
    /// the SITE's `Refused` with the state's words, never `DeviceLost`, and the device's flag is
    /// not set — wgpu hands a refused mapping to its callback and to nobody else, so a slip of
    /// the ring's bookkeeping reads as our bug, not as a loss. Two halves on a real device: a
    /// second map request while the first stands (the refusal reaches only the second callback),
    /// and the slot's map that did not stand driven through the real `collect` door. Skips where
    /// no device stands; under `KT_REQUIRE_GPU=1` that is a failure.
    #[test]
    fn t4659_a_refused_mapping_is_refused_not_lost() {
        if crate::testkit::no_gpu(|| {}) {
            assert!(
                std::env::var("KT_REQUIRE_GPU").as_deref() != Ok("1"),
                "KT_REQUIRE_GPU=1, but no video device: t4659's two halves need a real one"
            );
            eprintln!("skipped: no video device — t4659's two halves need a real one");
            return;
        }
        // the loss store is process-wide: this test reads its count in a before/after pair, so
        // it holds the store's own test lock (errors::tests::loss_state) — a parallel noting
        // test of the same binary must not move the count between the two reads
        let _seq = crate::errors::tests::loss_state();
        let engine = crate::testkit::engine();
        // the device's key in the loss store — the guarded door's own form (`Arc::as_ptr`)
        let key = std::sync::Arc::as_ptr(&engine.locked().device) as usize as u64;
        let before = crate::errors::losses();
        // half 1: a second map request on a buffer whose first still stands — wgpu refuses it
        // into the second callback; the loss store hears nothing of it
        let first = Arc::new(Mutex::new(None));
        let second = Arc::new(Mutex::new(None));
        {
            let (f, s) = (first.clone(), second.clone());
            engine.with_device(|dev, q| {
                let buf = dev.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("t4659"),
                    size: 256,
                    usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                });
                buf.slice(..)
                    .map_async(wgpu::MapMode::Read, move |r| *f.lock().unwrap() = Some(r.is_ok()));
                buf.slice(..)
                    .map_async(wgpu::MapMode::Read, move |r| *s.lock().unwrap() = Some(r.is_ok()));
                q.submit([]);
                let _ = dev.poll(wgpu::PollType::Wait { submission_index: None, timeout: None });
            });
        }
        assert_eq!(*first.lock().unwrap(), Some(true), "the first request stands");
        assert_eq!(*second.lock().unwrap(), Some(false), "wgpu refuses the second request");
        assert_eq!(crate::errors::losses(), before, "a refused mapping reaches no loss store");
        assert!(crate::errors::lost_by_key(key).is_none(), "the device's flag is not set");
        // half 2: the slot's map that did not stand, through the real collect door — the site's
        // answer carries the state's words, and the flag-first door does not turn it into a loss
        {
            {
                let mut g = engine.locked();
                if g.ring.is_empty() {
                    g.ring.push(None);
                }
                g.ring[0] = Some(RingSlot {
                    buf: g.device.create_buffer(&wgpu::BufferDescriptor {
                        label: Some("t4659 slot"),
                        size: 4 * 4 * 4,
                        usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
                        mapped_at_creation: false,
                    }),
                    bpr: 16,
                    w: 4,
                    h: 4,
                    mapped: Arc::new(std::sync::Mutex::new(Some(false))),
                });
                let sub = g.queue.submit([]);
                g.in_flight.push_back(InFlight {
                    ticket: 7,
                    slot: 0,
                    complete: true,
                    gpu: Some(sub),
                    out_w: 4,
                    out_h: 4,
                    planes: None,
                    drawn: None,
                });
            }
            let mut out = Vec::new();
            let r = VideoGpuExec::collect(engine.as_ref(), 7, &mut out);
            match r {
                Err(GpuExecError::Refused { what: "read", text }) => {
                    assert!(
                        text.contains("the slot's map did not stand"),
                        "the site's own words: {text}"
                    );
                }
                other => panic!("the site's answer is Refused, never lost or ok: {other:?}"),
            }
            assert!(
                crate::errors::lost_by_key(key).is_none(),
                "the site's refusal sets no flag"
            );
        }
    }
}

#[cfg(test)]
mod island_planning_tests {
    use super::*;

    /// The islands' edges in the planner (hdr-sources-to-sdr D12): a deep plan wraps every run
    /// of 8-bit kernels in one Island pair (adjacent islands share the conversion); the
    /// extended taps and the geometry stand bare; an 8-bit chain's plan carries no Island at
    /// all.
    #[test]
    fn t3888_the_planner_groups_the_islands() {
        kt_plugins_builtin::install();
        let grade = FxInstance::plugin("color_grade").expect("color_grade is a built-in");
        let poster = FxInstance::plugin("posterize").expect("posterize is a built-in");
        let blur = FxInstance::plugin("blur").expect("blur is a built-in");
        // grade(deep) + posterize(island) + blur(island) + grade(deep): ONE island pair around
        // the two 8-bit slots
        let fx = vec![grade.clone(), poster.clone(), blur.clone(), grade.clone()];
        let plan = kt_fx::plan::plan_chain_in(&fx, 64, 64, 1, 64, 64, 0.5, None, 0, &[], None, true);
        let mut opens = 0;
        let mut closes = 0;
        for (k, op) in plan.ops.iter().enumerate() {
            match op {
                kt_fx::plan::PlanOp::Island { open: true } => {
                    opens += 1;
                    assert_eq!(k, 1, "the island opens right after the deep grade");
                }
                kt_fx::plan::PlanOp::Island { open: false } => {
                    closes += 1;
                    assert_eq!(k, 4, "the island closes before the last grade");
                }
                _ => {}
            }
        }
        assert_eq!((opens, closes), (1, 1), "adjacent islands share one conversion");
        // an 8-bit chain's plan: no Island at all
        let plan8 = kt_fx::plan::plan_chain_in(&fx, 64, 64, 1, 64, 64, 0.5, None, 0, &[], None, false);
        assert!(
            plan8.ops.iter().all(|o| !matches!(o, kt_fx::plan::PlanOp::Island { .. })),
            "an 8-bit chain's plan is untouched by the islands"
        );
        // the mark: the island slots say so
        assert!(kt_fx::plan::is_island_effect(&poster) && kt_fx::plan::is_island_effect(&blur));
        assert!(!kt_fx::plan::is_island_effect(&grade));
    }
}
