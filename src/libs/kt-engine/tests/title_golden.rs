//! Test 485 (R.52 C2; determinism-relaxed D5): TITLE GOLDEN — the scene “a kt-text title over a solid generator”, held to
//! its stored frames (`references/t485_title_video.bin`) within `FrameTol::GEOM`, on every platform. It guards kt-text
//! (the vendored font, the shapers): a change that moves glyphs past the class turns red HERE, and re-storing is
//! deliberate (kt-text/AGENTS.md, FONT-MANIFEST.txt). The frames were stored from the tree whose hash was
//! GOLDEN_TITLE_VIDEO 0x95267f57405a8c95 (its history: git log of this file).

use kt_engine::{VideoRenderer, };
use kt_media::{MediaSource, Quality};
use kt_model::*;
use kt_time::Tick;

type Sources = Vec<(MediaId, Box<dyn MediaSource>)>;

fn title_project() -> (Project, Sources) {
    let mut p = Project::new(ProjectSettings {
        fps: 30,
        width: 320,
        height: 180,
        sample_rate: 48000,
        pitch_engine: Default::default(),

        default_shape: Default::default(),

        conform: Default::default(),

        settings_explicit: false, precision: Default::default(),
    });
    let mut title = GeneratorKind::default_text();
    if let GeneratorKind::Text { text, bold, size, fill_r, fill_g, fill_b, .. } = &mut title {
        *text = "Kinotrain\nР.52 титр".into();
        *bold = true;
        *size = 0.16;
        (*fill_r, *fill_g, *fill_b) = (255, 136, 0);
    }
    let solid = GeneratorKind::solid(16, 32, 64);
    // R.59, stage 2 (t662): on the media path the KIND stays, the values moved
    // to the event. ONLY THE PROJECT CONSTRUCTION was rewritten — the reference
    // `GOLDEN_TITLE_VIDEO` must stay the same to the bit.
    p.media.push(MediaRef::new(MediaId(1), gen_kind_path(&solid)));
    p.media.push(MediaRef::new(MediaId(2), gen_kind_path(&title)));
    let clip = |id: u64, lane: u32, media: u64| ClipEvent {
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
        id: ClipId(id),
        link_group: None,
        kind: ClipKind::Video,
        lane,
        start: Tick(0),
        duration: Tick(60_000),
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
    };
    let mut back = clip(1, 1, 1);
    back.r#gen = Some(solid);
    let mut front = clip(2, 0, 2);
    front.r#gen = Some(title);
    p.clips = vec![back, front].into();
    p.normalize(); // tracks for the content (R.62)
    p.validate().unwrap();
    // the generator sources are opened by the export ITSELF: their addresses are derived
    // from the events, and the caller has nowhere to take them from
    let sources: Sources = vec![];
    (p, sources)
}

/// The title's export, frame by frame (320×180 RGBA).
fn run_frames() -> Vec<Vec<u8>> {
    let (p, sources) = title_project();
    let q = Quality::new(320, 180);
    let mut all = Vec::new();
    kt_gpu::testkit::render(&p, sources, q, |rgba| {
        all.push(rgba.to_vec());
        Ok(())
    })
    .unwrap();
    all
}

fn refs() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("references")
}

/// The export held to the stored frames within `FrameTol::GEOM` (a glyph's edge is decided by a coverage the shaper and
/// the rasteriser compute).
fn holds_its_frames(frames: &[Vec<u8>], label: &str) {
    let stored = kt_time::testing::reference(&refs(), "t485_title_video", || frames.concat());
    let size = 320 * 180 * 4;
    assert_eq!(stored.len(), frames.len() * size, "{label}: the stored frames are not the export's count");
    for (k, (got, want)) in frames.iter().zip(stored.chunks_exact(size)).enumerate() {
        kt_gpu::assert_frames_close(want, got, 320, 180, kt_gpu::FrameTol::GEOM, &format!("{label} frame {k}"));
    }
}

#[test]
fn t485_title_export_is_deterministic() {
    if kt_gpu::testkit::no_gpu(kt_plugins_builtin::install) {
        return;
    }
    kt_plugins_builtin::install();
    let a = run_frames();
    let b = run_frames();
    assert!(a == b, "the export of a title must be byte for byte between runs (one machine, level 2)");
    let frame = &a[7];
    // the title is really in the frame: there are pixels of the fill color over the background
    let orange = frame
        .chunks_exact(4)
        .filter(|px| px[0] > 200 && px[1] > 90 && px[1] < 180 && px[2] < 60)
        .count();
    assert!(orange > 100, "the title is not visible in the frame: {orange} pixels of fill");
    let bg = frame.chunks_exact(4).filter(|px| px == &[16, 32, 64, 255]).count();
    assert!(bg > 1000, "the solid background under the title disappeared: {bg}");
}

#[test]
fn t485_title_matches_committed_golden() {
    if kt_gpu::testkit::no_gpu(kt_plugins_builtin::install) {
        return;
    }
    kt_plugins_builtin::install();
    holds_its_frames(&run_frames(), "the title");
}

/// Preview == export on the title scene (invariant 7): frame No. 7 of the export
/// is byte-for-byte equal to the preview composite of the same moment.
#[test]
fn t485_title_preview_equals_export() {
    if kt_gpu::testkit::no_gpu(kt_plugins_builtin::install) {
        return;
    }
    kt_plugins_builtin::install();
    let export_frame = run_frames().swap_remove(7);
    let (p, sources) = title_project();
    let q = Quality::new(320, 180);
    let video = VideoRenderer::new(&p);
    let cache = kt_cache::BurstCache::new(kt_cache::CacheConfig::default());
    let t = Tick(7 * 3000);
    let mut srcs: std::collections::HashMap<MediaId, Box<dyn MediaSource>> =
        sources.into_iter().collect();
    // the preview raises the generator sources with the same list as the export
    for (addr, state) in kt_engine::gen_sources(&p) {
        srcs.insert(addr, kt_media::factory::open_gen(&state));
    }
    for (media, src_pts, q) in video.layers_at(t, q) {
        let frame = srcs.get_mut(&media).unwrap().read_video_frame(src_pts, Some(q)).unwrap();
        cache.insert_video(
            kt_engine::source_id(media),
            Some(q),
            kt_engine::video::video_cache_idx(src_pts),
            frame.into(),
        );
    }
    let (preview, complete) = kt_gpu::testkit::compose(&video, &cache, t, q);
    assert!(complete, "the title composite must be complete");
    assert_eq!(preview, export_frame, "preview and export must match byte for byte");
}

/// Test 662 (R.59, stage 2; determinism-relaxed D5): moving the generator's values to the EVENT does not move the
/// picture: the project is built the new way and its export holds the title's stored frames.
#[test]
fn t662_moving_values_to_the_event_did_not_move_the_golden() {
    if kt_gpu::testkit::no_gpu(kt_plugins_builtin::install) {
        return;
    }
    kt_plugins_builtin::install();
    let (p, sources) = title_project();
    assert!(sources.is_empty(), "the export itself raises the generator sources");
    // the media path carries ONLY THE KIND
    assert_eq!(p.media[0].path, "gen:solid");
    assert_eq!(p.media[1].path, "gen:text", "title text does not live in the media path");
    // and the values — on the events, and each has its own
    assert!(p.clips[0].r#gen.as_ref().is_some_and(|g| g.tag() == "solid"));
    assert!(matches!(p.clips[1].r#gen, Some(GeneratorKind::Text { .. })));
    // the source address is derived from the EVENT
    assert_eq!(kt_engine::clip_source_addr(&p.clips[1]), kt_engine::gen_source_addr(p.clips[1].id));
    holds_its_frames(&run_frames(), "the title built the new way");
}
