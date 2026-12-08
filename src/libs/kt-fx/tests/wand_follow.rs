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
    let mut rgba = vec![0u8; W * H * 4];
    for y in 0..H {
        for x in 0..W {
            let i = (y * W + x) * 4;
            let (dx, dy) = (x as f64 + 0.5 - cx, y as f64 + 0.5 - cy);
            let px = if dx * dx + dy * dy <= R * R {
                [220, 30, 30]
            } else {
                let cell = ((x / 4) as u32).wrapping_mul(0x9E37_79B1) ^ ((y / 4) as u32).wrapping_mul(0x85EB_CA77);
                let g = 80 + (cell.wrapping_mul(0xC2B2_AE3D) >> 26) as u8; // 80..=143
                [g, g, g]
            };
            rgba[i..i + 3].copy_from_slice(&px);
            rgba[i + 3] = 255;
        }
    }
    WandPicture::new(W as u32, H as u32, Arc::new(rgba), (cx.to_bits() ^ cy.to_bits().rotate_left(17)) | 1)
}

fn wand_at(x: f64, y: f64) -> MaskShape {
    MaskShape::Wand { seeds: vec![Seed { id: 1, x, y, sub: false }], tol: 20.0, range: false, space: WandSpace::Rgb, fill: true }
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
    let seed = Seed { id: 1, x: x30 / W as f64, y: y30 / H as f64, sub: false };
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
    let s0 = Seed { id: 1, x: 400.0 / W as f64, y: 0.5, sub: false };
    let p = wand_follow::path(&wand_at(s0.x, s0.y), &s0, out.iter());
    let k = p.iter().position(|s| s.lost).expect("a disc that left the picture never made the seed lost");
    let lost_at = 30 + k;
    assert!((40..=44 + LOST_AFTER as usize).contains(&lost_at), "lost at frame {lost_at}, the disc leaves at 41–44");
    assert!(p[..k].iter().all(|s| !s.lost), "lost before it was");
    for s in &p[k..] {
        assert!(s.lost && (s.x, s.y) == (p[k].x, p[k].y), "after the loss the seed holds: {s:?} against {:?}", p[k]);
    }
}
