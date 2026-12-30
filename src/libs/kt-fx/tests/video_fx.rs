//! Test 26 (item 25): golden tests of the 10 video FX.
//! The synthetic frame is deterministic; the hash fixes the behaviour, the properties
//! catch semantic breakage (agents must run them on any kt-fx edit).

use kt_fx::video::{Frame, VideoFxCtx};
use kt_model::FxInstance;
use xxhash_rust::xxh3::xxh3_64;

const W: u32 = 64;
const H: u32 = 36;

fn ctx() -> VideoFxCtx {
    VideoFxCtx {
        out_w: W,
        out_h: H,
        u: 0.5,
        burst_index: 90_000,
        cam3d: None,
        in_scale: 1,
        lead: None,
    }
}

/// Deterministic frame: gradients + a “green screen” in the bottom-right corner.
fn test_frame() -> Frame {
    let mut rgba = vec![0u8; (W * H * 4) as usize];
    for y in 0..H {
        for x in 0..W {
            let i = ((y * W + x) * 4) as usize;
            if x > W / 2 && y > H / 2 {
                rgba[i] = 0;
                rgba[i + 1] = 255;
                rgba[i + 2] = 0;
            } else {
                rgba[i] = (x * 4) as u8;
                rgba[i + 1] = (y * 7) as u8;
                rgba[i + 2] = ((x + y) * 3) as u8;
            }
            rgba[i + 3] = 255;
        }
    }
    Frame { w: W, h: H, rgba, has_alpha: false }
}

fn run(fx: FxInstance) -> Frame {
    kt_gpu::testkit::chain(&[fx], test_frame(), &ctx())
}

fn mean_rgb(f: &Frame) -> f64 {
    let s: u64 = f.rgba.chunks_exact(4).map(|p| p[0] as u64 + p[1] as u64 + p[2] as u64).sum();
    s as f64 / (f.rgba.len() as f64 * 3.0 / 4.0)
}

/// Test 299 (item 306): a grid larger than the frame neither panics nor shifts.
/// Before the fix, `center: true` with `cols > out_w` drove `ow - grid_w` into a
/// u32 underflow (a panic in debug); the guard mirrors `chain_ops` of kt-gpu.
#[test]
fn t299_eventgrid_larger_than_frame_is_guarded() {
    if kt_gpu::testkit::no_gpu(kt_plugins_builtin::install) {
        return;
    }
    kt_plugins_builtin::install();
    for center in [false, true] {
        let f = run(FxInstance::plugin_with("event_grid", &[1000.0, 1000.0, if center { 1.0 } else { 0.0 }]).unwrap());
        assert_eq!((f.w, f.h), (W, H));
        let again = run(FxInstance::plugin_with("event_grid", &[1000.0, 1000.0, if center { 1.0 } else { 0.0 }]).unwrap());
        assert_eq!(f.rgba, again.rgba, "determinism (center={center})");
    }
    // a grid wider than the frame along X (cols clamped to 512 > W): center with the guard does not shift,
    // with grid_h == oh along Y gives offy = 0; the frames must match byte for byte
    let a = run(kt_model::FxInstance::plugin_with("event_grid", &[1000.0, 4.0, 1.0]).unwrap());
    let b = run(kt_model::FxInstance::plugin_with("event_grid", &[1000.0, 4.0, 0.0]).unwrap());
    assert_eq!(a.rgba, b.rgba, "the guard must mirror the GPU: outside the frame — from zero");
}

#[test]
fn t26_mirror_is_involution() {
    if kt_gpu::testkit::no_gpu(kt_plugins_builtin::install) {
        return;
    }
    kt_plugins_builtin::install();
    let m = kt_model::FxInstance::plugin_with("mirror", &[1.0, 1.0]).unwrap();
    let once = kt_gpu::testkit::chain(std::slice::from_ref(&m), test_frame(), &ctx());
    let twice = kt_gpu::testkit::chain(&[m], once, &ctx());
    assert_eq!(twice.rgba, test_frame().rgba, "double mirror = source");
}

#[test]
fn t26_blur_preserves_mean_and_reduces_variance() {
    if kt_gpu::testkit::no_gpu(kt_plugins_builtin::install) {
        return;
    }
    kt_plugins_builtin::install();
    let src = test_frame();
    let out = run(FxInstance::blur(12));
    assert!((mean_rgb(&src) - mean_rgb(&out)).abs() < 8.0, "blur preserves mean brightness");
    let var = |f: &Frame| {
        let m = mean_rgb(f);
        f.rgba
            .chunks_exact(4)
            .map(|p| {
                let v = (p[0] as f64 + p[1] as f64 + p[2] as f64) / 3.0;
                (v - m) * (v - m)
            })
            .sum::<f64>()
    };
    assert!(var(&out) < var(&src), "blur reduces variance");
}

#[test]
fn t26_greenscreen_keys_out_green_corner() {
    if kt_gpu::testkit::no_gpu(kt_plugins_builtin::install) {
        return;
    }
    kt_plugins_builtin::install();
    let out = run(FxInstance::greenscreen([0, 255, 0], 70, 25));
    assert!(out.has_alpha);
    // the centre of the green corner is transparent
    let (x, y) = (W * 3 / 4, H * 3 / 4);
    assert_eq!(out.rgba[((y * W + x) * 4 + 3) as usize], 0, "green corner is off");
    // the non-green corner is opaque
    assert_eq!(out.rgba[3], 255, "ordinary pixels untouched");
}

#[test]
fn t26_noise_is_deterministic_per_position() {
    if kt_gpu::testkit::no_gpu(kt_plugins_builtin::install) {
        return;
    }
    kt_plugins_builtin::install();
    let a = run(FxInstance::noise(0.3));
    let b = run(FxInstance::noise(0.3));
    assert_eq!(a.rgba, b.rgba, "one timeline position = one grain");
    let other = kt_gpu::testkit::chain(
        &[FxInstance::noise(0.3)],
        test_frame(),
        &VideoFxCtx { burst_index: 180_000, ..ctx() },
    );
    assert_ne!(a.rgba, other.rgba, "another position = another grain");
}

#[test]
fn t26_eventgrid_tiles_are_identical() {
    if kt_gpu::testkit::no_gpu(kt_plugins_builtin::install) {
        return;
    }
    kt_plugins_builtin::install();
    let out = run(kt_model::FxInstance::plugin_with("event_grid", &[2.0, 2.0, 1.0]).unwrap());
    assert_eq!((out.w, out.h), (W, H));
    // the top-left and top-right cells are identical
    let cell_w = (W / 2) as usize;
    let cell_h = (H / 2) as usize;
    for y in 0..cell_h {
        let a0 = (y * W as usize) * 4;
        let b0 = (y * W as usize + cell_w) * 4;
        assert_eq!(
            &out.rgba[a0..a0 + cell_w * 4],
            &out.rgba[b0..b0 + cell_w * 4],
            "row {y}: mosaic tiles must match"
        );
    }
}

#[test]
fn t26_pan_stretch_identity_when_no_zoom() {
    if kt_gpu::testkit::no_gpu(kt_plugins_builtin::install) {
        return;
    }
    kt_plugins_builtin::install();
    // stretch + zoom 1 + pan 0 on a frame of out size is almost an identity
    let out = run(FxInstance::geometry_zoom(1.0));
    let src = test_frame();
    let diff: u64 = out
        .rgba
        .iter()
        .zip(src.rgba.iter())
        .map(|(a, b)| (*a as i64 - *b as i64).unsigned_abs())
        .sum();
    let per_px = diff as f64 / (W * H * 4) as f64;
    assert!(per_px < 1.5, "stretch 1:1 almost without distortion, avg diff {per_px:.3}");
}

/// Test 228 (R.33 S5): new parameters of the effects. The round rule is “the default of a new parameter
/// = the previous behaviour BYTE FOR BYTE” (the goldens of t26 above hold it), so here the second half
/// is checked: a parameter moved away from its default
/// must REALLY change the picture and change it
/// meaningfully.
#[test]
fn t228_new_fx_params_change_the_picture() {
    if kt_gpu::testkit::no_gpu(kt_plugins_builtin::install) {
        return;
    }
    kt_plugins_builtin::install();
    let hash = |f: Frame| xxh3_64(&f.rgba);
    // ---- Blur: separate axes -------------------------------------------
    let base = run(FxInstance::blur(12));
    let plain = hash(run(FxInstance::blur(12)));
    assert_eq!(
        plain,
        hash(run(FxInstance::plugin_with("blur", &[12.0, 0.0]).unwrap())),
        "radius_y = 0 must be an identity to the prior blur"
    );
    let wide = run(FxInstance::plugin_with("blur", &[12.0, 1.0]).unwrap());
    assert_ne!(plain, hash(wide), "radius along Y must change the picture");
    // blur along X only: vertical neighbours differ MORE strongly than
    // with blur on both axes (along Y the frame stayed sharp)
    // the metric is on the GREEN channel: in the test frame it is exactly that channel that changes vertically
    // (R = x*4 does not depend on y at all, so the metric is blind on it)
    let var_y = |f: &Frame| {
        let mut s = 0u64;
        for y in 1..f.h as usize {
            for x in 0..f.w as usize {
                let a = f.rgba[(y * f.w as usize + x) * 4 + 1] as i64;
                let b = f.rgba[((y - 1) * f.w as usize + x) * 4 + 1] as i64;
                s += (a - b).unsigned_abs();
            }
        }
        s
    };
    let x_only = run(FxInstance::plugin_with("blur", &[48.0, 1.0]).unwrap());
    let both = run(FxInstance::plugin_with("blur", &[48.0, 0.0]).unwrap());
    assert!(
        var_y(&x_only) > var_y(&both),
        "a smear along one axis must keep vertical contrast: {} vs {}",
        var_y(&x_only),
        var_y(&both)
    );
    drop(base);

    // ---- Edges: thickness and colour ------------------------------------------
    let thin = run(FxInstance::edges(48));
    let lit = |f: &Frame| f.rgba.chunks_exact(4).filter(|p| p[0] > 0 || p[1] > 0).count();
    let thick = run(FxInstance::plugin_with("edges", &[48.0, 3.0, 255.0, 255.0, 255.0]).unwrap());
    assert!(
        lit(&thick) > lit(&thin),
        "a thick line must light up more pixels: {} vs {}",
        lit(&thick),
        lit(&thin)
    );
    let red = run(FxInstance::plugin_with("edges", &[48.0, 1.0, 255.0, 0.0, 0.0]).unwrap());
    let (mut any_r, mut green) = (false, 0usize);
    for p in red.rgba.chunks_exact(4) {
        any_r |= p[0] > 0;
        green += (p[1] > 0) as usize;
    }
    assert!(any_r && green == 0, "red lines: there must be no green channel ({green})");

    // ---- Noise: grain size and colour -------------------------------------
    let fine = run(FxInstance::noise(0.5));
    assert_eq!(
        hash(run(FxInstance::noise(0.5))),
        hash(run(FxInstance::plugin_with("noise", &[0.5, 1.0, 0.0]).unwrap())),
        "size = 1, mono — the prior formula"
    );
    let coarse = run(FxInstance::plugin_with("noise", &[0.5, 8.0, 0.0]).unwrap());
    assert_ne!(hash(fine), xxh3_64(&coarse.rgba), "a large grain must differ");
    // coarse grain: inside an 8×8 block the shift is ONE, so the neighbouring pixels
    // of the block differ exactly as in the source
    let src = test_frame();
    let d_at = |f: &Frame, x: usize, y: usize| {
        let i = (y * f.w as usize + x) * 4;
        f.rgba[i] as i32 - src.rgba[i] as i32
    };
    assert_eq!(d_at(&coarse, 0, 0), d_at(&coarse, 3, 3), "within a grain the shift is one");
    assert_ne!(d_at(&coarse, 0, 0), d_at(&coarse, 9, 9), "the neighbouring grain has its own");
    // colour noise: the channels have their own shifts
    let col = run(FxInstance::plugin_with("noise", &[0.5, 1.0, 1.0]).unwrap());
    let mut differs = 0;
    for (p, s) in col.rgba.chunks_exact(4).zip(src.rgba.chunks_exact(4)) {
        let dr = p[0] as i32 - s[0] as i32;
        let dg = p[1] as i32 - s[1] as i32;
        if dr != dg {
            differs += 1;
        }
    }
    assert!(differs > 100, "colour noise channels must diverge: {differs}");
}

/// Test 228b (R.33 S5): the second batch of parameters: glow, VHS, chroma key.
#[test]
fn t228_glow_vhs_greenscreen_params() {
    if kt_gpu::testkit::no_gpu(kt_plugins_builtin::install) {
        return;
    }
    kt_plugins_builtin::install();
    let hash = |f: &Frame| xxh3_64(&f.rgba);
    let mean = |f: &Frame| {
        f.rgba.chunks_exact(4).map(|p| p[0] as u64 + p[1] as u64 + p[2] as u64).sum::<u64>()
    };
    // ---- Glow: radius, threshold, tint -----------------------------------
    let plain = run(FxInstance::glow(1.0));
    assert_eq!(
        hash(&plain),
        hash(&run(FxInstance::plugin_with("glow", &[1.0, 4.0, 0.0, 255.0, 255.0, 255.0]).unwrap())),
        "radius 4, threshold 0 and white tint — the prior glow"
    );
    let wide = run(FxInstance::plugin_with("glow", &[1.0, 16.0, 0.0, 255.0, 255.0, 255.0]).unwrap());
    assert_ne!(hash(&plain), hash(&wide), "the glow radius must change the picture");
    let gated = run(FxInstance::plugin_with("glow", &[1.0, 4.0, 200.0, 255.0, 255.0, 255.0]).unwrap());
    assert!(
        mean(&gated) < mean(&plain),
        "the threshold must remove glow from dark areas: {} vs {}",
        mean(&gated),
        mean(&plain)
    );
    let tinted = run(FxInstance::plugin_with("glow", &[1.0, 4.0, 0.0, 255.0, 0.0, 0.0]).unwrap());
    let src = test_frame();
    let (mut dr, mut dg) = (0i64, 0i64);
    for (p, s) in tinted.rgba.chunks_exact(4).zip(src.rgba.chunks_exact(4)) {
        dr += p[0] as i64 - s[0] as i64;
        dg += p[1] as i64 - s[1] as i64;
    }
    assert!(dr > 0 && dg == 0, "red tint glows only in red: {dr}/{dg}");

    // ---- VHS: scan-line step and jitter ---------------------------------
    let vplain = run(FxInstance::vhs(4, 0.4));
    assert_eq!(
        hash(&vplain),
        hash(&run(FxInstance::plugin_with("vhs", &[4.0, 0.4, 4.0, 0.0]).unwrap())),
        "step 4 and zero jitter — the prior VHS"
    );
    // rows with a scan line: we count the rows where green dropped
    let dark_rows = |f: &Frame| {
        (0..f.h as usize)
            .filter(|&y| {
                let i = (y * f.w as usize + 5) * 4 + 1;
                let j = (y * src.w as usize + 5) * 4 + 1;
                f.rgba[i] < src.rgba[j]
            })
            .count()
    };
    let sparse = run(FxInstance::plugin_with("vhs", &[4.0, 0.4, 12.0, 0.0]).unwrap());
    let none = run(FxInstance::plugin_with("vhs", &[4.0, 0.4, 0.0, 0.0]).unwrap());
    assert!(
        dark_rows(&sparse) < dark_rows(&vplain),
        "sparse scan lines: {} against {}",
        dark_rows(&sparse),
        dark_rows(&vplain)
    );
    assert_eq!(dark_rows(&none), 0, "step 0 — no scan lines at all");
    let jit = run(FxInstance::plugin_with("vhs", &[0.0, 0.0, 0.0, 0.8]).unwrap());
    assert_ne!(hash(&jit), hash(&src), "jitter must shift rows");

    // ---- Greenscreen: spill suppression --------------------------------
    let key = [0u8, 255, 0];
    let keyed = run(FxInstance::greenscreen(key, 70, 25));
    let despilled = run(FxInstance::plugin_with("greenscreen", &[0.0, 255.0, 0.0, 70.0, 25.0, 1.0]).unwrap());
    // in visible pixels green MUST drop, alpha must not change
    let (mut lower, mut alpha_same) = (0usize, true);
    for (a, b) in keyed.rgba.chunks_exact(4).zip(despilled.rgba.chunks_exact(4)) {
        alpha_same &= a[3] == b[3];
        if b[1] < a[1] {
            lower += 1;
        }
    }
    assert!(lower > 50, "suppression must remove the green spill: {lower}");
    assert!(alpha_same, "spill suppression does not touch alpha");
}

// ---- R.62: “Geometry” node ------------------------------------------------

/// Vertical frame 36×64: gradient + opaque alpha.
fn vertical_frame() -> Frame {
    let (w, h) = (36u32, 64u32);
    let mut rgba = vec![0u8; (w * h * 4) as usize];
    for y in 0..h {
        for x in 0..w {
            let i = ((y * w + x) * 4) as usize;
            rgba[i] = (x * 7) as u8;
            rgba[i + 1] = (y * 4) as u8;
            rgba[i + 2] = 200;
            rgba[i + 3] = 255;
        }
    }
    Frame { w, h, rgba, has_alpha: false }
}

fn lead_ctx(view: (f64, f64), rule: kt_fx::conform::ConformRule) -> VideoFxCtx {
    VideoFxCtx { lead: Some(kt_fx::conform::LeadCtx::new(Some(view), rule)), ..ctx() }
}

/// Test 713 (R.62): the leading node puts a vertical frame into 16:9 with
/// TRANSPARENT margins; on matching proportions the node with defaults is
/// an identity byte for byte (the old path without a single resample).
#[test]
fn t713_lead_geometry_places_with_transparent_fields() {
    if kt_gpu::testkit::no_gpu(kt_plugins_builtin::install) {
        return;
    }
    kt_plugins_builtin::install();
    use kt_fx::conform::ConformRule;
    let lead = vec![FxInstance::geometry()];
    // matching proportions: the node is transparent, the frame is untouched
    let same = kt_gpu::testkit::chain(&lead, test_frame(), &lead_ctx((64.0, 36.0), ConformRule::Fit));
    assert_eq!(same.rgba, test_frame().rgba, "identity lead must be byte-identical");
    assert!(!same.has_alpha);
    // vertical source, “fit”: a 20.25×36 frame centred, margins transparent
    let out = kt_gpu::testkit::chain(&lead, vertical_frame(), &lead_ctx((36.0, 64.0), ConformRule::Fit));
    assert_eq!((out.w, out.h), (W, H));
    assert!(out.has_alpha, "fields are transparent, the node produces alpha");
    let alpha = |x: u32, y: u32| out.rgba[((y * W + x) * 4 + 3) as usize];
    for y in 0..H {
        assert_eq!(alpha(0, y), 0, "left field transparent at y={y}");
        assert_eq!(alpha(W - 1, y), 0, "right field transparent at y={y}");
        assert_eq!(alpha(W / 2, y), 255, "centre opaque at y={y}");
    }
    let opaque = (0..W).filter(|&x| alpha(x, H / 2) == 255).count();
    assert!((19..=22).contains(&opaque), "frame width ≈ 20.25 px, got {opaque}");
    // “fill”: no margins, the frame is cropped at the top and bottom
    let fill =
        kt_gpu::testkit::chain(&lead, vertical_frame(), &lead_ctx((36.0, 64.0), ConformRule::Fill));
    assert!(fill.rgba.chunks(4).all(|p| p[3] == 255), "fill has no transparent pixel");
    // “as is”: 36×64 centred on the 64×36 canvas, sticking out past the top and bottom edges
    let asis =
        kt_gpu::testkit::chain(&lead, vertical_frame(), &lead_ctx((36.0, 64.0), ConformRule::AsIs));
    let a2 = |x: u32, y: u32| asis.rgba[((y * W + x) * 4 + 3) as usize];
    assert_eq!(a2(0, 0), 0);
    assert_eq!(a2(W / 2, 0), 255, "as-is sticks out: column opaque to the edge");
    let opaque = (0..W).filter(|&x| a2(x, H / 2) == 255).count();
    assert!((35..=37).contains(&opaque), "as-is keeps 36 px, got {opaque}");
}

/// Test 717 (R.62): effects BEFORE the leading node work in the source space,
/// AFTER it on the canvas; a 90° rotation with zoom fills the canvas.
#[test]
fn t717_before_lead_is_source_space_after_is_canvas() {
    if kt_gpu::testkit::no_gpu(kt_plugins_builtin::install) {
        return;
    }
    kt_plugins_builtin::install();
    use kt_fx::conform::ConformRule;
    let vig = kt_model::FxInstance::plugin_with("vignette", &[1.0, 0.5, 0.5]).unwrap();
    let c = lead_ctx((36.0, 64.0), ConformRule::Fit);
    let before = kt_gpu::testkit::chain(&[vig.clone(), FxInstance::geometry()], vertical_frame(), &c);
    let after = kt_gpu::testkit::chain(&[FxInstance::geometry(), vig.clone()], vertical_frame(), &c);
    assert_eq!((before.w, before.h), (W, H));
    assert_eq!((after.w, after.h), (W, H));
    assert_ne!(before.rgba, after.rgba, "vignette in source space differs from canvas space");
    // a vignette IN THE SOURCE darkens its own side edges (a narrow
    // frame, the edge far from the centre); ON THE CANVAS the same column stands near the
    // centre of the canvas and barely darkens; in “after” it is lighter
    let px = |f: &Frame, x: u32, y: u32| {
        f.rgba[((y * W + x) * 4) as usize..((y * W + x) * 4 + 3) as usize].to_vec()
    };
    let lum = |p: Vec<u8>| p.iter().map(|&v| v as u32).sum::<u32>();
    let edge = W / 2 - 9; // the left edge of a 20.25 px frame centred on the canvas
    assert!(
        lum(px(&after, edge, H / 2)) > lum(px(&before, edge, H / 2)),
        "canvas-space vignette leaves the source edge brighter"
    );
    // a 90° rotation + zoom: the vertical source covers the whole canvas
    let mut g = kt_model::EventGeometry { rot: 90.0, zoom: 1.8, ..Default::default() };
    g.rule = kt_model::Conform::Fit;
    let rot = kt_gpu::testkit::chain(&[g.node()], vertical_frame(), &c);
    assert!(rot.rgba.chunks(4).all(|p| p[3] == 255), "rotated + zoomed source covers the canvas");
    let corner = &rot.rgba[0..3];
    assert_ne!(corner, &[0u8, 0, 0], "corner carries source pixels");
}

// ---- t4917 / t4918 / t4924 (color-curves; capability `video-fx`) --------------------------------

/// A color_curves slot carrying `rows` (the points under the row's name; a row left out is at its
/// default — the slot keeps no field for it).
fn curves_slot(rows: &[(&str, &[[f64; 2]])]) -> FxInstance {
    let mut slot = kt_model::PluginSlot::new(kt_plugin_api::Family::Fx, "color_curves").expect("color_curves is built in");
    for (name, pts) in rows {
        assert!(slot.set_curve(name, pts), "{name}");
    }
    FxInstance::Plugin(slot)
}

/// The colour kernel of the installed color_curves.
fn curves_kernel() -> &'static dyn kt_plugin_api::barrier::BarrierKernel {
    let p = kt_plugin_api::installed().expect("the built-ins are installed").get(kt_plugin_api::Family::Fx, "color_curves").expect("color_curves is built in");
    p.barrier().expect("a barrier kernel")
}

/// t4917 (color-curves): the table — the identity at the defaults row by row; a known curve gives
/// its rows within one code; the 768-row layout (the four tone maps, the hue rows and their luma
/// factor, the saturation factor); two builds of one slot are equal, and two slots that differ by
/// one point build different tables — the kernel sees the lists as they were set.
#[test]
fn t4917_the_table_of_the_curves() {
    kt_plugins_builtin::install();
    let b = curves_kernel();
    let g = kt_plugin_api::barrier::GpuCtx { w: 64, h: 36, res_scale: 1, alpha: Some(true), src_has_alpha: true, burst_index: 0, outputs: 0, inputs: 0, deep: false };
    let none: kt_plugin_api::barrier::CurveRead = &|_| None;

    // the defaults: the identity
    let t = b.table(0, &[], none, &g);
    assert_eq!(t.len(), 768, "the table's rows");
    for (c, r) in t[..256].iter().enumerate() {
        let want = [c as f32; 4];
        assert_eq!(*r, want, "tone row {c}: {:?} against {:?}", r, want);
    }
    for (hi, r) in t[256..512].iter().enumerate() {
        let _ = hi;
        assert_eq!(r[0], 0.0, "the hue shift at rest");
        assert_eq!((r[1], r[2], r[3]), (1.0, 1.0, 1.0), "the factors at rest");
    }
    for (si, r) in t[512..768].iter().enumerate() {
        let _ = si;
        assert_eq!(r[0], 1.0, "the saturation factor at rest");
    }

    // a known curve: the change's first variant on `luma`
    const S_CURVE: &[[f64; 2]] = &[[0.0, 0.0], [0.25, 0.2], [0.75, 0.8], [1.0, 1.0]];
    let curves: kt_plugin_api::barrier::CurveRead = &|n| (n == "luma").then(|| S_CURVE.to_vec());
    let t2 = b.table(0, &[], curves, &g);
    assert_eq!(t2.len(), 768);
    let a = |i: usize| t2[i][3] as usize;
    assert!((a(64) as i32 - 51).abs() <= 1, "row 64's luma map: {}", a(64));
    assert!((a(191) as i32 - 204).abs() <= 1, "row 191's luma map: {}", a(191));
    for (c, r) in t2[..256].iter().enumerate() {
        assert_eq!((r[0] as usize, r[1] as usize, r[2] as usize), (c, c, c), "the tone maps of red, green, blue stay the identity at {c}");
    }

    // two builds of one slot are equal; one point more is another table
    let t3 = b.table(0, &[], curves, &g);
    assert_eq!(t2, t3, "two builds equal");
    const S_CURVE_PLUS: &[[f64; 2]] = &[[0.0, 0.0], [0.25, 0.2], [0.5, 0.45], [0.75, 0.8], [1.0, 1.0]];
    let curves_plus: kt_plugin_api::barrier::CurveRead = &|n| (n == "luma").then(|| S_CURVE_PLUS.to_vec());
    let t4 = b.table(0, &[], curves_plus, &g);
    assert_ne!(t2, t4, "a point moved re-renders");
}

/// t4918 (color-curves): the attribute stage — Hue→Sat mutes only the selected hue, with the
/// falloff of the triple's boundaries; the stage's gate is off while the five rows are at rest,
/// and the neutral frame is the source byte for byte.
#[test]
fn t4918_the_attribute_stage_and_its_gate() {
    kt_plugins_builtin::install();
    let b = curves_kernel();
    let g = kt_plugin_api::barrier::GpuCtx { w: 64, h: 36, res_scale: 1, alpha: Some(true), src_has_alpha: true, burst_index: 0, outputs: 0, inputs: 0, deep: false };

    // the triple at the red hue, as the eyedropper places it (D7, "wrapped around for hue"): the
    // centre dragged down stands at BOTH ends of the closed hue domain (0 ≡ 1), the boundaries at
    // ±0.1 are at rest — so the falloff works on each side of the seam
    const TRIPLE: &[[f64; 2]] = &[[0.9, 0.5], [0.0, 0.1], [0.1, 0.5], [1.0, 0.1]];
    let curves: kt_plugin_api::barrier::CurveRead = &|n| (n == "hue_sat").then(|| TRIPLE.to_vec());
    let t = b.table(0, &[], curves, &g);
    let fs = |hi: usize| t[256 + hi][1];
    assert!((fs(0) - 0.2).abs() < 1e-6, "the centre mutes red: {}", fs(0));
    assert_eq!(fs(128), 1.0, "the opposite hue is untouched");
    assert_eq!(fs(229), 1.0, "the boundary is at rest");
    assert!(fs(230) < 1.0 && fs(230) > 0.99, "past the boundary the falloff begins: {}", fs(230));
    assert!(fs(250) < 1.0 && fs(250) > 0.2, "the falloff toward the seam: {}", fs(250));
    assert!((fs(255) - 0.2).abs() < 1e-6, "the wrapped centre at the seam's other side: {}", fs(255));

    // the gate: the graph's uniform has the stage off at rest, on when a row is set
    let mut nodes = Vec::new();
    let none: kt_plugin_api::barrier::CurveRead = &|_| None;
    b.gpu_values_curves(&[], none, &g, &mut nodes);
    assert_eq!(nodes.len(), 1, "one pass");
    let stage_gate = |nodes: &[kt_plugin_api::barrier::Node]| -> (u32, kt_plugin_api::barrier::Slot) {
        match &nodes[0] {
            kt_plugin_api::barrier::Node::Pass { u, inputs, .. } => (u[2], inputs[1].clone()),
            _ => panic!("one pass"),
        }
    };
    assert_eq!(stage_gate(&nodes).0, 0, "the stage off at rest");
    let mut nodes = Vec::new();
    b.gpu_values_curves(&[], curves, &g, &mut nodes);
    let (gate, second) = stage_gate(&nodes);
    assert_eq!(gate, 1, "the stage on with a set row");
    assert_eq!(second, kt_plugin_api::barrier::Slot::Table(0), "the pass reads the table");

    // the frame: the neutral changes no byte; with the triple, the red pixels lose saturation and
    // the others keep it
    if kt_gpu::testkit::no_gpu(kt_plugins_builtin::install) {
        return;
    }
    // the gradients may hold no saturated red: a patch of pure red and a patch of grey make the
    // muted-vs-kept question decidable (the frame has no Clone — the builder is asked twice)
    let patched = || {
        let mut f = test_frame();
        for y in 0..12u32 {
            for x in 0..20u32 {
                let i = ((y * 64 + x) * 4) as usize;
                f.rgba[i..i + 3].copy_from_slice(&[255, 40, 30]);
                f.rgba[i + 3] = 255;
                let j = (((24 + y) * 64 + x) * 4) as usize;
                f.rgba[j..j + 3].copy_from_slice(&[128, 128, 128]);
                f.rgba[j + 3] = 255;
            }
        }
        f
    };
    let src = patched();
    let neutral = kt_gpu::testkit::chain(std::slice::from_ref(&curves_slot(&[])), patched(), &ctx());
    assert_eq!(neutral.rgba, src.rgba, "the neutral is the identity byte for byte");
    let muted = kt_gpu::testkit::chain(std::slice::from_ref(&curves_slot(&[("hue_sat", TRIPLE)])), patched(), &ctx());
    let hsv = |f: &Frame| -> Vec<(f64, f64)> {
        f.rgba
            .chunks_exact(4)
            .map(|p| {
                let (r, g, b) = (p[0] as f64 / 255.0, p[1] as f64 / 255.0, p[2] as f64 / 255.0);
                let mx = r.max(g).max(b);
                let mn = r.min(g).min(b);
                let d = mx - mn;
                let s = if mx > 0.0 { d / mx } else { 0.0 };
                let h = if d <= 0.0 {
                    0.0
                } else if mx == r {
                    (((g - b) / d) / 6.0 + 1.0) % 1.0
                } else if mx == g {
                    ((b - r) / d + 2.0) / 6.0
                } else {
                    ((r - g) / d + 4.0) / 6.0
                };
                (h, s)
            })
            .collect()
    };
    let (src_hsv, muted_hsv) = (hsv(&src), hsv(&muted));
    let (mut red_before, mut red_after, mut other_before, mut other_after) = (0.0, 0.0, 0.0, 0.0);
    let (mut n_red, mut n_other) = (0.0, 0.0);
    for ((h, s), (_, ms)) in src_hsv.into_iter().zip(muted_hsv) {
        let dist = (1.0 - (h * 2.0 * std::f64::consts::PI).cos() / 2.0 * 2.0).min(1.0); // |1 − cos(2πh)|/2 ≈ hue distance to red
        if s > 0.05 {
            if dist < 0.15 {
                red_before += s;
                red_after += ms;
                n_red += 1.0;
            } else if h > 0.3 && h < 0.7 {
                other_before += s;
                other_after += ms;
                n_other += 1.0;
            }
        }
    }
    assert!(n_red > 5.0, "the test frame holds red pixels");
    assert!(red_after / n_red < red_before / n_red, "the red pixels lose saturation: {} against {}", red_after / n_red, red_before / n_red);
    if n_other > 0.0 {
        assert!((other_after / n_other - other_before / n_other).abs() < 1e-9, "the other hues keep their saturation");
    }
}

/// t4924 (color-curves): the hue domain is closed — a selection centred at x = 0.99 with the
/// boundaries at 0.89 and 0.09 is ONE bump across the seam, continuous at 0 ≡ 1 and monotone on
/// each side of the centre.
#[test]
fn t4924_the_hue_seam_is_closed() {
    kt_plugins_builtin::install();
    let b = curves_kernel();
    let g = kt_plugin_api::barrier::GpuCtx { w: 64, h: 36, res_scale: 1, alpha: Some(true), src_has_alpha: true, burst_index: 0, outputs: 0, inputs: 0, deep: false };
    const BUMP: &[[f64; 2]] = &[[0.89, 0.5], [0.99, 0.7], [0.09, 0.5]];
    let curves: kt_plugin_api::barrier::CurveRead = &|n| (n == "hue_hue").then(|| BUMP.to_vec());
    let t = b.table(0, &[], curves, &g);
    let shift = |row: usize| t[256 + row][0] as f64;
    let top = |row: usize| t[256 + row][0] as f64 + 0.5;
    // one bump: the rows before the seam and after it hold the same curve, continuous
    assert!((shift(255) - shift(0)).abs() < 0.02, "continuous at the seam: {} against {}", shift(255), shift(0));
    // monotone rising to the centre (x 0.89..0.99 = rows 227..252), monotone falling past it —
    // over the seam — back to the boundary (rows 0..23)
    for row in 227..251 {
        assert!(top(row + 1) >= top(row), "the rise fell back at row {row}");
    }
    for row in 252..255 {
        assert!(top(row + 1) <= top(row), "the fall rose back at row {row}");
    }
    for row in 0..23 {
        assert!(top(row + 1) <= top(row), "the fall rose back at row {row}");
    }
    assert!(top(252) > 0.6, "the bump is high at its centre: {}", top(252));
}

// ---- t4923 (color-curves section B, the deep form; capability `video-fx`) ----------------------

/// The first variant's curve on the luma row: a tone curve that lifts the top, its white point at
/// `x = 1` and its white-end slope `(1 − 0.8)/(1 − 0.75) = 0.8`.
const S_CURVE_LUMA: &[[f64; 2]] = &[[0.0, 0.0], [0.25, 0.2], [0.75, 0.8], [1.0, 1.0]];

/// The f32 of one linear-light channel out of the deep run's f16 bytes.
fn deep_channel(row: &[u8], p: usize, c: usize) -> f32 {
    let i = p * 8 + c * 2;
    kt_plugin_api::f16::f32_of(u16::from_le_bytes([row[i], row[i + 1]]))
}

/// t4923 (color-curves B.1, the deep form; the delta's "A value beyond white in a 16-bit plan"):
/// the plugin is declared `Decl.extended`, it is NO island in a deep plan, and a highlight above
/// white FOLLOWS the luma curve — the white-end slope 0.8 continues past white, so a 1.5 grey comes
/// back at 1.4 within the deep tolerance (an island would give it back WHOLE: its 8-bit kernel never
/// sees the past-white value). The measured form (design D4): 4096 tone rows over the encoded
/// extended range, two-row interpolation; the deep pass against its f64 mirror within 0.002 — the
/// t3890 class. The 8-bit run of the same chain equals its own bytes — the table applied by hand.
#[test]
fn t4923_the_deep_form_follows_the_curve_past_white() {
    kt_plugins_builtin::install();
    let b = curves_kernel();
    let m = kt_plugin_api::installed()
        .expect("the built-ins are installed")
        .get(kt_plugin_api::Family::Fx, "color_curves")
        .expect("color_curves is built in")
        .manifest();

    // the declaration and the mark (hdr-sources-to-sdr D12)
    assert!(m.decl.extended, "color_curves is declared extended");
    let slot = curves_slot(&[("luma", S_CURVE_LUMA)]);
    assert!(!kt_fx::plan::is_island_effect(&slot), "the curves are no island: they go beyond white");
    let plan = kt_fx::plan::plan_chain_in(std::slice::from_ref(&slot), W, H, 1, W, H, 0.5, None, 0, &[], None, true);
    assert!(
        plan.ops.iter().all(|o| !matches!(o, kt_fx::plan::PlanOp::Island { .. })),
        "the deep plan of the curves carries no island edges"
    );

    // THE TABLES (design D4, the measured numbers): the 8-bit table is today's 768 rows bit
    // for bit; the deep tone table is 4096 rows over the encoded extended range — the
    // identity's rows collinear, their reads EXACT for every code, the S-curve's rows its own
    // unrounded values at the SDR codes and the white-end slope continued past white — and
    // the attribute rows live in table 1 in BOTH forms.
    let curves: kt_plugin_api::barrier::CurveRead = &|n| (n == "luma").then(|| S_CURVE_LUMA.to_vec());
    let g8 = kt_plugin_api::barrier::GpuCtx { w: W, h: H, res_scale: 1, alpha: Some(true), src_has_alpha: true, burst_index: 0, outputs: 0, inputs: 0, deep: false };
    let t8 = b.table(0, &[], curves, &g8);
    assert_eq!(t8.len(), 768, "the 8-bit table's rows are today's");
    let deep_ctx = kt_plugin_api::barrier::GpuCtx { w: W, h: H, res_scale: 1, alpha: Some(true), src_has_alpha: true, burst_index: 0, outputs: 0, inputs: 0, deep: true };
    let td = b.table(0, &[], curves, &deep_ctx);
    assert_eq!(td.len(), kt_plugin_api::barrier::MAX_TABLE, "the deep tone table's rows");
    let none: kt_plugin_api::barrier::CurveRead = &|_| None;
    let ti = b.table(0, &[], none, &deep_ctx);
    for (r, row) in ti.iter().enumerate() {
        let e = r as f64 / 4.0;
        let want = [e as f32; 4];
        assert_eq!(*row, want, "the identity deep row at the code {e}");
    }
    let want_row = |e: f64| -> f64 { kt_plugin_api::curve::curve_at(kt_plugin_api::curve::CurveShape::Tone, S_CURVE_LUMA, e / 255.0) * 255.0 };
    for c in 0..256usize {
        assert!(
            (td[c * 4][3] as f64 - want_row(c as f64)).abs() <= 1e-3,
            "the S-curve's deep row at the code {c}: {} against {}",
            td[c * 4][3],
            want_row(c as f64)
        );
    }
    // past white the white-end slope 0.8 continues in linear light: the last row is the
    // extension's own value at the top code 1023.75
    let e = 1023.75f64;
    let want_top = (1.0 + 0.8 * ((e / 255.0).powf(2.4) - 1.0)).powf(1.0 / 2.4) * 255.0;
    assert!(
        (td[4095][3] as f64 - want_top).abs() <= 0.01,
        "the past-white row continues the slope: {} against {want_top}",
        td[4095][3]
    );
    let td2 = b.table(0, &[], curves, &deep_ctx);
    assert_eq!(td, td2, "two builds of the deep table are equal");
    let ta = b.table(1, &[], curves, &deep_ctx);
    assert_eq!(ta.len(), 512, "the attribute table's rows");
    assert_eq!(ta[..256], t8[256..512], "the hue rows of the two tables agree");
    assert_eq!(ta[256..], t8[512..768], "the saturation rows of the two tables agree");

    // the deep run: the left half 1.5 linear (the HDR highlight), the right 0.3, opaque
    if kt_gpu::testkit::no_gpu(kt_plugins_builtin::install) {
        return;
    }
    let half_tone = |x: u32, _y: u32| if x < W / 2 { [1.5f32, 1.5, 1.5, 1.0] } else { [0.3f32, 0.3, 0.3, 1.0] };
    let out = kt_gpu::testkit::chain_deep(&[curves_slot(&[("luma", S_CURVE_LUMA)])], kt_gpu::testkit::deep_frame(W, H, half_tone), &ctx());
    assert_eq!(out.len(), (W * H * 8) as usize, "the deep run answers in the deep form");
    // the highlight follows the curve: 1 + 0.8·(1.5 − 1) = 1.4 in linear light
    let p = (H as usize / 2 * W as usize + W as usize / 4) as usize;
    for c in 0..3 {
        let got = deep_channel(&out, p, c);
        assert!(
            (got - 1.4).abs() <= 0.002,
            "the highlight follows the luma curve past white ch{c}: {got} against 1.4"
        );
    }
    // the 0.3 side: the luma curve lifts the midtones, the colour keeps its hue (the grey stays grey)
    let p3 = (H as usize / 2 * W as usize + 3 * W as usize / 4) as usize;
    let g3 = deep_channel(&out, p3, 0);
    for c in 1..3 {
        assert!(
            (deep_channel(&out, p3, c) - g3).abs() <= 0.002,
            "the lifted grey stays grey ch{c}"
        );
    }
    // two runs on one device are byte-equal
    let again = kt_gpu::testkit::chain_deep(&[curves_slot(&[("luma", S_CURVE_LUMA)])], kt_gpu::testkit::deep_frame(W, H, half_tone), &ctx());
    assert_eq!(out, again, "two deep runs on one device are byte-equal");

    // the 8-bit run of the same chain equals its own bytes — the table applied by hand (the
    // deep work never moved the 8-bit path); the source bytes are the codes the 8-bit world
    // holds: the SDR white for the highlight, enc(0.3) rounded for the grey
    let source = |x: u32| if x < W / 2 { 255u8 } else { 154u8 };
    let mut input8 = Vec::with_capacity((W * H * 4) as usize);
    let mut rgba8 = Vec::with_capacity((W * H * 4) as usize);
    for _y in 0..H {
        for x in 0..W {
            let code = source(x);
            input8.extend_from_slice(&[code, code, code, 255]);
            let (r0, g0, b0) = (t8[code as usize][0] as u32, t8[code as usize][1] as u32, t8[code as usize][2] as u32);
            let y8 = (77 * r0 + 150 * g0 + 29 * b0) / 256;
            let ly = t8[y8 as usize][3] as u32;
            let scale = |c: u32| -> u32 { if y8 == 0 { 0 } else { (2 * c * ly + y8) / (2 * y8) } };
            rgba8.extend_from_slice(&[scale(r0) as u8, scale(g0) as u8, scale(b0) as u8, 255]);
        }
    }
    let plain = kt_gpu::testkit::chain(&[curves_slot(&[("luma", S_CURVE_LUMA)])], Frame { w: W, h: H, rgba: input8, has_alpha: false }, &ctx());
    assert_eq!(plain.rgba, rgba8, "the 8-bit run of the same chain equals its own bytes");
}
