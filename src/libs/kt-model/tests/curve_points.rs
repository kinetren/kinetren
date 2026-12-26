//! t4916 (color-curves, capability `plugins`): the model's value-axis curve — a monotone cubic
//! through the points (Fritsch–Carlson), so the curve never overshoots its points and a colour is
//! never negative; through collinear points the curve is the line; the three end forms of design
//! D3: a tone curve's ends slide along `x` with the curve clipped at 0 and 1, an attribute curve's
//! ends stand at `x` 0 and 1 and hold their `y` past them, a cyclic curve runs on the ring and the
//! seam at `x` 0 ≡ 1 is closed by the type.

use kt_model::curve::{curve_at, normalize, thin_to, CurveShape};

/// The samples of a curve over the 256 codes a table reads (the change's D4), plus the ends.
fn samples256(shape: CurveShape, pts: &[[f64; 2]]) -> Vec<f64> {
    (0..=256).map(|c| curve_at(shape, pts, c as f64 / 255.0)).collect()
}

/// t4916 (color-curves): the interpolation's four holds — the line through collinear points, the
/// monotone between monotone points, no overshoot at an extremum, and the three end forms.
#[test]
fn t4916_the_monotone_cubic_and_the_three_end_forms() {
    // the default tone curve is the identity: the diagonal, row by row
    let id = [[0.0, 0.0], [1.0, 1.0]];
    for (c, &y) in samples256(CurveShape::Tone, &id).iter().enumerate() {
        let want = (c.min(255)) as f64 / 255.0;
        assert!((y - want).abs() < 1e-12, "code {c}: {y} against {want}");
    }

    // through collinear points the curve is the line (the tangent equals the secant) — points
    // that are collinear in the f64 bits, so the secant is one value everywhere
    let line = [[0.0, 0.0], [0.5, 0.5], [1.0, 1.0]];
    for (c, &y) in samples256(CurveShape::Attribute, &line).iter().enumerate() {
        let x = c.min(255) as f64 / 255.0;
        assert!((y - x).abs() < 1e-12, "code {c}: {y} against {x}");
    }

    // the S-curve of the change's first variant: monotone between monotone points
    let s_curve = [[0.0, 0.0], [0.25, 0.2], [0.75, 0.8], [1.0, 1.0]];
    let ys = samples256(CurveShape::Tone, &s_curve);
    for w in ys.windows(2) {
        assert!(w[1] >= w[0], "the S-curve fell back: {ys:?}");
    }
    // and it passes through its points
    for p in s_curve {
        let y = curve_at(CurveShape::Tone, &s_curve, p[0]);
        assert!((y - p[1]).abs() < 1e-12, "at {}: {y} against {}", p[0], p[1]);
    }

    // no overshoot at an extremum: the tangent is 0 there and the curve stays within its points
    let hill = [[0.0, 0.0], [0.5, 1.0], [1.0, 0.0]];
    let ys = samples256(CurveShape::Attribute, &hill);
    assert!(ys.iter().all(|&y| (0.0..=1.0).contains(&y)), "the hill overshot: {ys:?}");
    assert!((curve_at(CurveShape::Attribute, &hill, 0.5) - 1.0).abs() < 1e-12, "the hill's top");
    for w in ys[..129].windows(2) {
        assert!(w[1] >= w[0], "the hill's rise fell back: {ys:?}");
    }
    for w in ys[128..].windows(2) {
        assert!(w[1] <= w[0], "the hill's fall rose back: {ys:?}");
    }

    // the ends of a tone curve slide along x: the same y at another x, and the clip at 0 and 1
    let wide = [[0.25, 0.0], [0.75, 1.0]];
    assert_eq!(curve_at(CurveShape::Tone, &wide, 0.1), 0.0, "left of the black point");
    assert_eq!(curve_at(CurveShape::Tone, &wide, 0.9), 1.0, "right of the white point");
    assert!((curve_at(CurveShape::Tone, &wide, 0.5) - 0.5).abs() < 1e-12);
    let narrow = [[0.4, 0.0], [0.6, 1.0]];
    assert_eq!(curve_at(CurveShape::Tone, &narrow, 0.2), 0.0);
    assert_eq!(curve_at(CurveShape::Tone, &narrow, 0.8), 1.0);
    assert!((curve_at(CurveShape::Tone, &narrow, 0.5) - 0.5).abs() < 1e-12, "the middle is the middle");

    // the ends of an attribute curve stand at x 0 and 1 and hold their y past them
    let attr = [[0.0, 0.2], [1.0, 0.8]];
    assert_eq!(curve_at(CurveShape::Attribute, &attr, -0.1), 0.2, "past the left end");
    assert_eq!(curve_at(CurveShape::Attribute, &attr, 1.1), 0.8, "past the right end");

    // a cyclic curve runs on the ring: the seam at x 0 ≡ 1 is closed
    let ring = [[0.0, 0.5], [1.0, 0.5]];
    for c in 0..=255 {
        let y = curve_at(CurveShape::Ring, &ring, c as f64 / 255.0);
        assert!((y - 0.5).abs() < 1e-12, "the neutral ring at {c}: {y}");
    }
    // the bump whose centre is at 0.99 (video-fx's seam scenario): one bump, continuous at the seam,
    // monotone on each side of the centre
    let bump = [[0.09, 0.5], [0.89, 0.5], [0.99, 0.7]];
    let at = |x: f64| curve_at(CurveShape::Ring, &bump, x);
    assert_eq!(at(1.0).to_bits(), at(0.0).to_bits(), "the seam is closed");
    assert!((at(0.999) - at(0.001)).abs() < 0.02, "the bump is one across the seam");
    let rise: Vec<f64> = (89..=99).map(|c| at(c as f64 / 100.0)).collect();
    for w in rise.windows(2) {
        assert!(w[1] >= w[0], "the bump's rise fell back: {rise:?}");
    }
    let fall: Vec<f64> = (0..=9).map(|c| at(c as f64 / 100.0)).collect();
    for w in fall.windows(2) {
        assert!(w[1] <= w[0], "the bump's fall rose back: {fall:?}");
    }

    // normalization: sorted by x, deduplicated (the later wins), clamped to the square
    let got = normalize(&[[0.5, 1.0], [0.0, 0.0], [2.0, -1.0], [0.25, 0.5], [0.25, 0.4]]);
    assert_eq!(got, vec![[0.0, 0.0], [0.25, 0.4], [0.5, 1.0], [1.0, 0.0]]);

    // thinning keeps the ends: 40 points become the ceiling's worth, first and last in place
    let many: Vec<[f64; 2]> = (0..40).map(|i| [i as f64 / 39.0, (i as f64 / 39.0) * 0.5]).collect();
    let got = thin_to(&many, kt_plugin_api::MAX_CURVE_POINTS);
    assert_eq!(got.len(), kt_plugin_api::MAX_CURVE_POINTS);
    assert_eq!(got[0], many[0]);
    assert_eq!(got[got.len() - 1], many[many.len() - 1]);
    assert_eq!(thin_to(&many, 4).len(), 4, "thinning to a smaller ceiling");
}
