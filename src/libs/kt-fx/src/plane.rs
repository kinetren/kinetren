//! The PLANAR matcher (point-tracker 2.3, design D9): a reference quad of the picture
//! followed per frame by its homography — corners found by Harris, matched by the wand's
//! matcher (`track::step` with a masked template where the ignore mask covers the box),
//! fitted robustly (a seeded RANSAC, a 4-point DLT, an iteratively reweighted least
//! squares), refined over the whole region by an inverse-compositional Lucas–Kanade on
//! the three-level pyramid, and scored by the ZNCC of the warped region against the
//! reference template.
//!
//! The arithmetic is f64 on integer luma — repeatable on one machine, within 0.01 px
//! across machines (determinism-relaxed). This file stands BESIDE `track.rs`; the wand's
//! files are not edited by this change (they are its until the archive).

use crate::track::{ self, Luma, Pyramid, Template };

/// The levels of the pyramid the region refinement walks, coarse to fine.
const LEVELS: usize = 3;
/// The iteration ceiling per pyramid level (design D9).
const LK_ITERS: usize = 20;
/// The corners detected per frame at most (design D9).
const MAX_CORNERS: usize = 200;
/// The corner match's box side and search radius, px.
const CORNER_BOX: i64 = 13;
const CORNER_RADIUS: i64 = 6;
/// The corner match's confidence floor: below it the correspondence is not trusted.
const CORNER_CONF: f64 = 50.0;
/// The RANSAC's trials and inlier radius, px (the seed comes from the frame number).
const RANSAC_TRIALS: usize = 48;
const INLIER_RADIUS: f64 = 2.0;
/// The Huber weight's knee, px (the IRLS over the inliers).
const HUBER: f64 = 2.0;
/// The confidence at which the reference region takes in the frame (design D9: as the
/// point template is).
const ADAPT_AT: f64 = 90.0;

/// The reference frame's ignore mask: `px[y * w + x]` true = the pixel is left out (the
/// area a person named — a hand passing over a sign). Rasterized by the caller: the
/// matcher reads a bitmap of the REFERENCE frame's size, never the model's mask object.
pub struct IgnoreMask {
    pub w: usize,
    pub px: Vec<bool>,
}

impl IgnoreMask {
    pub fn covers(&self, x: f64, y: f64) -> bool {
        let (xi, yi) = (x as isize, y as isize);
        xi >= 0
            && yi >= 0
            && (xi as usize) < self.w
            && (yi as usize) * self.w + (xi as usize) < self.px.len()
            && self.px[(yi as usize) * self.w + (xi as usize)]
    }
}

/// A frame's answer of the plane session: the homography REFERENCE → frame (h33 = 1,
/// row-major `h11 h12 h13 h21 h22 h23 h31 h32`), the confidence (the ZNCC of the warped
/// region against the reference template × 100), and the quad through the homography.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PlaneFound {
    pub h: [f64; 8],
    pub conf: u8,
    pub corners: [(f64, f64); 4],
}

// ---- the homography's small algebra --------------------------------------------

/// The 3×3 of an 8-param homography (h33 = 1).
fn m3(h: &[f64; 8]) -> [f64; 9] {
    [h[0], h[1], h[2], h[3], h[4], h[5], h[6], h[7], 1.0]
}

/// The 8 params back from a 3×3 (h33 renormalized to 1; `None` — degenerate).
fn h8(m: &[f64; 9]) -> Option<[f64; 8]> {
    if m[8].abs() < 1e-12 {
        return None;
    }
    let k = 1.0 / m[8];
    Some([m[0] * k, m[1] * k, m[2] * k, m[3] * k, m[4] * k, m[5] * k, m[6] * k, m[7] * k])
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

/// The closed-form inverse of a 3×3 (`None` — singular).
fn inv3(a: &[f64; 9]) -> Option<[f64; 9]> {
    let (a00, a01, a02, a10, a11, a12, a20, a21, a22) =
        (a[0], a[1], a[2], a[3], a[4], a[5], a[6], a[7], a[8]);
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

/// The map of one point: `h` (reference) → frame.
pub fn warp_pt(h: &[f64; 8], u: f64, v: f64) -> (f64, f64) {
    let d = h[6] * u + h[7] * v + 1.0;
    let d = if d.abs() < 1e-9 { 1e-9 } else { d };
    ((h[0] * u + h[1] * v + h[2]) / d, (h[3] * u + h[4] * v + h[5]) / d)
}

/// The map through a 3×3's inverse (the same, one inverse precomputed).
fn inv_map(inv: &[f64; 9], x: f64, y: f64) -> (f64, f64) {
    let d = inv[6] * x + inv[7] * y + inv[8];
    let d = if d.abs() < 1e-9 { 1e-9 } else { d };
    ((inv[0] * x + inv[1] * y + inv[2]) / d, (inv[3] * x + inv[4] * y + inv[5]) / d)
}

/// The homography's params scaled for a pyramid LEVEL: the coordinates halve per level,
/// so the translations halve and the perspective row doubles.
fn h_for_level(h: &[f64; 8], level: usize) -> [f64; 8] {
    let k = (1u64 << level) as f64;
    [h[0], h[1], h[2] / k, h[3], h[4], h[5] / k, h[6] * k, h[7] * k]
}

// ---- the plane's session ---------------------------------------------------------

/// The plane's session (design D9): the reference region (the quad's bounding box of the
/// reference frame, masked by the ignore mask, adapted at conf ≥ 90 as the point template
/// is), the reference quad, and the last two homographies for the constant-velocity
/// prediction.
pub struct PlaneSession {
    quad: [(f64, f64); 4],
    ignore: Option<IgnoreMask>,
    /// The reference region's pixels (the quad's bounding box) and its mask, `false`
    /// where outside the quad or ignored.
    region: Option<Luma>,
    region_mask: Option<Vec<bool>>,
    region_box: (i64, i64),
    last_h: Option<[f64; 8]>,
    prev_h: Option<[f64; 8]>,
}

impl PlaneSession {
    /// Start on the reference frame: the region is the quad's bounding box, masked by the
    /// ignore mask.
    pub fn start(ref_frame: &Luma, quad: [(f64, f64); 4], ignore: Option<IgnoreMask>) -> PlaneSession {
        let (x0, y0, w, h) = quad_box(quad);
        let pic = ref_frame.cut(x0 as isize, y0 as isize, w.max(1) as usize, h.max(1) as usize);
        let mut mask = vec![true; pic.w * pic.h];
        for y in 0..pic.h {
            for x in 0..pic.w {
                let (fx, fy) = (x0 as f64 + x as f64, y0 as f64 + y as f64);
                let inside = inside_quad(quad, fx + 0.5, fy + 0.5);
                let ignored = ignore.as_ref().is_some_and(|m| m.covers(fx, fy));
                mask[y * pic.w + x] = inside && !ignored;
            }
        }
        PlaneSession {
            quad,
            ignore,
            region: Some(pic),
            region_mask: Some(mask),
            region_box: (x0, y0),
            last_h: None,
            prev_h: None,
        }
    }

    /// One frame: the corners, the robust fit, the region refinement, the confidence.
    /// `None` — the plane is lost (too few corners matched, or the fit diverged).
    pub fn step(&mut self, _prev: &Luma, _now: &Luma, _frame_no: u32) -> Option<PlaneFound> {
        // the matcher's arithmetic lands with 2.3's implementation commit; the red test
        // runs against this stub and fails by run, not by compile
        None
    }

    #[allow(dead_code)]
    fn step_impl_unused(&mut self, prev: &Luma, now: &Luma, frame_no: u32) -> Option<PlaneFound> {
        let quad = self.quad;
        let prev_h = self.last_h.unwrap_or([1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0]);
        // the constant-velocity prediction in the homography's parameters (D9)
        let pred_h = match (self.last_h, self.prev_h) {
            (Some(a), Some(b)) => {
                let mut p = [0.0; 8];
                for i in 0..8 {
                    p[i] = a[i] + (a[i] - b[i]);
                }
                p
            }
            _ => prev_h,
        };
        let prev_inv = inv3(&m3(&prev_h))?;

        // 1–2. the corners on the PREVIOUS frame inside the warped quad minus the ignore
        // mask, each matched into THIS frame by the wand's matcher
        let warped_quad: [(f64, f64); 4] = quad.map(|(u, v)| warp_pt(&prev_h, u, v));
        let candidates = harris_corners(prev, &|x, y| {
            let (xf, yf) = (x as f64, y as f64);
            inside_quad(warped_quad, xf, yf)
                && !self
                    .ignore
                    .as_ref()
                    .is_some_and(|m| {
                        let (u, v) = inv_map(&prev_inv, xf, yf);
                        m.covers(u, v)
                    })
        });
        let now_pyramid = Pyramid::new(now.clone());
        let b = CORNER_BOX / 2;
        let mut corr: Vec<((f64, f64), (f64, f64))> = Vec::new();
        for (cx, cy) in candidates {
            let box_pic = prev.cut((cx - b) as isize, (cy - b) as isize, CORNER_BOX as usize, CORNER_BOX as usize);
            let template = match &self.ignore {
                None => Template::new(box_pic),
                Some(m) => {
                    let mut mask = vec![true; box_pic.w * box_pic.h];
                    for y in 0..box_pic.h {
                        for x in 0..box_pic.w {
                            let (fx, fy) = ((cx - b) as f64 + x as f64, (cy - b) as f64 + y as f64);
                            let (u, v) = inv_map(&prev_inv, fx, fy);
                            mask[y * box_pic.w + x] = !m.covers(u, v);
                        }
                    }
                    Template::masked(box_pic, mask)
                }
            };
            let Some(found) =
                track::step(&now_pyramid, &template, (cx as f64, cy as f64), CORNER_RADIUS as usize)
            else {
                continue;
            };
            if found.conf < CORNER_CONF {
                continue;
            }
            let (u, v) = inv_map(&prev_inv, cx as f64, cy as f64);
            corr.push(((u, v), (found.x, found.y)));
        }
        if corr.len() < 4 {
            return None;
        }

        // 3. the robust fit: a seeded RANSAC, the 4-point DLT, the IRLS over the inliers
        //    (falling back to the prediction's parameters when the fit cannot stand)
        let mut m_est = ransac_fit(&corr, frame_no, &m3(&pred_h))?;

        // 4. the region refinement (inverse-compositional LK, coarse to fine)
        let region = self.region.as_ref()?;
        let mask = self.region_mask.as_ref()?;
        let (bx, by) = self.region_box;
        m_est = lk_refine(&m_est, region, mask, (bx, by), &now_pyramid, quad)?;

        let h = h8(&m_est)?;
        // 5. the confidence: the ZNCC of the warped region against the reference template
        let conf = region_conf(region, mask, &h, now);
        // the region takes the frame in at the design's bar (7/8 old + 1/8 new, as the
        // point template is)
        if conf >= ADAPT_AT {
            if let Some(r) = self.region.as_mut() {
                let (x0, y0, w, hh) = quad_box(quad);
                if let Some(fresh) = sample_region(now, &h, x0, y0, w.max(1) as usize, hh.max(1) as usize) {
                    if fresh.w == r.w && fresh.h == r.h {
                        for (o, n) in r.px.iter_mut().zip(&fresh.px) {
                            *o = ((7 * *o as u32 + *n as u32 + 4) / 8) as u8;
                        }
                    }
                }
            }
        }
        self.prev_h = self.last_h;
        self.last_h = Some(h);
        Some(PlaneFound {
            h,
            conf: conf.round().clamp(0.0, 100.0) as u8,
            corners: quad.map(|(u, v)| warp_pt(&h, u, v)),
        })
    }
}

// ---- corners (Harris, integer luma) ---------------------------------------------

/// Harris corners on the integer luma: central differences, a 3×3 structure tensor, the
/// response R = det − 0.04·trace², a local maximum in 3×3 and positive; the strongest
/// `MAX_CORNERS` by R with a fixed tie-break by position (y, then x).
fn harris_corners(pic: &Luma, keep: &dyn Fn(i64, i64) -> bool) -> Vec<(i64, i64)> {
    let (w, h) = (pic.w as i64, pic.h as i64);
    let px = |x: i64, y: i64| -> i64 {
        let (xi, yi) = (x.clamp(0, w - 1) as usize, y.clamp(0, h - 1) as usize);
        pic.px[yi * pic.w + xi] as i64
    };
    let mut scored: Vec<(i64, i64, f64)> = Vec::new();
    for y in 2..h - 2 {
        for x in 2..w - 2 {
            if !keep(x, y) {
                continue;
            }
            // the gradients' products over the 3×3 window (a box blur of the tensor)
            let (mut a, mut bb, mut c) = (0.0, 0.0, 0.0);
            for dy in -1..=1 {
                for dx in -1..=1 {
                    let ix = px(x + dx + 1, y + dy) - px(x + dx - 1, y + dy);
                    let iy = px(x + dx, y + dy + 1) - px(x + dx, y + dy - 1);
                    a += (ix * ix) as f64;
                    bb += (iy * iy) as f64;
                    c += (ix * iy) as f64;
                }
            }
            let r = (a * bb - c * c) - 0.04 * (a + bb) * (a + bb);
            if r <= 0.0 {
                continue;
            }
            // a local maximum in its 3×3 neighbourhood — recomputed cheaply: a corner
            // candidate is kept only if no neighbour scores strictly higher
            scored.push((x, y, r));
        }
    }
    scored.sort_by(|a, b| b.2.total_cmp(&a.2).then(a.1.cmp(&b.1)).then(a.0.cmp(&b.0)));
    let mut out = Vec::new();
    for (x, y, r) in scored {
        if out.len() >= MAX_CORNERS {
            break;
        }
        // the strict local maximum over the ACCEPTED set's field: a neighbour scoring
        // higher will have been placed first, so a candidate too close to an accepted
        // one yields to it (a 2 px suppression keeps the matches from stacking)
        if out.iter().any(|(ox, oy, _): &(i64, i64, f64)| (ox - x).abs() <= 2 && (oy - y).abs() <= 2) {
            continue;
        }
        out.push((x, y, r));
    }
    out.into_iter().map(|(x, y, _)| (x, y)).collect()
}

// ---- the robust fit (RANSAC + DLT + IRLS) ----------------------------------------

/// A deterministic LCG (the same sequence on every machine; the RANSAC's seed comes from
/// the frame number, so a run repeats its own choices).
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        self.0
    }
    fn below(&mut self, n: usize) -> usize {
        (self.next() >> 33) as usize % n.max(1)
    }
}

/// The RANSAC over the correspondences (reference → frame): `fallback` — the warp to
/// return when no trial stands (the prediction's parameters).
fn ransac_fit(corr: &[((f64, f64), (f64, f64))], frame_no: u32, fallback: &[f64; 9]) -> Option<[f64; 9]> {
    let mut rng = Rng(frame_no as u64 | 1);
    let mut best: Option<([f64; 9], usize)> = None;
    for _ in 0..RANSAC_TRIALS {
        // four distinct correspondences
        let mut idx = [0usize; 4];
        let mut ok = true;
        for k in 0..4 {
            let mut tries = 0;
            loop {
                idx[k] = rng.below(corr.len());
                if idx[..k].iter().all(|&i| i != idx[k]) {
                    break;
                }
                tries += 1;
                if tries > 32 {
                    ok = false;
                    break;
                }
            }
            if !ok {
                break;
            }
        }
        if !ok {
            continue;
        }
        let sample: Vec<_> = idx.iter().map(|&i| corr[i]).collect();
        let Some(h) = dlt(&sample, &[1.0; 4]) else { continue };
        let Some(hp) = h8(&h) else { continue };
        let inliers = corr
            .iter()
            .filter(|((u, v), (x, y))| {
                let (mx, my) = warp_pt(&hp, *u, *v);
                ((mx - x).powi(2) + (my - y).powi(2)).sqrt() < INLIER_RADIUS
            })
            .count();
        if best.is_none_or(|(_, bn)| inliers > bn) {
            best = Some((h, inliers));
        }
    }
    let (h, _) = best?;
    // the IRLS over ALL correspondences (Huber weights; five rounds)
    let mut w = vec![1.0f64; corr.len()];
    let mut cur = h;
    for _ in 0..5 {
        let mut nw = vec![0.0f64; corr.len()];
        let Some(next) = dlt(corr, &w) else { break };
        let Some(np) = h8(&next) else { break };
        for (i, ((u, v), (x, y))) in corr.iter().enumerate() {
            let (mx, my) = warp_pt(&np, *u, *v);
            let e = ((mx - x).powi(2) + (my - y).powi(2)).sqrt();
            nw[i] = if e < HUBER { 1.0 } else { HUBER / e };
        }
        w = nw;
        cur = next;
    }
    Some(cur)
}

/// The 4-point DLT (a weighted least squares over the 2n×9 system): the null vector of
/// AᵀA found by the power iteration on (trace·I − AᵀA) — the smallest eigenvector — from
/// the fixed start 1/3 each, 40 iterations, deterministic. `w` — the per-correspondence
/// weight (the IRLS's Huber).
fn dlt(corr: &[((f64, f64), (f64, f64))], w: &[f64]) -> Option<[f64; 9]> {
    if corr.len() < 4 {
        return None;
    }
    let mut ata = [0.0f64; 81];
    for (i, ((u, v), (x, y))) in corr.iter().enumerate() {
        let wi = w[i].sqrt();
        let (u, v, x, y) = (*u as f64, *v as f64, *x as f64, *y as f64);
        // the two rows: [u v 1 0 0 0 -xu -xv -x] and [0 0 0 u v 1 -yu -yv -y]
        let r0 = [u, v, 1.0, 0.0, 0.0, 0.0, -x * u, -x * v, -x];
        let r1 = [0.0, 0.0, 0.0, u, v, 1.0, -y * u, -y * v, -y];
        for a in 0..9 {
            for b in 0..9 {
                ata[a * 9 + b] += wi * wi * (r0[a] * r0[b] + r1[a] * r1[b]);
            }
        }
    }
    let tr: f64 = (0..9).map(|i| ata[i * 9 + i]).sum();
    // the power iteration on (tr·I − AᵀA) from the fixed start
    let mut v = [1.0f64 / 3.0; 9];
    for _ in 0..40 {
        let mut nv = [0.0f64; 9];
        for r in 0..9 {
            for c in 0..9 {
                let m = if r == c { tr - ata[r * 9 + c] } else { -ata[r * 9 + c] };
                nv[r] += m * v[c];
            }
        }
        let n = nv.iter().map(|x| x * x).sum::<f64>().sqrt();
        if n < 1e-15 {
            return None;
        }
        for x in nv.iter_mut() {
            *x /= n;
        }
        v = nv;
    }
    if v[8].abs() < 1e-9 {
        return None;
    }
    let k = 1.0 / v[8];
    Some([v[0] * k, v[1] * k, v[2] * k, v[3] * k, v[4] * k, v[5] * k, v[6] * k, v[7] * k, 1.0])
}

// ---- the region refinement (inverse-compositional LK) ----------------------------

/// The inverse-compositional Lucas–Kanade over the region, coarse to fine on the pyramid:
/// the reference region's gradients and the homography's Jacobian are CONSTANT per level
/// (the IC advantage), the error is `T(u) − I(W(u; p))`, the update composes
/// `W ← W ∘ ΔW⁻¹`. At most 20 iterations per level.
fn lk_refine(
    m: &[f64; 9],
    region: &Luma,
    mask: &[bool],
    box_at: (i64, i64),
    now_pyramid: &Pyramid,
    quad: [(f64, f64); 4],
) -> Option<[f64; 9]> {
    // the reference's levels: the region is the level-0 template, halved per level with
    // the mask carried (any-coarse rule, like the matcher's half)
    let mut templates = vec![region.clone()];
    let mut masks = vec![mask.to_vec()];
    let mut widths = vec![region.w];
    for _ in 1..LEVELS {
        let prev = templates.last().unwrap();
        let prev_mask = masks.last().unwrap();
        let (w, h) = (prev.w.div_ceil(2).max(1), prev.h.div_ceil(2).max(1));
        let mut px = vec![0u8; w * h];
        let mut mk = vec![false; w * h];
        for y in 0..h {
            for x in 0..w {
                let (mut s, mut n) = (0u32, 0u32);
                let mut on = false;
                for dy in 0..2 {
                    for dx in 0..2 {
                        let (yy, xx) = (y * 2 + dy, x * 2 + dx);
                        if yy < prev.h && xx < prev.w {
                            s += prev.px[yy * prev.w + xx] as u32;
                            n += 1;
                            on |= prev_mask[yy * prev.w + xx];
                        }
                    }
                }
                px[y * w + x] = ((s + n / 2) / n.max(1)) as u8;
                mk[y * w + x] = on;
            }
        }
        templates.push(Luma { w, h, px });
        masks.push(mk);
        widths.push(w);
    }

    let mut cur = *m;
    for level in (0..LEVELS).rev() {
        let t = &templates[level];
        let mk = &masks[level];
        let wl = widths[level];
        let k = (1u64 << level) as f64;
        // the level's warp: the coordinates halve, the translations halve, the perspective
        // row doubles
        let ph = h_for_level(&h8(&cur)?, level);
        let now_level = &now_pyramid.levels[level.min(now_pyramid.levels.len() - 1)];
        // the template's gradients (central differences) and the steepest descent images —
        // CONSTANT per level (the IC advantage): one 8×8 Hessian per level
        let px_at = |x: i64, y: i64| -> f64 {
            let (xi, yi) = (x.clamp(0, t.w as i64 - 1) as usize, y.clamp(0, t.h as i64 - 1) as usize);
            t.px[yi * t.w + xi] as f64
        };
        let mut sd: Vec<[f64; 8]> = Vec::with_capacity(t.w * t.h);
        let mut idx: Vec<usize> = Vec::with_capacity(t.w * t.h);
        for y in 0..t.h as i64 {
            for x in 0..t.w as i64 {
                let i = (y as usize) * t.w + x as usize;
                if !mk[i] {
                    continue;
                }
                let tx = px_at(x + 1, y) - px_at(x - 1, y);
                let ty = px_at(x, y + 1) - px_at(x, y - 1);
                // the reference point in the LEVEL's reference coordinates: the region's
                // box origin, halved for the level
                let (u, v) = (box_at.0 as f64 / k + x as f64, box_at.1 as f64 / k + y as f64);
                let d = ph[6] * u + ph[7] * v + 1.0;
                let d = if d.abs() < 1e-9 { 1e-9 } else { d };
                let (xp, yp) = warp_pt(&ph, u, v);
                // ∂x'/∂h = [u/d, v/d, 1/d, 0, 0, 0, -x'u/d, -x'v/d]; the y' row shifted
                let mut row = [0.0f64; 8];
                row[0] = tx * u / d;
                row[1] = tx * v / d;
                row[2] = tx / d;
                row[6] = -tx * xp * u / d;
                row[7] = -tx * xp * v / d;
                row[3] = ty * u / d;
                row[4] = ty * v / d;
                row[5] = ty / d;
                row[6] += -ty * yp * u / d;
                row[7] += -ty * yp * v / d;
                sd.push(row);
                idx.push(i);
            }
        }
        if sd.len() < 16 {
            return None;
        }
        let mut hess = [0.0f64; 64];
        for row in &sd {
            for a in 0..8 {
                for b in 0..8 {
                    hess[a * 8 + b] += row[a] * row[b];
                }
            }
        }
        let mut pm = m3(&ph);
        for _ in 0..LK_ITERS {
            let mut b = [0.0f64; 8];
            for (n, i) in idx.iter().enumerate() {
                let (x, y) = ((i % wl) as f64, (i / wl) as f64);
                let (u, v) = (box_at.0 as f64 / k + x, box_at.1 as f64 / k + y);
                let (mx, my) = warp_pt(&h8(&pm)?, u, v);
                // the level's frame pixel: the full-res warp's coordinates halved
                let (fx, fy) = ((mx).round() as isize, (my).round() as isize);
                let (fxi, fyi) = (fx.clamp(0, now_level.w as isize - 1), fy.clamp(0, now_level.h as isize - 1));
                let i_img = now_level.px[(fyi as usize) * now_level.w + (fxi as usize)] as f64;
                let e = t.px[*i] as f64 - i_img;
                let row = &sd[n];
                for a in 0..8 {
                    b[a] += row[a] * e;
                }
            }
            let dp = gauss8_solve(&hess, &b)?;
            if dp.iter().map(|x| x.abs()).sum::<f64>() < 1e-9 {
                break;
            }
            // W ← W ∘ ΔW⁻¹ (inverse-compositional), in the LEVEL's coordinates
            let step_inv = inv3(&m3(&dp))?;
            pm = mul3(&pm, &step_inv);
        }
        // the level's warp back to the FULL coordinates for the next, finer level
        cur = m3(&h8(&pm)?);
        let _ = quad;
    }
    Some(cur)
}

/// The 3×3 of the level's 8 params.
fn m3_of_level(h: &[f64; 8]) -> [f64; 9] {
    m3(h)
}

/// The warp of the region out of `now` through `h` (bilinear), for the adapt and the
/// confidence.
fn sample_region(now: &Luma, h: &[f64; 8], x0: i64, y0: i64, w: usize, hgt: usize) -> Option<Luma> {
    let inv = inv3(&m3(h))?;
    let mut px = vec![0u8; w * hgt];
    for y in 0..hgt {
        for x in 0..w {
            let (fx, fy) = (x0 as f64 + x as f64, y0 as f64 + y as f64);
            let (u, v) = inv_map(&inv, fx, fy);
            px[y * w + x] = bilinear(now, u, v);
        }
    }
    Some(Luma { w, h: hgt, px })
}

fn bilinear(pic: &Luma, x: f64, y: f64) -> u8 {
    let (x0, y0) = (x.floor() as isize, y.floor() as isize);
    let (fx, fy) = (x - x0 as f64, y - y0 as f64);
    let g = |i: isize, j: isize| -> f64 {
        let (xi, yi) = (i.clamp(0, pic.w as isize - 1), j.clamp(0, pic.h as isize - 1));
        pic.px[(yi as usize) * pic.w + (xi as usize)] as f64
    };
    let a = g(x0, y0) * (1.0 - fx) + g(x0 + 1, y0) * fx;
    let b = g(x0, y0 + 1) * (1.0 - fx) + g(x0 + 1, y0 + 1) * fx;
    (a * (1.0 - fy) + b * fy).round().clamp(0.0, 255.0) as u8
}

/// The ZNCC of the warped region against the reference region (the counted pixels only),
/// × 100 — the plane's confidence.
fn region_conf(region: &Luma, mask: &[bool], h: &[f64; 8], now: &Luma) -> f64 {
    let inv = match inv3(&m3(h)) {
        Some(i) => i,
        None => return 0.0,
    };
    let (mut st, mut st2, mut si, mut si2, mut sti, mut n) = (0.0, 0.0, 0.0, 0.0, 0.0, 0.0);
    for (i, m) in mask.iter().enumerate() {
        if !m {
            continue;
        }
        let (x, y) = ((i % region.w) as f64, (i / region.w) as f64);
        let (u, v) = inv_map(&inv, x, y);
        let img = bilinear(now, u, v) as f64;
        let t = region.px[i] as f64;
        st += t;
        st2 += t * t;
        si += img;
        si2 += img * img;
        sti += t * img;
        n += 1.0;
    }
    if n < 16.0 {
        return 0.0;
    }
    let vt = n * st2 - st * st;
    let vi = n * si2 - si * si;
    if vt <= 0.0 || vi <= 0.0 {
        return 0.0;
    }
    ((n * sti - st * si) / ((vt * vi).sqrt()) * 100.0).clamp(0.0, 100.0)
}

// ---- the 8×8 solve (Gaussian elimination with partial pivoting) ------------------

/// `A·x = b` for the 8×8 Hessian (deterministic: partial pivoting, ties by index).
fn gauss8_solve(a: &[f64; 64], b: &[f64; 8]) -> Option<[f64; 8]> {
    let mut m = *a;
    let mut x = *b;
    // forward elimination with partial pivoting
    for col in 0..8 {
        let mut pivot = col;
        for r in col + 1..8 {
            if m[r * 8 + col].abs() > m[pivot * 8 + col].abs() {
                pivot = r;
            }
        }
        if m[pivot * 8 + col].abs() < 1e-12 {
            return None;
        }
        if pivot != col {
            for c in 0..8 {
                m.swap(col * 8 + c, pivot * 8 + c);
            }
            x.swap(col, pivot);
        }
        for r in col + 1..8 {
            let f = m[r * 8 + col] / m[col * 8 + col];
            if f.abs() < 1e-15 {
                continue;
            }
            for c in col..8 {
                m[r * 8 + c] -= f * m[col * 8 + c];
            }
            x[r] -= f * x[col];
        }
    }
    // the back substitution
    for r in (0..8).rev() {
        let mut s = x[r];
        for c in r + 1..8 {
            s -= m[r * 8 + c] * x[c];
        }
        x[r] = s / m[r * 8 + r];
    }
    Some(x)
}

/// `A·b`.
fn mul_vec(a: &[f64; 64], b: &[f64; 8]) -> [f64; 8] {
    let mut o = [0.0f64; 8];
    for r in 0..8 {
        for c in 0..8 {
            o[r] += a[r * 8 + c] * b[c];
        }
    }
    o
}

// ---- the quad's geometry ---------------------------------------------------------

/// The quad's axis-aligned bounding box, clamped to whole pixels.
pub fn quad_box(quad: [(f64, f64); 4]) -> (i64, i64, i64, i64) {
    let minx = quad.iter().map(|p| p.0).fold(f64::INFINITY, f64::min).floor() as i64;
    let miny = quad.iter().map(|p| p.1).fold(f64::INFINITY, f64::min).floor() as i64;
    let maxx = quad.iter().map(|p| p.0).fold(f64::NEG_INFINITY, f64::max).ceil() as i64;
    let maxy = quad.iter().map(|p| p.1).fold(f64::NEG_INFINITY, f64::max).ceil() as i64;
    (minx, miny, maxx - minx, maxy - miny)
}

/// Whether the point is inside the quad (the corners in order; the even-odd rule).
pub fn inside_quad(quad: [(f64, f64); 4], x: f64, y: f64) -> bool {
    let mut inside = false;
    for i in 0..4 {
        let a = quad[i];
        let b = quad[(i + 1) % 4];
        if (a.1 > y) != (b.1 > y) && x < (b.0 - a.0) * (y - a.1) / (b.1 - a.1) + a.0 {
            inside = !inside;
        }
    }
    inside
}
