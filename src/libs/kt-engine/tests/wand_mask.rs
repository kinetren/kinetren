//! magic-wand-mask: a wand in the plan — on an event it reads the decoded frame, on a track or a composition instance the
//! executor reads the sub-composite back, only when the picture changes.

use kt_engine::VideoRenderer;
use kt_media::{AudioBurst, MediaError, MediaInfo, MediaSource, Quality, VideoFrame};
use kt_model::*;
use kt_time::Tick;

const Q: Quality = Quality { width: 128, height: 72 };
const FRAME: i64 = 3_000;
const WALL: u8 = 140;
const BALL: [u8; 3] = [220, 30, 30];

/// A red ball of radius 10 moving right a pixel a frame across a grey wall that dims a level a frame.
struct Ball {
    info: MediaInfo,
}

impl Ball {
    fn new() -> Ball {
        Ball { info: MediaInfo { duration: Tick(90_000 * 60), has_video: true, has_audio: false, fps: Some((30, 1)), width: 128, height: 72, sar: (1, 1), still: false } }
    }
    fn centre(k: i64) -> (f64, f64) {
        (30.0 + k as f64, 36.0)
    }
}

impl MediaSource for Ball {
    fn info(&self) -> &MediaInfo {
        &self.info
    }
    fn read_audio_burst(&mut self, idx: i64) -> Result<AudioBurst, MediaError> {
        Ok(AudioBurst::silence(idx))
    }
    fn read_video_frame(&mut self, pts: Tick, quality: Option<Quality>) -> Result<VideoFrame, MediaError> {
        let q = quality.unwrap_or(Q);
        let k = pts.0.div_euclid(FRAME);
        let (cx, cy) = Ball::centre(k);
        let (sx, sy) = (q.width as f64 / 128.0, q.height as f64 / 72.0);
        let wall = WALL.saturating_sub(k as u8);
        let mut rgba = vec![0u8; (q.width * q.height * 4) as usize];
        for y in 0..q.height {
            for x in 0..q.width {
                let (fx, fy) = ((x as f64 + 0.5) / sx, (y as f64 + 0.5) / sy);
                let c = if (fx - cx).powi(2) + (fy - cy).powi(2) <= 100.0 { BALL } else { [wall; 3] };
                let i = ((y * q.width + x) * 4) as usize;
                rgba[i..i + 4].copy_from_slice(&[c[0], c[1], c[2], 255]);
            }
        }
        Ok(VideoFrame { pts: Tick(k * FRAME), width: q.width, height: q.height, rgba: rgba.into_boxed_slice(), has_alpha: false })
    }
    fn keyframe_before(&self, pts: Tick) -> Option<Tick> {
        Some(Tick(pts.0.max(0)))
    }
}

fn settings() -> ProjectSettings {
    ProjectSettings {
        fps: 30,
        width: 128,
        height: 72,
        sample_rate: 48000,
        pitch_engine: Default::default(),
        default_shape: Default::default(),
        conform: Default::default(),
        settings_explicit: false,
    }
}

fn clip() -> ClipEvent {
    ClipEvent {
        r#gen: None,
        gen_auto: Vec::new(),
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
        duration: Tick(90_000 * 4),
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
    }
}

/// A wand with one seed keyed at the ball's centre at frames 0, 30 and 60.
fn follow() -> Mask {
    let at = |k: i64| {
        let (x, y) = Ball::centre(k);
        (x / 128.0, y / 72.0)
    };
    let mut m = Mask::new(
        1,
        "Wand 1",
        MaskShape::Wand { seeds: vec![Seed { id: 0, x: at(0).0, y: at(0).1, sub: false }], tol: WAND_TOL, range: false, space: WandSpace::Rgb, fill: false },
    );
    let key = |row: &str, f: &dyn Fn(i64) -> f64| ParamCurve {
        param: row.into(),
        keys: [0, 30, 60].iter().map(|&k| AutoKey::shaped(Tick(k * FRAME), f(k), SegShape::Linear)).collect(),
        source: CurveSource::Keys,
    };
    m.auto.push(key("s0.x", &|k| at(k).0));
    m.auto.push(key("s0.y", &|k| at(k).1));
    m
}

/// A wand with one seed standing at the ball's centre at frame `k` (a track's masks are static).
fn still(k: i64) -> Mask {
    let (x, y) = Ball::centre(k);
    Mask::new(
        1,
        "Wand 1",
        MaskShape::Wand { seeds: vec![Seed { id: 0, x: x / 128.0, y: y / 72.0, sub: false }], tol: WAND_TOL, range: false, space: WandSpace::Rgb, fill: false },
    )
}

fn project(event_masks: Vec<Mask>, track_masks: Vec<Mask>) -> Project {
    kt_plugins_builtin::install();
    let mut p = Project::new(settings());
    p.media.push(MediaRef::new(MediaId(1), "ball.mp4"));
    let mut c = clip();
    c.masks.picture = event_masks;
    p.clips = vec![c].into();
    p.normalize();
    let vt = p.tracks.iter().position(|t| t.kind == LaneKind::Video).unwrap();
    p.tracks[vt].masks = track_masks;
    p.validate().unwrap();
    p
}

fn compose(p: &Project, cache: &kt_cache::BurstCache, t: Tick) -> Vec<u8> {
    let mut facts = kt_engine::SourceFacts::default();
    facts.observe(MediaId(1), Ball::new().info());
    let video = VideoRenderer::new_with_facts(p, &facts);
    let mut s = Ball::new();
    // decoded once, as a player keeps its frames: a frame inserted again is another serial, another picture
    for (media, pts, dq) in video.layers_at(t, Q) {
        let (sid, idx) = (kt_engine::source_id(media), kt_engine::video::video_cache_idx(pts));
        if cache.get_video(sid, Some(dq), idx).is_none() {
            let frame = s.read_video_frame(pts, Some(dq)).unwrap();
            cache.insert_video(sid, Some(dq), idx, frame.into());
        }
    }
    kt_gpu::testkit::compose(&video, cache, t, Q).0
}

fn alpha(f: &[u8], x: u32, y: u32) -> u8 {
    f[((y * Q.width + x) * 4 + 3) as usize]
}

/// The covered pixels' bounding disc: its centre and the farthest covered pixel from it.
fn covered(f: &[u8]) -> ((f64, f64), f64, usize) {
    let mut pts = Vec::new();
    for y in 0..Q.height {
        for x in 0..Q.width {
            if alpha(f, x, y) > 127 {
                pts.push((x as f64 + 0.5, y as f64 + 0.5));
            }
        }
    }
    let n = pts.len().max(1) as f64;
    let c = (pts.iter().map(|p| p.0).sum::<f64>() / n, pts.iter().map(|p| p.1).sum::<f64>() / n);
    let r = pts.iter().map(|p| ((p.0 - c.0).powi(2) + (p.1 - c.1).powi(2)).sqrt()).fold(0.0, f64::max);
    (c, r, pts.len())
}

/// Test t3536: a seed keyed at the ball's centre follows it while the wall dims: at frames 0, 30 and 60 the coverage is the
/// ball within one analysis pixel and the wall is uncovered. On a track (whose masks are static) a seed standing where the
/// ball passes takes the ball at frames 25, 30 and 35 the same way, read from the track's composite.
#[test]
fn t3536_a_keyed_seed_follows_the_object() {
    if kt_gpu::testkit::no_gpu(kt_plugins_builtin::install) {
        return;
    }
    for (what, p, ks) in [("event", project(vec![follow()], vec![]), [0i64, 30, 60]), ("track", project(vec![], vec![still(30)]), [25, 30, 35])] {
        let cache = kt_cache::BurstCache::new(kt_cache::CacheConfig::default());
        for k in ks {
            let f = compose(&p, &cache, Tick(k * FRAME));
            let (c, r, n) = covered(&f);
            let want = Ball::centre(k);
            assert!(n > 200, "{what} frame {k}: {n} pixels covered");
            assert!((c.0 - want.0).abs() < 1.0 && (c.1 - want.1).abs() < 1.0, "{what} frame {k}: centre {c:?} against {want:?}");
            assert!(r < 11.0, "{what} frame {k}: the coverage reaches {r} px from the centre (the ball is 10)");
            assert_eq!(alpha(&f, 120, 10), 0, "{what} frame {k}: the wall is covered");
        }
    }
}

/// Test t3544 (the orchestrator's condition, 2026-12-01): a wand on a track reads its sub-composite back only when that
/// picture changes — four frames composed twice read back four times, not eight, and a held frame composed again reads
/// nothing; a wand on an event reads no sub-composite at all.
#[test]
fn t3544_the_track_wand_reads_back_only_a_changed_picture() {
    if kt_gpu::testkit::no_gpu(kt_plugins_builtin::install) {
        return;
    }
    let p = project(vec![], vec![still(11)]);
    let cache = kt_cache::BurstCache::new(kt_cache::CacheConfig::default());
    let before = kt_gpu::wand_reads();
    for _lap in 0..2 {
        for k in 0..4 {
            compose(&p, &cache, Tick((10 + k) * FRAME));
        }
    }
    assert_eq!(kt_gpu::wand_reads() - before, 4, "a looped range read its frames back again on the second lap");
    let held = kt_gpu::wand_reads();
    for _ in 0..3 {
        compose(&p, &cache, Tick(12 * FRAME));
    }
    assert_eq!(kt_gpu::wand_reads(), held, "a held frame was read back");
    let e = project(vec![follow()], vec![]);
    let quiet = kt_gpu::wand_reads();
    compose(&e, &cache, Tick(20 * FRAME));
    assert_eq!(kt_gpu::wand_reads(), quiet, "a wand on an event read a sub-composite back");
}
