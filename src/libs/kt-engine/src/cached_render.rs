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
    // the whole plan in the span: the renderer's build, the names, the wands' paths and the frames' keys (review 2.2)
    let mut span = kt_time::trace::span(kt_time::trace::Ev::Job);
    span.aux(kt_time::trace::job::CACHED_PLAN);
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
    span.a(frames as u64);
    let made = Made::of(kt_media::ffmpeg::backend_info().map_or(0, |b| b.avcodec_version.0));
    let stop = || cancel.load(std::sync::atomic::Ordering::Acquire);
    let Some((gops, ids)) =
        gop_plan(&video, &cache, first, video.grid.frame_step(), frames, quality, form.gop_frames(fps), &made, &stop)
    else {
        return Ok(None);
    };
    Ok(Some(GopPlan { codec, gops, ids, fingerprint: fingerprint_lines(&device) }))
}

/// An earlier file a cached render may copy from (D6, D7): its path, its fingerprint's text and its GOPs' indexes as
/// read from its own key frames.
#[derive(Debug, Clone)]
pub struct Candidate {
    pub path: String,
    pub fingerprint: String,
    pub gops: Vec<(i64, kt_media::muxer::gop::GopIndex)>,
}

impl Candidate {
    /// What orders candidates (D7): the fingerprint's text, then the hash of the GOP table — never time or disk order.
    fn order(&self) -> (String, u64) {
        let mut h = xxhash_rust::xxh3::Xxh3::new();
        for (_, g) in &self.gops {
            h.update(&g.first.to_le_bytes());
            h.update(&g.hash.to_le_bytes());
        }
        (self.fingerprint.clone(), h.digest())
    }
}

/// A run of the new file's frames: rendered, or copied whole GOPs of one candidate (`their_first` its first frame there).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Span {
    Render(std::ops::Range<u32>),
    Copy { file: usize, their_first: u32, frames: std::ops::Range<u32> },
}

/// Why a candidate gave nothing, or less than it could (the window's verdict, D9).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refusal {
    /// Its fingerprint differs: the first line that does, as (key, ours, theirs).
    Other(String, String, String),
    /// A GOP of it holds some of a planned GOP's frames, not all of them in its order.
    PartialGop,
    /// Our render's rate is not the quality mode: a target bitrate keeps a rate buffer (CBR, a maximum bitrate, and on the
    /// device encoders any bitrate), and a GOP coded against its own file's buffer, spliced into ours behind a reopened
    /// encoder that starts its buffer anew, may break the stream's buffer model at the joint (3.1 review R1). Only quality
    /// mode (CRF/CQ) copies, for every encoder alike.
    RateBuffer,
}

/// Which planned GOPs are copies (D7), pure: a planned GOP is copied when one candidate GOP with the same fingerprint holds
/// the same number of frames and the same ids in order; a frame with no picture key never matches. Candidates are tried in
/// [`Candidate::order`]; the first match wins; neighbouring copies of one file merge. The refusals name each candidate that
/// gave nothing, with its reason, in the candidates' given order.
pub fn reuse(gops: &[(u32, u32)], ids: &[FrameId], ours: &str, cands: &[Candidate]) -> (Vec<Span>, Vec<(usize, Refusal)>) {
    // only quality mode copies: any target bitrate may keep a rate buffer, every candidate is refused for it (R1)
    let mode = ours.lines().find_map(|l| l.strip_prefix("rate_mode="));
    if mode != Some("quality") {
        let all = gops.first().zip(gops.last()).map_or(0..0, |(a, b)| a.0..b.0 + b.1);
        return (if all.is_empty() { Vec::new() } else { vec![Span::Render(all)] }, (0..cands.len()).map(|c| (c, Refusal::RateBuffer)).collect());
    }
    let mut order: Vec<usize> = (0..cands.len()).collect();
    order.sort_by_key(|&i| cands[i].order());
    let same: Vec<bool> = cands.iter().map(|c| c.fingerprint == ours).collect();
    let mut used = vec![false; cands.len()];
    let mut partial = vec![false; cands.len()];
    let mut spans: Vec<Span> = Vec::new();
    let push = |s: Span, spans: &mut Vec<Span>| match (spans.last_mut(), s) {
        (Some(Span::Render(r)), Span::Render(n)) if r.end == n.start => r.end = n.end,
        (Some(Span::Copy { file, their_first, frames }), Span::Copy { file: f, their_first: t, frames: n })
            if *file == f && frames.end == n.start && *their_first + (frames.end - frames.start) == t =>
        {
            frames.end = n.end
        }
        (_, s) => spans.push(s),
    };
    for &(first, len) in gops {
        let want = &ids[first as usize..(first + len) as usize];
        let named = want.iter().all(|id| *id != FrameId::NONE);
        let hit = named
            .then(|| {
                order.iter().find_map(|&c| {
                    if !same[c] {
                        return None;
                    }
                    let g = cands[c].gops.iter().find(|(_, g)| g.ids == want);
                    if g.is_none() && cands[c].gops.iter().any(|(_, g)| g.ids.iter().any(|id| want.contains(id))) {
                        partial[c] = true;
                    }
                    g.map(|(_, g)| (c, g.first))
                })
            })
            .flatten();
        match hit {
            Some((c, their_first)) => {
                used[c] = true;
                push(Span::Copy { file: c, their_first, frames: first..first + len }, &mut spans);
            }
            None => push(Span::Render(first..first + len), &mut spans),
        }
    }
    let refusals = (0..cands.len())
        .filter(|&c| !used[c])
        .filter_map(|c| {
            if !same[c] {
                let (k, a, b) = kt_media::muxer::gop::fingerprint_differs(ours, &cands[c].fingerprint)?;
                Some((c, Refusal::Other(k, a, b)))
            } else {
                partial[c].then_some((c, Refusal::PartialGop))
            }
        })
        .collect();
    (spans, refusals)
}
