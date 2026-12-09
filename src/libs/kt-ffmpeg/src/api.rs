//! FFmpeg function table, resolved at runtime via dlsym.
//!
//! Key architectural point: the binary does NOT link to libav* (no NEEDED entries),
//! so the same kt-app works on a system with FFmpeg 6, 7, 8 or 9 —
//! whatever is installed is used, with all its hardware acceleration.
//!
//! The macro is instantiated separately in each version module (src/v6.rs etc.),
//! so the signatures refer to types of THAT version — the layout of
//! the structs matches the loaded library.

/// Declares `Api` with the list of functions and `Api::load(&Libs)`.
#[macro_export]
macro_rules! declare_api {
    ($( $lib:ident :: $name:ident : $ty:ty ),* $(,)?) => {
        #[allow(non_snake_case)]
        pub struct Api {
            $( pub $name: $ty, )*
        }

        impl Api {
            /// # Safety
            /// The libraries must be of the same major version as the types
            /// of this module (guaranteed by the loader via avcodec_version()).
            pub unsafe fn load(libs: &$crate::loader::Libs) -> Result<Api, $crate::FfError> {
                unsafe {
                    Ok(Api {
                        $( $name: libs.$lib.sym(concat!(stringify!($name), "\0"))?, )*
                    })
                }
            }
        }
    };
}

/// The function list, shared by all versions (signatures match in 6/7/8/9;
/// the differing types come from the version module).
#[macro_export]
macro_rules! ffmpeg_api {
    () => {
        use core::ffi::{c_char, c_int, c_uint, c_void};

        $crate::declare_api! {
            // --- avutil ---
            avutil::av_frame_alloc: unsafe extern "C" fn() -> *mut ffi::AVFrame,
            avutil::av_frame_free: unsafe extern "C" fn(*mut *mut ffi::AVFrame),
            avutil::av_frame_clone: unsafe extern "C" fn(*const ffi::AVFrame) -> *mut ffi::AVFrame,
            avutil::av_frame_unref: unsafe extern "C" fn(*mut ffi::AVFrame),
            avutil::av_frame_get_side_data: unsafe extern "C" fn(*const ffi::AVFrame, ffi::AVFrameSideDataType) -> *mut ffi::AVFrameSideData,
            avutil::av_frame_get_buffer: unsafe extern "C" fn(*mut ffi::AVFrame, c_int) -> c_int,
            avutil::av_frame_make_writable: unsafe extern "C" fn(*mut ffi::AVFrame) -> c_int,
            avutil::av_rescale_q: unsafe extern "C" fn(i64, ffi::AVRational, ffi::AVRational) -> i64,
            avutil::av_channel_layout_default: unsafe extern "C" fn(*mut ffi::AVChannelLayout, c_int),
            avutil::av_channel_layout_copy:
                unsafe extern "C" fn(*mut ffi::AVChannelLayout, *const ffi::AVChannelLayout) -> c_int,
            avutil::av_channel_layout_uninit: unsafe extern "C" fn(*mut ffi::AVChannelLayout),
            avutil::av_dict_set:
                unsafe extern "C" fn(*mut *mut ffi::AVDictionary, *const c_char, *const c_char, c_int) -> c_int,
            avutil::av_dict_free: unsafe extern "C" fn(*mut *mut ffi::AVDictionary),
            // the output's chapters are libavutil's memory, freed by `avformat_free_context` (chapters-from-markers D4)
            avutil::av_mallocz: unsafe extern "C" fn(usize) -> *mut c_void,
            // the output probe reads the title back (render-settings t2802)
            avutil::av_dict_get: unsafe extern "C" fn(
                *const ffi::AVDictionary, *const c_char, *const ffi::AVDictionaryEntry, c_int) -> *mut ffi::AVDictionaryEntry,
            avutil::av_log_set_level: unsafe extern "C" fn(c_int),
            avutil::av_opt_set:
                unsafe extern "C" fn(*mut c_void, *const c_char, *const c_char, c_int) -> c_int,
            avutil::av_strerror: unsafe extern "C" fn(c_int, *mut c_char, usize) -> c_int,
            // R.67: the pixel format is asked whether it has ALPHA — otherwise the transparency of PNG/ProRes 4444
            // was silently discarded, and the logo was laid on the video as an opaque rectangle
            // (F-MED-003)
            avutil::av_pix_fmt_desc_get:
                unsafe extern "C" fn(ffi::AVPixelFormat) -> *const ffi::AVPixFmtDescriptor,

            // --- avcodec ---
            avcodec::avcodec_version: unsafe extern "C" fn() -> c_uint,
            avcodec::avcodec_find_decoder: unsafe extern "C" fn(ffi::AVCodecID) -> *const ffi::AVCodec,
            avcodec::avcodec_find_encoder_by_name: unsafe extern "C" fn(*const c_char) -> *const ffi::AVCodec,
            avcodec::avcodec_alloc_context3: unsafe extern "C" fn(*const ffi::AVCodec) -> *mut ffi::AVCodecContext,
            avcodec::avcodec_free_context: unsafe extern "C" fn(*mut *mut ffi::AVCodecContext),
            avcodec::avcodec_parameters_to_context:
                unsafe extern "C" fn(*mut ffi::AVCodecContext, *const ffi::AVCodecParameters) -> c_int,
            avcodec::avcodec_parameters_from_context:
                unsafe extern "C" fn(*mut ffi::AVCodecParameters, *const ffi::AVCodecContext) -> c_int,
            avcodec::avcodec_open2:
                unsafe extern "C" fn(*mut ffi::AVCodecContext, *const ffi::AVCodec, *mut *mut ffi::AVDictionary) -> c_int,
            avcodec::avcodec_send_packet:
                unsafe extern "C" fn(*mut ffi::AVCodecContext, *const ffi::AVPacket) -> c_int,
            avcodec::avcodec_receive_frame:
                unsafe extern "C" fn(*mut ffi::AVCodecContext, *mut ffi::AVFrame) -> c_int,
            avcodec::avcodec_send_frame:
                unsafe extern "C" fn(*mut ffi::AVCodecContext, *const ffi::AVFrame) -> c_int,
            avcodec::avcodec_receive_packet:
                unsafe extern "C" fn(*mut ffi::AVCodecContext, *mut ffi::AVPacket) -> c_int,
            avcodec::avcodec_flush_buffers: unsafe extern "C" fn(*mut ffi::AVCodecContext),
            avcodec::av_packet_alloc: unsafe extern "C" fn() -> *mut ffi::AVPacket,
            avcodec::av_packet_free: unsafe extern "C" fn(*mut *mut ffi::AVPacket),
            avcodec::av_packet_unref: unsafe extern "C" fn(*mut ffi::AVPacket),
            // a cached render's packets written back from its GOP writer (cached-final-render D5)
            avcodec::av_new_packet: unsafe extern "C" fn(*mut ffi::AVPacket, c_int) -> c_int,
            avcodec::av_packet_rescale_ts:
                unsafe extern "C" fn(*mut ffi::AVPacket, ffi::AVRational, ffi::AVRational),

            // --- avformat ---
            avformat::avformat_open_input: unsafe extern "C" fn(
                *mut *mut ffi::AVFormatContext, *const c_char,
                *const ffi::AVInputFormat, *mut *mut ffi::AVDictionary) -> c_int,
            avformat::avformat_close_input: unsafe extern "C" fn(*mut *mut ffi::AVFormatContext),
            avformat::avformat_find_stream_info:
                unsafe extern "C" fn(*mut ffi::AVFormatContext, *mut *mut ffi::AVDictionary) -> c_int,
            avformat::av_find_best_stream: unsafe extern "C" fn(
                *mut ffi::AVFormatContext, ffi::AVMediaType, c_int, c_int,
                *mut *const ffi::AVCodec, c_int) -> c_int,
            avformat::av_read_frame: unsafe extern "C" fn(*mut ffi::AVFormatContext, *mut ffi::AVPacket) -> c_int,
            avformat::av_seek_frame:
                unsafe extern "C" fn(*mut ffi::AVFormatContext, c_int, i64, c_int) -> c_int,
            avformat::avformat_seek_file:
                unsafe extern "C" fn(*mut ffi::AVFormatContext, c_int, i64, i64, i64, c_int) -> c_int,
            avformat::avformat_alloc_output_context2: unsafe extern "C" fn(
                *mut *mut ffi::AVFormatContext, *const ffi::AVOutputFormat,
                *const c_char, *const c_char) -> c_int,
            avformat::avformat_free_context: unsafe extern "C" fn(*mut ffi::AVFormatContext),
            avformat::avformat_new_stream:
                unsafe extern "C" fn(*mut ffi::AVFormatContext, *const ffi::AVCodec) -> *mut ffi::AVStream,
            avformat::avformat_write_header:
                unsafe extern "C" fn(*mut ffi::AVFormatContext, *mut *mut ffi::AVDictionary) -> c_int,
            avformat::av_interleaved_write_frame:
                unsafe extern "C" fn(*mut ffi::AVFormatContext, *mut ffi::AVPacket) -> c_int,
            avformat::av_write_trailer: unsafe extern "C" fn(*mut ffi::AVFormatContext) -> c_int,
            avformat::avio_open: unsafe extern "C" fn(*mut *mut ffi::AVIOContext, *const c_char, c_int) -> c_int,
            avformat::avio_closep: unsafe extern "C" fn(*mut *mut ffi::AVIOContext) -> c_int,

            // --- swscale ---
            swscale::sws_getContext: unsafe extern "C" fn(
                c_int, c_int, ffi::AVPixelFormat, c_int, c_int, ffi::AVPixelFormat,
                c_int, *mut c_void, *mut c_void, *const f64) -> *mut ffi::SwsContext,
            swscale::sws_freeContext: unsafe extern "C" fn(*mut ffi::SwsContext),
            // the export's matrix and range (render-settings D6): the conversion the tags state
            swscale::sws_getCoefficients: unsafe extern "C" fn(c_int) -> *const c_int,
            swscale::sws_setColorspaceDetails: unsafe extern "C" fn(
                *mut ffi::SwsContext, *const c_int, c_int, *const c_int, c_int, c_int, c_int, c_int) -> c_int,
            swscale::sws_scale: unsafe extern "C" fn(
                *mut ffi::SwsContext, *const *const u8, *const c_int, c_int, c_int,
                *const *mut u8, *const c_int) -> c_int,

            // --- swresample ---
            swresample::swr_alloc_set_opts2: unsafe extern "C" fn(
                *mut *mut ffi::SwrContext,
                *const ffi::AVChannelLayout, ffi::AVSampleFormat, c_int,
                *const ffi::AVChannelLayout, ffi::AVSampleFormat, c_int,
                c_int, *mut c_void) -> c_int,
            swresample::swr_init: unsafe extern "C" fn(*mut ffi::SwrContext) -> c_int,
            swresample::swr_free: unsafe extern "C" fn(*mut *mut ffi::SwrContext),
            swresample::swr_convert: unsafe extern "C" fn(
                *mut ffi::SwrContext, *mut *mut u8, c_int, *mut *const u8, c_int) -> c_int,
            swresample::swr_get_out_samples: unsafe extern "C" fn(*mut ffi::SwrContext, c_int) -> i64,
        }
    };
}

/// The OPTIONAL table of the hardware encoding contexts (hw-encode-context D5). Resolved after
/// the required one: a missing name leaves the table absent with that name as the reason, and
/// FFmpeg still loads (invariant 10 — a trimmed build must keep opening media). Each version
/// module instantiates it with its own types; `load_with` takes a resolver, so the table's
/// rule is tested without FFmpeg (t961).
#[macro_export]
macro_rules! ffmpeg_hw_api {
    () => {
        $crate::declare_optional_api! { HwApi;
            av_hwdevice_ctx_create: unsafe extern "C" fn(
                *mut *mut ffi::AVBufferRef, ffi::AVHWDeviceType, *const c_char,
                *mut ffi::AVDictionary, c_int) -> c_int,
            av_hwframe_ctx_alloc: unsafe extern "C" fn(*mut ffi::AVBufferRef) -> *mut ffi::AVBufferRef,
            av_hwframe_ctx_init: unsafe extern "C" fn(*mut ffi::AVBufferRef) -> c_int,
            av_hwframe_get_buffer:
                unsafe extern "C" fn(*mut ffi::AVBufferRef, *mut ffi::AVFrame, c_int) -> c_int,
            av_hwframe_transfer_data:
                unsafe extern "C" fn(*mut ffi::AVFrame, *const ffi::AVFrame, c_int) -> c_int,
            av_buffer_ref: unsafe extern "C" fn(*const ffi::AVBufferRef) -> *mut ffi::AVBufferRef,
            av_buffer_unref: unsafe extern "C" fn(*mut *mut ffi::AVBufferRef),
        }
        // what hands an encoder's own surface out (export-into-surface D2): a table of its own, so a
        // library without it still encodes on the device
        $crate::declare_optional_api! { MapApi;
            av_hwframe_map: unsafe extern "C" fn(*mut ffi::AVFrame, *const ffi::AVFrame, c_int) -> c_int,
            av_buffer_get_ref_count: unsafe extern "C" fn(*const ffi::AVBufferRef) -> c_int,
        }
        // FFmpeg's own AV1 decoder, the one a device decodes through: libdav1d comes before it by id
        // (device-decode-sources D2). Of libavcodec
        $crate::declare_optional_api! { NameApi;
            avcodec_find_decoder_by_name: unsafe extern "C" fn(*const c_char) -> *const ffi::AVCodec,
        }
    };
}

/// Declares an optional table and its loaders; `load` finds every function in libavutil.
#[macro_export]
macro_rules! declare_optional_api {
    ($api:ident; $( $name:ident : $ty:ty ),* $(,)?) => {
        #[allow(non_snake_case)]
        pub struct $api {
            $( pub $name: $ty, )*
        }

        impl $api {
            /// The names of the table, in order.
            pub const NAMES: &'static [&'static str] = &[$( stringify!($name), )*];

            /// Resolve every name through `resolve`; the first one it does not know is the error.
            ///
            /// # Safety
            /// `resolve` must return the address of the function of that name with the
            /// signature of this module's major.
            pub unsafe fn load_with(
                mut resolve: impl FnMut(&str) -> Option<*mut core::ffi::c_void>,
            ) -> Result<$api, String> {
                unsafe {
                    Ok($api {
                        $( $name: {
                            let p = resolve(stringify!($name)).filter(|p| !p.is_null())
                                .ok_or_else(|| stringify!($name).to_string())?;
                            core::mem::transmute::<*mut core::ffi::c_void, $ty>(p)
                        }, )*
                    })
                }
            }

            /// # Safety
            /// As `Api::load`: the libraries are of this module's major.
            pub unsafe fn load(libs: &$crate::loader::Libs) -> Result<$api, String> {
                unsafe {
                    Self::load_with(|name| {
                        libs.avutil.sym::<*mut core::ffi::c_void>(&format!("{name}\0")).ok()
                    })
                }
            }
        }
    };
}
