// Decoder implementation. INCLUDED (include!) into each version module,
// therefore `ffi` and `Api` here are the types of the specific major version of FFmpeg.
//
// The logic is a port of the former rsmpeg variant:
// two independent demuxers per file, a packet index on open,
// sample-accurate audio seek, threads=auto for every codec (the decoder is recreated on a backward
// seek, so frame threads are safe), the source's own colour matrix and range into RGBA
// (source-colour-matrix), and the platform's decode device where one is asked (hw-segment-decode).

use crate::colour::{self, ColourTags, Kind, PeakFrom, SourceColour};
use crate::{FfError, Probe, RgbaFrame};
use kt_time::{AUDIO_CHANNELS, AUDIO_SAMPLE_RATE, TICK_HZ, Tick};
use std::collections::VecDeque;
use std::ffi::CString;

const FORWARD_SEEK_THRESHOLD_OUT_SAMPLES: i64 = 3 * AUDIO_SAMPLE_RATE as i64;
const VIDEO_FORWARD_DECODE_MAX_TICKS: i64 = 4 * TICK_HZ;
const AVERROR_EAGAIN: c_int = -11; // EAGAIN
const AVERROR_EOF_: c_int = -0x20464F45; // FFERRTAG('E','O','F',' ')
/// bindgen does not pick up these #defines (complex expressions / casts);
/// the values are stable across all FFmpeg majors.
const AV_NOPTS_VALUE: i64 = i64::MIN;
/// A packet the file ended inside of (a cut MP4's last sample): it decodes to an error, no picture.
const PKT_FLAG_CORRUPT: c_int = 2;
const AVSEEK_FLAG_BACKWARD: c_int = 1;

fn tb(num: i32, den: i32) -> ffi::AVRational {
    ffi::AVRational { num, den }
}

/// The colour tags of a stream's codec parameters (source-colour-matrix).
fn stream_colour_tags(par: &ffi::AVCodecParameters) -> ColourTags {
    ColourTags {
        matrix: par.color_space as u32,
        range: par.color_range as u32,
        primaries: par.color_primaries as u32,
        transfer: par.color_trc as u32,
    }
}

/// A `yuvj*` pixel format: swscale reads it as full range of its own accord.
fn is_jpeg_format(format: c_int) -> bool {
    [
        ffi::AV_PIX_FMT_YUVJ420P,
        ffi::AV_PIX_FMT_YUVJ422P,
        ffi::AV_PIX_FMT_YUVJ444P,
        ffi::AV_PIX_FMT_YUVJ440P,
        ffi::AV_PIX_FMT_YUVJ411P,
    ]
    .iter()
    .any(|f| *f as c_int == format)
}

/// What a pixel format's samples are: YUV is three or more components, neither RGB nor a palette; grey and
/// PAL8 pictures are neither and keep swscale's own conversion.
fn kind_of(api: &Api, format: c_int) -> Option<Kind> {
    let d = unsafe { (api.av_pix_fmt_desc_get)(format as ffi::AVPixelFormat).as_ref() }?;
    let is = |flag| d.flags & flag as u64 != 0;
    if d.nb_components < 3 || is(ffi::AV_PIX_FMT_FLAG_PAL) {
        return None;
    }
    Some(if is(ffi::AV_PIX_FMT_FLAG_RGB) { Kind::Rgb } else { Kind::Yuv })
}

/// A format's alpha and the bits of a sample.
fn alpha_and_depth(api: &Api, format: c_int) -> (bool, u32) {
    match unsafe { (api.av_pix_fmt_desc_get)(format as ffi::AVPixelFormat).as_ref() } {
        Some(d) => (d.flags & ffi::AV_PIX_FMT_FLAG_ALPHA as u64 != 0, d.comp[0].depth.max(1) as u32),
        None => (false, 8),
    }
}

/// A picture's colour tags, what it lacks taken from the stream.
fn picture_tags(f: &ffi::AVFrame, stream: ColourTags) -> ColourTags {
    let own = ColourTags {
        matrix: f.colorspace as u32,
        range: f.color_range as u32,
        primaries: f.color_primaries as u32,
        transfer: f.color_trc as u32,
    };
    own.or(stream)
}

/// The matrix and range a YUV picture has.
fn picture_colour(f: &ffi::AVFrame, tags: ColourTags) -> SourceColour {
    tags.resolve(f.width.max(0) as u32, f.height.max(0) as u32, is_jpeg_format(f.format))
}

/// The matrix and range a picture converts with, or `None` when it is swscale's own default
/// (then the context is left untouched and the former bytes stay — invariant 11).
fn conversion_colour(api: &Api, f: &ffi::AVFrame, tags: ColourTags) -> Option<SourceColour> {
    if kind_of(api, f.format) != Some(Kind::Yuv) {
        return None;
    }
    let c = picture_colour(f, tags);
    ((c.matrix, c.full_range) != SourceColour::swscale_default(is_jpeg_format(f.format))).then_some(c)
}

/// The peak a picture states, cd/m² (hdr-sources-to-sdr D2): its MaxCLL, else its mastering display's.
fn stated_peak(api: &Api, f: *const ffi::AVFrame) -> Option<(u32, PeakFrom)> {
    let side = |kind| unsafe {
        (api.av_frame_get_side_data)(f, kind).as_ref().filter(|s| !s.data.is_null()).map_or(core::ptr::null(), |s| s.data as *const c_void)
    };
    peak_of(side(ffi::AV_FRAME_DATA_CONTENT_LIGHT_LEVEL), side(ffi::AV_FRAME_DATA_MASTERING_DISPLAY_METADATA))
}

/// The same of a stream's container.
fn stream_peak(st: &ffi::AVStream) -> Option<(u32, PeakFrom)> {
    let side = |kind| {
        stream_side_data(st)
            .iter()
            .find(|d| d.type_ == kind && !d.data.is_null())
            .map_or(core::ptr::null(), |d| d.data as *const c_void)
    };
    peak_of(side(ffi::AV_PKT_DATA_CONTENT_LIGHT_LEVEL), side(ffi::AV_PKT_DATA_MASTERING_DISPLAY_METADATA))
}

fn peak_of(light: *const c_void, display: *const c_void) -> Option<(u32, PeakFrom)> {
    let cll = unsafe { (light as *const ffi::AVContentLightMetadata).as_ref() }.map_or(0, |l| l.MaxCLL);
    if cll > 0 {
        return Some((colour::clamp_peak(cll), PeakFrom::MaxCll));
    }
    let m = unsafe { (display as *const ffi::AVMasteringDisplayMetadata).as_ref() }?;
    let l = m.max_luminance;
    if m.has_luminance == 0 || l.num <= 0 || l.den <= 0 {
        return None;
    }
    let nits = (l.num as i64 * 2 + l.den as i64) / (l.den as i64 * 2);
    Some((colour::clamp_peak(nits.min(u32::MAX as i64) as u32), PeakFrom::Mastering))
}

/// The first picture of a stream, from its first key packet alone.
fn first_picture(api: &Api, fmt: *mut ffi::AVFormatContext, stream: c_int) -> Option<*mut ffi::AVFrame> {
    let codec = unsafe { (*(**(*fmt).streams.add(stream as usize)).codecpar).codec_id };
    let mut dec = VideoPath::open_decoder(api, fmt, stream, codec, "1", None).ok()?;
    let pkt = unsafe { (api.av_packet_alloc)() };
    let mut frame = unsafe { (api.av_frame_alloc)() };
    let got = unsafe {
        let mut got = false;
        while (api.av_read_frame)(fmt, pkt) >= 0 {
            let ours = (*pkt).stream_index == stream
                && (*pkt).flags & ffi::AV_PKT_FLAG_KEY as c_int != 0
                && (*pkt).flags & ffi::AV_PKT_FLAG_DISCARD as c_int == 0;
            if ours {
                let sent = (api.avcodec_send_packet)(dec, pkt) >= 0;
                (api.avcodec_send_packet)(dec, core::ptr::null());
                got = sent && (api.avcodec_receive_frame)(dec, frame) >= 0;
                (api.av_packet_unref)(pkt);
                break;
            }
            (api.av_packet_unref)(pkt);
        }
        got
    };
    unsafe {
        (api.av_packet_free)(&mut (pkt as *mut _));
        (api.avcodec_free_context)(&mut dec);
        if !got {
            (api.av_frame_free)(&mut frame);
        }
    }
    got.then_some(frame)
}

/// Checks that `wanted` (the index from the scan context) exists and has the
/// required type in THIS context; otherwise it searches again. For lazy demuxers
/// (ogg) the number of streams in a new context may differ — a foreign index
/// without a check led to av_assert0 inside libavformat (process abort).
fn resolve_stream_index(
    api: &Api,
    fmt: *mut ffi::AVFormatContext,
    wanted: c_int,
    media_type: ffi::AVMediaType,
    what: &str,
) -> Result<c_int, FfError> {
    let nb = unsafe { (*fmt).nb_streams } as c_int;
    if wanted >= 0 && wanted < nb {
        let st = unsafe { &**(*fmt).streams.add(wanted as usize) };
        let par = unsafe { &*st.codecpar };
        if par.codec_type == media_type
            && (st.disposition as u32 & ffi::AV_DISPOSITION_ATTACHED_PIC) == 0
        {
            return Ok(wanted);
        }
    }
    let found = unsafe {
        (api.av_find_best_stream)(fmt, media_type, -1, -1, core::ptr::null_mut(), 0)
    };
    if found >= 0 && found < nb {
        return Ok(found);
    }
    Err(FfError::Av(format!("{what}: stream not found in context (nb_streams={nb})")))
}

/// The source timecode's read (multicam-convenience 2.1): the muxer's
/// `timecode` tag, then the video stream's, then a `tmcd` DATA stream's —
/// the stream's own frame rate is the timecode's rate. `None` — nothing
/// carries one, or no rate answers.
fn read_timecode(
    api: &Api,
    fmt: *mut ffi::AVFormatContext,
    video_idx: c_int,
    fps: Option<(u32, u32)>,
) -> Option<Tick> {
    let get = |md: *const ffi::AVDictionary| -> Option<String> {
        let e =
            unsafe { (api.av_dict_get)(md, c"timecode".as_ptr() as *const c_char, core::ptr::null(), 0) };
        if e.is_null() {
            return None;
        }
        let v = unsafe { std::ffi::CStr::from_ptr((*e).value) };
        Some(v.to_string_lossy().into_owned())
    };
    let mut tc: Option<String> = get(unsafe { (*fmt).metadata });
    let mut rate: Option<ffi::AVRational> = None;
    if tc.is_none() && video_idx >= 0 {
        let st = unsafe { &**(*fmt).streams.add(video_idx as usize) };
        rate = Some(st.avg_frame_rate);
        tc = get((*st).metadata);
    }
    if tc.is_none() {
        let nb = unsafe { (*fmt).nb_streams } as usize;
        for i in 0..nb {
            let st = unsafe { &**(*fmt).streams.add(i) };
            let par = unsafe { &*st.codecpar };
            // the tmcd row: the codec id constant is outside this build's allowlist
                // window; the CONTAINER TAG is the same word in every writer
                if par.codec_type == ffi::AVMEDIA_TYPE_DATA && par.codec_tag == 0x6463_6D74 {
                if st.r_frame_rate.num > 0 && st.r_frame_rate.den > 0 {
                    rate = Some(st.r_frame_rate);
                }
                let found = get((*st).metadata);
                if found.is_some() {
                    tc = found;
                    break;
                }
            }
        }
    }
    let Some(tc) = tc else { return None };
    let (rn, rd) = match rate {
        Some(r) if r.num > 0 && r.den > 0 => (r.num as u32, r.den as u32),
        _ => fps?,
    };
    crate::parse_timecode(&tc, (rn, rd))
}

fn averr(api: &Api, ctx: &str, code: c_int) -> FfError {
    let mut buf = [0i8; 256];
    unsafe { (api.av_strerror)(code, buf.as_mut_ptr() as *mut c_char, buf.len()) };
    let msg = unsafe { core::ffi::CStr::from_ptr(buf.as_ptr() as *const c_char) }
        .to_string_lossy()
        .to_string();
    FfError::Av(format!("{ctx}: {msg} ({code})"))
}

/// Packet index taken by one scan on open (without decode).
struct PacketIndex {
    /// (pkt_pts) of audio packets in the audio stream’s timebase.
    audio_pts: Vec<i64>,
    /// video keyframe pts (video stream timebase), sorted.
    video_keyframes: Vec<i64>,
    /// The last video packet’s pts (video stream timebase): where the file’s pictures really
    /// reach. A file cut short under the running program keeps its header’s duration, and the
    /// holder answers the ticks past the cut with its last frame (`frame_for`’s EOF hold,
    /// render-speed-no-card D1) — a TRACKER must not take that for the file’s frame
    /// (found-defects 1523).
    video_end_ts: i64,
}

struct AudioPath {
    fmt: *mut ffi::AVFormatContext,
    dec: *mut ffi::AVCodecContext,
    swr: *mut ffi::SwrContext,
    stream_index: c_int,
    time_base: ffi::AVRational,
    start_time: i64,
    fifo: VecDeque<f32>,
    /// Absolute number of the first frame in the fifo (48k). None before the anchor.
    fifo_start: Option<i64>,
    eof: bool,
    /// Seeks of this path (t1762).
    seeks: u64,
}

struct VideoPath {
    /// The `threads` option of its decoder, kept for the reopen on a backward seek.
    threads: String,
    fmt: *mut ffi::AVFormatContext,
    dec: *mut ffi::AVCodecContext,
    stream_index: c_int,
    time_base: ffi::AVRational,
    start_time: i64,
    codec_id: ffi::AVCodecID,
    last_pts: Option<i64>,
    /// Where the last seek went: a device that fails before its first picture after it hands over there.
    sought: Option<i64>,
    /// Its surfaces are a render's (`DecodeSettings::claim`).
    claim: bool,
    /// The response frame to the last request: the greatest pts <= the target. Ownership
    /// belongs to the stream — the caller only converts it, does not free it.
    held: *mut ffi::AVFrame,
    held_pts: i64,
    /// The first decoded frame AFTER the target: it has already cost a decode, and
    /// it cannot be discarded — otherwise the next request would go into a seek
    /// (item 14, round 14: that is where the seek storm came from when the project fps was higher than the
    /// source fps).
    pending: *mut ffi::AVFrame,
    pending_pts: i64,
    /// SINGLE IMAGE (R.67): the file holds one frame, and a seek over it
    /// is not needed by the image demuxer — but attempting it left the
    /// stream without a single frame (“out of range” at any tick, that very
    /// eternal “Loading…”).
    still: bool,
    rgba: Rgba,
    /// The converters of a span's worker threads (render-speed-no-card D2), and how many.
    span_rgba: Vec<Rgba>,
    rgba_threads: usize,
    eof: bool,
    /// Diagnostics: decoder recreations (backward) and decoded frames.
    backward_reopens: u64,
    frames_decoded: u64,
    /// The device the decoder decodes on (hw-segment-decode), `None` — the processor.
    hw: Option<HwDecode>,
    /// What decodes the pictures, as the report and the trace name it.
    decode: crate::VideoDecode,
    /// A file proven on a device whose surfaces found no room: asked again at the next reopen (D4).
    no_room: Option<HwDecode>,
    /// The file's identity, under which a fault is told.
    file_key: u64,
    /// Pictures from the device, and their way to memory, ns.
    from_device: (u64, u64),
}

/// A decode device (hw-segment-decode D1): VAAPI on Linux, D3D11VA on Windows. The decoder takes a
/// reference of `device`; its pictures come in `pix` and are carried to the processor's memory
/// (`av_hwframe_transfer_data`, NV12) before the conversion every picture takes.
struct HwDecode {
    device: *mut ffi::AVBufferRef,
    pix: ffi::AVPixelFormat,
    /// The device's name in the report (its render node, or the adapter).
    name: String,
    /// The file's proof on it, and the decoder's surfaces in the memory ledger.
    proof: Option<crate::Proof>,
    surfaces: Option<crate::Surfaces>,
    /// The render node, where there is one.
    node: Option<String>,
}

impl Drop for HwDecode {
    fn drop(&mut self) {
        if let Ok(hw) = hw_api() {
            unsafe { (hw.av_buffer_unref)(&mut self.device) };
        }
    }
}

/// A decode device of the process (device-decode-sources D3): its own reference is never released — the
/// driver stays behind the process's end (`hw_device_opened`).
struct SharedDevice(*mut ffi::AVBufferRef);

// SAFETY: a device context is reference counted, and its API is called from several threads: FFmpeg locks
// D3D11's, libva's displays are thread-safe
unsafe impl Send for SharedDevice {}

static DECODE_DEVICES: std::sync::Mutex<Vec<(String, SharedDevice)>> = std::sync::Mutex::new(Vec::new());

/// The layout the processor's decoder gives, by its format.
fn layout_of(format: c_int) -> Option<crate::layout::Layout> {
    use crate::layout::Layout;
    match format {
        ffi::AV_PIX_FMT_YUV420P => Some(Layout::Yuv420p),
        ffi::AV_PIX_FMT_YUVJ420P => Some(Layout::Yuvj420p),
        ffi::AV_PIX_FMT_YUV420P10LE => Some(Layout::Yuv420p10),
        _ => None,
    }
}

fn format_of(l: crate::layout::Layout) -> c_int {
    use crate::layout::Layout;
    match l {
        Layout::Yuv420p => ffi::AV_PIX_FMT_YUV420P,
        Layout::Yuvj420p => ffi::AV_PIX_FMT_YUVJ420P,
        Layout::Yuv420p10 => ffi::AV_PIX_FMT_YUV420P10LE,
    }
}

fn device_codec(id: ffi::AVCodecID) -> crate::layout::Codec {
    use crate::layout::Codec;
    match id {
        ffi::AV_CODEC_ID_H264 => Codec::H264,
        ffi::AV_CODEC_ID_HEVC => Codec::Hevc,
        ffi::AV_CODEC_ID_VP9 => Codec::Vp9,
        ffi::AV_CODEC_ID_AV1 => Codec::Av1,
        ffi::AV_CODEC_ID_MPEG2VIDEO => Codec::Mpeg2,
        ffi::AV_CODEC_ID_MPEG4 => Codec::Mpeg4,
        ffi::AV_CODEC_ID_VC1 | ffi::AV_CODEC_ID_WMV3 => Codec::Vc1,
        _ => Codec::Other,
    }
}

/// A plane of a frame in memory.
unsafe fn plane<'a>(f: *const ffi::AVFrame, i: usize, rows: usize) -> crate::layout::Plane<'a> {
    unsafe {
        let line = (*f).linesize[i].max(0) as usize;
        crate::layout::Plane { data: core::slice::from_raw_parts((*f).data[i], line * rows), line }
    }
}

/// A device's picture in memory (NV12, P010) as the processor's decoder lays the stream out (D1), with its
/// time and its tags.
fn lay_out(api: &Api, src: *const ffi::AVFrame, l: crate::layout::Layout) -> Result<*mut ffi::AVFrame, FfError> {
    let (w, h) = unsafe { ((*src).width.max(0) as usize, (*src).height.max(0) as usize) };
    let want = if l.ten_bit() { ffi::AV_PIX_FMT_P010LE } else { ffi::AV_PIX_FMT_NV12 };
    if unsafe { (*src).format } != want {
        return Err(FfError::Av("the device's picture is of another format".into()));
    }
    unsafe {
        let mut f = (api.av_frame_alloc)();
        (*f).format = format_of(l);
        ((*f).width, (*f).height) = (w as c_int, h as c_int);
        let r = (api.av_frame_get_buffer)(f, 0);
        if r < 0 {
            (api.av_frame_free)(&mut f);
            return Err(averr(api, "video: the picture's memory", r));
        }
        let ch = h.div_ceil(2);
        let out = [(0, h), (1, ch), (2, ch)].map(|(i, rows)| {
            let line = (*f).linesize[i] as usize;
            crate::layout::PlaneMut { data: core::slice::from_raw_parts_mut((*f).data[i], line * rows), line }
        });
        let (y, uv) = (plane(src, 0, h), plane(src, 1, ch));
        if l.ten_bit() {
            crate::layout::split_p010(w, h, y, uv, out);
        } else {
            crate::layout::split_nv12(w, h, y, uv, out);
        }
        Ok(f)
    }
}

/// Where two laid out pictures differ: the bytes of their samples that do.
fn differing(a: *const ffi::AVFrame, b: *const ffi::AVFrame, l: crate::layout::Layout) -> Option<u64> {
    let dims = |f: *const ffi::AVFrame| unsafe { ((*f).width, (*f).height, (*f).format) };
    if dims(a) != dims(b) {
        return None;
    }
    let (w, h) = (dims(a).0 as usize, dims(a).1 as usize);
    let bytes = if l.ten_bit() { 2 } else { 1 };
    let mut n = 0;
    for (i, row, rows) in [(0, w * bytes, h), (1, w.div_ceil(2) * bytes, h.div_ceil(2)), (2, w.div_ceil(2) * bytes, h.div_ceil(2))] {
        let (pa, pb) = unsafe { (plane(a, i, rows), plane(b, i, rows)) };
        for y in 0..rows {
            let (ra, rb) = (&pa.data[y * pa.line..][..row], &pb.data[y * pb.line..][..row]);
            n += ra.iter().zip(rb).filter(|(x, y)| x != y).count() as u64;
        }
    }
    Some(n)
}

/// The decoder's `get_format`: the device's picture format when the decoder offers it, else the
/// processor's (the last of the list: FFmpeg puts the software formats after the hardware ones).
/// The device's format travels in `opaque`.
unsafe extern "C" fn pick_hw_format(
    ctx: *mut ffi::AVCodecContext,
    list: *const ffi::AVPixelFormat,
) -> ffi::AVPixelFormat {
    unsafe {
        let want = (*ctx).opaque as isize as ffi::AVPixelFormat;
        let mut p = list;
        let mut last = ffi::AV_PIX_FMT_NONE;
        while *p != ffi::AV_PIX_FMT_NONE {
            if *p == want {
                return want;
            }
            last = *p;
            p = p.add(1);
        }
        last
    }
}

/// This platform's decode device, opened once in the process (device-decode-sources D3), or why there is none. On Linux each render node meets
/// a throwaway process first, once per process (`crate::decode_device_verdict`); a node it refused
/// is skipped with its reason.
fn open_decode_device(api: &Api) -> Result<HwDecode, String> {
    let hw = hw_api().map_err(|m| format!("hardware context functions missing: {m}"))?;
    let create = |kind: ffi::AVHWDeviceType, node: Option<&str>| -> Result<*mut ffi::AVBufferRef, String> {
        let key = node.unwrap_or("").to_string();
        let mut opened = DECODE_DEVICES.lock().unwrap();
        if let Some((_, d)) = opened.iter().find(|(k, _)| *k == key) {
            return Ok(unsafe { (hw.av_buffer_ref)(d.0) });
        }
        let c = node.map(|n| CString::new(n).map_err(|_| "device path contains NUL".to_string())).transpose()?;
        let mut dev: *mut ffi::AVBufferRef = core::ptr::null_mut();
        unsafe { (api.av_log_set_level)(8) };
        let r = unsafe {
            (hw.av_hwdevice_ctx_create)(
                &mut dev,
                kind,
                c.as_ref().map_or(core::ptr::null(), |c| c.as_ptr()),
                core::ptr::null_mut(),
                0,
            )
        };
        unsafe { (api.av_log_set_level)(16) };
        if r >= 0 && !dev.is_null() {
            crate::hw_device_opened();
            let mine = unsafe { (hw.av_buffer_ref)(dev) };
            opened.push((key, SharedDevice(dev)));
            Ok(mine)
        } else {
            Err(format!("code {r}"))
        }
    };
    match crate::search::Os::NATIVE {
        crate::search::Os::Linux => {
            let mut why = Vec::new();
            for node in crate::vaapi_device_paths() {
                if let Err(refused) = crate::decode_device_verdict(&node) {
                    why.push(format!("{node}: {refused}"));
                    continue;
                }
                match create(ffi::AV_HWDEVICE_TYPE_VAAPI, Some(&node)) {
                    Ok(device) => {
                        return Ok(HwDecode {
                            device,
                            pix: ffi::AV_PIX_FMT_VAAPI,
                            name: format!("vaapi {node}"),
                            proof: None,
                            surfaces: None,
                            node: Some(node),
                        });
                    }
                    Err(e) => why.push(format!("{node}: {e}")),
                }
            }
            Err(if why.is_empty() {
                format!("no VAAPI device (no render node in {})", crate::vaapi_device_dir_hint())
            } else {
                format!("no VAAPI device ({})", why.join(", "))
            })
        }
        crate::search::Os::Windows => create(ffi::AV_HWDEVICE_TYPE_D3D11VA, None)
            .map(|device| HwDecode { device, pix: ffi::AV_PIX_FMT_D3D11, name: "d3d11va".into(), proof: None, surfaces: None, node: None })
            .map_err(|e| format!("no D3D11VA device ({e})")),
    }
}

pub(crate) fn damaged(f: &ffi::AVFrame) -> bool {
    f.flags & ffi::AV_FRAME_FLAG_CORRUPT as c_int != 0 || f.decode_error_flags != 0
}

/// A picture of the device in memory, laid out as the processor's (D1); the picture itself stays the caller's.
fn from_device(api: &Api, h: &HwDecode, frame: *const ffi::AVFrame) -> Result<*mut ffi::AVFrame, String> {
    let Some(p) = h.proof else { return Err("the file is not proven".into()) };
    if unsafe { (*frame).format } != h.pix {
        return Err("the decoder did not take the device for this stream".into());
    }
    // a damaged picture: the processor conceals what is missing, the device shows what its driver does
    if damaged(unsafe { &*frame }) {
        return Err("a picture is damaged".into());
    }
    if unsafe { (*frame).crop_top != 0 || (*frame).crop_left != 0 } {
        return Err("a picture is cropped at its top or left".into());
    }
    let hwapi = hw_api().map_err(|m| format!("hardware context functions missing: {m}"))?;
    let mut sw = unsafe { (api.av_frame_alloc)() };
    let r = unsafe { (hwapi.av_hwframe_transfer_data)(sw, frame, 0) };
    let laid = if r < 0 {
        Err(format!("a picture from the device: code {r}"))
    } else {
        lay_out(api, sw, p.layout).map_err(|e| e.to_string())
    };
    unsafe { (api.av_frame_free)(&mut sw) };
    let out = laid?;
    unsafe {
        (*out).pts = (*frame).pts;
        (*out).best_effort_timestamp = (*frame).best_effort_timestamp;
        (*out).colorspace = (*frame).colorspace;
        (*out).color_range = (*frame).color_range;
        (*out).color_primaries = (*frame).color_primaries;
        (*out).color_trc = (*frame).color_trc;
        (*out).sample_aspect_ratio = (*frame).sample_aspect_ratio;
    }
    Ok(out)
}

/// A frame of ours, freed with the scope.
struct Own<'a>(&'a Api, *mut ffi::AVFrame);

impl Drop for Own<'_> {
    fn drop(&mut self) {
        unsafe { (self.0.av_frame_free)(&mut self.1) };
    }
}

/// The proof (D2): the file's first keyframe, alone, on the device and on the processor; laid out, every
/// sample equal. The bytes of the device decoder's surfaces with it.
fn prove(api: &Api, path: &str, stream: c_int, codec: ffi::AVCodecID, h: &HwDecode) -> crate::Verdict {
    use crate::layout::{Layout, eligible};
    let c = CString::new(path).map_err(|_| "path contains NUL".to_string())?;
    let mut fmt: *mut ffi::AVFormatContext = core::ptr::null_mut();
    if unsafe { (api.avformat_open_input)(&mut fmt, c.as_ptr(), core::ptr::null(), core::ptr::null_mut()) } < 0 {
        return Err("the file does not open for its proof".into());
    }
    unsafe { (api.avformat_find_stream_info)(fmt, core::ptr::null_mut()) };
    let pkt = unsafe { (api.av_packet_alloc)() };
    let verdict = (|| -> crate::Verdict {
        // one packet, for both decoders
        loop {
            if unsafe { (api.av_read_frame)(fmt, pkt) } < 0 {
                return Err("it has no keyframe".into());
            }
            let (si, flags) = unsafe { ((*pkt).stream_index, (*pkt).flags) };
            // (an edit list that starts inside a GOP: a discarded packet gives no picture)
            let discarded = flags & ffi::AV_PKT_FLAG_DISCARD as c_int != 0;
            if si == stream && flags & ffi::AV_PKT_FLAG_KEY as c_int != 0 && !discarded {
                break;
            }
            unsafe { (api.av_packet_unref)(pkt) };
        }
        let first = |h: Option<&HwDecode>| -> Result<*mut ffi::AVFrame, String> {
            let mut dec = VideoPath::open_decoder(api, fmt, stream, codec, "1", h).map_err(|e| e.to_string())?;
            let mut frame = unsafe { (api.av_frame_alloc)() };
            let got = unsafe {
                let sent = (api.avcodec_send_packet)(dec, pkt) >= 0;
                (api.avcodec_send_packet)(dec, core::ptr::null());
                let got = sent && (api.avcodec_receive_frame)(dec, frame) >= 0;
                // a device's picture outlives its decoder by its own reference of the surfaces
                (api.avcodec_free_context)(&mut dec);
                if !got {
                    (api.av_frame_free)(&mut frame);
                }
                got
            };
            if got { Ok(frame) } else { Err("its first keyframe does not decode".into()) }
        };
        let sw = Own(api, first(None)?);
        let layout = eligible(device_codec(codec), layout_of(unsafe { (*sw.1).format }), false)?;
        let dev = Own(api, first(Some(h))?);
        let cropped = unsafe { (*dev.1).crop_top != 0 || (*dev.1).crop_left != 0 };
        eligible(device_codec(codec), Some(layout), cropped)?;
        let pool = unsafe {
            let b = (*dev.1).hw_frames_ctx;
            if b.is_null() {
                0
            } else {
                let fc = (*b).data as *const ffi::AVHWFramesContext;
                let n = if (*fc).initial_pool_size > 0 { (*fc).initial_pool_size } else { 20 } as u64;
                let px = (*fc).width as u64 * (*fc).height as u64;
                n * if layout == Layout::Yuv420p10 { px * 3 } else { px * 3 / 2 }
            }
        };
        let proof = crate::Proof { layout, pool };
        let on = HwDecode { device: core::ptr::null_mut(), pix: h.pix, name: String::new(), proof: Some(proof), surfaces: None, node: None };
        let laid = Own(api, from_device(api, &on, dev.1)?);
        match differing(laid.1, sw.1, layout) {
            Some(0) => Ok(proof),
            Some(n) => Err(format!("{} (first keyframe, {n} bytes)", crate::DIFFER)),
            None => Err("the device's picture is of another size".into()),
        }
    })();
    unsafe {
        (api.av_packet_free)(&mut (pkt as *mut _));
        (api.avformat_close_input)(&mut fmt);
    }
    verdict
}

/// The proof of a file on this platform's device, in the throwaway process: whatever it says, the driver lived
/// through it.
pub fn prove_file(api: &'static Api, path: &str, stream: c_int) -> Result<String, String> {
    let h = open_decode_device(api)?;
    let c = CString::new(path).map_err(|_| "path contains NUL".to_string())?;
    let mut fmt: *mut ffi::AVFormatContext = core::ptr::null_mut();
    if unsafe { (api.avformat_open_input)(&mut fmt, c.as_ptr(), core::ptr::null(), core::ptr::null_mut()) } < 0 {
        return Err("the file does not open for its proof".into());
    }
    unsafe { (api.avformat_find_stream_info)(fmt, core::ptr::null_mut()) };
    let codec = unsafe {
        let there = stream >= 0 && (stream as c_uint) < (*fmt).nb_streams;
        there.then(|| (*(**(*fmt).streams.add(stream as usize)).codecpar).codec_id)
    };
    unsafe { (api.avformat_close_input)(&mut fmt) };
    let codec = codec.ok_or("no such stream")?;
    Ok(match prove(api, path, stream, codec, &h) {
        Ok(_) => String::new(),
        Err(why) => why,
    })
}

/// One thread's conversion to RGBA: a context per size.
struct Rgba {
    sws: *mut ffi::SwsContext,
    sws_key: SwsKey,
    /// The stream's colour tags: a picture without its own takes these (source-colour-matrix).
    stream_colour: ColourTags,
    /// A PQ stream's peak (hdr-sources-to-sdr D2): never a picture's own, or a frame would depend on where
    /// reading began.
    peak: u32,
    /// The 16-bit picture on its way to the map (D3): held while a span is read, 50 MB of a 4K one.
    deep: Vec<u16>,
    map: Option<(colour::Path, std::sync::Arc<crate::hdr::Map>)>,
    /// Contexts of the other sizes a multi-size span converts to (export-throughput D7): the
    /// same picture to two sizes must not rebuild a context per picture.
    sws_spare: Vec<(SwsKey, *mut ffi::SwsContext)>,
}

/// A conversion context's key: destination and source size, source format, the matrix and range set on it
/// (`-1` = swscale's default), and the format it converts to.
type SwsKey = (c_int, c_int, c_int, c_int, c_int, c_int, c_int, c_int);

// SAFETY: a context is used by one thread at a time, as a decoder is
unsafe impl Send for Rgba {}

/// A reference to a decoded picture on its way to a converter thread.
struct FrameRef(*mut ffi::AVFrame);

// SAFETY: the reference is the converter's alone, and a decoded picture is not written again
unsafe impl Send for FrameRef {}

pub struct Source {
    api: &'static Api,
    probe: Probe,
    index: PacketIndex,
    /// Index came ready from the sidecar DB — the scan pass was not performed.
    index_prebuilt: bool,
    audio: Option<AudioPath>,
    video: Option<VideoPath>,
    /// The verdict this open made of the file (device-decode-sources D2).
    proof: Option<(String, crate::Verdict)>,
}

// FFmpeg pointers live inside and never leave the struct; an instance is
// owned by exactly one MediaWorker thread (invariant 5).
unsafe impl Send for Source {}

impl Source {
    pub fn open(api: &'static Api, path: &str) -> Result<Source, FfError> {
        Self::open_with_index(api, path, None)
    }

    pub fn open_with_index(
        api: &'static Api,
        path: &str,
        prebuilt: Option<crate::PrebuiltIndex>,
    ) -> Result<Source, FfError> {
        unsafe { (api.av_log_set_level)(16) }; // AV_LOG_ERROR
        let cpath = CString::new(path).map_err(|_| FfError::Av("path contains NUL".into()))?;

        // --- probe (header) + packet index (full scan without decode;
        //     when the index is ready from the sidecar DB the scan is skipped) ---
        let mut scan: *mut ffi::AVFormatContext = core::ptr::null_mut();
        let r = unsafe {
            (api.avformat_open_input)(
                &mut scan,
                cpath.as_ptr(),
                core::ptr::null(),
                core::ptr::null_mut(),
            )
        };
        if r < 0 {
            return Err(averr(api, "opening file", r));
        }
        crate::iostats::OPENS.fetch_add(1, core::sync::atomic::Ordering::Relaxed);
        let r = unsafe { (api.avformat_find_stream_info)(scan, core::ptr::null_mut()) };
        if r < 0 {
            unsafe { (api.avformat_close_input)(&mut scan) };
            return Err(averr(api, "parsing streams", r));
        }
        let audio_idx = unsafe {
            (api.av_find_best_stream)(
                scan,
                ffi::AVMEDIA_TYPE_AUDIO,
                -1,
                -1,
                core::ptr::null_mut(),
                0,
            )
        };
        let mut video_idx = unsafe {
            (api.av_find_best_stream)(
                scan,
                ffi::AVMEDIA_TYPE_VIDEO,
                -1,
                -1,
                core::ptr::null_mut(),
                0,
            )
        };
        // Cover art (attached picture, e.g. mjpeg in ogg/mp3) — not video:
        // it is a single packet without a timeline, and a seek over such a stream
        // in ogg hits av_assert0 (stream_index < ogg->nstreams) and crashes the process.
        if video_idx >= 0 {
            let st = unsafe { &**(*scan).streams.add(video_idx as usize) };
            if (st.disposition as u32 & ffi::AV_DISPOSITION_ATTACHED_PIC) != 0 {
                video_idx = -1;
            }
        }

        let index_prebuilt = prebuilt.is_some();
        let known_peak = prebuilt.as_ref().and_then(|p| p.hdr_peak);
        let index = match prebuilt {
            Some(p) => {
                // The index from the DB is already sorted on persist; sorting is
                // cheap and protects against a corrupted blob. The end is left unnamed here: the
                // prebuilt row is served only while the file is unmodified (its identity is
                // fresh), so there is no cut for a tracker to miss; the audio’s own timebase is
                // not the video’s, and deriving the end from it would lie.
                let mut idx =
                    PacketIndex { audio_pts: p.audio_pts, video_keyframes: p.video_keyframes, video_end_ts: i64::MIN };
                idx.audio_pts.sort_unstable();
                idx.video_keyframes.sort_unstable();
                idx
            }
            None => {
                let mut idx =
                    PacketIndex { audio_pts: Vec::new(), video_keyframes: Vec::new(), video_end_ts: i64::MIN };
                let pkt = unsafe { (api.av_packet_alloc)() };
                loop {
// a job of a pausable lane (a thumbnail, an index, an analysis) stops between packets while the play needs the
                    // machine (background-during-play 2.3); on a playback thread it costs a thread-local read
                    kt_time::sched::checkpoint_here();
                    let r = unsafe { (api.av_read_frame)(scan, pkt) };
                    if r < 0 {
                        break;
                    }
                    crate::iostats::PACKET_READS.fetch_add(1, core::sync::atomic::Ordering::Relaxed);
                    let p = unsafe { &*pkt };
                    if p.pts != AV_NOPTS_VALUE {
                        if p.stream_index == audio_idx {
                            idx.audio_pts.push(p.pts);
                        } else if p.stream_index == video_idx {
                            idx.video_end_ts = idx.video_end_ts.max(p.pts);
                            if (p.flags & ffi::AV_PKT_FLAG_KEY as c_int) != 0
                                && (p.flags & PKT_FLAG_CORRUPT) == 0
                            {
                                idx.video_keyframes.push(p.pts);
                            }
                        }
                    }
                    unsafe { (api.av_packet_unref)(pkt) };
                }
                unsafe { (api.av_packet_free)(&mut (pkt as *mut _)) };
                idx.audio_pts.sort_unstable();
                idx.video_keyframes.sort_unstable();
                idx
            }
        };

        let sc = unsafe { &*scan };
        // SINGLE IMAGE (R.67): image demuxers are named
        // `image2`, `png_pipe`, `jpeg_pipe`, `webp_pipe`… — the common sign
        // `_pipe` plus `image2`. The sign is taken from the FORMAT, not from the length:
        // `image2` honestly reports 0.04 s (one frame at 25 fps), and by
        // duration an image is indistinguishable from a very short video.
        let still = {
            let name = unsafe { std::ffi::CStr::from_ptr((*sc.iformat).name) }
                .to_string_lossy()
                .to_string();
            let by_format = name == "image2" || name == "image2pipe" || name.ends_with("_pipe");
            by_format && audio_idx < 0 && video_idx >= 0
        };
        let duration = if still {
            // “practically infinite”, like the stub: an image has no
            // end of material, and an event of any length shows it in full
            Tick(TICK_HZ * 3600 * 1000)
        } else if sc.duration > 0 {
            Tick(sc.duration * TICK_HZ / ffi::AV_TIME_BASE as i64)
        } else {
            Tick(0)
        };
        // an image has no frame grid of its own: `fps: None` — that is
        // “ask for any tick”, and the demuxer’s 25 fps is a container fiction
        // ALPHA of the source stream (R.67): we ask the pixel-format descriptor
        let has_alpha = if video_idx >= 0 {
            let st = unsafe { &**sc.streams.add(video_idx as usize) };
            let par = unsafe { &*st.codecpar };
            let d = unsafe { (api.av_pix_fmt_desc_get)(par.format) };
            !d.is_null() && unsafe { (*d).flags } & ffi::AV_PIX_FMT_FLAG_ALPHA as u64 != 0
        } else {
            false
        };
        let (fps, src_w, src_h, sar) = if video_idx >= 0 {
            let st = unsafe { &**sc.streams.add(video_idx as usize) };
            let par = unsafe { &*st.codecpar };
            let r = st.avg_frame_rate;
            let fps =
                if r.num > 0 && r.den > 0 { Some((r.num as u32, r.den as u32)) } else { Some((30, 1)) };
            // SAR (R.62): the stream takes priority over the codec (the container knows
            // about the remap); zero/negative — not set → 1:1
            let pick = |a: ffi::AVRational| (a.num > 0 && a.den > 0).then_some((a.num as u32, a.den as u32));
            let sar = pick(st.sample_aspect_ratio).or_else(|| pick(par.sample_aspect_ratio)).unwrap_or((1, 1));
            (fps, par.width.max(0) as u32, par.height.max(0) as u32, sar)
        } else {
            (None, 0, 0, (1, 1))
        };
        let (colour_tags, colour, kind) = if video_idx >= 0 {
            let st = unsafe { &**sc.streams.add(video_idx as usize) };
            let par = unsafe { &*st.codecpar };
            let tags = stream_colour_tags(par);
            (tags, tags.resolve(src_w, src_h, is_jpeg_format(par.format)), kind_of(api, par.format))
        } else {
            let tags = ColourTags::default();
            (tags, tags.resolve(0, 0, false), None)
        };
        let pq = matches!(colour_tags.path(kind, colour::PEAK_DEFAULT), colour::Path::Pq { .. });
        let peak = match known_peak {
            _ if !pq => None,
            Some(p) => Some(p),
            None => Some(crate::peak_once(path, || VideoPath::first_peak(api, &cpath, video_idx))),
        };
        let start_tc = if still { None } else { read_timecode(api, scan, video_idx, fps) };
        let probe = Probe {
            duration,
            has_video: video_idx >= 0,
            has_audio: audio_idx >= 0,
            fps: if still { None } else { fps },
            start_tc,
            width: src_w,
            height: src_h,
            sar,
            still,
            has_alpha,
            colour_tags,
            colour,
            path: colour_tags.path(kind, peak.map_or(colour::PEAK_DEFAULT, |p| p.0)),
            peak,
        };
        unsafe { (api.avformat_close_input)(&mut scan) };

        // --- independent demuxers (audio and video do not fight over seek) ---
        // Indices from the scan context are NOT transferable automatically: for lazy
        // demuxers (ogg) the new context may see fewer streams.
        // AudioPath/VideoPath re-check the index against their own context.
        let audio = if audio_idx >= 0 {
            Some(AudioPath::open(api, &cpath, audio_idx)?)
        } else {
            None
        };
        let video = if video_idx >= 0 {
            let mut v = VideoPath::open(api, &cpath, video_idx, still)?;
            v.rgba.peak = peak.map_or(colour::PEAK_DEFAULT, |p| p.0);
            Some(v)
        } else {
            None
        };
        Ok(Source { api, probe, index, index_prebuilt, audio, video, proof: None })
    }

    pub fn probe(&self) -> &Probe {
        &self.probe
    }

    /// The source timecode of the first frame (multicam-convenience 2.1),
    /// drop-frame understood. `None` — the file carries none.
    pub fn timecode(&self) -> Option<Tick> {
        self.probe.start_tc
    }

    pub fn packet_index(&self) -> (&[i64], &[i64]) {
        (&self.index.audio_pts, &self.index.video_keyframes)
    }

    pub fn index_was_prebuilt(&self) -> bool {
        self.index_prebuilt
    }

    pub fn keyframe_before(&self, pts: Tick) -> Option<Tick> {
        let v = self.video.as_ref()?;
        let ts = unsafe {
            (self.api.av_rescale_q)(pts.0, tb(1, TICK_HZ as i32), v.time_base)
        } + v.start_time;
        let i = self.index.video_keyframes.partition_point(|&k| k <= ts);
        let k = *self.index.video_keyframes.get(i.checked_sub(1)?)?;
        let rel = k - v.start_time;
        Some(Tick(unsafe {
            (self.api.av_rescale_q)(rel, v.time_base, tb(1, TICK_HZ as i32))
        }))
    }

    /// The timeline tick the file’s pictures really reach: the last video packet’s pts plus one
    /// frame of it. A tick past this is answered by the holder’s last frame (`frame_for`’s EOF
    /// hold, render-speed-no-card D1) — a picture the file does not carry at that tick. `None` —
    /// the scan saw no video packet with a pts, or the stream cannot be named (found-defects 1523).
    pub fn video_end(&self) -> Option<Tick> {
        if self.index.video_end_ts == i64::MIN {
            return None;
        }
        let v = self.video.as_ref()?;
        let rel = self.index.video_end_ts - v.start_time;
        let last = Tick(unsafe {
            (self.api.av_rescale_q)(rel, v.time_base, tb(1, TICK_HZ as i32))
        });
        let fps = self.probe.fps.map_or(0, |(n, d)| (n as i64).div_euclid(d.max(1) as i64)).max(1);
        Some(Tick(last.0 + TICK_HZ / fps))
    }

    pub fn read_audio_burst(&mut self, idx: i64, out: &mut [f32]) -> Result<(), FfError> {
        out.fill(0.0);
        if idx < 0 {
            return Err(FfError::OutOfRange);
        }
        let api = self.api;
        let frames = (out.len() / AUDIO_CHANNELS) as i64;
        let audio_pts = &self.index.audio_pts;
        let a = self.audio.as_mut().ok_or(FfError::OutOfRange)?;
        let t0 = idx * frames;
        let t1 = t0 + frames;

        // The end of the stream is met once (render-speed-no-card D1): a file whose header promises
        // more than it holds is asked past its end burst after burst, and a seek there costs a walk
        // through the file for nothing.
        if a.eof && a.fifo_start.is_some_and(|fs| t0 >= fs + (a.fifo.len() / AUDIO_CHANNELS) as i64) {
            return Err(FfError::OutOfRange);
        }

        let need_seek = match a.fifo_start {
            Some(fs) => {
                let fe = fs + (a.fifo.len() / AUDIO_CHANNELS) as i64;
                t0 < fs || t0 > fe + FORWARD_SEEK_THRESHOLD_OUT_SAMPLES
            }
            None => true,
        };
        if need_seek {
            // nearest indexed packet with a margin for the decoder to spin up
            let target_pts = unsafe {
                (api.av_rescale_q)(t0, tb(1, AUDIO_SAMPLE_RATE as i32), a.time_base)
            } + a.start_time;
            let pos = audio_pts.partition_point(|&pts| pts <= target_pts).saturating_sub(3);
            let seek_pts = audio_pts.get(pos).copied().unwrap_or(a.start_time);
            let r = unsafe {
                (api.av_seek_frame)(a.fmt, a.stream_index, seek_pts, AVSEEK_FLAG_BACKWARD)
            };
            if r < 0 {
                return Err(averr(api, "audio seek", r));
            }
            a.reopen_decoder(api)?;
            a.seeks += 1;
        }
        a.decode_until(api, t1)?;

        let fs = a.fifo_start.ok_or(FfError::OutOfRange)?;
        if t0 > fs {
            let drop = ((t0 - fs) as usize * AUDIO_CHANNELS).min(a.fifo.len());
            a.fifo.drain(..drop);
            a.fifo_start = Some(fs + (drop / AUDIO_CHANNELS) as i64);
        }
        let fs = a.fifo_start.unwrap();
        if fs > t0 {
            // the signal starts later than the target — the missing part stays silence
            let offset = ((fs - t0) as usize).min(frames as usize);
            let avail = (a.fifo.len() / AUDIO_CHANNELS).min(frames as usize - offset);
            for f in 0..avail {
                for ch in 0..AUDIO_CHANNELS {
                    out[(offset + f) * AUDIO_CHANNELS + ch] = a.fifo[f * AUDIO_CHANNELS + ch];
                }
            }
            return Ok(());
        }
        let have = a.fifo.len() / AUDIO_CHANNELS;
        if have == 0 && a.eof {
            return Err(FfError::OutOfRange);
        }
        for i in 0..(have.min(frames as usize) * AUDIO_CHANNELS) {
            out[i] = a.fifo[i];
        }
        Ok(())
    }

    pub fn read_video_frame(
        &mut self,
        pts: Tick,
        width: u32,
        height: u32,
        deep: bool,
    ) -> Result<RgbaFrame, FfError> {
        let out = crate::hdr::OutOf::into_out(deep);
        let api = self.api;
        let v = self.video.as_mut().ok_or(FfError::OutOfRange)?;
        let target_ts = v.target_ts(api, pts);
        v.prepare_for(api, target_ts, &self.index.video_keyframes)?;
        let frame = v.frame_for(api, target_ts)?;
        v.to_rgba(api, frame, width, height, out)
    }

    /// Span decode: a frame for EACH key from `keys` (strictly increasing) in
    /// ONE forward pass of the decoder. The semantics are exactly the same as
    /// `read_video_frame` — both go through `frame_for` (item 14, round 14: previously
    /// these were two independent implementations with DIFFERENT semantics, so the
    /// export and preview showed different frames and invariant 7 was broken).
    pub fn read_video_span(
        &mut self,
        keys: &[Tick],
        width: u32,
        height: u32,
        deep: bool,
        emit: &mut dyn FnMut(Tick, RgbaFrame),
    ) -> Result<(), FfError> {
        let out = crate::hdr::OutOf::into_out(deep);
        let api = self.api;
        let v = self.video.as_mut().ok_or(FfError::OutOfRange)?;
        if keys.is_empty() {
            return Ok(());
        }
        debug_assert!(keys.windows(2).all(|w| w[0] < w[1]), "span keys must be increasing");
        let first = v.target_ts(api, keys[0]);
        v.prepare_for(api, first, &self.index.video_keyframes)?;
        for k in keys {
            let target = v.target_ts(api, *k);
            let frame = v.frame_for(api, target)?;
            let rgba = v.to_rgba(api, frame, width, height, out)?;
            emit(*k, rgba);
        }
        Ok(())
    }

    /// A span at SEVERAL sizes in one forward pass (export-throughput D7): `keys` are
    /// (key, width, height), ordered by key; each key's picture is chosen once — by the same
    /// rule as `read_video_span` — and converted to every size asked at it. A source asked at two
    /// decode sizes (the showcase's sharp layer and its blurred backdrop) was decoded twice per
    /// chunk, the second time after a backward seek that recreates the decoder.
    pub fn read_video_span_sizes(
        &mut self,
        keys: &[(Tick, u32, u32, bool)],
        emit: &mut dyn FnMut(Tick, (u32, u32), RgbaFrame),
    ) -> Result<(), FfError> {
        let r = self.span_sizes(keys, emit);
        // the 16-bit pictures of a mapped source are for the span's length
        if let Some(v) = &mut self.video {
            v.rgba.deep = Vec::new();
            v.span_rgba.iter_mut().for_each(|r| r.deep = Vec::new());
        }
        r
    }

    fn span_sizes(
        &mut self,
        keys: &[(Tick, u32, u32, bool)],
        emit: &mut dyn FnMut(Tick, (u32, u32), RgbaFrame),
    ) -> Result<(), FfError> {
        let api = self.api;
        let v = self.video.as_mut().ok_or(FfError::OutOfRange)?;
        if keys.is_empty() {
            return Ok(());
        }
        debug_assert!(keys.windows(2).all(|w| w[0].0 <= w[1].0), "span keys must be ordered");
        let threads = v.rgba_threads;
        if threads > 1 && keys.len() > 1 {
            return v.span_sizes_threaded(api, keys, &self.index.video_keyframes, threads, emit);
        }
        let mut i = 0;
        while i < keys.len() {
            let k = keys[i].0;
            let target = v.target_ts(api, k);
            // every key decides between decoding on and seeking (D8): the keys of two events of
            // one file can stand minutes apart in one span
            v.prepare_for(api, target, &self.index.video_keyframes)?;
            let frame = v.frame_for(api, target)?;
            while i < keys.len() && keys[i].0 == k {
                let (_, w, h, deep) = keys[i];
                let rgba = v.to_rgba(api, frame, w, h, crate::hdr::OutOf::into_out(deep))?;
                emit(k, (w, h), rgba);
                i += 1;
            }
        }
        Ok(())
    }

    /// The video stream's time base: what a copy of its pictures keeps their times in.
    pub fn video_time_base(&self) -> Option<(i32, i32)> {
        self.video.as_ref().map(|v| (v.time_base.num, v.time_base.den))
    }

    /// Where the last audio packet starts, from the stream's start (a camera's copy is compared by it).
    pub fn audio_end(&self) -> Option<Tick> {
        let a = self.audio.as_ref()?;
        let last = *self.index.audio_pts.last()?;
        Some(Tick(unsafe { (self.api.av_rescale_q)(last - a.start_time, a.time_base, tb(1, TICK_HZ as i32)) }))
    }

    /// The next picture of the file in order, from where the decoder stands (a fresh source: the
    /// first), at `w`×`h`, with its own time from the stream's start in the stream's time base; `None`
    /// — the end (persistent-cache, a source copy keeps every picture at its time). Not mixed with the
    /// reads by key: they count what they hold.
    pub fn next_video(&mut self, w: u32, h: u32) -> Result<Option<(i64, RgbaFrame)>, FfError> {
        let api = self.api;
        let v = self.video.as_mut().ok_or(FfError::OutOfRange)?;
        let Some(frame) = v.decode_next_frame(api)? else { return Ok(None) };
        let pts = v.last_pts.unwrap_or(0) - v.start_time;
        let rgba = v.to_rgba(api, frame, w, h, crate::hdr::Out::Sdr);
        let mut f = frame;
        unsafe { (api.av_frame_free)(&mut f) };
        Ok(Some((pts, rgba?)))
    }

    /// Where the video decoder stands, in ticks of the file's own time: the pts of the frame it
    /// last answered with (`None` — nothing decoded since it was opened). An export choosing one of
    /// several decoders of a file asks it (export-throughput D9).
    pub fn video_cursor(&self) -> Option<Tick> {
        let v = self.video.as_ref()?;
        if v.held_pts == i64::MIN {
            return None;
        }
        let rel = v.held_pts - v.start_time;
        Some(Tick(unsafe { (self.api.av_rescale_q)(rel, v.time_base, tb(1, TICK_HZ as i32)) }))
    }

    /// How far this decoder stands behind `start` when it reaches it by decoding on: within the
    /// forward bound, or with no keyframe between (`no_keyframe_ahead`). An export choosing one of
    /// several decoders of a file asks it, by the same rule as a read.
    pub fn video_reach(&self, start: Tick) -> Option<i64> {
        let v = self.video.as_ref()?;
        let at = self.video_cursor()?;
        self.reach(at, v.held_pts, start)
    }

    /// `video_reach` of this decoder once it stands at `at` (decode-waste D2): a caller planning
    /// which decoder reads the next key asks where the one reading the current key will stand.
    pub fn video_reach_from(&self, at: Tick, start: Tick) -> Option<i64> {
        let v = self.video.as_ref()?;
        self.reach(at, v.target_ts(self.api, at), start)
    }

    fn reach(&self, at: Tick, at_ts: i64, start: Tick) -> Option<i64> {
        let v = self.video.as_ref()?;
        if at.0 > start.0 {
            return None;
        }
        let ahead = start.0 - at.0;
        (ahead < VIDEO_FORWARD_DECODE_MAX_TICKS
            || VideoPath::no_keyframe_ahead(at_ts, v.target_ts(self.api, start), &self.index.video_keyframes))
        .then_some(ahead)
    }

    /// Diagnostics of t1762: how many times the audio sought.
    pub fn audio_debug_seeks(&self) -> u64 {
        self.audio.as_ref().map_or(0, |a| a.seeks)
    }

    /// Diagnostics for performance tests (item 14/15): how many times the decoder
    /// was recreated (backward seek) and how many frames were decoded.
    pub fn video_debug_stats(&self) -> (u64, u64) {
        self.video.as_ref().map(|v| (v.backward_reopens, v.frames_decoded)).unwrap_or((0, 0))
    }

    /// Open for decoding on the platform's device (device-decode-sources D2–D4): the processor where none
    /// opens, the file is not proven on it or its surfaces have no room; `video_decode` says which.
    pub fn open_hw(
        api: &'static Api,
        path: &str,
        prebuilt: Option<crate::PrebuiltIndex>,
        file_key: u64,
    ) -> Result<Source, FfError> {
        let mut s = Self::open_with_index(api, path, prebuilt)?;
        s.use_device(path, file_key, file_key)?;
        Ok(s)
    }

    pub fn use_device(&mut self, path: &str, file_key: u64, proof_key: u64) -> Result<(), FfError> {
        let still = self.probe.still;
        if let Some(v) = &mut self.video
            && !still
        {
            self.proof = v.use_hw(self.api, path, file_key, proof_key)?;
        }
        Ok(())
    }

    /// [`crate::Source::rest`].
    pub fn rest(&mut self) {
        if let Some(v) = &mut self.video {
            v.rest(self.api);
        }
    }

    /// [`crate::Source::coding`].
    pub fn coding(&self) -> Option<u64> {
        let v = self.video.as_ref()?;
        let p = unsafe { &*(**(*v.fmt).streams.add(v.stream_index as usize)).codecpar };
        let n = p.extradata_size.max(0) as usize;
        if p.extradata.is_null() || n == 0 {
            return None;
        }
        let head = format!("{} {} {} {}", p.codec_id as u32, p.width, p.height, p.format);
        let extra = unsafe { core::slice::from_raw_parts(p.extradata, n) };
        // FNV-1a
        let fnv = |h: u64, b: &u8| (h ^ *b as u64).wrapping_mul(0x0000_0100_0000_01b3);
        Some(head.as_bytes().iter().chain(extra).fold(0xcbf2_9ce4_8422_2325, fnv).max(1))
    }

    pub fn threads(&self) -> String {
        self.video.as_ref().map_or_else(String::new, |v| v.threads.clone())
    }

    pub fn surface_bytes(&self) -> u64 {
        let hw = self.video.as_ref().and_then(|v| v.hw.as_ref());
        hw.and_then(|h| h.proof).map_or(0, |p| p.pool)
    }

    pub fn take_proof(&mut self) -> Option<(String, crate::Verdict)> {
        self.proof.take()
    }

    pub fn device_pictures(&self) -> (u64, u64) {
        self.video.as_ref().map_or((0, 0), |v| v.from_device)
    }

    /// What decodes this source's pictures.
    pub fn video_decode(&self) -> crate::VideoDecode {
        self.video
            .as_ref()
            .map(|v| v.decode.clone())
            .unwrap_or_else(|| crate::VideoDecode::Software("no video stream".into()))
    }
}

impl Drop for Source {
    fn drop(&mut self) {
        let api = self.api;
        if let Some(a) = &mut self.audio {
            unsafe {
                (api.swr_free)(&mut a.swr);
                (api.avcodec_free_context)(&mut a.dec);
                (api.avformat_close_input)(&mut a.fmt);
            }
        }
        if let Some(v) = &mut self.video {
            v.free(api);
        }
    }
}

// ---------------------------------------------------------------------------
// Audio
// ---------------------------------------------------------------------------

impl AudioPath {
    fn open(api: &Api, path: &CString, stream_index: c_int) -> Result<AudioPath, FfError> {
        let mut fmt: *mut ffi::AVFormatContext = core::ptr::null_mut();
        let r = unsafe {
            (api.avformat_open_input)(&mut fmt, path.as_ptr(), core::ptr::null(), core::ptr::null_mut())
        };
        if r < 0 {
            return Err(averr(api, "audio: open", r));
        }
        crate::iostats::OPENS.fetch_add(1, core::sync::atomic::Ordering::Relaxed);
        unsafe { (api.avformat_find_stream_info)(fmt, core::ptr::null_mut()) };
        let stream_index =
            resolve_stream_index(api, fmt, stream_index, ffi::AVMEDIA_TYPE_AUDIO, "audio")?;
        let st = unsafe { &**(*fmt).streams.add(stream_index as usize) };
        let time_base = st.time_base;
        let start_time = if st.start_time == AV_NOPTS_VALUE { 0 } else { st.start_time };
        let (dec, swr) = Self::open_decoder(api, fmt, stream_index)?;
        Ok(AudioPath {
            fmt,
            dec,
            swr,
            stream_index,
            time_base,
            start_time,
            fifo: VecDeque::new(),
            fifo_start: None,
            eof: false,
            seeks: 0,
        })
    }

    fn open_decoder(
        api: &Api,
        fmt: *mut ffi::AVFormatContext,
        stream_index: c_int,
    ) -> Result<(*mut ffi::AVCodecContext, *mut ffi::SwrContext), FfError> {
        let st = unsafe { &**(*fmt).streams.add(stream_index as usize) };
        let par = unsafe { &*st.codecpar };
        let codec = unsafe { (api.avcodec_find_decoder)(par.codec_id) };
        if codec.is_null() {
            return Err(FfError::Av("no audio decoder".into()));
        }
        crate::iostats::OPENS.fetch_add(1, core::sync::atomic::Ordering::Relaxed);
        let dec = unsafe { (api.avcodec_alloc_context3)(codec) };
        let r = unsafe { (api.avcodec_parameters_to_context)(dec, st.codecpar) };
        if r < 0 {
            return Err(averr(api, "audio codecpar", r));
        }
        unsafe { (*dec).pkt_timebase = st.time_base };
        let r = unsafe { (api.avcodec_open2)(dec, codec, core::ptr::null_mut()) };
        if r < 0 {
            return Err(averr(api, "audio decoder", r));
        }
        // swr → 48k stereo f32 (invariant 1: only this format goes out)
        let mut out_layout: ffi::AVChannelLayout = unsafe { core::mem::zeroed() };
        unsafe { (api.av_channel_layout_default)(&mut out_layout, AUDIO_CHANNELS as c_int) };
        let mut swr: *mut ffi::SwrContext = core::ptr::null_mut();
        let r = unsafe {
            (api.swr_alloc_set_opts2)(
                &mut swr,
                &out_layout,
                ffi::AV_SAMPLE_FMT_FLT,
                AUDIO_SAMPLE_RATE as c_int,
                &(*dec).ch_layout,
                (*dec).sample_fmt,
                (*dec).sample_rate,
                0,
                core::ptr::null_mut(),
            )
        };
        unsafe { (api.av_channel_layout_uninit)(&mut out_layout) };
        if r < 0 {
            return Err(averr(api, "swr", r));
        }
        let r = unsafe { (api.swr_init)(swr) };
        if r < 0 {
            return Err(averr(api, "swr init", r));
        }
        Ok((dec, swr))
    }

    fn reopen_decoder(&mut self, api: &Api) -> Result<(), FfError> {
        unsafe {
            (api.swr_free)(&mut self.swr);
            (api.avcodec_free_context)(&mut self.dec);
        }
        let (dec, swr) = Self::open_decoder(api, self.fmt, self.stream_index)?;
        self.dec = dec;
        self.swr = swr;
        self.fifo.clear();
        self.fifo_start = None;
        self.eof = false;
        Ok(())
    }

    fn push_frame(&mut self, api: &Api, frame: *mut ffi::AVFrame) -> Result<(), FfError> {
        if self.fifo_start.is_none() && !frame.is_null() {
            let f = unsafe { &*frame };
            let pts = if f.best_effort_timestamp != AV_NOPTS_VALUE {
                f.best_effort_timestamp
            } else if f.pts != AV_NOPTS_VALUE {
                f.pts
            } else {
                0
            };
            let rel = pts - self.start_time;
            let out_sample = unsafe {
                (api.av_rescale_q)(rel, self.time_base, tb(1, AUDIO_SAMPLE_RATE as i32))
            };
            self.fifo_start = Some(out_sample);
        }
        let in_samples = if frame.is_null() { 0 } else { unsafe { (*frame).nb_samples } };
        let out_cap = unsafe { (api.swr_get_out_samples)(self.swr, in_samples) }.max(0) as usize;
        if out_cap == 0 {
            return Ok(());
        }
        let mut buf = vec![0f32; out_cap * AUDIO_CHANNELS];
        let mut out_ptr = buf.as_mut_ptr() as *mut u8;
        let (in_ptr, in_n) = if frame.is_null() {
            (core::ptr::null_mut(), 0)
        } else {
            (unsafe { (*frame).extended_data as *mut *const u8 }, in_samples)
        };
        let produced =
            unsafe { (api.swr_convert)(self.swr, &mut out_ptr, out_cap as c_int, in_ptr, in_n) };
        if produced < 0 {
            return Err(averr(api, "swr convert", produced));
        }
        self.fifo.extend(&buf[..produced as usize * AUDIO_CHANNELS]);
        Ok(())
    }

    fn decode_until(&mut self, api: &Api, target_end: i64) -> Result<(), FfError> {
        let pkt = unsafe { (api.av_packet_alloc)() };
        let mut frame = unsafe { (api.av_frame_alloc)() };
        let res = (|| -> Result<(), FfError> {
            loop {
                if let Some(fs) = self.fifo_start
                    && fs + (self.fifo.len() / AUDIO_CHANNELS) as i64 >= target_end
                {
                    return Ok(());
                }
                if self.eof {
                    return Ok(());
                }
// a job of a pausable lane (a thumbnail, an index, an analysis) stops between packets while the play needs the
                // machine (background-during-play 2.3); on a playback thread it costs a thread-local read
                kt_time::sched::checkpoint_here();
                let r = unsafe { (api.av_read_frame)(self.fmt, pkt) };
                if r < 0 {
                    unsafe { (api.avcodec_send_packet)(self.dec, core::ptr::null()) };
                    self.eof = true;
                } else {
                    crate::iostats::PACKET_READS.fetch_add(1, core::sync::atomic::Ordering::Relaxed);
                    let si = unsafe { (*pkt).stream_index };
                    if si != self.stream_index {
                        unsafe { (api.av_packet_unref)(pkt) };
                        continue;
                    }
                    let r = unsafe { (api.avcodec_send_packet)(self.dec, pkt) };
                    unsafe { (api.av_packet_unref)(pkt) };
                    if r < 0 && r != AVERROR_EAGAIN {
                        return Err(averr(api, "audio send", r));
                    }
                }
                loop {
                    let r = unsafe { (api.avcodec_receive_frame)(self.dec, frame) };
                    if r == AVERROR_EAGAIN {
                        break;
                    }
                    if r == AVERROR_EOF_ {
                        self.push_frame(api, core::ptr::null_mut())?; // swr drain
                        break;
                    }
                    if r < 0 {
                        return Err(averr(api, "audio receive", r));
                    }
                    self.push_frame(api, frame)?;
                    unsafe { (api.av_frame_unref)(frame) };
                }
            }
        })();
        unsafe {
            (api.av_frame_free)(&mut frame);
            (api.av_packet_free)(&mut (pkt as *mut _));
        }
        res
    }
}

// ---------------------------------------------------------------------------
// Video
// ---------------------------------------------------------------------------

impl VideoPath {
    fn open(
        api: &Api,
        path: &CString,
        stream_index: c_int,
        still: bool,
    ) -> Result<VideoPath, FfError> {
        let mut fmt: *mut ffi::AVFormatContext = core::ptr::null_mut();
        let r = unsafe {
            (api.avformat_open_input)(&mut fmt, path.as_ptr(), core::ptr::null(), core::ptr::null_mut())
        };
        if r < 0 {
            return Err(averr(api, "video: open", r));
        }
        crate::iostats::OPENS.fetch_add(1, core::sync::atomic::Ordering::Relaxed);
        unsafe { (api.avformat_find_stream_info)(fmt, core::ptr::null_mut()) };
        let stream_index =
            resolve_stream_index(api, fmt, stream_index, ffi::AVMEDIA_TYPE_VIDEO, "video")?;
        let st = unsafe { &**(*fmt).streams.add(stream_index as usize) };
        let time_base = st.time_base;
        let start_time = if st.start_time == AV_NOPTS_VALUE { 0 } else { st.start_time };
        let codec_id = unsafe { (*st.codecpar).codec_id };
        let stream_colour = stream_colour_tags(unsafe { &*st.codecpar });
        let threads = crate::decode_threads();
        let dec = Self::open_decoder(api, fmt, stream_index, codec_id, &threads, None)?;
        Ok(VideoPath {
            fmt,
            dec,
            threads,
            stream_index,
            time_base,
            start_time,
            codec_id,
            last_pts: None,
            sought: None,
            claim: false,
            held: core::ptr::null_mut(),
            held_pts: i64::MIN,
            pending: core::ptr::null_mut(),
            pending_pts: i64::MIN,
            still,
            rgba: Rgba::new(stream_colour, colour::PEAK_DEFAULT),
            span_rgba: Vec::new(),
            rgba_threads: crate::rgba_threads(),
            eof: false,
            backward_reopens: 0,
            frames_decoded: 0,
            hw: None,
            decode: crate::VideoDecode::Software(String::new()),
            no_room: None,
            file_key: 0,
            from_device: (0, 0),
        })
    }

    /// The peak of a PQ stream, from its first picture, else its container's word (hdr-sources-to-sdr D2). A decoder
    /// of its own on one thread, flushed after one key packet (frame threads would want as many packets as they
    /// are): the reading one starts where it always did.
    fn first_peak(api: &Api, path: &CString, stream_index: c_int) -> Option<(u32, PeakFrom)> {
        let mut fmt: *mut ffi::AVFormatContext = core::ptr::null_mut();
        let opened = unsafe { (api.avformat_open_input)(&mut fmt, path.as_ptr(), core::ptr::null(), core::ptr::null_mut()) };
        if opened < 0 {
            return None;
        }
        unsafe { (api.avformat_find_stream_info)(fmt, core::ptr::null_mut()) };
        let mut said = None;
        let mut read = false;
        if let Ok(stream) = resolve_stream_index(api, fmt, stream_index, ffi::AVMEDIA_TYPE_VIDEO, "video") {
            said = first_picture(api, fmt, stream).and_then(|mut f| {
                read = true;
                let p = stated_peak(api, f);
                unsafe { (api.av_frame_free)(&mut f) };
                p
            });
            said = said.or_else(|| stream_peak(unsafe { &**(*fmt).streams.add(stream as usize) }));
        }
        unsafe { (api.avformat_close_input)(&mut fmt) };
        said.or(read.then_some((colour::PEAK_DEFAULT, PeakFrom::Default)))
    }

    fn free(&mut self, api: &Api) {
        unsafe {
            self.rgba.free(api);
            for r in &mut self.span_rgba {
                r.free(api);
            }
            (api.avcodec_free_context)(&mut self.dec);
            (api.avformat_close_input)(&mut self.fmt);
        }
    }

    fn open_decoder(
        api: &Api,
        fmt: *mut ffi::AVFormatContext,
        stream_index: c_int,
        codec_id: ffi::AVCodecID,
        threads: &str,
        hw: Option<&HwDecode>,
    ) -> Result<*mut ffi::AVCodecContext, FfError> {
        let st = unsafe { &**(*fmt).streams.add(stream_index as usize) };
        let mut codec = unsafe { (api.avcodec_find_decoder)(codec_id) };
        // the first AV1 decoder by id is a library's, which no device decodes through
        if hw.is_some()
            && codec_id == ffi::AV_CODEC_ID_AV1
            && let Some(Some(n)) = NAMES.get()
        {
            let own = unsafe { (n.avcodec_find_decoder_by_name)(c"av1".as_ptr()) };
            codec = if own.is_null() { codec } else { own };
        }
        if codec.is_null() {
            return Err(FfError::Av("no video decoder".into()));
        }
        crate::iostats::OPENS.fetch_add(1, core::sync::atomic::Ordering::Relaxed);
        let dec = unsafe { (api.avcodec_alloc_context3)(codec) };
        let r = unsafe { (api.avcodec_parameters_to_context)(dec, st.codecpar) };
        if r < 0 {
            return Err(averr(api, "video codecpar", r));
        }
        unsafe { (*dec).pkt_timebase = st.time_base };
        // the device (D1): the decoder holds its own reference, freed with the context; one thread,
        // as the device decodes the picture and frame threads would only hold more surfaces
        let threads = if let Some(h) = hw {
            let hwapi = hw_api().map_err(FfError::Av)?;
            unsafe {
                (*dec).hw_device_ctx = (hwapi.av_buffer_ref)(h.device);
                (*dec).opaque = h.pix as isize as *mut c_void;
                (*dec).get_format = Some(pick_hw_format);
            }
            "1"
        } else {
            threads
        };
        // threads=auto for ALL codecs: the libavcodec default is ONE thread,
        // and 4K was decoded on a single thread (item 14: “VLC is easy, we take a minute”).
        // The old MT ban for VP9/AV1 concerned the SHARED decoder with shared
        // seek (avcpp); ours always recreates the decoder on backward seek,
        // and the bit-exactness of MT decoding is guaranteed by the codec spec
        // (checked by t10_vp9 and t10_h264_backward_seek_is_deterministic).
        let mut opts: *mut ffi::AVDictionary = core::ptr::null_mut();
        let k = CString::new("threads").unwrap();
        let v = CString::new(threads).unwrap();
        unsafe { (api.av_dict_set)(&mut opts, k.as_ptr(), v.as_ptr(), 0) };
        let r = unsafe { (api.avcodec_open2)(dec, codec, &mut opts) };
        unsafe { (api.av_dict_free)(&mut opts) };
        if r < 0 {
            return Err(averr(api, "video decoder", r));
        }
        Ok(dec)
    }

    /// Decode on this platform's device from now on, where it may (device-decode-sources D2, D4): the decoder is
    /// opened again with it; otherwise the processor goes on, and `decode` says why. The verdict made now
    /// of the file, `None` — one stood already or none was asked.
    fn use_hw(&mut self, api: &Api, path: &str, file_key: u64, proof_key: u64) -> Result<Option<(String, crate::Verdict)>, FfError> {
        self.file_key = file_key;
        self.claim = crate::opening_settings().claim;
        let (flavour, stream) = (self.flavour(), self.stream_index);
        let mut no = |why: String| self.decode = crate::VideoDecode::Software(why);
        if !crate::opening_settings().device {
            no(match crate::decode_device_env() {
                Some(false) => "off in the environment".into(),
                _ => "off in Settings".into(),
            });
            return Ok(None);
        }
        // what no device decodes asks for no device
        if let Err(why) = crate::layout::eligible(device_codec(self.codec_id), Some(crate::layout::Layout::Yuv420p), false) {
            no(why);
            return Ok(None);
        }
        let mut h = match open_decode_device(api) {
            Ok(h) => h,
            Err(why) => {
                no(why);
                return Ok(None);
            }
        };
        let (verdict, made) = match crate::proof_of(file_key, &h.name).or_else(|| crate::proof_of(proof_key, &h.name)) {
            Some(v) => (v, None),
            None => {
                // a driver that faults in the decode meets a throwaway process first
                let tried = match crate::decode_flavour(&format!("{} {flavour}", h.name), h.node.as_deref(), path, stream) {
                    Ok(t) => t,
                    Err(why) => {
                        no(format!("{}: {why}", h.name));
                        return Ok(None);
                    }
                };
                let v = prove(api, path, stream, self.codec_id, &h);
                drop(tried);
                (v.clone(), Some((h.name.clone(), v)))
            }
        };
        match verdict {
            Ok(p) => {
                h.proof = Some(p);
                self.take_device(api, h);
            }
            Err(why) => no(format!("{}: {why}", h.name)),
        }
        Ok(made)
    }

    /// Open the decoder on a device the file is proven on, if its surfaces find room. What fails here leaves the
    /// processor's decoder, which is open, as it is.
    fn take_device(&mut self, api: &Api, mut h: HwDecode) {
        match crate::Surfaces::reserve(h.proof.map_or(0, |p| p.pool), self.claim) {
            Ok(s) => h.surfaces = Some(s),
            Err(why) => {
                self.decode = crate::VideoDecode::Software(why);
                self.no_room = Some(h);
                return;
            }
        }
        match Self::open_decoder(api, self.fmt, self.stream_index, self.codec_id, &self.threads, Some(&h)) {
            Ok(dec) => {
                unsafe { (api.avcodec_free_context)(&mut self.dec) };
                self.dec = dec;
                self.decode = crate::VideoDecode::Hardware(h.name.clone());
                self.hw = Some(h);
            }
            Err(e) => {
                self.hw = Some(h);
                self.leave_device(e.to_string());
            }
        }
    }

    /// The device is done with this file, in words, for every decoder of the process; its decoder is the caller's to
    /// replace.
    fn leave_device(&mut self, why: String) -> Option<HwDecode> {
        let h = self.hw.take()?;
        self.decode = crate::VideoDecode::Software(format!("{}: {why}", h.name));
        crate::remember_proof(self.file_key, &h.name, Err(why));
        Some(h)
    }

    /// Give the device's surfaces back (device-decode-sources D4): another decoder found no room and this one has
    /// not read for a while. The next read seeks and asks for them again.
    fn rest(&mut self, api: &Api) {
        if self.hw.is_none() {
            return;
        }
        let Ok(dec) = Self::open_decoder(api, self.fmt, self.stream_index, self.codec_id, &self.threads, None) else { return };
        unsafe { (api.avcodec_free_context)(&mut self.dec) };
        self.dec = dec;
        let Some(mut h) = self.hw.take() else { return };
        h.surfaces = None;
        self.no_room = Some(h);
        self.decode = crate::VideoDecode::Software("its surfaces were given back".into());
        self.last_pts = None;
        self.drop_cached_frames(api);
    }

    /// What a driver may take in its own way: the codec, its profile, its samples, its scan.
    fn flavour(&self) -> String {
        let p = unsafe { &*(**(*self.fmt).streams.add(self.stream_index as usize)).codecpar };
        format!("codec {} profile {} format {} field {}", self.codec_id as u32, p.profile, p.format, p.field_order as i64)
    }

    /// The device's picture as the processor's decoder would have made it (D1). `Err` — the device is done
    /// with this file, in words.
    fn download(&mut self, api: &Api, frame: *mut ffi::AVFrame) -> Result<*mut ffi::AVFrame, String> {
        let Some(h) = &self.hw else { return Ok(frame) };
        let since = std::time::Instant::now();
        let laid = from_device(api, h, frame);
        let mut f = frame;
        unsafe { (api.av_frame_free)(&mut f) };
        let laid = laid?;
        let ns = since.elapsed().as_nanos() as u64;
        self.from_device.0 += 1;
        self.from_device.1 += ns;
        // told with the picture, to whoever converts it
        unsafe { (*laid).opaque = (ns as usize + 1) as *mut c_void };
        Ok(laid)
    }

    /// The device is done with this file (D6): the decoder goes on on the processor from the picture after
    /// the last one it gave, and no decoder of the process takes the device for the file again.
    fn to_processor(&mut self, api: &Api, why: String) -> Result<(), FfError> {
        if self.hw.is_none() {
            return Ok(());
        }
        // the device goes once its decoder is gone
        let h = self.leave_device(why);
        let to = self.last_pts.or(self.sought).unwrap_or(self.start_time);
        let r = unsafe { (api.av_seek_frame)(self.fmt, self.stream_index, to, AVSEEK_FLAG_BACKWARD) };
        if r < 0 {
            return Err(averr(api, "video seek", r));
        }
        let dec = Self::open_decoder(api, self.fmt, self.stream_index, self.codec_id, &self.threads, None)?;
        unsafe { (api.avcodec_free_context)(&mut self.dec) };
        self.dec = dec;
        drop(h);
        self.eof = false;
        self.backward_reopens += 1;
        crate::iostats::VIDEO_REOPENS.fetch_add(1, core::sync::atomic::Ordering::Relaxed);
        Ok(())
    }

    /// Backward seek: container seek + FULL recreation of the decoder
    /// (safe for MT H.264).
    fn seek_and_reopen(&mut self, api: &Api, target_ts: i64) -> Result<(), FfError> {
        let r = unsafe {
            (api.av_seek_frame)(
                self.fmt,
                self.stream_index,
                target_ts,
                AVSEEK_FLAG_BACKWARD,
            )
        };
        if r < 0 {
            return Err(averr(api, "video seek", r));
        }
        self.sought = Some(target_ts);
        let on = self.hw.as_ref().map(|h| Self::open_decoder(api, self.fmt, self.stream_index, self.codec_id, &self.threads, Some(h)));
        let dec = match on {
            Some(Ok(dec)) => dec,
            Some(Err(e)) => {
                self.leave_device(e.to_string());
                Self::open_decoder(api, self.fmt, self.stream_index, self.codec_id, &self.threads, None)?
            }
            None => Self::open_decoder(api, self.fmt, self.stream_index, self.codec_id, &self.threads, None)?,
        };
        unsafe { (api.avcodec_free_context)(&mut self.dec) };
        self.dec = dec;
        // a device whose surfaces found no room is asked again (device-decode-sources D4)
        if let Some(h) = self.no_room.take() {
            self.take_device(api, h);
        }
        self.last_pts = None;
        self.drop_cached_frames(api);
        self.eof = false;
        self.backward_reopens += 1;
        crate::iostats::VIDEO_REOPENS.fetch_add(1, core::sync::atomic::Ordering::Relaxed);
        Ok(())
    }

    fn drop_cached_frames(&mut self, api: &Api) {
        if !self.held.is_null() {
            unsafe { (api.av_frame_free)(&mut self.held) };
        }
        if !self.pending.is_null() {
            unsafe { (api.av_frame_free)(&mut self.pending) };
        }
        self.held_pts = i64::MIN;
        self.pending_pts = i64::MIN;
    }

    /// Next decoded frame (ownership belongs to the caller:
    /// av_frame_free). None = end of stream. Updates last_pts.
    fn decode_next_frame(&mut self, api: &Api) -> Result<Option<*mut ffi::AVFrame>, FfError> {
        let mark = std::time::Instant::now();
        let r = self.decode_next_of_either(api);
        crate::iostats::VDEC_NS.fetch_add(mark.elapsed().as_nanos() as u64, core::sync::atomic::Ordering::Relaxed);
        if matches!(r, Ok(Some(_))) {
            crate::iostats::VDEC_FRAMES.fetch_add(1, core::sync::atomic::Ordering::Relaxed);
        }
        r
    }

    /// The next picture, from the device while it lasts: what it fails at, the processor gives, from the
    /// picture after the last one given (D6).
    fn decode_next_of_either(&mut self, api: &Api) -> Result<Option<*mut ffi::AVFrame>, FfError> {
        let given = self.last_pts;
        let why = match self.decode_next_frame_inner(api) {
            Ok(Some(f)) => match self.download(api, f) {
                Ok(f) => return Ok(Some(f)),
                Err(why) => why,
            },
            Err(e) if self.hw.is_some() => e.to_string(),
            r => return r,
        };
        self.last_pts = given;
        self.to_processor(api, why)?;
        loop {
            match self.decode_next_frame_inner(api)? {
                Some(mut f) if given.is_some_and(|g| self.last_pts.is_some_and(|p| p <= g)) => unsafe {
                    (api.av_frame_free)(&mut f)
                },
                r => return Ok(r),
            }
        }
    }

    fn decode_next_frame_inner(&mut self, api: &Api) -> Result<Option<*mut ffi::AVFrame>, FfError> {
        let pkt = unsafe { (api.av_packet_alloc)() };
        let frame = unsafe { (api.av_frame_alloc)() };
        let res = (|| -> Result<Option<*mut ffi::AVFrame>, FfError> {
            loop {
                // first try to take a ready frame
                let r = unsafe { (api.avcodec_receive_frame)(self.dec, frame) };
                if r >= 0 {
                    let f = unsafe { &*frame };
                    let pts = if f.best_effort_timestamp != AV_NOPTS_VALUE {
                        f.best_effort_timestamp
                    } else {
                        f.pts
                    };
                    self.last_pts = Some(pts);
                    self.frames_decoded += 1;
                    return Ok(Some(frame));
                }
                if r == AVERROR_EOF_ {
                    self.eof = true;
                    return Ok(None);
                }
                if r != AVERROR_EAGAIN {
                    return Err(averr(api, "video receive", r));
                }
                if self.eof {
                    return Ok(None);
                }
                // the decoder is starved — feed it packets
// a job of a pausable lane (a thumbnail, an index, an analysis) stops between packets while the play needs the
                // machine (background-during-play 2.3); on a playback thread it costs a thread-local read
                kt_time::sched::checkpoint_here();
                let r = unsafe { (api.av_read_frame)(self.fmt, pkt) };
                if r < 0 {
                    unsafe { (api.avcodec_send_packet)(self.dec, core::ptr::null()) };
                    self.eof = true;
                    continue;
                }
                crate::iostats::PACKET_READS.fetch_add(1, core::sync::atomic::Ordering::Relaxed);
                let (si, flags) = unsafe { ((*pkt).stream_index, (*pkt).flags) };
                if si != self.stream_index || flags & PKT_FLAG_CORRUPT != 0 {
                    unsafe { (api.av_packet_unref)(pkt) };
                    continue;
                }
                let r = unsafe { (api.avcodec_send_packet)(self.dec, pkt) };
                unsafe { (api.av_packet_unref)(pkt) };
                if r < 0 && r != AVERROR_EAGAIN {
                    return Err(averr(api, "video send", r));
                }
            }
        })();
        unsafe { (api.av_packet_free)(&mut (pkt as *mut _)) };
        if !matches!(res, Ok(Some(_))) {
            let mut f = frame;
            unsafe { (api.av_frame_free)(&mut f) };
        }
        res
    }

    /// Answer frame for the target: **the greatest pts <= target_ts** — ALWAYS, not
    /// “whatever luck the decoder state brings” (item 14, round 14).
    ///
    /// Previously this worked by two different rules: after a seek a `best` accumulated
    /// and became a floor, while on the forward path the previous frame had already been
    /// handed out and freed, so the branch “best is empty → return what was decoded” fired
    /// — that is, a frame to the RIGHT of the target. When the project fps ≠ the source
    /// fps the rules alternated, and the frames in the export went
    /// `f0, f1, f0, f2, f1, f3…` — the user saw “backward jumps”.
    ///
    /// Now the stream holds two frames: `held` (the answer, floor) and `pending`
    /// (the first decoded frame AFTER the target — it has already cost a decode). Ownership
    /// stays with the stream: the caller only converts the frame to RGBA.
    /// A borrowed pointer is returned; it must not be freed.
    /// Project tick → source ts. Rounding DOWN: `av_rescale_q`
    /// rounds to the nearest, and the target could jump over the boundary of the frame of the
    /// source (the second source of judder, item 14, round 14).
    fn target_ts(&self, api: &Api, pts: Tick) -> i64 {
        let _ = api;
        // floor by hand: ts = pts/TICK_HZ seconds / (num/den) units
        let num = self.time_base.num as i128;
        let den = self.time_base.den as i128;
        let ts = if num > 0 {
            ((pts.0 as i128) * den).div_euclid(TICK_HZ as i128 * num) as i64
        } else {
            unsafe { (api.av_rescale_q)(pts.0, tb(1, TICK_HZ as i32), self.time_base) }
        };
        ts + self.start_time
    }

    /// Decoding on from `last` meets no keyframe up to `target_ts`, so a seek would land behind
    /// the cursor (render-speed-no-card D1). Past the last keyframe of a file this holds for every
    /// target, and the end of a file is met once: a file cut short, whose header promises more
    /// than it holds, was sought and reopened for every frame past its end, a GOP each time.
    fn no_keyframe_ahead(last: i64, target_ts: i64, keys: &[i64]) -> bool {
        !keys.is_empty() && keys.get(keys.partition_point(|&k| k <= last)).is_none_or(|&k| k > target_ts)
    }

    /// Is a seek needed before the target request: backward or too far forward. `keys`: the
    /// file's keyframes as the packet scan found them, the ones it really holds.
    fn prepare_for(&mut self, api: &Api, target_ts: i64, keys: &[i64]) -> Result<(), FfError> {
        // the image has one frame: no seek, no reopening (R.67)
        if self.still {
            return Ok(());
        }
        // the answer is already held — no seek or decode required. Only while the target is
        // BEFORE the deferred frame: past it, the answer is ahead and the jump decides between
        // decoding forward and seeking (export-throughput D8). Without the bound a jump of two
        // minutes forward decoded every picture in between — 3,733 4K pictures for one event
        // of the showcase, and the same in the preview after a click far ahead.
        if !self.held.is_null() && self.held_pts <= target_ts && !self.pending.is_null() && target_ts < self.pending_pts
        {
            return Ok(());
        }
        let forward_ok = match self.last_pts {
            Some(last) if target_ts >= last => {
                let ahead = unsafe {
                    (api.av_rescale_q)(target_ts - last, self.time_base, tb(1, TICK_HZ as i32))
                };
                ahead < VIDEO_FORWARD_DECODE_MAX_TICKS || Self::no_keyframe_ahead(last, target_ts, keys)
            }
            _ => self.held_pts != i64::MIN && target_ts >= self.held_pts,
        };
        if !forward_ok {
            // an MP4 index names samples past the end of a cut file: a seek there finds no packet
            let to = keys.last().map_or(target_ts, |&k| target_ts.min(k));
            self.seek_and_reopen(api, to)?;
        }
        Ok(())
    }

    fn frame_for(&mut self, api: &Api, target_ts: i64) -> Result<*mut ffi::AVFrame, FfError> {
        // the deferred frame has matured into the answer
        if !self.pending.is_null() && self.pending_pts <= target_ts {
            if !self.held.is_null() {
                unsafe { (api.av_frame_free)(&mut self.held) };
            }
            self.held = self.pending;
            self.held_pts = self.pending_pts;
            self.pending = core::ptr::null_mut();
            self.pending_pts = i64::MIN;
        }
        // the answer is already there: the target is between held and pending — return held
        if !self.held.is_null() && self.held_pts <= target_ts && !self.pending.is_null() {
            return Ok(self.held);
        }
        loop {
            match self.decode_next_frame(api) {
                Ok(Some(frame)) => {
                    let f = unsafe { &*frame };
                    let pts = if f.best_effort_timestamp != AV_NOPTS_VALUE {
                        f.best_effort_timestamp
                    } else {
                        f.pts
                    };
                    if pts <= target_ts {
                        if !self.held.is_null() {
                            unsafe { (api.av_frame_free)(&mut self.held) };
                        }
                        self.held = frame;
                        self.held_pts = pts;
                        continue;
                    }
                    // the first frame AFTER the target closes the request
                    if !self.pending.is_null() {
                        unsafe { (api.av_frame_free)(&mut self.pending) };
                    }
                    self.pending = frame;
                    self.pending_pts = pts;
                    if self.held.is_null() {
                        // there are no frames before the target at all (a request before the first
                        // frame of the file) — honestly return the first existing one
                        self.held = self.pending;
                        self.held_pts = self.pending_pts;
                        self.pending = core::ptr::null_mut();
                        self.pending_pts = i64::MIN;
                    }
                    return Ok(self.held);
                }
                Ok(None) => {
                    return if self.held.is_null() {
                        Err(FfError::OutOfRange)
                    } else {
                        Ok(self.held)
                    };
                }
                Err(e) => return Err(e),
            }
        }
    }

    fn to_rgba(
        &mut self,
        api: &Api,
        frame: *mut ffi::AVFrame,
        width: u32,
        height: u32,
        out: crate::hdr::Out,
    ) -> Result<RgbaFrame, FfError> {
        self.rgba.convert(api, frame, width, height, self.start_time, self.time_base, out)
    }

    /// `read_video_span_sizes` with the conversions on `threads` threads (render-speed-no-card
    /// D2). A picture is chosen by the same steps, on this thread; a converter takes a reference
    /// to it, and `emit` gets the frames here, in the order of `keys`. The bounded queue keeps the
    /// pictures in flight to a few. Not by swscale's own slices: the block overrun of
    /// `sws_to_rgba` lands on the next row, which another slice's thread writes.
    fn span_sizes_threaded(
        &mut self,
        api: &'static Api,
        keys: &[(Tick, u32, u32, bool)],
        index: &[i64],
        threads: usize,
        emit: &mut dyn FnMut(Tick, (u32, u32), RgbaFrame),
    ) -> Result<(), FfError> {
        struct Job {
            seq: usize,
            frame: FrameRef,
            size: (u32, u32, bool),
        }
        while self.span_rgba.len() < threads {
            self.span_rgba.push(Rgba::new(self.rgba.stream_colour, self.rgba.peak));
        }
        let mut converters = std::mem::take(&mut self.span_rgba);
        let (start_time, time_base) = (self.start_time, self.time_base);
        let (job_tx, job_rx) = std::sync::mpsc::sync_channel::<Job>(threads);
        let job_rx = std::sync::Mutex::new(job_rx);
        let result = std::thread::scope(|scope| {
            let (done_tx, done_rx) = std::sync::mpsc::channel();
            for rgba in converters.iter_mut() {
                let (job_rx, done_tx) = (&job_rx, done_tx.clone());
                scope.spawn(move || {
                    loop {
                        let next = job_rx.lock().unwrap().recv();
                        let Ok(Job { seq, frame, size }) = next else { break };
                        let mut f = frame.0;
                        let r = rgba.convert(api, f, size.0, size.1, start_time, time_base, crate::hdr::OutOf::into_out(size.2));
                        unsafe { (api.av_frame_free)(&mut f) };
                        if done_tx.send((seq, r)).is_err() {
                            break;
                        }
                    }
                });
            }
            drop(done_tx);
            let mut parked = std::collections::BTreeMap::new();
            let mut next = 0usize;
            let mut failed = Ok(());
            let mut land = |parked: &mut std::collections::BTreeMap<usize, Result<RgbaFrame, FfError>>,
                            next: &mut usize,
                            failed: &mut Result<(), FfError>| {
                while failed.is_ok() {
                    let Some(r) = parked.remove(next) else { break };
                    match r {
                        Ok(rgba) => {
                            let (k, ..) = keys[*next];
                            emit(k, (keys[*next].1, keys[*next].2), rgba);
                        }
                        Err(e) => *failed = Err(e),
                    }
                    *next += 1;
                }
            };
            let mut i = 0;
            while i < keys.len() && failed.is_ok() {
                let k = keys[i].0;
                let target = self.target_ts(api, k);
                let frame = match self.prepare_for(api, target, index).and_then(|_| self.frame_for(api, target)) {
                    Ok(f) => f,
                    Err(e) => {
                        // what was converted before the failure still arrives
                        failed = Err(e);
                        break;
                    }
                };
                while i < keys.len() && keys[i].0 == k {
                    let (_, w, h, deep) = keys[i];
                    let frame = FrameRef(unsafe { (api.av_frame_clone)(frame) });
                    if job_tx.send(Job { seq: i, frame, size: (w, h, deep) }).is_err() {
                        break;
                    }
                    i += 1;
                    parked.extend(done_rx.try_iter());
                    land(&mut parked, &mut next, &mut failed);
                }
            }
            let asked = i;
            drop(job_tx);
            let late = std::mem::replace(&mut failed, Ok(()));
            for (seq, r) in done_rx.iter() {
                parked.insert(seq, r);
            }
            land(&mut parked, &mut next, &mut failed);
            debug_assert!(failed.is_err() || next == asked, "every conversion asked has landed");
            failed.and(late)
        });
        self.span_rgba = converters;
        result
    }
}

impl Rgba {
    fn new(stream_colour: ColourTags, peak: u32) -> Rgba {
        Rgba {
            sws: core::ptr::null_mut(),
            sws_key: (0, 0, 0, 0, 0, 0, 0, 0),
            stream_colour,
            peak,
            deep: Vec::new(),
            map: None,
            sws_spare: Vec::new(),
        }
    }

    fn free(&mut self, api: &Api) {
        unsafe {
            if !self.sws.is_null() {
                (api.sws_freeContext)(self.sws);
            }
            for (_, c) in self.sws_spare.drain(..) {
                (api.sws_freeContext)(c);
            }
        }
    }

    fn convert(
        &mut self,
        api: &Api,
        frame: *mut ffi::AVFrame,
        width: u32,
        height: u32,
        start_time: i64,
        time_base: ffi::AVRational,
        out: crate::hdr::Out,
    ) -> Result<RgbaFrame, FfError> {
        let f = unsafe { &*frame };
        let (dst_w, dst_h) = (
            (width.max(2) as c_int) & !1,
            (height.max(2) as c_int) & !1,
        );
        // the source's matrix and range (source-colour-matrix): part of the context's key, so a
        // file whose pictures change their tags never converts with another picture's
        let tags = picture_tags(f, self.stream_colour);
        let kind = kind_of(api, f.format);
        let path = tags.path(kind, self.peak);
        // a mapped picture is only scaled here, to 16 bits: its matrix is the map's (hdr-sources-to-sdr D3).
        // A DEEP request scales EVERY picture to 16 bits, an SDR one too: its form is linear light (D10)
        let (colour, target) = match (path, kind, out) {
            (colour::Path::Sdr, _, crate::hdr::Out::Sdr) => (conversion_colour(api, f, tags), ffi::AV_PIX_FMT_RGBA),
            (_, Some(Kind::Rgb), _) => (None, ffi::AV_PIX_FMT_RGBA64LE),
            _ if alpha_and_depth(api, f.format).0 => (None, ffi::AV_PIX_FMT_YUVA444P16LE),
            _ => (None, ffi::AV_PIX_FMT_YUV444P16LE),
        };
        let (cs, full) = colour.map_or((-1, -1), |c| (c.matrix.sws_cs(), c.full_range as c_int));
        let key = (dst_w, dst_h, f.width, f.height, f.format, cs, full, target as c_int);
        if !self.sws.is_null() && self.sws_key != key {
            // keep the current context for its size; take this size's if it is kept
            let found = self.sws_spare.iter().position(|(k, _)| *k == key);
            self.sws_spare.push((self.sws_key, self.sws));
            match found {
                Some(i) => {
                    let (k, c) = self.sws_spare.swap_remove(i);
                    (self.sws_key, self.sws) = (k, c);
                }
                None => self.sws = core::ptr::null_mut(),
            }
            if self.sws_spare.len() > 3 {
                let (_, old) = self.sws_spare.remove(0);
                unsafe { (api.sws_freeContext)(old) };
            }
        }
        if self.sws.is_null() {
            self.sws = unsafe {
                (api.sws_getContext)(
                    f.width,
                    f.height,
                    f.format as ffi::AVPixelFormat,
                    dst_w,
                    dst_h,
                    target,
                    ffi::SWS_FAST_BILINEAR as c_int,
                    core::ptr::null_mut(),
                    core::ptr::null_mut(),
                    core::ptr::null(),
                )
            };
            if self.sws.is_null() {
                return Err(FfError::Av("sws_getContext failed".into()));
            }
            // the samples as they are, in either range: a `yuvj*` picture would be squeezed to the limited one
            if path != colour::Path::Sdr && kind == Some(Kind::Yuv) {
                unsafe {
                    let same = (api.sws_getCoefficients)(crate::colour::SourceMatrix::Bt601.sws_cs());
                    (api.sws_setColorspaceDetails)(self.sws, same, 0, same, 0, 0, 1 << 16, 1 << 16);
                }
            }
            if colour.is_some() {
                unsafe {
                    let src = (api.sws_getCoefficients)(cs);
                    // the RGB side keeps swscale's own table and range; brightness 0, contrast
                    // and saturation 1.0 (16.16)
                    let dst = (api.sws_getCoefficients)(crate::colour::SourceMatrix::Bt601.sws_cs());
                    (api.sws_setColorspaceDetails)(self.sws, src, full, dst, 0, 0, 1 << 16, 1 << 16);
                }
            }
            self.sws_key = key;
        }
        let mark = std::time::Instant::now();
        let rgba = if path == colour::Path::Sdr && out == crate::hdr::Out::Sdr {
            sws_to_rgba(
                api,
                self.sws,
                f.data.as_ptr() as *const *const u8,
                f.linesize.as_ptr(),
                f.height,
                dst_w as usize,
                dst_h as usize,
            )?
        } else if out == crate::hdr::Out::Deep {
            // the deep form: the same 16-bit scale, the same matrix, linear light into the
            // working space's BT.2020, no tone map, exact f16 (hdr-sources-to-sdr D10)
            let (alpha, depth) = alpha_and_depth(api, f.format);
            let planes = match (kind, alpha) {
                (Some(Kind::Rgb), _) => 1,
                (_, true) => 4,
                _ => 3,
            };
            let from = match kind {
                Some(Kind::Rgb) => crate::hdr::From::Rgb,
                _ => {
                    let c = picture_colour(f, tags.of_path(path));
                    crate::hdr::From::Yuv(crate::hdr::Yuv::of(c.matrix, c.full_range, depth))
                }
            };
            sws_to_deep(api, self.sws, f, planes, dst_w as usize, dst_h as usize, &mut self.deep)?;
            crate::hdr::DeepMap::of(path).picture(from, depth, &self.deep, planes, dst_w as usize, dst_h as usize)
        } else {
            let (alpha, depth) = alpha_and_depth(api, f.format);
            let planes = match (kind, alpha) {
                (Some(Kind::Rgb), _) => 1,
                (_, true) => 4,
                _ => 3,
            };
            let from = match kind {
                Some(Kind::Rgb) => crate::hdr::From::Rgb,
                _ => {
                    let c = picture_colour(f, tags.of_path(path));
                    crate::hdr::From::Yuv(crate::hdr::Yuv::of(c.matrix, c.full_range, depth))
                }
            };
            sws_to_deep(api, self.sws, f, planes, dst_w as usize, dst_h as usize, &mut self.deep)?;
            let map = match &self.map {
                Some((p, m)) if *p == path => m.clone(),
                _ => {
                    let m = crate::hdr::Map::of(path);
                    self.map = Some((path, m.clone()));
                    m
                }
            };
            map.picture(from, depth, &self.deep, planes, dst_w as usize, dst_h as usize)
        };
        {
            use core::sync::atomic::Ordering::Relaxed;
            crate::iostats::RGBA_NS.fetch_add(mark.elapsed().as_nanos() as u64, Relaxed);
            crate::iostats::RGBA_FRAMES.fetch_add(1, Relaxed);
            crate::iostats::RGBA_PIXELS.fetch_add(dst_w as u64 * dst_h as u64, Relaxed);
        }
        let pts = if f.best_effort_timestamp != AV_NOPTS_VALUE {
            f.best_effort_timestamp
        } else {
            f.pts
        };
        let rel = pts - start_time;
        let pts_tick =
            Tick(unsafe { (api.av_rescale_q)(rel, time_base, tb(1, TICK_HZ as i32)) });
        let from_device = (f.opaque as usize as u64).checked_sub(1);
        Ok(RgbaFrame {
            pts: pts_tick,
            width: dst_w as u32,
            height: dst_h as u32,
            rgba,
            from_device,
            deep: out == crate::hdr::Out::Deep,
        })
    }
}

/// RGBA conversion into an exact-size frame (export-throughput D1). The x86 yuv2rgb kernels of
/// `sws_scale` convert in blocks of pixels and write PAST the last row when the width is not a
/// multiple of the block: 32 bytes at 1080×1080 on FFmpeg 6.1, and the next heap chunk's header
/// with them — the showcase export died with `malloc(): corrupted top size`. The destination
/// therefore carries `RGBA_TAIL_PAD` spare bytes, cut off after the conversion.
///
/// The same kernels DROP the last block of a row when it does not fit the line they are given: the last
/// columns of a width that is no multiple of the block stayed as they were allocated, transparent black
/// (found-defects 4). So a row is converted into a line padded to `RGBA_BLOCK` pixels, and its width copied out.
fn sws_to_rgba(
    api: &Api,
    sws: *mut ffi::SwsContext,
    src: *const *const u8,
    src_linesize: *const c_int,
    src_h: c_int,
    dst_w: usize,
    dst_h: usize,
) -> Result<Vec<u8>, FfError> {
    let row = dst_w * 4;
    let n = row * dst_h;
    let line = dst_w.next_multiple_of(crate::RGBA_BLOCK) * 4;
    let mut rgba = vec![0u8; line * dst_h + crate::RGBA_TAIL_PAD];
    let dst_data: [*mut u8; 4] = [rgba.as_mut_ptr(), core::ptr::null_mut(), core::ptr::null_mut(), core::ptr::null_mut()];
    let dst_linesize: [c_int; 4] = [line as c_int, 0, 0, 0];
    let r = unsafe { (api.sws_scale)(sws, src, src_linesize, 0, src_h, dst_data.as_ptr(), dst_linesize.as_ptr()) };
    if r < 0 {
        return Err(averr(api, "sws_scale", r));
    }
    if line != row {
        for y in 1..dst_h {
            rgba.copy_within(y * line..y * line + row, y * row);
        }
    }
    rgba.truncate(n);
    Ok(rgba)
}

/// A picture scaled to 16 bits a channel into `deep` (hdr-sources-to-sdr D3): `planes` planes of `hdr::plane`
/// samples, or one of four interleaved.
fn sws_to_deep(
    api: &Api,
    sws: *mut ffi::SwsContext,
    f: &ffi::AVFrame,
    planes: usize,
    dst_w: usize,
    dst_h: usize,
    deep: &mut Vec<u16>,
) -> Result<(), FfError> {
    let (line, n) = (crate::hdr::line(planes, dst_w), crate::hdr::plane(planes, dst_w, dst_h));
    deep.resize(n * planes, 0);
    let mut data = [core::ptr::null_mut::<u8>(); 4];
    let mut lines: [c_int; 4] = [0; 4];
    for p in 0..planes {
        data[p] = deep[p * n..].as_mut_ptr() as *mut u8;
        lines[p] = (line * 2) as c_int;
    }
    let r = unsafe {
        (api.sws_scale)(
            sws,
            f.data.as_ptr() as *const *const u8,
            f.linesize.as_ptr(),
            0,
            f.height,
            data.as_ptr(),
            lines.as_ptr(),
        )
    };
    if r < 0 {
        return Err(averr(api, "sws_scale", r));
    }
    Ok(())
}

/// How many bytes past the frame the decode's RGBA conversion writes for a `src` YUV420P picture
/// converted to `dst` (the guard of `RGBA_TAIL_PAD`, t1450): the spare tail is filled with a
/// marker and the last changed byte is found. `deep` — past a plane of the 16-bit conversion of a 10-bit one.
pub fn rgba_conversion_overrun(api: &'static Api, src: (u32, u32), dst: (u32, u32), deep: bool) -> Result<usize, FfError> {
    let (from, to) = match deep {
        true => (ffi::AV_PIX_FMT_YUV420P10LE, ffi::AV_PIX_FMT_YUV444P16LE),
        false => (ffi::AV_PIX_FMT_YUV420P, ffi::AV_PIX_FMT_RGBA),
    };
    unsafe {
        let mut f = (api.av_frame_alloc)();
        (*f).format = from as c_int;
        (*f).width = src.0 as c_int;
        (*f).height = src.1 as c_int;
        if (api.av_frame_get_buffer)(f, 0) < 0 {
            (api.av_frame_free)(&mut f);
            return Err(FfError::Av("frame buffer".into()));
        }
        for (plane, h) in [(0usize, src.1), (1, src.1.div_ceil(2)), (2, src.1.div_ceil(2))] {
            let ls = (*f).linesize[plane] as usize;
            // (of 10 bits, not of all 16)
            let v = if deep { 1 + plane as u8 } else { 0x5A + plane as u8 * 0x20 };
            core::ptr::write_bytes((*f).data[plane], v, ls * h as usize);
        }
        let sws = (api.sws_getContext)(
            src.0 as c_int,
            src.1 as c_int,
            from,
            dst.0 as c_int,
            dst.1 as c_int,
            to,
            ffi::SWS_FAST_BILINEAR as c_int,
            core::ptr::null_mut(),
            core::ptr::null_mut(),
            core::ptr::null(),
        );
        if sws.is_null() {
            (api.av_frame_free)(&mut f);
            return Err(FfError::Av("sws_getContext failed".into()));
        }
        // the same conversion (`sws_to_rgba`'s line, `sws_to_deep`'s planes) with marked tails: a write past a plane
        // changes its marker
        let (planes, row) = match deep {
            true => (3, crate::hdr::line(3, dst.0 as usize) * 2),
            false => (1, (dst.0 as usize).next_multiple_of(crate::RGBA_BLOCK) * 4),
        };
        let n = row * dst.1 as usize;
        let mut buf = vec![0xA5u8; (n + 4096) * planes];
        let mut dst_data = [core::ptr::null_mut::<u8>(); 4];
        let mut dst_linesize: [c_int; 4] = [0; 4];
        for p in 0..planes {
            dst_data[p] = buf[p * (n + 4096)..].as_mut_ptr();
            dst_linesize[p] = row as c_int;
        }
        let r = (api.sws_scale)(
            sws,
            (*f).data.as_ptr() as *const *const u8,
            (*f).linesize.as_ptr(),
            0,
            src.1 as c_int,
            dst_data.as_ptr(),
            dst_linesize.as_ptr(),
        );
        (api.sws_freeContext)(sws);
        (api.av_frame_free)(&mut f);
        if r < 0 {
            return Err(averr(api, "sws_scale", r));
        }
        let past = |p: &[u8]| p[n..].iter().rposition(|b| *b != 0xA5).map_or(0, |i| i + 1);
        Ok(buf.chunks(n + 4096).map(past).max().unwrap_or(0))
    }
}
