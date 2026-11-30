//! The loudness meter at the CPU's level (kernel-specialization; capability `audio-render`).
//!
//! t2174 — the meter runs through `fast!`, its true peak reads a doubled ring instead of rotating
//! its tail, and its interpolator table is fetched once per feed: LUFS, LRA and dBTP of fixed
//! material, fed whole, in odd slices and on the baseline path, are the same bits (level 2) and
//! within `METER_TOL` of the stored reference `t2174_meter` (determinism-relaxed D5; stored from the
//! tree whose bits were printed at d5d5b6b9).

use kt_fx::audio::loudness::{Loudness, LoudnessMeter};
use kt_plugin_api::math::FrozenMath;

/// Music-like material, a pause, a quiet stretch and a sine at a quarter of the rate with a phase of
/// 45° (its wave passes 3 dB above its samples: the true peak's interpolation has work).
fn material() -> Vec<f32> {
    let mut v = kt_fx::audio::cost::stimulus(48_000 * 12);
    v.extend(std::iter::repeat_n(0.0, 48_000 * 2 * 2));
    v.extend(kt_fx::audio::cost::stimulus(48_000 * 5).iter().map(|s| s * 0.003));
    for i in 0..48_000 * 3 {
        let x = (std::f32::consts::FRAC_PI_2 * i as f32 + std::f32::consts::FRAC_PI_4).fsin() * 0.7;
        v.extend([x, -x]);
    }
    v
}

fn measure(data: &[f32], slice: usize) -> Loudness {
    let mut m = LoudnessMeter::new();
    for c in data.chunks(slice * 2) {
        m.feed(c);
    }
    m.finish()
}

fn bits(l: &Loudness) -> (u64, u64, u64) {
    (l.lufs.map_or(0, f64::to_bits), l.lra.to_bits(), l.dbtp.to_bits())
}

/// How far a platform, a path or the math may move LUFS, LRA (LU) and dBTP (dB): twice the 1.23e-8 `std` moved against
/// the frozen math (determinism-relaxed 1.2, its numbers in the change's design).
const METER_TOL: f64 = 2.5e-8;

#[test]
fn t2174_the_meter_keeps_its_bits_on_both_paths() {
    let data = material();
    let whole = measure(&data, data.len() / 2);
    for slice in [1usize, 777, 4096] {
        assert_eq!(bits(&measure(&data, slice)), bits(&whole), "in slices of {slice}");
    }
    let base = kt_plugin_api::cpu::with_baseline(|| bits(&measure(&data, 1024)));
    assert_eq!(base, bits(&whole), "the baseline path");
    let refs = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("references");
    let (l, r, t) = bits(&whole);
    let stored = kt_time::testing::reference(&refs, "t2174_meter", || [l, r, t].iter().flat_map(|b| b.to_le_bytes()).collect());
    let want: Vec<f64> = stored.chunks_exact(8).map(|c| f64::from_bits(u64::from_le_bytes(c.try_into().unwrap()))).collect();
    let got = [f64::from_bits(l), whole.lra, whole.dbtp];
    let worst = got.iter().zip(&want).map(|(g, w)| (g - w).abs()).fold(0f64, f64::max);
    if std::env::var_os("KT_PRINT_DIFF").is_some() {
        eprintln!("KT_DIFF numbers t2174_meter absolute {worst:e}");
    }
    assert!(worst <= METER_TOL, "the meter moved past {METER_TOL}: {got:?} against {want:?}");
}
