//! A bridge to the system FFmpeg through kt-ffmpeg (runtime loading, dlopen).
//!
//! Only the adaptation to the `MediaSource` trait is here; all the work with libav*
//! (including the choice of the major version 6/7/8/9) is in the kt-ffmpeg crate.
//! INVARIANT: the binary is not linked against libav*, so the same executable
//! works on systems with different FFmpeg versions.

pub use kt_ffmpeg::{decode_device, decode_device_env, set_decode_device};

// the deep leaves' salt is the mapping pipeline without the tone map (hdr-sources-to-sdr D8):
// the two constants bump together, whatever crate each lives in
const _: () = assert!(kt_ffmpeg::hdr::HDR_MAP_VERSION + 1 == crate::index::DEEP_PIXELS_VERSION);

use crate::{AudioBurst, MediaError, MediaInfo, MediaSource, Quality, VideoFrame};
use kt_time::{AUDIO_BURST_FRAMES, AUDIO_CHANNELS, Tick};

pub struct FfmpegSource {
    inner: kt_ffmpeg::Source,
    info: MediaInfo,
    /// The source frame size: used when quality = None.
    src_size: (u32, u32),
    /// The stream format has alpha (R.67): the frame goes into the composite with it.
    has_alpha: bool,
    /// The file's path, for a second decoder (export-throughput D9).
    path: String,
    /// The file as it was opened (durable-moment-key D1): a decoder made again reopens its codec; one opened
    /// later by the path is kept only while the same file lies there (`cursor_for`).
    ident: Option<crate::SourceIdent>,
    /// What its pictures are named by (hdr-sources-to-sdr D5), and what it says of its colour.
    named: Option<crate::SourceIdent>,
    colour: Option<crate::ColourFacts>,
    /// What its proof on a device is kept under: the file's identity, or a segment's coding (a refusal: the file's).
    proof_key: u64,
    /// More decoders of this file, opened by a multi-quality span when one file is read at two
    /// places at once (a picture-in-picture of the same footage, a reel): one decoder
    /// ping-ponged between them, seeking and decoding a GOP for every frame. Owned like `inner`.
    cursors: Vec<kt_ffmpeg::Source>,
    /// When each decoder last read a run (a counter of runs, not a clock).
    cursor_used: [u64; MAX_CURSORS],
    runs: u64,
    /// Opened for the device (hw-segment-decode): the decoders added later open the same way.
    hw: bool,
    /// The device was asked for this file: at the first picture read (device-decode-sources D2).
    asked: bool,
    /// The settings it was opened with: its later decoders open under them (found-defects 1064).
    settings: kt_ffmpeg::DecodeSettings,
    /// Its entry of [`decoding_now`], once a device was asked for it.
    live: Option<Live>,
}

type Decoding = std::collections::BTreeMap<u64, (String, Result<String, String>)>;
static DECODING: std::sync::Mutex<Decoding> = std::sync::Mutex::new(Decoding::new());

/// The open sources a device was asked for, by file name, and what decodes each: the device's name, or why
/// the processor (Diagnostics).
pub fn decoding_now() -> Vec<(String, Result<String, String>)> {
    let mut v: Vec<_> = DECODING.lock().unwrap().values().cloned().collect();
    v.sort();
    v.dedup();
    v
}

/// A source's entry of [`decoding_now`].
struct Live {
    id: u64,
    by: kt_ffmpeg::VideoDecode,
}

impl Live {
    fn new(path: &str, by: kt_ffmpeg::VideoDecode) -> Live {
        static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let id = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let name = std::path::Path::new(path).file_name().map_or_else(|| path.to_string(), |n| n.to_string_lossy().into());
        DECODING.lock().unwrap().insert(id, (name, said(&by)));
        Live { id, by }
    }

    fn now(&mut self, by: kt_ffmpeg::VideoDecode) {
        if self.by != by {
            if let Some(e) = DECODING.lock().unwrap().get_mut(&self.id) {
                e.1 = said(&by);
            }
            self.by = by;
        }
    }
}

impl Drop for Live {
    fn drop(&mut self) {
        DECODING.lock().unwrap().remove(&self.id);
    }
}

fn said(d: &kt_ffmpeg::VideoDecode) -> Result<String, String> {
    match d {
        kt_ffmpeg::VideoDecode::Hardware(d) => Ok(d.clone()),
        kt_ffmpeg::VideoDecode::Software(why) => Err(why.clone()),
    }
}

/// A file as it lies now: its NAME (the store lies in the project's folder and must still hit after that
/// folder moved), size and modification time.
fn file_ident(path: &str) -> Option<crate::SourceIdent> {
    let p = std::path::Path::new(path);
    let md = std::fs::metadata(p).ok()?;
    let t = md.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?;
    let name = p.file_name()?.to_string_lossy();
    Some(crate::SourceIdent::of(&format!("file|{name}|{}|{}", md.len(), t.as_nanos())))
}

/// What a file says of its colour (hdr-sources-to-sdr D6).
fn colour_of(p: &kt_ffmpeg::Probe) -> Option<crate::ColourFacts> {
    use crate::ColourPath;
    use kt_ffmpeg::colour::{Gamut, Path, PeakFrom};
    if !p.has_video {
        return None;
    }
    let path = match p.path {
        Path::Sdr => ColourPath::Sdr,
        Path::Pq { .. } => ColourPath::Pq,
        Path::Hlg { .. } => ColourPath::Hlg,
        Path::Wide { from: Gamut::P3, .. } => ColourPath::WideP3,
        Path::Wide { .. } => ColourPath::Wide2020,
    };
    let t = p.colour_tags;
    Some(crate::ColourFacts {
        transfer: t.transfer,
        primaries: t.primaries,
        matrix: t.matrix,
        full_range: p.colour.full_range,
        peak: p.peak.map(|(n, from)| {
            let from = match from {
                PeakFrom::MaxCll => "MaxCLL",
                PeakFrom::Mastering => "mastering display",
                PeakFrom::Default => "not stated",
            };
            (n, from)
        }),
        path,
        unmapped: t.unmapped().filter(|_| path == ColourPath::Sdr),
    })
}

/// The name of a source's pictures (D5): a mapped one's carries the map's version, any other's is the file's.
fn named(i: Option<crate::SourceIdent>, p: &kt_ffmpeg::Probe) -> Option<crate::SourceIdent> {
    match p.path {
        kt_ffmpeg::colour::Path::Sdr => i,
        _ => i.map(|i| crate::SourceIdent::of(&format!("map{}|{:x}", kt_ffmpeg::hdr::HDR_MAP_VERSION, i.key))),
    }
}

/// A file's identity as kt-ffmpeg's number of it; a file with none is proven for nobody.
fn ident_key(i: Option<crate::SourceIdent>) -> u64 {
    i.map_or(0, |i| i.key)
}

fn remember(key: u64, proof: Option<(String, kt_ffmpeg::Verdict)>) {
    if let Some((device, verdict)) = proof {
        kt_ffmpeg::remember_proof(key, &device, verdict);
    }
}

/// A file's pictures in order, decoded on the device where it may (a copy's making).
pub(crate) fn raw_on_device(path: &str) -> Result<kt_ffmpeg::Source, kt_ffmpeg::FfError> {
    let ident = file_ident(path);
    let mut s = kt_ffmpeg::Source::open_hw(path, None, ident_key(ident))?;
    let proof = s.take_proof();
    if file_ident(path) == ident {
        remember(ident_key(ident), proof);
    }
    trace_open(path, &s);
    Ok(s)
}

/// A decoder of a file and the device, in the trace (device-decode-sources D7).
fn trace_open(path: &str, s: &kt_ffmpeg::Source) {
    use kt_time::trace::{self, Ev, decode_open};
    if !trace::on() {
        return;
    }
    let file = std::path::Path::new(path).file_name().map_or_else(|| path.into(), |n| n.to_string_lossy());
    let rec = trace::ev(Ev::DecodeOpen).id(trace::name(&file) as u64);
    match s.video_decode() {
        kt_ffmpeg::VideoDecode::Hardware(d) => rec.aux(decode_open::DEVICE).a(s.surface_bytes()).b(trace::name(&d) as u64).emit(),
        kt_ffmpeg::VideoDecode::Software(why) => rec.aux(decode_open::PROCESSOR).b(trace::name(&why) as u64).emit(),
    }
}

impl Drop for FfmpegSource {
    fn drop(&mut self) {
        use kt_time::trace::{self, Ev, decode_open};
        if !self.asked || !trace::on() {
            return;
        }
        let file = std::path::Path::new(&self.path).file_name().map_or_else(Default::default, |n| n.to_string_lossy());
        let s = crate::MediaSource::decode_stats(self);
        trace::ev(Ev::DecodeOpen).id(trace::name(&file) as u64).aux(decode_open::CLOSED).a(s.device).b(s.processor).c(s.transfer_ns).emit();
    }
}

/// Decoders per file at most (D9): each 4K decoder holds its threads' frame pools.
const MAX_CURSORS: usize = 4;

/// The pictures a file's decoders may stand on together (decode-waste D3): two decoders of a 4K
/// file, as many decoders of a smaller one as fit the same pixels, at least two, at most
/// `MAX_CURSORS`. A decoder's frame pool grows with its picture, so a 1080p file's four
/// decoders hold what a 4K file's two do.
const CURSOR_PIXELS: u64 = 2 * 3840 * 2160;

pub fn cursors_for_size((w, h): (u32, u32)) -> usize {
    let px = (w as u64 * h as u64).max(1);
    ((CURSOR_PIXELS / px) as usize).clamp(2, MAX_CURSORS)
}

impl From<kt_ffmpeg::FfError> for MediaError {
    fn from(e: kt_ffmpeg::FfError) -> MediaError {
        match e {
            kt_ffmpeg::FfError::OutOfRange => MediaError::OutOfRange,
            other => MediaError::Decode(other.to_string()),
        }
    }
}

impl FfmpegSource {
    pub fn open(path: &str) -> Result<FfmpegSource, MediaError> {
        Self::from_inner(path, kt_ffmpeg::Source::open(path)?)
    }

    /// Open for decoding on the platform's device (device-decode-sources): the source copies. Where the
    /// device may not, the processor, and `video_decode` says why.
    pub fn open_hw(path: &str) -> Result<FfmpegSource, MediaError> {
        let mut s = Self::open(path)?;
        s.hw = true;
        s.ask_device()?;
        Ok(s)
    }

    /// [`FfmpegSource::open_hw`] of a segment of the disk tier: every frame of it is a keyframe of one encoder at one
    /// size, so the device is proven once per coding, not once per file on the way to the screen.
    pub fn open_segment(path: &str) -> Result<FfmpegSource, MediaError> {
        let mut s = Self::open(path)?;
        s.hw = true;
        s.proof_key = s.inner.coding().unwrap_or(s.proof_key);
        s.ask_device()?;
        Ok(s)
    }

    /// [`FfmpegSource::open_indexed`], its pictures on the platform's device where it may: asked for at the
    /// first picture read, on the thread that reads it.
    pub fn open_for_device(path: &str, db: Option<&mut crate::index::MediaStore>) -> Result<FfmpegSource, MediaError> {
        let mut s = Self::open_indexed(path, db)?;
        s.hw = true;
        Ok(s)
    }

    /// Ask the device for this file, once. The proof made of it stands under the identity the source was
    /// opened with, while that is still the file's (device-decode-sources D2).
    fn ask_device(&mut self) -> Result<(), MediaError> {
        if !self.hw || std::mem::replace(&mut self.asked, true) {
            return Ok(());
        }
        let (path, file, key) = (&self.path, ident_key(self.ident), self.proof_key);
        kt_ffmpeg::with_decode_settings(self.settings, || self.inner.use_device(path, file, key))?;
        let proof = self.inner.take_proof();
        if proof.is_some() && file_ident(&self.path) == self.ident {
            self.remember(proof);
        }
        trace_open(&self.path, &self.inner);
        self.live = Some(Live::new(&self.path, self.inner.video_decode()));
        Ok(())
    }

    /// What a coding's files are proven by stands for all of them, what one is refused for is its own.
    fn remember(&self, proof: Option<(String, kt_ffmpeg::Verdict)>) {
        // (a device whose samples differ does for every file of the coding)
        let shared = proof.as_ref().is_some_and(|p| p.1.as_ref().err().is_none_or(|why| kt_ffmpeg::is_devices(why)));
        remember(if shared { self.proof_key } else { ident_key(self.ident) }, proof);
    }

    /// What decodes this source's pictures: the device only when every decoder of the file is on it
    /// (a decoder `cursor_for` added opens as the first did).
    pub fn video_decode(&self) -> kt_ffmpeg::VideoDecode {
        std::iter::once(&self.inner)
            .chain(&self.cursors)
            .map(|s| s.video_decode())
            .find(|d| matches!(d, kt_ffmpeg::VideoDecode::Software(_)))
            .unwrap_or_else(|| self.inner.video_decode())
    }

    /// Opening through the sidecar index DB: the packet index (the pts of audio packets
    /// and video keyframes) is taken from the DB if the file has not changed, and the full
    /// scan pass over the file disappears (a fast opening of large files).
    /// After a fresh scan the index is saved into the DB. Any DB error is a
    /// CACHE error: we silently fall back to the ordinary open with a scan.
    pub fn open_indexed(
        path: &str,
        db: Option<&mut crate::index::MediaStore>,
    ) -> Result<FfmpegSource, MediaError> {
        let Some(db) = db else { return Self::open(path) };
        let Ok((mid, status)) = db.ensure_media(std::path::Path::new(path)) else {
            return Self::open(path);
        };
        if status == crate::index::MediaEntryStatus::Reused
            && let (Ok(Some(audio)), Ok(Some(video))) =
                (db.packet_index(mid, "audio"), db.packet_index(mid, "video"))
        {
            let prebuilt = kt_ffmpeg::PrebuiltIndex { audio_pts: audio, video_keyframes: video, hdr_peak: None };
            return Self::from_inner(path, kt_ffmpeg::Source::open_with_index(path, Some(prebuilt))?);
        }
        let src = Self::open(path)?;
        let (audio, video) = src.inner.packet_index();
        let _ = db.put_packet_index(mid, "audio", audio);
        let _ = db.put_packet_index(mid, "video", video);
        Ok(src)
    }

    /// The stream's pictures have alpha (R.67).
    pub fn has_alpha(&self) -> bool {
        self.has_alpha
    }

    /// The index came from the DB (no scan was performed): diagnostics/test 34.
    pub fn index_was_prebuilt(&self) -> bool {
        self.inner.index_was_prebuilt()
    }

    /// (pts of audio packets, pts of video keyframes): a check in test 34.
    pub fn packet_index(&self) -> (&[i64], &[i64]) {
        self.inner.packet_index()
    }

    fn from_inner(path: &str, inner: kt_ffmpeg::Source) -> Result<FfmpegSource, MediaError> {
        let p = inner.probe();
        let info = MediaInfo {
            duration: p.duration,
            has_video: p.has_video,
            has_audio: p.has_audio,
            fps: p.fps,
            width: p.width,
            height: p.height,
            sar: p.sar,
            still: p.still,
            start_tc: p.start_tc,
        };
        let src_size = (p.width.max(2), p.height.max(2));
        let has_alpha = p.has_alpha;
        let colour = colour_of(p);
        let ident = file_ident(path);
        let named = named(ident, p);
        if let Some(c) = colour
            && kt_time::trace::on()
        {
            use kt_time::trace::{self, Ev, decode_open};
            let file = std::path::Path::new(path).file_name().map_or_else(|| path.into(), |n| n.to_string_lossy());
            trace::ev(Ev::DecodeOpen)
                .id(trace::name(&file) as u64)
                .aux(decode_open::COLOUR)
                .a(c.peak.map_or(0, |p| p.0 as u64))
                .b(trace::name(&c.said()) as u64)
                .emit();
        }
        Ok(FfmpegSource {
            inner,
            info,
            src_size,
            has_alpha,
            ident,
            named,
            colour,
            proof_key: ident_key(ident),
            path: path.to_string(),
            cursors: Vec::new(),
            cursor_used: [0; MAX_CURSORS],
            runs: 0,
            hw: false,
            asked: false,
            settings: kt_ffmpeg::opening_settings(),
            live: None,
        })
    }

    /// The decoder for a run of keys starting at `start` (D9): the one that reaches it by
    /// decoding on (the nearest behind it, within the forward bound). Else a fresh one while the
    /// file has fewer than `cursors_for_size` (decode-waste D3), when no decoder is free to go:
    /// every one stands ahead of `start` (a place behind the others), has read a key of this
    /// request (`since`: the request's first run) or is the one a later key of it would be given.
    /// Else the free one standing longest unused — a key ahead of it is a seek forward, so a sweep
    /// (the filmstrip, a jump) keeps one decoder. Ties go to the lower index — the choice is a
    /// function of the requests, never of timing.
    fn cursor_for(&mut self, start: Tick, later: &[(Tick, u32, u32, bool)], since: u64) -> usize {
        let all = 1 + self.cursors.len();
        let src = |i: usize| if i == 0 { &self.inner } else { &self.cursors[i - 1] };
        let at = |i: usize| src(i).video_cursor();
        let nearest = |t: Tick| (0..all).filter_map(|i| src(i).video_reach(t).map(|d| (d, i))).min().map(|(_, i)| i);
        if let Some(i) = nearest(start) {
            return i;
        }
        if let Some(i) = (0..all).find(|&i| at(i).is_none()) {
            return i;
        }
        let wanted = |i: usize| later.iter().any(|k| nearest(k.0) == Some(i));
        let held = |i: usize| self.cursor_used[i] >= since || wanted(i);
        let behind_all = (0..all).all(|i| at(i).is_some_and(|t| t.0 > start.0));
        if (behind_all || (0..all).all(held)) && all < cursors_for_size(self.src_size) {
            let (a, v) = self.inner.packet_index();
            let prebuilt = kt_ffmpeg::PrebuiltIndex {
                audio_pts: a.to_vec(),
                video_keyframes: v.to_vec(),
                hdr_peak: self.inner.probe().peak,
            };
            let opened = kt_ffmpeg::with_decode_settings(self.settings, || match self.hw {
                true => kt_ffmpeg::Source::open_with_index(&self.path, Some(prebuilt)).and_then(|mut s| {
                    s.use_device(&self.path, ident_key(self.ident), self.proof_key)?;
                    Ok(s)
                }),
                false => kt_ffmpeg::Source::open_with_index(&self.path, Some(prebuilt)),
            });
            // the path may hold another file by now: a decoder of that one is not this source's
            // (found-defects 1065); looked at after the open, which read what lies there
            if let Ok(mut s) = opened
                && file_ident(&self.path) == self.ident
            {
                self.remember(s.take_proof());
                if self.hw {
                    trace_open(&self.path, &s);
                }
                self.cursors.push(s);
                return all;
            }
        }
        // the decoder this request still holds keeps its place: the least recently used one may
        // stand right behind the next run
        (0..all).min_by_key(|&i| (wanted(i), self.cursor_used[i] >= since, self.cursor_used[i], i)).unwrap_or(0)
    }

    /// Does decoder `c`, having read `at`, read `next` on in the same run: it reaches it by
    /// decoding on and no other decoder already stands nearer (decode-waste D2).
    fn goes_on(&self, c: usize, at: Tick, next: Tick) -> bool {
        let src = |i: usize| if i == 0 { &self.inner } else { &self.cursors[i - 1] };
        let Some(d) = src(c).video_reach_from(at, next) else { return false };
        !(0..1 + self.cursors.len()).any(|i| i != c && src(i).video_reach(next).is_some_and(|e| e < d))
    }
}

impl FfmpegSource {
    /// How many times the audio sought (t1762).
    pub fn audio_debug_seeks(&self) -> u64 {
        self.inner.audio_debug_seeks()
    }

    /// The pictures the device gave, and their way to memory, ns: all decoders of the file together.
    pub fn device_pictures(&self) -> (u64, u64) {
        self.cursors.iter().fold(self.inner.device_pictures(), |(n, t), c| {
            let (n2, t2) = c.device_pictures();
            (n + n2, t + t2)
        })
    }

    /// Each decoder's threads and what decodes it (t3305).
    pub fn decoder_list(&self) -> Vec<(String, kt_ffmpeg::VideoDecode)> {
        std::iter::once(&self.inner).chain(&self.cursors).map(|s| (s.threads(), s.video_decode())).collect()
    }

    /// How many decoders the file holds open (decode-waste D3, t2884).
    pub fn decoders(&self) -> usize {
        1 + self.cursors.len()
    }

    /// (backward_reopens, frames_decoded): diagnostics of test 21.
    /// All decoders of the file together (export-throughput D9).
    pub fn decode_debug_stats(&self) -> (u64, u64) {
        self.cursors.iter().fold(self.inner.video_debug_stats(), |(r, d), c| {
            let (r2, d2) = c.video_debug_stats();
            (r + r2, d + d2)
        })
    }
}

/// The version of the loaded FFmpeg (for the perf panel/diagnostics).
pub fn backend_info() -> Option<kt_ffmpeg::BackendInfo> {
    kt_ffmpeg::backend_info()
}

/// The reason FFmpeg did not load (for the message to the user).
pub fn backend_error() -> Option<String> {
    kt_ffmpeg::backend_error()
}

/// The cumulative (opens, packet_reads) of the FFmpeg layer: the perf panel
/// differentiates them by time (a port of the v1 avcpp metrics).
pub fn io_stats() -> (u64, u64) {
    kt_ffmpeg::iostats::snapshot()
}

impl MediaSource for FfmpegSource {
    fn info(&self) -> &MediaInfo {
        &self.info
    }

    fn read_audio_burst(&mut self, idx: i64) -> Result<AudioBurst, MediaError> {
        let mut burst = AudioBurst::silence(idx);
        // A PICTURE has no sound by nature, and this is not a read error (R.67):
        // an event with a still MUST play silence, like a placeholder, and not
        // bring down the mix with an “out of range” refusal.
        if self.info.still {
            return Ok(burst);
        }
        self.inner.read_audio_burst(idx, &mut burst.data[..])?;
        Ok(burst)
    }

    fn read_video_frame(
        &mut self,
        pts: Tick,
        quality: Option<Quality>,
    ) -> Result<VideoFrame, MediaError> {
        // A PICTURE has the same frame at any tick (R.67): asking the demuxer for a
        // position that is not in the file is a sure way to get
        // “no frame” and an eternal “Loading…” over the event.
        let pts = if self.info.still { Tick::ZERO } else { pts };
        let (w, h) = self.size_of(quality);
        let deep = quality.is_some_and(|q| q.deep);
        let mut out = None;
        self.read_runs(&[(pts, w, h, deep)], &mut |_, _, f| out = Some(f))?;
        out.ok_or(MediaError::OutOfRange)
    }

    fn identity(&self) -> Option<crate::SourceIdent> {
        self.named
    }

    fn colour(&self) -> Option<crate::ColourFacts> {
        self.colour
    }

    fn rest(&mut self) {
        self.inner.rest();
        for c in &mut self.cursors {
            c.rest();
        }
        let by = self.video_decode();
        if let Some(live) = &mut self.live {
            live.now(by);
        }
    }

    fn decode_stats(&self) -> crate::DecodeStats {
        let (device, transfer_ns) = self.device_pictures();
        let by = (self.info.has_video && self.decode_debug_stats().1 > 0).then(|| said(&self.video_decode()));
        crate::DecodeStats { device, transfer_ns, processor: self.decode_debug_stats().1.saturating_sub(device), by }
    }

    fn keyframe_before(&self, pts: Tick) -> Option<Tick> {
        self.inner.keyframe_before(pts)
    }

    fn video_end(&self) -> Option<Tick> {
        self.inner.video_end()
    }

    fn read_video_span(
        &mut self,
        keys: &[Tick],
        quality: Option<Quality>,
        emit: &mut dyn FnMut(Tick, VideoFrame),
    ) -> Result<(), MediaError> {
        let (w, h) = self.size_of(quality);
        let deep = quality.is_some_and(|q| q.deep);
        let sized: Vec<(Tick, u32, u32, bool)> = keys.iter().map(|k| (*k, w, h, deep)).collect();
        self.read_runs(&sized, &mut |k, _, f| emit(k, f))
    }

    fn read_video_span_qualities(
        &mut self,
        keys: &[(Tick, Quality)],
        emit: &mut dyn FnMut(Tick, Quality, VideoFrame),
    ) -> Result<(), MediaError> {
        // one forward pass over every size (D7); the FORM of each key rides its (pts, size)
        // (hdr-sources-to-sdr D8) — the insert must land at the form the order asked at,
        // or a deep plan would miss for ever
        let sized: Vec<(Tick, u32, u32, bool)> =
            keys.iter().map(|(k, q)| (*k, q.width, q.height, q.deep)).collect();
        let form = |k: Tick, size: (u32, u32)| {
            keys.iter()
                .find(|(kk, q)| *kk == k && (q.width, q.height) == size)
                .map(|(_, q)| q.deep)
                .unwrap_or(false)
        };
        self.read_runs(&sized, &mut |k, (width, height), f| {
            let deep = form(k, (width, height));
            emit(k, Quality { width, height, deep }, f)
        })
    }
}

impl FfmpegSource {
    /// The decode size asked: `None` is the source's native one.
    fn size_of(&self, quality: Option<Quality>) -> (u32, u32) {
        quality.map_or(self.src_size, |q| (q.width, q.height))
    }

    /// Every video read of the file, a frame, a span or a span at several sizes (decode-waste D4):
    /// runs, each to its own decoder (D9). A run goes on while its decoder, standing at the run's
    /// last key, is the nearest that reaches the next one (D2) — two places of one file read in one
    /// chunk keep a decoder each instead of one walking between them — and every key decides
    /// between decoding on and seeking (`read_video_span_sizes`).
    fn read_runs(
        &mut self,
        sized: &[(Tick, u32, u32, bool)],
        emit: &mut dyn FnMut(Tick, (u32, u32), VideoFrame),
    ) -> Result<(), MediaError> {
        self.ask_device()?;
        let has_alpha = self.has_alpha;
        let since = self.runs + 1;
        let mut i = 0;
        while i < sized.len() {
            self.runs += 1;
            let c = self.cursor_for(sized[i].0, &sized[i + 1..], since);
            self.cursor_used[c] = self.runs;
            let mut j = i + 1;
            while j < sized.len() && (sized[j].0 == sized[j - 1].0 || self.goes_on(c, sized[j - 1].0, sized[j].0)) {
                j += 1;
            }
            let src = if c == 0 { &mut self.inner } else { &mut self.cursors[c - 1] };
            src.read_video_span_sizes(&sized[i..j], &mut |k, size, f| {
                // the TRUTH about alpha (R.67): the stream format knows it, and the composite can mix it
                let from = f.from_device;
                let frame = match f.deep {
                    false => VideoFrame::rgba8(f.pts, f.width, f.height, f.rgba.into_boxed_slice(), has_alpha),
                    // the deep form's f16 bits of linear BT.2020 (hdr-sources-to-sdr D10)
                    true => VideoFrame::rgba16f(f.pts, f.width, f.height, f.rgba.into_boxed_slice(), has_alpha),
                };
                crate::handing_over(from, || emit(k, size, frame))
            })?;
            i = j;
        }
        // a fault, or room that came
        let by = self.live.as_ref().map(|_| self.video_decode());
        if let (Some(live), Some(by)) = (&mut self.live, by) {
            live.now(by);
        }
        Ok(())
    }
}

const _: () = assert!(AUDIO_BURST_FRAMES * AUDIO_CHANNELS > 0);
