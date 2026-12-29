//! t1450 (export-throughput D1, capability media-index): the decode's RGBA conversion may write
//! past the frame — libswscale's x86 yuv2rgb kernels convert in pixel blocks and overrun the last
//! row when the width is not a multiple of the block. The showcase export (a 1080×1080 source at
//! its own size) died of it with `malloc(): corrupted top size`. Every decoded frame carries
//! `RGBA_TAIL_PAD` spare bytes; this sweep through the system FFmpeg holds the overrun under it.

#[test]
fn t1450_rgba_conversion_overrun_fits_the_tail_pad() {
    if kt_ffmpeg::backend_info().is_none() {
        eprintln!("t1450: no system FFmpeg, skipped");
        return;
    }
    let mut worst = (0usize, (0u32, 0u32), (0u32, 0u32));
    // the owner's size first, then widths around every block size, unscaled and scaled
    let mut cases = vec![((1080, 1080), (1080, 1080)), ((1920, 1080), (1080, 608))];
    for w in (2..=130u32).step_by(2) {
        cases.push(((w, 36), (w, 36)));
        cases.push(((w * 3, 72), (w, 36)));
    }
    for (src, dst, deep) in cases.iter().flat_map(|&(s, d)| [(s, d, false), (s, d, true)]) {
        let over = kt_ffmpeg::rgba_conversion_overrun(src, dst, deep).expect("FFmpeg loaded").expect("conversion");
        if over > worst.0 {
            worst = (over, src, dst);
        }
        assert!(
            over <= kt_ffmpeg::RGBA_TAIL_PAD,
            "{src:?} → {dst:?} (16-bit: {deep}): the conversion writes {over} bytes past the frame, the pad is {}",
            kt_ffmpeg::RGBA_TAIL_PAD
        );
    }
    eprintln!("t1450: worst overrun {} B ({:?} → {:?})", worst.0, worst.1, worst.2);
}

/// Test t4159 (found-defects 4): the kernels drop the block of a row's end that does not fit its line. Flat pictures
/// of widths past a multiple of 16, decoded at their own size and scaled to such widths, are opaque and of one
/// colour to the last column.
#[test]
fn t4159_the_last_columns_are_the_pictures() {
    use kt_ffmpeg::format::{Container, VideoCodec};
    if kt_ffmpeg::backend_info().is_none() {
        eprintln!("t4159: no system FFmpeg, skipped");
        return;
    }
    let dir = std::env::temp_dir().join(format!("kt-t4159-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut wrong = Vec::new();
    // 4:2:0 and a phone's or a camera's 4:2:2 (another kernel)
    let of = [("libx264", VideoCodec::H264, Container::Mkv), ("prores_ks", VideoCodec::ProRes, Container::Mov)];
    for (past, (encoder, video, container)) in (2..=16u32).step_by(2).flat_map(|p| of.map(|o| (p, o))) {
        let (w, h) = (64 + past, 36u32);
        let path = dir.join(format!("{encoder}-{w}.mkv"));
        let cfg = kt_ffmpeg::MuxConfig {
            path: path.to_string_lossy().into(),
            width: w,
            height: h,
            frame_rate: kt_ffmpeg::Rate::whole(25),
            time_base: None,
            quality: 4,
            video_bitrate: None,
            audio_bitrate: 0,
            force_encoder: Some(encoder.into()),
            threads: 1,
            format: kt_ffmpeg::format::OutputFormat {
                container,
                video,
                audio: kt_ffmpeg::format::AudioCodec::None,
                ..Default::default()
            },
        };
        let Ok(mut m) = kt_ffmpeg::Muxer::open(&cfg) else {
            eprintln!("t4159: this FFmpeg has no {encoder}, skipped");
            continue;
        };
        for _ in 0..3 {
            m.write_video(&[180u8, 90, 40, 255].repeat((w * h) as usize)).unwrap();
        }
        m.finish().unwrap();
        let mut s = kt_ffmpeg::Source::open(&path.to_string_lossy()).unwrap();
        for (dw, dh) in [(w, h), (32 + past, 20), (128 + past, 72), (1080, 608)] {
            let f = s.read_video_frame(kt_time::Tick(0), dw, dh, false).unwrap();
            assert_eq!(f.rgba.len(), (dw * dh * 4) as usize);
            let first = &f.rgba[..4];
            for (i, px) in f.rgba.chunks_exact(4).enumerate() {
                let near = px.iter().zip(first).all(|(a, b)| a.abs_diff(*b) <= 3);
                if px[3] != 255 || !near {
                    wrong.push(format!("{encoder} {w}x{h} at {dw}x{dh}: column {} is {px:?}, the first {first:?}", i as u32 % dw));
                    break;
                }
            }
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
