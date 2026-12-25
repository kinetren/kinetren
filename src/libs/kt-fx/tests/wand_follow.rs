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

/// The textured wall of `frame`, with a grey column of width `cw` from `col_x` drawn OVER it: a disc behind the
/// column is not in the picture at all (its pixels are the column's), as an object behind an occluder is not.
fn frame_behind(cx: f64, cy: f64, col_x: f64, cw: f64) -> WandPicture {
    let mut rgba = vec![0u8; W * H * 4];
    for y in 0..H {
        for x in 0..W {
            let i = (y * W + x) * 4;
            let (dx, dy) = (x as f64 + 0.5 - cx, y as f64 + 0.5 - cy);
            let in_disc = dx * dx + dy * dy <= R * R;
            let in_col = x as f64 + 0.5 >= col_x && x as f64 + 0.5 < col_x + cw;
            let px = if in_col {
                [105, 105, 105] // the column's own flat grey, no red in it
            } else if in_disc {
                [220, 30, 30]
            } else {
                let cell = ((x / 4) as u32).wrapping_mul(0x9E37_79B1) ^ ((y / 4) as u32).wrapping_mul(0x85EB_CA77);
                let g = 80 + (cell.wrapping_mul(0xC2B2_AE3D) >> 26) as u8;
                [g, g, g]
            };
            rgba[i..i + 3].copy_from_slice(&px);
            rgba[i + 3] = 255;
        }
    }
    WandPicture::new(W as u32, H as u32, Arc::new(rgba), (cx.to_bits() ^ cy.to_bits().rotate_left(17) ^ col_x.to_bits().rotate_left(31)) | 1)
}

/// Test t4851 (wand-rework D2): an occlusion ends — a disc that passes behind a column for about six frames is lost
/// there and FOLLOWS ON from the second frame where the matcher and the colour clear the bars again: the samples
/// between stay lost, none is lost to the span's end, and at the last frame the region stands on the disc. The pass
/// read the span once — the re-find happened inside the lay, the path is one span's own.
#[test]
fn t4851_an_occlusion_ends_the_follow_looks_again() {
    // the disc moves right 4 px a frame; the column [200, 284] hides it wholly while its centre runs 230..=254 —
    // six frames (232, 236, 240, 244, 248, 252; the disc is 60 px wide)
    let centre = |f: usize| (100.0 + 4.0 * f as f64, 180.0);
    let hidden = |f: usize| { let (x, _) = centre(f); x >= 230.0 && x <= 254.0 };
    let frames: Vec<WandPicture> = (0..60)
        .map(|f| {
            let (cx, cy) = centre(f);
            if hidden(f) { frame_behind(cx, cy, 200.0, 84.0) } else { frame(cx, cy) }
        })
        .collect();
    let hidden_at: Vec<usize> = (0..60).filter(|f| hidden(*f)).collect();
    assert_eq!(hidden_at.len(), 6, "the fixture hides the disc for six frames");
    let seed = Seed { id: 1, x: 100.0 / W as f64, y: 0.5, sub: false, follow: true };
    let shape = wand_at(seed.x, seed.y);
    let p = wand_follow::path(&shape, &seed, frames.iter());
    assert_eq!(p.len(), 60, "a sample per frame");
    // found on every frame before the column; the column's frames are lost and say the step found no pixel
    let k = p.iter().position(|s| s.lost).expect("the column never made the seed lost");
    assert!(p[..k].iter().all(|s| !s.lost && s.found), "found before the column");
    let end = p.iter().rposition(|s| s.lost).expect("the run's end");
    assert!(end + 1 < 60, "the follow never came back: lost to the span's end");
    assert!(p[k..=end].iter().all(|s| s.lost && !s.found), "the occlusion's samples stay lost and not found");
    // from the re-find on: following again, and the region stands on the disc at the last frame
    assert!(p[end + 1..].iter().all(|s| !s.lost && s.found), "after the re-find the seed follows: {:?}", &p[end + 1..]);
    let (cx, cy) = centre(59);
    let b = bbox(&frames[59], &wand_at(p[59].x, p[59].y)).expect("no region at the last frame");
    for (got, want, what) in [(b.0, cx - R, "left"), (b.1, cy - R, "top"), (b.2, cx + R, "right"), (b.3, cy + R, "bottom")] {
        assert!((got - want).abs() <= 1.5, "frame 59: the region's {what} is at {got:.2}, the disc's at {want:.2}");
    }
    // the re-find took the disc no later than ten frames past the column's end (two to re-arm, the rest search)
    assert!(end + 1 <= hidden_at[5] + 10, "the re-find came at frame {}, the column ends at {}", end + 1, hidden_at[5]);
}

/// Test t4850 (wand-rework D1): a lost seed's region is honestly absent — a seed whose sample says the step found no
/// pixel of its class gives NO region at that frame, never a region of the colour now under the held point; a seed at
/// its key, a seed with follow off and a track's seed keep the read at the frame. The fact rides beside the shape
/// (`contours_with`'s table), not on the model's `Seed`.
#[test]
fn t4850_a_lost_seed_empties_its_region_never_floods() {
    // the disc leaves the picture on the right from frame 41 (t4620's exit fixture); the seed is keyed at frame 30
    let exit = |f: usize| (400.0 + 20.0 * (f as f64 - 30.0), 180.0);
    let out: Vec<WandPicture> = (30..60).map(|f| frame(exit(f).0, exit(f).1)).collect();
    let s0 = Seed { id: 1, x: 400.0 / W as f64, y: 0.5, sub: false, follow: true };
    let shape = wand_at(s0.x, s0.y);
    let p = wand_follow::path(&shape, &s0, out.iter());
    let k = p.iter().position(|s| s.lost).expect("a disc that left the picture never made the seed lost");
    assert!(p[..k].iter().all(|s| s.found), "found while it follows");
    assert!(p[k..].iter().all(|s| s.lost && !s.found), "from the loss the samples say not found: {:?}", &p[k..]);
    // five frames past the loss: the held point stands on the background — the gated region is EMPTY (the mask
    // absent), the ungated read still floods (that is the defect the gate cures), and the table naming the seed
    // found gives the region again
    let f = (k + 5).min(29);
    let s = &p[f];
    let shape_at = wand_at(s.x, s.y);
    let gated = wand::contours_with(&out[f], &shape_at, &[(1, false)]);
    assert!(gated.is_empty(), "frame {f}: a not-found seed gave a region of {:?} points", gated.len());
    let ungated = wand::contours(&out[f], &shape_at);
    assert!(!ungated.is_empty(), "frame {f}: the fixture does not flood — it cannot show the cure");
    let named_found = wand::contours_with(&out[f], &shape_at, &[(1, true)]);
    assert!(!named_found.is_empty(), "frame {f}: naming the seed found gave no region");
    // while it follows, the tabled region is the disc's, the same the ungated read gives
    let e = k.saturating_sub(1);
    let se = &p[e];
    let shape_e = wand_at(se.x, se.y);
    let both = [wand::contours(&out[e], &shape_e), wand::contours_with(&out[e], &shape_e, &[(1, true)])];
    let be: Vec<Option<_>> = both.iter().map(|c| bbox_of(c)).collect();
    assert!(be[0].is_some() && be[0] == be[1], "frame {e}: the table changed a following seed's region");
    // the static read (no table — follow off, a track's seed) still floods: the per-frame read IS its behaviour
    let none = wand::contours_with(&out[f], &shape_at, &[]);
    assert!(!none.is_empty(), "frame {f}: an empty table gated a static seed");
}

/// The contours' bounding box in picture px, from ready contours.
fn bbox_of(cs: &[Vec<(f64, f64)>]) -> Option<(f64, f64, f64, f64)> {
    let pts: Vec<&(f64, f64)> = cs.iter().flatten().collect();
    if pts.is_empty() {
        return None;
    }
    let xs = pts.iter().map(|p| p.0 * W as f64);
    let ys = pts.iter().map(|p| p.1 * H as f64);
    Some((xs.clone().fold(f64::MAX, f64::min), ys.clone().fold(f64::MAX, f64::min), xs.fold(f64::MIN, f64::max), ys.fold(f64::MIN, f64::max)))
}
