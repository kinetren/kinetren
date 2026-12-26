//! The value-axis curve of a passport row (color-curves D3, capability `plugins`): points of the
//! unit square, interpolated by a monotone cubic so the curve never overshoots its points — a
//! colour is never negative, a factor never past its points. A colour curve is NOT a keyframe
//! curve (`ParamCurve`, whose axis is the material tick): its axis is a VALUE, its home is the
//! slot's `extra` under the row's name, and its readers are the curve editor and a kernel's table
//! builder — which is why the ONE text lives here, below the model and the plugin families alike
//! (kt-model re-exports it as `kt_model::curve`). Everything is f64 and free of transcendentals:
//! the same points give the same bits on every machine (invariant 11).

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CurveShape {
    /// A tone curve: the first point holds `y = 0`, the last `y = 1`, and both slide along `x`.
    /// Left of the first point the curve is 0, right of the last 1 — the black and the white clip.
    Tone,
    /// An attribute curve: two points at `x = 0` and `x = 1`, their `y` free; past them the end
    /// value holds. The neutral is the line `y = 0.5` (a factor of 2y).
    Attribute,
    /// A cyclic curve: no ends, the points on the ring — the last's next is the first — and the
    /// interpolation is the same across the seam `x = 0 ≡ 1`, closed by the type.
    Ring,
}

impl CurveShape {
    /// The default points: a tone curve is the diagonal, an attribute curve and a cyclic curve are
    /// the neutral line `y = 0.5`. A curve without points in the file IS this (the slot keeps no
    /// field for a curve at its defaults).
    pub fn neutral(&self) -> Vec<[f64; 2]> {
        match self {
            CurveShape::Tone => vec![[0.0, 0.0], [1.0, 1.0]],
            CurveShape::Attribute | CurveShape::Ring => vec![[0.0, 0.5], [1.0, 0.5]],
        }
    }
}

/// The tone rows' names (color-curves D4): the four colour channels whose curve maps a code to a
/// code — their ends slide along `x` (the black and the white point), and the registry refuses a
/// cyclic row named as one of these. The curve editor takes the ends' axis and the default points
/// from the same list — one definition, not the editor's own (design D3).
pub const TONE_ROWS: [&str; 4] = ["luma", "red", "green", "blue"];

/// The row's shape: a cyclic curve is on the ring; a colour channel is a tone curve; any other is
/// an attribute curve (two points at `x` 0 and 1, their `y` free).
pub fn shape_of(name: &str, cyclic: bool) -> CurveShape {
    if cyclic {
        CurveShape::Ring
    } else if TONE_ROWS.contains(&name) {
        CurveShape::Tone
    } else {
        CurveShape::Attribute
    }
}

/// Sorted by `x`, no two points at one `x` (the later wins), every coordinate clamped to the
/// square. Non-finite points are dropped: the square has no room for them.
pub fn normalize(points: &[[f64; 2]]) -> Vec<[f64; 2]> {
    let mut pts: Vec<[f64; 2]> = points
        .iter()
        .filter(|p| p[0].is_finite() && p[1].is_finite())
        .map(|p| [p[0].clamp(0.0, 1.0), p[1].clamp(0.0, 1.0)])
        .collect();
    pts.sort_by(|a, b| a[0].total_cmp(&b[0]));
    // at one `x` the LATER point wins
    let mut out: Vec<[f64; 2]> = Vec::with_capacity(pts.len());
    for p in pts {
        match out.last_mut() {
            Some(l) if l[0] == p[0] => *l = p,
            _ => out.push(p),
        }
    }
    out
}

/// At most `max` points, the first and the last always kept: the extras are thinned from the
/// interior evenly (the editor refuses the 33rd point; this is the file's defence).
pub fn thin_to(points: &[[f64; 2]], max: usize) -> Vec<[f64; 2]> {
    let n = points.len();
    if n <= max || max < 2 || n < 2 {
        return points.to_vec();
    }
    let mut out = Vec::with_capacity(max);
    for k in 0..max {
        let i = if k == 0 { 0 } else if k == max - 1 { n - 1 } else { (k * (n - 1)) / (max - 1) };
        if out.last() == Some(&points[i]) {
            continue;
        }
        out.push(points[i]);
    }
    out
}

/// The value of the curve at `x`.
///
/// The interpolation is the monotone cubic Hermite of Fritsch–Carlson: the tangents come from the
/// secants, limited so the curve is monotone wherever the points are; at a local extremum the
/// tangent is 0. Through collinear points the curve is the line (the tangent equals the secant), so
/// a default curve evaluates to its line. An empty or one-point list gives the shape's flat value.
pub fn curve_at(shape: CurveShape, points: &[[f64; 2]], x: f64) -> f64 {
    let pts = normalize(points);
    let n = pts.len();
    if n == 0 {
        return match shape {
            CurveShape::Tone => 0.0,
            _ => 0.5,
        };
    }
    if n == 1 {
        return pts[0][1];
    }
    if x.is_nan() {
        return pts[0][1];
    }
    // the segment slopes; a ring's closing segment runs from the last point to the first one turn
    // further, so the seam's slope is the same arithmetic as any other's
    let closed = matches!(shape, CurveShape::Ring);
    let segs = if closed { n } else { n - 1 };
    let mut d = Vec::with_capacity(segs);
    for i in 0..segs {
        let a = pts[i];
        let b = pts[(i + 1) % n];
        let bx = if i + 1 == n { b[0] + 1.0 } else { b[0] };
        let h = bx - a[0];
        d.push(if h > 0.0 { (b[1] - a[1]) / h } else { 0.0 });
    }
    // the tangents at the points (Fritsch–Carlson: the mean of the neighbours' slopes, clamped to
    // three times the flatter one; at a sign change or at an end of the monotone run — 0)
    let mut m = vec![0.0f64; n];
    for i in 0..n {
        if !closed && i == 0 {
            m[0] = d[0];
            continue;
        }
        if !closed && i == n - 1 {
            m[i] = d[n - 2];
            continue;
        }
        let (dl, dr) = if closed { (d[(i + n - 1) % n], d[i % n]) } else { (d[i - 1], d[i]) };
        m[i] = if dl * dr <= 0.0 {
            0.0
        } else {
            let avg = (dl + dr) * 0.5;
            let lim = 3.0 * dl.abs().min(dr.abs());
            if avg.abs() <= lim {
                avg
            } else {
                lim.copysign(avg)
            }
        };
    }
    // where the value is read: a tone curve clips outside its ends' x, an attribute curve holds
    // its end value, a ring wraps
    let (x, seg) = match shape {
        CurveShape::Tone => {
            if x <= pts[0][0] {
                return 0.0;
            }
            if x >= pts[n - 1][0] {
                return 1.0;
            }
            let s = pts.partition_point(|p| p[0] <= x).saturating_sub(1).min(n - 2);
            (x, s)
        }
        CurveShape::Attribute => {
            if x <= pts[0][0] {
                return pts[0][1];
            }
            if x >= pts[n - 1][0] {
                return pts[n - 1][1];
            }
            let s = pts.partition_point(|p| p[0] <= x).saturating_sub(1).min(n - 2);
            (x, s)
        }
        CurveShape::Ring => {
            let w = x.rem_euclid(1.0);
            // the closing segment owns everything past the last point's x, 0 included
            let s = if w < pts[0][0] || w >= pts[n - 1][0] { n - 1 } else { pts.partition_point(|p| p[0] <= w).saturating_sub(1).min(n - 2) };
            (w, s)
        }
    };
    let a = pts[seg];
    let b = pts[(seg + 1) % n];
    let bx = if seg + 1 == n { b[0] + 1.0 } else { b[0] };
    let h = bx - a[0];
    if h <= 0.0 {
        return a[1];
    }
    // a ring's reading left of the first point is the closing segment one turn further: the
    // unwrapped parameter runs from the last point's x, so 0.001 over the seam is 1.001 in it
    let x = if matches!(shape, CurveShape::Ring) && seg == n - 1 && x < a[0] { x + 1.0 } else { x };
    let t = (x - a[0]) / h;
    let d = b[1] - a[1];
    // the tangent equals the secant on both ends of the segment: the points are collinear here,
    // and the curve IS the line — evaluated as the line, exactly (D3): the default two-point
    // curve is the identity row by row, not within an ulp. (The tangents were built from these
    // same slopes, so the comparison is the design's "the tangent equals the secant" in the bits.)
    let s = d / h;
    if m[seg] == s && m[(seg + 1) % n] == s {
        return a[1] + d * t;
    }
    // the Hermite basis, the tangents scaled into the segment's parameter
    let m0 = h * m[seg];
    let m1 = h * m[(seg + 1) % n];
    let t2 = t * t;
    let t3 = t2 * t;
    let h00 = 2.0 * t3 - 3.0 * t2 + 1.0;
    let h10 = t3 - 2.0 * t2 + t;
    let h01 = -2.0 * t3 + 3.0 * t2;
    let h11 = t3 - t2;
    h00 * a[1] + h10 * m0 + h01 * b[1] + h11 * m1
}
