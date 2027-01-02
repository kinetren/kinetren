//! A multicam composition (multicam-convenience D1/D2): the angles are VIDEO
//! tracks of a reel (each with its linked audio), and an instance's angle and
//! sound are values of two RESERVED handles, resolved in the same single output
//! point as every other override — before the morpher layers.
//!
//! The owner's request (M1, `kkt-26.11.01` line 55): «A convenient multicam, i.e. one
//! where you need not suffer when switching cameras; in the code we already have everything - the same
//! morpher - swaps sources back and forth with ease. But that does not mean I ask for it to be done
//! through the morpher's UI "dumbly"…». The mechanism is NOT the morpher and NOT a second
//! field on the event (the old design's D0.1 still holds: a copy of what `Override`
//! already carries would need every reader taught twice, and forgetting one shows
//! another angle's picture) — the angle rides the override set the instance already
//! has, so copy, split, paste, save and the per-instance content key come for free.

use serde::{Deserialize, Serialize};

use crate::project::{
    ClipEvent, ClipId, ClipKind, LaneKind, ParamValue, Track, TrackId, TransitionEvent,
};
use crate::project::ParamType;
use crate::published::{Override, ParamAddr, ParamOwner, PubId, PublishedParam};
use crate::shared::Events;

/// The reserved handle of the PICTURE angle: which of the composition's angles
/// the piece shows. It stands at the TOP of the `PubId` range and is refused
/// everywhere a person could publish (D1): a multicam composition carries the
/// two handles BY CONSTRUCTION, and they are never written into
/// `Sequence.published` — the author's list stays the author's.
pub const PUB_ANGLE: PubId = PubId(u64::MAX - 1);

/// The reserved handle of the SOUND: a fixed angle's sound, a non-angle track
/// (the recorder), or the picture's angle followed.
pub const PUB_SOUND: PubId = PubId(u64::MAX);

/// Whether this handle number is one of the two reserved ones. Every
/// publication door refuses them, and the resolver treats them as structure,
/// not as values.
pub fn is_reserved(id: PubId) -> bool {
    id.0 >= PUB_ANGLE.0
}

/// The composition of angles (D1). Lives on `Sequence.multicam`; `None` is not
/// written — a project without a multicam stays byte for byte as before.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Multicam {
    pub angles: Vec<Angle>,
}

/// One angle: its video track, the linked audio track of the same reel (the
/// recorder is an audio track named by no angle), and the name — the camera
/// clip's name at creation, the angle track's name afterwards (D1: renaming
/// happens where tracks are renamed, no second surface).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Angle {
    pub video: TrackId,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub audio: Option<TrackId>,
    pub name: String,
}

/// The ANGLE handle's value: the angle's NUMBER as a choice key (D2: values
/// `Choice`; the number is the stable key here — the order of the angles is
/// their identity).
pub fn picture_value(n: u32) -> ParamValue {
    ParamValue::Choice(n.to_string())
}

/// Which sound an instance plays (D2): a fixed angle's own audio, a non-angle
/// track (the recorder), or the picture's angle followed.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SoundSel {
    /// The angle `n`'s own audio, whatever the picture shows (his Q2 answer:
    /// one sound through every cut is the default).
    Fixed(u32),
    /// The audio track `id` — by construction a track named by no angle: the
    /// recorder.
    Track(TrackId),
    /// The picture's angle. The number is the sound event's own COPY of the
    /// picture's choice, kept equal by the switch in one batch — so a resolve
    /// needs no partner (D2).
    Follow(u32),
}

/// The SOUND handle's value as a choice key.
pub fn sound_value(s: SoundSel) -> ParamValue {
    match s {
        SoundSel::Fixed(n) => ParamValue::Choice(format!("fixed:{n}")),
        SoundSel::Track(id) => ParamValue::Choice(format!("track:{}", id.0)),
        SoundSel::Follow(n) => ParamValue::Choice(format!("follow:{n}")),
    }
}

/// The angle number of an ANGLE override's value; `None` — not a number (a
/// corrupted or foreign key falls back to the default at resolve and is
/// refused at validation).
pub fn angle_of(v: &ParamValue) -> Option<u32> {
    match v {
        ParamValue::Choice(k) => k.parse().ok(),
        _ => None,
    }
}

/// The sound pick of a SOUND override's value.
pub fn sound_of(v: &ParamValue) -> Option<SoundSel> {
    let ParamValue::Choice(k) = v else { return None };
    let (kind, arg) = k.split_once(':')?;
    match kind {
        "fixed" => Some(SoundSel::Fixed(arg.parse().ok()?)),
        "track" => Some(SoundSel::Track(TrackId(arg.parse().ok()?))),
        "follow" => Some(SoundSel::Follow(arg.parse().ok()?)),
        _ => None,
    }
}

/// Which HALF of the composition a reserved handle drives (D2:
/// `ParamOwner::Angle { what: Picture | Sound }`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AngleWhat {
    Picture,
    Sound,
}

impl Multicam {
    /// The two reserved handles of the composition, in application order
    /// (structure before the author's values, D2). The list is COMPUTED, never
    /// stored: `Sequence.published` stays the author's, and the targets are
    /// never dereferenced — the `Angle` owner is answered before any clip
    /// lookup. `first` is only the address's carrier.
    pub fn handles(&self, first: Option<ClipId>) -> Vec<PublishedParam> {
        let carrier = first.unwrap_or(ClipId(0));
        let handle = |id: PubId, what: AngleWhat, param: &str| PublishedParam {
            id,
            name: String::new(),
            target: ParamAddr::new(carrier, ParamOwner::Angle { what }, param),
            ty: ParamType::Choice { variants: std::borrow::Cow::Borrowed(&[]) },
            range: crate::published::PubRange::default(),
        };
        vec![handle(PUB_ANGLE, AngleWhat::Picture, "angle"), handle(PUB_SOUND, AngleWhat::Sound, "sound")]
    }
}

/// The lane rank of a track of the reel: the address an event is found by
/// (`event.kind`, `event.lane`). A `TrackId` is the stable address of the angle
/// rows; the rank is how the events are read. A track's `LaneKind` and an
/// event's `ClipKind` name the same two rows here — a video track holds video
/// events, an audio track audio ones.
pub fn track_lane(tracks: &[Track], id: TrackId) -> Option<(ClipKind, u32)> {
    let mut rank = [0u32; 2]; // [video, audio]
    for t in tracks {
        let (i, kind) = match t.kind {
            LaneKind::Video => (0, ClipKind::Video),
            LaneKind::Audio => (1, ClipKind::Audio),
            _ => continue,
        };
        if t.id == id {
            return Some((kind, rank[i]));
        }
        rank[i] += 1;
    }
    None
}

/// The composition's first sound (D2: "No override = angle 0 and the
/// composition's first sound"): the RECORDER — an audio track named by no
/// angle — else the first angle's audio.
pub fn first_sound_track(mc: &Multicam, tracks: &[Track]) -> Option<TrackId> {
    let named: std::collections::HashSet<TrackId> =
        mc.angles.iter().filter_map(|a| a.audio).collect();
    tracks
        .iter()
        .find(|t| t.kind == LaneKind::Audio && !named.contains(&t.id))
        .map(|t| t.id)
        .or_else(|| mc.angles.first()?.audio)
}

/// The sound pick an instance plays with no SOUND override of its own.
pub fn default_sound(mc: &Multicam, tracks: &[Track]) -> SoundSel {
    match first_sound_track(mc, tracks) {
        Some(id) => SoundSel::Track(id),
        None => SoundSel::Fixed(0),
    }
}

impl Multicam {
    /// The tracks the picks DROP (multicam-convenience D6): the video rows of
    /// the other angles, and every audio row but the picked one (the
    /// recorder included, when the pick is an angle's; with no pick at all —
    /// every audio row). The OTIO door disables these rows in the written
    /// Stack — a foreign editor plays what plays here.
    pub fn dropped_tracks(&self, tracks: &[Track], pic: u32, snd: SoundSel) -> Vec<TrackId> {
        // the picture: the chosen angle's video row stays, the others drop
        let pic_angle = self.angles.get(pic as usize).or_else(|| self.angles.first());
        let mut dropped: Vec<TrackId> = self
            .angles
            .iter()
            .filter_map(|a| (pic_angle.is_none_or(|x| x.video != a.video)).then_some(a.video))
            .collect();
        // the sound: the picked row stays, every other audio row drops
        let picked = match snd {
            SoundSel::Fixed(n) => self.angles.get(n as usize).and_then(|x| x.audio),
            SoundSel::Track(id) => Some(id),
            SoundSel::Follow(n) => self.angles.get(n as usize).and_then(|x| x.audio),
        };
        for t in tracks {
            if t.kind == LaneKind::Audio && picked.is_none_or(|p| p != t.id) {
                dropped.push(t.id);
            }
        }
        dropped
    }
}

/// The PAIR's whole choice (multicam-convenience D6): the picture pick from
/// whichever piece of the pair carries ANGLE, the sound pick from whichever
/// carries SOUND — defaults (angle 0, the composition's first sound)
/// otherwise. The export door asks this for EITHER piece's Stack: a foreign
/// editor plays what the pair plays, from either half's body.
pub fn pair_picks(
    mc: &Multicam,
    tracks: &[Track],
    pieces: &[&ClipEvent],
) -> (u32, SoundSel) {
    let find = |id: PubId| {
        pieces
            .iter()
            .find_map(|c| c.overrides.iter().find(|o| o.pub_id == id))
            .map(|o| o.value.clone())
    };
    let pic = find(PUB_ANGLE).and_then(|v| angle_of(&v)).unwrap_or(0);
    let snd = find(PUB_SOUND)
        .and_then(|v| sound_of(&v))
        .unwrap_or_else(|| default_sound(mc, tracks));
    (pic, snd)
}

/// The default overrides of the reserved handles (angle 0, the composition's
/// first sound) — applied when the list carries a reserved handle and the
/// instance no override of its own.
pub fn default_override(id: PubId, mc: &Multicam, tracks: &[Track]) -> Override {
    let value = if id == PUB_ANGLE {
        picture_value(0)
    } else {
        sound_value(default_sound(mc, tracks))
    };
    Override::value(id, value)
}

/// Keep ONE lane of ONE kind (the other kind's rows pass untouched — the two
/// structure passes compose), then drop every transition whose live ends are
/// not both among the survivors (a fade's empty end is emptiness, not an
/// event — it survives with its live end).
fn keep_lanes(
    keep: (ClipKind, u32),
    clips: &mut Events<ClipEvent>,
    transitions: &mut Events<TransitionEvent>,
) {
    // the passes compose: each filters only its own kind's rows, whatever the
    // previous one kept (the sound pass must not undo the picture pass)
    clips.retain(|c| c.kind != keep.0 || c.lane == keep.1);
    let alive: std::collections::HashSet<ClipId> = clips.iter().map(|c| c.id).collect();
    transitions.retain(|t| {
        t.a.is_none_or(|id| alive.contains(&id)) && t.b.is_none_or(|id| alive.contains(&id))
    });
}

/// The STRUCTURE pass of the PICTURE pick (D2): keep angle `n`'s video track,
/// drop every other angle's video events and the transitions among what is
/// dropped. Audio is the SOUND pick's business and is not touched here.
pub fn keep_picture(
    mc: &Multicam,
    tracks: &[Track],
    n: u32,
    clips: &mut Events<ClipEvent>,
    transitions: &mut Events<TransitionEvent>,
) {
    // a number out of range falls back to the FIRST angle, never to "no
    // pick" — a resolve must not show all angles stacked (validation refuses
    // such a value before any resolve sees it)
    let a = mc.angles.get(n as usize).or_else(|| mc.angles.first());
    if let Some(a) = a
        && let Some(lane) = track_lane(tracks, a.video)
    {
        keep_lanes(lane, clips, transitions);
    }
}

/// The STRUCTURE pass of the SOUND pick (D2): keep the picked audio track — a
/// fixed angle's audio, a non-angle track (the recorder), or the picture
/// angle's audio — and drop every other angle's audio and the recorder's when
/// the pick is an angle's. A pick that names no lane drops ALL audio: an angle
/// with no linked audio has no sound, and silence is the honest answer.
pub fn keep_sound(
    mc: &Multicam,
    tracks: &[Track],
    sel: SoundSel,
    clips: &mut Events<ClipEvent>,
    transitions: &mut Events<TransitionEvent>,
) {
    let lane = match sel {
        SoundSel::Fixed(n) => {
            mc.angles.get(n as usize).and_then(|a| a.audio).and_then(|id| track_lane(tracks, id))
        }
        SoundSel::Track(id) => {
            track_lane(tracks, id).filter(|(k, _)| *k == ClipKind::Audio)
        }
        SoundSel::Follow(n) => {
            mc.angles.get(n as usize).and_then(|a| a.audio).and_then(|id| track_lane(tracks, id))
        }
    };
    if let Some(lane) = lane {
        keep_lanes(lane, clips, transitions);
    } else {
        clips.retain(|c| c.kind != ClipKind::Audio);
        let alive: std::collections::HashSet<ClipId> = clips.iter().map(|c| c.id).collect();
        transitions.retain(|t| {
            t.a.is_none_or(|id| alive.contains(&id)) && t.b.is_none_or(|id| alive.contains(&id))
        });
    }
}
