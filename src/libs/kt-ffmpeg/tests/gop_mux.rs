//! cached-final-render D4, D5 at the muxer: a cached render's encoder starts a closed GOP at every planned start and
//! nowhere else, and MP4 names its in-band parameter sets (`avc3`). The whole file's checks (the index read back, a
//! decode from any IDR) are t3325/t3326 in kt-engine; this is the muxer's half, on libx264.

use kt_ffmpeg::gop::{FrameId, GopPlan};
use kt_ffmpeg::nal::Codec;

const W: u32 = 64;
const H: u32 = 36;

fn cfg(path: &std::path::Path, container: kt_ffmpeg::format::Container) -> kt_ffmpeg::MuxConfig {
    kt_ffmpeg::MuxConfig {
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
            container,
            video: kt_ffmpeg::format::VideoCodec::H264,
            audio: kt_ffmpeg::format::AudioCodec::None,
            ..Default::default()
        },
    }
}

#[test]
fn a_cached_render_places_its_idrs_where_planned() {
    if kt_ffmpeg::backend_info().is_none() {
        eprintln!("no system FFmpeg, skipped");
        return;
    }
    let dir = std::env::temp_dir().join(format!("kt-gop-mux-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    // three GOPs of uneven length: an edit's cuts, not the encoder's spacing
    let gops = vec![(0u32, 10u32), (10, 7), (17, 13)];
    let n = 30;
    let plan = GopPlan {
        codec: Codec::H264,
        gops: gops.clone(),
        ids: (0..n).map(|i| FrameId { picture: 1000 + i, salt: 7 }).collect(),
        fingerprint: "codec=h264".into(),
    };
    for (container, name) in [(kt_ffmpeg::format::Container::Mkv, "g.mkv"), (kt_ffmpeg::format::Container::Mp4, "g.mp4")] {
        let path = dir.join(name);
        let Ok(mut m) = kt_ffmpeg::Muxer::open_gops(&cfg(&path, container), plan.clone()) else {
            eprintln!("this FFmpeg has no libx264, skipped");
            return;
        };
        for i in 0..n {
            // a picture that changes every frame, and a hard cut at each planned start
            let shade = (i * 7 % 200) as u8;
            let rgba = [shade, 255 - shade, (i * 31 % 256) as u8, 255].repeat((W * H) as usize);
            m.write_video(&rgba).unwrap();
        }
        assert_eq!(m.open_report().gops_off, None, "{name}: the mode held");
        m.finish().unwrap();
        let probe = kt_ffmpeg::probe_output(&path.to_string_lossy()).unwrap();
        let mut pts: Vec<i64> = probe.packets.iter().map(|p| p.0).collect();
        pts.sort();
        assert_eq!(pts.len(), n as usize, "{name}: every frame written");
        let step = pts.windows(2).map(|w| w[1] - w[0]).filter(|d| *d > 0).min().unwrap();
        let keys: Vec<i64> = {
            let mut k: Vec<i64> = probe.packets.iter().filter(|p| p.2).map(|p| (p.0 - pts[0]) / step).collect();
            k.sort();
            k
        };
        assert_eq!(keys, gops.iter().map(|g| g.0 as i64).collect::<Vec<_>>(), "{name}: keyframes at the planned starts only");
        if name.ends_with("mp4") {
            assert_eq!(probe.video_tag, u32::from_le_bytes(*b"avc3"), "{name}: the sample entry names in-band parameter sets");
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
}
