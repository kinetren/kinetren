//! The offline side of auto-ducking (D5, task 2.4): the AUTOMATIC gain of a ducked track as an
//! analysable curve — the closed-form compressor's detector and gain code over the key mix,
//! times the title envelopes G(t) — and the CONTENT KEY the band's cache hangs on. The render
//! side (the same device on the track stage) lives in `audio.rs`; the two read one mapping
//! (`rows`), so the band matches what is heard.
//!
//! STUB (the red half of section 2): the curve answers unity — the render side is not wired
//! yet. The tests of `tests/ducking_sections.rs` hold the contract.

use kt_model::roles::spans_of;
use kt_model::{MarkedArea, Marker, Project, Track, TrackId};
use kt_time::TickRange;
use std::ops::Range;

/// One value per `step` frames of [range): the automatic gain as a factor (1.0 = no duck).
pub fn band_curve(
    _p: &Project,
    _seq: Option<kt_model::MediaId>,
    _track: TrackId,
    _fetcher: &mut dyn crate::fetch::AudioFetcher,
    range: Range<i64>,
    step: i64,
) -> Vec<f32> {
    vec![1.0; ((range.end.saturating_sub(range.start)) / step.max(1)).max(0) as usize]
}

/// The content key of the analysis (D5): what the band depends on — the key events, the title
/// spans, the rules. A cache hangs on this; the person's own parts (gains, faders) are not part
/// of it, by the same rule as t4540's two layers.
pub fn band_key(_p: &Project, _seq: Option<kt_model::MediaId>, _track: TrackId) -> u64 {
    0
}

/// The reel-scope spans of `role` (the engine builds from the reel's own parts; the same walk
/// as the working view's [`kt_model::roles::marked_spans`]).
#[allow(dead_code)]
pub(crate) fn reel_spans(
    p: &Project,
    seq: Option<kt_model::MediaId>,
    clips: &kt_model::shared::Events<kt_model::ClipEvent>,
    tracks: &[Track],
    role: &str,
) -> Vec<TickRange> {
    let (markers, areas): (&[Marker], &[MarkedArea]) = match seq.and_then(|id| p.sequence(id)) {
        Some(s) => (&s.markers, &s.areas),
        None => (&p.markers, &p.areas),
    };
    spans_of(clips, tracks, markers, areas, role)
}

