//! cached-final-render D4, D5 at the muxer: a cached render's encoder starts a closed GOP at every planned start and
//! nowhere else, and MP4 names its in-band parameter sets (`avc3`). The whole file's checks (the index read back, a
//! decode from any IDR) are t3325/t3326 in kt-engine; this is the muxer's half, on libx264.

use kt_ffmpeg::gop::{FrameId, GopPlan};
use kt_ffmpeg::nal::Codec;

const W: u32 = 64;
const H: u32 = 36;

fn cfg(path: &std::path::Path, container: kt_ffmpeg::format::Container) -> kt_ffmpeg::MuxConfig {
    cfg_of(path, container, kt_ffmpeg::format::VideoCodec::H264, "libx264")
}

fn cfg_of(
    path: &std::path::Path,
    container: kt_ffmpeg::format::Container,
    video: kt_ffmpeg::format::VideoCodec,
    encoder: &str,
) -> kt_ffmpeg::MuxConfig {
    kt_ffmpeg::MuxConfig {
        path: path.to_string_lossy().into(),
        width: W,
        height: H,
        frame_rate: kt_ffmpeg::Rate::whole(25),
        time_base: None,
        quality: 20,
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

fn frames(m: &mut kt_ffmpeg::Muxer, n: u64) {
    for i in 0..n {
        let shade = (i * 7 % 200) as u8;
        let rgba = [shade, 255 - shade, (i * 31 % 256) as u8, 255].repeat((W * H) as usize);
        m.write_video(&rgba).unwrap();
    }
}

/// The file's packets as Annex B access units, in decode order: what the muxer stored, length-prefixed or not.
fn annexb(data: &[u8]) -> Vec<u8> {
    if data.starts_with(&[0, 0, 0, 1]) || data.starts_with(&[0, 0, 1]) {
        data.to_vec()
    } else {
        kt_ffmpeg::nal::to_annexb(kt_ffmpeg::nal::split_prefixed(data, 4).expect("4-byte lengths"))
    }
}

/// 2.1 review G2: the index is read back from the FILE, and each GOP's hash verifies there — the muxers rewrite units
/// (HEVC's parameter-set filter, each muxer its own) — for H.264 and HEVC in Matroska and MP4.
#[test]
fn the_index_verifies_in_the_file() {
    if kt_ffmpeg::backend_info().is_none() {
        eprintln!("no system FFmpeg, skipped");
        return;
    }
    let dir = std::env::temp_dir().join(format!("kt-gop-file-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let gops = vec![(0u32, 10u32), (10, 7), (17, 13)];
    let n = 30u64;
    use kt_ffmpeg::format::{Container, VideoCodec};
    let mut ran = 0;
    for (video, encoder, codec) in [(VideoCodec::H264, "libx264", Codec::H264), (VideoCodec::H265, "libx265", Codec::Hevc)] {
        for container in [Container::Mkv, Container::Mp4] {
            let path = dir.join(format!("{encoder}.{}", if container == Container::Mkv { "mkv" } else { "mp4" }));
            let plan = GopPlan { codec, gops: gops.clone(), ids: (0..n).map(|i| FrameId { picture: 0x0000_0100 + i, salt: 3 }).collect(), fingerprint: "device=test\n".into() };
            let Ok(mut m) = kt_ffmpeg::Muxer::open_gops(&cfg_of(&path, container, video, encoder), plan.clone()) else {
                eprintln!("{encoder}: not in this FFmpeg, skipped");
                continue;
            };
            frames(&mut m, n);
            assert_eq!(m.open_report().gops_off, None, "{encoder}: the mode held");
            let text = m.fingerprint().unwrap().to_string();
            m.finish().unwrap();
            let probe = kt_ffmpeg::probe_output(&path.to_string_lossy()).unwrap();
            let aus: Vec<Vec<u8>> = probe.video_data.iter().map(|d| annexb(d)).collect();
            let starts: Vec<usize> = probe.packets.iter().enumerate().filter(|(_, p)| p.2).map(|(i, _)| i).collect();
            assert_eq!(starts.len(), gops.len(), "{encoder} {container:?}: one keyframe a GOP");
            for (k, &s) in starts.iter().enumerate() {
                let e = starts.get(k + 1).copied().unwrap_or(aus.len());
                let idx = kt_ffmpeg::gop::read_index(codec, &aus[s]).unwrap_or_else(|| panic!("{encoder} {container:?}: GOP {k} has no index"));
                assert_eq!((idx.first, idx.ids.len() as u32), gops[k], "{encoder} {container:?}: GOP {k}'s place");
                assert_eq!(idx.ids, plan.ids[gops[k].0 as usize..(gops[k].0 + gops[k].1) as usize], "{encoder} {container:?}: GOP {k}'s ids");
                let hash = kt_ffmpeg::gop::gop_hash_annexb(codec, aus[s..e].iter().map(Vec::as_slice));
                assert_eq!(hash, idx.hash, "{encoder} {container:?}: GOP {k}'s hash in the file");
                assert_eq!(idx.fingerprint.is_some(), k == 0, "{encoder} {container:?}: the fingerprint in the first GOP only");
            }
            let first = kt_ffmpeg::gop::read_index(codec, &aus[0]).unwrap();
            assert_eq!(first.fingerprint.as_deref(), Some(text.as_str()));
            assert!(text.ends_with("device=test\n") && text.contains(&format!("encoder={encoder}")), "{text}");
            ran += 1;
        }
    }
    assert!(ran >= 2, "scene guard: at least libx264 ran in both containers");
    let _ = std::fs::remove_dir_all(&dir);
}

/// 2.1 review G1: a GOP that cannot be indexed ends the mode, and every packet of the encoder still reaches the file in
/// its order: the first GOP is planned two frames longer than the next start leaves it, so its close at that start fails.
#[test]
fn a_failed_gop_loses_no_packet() {
    if kt_ffmpeg::backend_info().is_none() {
        eprintln!("no system FFmpeg, skipped");
        return;
    }
    let dir = std::env::temp_dir().join(format!("kt-gop-fail-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("f.mkv");
    let plan = GopPlan { codec: Codec::H264, gops: vec![(0, 12), (10, 20)], ids: vec![FrameId::NONE; 32], fingerprint: String::new() };
    let Ok(mut m) = kt_ffmpeg::Muxer::open_gops(&cfg(&path, kt_ffmpeg::format::Container::Mkv), plan) else {
        eprintln!("no libx264, skipped");
        return;
    };
    frames(&mut m, 30);
    let off = m.open_report().gops_off.clone();
    m.finish().unwrap();
    assert!(off.as_deref().is_some_and(|w| w.contains("12")), "the mode ended, naming the GOP: {off:?}");
    let probe = kt_ffmpeg::probe_output(&path.to_string_lossy()).unwrap();
    assert_eq!(probe.packets.len(), 30, "every packet of the encoder is in the file");
    let keys: Vec<usize> = probe.packets.iter().enumerate().filter(|(_, p)| p.2).map(|(i, _)| i).collect();
    assert!(keys.contains(&0) && keys.len() >= 2, "the IDR at the failed start is in the file: {keys:?}");
    let mut dts: Vec<i64> = probe.packets.iter().map(|p| p.1).collect();
    let sorted = { let mut d = dts.clone(); d.sort(); d };
    assert_eq!(std::mem::take(&mut dts), sorted, "in the encoder's order");
    let _ = std::fs::remove_dir_all(&dir);
}

/// cached-final-render D6: the index is read from the file's own key frames — sought by the container's index, one
/// packet each, no decode — in Matroska and MP4, and equals what the GOP writer wrote.
#[test]
fn the_index_is_read_by_the_key_frames_alone() {
    if kt_ffmpeg::backend_info().is_none() {
        eprintln!("no system FFmpeg, skipped");
        return;
    }
    let dir = std::env::temp_dir().join(format!("kt-gop-read-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let gops = vec![(0u32, 10u32), (10, 7), (17, 13)];
    let n = 30u64;
    for (container, name) in [(kt_ffmpeg::format::Container::Mkv, "r.mkv"), (kt_ffmpeg::format::Container::Mp4, "r.mp4")] {
        let path = dir.join(name);
        let plan = GopPlan { codec: Codec::H264, gops: gops.clone(), ids: (0..n).map(|i| FrameId { picture: 77 + i, salt: 5 }).collect(), fingerprint: "device=t\n".into() };
        let Ok(mut m) = kt_ffmpeg::Muxer::open_gops(&cfg(&path, container), plan.clone()) else {
            eprintln!("no libx264, skipped");
            return;
        };
        frames(&mut m, n);
        m.finish().unwrap();
        let read = kt_ffmpeg::read_gops(&path.to_string_lossy()).unwrap();
        let places: Vec<(u32, u32)> = read.gops.iter().map(|(_, g)| (g.first, g.ids.len() as u32)).collect();
        assert_eq!(places, gops, "{name}: every GOP's index read back");
        for (_, g) in &read.gops {
            assert_eq!(g.ids, plan.ids[g.first as usize..g.first as usize + g.ids.len()], "{name}: the ids");
        }
        assert!(read.fingerprint().is_some_and(|f| f.ends_with("device=t\n")), "{name}: the fingerprint");
        assert!(read.by_index, "{name}: the container's index led the read");
        assert!(read.packets_read < n as usize, "{name}: {} packets read for 3 GOPs of {n} frames", read.packets_read);
    }
    // a file with no index of ours: an empty answer, not an error, after its first key packet (3.1 review R2)
    let plain = dir.join("plain.mkv");
    let mut m = kt_ffmpeg::Muxer::open(&cfg(&plain, kt_ffmpeg::format::Container::Mkv)).unwrap();
    frames(&mut m, n);
    m.finish().unwrap();
    let read = kt_ffmpeg::read_gops(&plain.to_string_lossy()).expect("a plain file reads without an error");
    assert!(read.gops.is_empty() && read.fingerprint().is_none(), "a plain file is no cached render");
    assert!(read.packets_read <= 2, "a plain file is read to its first key packet only: {}", read.packets_read);
    let _ = std::fs::remove_dir_all(&dir);
}

/// cached-final-render D7 at the muxer: a GOP of an earlier file is copied into a new one between two encoded spans — its
/// bytes kept but for our SEI (which names its new first frame), its hash still verifying, every GOP's index read back,
/// the dts ascending through the three spans and every frame in the file.
#[test]
fn a_gop_is_copied_between_two_encoded_spans() {
    if kt_ffmpeg::backend_info().is_none() {
        eprintln!("no system FFmpeg, skipped");
        return;
    }
    let dir = std::env::temp_dir().join(format!("kt-gop-copy-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let n = 30u64;
    let gops = vec![(0u32, 10u32), (10, 7), (17, 13)];
    let plan = |salt| GopPlan { codec: Codec::H264, gops: gops.clone(), ids: (0..n).map(|i| FrameId { picture: 500 + i, salt }).collect(), fingerprint: "device=t\n".into() };
    for (container, ext, b_frames) in [
        (kt_ffmpeg::format::Container::Mp4, "mp4", 0),
        (kt_ffmpeg::format::Container::Mkv, "mkv", 0),
        (kt_ffmpeg::format::Container::Mp4, "b.mp4", 2),
        (kt_ffmpeg::format::Container::Mkv, "b.mkv", 2),
    ] {
        let cfg = |p: &std::path::Path, c| {
            let mut x = cfg(p, c);
            x.format.b_frames = b_frames;
            x
        };
        let a = dir.join(format!("a.{ext}"));
        let Ok(mut m) = kt_ffmpeg::Muxer::open_gops(&cfg(&a, container), plan(1)) else {
            eprintln!("no libx264, skipped");
            return;
        };
        frames(&mut m, n);
        m.finish().unwrap();
        let read = kt_ffmpeg::read_gops(&a.to_string_lossy()).unwrap();
        let (key, _) = read.gops[1];
        let gop = kt_ffmpeg::read_gop(&a.to_string_lossy(), key).unwrap().expect("the second GOP is read");
        assert_eq!((gop.index.first, gop.packets.len()), (10, 7), "{ext}: the GOP read whole");
        assert!(gop.verifies(Codec::H264), "{ext}: the GOP read verifies");
        // B: frames 0..10 encoded, the copied GOP at 10, frames 17..30 encoded
        let b = dir.join(format!("b.{ext}"));
        let mut m = kt_ffmpeg::Muxer::open_gops(&cfg(&b, container), plan(1)).unwrap();
        let rgba = |i: u64| {
            let shade = (i * 7 % 200) as u8;
            [shade, 255 - shade, (i * 31 % 256) as u8, 255].repeat((W * H) as usize)
        };
        for i in 0..10 {
            m.write_video(&rgba(i)).unwrap();
        }
        m.copy_gop(&gop, 10).unwrap();
        for i in 17..n {
            m.write_video(&rgba(i)).unwrap();
        }
        assert_eq!(m.open_report().gops_off, None, "{ext}: the mode held");
        m.finish().unwrap();
        let probe = kt_ffmpeg::probe_output(&b.to_string_lossy()).unwrap();
        assert_eq!(probe.packets.len(), n as usize, "{ext}: every frame in the file");
        // Matroska keeps no decode times: its demuxer names the first ones unknown
        let dts: Vec<i64> = probe.packets.iter().map(|p| p.1).filter(|&d| d != i64::MIN).collect();
        assert!(dts.windows(2).all(|w| w[0] < w[1]), "{ext}: dts ascend through the spans: {dts:?}");
        let back = kt_ffmpeg::read_gops(&b.to_string_lossy()).unwrap();
        let places: Vec<(u32, u32)> = back.gops.iter().map(|(_, g)| (g.first, g.ids.len() as u32)).collect();
        assert_eq!(places, gops, "{ext}: every GOP's index in the new file");
        let copied = kt_ffmpeg::read_gop(&b.to_string_lossy(), back.gops[1].0).unwrap().unwrap();
        assert!(copied.verifies(Codec::H264), "{ext}: the copied GOP verifies in its new file");
        assert_eq!(copied.packets[1..].iter().map(|p| &p.data).collect::<Vec<_>>(), gop.packets[1..].iter().map(|p| &p.data).collect::<Vec<_>>(), "{ext}: the copy's bytes");
        assert!(back.fingerprint().is_some(), "{ext}: the fingerprint in the first GOP");
    }
    let _ = std::fs::remove_dir_all(&dir);
}
