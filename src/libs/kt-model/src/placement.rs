//! The PLACEMENT's arithmetic, numbers only (R.64; moved from kt-fx by point-tracker 1.2).
//!
//! This is the ONE place for the numbers of the “Geometry” node's placement and of the
//! conform rule's frame: kt-fx's geo program builds its affine/homography from it, the
//! interface draws the frame from it, and — since point-tracker — a link that reads a
//! tracker's canvas channels resolves IN THIS CRATE through the same numbers (design D2:
//! the canvas channels are the placement's, and links resolve in kt-model). A second copy
//! of the formulas would silently diverge from the first — exactly the class of defects
//! because of which the rule of the slice in R.39 was reduced to `clip_slice`.
//!
//! The move is PURE: no number changed (the Geometry tests and the goldens are the proof).
//! kt-fx's `geom::geometry_placement` keeps its shape and calls [`geometry_placement_num`]
//! here; `kt_fx::geom` re-exports [`Aff`] and [`Placement`], so every existing path stays.

use kt_plugin_api::math::FrozenMath;

/// The rule's frame on `canvas` (zoom 1) — moved verbatim from kt-fx's `conform.rs`
/// (point-tracker 1.2): the canvas channel of a tracker needs the same dest the render
/// places by, and the arithmetic is one (R.64).
///
/// `view` — the source view (square px); `raster` — the logical raster of the composite
/// when it differs from the canvas (“as is” is one source pixel per pixel of THE raster).
pub fn conform_dest_in(
    view: Option<(f64, f64)>,
    canvas: (f64, f64),
    rule: crate::ConformRule,
    raster: Option<(f64, f64)>,
) -> (f64, f64) {
    let (cw, ch) = (canvas.0.max(2.0), canvas.1.max(2.0));
    let Some((vw, vh)) = view.filter(|(w, h)| *w > 0.0 && *h > 0.0) else {
        return (cw, ch);
    };
    match rule {
        crate::ConformRule::Stretch => (cw, ch),
        crate::ConformRule::AsIs => match raster.filter(|&(rw, rh)| rw > 0.0 && rh > 0.0) {
            Some((rw, rh)) if (rw, rh) != (cw, ch) => (vw * cw / rw, vh * ch / rh),
            _ => (vw, vh),
        },
        crate::ConformRule::Fit => {
            let k = (cw / vw).min(ch / vh);
            (vw * k, vh * k)
        }
        crate::ConformRule::Fill => {
            let k = (cw / vw).max(ch / vh);
            (vw * k, vh * k)
        }
    }
}

/// Diagonal affine map of index-space: `x_in = ax·x + bx` (the linear part of all
/// our 2D geo FX is axis-aligned; there are no rotations).
#[derive(Debug, Clone, Copy)]
pub struct Aff {
    pub ax: f64,
    pub bx: f64,
    pub ay: f64,
    pub by: f64,
}

impl Aff {
    pub const IDENTITY: Aff = Aff { ax: 1.0, bx: 0.0, ay: 1.0, by: 0.0 };
    pub fn is_identity(&self) -> bool {
        self.ax == 1.0 && self.bx == 0.0 && self.ay == 1.0 && self.by == 0.0
    }
    /// Composition `m ∘ self` (first self, then m) — computed in f64 at
    /// construction; the GPU receives ALREADY multiplied coefficients (a single
    /// rounding to f32, the risk of f32-chain drift is removed).
    pub fn then(&self, m: &Aff) -> Aff {
        Aff {
            ax: m.ax * self.ax,
            bx: m.ax * self.bx + m.bx,
            ay: m.ay * self.ay,
            by: m.ay * self.by + m.by,
        }
    }
}

/// PLACEMENT of the “Geometry” node on the canvas (R.64): the frame, rotation and anchor
/// in canvas coordinates (logical output px) plus the crop window of the INPUT.
///
/// This is the ONLY placement arithmetic in the program: the geo program of the render builds its
/// affine/homography from it, and the interface draws the frame from it too. A second copy of the
/// formulas would silently diverge from the first — exactly the class of defects because of which the
/// rule of the slice in R.39 was reduced to
/// `clip_slice`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Placement {
    /// Top-left of the frame on the canvas (before rotation).
    pub ox: f64,
    pub oy: f64,
    /// Size of the frame on the canvas.
    pub dw: f64,
    pub dh: f64,
    /// Rotation around the anchor, degrees (as in the model).
    pub rot_deg: f64,
    /// Anchor point on the canvas — the center of rotation and scale.
    pub anchor: (f64, f64),
    /// Crop window in the INPUT frame: (x0, y0, w, h) in input px.
    pub crop_in: (f64, f64, f64, f64),
}

impl Placement {
    /// The four corners of the frame ON THE CANVAS, taking rotation into account: TL, TR, BR, BL.
    /// It is exactly these that the interface draws, and the anchor tests check against them:
    /// “the picture did not shift” is about the rotated quad, not about the
    /// axis-aligned rectangle.
    pub fn corners(&self) -> [(f64, f64); 4] {
        let (c, s) = (self.rot_deg.to_radians().fcos(), self.rot_deg.to_radians().fsin());
        let (ax, ay) = self.anchor;
        let raw = [
            (self.ox, self.oy),
            (self.ox + self.dw, self.oy),
            (self.ox + self.dw, self.oy + self.dh),
            (self.ox, self.oy + self.dh),
        ];
        raw.map(|(x, y)| {
            let (dx, dy) = (x - ax, y - ay);
            (ax + c * dx - s * dy, ay + s * dx + c * dy)
        })
    }

    /// Center of the frame on the canvas (coincides with the center of the rotated quad).
    pub fn center(&self) -> (f64, f64) {
        let cs = self.corners();
        ((cs[0].0 + cs[2].0) / 2.0, (cs[0].1 + cs[2].1) / 2.0)
    }

    /// A point of the INPUT frame on the canvas (point-tracker D2): the crop-relative
    /// scale to the placed frame, then the rotation about the anchor — the same map
    /// [`Placement::corners`] puts the frame's corners through, so a tracked point sits
    /// where the picture it read from is drawn. A second formula would drift from the
    /// frame's own.
    pub fn map_point(&self, p: (f64, f64)) -> (f64, f64) {
        let (cw, ch) = (self.crop_in.2.max(1e-6), self.crop_in.3.max(1e-6));
        let fx = self.ox + (p.0 - self.crop_in.0) * self.dw / cw;
        let fy = self.oy + (p.1 - self.crop_in.1) * self.dh / ch;
        let (c, s) = (self.rot_deg.to_radians().fcos(), self.rot_deg.to_radians().fsin());
        let (ax, ay) = self.anchor;
        let (dx, dy) = (fx - ax, fy - ay);
        (ax + c * dx - s * dy, ay + s * dx + c * dy)
    }
}

/// The leading node's rule numbers (the form `LeadCtx` had): the source view (square px),
/// the resolved rule and the logical raster of the composite when it differs from the canvas.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LeadNums {
    pub view: Option<(f64, f64)>,
    pub rule: crate::ConformRule,
    pub raster: Option<(f64, f64)>,
}

/// The “Geometry” node's own numbers — the form the arithmetic reads (point-tracker 1.2):
/// crop (fractions of the source), position (canvas fractions, 0 — centred), zoom,
/// rotation (degrees) around the anchor (frame fractions), and whether the node is the
/// LEADING one (its frame comes by the conform rule, not from the cropped input).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GeometryNums {
    pub crop_l: f64,
    pub crop_t: f64,
    pub crop_r: f64,
    pub crop_b: f64,
    pub pos_x: f64,
    pub pos_y: f64,
    pub zoom: f64,
    pub rot: f64,
    pub anchor_x: f64,
    pub anchor_y: f64,
    pub lead: bool,
}

/// Placement of the “Geometry” node on the canvas, by the node's NUMBERS (the form
/// `geometry_placement` had; moved verbatim by point-tracker 1.2).
///
/// `lead` — the rule's numbers for a LEADING node; `in_size` — the logical size of the
/// INPUT frame of the step (px), `canvas` — the logical output size. The leading node takes
/// the frame by the conform rule from the VIEW of the source (the crop cuts the view BEFORE
/// the rule — the order the render places by), an ordinary one — by the cropped input.
pub fn geometry_placement_num(
    n: GeometryNums,
    lead: Option<LeadNums>,
    in_size: (f64, f64),
    canvas: (f64, f64),
) -> Option<Placement> {
    let (l, t, r, b) = (
        n.crop_l.clamp(0.0, 0.95),
        n.crop_t.clamp(0.0, 0.95),
        n.crop_r.clamp(0.0, 0.95),
        n.crop_b.clamp(0.0, 0.95),
    );
    let kx = (1.0 - l - r).max(0.05);
    let ky = (1.0 - t - b).max(0.05);
    let (iw, ih) = (in_size.0.max(1.0), in_size.1.max(1.0));
    let (cx0, cy0, cw, ch) = (l * iw, t * ih, kx * iw, ky * ih);
    let (fw_, fh_) = (canvas.0.max(2.0), canvas.1.max(2.0));
    let dest = if n.lead {
        let lc = lead.unwrap_or(LeadNums { view: None, rule: crate::ConformRule::Stretch, raster: None });
        conform_dest_in(lc.view.map(|(vw, vh)| (vw * kx, vh * ky)), (fw_, fh_), lc.rule, lc.raster)
    } else {
        (cw, ch)
    };
    let z = n.zoom.clamp(0.05, 32.0);
    let (dw, dh) = ((dest.0 * z).max(1e-6), (dest.1 * z).max(1e-6));
    let ccx = fw_ / 2.0 + n.pos_x.clamp(-2.0, 2.0) * fw_;
    let ccy = fh_ / 2.0 + n.pos_y.clamp(-2.0, 2.0) * fh_;
    let (ox, oy) = (ccx - dw / 2.0, ccy - dh / 2.0);
    Some(Placement {
        ox,
        oy,
        dw,
        dh,
        rot_deg: n.rot,
        anchor: (ox + n.anchor_x.clamp(0.0, 1.0) * dw, oy + n.anchor_y.clamp(0.0, 1.0) * dh),
        crop_in: (cx0, cy0, cw, ch),
    })
}
