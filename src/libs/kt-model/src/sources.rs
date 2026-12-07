//! A slot's SOURCE input (second-source-input, the owner's G1): one address for "where from" — another event,
//! a track, a composition instance, or whatever stands at a place — instead of every kind's own relative
//! modes. The kind declares what it takes (`kt_plugin_api::SourceDecl`); the slot keeps the address
//! (`SlotInputs::source`); the engine reads it as a read of another time does.

use crate::project::{ClipEvent, ClipId, ClipKind, LaneKind, Reel, TrackId, lane_key_of};
use serde::{Deserialize, Serialize};

/// Where a source is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SourceOf {
    /// An event, followed by id (moves, ripples, the piece under the moment after a split).
    Event(ClipId),
    /// A track: its composite, or its sound.
    Track(TrackId),
    /// A composition instance on this timeline: its composite or its sound.
    Instance(ClipId),
    /// Whatever stands at a place at the moment.
    Place(Place),
}

/// A place relative to the slot's own event, or a track by its number.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Place {
    /// `n` rows above the slot's event, of its kind.
    Above(u8),
    /// `n` rows below.
    Below(u8),
    /// The track of its kind with this number.
    Number(u32),
}

/// With its own effects (as made) or its decoded material (raw).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SourceAs {
    #[default]
    Made,
    Raw,
}

/// One source address.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct SourceRef {
    pub of: SourceOf,
    #[serde(default, rename = "as", skip_serializing_if = "is_made")]
    pub as_: SourceAs,
}

fn is_made(a: &SourceAs) -> bool {
    *a == SourceAs::Made
}

impl SourceRef {
    pub fn new(of: SourceOf) -> SourceRef {
        SourceRef { of, as_: SourceAs::Made }
    }
}

/// Why a source was refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SourceWhy {
    /// The slot's kind declares no source input.
    NotDeclared,
    /// A sound into a picture input, or the reverse.
    WrongKind,
    /// The source is not on this timeline (a composition's insides are reached through its instance).
    OutsideReel,
    /// `Instance` names an event that is not a composition instance.
    NotAnInstance,
    /// A place that has no track of the slot's kind (above the top, a number past the last).
    NoSuchPlace,
    /// A composition instance as a PICTURE source: its picture is not read yet (the stream decodes file frames,
    /// a sub-composite is none), so the effect would silently run on its own (spec-features' review of 2356b501).
    /// A sound source takes an instance: the key reads its sub-mix.
    InstancePicture,
}

/// A refusal: the event, the slot, why; or a cycle through events.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SourceError {
    Bad { clip: ClipId, slot: usize, why: SourceWhy },
    /// An event whose source reads it back, directly or through a track or place that holds it.
    Cycle { path: Vec<ClipId> },
}

/// What the slot's kind takes at its source input, `None` — none declared.
fn declared(f: &crate::project::FxInstance) -> Option<kt_plugin_api::SourceKind> {
    let crate::project::FxInstance::Plugin(p) = f else { return None };
    declared_by(p)
}

/// What a plugin slot's kind takes at its first source input (an effect's or a generator's).
fn declared_by(p: &crate::plugin_slot::PluginSlot) -> Option<kt_plugin_api::SourceKind> {
    let reg = crate::plugin_slot::registry();
    let plugin = reg.get(p.family, &p.id)?;
    plugin.manifest().decl.sources.first().map(|d| d.kind)
}

/// What the event's generator takes as its source (a reactive kind's "Hears").
fn gen_declared(c: &ClipEvent) -> Option<kt_plugin_api::SourceKind> {
    let Some(crate::genmedia::GeneratorKind::Plugin(p)) = &c.r#gen else { return None };
    declared_by(p)
}

fn sounds(k: ClipKind) -> bool {
    k == ClipKind::Audio
}

/// The lanes a source reads, as (kind, lane) of this reel; `None` for an event or an instance. A place is
/// counted among the tracks of the kind the input takes (`want`); above and below exist only from an event of
/// that kind (a picture's generator hearing "the row above" names no row).
///
/// `Ok(None)`: the address names no row NOW (above the top row, a number past the last, a track deleted) —
/// the source reads nothing there, as a place with nothing at the moment does; an edit that moves the event or
/// removes the row is not refused for it.
pub fn place_lanes(reel: &dyn Reel, c: &ClipEvent, src: &SourceOf, want: LaneKind) -> Result<Option<(LaneKind, u32)>, SourceWhy> {
    let kind = want;
    let rows = reel.tracks().iter().filter(|t| t.kind == kind).count() as u32;
    let own = lane_key_of(c.kind) == kind;
    let within = |l: u32| (l < rows).then_some((kind, l));
    Ok(match src {
        // above and below are counted from the event's own row: from an event of another kind they name nothing
        SourceOf::Place(Place::Above(_) | Place::Below(_)) if !own => return Err(SourceWhy::NoSuchPlace),
        SourceOf::Place(Place::Above(n)) => c.lane.checked_sub(*n as u32).and_then(within),
        SourceOf::Place(Place::Below(n)) => within(c.lane + *n as u32),
        SourceOf::Place(Place::Number(n)) => within(*n),
        SourceOf::Track(id) => {
            let Some(t) = reel.tracks().iter().position(|t| t.id == *id) else { return Ok(None) };
            let tk = reel.tracks()[t].kind;
            let lane = reel.tracks()[..t].iter().filter(|x| x.kind == tk).count() as u32;
            Some((tk, lane))
        }
        SourceOf::Event(_) | SourceOf::Instance(_) => None,
    })
}

/// The first slot of `fx` whose PICTURE source names a composition instance in `reel` (as an instance or as the
/// event it is): its picture is not read yet (`SourceWhy::InstancePicture`). Asked by the command that sets a
/// wiring, never by `validate` (an edit elsewhere is not refused for it).
pub fn instance_picture(
    reel: &dyn Reel,
    fx: &[crate::project::FxInstance],
    fx_in: &[crate::fx_graph::SlotInputs],
    is_reel: &dyn Fn(crate::project::MediaId) -> bool,
) -> Option<usize> {
    fx_in.iter().enumerate().find_map(|(slot, inp)| {
        let src = inp.source?;
        let picture = fx.get(slot).and_then(declared).is_some_and(|k| k != kt_plugin_api::SourceKind::Sound);
        let id = match src.of {
            SourceOf::Event(id) | SourceOf::Instance(id) => id,
            _ => return None,
        };
        let c = reel.clips().iter().find(|c| c.id == id)?;
        (picture && is_reel(c.media)).then_some(slot)
    })
}

/// The slot number a refusal names for an event generator's own source ("Hears").
pub const GEN_SLOT: usize = usize::MAX;

/// How far from its own time a read of a row reaches (found-defects 1163): a slot reads what stands at its row at the
/// moment it plays, and a stream kind starts its stream at most 300 frames before its event (fx-video-codec's
/// `before`), 12.5 s at 23.976 fps. Two events of the two rows further apart never read each other.
pub const ROW_READ_REACH: kt_time::Tick = kt_time::Tick(15 * kt_time::TICK_HZ);

/// Check every source of a reel: the kind declares one, the kinds match, it is on this reel, an instance is
/// one, a place exists, and no event reads itself back. `is_reel` — whether a media is a composition.
///
/// An address that names nothing NOW is not refused (a deleted event or track, a place with no row: the source
/// reads nothing there, the box says it is gone); an event or a track that lives in ANOTHER reel is
/// (`elsewhere`: whether an event id is on another timeline of the project, and a track id the same).
pub fn check_reel(
    reel: &dyn Reel,
    is_reel: &dyn Fn(crate::project::MediaId) -> bool,
    elsewhere: &dyn Fn(Option<ClipId>, Option<TrackId>) -> bool,
) -> Result<(), SourceError> {
    let clips = reel.clips();
    let by_id = |id: ClipId| clips.iter().find(|c| c.id == id);
    // the events each event reads (the edges of the cycle check)
    let mut reads: Vec<(ClipId, Vec<ClipId>)> = Vec::new();
    for c in clips.iter() {
        let mut to: Vec<ClipId> = Vec::new();
        // (the slot — `usize::MAX` for the generator's "Hears" — the source, what the kind declares)
        let mut inputs: Vec<(usize, SourceRef, Option<kt_plugin_api::SourceKind>)> = c
            .fx_in
            .iter()
            .enumerate()
            .filter_map(|(slot, inp)| inp.source.map(|s| (slot, s, c.fx.get(slot).and_then(declared))))
            .collect();
        if let Some(s) = c.gen_source {
            inputs.push((GEN_SLOT, s, gen_declared(c)));
        }
        for (slot, src, want) in inputs {
            let bad = |why| SourceError::Bad { clip: c.id, slot, why };
            let want = want.ok_or_else(|| bad(SourceWhy::NotDeclared))?;
            let takes_sound = want == kt_plugin_api::SourceKind::Sound;
            match src.of {
                SourceOf::Event(id) | SourceOf::Instance(id) => {
                    let Some(s) = by_id(id) else {
                        if elsewhere(Some(id), None) {
                            return Err(bad(SourceWhy::OutsideReel));
                        }
                        continue;
                    };
                    if matches!(src.of, SourceOf::Instance(_)) && !is_reel(s.media) {
                        return Err(bad(SourceWhy::NotAnInstance));
                    }
                    if sounds(s.kind) != takes_sound {
                        return Err(bad(SourceWhy::WrongKind));
                    }
                    // an instance as a picture source is refused by the command that sets it
                    // (`instance_picture`), not here: an edit elsewhere (a selection made a composition keeping
                    // the event's id) is not refused for it — it reads nothing, as a gone source does (D10)
                    to.push(id);
                }
                SourceOf::Track(_) | SourceOf::Place(_) => {
                    let lane_kind = if takes_sound { LaneKind::Audio } else { LaneKind::Video };
                    let Some((kind, lane)) = place_lanes(reel, c, &src.of, lane_kind).map_err(bad)? else {
                        if let SourceOf::Track(id) = src.of
                            && elsewhere(None, Some(id))
                        {
                            return Err(bad(SourceWhy::OutsideReel));
                        }
                        continue;
                    };
                    if (kind == LaneKind::Audio) != takes_sound {
                        return Err(bad(SourceWhy::WrongKind));
                    }
                    // what stands at the row around the event's own time, not every event the row ever holds (found-defects
                    // 1163: two events far apart, each reading the other's row, were refused as a cycle)
                    let (from, to_t) = (c.start - ROW_READ_REACH, c.start + c.duration + ROW_READ_REACH);
                    to.extend(
                        clips
                            .iter()
                            .filter(|o| lane_key_of(o.kind) == kind && o.lane == lane && o.start < to_t && o.start + o.duration > from)
                            .map(|o| o.id),
                    );
                }
            }
        }
        if !to.is_empty() {
            reads.push((c.id, to));
        }
    }
    // a cycle: a path from an event back to itself through what the events read
    let next = |id: ClipId| reads.iter().find(|(c, _)| *c == id).map(|(_, v)| v.as_slice()).unwrap_or(&[]);
    for (start, _) in &reads {
        let mut stack: Vec<(ClipId, Vec<ClipId>)> = vec![(*start, vec![*start])];
        let mut seen = std::collections::HashSet::new();
        while let Some((at, path)) = stack.pop() {
            for &n in next(at) {
                if n == *start {
                    let mut p = path.clone();
                    p.push(n);
                    return Err(SourceError::Cycle { path: p });
                }
                if seen.insert(n) {
                    let mut p = path.clone();
                    p.push(n);
                    stack.push((n, p));
                }
            }
        }
    }
    Ok(())
}
