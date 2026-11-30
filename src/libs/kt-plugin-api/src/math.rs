//! The one door to transcendental math for the kernels, the curves, the generators and the engine
//! (determinism-relaxed D3): `#[inline]` forwards to `std`, i.e. the platform's libm, with `mul_add`.
//!
//! It was the frozen math of ci-green-again — the pure-Rust `libm` crate, so Linux and Windows gave the
//! same bytes. The owner relaxed "byte for byte" (2026-11-30, Q87): a platform's last bit is within
//! the kinds' classes (`AudioTol`, `FrameTol`), measured in determinism-relaxed 1.2. The call sites
//! stay as they were (`x.fsin()`, `10f32.fpowf(…)`); new code may call `std` directly. t4181 holds the
//! forwards within two ulps of the former functions over the ranges the kernels use: an accuracy
//! floor that catches a wrong libm, not one that rounds differently.

/// `sin` of an `f32`.
#[inline]
pub fn sinf(x: f32) -> f32 {
    x.sin()
}

/// `cos` of an `f32`.
#[inline]
pub fn cosf(x: f32) -> f32 {
    x.cos()
}

/// `(sin, cos)` of an `f32`, as `f32::sin_cos`.
#[inline]
pub fn sincosf(x: f32) -> (f32, f32) {
    x.sin_cos()
}

/// `tan` of an `f32`.
#[inline]
pub fn tanf(x: f32) -> f32 {
    x.tan()
}

/// `e^x` of an `f32`.
#[inline]
pub fn expf(x: f32) -> f32 {
    x.exp()
}

/// `x^y` of `f32`s.
#[inline]
pub fn powf(x: f32, y: f32) -> f32 {
    x.powf(y)
}

/// `powf(x, -0.5)` without the `pow` (audio-fx-cost: a compander's gain per sample): `1 / sqrt(x)` in
/// `f64`, rounded once. Outside the positive finite numbers `powf` answers.
#[inline]
pub fn powf_neg_half(x: f32) -> f32 {
    if !(x > 0.0 && x.is_finite()) {
        return powf(x, -0.5);
    }
    (1.0 / (x as f64).sqrt()) as f32
}

/// `10^y` through `exp` (per-sample-costs: Phaser's sweep and the compressor's gain take it per sample,
/// and `pow` costs several times `exp`): `exp(y·ln 10)` in `f64`, rounded once. Outside `|y| ≤ 37`
/// (the subnormal and infinite results, NaN) `powf` answers.
#[inline]
pub fn exp10f(y: f32) -> f32 {
    if !(y.abs() <= 37.0) {
        return powf(10.0, y);
    }
    (y as f64 * std::f64::consts::LN_10).exp() as f32
}

/// `log10` of an `f32`.
#[inline]
pub fn log10f(x: f32) -> f32 {
    x.log10()
}

/// `atan2(y, x)` of `f32`s, as `y.atan2(x)`.
#[inline]
pub fn atan2f(y: f32, x: f32) -> f32 {
    y.atan2(x)
}

/// `asin` of an `f32`.
#[inline]
pub fn asinf(x: f32) -> f32 {
    x.asin()
}

/// `x * y + z` with one rounding, as `f32::mul_add`.
#[inline]
pub fn fmaf(x: f32, y: f32, z: f32) -> f32 {
    x.mul_add(y, z)
}

/// `sin` of an `f64`.
#[inline]
pub fn sin(x: f64) -> f64 {
    x.sin()
}

/// `cos` of an `f64`.
#[inline]
pub fn cos(x: f64) -> f64 {
    x.cos()
}

/// `(sin, cos)` of an `f64`, as `f64::sin_cos`.
#[inline]
pub fn sincos(x: f64) -> (f64, f64) {
    x.sin_cos()
}

/// `e^x` of an `f64`.
#[inline]
pub fn exp(x: f64) -> f64 {
    x.exp()
}

/// `x^y` of `f64`s.
#[inline]
pub fn pow(x: f64, y: f64) -> f64 {
    x.powf(y)
}

/// `log10` of an `f64`.
#[inline]
pub fn log10(x: f64) -> f64 {
    x.log10()
}

/// `atan2(y, x)` of `f64`s, as `y.atan2(x)`.
#[inline]
pub fn atan2(y: f64, x: f64) -> f64 {
    y.atan2(x)
}

/// The same functions as methods, named after std's with an `f` in front (kept from the frozen math so
/// no call site moved): `x.fsin()` is `x.sin()`, `10f32.fpowf(db / 20.0)` is `10f32.powf(…)`.
/// `use kt_plugin_api::math::FrozenMath;` brings them in for `f32` and `f64` alike.
pub trait FrozenMath: Sized {
    fn fsin(self) -> Self;
    fn fcos(self) -> Self;
    fn fsin_cos(self) -> (Self, Self);
    fn ftan(self) -> Self;
    fn fexp(self) -> Self;
    fn fpowf(self, y: Self) -> Self;
    fn flog10(self) -> Self;
    /// `self.fatan2(x)` is `atan2(self, x)`, as `f32::atan2`.
    fn fatan2(self, x: Self) -> Self;
    fn fasin(self) -> Self;
    /// `self * a + b` with one rounding, as `f32::mul_add`.
    fn fmul_add(self, a: Self, b: Self) -> Self;
}

impl FrozenMath for f32 {
    fn fsin(self) -> f32 {
        sinf(self)
    }
    fn fcos(self) -> f32 {
        cosf(self)
    }
    fn fsin_cos(self) -> (f32, f32) {
        sincosf(self)
    }
    fn ftan(self) -> f32 {
        tanf(self)
    }
    fn fexp(self) -> f32 {
        expf(self)
    }
    fn fpowf(self, y: f32) -> f32 {
        powf(self, y)
    }
    fn flog10(self) -> f32 {
        log10f(self)
    }
    fn fatan2(self, x: f32) -> f32 {
        atan2f(self, x)
    }
    fn fasin(self) -> f32 {
        asinf(self)
    }
    fn fmul_add(self, a: f32, b: f32) -> f32 {
        fmaf(self, a, b)
    }
}

impl FrozenMath for f64 {
    fn fsin(self) -> f64 {
        sin(self)
    }
    fn fcos(self) -> f64 {
        cos(self)
    }
    fn fsin_cos(self) -> (f64, f64) {
        sincos(self)
    }
    fn ftan(self) -> f64 {
        self.tan()
    }
    fn fexp(self) -> f64 {
        exp(self)
    }
    fn fpowf(self, y: f64) -> f64 {
        pow(self, y)
    }
    fn flog10(self) -> f64 {
        log10(self)
    }
    fn fatan2(self, x: f64) -> f64 {
        atan2(self, x)
    }
    fn fasin(self) -> f64 {
        self.asin()
    }
    fn fmul_add(self, a: f64, b: f64) -> f64 {
        self.mul_add(a, b)
    }
}
