//! t5114 (multicam-convenience, task 1.5): expand keeps what plays — a piece
//! with angle 2 and a GRADED ANGLE TRACK (the grade is the angle row's own
//! chain, the per-angle grading his A18 answer named) expands to angle 2's
//! events with the grade and the chosen sound; the picture and the sound of
//! the range are equal before and after.

use kt_engine::{AudioRenderer, DirectFetcher, VideoRenderer};
use kt_media::synthetic::{AudioPattern, SyntheticSource};
use kt_media::{MediaSource, Quality};
use kt_model::*;
use kt_time::Tick;

const FPS: u32 = 30;
const FRAME: i64 = 90_000 / FPS as i64;
const PART: Tick = Tick(FRAME * 30);

fn settings() -> ProjectSettings {
    ProjectSettings {
        fps: FPS,
        width: 64,
        height: 36,
        sample_rate: 48000,
        pitch_engine: Default::default(),
        default_shape: Default::default(),
        conform: Default::default(),
        settings_explicit: false,
    }
}

/// Three cameras with DISTINCT picture and sound.
fn sources() -> Vec<(MediaId, Box<dyn MediaSource>)> {
    vec![
        (
            MediaId(1),
            Box::new(SyntheticSource::new(Tick(90_000 * 60), AudioPattern::Sine { hz: 440.0 })),
        ),
        (MediaId(2), Box::new(SyntheticSource::new(Tick(90_000 * 60), AudioPattern::Ramp))),
        (
            MediaId(3),
            Box::new(SyntheticSource::new(Tick(90_000 * 60), AudioPattern::Sine { hz: 220.0 })),
        ),
    ]
}

fn direct() -> DirectFetcher {
    let mut f = DirectFetcher::new(None);
    for (id, s) in sources() {
        f.add_source(id, s);
    }
    f
}

fn clip(id: u64, kind: ClipKind, lane: u32, media: u64) -> ClipEvent {
    ClipEvent {
        holds: Vec::new(),
        id: ClipId(id),
        link_group: None,
        kind,
        lane,
        start: Tick::ZERO,
        duration: PART,
        source_in: Tick::ZERO,
        media: MediaId(media),
        gain_db: 0.0,
        reversed: false,
        fx: Vec::new(),
        fx_bypass: Vec::new(),
        fx_auto: Vec::new(),
        opacity: 1.0,
        fx_off: false,
        r#gen: None,
        gen_auto: Vec::new(),
        gen_source: None,
        overrides: Vec::new(),
        geometry: Default::default(),
        geometry_pos: 0,
        geometry_auto: Vec::new(),
        masks: Default::default(),
        fx_in: Vec::new(),
    }
}

/// A multicam of three angles; the SECOND camera's row carries the grade (a
/// blur on its video track's chain). One linked pair of instances shows angle
/// 1 (the second camera) with the sound FOLLOWING it.
fn scene() -> Project {
    kt_plugins_builtin::install();
    let mut p = Project::new(settings());
    for m in 1..=3 {
        p.media.push(MediaRef::new(MediaId(m), format!("synth:{m}")));
    }
    let mut s = Sequence::new(MediaId(100), "Shot");
    for i in 0..3u64 {
        s.clips.push(clip(10 + i, ClipKind::Video, i as u32, i + 1));
        s.clips.push(clip(20 + i, ClipKind::Audio, i as u32, i + 1));
    }
    s.ensure_tracks(LaneKind::Video, 3);
    s.ensure_tracks(LaneKind::Audio, 3);
    p.sequences.push(s);
    p.assign_track_ids();
    let sq = p.sequence_mut(MediaId(100)).unwrap();
    let v: Vec<TrackId> =
        (0..3).map(|i| sq.track_at(LaneKind::Video, i).unwrap().id).collect();
    let a: Vec<TrackId> =
        (0..3).map(|i| sq.track_at(LaneKind::Audio, i).unwrap().id).collect();
    // the grade on the ANGLE'S TRACK: the second camera's video row
    let grade = FxInstance::plugin_with("blur", &[4.0, 0.0]).expect("blur is in the registry");
    let row = sq
        .tracks
        .iter_mut()
        .find(|t| t.kind == LaneKind::Video && t.id == v[1])
        .unwrap();
    row.fx = vec![grade];
    sq.multicam = Some(Multicam {
        angles: vec![
            Angle { video: v[0], audio: Some(a[0]), name: "Cam A".into() },
            Angle { video: v[1], audio: Some(a[1]), name: "Cam B".into() },
            Angle { video: v[2], audio: Some(a[2]), name: "Cam C".into() },
        ],
    });

    let mut pic = clip(100, ClipKind::Video, 0, 100);
    pic.overrides = vec![Override::value(PUB_ANGLE, picture_value(1))];
    pic.link_group = Some(GroupId(1));
    p.clips.push(pic);
    let mut snd = clip(101, ClipKind::Audio, 0, 100);
    snd.overrides = vec![Override::value(PUB_SOUND, sound_value(SoundSel::Follow(1)))];
    snd.link_group = Some(GroupId(1));
    p.clips.push(snd);
    p
}

fn render_audio(p: &Project, frames: usize) -> Vec<f32> {
    let r = AudioRenderer::new(p);
    let mut out = vec![0.0f32; frames * kt_time::AUDIO_CHANNELS];
    let _ = r.render_frames(&mut direct(), 0, &mut out);
    out
}

fn render_video(p: &Project, t: Tick, q: Quality) -> (Vec<u8>, bool) {
    let video = VideoRenderer::new(p);
    let cache = kt_cache::BurstCache::new(kt_cache::CacheConfig::default());
    let mut srcs: std::collections::HashMap<MediaId, Box<dyn MediaSource>> =
        sources().into_iter().collect();
    for (media, src_pts, q) in video.layers_at(t, q) {
        let frame =
            srcs.get_mut(&media).unwrap().read_video_frame(src_pts, Some(q)).unwrap();
        cache.insert_video(
            kt_engine::source_id(media),
            Some(q),
            kt_engine::video::video_cache_idx(src_pts),
            frame.into(),
        );
    }
    kt_gpu::testkit::compose(&video, &cache, t, q)
}

/// t5114 — expand keeps what plays.
#[test]
fn t5114_expand_keeps_what_plays() {
    if kt_gpu::testkit::no_gpu(kt_plugins_builtin::install) {
        return;
    }
    let p = scene();
    p.validate().expect("the scene validates");
    let q = Quality { width: 64, height: 36 };
    // the middle of the piece: the graded angle 2 on screen, its sound on
    let before_v = render_video(&p, Tick(FRAME * 15), q);
    let before_a = render_audio(&p, PART.to_audio_frames() as usize);
    assert!(before_v.1, "the before composite is complete");
    assert!(before_v.0.iter().any(|&x| x != 0), "the fixture is black");
    assert!(before_a.iter().any(|x| x.abs() > 1e-6), "the fixture is silent");

    
    let (cmds, report) = {
        let nc = ops::NestIds {
            media: &mut 900u64,
            clip: &mut 400u64,
            group: &mut 80u64,
            transition: &mut 5u64,
            morph: &mut 5u64,
            camera: &mut 5u64,
        };
        ops::expand_instance(&p, ClipId(100), nc)
    };
    assert!(
        report.overrides_baked >= 2,
        "the angle and the sound bake in: {:?}",
        report
    );
    let mut m = TimelineModel::new(p);
    m.apply_batch(cmds).expect("the expansion applies");
    let after = m.project();

    let after_v = render_video(after, Tick(FRAME * 15), q);
    let after_a = render_audio(after, PART.to_audio_frames() as usize);
    assert_eq!(before_v.0, after_v.0, "the picture of the range is equal");
    assert_eq!(before_a, after_a, "the sound of the range is equal");

    // the pieces are angle 2's events (the second camera's media), with the
    // chosen sound following the picture
    let vids: Vec<&ClipEvent> =
        after.clips.iter().filter(|c| c.kind == ClipKind::Video).collect();
    assert!(!vids.is_empty(), "the expansion left picture pieces");
    assert!(
        vids.iter().all(|c| c.media == MediaId(2)),
        "the expanded picture is angle 2's media: {:?}",
        vids.iter().map(|c| c.media).collect::<Vec<_>>()
    );
}
