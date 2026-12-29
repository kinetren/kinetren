//! Test 11: golden export.
//! - raw streams (RGBA + f32) are deterministic from run to run;
//! - the hashes match the committed references of THIS platform (a table per os/arch,
//!   windows-build: libm/sinc coefficients may give other bits on another platform, then
//!   its row is revised consciously; t859 keeps a row for every delivered platform);
//! - “preview == export”: a frame from the export stream is byte for byte equal to the
//!   frame of the preview composite at the same Quality (a single path — invariant No. 7).

use kt_engine::{VideoRenderer, render_raw_audio, };
use kt_media::synthetic::{AudioPattern, SyntheticSource};
use kt_media::{MediaSource, Quality};
use kt_model::*;
use kt_time::Tick;

/// FNV-1a: no dependencies, stable.
fn fnv(bytes: &[u8]) -> u64 {
    let mut h = 0xcbf29ce484222325u64;
    for &b in bytes {
        h ^= b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}

/// Test 11 project: concatenation + crossfade + slowed with automation.
fn golden_project() -> Project {
    let mut p = Project::new(ProjectSettings {
        fps: 30,
        width: 128,
        height: 72,
        sample_rate: 48000,
        pitch_engine: Default::default(),

        default_shape: Default::default(),

        conform: Default::default(),

        settings_explicit: false, precision: Default::default(),
    });
    for (id, path) in
        [(1, "synth:ramp"), (2, "synth:dc:0.5"), (3, "synth:impulse"), (4, "synth:ramp")]
    {
        p.media.push(MediaRef::new(MediaId(id), path));
    }
    let sec = 90_000i64;
    p.clips = vec![
        // concatenation end-to-end (the ramp continues the source)
        ClipEvent {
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
            kind: ClipKind::Audio,
            lane: 0,
            start: Tick(0),
            duration: Tick(sec),
            source_in: Tick(0),
            media: MediaId(1),
            gain_db: 0.0,
            reversed: false,
            fx_bypass: vec![],
            fx_auto: vec![],
            fx: vec![],
            opacity: 1.0,
            fx_off: false,
            fx_in: Vec::new(),
        },
        // R.24: the former overlap [1.5 s, 2 s) is converted to an end-to-end join C = 1.75 s +
        // a transition (the window is the same) — the render bytes must match the old
        // GOLDEN (the cornerstone check of the conversion, t136)
        ClipEvent {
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
            id: ClipId(2),
            link_group: None,
            kind: ClipKind::Audio,
            lane: 0,
            start: Tick(sec),
            duration: Tick(sec * 3 / 4),
            source_in: Tick(sec),
            media: MediaId(1),
            gain_db: 0.0,
            reversed: false,
            fx_bypass: vec![],
            fx_auto: vec![],
            fx: vec![],
            opacity: 1.0,
            fx_off: false,
            fx_in: Vec::new(),
        },
        // crossfade: DC through the transition with the second ramp clip
        ClipEvent {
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
            id: ClipId(3),
            link_group: None,
            kind: ClipKind::Audio,
            lane: 0,
            start: Tick(sec * 7 / 4),
            duration: Tick(sec * 3 / 4),
            source_in: Tick(sec / 4),
            media: MediaId(2),
            gain_db: -3.0,
            reversed: false,
            fx_bypass: vec![],
            fx_auto: vec![],
            fx: vec![],
            opacity: 1.0,
            fx_off: false,
            fx_in: Vec::new(),
        },
        // slowed with automation + reverb on a separate track
        ClipEvent {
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
            id: ClipId(4),
            link_group: None,
            kind: ClipKind::Audio,
            lane: 1,
            start: Tick(0),
            duration: Tick(2 * sec),
            source_in: Tick(0),
            media: MediaId(3),
            gain_db: 0.0,
            reversed: false,
            fx_bypass: vec![],
            // slowed automation — through the common curves (R.33): keys in the
            // MATERIAL ticks. The 0.3/0.7 fractions of the former domain at source_in = 0 and
            // a length of 2 s give exactly these ticks, so the sound is byte for byte
            // as before and GOLDEN_AUDIO was not regenerated.
            fx_auto: vec![vec![
                ParamCurve {
                    param: "rate".into(),

                    keys: AutoKey::linear(vec![
                        AutoKey::at(Tick(2 * sec * 3 / 10), 1.0),
                        AutoKey::at(Tick(2 * sec * 7 / 10), 0.5),
                    ]),
                    source: Default::default(),
                },
                ParamCurve {
                    param: "mix".into(),

                    keys: AutoKey::linear(vec![
                        AutoKey::at(Tick(2 * sec * 3 / 10), 0.4),
                        AutoKey::at(Tick(2 * sec * 7 / 10), 0.1),
                    ]),
                    source: Default::default(),
                },
            ]],
            fx: vec![kt_model::FxInstance::plugin_with("slowed_reverb", &[0.7, 0.4, 85.0, 0.32, 0.58, 0.95, 0.0, 0.0, 1.0]).unwrap()],
            opacity: 1.0,
            fx_off: false,
            fx_in: Vec::new(),
        },
        // video: two layers with overlap (z-composite)
        ClipEvent {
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
            id: ClipId(5),
            link_group: None,
            kind: ClipKind::Video,
            lane: 0,
            start: Tick(0),
            duration: Tick(2 * sec),
            source_in: Tick(0),
            media: MediaId(1),
            gain_db: 0.0,
            reversed: false,
            fx_bypass: vec![],
            fx_auto: vec![],
            fx: vec![],
            opacity: 1.0,
            fx_off: false,
            fx_in: Vec::new(),
        },
        ClipEvent {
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
            id: ClipId(6),
            link_group: None,
            kind: ClipKind::Video,
            lane: 1,
            start: Tick(sec / 2),
            duration: Tick(sec),
            source_in: Tick(0),
            media: MediaId(4),
            gain_db: 0.0,
            reversed: false,
            fx_bypass: vec![],
            fx_auto: vec![],
            fx: vec![],
            opacity: 1.0,
            fx_off: false,
            fx_in: Vec::new(),
        },
    ].into();
    p.transitions.push(TransitionEvent {
        id: TransitionId(1),
        a: Some(ClipId(2)),
        b: Some(ClipId(3)),
        in_offset: Tick(sec / 4),
        out_offset: Tick(sec / 4),
        kind: TransitionKind::Crossfade,
        audio: Default::default(),
        auto: vec![],
        invert: false,
    });
    p.normalize(); // tracks fitted to the content (R.62)
    p.validate().unwrap();
    p
}

fn sources(ids: &[(u64, AudioPattern)]) -> Vec<(MediaId, Box<dyn MediaSource>)> {
    ids.iter()
        .map(|&(id, pat)| {
            (
                MediaId(id),
                Box::new(SyntheticSource::new(Tick(90_000 * 60), pat)) as Box<dyn MediaSource>,
            )
        })
        .collect()
}

fn all_sources() -> Vec<(MediaId, Box<dyn MediaSource>)> {
    sources(&[
        (1, AudioPattern::Ramp),
        (2, AudioPattern::Dc { value: 0.5 }),
        (3, AudioPattern::Impulse),
        (4, AudioPattern::Ramp),
    ])
}

/// The export's two streams: the audio samples and the video frames (128×72 RGBA, in order).
fn run_export_streams() -> (Vec<f32>, Vec<Vec<u8>>) {
    let p = golden_project();
    let mut audio = Vec::new();
    let astats = render_raw_audio(&p, all_sources(), |chunk| {
        audio.extend_from_slice(chunk);
        Ok(())
    })
    .unwrap();
    let q = Quality::new(128, 72);
    let mut video = Vec::new();
    let vstats = kt_gpu::testkit::render(&p, all_sources(), q, |rgba| {
        video.push(rgba.to_vec());
        Ok(())
    })
    .unwrap();
    assert_eq!(astats.underruns, 0);
    assert_eq!(vstats.missing_video_layers, 0);
    assert_eq!((astats.audio_frames, vstats.video_frames), ((audio.len() / 2) as u64, video.len() as u64));
    (audio, video)
}

#[test]
fn t11_streams_are_deterministic_across_runs() {
    if kt_gpu::testkit::no_gpu(kt_plugins_builtin::install) {
        return;
    }
    kt_plugins_builtin::install();
    let a = run_export_streams();
    let b = run_export_streams();
    // level 2 (determinism-relaxed D1): the same program on the same machine, the same bytes
    let bits = |v: &[f32]| v.iter().map(|x| x.to_bits()).collect::<Vec<_>>();
    assert!(bits(&a.0) == bits(&b.0) && a.1 == b.1, "export must be reproducible byte for byte on one machine");
    // 2.5 seconds of the timeline (the end of the crossfade clip): 120000 audio frames, 75 video frames
    assert_eq!(a.0.len(), 120_000 * 2);
    assert_eq!(a.1.len(), 75);
}

/// The platforms people get a build for (capability `distribution`).
pub const DELIVERED: [(&str, &str); 2] = [("linux", "x86_64"), ("windows", "x86_64")];

fn refs() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("references")
}

/// The scene's worst audio kind is the Slowed+Reverb of clip 4 (its warp's resampler and the reverb): CLOSE.
const EXPORT_AUDIO_TOL: kt_engine::testkit::AudioTol = kt_engine::testkit::AudioTol::CLOSE;

/// t11 (determinism-relaxed D5): the export's streams held to ONE stored reference on every platform, the audio by its
/// class, the video frame by frame within `FrameTol::BILINEAR`. The former per-platform hash table is gone: a platform's
/// libm or a device's last bit moves nothing outside the class. The references were stored from the tree whose hashes
/// were GOLDEN_AUDIO 0x0a9c8e22f9f1e8c2, GOLDEN_VIDEO 0x95b790352d74f586 (the history of those values: git log of this file).
#[test]
fn t11_streams_match_committed_golden() {
    if kt_gpu::testkit::no_gpu(kt_plugins_builtin::install) {
        return;
    }
    kt_plugins_builtin::install();
    let (audio, video) = run_export_streams();
    let stored_audio =
        kt_time::testing::bytes_f32(&kt_time::testing::reference(&refs(), "t11_audio", || kt_time::testing::f32_bytes(&audio)));
    kt_engine::testkit::assert_audio_close(&audio, &stored_audio, EXPORT_AUDIO_TOL, "t11 export audio");
    let stored_video = kt_time::testing::reference(&refs(), "t11_video", || video.concat());
    let frame = 128 * 72 * 4;
    assert_eq!(stored_video.len(), video.len() * frame, "the stored frames are not the export's count");
    for (k, (got, want)) in video.iter().zip(stored_video.chunks_exact(frame)).enumerate() {
        kt_gpu::assert_frames_close(want, got, 128, 72, kt_gpu::FrameTol::BILINEAR, &format!("t11 export frame {k}"));
    }
}

/// t859 (windows-build, export; determinism-relaxed D5): every delivered platform is held by the stored references of
/// the export and of the title — one each, for every platform, so none is compared against nothing.
#[test]
fn t859_every_delivered_platform_has_references() {
    assert!(!DELIVERED.is_empty());
    for name in ["t11_audio", "t11_video", "t485_title_video"] {
        assert!(refs().join(format!("{name}.bin")).is_file(), "no stored reference {name}: every platform needs it");
        assert!(kt_time::testing::provenance(&refs(), name).is_some(), "the stored reference {name} has no provenance row");
    }
    // every stored file of the crates that keep references has its row (the machine and the day)
    for dir in ["", "../kt-media", "../kt-fx"] {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(dir).join("references");
        for e in std::fs::read_dir(&dir).unwrap() {
            let path = e.unwrap().path();
            if path.extension().is_some_and(|x| x == "bin") {
                let name = path.file_stem().unwrap().to_string_lossy();
                assert!(kt_time::testing::provenance(&dir, &name).is_some(), "{} has no provenance row", path.display());
            }
        }
    }
}

/// t4182 (determinism-relaxed D5): the reference tool regenerates what it replaces when nothing changed. The export's
/// streams are stored through the tool into a folder of their own, rendered again and stored again: the files are the
/// same bytes, the provenance keeps one row per name, and reading gives back what was stored.
#[test]
fn t4182_a_regenerated_reference_equals_the_stored_one() {
    if kt_gpu::testkit::no_gpu(kt_plugins_builtin::install) {
        return;
    }
    kt_plugins_builtin::install();
    let dir = tempfile::tempdir().unwrap();
    let store = |dir: &std::path::Path| {
        let (audio, video) = run_export_streams();
        kt_time::testing::store(dir, "t11_audio", &kt_time::testing::f32_bytes(&audio));
        kt_time::testing::store(dir, "t11_video", &video.concat());
    };
    store(dir.path());
    let first = ["t11_audio", "t11_video"].map(|n| std::fs::read(dir.path().join(format!("{n}.bin"))).unwrap());
    store(dir.path());
    for (n, was) in ["t11_audio", "t11_video"].iter().zip(&first) {
        let now = std::fs::read(dir.path().join(format!("{n}.bin"))).unwrap();
        assert!(&now == was, "{n}: regenerating with nothing changed gave other bytes");
        assert_eq!(kt_time::testing::reference(dir.path(), n, || now.clone()), now, "{n}: the read is the stored file");
    }
    let rows = std::fs::read_to_string(dir.path().join("PROVENANCE")).unwrap();
    assert_eq!(rows.lines().count(), 2, "one provenance row per name: {rows}");
}

#[test]
fn t11_preview_equals_export_frame() {
    if kt_gpu::testkit::no_gpu(kt_plugins_builtin::install) {
        return;
    }
    kt_plugins_builtin::install();
    // Frame No. 17 of the export stream == the preview composite of the same moment
    // at the same Quality (a single render path).
    let p = golden_project();
    let q = Quality::new(128, 72);
    let target = 17usize;
    let mut captured: Option<Vec<u8>> = None;
    let mut n = 0usize;
    kt_gpu::testkit::render(&p, all_sources(), q, |rgba| {
        if n == target {
            captured = Some(rgba.to_vec());
        }
        n += 1;
        Ok(())
    })
    .unwrap();
    let export_frame = captured.unwrap();

    // “preview”: an independent cache, direct decode of the layers, the same composite
    let video = VideoRenderer::new(&p);
    let cache = kt_cache::BurstCache::new(kt_cache::CacheConfig::default());
    let t = Tick(target as i64 * 3000);
    let mut srcs: std::collections::HashMap<MediaId, Box<dyn MediaSource>> =
        all_sources().into_iter().collect();
    for (media, src_pts, q) in video.layers_at(t, q) {
        let frame = srcs.get_mut(&media).unwrap().read_video_frame(src_pts, Some(q)).unwrap();
        cache.insert_video(
            kt_engine::source_id(media),
            Some(q),
            kt_engine::video::video_cache_idx(src_pts),
            frame.into(),
        );
    }
    let (preview_frame, complete) = kt_gpu::testkit::compose(&video, &cache, t, q);
    assert!(complete);
    assert_eq!(preview_frame, export_frame, "preview and export must match byte for byte");
}

/// Test 67 (item 2, round 7): preview == export with a VIDEO-FX chain — both a cold
/// compose (the chain is applied) and a warm one (the frame from the post-FX cache) are
/// byte for byte equal to the frame of the export stream. Post-FX memoization does not
/// break invariant No. 7.
#[test]
fn t67_preview_equals_export_with_fx_cold_and_warm() {
    if kt_gpu::testkit::no_gpu(kt_plugins_builtin::install) {
        return;
    }
    kt_plugins_builtin::install();
    let mut p = golden_project();
    // the chain from the user's complaint about the video clip
    for c in p.clips.edit_all().filter(|c| c.kind == ClipKind::Video) {
        c.fx = vec![
            kt_model::FxInstance::plugin_with("mirror", &[1.0, 0.0]).unwrap(),
            FxInstance::glow(1.0),
            FxInstance::vhs(2, 0.4),
        ];
    }
    p.validate().unwrap();
    let q = Quality::new(128, 72);
    let target = 17usize;
    let mut captured: Option<Vec<u8>> = None;
    let mut n = 0usize;
    kt_gpu::testkit::render(&p, all_sources(), q, |rgba| {
        if n == target {
            captured = Some(rgba.to_vec());
        }
        n += 1;
        Ok(())
    })
    .unwrap();
    let export_frame = captured.unwrap();

    let video = VideoRenderer::new(&p);
    let cache = kt_cache::BurstCache::new(kt_cache::CacheConfig::default());
    let t = Tick(target as i64 * 3000);
    let mut srcs: std::collections::HashMap<MediaId, Box<dyn MediaSource>> =
        all_sources().into_iter().collect();
    for (media, src_pts, q) in video.layers_at(t, q) {
        let frame = srcs.get_mut(&media).unwrap().read_video_frame(src_pts, Some(q)).unwrap();
        cache.insert_video(
            kt_engine::source_id(media),
            Some(q),
            kt_engine::video::video_cache_idx(src_pts),
            frame.into(),
        );
    }
    let (cold, complete) = kt_gpu::testkit::compose(&video, &cache, t, q);
    assert!(complete);
    assert_eq!(cold, export_frame, "cold FX composite == export");
    let (warm, _) = kt_gpu::testkit::compose(&video, &cache, t, q);
    assert_eq!(warm, export_frame, "warm (post-FX cache) == export");
}

// ---- R.52: generator in the render ------------------------------------------

type Sources = Vec<(MediaId, Box<dyn MediaSource>)>;

/// Project t479: a solid generator over a synthetic background.
fn generator_project() -> (Project, Sources) {
    let mut p = Project::new(ProjectSettings {
        fps: 30,
        width: 128,
        height: 72,
        sample_rate: 48000,
        pitch_engine: Default::default(),

        default_shape: Default::default(),

        conform: Default::default(),

        settings_explicit: false, precision: Default::default(),
    });
    p.media.push(MediaRef::new(MediaId(1), "synth:dc:0.25"));
    // R.59, stage 2: the media path holds the KIND, the values are on the event
    p.media.push(MediaRef::new(MediaId(2), "gen:solid"));
    let clip = |id: u64, lane: u32, start: i64, dur: i64, media: u64| ClipEvent {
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
    };
    // the background — the whole scene; the solid enters at 30_000 (frame No. 10) as the upper layer
    let mut g2 = clip(2, 0, 30_000, 60_000, 2);
    g2.r#gen = Some(kt_model::GeneratorKind::solid(255, 136, 0));
    p.clips = vec![clip(1, 1, 0, 90_000, 1), g2].into();
    p.normalize(); // tracks fitted to the content (R.62)
    p.validate().unwrap();
    // the generator's source is opened by export ITSELF (R.59, stage 2): its
    // address is derived from the event, and the caller has nowhere to get it
    let sources: Sources =
        vec![(MediaId(1), Box::new(SyntheticSource::new(Tick(90_000), AudioPattern::Silence)))];
    (p, sources)
}

/// Test 479 (R.52, sibling of t11): the generator in the render path. Export
/// is deterministic between runs; a frame in the generator's zone is exactly
/// the given colour; preview == export byte for byte (invariant 7).
/// GOLDEN_AUDIO/GOLDEN_VIDEO are NOT touched by this scene: they have their own
/// project without generators.
#[test]
fn t479_generator_preview_equals_export() {
    if kt_gpu::testkit::no_gpu(kt_plugins_builtin::install) {
        return;
    }
    kt_plugins_builtin::install();
    let q = Quality::new(128, 72);
    let target = 17usize; // a frame inside the solid's zone (t >= 30_000)
    let run = || {
        let (p, sources) = generator_project();
        let mut captured: Option<Vec<u8>> = None;
        let mut all = Vec::new();
        let mut n = 0usize;
        kt_gpu::testkit::render(&p, sources, q, |rgba| {
            if n == target {
                captured = Some(rgba.to_vec());
            }
            all.extend_from_slice(rgba);
            n += 1;
            Ok(())
        })
        .unwrap();
        (captured.unwrap(), fnv(&all))
    };
    let (frame_a, hash_a) = run();
    let (_, hash_b) = run();
    assert_eq!(hash_a, hash_b, "export with a generator must be deterministic");

    // the upper layer is solid: every pixel of the frame is exactly the given colour
    assert!(
        frame_a.chunks_exact(4).all(|px| px == [255, 136, 0, 255]),
        "a generator frame must be exactly the set colour"
    );

    // preview by the same path as t11: an independent cache + layers_at
    let (p, sources) = generator_project();
    let video = VideoRenderer::new(&p);
    let cache = kt_cache::BurstCache::new(kt_cache::CacheConfig::default());
    let t = Tick(target as i64 * 3000);
    let mut srcs: std::collections::HashMap<MediaId, Box<dyn MediaSource>> =
        sources.into_iter().collect();
    // preview raises the generator sources with the same list as export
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
    let (preview_frame, complete) = kt_gpu::testkit::compose(&video, &cache, t, q);
    assert!(complete, "a composite with a generator must be complete");
    assert_eq!(preview_frame, frame_a, "preview and export must match byte for byte");
}

/// Test 715 (R.62): the golden files do not move (t11/t67 above stay green without
/// regeneration — at matching proportions the leading node is identical), and a
/// vertical source in 16:9 gives a frame with MARGINS: a measurement of the fill's geometry
/// on the finished export frame, as in F-MED-004.
#[test]
fn t715_vertical_source_gets_fields_in_export() {
    if kt_gpu::testkit::no_gpu(kt_plugins_builtin::install) {
        return;
    }
    kt_plugins_builtin::install();
    let mut p = golden_project();
    // one video clip (id 5) on media 1; no audio and no second layer needed
    p.clips.retain(|c| c.id == ClipId(5));
    p.transitions.clear();
    p.morphers.clear();
    let q = Quality::new(128, 72);
    let src: Vec<(MediaId, Box<dyn MediaSource>)> = vec![(
        MediaId(1),
        Box::new(
            SyntheticSource::new(Tick(90_000 * 60), AudioPattern::Silence).with_video_size(36, 64),
        ),
    )];
    let mut captured: Option<Vec<u8>> = None;
    let mut n = 0usize;
    kt_gpu::testkit::render(&p, src, q, |rgba| {
        if n == 3 {
            captured = Some(rgba.to_vec());
        }
        n += 1;
        Ok(())
    })
    .unwrap();
    let f = captured.expect("frame 3");
    let px =
        |x: u32, y: u32| &f[((y * q.width + x) * 4) as usize..((y * q.width + x) * 4 + 3) as usize];
    let dark = |x: u32, y: u32| px(x, y).iter().all(|&v| v < 8);
    // margins left and right — background, the middle — the source's fill
    assert!(dark(0, 36) && dark(127, 36), "fields are background");
    assert!(!dark(64, 36), "centre is the source");
    let lit = (0..q.width).filter(|&x| !dark(x, 36)).count();
    // the “fit” frame of the vertical 36×64 in 128×72: 72·36/64 = 40.5 px
    assert!((39..=42).contains(&lit), "fitted width ≈ 40.5 px, got {lit}");
}

/// Test 728b (R.62): export at a resolution ≠ the project's conforms by the SAME
/// proportions. A vertical source in a 1920×1080 project: an export frame
/// 1280×720 is similar to the 1920×1080 frame — the fill's width fraction and its centre
/// coincide within the resampling tolerance; the rule and the node are not recomputed.
#[test]
fn t728b_export_in_another_resolution_is_similar_to_preview() {
    if kt_gpu::testkit::no_gpu(kt_plugins_builtin::install) {
        return;
    }
    kt_plugins_builtin::install();
    let mut p = golden_project();
    p.clips.retain(|c| c.id == ClipId(5));
    p.clips[0].duration = Tick(3000 * 6);
    p.transitions.clear();
    p.morphers.clear();
    p.settings.width = 1920;
    p.settings.height = 1080;
    let src = || -> Vec<(MediaId, Box<dyn MediaSource>)> {
        vec![(
            MediaId(1),
            Box::new(
                SyntheticSource::new(Tick(90_000 * 60), AudioPattern::Silence)
                    .with_video_size(36, 64),
            ),
        )]
    };
    let profile = |q: Quality| -> (f64, f64) {
        let mut captured: Option<Vec<u8>> = None;
        let mut n = 0usize;
        kt_gpu::testkit::render(&p, src(), q, |rgba| {
            if n == 3 {
                captured = Some(rgba.to_vec());
            }
            n += 1;
            Ok(())
        })
        .unwrap();
        let f = captured.expect("frame 3");
        let y = q.height / 2;
        let lit: Vec<u32> = (0..q.width)
            .filter(|&x| {
                let i = ((y * q.width + x) * 4) as usize;
                f[i..i + 3].iter().any(|&v| v >= 8)
            })
            .collect();
        assert!(!lit.is_empty(), "{}×{}: empty frame", q.width, q.height);
        let w = q.width as f64;
        (lit.len() as f64 / w, (lit[0] + lit[lit.len() - 1]) as f64 / 2.0 / w)
    };
    let (frac_a, mid_a) = profile(Quality::new(1920, 1080));
    let (frac_b, mid_b) = profile(Quality::new(1280, 720));
    // “fit” 36×64 in 16:9: fill width = 36/64 · 9/16 = 0.3164 of the canvas
    let want = 36.0 / 64.0 * 9.0 / 16.0;
    assert!((frac_a - want).abs() < 2.0 / 1080.0, "1080p: share {frac_a} ≠ {want}");
    assert!((frac_b - want).abs() < 2.0 / 720.0, "720p: share {frac_b} ≠ {want}");
    assert!((frac_a - frac_b).abs() < 2.0 / 720.0, "shares diverged: {frac_a} / {frac_b}");
    assert!((mid_a - 0.5).abs() < 1.0 / 720.0 && (mid_b - 0.5).abs() < 1.0 / 720.0);
}
