//! picture-check D2 (the owner's T15, `v26.10` line 57: is there no such assessment for the video): the export pass
//! measures the picture beside the loudness, from the frames it already has, and the same project gives the same
//! report on every run.
//! - t3908: black, frozen footage, levels and flashing found at their times; a still (a generator) and a speed-0 hold
//!   are intended and not reported;
//! - t4406: a check that is off is not computed or listed.

use kt_engine::export::{ExportConverter, ExportSink, render_pipelined_checked};
use kt_engine::picture::{PictureChecks, PictureFinding, PictureReport};
use kt_media::{AudioBurst, MediaError, MediaInfo, MediaSource, Quality, VideoFrame};
use kt_model::*;
use kt_time::Tick;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

const Q: Quality = Quality::new(128, 72);
const SEC: i64 = 90_000;
const FPS: u64 = 30;

/// A file of footage with a grid of its own: `still` paints one grey whatever the moment (frozen footage),
/// otherwise each source frame its own grey.
struct Footage {
    info: MediaInfo,
    still: bool,
}

impl Footage {
    fn new(still: bool) -> Footage {
        Footage {
            info: MediaInfo { duration: Tick(60 * SEC), has_video: true, has_audio: false, fps: Some((30, 1)), width: 128, height: 72, sar: (1, 1), still: false, start_tc: None },
            still,
        }
    }
}

impl MediaSource for Footage {
    fn info(&self) -> &MediaInfo {
        &self.info
    }
    fn read_audio_burst(&mut self, idx: i64) -> Result<AudioBurst, MediaError> {
        Ok(AudioBurst::silence(idx))
    }
    fn read_video_frame(&mut self, pts: Tick, quality: Option<Quality>) -> Result<VideoFrame, MediaError> {
        let q = quality.unwrap_or(Q);
        let k = pts.0.div_euclid(3_000);
        let v = if self.still { 128 } else { 60 + (k * 7).rem_euclid(100) as u8 };
        let mut rgba = vec![0u8; (q.width * q.height * 4) as usize];
        for c in rgba.chunks_exact_mut(4) {
            c.copy_from_slice(&[v, v, v, 255]);
        }
        Ok(VideoFrame::rgba8(Tick(k * 3_000), q.width, q.height, rgba.into_boxed_slice(), false))
    }
    fn keyframe_before(&self, pts: Tick) -> Option<Tick> {
        Some(Tick(pts.0.max(0)))
    }
}

struct Sink;
struct Conv;

impl ExportConverter for Conv {
    type Frame = ();
    fn convert(&mut self, _: &[u8], _: &mut ()) -> std::io::Result<()> {
        Ok(())
    }
}

impl ExportSink for Sink {
    type Frame = ();
    type Converter = Conv;
    fn converter(&self) -> std::io::Result<Conv> {
        Ok(Conv)
    }
    fn alloc_frame(&self) -> std::io::Result<()> {
        Ok(())
    }
    fn write_video(&mut self, _: &()) -> std::io::Result<()> {
        Ok(())
    }
    fn write_audio(&mut self, _: &[f32]) -> std::io::Result<()> {
        Ok(())
    }
}

fn event(id: u64, media: u64, start: i64, dur: i64) -> ClipEvent {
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
        id: ClipId(id),
        link_group: None,
        kind: ClipKind::Video,
        lane: 0,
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

fn solid(id: u64, start: i64, dur: i64, v: u8) -> ClipEvent {
    let mut c = event(id, 9, start, dur);
    c.r#gen = Some(GeneratorKind::solid(v, v, v));
    c
}

/// 0–1 s nothing (black); 1–3 s frozen footage; 3–6 s a still grey (a generator); 6–8 s moving footage held at
/// speed 0; 8–9 s super-white; 9–10 s a strobe of black and white solids three frames each (5 Hz).
fn scene() -> Project {
    kt_plugins_builtin::install();
    let mut p = Project::new(ProjectSettings {
        fps: FPS as u32,
        width: 128,
        height: 72,
        sample_rate: 48000,
        pitch_engine: Default::default(),
        default_shape: Default::default(),
        conform: Default::default(),
        settings_explicit: false, precision: Default::default(),
    });
    p.media.push(MediaRef::new(MediaId(1), "media/frozen.mp4"));
    p.media.push(MediaRef::new(MediaId(2), "media/moving.mp4"));
    p.media.push(MediaRef::new(MediaId(9), "gen:solid"));
    let mut clips = vec![event(1, 1, SEC, 2 * SEC), solid(2, 3 * SEC, 3 * SEC, 128)];
    let mut hold = event(3, 2, 6 * SEC, 2 * SEC);
    let mut slow = FxInstance::builtin("slowed_reverb");
    slow.set_param("rate", 0.0);
    hold.fx = vec![slow];
    hold.fx_bypass = vec![false];
    hold.fx_auto = vec![vec![]];
    clips.push(hold);
    clips.push(solid(4, 8 * SEC, SEC, 250));
    for k in 0..10 {
        clips.push(solid(10 + k, 9 * SEC + k as i64 * 9_000, 9_000, if k % 2 == 0 { 0 } else { 255 }));
    }
    p.clips = clips.into();
    p.normalize();
    p.validate().expect("the scene is legal");
    p
}

fn export(p: &Project, checks: PictureChecks) -> PictureReport {
    let sources = || -> Vec<(MediaId, Box<dyn MediaSource>)> {
        vec![(MediaId(1), Box::new(Footage::new(true))), (MediaId(2), Box::new(Footage::new(false)))]
    };
    let never = Arc::new(AtomicBool::new(false));
    let st = render_pipelined_checked(
        p,
        sources(),
        sources(),
        Q,
        Some((Tick(0), Tick(10 * SEC))),
        &kt_gpu::testkit::backends(),
        &never,
        None,
        kt_engine::export::EXPORT_VIDEO_CACHE_BYTES,
        checks,
        &mut Sink,
    )
    .expect("the export runs");
    st.picture
}

fn spans(r: &PictureReport) -> Vec<(PictureFinding, u64, u64)> {
    r.spans.iter().map(|s| (s.what, s.from, s.to)).collect()
}

/// t3908: each mistake at its time; the intended holds are not reported; two runs give one report.
#[test]
fn t3908_the_export_reports_the_picture_beside_the_loudness() {
    if kt_gpu::testkit::no_gpu(kt_plugins_builtin::install) {
        return;
    }
    let p = scene();
    let a = export(&p, PictureChecks::default());
    assert!(a.measured, "the frames were on the host, the picture is measured");
    let got = spans(&a);
    assert!(got.contains(&(PictureFinding::Black, 0, 30)), "the black second is not reported: {got:?}");
    assert!(got.contains(&(PictureFinding::Frozen, 30, 90)), "the frozen footage is not reported: {got:?}");
    // the super-white second, joined by the strobe's white solids
    assert!(got.iter().any(|s| s.0 == PictureFinding::Levels && s.1 == 240 && s.2 >= 270), "the super-white second is not reported: {got:?}");
    assert!(got.iter().all(|s| s.0 != PictureFinding::Levels || s.1 >= 240), "a legal picture was reported out of range: {got:?}");
    let flash = got.iter().find(|s| s.0 == PictureFinding::Flashing).expect("the strobe is not reported");
    assert!(flash.1 >= 270 && flash.2 <= 300, "the flashing is outside the strobe: {flash:?}");
    // the still and the speed-0 hold are intended
    assert!(
        got.iter().all(|s| s.0 != PictureFinding::Frozen || s.2 <= 90),
        "an intended hold (the still at 90–180, speed 0 at 180–240) was reported as frozen: {got:?}"
    );
    assert!(got.iter().all(|s| s.0 != PictureFinding::Black || s.2 <= 30), "the strobe's black solids made a black span: {got:?}");
    let b = export(&p, PictureChecks::default());
    assert_eq!(a, b, "two runs of one project gave two reports");
}

/// t4406: flashing and levels off — neither is computed or listed; the others are as with every check on.
#[test]
fn t4406_a_check_that_is_off_is_not_computed() {
    if kt_gpu::testkit::no_gpu(kt_plugins_builtin::install) {
        return;
    }
    let p = scene();
    let some = export(&p, PictureChecks { flashing: false, levels: false, ..Default::default() });
    let got = spans(&some);
    assert!(got.iter().all(|s| !matches!(s.0, PictureFinding::Flashing | PictureFinding::Levels)), "an off check reported: {got:?}");
    let all = export(&p, PictureChecks::default());
    let rest: Vec<_> = spans(&all).into_iter().filter(|s| !matches!(s.0, PictureFinding::Flashing | PictureFinding::Levels)).collect();
    assert_eq!(got, rest, "turning two checks off changed the others");
    let none = export(&p, PictureChecks { black: false, frozen: false, levels: false, flashing: false });
    assert!(!none.measured && none.spans.is_empty(), "with every check off nothing is reduced: {none:?}");
}
