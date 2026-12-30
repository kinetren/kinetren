//! wand-follow S3 (D2–D4): the player's follow pass lays a seed's path from its keys with a source of its own, the plan
//! reads it, a new key lays only its own spans, a disc that leaves the picture is lost there, the pass runs while a loop
//! plays (the loop's spans first), and an export lays what its range lacks before its first frame.
//! S3b (2.4, D9): a composition is a source — an instance follows its composed picture, an event inside a composition and
//! an event under a time-stretch effect follow their source's frames; and a span the source cuts short is not asked again.

// the pass, its store and the player's threads are the process's: each test runs alone under `cargo test`
#[path = "../../../apps/kt-app/src/alone.rs"]
mod alone;

use kt_engine::Player;
use kt_engine::wand_follow::{Config, Progress};
use kt_engine::wand_paths::{Instance, WandFacts, half_spans, path_key, refs, seed_at};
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
            info: MediaInfo { duration: Tick(60 * STEP), has_video: true, has_audio: false, fps: Some((30, 1)), width: W, height: H, sar: (1, 1), still: false, start_tc: None },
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
        let q = quality.unwrap_or(Quality::new(W, H));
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
        Ok(VideoFrame::rgba8(Tick(k * STEP), q.width, q.height, rgba.into_boxed_slice(), false))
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
        settings_explicit: false, precision: Default::default(),
    }
}

/// An event of the disc over 60 frames with a wand whose one seed is keyed on the disc at `keys` (frames).
fn project(centre: fn(i64) -> (f64, f64), keys: &[i64]) -> Project {
    kt_plugins_builtin::install();
    let mut p = Project::new(settings());
    p.media.push(MediaRef::new(MediaId(1), "disc"));
    let m = wand(centre, keys, same);
    let mut c = event(1, 0, MediaId(1), 0, 0, 60);
    c.masks.picture = vec![m];
    p.clips = vec![c].into();
    p.normalize();
    p.validate().unwrap();
    p
}

fn player(p: &Project, centre: fn(i64) -> (f64, f64)) -> Player {
    let (player, _ring) = Player::new(p.clone(), vec![(MediaId(1), Box::new(Disc::new(centre)) as Box<dyn MediaSource>)]);
    player.wand_follow().set_config(Some(Config { open: Arc::new(move |_| Some(Box::new(Disc::new(centre)) as Box<dyn MediaSource>)), root: None, executor: None }));
    player
}

/// A project like `project`'s with its source maker: `shown` — the first frame the source does not
/// give, every frame when it is past the event; the keys and the cut sit on the frame grid
/// (found-defects 1266's lesson). The cut-span tests (t4807, t4822) read it.
fn wand_shown(centre: fn(i64) -> (f64, f64), keys: &[i64], shown: i64) -> (Project, impl Fn() -> Box<dyn MediaSource>) {
    let p = project(centre, keys);
    (
        p,
        move || -> Box<dyn MediaSource> {
            if shown >= 60 {
                Box::new(Disc::new(centre))
            } else {
                Box::new(Cut { disc: Disc::new(centre), from: shown })
            }
        },
    )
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
    pl.wand_follow().set_config(Some(Config { open: Arc::new(|_| Some(Box::new(Disc::new(across)) as Box<dyn MediaSource>)), root: None, executor: None }));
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
    let q = kt_media::Quality::new(W, H);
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
        wf.set_config(Some(Config { open: Arc::new(|_| Some(Box::new(Disc::new(across)) as Box<dyn MediaSource>)), root: None, executor: None }));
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
        pl.wand_follow().set_config(Some(Config {
            open: Arc::new(|_| Some(Box::new(Disc::new(across)) as Box<dyn MediaSource>)),
            root: Some(root.to_path_buf()),
            executor: None,
        }));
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

// ---- 2.4: a composition is a source (wand-follow D9) ---------------------------------------------------------------------

/// The disc's identity.
const DISC: u64 = 0xd15c_0001;

/// An event of a media over `frames` frames on `lane`: the body of a root event's, a reel's and an instance's.
fn event(id: u64, lane: u32, media: MediaId, start: i64, source_in: i64, frames: i64) -> ClipEvent {
    ClipEvent {
        role: None,
        holds: Vec::new(),
        trackers: Vec::new(),
        r#gen: None,
        gen_auto: Vec::new(),
        gen_source: None,
        overrides: Vec::new(),
        geometry: Default::default(),
        geometry_pos: 0,
        geometry_auto: Vec::new(),
        masks: Default::default(),
        id: ClipId(id),
        link_group: None,
        kind: ClipKind::Video,
        lane,
        start: Tick(start * STEP),
        duration: Tick(frames * STEP),
        source_in: Tick(source_in * STEP),
        media,
        gain_db: 0.0,
        reversed: false,
        fx: vec![],
        fx_bypass: vec![],
        fx_auto: vec![],
        opacity: 1.0,
        fx_off: false,
        fx_in: Vec::new(),
    }
}

/// The frame of the disc a key of the ruler shows: the same one, or — on an event slowed to half speed — the ruler's half.
fn same(k: i64) -> i64 {
    k
}

fn half(k: i64) -> i64 {
    k / 2
}

/// A wand whose one seed is keyed on the disc at the ruler's frames `keys`; `shown` says which frame of the disc each key shows.
fn wand(centre: fn(i64) -> (f64, f64), keys: &[i64], shown: fn(i64) -> i64) -> Mask {
    let (x0, y0) = centre(shown(keys[0]));
    let mut m = Mask::new(
        1,
        "Wand 1",
        MaskShape::Wand { seeds: vec![Seed { id: 0, x: x0 / W as f64, y: y0 / H as f64, sub: false, follow: true }], tol: 20.0, range: false, space: WandSpace::Rgb, fill: false },
    );
    for &k in keys {
        let (x, y) = centre(shown(k));
        set_key(&mut m.auto, "s0.x", Tick(k * STEP), x / W as f64, SegShape::Linear);
        set_key(&mut m.auto, "s0.y", Tick(k * STEP), y / H as f64, SegShape::Linear);
    }
    m
}

/// A project of the disc with these root events.
fn project_of(clips: Vec<ClipEvent>) -> Project {
    kt_plugins_builtin::install();
    let mut p = Project::new(settings());
    p.media.push(MediaRef::new(MediaId(1), "disc"));
    p.clips = clips.into();
    p.normalize();
    p.validate().unwrap();
    p
}

/// Slowed+Reverb at `rate` on `c` (minus runs the material backward); `blend` — its frame row on "blend" (a speed between whole frames
/// mixes a pair of adjacent source frames).
fn slow(c: &mut ClipEvent, rate: f64, blend: bool) {
    kt_plugins_builtin::install();
    let mut fx = FxInstance::slowed_reverb(rate, 0.0, 100.0);
    if blend {
        fx.set_param("frames", 1.0);
    }
    c.fx = vec![fx];
    c.fx_bypass = vec![false];
    c.fx_auto = vec![Vec::new()];
}

/// The composition `MediaId(2)` ("the reel"): the disc event `ClipId(2)` from its first frame for 60 frames, with a wand as asked.
fn reel(inner_wand: Option<Mask>) -> Sequence {
    let mut c = event(2, 0, MediaId(1), 0, 0, 60);
    c.masks.picture = inner_wand.into_iter().collect();
    let mut s = Sequence::new(MediaId(2), "the reel");
    s.clips = vec![c].into();
    s
}

/// The root's instance of the reel: `ClipId(1)`, from the reel's first frame for 60 frames, with a wand and Slowed as asked.
fn instance(wand: Option<Mask>, slowed: bool) -> ClipEvent {
    let mut c = event(1, 0, MediaId(2), 0, 0, 60);
    c.masks.picture = wand.into_iter().collect();
    if slowed {
        slow(&mut c, 0.5, false);
    }
    c
}

/// The root's instance `inst` of the first of the compositions `seqs` (the reel, `MediaId(2)`).
fn reel_project(inst: ClipEvent, seqs: Vec<Sequence>) -> Project {
    kt_plugins_builtin::install();
    let mut p = Project::new(settings());
    p.media.push(MediaRef::new(MediaId(1), "disc"));
    p.clips = vec![inst].into();
    p.sequences = seqs;
    p.normalize();
    p.validate().unwrap();
    p
}

/// A player over `p` with the follow configured: the test's opener (the disc for any path), an executor as asked, the folder as asked.
fn followed(p: &Project, centre: fn(i64) -> (f64, f64), executor: bool, root: Option<std::path::PathBuf>) -> Player {
    let (player, _ring) = Player::new(p.clone(), vec![(MediaId(1), Box::new(Disc::new(centre)) as Box<dyn MediaSource>)]);
    let exec: kt_engine::wand_follow::Executor = Arc::new(kt_gpu::wand_engine);
    player.wand_follow().set_config(Some(Config {
        open: Arc::new(move |_| Some(Box::new(Disc::new(centre)) as Box<dyn MediaSource>)),
        root,
        executor: executor.then_some(exec),
    }));
    player
}

/// Wait until the pass read a frame past `before`, then until it laid everything and stands.
fn laid_after(player: &Player, before: u64, what: &str) -> Progress {
    let f = player.wand_follow();
    let deadline = kt_time::test_deadline();
    while f.frames_read() <= before {
        assert!(std::time::Instant::now() < deadline, "{what}: the pass read nothing");
        std::thread::sleep(Duration::from_millis(10));
    }
    laid(player, what)
}

/// The content the instances of the reel share.
fn content(p: &Project) -> u64 {
    kt_engine::video::instance_content(p, MediaId(2), &[])
}

/// What the pass named the reel.
fn named(player: &Player, p: &Project) -> (u64, (u32, u32)) {
    match player.wand_follow().paths.instance(content(p)) {
        Some(Instance::Followed { ident, analysis }) => (ident, analysis),
        other => panic!("the pass did not name the reel: {other:?}"),
    }
}

fn one_seed(m: &Mask) -> Seed {
    let MaskShape::Wand { seeds, .. } = &m.shape else { unreachable!() };
    seeds[0]
}

/// The one seed's position at its own frame `k` as the plan reads it from the store: the wand `m`, its reference `r` in its own time.
fn seed_at_key(
    paths: &kt_engine::wand_paths::WandPaths,
    m: &Mask,
    r: &[(i64, f64, f64)],
    ident: u64,
    analysis: (u32, u32),
    k: i64,
) -> Option<kt_fx::wand_follow::Sample> {
    let facts = WandFacts::of(&m.shape).unwrap();
    seed_at(&half_spans(0, r, 0, 60 * STEP, STEP), k * STEP, STEP, paths, |s| path_key(ident, analysis, s, facts, STEP)).flatten()
}

/// Whether the seed stands on the disc at frame `k`, within `tol` pixels of its centre.
fn on_disc(s: &kt_fx::wand_follow::Sample, k: i64, tol: f64, what: &str) {
    let (cx, cy) = across(k);
    let (px, py) = (s.x * W as f64, s.y * H as f64);
    assert!(!s.lost && (px - cx).hypot(py - cy) <= tol, "{what}: frame {k}: the seed at ({px:.1}, {py:.1}) is off the disc at ({cx:.1}, {cy:.1}): {s:?}");
}

/// The seeds of the wands of the event `clip` as the plan puts them at the root's frame `k`: the reader's answer without an executor (no
/// frame is in the cache: the plan is incomplete, its masks are resolved all the same). `inner` — the event inside the instance's composition.
fn planned(paths: &Arc<kt_engine::wand_paths::WandPaths>, p: &Project, clip: ClipId, k: i64, inner: bool) -> Vec<Seed> {
    let _ = clip;
    let disc = Disc::new(across);
    let mut facts = kt_engine::video::SourceFacts::default();
    facts.observe(MediaId(1), disc.info());
    let cache = Arc::new(kt_cache::BurstCache::new(kt_cache::CacheConfig { max_audio_bytes: 1, max_video_bytes: 16 << 20 }));
    let mut video = kt_engine::VideoRenderer::new_with_facts(p, &facts);
    let src: &dyn MediaSource = &disc;
    kt_engine::export::adopt_sources(&cache, &mut video, [(MediaId(1), src)]);
    video.set_wand_paths(Some(paths.clone()));
    let plan = video.frame_plan(&cache, Tick(k * STEP), Quality::new(W, H));
    let seeds = |s: &kt_engine::video_plan::LayerSrc<'_>| {
        s.masks
            .iter()
            .flat_map(|op| op.masks.iter())
            .flat_map(|m| match &m.shape {
                MaskShape::Wand { seeds, .. } => seeds.clone(),
                _ => Vec::new(),
            })
            .collect::<Vec<Seed>>()
    };
    let Some(kt_engine::video_plan::PlanLayer::One { src, .. }) = plan.layers.first() else { panic!("frame {k}: no layer") };
    match (inner, src.input.nest()) {
        (false, _) => seeds(src),
        (true, Some(n)) => match n.plan.layers.first() {
            Some(kt_engine::video_plan::PlanLayer::One { src, .. }) => seeds(src),
            _ => panic!("frame {k}: the composition shows no layer"),
        },
        (true, None) => panic!("frame {k}: the instance's layer has no sub-plan (its path is not known, or it is not followed)"),
    }
}

/// Test t4627 (wand-follow D9.1, D9.2), the instance: a wand on a composition's instance follows the disc in the composition's COMPOSED
/// picture — the pass composes a frame and reads one picture back a frame (`wand_pictures`), on the composition's own time. Frames 0, 30
/// and 59 stand on the disc, within one analysis pixel of the path the file's own frames lay; the path is under the composition's key (a
/// root event of the disc with the same wand has none in that player), it outlives the player, and an instance under Slowed reads that
/// same path — nothing of the effect is in the key.
#[test]
fn t4627_an_instance_follows_its_composed_picture() {
    alone::own_process!();
    // the pass composes on a video device: without one the test skips, as every test that composes
    if kt_gpu::testkit::no_gpu(kt_plugins_builtin::install) {
        eprintln!("t4627 skipped: no video device");
        return;
    }
    let p = reel_project(instance(Some(wand(across, &[30], same)), false), vec![reel(None)]);
    let m = &p.clips[0].masks.picture[0];
    let r: Vec<(i64, f64, f64)> = refs(m, &one_seed(m)).expect("the seed follows");
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("kinetren-cache");
    let (pictures, reads) = (kt_gpu::wand_pictures(), kt_gpu::wand_reads());
    let pl = followed(&p, across, true, Some(root.clone()));
    let done = laid(&pl, "the instance's pass");
    let f = pl.wand_follow();
    assert!(done.of >= 60, "the instance's whole event: {done:?}");
    let composed = f.frames_read();
    assert!(composed >= 60, "the pass composed {composed} frames");
    // one composite and one readback a frame: the door counted each
    assert_eq!(kt_gpu::wand_pictures() - pictures, composed, "a composed frame is one picture through the door");
    assert_eq!(kt_gpu::wand_reads() - reads, composed, "a composed frame is one readback");
    let (ident, analysis) = named(&pl, &p);
    for k in [0i64, 30, 59] {
        let s = seed_at_key(&f.paths, m, &r, ident, analysis, k).unwrap_or_else(|| panic!("frame {k}: no path under the composition's key"));
        on_disc(&s, k, R, "the instance");
    }
    // under the composition's key, not a file's: the same wand on a root event of the disc finds no path in this player.
    // The key's own frame (30) is skipped since wand-rework D3 (t4852): seed_at answers it from the key alone and asks
    // the store for nothing, so only the frames off the key probe the keying
    let on_root = project(across, &[30]);
    assert!((0..60).filter(|k| *k != 30).all(|k| at(&pl, &on_root, k).is_none()), "the instance's path lies under a file's key");
    // the key's frame is the key itself
    let (kx, ky) = across(30);
    let s30 = seed_at_key(&f.paths, m, &r, ident, analysis, 30).unwrap();
    assert_eq!((s30.x, s30.y), (kx / W as f64, ky / H as f64), "the path does not pass through its key");
    // what the store holds, once every frame of it is there (the folder's write stands between a frame and its keeping: found-defects 1195)
    let deadline = kt_time::test_deadline();
    while (0..60).any(|k| seed_at_key(&f.paths, m, &r, ident, analysis, k).is_none()) {
        assert!(std::time::Instant::now() < deadline, "the first player never kept the whole path");
        std::thread::sleep(Duration::from_millis(10));
    }
    let was: Vec<_> = (0..60).map(|k| seed_at_key(&f.paths, m, &r, ident, analysis, k).unwrap()).collect();
    assert_eq!(f.paths.len(), 2, "the seed's two half-spans");
    drop(pl);

    // the next run of the program: the path comes from the folder by the composition's identity, nothing is composed — with no
    // executor to compose with
    let second = followed(&p, across, false, Some(root.clone()));
    let f = second.wand_follow();
    let (ident, analysis) = loop {
        match f.paths.instance(content(&p)) {
            // looked: followed, and the path is there once every frame of it is
            Some(Instance::Followed { ident, analysis }) => {
                if (0..60).all(|k| seed_at_key(&f.paths, m, &r, ident, analysis, k).is_some()) {
                    break (ident, analysis);
                }
            }
            Some(Instance::Unfollowed) => panic!("the second player did not follow the instance"),
            None => {}
        }
        assert!(std::time::Instant::now() < deadline, "the second player never restored the path");
        std::thread::sleep(Duration::from_millis(10));
    };
    assert_eq!(f.frames_read(), 0, "the second player composed frames the folder holds");
    let now: Vec<_> = (0..60).map(|k| seed_at_key(&f.paths, m, &r, ident, analysis, k).unwrap()).collect();
    assert_eq!(was, now, "the restored path differs from the laid one");

    // an instance under Slowed reads that same path: nothing of the effect is in the key. The slowed instance is 118 frames
    // long (at half speed over the reel's 59), so its wand keyed at the ruler's frame 60 stands on the reel's frame 30 — the
    // reference the first wand has — its two spans are the first wand's to the frame, and nothing is laid for it; the plan asks
    // the path with the frame's own tick: at the timeline's frames 0, 60 and 100 the instance shows the reel's frames 0, 30 and 50
    let mut keyed = wand(across, &[60], half);
    keyed.id = 2;
    let mut slow_instance = instance(Some(keyed), false);
    slow_instance.duration = Tick(118 * STEP);
    slow(&mut slow_instance, 0.5, false);
    let slowed = reel_project(slow_instance, vec![reel(None)]);
    let (keys, read) = (f.paths.len(), f.frames_read());
    second.set_project(slowed.clone());
    let deadline = kt_time::test_deadline();
    let st = loop {
        match f.mask_state((ClipId(1), None, 2)) {
            Some(st) if st.laid => break st,
            st => assert!(std::time::Instant::now() < deadline, "the slowed instance's wand was never said laid: {st:?}"),
        }
        std::thread::sleep(Duration::from_millis(10));
    };
    assert_eq!(st.unfollowed, None, "the slowed instance is not followed: {st:?}");
    assert_eq!((f.paths.len(), f.frames_read()), (keys, read), "the slowed instance laid a path of its own");
    for (k, own) in [(0i64, 0), (60, 30), (100, 50)] {
        let seeds = planned(&f.paths, &slowed, ClipId(1), k, false);
        assert_eq!(seeds.len(), 1, "frame {k}: the instance's wand");
        let s = kt_fx::wand_follow::Sample { x: seeds[0].x, y: seeds[0].y, conf: 0.0, lost: false, found: true };
        on_disc(&s, own, R, "the slowed instance");
    }
    drop(second);

    // the file's own path, laid by another player: the composed picture tracks as the file's frames do, within one analysis pixel
    let pl = followed(&on_root, across, false, None);
    laid(&pl, "the file's pass");
    for k in [0i64, 30, 59] {
        let file = at(&pl, &on_root, k).unwrap();
        let mine = was[k as usize];
        assert!(
            (mine.x - file.x).abs() <= 1.0 / analysis.0 as f64 && (mine.y - file.y).abs() <= 1.0 / analysis.1 as f64,
            "frame {k}: the composed path ({mine:?}) is off the file's ({file:?})"
        );
    }
}

/// Test t4628 (wand-follow D9.3), the event under a time-stretch effect: its frames are its source's at the mapped ticks — nothing is
/// composed or read back, and the path is the FILE's: under the key an unwarped event of the file has (the pass reads each frame once
/// for both). The event plays BACKWARD (Slowed at −1 from the source's frame 59): at the timeline's frames 0, 30 and 59 the plan puts the
/// seed on the disc at the source's frames 59, 29 and 0. Alive after a restart. With the frame row on "blend" at a whole speed nothing
/// changes; at a speed between frames (−1.5) the frame is a mix of two source frames and the seed goes with the pair's first — within one
/// source frame's motion of the second.
#[test]
fn t4628_a_time_stretched_event_follows_its_sources_frames() {
    alone::own_process!();
    // the keys stand on the animation ruler — the linear material position (R.33, R.37), which a speed does not compress. The
    // backward event enters the file at frame 59, so its ruler's frame 89 is the timeline's frame 30, where the person puts the key
    // and the event shows the source's frame 29. A plain event of the file after it (in at frame 0), keyed where it shows the
    // source's frame 29 — its ruler's frame 29: the same reference frame
    let mut a = event(1, 0, MediaId(1), 0, 59, 60);
    a.masks.picture = vec![wand(across, &[89], |k| 118 - k)];
    slow(&mut a, -1.0, false);
    let mut b = event(2, 1, MediaId(1), 60, 0, 60);
    b.masks.picture = vec![wand(across, &[29], same)];
    let p = project_of(vec![a, b]);
    let m = &p.clips[0].masks.picture[0];
    let (x, y) = across(29);
    let r: Vec<(i64, f64, f64)> = vec![(29 * STEP, x / W as f64, y / H as f64)];
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("kinetren-cache");
    let (pictures, reads) = (kt_gpu::wand_pictures(), kt_gpu::wand_reads());
    let pl = followed(&p, across, false, Some(root.clone()));
    laid(&pl, "the pass");
    let f = pl.wand_follow();
    assert_eq!((kt_gpu::wand_pictures(), kt_gpu::wand_reads()), (pictures, reads), "a time-stretched event composed or read back a picture");
    // the two half-spans of the one key: frames 0–59 once each, frame 29 once per span — the backward event's spans are the plain event's
    assert_eq!(f.paths.len(), 2, "the backward event's spans are not the plain event's");
    assert_eq!(f.frames_read(), 61, "the pass read a frame twice, or laid a span of the backward event's own");
    for at_mask in [(ClipId(1), None, 1), (ClipId(2), None, 1)] {
        let st = f.mask_state(at_mask).expect("the pass looked at the wand");
        assert!(st.laid && st.unfollowed.is_none(), "{at_mask:?}: {st:?}");
    }
    for (k, own) in [(0i64, 59), (30, 29), (59, 0)] {
        let s = seed_at_key(&f.paths, m, &r, DISC, (W, H), own).expect("the file's path under the file's key");
        on_disc(&s, own, R, "the path");
        let seeds = planned(&f.paths, &p, ClipId(1), k, false);
        assert_eq!(seeds.len(), 1, "frame {k}: the backward event's wand");
        let s = kt_fx::wand_follow::Sample { x: seeds[0].x, y: seeds[0].y, conf: 0.0, lost: false, found: true };
        on_disc(&s, own, R, "the plan at the timeline's frame");
    }
    drop(pl);

    // alive after a restart: the next player reads the path from the folder and decodes nothing
    let second = followed(&p, across, false, Some(root.clone()));
    let f = second.wand_follow();
    let deadline = kt_time::test_deadline();
    while (0..60).any(|k| seed_at_key(&f.paths, m, &r, DISC, (W, H), k).is_none()) {
        assert!(std::time::Instant::now() < deadline, "the second player never restored the path");
        std::thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(f.frames_read(), 0, "the second player decoded frames the folder holds");
    drop(second);

    // the frame row on "blend" at a whole speed: there is no pair to mix — the same key, nothing is laid again over the same folder,
    // and the positions are the same
    let mut blend = p.clone();
    slow(&mut blend.clips[0], -1.0, true);
    assert!(kt_model::clip_warp(&blend.clips[0]).is_some_and(|w| w.blend()), "the frame row did not take \"blend\"");
    blend.normalize();
    blend.validate().unwrap();
    let pl = followed(&blend, across, false, Some(root));
    let f = pl.wand_follow();
    let deadline = kt_time::test_deadline();
    loop {
        match f.mask_state((ClipId(1), None, 1)) {
            Some(st) if st.laid => break,
            st => assert!(std::time::Instant::now() < deadline, "the blending event's wand was never said laid: {st:?}"),
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(f.frames_read(), 0, "the blend case laid a path of its own");
    for (k, own) in [(0i64, 59), (30, 29), (59, 0)] {
        let seeds = planned(&f.paths, &blend, ClipId(1), k, false);
        assert_eq!(seeds.len(), 1, "frame {k}: the blending event's wand");
        let s = kt_fx::wand_follow::Sample { x: seeds[0].x, y: seeds[0].y, conf: 0.0, lost: false, found: true };
        on_disc(&s, own, R, "the plan at the timeline's frame, blend");
    }
    drop(pl);

    // a speed between frames with "blend": −1.5 from the source's frame 59. At the timeline's frame 31 the material stands at
    // 59 − 46.5 = 12.5 frames: the picture mixes the source's frames 12 and 13, and the seed goes with the first — within one source
    // frame's motion of the second. At frame 50 the material has run past the source's start and stands on its frame 0
    let mut c = event(3, 0, MediaId(1), 0, 59, 60);
    c.masks.picture = vec![wand(across, &[89], |k| 59 - ((k - 59) as f64 * 1.5) as i64)];
    slow(&mut c, -1.5, true);
    assert!(kt_model::clip_warp(&c).is_some_and(|w| w.blend()), "the frame row did not take \"blend\"");
    let mix = project_of(vec![c]);
    let pl = followed(&mix, across, false, None);
    laid(&pl, "the mixing pass");
    let f = pl.wand_follow();
    assert_eq!(kt_gpu::wand_pictures(), pictures, "a time-stretched event composed a picture");
    for (k, first, second) in [(0i64, 59, 59), (31, 12, 13), (50, 0, 0)] {
        let seeds = planned(&f.paths, &mix, ClipId(3), k, false);
        assert_eq!(seeds.len(), 1, "frame {k}: the mixing event's wand");
        let (px, py) = (seeds[0].x * W as f64, seeds[0].y * H as f64);
        let (fx, fy) = across(first);
        assert!((px - fx).hypot(py - fy) <= R, "frame {k}: the seed at ({px:.1}, {py:.1}) is not on the pair's first frame's disc at ({fx:.1}, {fy:.1})");
        let (sx, sy) = across(second);
        assert!(
            (px - sx).abs() <= (sx - fx).abs() + 1.0 && (py - sy).abs() <= (sy - fy).abs() + 1.0,
            "frame {k}: the seed at ({px:.1}, {py:.1}) is further than one source frame's motion from the second blended frame's disc at ({sx:.1}, {sy:.1})"
        );
    }
}

/// Test t4636 (wand-follow D9.1), an event's wand inside a composition: the pass walks the composition's clips for the instance that
/// shows them — the path is the FILE's, with the key the event has on the root (nothing composed, nothing read back) — and through the
/// instance the plan puts the seed on the disc at the instance's frames 0, 30 and 59. A composition no instance on the root shows is not
/// walked.
#[test]
fn t4636_an_events_wand_inside_a_composition_follows_as_on_the_root() {
    alone::own_process!();
    // a composition no instance on the root shows, its event's wand keyed at frame 10: its own key
    let mut orphan = Sequence::new(MediaId(3), "not placed");
    let mut c = event(4, 0, MediaId(1), 0, 0, 60);
    c.masks.picture = vec![wand(across, &[10], same)];
    orphan.clips = vec![c].into();
    let p = reel_project(instance(None, false), vec![reel(Some(wand(across, &[30], same))), orphan]);
    let (pictures, reads) = (kt_gpu::wand_pictures(), kt_gpu::wand_reads());
    let pl = followed(&p, across, false, None);
    laid(&pl, "the pass");
    let f = pl.wand_follow();
    assert_eq!((kt_gpu::wand_pictures(), kt_gpu::wand_reads()), (pictures, reads), "an event inside a composition composed or read back a picture");
    // one wand keyed at frame 30: frames 0–59 once each, frame 30 once per span
    assert_eq!(f.frames_read(), 61, "the pass read another span than the event's");
    let on_root = project(across, &[30]);
    for k in [0i64, 30, 59] {
        let s = at(&pl, &on_root, k).expect("the path is under the key the event has on the root");
        on_disc(&s, k, R, "the event inside");
        let seeds = planned(&f.paths, &p, ClipId(1), k, true);
        assert_eq!(seeds.len(), 1, "frame {k}: the event's wand through the instance");
        let s = kt_fx::wand_follow::Sample { x: seeds[0].x, y: seeds[0].y, conf: 0.0, lost: false, found: true };
        on_disc(&s, k, R, "the plan through the instance");
    }
    let st = f.mask_state((ClipId(2), None, 1)).expect("the pass looked at the event's wand inside the composition");
    assert!(st.laid && st.unfollowed.is_none(), "{st:?}");
    // not walked: the composition no instance shows. The probe reads a frame OFF the key (11, inside the span) since
    // wand-rework D3 (t4852): at the key's own frame seed_at answers from the key alone and asks the store for nothing,
    // so an off-key frame is what probes the pass's keying
    let tenth = project(across, &[10]);
    assert!(at(&pl, &tenth, 11).is_none(), "a composition no instance on the root shows was walked");
    assert_eq!(f.mask_state((ClipId(4), None, 1)), None, "the not placed composition's wand has a row state");
}

/// Test t4629 (wand-follow D8.2, D8.4, D9.1): nothing reads on where nothing follows. A wand on the video track over the disc (a track's
/// masks are static: no key, no path) makes the pass read no frame and has no row state at all; an event under a time-stretch effect is
/// followed since 2.4 (its source's frames), and its row says so; an instance's wand is not followed ONLY without an executor (a test
/// that hands none): its row says that reason and the pass composes nothing.
#[test]
fn t4629_a_track_wand_reads_nothing_and_an_instance_needs_an_executor() {
    alone::own_process!();
    let mut p = project(across, &[30]);
    // the wand moves to the video track that holds lane 0
    let the_wand = p.clips[0].masks.picture[0].clone();
    let track = p.tracks.iter_mut().find(|t| t.kind == LaneKind::Video).expect("a video track");
    track.masks = vec![Mask { auto: Vec::new(), ..the_wand.clone() }];
    p.clips[0].masks.picture.clear();
    p.normalize();
    p.validate().unwrap();
    let pl = followed(&p, across, false, None);
    let f = pl.wand_follow();
    // the pass looked and found nothing to lay: it read no frame and counts none
    std::thread::sleep(Duration::from_millis(200));
    assert_eq!(f.frames_read(), 0, "the pass read frames where nothing follows");
    assert_eq!(f.progress(), Progress::default(), "the pass counted work where nothing follows");
    assert_eq!(f.mask_state((ClipId(1), None, 1)), None, "the event whose wand moved to the track has a row state");

    // a second event of the disc, slowed to half speed: its wand keeps its key — on the ruler at frame 30, where the event shows
    // the source's frame 15 — and is followed (2.4: its source's frames)
    let mut warped = event(2, 1, MediaId(1), 0, 0, 60);
    warped.masks.picture = vec![wand(across, &[30], half)];
    slow(&mut warped, 0.5, false);
    p.clips.push(warped);
    p.normalize();
    p.validate().unwrap();
    pl.set_project(p.clone());
    laid_after(&pl, 0, "the slowed event's pass");
    let st = f.mask_state((ClipId(2), None, 1)).expect("the pass looked at the slowed event's wand");
    assert_eq!(st.unfollowed, None, "the slowed event's wand is said to be unfollowed: {st:?}");
    assert!(st.laid, "the slowed event's wand claims no path: {st:?}");
    // 16 frames back from its key and 16 on to the source's frame 30, the last one the event shows
    assert_eq!(f.frames_read(), 32, "the slowed event's two half-spans");
    // the path is the file's: an event of the disc keyed at the source's frame 15 reads it there, and not past the slowed event's end
    let keyed = project(across, &[15]);
    assert!(at(&pl, &keyed, 15).is_some(), "the slowed event's path is not under the file's key");
    assert!(at(&pl, &keyed, 40).is_none(), "the slowed event's path runs past the material it shows");

    // a composition's instance with a following wand and NO executor: not followed, and the row says why
    let reel_p = reel_project(instance(Some(wand(across, &[30], same)), false), vec![reel(None)]);
    pl.set_project(reel_p.clone());
    let read = f.frames_read();
    let deadline = kt_time::test_deadline();
    let st = loop {
        if let Some(st) = f.mask_state((ClipId(1), None, 1)) {
            break st;
        }
        assert!(std::time::Instant::now() < deadline, "the pass never looked at the instance's wand");
        std::thread::sleep(Duration::from_millis(10));
    };
    assert_eq!(st.unfollowed, Some(kt_engine::wand_follow::Unfollowed::Executor), "the instance's wand is not said to be unfollowed: {st:?}");
    assert!(!st.laid && st.lost_at.is_none(), "an unfollowed wand claims a path: {st:?}");
    assert_eq!(f.paths.instance(content(&reel_p)), Some(Instance::Unfollowed), "the reader is not told the composition is unfollowed");
    std::thread::sleep(Duration::from_millis(200));
    assert_eq!(f.frames_read(), read, "the pass composed frames without an executor");
}

/// Test t4635 (wand-follow D9.2), the key of a composition's path: what names it is the content its instances share and the identities
/// of the media the composition reads — an edit INSIDE re-lays (a layer moved, a file relinked, a nested composition edited), an edit
/// BESIDE does not (another event on the root, the instance moved, an effect on the instance); two instances read one path; equal after
/// the project is loaded again; a file inside that cannot be opened names nothing.
#[test]
fn t4635_the_key_of_a_composition_path() {
    alone::own_process!();
    let of = |p: &Project, seq: MediaId| {
        kt_engine::wand_follow::composition_ident(p, seq, &[], &mut |_, path| {
            Some((if path == "disc" { DISC } else { 0xd15c_0002 }, true))
        })
        .map(|(ident, _)| ident)
    };
    let p = reel_project(instance(Some(wand(across, &[30], same)), false), vec![reel(None)]);
    let base = of(&p, MediaId(2)).expect("the reel is named");

    // an edit beside: another event on the root, the instance moved, an effect on the instance
    let mut beside = p.clone();
    beside.clips.push(event(9, 1, MediaId(1), 0, 0, 10));
    beside.normalize();
    assert_eq!(of(&beside, MediaId(2)), Some(base), "another event on the root moved the key");
    let mut moved = p.clone();
    moved.clips[0].start = Tick(10 * STEP);
    moved.normalize();
    assert_eq!(of(&moved, MediaId(2)), Some(base), "the instance moved: the key moved with it");
    let mut with_fx = p.clone();
    slow(&mut with_fx.clips[0], 0.5, false);
    assert_eq!(of(&with_fx, MediaId(2)), Some(base), "an effect on the instance moved the key");

    // an edit inside: a layer moved, a layer added
    let mut layer = p.clone();
    layer.sequences[0].clips[0].start = Tick(5 * STEP);
    assert_ne!(of(&layer, MediaId(2)), Some(base), "a layer moved inside: the key stayed");
    let mut added = p.clone();
    added.sequences[0].clips = vec![added.sequences[0].clips[0].clone(), event(8, 1, MediaId(1), 0, 0, 20)].into();
    assert_ne!(of(&added, MediaId(2)), Some(base), "a layer added inside: the key stayed");

    // a file relinked inside: the media row points at another file and the event keeps its media id — the content does not move, the
    // picture does (that is why the identities are in the key)
    let mut relinked = p.clone();
    relinked.media[0].path = "disc2".into();
    assert_ne!(of(&relinked, MediaId(2)), Some(base), "a file relinked inside: the key stayed");
    // ...a file inside that cannot be opened names nothing
    assert_eq!(
        kt_engine::wand_follow::composition_ident(&relinked, MediaId(2), &[], &mut |_, path| (path == "disc").then_some((DISC, true))),
        None,
        "a composition with a file that cannot be opened is named"
    );

    // a nested composition: an edit inside the INNER one moves the OUTER instance's key
    let inner = event(5, 0, MediaId(3), 0, 0, 60);
    let mut outer = reel(None);
    outer.clips = vec![inner].into();
    let mut deep = reel(None);
    deep.id = MediaId(3);
    let mut nest = reel_project(instance(Some(wand(across, &[30], same)), false), vec![outer, deep]);
    let nested = of(&nest, MediaId(2)).expect("the outer reel is named");
    nest.sequences[1].clips[0].start = Tick(3 * STEP);
    assert_ne!(of(&nest, MediaId(2)), Some(nested), "an edit inside the nested composition: the key stayed");

    // two instances read one path; equal after the project is loaded again
    let mut twice = p.clone();
    let mut second = instance(Some(wand(across, &[30], same)), false);
    second.id = ClipId(7);
    second.lane = 1;
    twice.clips.push(second);
    twice.normalize();
    twice.validate().unwrap();
    let both = of(&twice, MediaId(2)).expect("named");
    assert_eq!(both, base, "two instances of one composition have two keys");
    let loaded: Project = serde_json::from_str(&serde_json::to_string(&twice).unwrap()).unwrap();
    assert_eq!(of(&loaded, MediaId(2)), Some(both), "the key did not survive the project's loading");
}

/// The disc whose frames from `from` on cannot be read: a source that cuts a span short (found-defects 1252).
struct Cut {
    disc: Disc,
    from: i64,
}

impl MediaSource for Cut {
    fn info(&self) -> &MediaInfo {
        self.disc.info()
    }
    fn identity(&self) -> Option<SourceIdent> {
        self.disc.identity()
    }
    fn read_audio_burst(&mut self, idx: i64) -> Result<AudioBurst, MediaError> {
        self.disc.read_audio_burst(idx)
    }
    fn read_video_frame(&mut self, pts: Tick, quality: Option<Quality>) -> Result<VideoFrame, MediaError> {
        if pts.0 >= self.from * STEP {
            return Err(MediaError::Decode("cut".into()));
        }
        self.disc.read_video_frame(pts, quality)
    }
    fn keyframe_before(&self, pts: Tick) -> Option<Tick> {
        self.disc.keyframe_before(pts)
    }
}

/// The disc with one frame that cannot be read: a source with a hole mid-file, as a corrupt frame is. `Cut` errs on a
/// prefix, and a backward span cut short fails on its first span-order tick — the topmost — having stepped nothing; a hole
/// is what makes a block the pass steps and then fails (the reviewer's A3 of s5).
struct Hole {
    disc: Disc,
    at: i64,
}

impl MediaSource for Hole {
    fn info(&self) -> &MediaInfo {
        self.disc.info()
    }
    fn identity(&self) -> Option<SourceIdent> {
        self.disc.identity()
    }
    fn read_audio_burst(&mut self, idx: i64) -> Result<AudioBurst, MediaError> {
        self.disc.read_audio_burst(idx)
    }
    fn read_video_frame(
        &mut self,
        pts: Tick,
        quality: Option<Quality>,
    ) -> Result<VideoFrame, MediaError> {
        if pts.0 == self.at * STEP {
            return Err(MediaError::Decode("hole".into()));
        }
        self.disc.read_video_frame(pts, quality)
    }
    fn keyframe_before(&self, pts: Tick) -> Option<Tick> {
        self.disc.keyframe_before(pts)
    }
}

/// Test t4807 (found-defects 1252, wand-follow D9.1): a span whose frame the source does not give is not asked again while the build
/// stands. A wand keyed at frame 30 over a disc whose frames from 40 on cannot be read: the pass reads the backward span (31 frames)
/// and the forward one up to frame 39, and stops — it does not ask the span again as fast as it can; the row says the wand is not laid.
/// A new build asks again.
#[test]
fn t4807_a_span_the_source_cuts_short_is_not_asked_again_for_this_build() {
    alone::own_process!();
    let (p, source) = wand_shown(across, &[30], 40);
    let (pl, _ring) = Player::new(p.clone(), vec![(MediaId(1), source())]);
    pl.wand_follow().set_config(Some(Config { open: Arc::new(move |_| Some(source())), root: None, executor: None }));
    let f = pl.wand_follow();
    let deadline = kt_time::test_deadline();
    while f.frames_read() < 41 {
        assert!(std::time::Instant::now() < deadline, "the pass read {} frames, not the 41 before the cut", f.frames_read());
        std::thread::sleep(Duration::from_millis(10));
    }
    // 41 = frames 0–30 of the backward span and 30–39 of the forward one
    std::thread::sleep(Duration::from_millis(400));
    assert_eq!(f.frames_read(), 41, "the pass asked the span it could not lay again while the build stood");
    // the cut span is KNOWN AND STOPPED: held (laid), the row says given_up, stopped_at is the cut (wand-rework
    // D8: the cut's time is the stop's, the tracking losses keep lost_at)
    let st = f.mask_state((ClipId(1), None, 1)).expect("the pass looked at the wand");
    assert!(st.laid && st.given_up && st.unfollowed.is_none(), "{st:?}");
    assert_eq!(st.stopped_at, Some(Tick(40 * STEP)), "stopped_at is the cut's timeline frame: {st:?}");
    assert_eq!(f.progress().done, f.progress().of, "the pass counts the cut span whole");
    assert!(at(&pl, &p, 10).is_some(), "the backward span is kept");
    let s39 = at(&pl, &p, 39).expect("the last good frame answers");
    assert!(!s39.lost);
    let s50 = at(&pl, &p, 50).expect("the cut span is kept: the seed answers past the cut");
    assert!(s50.lost, "frame 50 is lost: {s50:?}");
    assert_eq!((s50.x, s50.y), (s39.x, s39.y), "the seed at frame 50 holds frame 39's position");

    // a new build asks again: the backward span is held, the cut one is read to the cut once more
    let mut next = p.clone();
    next.clips[0].start = Tick(0);
    next.media.push(MediaRef::new(MediaId(5), "unused"));
    next.normalize();
    next.validate().unwrap();
    pl.set_project(next);
    let deadline = kt_time::test_deadline();
    while f.frames_read() < 51 {
        assert!(std::time::Instant::now() < deadline, "a new build did not ask the cut span again: {}", f.frames_read());
        std::thread::sleep(Duration::from_millis(10));
    }
    std::thread::sleep(Duration::from_millis(400));
    assert_eq!(f.frames_read(), 51, "the new build asked the span more than once");
}

/// Test t4822 (wand-follow D10's 4.3, found-defects 1265): every frame of a span the source cuts
/// short answers — the seed holds the last good position and the sample is marked lost, so the
/// plan gives the masked layer a picture and nothing past the cut holds Loading; the filled
/// frames ask the source for nothing.
#[test]
fn t4822_a_cut_span_answers_lost_from_the_cut() {
    alone::own_process!();
    let (p, source) = wand_shown(across, &[30], 40);
    let (pl, _ring) = Player::new(p.clone(), vec![(MediaId(1), source())]);
    pl.wand_follow().set_config(Some(Config { open: Arc::new(move |_| Some(source())), root: None, executor: None }));
    let f = pl.wand_follow();
    let deadline = kt_time::test_deadline();
    while f.frames_read() < 41 {
        assert!(std::time::Instant::now() < deadline, "the pass read {} frames, not the 41 before the cut", f.frames_read());
        std::thread::sleep(Duration::from_millis(10));
    }
    std::thread::sleep(Duration::from_millis(400));
    let good = at(&pl, &p, 39).expect("the last good frame answers");
    assert!(!good.lost);
    for k in 40..=50 {
        let s = at(&pl, &p, k).unwrap_or_else(|| panic!("frame {k} of the cut span answers nothing (Loading)"));
        assert!(s.lost, "frame {k} is not marked lost: {s:?}");
        assert_eq!((s.x, s.y), (good.x, good.y), "frame {k} does not hold the cut's position");
    }
    assert_eq!(f.frames_read(), 41, "the filled frames asked the source");
}

/// Test t4859's engine half (wand-rework D8, task 1.5): a TRACKING loss and a cut are published APART —
/// `lost_at` names the earliest loss (the disc's left-edge exit on the backward span), `stopped_at` the cut,
/// and the lost runs answer `state_at_frame` per frame: the frame past the cut stands in the stop's run, the
/// frame past the left-edge exit in a loss run. Before the split the one `lost_at` carried the earliest of the
/// two moments and the row paired it with the given-up word.
/// - **PATH** play the event past the disc's left-edge exit and past the cut → the row says the earlier cause
///   with its own time; the click on the frame on screen goes to the run the screen stands in
#[test]
fn t4859_a_loss_and_a_stop_are_published_apart() {
    alone::own_process!();
    // the disc leaves the picture's left edge walking backward from the key (the edge exits at ~frame 15) and
    // the source gives no frame from 45: the forward span is laid to its cut
    let (p, source) = wand_shown(leaves, &[30], 45);
    let (pl, _ring) = Player::new(p.clone(), vec![(MediaId(1), source())]);
    pl.wand_follow().set_config(Some(Config { open: Arc::new(move |_| Some(source())), root: None, executor: None }));
    let f = pl.wand_follow();
    let deadline = kt_time::test_deadline();
    while f.frames_read() < 46 {
        assert!(std::time::Instant::now() < deadline, "the pass read {} frames, not the 31 of the backward span and the 15 to the cut", f.frames_read());
        std::thread::sleep(Duration::from_millis(10));
    }
    std::thread::sleep(Duration::from_millis(400));
    let st = f.mask_state((ClipId(1), None, 1)).expect("the pass looked at the wand");
    assert!(st.laid && st.given_up && st.unfollowed.is_none(), "{st:?}");
    // the loss and the stop, apart
    let lost = st.lost_at.expect("the tracking loss is said");
    assert!((13..=20).contains(&(lost.0 / STEP)), "lost_at is the disc's left-edge exit, not the cut: {st:?}");
    assert_eq!(st.stopped_at, Some(Tick(45 * STEP)), "stopped_at is the cut, apart from lost_at: {st:?}");
    // the runs: the frame past the cut stands in the stop's run, a frame of the left-edge exit's tail in a loss run
    let at_mask = (ClipId(1), None, 1);
    let stop_run = f.state_at_frame(at_mask, Tick(48 * STEP)).expect("the frame past the cut stands in a run");
    assert!(stop_run.stopped, "the past-cut run is the stop: {stop_run:?}");
    let loss_run = f.state_at_frame(at_mask, Tick(8 * STEP)).expect("a frame of the left-edge tail stands in a run");
    assert!(!loss_run.stopped, "the left-edge run is a tracking loss: {loss_run:?}");
    // a frame the follow holds answers no run
    assert!(f.state_at_frame(at_mask, Tick(28 * STEP)).is_none(), "frame 28 is held: no run contains it");
}

/// Test t4945 (the review of W3's MF-2): a span whose FIRST read fails — the lay's cut index is 0, the laid
/// part empty — publishes ONLY the stop's run: the cut frame answers as a STOP, never as a one-frame tracking
/// loss overlapping it (D8: never one cause's kind under the other's word).
/// - **PATH** the file dies on the very frame the seed is keyed on → the row's one word is the stop's, at the
///   key's frame → the click there goes to the stop's run
#[test]
fn t4945_a_span_cut_at_its_first_read_says_the_stop() {
    alone::own_process!();
    // the source dies from the key's own frame on: both spans fail on their first read
    let (p, source) = wand_shown(across, &[30], 30);
    let (pl, _ring) = Player::new(p.clone(), vec![(MediaId(1), source())]);
    pl.wand_follow().set_config(Some(Config { open: Arc::new(move |_| Some(source())), root: None, executor: None }));
    let f = pl.wand_follow();
    let deadline = kt_time::test_deadline();
    loop {
        match f.mask_state((ClipId(1), None, 1)) {
            Some(st) if st.laid && st.given_up => break,
            st => assert!(std::time::Instant::now() < deadline, "the pass never said the spans stopped: {st:?}"),
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    let at_mask = (ClipId(1), None, 1);
    let st = f.mask_state(at_mask).unwrap();
    assert_eq!(st.stopped_at, Some(Tick(30 * STEP)), "stopped_at is the cut, the key's own frame: {st:?}");
    assert_eq!(st.lost_at, None, "no tracking loss: the laid part is empty: {st:?}");
    let r = f.state_at_frame(at_mask, Tick(30 * STEP)).expect("the cut frame stands in a run");
    assert!(r.stopped, "the cut frame's run is the STOP, not a tracking loss: {r:?}");
    // the run covers the cut: each span's stop run is its lost tail, the whole span when the first read failed
    assert!(r.start <= Tick(30 * STEP) && Tick(30 * STEP) <= r.end, "the cut is inside the stop run: {r:?}");
}

/// Test t4841 (wand-follow 4.3, the review of `a8b3fb0b`): an export's cut lands in the PASS's gave-up set, not in a
/// map of its own — the export's next look says the span stopped (`given_up`, `stopped_at` = the cut since
/// wand-rework D8), and the stopgap answers its whole length while the build stands; with a set of its own the
/// review found, `given_up` never came.
#[test]
fn t4841_an_export_s_cut_lands_in_the_pass_s_gave_up_set() {
    alone::own_process!();
    let (p, source) = wand_shown(across, &[30], 40);
    let f = Arc::new(kt_engine::wand_follow::WandFollow::default());
    f.set_config(Some(Config { open: Arc::new(move |_| Some(source())), root: None, executor: None }));
    let laid = f.lay_for(&p, None, STEP, &|| true, &mut |_, _| {});
    assert!(laid, "the export did not lay the spans it could");
    assert_eq!(f.frames_read(), 41, "the export read the cut span to its cut");
    let m = &p.clips[0].masks.picture[0];
    let MaskShape::Wand { seeds, .. } = &m.shape else { unreachable!() };
    let r = refs(m, &seeds[0]).expect("the seed follows");
    let spans = half_spans(0, &r, 0, 60 * STEP, STEP);
    let facts = WandFacts::of(&m.shape).unwrap();
    let answer = |k: i64| {
        seed_at(&spans, k * STEP, STEP, &f.paths, |s| path_key(0xd15c_0001, (W, H), s, facts, STEP)).flatten()
    };
    let s39 = answer(39).expect("the span covers frame 39");
    assert!(!s39.lost);
    for k in 40..=50 {
        let s = answer(k).unwrap_or_else(|| panic!("frame {k} of the stopgap answers nothing"));
        assert!(s.lost, "frame {k} is not marked lost: {s:?}");
        assert_eq!((s.x, s.y), (s39.x, s39.y), "frame {k} does not hold the cut's position");
    }
    // the export's next look: the cut is in the PASS's gave-up set, so the row's word is Stopped at …
    let laid2 = f.lay_for(&p, None, STEP, &|| true, &mut |_, _| {});
    assert!(laid2, "the export's second pass failed");
    assert_eq!(f.frames_read(), 41, "the stopgap asked the source again while the build stood");
    let st = f.mask_state((kt_model::ClipId(1), None, 1)).expect("the export looked at the wand");
    assert!(st.given_up && st.laid, "the export's look never said the span stopped: {st:?}");
    assert_eq!(st.stopped_at, Some(Tick(40 * STEP)), "stopped_at is the cut: {st:?}");
}

/// Test t4812 (wand-follow D9.10): the pass counts its work — every frame of a file's event it follows is one
/// `wand_file_frames` with its time; a pass over a file's event composes nothing and builds no renderer, so
/// `wand_reel_frames` and `wand_builds` stand. The counters are the live meter's eyes on a pass in flight, and D9.4's
/// numbers are count ÷ time.
#[test]
fn t4812_the_pass_counts_its_frames_and_builds() {
    // the work counters are the process's one set: the suite's other passes running beside it
    // would land in this test's subtraction (alone's own rule)
    alone::own_process!();
    use kt_time::work::{Work, count, times};
    let p = project(across, &[30]);
    let player = player(&p, across);
    let (f0, r0, b0) = (count(Work::WandFile), count(Work::WandReel), count(Work::WandBuild));
    let t0 = times();
    let done = laid(&player, "the counted pass");
    assert_eq!(count(Work::WandFile) - f0, done.of, "a file's frame followed and not counted");
    assert_eq!(count(Work::WandReel), r0, "a pass over a file's event composed a picture");
    assert_eq!(count(Work::WandBuild), b0, "a pass over a file's event built a renderer");
    assert!(times()[Work::WandFile as usize] > t0[Work::WandFile as usize], "the frames' time was not kept");
}

/// Test t4825 (found-defects 1266): a wand's key that stands OFF the frame grid, on a composition's instance. The first live run
/// of the idle check on the heavy showcase (2026-12-22) met it — the showcase's key is the arithmetic middle of the instance,
/// 63.6 frames in: the pass named the span by the key's FRAME (`video::frame_tick`, floored to the grid), the preview's plan by
/// the moment the instance shows at the key's tick (its CONTINUOUS inner time, R.56) — two names for one path, and the plan found
/// none: the frame under the playhead was incomplete for good, "Loading…" over a black preview at rest, while the row said the
/// wand laid. Now the two name it by one tick: at the timeline's frames 0, 30 and 59 the plan puts the seed on the disc, and the
/// pass composed the reel's moments the plan shows — half a frame off the grid, the key's own.
#[test]
fn t4825_an_instances_key_off_the_frame_grid_names_one_span() {
    alone::own_process!();
    // the pass composes on a video device: without one the test skips, as every test that composes
    if kt_gpu::testkit::no_gpu(kt_plugins_builtin::install) {
        eprintln!("t4825 skipped: no video device");
        return;
    }
    let mut keyed = wand(across, &[30], same);
    for c in &mut keyed.auto {
        for k in &mut c.keys {
            k.t = Tick(k.t.0 + STEP / 2);
        }
    }
    let p = reel_project(instance(Some(keyed), false), vec![reel(None)]);
    let pl = followed(&p, across, true, None);
    laid(&pl, "the instance's pass");
    // the preview's plan, at its own frames: the seed on the disc — it reads the path by the moment the instance shows there
    for k in [0i64, 30, 59] {
        let seeds = planned(&pl.wand_follow().paths, &p, ClipId(1), k, false);
        assert_eq!(seeds.len(), 1, "frame {k}: the instance's wand");
        let s = kt_fx::wand_follow::Sample { x: seeds[0].x, y: seeds[0].y, conf: 0.0, lost: false, found: true };
        on_disc(&s, k, R, "the instance");
    }
    // the pass laid the path under the key's own tick, 30.5 frames in — not under the frame it floored to: its samples stand half a
    // frame off the grid, at the moments the plan shows
    let m = &p.clips[0].masks.picture[0];
    let r: Vec<(i64, f64, f64)> = refs(m, &one_seed(m)).expect("the seed follows");
    let spans = half_spans(0, &r, 0, 60 * STEP, STEP);
    assert_eq!((spans[0].at, spans[1].at), (30 * STEP + STEP / 2, 30 * STEP + STEP / 2), "the spans are keyed at the frame, not at the key's tick");
    let (ident, analysis) = named(&pl, &p);
    let facts = WandFacts::of(&m.shape).unwrap();
    let paths = pl.wand_follow().paths.clone();
    for (span, moment) in [(&spans[0], 0), (&spans[0], 30), (&spans[1], 58)] {
        let at = seed_at(&spans, moment * STEP + STEP / 2, STEP, &paths, |s| path_key(ident, analysis, s, facts, STEP));
        assert!(at.flatten().is_some(), "the moment {moment}.5: no path under the key's own tick ({at:?}; the span {span:?})");
    }
}

/// The reel with an fps of its own (R.62): 24 where the project is 30 — its frames stand 3 750 ticks apart where the project's stand 3 000.
fn reel_at_24(inner_wand: Option<Mask>) -> Sequence {
    let mut s = reel(inner_wand);
    s.fps = Some(24);
    s
}

/// Test t4826 (found-defects 1267 — read, and by this scene found NOT to be): a wand on an EVENT inside a composition that has an fps
/// of its own — a reel at 24 fps in a project at 30 — keyed at the reel's frame 25: a tick of the reel's grid and off the project's. By
/// reading, the pass gave the inner event the root's grid while the plan read it on the reel's own. The scene says otherwise: the reel's
/// own fps holds the INSTANCE's moment to its grid (`video::clip_inner_tick`), and the sub-plan is built on the PROJECT's grid
/// (`video::nest_plan`: `sub.grid` is the project's fps), so the event's frames are named on that grid by the pass and the plan alike —
/// the reel's frame j shows, and asks, the disc's frame floor(5j/4). At the instance's frames 0, 30 and 59 the plan puts the seed on
/// that frame's disc; the pass read the event's 60 frames on the project's grid, the key's frame twice. A cure that keyed the event on
/// the reel's grid would make the two names the reading feared.
#[test]
fn t4826_an_events_wand_inside_a_reel_with_its_own_fps_is_named_on_the_projects_grid() {
    alone::own_process!();
    const ON: i64 = kt_time::TICK_HZ / 24;
    const WHAT: &str = "an event's wand inside a reel at 24 fps (R.62: the reel's grid 3 750 ticks a frame, the project's 3 000)";
    assert_eq!((ON, STEP), (3_750, 3_000), "the scene: a reel at 24 fps in a project at 30");
    // the key at the reel's frame 25: on the reel's grid, a quarter frame off the project's
    assert_eq!((25 * ON % ON, 25 * ON % STEP), (0, 750), "the key is not where the scene wants it");
    // the key stands at the reel's frame 25 — 25 x 3 750 ticks; the helper keys on the project's grid, so it is moved — and says the
    // seed where the disc is in the frame the reel shows there: the disc's frame 31
    let mut keyed = wand(across, &[25], |_| 31);
    for c in &mut keyed.auto {
        for k in &mut c.keys {
            k.t = Tick(25 * ON);
        }
    }
    let p = reel_project(instance(None, false), vec![reel_at_24(Some(keyed.clone()))]);
    let pl = followed(&p, across, false, None);
    laid(&pl, "the event inside the reel's pass");
    let f = pl.wand_follow();
    let st = f
        .mask_state((ClipId(2), None, 1))
        .expect("the pass looked at the event's wand inside the reel");
    assert!(st.laid && st.unfollowed.is_none(), "{st:?}");
    // the preview's plan, at its own frames: the seed on the disc's frame the reel shows there (four frames of the reel take five of the disc's)
    for k in [0i64, 30, 59] {
        let seeds = planned(&f.paths, &p, ClipId(1), k, true);
        assert_eq!(seeds.len(), 1, "frame {k}: {WHAT}");
        let s = kt_fx::wand_follow::Sample { x: seeds[0].x, y: seeds[0].y, conf: 0.0, lost: false, found: true };
        on_disc(&s, (k * STEP / ON) * ON / STEP, R, WHAT);
    }
    // the path is named on the PROJECT's grid, as the sub-plan is built on it: the key's tick floors to the disc's frame 31, and at the
    // disc's frames 0, 31 and 58 — the ones the reel's frames 0, 25 and 47 ask — the path stands on the disc
    let r: Vec<(i64, f64, f64)> = refs(&keyed, &one_seed(&keyed))
        .expect("the seed follows")
        .into_iter()
        .map(|(t, x, y)| (t / STEP * STEP, x, y))
        .collect();
    assert_eq!(r[0].0, 31 * STEP, "the key's tick does not floor to the disc's frame 31");
    let spans = half_spans(0, &r, 0, 60 * STEP, STEP);
    let facts = WandFacts::of(&keyed.shape).unwrap();
    let paths = f.paths.clone();
    for (on_reel, disc) in [(0, 0), (25, 31), (47, 58)] {
        let at = seed_at(&spans, disc * STEP, STEP, &paths, |s| {
            path_key(0xd15c_0001, (W, H), s, facts, STEP)
        });
        let s = at.flatten().unwrap_or_else(|| panic!("the reel's frame {on_reel}, the disc's frame {disc}: no path on the project's grid — {WHAT}"));
        on_disc(&s, disc, R, "the path on the project's grid");
    }
    // the event's 60 frames on the project's grid, the key's frame twice
    assert_eq!(f.frames_read(), 61, "the pass read {WHAT} on another grid than the project's");
}

/// Test t4827 (the reviewer's A3 of s5, wand-follow D9.10): the frames a FAILING block steps are counted too. The pass feeds the
/// meter a block at a time — `timed` stood after the block's loop, and a block the source fails returned before it. With a source that
/// errs at one frame (Hole at 15) and the wand keyed at 30, the backward span walks frames 30–16 and fails at the hole: 15 stepped, and
/// on the code as it stands the meter sees only the forward span's 30 — 30 of the 45 frames the pass read. A meter that waits for
/// "nothing moves" would call rest what is a pass mid-flight — the blindness D9.10 was written against. (Cut, t4807's scene, cannot show
/// it: its backward span fails on its first span-order tick, the topmost, having stepped nothing, and a forward span's blocks are one
/// tick each.) The equality is t4812's: every frame the pass stepped, the hole's fifteen included.
#[test]
fn t4827_the_frames_a_failing_block_steps_are_counted() {
    use kt_time::work::{Work, count};
    alone::own_process!();
    let p = project(across, &[30]);
    let source = || Box::new(Hole { disc: Disc::new(across), at: 15 }) as Box<dyn MediaSource>;
    let (pl, _ring) = Player::new(p.clone(), vec![(MediaId(1), source())]);
    let cfg = Config { open: Arc::new(move |_| Some(source())), root: None, executor: None };
    pl.wand_follow().set_config(Some(cfg));
    let f = pl.wand_follow();
    let f0 = count(Work::WandFile);
    let deadline = kt_time::test_deadline();
    while f.frames_read() < 45 {
        assert!(
            std::time::Instant::now() < deadline,
            "the pass read {} frames, not the 45 the scene gives",
            f.frames_read()
        );
        std::thread::sleep(Duration::from_millis(10));
    }
    // 45 = the backward span's 15 walked before the hole (frames 30–16) and the forward span's 30, laid whole
    std::thread::sleep(Duration::from_millis(400));
    assert_eq!(
        f.frames_read(),
        45,
        "the pass asked the span it could not lay again while the build stood"
    );
    let seen = count(Work::WandFile) - f0;
    assert_eq!(
        seen, 45,
        "the meter saw {seen} of the 45 frames the pass read — a block that fails is not counted"
    );
}

/// Test t4852 (wand-rework D3): the frame at a seed's reference frame is complete from the key alone — the seed
/// stands at its key with the store EMPTY (active, the pass has laid nothing into it), and the next frame is
/// incomplete the way a frame not decoded is. The key answer is exact: a laid path's first sample IS the key (the
/// pass lays the key's offset in), so the store is asked for nothing at that frame and no number moves.
/// - **PATH** pause on the frame the wand was clicked at with the pass not yet laid → the region is there (the
///   frame complete) → step one frame on → the preview says what it waits for where Loading is written
#[test]
fn t4852_the_frame_at_the_key_is_complete_at_once() {
    let p = project(across, &[30]);
    let disc = Disc::new(across);
    let mut facts = kt_engine::video::SourceFacts::default();
    facts.observe(MediaId(1), disc.info());
    let cache = Arc::new(kt_cache::BurstCache::new(kt_cache::CacheConfig { max_audio_bytes: 1, max_video_bytes: 16 << 20 }));
    let mut video = kt_engine::VideoRenderer::new_with_facts(&p, &facts);
    let src: &dyn MediaSource = &disc;
    kt_engine::export::adopt_sources(&cache, &mut video, [(MediaId(1), src)]);
    let paths = Arc::new(kt_engine::wand_paths::WandPaths::default());
    paths.set_active(true);
    assert_eq!(paths.generation(), 0, "scene: the store is empty");
    video.set_wand_paths(Some(paths.clone()));
    // the frames 30 and 31 are decoded into the cache (the source frame a wand reads is the moment's own): with a
    // cold cache EVERY frame's input is None, and the test could not tell the follow's hold from the decode's
    let sid = kt_engine::fetch::source_id(MediaId(1));
    let dq = Quality::new(W, H);
    let mut disc = Disc::new(across);
    for k in [30, 31] {
        let f = disc.read_video_frame(Tick(k * STEP), Some(dq)).expect("the fixture's frame");
        cache.insert_video(sid, Some(dq), kt_engine::video::video_cache_idx(Tick(k * STEP)), f.into());
    }
    let seeds_at = |k: i64| {
        let plan = video.frame_plan(&cache, Tick(k * STEP), Quality::new(W, H));
        let Some(kt_engine::video_plan::PlanLayer::One { src, .. }) = plan.layers.first() else { panic!("frame {k}: no layer") };
        let complete = src.input.frame().is_some();
        let seeds: Vec<Seed> = src
            .masks
            .iter()
            .flat_map(|op| op.masks.iter())
            .flat_map(|m| match &m.shape {
                MaskShape::Wand { seeds, .. } => seeds.clone(),
                _ => Vec::new(),
            })
            .collect();
        (complete, seeds)
    };
    let (frame30, seeds30) = seeds_at(30);
    assert!(frame30, "frame 30, the key's own: incomplete with no path in the store");
    let (frame31, _) = seeds_at(31);
    assert!(!frame31, "frame 31: complete with no path laid - the key answer leaked past its frame");
    // the seed stands at its key at frame 30
    let seeds = seeds30;
    assert_eq!(seeds.len(), 1);
    let (cx, cy) = across(30);
    assert!((seeds[0].x - cx / W as f64).abs() < 0.01 && (seeds[0].y - cy / H as f64).abs() < 0.01, "the seed is not at its key: {:?}", seeds[0]);
}

/// Test t4853 (wand-rework D4, door b): a build published inside an open mask gesture starts the pass's no look —
/// the store stays as it was; the gesture's end wakes the pass once and the exact key lays there.
/// - **PATH** drag the wand's seed slowly across the picture → the row's progress does not appear under the hand →
///   release → the progress appears once and goes
#[test]
fn t4853_no_look_inside_a_mask_gesture() {
    let p = project(across, &[30]);
    let (pl, _ring) = Player::new(p.clone(), vec![(MediaId(1), Box::new(Disc::new(across)) as Box<dyn MediaSource>)]);
    // the gate before the config: no window for a look at the first build
    pl.wand_follow().set_gesture(true);
    pl.wand_follow().set_config(Some(Config { open: Arc::new(move |_| Some(Box::new(Disc::new(across)) as Box<dyn MediaSource>)), root: None, executor: None }));
    std::thread::sleep(Duration::from_millis(400));
    let f = pl.wand_follow();
    assert_eq!(f.frames_read(), 0, "the pass looked inside the gesture");
    f.set_gesture(false);
    let deadline = kt_time::test_deadline();
    loop {
        match f.mask_state((ClipId(1), None, 1)) {
            Some(st) if st.laid => break,
            _ => assert!(std::time::Instant::now() < deadline, "the pass never laid after the gesture ended"),
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(f.frames_read() > 0, "the exact key laid at the gesture's end");
}

/// Test t4854 (wand-rework D4, door c): while a facts drag of a wand is live (the tolerance moved under an open
/// gesture), the frame off the keys is COMPLETE — the seed's positions come from the held path of the same
/// reference (differing only in the facts), the region carries the dragged tolerance — and the pass lays nothing
/// until the gesture's end, where the exact key lays once.
/// - **PATH** with the path laid, drag the tolerance ring slowly across ten values → the picture never flashes and
///   the region follows the ring → release → the row's progress appears once and goes
#[test]
fn t4854_a_facts_drag_previews_on_the_held_path() {
    let p = project(across, &[30]);
    let pl = player(&p, across);
    let f = pl.wand_follow();
    let deadline = kt_time::test_deadline();
    loop {
        match f.mask_state((ClipId(1), None, 1)) {
            Some(st) if st.laid => break,
            _ => assert!(std::time::Instant::now() < deadline, "the tol-20 path was never laid"),
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    let read1 = f.frames_read();
    // the seed at frame 10 off the key, from the laid path
    let before = planned(&f.paths, &p, ClipId(1), 10, false);
    assert_eq!(before.len(), 1);
    // the gesture opens and the facts move (the tolerance 20 -> 40, a new build)
    f.set_gesture(true);
    let mut p2 = p.clone();
    let mut c = p2.clips.iter().next().unwrap().clone();
    if let MaskShape::Wand { tol, .. } = &mut c.masks.picture[0].shape {
        *tol = 40.0;
    }
    p2.clips = vec![c].into();
    pl.set_project(p2.clone());
    std::thread::sleep(Duration::from_millis(400));
    assert_eq!(f.frames_read(), read1, "the pass laid inside the gesture");
    // the frame off the key is complete under the drag: the positions from the held path
    let during = planned(&f.paths, &p2, ClipId(1), 10, false);
    assert_eq!(during.len(), 1, "frame 10 under the drag: no seed - the frame is incomplete");
    let (cx, _) = across(10);
    assert!((during[0].x - cx / W as f64).abs() < 0.05, "the preview seed is not on the held path: {:?}", during[0]);
    // the gesture's end: the exact key lays once. The wait is on the lay's count first - the row's states hold
    // the look BEFORE the gesture until the close's look republishes them, and a poll on them alone breaks on the
    // stale laid
    f.set_gesture(false);
    let deadline = kt_time::test_deadline();
    loop {
        if f.frames_read() > read1 {
            break;
        }
        assert!(std::time::Instant::now() < deadline, "the tol-40 path was never laid after the gesture ended");
        std::thread::sleep(Duration::from_millis(10));
    }
    let deadline = kt_time::test_deadline();
    loop {
        match f.mask_state((ClipId(1), None, 1)) {
            Some(st) if st.laid => break,
            _ => assert!(std::time::Instant::now() < deadline, "the tol-40 path was never said laid"),
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(f.frames_read() > read1, "the exact key laid at the gesture's end");
}

/// Test t4943 (the W2 review's MF-1): a STALE entry of the preview's reference index — it names a key the store
/// does not hold (an eviction took the held path, or the reference was never laid) — leaves the frame INCOMPLETE,
/// as without the fallback. Never a completed frame on a seed whose position the held path does not answer.
/// - **PATH** with the path laid, open a tolerance drag and take the held path away (a concurrent export's put
///   ran the store's eviction while the index kept naming it) → the frame under the drag goes incomplete, the
///   Loading says what it waits for, the row does not lie
#[test]
fn t4943_a_stale_reference_index_leaves_the_frame_incomplete() {
    let p = project(across, &[30]);
    let pl = player(&p, across);
    let f = pl.wand_follow();
    let deadline = kt_time::test_deadline();
    loop {
        match f.mask_state((ClipId(1), None, 1)) {
            Some(st) if st.laid => break,
            _ => assert!(std::time::Instant::now() < deadline, "the tol-20 path was never laid"),
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    // the reference index names a key the store does not hold: the same shape as the eviction of the held
    // path beside a concurrent put, and as the never-laid reference
    let m = &p.clips[0].masks.picture[0];
    let r: Vec<(i64, f64, f64)> = refs(m, &one_seed(m)).expect("the seed follows");
    let spans = half_spans(0, &r, 0, 60 * STEP, STEP);
    let span10 = spans.iter().find(|s| s.covers(10 * STEP)).expect("frame 10 is in a span");
    let core = kt_engine::wand_paths::path_key_core(0xd15c_0001, (W, H), &span10, STEP);
    f.paths.index(core, 0);
    // the gesture opens and the facts move (the tolerance 20 -> 40): the exact key misses, the preview
    // falls to the reference — whose entry is stale now
    f.set_gesture(true);
    let mut p2 = p.clone();
    let mut c = p2.clips.iter().next().unwrap().clone();
    if let MaskShape::Wand { tol, .. } = &mut c.masks.picture[0].shape {
        *tol = 40.0;
    }
    p2.clips = vec![c].into();
    // frame 10 is decoded into the cache (t4852's scene): the completeness question must be answered by
    // the follow alone, not by a cold cache
    let cache = Arc::new(kt_cache::BurstCache::new(kt_cache::CacheConfig { max_audio_bytes: 1, max_video_bytes: 16 << 20 }));
    let mut facts = kt_engine::video::SourceFacts::default();
    let mut disc = Disc::new(across);
    facts.observe(MediaId(1), disc.info());
    let mut video = kt_engine::VideoRenderer::new_with_facts(&p2, &facts);
    let src: &dyn MediaSource = &disc;
    kt_engine::export::adopt_sources(&cache, &mut video, [(MediaId(1), src)]);
    video.set_wand_paths(Some(f.paths.clone()));
    let sid = kt_engine::fetch::source_id(MediaId(1));
    let dq = Quality::new(W, H);
    let frame = disc.read_video_frame(Tick(10 * STEP), Some(dq)).expect("the fixture's frame");
    cache.insert_video(sid, Some(dq), kt_engine::video::video_cache_idx(Tick(10 * STEP)), frame.into());
    let plan = video.frame_plan(&cache, Tick(10 * STEP), dq);
    let Some(kt_engine::video_plan::PlanLayer::One { src, .. }) = plan.layers.first() else { panic!("frame 10: no layer") };
    assert!(!src.input.frame().is_some(), "the stale reference index completed the frame: the seed stands at a position the held path does not answer");
}
