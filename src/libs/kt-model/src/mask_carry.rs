//! The attached mask's carry (point-tracker 3.2, design D5): a mask riding a tracker has
//! its points carried by the tracker's motion since the ride's reference tick — a shift
//! with one point, a turn and a scale with two, the homography of a plane — over the
//! mask's own curves. The motion is measured in the composite's canvas px; the mask's
//! own space (normalized centres and vertices) converts through the canvas size.
//!
//! Deterministic: the samples behind their pointer, f64 arithmetic — repeatable on one
//! machine, within the 0.01 px class across machines (determinism-relaxed).

use crate::mask::Mask;
use crate::tracker::{ PlaneSample, Sample, Tracker };
use kt_time::Tick;
use std::collections::BTreeMap;

/// One ride: the mask's identity, the tracker carried from the resolved clips (the
/// samples behind their pointer — cheap), the reference basis at the ride's tick, and the
/// material mapping (the tracker's material tick from the masked event's own tick).
#[derive(Debug, Clone)]
pub struct Carry {
    pub mask_id: crate::MaskId,
    pub carrier: crate::ClipEvent,
    pub tracker: Tracker,
    pub ref_tick: Tick,
    pub basis: Basis,
    pub step: i64,
    pub canvas: (f64, f64),
    /// The masked event's own material mapping: its source_in, start, duration and
    /// reversed (the ride's caller's event), so the carry converts the masked event's
    /// material tick to the TIMELINE (the exact inverse of `clip_material_at`) and that
    /// moment into the tracker's material by the carrier's own door (found-defects
    /// 1501: the first form was the forward line both ways, and a reversed event read
    /// the tracker's motion mirrored and a frame step late).
    pub masked_source_in: Tick,
    pub masked_start: Tick,
    pub masked_duration: Tick,
    pub masked_reversed: bool,
}

impl Carry {
    /// The tracker's material tick for the masked event's material tick `mat`: the ride
    /// is anchored to the TIMELINE — the masked event's material maps to its timeline
    /// moment (the inverse of `clip_material_at`: forward `start + mat − source_in`,
    /// the mirror `start + duration − step − (mat − source_in)`), and that moment maps
    /// into the tracker's material by the carrier's own door (its mirror included).
    pub fn tracker_mat(&self, mat: Tick) -> Tick {
        let shown = if self.masked_reversed {
            self.masked_start.0 + self.masked_duration.0 - self.step - (mat.0 - self.masked_source_in.0)
        } else {
            self.masked_start.0 + mat.0 - self.masked_source_in.0
        };
        crate::clip_material_at(
            self.carrier.source_in,
            self.carrier.start,
            self.carrier.duration,
            self.carrier.reversed,
            self.step,
            Tick(shown),
        )
    }
}

/// The tracker's motion at a material tick, absolute (the basis form): the first point's
/// canvas position (the similarity's anchor), the pair's turn and length, or the plane's
/// homography REFERENCE → canvas.
#[derive(Debug, Clone, PartialEq)]
pub struct Basis {
    pub anchor: (f64, f64),
    pub turn: Option<(f64, f64)>,
    pub homo: Option<[f64; 9]>,
}

fn mul3(a: &[f64; 9], b: &[f64; 9]) -> [f64; 9] {
    let mut o = [0.0; 9];
    for r in 0..3 {
        for c in 0..3 {
            o[r * 3 + c] = a[r * 3] * b[c] + a[r * 3 + 1] * b[3 + c] + a[r * 3 + 2] * b[6 + c];
        }
    }
    o
}

fn inv3(a: &[f64; 9]) -> Option<[f64; 9]> {
    let (a00, a01, a02, a10, a11, a12, a20, a21, a22) = (a[0], a[1], a[2], a[3], a[4], a[5], a[6], a[7], a[8]);
    let det = a00 * (a11 * a22 - a12 * a21) - a01 * (a10 * a22 - a12 * a20) + a02 * (a10 * a21 - a11 * a20);
    if det.abs() < 1e-12 {
        return None;
    }
    Some([
        (a11 * a22 - a12 * a21) / det,
        (a02 * a21 - a01 * a22) / det,
        (a01 * a12 - a02 * a11) / det,
        (a12 * a20 - a10 * a22) / det,
        (a00 * a22 - a02 * a20) / det,
        (a02 * a10 - a00 * a12) / det,
        (a10 * a21 - a11 * a20) / det,
        (a01 * a20 - a00 * a21) / det,
        (a00 * a11 - a01 * a10) / det,
    ])
}

/// The point's sample at the tick (the same selection the channels read: linear between,
/// the nearest outside, below the threshold the last good holds).
fn sample_at(table: &BTreeMap<Tick, Sample>, threshold: u8, at: Tick) -> Option<Sample> {
    if table.is_empty() {
        return None;
    }
    let before = table.range(..=at).next_back().map(|(t, v)| (*t, *v));
    let after = table.range(at..).next().map(|(t, v)| (*t, *v));
    if let (Some((t0, v0)), Some((t1, v1))) = (before, after)
        && t0 != t1
        && v0.conf >= threshold
        && v1.conf >= threshold
    {
        let k = ((at.0 - t0.0) as f64 / (t1.0 - t0.0).max(1) as f64).clamp(0.0, 1.0);
        return Some(Sample {
            x: v0.x + (v1.x - v0.x) * k,
            y: v0.y + (v1.y - v0.y) * k,
            conf: v0.conf,
            manual: v0.manual,
        });
    }
    if let Some((t0, v0)) = before
        && t0 == at
    {
        return Some(v0);
    }
    if let Some((_, v)) = table.range(..=at).next_back().filter(|(_, v)| v.conf >= threshold) {
        return Some(*v);
    }
    table.values().find(|v| v.conf >= threshold).copied()
}

fn plane_at(table: &BTreeMap<Tick, PlaneSample>, threshold: u8, at: Tick) -> Option<[f64; 8]> {
    let before = table.range(..=at).next_back().map(|(t, v)| (*t, *v));
    let after = table.range(at..).next().map(|(t, v)| (*t, *v));
    if let (Some((t0, v0)), Some((t1, v1))) = (before, after)
        && t0 != t1
        && v0.conf >= threshold
        && v1.conf >= threshold
    {
        let k = ((at.0 - t0.0) as f64 / (t1.0 - t0.0).max(1) as f64).clamp(0.0, 1.0);
        return Some(std::array::from_fn(|i| v0.h[i] + (v1.h[i] - v0.h[i]) * k));
    }
    if let Some((t0, v0)) = before
        && t0 == at
    {
        return Some(v0.h);
    }
    if let Some((_, v)) = table.range(..=at).next_back().filter(|(_, v)| v.conf >= threshold) {
        return Some(v.h);
    }
    table.values().find(|v| v.conf >= threshold).map(|v| v.h)
}

/// The tracker's ABSOLUTE motion at the material tick `mat`.
pub fn basis_at(carrier: &crate::ClipEvent, t: &Tracker, mat: Tick, canvas: (f64, f64)) -> Option<Basis> {
    let cv = crate::links::Canvas { size: canvas, rule: crate::ConformRule::Fit };
    match t.kind {
        crate::TrackerKind::Points => {
            let p1 = sample_at(&t.points.first()?.samples, t.threshold, mat)?;
            let anchor = t.place(carrier, cv, p1.x, p1.y, mat)?;
            let turn = if t.points.len() >= 2 {
                let p2 = sample_at(&t.points[1].samples, t.threshold, mat)?;
                let (x2, y2) = t.place(carrier, cv, p2.x, p2.y, mat)?;
                Some(((y2 - anchor.1).atan2(x2 - anchor.0), ((x2 - anchor.0).powi(2) + (y2 - anchor.1).powi(2)).sqrt()))
            } else {
                None
            };
            Some(Basis { anchor, turn, homo: None })
        }
        crate::TrackerKind::Plane => {
            let pl = t.plane.as_ref()?;
            let h = plane_at(&pl.samples, t.threshold, mat)?;
            // the sample's h maps the REFERENCE quad → the TRACKER VIEW px; the carry
            // works in canvas px — rescale when the sizes differ
            let kx = canvas.0 / t.view.0.max(1.0);
            let ky = canvas.1 / t.view.1.max(1.0);
            let m = [
                h[0] * kx, h[1] * kx, h[2] * kx,
                h[3] * ky, h[4] * ky, h[5] * ky,
                h[6] / kx, h[7] / ky, 1.0,
            ];
            Some(Basis { anchor: (0.0, 0.0), turn: None, homo: Some(m) })
        }
    }
}

/// The RELATIVE motion at `mat` against the basis: what the mask carries since the
/// reference tick.
#[derive(Debug, Clone, PartialEq)]
pub struct Motion {
    /// The first point's shift, canvas px.
    pub shift: (f64, f64),
    /// The turn's delta, degrees.
    pub angle: f64,
    /// The scale's ratio.
    pub scale: f64,
    /// The basis's anchor, canvas px (the turn and the scale's centre).
    pub anchor: (f64, f64),
    /// The delta homography, canvas px (`Some` for the plane kind).
    pub homo: Option<[f64; 9]>,
}

/// The relative motion at `mat` against `basis`.
pub fn motion_at(carrier: &crate::ClipEvent, t: &Tracker, basis: &Basis, mat: Tick, canvas: (f64, f64)) -> Option<Motion> {
    let now = basis_at(carrier, t, mat, canvas)?;
    match t.kind {
        crate::TrackerKind::Points => {
            let (dx, dy) = (now.anchor.0 - basis.anchor.0, now.anchor.1 - basis.anchor.1);
            let (angle, scale) = match (now.turn, basis.turn) {
                (Some((an, ln)), Some((ab, lb))) => {
                    let mut d = (an - ab).to_degrees();
                    while d > 180.0 {
                        d -= 360.0;
                    }
                    while d < -180.0 {
                        d += 360.0;
                    }
                    (d, if lb > 1e-9 { ln / lb } else { 1.0 })
                }
                _ => (0.0, 1.0),
            };
            Some(Motion { shift: (dx, dy), angle, scale, anchor: basis.anchor, homo: None })
        }
        crate::TrackerKind::Plane => {
            let mb = basis.homo.as_ref()?;
            let mn = now.homo.as_ref()?;
            let ib = inv3(mb)?;
            Some(Motion { shift: (0.0, 0.0), angle: 0.0, scale: 1.0, anchor: basis.anchor, homo: Some(mul3(mn, &ib)) })
        }
    }
}

/// The canvas point carried by the relative motion.
pub fn carry_point(m: &Motion, u: f64, v: f64) -> (f64, f64) {
    if let Some(h) = &m.homo {
        let d = h[6] * u + h[7] * v + h[8];
        let d = if d.abs() < 1e-9 { 1e-9 } else { d };
        return ((h[0] * u + h[1] * v + h[2]) / d, (h[3] * u + h[4] * v + h[5]) / d);
    }
    let (dx, dy) = (u - m.anchor.0, v - m.anchor.1);
    let (c, s) = (m.angle.to_radians().cos(), m.angle.to_radians().sin());
    let (rx, ry) = (c * dx - s * dy, s * dx + c * dy);
    (m.anchor.0 + rx * m.scale + m.shift.0, m.anchor.1 + ry * m.scale + m.shift.1)
}

/// The mask with its points carried by the motion (the normalized space converts through
/// the canvas size). The mask's own curves are applied BEFORE this (D5: "over its own
/// curves") — the caller's order.
pub fn carried(mask: &Mask, m: &Motion, view: (f64, f64)) -> Mask {
    let carry_n = |x: f64, y: f64| -> (f64, f64) {
        let (rx, ry) = carry_point(m, x * view.0, y * view.1);
        (rx / view.0, ry / view.1)
    };
    let mut out = mask.clone();
    match &mut out.shape {
        crate::MaskShape::Rect { cx, cy, w, h, rot, .. } => {
            let (nx, ny) = carry_n(*cx, *cy);
            *cx = nx;
            *cy = ny;
            *w *= m.scale;
            *h *= m.scale;
            *rot += m.angle;
        }
        crate::MaskShape::Ellipse { cx, cy, w, h, rot } => {
            let (nx, ny) = carry_n(*cx, *cy);
            *cx = nx;
            *cy = ny;
            *w *= m.scale;
            *h *= m.scale;
            *rot += m.angle;
        }
        crate::MaskShape::Path { verts } => {
            for v in verts.iter_mut() {
                let (nx, ny) = carry_n(v.x, v.y);
                v.x = nx;
                v.y = ny;
            }
        }
        crate::MaskShape::Wand { seeds, .. } => {
            for s in seeds.iter_mut() {
                let (nx, ny) = carry_n(s.x, s.y);
                s.x = nx;
                s.y = ny;
            }
        }
    }
    out
}
