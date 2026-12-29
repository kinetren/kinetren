//! Video path: selection of active clips, frame keys, building the frame plan
//! (video_plan). The pictures are composed by the GPU executor in kt-gpu.
//!
//! Invariant No. 7 (rev. R.29): composition code is ONE — build_plan decides layers,
//! order, transition weights and levels for both preview and export;
//! the executor (kt-gpu) is an execution parameter, not a second path. Layers
//! are requested at ONE quality and composited alpha-over by z
//! (lane: lower = higher, as in the old engine, where a smaller track index
//! was the foreground).

use std::sync::Arc;

use kt_cache::{BurstCache, SourceId};
use kt_media::{Quality, VideoFrame};
use kt_model::{ClipKind, MediaId, Project};
use kt_time::{FpsGrid, Tick};

use crate::video_plan::{Cam3d, FramePlan, GpuExecError, LayerSrc, Leaf, PlanLayer, VideoGpuExec};

#[path = "video_stream.rs"]
mod stream;
pub use stream::{
    OpenFrontExec, STREAM_MEMO_BASE, StreamPacing, StreamWant, front_held_runs, front_memo, front_runs, front_slots as stream_front_slots, install_stream_front, prewarm_stream_front, memory_available, set_memory_probe, size_stream_memo, with_front_bytes,
    size_stream_memo_want, size_stream_memo_walk, stop_when, stopping, stream_memo, stream_memo_bytes, stream_memo_bytes_walk, stream_memo_want,
};
use stream::StreamStage;

/// VIDEO-TRACK STAGE (R.62, change B): a track with a chain, a level ≠ 1
/// or a blend mode ≠ Normal enters the plan as ONE nested layer —
/// the composite of its events (transitions, overlaps, fades, event levels
/// inside), then the track chain, then alpha × level and blending down
/// with the chosen mode. A track without this is flattened into layers as before,
/// byte for byte (GOLDEN_VIDEO relies on this).
#[derive(Debug, Clone)]
struct VideoTrackStage {
    id: kt_model::TrackId,
    lane: u32,
    fx: Vec<kt_model::FxInstance>,
    /// The chain's wiring aligned with `fx` (fx-graph-dag); empty — a line.
    fx_in: Vec<kt_model::SlotInputs>,
    opacity: f64,
    blend: kt_model::BlendMode,
    /// The track's masks (shape-masks): static, canvas space, after the track's chain.
    masks: Vec<kt_model::Mask>,
    /// Revision of the stage: the track's contents, its chain and properties. The
    /// memoization key of the sub-composite — without it an edit inside would return
    /// a stale result (the same problem as with the reel, item 409).
    content: u64,
    /// The track's events in the renderer's list, its index over them and the revision of its
    /// sub-composite (the stage's `content` plus its events'): laid out once per build
    /// (frame-work-by-edit), a frame hashed every event of the lane before.
    events: std::ops::Range<usize>,
    index: LayerIndex,
    revision: u64,
    /// `masks` shared by every frame's plan (track masks are static).
    mask_list: Arc<Vec<kt_model::Mask>>,
}

#[derive(Debug, Clone)]
pub(crate) struct VideoClip {
    /// Track MUTED (mute, or not in the solo set, R.62): the layer does not go
    /// into the composite, but the PREFETCH ORDER remains — lifting mute otherwise
    /// would give a black frame until warmed up (invariant 4 about order == read
    /// still holds: we warm exactly what we will read once the track is restored).
    silent: bool,
    id: kt_model::ClipId,
    start: Tick,
    end: Tick,
    source_in: Tick,
    lane: u32,
    media: MediaId,
    reversed: bool,
    fx: Vec<kt_model::FxInstance>,
    /// The chain's wiring aligned with `fx`, the lead included (fx-graph-dag); empty — a line.
    fx_in: Vec<kt_model::SlotInputs>,
    /// The layer's other reads (fx-graph-dag D2): a time kind in an arm at slot `.0` reads the
    /// source again as `.1` — a clip of the same event whose chain is the LINE from the Source to
    /// that slot, built as any event is (its warp, stream stage, decode step and key).
    reads: Vec<(usize, Box<VideoClip>)>,
    /// Compiled automation of the chain (R.30; compilation — R.59,
    /// item 467). `None` — there are no live curves, and then the layer's chain
    /// is BORROWED: a clip without curves pays neither an allocation nor a single
    /// string comparison. The post-FX hash is still computed from the RAW
    /// curves, so the cache keys have not moved.
    auto_plan: Option<kt_model::AutoPlan>,
    /// Post-FX cache key (item 2 of round 7): chain parameters + clip geometry +
    /// grid step. Any model edit recreates VideoRenderer → the hash
    /// is recomputed, stale frames are not read (their key will not match).
    fx_hash: u64,
    /// Dissolve windows from transitions (R.24, item 137), ticks [w0, w1): a clip is
    /// incoming (ramping up) / outgoing (fading out). The pair blends linearly.
    fade_in: Option<(Tick, Tick)>,
    fade_out: Option<(Tick, Tick)>,
    /// Transition from the INCOMING side (the pair is computed in its layer) and
    /// a solo fade — R.33 C4. The kind is resolved BY TIME (R.34 K4:
    /// the kind's parameters have curves), so what is stored here is not a finished
    /// `TransMix`, but the kind with its curves and the window start.
    fade_in_trans: Option<TransAnim>,
    fade_out_trans: Option<TransAnim>,
    /// Fade (R.25): opposite the window there is emptiness (track edge or Gap), so there is no pair and
    /// nothing to WAIT for — the layer fades to transparency (the track below shows through,
    /// and there is none — black).
    fade_in_solo: bool,
    fade_out_solo: bool,
    /// Layer opacity 0..4096 (R.28, item 12: the event “level” as in
    /// Vegas). Multiplied by alpha during compositing — under a semi-transparent
    /// clip the track below shows through.
    opacity_k: u32,
    /// “Handles”: material beyond the body edges (ticks) — the source continues
    /// linearly; beyond the material edges the frame is clamped (edge policy).
    head_ext: Tick,
    tail_ext: Tick,
    /// Time stretch (Slowed+Reverb on a VIDEO clip, R.37 item 2).
    /// `None` — the linear path, BYTE-FOR-BYTE as before, is what
    /// GOLDEN_VIDEO relies on.
    warp: Option<VideoWarp>,
    /// MAXIMUM net zoom of the chain over the whole clip duration (R.46,
    /// item 320): how many times the chain needs an input larger than Quality. Computed
    /// once when the renderer is built (automation and camera curves
    /// are sampled on the grid); the scale step is taken for the whole clip (the owner's
    /// decision: one cache key per clip).
    head_zoom: f64,
    /// Native file size, if known. `None` — scale step 1: the decode may not be
    /// inflated blindly (a missing-file placeholder, synthetic).
    native: Option<(u32, u32)>,
    /// Context of the leading “Geometry” node (R.62): the source kind (native ×
    /// SAR) and the allowed conform rule. A reel's kind is deliberately unknown:
    /// the sub-composite is assembled at canvas size, frame = canvas.
    lead: Option<kt_fx::conform::LeadCtx>,
    /// Crop of the leading node (source fractions) — it is part of the decode size: the frame
    /// is stretched back to the full frame, the decoder returns the whole frame.
    crop: [f64; 4],
    /// Nested reel (R.50, wave B): instead of a frame from the cache the layer gets
    /// a SUB-COMPOSITE — and the chain hung on this event is applied to the
    /// ASSEMBLED picture, not to each piece. That is what all this was for.
    /// The key is a PAIR (reel, revision of the INSTANCE): since R.59 two
    /// instances of one reel can have different overrides, and that is
    /// different content. An empty set gives `content == content_hash`,
    /// so instances without overrides still share ONE
    /// sub-renderer (t442/t443 still hold).
    nest: Option<NestKey>,
    /// Reel revision hash: an edit INSIDE touches no instance field, so without it the memo
    /// would return stale data. Since R.59 it is a function of the PAIR
    /// (reel, set of overrides).
    content: u64,
    /// Sub-composite scale step — the MAXIMUM over all instances of this reel in
    /// the tree (R.50, B5). A property of the REEL, not of an instance: if they diverged,
    /// the inner clip would have two cache keys and two orders.
    nest_scale: u32,
    /// The reel's OWN fps (R.62): the instance's inner time is quantized to its
    /// grid (the frame is held). `None` — continuous, as in R.56.
    nest_fps: Option<u32>,
    /// PROCEDURAL source (R.56, item 448): the media has no grid of its own,
    /// the frame is a pure function of the tick (generators, titles, placeholder). Such a
    /// clip is not floored to the grid: under stretching it must move
    /// CONTINUOUSLY, otherwise a slowed title would jerk frame by frame.
    procedural: bool,
    /// END OF MATERIAL of the source, if known (R.63 item 2). Beyond it
    /// no frames exist, and asking for them is pointless: an event longer than the file
    /// must HOLD the last frame — just as the start of the file holds the first one.
    /// The order is then equal to the read
    /// (invariant 4): we ask for the last existing frame, not a non-existent one
    /// that the decoder would not return anyway.
    material_end: Option<Tick>,
    /// A STREAM source stage (datamosh-codec-path): the slot's kernel runs on the source in
    /// `layer_src`, and the order asks the stream it names. `None` — no stage (never on a reel).
    stream: Option<Box<StreamStage>>,
    /// The SOURCE'S revision for a stream's addresses: a generator's values live on the event,
    /// not in its address, so an edit of them must reach the codec memo's keys. 0 for a file.
    src_rev: u64,
    /// The event's masks mapped onto the materialized chain (shape-masks). `None` — none.
    masks: Option<Arc<ClipMaskPlan>>,
    /// The chain resolved at the last few material ticks (`auto_plan` only).
    chain_memo: ChainMemo,
}

/// The chains a layer with live curves resolved at its last few material ticks (frame-work-by-edit,
/// found-defects 168). A pure function of the layer and the tick, so a hit hands the same values a
/// copy would (invariant 11); bounded by `CHAIN_MEMO` entries per layer. A copy of the layer (the
/// incremental build, a stream stage's neighbour) starts empty, and its Debug text is nothing, so
/// `state_text` compares the layers alone.
#[derive(Default)]
pub(crate) struct ChainMemo(std::sync::Mutex<Vec<(i64, Arc<[kt_model::FxInstance]>)>>);

/// How many moments a layer keeps: the composite's, the probe's look-ahead and the loop fill's.
const CHAIN_MEMO: usize = 4;

impl ChainMemo {
    fn get(&self, mat: Tick, make: impl FnOnce() -> Arc<[kt_model::FxInstance]>) -> Arc<[kt_model::FxInstance]> {
        let mut m = self.0.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(i) = m.iter().position(|(t, _)| *t == mat.0) {
            let e = m.remove(i);
            let c = e.1.clone();
            m.push(e);
            return c;
        }
        let c = make();
        if m.len() >= CHAIN_MEMO {
            m.remove(0);
        }
        m.push((mat.0, c.clone()));
        c
    }
}

impl Clone for ChainMemo {
    fn clone(&self) -> ChainMemo {
        ChainMemo::default()
    }
}

impl std::fmt::Debug for ChainMemo {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("_")
    }
}

/// Where the masks of an event stand in its MATERIALIZED chain (shape-masks).
#[derive(Debug)]
struct ClipMaskPlan {
    /// The picture's masks: an alpha point right after the leading Geometry node.
    picture: Option<(usize, Vec<kt_model::Mask>)>,
    /// The masks of an active slot: (its index — the dry snapshot; masks; after the node?).
    slots: Vec<(usize, Vec<kt_model::Mask>, bool)>,
    /// `picture`'s and each slot's list compiled for the frame (frame-work-by-edit, row 169).
    picture_plan: Option<kt_model::MasksPlan>,
    slot_plans: Vec<kt_model::MasksPlan>,
    /// The attached masks' rides (point-tracker 3.2, design D5): one per mask with
    /// `Mask.attached` — the tracker carried from the resolved clips, the reference
    /// basis at the ride's tick, the tracker's material mapping. Empty — nothing rides.
    carries: Vec<kt_model::mask_carry::Carry>,
}

impl ClipMaskPlan {
    /// The event's mask list at chain positions; `None` for an event without masks.
    /// `clips` — the RESOLVED list (the tracker's carrier lives there); `canvas` — the
    /// composite's logical raster the carried motion is measured in; `step` — the
    /// project's frame step (the rides' material mapping walks the same grid the
    /// renderer does).
    fn of(c: &kt_model::ClipEvent, clips: &kt_model::shared::Events<kt_model::ClipEvent>, canvas: (f64, f64), step: i64) -> Option<Arc<ClipMaskPlan>> {
        if c.kind != ClipKind::Video || c.masks.is_empty() {
            return None;
        }
        let carries: Vec<kt_model::mask_carry::Carry> = c
            .masks
            .iter()
            .filter_map(|(_, m)| m.attached.as_ref().map(|a| (m.id, a)))
            .filter_map(|(id, a)| {
                let carrier = clips.iter().find(|x| x.id == a.event)?;
                let tracker = carrier.trackers.iter().find(|t| t.id == a.tracker)?;
                let basis = kt_model::mask_carry::basis_at(carrier, tracker, a.ref_tick, canvas)?;
                Some(kt_model::mask_carry::Carry {
                    mask_id: id,
                    carrier: carrier.clone(),
                    tracker: tracker.clone(),
                    ref_tick: a.ref_tick,
                    basis,
                    step,
                    canvas,
                    masked_source_in: c.source_in,
                    masked_start: c.start,
                    masked_duration: c.duration,
                    masked_reversed: c.reversed,
                })
            })
            .collect();
        // the SAME counting as `materialize_lead`: active slots, then the node at `pos`
        let active: Vec<usize> = if c.fx_off {
            Vec::new()
        } else {
            (0..c.fx.len())
                .filter(|&i| !c.fx_bypass.get(i).copied().unwrap_or(false) && !c.fx[i].is_inert())
                .collect()
        };
        let want = c.geometry_pos.min(c.fx.len());
        let pos = (0..want).filter(|&i| !c.fx_bypass.get(i).copied().unwrap_or(false)).count();
        let pos = pos.min(active.len());
        let mut slots = Vec::new();
        for (a, &raw) in active.iter().enumerate() {
            let list = c.masks.slot(raw);
            if list.is_empty() {
                continue;
            }
            let m = if a >= pos { a + 1 } else { a };
            slots.push((m, list.to_vec(), m > pos));
        }
        let picture = (!c.masks.picture.is_empty()).then(|| (pos + 1, c.masks.picture.clone()));
        ClipMaskPlan::some(picture, slots, carries)
    }

    /// The masks of a read's line (fx-graph-dag D2): its slots are `keep` of the materialized chain,
    /// ascending; the picture's stand after the leading node it shares.
    fn of_line(&self, keep: &[usize]) -> Option<Arc<ClipMaskPlan>> {
        let at = |m: usize| keep.iter().position(|k| *k == m);
        let picture = self.picture.as_ref().and_then(|(p, l)| Some((at(p.checked_sub(1)?)? + 1, l.clone())));
        let slots: Vec<_> = self.slots.iter().filter_map(|(m, l, f)| Some((at(*m)?, l.clone(), *f))).collect();
        ClipMaskPlan::some(picture, slots, self.carries.clone())
    }

    /// The masks of the layer's own program when its reads run the slots `gone`: a read's finished frame
    /// comes with its masks on.
    fn without(&self, gone: &[usize]) -> Option<Arc<ClipMaskPlan>> {
        let slots = self.slots.iter().filter(|(m, ..)| !gone.contains(m)).cloned().collect();
        ClipMaskPlan::some(self.picture.clone(), slots, self.carries.clone())
    }

    /// A wand among the masks (magic-wand-mask D3): the layer's source frame is read for it.
    fn has_wand(&self) -> bool {
        self.picture.iter().map(|(_, l)| l).chain(self.slots.iter().map(|(_, l, _)| l)).any(|l| l.iter().any(|m| m.shape.is_wand()))
    }

    fn some(picture: Option<(usize, Vec<kt_model::Mask>)>, slots: Vec<(usize, Vec<kt_model::Mask>, bool)>, carries: Vec<kt_model::mask_carry::Carry>) -> Option<Arc<ClipMaskPlan>> {
        if picture.is_none() && slots.is_empty() {
            return None;
        }
        let picture_plan = picture.as_ref().map(|(_, l)| kt_model::MasksPlan::of(l));
        let slot_plans = slots.iter().map(|(_, l, _)| kt_model::MasksPlan::of(l)).collect();
        Some(Arc::new(ClipMaskPlan { picture, slots, picture_plan, slot_plans, carries }))
    }

    /// The mask list at `mat` with the rides applied AFTER the own curves (D5): a mask
    /// with `attached` has its points carried by the tracker's motion since ref_tick.
    /// No ride — the plan's own list, its Arc handed on (found-defects 1500: the clone
    /// first written here put a Vec<Mask> copy on every masked frame; the ride's cost is
    /// the ride's alone).
    fn carried_list(&self, plan: &kt_model::MasksPlan, mat: Tick) -> Arc<Vec<kt_model::Mask>> {
        if self.carries.is_empty() {
            return plan.at(mat);
        }
        let list: Vec<kt_model::Mask> = plan.at(mat).as_ref().clone();
        let view = (self.carries[0].canvas.0.max(1.0), self.carries[0].canvas.1.max(1.0));
        let collected: Vec<kt_model::Mask> = list
            .into_iter()
            .map(|m| match self.carries.iter().find(|c| c.mask_id == m.id) {
                Some(c) => {
                    let motion = kt_model::mask_carry::motion_at(&c.carrier, &c.tracker, &c.basis, c.tracker_mat(mat), c.canvas)
                        .unwrap_or(kt_model::mask_carry::Motion {
                            shift: (0.0, 0.0),
                            angle: 0.0,
                            scale: 1.0,
                            anchor: c.basis.anchor,
                            homo: None,
                        });
                    kt_model::mask_carry::carried(&m, &motion, view)
                }
                None => m,
            })
            .collect();
        Arc::new(collected)
    }

    /// The application points at the material tick `mat`.
    fn ops(&self, mat: Tick, project_h: f64) -> Vec<kt_fx::mask::MaskOp> {
        let mut out = Vec::new();
        for ((from, _, follow), plan) in self.slots.iter().zip(&self.slot_plans) {
            out.push(kt_fx::mask::MaskOp {
                wand_found: None, // set by follow_seeds where a following seed's fact is at hand
                at: from + 1,
                kind: kt_fx::mask::MaskOpKind::Mix { from: *from },
                masks: self.carried_list(plan, mat),
                follow_lead: *follow,
                project_h,
                pixels: None,
            });
        }
        if let (Some((at, _)), Some(plan)) = (&self.picture, &self.picture_plan) {
            out.push(kt_fx::mask::MaskOp {
                wand_found: None, // set by follow_seeds where a following seed's fact is at hand
                at: *at,
                kind: kt_fx::mask::MaskOpKind::Alpha,
                masks: self.carried_list(plan, mat),
                follow_lead: true,
                project_h,
                pixels: None,
            });
        }
        out
    }

    /// The mask ops of `slots` (materialized indices, ascending) run as a chain of their own, the
    /// i-th slot at position i (chain-everywhere, found-defects 541): a stream stage's inputs run
    /// those slots outside the layer, and a slot's mask must cut its effect there too.
    fn ops_for(&self, slots: &[usize], mat: Tick, project_h: f64) -> Vec<kt_fx::mask::MaskOp> {
        let mut out = Vec::new();
        for (j, &i) in slots.iter().enumerate() {
            for ((from, _, follow), plan) in self.slots.iter().zip(&self.slot_plans).filter(|((from, ..), _)| *from == i) {
                debug_assert_eq!(*from, i);
                out.push(kt_fx::mask::MaskOp {
                wand_found: None, // set by follow_seeds where a following seed's fact is at hand
                    at: j + 1,
                    kind: kt_fx::mask::MaskOpKind::Mix { from: j },
                    masks: plan.at(mat),
                    follow_lead: *follow,
                    project_h,
                    pixels: None,
                });
            }
        }
        out
    }

    /// A mask point at position 0 forbids a decode step (a leading stop, like the morpher's).
    fn stops_at_zero(&self) -> bool {
        self.slots.iter().any(|(from, _, _)| *from == 0)
    }
}

// The clip's warp map moved to kt-model (R.39): one constructor for
// all — render, preview and the clip-cut rule take it from there, so
// “which frame to show” and “where we cut” can no longer diverge.
use kt_model::ClipWarp as VideoWarp;

/// A transition bound to a clip: its kind, its curves and the window start. The kind
/// is resolved at EVERY moment — otherwise the parameter animation would not reach
/// the picture (R.34 K4).
#[derive(Debug, Clone)]
struct TransAnim {
    kind: kt_model::TransitionKind,
    /// The transition's curves compiled to the kind's rows once per build.
    rows: kt_model::RowCurves,
    w0: Tick,
    /// Transition inversion (R.51, item 398). Executed by the PLAN, not the kernel:
    /// `apply_invert` swaps the sides and reverses the progress.
    invert: bool,
}

impl TransAnim {
    fn of(t: &kt_model::TransitionEvent, w0: Tick) -> TransAnim {
        let rows = kt_model::RowCurves::compile(&t.kind, &t.auto);
        TransAnim { kind: t.kind.clone(), rows, w0, invert: t.invert }
    }

    fn mix_at(&self, t: Tick) -> crate::TransMix {
        if self.rows.is_empty() {
            return crate::TransMix::of(&self.kind);
        }
        // the curves by compiled row (frame-work-by-edit, row 169): `kind_at`'s bits
        let mut k = self.kind.clone();
        self.rows.apply(&mut k, Tick(t.0 - self.w0.0));
        crate::TransMix::of(&k)
    }
}

/// One stream stage met over a loop (`VideoRenderer::stream_want`).
struct WantStage<'a> {
    clip: &'a VideoClip,
    stage: &'a StreamStage,
    grid: &'a FpsGrid,
    quality: Quality,
    /// Its RGBA frame at its own size.
    frame: usize,
    positions: std::collections::HashSet<i64>,
    last: i64,
}

impl VideoClip {
    /// Whether the clip is active at moment t, taking the transition handles into account.
    fn active_at(&self, t: Tick) -> bool {
        self.start.0 - self.head_ext.0 <= t.0 && t.0 < self.end.0 + self.tail_ext.0
    }
}

/// The layers of a list of `VideoClip`s laid out ONCE per build for the per-frame questions
/// (frame-work-by-edit, found-defects 153): which events are active at a tick, and who an event's
/// transition partner is. Before it the plan, the order, the stream stages and the coverage scanned
/// every event per frame, and a frame of a long edit cost the edit.
///
/// `at(t)` hands the indices of the events active at `t` ASCENDING — the order of the list, which is
/// the composite order: iterating it is the former `clips.iter().filter(active_at)` exactly.
#[derive(Debug, Clone, Default)]
pub(crate) struct LayerIndex {
    /// Boundary ticks, ascending: run `i` is `[starts[i], starts[i+1])` (the last run is empty).
    starts: Vec<i64>,
    /// Run `i`'s events are `ids[at[i]..at[i + 1]]`.
    at: Vec<u32>,
    ids: Vec<u32>,
    /// `find_pair(.., incoming = false)` of each event's `fade_in` window: the outgoing partner.
    pair_in: Vec<Option<u32>>,
    /// `find_pair(.., incoming = true)` of each event's `fade_out` window found someone.
    paired_out: Vec<bool>,
}

impl LayerIndex {
    pub(crate) fn of(clips: &[VideoClip]) -> LayerIndex {
        // the sweep: at each boundary the events ending there leave, the ones beginning enter
        let mut edges: Vec<(i64, bool, u32)> = Vec::with_capacity(clips.len() * 2);
        for (i, c) in clips.iter().enumerate() {
            let (b, e) = (c.start.0 - c.head_ext.0, c.end.0 + c.tail_ext.0);
            if b < e {
                edges.push((b, true, i as u32));
                edges.push((e, false, i as u32));
            }
        }
        edges.sort_unstable();
        let mut active: std::collections::BTreeSet<u32> = std::collections::BTreeSet::new();
        let (mut starts, mut at, mut ids) = (Vec::new(), vec![0u32], Vec::new());
        let mut k = 0;
        while k < edges.len() {
            let t = edges[k].0;
            while k < edges.len() && edges[k].0 == t {
                let (_, enter, i) = edges[k];
                if enter {
                    active.insert(i);
                } else {
                    active.remove(&i);
                }
                k += 1;
            }
            starts.push(t);
            ids.extend(active.iter().copied());
            at.push(ids.len() as u32);
        }
        // the partners, by the same rule as the scan: the FIRST event of the lane with that window
        let mut first_out: std::collections::HashMap<(u32, (Tick, Tick)), u32> = Default::default();
        let mut first_in: std::collections::HashMap<(u32, (Tick, Tick)), u32> = Default::default();
        for (i, c) in clips.iter().enumerate() {
            if let Some(w) = c.fade_out {
                first_out.entry((c.lane, w)).or_insert(i as u32);
            }
            if let Some(w) = c.fade_in {
                first_in.entry((c.lane, w)).or_insert(i as u32);
            }
        }
        let pair_in = clips.iter().map(|c| c.fade_in.and_then(|w| first_out.get(&(c.lane, w)).copied())).collect();
        let paired_out = clips.iter().map(|c| c.fade_out.is_some_and(|w| first_in.contains_key(&(c.lane, w)))).collect();
        LayerIndex { starts, at, ids, pair_in, paired_out }
    }

    /// The events active at `t`, ascending.
    pub(crate) fn at(&self, t: Tick) -> &[u32] {
        let run = self.starts.partition_point(|&s| s <= t.0);
        let ids = match run {
            0 => &[][..],
            r => &self.ids[self.at[r - 1] as usize..self.at[r] as usize],
        };
        kt_time::cost::add(kt_time::cost::Cost::FrameClip, ids.len() as u64);
        ids
    }

    /// The events whose span (handles included) meets `[from, to)`, ascending, each once.
    pub(crate) fn over(&self, from: i64, to: i64) -> Vec<u32> {
        if from >= to {
            return Vec::new();
        }
        let first = self.starts.partition_point(|&s| s <= from).saturating_sub(1);
        let last = self.starts.partition_point(|&s| s < to);
        let mut out: Vec<u32> = (first..last.min(self.starts.len()))
            .flat_map(|r| self.ids[self.at[r] as usize..self.at[r + 1] as usize].iter().copied())
            .collect();
        out.sort_unstable();
        out.dedup();
        kt_time::cost::add(kt_time::cost::Cost::FrameClip, out.len() as u64);
        out
    }
}

/// Hash of the CONTENT of a nested reel, recursive (R.50, wave B).
///
/// The promise “an edit re-creates the renderer, stale frames are not
/// read” is FALSE for a nested reel: an edit INSIDE the reel touches no field of
/// the instance clip, and its `fx_hash` stays the same. This hash is woven in
/// here and closes the gap. The separation is clean:
/// `source` distinguishes REELS, `fx_hash` — INSTANCES, `content_hash` —
/// REVISIONS.
///
/// Computed with the Debug representation — the same trick as `fx_chain_hash`:
/// f64 is printed shortest-roundtrip, so it is deterministic, and a new model field
/// gets into the hash BY ITSELF.
/// Sub-renderer address: the REEL plus the REVISION of the instance (R.59, stage 3).
pub type NestKey = (MediaId, u64);

/// Reel revision as THIS instance sees it (R.59, stage 3).
///
/// An empty set of overrides must give EXACTLY `content_hash`:
/// otherwise all memo keys, sidecar previews and GPU plans would shift
/// for projects that do not use publishing at all.
pub fn instance_content(project: &Project, seq: MediaId, overrides: &[kt_model::Override]) -> u64 {
    let base = content_hash(project, seq);
    if overrides.is_empty() {
        return base;
    }
    // Using the same trick as `content_hash` itself: the Debug representation
    // is deterministic (f64 is printed shortest-roundtrip), and a new override
    // field gets into the hash BY ITSELF.
    xxhash_rust::xxh3::xxh3_64(
        &[base.to_le_bytes().as_slice(), format!("{overrides:?}").as_bytes()].concat(),
    )
}

pub fn content_hash(project: &Project, seq: MediaId) -> u64 {
    let key = (project as *const Project as usize, seq);
    if let Some(h) = REVISIONS.with(|m| m.borrow().as_ref().and_then(|m| m.get(&key).copied())) {
        return h;
    }
    let mut memo = std::collections::HashMap::new();
    let h = hash_reel(project, seq, 0, &mut memo);
    REVISIONS.with(|m| {
        if let Some(m) = m.borrow_mut().as_mut() {
            m.insert(key, h);
        }
    });
    h
}

thread_local! {
    /// The revisions computed during one build (builder-cost-guard): the builders ask the content
    /// of a reel per placement — in the clip list, the sub-renderer key, the decode step, the
    /// generator sources — and each asked the whole reel's Debug text again, placements × events.
    /// Keyed by the project's address, alive only inside [`revisions_scope`], where the project
    /// is borrowed and cannot change.
    static REVISIONS: std::cell::RefCell<Option<std::collections::HashMap<(usize, MediaId), u64>>> =
        const { std::cell::RefCell::new(None) };
}

/// Runs a build with the reel revisions memoized (see `REVISIONS`). Nested scopes share the
/// outer one's memo.
pub fn revisions_scope<R>(f: impl FnOnce() -> R) -> R {
    let opened = REVISIONS.with(|m| {
        let mut m = m.borrow_mut();
        let open = m.is_none();
        if open {
            *m = Some(std::collections::HashMap::new());
        }
        open
    });
    // the reels resolved in this build, once per instance (edit-without-rebuild, row 155)
    let resolved = crate::incremental::open_resolved();
    struct Close(bool, bool);
    impl Drop for Close {
        fn drop(&mut self) {
            if self.0 {
                REVISIONS.with(|m| *m.borrow_mut() = None);
            }
            if self.1 {
                crate::incremental::close_resolved();
            }
        }
    }
    let _close = Close(opened, resolved);
    f()
}

/// One reel's revision. A nested reel enters by ITS revision, computed once per reel
/// (builder-cost-guard): the text of every placement's reel fed again made an outer reel of 400
/// placements hash the inner one 400 times, and every level of nesting multiplied it.
fn hash_reel(
    project: &Project,
    seq: MediaId,
    depth: usize,
    memo: &mut std::collections::HashMap<MediaId, u64>,
) -> u64 {
    use xxhash_rust::xxh3::Xxh3;
    let Some(s) = project.sequence(seq).filter(|_| depth <= kt_model::MAX_NEST_DEPTH) else { return Xxh3::new().digest() };
    let mut h = crate::incremental::reel_part(s, || {
        let mut h = Xxh3::new();
        kt_time::cost::add(kt_time::cost::Cost::ReelHash, s.clips.len() as u64);
        h.update(&[s.overlap_layers as u8]);
        // TRACKS of the reel (R.62) — the whole revision: the row order, switches,
        // level, blend mode and track chain change the picture and the sound
        h.update(format!("{:?}", s.tracks).as_bytes());
        h.update(format!("{:?}", s.clips).as_bytes());
        h.update(format!("{:?}", s.transitions).as_bytes());
        h.update(format!("{:?}", s.morphers).as_bytes());
        h.update(format!("{:?}", s.cameras).as_bytes());
        // the declared set of handles is also the CONTENT of the reel: narrowing a limit
        // changes what is drawn for an instance with overrides
        h.update(format!("{:?}", s.published).as_bytes());
        // its own raster and fps (R.62) — a revision: another canvas or another grid —
        // another frame; the memo keys and reel previews must see this
        h.update(format!("{:?}{:?}", s.raster, s.fps).as_bytes());
        h
    });
    for c in &s.clips {
        if project.sequence(c.media).is_some() {
            let inner = match memo.get(&c.media) {
                Some(&v) => v,
                None => {
                    let v = hash_reel(project, c.media, depth + 1, memo);
                    memo.insert(c.media, v);
                    v
                }
            };
            h.update(&inner.to_le_bytes());
        }
    }
    h.digest()
}

/// Chain hash for the post-FX cache. Input — the Debug representation of the parameters
/// (deterministic, f64 printed shortest-roundtrip) + geometry:
/// start/span/source_in/reversed define the mapping t→(src_pts, u),
/// frame_step — the grid (a change of project fps must invalidate).
#[allow(clippy::too_many_arguments)]
fn fx_chain_hash(
    fx: &[kt_model::FxInstance],
    auto: &[Vec<kt_model::ParamCurve>],
    start: Tick,
    end: Tick,
    source_in: Tick,
    reversed: bool,
    frame_step: i64,
    content: u64,
) -> u64 {
    // automation curves are part of the key (R.30): an edit of a keyframe must
    // invalidate post-FX frames that survived a renderer re-creation.
    // `content` (R.50) — the revision of a NESTED reel: an edit inside touches
    // no field of the instance, and without it the post-FX frame of the instance would
    // stay stale. For an ordinary clip this is zero, and the key is unchanged.
    let repr = format!(
        "{fx:?}|{auto:?}|{}|{}|{}|{reversed}|{frame_step}|{content}",
        start.0,
        end.0 - start.0,
        source_in.0
    );
    xxhash_rust::xxh3::xxh3_64(repr.as_bytes())
}

/// Source pts for the timeline moment `t` inside the clip: direct or
/// mirrored (item 16, reverse). A pure function — Test 24.
///
/// **The grid floor is applied by a LEAF, and ONLY a FILE one** (R.56, item 448). A file
/// stores frames on its own grid: asking for something between them is pointless, the decoder
/// would return the nearest anyway, and two keys for one frame are a double cache cost.
/// A procedural source (generator, title, placeholder) has no frame “between” —
/// it is computed at any tick, and a floor there would only chop the
/// motion into steps. A REEL has no floor at all: its inner time is
/// editing time, not a frame index (`clip_inner_tick`).
fn clip_source_pts(c: &VideoClip, t: Tick, grid: &FpsGrid) -> Tick {
    let m = clip_material_pos(c, t, grid);
    let m = match c.material_end {
        // beyond the end of the material we hold the LAST frame (R.63 item 2): asking for
        // a non-existent one means getting an empty layer and a permanent miss
        Some(end) if end.0 > 0 && m >= end => Tick(end.0 - 1),
        _ => m,
    };
    if c.procedural { m } else { grid.align_floor(m) }
}

/// CONTINUOUS inner time of a nesting (R.56, item 448): the reel moment at
/// which the instance plays. There is no floor here by construction — a reel has no
/// decoded frames, there is nothing to round, and rounding BREAKS: at
/// rate 0.5 two adjacent output frames got the same `inner_t`,
/// the sub-composite memo returned the same entry, and everything procedural inside
/// (titles, animation, automation, cameras) moved in two-frame steps.
fn clip_inner_tick(c: &VideoClip, t: Tick, grid: &FpsGrid) -> Tick {
    let m = clip_material_pos(c, t, grid);
    match c.nest_fps {
        // The reel's OWN fps (R.62): its time is quantized to its grid — the frame
        // is held until the next one, without blending; these steps are intentional
        Some(f) if f > 0 => {
            let step = kt_time::TICK_HZ / f as i64;
            Tick(m.0.div_euclid(step) * step)
        }
        _ => m,
    }
}

/// Whether this instance blends frames (R.56, item 448). It is inherited DOWNWARD: on
/// the reel itself there is nothing to blend (the sub-composite is a function of continuous
/// time and is already exact), but its LEAVES must blend their own pairs,
/// otherwise footage inside a slowed composition stays stepped.
fn nest_blend(c: &VideoClip, inherited: bool) -> bool {
    inherited || c.warp.as_ref().is_some_and(|w| w.blend())
}

/// The material position of moment `t` WITHOUT grid alignment — automation keys
/// live in it (R.33). One rule for the engine, the model and the UI
/// (`kt_model::clip_material_at`): reverse mirror, edge clamp — also there.
fn clip_material_pos(c: &VideoClip, t: Tick, grid: &FpsGrid) -> Tick {
    material_pos(c.source_in, c.start, (c.end.0 - c.start.0).max(1), c.reversed, c.warp.as_ref(), grid.frame_step(), t)
}

/// [`clip_material_pos`] for one time map — a renderer's clip and a model event alike ([`frame_tick`]).
#[allow(clippy::too_many_arguments)]
fn material_pos(source_in: Tick, start: Tick, span: i64, reversed: bool, warp: Option<&VideoWarp>, step: i64, t: Tick) -> Tick {
    let Some(w) = warp else {
        return kt_model::clip_material_at(source_in, start, Tick(span), reversed, step, t);
    };
    // Stretching (R.37 item 2): material follows the integral of the speed. Beyond the body
    // (transition handles) tau leaves [0,1] — the map continues with the edge
    // segment, exactly as chain_source_window_ext does for audio.
    let tau = (t.0 - start.0) as f64 / span as f64;
    let consumed = w.material_ticks(span, tau);
    if reversed {
        // WARP, THEN MIRROR — not the other way round. The audio path (`fill_source`)
        // mirrors the ALREADY consumed forward stream; a mirror before the warp would run
        // the speed curve backwards and desynchronize A/V. The anchor is
        // the SPAN of the position (R.57), not “how much was eaten”: with a signed
        // speed the curve can go back and return, eating twice
        // more than it passed. On positive curves the span equals
        // (0, used), and the expression collapses to the previous one.
        let (smin, smax) = w.span();
        // Two clamps, and both are needed: the lower edge of the SPAN (the mirror does not
        // go further) and the START OF THE FILE — with a signed speed the span drifts past
        // the entry point and may go left of zero (R.57). There is no frame there for any
        // source, so we hold the edge one.
        Tick((source_in.0 + smin + smax - step - consumed).max(source_in.0 + smin).max(0))
    } else {
        Tick((source_in.0 + consumed).max(0))
    }
}

/// The tick of its OWN time at which the EVENT's frame at the timeline moment `t` stands — the tick the plan reads a wand's path with
/// (`clip_frame_keys`'s first; wand-follow D9.3), on the timeline's grid of `step` ticks: a file's material tick, under a time-stretch effect
/// the mapped one. A composition's instance has no decoded frame there: its plan shows a moment, and asks [`inner_tick`]. For a model
/// event, without a renderer: the follow pass maps a seed's keys and a path's frames by it. The material's last frame is not held here
/// (the plan's `material_end` needs the opened source).
pub(crate) fn frame_tick(c: &kt_model::ClipEvent, t: Tick, step: i64, own_fps: Option<u32>) -> Tick {
    let m = material_pos(c.source_in, c.start, c.duration.0.max(1), c.reversed, kt_model::clip_warp(c).as_ref(), step.max(1), t).0;
    let on = own_fps.filter(|f| *f > 0).map_or(step.max(1), |f| kt_time::TICK_HZ / f as i64);
    Tick(m - m.rem_euclid(on.max(1)))
}

/// The moment of its OWN time a composition's instance shows at the timeline moment `t` — the tick the plan reads an INSTANCE's wand path
/// with (`clip_frame_keys`'s first for a nest, `clip_inner_tick`'s rule; wand-follow D9.2): its CONTINUOUS inner time — a reel has no decoded
/// frames, there is nothing to round (R.56) — on the reel's own grid with `own_fps` when it has one (R.62). For a model event, without a
/// renderer: the follow pass maps a seed's keys by it, and the pass and the plan name one span by one tick (found-defects 1266: with the
/// key floored as an event's is, a key off the frame grid made two names, and the plan found no path — "Loading…" for good).
pub(crate) fn inner_tick(c: &kt_model::ClipEvent, t: Tick, step: i64, own_fps: Option<u32>) -> Tick {
    let m = material_pos(c.source_in, c.start, c.duration.0.max(1), c.reversed, kt_model::clip_warp(c).as_ref(), step.max(1), t).0;
    match own_fps.filter(|f| *f > 0) {
        Some(f) => {
            let on = (kt_time::TICK_HZ / f as i64).max(1);
            Tick(m.div_euclid(on) * on)
        }
        None => Tick(m),
    }
}

pub struct VideoRenderer {
    clips: Vec<VideoClip>,
    pub grid: FpsGrid,
    /// Snapshot of the project cameras (R.29): the active/pinned Pan3d camera
    /// is resolved when the plan is built, by the same rule as in the model.
    cameras: kt_model::shared::Events<kt_model::CameraEvent>,
    /// Each camera's curves compiled to its rows (frame-work-by-edit, row 169).
    cam_rows: Vec<kt_model::RowCurves>,
    /// Project size in px — the world coordinate system of 3D effects.
    project_size: (u32, u32),
    /// Renderers of nested reels (R.50). The tree is built ONCE together with
    /// the root: an edit of the model re-creates the renderer whole, and stale nodes
    /// do not exist by construction.
    nests: std::collections::HashMap<NestKey, VideoRenderer>,
    /// Video track stages (R.62). Empty — not a single extra branch in the plan.
    stages: Vec<VideoTrackStage>,
    /// The memo of the stream stages (datamosh-codec-path, D3).
    stream_memo: Arc<kt_plugin_api::stream::StreamMemo>,
    /// The memo's view applies to this renderer's own stages (`set_stream_view` was called on it):
    /// the view is a tick of THIS timeline, so a reel's renderer, a strip job or a poster sharing the
    /// memo reads every position back (class-walk-revision).
    stream_view: std::sync::atomic::AtomicBool,
    /// How a live preview paces its stream stages (decode-request-storm); `None` — everything at
    /// once, as an export and the tools ask.
    stream_pacing: Option<StreamPacing>,
    /// The player's decoded-frame cache bound (frames-cache-growth): the pacing's order is a
    /// quarter of it as it is NOW — the ledger moves the cap after this shared build was made.
    stream_cap: Option<Arc<dyn Fn() -> usize + Send + Sync>>,
    /// What its player's sources decode (durable-moment-key D3): a stream's order names its history as its
    /// plans do. `None` — a private cache's renderer.
    idents: Option<kt_cache::IdentReader>,
    /// The paths of followed wand seeds (wand-follow D3), set by the player; `None` — seeds stand at their keys.
    wand_paths: Option<Arc<crate::wand_paths::WandPaths>>,
    /// The time index of `clips` (frame-work-by-edit): every per-frame question asks it.
    index: LayerIndex,
    /// The reel instances among `clips` (the coverage bars ask them, not every event).
    placements: Vec<u32>,
    /// This plan's FORM (hdr-sources-to-sdr D8): the project's precision at the root, a
    /// composition's own against it; a track stage's and a front's is their parent's.
    deep: bool,
}

/// Source frame(s) for moment `t`: the main one and, in “blend” mode,
/// a neighbour with a weight (R.37 C5). The ONLY place where the pair is decided —
/// `layers_at` and `layer_src` must call exactly this, otherwise the prefetch warms
/// not what the composite reads, and that is a permanent cache miss.
///
/// `k == 0` (position exactly on the grid: integer speeds, rate = 1, clamp at the
/// edge) gives NO pair — the path stays byte-for-byte as before.
///
/// `blend_footage` — blending INHERITED from a nesting above (R.56,
/// item 448): the mode sits on the reel instance, and its leaves do the blending.
/// The reel itself never has a pair: two sub-composites per frame cost twice as much
/// on both backends and add nothing — its time is already
/// continuous.
fn clip_frame_keys(
    c: &VideoClip,
    t: Tick,
    grid: &FpsGrid,
    blend_footage: bool,
) -> (Tick, Option<(Tick, u32)>) {
    if c.nest.is_some() {
        return (clip_inner_tick(c, t, grid), None);
    }
    let a = clip_source_pts(c, t, grid);
    if !(blend_footage || c.warp.as_ref().is_some_and(|w| w.blend())) {
        return (a, None);
    }
    let m = clip_material_pos(c, t, grid);
    let step = grid.frame_step().max(1);
    let k = (((m.0 - a.0) * 4096) / step).clamp(0, 4096) as u32;
    // the neighbour is FORWARD by material index; with reversed, the material runs
    // toward it, but the fractional part is still measured forward
    if k == 0 { (a, None) } else { (a, Some((Tick(a.0 + step), k))) }
}

/// Frame key in the cache: idx = source pts in ticks (aligned to the project grid).
pub fn video_cache_idx(source_pts: Tick) -> i64 {
    source_pts.0
}

/// Decode scale step of the clip (R.46, item 320): by how many WHOLE times the pre-FX frame
/// is taken larger than Quality. A pure function of the clip and Quality —
/// deterministic, does NOT depend on the device or budgets (otherwise export
/// would depend on the machine).
///
/// Three factors: how much the chain asks for (the clip's `head_zoom`, with the same
/// quantum as the supersampling taps), how much the file can give (the native headroom
/// above Quality, rounded UP — the owner's decision: the remainder is covered by sws at decode)
/// and the ceiling on intermediate buffers.
fn clip_decode_scale(clip: &VideoClip, quality: Quality) -> u32 {
    // base — the conform size (R.62): the rule's frame on the Quality canvas,
    // stretched to the full frame; for a reel — the canvas itself
    let base = clip_base_quality(clip, quality);
    let (qw, qh) = (base.width.max(2), base.height.max(2));
    let cap = (kt_fx::plan::MAX_INTER_DIM / qw.max(qh)).max(1);
    // NESTING (R.50, B5): a reel has no “native” — the sub-composite can be
    // assembled at any size; its headroom is limited by nothing except the ceiling
    // on intermediate buffers. The scale step is taken ONE per reel (the maximum over
    // all its instances): otherwise the inner clip would have two cache keys,
    // two coverage bars and two orders — a permanent miss (t312/t317).
    if clip.nest.is_some() {
        return clip.nest_scale.min(cap).max(1);
    }
    let want = kt_fx::geom::ss_taps(clip.head_zoom);
    // a masked slot at the head of the chain is a leading stop (shape-masks)
    if want <= 1 || clip.masks.as_ref().is_some_and(|m| m.stops_at_zero()) {
        return 1;
    }
    let Some((nw, nh)) = clip.native else { return 1 };
    // file headroom: how many WHOLE Quality fit in the native size, rounded up
    // (native 1920 at Quality 1280 is scale step 2, not 1)
    let spare_w = (nw as f64 / qw as f64).ceil() as u32;
    let spare_h = (nh as f64 / qh as f64).ceil() as u32;
    let spare = spare_w.min(spare_h).max(1);
    want.min(spare).min(cap)
}

/// CHAIN INPUT of the clip (R.58, item 459) — the step that THIS instance's chain
/// is able to consume.
///
/// For a leaf it equals the decode scale step: that is derived from its own
/// chain. For a REEL the step is a property of the reel (the maximum over instances,
/// so that the inner leaf has one cache key, t450), and handing it out as the
/// chain input to EACH instance is not allowed: an empty chain, a single-strength
/// layer, a leading stop (morpher layer) and a chain without resample (Blur/Glow)
/// do not consume steps — an S× frame would never be returned to Quality. Before R.58
/// this crashed the debug build and SILENTLY dropped the nesting from the frame in the
/// release build.
fn clip_chain_scale(clip: &VideoClip, quality: Quality) -> u32 {
    let stage = clip_decode_scale(clip, quality);
    if clip.nest.is_none() {
        return stage;
    }
    // the same quantum with which `nest_scales` computed — otherwise “equal” would never
    // match, and an extra resample would appear out of nowhere
    stage.min(kt_fx::geom::ss_taps(clip.head_zoom).max(1))
}

/// Sub-composite scale step of each reel: the MAXIMUM of the request over all its
/// instances in the TREE (R.50, B5).
///
/// The scale step must be a property of the REEL, not of an instance: the content is
/// shared between them, and different steps would give the inner clip two cache keys, two
/// coverage bars and two prefetch orders — a permanent miss (t312/t317).
/// A pure function of the project: it does not depend on the device or budgets.
fn nest_scales(project: &Project) -> std::collections::HashMap<MediaId, u32> {
    let mut out: std::collections::HashMap<MediaId, u32> = std::collections::HashMap::new();
    let grid = FpsGrid::new(project.settings.fps);
    let size = (project.settings.width, project.settings.height);
    // A WALK OF THE INSTANCE TREE, not a flat scan of reels (R.59, stage
    // 3): the content of a reel now depends on the override set of the instance
    // through which it was entered — and hence the chain zoom inside it too.
    // The scale step still remains ONE per reel (t450): different steps would give
    // the inner clip two cache keys and two orders.
    // The maximum has simply become honest.
    let mut seen: std::collections::HashSet<(MediaId, u64)> = std::collections::HashSet::new();
    let mut stack: Vec<(Option<MediaId>, Vec<kt_model::Override>, usize)> =
        vec![(None, Vec::new(), 0)];
    while let Some((reel, ov, depth)) = stack.pop() {
        let resolved = crate::incremental::resolve(project, reel, &ov);
        for c in &resolved.clips {
            if c.kind != ClipKind::Video || project.sequence(c.media).is_none() {
                continue;
            }
            let fx = c.active_fx();
            let auto = c.active_fx_auto();
            let (fx, auto, fx_in) = materialize_lead(c, fx, auto);
            let plan = kt_model::AutoPlan::compile(&fx, &auto);
            let lead = Some(
                kt_fx::conform::LeadCtx::new(
                    project
                        .sequence(c.media)
                        .and_then(|s| s.raster)
                        .map(|(w, h)| (w as f64, h as f64)),
                    c.geometry.rule.resolve(project.settings.conform),
                )
                .in_raster(size),
            );
            let zoom = clip_head_zoom(
                &fx,
                kt_model::fx_graph::trunk_len(&fx_in, fx.len()),
                &[],
                plan.as_ref(),
                c.start,
                c.start + c.duration,
                c.source_in,
                c.reversed,
                &grid,
                &resolved.cameras,
                size,
                lead,
            );
            let want = kt_fx::geom::ss_taps(zoom).max(1);
            let e = out.entry(c.media).or_insert(1);
            *e = (*e).max(want);
            if depth < kt_model::MAX_NEST_DEPTH
                && seen.insert((c.media, instance_content(project, c.media, &c.overrides)))
            {
                stack.push((Some(c.media), c.overrides.clone(), depth + 1));
            }
        }
    }
    out
}

/// `a \ b` on sorted sets of intervals.
fn subtract(
    a: Vec<std::ops::Range<i64>>,
    mut b: Vec<std::ops::Range<i64>>,
) -> Vec<std::ops::Range<i64>> {
    if b.is_empty() {
        return a;
    }
    // one sorted pass (frame-work-by-edit): the holes merged into disjoint runs, then both lists
    // walked once — `a` is sorted and disjoint by every caller
    b.sort_by_key(|r| r.start);
    let mut holes: Vec<std::ops::Range<i64>> = Vec::with_capacity(b.len());
    for h in b.into_iter().filter(|h| h.start < h.end) {
        match holes.last_mut() {
            Some(l) if h.start <= l.end => l.end = l.end.max(h.end),
            _ => holes.push(h),
        }
    }
    let mut out = Vec::new();
    let mut j = 0;
    for r in a {
        let mut cur = r.start;
        while j < holes.len() && holes[j].end <= cur {
            j += 1;
        }
        let mut k = j;
        while k < holes.len() && holes[k].start < r.end {
            if holes[k].start > cur {
                out.push(cur..holes[k].start);
            }
            cur = cur.max(holes[k].end);
            k += 1;
        }
        if cur < r.end {
            out.push(cur..r.end);
        }
    }
    out
}

fn shift_runs(v: Vec<std::ops::Range<i64>>, d: i64) -> Vec<std::ops::Range<i64>> {
    v.into_iter().map(|r| (r.start + d)..(r.end + d)).collect()
}

fn scaled(q: Quality, s: u32) -> Quality {
    // the FORM travels with the size (hdr-sources-to-sdr D8)
    if s <= 1 { q } else { q.at(q.width * s, q.height * s) }
}

/// Conform size of the clip (R.62): the size to which the decoder pulls the FULL
/// frame at scale step 1 — the rule's frame on the `quality` canvas, stretched
/// back to the full frame (the crop is cut by the node). For a reel — the canvas.
fn clip_base_quality(clip: &VideoClip, quality: Quality) -> Quality {
    let lead =
        clip.lead.unwrap_or(kt_fx::conform::LeadCtx::new(None, kt_model::ConformRule::Stretch));
    // a reel without its own raster — the parent's canvas (law E); with its own (R.62) —
    // the rule's frame, as for a file: the sub-composite is assembled in it
    if clip.nest.is_some() && lead.view.is_none() {
        return quality;
    }
    let g = kt_fx::conform::conform_geometry_in(
        lead.view,
        (quality.width, quality.height),
        lead.rule,
        clip.crop,
        lead.raster,
    );
    quality.at(g.decode.0, g.decode.1)
}

/// Decode quality of the clip. The ONLY place of decision: the prefetch order,
/// the composite read and the coverage bars must ask it — otherwise
/// what is warmed is not what is read (t247d along the size axis, t312).
fn clip_decode_quality(clip: &VideoClip, quality: Quality) -> Quality {
    scaled(clip_base_quality(clip, quality), clip_decode_scale(clip, quality))
}

/// The quality the clip's frames are ORDERED at: its decode quality, or the stream's size when a
/// stream stage replaces the source (datamosh-codec-path, D5) — the coverage bars ask this.
fn clip_order_quality(clip: &VideoClip, quality: Quality) -> Quality {
    match (&clip.stream, clip.nest) {
        (Some(st), None) => stream::stream_quality(clip, st, quality),
        _ => clip_decode_quality(clip, quality),
    }
}

/// A leaf layer's stream stages: its own and its reads' (fx-graph-dag D2), each with the number it has
/// in the layer (0 — its own). What walks, sizes or counts the streams walks these.
fn streams_of(c: &VideoClip) -> impl Iterator<Item = (usize, &VideoClip, &StreamStage)> {
    let own = c.nest.is_none().then_some(c).into_iter().map(|c| (0, c));
    let reads = c.reads.iter().enumerate().map(|(n, (_, r))| (n + 1, &**r));
    own.chain(reads).filter_map(|(n, c)| c.stream.as_deref().map(|st| (n, c, st)))
}

/// A read a layer makes beyond its own (`VideoRenderer::read_rows`).
#[derive(Debug, Clone, PartialEq)]
pub struct ReadRow {
    /// The event (a piece of it under a morpher layer), and its window.
    pub clip: kt_model::ClipId,
    pub start: Tick,
    pub end: Tick,
    /// The time kind that opens the read (its slot of the event's chain).
    pub opens: kt_model::FxInstance,
    pub quality: Quality,
    /// The material the read walks over the window, ticks.
    pub material: (i64, i64),
}

/// The leading “Geometry” node goes into the engine chain (R.62). The position —
/// `geometry_pos` in the count of ACTIVE slots (bypass slots filtered out);
/// curves (`auto`) get an empty slot at the same position, so that indices
/// stay parallel; `LayerMix.from`, pointing at a slot after the
/// insertion point, is shifted by one. An audio event has no such node.
#[allow(clippy::type_complexity)]
fn materialize_lead(
    c: &kt_model::ClipEvent,
    mut fx: Vec<kt_model::FxInstance>,
    mut auto: Vec<Vec<kt_model::ParamCurve>>,
) -> (Vec<kt_model::FxInstance>, Vec<Vec<kt_model::ParamCurve>>, Vec<kt_model::SlotInputs>) {
    // the active chain's wiring (fx-graph-dag): a dropped slot's readers read its input
    let mut fx_in = c.active_fx_in();
    if c.kind != ClipKind::Video {
        return (fx, auto, fx_in);
    }
    let want = c.geometry_pos.min(c.fx.len());
    let pos = (0..want).filter(|&i| !c.fx_bypass.get(i).copied().unwrap_or(false)).count();
    let pos = pos.min(fx.len());
    for f in fx.iter_mut() {
        if let kt_model::FxInstance::LayerMix { from, .. } = f
            && (*from as usize) >= pos
        {
            *from += 1;
        }
    }
    // the lead stands on the wire into slot `pos`, and the Source of a graph is the frame after it
    kt_model::fx_graph::insert_lead(&mut fx_in, fx.len(), pos);
    fx.insert(pos, c.geometry.node());
    if auto.len() >= pos {
        auto.insert(pos, c.geometry_auto.clone());
    } else if !c.geometry_auto.is_empty() {
        auto.resize(pos, Vec::new());
        auto.push(c.geometry_auto.clone());
    }
    (fx, auto, fx_in)
}

/// Maximum net zoom of the chain over the clip duration (R.46, item 320).
/// Curves are sampled along the LINEAR material axis — the same one by which
/// `layer_src` reads them; cameras — along the timeline. Points: a uniform grid,
/// both ends and all curve keys (the zoom extremum almost always sits on a key).
/// The logical base is the PROJECT size: zoom barely depends on Quality
/// (differences from integer rounding of the grid are smaller than the step quantum), and
/// the step must be the same in preview and export.
#[allow(clippy::too_many_arguments)]
fn clip_head_zoom(
    fx: &[kt_model::FxInstance],
    // the slots before the first branch (fx-graph-dag D3): the decode step is the trunk's — a held
    // frame at the step would reach a merge at the wrong size; a line is all trunk
    trunk: usize,
    // the slots in front of a stream stage (`StreamStage::front`)
    front: &[usize],
    plan: Option<&kt_model::AutoPlan>,
    start: Tick,
    end: Tick,
    source_in: Tick,
    reversed: bool,
    grid: &FpsGrid,
    cameras: &kt_model::shared::Events<kt_model::CameraEvent>,
    project_size: (u32, u32),
    lead: Option<kt_fx::conform::LeadCtx>,
) -> f64 {
    let (pw, ph) = (project_size.0.max(2), project_size.1.max(2));
    let live = plan.is_some();
    // Identity is checked on STATIC values: a “Geometry” node with
    // zoom 1 and a curve 1 → 4 is statically identical, yet by the end of the clip
    // it requests step 4 (t311). With a live plan an early exit is impossible —
    // before R.62 it was saved by Pan, which was never counted as identity.
    if !live && !kt_fx::video::has_video_fx_in(fx, lead, pw, ph) {
        return 1.0;
    }
    let has_3d = fx.iter().any(kt_model::FxInstance::uses_camera);
    let span = (end.0 - start.0).max(1);
    let mut probes: Vec<Tick> = Vec::new();
    if live || has_3d || !cameras.is_empty() {
        const GRID: i64 = 32;
        for i in 0..=GRID {
            probes.push(Tick(start.0 + span * i / GRID));
        }
        // curve kinks are also probes: between two keys the zoom maximum
        // may sit exactly on a key
        for k_t in plan.into_iter().flat_map(|p| p.key_ticks()) {
            // the key lives on the MATERIAL axis — convert to the timeline
            let t = kt_model::clip_timeline_at(
                source_in,
                start,
                Tick(span),
                reversed,
                grid.frame_step(),
                k_t,
            );
            if start.0 <= t.0 && t.0 <= end.0 {
                probes.push(t);
            }
        }
        for cam in cameras {
            for t in [cam.start, Tick(cam.start.0 + cam.duration.0)] {
                if start.0 <= t.0 && t.0 <= end.0 {
                    probes.push(t);
                }
            }
        }
    } else {
        // static: the zoom is the same over the whole duration, the middle is enough
        probes.push(Tick(start.0 + span / 2));
    }
    let mut best = 1.0f64;
    let mut owned = fx.to_vec();
    for t in probes {
        let mat = kt_model::clip_material_at(
            source_in,
            start,
            Tick(span),
            reversed,
            grid.frame_step(),
            t,
        );
        if let Some(plan) = plan {
            owned.clone_from_slice(fx);
            plan.apply(&mut owned, mat);
        }
        // the slots in front of a stream stage run on its input, not on this layer's
        stream::after_chain(&mut owned, front);
        let cam3d = has_3d.then(|| {
            let ev = kt_model::active_camera_in(cameras, t);
            let cam = ev.map(|e| e.params_at(t)).unwrap_or_default();
            // the logic is computed at the project size — world_scale is exactly 1
            Cam3d { cam, world_scale: 1.0 }
        });
        let u = (t.0 - start.0) as f64 / span as f64;
        best = best.max(kt_fx::plan::chain_head_zoom_in(&owned[..trunk.min(owned.len())], pw, ph, u, cam3d, lead));
    }
    best
}

/// What the renderer knows about OPENED sources (R.46 item 321, R.56 item 448).
///
/// The plan knows about media exactly as `MediaId` (law P): WHAT lies at an address is a
/// property of the SOURCE, and the renderer learns this only from whoever opened the
/// source. Hence the shape: not a path and not a `MediaRef`, but the two facts the plan
/// really needs — the headroom of detail (native) and the presence of its own
/// grid of frames.
#[derive(Debug, Clone, Default)]
pub struct SourceFacts {
    /// Native size of the video source: headroom for the decode scale step.
    pub natives: std::collections::HashMap<MediaId, (u32, u32)>,
    /// Sources WITHOUT a grid of their own (R.56): the frame is a pure function of
    /// the tick. They are not floored to the grid.
    pub procedural: std::collections::HashSet<MediaId>,
    /// The kind of the source frame (native × pixel aspect ratio, R.62) — the input of
    /// the conform rule. Computed through the SAME channel as the natives.
    pub views: std::collections::HashMap<MediaId, (f64, f64)>,
    /// MATERIAL LENGTH (R.63 item 2) — through the same channel and for the same reason:
    /// only whoever opened the source knows how much material there is.
    /// Its absence is not zero, but “no edge” (generator, placeholder).
    pub lengths: std::collections::HashMap<MediaId, kt_time::Tick>,
    /// Moves on every source observed or forgotten: a source added, REPLACED (a file that came
    /// back, a changed path — the same id, so no count moves) or removed. The audio render thread
    /// takes the material edges again and drops the kept final mix when it moves.
    pub epoch: u64,
}

impl SourceFacts {
    /// Remember the facts of an opened source. The ONLY place where it is decided
    /// whether it is “procedural”: if the player, export and kt-cli diverged on this question,
    /// the order and the read would compute different keys (invariant 4).
    pub fn observe(&mut self, media: MediaId, info: &kt_media::MediaInfo) {
        self.epoch += 1;
        if info.duration.0 > 0 {
            self.lengths.insert(media, info.duration);
        } else {
            self.lengths.remove(&media);
        }
        // TWO facts, decided here and nowhere else (still-image-frame-rule, D1): "no grid of
        // its own" (procedural, below — the timing) and "no proportions of its own" (shapeless —
        // the frame rule). A generator, a title and the placeholder draw their frame at the
        // requested quality: shapeless. A single PICTURE has no grid but has proportions — R.67
        // gave it `fps: None`, and the renderer's "procedural ⇒ no view" branch silently stretched
        // a square still over a 16:9 canvas under every rule (ktprompts 26.10.18 item 9).
        let shapeless = info.has_video && info.fps.is_none() && !info.still;
        if info.has_video {
            self.natives.insert(media, (info.width, info.height));
        } else {
            self.natives.remove(&media);
        }
        if info.has_video && !shapeless {
            self.views.insert(media, info.view_size());
        } else {
            self.views.remove(&media);
        }
        // “No grid of its own” is exactly the definition of a procedural
        // source: a file takes its fps from the container, while a generator,
        // title or placeholder has none, and the frame is computed at any
        // requested tick.
        if info.has_video && info.fps.is_none() {
            self.procedural.insert(media);
        } else {
            self.procedural.remove(&media);
        }
    }

    pub fn forget(&mut self, media: MediaId) {
        self.epoch += 1;
        // the material edge goes too: a removed source's length kept its silence counted as edge
        self.lengths.remove(&media);
        self.natives.remove(&media);
        self.procedural.remove(&media);
        self.views.remove(&media);
    }

    /// The kind of the source frame for the frame rule, or `None` — a source drawn at the
    /// requested quality, or one not seen. The ONE reader: the renderer's lead, the on-screen
    /// geometry frame (`Player::source_view`) and `kt-cli probe` all ask here.
    pub fn view_of(&self, media: MediaId) -> Option<(f64, f64)> {
        self.views.get(&media).copied()
    }
}

/// The kind of the frame the frame rule places for event `c` whose source address is `addr`: a
/// reel instance has its reel's own raster (law E: without one the frame equals the canvas);
/// any other event — the source's view (`SourceFacts::view_of`). One function for the renderer
/// and `kt-cli probe`, so the probe prints the frame the render uses (still-image-frame-rule, D2).
pub fn lead_view(
    project: &Project,
    facts: &SourceFacts,
    c: &kt_model::ClipEvent,
    addr: MediaId,
) -> Option<(f64, f64)> {
    match project.sequence(c.media) {
        Some(s) => s.raster.map(|(w, h)| (w as f64, h as f64)),
        None => facts.view_of(addr),
    }
}

impl VideoRenderer {
    pub fn new(project: &Project) -> VideoRenderer {
        VideoRenderer::new_with_facts(project, &SourceFacts::default())
    }

    /// A renderer that knows the NATIVE sizes of the sources (R.46, item 320): without
    /// them the decode scale step is always 1 — the decode may not be inflated without knowing the
    /// file's headroom.
    pub fn new_with_natives(
        project: &Project,
        natives: &std::collections::HashMap<MediaId, (u32, u32)>,
    ) -> VideoRenderer {
        VideoRenderer::new_with_facts(
            project,
            &SourceFacts { natives: natives.clone(), ..Default::default() },
        )
    }

    /// A renderer that knows the FACTS about opened sources (R.56): the native size and
    /// procedurality. The player, export and kt-cli call this constructor —
    /// otherwise a slowed title stays stepped.
    /// The renderer's derived state as text (a test's comparison of an incremental build with a
    /// fresh one, t2004): every layer, the cameras, the stages and the nested reels.
    #[doc(hidden)]
    pub fn state_text(&self) -> String {
        let mut nests: Vec<_> = self.nests.iter().collect();
        nests.sort_by_key(|(k, _)| **k);
        let nests: Vec<String> = nests.iter().map(|(k, r)| format!("{k:?}: {}", r.state_text())).collect();
        format!(
            "{:?}\n{:?} {:?} {:?}\n{:?}\n{nests:?}",
            self.clips, self.grid, self.cameras, self.project_size, self.stages
        )
    }

    pub fn new_with_facts(project: &Project, facts: &SourceFacts) -> VideoRenderer {
        crate::incremental::count_renderer_build();
        kt_model::with_sequence_index(project, || revisions_scope(|| VideoRenderer::build(project, facts)))
    }

    fn build(project: &Project, facts: &SourceFacts) -> VideoRenderer {
        VideoRenderer::build_reel(
            project,
            facts,
            &nest_scales(project),
            None,
            &[],
            0,
            project.settings.precision.is_deep(),
        )
    }

    fn build_reel(
        project: &Project,
        facts: &SourceFacts,
        nest_scales: &std::collections::HashMap<MediaId, u32>,
        seq: Option<MediaId>,
        overrides: &[kt_model::Override],
        depth: usize,
        parent_deep: bool,
    ) -> VideoRenderer {
        // morpher layers are applied here, the engine does not see them (H1); nestings
        // are NOT expanded — each has its own plan node (R.50, wave B).
        // The overrides of an INSTANCE are also resolved by the model (R.59, stage
        // 3): the engine knows nothing about publishing at all, it gets ready-made
        // clips. An empty set goes the byte-for-byte prior path.
        let resolved = crate::incremental::resolve(project, seq, overrides);
        let effective = &resolved.clips;
        let grid = FpsGrid::new(project.settings.fps);
        // Cameras are OWN to each reel, and `head_zoom` must be computed
        // by them too: `nest_scales` selects cameras exactly this way, and the reel's step
        // and the instance's chain input are compared with each other
        // (`clip_chain_scale`). Different camera sets would pull them apart
        // on their own, on Pan3d inside a reel with its own cameras.
        let cams: &kt_model::shared::Events<kt_model::CameraEvent> = &resolved.cameras;
        // The LOGICAL raster of this composite, in which "as is" counts its pixels: the reel's
        // own raster, else the project's (still-image-frame-rule). A reel without its own raster
        // nested in a reel that has one is taken at the project's raster, as `nest_scales` does.
        let raster = seq
            .and_then(|id| project.sequence(id))
            .and_then(|s| s.raster)
            .unwrap_or((project.settings.width, project.settings.height));
        // This reel's FORM (hdr-sources-to-sdr D8): its own precision, else the parent's.
        let deep = seq
            .and_then(|id| project.sequence(id))
            .and_then(|s| s.precision)
            .map_or(parent_deep, |p| p.is_deep());
        // SALT of the source address (R.59, stage 3) — one for the whole reel
        // instance. Computed by the SAME code as in `gen_sources`:
        // the order and the read must ask for one address (invariant 4).
        let salt = gen_salt(
            match seq.and_then(|id| project.sequence(id)) {
                Some(s) => &s.published,
                None => &project.published,
            },
            overrides,
        );
        // VIDEO TRACK MUTING (R.62): mute or the solo set of ITS OWN
        // kind. The track's level and blend mode are a plan stage (it
        // arrives separately), and muting a layer does not require the stage.
        let tracks: &[kt_model::Track] = match seq.and_then(|id| project.sequence(id)) {
            Some(s) => &s.tracks,
            None => &project.tracks,
        };
        let solo_on = tracks.iter().any(|t| t.kind == kt_model::LaneKind::Video && t.solo);
        // VIDEO TRACK STAGES (R.62): a chain, level ≠ 1 or mode ≠
        // Normal. The condition is STRICT: without it the track is flattened into layers
        // by the prior path, and the bytes do not move.
        let stages: Vec<VideoTrackStage> = {
            let mut out = Vec::new();
            for (lane, t) in
                tracks.iter().filter(|t| t.kind == kt_model::LaneKind::Video).enumerate()
            {
                let lane = lane as u32;
                if t.needs_video_stage() {
                    let mut h = xxhash_rust::xxh3::Xxh3::new();
                    h.update(format!("{:?}", t.active_fx()).as_bytes());
                    h.update(&t.opacity.to_le_bytes());
                    h.update(&[t.blend as u8]);
                    // the wiring and the masks join the revision only when present: the keys of a
                    // line without masks do not move
                    let fx_in = t.active_fx_in();
                    if !fx_in.is_empty() {
                        h.update(format!("{fx_in:?}").as_bytes());
                    }
                    if !t.masks.is_empty() {
                        h.update(format!("{:?}", t.masks).as_bytes());
                    }
                    out.push(VideoTrackStage {
                        id: t.id,
                        lane,
                        fx: t.active_fx(),
                        fx_in,
                        opacity: t.opacity,
                        blend: t.blend,
                        masks: t.masks.clone(),
                        content: h.digest(),
                        events: 0..0,
                        index: LayerIndex::default(),
                        revision: 0,
                        mask_list: Arc::new(t.masks.clone()),
                    });
                }
            }
            out
        };
        let silent_lane = |lane: u32| -> bool {
            kt_model::track_index(tracks, kt_model::LaneKind::Video, lane)
                .map(|i| &tracks[i])
                .is_some_and(|t| t.mute || (solo_on && !t.solo))
        };
        // the cameras enter every layer's decode zoom: hashed once per reel, into each layer's key
        let cams_key = crate::incremental::hash_debug(&cams);
        let mut clips: Vec<VideoClip> = effective
            .cells()
            .iter()
            .filter(|c| c.kind == ClipKind::Video)
            .map(|cell| {
                let c: &kt_model::ClipEvent = cell;
                let addr = clip_source_addr_in(c, salt);
                // conform context: the source kind and the event rule allowed by the project.
                // The kind is ONE fact (`lead_view`): a reel's own raster (law E — without one
                // the frame equals the canvas), a source drawn at the requested quality
                // (generator, title, placeholder) has none (frame = canvas, the node is identity,
                // spec generators, R.62), a single picture and a file have their view.
                let procedural = facts.procedural.contains(&addr);
                let view = lead_view(project, facts, c, addr);
                let lead = Some(
                    kt_fx::conform::LeadCtx::new(
                        view,
                        c.geometry.rule.resolve(project.settings.conform),
                    )
                    .in_raster(raster),
                );
                let nest = project
                    .sequence(c.media)
                    .map(|_| (c.media, instance_content(project, c.media, &c.overrides)));
                let nest_fps = nest.and_then(|_| project.sequence(c.media)).and_then(|s| s.fps);
                let nest_scale = nest.and_then(|(id, _)| nest_scales.get(&id).copied()).unwrap_or(1);
                let native = facts.natives.get(&addr).copied();
                // a reel has no material of its own (its frames are computed by the
                // sub-composite); a generator never has edges
                let material_end =
                    (nest.is_none() && !procedural).then(|| facts.lengths.get(&addr).copied()).flatten();
                let silent = silent_lane(c.lane);
                // what an audio-reactive generator hears (gen-audio-reactive): its feed's key, from the
                // same `feed_for` as `gen_sources`, so a series that arrives or a moved piece moves the
                // layer and its `src_rev`
                let heard = match &c.r#gen {
                    Some(k) if k.listens() => {
                        let path = |id: MediaId| project.file(id).map(|m| m.path.as_str());
                        crate::listen::feed_for(effective, crate::listen::reel_tracks(project, seq), c, &path).key()
                    }
                    _ => 0,
                };
                // everything the layer is derived from: the same key → the last build's layer,
                // copied (edit-without-rebuild)
                let key = crate::incremental::hash_fmt(format_args!(
                    "{} {} {procedural} {lead:?} {nest:?} {nest_fps:?} {nest_scale} {native:?} {material_end:?} {silent} {cams_key} {raster:?} {heard} {} {} {}",
                    cell.fp(),
                    addr.0,
                    project.settings.width,
                    project.settings.height,
                    project.settings.fps,
                ));
                crate::incremental::video_clip(key, || {
                let fx = c.active_fx(); // bypass slots are filtered out (item 2)
                let auto = c.active_fx_auto();
                // The leading “Geometry” node (R.62) is materialized INTO THE CHAIN
                // at position `geometry_pos` (in the count of active slots):
                // the model's slot indices do not move, and the engine's chain is
                // one sequence, as in Vegas.
                let (fx, auto, fx_in) = materialize_lead(c, fx, auto);
                // the reads' lines, taken before the chain moves into the layer
                #[allow(clippy::type_complexity)]
                let read_lines: Vec<(usize, Vec<usize>, Vec<kt_model::FxInstance>, Vec<Vec<kt_model::ParamCurve>>)> =
                    kt_model::fx_graph::line_reads(&fx, &fx_in)
                        .into_iter()
                        .map(|r| {
                            let lf = r.keep.iter().map(|&i| fx[i].clone()).collect();
                            let la = r.keep.iter().map(|&i| auto.get(i).cloned().unwrap_or_default()).collect();
                            (r.slot, r.keep, lf, la)
                        })
                        .collect();
                // the layer READS by the slots on every path (fx-graph-dag D2): its stream stage stands
                // before the first branch, its warp there or past the join; a time kind in an arm is a
                // read of its own
                let trunk = kt_model::fx_graph::trunk_len(&fx_in, fx.len());
                let stream = StreamStage::of(&fx[..trunk], &auto[..trunk.min(auto.len())]).map(Box::new);
                let warp = kt_model::clip_warp_in(&fx, &auto, &fx_in, c.source_in, c.duration, c.reversed);
                let content = nest.map(|(_, h)| h).unwrap_or(0);
                let fx_hash = fx_chain_hash(
                    &fx,
                    &auto,
                    c.start,
                    c.start + c.duration,
                    c.source_in,
                    c.reversed,
                    grid.frame_step(),
                    content,
                );
                // decode scale step — a property of the clip (R.46): the maximum zoom over
                // the whole duration, computed before the chain is moved
                // The plan is compiled ONCE per renderer build —
                // no further parameter lookup by name (R.59).
                // The hash above is computed from RAW curves: cache keys do not
                // move because of a change in the addressing method.
                let auto_plan = kt_model::AutoPlan::compile(&fx, &auto);
                // masks (shape-masks) join the key only when present: maskless keys stay
                let masks = ClipMaskPlan::of(
                    c,
                    effective,
                    (project.settings.width as f64, project.settings.height as f64),
                    90_000 / project.settings.fps.max(1) as i64,
                );
                let fx_hash = if masks.is_some() {
                    xxhash_rust::xxh3::xxh3_64(format!("{fx_hash}|{:?}", c.masks).as_bytes())
                } else {
                    fx_hash
                };
                // the wiring joins the key only when present (fx-graph-dag D3): a line's keys stay
                let fx_hash = if fx_in.is_empty() {
                    fx_hash
                } else {
                    xxhash_rust::xxh3::xxh3_64(format!("{fx_hash}|{fx_in:?}").as_bytes())
                };
                let crop =
                    [c.geometry.crop_l, c.geometry.crop_t, c.geometry.crop_r, c.geometry.crop_b];
                let head_zoom = clip_head_zoom(
                    &fx,
                    trunk,
                    stream.as_deref().filter(|_| nest.is_none()).map_or(&[][..], |st| &st.front),
                    auto_plan.as_ref(),
                    c.start,
                    c.start + c.duration,
                    c.source_in,
                    c.reversed,
                    &grid,
                    cams,
                    (project.settings.width, project.settings.height),
                    lead,
                );
                let base = VideoClip {
                    id: c.id,
                    start: c.start,
                    end: c.start + c.duration,
                    source_in: c.source_in,
                    lane: c.lane,
                    silent,
                    media: addr,
                    reversed: c.reversed,
                    fx,
                    fx_in,
                    auto_plan,
                    fx_hash,
                    fade_in: None,
                    fade_out: None,
                    fade_in_trans: None,
                    fade_out_trans: None,
                    fade_in_solo: false,
                    fade_out_solo: false,
                    opacity_k: (c.opacity.clamp(0.0, 1.0) * 4096.0).round() as u32,
                    head_ext: Tick::ZERO,
                    tail_ext: Tick::ZERO,
                    warp,
                    head_zoom,
                    native,
                    lead,
                    crop,
                    nest,
                    content,
                    nest_scale,
                    nest_fps,
                    procedural,
                    material_end,
                    stream: if nest.is_none() { stream } else { None },
                    src_rev: if procedural {
                        kt_media::generator::gen_rev(&c.r#gen, &c.gen_auto, heard)
                    } else {
                        0
                    },

                    masks,
                    chain_memo: ChainMemo::default(),
                    reads: Vec::new(),
                };
                let mut base = base;
                // each read: the same event over its own line (design D2)
                let reads: Vec<(usize, Box<VideoClip>)> = read_lines
                    .into_iter()
                    .map(|(slot, keep, lf, la)| {
                        let mut r = base.clone();
                        // a warp past the join slows every read of the layer
                        r.warp = kt_model::clip_warp_of(&lf, &la, c.source_in, c.duration, c.reversed).or(base.warp.clone());
                        r.stream = if nest.is_none() { StreamStage::of(&lf, &la).map(Box::new) } else { None };
                        r.fx_hash = fx_chain_hash(&lf, &la, c.start, c.start + c.duration, c.source_in, c.reversed, grid.frame_step(), content);
                        r.auto_plan = kt_model::AutoPlan::compile(&lf, &la);
                        r.head_zoom = clip_head_zoom(
                            &lf,
                            lf.len(),
                            r.stream.as_deref().map_or(&[][..], |st| &st.front),
                            r.auto_plan.as_ref(),
                            c.start,
                            c.start + c.duration,
                            c.source_in,
                            c.reversed,
                            &grid,
                            cams,
                            (project.settings.width, project.settings.height),
                            lead,
                        );
                        r.fx = lf;
                        r.fx_in = Vec::new();
                        r.masks = base.masks.as_ref().and_then(|m| m.of_line(&keep));
                        if let Some(m) = &r.masks {
                            r.fx_hash = xxhash_rust::xxh3::xxh3_64(format!("{}|{:?}|{:?}", r.fx_hash, m.picture, m.slots).as_bytes());
                        }
                        r.reads = Vec::new();
                        (slot, Box::new(r))
                    })
                    .collect();
                // a reel's read would be a second sub-composite at another moment: not in v2, the arm's
                // time kind on a reel instance stays transparent
                if nest.is_none() {
                    let gone: Vec<usize> = reads.iter().map(|(slot, _)| *slot).collect();
                    base.masks = base.masks.as_ref().and_then(|m| if gone.is_empty() { Some(m.clone()) } else { m.without(&gone) });
                    base.reads = reads;
                }
                base
                })
            })
            .collect();
        // dissolve windows from transitions (R.24): pairs find each other by
        // the equality of the window on one track (compose blends them as one layer).
        // The geometry of the joints is given by the reel AS IS: overrides change
        // values, not `start`/`duration`, so `joint`/`overlap_pair`
        // are computed from it. The kind and curves of the transition are taken from the RESOLVED
        // set — and those are exactly what publishing edits.
        let reel: &dyn kt_model::Reel = match seq.and_then(|id| project.sequence(id)) {
            Some(s) => s,
            None => project,
        };
        // indexed, as in the audio build (builder-cost-guard, t2063)
        let reel = kt_model::Indexed::new(reel);
        let ends = crate::audio::PieceEdges::of(clips.iter().map(|c| (c.id, c.start, c.end)));
        for t in resolved.transitions.iter() {
            // An OVERLAID transition (R.51, item 399): the window is the overlap zone itself,
            // there are no handles (the material of both sides is real,
            // ext = 0). Further, the pair finds itself by the ordinary find_pair by
            // window equality, and build_plan collapses it into a Dissolve —
            // instead of a hard cut in the Vegas order inside the overlap zone.
            if let Some((pa, pb)) = t.overlap_pair(&reel) {
                let (w0, w1) = (pb.start, pa.start + pa.duration);
                if w1.0 <= w0.0 {
                    continue;
                }
                if let Some(a) = ends.ending(pa.id, w1).map(|i| &mut clips[i]) {
                    a.fade_out = Some((w0, w1));
                    a.fade_out_solo = false;
                    a.fade_out_trans = Some(TransAnim::of(t, w0));
                }
                if let Some(b) = ends.starting(pb.id, w0).map(|i| &mut clips[i]) {
                    b.fade_in = Some((w0, w1));
                    b.fade_in_solo = false;
                    b.fade_in_trans = Some(TransAnim::of(t, w0));
                }
                continue;
            }
            let Some(joint) = t.joint(&reel) else { continue };
            let (w0, w1) = (joint - t.in_offset, joint + t.out_offset);
            if w1.0 <= w0.0 {
                continue;
            }
            let solo = t.is_fade();
            // a morpher layer could cut the target (R.35): the id stayed on piece
            // No.0, and the joint went to the piece whose boundary sits on it —
            // without this a transition on a cut clip silently vanished
            if let Some(a) = t.a.and_then(|id| ends.ending(id, joint)).map(|i| &mut clips[i]) {
                a.fade_out = Some((w0, w1));
                a.fade_out_solo = solo;
                a.fade_out_trans = Some(TransAnim::of(t, w0));
                a.tail_ext = Tick((w1.0 - a.end.0).max(0));
            }
            if let Some(b) = t.b.and_then(|id| ends.starting(id, joint)).map(|i| &mut clips[i]) {
                b.fade_in = Some((w0, w1));
                b.fade_in_solo = solo;
                b.fade_in_trans = Some(TransAnim::of(t, w0));
                b.head_ext = Tick((b.start.0 - w0.0).max(0));
            }
        }
        // Composition order: the background first (large lane), the foreground
        // (lane 0) last. Inside ONE track, on an overlay from above, the one
        // that STARTED LATER is on top — the Vegas rule (the owner's decision after
        // R.28; before that the v1 rule “on top is the one with the smaller start”
        // applied, and the timeline strip diverged with it). Test 162.
        clips.sort_by_key(|c| (std::cmp::Reverse(c.lane), c.start.0));
        // the video tracks by number: a source names a track by id (second-source-input)
        let video_tracks: Vec<kt_model::TrackId> =
            kt_model::Reel::tracks(&reel).iter().filter(|t| t.kind == kt_model::LaneKind::Video).map(|t| t.id).collect();
        stream::link_stages(&mut clips, cams, (project.settings.width, project.settings.height), &video_tracks);
        // the track stages' events lie consecutively (the list is sorted by lane)
        let mut stages = stages;
        for st in &mut stages {
            let from = clips.iter().position(|c| c.lane == st.lane).unwrap_or(clips.len());
            let to = clips[from..].iter().position(|c| c.lane != st.lane).map_or(clips.len(), |n| from + n);
            st.events = from..to;
            st.index = LayerIndex::of(&clips[from..to]);
            // revision of the sub-composite: the track's properties plus the contents of its events
            let mut h = xxhash_rust::xxh3::Xxh3::new();
            h.update(&st.content.to_le_bytes());
            for c in &clips[from..to] {
                h.update(&c.fx_hash.to_le_bytes());
                h.update(&c.content.to_le_bytes());
                h.update(&c.start.0.to_le_bytes());
                h.update(&c.end.0.to_le_bytes());
            }
            st.revision = h.digest();
        }
        let index = LayerIndex::of(&clips);
        let placements = clips.iter().enumerate().filter(|(_, c)| c.nest.is_some()).map(|(i, _)| i as u32).collect();
        // Subtrees: one renderer for EACH reel in use.
        // The depth limit is held by the model (`validate`); here it is a safeguard
        // against a hostile file.
        let mut nests = std::collections::HashMap::new();
        if depth < kt_model::MAX_NEST_DEPTH {
            for c in effective.iter().filter(|c| c.kind == ClipKind::Video) {
                let Some(id) = project.sequence(c.media).map(|_| c.media) else { continue };
                let key = (id, instance_content(project, id, &c.overrides));
                nests.entry(key).or_insert_with(|| {
                    VideoRenderer::build_reel(
                        project,
                        facts,
                        nest_scales,
                        Some(id),
                        &c.overrides,
                        depth + 1,
                        deep,
                    )
                });
            }
        }
        VideoRenderer {
            clips,
            grid,
            // cameras are OWN to each reel: cameras may be placed inside a nesting,
            // and the active-camera rule is computed from its own reel
            cameras: (*resolved.cameras).clone(),
            cam_rows: resolved.cameras.iter().map(|c| kt_model::RowCurves::compile(&c.cam, &c.auto)).collect(),
            project_size: (project.settings.width, project.settings.height),
            nests,
            stages,
            stream_memo: stream_memo().clone(),
            stream_view: Default::default(),
            stream_pacing: None,
            stream_cap: None,
            idents: None,
            wand_paths: None,
            index,
            placements,
            deep,
        }
    }

    /// The events active at `t`, in the composite order (the time index, frame-work-by-edit).
    fn active(&self, t: Tick) -> impl Iterator<Item = &VideoClip> + '_ {
        self.index.at(t).iter().map(|&i| &self.clips[i as usize])
    }

    /// The events active at `t` by the time index and by the former scan (t2662): the same list.
    #[doc(hidden)]
    pub fn active_ids_for_tests(&self, t: Tick) -> (Vec<kt_model::ClipId>, Vec<kt_model::ClipId>) {
        (
            self.active(t).map(|c| c.id).collect(),
            self.clips.iter().filter(|c| c.active_at(t)).map(|c| c.id).collect(),
        )
    }

    /// The pacing with the order of the cache's bound as it is now.
    fn pacing(&self) -> Option<StreamPacing> {
        self.stream_pacing.map(|mut p| {
            if let Some(cap) = &self.stream_cap {
                p.order_bytes = StreamPacing::preview(cap()).order_bytes;
            }
            p
        })
    }

    /// The most positions a composite computes of a stream history itself (`None` — not paced): a
    /// frame short by more waits for the prefetch thread's walk (ahead-kept D1).
    pub fn stream_compose_steps(&self) -> Option<usize> {
        self.stream_pacing.map(|p| p.compose_steps)
    }

    /// The bytes the stream stages' order takes now (`None` — not paced).
    pub fn stream_order_bytes(&self) -> Option<usize> {
        self.pacing().map(|p| p.order_bytes)
    }

    /// Pace the stream stages by a cache whose bound moves (frames-cache-growth): the order reads
    /// `cap` when it is made, a quarter of it, as [`StreamPacing::preview`] says.
    pub fn set_stream_cap(&mut self, cap: Arc<dyn Fn() -> usize + Send + Sync>) {
        for sub in self.nests.values_mut() {
            sub.set_stream_cap(cap.clone());
        }
        self.stream_cap = Some(cap);
    }

    /// The reader of what the player's sources decode (`BurstCache::ident_reader`), for this renderer and
    /// its reels.
    pub fn set_source_idents(&mut self, idents: kt_cache::IdentReader) {
        for sub in self.nests.values_mut() {
            sub.set_source_idents(idents.clone());
        }
        self.idents = Some(idents);
    }

    /// The followed seeds' paths (wand-follow D3): with them a wand seed takes its position from its path, and a frame
    /// whose path is not known yet is incomplete. A composition's own events read them through the root's renderer too
    /// (the sub-plan's context takes them from the root's, wand-follow D9.1); what names a composition instance's own
    /// paths the pass publishes into the store.
    pub fn set_wand_paths(&mut self, paths: Option<Arc<crate::wand_paths::WandPaths>>) {
        self.wand_paths = paths;
    }

    fn ident_look(&self) -> impl Fn(&[SourceId]) -> Vec<Option<kt_cache::SourceIdent>> + '_ {
        move |of| self.idents.as_ref().map_or_else(|| vec![None; of.len()], |r| r(of))
    }

    /// The most positions a stream stage of the last `frame_plan` (its reels and track stages
    /// included) still lacked under the preview's pacing; 0 — none was short. Such a frame is
    /// incomplete: the history is the prefetch thread's to walk.
    ///
    /// Per calling thread: the preview's compose thread and the loop fill plan on one renderer at
    /// once (scheduler-followups D5), and each reads its own plan's answer.
    pub fn stream_short(&self) -> u64 {
        STREAM_SHORT.with(|h| h.get())
    }

    /// Pace the stream stages as a live preview must (decode-request-storm): the order names the
    /// earliest history frames that fit `order_bytes`, a composite runs a stage only when its frame
    /// lacks at most `compose_steps` positions, and the rest is `stream_advance` off the UI thread.
    pub fn set_stream_pacing(&mut self, pacing: Option<StreamPacing>) {
        for sub in self.nests.values_mut() {
            sub.set_stream_pacing(pacing);
        }
        self.stream_pacing = pacing;
    }

    /// The memo the stream stages of this renderer (and of its reels) keep their codec results
    /// in (datamosh-codec-path, D3): the preview's shared one by default; an export gives its own.
    pub fn set_stream_memo(&mut self, memo: Arc<kt_plugin_api::stream::StreamMemo>) {
        for sub in self.nests.values_mut() {
            sub.set_stream_memo(memo.clone());
        }
        self.stream_memo = memo;
    }

    /// Run every stream stage active at `t` as far as the cached frames allow (the export's
    /// pre-roll, D6; the live preview's prefetch thread, decode-request-storm): the results stay
    /// in the memo, so the next `layers_at` names less. `true` — a stage still lacks frames.
    pub fn stream_advance(&self, cache: &BurstCache, t: Tick, quality: Quality) -> bool {
        let mut pending = false;
        for c in self.active(t) {
            for (_, s, _) in streams_of(c) {
                pending |= self.stream_advance_clip(cache, s, t, quality);
                // nobody wants this advance any more: the rest of the stages neither
                if stream::stopping() {
                    return true;
                }
            }
            if let Some(sub) = c.nest.and_then(|k| self.nests.get(&k)) {
                pending |= sub.stream_advance(cache, clip_inner_tick(c, t, &self.grid), clip_decode_quality(c, quality));
            }
        }
        pending
    }

    /// Advance the stream stages over a run of moments `from ..= to` (no wrap) as ONE walk per stage
    /// (stream-history-on-device, found-defects 391): each stage active at `from` walks to its last
    /// position in the run, a stage that starts inside the run walks to `to`. The walk reaches `from`
    /// first. `true` — a stage was left short.
    pub fn stream_advance_run(&self, cache: &BurstCache, from: Tick, to: Tick, quality: Quality) -> bool {
        let step = self.grid.frame_step().max(1);
        let mut pending = false;
        let mut done: Vec<kt_model::ClipId> = Vec::new();
        for (c, s) in self.active(from).flat_map(|c| streams_of(c).map(move |(_, s, _)| (c, s))) {
            // the run's last moment inside this event
            let last = Tick(to.0.min(self.grid.align_floor(Tick(c.end.0 - 1)).0).max(from.0));
            // the frame on screen first: its batch comes back before the frames ahead are walked
            let short = self.stream_advance_clip(cache, s, from, quality);
            pending |= short;
            if !short && last.0 > from.0 && !stream::stopping() {
                pending |= self.stream_advance_clip(cache, s, last, quality);
            }
            if stream::stopping() {
                return true;
            }
            done.push(c.id);
        }
        if to.0 > from.0 {
            for c in self.active(to).filter(|c| !done.contains(&c.id)) {
                for (_, s, _) in streams_of(c) {
                    pending |= self.stream_advance_clip(cache, s, to, quality);
                }
            }
        }
        // a reel's stages: per moment, as before
        if self.active(from).chain(self.active(to)).any(|c| c.nest.is_some()) {
            let mut t = from;
            while t.0 <= to.0 {
                for c in self.active(t) {
                    if let Some(sub) = c.nest.and_then(|k| self.nests.get(&k)) {
                        pending |= sub.stream_advance(cache, clip_inner_tick(c, t, &self.grid), clip_decode_quality(c, quality));
                    }
                }
                t = Tick(t.0 + step);
            }
        }
        pending
    }

    /// One stage's advance to moment `t` (the body of `stream_advance`).
    fn stream_advance_clip(&self, cache: &BurstCache, c: &VideoClip, t: Tick, quality: Quality) -> bool {
        let Some(st) = &c.stream else { return false };
        let cs = stream::ClipStream::new(c, st, &self.grid, quality, Some(cache), &|of| cache.idents(of));
        let cs = if self.stream_view.load(std::sync::atomic::Ordering::Relaxed) { cs.with_view(&self.stream_memo) } else { cs };
        let n = cs.pos(t);
        let needs = st.kernel().needs(&st.values, &cs, n, &self.stream_memo).len();
        if needs == 0 {
            return false;
        }
        let mut span = kt_time::trace::span(kt_time::trace::Ev::StreamAdvance);
        span.id(c.id.0).a(n as u64).b(needs as u64);
        let short = !st.kernel().advance(&st.values, &cs, n, &self.stream_memo);
        if cs.stopped().is_some() {
            span.aux(kt_time::trace::stream::STOPPED);
            cs.trace_stop(n);
            return true;
        }
        if kt_time::trace::on() {
            let left = st.kernel().needs(&st.values, &cs, n, &self.stream_memo).len();
            span.c(needs.saturating_sub(left) as u64).aux(if short { kt_time::trace::stream::SOURCE_MISSING } else { kt_time::trace::stream::DONE });
        }
        short
    }

    /// Tell the stream memo the moment the host shows from (stream-history-on-device D4); `None` —
    /// every position is shown (the default).
    pub fn set_stream_view(&self, from: Option<Tick>) {
        self.stream_view.store(from.is_some(), std::sync::atomic::Ordering::Relaxed);
        self.stream_memo.set_view(from.map(|t| t.0));
    }

    /// The checkpoints the stream stages active at `t` keep for a walk of `t`'s history (the memo's
    /// sizing); the largest over the stages, a reel's included (found-defects 512).
    pub fn stream_checkpoints(&self, t: Tick, quality: Quality) -> usize {
        self.active(t)
            .flat_map(|c| {
                let own = streams_of(c).map(|(_, s, st)| {
                    let cs = stream::ClipStream::new(s, st, &self.grid, quality, None, &self.ident_look());
                    st.kernel().checkpoints(&st.values, &cs, cs.pos(t))
                });
                let sub = c
                    .nest
                    .and_then(|k| self.nests.get(&k))
                    .map(|sub| sub.stream_checkpoints(clip_inner_tick(c, t, &self.grid), clip_decode_quality(c, quality)));
                own.chain(sub).collect::<Vec<_>>()
            })
            .max()
            .unwrap_or(0)
    }

    /// What the stream stages over the loop `from .. to` keep (stream-memo-budget, found-defects 512,
    /// 518): every stage at its own size, reels included, counting the positions it shows in the
    /// region and the checkpoints of its walk to its last one there. Reads no frame; walks the
    /// region's moments once.
    pub fn stream_want(&self, from: Tick, to: Tick, quality: Quality) -> StreamWant {
        let mut stages = std::collections::HashMap::new();
        let step = self.grid.frame_step().max(1);
        let mut t = self.grid.align_floor(from);
        while t.0 < to.0 {
            self.stream_stages_at(t, quality, &mut stages);
            t = Tick(t.0 + step);
        }
        let mut want = StreamWant::default();
        for s in stages.into_values() {
            let per = s.frame / 2;
            want.positions += s.positions.len();
            want.lap_bytes += per * s.positions.len();
            want.per_position = want.per_position.max(per);
            let cs = stream::ClipStream::new(s.clip, s.stage, s.grid, s.quality, None, &self.ident_look());
            want.checkpoint_bytes += 2 * per * s.stage.kernel().checkpoints(&s.stage.values, &cs, s.last);
        }
        want
    }

    /// The stream stages active at `t`, through the reels (`stream_want`).
    fn stream_stages_at<'a>(&'a self, t: Tick, quality: Quality, out: &mut std::collections::HashMap<(usize, kt_model::ClipId, usize), WantStage<'a>>) {
        for c in self.active(t) {
            for (n, clip, st) in streams_of(c) {
                let cs = stream::ClipStream::new(clip, st, &self.grid, quality, None, &self.ident_look());
                let pos = cs.pos(t);
                let s = out.entry((self as *const VideoRenderer as usize, c.id, n)).or_insert_with(|| {
                    let sq = stream::stream_quality(clip, st, quality);
                    WantStage {
                        clip,
                        stage: st,
                        grid: &self.grid,
                        quality,
                        frame: sq.width as usize * sq.height as usize * 4,
                        positions: std::collections::HashSet::new(),
                        last: pos,
                    }
                });
                s.positions.insert(pos);
                s.last = s.last.max(pos);
            }
            if let Some(sub) = c.nest.and_then(|k| self.nests.get(&k)) {
                sub.stream_stages_at(clip_inner_tick(c, t, &self.grid), clip_decode_quality(c, quality), out);
            }
        }
    }

    /// Keep the loop the host plays in this renderer's stream memo (`StreamMemo::keep_loop`), and,
    /// for the preview's, in the front memo it feeds from (loop-keeps-its-lap).
    pub fn stream_keep_loop(&self, on: bool) {
        self.stream_memo.keep_loop(on);
        if Arc::ptr_eq(&self.stream_memo, stream_memo()) {
            front_memo().keep_loop(on);
        }
    }

    /// Whether this renderer keeps its stream history in `memo`.
    pub fn shares_stream_memo(&self, memo: &Arc<kt_plugin_api::stream::StreamMemo>) -> bool {
        Arc::ptr_eq(&self.stream_memo, memo)
    }

    /// The host's loop came round: a new lap for the stream memo (`StreamMemo::lap`).
    pub fn stream_lap(&self) {
        self.stream_memo.lap();
        if Arc::ptr_eq(&self.stream_memo, stream_memo()) {
            front_memo().lap();
        }
    }

    /// The largest frame (RGBA bytes) a stream stage active at `t` orders (decode-request-storm:
    /// what the player's look-ahead of the stages may keep in the memo); 0 — none.
    /// What this renderer's stream memo holds at most (the look-ahead's reach, gpu-throughput D3).
    pub fn stream_memo_cap(&self) -> usize {
        self.stream_memo.bytes_cap()
    }

    pub fn stream_frame_bytes(&self, t: Tick, quality: Quality) -> usize {
        self.active(t)
            .map(|c| {
                let own = streams_of(c).map(|(_, s, st)| {
                    let sq = stream::stream_quality(s, st, quality);
                    sq.width as usize * sq.height as usize * 4
                });
                let sub = c
                    .nest
                    .and_then(|k| self.nests.get(&k))
                    .map_or(0, |sub| sub.stream_frame_bytes(clip_inner_tick(c, t, &self.grid), clip_decode_quality(c, quality)));
                own.max().unwrap_or(0).max(sub)
            })
            .max()
            .unwrap_or(0)
    }

    /// Frames needed for the composition of moment `t` (aligned by the caller):
    /// (media, source pts, DECODE QUALITY). Order — back-to-front.
    ///
    /// Quality is part of the order (R.46, item 318), not a property of the session: a clip with
    /// a zooming chain is decoded larger than Quality. The caller must
    /// warm and read EXACTLY this quality — otherwise a permanent cache miss
    /// (t247d), now along the size axis too (t312).
    pub fn layers_at(&self, t: Tick, quality: Quality) -> Vec<(MediaId, Tick, Quality)> {
        let mut out = Vec::new();
        self.layers_at_into(t, quality.with_deep(self.deep), false, &mut out);
        out
    }

    /// The order GOES DOWN into the nesting (R.50, wave B): a reel has no source, it has
    /// content. If it did not descend, the prefetch would warm an address that does not
    /// exist, while the composite would read real frames: a permanent cache miss,
    /// the very one that invariant 4 is against.
    fn layers_at_into(
        &self,
        t: Tick,
        quality: Quality,
        blend_footage: bool,
        out: &mut Vec<(MediaId, Tick, Quality)>,
    ) {
        for c in self.active(t) {
            // in “blend” mode the layer reads TWO frames — the prefetch
            // must warm both, otherwise the second would never be requested
            let (a, b) = clip_frame_keys(c, t, &self.grid, blend_footage);
            match c.nest.and_then(|k| self.nests.get(&k)) {
                // the reel's inner time is CONTINUOUS (R.56, item 448): the order
                // descends at the same tick at which the plan assembles the
                // sub-composite, and the QUALITY is raised by the reel's scale step —
                // the order and the read must ask for the same thing
                // (invariant 4). The “blend” mode travels DOWN: the leaves blend,
                // and they must warm both sides of the pair.
                Some(sub) => sub.layers_at_into(
                    a,
                    clip_decode_quality(c, quality).with_deep(sub.deep),
                    nest_blend(c, blend_footage),
                    out,
                ),
                None => {
                    self.leaf_keys(c, t, quality, a, b.map(|(p, _)| p), out);
                    // every read of the layer orders what it reads (fx-graph-dag D2): the order is
                    // the read (invariant 4) for each of them
                    for (_, r) in &c.reads {
                        let (ra, rb) = clip_frame_keys(r, t, &self.grid, blend_footage);
                        self.leaf_keys(r, t, quality, ra, rb.map(|(p, _)| p), out);
                    }
                }
            }
        }
    }

    /// The moments the footage under `t` is at: every leaf with a grid of its own (a file's video, not a generator, a
    /// still, a placeholder or a reel's own time), by its address and its source moment, the reels descended into.
    /// Two frames whose lists differ ought to differ: the picture check reads a repeat there as frozen footage, and
    /// a still, a speed 0 or a frame hold (the same list) as intended (picture-check D2).
    pub fn moving_at(&self, t: Tick) -> Vec<(MediaId, Tick)> {
        let mut out = Vec::new();
        for c in self.active(t) {
            match c.nest.and_then(|k| self.nests.get(&k)) {
                Some(sub) => out.extend(sub.moving_at(clip_inner_tick(c, t, &self.grid))),
                None if !c.procedural => out.push((c.media, clip_source_pts(c, t, &self.grid))),
                None => {}
            }
        }
        out
    }

    /// The frames a LEAF layer reads at `t`: the stream frames its stage still needs at the codec's
    /// size, or its frame (and the blend pair's) at its decode quality.
    fn leaf_keys(
        &self,
        c: &VideoClip,
        t: Tick,
        quality: Quality,
        a: Tick,
        b: Option<Tick>,
        out: &mut Vec<(MediaId, Tick, Quality)>,
    ) {
        // a STREAM stage replaces the source: the order is the stream frames its kernel
        // still needs at the codec's size, and nothing at the ordinary quality (D5)
        if let Some(st) = c.stream.as_deref() {
            let cs = stream::ClipStream::new(c, st, &self.grid, quality, None, &self.ident_look());
            let needs = st.kernel().needs(&st.values, &cs, cs.pos(t), &self.stream_memo);
            match self.pacing() {
                Some(p) => cs.order(cs.window(&needs, p.order_bytes), out),
                None => cs.order(&needs, out),
            }
            // a wand reads the SOURCE picture (the owner's Q35 a, magic-wand-mask D3): its frame is ordered as part of
            // the moment, at the decode quality, as the read below takes it (invariant 4)
            if c.masks.as_ref().is_some_and(|m| m.has_wand()) {
                out.push((c.media, a, clip_decode_quality(c, quality)));
            }
            return;
        }
        let dq = clip_decode_quality(c, quality);
        out.push((c.media, a, dq));
        if let Some(p) = b {
            out.push((c.media, p, dq));
        }
    }

    /// All frame keys for the timeline range (prefetch/export).
    pub fn wanted_frames(
        &self,
        range: kt_time::TickRange,
        quality: Quality,
    ) -> Vec<(MediaId, Tick, Quality)> {
        let mut out = Vec::new();
        let step = self.grid.frame_step();
        let mut t = self.grid.align_floor(range.start);
        while t < range.end {
            out.extend(self.layers_at(t, quality));
            t = Tick(t.0 + step);
        }
        out.sort();
        out.dedup();
        out
    }

    /// Decode quality of each video clip (R.46, item 322): the coverage bars
    /// in the UI ask coverage for IT. Id — of the effective
    /// clip (a morpher layer could cut the source into pieces with different
    /// chains, and hence different scale steps).
    pub fn video_decode_qualities(&self, quality: Quality) -> Vec<(kt_model::ClipId, Quality)> {
        let quality = quality.with_deep(self.deep);
        self.clips.iter().map(|c| (c.id, clip_order_quality(c, quality))).collect()
    }

    /// The size each media is decoded at for the preview quality, the largest of its events, inside
    /// reels too (a source copy is chosen by it, persistent-cache D3).
    pub(crate) fn media_decode_sizes(&self, quality: Quality, out: &mut std::collections::BTreeMap<u64, (u32, u32)>) {
        let quality = quality.with_deep(self.deep);
        let mut take = |c: &VideoClip| {
            let d = clip_order_quality(c, quality);
            let e = out.entry(c.media.0).or_insert((0, 0));
            *e = (e.0.max(d.width), e.1.max(d.height));
        };
        for c in &self.clips {
            take(c);
            c.reads.iter().for_each(|(_, r)| take(r));
        }
        for c in &self.clips {
            if let Some(sub) = c.nest.and_then(|k| self.nests.get(&k)) {
                sub.media_decode_sizes(clip_decode_quality(c, quality), out);
            }
        }
    }

    /// The reads a layer makes beyond its own (fx-graph-dag D2), for the coverage strip's rows and the
    /// performance panel: what each reads at and the material it walks.
    pub fn read_rows(&self, quality: Quality) -> Vec<ReadRow> {
        let quality = quality.with_deep(self.deep);
        let row = |c: &VideoClip, slot: usize, r: &VideoClip| {
            let span = r.warp.as_ref().map_or((0, (c.end - c.start).0), |w| w.span());
            ReadRow { clip: c.id, start: c.start, end: c.end, opens: c.fx[slot].clone(), quality: clip_order_quality(r, quality), material: (c.source_in.0 + span.0, c.source_in.0 + span.1) }
        };
        self.clips.iter().flat_map(|c| c.reads.iter().map(move |(slot, r)| row(c, *slot, r))).collect()
    }

    /// Maximum decode quality among the clips (R.46, item 318): the cache and lookahead
    /// budgets count memory by IT, not by Quality — otherwise
    /// an export chunk is underestimated by S² times (item 15: “black render”).
    pub fn max_decode_quality(&self, quality: Quality) -> Quality {
        let quality = quality.with_deep(self.deep);
        self.clips
            .iter()
            .map(|c| clip_decode_quality(c, quality))
            .chain(self.clips.iter().filter(|c| c.stream.is_some()).map(|c| clip_order_quality(c, quality)))
            // a read decodes at its own step (fx-graph-dag D2)
            .chain(self.clips.iter().flat_map(|c| c.reads.iter()).map(|(_, r)| {
                if r.stream.is_some() { clip_order_quality(r, quality) } else { clip_decode_quality(r, quality) }
            }))
            .chain(self.clips.iter().filter_map(|c| {
                let sub = self.nests.get(&c.nest?)?;
                Some(sub.max_decode_quality(clip_decode_quality(c, quality)))
            }))
            .max()
            .unwrap_or(quality)
    }

    /// Coverage of NESTINGS in the ticks of their content (R.50, B6).
    ///
    /// The coverage of a nesting is the **INTERSECTION** of the coverage of its children.
    /// Not the union: a union would lie in the GOOD direction — it would show as warm a
    /// place where half of the layers have not yet arrived, and that is exactly what
    /// invariant 4 is against (“the cache is the only truth”).
    ///
    /// Computed by interval arithmetic: from the reel's span the NOT-WARM part of each child
    /// is subtracted. A hole between the children stays warm — there is nothing to decode
    /// there, and that is true.
    ///
    /// **A child with time stretching participates as a whole**: the warp map
    /// converts source intervals into content intervals non-linearly, and an
    /// approximate conversion here is worse than an honest coarsening — such a child
    /// counts as warm only if all of it is warm.
    pub fn nest_coverage(
        &self,
        cache: &BurstCache,
        quality: Quality,
    ) -> Vec<(kt_model::ClipId, Vec<std::ops::Range<i64>>)> {
        let mut out = Vec::new();
        #[allow(clippy::type_complexity)]
        let mut same: std::collections::HashMap<(Option<NestKey>, u32, u32, i64, i64, bool), Vec<std::ops::Range<i64>>> =
            Default::default();
        for c in self.placements.iter().map(|&i| &self.clips[i as usize]) {
            let Some(sub) = c.nest.and_then(|k| self.nests.get(&k)) else { continue };
            // The window is by the SPAN of the material (R.55 C4, the axis refined in R.57):
            // for a stretched instance it is not equal to its length on the
            // timeline, and the bar would lie in the GOOD direction — which
            // invariant 4 does not allow. A mirrored interval is the same,
            // only the direction changes, not the bounds; for a signed curve the bounds
            // are given by the span, not by “how much was eaten”.
            let win = match &c.warp {
                Some(w) => {
                    let (lo, hi) = w.span();
                    (c.source_in.0 + lo)..(c.source_in.0 + hi).max(c.source_in.0 + lo + 1)
                }
                None => c.source_in.0..(c.source_in.0 + c.end.0 - c.start.0),
            };
            let dq = clip_decode_quality(c, quality);
            let blend = nest_blend(c, false);
            // the placements of one release over one window ask once per call (found-defects 154)
            let key = (c.nest, dq.width, dq.height, win.start, win.end, blend);
            let runs = match same.get(&key) {
                Some(r) => r.clone(),
                None => {
                    let r = sub.reel_coverage(cache, dq, win, blend);
                    same.insert(key, r.clone());
                    r
                }
            };
            out.push((c.id, runs));
        }
        out
    }

    /// Coverage of the reel's CONTENT over the window `win` (reel ticks).
    fn reel_coverage(
        &self,
        cache: &BurstCache,
        quality: Quality,
        win: std::ops::Range<i64>,
        blend_footage: bool,
    ) -> Vec<std::ops::Range<i64>> {
        // when blending, a leaf reads ONE MORE frame on the right (R.56, item 448):
        // if the window is not widened, the bar would call warm a place whose
        // second half of the pair has not arrived, and that is a lie in the GOOD direction
        let pair_ext = |c: &VideoClip| -> i64 {
            if blend_footage || c.warp.as_ref().is_some_and(|w| w.blend()) {
                self.grid.frame_step().max(1)
            } else {
                0
            }
        };
        // only the events the window meets (the time index), their cold parts subtracted from the
        // window in one pass (frame-work-by-edit, found-defects 154)
        let mut colds: Vec<std::ops::Range<i64>> = Vec::new();
        for i in self.index.over(win.start, win.end) {
            let c = &self.clips[i as usize];
            let body = c.start.0.max(win.start)..(c.end.0 + c.tail_ext.0).min(win.end);
            if body.start >= body.end {
                continue;
            }
            // a nested reel inside a reel — the same arithmetic one level down
            let cold = if let Some(sub) = c.nest.and_then(|k| self.nests.get(&k)) {
                // A STRETCHED or MIRRORED nesting — as a whole or not at all,
                // exactly like a stretched file child (R.55, C4):
                // `shift_runs` is a LINEAR map, and under the warp it lies, and
                // the bar has no right to lie in the GOOD direction.
                let inner = match &c.warp {
                    Some(w) => {
                        let (lo, hi) = w.span();
                        (c.source_in.0 + lo)..(c.source_in.0 + hi).max(c.source_in.0 + lo + 1)
                    }
                    None => c.source_in.0..(c.source_in.0 + c.end.0 - c.start.0),
                };
                let sub_warm = sub.reel_coverage(
                    cache,
                    clip_decode_quality(c, quality),
                    inner.clone(),
                    nest_blend(c, blend_footage),
                );
                if c.warp.is_some() || c.reversed {
                    let full =
                        sub_warm.iter().any(|r| r.start <= inner.start && r.end >= inner.end);
                    if full { Vec::new() } else { vec![body.clone()] }
                } else {
                    subtract(vec![body.clone()], shift_runs(sub_warm, c.start.0 - c.source_in.0))
                }
            } else if let Some(w) = &c.warp {
                // a stretched child — as a whole or not at all (see the doc).
                // The window is the SPAN of the material (R.57): the event length has nothing to do
                // with it — at 0.5× it is twice what was read, and the bar
                // would lie in the COLD direction.
                let (lo, hi) = w.span();
                let b0 = c.source_in.0 + lo;
                let b1 = (c.source_in.0 + hi).max(b0 + 1) + pair_ext(c);
                let runs = cache.coverage(
                    SourceId(c.media.0),
                    kt_cache::BurstKind::video(Some(clip_decode_quality(c, quality))),
                    b0..b1,
                );
                let full = runs.iter().any(|r| r.start <= b0 && r.end >= b1);
                if full { Vec::new() } else { vec![body.clone()] }
            } else {
                let ext = pair_ext(c);
                let b0 = c.source_in.0;
                let b1 = b0 + (c.end.0 - c.start.0).max(1) + ext;
                let runs = cache.coverage(
                    SourceId(c.media.0),
                    kt_cache::BurstKind::video(Some(clip_decode_quality(c, quality))),
                    b0..b1,
                );
                // source → reel time; with reversed, the material runs toward it.
                // When blending, the run is SHORTENED on the right by one frame: a place
                // is ready only if the second half of the pair has arrived too.
                let mapped: Vec<std::ops::Range<i64>> = runs
                    .into_iter()
                    .map(|r| r.start..(r.end - ext))
                    .filter(|r| r.start < r.end)
                    .map(|r| {
                        if c.reversed {
                            let len = c.end.0 - c.start.0;
                            let s = c.start.0 + (len - (r.end - c.source_in.0));
                            let e = c.start.0 + (len - (r.start - c.source_in.0));
                            s..e
                        } else {
                            (c.start.0 + (r.start - c.source_in.0))
                                ..(c.start.0 + (r.end - c.source_in.0))
                        }
                    })
                    .collect();
                subtract(vec![body.clone()], mapped)
            };
            colds.extend(cold);
        }
        subtract(vec![win], colds)
    }

    /// The frame at `t` from the cache through `exec`: complete, or a layer was missing and skipped
    /// (playback does not wait, invariant No. 5).
    pub fn compose_on(
        &self,
        exec: &dyn VideoGpuExec,
        cache: &BurstCache,
        t: Tick,
        quality: Quality,
        out: &mut Vec<u8>,
    ) -> Result<bool, GpuExecError> {
        exec.execute_into(&self.frame_plan(cache, t, quality), out)
    }

    /// The media whose frames the composite at `t` names and the cache does not have: what a frame
    /// that came out incomplete lacked (export-pipeline-determinism D4). Sorted, each once.
    pub fn absent_layers(&self, cache: &BurstCache, t: Tick, quality: Quality) -> Vec<MediaId> {
        let mut media: Vec<MediaId> = self
            .layers_at(t, quality)
            .into_iter()
            .filter(|(m, pts, q)| !cache.contains_video(crate::fetch::source_id(*m), Some(*q), video_cache_idx(*pts)))
            .map(|(m, _, _)| m)
            .collect();
        media.sort();
        media.dedup();
        media
    }

    /// Whether a stream stage (datamosh-codec-path) runs anywhere in this renderer's tree: its
    /// export pre-roll decodes on the compose thread, so the pipelined export keeps the serial
    /// composite for such a project (export-throughput D2).
    pub fn has_stream_stages(&self) -> bool {
        self.clips.iter().any(|c| c.stream.is_some() || c.reads.iter().any(|(_, r)| r.stream.is_some()))
            || self.nests.values().any(|n| n.has_stream_stages())
    }

    /// How many SUB-RENDERERS this reel holds (R.59, stage 3).
    ///
    /// A guard for the t442/t443 gain: two instances of one reel WITHOUT
    /// overrides must share ONE node — that was the point of the tree. The key became
    /// a pair (reel, revision), and without a counter this property cannot be
    /// checked from outside.
    pub fn nest_count(&self) -> usize {
        self.nests.len()
    }

    /// Maximum number of simultaneous video layers (including transition handles) — export
    /// divides the chunk budget by this number (R.31 item 4).
    pub fn max_concurrent_layers(&self) -> usize {
        self.max_concurrent_layers_in(false)
    }

    /// The same inside a reel onto which blending is inherited (R.56,
    /// item 448): the pair is counted at the LEAF, and it must be counted where it
    /// lives — otherwise the chunk budget would diverge from what the plan does.
    fn max_concurrent_layers_in(&self, blend_footage: bool) -> usize {
        let mut evs: Vec<(i64, i32)> = Vec::with_capacity(self.clips.len() * 2);
        for c in &self.clips {
            // a blending layer holds TWO frames at once (R.37 C5). Failing to account for
            // this — the export chunk would evict the neighbour before compositing, the
            // starvation branch would fire, and EXPORT BYTES would come to depend on the timing of the
            // cache.
            // A NESTING ITSELF never has a pair (R.56, item 448): its leaves blend,
            // and the double buffer is counted INSIDE — if we counted it here too, the budget would
            // diverge from what the plan does.
            let blends =
                c.nest.is_none() && (blend_footage || c.warp.as_ref().is_some_and(|w| w.blend()));
            let mut w = if blends { 2 } else { 1 };
            // each read of the layer holds its own frame (fx-graph-dag D2), a blending one two
            for (_, r) in &c.reads {
                w += if blend_footage || r.warp.as_ref().is_some_and(|w| w.blend()) { 2 } else { 1 };
            }
            // A nesting holds ITS OWN sub-composite buffer plus everything
            // that is alive inside it at the same time (R.50). Under-counting makes EXPORT
            // BYTES depend on the timing of the cache — literally the R.37 C5
            // regression.
            if let Some(sub) = c.nest.and_then(|k| self.nests.get(&k)) {
                w += sub.max_concurrent_layers_in(nest_blend(c, blend_footage)) as i32;
            }
            evs.push((c.start.0 - c.head_ext.0, w));
            evs.push((c.end.0 + c.tail_ext.0, -w));
        }
        evs.sort();
        let (mut cur, mut max) = (0i32, 0i32);
        for (_, d) in evs {
            cur += d;
            max = max.max(cur);
        }
        max.max(1) as usize
    }

    /// Frame plan for an external executor (GPU in kt-gpu). The pre-FX frames
    /// are already read from the cache (recency bumped), the layer structure is settled.
    pub fn frame_plan(&self, cache: &BurstCache, t: Tick, quality: Quality) -> FramePlan<'_> {
        self.plan_with(cache, t, quality, false)
    }

    /// An instance of a reel among this renderer's events, with its sub-renderer (the pass's doors below).
    fn nest_of(&self, id: kt_model::ClipId) -> Option<(&VideoClip, &VideoRenderer)> {
        let clip = self.clips.iter().find(|c| c.id == id && c.nest.is_some())?;
        let sub = self.nests.get(clip.nest.as_ref()?)?;
        Some((clip, sub))
    }

    /// What the sub-plan of the instance `id` reads at the composition's own tick `inner`, asked at `quality` — the order of the follow
    /// pass's own cache, as `layers_at` is of the prefetch's (invariant 4: one door, `nest_plan`).
    pub fn nest_layers(&self, id: kt_model::ClipId, inner: Tick, quality: Quality) -> Option<Vec<(MediaId, Tick, Quality)>> {
        let (clip, sub) = self.nest_of(id)?;
        Some(sub.layers_at(inner, clip_decode_quality(clip, quality)))
    }

    /// The instance `id`'s nest layer as the plan assembles it (`nest_plan`): the same clips, inner time and overrides, at `quality`, its
    /// events' following seeds reading `paths`. The follow pass's door to a composition's picture (wand-follow D9.1): what it hands the
    /// executor composes is what the live plan's instance shows, at another size.
    pub fn nest_plan_at<'a>(
        &'a self,
        id: kt_model::ClipId,
        cache: &BurstCache,
        inner: Tick,
        quality: Quality,
        paths: Option<&'a crate::wand_paths::WandPaths>,
    ) -> Option<FramePlan<'a>> {
        let (clip, sub) = self.nest_of(id)?;
        let outer = PlanCtx {
            grid: &self.grid,
            cameras: &self.cameras,
            cam_rows: &self.cam_rows,
            project_size: self.project_size,
            nests: &self.nests,
            stages: &self.stages,
            blend_footage: false,
            stream_memo: &self.stream_memo,
            stream_view: false,
            stream_pacing: self.pacing(),
            probe: false,
            wand_paths: paths,
            deep: self.deep,
        };
        let plan = nest_plan(sub, clip, &outer, cache, inner, clip_decode_quality(clip, quality));
        Some(plan)
    }

    /// The plan whose only use is its key (structured-telemetry): a stream stage gives the key its
    /// kernel names for the frame and runs nothing (`StreamKernel::key`), so asking whether the
    /// executor keeps the moment's composite costs no history. Its key equals the key of the
    /// frame's full plan whenever that plan renders the stage's own frame; never execute it.
    pub fn probe_plan(&self, cache: &BurstCache, t: Tick, quality: Quality) -> FramePlan<'_> {
        self.plan_with(cache, t, quality, true)
    }

    fn plan_with(&self, cache: &BurstCache, t: Tick, quality: Quality, probe: bool) -> FramePlan<'_> {
        let ctx = PlanCtx {
            probe,
            grid: &self.grid,
            cameras: &self.cameras,
            cam_rows: &self.cam_rows,
            project_size: self.project_size,
            nests: &self.nests,
            stages: &self.stages,
            stream_memo: &self.stream_memo,
            stream_view: self.stream_view.load(std::sync::atomic::Ordering::Relaxed),
            stream_pacing: self.pacing(),
            blend_footage: false,
            wand_paths: self.wand_paths.as_deref(),
            deep: self.deep,
        };
        if !probe {
            STREAM_SHORT.with(|h| h.set(0));
        }
        build_plan(&self.clips, &self.index, &ctx, cache, t, quality)
    }
}

/// A stream layer of this thread's plan lacks `n` positions of its history (`stream::run`).
pub(crate) fn note_stream_short(n: u64) {
    STREAM_SHORT.with(|h| h.set(h.get().max(n)));
}

thread_local! {
    /// The most positions a paced stream stage of this thread's last full plan still lacked (0 —
    /// none short): the frame is incomplete, and the preview writes the catch-up under Loading
    /// (catch-up-shows-loading).
    static STREAM_SHORT: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

/// Plan-building context: the grid, cameras and the project's world size.
struct PlanCtx<'a> {
    grid: &'a FpsGrid,
    cameras: &'a kt_model::shared::Events<kt_model::CameraEvent>,
    cam_rows: &'a [kt_model::RowCurves],
    project_size: (u32, u32),
    /// Renderers of nested reels — sub-plans are built from them (R.50).
    nests: &'a std::collections::HashMap<NestKey, VideoRenderer>,
    /// Video track stages (R.62). In the SUB-plan of the stage itself it is empty —
    /// otherwise it would assemble itself endlessly.
    stages: &'a [VideoTrackStage],
    /// Frame blending, inherited from the nesting ABOVE (R.56, item 448).
    /// The mode sits on the reel instance, and its LEAVES execute it: this way one
    /// sub-composite remains per frame (two would cost double on the GPU), and procedural content inside does not land on the grid instead of
    /// continuous time. At the root it is always `false` — the bytes of GOLDEN_VIDEO
    /// rest on this.
    blend_footage: bool,
    /// The memo of the stream stages (datamosh-codec-path, D3): the root renderer's, inherited
    /// downward, so an export's private memo serves its reels too.
    stream_memo: &'a kt_plugin_api::stream::StreamMemo,
    /// The memo's view (a tick of the root timeline) applies here: the root and its track stages;
    /// a reel's sub-plan runs on its own time and reads every position back.
    stream_view: bool,
    /// The live preview's pacing of the stream stages (decode-request-storm), inherited downward.
    stream_pacing: Option<StreamPacing>,
    /// The most positions a stream layer of the plan lacks (the root renderer's counter).
    /// A key-only plan (`probe_plan`): stream stages are keyed, not run.
    probe: bool,
    /// The followed seeds' paths (wand-follow D3); `None` — seeds stand at their keys.
    wand_paths: Option<&'a crate::wand_paths::WandPaths>,
    /// This plan's FORM (hdr-sources-to-sdr D8): the renderer's own precision — the root
    /// project's, a reel's own against it, a track stage's its parent's.
    deep: bool,
}

/// The chain's camera: pinned by id, otherwise the active one by `t`, otherwise the default
/// “50 mm” (identity for Pan3d with defaults). No Pan3d in the chain — no
/// camera either: `None` means “Pan3d is skipped”, as it was before R.44.
///
/// Pub, from R.54 (item 429), is called FROM `layer_src`: the resolution rule must
/// stay one for the whole program. The second consumer is the picker thumbnails
/// (kt-app): the strip shows the clip's chain with the candidate at the tail, and
/// if it assembled the camera itself, the `Pan 3D` variant in the picker would look
/// different from what it does after a click. `out_w`/`project_w` give `world_scale` —
/// the camera's world is frozen by the format in the project's world pixels (R.29),
/// so the target scale goes into it, not into the camera itself.
pub fn resolve_cam3d(
    fx: &[kt_model::FxInstance],
    cameras: &kt_model::shared::Events<kt_model::CameraEvent>,
    t: Tick,
    out_w: u32,
    project_w: u32,
) -> Option<Cam3d> {
    resolve_cam3d_in(fx, cameras, None, t, out_w, project_w)
}

/// [`resolve_cam3d`] with the cameras' curves compiled (`rows` parallel to `cameras`): the frame's
/// path reads them by row (frame-work-by-edit, row 169), the same bits.
fn resolve_cam3d_in(
    fx: &[kt_model::FxInstance],
    cameras: &kt_model::shared::Events<kt_model::CameraEvent>,
    rows: Option<&[kt_model::RowCurves]>,
    t: Tick,
    out_w: u32,
    project_w: u32,
) -> Option<Cam3d> {
    // the first slot with a camera row decides (R.29), whatever its kind (D11.4)
    fx.iter()
        .find(|f| f.uses_camera())
        .map(kt_model::FxInstance::pinned_camera)
        .map(|pinned| {
            let ev = pinned
                .and_then(|id| cameras.iter().find(|c| c.id == id))
                .or_else(|| kt_model::active_camera_in(cameras, t));
            let row = |e: &kt_model::CameraEvent| {
                let i = cameras.iter().position(|c| std::ptr::eq(c, e))?;
                rows?.get(i)
            };
            let cam = ev
                .map(|e| match row(e) {
                    Some(r) => e.params_at_rows(r, t),
                    None => e.params_at(t),
                })
                .unwrap_or_default();
            Cam3d { cam, world_scale: out_w as f64 / project_w.max(1) as f64 }
        })
}

/// Layer source: pts, the pre-FX frame (read ALWAYS — a recency bump, so that
/// the coverage bars and prefetch do not “cool down” under a live post-FX cache),
/// the chain and the clip's progress.
fn layer_src<'a>(
    clip: &'a VideoClip,
    ctx: &PlanCtx<'a>,
    cache: &BurstCache,
    quality: Quality,
    t: Tick,
) -> LayerSrc<'a> {
    // For a REEL, `src_pts` is the continuous inner tick; for a leaf it is the frame pts
    // (R.56, item 448). Both branches below read exactly what
    // `layers_at_into` ordered with the same function.
    let (src_pts, pair) = clip_frame_keys(clip, t, ctx.grid, ctx.blend_footage);
    // Curves are sampled at the LINEAR material position — the same one that
    // the UI axis draws and that audio uses for its timing (R.37: “WITHOUT accounting for
    // slowing or speeding up”). Before R.39 this held `src_pts` — the WARP-
    // dependent frame position — and on a slowed clip the picture animated
    // to its own schedule, while the sound and UI followed their own.
    //
    // These are different questions, and they must not be confused: “which frame to show” —
    // the warp map (`clip_frame_keys`); “where we are on the animation axis” — the ruler.
    let mat = kt_model::clip_material_at(
        clip.source_in,
        clip.start,
        clip.end - clip.start,
        clip.reversed,
        ctx.grid.frame_step(),
        t,
    );
    let cache_idx = video_cache_idx(src_pts);
    // The address of a REEL must carry `NEST_TAG` (R.55, C4). Without it, it numerically
    // coincides with the address of a FILE with the same id — exactly what `validate`
    // forbids, so that a file and a sequence do not share the cache. Until now only
    // the difference in `key_hash` saved it; the frame-blending branch would read, at
    // this address, a frame of a FOREIGN FILE.
    let source = match clip.nest {
        Some((seq, _)) => nest_source_id(seq),
        None => SourceId(clip.media.0),
    };
    // R.46 (item 318): the layer reads a frame of ITS OWN decode quality — the same
    // one the prefetch ordered via layers_at. For a REEL this is the step of the
    // SUB-PLAN (one per reel), while the instance's chain input is computed
    // separately (R.58, item 459) — see `clip_chain_scale`.
    let stage = clip_decode_scale(clip, quality);
    let src_scale = clip_chain_scale(clip, quality);
    let dq = clip_decode_quality(clip, quality);
    // The frame is taken TOGETHER with the content serial number (R.53, item 409):
    // the address `(source, cache_idx, size)` of a new generator frame is the same
    // as that of the old one, and without the number the GPU would return the old texture.
    // A STREAM stage (datamosh-codec-path, D1/D4) replaces the source: its kernel decodes the
    // event's stream HERE, in the plan's common code, and both executors receive those bytes. The
    // frame at the ordinary decode quality is not read — it is not ordered either (D5).
    let streamed = match (&clip.stream, clip.nest) {
        (Some(st), None) => Some(
            ctx.probe
                .then(|| stream::key_only(clip, st, ctx.grid, quality, dq, (t, src_pts), cache))
                .flatten()
                .map(|(f, key)| (f, key, None, Vec::new()))
                .unwrap_or_else(|| {
                    let wanted = stream::wanted(&clip.fx_in, st);
                    stream::run(clip, st, ctx.grid, cache, ctx.stream_memo, ctx.stream_view, ctx.stream_pacing, quality, dq, t, src_pts, wanted)
                }),
        ),
        _ => None,
    };
    // the frame, its serial and what names it whether or not it is there, in ONE look
    // (durable-moment-key D2): the identity is the cache's, never the renderer's — while a retune waits
    // on the worker the cache answers the old frames under their old name
    let drawn = clip.src_rev != 0;
    let (frame, content, leaf) = if clip.nest.is_some() {
        (None, 0, Leaf::default()) // the subtree's input is assembled below
    } else if let Some((f, key, _, _)) = &streamed {
        let durable = clip.stream.as_deref().is_some_and(|st| stream::durable(clip, st, cache));
        (f.clone(), *key, Leaf { key: *key, durable, drawn, stream: true })
    } else {
        let (got, ident) = cache.get_video_leaf(source, Some(dq), cache_idx);
        let leaf = Leaf::frame(ident, dq.width, dq.height, drawn, dq.deep);
        match got {
            Some((f, serial)) => (Some(f), serial, leaf),
            None => (None, 0, leaf),
        }
    };
    // BLENDING (R.37 C5) is done HERE, in the plan's common code: the executor
    // receives an already blended pre-FX frame, and the same
    // arithmetic does not have to be kept in WGSL as well
    // (invariant No. 7). The kernel is the ready `dissolve_into`: byte-frozen.
    // FRAME BLENDING ON THE NESTING ITSELF is not done (R.56, item 448): two
    // sub-composites per frame cost double and add nothing —
    // the reel's inner time is already continuous. The mode travels
    // DOWN, to the leaves, and `clip_frame_keys` already hands out the pair there.
    debug_assert!(
        pair.is_none() || clip.nest.is_none(),
        "a nest never gets a frame pair: the leaf does the blending"
    );
    let (frame, blend) = match pair {
        None => (frame, None),
        // a stream stage reads its own stream; frame blending does not apply to it
        Some(_) if streamed.is_some() => (frame, None),
        Some((pts, k)) => {
            let idx = video_cache_idx(pts);
            let (nb, nb_ident) = cache.get_video_leaf(source, Some(dq), idx);
            let nb_leaf = Leaf::frame(nb_ident, dq.width, dq.height, drawn, dq.deep);
            let (nb, nb_content) = match nb {
                Some((f, serial)) => (Some(f), serial),
                None => (None, 0),
            };
            // a pair lacking a side has no picture: the other side at full weight would be a stand-in
            // the chain runs over, reported complete (catch-up-shows-loading D5); the frame waits
            let both = frame.is_some() && nb.is_some();
            (
                blend_frames(frame, nb, k).filter(|_| both),
                Some(crate::video_plan::LayerBlend { cache_idx: idx, k, content: nb_content, leaf: nb_leaf }),
            )
        }
    };
    let span = (clip.end.0 - clip.start.0).max(1);
    let u = (t.0 - clip.start.0) as f64 / span as f64;
    // automation (R.30): curves are resolved HERE, once per frame —
    // the executor receives already computed parameters (the chain is cloned
    // only with live curves)
    // one resolved chain per (layer, moment), shared by every plan of that moment (frame-work-by-edit,
    // row 168): the probe, the composite, a retry and the loop fill do not each copy the chain
    let mut fx: crate::video_plan::LayerChain<'_> = match &clip.auto_plan {
        Some(plan) => crate::video_plan::LayerChain::Shared(clip.chain_memo.get(mat, || {
            kt_time::cost::add(kt_time::cost::Cost::ChainClone, 1);
            let mut owned = clip.fx.clone();
            plan.apply(&mut owned, mat);
            Arc::from(owned)
        })),
        // zero cost: a clip without curves BORROWS its chain
        None => crate::video_plan::LayerChain::Borrowed(&clip.fx[..]),
    };
    // the slots in front of a stream stage ran on its input (stream-input-order): not again after it
    if streamed.is_some()
        && let Some(st) = clip.stream.as_deref()
        && !st.front.is_empty()
    {
        stream::after_chain(fx.to_mut(), &st.front);
    }
    let cam3d = resolve_cam3d_in(&clip.fx, ctx.cameras, Some(ctx.cam_rows), t, quality.width, ctx.project_size.0);
    // The layer's INPUT. For a nesting this is not a frame from the cache, but a SUB-COMPOSITE: the
    // reel's plan, assembled on the instance's INNER time. The inner time is
    // CONTINUOUS (`clip_inner_tick`, R.56 item 448): reverse and transition handles
    // are the same as for a file, but there is no floor — a reel has no frames to
    // snap to, yet it has titles and automation, for which a floor shows up as
    // stepping in two-frame jumps.
    let input = match clip.nest.and_then(|k| ctx.nests.get(&k).map(|r| (k.0, r))) {
        // the nest's construction is ONE place (`nest_plan`): the follow pass asks it too (wand-follow D9.1)
        Some((id, sub)) => crate::video_plan::LayerInput::Nest(Box::new(crate::video_plan::NestSrc {
            seq: id,
            content_hash: clip.content,
            inner_t: src_pts,
            blend: nest_blend(clip, ctx.blend_footage),
            nest_scale: stage,
            // The sub-plan is assembled at S×Quality (R.50, B5): the chain on the
            // nesting zooms the ASSEMBLED picture, and without headroom it would be
            // soft. The children compute their own step already against the ENLARGED
            // Quality — the conjugation of the item 317 rule one level up.
            plan: nest_plan(sub, clip, ctx, cache, src_pts, clip_decode_quality(clip, quality)),
        })),
        None => {
            let base = match streamed.as_ref().and_then(|s| s.2.clone()) {
                Some(h) => crate::video_plan::LayerInput::Held(h),
                None => crate::video_plan::LayerInput::Frame(frame),
            };
            // the stage's extra outputs a wire reads ride beside its picture (fx-graph-outputs D14)
            match streamed.as_ref().map(|s| s.3.clone()).filter(|e| !e.is_empty()) {
                Some(extra) => crate::video_plan::LayerInput::Outputs(Box::new(base), Arc::new(extra)),
                None => base,
            }
        }
    };
    // a wand reads the event's decoded picture as the plan holds it, shared (magic-wand-mask D3): named by the leaf
    // (the file's identity at this decode size), a blended frame by both leaves and the weight; a sub-composite's
    // picture is the executor's to read. A stream stage's picture is not the source: its event's own frame is read
    // (ordered with the moment by `leaf_keys`), and until it is there the moment has no picture
    let mut masks = clip.masks.as_ref().map(|m| m.ops(mat, ctx.project_size.1.max(1) as f64)).unwrap_or_default();
    let wand = masks.iter().any(|o| o.masks.iter().any(|m| m.shape.is_wand()));
    let source_frame = match (wand, &streamed) {
        (true, Some(_)) => {
            let (got, ident) = cache.get_video_leaf(source, Some(dq), cache_idx);
            Some(got.map(|(f, serial)| {
                let l = Leaf::frame(ident, dq.width, dq.height, drawn, dq.deep);
                (f, if l.key != 0 { l.key } else { serial })
            }))
        }
        _ => None,
    };
    let input = match (&source_frame, input) {
        (Some(None), _) => crate::video_plan::LayerInput::Frame(None),
        (_, i) => i,
    };
    if let Some(Some((f, id))) = &source_frame {
        let pic = kt_fx::wand::WandPicture::new(f.width, f.height, Arc::new(FrameBytes(f.clone())), *id);
        for o in masks.iter_mut().filter(|o| o.masks.iter().any(|m| m.shape.is_wand())) {
            o.pixels = Some(pic.clone());
        }
    } else if wand
        && source_frame.is_none()
        && let Some(f) = input.frame()
    {
        let mut id = if leaf.key != 0 { leaf.key } else { content };
        if let Some(b) = &blend {
            id = kt_plugin_api::stream::mix(id, kt_plugin_api::stream::mix(if b.leaf.key != 0 { b.leaf.key } else { b.content }, b.k as u64));
        }
        let pic = kt_fx::wand::WandPicture::new(f.width, f.height, Arc::new(FrameBytes(f.clone())), id);
        for o in masks.iter_mut().filter(|o| o.masks.iter().any(|m| m.shape.is_wand())) {
            o.pixels = Some(pic.clone());
        }
    }
    // the followed seeds take their positions from their paths (wand-follow D2, D3); a path not known yet makes the frame
    // incomplete, as a frame not decoded does (no-partial-picture). Asked with the frame's OWN tick of the owner's time (`src_pts`):
    // under a time-stretch effect the frame is the source's at the mapped tick (wand-follow D9.3)
    let input = match ctx.wand_paths.filter(|p| p.is_active()) {
        Some(paths) if follow_seeds(clip, &mut masks, ctx, cache, source, src_pts.0, paths) == Followed::Unknown => {
            crate::video_plan::LayerInput::Frame(None)
        }
        _ => input,
    };
    LayerSrc {
        source,
        cache_idx,
        content,
        leaf,
        src_scale,
        input,
        fx,
        fx_in: &clip.fx_in,
        reads: clip.reads.iter().map(|(slot, r)| (*slot, layer_src(r, ctx, cache, quality, t))).collect(),
        // the decoded stream's key joins the post-FX memo's: the same chain over another mosh is
        // another picture (the stream reads frames of OTHER events, which `fx_hash` does not see)
        fx_hash: match &streamed {
            Some((_, key, _, _)) => kt_plugin_api::stream::mix(clip.fx_hash, *key),
            None => clip.fx_hash,
        },
        event: clip.fx_hash,
        u,
        cam3d,
        blend,
        blend_mode: kt_model::BlendMode::Normal,
        lead: clip.lead,
        masks,
    }
}

/// The sub-plan of a reel's instance — the nest's construction in ONE place (wand-follow D9.1): `layer_src` assembles it into the root plan,
/// and the follow pass asks it ([`VideoRenderer::nest_plan_at`]) for the picture it lays an instance's path on. The same clips, inner time and
/// overrides; at `quality`, which is S× the caller's (R.50, B5).
fn nest_plan<'a>(
    sub: &'a VideoRenderer,
    clip: &'a VideoClip,
    outer: &PlanCtx<'a>,
    cache: &BurstCache,
    inner: Tick,
    quality: Quality,
) -> FramePlan<'a> {
    let blend = nest_blend(clip, outer.blend_footage);
    let sub_ctx = PlanCtx {
        grid: &sub.grid,
        cameras: &sub.cameras,
        cam_rows: &sub.cam_rows,
        project_size: sub.project_size,
        nests: &sub.nests,
        stages: &sub.stages,
        stream_memo: outer.stream_memo,
        stream_view: false,
        stream_pacing: outer.stream_pacing,
        probe: outer.probe,
        blend_footage: blend,
        // a composition's own events are events: their following seeds read the store, as on the root (wand-follow D9.1)
        wand_paths: outer.wand_paths,
        // the sub-plan's FORM is the reel renderer's own (hdr-sources-to-sdr D8)
        deep: sub.deep,
    };
    build_plan(&sub.clips, &sub.index, &sub_ctx, cache, inner, quality)
}

/// What following did to a layer's wand seeds.
#[derive(PartialEq, Eq)]
enum Followed {
    /// No following seed, or every one took its path's position.
    Known,
    /// A following seed's path is not known yet.
    Unknown,
}

/// The material an event's paths are laid over, `lo..hi` (`hi` exclusive), its ends on the frame grid of `step`.
fn material_span(clip: &VideoClip, step: i64) -> (i64, i64) {
    let step = step.max(1);
    match &clip.warp {
        // an event under a time-stretch effect: its window is the warp's span, not the linear range — its frames are the source's at the
        // mapped ticks (wand-follow D9.3)
        Some(w) => crate::wand_paths::warped_range(clip.source_in, w.span(), clip.reversed, w.blend(), step),
        None => crate::wand_paths::material_range(clip.source_in, clip.start, clip.end - clip.start, clip.reversed, step),
    }
}

/// Put each following seed of the layer's wands at its path's position at `at`, the frame's own tick of the owner's time (wand-follow D2, D3).
/// The original masks carry the keys (`MasksPlan::at` drops them): the ops are the slots' lists in order, then the picture's.
///
/// What names the paths (wand-follow D9.2, D9.3): a file's — its identity and native size from the cache — over the event's window on the
/// project grid; a composition instance's — what the pass published into the store for the content its instances share — over the
/// instance's linear window on the reel's own grid. A source with no identity, an instance the pass found unfollowed: its seeds stand at
/// their keys. An instance the pass has not looked at yet: `Unknown` while one of its seeds follows (the path may be coming).
#[allow(clippy::too_many_arguments)]
fn follow_seeds(
    clip: &VideoClip,
    ops: &mut [kt_fx::mask::MaskOp],
    ctx: &PlanCtx<'_>,
    cache: &BurstCache,
    source: SourceId,
    at: i64,
    paths: &crate::wand_paths::WandPaths,
) -> Followed {
    use crate::wand_paths::{WandFacts, half_spans, path_key, path_key_core, refs, seed_at, seed_at_preview};
    let Some(plan) = clip.masks.as_deref() else { return Followed::Known };
    if !plan.has_wand() {
        return Followed::Known;
    }
    let originals: Vec<&Vec<kt_model::Mask>> = plan.slots.iter().map(|s| &s.1).chain(plan.picture.iter().map(|p| &p.1)).collect();
    let follows = |orig: &Vec<kt_model::Mask>| {
        orig.iter().any(|o| {
            let kt_model::MaskShape::Wand { seeds: keyed, .. } = &o.shape else { return false };
            keyed.iter().any(|k| refs(o, k).is_some())
        })
    };
    let (ident, analysis, step, lo, hi) = match clip.nest.and_then(|k| ctx.nests.get(&k)) {
        Some(_) => {
            // the reel's own grid (R.62), else the project's: the tick `clip_frame_keys` hands the sub-plan is on it
            let step = clip.nest_fps.filter(|f| *f > 0).map_or(ctx.grid.frame_step(), |f| kt_time::TICK_HZ / f as i64);
            match paths.instance(clip.content) {
                Some(crate::wand_paths::Instance::Followed { ident, analysis }) => {
                    let (lo, hi) = crate::wand_paths::material_range(clip.source_in, clip.start, clip.end - clip.start, clip.reversed, step);
                    (ident, analysis, step, lo, hi)
                }
                Some(crate::wand_paths::Instance::Unfollowed) => return Followed::Known,
                None => {
                    return if ops.iter().zip(originals.iter().copied()).any(|(_, o)| follows(o)) { Followed::Unknown } else { Followed::Known };
                }
            }
        }
        None => {
            let (Some(native), Some(Some(ident))) = (clip.native, cache.idents(&[source]).into_iter().next()) else {
                return Followed::Known;
            };
            let step = ctx.grid.frame_step();
            let (lo, hi) = material_span(clip, step);
            (ident.key, kt_fx::wand::analysis_size(native.0, native.1), step, lo, hi)
        }
    };
    let mut unknown = false;
    for (op, orig) in ops.iter_mut().zip(originals.iter().copied()) {
        if !op.masks.iter().any(|m| m.shape.is_wand()) {
            continue;
        }
        let list = Arc::make_mut(&mut op.masks);
        // the follow's per-seed fact, keyed by the mask (wand-rework D1): the region of a seed whose step found no
        // pixel of its class takes nothing at this frame; the answer is in hand at the very read of the sample
        let mut table: Vec<(kt_model::MaskId, Vec<(u32, bool)>)> = Vec::new();
        for (m, o) in list.iter_mut().zip(orig.iter()) {
            let Some(facts) = WandFacts::of(&o.shape) else { continue };
            let (kt_model::MaskShape::Wand { seeds, .. }, kt_model::MaskShape::Wand { seeds: keyed, .. }) = (&mut m.shape, &o.shape) else {
                continue;
            };
            let mut fact: Vec<(u32, bool)> = Vec::new();
            for s in seeds.iter_mut() {
                let Some(k) = keyed.iter().find(|k| k.id == s.id) else { continue };
                // a key stands on the animation ruler (R.33, as every automation key); its frame is the frame the plan shows there
                let Some(r): Option<Vec<(i64, f64, f64)>> = refs(o, k).map(|r| r.into_iter().map(|(t, x, y)| (own_tick(clip, t, ctx.grid), x, y)).collect()) else { continue };
                let spans = half_spans(k.id, &r, lo, hi, step);
                // a mask gesture of the wand is open (wand-rework D4): the preview's positions come from the held
                // path of the same reference (the key differing only in the facts), the region carrying the dragged
                // tolerance; the export and every non-gesture read take the exact key only
                let ans = match seed_at(&spans, at, step, paths, |sp| path_key(ident, analysis, sp, facts, step)) {
                    Some(None) if paths.is_gesture() => {
                        seed_at_preview(&spans, at, step, paths, |sp| path_key_core(ident, analysis, sp, step))
                    }
                    a => a,
                };
                match ans {
                    Some(Some(at)) => {
                        (s.x, s.y) = (at.x, at.y);
                        fact.push((s.id, at.found));
                    }
                    Some(None) => unknown = true,
                    None => {}
                }
            }
            if !fact.is_empty() {
                table.push((m.id, fact));
            }
        }
        if !table.is_empty() {
            op.wand_found = Some(std::sync::Arc::new(table));
        }
    }
    if unknown { Followed::Unknown } else { Followed::Known }
}

/// The frame of the event's OWN time that stands at the animation ruler's tick `ruler` (wand-follow D9.3): where that tick is on the
/// timeline (`clip_timeline_at`, the linear inverse), the frame the plan shows there — `clip_frame_keys`'s first, the one function that
/// picks the picture.
fn own_tick(clip: &VideoClip, ruler: i64, grid: &FpsGrid) -> i64 {
    let t = kt_model::clip_timeline_at(clip.source_in, clip.start, clip.end - clip.start, clip.reversed, grid.frame_step(), Tick(ruler));
    clip_frame_keys(clip, t, grid, false).0 .0
}

/// A decoded frame's bytes as a wand reads them, shared with the plan (no copy).
struct FrameBytes(Arc<VideoFrame>);

impl kt_fx::wand::WandBytes for FrameBytes {
    fn rgba(&self) -> &[u8] {
        &self.0.rgba
    }
}

/// TRACK NESTING LAYER (R.62, change B): the composite of its events by the same
/// code as for a reel, then the track chain, then alpha × level and
/// blending down with the chosen mode.
///
/// The raster and time are PARENTAL (a track has neither settings of its own nor
/// its own zero), the scale step is the maximum over its events: the sub-plan is assembled
/// at the same Quality in which a flat layer would be assembled.
fn track_stage_layer<'a>(
    st: &'a VideoTrackStage,
    clips: &'a [VideoClip],
    ctx: &PlanCtx<'a>,
    cache: &BurstCache,
    t: Tick,
    quality: Quality,
) -> PlanLayer<'a> {
    // the sub-plan of ITS OWN events: inside — transitions, overlaps, fades and
    // event levels, exactly as for a reel
    let sub_ctx = PlanCtx {
        grid: ctx.grid,
        cameras: ctx.cameras,
        cam_rows: ctx.cam_rows,
        project_size: ctx.project_size,
        nests: ctx.nests,
        blend_footage: ctx.blend_footage,
        // the stage does NOT assemble itself
        stages: &[],
        stream_memo: ctx.stream_memo,
        stream_view: ctx.stream_view,
        stream_pacing: ctx.stream_pacing,
        probe: ctx.probe,
        wand_paths: ctx.wand_paths,
        // a track stage composes in its parent's form (hdr-sources-to-sdr D8)
        deep: ctx.deep,
    };
    let plan = build_plan(clips, &st.index, &sub_ctx, cache, t, quality);
    // revision of the sub-composite: the track's properties plus the contents of its events,
    // hashed once per build
    let revision = st.revision;
    let src = LayerSrc {
        source: nest_source_id(kt_model::track_source_media(st.id)),
        cache_idx: t.0,
        content: revision,
        leaf: Default::default(),
        src_scale: 1,
        input: crate::video_plan::LayerInput::Nest(Box::new(crate::video_plan::NestSrc {
            seq: kt_model::track_source_media(st.id),
            content_hash: revision,
            inner_t: t,
            blend: ctx.blend_footage,
            nest_scale: 1,
            plan,
        })),
        fx: crate::video_plan::LayerChain::Borrowed(&st.fx),
        fx_hash: st.content,
        event: st.content,
        u: 0.0,
        cam3d: None,
        blend: None,
        blend_mode: st.blend,
        lead: None,
        // the track's masks cut its composite after the track's chain, in canvas space
        masks: if st.masks.is_empty() {
            Vec::new()
        } else {
            vec![kt_fx::mask::MaskOp {
                wand_found: None, // set by follow_seeds where a following seed's fact is at hand
                at: st.fx.len(),
                kind: kt_fx::mask::MaskOpKind::Alpha,
                masks: st.mask_list.clone(),
                follow_lead: false,
                project_h: ctx.project_size.1.max(1) as f64,
                pixels: None,
            }]
        },
        fx_in: &st.fx_in,
        reads: Vec::new(),
    };
    // track level — the composite alpha; mode — a separate axis
    let alpha_k = ((st.opacity.clamp(0.0, 1.0) * 4096.0).round() as u32).min(4096);
    PlanLayer::One { src, alpha_k, scale_alpha: alpha_k < 4096, fade: None }
}

/// Building the frame plan: which layers, in which roles and with which weights.
/// A pair of clips in a transition window is blended by a linear dissolve into ONE layer
/// (item 137); a fade at an edge/Gap (R.25) is a solo layer fading into transparency.
fn build_plan<'a>(
    clips: &'a [VideoClip],
    ix: &LayerIndex,
    ctx: &PlanCtx<'a>,
    cache: &BurstCache,
    t: Tick,
    quality: Quality,
) -> FramePlan<'a> {
    // ONE precision per plan (hdr-sources-to-sdr D8): the ctx's form applies to the whole
    // request, so every derived decode size and every leaf asks the same form. A default
    // (8-bit) plan keeps today's Quality values bit for bit.
    let quality = quality.with_deep(ctx.deep);
    let mut layers = Vec::new();
    // TRACK STAGES (R.62): a track with a stage yields ONE layer at the position of
    // its first row — its events do not go into flat layers.
    let mut staged_done: Vec<u32> = Vec::new();
    // the events active at `t`, in the list's order (frame-work-by-edit: a frame costs its events)
    for &i in ix.at(t) {
        let i = i as usize;
        let clip = &clips[i];
        debug_assert!(clip.active_at(t));
        // a muted track does not go into the composite; its ORDER nevertheless
        // remains (`layers_at_into`/`wanted_frames` do not check the flag)
        if clip.silent {
            continue;
        }
        if let Some(st) = ctx.stages.iter().find(|s| s.lane == clip.lane) {
            if staged_done.contains(&st.lane) {
                continue;
            }
            staged_done.push(st.lane);
            // track events lie consecutively: the list is sorted by (Reverse(lane), start)
            layers.push(track_stage_layer(st, &clips[st.events.clone()], ctx, cache, t, quality));
            continue;
        }
        // fade at an edge/Gap: there is no pair in the model, the layer always goes through
        // alpha scaling (scale_alpha)
        if let Some((w, incoming, mix, inv)) = solo_fade(clip, t) {
            // crossfade — the previous path (the weight goes straight into alpha; bytes the same);
            // any other kind gives the shape via the kernel, and the level stays the
            // event's level
            let (alpha_k, fade) = if mix.is_crossfade() {
                (w * clip.opacity_k / 4096, None)
            } else {
                // inversion of the solo fade: flip the role BEFORE computing k — its expression
                // itself gives the complement (item 398)
                let incoming = incoming != inv;
                let k = if incoming { w } else { 4096 - w };
                (clip.opacity_k, Some(crate::video_plan::SoloFade { k, mix, incoming }))
            };
            layers.push(PlanLayer::One {
                src: layer_src(clip, ctx, cache, quality, t),
                alpha_k,
                scale_alpha: true,
                fade,
            });
            continue;
        }
        // the outgoing half of the pair is drawn in the incoming layer
        if let Some(win) = clip.fade_out
            && t.0 >= win.0.0
            && t.0 < win.1.0
            && ix.paired_out[i]
        {
            continue;
        }
        if let Some(win) = clip.fade_in
            && t.0 >= win.0.0
            && t.0 < win.1.0
            && let Some(pi) = ix.pair_in[i]
        {
            let pi = pi as usize;
            let outgoing = &clips[pi];
            debug_assert_ne!(pi, i);
            let mut k = (((t.0 - win.0.0) * 4096) / (win.1.0 - win.0.0)).clamp(0, 4096) as u32;
            // the kind is resolved by the position INSIDE the window: its parameters
            // may have curves (R.34 K4)
            let ta = clip.fade_in_trans.as_ref();
            let mix = ta.map(|a| a.mix_at(t)).unwrap_or_default();
            // the neighbours' levels are blended with the same weight as the picture;
            // the expression is symmetric to (swap, 1−k) — inversion does not touch it
            let op = (outgoing.opacity_k * (4096 - k) + clip.opacity_k * k) / 4096;
            let mut a = layer_src(outgoing, ctx, cache, quality, t);
            let mut b = layer_src(clip, ctx, cache, quality, t);
            apply_invert(&mut a, &mut b, &mut k, &mix, ta.is_some_and(|a| a.invert));
            layers.push(PlanLayer::Dissolve { a, b, k, alpha_k: op, mix });
            continue;
        }
        layers.push(PlanLayer::One {
            src: layer_src(clip, ctx, cache, quality, t),
            alpha_k: clip.opacity_k,
            scale_alpha: clip.opacity_k < 4096,
            fade: None,
        });
    }
    FramePlan { t, out_w: quality.width, out_h: quality.height, layers, deep: ctx.deep }
}


/// The SOURCE address of an event (R.59, stage 2) — the ONLY rule.
///
/// A generator's values live on the event, so its source is also its own for each
/// event: the address is taken from ITS id. For all others — the media address,
/// as before. The order shape `(address, tick, quality)` has not changed, so
/// “order == read”, the coverage bars, prefetch, export chunks and
/// reel coverage work without edits (invariant 4).
///
/// EVERYONE must ask this: the plan, prefetch, export, kt-cli and the bars.
/// If two of them diverge — a permanent cache miss on the address, exactly the class
/// of defects that invariant 4 is against.
pub fn clip_source_addr(c: &kt_model::ClipEvent) -> MediaId {
    match c.r#gen {
        Some(_) => gen_source_addr(c.id),
        None => c.media,
    }
}

/// Source address of the generator per event.
pub fn gen_source_addr(id: kt_model::ClipId) -> MediaId {
    MediaId(kt_model::GEN_TAG | id.0)
}

/// SALT of the source address inside a reel (R.59, stage 3).
///
/// Zero — exactly when no handle of the set is able to reach
/// a source (`overrides_touch_sources`), and then the addresses remain
/// byte-for-byte as before: the root, a reel without publishing and an instance without
/// overrides pay nothing.
pub fn gen_salt(published: &[kt_model::PublishedParam], ov: &[kt_model::Override]) -> u64 {
    if !kt_model::overrides_touch_sources(published, ov) {
        return 0;
    }
    // The Debug representation is deterministic (f64 is printed
    // shortest-roundtrip), and a new override field gets into the salt
    // by itself — the same trick as for `content_hash`.
    xxhash_rust::xxh3::xxh3_64(format!("{ov:?}").as_bytes()) | 1
}

/// The generator source address INSIDE an instance with overrides.
///
/// Before R.59 the address uniquely determined the values: one event — one set of values.
/// An override removes this premise (one event inside a reel plays in two releases
/// with a different title), and the address must bring it back:
/// otherwise the order and the read would converge on one address — invariant 4 formally
/// holds — and the frame would come in as someone else's, and the “second release” would silently show the first.
///
/// There are no free bits in the address (clip < piece < generator < reel), and
/// the address is salted with a HASH. This is legitimate for exactly the same reason
/// `content_hash` is: 62 bits, a pure function, and `gen_sources` computes it
/// with the SAME code — the order and the read ask for the same thing.
pub fn gen_source_addr_in(id: kt_model::ClipId, salt: u64) -> MediaId {
    if salt == 0 {
        return gen_source_addr(id);
    }
    let h = xxhash_rust::xxh3::xxh3_64(
        &[id.0.to_le_bytes().as_slice(), salt.to_le_bytes().as_slice()].concat(),
    );
    MediaId(kt_model::GEN_TAG | (h & (kt_model::GEN_TAG - 1)))
}

/// `clip_source_addr` inside a reel instance: for a generator — the salted
/// address; for all others — the media address, as before.
pub fn clip_source_addr_in(c: &kt_model::ClipEvent, salt: u64) -> MediaId {
    match c.r#gen {
        Some(_) => gen_source_addr_in(c.id, salt),
        None => c.media,
    }
}

/// All generators of the DOCUMENT: the root and each reel, through the same door of
/// clip issue as the render (`effective_reel` — morphers already
/// applied). The player, export and kt-cli bring up sources exactly by
/// this list: there must be no second enumeration, otherwise export would
/// render something other than what the preview showed.
pub fn gen_sources(project: &Project) -> Vec<(MediaId, kt_model::GenState)> {
    kt_model::with_sequence_index(project, || revisions_scope(|| gen_sources_in(project)))
}

fn gen_sources_in(project: &Project) -> Vec<(MediaId, kt_model::GenState)> {
    let mut out: Vec<(MediaId, kt_model::GenState)> = Vec::new();
    let mut have: std::collections::HashSet<MediaId> = std::collections::HashSet::new();
    let mut push = |addr: MediaId, st: kt_model::GenState| {
        if have.insert(addr) {
            out.push((addr, st));
        }
    };
    // 1) EVERY reel with its own template content — as it was before R.59.
    //    A reel that was placed nowhere is also visible: the bin shows it and
    //    the preview service counts it, and its sources must not be lost.
    // what a listening kind hears is a fact of its reel's clips (gen-audio-reactive)
    let path = |id: MediaId| project.file(id).map(|m| m.path.as_str());
    let state = |c: &kt_model::ClipEvent,
                 k: &kt_model::GeneratorKind,
                 clips: &kt_model::shared::Events<kt_model::ClipEvent>,
                 seq: Option<MediaId>| {
        let mut st = kt_model::GenState::of(k.clone(), c.gen_auto.clone());
        if k.listens() {
            st.feed = crate::listen::feed_for(clips, crate::listen::reel_tracks(project, seq), c, &path);
        }
        st
    };
    for seq in std::iter::once(None).chain(project.sequences.iter().map(|s| Some(s.id))) {
        let reel = crate::incremental::resolve(project, seq, &[]);
        for c in reel.clips.iter() {
            if let Some(k) = &c.r#gen {
                push(gen_source_addr(c.id), state(c, k, &reel.clips, seq));
            }
        }
    }
    // 2) A WALK OF THE INSTANCE TREE (R.59, stage 3): an instance with
    //    overrides has its own values, and hence its own address. The list
    //    is built by the SAME code as the addresses in the plan (`build_reel`);
    //    if they diverged, the prefetch would warm an address that does not exist.
    let mut seen: std::collections::HashSet<(MediaId, u64)> = std::collections::HashSet::new();
    let mut stack: Vec<(Option<MediaId>, Vec<kt_model::Override>, usize)> =
        vec![(None, Vec::new(), 0)];
    while let Some((seq, ov, depth)) = stack.pop() {
        let published: &[kt_model::PublishedParam] = match seq {
            None => &project.published,
            Some(id) => match project.sequence(id) {
                Some(s) => &s.published,
                None => continue,
            },
        };
        let salt = gen_salt(published, &ov);
        let reel = crate::incremental::resolve(project, seq, &ov);
        for c in reel.clips.iter() {
            if let Some(k) = &c.r#gen {
                push(gen_source_addr_in(c.id, salt), state(c, k, &reel.clips, seq));
            }
            if project.sequence(c.media).is_some()
                && depth < kt_model::MAX_NEST_DEPTH
                && seen.insert((c.media, instance_content(project, c.media, &c.overrides)))
            {
                stack.push((Some(c.media), c.overrides.clone(), depth + 1));
            }
        }
    }
    out
}

/// The REEL that CONTAINS the event, and all its ancestors — by this list the
/// memoization of sub-composites goes stale when the source is retuned
/// (R.59, stage 2).
///
/// A hidden defect closed here: an edit of a title INSIDE a reel goes through the retune strip,
/// the project does not change at that point, and the sub-composite memo key —
/// the reel's `content_hash` — is computed from the MODEL. So it
/// does not move, and the reel keeps returning the picture with the old text
/// until the first edit of the plan. Guard — t663.
///
/// The root is not on the list: it has no memo, its composite is assembled
/// every frame.
pub fn reel_chain_of_clip(project: &Project, id: kt_model::ClipId) -> Vec<MediaId> {
    let origin = kt_model::slice_origin(id).unwrap_or(id);
    let Some(home) =
        project.sequences.iter().find(|s| s.clips.iter().any(|c| c.id == origin)).map(|s| s.id)
    else {
        return Vec::new();
    };
    let mut chain = vec![home];
    let mut i = 0;
    while i < chain.len() {
        let cur = chain[i];
        i += 1;
        for s in &project.sequences {
            if !chain.contains(&s.id) && s.clips.iter().any(|c| c.media == cur) {
                chain.push(s.id);
            }
        }
    }
    chain
}

/// Whether a stream stage (datamosh-codec-path) can run anywhere in `project`: a video event's
/// active chain or a morpher layer's patch in any reel holds a stream slot. The answer a renderer's
/// `has_stream_stages` gives, or more (a reel placed nowhere, a slot whose plugin is missing), from
/// one walk of the slots with nothing resolved (frame-work-by-edit, found-defects 191).
pub fn project_may_stream(project: &Project) -> bool {
    let events = project.clips.iter().chain(project.sequences.iter().flat_map(|s| s.clips.iter()));
    let morphers = project.morphers.iter().chain(project.sequences.iter().flat_map(|s| s.morphers.iter()));
    events.filter(|c| c.kind == ClipKind::Video).any(|c| c.fx.iter().any(|f| f.is_stream()))
        || morphers.into_iter().any(|m| m.patch.video_fx.iter().any(|f| f.is_stream()))
}

/// The reel's address in the cache. The high bit of `MediaId` is given to nestings (R.50):
/// a file with such an address would silently share the cache with a sequence, and
/// `validate` rejects this.
pub fn nest_source_id(seq: MediaId) -> SourceId {
    SourceId(kt_model::NEST_TAG | seq.0)
}

/// Solo fade (R.25) at moment t: (weight 0..4096, the clip APPEARS, kind).
/// fade_in ramps 0→1, fade_out decays 1→0. None — the moment is outside the
/// solo window (an ordinary layer or a half of a real pair).
fn solo_fade(clip: &VideoClip, t: Tick) -> Option<(u32, bool, crate::TransMix, bool)> {
    let frac =
        |w: (Tick, Tick)| (((t.0 - w.0.0) * 4096) / (w.1.0 - w.0.0).max(1)).clamp(0, 4096) as u32;
    if let Some(w) = clip.fade_in
        && clip.fade_in_solo
        && t.0 >= w.0.0
        && t.0 < w.1.0
    {
        let ta = clip.fade_in_trans.as_ref();
        return Some((
            frac(w),
            true,
            ta.map(|a| a.mix_at(t)).unwrap_or_default(),
            ta.is_some_and(|a| a.invert),
        ));
    }
    if let Some(w) = clip.fade_out
        && clip.fade_out_solo
        && t.0 >= w.0.0
        && t.0 < w.1.0
    {
        let ta = clip.fade_out_trans.as_ref();
        return Some((
            4096 - frac(w),
            false,
            ta.map(|a| a.mix_at(t)).unwrap_or_default(),
            ta.is_some_and(|a| a.invert),
        ));
    }
    None
}

/// Transition inversion (R.51, item 398): “the gesture backwards” — swap the
/// sides and reverse the progress, `kernel(b, a, 1−k)`. The crossfade is
/// not touched: for it this is an identity, and the integer `dissolve_into`
/// keeps GOLDEN_VIDEO. CONTRACT: any construction of `PlanLayer::Dissolve`
/// (including a future overlay pair) MUST go through this helper —
/// otherwise the inversion on it would silently be lost. The cache keys travel by themselves: the swap
/// changes the order of `put_src`, and k is already hashed.
fn apply_invert<'a>(
    a: &mut crate::video_plan::LayerSrc<'a>,
    b: &mut crate::video_plan::LayerSrc<'a>,
    k: &mut u32,
    mix: &crate::TransMix,
    invert: bool,
) {
    if invert && !mix.is_crossfade() {
        std::mem::swap(a, b);
        *k = 4096 - *k;
    }
}

/// Linear dissolve of the pair (item 137): dst = a·(1−k) + b·k, in integers
/// (k out of 4096 parts, rounding to nearest). A frame without alpha is treated
/// as opaque (A=255). Returns has_alpha of the result.
/// Blend a pair of frames (R.37 C5). Starvation of either side — we take the one present
/// at full weight: the same rule as for the `PlanLayer::Dissolve` pair.
fn blend_frames(
    a: Option<Arc<VideoFrame>>,
    b: Option<Arc<VideoFrame>>,
    k: u32,
) -> Option<Arc<VideoFrame>> {
    let (Some(fa), Some(fb)) = (a.as_ref(), b.as_ref()) else { return a.or(b) };
    if (fa.width, fa.height) != (fb.width, fb.height) {
        return a;
    }
    let pixels = fa.width as usize * fa.height as usize;
    let mut buf = Vec::new();
    // one plan, one form (hdr-sources-to-sdr D8): a deep pair blends in the deep form's
    // twin, an 8-bit pair in the integer one
    match (fa.form, fb.form) {
        (kt_media::Form::Rgba16F, kt_media::Form::Rgba16F) => {
            let has_alpha = dissolve_into_deep(&mut buf, fa, fb, k, pixels);
            Some(Arc::new(VideoFrame::rgba16f(fa.pts, fa.width, fa.height, buf.into(), has_alpha)))
        }
        (kt_media::Form::Rgba8, kt_media::Form::Rgba8) => {
            let has_alpha = dissolve_into(&mut buf, fa, fb, k, pixels);
            Some(Arc::new(VideoFrame::rgba8(fa.pts, fa.width, fa.height, buf.into(), has_alpha)))
        }
        _ => {
            debug_assert!(false, "a pair of mixed forms cannot be: the plan has one precision");
            a
        }
    }
}

fn dissolve_into(
    dst: &mut Vec<u8>,
    a: &kt_media::VideoFrame,
    b: &kt_media::VideoFrame,
    k: u32,
    pixels: usize,
) -> bool {
    let n = pixels * 4;
    dst.clear();
    dst.resize(n, 0);
    let ik = 4096 - k;
    let pixels_avail = pixels.min(a.rgba.len() / 4).min(b.rgba.len() / 4);
    for p in 0..pixels_avail {
        let i = p * 4;
        for ch in 0..4 {
            let av = if ch == 3 && !a.has_alpha { 255 } else { a.rgba[i + ch] } as u32;
            let bv = if ch == 3 && !b.has_alpha { 255 } else { b.rgba[i + ch] } as u32;
            dst[i + ch] = ((av * ik + bv * k + 2048) >> 12) as u8;
        }
    }
    a.has_alpha || b.has_alpha
}

/// The DEEP twin of `dissolve_into` (hdr-sources-to-sdr D10): the same linear dissolve in
/// f32 of the frames' f16 bits — the exact text of the kernel's `mix`, rounding ONCE into
/// the form's f16. A frame without alpha is treated as opaque (A = 1.0).
fn dissolve_into_deep(
    dst: &mut Vec<u8>,
    a: &kt_media::VideoFrame,
    b: &kt_media::VideoFrame,
    k: u32,
    pixels: usize,
) -> bool {
    let n = pixels * 8;
    dst.clear();
    dst.resize(n, 0);
    let kf = k as f32 / 4096.0;
    let ikf = 1.0 - kf;
    let samples = pixels.min(a.rgba.len() / 8).min(b.rgba.len() / 8);
    for p in 0..samples {
        let i = p * 4;
        for ch in 0..4 {
            let av = if ch == 3 && !a.has_alpha {
                1.0
            } else {
                kt_plugin_api::f16::f32_of(u16::from_le_bytes([a.rgba[i * 2 + ch * 2], a.rgba[i * 2 + ch * 2 + 1]]))
            };
            let bv = if ch == 3 && !b.has_alpha {
                1.0
            } else {
                kt_plugin_api::f16::f32_of(u16::from_le_bytes([b.rgba[i * 2 + ch * 2], b.rgba[i * 2 + ch * 2 + 1]]))
            };
            let v = kt_plugin_api::f16::bits(av * ikf + bv * kf).to_le_bytes();
            dst[i * 2 + ch * 2..][..2].copy_from_slice(&v);
        }
    }
    a.has_alpha || b.has_alpha
}

/// BLEND MODE FORMULA (R.62, F-CMP-003) for ONE channel, in
/// fractions 0..1. The mirror is `blend_ch` in `kt-gpu/src/shaders/composite.wgsl`;
/// the files are edited in ONE commit (invariant 7, guard — conformance).
pub fn blend_ch(mode: kt_model::BlendMode, b: f64, a: f64) -> f64 {
    use kt_model::BlendMode as M;
    match mode {
        M::Normal => a,
        M::Multiply => b * a,
        M::Screen => b + a - b * a,
        M::Add => (b + a).min(1.0),
        M::Subtract => (b - a).max(0.0),
        M::Darken => b.min(a),
        M::Lighten => b.max(a),
        // classic overlay: the dark half multiplies, the light half screens
        M::Overlay => {
            if b <= 0.5 {
                2.0 * b * a
            } else {
                1.0 - 2.0 * (1.0 - b) * (1.0 - a)
            }
        }
        M::Difference => (b - a).abs(),
    }
}

#[cfg(test)]
mod frame_work_tests {
    use super::subtract;

    /// The former subtraction, one hole at a time (the oracle of t2672).
    fn oracle(a: Vec<std::ops::Range<i64>>, mut b: Vec<std::ops::Range<i64>>) -> Vec<std::ops::Range<i64>> {
        if b.is_empty() {
            return a;
        }
        b.sort_by_key(|r| r.start);
        let mut out = Vec::new();
        for r in a {
            let mut cur = r.start;
            for h in &b {
                if h.end <= cur || h.start >= r.end {
                    continue;
                }
                if h.start > cur {
                    out.push(cur..h.start);
                }
                cur = cur.max(h.end);
                if cur >= r.end {
                    break;
                }
            }
            if cur < r.end {
                out.push(cur..r.end);
            }
        }
        out
    }

    /// t2672 (frame-work-by-edit): the one-pass subtraction answers what the former one answered,
    /// on sorted disjoint runs minus any non-empty holes.
    #[test]
    fn t2672_one_pass_subtraction_is_the_former_one() {
        let mut x: u64 = 0x9E37_79B9_7F4A_7C15;
        let mut rnd = |n: i64| {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            (x % n as u64) as i64
        };
        for _ in 0..2000 {
            let mut a = Vec::new();
            let mut t = rnd(20);
            for _ in 0..rnd(5) {
                let e = t + 1 + rnd(30);
                a.push(t..e);
                t = e + 1 + rnd(10);
            }
            let b: Vec<_> = (0..rnd(8)).map(|_| {
                let s = rnd(200);
                s..s + 1 + rnd(40)
            }).collect();
            assert_eq!(subtract(a.clone(), b.clone()), oracle(a, b));
        }
    }
}
