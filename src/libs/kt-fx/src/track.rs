//! The matcher (point-tracker D3, built by wand-follow S1): a template of luma found again in the next frame.
//!
//! - The luma is integer Rec.709 and the pyramid integer (a 2× box per level, three levels), so the bytes the search
//!   reads are the same on every machine.
//! - The search is ZNCC (zero-mean normalized cross-correlation), coarse to fine: every position within the search
//!   radius at the top level, ±2 px at each level below, around the position found above.
//! - The peak is refined to a sub-pixel position by a parabola through it and its four neighbours; the confidence is the
//!   peak ZNCC × 100.
//! - A caller adapts the template (7/8 old + 1/8 new, integers) only when the confidence is at least `ADAPT_AT`.
//!
//! The sums are integers and one division per position is f64, so a run repeats its numbers on one machine and stays
//! within 0.01 px across machines (determinism-relaxed). Callers: the wand's follow pass (`wand_follow.rs`) and
//! point-tracker's runs.

/// Levels of the pyramid: the frame, half and quarter.
pub const LEVELS: usize = 3;
/// The confidence at which a template takes in the new picture.
pub const ADAPT_AT: f64 = 90.0;
/// A template or a picture narrower than this at a level is not searched there (the level is skipped).
const MIN_SIDE: usize = 6;

/// An integer luma picture.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Luma {
    pub w: usize,
    pub h: usize,
    pub px: Vec<u8>,
}

impl Luma {
    /// Rec.709 luma of RGB triples, `(13 933 R + 46 871 G + 4 732 B) >> 16`.
    pub fn from_rgb(w: usize, h: usize, rgb: impl Iterator<Item = [u8; 3]>) -> Luma {
        let px: Vec<u8> = rgb.map(|[r, g, b]| ((13_933 * r as u32 + 46_871 * g as u32 + 4_732 * b as u32) >> 16) as u8).collect();
        debug_assert_eq!(px.len(), w * h);
        Luma { w, h, px }
    }

    /// The same from tightly packed RGBA.
    pub fn from_rgba(w: usize, h: usize, rgba: &[u8]) -> Luma {
        Luma::from_rgb(w, h, rgba.chunks_exact(4).take(w * h).map(|p| [p[0], p[1], p[2]]))
    }

    /// Half the size by a 2×2 box mean (a lone last column or row averages what it has), rounded.
    pub fn half(&self) -> Luma {
        let (w, h) = (self.w.div_ceil(2).max(1), self.h.div_ceil(2).max(1));
        let mut px = vec![0u8; w * h];
        for y in 0..h {
            for x in 0..w {
                let (mut s, mut n) = (0u32, 0u32);
                for yy in 2 * y..(2 * y + 2).min(self.h) {
                    for xx in 2 * x..(2 * x + 2).min(self.w) {
                        s += self.px[yy * self.w + xx] as u32;
                        n += 1;
                    }
                }
                px[y * w + x] = ((s + n / 2) / n.max(1)) as u8;
            }
        }
        Luma { w, h, px }
    }

    /// The `w × h` window whose top-left is `(x0, y0)`, clamped into the picture.
    pub fn cut(&self, x0: isize, y0: isize, w: usize, h: usize) -> Luma {
        let x0 = x0.clamp(0, self.w.saturating_sub(w) as isize) as usize;
        let y0 = y0.clamp(0, self.h.saturating_sub(h) as isize) as usize;
        let (w, h) = (w.min(self.w), h.min(self.h));
        let mut px = Vec::with_capacity(w * h);
        for y in y0..y0 + h {
            px.extend_from_slice(&self.px[y * self.w + x0..y * self.w + x0 + w]);
        }
        Luma { w, h, px }
    }
}

/// A picture's levels: `[0]` the picture, each next half the one before.
#[derive(Clone, Debug)]
pub struct Pyramid {
    pub levels: Vec<Luma>,
}

impl Pyramid {
    pub fn new(base: Luma) -> Pyramid {
        let mut levels = vec![base];
        for _ in 1..LEVELS {
            let next = levels.last().unwrap().half();
            levels.push(next);
        }
        Pyramid { levels }
    }
}

/// What is searched for: the template's luma, the same pyramid's way, and optionally which of its pixels count (a
/// wand's region and its outline: the surroundings of a moving object are not part of what moves).
#[derive(Clone, Debug)]
pub struct Template {
    pub levels: Vec<Luma>,
    /// Per level, the pixels that count; `None` — all of them (point-tracker's feature box).
    pub mask: Option<Vec<Vec<bool>>>,
    /// Per level, the template's own sums over the counted pixels (Σt, Σt², n): the same at every search position, so
    /// computed once (spec-engine's M1 on S1).
    sums: Vec<(i64, i64, i64)>,
}

fn sums_of(t: &Luma, m: Option<&[bool]>) -> (i64, i64, i64) {
    let (mut st, mut st2, mut n) = (0i64, 0i64, 0i64);
    for (k, a) in t.px.iter().enumerate() {
        if m.is_some_and(|m| !m[k]) {
            continue;
        }
        let a = *a as i64;
        st += a;
        st2 += a * a;
        n += 1;
    }
    (st, st2, n)
}

/// A mask half the size: a coarse pixel counts when any of its fine ones does.
fn half_mask(m: &[bool], w: usize, h: usize) -> Vec<bool> {
    let (hw, hh) = (w.div_ceil(2).max(1), h.div_ceil(2).max(1));
    let mut out = vec![false; hw * hh];
    for y in 0..h {
        for x in 0..w {
            if m[y * w + x] {
                out[(y / 2) * hw + x / 2] = true;
            }
        }
    }
    out
}

impl Template {
    pub fn new(t: Luma) -> Template {
        let levels = Pyramid::new(t).levels;
        let sums = levels.iter().map(|l| sums_of(l, None)).collect();
        Template { levels, mask: None, sums }
    }

    /// A template whose `mask` (the size of `t`) names the pixels that count.
    pub fn masked(t: Luma, mask: Vec<bool>) -> Template {
        let levels = Pyramid::new(t).levels;
        let mut masks = vec![mask];
        for l in 1..levels.len() {
            let next = half_mask(masks.last().unwrap(), levels[l - 1].w, levels[l - 1].h);
            masks.push(next);
        }
        let sums = levels.iter().zip(&masks).map(|(l, m)| sums_of(l, Some(m))).collect();
        Template { levels, mask: Some(masks), sums }
    }

    pub fn w(&self) -> usize {
        self.levels[0].w
    }

    pub fn h(&self) -> usize {
        self.levels[0].h
    }

    /// Take in the picture where the template now stands: 7/8 old + 1/8 new, rounded, integers (point-tracker D3).
    pub fn adapt(&mut self, now: &Luma) {
        let base = &mut self.levels[0];
        if now.w != base.w || now.h != base.h {
            return;
        }
        for (o, n) in base.px.iter_mut().zip(&now.px) {
            *o = ((7 * *o as u32 + *n as u32 + 4) / 8) as u8;
        }
        let fresh = match self.mask.take() {
            Some(mut m) => Template::masked(base.clone(), std::mem::take(&mut m[0])),
            None => Template::new(base.clone()),
        };
        *self = fresh;
    }
}

/// A match: the template's top-left in the picture (sub-pixel) and the confidence (peak ZNCC × 100).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Found {
    pub x: f64,
    pub y: f64,
    pub conf: f64,
}

/// ZNCC of `t` against the picture window at top-left `(x, y)`: 0 when either side is flat, −∞ when the window leaves the
/// picture (never a best).
fn zncc(p: &Luma, t: &Luma, m: Option<&[bool]>, (st, st2, n): (i64, i64, i64), x: isize, y: isize) -> f64 {
    if x < 0 || y < 0 || x as usize + t.w > p.w || y as usize + t.h > p.h {
        return f64::NEG_INFINITY;
    }
    let (x, y) = (x as usize, y as usize);
    let (mut si, mut si2, mut sti) = (0i64, 0i64, 0i64);
    for ty in 0..t.h {
        let prow = &p.px[(y + ty) * p.w + x..(y + ty) * p.w + x + t.w];
        let trow = &t.px[ty * t.w..(ty + 1) * t.w];
        for (k, (a, b)) in trow.iter().zip(prow).enumerate() {
            if m.is_some_and(|m| !m[ty * t.w + k]) {
                continue;
            }
            let (a, b) = (*a as i64, *b as i64);
            si += b;
            si2 += b * b;
            sti += a * b;
        }
    }
    let vt = n * st2 - st * st;
    let vi = n * si2 - si * si;
    if vt <= 0 || vi <= 0 {
        return 0.0;
    }
    (n * sti - st * si) as f64 / ((vt as f64) * (vi as f64)).sqrt()
}

/// The best integer position of `t` in `p` within `r` of `(cx, cy)` (top-lefts), by scan order on ties.
fn best(p: &Luma, t: &Luma, m: Option<&[bool]>, sums: (i64, i64, i64), (cx, cy): (isize, isize), r: isize) -> Option<(isize, isize, f64)> {
    let mut out: Option<(isize, isize, f64)> = None;
    for y in cy - r..=cy + r {
        for x in cx - r..=cx + r {
            let v = zncc(p, t, m, sums, x, y);
            if v.is_finite() && out.is_none_or(|b| v > b.2) {
                out = Some((x, y, v));
            }
        }
    }
    out
}

/// The vertex offset of a parabola through (−1, a), (0, b), (1, c), within ±0.5.
fn vertex(a: f64, b: f64, c: f64) -> f64 {
    let d = a - 2.0 * b + c;
    if !a.is_finite() || !c.is_finite() || d >= 0.0 {
        return 0.0;
    }
    (0.5 * (a - c) / d).clamp(-0.5, 0.5)
}

/// Find `t` in `p` near the predicted top-left `pred`, within `r` px at the picture's size: coarse to fine over the
/// levels both have room for, then the parabola. `None` — the template does not fit the picture anywhere near.
pub fn step(p: &Pyramid, t: &Template, pred: (f64, f64), r: usize) -> Option<Found> {
    // the coarsest level both the picture and the template are searchable at
    let top = (0..LEVELS.min(p.levels.len()).min(t.levels.len()))
        .rev()
        .find(|&l| t.levels[l].w >= MIN_SIDE && t.levels[l].h >= MIN_SIDE)
        .unwrap_or(0);
    let scale = (1usize << top) as f64;
    let mut at = ((pred.0 / scale).round() as isize, (pred.1 / scale).round() as isize);
    let mut radius = (r as f64 / scale).ceil().max(1.0) as isize;
    for l in (0..=top).rev() {
        let m = t.mask.as_ref().map(|m| m[l].as_slice());
        let (x, y, _) = best(&p.levels[l], &t.levels[l], m, t.sums[l], at, radius)?;
        if l == 0 {
            at = (x, y);
            break;
        }
        at = (2 * x, 2 * y);
        radius = 2;
    }
    let (p0, t0, m0, s0) = (&p.levels[0], &t.levels[0], t.mask.as_ref().map(|m| m[0].as_slice()), t.sums[0]);
    let peak = zncc(p0, t0, m0, s0, at.0, at.1);
    if !peak.is_finite() {
        return None;
    }
    let dx = vertex(zncc(p0, t0, m0, s0, at.0 - 1, at.1), peak, zncc(p0, t0, m0, s0, at.0 + 1, at.1));
    let dy = vertex(zncc(p0, t0, m0, s0, at.0, at.1 - 1), peak, zncc(p0, t0, m0, s0, at.0, at.1 + 1));
    Some(Found { x: at.0 as f64 + dx, y: at.1 as f64 + dy, conf: peak * 100.0 })
}
