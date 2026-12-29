//! Test 25 (item 5): encoder choice and mp4 roundtrip.
//! Requires the system FFmpeg (the kt-ffmpeg muxer) — like conformance test 10.

mod fake_va;

use fake_va::{fake_va, in_fake_driver, log_number, surface_child};
use kt_engine::export::ExportOptions;
use kt_media::synthetic::{AudioPattern, SyntheticSource};
use kt_media::{MediaSource, Quality};
use kt_model::*;
use kt_time::Tick;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

fn tiny_project() -> Project {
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
    p.media.push(MediaRef::new(MediaId(1), "synth:1"));
    for (id, kind, lane) in [(1u64, ClipKind::Video, 0u32), (2, ClipKind::Audio, 0)] {
        p.clips.push(ClipEvent {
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
            link_group: Some(GroupId(1)),
            kind,
            lane,
            start: Tick(0),
            duration: Tick(90_000), // 1 c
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
        });
    }
    p.validate().unwrap();
    p
}

fn sources() -> Vec<(MediaId, Box<dyn MediaSource>)> {
    vec![(
        MediaId(1),
        Box::new(SyntheticSource::new(Tick(90_000 * 10), AudioPattern::Sine { hz: 440.0 }))
            as Box<dyn MediaSource>,
    )]
}

#[test]
fn t25_force_libx264_and_roundtrip_via_own_source() {
    if kt_gpu::testkit::no_gpu(kt_plugins_builtin::install) {
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let out = dir.path().join("t25.mp4").to_string_lossy().to_string();
    let opts = ExportOptions {
        force_encoder: Some("libx264".into()),
        quality: 28,
        video_bitrate: None,
        audio_bitrate: 128_000,
        resolution: None,
        placeholders: Vec::new(),
        ..Default::default()
    };
    let stats = kt_gpu::testkit::export_with(
        &tiny_project(),
        sources(),
        sources(),
        &out,
        None,
        &opts,
        &Arc::new(AtomicBool::new(false)),
        &Arc::new(AtomicBool::new(false)),
        |_| {},
    )
    .expect("export with force libx264");
    assert_eq!(stats.encoder, "libx264", "the force encoder must be selected");
    assert_eq!(stats.video_frames, 30);

    // roundtrip with OUR OWN decoder: duration and streams converge
    let mut src = kt_media::ffmpeg::FfmpegSource::open(&out).expect("opening the result");
    let info = src.info().clone();
    assert!(info.has_video && info.has_audio);
    let dur_s = info.duration.0 as f64 / 90_000.0;
    assert!((dur_s - 1.0).abs() < 0.15, "duration ~1 s, got {dur_s:.3}");
    let f = src
        .read_video_frame(Tick(0), Some(Quality::new(320, 180)))
        .expect("frame 0 is read");
    assert_eq!((f.width, f.height), (320, 180));
    let b = src.read_audio_burst(0).expect("audio is read");
    let energy: f32 = b.data.iter().map(|s| s * s).sum();
    assert!(energy > 1e-3, "audio is not silence");
}

#[test]
fn t25_force_unknown_encoder_is_explicit_error() {
    if kt_gpu::testkit::no_gpu(kt_plugins_builtin::install) {
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let out = dir.path().join("bad.mp4").to_string_lossy().to_string();
    let opts =
        ExportOptions { force_encoder: Some("no_such_encoder".into()), ..Default::default() };
    let err = kt_gpu::testkit::export_with(
        &tiny_project(),
        sources(),
        sources(),
        &out,
        None,
        &opts,
        &Arc::new(AtomicBool::new(false)),
        &Arc::new(AtomicBool::new(false)),
        |_| {},
    );
    assert!(err.is_err(), "an unknown force encoder = an explicit error, not a fallback");
}

#[test]
fn t25_auto_encoder_selects_something() {
    if kt_gpu::testkit::no_gpu(kt_plugins_builtin::install) {
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let out = dir.path().join("auto.mp4").to_string_lossy().to_string();
    let stats = kt_gpu::testkit::export_with(
        &tiny_project(),
        sources(),
        sources(),
        &out,
        None,
        &ExportOptions::default(),
        &Arc::new(AtomicBool::new(false)),
        &Arc::new(AtomicBool::new(false)),
        |_| {},
    )
    .expect("export with auto selection");
    assert!(!stats.encoder.is_empty(), "the name of the selected encoder must be visible (UI)");
}

/// Test 33 (item 9): the file REALLY contains all frames — dropping any (EAGAIN
/// without a retry in the muxer) is a failure. Count frames with our own decoder.
#[test]
fn t33_exported_file_contains_every_frame() {
    if kt_gpu::testkit::no_gpu(kt_plugins_builtin::install) {
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let out = dir.path().join("t33.mp4").to_string_lossy().to_string();
    // 2 seconds = 60 frames at 30 fps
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
    p.media.push(MediaRef::new(MediaId(1), "synth:1"));
    for (id, kind, lane) in [(1u64, ClipKind::Video, 0u32), (2, ClipKind::Audio, 0)] {
        p.clips.push(ClipEvent {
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
            link_group: Some(GroupId(1)),
            kind,
            lane,
            start: Tick(0),
            duration: Tick(180_000),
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
        });
    }
    p.validate().unwrap();
    let stats = kt_gpu::testkit::export_with(
        &p,
        sources(),
        sources(),
        &out,
        None,
        &ExportOptions { force_encoder: Some("libx264".into()), ..Default::default() },
        &Arc::new(AtomicBool::new(false)),
        &Arc::new(AtomicBool::new(false)),
        |_| {},
    )
    .expect("export");
    assert_eq!(stats.video_frames, 60, "the engine delivered 60 frames");

    // count frames IN THE FILE: the span over all keys + frames_decoded
    let mut src = kt_media::ffmpeg::FfmpegSource::open(&out).unwrap();
    let step = 90_000 / 30;
    let keys: Vec<Tick> = (0..60).map(|i| Tick(i * step)).collect();
    let mut emitted = 0usize;
    src.read_video_span(&keys, Some(Quality::new(320, 180)), &mut |_, _| emitted += 1)
        .expect("reading all keys");
    assert_eq!(emitted, 60, "every grid key is covered by a frame");
    let (_reopens, decoded) = src.decode_debug_stats();
    assert!(
        decoded >= 60,
        "the file must contain all 60 frames (decoded {decoded}) — a drop in the muxer"
    );
}

/// A two-second (60 frames at 30 fps) version of the tiny project.
fn two_seconds() -> Project {
    let mut p = tiny_project();
    for c in p.clips.edit_all() {
        c.duration = Tick(2 * 90_000);
    }
    p.validate().unwrap();
    p
}

/// One export through the event API: every event, the stats, the size of the finished file.
fn run_events(
    out: &str,
    encoder: Option<&str>,
) -> (Vec<kt_engine::export::ExportEvent>, kt_engine::export::ExportStats, u64) {
    let seen = Arc::new(std::sync::Mutex::new(Vec::new()));
    let opts = ExportOptions { force_encoder: encoder.map(str::to_string), ..Default::default() };
    let stats = {
        let seen = seen.clone();
        kt_engine::export_mp4_with_backends(
            &two_seconds(),
            sources(),
            sources(),
            out,
            None,
            &opts,
            &kt_gpu::testkit::backends(),
            &Arc::new(AtomicBool::new(false)),
            &Arc::new(AtomicBool::new(false)),
            move |e| seen.lock().unwrap().push(e),
        )
        .expect("export")
    };
    let size = std::fs::metadata(out).unwrap().len();
    let events = seen.lock().unwrap().clone();
    (events, stats, size)
}

/// Test 954 (render-window-v1-parity, D1/D2): the encoder is named before the first frame, and
/// the byte counters add up.
///
/// The muxer chooses the encoder before any frame, but only the final stats named it, so the
/// progress window called it "auto encoder" for the whole run (the owner, kkt item 4; F-EXP-004).
#[test]
fn t954_encoder_named_before_the_first_frame_and_bytes_add_up() {
    if kt_gpu::testkit::no_gpu(kt_plugins_builtin::install) {
        return;
    }
    use kt_engine::export::{ExportEvent, ExportLog, ExportPhase};
    let dir = tempfile::tempdir().unwrap();
    for (tag, forced) in [("forced", Some("libx264")), ("cascade", None)] {
        let out = dir.path().join(format!("t954-{tag}.mp4")).to_string_lossy().to_string();
        let (events, stats, size) = run_events(&out, forced);
        let first = events.iter().position(|e| !matches!(e, ExportEvent::Log(_))).expect("events");
        let ExportEvent::Opened(rep) = &events[first] else {
            panic!("{tag}: the first non-log event is not the encoder report: {:?}", events[first]);
        };
        let first_video = events
            .iter()
            .position(|e| matches!(e, ExportEvent::Progress(p) if p.phase == ExportPhase::Video))
            .expect("video progress");
        assert!(first < first_video, "{tag}: the report comes after a video step");
        assert_eq!(rep.encoder, stats.encoder, "{tag}: the report names another encoder");
        if forced.is_some() {
            assert_eq!((rep.encoder.as_str(), rep.hardware, rep.pix_fmt.as_str()), ("libx264", false, "yuv420p"));
            assert!(rep.options.iter().any(|(k, _)| k == "crf"), "{tag}: {:?}", rep.options);
        }
        // one "not opened" line per candidate tried before it, in the cascade's order
        let not_opened: Vec<(String, i32)> = events
            .iter()
            .filter_map(|e| match e {
                ExportEvent::Log(ExportLog::NotOpened { name, code }) => Some((name.clone(), *code)),
                _ => None,
            })
            .collect();
        assert_eq!(not_opened, rep.tried, "{tag}: the log and the report disagree");
        let order = kt_media::muxer::encoder_cascade();
        let at = |n: &str| order.iter().position(|o| o == n).unwrap();
        let mut last = None;
        for (n, code) in &rep.tried {
            assert!(*code < 0, "{tag}: {n} failed with a non-error code {code}");
            assert!(at(n) < at(&rep.encoder), "{tag}: {n} is not before {}", rep.encoder);
            assert!(last.is_none_or(|l| l < at(n)), "{tag}: the tried order is not the cascade's");
            last = Some(at(n));
        }
        // the byte counters never decrease, end above zero, and add up to no more than the file
        let steps: Vec<(u64, u64)> = events
            .iter()
            .filter_map(|e| match e {
                ExportEvent::Progress(p) => Some((p.video_bytes, p.audio_bytes)),
                _ => None,
            })
            .collect();
        assert!(steps.windows(2).all(|w| w[1].0 >= w[0].0 && w[1].1 >= w[0].1), "{tag}: bytes went down");
        let (v, a) = *steps.last().unwrap();
        assert!(v > 0 && a > 0, "{tag}: the last counters are zero: {v} {a}");
        assert!(v + a <= size, "{tag}: {v} + {a} bytes exceed the file's {size}");
        // the last step counts every frame and sample (the live window read "179 / 180" when done)
        let Some(ExportEvent::Progress(fin)) = events.iter().rev().find(|e| matches!(e, ExportEvent::Progress(_))) else {
            unreachable!()
        };
        assert_eq!(
            (fin.video_frames, fin.audio_frames),
            (fin.total_video_frames, fin.total_audio_frames),
            "{tag}: the last step is short of the totals"
        );
    }
}

/// Test 955 (render-window-v1-parity, D1): the event stream holds no clock — two exports of the
/// same project with `libx264` give the same events, element by element.
#[test]
fn t955_the_event_stream_holds_no_clock() {
    if kt_gpu::testkit::no_gpu(kt_plugins_builtin::install) {
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let a = dir.path().join("a.mp4").to_string_lossy().to_string();
    let b = dir.path().join("b.mp4").to_string_lossy().to_string();
    let (ea, _, _) = run_events(&a, Some("libx264"));
    let (eb, _, _) = run_events(&b, Some("libx264"));
    assert_eq!(ea.len(), eb.len(), "the streams differ in length");
    for (i, (x, y)) in ea.iter().zip(&eb).enumerate() {
        assert_eq!(x, y, "event {i} differs");
    }
}

/// One export of `project` on THIS thread with the hardware seam set: the events and the result.
fn export_seamed(
    project: &Project,
    out: &str,
    encoder: Option<&str>,
    seam: kt_media::muxer::hw_seam::Seam,
) -> (Vec<kt_engine::export::ExportEvent>, Result<kt_engine::export::ExportStats, String>) {
    kt_media::muxer::hw_seam::set(seam);
    let seen = Arc::new(std::sync::Mutex::new(Vec::new()));
    let opts = ExportOptions { force_encoder: encoder.map(str::to_string), ..Default::default() };
    let r = {
        let seen = seen.clone();
        kt_engine::export_mp4_with_backends(
            project,
            sources(),
            sources(),
            out,
            None,
            &opts,
            &kt_gpu::testkit::backends(),
            &Arc::new(AtomicBool::new(false)),
            &Arc::new(AtomicBool::new(false)),
            move |e| seen.lock().unwrap().push(e),
        )
        .map_err(|e| e.to_string())
    };
    kt_media::muxer::hw_seam::set(Default::default());
    let events = seen.lock().unwrap().clone();
    (events, r)
}

/// Test 962 (hw-encode-context D3): without a device the cascade falls through the same way every
/// time, and a forced VAAPI is an export error naming the failing part — never a crash.
///
/// ktprompts v26.10 T16: "if you choose h264_vaapi the app just crashes at render". A device
/// candidate is now skipped BEFORE `avcodec_open2` when there is no device or no hardware table.
#[test]
fn t962_without_a_device_vaapi_falls_through_or_errs_never_crashes() {
    if kt_gpu::testkit::no_gpu(kt_plugins_builtin::install) {
        return;
    }
    use kt_engine::export::{ExportEvent, ExportLog};
    use kt_media::muxer::hw_seam::Seam;
    let dir = tempfile::tempdir().unwrap();
    let no_device = Seam { device: Some("/nonexistent/kt-t962/renderD128".into()), ..Default::default() };
    let project = tiny_project();
    // the cascade, twice: the same encoder; VAAPI, if reached, skipped as "no VAAPI device" and never opened
    let mut chosen = Vec::new();
    for run in 0..2 {
        let out = dir.path().join(format!("cascade-{run}.mp4")).to_string_lossy().to_string();
        let (events, r) = export_seamed(&project, &out, None, no_device.clone());
        let stats = r.expect("the cascade still exports");
        chosen.push(stats.encoder.clone());
        for e in &events {
            match e {
                ExportEvent::Log(ExportLog::Skipped { name, reason }) if name == "h264_vaapi" => {
                    assert!(reason.starts_with("no VAAPI device"), "run {run}: {reason}");
                }
                ExportEvent::Log(ExportLog::NotOpened { name, .. }) => {
                    assert_ne!(name, "h264_vaapi", "run {run}: the VAAPI encoder was opened without a device");
                }
                _ => {}
            }
        }
    }
    assert_eq!(chosen[0], chosen[1], "the cascade is not deterministic");

    // forced, on a system whose cascade has no VAAPI (Windows): an error naming that, no file —
    // the device half cannot apply there (CI of 94e36e9e: "last error: " with nothing after it)
    if !kt_media::muxer::encoder_cascade().iter().any(|n| n == "h264_vaapi") {
        let out = dir.path().join("forced-elsewhere.mp4");
        let (_, r) = export_seamed(&project, &out.to_string_lossy(), Some("h264_vaapi"), no_device);
        let err = r.expect_err("a forced encoder outside the cascade must not export");
        assert!(err.contains("h264_vaapi: not an encoder this system tries"), "the error does not name the cause: {err}");
        assert!(!out.exists(), "a file was left behind");
        return;
    }
    // forced: an error naming the part, no file — first without a device, then without the table
    for (tag, seam, want) in [
        ("device", no_device.clone(), "no VAAPI device"),
        (
            "table",
            Seam { missing: Some("av_hwframe_transfer_data".into()), ..no_device.clone() },
            "hardware context functions missing: av_hwframe_transfer_data",
        ),
    ] {
        let out = dir.path().join(format!("forced-{tag}.mp4"));
        let (_, r) = export_seamed(&project, &out.to_string_lossy(), Some("h264_vaapi"), seam);
        let err = r.expect_err("a forced VAAPI without a device must not export");
        if err.contains("not in this FFmpeg build") {
            eprintln!("t962: this FFmpeg has no h264_vaapi ({err}); the forced half needs a build with it");
            return;
        }
        assert!(err.contains(want), "{tag}: the error does not name “{want}”: {err}");
        assert!(!out.exists(), "{tag}: a file was left behind");
    }
}

/// A source that cannot give the frames of its gaps: no error, the frames just do not come.
struct GapSource {
    inner: Box<dyn MediaSource>,
    gaps: Vec<(Tick, Tick)>,
    fail_span_at: Option<Tick>,
}

impl MediaSource for GapSource {
    fn info(&self) -> &kt_media::MediaInfo {
        self.inner.info()
    }
    fn read_audio_burst(&mut self, idx: i64) -> Result<kt_media::AudioBurst, kt_media::MediaError> {
        self.inner.read_audio_burst(idx)
    }
    fn read_video_frame(&mut self, pts: Tick, quality: Option<Quality>) -> Result<kt_media::VideoFrame, kt_media::MediaError> {
        if self.gaps.iter().any(|(a, b)| pts >= *a && pts < *b) {
            return Err(kt_media::MediaError::OutOfRange);
        }
        self.inner.read_video_frame(pts, quality)
    }
    fn keyframe_before(&self, pts: Tick) -> Option<Tick> {
        self.inner.keyframe_before(pts)
    }
    /// With `fail_span_at`, the first span that reaches this key stops there with an error.
    fn read_video_span_qualities(
        &mut self,
        keys: &[(Tick, Quality)],
        emit: &mut dyn FnMut(Tick, Quality, kt_media::VideoFrame),
    ) -> Result<(), kt_media::MediaError> {
        for &(k, q) in keys {
            if self.fail_span_at.is_some_and(|at| k >= at) {
                self.fail_span_at = None;
                return Err(kt_media::MediaError::OutOfRange);
            }
            match self.read_video_frame(k, Some(q)) {
                Ok(f) => emit(k, q, f),
                Err(kt_media::MediaError::OutOfRange) => {}
                Err(e) => return Err(e),
            }
        }
        Ok(())
    }
}

/// t1602 (export-pipeline-determinism D4): a frame written without a layer is told where it
/// happens, in frame order and one line per run, and the serial and the pipelined export say the
/// same. Until then the only trace was a count at the end, naming no frame and no media.
#[test]
fn t1602_frames_without_a_layer_are_named_as_they_happen() {
    if kt_gpu::testkit::no_gpu(kt_plugins_builtin::install) {
        return;
    }
    use kt_engine::export::{ExportEvent, ExportLog};
    let gaps = vec![(Tick(45_000), Tick(90_000)), (Tick(135_000), Tick(150_000))];
    let p = two_seconds();
    let dir = tempfile::tempdir().unwrap();
    let mut told = Vec::new();
    for serial in [true, false] {
        let out = dir.path().join(format!("gap-{serial}.mp4")).to_string_lossy().to_string();
        let seen = Arc::new(std::sync::Mutex::new(Vec::new()));
        let opts = ExportOptions { force_encoder: Some("libx264".into()), serial, ..Default::default() };
        let video: Vec<(MediaId, Box<dyn MediaSource>)> = sources()
            .into_iter()
            .map(|(m, inner)| (m, Box::new(GapSource { inner, gaps: gaps.clone(), fail_span_at: None }) as Box<dyn MediaSource>))
            .collect();
        let stats = {
            let seen = seen.clone();
            kt_engine::export_mp4_with_backends(
                &p,
                sources(),
                video,
                &out,
                None,
                &opts,
                &kt_gpu::testkit::backends(),
                &Arc::new(AtomicBool::new(false)),
                &Arc::new(AtomicBool::new(false)),
                move |e| seen.lock().unwrap().push(e),
            )
            .unwrap()
        };
        assert_eq!(stats.missing_video_layers, 20, "serial {serial}: fifteen and five frames");
        let lines: Vec<(Tick, Tick, Vec<String>)> = seen
            .lock()
            .unwrap()
            .iter()
            .filter_map(|e| match e {
                ExportEvent::Log(ExportLog::IncompleteFrames { from, to, media }) => Some((*from, *to, media.clone())),
                _ => None,
            })
            .collect();
        told.push(lines);
    }
    let want = vec![
        (Tick(45_000), Tick(87_000), vec!["synth:1".to_string()]),
        (Tick(135_000), Tick(147_000), vec!["synth:1".to_string()]),
    ];
    assert_eq!(told[0], want, "the serial export's lines");
    assert_eq!(told[1], want, "the pipelined export's lines");
}

/// t1605 (export-pipeline-determinism D7): a span that fails half way drops its remaining keys, and
/// the export gets them back before it composes them: the serial one by its pre-roll, the pipelined
/// one by asking each alone. No frame is written without its layer, so nothing counts as lost: the
/// window said "video layers lost: 1" over a whole file (found-defects 71).
#[test]
fn t1605_a_span_that_fails_half_way_loses_no_frame() {
    if kt_gpu::testkit::no_gpu(kt_plugins_builtin::install) {
        return;
    }
    use kt_engine::export::{ExportEvent, ExportLog};
    let p = two_seconds();
    let dir = tempfile::tempdir().unwrap();
    for serial in [true, false] {
        let out = dir.path().join(format!("span-{serial}.mp4")).to_string_lossy().to_string();
        let seen = Arc::new(std::sync::Mutex::new(Vec::new()));
        let opts = ExportOptions { force_encoder: Some("libx264".into()), serial, ..Default::default() };
        let video: Vec<(MediaId, Box<dyn MediaSource>)> = sources()
            .into_iter()
            .map(|(m, inner)| {
                let s = GapSource { inner, gaps: Vec::new(), fail_span_at: Some(Tick(45_000)) };
                (m, Box::new(s) as Box<dyn MediaSource>)
            })
            .collect();
        let stats = {
            let seen = seen.clone();
            kt_engine::export_mp4_with_backends(
                &p,
                sources(),
                video,
                &out,
                None,
                &opts,
                &kt_gpu::testkit::backends(),
                &Arc::new(AtomicBool::new(false)),
                &Arc::new(AtomicBool::new(false)),
                move |e| seen.lock().unwrap().push(e),
            )
            .unwrap()
        };
        assert_eq!(stats.missing_video_layers, 0, "serial {serial}: every frame has its layer, nothing was lost");
        let told = seen.lock().unwrap().iter().any(|e| matches!(e, ExportEvent::Log(ExportLog::IncompleteFrames { .. })));
        assert!(!told, "serial {serial}: a frame went without its layer");
    }
}

/// A file's decoder that reports its counts when the export lets it go.
struct Counted {
    inner: kt_media::ffmpeg::FfmpegSource,
    told: Arc<std::sync::Mutex<(u64, u64)>>,
}

impl Drop for Counted {
    fn drop(&mut self) {
        *self.told.lock().unwrap() = self.inner.decode_debug_stats();
    }
}

impl MediaSource for Counted {
    fn info(&self) -> &kt_media::MediaInfo {
        self.inner.info()
    }
    fn read_audio_burst(&mut self, idx: i64) -> Result<kt_media::AudioBurst, kt_media::MediaError> {
        self.inner.read_audio_burst(idx)
    }
    fn read_video_frame(&mut self, pts: Tick, q: Option<Quality>) -> Result<kt_media::VideoFrame, kt_media::MediaError> {
        self.inner.read_video_frame(pts, q)
    }
    fn keyframe_before(&self, pts: Tick) -> Option<Tick> {
        self.inner.keyframe_before(pts)
    }
    fn read_video_span(
        &mut self,
        keys: &[Tick],
        q: Option<Quality>,
        emit: &mut dyn FnMut(Tick, kt_media::VideoFrame),
    ) -> Result<(), kt_media::MediaError> {
        self.inner.read_video_span(keys, q, emit)
    }
    fn read_video_span_qualities(
        &mut self,
        keys: &[(Tick, Quality)],
        emit: &mut dyn FnMut(Tick, Quality, kt_media::VideoFrame),
    ) -> Result<(), kt_media::MediaError> {
        self.inner.read_video_span_qualities(keys, emit)
    }
}

/// t1763 (render-speed-no-card D1): an export of an event longer than a cut file holds. The header
/// promises 12 s, the file holds about 6, and the event asks 20: every frame comes, none lost, and
/// the decoder met the end once. Red before the fix: a seek and a GOP per chunk past the end.
#[test]
fn t1763_an_export_past_the_cut_goes_on() {
    if kt_gpu::testkit::no_gpu(kt_plugins_builtin::install) {
        return;
    }
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures");
    static GEN: std::sync::OnceLock<()> = std::sync::OnceLock::new();
    GEN.get_or_init(|| {
        if !(cfg!(windows) && root.join("out").is_dir()) {
            let st = std::process::Command::new("bash").arg(root.join("gen.sh")).status().expect("run fixtures/gen.sh");
            assert!(st.success(), "gen.sh failed");
        }
    });
    let dir = tempfile::tempdir().unwrap();
    let cut = dir.path().join("cut.webm").to_string_lossy().to_string();
    let bytes = std::fs::read(root.join("out/testsrc_12s.webm")).unwrap();
    std::fs::write(&cut, &bytes[..bytes.len() / 2]).unwrap();
    let mut p = tiny_project();
    for c in p.clips.edit_all() {
        c.duration = Tick(20 * 90_000);
    }
    p.media[0].duration = Some(Tick(20 * 90_000));
    p.validate().unwrap();
    let told = Arc::new(std::sync::Mutex::new((0, 0)));
    let open = |told: &Arc<std::sync::Mutex<(u64, u64)>>| -> Vec<(MediaId, Box<dyn MediaSource>)> {
        let inner = kt_media::ffmpeg::FfmpegSource::open(&cut).unwrap();
        vec![(MediaId(1), Box::new(Counted { inner, told: told.clone() }) as Box<dyn MediaSource>)]
    };
    let out = dir.path().join("out.mp4").to_string_lossy().to_string();
    let stats = kt_gpu::testkit::export_with(
        &p,
        open(&Arc::new(Default::default())),
        open(&told),
        &out,
        None,
        &ExportOptions { force_encoder: Some("libx264".into()), ..Default::default() },
        &Arc::new(AtomicBool::new(false)),
        &Arc::new(AtomicBool::new(false)),
        |_| {},
    )
    .expect("export");
    assert_eq!(stats.video_frames, 600);
    assert_eq!(stats.missing_video_layers, 0, "past the end stands the last picture");
    let (reopens, decoded) = *told.lock().unwrap();
    assert!(reopens <= 1, "reopens={reopens}");
    assert!(decoded < 300, "the file holds under 300 pictures, decoded={decoded}");
}

/// t1606: one lost layer counts once. A media with no source at all was counted per key at the
/// request and again per frame at the composite, so the window said twice what was lost.
#[test]
fn t1606_a_layer_with_no_source_counts_once() {
    if kt_gpu::testkit::no_gpu(kt_plugins_builtin::install) {
        return;
    }
    let p = two_seconds();
    let dir = tempfile::tempdir().unwrap();
    for serial in [true, false] {
        let out = dir.path().join(format!("none-{serial}.mp4")).to_string_lossy().to_string();
        let opts = ExportOptions { force_encoder: Some("libx264".into()), serial, ..Default::default() };
        let stats = kt_engine::export_mp4_with_backends(
            &p,
            sources(),
            Vec::new(),
            &out,
            None,
            &opts,
            &kt_gpu::testkit::backends(),
            &Arc::new(AtomicBool::new(false)),
            &Arc::new(AtomicBool::new(false)),
            |_| {},
        )
        .unwrap();
        assert_eq!(stats.video_frames, 60);
        assert_eq!(stats.missing_video_layers, 60, "serial {serial}: one layer of each of the 60 frames");
    }
}

/// Test 1063 (ci-green-again): an encoder forced from OUTSIDE this system's cascade is an export
/// error that names it and the cascade — never "last error: " with nothing after it.
///
/// The Windows CI run of 94e36e9e forced `h264_vaapi`, which only the Linux cascade tries: the
/// loop skipped every candidate and the error said nothing. Each system forces the OTHER
/// system's own encoder, so the Linux job proves the same path the Windows job hit.
#[test]
fn t1063_a_forced_encoder_outside_the_cascade_names_itself() {
    if kt_gpu::testkit::no_gpu(kt_plugins_builtin::install) {
        return;
    }
    let foreign = if cfg!(windows) { "h264_vaapi" } else { "h264_mf" };
    let cascade = kt_media::muxer::encoder_cascade();
    assert!(!cascade.iter().any(|n| n == foreign), "the scene degenerated: {foreign} is in {cascade:?}");
    let dir = tempfile::tempdir().unwrap();
    let out = dir.path().join("forced-foreign.mp4");
    let (_, r) = export_seamed(&tiny_project(), &out.to_string_lossy(), Some(foreign), Default::default());
    let err = r.expect_err("a forced encoder outside the cascade must not export");
    assert!(err.contains(&format!("{foreign}: not an encoder this system tries")), "{err}");
    assert!(err.contains(&cascade[0]), "the error does not list the cascade: {err}");
    assert!(!out.exists(), "a file was left behind");
}

/// Test 963 (hw-encode-context D8): sixty frames through VAAPI decode — proven on hardware only.
///
/// Opt-in and loud: with `KT_EXPECT_HW=vaapi` it FAILS unless VAAPI opens (a skip is not a pass,
/// the t865 rule); without the variable it prints why it did not run.
#[test]
fn t963_sixty_frames_through_vaapi_decode() {
    if kt_gpu::testkit::no_gpu(kt_plugins_builtin::install) {
        return;
    }
    if std::env::var("KT_EXPECT_HW").as_deref() != Ok("vaapi") {
        eprintln!("t963 skipped: set KT_EXPECT_HW=vaapi on a machine with a VAAPI render node (make hw-test)");
        return;
    }
    // the bound recorded in design D8 (mean absolute difference per channel, 0..255)
    const BOUND: f64 = 6.0;
    let mut p = two_seconds();
    p.settings.width = 1280;
    p.settings.height = 720;
    p.validate().unwrap();
    let dir = tempfile::tempdir().unwrap();
    let out = dir.path().join("t963.mp4").to_string_lossy().to_string();
    let (events, r) = export_seamed(&p, &out, Some("h264_vaapi"), Default::default());
    let stats = r.unwrap_or_else(|e| panic!("KT_EXPECT_HW=vaapi, but VAAPI did not export: {e}"));
    assert_eq!(stats.encoder, "h264_vaapi");
    let report = events
        .iter()
        .find_map(|e| match e {
            kt_engine::export::ExportEvent::Opened(r) => Some(r.clone()),
            _ => None,
        })
        .expect("the open report");
    assert!(report.hardware, "{report:?}");
    let device = report.device.clone().expect("the report names the device");
    eprintln!("t963: h264_vaapi on {device}, {:?}", report.options);
    // which way the frames went: on a card this is the proof of export-into-surface
    let way = events.iter().find_map(|e| match e {
        kt_engine::export::ExportEvent::Log(kt_engine::export::ExportLog::Surface { by_surface, by_upload, why }) => {
            Some(kt_engine::export::surface_line(*by_surface, *by_upload, why))
        }
        _ => None,
    });
    eprintln!("t963: {}", way.expect("a device encoder's frames went some way"));
    // the raw frames the encoder was fed, and what our decoder reads back
    let q = Quality::new(1280, 720);
    let mut raw: Vec<Vec<u8>> = Vec::new();
    kt_gpu::testkit::render(&p, sources(), q, |f| {
        raw.push(f.to_vec());
        Ok(())
    })
    .unwrap();
    assert_eq!(raw.len(), 60, "the raw render");
    let mut src = kt_media::ffmpeg::FfmpegSource::open(&out).unwrap();
    let keys: Vec<Tick> = (0..60).map(|i| Tick(i * 3000)).collect();
    let mut worst: f64 = 0.0;
    let mut decoded = 0;
    src.read_video_span(&keys, Some(q), &mut |k, f| {
        let i = (k.0 / 3000) as usize;
        let sum: u64 = f
            .rgba
            .chunks_exact(4)
            .zip(raw[i].chunks_exact(4))
            .map(|(a, b)| (0..3).map(|c| (a[c] as i64 - b[c] as i64).unsigned_abs()).sum::<u64>())
            .sum();
        let mean = sum as f64 / (1280.0 * 720.0 * 3.0);
        worst = worst.max(mean);
        decoded += 1;
    })
    .expect("decoding the VAAPI file");
    assert_eq!(decoded, 60, "every grid key is read back");
    eprintln!("t963: the worst frame's mean absolute difference {worst:.2} (bound {BOUND})");
    assert!(worst <= BOUND, "VAAPI frames differ by {worst:.2} > {BOUND}");
}

/// t1556 (hw-encode-context D4): t963 itself, on the fake driver of `fixtures/fake_va`, which keeps
/// every sample: what the pipelined export uploads to a surface is what the file decodes to, every
/// frame, in order. This is the only run of the upload a machine without a graphics card can give;
/// it proves our path through the real libva and FFmpeg, not any real driver. A child process,
/// because the driver is chosen by the environment libva reads at load time.
#[test]
fn t1556_the_upload_decodes_to_the_frames_it_was_given() {
    if std::env::var("KT_EXPECT_HW").is_ok() {
        return; // the child, or a real machine's run of t963
    }
    if !(cfg!(target_os = "linux") && kt_media::ffmpeg::backend_info().is_some()) {
        eprintln!("t1556 skipped: needs FFmpeg on Linux");
        return;
    }
    // asked of the FFmpeg before the child, not read from its output (found-defects 1186)
    if !kt_media::muxer::encoder_built("h264_vaapi") {
        eprintln!("t1556 skipped: this FFmpeg has no h264_vaapi");
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let (driver, node) = fake_va(dir.path());
    let out = std::process::Command::new(std::env::current_exe().unwrap())
        .args(["t963_sixty_frames_through_vaapi_decode", "--exact", "--nocapture"])
        .env("KT_EXPECT_HW", "vaapi")
        .env("KINETREN_VAAPI_DEVICE", &node)
        .env("LD_PRELOAD", &driver)
        .env("LIBVA_DRIVERS_PATH", dir.path())
        .env("LIBVA_DRIVER_NAME", "ktfake")
        .output()
        .unwrap();
    let all = format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
    if all.contains("not in this FFmpeg build") {
        eprintln!("t1556 skipped: this FFmpeg has no h264_vaapi");
        return;
    }
    assert!(out.status.success(), "{all}");
    assert!(all.contains("t963: the worst frame's mean absolute difference"), "t963 did not run: {all}");
    let worst: f64 = all
        .split("mean absolute difference ")
        .nth(1)
        .and_then(|t| t.split_whitespace().next())
        .and_then(|t| t.parse().ok())
        .expect("the measured difference");
    eprintln!("t1556: {worst}");
    // lossless to NV12: what is left is swscale's RGB → 4:2:0 → RGB round trip
    assert!(worst <= 3.0, "the file differs from the uploaded frames by {worst}");
}

/// t1456 (export-throughput D3): the video encoder is opened with its threads — `auto` for the
/// export, `1` for the serial reference — and says so in the open report; both files hold every
/// frame and the same audio length.
#[test]
fn t1456_the_encoder_gets_its_threads() {
    if kt_gpu::testkit::no_gpu(kt_plugins_builtin::install) {
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    for (serial, want) in [(false, "auto"), (true, "1")] {
        let out = dir.path().join(format!("t1456-{serial}.mp4")).to_string_lossy().to_string();
        let seen = Arc::new(std::sync::Mutex::new(Vec::new()));
        let opts = ExportOptions { force_encoder: Some("libx264".into()), serial, ..Default::default() };
        let stats = {
            let seen = seen.clone();
            kt_engine::export_mp4_with_backends(
                &two_seconds(),
                sources(),
                sources(),
                &out,
                None,
                &opts,
                &kt_gpu::testkit::backends(),
                &Arc::new(AtomicBool::new(false)),
                &Arc::new(AtomicBool::new(false)),
                move |e| seen.lock().unwrap().push(e),
            )
            .expect("export")
        };
        let report = seen
            .lock()
            .unwrap()
            .iter()
            .find_map(|e| match e {
                kt_engine::export::ExportEvent::Opened(r) => Some(r.clone()),
                _ => None,
            })
            .expect("the encoder is named");
        assert!(
            report.options.iter().any(|(k, v)| k == "threads" && v == want),
            "serial={serial}: {:?}",
            report.options
        );
        assert_eq!(stats.video_frames, 60);
        assert_eq!(stats.audio_frames, 2 * 48_000);
        let mut src = kt_media::ffmpeg::FfmpegSource::open(&out).unwrap();
        let keys: Vec<Tick> = (0..60).map(|i| Tick(i * 3000)).collect();
        src.read_video_span(&keys, Some(Quality::new(320, 180)), &mut |_, _| {}).unwrap();
        assert!(src.decode_debug_stats().1 >= 60, "serial={serial}: every frame is in the file");
    }
}

/// A source whose every video frame fails its first two reads (in a span or alone) and comes on the
/// third: a decoder that hiccups, not a file that lacks the frame.
struct FlakySource {
    inner: Box<dyn MediaSource>,
    tries: std::collections::HashMap<Tick, u32>,
}

impl MediaSource for FlakySource {
    fn info(&self) -> &kt_media::MediaInfo {
        self.inner.info()
    }
    fn read_audio_burst(&mut self, idx: i64) -> Result<kt_media::AudioBurst, kt_media::MediaError> {
        self.inner.read_audio_burst(idx)
    }
    fn read_video_frame(&mut self, pts: Tick, quality: Option<Quality>) -> Result<kt_media::VideoFrame, kt_media::MediaError> {
        let n = self.tries.entry(pts).or_default();
        *n += 1;
        if *n <= 2 {
            return Err(kt_media::MediaError::OutOfRange);
        }
        self.inner.read_video_frame(pts, quality)
    }
    fn keyframe_before(&self, pts: Tick) -> Option<Tick> {
        self.inner.keyframe_before(pts)
    }
}

/// t2518 (gpu-leftovers D5, found-defects 522): an export does not write a frame incomplete because a
/// read failed: what a frame lacks is asked again alone and the frame composed again before it is
/// written, serially and pipelined alike. Nothing counts as lost, no frame is named, and the two
/// files' video is the same. The serial export's pre-roll used to ask a missing frame once, the
/// pipelined export's decode once alone.
#[test]
fn t2518_a_frame_whose_read_failed_is_asked_again_before_it_is_written() {
    if kt_gpu::testkit::no_gpu(kt_plugins_builtin::install) {
        return;
    }
    use kt_engine::export::{ExportEvent, ExportLog};
    let p = two_seconds();
    let dir = tempfile::tempdir().unwrap();
    let mut files = Vec::new();
    for serial in [true, false] {
        let out = dir.path().join(format!("flaky-{serial}.mp4")).to_string_lossy().to_string();
        let seen = Arc::new(std::sync::Mutex::new(Vec::new()));
        let opts = ExportOptions { force_encoder: Some("libx264".into()), serial, ..Default::default() };
        let video: Vec<(MediaId, Box<dyn MediaSource>)> = sources()
            .into_iter()
            .map(|(m, inner)| (m, Box::new(FlakySource { inner, tries: Default::default() }) as Box<dyn MediaSource>))
            .collect();
        let stats = {
            let seen = seen.clone();
            kt_engine::export_mp4_with_backends(
                &p,
                sources(),
                video,
                &out,
                None,
                &opts,
                &kt_gpu::testkit::backends(),
                &Arc::new(AtomicBool::new(false)),
                &Arc::new(AtomicBool::new(false)),
                move |e| seen.lock().unwrap().push(e),
            )
            .unwrap()
        };
        assert_eq!(stats.video_frames, 60);
        assert_eq!(stats.missing_video_layers, 0, "serial {serial}: a frame was written without its layer");
        let told = seen.lock().unwrap().iter().any(|e| matches!(e, ExportEvent::Log(ExportLog::IncompleteFrames { .. })));
        assert!(!told, "serial {serial}: a frame was named incomplete");
        files.push(out);
    }
    let frames = |f: &str| {
        let mut s = kt_media::ffmpeg::FfmpegSource::open(f).expect("opening the result");
        (0..60).map(|i| s.read_video_frame(Tick(i * 3000), None).map(|v| v.rgba.to_vec()).unwrap_or_default()).collect::<Vec<_>>()
    };
    assert!(frames(&files[0]) == frames(&files[1]), "the serial and the pipelined file differ");
}

/// t2792 (render-speed D2): every export, serial or pipelined and with no profile asked, writes where
/// its time went into the trace when it ends: a record per stage and the wall, with the frames written
/// and the timeline it covered. The person's own run then answers `kt-cli trace DIR export`.
#[test]
fn t2792_an_export_writes_its_stages_into_the_trace() {
    use kt_time::trace::{Ev, export_stage as st};
    if kt_gpu::testkit::no_gpu(kt_plugins_builtin::install) {
        return;
    }
    let p = two_seconds();
    let dir = tempfile::tempdir().unwrap();
    for serial in [true, false] {
        let out = dir.path().join(format!("stages-{serial}.mp4")).to_string_lossy().to_string();
        let opts = ExportOptions { force_encoder: Some("libx264".into()), serial, ..Default::default() };
        let mut stats = None;
        let items = kt_time::trace::testing::capture(|| {
            stats = Some(kt_engine::export_mp4_with_backends(
                &p,
                sources(),
                sources(),
                &out,
                None,
                &opts,
                &kt_gpu::testkit::backends(),
                &Arc::new(AtomicBool::new(false)),
                &Arc::new(AtomicBool::new(false)),
                |_| {},
            )
            .expect("export"));
        });
        let line = stats.unwrap().stages;
        assert!(line.starts_with("export: 60 frames at "), "serial {serial}: the journal's line: {line}");
        assert!(line.contains("2.0 s of the timeline") && line.contains("× real time") && line.contains("busy: "), "{line}");
        let recs: Vec<_> = kt_time::trace::testing::recs(&items).into_iter().filter(|r| r.ev == Ev::ExportStage as u16).collect();
        let wall = recs.iter().find(|r| r.aux == st::WALL).unwrap_or_else(|| panic!("serial {serial}: no wall record"));
        assert_eq!(wall.c, 60, "serial {serial}: the frames written");
        assert_eq!(wall.b, 2_000_000_000, "serial {serial}: the timeline the export covered");
        assert!(wall.a > 0, "serial {serial}: the wall");
        assert_eq!(wall.id == 0, serial, "serial {serial}: the frame workers name the pipeline");
        for stage in [st::DECODE, st::ENCODE] {
            let r = recs.iter().find(|r| r.aux == stage).unwrap_or_else(|| panic!("serial {serial}: no {}", st::name(stage)));
            assert!(r.a > 0 && r.b == wall.a && r.c == 60, "serial {serial}: {} {r:?}", st::name(stage));
        }
    }
}

// ---- an encoder's own surfaces (export-into-surface) --------------------------------------------
//
// The fake driver exports its surfaces as plain memory, which no device imports: `KT_SURFACE_COPY=1` copies a
// finished picture into it instead. All the rest is the real way: libva, FFmpeg's pool, the pass, the
// proof, the order. Each test runs itself in a child, where the driver is chosen by the environment.

/// One export of the child: its file's video packets, what the log said of the way, and its stages.
struct BySurface {
    packets: Vec<u8>,
    stats: kt_engine::export::ExportStats,
    said: Option<(u64, u64, String)>,
    profile: Arc<kt_engine::export::ExportProfile>,
}

struct SurfaceRun {
    serial: bool,
    off: bool,
    picture: kt_engine::picture::PictureChecks,
    /// The event ends at one second and the second after it is black: a picture check has a finding.
    black_end: bool,
    seam: kt_media::muxer::hw_seam::Seam,
    backends: kt_engine::export::ExportBackends,
}

impl Default for SurfaceRun {
    fn default() -> SurfaceRun {
        SurfaceRun { serial: false, off: false, picture: Default::default(), black_end: false, seam: Default::default(), backends: kt_gpu::testkit::backends() }
    }
}

impl SurfaceRun {
    fn export(self, video: Vec<(MediaId, Box<dyn MediaSource>)>) -> BySurface {
        self.run(video, |_, _| {}).unwrap()
    }

    fn run(
        self,
        video: Vec<(MediaId, Box<dyn MediaSource>)>,
        each: impl Fn(&kt_engine::export::ExportEvent, &AtomicBool) + Send + Sync + 'static,
    ) -> Result<BySurface, String> {
        use kt_engine::export::{ExportEvent, ExportLog};
        let dir = tempfile::tempdir().unwrap();
        let out = dir.path().join("out.mkv").to_string_lossy().to_string();
        let seen = Arc::new(std::sync::Mutex::new(None));
        let profile = Arc::new(kt_engine::export::ExportProfile::default());
        let opts = ExportOptions {
            force_encoder: Some("h264_vaapi".into()),
            serial: self.serial,
            profile: Some(profile.clone()),
            picture: self.picture,
            ..Default::default()
        };
        kt_media::muxer::hw_seam::set(self.seam);
        // SAFETY: the child runs one test, on one thread; no other thread of it reads the environment now
        unsafe {
            match self.off {
                true => std::env::set_var("KT_EXPORT_SURFACE", "off"),
                false => std::env::remove_var("KT_EXPORT_SURFACE"),
            }
        }
        let cancel = Arc::new(AtomicBool::new(false));
        let mut project = two_seconds();
        if self.black_end {
            for c in project.clips.edit_all() {
                c.duration = Tick(90_000);
            }
            project.timeline_end = Some(Tick(2 * 90_000));
            project.validate().unwrap();
        }
        let stats = kt_engine::export_mp4_with_backends(
            &project,
            sources(),
            video,
            &out,
            None,
            &opts,
            &self.backends,
            &cancel,
            &Arc::new(AtomicBool::new(false)),
            {
                let (seen, cancel) = (seen.clone(), cancel.clone());
                move |e| {
                    if let ExportEvent::Log(ExportLog::Surface { by_surface, by_upload, why }) = &e {
                        *seen.lock().unwrap() = Some((*by_surface, *by_upload, why.clone()));
                    }
                    each(&e, &cancel);
                }
            },
        );
        kt_media::muxer::hw_seam::set(Default::default());
        let stats = stats.map_err(|e| e.to_string())?;
        assert_eq!((stats.video_frames, stats.announced_video), (60, 60), "written, announced");
        assert_eq!(stats.missing_video_layers, 0);
        let packets = std::process::Command::new("ffmpeg")
            .args(["-v", "error", "-i", &out, "-map", "0:v", "-c", "copy", "-f", "framemd5", "-"])
            .output()
            .unwrap();
        assert!(packets.status.success() && packets.stdout.len() > 1000, "{packets:?}");
        let said = seen.lock().unwrap().clone();
        Ok(BySurface { packets: packets.stdout, stats, said, profile })
    }
}

/// Test t4127 (export-into-surface D4, D10): sixty frames through the encoder's own surfaces and by upload,
/// pipelined and serial: four files of the same video packets, written as announced. Through surfaces no
/// frame is copied out, converted or uploaded, and the driver exports each surface once.
#[test]
fn t4127_the_file_is_the_upload_paths_file() {
    if let Some((_, log)) = in_fake_driver("t4127_the_file_is_the_upload_paths_file", "") {
        // two encoders of 28 surfaces each gave them out; every one is destroyed
        let mapped = log_number(&log, "mapped ");
        assert!(mapped.iter().all(|n| (1..=56).contains(n)), "{log}");
        assert!(log_number(&log, "left ").iter().all(|n| *n == 0), "{log}");
        return;
    }
    if !surface_child() {
        return;
    }
    use std::sync::atomic::Ordering::Relaxed;
    let mut files = Vec::new();
    for (serial, off) in [(false, false), (false, true), (true, false), (true, true)] {
        let r = SurfaceRun { serial, off, ..Default::default() }.export(sources());
        let p = &r.profile;
        let host = [&p.copy_ns, &p.convert_ns, &p.surface_upload_ns].map(|n| n.load(Relaxed));
        match off {
            false => {
                assert_eq!(r.said, Some((60, 0, String::new())), "serial {serial}");
                assert_eq!(host, [0; 3], "serial {serial}: a frame went through host memory");
            }
            true => {
                assert_eq!(r.said, Some((0, 60, "switched off".into())), "serial {serial}");
                // the serial pass counts no copy of its own
                assert!(host[serial as usize..].iter().all(|n| *n > 0), "serial {serial}: {host:?}");
            }
        }
        assert_eq!(r.stats.encoder, "h264_vaapi");
        files.push(r.packets);
    }
    assert!(files.iter().all(|f| *f == files[0]), "the files differ");
    assert_eq!(kt_gpu::testkit::surfaces_alive(), 0, "an imported surface is left");
}

/// Test t3753 (picture-check D6): with every picture check ticked, a device export still draws every frame into
/// the encoder's surfaces, nothing leaves the card but the reduction, and the report is measured: the same
/// findings as the export by upload. With every check off no reduction is made and the report says nothing.
#[test]
fn t3753_the_picture_checks_keep_the_surfaces() {
    if in_fake_driver("t3753_the_picture_checks_keep_the_surfaces", "").is_some() || !surface_child() {
        return;
    }
    use std::sync::atomic::Ordering::Relaxed;
    let on = kt_engine::picture::PictureChecks::default();
    assert!(on.any(), "the checks are on by default");
    let by_upload = SurfaceRun { off: true, black_end: true, ..Default::default() }.export(sources());
    assert!(by_upload.stats.picture.measured, "the upload path measures");
    assert!(by_upload.stats.picture.spans.iter().any(|s| s.what == kt_engine::picture::PictureFinding::Black), "{:?}", by_upload.stats.picture);
    let r = SurfaceRun { picture: on, black_end: true, ..Default::default() }.export(sources());
    assert_eq!(r.said, Some((60, 0, String::new())), "a picture check sent frames by upload");
    let p = &r.profile;
    assert_eq!([&p.copy_ns, &p.convert_ns, &p.surface_upload_ns].map(|n| n.load(Relaxed)), [0; 3], "a frame went through host memory");
    assert!(r.stats.picture.measured, "the surfaces' frames were not measured");
    let what = |rep: &kt_engine::picture::PictureReport| rep.spans.iter().map(|s| (s.what, s.from, s.to)).collect::<Vec<_>>();
    assert_eq!(what(&r.stats.picture), what(&by_upload.stats.picture), "the card's findings are the host's");
    assert!(r.packets == by_upload.packets, "the file differs");
    let off = kt_engine::picture::PictureChecks { black: false, frozen: false, levels: false, flashing: false };
    let r = SurfaceRun { picture: off, black_end: true, ..Default::default() }.export(sources());
    assert_eq!(r.said, Some((60, 0, String::new())));
    assert_eq!(r.stats.picture, Default::default(), "checks off measure nothing");
    assert_eq!(kt_gpu::testkit::surfaces_alive(), 0, "an imported surface is left");
}

/// Footage where only one pixel changes: a white dot on a flat grey ground, two rows down each frame in the
/// third column (picture-check D6). A reduction that reads one pixel of every cell never sees it there.
struct DotSource {
    inner: Box<dyn MediaSource>,
    moves: bool,
}

impl MediaSource for DotSource {
    fn info(&self) -> &kt_media::MediaInfo {
        self.inner.info()
    }
    fn read_audio_burst(&mut self, idx: i64) -> Result<kt_media::AudioBurst, kt_media::MediaError> {
        self.inner.read_audio_burst(idx)
    }
    fn read_video_frame(&mut self, pts: Tick, quality: Option<Quality>) -> Result<kt_media::VideoFrame, kt_media::MediaError> {
        let q = quality.unwrap_or(Quality::new(320, 180));
        let k = pts.0.div_euclid(3_000);
        let mut rgba = vec![128u8; (q.width * q.height * 4) as usize];
        let y = if self.moves { (2 * k).rem_euclid(q.height as i64) as u32 } else { 40 };
        let at = ((y * q.width + 2) * 4) as usize;
        rgba[at..at + 3].copy_from_slice(&[255, 255, 255]);
        Ok(kt_media::VideoFrame::rgba8(Tick(k * 3_000), q.width, q.height, rgba.into_boxed_slice(), false))
    }
    fn keyframe_before(&self, pts: Tick) -> Option<Tick> {
        Some(Tick(pts.0.max(0)))
    }
}

fn dot(moves: bool) -> Vec<(MediaId, Box<dyn MediaSource>)> {
    sources().into_iter().map(|(m, inner)| (m, Box::new(DotSource { inner, moves }) as Box<dyn MediaSource>)).collect()
}

/// Test t3753, its second half (spec-features' review): a picture where only a one-pixel dot moves is not frozen,
/// measured on the card or by upload — the card's reduction is a mean of every pixel, not one pixel of each cell.
#[test]
fn t3753b_a_small_change_is_not_frozen_on_the_card() {
    if in_fake_driver("t3753b_a_small_change_is_not_frozen_on_the_card", "").is_some() || !surface_child() {
        return;
    }
    let frozen = |r: &kt_engine::picture::PictureReport| r.spans.iter().filter(|s| s.what == kt_engine::picture::PictureFinding::Frozen).count();
    let by_upload = SurfaceRun { off: true, ..Default::default() }.export(dot(true));
    assert!(by_upload.stats.picture.measured);
    assert_eq!(frozen(&by_upload.stats.picture), 0, "the upload path calls a moving dot frozen: {:?}", by_upload.stats.picture);
    let r = SurfaceRun::default().export(dot(true));
    assert_eq!(r.said, Some((60, 0, String::new())));
    assert!(r.stats.picture.measured);
    assert_eq!(frozen(&r.stats.picture), 0, "the card calls a moving dot frozen: {:?}", r.stats.picture);
    // the control: the same ground with the dot standing still is frozen on both
    for off in [true, false] {
        let r = SurfaceRun { off, ..Default::default() }.export(dot(false));
        assert!(frozen(&r.stats.picture) > 0, "off {off}: a still picture is not frozen: {:?}", r.stats.picture);
    }
    assert_eq!(kt_gpu::testkit::surfaces_alive(), 0, "an imported surface is left");
}

/// Test t4128 (D4): an encoder that keeps every surface but one, then one that gives none back until its next
/// frame: the export goes on, the frames with no surface by upload, and ends whole. Cancelled midway it
/// leaves no surface behind.
#[test]
fn t4128_the_pool_is_waited_for_and_released() {
    if let Some((_, log)) = in_fake_driver("t4128_the_pool_is_waited_for_and_released", "") {
        assert!(log_number(&log, "left ").iter().all(|n| *n == 0), "{log}");
        return;
    }
    if !surface_child() {
        return;
    }
    let seam = |made, keeps| kt_media::muxer::hw_seam::Seam { surfaces: Some(made), encoder_keeps: keeps, ..Default::default() };
    let whole = SurfaceRun { off: true, ..Default::default() }.export(sources());
    // two of a pool are never handed out: an upload always finds one
    for (made, keeps, want) in [(4, 1, 60), (3, 0, 60), (3, 1, 30)] {
        for serial in [false, true] {
            let r = SurfaceRun { serial, seam: seam(made, keeps), ..Default::default() }.export(sources());
            let (by_surface, by_upload, why) = r.said.unwrap();
            assert_eq!((by_surface, by_upload), (want, 60 - want), "a pool of {made}, {keeps} kept, serial {serial}: {why}");
            let kept = if want == 60 { String::new() } else { "the encoder kept every surface (30)".into() };
            assert_eq!(why, kept, "a pool of {made}, {keeps} kept, serial {serial}");
            assert!(r.packets == whole.packets, "a pool of {made}, {keeps} kept, serial {serial}: the file differs");
        }
    }
    let r = SurfaceRun::default().run(sources(), |e, cancel| {
        if let kt_engine::export::ExportEvent::Progress(p) = e
            && p.video_frames >= 20
        {
            cancel.store(true, std::sync::atomic::Ordering::Release);
        }
    });
    assert!(r.is_err(), "the export was not cancelled");
    assert_eq!(kt_gpu::testkit::surfaces_alive(), 0, "an imported surface is left");
}

/// Test t4129 (D6): a driver that exports other memory than the surface's: the proof says how many samples
/// differ, and every frame goes by upload.
#[test]
fn t4129_a_surface_that_does_not_hold_what_was_drawn_is_not_used() {
    if in_fake_driver("t4129_a_surface_that_does_not_hold_what_was_drawn_is_not_used", "export-stale").is_some() || !surface_child() {
        return;
    }
    let whole = SurfaceRun { off: true, ..Default::default() }.export(sources());
    let r = SurfaceRun::default().export(sources());
    let (by_surface, by_upload, why) = r.said.unwrap();
    assert_eq!((by_surface, by_upload), (0, 60));
    assert!(why.starts_with("the surface read back differs (") && why.ends_with(" samples)"), "{why}");
    assert!(r.packets == whole.packets, "the file differs");
}

/// An executor whose `nth` frame comes out half drawn and says so.
struct HalfDrawn {
    inner: Arc<dyn kt_engine::VideoGpuExec>,
    nth: u64,
    submitted: std::sync::atomic::AtomicU64,
    broken: std::sync::Mutex<Option<(u64, kt_engine::yuv::YuvLayout, kt_engine::surface::Imported)>>,
    healed: Arc<std::sync::atomic::AtomicU64>,
}

impl kt_engine::VideoGpuExec for HalfDrawn {
    fn execute_into(&self, p: &kt_engine::FramePlan<'_>, out: &mut Vec<u8>) -> Result<bool, kt_engine::GpuExecError> {
        self.inner.execute_into(p, out)
    }
    fn execute_once(&self, p: &kt_engine::FramePlan<'_>, out: &mut Vec<u8>) -> Result<bool, kt_engine::GpuExecError> {
        self.healed.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        self.inner.execute_once(p, out)
    }
    fn info(&self) -> &kt_engine::GpuBackendInfo {
        self.inner.info()
    }
    fn done(&self, t: u64) -> bool {
        self.inner.done(t)
    }
    fn surface_depth(&self) -> usize {
        self.inner.surface_depth()
    }
    fn takes_surfaces(&self) -> Result<(), String> {
        self.inner.takes_surfaces()
    }
    fn surface_card(&self, node: &str) -> Result<String, String> {
        self.inner.surface_card(node)
    }
    fn import_surface(&self, d: &kt_engine::surface::DmaBuf) -> Result<kt_engine::surface::Imported, String> {
        self.inner.import_surface(d)
    }
    fn draw_surface(&self, rgba: &[u8], l: &kt_engine::yuv::YuvLayout, s: &kt_engine::surface::Imported) -> Result<(), kt_engine::GpuExecError> {
        self.inner.draw_surface(rgba, l, s)
    }
    fn submit_surface(
        &self,
        p: &kt_engine::FramePlan<'_>,
        l: &kt_engine::yuv::YuvLayout,
        s: &kt_engine::surface::Imported,
    ) -> Result<u64, kt_engine::GpuExecError> {
        let ticket = self.inner.submit_surface(p, l, s)?;
        if self.submitted.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1 == self.nth {
            *self.broken.lock().unwrap() = Some((ticket, *l, s.clone()));
        }
        Ok(ticket)
    }
    fn collect(&self, t: u64, out: &mut Vec<u8>) -> Result<bool, kt_engine::GpuExecError> {
        let complete = self.inner.collect(t, out)?;
        let broken = self.broken.lock().unwrap().take_if(|b| b.0 == t);
        let Some((_, l, s)) = broken else { return Ok(complete) };
        self.inner.draw_surface(&vec![200; 320 * 180 * 4], &l, &s)?;
        Ok(false)
    }
}

/// Test t4131 (D4): a frame that came out incomplete, drawn into a surface among others in flight, is composed
/// again into the same surface before the encoder gets it; serially and pipelined alike. And a source whose
/// first reads of every frame fail loses nothing by this way.
#[test]
fn t4131_an_incomplete_frame_is_composed_again_into_its_surface() {
    if in_fake_driver("t4131_an_incomplete_frame_is_composed_again_into_its_surface", "").is_some() || !surface_child() {
        return;
    }
    let whole = SurfaceRun { off: true, ..Default::default() }.export(sources());
    for serial in [false, true] {
        let healed = Arc::new(std::sync::atomic::AtomicU64::new(0));
        let half = HalfDrawn {
            inner: kt_gpu::testkit::backends().video_gpu.unwrap(),
            nth: 7,
            submitted: Default::default(),
            broken: Default::default(),
            healed: healed.clone(),
        };
        let backends = kt_engine::export::ExportBackends { video_gpu: Some(Arc::new(half)), ..Default::default() };
        let r = SurfaceRun { serial, backends, ..Default::default() }.export(sources());
        assert_eq!(r.said, Some((60, 0, String::new())), "serial {serial}");
        assert_eq!(healed.load(std::sync::atomic::Ordering::Relaxed), 1, "serial {serial}: composed again once");
        assert!(r.packets == whole.packets, "serial {serial}: the file differs");

        let flaky = sources()
            .into_iter()
            .map(|(m, inner)| (m, Box::new(FlakySource { inner, tries: Default::default() }) as Box<dyn MediaSource>))
            .collect();
        let r = SurfaceRun { serial, ..Default::default() }.export(flaky);
        assert_eq!(r.said, Some((60, 0, String::new())), "serial {serial}");
        assert!(r.packets == whole.packets, "serial {serial}: the file of failing reads differs");
    }
}

/// Test t4132 (D7): the tenth acquire of a surface fails: nine frames went by surface, it and the rest by
/// upload, in order, and the log says from which frame and why. A driver that refuses the export of a
/// surface before the first frame is said the same way.
#[test]
fn t4132_a_failure_midway() {
    if in_fake_driver("t4132_a_failure_midway", "").is_some() || !surface_child() {
        return;
    }
    let whole = SurfaceRun { off: true, ..Default::default() }.export(sources());
    for serial in [false, true] {
        // the proof's is the first
        let seam = kt_media::muxer::hw_seam::Seam { surface_fails: Some(11), ..Default::default() };
        let r = SurfaceRun { serial, seam, ..Default::default() }.export(sources());
        let (by_surface, by_upload, why) = r.said.unwrap();
        assert_eq!((by_surface, by_upload), (9, 51), "serial {serial}: {why}");
        assert!(why.starts_with("from frame 10: ") && why.contains("a surface refused by the seam"), "{why}");
        assert!(r.packets == whole.packets, "serial {serial}: the file differs");
    }
}

/// Test t3307 (device-decode-sources D6): a two-second project over a file the fake driver decodes is exported with
/// its pictures from the device, with the choice off, and with no room for any surface: the three files'
/// video packets are the same and whole, and the stage profile names the device's pictures in the first
/// and none in the others.
#[test]
fn t3307_an_exports_bytes_do_not_depend_on_where_its_sources_decode() {
    if let Some((_, log)) = in_fake_driver("t3307_an_exports_bytes_do_not_depend_on_where_its_sources_decode", "") {
        assert!(log.lines().any(|l| l.starts_with("decoded ")), "{log}");
        return;
    }
    if !surface_child() {
        return;
    }
    use kt_media::segment::SegmentCodec;
    use std::sync::atomic::Ordering::Relaxed;
    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("source.mkv");
    let codec = kt_media::segment::ffmpeg::FfmpegSegments { forced: Some("h264_vaapi".into()) };
    let mut w = match codec.writer(&source, 320, 180, 30) {
        Ok(w) => w,
        Err(e) => {
            println!("h264_vaapi: not in this FFmpeg build ({e})");
            return;
        }
    };
    for i in 0..60u32 {
        let rgba: Vec<u8> = (0..320 * 180u32).flat_map(|p| [(p % 320 + i * 5) as u8, (p / 320) as u8, (i * 3) as u8, 255]).collect();
        w.push(&rgba).unwrap();
    }
    w.finish().unwrap();
    let mut p = two_seconds();
    p.media[0].path = source.to_string_lossy().into();
    p.clips.retain(|c| c.kind == ClipKind::Video);
    p.validate().unwrap();
    let mut files = Vec::new();
    for (device, room, serial) in [(true, true, false), (false, true, false), (true, false, false), (true, true, true)] {
        kt_ffmpeg_choice(device, room);
        let open = |_: ()| -> Vec<(MediaId, Box<dyn MediaSource>)> {
            vec![(MediaId(1), kt_media::factory::open_source(&p.media[0].path, None, kt_media::factory::Purpose::Export).unwrap())]
        };
        let out = dir.path().join(format!("{device}-{room}-{serial}.mkv")).to_string_lossy().to_string();
        let profile = Arc::new(kt_engine::export::ExportProfile::default());
        let opts = ExportOptions {
            force_encoder: Some("libx264".into()),
            encoder_threads: Some(1),
            serial,
            profile: Some(profile.clone()),
            ..Default::default()
        };
        let stats = kt_engine::export_mp4_with_backends(
            &p,
            open(()),
            open(()),
            &out,
            None,
            &opts,
            &kt_gpu::testkit::backends(),
            &Arc::new(AtomicBool::new(false)),
            &Arc::new(AtomicBool::new(false)),
            |_| {},
        )
        .unwrap();
        assert_eq!((stats.video_frames, stats.announced_video, stats.missing_video_layers), (60, 60, 0));
        let (dev, cpu) = (profile.device_pictures.load(Relaxed), profile.processor_pictures.load(Relaxed));
        match device && room {
            true => assert!(dev >= 60 && cpu == 0 && profile.transfer_ns.load(Relaxed) > 0, "{dev} {cpu}"),
            false => assert!(dev == 0 && cpu >= 60, "{dev} {cpu}"),
        }
        let md5 = std::process::Command::new("ffmpeg")
            .args(["-v", "error", "-i", &out, "-map", "0:v", "-c", "copy", "-f", "framemd5", "-"])
            .output()
            .unwrap();
        assert!(md5.status.success() && md5.stdout.len() > 1000);
        files.push(md5.stdout);
    }
    assert!(files.iter().all(|f| *f == files[0]), "the files differ");
}

/// The person's choice, and whether a decoder's surfaces have room.
fn kt_ffmpeg_choice(device: bool, room: bool) {
    kt_media::ffmpeg::set_decode_device(device);
    kt_time::mem::set_surfaces_bound_for_tests((!room).then_some(0));
}

/// Test t3616 (export-into-surface D7): the way is left midway while the encoder keeps frames: what was handed out
/// goes back to the pool as the encoder lets it go, so the uploads, which take their surfaces from the same
/// pool, find them and the render ends whole.
#[test]
fn t3616_the_uploads_after_a_failure_find_their_surfaces() {
    if in_fake_driver("t3616_the_uploads_after_a_failure_find_their_surfaces", "").is_some() || !surface_child() {
        return;
    }
    let whole = SurfaceRun { off: true, ..Default::default() }.export(sources());
    for serial in [false, true] {
        let seam = kt_media::muxer::hw_seam::Seam { surfaces: Some(4), encoder_keeps: 3, surface_fails: Some(8), ..Default::default() };
        let r = SurfaceRun { serial, seam, ..Default::default() }.export(sources());
        let (by_surface, by_upload, why) = r.said.unwrap();
        assert!(by_surface > 0 && by_upload > 20 && why.contains("a surface refused by the seam"), "{by_surface} {by_upload} {why}");
        assert!(r.packets == whole.packets, "serial {serial}: the file differs");
    }
}

/// Test t3617 (export-into-surface D6): a driver gives a surface another memory at its first encode. Nothing says so but
/// where the memory lies: each surface is looked at again at its first reuse, the way is left there, and no
/// frame drawn into the former memory reaches the file.
#[test]
fn t3617_a_surface_the_driver_moved_is_not_drawn_into() {
    if in_fake_driver("t3617_a_surface_the_driver_moved_is_not_drawn_into", "encode-replace").is_some() || !surface_child() {
        return;
    }
    let whole = SurfaceRun { off: true, ..Default::default() }.export(sources());
    for serial in [false, true] {
        let r = SurfaceRun { serial, ..Default::default() }.export(sources());
        let (by_surface, by_upload, why) = r.said.unwrap();
        assert!((1..60).contains(&by_surface) && by_upload == 60 - by_surface, "{by_surface} {by_upload}");
        assert!(why.contains("the driver moves a surface when it encodes"), "{why}");
        assert!(r.packets == whole.packets, "serial {serial}: the file differs");
    }
}

/// An executor that refuses to draw the `nth` frame into a surface: the surface's own failure, or a device's error.
struct Refuses {
    inner: Arc<dyn kt_engine::VideoGpuExec>,
    nth: u64,
    unsupported: bool,
    submitted: std::sync::atomic::AtomicU64,
}

impl kt_engine::VideoGpuExec for Refuses {
    fn execute_into(&self, p: &kt_engine::FramePlan<'_>, out: &mut Vec<u8>) -> Result<bool, kt_engine::GpuExecError> {
        self.inner.execute_into(p, out)
    }
    fn execute_once(&self, p: &kt_engine::FramePlan<'_>, out: &mut Vec<u8>) -> Result<bool, kt_engine::GpuExecError> {
        self.inner.execute_once(p, out)
    }
    fn execute_once_yuv(
        &self,
        p: &kt_engine::FramePlan<'_>,
        l: &kt_engine::yuv::YuvLayout,
        out: &mut Vec<u8>,
    ) -> Result<bool, kt_engine::GpuExecError> {
        self.inner.execute_once_yuv(p, l, out)
    }
    fn info(&self) -> &kt_engine::GpuBackendInfo {
        self.inner.info()
    }
    fn readback_depth(&self, w: u32, h: u32) -> usize {
        self.inner.readback_depth(w, h)
    }
    fn readback_depth_yuv(&self, w: u32, h: u32, l: &kt_engine::yuv::YuvLayout) -> usize {
        // a ring shorter than the surfaces'
        self.inner.readback_depth_yuv(w, h, l).min(2)
    }
    fn submit(&self, p: &kt_engine::FramePlan<'_>) -> Result<u64, kt_engine::GpuExecError> {
        self.inner.submit(p)
    }
    fn submit_yuv(&self, p: &kt_engine::FramePlan<'_>, l: &kt_engine::yuv::YuvLayout) -> Result<u64, kt_engine::GpuExecError> {
        self.inner.submit_yuv(p, l)
    }
    fn done(&self, _: u64) -> bool {
        // a slow device: the ring fills
        false
    }
    fn collect(&self, t: u64, out: &mut Vec<u8>) -> Result<bool, kt_engine::GpuExecError> {
        self.inner.collect(t, out)
    }
    fn surface_depth(&self) -> usize {
        self.inner.surface_depth()
    }
    fn takes_surfaces(&self) -> Result<(), String> {
        self.inner.takes_surfaces()
    }
    fn surface_card(&self, node: &str) -> Result<String, String> {
        self.inner.surface_card(node)
    }
    fn import_surface(&self, d: &kt_engine::surface::DmaBuf) -> Result<kt_engine::surface::Imported, String> {
        self.inner.import_surface(d)
    }
    fn draw_surface(&self, rgba: &[u8], l: &kt_engine::yuv::YuvLayout, s: &kt_engine::surface::Imported) -> Result<(), kt_engine::GpuExecError> {
        self.inner.draw_surface(rgba, l, s)
    }
    fn submit_surface(
        &self,
        p: &kt_engine::FramePlan<'_>,
        l: &kt_engine::yuv::YuvLayout,
        s: &kt_engine::surface::Imported,
    ) -> Result<u64, kt_engine::GpuExecError> {
        if self.submitted.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1 == self.nth {
            return Err(match self.unsupported {
                true => kt_engine::GpuExecError::Unsupported("a surface of another kind".into()),
                false => kt_engine::GpuExecError::Validation("a foreign image".into()),
            });
        }
        self.inner.submit_surface(p, l, s)
    }
}

/// Test t3618 (export-into-surface D7): the device refuses to draw into a surface with seven frames in flight before it,
/// by its own words or by a validation error: the frame and the rest go by upload, in order, and the render
/// ends whole. A validation error of a surface is the surface's until the readback path fails too.
#[test]
fn t3618_a_refused_surface_leaves_the_way_and_not_the_render() {
    if in_fake_driver("t3618_a_refused_surface_leaves_the_way_and_not_the_render", "").is_some() || !surface_child() {
        return;
    }
    let whole = SurfaceRun { off: true, ..Default::default() }.export(sources());
    for (serial, unsupported) in [(false, false), (false, true), (true, false)] {
        let exec = Refuses {
            inner: kt_gpu::testkit::backends().video_gpu.unwrap(),
            nth: 12,
            unsupported,
            submitted: Default::default(),
        };
        let backends = kt_engine::export::ExportBackends { video_gpu: Some(Arc::new(exec)), ..Default::default() };
        let r = SurfaceRun { serial, backends, ..Default::default() }.export(sources());
        let (by_surface, by_upload, why) = r.said.unwrap();
        assert_eq!((by_surface, by_upload), (11, 49), "serial {serial}: {why}");
        assert!(why.starts_with("from frame 12: ") && (why.contains("a foreign image") || unsupported), "{why}");
        assert!(r.packets == whole.packets, "serial {serial}: the file differs");
    }
}
