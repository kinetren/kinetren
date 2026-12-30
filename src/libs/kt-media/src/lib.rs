//! Media sources: the `MediaSource` trait, synthetic sources for tests,
//! the FFmpeg backend over kt-ffmpeg (feature `ffmpeg`, M3) and the sidecar index DB (M3,
//! see docs/media-index.md).

use kt_time::{AUDIO_BURST_FRAMES, AUDIO_CHANNELS, Tick};

#[derive(Debug, thiserror::Error)]
pub enum MediaError {
    #[error("out of range")]
    OutOfRange,
    #[error("decode failed: {0}")]
    Decode(String),
}

#[derive(Debug, Clone, PartialEq)]
pub struct MediaInfo {
    pub duration: Tick,
    pub has_video: bool,
    pub has_audio: bool,
    /// Source frame rate (numerator/denominator), if there is video.
    pub fps: Option<(u32, u32)>,
    /// The source's native frame size (0×0 if there is no video) — for “Max (across
    /// sources)” in the resolution choice (item 11, v1 port).
    pub width: u32,
    pub height: u32,
    /// Pixel aspect ratio (SAR, num/den; R.62). The frame's FORM =
    /// `width × sar`: all conforming, thumbs and “Max (across sources)” are computed from
    /// the FORM, otherwise anamorphic footage (DV 4:3, SAR 16:15) would be yet another
    /// silent stretch. Default 1:1.
    pub sar: (u32, u32),
    /// A SINGLE PICTURE (R.67): one frame at any tick, with no frame grid
    /// and no end of material. An event of any length shows it whole, and
    /// “Loading…” does not hang over it.
    pub still: bool,
    /// The source timecode of the file's FIRST frame (multicam-convenience
    /// 2.1): the muxer's or the video stream's `timecode` tag, then a `tmcd`
    /// data stream's; drop-frame understood (the skipped frames are added
    /// back, the answer is the continuous frame index). `None` — the file
    /// carries none; the cameras are aligned by their OWN starts then.
    pub start_tc: Option<Tick>,
}

impl MediaInfo {
    /// Frame form in square pixels: (width × SAR, height).
    pub fn view_size(&self) -> (f64, f64) {
        let (n, d) = self.sar;
        let k = if n > 0 && d > 0 { n as f64 / d as f64 } else { 1.0 };
        (self.width as f64 * k, self.height as f64)
    }
}

/// The requested video quality (the size at which the decoder returns a frame).
/// `None` = the source's full resolution. Part of the cache key.
/// `deep` — the plan's FORM (hdr-sources-to-sdr D8): the 16-bit float path's requests are
/// another form of the same size, so it travels with every request, burst key, coverage
/// question and `layers_at` row, and "the order is the read" holds with no second rule.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Quality {
    pub width: u32,
    pub height: u32,
    pub deep: bool,
}

impl Quality {
    /// A quality of the size given, at the form every source decodes today (the 8-bit one).
    pub const fn new(width: u32, height: u32) -> Quality {
        Quality { width, height, deep: false }
    }

    /// The same quality at another SIZE, its form kept: what every derived decode size uses.
    pub const fn at(self, width: u32, height: u32) -> Quality {
        Quality { width, height, deep: self.deep }
    }

    /// The same size at the FORM given: what the plan applies to its request (D8).
    pub const fn with_deep(self, deep: bool) -> Quality {
        Quality { width: self.width, height: self.height, deep }
    }
}

/// Audio burst: exactly `AUDIO_BURST_FRAMES` frames, 48 kHz stereo f32 interleaved.
/// Engine invariant no. 1: after decoding, audio in another format does not exist.
#[derive(Debug, Clone, PartialEq)]
pub struct AudioBurst {
    /// The burst number (covers samples [idx*1024, (idx+1)*1024)).
    pub idx: i64,
    pub data: Box<[f32; AUDIO_BURST_FRAMES * AUDIO_CHANNELS]>,
}

impl AudioBurst {
    pub fn silence(idx: i64) -> AudioBurst {
        AudioBurst { idx, data: Box::new([0.0; AUDIO_BURST_FRAMES * AUDIO_CHANNELS]) }
    }
}

/// Video frame; premultiplied alpha is not required at this level. `rgba` stays the byte
/// box: `w·h·4` at [`Form::Rgba8`], f16 bits and `w·h·8` at [`Form::Rgba16F`] (D10) — the
/// frame carries which, and every reader of the pixels asks it.
#[derive(Debug, Clone, PartialEq)]
pub struct VideoFrame {
    pub pts: Tick,
    pub width: u32,
    pub height: u32,
    pub rgba: Box<[u8]>,
    pub has_alpha: bool,
    pub form: Form,
}

/// The pixel FORM of a frame's `rgba` box (hdr-sources-to-sdr D10): the working space's
/// 8-bit codes, or the deep decode's f16 of linear BT.2020, straight alpha.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Form {
    Rgba8,
    Rgba16F,
}

impl VideoFrame {
    /// A frame at the 8-bit form — the only form a source returns unless the request was
    /// deep; the deep form names itself with [`VideoFrame::rgba16f`] (hdr-sources-to-sdr D10).
    pub fn rgba8(pts: Tick, width: u32, height: u32, rgba: Box<[u8]>, has_alpha: bool) -> VideoFrame {
        VideoFrame { pts, width, height, rgba, has_alpha, form: Form::Rgba8 }
    }

    /// A frame at the DEEP form: `rgba` holds f16 bits, `w·h·8` bytes of the same box (D10).
    pub fn rgba16f(pts: Tick, width: u32, height: u32, rgba: Box<[u8]>, has_alpha: bool) -> VideoFrame {
        VideoFrame { pts, width, height, rgba, has_alpha, form: Form::Rgba16F }
    }
}

/// Media source. Implementations: `FfmpegSource` (feature `ffmpeg`, M3),
/// synthetic sources (tests). Exactly one MediaWorker thread owns an instance
/// (invariant no. 5) — hence `&mut self` and only `Send`.
/// What a source decodes, named across its frames (durable-moment-key D1): the same key — the same
/// bytes for the same (index, size).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SourceIdent {
    pub key: u64,
    /// The key means the same in another process (a file, a generator's values); `false` — a number of
    /// this one.
    pub durable: bool,
}

impl SourceIdent {
    /// A name nothing else has.
    pub fn once() -> SourceIdent {
        static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
        let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        SourceIdent { key: xxhash_rust::xxh3::xxh3_64_with_seed(&n.to_le_bytes(), 0x6f6e_6365), durable: false }
    }

    /// A name by what the text says.
    pub fn of(text: &str) -> SourceIdent {
        SourceIdent { key: xxhash_rust::xxh3::xxh3_64(text.as_bytes()), durable: true }
    }
}

/// What decoded a source's pictures.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DecodeStats {
    /// Pictures a device gave, and their way to memory, ns.
    pub device: u64,
    pub transfer_ns: u64,
    /// Pictures the processor decoded.
    pub processor: u64,
    /// What decodes now: the device's name, or why the processor; `None` — nothing was read yet, or it is
    /// no video file.
    pub by: Option<Result<String, String>>,
}

/// How a source's pictures reach the 8-bit working space (hdr-sources-to-sdr D6).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ColourPath {
    /// As it is.
    Sdr,
    Pq,
    Hlg,
    /// BT.2020 or P3 primaries on an SDR curve.
    Wide2020,
    WideP3,
}

/// What a file says of its colour, as libavutil's numbers, and what becomes of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ColourFacts {
    pub transfer: u32,
    pub primaries: u32,
    /// The matrix's tag.
    pub matrix: u32,
    pub full_range: bool,
    /// A PQ source's peak, cd/m², and what states it.
    pub peak: Option<(u32, &'static str)>,
    pub path: ColourPath,
    /// A transfer or primaries that no path maps, and which.
    pub unmapped: Option<&'static str>,
}

impl ColourFacts {
    pub fn mapped(&self) -> bool {
        self.path != ColourPath::Sdr
    }

    /// For `kt-cli probe` and the trace.
    pub fn said(&self) -> String {
        match self.path {
            ColourPath::Pq => match self.peak {
                Some((n, from)) => format!("HDR PQ → SDR, peak {n} ({from})"),
                None => "HDR PQ → SDR".into(),
            },
            ColourPath::Hlg => "HDR HLG → SDR".into(),
            ColourPath::Wide2020 => "wide BT.2020 → 709".into(),
            ColourPath::WideP3 => "wide P3 → 709".into(),
            ColourPath::Sdr => match self.unmapped {
                Some("primaries") => format!("SDR (primaries {} read, not mapped)", self.primaries),
                Some("matrix") => format!("SDR (matrix {} read, not mapped)", self.matrix),
                Some(what) => format!("SDR ({what} {} read, not mapped)", self.transfer),
                None => "SDR".into(),
            },
        }
    }
}

thread_local! {
    static PICTURE: std::cell::Cell<Option<u64>> = const { std::cell::Cell::new(None) };
}

/// The picture a source is handing over on this thread came from a device: its way to memory, ns.
pub fn picture_from_device() -> Option<u64> {
    PICTURE.with(|p| p.get())
}

/// Hand a picture over inside `f`, saying where it came from.
pub(crate) fn handing_over<R>(from_device: Option<u64>, f: impl FnOnce() -> R) -> R {
    PICTURE.with(|p| p.set(from_device));
    let r = f();
    PICTURE.with(|p| p.set(None));
    r
}

pub trait MediaSource: Send {
    fn info(&self) -> &MediaInfo;
    /// What it decodes NOW: asked when it is opened and after each applied retune, on the thread that
    /// owns it. `None` — it cannot say (a placeholder, a file whose metadata could not be read): its
    /// frames are named by a number of this process. Never reads the disk.
    fn identity(&self) -> Option<SourceIdent> {
        None
    }
    /// What its SOUND is (durable-history-and-mix D5): the name a kept mix of it is stored under. The
    /// picture's identity by default; a source whose picture is read from another file (a copy) keeps
    /// its original's, since its sound is the original's.
    fn sound_identity(&self) -> Option<SourceIdent> {
        self.identity()
    }
    /// Sample-accurate: burst `idx` covers the source's samples [idx*1024, (idx+1)*1024).
    fn read_audio_burst(&mut self, idx: i64) -> Result<AudioBurst, MediaError>;
    fn read_video_frame(
        &mut self,
        pts: Tick,
        quality: Option<Quality>,
    ) -> Result<VideoFrame, MediaError>;
    fn keyframe_before(&self, pts: Tick) -> Option<Tick>;

    /// The tick the source's video data really reaches (its last video packet plus one frame),
    /// when the container carries it; `None` — it cannot say. A header may promise more than a
    /// file holds (a copy cut short under the running program): past the end the reader is
    /// answered the holder's last frame (`frame_for`'s EOF hold, render-speed-no-card D1) — a
    /// picture to SHOW, not the file's frame at that tick. A TRACKER asks this before it takes
    /// an answer for a span's ticks: a tick past the end is one the source does not give
    /// (found-defects 1523).
    fn video_end(&self) -> Option<Tick> {
        None
    }

    /// What it says of its colour; `None` — it is no video file.
    fn colour(&self) -> Option<ColourFacts> {
        None
    }

    /// It has rested and another decoder found no room on the device: give back what it holds there. The next read
    /// takes it again if it can.
    fn rest(&mut self) {}

    /// What decoded its pictures so far (device-decode-sources D7).
    fn decode_stats(&self) -> DecodeStats {
        DecodeStats::default()
    }

    /// Accept NEW parameters WITHOUT recreating the source (R.53, item 410).
    ///
    /// The contract is strict: `true` means the parameters are applied AND `info()` did NOT
    /// change; `false` means the source cannot do it, and the caller must honestly
    /// recreate it (`Player::replace_media`). There is no intermediate state:
    /// `false` changes nothing.
    ///
    /// Why: a generator's parameters live in the media path, and until this item their
    /// edit looked to the engine like a FILE SWAP — the decoder stream was stopped,
    /// the cache was cleared, the renderers were rebuilt twice.
    /// For file sources the method stays `false`:
    /// changing the path there IS changing the file.
    fn retune(&mut self, _path: &str) -> bool {
        false
    }

    /// Accept NEW GENERATOR VALUES without recreation (R.59, stage 2).
    ///
    /// A twin of `retune` with the same strict contract (`true` ⇒ applied AND
    /// `info()` did not change),
    /// only the input is the event's state, not a string.
    /// A separate method, not “`retune` with serialization into the path”:
    /// curves do not fit into a path, and serializing values into a string
    /// just to parse them right back is a second parser on the same hot path.
    fn retune_gen(&mut self, _state: &kt_model::GenState) -> bool {
        false
    }

    /// Span: a frame for EVERY key (keys are aligned to the grid, strictly
    /// increasing). The frame semantics for key k are as in read_video_frame
    /// (the greatest pts <= k). The scheduler puts ALL frames into the cache — the GOP
    /// is decoded once per span (item 14/15). The default is a loop of single calls.
    fn read_video_span(
        &mut self,
        keys: &[Tick],
        quality: Option<Quality>,
        emit: &mut dyn FnMut(Tick, VideoFrame),
    ) -> Result<(), MediaError> {
        for &k in keys {
            match self.read_video_frame(k, quality) {
                Ok(f) => emit(k, f),
                Err(MediaError::OutOfRange) => {}
                Err(e) => return Err(e),
            }
        }
        Ok(())
    }

    /// A span at SEVERAL decode qualities (export-throughput D7): `keys` are (key, quality),
    /// ordered by key, every (key, quality) once. The frame for each pair is the one
    /// `read_video_span` gives at that quality. A file decodes each picture once and converts it
    /// to every quality asked at it; the default runs a span per quality.
    fn read_video_span_qualities(
        &mut self,
        keys: &[(Tick, Quality)],
        emit: &mut dyn FnMut(Tick, Quality, VideoFrame),
    ) -> Result<(), MediaError> {
        let mut by_q: std::collections::BTreeMap<Quality, Vec<Tick>> = Default::default();
        for &(k, q) in keys {
            by_q.entry(q).or_default().push(k);
        }
        for (q, ks) in by_q {
            self.read_video_span(&ks, Some(q), &mut |k, f| emit(k, q, f))?;
        }
        Ok(())
    }
}

/// Frames in a level-0 block of the peak pyramid (docs/media-index.md).
pub const PEAK_BLOCK_FRAMES: usize = 256;

pub mod cache_folder;
pub mod copy;
pub mod factory;
pub mod frame_alloc;
pub mod ffmpeg;
pub mod generator;
pub mod index;
pub mod listen;
#[cfg(feature = "ffmpeg")]
pub mod muxer;
// The 3×5 font moved into the plugin API with the generators (plugin-api-stage1, D13).
pub(crate) use kt_plugin_api::pixfont;
pub mod old_sidecar;
pub mod placeholder;
pub mod segment;
#[cfg(feature = "ffmpeg")]
pub mod sync;
pub mod surface;
pub mod synthetic;
