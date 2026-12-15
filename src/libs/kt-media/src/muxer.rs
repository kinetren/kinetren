//! Bridge to the in-process MP4 muxer (kt-ffmpeg).
//! Codecs come from the system FFmpeg, so its hardware encoders are available.

pub use kt_ffmpeg::encoders::PixFmt;
pub use kt_ffmpeg::{gop, nal};
pub use kt_ffmpeg::format::{self, OutChapter, OutputFormat, OutputProbe};
pub use kt_ffmpeg::{AvailableEncoder, HwReport, MuxConfig, Muxer, OpenReport, Rate, Surface, SurfacePool, VideoConverter, VideoFrame, hw_seam, hw_trial, with_surfaces};

/// The video encoders this OS tries, in order (the names of `kt_ffmpeg`'s cascade): the order
/// the open report's failed candidates must follow (render-window-v1-parity, t954).
pub fn encoder_cascade() -> Vec<String> {
    kt_ffmpeg::encoders::video_encoder_candidates(kt_ffmpeg::search::Os::NATIVE)
        .iter()
        .map(|s| s.name.to_string())
        .collect()
}

/// Video encoders available in the system (for selection in the UI); a device encoder with the
/// device it will use (hw-encode-context D6).
pub fn available_encoders() -> Vec<AvailableEncoder> {
    kt_ffmpeg::available_encoders()
}

/// The hardware encoding section of the FFmpeg report (`None` — FFmpeg is not loaded).
pub fn hw_report() -> Option<HwReport> {
    kt_ffmpeg::hw_report()
}

/// Is the encoder `name` in the loaded FFmpeg's build (no device asked).
pub fn encoder_built(name: &str) -> bool {
    kt_ffmpeg::encoder_built(name)
}

/// What the loaded FFmpeg can write, for the render settings (render-settings D2).
pub fn availability() -> format::Availability {
    kt_ffmpeg::availability()
}

/// Read back what a written file holds (render-settings t2802).
/// A cached render's index from a file's own SEIs (cached-final-render D6).
pub fn read_gops(path: &str) -> Result<gop::FileGops, kt_ffmpeg::FfError> {
    kt_ffmpeg::read_gops(path)
}

pub fn probe_output(path: &str) -> Result<OutputProbe, kt_ffmpeg::FfError> {
    kt_ffmpeg::probe_output(path)
}
