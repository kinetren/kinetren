//! magic-wand-mask D2, D4: from a picture and a wand's seeds to contours, drawn by the one rasterizer.

use std::sync::Arc;

use kt_fx::mask::{MaskSpace, rasterize, rasterize_with};
use kt_fx::wand::{WandPicture, contours, contours_cached};
use kt_model::{Mask, MaskMode, MaskShape, Seed, WandSpace};

const W: u32 = 320;
const H: u32 = 180;
const GREY: [u8; 3] = [128, 128, 128];
const BLUE: [u8; 3] = [20, 40, 230];

/// Two blue discs of radius 40 at (80, 90) and (240, 90), the left one with a grey hole of radius 10; a gradient from
/// green to blue along the bottom 20 rows; grey elsewhere.
fn picture(id: u64) -> WandPicture {
    let mut rgba = vec![0u8; (W * H * 4) as usize];
    for y in 0..H {
        for x in 0..W {
            let (fx, fy) = (x as f64 + 0.5, y as f64 + 0.5);
            let d = |cx: f64, cy: f64| ((fx - cx) * (fx - cx) + (fy - cy) * (fy - cy)).sqrt();
            let c = if y >= H - 20 {
                let t = x as f64 / (W - 1) as f64;
                [20, (230.0 * (1.0 - t)) as u8, (230.0 * t) as u8]
            } else if (d(80.0, 90.0) <= 40.0 && d(80.0, 90.0) > 10.0) || d(240.0, 90.0) <= 40.0 {
                BLUE
            } else {
                GREY
            };
            let i = ((y * W + x) * 4) as usize;
            rgba[i..i + 4].copy_from_slice(&[c[0], c[1], c[2], 255]);
        }
    }
    WandPicture::new(W, H, Arc::new(rgba), id)
}

fn shape(seeds: &[(u32, f64, f64, bool)], range: bool, fill: bool) -> MaskShape {
    MaskShape::Wand {
        seeds: seeds.iter().map(|&(id, x, y, sub)| Seed { id, x: x / W as f64, y: y / H as f64, sub, follow: true }).collect(),
        tol: 12.0,
        range,
        space: WandSpace::Rgb,
        fill,
    }
}

fn cover(pic: &WandPicture, s: MaskShape) -> Vec<u8> {
    let m = Mask::new(1, "w", s);
    rasterize_with(&[m], &MaskSpace::plain(W as f64, H as f64, W, H, H as f64), W, H, Some(pic), None).cov
}

fn at(cov: &[u8], x: u32, y: u32) -> u8 {
    cov[(y * W + x) as usize]
}

/// Test t3535: contiguous from a seed takes the left disc alone; every matching pixel takes both; a subtract seed in the
/// right disc takes it away; fill holes joins the left disc's hole; the outline runs where the colour crosses the
/// tolerance, between the pixels: its radius is the disc's within a pixel, its mean within half of one.
#[test]
fn t3535_contiguous_every_matching_subtract_and_fill() {
    let pic = picture(1);
    let left = (0, 60.0, 90.0, false);
    let c = cover(&pic, shape(&[left], false, false));
    assert_eq!((at(&c, 60, 90), at(&c, 240, 90), at(&c, 80, 90), at(&c, 160, 40)), (255, 0, 0, 0), "contiguous: the left disc, its hole open");
    let c = cover(&pic, shape(&[left], true, false));
    assert_eq!((at(&c, 60, 90), at(&c, 240, 90), at(&c, 80, 90), at(&c, 160, 40)), (255, 255, 0, 0), "every matching pixel: both discs");
    let c = cover(&pic, shape(&[left, (1, 240.0, 90.0, true)], true, false));
    assert_eq!((at(&c, 60, 90), at(&c, 240, 90)), (255, 0), "the subtract seed did not take the right disc");
    let c = cover(&pic, shape(&[left, (1, 240.0, 90.0, true)], true, true));
    assert_eq!((at(&c, 60, 90), at(&c, 80, 90), at(&c, 240, 90)), (255, 255, 0), "fill holes did not join the hole");

    // the outline of the left disc alone: its outer loop's radius
    let loops = contours(&pic, &shape(&[left], false, false));
    assert_eq!(loops.len(), 2, "the disc and its hole: {} loops", loops.len());
    let outer = loops.iter().max_by_key(|l| l.len()).unwrap();
    let r: Vec<f64> = outer
        .iter()
        .map(|&(x, y)| {
            let (px, py) = (x * W as f64, y * H as f64);
            ((px - 80.0) * (px - 80.0) + (py - 90.0) * (py - 90.0)).sqrt()
        })
        .collect();
    let mean = r.iter().sum::<f64>() / r.len() as f64;
    assert!((mean - 40.0).abs() < 0.5, "the mean radius {mean}");
    assert!(r.iter().all(|v| (v - 40.0).abs() < 1.0), "a point of the outline off the disc: {:?}", r.iter().cloned().fold((f64::MAX, 0f64), |a, v| (a.0.min(v), a.1.max(v))));
    // the hole runs the other way: the rasterizer's non-zero rule cuts it
    let area = |l: &Vec<(f64, f64)>| l.iter().zip(l.iter().cycle().skip(1)).map(|(a, b)| a.0 * b.1 - b.0 * a.1).sum::<f64>();
    let hole = loops.iter().min_by_key(|l| l.len()).unwrap();
    assert!(area(outer) * area(hole) < 0.0, "the hole is wound as the disc");
    // a shape without a wand reads no picture; a wand without a picture covers nothing
    let none = rasterize(&[Mask::new(1, "w", shape(&[left], false, false))], &MaskSpace::plain(W as f64, H as f64, W, H, H as f64), W, H);
    assert!(none.cov.iter().all(|v| *v == 0));
}

/// Test t3537: the contours of one picture are the same bits run to run and the stored ones (determinism-relaxed: held
/// within the mask class across machines); through the memo the second asking computes nothing, and a picture of
/// another identity is computed anew.
#[test]
fn t3537_the_same_bits_and_the_memo() {
    let pic = picture(7);
    let s = shape(&[(0, 60.0, 90.0, false), (1, 240.0, 90.0, false)], false, false);
    let a = contours(&pic, &s);
    let b = contours(&pic, &s);
    assert_eq!(a, b, "two runs differ");
    let bits: Vec<u8> = a.iter().flat_map(|l| l.iter().flat_map(|&(x, y)| [x.to_bits(), y.to_bits()])).flat_map(u64::to_le_bytes).collect();
    let refs = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("references");
    let want = kt_time::testing::reference(&refs, "t3537_wand_contours", || bits.clone());
    assert_eq!(want.len(), bits.len(), "another number of contour points");
    let cov = cover(&pic, s.clone());
    let want_cov = kt_time::testing::reference(&refs, "t3537_wand_coverage", || cov.clone());
    kt_gpu::assert_frames_close(&want_cov, &cov, W / 4, H, kt_gpu::FrameTol::BILINEAR, "the wand's coverage");

    let s2 = shape(&[(0, 61.0, 90.0, false)], false, false);
    let before = kt_fx::wand::computed();
    let m1 = contours_cached(&pic, &s2);
    let m2 = contours_cached(&pic, &s2);
    assert!(Arc::ptr_eq(&m1, &m2), "the memo did not hit");
    assert_eq!(*m1, contours(&pic, &s2), "the memo changed the contours");
    let other = contours_cached(&picture(8), &s2);
    assert_eq!(*other, *m1, "the same bytes under another identity");
    assert!(kt_fx::wand::computed() - before >= 2, "a picture of another identity was taken from the memo");
    assert!(kt_fx::wand::memo_bytes() > 0 && kt_fx::wand::memo_bytes() <= kt_fx::wand::MEMO_BYTES, "the memo is not bounded by its bytes");

    // a picture known by identity carries the contours its check found: the memo emptied between the check and the use
    // (another thread's eviction) draws them still, never an empty mask (spec-features' review)
    let found = kt_fx::wand::contours_known(7, W, H, &s2).expect("the contours are in the memo");
    let known = WandPicture::known(7, W, H, vec![(kt_fx::wand::shape_key(&s2), found)]);
    kt_fx::wand::forget_all();
    assert!(kt_fx::wand::contours_known(7, W, H, &s2).is_none(), "scene: the memo was not emptied");
    let m = Mask::new(1, "w", s2.clone());
    let cov = rasterize_with(&[m], &MaskSpace::plain(W as f64, H as f64, W, H, H as f64), W, H, Some(&known), None).cov;
    assert!(cov.iter().any(|v| *v == 255), "an evicted memo drew an empty wand");
}

/// Test t3541: a wand under an ellipse that intersects it with feather 20 and expansion 4 — where the wand covers, the
/// list is the ellipse's own coverage; the old shapes alone are drawn as before (t1269 holds their bytes).
#[test]
fn t3541_a_wand_in_a_list_of_shapes() {
    // a uniform picture: the wand takes it all
    let rgba: Vec<u8> = (0..W * H).flat_map(|_| [GREY[0], GREY[1], GREY[2], 255]).collect();
    let pic = WandPicture::new(W, H, Arc::new(rgba), 11);
    let sp = MaskSpace::plain(W as f64, H as f64, W, H, H as f64);
    let wand = Mask::new(1, "w", shape(&[(0, 160.0, 90.0, false)], false, false));
    let mut ell = Mask::new(2, "e", MaskShape::Ellipse { cx: 0.5, cy: 0.5, w: 0.5, h: 0.6, rot: 15.0 });
    ell.feather = 20.0;
    ell.expansion = 4.0;
    let alone = rasterize(&[Mask { mode: MaskMode::Add, ..ell.clone() }], &sp, W, H).cov;
    let both = rasterize_with(&[wand, Mask { mode: MaskMode::Intersect, ..ell }], &sp, W, H, Some(&pic), None).cov;
    for y in 4..H - 4 {
        for x in 4..W - 4 {
            let i = (y * W + x) as usize;
            assert!((alone[i] as i32 - both[i] as i32).abs() <= 1, "({x}, {y}): {} against {}", both[i], alone[i]);
        }
    }
}
