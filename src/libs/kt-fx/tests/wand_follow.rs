//! wand-follow S1 (D1): a wand seed follows the picture, carried by its region's box and snapped to its colour.

use kt_fx::wand::{self, WandPicture};
use kt_fx::wand_follow::{self, LOST_AFTER};
use kt_model::{MaskShape, Seed, WandSpace};
use std::sync::Arc;

const W: usize = 640;
const H: usize = 360;
const R: f64 = 30.0;

/// A textured grey wall (a hash per 4×4 cell, 80..=140) with a red disc of radius `R` centred at `(cx, cy)`.
fn frame(cx: f64, cy: f64) -> WandPicture {
    frame_of(cx, cy, R, 220)
}

/// The same with the disc's radius and its red's level (the green and blue scale with it).
fn frame_of(cx: f64, cy: f64, r: f64, red: u8) -> WandPicture {
    let mut rgba = vec![0u8; W * H * 4];
    for y in 0..H {
        for x in 0..W {
            let i = (y * W + x) * 4;
            let (dx, dy) = (x as f64 + 0.5 - cx, y as f64 + 0.5 - cy);
            let px = if dx * dx + dy * dy <= r * r {
                [red, (30 * red as u32 / 220) as u8, (30 * red as u32 / 220) as u8]
            } else {
                let cell = ((x / 4) as u32).wrapping_mul(0x9E37_79B1) ^ ((y / 4) as u32).wrapping_mul(0x85EB_CA77);
                let g = 80 + (cell.wrapping_mul(0xC2B2_AE3D) >> 26) as u8; // 80..=143
                [g, g, g]
            };
            rgba[i..i + 3].copy_from_slice(&px);
            rgba[i + 3] = 255;
        }
    }
    WandPicture::new(W as u32, H as u32, Arc::new(rgba), (cx.to_bits() ^ cy.to_bits().rotate_left(17) ^ r.to_bits().rotate_left(33) ^ red as u64) | 1)
}

fn wand_at(x: f64, y: f64) -> MaskShape {
    MaskShape::Wand { seeds: vec![Seed { id: 1, x, y, sub: false, follow: true }], tol: 20.0, range: false, space: WandSpace::Rgb, fill: true }
}

/// The contours' bounding box in picture px.
fn bbox(pic: &WandPicture, shape: &MaskShape) -> Option<(f64, f64, f64, f64)> {
    let cs = wand::contours(pic, shape);
    let pts: Vec<&(f64, f64)> = cs.iter().flatten().collect();
    if pts.is_empty() {
        return None;
    }
    let xs = pts.iter().map(|p| p.0 * W as f64);
    let ys = pts.iter().map(|p| p.1 * H as f64);
    Some((
        xs.clone().fold(f64::MAX, f64::min),
        ys.clone().fold(f64::MAX, f64::min),
        xs.fold(f64::MIN, f64::max),
        ys.fold(f64::MIN, f64::max),
    ))
}

/// Test t4620 (wand-follow D1): one seed put on a red disc at frame 30 holds it as the disc crosses a textured wall —
/// forward to frame 59 and backward to frame 0, no step lost; at frames 0, 30 and 59 the
/// wand's region from that frame's picture covers the disc within one analysis pixel and leaves the wall out. A disc
/// that leaves the picture makes the seed lost there, and it holds its last position after.
#[test]
fn t4620_a_seed_follows_its_region_and_is_lost_where_it_leaves() {
    let centre = |f: usize| (120.0 + 400.0 * f as f64 / 59.0, 180.0 + 40.0 * (f as f64 / 59.0 * std::f64::consts::PI).sin());
    let frames: Vec<WandPicture> = (0..60).map(|f| frame(centre(f).0, centre(f).1)).collect();
    let (x30, y30) = centre(30);
    let seed = Seed { id: 1, x: x30 / W as f64, y: y30 / H as f64, sub: false, follow: true };
    let shape = wand_at(seed.x, seed.y);
    let forward = wand_follow::path(&shape, &seed, frames[30..].iter());
    let backward = wand_follow::path(&shape, &seed, frames[..=30].iter().rev());
    assert_eq!((forward.len(), backward.len()), (30, 31), "a sample per frame");
    // frame f's sample
    let at = |f: usize| if f >= 30 { forward[f - 30] } else { backward[30 - f] };
    // never lost: a flat disc's confidence comes from its outline, which crosses another patch of wall every frame, so it
    // stands near 75 here (the design's ≥ 90 is the matcher's adaptation bar, not a followed region's, D1.2's note)
    for f in 0..60 {
        let s = at(f);
        assert!(!s.lost && s.conf >= wand_follow::LOST_BELOW, "frame {f}: {s:?}");
    }
    for f in [0usize, 30, 59] {
        let s = at(f);
        let (cx, cy) = centre(f);
        let b = bbox(&frames[f], &wand_at(s.x, s.y)).unwrap_or_else(|| panic!("frame {f}: no region at {s:?}"));
        let want = (cx - R, cy - R, cx + R, cy + R);
        for (got, want, what) in [(b.0, want.0, "left"), (b.1, want.1, "top"), (b.2, want.2, "right"), (b.3, want.3, "bottom")] {
            assert!((got - want).abs() <= 1.5, "frame {f}: the region's {what} is at {got:.2}, the disc's at {want:.2}");
        }
    }

    // the disc leaves the picture on the right from frame 41 (wholly out after 44): the seed is lost there and holds
    let exit = |f: usize| (400.0 + 20.0 * (f as f64 - 30.0), 180.0);
    let out: Vec<WandPicture> = (30..60).map(|f| frame(exit(f).0, exit(f).1)).collect();
    let s0 = Seed { id: 1, x: 400.0 / W as f64, y: 0.5, sub: false, follow: true };
    let p = wand_follow::path(&wand_at(s0.x, s0.y), &s0, out.iter());
    let k = p.iter().position(|s| s.lost).expect("a disc that left the picture never made the seed lost");
    let lost_at = 30 + k;
    assert!((40..=44 + LOST_AFTER as usize).contains(&lost_at), "lost at frame {lost_at}, the disc leaves at 41–44");
    assert!(p[..k].iter().all(|s| !s.lost), "lost before it was");
    for s in &p[k..] {
        assert!(s.lost && (s.x, s.y) == (p[k].x, p[k].y), "after the loss the seed holds: {s:?} against {:?}", p[k]);
    }
}

/// Test t4620b (wand-follow D1.2, spec-engine's F1 on S1): a disc that moves, grows by 80 % and darkens by 20 % over 60
/// frames is held to its end by the wand's relative adaptation (the template cut again from the region at each good
/// step) — never lost, the region on the disc at the last frame; the matcher's absolute 90 lets it go.
#[test]
fn t4620b_a_changing_object_is_held_by_the_relative_adaptation() {
    use kt_fx::wand_follow::Adapt;
    let disc = |f: usize| {
        let k = f as f64 / 59.0;
        (150.0 + 300.0 * k, 180.0, R * (1.0 + 0.8 * k), (220.0 * (1.0 - 0.2 * k)).round() as u8)
    };
    let frames: Vec<WandPicture> = (0..60).map(|f| { let (x, y, r, c) = disc(f); frame_of(x, y, r, c) }).collect();
    let seed = Seed { id: 1, x: 150.0 / W as f64, y: 0.5, sub: false, follow: true };
    let shape = wand_at(seed.x, seed.y);
    let on_disc = |p: &[wand_follow::Sample]| {
        let s = p[59];
        let (cx, cy, r, _) = disc(59);
        bbox(&frames[59], &wand_at(s.x, s.y)).is_some_and(|b| (b.0 - (cx - r)).abs() <= 1.5 && (b.2 - (cx + r)).abs() <= 1.5 && (b.1 - (cy - r)).abs() <= 1.5 && (b.3 - (cy + r)).abs() <= 1.5)
    };
    let rel = wand_follow::path_with(&shape, &seed, frames.iter(), Adapt::Relative);
    let fixed = wand_follow::path_with(&shape, &seed, frames.iter(), Adapt::Fixed(kt_fx::track::ADAPT_AT));
    assert!(rel.iter().all(|s| !s.lost), "the relative rule lost the disc: {rel:?}");
    assert!(on_disc(&rel), "the relative rule's region left the disc by frame 59: {:?}", rel[59]);
    // the matcher's absolute bar re-cuts almost never: the reference template alone lets the growing disc go (measured on
    // the colour plane, S3: lost at frame 13, where the relative rule's re-cut template stood at 85–90 throughout; on
    // luma the 30 % growth of S2 told them apart, the colour plane holds that one either way)
    assert!(fixed.iter().any(|s| s.lost) || !on_disc(&fixed), "the absolute bar held the changing disc too: the test does not tell the rules apart");
}
