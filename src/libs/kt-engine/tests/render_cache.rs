//! render-cache-disk (kkt-26.11.17 S5, review R3): slow moments prerendered to disk at rest and played
//! from it. t2981, t2982, t2984, t2985, t4526 (t2980 and t2983 are unit tests of `render_cache.rs`). The
//! player tests skip without a wgpu adapter.

// the trace and the counters are the process's, and `cargo test` runs this file's tests in one
#[path = "../../../apps/kt-app/src/alone.rs"]
mod alone;
mod fake_va;

use kt_engine::render_cache::{Config, DiskKey, DiskStore, Made, disk_key};
use kt_media::cache_folder::{self, Folder};
use kt_engine::{Player, PresentOptions, VideoRenderer};
use kt_media::{MediaSource, Quality};
use kt_model::demo::{DemoSources, demo_project};
use kt_model::*;
use kt_time::{Tick, TickRange};
use std::time::{Duration, Instant};

const Q: Quality = Quality { width: 96, height: 54 };

fn base() -> Project {
    Project::new(ProjectSettings {
        fps: 30,
        width: 96,
        height: 54,
        sample_rate: 48000,
        pitch_engine: Default::default(),
        default_shape: Default::default(),
        conform: Default::default(),
        settings_explicit: false,
    })
}

fn clip(id: u64, lane: u32, media: u64) -> ClipEvent {
    ClipEvent { holds: Vec::new(),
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
        start: Tick(0),
        duration: Tick(90_000),
        source_in: Tick(0),
        media: MediaId(media),
        gain_db: 0.0,
        reversed: false,
        fx_bypass: vec![],
        fx_auto: vec![],
        fx: vec![],
        opacity: 1.0,
        fx_off: false,
        fx_in: Vec::new(),
    }
}

fn title(text: &str) -> GeneratorKind {
    let mut k = GeneratorKind::default_text();
    if let GeneratorKind::Text { text: t, size, .. } = &mut k {
        *t = text.into();
        *size = 0.4;
    }
    k
}

/// A title over a file event (the file is `file`, never opened: its frame stays undecoded).
fn scene(file: &std::path::Path, text: &str, gain: f64) -> Project {
    let mut p = base();
    p.media.push(MediaRef::new(MediaId(1), gen_kind_path(&title(""))));
    p.media.push(MediaRef::new(MediaId(2), file.to_string_lossy().into_owned()));
    let mut a = clip(1, 1, 1);
    a.r#gen = Some(title(text));
    let mut b = clip(2, 0, 2);
    b.fx = vec![FxInstance::geometry_at(0.01, 0.0, gain)];
    p.clips = vec![a, b].into();
    p.normalize();
    p.validate().expect("a title over a file is legal");
    p
}

/// The renderer the player would build: the generators observed as procedural sources.
fn renderer(p: &Project) -> VideoRenderer {
    let mut facts = kt_engine::video::SourceFacts::default();
    for (addr, st) in kt_engine::gen_sources(p) {
        let src = kt_media::factory::open_gen(&st);
        facts.observe(addr, src.info());
    }
    VideoRenderer::new_with_facts(p, &facts)
}

/// What this build makes with one decoder.
fn made() -> Made {
    Made::of(60)
}

fn key(p: &Project, cache: &kt_cache::BurstCache, t: Tick, q: Quality) -> DiskKey {
    key_made(p, cache, t, q, &made())
}

fn key_made(p: &Project, cache: &kt_cache::BurstCache, t: Tick, q: Quality, made: &Made) -> DiskKey {
    disk_key(&renderer(p).probe_plan(cache, t, q), made).expect("every source has a durable name")
}

/// What the player's workers tell its cache when the project opens: a file by what it is on disk, a
/// generator by its values.
fn adopt(p: &Project, cache: &kt_cache::BurstCache) {
    for m in &p.media {
        let Ok(md) = std::fs::metadata(&m.path) else { continue };
        let text = format!("{}|{:?}", md.len(), md.modified().unwrap());
        cache.adopt(kt_engine::source_id(m.id), kt_cache::SourceIdent::of(&text));
    }
    for (addr, st) in kt_engine::gen_sources(p) {
        cache.adopt(kt_engine::source_id(addr), kt_media::factory::open_gen(&st).identity().unwrap());
    }
}

/// Test t2981 (render-cache-disk D1): the durable key is the same from two renderers over two frames
/// caches with their own serials, decoded or not; an effect parameter, the file's modification time, a
/// generator's value, the quality, the decoder's major, the composite code's version, a kernel's version
/// or WGSL text each give another key, and the device class another folder; a build that changes none of
/// them keeps the key.
#[test]
fn t2981_the_durable_key_survives_a_process_and_follows_the_picture() {
    kt_plugins_builtin::install();
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("clip.mp4");
    std::fs::write(&file, b"not a video: the key reads its identity, never its frames").unwrap();
    let p = scene(&file, "AAAA", 1.1);
    let t = Tick(30_000);
    let fresh = || kt_cache::BurstCache::new(kt_cache::CacheConfig::default());
    let (c1, c2) = (fresh(), fresh());
    adopt(&p, &c1);
    adopt(&p, &c2);
    // the second cache's serials move: frames of another source inserted first
    let video = renderer(&p);
    for i in 0..5 {
        let f = kt_media::VideoFrame { pts: Tick(i), width: 4, height: 4, rgba: vec![0; 64].into_boxed_slice(), has_alpha: false };
        c2.insert_video(kt_engine::source_id(MediaId(77)), Some(Q), i, f.into());
    }
    let k = key(&p, &c1, t, Q);
    assert_eq!(key(&p, &c2, t, Q), k, "another renderer over another cache: the same key");
    // decode the title's frame into the second cache: decoded or not, the key stays
    let mut srcs: std::collections::HashMap<MediaId, Box<dyn MediaSource>> =
        kt_engine::gen_sources(&p).into_iter().map(|(a, st)| (a, kt_media::factory::open_gen(&st))).collect();
    let mut decoded = 0;
    for (addr, pts, dq) in video.layers_at(t, Q) {
        if let Some(s) = srcs.get_mut(&addr) {
            let f = s.read_video_frame(pts, Some(dq)).unwrap();
            c2.insert_video(kt_engine::source_id(addr), Some(dq), kt_engine::video::video_cache_idx(pts), f.into());
            decoded += 1;
        }
    }
    assert!(decoded > 0, "scene guard: the title's frame was decoded");
    assert_eq!(key(&p, &c2, t, Q), k, "a decoded frame does not move the key");
    // what the picture is made of
    assert_ne!(key(&scene(&file, "AAAA", 1.2), &c1, t, Q), k, "an effect parameter");
    let retitled = scene(&file, "AAAB", 1.1);
    // the renderer is ahead of the source: while the retune waits, the picture is the old values'
    assert_eq!(key(&retitled, &c1, t, Q).key, k.key, "the old frames' name until the source is retuned");
    let c3 = fresh();
    adopt(&retitled, &c3);
    assert_ne!(key(&retitled, &c3, t, Q), k, "a generator's value");
    assert_ne!(key(&p, &c1, t, Quality { width: 192, height: 108 }), k, "the quality");
    let f = std::fs::File::options().write(true).open(&file).unwrap();
    f.set_modified(std::time::SystemTime::now() - Duration::from_secs(3600)).unwrap();
    drop(f);
    assert_eq!(key(&p, &c1, t, Q), k, "the decoder still has the file it opened");
    adopt(&p, &c1);
    assert_ne!(key(&p, &c1, t, Q), k, "the file's modification time, once it is opened again");
    // a source whose name dies with the process, and one nothing is known of: no key on disk
    let probe = |c: &kt_cache::BurstCache| disk_key(&renderer(&p).probe_plan(c, t, Q), &made());
    c2.adopt(kt_engine::source_id(MediaId(2)), kt_cache::SourceIdent::once());
    assert_eq!(probe(&c2), None, "a placeholder's picture is never on disk");
    assert_eq!(probe(&fresh()), None);
    // what makes it: the plan's key stays, the salt moves, and the frame is a miss
    let k = key(&p, &c1, t, Q);
    for (what, m) in [
        ("the decoder's major", Made { decoder: 61, ..made() }),
        ("the composite code", Made { composite: made().composite ^ 1, ..made() }),
        ("the decode's conversion", Made { pixels: made().pixels + 1, ..made() }),
    ] {
        let other = key_made(&p, &c1, t, Q, &m);
        assert!(other.key == k.key && other.salt != k.salt, "{what}");
    }
    // a kernel that runs in the plan: another source (a release that changed it), another WGSL text; a
    // kernel that does not run changes nothing. Asked over the registry the key reads
    let with = |id: &str| {
        let mut q = p.clone();
        q.clips[1].fx.push(FxInstance::plugin(id).unwrap());
        key(&q, &c1, t, Q).salt
    };
    let reg = kt_plugin_api::installed().unwrap();
    use kt_plugin_api::Family;
    assert_ne!(reg.source(Family::Fx, "vhs"), 0, "the assembler names every plugin's source");
    assert_ne!(reg.source(Family::Fx, "vhs"), reg.source(Family::Fx, "blur"), "of its own crate");
    assert_ne!(with("vhs"), k.salt, "a kernel that runs is in the salt");
    assert_ne!(with("vhs"), with("blur"));
    assert_ne!(with("vhs"), with("halftone"), "two kernels of one crate are two texts");
    // another device class is another folder of the same cache, and neither touches the other
    let root = tempfile::tempdir().unwrap();
    let raw = || std::sync::Arc::new(kt_engine::render_cache::RawSegments) as std::sync::Arc<dyn kt_engine::render_cache::SegmentCodec>;
    let folder = Folder::open(&root.path().join("kinetren-cache")).unwrap();
    let a = DiskStore::open(folder.clone(), "card|Vulkan|mesa 24", None, raw()).unwrap();
    let mut seg = a.begin(4, 4, 30).unwrap();
    seg.push(k, &[9; 64]).unwrap();
    a.commit(seg, true).unwrap();
    let b = DiskStore::open(folder, "card|Vulkan|mesa 25", None, raw()).unwrap();
    assert!(a.dir() != b.dir() && a.contains(k) && !b.contains(k), "another driver's frames are never read");
}

/// Test t3808 (project-cache-folder D1b): `COMPOSITE_PATH_VERSION` follows the code that makes a
/// composite's pixels outside the kernels: it is the hash of the files `composite-path.txt` names as they
/// are now, every shader of kt-gpu and every file of the list is there, and a file that executes a plan is
/// not missing from it.
#[test]
fn t3808_the_composite_paths_version_follows_its_code() {
    let libs = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let list = std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("composite-path.txt")).unwrap();
    let all_named: Vec<&str> = list.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')).collect();
    let named: Vec<&str> = all_named.iter().copied().filter(|l| !l.starts_with("crate:")).collect();
    let crates: Vec<&str> = all_named.iter().filter_map(|l| l.strip_prefix("crate:")).collect();
    let mut files: Vec<std::path::PathBuf> = Vec::new();
    fn all(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
        let mut v: Vec<_> = std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().path()).collect();
        v.sort();
        for p in v {
            if p.is_dir() {
                all(&p, out);
            } else if p.extension().is_some_and(|x| x == "rs" || x == "wgsl") {
                out.push(p);
            }
        }
    }
    for n in &named {
        let p = libs.join(n);
        assert!(p.exists(), "composite-path.txt names {n}, which is not there");
        if p.is_dir() { all(&p, &mut files) } else { files.push(p) }
    }
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    for f in &files {
        for line in std::fs::read_to_string(f).unwrap().lines() {
            let l = line.trim();
            if !l.is_empty() && !l.starts_with("//") {
                for b in l.bytes().chain(*b"\n") {
                    h = (h ^ b as u64).wrapping_mul(0x0000_0100_0000_01b3);
                }
            }
        }
    }
    // the title's shaper and rasterizer move on patch releases (determinism-relaxed 3.3): their Cargo.lock entries
    let lock = std::fs::read_to_string(libs.join("../Cargo.lock")).unwrap();
    for c in &crates {
        let head = format!("name = \"{c}\"");
        let all: Vec<String> = lock
            .split("[[package]]")
            .filter(|b| b.lines().any(|l| l.trim() == head))
            .map(|b| b.lines().filter(|l| l.starts_with("name") || l.starts_with("version") || l.starts_with("checksum")).collect::<Vec<_>>().join("\n"))
            .collect();
        assert!(!all.is_empty(), "composite-path.txt names crate {c}, which Cargo.lock does not have");
        for b in all.join("\n").bytes().chain(*b"\n") {
            h = (h ^ b as u64).wrapping_mul(0x0000_0100_0000_01b3);
        }
    }
    assert_eq!(h, kt_engine::render_cache::COMPOSITE_PATH_VERSION, "the version is not the hash of the files and crates: {all_named:?}");
    for c in ["harfrust", "ab_glyph"] {
        assert!(crates.contains(&c), "the crate {c} draws a title and is not in composite-path.txt");
    }
    // a file of the executor, the planner or the conversions that reads or writes pixels
    let has = |f: &str| named.iter().any(|n| f == *n || f.starts_with(&format!("{n}/")));
    for f in [
        "kt-gpu/src/engine.rs",
        "kt-gpu/src/compiled.rs",
        "kt-gpu/src/shaders/composite.wgsl",
        "kt-gpu/src/shaders/geom_fused.wgsl",
        "kt-fx/src/plan.rs",
        "kt-fx/src/geom.rs",
        "kt-engine/src/yuv.rs",
        "kt-engine/src/transitions.rs",
    ] {
        assert!(has(f), "{f} makes pixels and is not in composite-path.txt");
    }
    let mut shaders = Vec::new();
    for c in ["kt-gpu", "kt-engine", "kt-fx", "kt-media", "kt-text", "kt-plugin-api"] {
        all(&libs.join(c).join("src"), &mut shaders);
    }
    for s in shaders.iter().filter(|p| p.extension().is_some_and(|x| x == "wgsl")) {
        assert!(files.contains(s), "{} is a shader outside composite-path.txt", s.display());
    }
}

/// Test t3833 (project-cache-folder D1, D3): each project's frames lie in its own cache folder; a folder
/// whose cap is smaller than its loop replaces its oldest segments as the loop is written, the other
/// folder is untouched, and the bars draw only what is still there.
#[test]
fn t3833_each_projects_frames_lie_in_its_own_folder() {
    let dir = tempfile::tempdir().unwrap();
    let folder = |n: &str| cache_folder::beside(&dir.path().join(n).join("film.kt"));
    std::fs::create_dir_all(dir.path().join("a")).unwrap();
    std::fs::create_dir_all(dir.path().join("b")).unwrap();
    let Some((a, moments)) = player(&folder("a"), 0.57) else { return };
    prerender(&a, &moments);
    // it comes to rest, its open segment committed: a drop leaves a thread that is still busy behind
    // (found-defects 980)
    a.render_cache().set_heavy_for_tests(Some(u64::MAX));
    a.render_cache().kick();
    let deadline = kt_time::test_deadline();
    while !a.render_cache().settled() {
        assert!(Instant::now() < deadline, "the first player's prerender never came to rest");
        std::thread::sleep(Duration::from_millis(5));
    }
    drop(a);
    let files = |root: &std::path::Path| -> Vec<String> {
        let mut v = Vec::new();
        for f in walk(root) {
            if f.extension().is_some_and(|x| x == "idx") {
                v.push(f.file_name().unwrap().to_string_lossy().into_owned());
            }
        }
        v.sort();
        v
    };
    let held = files(&folder("a"));
    assert!(!held.is_empty() && folder("a").join("results/v3").is_dir(), "the frames are the folder's: {held:?}");

    // the second project: room for a few frames of its loop only
    let small = Folder::open(&folder("b")).unwrap();
    small.set_protect_for_tests(Some(Duration::ZERO));
    let frame = 160 * 90 * 4;
    let Some((b, _)) = player(&folder("b"), 0.58) else { return };
    // a segment of three frames and a bit fits; the prerender writes run after run
    small.set_cap(8 * frame);
    for t in &moments {
        b.note_preview_cost(*t, 1_000_000_000, (160, 90));
    }
    b.render_cache().kick();
    let deadline = kt_time::test_deadline();
    while small.counts(cache_folder::Tenant::Frames).2 == 0 {
        assert!(Instant::now() < deadline, "nothing was replaced: {:?}", small.known_sizes());
        b.render_cache().kick();
        for k in 0..40 {
            b.note_preview_cost(Tick(moments[0].0 + k * b.video_grid().frame_step()), 1_000_000_000, (160, 90));
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    // the frame being written now is on the disk before the count
    let used: u64 = small.sizes().values().map(|v| v.0).sum();
    assert!(used <= 9 * frame + 1024, "the folder grew past its cap: {used}");
    assert_eq!(files(&folder("a")), held, "the other project's frames were touched");
    // what the bars draw is there
    let (runs, _) = b.final_video_runs();
    for t in runs.iter().flat_map(|r| (r.start..r.end).step_by(b.video_grid().frame_step() as usize)) {
        if b.kept_picture_reader(Tick(t))().is_none() {
            // dropped since the bars were asked: they must not draw it now
            let (now, _) = b.final_video_runs();
            assert!(!now.iter().any(|r| r.contains(&t)), "the bars draw a dropped moment {t}");
        }
    }
}

fn walk(dir: &std::path::Path) -> Vec<std::path::PathBuf> {
    let mut out = Vec::new();
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        if e.path().is_dir() { out.extend(walk(&e.path())) } else { out.push(e.path()) }
    }
    out
}

/// Test t3834 (project-cache-folder D5): the folder the former builds kept every project's frames in is
/// deleted; nothing else of the user's data is.
#[test]
fn t3834_the_former_store_is_deleted() {
    let data = tempfile::tempdir().unwrap();
    let old = data.path().join("render-cache/v2-0123456789abcdef/ff");
    std::fs::create_dir_all(&old).unwrap();
    std::fs::write(old.join("x.idx"), b"old").unwrap();
    std::fs::create_dir_all(data.path().join("recovery")).unwrap();
    for _ in 0..2 {
        kt_engine::render_cache::remove_former(data.path());
    }
    assert!(!data.path().join("render-cache").exists());
    assert!(data.path().join("recovery").exists());
}

const MOMENTS: i64 = 6;

/// A player over the demo project with the tier at `root`, its loop of `MOMENTS` moments.
fn player(root: &std::path::Path, opacity: f32) -> Option<(Player, Vec<Tick>)> {
    player_by(root, opacity, std::sync::Arc::new(kt_engine::render_cache::RawSegments))
}

fn player_by(root: &std::path::Path, opacity: f32, codec: std::sync::Arc<dyn kt_media::segment::SegmentCodec>) -> Option<(Player, Vec<Tick>)> {
    kt_plugins_builtin::install();
    let gpu = kt_gpu::test_engine()?;
    let mut p = demo_project(DemoSources::Synth);
    for c in p.clips.edit_all() {
        c.opacity = opacity; // a picture no other test presents on the shared engine
    }
    let sources: Vec<(MediaId, Box<dyn MediaSource>)> =
        p.media.iter().map(|m| (m.id, kt_media::factory::open_pseudo(&m.path).unwrap().unwrap())).collect();
    let (player, _ring) = Player::new(p, sources);
    player.set_preview_quality(Quality { width: 160, height: 90 });
    player.set_video_gpu(Some(gpu));
    player.render_cache().set_heavy_for_tests(Some(1));
    player.render_cache().set_read_wait_for_tests(Some(kt_time::TEST_WAIT));
    player.set_render_cache(Some(Config {
        codec,
        root: root.to_path_buf(),
        made: kt_engine::render_cache::Made::of(60),
        cap: None,
    }));
    let grid = player.video_grid();
    let step = grid.frame_step();
    let start = grid.align_floor(Tick(4 * 90_000));
    let moments: Vec<Tick> = (0..MOMENTS).map(|i| Tick(start.0 + i * step)).collect();
    Some((player, moments))
}

/// Measure the moments heavy by hand and wait until the prerender wrote them all.
fn prerender(player: &Player, moments: &[Tick]) {
    for t in moments {
        player.note_preview_cost(*t, 1_000_000_000, (160, 90));
    }
    player.render_cache().kick();
    let deadline = kt_time::test_deadline();
    while !moments.iter().all(|t| player.disk_picture(*t).is_some()) {
        assert!(Instant::now() < deadline, "the prerender never wrote the moments: {:?}", player.render_cache().counts());
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// Wait until the writes of `n` moments are in the trace: a picture is found on disk before its record
/// is made (found-defects 975).
fn told(player: &Player, n: usize) {
    let deadline = kt_time::test_deadline();
    while player.render_cache().counts().0 < n as u64 {
        assert!(Instant::now() < deadline, "the writes were never told: {:?}", player.render_cache().counts());
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// The moments the bars draw as playing without work.
fn bright(player: &Player, moments: &[Tick]) -> usize {
    let (runs, _) = player.final_video_runs();
    moments.iter().filter(|t| runs.iter().any(|r| r.start <= t.0 && t.0 < r.end)).count()
}

/// Test t2982 (render-cache-disk D3, D4): a moment measured heavy is written at rest; a new player over
/// the same store and project (a restart) shows it from disk on its first ask while playing, with its
/// frames not decoded; the picture on disk is the composite's bytes.
#[test]
fn t2982_a_prerendered_moment_plays_from_disk_after_a_restart() {
    alone::own_process!();
    let root = tempfile::tempdir().unwrap();
    let Some((a, moments)) = player(root.path(), 0.61) else { return };
    prerender(&a, &moments);
    // the disk's picture is the composite's bytes: the bytes path composes on demand with the tier off
    let kept = a.disk_picture(moments[2]).unwrap();
    a.set_render_cache(None);
    let mut buf = Vec::new();
    let deadline = kt_time::test_deadline();
    while !a.compose_preview_into(moments[2], &mut buf).1 {
        assert!(Instant::now() < deadline, "the moment never composed complete");
        std::thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(kept.rgba, buf, "the disk holds the composite's bytes");
    drop(a);
    // the restart
    let Some((b, _)) = player(root.path(), 0.61) else { return };
    let items = kt_time::trace::testing::capture(|| {
        b.seek(moments[0]);
        b.play();
        let r = b.present_preview(moments[3], PresentOptions::default());
        assert!(matches!(r, Some((_, true))), "playing, the first ask is the moment from disk: {r:?}");
    });
    b.pause();
    let recs = kt_time::trace::testing::recs(&items);
    let restores = recs
        .iter()
        .filter(|r| r.ev == kt_time::trace::Ev::RenderCache as u16 && r.aux == kt_time::trace::render_cache::RESTORE)
        .count();
    assert!(restores >= 1, "the moment came from disk");
    assert!(b.render_cache().counts().1 >= 1);
}

/// A disk that stands: a segment opens only once `free` says so.
struct Standing {
    free: std::sync::Arc<(std::sync::Mutex<bool>, std::sync::Condvar)>,
    stood: std::sync::Arc<std::sync::atomic::AtomicU64>,
}

impl kt_media::segment::SegmentCodec for Standing {
    fn codec(&self) -> &str {
        "raw"
    }
    fn writer(&self, path: &std::path::Path, w: u32, h: u32, fps: u32) -> Result<Box<dyn kt_media::segment::SegmentWriter>, String> {
        kt_engine::render_cache::RawSegments.writer(path, w, h, fps)
    }
    fn reader(&self, path: &std::path::Path, fps: u32) -> Result<Box<dyn kt_media::segment::SegmentReader>, String> {
        self.stood.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        let mut g = self.free.0.lock().unwrap();
        while !*g {
            g = self.free.1.wait(g).unwrap();
        }
        drop(g);
        kt_engine::render_cache::RawSegments.reader(path, fps)
    }
    fn extension(&self) -> &str {
        "rgba"
    }
}

/// Test t3252 (gpu-waits-named, found-defects 835): a preview does not stand on a disk call. The segment
/// of a moment on disk opens only when the test lets it: the frame goes on without it and is composed,
/// the frames after it ask the disk nothing while that read stands, and once the disk answers the late
/// picture is kept and the next moment comes from disk again.
#[test]
fn t3252_a_standing_disk_holds_no_displayed_frame() {
    let root = tempfile::tempdir().unwrap();
    let Some((a, moments)) = player(root.path(), 0.62) else { return };
    prerender(&a, &moments);
    drop(a);
    let free = std::sync::Arc::new((std::sync::Mutex::new(false), std::sync::Condvar::new()));
    let stood = std::sync::Arc::new(std::sync::atomic::AtomicU64::new(0));
    let codec = std::sync::Arc::new(Standing { free: free.clone(), stood: stood.clone() });
    let Some((b, _)) = player_by(root.path(), 0.62, codec) else { return };
    let rc = b.render_cache();
    rc.set_read_wait_for_tests(Some(Duration::from_millis(1)));
    // the millisecond counts from the read reaching the disk (found-defects 1033): on a loaded machine it began, or opened
    // the store, after the moment had composed and been kept, and rightly asked no disk — the one this test needs asked
    rc.set_read_from_start_for_tests(true);
    let deadline = kt_time::test_deadline();
    let compose = |t: Tick| {
        while !matches!(b.present_preview(t, PresentOptions::default()), Some((_, true))) {
            assert!(Instant::now() < deadline, "the moment never came complete on a standing disk");
            std::thread::sleep(Duration::from_millis(5));
        }
    };
    b.seek(moments[0]);
    compose(moments[0]);
    while stood.load(std::sync::atomic::Ordering::SeqCst) == 0 {
        assert!(Instant::now() < deadline, "the disk was never asked");
        std::thread::sleep(Duration::from_millis(5));
    }
    // asked with no bound now: a frame that still asked would stand for good
    rc.set_read_from_start_for_tests(false);
    rc.set_read_wait_for_tests(Some(kt_time::TEST_WAIT));
    compose(moments[1]);
    compose(moments[2]);
    assert_eq!(rc.counts().1, 0, "a picture came off a disk that stands");
    *free.0.lock().unwrap() = true;
    free.1.notify_all();
    while rc.counts().1 == 0 {
        assert!(Instant::now() < deadline, "the late picture was not kept");
        std::thread::sleep(Duration::from_millis(5));
    }
    while rc.counts().1 < 2 {
        assert!(Instant::now() < deadline, "the disk answers and nothing comes from it");
        assert!(matches!(b.present_preview(moments[4], PresentOptions::default()), Some((_, true))) || rc.counts().1 < 2);
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// Test t2984 (render-cache-disk D4): the prerender composes nothing while input keeps coming, writes
/// after the quiet, stops for Play, and runs nothing under an export's vote.
#[test]
fn t2984_the_prerender_yields_to_the_person() {
    alone::own_process!();
    let root = tempfile::tempdir().unwrap();
    let Some((p, moments)) = player(root.path(), 0.67) else { return };
    let rc = p.render_cache();
    for t in &moments {
        p.note_preview_cost(*t, 1_000_000_000, (160, 90));
    }
    // input every 100 ms, twenty times (the stimulus, not a wait): nothing works, nothing is written.
    // The quiet is ten seconds while it comes (found-defects 828): this thread paces the stimulus with
    // its own sleeps, and a loaded machine let one of them pass the 1.5-s quiet — the prerender then
    // rightly worked "while input came"
    rc.set_quiet_for_tests(Some(Duration::from_secs(10)));
    for i in 0..20 {
        p.note_input();
        rc.kick();
        assert!(!rc.busy(), "the prerender worked while input came");
        // one sleep stretched past the real quiet, as a loaded machine stretched it
        std::thread::sleep(Duration::from_millis(if i == 10 { 2_000 } else { 100 }));
    }
    assert_eq!(rc.counts().0, 0, "written while input came");
    // the quiet: it writes (the real quiet again)
    rc.set_quiet_for_tests(None);
    rc.kick();
    let deadline = kt_time::test_deadline();
    while rc.counts().0 == 0 {
        assert!(Instant::now() < deadline, "nothing was written after the quiet");
        std::thread::sleep(Duration::from_millis(10));
    }
    // Play: nothing more while playing
    p.play();
    while rc.busy() {
        assert!(Instant::now() < deadline, "the moment in work was not abandoned for Play");
        std::thread::sleep(Duration::from_millis(2));
    }
    // what may not happen while playing is a moment's work STARTING (found-defects 1105): the written-moments
    // counter moves when a segment is committed, and under load more than one moment composed before Play was
    // committed after it (the counter's "n + 1" was red in a full run)
    let playing_since = kt_time::trace::now_ns();
    let items = kt_time::trace::testing::capture(|| {
        for _ in 0..20 {
            assert!(!rc.busy(), "the prerender worked while playing");
            std::thread::sleep(Duration::from_millis(25));
        }
    });
    let started: Vec<u64> = kt_time::trace::testing::recs(&items)
        .iter()
        .filter(|r| r.ev == kt_time::trace::Ev::Job as u16 && r.aux == kt_time::trace::job::PRERENDER && r.t > playing_since)
        .map(|r| r.a)
        .collect();
    assert!(started.is_empty(), "moments composed while playing: {started:?}");
    // an export's vote: paused, nothing runs
    let vote = kt_time::sched::Vote::new(kt_time::sched::why::EXPORT);
    vote.set(true);
    let since = kt_time::trace::now_ns();
    // the counter of moments written moves when a segment is COMMITTED, and the segment open when the
    // vote came is committed a moment later (found-defects 828: 251 against 250 under load): what may
    // not happen under the vote is a moment's work STARTING
    let items = kt_time::trace::testing::capture(|| {
        p.pause();
        for _ in 0..20 {
            assert!(!rc.busy(), "the prerender worked under an export");
            std::thread::sleep(Duration::from_millis(25));
        }
    });
    let started: Vec<u64> = kt_time::trace::testing::recs(&items)
        .iter()
        .filter(|r| r.ev == kt_time::trace::Ev::Job as u16 && r.aux == kt_time::trace::job::PRERENDER && r.t > since)
        .map(|r| r.a)
        .collect();
    assert!(started.is_empty(), "moments composed under an export: {started:?}");
    // the export's end alone wakes it (found-defects 915): nobody plays, edits or kicks
    drop(vote);
    while !moments.iter().all(|t| p.disk_picture(*t).is_some()) {
        assert!(Instant::now() < deadline, "the prerender did not finish after the export");
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// Test t4526 (disk-cache-during-play D1, the owner's kkt-26.12.06 I2): what the play keeps reaches the disk WHILE it
/// plays and the person keeps touching: the moments the play keeps ahead of its playhead, input throughout, are on disk
/// before the play stops; the tier read the kept composites back and composed none of them (no prerender job), and the trace counts
/// the moments written while playing. While it writes it says so, naming the encoder from the first segment on.
#[test]
fn t4526_what_the_play_keeps_is_written_while_it_plays() {
    alone::own_process!();
    let root = tempfile::tempdir().unwrap();
    let Some((p, moments)) = player(root.path(), 0.71) else { return };
    let rc = p.render_cache();
    for t in &moments {
        p.note_preview_cost(*t, 1_000_000_000, (160, 90));
    }
    // the quiet never comes: the rest's prerender must not be what writes. An input starts the quiet now: with none
    // before the Play the rest counted as reached, and a pass that read "not playing" just before the Play began to
    // compose (found-defects 1170, t4526 under load: "the tier composed moments while playing")
    rc.set_quiet_for_tests(Some(Duration::from_secs(600)));
    p.note_input();
    // the play loops over the moments from just before them, as the owner's region loop (I2): the render-ahead producer
    // keeps what is ahead of the playhead, and a composite the lowered writer could not read before the display dropped
    // it (a busy machine: found-defects 1156) is kept and offered again on the next lap
    let step = moments[1].0 - moments[0].0;
    p.set_loop_region(Some(kt_time::TickRange { start: Tick(moments[0].0 - step), end: Tick(moments[moments.len() - 1].0 + step) }));
    p.seek(Tick(moments[0].0 - step));
    p.play();
    let since = kt_time::trace::now_ns();
    let deadline = kt_time::test_deadline();
    let items = kt_time::trace::testing::capture(|| {
        while !moments.iter().all(|t| p.disk_picture(*t).is_some()) {
            assert!(Instant::now() < deadline, "the play's moments were not written while it played: {:?}", rc.counts());
            // "writing" names its encoder from the first segment on (found-defects 1156)
            if rc.writing() {
                assert!(matches!(rc.status(), Some(Ok(e)) if !e.is_empty()), "writing with no encoder named: {:?}", rc.status());
            }
            p.note_input();
            std::thread::sleep(Duration::from_millis(20));
        }
    });
    assert!(p.transport.is_playing(), "the play stopped");
    // the polls may miss the window the flag stands in on a loaded machine; what was written names its encoder
    assert!(matches!(rc.status(), Some(Ok(e)) if !e.is_empty()), "the tier wrote and names no encoder: {:?}", rc.status());
    let recs = kt_time::trace::testing::recs(&items);
    let composed: Vec<u64> = recs
        .iter()
        .filter(|r| r.ev == kt_time::trace::Ev::Job as u16 && r.aux == kt_time::trace::job::PRERENDER && r.t > since)
        .map(|r| r.a)
        .collect();
    assert!(composed.is_empty(), "the tier composed moments while playing: {composed:?}");
    let during: u64 = recs
        .iter()
        .filter(|r| r.ev == kt_time::trace::Ev::RenderCache as u16 && r.aux == kt_time::trace::render_cache::DURING_PLAY)
        .map(|r| r.a)
        .sum();
    assert!(during >= moments.len() as u64, "the trace counts {during} moments written while playing of {}", moments.len());
    p.pause();
}

/// Test t2989 (found-defects 813): on a machine whose codec opens no encoder, the prerender says so and
/// composes nothing: no moment is drawn at rest for a tier that can never write it.
#[test]
fn t2989_no_encoder_composes_nothing() {
    alone::own_process!();
    struct NoEncoder;
    impl kt_engine::render_cache::SegmentCodec for NoEncoder {
        fn codec(&self) -> &str {
            "h264"
        }
        fn writer(&self, _: &std::path::Path, _: u32, _: u32, _: u32) -> Result<Box<dyn kt_engine::render_cache::SegmentWriter>, String> {
            Err("no hardware encoder opens".into())
        }
        fn reader(&self, _: &std::path::Path, _: u32) -> Result<Box<dyn kt_engine::render_cache::SegmentReader>, String> {
            Err("none".into())
        }
    }
    let root = tempfile::tempdir().unwrap();
    let Some((p, moments)) = player(root.path(), 0.73) else { return };
    p.set_render_cache(Some(Config {
        codec: std::sync::Arc::new(NoEncoder),
        root: root.path().to_path_buf(),
        made: kt_engine::render_cache::Made::of(60),
        cap: None,
    }));
    let rc = p.render_cache();
    let items = kt_time::trace::testing::capture(|| {
        for t in &moments {
            p.note_preview_cost(*t, 1_000_000_000, (160, 90));
        }
        rc.kick();
        let deadline = kt_time::test_deadline();
        while !matches!(rc.status(), Some(Err(_))) {
            assert!(Instant::now() < deadline, "the tier never said it has no encoder");
            std::thread::sleep(Duration::from_millis(10));
        }
    });
    let recs = kt_time::trace::testing::recs(&items);
    let composed = recs.iter().filter(|r| r.ev == kt_time::trace::Ev::Job as u16 && r.aux == kt_time::trace::job::PRERENDER).count();
    assert_eq!(composed, 0, "the prerender composed moments it could never write");
    assert_eq!(rc.counts().0, 0);
}

/// Test t2985 (render-cache-disk D3): a new player with the loop region over prerendered moments draws
/// them bright after its scan at rest; an edit of the event takes them off the bars.
#[test]
fn t2985_the_bars_draw_what_the_disk_holds_for_this_state() {
    let root = tempfile::tempdir().unwrap();
    let Some((a, moments)) = player(root.path(), 0.71) else { return };
    prerender(&a, &moments);
    drop(a);
    let Some((b, _)) = player(root.path(), 0.71) else { return };
    let step = b.video_grid().frame_step();
    b.set_loop_region(Some(TickRange::new(moments[0], Tick(moments[0].0 + MOMENTS * step))));
    b.seek(moments[0]);
    b.render_cache().kick();
    let deadline = kt_time::test_deadline();
    while bright(&b, &moments) < moments.len() {
        assert!(
            Instant::now() < deadline,
            "the bars never drew the disk's moments: {}; left behind by a close: {:?}",
            bright(&b, &moments),
            kt_time::shutdown::left_behind()
        );
        std::thread::sleep(Duration::from_millis(20));
    }
    assert_eq!(b.render_cache().counts().1, 0, "the scan restored nothing: no device work");
    // an edit of the events: the disk's moments are of another state
    let mut p = (*b.project()).clone();
    for c in p.clips.edit_all() {
        c.opacity = 0.72;
    }
    b.set_project(p);
    let deadline = kt_time::test_deadline();
    while bright(&b, &moments) > 0 {
        assert!(Instant::now() < deadline, "the bars still drew the old state's moments");
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// Test t3601 (found-defects 776): with the playhead in the middle of a heavy run the prerender
/// writes the whole run into ONE segment, from its start: taken by distance to the head, both sides
/// alternating, the part behind the head went into a segment per moment (54 moments in 14–16 files).
#[test]
fn t3201_a_heavy_run_is_one_segment_from_its_start() {
    alone::own_process!();
    let root = tempfile::tempdir().unwrap();
    let Some((p, moments)) = player(root.path(), 0.63) else { return };
    // the run is measured whole before the tier looks (a played loop measures it so): with the tier
    // on, the seek's own compose made the middle moment the only one known for a pass
    p.set_render_cache(None);
    p.seek(moments[moments.len() / 2]);
    for t in &moments {
        p.note_preview_cost(*t, 1_000_000_000, (160, 90));
    }
    p.set_render_cache(Some(Config {
        codec: std::sync::Arc::new(kt_engine::render_cache::RawSegments),
        root: root.path().to_path_buf(),
        made: kt_engine::render_cache::Made::of(60),
        cap: None,
    }));
    let items = kt_time::trace::testing::capture(|| {
        prerender(&p, &moments);
        told(&p, moments.len());
    });
    let stores: Vec<(u64, u64)> = kt_time::trace::testing::recs(&items)
        .iter()
        .filter(|r| r.ev == kt_time::trace::Ev::RenderCache as u16 && r.aux == kt_time::trace::render_cache::STORE)
        .map(|r| (r.c, r.a))
        .collect();
    // the test tier counts every measured moment heavy, so the prerender walks on past the run; what
    // matters is that the run went into one segment, started before its first moment
    let step = p.video_grid().frame_step();
    let holding: Vec<&(u64, u64)> = stores
        .iter()
        .filter(|(first, n)| moments.iter().any(|t| (*first as i64) <= t.0 && t.0 < *first as i64 + *n as i64 * step))
        .collect();
    assert_eq!(
        holding.len(),
        1,
        "the run of {} moments {:?} is in one segment; written (first tick, moments): {stores:?}",
        moments.len(),
        moments.iter().map(|t| t.0).collect::<Vec<_>>()
    );
    let (first, n) = *holding[0];
    assert!(
        (first as i64) <= moments[0].0 && moments[moments.len() - 1].0 < first as i64 + n as i64 * step,
        "the segment holds the whole run from its start: {stores:?}"
    );
}

/// A segment codec whose encoder takes NV12 (BT.709, limited), as a VAAPI one does: its writer
/// records the planes it is given and counts the RGBA frames; its reader turns the planes back into
/// RGBA by a plain inverse (nearest chroma) — the test's "codec tolerance".
struct Nv12Segments {
    planes: std::sync::Arc<std::sync::Mutex<Vec<Vec<u8>>>>,
    rgba: std::sync::Arc<std::sync::atomic::AtomicUsize>,
}
struct Nv12Writer {
    file: std::fs::File,
    planes: std::sync::Arc<std::sync::Mutex<Vec<Vec<u8>>>>,
    rgba: std::sync::Arc<std::sync::atomic::AtomicUsize>,
}
const NV12: kt_media::segment::SegmentPlanes = kt_media::segment::SegmentPlanes { code: 1, bt709: true, full: false };
impl kt_media::segment::SegmentWriter for Nv12Writer {
    fn push(&mut self, _rgba: &[u8]) -> Result<(), String> {
        self.rgba.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        Err("this test encoder takes NV12".into())
    }
    fn finish(self: Box<Self>) -> Result<u64, String> {
        self.file.metadata().map(|m| m.len()).map_err(|e| e.to_string())
    }
    fn encoder(&self) -> &str {
        "test-nv12"
    }
    fn planes(&self) -> Option<kt_media::segment::SegmentPlanes> {
        Some(NV12)
    }
    fn push_planes(&mut self, planes: &[u8]) -> Result<(), String> {
        use std::io::Write;
        self.planes.lock().unwrap().push(planes.to_vec());
        self.file.write_all(planes).map_err(|e| e.to_string())
    }
}
struct Nv12Reader(std::fs::File);
impl kt_media::segment::SegmentReader for Nv12Reader {
    fn frame(&mut self, index: u32, w: u32, h: u32, out: &mut Vec<u8>) -> Result<(), String> {
        use std::io::{Read, Seek, SeekFrom};
        let (wu, hu) = (w as usize, h as usize);
        let n = wu * hu + wu.div_ceil(2) * 2 * hu.div_ceil(2);
        let mut p = vec![0u8; n];
        self.0.seek(SeekFrom::Start(index as u64 * n as u64)).map_err(|e| e.to_string())?;
        self.0.read_exact(&mut p).map_err(|e| e.to_string())?;
        out.clear();
        let (kr, kb) = (0.2126f64, 0.0722f64);
        for y in 0..hu {
            for x in 0..wu {
                let yy = (p[y * wu + x] as f64 - 16.0) / 219.0;
                let c = wu * hu + (y / 2) * wu.div_ceil(2) * 2 + (x / 2) * 2;
                let cb = (p[c] as f64 - 128.0) / 224.0;
                let cr = (p[c + 1] as f64 - 128.0) / 224.0;
                let r = yy + 2.0 * (1.0 - kr) * cr;
                let b = yy + 2.0 * (1.0 - kb) * cb;
                let g = (yy - kr * r - kb * b) / (1.0 - kr - kb);
                for v in [r, g, b] {
                    out.push((v * 255.0).round().clamp(0.0, 255.0) as u8);
                }
                out.push(255);
            }
        }
        Ok(())
    }
}
impl kt_media::segment::SegmentCodec for Nv12Segments {
    fn codec(&self) -> &str {
        "test-nv12"
    }
    fn writer(&self, path: &std::path::Path, _w: u32, _h: u32, _fps: u32) -> Result<Box<dyn kt_media::segment::SegmentWriter>, String> {
        Ok(Box::new(Nv12Writer {
            file: std::fs::File::create(path).map_err(|e| e.to_string())?,
            planes: self.planes.clone(),
            rgba: self.rgba.clone(),
        }))
    }
    fn reader(&self, path: &std::path::Path, _fps: u32) -> Result<Box<dyn kt_media::segment::SegmentReader>, String> {
        Ok(Box::new(Nv12Reader(std::fs::File::open(path).map_err(|e| e.to_string())?)))
    }
}

/// Test t3317 (export-host-copy D4): the prerender hands an encoder that takes planes the planes made
/// on the composing device — no RGBA reaches it, every moment's planes are the exact conversion of the
/// moment's composite, each moment reads back within the codec's tolerance, and the durable keys are
/// those an RGBA codec's tier writes.
#[test]
fn t3317_a_segment_is_written_from_planes() {
    let root = tempfile::tempdir().unwrap();
    let Some((p, moments)) = player(root.path(), 0.64) else { return };
    let planes = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    let rgba = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
    p.set_render_cache(Some(Config {
        codec: std::sync::Arc::new(Nv12Segments { planes: planes.clone(), rgba: rgba.clone() }),
        root: root.path().join("nv12"),
        made: kt_engine::render_cache::Made::of(60),
        cap: None,
    }));
    prerender(&p, &moments);
    assert_eq!(rgba.load(std::sync::atomic::Ordering::Relaxed), 0, "no RGBA frame reached the encoder");
    let back: Vec<Vec<u8>> = moments.iter().map(|t| p.disk_picture(*t).expect("on disk").rgba.to_vec()).collect();
    // the moments' composites, the tier off, converted by the reference: each is among the planes written
    p.set_render_cache(None);
    let layout = kt_engine::yuv::YuvLayout { pix: kt_engine::yuv::YuvPix::Nv12, matrix: kt_engine::yuv::YuvMatrix::Bt709, full: false };
    let written = planes.lock().unwrap().clone();
    for t in &moments {
        let mut buf = Vec::new();
        let deadline = kt_time::test_deadline();
        while !p.compose_preview_into(*t, &mut buf).1 {
            assert!(Instant::now() < deadline, "the moment never composed complete");
            std::thread::sleep(Duration::from_millis(10));
        }
        let mut want = Vec::new();
        kt_engine::yuv::convert(&layout, &buf, 160, 90, &mut want);
        assert!(written.contains(&want), "moment {}: its planes are the exact conversion of its composite", t.0);
        let i = moments.iter().position(|m| m == t).unwrap();
        // RGB: the encoder keeps no alpha
        let rgb = |v: &[u8]| v.chunks(4).flat_map(|p| [p[0], p[1], p[2]]).collect::<Vec<u8>>();
        let (a, b) = (rgb(&back[i]), rgb(&buf));
        let mean = a.iter().zip(&b).map(|(x, y)| (*x as i32 - *y as i32).unsigned_abs() as f64).sum::<f64>() / a.len() as f64;
        assert!(mean < 3.0, "moment {}: read back {mean:.2} from its composite", t.0);
    }
}

/// The machine's own segments, counting what reaches the encoder and how.
struct Counted {
    inner: kt_media::segment::ffmpeg::FfmpegSegments,
    planes: std::sync::Arc<std::sync::atomic::AtomicUsize>,
    surfaces: std::sync::Arc<std::sync::atomic::AtomicUsize>,
}
struct CountedWriter(Box<dyn kt_media::segment::SegmentWriter>, [std::sync::Arc<std::sync::atomic::AtomicUsize>; 2]);

impl kt_media::segment::SegmentWriter for CountedWriter {
    fn push(&mut self, rgba: &[u8]) -> Result<(), String> {
        self.1[0].fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        self.0.push(rgba)
    }
    fn finish(self: Box<Self>) -> Result<u64, String> {
        self.0.finish()
    }
    fn encoder(&self) -> &str {
        self.0.encoder()
    }
    fn planes(&self) -> Option<kt_media::segment::SegmentPlanes> {
        self.0.planes()
    }
    fn push_planes(&mut self, planes: &[u8]) -> Result<(), String> {
        self.1[0].fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        self.0.push_planes(planes)
    }
    fn surfaces(&self) -> Result<Box<dyn kt_media::surface::Surfaces>, String> {
        self.0.surfaces()
    }
    fn push_surface(&mut self, s: kt_media::surface::Held) -> Result<(), String> {
        self.1[1].fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        self.0.push_surface(s)
    }
}

impl kt_media::segment::SegmentCodec for Counted {
    fn codec(&self) -> &str {
        self.inner.codec()
    }
    fn writer(&self, path: &std::path::Path, w: u32, h: u32, fps: u32) -> Result<Box<dyn kt_media::segment::SegmentWriter>, String> {
        Ok(Box::new(CountedWriter(self.inner.writer(path, w, h, fps)?, [self.planes.clone(), self.surfaces.clone()])))
    }
    fn reader(&self, path: &std::path::Path, fps: u32) -> Result<Box<dyn kt_media::segment::SegmentReader>, String> {
        self.inner.reader(path, fps)
    }
}

/// The segments' files under `dir`.
fn videos(dir: &std::path::Path) -> usize {
    let Ok(list) = std::fs::read_dir(dir) else { return 0 };
    list.flatten()
        .map(|e| if e.path().is_dir() { videos(&e.path()) } else { e.path().extension().is_some_and(|x| x == "mkv") as usize })
        .sum()
}

/// Test t4133 (export-into-surface D8): the prerender writes two segments through a device encoder's own
/// surfaces (the fake driver's, the import replaced by a copy into their memory). No planes and no RGBA are
/// read back for them, the encoder's trial and proof ran once, each moment reads back as its composite
/// within the codec's tolerance, and the keys are those of a tier that takes planes: one written by upload
/// plays them.
#[test]
fn t4133_a_segment_is_drawn_into_the_encoders_surfaces() {
    let name = "t4133_a_segment_is_drawn_into_the_encoders_surfaces";
    if fake_va::in_fake_driver(name, "").is_some() || !fake_va::surface_child() {
        return;
    }
    use std::sync::atomic::Ordering::Relaxed;
    let root = tempfile::tempdir().unwrap();
    let (planes, surfaces) = (std::sync::Arc::default(), std::sync::Arc::default());
    let codec = || {
        std::sync::Arc::new(Counted {
            inner: kt_media::segment::ffmpeg::FfmpegSegments { forced: Some("h264_vaapi".into()) },
            planes: std::sync::Arc::clone(&planes),
            surfaces: std::sync::Arc::clone(&surfaces),
        })
    };
    let Some((p, moments)) = player_by(root.path(), 0.68, codec()) else { return };
    // two runs five seconds apart: two segments
    let later: Vec<Tick> = moments.iter().map(|t| Tick(t.0 + 5 * 90_000)).collect();
    prerender(&p, &moments);
    prerender(&p, &later);
    let segments = videos(root.path());
    assert!(segments >= 2, "{segments} segments");
    // a moment nobody measured yet opens no encoder: its planes go by memory, and it opens the run's
    assert!(planes.load(Relaxed) <= segments, "{} moments' planes were read back", planes.load(Relaxed));
    assert!(surfaces.load(Relaxed) >= moments.len() + later.len(), "{}", surfaces.load(Relaxed));
    let asked = (kt_engine::surface::TRIALS.load(Relaxed), kt_engine::surface::PROOFS.load(Relaxed));
    assert_eq!(asked, (1, 1), "the trial and the proof, once in the process");
    let back: Vec<Vec<u8>> = moments.iter().chain(&later).map(|t| p.disk_picture(*t).expect("on disk").rgba.to_vec()).collect();
    p.set_render_cache(None);
    for (t, back) in moments.iter().chain(&later).zip(&back) {
        let mut buf = Vec::new();
        let deadline = kt_time::test_deadline();
        while !p.compose_preview_into(*t, &mut buf).1 {
            assert!(Instant::now() < deadline, "the moment never composed complete");
            std::thread::sleep(Duration::from_millis(10));
        }
        // RGB: the encoder keeps no alpha
        let rgb = |v: &[u8]| v.chunks(4).flat_map(|p| [p[0], p[1], p[2]]).collect::<Vec<u8>>();
        let (a, b) = (rgb(back), rgb(&buf));
        let mean = a.iter().zip(&b).map(|(x, y)| (*x as i32 - *y as i32).unsigned_abs() as f64).sum::<f64>() / a.len() as f64;
        assert!(mean < 3.0, "moment {}: read back {mean:.2} from its composite", t.0);
    }
    drop(p);
    player_gone();
    // what the first player wrote, its neighbours' runs included, all of it: its threads have ended
    let planes0 = planes.load(Relaxed);
    // a player that uploads finds them by its own keys
    // SAFETY: the child runs one test; the player's threads have ended (above)
    unsafe { std::env::set_var("KT_EXPORT_SURFACE", "off") };
    let Some((b, _)) = player_by(root.path(), 0.68, codec()) else { return };
    let deadline = kt_time::test_deadline();
    while !moments.iter().all(|t| b.disk_picture(*t).is_some()) {
        assert!(Instant::now() < deadline, "the moments are not found");
        std::thread::sleep(Duration::from_millis(10));
    }
    // and writes nothing again once its own prerender has looked (counted from the first player's end: under the
    // stretch that player's neighbour runs were still writing after the moments were found, rest-is-said 2.4)
    while !b.render_cache().settled() {
        assert!(Instant::now() < deadline, "the second player's prerender never rested");
        std::thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(planes.load(Relaxed), planes0, "the moments were written again");
    drop(b);
    assert_eq!(kt_gpu::testkit::surfaces_alive(), 0, "an imported surface is left");
}

/// Test t3600 (found-defects 826): a run of which ONE moment is measured — its costs arrive one at a time,
/// as when the playhead steps — is prerendered from the moments before it, in one segment: the
/// prerender takes the unmeasured moments up to `RUN_REACH` on each side, so the run does not grow a
/// moment a pass, a segment each.
#[test]
fn t3600_a_run_known_by_one_moment_is_one_segment() {
    alone::own_process!();
    let root = tempfile::tempdir().unwrap();
    let Some((p, moments)) = player(root.path(), 0.66) else { return };
    p.set_render_cache(None);
    p.seek(moments[3]);
    p.note_preview_cost(moments[3], 1_000_000_000, (160, 90));
    p.set_render_cache(Some(Config {
        codec: std::sync::Arc::new(kt_engine::render_cache::RawSegments),
        root: root.path().to_path_buf(),
        made: kt_engine::render_cache::Made::of(60),
        cap: None,
    }));
    let items = kt_time::trace::testing::capture(|| {
        p.render_cache().kick();
        let deadline = kt_time::test_deadline();
        while !moments.iter().all(|t| p.disk_picture(*t).is_some()) {
            assert!(Instant::now() < deadline, "the prerender never wrote the run: {:?}", p.render_cache().counts());
            std::thread::sleep(Duration::from_millis(20));
        }
        told(&p, moments.len());
    });
    let stores: Vec<(u64, u64)> = kt_time::trace::testing::recs(&items)
        .iter()
        .filter(|r| r.ev == kt_time::trace::Ev::RenderCache as u16 && r.aux == kt_time::trace::render_cache::STORE)
        .map(|r| (r.c, r.a))
        .collect();
    let step = p.video_grid().frame_step();
    let holding: Vec<&(u64, u64)> = stores
        .iter()
        .filter(|(first, n)| moments.iter().any(|t| (*first as i64) <= t.0 && t.0 < *first as i64 + *n as i64 * step))
        .collect();
    assert_eq!(holding.len(), 1, "the run is one segment; written (first tick, moments): {stores:?}");
    assert!((holding[0].0 as i64) < moments[0].0, "it starts before the run's first moment: {stores:?}");
}

/// Where a test stops a disk, or a decoder.
#[derive(Default)]
struct Gate(std::sync::Mutex<bool>, std::sync::Condvar, std::sync::atomic::AtomicUsize);

impl Gate {
    fn pass(&self) {
        self.2.fetch_add(1, std::sync::atomic::Ordering::AcqRel);
        let mut open = self.0.lock().unwrap();
        while !*open {
            open = self.1.wait(open).unwrap();
        }
    }
    fn open(&self) {
        *self.0.lock().unwrap() = true;
        self.1.notify_all();
    }
    fn met(&self) -> usize {
        self.2.load(std::sync::atomic::Ordering::Acquire)
    }
}

/// Raw segments whose reads wait for the gate.
struct GatedSegments(std::sync::Arc<Gate>);
struct GatedReader(std::sync::Arc<Gate>, Box<dyn kt_media::segment::SegmentReader>);

impl kt_media::segment::SegmentReader for GatedReader {
    fn frame(&mut self, index: u32, w: u32, h: u32, out: &mut Vec<u8>) -> Result<(), String> {
        self.0.pass();
        self.1.frame(index, w, h, out)
    }
}

impl kt_media::segment::SegmentCodec for GatedSegments {
    fn codec(&self) -> &str {
        "raw"
    }
    fn writer(&self, path: &std::path::Path, w: u32, h: u32, fps: u32) -> Result<Box<dyn kt_media::segment::SegmentWriter>, String> {
        kt_engine::render_cache::RawSegments.writer(path, w, h, fps)
    }
    fn reader(&self, path: &std::path::Path, fps: u32) -> Result<Box<dyn kt_media::segment::SegmentReader>, String> {
        Ok(Box::new(GatedReader(self.0.clone(), kt_engine::render_cache::RawSegments.reader(path, fps)?)))
    }
    fn extension(&self) -> &str {
        "rgba"
    }
}

/// A source that never gives a frame: what it shows comes from the disk or not at all.
struct Stuck(Box<dyn MediaSource>, std::sync::Arc<Gate>);

impl MediaSource for Stuck {
    fn info(&self) -> &kt_media::MediaInfo {
        self.0.info()
    }
    fn identity(&self) -> Option<kt_media::SourceIdent> {
        self.0.identity()
    }
    fn read_audio_burst(&mut self, idx: i64) -> Result<kt_media::AudioBurst, kt_media::MediaError> {
        self.0.read_audio_burst(idx)
    }
    fn read_video_frame(&mut self, p: Tick, q: Option<Quality>) -> Result<kt_media::VideoFrame, kt_media::MediaError> {
        self.1.pass();
        self.0.read_video_frame(p, q)
    }
    fn keyframe_before(&self, p: Tick) -> Option<Tick> {
        self.0.keyframe_before(p)
    }
}

/// Test t3614 (render-cache-disk D3, found-defects 979): the disk answers a displayed frame late, after an
/// edit elsewhere and after the new state's moments were looked up: the moment stays bright. The answer wrote
/// the state it was ASKED at over the newer one, and nothing looked it up again.
#[test]
fn t3614_a_late_read_does_not_dim_the_moment() {
    let root = tempfile::tempdir().unwrap();
    let Some((a, moments)) = player(root.path(), 0.43) else { return };
    prerender(&a, &moments);
    a.render_cache().set_heavy_for_tests(Some(u64::MAX));
    a.render_cache().kick();
    let deadline = kt_time::test_deadline();
    let wait = |what: &str, ok: &dyn Fn() -> bool| {
        while !ok() {
            assert!(Instant::now() < deadline, "{what}");
            std::thread::sleep(Duration::from_millis(10));
        }
    };
    wait("the first player never rested", &|| a.render_cache().settled());
    let p = (*a.project()).clone();
    drop(a);

    // the same project again: nothing in memory, the decoders stand, and so does the disk
    let (disk, decoders) = (std::sync::Arc::new(Gate::default()), std::sync::Arc::new(Gate::default()));
    let sources: Vec<(MediaId, Box<dyn MediaSource>)> = p
        .media
        .iter()
        .map(|m| {
            let s = kt_media::factory::open_pseudo(&m.path).unwrap().unwrap();
            (m.id, Box::new(Stuck(s, decoders.clone())) as Box<dyn MediaSource>)
        })
        .collect();
    let (b, _ring) = Player::new(p.clone(), sources);
    b.set_preview_quality(Quality { width: 160, height: 90 });
    b.set_video_gpu(Some(kt_gpu::test_engine().unwrap()));
    b.render_cache().set_heavy_for_tests(Some(u64::MAX));
    b.render_cache().set_read_wait_for_tests(Some(Duration::from_millis(50)));
    b.set_render_cache(Some(Config {
        codec: std::sync::Arc::new(GatedSegments(disk.clone())),
        root: root.path().to_path_buf(),
        made: kt_engine::render_cache::Made::of(60),
        cap: None,
    }));
    b.seek(moments[0]);
    b.render_cache().kick();
    wait("the bars never drew the disk's moments", &|| bright(&b, &moments) == moments.len());
    // the displayed frame asks the disk, and goes on without it
    let _ = b.present_preview(moments[0], PresentOptions { glow: false });
    wait("the displayed frame asked nothing of the disk", &|| disk.met() > 0);

    // an event far from the moments is edited: the new state's moments are looked up
    let mut q = p;
    let end = moments[moments.len() - 1];
    let far = q.clips.edit_where(|c| c.kind == ClipKind::Video && (c.start > end || c.start + c.duration <= moments[0])).expect("scene guard: an event elsewhere");
    far.opacity = 0.11;
    b.set_project(q);
    b.wait_built();
    wait("the edit elsewhere dimmed the moments", &|| bright(&b, &moments) == moments.len());

    disk.open();
    wait("the late read never came", &|| b.render_cache().counts().1 > 0);
    // what it wrote is written before its count is seen by a second look
    for _ in 0..10 {
        assert_eq!(bright(&b, &moments), moments.len(), "the late answer dimmed its moment");
        std::thread::sleep(Duration::from_millis(5));
    }
    decoders.open();
}

/// A source whose name dies with the process, as a placeholder's.
struct Unnamed(Box<dyn MediaSource>);

impl MediaSource for Unnamed {
    fn info(&self) -> &kt_media::MediaInfo {
        self.0.info()
    }
    fn read_audio_burst(&mut self, idx: i64) -> Result<kt_media::AudioBurst, kt_media::MediaError> {
        self.0.read_audio_burst(idx)
    }
    fn read_video_frame(&mut self, p: Tick, q: Option<Quality>) -> Result<kt_media::VideoFrame, kt_media::MediaError> {
        self.0.read_video_frame(p, q)
    }
    fn keyframe_before(&self, p: Tick) -> Option<Tick> {
        self.0.keyframe_before(p)
    }
}

/// Test t4115 (durable-moment-key D2, found-defects 1062): memory and disk name a moment alike. A moment is
/// prerendered; a restart shows it from disk under the moment's own present key; its file replaced by
/// another under the same media id, the old picture is not shown; a moment with a frame whose name dies
/// with the process (a placeholder's) is neither written nor asked of the store.
#[test]
fn t4115_memory_and_disk_name_a_moment_alike() {
    alone::own_process!();
    let root = tempfile::tempdir().unwrap();
    let Some((a, moments)) = player(root.path(), 0.71) else { return };
    prerender(&a, &moments);
    drop(a);
    let Some((b, _)) = player(root.path(), 0.71) else { return };
    let t = moments[3];
    b.seek(moments[0]);
    b.play();
    assert!(matches!(b.present_preview(t, PresentOptions::default()), Some((_, true))), "from disk on the first ask");
    b.pause();
    assert!(b.render_cache().counts().1 >= 1, "restored");
    // the next ask finds it in the memo by the key every plan of the moment has (the producer may restore
    // other moments meanwhile)
    let items = kt_time::trace::testing::capture(|| {
        assert!(matches!(b.present_preview(t, PresentOptions::default()), Some((_, true))));
    });
    let again = kt_time::trace::testing::recs(&items)
        .iter()
        .filter(|r| r.ev == kt_time::trace::Ev::RenderCache as u16 && r.aux == kt_time::trace::render_cache::RESTORE && r.a == t.0 as u64)
        .count();
    assert_eq!(again, 0, "read from disk again: it was kept under another key");

    // every source replaced by one that decodes something else under the same ids
    let p = demo_project(DemoSources::Synth);
    for m in &p.media {
        b.replace_media(m.id, kt_media::factory::open_pseudo("synth:dc:0.5").unwrap().unwrap());
    }
    assert!(b.disk_picture(t).is_none(), "the old picture answers for the replaced file");
    // and one that has no name outside this process
    for m in &p.media {
        b.replace_media(m.id, Box::new(Unnamed(kt_media::factory::open_pseudo("synth:ramp").unwrap().unwrap())));
    }
    let written = b.render_cache().counts().0;
    for t in &moments {
        b.note_preview_cost(*t, 1_000_000_000, (160, 90));
    }
    b.render_cache().kick();
    let deadline = kt_time::test_deadline();
    while !b.render_cache().settled() {
        assert!(Instant::now() < deadline, "the prerender never settled");
        std::thread::sleep(Duration::from_millis(20));
    }
    assert!(moments.iter().all(|t| b.disk_picture(*t).is_none()), "an unnamed source's picture is on disk");
    assert_eq!(b.render_cache().counts().0, written);
}

/// A source whose every video read is refused: the answer comes, without the frame.
struct Refusing(Box<dyn MediaSource>, std::sync::Arc<std::sync::atomic::AtomicU64>);

impl MediaSource for Refusing {
    fn info(&self) -> &kt_media::MediaInfo {
        self.0.info()
    }
    fn identity(&self) -> Option<kt_media::SourceIdent> {
        self.0.identity()
    }
    fn read_audio_burst(&mut self, idx: i64) -> Result<kt_media::AudioBurst, kt_media::MediaError> {
        self.0.read_audio_burst(idx)
    }
    fn read_video_frame(&mut self, _p: Tick, _q: Option<Quality>) -> Result<kt_media::VideoFrame, kt_media::MediaError> {
        self.1.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        Err(kt_media::MediaError::Decode("refused".into()))
    }
    fn keyframe_before(&self, p: Tick) -> Option<Tick> {
        self.0.keyframe_before(p)
    }
}

/// Test t4144 (rest-is-said D9, found-defects 839): a heavy moment's source held behind a gate longer than any former
/// limit (three seconds a try, three tries) is written once it answers, with no abandon record; a source that answers
/// without the frame is asked again once and left, with its record.
#[test]
fn t4144_a_source_that_answers_late_is_prepared() {
    use kt_time::trace::{self, Ev, render_cache as rc};
    let root = tempfile::tempdir().unwrap();
    let Some((a, moments)) = player(root.path(), 0.47) else { return };
    let p = (*a.project()).clone();
    drop(a);
    for refuse in [false, true] {
        let gate = std::sync::Arc::new(Gate::default());
        let reads = std::sync::Arc::new(std::sync::atomic::AtomicU64::new(0));
        let sources: Vec<(MediaId, Box<dyn MediaSource>)> = p
            .media
            .iter()
            .map(|m| {
                let s = kt_media::factory::open_pseudo(&m.path).unwrap().unwrap();
                let s: Box<dyn MediaSource> = match refuse {
                    false => Box::new(Stuck(s, gate.clone())),
                    true => Box::new(Refusing(s, reads.clone())),
                };
                (m.id, s)
            })
            .collect();
        let (b, _ring) = Player::new(p.clone(), sources);
        b.set_preview_quality(Quality { width: 160, height: 90 });
        b.set_video_gpu(Some(kt_gpu::test_engine().unwrap()));
        b.render_cache().set_heavy_for_tests(Some(1));
        b.set_render_cache(Some(Config {
            codec: std::sync::Arc::new(kt_engine::render_cache::RawSegments),
            root: root.path().join(if refuse { "refused" } else { "late" }),
            made: kt_engine::render_cache::Made::of(60),
            cap: None,
        }));
        let t = moments[0];
        let items = trace::testing::capture(|| {
            b.note_preview_cost(t, 1_000_000_000, (160, 90));
            b.render_cache().kick();
            let deadline = kt_time::test_deadline();
            if refuse {
                while !b.render_cache().settled() {
                    assert!(Instant::now() < deadline, "the prerender never rested on a refusing source");
                    std::thread::sleep(Duration::from_millis(20));
                }
            } else {
                // longer than three tries of three seconds
                std::thread::sleep(Duration::from_secs(10));
                gate.open();
                while b.disk_picture(t).is_none() {
                    assert!(Instant::now() < deadline, "the late source's moment was never written: {:?}", b.render_cache().counts());
                    std::thread::sleep(Duration::from_millis(20));
                }
            }
        });
        let abandoned = trace::testing::recs(&items)
            .iter()
            .filter(|r| r.kind() == Some(Ev::RenderCache) && r.aux == rc::ABANDON && r.a == t.0 as u64)
            .count();
        match refuse {
            false => assert_eq!(abandoned, 0, "a source that answered late was given up"),
            true => assert_eq!(abandoned, 1, "a source that answered without the frame was not given up, once"),
        }
    }
}

/// A source whose every picture takes `.1` to decode (t3635).
struct Slow(Box<dyn MediaSource>, Duration);

impl MediaSource for Slow {
    fn info(&self) -> &kt_media::MediaInfo {
        self.0.info()
    }
    fn identity(&self) -> Option<kt_media::SourceIdent> {
        self.0.identity()
    }
    fn read_audio_burst(&mut self, idx: i64) -> Result<kt_media::AudioBurst, kt_media::MediaError> {
        self.0.read_audio_burst(idx)
    }
    fn read_video_frame(&mut self, p: Tick, q: Option<Quality>) -> Result<kt_media::VideoFrame, kt_media::MediaError> {
        std::thread::sleep(self.1);
        self.0.read_video_frame(p, q)
    }
    fn keyframe_before(&self, p: Tick) -> Option<Tick> {
        self.0.keyframe_before(p)
    }
}

/// Test t3635 (rest-is-said, the review of 666d2620, finding 2): a heavy Datamosh moment whose history decodes slowly is
/// written, with no abandon record. Its own layers are cached long before its history: a compose short of history with
/// nothing of the moment outstanding read as "the source answered without the frame", and three such gave it up in
/// microseconds.
#[test]
fn t3635_a_mosh_moment_with_a_slow_history_is_prepared() {
    use kt_time::trace::{self, Ev, render_cache as rc};
    kt_plugins_builtin::install();
    // a stream stage composes through the compute host: installed here, or the test passes only where an earlier test
    // of the process installed it (`cargo test`), and stands for ever alone (nextest)
    kt_plugin_api::compute::install(kt_gpu::compute::open);
    let Some(engine) = kt_gpu::test_engine() else { return };
    let root = tempfile::tempdir().unwrap();
    let mut p = Project::new(ProjectSettings {
        fps: 30,
        width: 320,
        height: 180,
        sample_rate: 48000,
        pitch_engine: Default::default(),
        default_shape: Default::default(),
        conform: Default::default(),
        settings_explicit: false,
    });
    p.media.push(MediaRef::new(MediaId(1), "synth:ramp"));
    let mut mosh = FxInstance::plugin("datamosh").expect("datamosh is built in");
    for (name, v) in [("lines", 0.0), ("before", 12.0), ("mosh", 1.0), ("gop", 12.0)] {
        assert!(mosh.set_param(name, v), "{name}");
    }
    let sec = 90_000i64;
    let clip = |id: u64, start: i64, fx: Vec<FxInstance>| ClipEvent { holds: Vec::new(),
        trackers: Vec::new(),
        r#gen: None,
        gen_auto: Vec::new(),
        gen_source: None,
        overrides: Vec::new(),
        geometry: Default::default(),
        geometry_pos: 0,
        geometry_auto: Vec::new(),
        id: ClipId(id),
        link_group: None,
        kind: ClipKind::Video,
        lane: 0,
        start: Tick(start),
        duration: Tick(sec),
        source_in: Tick(0),
        media: MediaId(1),
        gain_db: 0.0,
        reversed: false,
        fx_bypass: vec![],
        fx_auto: vec![],
        fx,
        opacity: 1.0,
        fx_off: false,
        masks: Default::default(),
        fx_in: Vec::new(),
    };
    p.clips.push(clip(1, 0, vec![]));
    p.clips.push(clip(2, sec, vec![mosh]));
    p.validate().unwrap();
    let sources: Vec<(MediaId, Box<dyn MediaSource>)> = vec![(
        MediaId(1),
        Box::new(Slow(kt_media::factory::open_pseudo("synth:ramp").unwrap().unwrap(), Duration::from_millis(15))),
    )];
    let (b, _ring) = Player::new(p, sources);
    b.set_preview_quality(Quality { width: 160, height: 90 });
    b.set_video_gpu(Some(engine));
    b.render_cache().set_heavy_for_tests(Some(1));
    b.set_render_cache(Some(Config {
        codec: std::sync::Arc::new(kt_engine::render_cache::RawSegments),
        root: root.path().join("mosh"),
        made: kt_engine::render_cache::Made::of(60),
        cap: None,
    }));
    // deep in the mosh: its history reaches back to the event's start
    let t = Tick(sec + sec / 2);
    let items = trace::testing::capture(|| {
        b.note_preview_cost(t, 1_000_000_000, (160, 90));
        b.render_cache().kick();
        let deadline = kt_time::test_deadline();
        while b.disk_picture(t).is_none() {
            assert!(Instant::now() < deadline, "the mosh moment was never written: {:?}", b.render_cache().counts());
            std::thread::sleep(Duration::from_millis(20));
        }
    });
    let abandoned = trace::testing::recs(&items)
        .iter()
        .filter(|r| r.kind() == Some(Ev::RenderCache) && r.aux == rc::ABANDON && r.a == t.0 as u64)
        .count();
    assert_eq!(abandoned, 0, "the mosh moment was given up while its history decoded");
}

/// The dropped player's threads have ENDED (rest-is-said): a bounded close returns while a thread it left behind still
/// runs, and the window after the drop must not hold that thread's work.
fn player_gone() {
    let ours = |n: &str| {
        ["engine-build", "audio-render", "prefetch", "preview-compose", "source-copies", "render-cache", "render-cache-read"]
            .contains(&n)
            || n.starts_with("media-worker-")
    };
    if let Err(left) = kt_time::rest::gone(kt_time::test_deadline(), ours) {
        panic!("the dropped player's threads are still there: {left:?}");
    }
}

/// A raw codec whose writers count their finishes and fail them when told.
struct Finishes {
    raw: kt_engine::render_cache::RawSegments,
    finished: std::sync::Arc<std::sync::atomic::AtomicU32>,
    fail: bool,
}

struct FinishWriter {
    inner: Box<dyn kt_engine::render_cache::SegmentWriter>,
    finished: std::sync::Arc<std::sync::atomic::AtomicU32>,
    fail: bool,
}

impl kt_engine::render_cache::SegmentWriter for FinishWriter {
    fn push(&mut self, rgba: &[u8]) -> Result<(), String> {
        self.inner.push(rgba)
    }
    fn finish(self: Box<Self>) -> Result<u64, String> {
        self.finished.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        let r = self.inner.finish();
        if self.fail { Err("the encoder failed".into()) } else { r }
    }
    fn encoder(&self) -> &str {
        "counted"
    }
}

impl kt_engine::render_cache::SegmentCodec for Finishes {
    fn codec(&self) -> &str {
        self.raw.codec()
    }
    fn writer(&self, path: &std::path::Path, w: u32, h: u32, fps: u32) -> Result<Box<dyn kt_engine::render_cache::SegmentWriter>, String> {
        let inner = self.raw.writer(path, w, h, fps)?;
        Ok(Box::new(FinishWriter { inner, finished: self.finished.clone(), fail: self.fail }))
    }
    fn reader(&self, path: &std::path::Path, fps: u32) -> Result<Box<dyn kt_engine::render_cache::SegmentReader>, String> {
        self.raw.reader(path, fps)
    }
    fn extension(&self) -> &str {
        self.raw.extension()
    }
}

/// Test t3646 (found-defects 1152): a segment with no frame (the prerender's encoder probe among them) is committed
/// without finishing its writer — a device encoder's flush is never driven for nothing — and leaves no file; a segment
/// whose finish fails leaves no file either.
#[test]
fn t3646_an_empty_segment_is_never_finished() {
    let root = tempfile::tempdir().unwrap();
    let folder = Folder::open(&root.path().join("kinetren-cache")).unwrap();
    let files = |d: &std::path::Path| std::fs::read_dir(d).map(|r| r.count()).unwrap_or(0);
    for fail in [false, true] {
        let finished = std::sync::Arc::new(std::sync::atomic::AtomicU32::new(0));
        let codec = std::sync::Arc::new(Finishes { raw: kt_engine::render_cache::RawSegments, finished: finished.clone(), fail });
        let store = DiskStore::open(folder.clone(), &format!("card|Test|{fail}"), None, codec).unwrap();
        let empty = store.begin(4, 4, 30).unwrap();
        assert_eq!(store.commit(empty, false), Ok(0), "an empty segment commits to nothing");
        assert_eq!(finished.load(std::sync::atomic::Ordering::SeqCst), 0, "an empty segment's writer was finished");
        assert_eq!(files(store.dir()), 0, "an empty segment left a file");
        let k = DiskKey { key: 2, salt: 1 };
        let mut seg = store.begin(4, 4, 30).unwrap();
        seg.push(k, &[9; 64]).unwrap();
        let r = store.commit(seg, false);
        assert_eq!(finished.load(std::sync::atomic::Ordering::SeqCst), 1);
        if fail {
            assert!(r.is_err() && !store.contains(k) && files(store.dir()) == 0, "a failed segment left a file: {r:?}");
        } else {
            assert!(r.is_ok() && store.contains(k), "{r:?}");
        }
    }
}

/// Test t4520 (cache-graphs D2), the frames' part: the prerender's writing adds the frames stored, its encoder time and
/// the bytes written; a restart's restore adds a hit and the bytes read; a moment the store does not hold, asked of it,
/// adds a miss. The mix's part is in `mix_durable.rs`.
#[test]
fn t4520_the_frames_tiers_counters_move_with_the_work() {
    alone::own_process!();
    let root = tempfile::tempdir().unwrap();
    let Some((a, moments)) = player(root.path(), 0.47) else { return };
    let before = a.disk_counts();
    assert_eq!(before, Default::default(), "a new player has counted nothing");
    prerender(&a, &moments);
    told(&a, moments.len());
    let c = a.disk_counts();
    assert!(c.f_stored >= moments.len() as u64, "the frames stored: {c:?}");
    assert!(c.enc_ns > 0, "the encoder's time is counted: {c:?}");
    assert!(c.write_bytes >= moments.len() as u64 * 160 * 90 * 4, "the bytes written: {c:?}");
    assert_eq!((c.f_hit, c.read_bytes), (0, 0), "writing reads nothing back: {c:?}");
    drop(a);
    // the restart: the moment comes from disk
    let Some((b, _)) = player(root.path(), 0.47) else { return };
    b.seek(moments[0]);
    b.play();
    let r = b.present_preview(moments[3], PresentOptions::default());
    assert!(matches!(r, Some((_, true))), "playing, the moment comes from disk: {r:?}");
    b.pause();
    let c = b.disk_counts();
    assert!(c.f_hit >= 1, "the restore is a hit: {c:?}");
    assert!(c.read_bytes >= 160 * 90, "the bytes read: {c:?}");
    // a moment never written, asked of the tier: a miss only where the tier should hold it — measured heavy here — and
    // once however often it is asked (spec-engine's F1); a light one was never the tier's
    let grid = b.video_grid();
    let light = grid.align_floor(Tick(moments[0].0 - 40 * grid.frame_step()));
    let heavy = grid.align_floor(Tick(moments[0].0 - 30 * grid.frame_step()));
    let misses = c.f_miss;
    for _ in 0..3 {
        let _ = b.present_preview(light, PresentOptions::default());
    }
    assert_eq!(b.disk_counts().f_miss, misses, "a light moment counted a miss: {:?}", b.disk_counts());
    b.note_preview_cost(heavy, 1_000_000_000, (160, 90));
    let deadline = kt_time::test_deadline();
    while b.disk_counts().f_miss == misses {
        assert!(Instant::now() < deadline, "asking an absent heavy moment counted no miss: {:?}", b.disk_counts());
        let _ = b.present_preview(heavy, PresentOptions::default());
        std::thread::sleep(Duration::from_millis(10));
    }
    for _ in 0..3 {
        let _ = b.present_preview(heavy, PresentOptions::default());
    }
    assert_eq!(b.disk_counts().f_miss, misses + 1, "asked again, the same moment counted again: {:?}", b.disk_counts());
}
