//! A multicam composition (multicam-convenience D1/D2): the angles are VIDEO
//! tracks of a reel (each with its linked audio), and an instance's angle and
//! sound are values of two RESERVED handles, resolved in the same single output
//! point as every other override — before the morpher layers.
//!
//! The owner's request (M1, `kkt-26.11.01` line 55): «Удобный multicam, т.е. так
//! чтобы не нужно было страдать при сведении камер, у нас по коду всё есть - тот же
//! морфер - спокойно меняет сурсы туда-сюда. Но это не значит что я прошу это делать
//! через ui морфера "в тупую"…». The mechanism is NOT the morpher and NOT a second
//! field on the event (the old design's D0.1 still holds: a copy of what `Override`
//! already carries would need every reader taught twice, and forgetting one shows
//! another angle's picture) — the angle rides the override set the instance already
//! has, so copy, split, paste, save and the per-instance content key come for free.

use serde::{Deserialize, Serialize};

use crate::project::{ParamValue, TrackId};
use crate::published::PubId;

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
