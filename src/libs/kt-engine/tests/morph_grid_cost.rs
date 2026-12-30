//! Test 946 (morpher-event-grid-cost, D4): the owner's case, built in code.
//!
//! ktprompts 26.10.18 item 8: "an event grid in the morpher with automation 0 → 12×30 →
//! 12×10 → 0 drops fps". The scene is ours (R.67 — not the owner's project): a synthetic
//! 960×540 source, a morpher block over it with an event grid whose counts are automated
//! 1×1 → 12×30 → 12×10 → 1×1, with fades at both ends (so the strength slot is live).

use kt_engine::VideoRenderer;
use kt_media::synthetic::{AudioPattern, SyntheticSource};
use kt_model::*;
use kt_time::Tick;

const W: u32 = 960;
const H: u32 = 540;
const SEC: i64 = 90_000;

fn curve(param: &str, vals: [f64; 4]) -> ParamCurve {
    ParamCurve {
        param: param.into(),
        keys: AutoKey::linear(
            [0, 2, 4, 6].iter().zip(vals).map(|(s, v)| AutoKey::at(Tick(s * SEC), v)).collect(),
        ),
        source: Default::default(),
    }
}

/// The owner's case: one event on the source, a morpher block with an automated grid over it.
pub fn owner_case() -> Project {
    let mut p = Project::new(ProjectSettings {
        fps: 30,
        width: W,
        height: H,
        sample_rate: 48000,
        pitch_engine: Default::default(),
        default_shape: Default::default(),
        conform: Default::default(),
        settings_explicit: false, precision: Default::default(),
    });
    p.media.push(MediaRef::new(MediaId(1), "synth:ramp"));
    p.clips.push(ClipEvent {
        role: None, holds: Vec::new(),
        trackers: Vec::new(),
        r#gen: None,
        gen_auto: Vec::new(),
        gen_source: None,
        overrides: Vec::new(),
        geometry: Default::default(),
        geometry_pos: 0,
        geometry_auto: Vec::new(),
        masks: Default::default(),
        id: ClipId(1),
        link_group: None,
        kind: ClipKind::Video,
        lane: 0,
        start: Tick(0),
        duration: Tick(6 * SEC),
        source_in: Tick(0),
        media: MediaId(1),
        gain_db: 0.0,
        reversed: false,
        fx: Vec::new(),
        fx_bypass: Vec::new(),
        fx_auto: vec![],
        opacity: 1.0,
        fx_off: false,
        fx_in: Vec::new(),
    });
    p.ensure_tracks(LaneKind::Morph, 1);
    p.morphers.push(MorpherEvent {
        id: MorphId(1),
        lane: 0,
        start: Tick(0),
        duration: Tick(6 * SEC),
        targets: MorphTargets::Clips { ids: vec![ClipId(1)] },
        patch: MorphPatch {
            video_fx: vec![kt_model::FxInstance::plugin_with("event_grid", &[1.0, 1.0, 0.0]).unwrap()],
            video_auto: vec![vec![
                curve("cols", [1.0, 12.0, 12.0, 1.0]),
                curve("rows", [1.0, 30.0, 10.0, 1.0]),
            ]],
            ..Default::default()
        },
        timed: true,
        strength: 1.0,
        fade_in: Tick(SEC / 2),
        fade_out: Tick(SEC / 2),
        enabled: true,
    });
    p.validate().expect("the owner's case is a valid project");
    p
}

/// Compose a frame at `t` with ONE renderer (the cache warmed with exactly the layers the plan
/// names), and the cost the CPU executor reported for it.
fn frame(vr: &mut VideoRenderer, t: Tick) -> (Vec<u8>, kt_fx::video::FrameCost) {
    use kt_media::MediaSource;
    let cache = kt_cache::BurstCache::new(kt_cache::CacheConfig::default());
    let q = kt_media::Quality::new(W, H);
    let mut synth = SyntheticSource::new(Tick(SEC * 60), AudioPattern::Silence);
    for (media, src_pts, dq) in vr.layers_at(t, q) {
        let f = synth.read_video_frame(src_pts, Some(dq)).unwrap();
        cache.insert_video(
            kt_engine::source_id(media),
            Some(dq),
            kt_engine::video_cache_idx(src_pts),
            std::sync::Arc::new(f),
        );
    }
    // the frame and its cost under one hold of the shared engine: t946 composes on it in parallel
    let (out, complete, cost) = kt_gpu::testkit::compose_measured(vr, &cache, t, q);
    assert!(complete, "frame {t:?}: all layers are warm");
    (out, cost)
}

/// Every other pixel of every other row: the stored picture of a frame (a quarter of its bytes, every cell
/// of the 12×30 grid still crossed by several samples).
const PICK: u32 = 2;

fn picked(bytes: &[u8]) -> Vec<u8> {
    let (pw, ph) = (W / PICK, H / PICK);
    let mut out = Vec::with_capacity((pw * ph * 4) as usize);
    for y in 0..ph {
        for x in 0..pw {
            let at = (((y * PICK) * W + x * PICK) * 4) as usize;
            out.extend_from_slice(&bytes[at..at + 4]);
        }
    }
    out
}

/// Render the range with ONE renderer; returns the picked frames and the costliest frame.
fn render_range(p: &Project) -> (Vec<Vec<u8>>, (Tick, kt_fx::video::FrameCost)) {
    // ONE renderer for the whole range: the automation moves per frame through the compiled
    // plan, nothing is rebuilt — and the frames equal those of a fresh renderer per frame
    let mut vr = VideoRenderer::new(p);
    let mut frames = Vec::new();
    let mut peak = (Tick(0), kt_fx::video::FrameCost::default());
    for k in 0..12 {
        let t = Tick(k * SEC / 2);
        let (bytes, cost) = frame(&mut vr, t);
        if k % 4 == 1 {
            let (fresh, _) = frame(&mut VideoRenderer::new(p), t);
            assert!(fresh == bytes, "at {t:?} a fresh renderer gives other bytes");
        }
        frames.push(picked(&bytes));
        if cost.subsamples > peak.1.subsamples {
            peak = (t, cost);
        }
    }
    (frames, peak)
}

/// The owner's case holds its stored frames (determinism-relaxed D5; the range was first recorded on
/// the CPU composite before morpher-event-grid-cost's executor change): the tile rule and the
/// strength-0 skip must not move them past GEOM.
#[test]
fn t946_owner_grid_case_renders_the_same() {
    if kt_gpu::testkit::no_gpu(kt_plugins_builtin::install) {
        return;
    }
    kt_plugins_builtin::install();
    let (got, peak) = render_range(&owner_case());
    eprintln!("t946 peak cost {peak:?}");
    let refs = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("references");
    let want = kt_time::testing::reference(&refs, "t946_range", || got.concat());
    let size = (W / PICK * H / PICK * 4) as usize;
    assert_eq!(want.len(), size * got.len(), "the stored range has 12 frames");
    for (k, (w, g)) in want.chunks(size).zip(&got).enumerate() {
        kt_gpu::assert_frames_close(w, g, W / PICK, H / PICK, kt_gpu::FrameTol::GEOM, &format!("t946 frame {k}"));
    }
}

/// The cost bound of the owner's case: at 12×30 (t = 2 s) and 12×10 (t = 4 s) a frame reads one
/// cell — under a hundredth of the full 16-tap pass. Before the tile rule both read the full
/// pass: "the peak frame at Tick(45000) reads 8294400 sub-samples, the full 16-tap pass is
/// 8294400". The frames where the automated grid passes through EXACTLY 3 cells on an axis keep
/// the full pass (3 taps, refused — see `grid_tile`); they are the range's peak now, and no frame
/// costs more than before.
#[test]
fn t946b_owner_grid_case_cost_is_bounded() {
    if kt_gpu::testkit::no_gpu(kt_plugins_builtin::install) {
        return;
    }
    kt_plugins_builtin::install();
    let p = owner_case();
    let full = W as u64 * H as u64 * 16;
    let mut vr = VideoRenderer::new(&p);
    for (s, what) in [(2, "12×30"), (4, "12×10")] {
        let (_, cost) = frame(&mut vr, Tick(s * SEC));
        assert!(
            cost.subsamples * 100 <= full,
            "{what} at {s} s reads {} sub-samples, the full 16-tap pass is {full}",
            cost.subsamples
        );
    }
    let (_, peak) = render_range(&p);
    assert!(peak.1.subsamples < full, "some frame still reads the full 16-tap pass: {peak:?}");
}

/// Test 945 (morpher-event-grid-cost, D3): a strength slot at exactly 0 skips the layer's slice.
///
/// At t = 0 the block's fade-in puts the strength at 0: the frame must be the frame WITHOUT the
/// layer (what `blend(dry, wet, 0)` always gave), and the grid must not run — no sub-samples,
/// one mix of the dry side with itself. A strength just above 0 still runs the grid.
#[test]
fn t945_strength_zero_skips_the_layer() {
    if kt_gpu::testkit::no_gpu(kt_plugins_builtin::install) {
        return;
    }
    kt_plugins_builtin::install();
    let p = owner_case();
    let mut bare = p.clone();
    bare.morphers.clear();
    let (want, _) = frame(&mut VideoRenderer::new(&bare), Tick(0));
    let mut vr = VideoRenderer::new(&p);
    let (got, cost) = frame(&mut vr, Tick(0));
    assert!(got == want, "strength 0 gave other bytes than the frame without the layer");
    assert_eq!(
        (cost.subsamples, cost.snapshots, cost.mixes),
        (0, 1, 1),
        "strength 0 still computed the grid: {cost:?}"
    );
    // one frame in (strength 1/15): the grid runs
    let (_, cost) = frame(&mut vr, Tick(SEC / 30));
    assert!(cost.subsamples > 0, "a strength above 0 must run the layer: {cost:?}");
}

/// t1939: a frame's cost is read with the frame. The test kit shares ONE engine per test process,
/// and `last_cost` after a composite is whatever composed last: under load t946 (in parallel)
/// composed between t946b's frame and its read, and t946b counted 318720 sub-samples of another
/// frame against its bound of 82944. Here the interleaving is made on purpose: frame A, then frame
/// B on the same engine; A's measured cost is A's, while the engine's last cost is B's.
#[test]
fn t1939_a_frames_cost_is_read_with_the_frame() {
    if kt_gpu::testkit::no_gpu(kt_plugins_builtin::install) {
        return;
    }
    kt_plugins_builtin::install();
    let p = owner_case();
    let vr = VideoRenderer::new(&p);
    let q = kt_media::Quality::new(W, H);
    let warm = |t: Tick| {
        use kt_media::MediaSource;
        let cache = kt_cache::BurstCache::new(kt_cache::CacheConfig::default());
        let mut synth = SyntheticSource::new(Tick(SEC * 60), AudioPattern::Silence);
        for (media, src_pts, dq) in vr.layers_at(t, q) {
            let f = synth.read_video_frame(src_pts, Some(dq)).unwrap();
            cache.insert_video(kt_engine::source_id(media), Some(dq), kt_engine::video_cache_idx(src_pts), std::sync::Arc::new(f));
        }
        cache
    };
    let (ca, cb) = (warm(Tick(2 * SEC)), warm(Tick(SEC / 2)));
    let (_, _, a) = kt_gpu::testkit::compose_measured(&vr, &ca, Tick(2 * SEC), q);
    let (_, _, b) = kt_gpu::testkit::compose_measured(&vr, &cb, Tick(SEC / 2), q);
    assert_ne!(a.subsamples, b.subsamples, "scene guard: the two frames cost differently");
    use kt_engine::VideoGpuExec as _;
    assert_eq!(kt_gpu::testkit::engine().last_cost(), b, "the engine's last cost is the last frame's");
    let (_, _, again) = kt_gpu::testkit::compose_measured(&vr, &ca, Tick(2 * SEC), q);
    assert_eq!(again, a, "a measured frame reports its own cost, whatever composed before it");
}
