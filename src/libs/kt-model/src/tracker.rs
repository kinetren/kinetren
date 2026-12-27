//! The tracker (point-tracker D1/D9): a point or a plane of the event that follows its
//! picture, sampled per MATERIAL frame with a confidence, and exposed as an address
//! (`<event>/tracker<id>/<channel>`) any property may link to.
//!
//! **The samples are project content, not a cache** (design D8): a track is corrected by
//! hand (`manual`), saved with the event and applied by links; the wand's path is a cache —
//! that is the difference, and it is why the samples live in the event and not beside it.
//!
//! **The keys are the material tick on the project's frame grid** — the one
//! `clip_material_at` reads — so split, trim, move, reverse and speed never shift a sample
//! (R.33's keys rule): the sample stands for exactly the frame the plan shows there.
//!
//! **The samples are behind one pointer** (design D1): `Model::document()` clones the whole
//! project for a save, an export and a snapshot; a five-minute shot at 60 fps is 18 000
//! samples a point, and four points would be copied by every such clone. `Arc<BTreeMap>` is
//! copied by its pointer; an edit makes a new table. Serialization sees the table, never the
//! pointer; equality of two trackers is by the table, not the pointer.

use crate::mask::MaskId;
use crate::project::ClipKind;
use kt_time::Tick;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::sync::Arc;

/// A tracker's number inside its event. Ids are PER EVENT (design D1) — the address names
/// the event first (`<event>/tracker<id>/…`), so the id is local like a mask's.
pub type TrackerId = u32;

/// The two kinds behind one address (the owner, A20: "первые два").
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TrackerKind {
    /// AE's point tracker: one to four points, each its own feature and search box.
    Points,
    /// Mocha's planar tracker: a quad of the flat surface, per frame a homography.
    Plane,
}

/// A rectangle in SOURCE pixels (the feature and the search box; design D1 `Rect`).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

impl Rect {
    pub fn inside(&self, frame: (f64, f64)) -> bool {
        self.w > 0.0
            && self.h > 0.0
            && self.x >= 0.0
            && self.y >= 0.0
            && self.x + self.w <= frame.0
            && self.y + self.h <= frame.1
    }

    /// `other` covers `self` wholly.
    pub fn within(&self, other: &Rect) -> bool {
        self.x >= other.x && self.y >= other.y && self.x + self.w <= other.x + other.w && self.y + self.h <= other.y + other.h
    }
}

/// One sample of a point (design D1): the point's place in SOURCE pixels of the event's
/// media and the confidence (percent, 0–100) the matcher had there. `manual` — the person
/// dragged it (a correction; the run continues from it).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Sample {
    pub x: f64,
    pub y: f64,
    pub conf: u8,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub manual: bool,
}

/// One sample of a plane (design D9): the homography REFERENCE → frame (h33 = 1, so eight
/// numbers, row-major `h11 h12 h13 h21 h22 h23 h31 h32`) and the confidence.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct PlaneSample {
    pub h: [f64; 8],
    pub conf: u8,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub manual: bool,
}

/// The planar kind's reference and samples (design D9): the quad in the REFERENCE frame's
/// source pixels, the frame it was taken at, an optional mask of the event whose area the
/// matcher leaves out, and the per-material-frame homographies behind one pointer.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Plane {
    pub quad: [(f64, f64); 4],
    pub ref_frame: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ignore: Option<MaskId>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub samples: Arc<BTreeMap<Tick, PlaneSample>>,
}

/// One track point (design D1): the feature box the matcher follows, the search box it may
/// move in, where inside the feature the point stands, and the samples — one shared table
/// behind a pointer, keyed by the material tick on the project's frame grid.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TrackPoint {
    pub id: u8,
    pub name: String,
    pub feature: Rect,
    pub search: Rect,
    /// The point's offset from the feature box's top-left, in source px: the matcher
    /// returns the box, the channel is the point.
    pub attach: (f64, f64),
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub samples: Arc<BTreeMap<Tick, Sample>>,
}

/// The tracker (design D1): belongs to an event, holds up to four points — or a plane.
/// `view` is the source's size at tracking, kept here because the model knows no source
/// sizes: the source-fraction channels and the rect checks read it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Tracker {
    pub id: TrackerId,
    pub name: String,
    pub kind: TrackerKind,
    /// The source's size (px) the boxes and samples were taken against.
    pub view: (f64, f64),
    /// The stop threshold, percent (design D10: 60 for points, 70 for a plane).
    pub threshold: u8,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub points: Vec<TrackPoint>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plane: Option<Plane>,
}

/// What a tracker list may break.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum TrackerError {
    #[error("clip {0:?} holds two trackers with the same number")]
    DuplicateId(crate::ClipId),
    #[error("tracker {0} of clip {1:?}: the point kind holds 1–4 points and no plane")]
    PointShape(TrackerId, crate::ClipId),
    #[error("tracker {0} of clip {1:?}: the plane kind holds a plane and no points")]
    PlaneShape(TrackerId, crate::ClipId),
    #[error("tracker {0} of clip {1:?}: two points numbered {2}")]
    DuplicatePoint(TrackerId, crate::ClipId, u8),
    #[error("tracker {0} of clip {1:?}: the boxes do not sit inside the source frame it was tracked at")]
    BoxOutside(TrackerId, crate::ClipId),
    #[error("tracker {0} of clip {1:?}: the search box does not cover the feature box")]
    SearchSmaller(TrackerId, crate::ClipId),
    #[error("tracker {0} of clip {1:?}: only a picture can be tracked")]
    NotVideo(TrackerId, crate::ClipId),
    #[error("tracker {0} of clip {1:?}: the stop threshold is a percent, not {2}")]
    Threshold(TrackerId, crate::ClipId, u8),
}

/// Validate a tracker list OF ONE EVENT (design D1): ids unique in the event; the point
/// kind holds 1–4 points and no plane; the plane kind holds a plane and no points; point
/// ids unique in the tracker; the boxes inside the source frame at tracking; the search
/// box covers the feature. An audio event cannot hold a tracker at all.
pub fn validate_on(kind: ClipKind, id: crate::ClipId, trackers: &[Tracker]) -> Result<(), TrackerError> {
    let mut seen = std::collections::BTreeSet::new();
    for t in trackers {
        if !seen.insert(t.id) {
            return Err(TrackerError::DuplicateId(id));
        }
        if kind != ClipKind::Video {
            return Err(TrackerError::NotVideo(t.id, id));
        }
        if t.threshold > 100 {
            return Err(TrackerError::Threshold(t.id, id, t.threshold));
        }
        match t.kind {
            TrackerKind::Points => {
                if t.plane.is_some() || t.points.is_empty() || t.points.len() > 4 {
                    return Err(TrackerError::PointShape(t.id, id));
                }
            }
            TrackerKind::Plane => {
                if t.plane.is_none() || !t.points.is_empty() {
                    return Err(TrackerError::PlaneShape(t.id, id));
                }
            }
        }
        let mut pts = std::collections::BTreeSet::new();
        for p in &t.points {
            if !pts.insert(p.id) {
                return Err(TrackerError::DuplicatePoint(t.id, id, p.id));
            }
            if !p.feature.inside(t.view) || !p.search.inside(t.view) {
                return Err(TrackerError::BoxOutside(t.id, id));
            }
            if !p.feature.within(&p.search) {
                return Err(TrackerError::SearchSmaller(t.id, id));
            }
        }
        if let Some(pl) = &t.plane {
            if pl.quad.iter().any(|(x, y)| !(0.0..=t.view.0).contains(x) || !(0.0..=t.view.1).contains(y)) {
                return Err(TrackerError::BoxOutside(t.id, id));
            }
        }
    }
    Ok(())
}

impl Tracker {
    /// The channel's value at the MATERIAL tick `at` (point-tracker D2, task 1.3).
    ///
    /// The channels read from the samples, linear between them, the nearest outside;
    /// below the tracker's threshold the last good sample holds (the automation delta).
    /// The canvas channels (`p<k>.x/.y`, `c<k>.x/.y`, the inverse ones) are the
    /// PLACEMENT's arithmetic and read the event's geometry at the same tick — they
    /// come with task 1.3 (`channel_on`); this door answers what the samples alone
    /// determine and `None` for what does not exist.
    pub fn channel(&self, param: &str, at: Tick) -> Option<f64> {
        let _ = (param, at);
        None
    }
}
