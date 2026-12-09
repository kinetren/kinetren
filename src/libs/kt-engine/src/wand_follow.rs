//! The follow pass (wand-follow D4): the player's `wand-follow` thread lays the paths of following wand seeds that the
//! store does not hold, at rest, with a source of its own.
//!
//! - **Its own source** (invariant 5: not shared, no tempo promised, finite and cancellable): the host hands an opener
//!   (`Config::open`), the pass opens each media once per pass at the wand's analysis size and drops it after.
//! - **When**: parked with no clock; a published build, Play, pause or a stop wakes it. It runs while playing too (a path
//!   is a cache, and a loop region would never get one: the owner's 2026-12-06 rule, spec-engine's F1 on S3), its thread
//!   lowered (`prio::Want::Background`), the loop region's spans first, then the ones nearest the playhead. A newer
//!   build stops a span between frames only when it no longer wants the span's key (F2): an edit elsewhere lets it go
//!   on.
//! - **What**: the root's events with a wand on their picture or a slot, not warped (a warped event's seeds stand at
//!   their keys); every half-span whose key the store does not hold, laid by `kt_fx::wand_follow::Follow` frame by frame
//!   in the span's direction (a backward span reads blocks forward and walks them back).
//! - **An export** lays what its range needs before its first frame (`lay_for`, the same body on the export's thread),
//!   reporting it as its own phase; the `lane` keeps the two from laying one span twice.
//! - **Where it goes**: the shared `WandPaths`, which the preview's renderers read (`VideoRenderer::set_wand_paths`),
//!   and the project's cache folder (`paths/`, the folder's `Paths` tenant) when the source's identity is durable: a
//!   span the folder holds is read from there, never laid again.

use crate::player::{PreviewParts, Wake};
use crate::wand_paths::{HalfSpan, WandFacts, WandPaths, half_spans, material_range, path_key, refs};
use kt_fx::wand::WandPicture;
use kt_fx::wand_follow::{Follow, Sample};
use kt_media::cache_folder::Folder;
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
    /// The project's cache folder (kt-media `cache_folder::beside`); `None` keeps paths in memory only.
    pub root: Option<std::path::PathBuf>,
}

/// How far the pass is, for the mask row and the status line.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Progress {
    /// Frames laid, of the frames the missing spans hold, in the pass that runs or ran last (kept once nothing is
    /// missing: `done == of` is "laid").
    pub done: u64,
    pub of: u64,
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
    /// The material ticks of every frame decoded, by the order they were read, while `record` is on (tests).
    read_ticks: Mutex<Vec<i64>>,
    record: AtomicBool,
    /// Held while spans are laid: the player's pass and an export never lay at once (the pass only tries it).
    lane: Mutex<()>,
}

impl WandFollow {
    /// The host's opener; with none the pass lays nothing and the seeds stand at their keys (`WandPaths::is_active`).
    pub fn set_config(&self, cfg: Option<Config>) {
        self.paths.set_active(cfg.is_some());
        *self.cfg.lock().unwrap() = cfg;
        self.wake.notify();
    }

    /// The folder the paths are kept in (`Config::root`): `None` — no opener, or paths in memory only.
    pub fn folder(&self) -> Option<std::path::PathBuf> {
        self.cfg.lock().unwrap().as_ref().and_then(|c| c.root.clone())
    }

    pub fn progress(&self) -> Progress {
        *self.progress.lock().unwrap()
    }

    pub fn frames_read(&self) -> u64 {
        self.read.load(Ordering::Acquire)
    }

    /// Keep the material tick of every frame decoded from now on (tests: which spans a pass read, in which order).
    pub fn record_reads(&self, on: bool) {
        self.record.store(on, Ordering::Release);
    }

    /// The ticks recorded, from the `from`-th one (see `record_reads`).
    pub fn ticks_read_since(&self, from: usize) -> Vec<i64> {
        self.read_ticks.lock().unwrap().iter().skip(from).copied().collect()
    }

    /// How many ticks were recorded.
    pub fn ticks_recorded(&self) -> usize {
        self.read_ticks.lock().unwrap().len()
    }

    fn say(&self, p: Progress) {
        *self.progress.lock().unwrap() = p;
    }

    /// The spans `project` lacks, with the sources opened for them.
    fn find(&self, project: &kt_model::Project, range: Option<(Tick, Tick)>, step: i64, cfg: &Config) -> Found {
        let mut opened: HashMap<MediaId, Option<Opened>> = HashMap::new();
        let folder = cfg.root.as_deref().and_then(|r| Folder::open(r).ok());
        let jobs = missing(project, range, step, cfg, &mut opened, &self.paths, folder.as_deref());
        Found { jobs, opened, folder }
    }

    /// Lay what was found, in order; `on(done, of)` after each frame. `false` — stopped with spans left.
    fn lay_found(&self, mut found: Found, keep_going: &dyn Fn(u64) -> bool, on: &mut dyn FnMut(u64, u64)) -> bool {
        let of: u64 = found.jobs.iter().map(|j| j.ticks.len() as u64).sum();
        let mut done = 0u64;
        on(done, of);
        for job in &found.jobs {
            let Some(Some(o)) = found.opened.get_mut(&job.media) else { continue };
            if !lay(self, o, job, found.folder.as_deref(), keep_going, &mut done, of, on) {
                return false;
            }
        }
        true
    }

    /// Lay every span `project` lacks for the events `range` touches (all with `None`) on the caller's thread, the pass's
    /// own body (an export, before its first frame: the frames it writes equal a render after the pass). `on(done, of)`
    /// after each frame; with no opener nothing is laid (the seeds stand at their keys, as in the preview). `false` —
    /// `keep_going` stopped it with spans left.
    pub fn lay_for(
        &self,
        project: &kt_model::Project,
        range: Option<(Tick, Tick)>,
        step: i64,
        keep_going: &dyn Fn() -> bool,
        on: &mut dyn FnMut(u64, u64),
    ) -> bool {
        let Some(cfg) = self.cfg.lock().unwrap().clone() else { return true };
        let lane = self.lane.lock().unwrap();
        let found = self.find(project, range, step.max(1), &cfg);
        let all = found.jobs.is_empty()
            || self.lay_found(found, &|_| keep_going(), &mut |done, of| {
                self.say(Progress { done, of });
                on(done, of);
            });
        drop(lane);
        // the player's pass parked on the lane: what is left (another build's spans) is its again
        self.wake.notify();
        all
    }
}

/// What a pass found to lay.
struct Found {
    jobs: Vec<Job>,
    opened: HashMap<MediaId, Option<Opened>>,
    folder: Option<Arc<Folder>>,
}

/// One span to lay: its media, the source frames' material ticks in order, and what names the path.
struct Job {
    media: MediaId,
    ticks: Vec<i64>,
    key: u64,
    seed: kt_model::Seed,
    shape: MaskShape,
    durable: bool,
    /// The timeline ticks the span's frames show, `[first, last]`: the order of the pass.
    tl: (i64, i64),
}

/// The source of a media for this pass: opened once, its identity and analysis size.
struct Opened {
    src: Box<dyn MediaSource>,
    ident: u64,
    /// The identity outlives the process: its paths may go to disk.
    durable: bool,
    analysis: Quality,
}

fn open(cfg: &Config, path: &str) -> Option<Opened> {
    let src = (cfg.open)(path)?;
    let id = src.identity()?;
    let info = src.info();
    let (w, h) = kt_fx::wand::analysis_size(info.width, info.height);
    Some(Opened { src, ident: id.key, durable: id.durable, analysis: Quality { width: w, height: h } })
}

// ---- the disk tier -------------------------------------------------------------------------------------------------

const KIND: &[u8; 4] = b"WPTH";
/// The entry's layout; the follow itself is in the key (`FOLLOW_REV`).
const FORMAT: u32 = 1;
const SAMPLE_BYTES: usize = 25;

fn rel(key: u64) -> String {
    format!("paths/{key:016x}.wp")
}

fn encode(p: &[Sample]) -> Vec<u8> {
    let mut b = Vec::with_capacity(p.len() * SAMPLE_BYTES);
    for s in p {
        b.extend_from_slice(&s.x.to_le_bytes());
        b.extend_from_slice(&s.y.to_le_bytes());
        b.extend_from_slice(&s.conf.to_le_bytes());
        b.push(s.lost as u8);
    }
    b
}

fn decode(b: &[u8]) -> Option<Vec<Sample>> {
    if !b.len().is_multiple_of(SAMPLE_BYTES) {
        return None;
    }
    let f = |c: &[u8]| f64::from_le_bytes(c.try_into().unwrap());
    Some(b.chunks_exact(SAMPLE_BYTES).map(|c| Sample { x: f(&c[0..8]), y: f(&c[8..16]), conf: f(&c[16..24]), lost: c[24] != 0 }).collect())
}

/// The path of `key` from the folder into the store, when the folder holds one at least `len` long.
fn restore(folder: &Folder, paths: &WandPaths, key: u64, len: usize) -> bool {
    let Some(p) = folder.read(&rel(key), KIND, FORMAT).and_then(|b| decode(&b)) else { return false };
    if p.len() < len {
        return false;
    }
    paths.put(key, p.into());
    true
}

/// The material ticks of a span, from its reference outward.
fn span_ticks(s: &HalfSpan, step: i64) -> Vec<i64> {
    (0..s.len(step) as i64).map(|i| s.at + s.dir as i64 * i * step).collect()
}

/// A source's name and analysis size: what a span's key takes from it.
type Ident = (u64, (u32, u32));

/// Every half-span of the root's following seeds (of the events `range` touches, all with `None`), with its key, the
/// event and the wand. `ident` names a media's source, `None` — its seeds are not laid. The pass's `missing` and the
/// keys a newer build wants (`span_keys`) walk the same spans.
fn for_spans(
    project: &kt_model::Project,
    range: Option<(Tick, Tick)>,
    step: i64,
    mut ident: impl FnMut(MediaId, &str) -> Option<Ident>,
    mut visit: impl FnMut(&kt_model::ClipEvent, &kt_model::Mask, &kt_model::Seed, &HalfSpan, u64),
) {
    let touched = |c: &kt_model::ClipEvent| range.is_none_or(|(a, b)| c.start < b && a < c.start + c.duration);
    for c in project.clips.iter().filter(|c| c.kind == ClipKind::Video && touched(c)) {
        if c.fx.iter().any(|f| f.warps_time()) {
            continue;
        }
        let lists = c.masks.picture.iter().chain(c.masks.slots.iter().flatten());
        let wands: Vec<&kt_model::Mask> = lists.filter(|m| m.shape.is_wand()).collect();
        if wands.is_empty() {
            continue;
        }
        // the source's single home (`Project::source`, t426b): a composition's instance has no file to follow a wand in
        let Some(kt_model::Source::File(m)) = project.source(c.media) else { continue };
        let path = m.path.clone();
        let Some((id, size)) = ident(c.media, &path) else { continue };
        let (lo, hi) = material_range(c.source_in, c.start, c.duration, c.reversed, step);
        for m in wands {
            let (Some(facts), MaskShape::Wand { seeds, .. }) = (WandFacts::of(&m.shape), &m.shape) else { continue };
            for s in seeds {
                let Some(r) = refs(m, s) else { continue };
                for span in half_spans(s.id, &r, lo, hi, step) {
                    visit(c, m, s, &span, path_key(id, size, &span, facts, step));
                }
            }
        }
    }
}

/// The timeline tick a material tick of `c` shows (an event with no warp: `clip_material_at` inverted).
fn timeline_of(c: &kt_model::ClipEvent, step: i64, m: i64) -> i64 {
    if c.reversed { c.start.0 + c.source_in.0 + c.duration.0 - step - m } else { c.start.0 + m - c.source_in.0 }
}

/// The spans the store does not hold, for the root's following seeds; with `range`, of the events it touches.
#[allow(clippy::too_many_arguments)]
fn missing(
    project: &kt_model::Project,
    range: Option<(Tick, Tick)>,
    step: i64,
    cfg: &Config,
    opened: &mut HashMap<MediaId, Option<Opened>>,
    paths: &WandPaths,
    folder: Option<&Folder>,
) -> Vec<Job> {
    let mut found = Vec::new();
    let ident = |id: MediaId, path: &str| {
        let o = opened.entry(id).or_insert_with(|| open(cfg, path)).as_ref()?;
        Some((o.ident, (o.analysis.width, o.analysis.height)))
    };
    for_spans(project, range, step, ident, |c, m, s, span, key| {
        let tl = (timeline_of(c, step, span.at), timeline_of(c, step, span.end));
        // the reference is where the seed was keyed: its position there starts the follow
        let seed = kt_model::Seed { x: span.x, y: span.y, ..*s };
        let job = Job { media: c.media, ticks: span_ticks(span, step), key, seed, shape: m.shape.clone(), durable: false, tl: (tl.0.min(tl.1), tl.0.max(tl.1)) };
        found.push(job);
    });
    found.retain_mut(|job| {
        let Some(Some(o)) = opened.get(&job.media) else { return false };
        job.durable = o.durable;
        let len = job.ticks.len();
        !(paths.holds(job.key, len) || o.durable && folder.is_some_and(|f| restore(f, paths, job.key, len)))
    });
    found
}

/// The keys of every span `project` wants, for the media `idents` names (a source not opened by the pass has no span
/// being laid, so it is not asked).
fn span_keys(project: &kt_model::Project, step: i64, idents: &HashMap<MediaId, Ident>) -> std::collections::HashSet<u64> {
    let mut keys = std::collections::HashSet::new();
    for_spans(project, None, step, |id, _| idents.get(&id).copied(), |_, _, _, _, key| {
        keys.insert(key);
    });
    keys
}

/// The order of a pass (spec-engine's F1 on S3): the spans the loop region shows first, then by their distance from the
/// playhead — the frames the person is looking at are laid in the play's first seconds.
fn order(jobs: &mut [Job], playhead: i64, region: Option<(i64, i64)>) {
    let rank = |j: &Job| {
        let inside = region.is_some_and(|(a, b)| j.tl.0 < b && a <= j.tl.1);
        let far = if playhead < j.tl.0 { j.tl.0 - playhead } else { (playhead - j.tl.1).max(0) };
        (!inside, far)
    };
    jobs.sort_by_key(rank);
}

/// Frames read forward in blocks: a backward span reads each block ascending, then walks it back.
const BLOCK: usize = 32;

/// Lay one span. `false` — stopped (a stop, a cancel, a newer build that no longer wants its key): nothing is kept of it.
#[allow(clippy::too_many_arguments)]
fn lay(
    f: &WandFollow,
    o: &mut Opened,
    job: &Job,
    folder: Option<&Folder>,
    keep_going: &dyn Fn(u64) -> bool,
    done: &mut u64,
    of: u64,
    on: &mut dyn FnMut(u64, u64),
) -> bool {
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
        if !keep_going(job.key) {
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
            if f.record.load(Ordering::Acquire) {
                f.read_ticks.lock().unwrap().push(*t);
            }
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
            on(*done, of);
        }
    }
    if job.durable && let Some(folder) = folder {
        // no room is "not kept": the span is laid again by the next process
        let _ = kt_media::cache_folder::job(|| folder.write(&rel(job.key), KIND, FORMAT, &encode(&out)));
    }
    f.paths.put(job.key, out.into());
    true
}

/// The `wand-follow` thread.
pub(crate) fn run(f: Arc<WandFollow>, parts: PreviewParts, stop: Arc<AtomicBool>, me: kt_time::rest::Actor) {
    let _class = kt_time::sched::with_class(kt_time::sched::Class::Background);
    // a leaf of the program's that runs while playing (F1 on S3): the decoders it opens inherit the lowered priority,
    // and they are its own (invariant 5)
    let _ = kt_time::prio::ask(kt_time::prio::Want::Background);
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
        // an export lays on its own thread: it wakes this one when it is done
        let Ok(lane) = f.lane.try_lock() else {
            f.wake.park_since(&me, seen);
            me.working("a notify");
            continue;
        };
        let step = built.video.grid.frame_step().max(1);
        let mut found = f.find(&built.project, None, step, &cfg);
        if found.jobs.is_empty() {
            // everything is laid: the last pass's count stays (the row reads it as finished)
            drop((found, lane));
            f.wake.park_since(&me, seen);
            me.working("a notify");
            continue;
        }
        let region = parts.loop_region.lock().unwrap().map(|(a, b)| (Tick::from_audio_frames(a).0, Tick::from_audio_frames(b).0));
        order(&mut found.jobs, parts.transport.playhead().0, region);
        // F2 on S3: a newer build stops a span only when it no longer wants the span's key
        let idents: HashMap<MediaId, Ident> =
            found.opened.iter().filter_map(|(m, o)| o.as_ref().map(|o| (*m, (o.ident, (o.analysis.width, o.analysis.height))))).collect();
        let wanted = std::cell::RefCell::new((built.seq, None::<std::collections::HashSet<u64>>));
        let keep_going = |key: u64| {
            if stop.load(Ordering::Acquire) {
                return false;
            }
            let latest = parts.builds.latest();
            let mut w = wanted.borrow_mut();
            if latest.seq != w.0 {
                let step = latest.video.grid.frame_step().max(1);
                *w = (latest.seq, Some(span_keys(&latest.project, step, &idents)));
            }
            w.1.as_ref().is_none_or(|keys| keys.contains(&key))
        };
        f.lay_found(found, &keep_going, &mut |done, of| f.say(Progress { done, of }));
        drop(lane);
        // a laid span changes what a frame shows: the preview composes again, as after a source's retune
        parts.content_moved();
    }
}
