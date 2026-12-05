//! Video segments of the preview's disk tier (render-cache-disk D2; the owner's decision kkt-26.11.18b U4:
//! "сделай ты сжатие видео нормальное"). A segment is a run of consecutive preview composites written
//! as a short video by the machine's HARDWARE encoder (the export's own cascade, in-process) and read
//! back by our libav decoder. The engine knows only the traits: kt-engine depends on no FFmpeg, the host
//! hands it a [`SegmentCodec`] (kt-app, kt-cli: [`ffmpeg::FfmpegSegments`]).

use std::path::Path;

/// Writes one segment: frames of one size, in order.
pub trait SegmentWriter: Send {
    /// Encode the next frame (straight RGBA of the segment's size).
    fn push(&mut self, rgba: &[u8]) -> Result<(), String>;
    /// Close the file: every pushed frame is readable once this returns `Ok`.
    fn finish(self: Box<Self>) -> Result<u64, String>;
    /// The encoder that opened (the entry's header and the trace name it).
    fn encoder(&self) -> &str;
    /// The planes the encoder takes (export-host-copy D4): the composing device converts a moment to
    /// them and `push_planes` copies them in. `None` — this writer takes RGBA.
    fn planes(&self) -> Option<SegmentPlanes> {
        None
    }
    /// Encode the next frame from the `planes` layout's packed planes.
    fn push_planes(&mut self, _planes: &[u8]) -> Result<(), String> {
        Err("this segment writer takes RGBA".into())
    }
    /// The encoder's own surfaces, to be drawn into (export-into-surface D8): opened inside
    /// `muxer::with_surfaces`; `Err` — why not, empty where there is nothing to say.
    fn surfaces(&self) -> Result<Box<dyn crate::surface::Surfaces>, String> {
        Err(String::new())
    }
    /// Encode the next frame from a drawn surface of `surfaces`.
    fn push_surface(&mut self, _s: crate::surface::Held) -> Result<(), String> {
        Err("this segment writer has no surfaces".into())
    }
}

/// An encoder's input layout as kt-engine's exact conversion names it (`kt_engine::yuv::YuvPix::code`:
/// 0 yuv420p, 1 nv12, 2 yuv420p10le, 3 p010le, 4 yuv422p10le), its matrix and its range.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SegmentPlanes {
    pub code: u32,
    pub bt709: bool,
    pub full: bool,
}

/// Reads frames of one segment by index. Owned by one thread (invariant 5).
pub trait SegmentReader: Send {
    /// Frame `index` as straight RGBA of `w`×`h` into `out`.
    fn frame(&mut self, index: u32, w: u32, h: u32, out: &mut Vec<u8>) -> Result<(), String>;
    /// What decodes the segment: `Ok(device)` — the platform's hardware decoder, `Err(why)` — the
    /// processor and why (hw-segment-decode; the restore's trace names it).
    fn decoder(&self) -> Result<String, String> {
        Err("no decoder: raw frames".into())
    }
}

/// What makes and reads segments on this machine.
pub trait SegmentCodec: Send + Sync {
    /// The codec's name in the entries' headers (`h264`, `hevc`, a test's name).
    fn codec(&self) -> &str;
    /// Open a writer of `w`×`h` at `fps`; `Err` — no encoder this codec accepts opens (no hardware
    /// encoder: the tier is off on this machine, and the reason says so).
    fn writer(&self, path: &Path, w: u32, h: u32, fps: u32) -> Result<Box<dyn SegmentWriter>, String>;
    /// Read a segment written at `fps`: its rate is the manifest's. Matroska keeps a frame's time in whole
    /// milliseconds, and what a container says of its rate is guessed from them (found-defects 981).
    fn reader(&self, path: &Path, fps: u32) -> Result<Box<dyn SegmentReader>, String>;
    /// The segment's file extension.
    fn extension(&self) -> &str {
        "mkv"
    }
}

/// Raw RGBA frames one after another (tests, and the measure of what a codec saves): no encoder.
pub struct RawSegments;

struct RawWriter {
    file: std::io::BufWriter<std::fs::File>,
    n: u64,
}

impl SegmentWriter for RawWriter {
    fn push(&mut self, rgba: &[u8]) -> Result<(), String> {
        use std::io::Write;
        self.n += rgba.len() as u64;
        self.file.write_all(rgba).map_err(|e| e.to_string())
    }
    fn finish(self: Box<Self>) -> Result<u64, String> {
        let n = self.n;
        self.file.into_inner().map_err(|e| e.to_string())?.sync_all().ok();
        Ok(n)
    }
    fn encoder(&self) -> &str {
        "raw"
    }
}

struct RawReader(std::fs::File);

impl SegmentReader for RawReader {
    fn frame(&mut self, index: u32, w: u32, h: u32, out: &mut Vec<u8>) -> Result<(), String> {
        use std::io::{Read, Seek, SeekFrom};
        let len = w as usize * h as usize * 4;
        out.resize(len, 0);
        self.0.seek(SeekFrom::Start(index as u64 * len as u64)).map_err(|e| e.to_string())?;
        self.0.read_exact(out).map_err(|e| e.to_string())
    }
}

impl SegmentCodec for RawSegments {
    fn codec(&self) -> &str {
        "raw"
    }
    fn writer(&self, path: &Path, _w: u32, _h: u32, _fps: u32) -> Result<Box<dyn SegmentWriter>, String> {
        let f = std::fs::File::create(path).map_err(|e| e.to_string())?;
        Ok(Box::new(RawWriter { file: std::io::BufWriter::new(f), n: 0 }))
    }
    fn reader(&self, path: &Path, _fps: u32) -> Result<Box<dyn SegmentReader>, String> {
        Ok(Box::new(RawReader(std::fs::File::open(path).map_err(|e| e.to_string())?)))
    }
    fn extension(&self) -> &str {
        "rgba"
    }
}

#[cfg(feature = "ffmpeg")]
pub mod ffmpeg {
    //! Segments through our runtime-loaded libav (invariants 9, 10): the export's encoder cascade with
    //! a real open check, every frame a keyframe (any moment decodes alone: a loop's wrap and a seek
    //! start at once), no audio, Matroska. Only a HARDWARE encoder is accepted unless the host forces
    //! one (`KT_RENDER_CACHE_ENCODER`, tests and the live check on a machine without one): the owner's
    //! rule, no processor codec in the preview's path.
    use super::*;
    use crate::{MediaSource, Quality};
    use kt_ffmpeg::format::{AudioCodec, Container, OutputFormat, RateMode, VideoCodec};
    use kt_time::Tick;

    /// The quality the encoders are asked for (CRF/CQ/QP: lower is better; 23 ≈ visually lossless).
    pub const QUALITY: u32 = 16;

    pub struct FfmpegSegments {
        /// `Some(name)` — this encoder whatever it is (the forced test path); `None` — the cascade,
        /// hardware only.
        pub forced: Option<String>,
    }

    impl FfmpegSegments {
        /// The cascade, hardware only; `KT_RENDER_CACHE_ENCODER` forces an encoder by name.
        pub fn from_env() -> FfmpegSegments {
            FfmpegSegments { forced: std::env::var("KT_RENDER_CACHE_ENCODER").ok().filter(|s| !s.is_empty()) }
        }
    }

    struct Writer {
        mux: Option<kt_ffmpeg::Muxer>,
        path: std::path::PathBuf,
        encoder: String,
    }

    impl SegmentWriter for Writer {
        fn push(&mut self, rgba: &[u8]) -> Result<(), String> {
            self.mux.as_mut().ok_or("closed")?.write_video(rgba).map_err(|e| e.to_string())
        }
        fn finish(mut self: Box<Self>) -> Result<u64, String> {
            self.mux.take().ok_or("closed")?.finish().map_err(|e| e.to_string())?;
            std::fs::metadata(&self.path).map(|m| m.len()).map_err(|e| e.to_string())
        }
        fn encoder(&self) -> &str {
            &self.encoder
        }
        fn planes(&self) -> Option<SegmentPlanes> {
            let (pix, matrix, range) = self.mux.as_ref()?.input_layout();
            use kt_ffmpeg::encoders::PixFmt;
            Some(SegmentPlanes {
                code: match pix {
                    PixFmt::Yuv420p => 0,
                    PixFmt::Nv12 => 1,
                    PixFmt::Yuv420p10 => 2,
                    PixFmt::P010 => 3,
                    PixFmt::Yuv422p10 => 4,
                },
                bt709: matrix == kt_ffmpeg::format::Matrix::Bt709,
                full: range == kt_ffmpeg::format::Range::Full,
            })
        }
        fn push_planes(&mut self, planes: &[u8]) -> Result<(), String> {
            self.mux.as_mut().ok_or("closed")?.write_video_planes(planes).map_err(|e| e.to_string())
        }
        fn surfaces(&self) -> Result<Box<dyn crate::surface::Surfaces>, String> {
            Ok(Box::new(self.mux.as_ref().ok_or("closed")?.surfaces()?))
        }
        fn push_surface(&mut self, s: crate::surface::Held) -> Result<(), String> {
            let s = crate::surface::drawn(s)?;
            self.mux.as_mut().ok_or("closed")?.write_surface(s).map_err(|e| e.to_string())
        }
    }

    impl Drop for Writer {
        fn drop(&mut self) {
            // an abandoned segment leaves no half file behind, and its encoder is freed with no flush: nothing it holds
            // is wanted (found-defects 1152)
            if let Some(m) = self.mux.take() {
                drop(m);
                let _ = std::fs::remove_file(&self.path);
            }
        }
    }

    struct Reader {
        src: crate::ffmpeg::FfmpegSource,
        step: i64,
    }

    impl SegmentReader for Reader {
        fn decoder(&self) -> Result<String, String> {
            match self.src.video_decode() {
                kt_ffmpeg::VideoDecode::Hardware(d) => Ok(d),
                kt_ffmpeg::VideoDecode::Software(why) => Err(why),
            }
        }

        fn frame(&mut self, index: u32, w: u32, h: u32, out: &mut Vec<u8>) -> Result<(), String> {
            let f = self
                .src
                // the middle of the frame: its own time is rounded to a millisecond, either way
                .read_video_frame(Tick(index as i64 * self.step + self.step / 2), Some(Quality { width: w, height: h }))
                .map_err(|e| format!("{e:?}"))?;
            if (f.width, f.height) != (w, h) {
                return Err(format!("a frame of {}×{} in a {w}×{h} segment", f.width, f.height));
            }
            out.clear();
            out.extend_from_slice(&f.rgba[..w as usize * h as usize * 4]);
            Ok(())
        }
    }

    impl SegmentCodec for FfmpegSegments {
        fn codec(&self) -> &str {
            "h264"
        }

        fn writer(&self, path: &Path, w: u32, h: u32, fps: u32) -> Result<Box<dyn SegmentWriter>, String> {
            let format = OutputFormat {
                container: Container::Mkv,
                video: VideoCodec::H264,
                rate: RateMode::Quality,
                // every frame a keyframe: any moment decodes alone
                keyint_tenths: 0,
                b_frames: 0,
                audio: AudioCodec::None,
                ..OutputFormat::default()
            };
            let cfg = kt_ffmpeg::MuxConfig {
                path: path.to_string_lossy().into_owned(),
                width: w,
                height: h,
                frame_rate: kt_ffmpeg::Rate::whole(fps.max(1)),
                time_base: None,
                quality: QUALITY,
                video_bitrate: None,
                audio_bitrate: 0,
                force_encoder: self.forced.clone(),
                threads: 1,
                format,
            };
            let mux = kt_ffmpeg::Muxer::open(&cfg).map_err(|e| e.to_string())?;
            let report = mux.open_report().clone();
            if self.forced.is_none() && !report.hardware {
                let _ = mux.finish();
                let _ = std::fs::remove_file(path);
                let tried: Vec<String> = report.tried.iter().map(|(n, c)| format!("{n} ({c})")).collect();
                return Err(format!(
                    "no hardware encoder opens (the cascade reached {}; failed: {})",
                    report.encoder,
                    if tried.is_empty() { "none".to_string() } else { tried.join(", ") }
                ));
            }
            Ok(Box::new(Writer { mux: Some(mux), path: path.to_path_buf(), encoder: report.encoder }))
        }

        fn reader(&self, path: &Path, fps: u32) -> Result<Box<dyn SegmentReader>, String> {
            // the owner's rule (row 775): the segments decode on the machine's device, the processor
            // only where none opens — the encoder that wrote them was a device's too
            let src = crate::ffmpeg::FfmpegSource::open_segment(&path.to_string_lossy()).map_err(|e| format!("{e:?}"))?;
            Ok(Box::new(Reader { src, step: kt_time::TICK_HZ / fps.max(1) as i64 }))
        }
    }
}
