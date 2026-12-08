//! wand-follow S3 (D2–D4): the player's follow pass lays a seed's path from its keys with a source of its own, the plan
//! reads it, a new key lays only its own spans, a disc that leaves the picture is lost there, and the pass waits while
//! playing and says so.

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
        if p.of > 0 && p.done == p.of && !p.waiting_for_play {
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
    laid(&pl, "the first pass");
    for k in [0i64, 30, 59] {
        let s = at(&pl, &p, k).unwrap_or_else(|| panic!("frame {k}: no path"));
        let (cx, cy) = across(k);
        let (px, py) = (s.x * W as f64, s.y * H as f64);
        assert!(!s.lost && (px - cx).hypot(py - cy) <= R, "frame {k}: the seed at ({px:.1}, {py:.1}) is off the disc at ({cx:.1}, {cy:.1}): {s:?}");
    }
    let before: Vec<_> = (0..=40).map(|k| at(&pl, &p, k)).collect();
    let read = pl.wand_follow().frames_read();
    // a key at frame 50 where the disc is
    let p2 = project(across, &[30, 50]);
    pl.set_project(p2.clone());
    let deadline = kt_time::test_deadline();
    while pl.wand_follow().frames_read() == read {
        assert!(std::time::Instant::now() < deadline, "the new key was never laid");
        std::thread::sleep(Duration::from_millis(10));
    }
    laid(&pl, "the new key");
    let ticks = pl.wand_follow().ticks_read_since(read);
    let frames: Vec<i64> = ticks.iter().map(|t| t / STEP).collect();
    assert!(ticks.iter().all(|t| (41 * STEP..=59 * STEP).contains(t)), "the pass read outside the new key's spans: {frames:?}");
    // the key's two half-spans each start at its own frame: 50 back to 41, 50 on to 59
    assert_eq!(ticks.len(), 20, "frames 41–59 once each, frame 50 once per span: {frames:?}");
    let after: Vec<_> = (0..=40).map(|k| at(&pl, &p2, k)).collect();
    assert_eq!(before, after, "frames 0–40 moved");
}

/// Test t4623 (wand-follow D1.4, D5): a disc that leaves the picture on the right makes the seed lost there; after it the
/// seed holds its last position.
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
}

/// Test t4624 (wand-follow D4), the play's half: a pass with spans to lay waits while the player plays and says so,
/// reading no frame; at the pause it goes on and finishes.
#[test]
fn t4624_the_pass_waits_while_playing_and_says_so() {
    alone::own_process!();
    let p = project(across, &[30]);
    let (pl, _ring) = Player::new(p.clone(), vec![(MediaId(1), Box::new(Disc::new(across)) as Box<dyn MediaSource>)]);
    pl.play();
    pl.wand_follow().set_config(Some(Config { open: Arc::new(|_| Some(Box::new(Disc::new(across)) as Box<dyn MediaSource>)), root: None }));
    let deadline = kt_time::test_deadline();
    while !pl.wand_follow().progress().waiting_for_play {
        assert!(std::time::Instant::now() < deadline, "the pass never said it waits for the play: {:?}", pl.wand_follow().progress());
        std::thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(pl.wand_follow().frames_read(), 0, "the pass read frames while playing");
    pl.pause();
    let done = laid(&pl, "after the pause");
    assert!(done.of >= 60, "both spans of the event: {done:?}");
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
