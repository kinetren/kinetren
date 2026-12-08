//! The follow pass (wand-follow D4): the player's `wand-follow` thread lays the paths of following wand seeds that the
//! store does not hold, at rest, with a source of its own.
//!
//! - **Its own source** (invariant 5: not shared, no tempo promised, finite and cancellable): the host hands an opener
//!   (`Config::open`), the pass opens each media once per pass at the wand's analysis size and drops it after.
//! - **When**: parked with no clock; a published build, Play, pause or a stop wakes it. Playing, it waits and says so
//!   (`Progress::waiting_for_play`, the H29 class: a wait is said). A newer build or Play stops a span between frames.
//! - **What**: the root's events with a wand on their picture or a slot, not warped (a warped event's seeds stand at
//!   their keys); every half-span whose key the store does not hold, laid by `kt_fx::wand_follow::Follow` frame by frame
//!   in the span's direction (a backward span reads blocks forward and walks them back).
//! - **Where it goes**: the shared `WandPaths`, which the preview's renderers read (`VideoRenderer::set_wand_paths`).

use crate::player::{PreviewParts, Wake};
use crate::wand_paths::{HalfSpan, WandFacts, WandPaths, half_spans, path_key, refs};
use kt_fx::wand::WandPicture;
use kt_fx::wand_follow::{Follow, Sample};
use kt_media::{MediaSource, Quality};
use kt_model::{ClipKind, MaskShape, MediaId};
use kt_time::Tick;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

/// Opens a media's source for the pass by its path (the host's: the engine core opens no file).
pub type Open = Arc<dyn Fn(&str) -> Option<Box<dyn MediaSource>> + Send + Sync>;

/// What the host gives the pass.
#[derive(Clone)]
pub struct Config {
    pub open: Open,
}

/// How far the pass is, for the mask row and the status line.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Progress {
    /// Frames laid, of the frames the missing spans hold, in the pass that runs or ran last.
    pub done: u64,
    pub of: u64,
    /// Missing spans wait for the play to stop.
    pub waiting_for_play: bool,
}

/// The pass's state, shared with the player.
#[derive(Default)]
pub struct WandFollow {
    cfg: Mutex<Option<Config>>,
    pub paths: Arc<WandPaths>,
    pub wake: Wake,
    progress: Mutex<Progress>,
    /// Frames the pass decoded (tests: which spans it read).
    read: AtomicU64,
    /// The material ticks of every frame decoded, by the order they were read (tests).
    read_ticks: Mutex<Vec<i64>>,
}

impl WandFollow {
    pub fn set_config(&self, cfg: Option<Config>) {
        *self.cfg.lock().unwrap() = cfg;
        self.wake.notify();
    }

    pub fn progress(&self) -> Progress {
        *self.progress.lock().unwrap()
    }

    pub fn frames_read(&self) -> u64 {
        self.read.load(Ordering::Acquire)
    }

    /// The material ticks the pass decoded since `from` frames read (tests: what a re-lay reads).
    pub fn ticks_read_since(&self, from: u64) -> Vec<i64> {
        self.read_ticks.lock().unwrap().iter().skip(from as usize).copied().collect()
    }

    fn say(&self, p: Progress) {
        *self.progress.lock().unwrap() = p;
    }
}

/// One span to lay: its media, the source frames' material ticks in order, and what names the path.
struct Job {
    media: MediaId,
    ticks: Vec<i64>,
    key: u64,
    seed: kt_model::Seed,
    shape: MaskShape,
}

/// The source of a media for this pass: opened once, its identity and analysis size.
struct Opened {
    src: Box<dyn MediaSource>,
    ident: u64,
    analysis: Quality,
}

fn open(cfg: &Config, path: &str) -> Option<Opened> {
    let src = (cfg.open)(path)?;
    let ident = src.identity()?.key;
    let info = src.info();
    let (w, h) = kt_fx::wand::analysis_size(info.width, info.height);
    Some(Opened { src, ident, analysis: Quality { width: w, height: h } })
}

/// The material ticks of a span, from its reference outward.
fn span_ticks(s: &HalfSpan, step: i64) -> Vec<i64> {
    (0..s.len(step) as i64).map(|i| s.at + s.dir as i64 * i * step).collect()
}

/// The spans the store does not hold, for the root's following seeds.
fn missing(project: &kt_model::Project, step: i64, cfg: &Config, opened: &mut HashMap<MediaId, Option<Opened>>, paths: &WandPaths) -> Vec<Job> {
    let mut out = Vec::new();
    for c in project.clips.iter().filter(|c| c.kind == ClipKind::Video) {
        if c.fx.iter().any(|f| f.warps_time()) {
            continue;
        }
        let lists = c.masks.picture.iter().chain(c.masks.slots.iter().flatten());
        let wands: Vec<&kt_model::Mask> = lists.filter(|m| m.shape.is_wand()).collect();
        if wands.is_empty() {
            continue;
        }
        let Some(path) = project.media.iter().find(|m| m.id == c.media).map(|m| m.path.clone()) else { continue };
        let o = opened.entry(c.media).or_insert_with(|| open(cfg, &path));
        let Some(o) = o.as_ref() else { continue };
        let at = |t: Tick| kt_model::clip_material_at(c.source_in, c.start, c.duration, c.reversed, step, t).0;
        let (a, b) = (at(c.start), at(Tick((c.start.0 + c.duration.0 - 1).max(c.start.0))));
        let (lo, hi) = (a.min(b), a.max(b) + step);
        for m in wands {
            let (Some(facts), MaskShape::Wand { seeds, .. }) = (WandFacts::of(&m.shape), &m.shape) else { continue };
            for s in seeds {
                let Some(r) = refs(m, s) else { continue };
                for span in half_spans(s.id, &r, lo, hi, step) {
                    let key = path_key(o.ident, (o.analysis.width, o.analysis.height), &span, facts, step);
                    if paths.holds(key, span.len(step)) {
                        continue;
                    }
                    // the reference is where the seed was keyed: its position there starts the follow
                    let seed = kt_model::Seed { x: span.x, y: span.y, ..s.clone() };
                    out.push(Job { media: c.media, ticks: span_ticks(&span, step), key, seed, shape: m.shape.clone() });
                }
            }
        }
    }
    out
}

/// Frames read forward in blocks: a backward span reads each block ascending, then walks it back.
const BLOCK: usize = 32;

/// Lay one span. `false` — stopped (a stop, Play, a newer build): nothing is kept of it.
fn lay(f: &WandFollow, o: &mut Opened, job: &Job, keep_going: &dyn Fn() -> bool, done: &mut u64, of: u64) -> bool {
    let picture = |fr: kt_media::VideoFrame, t: i64| {
        let (w, h) = (fr.width, fr.height);
        WandPicture::new(w, h, Arc::new(fr.rgba.into_vec()), (job.key ^ t as u64) | 1)
    };
    let mut follow: Option<Follow> = None;
    let mut out: Vec<Sample> = Vec::with_capacity(job.ticks.len());
    let backward = job.ticks.len() > 1 && job.ticks[1] < job.ticks[0];
    let blocks: Vec<Vec<i64>> = if backward {
        job.ticks.chunks(BLOCK).map(|c| c.to_vec()).collect()
    } else {
        job.ticks.iter().map(|t| vec![*t]).collect()
    };
    for block in blocks {
        if !keep_going() {
            return false;
        }
        // read ascending, walked in the span's order
        let mut asc = block.clone();
        asc.sort_unstable();
        let mut frames: HashMap<i64, kt_media::VideoFrame> = HashMap::new();
        let keys: Vec<Tick> = asc.iter().map(|t| Tick(*t)).collect();
        // a span the source cannot read whole falls back to a frame at a time below
        let _ = o.src.read_video_span(&keys, Some(o.analysis), &mut |pts, fr| {
            frames.insert(pts.0, fr);
        });
        for t in &block {
            let fr = match frames.remove(t) {
                Some(fr) => fr,
                None => match o.src.read_video_frame(Tick(*t), Some(o.analysis)) {
                    Ok(fr) => fr,
                    Err(_) => return false,
                },
            };
            f.read.fetch_add(1, Ordering::AcqRel);
            f.read_ticks.lock().unwrap().push(*t);
            let pic = picture(fr, *t);
            let s = match follow.as_mut() {
                None => match Follow::start(&pic, &job.shape, &job.seed) {
                    Some(fl) => {
                        let first = fl.first();
                        follow = Some(fl);
                        first
                    }
                    // the seed's colour takes no region at its own key: it stands there, lost from the start
                    None => Sample { x: job.seed.x, y: job.seed.y, conf: 0.0, lost: true },
                },
                Some(fl) => fl.step(&pic),
            };
            out.push(s);
            *done += 1;
            f.say(Progress { done: *done, of, waiting_for_play: false });
        }
    }
    f.paths.put(job.key, out.into());
    true
}

/// The `wand-follow` thread.
pub(crate) fn run(f: Arc<WandFollow>, parts: PreviewParts, stop: Arc<AtomicBool>, me: kt_time::rest::Actor) {
    let _class = kt_time::sched::with_class(kt_time::sched::Class::Background);
    loop {
        let seen = f.wake.seen();
        if stop.load(Ordering::Acquire) {
            return;
        }
        let cfg = f.cfg.lock().unwrap().clone();
        let built = parts.builds.latest();
        let Some(cfg) = cfg.filter(|_| built.seq >= parts.builds.want_seq()) else {
            f.wake.park_since(&me, seen);
            me.working("a notify");
            continue;
        };
        let step = built.video.grid.frame_step().max(1);
        let mut opened: HashMap<MediaId, Option<Opened>> = HashMap::new();
        let jobs = missing(&built.project, step, &cfg, &mut opened, &f.paths);
        let of: u64 = jobs.iter().map(|j| j.ticks.len() as u64).sum();
        if jobs.is_empty() {
            f.say(Progress { done: 0, of: 0, waiting_for_play: false });
            drop(opened);
            f.wake.park_since(&me, seen);
            me.working("a notify");
            continue;
        }
        if parts.transport.is_playing() {
            // the wait is said (the H29 class): the row and the status line read it
            f.say(Progress { done: 0, of, waiting_for_play: true });
            drop(opened);
            f.wake.park_since(&me, seen);
            me.working("a notify");
            continue;
        }
        let seq = built.seq;
        let keep_going = || {
            !stop.load(Ordering::Acquire) && !parts.transport.is_playing() && parts.builds.want_seq() <= seq
        };
        let mut done = 0u64;
        f.say(Progress { done, of, waiting_for_play: false });
        for job in &jobs {
            let Some(Some(o)) = opened.get_mut(&job.media) else { continue };
            if !lay(&f, o, job, &keep_going, &mut done, of) {
                break;
            }
        }
        drop(opened);
        // a laid span changes what a frame shows: the preview composes again, as after a source's retune
        parts.content_moved();
    }
}
