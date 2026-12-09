//! Video segments of the preview's disk tier through our libav (render-cache-disk D2, the owner's
//! kkt-26.11.18b U4; disk-cache-during-play D2). t2986, t4528.
#![cfg(feature = "ffmpeg")]

use kt_media::segment::SegmentCodec;
use kt_media::segment::ffmpeg::FfmpegSegments;

const W: u32 = 320;
const H: u32 = 180;

/// A moving picture with edges and flat areas, as a composite has.
fn frame(i: u32) -> Vec<u8> {
    let mut v = Vec::with_capacity((W * H * 4) as usize);
    for y in 0..H {
        for x in 0..W {
            let r = ((x + i * 7) % 256) as u8;
            let g = if (x / 40 + y / 30 + i).is_multiple_of(2) { 40 } else { 210 };
            let b = ((y * 255) / H) as u8;
            v.extend_from_slice(&[r, g, b, 255]);
        }
    }
    v
}

/// Write six frames with `codec` into `path` and read them back out of order; the mean difference of each to the frame
/// written is under `tol`. `None` — the encoder does not open here.
fn round_trip(codec: &FfmpegSegments, path: &std::path::Path, tol: f64) -> Option<String> {
    let mut w = match codec.writer(path, W, H, 25) {
        Ok(w) => w,
        Err(e) => {
            eprintln!("{:?} does not open here: {e}", codec.forced);
            return None;
        }
    };
    let encoder = w.encoder().to_string();
    let t0 = std::time::Instant::now();
    for i in 0..6 {
        w.push(&frame(i)).unwrap();
    }
    let bytes = w.finish().unwrap();
    eprintln!("{encoder} {W}×{H}: {:.1} ms a frame written, {} bytes a frame", t0.elapsed().as_secs_f64() * 1e3 / 6.0, bytes / 6);
    assert!(bytes > 0 && bytes < 6 * (W * H * 4) as u64 / 4, "{encoder}: {bytes} bytes for six frames");
    let mut r = codec.reader(path, 25).unwrap();
    let mut out = Vec::new();
    for i in [3u32, 0, 5, 1, 4, 2] {
        r.frame(i, W, H, &mut out).unwrap();
        let want = frame(i);
        assert_eq!(out.len(), want.len());
        let diff: u64 = out.iter().zip(&want).map(|(a, b)| (*a as i32 - *b as i32).unsigned_abs() as u64).sum();
        let mean = diff as f64 / out.len() as f64;
        assert!(mean < tol, "{encoder} frame {i}: mean difference {mean:.2}");
    }
    Some(encoder)
}

/// Test t2986 (render-cache-disk D2, rewritten by disk-cache-during-play D2): on a machine with FFmpeg the default
/// cascade always writes — a hardware encoder where one opens, else the processor's (the owner's kkt-26.12.06 I2: the
/// preview is always encoded); a segment of every-frame keyframes is written in-process, names its encoder, and each
/// frame read back alone, in any order, is the frame written within the codec's tolerance.
#[test]
fn t2986_the_default_cascade_always_writes_a_segment() {
    if kt_ffmpeg::rescan().is_err() {
        eprintln!("t2986: no FFmpeg: skipped");
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let encoder = round_trip(&FfmpegSegments { forced: None }, &dir.path().join("seg.mkv"), 3.0).expect("the cascade wrote nothing");
    eprintln!("t2986: the cascade took {encoder}");
}

/// Test t4528 (disk-cache-during-play D2): the cascade's processor steps each write and read back within their
/// codec's tolerance — libx264 where the build has it, mpeg4 (in every libavcodec) at its finest quantiser — and the
/// segment names its encoder.
#[test]
fn t4528_the_processor_steps_of_the_cascade_write() {
    if kt_ffmpeg::rescan().is_err() {
        eprintln!("t4528: no FFmpeg: skipped");
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    if let Some(e) = round_trip(&FfmpegSegments { forced: Some("libx264".into()) }, &dir.path().join("x264.mkv"), 3.0) {
        assert_eq!(e, "libx264");
    }
    let e = round_trip(&FfmpegSegments { forced: Some("mpeg4".into()) }, &dir.path().join("mpeg4.mkv"), 6.0)
        .expect("mpeg4, which every libavcodec has, did not open");
    assert_eq!(e, "mpeg4");
}

/// Test t3615 (found-defects 981): a segment of any of the project's rates reads back each frame as the frame
/// of that number, the last of two hundred as the first. Matroska's whole milliseconds made 30 fps a
/// 30.3: each moment past the second came back as the one before it, and one earlier still every hundred.
#[test]
fn t3615_a_segment_reads_back_its_own_frames_at_every_rate() {
    if kt_ffmpeg::rescan().is_err() {
        eprintln!("t3615: no FFmpeg: skipped");
        return;
    }
    const N: u32 = 200;
    let dir = tempfile::tempdir().unwrap();
    let codec = FfmpegSegments { forced: Some("libx264".into()) };
    // flat pictures, each far from its neighbours
    let level = |i: u32| (30 + (i * 37) % 200) as u8;
    for fps in [24u32, 25, 30, 48, 50, 60] {
        let path = dir.path().join(format!("{fps}.mkv"));
        let Ok(mut w) = codec.writer(&path, 64, 36, fps) else {
            eprintln!("t3615: this FFmpeg has no libx264: skipped");
            return;
        };
        for i in 0..N {
            w.push(&[level(i), level(i), level(i), 255].repeat(64 * 36)).unwrap();
        }
        w.finish().unwrap();
        let mut r = codec.reader(&path, fps).unwrap();
        let mut out = Vec::new();
        for i in (0..6).chain([50, 99, 100, 101, 150, N - 3, N - 2, N - 1, 7, 2]) {
            r.frame(i, 64, 36, &mut out).unwrap();
            assert!(out[0].abs_diff(level(i)) <= 4, "{fps} fps, frame {i}: {} for {}", out[0], level(i));
        }
        // and the file says its rate to every other reader
        let src = kt_media::ffmpeg::FfmpegSource::open(&path.to_string_lossy()).unwrap();
        use kt_media::MediaSource;
        assert_eq!(src.info().fps, Some((fps, 1)), "{fps} fps: the rate in the file");
    }
}

/// The frames of a segment as the processor decodes them: the reference of t3129.
fn software_frames(path: &std::path::Path, n: u32) -> Vec<Vec<u8>> {
    use kt_media::MediaSource;
    let mut src = kt_media::ffmpeg::FfmpegSource::open(&path.to_string_lossy()).unwrap();
    assert!(matches!(src.video_decode(), kt_ffmpeg::VideoDecode::Software(_)), "the plain open decodes on the processor");
    (0..n)
        .map(|i| {
            let f = src
                .read_video_frame(kt_time::Tick(i as i64 * 3600), Some(kt_media::Quality { width: W, height: H }))
                .unwrap();
            f.rgba[..(W * H * 4) as usize].to_vec()
        })
        .collect()
}

/// Test t3129 (hw-segment-decode, found-defects 775): a segment is read by the machine's hardware
/// decoder, the processor only where none opens. Here (no render node, or the machine's own) the
/// reader names what decodes and reads every frame; on the fake VA driver of `fixtures/fake_va` (a
/// child process: libva reads the driver from the environment at load) a segment its encoder wrote
/// decodes on the device — through the real libva and FFmpeg — to the frame written within the RGB →
/// 4:2:0 → RGB round trip and to the processor's decode, byte for byte, out of order, and the driver counts the pictures it decoded.
#[test]
fn t3129_segments_decode_on_the_device_the_processor_only_without_one() {
    if kt_ffmpeg::rescan().is_err() {
        eprintln!("t3129: no FFmpeg: skipped");
        return;
    }
    if std::env::var("KT_T3129_CHILD").is_ok() {
        return t3129_child();
    }
    let dir = tempfile::tempdir().unwrap();
    // this machine: a processor-written segment, whatever decodes it says so and reads it all
    let codec = FfmpegSegments { forced: Some("libx264".into()) };
    let path = dir.path().join("seg.mkv");
    if let Ok(mut w) = codec.writer(&path, W, H, 25) {
        for i in 0..4 {
            w.push(&frame(i)).unwrap();
        }
        w.finish().unwrap();
        let mut r = codec.reader(&path, 25).unwrap();
        let want = software_frames(&path, 4);
        match r.decoder() {
            Ok(d) => eprintln!("t3129: this machine decodes on {d}"),
            Err(why) => {
                if cfg!(target_os = "linux") {
                    assert!(why.contains("VAAPI"), "the processor's reason names the device it looked for: {why}");
                }
                // the D3D11VA path (found-defects 775): under wine and on a Windows without the
                // device the reason names it too
                if cfg!(windows) {
                    assert!(why.contains("D3D11VA"), "the processor's reason names the device it looked for: {why}");
                }
                // the proof on a Windows machine with a graphics card is opt-in and loud, as t963's
                // VAAPI one: wine and the CI runner have no D3D11 video decode, so only this proves the
                // device's path (found-defects 775)
                assert!(
                    std::env::var("KT_EXPECT_HW").as_deref() != Ok("d3d11va"),
                    "KT_EXPECT_HW=d3d11va, and the segment decodes on the processor: {why}"
                );
                eprintln!("t3129: this machine decodes on the processor: {why}");
            }
        }
        let mut out = Vec::new();
        for i in [2u32, 0, 3, 1] {
            r.frame(i, W, H, &mut out).unwrap();
            let d = out.iter().zip(&want[i as usize]).map(|(a, b)| (*a as i32 - *b as i32).unsigned_abs() as u64).sum::<u64>();
            assert!(d as f64 / out.len() as f64 <= 1.0, "frame {i} differs from the processor's decode by {d}");
        }
    }
    // the fake driver: the device's path end to end
    if !cfg!(target_os = "linux") {
        return;
    }
    // asked of the FFmpeg before the child, not read from its output (found-defects 1186)
    if !kt_media::muxer::encoder_built("h264_vaapi") {
        eprintln!("t3129 skipped: this FFmpeg has no h264_vaapi");
        return;
    }
    let driver = dir.path().join("ktfake_drv_video.so");
    let source = concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures/fake_va/ktfake_drv_video.c");
    let built = ["cc", "clang"].iter().any(|cc| {
        std::process::Command::new(cc)
            .args(["-shared", "-fPIC", "-O1", "-w", "-o"])
            .arg(&driver)
            .arg(source)
            .status()
            .is_ok_and(|s| s.success())
    });
    assert!(built, "no C compiler built the fake driver");
    let node = dir.path().join("renderD128");
    std::fs::write(&node, b"a regular file").unwrap();
    let log = dir.path().join("fake.log");
    let out = std::process::Command::new(std::env::current_exe().unwrap())
        .args(["t3129_segments_decode_on_the_device_the_processor_only_without_one", "--exact", "--nocapture"])
        .env("KT_T3129_CHILD", dir.path())
        .env("KINETREN_VAAPI_DEVICE", &node)
        .env("LD_PRELOAD", &driver)
        .env("LIBVA_DRIVERS_PATH", dir.path())
        .env("LIBVA_DRIVER_NAME", "ktfake")
        .env("KT_FAKE_VA_LOG", &log)
        .output()
        .unwrap();
    let all = format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
    if all.contains("t3129-child: no h264_vaapi") {
        eprintln!("t3129: this FFmpeg has no h264_vaapi: the device's path is skipped");
        return;
    }
    assert!(out.status.success(), "{all}");
    assert!(all.contains("t3129-child: ok"), "the child did not run: {all}");
    let log = std::fs::read_to_string(&log).unwrap_or_default();
    let decoded: u64 = log
        .lines()
        .filter_map(|l| l.strip_prefix("decoded "))
        .filter_map(|n| n.trim().parse::<u64>().ok())
        .sum();
    assert!(decoded >= 4, "the driver decoded {decoded} pictures (log: {log:?}); {all}");
    eprintln!("t3129: the fake device decoded {decoded} pictures");
}

/// The child of t3129, on the fake driver.
fn t3129_child() {
    let dir = std::path::PathBuf::from(std::env::var("KT_T3129_CHILD").unwrap());
    // room for the device's surfaces whatever memory is free (found-defects 1038)
    kt_time::mem::set_surfaces_bound_for_tests(Some(256 << 20));
    let codec = FfmpegSegments { forced: Some("h264_vaapi".into()) };
    let path = dir.join("hw.mkv");
    let mut w = match codec.writer(&path, W, H, 25) {
        Ok(w) => w,
        Err(e) => {
            println!("t3129-child: no h264_vaapi ({e})");
            return;
        }
    };
    for i in 0..4 {
        w.push(&frame(i)).unwrap();
    }
    w.finish().unwrap();
    let want = software_frames(&path, 4);
    let mut r = codec.reader(&path, 25).unwrap();
    let on = r.decoder().unwrap_or_else(|why| panic!("the segment decodes on the processor: {why}"));
    assert!(on.starts_with("vaapi "), "{on}");
    let mut out = Vec::new();
    for i in [3u32, 1, 0, 2, 3, 1] {
        r.frame(i, W, H, &mut out).unwrap();
        // the device's picture is laid out as the processor's (device-decode-sources D1): the same bytes; the
        // lossless I_PCM keeps both at the RGB → 4:2:0 → RGB round trip of the frame written (t1556)
        let mean = |a: &[u8], b: &[u8]| {
            a.iter().zip(b).map(|(x, y)| (*x as i32 - *y as i32).unsigned_abs() as f64).sum::<f64>() / a.len() as f64
        };
        let to_written = mean(&out, &frame(i));
        let sw_to_written = mean(&want[i as usize], &frame(i));
        println!("t3129-child: frame {i}: {to_written:.3} from the written ({sw_to_written:.3} the processor's)");
        assert!(out == want[i as usize], "frame {i}: the device's decode is not the processor's");
        assert!(to_written <= 3.0, "frame {i}: the device's decode is {to_written:.3} from the frame written");
    }
    assert_eq!(r.decoder(), Ok(on.clone()), "every picture came from the device");
    println!("t3129-child: ok on {on}");
}

// ---- sources on the device (device-decode-sources) ----------------------------------------------

const DEVICE_CHILD: &str = "KT_DEVICE_CHILD";

/// Run `test` again in a child on the fake VA driver, with `env`; its output and the driver's log. `None` — this
/// is the child, or the machine cannot run it.
fn on_fake_device(test: &str, env: &[(&str, &str)]) -> Option<(String, String)> {
    if std::env::var(DEVICE_CHILD).is_ok() {
        // room for the device's surfaces whatever memory is free (found-defects 1038): the bound is a quarter of what is
        // available when a decoder opens, and a loaded machine refused the device for the test's reason, not its own; a
        // test of the bound sets its own after this
        kt_time::mem::set_surfaces_bound_for_tests(Some(256 << 20));
        return None;
    }
    if !cfg!(target_os = "linux") || kt_ffmpeg::rescan().is_err() {
        eprintln!("{test} skipped: needs FFmpeg on Linux");
        return None;
    }
    // asked of the FFmpeg before the child, not read from its output (found-defects 1186)
    if !kt_media::muxer::encoder_built("h264_vaapi") {
        eprintln!("{test} skipped: this FFmpeg has no h264_vaapi");
        return None;
    }
    let dir = tempfile::tempdir().unwrap();
    let driver = dir.path().join("ktfake_drv_video.so");
    let source = concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures/fake_va/ktfake_drv_video.c");
    let built = ["cc", "clang"].iter().any(|cc| {
        std::process::Command::new(cc)
            .args(["-shared", "-fPIC", "-O1", "-w", "-o"])
            .arg(&driver)
            .arg(source)
            .status()
            .is_ok_and(|s| s.success())
    });
    assert!(built, "no C compiler built the fake driver");
    let node = dir.path().join("renderD128");
    std::fs::write(&node, b"a regular file").unwrap();
    let log = dir.path().join("fake.log");
    let out = std::process::Command::new(std::env::current_exe().unwrap())
        .args([test, "--exact", "--nocapture"])
        .env(DEVICE_CHILD, dir.path())
        .env("KINETREN_VAAPI_DEVICE", &node)
        .env("LD_PRELOAD", &driver)
        .env("LIBVA_DRIVERS_PATH", dir.path())
        .env("LIBVA_DRIVER_NAME", "ktfake")
        .env("KT_FAKE_VA_LOG", &log)
        .envs(env.iter().copied())
        .output()
        .unwrap();
    let all = format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
    if all.contains("device-child: no h264_vaapi") {
        eprintln!("{test} skipped: this FFmpeg has no h264_vaapi");
        return None;
    }
    assert!(out.status.success(), "{all}");
    Some((all, std::fs::read_to_string(&log).unwrap_or_default()))
}

/// A child's file of `n` frames by the fake driver's encoder; `None` — this is not a child, or it has none.
fn device_file(name: &str, n: u32) -> Option<std::path::PathBuf> {
    let dir = std::env::var(DEVICE_CHILD).ok()?;
    let path = std::path::Path::new(&dir).join(name);
    let codec = FfmpegSegments { forced: Some("h264_vaapi".into()) };
    let mut w = match codec.writer(&path, W, H, 25) {
        Ok(w) => w,
        Err(e) => {
            println!("device-child: no h264_vaapi ({e})");
            return None;
        }
    };
    for i in 0..n {
        w.push(&frame(i)).unwrap();
    }
    w.finish().unwrap();
    Some(path)
}

fn at(i: u32) -> kt_time::Tick {
    kt_time::Tick(i as i64 * 3600 + 1800)
}

fn software(path: &std::path::Path) -> kt_media::ffmpeg::FfmpegSource {
    let s = kt_media::ffmpeg::FfmpegSource::open(&path.to_string_lossy()).unwrap();
    assert!(matches!(s.video_decode(), kt_ffmpeg::VideoDecode::Software(_)));
    s
}

fn on_device(path: &std::path::Path) -> kt_media::ffmpeg::FfmpegSource {
    kt_media::ffmpeg::FfmpegSource::open_hw(&path.to_string_lossy()).unwrap()
}

fn read(s: &mut kt_media::ffmpeg::FfmpegSource, i: u32, q: Option<kt_media::Quality>) -> Vec<u8> {
    use kt_media::MediaSource;
    s.read_video_frame(at(i), q).unwrap().rgba.to_vec()
}

/// Test t3300 (device-decode-sources D1): a file of the fake driver's encoder is read out of order at full size, at
/// a decode step and in a span at two sizes, on the device and on the processor: every RGBA frame is the
/// same, byte for byte, and each source names what decodes it.
#[test]
fn t3300_the_device_decode_equals_the_processors() {
    if on_fake_device("t3300_the_device_decode_equals_the_processors", &[]).is_some() {
        return;
    }
    let Some(path) = device_file("a.mkv", 12) else { return };
    use kt_media::{MediaSource, Quality};
    let (mut dev, mut cpu) = (on_device(&path), software(&path));
    let on = dev.video_decode();
    assert!(matches!(&on, kt_ffmpeg::VideoDecode::Hardware(d) if d.starts_with("vaapi ")), "{on:?}");
    for q in [None, Some(Quality { width: 160, height: 90 }), Some(Quality { width: W, height: H })] {
        for i in [7u32, 2, 3, 11, 0, 6, 5] {
            assert!(read(&mut dev, i, q) == read(&mut cpu, i, q), "frame {i} at {q:?}");
        }
    }
    let keys: Vec<_> = (1..9).flat_map(|i| [(160, 90), (W, H)].map(|(width, height)| (at(i), Quality { width, height }))).collect();
    let span = |s: &mut kt_media::ffmpeg::FfmpegSource| {
        let mut out = Vec::new();
        s.read_video_span_qualities(&keys, &mut |k, q, f| out.push((k, q, f.rgba.to_vec()))).unwrap();
        out
    };
    let (a, b) = (span(&mut dev), span(&mut cpu));
    assert_eq!(a.len(), keys.len());
    assert!(a == b, "the span");
    assert_eq!(dev.video_decode(), on, "every picture came from the device");
    assert!(dev.device_pictures().0 >= 12 && cpu.device_pictures().0 == 0);
}

/// Test t3807 (hdr-sources-to-sdr D7): the same file tagged PQ and HLG is mapped from the device's pictures as it is
/// from the processor's, byte for byte.
#[test]
fn t3807_the_device_maps_as_the_processor_does() {
    if on_fake_device("t3807_the_device_maps_as_the_processor_does", &[]).is_some() {
        return;
    }
    let Some(path) = device_file("a.mkv", 6) else { return };
    use kt_media::{MediaSource, Quality};
    for (transfer, said) in [(16, "HDR PQ → SDR, peak 1000 (not stated)"), (18, "HDR HLG → SDR")] {
        let tagged = path.with_file_name(format!("t{transfer}.mkv"));
        let bsf = format!("h264_metadata=colour_primaries=9:transfer_characteristics={transfer}:matrix_coefficients=9");
        let st = std::process::Command::new("ffmpeg")
            .env_remove("LD_PRELOAD")
            .args(["-v", "error", "-y", "-i"])
            .arg(&path)
            .args(["-c", "copy", "-bsf:v", &bsf])
            .arg(&tagged)
            .status()
            .unwrap();
        assert!(st.success());
        let (mut dev, mut cpu) = (on_device(&tagged), software(&tagged));
        assert_eq!(cpu.colour().unwrap().said(), said);
        for q in [None, Some(Quality { width: 160, height: 90 })] {
            for i in [4u32, 1, 2, 5] {
                let (a, b) = (read(&mut dev, i, q), read(&mut cpu, i, q));
                assert!(a == b, "frame {i} at {q:?}");
            }
        }
        assert!(matches!(dev.video_decode(), kt_ffmpeg::VideoDecode::Hardware(_)), "{:?}", dev.video_decode());
        assert!(read(&mut cpu, 2, None) != read(&mut software(&path), 2, None), "it was not mapped");
    }
}

/// Test t3303 (D2): a driver whose decode changes one sample of a picture is caught by the proof: every decoder of
/// the file decodes on the processor, the report names it, and the frames are the processor's.
#[test]
fn t3303_a_device_whose_samples_differ_is_not_used() {
    if on_fake_device("t3303_a_device_whose_samples_differ_is_not_used", &[("KT_FAKE_VA", "perturb")]).is_some() {
        return;
    }
    let Some(path) = device_file("a.mkv", 6) else { return };
    let mut cpu = software(&path);
    // the second source asks no proof again: the verdict stands for the file
    for _ in 0..2 {
        let mut dev = on_device(&path);
        let kt_ffmpeg::VideoDecode::Software(why) = dev.video_decode() else { panic!("{:?}", dev.video_decode()) };
        assert!(why.contains("the device's samples differ from the standard's (first keyframe, 1 bytes)"), "{why}");
        for i in [3u32, 0, 5] {
            assert!(read(&mut dev, i, None) == read(&mut cpu, i, None), "frame {i}");
        }
        assert_eq!(dev.device_pictures().0, 0);
    }
    // the same name, another file: proven anew
    std::fs::remove_file(&path).unwrap();
    device_file("a.mkv", 7).unwrap();
    assert!(matches!(on_device(&path).video_decode(), kt_ffmpeg::VideoDecode::Software(_)));
}

/// Test t3304 (D3): four sources on four threads, two decoders each, through one device: the driver counts one
/// display for the decoders, every decoder is on it, and every frame is the processor's.
#[test]
fn t3304_four_threads_share_one_device() {
    if let Some((_, log)) = on_fake_device("t3304_four_threads_share_one_device", &[]) {
        // the four files' encoders each open a display of their own, the decoders one
        assert_eq!(log.lines().filter(|l| *l == "display").count(), 4 + 1, "{log}");
        assert!(log.lines().filter(|l| l.starts_with("decoded ")).count() > 4, "{log}");
        return;
    }
    let files: Vec<_> = (0..4).map_while(|k| device_file(&format!("{k}.mkv"), 40)).collect();
    if files.len() < 4 {
        return;
    }
    std::thread::scope(|s| {
        for path in &files {
            s.spawn(move || {
                let (mut dev, mut cpu) = (on_device(path), software(path));
                // two places of the file, the second behind the first: a decoder for each
                use kt_media::MediaSource;
                for keys in [(30..38).map(at).collect::<Vec<_>>(), (0..8).map(at).collect()] {
                    let (mut got, mut want) = (Vec::new(), Vec::new());
                    dev.read_video_span(&keys, None, &mut |k, f| got.push((k, f.rgba.to_vec()))).unwrap();
                    cpu.read_video_span(&keys, None, &mut |k, f| want.push((k, f.rgba.to_vec()))).unwrap();
                    assert!(got == want && got.len() == 8);
                }
                assert_eq!(dev.decoder_list().len(), 2);
                for i in [35u32, 1, 36, 2, 37, 3] {
                    assert!(read(&mut dev, i, None) == read(&mut cpu, i, None), "frame {i}");
                }
                assert!(matches!(dev.video_decode(), kt_ffmpeg::VideoDecode::Hardware(_)), "{:?}", dev.video_decode());
            });
        }
    });
}

/// Test t3306 (D6): the device fails at a decoder's tenth picture: the read completes, every frame is the
/// processor's, the decoder was opened again once, the report names the fault, and the next source of the
/// file does not ask the device.
#[test]
fn t3306_a_device_that_faults_hands_over_to_the_processor() {
    if on_fake_device("t3306_a_device_that_faults_hands_over_to_the_processor", &[("KT_FAKE_VA_FAIL_AT", "10")]).is_some() {
        return;
    }
    let Some(path) = device_file("a.mkv", 24) else { return };
    let (mut dev, mut cpu) = (on_device(&path), software(&path));
    assert!(matches!(dev.video_decode(), kt_ffmpeg::VideoDecode::Hardware(_)), "{:?}", dev.video_decode());
    for i in 0..24 {
        assert!(read(&mut dev, i, None) == read(&mut cpu, i, None), "frame {i}");
    }
    let kt_ffmpeg::VideoDecode::Software(why) = dev.video_decode() else { panic!("still on the device") };
    assert!(why.starts_with("vaapi "), "{why}");
    assert_eq!(dev.decode_debug_stats().0, cpu.decode_debug_stats().0 + 1, "opened again once");
    assert!(dev.device_pictures().0 >= 8, "{:?}", dev.device_pictures());
    let next = on_device(&path).video_decode();
    assert_eq!(next, kt_ffmpeg::VideoDecode::Software(why), "the file's verdict");
    // a copy's reading in order meets each picture once
    let mut all = Vec::new();
    let again = device_file("b.mkv", 24).unwrap();
    let mut src = kt_ffmpeg::Source::open_hw(&again.to_string_lossy(), None, 77).unwrap();
    while let Some((pts, _)) = src.next_video(W, H).unwrap() {
        all.push(pts);
    }
    assert_eq!(all.len(), 24);
    assert!(all.windows(2).all(|w| w[0] < w[1]), "{all:?}");
}

fn is_device(d: &kt_ffmpeg::VideoDecode) -> bool {
    matches!(d, kt_ffmpeg::VideoDecode::Hardware(_))
}

/// Test t3305 (D4, found-defects 1064): the bound holds two decoders' surfaces and not a third's, which decodes on
/// the processor and says what it lacked; the kinds survive a reopen and a render's claim, and once another
/// source's decoders go the third takes the device at its next reopen. Every frame is the processor's, and
/// the ledger ends at nothing. A source's later decoder opens under the source's own settings.
#[test]
fn t3305_a_pool_that_does_not_fit_decodes_on_the_processor() {
    if on_fake_device("t3305_a_pool_that_does_not_fit_decodes_on_the_processor", &[]).is_some() {
        return;
    }
    use kt_media::MediaSource;
    use kt_time::mem::{Tenant, set_surfaces_bound_for_tests, snapshot};
    let Some(path) = device_file("a.mkv", 60) else { return };
    let used = || snapshot().used(Tenant::Surfaces);
    let mut cpu = software(&path);
    assert_eq!(used(), 0);
    let mut a = on_device(&path);
    let pool = used();
    assert!(pool > 0, "a decoder on the device is in the ledger");
    set_surfaces_bound_for_tests(Some(2 * pool + pool / 2));
    // two places of the file, the second behind the first: two decoders
    let two_places = |s: &mut kt_media::ffmpeg::FfmpegSource| {
        for keys in [(40..45).map(at).collect::<Vec<_>>(), (0..5).map(at).collect()] {
            s.read_video_span(&keys, None, &mut |_, _| {}).unwrap();
        }
    };
    two_places(&mut a);
    assert!(a.decoder_list().len() == 2 && a.decoder_list().iter().all(|d| is_device(&d.1)), "{:?}", a.decoder_list());
    assert_eq!(used(), 2 * pool);
    let mut c = on_device(&path);
    let kt_ffmpeg::VideoDecode::Software(why) = c.video_decode() else { panic!("a third pool") };
    assert!(why.starts_with("no room for its surfaces ("), "{why}");
    // a claim changes nothing, and a backward seek reopens each as it was
    let claim = kt_time::mem::claim();
    for i in [50u32, 3, 47, 1] {
        assert!(read(&mut a, i, None) == read(&mut cpu, i, None), "frame {i}");
        assert!(read(&mut c, i, None) == read(&mut cpu, i, None), "frame {i}");
    }
    // (more decoders the reads asked for found no room either)
    assert!(a.decoder_list()[..2].iter().all(|d| is_device(&d.1)) && a.decoder_list()[2..].iter().all(|d| !is_device(&d.1)));
    assert_eq!(used(), 2 * pool);
    assert!(c.decoder_list().iter().all(|d| !is_device(&d.1)));
    drop(claim);
    drop(a);
    for i in [30u32, 2] {
        assert!(read(&mut c, i, None) == read(&mut cpu, i, None), "frame {i}");
    }
    assert!(c.decoder_list().iter().any(|d| is_device(&d.1)), "room again: {:?}", c.decoder_list());
    drop(c);
    assert_eq!(used(), 0);
    // a render's settings, its second decoder opened by another thread outside their scope
    let render = kt_ffmpeg::DecodeSettings { decode_threads: 3, rgba_threads: 1, device: false, claim: true };
    let open = || kt_media::ffmpeg::FfmpegSource::open_for_device(&path.to_string_lossy(), None).unwrap();
    let mut r = kt_ffmpeg::with_decode_settings(render, open);
    std::thread::scope(|s| {
        s.spawn(|| two_places(&mut r));
    });
    let list = r.decoder_list();
    assert_eq!(list.len(), 2);
    assert!(list.iter().all(|(t, d)| t == "3" && *d == kt_ffmpeg::VideoDecode::Software("off in Settings".into())), "{list:?}");
}

/// Test t3620 (D6): the device fails at the first picture after a jump back: the processor starts from where the
/// jump went, not from the file's beginning.
#[test]
fn t3620_a_device_lost_after_a_jump_goes_on_from_the_jump() {
    if on_fake_device("t3620_a_device_lost_after_a_jump_goes_on_from_the_jump", &[("KT_FAKE_VA_REFUSE_FROM", "3")]).is_some() {
        return;
    }
    let Some(path) = device_file("a.mkv", 300) else { return };
    // the proof's decoder, the one that reads 280, the one that reads 250
    let (mut dev, mut cpu) = (on_device(&path), software(&path));
    for i in [280u32, 250] {
        assert!(read(&mut dev, i, None) == read(&mut cpu, i, None), "frame {i}");
    }
    assert!(dev.decoder_list().iter().any(|d| !is_device(&d.1)), "the device did not fail: {:?}", dev.decoder_list());
    let (_, n) = dev.decode_debug_stats();
    assert!(n < 20, "{n} pictures decoded for two");
}

/// Test t3622 (D2): where no throwaway process meets the driver first, a mark lies on the disk while a flavour is
/// tried: a run that ends there leaves it, one that lives removes it.
#[test]
fn t3622_a_run_that_ends_in_the_first_proof_leaves_its_mark() {
    const NAME: &str = "t3622_a_run_that_ends_in_the_first_proof_leaves_its_mark";
    if on_fake_device(NAME, &[]).is_some() {
        return;
    }
    if let Ok(file) = std::env::var("KT_T3622") {
        kt_ffmpeg::set_decode_mark(Some(std::path::Path::new(&file).with_file_name("marks")));
        on_device(std::path::Path::new(&file));
        unreachable!("the driver ends the process");
    }
    let Some(path) = device_file("a.mkv", 4) else { return };
    let mark = path.with_file_name("marks");
    let out = std::process::Command::new(std::env::current_exe().unwrap())
        .args([NAME, "--exact", "--nocapture"])
        .env("KT_T3622", &path)
        .env("KT_FAKE_VA", "decode-abort")
        .output()
        .unwrap();
    assert!(out.status.code().is_none(), "the driver did not end it: {:?}", out.status);
    // a run that lives holds its own
    std::fs::write(mark.join("other"), "held").unwrap();
    let held = std::fs::File::options().write(true).open(mark.join("other")).unwrap();
    held.try_lock().unwrap();
    let said = kt_ffmpeg::take_decode_marks(&mark);
    assert!(said.len() == 1 && said[0].starts_with("vaapi ") && said[0].contains("codec "), "{said:?}");
    assert!(kt_ffmpeg::take_decode_marks(&mark).is_empty(), "told once");
    drop(held);
    assert_eq!(kt_ffmpeg::take_decode_marks(&mark), ["held"]);
    kt_ffmpeg::set_decode_mark(Some(mark.clone()));
    assert!(is_device(&on_device(&path).video_decode()));
    assert_eq!(std::fs::read_dir(&mark).unwrap().count(), 0, "a proof that ended leaves none");
}

/// Test t3623 (D4): previews that hold the bound do not keep a render from the device, and one that gives its
/// surfaces back reads on, the device's again at its next seek if there is room.
#[test]
fn t3623_a_render_has_room_of_its_own_and_a_resting_preview_gives_back() {
    if on_fake_device("t3623_a_render_has_room_of_its_own_and_a_resting_preview_gives_back", &[]).is_some() {
        return;
    }
    use kt_media::MediaSource;
    use kt_time::mem::{Tenant, set_surfaces_bound_for_tests, snapshot, surfaces_wanted};
    let Some(path) = device_file("a.mkv", 40) else { return };
    let used = || snapshot().used(Tenant::Surfaces);
    let mut cpu = software(&path);
    let mut a = on_device(&path);
    let pool = used();
    set_surfaces_bound_for_tests(Some(pool + pool / 2));
    let before = surfaces_wanted();
    let mut b = on_device(&path);
    assert!(!is_device(&b.video_decode()), "the scene: room for a second preview");
    assert!(surfaces_wanted() > before, "a refusal is heard");
    let render = kt_ffmpeg::DecodeSettings { decode_threads: 1, rgba_threads: 1, device: true, claim: true };
    let mut r = kt_ffmpeg::with_decode_settings(render, || on_device(&path));
    assert!(is_device(&r.video_decode()), "{:?}", r.video_decode());
    assert!(read(&mut r, 5, None) == read(&mut cpu, 5, None));
    // its later decoder and its reopens are the render's too
    assert!(read(&mut r, 30, None) == read(&mut cpu, 30, None));
    assert!(read(&mut r, 2, None) == read(&mut cpu, 2, None));
    assert!(is_device(&r.decoder_list()[0].1), "{:?}", r.decoder_list());
    let before = used();
    assert!(read(&mut a, 20, None) == read(&mut cpu, 20, None));
    a.rest();
    assert!(used() < before && !is_device(&a.video_decode()));
    assert!(read(&mut b, 9, None) == read(&mut cpu, 9, None));
    for i in [30u32, 21, 22] {
        assert!(read(&mut b, i, None) == read(&mut cpu, i, None), "frame {i}");
        assert!(read(&mut a, i, None) == read(&mut cpu, i, None), "frame {i}");
    }
    let on = [&a, &b].iter().filter(|s| s.decoder_list().iter().any(|d| is_device(&d.1))).count();
    assert!(on >= 1, "whose room it is, it is taken: {:?} {:?}", a.decoder_list(), b.decoder_list());
    drop((a, b, r));
    assert_eq!(used(), 0);
}

/// Test t3626 (D2): segments of one encoder at one size are proven once, not each on its way to the screen.
#[test]
fn t3626_segments_of_one_coding_are_proven_once() {
    if let Some((_, log)) = on_fake_device("t3626_segments_of_one_coding_are_proven_once", &[]) {
        assert_eq!(log.lines().filter(|l| *l == "decoded 1").count(), 1, "one proof: {log}");
        return;
    }
    let codec = FfmpegSegments { forced: Some("h264_vaapi".into()) };
    for k in 0..3 {
        let Some(path) = device_file(&format!("{k}.mkv"), 6) else { return };
        let mut r = codec.reader(&path, 25).unwrap();
        let mut out = Vec::new();
        for i in 0..4 {
            r.frame(i, W, H, &mut out).unwrap();
        }
        assert!(r.decoder().is_ok(), "{:?}", r.decoder());
    }
}

/// Test t3630 (D2): a device whose samples differ is found by one segment for all of its coding.
#[test]
fn t3630_a_device_that_differs_is_found_once_for_a_coding() {
    if let Some((_, log)) = on_fake_device("t3630_a_device_that_differs_is_found_once_for_a_coding", &[("KT_FAKE_VA", "perturb")]) {
        assert_eq!(log.lines().filter(|l| *l == "decoded 1").count(), 1, "one proof: {log}");
        return;
    }
    let (Some(a), Some(b)) = (device_file("a.mkv", 4), device_file("b.mkv", 4)) else { return };
    for p in [&a, &b] {
        let s = kt_media::ffmpeg::FfmpegSource::open_segment(&p.to_string_lossy()).unwrap();
        assert!(matches!(s.video_decode(), kt_ffmpeg::VideoDecode::Software(why) if why.contains("samples differ")));
    }
}

/// Test t3629 (D2): a segment the device fails at is refused itself; the others of its coding stay the card's.
#[test]
fn t3629_a_segments_fault_is_its_own() {
    // the process's third decoder: the proof's, the first segment's, the second's
    if on_fake_device("t3629_a_segments_fault_is_its_own", &[("KT_FAKE_VA_REFUSE_AT", "3")]).is_some() {
        return;
    }
    let (Some(a), Some(b)) = (device_file("a.mkv", 6), device_file("b.mkv", 6)) else { return };
    let seg = |p: &std::path::Path| kt_media::ffmpeg::FfmpegSource::open_segment(&p.to_string_lossy()).unwrap();
    let read_on = |p: &std::path::Path| {
        let mut s = seg(p);
        let mut cpu = software(p);
        for i in 0..6 {
            assert!(read(&mut s, i, None) == read(&mut cpu, i, None), "frame {i}");
        }
        is_device(&s.video_decode())
    };
    let first = read_on(&a);
    let faulted = if first { b.clone() } else { a.clone() };
    let faulted_on = if first { read_on(&b) } else { false };
    assert!(!faulted_on, "the scene: the driver failed at no decoder");
    assert!(!is_device(&seg(&faulted).video_decode()), "the file's refusal stands");
    let other = if first { &a } else { &b };
    assert!(is_device(&seg(other).video_decode()), "the other's coding is proven still");
}

/// Test t3309 (D3, D9): who opens on the device: the preview's and the export's sources, once a picture is read;
/// one opened for facts, or for sound alone, does not. With no render node each says the processor and why.
/// And t4102 (D6): every opener goes through the one factory call, the render window's with the packet index.
#[test]
fn t3309_who_opens_on_the_device() {
    if let Some((_, log)) = on_fake_device("t3309_who_opens_on_the_device", &[]) {
        assert!(log.lines().any(|l| l.starts_with("decoded ")), "{log}");
        return;
    }
    use kt_media::factory::{Purpose, open_source};
    let no_node = std::env::var(DEVICE_CHILD).is_err();
    let dir = tempfile::tempdir().unwrap();
    let path = if no_node {
        if kt_ffmpeg::rescan().is_err() {
            return;
        }
        let p = dir.path().join("a.mkv");
        let Ok(mut w) = (FfmpegSegments { forced: Some("libx264".into()) }).writer(&p, W, H, 25) else { return };
        (0..4).for_each(|i| w.push(&frame(i)).unwrap());
        w.finish().unwrap();
        p
    } else {
        let Some(p) = device_file("a.mkv", 8) else { return };
        p
    };
    let p = path.to_string_lossy().to_string();
    let mut said = Vec::new();
    for purpose in [Purpose::Preview, Purpose::Export, Purpose::Facts] {
        let mut s = open_source(&p, None, purpose).unwrap();
        assert_eq!(s.decode_stats().by, None, "{purpose:?}: nothing is asked before a picture is read");
        s.read_audio_burst(0).ok();
        assert_eq!(s.decode_stats().by, None, "{purpose:?}: sound asks for no device");
        s.read_video_frame(at(2), None).unwrap();
        said.push(s.decode_stats().by.unwrap());
    }
    assert_eq!(said[0], said[1], "the preview and the export are told alike");
    assert_eq!(said[2], Err(String::new()), "facts ask for no device");
    match no_node {
        true => assert!(said[0].as_ref().is_err_and(|w| !w.is_empty()), "{said:?}"),
        false => assert!(said[0].as_ref().is_ok_and(|d| d.starts_with("vaapi ")), "{said:?}"),
    }
}

/// Test t4102 (D6): the packet index is the store's for a source opened for a render, and the openers of
/// the program ask the factory.
#[test]
fn t4102_every_source_opens_through_one_factory_call() {
    if kt_ffmpeg::rescan().is_err() {
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("a.mkv");
    let Ok(mut w) = (FfmpegSegments { forced: Some("libx264".into()) }).writer(&path, W, H, 25) else { return };
    (0..4).for_each(|i| w.push(&frame(i)).unwrap());
    w.finish().unwrap();
    let p = path.to_string_lossy();
    let mut db = kt_media::index::MediaStore::open(&dir.path().join("cache")).unwrap();
    let first = kt_media::ffmpeg::FfmpegSource::open_for_device(&p, Some(&mut db)).unwrap();
    assert!(!first.index_was_prebuilt());
    let second = kt_media::ffmpeg::FfmpegSource::open_for_device(&p, Some(&mut db)).unwrap();
    assert!(second.index_was_prebuilt(), "the file is scanned once");
    let source = |f: &str| std::fs::read_to_string(format!("{}/../../{f}", env!("CARGO_MANIFEST_DIR"))).unwrap();
    let body = |f: &str, from: &str, to: &str| {
        let s = source(f);
        let a = s.find(from).unwrap_or_else(|| panic!("{f}: {from}"));
        s[a..a + s[a..].find(to).unwrap_or(s.len() - a)].to_string()
    };
    for (f, from, to) in [
        ("apps/kt-app/src/util.rs", "pub fn open_source_for(", "\n}"),
        ("apps/kt-app/src/render_dialog.rs", "pub(crate) fn open_all(", "\n}"),
        ("apps/kt-cli/src/main.rs", "let open_all = |purpose", "report_silenced"),
    ] {
        let b = body(f, from, to);
        assert!(b.contains("kt_media::factory::open_source(") && !b.contains("FfmpegSource::open"), "{f}: {b}");
    }
    assert!(source("apps/kt-app/src/app.rs").contains("crate::util::Purpose::Preview"));
}

/// Test t4101 (D11): the environment's word wins over the person's choice, both ways.
#[test]
fn t4101_the_environment_wins_over_the_box() {
    let name = "t4101_the_environment_wins_over_the_box";
    if on_fake_device(name, &[("KT_DECODE_DEVICE", "off")]).is_some() {
        on_fake_device(name, &[("KT_DECODE_DEVICE", "on")]);
        return;
    }
    let Some(path) = device_file("a.mkv", 4) else { return };
    let env = std::env::var("KT_DECODE_DEVICE").unwrap();
    kt_ffmpeg::set_decode_device(env == "off");
    let said = on_device(&path).video_decode();
    match env.as_str() {
        "off" => assert_eq!(said, kt_ffmpeg::VideoDecode::Software("off in the environment".into())),
        _ => assert!(is_device(&said), "{said:?}"),
    }
}

/// Test t3645 (found-defects 1152): an abandoned segment leaves no file and its encoder is freed with no flush, with
/// frames in it or none: the owner's crash was the device encoder's flush on the `render-cache` thread.
#[test]
fn t3645_an_abandoned_segment_is_not_flushed() {
    if kt_ffmpeg::rescan().is_err() {
        eprintln!("t3645: no FFmpeg: skipped");
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let codec = FfmpegSegments { forced: Some("libx264".into()) };
    let before = kt_ffmpeg::hw_seam::flushes();
    for frames in [0u32, 3] {
        let path = dir.path().join(format!("{frames}.mkv"));
        let Ok(mut w) = codec.writer(&path, W, H, 25) else {
            eprintln!("t3645: this FFmpeg has no libx264: skipped");
            return;
        };
        for i in 0..frames {
            w.push(&frame(i)).unwrap();
        }
        drop(w);
        assert!(!path.exists(), "an abandoned segment of {frames} frames left its file");
    }
    assert_eq!(kt_ffmpeg::hw_seam::flushes(), before, "an abandoned segment's encoder was flushed");
}
