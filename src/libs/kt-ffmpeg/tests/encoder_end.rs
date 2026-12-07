//! t3644 (found-defects 1152): an encoder is flushed only when it took a frame, and one that failed is asked nothing
//! more. The owner's crash: SIGSEGV on the `render-cache` thread inside `Muxer::finish`'s flush of the device encoder,
//! which the prerender drove for an empty probe and for segments that ended with no frame or after a refused one.

use kt_ffmpeg::hw_seam::{self, Seam};

const W: u32 = 64;
const H: u32 = 36;

fn open(path: &std::path::Path) -> Option<kt_ffmpeg::Muxer> {
    let cfg = kt_ffmpeg::MuxConfig {
        path: path.to_string_lossy().into(),
        width: W,
        height: H,
        frame_rate: kt_ffmpeg::Rate::whole(25),
        time_base: None,
        quality: 20,
        video_bitrate: None,
        audio_bitrate: 0,
        force_encoder: Some("libx264".into()),
        threads: 1,
        format: kt_ffmpeg::format::OutputFormat {
            container: kt_ffmpeg::format::Container::Mkv,
            video: kt_ffmpeg::format::VideoCodec::H264,
            audio: kt_ffmpeg::format::AudioCodec::None,
            ..Default::default()
        },
    };
    kt_ffmpeg::Muxer::open(&cfg).ok()
}

/// Test t3644: a muxer that took no frame finishes with no flush (its file stands, a valid empty one); one that took
/// frames is flushed once; one whose send failed refuses every later frame and its finish without calling the encoder;
/// a dropped muxer flushes nothing.
#[test]
fn t3644_an_encoder_is_flushed_only_after_frames_and_never_after_a_failure() {
    if kt_ffmpeg::backend_info().is_none() {
        eprintln!("t3644: no system FFmpeg, skipped");
        return;
    }
    let dir = std::env::temp_dir().join(format!("kt-t3644-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let rgba = [90u8, 120, 200, 255].repeat((W * H) as usize);
    let Some(empty) = open(&dir.join("empty.mkv")) else {
        eprintln!("t3644: this FFmpeg has no libx264, skipped");
        return;
    };
    let before = hw_seam::flushes();
    empty.finish().expect("an empty muxer finishes");
    assert_eq!(hw_seam::flushes(), before, "an encoder that took no frame was flushed");
    assert!(dir.join("empty.mkv").exists(), "the empty file stands");

    let mut full = open(&dir.join("full.mkv")).unwrap();
    for _ in 0..3 {
        full.write_video(&rgba).unwrap();
    }
    full.finish().expect("a muxer with frames finishes");
    assert_eq!(hw_seam::flushes(), before + 1, "the encoder that took frames is flushed once");

    hw_seam::set(Seam { send_fails: Some(2), ..Default::default() });
    let mut broken = open(&dir.join("broken.mkv")).unwrap();
    hw_seam::set(Seam::default());
    broken.write_video(&rgba).expect("the first frame goes");
    assert!(broken.write_video(&rgba).is_err(), "the seam's send fails");
    let later = broken.write_video(&rgba).expect_err("a failed encoder takes no frame");
    assert!(later.to_string().contains("failed earlier"), "{later}");
    let end = broken.finish().expect_err("a failed encoder's finish is refused");
    assert!(end.to_string().contains("failed earlier"), "{end}");
    assert_eq!(hw_seam::flushes(), before + 1, "a failed encoder was flushed");

    let mut dropped = open(&dir.join("dropped.mkv")).unwrap();
    dropped.write_video(&rgba).unwrap();
    drop(dropped);
    assert_eq!(hw_seam::flushes(), before + 1, "a dropped muxer was flushed");
    let _ = std::fs::remove_dir_all(&dir);
}
