//! chroma-key-upgrade (capability video-fx; the owner's A22: "Все ключи на новую модель"): the key by colour
//! difference, its despill, its matte's choke and soften — on the device, against numbers worked out here.

use kt_fx::video::{Frame, VideoFxCtx};
use kt_gpu::testkit::{chain, no_gpu};
use kt_model::FxInstance;

const W: u32 = 160;
const H: u32 = 96;

fn ctx(scale: u32) -> VideoFxCtx {
    VideoFxCtx { out_w: W, out_h: H, u: 0.5, burst_index: 90_000, cam3d: None, in_scale: scale, lead: None }
}

fn frame(scale: u32, f: impl Fn(u32, u32) -> [u8; 4]) -> Frame {
    let (w, h) = (W * scale, H * scale);
    let rgba = (0..h).flat_map(|y| (0..w).map(move |x| (x, y))).flat_map(|(x, y)| f(x, y)).collect();
    Frame { w, h, rgba, has_alpha: false }
}

/// A key slot: the colour, tolerance, softness, and what follows by name.
fn key(c: [u8; 3], tol: f64, soft: f64, more: &[(&str, f64)]) -> FxInstance {
    let mut v = FxInstance::plugin_with("greenscreen", &[c[0] as f64, c[1] as f64, c[2] as f64, tol, soft, 0.0]).unwrap();
    for (name, x) in more {
        assert!(v.set_param(name, *x), "{name}");
    }
    v
}

fn grid_key_zoom(k: FxInstance) -> Vec<FxInstance> {
    let grid = FxInstance::plugin_with("event_grid", &[2.0, 2.0, 0.0]).unwrap();
    vec![grid, k, FxInstance::geometry_zoom(2.0)]
}

fn px(f: &Frame, x: u32, y: u32) -> [u8; 4] {
    let i = ((y * f.w + x) * 4) as usize;
    f.rgba[i..i + 4].try_into().unwrap()
}

fn hash(x: u32, y: u32, n: u32) -> f64 {
    let mut h = x.wrapping_mul(0x9E37_79B9) ^ y.wrapping_mul(0x85EB_CA6B) ^ n.wrapping_mul(0xC2B2_AE35);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2C1B_3C6D);
    h ^= h >> 13;
    h as f64 / u32::MAX as f64
}

/// The known alpha: a head and a shirt, strands of light hair at a third of a pixel's cover.
fn subject(x: u32, y: u32) -> (f64, [f64; 3]) {
    let (dx, dy) = (x as f64 - 80.0, y as f64 - 40.0);
    if dx * dx + dy * dy < 22.0 * 22.0 {
        (1.0, [225.0, 170.0, 140.0])
    } else if y > 60 && (50..110).contains(&x) {
        (1.0, [235.0, 235.0, 235.0])
    } else if (44..116).contains(&x) && (8..60).contains(&y) && x % 9 == 0 {
        (0.4, [220.0, 200.0, 150.0])
    } else {
        (0.0, [0.0; 3])
    }
}

fn over(screen: [f64; 3]) -> Frame {
    frame(1, |x, y| {
        let (a, c) = subject(x, y);
        let v: [u8; 3] = std::array::from_fn(|i| {
            let noise = (hash(x, y, i as u32) - 0.5) * 12.0;
            (c[i] * a + screen[i] * (1.0 - a) + noise).round().clamp(0.0, 255.0) as u8
        });
        [v[0], v[1], v[2], 255]
    })
}

/// t3558: a subject (skin, a white shirt, strands of light hair) over a green and over a blue screen with
/// noise: with the automatic balance both mattes are within 2 % of the known alpha, neither dirtier than
/// the other by more than 1 %.
#[test]
fn t3558_green_and_blue_screens_key_alike() {
    if no_gpu(kt_plugins_builtin::install) {
        return;
    }
    let err = |screen: [f64; 3], tol: f64, soft: f64| {
        let out = chain(&[key(screen.map(|v| v as u8), tol, soft, &[])], over(screen), &ctx(1));
        let mut sum = 0.0;
        for y in 0..H {
            for x in 0..W {
                sum += (px(&out, x, y)[3] as f64 / 255.0 - subject(x, y).0).abs();
            }
        }
        sum / (W * H) as f64
    };
    // the ramp from 85 % to 8 % of each screen's own excess (130 and 112.5 code values)
    let (green, blue) = (err([40.0, 180.0, 60.0], 110.0, 100.0), err([40.0, 90.0, 200.0], 95.0, 87.0));
    assert!(green < 0.02 && blue < 0.02, "green {green:.4}, blue {blue:.4}");
    assert!((green - blue).abs() < 0.01, "green {green:.4}, blue {blue:.4}");
}

/// t3567: along the key axis the old numbers keep their cut — alpha 0 up to 45 code values from the key
/// colour, 1 from 70 on, linear between — at a barrier position and inside a fused geometry series; a
/// neutral key colour keys a wall of its colour and leaves the coloured subject.
#[test]
fn t3567_old_numbers_keep_their_cut_on_the_key_axis() {
    if no_gpu(kt_plugins_builtin::install) {
        return;
    }
    // green from 255 down by two a column
    let ramp = |w: u32| frame(1, move |x, _| [0, 255u32.saturating_sub(2 * (x % w)) as u8, 0, 255]);
    let want = |d: f64| ((d - 45.0) / 25.0).clamp(0.0, 1.0) * 255.0;
    let out = chain(&[key([0, 255, 0], 70.0, 25.0, &[])], ramp(W), &ctx(1));
    for x in 0..W {
        let (got, w) = (px(&out, x, 10)[3] as f64, want(2.0 * x as f64));
        assert!((got - w).abs() <= 1.0, "barrier: {got} at {} code values from the key, {w:.1} wanted", 2 * x);
    }
    // the same colours through the fused series, a frame of each
    for d in [0u8, 30, 45, 50, 57, 65, 70, 90] {
        let flat = || frame(1, move |_, _| [0, 255 - d, 0, 255]);
        let alone = px(&chain(&[key([0, 255, 0], 70.0, 25.0, &[])], flat(), &ctx(1)), 60, 40)[3] as i32;
        let fused = px(&chain(&grid_key_zoom(key([0, 255, 0], 70.0, 25.0, &[])), flat(), &ctx(1)), 60, 40)[3] as i32;
        assert!((alone - fused).abs() <= 1, "{d} code values from the key: {alone} and {fused}");
    }
    // a grey wall
    let wall = frame(1, |x, _| if x < 80 { [128, 128, 128, 255] } else { [200, 60, 60, 255] });
    let out = chain(&[key([128, 128, 128], 40.0, 10.0, &[("spill", 1.0)])], wall, &ctx(1));
    assert_eq!(px(&out, 20, 20)[3], 0, "the wall of the key's own grey keys");
    assert_eq!(px(&out, 120, 20), [200, 60, 60, 255], "the subject stays, and no despill touches it");
}

/// t3559: the despill restores the luma it takes, on the whole frame: strands of light hair lit by green
/// keep their luma and lose the green, in an edge grown by a negative choke too; subtracting darkens
/// them by the green's own luma; replacing puts the chosen colour in its place.
#[test]
fn t3559_a_despill_keeps_light_hair_light() {
    if no_gpu(kt_plugins_builtin::install) {
        return;
    }
    let luma = |p: [u8; 4]| 0.2126 * p[0] as f64 + 0.7152 * p[1] as f64 + 0.0722 * p[2] as f64;
    // the hair with 24 code values of green on it, a screen at the left
    let hair = [200u8, 214, 180, 255];
    let src = || frame(1, move |x, _| if x < 60 { [0, 255, 0, 255] } else { hair });
    let run = |mode: f64, more: &[(&str, f64)]| {
        let mut rows = vec![("spill", 1.0), ("despill", mode)];
        rows.extend_from_slice(more);
        chain(&[key([0, 255, 0], 120.0, 40.0, &rows)], src(), &ctx(1))
    };
    let kept = px(&run(0.0, &[]), 120, 40);
    assert!((luma(kept) - luma(hair)).abs() <= 1.0, "restored: {kept:?} of {hair:?}");
    let excess = |p: [u8; 4]| p[1] as f64 - (p[0] as f64 + p[2] as f64) / 2.0;
    assert!(excess(kept) <= 1.0, "no green excess left: {kept:?}");
    let cut = px(&run(2.0, &[]), 120, 40);
    assert!((luma(hair) - luma(cut) - 0.7152 * excess(hair)).abs() <= 1.0, "subtracted: {cut:?}");
    let repl = px(&run(1.0, &[("repl_r", 255.0), ("repl_g", 0.0), ("repl_b", 0.0)]), 120, 40);
    assert!((repl[0] as f64 - (hair[0] as f64 + excess(hair))).abs() <= 1.0 && repl[1] == cut[1], "replaced: {repl:?}");
    // three pixels of the screen come back with the matte grown: the screen's excess is taken there too
    let grown = run(0.0, &[("choke", -3.0)]);
    assert_eq!((px(&grown, 58, 40)[3], px(&grown, 55, 40)[3]), (255, 0), "the matte grew by three");
    assert!(excess(px(&grown, 58, 40)) <= 1.0, "the grown edge shows the screen: {:?}", px(&grown, 58, 40));
}

/// t3560: a keyed disc choked by 5 and by −5 px and softened by 4 px, at K 1 (the frame as it is) and K 2
/// (a frame decoded twice as large, under a zoom by two): the half-alpha edge on the axes moves by 5 px
/// of the picture within half a pixel, the colour stays where it was, and the two K agree.
#[test]
fn t3560_choke_and_soften_at_both_scales() {
    if no_gpu(kt_plugins_builtin::install) {
        return;
    }
    let disc = |s: u32, r: f64| {
        frame(s, move |x, y| {
            let (dx, dy) = ((x as f64 + 0.5) / s as f64 - 80.0, (y as f64 + 0.5) / s as f64 - 48.0);
            if dx * dx + dy * dy < r * r { [210, 60, 90, 255] } else { [0, 255, 0, 255] }
        })
    };
    // where the alpha crosses a half on the row through the centre, going out to the right
    let edge = |f: &Frame| {
        let row: Vec<f64> = (80..W).map(|x| px(f, x, 48)[3] as f64).collect();
        let i = row.iter().position(|a| *a < 127.5).expect("an edge");
        80.0 + i as f64 - 1.0 + (row[i - 1] - 127.5) / (row[i - 1] - row[i]).max(1.0)
    };
    // a pixel of the picture is two of the output under the zoom
    let zoomed = |s: u32, more: &[(&str, f64)]| {
        chain(&[key([0, 255, 0], 70.0, 25.0, more), FxInstance::geometry_zoom(2.0)], disc(s, 15.0), &ctx(s))
    };
    let plain1 = |more: &[(&str, f64)]| chain(&[key([0, 255, 0], 70.0, 25.0, more)], disc(1, 30.0), &ctx(1));
    let runs: [(&str, f64, &dyn Fn(&[(&str, f64)]) -> Frame); 3] =
        [("K 1", 1.0, &plain1), ("K 1 zoomed", 2.0, &|m| zoomed(1, m)), ("K 2 zoomed", 2.0, &|m| zoomed(2, m))];
    for (what, unit, run) in runs {
        let (hard, soft) = (run(&[]), run(&[("soften", 4.0)]));
        let plain = edge(&hard);
        for c in [5.0, -5.0] {
            let moved = (plain - edge(&run(&[("choke", c)]))) / unit;
            assert!((moved - c).abs() <= 0.5, "{what}: a choke of {c} moved the edge by {moved:.2}");
        }
        assert!((edge(&soft) - plain).abs() / unit <= 0.6, "{what}: softening moves the edge");
        let ramp = (80..W).filter(|x| (10..245).contains(&px(&soft, *x, 48)[3])).count() as f64 / unit;
        assert!((4.0..=12.0).contains(&ramp), "{what}: {ramp} pixels of ramp for a soften of 4");
        for x in 80..100 {
            assert_eq!(px(&soft, x, 48)[..3], px(&hard, x, 48)[..3], "{what}: the colour moved at {x}");
        }
    }
    let more = [("choke", 5.0), ("soften", 4.0)];
    let (a, b) = (edge(&zoomed(1, &more)), edge(&zoomed(2, &more)));
    assert!((a - b).abs() <= 1.5, "K 1 and 2: {a:.2} and {b:.2}");
}
