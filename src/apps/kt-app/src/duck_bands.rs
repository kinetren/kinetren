//! The bands of the auto-ducking (auto-ducking-by-role 3.1/3.2): the automatic gain of each
//! ducked track as a curve, computed ONCE per content key on the analysis lane, drawn as the
//! shaded band under the event's level line. At rest nothing runs: a job is asked only when a
//! drawn track's key moved (`band_key`), and the cache answers the rest.
//!
//! STUB (the red half of section 3.1): the cache answers nothing yet.

/// The curves of the ducked tracks, keyed by (track, band_key) — see `curve_of`.
#[derive(Default)]
pub(crate) struct Bands;

impl Bands {
    pub(crate) fn new() -> Bands {
        Bands
    }

    /// The band curve of the track's ducking over the covered range, one value per
    /// `AUDIO_BURST_FRAMES` from frame 0, when the analysis has landed.
    pub(crate) fn curve_of(&self, _track: kt_model::TrackId) -> Option<std::sync::Arc<[f32]>> {
        None
    }
}
