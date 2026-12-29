//! The barrier contract (plugin-api-barriers, D1–D3): a video effect that needs the neighbourhood
//! of a pixel — blur, glow, edges, a mosaic — runs as a pass of its own between geometry series.
//!
//! A barrier plugin gives two things, both pure:
//! - the GPU pass graph (`BarrierKernel::gpu`): the host's nodes (resample, premultiplication,
//!   save) and the plugin's fragment passes (`BarrierKernel::shaders`, each compiled ONCE per
//!   executor over the host's `common.wgsl`), with its uniforms computed here in f64 and rounded to
//!   f32 once;
//! - its relation to alpha (`Decl.alpha`).
//!
//! The K× rule (`res_scale`) is the host's: the planner decides K and hands it over; the kernel only
//! scales its pixel geometry by it (the look is the same, at K=1 the former code).

use crate::Cooked;

/// The largest K the planner hands a barrier (kt-fx `plan_chain`: the quantum of the zoom, ceiling 4).
pub const MAX_RES_SCALE: u32 = 4;
/// The ceiling of an intermediate buffer's side — a project constant, not a device limit (kt-fx
/// `MAX_INTER_DIM`, the same number).
pub const MAX_INTER_DIM: u32 = 4096;

/// The counter-based hash of the grain (lowbias32; kt-fx `noise_hash` re-exports it): integer and
/// stateless.
pub use crate::generator::lowbias32 as noise_hash;

/// The frame's grain seed from its burst index (noise, vhs; kt-fx `noise_seed` re-exports it).
#[inline]
pub fn noise_seed(burst_index: i64) -> u32 {
    noise_hash(burst_index as u32)
}

/// A frame on the CPU side of the host (a generator's or a stream stage's input): straight RGBA8,
/// `w×h`. kt-fx re-exports it.
pub struct Frame {
    pub w: u32,
    pub h: u32,
    pub rgba: Vec<u8>,
    pub has_alpha: bool,
}

/// How a step relates to alpha (R.53, item 417): exactly one, declared.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AlphaRel {
    /// The alpha of the input passes through (it stays silent in the fold).
    #[default]
    Preserves,
    /// It may CREATE transparency (greenscreen by key).
    Produces,
    /// It guarantees an opaque output.
    Destroys,
}

/// What a barrier's GPU graph is built against: the frame at this point of the chain.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GpuCtx {
    pub w: u32,
    pub h: u32,
    pub res_scale: u32,
    /// The alpha of the frame at this point as the chain's fold knows it; `None` — the fold is
    /// silent, so it is the source's (`src_has_alpha`).
    pub alpha: Option<bool>,
    pub src_has_alpha: bool,
    pub burst_index: i64,
    /// The extra outputs a wire reads, a bit per output (bit `k − 1` for output `k`, fx-graph-outputs D2): the graph
    /// gives each by a [`Node::Out`] and nothing for one nobody reads.
    pub outputs: u8,
    /// The node's further picture inputs that are wired, a bit per input (bit `k` for [`Slot::In`]`(k)`; fx-graph-outputs
    /// D11): a graph reads only those.
    pub inputs: u8,
    /// THE PLAN'S PRECISION (hdr-sources-to-sdr D11, color-curves B.1): the graph and the tables take
    /// the deep form when it is set — the frame is the linear-light working space, an extended kernel
    /// reads the encoded extended values, and a table covers its extended range. `false` — the 8-bit
    /// form, whose graphs and tables are today's.
    pub deep: bool,
}

impl GpuCtx {
    /// Whether the frame here has alpha: the fold's word, or the source's when the fold is silent.
    pub fn has_alpha(&self) -> bool {
        self.alpha.unwrap_or(self.src_has_alpha)
    }
}

/// The most rows a table has (color-wheels D2): a project constant, not a device limit.
pub const MAX_TABLE: usize = 4096;

/// A texture a pass reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Slot {
    /// The barrier's input.
    Src,
    /// The previous node's output.
    Prev,
    /// The output a `Save(n)` kept.
    Saved(u8),
    /// The node's picture input `k` past its main one (fx-graph-outputs D11): 0 its second input, 1.. its further
    /// ones, as the slot's wiring names them. Read only when [`GpuCtx::inputs`] says it is wired.
    In(u8),
    /// The plugin's 1D table `i` (color-wheels D2): `i < Decl.tables`; a float texture `L×1` read by
    /// `textureLoad` only (no sampler: a table must not be filtered).
    Table(u8),
    /// Nothing (a 1×1 stub).
    None,
}

/// One node of a barrier's GPU graph. The graph starts with `Prev = Src`; each node but `Save`
/// produces the next `Prev`; the barrier's output is the last `Prev`, at the frame size.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Node {
    /// Keep the current `Prev` as `Saved(n)` (no pass).
    Save(u8),
    /// The host's premultiplication of `Prev` (R.53, item 418).
    Premul,
    Unpremul,
    /// The host's bilinear resample of `Prev` to `w×h`.
    Resample { w: u32, h: u32 },
    /// The plugin's fragment pass `shaders()[shader]` at the frame size, reading up to three slots
    /// as `T0..T2`; `u`/`f` are the pass's `P.u0..u1`/`P.f0..f1`.
    Pass { shader: u8, inputs: [Slot; 3], u: [u32; 8], f: [f32; 8] },
    /// The same pass rendered at `w×h` instead of the frame size (vhs-tape-simulation, D6): a
    /// signal grid of its own resolution (the VHS standard's 4 fsc grid). Its output is the next
    /// `Prev` at that size; the graph must still end at the frame size.
    PassAt { shader: u8, inputs: [Slot; 3], u: [u32; 8], f: [f32; 8], w: u32, h: u32 },
    /// The plugin's pass rendered at the frame size into the node's extra output `out` (1..): `Prev` stays as it
    /// was (fx-graph-outputs D2). Emitted only for an output [`GpuCtx::outputs`] names.
    Out { out: u8, shader: u8, inputs: [Slot; 3], u: [u32; 8], f: [f32; 8] },
}

/// The points of the slot's curve rows, by the row's name (color-curves D2): `None` — the row is
/// unset, its curve is at its default, and the KERNEL maps that to its own neutral (only the
/// kernel knows which of its rows are tone and which attribute). The host packs the slot's stored
/// points ([`kt_plugin_api::MAX_CURVE_POINTS`] at most, sorted, deduplicated, clamped).
pub type CurveRead<'a> = &'a dyn Fn(&str) -> Option<Vec<[f64; 2]>>;

/// The kernel of a barrier plugin.
pub trait BarrierKernel: Send + Sync {
    /// The parameters prepared ONCE per frame (clamped, cast); the default — the values themselves.
    fn cook(&self, p: &[f64]) -> Cooked {
        let mut k = [0.0; 8];
        let n = p.len().min(8);
        k[..n].copy_from_slice(&p[..n]);
        k
    }
    /// The plugin's fragment passes (WGSL with `fn fs`, over the host's `common.wgsl`); empty — a
    /// barrier without a GPU kernel (refused for a built-in).
    fn shaders(&self) -> &'static [&'static str] {
        &[]
    }
    /// A short name for each pass of `shaders()`, in the same order (gpu-pass-cost): what the
    /// telemetry journal's GPU record calls it. Empty — the host calls them `p0`, `p1`, ….
    fn pass_names(&self) -> &'static [&'static str] {
        &[]
    }
    /// The passes of `shaders()` that keep one 32-bit word per texel, as a bit per index: their
    /// target is `R32Uint`, not `Rgba8Uint`, and they write and read the word in `.x`: no four
    /// channels unpacked and packed back per load.
    fn word_passes(&self) -> u32 {
        0
    }
    /// The GPU graph for this frame; an empty graph is a passthrough (drop_shadow on an opaque frame).
    fn gpu(&self, _k: &Cooked, _g: &GpuCtx, _out: &mut Vec<Node>) {}
    /// The GPU graph from the passport values; the default cooks them ([`BarrierKernel::cook`]) and asks
    /// [`BarrierKernel::gpu`].
    fn gpu_values(&self, values: &[f64], g: &GpuCtx, out: &mut Vec<Node>) {
        self.gpu(&self.cook(values), g, out)
    }
    /// [`gpu_values`] with the slot's curve rows (color-curves D2): a kernel whose graph depends on
    /// a curve (the curves' attribute stage is skipped while its five rows are at rest) overrides
    /// this; the default ignores `curves` and asks [`gpu_values`](Self::gpu_values). The host calls
    /// ONLY this form.
    fn gpu_values_curves(&self, values: &[f64], curves: CurveRead<'_>, g: &GpuCtx, out: &mut Vec<Node>) {
        let _ = curves;
        self.gpu_values(values, g, out)
    }
    /// The table `i` (`i < Decl.tables`) for these values and curve rows (color-wheels D2): rows of
    /// four `f32` computed in f64 over the frozen math; 1..=`MAX_TABLE` rows, the same count for
    /// one plan. The default — no table.
    fn table(&self, _i: u8, _values: &[f64], _curves: CurveRead<'_>, _cx: &GpuCtx) -> Vec<[f32; 4]> {
        Vec::new()
    }
    /// The DEEP forms of the passes (hdr-sources-to-sdr D12, color-curves B.1): one self-contained
    /// text per entry of [`Self::shaders`] whose pass can run in a 16-bit chain — reading the
    /// encoded extended values, writing the linear light. An extended kernel whose pass has no deep
    /// text here never runs that pass deep: the PLANNER islands the barrier op (kt_fx::plan; the
    /// kind's own tap keeps its deep pipe — that declaration is per effect, this list is per pass).
    /// Empty — the default (the 8-bit texts of every built-in today but the curves).
    fn deep_shaders(&self) -> &'static [&'static str] {
        &[]
    }
}

/// Check a graph's shape (D5): every `Saved(n)` read after its `Save(n)`, every pass a shader the
/// kernel has, no resample side of zero or above `max_dim`, no `Save` last, and the output at the frame size (a
/// graph of host nodes alone is legal — blur is a mip down and up). The registry runs it on the
/// defaults and the top; the host in debug on every frame.
/// A pass's input slots: a `Saved` after its `Save`, an `In` only when wired, a `Table(i)` only
/// under `Decl.tables`.
fn check_slots(inputs: &[Slot; 3], saved: &[bool; 256], g: &GpuCtx, tables: u8) -> Result<(), String> {
    for s in inputs {
        match s {
            Slot::Saved(i) if !saved[*i as usize] => return Err(format!("a pass reads Saved({i}) before it is saved")),
            Slot::In(k) if *k >= 8 || g.inputs & (1 << k) == 0 => return Err(format!("a pass reads input {k}, which is not wired")),
            Slot::Table(i) if *i >= tables => return Err(format!("a pass reads Table({i}), which the declaration does not count")),
            _ => {}
        }
    }
    Ok(())
}

/// Which tables a graph's passes read (a declared one nobody reads is refused).
fn mark_tables(inputs: &[Slot; 3], read: &mut [bool; 256]) {
    for s in inputs {
        if let Slot::Table(i) = s {
            read[*i as usize] = true;
        }
    }
}

pub fn check_graph(nodes: &[Node], shaders: usize, g: &GpuCtx, max_dim: u32, tables: u8) -> Result<(), String> {
    let mut saved = [false; 256];
    let mut size = (g.w, g.h);
    let mut table_read = [false; 256];
    for n in nodes {
        match n {
            Node::Save(i) => saved[*i as usize] = true,
            Node::Premul | Node::Unpremul => {}
            Node::Resample { w, h } => {
                if *w == 0 || *h == 0 || *w > max_dim || *h > max_dim {
                    return Err(format!("a resample to {w}x{h} (the ceiling is {max_dim})"));
                }
                size = (*w, *h);
            }
            Node::Out { out, shader, inputs, .. } => {
                if *out == 0 || *out as usize > crate::MAX_OUTPUTS {
                    return Err(format!("an extra output {out}"));
                }
                if g.outputs & (1 << (*out - 1)) == 0 {
                    return Err(format!("output {out} is given though no wire reads it"));
                }
                if *shader as usize >= shaders {
                    return Err(format!("a pass names shader {shader} of {shaders}"));
                }
                check_slots(inputs, &saved, g, tables)?;
                mark_tables(inputs, &mut table_read);
            }
            Node::Pass { shader, inputs, .. } | Node::PassAt { shader, inputs, .. } => {
                if *shader as usize >= shaders {
                    return Err(format!("a pass names shader {shader} of {shaders}"));
                }
                check_slots(inputs, &saved, g, tables)?;
                mark_tables(inputs, &mut table_read);
                size = match n {
                    Node::PassAt { w, h, .. } => {
                        if *w == 0 || *h == 0 || *w > max_dim || *h > max_dim {
                            return Err(format!("a pass at {w}x{h} (the ceiling is {max_dim})"));
                        }
                        (*w, *h)
                    }
                    _ => (g.w, g.h),
                };
            }
        }
    }
    // a graph ending on `Save` would hand its last texture to the saved list, which the host
    // releases while the output still reads it
    for k in 1..=crate::MAX_OUTPUTS.min(8) as u8 {
        if g.outputs & (1 << (k - 1)) != 0 && !nodes.iter().any(|n| matches!(n, Node::Out { out, .. } if *out == k)) {
            return Err(format!("output {k} is read and the graph does not give it"));
        }
    }
    // a declared table no pass reads is a texture the host would build for nothing
    for (i, read) in table_read.iter().enumerate() {
        if (i as u8) < tables && !read {
            return Err(format!("Table({i}) is declared and no pass reads it"));
        }
    }
    if matches!(nodes.last(), Some(Node::Save(_))) {
        return Err("the graph ends on a Save".into());
    }
    if size != (g.w, g.h) {
        return Err(format!("the graph ends at {}x{}, not at the frame size {}x{}", size.0, size.1, g.w, g.h));
    }
    Ok(())
}
