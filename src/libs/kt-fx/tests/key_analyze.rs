//! t3562 (chroma-key-upgrade D7): the numbers of a key from the picture.

use kt_fx::key_analyze::{KeyFound, key_analyze};
use kt_fx::video::Frame;

const W: u32 = 320;
const H: u32 = 180;

fn hash(x: u32, y: u32, n: u32) -> f64 {
    let mut h = x.wrapping_mul(0x9E37_79B9) ^ y.wrapping_mul(0x85EB_CA6B) ^ n.wrapping_mul(0xC2B2_AE35);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2C1B_3C6D);
    h ^= h >> 13;
    h as f64 / u32::MAX as f64
}

/// The known alpha and the subject's colour: skin, a white shirt, dark hair; it moves with the frame.
fn subject(x: u32, y: u32, n: u32) -> (f64, [f64; 3]) {
    let (dx, dy) = (x as f64 - 150.0 - 6.0 * n as f64, y as f64 - 70.0);
    let r = (dx * dx + dy * dy).sqrt();
    if r < 34.0 {
        (1.0, [222.0, 168.0, 140.0])
    } else if r < 42.0 {
        (1.0, [60.0, 45.0, 40.0])
    } else if y > 110 && dx.abs() < 60.0 {
        (1.0, [235.0, 236.0, 232.0])
    } else {
        (0.0, [0.0; 3])
    }
}

/// A frame over a screen lit unevenly: 18 % darker at the right edge.
fn frame(screen: [f64; 3], n: u32) -> Frame {
    let rgba = (0..H)
        .flat_map(|y| (0..W).map(move |x| (x, y)))
        .flat_map(|(x, y)| {
            let (a, c) = subject(x, y, n);
            let light = 1.0 - 0.18 * x as f64 / W as f64;
            let v: [u8; 3] = std::array::from_fn(|i| {
                let noise = (hash(x, y + n * 1000, i as u32) - 0.5) * 8.0;
                (c[i] * a + screen[i] * light * (1.0 - a) + noise).round().clamp(0.0, 255.0) as u8
            });
            [v[0], v[1], v[2], 255]
        })
        .collect();
    Frame { w: W, h: H, rgba, has_alpha: false }
}

/// The matte the numbers give, as the effect's formula makes it, against the known alpha.
fn matte_error(f: &Frame, n: u32, k: &KeyFound) -> f64 {
    let (lead, a, b, w) = if k.blue { (2, 1, 0, 0.95) } else { (1, 0, 2, 0.5) };
    let e = |p: &[u8]| p[lead] as f64 - (w * p[a] as f64 + (1.0 - w) * p[b] as f64);
    let es = e(&k.key);
    let hard = k.tolerance.saturating_sub(k.softness) as f64;
    let cb = (1.0 - k.tolerance as f64 / es).clamp(0.0, 0.98);
    let cw = (1.0 - hard / es).clamp(cb + 1.0 / 255.0, 1.0);
    let mut sum = 0.0;
    for (i, p) in f.rgba.chunks_exact(4).enumerate() {
        let t = ((cw - (e(p) / es).clamp(0.0, 1.0)) / (cw - cb)).clamp(0.0, 1.0);
        sum += (t - subject(i as u32 % W, i as u32 / W, n).0).abs();
    }
    sum / (W * H) as f64
}

/// t3562: an uneven green screen and a blue one give a key colour within 6 code values of the screen's mean
/// and a matte within 3 % of the known alpha; frames with no screen give none, whatever else is
/// saturated in them; the same frames give the same numbers.
#[test]
fn t3562_a_plausible_key_from_the_picture() {
    for (what, screen, blue) in [("green", [52.0, 178.0, 66.0], false), ("blue", [40.0, 92.0, 205.0], true)] {
        let frames: Vec<Frame> = (0..5).map(|n| frame(screen, n)).collect();
        let k = key_analyze(&frames).unwrap_or_else(|| panic!("{what}: no screen found"));
        assert_eq!(k.blue, blue, "{what}: {k:?}");
        // the mean over the light's fall-off, 9 %
        for c in 0..3 {
            let mean = screen[c] * 0.91;
            assert!((k.key[c] as f64 - mean).abs() <= 6.0, "{what}: the key {:?} of {screen:?}", k.key);
        }
        for (n, f) in frames.iter().enumerate() {
            let err = matte_error(f, n as u32, &k);
            assert!(err < 0.03, "{what}: the matte is {:.1} % off with {k:?}", err * 100.0);
        }
        assert_eq!(key_analyze(&frames), Some(k), "{what}: twice");
    }
    // a red wall and a grey one
    let red: Vec<Frame> = (0..5).map(|n| frame([190.0, 40.0, 40.0], n)).collect();
    assert_eq!(key_analyze(&red), None);
    let grey: Vec<Frame> = (0..5).map(|n| frame([120.0, 121.0, 119.0], n)).collect();
    assert_eq!(key_analyze(&grey), None);
    // a green thing too small to be a screen, and nothing at all
    let mut small = frame([120.0, 120.0, 120.0], 0);
    for p in small.rgba.chunks_exact_mut(4).take(800) {
        p[..3].copy_from_slice(&[20, 200, 40]);
    }
    assert_eq!(key_analyze(&[small]), None);
    assert_eq!(key_analyze(&[]), None);
    // a margin of the layer (no alpha) is no screen
    let mut margin = frame([120.0, 120.0, 120.0], 0);
    for p in margin.rgba.chunks_exact_mut(4).take((W * H / 2) as usize) {
        p.copy_from_slice(&[0, 255, 0, 0]);
    }
    assert_eq!(key_analyze(&[margin]), None);
}
