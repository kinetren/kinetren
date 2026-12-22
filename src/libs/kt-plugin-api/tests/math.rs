//! t4181 (determinism-relaxed D3): `kt_plugin_api::math` forwards to `std`, the platform's libm, and stays
//! within its class of the former frozen functions (the `libm` crate; an `f32` one was its `f64` function
//! rounded once) on a sweep of the ranges the kernels use. An accuracy floor, not a bit rule: a platform
//! libm that is wrong is caught, one that rounds a last bit differently is not. It replaces t1065 (one ulp
//! of glibc, 200 000 points a function), t1982 and t2682 (the cheaper forms to the bit on every float).
//!
//! The classes (found-defects 1191, the Windows job under wine): two ulps of the result everywhere; the
//! periodic `sin`, `cos` and `sincos` in the lesser of the result's ulps and the ulps of 1.0, the size of
//! their range — near a zero of the function a last bit of the argument reduction is thousands of ulps of a
//! result that is almost zero, and away from the zeros the result's own ulps stay the measure; `pow(10, x)` on
//! Windows at 700, twice what it measured — the wine stand's CRT (found-defects 1191) and the real runner's
//! UCRT alike (859): its `pow` is its own C, 350 ulps at the worst there. `pow(2, x)` keeps two everywhere:
//! 1 ulp at its worst on both of them (found-defects 859).

use kt_plugin_api::math;

/// The distance in ulps of two finite floats of one sign class; equal NaNs and infinities are 0.
fn ulps32(a: f32, b: f32) -> u64 {
    if a.is_nan() && b.is_nan() || a == b {
        return 0;
    }
    let key = |x: f32| {
        let i = x.to_bits() as i32;
        if i < 0 { i64::from(i32::MIN) - i64::from(i) } else { i64::from(i) }
    };
    key(a).abs_diff(key(b))
}

fn ulps64(a: f64, b: f64) -> u64 {
    if a.is_nan() && b.is_nan() || a == b {
        return 0;
    }
    let key = |x: f64| {
        let i = x.to_bits() as i64;
        if i < 0 { i128::from(i64::MIN) - i128::from(i) } else { i128::from(i) }
    };
    key(a).abs_diff(key(b)) as u64
}

/// Two results of a periodic function (range −1..1) in ulps of 1.0: the error of a result near a zero of
/// the function is absolute, and in ulps of that result it is thousands (wine's sin at 2.5e4 rad: 9594).
fn ulps_of_one(a: f64, b: f64) -> u64 {
    if a.is_nan() && b.is_nan() || a == b {
        return 0;
    }
    ((a - b).abs() / f64::EPSILON).ceil() as u64
}

/// A periodic function's tally: the lesser of the result's ulps and the ulps of 1.0. Near a zero the first is
/// thousands, for a last bit of the argument reduction; away from the zeros the second alone would let four ulps
/// of a 0.5 pass as two (the review's A5 on the first writing).
fn periodic(a: f64, b: f64) -> u64 {
    ulps64(a, b).min(ulps_of_one(a, b))
}

/// A forward's bound in the units its tally keeps: two, the former math's rounding — and `pow(10, x)` on
/// Windows at 700, twice the 350 ulps the CRT's own `pow` stood from the former math at the worst of a 20
/// 000-point sweep (98.95 % of the points differ: found-defects 1191 on the wine stand, 859 on the real
/// runner, to the digit). The forward that measures it, alone: the first cure widened every name on `pow(`
/// and the line of the classes went red on the stand (`pow(2, x)` measures 1 ulp there, 1917 of 20000
/// points), so `pow(2, x)` and every other libm keep two.
fn bound(name: &str) -> u64 {
    if cfg!(windows) && name == "pow(10, x)" { 700 } else { 2 }
}

/// A deterministic sweep of `n` points over `[lo, hi]`, jittered so it does not sit on a grid.
fn sweep(lo: f64, hi: f64, n: usize) -> impl Iterator<Item = f64> {
    let mut s = 0x9e37_79b9_7f4a_7c15u64;
    (0..n).map(move |i| {
        s ^= s << 13;
        s ^= s >> 7;
        s ^= s << 17;
        let j = (s >> 11) as f64 / (1u64 << 53) as f64;
        lo + (hi - lo) * ((i as f64 + j) / n as f64)
    })
}

struct Tally {
    name: &'static str,
    n: u64,
    differ: u64,
    worst: u64,
    at: String,
}

impl Tally {
    fn new(name: &'static str) -> Tally {
        Tally { name, n: 0, differ: 0, worst: 0, at: String::new() }
    }
    fn add(&mut self, d: u64, at: impl FnOnce() -> String) {
        self.n += 1;
        if d > 0 {
            self.differ += 1;
        }
        if d > self.worst {
            self.worst = d;
            self.at = at();
        }
    }
}

#[test]
fn t4181_the_forwards_stay_within_their_class_of_the_former_math() {
    const N: usize = 20_000;
    let mut all = Vec::new();
    macro_rules! one32 {
        ($name:literal, $ours:expr, $former:expr, $lo:expr, $hi:expr) => {{
            let mut t = Tally::new($name);
            for x in sweep($lo, $hi, N) {
                let x = x as f32;
                let (a, b): (f32, f32) = ($ours(x), $former(x));
                t.add(ulps32(a, b), || format!("{x:e}: std {a:e}, former {b:e}"));
            }
            all.push(t);
        }};
    }
    macro_rules! one64 {
        ($name:literal, $ours:expr, $former:expr, $lo:expr, $hi:expr) => {{
            let mut t = Tally::new($name);
            for x in sweep($lo, $hi, N) {
                let (a, b): (f64, f64) = ($ours(x), $former(x));
                t.add(ulps64(a, b), || format!("{x:e}: std {a:e}, former {b:e}"));
            }
            all.push(t);
        }};
    }
    macro_rules! one64_periodic {
        ($name:literal, $ours:expr, $former:expr, $lo:expr, $hi:expr) => {{
            let mut t = Tally::new($name);
            for x in sweep($lo, $hi, N) {
                let (a, b): (f64, f64) = ($ours(x), $former(x));
                t.add(periodic(a, b), || format!("{x:e}: std {a:e}, former {b:e}"));
            }
            all.push(t);
        }};
    }
    let f = |g: fn(f64) -> f64| move |x: f32| g(x as f64) as f32;
    // the ranges the kernels use, and beyond: phases of LFOs and tones run to thousands of radians
    one32!("sinf", math::sinf, f(libm::sin), -2000.0, 2000.0);
    one32!("cosf", math::cosf, f(libm::cos), -2000.0, 2000.0);
    one32!("sincosf.0", |x| math::sincosf(x).0, f(libm::sin), -50.0, 50.0);
    one32!("sincosf.1", |x| math::sincosf(x).1, f(libm::cos), -50.0, 50.0);
    one32!("tanf", math::tanf, f(libm::tan), -1.57, 1.57);
    one32!("expf", math::expf, f(libm::exp), -87.0, 88.0);
    one32!("log10f", math::log10f, f(libm::log10), 1e-30, 1e30);
    one32!("asinf", math::asinf, f(libm::asin), -1.0, 1.0);
    one32!("powf(10, x)", |x| math::powf(10.0, x), |x: f32| libm::pow(10.0, x as f64) as f32, -30.0, 30.0);
    one32!("powf(2, x)", |x| math::powf(2.0, x), |x: f32| libm::pow(2.0, x as f64) as f32, -100.0, 100.0);
    one32!("powf(x, 1.7)", |x| math::powf(x, 1.7), |x: f32| libm::pow(x as f64, 1.7f32 as f64) as f32, 0.0, 1000.0);
    one32!("atan2f(x, 1-x)", |x| math::atan2f(x, 1.0 - x), |x: f32| libm::atan2(x as f64, (1.0 - x) as f64) as f32, -10.0, 10.0);
    one32!("powf_neg_half", math::powf_neg_half, |x: f32| libm::pow(x as f64, -0.5) as f32, 1e-30, 1e30);
    one32!("exp10f", math::exp10f, |x: f32| libm::pow(10.0, x as f64) as f32, -37.0, 37.0);
    one32!("fmaf(x, 0.7, 1-x)", |x| math::fmaf(x, 0.7, 1.0 - x), |x: f32| libm::fmaf(x, 0.7, 1.0 - x), -1e3, 1e3);
    one64_periodic!("sin", math::sin, libm::sin, -1e5, 1e5);
    one64_periodic!("cos", math::cos, libm::cos, -1e5, 1e5);
    one64_periodic!("sincos.0", |x| math::sincos(x).0, libm::sin, -50.0, 50.0);
    one64!("exp", math::exp, libm::exp, -700.0, 700.0);
    one64!("log10", math::log10, libm::log10, 1e-300, 1e300);
    one64!("pow(10, x)", |x| math::pow(10.0, x), |x: f64| libm::pow(10.0, x), -300.0, 300.0);
    one64!("pow(2, x)", |x| math::pow(2.0, x), |x: f64| libm::pow(2.0, x), -10.0, 10.0);
    one64!("atan2(x, 1-x)", |x| math::atan2(x, 1.0 - x), |x: f64| libm::atan2(x, 1.0 - x), -10.0, 10.0);
    let mut report = String::new();
    for t in &all {
        report.push_str(&format!(
            "{:>18}: {} points, {} differ ({:.4} %), worst {} ulp {}\n",
            t.name,
            t.n,
            t.differ,
            100.0 * t.differ as f64 / t.n as f64,
            t.worst,
            t.at
        ));
    }
    println!("{report}");
    let pow = if cfg!(windows) { 700 } else { 2 };
    assert_eq!((bound("sin"), bound("pow(2, x)"), bound("pow(10, x)")), (2, 2, pow), "the classes");
    let bad: Vec<_> = all.iter().filter(|t| t.worst > bound(t.name)).map(|t| t.name).collect();
    assert!(bad.is_empty(), "past its class's bound from the former math: {bad:?}\n{report}");
}
