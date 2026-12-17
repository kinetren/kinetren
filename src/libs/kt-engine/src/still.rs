//! A saved frame (save-frame D1, D4): the export's own frame of one moment, as a picture file.
//!
//! Not the preview's picture and not the poster's side engine (F-EXP-011: every other editor's frame grab once came out
//! at the preview's size): `render_still` is the export's serial video pass over a one-frame range, on the export's
//! device, with its rule that an incomplete frame is composed again. `encode_still` writes PNG or JPEG with fixed
//! settings and no time inside, so one frame gives one file's bytes on every run (invariant 11).

use crate::export::{ExportBackends, render_raw_video_range_with};
use kt_media::{MediaSource, Quality};
use kt_model::{MediaId, Project};
use kt_time::Tick;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

/// One frame: RGBA, `w`×`h`, as the export composed it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Still {
    pub w: u32,
    pub h: u32,
    pub rgba: Vec<u8>,
}

/// The picture's type, by the file's extension.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StillKind {
    Png,
    Jpeg,
}

impl StillKind {
    /// The type a path names (`.png`, `.jpg`, `.jpeg`, any case); `None` for any other.
    pub fn of_path(path: &std::path::Path) -> Option<StillKind> {
        match path.extension()?.to_str()?.to_ascii_lowercase().as_str() {
            "png" => Some(StillKind::Png),
            "jpg" | "jpeg" => Some(StillKind::Jpeg),
            _ => None,
        }
    }
}

/// The JPEG quality of a saved frame (D4).
pub const JPEG_QUALITY: u8 = 92;

/// The frame at `at` (floored to the project's frame grid) at the `target` size, by the export's pass. With no video
/// device it is the export's error, the same words.
pub fn render_still(
    project: &Project,
    sources: Vec<(MediaId, Box<dyn MediaSource>)>,
    target: Quality,
    at: Tick,
    backends: &ExportBackends,
    cancel: &Arc<AtomicBool>,
) -> std::io::Result<Still> {
    let mut frame: Option<Vec<u8>> = None;
    render_raw_video_range_with(project, sources, target, Some((at, at + Tick(1))), backends, cancel, |_| {}, |f| {
        // the first frame of the range: the one at `at`
        if frame.is_none() {
            frame = Some(f.to_vec());
        }
        Ok(())
    })?;
    let rgba = frame.ok_or_else(|| std::io::Error::other("the moment is past the project's end: no frame"))?;
    let (w, h) = (target.width, target.height);
    if rgba.len() != w as usize * h as usize * 4 {
        return Err(std::io::Error::other(format!("the frame is {} bytes, not {w}×{h}", rgba.len())));
    }
    Ok(Still { w, h, rgba })
}

/// The still as a file's bytes: 8-bit RGB (black where nothing covers the frame, as a render writes it — the owner's
/// G21), PNG with the crate's fixed compression and filter and no time or text chunk, or JPEG at `JPEG_QUALITY` with no
/// EXIF block.
pub fn encode_still(still: &Still, kind: StillKind) -> std::io::Result<Vec<u8>> {
    use image::ImageEncoder;
    let rgb: Vec<u8> = still.rgba.chunks_exact(4).flat_map(|p| [p[0], p[1], p[2]]).collect();
    let mut out = Vec::new();
    let err = |e: image::ImageError| std::io::Error::other(e.to_string());
    match kind {
        StillKind::Png => image::codecs::png::PngEncoder::new_with_quality(
            &mut out,
            image::codecs::png::CompressionType::Default,
            image::codecs::png::FilterType::Adaptive,
        )
        .write_image(&rgb, still.w, still.h, image::ExtendedColorType::Rgb8)
        .map_err(err)?,
        StillKind::Jpeg => image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, JPEG_QUALITY)
            .write_image(&rgb, still.w, still.h, image::ExtendedColorType::Rgb8)
            .map_err(err)?,
    }
    Ok(out)
}

/// The still with its alpha, as a PNG (frame-hold-kinds D2): a picture hold stands in its event's place, so where the
/// event does not cover the frame it stays transparent and the tracks below show through (a saved frame stays RGB, G21).
/// The export's frame is premultiplied; a PNG's alpha is straight, so each colour is divided back by its alpha, and a
/// pixel with none is black and transparent.
pub fn encode_still_alpha(still: &Still) -> std::io::Result<Vec<u8>> {
    use image::ImageEncoder;
    let straight: Vec<u8> = still
        .rgba
        .chunks_exact(4)
        .flat_map(|p| {
            let a = p[3] as u32;
            let un = |c: u8| (c as u32 * 255 + a / 2).checked_div(a).map_or(0, |v| v.min(255) as u8);
            [un(p[0]), un(p[1]), un(p[2]), p[3]]
        })
        .collect();
    let mut out = Vec::new();
    image::codecs::png::PngEncoder::new_with_quality(&mut out, image::codecs::png::CompressionType::Default, image::codecs::png::FilterType::Adaptive)
        .write_image(&straight, still.w, still.h, image::ExtendedColorType::Rgba8)
        .map_err(|e| std::io::Error::other(e.to_string()))?;
    Ok(out)
}

/// Write `bytes` to `path` whole or not at all: a temporary file beside it, renamed over it (the poster's rule). A
/// failure leaves neither the file nor the temporary.
pub fn write_atomic(path: &std::path::Path, bytes: &[u8]) -> std::io::Result<()> {
    let tmp = path.with_extension(format!(
        "{}.tmp",
        path.extension().and_then(|e| e.to_str()).unwrap_or("")
    ));
    let res = std::fs::write(&tmp, bytes).and_then(|_| std::fs::rename(&tmp, path));
    if res.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    res
}

/// The content key of the moment `at` at `q` of a renderer (save-frame D13): a probe plan's key — nothing composed,
/// nothing decoded. `Player::moment_key_at` asks it of the build it plays.
pub fn still_key(video: &crate::VideoRenderer, cache: &kt_cache::BurstCache, at: Tick, q: Quality) -> u64 {
    crate::moment_key::moment_key(&video.probe_plan(cache, video.grid.align_floor(at), q))
}

/// A still placed inside the very moment it captures (save-frame D13): synced, it would render itself into itself
/// again on every update. Asked of the effective events of the still's own reel (the root, or the composition it was
/// taken inside).
pub fn still_in_own_moment(project: &Project, media: MediaId, origin: &kt_model::StillOrigin) -> bool {
    let clips = project.effective_reel(origin.reel);
    clips.iter().any(|c| c.media == media && c.start <= origin.at && origin.at < c.start + c.duration)
}
