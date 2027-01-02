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
use crate::links::Canvas;
use crate::project::{ClipEvent, ClipKind};
use kt_time::Tick;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::sync::Arc;

/// The placement's numbers (point-tracker 2.4, design D10 — the owner's A20: the
/// defaults the most convenient and exact): the stop thresholds in percent, and the
/// feature box's clamp in px (1/24 of the view's shorter side, but never smaller than
/// 24 — one feature, not a region — and never larger than 96 — one feature, not a face).
pub const THRESHOLD_POINTS: u8 = 60;
pub const THRESHOLD_PLANE: u8 = 70;
pub const FEATURE_MIN: f64 = 24.0;
pub const FEATURE_MAX: f64 = 96.0;
/// The search box's factor over the feature (follows fast motion without a manual box).
pub const SEARCH_FACTOR: f64 = 3.0;

/// The feature box for a click: `min(view)/24` clamped, centred on the click, clamped
/// INTO the frame (the validate rule).
pub fn feature_box(view: (f64, f64), click: (f64, f64)) -> Rect {
    let side = (view.0.min(view.1) / 24.0).clamp(FEATURE_MIN, FEATURE_MAX);
    let half = side / 2.0;
    let x = (click.0 - half).clamp(0.0, (view.0 - side).max(0.0));
    let y = (click.1 - half).clamp(0.0, (view.1 - side).max(0.0));
    Rect { x, y, w: side, h: side }
}

/// The search box for a feature: [`SEARCH_FACTOR`]× the side, centred on the feature,
/// clamped into the frame.
pub fn search_box(feature: &Rect, view: (f64, f64)) -> Rect {
    let side = (feature.w.max(feature.h) * SEARCH_FACTOR).min(view.0.min(view.1));
    let cx = feature.x + feature.w / 2.0;
    let cy = feature.y + feature.h / 2.0;
    let half = side / 2.0;
    let x = (cx - half).clamp(0.0, (view.0 - side).max(0.0));
    let y = (cy - half).clamp(0.0, (view.1 - side).max(0.0));
    Rect { x, y, w: side, h: side }
}

/// A tracker's number inside its event. Ids are PER EVENT (design D1) — the address names
/// the event first (`<event>/tracker<id>/…`), so the id is local like a mask's.
pub type TrackerId = u32;

/// The two kinds behind one address (the owner, A20: "the first two").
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

/// One table of POINT samples behind its pointer (point-tracker D6): the program sees
/// the ordinary map; the FILE sees [`SampleTable::line_form`] — one string per second of
/// one point (R.70's line rule), deterministic and git-friendly. The plane's homographies
/// ride the same shape in [`PlaneTable`] with the eight components per entry.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SampleTable(pub BTreeMap<Tick, Sample>);

/// One table of PLANE samples behind its pointer (the same line form, ten numbers an entry).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PlaneTable(pub BTreeMap<Tick, PlaneSample>);

impl std::ops::Deref for SampleTable {
    type Target = BTreeMap<Tick, Sample>;
    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl std::ops::DerefMut for SampleTable {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.0
    }
}

impl std::ops::Deref for PlaneTable {
    type Target = BTreeMap<Tick, PlaneSample>;
    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl std::ops::DerefMut for PlaneTable {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.0
    }
}

impl SampleTable {
    pub fn is_empty(t: &Self) -> bool {
        t.0.is_empty()
    }
}

impl PlaneTable {
    pub fn is_empty(t: &Self) -> bool {
        t.0.is_empty()
    }
}

/// The SECOND the line form buckets by: the tick of exactly one second of material.
const SECOND: i64 = 90_000;

/// One entry of the line form, written by the shared writer the two tables use.
fn line_form<T: Copy>(
    table: &BTreeMap<Tick, T>,
    mut entry: impl FnMut(&T) -> String,
) -> String {
    // the frame step is a fact of the table, not a guess: the smallest positive gap
    // between consecutive samples (a dropped frame never shifts a neighbour)
    let step = table
        .keys()
        .zip(table.keys().skip(1))
        .map(|(a, b)| b.0 - a.0)
        .filter(|d| *d > 0)
        .min()
        .unwrap_or(1);
    let mut out = String::new();
    let mut sec: Option<i64> = None;
    let mut line_first = true;
    for (t, v) in table {
        let bucket = t.0.div_euclid(SECOND);
        if sec != Some(bucket) {
            if sec.is_some() {
                out.push('\n');
            }
            // the line's head is the FIRST tick of its second
            let head = table.keys().find(|k| k.0.div_euclid(SECOND) == bucket).map(|k| k.0).unwrap_or(t.0);
            out.push_str(&format!("{head} {step}:"));
            sec = Some(bucket);
            line_first = true;
        }
        if !line_first {
            out.push(',');
        }
        out.push_str(&format!(" {} {}", t.0 - head_of(sec.unwrap(), table), entry(v)));
        line_first = false;
    }
    out
}

fn head_of(bucket: i64, table: &BTreeMap<Tick, impl Sized>) -> i64 {
    table
        .keys()
        .find(|k| k.0.div_euclid(SECOND) == bucket)
        .map(|k| k.0)
        .unwrap_or_else(|| bucket * SECOND)
}

/// The line form (point-tracker D6, the shape of the design's sketch
/// `"2700000 3000: 0.41321 0.27710 96, …"`): one SECOND of one point is one string —
///
/// ```text
/// <first_tick> <step>: <dt> <x> <y> <conf>[m], <dt> <x> <y> <conf>[m], …
/// ```
///
/// `dt` is the sample's offset from the line's first tick, written EXPLICITLY so a gap
/// (the frames the run skipped below the threshold) never shifts a sample; the design's
/// sketch shows the first entry's `dt = 0` omitted, which is the same number. `m` marks a
/// manual correction. The coordinates keep six decimals (a thousandth of a thousandth of a
/// pixel), the plane's homography components nine — the same bytes on every run, within
/// the 0.01 px cross-machine class (determinism-relaxed).
impl SampleTable {
    pub fn line_form(&self) -> String {
        line_form(&self.0, |s| {
            format!(
                "{:.6} {:.6} {}{}",
                s.x,
                s.y,
                s.conf,
                if s.manual { "m" } else { "" }
            )
        })
    }

    pub fn parse_line_form(text: &str) -> Result<Self, String> {
        let mut out = BTreeMap::new();
        for line in text.split('\n').filter(|l| !l.trim().is_empty()) {
            let (head, rest) = line.split_once(':').ok_or_else(|| format!("no ':' in \"{line}\""))?;
            let mut head = head.split_whitespace();
            let start: i64 = head.next().ok_or("no start tick")?.parse().map_err(|e| format!("{e}"))?;
            let _step: i64 = head.next().ok_or("no frame step")?.parse().map_err(|e| format!("{e}"))?;
            for e in rest.split(',') {
                let mut it = e.split_whitespace();
                let dt: i64 = it.next().ok_or("no offset")?.parse().map_err(|e| format!("{e}"))?;
                let x: f64 = it.next().ok_or("no x")?.parse().map_err(|e| format!("{e}"))?;
                let y: f64 = it.next().ok_or("no y")?.parse().map_err(|e| format!("{e}"))?;
                let conf_raw = it.next().ok_or("no confidence")?;
                let (conf, manual) = match conf_raw.strip_suffix('m') {
                    Some(n) => (n.parse::<u8>().map_err(|e| format!("{e}"))?, true),
                    None => (conf_raw.parse::<u8>().map_err(|e| format!("{e}"))?, false),
                };
                out.insert(Tick(start + dt), Sample { x, y, conf, manual });
            }
        }
        Ok(SampleTable(out))
    }
}

impl PlaneTable {
    pub fn line_form(&self) -> String {
        line_form(&self.0, |s| {
            let mut out = String::new();
            for h in s.h {
                out.push_str(&format!(" {:.9}", h));
            }
            format!("{} {}{}", out, s.conf, if s.manual { "m" } else { "" })
        })
    }

    pub fn parse_line_form(text: &str) -> Result<Self, String> {
        let mut out = BTreeMap::new();
        for line in text.split('\n').filter(|l| !l.trim().is_empty()) {
            let (head, rest) = line.split_once(':').ok_or_else(|| format!("no ':' in \"{line}\""))?;
            let mut head = head.split_whitespace();
            let start: i64 = head.next().ok_or("no start tick")?.parse().map_err(|e| format!("{e}"))?;
            let _step: i64 = head.next().ok_or("no frame step")?.parse().map_err(|e| format!("{e}"))?;
            for e in rest.split(',') {
                let mut it = e.split_whitespace();
                let dt: i64 = it.next().ok_or("no offset")?.parse().map_err(|e| format!("{e}"))?;
                let mut h = [0.0f64; 8];
                for slot in h.iter_mut() {
                    *slot = it.next().ok_or("no homography component")?.parse().map_err(|e| format!("{e}"))?;
                }
                let conf_raw = it.next().ok_or("no confidence")?;
                let (conf, manual) = match conf_raw.strip_suffix('m') {
                    Some(n) => (n.parse::<u8>().map_err(|e| format!("{e}"))?, true),
                    None => (conf_raw.parse::<u8>().map_err(|e| format!("{e}"))?, false),
                };
                out.insert(Tick(start + dt), PlaneSample { h, conf, manual });
            }
        }
        Ok(PlaneTable(out))
    }
}

impl serde::Serialize for SampleTable {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&self.line_form())
    }
}

impl<'de> serde::Deserialize<'de> for SampleTable {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let text = String::deserialize(d)?;
        Self::parse_line_form(&text).map_err(serde::de::Error::custom)
    }
}

impl serde::Serialize for PlaneTable {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&self.line_form())
    }
}

impl<'de> serde::Deserialize<'de> for PlaneTable {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let text = String::deserialize(d)?;
        Self::parse_line_form(&text).map_err(serde::de::Error::custom)
    }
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
    #[serde(default, skip_serializing_if = "PlaneTable::is_empty")]
    pub samples: Arc<PlaneTable>,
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
    #[serde(default, skip_serializing_if = "SampleTable::is_empty")]
    pub samples: Arc<SampleTable>,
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
        if let Some(pl) = &t.plane
            && pl.quad.iter().any(|(x, y)| !(0.0..=t.view.0).contains(x) || !(0.0..=t.view.1).contains(y))
        {
            return Err(TrackerError::BoxOutside(t.id, id));
        }
    }
    Ok(())
}

impl Tracker {
    /// The one-click point placement's defaults (point-tracker 2.4, design D10): the
    /// feature box is 1/24 of the view's shorter side clamped to [`FEATURE_MIN`]–
    /// [`FEATURE_MAX`] px and CENTRED on the click (clamped into the frame —
    /// `validate_on` demands the boxes inside); the search box is three times the
    /// feature, centred on it (the run moves it by the predicted velocity); the stop
    /// threshold [`THRESHOLD_POINTS`].
    pub fn default_point(view: (f64, f64), click: (f64, f64)) -> Tracker {
        let feature = feature_box(view, click);
        let search = search_box(&feature, view);
        let point = TrackPoint {
            id: 1,
            name: "Point 1".into(),
            feature,
            search,
            attach: (feature.w / 2.0, feature.h / 2.0),
            samples: Arc::new(SampleTable::default()),
        };
        Tracker {
            id: 1,
            name: "Tracker 1".into(),
            kind: TrackerKind::Points,
            view,
            threshold: THRESHOLD_POINTS,
            points: vec![point],
            plane: None,
        }
    }

    /// The plane placement's defaults (design D10): the drag rectangle's corners become
    /// the reference quad (TL, TR, BR, BL) and the stop threshold
    /// [`THRESHOLD_PLANE`] — a plane's ZNCC over an area is higher for the same quality.
    pub fn default_plane(rect: Rect, view: (f64, f64)) -> Tracker {
        let quad = [(rect.x, rect.y), (rect.x + rect.w, rect.y), (rect.x + rect.w, rect.y + rect.h), (rect.x, rect.y + rect.h)];
        Tracker {
            id: 1,
            name: "Plane 1".into(),
            kind: TrackerKind::Plane,
            view,
            threshold: THRESHOLD_PLANE,
            points: Vec::new(),
            plane: Some(Plane { quad, ref_frame: 0, ignore: None, samples: Arc::new(PlaneTable::default()) }),
        }
    }

    /// The channel NAMES this tracker answers (the property picker's list,
    /// `Project::link_sources`; the same names `channel_on` takes).
    pub fn channels(&self) -> Vec<String> {
        let mut out = Vec::new();
        match self.kind {
            TrackerKind::Points => {
                for p in &self.points {
                    out.push(format!("p{}.x", p.id));
                    out.push(format!("p{}.y", p.id));
                    out.push(format!("p{}.sx", p.id));
                    out.push(format!("p{}.sy", p.id));
                    out.push(format!("p{}.conf", p.id));
                }
                if self.points.len() >= 2 {
                    out.push("rot".into());
                    out.push("scale".into());
                }
                // four points pin: Corner Pin's rows (D2) — the quad through the points
                if self.points.len() == 4 {
                    for k in 1..=4 {
                        out.push(format!("c{k}.x"));
                        out.push(format!("c{k}.y"));
                    }
                }
                if !self.points.is_empty() {
                    out.push("inv.x".into());
                    out.push("inv.y".into());
                }
                if self.points.len() >= 2 {
                    out.push("inv.rot".into());
                    out.push("inv.zoom".into());
                }
            }
            TrackerKind::Plane => {
                for k in 1..=4 {
                    out.push(format!("c{k}.x"));
                    out.push(format!("c{k}.y"));
                }
                out.push("x".into());
                out.push("y".into());
                out.push("angle".into());
                out.push("scale".into());
                for i in 0..8 {
                    out.push(format!("h{i}"));
                }
                out.push("conf".into());
                out.push("inv.x".into());
                out.push("inv.y".into());
                out.push("inv.rot".into());
                out.push("inv.zoom".into());
            }
        }
        out
    }

    /// The channel's value at the MATERIAL tick `at` (point-tracker D2).
    ///
    /// The source-fraction and confidence channels read from the samples alone; the
    /// canvas ones (`p<k>.x/.y`, `c<k>.x/.y`, `inv.*`) are the PLACEMENT's arithmetic —
    /// the event's own geometry at the same tick applied, one arithmetic
    /// (`kt_model::placement`), resolved here because links resolve in kt-model (D2).
    /// `None` — no such channel or no samples.
    ///
    /// Between samples linear, the nearest outside; below the tracker's threshold the
    /// last good sample holds (the automation delta) — ONE selection rule for every
    /// channel of the tracker.
    pub fn channel_on(&self, c: &ClipEvent, param: &str, at: Tick, canvas: Canvas) -> Option<f64> {
        match self.kind {
            TrackerKind::Points => self.point_channel(c, param, at, canvas),
            TrackerKind::Plane => self.plane_channel(c, param, at, canvas),
        }
    }

    fn point_channel(&self, c: &ClipEvent, param: &str, at: Tick, canvas: Canvas) -> Option<f64> {
        // a per-point channel?
        if let Some(rest) = param.strip_prefix('p')
            && let Some((k, name)) = rest.split_once('.')
            && let Ok(k) = k.parse::<u8>()
        {
            let p = self.points.iter().find(|p| p.id == k)?;
            let s = sample_at(&p.samples, self.threshold, at)?;
            return match name {
                "sx" => Some(s.x / self.view.0.max(1.0)),
                "sy" => Some(s.y / self.view.1.max(1.0)),
                "conf" => Some(s.conf as f64),
                "x" | "y" => {
                    let (cx, cy) = self.place(c, canvas, s.x, s.y, at)?;
                    let (w, h) = canvas.size;
                    Some(if name == "x" { (cx - w / 2.0) / w.max(1.0) } else { (cy - h / 2.0) / h.max(1.0) })
                }
                _ => None,
            };
        }
        // four points pin: c<k>.x/.y — the point's canvas position as 0..1 of the frame
        // (Corner Pin's rows; D2)
        if let Some(rest) = param.strip_prefix('c')
            && let Some((k, axis)) = rest.split_once('.')
            && let Ok(k) = k.parse::<usize>()
            && (1..=4).contains(&k)
            && (axis == "x" || axis == "y")
            && self.points.len() == 4
        {
            let p = &self.points[k - 1];
            let s = sample_at(&p.samples, self.threshold, at)?;
            let (cx, cy) = self.place(c, canvas, s.x, s.y, at)?;
            let (w, hh) = canvas.size;
            return Some(if axis == "x" { cx / w.max(1.0) } else { cy / hh.max(1.0) });
        }
        // rot/scale and their inverses are the SEGMENT p1→p2 against the earliest sample
        // (the reference frame: where the run started)
        match param {
            "rot" | "scale" | "inv.rot" | "inv.zoom" => {
                if self.points.len() < 2 {
                    return None;
                }
                let sa = sample_at(&self.points[0].samples, self.threshold, at)?;
                let sb = sample_at(&self.points[1].samples, self.threshold, at)?;
                let ra = self.reference_sample(0)?;
                let rb = self.reference_sample(1)?;
                let ang = |a: &Sample, b: &Sample| (b.y - a.y).atan2(b.x - a.x);
                let len = |a: &Sample, b: &Sample| ((b.x - a.x).powi(2) + (b.y - a.y).powi(2)).sqrt();
                let (now, was) = (ang(&sa, &sb), ang(&ra, &rb));
                match param {
                    "rot" => Some(normalize_deg((now - was).to_degrees())),
                    "scale" => Some(ratio(len(&ra, &rb), len(&sa, &sb))),
                    "inv.rot" => Some(normalize_deg(-(now - was).to_degrees())),
                    _ => Some(1.0 / ratio(len(&ra, &rb), len(&sa, &sb)).max(1e-9)),
                }
            }
            "inv.x" | "inv.y" => {
                // the geometry offsets that hold the feature where it stood at the
                // reference frame: the canvas motion reversed, in the node's fraction units
                let p0 = self.points.first()?;
                let s = sample_at(&p0.samples, self.threshold, at)?;
                let r = self.reference_sample(0)?;
                let (nx, ny) = self.place(c, canvas, s.x, s.y, at)?;
                let (rx, ry) = self.place(c, canvas, r.x, r.y, at)?;
                let (w, h) = canvas.size;
                Some(if param == "inv.x" { (rx - nx) / w.max(1.0) } else { (ry - ny) / h.max(1.0) })
            }
            _ => None,
        }
    }

    fn plane_channel(&self, c: &ClipEvent, param: &str, at: Tick, canvas: Canvas) -> Option<f64> {
        let pl = self.plane.as_ref()?;
        let hs = plane_sample_at(&pl.samples, self.threshold, at)?;
        let h = hs.h;
        let was = reference_plane(&pl.samples)?;
        let apply = |h: &[f64; 8], p: (f64, f64)| -> (f64, f64) {
            let d = h[6] * p.0 + h[7] * p.1 + 1.0;
            let d = if d.abs() < 1e-9 { 1e-9 } else { d };
            ((h[0] * p.0 + h[1] * p.1 + h[2]) / d, (h[3] * p.0 + h[4] * p.1 + h[5]) / d)
};
        // a corner by its number c1..c4 (Corner Pin's rows), on the canvas 0..1
        if let Some(rest) = param.strip_prefix('c')
            && let Some((k, axis)) = rest.split_once('.')
            && let Ok(k) = k.parse::<usize>()
            && (1..=4).contains(&k)
            && (axis == "x" || axis == "y")
        {
            let mapped = apply(&h, pl.quad[k - 1]);
            let (cx, cy) = self.place(c, canvas, mapped.0, mapped.1, at)?;
            let (w, hh) = canvas.size;
            return Some(if axis == "x" { cx / w.max(1.0) } else { cy / hh.max(1.0) });
        }
        let centre = (pl.quad.iter().map(|p| p.0).sum::<f64>() / 4.0, pl.quad.iter().map(|p| p.1).sum::<f64>() / 4.0);
        // the plane's motion numbers: the TL→TR edge of the quad through the homography
        let edge = |h: &[f64; 8]| {
            let a = apply(h, pl.quad[0]);
            let b = apply(h, pl.quad[1]);
            ((b.1 - a.1).atan2(b.0 - a.0), ((b.0 - a.0).powi(2) + (b.1 - a.1).powi(2)).sqrt())
        };
        let (ang_now, len_now) = edge(&h);
        let (ang_was, len_was) = edge(&was);
        match param {
            "x" | "y" => {
                let mapped = apply(&h, centre);
                let (cx, cy) = self.place(c, canvas, mapped.0, mapped.1, at)?;
                let (w, hh) = canvas.size;
                Some(if param == "x" { (cx - w / 2.0) / w.max(1.0) } else { (cy - hh / 2.0) / hh.max(1.0) })
            }
            "angle" => Some(normalize_deg((ang_now - ang_was).to_degrees())),
            "scale" => Some(ratio(len_was, len_now)),
            "conf" => Some(hs.conf as f64),
            "h0" | "h1" | "h2" | "h3" | "h4" | "h5" | "h6" | "h7" => {
                let i = param[1..].parse::<usize>().ok()?;
                Some(h[i])
            }
            "inv.x" | "inv.y" | "inv.rot" | "inv.zoom" => {
                let mn = apply(&h, centre);
                let (cx, cy) = self.place(c, canvas, mn.0, mn.1, at)?;
                let mr = apply(&was, centre);
                let (rx, ry) = self.place(c, canvas, mr.0, mr.1, at)?;
                let (w, hh) = canvas.size;
                match param {
                    "inv.x" => Some((rx - cx) / w.max(1.0)),
                    "inv.y" => Some((ry - cy) / hh.max(1.0)),
                    "inv.rot" => Some(normalize_deg(-(ang_now - ang_was).to_degrees())),
                    _ => Some(ratio(len_now, len_was)),
                }
            }
            _ => None,
        }
    }

    /// The event's placement at the tick, and the source point (px) on the canvas —
    /// the ONE arithmetic (`kt_model::placement`), the node's own numbers (its curves
    /// at the tick applied, as the engine materializes them) and the tracker's view.
    pub(crate) fn place(&self, c: &ClipEvent, canvas: Canvas, x: f64, y: f64, at: Tick) -> Option<(f64, f64)> {
        let g = geometry_at(c, at);
        let rule = g.rule.resolve(canvas.rule);
        let nums = crate::placement::GeometryNums {
            crop_l: g.crop_l,
            crop_t: g.crop_t,
            crop_r: g.crop_r,
            crop_b: g.crop_b,
            pos_x: g.pos_x,
            pos_y: g.pos_y,
            zoom: g.zoom,
            rot: g.rot,
            anchor_x: g.anchor_x,
            anchor_y: g.anchor_y,
            lead: true,
        };
        let lead = crate::placement::LeadNums { view: Some(self.view), rule, raster: None };
        let pl = crate::placement::geometry_placement_num(nums, Some(lead), self.view, canvas.size)?;
        Some(pl.map_point((x, y)))
    }

    /// The earliest sample of point `k` — the reference frame (where the run started).
    fn reference_sample(&self, k: usize) -> Option<Sample> {
        let p = self.points.get(k)?;
        p.samples.values().next().copied()
    }
}

/// A ratio that cannot divide by zero: a flat segment reads as "unchanged".
fn ratio(was: f64, now: f64) -> f64 {
    if was > 1e-9 {
        now / was
    } else {
        1.0
    }
}

/// A rotation delta folded into (−180, 180]: the channel is the turn from the reference,
/// and a turn reads once, not as 370°.
fn normalize_deg(d: f64) -> f64 {
    let mut d = d.rem_euclid(360.0);
    if d > 180.0 {
        d -= 360.0;
    }
    d
}

/// The event's geometry at the tick: the node's own numbers with its curves applied —
/// the same `curve_value` the engine materializes the node's slot from.
fn geometry_at(c: &ClipEvent, at: Tick) -> crate::project::EventGeometry {
    let mut g = c.geometry;
    for cur in &c.geometry_auto {
        if cur.keys.is_empty() {
            continue;
        }
        let v = crate::curve_value(&cur.keys, at);
        match cur.param.as_str() {
            "crop_l" => g.crop_l = v,
            "crop_t" => g.crop_t = v,
            "crop_r" => g.crop_r = v,
            "crop_b" => g.crop_b = v,
            "pos_x" => g.pos_x = v,
            "pos_y" => g.pos_y = v,
            "zoom" => g.zoom = v,
            "rot" => g.rot = v,
            "anchor_x" => g.anchor_x = v,
            "anchor_y" => g.anchor_y = v,
            _ => {}
        }
    }
    g
}

/// The point's sample at the tick: linear between the neighbours, the nearest outside;
/// a sample below the threshold is no good — the last good at-or-before holds, else the
/// first good of the table (the automation delta's "the last good sample").
fn sample_at(table: &BTreeMap<Tick, Sample>, threshold: u8, at: Tick) -> Option<Sample> {
    lerped_at(
        table,
        |a: &Sample, b: &Sample, k| Sample {
            x: a.x + (b.x - a.x) * k,
            y: a.y + (b.y - a.y) * k,
            conf: (a.conf as f64 + (b.conf as f64 - a.conf as f64) * k).round().clamp(0.0, 100.0) as u8,
            manual: (k < 0.5 && a.manual) || (k >= 0.5 && b.manual),
        },
        |s| s.conf,
        threshold,
        at,
    )
}

/// The plane's sample at the tick: the homography's components linear between the
/// neighbours (the same selection rule as the points').
fn plane_sample_at(table: &BTreeMap<Tick, PlaneSample>, threshold: u8, at: Tick) -> Option<PlaneSample> {
    lerped_at(
        table,
        |a: &PlaneSample, b: &PlaneSample, k| PlaneSample {
            h: std::array::from_fn(|i| a.h[i] + (b.h[i] - a.h[i]) * k),
            conf: (a.conf as f64 + (b.conf as f64 - a.conf as f64) * k).round().clamp(0.0, 100.0) as u8,
            manual: (k < 0.5 && a.manual) || (k >= 0.5 && b.manual),
        },
        |s: &PlaneSample| s.conf,
        threshold,
        at,
    )
}

/// The shared selection: the value at `at`, linear between the neighbours, the nearest
/// outside, below the threshold the last good at-or-before (else the first good).
fn lerped_at<T: Copy, V>(
    table: &BTreeMap<Tick, T>,
    lerp: impl Fn(&T, &T, f64) -> V,
    conf_of: impl Fn(&T) -> u8,
    threshold: u8,
    at: Tick,
) -> Option<V> {
    if table.is_empty() {
        return None;
    }
    let good = |t: &T| conf_of(t) >= threshold;
    let before = table.range(..=at).next_back().map(|(t, v)| (*t, *v));
    let after = table.range(at..).next().map(|(t, v)| (*t, *v));
    if let (Some((t0, v0)), Some((t1, v1))) = (before, after)
        && t0 != t1
        && good(&v0)
        && good(&v1)
    {
        let k = (at.0 - t0.0) as f64 / (t1.0 - t0.0).max(1) as f64;
        return Some(lerp(&v0, &v1, k.clamp(0.0, 1.0)));
    }
    if let Some((t0, v0)) = before
        && t0 == at
    {
        return Some(lerp(&v0, &v0, 0.0));
    }
    // below the threshold (or a single-sided moment): the last good at-or-before
    if let Some((_, v)) = table.range(..=at).next_back().filter(|(_, v)| good(v)) {
        return Some(lerp(v, v, 0.0));
    }
    // nothing good before: the first good of the table
    table.values().find(|v| good(v)).map(|v| lerp(v, v, 0.0))
}

/// The plane's reference sample — the earliest (the homography is reference → frame, so
/// the earliest sample carries the motion the inverse channels undo).
fn reference_plane(table: &BTreeMap<Tick, PlaneSample>) -> Option<[f64; 8]> {
    table.values().next().map(|s| s.h)
}
