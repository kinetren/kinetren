//! wand-follow S3 (D2–D4): the player's follow pass lays a seed's path from its keys with a source of its own, the plan
//! reads it, a new key lays only its own spans, a disc that leaves the picture is lost there, the pass runs while a loop
//! plays (the loop's spans first), and an export lays what its range lacks before its first frame.

// the pass, its store and the player's threads are the process's: each test runs alone under `cargo test`
#[path = "../../../apps/kt-app/src/alone.rs"]
mod alone;

use kt_engine::Player;
use kt_engine::wand_follow::{Config, Progress};
use kt_engine::wand_paths::{WandFacts, half_spans, path_key, refs, seed_at};
use kt_media::{AudioBurst, MediaError, MediaInfo, MediaSource, Quality, SourceIdent, VideoFrame};
use kt_model::*;
use kt_time::Tick;
use std::sync::Arc;
use std::time::Duration;

const W: u32 = 320;
const H: u32 = 180;
const STEP: i64 = 3_000;
const R: f64 = 18.0;

/// A red disc crossing a textured grey wall; `centre(frame)` says where.
#[derive(Clone)]
struct Disc {
    info: MediaInfo,
    centre: fn(i64) -> (f64, f64),
}

impl Disc {
    fn new(centre: fn(i64) -> (f64, f64)) -> Disc {
        Disc {
            info: MediaInfo { duration: Tick(60 * STEP), has_video: true, has_audio: false, fps: Some((30, 1)), width: W, height: H, sar: (1, 1), still: false },
            centre,
        }
    }
}

impl MediaSource for Disc {
    fn info(&self) -> &MediaInfo {
        &self.info
    }
    fn identity(&self) -> Option<SourceIdent> {
        Some(SourceIdent { key: 0xd15c_0001, durable: true })
    }
    fn read_audio_burst(&mut self, idx: i64) -> Result<AudioBurst, MediaError> {
        Ok(AudioBurst::silence(idx))
    }
    fn read_video_frame(&mut self, pts: Tick, quality: Option<Quality>) -> Result<VideoFrame, MediaError> {
        let q = quality.unwrap_or(Quality { width: W, height: H });
        let k = pts.0.div_euclid(STEP);
        let (cx, cy) = (self.centre)(k);
        let (sx, sy) = (q.width as f64 / W as f64, q.height as f64 / H as f64);
        let mut rgba = vec![0u8; (q.width * q.height * 4) as usize];
        for y in 0..q.height {
            for x in 0..q.width {
                let (fx, fy) = ((x as f64 + 0.5) / sx, (y as f64 + 0.5) / sy);
                let c = if (fx - cx).powi(2) + (fy - cy).powi(2) <= R * R {
                    [220, 30, 30]
                } else {
                    let cell = ((fx as u32) / 4).wrapping_mul(0x9E37_79B1) ^ ((fy as u32) / 4).wrapping_mul(0x85EB_CA77);
                    let g = 80 + (cell.wrapping_mul(0xC2B2_AE3D) >> 26) as u8;
                    [g, g, g]
                };
                let i = ((y * q.width + x) * 4) as usize;
                rgba[i..i + 4].copy_from_slice(&[c[0], c[1], c[2], 255]);
            }
        }
        Ok(VideoFrame { pts: Tick(k * STEP), width: q.width, height: q.height, rgba: rgba.into_boxed_slice(), has_alpha: false })
    }
    fn keyframe_before(&self, pts: Tick) -> Option<Tick> {
        Some(Tick(pts.0.max(0)))
    }
}

fn across(k: i64) -> (f64, f64) {
    (60.0 + 200.0 * k as f64 / 59.0, 90.0)
}

fn leaves(k: i64) -> (f64, f64) {
    (200.0 + 12.0 * (k as f64 - 30.0), 90.0)
}

fn settings() -> ProjectSettings {
    ProjectSettings {
        fps: 30,
        width: W,
        height: H,
        sample_rate: 48000,
        pitch_engine: Default::default(),
        default_shape: Default::default(),
        conform: Default::default(),
        settings_explicit: false,
    }
}

/// An event of the disc over 60 frames with a wand whose one seed is keyed on the disc at `keys` (frames).
fn project(centre: fn(i64) -> (f64, f64), keys: &[i64]) -> Project {
    kt_plugins_builtin::install();
    let mut p = Project::new(settings());
    p.media.push(MediaRef::new(MediaId(1), "disc"));
    let (x0, y0) = centre(keys[0]);
    let mut m = Mask::new(
        1,
        "Wand 1",
        MaskShape::Wand { seeds: vec![Seed { id: 0, x: x0 / W as f64, y: y0 / H as f64, sub: false, follow: true }], tol: 20.0, range: false, space: WandSpace::Rgb, fill: false },
    );
    for &k in keys {
        let (x, y) = centre(k);
        set_key(&mut m.auto, "s0.x", Tick(k * STEP), x / W as f64, SegShape::Linear);
        set_key(&mut m.auto, "s0.y", Tick(k * STEP), y / H as f64, SegShape::Linear);
    }
    let mut c = ClipEvent {
        holds: Vec::new(),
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
        duration: Tick(60 * STEP),
        source_in: Tick(0),
        media: MediaId(1),
        gain_db: 0.0,
        reversed: false,
        fx: vec![],
        fx_bypass: vec![],
        fx_auto: vec![],
        opacity: 1.0,
        fx_off: false,
        fx_in: Vec::new(),
    };
    c.masks.picture = vec![m];
    p.clips = vec![c].into();
    p.normalize();
    p.validate().unwrap();
    p
}

fn player(p: &Project, centre: fn(i64) -> (f64, f64)) -> Player {
    let (player, _ring) = Player::new(p.clone(), vec![(MediaId(1), Box::new(Disc::new(centre)) as Box<dyn MediaSource>)]);
    player.wand_follow().set_config(Some(Config { open: Arc::new(move |_| Some(Box::new(Disc::new(centre)) as Box<dyn MediaSource>)), root: None }));
    player
}

/// Wait until the pass has laid everything it was missing and stands.
fn laid(player: &Player, what: &str) -> Progress {
    let f = player.wand_follow();
    let deadline = kt_time::test_deadline();
    loop {
        let p = f.progress();
        if p.of > 0 && p.done == p.of {
            return p;
        }
        assert!(std::time::Instant::now() < deadline, "{what}: the pass never finished: {p:?}");
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// The seed's position at frame `k` as the plan reads it from the store.
fn at(player: &Player, p: &Project, k: i64) -> Option<kt_fx::wand_follow::Sample> {
    let m = &p.clips[0].masks.picture[0];
    let MaskShape::Wand { seeds, .. } = &m.shape else { unreachable!() };
    let r = refs(m, &seeds[0]).expect("the seed follows");
    let spans = half_spans(0, &r, 0, 60 * STEP, STEP);
    let facts = WandFacts::of(&m.shape).unwrap();
    let paths = player.wand_follow().paths.clone();
    seed_at(&spans, k * STEP, STEP, &paths, |s| path_key(0xd15c_0001, (W, H), s, facts, STEP)).flatten()
}

/// Test t4622 (wand-follow D2–D4): the player's pass lays a seed keyed on a moving disc at frame 30 over the whole event —
/// at frames 0, 30 and 59 it stands on the disc; a key added at frame 50 lays only that key's spans (the pass reads frames
/// 41–59, none past the material's last frame), frame 30's spans come from the store unchanged.
#[test]
fn t4622_the_pass_lays_a_path_and_a_new_key_lays_only_its_own() {
    alone::own_process!();
    let p = project(across, &[30]);
    let pl = player(&p, across);
    pl.wand_follow().record_reads(true);
    laid(&pl, "the first pass");
    for k in [0i64, 30, 59] {
        let s = at(&pl, &p, k).unwrap_or_else(|| panic!("frame {k}: no path"));
        let (cx, cy) = across(k);
        let (px, py) = (s.x * W as f64, s.y * H as f64);
        assert!(!s.lost && (px - cx).hypot(py - cy) <= R, "frame {k}: the seed at ({px:.1}, {py:.1}) is off the disc at ({cx:.1}, {cy:.1}): {s:?}");
    }
    // at its key the path is the key itself, not the analysis pixel it starts on
    let (kx, ky) = across(30);
    let s30 = at(&pl, &p, 30).unwrap();
    assert_eq!((s30.x, s30.y), (kx / W as f64, ky / H as f64), "the path does not pass through its key");
    let before: Vec<_> = (0..=40).map(|k| at(&pl, &p, k)).collect();
    let read = pl.wand_follow().frames_read();
    let recorded = pl.wand_follow().ticks_recorded();
    // a key at frame 50 where the disc is
    let p2 = project(across, &[30, 50]);
    pl.set_project(p2.clone());
    let deadline = kt_time::test_deadline();
    while pl.wand_follow().frames_read() == read {
        assert!(std::time::Instant::now() < deadline, "the new key was never laid");
        std::thread::sleep(Duration::from_millis(10));
    }
    laid(&pl, "the new key");
    let ticks = pl.wand_follow().ticks_read_since(recorded);
    let frames: Vec<i64> = ticks.iter().map(|t| t / STEP).collect();
    assert!(ticks.iter().all(|t| (41 * STEP..=59 * STEP).contains(t)), "the pass read outside the new key's spans: {frames:?}");
    // the key's two half-spans each start at its own frame: 50 back to 41, 50 on to 59
    assert_eq!(ticks.len(), 20, "frames 41–59 once each, frame 50 once per span: {frames:?}");
    let after: Vec<_> = (0..=40).map(|k| at(&pl, &p2, k)).collect();
    assert_eq!(before, after, "frames 0–40 moved");
}

/// Test t4623 (wand-follow D1.4, D5): a disc that leaves the picture on the right makes the seed lost there; after it the
/// seed holds its last position. The row's state says the frame (`mask_state`), and the preview's path has every frame
/// of the event with the key as its one reference (`seed_paths`).
#[test]
fn t4623_a_seed_is_lost_where_the_disc_leaves() {
    alone::own_process!();
    let p = project(leaves, &[30]);
    let pl = player(&p, leaves);
    laid(&pl, "the pass");
    let k = (30..60).find(|&k| at(&pl, &p, k).is_some_and(|s| s.lost)).expect("the disc left and the seed was never lost");
    // the disc's edge passes the picture's at frame 39 (cx + R > 320) and the disc is gone after frame 41
    assert!((39..=42).contains(&k), "lost at frame {k}; the disc leaves from frame 39 to 41");
    let held = at(&pl, &p, k).unwrap();
    for j in k..60 {
        let s = at(&pl, &p, j).unwrap();
        assert!(s.lost && (s.x, s.y) == (held.x, held.y), "frame {j}: the lost seed moved: {s:?}");
    }
    let f = pl.wand_follow();
    let at_mask = (ClipId(1), None, 1);
    let deadline = kt_time::test_deadline();
    let st = loop {
        match f.mask_state(at_mask) {
            Some(st) if st.laid => break st,
            st => assert!(std::time::Instant::now() < deadline, "the row's state never said laid: {st:?}"),
        }
        std::thread::sleep(Duration::from_millis(10));
    };
    // walked back from the key the disc leaves on the left too: the row says the earlier of the two onsets
    let back = (0..30).rev().find(|&j| at(&pl, &p, j).is_some_and(|s| s.lost)).expect("the disc leaves on the left too");
    assert_eq!(st.lost_at, Some(Tick(back.min(k) * STEP)), "the row says another frame than the paths (lost at {back} and {k})");
    assert_eq!(f.mask_state((ClipId(1), Some(0), 1)), None, "a slot's list holds no wand");
    let paths = f.seed_paths(&p, STEP, at_mask);
    assert_eq!(paths.len(), 1, "one following seed");
    assert_eq!(paths[0].refs, vec![Tick(30 * STEP)]);
    let ticks: Vec<i64> = paths[0].frames.iter().map(|(t, _)| t.0 / STEP).collect();
    assert_eq!(ticks, (0..60).collect::<Vec<_>>(), "every frame of the event once");
    assert_eq!(paths[0].frames[k as usize].1, at(&pl, &p, k).unwrap(), "the preview's path is the plan's");
}

/// Test t4624 (wand-follow D4, spec-engine's F1 on S3), the play's half: a seed keyed at frames 10 and 50, put while a
/// loop over frames 45–55 plays, is laid while the play goes on — the spans of the frame-50 key (the loop's) first —
/// and the pass ends with the transport still playing.
#[test]
fn t4624_the_pass_runs_while_a_loop_plays_its_spans_first() {
    alone::own_process!();
    let p = project(across, &[10, 50]);
    let (pl, _ring) = Player::new(p.clone(), vec![(MediaId(1), Box::new(Disc::new(across)) as Box<dyn MediaSource>)]);
    pl.set_loop_region(Some(kt_time::TickRange { start: Tick(45 * STEP), end: Tick(56 * STEP) }));
    pl.seek(Tick(45 * STEP));
    pl.play();
    assert!(pl.transport.is_playing());
    pl.wand_follow().record_reads(true);
    pl.wand_follow().set_config(Some(Config { open: Arc::new(|_| Some(Box::new(Disc::new(across)) as Box<dyn MediaSource>)), root: None }));
    let done = laid(&pl, "while playing");
    assert!(pl.transport.is_playing(), "the play stopped before the pass ended");
    assert!(done.of >= 60, "every span of the event: {done:?}");
    let frames: Vec<i64> = pl.wand_follow().ticks_read_since(0).iter().map(|t| t / STEP).collect();
    // the frame-50 key's spans: 50 back to 31 and 50 on to 59 (the midpoint to the frame-10 key is 30)
    let first = &frames[..frames.len().min(10)];
    assert!(first.iter().all(|k| (31..=59).contains(k)), "the loop's spans were not laid first: {frames:?}");
    for k in [45i64, 50, 55] {
        assert!(at(&pl, &p, k).is_some_and(|s| !s.lost), "frame {k} of the loop has no path");
    }
}

#[derive(Default)]
struct Frames(Vec<Vec<u8>>);
struct Copy;
impl kt_engine::export::ExportConverter for Copy {
    type Frame = Vec<u8>;
    fn convert(&mut self, rgba: &[u8], out: &mut Vec<u8>) -> std::io::Result<()> {
        out.clear();
        out.extend_from_slice(rgba);
        Ok(())
    }
}
impl kt_engine::export::ExportSink for Frames {
    type Frame = Vec<u8>;
    type Converter = Copy;
    fn converter(&self) -> std::io::Result<Copy> {
        Ok(Copy)
    }
    fn alloc_frame(&self) -> std::io::Result<Vec<u8>> {
        Ok(Vec::new())
    }
    fn write_video(&mut self, f: &Vec<u8>) -> std::io::Result<()> {
        self.0.push(f.clone());
        Ok(())
    }
    fn write_audio(&mut self, _: &[f32]) -> std::io::Result<()> {
        Ok(())
    }
}

/// Test t4624b (wand-follow D4), the export's half: an export handed the follow (`ExportBackends::wand`) lays the paths
/// its range lacks before its first frame — the serial and the pipelined export alike — and its frames equal an export
/// after the pass (which lays nothing more); with no follow the seeds stand at their key and the frames differ.
#[test]
fn t4624b_an_export_lays_the_paths_first_and_equals_a_render_after() {
    alone::own_process!();
    // the export composes on a video device (found-defects 1190): without one the test skips, as every test that exports
    if kt_gpu::testkit::no_gpu(kt_plugins_builtin::install) {
        eprintln!("t4624b skipped: no video device");
        return;
    }
    let p = project(across, &[30]);
    let q = kt_media::Quality { width: W, height: H };
    let never = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let srcs = || vec![(MediaId(1), Box::new(Disc::new(across)) as Box<dyn MediaSource>)];
    let render = |wand: Option<Arc<kt_engine::wand_follow::WandFollow>>, pipelined: bool| -> Vec<Vec<u8>> {
        let mut b = kt_gpu::testkit::backends();
        b.wand = wand;
        let mut out = Frames::default();
        if pipelined {
            kt_engine::export::render_pipelined_budget(&p, srcs(), srcs(), q, None, &b, &never, None, 64 << 20, &mut out).unwrap();
        } else {
            kt_engine::export::render_raw_video_range_with(&p, srcs(), q, None, &b, &never, |_| {}, |f| {
                out.0.push(f.to_vec());
                Ok(())
            })
            .unwrap();
        }
        out.0
    };
    let still = render(None, false);
    for pipelined in [false, true] {
        // a follow of its own and no player: only the export lays
        let wf = Arc::new(kt_engine::wand_follow::WandFollow::default());
        wf.set_config(Some(Config { open: Arc::new(|_| Some(Box::new(Disc::new(across)) as Box<dyn MediaSource>)), root: None }));
        let first = render(Some(wf.clone()), pipelined);
        let read = wf.frames_read();
        assert!(read >= 60, "pipelined {pipelined}: the export laid {read} frames, not the event's");
        assert_eq!(wf.progress().done, wf.progress().of, "pipelined {pipelined}: the pass did not finish");
        let after = render(Some(wf.clone()), pipelined);
        assert_eq!(wf.frames_read(), read, "pipelined {pipelined}: an export after the pass laid again");
        assert_eq!(first.len(), 60, "pipelined {pipelined}: the event's frames");
        assert!(first == after, "pipelined {pipelined}: the export that laid the paths differs from one after the pass");
        assert!(first != still, "pipelined {pipelined}: the followed seeds did not reach the export's frames");
    }
}

/// Test t4622b (wand-follow D3, the disk tier): a pass with the project's cache folder writes each span it laid under
/// `paths/`; a second player over the same folder (the next run of the program) reads the path from there and decodes
/// no frame, and its samples are the first player's.
#[test]
fn t4622b_a_laid_path_outlives_the_player() {
    alone::own_process!();
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("kinetren-cache");
    let p = project(across, &[30]);
    let with_folder = |root: &std::path::Path| {
        let (pl, _ring) = Player::new(p.clone(), vec![(MediaId(1), Box::new(Disc::new(across)) as Box<dyn MediaSource>)]);
        pl.wand_follow().set_config(Some(Config { open: Arc::new(|_| Some(Box::new(Disc::new(across)) as Box<dyn MediaSource>)), root: Some(root.to_path_buf()) }));
        pl
    };
    let first = with_folder(&root);
    laid(&first, "the first player");
    assert!(first.wand_follow().frames_read() >= 60, "the first player laid the event");
    // the pass counts a span's last frame before it keeps the span (the folder's write stands between): what was laid is
    // read once the store HOLDS it, as the second player's is below. Under wine that gap is milliseconds — the test read
    // the store inside it and found the last span missing (found-defects 1195)
    let deadline = kt_time::test_deadline();
    while (0..60).any(|k| at(&first, &p, k).is_none()) {
        assert!(std::time::Instant::now() < deadline, "the first player never kept the whole path");
        std::thread::sleep(Duration::from_millis(10));
    }
    let was: Vec<_> = (0..60).map(|k| at(&first, &p, k)).collect();
    drop(first);
    let n = std::fs::read_dir(root.join("paths")).map_or(0, |d| d.count());
    assert_eq!(n, 2, "both spans of the seed on disk");

    let second = with_folder(&root);
    let deadline = kt_time::test_deadline();
    while (0..60).any(|k| at(&second, &p, k).is_none()) {
        assert!(std::time::Instant::now() < deadline, "the second player never restored the path");
        std::thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(second.wand_follow().frames_read(), 0, "the second player decoded frames the folder holds");
    let now: Vec<_> = (0..60).map(|k| at(&second, &p, k)).collect();
    assert_eq!(was, now, "the restored path differs from the laid one");
}

/// Test t4629 (wand-follow D8.2, D8.4): nothing reads on where nothing follows. A wand on the video track over the disc
/// (a track's masks are static: no key, no path) and one on an event whose chain warps time (followed only with 2.4)
/// make the pass read no frame; the time-warped event's wand is published as not followed, with its reason, and the
/// track's has no row state at all.
#[test]
fn t4629_a_track_wand_and_an_unfollowed_wand_read_nothing() {
    alone::own_process!();
    let mut p = project(across, &[30]);
    // the wand moves to the video track that holds lane 0
    let wand = p.clips[0].masks.picture[0].clone();
    let track = p.tracks.iter_mut().find(|t| t.kind == LaneKind::Video).expect("a video track");
    track.masks = vec![Mask { auto: Vec::new(), ..wand.clone() }];
    let mut warped = p.clips[0].clone();
    p.clips[0].masks.picture.clear();
    // a second event of the disc, slowed: its wand keeps its key and is skipped
    (warped.id, warped.lane) = (ClipId(2), 1);
    warped.fx = vec![FxInstance::slowed_reverb(0.5, 0.0, 100.0)];
    warped.fx_bypass = vec![false];
    warped.fx_auto = vec![Vec::new()];
    p.clips.push(warped);
    p.normalize();
    p.validate().unwrap();
    let pl = player(&p, across);
    let f = pl.wand_follow();
    let deadline = kt_time::test_deadline();
    let st = loop {
        if let Some(st) = f.mask_state((ClipId(2), None, 1)) {
            break st;
        }
        assert!(std::time::Instant::now() < deadline, "the pass never looked at the slowed event's wand");
        std::thread::sleep(Duration::from_millis(10));
    };
    assert_eq!(st.unfollowed, Some(kt_engine::wand_follow::Unfollowed::TimeWarp), "the slowed event's wand is not said to be unfollowed: {st:?}");
    assert!(!st.laid && st.lost_at.is_none(), "an unfollowed wand claims a path: {st:?}");
    assert_eq!(f.mask_state((ClipId(1), None, 1)), None, "the event whose wand moved to the track has a row state");
    // the pass looked and found nothing to lay: it read no frame and counts none
    std::thread::sleep(Duration::from_millis(200));
    assert_eq!(f.frames_read(), 0, "the pass read frames where nothing follows");
    assert_eq!(f.progress(), Progress::default(), "the pass counted work where nothing follows");
}
