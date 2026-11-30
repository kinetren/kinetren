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
    let reg = crate::plugin_slot::registry();
    let plugin = reg.get(kt_plugin_api::Family::Fx, &p.id)?;
    plugin.manifest().decl.sources.first().map(|d| d.kind)
}

fn sounds(k: ClipKind) -> bool {
    k == ClipKind::Audio
}

/// The lanes a source reads, as (kind, lane) of this reel; `None` for an event or an instance.
fn place_lanes(reel: &dyn Reel, c: &ClipEvent, src: &SourceOf) -> Option<Result<(LaneKind, u32), SourceWhy>> {
    let kind = lane_key_of(c.kind);
    let rows = reel.tracks().iter().filter(|t| t.kind == kind).count() as u32;
    match src {
        SourceOf::Place(Place::Above(n)) => Some(c.lane.checked_sub(*n as u32).map(|l| (kind, l)).ok_or(SourceWhy::NoSuchPlace)),
        SourceOf::Place(Place::Below(n)) => {
            let l = c.lane + *n as u32;
            Some(if l < rows { Ok((kind, l)) } else { Err(SourceWhy::NoSuchPlace) })
        }
        SourceOf::Place(Place::Number(n)) => Some(if *n < rows { Ok((kind, *n)) } else { Err(SourceWhy::NoSuchPlace) }),
        SourceOf::Track(id) => {
            let t = reel.tracks().iter().position(|t| t.id == *id)?;
            let tk = reel.tracks()[t].kind;
            let lane = reel.tracks()[..t].iter().filter(|x| x.kind == tk).count() as u32;
            Some(Ok((tk, lane)))
        }
        _ => None,
    }
}

/// Check every source of a reel: the kind declares one, the kinds match, it is on this reel, an instance is
/// one, a place exists, and no event reads itself back. `is_reel` — whether a media is a composition.
pub fn check_reel(reel: &dyn Reel, is_reel: &dyn Fn(crate::project::MediaId) -> bool) -> Result<(), SourceError> {
    let clips = reel.clips();
    let by_id = |id: ClipId| clips.iter().find(|c| c.id == id);
    // the events each event reads (the edges of the cycle check)
    let mut reads: Vec<(ClipId, Vec<ClipId>)> = Vec::new();
    for c in clips.iter() {
        let mut to: Vec<ClipId> = Vec::new();
        for (slot, inp) in c.fx_in.iter().enumerate() {
            let Some(src) = inp.source else { continue };
            let bad = |why| SourceError::Bad { clip: c.id, slot, why };
            let want = c.fx.get(slot).and_then(declared).ok_or_else(|| bad(SourceWhy::NotDeclared))?;
            let takes_sound = want == kt_plugin_api::SourceKind::Sound;
            match src.of {
                SourceOf::Event(id) | SourceOf::Instance(id) => {
                    let s = by_id(id).ok_or_else(|| bad(SourceWhy::OutsideReel))?;
                    if matches!(src.of, SourceOf::Instance(_)) && !is_reel(s.media) {
                        return Err(bad(SourceWhy::NotAnInstance));
                    }
                    if sounds(s.kind) != takes_sound {
                        return Err(bad(SourceWhy::WrongKind));
                    }
                    to.push(id);
                }
                SourceOf::Track(_) | SourceOf::Place(_) => {
                    let (kind, lane) = match place_lanes(reel, c, &src.of) {
                        Some(r) => r.map_err(bad)?,
                        None => return Err(bad(SourceWhy::OutsideReel)),
                    };
                    if (kind == LaneKind::Audio) != takes_sound {
                        return Err(bad(SourceWhy::WrongKind));
                    }
                    to.extend(clips.iter().filter(|o| lane_key_of(o.kind) == kind && o.lane == lane).map(|o| o.id));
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
