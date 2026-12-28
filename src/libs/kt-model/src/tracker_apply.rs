//! The apply gestures (point-tracker 3.1, design D5): a tracked point or plane applied
//! to a consumer writes ORDINARY links whose expression only keeps the consumer where it
//! stands at the apply frame (`value + offset`, `value * factor`) — the links are listed
//! and removable in the curve editor like any other link. Each gesture answers a BATCH of
//! commands: the caller applies it as one undo step.
//!
//! The consumers of 3.1: another event's Geometry (`Attach event…`), an effect slot's
//! centred `_x`/`_y` pair (`Effect centre`), a Corner Pin slot's rows (`Corner pin`), and
//! the tracked event's own Geometry (`Stabilize`). The mask carry (`Mask.attached`) and
//! the wand's seed link land with 3.2.

use crate::project::{ ClipId, Project };
use crate::tracker::TrackerId;
use kt_time::Tick;

/// Why a gesture refuses (rule 16: the error says what is in the way).
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum ApplyError {
    #[error("clip {0:?} holds no tracker {1}")]
    TrackerMissing(ClipId, TrackerId),
    #[error("clip {0:?} is not a picture: nothing to track on it")]
    NotVideo(ClipId),
    #[error("tracker {1} of clip {0:?} does not answer the channel {2}")]
    ChannelMissing(ClipId, TrackerId, String),
    #[error("the slot has no centred `_x`/`_y` pair to attach to — link the rows by hand in the curve editor")]
    PairMissing,
    #[error("the pair's space is not centred on the frame (its range is not symmetric) — link the rows by hand")]
    PairNotCentred,
    #[error("the slot number is past the end of the chain")]
    SlotPastChain,
    #[error("the corner pin needs exactly four tracked points, or a plane")]
    CornerCount,
}

/// `Attach event…`: the target's Geometry `pos_x`/`pos_y` (and `rot`/`zoom` with two
/// points) linked to the tracker's channels, the expressions keeping the target where it
/// stands at `at`.
pub fn attach_event(
    _p: &Project,
    _tracker_ev: ClipId,
    _tracker_id: TrackerId,
    _target: ClipId,
    _at: Tick,
) -> Result<Vec<crate::Command>, ApplyError> {
    // the gesture's body lands with 3.1's implementation commit; the red test runs
    // against this stub and fails by run, not by compile
    Ok(Vec::new())
}

/// `Effect centre`: the slot's centred `_x`/`_y` pair linked to the tracker's point,
/// mapped into the slot's coordinate space.
pub fn attach_effect_centre(
    _p: &Project,
    _tracker_ev: ClipId,
    _tracker_id: TrackerId,
    _target: ClipId,
    _slot: usize,
    _at: Tick,
) -> Result<Vec<crate::Command>, ApplyError> {
    Ok(Vec::new())
}

/// `Corner pin`: the target's Corner Pin slot's rows linked to the tracker's corners
/// (`slot: None` — a Corner Pin slot is added first).
pub fn attach_corner_pin(
    _p: &Project,
    _tracker_ev: ClipId,
    _tracker_id: TrackerId,
    _target: ClipId,
    _slot: Option<usize>,
    _at: Tick,
) -> Result<Vec<crate::Command>, ApplyError> {
    Ok(Vec::new())
}

/// `Stabilize`: the tracked event's own Geometry rows linked to the inverse channels.
pub fn stabilize(
    _p: &Project,
    _tracker_ev: ClipId,
    _tracker_id: TrackerId,
    _at: Tick,
) -> Result<Vec<crate::Command>, ApplyError> {
    Ok(Vec::new())
}
