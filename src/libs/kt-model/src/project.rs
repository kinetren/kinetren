//! Types of the project format. The source of truth for the schema of `.ktproj` v1.

use kt_plugin_api::math::FrozenMath;
use kt_time::{Tick, TickRange};
use serde::{Deserialize, Serialize};

use crate::loudness::{LoudnessTarget, ProgramStage};
use crate::shared::Events;
use crate::published::{Override, ParamAddr, ParamOwner, PubId, PublishedParam, ResolvedReel};

pub const FORMAT_VERSION: u32 = 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct ClipId(pub u64);

pub use kt_plugin_api::MediaId;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct GroupId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct MorphId(pub u64);

/// Identifier of the camera-event (R.29). serde(transparent) — in the file
/// simply a number, as MediaId.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct CameraId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ClipKind {
    Video,
    Audio,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct TransitionId(pub u64);

/// The minimal total width of the transition window (1 ms, as crate::MIN_CLIP_DURATION).
pub const MIN_TRANSITION_DURATION: Tick = Tick(90);

/// The kind of transition (R.33 item 1: “it would be nice to make the transitions different, toss in
/// 10-20 modern ones, their control should be unified like the
/// fx-chain”). Built like `FxInstance`: a tag + parameter fields, the parameter specs
/// are shared with the effects — therefore a transition gets both a unified UI
/// of fields and, when the hands get to it, automation by the same mechanism.
///
/// `Crossfade` is the default and exactly the former render path: files without
/// parameters are byte-stable, and GOLDEN does not move.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum TransitionKind {
    /// Linear dissolve (video) + crossfade (audio).
    #[default]
    Crossfade,
    // wipe, iris, clock, barn, luma, push, slide, zoom, spin, flash, dip, blinds, checker, blocks,
    // spiral, split, squeeze and stretch (src/plugins/transitions-basic), whip, blur_dissolve,
    // pixelate, glitch, shake, film_burn, light_leaks and zoom_blur (src/plugins/transitions-styled),
    // swap, flip, cube, door, page_peel and page_roll (src/plugins/transitions-volume) are plugins
    // since plugin-api-stage1 (D12).
    /// A plugin-backed kind (plugin-api-stage1, D12): `kind` is its id, the rows follow its
    /// passport. Untagged and LAST: a `kind` no variant above names is tried here.
    #[serde(untagged, deserialize_with = "crate::plugin_slot::de_transition")]
    Plugin(crate::plugin_slot::PluginSlot),
    /// A kind whose plugin this build lacks: kept and written back unchanged; it plays as the
    /// crossfade (the engine's integer dissolve).
    #[serde(untagged)]
    Missing(crate::plugin_slot::MissingSlot),
}

// The parameter passport lives in kt-plugin-api (plugin-api-stage1, D1); the names stay here.
pub use kt_plugin_api::{
    ColorGroup, FlagSpec, HasParams, ParamKind, ParamName, ParamScope, ParamSpec, ParamType,
    ParamUnit, ParamValue, choice_spec, default_get_value, default_set_value, derive_color_groups,
    text_spec,
};

impl HasParams for FxInstance {
    fn param_specs(&self) -> &[ParamSpec] {
        FxInstance::param_specs(self)
    }
    fn get_param_idx(&self, idx: usize) -> Option<f64> {
        match self {
            FxInstance::Plugin(p) => p.get_idx(idx),
            _ => fx_get_idx(self, idx),
        }
    }
    fn set_param_idx(&mut self, idx: usize, v: f64) -> bool {
        match self {
            FxInstance::Plugin(p) => p.set_idx(idx, v),
            _ => fx_set_idx(self, idx, v),
        }
    }
    fn get_param(&self, name: &str) -> Option<f64> {
        FxInstance::get_param(self, name)
    }
    fn set_param(&mut self, name: &str, v: f64) -> bool {
        FxInstance::set_param(self, name, v)
    }
}

impl HasParams for TransitionKind {
    fn param_specs(&self) -> &[ParamSpec] {
        TransitionKind::param_specs(self)
    }
    fn get_param(&self, name: &str) -> Option<f64> {
        TransitionKind::get_param(self, name)
    }
    fn set_param(&mut self, name: &str, v: f64) -> bool {
        TransitionKind::set_param(self, name, v)
    }
    fn set_param_idx(&mut self, idx: usize, v: f64) -> bool {
        match self {
            TransitionKind::Plugin(p) => p.set_idx(idx, v),
            TransitionKind::Crossfade | TransitionKind::Missing(_) => false,
        }
    }
}

impl TransitionKind {
    /// All kinds with the DEFAULTS of parameters are the single registry: the selection menu
    /// in the UI is built from it, and the tests also check the completeness of the specs
    /// against it. A new kind that is not listed here shows up in a test at once. A plugin kind
    /// stands at its former place (the menu's order is the owner's), so this is built once.
    pub fn all() -> &'static [TransitionKind] {
        static ALL: std::sync::OnceLock<Vec<TransitionKind>> = std::sync::OnceLock::new();
        ALL.get_or_init(|| vec![
        TransitionKind::Crossfade,
        TransitionKind::builtin("wipe"),
        TransitionKind::builtin("iris"),
        TransitionKind::builtin("clock"),
        TransitionKind::builtin("barn"),
        TransitionKind::builtin("luma"),
        TransitionKind::builtin("push"),
        TransitionKind::builtin("slide"),
        TransitionKind::builtin("zoom"),
        TransitionKind::builtin("spin"),
        TransitionKind::builtin("whip"),
        TransitionKind::builtin("blur_dissolve"),
        TransitionKind::builtin("pixelate"),
        TransitionKind::builtin("glitch"),
        TransitionKind::builtin("flash"),
        TransitionKind::builtin("dip"),
        TransitionKind::builtin("blinds"),
        TransitionKind::builtin("checker"),
        TransitionKind::builtin("blocks"),
        TransitionKind::builtin("spiral"),
        TransitionKind::builtin("split"),
        TransitionKind::builtin("squeeze"),
        TransitionKind::builtin("stretch"),
        TransitionKind::builtin("swap"),
        TransitionKind::builtin("shake"),
        TransitionKind::builtin("film_burn"),
        TransitionKind::builtin("light_leaks"),
        TransitionKind::builtin("zoom_blur"),
        TransitionKind::builtin("flip"),
        TransitionKind::builtin("cube"),
        TransitionKind::builtin("door"),
        TransitionKind::builtin("page_peel"),
        TransitionKind::builtin("page_roll"),
        ])
    }

    /// A built-in plugin kind at its defaults; the set must be installed (the registry's kinds).
    pub fn builtin(id: &str) -> TransitionKind {
        TransitionKind::plugin(id)
            .unwrap_or_else(|| panic!("{id} is not registered: install the built-in plugin set first"))
    }

    /// A plugin kind at its passport's defaults; `None` — no such plugin is registered.
    pub fn plugin(id: &str) -> Option<TransitionKind> {
        crate::plugin_slot::PluginSlot::new(kt_plugin_api::Family::Transition, id).map(TransitionKind::Plugin)
    }

    /// A plugin kind with the given values in passport order (clamped and cast like any write).
    pub fn plugin_with(id: &str, values: &[f64]) -> Option<TransitionKind> {
        let mut slot = crate::plugin_slot::PluginSlot::new(kt_plugin_api::Family::Transition, id)?;
        for (i, v) in values.iter().enumerate() {
            slot.set_idx(i, *v);
        }
        Some(TransitionKind::Plugin(slot))
    }

    /// The tag of the kind, as it is in the file (for the UI and comparison).
    pub fn tag(&self) -> &'static str {
        match self {
            TransitionKind::Crossfade => "crossfade",
            TransitionKind::Plugin(p) => p.tag(),
            TransitionKind::Missing(_) => "missing",
        }
    }

    /// Symmetric kinds: `kernel(b, a, 1−k)` for them is identical to
    /// `kernel(a, b, k)`, the inversion changes nothing — the UI hides the checkbox
    /// (rule 16: a non-working control is not shown). The match
    /// is exhaustive on purpose: a new kind must decide whether it is symmetric.
    pub fn symmetric(&self) -> bool {
        match self {
            TransitionKind::Crossfade => true,
            // a missing kind plays as the crossfade
            TransitionKind::Missing(_) => true,
            // a plugin kind answers through its kernel (zoom, flash, dip, blur dissolve, pixelate,
            // glitch and zoom blur are symmetric there)
            TransitionKind::Plugin(p) => p
                .plugin()
                .and_then(|pl| pl.trans())
                .is_some_and(|k| k.symmetric()),
        }
    }

    /// The numeric parameters of the kind — the same spec as for effects, so the UI
    /// draws them with the same code.
    pub fn param_specs(&self) -> &'static [ParamSpec] {
        match self {
            TransitionKind::Plugin(p) => p.specs(),
            // the crossfade and a missing kind have no rows
            TransitionKind::Crossfade | TransitionKind::Missing(_) => &[],
        }
    }

    pub fn param_spec(&self, name: &str) -> Option<&'static ParamSpec> {
        self.param_specs().iter().find(|s| s.name == name)
    }

    pub fn set_param(&mut self, name: &str, v: f64) -> bool {
        if let TransitionKind::Plugin(p) = self {
            return p.set(name, v);
        }
        false
    }

    pub fn get_param(&self, name: &str) -> Option<f64> {
        match self {
            TransitionKind::Plugin(p) => p.get(name),
            TransitionKind::Crossfade | TransitionKind::Missing(_) => None,
        }
    }
}

/// The curve of the audio crossfade (R.33 item 1, the user’s decision: “wipes/glitches” have
/// no sound meaning, so the sound always crossfades, but the curve can be chosen).
/// The default is equal-power:
/// exactly the former formula; GOLDEN_AUDIO does not move.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AudioCurve {
    #[default]
    EqualPower,
    Linear,
    SCurve,
    Exponential,
}

impl AudioCurve {
    /// The weight of the RISING side at position t ∈ [0,1]. The falling side is
    /// computed by the same code from (1 − t) — otherwise the halves diverge.
    pub fn rise(self, t: f64) -> f64 {
        let t = t.clamp(0.0, 1.0);
        match self {
            AudioCurve::EqualPower => t.sqrt(),
            AudioCurve::Linear => t,
            // S-curve: a soft start and a soft end, the sum of powers is smoother
            AudioCurve::SCurve => (t * t * (3.0 - 2.0 * t)).sqrt(),
            // exponential: a long quiet entry, a sharp rise at the end
            AudioCurve::Exponential => t * t,
        }
    }
}

/// A transition at the joint of two ADJACENT clips of one track (R.24, OTIO
/// Transition). The position is NOT stored — it is derived from the clips: the joint == the end of `a`
/// == the start of `b`; the identity by the pair of ClipIds survives group moves
/// (the joint moved for both — the transition lives). Window: [joint − in_offset,
/// joint + out_offset); in_offset lies in the body of A (incoming plays the left
/// “handle” of the source), out_offset is in the body of B (outgoing plays the right one).
/// The material of the handles is reading of the source beyond the used piece;
/// beyond the edges of the material the engine gives silence/a clamped frame (the existing
/// policy, nothing is serialized).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TransitionEvent {
    pub id: TransitionId,
    /// The outgoing clip (its end is the joint). `None` — a fade-in: on the left there is
    /// emptiness (the track edge or a Gap).
    pub a: Option<ClipId>,
    /// The incoming clip (its start is the joint). `None` — a fade-out: on the right there is emptiness.
    pub b: Option<ClipId>,
    pub in_offset: Tick,
    pub out_offset: Tick,
    #[serde(default)]
    pub kind: TransitionKind,
    /// The curve of the audio crossfade (R.33). The equal-power default is not
    /// serialized — files of earlier versions are byte-stable.
    #[serde(default, skip_serializing_if = "is_default_curve")]
    pub audio: AudioCurve,
    /// The curves of the PARAMETERS of the kind (R.34 K4) — the same mechanism as for
    /// effects and cameras. The key position is a tick from the START of the transition window
    /// (`joint − in_offset`): editing the edge of the window opens or hides keys,
    /// as with a clip trim, rather than stretching the animation.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub auto: Vec<ParamCurve>,
    /// The inversion of a transition (R.51, item 398): the gesture is played backward —
    /// the executors swap the sides and reverse the progress
    /// (`kernel(b, a, 1−k)`), the transition itself still goes from A to B.
    /// The private flags of the kinds (`Clock.reverse` — the direction of the hand,
    /// `Luma.invert` — the brightness threshold) are OTHER axes, they remain.
    /// The default is not serialized — files of earlier versions are byte-stable.
    #[serde(default, skip_serializing_if = "is_false")]
    pub invert: bool,
}

fn is_default_curve(c: &AudioCurve) -> bool {
    *c == AudioCurve::EqualPower
}

impl TransitionEvent {
    /// The kind WITH the curves taken into account at position `local` (a tick from the start of the window).
    /// The only point of resolution — both render executors call it.
    pub fn kind_at(&self, local: Tick) -> TransitionKind {
        if self.auto.is_empty() {
            return self.kind.clone();
        }
        let mut k = self.kind.clone();
        for c in &self.auto {
            if !c.keys.is_empty() {
                kt_time::cost::add(kt_time::cost::Cost::ParamByName, 1);
                k.set_param(&c.param, curve_value(&c.keys, local));
            }
        }
        k
    }

    /// The joint: the end of `a`, and for a fade-in — the start of `b` (R.25). None — both ends
    /// have vanished; such a state lives only inside a mutation before
    /// reconcile_transitions.
    pub fn joint(&self, p: &dyn Reel) -> Option<Tick> {
        if let Some(a) = self.a.and_then(|id| p.clip(id)) {
            return Some(a.start + a.duration);
        }
        let b = self.b.and_then(|id| p.clip(id))?;
        Some(b.start)
    }

    /// A fade — a transition with ONE live end: on the side where `None` is, there is
    /// emptiness (the track edge or a Gap), and the layer goes to transparency/silence.
    /// The reference library treats such a transition the same way (dissolve with a Gap).
    pub fn is_fade(&self) -> bool {
        self.a.is_none() || self.b.is_none()
    }

    /// A clip to whose body a transition is adjacent on both sides of the window.
    pub fn touches(&self, id: ClipId) -> bool {
        self.a == Some(id) || self.b == Some(id)
    }

    /// The pair of an OVERLAPPED transition (R.51, item 399): both ends are live, one
    /// (kind, lane) and an overlap in a “staircase” — a started earlier and ended
    /// inside b. A full nesting and equal starts are not counted as a pair:
    /// such an arrangement has neither a direction nor a meaningful window.
    pub fn overlap_pair<'a>(&self, p: &'a dyn Reel) -> Option<(&'a ClipEvent, &'a ClipEvent)> {
        let a = p.clip(self.a?)?;
        let b = p.clip(self.b?)?;
        let (a_end, b_end) = (a.start + a.duration, b.start + b.duration);
        (a.kind == b.kind
            && a.lane == b.lane
            && a.start < b.start
            && b.start < a_end
            && a_end < b_end)
            .then_some((a, b))
    }

    /// The half-open window of the transition on the timeline. For a joint one — the offsets from the
    /// joint; for an overlapped one (R.51) the window is the overlap zone ITSELF: the mode is not
    /// stored, the window follows the trim of the clips, it has no handles of its own
    /// (the Kdenlive lesson from F-TL-010 — we do not introduce a second window subsystem).
    /// `in/out_offset` are not used in the overlap mode (they lie as dead weight
    /// and come back to life when the pair is joined again).
    pub fn window(&self, p: &dyn Reel) -> Option<TickRange> {
        if let Some((a, b)) = self.overlap_pair(p) {
            return Some(TickRange::new(b.start, a.start + a.duration));
        }
        let at = self.joint(p)?;
        Some(TickRange::new(at - self.in_offset, at + self.out_offset))
    }
}

/// THE EDIT REEL: events and the transitions between them (R.50, item 378).
///
/// Both the project root and a nested sequence implement it. The trait exists
/// for one thing: the whole geometry of transitions (`joint`, `window`,
/// `check_transition_full`, `forbidden_zones`) must ask THE
/// reel on which the transition stands. A transition whose ends lie in a sequence,
/// while it itself is looked up among the root clips, would return `None` — and
/// `reconcile_transitions` would kill it on the very first command.
///
/// A trait was taken, not a view structure: then the 29 existing calls of the kind
/// `t.joint(project)` continue to compile verbatim, while the new path
/// simply passes `&Sequence`.
pub trait Reel {
    fn clips(&self) -> &Events<ClipEvent>;
    fn transitions(&self) -> &Events<TransitionEvent>;
    /// Rows top to bottom. The only way to know what is “below”, and —
    /// since R.56 — what the NUMBER of the track must correspond to.
    fn rows(&self) -> Vec<(LaneKind, u32)>;
    /// Object tracks (R.62).
    fn tracks(&self) -> &[Track];
    /// The reel's own computed levels (program-loudness-levels D10/D11): a reel's events are
    /// leveled against ITS OWN list, the root's against the root's. The door (`apply_levels`)
    /// takes it from here, so a nested reel is resolved with its own list wherever it stands.
    fn levels(&self) -> &[crate::loudness::Level];
    /// The rest of the content of the reel. The defaults are empty: the implementer
    /// must override only what it has.
    fn morphers(&self) -> &Events<MorpherEvent> {
        static EMPTY: Events<MorpherEvent> = Events::new();
        &EMPTY
    }
    fn cameras(&self) -> &Events<CameraEvent> {
        static EMPTY: Events<CameraEvent> = Events::new();
        &EMPTY
    }
    fn foreign(&self) -> &Events<ForeignEvent> {
        static EMPTY: Events<ForeignEvent> = Events::new();
        &EMPTY
    }
    fn overlaps_allowed(&self) -> bool {
        true
    }
    /// Handles declared outward (R.59, stage 3). The root is empty by
    /// its meaning: the root is no one’s instance.
    fn published(&self) -> &[PublishedParam] {
        &[]
    }
    /// The composition of angles (multicam-convenience D1). The root has none
    /// by its meaning; a `Sequence` answers its own.
    fn multicam(&self) -> Option<&crate::multicam::Multicam> {
        None
    }
    /// The event with this id (the first, as a scan finds it). The default scans the events and
    /// counts what it looked at (`Cost::ClipSearch`); a pass that asks per transition or per
    /// event wraps the reel in [`Indexed`] (builder-cost-guard).
    fn clip(&self, id: ClipId) -> Option<&ClipEvent> {
        let clips = self.clips();
        let at = clips.iter().position(|c| c.id == id);
        kt_time::cost::add(kt_time::cost::Cost::ClipSearch, at.map_or(clips.len(), |i| i + 1) as u64);
        at.map(|i| &clips[i])
    }
    /// The first event (in the list's order) of `kind` on `lane` other than `a` and `b` whose body
    /// meets `w`: a staircase transition's third event. The default scans the events and counts
    /// them (`Cost::ClipSearch`); [`Indexed`] asks [`LaneSpans`] (frame-work-by-edit, row 156).
    fn lane_busy(&self, kind: ClipKind, lane: u32, w: TickRange, a: ClipId, b: ClipId) -> Option<ClipId> {
        let clips = self.clips();
        kt_time::cost::add(kt_time::cost::Cost::ClipSearch, clips.len() as u64);
        clips
            .iter()
            .find(|c| c.id != a && c.id != b && c.kind == kind && c.lane == lane && c.start < w.end && w.start < c.start + c.duration)
            .map(|c| c.id)
    }
}

/// The events of a reel by (kind, lane), sorted by start, for the question "which event of this
/// lane meets this window" (a staircase transition's third event, found-defects 156): the events
/// that start before the window's end, walked back from it while an earlier one can still reach
/// the window. The answer is the scan's: the first such event in the list's order.
pub struct LaneSpans {
    by_lane: std::collections::HashMap<(ClipKind, u32), LaneSpan>,
}

/// One lane's (start, end, list index, id) by start, and the running maximum of the ends.
type LaneSpan = (Vec<(i64, i64, usize, ClipId)>, Vec<i64>);

impl LaneSpans {
    pub fn of(clips: &Events<ClipEvent>) -> LaneSpans {
        let mut by_lane: std::collections::HashMap<(ClipKind, u32), LaneSpan> = Default::default();
        for (i, c) in clips.iter().enumerate() {
            by_lane.entry((c.kind, c.lane)).or_default().0.push((c.start.0, (c.start + c.duration).0, i, c.id));
        }
        for (v, reach) in by_lane.values_mut() {
            v.sort_unstable();
            let mut m = i64::MIN;
            *reach = v.iter().map(|e| {
                m = m.max(e.1);
                m
            }).collect();
        }
        LaneSpans { by_lane }
    }

    pub fn busy(&self, kind: ClipKind, lane: u32, w: TickRange, a: ClipId, b: ClipId) -> Option<ClipId> {
        let (v, reach) = self.by_lane.get(&(kind, lane))?;
        let mut j = v.partition_point(|e| e.0 < w.end.0);
        let mut best: Option<(usize, ClipId)> = None;
        while j > 0 && reach[j - 1] > w.start.0 {
            j -= 1;
            let (_, end, i, id) = v[j];
            kt_time::cost::add(kt_time::cost::Cost::ClipSearch, 1);
            if end > w.start.0 && id != a && id != b && best.is_none_or(|(bi, _)| i < bi) {
                best = Some((i, id));
            }
        }
        best.map(|(_, id)| id)
    }
}

/// A reel with its events indexed by id, for a pass that asks a transition's ends per
/// transition or a clip by id per event (builder-cost-guard): through the bare reel each answer
/// scans the events, and the pass is quadratic in them. It answers exactly what the scan answers
/// (the first event of an id) and passes everything else through.
pub struct Indexed<'a> {
    reel: &'a dyn Reel,
    by_id: std::borrow::Cow<'a, std::collections::HashMap<ClipId, usize>>,
    /// The lanes laid out on the first `lane_busy` (a draw path that asks none builds none).
    lanes: std::cell::OnceCell<LaneSpans>,
}

impl<'a> Indexed<'a> {
    pub fn new(reel: &'a dyn Reel) -> Indexed<'a> {
        let mut by_id = std::collections::HashMap::with_capacity(reel.clips().len());
        for (i, c) in reel.clips().iter().enumerate() {
            by_id.entry(c.id).or_insert(i);
        }
        Indexed { reel, by_id: std::borrow::Cow::Owned(by_id), lanes: Default::default() }
    }

    /// Over an index the caller already keeps (the timeline's per-state `EventIndex`): a draw
    /// path builds nothing. An entry that does not name its event (an index of another state)
    /// falls back to the scan.
    pub fn over(reel: &'a dyn Reel, by_id: &'a std::collections::HashMap<ClipId, usize>) -> Indexed<'a> {
        Indexed { reel, by_id: std::borrow::Cow::Borrowed(by_id), lanes: Default::default() }
    }
}

impl Reel for Indexed<'_> {
    fn clips(&self) -> &Events<ClipEvent> {
        self.reel.clips()
    }
    fn transitions(&self) -> &Events<TransitionEvent> {
        self.reel.transitions()
    }
    fn rows(&self) -> Vec<(LaneKind, u32)> {
        self.reel.rows()
    }
    fn tracks(&self) -> &[Track] {
        self.reel.tracks()
    }
    fn levels(&self) -> &[crate::loudness::Level] {
        self.reel.levels()
    }
    fn morphers(&self) -> &Events<MorpherEvent> {
        self.reel.morphers()
    }
    fn cameras(&self) -> &Events<CameraEvent> {
        self.reel.cameras()
    }
    fn foreign(&self) -> &Events<ForeignEvent> {
        self.reel.foreign()
    }
    fn overlaps_allowed(&self) -> bool {
        self.reel.overlaps_allowed()
    }
    fn published(&self) -> &[PublishedParam] {
        self.reel.published()
    }
    fn multicam(&self) -> Option<&crate::multicam::Multicam> {
        self.reel.multicam()
    }
    fn clip(&self, id: ClipId) -> Option<&ClipEvent> {
        match self.by_id.get(&id).and_then(|&i| self.reel.clips().get(i)) {
            Some(c) if c.id == id => Some(c),
            _ if matches!(self.by_id, std::borrow::Cow::Borrowed(_)) => self.reel.clip(id),
            _ => None,
        }
    }
    fn lane_busy(&self, kind: ClipKind, lane: u32, w: TickRange, a: ClipId, b: ClipId) -> Option<ClipId> {
        self.lanes.get_or_init(|| LaneSpans::of(self.reel.clips())).busy(kind, lane, w, a, b)
    }
}

/// The zones where the boundary of a morpher layer does not stand: the transition windows of this clip
/// and the overlaps of neighbors on the track. A cut there breaks not the target but the SURROUNDINGS (R.37).
///
/// A free function, not a trait method: `Reel` must remain
/// object-safe (the walk of the reel tree goes through `&dyn Reel`), while the body
/// calls `t.joint(reel)` — there is no way to do the coercion `&Self -> &dyn Reel` inside
/// a provided method.
pub fn forbidden_zones(reel: &dyn Reel, c: &ClipEvent) -> Vec<TickRange> {
    ZoneIndex::new(reel).zones(c)
}

/// The forbidden zones of a reel's events, laid out once per pass (builder-cost-guard): the cut
/// pass asks them per target and per cutting layer, and each answer walked every transition and
/// every event of the reel — targets × (transitions + events). The answer is the scan's, in the
/// scan's order (`snap_out_of` takes the FIRST zone that holds the point).
pub struct ZoneIndex<'a> {
    reel: Indexed<'a>,
    /// the transitions that name an event as an end, ascending
    touching: std::collections::HashMap<ClipId, Vec<usize>>,
    /// per (kind, lane): (start, end, index) by start, and the latest end up to each
    lanes: std::collections::HashMap<(ClipKind, u32), LaneStarts>,
}

/// A track's events as (start, end, index) by start, and the latest end up to each.
type LaneStarts = (Vec<(i64, i64, usize)>, Vec<i64>);

impl<'a> ZoneIndex<'a> {
    pub fn new(reel: &'a dyn Reel) -> ZoneIndex<'a> {
        let mut touching: std::collections::HashMap<ClipId, Vec<usize>> = Default::default();
        for (i, t) in reel.transitions().iter().enumerate() {
            for id in [t.a, t.b].into_iter().flatten() {
                let v = touching.entry(id).or_default();
                if v.last() != Some(&i) {
                    v.push(i);
                }
            }
        }
        let mut lanes: std::collections::HashMap<(ClipKind, u32), LaneStarts> = Default::default();
        for (i, o) in reel.clips().iter().enumerate() {
            lanes.entry((o.kind, o.lane)).or_default().0.push((o.start.0, (o.start + o.duration).0, i));
        }
        for (by_start, reach) in lanes.values_mut() {
            by_start.sort_unstable();
            let mut m = i64::MIN;
            *reach = by_start.iter().map(|s| {
                m = m.max(s.1);
                m
            }).collect();
        }
        ZoneIndex { reel: Indexed::new(reel), touching, lanes }
    }

    /// The zones of `c`: the transition windows of this clip and the overlaps of neighbours on
    /// its track (see [`forbidden_zones`]).
    pub fn zones(&self, c: &ClipEvent) -> Vec<TickRange> {
        let body = TickRange::new(c.start, c.start + c.duration);
        let mut out = Vec::new();
        let transitions = self.reel.transitions();
        for &i in self.touching.get(&c.id).map_or(&[][..], |v| &v[..]) {
            // for an overlapped transition (R.51) the window is the overlap zone
            let Some(w) = transitions[i].window(&self.reel) else { continue };
            let z = w.intersect(&body);
            if !z.is_empty() {
                out.push(z);
            }
        }
        if let Some((by_start, reach)) = self.lanes.get(&(c.kind, c.lane)) {
            // the neighbours that can reach the body: started before its end, and (walking back)
            // while anything before still ends after its start
            let hi = by_start.partition_point(|s| s.0 < body.end.0);
            let mut near: Vec<(usize, TickRange)> = Vec::new();
            let mut j = hi;
            while j > 0 && reach[j - 1] > body.start.0 {
                j -= 1;
                let (st, en, i) = by_start[j];
                if self.reel.clips()[i].id == c.id {
                    continue;
                }
                let z = TickRange::new(Tick(st), Tick(en)).intersect(&body);
                if !z.is_empty() {
                    near.push((i, z));
                }
            }
            kt_time::cost::add(kt_time::cost::Cost::ReelPass, (hi - j) as u64);
            near.sort_unstable_by_key(|&(i, _)| i);
            out.extend(near.into_iter().map(|(_, z)| z));
        }
        out
    }
}

// ---- EXPANDING A REEL IN PLACE (R.55, C5) -----------------------------------

/// How many tracks of each kind. It serves both as “where the band starts” and
/// “how big it is”.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct LaneBases {
    pub video: u32,
    pub audio: u32,
    pub morph: u32,
    pub camera: u32,
}

impl LaneBases {
    pub fn get(&self, k: LaneKind) -> u32 {
        match k {
            LaneKind::Video => self.video,
            LaneKind::Audio => self.audio,
            LaneKind::Morph => self.morph,
            LaneKind::Camera => self.camera,
        }
    }

    pub fn get_mut(&mut self, k: LaneKind) -> &mut u32 {
        match k {
            LaneKind::Video => &mut self.video,
            LaneKind::Audio => &mut self.audio,
            LaneKind::Morph => &mut self.morph,
            LaneKind::Camera => &mut self.camera,
        }
    }

    pub fn of_root(p: &Project) -> LaneBases {
        LaneBases::of_tracks(&p.tracks)
    }

    pub fn of_seq(s: &Sequence) -> LaneBases {
        LaneBases::of_tracks(&s.tracks)
    }

    pub fn of_tracks(tracks: &[Track]) -> LaneBases {
        let mut n = LaneBases::default();
        for t in tracks {
            *n.get_mut(t.kind) += 1;
        }
        n
    }
}

/// THE BAND OF EXPANSION: a reel laid out onto the root tracks RIGHT BELOW its own
/// instance (R.55, C5).
///
/// The technique is the same as in `swap_reel` (item 392), and for the same reason: the context
/// of an edit is made by SWAPPING THE CONTENT, rather than by a parameter in
/// sixty hands. Only here the swap goes WITH AN OFFSET — in
/// time and in track number:
///
/// ```text
/// t_root = t_reel + dt,   dt = inst.start − inst.source_in
/// track = its own + base[kind], base[kind] = how many tracks of this kind the root has
/// ```
///
/// What follows from this and why it was all undertaken: **drawing, hit testing,
/// snapping, magnet, frame, selection, `rows()`, `MovePlan`, `forbidden_zones`
/// and `reconcile_transitions` do not change by a single line**. The events of the band
/// physically lie in the root vectors, therefore `TrimStart{id}` reaches
/// them by the ordinary path, and “we missed one place — the edit silently drifted into
/// the root” cannot happen: there is nothing to drift physically with, and the violation is caught by
/// `unmerge_reel`, which rejects the whole batch.
///
/// The band occupies the TAIL of the numeric space of the tracks, while the visible place
/// under the instance is set only through `lane_order`. Then the root
/// numbers are all `< base`, the band numbers are all `>= base`, and an insertion/deletion
/// of a track in the root does not touch the band — by construction, not by a check.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Band {
    /// Through which instance it is expanded.
    pub inst: ClipId,
    /// Which reel is laid out.
    pub seq: MediaId,
    /// The time shift: `t_root = t_reel + dt`.
    pub dt: Tick,
    /// From which number the tracks of the band start.
    pub base: LaneBases,
    /// How many of them.
    pub len: LaneBases,
}

impl Band {
    /// The band for the instance `inst`. `None` — this is not an attachment.
    ///
    /// `dt` is invariant under a trim: `TrimStart`/`TrimEnd` move `start` and
    /// `source_in` by ONE delta (`clip_slice`), so when the edge of the instance is dragged
    /// the content of the band does not move on screen — the window
    /// opens over motionless material. Exactly this gesture the owner
    /// asked for: “the edge can be pulled right here”.
    pub fn of(p: &Project, inst: ClipId) -> Option<Band> {
        let c = p.clips.iter().find(|c| c.id == inst)?;
        let s = p.sequence(c.media)?;
        // The block of the reel’s tracks lands RIGHT BELOW the instance row (R.62,
        // change B: tracks are objects, number = rank of the vector). Therefore
        // the first track of the band of each kind gets the rank “how many
        // rows of this kind stand not below the instance”.
        let rows = p.rows();
        let at = rows.iter().position(|&k| k == lane_key(c)).map(|i| i + 1).unwrap_or(rows.len());
        let mut base = LaneBases::default();
        for &(k, _) in &rows[..at] {
            *base.get_mut(k) += 1;
        }
        Some(Band {
            inst,
            seq: c.media,
            dt: c.start - c.source_in,
            base,
            len: LaneBases::of_seq(s),
        })
    }

    /// The window of the instance in the coordinates of the ROOT: what of the band is visible, and what —
    /// the tail beyond the crop.
    pub fn window(&self, p: &Project) -> Option<TickRange> {
        let c = p.clips.iter().find(|c| c.id == self.inst)?;
        Some(TickRange::new(c.start, c.start + c.duration))
    }

    /// Whether the track belongs to the band.
    pub fn owns(&self, kind: LaneKind, lane: u32) -> bool {
        let b = self.base.get(kind);
        lane >= b && lane < b + self.len.get(kind)
    }

    /// The rows of the band in the ROOT numbers, top to bottom by kind.
    pub fn rows(&self) -> Vec<(LaneKind, u32)> {
        let mut out = Vec::new();
        for k in [LaneKind::Video, LaneKind::Audio, LaneKind::Morph, LaneKind::Camera] {
            let b = self.base.get(k);
            for i in 0..self.len.get(k) {
                out.push((k, b + i));
            }
        }
        out
    }
}

impl Project {
    /// Lay out the instance’s reel onto the root tracks WITH AN OFFSET (R.55, C5).
    ///
    /// The body of the reel is EMPTIED: the events moved rather than were copied —
    /// therefore `max_clip_id` and its kin continue to see each address exactly
    /// once (item 394), and `unmerge_reel` puts everything back in place.
    pub fn merge_reel(&mut self, b: &Band) {
        let Some(i) = self.sequences.iter().position(|s| s.id == b.seq) else { return };
        let (mut clips, mut trans, mut morphs, mut cams, tracks) = {
            let s = &mut self.sequences[i];
            (
                std::mem::take(&mut s.clips),
                std::mem::take(&mut s.transitions),
                std::mem::take(&mut s.morphers),
                std::mem::take(&mut s.cameras),
                std::mem::take(&mut s.tracks),
            )
        };
        // the root content below the band block is shifted by its length:
        // number = rank, and the block lands between
        let shift =
            |k: LaneKind, lane: u32| if lane >= b.base.get(k) { lane + b.len.get(k) } else { lane };
        self.move_lanes(shift);
        for a in &mut self.areas {
            for e in a.lanes.iter_mut() {
                e.1 = shift(e.0, e.1);
            }
        }
        for c in clips.edit_all() {
            c.start = c.start + b.dt;
            c.lane += b.base.get(lane_key(c).0);
        }
        for m in morphs.edit_all() {
            m.start = m.start + b.dt;
            m.lane += b.base.morph;
        }
        for c in cams.edit_all() {
            c.start = c.start + b.dt;
            c.lane += b.base.camera;
        }
        self.clips.append(&mut clips);
        self.transitions.append(&mut trans);
        self.morphers.append(&mut morphs);
        self.cameras.append(&mut cams);
        // THE ROWS OF THE BAND land as an unbroken block RIGHT BELOW the row
        // of the instance
        let rows = self.rows();
        let at = self
            .clips
            .iter()
            .find(|c| c.id == b.inst)
            .and_then(|c| rows.iter().position(|&k| k == lane_key(c)))
            .map(|p| p + 1)
            .unwrap_or(rows.len());
        for (j, t) in tracks.into_iter().enumerate() {
            self.tracks.insert(at + j, t);
        }
    }

    /// Assemble the reel back — WITH PROOF that no one changed the band.
    ///
    /// An error here is not a trifle but the guard of the whole construction: it means
    /// that a gesture carried an event across the boundary of reels, and the batch must be
    /// rejected ENTIRELY, rather than “patched up”. That is exactly why
    /// addressing of edits is not needed: there is nothing to drift away physically with,
    /// and the attempt is caught by exactly this place.
    pub fn unmerge_reel(&mut self, b: &Band) -> Result<(), ProjectError> {
        if !self.sequences.iter().any(|s| s.id == b.seq) {
            return Ok(()); // the reel no longer exists (undo) — there is nothing to unmerge
        }
        let mine_clip = |c: &ClipEvent| b.owns(lane_key(c).0, c.lane);
        let (mut inner, root) = std::mem::take(&mut self.clips).partition(mine_clip);
        self.clips = root;
        // The INSTANCE must remain in the root: drag it inside — the reel
        // would come to contain itself
        if inner.iter().any(|c| c.id == b.inst) {
            return Err(ProjectError::BandEscape(b.inst));
        }
        let (mut morphs, root_m) =
            std::mem::take(&mut self.morphers).partition(|m| b.owns(LaneKind::Morph, m.lane));
        self.morphers = root_m;
        let (mut cams, root_c) =
            std::mem::take(&mut self.cameras).partition(|c| b.owns(LaneKind::Camera, c.lane));
        self.cameras = root_c;
        // A TRANSITION is either entirely in the band or in the root: an end on one side of
        // the boundary is a transition across the boundary of reels, which does not occur in the
        // model (R.50, t425)
        let inner_ids: std::collections::HashSet<ClipId> = inner.iter().map(|c| c.id).collect();
        let side = |id: Option<ClipId>| id.map(|i| inner_ids.contains(&i));
        for t in &self.transitions {
            if let (Some(true), Some(false)) | (Some(false), Some(true)) = (side(t.a), side(t.b)) {
                return Err(ProjectError::BandEscape(t.a.or(t.b).unwrap_or(b.inst)));
            }
        }
        let (trans, root_t) = std::mem::take(&mut self.transitions)
            .partition(|t| side(t.a) == Some(true) || side(t.b) == Some(true));
        self.transitions = root_t;
        for c in inner.edit_all() {
            c.start = c.start - b.dt;
            c.lane -= b.base.get(lane_key(c).0);
        }
        for m in morphs.edit_all() {
            m.start = m.start - b.dt;
            m.lane -= b.base.morph;
        }
        for c in cams.edit_all() {
            c.start = c.start - b.dt;
            c.lane -= b.base.camera;
        }
        // the root content below the block returns to its numbers
        let unshift = |k: LaneKind, lane: u32| {
            if lane >= b.base.get(k) + b.len.get(k) { lane - b.len.get(k) } else { lane }
        };
        self.move_lanes(unshift);
        for a in &mut self.areas {
            for e in a.lanes.iter_mut() {
                e.1 = unshift(e.0, e.1);
            }
        }
        // the TRACKS of the band are returned to the reel in the order of the rows; the root
        // keeps its vector without the block
        let rows = self.rows();
        let mut band_tracks = Vec::new();
        let mut root_tracks = Vec::new();
        for (idx, t) in std::mem::take(&mut self.tracks).into_iter().enumerate() {
            let (k, l) = rows[idx];
            if b.owns(k, l) {
                band_tracks.push(t);
            } else {
                root_tracks.push(t);
            }
        }
        self.tracks = root_tracks;
        let s =
            self.sequences.iter_mut().find(|s| s.id == b.seq).expect("reel presence checked above");
        s.clips = inner;
        s.transitions = trans;
        s.morphers = morphs;
        s.cameras = cams;
        s.tracks = band_tracks;
        s.ensure_tracks(LaneKind::Video, 1);
        s.ensure_tracks(LaneKind::Audio, 1);
        Ok(())
    }
}

/// The high bit of the media address is given to nested reels (R.50).
///
/// The engine needs ONE `SourceId` per reel — the cache key, the post-FX memoization key,
/// the address in the perf panel. It is taken as `NEST_TAG | seq`, therefore
/// the address of a real file must lie below: otherwise the file and the sequence would
/// silently share the cache. Checked in `validate`.
pub const NEST_TAG: u64 = 1 << 63;

/// The next bit of the media address is given to the GENERATOR ON THE EVENT (R.59, stage 2).
///
/// The values of the generator live on the clip, so the source of each clip is ITS OWN:
/// the address is taken as `GEN_TAG | id` of the event. The address is computed from the
/// EVENT, not from the values — it enters the plan, and a hash of the values in it would
/// mean rebuilding the plan on every keystroke (exactly what the owner called “terrible” in R.53).
/// The shape of the order `(address, tick, quality)` does not change,
/// therefore
/// “order == read”, the coverage bars, prefetch and export chunks work without edits.
///
/// The tag must lie BELOW `NEST_TAG` and ABOVE any clip id — including the
/// synthetic ids of the pieces of the morpher layer (`slice_id`). This is what keeps
/// the `const _` below.
pub const GEN_TAG: u64 = 1 << 62;

/// The next bit of the media address is given to the SUB-COMPOSITE OF A TRACK (R.62, change
/// B). A track with a chain, a level ≠ 1 or a blend mode ≠ Normal
/// enters the plan as ONE nesting layer, and its sub-composite needs its own
/// `SourceId` — the memoization key and the GPU plan key. It has no real reel,
/// so the address is synthetic: `NEST_TAG | TRACK_TAG | id of the track`.
///
/// The bit lies BELOW `NEST_TAG` and above any reel address: the reel addresses are
/// the `MediaId`s of the document, they are smaller than `TRACK_TAG` by construction
/// (`validate` rejects `MediaId >= NEST_TAG`, and track ids grow from 1).
pub const TRACK_TAG: u64 = 1 << 61;

/// The address of the track’s sub-composite in the media space.
/// SIDECHAIN KEYS of the chain (R.65): which devices have a second input assigned.
/// One home for the answer to “what is a key in the chain” — it is asked by both the check
/// of the command, and the engine, and the format.
///
/// Since second-source-input a key is the SOURCE of a slot whose kind takes a sound: this answers the tracks
/// those sources name directly (`SourceOf::Track`). A place or an event source names no track here.
pub fn sidechain_keys(fx: &[FxInstance], fx_in: &[crate::fx_graph::SlotInputs]) -> Vec<TrackId> {
    key_sources(fx, fx_in)
        .into_iter()
        .filter_map(|(_, s)| match s.of {
            crate::sources::SourceOf::Track(id) => Some(id),
            _ => None,
        })
        .collect()
}

/// The keys of a chain: (slot, source) of every slot whose kind takes a sound and has a source.
pub fn key_sources(fx: &[FxInstance], fx_in: &[crate::fx_graph::SlotInputs]) -> Vec<(usize, crate::sources::SourceRef)> {
    fx.iter()
        .enumerate()
        .filter(|(_, f)| f.has_key_socket())
        .filter_map(|(i, _)| fx_in.get(i).and_then(|x| x.source).map(|s| (i, s)))
        .collect()
}

/// Set (or clear) the key of slot `slot`: its source on the chain's wiring. False when the slot's kind takes
/// no sound.
pub fn set_key_source(fx: &[FxInstance], fx_in: &mut Vec<crate::fx_graph::SlotInputs>, slot: usize, key: Option<crate::sources::SourceRef>) -> bool {
    if !fx.get(slot).is_some_and(FxInstance::has_key_socket) {
        return false;
    }
    if fx_in.len() <= slot {
        if key.is_none() {
            return true;
        }
        fx_in.resize(slot + 1, Default::default());
    }
    fx_in[slot].source = key;
    // a line stays the empty list (fx_graph's canonical form)
    while fx_in.last().is_some_and(|x| x.is_line()) {
        fx_in.pop();
    }
    true
}

/// Whether the key graph closes if the track `target` gets the chain `fx`.
///
/// A cycle cannot be executed: the frame of the track would depend on itself. Therefore
/// it is rejected AT WRITE TIME (the engine insures itself with its own recursion break).
pub fn sidechain_cycle(tracks: &[Track], target: TrackId, fx: &[FxInstance], fx_in: &[crate::fx_graph::SlotInputs]) -> bool {
    // a walk from each key of the proposed chain: if it reaches target — a cycle
    let keys_of = |id: TrackId| -> Vec<TrackId> {
        if id == target {
            return sidechain_keys(fx, fx_in);
        }
        tracks.iter().find(|t| t.id == id).map(|t| sidechain_keys(&t.fx, &t.fx_in)).unwrap_or_default()
    };
    let mut seen: Vec<TrackId> = Vec::new();
    let mut stack: Vec<TrackId> = keys_of(target);
    while let Some(id) = stack.pop() {
        if id == target {
            return true;
        }
        if seen.contains(&id) {
            continue;
        }
        seen.push(id);
        stack.extend(keys_of(id));
    }
    false
}

pub fn track_source_media(id: TrackId) -> MediaId {
    MediaId(TRACK_TAG | id.0)
}

/// The depth limit of nesting (R.50, item 378).
///
/// The number is COMPUTED, not picked as a round one: at the moment of the composite of a level, two
/// accumulators of this level are alive in the video card’s memory, plus one
/// accumulator and one result per ancestor — about 25 MiB per level
/// at 1080p, against a temporary texture budget of 128 MiB (kt-gpu). The limit
/// stands here too (hard, with the reel names in the error text), and in
/// the executor (a graceful `TooLarge` with a fallback to the CPU).
pub const MAX_NEST_DEPTH: usize = 4;

/// Nested sequence — a reel that is REFERENCED (R.50, item 378).
///
/// It has NO settings of its own — no fps, no raster, no rate: a nested clip
/// inherits from its parent (a direct decision of the owner). It follows that
/// the round's main technical property is this: no intermediate raster arises,
/// so **a nested clip with an empty chain is identical to its expanded content**,
/// and the expansion in `effective_clips` serves as the reference
/// oracle for the real subtree of the plan.
///
/// The address is a `MediaId` in ONE space together with media: `ClipEvent.media`
/// points either to a file (`Project.media`) or to a reel
/// (`Project.sequences`). The sequence has NO `MediaRef` on purpose — otherwise
/// `build_player` would raise a `MediaWorker` for it, the watchdog would tint it
/// with the offline tint, and the index service would start building ffmpeg peaks for it.
/// The listed paths iterate `project.media`, where there are no sequences, and
/// remain correct BY CONSTRUCTION.
///
/// The name is a label, NOT an address (unlike `MarkedArea`): renaming
/// has no chance to break the link, and deduplication of bodies when writing to .otio
/// relies on a stable key that survives renaming.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Sequence {
    pub id: MediaId,
    /// Label in the bin and `Stack.name` in the file. Non-empty (otherwise a card in the bin would have no label),
    /// but NOT required to be unique.
    pub name: String,
    pub clips: Events<ClipEvent>,
    #[serde(default, skip_serializing_if = "Events::is_empty")]
    pub transitions: Events<TransitionEvent>,
    #[serde(default, skip_serializing_if = "Events::is_empty")]
    pub morphers: Events<MorpherEvent>,
    #[serde(default, skip_serializing_if = "Events::is_empty")]
    pub cameras: Events<CameraEvent>,
    /// The reel's own computed levels (program-loudness-levels D10): swapped with the root's list
    /// by `swap_reel`; the reel's tracks are the root's, the events are its own.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub levels: Vec<crate::loudness::Level>,
    /// The reel's tracks are the same objects as the root's (R.62).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tracks: Vec<Track>,
    #[serde(default, rename = "video_lanes", skip_serializing)]
    pub legacy_video_lanes: u32,
    #[serde(default, rename = "audio_lanes", skip_serializing)]
    pub legacy_audio_lanes: u32,
    #[serde(default, rename = "morph_lanes", skip_serializing)]
    pub legacy_morph_lanes: u32,
    #[serde(default, rename = "camera_lanes", skip_serializing)]
    pub legacy_camera_lanes: u32,
    #[serde(default, rename = "lane_order", skip_serializing)]
    pub legacy_lane_order: Vec<(LaneKind, u32)>,
    #[serde(default = "default_true")]
    pub overlap_layers: bool,
    /// Externally declared handles of the reel (R.59, stage 3). An empty list is not
    /// serialized — a reel without publications behaves and is written as it is today,
    /// byte for byte.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub published: Vec<PublishedParam>,
    /// The composition of angles (multicam-convenience D1): the angles are this
    /// reel's video tracks, and an instance's angle and sound are values of the two
    /// RESERVED handles (`multicam::PUB_ANGLE`/`PUB_SOUND`, resolved as overrides in
    /// the same single output point, before the morpher layers). `None` is not
    /// written — a project without a multicam is byte for byte as before.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub multicam: Option<crate::multicam::Multicam>,
    /// The reel's OWN raster (R.62, a revision of R.50 at the owner's request).
    /// `None` — the project. The instance is conformed to the parent frame by the same
    /// rule as a file, with view = the reel's raster.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub raster: Option<(u32, u32)>,
    /// The reel's OWN fps: quantization of its continuous time to its own grid
    /// (a frame is held, no blending). `None` — the project. Does not affect sound.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fps: Option<u32>,
    /// The reel's OWN picture precision (hdr-sources-to-sdr D8): `None` — "As the project".
    /// A composition left unset takes the project's. Written when set, of either value —
    /// an 8-bit pin inside a 16-bit project must survive the file.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub precision: Option<Precision>,
    /// The markers and named areas of the reel's OWN timeline (found-defects 986, kkt-26.11.29 F8): they lie in its
    /// time and on its tracks. Swapped with the root's when it is entered, as its events are.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub markers: Vec<Marker>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub areas: Vec<MarkedArea>,
    /// The ROOT's editing length while the reel is entered (`swap_reel`); a reel has none of its own, so it is never
    /// written.
    #[serde(skip)]
    pub timeline_end: Option<Tick>,
}

impl Sequence {
    pub fn new(id: MediaId, name: impl Into<String>) -> Sequence {
        Sequence {
            id,
            name: name.into(),
            levels: Vec::new(),
            clips: Events::new(),
            transitions: Events::new(),
            morphers: Events::new(),
            cameras: Events::new(),
            // ids are assigned by `Project::assign_track_ids`: a reel has no access to
            // the document's id space
            tracks: vec![
                Track::new(TrackId(0), LaneKind::Video),
                Track::new(TrackId(0), LaneKind::Audio),
            ],
            legacy_video_lanes: 0,
            legacy_audio_lanes: 0,
            legacy_morph_lanes: 0,
            legacy_camera_lanes: 0,
            legacy_lane_order: Vec::new(),
            overlap_layers: true,
            published: Vec::new(),
            multicam: None,
            raster: None,
            fps: None,
            precision: None,
            markers: Vec::new(),
            areas: Vec::new(),
            timeline_end: None,
        }
    }

    pub fn lanes(&self, kind: LaneKind) -> u32 {
        self.tracks.iter().filter(|t| t.kind == kind).count() as u32
    }

    pub fn track_at(&self, kind: LaneKind, lane: u32) -> Option<&Track> {
        track_index(&self.tracks, kind, lane).map(|i| &self.tracks[i])
    }

    pub fn track_at_mut(&mut self, kind: LaneKind, lane: u32) -> Option<&mut Track> {
        track_index(&self.tracks, kind, lane).map(move |i| &mut self.tracks[i])
    }

    pub fn track_label(&self, kind: LaneKind, lane: u32) -> String {
        self.track_at(kind, lane)
            .map(|t| t.label(lane))
            .unwrap_or_else(|| default_lane_label(kind, lane))
    }

    /// Append tracks of the kind up to `n` items (at the end of the rows).
    pub fn ensure_tracks(&mut self, kind: LaneKind, n: u32) {
        while self.lanes(kind) < n {
            let at = natural_insert_pos(&self.tracks, kind);
            self.tracks.insert(at, Track::new(TrackId(0), kind));
        }
    }

    /// Legacy counters and reel order → track vector (one-way).
    fn legacy(&self) -> LegacyLanes {
        LegacyLanes {
            video_lanes: self.legacy_video_lanes,
            audio_lanes: self.legacy_audio_lanes,
            morph_lanes: self.legacy_morph_lanes,
            camera_lanes: self.legacy_camera_lanes,
            lane_order: self.legacy_lane_order.clone(),
        }
    }

    fn clear_legacy(&mut self) {
        self.legacy_video_lanes = 0;
        self.legacy_audio_lanes = 0;
        self.legacy_morph_lanes = 0;
        self.legacy_camera_lanes = 0;
        self.legacy_lane_order = Vec::new();
    }

    /// How many tracks of each kind the content REQUIRES.
    fn needed(&self) -> LaneBases {
        let mut n = LaneBases::default();
        for c in &self.clips {
            let k = lane_key(c).0;
            *n.get_mut(k) = n.get(k).max(c.lane + 1);
        }
        for m in &self.morphers {
            n.morph = n.morph.max(m.lane + 1);
        }
        for c in &self.cameras {
            n.camera = n.camera.max(c.lane + 1);
        }
        n
    }

    /// Are its own settings legal? Raster — even, within 16…8192; fps —
    /// a divisor of 90 000 within 1…120 (the same check as for the project).
    pub fn settings_ok(&self) -> bool {
        let raster_ok = self.raster.is_none_or(|(w, h)| {
            [w, h].iter().all(|v| (16..=8192).contains(v) && v.is_multiple_of(2))
        });
        let fps_ok =
            self.fps.is_none_or(|f| (1..=120).contains(&f) && kt_time::TICK_HZ % f as i64 == 0);
        raster_ok && fps_ok
    }

    /// Reel rows top to bottom — the same rule as for the root.
    pub fn rows(&self) -> Vec<(LaneKind, u32)> {
        rows_of_tracks(&self.tracks)
    }

    /// End of the reel's content.
    pub fn end(&self) -> Tick {
        self.clips.iter().map(|c| c.start + c.duration).max().unwrap_or(Tick::ZERO)
    }

    /// Reel tracks from legacy fields (counters, `lane_order`) — on READ,
    /// one-way; then append up to the content. Names of service rows
    /// were not stored by the old format.
    pub fn canonicalize_lanes(&mut self) -> LanePerm {
        let need = self.needed();
        let perm = if self.tracks.is_empty() {
            let legacy = self.legacy();
            self.tracks = tracks_from_legacy(&legacy, need, &[], &[]);
            self.clear_legacy();
            self.reorder_rows(&legacy.lane_order)
        } else {
            self.clear_legacy();
            LanePerm::identity(LaneBases::of_seq(self))
        };
        self.ensure_tracks(LaneKind::Video, need.video.max(1));
        self.ensure_tracks(LaneKind::Audio, need.audio.max(1));
        self.ensure_tracks(LaneKind::Morph, need.morph);
        self.ensure_tracks(LaneKind::Camera, need.camera);
        perm
    }

    /// The only door for reordering reel rows — see `Project::set_lane_order`.
    pub fn reorder_rows(&mut self, order: &[(LaneKind, u32)]) -> LanePerm {
        let n = LaneBases::of_seq(self);
        let norm = normalize_lane_order(order, n.video, n.audio, n.morph, n.camera);
        let perm = LanePerm::from_rows(&norm, n);
        let old = std::mem::take(&mut self.tracks);
        self.tracks = norm
            .iter()
            .filter_map(|&(k, l)| track_index(&old, k, l).map(|i| old[i].clone()))
            .collect();
        if !perm.is_identity() {
            let to = |k: LaneKind, lane: u32| perm.map(k, lane);
            self.clips.edit_if(|c| to(lane_key(c).0, c.lane) != c.lane, |c| c.lane = to(lane_key(c).0, c.lane));
            self.morphers.edit_if(|m| to(LaneKind::Morph, m.lane) != m.lane, |m| m.lane = to(LaneKind::Morph, m.lane));
            self.cameras.edit_if(|c| to(LaneKind::Camera, c.lane) != c.lane, |c| c.lane = to(LaneKind::Camera, c.lane));
        }
        perm
    }
}

impl Reel for Project {
    fn clips(&self) -> &Events<ClipEvent> {
        &self.clips
    }
    fn rows(&self) -> Vec<(LaneKind, u32)> {
        Project::rows(self)
    }
    fn tracks(&self) -> &[Track] {
        &self.tracks
    }
    fn levels(&self) -> &[crate::loudness::Level] {
        &self.levels
    }
    fn transitions(&self) -> &Events<TransitionEvent> {
        &self.transitions
    }
    fn morphers(&self) -> &Events<MorpherEvent> {
        &self.morphers
    }
    fn cameras(&self) -> &Events<CameraEvent> {
        &self.cameras
    }
    fn foreign(&self) -> &Events<ForeignEvent> {
        &self.foreign
    }
    fn overlaps_allowed(&self) -> bool {
        self.overlap_layers
    }
    fn published(&self) -> &[PublishedParam] {
        &self.published
    }
}

impl Reel for Sequence {
    fn clips(&self) -> &Events<ClipEvent> {
        &self.clips
    }
    fn rows(&self) -> Vec<(LaneKind, u32)> {
        Sequence::rows(self)
    }
    fn tracks(&self) -> &[Track] {
        &self.tracks
    }
    fn levels(&self) -> &[crate::loudness::Level] {
        &self.levels
    }
    fn transitions(&self) -> &Events<TransitionEvent> {
        &self.transitions
    }
    fn morphers(&self) -> &Events<MorpherEvent> {
        &self.morphers
    }
    fn cameras(&self) -> &Events<CameraEvent> {
        &self.cameras
    }
    fn overlaps_allowed(&self) -> bool {
        self.overlap_layers
    }
    fn published(&self) -> &[PublishedParam] {
        &self.published
    }
    fn multicam(&self) -> Option<&crate::multicam::Multicam> {
        self.multicam.as_ref()
    }
}

/// What `ClipEvent.media` points to — the ONLY answer to the question
/// “file or reel” (R.50, item 378). Introduced after the pattern of `lane_key`:
/// a mapping written out in six places sooner or later drifts apart.
pub enum Source<'a> {
    File(&'a MediaRef),
    Seq(&'a Sequence),
}

/// A foreign OTIO construct that we do not render (unknown schema,
/// nested Stack, disabled clip) — a grey placeholder (R.24 item 5).
/// It takes a place on the track (takes part in the overlap check); it can be deleted
/// (undo works), but cannot be moved: the raw data is written back untouched.
/// `key` — the key of the raw JSON in Retained (kt-otio).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ForeignEvent {
    pub key: u64,
    pub kind: ClipKind,
    pub lane: u32,
    pub start: Tick,
    pub duration: Tick,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Project {
    pub format_version: u32,
    pub settings: ProjectSettings,
    pub media: Vec<MediaRef>,
    pub clips: Events<ClipEvent>,
    /// Markers (sorted by time, no duplicates). A marker may have a
    /// name (item 1 of round 10); old projects with an array of numbers are read as they are.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub markers: Vec<Marker>,
    /// The selected timeline region (outside the undo history, as in the old editor).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub region: Option<Region>,
    /// Loop over the region (outside undo).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub loop_enabled: bool,
    /// TRACKS — objects top to bottom (R.62, change B): the vector order =
    /// row order; the event number = rank among the tracks of its kind.
    /// Empty tracks are full-fledged. On load they are appended upward up to
    /// max(lane of the content)+1 and not fewer than one video and one audio.
    /// Counters and `lane_order` of earlier rounds are `legacy_*`, read-only
    /// access.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tracks: Vec<Track>,
    #[serde(default, rename = "video_lanes", skip_serializing)]
    pub legacy_video_lanes: u32,
    #[serde(default, rename = "audio_lanes", skip_serializing)]
    pub legacy_audio_lanes: u32,
    #[serde(default, rename = "morph_lanes", skip_serializing)]
    pub legacy_morph_lanes: u32,
    #[serde(default, rename = "lane_order", skip_serializing)]
    pub legacy_lane_order: Vec<(LaneKind, u32)>,
    /// Morph events. Applied to clips in `effective_clips()`.
    #[serde(default, skip_serializing_if = "Events::is_empty")]
    pub morphers: Events<MorpherEvent>,
    /// Transitions at clip joins (R.24: a crossfade is an explicit object, not an
    /// overlap).
    #[serde(default, skip_serializing_if = "Events::is_empty")]
    pub transitions: Events<TransitionEvent>,
    /// Placeholders for foreign OTIO constructs (they appear only from import).
    #[serde(default, skip_serializing_if = "Events::is_empty")]
    pub foreign: Events<ForeignEvent>,
    /// Nested reels (R.50, item 378). Empty — the project is flat, and ALL
    /// fast paths (validate, effective_clips, the format writer)
    /// remain exactly as before: GOLDEN and byte-level stability
    /// of files without nesting rest on this.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sequences: Vec<Sequence>,
    /// Editor viewport state (item 13, v1 port: timelineViewStartMs/
    /// zoomLevel/cursorMs). Outside the undo history (like region); old files
    /// without the section are read as None.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ui: Option<UiState>,
    /// Layering clips on one track (R.28, the user's decision:
    /// “a project option that allows several events of one
    /// track to be layered at the same time… turn it on by default”). When on, overlaps
    /// are legal and sound as in v1 (equal-power for two, 1/N for 3+); dragging over
    /// cuts NOTHING. When off — the former R.24 invariant: clips
    /// of one (kind, lane) do not overlap.
    #[serde(default = "default_true")]
    pub overlap_layers: bool,
    /// A trim STRETCHES the animation together with the event (R.40, the user's
    /// decision: “Well, it could be made NOT the default behaviour
    /// yes”). OFF by default, and that is the main point: the keyframe stays on its own
    /// frame of the material, wherever the event edge travels — exactly what
    /// the user asked for (“how to make it NOT slide
    /// anywhere, even if I move the left edge left or right”).
    ///
    /// The enabled option is needed for another way of working — “animation from
    /// the start of the event”: then the keyframe's share within the event is preserved, and
    /// the material frame under it changes.
    #[serde(default, skip_serializing_if = "is_false")]
    pub trim_stretches_auto: bool,
    /// Editing length of the timeline when it is LONGER than the material: foreign files
    /// set it with a trailing Gap after the last clip (the user's decision
    /// of R.25 — “keep the length, render to the end”, otherwise
    /// saving silently shortened someone else's edit). None — length by clips.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub timeline_end: Option<Tick>,
    #[serde(default, rename = "camera_lanes", skip_serializing)]
    pub legacy_camera_lanes: u32,
    /// Camera events. The active one at time t is chosen by `active_camera_at`.
    #[serde(default, skip_serializing_if = "Events::is_empty")]
    pub cameras: Events<CameraEvent>,
    /// Named areas “time × tracks” (R.35 item 2): a selection frame
    /// saved under a name. The morpher refers to them BY NAME.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub areas: Vec<MarkedArea>,
    /// PUBLIC parameters of the REEL whose content is currently standing in
    /// the root's place (R.59, stage 3).
    ///
    /// The field is here and on `Sequence` alike, for the same reason as
    /// why `morphers`, `cameras` and `lane_order` live here: entering
    /// a reel is done by SWAPPING its content (`swap_reel`), and the command
    /// edits the reel you are standing in, without knowing about nesting at all.
    /// The real root's set is always empty: the root is an instance of nothing.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub published: Vec<PublishedParam>,
    /// The loudness the document is mixed for (loudness-norms). Not written at its default.
    #[serde(default, skip_serializing_if = "LoudnessTarget::is_default")]
    pub loudness: LoudnessTarget,
    /// The stage on the master; `None` — none, and the sound is byte for byte what it was.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub program: Option<ProgramStage>,
    /// The computed levels of the root's events and tracks (program-loudness-levels D10); the
    /// person's parts are the events' and tracks' own `gain_db` fields and stay out of this list.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub levels: Vec<crate::loudness::Level>,
    /// Auto-level loudness (D12): off — nothing computed is heard; a project that was never
    /// switched on sounds exactly as before it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub auto_level: bool,
    /// The person's own roles with their colours (auto-ducking-by-role D3); the built-ins are
    /// `roles::BUILTIN_ROLES` and need no entry — a role on a thing is its NAME, so a palette
    /// entry may come and go without moving what is marked. Not written while empty.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub roles: Vec<crate::roles::RoleDef>,
}

fn default_true() -> bool {
    true
}

fn is_zero_f64(v: &f64) -> bool {
    *v == 0.0
}

fn is_zero_u32(v: &u32) -> bool {
    *v == 0
}

/// Morpher (R.35): an opaque “patch” on the purple morph track —
/// a LAYER, not a mark. It acts where its block covers the target
/// (`timed`), and by default — on everything BELOW its row.
///
/// Before R.35 it was a “patch on a frozen list of targets, entirely and outside
/// time”: `start`/`duration` only positioned the block. Files of that
/// era are read with `timed = false` and rendered exactly as
/// before (`migrate_legacy_morpher`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MorpherEvent {
    pub id: MorphId,
    /// Index of the morph track (0..morph_lanes).
    pub lane: u32,
    pub start: Tick,
    pub duration: Tick,
    /// What it covers. Default — “everything below the morpher row”.
    #[serde(default, skip_serializing_if = "MorphTargets::is_default")]
    pub targets: MorphTargets,
    /// What it does: replaces the source AND the effect chain — one event
    /// carries both (before R.35 these were mutually exclusive `MorphKind`).
    /// `alias = "kind"` — input of old files.
    #[serde(
        rename = "patch",
        alias = "kind",
        default,
        skip_serializing_if = "MorphPatch::is_empty"
    )]
    pub patch: MorphPatch,
    /// Switch for the whole event (R.33). A disabled morpher does not
    /// apply to targets, but lives on the track and is switched on as it was.
    #[serde(default = "default_true", skip_serializing_if = "is_true")]
    pub enabled: bool,
    /// The action is limited to the block's WINDOW (default, R.35 item 1: “if we play them —
    /// then we morph them too”). `false` — the former semantics:
    /// the patch applies to the targets entirely, the block's time affects nothing.
    #[serde(default = "default_true", skip_serializing_if = "is_true")]
    pub timed: bool,
    /// Layer blend strength 0..1 (R.38 item 12: “the morpher has no way to
    /// apply fade and opacity”). 1.0 — the layer acts fully, and this is
    /// the former path BYTE-FOR-BYTE: the blend slot does not appear at all.
    #[serde(default = "default_one", skip_serializing_if = "is_one")]
    pub strength: f64,
    /// Ramp-in and ramp-out of the strength at the block edges. Zero — hard edges.
    #[serde(default, skip_serializing_if = "tick_is_zero")]
    pub fade_in: Tick,
    #[serde(default, skip_serializing_if = "tick_is_zero")]
    pub fade_out: Tick,
}

fn is_true(v: &bool) -> bool {
    *v
}

/// What the morpher covers (R.35). Space and time are separated:
/// `Below`/`Clips` choose the SPACE (the window is taken from the block),
/// `Marks`/`Areas` — named ranges and areas (R.35 item 2).
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[serde(tag = "on", rename_all = "snake_case")]
pub enum MorphTargets {
    /// Everything BELOW the morpher row in track order (adjustment layer).
    #[default]
    Below,
    /// A list frozen at creation — the former behaviour.
    Clips { ids: Vec<ClipId> },
    /// Named range markers: the windows are taken from them.
    Marks { names: Vec<String> },
    /// Named areas (time × tracks).
    Areas { names: Vec<String> },
}

impl MorphTargets {
    pub fn is_default(&self) -> bool {
        matches!(self, MorphTargets::Below)
    }

    /// Frozen ids — empty for all modes except `Clips`.
    pub fn clip_ids(&self) -> &[ClipId] {
        match self {
            MorphTargets::Clips { ids } => ids,
            _ => &[],
        }
    }

    /// Frozen ids for editing (RemoveClip/Split keep them alive).
    pub fn clip_ids_mut(&mut self) -> Option<&mut Vec<ClipId>> {
        match self {
            MorphTargets::Clips { ids } => Some(ids),
            _ => None,
        }
    }
}

/// A manual `Deserialize`: files before R.35 carry a BARE array of ids
/// (`"targets": [1, 2]`) — it is read as `Clips`. Precedent — `Marker`.
impl<'de> Deserialize<'de> for MorphTargets {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        #[serde(tag = "on", rename_all = "snake_case")]
        enum Tagged {
            Below,
            Clips { ids: Vec<ClipId> },
            Marks { names: Vec<String> },
            Areas { names: Vec<String> },
        }
        #[derive(Deserialize)]
        #[serde(untagged)]
        enum Repr {
            Legacy(Vec<ClipId>),
            Tagged(Tagged),
        }
        Ok(match Repr::deserialize(d)? {
            Repr::Legacy(ids) => MorphTargets::Clips { ids },
            Repr::Tagged(Tagged::Below) => MorphTargets::Below,
            Repr::Tagged(Tagged::Clips { ids }) => MorphTargets::Clips { ids },
            Repr::Tagged(Tagged::Marks { names }) => MorphTargets::Marks { names },
            Repr::Tagged(Tagged::Areas { names }) => MorphTargets::Areas { names },
        })
    }
}

/// What the morpher does to a target. All fields — “do nothing” by
/// default, so an empty patch is not serialized at all.
///
/// Source replacement and the effect chain live TOGETHER (R.35 item 3: “in the ui
/// of the morpher, merge them”) — in the interface this is one fx strip, where
/// the replacement is drawn as the first purple slot.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct MorphPatch {
    /// `None` = do not change the source (only shift the entry point).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub media: Option<MediaId>,
    /// Shift of source_in (ticks); applied if `absolute` is not set.
    #[serde(default, skip_serializing_if = "tick_is_zero")]
    pub source_in_delta: Tick,
    /// Absolute source_in — takes priority over delta.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub absolute_source_in: Option<Tick>,
    /// Switch of the morph slot: the replacement settings are intact, but it does not
    /// act (the checkbox of the purple slot).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub src_off: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub video_fx: Vec<FxInstance>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub audio_fx: Vec<FxInstance>,
    /// Slot switches, parallel to their chains.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub video_bypass: Vec<bool>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub audio_bypass: Vec<bool>,
    /// Parameter curves of the layer (R.38 item 13: “for the morpher I cannot set
    /// effect automation”). Parallel to their chains, as are the
    /// switches.
    ///
    /// **Domain — the morpher BLOCK's time, 0..duration.** A morpher has no
    /// material: it is a layer of edits, not an event with a source. The same
    /// domain as the camera and the transition, and the same rule that R.37 set
    /// for events: “the time span cut out by this element”.
    /// In `apply_to` the keys are recalculated into the TARGET's material.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub video_auto: Vec<Vec<ParamCurve>>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub audio_auto: Vec<Vec<ParamCurve>>,
    /// The two chains' wiring (fx-graph-dag D6), as `ClipEvent::fx_in`: the patch's Source is the
    /// target's Output; spliced, the inputs are offset by the target's length.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub video_in: Vec<crate::fx_graph::SlotInputs>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub audio_in: Vec<crate::fx_graph::SlotInputs>,
}

/// Manual `Deserialize`: accepts three forms — the flat one (R.35) and both
/// old ones (`{"Replace": …}` / `{"EffectBatch": …}`), because before R.35
/// it was an externally tagged enum `MorphKind`.
impl<'de> Deserialize<'de> for MorphPatch {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        enum Legacy {
            Replace {
                #[serde(default)]
                media: Option<MediaId>,
                #[serde(default)]
                source_in_delta: Tick,
                #[serde(default)]
                absolute_source_in: Option<Tick>,
            },
            EffectBatch {
                #[serde(default)]
                video_fx: Vec<FxInstance>,
                #[serde(default)]
                audio_fx: Vec<FxInstance>,
                #[serde(default)]
                video_bypass: Vec<bool>,
                #[serde(default)]
                audio_bypass: Vec<bool>,
            },
        }
        #[derive(Deserialize)]
        struct Flat {
            #[serde(default)]
            media: Option<MediaId>,
            #[serde(default)]
            source_in_delta: Tick,
            #[serde(default)]
            absolute_source_in: Option<Tick>,
            #[serde(default)]
            src_off: bool,
            #[serde(default)]
            video_fx: Vec<FxInstance>,
            #[serde(default)]
            audio_fx: Vec<FxInstance>,
            #[serde(default)]
            video_bypass: Vec<bool>,
            #[serde(default)]
            audio_bypass: Vec<bool>,
            #[serde(default)]
            video_auto: Vec<Vec<ParamCurve>>,
            #[serde(default)]
            audio_auto: Vec<Vec<ParamCurve>>,
            // the two chains' wiring (fx-graph-dag D6) — and with it the slots' sources (second-source-input):
            // the reader dropped them, so a branched or sourced patch lost its wiring on every reopen
            #[serde(default)]
            video_in: Vec<crate::fx_graph::SlotInputs>,
            #[serde(default)]
            audio_in: Vec<crate::fx_graph::SlotInputs>,
        }
        #[derive(Deserialize)]
        #[serde(untagged)]
        enum Repr {
            Legacy(Legacy),
            Flat(Flat),
        }
        Ok(match Repr::deserialize(d)? {
            Repr::Legacy(Legacy::Replace { media, source_in_delta, absolute_source_in }) => {
                MorphPatch { media, source_in_delta, absolute_source_in, ..Default::default() }
            }
            Repr::Legacy(Legacy::EffectBatch {
                video_fx,
                audio_fx,
                video_bypass,
                audio_bypass,
            }) => {
                MorphPatch { video_fx, audio_fx, video_bypass, audio_bypass, ..Default::default() }
            }
            Repr::Flat(f) => MorphPatch {
                media: f.media,
                source_in_delta: f.source_in_delta,
                absolute_source_in: f.absolute_source_in,
                src_off: f.src_off,
                video_fx: f.video_fx,
                audio_fx: f.audio_fx,
                video_bypass: f.video_bypass,
                audio_bypass: f.audio_bypass,
                video_auto: f.video_auto,
                audio_auto: f.audio_auto,
                audio_in: f.audio_in,
                video_in: f.video_in,
            },
        })
    }
}

impl MorphPatch {
    /// An empty patch does nothing — such a one is not serialized.
    pub fn is_empty(&self) -> bool {
        self.media.is_none()
            && self.source_in_delta.0 == 0
            && self.absolute_source_in.is_none()
            && self.video_fx.is_empty()
            && self.audio_fx.is_empty()
            // curves without slots are impossible, but an “empty” patch is NOT
            // serialized — they cannot be silently lost (R.38)
            && self.video_auto.iter().all(|a| a.is_empty())
            && self.audio_auto.iter().all(|a| a.is_empty())
    }

    /// Does the patch change THIS clip. The answer “no” is a reason not to cut it
    /// at all: a layer with video effects alone must not touch the audio under
    /// it (let alone leave a seam on it).
    pub fn affects(&self, c: &ClipEvent) -> bool {
        self.replaces_source() || !self.chain_for(c.kind).is_empty()
    }

    /// Does the patch chain pull TIME for a clip of this kind.
    ///
    /// It is asked where it is decided whether to CUT the target: a warp cannot be “blended
    /// back” by a strength slot — it changes not a value but how much material
    /// is consumed, and acts on the whole clip, no matter how you dim it.
    pub fn warps_time_for(&self, kind: ClipKind) -> bool {
        self.chain_for(kind).iter().any(|f| f.warps_time())
    }

    /// Does the patch replace the source (taking the morph-slot switch into account).
    pub fn replaces_source(&self) -> bool {
        !self.src_off
            && (self.media.is_some()
                || self.absolute_source_in.is_some()
                || self.source_in_delta.0 != 0)
    }

    /// The halves of simulated devices a patch written before fx-graph rendered without holding
    /// them: the n-th ENABLED paired slot of the other kind gave its counterpart, with its curves,
    /// unless this side already held an n-th one itself. Since fx-graph D2 a patch holds both halves
    /// as slots (`model::sync_pairs_in_patch`); this is the old derivation, read only by
    /// `materialize_pairs`, so an old project renders as before. One difference, on purpose: a half
    /// the patch held switched off by hand stays the held one (the old code derived a second,
    /// enabled half beside it — the defect), so such a layer now plays the device's sound off.
    fn legacy_derived_pairs(&self, kind: ClipKind) -> Vec<(FxInstance, Vec<ParamCurve>)> {
        let reg = crate::plugin_slot::registry();
        let (own, other, other_off, other_auto) = match kind {
            ClipKind::Video => (&self.video_fx, &self.audio_fx, &self.audio_bypass, &self.audio_auto),
            ClipKind::Audio => (&self.audio_fx, &self.video_fx, &self.video_bypass, &self.video_auto),
        };
        let count = |fx: &[FxInstance], id: &str| {
            fx.iter().filter(|f| matches!(f, FxInstance::Plugin(p) if p.id == id)).count()
        };
        let mut seen: Vec<(String, usize)> = Vec::new();
        let mut out = Vec::new();
        for (i, f) in other.iter().enumerate() {
            if other_off.get(i).copied().unwrap_or(false) {
                continue;
            }
            let FxInstance::Plugin(p) = f else { continue };
            let Some(here) = reg.counterpart(&p.id) else { continue };
            let n = match seen.iter_mut().find(|(id, _)| id == here) {
                Some((_, n)) => {
                    *n += 1;
                    *n
                }
                None => {
                    seen.push((here.to_string(), 1));
                    1
                }
            };
            // a half this side holds SWITCHED OFF counts as held: the old derivation put an enabled
            // one beside it (the defect of kkt-26.11.18b U3), and re-deriving it on every read would
            // turn the switch back on after a save
            if n <= count(own, here) {
                continue;
            }
            let Some(mut slot) = crate::plugin_slot::PluginSlot::new(kt_plugin_api::Family::Fx, here) else { continue };
            slot.take_rows(p);
            out.push((FxInstance::Plugin(slot), other_auto.get(i).cloned().unwrap_or_default()));
        }
        out
    }

    /// Gives a patch read from an older file the halves it used to derive (fx-graph D2): each
    /// derived half is appended to its chain with its curves, where `chain_for` appended it, so the
    /// render does not move; the next edit of the layer aligns the halves by the one rule.
    pub fn materialize_pairs(&mut self) {
        let to_audio = self.legacy_derived_pairs(ClipKind::Audio);
        let to_video = self.legacy_derived_pairs(ClipKind::Video);
        for (chain, auto, add) in [
            (&mut self.audio_fx, &mut self.audio_auto, to_audio),
            (&mut self.video_fx, &mut self.video_auto, to_video),
        ] {
            for (f, curves) in add {
                chain.push(f);
                auto.resize(chain.len(), Vec::new());
                if let Some(last) = auto.last_mut() {
                    *last = curves;
                }
            }
            while auto.last().is_some_and(|v| v.is_empty()) {
                auto.pop();
            }
        }
    }

    /// ENABLED effects of the patch for a clip of this kind. A disabled slot
    /// is simply not appended: the clip has its own bypass numbering, and
    /// they must not be mixed.
    pub fn chain_for(&self, kind: ClipKind) -> Vec<FxInstance> {
        let (fx, off) = match kind {
            ClipKind::Video => (&self.video_fx, &self.video_bypass),
            ClipKind::Audio => (&self.audio_fx, &self.audio_bypass),
        };
        let mut out: Vec<FxInstance> = fx
            .iter()
            .enumerate()
            .filter(|(i, _)| !off.get(*i).copied().unwrap_or(false))
            .map(|(_, f)| f.clone())
            .collect();
        // The TIME WARP goes to BOTH kinds (R.37 item 2). It lives in
        // `audio_fx` — its canonical home there, `merge_chains`/
        // `split_chains` in the UI rest on this — but it is not a pixel filter,
        // but a rule for choosing the source frame. Without this the layer would slow
        // the sound and not the picture: a desync that nobody asked for.
        // the other half of each simulated device is a slot of the patch itself (fx-graph D2): a
        // layer's VHS Tape sound is in `audio_fx`, with its own bypass
        if kind == ClipKind::Video {
            // a warp in an arm of the sound's graph is that arm's, not the layer's speed
            let own = |i: usize| crate::fx_graph::is_whole(&self.audio_in, self.audio_fx.len(), i);
            out.extend(
                self.audio_fx
                    .iter()
                    .enumerate()
                    .filter(|(i, f)| {
                        f.warps_time() && !self.audio_bypass.get(*i).copied().unwrap_or(false) && own(*i)
                    })
                    .map(|(_, f)| f.clone()),
            );
        } else {
            // The LAYER STRENGTH goes to the sound too (R.38 item 12, the decision “video and
            // audio at once”). It lives in `video_fx` — its canonical
            // home there — but it must attenuate both kinds.
            out.extend(
                self.video_fx
                    .iter()
                    .enumerate()
                    .filter(|(i, f)| {
                        f.is_layer_mix() && !self.video_bypass.get(*i).copied().unwrap_or(false)
                    })
                    .map(|(_, f)| f.clone()),
            );
        }
        out
    }

    /// The wiring in the same order in which `chain_for` hands out the slots (fx-graph-dag D6): a
    /// disabled slot's readers read its input; the other lane's warp or strength slots at the tail
    /// are the line.
    pub fn in_for(&self, kind: ClipKind) -> Vec<crate::fx_graph::SlotInputs> {
        let (fx, off, fx_in) = match kind {
            ClipKind::Video => (&self.video_fx, &self.video_bypass, &self.video_in),
            ClipKind::Audio => (&self.audio_fx, &self.audio_bypass, &self.audio_in),
        };
        crate::fx_graph::without(fx_in, fx.len(), |i| off.get(i).copied().unwrap_or(false))
    }

    /// The curves in the same order in which `chain_for` hands out the slots:
    /// disabled ones skipped, for video at the tail — the warp slots from audio.
    /// If the order diverged, the curve would shift onto another effect.
    pub fn auto_for(&self, kind: ClipKind) -> Vec<Vec<ParamCurve>> {
        let (fx, off, auto) = match kind {
            ClipKind::Video => (&self.video_fx, &self.video_bypass, &self.video_auto),
            ClipKind::Audio => (&self.audio_fx, &self.audio_bypass, &self.audio_auto),
        };
        let pick = |i: usize| auto.get(i).cloned().unwrap_or_default();
        let mut out: Vec<Vec<ParamCurve>> = fx
            .iter()
            .enumerate()
            .filter(|(i, _)| !off.get(*i).copied().unwrap_or(false))
            .map(|(i, _)| pick(i))
            .collect();
        if kind == ClipKind::Video {
            // a warp in an arm of the sound's graph is that arm's, not the layer's speed
            let own = |i: usize| crate::fx_graph::is_whole(&self.audio_in, self.audio_fx.len(), i);
            out.extend(
                self.audio_fx
                    .iter()
                    .enumerate()
                    .filter(|(i, f)| {
                        f.warps_time() && !self.audio_bypass.get(*i).copied().unwrap_or(false) && own(*i)
                    })
                    .map(|(i, _)| self.audio_auto.get(i).cloned().unwrap_or_default()),
            );
        } else {
            out.extend(
                self.video_fx
                    .iter()
                    .enumerate()
                    .filter(|(i, f)| {
                        f.is_layer_mix() && !self.video_bypass.get(*i).copied().unwrap_or(false)
                    })
                    .map(|(i, _)| self.video_auto.get(i).cloned().unwrap_or_default()),
            );
        }
        out
    }

    /// All media held by the patch (guard `RemoveMedia`).
    pub fn media_refs(&self) -> impl Iterator<Item = MediaId> + '_ {
        self.media.into_iter()
    }

    /// Apply the patch to a copy of the clip (v1 applyMorpherPatchToClipCopy).
    /// There is deliberately no upper clamp of source_in by the source duration:
    /// the model does not know media durations (no FFmpeg in kt-model);
    /// reading past the source end, the engine returns silence / the last frame.
    /// `anchor` — the start of the morpher block on the timeline, `frame_step` — the step
    /// of a project frame: by them the layer's keys are converted from BLOCK time into
    /// the target's material by the same mapping as everything else
    /// (`clip_material_at` accounts for reverse).
    /// `block` is the layer's own length: its formula layers play in that time (found-defects 838).
    pub fn apply_to(&self, c: &mut ClipEvent, anchor: Tick, block: Tick, frame_step: i64) {
        if self.replaces_source() {
            if let Some(m) = self.media {
                // A source replacement changes the MEDIA, while generator values are
                // a property of the event on a SPECIFIC medium (R.59, stage 2).
                // The patch does not carry them and cannot invent them, so the target
                // stays without them: the source address degenerates to `media`,
                // and the frame is taken from the shared source of the kind — the same one that
                // the bin draws. Had we invented values, the layer would draw
                // “someone else's title”, and that is silent corruption.
                if c.media != m {
                    c.r#gen = None;
                    c.gen_auto.clear();
                }
                c.media = m;
            }
            let was = c.source_in;
            c.source_in = match self.absolute_source_in {
                Some(abs) => Tick(abs.0.max(0)),
                None => Tick((c.source_in + self.source_in_delta).0.max(0)),
            };
            // THE ANCHOR AND THE KEYS MOVE BY ONE DELTA (R.43, item 300) — the same
            // rule as for `clip_slice`.
            //
            // A keyframe is glued to the material (t212), and this holds while the material
            // is the SAME: trimming hides and reveals keys, a cut splits the curve.
            // A source replacement changes the coordinate system itself, and the curve
            // left in the old one slides out of the event window entirely: it
            // is clamped by the last key and looks like “the effect stopped
            // applying”. For the user `source_in` moved from 47.0 s to
            // 99.0 s with keys at 47.0..59.6 s — pan3d became
            // identical (rot_y = rot_z = 0).
            let shift = c.source_in - was;
            shift_curves(c, shift);
        }
        let add = self.chain_for(c.kind);
        if add.is_empty() {
            return;
        }
        // The master switch turns off the EVENT's chain, not the layer above it
        // (R.35): its own chain slides out entirely, the layer's effects apply.
        // Otherwise a disabled event chain would silently kill a layer
        // that has no relation to it at all.
        if c.fx_off {
            c.fx.clear();
            c.fx_bypass.clear();
            c.fx_auto.clear();
            c.fx_in.clear();
            c.fx_off = false;
        }
        // fx_bypass shorter than the chain = the appended slots are enabled
        // (active_fx treats a missing flag as false)
        let auto = self.auto_for(c.kind);
        // the patch's graph follows its target's Output (fx-graph-dag D6)
        let (n0, m) = (c.fx.len(), add.len());
        crate::fx_graph::splice(&mut c.fx_in, n0, &self.in_for(c.kind), m);
        c.fx.extend(add);
        // layer curves (R.38 item 13) — in the target's MATERIAL domain: the layer has its own
        // time (0..duration of the block), the event has the material, and the engine
        // samples exactly the material
        if auto.iter().any(|a| !a.is_empty()) {
            c.fx_auto.resize(c.fx.len(), Vec::new());
            let base = c.fx.len() - auto.len();
            let here = (c.start - anchor, c.start + c.duration - anchor);
            for (j, curves) in auto.into_iter().enumerate() {
                c.fx_auto[base + j] = curves
                    .into_iter()
                    .map(|mut cur| {
                        crate::links::resolve_layer_over(&mut cur, block, here, frame_step);
                        for k in &mut cur.keys {
                            k.t = crate::clip_material_at(
                                c.source_in,
                                c.start,
                                c.duration,
                                c.reversed,
                                frame_step,
                                Tick(anchor.0 + k.t.0),
                            );
                        }
                        cur.keys.sort_by_key(|k| k.t.0);
                        cur
                    })
                    .collect();
            }
        }
    }
}

/// The reel's transitions with their formula layers resolved over the window (found-defects 838).
fn resolved_transitions(reel: &dyn Reel, frame_step: i64) -> std::borrow::Cow<'_, Events<TransitionEvent>> {
    let all = reel.transitions();
    if all.iter().all(|t| t.auto.iter().all(|c| c.source.is_keys())) {
        return std::borrow::Cow::Borrowed(all);
    }
    let by_id = Indexed::new(reel);
    let mut out = all.clone();
    for (i, t) in all.iter().enumerate() {
        let Some(w) = t.window(&by_id) else { continue };
        if let Some(auto) = crate::links::resolve_layers(&t.auto, w.len(), frame_step) {
            out[i].auto = auto;
        }
    }
    std::borrow::Cow::Owned(out)
}

/// The reel's cameras with their formula layers resolved over the event (found-defects 838).
fn resolved_cameras(reel: &dyn Reel, frame_step: i64) -> std::borrow::Cow<'_, Events<CameraEvent>> {
    let all = reel.cameras();
    if all.iter().all(|c| c.auto.iter().all(|x| x.source.is_keys())) {
        return std::borrow::Cow::Borrowed(all);
    }
    let mut out = all.clone();
    for (i, c) in all.iter().enumerate() {
        if let Some(auto) = crate::links::resolve_layers(&c.auto, c.duration, frame_step) {
            out[i].auto = auto;
        }
    }
    std::borrow::Cow::Owned(out)
}

impl MorpherEvent {
    /// Is a blend slot needed: the strength is below one or there are fades.
    /// At the defaults (1.0 and zeros) there is NO slot — the path is byte-for-byte the former one, and
    /// GOLDEN_VIDEO and GOLDEN_AUDIO rest on this.
    pub fn mixes(&self) -> bool {
        self.strength < 1.0 || self.fade_in.0 > 0 || self.fade_out.0 > 0
    }

    /// Is a blend slot needed TAKING THE GATE INTO ACCOUNT (R.55, C2).
    ///
    /// `gate` — the windows in which the layer ACTS, in timeline coordinates,
    /// already intersected with the target's body. If the gate covers the body entirely,
    /// the answer is the former one (`mixes`) and the path stays byte-for-byte: at the defaults
    /// there is no slot, and GOLDEN_VIDEO and GOLDEN_AUDIO rest on this.
    pub fn mixes_on(&self, gate: &[TickRange], body: TickRange) -> bool {
        self.mixes() || !covers_whole(gate, body)
    }

    /// Strength curve in the BLOCK domain with GATES (R.55, C2).
    ///
    /// The gate is the “by time” for a layer that does NOT CUT the target:
    /// outside the window the strength is zero, inside it is the ordinary strength with fades. The step
    /// is built from two keys on ADJACENT ticks: on one tick
    /// `dedup_by_key` would collapse them into one, and instead of a step we would get
    /// a ramp over the whole body.
    ///
    /// A key beyond the edge of the body is not placed: `clip_material_at` clamps the edges, and
    /// two keys would collapse into one tick with DIFFERENT values. Where
    /// the gate runs up against the edge of the body there is nothing to fade — the layer acts
    /// right from the edge.
    pub fn mix_curve_on(&self, gate: &[TickRange], body: TickRange) -> Option<ParamCurve> {
        if covers_whole(gate, body) {
            return self.mix_curve();
        }
        let d = self.duration.0.max(1);
        let fi = self.fade_in.0.clamp(0, d);
        let fo = self.fade_out.0.clamp(0, d - fi);
        let s = self.strength;
        // strength at a TIMELINE point from the block's fades (without gates)
        let fade_at = |t: i64| -> f64 {
            let x = t - self.start.0;
            if fi > 0 && x < fi {
                s * (x.clamp(0, fi) as f64 / fi as f64)
            } else if fo > 0 && x > d - fo {
                s * ((d - x).clamp(0, fo) as f64 / fo as f64)
            } else {
                s
            }
        };
        let mut keys: Vec<AutoKey> = Vec::with_capacity(gate.len() * 4 + 2);
        let mut push = |t: i64, v: f64| keys.push(AutoKey::at(Tick(t - self.start.0), v));
        for w in gate {
            if w.start > body.start {
                push(w.start.0 - 1, 0.0);
            }
            push(w.start.0, fade_at(w.start.0));
            // fade breakpoints falling INSIDE the window
            for brk in [self.start.0 + fi, self.start.0 + d - fo] {
                if brk > w.start.0 && brk < w.end.0 {
                    push(brk, fade_at(brk));
                }
            }
            push(w.end.0, fade_at(w.end.0));
            if w.end < body.end {
                push(w.end.0 + 1, 0.0);
            }
        }
        keys.sort_by_key(|k| k.t.0);
        keys.dedup_by_key(|k| k.t.0);
        (!keys.is_empty()).then(|| ParamCurve {
            param: "amount".into(),
            keys: AutoKey::linear(keys),
            source: Default::default(),
        })
    }

    /// Strength curve in the BLOCK domain: 0 at the very edge, `strength` on the plateau.
    /// `None` — there are no fades; the base slot value is enough.
    pub fn mix_curve(&self) -> Option<ParamCurve> {
        if self.fade_in.0 <= 0 && self.fade_out.0 <= 0 {
            return None;
        }
        let d = self.duration.0.max(1);
        // fades do not overlap each other: the sum is clamped to the block's length
        let fi = self.fade_in.0.clamp(0, d);
        let fo = self.fade_out.0.clamp(0, d - fi);
        let s = self.strength;
        let mut keys = Vec::with_capacity(4);
        if fi > 0 {
            keys.push(AutoKey::at(Tick(0), 0.0));
        }
        keys.push(AutoKey::at(Tick(fi), s));
        keys.push(AutoKey::at(Tick(d - fo), s));
        if fo > 0 {
            keys.push(AutoKey::at(Tick(d), 0.0));
        }
        keys.dedup_by_key(|k| k.t.0);
        Some(ParamCurve {
            param: "amount".into(),
            keys: AutoKey::linear(keys),
            source: Default::default(),
        })
    }

    /// Apply the layer to a piece of the target: the patch plus the STRENGTH slot (R.38 item 12).
    ///
    /// Strength is the last slot of the chain: it mixes the chain's INPUT with its
    /// result, so it must come after everything the layer does.
    pub fn apply_to(&self, c: &mut ClipEvent, frame_step: i64, gate: &[TickRange]) {
        let body = TickRange::new(c.start, c.start + c.duration);
        self.patch.apply_to(c, self.start, self.duration, frame_step);
        if !self.mixes_on(gate, body) {
            return;
        }
        // from which slot the contribution of THIS layer exactly starts
        let from = c.fx.len().saturating_sub(self.patch.chain_for(c.kind).len()) as u32;
        let mut mix = FxInstance::LayerMix { amount: self.strength, from };
        mix.set_param("amount", self.strength);
        let curve = self.mix_curve_on(gate, body).map(|mut cur| {
            for k in &mut cur.keys {
                k.t = crate::clip_material_at(
                    c.source_in,
                    c.start,
                    c.duration,
                    c.reversed,
                    frame_step,
                    Tick(self.start.0 + k.t.0),
                );
            }
            cur.keys.sort_by_key(|k| k.t.0);
            cur
        });
        c.fx.push(mix);
        c.fx_auto.resize(c.fx.len(), Vec::new());
        if let Some(cur) = curve {
            let last = c.fx.len() - 1;
            c.fx_auto[last] = vec![cur];
        }
    }

    /// All media held by the morpher.
    pub fn media_refs(&self) -> impl Iterator<Item = MediaId> + '_ {
        self.patch.media_refs()
    }

    /// The block's window on the timeline.
    pub fn window(&self) -> TickRange {
        TickRange::new(self.start, self.start + self.duration)
    }

    /// Is this clip a target. `Below` is the default: everything BELOW the row
    /// of the morpher in track order (adjustment layer); `Marks`/`Areas` —
    /// named ranges and areas (R.35 item 2), which also define the WINDOWS.
    pub fn covers(&self, c: &ClipEvent, rows: &[(LaneKind, u32)]) -> bool {
        match &self.targets {
            MorphTargets::Clips { ids } => ids.contains(&c.id),
            MorphTargets::Below => {
                let mine = rows.iter().position(|&k| k == (LaneKind::Morph, self.lane));
                let his = rows.iter().position(|&k| k == lane_key(c));
                matches!((mine, his), (Some(a), Some(b)) if b > a)
            }
            // the reference is resolved by `ref_windows`: a dead reference = an empty
            // set, not an error (the file does not lose it)
            MorphTargets::Marks { .. } | MorphTargets::Areas { .. } => true,
        }
    }

    /// Windows of named references, bounded by the clip's body. Empty — the mode
    /// is not reference-based or the references lead nowhere.
    pub fn ref_windows(&self, c: &ClipEvent, p: &Project) -> Vec<TickRange> {
        let body = TickRange::new(c.start, c.start + c.duration);
        let key = lane_key(c);
        let ranges: Vec<TickRange> = match &self.targets {
            MorphTargets::Marks { names } => {
                names.iter().filter_map(|n| p.named_range(n)).collect()
            }
            MorphTargets::Areas { names } => names
                .iter()
                .filter_map(|n| p.area(n))
                .filter(|a| a.covers_lane(key))
                .map(|a| a.range())
                .collect(),
            _ => return Vec::new(),
        };
        merge_ranges(ranges.into_iter().map(|r| r.intersect(&body)).filter(|r| !r.is_empty()))
    }

    /// Index of the morpher row — the key of the layer stacking order.
    pub fn row_in(&self, rows: &[(LaneKind, u32)]) -> usize {
        rows.iter().position(|&k| k == (LaneKind::Morph, self.lane)).unwrap_or(0)
    }

    /// Windows in which the morpher ACTUALLY changes THIS clip. Empty — the clip is not
    /// touched and (important!) not cut. The order of the checks explains all of
    /// the cost of the decision:
    ///
    /// 1. is the clip a target;
    /// 2. **does the patch change a clip of THIS kind** — a layer with video FX alone must not
    ///    leave a seam on the audio beneath it;
    /// 3. `timed = false` (files before v4) — the patch covers the whole body, as in v1;
    /// 4. a warped clip is cut like any other — the pieces' entry points are the integral of
    ///    its speed (`clip_slice`); the former veto of R.35 finding 2 is gone;
    /// 5. forbidden zones (transition windows and neighbours' overlaps) push
    ///    the boundary outward: the layer “sticks” to the crossfade edge, but neighbours on
    ///    the track are not layered over by the cut (finding 1 of R.35);
    /// 6. a stub shorter than `crate::MIN_CLIP_DURATION` collapses to the body's edge.
    ///
    /// Forbidden zones are computed over the `reel` REEL, not over the root (R.50):
    /// the layer may lie inside a nested clip. `p` remains for the sake of the project
    /// settings — the nested clip inherits them, it has none of its own.
    pub fn windows_on(
        &self,
        c: &ClipEvent,
        p: &Project,
        reel: &ZoneIndex,
        rows: &[(LaneKind, u32)],
    ) -> Vec<TickRange> {
        let body = TickRange::new(c.start, c.start + c.duration);
        if !self.enabled || !self.covers(c, rows) || !self.patch.affects(c) {
            return Vec::new();
        }
        // Whether the layer CUTS the target (R.55, C2). A patch of effects alone does not cut
        // at all: it lies over the WHOLE BODY, and “by time” is set by the GATES
        // of the strength. Then the boundary is exact to the tick, does not touch
        // neighbours or transitions, and no seam arises on the material at all.
        //
        // A WARPED target is cut like any other (slowed-reverb-is-an-event). The former veto
        // (R.35 finding 2, R.37) patched such a clip ENTIRELY because a piece's `source_in` was
        // computed linearly; since R.39 it is the integral of the speed (`clip_slice`, t270),
        // and the veto outlived its reason: a layer over the middle of a slowed event swapped
        // the source of the whole event, and a layer carrying slowed slowed the whole event
        // (the owner: "childish excuses", t915/t916). REACH still comes first (R.43, item 298:
        // a block at the 5020th second must not touch an event at the 148th).
        let cuts = self.cuts_target(c);
        // reference modes: the TIME is set by the reference itself, the block does not
        // limit it — otherwise the user would point at a distant range and
        // would not understand why nothing happened. The “by time” checkbox in these
        // modes is greyed out (the window already comes from the reference).
        if matches!(self.targets, MorphTargets::Marks { .. } | MorphTargets::Areas { .. }) {
            let refs = self.ref_windows(c, p);
            if refs.is_empty() {
                return Vec::new(); // the references did not reach here
            }
            if !cuts {
                return refs; // gates: the reference windows as they are, to the tick
            }
            return refs.into_iter().filter_map(|w| self.fit_window(w, c, p, reel, body)).collect();
        }
        if !self.timed {
            return vec![body]; // v1: block time does not apply
        }
        let w = self.window().intersect(&body);
        if w.len() < crate::MIN_CLIP_DURATION {
            return Vec::new(); // the block did not reach here
        }
        if !cuts {
            return vec![w]; // gates: the block window as it is, to the tick
        }
        match self.fit_window(w, c, p, reel, body) {
            Some(w) => vec![w],
            None => Vec::new(),
        }
    }

    /// Does the layer cut the target into pieces, or lie over the whole body with the gates
    /// of strength (R.55, C2).
    ///
    /// Exactly two kinds of patch cut, and both — because a strength slot cannot
    /// switch them off:
    ///
    /// * **source replacement** — “take the frame from another file” is not
    ///   expressed by a parameter value at all;
    /// * **time warp in the patch** — it changes not a value but how much
    ///   material is consumed, and acts on the whole clip, however it is dimmed.
    ///
    /// All the rest (and that is almost all) — the effect chain, whose contribution
    /// is damped to zero by the strength curve. So “by time” stops depending on
    /// whether the event has a transition: cutting inside a crossfade window is
    /// forbidden, but DAMPING is allowed anywhere.
    pub fn cuts_target(&self, c: &ClipEvent) -> bool {
        self.patch.replaces_source() || self.patch.warps_time_for(c.kind)
    }

    /// Snap the window to the material grid, push it out of the forbidden zones and
    /// collapse the stubs to the body's edges. `None` — no window remains.
    fn fit_window(
        &self,
        w: TickRange,
        c: &ClipEvent,
        p: &Project,
        reel: &ZoneIndex,
        body: TickRange,
    ) -> Option<TickRange> {
        if w.len() < crate::MIN_CLIP_DURATION {
            return None;
        }
        // The boundary snaps to the clip's MATERIAL grid: a frame for video, 8
        // samples (15 ticks) for audio. Otherwise the entry point of the piece would fall
        // on a fractional frame: for a forward clip this would cost a sample at the
        // seam, for a reversed one — a frame (clamp of the mirrored anchor). Counting from the
        // start of the body, but for reversed from the END: there is the material anchor.
        let step = match c.kind {
            ClipKind::Video => kt_time::TICK_HZ / p.settings.fps.max(1) as i64,
            ClipKind::Audio => kt_time::TICK_HZ * 8 / kt_time::AUDIO_SAMPLE_RATE as i64,
        };
        let grid = |t: Tick| {
            if c.reversed {
                Tick(body.end.0 - (body.end.0 - t.0) / step * step)
            } else {
                Tick(body.start.0 + (t.0 - body.start.0) / step * step)
            }
        };
        // THE ORDER MATTERS: grid first, zones after. A zone edge may fall not
        // on the grid (a neighbour clip started between frames), and then the choice
        // is one: either a frame of material, or an uncut surrounding. More costly
        // is the surrounding — a piece with a larger `start` sticks out over the neighbour
        // and changes the crossfade weights, while the grid costs one frame at the seam.
        // WE PUSH ONLY INWARD (R.55, C2). Before this, the boundary moved
        // to the NEAREST edge of the zone — including OUTWARD, and for an event with
        // a fade on the left and a fade on the right the left boundary slid to the start
        // of the body and the right one to the end: “by time” turned into “on the whole
        // event”. The window now only SHRINKS; if no window is left —
        // the layer did not reach here, and that is an honest answer, not a silent
        // widening.
        let zones = reel.zones(c);
        let mut s = snap_out_of(grid(w.start), &zones, true);
        let mut e = snap_out_of(grid(w.end), &zones, false);
        s = Tick(s.0.clamp(body.start.0, body.end.0));
        e = Tick(e.0.clamp(body.start.0, body.end.0));
        // a stub that could not be obtained by a command anyway
        // (Split forbids pieces shorter than the minimum) sticks to the body's edge
        if (s - body.start) < crate::MIN_CLIP_DURATION {
            s = body.start;
        }
        if (body.end - e) < crate::MIN_CLIP_DURATION {
            e = body.end;
        }
        (e - s >= crate::MIN_CLIP_DURATION).then_some(TickRange::new(s, e))
    }
}

/// Merge overlapping and adjacent ranges into a non-overlapping set
/// (a morpher may have several references, and they may overlap).
fn merge_ranges(it: impl Iterator<Item = TickRange>) -> Vec<TickRange> {
    let mut v: Vec<TickRange> = it.collect();
    v.sort_by_key(|r| r.start.0);
    let mut out: Vec<TickRange> = Vec::with_capacity(v.len());
    for r in v {
        match out.last_mut() {
            Some(last) if r.start.0 <= last.end.0 => {
                last.end = Tick(last.end.0.max(r.end.0));
            }
            _ => out.push(r),
        }
    }
    out
}

/// Push the point out of the forbidden zones IN THE GIVEN DIRECTION. Zones may
/// overlap and abut, so the pass repeats until convergence
/// (no more than the number of zones — each step moves the point out of the next one).
///
/// `forward` — where to move: the window start forward (to the zone's end), the window end
/// backward (to its start). The side is given, not chosen by proximity, and this is
/// essential: “to the nearest edge” widens the window where the boundary
/// fell in the zone a little beyond its middle, and the layer starts acting
/// WIDER than the person asked (R.55, C2).
fn snap_out_of(t: Tick, zones: &[TickRange], forward: bool) -> Tick {
    let mut t = t;
    for _ in 0..=zones.len() {
        let Some(z) = zones.iter().find(|z| z.start < t && t < z.end) else { return t };
        t = if forward { z.end } else { z.start };
    }
    t
}

/// Whether the gates cover the whole body (in which case they are, in a sense, absent).
fn covers_whole(gate: &[TickRange], body: TickRange) -> bool {
    gate.iter().any(|w| w.start <= body.start && body.end <= w.end)
}

/// Key of an event row: track kind and its number. The mapping was
/// duplicated four times in `timeline.rs` and twice in `convert.rs`.
pub fn lane_key_of(k: ClipKind) -> LaneKind {
    match k {
        ClipKind::Video => LaneKind::Video,
        ClipKind::Audio => LaneKind::Audio,
    }
}

pub fn lane_key(c: &ClipEvent) -> (LaneKind, u32) {
    match c.kind {
        ClipKind::Video => (LaneKind::Video, c.lane),
        ClipKind::Audio => (LaneKind::Audio, c.lane),
    }
}

/// The top bit of the id is the marker of a PIECE of a clip produced by a morpher layer.
/// Real clips do not fall into this range (checked by `validate`),
/// so the original is recovered from the id itself and side tables are not
/// needed.
///
/// **The bit was lowered from 63 to 61 in R.59 (stage 2).** The source address
/// of a generator is taken as `GEN_TAG | id` of the EVENT, and an event can also be
/// a piece of a layer: had the tag stayed at the top, `GEN_TAG | slice_id` would have spilled into
/// the `NEST_TAG` range, and a title piece would silently share the cache with a reel.
/// Below is a `const _` guard that prevents these three numbers from drifting apart.
pub const SLICE_TAG: u64 = 1 << 61;
/// This many low bits of the id are given to the piece number.
const SLICE_IDX_BITS: u32 = 16;
/// Ceiling of a real clip's id (everything above is reserved for pieces).
pub const MAX_REAL_CLIP_ID: u64 = 1 << (61 - SLICE_IDX_BITS);

/// The address space as a whole: real clip < piece < generator <
/// reel. Violating any inequality means two different objects with one
/// cache key, and it would show up as a stale picture, not as a crash.
const _: () = {
    // pieces fit under their own tag…
    assert!(MAX_REAL_CLIP_ID << SLICE_IDX_BITS <= SLICE_TAG);
    // …and the HIGHEST piece lies strictly below the generator tag
    assert!(SLICE_TAG + (MAX_REAL_CLIP_ID << SLICE_IDX_BITS) <= GEN_TAG);
    assert!(GEN_TAG < NEST_TAG);
};

/// A piece's id is a pure function of (original, number). Neither counters nor
/// hashes: the id must not move because of an edit of a neighbouring clip or a drag of
/// a morpher block with the mouse, otherwise audio FX would be reset on every sneeze
/// (invariant No. 3).
pub fn slice_id(origin: ClipId, idx: u32) -> ClipId {
    ClipId(SLICE_TAG | (origin.0 << SLICE_IDX_BITS) | idx as u64)
}

/// A piece's original — FROM the id itself. `None` — this is not a piece.
pub fn slice_origin(id: ClipId) -> Option<ClipId> {
    (id.0 & SLICE_TAG != 0).then_some(ClipId((id.0 & !SLICE_TAG) >> SLICE_IDX_BITS))
}

/// The same clip or its piece. Everything that addresses a clip by id AMONG
/// the effective clips (transition ends in the engine) must ask this.
pub fn same_clip(eff_id: ClipId, origin: ClipId) -> bool {
    eff_id == origin || slice_origin(eff_id) == Some(origin)
}

/// A piece of a clip over window `w`. The source_in rule is the SAME as for
/// `Command::Split` (which since R.35 calls this function itself): for a forward
/// clip the entry point travels with the start of the piece; for reversed — with its end,
/// because its material is mirrored (item 16).
/// The piece's pair of anchors: LINEAR and MATERIAL (R.39).
///
/// `source_in` has two jobs at once: it is the anchor of READING the MATERIAL and the start of the AUTOMATION AXIS
/// — the event time of a key is exactly `start + (k.t −
/// source_in)` (this is what `clip_timeline_at` computes). With a linear map both
/// coincide; under a warp they diverge, and the anchor must travel by the integral of
/// the speed, while the axis stays linear (R.37 decision: “WITHOUT accounting for
/// slowing-speeding-up”).
fn slice_anchors(c: &ClipEvent, w: TickRange) -> (Tick, Tick) {
    let linear = if c.reversed {
        c.source_in + ((c.start + c.duration) - w.end)
    } else {
        c.source_in + (w.start - c.start)
    };
    let Some(warp) = crate::clip_warp(c) else { return (linear, linear) };
    // WARP, THEN MIRROR (R.37 item 247) — by the same expression by which the frame
    // is chosen by the renderer: for a forward clip the anchor is at the START of the window, for a mirrored one
    // at its END, counted from the actually consumed `used`, not
    // from the length of the event.
    let tl = if c.reversed { w.end - c.start } else { w.start - c.start };
    (linear, c.source_in + Tick(warp.material_off(c.duration, c.reversed, tl.0)))
}

/// How far to the left the START of the clip can be dragged: beyond that the material ends.
///
/// For a stretched clip this is NOT `start − source_in`: widening to the left by δ
/// consumes `rate·δ` of material, so for a sped-up clip the limit is closer,
/// and for a slowed one it is further. The inverse of the map is `output_time_for_source`.
pub fn trim_min_start(c: &ClipEvent) -> Tick {
    if c.reversed {
        // for a mirrored clip the left trim does not touch source_in (item 16)
        return Tick(0);
    }
    let Some(warp) = crate::clip_warp(c) else {
        return Tick((c.start - c.source_in).0.max(0));
    };
    // how much OUTPUT time corresponds to material lying to the left of
    // the entry point: s < 0, the map extrapolates with the speed at zero
    let span = c.duration.0.max(1) as f64;
    // Speed at zero ≤ 0 (R.57): the material on the left is NOT consumed by this
    // event at all — neither backward nor on a hold. Extrapolation would divide
    // by zero and give `i64::MIN` (overflow in debug).
    if crate::eff_rate(warp.base(), warp.prof(), 0.0) <= 0.0 {
        return Tick(0);
    }
    let s = -(c.source_in.0 as f64) / span;
    let dt = crate::output_time_for_source(warp.base(), warp.prof(), s) * span;
    Tick((c.start.0 + dt.round() as i64).max(0))
}

/// Where IN THE EVENT'S TIME the material ends (R.63 item 2), if it ends at all
/// inside it. `None` — the length is unknown or the material is enough
/// for the whole event.
///
/// One function for all: the timeline strip draws the tail hatching from here,
/// `kt-cli probe` prints the moment from here too, and the trim limit is this very function
/// plus “not less than the current end”. If they diverged — the picture, the diagnostics
/// and the gesture would speak of different edges.
pub fn material_end_on_timeline(c: &ClipEvent, media_len: Option<Tick>) -> Option<i64> {
    let len = media_len.filter(|l| l.0 > 0)?;
    let left = (len.0 - c.source_in.0).max(0);
    let used = crate::clip_warp(c).map(|w| w.used()).unwrap_or(c.duration.0);
    if used <= left {
        return None; // the material is enough for the whole event
    }
    let end = trim_max_end_in(c, Some(len)).0;
    (end < (c.start + c.duration).0).then_some(end)
}

/// How far to the right the END of the clip can be dragged, KNOWING the material length
/// (R.63 item 2). `None` — the length is unknown (generator, reel, a file not yet
/// opened), and there is no limit, as there always was.
///
/// A forward event hits the material's end with its end exactly as it hits
/// the start with its start: the right edge is the same kind of edge as the left. The limit
/// is computed BY THE MATERIAL, so a slowed event hits it later
/// (at rate 0.5 a second of material is two seconds on the timeline), and
/// a sped-up one earlier — the warp map is queried by the same function as for
/// the left edge.
/// A slip (ripple-and-trim-modes D5): the entry point moves along the material by `delta` material ticks, the event's
/// place and length stay. It lives beside the slice's rule (t273): the one other writer of `source_in`. The keys are
/// glued to the material and are not touched.
pub fn slip_entry(c: &mut ClipEvent, delta: Tick) {
    c.source_in = c.source_in + delta;
}

pub fn trim_max_end_in(c: &ClipEvent, media_len: Option<Tick>) -> Tick {
    let by_material = || -> Tick {
        let Some(len) = media_len.filter(|l| l.0 > 0) else {
            return Tick(i64::MAX / 4);
        };
        // how much material is left to the right of the entry point
        let left = (len.0 - c.source_in.0).max(0);
        let Some(warp) = crate::clip_warp(c) else {
            return Tick(c.start.0 + left);
        };
        let span = c.duration.0.max(1) as f64;
        if crate::eff_rate(warp.base(), warp.prof(), 0.0) <= 0.0 {
            return Tick(i64::MAX / 4);
        }
        // the output time over which `left` of material is consumed
        let s = left as f64 / span;
        let dt = crate::output_time_for_source(warp.base(), warp.prof(), s) * span;
        if !dt.is_finite() {
            return Tick(i64::MAX / 4);
        }
        Tick(c.start.0.saturating_add(dt.round() as i64))
    };
    if !c.reversed {
        return by_material();
    }
    // for a mirrored one the limit is set by the material on the LEFT (it moves down), and it is
    // stricter than the right one — we take both
    Tick(trim_max_end(c).0.min(by_material().0))
}

/// How far to the right the END of the clip can be dragged. Symmetrically: for a mirrored
/// clip, widening to the right pulls `source_in` down, and the limit is set by the material.
pub fn trim_max_end(c: &ClipEvent) -> Tick {
    if !c.reversed {
        return Tick(i64::MAX / 4);
    }
    let Some(warp) = crate::clip_warp(c) else {
        return c.start + c.duration + c.source_in;
    };
    let span = c.duration.0.max(1) as f64;
    if crate::eff_rate(warp.base(), warp.prof(), 0.0) <= 0.0 {
        return Tick(i64::MAX / 4);
    }
    let s = -(c.source_in.0 as f64) / span;
    let dt = crate::output_time_for_source(warp.base(), warp.prof(), s) * span;
    Tick(c.start.0 + c.duration.0 - dt.round() as i64)
}

/// The material entry point of a piece is the ONLY rule of the project.
pub fn slice_source_in(c: &ClipEvent, w: TickRange) -> Tick {
    slice_anchors(c, w).1
}

/// Is there enough material to the left of the window. ONE function per command, its
/// `check_on` and the pre-filters in `ops`: if they diverged, the gesture would sometimes fail and sometimes
/// silently stop short.
pub fn slice_fits_source(c: &ClipEvent, w: TickRange) -> bool {
    slice_source_in(c, w).0 >= 0
}

pub fn clip_slice(c: &ClipEvent, w: TickRange, id: ClipId) -> ClipEvent {
    if !c.holds.is_empty() {
        return clip_slice_held(c, w, id);
    }
    let mut s = c.clone();
    s.id = id;
    s.start = w.start;
    s.duration = w.len();
    let (linear, material) = slice_anchors(c, w);
    s.source_in = material;
    // Keys travel by the SAME delta: the difference `(k.t − source_in)` must
    // stay the same, otherwise the whole curve would move off with the anchor. A check on
    // numbers: a 4 s clip, a ramp 1.0→2.0, a cut at 2 s — without compensation
    // the first point of the profile of the right piece lands at −1.25 instead of −1.0, and
    // its speed at the start reads 1.625 instead of 1.5: a joint without a jump in
    // the MATERIAL, but with a jump in SPEED. Only the material changes.
    //
    // R.33 promised that keyframe commands do not touch it at all. The promise held
    // because with a linear map the delta is EXACTLY ZERO — and so it remained:
    // on a clip without a warp this block is not executed.
    shift_curves(&mut s, material - linear);
    s
}

/// The curves of an event follow its entry point by `shift`: see `clip_slice`.
fn shift_curves(s: &mut ClipEvent, shift: Tick) {
    if shift.0 == 0 {
        return;
    }
    // the slots' and the generator's (for a title piece the "typewriter" would start not where it does
    // for the neighbouring piece), the Geometry node's and the masks': one domain, one delta
    for k in s.curves_mut().flat_map(|c| &mut c.keys) {
        k.t = k.t + shift;
    }
    // a hold stands on the same axis as the keys (frame-hold-kinds D1)
    for h in &mut s.holds {
        h.at = h.at + shift;
    }
}

/// A synced frame hold (frame-hold-kinds D1): the event stands on one frame of its own for `len` of timeline time,
/// then goes on from that frame. `at` is the frame's place on the event's MATERIAL axis — the axis its curves are keyed
/// on (`source_in + offset` forward, mirrored on a reversed event) — so a hold travels with its frame through a split, a
/// trim and a speed edit, as a key does. No copy is made: the engine gets the event cut around the hold
/// (`expand_holds`), the held piece built anew from the event as it now is, so every edit of its effects, masks,
/// curves or, for a composition, of its insides reaches the held frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Hold {
    pub at: Tick,
    pub len: Tick,
}

/// The piece numbers a hold's cut takes (`expand_holds`): bit 15 and the hold's piece in bits 8–14, so a morpher
/// layer cutting such a piece adds its own number (below 256) without meeting another's (`morph_pass`).
const HOLD_SLICE: u32 = 1 << 15;

impl ClipEvent {
    /// The timeline time the event's holds take.
    pub fn holds_len(&self) -> Tick {
        Tick(self.holds.iter().map(|h| h.len.0).sum())
    }
}

/// The event's length with no holds: the timeline time its material plays over.
fn unheld_len(c: &ClipEvent) -> i64 {
    c.duration.0 - c.holds_len().0
}

/// The offset from the event's start, in its time WITHOUT holds, at which the material axis reaches `at`.
fn hold_offset(source_in: Tick, reversed: bool, d_u: i64, at: Tick) -> i64 {
    if reversed { d_u - (at.0 - source_in.0) } else { at.0 - source_in.0 }
}

/// The material axis at the offset `u` of the event's time without holds: the inverse of `hold_offset`.
fn hold_at(source_in: Tick, reversed: bool, d_u: i64, u: i64) -> Tick {
    Tick(if reversed { source_in.0 + d_u - u } else { source_in.0 + u })
}

/// The event's holds as `(u, x, len)`: where each stands in the time without holds, where its window starts in the
/// event's time (both offsets from its start), its length. Sorted by `u`.
pub fn hold_windows(c: &ClipEvent) -> Vec<(i64, i64, i64)> {
    let d_u = unheld_len(c);
    let mut v: Vec<(i64, i64)> =
        c.holds.iter().map(|h| (hold_offset(c.source_in, c.reversed, d_u, h.at), h.len.0)).collect();
    v.sort_unstable();
    let mut acc = 0;
    v.into_iter()
        .map(|(u, len)| {
            let x = u + acc;
            acc += len;
            (u, x, len)
        })
        .collect()
}

/// The offset in the event's time without holds of the offset `x` of its time: a moment inside a hold is the hold's
/// frame. Beyond the body the time goes on as the edge's (a trim pulling the edge out).
/// No allocation: the holds are kept in the order they stand (`holds_valid`), and drawing asks this per column.
pub fn unheld_offset(c: &ClipEvent, x: i64) -> i64 {
    let d_u = unheld_len(c);
    let mut acc = 0;
    for h in &c.holds {
        let u = hold_offset(c.source_in, c.reversed, d_u, h.at);
        let hx = u + acc;
        if x < hx {
            break;
        }
        if x < hx + h.len.0 {
            return u;
        }
        acc += h.len.0;
    }
    x - acc
}

/// Each hold's window in the event's time, `(offset from its start, length)`, in the order they stand. No allocation:
/// the timeline draws it.
pub fn hold_spans(c: &ClipEvent) -> impl Iterator<Item = (i64, i64)> + '_ {
    let d_u = unheld_len(c);
    let mut acc = 0;
    c.holds.iter().map(move |h| {
        let x = hold_offset(c.source_in, c.reversed, d_u, h.at) + acc;
        acc += h.len.0;
        (x, h.len.0)
    })
}

/// The holds of an event are well formed: each of some length, standing inside the time without holds (its ends
/// included), kept in the order they stand with no two at one frame, and the event's time without them not empty.
pub fn holds_valid(c: &ClipEvent) -> bool {
    if c.holds.is_empty() {
        return true;
    }
    let d_u = unheld_len(c);
    let us: Vec<i64> = c.holds.iter().map(|h| hold_offset(c.source_in, c.reversed, d_u, h.at)).collect();
    // kept in the order they stand: `unheld_offset` walks them so, with no sort
    d_u > 0
        && c.holds.iter().all(|h| h.len.0 > 0)
        && us.iter().all(|u| (0..=d_u).contains(u))
        && us.windows(2).all(|p| p[0] < p[1])
}

/// The event with its holds taken out: its material over the time without them. What the warp map, the trim limits and
/// the cut of `clip_slice` read.
pub fn unheld_view(c: &ClipEvent) -> std::borrow::Cow<'_, ClipEvent> {
    if c.holds.is_empty() {
        return std::borrow::Cow::Borrowed(c);
    }
    let mut u = c.clone();
    u.duration = Tick(unheld_len(c));
    u.holds.clear();
    std::borrow::Cow::Owned(u)
}

/// `clip_slice` of an event with holds: the window's material is the window of the time without holds, and every hold
/// the window meets goes with it, cut to what of its time the window holds.
fn clip_slice_held(c: &ClipEvent, w: TickRange, id: ClipId) -> ClipEvent {
    let wins = hold_windows(c);
    let (x0, x1) = ((w.start - c.start).0, (w.end - c.start).0);
    let (a, b) = (unheld_offset(c, x0), unheld_offset(c, x1));
    let u = unheld_view(c);
    let mut s = clip_slice(&u, TickRange::new(c.start + Tick(a), c.start + Tick(b)), id);
    s.start = w.start;
    s.duration = w.len();
    for (uk, hx, len) in wins {
        let over = (hx + len).min(x1) - hx.max(x0);
        if over > 0 {
            s.holds.push(Hold { at: hold_at(s.source_in, s.reversed, b - a, uk - a), len: Tick(over) });
        }
    }
    s
}

/// Every curve of the event held at its value at the material position `k` (one key there): the frozen look of a held
/// frame.
fn freeze_curves(c: &mut ClipEvent, k: Tick) {
    for cur in c.curves_mut() {
        if let Some(first) = cur.keys.first().cloned() {
            let v = curve_value(&cur.keys, k);
            cur.keys = vec![AutoKey { t: k, v, ..first }];
        }
    }
}

/// The event as the engine plays it (frame-hold-kinds D1): cut around each hold, the held piece standing on the hold's
/// frame (`frame_hold_piece`) with every curve held at its value there, the pieces after it moved by the hold's time.
/// The first piece keeps the event's id; the others are its pieces (`slice_id`), so a transition's end and the
/// event's addresses find them (`same_clip`). An event with no holds is itself.
pub fn expand_holds(c: &ClipEvent, frame_step: i64) -> Vec<ClipEvent> {
    if c.holds.is_empty() {
        return vec![c.clone()];
    }
    let wins = hold_windows(c);
    let u_ev = unheld_view(c).into_owned();
    let d_u = u_ev.duration.0;
    let start = c.start;
    let mut out = Vec::with_capacity(wins.len() * 2 + 1);
    let id = |k: u32| if k == 0 { c.id } else { slice_id(c.id, HOLD_SLICE | (k << 8)) };
    let (mut prev, mut acc, mut k) = (0i64, 0i64, 0u32);
    for (uk, _, len) in wins {
        if uk > prev {
            let mut p = clip_slice(&u_ev, TickRange::new(start + Tick(prev), start + Tick(uk)), id(k));
            p.start = p.start + Tick(acc);
            out.push(p);
            k += 1;
        }
        // the look at that moment: every curve read where the frame stands, on the material axis (mirrored with the
        // frame step on a reversed event, as `clip_timeline_at` reads it)
        let axis = if u_ev.reversed {
            Tick((u_ev.source_in.0 + d_u - frame_step - uk).max(u_ev.source_in.0))
        } else {
            u_ev.source_in + Tick(uk)
        };
        let mut frozen = u_ev.clone();
        freeze_curves(&mut frozen, axis);
        let mut h = frame_hold_piece(&frozen, TickRange::new(start + Tick(uk), start + Tick(uk + len)), id(k));
        h.start = start + Tick(uk + acc);
        out.push(h);
        k += 1;
        acc += len;
        prev = uk;
    }
    if d_u > prev {
        let mut p = clip_slice(&u_ev, TickRange::new(start + Tick(prev), start + Tick(d_u)), id(k));
        p.start = p.start + Tick(acc);
        out.push(p);
    }
    out
}

/// A hold of `len` at the timeline moment `at` of the event (frame-hold-kinds D1): the event grows by `len`. A moment
/// inside a hold already there is that hold's frame, and the hold lengthens.
pub fn add_hold(c: &mut ClipEvent, at: Tick, len: Tick) {
    let x = (at - c.start).0;
    let u = unheld_offset(c, x);
    let d_u = unheld_len(c);
    c.duration = c.duration + len;
    match c.holds.iter_mut().find(|h| hold_offset(c.source_in, c.reversed, d_u, h.at) == u) {
        Some(h) => h.len = h.len + len,
        None => c.holds.push(Hold { at: hold_at(c.source_in, c.reversed, d_u, u), len }),
    }
    let (si, rev) = (c.source_in, c.reversed);
    c.holds.sort_by_key(|h| hold_offset(si, rev, d_u, h.at));
}

/// A frame hold's piece: the window `w` of `c`, standing on the frame the event
/// shows at `w.start`. Rate 0 of the time-warp slot is a freeze (R.57); with no slot the chain gets
/// one, with its reverb off, so the hold is silent. The piece's entry point is that frame on a
/// forward and on a mirrored event alike: at rate 0 the map reads the entry point.
pub fn frame_hold_piece(c: &ClipEvent, w: TickRange, id: ClipId) -> ClipEvent {
    let mut s = clip_slice(c, w, id);
    // a mirrored event reads its window from the END: the frame at `w.start` is the anchor of
    // the piece that ENDS there
    let frame = if c.reversed {
        slice_anchors(c, TickRange::new(c.start, w.start)).1
    } else {
        s.source_in
    };
    let shift = frame - s.source_in;
    shift_curves(&mut s, shift);
    s.source_in = frame;
    // an arm's warp is its own read's (fx-graph-dag D2): the piece stands whole, the arm with it
    let own = |s: &ClipEvent, i: &usize| crate::fx_graph::is_whole(&s.fx_in, s.fx.len(), *i);
    while let Some(i) = (0..s.fx.len()).find(|i| s.fx[*i].warps_time() && !own(&s, i)) {
        crate::fx_graph::remove_slot(&mut s.fx_in, s.fx.len(), i);
        s.fx.remove(i);
        if i < s.fx_auto.len() {
            s.fx_auto.remove(i);
        }
        if i < s.fx_bypass.len() {
            s.fx_bypass.remove(i);
        }
        s.slot_gone(i);
    }
    let slot = match s.fx.iter().position(|f| f.warps_time()) {
        Some(i) => Some(i),
        None => FxInstance::plugin("slowed_reverb").map(|f| s.add_time_slot(f)),
    };
    if let Some(i) = slot {
        s.fx[i].set_warp_rate(0.0);
        if s.fx_auto.len() <= i {
            s.fx_auto.resize(i + 1, Vec::new());
        }
        s.fx_auto[i].retain(|cur| cur.param != "rate");
        // a switched-off slot would not stop anything: the piece's chain stays off, the slot not
        if s.fx_bypass.len() < s.fx.len() {
            s.fx_bypass.resize(s.fx.len(), false);
        }
        if s.fx_off {
            s.fx_off = false;
            s.fx_bypass.iter_mut().for_each(|b| *b = true);
        }
        s.fx_bypass[i] = false;
    }
    s
}

/// Stretch the event's curves under the NEW material span (R.40, option
/// `Project.trim_stretches_auto`).
///
/// It is called ONLY from trims and ONLY with the option on: a cut and a slice
/// by a morpher layer split one animation into parts; there is nothing to stretch there.
///
/// A key's share is computed from the CONSUMED material (`ClipWarp::used`), not
/// from the length of the event: for a stretched clip these are different quantities, and measuring
/// the share by the event length would mean adding a third rule next to the two
/// existing ones.
/// A key's share is computed FROM THE OLD ANCHOR and carried over to the new one: the meaning
/// of the option is “the animation is pinned to the event”, so a key that stood at
/// the half of the former event stands at the half of the new one. Measuring the offset
/// from the NEW anchor would be a different operation: for a left trim the offset is already
/// reduced by the trim's own amount, and the keys would slide twice.
pub fn stretch_auto_span(s: &mut ClipEvent, old_anchor: Tick, span_old: i64, span_new: i64) {
    if span_old <= 0 || span_new <= 0 || span_old == span_new {
        return;
    }
    let (a0, a1) = (old_anchor.0, s.source_in.0);
    let k = span_new as f64 / span_old as f64;
    for cur in s.curves_mut() {
        for key in &mut cur.keys {
            let off = (key.t.0 - a0) as f64;
            key.t = Tick(a1 + (off * k).round() as i64);
        }
        cur.keys.sort_by_key(|x| x.t.0);
    }
}

/// How much MATERIAL the event actually occupies: for a stretched one — the SPAN
/// of position (R.57); for an ordinary one — its own length.
///
/// Precisely the span, not “how much is consumed”: a signed curve can go
/// backward and come back, having consumed twice as much as it occupied. On positive
/// curves the span equals the former `used`.
pub fn clip_material_span(c: &ClipEvent) -> i64 {
    crate::clip_warp(c).map(|w| w.span_len()).unwrap_or(c.duration.0).max(1)
}

/// A morpher from a file BEFORE R.35: the former semantics — the patch acts on targets
/// entirely, the block's time affects nothing. Called by the OTIO reader and
/// `ops::upgrade_legacy`; the same device as `migrate_legacy_cammotion`
/// (item 230) — a one-way upgrade, not “compatibility”.
pub fn migrate_legacy_morpher(m: &mut MorpherEvent) -> bool {
    if !m.timed {
        return false;
    }
    m.timed = false;
    true
}

/// Marker on the timeline: a moment and an (optional) name.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Marker {
    /// The start of the marker. A marker's identity is by it (as before, by `t`).
    pub t: Tick,
    /// Range marker (R.24, OTIO marked_range): 0 = point marker.
    #[serde(default, skip_serializing_if = "tick_is_zero")]
    pub duration: Tick,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub name: String,
    /// Color of OTIO Marker.2 — round-trip of foreign files; the UI draws in its own style.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
    /// The marker's NOTE (marker-notes, `v26.10` U8, F-COL-020): multi-line text of a remark,
    /// separate from the name — the name is an address of named ranges and areas, the note any
    /// phrase. OTIO Marker.2 `comment` carries it. A file with a note is format 5.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub note: String,
    /// Whose marker it is (marker-kinds, the owner's G5: "I probably need to introduce marker typing, so I don't
    /// get tangled in my own markers and make a mess"). Every marker a person makes and every marker of an older
    /// file is Mine; the program makes only its own kinds and never touches Mine. A file with another kind is
    /// format 12.
    #[serde(default, skip_serializing_if = "MarkerKind::is_mine")]
    pub kind: MarkerKind,
}

/// Whose a marker is and what it marks (marker-kinds D1). A closed list the program owns; a person's own label is
/// his marker's colour, never its kind.
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "of", rename_all = "snake_case")]
pub enum MarkerKind {
    /// The person's: a key, a menu, a paste.
    #[default]
    Mine,
    /// A chapter of the program (the owner's Q89).
    Chapter,
    /// A finding of a check, named by the check's id; the next run of that check replaces them.
    Check { check: String },
    /// A pause or a filler of the transcript; the next transcript replaces them.
    Speech { what: SpeechMark },
    /// A span with a role (auto-ducking-by-role); its role names it.
    Section { role: String },
}

/// What a Speech marker marks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SpeechMark {
    Pause,
    Filler,
}

/// The kinds a ruler shows and hides as one row of its Show menu (marker-kinds D3).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MarkerShow {
    Mine,
    Chapters,
    Checks,
    Speech,
    Sections,
}

impl MarkerShow {
    pub const ALL: [MarkerShow; 5] =
        [MarkerShow::Mine, MarkerShow::Chapters, MarkerShow::Checks, MarkerShow::Speech, MarkerShow::Sections];
}

impl MarkerKind {
    pub fn is_mine(&self) -> bool {
        *self == MarkerKind::Mine
    }

    /// The program's own kinds: made by a run, replaced by the next run of the same source.
    pub fn is_programs(&self) -> bool {
        matches!(self, MarkerKind::Check { .. } | MarkerKind::Speech { .. })
    }

    /// The row of the Show menu this kind belongs to.
    pub fn show(&self) -> MarkerShow {
        match self {
            MarkerKind::Mine => MarkerShow::Mine,
            MarkerKind::Chapter => MarkerShow::Chapters,
            MarkerKind::Check { .. } => MarkerShow::Checks,
            MarkerKind::Speech { .. } => MarkerShow::Speech,
            MarkerKind::Section { .. } => MarkerShow::Sections,
        }
    }

    /// Whether `self` comes from the same run as `of`: the same check, any Speech mark of the transcript, the same
    /// role. What `ReplaceMarkersOfKind` replaces.
    pub fn same_source(&self, of: &MarkerKind) -> bool {
        match (self, of) {
            (MarkerKind::Check { check: a }, MarkerKind::Check { check: b }) => a == b,
            (MarkerKind::Speech { .. }, MarkerKind::Speech { .. }) => true,
            (MarkerKind::Section { role: a }, MarkerKind::Section { role: b }) => a == b,
            (a, b) => a == b,
        }
    }
}

fn tick_is_zero(t: &Tick) -> bool {
    t.0 == 0
}

/// A named timeline area: time × a set of tracks (R.35 item 2,
/// verbatim: “make the area-selection persistent as marked_region in
/// the form of marked_area, and also refer to it”).
///
/// The name is an ADDRESS: non-empty and unique in one namespace with
/// range markers (“area ‘final’ and marker ‘final’” in one picker
/// — a trap). Renaming updates the morpher references.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MarkedArea {
    pub name: String,
    pub start: Tick,
    pub duration: Tick,
    /// SEMANTIC track keys, not row numbers: reordering rows
    /// does not move the area. Empty = all tracks.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub lanes: Vec<(LaneKind, u32)>,
    /// Color of OTIO-compatible markers; the UI draws in its own style.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
    /// A role the person marked the area with (auto-ducking-by-role D3): the area's own span is
    /// a section of the rules that read the role. `None` is not written.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub role: Option<String>,
}

impl MarkedArea {
    pub fn range(&self) -> TickRange {
        TickRange::new(self.start, self.start + self.duration)
    }

    /// Whether the area covers this track (empty list = all).
    pub fn covers_lane(&self, key: (LaneKind, u32)) -> bool {
        self.lanes.is_empty() || self.lanes.contains(&key)
    }
}

/// A unique name in the occupied space: `wanted` if it is free, otherwise
/// “wanted 2”, “wanted 3”… ONE function for checking commands and for insertion —
/// if they diverged, an insert batch would fail on its own suffixes.
pub fn unique_name(taken: &[String], wanted: &str, stem: &str) -> String {
    let base = if wanted.trim().is_empty() { stem } else { wanted.trim() };
    if !taken.iter().any(|t| t == base) {
        return base.to_string();
    }
    for n in 2..10_000 {
        let cand = format!("{base} {n}");
        if !taken.contains(&cand) {
            return cand;
        }
    }
    format!("{base} {}", taken.len() + 1)
}

impl Marker {
    pub fn at(t: Tick) -> Marker {
        Marker { t, duration: Tick::ZERO, name: String::new(), color: None, note: String::new(), kind: MarkerKind::Mine }
    }
    pub fn named(t: Tick, name: impl Into<String>) -> Marker {
        Marker { t, duration: Tick::ZERO, name: name.into(), ..Marker::at(t) }
    }
    /// End of the range (== the start for a point marker).
    pub fn end(&self) -> Tick {
        self.t + self.duration
    }
    pub fn is_range(&self) -> bool {
        self.duration.0 > 0
    }
}

impl<'de> Deserialize<'de> for Marker {
    /// Accepts the old form (a number of ticks), the object {t, name} and the range
    /// {t, duration, name, color}: old projects keep opening.
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Marker, D::Error> {
        #[derive(Deserialize)]
        #[serde(untagged)]
        enum Repr {
            Bare(i64),
            Full {
                t: i64,
                #[serde(default)]
                duration: i64,
                #[serde(default)]
                name: String,
                #[serde(default)]
                color: Option<String>,
                #[serde(default)]
                note: String,
                #[serde(default)]
                kind: MarkerKind,
            },
        }
        Ok(match Repr::deserialize(d)? {
            Repr::Bare(t) => Marker::at(Tick(t)),
            Repr::Full { t, duration, name, color, note, kind } => {
                Marker { t: Tick(t), duration: Tick(duration.max(0)), name, color, note, kind }
            }
        })
    }
}

/// Timeline viewport, saved in the project.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct UiState {
    /// Left edge of the view (ticks).
    pub view_start: f64,
    /// Zoom (ticks per pixel).
    pub ticks_per_px: f64,
    /// Cursor position (ticks).
    pub cursor: i64,
    /// LEGACY input (before R.35 the row order was purely visual and lived
    /// here). Now it is in the model (`Project.lane_order`) and goes through
    /// undo — the morpher layer acts “on everything below”, so the order
    /// affects the picture. The reader moves this field into the model; the writer
    /// no longer writes here.
    #[serde(default, skip_serializing)]
    pub lane_order: Vec<(LaneKind, u32)>,
    /// Media bin: free-layout mode (item 7 of round 8). By default
    /// it is on — the user groups the cards themselves.
    #[serde(default, skip_serializing_if = "is_false")]
    pub bin_free: bool,
    /// Card positions in free mode (media, x, y in points from the
    /// top-left corner of the bin). Switching modes does NOT touch the layout —
    /// it is simply not used in grid mode.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub bin_layout: Vec<(MediaId, f32, f32)>,
    /// Width of the meter panel (item 6 of round 13): it is dragged by its own strip,
    /// so egui does not remember it — we store it ourselves. 0 = default.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub meters_w: f32,
    /// Individual row height in pixels (R.38 item 11: “allow changing
    /// the height of each track individually”). A CONVENIENCE, not content:
    /// height does not affect the picture — unlike the ORDER of rows, which
    /// in R.35 became content, because the morpher acts “on everything
    /// below”. Absolute pixels: vertical zoom does not touch the override,
    /// otherwise “set a track's height” would not stick.
    /// LEGACY input (before R.62 the height lived here): moved onto the track
    /// on read (`normalize`); the writer no longer writes here.
    #[serde(default, skip_serializing)]
    pub lane_heights: Vec<(LaneKind, u32, f32)>,
    /// Bin card groups (item 13 of round 11): frame + name + lock. A single
    /// “lock” is a group of one member without a name; a separate field
    /// is deliberately absent (otherwise a class of defects appears: “a card is locked,
    /// but the group is not”). Outside undo, like the whole UiState.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub bin_groups: Vec<BinGroup>,
    /// Track names (item 2 of round 10). Empty → label by the formula V1/A1/M1.
    /// Outside undo, like the whole UiState; the name is bound to (kind, index) and travels
    /// together with the content when tracks are reordered.
    /// LEGACY input (before R.62 the name lived here): moved onto the track on
    /// read (`normalize`); the writer no longer writes here.
    #[serde(default, skip_serializing)]
    pub lane_names: Vec<(LaneKind, u32, String)>,
    /// Lock of the automation graph axis (R.40 item 15). ONE FOR THE WHOLE PROGRAM
    /// and it is remembered in the project — the user's decision verbatim: “One for the whole
    /// program, remembered in the project”. Before this it lived in `AutoView`
    /// of each window and died together with the window.
    ///
    /// The default is ON (rule 4: a useful mode by default), and
    /// the serde default for `bool` is `false`, so the field stores the INVERSE
    /// (“lock released”): files without it are read with the lock on and
    /// remain byte-stable.
    #[serde(default, skip_serializing_if = "is_false")]
    pub auto_axis_unlinked: bool,
    /// A set of on-screen controls over the frame (R.64): 0 — off,
    /// 1 — transform (frame, scale handles, rotation, anchor),
    /// 2 — crop (four handles of its side).
    ///
    /// EXACTLY ONE SET IS ACTIVE — the Resolve rule (`View > Viewer
    /// Overlay`): two sets over one frame fight for the same mouse, and
    /// “where are my handles” becomes a steady source of complaints (reconnaissance
    /// F-UI-001). A convenience, not content: it lives outside undo, like the whole
    /// `UiState`, and the default “off” keeps files byte-stable.
    #[serde(default, skip_serializing_if = "is_zero_u32")]
    pub geom_controls: u32,
}

fn is_false(b: &bool) -> bool {
    !*b
}

fn is_zero(v: &f32) -> bool {
    *v == 0.0
}

/// Group of media-bin cards (item 13 of round 11).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct BinGroup {
    /// Name in the gap of the frame's top line; empty — a frame without a label.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub name: String,
    pub members: Vec<MediaId>,
    /// Lock: the group's cards are not moved by the mouse.
    #[serde(default, skip_serializing_if = "is_false")]
    pub locked: bool,
}

/// Drop vanished media from the groups, and the groups that have become empty themselves
/// (media are removed from the project, while the layout/groups lived separately and drifted).
pub fn prune_bin_groups(groups: &mut Vec<BinGroup>, alive: &[MediaId]) {
    for g in groups.iter_mut() {
        g.members.retain(|m| alive.contains(m));
    }
    groups.retain(|g| !g.members.is_empty());
}

/// Track kind in display order (ClipKind does not fit: there is no Morph/Camera).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LaneKind {
    #[default]
    Video,
    Audio,
    Morph,
    /// Camera tracks (R.29): only camera events live here.
    Camera,
}

impl LaneKind {
    pub const ALL: [LaneKind; 4] =
        [LaneKind::Video, LaneKind::Audio, LaneKind::Morph, LaneKind::Camera];

    /// Whether a row of this kind has mute and solo: service ones (morph,
    /// camera) do not have them — there is nothing to mute there (UI rule 9).
    pub fn has_switches(self) -> bool {
        matches!(self, LaneKind::Video | LaneKind::Audio)
    }
}

/// The stable address of a TRACK (R.62, change B). The track number is the rank of the row
/// (R.56) and changes when a neighbour is inserted; the id does not. The track's
/// FX chain state (invariant 3) and property addressing rest on it.
/// `0` — “not yet assigned” (`Sequence::new`, the content of a collapse);
/// assigned by `Project::assign_track_ids` — on read and after a command.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Default, Serialize, Deserialize,
)]
pub struct TrackId(pub u64);

/// Blend mode of the VIDEO TRACK composite over the layers below (R.62, F-CMP-003).
/// `out = lerp(below, blend(below, above), α_above × level)`; Normal —
/// the former alpha_over byte-for-byte.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BlendMode {
    #[default]
    Normal,
    Multiply,
    Screen,
    Add,
    Subtract,
    Darken,
    Lighten,
    Overlay,
    Difference,
}

impl BlendMode {
    pub const ALL: [BlendMode; 9] = [
        BlendMode::Normal,
        BlendMode::Multiply,
        BlendMode::Screen,
        BlendMode::Add,
        BlendMode::Subtract,
        BlendMode::Darken,
        BlendMode::Lighten,
        BlendMode::Overlay,
        BlendMode::Difference,
    ];
    pub fn tag(self) -> &'static str {
        match self {
            BlendMode::Normal => "normal",
            BlendMode::Multiply => "multiply",
            BlendMode::Screen => "screen",
            BlendMode::Add => "add",
            BlendMode::Subtract => "subtract",
            BlendMode::Darken => "darken",
            BlendMode::Lighten => "lighten",
            BlendMode::Overlay => "overlay",
            BlendMode::Difference => "difference",
        }
    }
}

/// Level limits of an audio track in dB (the track properties passport, R.62).
pub const TRACK_GAIN_MIN_DB: f64 = -60.0;
/// The floor of an event's gain (R.72, USABILITY 6: "let the gain go down to mute"). At or below
/// it the event is exact silence, not −60 dB: the render multiplies by zero.
pub const EVENT_GAIN_FLOOR_DB: f32 = -60.0;
/// The event's top: the heard gain is held here — the computed part never lifts the person's part
/// above the rail (program-loudness-levels D10).
pub const EVENT_GAIN_TOP_DB: f32 = 6.0206;

/// Gains of a nested event and its instance add up, but a mute stays a mute: −60 + 6 dB would
/// bring back a piece the person silenced.
pub fn add_event_gain(a: f32, b: f32) -> f32 {
    if a <= EVENT_GAIN_FLOOR_DB || b <= EVENT_GAIN_FLOOR_DB { EVENT_GAIN_FLOOR_DB } else { a + b }
}
pub const TRACK_GAIN_MAX_DB: f64 = 24.0;

impl Project {
    /// The track's heard gain (program-loudness-levels D10): the person's fader plus the track's
    /// computed part, held in the track's range. The ONE reader the audio builder and the probe
    /// use; a reader of the raw `gain_db` is the person's control alone. Only while auto-level is
    /// on (D12): off, the heard gain is the fader alone.
    pub fn track_gain(&self, id: crate::project::TrackId) -> f64 {
        self.track_gain_in(None, id)
    }

    /// The same in the reel `seq`'s context (the builder's per-reel build): a reel's tracks carry
    /// their own ids and its list its own entries, so the reel's build reads them there.
    pub fn track_gain_in(&self, seq: Option<MediaId>, id: crate::project::TrackId) -> f64 {
        let (tracks, levels) = match seq.and_then(|s| self.sequence(s)) {
            Some(s) => (&s.tracks, &s.levels),
            None => (&self.tracks, &self.levels),
        };
        let Some(t) = tracks.iter().find(|t| t.id == id) else {
            return 0.0;
        };
        let computed = if self.auto_level {
            levels
                .iter()
                .find(|l| {
                    matches!(l.target, crate::loudness::LevelTarget::Track(tid) if tid == id)
                        && !l.off
                })
                .and_then(|l| l.computed.as_ref())
                .map(|c| c.db)
                .unwrap_or(0.0)
        } else {
            0.0
        };
        (t.gain_db + computed).clamp(TRACK_GAIN_MIN_DB, TRACK_GAIN_MAX_DB)
    }
}

fn is_normal_blend(b: &BlendMode) -> bool {
    *b == BlendMode::Normal
}

fn is_zero_track_id(id: &TrackId) -> bool {
    id.0 == 0
}

/// A TRACK is a model object (R.62, change B). The order of the track vector =
/// the row order top to bottom; an event's track number is its rank among
/// the tracks of its kind (the R.56 invariant did not change). Name and height live
/// HERE and go through undo; switches, level, chain and blend mode —
/// are project content (the owner's decision: mute and solo
/// affect the export).
///
/// The level depends on the kind: for audio `gain_db` (dB, 0 — as it was), for video
/// `opacity` (fraction, 1 — as it was); a field that does not belong to the kind stays at its default.
/// Service rows (morph, camera) carry only a name, height and lock.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Track {
    #[serde(skip_serializing_if = "is_zero_track_id")]
    pub id: TrackId,
    pub kind: LaneKind,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub name: String,
    /// Row height in pixels; 0 — computed.
    #[serde(skip_serializing_if = "is_zero")]
    pub height: f32,
    #[serde(skip_serializing_if = "is_false")]
    pub mute: bool,
    #[serde(skip_serializing_if = "is_false")]
    pub solo: bool,
    #[serde(skip_serializing_if = "is_false")]
    pub lock: bool,
    #[serde(skip_serializing_if = "is_zero_f64")]
    pub gain_db: f64,
    #[serde(skip_serializing_if = "is_one")]
    pub opacity: f64,
    #[serde(skip_serializing_if = "is_normal_blend")]
    pub blend: BlendMode,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub fx: Vec<FxInstance>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub fx_bypass: Vec<bool>,
    #[serde(skip_serializing_if = "is_false")]
    pub fx_off: bool,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub fx_auto: Vec<Vec<ParamCurve>>,
    /// The track stage's wiring (fx-graph-dag D1), as `ClipEvent::fx_in`.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub fx_in: Vec<crate::fx_graph::SlotInputs>,
    /// Masks of the track's composite, canvas space, static (shape-masks).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub masks: Vec<crate::mask::Mask>,
    /// A VIDEO track's sound track (track-device-sound): the audio track of the same list whose
    /// chain holds the sound halves of this track's simulated devices, mirrored by the event rule.
    /// One-to-one: an audio track is the sound of at most one video track.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sound: Option<TrackId>,
    /// A role the person marked the track with (auto-ducking-by-role D9.1): every event on it,
    /// now and later, carries it unless it has its own. `None` is not written.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub role: Option<String>,
    /// The track's auto-ducking (auto-ducking-by-role D1): the content rule (down under the key,
    /// back in the pauses) and the "during the marked spans" rules. An AUDIO track only
    /// (`roles::ducking_track_ok`); `None` — off, and not written.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ducking: Option<crate::roles::Ducking>,
}

/// Whether `video` may name `sound` as its sound track (track-device-sound): nothing, or an audio
/// track of the same list that no other video track names; `video` itself a video track.
pub fn sound_link_ok(tracks: &[Track], video: TrackId, sound: Option<TrackId>) -> bool {
    let Some(sound) = sound else { return true };
    tracks.iter().any(|t| t.id == video && t.kind == LaneKind::Video)
        && tracks.iter().any(|t| t.id == sound && t.kind == LaneKind::Audio)
        && !tracks.iter().any(|t| t.id != video && t.sound == Some(sound))
}

impl Default for Track {
    fn default() -> Self {
        Track::new(TrackId(0), LaneKind::Video)
    }
}

/// Track properties as one piece — what the window “Track
/// Properties” and the `SetTrackProps` command edit (the chain — a separate command).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TrackProps {
    pub name: String,
    pub height: f32,
    pub mute: bool,
    pub solo: bool,
    pub lock: bool,
    pub gain_db: f64,
    pub opacity: f64,
    pub blend: BlendMode,
    /// A video track's sound track (track-device-sound); `None` for an audio track.
    #[serde(default)]
    pub sound: Option<TrackId>,
}

impl Track {
    pub fn new(id: TrackId, kind: LaneKind) -> Track {
        Track {
            id,
            kind,
            name: String::new(),
            height: 0.0,
            mute: false,
            solo: false,
            lock: false,
            gain_db: 0.0,
            opacity: 1.0,
            blend: BlendMode::Normal,
            fx: Vec::new(),
            fx_bypass: Vec::new(),
            fx_off: false,
            fx_auto: Vec::new(),
            masks: Vec::new(),
            sound: None,
            role: None,
            ducking: None,
            fx_in: Vec::new(),
        }
    }

    /// Row label: the user's name or the formula V1/A1/M1/C1 by rank.
    pub fn label(&self, lane: u32) -> String {
        if self.name.is_empty() { default_lane_label(self.kind, lane) } else { self.name.clone() }
    }

    pub fn props(&self) -> TrackProps {
        TrackProps {
            name: self.name.clone(),
            height: self.height,
            mute: self.mute,
            solo: self.solo,
            lock: self.lock,
            gain_db: self.gain_db,
            opacity: self.opacity,
            blend: self.blend,
            sound: self.sound,
        }
    }

    pub fn set_props(&mut self, p: &TrackProps) {
        self.name = p.name.clone();
        self.height = p.height;
        self.mute = p.mute;
        self.solo = p.solo;
        self.lock = p.lock;
        self.gain_db = p.gain_db;
        self.opacity = p.opacity;
        self.blend = p.blend;
        self.sound = p.sound;
    }

    /// Active chain slots (bypass filtered out), as for an event.
    pub fn active_fx(&self) -> Vec<FxInstance> {
        if self.fx_off {
            return Vec::new();
        }
        self.fx
            .iter()
            .enumerate()
            .filter(|(i, f)| !self.fx_bypass.get(*i).copied().unwrap_or(false) && !f.is_inert())
            .map(|(_, f)| f.clone())
            .collect()
    }

    /// The wiring aligned with `active_fx()` (fx-graph-dag D1), as an event's.
    pub fn active_fx_in(&self) -> Vec<crate::fx_graph::SlotInputs> {
        if self.fx_off || self.fx_in.is_empty() {
            return Vec::new();
        }
        crate::fx_graph::without(&self.fx_in, self.fx.len(), |i| {
            self.fx_bypass.get(i).copied().unwrap_or(false) || self.fx[i].is_inert()
        })
    }

    /// Does the track need a STAGE in the audio mix (sum → chain → level →
    /// muting): without it events are summed into the output in the former order —
    /// byte-for-byte (GOLDEN_AUDIO). Solo is decided by the caller (a set by kind).
    /// Auto-ducking (auto-ducking-by-role D1) is a stage device of its own: the
    /// compressor and the title envelopes ride the stage, so a ducked track has one
    /// even with an empty chain.
    pub fn needs_audio_stage(&self) -> bool {
        self.kind == LaneKind::Audio
            && (self.mute || self.gain_db != 0.0 || !self.active_fx().is_empty() || self.ducking.is_some())
    }

    /// Does a video track need a stage (an implicit reel in the plan): chain,
    /// level ≠ 1 or mode ≠ Normal. Video mute/solo is an exception from the
    /// composite and does not require a stage.
    pub fn needs_video_stage(&self) -> bool {
        self.kind == LaneKind::Video
            && (self.opacity != 1.0
                || self.blend != BlendMode::Normal
                || !self.active_fx().is_empty()
                || !self.masks.is_empty())
    }

    /// R.62 NOVELTY on the track: what earlier builds did not know at all and
    /// would silently lose (switches, level, blend mode, chain).
    /// Name and height are NOT included here: the name even before R.62 lived in `Track.name`
    /// of the file, the height in `ui`, and an old reader would lose at most
    /// a convenience. The file version depends on this predicate.
    pub fn has_novelty(&self) -> bool {
        self.mute
            || self.solo
            || self.lock
            || self.gain_db != 0.0
            || self.opacity != 1.0
            || self.blend != BlendMode::Normal
            || !self.fx.is_empty()
            || self.fx_off
            || !self.masks.is_empty()
            || self.sound.is_some()
    }

    /// Nothing except kind and id is set — only the envelope is written to the file.
    pub fn is_plain(&self) -> bool {
        self.name.is_empty()
            && self.height == 0.0
            && !self.mute
            && !self.solo
            && !self.lock
            && self.gain_db == 0.0
            && self.opacity == 1.0
            && self.blend == BlendMode::Normal
            && self.fx.is_empty()
            && self.fx_auto.iter().all(|a| a.is_empty())
            && !self.fx_off
            && self.masks.is_empty()
            && self.sound.is_none()
    }
}

/// Blend-mode keys for the properties passport (R.62): `Choice` stores
/// the KEY of the variant, not a number — a number would shift on insertion in the middle.
pub const BLEND_KEYS: &[&str] = &[
    "normal",
    "multiply",
    "screen",
    "add",
    "subtract",
    "darken",
    "lighten",
    "overlay",
    "difference",
];

/// Row height limit in the passport: 0 — “computed”.
pub const TRACK_HEIGHT_MAX: f64 = 400.0;

const TRACK_FLAGS: &[FlagSpec] = &[
    FlagSpec { name: "mute", default: false },
    FlagSpec { name: "solo", default: false },
    FlagSpec { name: "lock", default: false },
];

const TRACK_HEIGHT_SPEC: ParamSpec =
    ParamSpec::num("height", 0.0, TRACK_HEIGHT_MAX, 0.0, 1.0, ParamUnit::Px, ParamKind::Structural);

/// TRACK PROPERTIES PASSPORT (R.62, change B). Level, opacity,
/// height, switches and blend mode — typed properties with
/// clamping: the properties window and the editor read the limits from here, not from their own
/// literals (precedent R.33 — Gain was −24…24 in one window and −48…24 in
/// another). A track has NO curves: its key is a timeline tick, and this is the second
/// automation domain (the next change), so the rows are declared
/// `ParamKind::Structural` — `auto_params()` does not return them, and there is nothing to hang
/// a curve on, neither for the command nor for the interface.
impl HasParams for Track {
    fn param_specs(&self) -> &[ParamSpec] {
        const A: &[ParamSpec] = &[
            ParamSpec::num(
                "gain_db",
                TRACK_GAIN_MIN_DB,
                TRACK_GAIN_MAX_DB,
                0.0,
                0.1,
                ParamUnit::Db,
                ParamKind::Structural,
            ),
            TRACK_HEIGHT_SPEC,
        ];
        const V: &[ParamSpec] = &[
            ParamSpec::num("opacity", 0.0, 1.0, 1.0, 0.01, ParamUnit::Norm, ParamKind::Structural),
            TRACK_HEIGHT_SPEC,
        ];
        const S: &[ParamSpec] = &[TRACK_HEIGHT_SPEC];
        // level — BY KIND: for audio dB, for video opacity; there is no foreign
        // row on the track, otherwise a dead
        // control would hang in the properties window (UI rule 9)
        match self.kind {
            LaneKind::Audio => A,
            LaneKind::Video => V,
            _ => S,
        }
    }

    fn get_param(&self, name: &str) -> Option<f64> {
        match name {
            "gain_db" if self.kind == LaneKind::Audio => Some(self.gain_db),
            "opacity" if self.kind == LaneKind::Video => Some(self.opacity),
            "height" => Some(self.height as f64),
            _ => None,
        }
    }

    fn set_param(&mut self, name: &str, v: f64) -> bool {
        let Some(spec) = self.param_spec(name) else { return false };
        let v = v.clamp(spec.min, spec.max);
        match name {
            "gain_db" => self.gain_db = v,
            "opacity" => self.opacity = v,
            "height" => self.height = v as f32,
            _ => return false,
        }
        true
    }

    fn get_param_idx(&self, idx: usize) -> Option<f64> {
        let name = self.param_specs().get(idx)?.name.clone();
        self.get_param(&name)
    }

    fn set_param_idx(&mut self, idx: usize, v: f64) -> bool {
        let Some(name) = self.param_specs().get(idx).map(|s| s.name.clone()) else { return false };
        self.set_param(&name, v)
    }

    fn flag_specs(&self) -> &'static [FlagSpec] {
        // for service rows only the lock of the switches: there is nothing to mute and
        // solo for a morph layer (UI rule 9)
        if self.kind.has_switches() { TRACK_FLAGS } else { &TRACK_FLAGS[2..] }
    }

    fn get_flag(&self, name: &str) -> Option<bool> {
        match name {
            "mute" if self.kind.has_switches() => Some(self.mute),
            "solo" if self.kind.has_switches() => Some(self.solo),
            "lock" => Some(self.lock),
            _ => None,
        }
    }

    fn set_flag(&mut self, name: &str, v: bool) -> bool {
        match name {
            "mute" if self.kind.has_switches() => self.mute = v,
            "solo" if self.kind.has_switches() => self.solo = v,
            "lock" => self.lock = v,
            _ => return false,
        }
        true
    }

    fn extra_specs(&self) -> Vec<ParamSpec> {
        match self.kind {
            LaneKind::Video => vec![choice_spec("blend", BLEND_KEYS)],
            _ => Vec::new(),
        }
    }

    fn get_value(&self, name: &str) -> Option<ParamValue> {
        if name == "blend" && self.kind == LaneKind::Video {
            return Some(ParamValue::Choice(self.blend.tag().into()));
        }
        default_get_value(self, name)
    }

    fn set_value(&mut self, name: &str, v: &ParamValue) -> bool {
        if name == "blend"
            && self.kind == LaneKind::Video
            && let ParamValue::Choice(key) = v
        {
            let Some(b) = BlendMode::ALL.into_iter().find(|b| b.tag() == key) else { return false };
            self.blend = b;
            return true;
        }
        default_set_value(self, name, v)
    }
}

/// WHAT DOES NOT GO INTO THE FILE (R.62): the names of muted tracks and the active
/// solo by kind. Mute and solo are project content and act on the
/// export (the owner's decision), so the program MUST say so
/// before starting — both the render window and kt-cli, in one wording.
pub struct SilencedTracks {
    /// Names of muted (mute) tracks, top to bottom.
    pub muted: Vec<String>,
    /// Names of tracks in SOLO (empty — solo is not on).
    pub solo: Vec<String>,
}

impl SilencedTracks {
    pub fn is_empty(&self) -> bool {
        self.muted.is_empty() && self.solo.is_empty()
    }
}

/// Collect the list over a reel (the root or a nested one).
pub fn silenced_tracks(reel: &dyn Reel) -> SilencedTracks {
    let rows = reel.rows();
    let solo_on = |k: LaneKind| reel.tracks().iter().any(|t| t.kind == k && t.solo);
    let mut muted = Vec::new();
    let mut solo = Vec::new();
    for (i, (kind, lane)) in rows.iter().enumerate() {
        let Some(t) = reel.tracks().get(i) else { continue };
        if !kind.has_switches() {
            continue;
        }
        if t.mute || (solo_on(*kind) && !t.solo) {
            muted.push(t.label(*lane));
        }
        if t.solo {
            solo.push(t.label(*lane));
        }
    }
    SilencedTracks { muted, solo }
}

/// Formula of the label of a track without a name: V1/A1/M1/C1 by rank.
pub fn default_lane_label(kind: LaneKind, lane: u32) -> String {
    let p = match kind {
        LaneKind::Video => "V",
        LaneKind::Audio => "A",
        LaneKind::Morph => "M",
        LaneKind::Camera => "C",
    };
    format!("{p}{}", lane + 1)
}

/// Rows by the track vector: `(kind, rank within the kind)` — the definition
/// of a track number (R.56 via R.62).
pub fn rows_of_tracks(tracks: &[Track]) -> Vec<(LaneKind, u32)> {
    let mut n = LaneBases::default();
    tracks
        .iter()
        .map(|t| {
            let c = n.get_mut(t.kind);
            let r = *c;
            *c += 1;
            (t.kind, r)
        })
        .collect()
}

/// Where a NEW track of kind `kind` goes without an explicit place: after the last
/// of its kind, otherwise after the block of preceding kinds (V..A..M..C) —
/// the natural block order of the former counters, on which the
/// test scenes and the default “morph rows under audio” rest.
pub fn natural_insert_pos(tracks: &[Track], kind: LaneKind) -> usize {
    let rank = |k: LaneKind| LaneKind::ALL.iter().position(|&x| x == k).unwrap_or(0);
    let mine = rank(kind);
    let mut pos = 0;
    for (i, t) in tracks.iter().enumerate() {
        if rank(t.kind) <= mine {
            pos = i + 1;
        }
    }
    pos
}

/// Where a plugin slot sits: what the program says it by.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PluginPlace {
    Event(ClipId),
    Transition(TransitionId),
    Layer(MorphId),
    Track(LaneKind, u32),
}

/// A plugin slot of any family, as `Project::plugin_places` meets it.
enum PluginAt<'a> {
    Slot(&'a crate::plugin_slot::PluginSlot),
    Missing(&'a crate::plugin_slot::MissingSlot),
    Own,
}

impl PluginAt<'_> {
    fn of_fx(f: &FxInstance) -> PluginAt<'_> {
        match f {
            FxInstance::Plugin(p) => PluginAt::Slot(p),
            FxInstance::Missing(m) => PluginAt::Missing(m),
            _ => PluginAt::Own,
        }
    }
}

/// Index of the track of kind `kind` with rank `lane` in the vector.
pub fn track_index(tracks: &[Track], kind: LaneKind, lane: u32) -> Option<usize> {
    let mut rank = 0u32;
    for (i, t) in tracks.iter().enumerate() {
        if t.kind == kind {
            if rank == lane {
                return Some(i);
            }
            rank += 1;
        }
    }
    None
}

/// Tracks of an old file: counters, `lane_order`, names and heights in `ui`.
/// They are only READ (the migration is one-way, R.62): the writer no longer knows
/// these fields, and `normalize` turns them into the track vector.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct LegacyLanes {
    #[serde(default)]
    pub video_lanes: u32,
    #[serde(default)]
    pub audio_lanes: u32,
    #[serde(default)]
    pub morph_lanes: u32,
    #[serde(default)]
    pub camera_lanes: u32,
    #[serde(default)]
    pub lane_order: Vec<(LaneKind, u32)>,
}

impl LegacyLanes {
    pub fn is_empty(&self) -> bool {
        *self == LegacyLanes::default()
    }
}

/// Expand legacy counters into the track vector: natural order
/// V..A..M..C, then a permutation by `lane_order` (the content
/// is renumbered by the SAME mapping that is returned to the caller).
/// Names and heights (`ui`) are keyed by the OLD numbers — attached before
/// the permutation, then travel together with the object.
fn tracks_from_legacy(
    legacy: &LegacyLanes,
    need: LaneBases,
    names: &[(LaneKind, u32, String)],
    heights: &[(LaneKind, u32, f32)],
) -> Vec<Track> {
    let n = LaneBases {
        video: legacy.video_lanes.max(need.video).max(1),
        audio: legacy.audio_lanes.max(need.audio).max(1),
        morph: legacy.morph_lanes.max(need.morph),
        camera: legacy.camera_lanes.max(need.camera),
    };
    let mut out = Vec::new();
    for kind in LaneKind::ALL {
        for lane in 0..n.get(kind) {
            let mut t = Track::new(TrackId(0), kind);
            if let Some((_, _, nm)) = names.iter().find(|(k, l, _)| *k == kind && *l == lane) {
                t.name = nm.clone();
            }
            if let Some((_, _, h)) = heights.iter().find(|(k, l, _)| *k == kind && *l == lane) {
                t.height = *h;
            }
            out.push(t);
        }
    }
    out
}

/// Normalization of the display order of tracks to the actual counters (Test 49):
/// duplicates and non-existent (kind, lane) are dropped, missing ones
/// are appended at the end in the block order V..A..M..C. An empty input gives
/// the default block order.
pub fn normalize_lane_order(
    order: &[(LaneKind, u32)],
    video: u32,
    audio: u32,
    morph: u32,
    camera: u32,
) -> Vec<(LaneKind, u32)> {
    let valid = |&(k, l): &(LaneKind, u32)| match k {
        LaneKind::Video => l < video,
        LaneKind::Audio => l < audio,
        LaneKind::Morph => l < morph,
        LaneKind::Camera => l < camera,
    };
    let mut out: Vec<(LaneKind, u32)> =
        Vec::with_capacity((video + audio + morph + camera) as usize);
    for &e in order.iter().filter(|e| valid(e)) {
        if !out.contains(&e) {
            out.push(e);
        }
    }
    for (kind, n) in [
        (LaneKind::Video, video),
        (LaneKind::Audio, audio),
        (LaneKind::Morph, morph),
        (LaneKind::Camera, camera),
    ] {
        for l in 0..n {
            if !out.contains(&(kind, l)) {
                out.push((kind, l));
            }
        }
    }
    out
}

/// Rows go in ascending order of number WITHIN EACH KIND — the invariant
/// of R.56 (item 449). The order of the kinds among themselves is arbitrary: `lane_order`
/// encodes only the interleaving.
pub fn rows_are_canonical(rows: &[(LaneKind, u32)]) -> bool {
    for kind in [LaneKind::Video, LaneKind::Audio, LaneKind::Morph, LaneKind::Camera] {
        let mut prev: Option<u32> = None;
        for &(_k, l) in rows.iter().filter(|e| e.0 == kind) {
            if prev.is_some_and(|p| l <= p) {
                return false;
            }
            prev = Some(l);
        }
    }
    true
}

/// Renumbering of tracks by kind: `map(kind, old) = new` (R.56, item 449).
///
/// **The track number within a kind = ITS RANK among the rows of that kind.** Before R.56
/// the number and the row lived separately: the engine stacked video by NUMBER
/// (`(Reverse(lane), start)` in `VideoRenderer::build_reel`), while the screen
/// showed by `lane_order`. A track added from the morph-row menu
/// got the largest number — that is, the BOTTOM layer — and was drawn
/// third from the top: “put the video under the ceiling and it is not visible” (the complaint
/// of the owner, R.56 item 2). The rule removes the discrepancy in the model without touching
/// the engine; item 50 promised “z-order == screen” and was broken in two places of the UI.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LanePerm {
    pub video: Vec<u32>,
    pub audio: Vec<u32>,
    pub morph: Vec<u32>,
    pub camera: Vec<u32>,
}

impl LanePerm {
    /// The rank of each track among the rows of its kind. `rows` must be
    /// NORMALIZED (each track exactly once) — otherwise the ranks lie.
    pub fn from_rows(rows: &[(LaneKind, u32)], n: LaneBases) -> LanePerm {
        let mut p = LanePerm::identity(n);
        for kind in [LaneKind::Video, LaneKind::Audio, LaneKind::Morph, LaneKind::Camera] {
            let v = p.of_mut(kind);
            for (rank, &(_, old)) in rows.iter().filter(|e| e.0 == kind).enumerate() {
                if let Some(slot) = v.get_mut(old as usize) {
                    *slot = rank as u32;
                }
            }
        }
        p
    }

    pub fn identity(n: LaneBases) -> LanePerm {
        let id = |k: u32| (0..k).collect::<Vec<u32>>();
        LanePerm {
            video: id(n.video),
            audio: id(n.audio),
            morph: id(n.morph),
            camera: id(n.camera),
        }
    }

    pub fn is_identity(&self) -> bool {
        [&self.video, &self.audio, &self.morph, &self.camera]
            .iter()
            .all(|v| v.iter().enumerate().all(|(i, &l)| i as u32 == l))
    }

    fn of(&self, k: LaneKind) -> &[u32] {
        match k {
            LaneKind::Video => &self.video,
            LaneKind::Audio => &self.audio,
            LaneKind::Morph => &self.morph,
            LaneKind::Camera => &self.camera,
        }
    }

    fn of_mut(&mut self, k: LaneKind) -> &mut Vec<u32> {
        match k {
            LaneKind::Video => &mut self.video,
            LaneKind::Audio => &mut self.audio,
            LaneKind::Morph => &mut self.morph,
            LaneKind::Camera => &mut self.camera,
        }
    }

    /// New track number. A number outside the counter stays as it is: there is nothing to
    /// renumber, and the format reader must not panic on someone else's garbage.
    pub fn map(&self, k: LaneKind, lane: u32) -> u32 {
        self.of(k).get(lane as usize).copied().unwrap_or(lane)
    }

    /// Reorder the `(kind, track)` keys — areas, order rows.
    pub fn remap_keys(&self, keys: &mut [(LaneKind, u32)]) {
        for e in keys.iter_mut() {
            e.1 = self.map(e.0, e.1);
        }
    }

    /// Reorder the tables that carry payload: track names and heights.
    pub fn remap_keyed<T>(&self, items: &mut [(LaneKind, u32, T)]) {
        for e in items.iter_mut() {
            e.1 = self.map(e.0, e.1);
        }
    }

    /// Key `(ClipKind, lane)` — this is how foreign OTIO tracks are addressed.
    pub fn map_clip(&self, k: ClipKind, lane: u32) -> u32 {
        self.map(
            match k {
                ClipKind::Video => LaneKind::Video,
                ClipKind::Audio => LaneKind::Audio,
            },
            lane,
        )
    }
}

/// Synchronization of the display vector on track INSERTION (lane >= at of this
/// kind shifted by +1): the new row goes right above the former `at`
/// (now at+1); if there is none, at the end (Test 49).
pub fn lane_order_insert(rows: &mut Vec<(LaneKind, u32)>, kind: LaneKind, at: u32) {
    for e in rows.iter_mut() {
        if e.0 == kind && e.1 >= at {
            e.1 += 1;
        }
    }
    let pos = rows.iter().position(|&(k, l)| k == kind && l == at + 1).unwrap_or(rows.len());
    rows.insert(pos, (kind, at));
}

/// Synchronization of the display vector on track DELETION (Test 49).
pub fn lane_order_remove(rows: &mut Vec<(LaneKind, u32)>, kind: LaneKind, at: u32) {
    rows.retain(|&(k, l)| !(k == kind && l == at));
    for e in rows.iter_mut() {
        if e.0 == kind && e.1 > at {
            e.1 -= 1;
        }
    }
}

/// The track label by the formula — see `Project::track_label` for the user's
/// name (R.62: names live on the track object).
pub fn lane_label(kind: LaneKind, lane: u32) -> String {
    default_lane_label(kind, lane)
}

/// Half-open region [start, end), start < end.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Region {
    pub start: Tick,
    pub end: Tick,
}

impl Region {
    pub fn normalized(a: Tick, b: Tick) -> Option<Region> {
        let (start, end) = if a <= b { (a, b) } else { (b, a) };
        let start = Tick(start.0.max(0));
        (end > start).then_some(Region { start, end })
    }

    pub fn contains(&self, t: Tick) -> bool {
        self.start <= t && t < self.end
    }

    pub fn intersects_clip(&self, c: &ClipEvent) -> bool {
        c.start < self.end && c.start + c.duration > self.start
    }
}

/// The pitch-shift engine (R.48, F-AUD-013). The choice is one for the whole edit:
/// the algorithm is a CHOICE FOR THE MATERIAL, and it is heard on transients.
/// `Wsola` — time domain: a hit stays a hit, dense polyphony gives
/// a light “rustle” at the grain joins. `Vocoder` — spectral: the backing parts and
/// the synths travel cleanly, a hit smears. Default — Wsola: it is cheaper and
/// safer on speech, which is what is worked with more often.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PitchEngine {
    #[default]
    Wsola,
    Vocoder,
}

/// The picture precision of a project or a composition (hdr-sources-to-sdr D8, the owner's
/// kkt-26.11.20 A25 line 33: "it should be decided from the project-composition settings: if enabled
/// the f16 track so it is fine, if not - the fast i8"). `Eight` — today's fast
/// 8-bit path; `Deep` — the 16-bit float path that keeps an HDR source's highlights and bits.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Precision {
    #[default]
    Eight,
    Deep,
}

impl Precision {
    pub const fn is_default(&self) -> bool {
        matches!(self, Precision::Eight)
    }

    /// The deep form ("16-bit float (HDR)").
    pub const fn is_deep(&self) -> bool {
        matches!(self, Precision::Deep)
    }
}

fn is_default_precision(p: &Precision) -> bool {
    p.is_default()
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ProjectSettings {
    pub fps: u32,
    pub width: u32,
    pub height: u32,
    pub sample_rate: u32,
    /// The pitch engine (R.48): the default is not written to the file — old projects
    /// are byte-stable.
    #[serde(default, skip_serializing_if = "is_default_pitch_engine")]
    pub pitch_engine: PitchEngine,

    /// The segment shape of NEW keys (R.61).
    ///
    /// It lives in the PROJECT, not in the program settings: a machine setting
    /// would give “one file — two behaviours” (the lesson of `Lock Envelopes to
    /// Events` in Vegas), and the project would stop describing itself.
    /// Changing the default does NOT touch keys already placed — for this there is
    /// the command “apply the shape to all segments”.
    /// The default is not written to the file: former projects are byte-stable.
    #[serde(default, skip_serializing_if = "SegShape::is_default")]
    pub default_shape: SegShape,
    /// The frame-conform rule BY DEFAULT (R.62): applies to all
    /// events with `Conform::Project`, retroactively. The default “fit”
    /// is not written — former files are byte-stable.
    #[serde(default, skip_serializing_if = "is_default_rule")]
    pub conform: ConformRule,
    /// Settings have been set EXPLICITLY (the settings window applied). While `false`,
    /// the first clip into an empty project sets the raster and fps (rule 20: an explicit
    /// decision is not touched by placement). `false` is not written.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub settings_explicit: bool,
    /// The picture precision (hdr-sources-to-sdr D8). Not a property of an event or a track.
    /// Written to the file ONLY when it is 16-bit — an 8-bit project is byte-identical to
    /// before, and the field raises the format by content (`PROJECT_FILE_VERSION_DEEP`).
    #[serde(default, skip_serializing_if = "is_default_precision")]
    pub precision: Precision,
}

fn is_default_rule(r: &ConformRule) -> bool {
    *r == ConformRule::default()
}

fn is_default_pitch_engine(e: &PitchEngine) -> bool {
    *e == PitchEngine::default()
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MediaRef {
    pub id: MediaId,
    /// Path relative to the project file.
    pub path: String,
    /// Material duration, IF IT IS KNOWN (R.63 item 2).
    ///
    /// The model does not obtain it itself and cannot (law P: what lies
    /// at an address is a property of the SOURCE). It is written by whoever OPENED
    /// the source: kt-app on placing and syncing media, kt-cli on probe,
    /// the file reader — from the envelope. Hence `Option`: a generator and
    /// a reel have no duration of their own, and a file not yet opened has had it
    /// measured by nobody yet, and in these cases there is no trim limit — as it
    /// always was.
    ///
    /// Why the model needs to know this. Before R.63 `trim_max_end` of a non-mirrored
    /// event returned `i64::MAX / 4`: the right edge could be dragged
    /// as far to the right as you like, past the end of the material, and nobody said
    /// anything about it. Exactly so for the owner, the event became 316.967 s long with a
    /// file of 226.268 s — the last 11.5 s of material “sounded” as silence and
    /// were counted as underruns (R.63 item 2).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub duration: Option<Tick>,
    /// A saved frame's origin (save-frame D13): this picture is the frame of a moment of the edit, and may follow it.
    /// A picture dropped in from a file has none. Format 18 by content.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub still_of: Option<StillOrigin>,
}

/// Where a saved frame came from (save-frame D13): the moment, the composition it was taken inside (`None` — the root),
/// its size, the moment's content key when it was rendered, and whether it follows the edit.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct StillOrigin {
    pub at: Tick,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reel: Option<MediaId>,
    pub size: (u32, u32),
    pub key: u64,
    #[serde(default)]
    pub sync: StillSync,
}

/// A saved frame's sync (the owner's G20): the classic still that never changes (the default), one updated by hand, one
/// updated by itself at rest.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StillSync {
    #[default]
    Off,
    Hand,
    Auto,
}

impl Project {
    /// A saved frame's origin on any media (save-frame D13): format 18 by content.
    pub fn has_still_origins(&self) -> bool {
        self.media.iter().any(|m| m.still_of.is_some())
    }

    /// Length of the material of this media, if someone has measured it (R.63).
    /// The only door: a reel has no duration of its own (its content
    /// ends by itself); a generator never has one at all.
    pub fn media_duration(&self, id: MediaId) -> Option<Tick> {
        self.media.iter().find(|m| m.id == id).and_then(|m| m.duration).filter(|d| d.0 > 0)
    }
}

impl MediaRef {
    /// Media without a known duration — the usual case on creation.
    pub fn new(id: MediaId, path: impl Into<String>) -> MediaRef {
        MediaRef { id, path: path.into(), duration: None, still_of: None }
    }

    /// The same, but the duration has already been measured by the one who opened the source.
    pub fn with_duration(id: MediaId, path: impl Into<String>, duration: Tick) -> MediaRef {
        MediaRef { id, path: path.into(), duration: Some(duration), still_of: None }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ClipEvent {
    pub id: ClipId,
    #[serde(default)]
    pub link_group: Option<GroupId>,
    pub kind: ClipKind,
    /// z-order for video (lower = higher), mix track for audio.
    pub lane: u32,
    pub start: Tick,
    pub duration: Tick,
    pub source_in: Tick,
    pub media: MediaId,
    #[serde(default)]
    pub gain_db: f32,
    /// Reverse of the source (audio and video are read backwards; the FX chain
    /// is applied AFTER the reverse). serde default — old files are stable.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub reversed: bool,
    #[serde(default)]
    pub fx: Vec<FxInstance>,
    /// Bypass flags of the slots (item 2 of v1.3): true = the slot is OFF. Parallel to
    /// fx (indices); shorter than fx = the tail is on. An empty one is not serialized.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub fx_bypass: Vec<bool>,
    /// Video opacity 0..1 (R.28, item 12 — the event's “level” as in
    /// Vegas: a line along the top of the clip, dragged with the mouse). For audio the role of level
    /// is played by `gain_db`. The default 1.0 is not serialized — old files
    /// are byte-stable.
    #[serde(default = "one_f32", skip_serializing_if = "is_one_f32")]
    pub opacity: f32,
    /// Automation of video-FX parameters (R.30): curves per slot,
    /// parallel to `fx` (like fx_bypass; shorter than fx = the tail without curves).
    /// Domain t — clip progress 0..1 (like CamMotion and cameras). An empty
    /// vector is not serialized — old files are byte-stable; in .otio
    /// the curves travel inside the effect's kt envelope and raise the file to v2
    /// (an old reader would silently lose them — the R.29 rule).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub fx_auto: Vec<Vec<ParamCurve>>,
    /// The chain's wiring (fx-graph-dag D1): slot `i`'s inputs when they are not the slot before,
    /// parallel to `fx`, shorter = the tail is the line, EMPTY = a line (not written, so a line's
    /// file is byte for byte as before). Canonical by `fx_graph::canonical`; checked by
    /// `fx_graph::check`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub fx_in: Vec<crate::fx_graph::SlotInputs>,
    /// The master switch of the WHOLE event chain (R.33, the user's
    /// request: “there is no master checkbox to switch off the current
    /// fx-chain”). It differs from slot bypass in that it does not touch their
    /// state: switch it back on — the chain is the same. The default (on)
    /// is not serialized, files are byte-stable.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub fx_off: bool,
    /// Generator kind WITH VALUES (R.59, stage 2).
    ///
    /// `Some` if and only if `media` is a generator; the kind itself
    /// must match the kind in the media path (`gen_kind_path`); this is
    /// checked by `validate`. Before this round the values lay in the media
    /// path, that is, they were shared by all places of use, and “a second
    /// release with a different title” had physically nowhere to be written.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub r#gen: Option<crate::GeneratorKind>,
    /// Parameter curves of the generator. Domain `t` — the MATERIAL TICK, as in
    /// `fx_auto`: the key is glued to the material, not to the length of the event.
    /// They are resolved by the SOURCE through its own `pts`, not by the frame plan.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub gen_auto: Vec<ParamCurve>,
    /// What an audio-reactive generator HEARS (second-source-input: the former `track` row): a sound
    /// source, the kind's declared one. `None` — it hears nothing and draws silence.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gen_source: Option<crate::sources::SourceRef>,
    /// Overrides of the PUBLIC parameters of the REEL this event points to
    /// (R.59, stage 3).
    ///
    /// They are legal only on an instance of a nested clip and only for the PUBLISHED
    /// (the owner's decision: “an instance overrides only the
    /// published”). This is the only place where one can put the
    /// difference of an instance from the reel: a nested clip for us is a REFERENCE, and an edit
    /// of the reel reaches all places by itself.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub overrides: Vec<Override>,
    /// The leading “Geometry” node (R.62). Does not take part in an audio event.
    /// The default is not serialized — former files are byte-stable;
    /// an event without the node is identical to the node “follow the project”.
    #[serde(default, skip_serializing_if = "EventGeometry::is_default")]
    pub geometry: EventGeometry,
    /// Position of the leading node in the chain: before the slot `fx[geometry_pos]`
    /// (0 — first, `fx.len()` — last). Effects BEFORE it work in
    /// the source space, AFTER it — on the canvas.
    #[serde(default, skip_serializing_if = "is_zero_usize")]
    pub geometry_pos: usize,
    /// Parameter curves of the leading node (domain — the material tick, as in
    /// `fx_auto`). The engine puts them into the node's slot on materialization.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub geometry_auto: Vec<ParamCurve>,
    /// Masks of the picture and of each effect slot (shape-masks). Empty — not serialized:
    /// a maskless event is byte for byte as before.
    #[serde(default, skip_serializing_if = "crate::mask::EventMasks::is_empty")]
    pub masks: crate::mask::EventMasks,
    /// Synced frame holds (frame-hold-kinds D1): the event pauses on a frame of its own, no copy. Sorted by where they
    /// stand, not overlapping; empty — not written (format 17 by content).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub holds: Vec<Hold>,
    /// A role the person marked the event with (auto-ducking-by-role D3): on an event of ANY
    /// kind; what it marks is a section of the rules that read the role. The effective role is
    /// this one, else the track's (`roles::effective_role`). `None` is not written — old files
    /// are byte-stable.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub role: Option<String>,
    /// The event's trackers (point-tracker D1): points or a plane that follow the picture,
    /// their samples per material frame project content behind one pointer. Empty — not
    /// written: an untracked event is byte for byte as before. Split gives both halves the
    /// tracker (`clip_slice` carries it), a pasted event brings it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub trackers: Vec<crate::tracker::Tracker>,
}

fn is_zero_usize(v: &usize) -> bool {
    *v == 0
}

fn one_f32() -> f32 {
    1.0
}

fn is_one_f32(v: &f32) -> bool {
    *v == 1.0
}

impl ClipEvent {
    /// The active FX chain (without bypass slots) — the only kind of chain
    /// that the engine and the renderers see.
    pub fn active_fx(&self) -> Vec<FxInstance> {
        if self.fx_off {
            return Vec::new();
        }
        self.fx
            .iter()
            .enumerate()
            .filter(|(i, f)| !self.fx_bypass.get(*i).copied().unwrap_or(false) && !f.is_inert())
            .map(|(_, f)| f.clone())
            .collect()
    }

    /// Automation curves aligned with active_fx(): bypass slots
    /// drop out TOGETHER with their curves (R.30) — otherwise a curve would stick
    /// to someone else's slot.
    pub fn active_fx_auto(&self) -> Vec<Vec<ParamCurve>> {
        if self.fx_off {
            return Vec::new();
        }
        self.fx
            .iter()
            .enumerate()
            .filter(|(i, f)| !self.fx_bypass.get(*i).copied().unwrap_or(false) && !f.is_inert())
            .map(|(i, _)| self.fx_auto.get(i).cloned().unwrap_or_default())
            .collect()
    }

    /// Every curve the event carries in its material's time, wherever its owner keeps it: the slots, the
    /// generator, the leading Geometry node, the masks. A rule for "the event's curves" asks this, never
    /// the lists by name (found-defects 838: a list forgotten at each place, another one every time).
    pub fn curves(&self) -> impl Iterator<Item = &ParamCurve> {
        let masks = self.masks.iter().flat_map(|(_, m)| &m.auto);
        self.fx_auto.iter().flatten().chain(&self.gen_auto).chain(&self.geometry_auto).chain(masks)
    }

    pub fn curves_mut(&mut self) -> impl Iterator<Item = &mut ParamCurve> {
        let masks = self.masks.picture.iter_mut().chain(self.masks.slots.iter_mut().flatten()).flat_map(|m| &mut m.auto);
        self.fx_auto.iter_mut().flatten().chain(&mut self.gen_auto).chain(&mut self.geometry_auto).chain(masks)
    }

    /// The MODEL adds a time kind to the event: at the end of a line, at the end of the trunk of a chain
    /// that branches (its read is a line, and the speed is the whole event's). The place it took.
    pub(crate) fn add_time_slot(&mut self, f: FxInstance) -> usize {
        let n = self.fx.len();
        let at = crate::fx_graph::trunk_len(&self.fx_in, n);
        crate::fx_graph::insert_lead(&mut self.fx_in, n, at);
        self.fx.insert(at, f);
        if at < self.fx_auto.len() {
            self.fx_auto.insert(at, Vec::new());
        }
        if at < self.fx_bypass.len() {
            self.fx_bypass.insert(at, false);
        }
        self.slot_came(at);
        at
    }

    /// What of the event follows a slot the MODEL inserted: the slot masks (the leading Geometry node
    /// keeps its place: a slot joins at the trunk's end, never before it; the curves and the switch are
    /// the inserter's).
    pub(crate) fn slot_came(&mut self, at: usize) {
        if at < self.masks.slots.len() {
            self.masks.slots.insert(at, Vec::new());
        }
    }

    /// What of the event follows a slot the MODEL removed from its chain: the slot's masks and the leading
    /// Geometry node's place (its curves, switch and wires are the remover's).
    pub(crate) fn slot_gone(&mut self, i: usize) {
        if i < self.masks.slots.len() {
            self.masks.slots.remove(i);
        }
        self.masks.canonicalize();
        if self.geometry_pos > i {
            self.geometry_pos -= 1;
        }
    }

    /// The wiring aligned with `active_fx()` (fx-graph-dag D1): a dropped slot's readers read its
    /// input, as a bypassed slot passes it. Empty for a line.
    pub fn active_fx_in(&self) -> Vec<crate::fx_graph::SlotInputs> {
        if self.fx_off || self.fx_in.is_empty() {
            return Vec::new();
        }
        crate::fx_graph::without(&self.fx_in, self.fx.len(), |i| {
            self.fx_bypass.get(i).copied().unwrap_or(false) || self.fx[i].is_inert()
        })
    }
}

/// Automation keyframe of a parameter.
///
/// `t` — the position IN THE SOURCE MATERIAL (ticks in the coordinate system of
/// `source_in`), not the clip progress (R.33, the user's decision “keys
/// are glued to the material, as in Premiere/AE”). All the rest of the behaviour follows from this:
/// trimming hides and reveals keys without distorting the
/// animation; a cut gives each half its piece of the curve; a reverse
/// mirrors the animation together with the material; a change of speed in audio pulls the
/// keys along. No geometric command touches keys —
/// the gluing is ensured by the REPRESENTATION, not by the command code.
///
/// Before R.33 here was a 0..1 share of the event's length: trimming stretched the
/// animation, and `Split` copied the curve entirely into both halves.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct AutoKey {
    pub t: Tick,
    pub v: f64,
    /// The segment shape AFTER this key (R.61). Before R.61 the shape was one for
    /// the whole curve — the boolean `ParamCurve::ease` — and neither “this section as a step”
    /// nor a zigzag could be expressed by it.
    ///
    /// For the last key the field has no effect: there is no segment to its right.
    /// The default (`Smooth { tension: 1.0 }`) computes EXACTLY the former
    /// `smoothstep01` and is not serialized — the bytes of old files and
    /// `GOLDEN_*` do not move.
    #[serde(default, skip_serializing_if = "SegShape::is_default")]
    pub shape: SegShape,
}

impl AutoKey {
    /// A key with the default shape. A constructor, not a literal: the shape field was
    /// added later, and rewriting a hundred and twenty literals across the tree
    /// for each new field is a second way to forget one of them.
    pub const fn at(t: Tick, v: f64) -> AutoKey {
        AutoKey { t, v, shape: SegShape::DEFAULT }
    }

    /// A key with an explicit segment shape after it.
    pub const fn shaped(t: Tick, v: f64, shape: SegShape) -> AutoKey {
        AutoKey { t, v, shape }
    }

    /// Set one shape on all keys — “apply to all segments”.
    pub fn all_shaped(mut keys: Vec<AutoKey>, shape: SegShape) -> Vec<AutoKey> {
        for k in &mut keys {
            k.shape = shape;
        }
        keys
    }

    /// A piecewise-linear curve in one line (a frequent case in tests and in
    /// paths where smoothing is forbidden — for example for the speed of a warp).
    pub fn linear(keys: Vec<AutoKey>) -> Vec<AutoKey> {
        AutoKey::all_shaped(keys, SegShape::Linear)
    }
}

/// Insert a key, preserving the SHAPE OF THE SEGMENT it divides (R.61).
///
/// The only insertion rule for the whole program. A key placed
/// in the middle of a zigzag must leave the zigzag on both sides: otherwise a click on the
/// graph would silently turn the curve into a smoothing. For the speed of a warp the
/// same rule saves from a validation failure — there all segments are straight, and
/// the new key is straight by inheritance, not by lucky chance.
///
/// `keys` stays sorted; a key at the same position is replaced.
pub fn insert_key(keys: &mut Vec<AutoKey>, at: Tick, v: f64, default: SegShape) {
    // shape of the divided segment = the shape of the nearest key on the LEFT; if none on the left —
    // the shape of the first; if there are no keys at all — the project default
    let shape =
        keys.iter().rev().find(|k| k.t <= at).or_else(|| keys.first()).map_or(default, |k| k.shape);
    keys.retain(|k| k.t != at);
    keys.push(AutoKey::shaped(at, v, shape));
    keys.sort_by_key(|k| k.t.0);
}

/// Zigzag profile: what exactly the segment jitters with.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ZigProfile {
    /// Triangle — the cheapest and the most “hand-made” looking.
    #[default]
    Triangle,
    /// Square: the value jumps between two levels.
    Square,
    /// Sine — the only smooth one of the three.
    Sine,
}

/// Shape of the segment between two adjacent keys (R.61).
///
/// The set is CLOSED, and each kind has ITS OWN parameters — not one common
/// “stiffness” number. This is because the zigzag is recognized as a segment shape
/// (the owner's decision, a revision of verdict F-AUT-009 item 3), and one number is too little for it:
/// periods, amplitude and profile are needed as well.
///
/// Each shape is a CLOSED function `(s ∈ [0,1], a, b, parameters)` without
/// state: both post-FX memoization and determinism rest on this.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(tag = "s", rename_all = "snake_case")]
pub enum SegShape {
    /// Straight: the value goes linearly from `a` to `b`.
    Linear,
    /// Third order. `tension = 1` — exactly the former `smoothstep01`;
    /// 0 degenerates into a straight line, above one — sharper at the ends.
    Smooth { tension: f64 },
    /// Step: until the next key the left one's value is held.
    Hold,
    /// Soft start, sharp arrival.
    EaseIn { tension: f64 },
    /// Sharp start, soft arrival.
    EaseOut { tension: f64 },
    /// Jitter around the line `a → b`.
    ///
    /// **The amplitude is in UNITS OF THE PARAMETER, not as a share of the difference `b − a`**:
    /// the most frequent zigzag is jitter around a CONSTANT value, where
    /// the difference is zero, and a share would collapse the feature exactly where it
    /// is needed. Clamping to the target limits is done by the caller — the property passport
    /// knows them, the shape does not.
    Zigzag { periods: f64, amplitude: f64, profile: ZigProfile },
    /// SEGMENT FORMULA (R.67): a text with its own evaluator and variables
    /// `s` (share of the path 0..1), `a` and `b` (end values), `t` (seconds from the
    /// left key). The ends are set by the formula itself — as for a step, it is allowed
    /// not to coincide with the key. An uncomputable text is rejected by
    /// validation; on a segment an evaluation error (division by zero at one
    /// point) gives a straight line between the ends, not a silent zero.
    ///
    /// The text lives in the interner (`ExprId`): the shape and the key stay `Copy`,
    /// as all the rest of the curve code holds them; the text travels to the file.
    Formula { expr: ExprId },
}

/// Interned text of the segment formula (R.67): a `Copy` handle instead of a
/// `String`, so that `SegShape`/`AutoKey` do not lose `Copy`. Identical text —
/// one handle (equality of shapes = equality of texts). The table only
/// grows — by the number of DIFFERENT texts a person has typed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ExprId(u32);

static EXPRS: std::sync::OnceLock<std::sync::Mutex<Vec<String>>> = std::sync::OnceLock::new();

impl ExprId {
    /// Handle to the text: the same text — the same handle.
    pub fn intern(text: &str) -> ExprId {
        let m = EXPRS.get_or_init(|| std::sync::Mutex::new(Vec::new()));
        let mut v = m.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(i) = v.iter().position(|s| s == text) {
            return ExprId(i as u32);
        }
        v.push(text.to_string());
        ExprId((v.len() - 1) as u32)
    }

    /// The segment formula COMPILED over `SEGMENT_VARS` (compiled-curves); `None` — the text does
    /// not parse (validation names it where it is typed; the segment reads as a straight line).
    ///
    /// Once per text per thread: the curve reads it per sample (a speed curve sampled every 5 ms, a
    /// link per frame, a graph per pixel), and the former path locked the interner, cloned the text,
    /// looked it up in a parse cache by string and built a map of four allocated names per reading.
    /// The handle indexes a table that only grows, as the interner does.
    pub fn compiled(self) -> Option<std::rc::Rc<crate::formula::Compiled>> {
        thread_local! {
            static COMPILED: std::cell::RefCell<Vec<Option<Option<std::rc::Rc<crate::formula::Compiled>>>>> =
                const { std::cell::RefCell::new(Vec::new()) };
        }
        let i = self.0 as usize;
        if let Some(Some(f)) = COMPILED.with(|c| c.borrow().get(i).cloned()) {
            return f;
        }
        let f = crate::formula::Formula::parse(&self.text())
            .ok()
            .map(|f| std::rc::Rc::new(f.compile(SEGMENT_VARS)));
        COMPILED.with(|c| {
            let mut c = c.borrow_mut();
            if c.len() <= i {
                c.resize(i + 1, None);
            }
            c[i] = Some(f.clone());
        });
        f
    }

    /// The formula text.
    pub fn text(self) -> String {
        let m = EXPRS.get_or_init(|| std::sync::Mutex::new(Vec::new()));
        let v = m.lock().unwrap_or_else(|e| e.into_inner());
        v.get(self.0 as usize).cloned().unwrap_or_default()
    }
}

/// The interner index of a segment formula — a key word of the profile memo (compiled-curves): one
/// index per text for the life of the process, as long as the memo lives.
pub(crate) fn expr_index(e: ExprId) -> u64 {
    e.0 as u64
}

impl Serialize for ExprId {
    fn serialize<S: serde::Serializer>(&self, ser: S) -> Result<S::Ok, S::Error> {
        ser.serialize_str(&self.text())
    }
}

impl<'de> Deserialize<'de> for ExprId {
    fn deserialize<D: serde::Deserializer<'de>>(de: D) -> Result<ExprId, D::Error> {
        let s = String::deserialize(de)?;
        Ok(ExprId::intern(&s))
    }
}

impl Default for SegShape {
    fn default() -> SegShape {
        SegShape::DEFAULT
    }
}

impl SegShape {
    /// The default — the former smoothing of the curve (`ease = true`).
    pub const DEFAULT: SegShape = SegShape::Smooth { tension: 1.0 };

    pub fn is_default(&self) -> bool {
        *self == SegShape::DEFAULT
    }

    /// Value ON THE SEGMENT: `s` — the share of the path from the left key to the right one.
    ///
    /// The ends must coincide with the key values for all shapes except
    /// the step and the formula: otherwise the curve would tear at every key.
    /// A segment formula without time (`t` = 0) — for places where there are no seconds from
    /// the left key; the curve calls `at_t`.
    pub fn at(&self, s: f64, a: f64, b: f64) -> f64 {
        self.at_t(s, a, b, 0.0)
    }

    /// The same with `secs` — seconds from the left key (the variable `t` in
    /// the segment formula). For other shapes `secs` is not read.
    pub fn at_t(&self, s: f64, a: f64, b: f64, secs: f64) -> f64 {
        let s = s.clamp(0.0, 1.0);
        match self {
            SegShape::Linear => a + (b - a) * s,
            SegShape::Hold => {
                if s >= 1.0 {
                    b
                } else {
                    a
                }
            }
            // `tension = 1` must give EXACTLY `s*s*(3-2s)`: on this
            // rest GOLDEN_* and the frozen oracle t695b.
            SegShape::Smooth { tension } => {
                let k = tension.clamp(0.0, 4.0);
                let k: f64 = k;
                // the ends of the tension scale are computed EXACTLY, not by the
                // blending formula: `s + (w − s)·1` is arithmetically equal to `w`, but
                // in floating point it is not, and the default would diverge from the
                // former smoothing in the last bit, shifting GOLDEN_*
                let f = if k == 1.0 {
                    s * s * (3.0 - 2.0 * s)
                } else if k == 0.0 {
                    s
                } else {
                    let w = s * s * (3.0 - 2.0 * s);
                    s + (w - s) * k
                };
                a + (b - a) * f
            }
            SegShape::EaseIn { tension } => {
                let k = tension.clamp(0.0, 4.0).max(f64::MIN_POSITIVE);
                a + (b - a) * s.fpowf(1.0 + k)
            }
            SegShape::EaseOut { tension } => {
                let k = tension.clamp(0.0, 4.0).max(f64::MIN_POSITIVE);
                a + (b - a) * (1.0 - (1.0 - s).fpowf(1.0 + k))
            }
            // compiled once per text (compiled-curves): the slots are `SEGMENT_VARS` in order
            SegShape::Formula { expr } => match expr.compiled().and_then(|f| f.eval(&[s, a, b, secs]).ok()) {
                Some(v) => v,
                None => a + (b - a) * s,
            },
            SegShape::Zigzag { periods, amplitude, profile } => {
                let (periods, amplitude, profile) = (*periods, *amplitude, *profile);
                let base = a + (b - a) * s;
                // the ends must coincide with the keys: the window damps the jitter
                // at the edges, otherwise the curve would tear at every key.
                // A parabola, not a sine: `sin(pi)` in floating point equals
                // 1.2e-16, and the right end would not converge with the key EXACTLY.
                let win = 4.0 * s * (1.0 - s);
                let ph = s * periods.abs().min(1024.0);
                let w = match profile {
                    ZigProfile::Triangle => {
                        let f = (ph * 2.0).rem_euclid(2.0);
                        if f <= 1.0 { f * 2.0 - 1.0 } else { 3.0 - f * 2.0 }
                    }
                    ZigProfile::Square => {
                        if ph.rem_euclid(1.0) < 0.5 {
                            1.0
                        } else {
                            -1.0
                        }
                    }
                    ZigProfile::Sine => (2.0 * std::f64::consts::PI * ph).fsin(),
                };
                base + amplitude * w * win
            }
        }
    }
}

/// A curve of one parameter of one FX slot. The shape of EACH segment lives
/// on its left key (`AutoKey::shape`, R.61); beyond the edges — the end
/// values. The parameter name is the snake_case of the variant's field (as in the file);
/// an orphan curve (the name does not fit the variant) silently does not act —
/// validation catches it on load/commands.
#[derive(Debug, Clone, PartialEq)]
pub struct ParamCurve {
    pub param: String,
    pub keys: Vec<AutoKey>,
    /// WHERE the values come from (R.59, item 466). Today — keys only;
    /// a formula and a link to another property take up a place in the schema, but
    /// are rejected by validation: the place for them was introduced IN ADVANCE, so that
    /// a future evaluator would not require breaking the format, and a file with
    /// an uncomputable curve fails loudly rather than drawing the wrong thing.
    ///
    /// The field is not written while the source is keys: the bytes of old files do not
    /// move by a single character. The serialization of the curve is its own (see below),
    /// so there are no serde attributes on the fields.
    pub source: CurveSource,
}

/// Whether the formula text reads the name `name` (by parsing, not by substring:
/// `k` inside `clamp` is not a variable).
fn expr_reads(expr: &str, name: &str) -> bool {
    crate::formula::Formula::parse(expr).is_ok_and(|f| f.reads.iter().any(|r| r == name))
}

/// The curve's wire format in the file (R.61, D1b).
///
/// In the MODEL the shape lives on the key; in the FILE it is written BY CONTENT —
/// by the same rule as the envelope version. A curve whose keys all
/// carry one expressible shape is written with the FORMER `ease` field, and not a single
/// byte moves; a shape different from it travels on its own key and
/// raises the file to v10.
///
/// Without this, a simple removal of `ease` would shift the bytes of EVERY file with
/// curves — that is, it would break “a file without novelties stays the same”
/// (t433b across all fixtures and the golden `demo-3d.otio`, t189b).
#[derive(Serialize, Deserialize)]
struct KeyWire {
    t: Tick,
    v: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    shape: Option<SegShape>,
}

#[derive(Serialize, Deserialize)]
struct CurveWire {
    param: String,
    #[serde(default = "default_true")]
    ease: bool,
    keys: Vec<KeyWire>,
    #[serde(default, skip_serializing_if = "CurveSource::is_keys")]
    source: CurveSource,
}

impl ParamCurve {
    /// The shape that the former boolean field `ease` expresses, TAKING INTO ACCOUNT THE NAME
    /// of the parameter (R.63): `true` — third order with the former smoothing,
    /// `false` — a straight line, and for the SPEED of a warp — always a straight line.
    ///
    /// About speed this is not a concession to the validator but a correct translation. Before R.61
    /// the warp map did not read the `ease` field AT ALL (only `cam_at` of the camera read it):
    /// the speed curve always sounded piecewise-linear, whatever the boolean was.
    /// By expanding `ease: true` into “smooth”, the R.61 reader
    /// invented a shape that had never existed in the sound — and the owner's file
    /// (14 `rate` curves) stopped opening at all
    /// (then `RateShapeMustBeLinear`, R.63 item 1). The reader knows the parameter name,
    /// so it knows the one and only shape that was ever heard.
    ///
    /// An EXPLICIT shape on a key (the `shape` field, files with v10) is not touched here:
    /// since slowed-reverb-is-an-event speed takes every shape (sampled by
    /// `rate_profile_keys`), so an explicit shape is honoured as written.
    pub fn implied_shape_of(param: &str, ease: bool) -> SegShape {
        if param == "rate" {
            SegShape::Linear
        } else if ease {
            SegShape::DEFAULT
        } else {
            SegShape::Linear
        }
    }
}

impl ParamCurve {
    /// Whether the curve has a SEGMENT formula (R.67): such a curve the renderer
    /// does not evaluate itself — the resolver expands it into keys on the frame grid.
    pub fn has_formula_segments(&self) -> bool {
        self.keys.iter().any(|k| matches!(k.shape, SegShape::Formula { .. }))
    }

    /// Whether the curve needs the resolver's work: a derived source or a segment
    /// formula. A project without either pays nothing.
    pub fn needs_resolve(&self) -> bool {
        !self.source.is_keys() || self.has_formula_segments()
    }

    /// R.67 novelties in the FILE (version v13 by content): a segment formula, a layer
    /// over non-empty keys, or a formula reading `k`. An old build would read a segment
    /// formula as a straight line, and a layer would erase the keys.
    pub fn needs_v13(&self) -> bool {
        if self.has_formula_segments() {
            return true;
        }
        match &self.source {
            CurveSource::Keys => false,
            CurveSource::Formula { expr } => {
                !self.keys.is_empty() || expr_reads(expr, "k")
            }
            CurveSource::Link { expr, .. } => expr.as_deref().is_some_and(|e| expr_reads(e, "k")),
        }
    }

    /// Start curve — a CONSTANT for the parameter (R.61).
    ///
    /// The only place where the shape of a NEW curve is decided: the project's default,
    /// but for the speed of a warp it is ALWAYS a straight line — on the piecewise-linear profile
    /// a closed stretch map stands,
    /// and a smoothed start curve would be a validation failure in the very same second.
    pub fn constant(param: &str, from: Tick, to: Tick, v: f64, default: SegShape) -> ParamCurve {
        let shape = if param == "rate" { SegShape::Linear } else { default };
        ParamCurve {
            param: param.to_string(),
            keys: vec![AutoKey::shaped(from, v, shape), AutoKey::shaped(to, v, shape)],
            source: CurveSource::Keys,
        }
    }
}

impl Serialize for ParamCurve {
    fn serialize<S: serde::Serializer>(&self, ser: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeStruct;
        // `ease = false` exactly when the WHOLE curve is straight: so a file of the
        // former kind is written with the former bytes.
        let ease = !self.keys.iter().all(|k| k.shape == SegShape::Linear);
        let implied = ParamCurve::implied_shape_of(&self.param, ease);
        let keys: Vec<KeyWire> = self
            .keys
            .iter()
            .map(|k| KeyWire { t: k.t, v: k.v, shape: (k.shape != implied).then_some(k.shape) })
            .collect();
        let n = if self.source.is_keys() { 3 } else { 4 };
        let mut st = ser.serialize_struct("ParamCurve", n)?;
        st.serialize_field("param", &self.param)?;
        st.serialize_field("ease", &ease)?;
        st.serialize_field("keys", &keys)?;
        if self.source.is_keys() {
            st.skip_field("source")?;
        } else {
            st.serialize_field("source", &self.source)?;
        }
        st.end()
    }
}

impl<'de> Deserialize<'de> for ParamCurve {
    fn deserialize<D: serde::Deserializer<'de>>(de: D) -> Result<ParamCurve, D::Error> {
        let w = CurveWire::deserialize(de)?;
        let implied = ParamCurve::implied_shape_of(&w.param, w.ease);
        Ok(ParamCurve {
            param: w.param,
            keys: w
                .keys
                .into_iter()
                .map(|k| AutoKey { t: k.t, v: k.v, shape: k.shape.unwrap_or(implied) })
                .collect(),
            source: w.source,
        })
    }
}

/// Source of the curve's values (R.59, item 466).
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum CurveSource {
    /// Keys placed by a person — the only one working today.
    #[default]
    Keys,
    /// Its own deterministic mini-formula of time and addressable
    /// properties (R.61). Such a curve has no keys.
    Formula { expr: String },
    /// The value is led by ANOTHER property (R.61).
    ///
    /// `path` — the address of the source (see `LinkPath`). The optional
    /// expression `expr` recalculates the read value; in it
    /// the leading property is available under the name `src`, and the material time —
    /// under the name `t` (in seconds).
    Link {
        path: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        expr: Option<String>,
        /// Thresholds and snapshots for a NON-NUMERIC target (R.61): a flag switches
        /// by a threshold, choice/text/media/colour — by snapshots at the marks of the axis
        /// of the VALUE of the leading property. A rig's axis is a value, not a time,
        /// and they must not be confused.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        stops: Vec<LinkStop>,
    },
}

/// A mark on the axis of the VALUE of the leading property (R.61).
///
/// It differs from a key by its axis: for a key the axis is TIME, here it is the leader's value.
/// Between marks the previous snapshot is held: the rig switches the font and
/// the variant as a step, there is no “half” between variants.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LinkStop {
    /// The value of the leading property, from which the snapshot applies.
    pub at: f64,
    /// What to substitute. The type must match the target's type — otherwise validation.
    pub value: ParamValue,
}

impl CurveSource {
    pub fn is_keys(&self) -> bool {
        matches!(self, CurveSource::Keys)
    }

    /// The address of the leading property, if the source is derived.
    pub fn link_path(&self) -> Option<&str> {
        match self {
            CurveSource::Link { path, .. } => Some(path),
            _ => None,
        }
    }

    /// The text of the expression, if there is one (for a link — optional).
    pub fn expr(&self) -> Option<&str> {
        match self {
            CurveSource::Formula { expr } => Some(expr),
            CurveSource::Link { expr, .. } => expr.as_deref(),
            CurveSource::Keys => None,
        }
    }
}

/// Structural check of the clip's automation curves: keys are sorted
/// by material position, the position is non-negative, the values are finite.
/// A key OUTSIDE the piece used by the clip is legal — it is a key hidden by
/// a trim; it will return if the event is stretched again. The parameter
/// name is NOT checked strictly: an orphan curve (a renamed/foreign
/// parameter) silently does not act — schema edits do not break the file's loading.
/// The generator on the event and its curves (R.59, stage 2).
///
/// Strict, no legacy: values exist if and only if the media is a
/// generator, the kind matches the kind in the path, an orphan curve is REJECTED.
/// `fx_auto` tolerates an orphan (a slot could change its kind, and the curve is
/// a hidden piece of a person's work); here there is none: the generator kind of an event is exactly one, and it
/// changes together with the media, so an orphan has nowhere to come from, while a silently
/// non-acting curve would look like “the animation disappeared”.
pub fn check_clip_gen(c: &ClipEvent, media_kind_path: Option<&str>) -> Result<(), ProjectError> {
    let Some(g) = &c.r#gen else {
        return match media_kind_path {
            Some(_) => Err(ProjectError::GenMissing(c.id)),
            None => Ok(()),
        };
    };
    let Some(path) = media_kind_path else { return Err(ProjectError::GenOnFile(c.id)) };
    if crate::genmedia::gen_kind_path(g) != path {
        return Err(ProjectError::GenKindMismatch(c.id));
    }
    for cur in &c.gen_auto {
        check_curve_source(c.id, cur)?;
        let sorted = cur.keys.windows(2).all(|w| w[0].t <= w[1].t);
        // generator curves travel with the anchor of a warped piece too (`clip_slice`)
        let warped = keys_may_precede_material(&c.fx);
        let finite = cur.keys.iter().all(|k| (warped || k.t.0 >= 0) && k.v.is_finite());
        if !sorted || !finite {
            return Err(ProjectError::BadFxAuto(c.id));
        }
        if g.param_spec(&cur.param).is_none() {
            return Err(ProjectError::GenAutoOrphan(c.id, cur.param.clone()));
        }
    }
    Ok(())
}

/// The source of a curve MUST be RESOLVABLE (R.61).
///
/// A formula is to be parsed; it can have no keys: the curve is set by text
/// entirely, and keys beside it would be a second source of truth about the value.
/// A link — must have an address of the right form and, if present, a parseable expression;
/// the reachability of the address is checked by `links::check_links`, because it
/// depends on the reel, not on a single curve.
pub fn check_curve_source(id: ClipId, c: &ParamCurve) -> Result<(), ProjectError> {
    match &c.source {
        CurveSource::Keys => {}
        // a formula — a LAYER over keys (R.67): the keys beneath it live, `k` is
        // their value with the shapes; without keys `k` = 0 — the former “formula
        // as a source” is precisely a layer over emptiness
        CurveSource::Formula { expr } => {
            check_expr(id, expr, LAYER_VARS, "layer formula")?;
        }
        CurveSource::Link { path, expr, .. } => {
            if crate::links::LinkPath::parse(path).is_none() {
                return Err(ProjectError::CurveSourceBroken(
                    id,
                    format!("link address {path:?} is not of the form <clip>/<owner>/<param>"),
                ));
            }
            if let Some(e) = expr {
                check_expr(id, e, LAYER_VARS, "link formula")?;
            }
        }
    }
    // a SEGMENT formula — its own variables (R.67)
    for k in &c.keys {
        if let SegShape::Formula { expr } = k.shape {
            check_expr(id, &expr.text(), SEGMENT_VARS, "segment formula")?;
        }
    }
    Ok(())
}

/// Variables of the layer and of the source formula: the material time, the leading property,
/// the value of the keys with shapes.
pub const LAYER_VARS: &[&str] = &["t", "src", "k"];
/// Variables of the segment formula: the share of the path, the ends, the seconds from the left key.
pub const SEGMENT_VARS: &[&str] = &["s", "a", "b", "t"];

/// The formula text is parsed and reads only known names — otherwise
/// a LOUD rejection with a name (rule 16): a silent zero would show
/// a picture that the person would believe.
fn check_expr(id: ClipId, expr: &str, vars: &[&str], what: &str) -> Result<(), ProjectError> {
    let f = crate::formula::Formula::parse(expr)
        .map_err(|e| ProjectError::CurveSourceBroken(id, format!("{what}: {e}")))?;
    if let Some(bad) = f.reads.iter().find(|r| !vars.contains(&r.as_str())) {
        return Err(ProjectError::CurveSourceBroken(
            id,
            format!("{what}: no variable is named {bad:?} (known: {})", vars.join(", ")),
        ));
    }
    Ok(())
}

pub fn check_fx_auto(id: ClipId, auto: &[Vec<ParamCurve>]) -> Result<(), ProjectError> {
    check_fx_auto_on(id, auto, false)
}

/// Can a key of this event lie BEFORE the material start (a negative tick)? Only on an event
/// with a time warp: `clip_slice` moves the keys of a warped piece by the anchor's delta
/// (material − linear), and with a speed below 1 that delta is negative — the right half of a
/// slowed event got its first key at −45 000 and the whole split was refused (ktprompts
/// 26.10.18 item 3, "slowed does not let me cut it", t917). Such a key is a point of the curve
/// hidden before the piece, like a key hidden by trimming. On an event without a warp the delta
/// is exactly zero, so a negative key there is still garbage and still refused (t190).
pub fn keys_may_precede_material(fx: &[FxInstance]) -> bool {
    fx.iter().any(FxInstance::warps_time)
}

/// `check_fx_auto` for an event whose chain is known: `warped` — `keys_may_precede_material`.
pub fn check_fx_auto_on(
    id: ClipId,
    auto: &[Vec<ParamCurve>],
    warped: bool,
) -> Result<(), ProjectError> {
    for curves in auto {
        for c in curves {
            // A source that does NOT RESOLVE is a LOUD rejection (R.59,
            // item 466; R.61). A silent “draw from the keys” would show
            // something other than what is written in the file, and this is the worst kind of
            // discrepancy: the person sees the picture and believes it.
            check_curve_source(id, c)?;
            let sorted = c.keys.windows(2).all(|w| w[0].t <= w[1].t);
            let ok = c.keys.iter().all(|k| (warped || k.t.0 >= 0) && k.v.is_finite());
            if !sorted || !ok {
                return Err(ProjectError::BadFxAuto(id));
            }
            // SPEED takes every shape (slowed-reverb-is-an-event, D2): the closed form of the
            // warp map stands on a piecewise-linear PROFILE, and `rate_profile_keys` samples the
            // shaped curve into one — the same profile for the render and the interface. The
            // former refusal `RateShapeMustBeLinear` (R.61) is gone.
        }
    }
    Ok(())
}

/// The value of the curve at the material position `at`. Beyond the end keys —
/// their values (clamping of the edges, as cam_at). The domain is NOT clamped: a position beyond
/// the body of the clip (a transition handle, pre-roll) is legal and honestly continues
/// the curve with its end value.
pub fn curve_value(keys: &[AutoKey], at: Tick) -> f64 {
    let Some(first) = keys.first() else { return 0.0 };
    if at <= first.t {
        return first.v;
    }
    // the first segment whose right key reaches `at` — by HALVING (builder-cost-guard): the keys
    // are sorted (every curve the model holds is validated so, a sampled or resolved one is built
    // so), and the readers ask per sample — a speed curve sampled every 5 ms, a link resolved per
    // frame, the decode zoom per key tick — so the former walk from key 0 made each of them
    // quadratic in the keys. On sorted keys it is the segment the walk found, the same bits.
    let i = keys[1..].partition_point(|b| at > b.t);
    kt_time::cost::add(kt_time::cost::Cost::CurveWalk, (usize::BITS - keys.len().leading_zeros()) as u64);
    segment_value(keys, i, at)
}

/// The value on segment `i` (the first whose right key reaches `at`) — ONE body for
/// [`curve_value`] and [`CurveCursor`], so the two readings are the same bits.
#[inline]
fn segment_value(keys: &[AutoKey], i: usize, at: Tick) -> f64 {
    if let Some(b) = keys.get(i + 1) {
        let a = &keys[i];
        let span = (b.t.0 - a.t.0).max(1) as f64;
        let s = (((at.0 - a.t.0) as f64) / span).clamp(0.0, 1.0);
        // the segment's shape is carried by the LEFT key — it decides (R.61);
        // the seconds from it — the variable `t` of the segment formula (R.67)
        return a.shape.at_t(s, a.v, b.v, (at.0 - a.t.0) as f64 / 90_000.0);
    }
    keys.last().unwrap().v
}

/// A reader of one curve at NON-DECREASING positions (compiled-curves): the sampling of a shaped
/// speed curve on its 5 ms grid and the resolution of a link or a formula on the frame grid read a
/// curve point after point, and each reading halved the whole key list again. The cursor keeps the
/// segment and steps forward, so a sweep costs the keys plus the points. A position that goes back
/// is found by halving again; any position gives [`curve_value`]'s bits (the same segment, the same
/// [`segment_value`]).
#[derive(Debug, Clone)]
pub struct CurveCursor<'a> {
    keys: &'a [AutoKey],
    /// every key in `keys[1..=i]` lies strictly before the last position read
    i: usize,
}

impl<'a> CurveCursor<'a> {
    pub fn new(keys: &'a [AutoKey]) -> CurveCursor<'a> {
        CurveCursor { keys, i: 0 }
    }

    /// [`curve_value`] at `at`.
    pub fn value(&mut self, at: Tick) -> f64 {
        let keys = self.keys;
        let Some(first) = keys.first() else { return 0.0 };
        if at <= first.t {
            return first.v;
        }
        if self.i >= 1 && at <= keys[self.i].t {
            // went back: find it again
            self.i = keys[1..].partition_point(|b| at > b.t);
            kt_time::cost::add(kt_time::cost::Cost::CurveWalk, (usize::BITS - keys.len().leading_zeros()) as u64);
        } else {
            let from = self.i;
            while self.i + 1 < keys.len() && at > keys[self.i + 1].t {
                self.i += 1;
            }
            kt_time::cost::add(kt_time::cost::Cost::CurveWalk, (self.i - from) as u64 + 1);
        }
        segment_value(keys, self.i, at)
    }
}

/// Apply the slot's curves to an effect at the material position `at`.
/// Returns the number of curves that acted (orphans are not counted).
pub fn apply_fx_auto(fx: &mut FxInstance, curves: &[ParamCurve], at: Tick) -> usize {
    apply_curves(fx, curves, at)
}

/// The same for ANY owner of properties (R.59): the generator kind, transition,
/// camera. One resolution rule for a curve for all carriers — a second one must not be
/// introduced; if they diverged, the “effect” and the “generator” would show
/// different values at the same tick.
pub fn apply_curves<T: HasParams + ?Sized>(t: &mut T, curves: &[ParamCurve], at: Tick) -> usize {
    let mut applied = 0;
    for c in curves {
        if c.keys.is_empty() {
            continue;
        }
        kt_time::cost::add(kt_time::cost::Cost::ParamByName, 1);
        if t.set_param(&c.param, curve_value(&c.keys, at)) {
            applied += 1;
        }
    }
    applied
}

/// A carrier's curves compiled to its passport rows ONCE (frame-work-by-edit, found-defects 169): a
/// transition's kind, a camera, a generator read per frame by row index, as the chain's `AutoPlan`
/// does since R.59. `apply` is `apply_curves` bit for bit: the same `curve_value`, the same owner's
/// setter (`set_param_idx` is `set_param` of the row), the same order; a curve whose name the
/// passport lacks is a no-op there and is dropped here.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct RowCurves {
    rows: Vec<(usize, Vec<AutoKey>)>,
}

impl RowCurves {
    pub fn compile<T: HasParams + ?Sized>(t: &T, curves: &[ParamCurve]) -> RowCurves {
        let specs = t.param_specs();
        let rows = curves
            .iter()
            .filter(|c| !c.keys.is_empty())
            .filter_map(|c| specs.iter().position(|s| s.name == c.param.as_str()).map(|i| (i, c.keys.clone())))
            .collect();
        RowCurves { rows }
    }

    pub fn is_empty(&self) -> bool {
        self.rows.is_empty()
    }

    pub fn apply<T: HasParams + ?Sized>(&self, t: &mut T, at: Tick) {
        for (i, keys) in &self.rows {
            t.set_param_idx(*i, curve_value(keys, at));
        }
    }
}

/// The material position of a timeline moment inside a clip — the SINGLE rule
/// for render, automation and UI (the engine then further aligns it to the
/// frame grid; `frame_step` is needed for the reverse mirror). Beyond the body of the clip
/// the value continues linearly and is clamped by the lower bound of the material:
/// the transition handle “holds the frame”, as before.
pub fn clip_material_at(
    source_in: Tick,
    start: Tick,
    duration: Tick,
    reversed: bool,
    frame_step: i64,
    t: Tick,
) -> Tick {
    if reversed {
        // mirror: the last frame of the clip shows source_in, the first —
        // the end of the used piece of the source (minus one frame step)
        Tick((source_in.0 + duration.0 - frame_step - (t.0 - start.0)).max(source_in.0))
    } else {
        Tick((source_in.0 + (t.0 - start.0)).max(0))
    }
}

/// A moment of an INSTANCE's reel, as a boundary (found-defects 1178): what the reel's axis holds at the timeline moment
/// `t` of the instance `c`, counted as an edge, not a frame — forward `source_in + (t − start)`, reversed the mirror
/// `source_in + (end − t)`; under a speed warp the material the warp has eaten by then, WARP THEN MIRROR (R.37 item 247),
/// as the renderer reads it. A region's two ends map through this and swap when the instance is reversed.
pub fn clip_inner_edge(c: &ClipEvent, t: Tick) -> Tick {
    let tl = (t - c.start).0.clamp(0, c.duration.0);
    match crate::clip_warp(c) {
        Some(w) => c.source_in + Tick(w.material_off(c.duration, c.reversed, tl)),
        None if c.reversed => c.source_in + Tick(c.duration.0 - tl),
        None => c.source_in + Tick(tl),
    }
}

/// The material an event reads, as absolute source ticks `[from, to)`: `source_in` and the event's length, or under a
/// speed's warp the warp's span (R.57: a signed speed may read before `source_in`). What the coverage bars ask the
/// cache about (found-defects 1180).
pub fn clip_material_window(c: &ClipEvent) -> (Tick, Tick) {
    match crate::clip_warp(c) {
        Some(w) => {
            let (a, b) = w.span();
            (c.source_in + Tick(a), c.source_in + Tick(b.max(a + 1)))
        }
        None => (c.source_in, c.source_in + c.duration),
    }
}

/// Where on the timeline the event `c` shows the material `[m0, m1)` (absolute source ticks), as edges: the inverse of
/// [`clip_inner_edge`] (found-defects 1180: a warm run of the source was drawn by the forward line, mirrored on a
/// reversed event and unstretched on a stretched one). Exact forward and reversed, and under a speed that never goes
/// backward (monotone: each end found by bisection over `material_off`, spec-engine's N1 on 40f53820). Under a SIGNED
/// speed (R.57) one moment may be shown at several places and no single span says where: the warp's span is laid
/// linearly over the event, mirrored when reversed — an approximation.
pub fn clip_timeline_span(c: &ClipEvent, m0: Tick, m1: Tick) -> (Tick, Tick) {
    let (s, d) = (c.start.0, c.duration.0.max(1));
    let (p0, p1) = ((m0 - c.source_in).0, (m1 - c.source_in).0);
    let (a, b) = match crate::clip_warp(c) {
        Some(w) if !crate::warp::rate_signed(w.base(), w.prof()) => {
            // the first timeline tick whose edge has reached `p`: forward the edge rises, reversed it falls
            let edge = |tl: i64| w.material_off(c.duration, c.reversed, tl);
            let at = |p: i64| -> i64 {
                let (mut lo, mut hi) = (0i64, d);
                while lo < hi {
                    let mid = (lo + hi) / 2;
                    let reached = if c.reversed { edge(mid) <= p } else { edge(mid) >= p };
                    if reached { hi = mid } else { lo = mid + 1 }
                }
                s + lo
            };
            (at(p0), at(p1))
        }
        Some(w) => {
            let (lo, hi) = w.span();
            let len = (hi - lo).max(1) as i128;
            let at = |p: i64| -> i64 {
                let f = if c.reversed { hi - p } else { p - lo };
                s + (f as i128 * d as i128 / len) as i64
            };
            (at(p0), at(p1))
        }
        None if c.reversed => (s + d - p0, s + d - p1),
        None => (s + p0, s + p1),
    };
    (Tick(a.min(b)), Tick(a.max(b)))
}

/// The reel moment an instance shows at the timeline moment `t` (the cursor carried inside, found-defects 1178): the
/// edge of the frame `t` starts — forward the edge at `t`, reversed the edge one frame later (the frame shown over
/// `[t, t + frame_step)` begins in the reel at the edge of `t + frame_step`).
pub fn clip_inner_at(c: &ClipEvent, frame_step: i64, t: Tick) -> Tick {
    if c.reversed { clip_inner_edge(c, t + Tick(frame_step)) } else { clip_inner_edge(c, t) }
}

/// The timeline moment at which the instance `c` shows the reel moment `inner` (the cursor carried out): the inverse of
/// [`clip_inner_at`]. With no warp it is exact and goes on past the instance's edges as the line does (a cursor left
/// outside the shown window comes out beside the instance, where that moment would be). Under a warp, on the frame
/// grid within the instance: a speed that never goes backward is monotone and is inverted by bisection, a zero's run
/// of frames that hold one moment giving the frame nearest `near` (the cursor's place when it went in); a signed speed
/// (R.57) may cross zero and come back, showing one moment at several places, and every frame is looked at — the one
/// nearest `inner`, and of those the one nearest `near` (spec-engine's N1 and M1 on 1178).
pub fn clip_outer_at(c: &ClipEvent, frame_step: i64, inner: Tick, near: Tick) -> Tick {
    let step = frame_step.max(1);
    if crate::clip_warp(c).is_none() {
        return if c.reversed {
            Tick(c.start.0 + (c.source_in.0 + c.duration.0 - step - inner.0))
        } else {
            Tick(c.start.0 + (inner.0 - c.source_in.0))
        };
    }
    let frames = (c.duration.0 / step).max(1);
    let at = |k: i64| c.start + Tick(k * step);
    let shown = |k: i64| clip_inner_at(c, step, at(k));
    let signed = crate::clip_warp(c).is_some_and(|w| crate::warp::rate_signed(w.base(), w.prof()));
    if signed {
        // a speed that goes backward somewhere: every frame (spec-engine's N1); only such a curve pays for it
        let k = (0..frames).min_by_key(|&k| ((shown(k) - inner).0.abs(), (at(k) - near).0.abs())).unwrap_or(0);
        return at(k);
    }
    // a speed that never goes backward is monotone: bisection, as the line's inverse (spec-engine's M1 on 562e9a2e: a
    // full look was 108 000 frames an hour on the UI thread); forward the reel rises, reversed it falls
    let reached = |k: i64| if c.reversed { shown(k) <= inner } else { shown(k) > inner };
    let (mut lo, mut hi) = (0i64, frames);
    while lo < hi {
        let mid = (lo + hi) / 2;
        if reached(mid) { hi = mid } else { lo = mid + 1 }
    }
    let k = (if c.reversed { lo } else { lo - 1 }).clamp(0, frames - 1);
    // a zero speed holds one moment over many frames: of that run, the frame nearest where the cursor went in
    let (mut a, mut b) = (k, k);
    while a > 0 && shown(a - 1) == shown(k) {
        a -= 1;
    }
    while b + 1 < frames && shown(b + 1) == shown(k) {
        b += 1;
    }
    at(((near - c.start).0.div_euclid(step)).clamp(a, b))
}

/// The inverse of `clip_material_at`: the timeline moment at which the event
/// plays the material position `mat`. The pair must live NEXT TO each other — they are correct
/// only together, and `clip_material_at` also clamps the edges.
///
/// R.37: previously the inverse was open in kt-engine and knew the speed warp
/// (`material_at`/`timeline_at_material`). Now the translation “material ↔
/// timeline” DOES NOT DEPEND on the effect chain: speed compresses the material, but
/// not the automation axis (the user's decision, item 1 of R.37).
pub fn clip_timeline_at(
    source_in: Tick,
    start: Tick,
    duration: Tick,
    reversed: bool,
    frame_step: i64,
    mat: Tick,
) -> Tick {
    if reversed {
        Tick(start.0 + (source_in.0 + duration.0 - frame_step - mat.0))
    } else {
        Tick(start.0 + (mat.0 - source_in.0))
    }
}

/// Keyframes of the OLD-style slowed&reverb (`SlowedReverb.automation`,
/// shares of material) → ordinary curves `rate`/`mix` in material ticks.
/// Returns true if the clip changed. Called by the format readers: since R.33
/// the automation of all effects is one, and slowed has no own domain
/// any more.
pub fn migrate_legacy_slowed(c: &mut ClipEvent) -> bool {
    let mut touched = false;
    for (i, f) in c.fx.iter_mut().enumerate() {
        // the old field arrives in the slot's passthrough (a plugin since plugin-api-stage1)
        let FxInstance::Plugin(p) = f else { continue };
        if p.id != "slowed_reverb" {
            continue;
        }
        let Some(raw) = p.extra.remove("automation") else { continue };
        let legacy: Vec<SlowedKeyframe> = serde_json::from_value(raw).unwrap_or_default();
        if legacy.is_empty() {
            continue;
        }
        if c.fx_auto.len() <= i {
            c.fx_auto.resize(i + 1, Vec::new());
        }
        // the share of material for slowed was counted FROM source_in — the reverse mirror
        // is not needed for it (unlike the video curves of the former domain)
        let key = |u: f64, v: f64| {
            AutoKey::at(material_from_progress(u, c.source_in, c.duration, false), v)
        };
        for (param, pick) in [
            ("rate", Box::new(|k: &SlowedKeyframe| k.rate) as Box<dyn Fn(&SlowedKeyframe) -> f64>),
            ("mix", Box::new(|k: &SlowedKeyframe| k.mix as f64)),
        ] {
            if c.fx_auto[i].iter().any(|c| c.param == param) {
                continue; // a curve of the new domain already exists — it takes precedence
            }
            c.fx_auto[i].push(ParamCurve {
                param: param.into(),

                keys: AutoKey::linear(legacy.iter().map(|k| key(k.t, pick(k))).collect()),
                source: Default::default(),
            });
        }
        touched = true;
    }
    touched
}

/// Camera keyframes → common curves (R.34 K3). The domain changes from the share of the
/// event to ticks FROM ITS START, the shape — from “a row with all the fields” to
/// “a curve per parameter”; `ease` moves from the event to each curve.
/// The conversion is one-way (for independent curves the keys stand at different
/// times, they are not assembled back into rows) — therefore `keyframes`
/// becomes a read-only legacy input, like `SlowedReverb.automation`.
pub fn migrate_legacy_camera(c: &mut CameraEvent) -> bool {
    if c.keyframes.is_empty() || !c.auto.is_empty() {
        return false;
    }
    let keys = std::mem::take(&mut c.keyframes);
    let dur = c.duration.0.max(1) as f64;
    let ease = c.ease;
    /// (the parameter name, how to get it from the camera snapshot)
    type Pick = (&'static str, fn(&CameraParams) -> f64);
    let params: &[Pick] = &[
        ("pos_x", |p| p.pos_x),
        ("pos_y", |p| p.pos_y),
        ("pos_z", |p| p.pos_z),
        ("rot_x", |p| p.rot_x),
        ("rot_y", |p| p.rot_y),
        ("rot_z", |p| p.rot_z),
        ("fov_deg", |p| p.fov_deg),
    ];
    // the base parameters are taken from the FIRST key: the curve overrides them
    // entirely, but the non-automatable fields (target/ortho) must remain
    // those that were in the animation
    c.cam = keys[0].cam;
    for (name, pick) in params {
        // flat curves are not created: a camera has seven parameters, and seven
        // straight lines in the editor are junk
        let vals: Vec<f64> = keys.iter().map(|k| pick(&k.cam)).collect();
        if vals.windows(2).all(|w| (w[0] - w[1]).abs() < 1e-12) {
            continue;
        }
        // the former boolean smoothing of the camera becomes ONE shape for
        // all segments: the values after the conversion must coincide bit for bit
        let shape = if ease { SegShape::DEFAULT } else { SegShape::Linear };
        c.auto.push(ParamCurve {
            param: (*name).into(),
            keys: keys
                .iter()
                .zip(&vals)
                .map(|(k, v)| {
                    AutoKey::shaped(Tick((k.t.clamp(0.0, 1.0) * dur).round() as i64), *v, shape)
                })
                .collect(),
            source: Default::default(),
        });
    }
    true
}

/// CamMotion → “Geometry” node + curves (R.34 K2, since R.62 — instead of Pan).
/// The node has the same three parameters (position and zoom), so “CamMotion with
/// keyframes” is “Geometry with curves”; the conversion removes the
/// duplicate animation mechanism rather than porting it. The pan of the former frame
/// (−1..1 within the free space) is converted into the position (fractions of the
/// canvas): `pos = −pan·(1 − 1/zoom)/2` at the zoom of the key.
///
/// Subtleties that are easy to lose: (1) empty keyframes of CamMotion
/// meant NOT static, but the v1 preset “zoom-in 1.0 → 1.35” — it is
/// materialized explicitly, otherwise old projects would lose the motion; (2)
/// `time_scale` sped up the reading of keyframes (`u_eff = u · scale`),
/// so the key's position is divided by it; (3) `ease` lived on the effect, and in
/// the new domain each curve has its own.
/// The pan of the former frame (−1..1 within the free space at zoom z) →
/// the position of the “Geometry” node in canvas fractions.
pub fn pan_to_pos(pan: f64, zoom: f64) -> f64 {
    let z = zoom.clamp(0.05, 32.0);
    -pan.clamp(-4.0, 4.0) * (1.0 - 1.0 / z) / 2.0
}

pub fn migrate_legacy_cammotion(c: &mut ClipEvent) -> bool {
    let mut touched = false;
    for i in 0..c.fx.len() {
        let FxInstance::CamMotion { mode, ease, time_scale, keyframes } = &c.fx[i] else {
            continue;
        };
        let (mode, ease, scale) = (*mode, *ease, time_scale.clamp(0.05, 8.0));
        let keys: Vec<CamKeyframe> = if keyframes.is_empty() {
            vec![
                CamKeyframe { t: 0.0, pan_x: 0.0, pan_y: 0.0, zoom: 1.0 },
                CamKeyframe { t: 1.0, pan_x: 0.0, pan_y: 0.0, zoom: 1.35 },
            ]
        } else {
            keyframes.clone()
        };
        let first = keys[0];
        let _ = mode; // the mode of the former frame: all three gave one frame (F-MED-004)
        c.fx[i] = FxInstance::geometry_at(
            pan_to_pos(first.pan_x, first.zoom),
            pan_to_pos(first.pan_y, first.zoom),
            first.zoom,
        );
        if c.fx_auto.len() <= i {
            c.fx_auto.resize(i + 1, Vec::new());
        }
        for (param, pick) in [
            (
                "pos_x",
                Box::new(|k: &CamKeyframe| pan_to_pos(k.pan_x, k.zoom))
                    as Box<dyn Fn(&CamKeyframe) -> f64>,
            ),
            ("pos_y", Box::new(|k: &CamKeyframe| pan_to_pos(k.pan_y, k.zoom))),
            ("zoom", Box::new(|k: &CamKeyframe| k.zoom)),
        ] {
            if c.fx_auto[i].iter().any(|c| c.param == param) {
                continue; // a curve of the new domain already exists — it takes precedence
            }
            // the same rule as for the camera: the boolean smoothing of the legacy
            // becomes one shape for all segments
            let shape = if ease { SegShape::DEFAULT } else { SegShape::Linear };
            c.fx_auto[i].push(ParamCurve {
                param: param.into(),
                keys: keys
                    .iter()
                    .map(|k| {
                        // u_eff = u·scale ⇒ the key is reached at u = t/scale
                        AutoKey::shaped(
                            material_from_progress(k.t / scale, c.source_in, c.duration, false),
                            pick(k),
                            shape,
                        )
                    })
                    .collect(),
                source: Default::default(),
            });
        }
        touched = true;
    }
    touched
}

/// The key position from the OLD domain (a share 0..1 of the event length) into
/// material ticks. The domain changed in R.33; the format reader calls this
/// for files before v3, otherwise the animation of old projects would move away.
///
/// `mirror` = true for curves whose share was counted by the TIMELINE progress
/// (video `ParamCurve` before R.33): for a reversed clip it is mirrored relative to the
/// material. For slowed&reverb keyframes the share from the start was counted
/// BY THE MATERIAL, they do not need a mirror.
pub fn material_from_progress(u: f64, source_in: Tick, duration: Tick, mirror: bool) -> Tick {
    let u = u.clamp(0.0, 1.0);
    let u = if mirror { 1.0 - u } else { u };
    Tick(source_in.0 + (u * duration.0 as f64).round() as i64)
}

/// Typed FX (not opaque JSON — validation on load, test 12).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum FxInstance {
    /// The blend strength of the LAYER (R.38 item 12): mixing of the chain's input with its
    /// result. Not a user effect — it is absent from the registry and cannot be
    /// picked in the picker; `MorphPatch::apply_to` appends it when the
    /// morpher's strength < 1 or fades are set.
    ///
    /// Why a CHAIN operation and not a clip field: “the layer's opacity works for free as a slider
    /// of the effect's strength — 60 % is a crossfade of the processed picture with the unprocessed one”
    /// (reconnaissance of R.36,
    /// `docs/features/morpher/analogues/premiere-adjustment-layer.md`).
    /// As a chain slot it gets automation for free (fades are its curve),
    /// it enters `fx_chain_hash` (otherwise 60 % and 100 % would collapse
    /// into one frame of the post-FX cache) and travels through copy-paste.
    LayerMix {
        amount: f64,
        /// The index of the slot FROM WHICH this layer's contribution starts. Mixing goes
        /// with the state BEFORE it, not with the input of the whole chain: otherwise
        /// the strength of the layer would also roll back the event's OWN effects,
        /// to which the layer has no relation.
        #[serde(default)]
        from: u32,
    },
    // Slowed+Reverb is a plugin since plugin-api-stage1 (src/plugins/fx-audio-modulation, D11.5): the
    // warp machinery finds it by `Decl.time_warp` (`warps_time`/`warp_rate`), its old `automation`
    // reaches `migrate_legacy_slowed` through the slot's passthrough.
    // Compressor is a plugin since plugin-api-stage1 (src/plugins/fx-audio-dynamics, D11.4): its
    // sidechain key is the slot's SOUND source since second-source-input (`key_sources`, `set_key_source`).
    // ---- video FX (port of bc_fx.cpp, item 25; parameters and defaults of v1) ----------
    // Posterize is a plugin since plugin-api-stage1 (src/plugins/fx-video-color): its file text is
    // the variant's (t973), its slot is `Plugin` below.
    // CornerPin is a plugin since plugin-api-stage1 (src/plugins/fx-video-distort, D11.2).
    // Blur, Glow, Sharpen, RadialBlur and DropShadow are plugins since plugin-api-barriers
    // (src/plugins/fx-video-blur): their file text is the variants' (t973).
    // Greenscreen (src/plugins/fx-video-color), Noise and Vhs (fx-video-stylize) are plugins since
    // plugin-api-barriers 4.2: their file text is the variants' (t973).
    // Edges, Halftone and ChromaticAberration are plugins since plugin-api-barriers 4.1
    // (src/plugins/fx-video-stylize): their file text is the variants' (t973).
    // Pixelate is a plugin since plugin-api-barriers (src/plugins/fx-video-stylize): its file text
    // is the variant's (t973).
    // LensDistort, Twirl, Ripple, Kaleidoscope and Cylinder3d are plugins since plugin-api-stage1
    // (src/plugins/fx-video-distort, D11.2): their file text is the variants' (t973).
    /// Node “Geometry” (R.62): crop (input fractions), position (canvas fractions),
    /// zoom, rotation around the anchor; outside the frame — TRANSPARENT. The leading
    /// node of an event lives in `ClipEvent.geometry` and also carries a conform
    /// rule; this variant is the extra nodes from the catalog and the form in which
    /// the leading node reaches kt-fx.
    Geometry {
        /// Leading node of an event (R.62): materialized by the engine from
        /// `ClipEvent.geometry`, carries the conform rule via the kt-fx context.
        /// Not stored in the model chain (`fx`) — there it is always `false`.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        lead: bool,
        #[serde(default, skip_serializing_if = "is_zero_f64")]
        crop_l: f64,
        #[serde(default, skip_serializing_if = "is_zero_f64")]
        crop_t: f64,
        #[serde(default, skip_serializing_if = "is_zero_f64")]
        crop_r: f64,
        #[serde(default, skip_serializing_if = "is_zero_f64")]
        crop_b: f64,
        #[serde(default, skip_serializing_if = "is_zero_f64")]
        pos_x: f64,
        #[serde(default, skip_serializing_if = "is_zero_f64")]
        pos_y: f64,
        #[serde(default = "default_zoom", skip_serializing_if = "is_one")]
        zoom: f64,
        #[serde(default, skip_serializing_if = "is_zero_f64")]
        rot: f64,
        #[serde(default = "default_half", skip_serializing_if = "is_half")]
        anchor_x: f64,
        #[serde(default = "default_half", skip_serializing_if = "is_half")]
        anchor_y: f64,
    },
    /// Pan/zoom by keyframes of clip progress (smoothstep when eased).
    CamMotion {
        #[serde(default)]
        mode: PanMode,
        #[serde(default = "default_true")]
        ease: bool,
        #[serde(default = "default_one")]
        time_scale: f64,
        #[serde(default)]
        keyframes: Vec<CamKeyframe>,
    },
    /// A Merge (fx-graph-dag D1): Background ← the slot's main input, Foreground ← its second, an
    /// optional matte; the picture mode is a layer blend mode (the composite's kernels), the sound's
    /// a sum or a crossfade. A core kind like `LayerMix`: routing, not a plugin (the plugin contract
    /// stays single-input).
    Merge {
        #[serde(default)]
        mode: crate::fx_graph::MergeMode,
        #[serde(default = "default_one")]
        mix: f64,
    },
    // Mirror and EventGrid are plugins since plugin-api-stage1 (src/plugins/fx-video-distort, D11.3).
    // ---- 3D effects (R.29: category Video3d; since R.44 both backends compute them) ----
    // Pan3d is a plugin since plugin-api-stage1 (src/plugins/fx-video-distort, 4.1c-4): its pinned
    // `camera` is a host-reference row (`RowRole::Camera`, read by `pinned_camera`).
    /// A plugin-backed effect (plugin-api-stage1, D3): `kind` is its id, the rows follow its
    /// passport. Untagged and LAST: a `kind` no variant above names is tried here.
    #[serde(untagged, deserialize_with = "crate::plugin_slot::de_fx")]
    Plugin(crate::plugin_slot::PluginSlot),
    /// An effect whose plugin this build lacks: kept and written back unchanged, passed through
    /// by the engine.
    #[serde(untagged)]
    Missing(crate::plugin_slot::MissingSlot),
}

/// Effect class (R.29): a property of the variant's CODE, not of the data —
/// not serialized to the format. Video3d is a CATEGORY (FX picker, “3D”), not a backend flag:
/// since R.44 Pan3d is computed on CPU too (inverse homography in the merged geo pass,
/// kt-fx::geom), and the GpuRequired export refusal is removed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FxClass {
    Audio,
    Video2d,
    Video3d,
}

impl FxInstance {
    pub fn class(&self) -> FxClass {
        match self {
            // a plugin's class is its manifest's media (plugin-api-stage1, D2)
            FxInstance::Plugin(p) => match p.manifest().media {
                kt_plugin_api::Media::AudioFx => FxClass::Audio,
                // the 3D category is the picker's (Cylinder 3D): the manifest names it
                _ if p.manifest().ui.category_key == "fxreg.cat.three_d" => FxClass::Video3d,
                _ => FxClass::Video2d,
            },
            // a missing plugin is passed through by the video path whatever it was
            FxInstance::Missing(_) => FxClass::Video2d,
            // a Merge's lane is its mode's: a sum or a crossfade mixes sound (fx-graph-dag D4)
            FxInstance::Merge { mode, .. } if mode.is_sound() => FxClass::Audio,
            _ => FxClass::Video2d,
        }
    }

    /// An effect whose plugin this build lacks (plugin-api-stage1, D3). It drops out of the ACTIVE
    /// chain with its curves, like a bypassed slot: the engine passes the frame and the sound through
    /// it, and every cache key is that of the chain without it.
    pub fn is_missing(&self) -> bool {
        matches!(self, FxInstance::Missing(_))
    }

    /// A slot the active chain leaves out, its curves with it: a missing plugin. (A Merge is a slot
    /// of the active chain since fx-graph-dag v2b: the planner lowers it; with no Foreground wired it
    /// passes its Background.) The keys are the chain's without it.
    pub fn is_inert(&self) -> bool {
        self.is_missing()
    }

    /// Audio effect? (video FX live in the same clip chain but are handled by the
    /// VideoRenderer).
    pub fn is_audio(&self) -> bool {
        self.class() == FxClass::Audio
    }

    /// Layer blend strength — not a filter but a rule for MIXING the chain input
    /// with its output. Like the warp, it applies to BOTH kinds: a layer at 30 %
    /// must equally attenuate both the picture and the sound (“video and audio
    /// at once” — the user's decision on item 12).
    pub fn is_layer_mix(&self) -> bool {
        matches!(self, FxInstance::LayerMix { .. })
    }

    /// A stage the host uses for itself (`UiDecl.internal`): no project holds one.
    pub fn is_internal(&self) -> bool {
        matches!(self, FxInstance::Plugin(p) if p.manifest().ui.internal)
    }

    pub fn is_merge(&self) -> bool {
        matches!(self, FxInstance::Merge { .. })
    }

    /// How many further inputs the kind takes past its second (fx-graph-outputs D9): a sound Sum layers up
    /// to `MAX_MORE` more; a blend or a crossfade has two sides.
    pub fn more_inputs(&self) -> usize {
        match self {
            FxInstance::Merge { mode: crate::fx_graph::MergeMode::Sum, .. } => crate::fx_graph::MAX_MORE,
            _ => self.picture_inputs().len().saturating_sub(1),
        }
    }

    /// The named picture inputs a plugin takes past its main one (`Decl.inputs`, fx-graph-outputs D11): the first is
    /// its second socket, the rest its further ones.
    pub fn picture_inputs(&self) -> &'static [&'static str] {
        match self {
            FxInstance::Plugin(p) => p.plugin().map(|pl| pl.manifest().decl.inputs).unwrap_or(&[]),
            _ => &[],
        }
    }

    /// The slot takes a second input: a Merge's Foreground, a key, a plugin's first named input.
    pub fn takes_second(&self) -> bool {
        self.is_merge() || self.has_key_socket() || !self.picture_inputs().is_empty()
    }

    /// A TIME kind (fx-graph-dag D2): it decides how the layer READS its source — the warp, a stream
    /// stage, a reading across the event's edges. In an arm it opens a second read of the layer.
    pub fn is_time_kind(&self) -> bool {
        self.warps_time()
            || self.is_stream()
            || matches!(self, FxInstance::Plugin(p) if p.manifest().decl.reads_across_edges)
    }

    pub fn is_stream(&self) -> bool {
        matches!(self, FxInstance::Plugin(p)
            if p.manifest().decl.video_class == Some(kt_plugin_api::VideoClass::Stream))
    }

    /// Stable variant tag (matches the serde `kind`). An EXHAUSTIVE
    /// match is the only compile-time lock of the registry (R.47, item 326): a new
    /// variant will not build until it is named, and the `all()` test checks the registry
    /// against the set of tags.
    pub fn tag(&self) -> &'static str {
        match self {
            FxInstance::LayerMix { .. } => "layer_mix",
            FxInstance::Geometry { .. } => "geometry",
            FxInstance::CamMotion { .. } => "cam_motion",
            FxInstance::Merge { .. } => "merge",
            FxInstance::Plugin(p) => p.tag(),
            // the file's id is `MissingSlot::id`; the tag of a slot nothing can run is fixed
            FxInstance::Missing(_) => "missing",
        }
    }

    /// Registry of ALL effect kinds with default parameters (analogue of
    /// `TransitionKind::all()`, R.47 item 326). It cannot be expressed as a constant —
    /// variants carry a Vec (keyframes, automation), so OnceLock is used.
    /// Parameterized tests (spec completeness, golden and conformance loops) are built
    /// on it: a kind not listed here is visible at once.
    pub fn all() -> &'static [FxInstance] {
        static ALL: std::sync::OnceLock<Vec<FxInstance>> = std::sync::OnceLock::new();
        ALL.get_or_init(|| {
            vec![
                FxInstance::gain(0.0),
                FxInstance::LayerMix { amount: 1.0, from: 0 },
                FxInstance::Merge { mode: crate::fx_graph::MergeMode::default(), mix: 1.0 },
                FxInstance::slowed_reverb(0.85, 0.35, 100.0),
                // the warp alone (edge-rate-stretch D4): a kind of the picker, so a kind of the registry
                FxInstance::builtin("slowed"),
                FxInstance::builtin("filter"),
                FxInstance::builtin("eq"),
                FxInstance::builtin("distortion"),
                FxInstance::builtin("bitcrusher"),
                FxInstance::builtin("stereo_width"),
                FxInstance::builtin("band_split"),
                FxInstance::builtin("tremolo"),
                FxInstance::builtin("auto_pan"),
                FxInstance::builtin("vibrato"),
                FxInstance::builtin("chorus"),
                FxInstance::builtin("flanger"),
                FxInstance::builtin("phaser"),
                FxInstance::builtin("delay"),
                FxInstance::builtin("compressor"),
                FxInstance::builtin("gate"),
                FxInstance::builtin("limiter"),
                FxInstance::builtin("pitch_shift"),
                FxInstance::builtin("color_grade"),
                FxInstance::builtin("duotone"),
                FxInstance::builtin("posterize"),
                FxInstance::builtin("vignette"),
                FxInstance::builtin("channels"),
                FxInstance::builtin("channels_merge"),
                FxInstance::builtin("channels_ycc"),
                FxInstance::builtin("channels_ycc_merge"),
                FxInstance::builtin("corner_pin"),
                FxInstance::builtin("sharpen"),
                FxInstance::builtin("pixelate"),
                FxInstance::builtin("chromatic_aberration"),
                FxInstance::builtin("radial_blur"),
                FxInstance::builtin("drop_shadow"),
                FxInstance::builtin("halftone"),
                FxInstance::builtin("lens_distort"),
                FxInstance::builtin("twirl"),
                FxInstance::builtin("ripple"),
                FxInstance::builtin("kaleidoscope"),
                FxInstance::builtin("cylinder3d"),
                FxInstance::geometry(),
                FxInstance::cam_motion(),
                FxInstance::builtin("mirror"),
                FxInstance::builtin("blur"),
                FxInstance::builtin("greenscreen"),
                FxInstance::builtin("edges"),
                FxInstance::noise(0.3),
                FxInstance::builtin("vhs"),
                FxInstance::builtin("glow"),
                FxInstance::event_grid(),
                // a STREAM source stage (datamosh-codec-path): the engine runs it on the source,
                // the chain passes its slot through
                FxInstance::builtin("datamosh"),
                FxInstance::builtin("pan3d"),
                FxInstance::builtin("camera_isp"),
                // vhs-tape-simulation: new kinds at the end
                FxInstance::builtin("vhs_tape"),
                // sim-audio-pairs: the audio halves of the simulated devices
                FxInstance::builtin("vhs_tape_sound"),
                FxInstance::builtin("datamosh_sound"),
                FxInstance::builtin("camera_isp_sound"),
            ]
        })
    }

    /// The effect WARPS time: source consumption stops being equal to the event
    /// length. Such a clip is not cut by the morpher layer at all (finding 2 of
    /// R.35) — a linearly computed `source_in` of the piece would point to the wrong place.
    pub fn warps_time(&self) -> bool {
        self.time_warp().is_some()
    }

    /// The slot's time-warp declaration (D11.5): the slot consumes the source at its rate row.
    pub fn time_warp(&self) -> Option<kt_plugin_api::TimeWarp> {
        match self {
            FxInstance::Plugin(p) => p.manifest().decl.time_warp,
            _ => None,
        }
    }

    /// The base rate of a time-warp slot (its declared rate row).
    pub fn warp_rate(&self) -> Option<f64> {
        let tw = self.time_warp()?;
        match self {
            FxInstance::Plugin(p) => p.values.get(tw.rate_row).copied(),
            _ => None,
        }
    }

    /// Set a time-warp slot's base rate (the A/V pair's sync); false — not a warp slot.
    pub fn set_warp_rate(&mut self, rate: f64) -> bool {
        let Some(tw) = self.time_warp() else { return false };
        match self {
            FxInstance::Plugin(p) => p.set_idx(tw.rate_row, rate),
            _ => false,
        }
    }

    /// Whether a time-warp slot blends neighbouring frames on video (R.37 C5).
    pub fn warp_blends(&self) -> bool {
        let Some(tw) = self.time_warp() else { return false };
        match (self, tw.frames_row) {
            (FxInstance::Plugin(p), Some(f)) => p.values.get(f).is_some_and(|v| *v == 1.0),
            _ => false,
        }
    }

    /// Variant parameters (R.33): ONE source of truth for automation, clamping and
    /// UI. Previously three hand-written tables (`param_specs`, `set_param`, `get_param`)
    /// had to be edited in sync; now all three are generated from one `fx_params!`
    /// declaration.
    pub fn param_specs(&self) -> &'static [ParamSpec] {
        match self {
            // a plugin's passport lives in the installed registry (plugin-api-stage1)
            FxInstance::Plugin(p) => p.specs(),
            _ => fx_specs(self),
        }
    }

    /// Only automatable parameters (`ParamKind::Smooth`). A curve on a structural
    /// parameter makes no sense: changing it rebuilds the DSP (the reverb recreates the
    /// comb lines), while automation must be smooth — so the UI does not offer such
    /// parameters.
    pub fn auto_params(&self) -> impl Iterator<Item = &'static ParamSpec> {
        self.param_specs().iter().filter(|s| s.kind == ParamKind::Smooth)
    }

    pub fn param_spec(&self, name: &str) -> Option<&'static ParamSpec> {
        self.param_specs().iter().find(|s| s.name == name)
    }

    /// Set a parameter by name. The value is clamped to the spec range; integer
    /// fields are rounded. false — the name does not fit the variant (an orphan
    /// curve).
    pub fn set_param(&mut self, name: &str, v: f64) -> bool {
        if let FxInstance::Plugin(p) = self {
            return p.set(name, v);
        }
        let Some(spec) = self.param_spec(name) else { return false };
        fx_set_param(self, name, v.clamp(spec.min, spec.max))
    }

    /// Current value of a parameter by name (for the automation UI).
    pub fn get_param(&self, name: &str) -> Option<f64> {
        if let FxInstance::Plugin(p) = self {
            return p.get(name);
        }
        fx_get_param(self, name)
    }

    /// Blend two states of ONE kind: numeric parameters linearly, everything else
    /// from the nearer end (R.54, item 433).
    ///
    /// Why this belongs to the model, not the UI: the force axis in the picker moves the cursor
    /// BETWEEN neighbouring variants, and “how much is set here” is shown by intermediate frames.
    /// Declaring a “main parameter” for each kind (like the `Option` skimming in FCP) is neither
    /// needed nor harmful for this: `VHS` and `Color Grade` have four such parameters each,
    /// so choosing one would be arbitrary; mixing two CURATED points
    /// gives a meaningful move
    /// across all the knobs at once.
    ///
    /// Non-numeric values (checkboxes, modes, camera, keyframes) cannot be interpolated,
    /// so the NEAREST end is the basis: up to the midpoint — `self`, beyond it — `other`.
    /// So it switches exactly at the midpoint,
    /// not “sometime”.
    ///
    /// Different kinds are not mixed: the nearer end is returned as is.
    /// `t` is clamped to 0..1; `t == 0` and `t == 1` give the ENDS BYTE FOR BYTE —
    /// the rule “a click on a cell gives exactly its variant” rests on this.
    pub fn lerp(&self, other: &FxInstance, t: f64) -> FxInstance {
        let t = t.clamp(0.0, 1.0);
        let near = if t < 0.5 { self } else { other };
        // the KIND, not the enum variant: two plugin slots share the `Plugin` discriminant, and
        // comparing it alone blended blur's `radius` into glow's (found when both moved,
        // plugin-api-barriers 3); a missing slot never blends
        if std::mem::discriminant(self) != std::mem::discriminant(other)
            || self.tag() != other.tag()
            || matches!(self, FxInstance::Missing(_))
        {
            return near.clone();
        }
        if t == 0.0 || t == 1.0 {
            return near.clone();
        }
        let mut out = near.clone();
        for s in self.param_specs() {
            let (Some(a), Some(b)) = (self.get_param(&s.name), other.get_param(&s.name)) else {
                continue;
            };
            out.set_param(&s.name, a + (b - a) * t);
        }
        out
    }
}

// the passport macros are kt-plugin-api's (exported), used here under their former names
#[allow(unused_imports)]
pub(crate) use kt_plugin_api::{flags_for, fx_cast, params_for, params_for_struct};

params_for! { FxInstance, fx_specs, fx_set_param, fx_get_param, fx_set_idx, fx_get_idx, {
    // ---- audio (R.33: automated by the shared mechanism) ----------------
    LayerMix {
        amount: f64, 0.0, 1.0, 1.0, 0.01, Norm, Smooth;
    },
    // ---- video 2D --------------------------------------------------------
    Geometry {
        crop_l: f64, 0.0, 0.95, 0.0, 0.005, Norm, Smooth;
        crop_t: f64, 0.0, 0.95, 0.0, 0.005, Norm, Smooth;
        crop_r: f64, 0.0, 0.95, 0.0, 0.005, Norm, Smooth;
        crop_b: f64, 0.0, 0.95, 0.0, 0.005, Norm, Smooth;
        pos_x: f64, -2.0, 2.0, 0.0, 0.005, Norm, Smooth;
        pos_y: f64, -2.0, 2.0, 0.0, 0.005, Norm, Smooth;
        zoom: f64, 0.05, 32.0, 1.0, 0.01, Ratio, Smooth;
        rot: f64, -360.0, 360.0, 0.0, 0.5, Deg, Smooth;
        anchor_x: f64, 0.0, 1.0, 0.5, 0.005, Norm, Smooth;
        anchor_y: f64, 0.0, 1.0, 0.5, 0.005, Norm, Smooth;
    },
    CamMotion {
        time_scale: f64, 0.05, 8.0, 1.0, 0.01, Ratio, Smooth;
    },
    // fx-graph-dag D1: the Foreground's share, a curve like any parameter
    Merge {
        mix: f64, 0.0, 1.0, 1.0, 0.01, Norm, Smooth;
    },
}}

// Transition parameters — the same declaration as for effects: the field UI,
// clamping and (in future) automation come to them for free.
// Camera units are frozen by the format (R.29): world px and ZXY degrees.
params_for_struct! { CameraParams {
    pos_x: f64, -100_000.0, 100_000.0, 0.0, 1.0, Px, Smooth;
    pos_y: f64, -100_000.0, 100_000.0, 0.0, 1.0, Px, Smooth;
    pos_z: f64, -100_000.0, 100_000.0, 0.0, 1.0, Px, Smooth;
    rot_x: f64, -1440.0, 1440.0, 0.0, 0.5, Deg, Smooth;
    rot_y: f64, -1440.0, 1440.0, 0.0, 0.5, Deg, Smooth;
    rot_z: f64, -1440.0, 1440.0, 0.0, 0.5, Deg, Smooth;
    fov_deg: f64, 1.0, 179.0, 39.6, 0.5, Deg, Smooth;
}}

/// Crop-frame mode for pan/zoom (v1: fit/fill/stretch).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PanMode {
    #[default]
    Fit,
    Fill,
    Stretch,
}

/// Rule for fitting the source frame to the canvas (R.62, F-MED-004):
/// fit with TRANSPARENT margins / fill with cropping / stretch /
/// as is (1:1 pixel, centred; larger than the canvas — overflows the edge).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConformRule {
    #[default]
    Fit,
    Fill,
    Stretch,
    AsIs,
}

/// Rule at the EVENT level: follow the project or its own. The level “project +
/// exception at the event” is the owner’s decision for R.62: changing the project’s default
/// rewrites everyone who follows it and leaves the explicit ones untouched.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Conform {
    #[default]
    Project,
    Fit,
    Fill,
    Stretch,
    AsIs,
}

impl Conform {
    /// Resolve the event rule to the project rule.
    pub fn resolve(self, project: ConformRule) -> ConformRule {
        match self {
            Conform::Project => project,
            Conform::Fit => ConformRule::Fit,
            Conform::Fill => ConformRule::Fill,
            Conform::Stretch => ConformRule::Stretch,
            Conform::AsIs => ConformRule::AsIs,
        }
    }

    /// KEY of a variant for the property passport (`Choice` stores the key, not
    /// the number). It matches what serde writes — one fact must not
    /// have a second spelling.
    pub fn tag(self) -> &'static str {
        match self {
            Conform::Project => "project",
            Conform::Fit => "fit",
            Conform::Fill => "fill",
            Conform::Stretch => "stretch",
            Conform::AsIs => "as_is",
        }
    }

    pub fn from_tag(key: &str) -> Option<Conform> {
        CONFORM_KEYS.iter().position(|k| *k == key).map(|i| CONFORM_ALL[i])
    }

    pub fn from_rule(r: ConformRule) -> Conform {
        match r {
            ConformRule::Fit => Conform::Fit,
            ConformRule::Fill => Conform::Fill,
            ConformRule::Stretch => Conform::Stretch,
            ConformRule::AsIs => Conform::AsIs,
        }
    }
}

/// LEADING node “Geometry” of a video event (R.62): conform rule +
/// crop (source fractions), position (canvas fractions, 0 — centred), zoom,
/// rotation (degrees) around the anchor (frame fractions). It sits FIRST in the chain
/// (`ClipEvent.geometry_pos`), is dragged, cannot be deleted — like
/// Pan/Crop in Vegas.
///
/// An event field, NOT an `fx` slot: this way slot indices and curve/link addresses
/// do not shift because the event gained a node; the engine
/// materializes it into the chain at position `geometry_pos` when building.
/// Additional nodes of the same kind — `FxInstance::Geometry` (without a rule).
/// Place reserved for a mask (a separate change): an adjacent field, order inside the node —
/// crop → mask → placement.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct EventGeometry {
    #[serde(default, skip_serializing_if = "is_default_conform")]
    pub rule: Conform,
    #[serde(default, skip_serializing_if = "is_zero_f64")]
    pub crop_l: f64,
    #[serde(default, skip_serializing_if = "is_zero_f64")]
    pub crop_t: f64,
    #[serde(default, skip_serializing_if = "is_zero_f64")]
    pub crop_r: f64,
    #[serde(default, skip_serializing_if = "is_zero_f64")]
    pub crop_b: f64,
    #[serde(default, skip_serializing_if = "is_zero_f64")]
    pub pos_x: f64,
    #[serde(default, skip_serializing_if = "is_zero_f64")]
    pub pos_y: f64,
    #[serde(default = "default_zoom", skip_serializing_if = "is_one")]
    pub zoom: f64,
    #[serde(default, skip_serializing_if = "is_zero_f64")]
    pub rot: f64,
    #[serde(default = "default_half", skip_serializing_if = "is_half")]
    pub anchor_x: f64,
    #[serde(default = "default_half", skip_serializing_if = "is_half")]
    pub anchor_y: f64,
}

fn is_default_conform(c: &Conform) -> bool {
    *c == Conform::Project
}
fn is_half(v: &f64) -> bool {
    *v == 0.5
}

impl Default for EventGeometry {
    fn default() -> Self {
        EventGeometry {
            rule: Conform::Project,
            crop_l: 0.0,
            crop_t: 0.0,
            crop_r: 0.0,
            crop_b: 0.0,
            pos_x: 0.0,
            pos_y: 0.0,
            zoom: 1.0,
            rot: 0.0,
            anchor_x: 0.5,
            anchor_y: 0.5,
        }
    }
}

impl EventGeometry {
    pub fn is_default(&self) -> bool {
        *self == EventGeometry::default()
    }

    /// Parameters are identity (the rule does not count): the node moves nothing,
    /// it only conforms the frame by the rule.
    pub fn params_identity(&self) -> bool {
        self.node().geometry_is_identity()
    }

    /// The same node as a chain slot (without the rule) — the form that
    /// kt-fx sees. The leading node is materialized by the engine into the chain at
    /// position `geometry_pos`.
    pub fn node(&self) -> FxInstance {
        FxInstance::Geometry {
            lead: true,
            crop_l: self.crop_l,
            crop_t: self.crop_t,
            crop_r: self.crop_r,
            crop_b: self.crop_b,
            pos_x: self.pos_x,
            pos_y: self.pos_y,
            zoom: self.zoom,
            rot: self.rot,
            anchor_x: self.anchor_x,
            anchor_y: self.anchor_y,
        }
    }

    /// Back from a slot (the rule stays its own).
    pub fn with_node(mut self, n: &FxInstance) -> EventGeometry {
        if let FxInstance::Geometry {
            crop_l,
            crop_t,
            crop_r,
            crop_b,
            pos_x,
            pos_y,
            zoom,
            rot,
            anchor_x,
            anchor_y,
            ..
        } = n
        {
            self.crop_l = *crop_l;
            self.crop_t = *crop_t;
            self.crop_r = *crop_r;
            self.crop_b = *crop_b;
            self.pos_x = *pos_x;
            self.pos_y = *pos_y;
            self.zoom = *zoom;
            self.rot = *rot;
            self.anchor_x = *anchor_x;
            self.anchor_y = *anchor_y;
        }
        self
    }
}

/// Keys of the conform rule for the property passport (R.63): the rule is
/// a published property of the leading node, just like zoom.
pub const CONFORM_KEYS: &[&str] = &["project", "fit", "fill", "stretch", "as_is"];
const CONFORM_ALL: [Conform; 5] =
    [Conform::Project, Conform::Fit, Conform::Fill, Conform::Stretch, Conform::AsIs];

params_for_struct! { EventGeometry {
    crop_l: f64, 0.0, 0.95, 0.0, 0.005, Norm, Smooth;
    crop_t: f64, 0.0, 0.95, 0.0, 0.005, Norm, Smooth;
    crop_r: f64, 0.0, 0.95, 0.0, 0.005, Norm, Smooth;
    crop_b: f64, 0.0, 0.95, 0.0, 0.005, Norm, Smooth;
    pos_x: f64, -2.0, 2.0, 0.0, 0.005, Norm, Smooth;
    pos_y: f64, -2.0, 2.0, 0.0, 0.005, Norm, Smooth;
    zoom: f64, 0.05, 32.0, 1.0, 0.01, Ratio, Smooth;
    rot: f64, -360.0, 360.0, 0.0, 0.5, Deg, Smooth;
    anchor_x: f64, 0.0, 1.0, 0.5, 0.005, Norm, Smooth;
    anchor_y: f64, 0.0, 1.0, 0.5, 0.005, Norm, Smooth;
} choice rule: CONFORM_KEYS, Conform}

/// How to get a frame that is absent in the source (R.37 item 2): a stretched
/// video asks for material between frames. `Nearest` — keep the nearest one
/// (determinism, zero extra decode); `Blend` — linearly mix two adjacent
/// ones. A third option will go here: fruc_vulkan.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FrameMode {
    #[default]
    Nearest,
    Blend,
}

/// CamMotion keyframe by clip progress t∈[0,1].
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct CamKeyframe {
    pub t: f64,
    #[serde(default)]
    pub pan_x: f64,
    #[serde(default)]
    pub pan_y: f64,
    #[serde(default = "default_zoom")]
    pub zoom: f64,
}

/// Camera event on a camera track (R.29, pattern — the morph track): the event is
/// both a camera and its “time switch on” (like a
/// camera layer in AE). There may be several cameras — the one active at moment t
/// is chosen by `Project::active_camera_at` by a deterministic rule.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CameraEvent {
    pub id: CameraId,
    /// Index of a camera track (0..camera_lanes).
    pub lane: u32,
    pub start: Tick,
    pub duration: Tick,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub name: String,
    /// Base parameters (keyframes override them).
    pub cam: CameraParams,
    /// LEGACY input (R.34 K3): animation by event progress t∈[0,1].
    /// Read from old files and converted to `auto`; new curves
    /// are not written here.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub keyframes: Vec<CameraKeyframe>,
    /// Camera parameter curves — the SAME mechanism as for effects
    /// (R.34 K3). The key position is a tick FROM THE START of the event: moving the camera
    /// carries its animation along, and changing the length opens/hides keys
    /// like clip trimming (“nothing grows back by itself”, item 20 of round 28).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub auto: Vec<ParamCurve>,
    #[serde(default = "default_true")]
    pub ease: bool,
}

/// Camera parameters. Default — “50 mm”: perspective with fov ≈ 39.6°, auto-
/// distance (pos_z = 0 is treated by the engine as −(H/2)/tan(fov/2)) — a layer
/// at z=0 with identity Pan3d renders 1:1, 2D projects do not change
/// by a single pixel. Units — world px and degrees (ZXY), as in Pan3d.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct CameraParams {
    #[serde(default)]
    pub pos_x: f64,
    #[serde(default)]
    pub pos_y: f64,
    /// 0 = “auto” (default distance 50 mm).
    #[serde(default)]
    pub pos_z: f64,
    /// Point of interest (two-node camera, as in AE). None — one-node:
    /// looks along +Z.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target: Option<(f64, f64, f64)>,
    /// Extra rotation AFTER target (AE orientation), degrees, ZXY.
    #[serde(default)]
    pub rot_x: f64,
    #[serde(default)]
    pub rot_y: f64,
    #[serde(default)]
    pub rot_z: f64,
    /// Vertical FOV in degrees.
    #[serde(default = "default_fov")]
    pub fov_deg: f64,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub ortho: bool,
}

impl Default for CameraParams {
    fn default() -> CameraParams {
        CameraParams {
            pos_x: 0.0,
            pos_y: 0.0,
            pos_z: 0.0,
            target: None,
            rot_x: 0.0,
            rot_y: 0.0,
            rot_z: 0.0,
            fov_deg: default_fov(),
            ortho: false,
        }
    }
}

/// Camera keyframe by event progress t∈[0,1].
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct CameraKeyframe {
    pub t: f64,
    pub cam: CameraParams,
}

impl CameraEvent {
    /// Camera parameters at timeline moment t (pattern: cam_at from kt-fx):
    /// event progress 0..1, linear interpolation of scalar fields between
    /// keyframes, smoothstep when eased, beyond the edges — the edge values. `target`
    /// is interpolated only when set at both points of the segment (otherwise
    /// the left value is kept); `ortho` — from the left point.
    /// [`CameraEvent::params_at`] with the curves compiled once (`RowCurves::compile(&self.cam,
    /// &self.auto)`, frame-work-by-edit row 169): the same bits, no lookup by name per frame.
    pub fn params_at_rows(&self, rows: &RowCurves, t: Tick) -> CameraParams {
        if !self.auto.is_empty() {
            let mut cam = self.cam;
            rows.apply(&mut cam, Tick(t.0 - self.start.0));
            return cam;
        }
        self.params_at(t)
    }

    pub fn params_at(&self, t: Tick) -> CameraParams {
        if !self.auto.is_empty() {
            // general mechanism (R.34 K3): a curve per parameter, position —
            // tick from the start of the event
            let local = Tick(t.0 - self.start.0);
            let mut cam = self.cam;
            for c in &self.auto {
                if c.keys.is_empty() {
                    continue;
                }
                kt_time::cost::add(kt_time::cost::Cost::ParamByName, 1);
                cam.set_param(&c.param, curve_value(&c.keys, local));
            }
            return cam;
        }
        if self.keyframes.is_empty() {
            return self.cam;
        }
        let span = self.duration.0.max(1);
        let u = ((t.0 - self.start.0) as f64 / span as f64).clamp(0.0, 1.0);
        let keys = &self.keyframes;
        if u <= keys[0].t {
            return keys[0].cam;
        }
        for w in keys.windows(2) {
            let (a, b) = (&w[0], &w[1]);
            if u <= b.t {
                let seg = (b.t - a.t).max(1e-9);
                let mut s = ((u - a.t) / seg).clamp(0.0, 1.0);
                if self.ease {
                    s = s * s * (3.0 - 2.0 * s); // smoothstep01
                }
                let l = |x: f64, y: f64| x + (y - x) * s;
                return CameraParams {
                    pos_x: l(a.cam.pos_x, b.cam.pos_x),
                    pos_y: l(a.cam.pos_y, b.cam.pos_y),
                    pos_z: l(a.cam.pos_z, b.cam.pos_z),
                    target: match (a.cam.target, b.cam.target) {
                        (Some(ta), Some(tb)) => Some((l(ta.0, tb.0), l(ta.1, tb.1), l(ta.2, tb.2))),
                        _ => a.cam.target,
                    },
                    rot_x: l(a.cam.rot_x, b.cam.rot_x),
                    rot_y: l(a.cam.rot_y, b.cam.rot_y),
                    rot_z: l(a.cam.rot_z, b.cam.rot_z),
                    fov_deg: l(a.cam.fov_deg, b.cam.fov_deg),
                    ortho: a.cam.ortho,
                };
            }
        }
        keys.last().unwrap().cam
    }
}

/// Active camera from the list (R.29 rule — see Project::active_camera_at;
/// pub function, so that the engine applies THE SAME rule to its snapshot).
pub fn active_camera_in(cameras: &Events<CameraEvent>, t: Tick) -> Option<&CameraEvent> {
    cameras
        .iter()
        .filter(|c| c.start.0 <= t.0 && t.0 < (c.start + c.duration).0)
        .max_by_key(|c| (std::cmp::Reverse(c.lane), c.start.0, c.id.0))
}

/// Default vertical FOV — a moderate perspective in the spirit of the 50-mm
/// AE camera; exact equivalence to millimetres is not promised (we do not drag
/// cinema arithmetic into the model).
fn default_fov() -> f64 {
    39.6
}

fn default_half() -> f64 {
    0.5
}

fn default_zoom() -> f64 {
    1.0
}
fn default_one() -> f64 {
    1.0
}
fn is_one(v: &f64) -> bool {
    *v == 1.0
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SlowedKeyframe {
    pub t: f64,
    pub rate: f64,
    pub mix: f32,
}

impl FxInstance {
    // Effect constructors with DEFAULTS for added fields (R.33, stage 5): struct literals in
    // calling code were replaced with them, so that the next parameter does not require editing
    // fifty places. A plugin kind has one constructor, `builtin(id)` (plugin-api-stage1 7.1).














    /// The effect has a key input — its kind takes a SOUND source (second-source-input; the compressor's key):
    /// the key is the slot's source (`key_sources`), and its second socket may take an arm of its own chain
    /// (fx-graph-dag D4), as a Merge's Foreground.
    /// The kind's outputs beyond its line output (fx-graph-outputs D1): `FxIn::Out(slot, k)` reads `outputs()[k − 1]`.
    pub fn outputs(&self) -> &'static [kt_plugin_api::OutputDecl] {
        match self {
            FxInstance::Plugin(p) => p.plugin().map(|pl| pl.manifest().decl.outputs).unwrap_or(&[]),
            _ => &[],
        }
    }

    /// The outputs the slot's values use (`Decl.outputs_used`): what the graph offers as dots and joins back.
    pub fn outputs_in_use(&self) -> &'static [kt_plugin_api::OutputDecl] {
        let all = self.outputs();
        match self {
            FxInstance::Plugin(p) => match p.plugin().and_then(|pl| pl.manifest().decl.outputs_used) {
                Some(used) => &all[..used(&kt_plugin_api::ParamValues(p.values.clone())).min(all.len())],
                None => all,
            },
            _ => all,
        }
    }

    /// The kind's line output and outputs in use sum back to its input (`Decl.joins_back`, a crossover).
    pub fn joins_back(&self) -> bool {
        matches!(self, FxInstance::Plugin(p) if p.plugin().is_some_and(|pl| pl.manifest().decl.joins_back))
    }

    pub fn has_key_socket(&self) -> bool {
        match self {
            FxInstance::Plugin(p) => {
                p.manifest().decl.sources.first().is_some_and(|d| d.kind == kt_plugin_api::SourceKind::Sound)
            }
            _ => false,
        }
    }







    /// A BUILT-IN plugin kind at its passport's defaults (plugin-api-stage1 7.1: one constructor
    /// instead of a wrapper per moved kind, as `TransitionKind::builtin`); the built-in set must be
    /// installed (`kt_plugins_builtin::install()`), otherwise this panics naming the id.
    pub fn builtin(id: &str) -> FxInstance {
        FxInstance::plugin(id).unwrap_or_else(|| panic!("{id} is not registered: install the built-in plugin set first"))
    }

    /// A plugin slot of `id` at its passport's defaults; `None` — no such plugin is registered.
    pub fn plugin(id: &str) -> Option<FxInstance> {
        crate::plugin_slot::PluginSlot::new(kt_plugin_api::Family::Fx, id).map(FxInstance::Plugin)
    }

    /// A plugin slot of `id` with the given values in passport order (clamped and cast like any
    /// write); `None` — no such plugin.
    pub fn plugin_with(id: &str, values: &[f64]) -> Option<FxInstance> {
        let mut slot = crate::plugin_slot::PluginSlot::new(kt_plugin_api::Family::Fx, id)?;
        for (i, v) in values.iter().enumerate() {
            slot.set_idx(i, *v);
        }
        Some(FxInstance::Plugin(slot))
    }














    /// Additional “Geometry” node with zoom around the centre (replacing the
    /// former “Pan: stretch, zoom z”).
    pub fn geometry_zoom(zoom: f64) -> FxInstance {
        let mut g = EventGeometry { zoom, ..Default::default() }.node();
        if let FxInstance::Geometry { lead, .. } = &mut g {
            *lead = false;
        }
        g
    }

    /// Additional “Geometry” node with position (canvas fractions) and zoom.
    pub fn geometry_at(pos_x: f64, pos_y: f64, zoom: f64) -> FxInstance {
        let mut g = EventGeometry { pos_x, pos_y, zoom, ..Default::default() }.node();
        if let FxInstance::Geometry { lead, .. } = &mut g {
            *lead = false;
        }
        g
    }

    pub fn geometry() -> FxInstance {
        EventGeometry::default().node()
    }

    /// Additional (non-leading) “Geometry” node from the catalog.
    pub fn geometry_node() -> FxInstance {
        let mut g = EventGeometry::default().node();
        if let FxInstance::Geometry { lead, .. } = &mut g {
            *lead = false;
        }
        g
    }

    /// Whether this is a leading “Geometry” node (materialized by the engine).
    pub fn is_lead_geometry(&self) -> bool {
        matches!(self, FxInstance::Geometry { lead: true, .. })
    }

    /// “Geometry” node with identity parameters. The conform rule is not part of it:
    /// whether the LEADING node is identity is decided by kt-fx from the source kind
    /// and the canvas (`geometry_is_identity_in`).
    pub fn geometry_is_identity(&self) -> bool {
        match self {
            FxInstance::Geometry {
                crop_l,
                crop_t,
                crop_r,
                crop_b,
                pos_x,
                pos_y,
                zoom,
                rot,
                ..
            } => {
                *crop_l == 0.0
                    && *crop_t == 0.0
                    && *crop_r == 0.0
                    && *crop_b == 0.0
                    && *pos_x == 0.0
                    && *pos_y == 0.0
                    && *zoom == 1.0
                    && *rot == 0.0
            }
            _ => false,
        }
    }

    pub fn cam_motion() -> FxInstance {
        FxInstance::CamMotion { mode: PanMode::Fit, ease: true, time_scale: 1.0, keyframes: vec![] }
    }


    /// A centred 2×2 event grid — a plugin slot (plugin-api-stage1, D11.3).
    pub fn event_grid() -> FxInstance {
        FxInstance::plugin_with("event_grid", &[2.0, 2.0, 1.0])
            .expect("event_grid is not registered: install the built-in plugin set first")
    }


    /// Whether the slot looks through a 3D camera (it has a `RowRole::Camera` row): the engine
    /// resolves the camera for such a chain and probes the clip's decode scale over time.
    pub fn uses_camera(&self) -> bool {
        match self {
            FxInstance::Plugin(p) => {
                let m = p.manifest();
                (0..m.passport.len()).any(|i| m.row(i).store == kt_plugin_api::Store::Ref(kt_plugin_api::RowRole::Camera))
            }
            _ => false,
        }
    }

    /// The pinned camera of a camera slot (R.29): `None` — the camera active at the time.
    pub fn pinned_camera(&self) -> Option<CameraId> {
        match self {
            FxInstance::Plugin(p) => p.refs(kt_plugin_api::RowRole::Camera).next().map(|(_, id)| CameraId(id)),
            _ => None,
        }
    }

    /// Pin (or unpin) the camera; false when the effect has no camera row.
    pub fn set_pinned_camera(&mut self, camera: Option<CameraId>) -> bool {
        match self {
            FxInstance::Plugin(p) => p.set_ref(kt_plugin_api::RowRole::Camera, camera.map(|c| c.0)),
            _ => false,
        }
    }

    /// A blur of `radius` on both axes — a plugin slot (plugin-api-barriers, stage 3).
    pub fn blur(radius: u32) -> FxInstance {
        FxInstance::plugin_with("blur", &[radius as f64, 0.0])
            .expect("blur is not registered: install the built-in plugin set first")
    }

    /// White edges at `threshold`, one pixel thick — a plugin slot (plugin-api-barriers 4.1).
    pub fn edges(threshold: u32) -> FxInstance {
        FxInstance::plugin_with("edges", &[threshold as f64, 1.0, 255.0, 255.0, 255.0])
            .expect("edges is not registered: install the built-in plugin set first")
    }

    /// Gain of `db` at the centre — a plugin slot (plugin-api-stage1, stage 3).
    pub fn gain(db: f32) -> FxInstance {
        FxInstance::plugin_with("gain", &[db as f64, 0.0])
            .expect("gain is not registered: install the built-in plugin set first")
    }

    /// A VHS of `rgb_shift` and `bleed` (scan step 4, no jitter) — a plugin slot (plugin-api-barriers 4.2).
    pub fn vhs(rgb_shift: u32, bleed: f64) -> FxInstance {
        FxInstance::plugin_with("vhs", &[rgb_shift as f64, bleed, 4.0, 0.0])
            .expect("vhs is not registered: install the built-in plugin set first")
    }

    /// A glow of `strength` (radius 4, no threshold, white) — a plugin slot (plugin-api-barriers).
    pub fn glow(strength: f64) -> FxInstance {
        FxInstance::plugin_with("glow", &[strength, 4.0, 0.0, 255.0, 255.0, 255.0])
            .expect("glow is not registered: install the built-in plugin set first")
    }

    /// A chroma key on `key` (no spill suppression) — a plugin slot (plugin-api-barriers 4.2).
    pub fn greenscreen(key: [u8; 3], tolerance: u32, softness: u32) -> FxInstance {
        FxInstance::plugin_with("greenscreen", &[key[0] as f64, key[1] as f64, key[2] as f64, tolerance as f64, softness as f64, 0.0])
            .expect("greenscreen is not registered: install the built-in plugin set first")
    }

    /// Noise of `amount` (fine, grey) — a plugin slot (plugin-api-barriers 4.2).
    pub fn noise(amount: f64) -> FxInstance {
        FxInstance::plugin_with("noise", &[amount, 1.0, 0.0]).expect("noise is not registered: install the built-in plugin set first")
    }

    /// Slowed+Reverb at a rate, a mix and a delay, the rest at the defaults — a plugin slot
    /// (plugin-api-stage1, D11.5).
    pub fn slowed_reverb(rate: f64, mix: f32, reverb_delay_ms: f32) -> FxInstance {
        let mut f = FxInstance::plugin("slowed_reverb")
            .expect("slowed_reverb is not registered: install the built-in plugin set first");
        f.set_param("rate", rate);
        f.set_param("mix", mix as f64);
        f.set_param("reverb_delay_ms", reverb_delay_ms as f64);
        f
    }
}

#[derive(Debug, thiserror::Error, PartialEq)]
pub enum ProjectError {
    #[error("unsupported format_version {0} (supported: {FORMAT_VERSION})")]
    UnsupportedVersion(u32),
    #[error("invalid json: {0}")]
    Json(String),
    #[error("the loudness target or the program stage is out of range")]
    BadLoudness,
    #[error("event {0:?}: a frame hold outside the event's material, of no length, or two at one frame")]
    BadHold(ClipId),
    #[error("the effect {0:?} is a stage of the program itself: no project holds it")]
    InternalKind(String),
    #[error("clip {0:?}: duration must be positive")]
    NonPositiveDuration(ClipId),
    #[error("clip {0:?}: negative source_in")]
    NegativeSourceIn(ClipId),
    #[error("clip {0:?}: unknown media {1:?}")]
    UnknownMedia(ClipId, MediaId),
    #[error("duplicate clip id {0:?}")]
    DuplicateClipId(ClipId),
    #[error("clip {0:?}: id is in the range reserved for morpher slices")]
    ReservedClipId(ClipId),
    #[error("marked area: name must not be empty")]
    AreaUnnamed,
    #[error("marked area {0:?}: duration must be positive")]
    AreaEmpty(String),
    #[error("duplicate name {0:?} (areas and named ranges share one namespace)")]
    DuplicateName(String),
    #[error("duplicate media id {0:?}")]
    DuplicateMediaId(MediaId),
    #[error("settings: fps must divide {tick_hz}", tick_hz = kt_time::TICK_HZ)]
    BadFps,
    #[error("project conform rule must be a rule, not “follow project”")]
    BadConform,
    #[error("clip {0:?}: geometry position beyond the chain")]
    BadGeometryPos(ClipId),
    #[error("track {0:?}: its sound track is not a free audio track of its list")]
    BadTrackSound(TrackId),
    #[error("reel {0:?}: raster must be even 16..8192, fps a divisor of 90000 in 1..120")]
    BadSequenceSettings(MediaId),
    #[error("region: end must be greater than start")]
    BadRegion,
    #[error("duplicate morpher id {0:?}")]
    DuplicateMorphId(MorphId),
    #[error("morpher {0:?}: unknown target clip {1:?}")]
    MorphUnknownTarget(MorphId, ClipId),
    #[error("morpher {0:?}: unknown media {1:?}")]
    MorphUnknownMedia(MorphId, MediaId),
    #[error("duplicate transition id {0:?}")]
    DuplicateTransitionId(TransitionId),
    #[error("transition {0:?}: unknown clip {1:?}")]
    TransitionUnknownClip(TransitionId, ClipId),
    #[error("transition {0:?}: clips are neither butt-joined nor staggered-overlapping")]
    TransitionNotAtJoint(TransitionId),
    #[error("transition {0:?}: a third clip {1:?} sits inside the overlap window")]
    TransitionOverlapBusy(TransitionId, ClipId),
    #[error("transition {0:?}: window exceeds clip bodies")]
    TransitionTooWide(TransitionId),
    #[error("transition {0:?}: window below minimal duration")]
    TransitionTooShort(TransitionId),
    #[error("two transitions on joint {0:?}->{1:?}")]
    DuplicateTransitionJoint(Option<ClipId>, Option<ClipId>),
    #[error("transition {0:?}: no clip on either side")]
    TransitionWithoutClips(TransitionId),
    #[error("transition windows overlap on a lane: {0:?}, {1:?}")]
    TransitionWindowsOverlap(TransitionId, TransitionId),
    #[error("duplicate foreign key {0}")]
    DuplicateForeignKey(u64),
    #[error("clips overlap on a lane: {0:?}, {1:?} (crossfade is an explicit transition)")]
    ClipOverlap(ClipId, ClipId),
    #[error("clip {0:?} overlaps a foreign placeholder (key {1})")]
    ForeignOverlap(ClipId, u64),
    #[error("duplicate camera id {0:?}")]
    DuplicateCameraId(CameraId),
    #[error("camera {0:?}: duration must be positive")]
    CameraBadDuration(CameraId),
    #[error("camera {0:?}: fov must be in (0, 180)")]
    CameraBadFov(CameraId),
    #[error("camera {0:?}: keyframes must be sorted within [0, 1]")]
    CameraBadKeyframes(CameraId),
    #[error("clip {0:?}: fx automation keys must be finite and sorted within [0, 1]")]
    BadFxAuto(ClipId),
    #[error("transition {0:?}: parameter curves must be finite, sorted and known")]
    BadTransitionAuto(TransitionId),
    // --- nested sequences (R.50) ---
    #[error("sequence {0:?} would contain itself: {1}")]
    SequenceCycle(MediaId, String),
    #[error("sequence {0:?} ({1}) nests deeper than {MAX_NEST_DEPTH} levels")]
    SequenceTooDeep(MediaId, String),
    #[error("sequence {0:?}: name must not be empty")]
    SequenceUnnamed(MediaId),
    #[error("sequence {0:?}: morph layers inside a reel cannot target areas or named ranges")]
    MorphRefInsideSequence(MorphId),
    #[error("media id {0:?} is out of range (top bit is reserved for nested sequences)")]
    MediaIdTooLarge(MediaId),
    // --- in-place reel expansion (R.55, stage 5) ---
    #[error("clip {0:?} crossed the expanded band boundary: an event cannot change reels")]
    BandEscape(ClipId),
    // --- object tracks (R.62, change B) ---
    #[error("reel {0:?}: {1:?} track {2} does not exist")]
    TrackMissing(Option<MediaId>, LaneKind, u32),
    #[error("track {0:?}: curves on a track are not supported yet (timeline-time domain)")]
    TrackCurvesUnsupported(TrackId),
    // --- shape masks (shape-masks) ---
    #[error("clip {0:?}: {1}")]
    BadMasks(ClipId, crate::mask::MaskError),
    #[error("clip {0:?}: masks belong to video events")]
    MasksOnAudio(ClipId),
    #[error("clip {0:?}: masks name an effect slot past the end of the chain")]
    MasksPastChain(ClipId),
    // --- trackers (point-tracker) ---
    #[error("{0}")]
    Trackers(crate::tracker::TrackerError),
    #[error("clip {0:?}: the effect graph is refused at slot {1}: {2:?}")]
    BadGraph(ClipId, usize, crate::fx_graph::GraphWhy),
    #[error("track {0:?}: the effect graph is refused at slot {1}: {2:?}")]
    BadTrackGraph(TrackId, usize, crate::fx_graph::GraphWhy),
    #[error("morpher {0:?}: the effect graph is refused at slot {1}: {2:?}")]
    BadPatchGraph(MorphId, usize, crate::fx_graph::GraphWhy),
    #[error("clip {0:?}: the source of slot {1} is refused: {2:?}")]
    BadSource(ClipId, usize, crate::sources::SourceWhy),
    #[error("a source reads its own event back: {0:?}")]
    SourceCycle(Vec<ClipId>),
    #[error("track {0:?}: {1}")]
    BadTrackMasks(TrackId, crate::mask::MaskError),
    #[error("track {0:?}: masks belong to video tracks")]
    TrackMasksOnAudio(TrackId),
    // --- source of curve values (R.59, item 466) ---
    #[error(
        "clip {0:?}: this curve is driven by a formula or a link, and nothing evaluates those yet"
    )]
    CurveSourceUnsupported(ClipId),
    #[error("clip {0:?}: the curve source cannot be resolved: {1}")]
    CurveSourceBroken(ClipId, String),
    // --- property link (R.61) ---
    #[error("{0}")]
    BadLink(#[from] crate::links::LinkError),
    // --- generator parameters on an event (R.59, stage 2) ---
    #[error("clip {0:?} sits on a generator but carries no generator values")]
    GenMissing(ClipId),
    #[error("clip {0:?} carries generator values but its media is a file")]
    GenOnFile(ClipId),
    #[error("clip {0:?}: generator values are of a different kind than the media says")]
    GenKindMismatch(ClipId),
    #[error("clip {0:?}: generator curve '{1}' names no parameter of this kind")]
    GenAutoOrphan(ClipId, String),
    // --- public composition parameters (R.59, stage 3) ---
    #[error("reel {0:?}: duplicate published parameter id {1:?}")]
    PublishedDuplicateId(Option<MediaId>, PubId),
    #[error("reel {0:?}: published parameter {1:?} has an empty name")]
    PublishedUnnamed(Option<MediaId>, PubId),
    #[error("reel {0:?}: published parameter {1:?} points at a property that no longer exists")]
    PublishedTargetMissing(Option<MediaId>, PubId),
    #[error("reel {0:?}: published parameter {1:?} was declared with a different type")]
    PublishedTypeMismatch(Option<MediaId>, PubId),
    #[error("clip {0:?} carries overrides but does not sit on a reel")]
    OverrideOnPlainClip(ClipId),
    #[error("clip {0:?}: override {1:?} names nothing the reel published")]
    OverrideDangling(ClipId, PubId),
    #[error("clip {0:?}: override {1:?} carries a value of another type")]
    OverrideTypeMismatch(ClipId, PubId),
    #[error("clip {0:?}: override {1:?} carries a curve this property cannot take")]
    OverrideCurveNotAllowed(ClipId, PubId),
    #[error("clip {0:?}: override {1:?} has curve keys that are not finite and sorted")]
    OverrideBadCurve(ClipId, PubId),
    #[error("clip {0:?}: duplicate override {1:?}")]
    OverrideDuplicate(ClipId, PubId),
    /// multicam-convenience D1/D2: a reserved handle's value must name a real
    /// angle (in range) or a real audio track of the composition — not
    /// silently fall back to the default.
    #[error("clip {0:?}: multicam override {1:?} names no angle or sound track of the composition")]
    OverrideBadValue(ClipId, PubId),
    /// multicam-convenience D1: a reserved handle in the AUTHOR's list — the
    /// composition carries it by construction, and a hand-edited file must not
    /// shadow it.
    #[error("reel {0:?}: {1:?} is a reserved multicam handle, never declared in published")]
    ReservedPubId(Option<MediaId>, PubId),
    /// multicam-convenience D1: at least one angle.
    #[error("reel {0:?}: a multicam composition needs at least one angle")]
    MulticamNoAngles(MediaId),
    /// multicam-convenience D1: an angle's track must be of the reel.
    #[error("reel {0:?}: an angle names track {1:?} that is not of the reel")]
    MulticamTrackUnknown(MediaId, TrackId),
    /// multicam-convenience D1: the angles' tracks are distinct.
    #[error("reel {0:?}: two angles name the same track {1:?}")]
    MulticamTrackDuplicate(MediaId, TrackId),
    /// multicam-convenience D1: at most one multicam level in a chain of nests —
    /// an angle may hold a composition, not another multicam.
    #[error("reel {0:?}: a multicam chain reaches another multicam in reel {1:?}")]
    MulticamNested(MediaId, MediaId),
}

thread_local! {
    /// The reels' id index of each project a pass on this thread holds open (frame-work-by-edit).
    static SEQ_INDEX: std::cell::RefCell<Vec<(usize, std::collections::HashMap<MediaId, usize>)>> =
        const { std::cell::RefCell::new(Vec::new()) };
}

/// Run `f` with `p`'s reels indexed by id (found-defects 157): every `p.sequence(id)` inside answers
/// by the index instead of a scan of the reels. The borrow holds `p` unchanged for the whole of `f`,
/// so the index cannot go stale; the answer is the scan's (the first reel of an id).
pub fn with_sequence_index<R>(p: &Project, f: impl FnOnce() -> R) -> R {
    let key = p as *const Project as usize;
    if SEQ_INDEX.with(|v| v.borrow().iter().any(|(k, _)| *k == key)) {
        return f();
    }
    let mut m = std::collections::HashMap::with_capacity(p.sequences.len());
    for (i, s) in p.sequences.iter().enumerate() {
        m.entry(s.id).or_insert(i);
    }
    kt_time::cost::add(kt_time::cost::Cost::ReelPass, p.sequences.len() as u64);
    SEQ_INDEX.with(|v| v.borrow_mut().push((key, m)));
    struct Pop;
    impl Drop for Pop {
        fn drop(&mut self) {
            SEQ_INDEX.with(|v| v.borrow_mut().pop());
        }
    }
    let _pop = Pop;
    f()
}

/// Full check of a transition against the project: junction, fit, minimum,
/// uniqueness of the junction and non-overlap of windows on the track. `ignore` — the id of the
/// transition itself during SetTransition (do not compare with itself; Add passes None,
/// but the self-id is skipped too). Used by both validate() and the check_on
/// of commands (test 135).
pub fn check_transition_full(
    p: &dyn Reel,
    t: &TransitionEvent,
    ignore: Option<TransitionId>,
) -> Result<(), ProjectError> {
    let clip = |id: ClipId| p.clip(id);
    let find = |side: Option<ClipId>| -> Result<Option<&ClipEvent>, ProjectError> {
        match side {
            None => Ok(None),
            Some(id) => Ok(Some(clip(id).ok_or(ProjectError::TransitionUnknownClip(t.id, id))?)),
        }
    };
    let a = find(t.a)?;
    let b = find(t.b)?;
    // fade (R.25): one end is empty; the offset toward it by the body is not
    // limited, the junction is taken from the live clip. Since R.51 (item 399) a pair can
    // also be OVERLAPPED “staircase” — then the window is the overlap zone, and the
    // offsets are not used at all (dead weight until it goes back to a butt joint).
    let mut staggered = false;
    let (kind, lane, joint) = match (a, b) {
        (Some(a), Some(b)) => {
            let (a_end, b_end) = (a.start + a.duration, b.start + b.duration);
            if a.kind != b.kind || a.lane != b.lane {
                return Err(ProjectError::TransitionNotAtJoint(t.id));
            }
            if a_end == b.start {
                (a.kind, a.lane, a_end)
            } else if a.start < b.start && b.start < a_end && a_end < b_end {
                staggered = true;
                (a.kind, a.lane, a_end)
            } else {
                // full containment, equal starts, reverse order or a gap — such a pair has
                // neither direction nor a window
                return Err(ProjectError::TransitionNotAtJoint(t.id));
            }
        }
        (Some(a), None) => (a.kind, a.lane, a.start + a.duration),
        (None, Some(b)) => (b.kind, b.lane, b.start),
        (None, None) => return Err(ProjectError::TransitionWithoutClips(t.id)),
    };
    if staggered {
        // the window is set by the BODIES of the pair; a third clip in it breaks not the transition but
        // the surroundings (1/N zones remain without transitions — just as three without a
        // transition give 1/N, item 162).
        let (a, b) = (a.unwrap(), b.unwrap());
        let w = TickRange::new(b.start, a.start + a.duration);
        if w.end - w.start < MIN_TRANSITION_DURATION {
            return Err(ProjectError::TransitionTooShort(t.id));
        }
        if let Some(c) = p.lane_busy(kind, lane, w, a.id, b.id) {
            return Err(ProjectError::TransitionOverlapBusy(t.id, c));
        }
    } else {
        if t.in_offset.0 < 0
            || t.out_offset.0 < 0
            || a.is_some_and(|a| t.in_offset > a.duration)
            || b.is_some_and(|b| t.out_offset > b.duration)
        {
            return Err(ProjectError::TransitionTooWide(t.id));
        }
        if t.in_offset + t.out_offset < MIN_TRANSITION_DURATION {
            return Err(ProjectError::TransitionTooShort(t.id));
        }
    }
    // curves of the kind's parameters — the same rules as for effect curves
    for c in &t.auto {
        let sorted = c.keys.windows(2).all(|w| w[0].t <= w[1].t);
        let ok = c.keys.iter().all(|k| k.t.0 >= 0 && k.v.is_finite());
        if !sorted || !ok || t.kind.param_spec(&c.param).is_none() {
            return Err(ProjectError::BadTransitionAuto(t.id));
        }
    }
    let w = if staggered {
        TickRange::new(b.unwrap().start, joint)
    } else {
        TickRange::new(joint - t.in_offset, joint + t.out_offset)
    };
    for other in p.transitions() {
        if other.id == t.id || Some(other.id) == ignore {
            continue;
        }
        if (other.a, other.b) == (t.a, t.b) {
            return Err(ProjectError::DuplicateTransitionJoint(t.a, t.b));
        }
        let Some(oc) = other.a.or(other.b).and_then(clip) else { continue };
        let Some(ow) = other.window(p) else { continue };
        if oc.kind == kind && oc.lane == lane && w.start < ow.end && ow.start < w.end {
            return Err(ProjectError::TransitionWindowsOverlap(t.id, other.id));
        }
    }
    Ok(())
}

impl Project {
    /// Does any event or track of the project (its reels included) carry a mask
    /// (shape-masks)? The file version depends on this predicate.
    /// Some effect slot of the document — an event's, a track's or a morpher patch's, in any reel —
    /// lets the echo of the effects before an edge-reading kind ring on (pitch-tail-choice D6): the
    /// kind's declared echo row is set. The file is then format 3.
    pub fn has_ringing_echo(&self) -> bool {
        let rings = |f: &FxInstance| match f {
            FxInstance::Plugin(p) => p.manifest().decl.echo_row.is_some_and(|row| p.get(row).is_some_and(|v| v != 0.0)),
            _ => false,
        };
        self.reels().any(|(_, reel)| {
            reel.clips().iter().any(|c| c.fx.iter().any(rings))
                || reel.tracks().iter().any(|t| t.fx.iter().any(rings))
                || reel.morphers().iter().any(|m| m.patch.audio_fx.iter().chain(&m.patch.video_fx).any(rings))
        })
    }

    /// A simulated device's sound rows are set somewhere (sim-audio-pairs): a slot of a paired
    /// video kind holds one of its `foreign_rows` (the rows only its sound reads) off its default.
    pub fn has_device_sound(&self) -> bool {
        let sound = |f: &FxInstance| match f {
            FxInstance::Plugin(p) => {
                let m = p.manifest();
                m.decl.pair.is_some()
                    && m.decl.foreign_rows.iter().any(|row| {
                        let i = m.passport.iter().position(|s| s.name == *row);
                        i.is_some_and(|i| p.values.get(i).is_some_and(|v| *v != m.row(i).store.cast(m.passport[i].default)))
                    })
            }
            _ => false,
        };
        self.reels().any(|(_, reel)| {
            reel.clips().iter().any(|c| c.fx.iter().any(sound))
                || reel.tracks().iter().any(|t| t.fx.iter().any(sound))
                || reel.morphers().iter().any(|m| m.patch.audio_fx.iter().chain(&m.patch.video_fx).any(sound))
        })
    }

    /// A video track names its sound track (track-device-sound) — the file's format 6.
    pub fn has_track_sound(&self) -> bool {
        self.tracks.iter().chain(self.sequences.iter().flat_map(|s| s.tracks.iter())).any(|t| t.sound.is_some())
    }

    /// A greenscreen says something an older build does not know (chroma-key-upgrade): a row of the new
    /// model off its default, a number past the former range, a curve on a new row — the file's format 10.
    pub fn has_key_model(&self) -> bool {
        const ROWS: &[&str] = &["balance_auto", "balance", "choke", "soften", "despill", "repl_r", "repl_g", "repl_b"];
        // rows whose range grew, and where it ended
        const WIDER: &[(&str, f64)] = &[("tolerance", 200.0), ("softness", 100.0)];
        let key = |f: &FxInstance| match f {
            FxInstance::Plugin(p) if p.id == "greenscreen" => {
                let m = p.manifest();
                let off = |row: &str| {
                    let i = m.passport.iter().position(|s| s.name == row);
                    i.is_some_and(|i| p.values.get(i).is_some_and(|v| *v != m.row(i).store.cast(m.passport[i].default)))
                };
                ROWS.iter().any(|r| off(r))
                    || WIDER.iter().any(|(row, most)| p.get(row).is_some_and(|v| v > *most))
            }
            _ => false,
        };
        // a key past the number the older build holds its row to. A formula's and a link's numbers are not
        // known here: such a file keeps its format, the older build clamps them as it did when it was made
        let beyond = |c: &ParamCurve, most: f64| c.keys.iter().any(|k| k.v > most);
        let of_key = |c: &ParamCurve| {
            ROWS.contains(&c.param.as_str()) || WIDER.iter().any(|(row, most)| c.param == *row && beyond(c, *most))
        };
        let curved = |fx: &[FxInstance], auto: &[Vec<ParamCurve>]| {
            fx.iter().zip(auto).any(|(f, c)| f.tag() == "greenscreen" && c.iter().any(of_key))
        };
        // a published row, and what the instances of its reel set it to
        let published = |seq: &Sequence| {
            seq.published.iter().any(|p| {
                let ParamOwner::FxSlot { slot } = p.target.owner else { return false };
                let of = seq.clips.iter().find(|c| c.id == p.target.clip).and_then(|c| c.fx.get(slot));
                if of.is_none_or(|f| f.tag() != "greenscreen") {
                    return false;
                }
                let row = p.target.param.as_str();
                let Some((_, most)) = WIDER.iter().find(|(r, _)| *r == row) else { return ROWS.contains(&row) };
                self.reels().flat_map(|(_, r)| r.clips()).filter(|c| c.media == seq.id).flat_map(|c| &c.overrides).any(|o| {
                    o.pub_id == p.id && (o.value.as_num().is_some_and(|v| v > *most) || o.curves.iter().any(|c| beyond(c, *most)))
                })
            })
        };
        if self.sequences.iter().any(published) {
            return true;
        }
        self.reels().any(|(_, reel)| {
            reel.clips().iter().any(|c| c.fx.iter().any(key) || curved(&c.fx, &c.fx_auto))
                || reel.tracks().iter().any(|t| t.fx.iter().any(key) || curved(&t.fx, &t.fx_auto))
                || reel.morphers().iter().any(|m| m.patch.video_fx.iter().any(key) || curved(&m.patch.video_fx, &m.patch.video_auto))
        })
    }

    /// Whether the document names a loudness target or has a program stage (loudness-norms): the file
    /// is then format 9.
    pub fn has_program_loudness(&self) -> bool {
        !self.loudness.is_default() || self.program.is_some()
    }

    /// Whether a marker carries a note (marker-notes): the file is then format 5.
    pub fn has_marker_notes(&self) -> bool {
        self.markers.iter().chain(self.sequences.iter().flat_map(|s| &s.markers)).any(|m| !m.note.is_empty())
    }

    /// Whether a marker is of a kind other than Mine (marker-kinds): the file is then format 12. An older build
    /// would read the program's markers as the person's.
    pub fn has_marker_kinds(&self) -> bool {
        self.markers.iter().chain(self.sequences.iter().flat_map(|s| &s.markers)).any(|m| !m.kind.is_mine())
    }

    /// Whether a reel has markers or named areas of its own (found-defects 986): the file is then format 10.
    pub fn has_reel_marks(&self) -> bool {
        self.sequences.iter().any(|s| !s.markers.is_empty() || !s.areas.is_empty())
    }

    /// Whether a title runs a value — a timecode, a stopwatch, a countdown (text-counter-source): the
    /// file is then format 7. An older build would read such a title as its typed text and save it so.
    pub fn has_text_sources(&self) -> bool {
        let runs = |c: &ClipEvent| {
            matches!(&c.r#gen, Some(crate::GeneratorKind::Text { source, .. }) if !source.is_static())
        };
        self.clips.iter().any(runs) || self.sequences.iter().any(|s| s.clips.iter().any(runs))
    }

    /// Whether a chain anywhere is a graph — wired inputs or a Merge (fx-graph-dag D7): the file is
    /// then format 8.
    /// Whether a slot reads a source (second-source-input): the file is then format 13.
    pub fn has_sources(&self) -> bool {
        let reel = |clips: &Events<ClipEvent>| {
            clips.iter().any(|c| c.gen_source.is_some() || c.fx_in.iter().any(|i| i.source.is_some()))
        };
        reel(&self.clips) || self.sequences.iter().any(|s| reel(&s.clips))
    }

    /// A wire from an effect's extra output, or a node's further input (fx-graph-outputs D6, D9), on any chain of the
    /// project and its reels.
    pub fn has_outputs(&self) -> bool {
        use crate::fx_graph::FxIn;
        let wired = |w: &[crate::fx_graph::SlotInputs]| {
            w.iter().any(|s| {
                // a further input (a Sum of N, D9) is the same format's content
                !s.more.is_empty()
                    || [Some(s.main), s.second, s.matte.map(|m| m.from)].into_iter().flatten().any(|x| matches!(x, FxIn::Out(..)))
            })
        };
        let reel = |clips: &Events<ClipEvent>, tracks: &[Track], morphers: &Events<MorpherEvent>| {
            clips.iter().any(|c| wired(&c.fx_in))
                || tracks.iter().any(|t| wired(&t.fx_in))
                || morphers.iter().any(|m| wired(&m.patch.video_in) || wired(&m.patch.audio_in))
        };
        reel(&self.clips, &self.tracks, &self.morphers)
            || self.sequences.iter().any(|s| reel(&s.clips, &s.tracks, &s.morphers))
    }

    pub fn has_fx_graph(&self) -> bool {
        let merge = |fx: &[FxInstance]| fx.iter().any(FxInstance::is_merge);
        let reel = |clips: &Events<ClipEvent>, tracks: &[Track], morphers: &Events<MorpherEvent>| {
            clips.iter().any(|c| !c.fx_in.is_empty() || merge(&c.fx))
                || tracks.iter().any(|t| !t.fx_in.is_empty() || merge(&t.fx))
                || morphers.iter().any(|m| {
                    !m.patch.video_in.is_empty()
                        || !m.patch.audio_in.is_empty()
                        || merge(&m.patch.video_fx)
                        || merge(&m.patch.audio_fx)
                })
        };
        reel(&self.clips, &self.tracks, &self.morphers)
            || self.sequences.iter().any(|s| reel(&s.clips, &s.tracks, &s.morphers))
    }

    pub fn has_masks(&self) -> bool {
        self.clips.iter().any(|c| !c.masks.is_empty())
            || self.tracks.iter().any(|t| !t.masks.is_empty())
            || self.sequences.iter().any(|s| {
                s.clips.iter().any(|c| !c.masks.is_empty()) || s.tracks.iter().any(|t| !t.masks.is_empty())
            })
    }

    /// Any wand seed `take` accepts, anywhere `has_masks` looks (wand-follow): a seed that follows — the effect cells' key
    /// (spec-features' A3 on 3.1); a seed switched off — the OTIO envelope's v22 (found-defects 1256).
    fn any_wand_seed(&self, take: impl Fn(&crate::mask::Seed) -> bool) -> bool {
        let masks = |ms: &[crate::Mask]| {
            ms.iter().any(|m| matches!(&m.shape, crate::MaskShape::Wand { seeds, .. } if seeds.iter().any(&take)))
        };
        let event = |c: &ClipEvent| masks(&c.masks.picture) || c.masks.slots.iter().any(|s| masks(s));
        let reel = |clips: &Events<ClipEvent>, tracks: &[Track]| clips.iter().any(event) || tracks.iter().any(|t| masks(&t.masks));
        reel(&self.clips, &self.tracks) || self.sequences.iter().any(|s| reel(&s.clips, &s.tracks))
    }

    /// A wand seed that follows somewhere in the project: a path landing can move what a picture shows.
    pub fn follows_a_wand(&self) -> bool {
        self.any_wand_seed(|s| s.follow)
    }

    /// A wand seed the person switched off somewhere in the project (wand-follow D6: written only then).
    pub fn a_wand_switched_off(&self) -> bool {
        self.any_wand_seed(|s| !s.follow)
    }

    /// A synced frame hold on any event (frame-hold-kinds D5): format 17 by content.
    pub fn has_holds(&self) -> bool {
        self.clips.iter().any(|c| !c.holds.is_empty())
            || self.sequences.iter().any(|s| s.clips.iter().any(|c| !c.holds.is_empty()))
    }

    /// Computed levels or the auto-level switch (program-loudness-levels D16): format 20 by
    /// content — any of the three new carriers present: the root's or a reel's `levels`, the
    /// switch, or the stage's person's trim (`trim_db` is written only when not 0, and the old
    /// `gain_db` name is gone, so its presence alone is format 20).
    /// A multicam composition anywhere, or a reserved choice on any piece
    /// (multicam-convenience D6): the file's content version.
    /// A tracker on any event (point-tracker D6): the samples are content an older build
    /// would drop on its next save, so the file raises by them.
    pub fn has_trackers(&self) -> bool {
        self.clips
            .iter()
            .chain(self.sequences.iter().flat_map(|s| s.clips.iter()))
            .any(|c| !c.trackers.is_empty())
    }

    pub fn has_multicam(&self) -> bool {
        self.sequences.iter().any(|s| s.multicam.is_some())
            || self
                .clips
                .iter()
                .chain(self.sequences.iter().flat_map(|s| s.clips.iter()))
                .any(|c| c.overrides.iter().any(|o| crate::multicam::is_reserved(o.pub_id)))
    }

    /// The picture precision set past the default anywhere (hdr-sources-to-sdr D8): the
    /// project's is 16-bit, or a composition carries its own of either value — an 8-bit pin
    /// inside a 16-bit project must survive the file, so any `Some` raises the format.
    pub fn has_deep(&self) -> bool {
        self.settings.precision.is_deep() || self.sequences.iter().any(|s| s.precision.is_some())
    }

    pub fn has_levels(&self) -> bool {
        // the stage TOO: its new form has no `gain_db` row, so a build of 19 or older fails to
        // PARSE the file instead of refusing it as a future one - the version is what tells it
        // (program-loudness-levels D16; the whole-branch review's must-fix 2)
        !self.levels.is_empty()
            || self.auto_level
            || self.sequences.iter().any(|s| !s.levels.is_empty())
            || self.program.is_some()
    }

    /// Roles on things, the person's own role palette, or auto-ducking on a track
    /// (auto-ducking-by-role D6): the file's content version. An older build reads an event, a
    /// track and an area without the role and a track without the rules — it would drop them
    /// all on its next save and the sections would fall silent. A range marker's role rides
    /// `has_marker_kinds` (its kind is `Section`, not the person's own).
    pub fn has_ducking(&self) -> bool {
        let clip = |c: &ClipEvent| c.role.is_some();
        let track = |t: &Track| t.role.is_some() || t.ducking.is_some();
        let reel = |clips: &Events<ClipEvent>, tracks: &[Track], areas: &[MarkedArea]| {
            clips.iter().any(clip) || tracks.iter().any(track) || areas.iter().any(|a| a.role.is_some())
        };
        !self.roles.is_empty()
            || reel(&self.clips, &self.tracks, &self.areas)
            || self.sequences.iter().any(|s| reel(&s.clips, &s.tracks, &s.areas))
    }

    /// A wand seed that does not follow the picture (wand-follow D6): format 19 by content.
    pub fn has_unfollowed_seeds(&self) -> bool {
        let unfollowed = |m: &crate::mask::Mask| matches!(&m.shape, crate::mask::MaskShape::Wand { seeds, .. } if seeds.iter().any(|s| !s.follow));
        let event = |c: &ClipEvent| c.masks.iter().any(|(_, m)| unfollowed(m));
        self.clips.iter().any(event)
            || self.tracks.iter().any(|t| t.masks.iter().any(unfollowed))
            || self.sequences.iter().any(|s| s.clips.iter().any(event) || s.tracks.iter().any(|t| t.masks.iter().any(unfollowed)))
    }

    /// A magic wand in any mask list (magic-wand-mask D6): the file needs the version that reads one.
    pub fn has_wand_masks(&self) -> bool {
        let wand = |l: &[crate::mask::Mask]| l.iter().any(|m| m.shape.is_wand());
        let event = |c: &ClipEvent| c.masks.iter().any(|(_, m)| m.shape.is_wand());
        self.clips.iter().any(event)
            || self.tracks.iter().any(|t| wand(&t.masks))
            || self.sequences.iter().any(|s| s.clips.iter().any(event) || s.tracks.iter().any(|t| wand(&t.masks)))
    }

    pub fn new(settings: ProjectSettings) -> Project {
        Project {
            format_version: FORMAT_VERSION,
            settings,
            published: Vec::new(),
            media: Vec::new(),
            clips: Events::new(),
            markers: Vec::new(),
            region: None,
            loop_enabled: false,
            tracks: vec![
                Track::new(TrackId(1), LaneKind::Video),
                Track::new(TrackId(2), LaneKind::Audio),
            ],
            legacy_video_lanes: 0,
            legacy_audio_lanes: 0,
            legacy_morph_lanes: 0,
            legacy_lane_order: Vec::new(),
            morphers: Events::new(),
            transitions: Events::new(),
            foreign: Events::new(),
            sequences: Vec::new(),
            ui: None,
            overlap_layers: true,
            trim_stretches_auto: false,
            timeline_end: None,
            legacy_camera_lanes: 0,
            cameras: Events::new(),
            areas: Vec::new(),
            loudness: LoudnessTarget::default(),
            program: None,
            levels: Vec::new(),
            auto_level: false,
            roles: Vec::new(),
        }
    }

    pub fn lanes(&self, kind: LaneKind) -> u32 {
        self.tracks.iter().filter(|t| t.kind == kind).count() as u32
    }

    pub fn track_at(&self, kind: LaneKind, lane: u32) -> Option<&Track> {
        track_index(&self.tracks, kind, lane).map(|i| &self.tracks[i])
    }

    pub fn track_at_mut(&mut self, kind: LaneKind, lane: u32) -> Option<&mut Track> {
        track_index(&self.tracks, kind, lane).map(move |i| &mut self.tracks[i])
    }

    /// ROOT track by id (working view: the contents of the current reel stand as the root).
    pub fn track(&self, id: TrackId) -> Option<&Track> {
        self.tracks.iter().find(|t| t.id == id)
    }

    pub fn track_mut(&mut self, id: TrackId) -> Option<&mut Track> {
        self.tracks.iter_mut().find(|t| t.id == id)
    }

    /// Track anywhere in the document (root or reel).
    pub fn find_track(&self, id: TrackId) -> Option<&Track> {
        self.track(id)
            .or_else(|| self.sequences.iter().find_map(|s| s.tracks.iter().find(|t| t.id == id)))
    }

    pub fn track_label(&self, kind: LaneKind, lane: u32) -> String {
        self.track_at(kind, lane)
            .map(|t| t.label(lane))
            .unwrap_or_else(|| default_lane_label(kind, lane))
    }

    /// Append kind tracks up to `n` in number (at the end of the rows).
    pub fn ensure_tracks(&mut self, kind: LaneKind, n: u32) {
        while self.lanes(kind) < n {
            let at = natural_insert_pos(&self.tracks, kind);
            self.tracks.insert(at, Track::new(TrackId(0), kind));
        }
        self.assign_track_ids();
    }

    /// First free track id in the WHOLE document.
    ///
    /// An id a sidechain key still names is NOT free (plugin-api-stage1, t995): deleting the key
    /// track keeps the key (rule 20, t772 — no edit on the user's behalf), and handing its id to the
    /// next new track would silently re-point that key at someone else's signal. The dead key
    /// stays dead — the device sounds un-keyed — until undo brings its track back.
    pub fn next_track_id(&self) -> TrackId {
        let all = || self.tracks.iter().chain(self.sequences.iter().flat_map(|s| s.tracks.iter()));
        let m = all()
            .map(|t| t.id.0)
            .chain(all().flat_map(|t| sidechain_keys(&t.fx, &t.fx_in)).map(|k| k.0))
            .max()
            .unwrap_or(0);
        TrackId(m + 1)
    }

    /// Assign an id to all tracks without one (and resolve duplicates): the root,
    /// then reels, in row order — deterministic. Idempotent.
    pub fn assign_track_ids(&mut self) {
        let mut seen = std::collections::HashSet::new();
        let mut next = self.next_track_id().0;
        let mut fix = |t: &mut Track| {
            if t.id.0 == 0 || !seen.insert(t.id) {
                t.id = TrackId(next);
                seen.insert(t.id);
                next += 1;
            }
        };
        for t in &mut self.tracks {
            fix(t);
        }
        for s in &mut self.sequences {
            for t in &mut s.tracks {
                fix(t);
            }
        }
    }

    /// Every event of the root on lane `(kind, lane)` goes to lane `to(kind, lane)`; one that stays is not
    /// written (shared-events D2: a row shift copies what it moves).
    fn move_lanes(&mut self, to: impl Fn(LaneKind, u32) -> u32) {
        self.clips.edit_if(|c| to(lane_key(c).0, c.lane) != c.lane, |c| c.lane = to(lane_key(c).0, c.lane));
        self.morphers.edit_if(|m| to(LaneKind::Morph, m.lane) != m.lane, |m| m.lane = to(LaneKind::Morph, m.lane));
        self.cameras.edit_if(|c| to(LaneKind::Camera, c.lane) != c.lane, |c| c.lane = to(LaneKind::Camera, c.lane));
        self.foreign.edit_if(|f| to(lane_key_of(f.kind), f.lane) != f.lane, |f| f.lane = to(lane_key_of(f.kind), f.lane));
    }

    /// Insert a track of kind `kind` with rank `at` (the row goes right above the former
    /// `at`; if there is no `at`, at the end); content of the kind with
    /// number ≥ at shifts by +1. Returns the id of the new track.
    pub fn insert_track(&mut self, kind: LaneKind, at: u32) -> TrackId {
        let at = at.min(self.lanes(kind));
        self.move_lanes(|k, lane| if k == kind && lane >= at { lane + 1 } else { lane });
        for a in &mut self.areas {
            for e in a.lanes.iter_mut() {
                if e.0 == kind && e.1 >= at {
                    e.1 += 1;
                }
            }
        }
        let id = self.next_track_id();
        // the row goes above the former `at`; if rank `at` is absent — at the end of the block
        // of its own kind (natural order), not at the end of the list
        let pos = track_index(&self.tracks, kind, at)
            .unwrap_or_else(|| natural_insert_pos(&self.tracks, kind));
        self.tracks.insert(pos, Track::new(id, kind));
        id
    }

    /// Delete the track of kind `kind` with rank `at` together with its content;
    /// higher numbers shift by −1.
    pub fn remove_track(&mut self, kind: LaneKind, at: u32) {
        let Some(pos) = track_index(&self.tracks, kind, at) else { return };
        let gone = self.tracks.remove(pos).id;
        // a removed sound track is nobody's sound any more (track-device-sound)
        for t in &mut self.tracks {
            if t.sound == Some(gone) {
                t.sound = None;
            }
        }
        match kind {
            LaneKind::Video | LaneKind::Audio => {
                self.clips.retain(|c| !(lane_key(c).0 == kind && c.lane == at));
                self.foreign.retain(|f| !(lane_key_of(f.kind) == kind && f.lane == at));
            }
            LaneKind::Morph => self.morphers.retain(|m| m.lane != at),
            LaneKind::Camera => self.cameras.retain(|c| c.lane != at),
        }
        self.move_lanes(|k, lane| if k == kind && lane > at { lane - 1 } else { lane });
        for a in &mut self.areas {
            a.lanes.retain(|&(k, l)| !(k == kind && l == at));
            for e in a.lanes.iter_mut() {
                if e.0 == kind && e.1 > at {
                    e.1 -= 1;
                }
            }
        }
    }

    fn legacy(&self) -> LegacyLanes {
        LegacyLanes {
            video_lanes: self.legacy_video_lanes,
            audio_lanes: self.legacy_audio_lanes,
            morph_lanes: self.legacy_morph_lanes,
            camera_lanes: self.legacy_camera_lanes,
            lane_order: self.legacy_lane_order.clone(),
        }
    }

    fn clear_legacy(&mut self) {
        self.legacy_video_lanes = 0;
        self.legacy_audio_lanes = 0;
        self.legacy_morph_lanes = 0;
        self.legacy_camera_lanes = 0;
        self.legacy_lane_order = Vec::new();
    }

    /// How many tracks of each kind the root content REQUIRES.
    fn needed(&self) -> LaneBases {
        let mut n = LaneBases::default();
        for c in &self.clips {
            let k = lane_key(c).0;
            *n.get_mut(k) = n.get(k).max(c.lane + 1);
        }
        for f in &self.foreign {
            let k = lane_key_of(f.kind);
            *n.get_mut(k) = n.get(k).max(f.lane + 1);
        }
        for m in &self.morphers {
            n.morph = n.morph.max(m.lane + 1);
        }
        for c in &self.cameras {
            n.camera = n.camera.max(c.lane + 1);
        }
        n
    }

    /// Active camera at moment t: the event whose [start, start+duration)
    /// covers t; priority — the smaller lane (like video z-order); if equal,
    /// the larger start (“the one that comes later is on top”, the Vegas rule
    /// R.28/item 177), then the larger id. The rule is deterministic — the render
    /// depends on it (test 188). None — there are no cameras; the engine takes
    /// the default “50 mm” (identity for Pan3d with defaults).
    pub fn active_camera_at(&self, t: Tick) -> Option<&CameraEvent> {
        active_camera_in(&self.cameras, t)
    }

    /// Order of rows from top to bottom, normalized to the actual track counts.
    /// The only way to know what is “lower”.
    pub fn rows(&self) -> Vec<(LaneKind, u32)> {
        rows_of_tracks(&self.tracks)
    }

    /// All occupied names of ONE space: areas and range markers.
    /// Empty marker names are legal and are not part of the space.
    pub fn taken_names(&self) -> Vec<String> {
        self.areas
            .iter()
            .map(|a| a.name.clone())
            .chain(self.markers.iter().filter(|m| !m.name.is_empty()).map(|m| m.name.clone()))
            .collect()
    }

    /// Area by name.
    pub fn area(&self, name: &str) -> Option<&MarkedArea> {
        self.areas.iter().find(|a| a.name == name)
    }

    /// Range marker by name (point markers do not define a window).
    pub fn named_range(&self, name: &str) -> Option<TickRange> {
        self.markers
            .iter()
            .find(|m| m.name == name && m.duration.0 > 0)
            .map(|m| TickRange::new(m.t, m.t + m.duration))
    }

    /// Row index in track order; None — there is no such track.
    pub fn row_of(&self, key: (LaneKind, u32)) -> Option<usize> {
        self.rows().iter().position(|&k| k == key)
    }

    /// Reorder rows — the ONLY door for permutation (R.56, item 449;
    /// R.62: rows are the vector of tracks).
    ///
    /// `order` names the rows by CURRENT numbers; object tracks are
    /// reordered into this order, and the content is renumbered so that the number inside the kind
    /// equals the rank. Duplicates and nonsense are discarded, missing ones are appended to the end.
    /// Returns the permutation of numbers.
    pub fn set_lane_order(&mut self, order: &[(LaneKind, u32)]) -> LanePerm {
        let n = LaneBases::of_root(self);
        let norm = normalize_lane_order(order, n.video, n.audio, n.morph, n.camera);
        let perm = LanePerm::from_rows(&norm, n);
        let old = std::mem::take(&mut self.tracks);
        self.tracks = norm
            .iter()
            .filter_map(|&(k, l)| track_index(&old, k, l).map(|i| old[i].clone()))
            .collect();
        if !perm.is_identity() {
            self.move_lanes(|k, lane| perm.map(k, lane));
            // a region is addressed by SEMANTIC track keys — so it travels with the renumbering,
            // otherwise “the layer on these tracks” would move onto someone else's tracks
            for a in &mut self.areas {
                perm.remap_keys(&mut a.lanes);
            }
        }
        perm
    }

    /// Tracks from the legacy fields of the ROOT and all reels (counters, `lane_order`,
    /// `ui.lane_names/lane_heights`) — on READ, one-way (R.62);
    /// then append tracks up to the content. Returns the permutation of the
    /// ROOT: the format reader needs it to reorder its own
    /// side tables (foreign OTIO tracks in kt-otio).
    pub fn canonicalize_lanes(&mut self) -> LanePerm {
        for s in &mut self.sequences {
            s.canonicalize_lanes();
        }
        let need = self.needed();
        let perm = if self.tracks.is_empty() {
            let legacy = self.legacy();
            let (names, heights) = self
                .ui
                .as_ref()
                .map(|u| (u.lane_names.clone(), u.lane_heights.clone()))
                .unwrap_or_default();
            self.tracks = tracks_from_legacy(&legacy, need, &names, &heights);
            self.clear_legacy();
            self.set_lane_order(&legacy.lane_order)
        } else {
            self.clear_legacy();
            LanePerm::identity(LaneBases::of_root(self))
        };
        if let Some(u) = &mut self.ui {
            u.lane_names = Vec::new();
            u.lane_heights = Vec::new();
            u.lane_order = Vec::new();
        }
        self.ensure_tracks(LaneKind::Video, need.video.max(1));
        self.ensure_tracks(LaneKind::Audio, need.audio.max(1));
        self.ensure_tracks(LaneKind::Morph, need.morph);
        self.ensure_tracks(LaneKind::Camera, need.camera);
        self.assign_track_ids();
        perm
    }

    /// The morpher layers that change this event, in the order they apply (bottom up, then by id) —
    /// what the effects window shows after the event's own chain (fx-graph v1c, his answer Q3). The
    /// render's own rule: a layer counts where `windows_on` gives it a window. A walk of the
    /// project: the caller keeps the answer per model revision.
    pub fn layers_over(&self, c: &ClipEvent) -> Vec<MorphId> {
        let rows = self.rows();
        let zones = ZoneIndex::new(self);
        let mut out: Vec<(std::cmp::Reverse<usize>, MorphId)> = self
            .morphers
            .iter()
            .filter(|m| !m.windows_on(c, self, &zones, &rows).is_empty())
            .map(|m| (std::cmp::Reverse(m.row_in(&rows)), m.id))
            .collect();
        out.sort();
        out.into_iter().map(|(_, id)| id).collect()
    }

    /// Clips after the morphers are applied are the ONLY exit point of clips to the
    /// engine, export and drawing (v1 effectiveClipForRender/renderClips):
    /// the engine knows nothing about morphers. The order of application is deterministic —
    /// by ascending MorphId (creation order; in v1 the order of the vector was
    /// implicit — defect D11 of the reconnaissance). Several morphers on one clip
    /// are applied cumulatively.
    pub fn effective_clips(&self) -> Events<ClipEvent> {
        // fast path: GOLDEN relies on it
        if self.morphers.is_empty() && self.sequences.is_empty() && !self.clips.iter().any(|c| !c.holds.is_empty()) {
            return self.clips.clone();
        }
        let out = self.morph_pass(self, &self.rows());
        if self.sequences.is_empty() {
            return out;
        }
        self.inline_pass(out)
    }

    /// Morpher layers of ONE reel. Moved out of `effective_clips` (R.50):
    /// one can put everything inside a nested reel, including layers, — so this pass too
    /// must be able to work on a reel, not only on the root.
    fn morph_pass(&self, reel: &dyn Reel, rows: &[(LaneKind, u32)]) -> Events<ClipEvent> {
        // Derived sources are resolved HERE — at the only door through which the reel's content
        // exits to the engine (R.61). A reel without links and formulas passes BORROWED:
        // no graph is built at all,
        // the bytes stay as before.
        let step = 90_000 / self.settings.fps.max(1) as i64;
        // the canvas the tracker channels resolve on (point-tracker D2): the LOGICAL
        // raster of the composite — the project's settings, never the preview's
        let canvas = crate::links::Canvas {
            size: (self.settings.width as f64, self.settings.height as f64),
            rule: self.settings.conform,
        };
        // the `pub<id>` resolver rides the project (property-system): the override leg lives
        // on the instance, the fallback is `instance_value_at`'s template read
        let nested = |inst: &ClipEvent, id: PubId, at: Tick| self.instance_value_at(inst, id, at);
        let resolved = crate::links::resolve_derived(reel.clips(), step, canvas, Some(&nested));
        // synced holds are cut out BEFORE the layers (frame-hold-kinds D1): a layer's window is the timeline's, and the
        // timeline is the held one
        let resolved = if resolved.iter().any(|c| !c.holds.is_empty()) {
            let mut held = Events::new();
            for cell in resolved.cells() {
                if cell.holds.is_empty() {
                    held.push_shared(cell.clone());
                } else {
                    for piece in expand_holds(cell, step) {
                        held.push(piece);
                    }
                }
            }
            std::borrow::Cow::Owned(held)
        } else {
            resolved
        };
        let ms_all = reel.morphers();
        if ms_all.is_empty() {
            return self.apply_levels(reel.levels(), resolved.into_owned());
        }
        // frame step is needed to convert the layer's keys into the target's material
        let frame_step = 90_000 / self.settings.fps.max(1) as i64;
        let mut ms: Vec<&MorpherEvent> = ms_all.iter().filter(|m| m.enabled).collect();
        // Composition order is BOTTOM TO TOP (the lowest layer first, like an
        // adjustment layer in AE); within a row, the former rule by id applies.
        ms.sort_by_key(|m| (std::cmp::Reverse(m.row_in(rows)), m.id));
        let mut out = Events::new();
        let zones = ZoneIndex::new(reel);
        for cell in resolved.cells() {
            let c: &ClipEvent = cell;
            let wins: Vec<Vec<TickRange>> =
                ms.iter().map(|m| m.windows_on(c, self, &zones, rows)).collect();
            // no layer reaches it: the same cell goes on (shared-events D4)
            if wins.iter().all(Vec::is_empty) {
                out.push_shared(cell.clone());
                continue;
            }
            let body = TickRange::new(c.start, c.start + c.duration);
            // CUT POINTS ARE NOT GIVEN BY ALL LAYERS (R.55, stage 2). Only those whose
            // contribution cannot be switched off by a strength curve cut: source substitution and
            // time warp in the patch. A layer of effects alone does not produce pieces —
            // it lies over the whole body, and the time is set by the GATES. The cut set
            // is still COMMON to all cutting layers: otherwise they would cut
            // each other’s pieces.
            let mut cuts: Vec<i64> = ms
                .iter()
                .zip(&wins)
                .filter(|(m, _)| m.cuts_target(c))
                .flat_map(|(_, ws)| ws.iter())
                .flat_map(|w| [w.start.0, w.end.0])
                .filter(|&x| x > body.start.0 && x < body.end.0)
                .collect();
            cuts.sort_unstable();
            cuts.dedup();
            let mut bounds = Vec::with_capacity(cuts.len() + 2);
            bounds.push(body.start.0);
            bounds.extend(cuts);
            bounds.push(body.end.0);
            for (idx, pair) in bounds.windows(2).enumerate() {
                let w = TickRange::new(Tick(pair[0]), Tick(pair[1]));
                // piece no. 0 keeps the id of the original — rule `Split`; if there is
                // no cutting, it is an identity copy of the clip
                // a hold's piece is already a piece: the layer's number goes into its low bits (`HOLD_SLICE`)
                let id = match (idx, slice_origin(c.id)) {
                    (0, _) => c.id,
                    (_, Some(origin)) => slice_id(origin, (c.id.0 & 0xFFFF) as u32 | idx as u32),
                    (_, None) => slice_id(c.id, idx as u32),
                };
                let mut piece = clip_slice(c, w, id);
                for (m, ws) in ms.iter().zip(&wins) {
                    if m.cuts_target(c) {
                        // a cutting layer lies over a piece WHOLE, and only if the piece is entirely
                        // inside its window (as before)
                        if ws.iter().any(|x| x.start <= w.start && w.end <= x.end) {
                            m.apply_to(&mut piece, frame_step, &[w]);
                        }
                        continue;
                    }
                    // GATES are computed PER PIECE, not from the source clip:
                    // the pieces were produced by OTHER layers, and a window computed from the start of
                    // the body would have shifted by the length of the cut-off part.
                    let gate: Vec<TickRange> =
                        ws.iter().map(|x| x.intersect(&w)).filter(|x| !x.is_empty()).collect();
                    if !gate.is_empty() {
                        m.apply_to(&mut piece, frame_step, &gate);
                    }
                }
                out.push(piece);
            }
        }
        self.apply_levels(reel.levels(), out)
    }

    /// The computed parts become heard here — the ONE door through which the reel's content exits
    /// to the engine, the meters and the export (program-loudness-levels D10): each audio event's
    /// gain gets its level's computed part, summed through `add_event_gain` and held at the
    /// event's top; a mute stays a mute — the person's floor wins, as in a nested event's sum. Only
    /// while the project's auto-level is on (D12): a project that was never switched on passes
    /// byte for byte as before. The list is the REEL's own (`Reel::levels`): a reel's events are
    /// leveled against its list, the root's against the root's. A slice carries its origin's
    /// level — the pieces are one event's parts. The held sum is never written back: the person's
    /// part is never clipped by the computed one.
    fn apply_levels(&self, levels: &[crate::loudness::Level], mut clips: Events<ClipEvent>) -> Events<ClipEvent> {
        if !self.auto_level || levels.is_empty() {
            return clips;
        }
        let mut out = Events::new();
        for cell in clips.cells() {
            let mut c: ClipEvent = (**cell).clone();
            if c.kind == ClipKind::Audio {
                let id = slice_origin(c.id).unwrap_or(c.id);
                if let Some(l) = levels.iter().find(|l| l.target == crate::loudness::LevelTarget::Clip(id))
                    && !l.off
                    && let Some(comp) = l.computed.as_ref()
                {
                    let summed = add_event_gain(c.gain_db, comp.db as f32);
                    c.gain_db = summed.clamp(crate::project::EVENT_GAIN_FLOOR_DB, crate::project::EVENT_GAIN_TOP_DB);
                }
            }
            out.push(c);
        }
        clips = out;
        clips
    }

    /// Swap the contents of the root and the contents of the reel `seq`
    /// (R.50, B1). A repeated call with the same address restores the original.
    ///
    /// This is how ENTRY INSIDE is done. The alternative — carry the “current reel”
    /// through all sixty command handlers (`p.clips`, `p.transitions`,
    /// `p.video_lanes`, …): skip one — and the edit silently goes to the root
    /// while the person is looking inside. Here not a single command knows
    /// anything about nesting, and it should not: it edits the REEL, and which reel is
    /// at hand is a question of context.
    ///
    /// The exchange keeps the UNION of the contents unchanged: all events of the document
    /// are still visible, just in other containers. Therefore checks
    /// of the kind “is this file still used by someone” remain correct during
    /// editing inside the reel.
    pub fn swap_reel(&mut self, seq: MediaId) {
        let Some(i) = self.sequences.iter().position(|s| s.id == seq) else { return };
        let s = &mut self.sequences[i];
        std::mem::swap(&mut self.clips, &mut s.clips);
        std::mem::swap(&mut self.transitions, &mut s.transitions);
        std::mem::swap(&mut self.morphers, &mut s.morphers);
        std::mem::swap(&mut self.cameras, &mut s.cameras);
        std::mem::swap(&mut self.tracks, &mut s.tracks);
        std::mem::swap(&mut self.overlap_layers, &mut s.overlap_layers);
        // The public set is the CONTENT of the reel: its targets are its clips, and
        // they now move to the root's place. If we did not swap it too, the publication
        // would point at clips that are no longer in this reel, and `reconcile_published`
        // would wipe it at the first command.
        std::mem::swap(&mut self.published, &mut s.published);
        std::mem::swap(&mut self.levels, &mut s.levels);
        // what belongs to a timeline and not to the project: its markers and named areas, and the root's editing
        // length (found-defects 986: a marker set inside showed at the project's start, the project's showed inside)
        std::mem::swap(&mut self.markers, &mut s.markers);
        std::mem::swap(&mut self.areas, &mut s.areas);
        std::mem::swap(&mut self.timeline_end, &mut s.timeline_end);
    }

    /// A document in which the REEL `seq` stands as the ROOT (R.56, item 452).
    ///
    /// It is needed by the offline count for the reel: the preview of its content is computed by the same
    /// composition code as everything else (invariant 7), and this code
    /// needs a project with the reel in place of the root. The trick is the same as in
    /// `reel_document`, only the reel is named explicitly rather than taken from
    /// “where the person stands”: the preview service does not take orders from a person.
    ///
    /// The reel itself is removed from the list — otherwise it would refer to itself and
    /// `validate` would see a cycle. The other reels remain: their instances may
    /// sit inside.
    pub fn reel_as_root(&self, seq: MediaId) -> Option<Project> {
        self.sequences.iter().find(|s| s.id == seq)?;
        let mut p = self.clone();
        p.swap_reel(seq);
        p.sequences.retain(|s| s.id != seq);
        // a reel is not the program (loudness-norms D3)
        p.program = None;
        Some(p)
    }

    /// The clips of ONE reel after morpher layers, WITHOUT expanding nested items
    /// (R.50, wave B). `None` — the root.
    ///
    /// This is how the engine builds the TREE of renderers: a nested item reaches it
    /// as one event and gets its own plan node — only this way does “an effect on the RESULT”
    /// become expressible. The expansion
    /// (`effective_clips`) remains the reference oracle: with it, the finished subtree
    /// is checked byte for byte (the law E).
    pub fn effective_reel(&self, seq: Option<MediaId>) -> Events<ClipEvent> {
        self.resolve_reel(seq, &[]).clips
    }

    /// The same, but UNDER THE SET OF OVERRIDES of the instance (R.59, stage 3).
    ///
    /// An empty set must take the path byte-for-byte equal to the previous one: neither a clone
    /// of the reel nor a clone of the transitions and cameras (`Cow::Borrowed`). Resting on this
    /// are GOLDEN_VIDEO/GOLDEN_AUDIO and “zero cost without use”
    /// (t673/t676).
    ///
    /// Overrides are placed **BEFORE** the morpher layers — see the module
    /// `published`: the author's address is the structure of the reel as the author sees it.
    pub fn resolve_reel(&self, seq: Option<MediaId>, overrides: &[Override]) -> ResolvedReel<'_> {
        let reel: &dyn Reel = match seq {
            None => self,
            Some(id) => match self.sequence(id) {
                Some(s) => s,
                None => {
                    return ResolvedReel {
                        clips: Events::new(),
                        transitions: std::borrow::Cow::Owned(Events::new()),
                        cameras: std::borrow::Cow::Owned(Events::new()),
                    };
                }
            },
        };
        let rows = reel.rows();
        // A multicam composition is ALWAYS live (multicam-convenience D2): even
        // an empty override set resolves to angle 0 and the composition's first
        // sound — "what plays" is one angle by definition, not the whole reel.
        let mc_live = seq.is_some() && reel.multicam().is_some();
        let live = mc_live
            || (!overrides.is_empty()
                && reel.published().iter().any(|p| overrides.iter().any(|o| o.pub_id == p.id)));
        let frame_step = 90_000 / self.settings.fps.max(1) as i64;
        if !live {
            return ResolvedReel {
                clips: self.morph_pass(reel, &rows),
                transitions: resolved_transitions(reel, frame_step),
                cameras: resolved_cameras(reel, frame_step),
            };
        }
        let Some(id) = seq else {
            // The root has no public parameters (it belongs to no instance), and it can
            // be reached here only by a caller's mistake
            debug_assert!(false, "the root reel is nobody's instance and takes no overrides");
            return ResolvedReel {
                clips: self.morph_pass(reel, &rows),
                transitions: std::borrow::Cow::Borrowed(reel.transitions()),
                cameras: std::borrow::Cow::Borrowed(reel.cameras()),
            };
        };
        let mut s = self.sequence(id).expect("checked above").clone();
        let mut published = s.published.clone();
        if let Some(mc) = s.multicam.as_ref() {
            // The two reserved handles ride FIRST (D2): the structure pass runs
            // before the author's values, in the same one body.
            let first = s.clips.iter().map(|c| c.id).next();
            published.splice(0..0, mc.handles(first));
        }
        let canvas = crate::links::Canvas {
            size: (self.settings.width as f64, self.settings.height as f64),
            rule: self.settings.conform,
        };
        let nested = |inst: &ClipEvent, id: PubId, at: Tick| self.instance_value_at(inst, id, at);
        crate::published::apply_overrides(
            &published,
            overrides,
            &mut s.clips,
            &mut s.transitions,
            &mut s.cameras,
            frame_step,
            &|m| self.default_gen_for(m),
            canvas,
            Some(&nested),
            s.multicam.as_ref(),
            &s.tracks,
        );
        let clips = self.morph_pass(&s, &rows);
        let transitions = std::borrow::Cow::Owned(resolved_transitions(&s, frame_step).into_owned());
        let cameras = std::borrow::Cow::Owned(resolved_cameras(&s, frame_step).into_owned());
        ResolvedReel { clips, transitions, cameras }
    }

    /// The LIVE value of the publication target — that very “template value”
    /// which we do NOT STORE (R.59, stage 3).
    ///
    /// `seq` — the reel inside which the address lives. `None` — the root (it has no
    /// publications, but reading the address is legal: this is how the publication
    /// window asks the target before the handle is set up).
    pub fn addr_value(&self, seq: Option<MediaId>, addr: &ParamAddr) -> Option<ParamValue> {
        let reel: &dyn Reel = match seq {
            None => self,
            Some(id) => self.sequence(id)?,
        };
        let name = addr.param.as_str();
        match &addr.owner {
            ParamOwner::Transition { id } => {
                reel.transitions().iter().find(|t| t.id == *id)?.kind.get_value(name)
            }
            ParamOwner::Camera { id } => {
                reel.cameras().iter().find(|c| c.id == *id)?.cam.get_value(name)
            }
            // A reserved handle's "template value" is the composition's own
            // default (multicam-convenience D2): angle 0, the first sound.
            ParamOwner::Angle { what } => {
                let mc = reel.multicam()?;
                Some(match what {
                    crate::multicam::AngleWhat::Picture => crate::multicam::picture_value(0),
                    crate::multicam::AngleWhat::Sound => {
                        crate::multicam::sound_value(crate::multicam::default_sound(mc, reel.tracks()))
                    }
                })
            }
            owner => {
                let c = reel.clips().iter().find(|c| c.id == addr.clip)?;
                match owner {
                    ParamOwner::FxSlot { slot } => c.fx.get(*slot)?.get_value(name),
                    ParamOwner::Generator => c.r#gen.as_ref()?.get_value(name),
                    ParamOwner::ClipAttr => crate::published::clip_attr_value(c, name),
                    // template within a template: the value of an inner instance is
                    // its override, and if there is none — the template value of ITS reel,
                    // by the same code one level down
                    ParamOwner::Nested { pub_id } => self.instance_value(c, *pub_id),
                    // an audio event has no geometry node at all: the address
                    // “does not exist”, and validation will say so in words
                    ParamOwner::Geometry => {
                        (c.kind == ClipKind::Video).then(|| c.geometry.get_value(name))?
                    }
                    ParamOwner::Mask { slot, mask } => c
                        .masks
                        .list(*slot)
                        .iter()
                        .find(|m| m.id == *mask)?
                        .get(name)
                        .map(ParamValue::Num),
                    // a reserved multicam handle is answered by the outer arm
                    // (its "target" is the whole composition, not one event;
                    // the form reads the composition's angles live, D2)
                    ParamOwner::Angle { .. } => None,
                    // a tracker's channel is computed content (the samples): no handle
                    // writes into it, so it has no live value here (point-tracker D8)
                    ParamOwner::Tracker { .. } => None,
                    ParamOwner::Transition { .. } | ParamOwner::Camera { .. } => None,
                }
            }
        }
    }

    /// Type of the target live — validation catches “the target changed kind” by it.
    pub fn addr_type(&self, seq: Option<MediaId>, addr: &ParamAddr) -> Option<ParamType> {
        let reel: &dyn Reel = match seq {
            None => self,
            Some(id) => self.sequence(id)?,
        };
        let name = addr.param.as_str();
        match &addr.owner {
            ParamOwner::Transition { id } => {
                reel.transitions().iter().find(|t| t.id == *id)?.kind.value_type(name)
            }
            ParamOwner::Camera { id } => {
                reel.cameras().iter().find(|c| c.id == *id)?.cam.value_type(name)
            }
            // The reserved handles are Choice rows; the variant list is not
            // stored (the same rule as every Choice) — the instance form reads
            // the composition's angles live.
            ParamOwner::Angle { .. } => {
                Some(ParamType::Choice { variants: std::borrow::Cow::Borrowed(&[]) })
            }
            owner => {
                let c = reel.clips().iter().find(|c| c.id == addr.clip)?;
                match owner {
                    ParamOwner::FxSlot { slot } => c.fx.get(*slot)?.value_type(name),
                    ParamOwner::Generator => c.r#gen.as_ref()?.value_type(name),
                    ParamOwner::ClipAttr => crate::published::clip_attr_type(name),
                    ParamOwner::Nested { pub_id } => {
                        let inner = self.sequence(c.media)?;
                        inner.published.iter().find(|p| p.id == *pub_id).map(|p| p.ty.clone())
                    }
                    ParamOwner::Geometry => {
                        (c.kind == ClipKind::Video).then(|| c.geometry.value_type(name))?
                    }
                    ParamOwner::Mask { slot, mask } => {
                        let m = c.masks.list(*slot).iter().find(|m| m.id == *mask)?;
                        m.get(name).map(|_| ParamType::Num)
                    }
                    // a reserved multicam handle is answered by the outer arm
                    // (its "target" is the whole composition, not one event;
                    // the form reads the composition's angles live, D2)
                    ParamOwner::Angle { .. } => None,
                    // a tracker's channels are numbers (point-tracker D2); nothing
                    // publishes INTO one, so no live type beyond the answer above
                    ParamOwner::Tracker { .. } => None,
                    ParamOwner::Transition { .. } | ParamOwner::Camera { .. } => None,
                }
            }
        }
    }

    /// The PASSPORT of the property at the address — a mirror of `addr_type` (R.60).
    ///
    /// The limits, step and default of the public handle are taken FROM HERE, not from
    /// zero: “the min/max values are always filled in as 0 by default” —
    /// an empty narrowing was drawn as zero, although the target's passport knows its own limits.
    /// The `match` on the owner is exhaustive — a new owner will not
    /// build until a branch is added here.
    pub fn addr_spec(&self, seq: Option<MediaId>, addr: &ParamAddr) -> Option<ParamSpec> {
        let reel: &dyn Reel = match seq {
            None => self,
            Some(id) => self.sequence(id)?,
        };
        let name = addr.param.as_str();
        match &addr.owner {
            ParamOwner::Transition { id } => {
                reel.transitions().iter().find(|t| t.id == *id)?.kind.value_spec(name)
            }
            ParamOwner::Camera { id } => {
                reel.cameras().iter().find(|c| c.id == *id)?.cam.value_spec(name)
            }
            owner => {
                let c = reel.clips().iter().find(|c| c.id == addr.clip)?;
                match owner {
                    ParamOwner::FxSlot { slot } => c.fx.get(*slot)?.value_spec(name),
                    ParamOwner::Generator => c.r#gen.as_ref()?.value_spec(name),
                    ParamOwner::ClipAttr => crate::published::clip_attr_spec(name),
                    ParamOwner::Nested { pub_id } => {
                        // Outward goes the passport of the TARGET of the inner handle,
                        // NARROWED by its own limits: the consumer of the external
                        // reel may not get more than
                        // the author of the inner one allowed.
                        let inner = self.sequence(c.media)?;
                        let p = inner.published.iter().find(|p| p.id == *pub_id)?;
                        let mut s = self.addr_spec(Some(c.media), &p.target)?;
                        if let Some(lo) = p.range.min {
                            s.min = s.min.max(lo);
                        }
                        if let Some(hi) = p.range.max {
                            s.max = s.max.min(hi);
                        }
                        s.default = s.default.clamp(s.min, s.max);
                        Some(s)
                    }
                    ParamOwner::Geometry => {
                        (c.kind == ClipKind::Video).then(|| c.geometry.value_spec(name))?
                    }
                    ParamOwner::Mask { slot, mask } => {
                        let m = c.masks.list(*slot).iter().find(|m| m.id == *mask)?;
                        m.specs().into_iter().find(|s| s.name == name)
                    }
                    // a reserved multicam handle is answered by the outer arm
                    // (its "target" is the whole composition, not one event;
                    // the form reads the composition's angles live, D2)
                    ParamOwner::Angle { .. } => None,
                    // a tracker's channel has no passport to publish against: the
                    // samples are computed content, no handle narrows them (point-tracker D8)
                    ParamOwner::Tracker { .. } => None,
                    ParamOwner::Transition { .. } | ParamOwner::Camera { .. } => None,
                }
            }
        }
    }

    /// The TEMPLATE value of the declared handle: read from the target live.
    pub fn published_value(&self, seq: MediaId, id: PubId) -> Option<ParamValue> {
        let p = self.sequence(seq)?.published.iter().find(|p| p.id == id)?;
        self.addr_value(Some(seq), &p.target)
    }

    /// The EFFECTIVE value of the handle at the instance: the override, and if there is
    /// none — the template value. Exactly this is shown by the composition parameters window
    /// and exactly this goes into the picture.
    pub fn instance_value(&self, inst: &ClipEvent, id: PubId) -> Option<ParamValue> {
        if let Some(o) = inst.overrides.iter().find(|o| o.pub_id == id) {
            return Some(o.value.clone());
        }
        self.published_value(inst.media, id)
    }

    /// The same, at a MOMENT of the reel (the instance's material position): an override's
    /// curve is sampled there, a static override and the template's live value stand as they
    /// are. This is what a `pub<id>` link reads through the resolver (`links::NestedOf`,
    /// property-system t5105) — BOTH legs, so a handle resolves WITH and WITHOUT an
    /// override; the fallback is the common case.
    pub fn instance_value_at(&self, inst: &ClipEvent, id: PubId, at_reel: Tick) -> Option<ParamValue> {
        let p = self.sequence(inst.media)?.published.iter().find(|p| p.id == id)?;
        if let Some(o) = inst.overrides.iter().find(|o| o.pub_id == id) {
            if let Some(cur) = o.curves.iter().find(|c| c.param == p.target.param)
                && !cur.keys.is_empty()
            {
                return Some(ParamValue::Num(curve_value(&cur.keys, at_reel)));
            }
            return Some(o.value.clone());
        }
        self.published_value(inst.media, id)
    }

    /// Expansion of nested items (R.50, item 383).
    ///
    /// A nested item with an EMPTY chain is semantically IDENTICAL to its expanded
    /// content: the settings are inherited, and no intermediate raster arises.
    /// So the picture and sound come out here without a single edit of the plan,
    /// workers, cache or GPU — and the inline itself becomes the REFERENCE ORACLE
    /// for the real subtree (law E, tests t434-t436).
    ///
    /// What it does NOT do, and does not pretend to do: a chain, warp and
    /// reverse on the instance itself would apply to each piece separately,
    /// not to the assembled picture — that is a different result, so the commands simply do NOT
    /// allow them on a nested item (rule 16). The level and gain
    /// are multiplied: on non-overlapping content this is the same thing, and
    /// overlap is already the business of the real subtree.
    fn inline_pass(&self, clips: Events<ClipEvent>) -> Events<ClipEvent> {
        // Free piece numbers: the morpher pass may already have cut the instance itself,
        // and new pieces must take numbers ABOVE its numbers —
        // otherwise two different pieces would get one address.
        let mut next: std::collections::HashMap<ClipId, u32> = std::collections::HashMap::new();
        for c in &clips {
            if let Some(o) = slice_origin(c.id) {
                let idx = (c.id.0 & ((1 << SLICE_IDX_BITS) - 1)) as u32;
                let e = next.entry(o).or_insert(0);
                *e = (*e).max(idx + 1);
            }
        }
        let mut out = Events::new();
        for c in &clips {
            self.inline_one(c, 0, &mut next, &mut out);
        }
        out
    }

    fn inline_one(
        &self,
        inst: &ClipEvent,
        depth: usize,
        next: &mut std::collections::HashMap<ClipId, u32>,
        out: &mut Events<ClipEvent>,
    ) {
        let Some(seq) = self.sequence(inst.media) else {
            out.push(inst.clone());
            return;
        };
        // REVERSE AND SPEED ARE NOT EXPANDED (R.55, stage 4). Expansion is
        // the reference oracle of law E, and what `kt-cli probe` prints, and it is
        // legal exactly where the nested item is IDENTICAL to its content.
        // Mirror and resampler are applied to the ASSEMBLED material: expanding them
        // by pieces we would compute something else — the same argument as for
        // law G for the level (t438). Such a nested item remains an event.
        if inst.reversed || crate::clip_warps_time(inst) {
            out.push(inst.clone());
            return;
        }
        if depth >= MAX_NEST_DEPTH {
            return; // validate would not let such a thing through; here — a safety net
        }
        // instance window in content coordinates
        let win = TickRange::new(inst.source_in, inst.source_in + inst.duration);
        // INSTANCE OVERRIDES (R.59, stage 3) apply here too.
        // Expansion is the reference oracle of law E and what `kt-cli
        // probe` prints: if it showed the TEMPLATE, the oracle would check the subtree against the wrong
        // thing, and probe would answer the complaint “here is another title” with someone else's
        // text.
        let inner = self.resolve_reel(Some(seq.id), &inst.overrides).clips;
        // Piece addresses are computed from the REAL instance clip: this way
        // `same_clip` leads the piece back to the event the person clicked,
        // and `slice_id` does not overflow onto its own tag.
        let base = slice_origin(inst.id).unwrap_or(inst.id);
        for child in &inner {
            let body = TickRange::new(child.start, child.start + child.duration);
            let cut = body.intersect(&win);
            if cut.is_empty() || cut.len() < crate::MIN_CLIP_DURATION {
                continue;
            }
            let n = next.entry(base).or_insert(0);
            let id = slice_id(base, *n);
            *n += 1;
            let mut piece = clip_slice(child, cut, id);
            piece.start = inst.start + (cut.start - win.start);
            // The content track is placed UNDER the instance track — exactly
            // as `expand_instance` places it: the two paths must give one
            // picture, otherwise “collapse, then expand” would stop being
            // an identity.
            piece.lane = inst.lane + child.lane;
            piece.opacity *= inst.opacity;
            piece.gain_db = add_event_gain(piece.gain_db, inst.gain_db);
            piece.link_group = inst.link_group;
            self.inline_one(&piece, depth + 1, next, out);
        }
    }

    /// Moving generator parameters from the MEDIA PATH to the EVENT (R.59,
    /// stage 2) — the ONLY place of migration.
    ///
    /// Files of R.52..R.58 kept values as a string `gen:text:t=…`, that is, they shared
    /// them between all places of use. Here the path
    /// is shortened to the KIND, and the values are handed out to events — each its own
    /// copy, exactly the one that was. The former animation mode of a title
    /// (`am=`/`ams=`) turns into curves by the same code as the preset in the
    /// window (`text_anim_curves`): if they diverged, an old project would move
    /// differently from the same button pressed by hand.
    ///
    /// An event that already has values is not touched: this is a file of the
    /// new format, and its path is already short.
    pub fn migrate_gen_to_events(&mut self) {
        use crate::genmedia::{
            gen_kind_path, parse_gen_path_full, text_anim_curves, text_anim_values,
        };
        let mut per_media: std::collections::HashMap<MediaId, crate::GeneratorKind> =
            std::collections::HashMap::new();
        let mut legacy: std::collections::HashMap<MediaId, Vec<ParamCurve>> =
            std::collections::HashMap::new();
        for m in &mut self.media {
            let Some((mut kind, anim)) = parse_gen_path_full(&m.path) else { continue };
            if let Some(a) = anim {
                // “a block no wider than the frame”: only the layout knows the exact
                // span, and it is not here — and this is exactly the case where
                // approximating is more honest than dragging kt-text into the model.
                legacy.insert(m.id, text_anim_curves(a.anim, a.secs, 2.0));
                text_anim_values(&mut kind, a.anim);
            }
            m.path = gen_kind_path(&kind);
            per_media.insert(m.id, kind);
        }
        if per_media.is_empty() {
            return;
        }
        let fill = |clips: &mut Events<ClipEvent>| {
            clips.edit_if(|c| c.r#gen.is_none() && per_media.contains_key(&c.media), |c| {
                let Some(k) = per_media.get(&c.media) else { return };
                c.r#gen = Some(k.clone());
                if c.gen_auto.is_empty()
                    && let Some(curves) = legacy.get(&c.media)
                {
                    c.gen_auto = curves.clone();
                }
            });
        };
        fill(&mut self.clips);
        for s in &mut self.sequences {
            fill(&mut s.clips);
        }
    }

    /// Zones of a clip inside which the morpher layer boundary cannot be placed
    /// (finding 1 of R.35): the transition windows and the overlaps of neighbours on the track. A cut
    /// there would break NOT the target but the surroundings — for video the composition order is
    /// `(Reverse(lane), start)`, and a piece with a larger start would pop out above its
    /// neighbour; for audio, `overlap_weight` computes the ramp from the geometry of the clips.
    /// Normalization after loading: the number of tracks is pulled up to the
    /// actual lane of the clips (files written before the fields appeared).
    pub fn normalize(&mut self) -> LanePerm {
        // IMPORTANT: stable sort and dedup by time — with two markers on
        // one tick with different names an unstable sort would give a non-deterministic
        // order and break the byte stability of the project (test 12).
        self.markers.sort_by_key(|m| m.t);
        self.markers.dedup_by_key(|m| m.t);
        // generator parameters moved to the event (R.59, stage 2):
        // fixed on READ, because files of R.52..R.58 kept them in the media
        // path.
        self.migrate_gen_to_events();
        // a device's halves are slots of a morpher patch (fx-graph D2): fixed on READ, because files
        // before it held one half and the render derived the other
        for m in self.morphers.edit_all().chain(self.sequences.iter_mut().flat_map(|q| q.morphers.edit_all())) {
            m.patch.materialize_pairs();
            crate::fx_graph::canonical(&mut m.patch.video_in, m.patch.video_fx.len());
            crate::fx_graph::canonical(&mut m.patch.audio_in, m.patch.audio_fx.len());
        }
        // a chain's wiring is canonical (fx-graph-dag D1): a line is the empty list, so a file that
        // wrote a line's entries by hand reads, hashes and writes as the line
        for clips in std::iter::once(&mut self.clips).chain(self.sequences.iter_mut().map(|q| &mut q.clips)) {
            clips.edit_if(|c| !c.fx_in.is_empty(), |c| crate::fx_graph::canonical(&mut c.fx_in, c.fx.len()));
        }
        for t in self.tracks.iter_mut().chain(self.sequences.iter_mut().flat_map(|q| q.tracks.iter_mut())) {
            crate::fx_graph::canonical(&mut t.fx_in, t.fx.len());
        }
        // a source of a Geometry curve was neither checked nor resolved until found-defects 838, so a file
        // can hold one that leads nowhere: the curve plays its keys, as it did
        let reels = std::iter::once(&mut self.clips).chain(self.sequences.iter_mut().map(|q| &mut q.clips));
        for clips in reels {
            let lost = |c: &ClipEvent, cur: &ParamCurve| {
                check_curve_source(c.id, cur).is_err()
                    || cur.source.link_path().and_then(crate::links::LinkPath::parse).and_then(|p| p.clip).is_some_and(|id| !clips.iter().any(|x| same_clip(x.id, id)))
            };
            let dead: Vec<(usize, Vec<bool>)> = clips
                .iter()
                .enumerate()
                .filter(|(_, c)| !c.geometry_auto.is_empty())
                .map(|(i, c)| (i, c.geometry_auto.iter().map(|cur| lost(c, cur)).collect()))
                .collect();
            for (i, dead) in dead {
                let mut at = dead.into_iter();
                clips[i].geometry_auto.retain_mut(|cur| {
                    if !at.next().unwrap_or(false) {
                        return true;
                    }
                    cur.source = CurveSource::Keys;
                    !cur.keys.is_empty()
                });
            }
        }
        // track number = row rank (R.56, item 449): fixed on READ, because
        // old files (and foreign imports) know only numbers. The permutation is handed
        // outward — the format reader needs it for its own side maps
        // (foreign tracks in kt-otio).
        self.canonicalize_lanes()
    }

    /// Full check of the invariants. Load errors are EXPLICIT — no silent discarding
    /// of broken clips (defect p of the old format).
    pub fn validate(&self) -> Result<(), ProjectError> {
        if self.format_version != FORMAT_VERSION {
            return Err(ProjectError::UnsupportedVersion(self.format_version));
        }
        if self.settings.fps == 0 || kt_time::TICK_HZ % self.settings.fps as i64 != 0 {
            return Err(ProjectError::BadFps);
        }
        for (_, r) in self.reels() {
            let slots = r.clips().iter().flat_map(|c| c.fx.iter());
            let slots = slots.chain(r.tracks().iter().flat_map(|t| t.fx.iter()));
            let slots = slots.chain(r.morphers().iter().flat_map(|m| m.patch.video_fx.iter().chain(&m.patch.audio_fx)));
            if let Some(f) = slots.into_iter().find(|f| f.is_internal()) {
                return Err(ProjectError::InternalKind(f.tag().to_string()));
            }
        }
        if !self.loudness.valid() || self.program.is_some_and(|g| !g.valid()) {
            return Err(ProjectError::BadLoudness);
        }
        for c in self.reels().flat_map(|(_, r)| r.clips().iter()) {
            if c.geometry_pos > c.fx.len() {
                return Err(ProjectError::BadGeometryPos(c.id));
            }
        }
        for (_, r) in self.reels() {
            for t in r.tracks() {
                if t.sound.is_some() && !sound_link_ok(r.tracks(), t.id, t.sound) {
                    return Err(ProjectError::BadTrackSound(t.id));
                }
            }
        }
        for s in &self.sequences {
            if !s.settings_ok() {
                return Err(ProjectError::BadSequenceSettings(s.id));
            }
        }
        // The compositions of angles (multicam-convenience D1): the angles'
        // tracks, and the one-multicam-level rule for chains of nests.
        self.validate_multicam()?;
        let mut media_ids = std::collections::HashSet::new();
        for m in &self.media {
            // the high bit of the address is given to nested reels (R.50): the engine
            // puts `SourceId(NEST_TAG | seq)` into the cache key, and a file with such an
            // id would silently share the cache with a sequence.
            if m.id.0 >= NEST_TAG {
                return Err(ProjectError::MediaIdTooLarge(m.id));
            }
            if !media_ids.insert(m.id) {
                return Err(ProjectError::DuplicateMediaId(m.id));
            }
        }
        // Area: the name is an ADDRESS, so it must be non-empty and unique in ONE space
        // together with the range markers (otherwise “area Finale” and “marker Finale” in one picker
        // would be a trap).
        let mut names = std::collections::HashSet::new();
        for a in &self.areas {
            if a.name.trim().is_empty() {
                return Err(ProjectError::AreaUnnamed);
            }
            if a.duration.0 <= 0 {
                return Err(ProjectError::AreaEmpty(a.name.clone()));
            }
            if !names.insert(a.name.clone()) {
                return Err(ProjectError::DuplicateName(a.name.clone()));
            }
        }
        for m in &self.markers {
            if !m.name.is_empty() && m.duration.0 > 0 && !names.insert(m.name.clone()) {
                return Err(ProjectError::DuplicateName(m.name.clone()));
            }
        }
        if let Some(r) = &self.region
            && r.end <= r.start
        {
            return Err(ProjectError::BadRegion);
        }
        // Tree of reels. Fast path on the first line: a flat project —
        // the vast majority — pays one `is_empty` check, and a live drag
        // (`apply_coalesced` calls validate on every frame of the gesture)
        // does not get more expensive by a single beat.
        let sources = if self.sequences.is_empty() {
            media_ids.clone()
        } else {
            self.validate_tree(&media_ids)?;
            media_ids.iter().copied().chain(self.sequences.iter().map(|s| s.id)).collect()
        };
        // The content of each reel — by one code path. `ClipId` is unique across the WHOLE
        // document, not within a reel: `Retained.clips`/`.transitions`
        // (kt-otio) are global maps by id, and coinciding ids from different reels
        // would SILENTLY exchange material, start timecode and effects.
        let mut clip_ids = std::collections::HashSet::new();
        for (seq, reel) in self.reels() {
            // TRACK EXISTS (R.62): the event's number is its rank among the tracks of
            // its kind, and an event on a non-existent track has no row on the screen —
            // “it can be created, it cannot be controlled”.
            // Reading appends tracks (`normalize`); validation rejects.
            let n = LaneBases::of_tracks(reel.tracks());
            for c in reel.clips() {
                let k = lane_key(c).0;
                if c.lane >= n.get(k) {
                    return Err(ProjectError::TrackMissing(seq, k, c.lane));
                }
            }
            for m in reel.morphers() {
                if m.lane >= n.morph {
                    return Err(ProjectError::TrackMissing(seq, LaneKind::Morph, m.lane));
                }
            }
            for c in reel.cameras() {
                if c.lane >= n.camera {
                    return Err(ProjectError::TrackMissing(seq, LaneKind::Camera, c.lane));
                }
            }
            if n.video == 0 || n.audio == 0 {
                return Err(ProjectError::TrackMissing(
                    seq,
                    if n.video == 0 { LaneKind::Video } else { LaneKind::Audio },
                    0,
                ));
            }
            // curves on a track — the next change (the time domain of the
            // timeline): they cannot be accepted silently in the material domain
            for t in reel.tracks() {
                if t.fx_auto.iter().any(|a| !a.is_empty()) {
                    return Err(ProjectError::TrackCurvesUnsupported(t.id));
                }
                check_track_masks(t)?;
                crate::fx_graph::check_lane(&t.fx, &t.fx_in, 0, t.kind == LaneKind::Audio)
                    .map_err(|e| ProjectError::BadTrackGraph(t.id, e.slot, e.why))?;
            }
            for c in reel.clips() {
                check_clip_masks(c)?;
                check_clip_graph(c)?;
            }
            // an id on another timeline of the project: a source may not reach into another reel
            let elsewhere = |clip: Option<ClipId>, track: Option<TrackId>| {
                let mut reels: Vec<&dyn Reel> = vec![self as &dyn Reel];
                reels.extend(self.sequences.iter().map(|s| s as &dyn Reel));
                reels.into_iter().filter(|r| !std::ptr::addr_eq(*r, reel)).any(|r| {
                    clip.is_some_and(|id| r.clips().iter().any(|c| c.id == id))
                        || track.is_some_and(|id| r.tracks().iter().any(|t| t.id == id))
                })
            };
            crate::sources::check_reel(reel, &|m| self.sequence(m).is_some(), &elsewhere).map_err(|e| match e {
                crate::sources::SourceError::Bad { clip, slot, why } => ProjectError::BadSource(clip, slot, why),
                crate::sources::SourceError::Cycle { path } => ProjectError::SourceCycle(path),
            })?;
            for m in reel.morphers() {
                for (fx, fx_in, sound) in [(&m.patch.video_fx, &m.patch.video_in, false), (&m.patch.audio_fx, &m.patch.audio_in, true)] {
                    crate::fx_graph::check_lane(fx, fx_in, 0, sound).map_err(|e| ProjectError::BadPatchGraph(m.id, e.slot, e.why))?;
                }
            }
            self.validate_reel(reel, seq, &sources, &media_ids, &mut clip_ids)?;
            // Links of ONE reel (R.61): the address is resolvable, does not cross the reel boundary,
            // there are no cycles. The check is per reel, not per project —
            // precisely because the address space is closed by the reel.
            let nested = |inst: &ClipEvent, id: PubId, at: Tick| self.instance_value_at(inst, id, at);
            crate::links::check_links(reel, Some(&nested)).map_err(ProjectError::BadLink)?;
        }
        Ok(())
    }

    /// Reels as a DOCUMENT: addresses, names, cycles, depth.
    fn validate_tree(
        &self,
        media_ids: &std::collections::HashSet<MediaId>,
    ) -> Result<(), ProjectError> {
        let mut seq_ids = std::collections::HashSet::new();
        for s in &self.sequences {
            if s.id.0 >= NEST_TAG {
                return Err(ProjectError::MediaIdTooLarge(s.id));
            }
            if s.name.trim().is_empty() {
                return Err(ProjectError::SequenceUnnamed(s.id));
            }
            // addresses of files and reels — ONE space: `clip.media`
            // looks into both there and there.
            if !seq_ids.insert(s.id) || media_ids.contains(&s.id) {
                return Err(ProjectError::DuplicateMediaId(s.id));
            }
        }
        let idx: std::collections::HashMap<MediaId, usize> =
            self.sequences.iter().enumerate().map(|(i, s)| (s.id, i)).collect();
        let kids: Vec<Vec<usize>> = self
            .sequences
            .iter()
            .map(|s| {
                let mut v: Vec<usize> =
                    s.clips.iter().filter_map(|c| idx.get(&c.media).copied()).collect();
                v.sort_unstable();
                v.dedup();
                v
            })
            .collect();
        // Iterative DFS FROM ALL vertices, not only from the root: a pair of reels
        // A ↔ B that is not used in the edit anywhere is still a cycle — a file with
        // it would be saved and would not open. Iterative — because
        // recursion over a hostile file is a stack overflow, not an error.
        const WHITE: u8 = 0;
        const GRAY: u8 = 1;
        const BLACK: u8 = 2;
        let n = self.sequences.len();
        let mut mark = vec![WHITE; n];
        let mut depth = vec![1usize; n];
        for start in 0..n {
            if mark[start] != WHITE {
                continue;
            }
            mark[start] = GRAY;
            let mut stack: Vec<(usize, usize)> = vec![(start, 0)];
            while let Some(&(node, ci)) = stack.last() {
                if ci < kids[node].len() {
                    stack.last_mut().unwrap().1 += 1;
                    let k = kids[node][ci];
                    match mark[k] {
                        GRAY => {
                            // The error text names the NAMES, not the addresses:
                            // “Opening -> Titles -> Opening” the person
                            // unwinds themselves; “seq 7 -> seq 3” — no.
                            let from =
                                stack.iter().position(|&(v, _)| v == k).unwrap_or(stack.len() - 1);
                            let mut path: Vec<&str> = stack[from..]
                                .iter()
                                .map(|&(v, _)| self.sequences[v].name.as_str())
                                .collect();
                            path.push(self.sequences[k].name.as_str());
                            return Err(ProjectError::SequenceCycle(
                                self.sequences[k].id,
                                path.join(" -> "),
                            ));
                        }
                        WHITE => {
                            mark[k] = GRAY;
                            stack.push((k, 0));
                        }
                        _ => {}
                    }
                } else {
                    depth[node] = 1 + kids[node].iter().map(|&k| depth[k]).max().unwrap_or(0);
                    mark[node] = BLACK;
                    stack.pop();
                }
            }
        }
        // Depth is counted for EACH reel, not only for used ones:
        // a reel lying in the bin and not placed anywhere, at the first
        // placement would produce an invalid tree — one must complain where
        // it was assembled, not a week later on the drag.
        if let Some(i) = (0..n).find(|&i| depth[i] > MAX_NEST_DEPTH) {
            return Err(ProjectError::SequenceTooDeep(
                self.sequences[i].id,
                self.sequences[i].name.clone(),
            ));
        }
        Ok(())
    }

    /// Contents of ONE reel. `sources` — everything `clip.media` is allowed to look at
    /// (files and reels), `media_ids` — only files (a morpher layer
    /// takes its material from a file: a nested item under the layer is a separate decision, and
    /// it cannot be silently counted as a file).
    /// Handles of the reel declared outward (R.59, stage 3).
    ///
    /// The target type is checked LIVE, not against a stored copy: the copy is a second
    /// source of the same fact, and a “handle that does nothing” (the minus of the reconnaissance,
    /// F-TL-012) must be a load error,
    /// not a surprise for the consumer.
    fn validate_published(
        &self,
        reel: &dyn Reel,
        seq: Option<MediaId>,
    ) -> Result<(), ProjectError> {
        if reel.published().is_empty() {
            return Ok(());
        }
        let mut ids = std::collections::HashSet::new();
        for p in reel.published() {
            // The reserved handles of a multicam composition are carried BY
            // CONSTRUCTION (multicam-convenience D1) and are never declared in
            // the author's list: a hand-edited file must not shadow them.
            if crate::multicam::is_reserved(p.id) {
                return Err(ProjectError::ReservedPubId(seq, p.id));
            }
            if !ids.insert(p.id) {
                return Err(ProjectError::PublishedDuplicateId(seq, p.id));
            }
            if p.name.trim().is_empty() {
                return Err(ProjectError::PublishedUnnamed(seq, p.id));
            }
            let Some(ty) = self.addr_type(seq, &p.target) else {
                return Err(ProjectError::PublishedTargetMissing(seq, p.id));
            };
            if !ty.same_family(&p.ty) {
                return Err(ProjectError::PublishedTypeMismatch(seq, p.id));
            }
        }
        Ok(())
    }

    /// The compositions of angles (multicam-convenience D1): every angle's
    /// track exists in its reel and is of the right kind, the tracks are
    /// distinct, there is at least one angle, and a chain of nests carries at
    /// most ONE multicam level (an angle may hold a composition, not another
    /// multicam).
    fn validate_multicam(&self) -> Result<(), ProjectError> {
        for s in &self.sequences {
            let Some(mc) = s.multicam.as_ref() else { continue };
            if mc.angles.is_empty() {
                return Err(ProjectError::MulticamNoAngles(s.id));
            }
            let mut vid = std::collections::HashSet::new();
            let mut aud = std::collections::HashSet::new();
            for a in &mc.angles {
                let is_video = s
                    .tracks
                    .iter()
                    .any(|t| t.id == a.video && t.kind == LaneKind::Video);
                if !is_video {
                    return Err(ProjectError::MulticamTrackUnknown(s.id, a.video));
                }
                if !vid.insert(a.video) {
                    return Err(ProjectError::MulticamTrackDuplicate(s.id, a.video));
                }
                if let Some(id) = a.audio {
                    let is_audio = s
                        .tracks
                        .iter()
                        .any(|t| t.id == id && t.kind == LaneKind::Audio);
                    if !is_audio {
                        return Err(ProjectError::MulticamTrackUnknown(s.id, id));
                    }
                    // a `TrackId` is unique across the reel: naming it twice —
                    // as two video tracks, as two audio tracks, or as both
                    // halves of one angle — is one track doing two jobs
                    if vid.contains(&id) || !aud.insert(id) {
                        return Err(ProjectError::MulticamTrackDuplicate(s.id, id));
                    }
                }
            }
        }
        // at most one multicam level in a chain of nests: from each multicam
        // reel, no reel reachable through its instances carries one. The seen
        // set makes a (elsewhere refused) cycle terminate.
        for s in &self.sequences {
            if s.multicam.is_none() {
                continue;
            }
            let mut seen = std::collections::HashSet::new();
            seen.insert(s.id);
            let mut queue: Vec<MediaId> = s.clips.iter().map(|c| c.media).collect();
            while let Some(m) = queue.pop() {
                if !seen.insert(m) {
                    continue;
                }
                if let Some(inner) = self.sequences.iter().find(|x| x.id == m) {
                    if inner.multicam.is_some() {
                        return Err(ProjectError::MulticamNested(s.id, inner.id));
                    }
                    queue.extend(inner.clips.iter().map(|c| c.media));
                }
            }
        }
        Ok(())
    }

    /// Instance overrides: only on a nested item, and only on the PUBLISHED
    /// ones (the owner's decision).
    pub fn validate_overrides_for(&self, c: &ClipEvent) -> Result<(), ProjectError> {
        self.validate_overrides(c)
    }

    fn validate_overrides(&self, c: &ClipEvent) -> Result<(), ProjectError> {
        if c.overrides.is_empty() {
            return Ok(());
        }
        let Some(s) = self.sequence(c.media) else {
            return Err(ProjectError::OverrideOnPlainClip(c.id));
        };
        let mut seen = std::collections::HashSet::new();
        for o in &c.overrides {
            if !seen.insert(o.pub_id) {
                return Err(ProjectError::OverrideDuplicate(c.id, o.pub_id));
            }
            // The reserved handles of a multicam composition (multicam-convenience
            // D1/D2): legal only on an instance of a reel that HAS one, a Choice
            // value naming a real angle (in range) or a real audio track of the
            // composition, and no curves (a step choice). A value that names
            // nothing is REFUSED, not silently the default.
            if crate::multicam::is_reserved(o.pub_id) {
                let Some(mc) = s.multicam.as_ref() else {
                    return Err(ProjectError::OverrideDangling(c.id, o.pub_id));
                };
                if !o.curves.is_empty() {
                    return Err(ProjectError::OverrideCurveNotAllowed(c.id, o.pub_id));
                }
                let ok = match o.pub_id {
                    id if id == crate::multicam::PUB_ANGLE => crate::multicam::angle_of(&o.value)
                        .is_some_and(|n| (n as usize) < mc.angles.len()),
                    id if id == crate::multicam::PUB_SOUND => {
                        match crate::multicam::sound_of(&o.value) {
                            Some(crate::multicam::SoundSel::Fixed(n)) => {
                                (n as usize) < mc.angles.len()
                            }
                            Some(crate::multicam::SoundSel::Track(id)) => s.tracks.iter().any(
                                |t| t.id == id && t.kind == LaneKind::Audio,
                            ),
                            Some(crate::multicam::SoundSel::Follow(n)) => {
                                (n as usize) < mc.angles.len()
                            }
                            None => false,
                        }
                    }
                    _ => false,
                };
                if !ok {
                    return Err(ProjectError::OverrideBadValue(c.id, o.pub_id));
                }
                continue;
            }
            let Some(p) = s.published.iter().find(|p| p.id == o.pub_id) else {
                return Err(ProjectError::OverrideDangling(c.id, o.pub_id));
            };
            if !o.value.ty().same_family(&p.ty) {
                return Err(ProjectError::OverrideTypeMismatch(c.id, o.pub_id));
            }
            if o.curves.is_empty() {
                continue;
            }
            if !p.ty.curvable() || !crate::published::owner_takes_curves(&p.target.owner) {
                return Err(ProjectError::OverrideCurveNotAllowed(c.id, o.pub_id));
            }
            for cur in &o.curves {
                // sources and forms — the same as for a slot (R.67); a link is
                // only INSIDE the reel: law E does not let it out
                check_curve_source(c.id, cur)?;
                if let Some(path) = cur.source.link_path()
                    && let Some(lp) = crate::links::LinkPath::parse(path)
                    && let Some(target) = lp.clip
                    && !s.clips.iter().any(|x| x.id == target)
                {
                    return Err(ProjectError::CurveSourceBroken(
                        c.id,
                        format!(
                            "override link {path:?} points outside the reel: publish a \
                             composition parameter instead"
                        ),
                    ));
                }
                let sorted = cur.keys.windows(2).all(|w| w[0].t <= w[1].t);
                let finite = cur.keys.iter().all(|k| k.t.0 >= 0 && k.v.is_finite());
                if !sorted || !finite {
                    return Err(ProjectError::OverrideBadCurve(c.id, o.pub_id));
                }
            }
        }
        Ok(())
    }

    fn validate_reel(
        &self,
        reel: &dyn Reel,
        seq: Option<MediaId>,
        sources: &std::collections::HashSet<MediaId>,
        media_ids: &std::collections::HashSet<MediaId>,
        seen_clips: &mut std::collections::HashSet<ClipId>,
    ) -> Result<(), ProjectError> {
        let is_root = seq.is_none();
        self.validate_published(reel, seq)?;
        let mut clip_ids = std::collections::HashSet::new();
        for c in reel.clips() {
            if !seen_clips.insert(c.id) {
                return Err(ProjectError::DuplicateClipId(c.id));
            }
            clip_ids.insert(c.id);
            // the high range is given to the pieces of a morpher layer (R.35): a real
            // clip with such an id would collide with a synthetic one
            if c.id.0 >= MAX_REAL_CLIP_ID {
                return Err(ProjectError::ReservedClipId(c.id));
            }
            if !holds_valid(c) {
                return Err(ProjectError::BadHold(c.id));
            }
            if c.duration.0 <= 0 {
                return Err(ProjectError::NonPositiveDuration(c.id));
            }
            if c.source_in.0 < 0 {
                return Err(ProjectError::NegativeSourceIn(c.id));
            }
            if !sources.contains(&c.media) {
                return Err(ProjectError::UnknownMedia(c.id, c.media));
            }
            check_fx_auto_on(c.id, &c.fx_auto, keys_may_precede_material(&c.fx))?;
            check_clip_gen(c, self.gen_check_path(c))?;
            for cur in &c.geometry_auto {
                check_curve_source(c.id, cur)?;
            }
            self.validate_overrides(c)?;
            // CHAIN, REVERSE AND WARP on a nested item are legal (R.55, stage 4).
            // Until this round, reverse and stretch were rejected: the sub-mix
            // was read strictly in order, while both need to read differently.
            // Now the sub-mix has a producer with a pre-roll, and reverse with
            // warp act on the SAMPLES of the assembled mix — exactly the same way
            // as on the samples of a file.
        }
        let mut morph_ids = std::collections::HashSet::new();
        for m in reel.morphers() {
            if !morph_ids.insert(m.id) {
                return Err(ProjectError::DuplicateMorphId(m.id));
            }
            // the target is a clip of THIS reel: a reference across the boundary would return
            // `None` from `joint()`, and the layer would silently stop working
            for t in m.targets.clip_ids() {
                if !clip_ids.contains(t) {
                    return Err(ProjectError::MorphUnknownTarget(m.id, *t));
                }
            }
            for mid in m.media_refs() {
                if !media_ids.contains(&mid) {
                    return Err(ProjectError::MorphUnknownMedia(m.id, mid));
                }
            }
            // Areas and markers — navigation ACROSS THE PROJECT; they live in the root and
            // their time is the root's time. A layer inside a reel that referred to them
            // would cover the wrong place, and there would be no way to tell.
            if !is_root
                && matches!(m.targets, MorphTargets::Areas { .. } | MorphTargets::Marks { .. })
            {
                return Err(ProjectError::MorphRefInsideSequence(m.id));
            }
        }
        // Cameras (R.29): duplicate ids, duration, fov, keyframes sorted
        // in [0,1]. Overlaps of camera events on one track are LEGAL
        // (active_camera_at resolves them) — they are not
        // connected to ClipOverlap.
        let mut cam_ids = std::collections::HashSet::new();
        for c in reel.cameras() {
            if !cam_ids.insert(c.id) {
                return Err(ProjectError::DuplicateCameraId(c.id));
            }
            if c.duration.0 <= 0 {
                return Err(ProjectError::CameraBadDuration(c.id));
            }
            let fovs =
                std::iter::once(c.cam.fov_deg).chain(c.keyframes.iter().map(|k| k.cam.fov_deg));
            for fov in fovs {
                if !(fov > 0.0 && fov < 180.0) {
                    return Err(ProjectError::CameraBadFov(c.id));
                }
            }
            for w in c.keyframes.windows(2) {
                if w[1].t < w[0].t {
                    return Err(ProjectError::CameraBadKeyframes(c.id));
                }
            }
            // camera curves — the same rules as for effect curves
            for cur in &c.auto {
                let sorted = cur.keys.windows(2).all(|w| w[0].t <= w[1].t);
                let ok = cur.keys.iter().all(|k| k.t.0 >= 0 && k.v.is_finite());
                let known = c.cam.param_spec(&cur.param).is_some();
                if !sorted || !ok || !known {
                    return Err(ProjectError::CameraBadKeyframes(c.id));
                }
            }
            if c.keyframes.iter().any(|k| !(0.0..=1.0).contains(&k.t)) {
                return Err(ProjectError::CameraBadKeyframes(c.id));
            }
        }
        let mut tr_ids = std::collections::HashSet::new();
        // the ends by id: a scan per transition made validation quadratic (builder-cost-guard)
        let indexed = Indexed::new(reel);
        for t in reel.transitions() {
            if !tr_ids.insert(t.id) {
                return Err(ProjectError::DuplicateTransitionId(t.id));
            }
            check_transition_full(&indexed, t, None)?;
        }
        let mut foreign_keys = std::collections::HashSet::new();
        for f in reel.foreign() {
            if !foreign_keys.insert(f.key) {
                return Err(ProjectError::DuplicateForeignKey(f.key));
            }
        }
        // Clips of one (kind, lane) do not overlap — invariant R.24, but
        // ONLY with overlap-stacking switched off (R.28): with it on, overlaps
        // are legal and sound as a crossfade, as in v1. Foreign placeholders
        // always take up space: their raw data is written back to OTIO, where a track
        // is a strict sequence, and there is nothing to overlay on them.
        enum SpanId {
            Clip(ClipId),
            Foreign(u64),
        }
        let mut spans: Vec<(ClipKind, u32, i64, i64, SpanId)> = reel
            .clips()
            .iter()
            .map(|c| (c.kind, c.lane, c.start.0, (c.start + c.duration).0, SpanId::Clip(c.id)))
            .chain(reel.foreign().iter().map(|f| {
                (f.kind, f.lane, f.start.0, (f.start + f.duration).0, SpanId::Foreign(f.key))
            }))
            .collect();
        spans.sort_by_key(|s| (s.0 as u8, s.1, s.2, s.3));
        for w in spans.windows(2) {
            let (ka, la, _, end_a, ida) = &w[0];
            let (kb, lb, start_b, _, idb) = &w[1];
            if ka == kb && la == lb && *end_a > *start_b {
                // overlap-stacking allows overlapping of CLIPS, but not of foreign
                // placeholders
                if reel.overlaps_allowed()
                    && matches!((ida, idb), (SpanId::Clip(_), SpanId::Clip(_)))
                {
                    continue;
                }
                return Err(match (ida, idb) {
                    (SpanId::Clip(a), SpanId::Clip(b)) => ProjectError::ClipOverlap(*a, *b),
                    (SpanId::Clip(c), SpanId::Foreign(f))
                    | (SpanId::Foreign(f), SpanId::Clip(c)) => ProjectError::ForeignOverlap(*c, *f),
                    (SpanId::Foreign(f), SpanId::Foreign(_)) => {
                        ProjectError::DuplicateForeignKey(*f)
                    }
                });
            }
        }
        Ok(())
    }

    /// The FILE a media id names: `None` for a reel (it has no `MediaRef`) or an unknown id. For questions about files
    /// (a path, a still's origin, a relink, the bin); a question from an EVENT asks `source`, which also answers a
    /// reel (t426b: a reel looked up here reads as a missing file, silently).
    pub fn file(&self, id: MediaId) -> Option<&MediaRef> {
        self.media.iter().find(|m| m.id == id)
    }

    /// `file`, to edit.
    pub fn file_mut(&mut self, id: MediaId) -> Option<&mut MediaRef> {
        self.media.iter_mut().find(|m| m.id == id)
    }

    /// What `clip.media` looks at — a file or a nested reel.
    pub fn source(&self, id: MediaId) -> Option<Source<'_>> {
        if let Some(m) = self.media.iter().find(|m| m.id == id) {
            return Some(Source::File(m));
        }
        self.sequences.iter().find(|s| s.id == id).map(Source::Seq)
    }

    pub fn sequence(&self, id: MediaId) -> Option<&Sequence> {
        // a pass that asks per event holds the reels' index (`with_sequence_index`, row 157)
        if let Some(at) = SEQ_INDEX.with(|v| {
            v.borrow().iter().rev().find(|(p, _)| *p == self as *const Project as usize).map(|(_, m)| m.get(&id).copied())
        }) {
            kt_time::cost::add(kt_time::cost::Cost::ReelPass, 1);
            return at.map(|i| &self.sequences[i]);
        }
        let at = self.sequences.iter().position(|s| s.id == id);
        kt_time::cost::add(
            kt_time::cost::Cost::ReelPass,
            at.map_or(self.sequences.len(), |i| i + 1) as u64,
        );
        at.map(|i| &self.sequences[i])
    }

    pub fn sequence_mut(&mut self, id: MediaId) -> Option<&mut Sequence> {
        self.sequences.iter_mut().find(|s| s.id == id)
    }

    pub fn is_nest(&self, c: &ClipEvent) -> bool {
        self.sequences.iter().any(|s| s.id == c.media)
    }

    /// A clip on a generator (`gen:` media, R.52): the source computes the frame
    /// itself. Strictly by the PARSEABLE path: an unparseable `gen:` from a future
    /// build is a stub for a missing file — the generator window is not
    /// offered for it.
    pub fn is_gen(&self, c: &ClipEvent) -> bool {
        self.is_gen_media(c.media)
    }

    pub fn is_gen_media(&self, id: MediaId) -> bool {
        self.gen_media_path(id).is_some()
    }

    /// Generator kind path by media address. `None` — this is not a generator
    /// (a file, a reel, a broken `gen:` from a future build). The single door:
    /// validation, the commands and source assembly all ask it.
    pub fn gen_media_path(&self, id: MediaId) -> Option<&str> {
        let m = self.media.iter().find(|m| m.id == id)?;
        crate::genmedia::parse_gen_path(&m.path).map(|_| m.path.as_str())
    }

    /// The media address an event's generator values are checked against (`check_clip_gen`): the
    /// generator media's path — or, for an event that carries a kind this build LACKS (D13), the
    /// media's path when it names that same kind, so a file from a build with more plugins opens
    /// (t1050). A path CHANGED to an unknown kind still clears the values (t518).
    pub fn gen_check_path(&self, c: &ClipEvent) -> Option<&str> {
        if let Some(crate::GeneratorKind::Missing(k)) = &c.r#gen {
            let m = self.media.iter().find(|m| m.id == c.media)?;
            if crate::genmedia::is_missing_gen_path(&m.path)
                && crate::genmedia::gen_kind_path(&crate::GeneratorKind::Missing(k.clone())).eq_ignore_ascii_case(&m.path)
            {
                return Some(m.path.as_str());
            }
        }
        self.gen_media_path(c.media)
    }

    /// The DEFAULT generator kind for a media address: the commands that create an event
    /// on a generator (`AddClip`,
    /// `SetClipMedia`) fill it in with this. The values come from the path, so an old full
    /// path migrates by itself — and this is the ONLY place where such filling
    /// happens.
    pub fn default_gen_for(&self, id: MediaId) -> Option<crate::GeneratorKind> {
        let m = self.media.iter().find(|m| m.id == id)?;
        crate::genmedia::parse_gen_path(&m.path)
    }

    /// How many places in the TREE refer to this reel.
    ///
    /// It closes what the reconnaissance called the common trouble of Premiere, FCP and
    /// VEGAS: “on a timeline clip you cannot SEE how many more places will change
    /// together with it”. It is counted by recomputation; there is no separate bookkeeping.
    pub fn sequence_uses(&self, id: MediaId) -> usize {
        let count = |cs: &Events<ClipEvent>| cs.iter().filter(|c| c.media == id).count();
        count(&self.clips) + self.sequences.iter().map(|s| count(&s.clips)).sum::<usize>()
    }

    /// The largest occupied addresses ACROSS THE WHOLE DOCUMENT (R.50).
    ///
    /// A count “by the root” is a hole: events inside reels are invisible to it, and a
    /// fresh address issued from the root would COLLIDE with an address inside a reel.
    /// A batch is then rejected as a whole, and the gesture (insert, cut) simply does
    /// NOT happen, SILENTLY. The exchange of contents on entering inside does not change
    /// this union, so one can count on any kind of project.
    pub fn max_clip_id(&self) -> u64 {
        self.clips
            .iter()
            .chain(self.sequences.iter().flat_map(|s| s.clips.iter()))
            .map(|c| c.id.0)
            .max()
            .unwrap_or(0)
    }

    pub fn max_group_id(&self) -> u64 {
        self.clips
            .iter()
            .chain(self.sequences.iter().flat_map(|s| s.clips.iter()))
            .filter_map(|c| c.link_group.map(|g| g.0))
            .max()
            .unwrap_or(0)
    }

    pub fn max_transition_id(&self) -> u64 {
        self.transitions
            .iter()
            .chain(self.sequences.iter().flat_map(|s| s.transitions.iter()))
            .map(|t| t.id.0)
            .max()
            .unwrap_or(0)
    }

    pub fn max_morph_id(&self) -> u64 {
        self.morphers
            .iter()
            .chain(self.sequences.iter().flat_map(|s| s.morphers.iter()))
            .map(|m| m.id.0)
            .max()
            .unwrap_or(0)
    }

    /// The largest occupied camera address ACROSS THE WHOLE DOCUMENT (R.55, stage 3).
    /// A count “by the root” is the same hole as the other four had (item 394):
    /// cameras inside reels are invisible to it.
    pub fn max_camera_id(&self) -> u64 {
        self.cameras
            .iter()
            .chain(self.sequences.iter().flat_map(|s| s.cameras.iter()))
            .map(|c| c.id.0)
            .max()
            .unwrap_or(0)
    }

    /// Every plugin slot of the document that `pick` names, with the place it sits on: an event's chain
    /// and its generator, a transition, a morpher layer's two chains, a track's chain. Each pair once, in
    /// document order.
    fn plugin_places<T: PartialEq>(&self, pick: impl Fn(PluginAt<'_>) -> Option<T>) -> Vec<(T, PluginPlace)> {
        let mut out: Vec<(T, PluginPlace)> = Vec::new();
        let mut add = |at: PluginAt<'_>, place: PluginPlace| {
            if let Some(t) = pick(at)
                && !out.iter().any(|(have, of)| *have == t && *of == place)
            {
                out.push((t, place));
            }
        };
        for (_, reel) in self.reels() {
            for c in reel.clips() {
                c.fx.iter().for_each(|f| add(PluginAt::of_fx(f), PluginPlace::Event(c.id)));
                match &c.r#gen {
                    Some(crate::GeneratorKind::Plugin(p)) => add(PluginAt::Slot(p), PluginPlace::Event(c.id)),
                    Some(crate::GeneratorKind::Missing(m)) => add(PluginAt::Missing(m), PluginPlace::Event(c.id)),
                    _ => {}
                }
            }
            for t in reel.transitions() {
                match &t.kind {
                    TransitionKind::Plugin(p) => add(PluginAt::Slot(p), PluginPlace::Transition(t.id)),
                    TransitionKind::Missing(m) => add(PluginAt::Missing(m), PluginPlace::Transition(t.id)),
                    TransitionKind::Crossfade => {}
                }
            }
            for m in reel.morphers() {
                let chains = m.patch.video_fx.iter().chain(&m.patch.audio_fx);
                chains.for_each(|f| add(PluginAt::of_fx(f), PluginPlace::Layer(m.id)));
            }
            for (t, (kind, lane)) in reel.tracks().iter().zip(rows_of_tracks(reel.tracks())) {
                t.fx.iter().for_each(|f| add(PluginAt::of_fx(f), PluginPlace::Track(kind, lane)));
            }
        }
        out
    }

    /// The effects, transitions and generators whose plugin this build lacks (plugin-api-stage1, D3): (the
    /// id the file names, the place it sits on). The program says them once per project; the engine passes
    /// them through.
    pub fn missing_plugins(&self) -> Vec<(String, PluginPlace)> {
        self.plugin_places(|at| match at {
            PluginAt::Missing(m) => Some(m.id().to_string()),
            _ => None,
        })
    }

    /// The plugins that carry a setting this build does not read (found-defects 49): (the family, the id,
    /// the place). It is kept and written back; it does not play.
    pub fn newer_settings(&self) -> Vec<((kt_plugin_api::Family, String), PluginPlace)> {
        self.plugin_places(|at| match at {
            PluginAt::Slot(p) if p.keeps_newer() => Some((p.family, p.id.clone())),
            _ => None,
        })
    }

    /// All reels of the document: the root first, then nested ones.
    fn reels(&self) -> impl Iterator<Item = (Option<MediaId>, &dyn Reel)> {
        std::iter::once((None, self as &dyn Reel))
            .chain(self.sequences.iter().map(|s| (Some(s.id), s as &dyn Reel)))
    }

    /// Parse without validate() — for the legacy import (R.24): old .ktproj files
    /// legitimately contain overlaps, which ops::upgrade_legacy converts,
    /// and only AFTER it must the project pass validate.
    pub fn from_json_unvalidated(s: &str) -> Result<Project, ProjectError> {
        // format_version is checked before full parsing, so as to give a meaningful
        // error on files of future versions.
        #[derive(Deserialize)]
        struct VersionOnly {
            format_version: u32,
        }
        let v: VersionOnly =
            serde_json::from_str(s).map_err(|e| ProjectError::Json(e.to_string()))?;
        if v.format_version != FORMAT_VERSION {
            return Err(ProjectError::UnsupportedVersion(v.format_version));
        }
        let mut p: Project =
            serde_json::from_str(s).map_err(|e| ProjectError::Json(e.to_string()))?;
        p.normalize();
        Ok(p)
    }

    pub fn from_json(s: &str) -> Result<Project, ProjectError> {
        let p = Self::from_json_unvalidated(s)?;
        p.validate()?;
        Ok(p)
    }
}

/// The wiring of an event's chain (fx-graph-dag D1): ONE check for `validate` and for `SetFxIn`.
pub fn check_clip_graph(c: &ClipEvent) -> Result<(), ProjectError> {
    crate::fx_graph::check_lane(&c.fx, &c.fx_in, c.geometry_pos, c.kind == ClipKind::Audio)
        .map_err(|e| ProjectError::BadGraph(c.id, e.slot, e.why))
}

/// The masks of an event: video only, slot lists within the chain, each list valid
/// (shape-masks). ONE check for `validate` and for `SetMasks`.
pub fn check_clip_masks(c: &ClipEvent) -> Result<(), ProjectError> {
    check_event_masks(c.id, c.kind, c.fx.len(), &c.masks)
}

pub fn check_event_masks(
    id: ClipId,
    kind: ClipKind,
    chain_len: usize,
    m: &crate::mask::EventMasks,
) -> Result<(), ProjectError> {
    if m.is_empty() {
        return Ok(());
    }
    if kind != ClipKind::Video {
        return Err(ProjectError::MasksOnAudio(id));
    }
    if m.slots.len() > chain_len {
        return Err(ProjectError::MasksPastChain(id));
    }
    crate::mask::check_masks(&m.picture).map_err(|e| ProjectError::BadMasks(id, e))?;
    for l in &m.slots {
        crate::mask::check_masks(l).map_err(|e| ProjectError::BadMasks(id, e))?;
    }
    Ok(())
}

/// The masks of a track: a video track only, valid, and STATIC — a curve on a track is the
/// next piece of work (the timeline-time domain) and is refused loudly, as on its chain.
pub fn check_track_masks(t: &Track) -> Result<(), ProjectError> {
    check_track_mask_list(t.id, t.kind, &t.masks)
}

pub fn check_track_mask_list(
    id: TrackId,
    kind: LaneKind,
    masks: &[crate::mask::Mask],
) -> Result<(), ProjectError> {
    if masks.is_empty() {
        return Ok(());
    }
    if kind != LaneKind::Video {
        return Err(ProjectError::TrackMasksOnAudio(id));
    }
    crate::mask::check_masks(masks).map_err(|e| ProjectError::BadTrackMasks(id, e))?;
    if masks.iter().any(|m| m.is_animated()) {
        return Err(ProjectError::TrackCurvesUnsupported(id));
    }
    Ok(())
}
