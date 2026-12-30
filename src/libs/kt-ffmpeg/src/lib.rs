//! kt-ffmpeg: runtime layer over the system FFmpeg (majors 6/7/8/9).
//!
//! INVARIANT: the binary does NOT link to libav* (`ldd kt-app | grep libav` is empty).
//! Libraries are loaded via dlopen on first use, the version is determined by
//! `avcodec_version()`, and the struct types are taken from the
//! corresponding version module (bindgen over the vendored headers
//! `vendor/ffmpeg-N/include`). Thanks to this, one and the same executable
//! works on a system with any supported FFmpeg and uses
//! all of its hardware acceleration.

pub mod api;
pub mod colour;
pub mod encoders;
pub mod format;
pub mod gop;
pub mod hdr;
pub mod hw_trial;
pub mod layout;
pub mod surface;
pub mod loader;
pub mod nal;
pub mod search;

/// The process-wide threads of a video decoder opened from now on: 0 asks libavcodec's auto
/// (gpu-render-hardening, D1). Auto is 16 on a big machine, and a VP9 file in 4K then holds gigabytes
/// of frames: the preview sets a render's count here (memory-ledger D11); a render opens its own
/// sources inside [`with_decode_settings`].
pub fn set_decode_threads(n: u32) {
    DECODE_THREADS.store(n, std::sync::atomic::Ordering::Relaxed);
}

static DECODE_THREADS: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

/// The threads a video decoder opened now takes (0 — auto).
pub fn decode_threads_set() -> u32 {
    DECODE_THREADS.load(std::sync::atomic::Ordering::Relaxed)
}

/// The process-wide threads that convert the pictures of a multi-size span to RGBA
/// (render-speed-no-card D2): 1 converts on the decoder's own thread. The preview sets it; a render
/// takes its own in [`with_decode_settings`]. The conversion took four times the decoding on the
/// showcase, and it held the render back wherever the composite was cheap.
pub fn set_rgba_threads(n: u32) {
    RGBA_THREADS.store(n, std::sync::atomic::Ordering::Relaxed);
}

static RGBA_THREADS: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(1);

/// The conversion threads a source opened now takes (tests).
pub fn rgba_threads_set() -> u32 {
    RGBA_THREADS.load(std::sync::atomic::Ordering::Relaxed)
}

/// A source's decoder settings (gpu-arbiter, row 94): the threads of a video decoder (0 — auto), of the
/// RGBA conversion of a span, and whether a device may decode (device-decode-sources D11).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DecodeSettings {
    pub decode_threads: u32,
    pub rgba_threads: u32,
    pub device: bool,
    /// A render's: the surfaces of its decoders are counted apart from the preview's (device-decode-sources D4).
    pub claim: bool,
}

/// The person's choice "Decode video on the card" (device-decode-sources D11), for sources opened from now
/// on. `KT_DECODE_DEVICE=off|on` wins over it ([`decode_device`]).
pub fn set_decode_device(on: bool) {
    DECODE_DEVICE.store(on, std::sync::atomic::Ordering::Relaxed);
}

static DECODE_DEVICE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);

/// What the environment says of it, read once.
pub fn decode_device_env() -> Option<bool> {
    static ENV: std::sync::OnceLock<Option<bool>> = std::sync::OnceLock::new();
    *ENV.get_or_init(|| match std::env::var("KT_DECODE_DEVICE").as_deref() {
        Ok("off") => Some(false),
        Ok("on") => Some(true),
        _ => None,
    })
}

/// May a source opened now decode on the card: the environment's word, else the person's.
pub fn decode_device() -> bool {
    decode_device_env().unwrap_or_else(|| DECODE_DEVICE.load(std::sync::atomic::Ordering::Relaxed))
}

thread_local! {
    static SCOPED: std::cell::Cell<Option<DecodeSettings>> = const { std::cell::Cell::new(None) };
}

/// Open sources inside `f` with `s` (gpu-arbiter, row 94): a source reads its settings when it is
/// opened, on the opening thread, and keeps them for its reopens. The render window opened its sources
/// between two process-wide sets, and a preview source opened meanwhile on another thread took the
/// render's settings (or the reset ones the render then got); scoped to the thread, nobody else's
/// opening sees them.
pub fn with_decode_settings<R>(s: DecodeSettings, f: impl FnOnce() -> R) -> R {
    struct Restore(Option<DecodeSettings>);
    impl Drop for Restore {
        fn drop(&mut self) {
            SCOPED.with(|c| c.set(self.0));
        }
    }
    let _restore = Restore(SCOPED.with(|c| c.replace(Some(s))));
    f()
}

/// The settings a source opened now on this thread takes: the scope's, else the process-wide ones.
pub fn opening_settings() -> DecodeSettings {
    SCOPED.with(|c| c.get()).unwrap_or_else(|| DecodeSettings {
        decode_threads: DECODE_THREADS.load(std::sync::atomic::Ordering::Relaxed),
        rgba_threads: RGBA_THREADS.load(std::sync::atomic::Ordering::Relaxed),
        device: decode_device(),
        claim: false,
    })
}

pub(crate) fn rgba_threads() -> usize {
    opening_settings().rgba_threads.max(1) as usize
}

/// What the `threads` option of a video decoder says.
pub(crate) fn decode_threads() -> String {
    match opening_settings().decode_threads {
        0 => "auto".to_string(),
        n => n.to_string(),
    }
}

#[cfg(test)]
mod settings_tests {
    use super::*;

    /// Test t2262 (gpu-arbiter, row 94): a render's settings hold for the thread that opens its
    /// sources, inside its scope only; another thread opening at the same time takes the defaults.
    #[test]
    fn t2262_a_renders_decoder_settings_are_its_own() {
        let render = DecodeSettings { decode_threads: 3, rgba_threads: 5, device: true, claim: false };
        let (inside_tx, inside_rx) = std::sync::mpsc::channel();
        let (go_tx, go_rx) = std::sync::mpsc::channel::<()>();
        let h = std::thread::spawn(move || {
            with_decode_settings(render, || {
                inside_tx.send((decode_threads(), rgba_threads())).unwrap();
                // the other thread asks while this scope is open
                go_rx.recv().unwrap();
            });
            (decode_threads(), rgba_threads())
        });
        assert_eq!(inside_rx.recv().unwrap(), ("3".to_string(), 5));
        let other = std::thread::spawn(|| (decode_threads(), rgba_threads())).join().unwrap();
        assert_eq!(other, ("auto".to_string(), 1), "another thread's open took the render's settings");
        go_tx.send(()).unwrap();
        assert_eq!(h.join().unwrap(), ("auto".to_string(), 1), "the settings outlived the render's scope");
    }
}

#[cfg(test)]
mod device_tests {
    use super::*;

    /// Test t3624 (device-decode-sources D6): a picture its decoder marks damaged is not the device's to give, on any
    /// major.
    #[test]
    fn t3624_a_damaged_picture_is_known() {
        macro_rules! check {
            ($($m:ident)*) => {$({
                let mut f: $m::ffi::AVFrame = unsafe { core::mem::zeroed() };
                assert!(!$m::damaged(&f));
                f.decode_error_flags = 2;
                assert!($m::damaged(&f));
                f.decode_error_flags = 0;
                f.flags = $m::ffi::AV_FRAME_FLAG_CORRUPT as _;
                assert!($m::damaged(&f));
            })*};
        }
        check!(v6 v7 v8 v9);
    }

    /// Test t3627 (device-decode-sources D2): whoever asks of one thing at once shares one answer, another thing is
    /// asked meanwhile, and a wait that ran out is kept like any other for the moment.
    #[test]
    fn t3627_a_verdict_is_asked_once() {
        let asked = Asked(Default::default());
        let n = std::sync::atomic::AtomicU32::new(0);
        let gate = std::sync::Barrier::new(9);
        std::thread::scope(|s| {
            for i in 0..8 {
                let (asked, n, gate) = (&asked, &n, &gate);
                s.spawn(move || {
                    gate.wait();
                    let v = asked.ask(if i < 6 { "a" } else { "b" }, || {
                        n.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                        std::thread::sleep(std::time::Duration::from_millis(20));
                        hw_trial::Verdict::Refused(format!("{} in 5 s", hw_trial::NO_ANSWER))
                    });
                    assert!(matches!(v, hw_trial::Verdict::Refused(_)));
                });
            }
            gate.wait();
        });
        assert_eq!(n.load(std::sync::atomic::Ordering::Relaxed), 2, "one of each");
        // a minute later it is asked again
        let old = std::time::Instant::now().checked_sub(std::time::Duration::from_secs(61));
        let Some(old) = old else { return };
        let slot = asked.0.lock().unwrap()["a"].clone();
        slot.lock().unwrap().as_mut().unwrap().1 = old;
        assert_eq!(asked.ask("a", || hw_trial::Verdict::Passed(String::new())), hw_trial::Verdict::Passed(String::new()));
        slot.lock().unwrap().as_mut().unwrap().1 = old;
        assert_eq!(asked.ask("a", || unreachable!("an answer stands")), hw_trial::Verdict::Passed(String::new()));
    }
}

/// Cumulative activity counters of the FFmpeg layer (performance panel; port of the
/// avcpp metrics of v1: gAvcppOpenCalls/gAvcppPacketReads). Global per process, monotonic;
/// the UI differentiates them over time.
pub mod iostats {
    use std::sync::atomic::{AtomicU64, Ordering};
    /// Opens of demux contexts and decoders (including re-creations on seek).
    pub static OPENS: AtomicU64 = AtomicU64::new(0);
    /// Read packets (av_read_frame over all paths, including the scan).
    pub static PACKET_READS: AtomicU64 = AtomicU64::new(0);
    /// Nanoseconds spent converting decoded pictures to RGBA (`sws_scale` into the frame), all
    /// threads together — the share of decoding that is ours to parallelise (export-throughput D6).
    pub static RGBA_NS: AtomicU64 = AtomicU64::new(0);
    /// Decoded pictures converted to RGBA, and their pixels.
    pub static RGBA_FRAMES: AtomicU64 = AtomicU64::new(0);
    pub static RGBA_PIXELS: AtomicU64 = AtomicU64::new(0);
    /// Video pictures out of the decoder, the time spent getting them (demux + decode, all
    /// threads together), and backward seeks that recreated a decoder.
    pub static VDEC_FRAMES: AtomicU64 = AtomicU64::new(0);
    pub static VDEC_NS: AtomicU64 = AtomicU64::new(0);
    pub static VIDEO_REOPENS: AtomicU64 = AtomicU64::new(0);
    /// (opens, packet_reads)
    pub fn snapshot() -> (u64, u64) {
        (OPENS.load(Ordering::Relaxed), PACKET_READS.load(Ordering::Relaxed))
    }
}

use kt_time::Tick;

#[derive(Debug, thiserror::Error)]
pub enum FfError {
    /// The text is the search report plus the hint of the OS (`search::not_found_hint`).
    #[error("FFmpeg not found.\n{0}")]
    NotFound(String),
    #[error("loading FFmpeg: {0}")]
    Load(String),
    #[error("{0}")]
    Av(String),
    #[error("no such stream or position")]
    OutOfRange,
}

/// What was successfully loaded (for the performance panel and diagnostics).
#[derive(Debug, Clone)]
pub struct BackendInfo {
    pub major: u32,
    pub avcodec_version: (u32, u32, u32),
}

/// Media file info (duplicates kt_media::MediaInfo, but kt-ffmpeg
/// does not depend on kt-media — the bridge is done by kt-media).
#[derive(Debug, Clone, PartialEq)]
pub struct Probe {
    pub duration: Tick,
    pub has_video: bool,
    pub has_audio: bool,
    pub fps: Option<(u32, u32)>,
    /// Source frame size (0,0 if there is no video).
    pub width: u32,
    pub height: u32,
    /// Pixel aspect ratio of the stream (num/den), 1:1 if not set.
    pub sar: (u32, u32),
    /// SINGLE IMAGE (R.67): an image demuxer, video without sound and without its own duration.
    /// It has neither a frame grid nor an end of material —
    /// one frame is returned for any requested tick, like a stub.
    pub still: bool,
    /// The stream’s pixel format HAS ALPHA (R.67): PNG with transparency,
    /// ProRes 4444, WebM VP9 with alpha. The composite can blend it —
    /// before, it simply did not know about it (`has_alpha: false` was hard-coded).
    pub has_alpha: bool,
    /// The video stream's colour tags and how its YUV becomes RGB (source-colour-matrix): the
    /// stream-level answer; a picture's own tags, when it carries them, win at the conversion.
    pub colour_tags: colour::ColourTags,
    pub colour: colour::SourceColour,
    /// How the stream's pictures reach the working space (hdr-sources-to-sdr D1).
    pub path: colour::Path,
    /// A PQ stream's peak and what states it (D2).
    pub peak: Option<(u32, colour::PeakFrom)>,
    /// The source timecode of the first frame (multicam-convenience 2.1): the
    /// muxer's or the video stream's `timecode` tag, then a `tmcd` data
    /// stream's; drop-frame understood.
    pub start_tc: Option<Tick>,
}

/// The source timecode string's parse (multicam-convenience 2.1): the
/// separator carries the DROP-FRAME flag (`;`), the frame counter runs in the
/// rounded rate's space (30 for 30000/1001), and the DF-skipped frames are
/// added back — the answer is the CONTINUOUS frame index of the file's grid,
/// in ticks. `None` — not a timecode.
pub fn parse_timecode(s: &str, rate: (u32, u32)) -> Option<Tick> {
    let (num, den) = (i64::from(rate.0), i64::from(rate.1));
    if num <= 0 || den <= 0 {
        return None;
    }
    let drop = s.contains(';');
    let parts: Vec<&str> = s.split([':', ';']).collect();
    if parts.len() != 4 {
        return None;
    }
    let h: i64 = parts[0].trim().parse().ok()?;
    let m: i64 = parts[1].trim().parse().ok()?;
    let sec: i64 = parts[2].trim().parse().ok()?;
    let f: i64 = parts[3].trim().parse().ok()?;
    if h < 0 || m < 0 || sec < 0 || f < 0 || m >= 60 || sec >= 60 {
        return None;
    }
    // the tc's frame counter runs in the ROUNDED rate's space
    let fps_int = (num + den / 2) / den;
    if fps_int <= 0 {
        return None;
    }
    let m_total = h * 60 + m;
    let mut frames = (m_total * 60 + sec) * fps_int + f;
    if drop {
        // the DF convention skips fps_int/15 frames every minute except every
        // tenth; the skipped ones are part of the continuous index
        frames += (fps_int / 15) * (m_total - m_total / 10);
    }
    // a tick of the file's grid: 90000 × den / num
    Some(Tick(frames * i64::from(kt_time::TICK_HZ) * den / num))
}

/// Export configuration.
#[derive(Debug, Clone)]
pub struct MuxConfig {
    pub path: String,
    pub width: u32,
    pub height: u32,
    /// The video's frame rate, a rational (found-defects 823): 24000/1001 is written as itself, not as
    /// 24 — an integer grid made a 23.976 delivery impossible and a proxy of such footage drift.
    pub frame_rate: Rate,
    /// The video's time base, when the frames carry their own times (`write_video_frame_at`: a proxy
    /// keeps its source's pts, variable rate included); `None` — one tick a frame, `den/num` of the
    /// rate.
    pub time_base: Option<(i32, i32)>,
    /// CRF/CQ/QP — the meaning depends on the encoder (23 ≈ visually lossless).
    /// Ignored if video_bitrate is set.
    pub quality: u32,
    /// Target video bitrate, bit/s (None = CRF/CQ quality mode).
    pub video_bitrate: Option<u32>,
    pub audio_bitrate: u32,
    /// Forced encoder (otherwise automatic choice with hw priority).
    pub force_encoder: Option<String>,
    /// The video encoder's threads (export-throughput D3): 0 = the encoder decides (`auto`),
    /// 1 = one thread (the former export, `ExportOptions.serial`).
    pub threads: u32,
    /// Container, codec, rate mode, GOP, depth, colour, audio codec, metadata (render-settings D1).
    pub format: format::OutputFormat,
}

/// A frame rate as `num/den` frames a second (found-defects 823).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rate {
    pub num: u32,
    pub den: u32,
}

impl Rate {
    /// A whole number of frames a second.
    pub const fn whole(fps: u32) -> Rate {
        Rate { num: fps, den: 1 }
    }

    /// The nearest whole frames a second (a GOP in seconds counted in frames).
    pub fn rounded(self) -> u32 {
        ((self.num as u64 + self.den as u64 / 2) / self.den.max(1) as u64).max(1) as u32
    }
}

/// Chosen encoder (for display in the UI).
#[derive(Debug, Clone)]
pub struct EncoderChoice {
    pub name: String,
    pub hardware: bool,
}

/// Ready packet index (from the kt-media sidecar DB): pts of audio packets and
/// pts of video keyframes in the timebase of the corresponding streams, sorted.
/// Valid only for a byte-for-byte identical file (identity is checked by the
/// caller via xxhash/size) — the pts are bound to the container.
#[derive(Debug, Clone, Default)]
pub struct PrebuiltIndex {
    pub audio_pts: Vec<i64>,
    pub video_keyframes: Vec<i64>,
    /// The peak another decoder of the file read (hdr-sources-to-sdr D2); `None` — not read yet.
    pub hdr_peak: Option<(u32, colour::PeakFrom)>,
}

/// Frame in RGBA.
pub struct RgbaFrame {
    pub pts: Tick,
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
    /// A device decoded it: its way to memory, ns. `None` — the processor did.
    pub from_device: Option<u64>,
    /// The DEEP form (hdr-sources-to-sdr D10): `rgba` is f16 of linear BT.2020, straight
    /// alpha, `w·h·8` bytes; otherwise RGBA8 of the working space, `w·h·4`.
    pub deep: bool,
}

/// A stream's own side data: FFmpeg 6.0 keeps it on the stream (6.1 mirrors it there), 7 and later in the codec's
/// parameters, whose struct 6.0 ends before it.
macro_rules! stream_side_data {
    (6) => {
        fn stream_side_data(st: &ffi::AVStream) -> &[ffi::AVPacketSideData] {
            match st.nb_side_data {
                n if n > 0 && !st.side_data.is_null() => unsafe { core::slice::from_raw_parts(st.side_data, n as usize) },
                _ => &[],
            }
        }
    };
    ($major:literal) => {
        fn stream_side_data(st: &ffi::AVStream) -> &[ffi::AVPacketSideData] {
            let p = unsafe { &*st.codecpar };
            match p.nb_coded_side_data {
                n if n > 0 && !p.coded_side_data.is_null() => unsafe { core::slice::from_raw_parts(p.coded_side_data, n as usize) },
                _ => &[],
            }
        }
    };
}
pub(crate) use stream_side_data;

type Peak = (u32, colour::PeakFrom);

/// A file's peak, read once in the process while the file lies there as it does: every open of an HDR10 file asks,
/// the sound's and the thumbnails' too. The file is looked at before it is opened, so a peak never stands under a
/// newer file's facts.
pub(crate) fn peak_once(path: &str, read: impl FnOnce() -> Option<Peak>) -> Peak {
    const DEFAULT: Peak = (colour::PEAK_DEFAULT, colour::PeakFrom::Default);
    type Key = (String, u64, Option<std::time::SystemTime>);
    static SEEN: std::sync::Mutex<Vec<(Key, Peak)>> = std::sync::Mutex::new(Vec::new());
    let Ok(md) = std::fs::metadata(path) else { return read().unwrap_or(DEFAULT) };
    let key = (path.to_string(), md.len(), md.modified().ok());
    if let Some((_, p)) = SEEN.lock().unwrap().iter().find(|(k, _)| *k == key) {
        return *p;
    }
    // a file that could not be read now says nothing of itself
    let Some(p) = read() else { return DEFAULT };
    let mut seen = SEEN.lock().unwrap();
    if seen.len() == 256 {
        seen.remove(0);
    }
    seen.push((key, p));
    p
}

/// Decoder implementation shared by all versions (included into each
/// version module with its own types).
macro_rules! version_module {
    ($name:ident, $types:literal, $major:literal) => {
        pub mod $name {
            #![allow(
                non_upper_case_globals,
                non_camel_case_types,
                non_snake_case,
                dead_code,
                unsafe_op_in_unsafe_fn,
                clippy::all
            )]
            pub mod ffi {
                #![allow(warnings)]
                include!(concat!(env!("OUT_DIR"), "/", $types));
            }
            crate::ffmpeg_api!();
            crate::ffmpeg_hw_api!();
            /// The hardware table of this major, resolved when it loads (hw-encode-context D5):
            /// `Err` names the first missing function.
            pub static HW: std::sync::OnceLock<Result<HwApi, String>> = std::sync::OnceLock::new();
            /// The table that hands surfaces out (export-into-surface D2), the same way.
            pub static MAP: std::sync::OnceLock<Result<MapApi, String>> = std::sync::OnceLock::new();
            pub static NAMES: std::sync::OnceLock<Option<NameApi>> = std::sync::OnceLock::new();
            crate::stream_side_data!($major);
            include!("source_impl.rs");
            include!("muxer_impl.rs");
            include!("surface_impl.rs");
        }
    };
}

version_module!(v6, "types_v6.rs", 6);
version_module!(v7, "types_v7.rs", 7);
version_module!(v8, "types_v8.rs", 8);
version_module!(v9, "types_v9.rs", 9);

/// The majors that have a version module above — t862 checks that this equals the rows of
/// `search::MAJORS` and that each row equals its module's `LIB*_VERSION_MAJOR` constants.
pub const VERSION_MODULES: [u32; 4] = [6, 7, 8, 9];

/// Single entry point: loads the system FFmpeg (once per process)
/// and opens the file with the implementation of the matching version.
pub enum Backend {
    V6(&'static v6::Api),
    V7(&'static v7::Api),
    V8(&'static v8::Api),
    V9(&'static v9::Api),
}

/// A SUCCESSFUL load lives for the whole process (the function pointers point into these
/// libraries); a failure does not (windows-build): after the person installs, downloads or
/// locates FFmpeg, `rescan()` searches again without a restart.
static LOADED: std::sync::OnceLock<(Backend, BackendInfo)> = std::sync::OnceLock::new();
static MODULES: std::sync::OnceLock<Vec<String>> = std::sync::OnceLock::new();

#[derive(Default)]
struct SearchState {
    attempted: bool,
    /// The text of the last failure (what `backend_error` and opening media report).
    failure: Option<String>,
    report: Option<search::Report>,
    user_choice: Option<String>,
    download_root: Option<String>,
}

static STATE: std::sync::Mutex<SearchState> = std::sync::Mutex::new(SearchState {
    attempted: false,
    failure: None,
    report: None,
    user_choice: None,
    download_root: None,
});

fn state() -> std::sync::MutexGuard<'static, SearchState> {
    STATE.lock().unwrap_or_else(|e| e.into_inner())
}

/// The loaded backend, or the stored failure. Only the FIRST call searches the disk; later
/// calls after a failure return it without touching the disk (opening media must never walk
/// PATH) — `rescan()` searches again.
fn init() -> Result<&'static (Backend, BackendInfo), String> {
    if let Some(l) = LOADED.get() {
        return Ok(l);
    }
    {
        let st = state();
        if st.attempted {
            return Err(st.failure.clone().unwrap_or_else(|| "FFmpeg not loaded".into()));
        }
    }
    rescan().map(|_| LOADED.get().expect("loaded"))
}

/// The folders only the program knows: the person's choice (Locate…) and the ROOT of
/// Kinetren's downloads (every version folder in it is searched, newest first — ffmpeg-9).
/// kt-app and kt-cli set them before the first media open; they are the first and the fourth
/// step of the Windows plan.
pub fn set_search_dirs(user_choice: Option<String>, download_root: Option<String>) {
    let mut st = state();
    st.user_choice = user_choice;
    st.download_root = download_root;
}

/// Search again (startup, Locate…, a finished download, the Rescan button). A remembered
/// success is returned as is.
pub fn rescan() -> Result<BackendInfo, String> {
    let env = {
        let st = state();
        loader::SystemEnv { user_choice: st.user_choice.clone(), download_root: st.download_root.clone() }
    };
    rescan_with(&env)
}

/// `rescan` over a given view of the machine (tests).
pub fn rescan_with(env: &dyn search::Env) -> Result<BackendInfo, String> {
    // one search at a time: two threads must not both load and leak a set
    static SEARCH: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _one = SEARCH.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((_, info)) = LOADED.get() {
        return Ok(info.clone());
    }
    let (libs, report) = loader::load(env);
    let result = libs.map_err(|e| e.to_string()).and_then(|libs| {
        let info = BackendInfo { major: libs.major, avcodec_version: libs.avcodec_version };
        // Libraries live until the end of the process — the leak is intentional (otherwise
        // the function pointers would dangle).
        let libs: &'static loader::Libs = Box::leak(Box::new(libs));
        let _ = MODULES.set(libs.module_paths());
        let backend = unsafe {
            match libs.major {
                9 => {
                    let api = v9::Api::load(libs).map_err(|e| e.to_string())?;
                    let _ = v9::HW.set(v9::HwApi::load(libs));
                    let _ = v9::MAP.set(v9::MapApi::load(libs));
                    let _ = v9::NAMES.set(v9::NameApi::load_with(|n| libs.avcodec.sym(&format!("{n}\0")).ok()).ok());
                    Backend::V9(Box::leak(Box::new(api)))
                }
                8 => {
                    let api = v8::Api::load(libs).map_err(|e| e.to_string())?;
                    let _ = v8::HW.set(v8::HwApi::load(libs));
                    let _ = v8::MAP.set(v8::MapApi::load(libs));
                    let _ = v8::NAMES.set(v8::NameApi::load_with(|n| libs.avcodec.sym(&format!("{n}\0")).ok()).ok());
                    Backend::V8(Box::leak(Box::new(api)))
                }
                7 => {
                    let api = v7::Api::load(libs).map_err(|e| e.to_string())?;
                    let _ = v7::HW.set(v7::HwApi::load(libs));
                    let _ = v7::MAP.set(v7::MapApi::load(libs));
                    let _ = v7::NAMES.set(v7::NameApi::load_with(|n| libs.avcodec.sym(&format!("{n}\0")).ok()).ok());
                    Backend::V7(Box::leak(Box::new(api)))
                }
                6 => {
                    let api = v6::Api::load(libs).map_err(|e| e.to_string())?;
                    let _ = v6::HW.set(v6::HwApi::load(libs));
                    let _ = v6::MAP.set(v6::MapApi::load(libs));
                    let _ = v6::NAMES.set(v6::NameApi::load_with(|n| libs.avcodec.sym(&format!("{n}\0")).ok()).ok());
                    Backend::V6(Box::leak(Box::new(api)))
                }
                // ffmpeg-9 (design D2): never bind one major's struct layouts to another
                // major's libraries — a table row without a module is an error, not a guess
                m => return Err(format!("FFmpeg {m}: no version module for this major")),
            }
        };
        let _ = LOADED.set((backend, info.clone()));
        // FFmpeg and what it loads are behind the process's end (found-defects 784/785)
        kt_time::shutdown::end_before_libraries();
        Ok(info)
    });
    let mut st = state();
    st.attempted = true;
    st.report = Some(report);
    st.failure = result.as_ref().err().cloned();
    result
}

/// The last search, for people (View → FFmpeg…, `kt-cli ffmpeg`).
pub fn search_report() -> String {
    let _ = init();
    let st = state();
    match &st.report {
        Some(r) if LOADED.get().is_some() => r.to_string(),
        Some(r) => format!("{r}{}", search::not_found_hint(search::Os::NATIVE)),
        None => "FFmpeg search has not run".into(),
    }
}

/// The last search as data (the FFmpeg window draws it).
pub fn search_report_data() -> Option<search::Report> {
    let _ = init();
    state().report.clone()
}

/// Where each loaded module came from, in load order (t846: all from the chosen folder).
pub fn loaded_modules() -> Vec<String> {
    MODULES.get().cloned().unwrap_or_default()
}

/// Can this folder be used (Locate…)? The same judgement as the search applies to it.
pub fn check_folder(dir: &str) -> Result<u32, search::Reject> {
    let env = loader::SystemEnv { user_choice: None, download_root: None };
    search::judge(search::Os::NATIVE, search::Env::list(&env, dir).as_deref())
}

/// Where the loaded FFmpeg came from (a folder, or the system SONAME), if it is loaded.
pub fn loaded_place() -> Option<String> {
    LOADED.get()?;
    state().report.as_ref()?.loaded.as_ref().map(|(place, _, _)| place.clone())
}

/// Libraries opened by this process so far (t847: a remembered success opens nothing again).
pub fn library_opens() -> u64 {
    loader::LIB_OPENS.load(std::sync::atomic::Ordering::Relaxed)
}

/// Is FFmpeg already loaded? Unlike `backend_info`, never starts a search.
pub fn is_loaded() -> bool {
    LOADED.get().is_some()
}

/// Version of the loaded FFmpeg (None if not found).
pub fn backend_info() -> Option<BackendInfo> {
    LOADED.get().map(|(_, i)| i.clone()).or_else(|| init().ok().map(|(_, i)| i.clone()))
}

pub fn backend_error() -> Option<String> {
    init().err()
}

/// The folder chosen in the app, for the throwaway process of `hw_trial`.
pub(crate) fn user_ffmpeg_dir() -> Option<String> {
    state().user_choice.clone()
}

/// Open `path` as a VAAPI device in THIS process: the driver's vendor, or why not (the trial's
/// work); `None` when FFmpeg is not loaded.
pub(crate) fn hw_open_device(path: &str) -> Option<Result<String, String>> {
    match init() {
        Ok((Backend::V6(api), _)) => Some(v6::hw_open_device(api, path)),
        Ok((Backend::V7(api), _)) => Some(v7::hw_open_device(api, path)),
        Ok((Backend::V8(api), _)) => Some(v8::hw_open_device(api, path)),
        Ok((Backend::V9(api), _)) => Some(v9::hw_open_device(api, path)),
        Err(_) => None,
    }
}

/// The test seam of the hardware path (hw-encode-context): THREAD-LOCAL, because a test binary
/// runs many exports at once and an environment variable would steer all of them.
pub mod hw_seam {
    use std::cell::RefCell;

    #[derive(Debug, Clone, Default)]
    pub struct Seam {
        /// Stands for `KINETREN_VAAPI_DEVICE`.
        pub device: Option<String>,
        /// Stands for `/dev/dri` (as `KT_DRI_DIR` does for a process).
        pub dri_dir: Option<String>,
        /// Report the hardware table as absent, naming this function.
        pub missing: Option<String>,
        /// How many surfaces a pool handed out is made with, instead of its own count.
        pub surfaces: Option<usize>,
        /// The acquire of a surface that fails, counted from 1 (the proof's is the first).
        pub surface_fails: Option<usize>,
        /// How many of the frames last sent the encoder keeps, until the next one comes.
        pub encoder_keeps: usize,
        /// The send of a stream's frame that fails, counted from 1 (found-defects 1152).
        pub send_fails: Option<usize>,
    }

    thread_local! {
        static SEAM: RefCell<Seam> = RefCell::new(Seam::default());
        static FLUSHES: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
    }

    /// An encoder of this thread was flushed.
    pub(crate) fn flushed() {
        FLUSHES.with(|f| f.set(f.get() + 1));
    }

    /// How many encoders this thread has flushed (found-defects 1152).
    pub fn flushes() -> u64 {
        FLUSHES.with(|f| f.get())
    }

    pub fn set(seam: Seam) {
        SEAM.with(|s| *s.borrow_mut() = seam);
    }

    pub fn get() -> Seam {
        SEAM.with(|s| s.borrow().clone())
    }
}

/// The folder of the render nodes: `/dev/dri`, or the seam's / `KT_DRI_DIR`'s (tests).
pub(crate) fn vaapi_device_dir_hint() -> String {
    hw_seam::get()
        .dri_dir
        .or_else(|| std::env::var("KT_DRI_DIR").ok().filter(|d| !d.is_empty()))
        .unwrap_or_else(|| "/dev/dri".into())
}

/// A hardware device opened: its driver (a libva driver, loaded by the first one) is behind the
/// process's end, once (found-defects 784/785).
pub(crate) fn hw_device_opened() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(kt_time::shutdown::end_before_libraries);
}

/// What decodes a source's pictures (hw-segment-decode).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VideoDecode {
    /// The platform's device: its name (`vaapi /dev/dri/renderD128`, `d3d11va`).
    Hardware(String),
    /// The processor, and why no device decodes (empty — none was asked for).
    Software(String),
}

/// What the throwaway process said of a thing, once per process: whoever asks meanwhile waits for the one that
/// does. A wait that ran out says as much of the machine's load as of the driver, so it stands for a minute.
struct Asked(std::sync::Mutex<std::collections::HashMap<String, Slot>>);

type Slot = std::sync::Arc<std::sync::Mutex<Option<(hw_trial::Verdict, std::time::Instant)>>>;

impl Asked {
    fn ask(&self, key: &str, ask: impl FnOnce() -> hw_trial::Verdict) -> hw_trial::Verdict {
        let slot = self.0.lock().unwrap().entry(key.to_string()).or_default().clone();
        let mut slot = slot.lock().unwrap();
        let hung = |v: &hw_trial::Verdict| matches!(v, hw_trial::Verdict::Refused(w) if w.starts_with(hw_trial::NO_ANSWER));
        match &*slot {
            Some((v, at)) if !hung(v) || at.elapsed().as_secs() < 60 => v.clone(),
            _ => {
                let v = ask();
                *slot = Some((v.clone(), std::time::Instant::now()));
                v
            }
        }
    }
}

/// A render node's verdict for DECODING, asked once per process (hw-segment-decode D2): a segment
/// reader opens per read, and a throwaway process per open would cost more than the decode it
/// spares. The trial opens the device as the export's does; a driver that opens and then faults in
/// the decode itself is caught by [`decode_flavour`]'s.
pub(crate) fn decode_device_verdict(node: &str) -> Result<(), String> {
    static SEEN: std::sync::LazyLock<Asked> = std::sync::LazyLock::new(|| Asked(Default::default()));
    match SEEN.ask(node, || hw_trial::ask_device(node)) {
        hw_trial::Verdict::Passed(_) | hw_trial::Verdict::NotHosted => Ok(()),
        hw_trial::Verdict::Refused(why) => Err(why),
    }
}

/// May this process decode a flavour of video on the device: the throwaway process proved a file of it first, and
/// lived (device-decode-sources D2). Where there is no such process (Windows), a mark lies on the disk while the
/// first proof of the flavour runs, and its end removes it ([`set_decode_mark`]).
pub(crate) fn decode_flavour(key: &str, node: Option<&str>, path: &str, stream: i32) -> Result<Option<DecodeMark>, String> {
    static SEEN: std::sync::LazyLock<Asked> = std::sync::LazyLock::new(|| Asked(Default::default()));
    let mut first = false;
    let said = SEEN.ask(key, || {
        first = true;
        node.map_or(hw_trial::Verdict::NotHosted, |n| hw_trial::ask_decode(n, path, stream))
    });
    match said {
        hw_trial::Verdict::Passed(_) => Ok(None),
        hw_trial::Verdict::NotHosted => Ok(first.then(|| DecodeMark::leave(key)).flatten()),
        hw_trial::Verdict::Refused(why) => Err(why),
    }
}

static DECODE_MARK: std::sync::Mutex<Option<std::path::PathBuf>> = std::sync::Mutex::new(None);

/// Where the marks "a flavour is being tried on the device" lie; with no folder set, none is left.
pub fn set_decode_mark(dir: Option<std::path::PathBuf>) {
    *DECODE_MARK.lock().unwrap() = dir;
}

/// What runs that ended in the middle of a first proof were trying, once: their marks go. One whose process
/// still lives holds it locked.
pub fn take_decode_marks(dir: &std::path::Path) -> Vec<String> {
    let mut said = Vec::new();
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let Ok(mut f) = std::fs::File::options().read(true).write(true).open(e.path()) else { continue };
        if f.try_lock().is_err() {
            continue;
        }
        let mut text = String::new();
        let _ = std::io::Read::read_to_string(&mut f, &mut text);
        drop(f);
        let _ = std::fs::remove_file(e.path());
        said.push(text);
    }
    said
}

/// A mark while it lies there, locked by this process.
pub(crate) struct DecodeMark(std::path::PathBuf, Option<std::fs::File>);

impl DecodeMark {
    fn leave(key: &str) -> Option<DecodeMark> {
        static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        let dir = DECODE_MARK.lock().unwrap().clone()?;
        std::fs::create_dir_all(&dir).ok()?;
        let n = N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let path = dir.join(format!("{}-{n}", std::process::id()));
        let mut f = std::fs::File::create(&path).ok()?;
        f.try_lock().ok()?;
        std::io::Write::write_all(&mut f, key.as_bytes()).ok()?;
        Some(DecodeMark(path, Some(f)))
    }
}

impl Drop for DecodeMark {
    fn drop(&mut self) {
        // Windows removes no open file
        drop(self.1.take());
        let _ = std::fs::remove_file(&self.0);
    }
}

pub(crate) fn prove_file(path: &str, stream: i32) -> Result<String, String> {
    match init() {
        Ok((Backend::V6(api), _)) => v6::prove_file(api, path, stream),
        Ok((Backend::V7(api), _)) => v7::prove_file(api, path, stream),
        Ok((Backend::V8(api), _)) => v8::prove_file(api, path, stream),
        Ok((Backend::V9(api), _)) => v9::prove_file(api, path, stream),
        Err(why) => Err(why),
    }
}

/// A file proven on a device: its first keyframe came out of it as out of the processor (device-decode-sources
/// D2), in this layout; and what a decoder's surfaces take.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Proof {
    pub layout: layout::Layout,
    pub pool: u64,
}

pub(crate) const DIFFER: &str = "the device's samples differ from the standard's";

/// Is a refusal the device's own, not the file's?
pub fn is_devices(why: &str) -> bool {
    why.starts_with(DIFFER)
}

/// What a device says of a file: proven, or why its pictures are the processor's.
pub type Verdict = Result<Proof, String>;

type Proofs = std::sync::Mutex<std::collections::HashMap<(u64, String), Verdict>>;
static PROOFS: std::sync::LazyLock<Proofs> = std::sync::LazyLock::new(Default::default);

/// The verdict of this process for a file (by its identity) on a device.
pub(crate) fn proof_of(file_key: u64, device: &str) -> Option<Verdict> {
    PROOFS.lock().unwrap().get(&(file_key, device.to_string())).cloned()
}

/// Keep a file's verdict for the process (D2): told after the caller saw that the file under the path is
/// still the one it opened. A fault is never overwritten by a proof.
pub fn remember_proof(file_key: u64, device: &str, verdict: Verdict) {
    // a file with no identity is proven each time
    if file_key == 0 {
        return;
    }
    let mut p = PROOFS.lock().unwrap();
    let slot = p.entry((file_key, device.to_string()));
    match verdict {
        Err(_) => drop(slot.insert_entry(verdict)),
        Ok(_) => drop(slot.or_insert(verdict)),
    }
}

/// The bytes of the device decoders' surfaces now held, under the bound (D4): the preview's, and the renders',
/// which no preview keeps from the device.
static DECODER_SURFACES: std::sync::Mutex<[u64; 2]> = std::sync::Mutex::new([0; 2]);

/// A device decoder's surfaces in the memory ledger.
pub(crate) struct Surfaces {
    bytes: u64,
    claim: bool,
    _account: kt_time::mem::Account,
}

impl Surfaces {
    /// Room for `bytes` more, or what was lacking: then the decoders that rest are asked to give theirs back.
    pub(crate) fn reserve(bytes: u64, claim: bool) -> Result<Surfaces, String> {
        let bound = kt_time::mem::surfaces_bound();
        {
            let held = &mut DECODER_SURFACES.lock().unwrap()[claim as usize];
            if *held + bytes <= bound {
                *held += bytes;
                let account = kt_time::mem::open(kt_time::mem::Tenant::Surfaces, 0);
                account.set(bytes);
                return Ok(Surfaces { bytes, claim, _account: account });
            }
            let mb = |b: u64| b.div_ceil(1 << 20);
            Err(format!("no room for its surfaces ({} MB of {})", mb(bytes), mb(bound.saturating_sub(*held))))
        }
        .inspect_err(|_: &String| if !claim { kt_time::mem::want_surfaces() })
    }
}

impl Drop for Surfaces {
    fn drop(&mut self) {
        DECODER_SURFACES.lock().unwrap()[self.claim as usize] -= self.bytes;
    }
}

/// The VAAPI devices to try, in order (hw-encode-context D3): `KINETREN_VAAPI_DEVICE` alone when
/// set, otherwise every `renderD128` … `renderD135` that exists.
pub fn vaapi_device_paths() -> Vec<String> {
    let named = hw_seam::get()
        .device
        .or_else(|| std::env::var("KINETREN_VAAPI_DEVICE").ok().filter(|d| !d.is_empty()));
    if let Some(d) = named {
        return vec![d];
    }
    let dir = vaapi_device_dir_hint();
    (128..=135)
        .map(|n| format!("{dir}/renderD{n}"))
        .filter(|p| std::path::Path::new(p).exists())
        .collect()
}

/// A video encoder the settings may offer, with the device it will use (hw-encode-context D6).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AvailableEncoder {
    pub name: String,
    pub device: Option<String>,
}

/// List of video encoders available in the system (for the UI): those of the cascade present in
/// this FFmpeg; a device candidate only with a device that opens (the device, not the encoder).
pub fn available_encoders() -> Vec<AvailableEncoder> {
    match init() {
        Ok((Backend::V6(api), _)) => v6::available_encoders(api),
        Ok((Backend::V7(api), _)) => v7::available_encoders(api),
        Ok((Backend::V8(api), _)) => v8::available_encoders(api),
        Ok((Backend::V9(api), _)) => v9::available_encoders(api),
        Err(_) => Vec::new(),
    }
}

/// Is the encoder `name` in the loaded FFmpeg's build (found-defects 1186: a test that forces a device encoder asks
/// this, not the text of a failure). `false` — not built in, or FFmpeg is not loaded.
pub fn encoder_built(name: &str) -> bool {
    match init() {
        Ok((Backend::V6(api), _)) => v6::encoder_built(api, name),
        Ok((Backend::V7(api), _)) => v7::encoder_built(api, name),
        Ok((Backend::V8(api), _)) => v8::encoder_built(api, name),
        Ok((Backend::V9(api), _)) => v9::encoder_built(api, name),
        Err(_) => false,
    }
}

/// What the loaded FFmpeg can write, for the render settings (render-settings D2): asked once per
/// opening of the window. Empty when FFmpeg is not loaded.
pub fn availability() -> format::Availability {
    match init() {
        Ok((Backend::V6(api), _)) => v6::availability(api),
        Ok((Backend::V7(api), _)) => v7::availability(api),
        Ok((Backend::V8(api), _)) => v8::availability(api),
        Ok((Backend::V9(api), _)) => v9::availability(api),
        Err(_) => format::Availability::default(),
    }
}

/// Read back what a written file holds (t2802): our own libav reader, never an external binary.
/// One GOP of a file, read whole for a copy (cached-final-render D7).
pub fn read_gop(path: &str, key_pts: i64) -> Result<Option<gop::CopiedGop>, FfError> {
    match init().map_err(FfError::NotFound)? {
        (Backend::V6(api), _) => v6::read_gop(api, path, key_pts),
        (Backend::V7(api), _) => v7::read_gop(api, path, key_pts),
        (Backend::V8(api), _) => v8::read_gop(api, path, key_pts),
        (Backend::V9(api), _) => v9::read_gop(api, path, key_pts),
    }
}

/// A cached render's index from a file's own SEIs (cached-final-render D6).
pub fn read_gops(path: &str) -> Result<gop::FileGops, FfError> {
    match init().map_err(FfError::NotFound)? {
        (Backend::V6(api), _) => v6::read_gops(api, path),
        (Backend::V7(api), _) => v7::read_gops(api, path),
        (Backend::V8(api), _) => v8::read_gops(api, path),
        (Backend::V9(api), _) => v9::read_gops(api, path),
    }
}

pub fn probe_output(path: &str) -> Result<format::OutputProbe, FfError> {
    match init().map_err(FfError::NotFound)? {
        (Backend::V6(api), _) => v6::probe_output(api, path),
        (Backend::V7(api), _) => v7::probe_output(api, path),
        (Backend::V8(api), _) => v8::probe_output(api, path),
        (Backend::V9(api), _) => v9::probe_output(api, path),
    }
}

/// The "hardware encoding" section of the FFmpeg report (media-index): the hardware table, and on
/// Linux each render node with whether it opens as a VAAPI device and its driver.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HwReport {
    /// `Err` names the missing function.
    pub functions: Result<(), String>,
    /// (node, `Ok(driver vendor)` or `Err(why it does not open)`).
    pub nodes: Vec<(String, Result<String, String>)>,
    /// Whether the nodes were looked at (Linux only).
    pub linux: bool,
}

impl std::fmt::Display for HwReport {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        writeln!(f, "hardware encoding:")?;
        match &self.functions {
            Ok(()) => writeln!(f, "  hardware context functions: present")?,
            Err(m) => writeln!(f, "  hardware context functions: missing {m}")?,
        }
        if self.linux {
            if self.nodes.is_empty() {
                writeln!(f, "  render nodes: none in {}", vaapi_device_dir_hint())?;
            }
            for (node, v) in &self.nodes {
                match v {
                    Ok(vendor) => writeln!(f, "  {node}: VAAPI device, driver {vendor}")?,
                    Err(why) => writeln!(f, "  {node}: does not open as a VAAPI device ({why})")?,
                }
            }
        }
        Ok(())
    }
}

/// The hardware encoding section, `None` when FFmpeg is not loaded.
pub fn hw_report() -> Option<HwReport> {
    match init() {
        Ok((Backend::V6(api), _)) => Some(v6::hw_report(api)),
        Ok((Backend::V7(api), _)) => Some(v7::hw_report(api)),
        Ok((Backend::V8(api), _)) => Some(v8::hw_report(api)),
        Ok((Backend::V9(api), _)) => Some(v9::hw_report(api)),
        Err(_) => None,
    }
}

/// The widest block of pixels the RGBA conversion's kernels write at once (found-defects 4).
pub const RGBA_BLOCK: usize = 16;

/// Spare bytes after every decoded RGBA frame for `sws_scale` to overrun (export-throughput D1):
/// its x86 yuv2rgb kernels write past the last row when the width is not a multiple of their block
/// (32 bytes at 1080×1080 on FFmpeg 6.1 — the showcase export died of the heap corruption). Two
/// AVX-512 blocks of 32 pixels; t1450 sweeps widths and holds the overrun under it.
pub const RGBA_TAIL_PAD: usize = 256;

/// How far past the frame the decode's RGBA conversion of a `src` YUV420P picture to `dst` writes,
/// in bytes (t1450), or `deep` — the 16-bit one past a plane; `None` — FFmpeg is not loaded.
pub fn rgba_conversion_overrun(src: (u32, u32), dst: (u32, u32), deep: bool) -> Option<Result<usize, FfError>> {
    match init() {
        Ok((Backend::V6(api), _)) => Some(v6::rgba_conversion_overrun(api, src, dst, deep)),
        Ok((Backend::V7(api), _)) => Some(v7::rgba_conversion_overrun(api, src, dst, deep)),
        Ok((Backend::V8(api), _)) => Some(v8::rgba_conversion_overrun(api, src, dst, deep)),
        Ok((Backend::V9(api), _)) => Some(v9::rgba_conversion_overrun(api, src, dst, deep)),
        Err(_) => None,
    }
}

/// What the muxer's open cascade did (render-window-v1-parity, D2): the encoder that opened,
/// whether it is hardware, the pixel format it is fed, the options it was opened with, and every
/// candidate that exists in this FFmpeg and failed before it, with its error code.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct OpenReport {
    pub encoder: String,
    pub hardware: bool,
    pub pix_fmt: String,
    pub options: Vec<(String, String)>,
    pub tried: Vec<(String, i32)>,
    /// Device candidates skipped BEFORE `avcodec_open2` (hw-encode-context D3), with the reason:
    /// "no VAAPI device …", "hardware context functions missing: …", "frames context: code N",
    /// and whatever the throwaway process found (`hw_trial`): "the driver crashed …".
    pub skipped: Vec<(String, String)>,
    /// The device the opened encoder uses (a render node), if it needs one.
    pub device: Option<String>,
    /// A cached render's index ended for this file, and why (cached-final-render D4): the encoder gave no IDR at a
    /// planned start, or a GOP could not be indexed. The file is written on without its index from there.
    pub gops_off: Option<String>,
}

/// MP4 muxer — dynamic dispatch by version.
pub enum Muxer {
    V6(v6::Muxer),
    V7(v7::Muxer),
    V8(v8::Muxer),
    V9(v9::Muxer),
}

impl Muxer {
    pub fn open(cfg: &MuxConfig) -> Result<Muxer, FfError> {
        let (backend, _) = init().map_err(FfError::NotFound)?;
        match backend {
            Backend::V6(api) => v6::Muxer::open(api, cfg).map(Muxer::V6),
            Backend::V7(api) => v7::Muxer::open(api, cfg).map(Muxer::V7),
            Backend::V8(api) => v8::Muxer::open(api, cfg).map(Muxer::V8),
            Backend::V9(api) => v9::Muxer::open(api, cfg).map(Muxer::V9),
        }
    }

    /// `open` for a cached render (cached-final-render D4, D5): the encoder starts a closed GOP with an IDR at every
    /// planned start and nowhere else, its parameter sets stand in the stream (`avc3`/`hev1` in MP4/MOV), and every GOP
    /// carries our SEI. H.264 and H.265 only.
    pub fn open_gops(cfg: &MuxConfig, plan: gop::GopPlan) -> Result<Muxer, FfError> {
        let (backend, _) = init().map_err(FfError::NotFound)?;
        match backend {
            Backend::V6(api) => v6::Muxer::open_with(api, cfg, Some(plan)).map(Muxer::V6),
            Backend::V7(api) => v7::Muxer::open_with(api, cfg, Some(plan)).map(Muxer::V7),
            Backend::V8(api) => v8::Muxer::open_with(api, cfg, Some(plan)).map(Muxer::V8),
            Backend::V9(api) => v9::Muxer::open_with(api, cfg, Some(plan)).map(Muxer::V9),
        }
    }

    /// A GOP of an earlier file into this cached render at frame `first` (cached-final-render D7).
    pub fn copy_gop(&mut self, gop: &gop::CopiedGop, first: u32) -> Result<(), FfError> {
        match self {
            Muxer::V6(m) => m.copy_gop(gop, first),
            Muxer::V7(m) => m.copy_gop(gop, first),
            Muxer::V8(m) => m.copy_gop(gop, first),
            Muxer::V9(m) => m.copy_gop(gop, first),
        }
    }

    /// A cached render's fingerprint text (cached-final-render D3), `None` for any other file.
    pub fn fingerprint(&self) -> Option<&str> {
        match self {
            Muxer::V6(m) => m.fingerprint(),
            Muxer::V7(m) => m.fingerprint(),
            Muxer::V8(m) => m.fingerprint(),
            Muxer::V9(m) => m.fingerprint(),
        }
    }

    pub fn encoder_name(&self) -> &str {
        match self {
            Muxer::V6(m) => m.encoder_name(),
            Muxer::V7(m) => m.encoder_name(),
            Muxer::V8(m) => m.encoder_name(),
            Muxer::V9(m) => m.encoder_name(),
        }
    }

    /// What the open cascade did (D2).
    pub fn open_report(&self) -> &OpenReport {
        match self {
            Muxer::V6(m) => m.open_report(),
            Muxer::V7(m) => m.open_report(),
            Muxer::V8(m) => m.open_report(),
            Muxer::V9(m) => m.open_report(),
        }
    }

    /// Encoded bytes handed to the muxer so far: (video, audio) packet sizes (D2) — per stream, so
    /// the bitrate is the video's, and steady (no jump at the `+faststart` rewrite).
    pub fn bytes(&self) -> (u64, u64) {
        match self {
            Muxer::V6(m) => m.bytes(),
            Muxer::V7(m) => m.bytes(),
            Muxer::V8(m) => m.bytes(),
            Muxer::V9(m) => m.bytes(),
        }
    }

    /// The video's size.
    pub fn video_size(&self) -> (u32, u32) {
        match self {
            Muxer::V6(m) => m.video_size(),
            Muxer::V7(m) => m.video_size(),
            Muxer::V8(m) => m.video_size(),
            Muxer::V9(m) => m.video_size(),
        }
    }

    /// What the encoder takes: its input format, the matrix and the range (export-host-copy D3).
    pub fn input_layout(&self) -> (encoders::PixFmt, format::Matrix, format::Range) {
        match self {
            Muxer::V6(m) => m.input_layout(),
            Muxer::V7(m) => m.input_layout(),
            Muxer::V8(m) => m.input_layout(),
            Muxer::V9(m) => m.input_layout(),
        }
    }

    /// A device encoder's surface get and upload so far, ns (export-host-copy D1); 0 for a
    /// processor encoder. Part of `write_video_frame`'s time: an export takes it out of the encode.
    pub fn surface_upload_ns(&self) -> u64 {
        match self {
            Muxer::V6(m) => m.surface_upload_ns(),
            Muxer::V7(m) => m.surface_upload_ns(),
            Muxer::V8(m) => m.surface_upload_ns(),
            Muxer::V9(m) => m.surface_upload_ns(),
        }
    }

    /// `finish`, and the encoded video bytes in the end (the trial asks whether any came out).
    pub fn finish_counted(self) -> Result<u64, FfError> {
        match self {
            Muxer::V6(m) => m.finish_counted(),
            Muxer::V7(m) => m.finish_counted(),
            Muxer::V8(m) => m.finish_counted(),
            Muxer::V9(m) => m.finish_counted(),
        }
    }

    /// One RGBA frame of size width×height from the configuration.
    pub fn write_video(&mut self, rgba: &[u8]) -> Result<(), FfError> {
        match self {
            Muxer::V6(m) => m.write_video(rgba),
            Muxer::V7(m) => m.write_video(rgba),
            Muxer::V8(m) => m.write_video(rgba),
            Muxer::V9(m) => m.write_video(rgba),
        }
    }

    /// A converter of this muxer's size and pixel format (export-throughput D4).
    pub fn video_converter(&self) -> Result<VideoConverter, FfError> {
        match self {
            Muxer::V6(m) => m.video_converter().map(VideoConverter::V6),
            Muxer::V7(m) => m.video_converter().map(VideoConverter::V7),
            Muxer::V8(m) => m.video_converter().map(VideoConverter::V8),
            Muxer::V9(m) => m.video_converter().map(VideoConverter::V9),
        }
    }

    /// A frame for a `VideoConverter` to fill.
    pub fn alloc_video_frame(&self) -> Result<VideoFrame, FfError> {
        match self {
            Muxer::V6(m) => m.alloc_video_frame().map(VideoFrame::V6),
            Muxer::V7(m) => m.alloc_video_frame().map(VideoFrame::V7),
            Muxer::V8(m) => m.alloc_video_frame().map(VideoFrame::V8),
            Muxer::V9(m) => m.alloc_video_frame().map(VideoFrame::V9),
        }
    }

    /// The next frame, already converted, to the encoder.
    /// `write_video_frame` at `pts` in the video's time base (found-defects 823).
    pub fn write_video_frame_at(&mut self, f: &VideoFrame, pts: i64) -> Result<(), FfError> {
        match (self, f) {
            (Muxer::V6(m), VideoFrame::V6(f)) => m.write_video_frame_at(f, pts),
            (Muxer::V7(m), VideoFrame::V7(f)) => m.write_video_frame_at(f, pts),
            (Muxer::V8(m), VideoFrame::V8(f)) => m.write_video_frame_at(f, pts),
            (Muxer::V9(m), VideoFrame::V9(f)) => m.write_video_frame_at(f, pts),
            _ => Err(FfError::Av("a frame of another FFmpeg major".into())),
        }
    }

    /// The encoder's planes, packed (export-host-copy D4): the disk prerender's segments.
    pub fn write_video_planes(&mut self, planes: &[u8]) -> Result<(), FfError> {
        match self {
            Muxer::V6(m) => m.write_video_planes(planes),
            Muxer::V7(m) => m.write_video_planes(planes),
            Muxer::V8(m) => m.write_video_planes(planes),
            Muxer::V9(m) => m.write_video_planes(planes),
        }
    }

    pub fn write_video_frame(&mut self, f: &VideoFrame) -> Result<(), FfError> {
        match (self, f) {
            (Muxer::V6(m), VideoFrame::V6(f)) => m.write_video_frame(f),
            (Muxer::V7(m), VideoFrame::V7(f)) => m.write_video_frame(f),
            (Muxer::V8(m), VideoFrame::V8(f)) => m.write_video_frame(f),
            (Muxer::V9(m), VideoFrame::V9(f)) => m.write_video_frame(f),
            _ => Err(FfError::Av("a frame of another FFmpeg major".into())),
        }
    }

    /// Audio 48 kHz stereo f32 interleaved (any length).
    pub fn write_audio(&mut self, samples: &[f32]) -> Result<(), FfError> {
        match self {
            Muxer::V6(m) => m.write_audio(samples),
            Muxer::V7(m) => m.write_audio(samples),
            Muxer::V8(m) => m.write_audio(samples),
            Muxer::V9(m) => m.write_audio(samples),
        }
    }

    pub fn finish(self) -> Result<(), FfError> {
        match self {
            Muxer::V6(m) => m.finish(),
            Muxer::V7(m) => m.finish(),
            Muxer::V8(m) => m.finish(),
            Muxer::V9(m) => m.finish(),
        }
    }
}

/// RGBA → the encoder's pixel format, one per thread (export-throughput D4).
pub enum VideoConverter {
    V6(v6::VideoConverter),
    V7(v7::VideoConverter),
    V8(v8::VideoConverter),
    V9(v9::VideoConverter),
}

impl VideoConverter {
    pub fn convert(&mut self, rgba: &[u8], out: &mut VideoFrame) -> Result<(), FfError> {
        match (self, out) {
            (VideoConverter::V6(c), VideoFrame::V6(f)) => c.convert(rgba, f),
            (VideoConverter::V7(c), VideoFrame::V7(f)) => c.convert(rgba, f),
            (VideoConverter::V8(c), VideoFrame::V8(f)) => c.convert(rgba, f),
            (VideoConverter::V9(c), VideoFrame::V9(f)) => c.convert(rgba, f),
            _ => Err(FfError::Av("a frame of another FFmpeg major".into())),
        }
    }
}

/// A converted frame in the encoder's pixel format.
pub enum VideoFrame {
    V6(v6::VideoFrame),
    V7(v7::VideoFrame),
    V8(v8::VideoFrame),
    V9(v9::VideoFrame),
}

impl VideoFrame {
    /// Fill from the encoder format's tightly packed planes (export-host-copy D3).
    pub fn fill_packed(&mut self, packed: &[u8]) -> Result<(), FfError> {
        match self {
            VideoFrame::V6(f) => f.fill_packed(packed),
            VideoFrame::V7(f) => f.fill_packed(packed),
            VideoFrame::V8(f) => f.fill_packed(packed),
            VideoFrame::V9(f) => f.fill_packed(packed),
        }
    }
}

/// Open source — dynamic dispatch by version.
pub enum Source {
    V6(v6::Source),
    V7(v7::Source),
    V8(v8::Source),
    V9(v9::Source),
}

impl Source {
    pub fn open(path: &str) -> Result<Source, FfError> {
        Self::open_with_index(path, None)
    }

    /// Opening with a ready packet index: the full scan pass over the file is skipped
    /// (only the header read remains) — fast opening of
    /// large files. The index must match the current contents of the
    /// file (identity is checked by the caller).
    pub fn open_with_index(path: &str, prebuilt: Option<PrebuiltIndex>) -> Result<Source, FfError> {
        let (backend, _) = init().map_err(FfError::NotFound)?;
        match backend {
            Backend::V6(api) => v6::Source::open_with_index(api, path, prebuilt).map(Source::V6),
            Backend::V7(api) => v7::Source::open_with_index(api, path, prebuilt).map(Source::V7),
            Backend::V8(api) => v8::Source::open_with_index(api, path, prebuilt).map(Source::V8),
            Backend::V9(api) => v9::Source::open_with_index(api, path, prebuilt).map(Source::V9),
        }
    }

    /// The source timecode of the first frame (multicam-convenience 2.1),
    /// drop-frame understood. `None` — the file carries none.
    pub fn timecode(&self) -> Option<Tick> {
        match self {
            Source::V6(s) => s.timecode(),
            Source::V7(s) => s.timecode(),
            Source::V8(s) => s.timecode(),
            Source::V9(s) => s.timecode(),
        }
    }

    /// (audio packet pts, video keyframe pts) — for persisting in the sidecar DB.
    pub fn packet_index(&self) -> (&[i64], &[i64]) {
        match self {
            Source::V6(s) => s.packet_index(),
            Source::V7(s) => s.packet_index(),
            Source::V8(s) => s.packet_index(),
            Source::V9(s) => s.packet_index(),
        }
    }

    /// Index came ready (no scan was performed) — diagnostics/test 34.
    pub fn index_was_prebuilt(&self) -> bool {
        match self {
            Source::V6(s) => s.index_was_prebuilt(),
            Source::V7(s) => s.index_was_prebuilt(),
            Source::V8(s) => s.index_was_prebuilt(),
            Source::V9(s) => s.index_was_prebuilt(),
        }
    }

    pub fn probe(&self) -> &Probe {
        match self {
            Source::V6(s) => s.probe(),
            Source::V7(s) => s.probe(),
            Source::V8(s) => s.probe(),
            Source::V9(s) => s.probe(),
        }
    }

    /// Audio burst 48 kHz stereo f32 interleaved, exactly `out.len()` values.
    pub fn read_audio_burst(&mut self, idx: i64, out: &mut [f32]) -> Result<(), FfError> {
        match self {
            Source::V6(s) => s.read_audio_burst(idx, out),
            Source::V7(s) => s.read_audio_burst(idx, out),
            Source::V8(s) => s.read_audio_burst(idx, out),
            Source::V9(s) => s.read_audio_burst(idx, out),
        }
    }

    pub fn read_video_frame(
        &mut self,
        pts: Tick,
        width: u32,
        height: u32,
        deep: bool,
    ) -> Result<RgbaFrame, FfError> {
        match self {
            Source::V6(s) => s.read_video_frame(pts, width, height, deep),
            Source::V7(s) => s.read_video_frame(pts, width, height, deep),
            Source::V8(s) => s.read_video_frame(pts, width, height, deep),
            Source::V9(s) => s.read_video_frame(pts, width, height, deep),
        }
    }

    /// Span decode: see source_impl::read_video_span.
    pub fn read_video_span(
        &mut self,
        keys: &[Tick],
        width: u32,
        height: u32,
        deep: bool,
        emit: &mut dyn FnMut(Tick, RgbaFrame),
    ) -> Result<(), FfError> {
        match self {
            Source::V6(s) => s.read_video_span(keys, width, height, deep, emit),
            Source::V7(s) => s.read_video_span(keys, width, height, deep, emit),
            Source::V8(s) => s.read_video_span(keys, width, height, deep, emit),
            Source::V9(s) => s.read_video_span(keys, width, height, deep, emit),
        }
    }

    /// Where the video decoder stands (export-throughput D9).
    pub fn video_cursor(&self) -> Option<Tick> {
        match self {
            Source::V6(s) => s.video_cursor(),
            Source::V7(s) => s.video_cursor(),
            Source::V8(s) => s.video_cursor(),
            Source::V9(s) => s.video_cursor(),
        }
    }

    /// How far this decoder stands behind `start` when it reaches it by decoding on (D9).
    pub fn video_reach(&self, start: Tick) -> Option<i64> {
        match self {
            Source::V6(s) => s.video_reach(start),
            Source::V7(s) => s.video_reach(start),
            Source::V8(s) => s.video_reach(start),
            Source::V9(s) => s.video_reach(start),
        }
    }

    /// `video_reach` once the decoder stands at `at` (decode-waste D2).
    pub fn video_reach_from(&self, at: Tick, start: Tick) -> Option<i64> {
        match self {
            Source::V6(s) => s.video_reach_from(at, start),
            Source::V7(s) => s.video_reach_from(at, start),
            Source::V8(s) => s.video_reach_from(at, start),
            Source::V9(s) => s.video_reach_from(at, start),
        }
    }

    /// A span at several sizes in one forward pass (export-throughput D7).
    pub fn read_video_span_sizes(
        &mut self,
        keys: &[(Tick, u32, u32, bool)],
        emit: &mut dyn FnMut(Tick, (u32, u32), RgbaFrame),
    ) -> Result<(), FfError> {
        match self {
            Source::V6(s) => s.read_video_span_sizes(keys, emit),
            Source::V7(s) => s.read_video_span_sizes(keys, emit),
            Source::V8(s) => s.read_video_span_sizes(keys, emit),
            Source::V9(s) => s.read_video_span_sizes(keys, emit),
        }
    }

    /// Where the last audio packet starts.
    pub fn audio_end(&self) -> Option<Tick> {
        match self {
            Source::V6(s) => s.audio_end(),
            Source::V7(s) => s.audio_end(),
            Source::V8(s) => s.audio_end(),
            Source::V9(s) => s.audio_end(),
        }
    }

    /// The tick the file's pictures really reach: the last video packet's pts plus one frame of
    /// it. A tick past this is answered by the holder's last frame (`frame_for`'s EOF hold,
    /// render-speed-no-card D1) — a picture the file does not carry at that tick; a TRACKER asks
    /// it before it takes an answer for a span's ticks (found-defects 1523).
    pub fn video_end(&self) -> Option<Tick> {
        match self {
            Source::V6(s) => s.video_end(),
            Source::V7(s) => s.video_end(),
            Source::V8(s) => s.video_end(),
            Source::V9(s) => s.video_end(),
        }
    }

    /// The video stream's time base (num, den).
    pub fn video_time_base(&self) -> Option<(i32, i32)> {
        match self {
            Source::V6(s) => s.video_time_base(),
            Source::V7(s) => s.video_time_base(),
            Source::V8(s) => s.video_time_base(),
            Source::V9(s) => s.video_time_base(),
        }
    }

    /// The next picture in order with its own time in the stream's time base (a source copy).
    pub fn next_video(&mut self, w: u32, h: u32) -> Result<Option<(i64, RgbaFrame)>, FfError> {
        match self {
            Source::V6(s) => s.next_video(w, h),
            Source::V7(s) => s.next_video(w, h),
            Source::V8(s) => s.next_video(w, h),
            Source::V9(s) => s.next_video(w, h),
        }
    }

    /// How many times the audio sought — performance diagnostics.
    pub fn audio_debug_seeks(&self) -> u64 {
        match self {
            Source::V6(s) => s.audio_debug_seeks(),
            Source::V7(s) => s.audio_debug_seeks(),
            Source::V8(s) => s.audio_debug_seeks(),
            Source::V9(s) => s.audio_debug_seeks(),
        }
    }

    /// Open for decoding on the platform's device (VAAPI on Linux, D3D11VA on Windows) where one opens, the
    /// file is proven on it and its surfaces have room; the processor otherwise, and `video_decode` says why
    /// (device-decode-sources). `file_key` — the file's identity, under which its verdict stands; a verdict
    /// made by this open is the caller's to keep ([`Source::take_proof`], [`remember_proof`]).
    pub fn open_hw(path: &str, prebuilt: Option<PrebuiltIndex>, file_key: u64) -> Result<Source, FfError> {
        let (backend, _) = init().map_err(FfError::NotFound)?;
        match backend {
            Backend::V6(api) => v6::Source::open_hw(api, path, prebuilt, file_key).map(Source::V6),
            Backend::V7(api) => v7::Source::open_hw(api, path, prebuilt, file_key).map(Source::V7),
            Backend::V8(api) => v8::Source::open_hw(api, path, prebuilt, file_key).map(Source::V8),
            Backend::V9(api) => v9::Source::open_hw(api, path, prebuilt, file_key).map(Source::V9),
        }
    }

    /// Give a device's surfaces back: the source rests, and another found no room (device-decode-sources D4).
    pub fn rest(&mut self) {
        match self {
            Source::V6(s) => s.rest(),
            Source::V7(s) => s.rest(),
            Source::V8(s) => s.rest(),
            Source::V9(s) => s.rest(),
        }
    }

    /// The coding of its video: the codec, the size and the parameter sets, as one number. Files of one encoder at
    /// one size share it. `None` — it carries no parameter sets.
    pub fn coding(&self) -> Option<u64> {
        match self {
            Source::V6(s) => s.coding(),
            Source::V7(s) => s.coding(),
            Source::V8(s) => s.coding(),
            Source::V9(s) => s.coding(),
        }
    }

    /// [`Source::open_hw`] of a source opened for the processor, before its first picture is read: its file is
    /// asked of the device only when it is (device-decode-sources D2).
    /// Its proof stands under `proof_key` — the file's, or what it shares with files of one coding — a fault under the
    /// file's.
    pub fn use_device(&mut self, path: &str, file_key: u64, proof_key: u64) -> Result<(), FfError> {
        match self {
            Source::V6(s) => s.use_device(path, file_key, proof_key),
            Source::V7(s) => s.use_device(path, file_key, proof_key),
            Source::V8(s) => s.use_device(path, file_key, proof_key),
            Source::V9(s) => s.use_device(path, file_key, proof_key),
        }
    }

    /// The `threads` its decoder was opened with (tests).
    pub fn threads(&self) -> String {
        match self {
            Source::V6(s) => s.threads(),
            Source::V7(s) => s.threads(),
            Source::V8(s) => s.threads(),
            Source::V9(s) => s.threads(),
        }
    }

    /// The bytes of its decoder's surfaces on the device (0 — it decodes on the processor).
    pub fn surface_bytes(&self) -> u64 {
        match self {
            Source::V6(s) => s.surface_bytes(),
            Source::V7(s) => s.surface_bytes(),
            Source::V8(s) => s.surface_bytes(),
            Source::V9(s) => s.surface_bytes(),
        }
    }

    /// The verdict this open made of the file, with the device it is of; `None` — it stood, or none was asked.
    pub fn take_proof(&mut self) -> Option<(String, Verdict)> {
        match self {
            Source::V6(s) => s.take_proof(),
            Source::V7(s) => s.take_proof(),
            Source::V8(s) => s.take_proof(),
            Source::V9(s) => s.take_proof(),
        }
    }

    /// The pictures the device gave, and the time their way to memory took, ns.
    pub fn device_pictures(&self) -> (u64, u64) {
        match self {
            Source::V6(s) => s.device_pictures(),
            Source::V7(s) => s.device_pictures(),
            Source::V8(s) => s.device_pictures(),
            Source::V9(s) => s.device_pictures(),
        }
    }

    /// What decodes this source's pictures (hw-segment-decode).
    pub fn video_decode(&self) -> VideoDecode {
        match self {
            Source::V6(s) => s.video_decode(),
            Source::V7(s) => s.video_decode(),
            Source::V8(s) => s.video_decode(),
            Source::V9(s) => s.video_decode(),
        }
    }

    /// (backward_reopens, frames_decoded) — performance diagnostics.
    pub fn video_debug_stats(&self) -> (u64, u64) {
        match self {
            Source::V6(s) => s.video_debug_stats(),
            Source::V7(s) => s.video_debug_stats(),
            Source::V8(s) => s.video_debug_stats(),
            Source::V9(s) => s.video_debug_stats(),
        }
    }

    pub fn keyframe_before(&self, pts: Tick) -> Option<Tick> {
        match self {
            Source::V6(s) => s.keyframe_before(pts),
            Source::V7(s) => s.keyframe_before(pts),
            Source::V8(s) => s.keyframe_before(pts),
            Source::V9(s) => s.keyframe_before(pts),
        }
    }
}

// ---- an encoder's own surfaces (export-into-surface) ---------------------------------------------

/// The surfaces of an opened muxer's device encoder, handed out to be drawn into.
pub enum SurfacePool {
    V6(v6::SurfacePool),
    V7(v7::SurfacePool),
    V8(v8::SurfacePool),
    V9(v9::SurfacePool),
}

/// One of them, held until it is written or dropped.
pub enum Surface {
    V6(v6::Surface),
    V7(v7::Surface),
    V8(v8::Surface),
    V9(v9::Surface),
}

impl SurfacePool {
    /// A free surface; `None` — the encoder holds all it may.
    pub fn acquire(&self) -> Result<Option<Surface>, FfError> {
        Ok(match self {
            SurfacePool::V6(p) => p.acquire()?.map(Surface::V6),
            SurfacePool::V7(p) => p.acquire()?.map(Surface::V7),
            SurfacePool::V8(p) => p.acquire()?.map(Surface::V8),
            SurfacePool::V9(p) => p.acquire()?.map(Surface::V9),
        })
    }

    /// Nothing more is handed out (a render that goes on by upload).
    pub fn forget(&self) {
        match self {
            SurfacePool::V6(p) => p.forget(),
            SurfacePool::V7(p) => p.forget(),
            SurfacePool::V8(p) => p.forget(),
            SurfacePool::V9(p) => p.forget(),
        }
    }

    /// What the driver exports of it, with file descriptors of the caller's own; `Err` — in words.
    pub fn describe(&self, s: &Surface) -> Result<surface::DmaBuf, String> {
        match (self, s) {
            (SurfacePool::V6(p), Surface::V6(s)) => p.describe(s),
            (SurfacePool::V7(p), Surface::V7(s)) => p.describe(s),
            (SurfacePool::V8(p), Surface::V8(s)) => p.describe(s),
            (SurfacePool::V9(p), Surface::V9(s)) => p.describe(s),
            _ => Err("a surface of another FFmpeg".into()),
        }
    }

    /// What the surface holds, read by the driver: packed NV12 of the picture.
    pub fn read_back(&self, s: &Surface) -> Result<Vec<u8>, FfError> {
        match (self, s) {
            (SurfacePool::V6(p), Surface::V6(s)) => p.read_back(s),
            (SurfacePool::V7(p), Surface::V7(s)) => p.read_back(s),
            (SurfacePool::V8(p), Surface::V8(s)) => p.read_back(s),
            (SurfacePool::V9(p), Surface::V9(s)) => p.read_back(s),
            _ => Err(FfError::Av("a surface of another FFmpeg".into())),
        }
    }

    /// The same encoder's surfaces drawn into by `card` in a throwaway process (export-into-surface D6).
    pub fn trial(&self, card: &str) -> hw_trial::Verdict {
        match self {
            SurfacePool::V6(p) => p.trial(card),
            SurfacePool::V7(p) => p.trial(card),
            SurfacePool::V8(p) => p.trial(card),
            SurfacePool::V9(p) => p.trial(card),
        }
    }

    /// The picture's size.
    pub fn size(&self) -> (u32, u32) {
        match self {
            SurfacePool::V6(p) => p.size(),
            SurfacePool::V7(p) => p.size(),
            SurfacePool::V8(p) => p.size(),
            SurfacePool::V9(p) => p.size(),
        }
    }

    /// The surfaces' number and the bytes of all of them.
    pub fn bytes(&self) -> (usize, u64) {
        match self {
            SurfacePool::V6(p) => p.bytes(),
            SurfacePool::V7(p) => p.bytes(),
            SurfacePool::V8(p) => p.bytes(),
            SurfacePool::V9(p) => p.bytes(),
        }
    }

    /// The render node the encoder's device opened.
    pub fn node(&self) -> &str {
        match self {
            SurfacePool::V6(p) => &p.node,
            SurfacePool::V7(p) => &p.node,
            SurfacePool::V8(p) => &p.node,
            SurfacePool::V9(p) => &p.node,
        }
    }
}

impl Surface {
    /// The encoder's number of it: the pool hands the same ones out again.
    pub fn id(&self) -> u64 {
        match self {
            Surface::V6(s) => s.id(),
            Surface::V7(s) => s.id(),
            Surface::V8(s) => s.id(),
            Surface::V9(s) => s.id(),
        }
    }
}

impl Muxer {
    /// The encoder's surfaces, to be drawn into (export-into-surface D2): a VAAPI encoder of NV12 opened
    /// inside [`with_surfaces`]; `Err` — in words, empty where there is nothing to say (no device encoder).
    pub fn surfaces(&self) -> Result<SurfacePool, String> {
        match self {
            Muxer::V6(m) => m.surfaces().map(SurfacePool::V6),
            Muxer::V7(m) => m.surfaces().map(SurfacePool::V7),
            Muxer::V8(m) => m.surfaces().map(SurfacePool::V8),
            Muxer::V9(m) => m.surfaces().map(SurfacePool::V9),
        }
    }

    /// A drawn surface to the encoder, in order; its submission has finished.
    pub fn write_surface(&mut self, s: Surface) -> Result<(), FfError> {
        match (self, s) {
            (Muxer::V6(m), Surface::V6(s)) => m.write_surface(s),
            (Muxer::V7(m), Surface::V7(s)) => m.write_surface(s),
            (Muxer::V8(m), Surface::V8(s)) => m.write_surface(s),
            (Muxer::V9(m), Surface::V9(s)) => m.write_surface(s),
            _ => Err(FfError::Av("a surface of another FFmpeg".into())),
        }
    }
}

thread_local! {
    static SURFACES: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Open the muxers inside `f` with surfaces to hand out: a pool larger by what is drawn ahead.
pub fn with_surfaces<R>(f: impl FnOnce() -> R) -> R {
    struct Back(bool);
    impl Drop for Back {
        fn drop(&mut self) {
            SURFACES.with(|s| s.set(self.0));
        }
    }
    let _back = Back(SURFACES.with(|s| s.replace(true)));
    f()
}

/// A muxer opened now on this thread makes surfaces to hand out: asked for, and not switched off
/// (`KT_EXPORT_SURFACE=off`, an A/B of the same file).
pub(crate) fn surfaces_wanted() -> bool {
    SURFACES.with(|s| s.get()) && std::env::var("KT_EXPORT_SURFACE").as_deref() != Ok("off")
}
