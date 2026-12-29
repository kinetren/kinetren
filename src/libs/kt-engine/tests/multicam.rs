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
        settings_explicit: false, precision: Default::default(),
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
        role: None,
        holds: Vec::new(),
        trackers: Vec::new(),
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
    let q = Quality::new(64, 36);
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

// ---- 2.2/2.3: the hidden angles cost nothing; the sound does not hear a cut --

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

/// A source that counts its decodes per media.
struct Counting {
    inner: Box<dyn MediaSource>,
    reads: Arc<AtomicUsize>,
}
impl MediaSource for Counting {
    fn info(&self) -> &kt_media::MediaInfo {
        self.inner.info()
    }
    fn read_audio_burst(&mut self, idx: i64) -> Result<kt_media::AudioBurst, kt_media::MediaError> {
        self.reads.fetch_add(1, Ordering::Relaxed);
        self.inner.read_audio_burst(idx)
    }
    fn read_video_frame(
        &mut self,
        pts: Tick,
        quality: Option<Quality>,
    ) -> Result<kt_media::VideoFrame, kt_media::MediaError> {
        self.reads.fetch_add(1, Ordering::Relaxed);
        self.inner.read_video_frame(pts, quality)
    }
    fn keyframe_before(&self, pts: Tick) -> Option<Tick> {
        self.inner.keyframe_before(pts)
    }
}

/// A composition of `n` angles (media 1..=n, each video+audio), one linked
/// pair over the union: the picture carries `angle`, the sound is FIXED on
/// angle 0's audio row — whose chain carries the memory kinds (the eq, the
/// compressor, the delay: an envelope and a buffer stand in for the delta's
/// equaliser and reverb, whose kinds this build does not carry; what the
/// byte-equality exercises is the STREAM STATE, not these kinds' algorithms).
fn mc_scene(n: usize, angle: u32, with_chain: bool) -> Project {
    kt_plugins_builtin::install();
    let mut p = Project::new(settings());
    for m in 1..=n as u64 {
        p.media.push(MediaRef::new(MediaId(m), format!("synth:{m}")));
    }
    let mut s = Sequence::new(MediaId(100), "Shot");
    for i in 0..n as u64 {
        let v = clip(10 + i, ClipKind::Video, i as u32, i + 1);
        let mut a = clip(30 + i, ClipKind::Audio, i as u32, i + 1);
        if i == 0 && with_chain {
            a.fx = vec![
                FxInstance::plugin("eq").expect("eq is in the registry"),
                FxInstance::plugin("compressor").expect("compressor is in the registry"),
                FxInstance::plugin("delay").expect("delay is in the registry"),
            ];
        }
        s.clips.push(v);
        s.clips.push(a);
    }
    s.ensure_tracks(LaneKind::Video, n as u32);
    s.ensure_tracks(LaneKind::Audio, n as u32);
    p.sequences.push(s);
    p.assign_track_ids();
    let sq = p.sequence_mut(MediaId(100)).unwrap();
    let angles: Vec<Angle> = (0..n as u32)
        .map(|i| Angle {
            video: sq.track_at(LaneKind::Video, i).unwrap().id,
            audio: Some(sq.track_at(LaneKind::Audio, i).unwrap().id),
            name: format!("Cam {i}"),
        })
        .collect();
    sq.multicam = Some(Multicam { angles });

    let mut pic = clip(100, ClipKind::Video, 0, 100);
    pic.overrides = vec![Override::value(PUB_ANGLE, picture_value(angle))];
    pic.link_group = Some(GroupId(1));
    p.clips.push(pic);
    let mut snd = clip(101, ClipKind::Audio, 0, 100);
    snd.overrides = vec![Override::value(PUB_SOUND, sound_value(SoundSel::Fixed(0)))];
    snd.link_group = Some(GroupId(1));
    p.clips.push(snd);
    p
}

/// t5118 — the hidden angles cost nothing: a 4-angle composition with angle 2
/// (the third) active composes and sounds with decodes ONLY of the active
/// angle's media and the chosen audio's (angle 0's); the other angles' media
/// is never read.
#[test]
fn t5118_only_the_active_angle_is_decoded() {
    if kt_gpu::testkit::no_gpu(kt_plugins_builtin::install) {
        return;
    }
    let p = mc_scene(4, 2, false);
    p.validate().expect("the scene validates");
    let counters: Vec<Arc<AtomicUsize>> =
        (0..4).map(|_| Arc::new(AtomicUsize::new(0))).collect();
    let patterns = [
        AudioPattern::Sine { hz: 440.0 },
        AudioPattern::Ramp,
        AudioPattern::Sine { hz: 220.0 },
        AudioPattern::Silence,
    ];
    let mut f = DirectFetcher::new(None);
    for (i, c) in counters.iter().enumerate() {
        let src = SyntheticSource::new(Tick(90_000 * 60), patterns[i]);
        f.add_source(
            MediaId(i as u64 + 1),
            Box::new(Counting { inner: Box::new(src), reads: Arc::clone(c) }),
        );
    }

    let q = Quality::new(64, 36);
    let video = VideoRenderer::new(&p);
    let cache = kt_cache::BurstCache::new(kt_cache::CacheConfig::default());
    let mut srcs: std::collections::HashMap<MediaId, Box<dyn MediaSource>> = (0..4)
        .map(|i| {
            (
                MediaId(i as u64 + 1),
                Box::new(Counting {
                    inner: Box::new(SyntheticSource::new(Tick(90_000 * 60), patterns[i])),
                    reads: Arc::clone(&counters[i]),
                }) as Box<dyn MediaSource>,
            )
        })
        .collect();
    // six moments across the range: the piece shows the active angle's media,
    // the compose reads go through the SAME counted sources
    for fr in [0, PART.0 / 5, PART.0 * 2 / 5, PART.0 * 3 / 5, PART.0 * 4 / 5, PART.0 - 1] {
        let t = Tick(fr);
        for (media, src_pts, qq) in video.layers_at(t, q) {
            let frame =
                srcs.get_mut(&media).unwrap().read_video_frame(src_pts, Some(qq)).unwrap();
            cache.insert_video(
                kt_engine::source_id(media),
                Some(qq),
                kt_engine::video::video_cache_idx(src_pts),
                frame.into(),
            );
        }
        kt_gpu::testkit::compose(&video, &cache, t, q);
    }
    let audio = AudioRenderer::new(&p);
    let mut out = vec![0.0f32; (PART.to_audio_frames() as usize) * kt_time::AUDIO_CHANNELS];
    let _ = audio.render_frames(&mut f, 0, &mut out);

    let read = |i: usize| counters[i].load(Ordering::Relaxed);
    assert!(read(2) > 0, "the active angle's media is decoded");
    assert!(read(0) > 0, "the chosen audio's media is decoded");
    assert_eq!(read(1), 0, "a hidden angle's media is never read");
    assert_eq!(read(3), 0, "a hidden angle's media is never read");
}


/// t5119 — the sound does not hear a cut: with the FIXED sound and the
/// ringing chain (an eq, a compressor and a delay — an envelope and a buffer
/// with memory) on the angle's audio event INSIDE the composition, the cut
/// instance's audio is byte-equal to the uncut instance's, played through
/// AND after a seek (the nest stream is one per (reel, instance revision)
/// and its bursts are pure functions of the index — the block-boundary
/// discipline).
#[test]
fn t5119_the_sound_does_not_hear_a_cut() {
    let cut = mc_scene(2, 0, true);
    let uncut = mc_scene(2, 0, true);
    cut.validate().expect("the scene validates");
    let mut m = TimelineModel::new(cut);
    let mid = Tick(PART.0 / 2 / FRAME * FRAME);
    let cmds = {
        let nc = ops::NestIds {
            media: &mut 900u64,
            clip: &mut 400u64,
            group: &mut 80u64,
            transition: &mut 5u64,
            morph: &mut 5u64,
            camera: &mut 5u64,
        };
        ops::cut_switch(m.project(), ClipId(100), mid, 1, nc)
    }
    .expect("the cut plans");
    assert!(!cmds.is_empty(), "the cut lands (the pieces' chain is the angle's, not the pair's)");
    m.apply_batch(cmds).expect("the cut applies");
    let cut = m.project();

    let full = PART.to_audio_frames() as usize;
    let mid_frames = mid.to_audio_frames() as usize;
    let through_cut = render_audio_of(cut, 0, full);
    let through_uncut = render_audio_of(&uncut, 0, full);
    assert!(
        through_cut.iter().any(|x| x.abs() > 1e-6),
        "the fixture is silent"
    );
    assert_eq!(
        through_cut.len(),
        through_uncut.len(),
        "the same range is rendered"
    );
    assert_eq!(
        through_cut,
        through_uncut,
        "the audio of the CUT instance is byte-equal to the uncut one, played through"
    );

    // after a seek: the render from the middle of the range — the same bytes
    // as the through render's tail, and the cut instance equals the uncut one
    let tail_len = full - mid_frames;
    let seek_cut = render_audio_of(cut, mid_frames, tail_len);
    let seek_uncut = render_audio_of(&uncut, mid_frames, tail_len);
    assert_eq!(
        seek_cut,
        seek_uncut,
        "the audio after a seek is byte-equal too"
    );
    assert_eq!(
        seek_cut.as_slice(),
        &through_cut[mid_frames * kt_time::AUDIO_CHANNELS..],
        "a seeked render is the through render's own tail (the bursts are pure per index)"
    );
}

/// `from` is the ABSOLUTE audio frame the render starts at (a seek); `len`
/// the number of FRAMES to fill.
fn render_audio_of(p: &Project, from: usize, frames: usize) -> Vec<f32> {
    let r = AudioRenderer::new(p);
    let mut out = vec![0.0f32; frames * kt_time::AUDIO_CHANNELS];
    let _ = r.render_frames(&mut direct(), from as i64, &mut out);
    out
}
