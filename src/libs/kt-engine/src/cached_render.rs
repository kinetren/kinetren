//! A cached render (cached-final-render D4): before anything is decoded, the range's frames are named by their
//! picture key (`moment_key::picture_key`) and the salt of what makes their pixels, and grouped into GOPs that start
//! at frame 0, wherever a frame's shape differs from the one before (a cut, a chain's slot added, a transition's ends)
//! and every keyint frames from that start. The muxer places an IDR at each start and writes the index (kt-ffmpeg
//! `gop`); a later render copies the GOPs whose ids an earlier file holds (stage 3).

use crate::moment_key::{picture_key, shape};
use crate::render_cache::Made;
use crate::video::VideoRenderer;
use kt_cache::BurstCache;
use kt_media::Quality;
use kt_media::muxer::gop::{FrameId, GopPlan};
use kt_media::muxer::nal::Codec;
use kt_time::Tick;

/// A plan's GOPs as (first frame, frames), and every frame's id.
pub type Planned = (Vec<(u32, u32)>, Vec<FrameId>);

/// The GOPs of `frames` frames from `first`, a frame `step` ticks apart (D4): (first frame, frames) each, and every
/// frame's id ([`FrameId::NONE`] for one with no picture key: its GOP is never copied). `None` — cancelled between
/// two frames.
#[allow(clippy::too_many_arguments)]
pub fn gop_plan(
    video: &VideoRenderer,
    cache: &BurstCache,
    first: Tick,
    step: i64,
    frames: u32,
    q: Quality,
    keyint: u32,
    made: &Made,
    cancel: &dyn Fn() -> bool,
) -> Option<Planned> {
    let mut span = kt_time::trace::span(kt_time::trace::Ev::Job);
    span.aux(kt_time::trace::job::CACHED_PLAN).a(frames as u64);
    let keyint = keyint.max(1);
    let (mut gops, mut ids) = (Vec::new(), Vec::with_capacity(frames as usize));
    let (mut start, mut last) = (0u32, None);
    for i in 0..frames {
        if cancel() {
            return None;
        }
        let plan = video.probe_plan(cache, Tick(first.0 + i as i64 * step), q);
        let s = shape(&plan);
        ids.push(picture_key(&plan).map_or(FrameId::NONE, |picture| FrameId { picture, salt: made.salt(&plan) }));
        if i > 0 && (last != Some(s) || i - start >= keyint) {
            gops.push((start, i - start));
            start = i;
        }
        last = Some(s);
    }
    if frames > 0 {
        gops.push((start, frames - start));
    }
    Some((gops, ids))
}

/// The codec of a cached render: H.264 and H.265 only (D9).
pub fn codec_of(video: kt_media::muxer::format::VideoCodec) -> Option<Codec> {
    match video {
        kt_media::muxer::format::VideoCodec::H264 => Some(Codec::H264),
        kt_media::muxer::format::VideoCodec::H265 => Some(Codec::Hevc),
        _ => None,
    }
}

/// The fingerprint's lines the muxer cannot know (D3): the composing device's class, the composite path's version,
/// and that the file is a cached render. Not the program's build: an update that changed no pixel keeps its renders.
pub fn fingerprint_lines(device: &crate::video_plan::GpuBackendInfo) -> String {
    kt_media::muxer::gop::fingerprint_text(&[
        ("device", crate::render_cache::device_id(device)),
        ("composite", format!("{:016x}", crate::render_cache::COMPOSITE_PATH_VERSION)),
        ("cached", "1".to_string()),
    ])
}

/// The plan of an export's range (the export's own sources, names and wand paths, as its renderer will have them).
#[allow(clippy::too_many_arguments)]
pub(crate) fn plan_for(
    project: &kt_model::Project,
    sources: &[(kt_model::MediaId, Box<dyn kt_media::MediaSource>)],
    range: Option<(Tick, Tick)>,
    quality: Quality,
    form: &kt_media::muxer::OutputFormat,
    backends: &crate::export::ExportBackends,
    cancel: &std::sync::Arc<std::sync::atomic::AtomicBool>,
) -> Result<Option<GopPlan>, String> {
    let codec = codec_of(form.video).ok_or("a cached render needs H.264 or H.265")?;
    let device = backends.video_gpu.as_ref().ok_or("no device")?.info().clone();
    let mut gens: Vec<(kt_model::MediaId, Box<dyn kt_media::MediaSource>)> =
        crate::gen_sources(project).into_iter().map(|(a, st)| (a, kt_media::factory::open_gen(&st))).collect();
    let all = || sources.iter().chain(gens.iter());
    let mut facts = crate::video::SourceFacts::default();
    for (m, s) in all() {
        facts.observe(*m, s.info());
    }
    // keys only: the plan asks no frame, so the cache holds none
    let cache = std::sync::Arc::new(BurstCache::new(kt_cache::CacheConfig { max_audio_bytes: 1, max_video_bytes: 1 }));
    let mut video = VideoRenderer::new_with_facts(project, &facts);
    crate::export::adopt_sources(&cache, &mut video, all().map(|(m, s)| (*m, s.as_ref())));
    crate::export::follow_wands(project, range, backends, cancel, &mut video, &mut |_, _| {});
    video.set_stream_memo(std::sync::Arc::new(kt_plugin_api::stream::StreamMemo::new(crate::export::EXPORT_STREAM_MEMO_BYTES)));
    gens.clear();
    let fps = project.settings.fps;
    let (r0, r1) = range.unwrap_or((Tick(0), crate::export::project_range(project)));
    let first = video.grid.align_floor(r0);
    let frames = crate::export::video_frames_in(fps, r0, r1) as u32;
    let made = Made::of(kt_media::ffmpeg::backend_info().map_or(0, |b| b.avcodec_version.0));
    let stop = || cancel.load(std::sync::atomic::Ordering::Acquire);
    let Some((gops, ids)) =
        gop_plan(&video, &cache, first, video.grid.frame_step(), frames, quality, form.gop_frames(fps), &made, &stop)
    else {
        return Ok(None);
    };
    Ok(Some(GopPlan { codec, gops, ids, fingerprint: fingerprint_lines(&device) }))
}
