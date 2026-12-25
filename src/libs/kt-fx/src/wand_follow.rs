//! A wand seed follows the picture (wand-follow D1): from its reference frame, frame by frame, the box of the region it
//! takes is found again by the matcher (`track.rs`), and the seed, carried by the box, is snapped to the nearest pixel
//! of its reference colour. Pure functions over pictures; the pass that runs them and keeps the path is the engine's.
//!
//! 1. The template is the seed's region box at the reference frame, grown by `GROW` analysis px, clamped to
//!    `MIN_BOX..=MAX_BOX` a side and centred on the seed when the region is larger. A flat region has no texture of its
//!    own; its edge does (F-MSK-010, trick 3).
//! 2. One step: the box searched for moves by the last displacement and is looked for within `max(16, side / 2)` px; the
//!    seed moves with it; the template adapts at `max(ADAPT_FLOOR, first step's confidence − ADAPT_BELOW_FIRST)` (the
//!    matcher's absolute `track::ADAPT_AT` never moves a flat region's template on texture).
//! 3. Inside the moved box the seed snaps to the nearest pixel within `SNAP` px whose distance to the REFERENCE colour
//!    is within the tolerance; with none, the carried point stands.
//! 4. Lost: a confidence under `LOST_BELOW`, or no such pixel for `LOST_AFTER` frames running; from then on the seed
//!    holds its last good position.
//!
//! Positions are in the picture's normalized coordinates, as the seed's own; the work is at the wand's analysis size.

use crate::track::{self, Luma, Pyramid, Template};
use crate::wand::{self, WandPicture};
use kt_model::{MaskShape, Seed, WandSpace};

/// Analysis px the region's box is grown by, so the outline against its surroundings is inside the template.
pub const GROW: usize = 8;
/// The template counts the region and this many analysis px around it: the outline with a hair of the surroundings. A
/// moving object's surroundings are not what moves; counted whole (the grown box), a textured wall held a disc's
/// confidence at about 70 on every frame of t4620.
pub const RING: usize = 2;
/// The template's side, at least and at most (analysis px).
pub const MIN_BOX: usize = 24;
pub const MAX_BOX: usize = 256;
/// How far from the carried point the seed snaps to its colour (analysis px).
pub const SNAP: i64 = 8;
/// Below this confidence a step is lost.
pub const LOST_BELOW: f64 = 50.0;
/// Frames running with no pixel of the reference colour that make a seed lost.
pub const LOST_AFTER: u32 = 3;
/// When the template takes in the new picture (spec-engine's F1 on S1): relative to the first step's confidence, at
/// most `ADAPT_BELOW_FIRST` under it and never under `ADAPT_FLOOR`. A flat region on texture stands near 75 (D1.1's
/// note), so the matcher's absolute 90 never adapted it, and an object that turned, grew or changed its light was held by
/// the reference frame's template alone. point-tracker keeps the absolute bar.
pub const ADAPT_FLOOR: f64 = 60.0;
pub const ADAPT_BELOW_FIRST: f64 = 10.0;

/// When a follow's template adapts.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Adapt {
    /// At `max(ADAPT_FLOOR, first step's confidence − ADAPT_BELOW_FIRST)`: the wand's rule.
    Relative,
    /// At this confidence or more (the matcher's absolute bar, kept to compare).
    Fixed(f64),
}

/// One frame of a seed's path: where it stands (normalized), how sure the step was, whether it is lost there, and
/// whether the step found a pixel of the seed's class (wand-rework D1: a sample that says not found gives the region
/// nothing — the mask absent there, never a foreign colour).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sample {
    pub x: f64,
    pub y: f64,
    pub conf: f64,
    pub lost: bool,
    pub found: bool,
}

/// A seed being followed, frame after frame in one direction.
#[derive(Clone, Debug)]
pub struct Follow {
    template: Template,
    /// The box's top-left and side in analysis px (sub-pixel), and its last displacement.
    bx: f64,
    by: f64,
    vel: (f64, f64),
    /// The seed in analysis px, its offset in the box, and the reference colour in the wand's space.
    sx: f64,
    sy: f64,
    /// Where the seed stands in its region's bounding box, as fractions of its sides: a re-cut puts the seed back there,
    /// so it rides the object rather than the sum of integer matches (which lags a sub-pixel motion a little every
    /// frame and walked off a disc moving 3.39 px a frame within 46 frames, t4622).
    rel: (f64, f64),
    colour: [i32; 3],
    tol: f64,
    range: bool,
    space: WandSpace,
    misses: u32,
    lost: bool,
    // W1 red-first: the fact says only "not lost" until the cure lands; with it, `found` is the step's snap
    // (a pixel of the class found) and `good_run` counts the frames running above the bars for the re-find (D2)
    found: bool,
    #[allow(dead_code)] // W1 red-first: read by the re-find, which lands with the cure
    good_run: u32,
    adapt: Adapt,
    /// The first step's confidence: the base of the relative adaptation.
    first: Option<f64>,
    /// The analysis size the follow was started at: a picture of another size is not stepped.
    aw: usize,
    ah: usize,
}

/// The plane the matcher reads: the closeness to the wand's reference colour, 255 less the wand's own distance. The wand
/// takes its region by that colour, so its object is the bright side of this plane for as long as the wand holds it,
/// however bright its background is. On luma a red disc on a grey wall of its brightness left the template the wall's
/// texture and the follow was lost within 15 frames (t4622); the mean of luma and closeness cancelled on a disc that
/// darkens as it moves (its luma contrast grows as its closeness falls, t4620b).
fn plane(r: &wand::Reduced, colour: [i32; 3], space: WandSpace) -> Luma {
    let px = r.px.iter().map(|p| (255 - wand::dist(wand::comps(*p, space), colour).min(255)) as u8).collect();
    Luma { w: r.aw, h: r.ah, px }
}

impl Follow {
    /// Start at the reference frame `pic`, for the seed `seed` of the wand `shape`. `None` — not a wand, or the seed's
    /// colour takes no region there.
    pub fn start(pic: &WandPicture, shape: &MaskShape, seed: &Seed) -> Option<Follow> {
        let MaskShape::Wand { tol, range, space, .. } = shape else { return None };
        if pic.w == 0 || pic.h == 0 || (pic.rgba.rgba().len() as u64) < pic.w as u64 * pic.h as u64 * 4 {
            return None;
        }
        let r = wand::reduce(pic);
        let colour = wand::seed_colour(&r, seed, *space);
        let at = wand::at(&r, seed.x, seed.y);
        let (template, bx, by, reg) = cut(&r, &plane(&r, colour, *space), colour, at, *tol, *range, *space)?;
        let rel = (frac(at.0, reg.0, reg.2), frac(at.1, reg.1, reg.3));
        Some(Follow {
            template,
            bx: bx as f64,
            by: by as f64,
            vel: (0.0, 0.0),
            sx: at.0 as f64,
            sy: at.1 as f64,
            rel,
            colour,
            tol: *tol,
            range: *range,
            space: *space,
            misses: 0,
            lost: false,
            found: true,
            good_run: 0,
            adapt: Adapt::Relative,
            first: None,
            aw: r.aw,
            ah: r.ah,
        })
    }
}

/// Where `v` stands between `lo` and `hi` (inclusive), as a fraction; the middle of a one-pixel side.
fn frac(v: usize, lo: usize, hi: usize) -> f64 {
    if hi > lo { (v - lo) as f64 / (hi - lo) as f64 } else { 0.5 }
}

/// The region's bounding box `(x0, y0, x1, y1)`, inclusive.
type Bounds = (usize, usize, usize, usize);

/// The template of the region the colour takes from `at`: its box grown by `GROW`, clamped to `MIN_BOX..=MAX_BOX` and
/// centred on `at` when the region is larger, counting the region and `RING` px around it. With its box's top-left and
/// the region's own bounding box.
#[allow(clippy::too_many_arguments)]
fn cut(r: &wand::Reduced, luma: &Luma, colour: [i32; 3], at: (usize, usize), tol: f64, range: bool, space: WandSpace) -> Option<(Template, usize, usize, Bounds)> {
    {
        let cs: Vec<[i32; 3]> = r.px.iter().map(|p| wand::comps(*p, space)).collect();
        let reg = wand::region_of(r, &cs, colour, at, tol, range);
        // the region's bounding box, grown, clamped to the template's sides and centred on the seed when larger
        let (mut x0, mut y0, mut x1, mut y1) = (usize::MAX, usize::MAX, 0usize, 0usize);
        for (i, v) in reg.iter().enumerate() {
            if *v {
                let (x, y) = (i % r.aw, i / r.aw);
                (x0, y0, x1, y1) = (x0.min(x), y0.min(y), x1.max(x), y1.max(y));
            }
        }
        if x0 == usize::MAX {
            return None;
        }
        let side = |lo: usize, hi: usize, seed: usize, max: usize| -> (usize, usize) {
            let (lo, hi) = (lo.saturating_sub(GROW), (hi + GROW).min(max - 1));
            let want = (hi - lo + 1).clamp(MIN_BOX.min(max), MAX_BOX.min(max));
            // centred on the seed when the region's side is outside the bounds, else the region's own
            let start = if hi - lo + 1 == want { lo } else { seed.saturating_sub(want / 2) };
            (start.min(max - want), want)
        };
        let (bx, bw) = side(x0, x1, at.0, r.aw);
        let (by, bh) = side(y0, y1, at.1, r.ah);
        // the region dilated by RING, within the box: the pixels the template counts
        let mut mask = vec![false; bw * bh];
        for ty in 0..bh {
            for tx in 0..bw {
                let (x, y) = (bx + tx, by + ty);
                let near = (y.saturating_sub(RING)..=(y + RING).min(r.ah - 1))
                    .any(|yy| (x.saturating_sub(RING)..=(x + RING).min(r.aw - 1)).any(|xx| reg[yy * r.aw + xx]));
                mask[ty * bw + tx] = near;
            }
        }
        Some((Template::masked(luma.cut(bx as isize, by as isize, bw, bh), mask), bx, by, (x0, y0, x1, y1)))
    }
}

impl Follow {

    /// The same with another adaptation rule (tests compare the two).
    pub fn with_adapt(mut self, adapt: Adapt) -> Follow {
        self.adapt = adapt;
        self
    }

    /// The seed where it stands now, normalized to the picture (the analysis pixel's centre).
    pub fn sample(&self, conf: f64) -> Sample {
        Sample { x: (self.sx + 0.5) / self.aw as f64, y: (self.sy + 0.5) / self.ah as f64, conf, lost: self.lost, found: self.found && !self.lost }
    }

    /// The seed at the reference frame itself.
    pub fn first(&self) -> Sample {
        self.sample(100.0)
    }

    pub fn is_lost(&self) -> bool {
        self.lost
    }

    /// One frame on: the next picture in the follow's direction. A lost follow holds its last good position.
    pub fn step(&mut self, pic: &WandPicture) -> Sample {
        if self.lost {
            return self.sample(0.0);
        }
        let r = wand::reduce(pic);
        if r.aw != self.aw || r.ah != self.ah {
            self.lost = true;
            return self.sample(0.0);
        }
        let luma = plane(&r, self.colour, self.space);
        let pyr = Pyramid::new(luma);
        let side = self.template.w().max(self.template.h());
        let radius = (side / 2).max(16);
        let pred = (self.bx + self.vel.0, self.by + self.vel.1);
        let Some(found) = track::step(&pyr, &self.template, pred, radius) else {
            self.lost = true;
            return self.sample(0.0);
        };
        if found.conf < LOST_BELOW {
            self.lost = true;
            return self.sample(found.conf);
        }
        let d = (found.x - self.bx, found.y - self.by);
        let (bw, bh) = (self.template.w(), self.template.h());
        (self.bx, self.by, self.vel) = (found.x, found.y, d);
        let (cx, cy) = (self.sx + d.0, self.sy + d.1);
        let base = *self.first.get_or_insert(found.conf);
        let bar = match self.adapt {
            Adapt::Relative => (base - ADAPT_BELOW_FIRST).max(ADAPT_FLOOR),
            Adapt::Fixed(v) => v,
        };
        // the colour re-find: the nearest pixel of the reference colour within SNAP of the carried point, inside the box
        let cs = |x: i64, y: i64| wand::comps(r.px[y as usize * r.aw + x as usize], self.space);
        let (px, py) = (cx.round() as i64, cy.round() as i64);
        let inside = |x: i64, y: i64| {
            x >= 0
                && y >= 0
                && (x as usize) < r.aw
                && (y as usize) < r.ah
                && x as f64 >= self.bx.floor()
                && y as f64 >= self.by.floor()
                && (x as f64) < self.bx + bw as f64
                && (y as f64) < self.by + bh as f64
        };
        let mut snap: Option<(i64, i64, i64)> = None;
        for y in py - SNAP..=py + SNAP {
            for x in px - SNAP..=px + SNAP {
                let d2 = (x - px) * (x - px) + (y - py) * (y - py);
                if d2 > SNAP * SNAP || !inside(x, y) || snap.is_some_and(|s| s.2 <= d2) {
                    continue;
                }
                if wand::within(wand::dist(cs(x, y), self.colour), self.tol) {
                    snap = Some((x, y, d2));
                }
            }
        }
        match snap {
            Some((x, y, _)) => {
                (self.sx, self.sy) = (x as f64, y as f64);
                self.misses = 0;
                // the adaptation (spec-engine's F1): the template cut again from the region the reference colour takes at
                // the seed found on this frame — its box and its ring at the object's size and light now. The region
                // comes from the colour, not from the template, so a re-cut does not drift with the match
                if found.conf >= bar
                    && let Some((t, nx, ny, reg)) =
                        cut(&r, &pyr.levels[0], self.colour, (x as usize, y as usize), self.tol, self.range, self.space)
                {
                    (self.template, self.bx, self.by) = (t, nx as f64, ny as f64);
                    // the seed back at its place in the region, when that place is of the reference colour
                    let at = |lo: usize, hi: usize, f: f64| (lo as f64 + f * (hi - lo) as f64).round() as i64;
                    let (rx, ry) = (at(reg.0, reg.2, self.rel.0), at(reg.1, reg.3, self.rel.1));
                    if wand::within(wand::dist(cs(rx, ry), self.colour), self.tol) {
                        (self.sx, self.sy) = (rx as f64, ry as f64);
                    }
                }
            }
            None => {
                (self.sx, self.sy) = (cx.clamp(0.0, (self.aw - 1) as f64), cy.clamp(0.0, (self.ah - 1) as f64));
                self.misses += 1;
                if self.misses >= LOST_AFTER {
                    self.lost = true;
                }
            }
        }
        self.sample(found.conf)
    }
}

/// A seed's path over `frames` in order from its reference frame (the first picture): the reference sample, then one
/// step per picture. The engine's pass runs the same steps one decoded frame at a time.
pub fn path<'a>(shape: &MaskShape, seed: &Seed, frames: impl Iterator<Item = &'a WandPicture>) -> Vec<Sample> {
    path_with(shape, seed, frames, Adapt::Relative)
}

/// `path` with another adaptation rule.
pub fn path_with<'a>(shape: &MaskShape, seed: &Seed, mut frames: impl Iterator<Item = &'a WandPicture>, adapt: Adapt) -> Vec<Sample> {
    let Some(first) = frames.next() else { return Vec::new() };
    let Some(mut f) = Follow::start(first, shape, seed).map(|f| f.with_adapt(adapt)) else { return Vec::new() };
    let mut out = vec![f.first()];
    for pic in frames {
        out.push(f.step(pic));
    }
    out
}
