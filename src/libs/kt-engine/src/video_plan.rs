//! Frame plan (R.29): the STRUCTURE of the composition at moment t, built before
//! the choice of backend. The Vegas order, dissolve pairs, solo fades, levels —
//! are decided once in `VideoRenderer` (video.rs, build_plan); the one executor is the GPU (crate
//! kt-gpu, injected from above, kt-engine does not depend on it; invariant No. 7).

use std::sync::Arc;

use kt_cache::SourceId;
use kt_media::VideoFrame;
use kt_model::FxInstance;
use kt_time::Tick;

/// The layer's resolved 3D camera: since R.44 it lives in kt-fx (`kt_fx::geom::Cam3d`)
/// — Pan3d is computed by BOTH backends, and the shared homography math
/// sits alongside the rest of the shared parametrics (`pan_frame`/`cam_at`).
pub use kt_fx::geom::Cam3d;

/// A layer's chain in a plan (frame-work-by-edit, found-defects 168): borrowed from the renderer when
/// it has no live curves; with curves, the chain resolved at the plan's moment, SHARED by every plan
/// of that (layer, moment) — the probe, the composite, a retry, the loop fill — through the
/// renderer's memo; `Owned` for a chain a plan's own code changed (a stream stage's front).
#[derive(Debug, Clone)]
pub enum LayerChain<'a> {
    Borrowed(&'a [FxInstance]),
    Shared(Arc<[FxInstance]>),
    Owned(Vec<FxInstance>),
}

impl std::ops::Deref for LayerChain<'_> {
    type Target = [FxInstance];
    fn deref(&self) -> &[FxInstance] {
        match self {
            LayerChain::Borrowed(s) => s,
            LayerChain::Shared(a) => a,
            LayerChain::Owned(v) => v,
        }
    }
}

impl LayerChain<'_> {
    /// The chain to change: copied once if borrowed or shared.
    pub fn to_mut(&mut self) -> &mut Vec<FxInstance> {
        if !matches!(self, LayerChain::Owned(_)) {
            kt_time::cost::add(kt_time::cost::Cost::ChainClone, 1);
            *self = LayerChain::Owned(self.to_vec());
        }
        match self {
            LayerChain::Owned(v) => v,
            _ => unreachable!("made owned above"),
        }
    }
}

/// The source of one layer: the pre-FX frame (already read from the cache when the
/// plan is built — recency is ALWAYS bumped, the coverage bars do not “cool down”) +
/// the clip's FX chain.
pub struct LayerSrc<'a> {
    pub source: SourceId,
    /// Index of the pre-FX frame in the cache (source pts in ticks).
    pub cache_idx: i64,
    /// The CONTENT SERIAL NUMBER of the frame (R.53, item 409). The addresses
    /// `(source, cache_idx, size)` are not enough: for a generator with new
    /// parameters, and for a file that came back in place of a placeholder, the address is THE SAME,
    /// while the bytes differ — by address the GPU would return the old texture and the
    /// old memoized composite (t496, t211).
    pub content: u64,
    /// What names the frame whether or not it is decoded now (durable-moment-key D2).
    pub leaf: Leaf,
    /// The layer's CHAIN INPUT (R.46, item 318; refined in R.58, item 459): the frame
    /// that the chain receives is `src_scale` times larger than Quality. 1 —
    /// exactly Quality, as it always was. For a LEAF this is the decode scale step;
    /// for a REEL it is `min(the reel's step, how much this instance's chain asks for)`:
    /// the reel's step is one for all its instances, but
    /// not every chain can consume it (`NestSrc::fit_to`).
    pub src_scale: u32,
    /// Layer input: a ready pre-FX frame or a SUBTREE (R.50).
    pub input: LayerInput<'a>,
    /// The chain WITH automation already applied (R.30): curves are resolved
    /// once when the plan is built — both executors see the ready
    /// parameters. Without curves — a borrow from VideoClip (zero clones).
    pub fx: LayerChain<'a>,
    /// The chain's wiring aligned with `fx` (fx-graph-dag D3): empty — a line. The executor lowers
    /// it with `kt_fx::plan::lower` into the one plan (invariant 7).
    pub fx_in: &'a [kt_model::SlotInputs],
    /// The layer's other reads (fx-graph-dag D2): read `k` is `reads[k].1`, a layer of the same event
    /// over its own line, whose finished frame stands at chain slot `reads[k].0`. Empty — one read.
    pub reads: Vec<(usize, LayerSrc<'a>)>,
    /// Names the chain in the executor's keys.
    pub fx_hash: u64,
    /// The event the layer is of, the same on every frame of it: its chain's hash before a stream stage mixes in the
    /// decoded frame's key (`fx_hash` then moves every frame). A cached render's shape reads it (cached-final-render D4).
    pub event: u64,
    /// Clip progress 0..1 (CamMotion).
    pub u: f64,
    /// Some — the chain has a 3D effect (the camera is resolved by t). Since R.44
    /// Pan3d is computed by BOTH backends (inverse homography in the fused pass);
    /// None when there is 3D in the chain — the effect is skipped, as before without a camera.
    pub cam3d: Option<Cam3d>,
    /// Frame blending (R.37 C5, the mode “Frames: blending”): WHAT and with what
    /// weight `frame` is blended. `None` — “nearest” or there is no warp,
    /// the path stays byte-for-byte as before.
    ///
    /// The BLEND itself is done HERE, in the plan's common code, not in the executors:
    /// invariant No. 7 — “the composition code is one, the backend is an execution
    /// parameter”. Otherwise the same arithmetic would have to be kept
    /// in sync in two places.
    ///
    /// The field lives in the layer, NOT as a separate `PlanLayer` branch: blending is a
    /// property of the source of ONE clip, and such a clip may stand under
    /// any of the branches, including both halves of a `Dissolve`.
    pub blend: Option<LayerBlend>,
    /// BLEND MODE of this layer onto the layers BELOW (R.62, change B).
    /// `Normal` — the previous `alpha_over` byte for byte, and GOLDEN_VIDEO rests on it;
    /// the others are computed by the `blend_over` pass in WGSL. The field lives in the layer, not as a separate
    /// `PlanLayer` branch: overlay is a property of ANY layer, not of a special kind.
    pub blend_mode: kt_model::BlendMode,
    /// Context of the leading “Geometry” node (R.62): the source kind and the
    /// allowed conform rule. Both executors pass it to
    /// the chain planner — the frame is computed by one code.
    pub lead: Option<kt_fx::conform::LeadCtx>,
    /// Mask application points of the chain (shape-masks), the masks already evaluated at this
    /// frame. Empty — no masks: the chain, the plan and the bytes are the earlier ones.
    pub masks: Vec<kt_fx::mask::MaskOp>,
}

/// Layer input: a frame or a sub-composite of a nested reel (R.50, wave B).
///
/// A nesting does NOT get a `PlanLayer` branch of its own, on purpose: it is a clip, it has
/// a level, a solo fade, `u`, a camera, and it may be a half of a
/// `Dissolve`. A separate branch would duplicate the logic of level and fades in
/// BOTH executors — exactly what invariant 7 is against. Only the
/// SOURCE of the layer's pre-FX frame changes.
pub enum LayerInput<'a> {
    /// Pre-FX frame; None — starvation.
    Frame(Option<Arc<VideoFrame>>),
    /// Subtree: the reel's plan, assembled on the instance's INNER time.
    Nest(Box<NestSrc<'a>>),
    /// A stream stage's picture left on the compute host's device (stream-picture-stays D3): an
    /// executor on that device converts its planes there; any other reads them back. Present, opaque,
    /// the layer's decode size — keyed as the `Frame` it stands for.
    Held(Arc<HeldLayer>),
    /// A stream stage's input with the extra outputs a wire reads beside it (fx-graph-outputs D14): the inner input
    /// is the layer's picture as ever, each extra the picture of one read output.
    Outputs(Box<LayerInput<'a>>, Arc<Vec<kt_plugin_api::stream::StreamExtra>>),
}

/// A held stream picture: the planes and the moment it is of.
pub struct HeldLayer {
    pub out: kt_plugin_api::stream::HeldStreamOut,
    pub pts: Tick,
}

impl<'a> LayerInput<'a> {
    /// A ready frame, if the input is a frame. For a subtree it is always `None`:
    /// it still has to be executed.
    pub fn frame(&self) -> Option<&Arc<VideoFrame>> {
        match self {
            LayerInput::Frame(f) => f.as_ref(),
            LayerInput::Outputs(i, _) => i.frame(),
            LayerInput::Nest(_) | LayerInput::Held(_) => None,
        }
    }

    /// The held stream picture, if the input is one.
    pub fn held(&self) -> Option<&Arc<HeldLayer>> {
        match self {
            LayerInput::Held(h) => Some(h),
            LayerInput::Outputs(i, _) => i.held(),
            _ => None,
        }
    }

    pub fn nest(&self) -> Option<&NestSrc<'a>> {
        match self {
            LayerInput::Nest(n) => Some(n),
            LayerInput::Outputs(i, _) => i.nest(),
            LayerInput::Frame(_) | LayerInput::Held(_) => None,
        }
    }

    /// The input with no extra outputs (the picture the layer's chain reads).
    pub fn base(&self) -> &LayerInput<'a> {
        match self {
            LayerInput::Outputs(i, _) => i.base(),
            other => other,
        }
    }

    /// The extra outputs a wire reads, if any (fx-graph-outputs D14).
    pub fn outputs(&self) -> &[kt_plugin_api::stream::StreamExtra] {
        match self {
            LayerInput::Outputs(_, e) => e,
            _ => &[],
        }
    }
}

/// Subtree of the nesting.
pub struct NestSrc<'a> {
    /// The reel's address — it is also the `SourceId` of the sub-composite in the cache.
    pub seq: kt_model::MediaId,
    /// The hash of the reel's REVISION: an edit inside touches no field of the
    /// instance, and without it the memo would return stale data.
    pub content_hash: u64,
    /// The inner time at which the plan was assembled (the memoization key).
    /// CONTINUOUS (R.56, item 448): a reel has no frames to
    /// snap to, and rounding turned the animation inside a slowed
    /// composition into two-frame steps.
    pub inner_t: Tick,
    /// Frame blending is inherited onto the content (R.56, item 448): the leaves
    /// inside read the PAIR. The flag is part of the GPU plan key: the same reel and time in two modes give different
    /// bytes.
    pub blend: bool,
    /// The reel's STEP (R.50 B5): `plan.out_w == nest_scale × Quality`
    /// of the parent. It is ONE per reel (the maximum over all instances,
    /// `nest_scales`) — otherwise the inner leaf would have two cache keys,
    /// two coverage bars and two orders (t450, t312/t317).
    ///
    /// The CHAIN INPUT of this instance is a different number (`LayerSrc.src_scale`):
    /// a chain without resample (empty, a single layer strength, a leading stop, only
    /// barriers) does not consume the step, and an S× frame would never be returned to
    /// Quality. If they diverge, the executor FITS the sub-composite before the
    /// chain (`fit_to`), R.58 item 459.
    pub nest_scale: u32,
    pub plan: FramePlan<'a>,
}

impl NestSrc<'_> {
    /// Where to fit the sub-composite BEFORE the layer's chain. `None` — the reel's step
    /// equals the chain input, there is no step and the bytes are as before.
    ///
    /// The GPU places a `Resample` to the full frame.
    pub fn fit_to(&self, src_scale: u32, out_w: u32, out_h: u32) -> Option<(u32, u32)> {
        if self.nest_scale == src_scale {
            return None;
        }
        debug_assert!(
            src_scale < self.nest_scale,
            "chain input {src_scale}x is above the reel stage {}x",
            self.nest_scale
        );
        // the sub-plan is assembled in the reel's BASE × step: the base is the parent's canvas
        // or, for a reel with its own raster (R.62), the conform rule's frame
        let s = self.nest_scale.max(1);
        let (bw, bh) = (self.plan.out_w / s, self.plan.out_h / s);
        let _ = (out_w, out_h);
        Some((bw * src_scale, bh * src_scale))
    }
}

/// What and how the layer's frame is blended with: the neighbour (for cache keys) and the weight in 4096ths.
#[derive(Debug, Clone, Copy)]
pub struct LayerBlend {
    /// What names the neighbour, as `LayerSrc::leaf` does.
    pub leaf: Leaf,
    pub cache_idx: i64,
    pub k: u32,
    /// The content serial number of the NEIGHBOUR (item 409): the blended frame is a
    /// function of both, so both go into the key.
    pub content: u64,
}

/// A solo fade WITH a KIND (R.33 C4): the second side is transparency, so
/// there is one frame, and the shape is given by the same transition kernel. `incoming` — the clip
/// APPEARS (a = emptiness, b = frame); otherwise it leaves.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SoloFade {
    pub k: u32,
    pub mix: crate::TransMix,
    pub incoming: bool,
}

#[allow(clippy::large_enum_variant)]
pub enum PlanLayer<'a> {
    /// An ordinary layer or a solo fade. `alpha_k` (0..4096) — level × the fade
    /// weight; `scale_alpha` — run through alpha scaling even
    /// at 4096 (v1 semantics of the solo fade: a frame without alpha gets A=255,
    /// not a copy of the raw alpha bytes). `fade` — a solo fade that is NOT a crossfade
    /// (R.33): the weight then is not in alpha_k, but in the kernel.
    One { src: LayerSrc<'a>, alpha_k: u32, scale_alpha: bool, fade: Option<SoloFade> },
    /// Transition pair: for a crossfade dst = a·(1−k) + b·k (k out of 4096
    /// parts), otherwise the shape is given by `mix`; then alpha × alpha_k (the levels
    /// of the neighbours are already blended with the same weight at build time).
    Dissolve { a: LayerSrc<'a>, b: LayerSrc<'a>, k: u32, alpha_k: u32, mix: crate::TransMix },
}

/// Composition plan of the frame at moment t: layers back-to-front (the Vegas order
/// is already applied), size — the caller's Quality.
pub struct FramePlan<'a> {
    pub t: Tick,
    pub out_w: u32,
    pub out_h: u32,
    pub layers: Vec<PlanLayer<'a>>,
    /// The plan's ONE precision (hdr-sources-to-sdr D8): the root's or the reel's; a track
    /// stage's, a front's, a member's is its parent's. `false` — today's 8-bit plan, byte
    /// for byte as before.
    pub deep: bool,
}

/// What a layer's frame is, by its source and not by the cache (durable-moment-key D2): the identity of
/// what is decoded and the decode size, a stream stage's own key. Zero — nothing names it: the cache
/// knows no identity (a private cache of an export, a thumbnail, a hand-written plan), or the layer is a
/// reel, whose plan is hashed whole; the content serial then names the frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Leaf {
    pub key: u64,
    /// The name outlives the process.
    pub durable: bool,
    /// A procedural source, or a stream stage, drew it (what a key of the disk names beside it).
    pub drawn: bool,
    pub stream: bool,
}

/// The form's salt in a deep leaf's key (hdr-sources-to-sdr D8).
const DEEP_LEAF_SALT: u64 = 0x0dee_b100;

impl Leaf {
    /// A frame of `ident` decoded at `w`×`h`; `deep` — the FORM of the decode
    /// (hdr-sources-to-sdr D8): a deep leaf is not the 8-bit leaf's frame, so the key
    /// mixes the form in — only when set, so an 8-bit project's keys do not move.
    pub fn frame(ident: Option<kt_cache::SourceIdent>, w: u32, h: u32, drawn: bool, deep: bool) -> Leaf {
        match ident {
            Some(i) => {
                let mut key = kt_plugin_api::stream::mix(i.key, ((w as u64) << 32) | h as u64);
                if deep {
                    key = kt_plugin_api::stream::mix(key, DEEP_LEAF_SALT);
                }
                Leaf { key: key.max(1), durable: i.durable, drawn, stream: false }
            }
            None => Leaf { drawn, ..Default::default() },
        }
    }
}

impl FramePlan<'_> {
    /// Every frame of the plan, at any depth, has a name that outlives the process: its picture may be
    /// written to and read from disk.
    pub fn durable(&self) -> bool {
        fn src(s: &LayerSrc<'_>) -> bool {
            let own = match s.input.base() {
                LayerInput::Nest(n) => n.plan.durable(),
                _ => s.leaf.key != 0 && s.leaf.durable,
            };
            let blend = s.blend.as_ref().is_none_or(|b| b.leaf.key != 0 && b.leaf.durable);
            own && blend && s.reads.iter().all(|(_, r)| src(r))
        }
        self.layers.iter().all(|l| match l {
            PlanLayer::One { src: s, .. } => src(s),
            PlanLayer::Dissolve { a, b, .. } => src(a) && src(b),
        })
    }

    /// Some layer of the plan, at any depth of its reels and track stages, has no input frame
    /// (no-partial-picture): the composite cannot come out complete, and an executor knows it before
    /// it uploads, encodes or reads back anything. Exactly the starvation `resolve` finds; a frame
    /// that is there but of a foreign size is found only by resolving it.
    pub fn starved(&self) -> bool {
        fn src(s: &LayerSrc<'_>) -> bool {
            let own = match s.input.base() {
                LayerInput::Frame(f) => f.is_none(),
                LayerInput::Nest(n) => n.plan.starved(),
                LayerInput::Held(_) | LayerInput::Outputs(..) => false,
            };
            // a read without its frame starves the layer too (fx-graph-dag D2)
            own || s.reads.iter().any(|(_, r)| src(r))
        }
        self.layers.iter().any(|l| match l {
            PlanLayer::One { src: s, .. } => src(s),
            PlanLayer::Dissolve { a, b, .. } => src(a) || src(b),
        })
    }
}

/// GPU executor error. `DeviceLost` — the caller “poisons” the GPU until the end
/// of the session (no picture, a notice); `TooLarge` — no picture for
/// this plan (the source is larger than the device's texture limit).
#[derive(Debug)]
pub enum GpuExecError {
    DeviceLost,
    /// A frame was refused while the device is alive: `what` names the site in one word ("map", "read",
    /// "wait", "copy", "slot"), `text` is wgpu's words or the state read (video-device-recovery D1: one
    /// word covered a validation of our own, a refused readback and a real loss — the owner asked
    /// "why does the video device get lost?").
    Refused {
        what: &'static str,
        text: String,
    },
    Validation(String),
    TooLarge {
        w: u32,
        h: u32,
    },
    /// The executor cannot handle a plan of this kind: no picture for this plan, like `TooLarge`. Not “poisoning”: the device
    /// is alive, and the next frame may go to the GPU again.
    /// The static texts are the permanent kinds; a `Cow` names a pass whose twin is not in
    /// this build (hdr-sources-to-sdr D11's per-op widening).
    Unsupported(std::borrow::Cow<'static, str>),
}

impl std::fmt::Display for GpuExecError {
    /// The source in words a person can read (video-device-recovery D1): the player keeps this text as
    /// the reason, never `{:?}`.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            GpuExecError::DeviceLost => write!(f, "the video device is lost"),
            GpuExecError::Refused { what, text } => {
                write!(f, "the frame was refused ({what}): {text}")
            }
            GpuExecError::Validation(text) => {
                write!(f, "a rule of the API was broken by the frame: {text}")
            }
            GpuExecError::TooLarge { w, h } => {
                write!(f, "the frame {w}x{h} is larger than the device's textures allow")
            }
            GpuExecError::Unsupported(what) => write!(f, "the plan is not supported here: {what}"),
        }
    }
}

/// Backend passport (notice and perf-panel line).
#[derive(Debug, Clone)]
pub struct GpuBackendInfo {
    pub name: String,
    pub backend: String,
    /// A software rasterizer (llvmpipe/lavapipe) is correct and counts as “GPU
    /// present” (R.29); the flag is for diagnostics only.
    pub software: bool,
    /// The driver and its version: video is byte-equal on one device and one driver only
    /// (invariant 11), so what is kept on disk names it.
    pub driver: String,
}

/// The plan of one frame through a chain, with no timeline behind it (the effect thumbnails).
/// `fx_hash` names the chain, as `LayerSrc::fx_hash` does.
#[allow(clippy::too_many_arguments)]
pub fn chain_plan<'a>(
    frame: Arc<VideoFrame>,
    fx: &'a [FxInstance],
    fx_hash: u64,
    u: f64,
    t: Tick,
    cam3d: Option<Cam3d>,
) -> FramePlan<'a> {
    chain_plan_with(frame, fx, fx_hash, u, t, cam3d, Vec::new())
}

/// `chain_plan` with the slots' mask ops (chain-everywhere, found-defects 541): a run of some of an
/// event's slots outside its layer (a stream stage's inputs) keeps the masks those slots carry.
#[allow(clippy::too_many_arguments)]
pub fn chain_plan_with<'a>(
    frame: Arc<VideoFrame>,
    fx: &'a [FxInstance],
    fx_hash: u64,
    u: f64,
    t: Tick,
    cam3d: Option<Cam3d>,
    masks: Vec<kt_fx::mask::MaskOp>,
) -> FramePlan<'a> {
    let (out_w, out_h) = (frame.width, frame.height);
    let content = xxhash_rust::xxh3::xxh3_64(&frame.rgba);
    let src = LayerSrc {
        source: SourceId(0),
        cache_idx: 0,
        content,
        leaf: Default::default(),
        src_scale: 1,
        input: LayerInput::Frame(Some(frame)),
        fx: LayerChain::Borrowed(fx),
        fx_hash,
        event: fx_hash,
        u,
        cam3d,
        blend: None,
        blend_mode: kt_model::BlendMode::Normal,
        lead: None,
        masks,
        fx_in: &[],
        reads: Vec::new(),
    };
    let layers = vec![PlanLayer::One { src, alpha_k: 4096, scale_alpha: false, fade: None }];
    // the effect cells are the 8-bit order always (hdr-sources-to-sdr D15)
    FramePlan { t, out_w, out_h, layers, deep: false }
}

/// What `VideoGpuExec::execute_held` gave.
#[derive(Debug, Clone)]
pub enum HeldOut {
    /// The complete frame in a buffer the compute host holds.
    Held(kt_plugin_api::compute::Held),
    /// The frame is incomplete: nothing is kept (no-partial-picture).
    Incomplete,
    /// This executor's device is not the compute host's: read the bytes (`execute_once`).
    Unsupported,
}

/// The GPU executor of the plan (implementation — the kt-gpu crate; kt-engine knows
/// only the trait and receives the executor by injection from above).
pub trait VideoGpuExec: Send + Sync {
    /// Plan → straight RGBA8 into `out` (readback). Ok(complete) — the same
    /// “playback does not wait” rule (invariant No. 5). An incomplete frame is not composed at all
    /// (no-partial-picture): `out` is left empty, and nothing is uploaded, encoded or read back past
    /// the point the executor knows it — a starved plan (`FramePlan::starved`) before anything.
    fn execute_into(&self, plan: &FramePlan<'_>, out: &mut Vec<u8>) -> Result<bool, GpuExecError>;
    /// `execute_into` for a caller that asks each moment once (an export): no memo of the frame.
    /// The one caller that gets an incomplete frame's bytes: an export writes, as its last resort,
    /// a frame its input cannot give twice in a row, and names it (the export spec).
    fn execute_once(&self, plan: &FramePlan<'_>, out: &mut Vec<u8>) -> Result<bool, GpuExecError> {
        self.execute_into(plan, out)
    }
    /// The picture a wand on a composition's instance reads (magic-wand-mask D3, wand-follow D9.1): the plan's jobs
    /// composed on the device in a submission of their own, reduced to the analysis size and read back — the same door
    /// the live plan reads a sub-composite through (`resolve_chain` → `wand_read`), so the picture the follow pass lays a
    /// path on is the picture the region is found in. `Ok(None)` — the plan is incomplete: nothing is composed.
    /// `Err(Unsupported)` — this executor composes no picture for a wand.
    fn wand_picture(&self, plan: &FramePlan<'_>, id: u64) -> Result<Option<kt_fx::wand::WandPicture>, GpuExecError> {
        let _ = (plan, id);
        Err(GpuExecError::Unsupported("no picture for a wand".into()))
    }
    /// `execute_once` whose complete frame stays on the compute host's device
    /// (stream-front-on-device, found-defects 543): the slots in front of a stream stage feed its
    /// codec without a processor round trip. The bytes are `execute_once`'s, tightly packed RGBA.
    fn execute_held(&self, _plan: &FramePlan<'_>) -> Result<HeldOut, GpuExecError> {
        Ok(HeldOut::Unsupported)
    }
    fn info(&self) -> &GpuBackendInfo;
    /// How many frames of `w`×`h` this executor can hold in flight between `submit` and `collect`
    /// (export-throughput D5; export-readback D1: a bound by the ring's bytes, not the depth used):
    /// 0 — it cannot, and the caller uses `execute_into`. An export submits ahead and collects in
    /// order; the bytes are those of `execute_into` (the same plan, the same passes).
    fn readback_depth(&self, _w: u32, _h: u32) -> usize {
        0
    }
    /// Has the device finished the submitted frame `ticket` (export-readback D1)? Never waits: an
    /// export hands on every finished frame at once and blocks in `collect` only on a full ring, so
    /// the frames in flight follow the device's own latency. `true` — no way to ask: collect now.
    fn done(&self, _ticket: u64) -> bool {
        true
    }
    /// Hand a plan to the device without waiting for it; the ticket names it to `collect`. The
    /// plan's inputs are taken (uploaded) before this returns — the plan may be dropped.
    fn submit(&self, _plan: &FramePlan<'_>) -> Result<u64, GpuExecError> {
        Err(GpuExecError::Unsupported("no pipelined readback".into()))
    }
    /// Wait for a submitted frame and copy it into `out`: Ok(complete) as `execute_into`.
    /// Tickets are collected in the order they were submitted. A frame of `submit_yuv` comes back
    /// as its layout's packed planes.
    fn collect(&self, _ticket: u64, _out: &mut Vec<u8>) -> Result<bool, GpuExecError> {
        Err(GpuExecError::Unsupported("no pipelined readback".into()))
    }
    /// `readback_depth` of frames read back as an encoder's planes (export-host-copy D3): the ring
    /// counts the layout's bytes. 0 — this executor has no conversion pass: read RGBA and convert by
    /// the reference.
    fn readback_depth_yuv(&self, _w: u32, _h: u32, _layout: &crate::yuv::YuvLayout) -> usize {
        0
    }
    /// `submit` whose frame the device converts to `layout`'s planes after the composite, and
    /// `collect` reads back as those planes (export-host-copy D3) — the reference's bytes exactly.
    fn submit_yuv(&self, _plan: &FramePlan<'_>, _layout: &crate::yuv::YuvLayout) -> Result<u64, GpuExecError> {
        Err(GpuExecError::Unsupported("no conversion pass".into()))
    }
    /// How many frames this executor may have drawn into surfaces and not collected (export-into-surface
    /// D4). 0 — it draws into none.
    fn surface_depth(&self) -> usize {
        0
    }
    /// May any encoder's surface be drawn by this device; `Err` — why not (export-into-surface D5, condition 2).
    fn takes_surfaces(&self) -> Result<(), String> {
        Err("the executor takes no surfaces".into())
    }
    /// This device as the surfaces of the encoder on `node` are drawn by it: which card it is, or why it
    /// may not (condition 4).
    fn surface_card(&self, _node: &str) -> Result<String, String> {
        Err("the executor takes no surfaces".into())
    }
    /// Draw a packed RGBA picture into an imported surface and wait for it (the proof, D6).
    fn draw_surface(&self, _rgba: &[u8], _layout: &crate::yuv::YuvLayout, _surface: &crate::surface::Imported) -> Result<(), GpuExecError> {
        Err(GpuExecError::Unsupported("no surfaces".into()))
    }
    /// Take an encoder's surface as a target of this device, once for its life; `Err` — why not.
    fn import_surface(&self, _surface: &crate::surface::DmaBuf) -> Result<crate::surface::Imported, String> {
        Err("the executor takes no surfaces".into())
    }
    /// `submit` whose frame the device converts to `layout` (NV12) into an imported surface: `collect`
    /// waits for it and brings no bytes (export-into-surface D3).
    fn submit_surface(&self, _plan: &FramePlan<'_>, _layout: &crate::yuv::YuvLayout, _surface: &crate::surface::Imported) -> Result<u64, GpuExecError> {
        Err(GpuExecError::Unsupported("no surfaces".into()))
    }
    /// `submit_surface` that also reduces the composite on the device to `picture::reduced_size` (the
    /// picture checks, picture-check D6): `collect` then brings that small RGBA picture, nothing else
    /// leaves the card. An executor that cannot leaves `collect`'s bytes empty: the frame is unmeasured.
    fn submit_surface_measured(&self, plan: &FramePlan<'_>, layout: &crate::yuv::YuvLayout, surface: &crate::surface::Imported) -> Result<u64, GpuExecError> {
        self.submit_surface(plan, layout, surface)
    }
    /// `execute_once` into `layout`'s packed planes: the device's pass where the executor has one,
    /// else the CPU reference over its RGBA (`crate::yuv::convert`) — the same bytes either way.
    fn execute_once_yuv(
        &self,
        plan: &FramePlan<'_>,
        layout: &crate::yuv::YuvLayout,
        out: &mut Vec<u8>,
    ) -> Result<bool, GpuExecError> {
        thread_local! {
            static RGBA: std::cell::RefCell<Vec<u8>> = const { std::cell::RefCell::new(Vec::new()) };
        }
        RGBA.with(|b| {
            let mut rgba = b.borrow_mut();
            let complete = self.execute_once(plan, &mut rgba)?;
            if rgba.len() < plan.out_w as usize * plan.out_h as usize * 4 {
                out.clear();
                return Ok(complete);
            }
            crate::yuv::convert(layout, &rgba, plan.out_w, plan.out_h, out);
            Ok(complete)
        })
    }
    /// What the last `execute_into` ran (morpher-event-grid-cost, D1): passes, sub-samples,
    /// snapshots and mixes of its op list; zero for a frame served from its readback memo.
    fn last_cost(&self) -> kt_fx::video::FrameCost {
        kt_fx::video::FrameCost::default()
    }
    /// The device time of this executor's latest measured frame, in nanoseconds (render-honest D2):
    /// the sum of its passes, or its submit to done where the device has no timestamps; the frame
    /// harvested by now may be one or two before the last. 0 — nothing measured.
    fn last_device_ns(&self) -> u64 {
        0
    }
    /// Can this executor show a frame without reading it back (`present`)?
    fn can_present(&self) -> bool {
        false
    }
    /// Plan → the executor's display target, the frame stays on the device and nobody waits for
    /// it (preview-throughput D2). Ok(complete) as `execute_into`; an incomplete frame leaves the
    /// target as it is and runs no pass (no-partial-picture). The passes are those of `execute_into`.
    fn present(&self, _plan: &FramePlan<'_>, _o: PresentOptions) -> Result<bool, GpuExecError> {
        Err(GpuExecError::Unsupported("no display target".into()))
    }
    /// Wait until what was presented has finished, without standing in the device's way: the
    /// preview's own thread calls this between frames (idle-cpu), so the queue holds one composite.
    fn wait_presented(&self) {}
    /// Wait until everything presented has finished: what a swapchain does to a real window.
    /// Only a headless caller needs it (`preview_bench`).
    fn finish_present(&self) {}
    /// Where the last frame's time went (preview-throughput): a diagnostic, read by the
    /// performance panel and `kt-cli preview`; it never steers anything (invariant 11).
    fn last_stages(&self) -> GpuStages {
        GpuStages::default()
    }
    /// The key under which the executor keeps the presented composite of this plan
    /// (cached-range-plays): `None` — it keeps none. The player records it per moment, so the
    /// bars can say which moments play without work.
    fn present_key(&self, _plan: &FramePlan<'_>) -> Option<u64> {
        None
    }
    /// Does the executor still hold the composite kept under `key`?
    fn holds(&self, _key: u64) -> bool {
        false
    }
    /// Show the composite kept under `key` on the display target with no plan run
    /// (structured-telemetry: a kept moment costs no history, no decode); `false` — not kept.
    fn present_kept(&self, _key: u64, _o: PresentOptions) -> bool {
        false
    }
    /// Keep under `key` a complete composite another executor made (the slow-chain device's
    /// bytes), so the moment plays without work on the next lap.
    fn keep(&self, _key: u64, _w: u32, _h: u32, _rgba: &[u8]) {}
    /// Whether the device still compiles pipelines: a read or a frame now may wait on a compile. A close's poster
    /// asks it before `read_kept` (found-defects 1151).
    fn warming(&self) -> bool {
        false
    }
    /// Read the composite kept under `key` back into `out` (tightly packed RGBA), waiting for the
    /// device: its size, or `None` — not kept (poster-from-kept: an offline job takes a moment the
    /// preview already composed instead of composing it again). Never on the UI thread.
    fn read_kept(&self, _key: u64, _out: &mut Vec<u8>) -> Option<(u32, u32)> {
        None
    }
    /// The loop the preview plays: `Some(moments)` — keep every composite of it (the executor asks the
    /// memory ledger for them at the size it presents, memory-ledger D4), `None` — no loop.
    fn keep_loop(&self, _moments: Option<usize>) {}
    /// Compile, off the caller's thread, what the effects `ids` reach on this executor, so their
    /// first frame does not (pipeline-prewarm D5). Returns at once and never waits for a frame;
    /// frames before it is done behave as before it was asked.
    fn prewarm(&self, _ids: &[String]) {}
    /// Compile, off the caller's thread, the point-wise run shapes a project reaches (plugin ids in
    /// chain order, fused-pointwise-runs), so a run's first frame runs its generated pass. Returns at
    /// once; until a shape is ready its frames run the stages' own passes (the same bytes).
    fn prewarm_runs(&self, _runs: &[Vec<String>]) {}
    /// Wait until what `prewarm` started is done (an export before its first frame).
    fn settle_prewarm(&self) {}
    /// An executor on this one's device, ring and compiled pipelines with its own lock and frame
    /// state (cpu-idle-work): the render-ahead producer composes on the display's sibling, so its
    /// moments never wait for the display's lock. `None` — none.
    fn sibling_exec(&self) -> Option<Arc<dyn VideoGpuExec>> {
        None
    }
    /// Render-ahead (render-ahead D3): compose `plan` and keep the complete composite on `keeper` (the
    /// display's executor) under `keeper.present_key(plan)`. An executor on the keeper's own device
    /// hands the composite over on the device and returns before the device ends it (`Ahead::done`); any
    /// other reads it back into `buf` and the keeper uploads it ([`ahead_by_bytes`], this default). The
    /// kept bytes are those `keeper.present` would keep for the plan.
    fn ahead(&self, plan: &FramePlan<'_>, keeper: &Arc<dyn VideoGpuExec>, buf: &mut Vec<u8>) -> Result<Ahead, GpuExecError> {
        ahead_by_bytes(self, plan, keeper, buf)
    }
    /// Lets an executor recognise another of its own kind (an engine on the same device, D3).
    fn as_any(&self) -> Option<&dyn std::any::Any> {
        None
    }
    /// Run the device's completion callbacks without waiting (`Ahead::done` flags are set by them).
    fn poll_done(&self) {}
}

/// What [`VideoGpuExec::ahead`] did with a moment.
#[derive(Debug, Clone, Default)]
pub struct Ahead {
    /// Every layer and stage of the plan had its input (an incomplete plan keeps nothing).
    pub complete: bool,
    /// The key the keeper holds the composite under; `None` — nothing kept (incomplete, or the
    /// keeper's memo refused it).
    pub kept: Option<u64>,
    /// Set by the device when it has finished the moment; `None` — it was finished before `ahead`
    /// returned.
    pub done: Option<Arc<std::sync::atomic::AtomicBool>>,
}

/// [`VideoGpuExec::ahead`] by bytes: compose and read back on `exec`, the keeper uploads (the slow
/// route's form, synchronous).
pub fn ahead_by_bytes<E: VideoGpuExec + ?Sized>(
    exec: &E,
    plan: &FramePlan<'_>,
    keeper: &Arc<dyn VideoGpuExec>,
    buf: &mut Vec<u8>,
) -> Result<Ahead, GpuExecError> {
    let complete = exec.execute_into(plan, buf)?;
    let kept = match keeper.present_key(plan) {
        Some(k) if complete => {
            keeper.keep(k, plan.out_w, plan.out_h, buf);
            keeper.holds(k).then_some(k)
        }
        _ => None,
    };
    Ok(Ahead { complete, kept, done: None })
}

/// How `VideoGpuExec::present` treats a frame.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct PresentOptions {
    /// Refresh the 32×18 ambient glow target as well.
    pub glow: bool,
}

/// The stages of one GPU frame on the caller's thread, in nanoseconds (preview-throughput).
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct GpuStages {
    /// Copying decoded frames to the device.
    pub upload_ns: u64,
    pub upload_bytes: u64,
    /// Resolving the plan (without the upload), encoding the passes, the submit.
    pub encode_ns: u64,
    /// The part of `encode_ns` inside `queue.submit`.
    pub submit_ns: u64,
    /// Waiting for the device to finish the frame.
    pub wait_ns: u64,
    /// Copying the finished frame out of the mapped buffer, and into the readback memo.
    pub copy_ns: u64,
    /// The frame was a kept composite (cached-range-plays): no layer was uploaded or composed,
    /// only the display pass ran.
    pub replayed: bool,
    /// The composite was kept for the next lap (the executor's memo).
    pub stored: bool,
    /// Pipelines drawn in this frame before they were warm (a compile inside the frame).
    pub cold: u32,
    /// The most positions a stream stage of the frame still lacked (the player sets it; 0 — none):
    /// the frame is incomplete and the preview writes the catch-up under Loading
    /// (catch-up-shows-loading).
    pub stream_short: u64,
    /// The slow-chain route's composite, kept on the display's executor, was shown from there
    /// (stream-round-trips D7, found-defects 622): the bytes are not uploaded again into the interface.
    pub shown_kept: bool,
}
