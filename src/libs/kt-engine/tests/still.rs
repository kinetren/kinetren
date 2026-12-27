//! save-frame (F-EXP-011): a saved frame is the export's frame of that moment, and its file's bytes carry no clock.

use kt_engine::export::{ExportBackends, render_raw_video_range_with};
use kt_engine::still::{Still, StillKind, encode_still, render_still};
use kt_media::synthetic::{AudioPattern, SyntheticSource};
use kt_media::{MediaSource, Quality};
use kt_model::*;
use kt_model::{StillOrigin, StillSync};
use kt_time::Tick;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

type Sources = Vec<(MediaId, Box<dyn MediaSource>)>;

fn clip(id: u64, lane: u32, start: i64, dur: i64, media: u64) -> ClipEvent {
    ClipEvent {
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
        start: Tick(start),
        duration: Tick(dur),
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

/// A generator with an effect over a synthetic background, and a source that is gone (its placeholder), 5 s.
fn scene() -> (Project, impl Fn() -> Sources) {
    let mut p = Project::new(ProjectSettings {
        fps: 30,
        width: 128,
        height: 72,
        sample_rate: 48000,
        pitch_engine: Default::default(),
        default_shape: Default::default(),
        conform: Default::default(),
        settings_explicit: false,
    });
    p.media.push(MediaRef::new(MediaId(1), "synth:dc:0.25"));
    p.media.push(MediaRef::new(MediaId(2), "gen:solid"));
    p.media.push(MediaRef::new(MediaId(3), "gone.mov"));
    let mut solid = clip(2, 0, 0, 5 * 90_000, 2);
    solid.r#gen = Some(GeneratorKind::solid(255, 136, 0));
    solid.opacity = 0.5;
    solid.fx = vec![FxInstance::plugin("blur").expect("blur")];
    let mut gone = clip(3, 2, 0, 5 * 90_000, 3);
    gone.opacity = 0.7;
    p.clips = vec![solid, clip(1, 1, 0, 5 * 90_000, 1), gone].into();
    p.normalize();
    p.validate().unwrap();
    let sources = || -> Sources {
        vec![
            (MediaId(1), Box::new(SyntheticSource::new(Tick(10 * 90_000), AudioPattern::Silence))),
            (MediaId(3), Box::new(kt_media::placeholder::PlaceholderSource::new("gone.mov"))),
        ]
    };
    (p, sources)
}

/// The export's own frame at `at`, rendered over a range around it.
fn export_frame(p: &Project, s: Sources, q: Quality, at: Tick, b: &ExportBackends) -> Vec<u8> {
    let never = Arc::new(AtomicBool::new(false));
    let step = 90_000 / 30;
    // the range starts a second before: the frame at `at` is one of many, as in a render
    let from = Tick(at.0 - 90_000);
    let mut frames = Vec::new();
    render_raw_video_range_with(p, s, q, Some((from, at + Tick(step))), b, &never, |_| {}, |f| {
        frames.push(f.to_vec());
        Ok(())
    })
    .expect("the export renders");
    frames.pop().expect("the frame at the moment")
}

/// t4350 (save-frame D1): the still is the export's frame byte for byte, at full size and at a smaller size of the same
/// proportions, with the placeholder of the source that is gone; with no device it is refused with the export's words.
#[test]
fn t4350_the_still_is_the_exports_frame() {
    if kt_gpu::testkit::no_gpu(kt_plugins_builtin::install) {
        return;
    }
    let (p, sources) = scene();
    let b = kt_gpu::testkit::backends();
    let never = Arc::new(AtomicBool::new(false));
    let at = Tick(3 * 90_000 + 4 * 3000 + 1000); // 3.4 s and a third of a frame: floored to the grid
    for q in [Quality { width: 128, height: 72 }, Quality { width: 64, height: 36 }] {
        let still = render_still(&p, sources(), q, at, &b, &never).expect("the still renders");
        assert_eq!((still.w, still.h), (q.width, q.height));
        let want = export_frame(&p, sources(), q, Tick(3 * 90_000 + 4 * 3000), &b);
        assert!(still.rgba == want, "at {}×{} the still is not the export's frame", q.width, q.height);
        assert!(still.rgba.chunks_exact(4).any(|px| px[3] > 0), "scene guard: the frame is empty");
    }
    // no device: the export's words, no picture
    let none = ExportBackends::default();
    let still = render_still(&p, sources(), Quality { width: 128, height: 72 }, at, &none, &never).expect_err("no device, no frame");
    let export = render_raw_video_range_with(&p, sources(), Quality { width: 128, height: 72 }, Some((at, at + Tick(1))), &none, &never, |_| {}, |_| Ok(()))
        .expect_err("the export refuses too");
    assert_eq!(still.to_string(), export.to_string(), "the still's refusal is not the export's");
}

/// t4351 (save-frame D4): the same still encodes to the same bytes, twice, as PNG and as JPEG; the PNG has no time or
/// text chunk and decodes to the still's colours exactly; the JPEG has no EXIF block; the type follows the extension.
#[test]
fn t4351_the_bytes_carry_no_clock() {
    let (w, h) = (16u32, 9u32);
    let rgba: Vec<u8> = (0..w * h).flat_map(|i| [(i * 7) as u8, (i * 13) as u8, (i * 29) as u8, 255]).collect();
    let still = Still { w, h, rgba };
    let png = encode_still(&still, StillKind::Png).unwrap();
    assert_eq!(png, encode_still(&still, StillKind::Png).unwrap(), "PNG differs run to run");
    let jpg = encode_still(&still, StillKind::Jpeg).unwrap();
    assert_eq!(jpg, encode_still(&still, StillKind::Jpeg).unwrap(), "JPEG differs run to run");
    // the PNG's chunks: none of time or text
    let mut i = 8;
    let mut kinds = Vec::new();
    while i + 8 <= png.len() {
        let len = u32::from_be_bytes(png[i..i + 4].try_into().unwrap()) as usize;
        kinds.push(String::from_utf8_lossy(&png[i + 4..i + 8]).to_string());
        i += 12 + len;
    }
    assert!(kinds.contains(&"IHDR".to_string()) && kinds.contains(&"IEND".to_string()), "{kinds:?}");
    for k in ["tIME", "tEXt", "iTXt", "zTXt"] {
        assert!(!kinds.iter().any(|x| x == k), "the PNG carries {k}: {kinds:?}");
    }
    let back = image::load_from_memory(&png).expect("PNG decodes").to_rgb8();
    let rgb: Vec<u8> = still.rgba.chunks_exact(4).flat_map(|p| [p[0], p[1], p[2]]).collect();
    assert_eq!(back.into_raw(), rgb, "the PNG is not the still's colours");
    assert!(!jpg.windows(4).any(|w| w == b"Exif"), "the JPEG carries EXIF");
    assert_eq!(&jpg[..2], &[0xFF, 0xD8]);
    assert_eq!(StillKind::of_path("a/cover.PNG".as_ref()), Some(StillKind::Png));
    assert_eq!(StillKind::of_path("cover.jpeg".as_ref()), Some(StillKind::Jpeg));
    assert_eq!(StillKind::of_path("cover.webp".as_ref()), None);
}

/// t4393 (save-frame D13): a still knows that its moment changed from the moment's content key alone — an edit at that
/// moment moves the key, an edit elsewhere does not — and no frame is composed to know it.
#[test]
fn t4393_the_moment_key_says_the_moment_changed() {
    kt_plugins_builtin::install();
    let (mut p, _) = scene();
    let q = Quality { width: 128, height: 72 };
    let at = Tick(3 * 90_000);
    let cache = kt_cache::BurstCache::new(kt_cache::CacheConfig::default());
    let key = |p: &Project| kt_engine::still::still_key(&kt_engine::VideoRenderer::new(p), &cache, at, q);
    let before = key(&p);
    assert_eq!(before, key(&p), "the key is not stable");
    // an event far from the moment: the same key
    let mut later = clip(9, 3, 8 * 90_000, 90_000, 1);
    later.opacity = 0.3;
    p.clips.push(later);
    p.normalize();
    assert_eq!(key(&p), before, "an edit elsewhere moved the moment's key");
    // the solid at the moment changes its level: another key (a generator's VALUES are its source's, law P: the player's
    // adopted sources name them in the key, a bare renderer has none)
    let i = p.clips.iter().position(|c| c.id == ClipId(2)).unwrap();
    p.clips[i].opacity = 0.9;
    assert_ne!(key(&p), before, "an edit at the moment kept the key");
    assert_eq!(cache.video_bytes(), 0, "a frame was decoded to know it");
}

/// t4394 (save-frame D13): a still placed inside the moment it captures is seen so; elsewhere, or inside another
/// composition's time, it is not.
#[test]
fn t4394_a_still_inside_its_own_moment() {
    kt_plugins_builtin::install();
    let (mut p, _) = scene();
    p.media.push(MediaRef::new(MediaId(7), "frames/kt-scene-00h00m03s00f.png"));
    let origin = StillOrigin { at: Tick(3 * 90_000), reel: None, size: (128, 72), key: 1, sync: StillSync::Auto };
    assert!(!kt_engine::still::still_in_own_moment(&p, MediaId(7), &origin), "not placed: not inside");
    let mut c = clip(8, 3, 4 * 90_000, 2 * 90_000, 7);
    p.clips.push(c.clone());
    p.normalize();
    assert!(!kt_engine::still::still_in_own_moment(&p, MediaId(7), &origin), "placed after the moment: not inside");
    p.clips.retain(|x| x.id != ClipId(8));
    c.start = Tick(2 * 90_000);
    p.clips.push(c);
    p.normalize();
    assert!(kt_engine::still::still_in_own_moment(&p, MediaId(7), &origin), "placed over its own moment: not seen");
    // the origin raises the project file to format 18 by content and travels in it
    let plain = kt_model::project_file::version_for(&p);
    assert!(plain < kt_model::project_file::PROJECT_FILE_VERSION_STILLS);
    let i = p.media.iter().position(|m| m.id == MediaId(7)).unwrap();
    p.media[i].still_of = Some(origin);
    assert_eq!(kt_model::project_file::version_for(&p), kt_model::project_file::PROJECT_FILE_VERSION_STILLS);
    let text = kt_model::project_file::to_text(&p, None);
    let back = kt_model::project_file::from_text(&text).expect("readable").project;
    assert_eq!(back.media[i].still_of, Some(origin), "the origin does not round trip");
}
