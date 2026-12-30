//! The follow pass (wand-follow D4): the player's `wand-follow` thread lays the paths of following wand seeds that the
//! store does not hold, at rest, with a source of its own.
//!
//! - **Its own source** (invariant 5: not shared, no tempo promised, finite and cancellable): the host hands an opener
//!   (`Config::open`), the pass opens each media once per look at the wand's analysis size and drops it after; a
//!   composition's picture is composed by an executor of its own (`Config::executor`, D9.1).
//! - **When**: parked with no clock; a published build, Play, pause or a stop wakes it. It runs while playing too (a path
//!   is a cache, and a loop region would never get one: the owner's 2026-12-06 rule, spec-engine's F1 on S3), its thread
//!   lowered (`prio::Want::Background`), the loop region's spans first, then the ones nearest the playhead. A newer
//!   build stops a span between frames only when it no longer wants the span's key (F2): an edit elsewhere lets it go
//!   on.
//! - **What**: every event with a following wand — the root's, and those of the compositions its instances show (D9.1) —
//!   by the frames it shows: a file's, and under a time-stretch effect the source's at the mapped ticks (D9.3); a
//!   composition instance's by its composed picture, on the composition's own time (D9.2). Every half-span whose key the
//!   store does not hold, laid by `kt_fx::wand_follow::Follow` frame by frame in the span's direction (a backward span
//!   reads blocks forward and walks them back; a composed picture is asked one frame at a time). A span whose frame the
//!   source does not give is not asked again while the build stands: a look that finds it would ask as fast as it can.
//! - **An export** lays what its range needs before its first frame (`lay_for`, the same body on the export's thread),
//!   reporting it as its own phase; the `lane` keeps the two from laying one span twice.
//! - **Where it goes**: the shared `WandPaths`, which the preview's renderers read (`VideoRenderer::set_wand_paths`),
//!   and the project's cache folder (`paths/`, the folder's `Paths` tenant) when the source's identity is durable: a
//!   span the folder holds is read from there, never laid again.

use crate::player::{PreviewParts, Wake};
use crate::video::VideoRenderer;
use crate::wand_paths::{HalfSpan, Instance, WandFacts, WandPaths, half_spans, material_range, path_key, path_key_core, refs};
use kt_fx::wand::WandPicture;
use kt_fx::wand_follow::{Follow, Sample};
use kt_media::cache_folder::Folder;
use kt_media::{MediaSource, Quality};
use kt_model::{ClipEvent, ClipId, ClipKind, MaskShape, MediaId, Override, Project};
use kt_time::Tick;
use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

/// Opens a media's source for the pass by its path (the host's: the engine core opens no file).
pub type Open = Arc<dyn Fn(&str) -> Option<Box<dyn MediaSource>> + Send + Sync>;

/// Gives the executor that composes a composition's picture for the pass (kt-gpu's `wand_engine`, D9.1). Asked by a look
/// that has a composition's span to lay and by none other, so a project without a following wand on a composition opens
/// no engine.
pub type Executor = Arc<dyn Fn() -> Option<Arc<dyn crate::VideoGpuExec>> + Send + Sync>;

/// What the host gives the pass.
#[derive(Clone)]
pub struct Config {
    pub open: Open,
    /// The project's cache folder (kt-media `cache_folder::beside`); `None` keeps paths in memory only.
    pub root: Option<std::path::PathBuf>,
    /// The executor of a composition's picture (D9.1); `None` — an instance's wand is not followed, and its row says so.
    pub executor: Option<Executor>,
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
    /// A mask gesture of a wand is open (wand-rework D4): the pass starts no look while it stands, and its end
    /// clears it with a wake, so the exact key lays once. (W2 red-first: stored and read by nothing until the
    /// gate lands with the cure.)
    gesture: AtomicBool,
    /// Frames the pass decoded or composed (tests: which spans it read).
    read: AtomicU64,
    /// The material ticks of every frame decoded, by the order they were read, while `record` is on (tests).
    read_ticks: Mutex<Vec<i64>>,
    record: AtomicBool,
    /// Held while spans are laid: the player's pass and an export never lay at once (the pass only tries it).
    lane: Mutex<()>,
    /// The sources the pass opened, by media: what the row's and the preview's questions key the paths with (they
    /// open no source of their own).
    idents: Mutex<HashMap<MediaId, Ident>>,
    /// What each wand's row says, as the pass found it after its last look (`publish`).
    states: Mutex<HashMap<MaskAt, MaskState>>,
    /// The lost runs of every wand, as the pass found them after its last look (`publish`): `state_at_frame`
    /// names the run the frame on screen stands in (wand-rework D8, task 1.5).
    runs: Mutex<HashMap<MaskAt, Vec<LostRun>>>,
    /// The spans the pass could not lay for the build it looks at: a frame the source did not give. Cleared when the
    /// build moves — until then the pass parks instead of asking again.
    gave_up: Mutex<HashMap<u64, GaveUp>>,
}

/// A wand in the project: its event, the list (`None` the picture's, `Some(i)` the effect slot's) and its id.
pub type MaskAt = (ClipId, Option<usize>, kt_model::MaskId);

/// Why the pass does not follow a wand (wand-follow D8.4): its row greys the switch and says this.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unfollowed {
    /// The event is a composition's instance, and a file inside it cannot be opened: there is no picture to follow in.
    Composition,
    /// The event is a composition's instance, and this place has no executor to compose its picture.
    Executor,
}

/// What a wand's row says of its following seeds (wand-follow D5).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MaskState {
    /// The pass does not follow this wand, and why; `laid` and `lost_at` say nothing then.
    pub unfollowed: Option<Unfollowed>,
    /// Every span of its seeds is laid.
    pub laid: bool,
    /// The first timeline frame where a seed is lost by TRACKING (the earliest of every span's first lost frame,
    /// walked from its reference): the row says it in the error style, a click goes there.
    pub lost_at: Option<Tick>,
    /// The earliest frame a span of its seeds was STOPPED at — the source cut the span short (wand-rework D8,
    /// task 1.5): `lost_at` keeps the tracking losses, this the cuts, so the mixed case names each cause with its
    /// own time, hover and click. (Red first: set by nothing until the pass wires it.)
    pub stopped_at: Option<Tick>,
    /// A span of its seeds the pass gave up in this build — the source cuts it short: the span is laid to its cut
    /// and asked no more until the build moves. The row's word is "Stopped at …" (found-defects 1265).
    pub given_up: bool,
}

/// A run of lost frames of one wand's spans (wand-rework D8, task 1.5): `state_at_frame` names the run the frame
/// on screen stands in — its `start` is the row's and the line's click-to time then; the row's standing word
/// keeps the earliest.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LostRun {
    /// The run's first lost frame (the timeline tick, the earlier of the span's two ends).
    pub start: Tick,
    /// The run's last lost frame.
    pub end: Tick,
    /// The run comes from a span the source cut short: the word over it is Stopped, not Lost.
    pub stopped: bool,
}

/// One following seed's path over the event, for the paused preview: each frame's timeline tick and sample, and the
/// timeline ticks of its reference frames.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SeedPath {
    pub seed: u32,
    pub frames: Vec<(Tick, Sample)>,
    pub refs: Vec<Tick>,
}

impl WandFollow {
    /// The host's opener; with none the pass lays nothing and the seeds stand at their keys (`WandPaths::is_active`).
    pub fn set_config(&self, cfg: Option<Config>) {
        self.paths.set_active(cfg.is_some());
        *self.cfg.lock().unwrap() = cfg;
        self.wake.notify();
    }

    /// Whether a mask gesture of a wand is open (wand-rework D4, door b): while it stands the pass starts no
    /// look — a build published inside a drag re-keys the spans and would lay them per tick; the gesture's end
    /// clears it and wakes the pass once, and the exact key lays there.
    pub fn set_gesture(&self, open: bool) {
        // the notify rides the true->false edge only: a release egui reports as a pointer-gone cancel may clear
        // the gate per frame (the UI's safety net calls this when no drag is held), and the parked pass must not
        // wake for a no-op
        let was = self.gesture.swap(open, Ordering::AcqRel);
        self.paths.set_gesture(open);
        if was && !open {
            self.wake.notify();
        }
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

    /// The row's state of a wand, as the pass found it last; `None` — no following seed of it was looked at.
    pub fn mask_state(&self, at: MaskAt) -> Option<MaskState> {
        self.states.lock().unwrap().get(&at).copied()
    }

    /// The published states of ALL the looked-at wands, ONE snapshot per repaint (wand-follow D10, tasks 4.2/4.4/4.5):
    /// the interface's walk — Loading's word, the corner line's stack, the bell's watch — asks this and not a lock per
    /// wand; the pass replaces the whole map at each look, so a reader never sees a half-looked project.
    pub fn states(&self) -> Vec<(MaskAt, MaskState)> {
        self.states.lock().unwrap().iter().map(|(k, v)| (*k, *v)).collect()
    }

    /// The run of lost frames that contains the timeline tick `tick` (wand-rework D8, task 1.5): `Some` — the run
    /// (its `start` is the click-to time when the frame on screen stands in it), `None` — the frame on screen is
    /// fine. One lookup on what the pass published; the row's standing word keeps the earliest.
    pub fn state_at_frame(&self, at: MaskAt, tick: Tick) -> Option<LostRun> {
        self.runs
            .lock()
            .unwrap()
            .get(&at)?
            .iter()
            .copied()
            .find(|r| r.start <= tick && tick <= r.end)
    }

    /// The wand's published lost runs (the chip's and the line's diagnostics read the count).
    pub fn lost_runs(&self, at: MaskAt) -> Vec<LostRun> {
        self.runs.lock().unwrap().get(&at).cloned().unwrap_or_default()
    }

    /// The paths the store knows of the following seeds of the wand `at`, over its event (a span not laid yet gives no
    /// frame). Reads only what the pass opened: a source it never opened gives nothing. For the paused preview, once
    /// per revision (no source is opened, no frame decoded). An event inside a composition: its frames' ticks are the
    /// root's, through the instance that shows it.
    pub fn seed_paths(&self, project: &Project, step: i64, at: MaskAt) -> Vec<SeedPath> {
        let step = step.max(1);
        let mut out: Vec<SeedPath> = Vec::new();
        kt_model::with_sequence_index(project, || {
            crate::video::revisions_scope(|| {
                for o in owners(project, None, step).iter().filter(|o| o.c.id == at.0) {
                    let Some((ident, analysis)) = self.known(project, o) else { continue };
                    let (lo, hi) = window(&o.c, o.step);
                    let mut to_root = ToRoot::new(o, step);
                    for (slot, m) in wands_of(&o.c) {
                        if slot != at.1 || m.id != at.2 {
                            continue;
                        }
                        for (facts, s, span) in spans_of(o, m, lo, hi, step) {
                            let i = match out.iter().position(|p| p.seed == s.id) {
                                Some(i) => i,
                                None => {
                                    out.push(SeedPath { seed: s.id, ..Default::default() });
                                    out.len() - 1
                                }
                            };
                            let p = &mut out[i];
                            let key = path_key(ident, analysis, &span, facts, o.step);
                            let r = Tick(to_root.root(span.at));
                            if !p.refs.contains(&r) {
                                p.refs.push(r);
                            }
                            if let Some(path) = self.paths.get(key) {
                                for (t, smp) in span_ticks(&span, o.step).into_iter().zip(path.iter()) {
                                    p.frames.push((Tick(to_root.root(t)), *smp));
                                }
                            }
                        }
                    }
                }
            })
        });
        for p in &mut out {
            p.frames.sort_by_key(|(t, _)| t.0);
            p.frames.dedup_by_key(|(t, _)| t.0);
            p.refs.sort_unstable();
        }
        out
    }

    /// What names `o`'s paths from what the pass opened before (nothing is opened here): a file's identity and analysis
    /// size; a composition's identity and the analysis size of its raster, when every source it reads is known.
    fn known(&self, project: &Project, o: &Owner) -> Option<(u64, (u32, u32))> {
        match project.source(o.c.media) {
            Some(kt_model::Source::File(_)) => self.idents.lock().unwrap().get(&o.c.media).copied(),
            Some(kt_model::Source::Seq(_)) => {
                let idents = self.idents.lock().unwrap();
                let mut of = |m: MediaId, _: &str| idents.get(&m).map(|i| (i.0, true));
                let (ident, _) = composition_ident(project, o.c.media, &o.c.overrides, &mut of)?;
                Some((ident, reel_analysis(project, o.c.media)))
            }
            None => None,
        }
    }

    /// The keys of every span `project` wants, for the owners the pass can name; `None` — one it cannot (a source it
    /// did not open), and then no span is stopped for that build: what cannot be named is wanted.
    fn wanted_keys(&self, project: &Project, step: i64) -> Option<HashSet<u64>> {
        kt_model::with_sequence_index(project, || {
            crate::video::revisions_scope(|| {
                let mut keys = HashSet::new();
                for o in &owners(project, None, step) {
                    if wands_of(&o.c).is_empty() {
                        continue;
                    }
                    let (ident, analysis) = self.known(project, o)?;
                    let (lo, hi) = window(&o.c, o.step);
                    for (_, m) in wands_of(&o.c) {
                        for (facts, _, span) in spans_of(o, m, lo, hi, step) {
                            keys.insert(path_key(ident, analysis, &span, facts, o.step));
                        }
                    }
                }
                Some(keys)
            })
        })
    }

    /// Keep what a look found: each wand's row state, and what names each composition's paths (the reader asks it).
    /// `true` — a state moved.
    fn publish(&self, found: &Found<'_>) -> bool {
        self.paths.set_instances(found.instances.clone());
        let mut cur = self.states.lock().unwrap();
        let moved = *cur != found.states;
        *cur = found.states.clone();
        *self.runs.lock().unwrap() = found.runs.clone();
        moved
    }

    fn say(&self, p: Progress) {
        *self.progress.lock().unwrap() = p;
    }

    fn keep_idents(&self, opened: &HashMap<MediaId, Option<Opened>>) {
        let mut idents = self.idents.lock().unwrap();
        for (m, o) in opened {
            if let Some(o) = o {
                idents.insert(*m, (o.ident, (o.analysis.width, o.analysis.height)));
            }
        }
    }

    /// One look at `project`: every event with a wand (`owners`), its sources opened, the spans the store and the folder
    /// do not hold and `skip` does not bar, what each row says and what names each composition — the same walk for the
    /// pass and for an export.
    fn look<'a>(&self, project: &'a Project, range: Option<(Tick, Tick)>, step: i64, cfg: &Config, skip: &HashMap<u64, GaveUp>) -> Found<'a> {
        let step = step.max(1);
        kt_model::with_sequence_index(project, || {
            crate::video::revisions_scope(|| {
                let owners = owners(project, range, step);
                // the look opens the files of the events with a wand, and those of the compositions they are (their identities name the paths)
                let mut opened: HashMap<MediaId, Option<Opened>> = HashMap::new();
                {
                    let mut of = |m: MediaId, path: &str| {
                        opened.entry(m).or_insert_with(|| open(cfg, path)).as_ref().map(|o| (o.ident, o.durable))
                    };
                    for o in &owners {
                        match project.source(o.c.media) {
                            Some(kt_model::Source::File(f)) => {
                                of(o.c.media, &f.path);
                            }
                            // whether it can be named is decided below, by `named`
                            Some(kt_model::Source::Seq(_)) => {
                                let _ = composition_ident(project, o.c.media, &o.c.overrides, &mut of);
                            }
                            None => {}
                        }
                    }
                }
                self.keep_idents(&opened);
                let folder = cfg.root.as_deref().and_then(|r| Folder::open(r).ok());
                let mut found = Found { project, jobs: Vec::new(), opened, folder, executor: None, states: HashMap::new(), runs: HashMap::new(), instances: HashMap::new() };
                // the jobs by key: two events of one file hold one span each — the longer is laid, the shorter reads it
                let mut jobs_at: HashMap<u64, usize> = HashMap::new();
                let mut to_compose: HashSet<u64> = HashSet::new();
                for o in &owners {
                    let wands = wands_of(&o.c);
                    if wands.is_empty() {
                        continue;
                    }
                    let reel = matches!(project.source(o.c.media), Some(kt_model::Source::Seq(_)));
                    let content = reel.then(|| crate::video::instance_content(project, o.c.media, &o.c.overrides));
                    let any_follows = wands.iter().any(|(_, m)| follows(m));
                    let Some((ident, analysis, durable)) = named(project, o, &found.opened) else {
                        // a composition with a file inside the pass cannot open: its wands say so (D8.4, rule 33); a file
                        // the project does not hold, or without an identity, says nothing
                        if let Some(content) = content {
                            found.instances.insert(content, Instance::Unfollowed);
                            for (slot, m) in &wands {
                                found.states.insert((o.c.id, *slot, m.id), off(Unfollowed::Composition));
                            }
                        }
                        continue;
                    };
                    if let Some(content) = content.filter(|_| any_follows) {
                        found.instances.insert(content, Instance::Followed { ident, analysis });
                    }
                    let (lo, hi) = window(&o.c, o.step);
                    let mut to_root = ToRoot::new(o, step);
                    for (slot, m) in &wands {
                        for (facts, s, span) in spans_of(o, m, lo, hi, step) {
                            let key = path_key(ident, analysis, &span, facts, o.step);
                            let len = span.len(o.step);
                            let core = path_key_core(ident, analysis, &span, o.step);
                            let mut held = self.paths.holds(key, len);
                            if !held
                                && durable
                                && found.folder.as_deref().is_some_and(|f| restore(f, &self.paths, key, len))
                            {
                                self.paths.index(core, key);
                                held = self.paths.holds(key, len);
                            }
                            // the pass's gave-up copy: the source cut this span short, so the store
                            // alone may not hold it (the memo's bytes drop it) — a look puts the
                            // copy back, and the span is asked no more while the build stands
                            if !held
                                && let Some(g) = skip.get(&key)
                            {
                                self.paths.put(key, g.samples.clone().into());
                                held = self.paths.holds(key, len);
                            }
                            let stopped = skip.contains_key(&key);
                            let cut_idx = skip.get(&key).map(|g| g.cut);
                            let held_path = held.then(|| self.paths.get(key)).flatten();
                            let st = found.states.entry((o.c.id, *slot, m.id)).or_insert(MaskState { laid: true, ..Default::default() });
                            // a key of the gave-up set is "known and stopped": laid, given_up, and stopped_at = the
                            // cut — the cut's time is the STOP's, never the tracking loss's (wand-rework D8)
                            st.given_up |= stopped;
                            if !held {
                                st.laid = false;
                            } else if let Some(p) = held_path {
                                // the span's lost runs (wand-rework D8, task 1.5): maximal runs of lost samples
                                // mapped to the timeline. A gave-up span's FILL (from `cut_idx` on) is the STOP's
                                // run; the losses of its laid part stay the tracking loss's
                                let mut tick = |i: usize| Tick(to_root.root(span.at + span.dir as i64 * i as i64 * o.step));
                                let cut = if stopped { cut_idx } else { None };
                                let mut idx_runs: Vec<(usize, usize)> = Vec::new();
                                let mut run: Option<(usize, usize)> = None;
                                for (i, smp) in p.iter().enumerate() {
                                    match (run, smp.lost) {
                                        (None, true) => run = Some((i, i)),
                                        (Some((a, _)), true) => run = Some((a, i)),
                                        (Some((a, b)), false) => {
                                            idx_runs.push((a, b));
                                            run = None;
                                        }
                                        (None, false) => {}
                                    }
                                }
                                if let Some((a, b)) = run {
                                    idx_runs.push((a, b));
                                }
                                let mut runs_here: Vec<LostRun> = Vec::new();
                                for (a, b) in idx_runs {
                                    let mut emit = |a: usize, b: usize, is_stop: bool| {
                                        if a > b {
                                            return;
                                        }
                                        let (t0, t1) = (tick(a), tick(b));
                                        runs_here.push(LostRun { start: Tick(t0.0.min(t1.0)), end: Tick(t0.0.max(t1.0)), stopped: is_stop });
                                    };
                                    match cut {
                                        Some(c) if b >= c => {
                                            // the laid part exists only from `a` to before the cut; a cut at
                                            // the span's first read (cut = a = 0) has NO laid part at all — an
                                            // empty emit would be a one-frame run at the cut's own tick, the
                                            // stop's frame said as a tracking loss (the review of W3, MF-2)
                                            if a < c {
                                                emit(a, c.saturating_sub(1), false);
                                            }
                                            emit(c.max(a), b, true);
                                        }
                                        _ => emit(a, b, false),
                                    }
                                }
                                if !runs_here.is_empty() {
                                    found.runs.entry((o.c.id, *slot, m.id)).or_default().extend(runs_here);
                                }
                                // the cause's own time: a tracking loss from the span's first lost sample (a
                                // gave-up span: within its laid part), the stop from the fill's first frame
                                match cut {
                                    Some(c) => {
                                        let t = tick(c);
                                        st.stopped_at = Some(st.stopped_at.map_or(t, |a| a.min(t)));
                                        if let Some(i) = p.iter().take(c).position(|smp| smp.lost) {
                                            let t = tick(i);
                                            st.lost_at = Some(st.lost_at.map_or(t, |a| a.min(t)));
                                        }
                                    }
                                    None => {
                                        if let Some(i) = p.iter().position(|smp| smp.lost) {
                                            let t = tick(i);
                                            st.lost_at = Some(st.lost_at.map_or(t, |a| a.min(t)));
                                        }
                                    }
                                }
                            }
                            if !held && !skip.contains_key(&key) {
                                let tl = (to_root.root(span.at), to_root.root(span.end));
                                if reel {
                                    to_compose.insert(content.unwrap_or_default());
                                }
                                let job = Job {
                                    frames: if reel { Frames::Reel { clip: o.c.id, analysis } } else { Frames::File(o.c.media) },
                                    ticks: span_ticks(&span, o.step),
                                    key,
                                    core: path_key_core(ident, analysis, &span, o.step),
                                    seed: kt_model::Seed { x: span.x, y: span.y, ..s },
                                    shape: m.shape.clone(),
                                    durable,
                                    tl: (tl.0.min(tl.1), tl.0.max(tl.1)),
                                };
                                match jobs_at.get(&key) {
                                    Some(&i) => {
                                        if found.jobs[i].ticks.len() < job.ticks.len() {
                                            found.jobs[i] = job;
                                        }
                                    }
                                    None => {
                                        jobs_at.insert(key, found.jobs.len());
                                        found.jobs.push(job);
                                    }
                                }
                            }
                        }
                    }
                }
                // a composition's span is laid on an executor's picture; with none its wands are not followed and say so
                if !to_compose.is_empty() {
                    found.executor = cfg.executor.as_ref().and_then(|give| give());
                    if found.executor.is_none() {
                        found.jobs.retain(|j| !matches!(j.frames, Frames::Reel { .. }));
                        for content in &to_compose {
                            found.instances.insert(*content, Instance::Unfollowed);
                        }
                        for o in &owners {
                            if content_of(project, o).is_some_and(|c| to_compose.contains(&c)) {
                                for (slot, m) in wands_of(&o.c) {
                                    found.states.insert((o.c.id, slot, m.id), off(Unfollowed::Executor));
                                }
                            }
                        }
                    }
                }
                found
            })
        })
    }

    /// Lay what was found, in order; `on(done, of)` after each frame. `false` — stopped by `keep_going`, with spans left;
    /// a span the source cuts short is laid to its cut and its key with the samples goes into the gave-up set.
    fn lay_found(
        &self,
        found: Found<'_>,
        keep_going: &dyn Fn(u64) -> bool,
        on: &mut dyn FnMut(u64, u64),
        skip: &Mutex<HashMap<u64, GaveUp>>,
    ) -> bool {
        let Found { project, jobs, mut opened, folder, executor, .. } = found;
        let of: u64 = jobs.iter().map(|j| j.ticks.len() as u64).sum();
        let mut done = 0u64;
        on(done, of);
        let mut compose: Option<Compose> = None;
        for job in jobs {
            let how = match job.frames {
                Frames::File(media) => {
                    let Some(Some(o)) = opened.get_mut(&media) else { continue };
                    lay(self, &mut FileFrames { src: o.src.as_mut(), analysis: o.analysis, key: job.key }, &job, folder.as_deref(), keep_going, &mut done, of, on)
                }
                Frames::Reel { clip, analysis } => {
                    if compose.is_none() {
                        compose = Some(Compose::new(project, &opened));
                    }
                    let exec = executor.as_ref().expect("a composition's span is laid only with an executor");
                    lay(
                        self,
                        &mut ReelFrames { compose: compose.as_mut().expect("made above"), exec: exec.as_ref(), clip, analysis, opened: &mut opened, paths: &self.paths, key: job.key },
                        &job,
                        folder.as_deref(),
                        keep_going,
                        &mut done,
                        of,
                        on,
                    )
                }
            };
            match how {
                Laid::Yes => {}
                // not asked again while this build stands; the samples come back from the look
                Laid::Cut(samples, cut) => {
                    skip.lock().unwrap().insert(job.key, GaveUp { samples, cut });
                }
                Laid::Stopped => return false,
            }
        }
        true
    }

    /// Lay every span `project` lacks for the events `range` touches (all with `None`) on the caller's thread, the pass's
    /// own body (an export, before its first frame: the frames it writes equal a render after the pass). `on(done, of)`
    /// after each frame; with no opener nothing is laid (the seeds stand at their keys, as in the preview). `false` —
    /// `keep_going` stopped it, with spans left; a span the source cuts short is laid to its cut and goes into the pass's
    /// gave-up set, so the next build lays it again.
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
        // THE PASS'S SET OWNS A STOPGAP'S LIFE (the review of 4.3): an export's cut lands in the same gave-up set,
        // not in a map of its own — the next build removes the stopgap and lays the span again, and the row's word
        // is "Stopped at …" in the export's window too. Held for the look alone: `lay_found` locks the set itself.
        let found = {
            let skip = self.gave_up.lock().unwrap();
            self.look(project, range, step.max(1), &cfg, &skip)
        };
        let moved = self.publish(&found);
        let all = found.jobs.is_empty()
            || self.lay_found(found, &|_| keep_going(), &mut |done, of| {
                self.say(Progress { done, of });
                on(done, of);
            }, &self.gave_up);
        drop(lane);
        let _ = moved;
        // the player's pass parked on the lane: what is left (another build's spans) is its again
        self.wake.notify();
        all
    }
}

/// What one look found: the spans to lay, what it says of every wand and of every composition in use.
struct Found<'a> {
    project: &'a Project,
    jobs: Vec<Job>,
    opened: HashMap<MediaId, Option<Opened>>,
    folder: Option<Arc<Folder>>,
    /// The executor, when a composition's span is to be laid and there is one.
    executor: Option<Arc<dyn crate::VideoGpuExec>>,
    /// Each wand's row state.
    states: HashMap<MaskAt, MaskState>,
    /// Each wand's lost runs (wand-rework D8, task 1.5).
    runs: HashMap<MaskAt, Vec<LostRun>>,
    /// What names each composition's paths, by the content its instances share.
    instances: HashMap<u64, Instance>,
}

/// One span to lay: its frames' ticks in order, and what names the path.
struct Job {
    /// Where the span's frames come from.
    frames: Frames,
    ticks: Vec<i64>,
    key: u64,
    /// The facts-free key of the same reference (wand-rework D4, door c): the gesture's preview index names it.
    core: u64,
    seed: kt_model::Seed,
    shape: MaskShape,
    durable: bool,
    /// The timeline ticks the span's frames show, `[first, last]`: the order of the pass.
    tl: (i64, i64),
}

/// A span's frames: a file's source the pass opened, or a composition's composed picture.
#[derive(Clone, Copy)]
enum Frames {
    File(MediaId),
    /// The instance's event, and the analysis size of its raster.
    Reel { clip: ClipId, analysis: (u32, u32) },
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
    Some(Opened { src, ident: id.key, durable: id.durable, analysis: Quality::new(w, h) })
}

// ---- what the pass walks ------------------------------------------------------------------------------------------------

/// One event the pass follows wands on.
struct Owner {
    c: ClipEvent,
    /// A composition's instance: its plan shows a continuous moment of the reel, not a decoded frame (R.56) — its keys are mapped by
    /// `video::inner_tick`, as the plan names their spans (found-defects 1266).
    instance: bool,
    /// The grid its path is keyed on: the project's, or — for a composition's instance — the reel's own (D9.2).
    step: i64,
    /// The reel's own fps for an instance; `None` — the project's grid.
    fps: Option<u32>,
    /// The instances between the event and the root, the nearest first; empty on the root. The order alone and the
    /// preview's path ask them.
    chain: Vec<Shown>,
}

/// An instance that shows an event, with its reel's own fps.
#[derive(Clone)]
struct Shown {
    c: ClipEvent,
    fps: Option<u32>,
}

/// Every event with a wand that the pass follows on: the root's, then the clips of the compositions the root's instances
/// show, recursively (D9.1) — a composition no instance on the root shows is not walked: nothing displays its events.
/// With `range`, of the root's events it touches (an inner event: when the range touches an instance of its composition,
/// whose missing spans are then laid whole).
fn owners(project: &Project, range: Option<(Tick, Tick)>, step: i64) -> Vec<Owner> {
    let touched = |c: &ClipEvent| range.is_none_or(|(a, b)| c.start < b && a < c.start + c.duration);
    let root = || project.clips.iter().filter(|c| c.kind == ClipKind::Video && touched(c));
    let mut out = Vec::new();
    for c in root().filter(|c| !wands_of(c).is_empty()) {
        out.push(owner(project, c, step, Vec::new()));
    }
    for c in root().filter(|c| project.sequence(c.media).is_some()) {
        reel(project, c, step, &[], &mut out);
    }
    out
}

fn owner(project: &Project, c: &ClipEvent, step: i64, chain: Vec<Shown>) -> Owner {
    let instance = project.sequence(c.media).is_some();
    Owner { c: c.clone(), instance, step: if instance { own_step(project, c, step) } else { step }, fps: if instance { own_fps(project, c) } else { None }, chain }
}

/// The events with a wand of the composition the instance `inst` shows, and of the compositions ITS instances show.
fn reel(project: &Project, inst: &ClipEvent, step: i64, chain: &[Shown], out: &mut Vec<Owner>) {
    if chain.len() >= kt_model::MAX_NEST_DEPTH {
        return;
    }
    let Some(clips) = project.sequence(inst.media).map(|_| crate::incremental::resolve(project, Some(inst.media), &inst.overrides)) else { return };
    let mut inner = Vec::with_capacity(chain.len() + 1);
    inner.push(Shown { c: inst.clone(), fps: own_fps(project, inst) });
    inner.extend(chain.iter().cloned());
    for c in clips.clips.iter().filter(|c| c.kind == ClipKind::Video) {
        if !wands_of(c).is_empty() {
            out.push(owner(project, c, step, inner.clone()));
        }
        if project.sequence(c.media).is_some() {
            reel(project, &ClipEvent::clone(c), step, &inner, out);
        }
    }
}

/// The grid an instance's path is sampled on (D9.2): its reel's own (R.62), else the project's.
fn own_step(project: &Project, inst: &ClipEvent, root_step: i64) -> i64 {
    own_fps(project, inst).map_or(root_step, |f| kt_time::TICK_HZ / f as i64)
}

fn own_fps(project: &Project, inst: &ClipEvent) -> Option<u32> {
    project.sequence(inst.media).and_then(|s| s.fps).filter(|f| *f > 0)
}

/// The analysis size of a composition's raster: its own, else the project's (as `build_reel` assembles it).
fn reel_analysis(project: &Project, seq: MediaId) -> (u32, u32) {
    let (w, h) = project.sequence(seq).and_then(|s| s.raster).unwrap_or((project.settings.width, project.settings.height));
    kt_fx::wand::analysis_size(w, h)
}

/// The content the instances of the event's composition share (`instance_content`), for a composition's instance.
fn content_of(project: &Project, o: &Owner) -> Option<u64> {
    matches!(project.source(o.c.media), Some(kt_model::Source::Seq(_))).then(|| crate::video::instance_content(project, o.c.media, &o.c.overrides))
}

/// The event's wands with the list each stands in: `None` the picture's, `Some(i)` the slot's.
fn wands_of(c: &ClipEvent) -> Vec<(Option<usize>, &kt_model::Mask)> {
    let lists = c.masks.picture.iter().map(|m| (None, m));
    let lists = lists.chain(c.masks.slots.iter().enumerate().flat_map(|(i, l)| l.iter().map(move |m| (Some(i), m))));
    lists.filter(|(_, m)| m.shape.is_wand()).collect()
}

/// Whether one of the wand's seeds follows.
fn follows(m: &kt_model::Mask) -> bool {
    let MaskShape::Wand { seeds, .. } = &m.shape else { return false };
    seeds.iter().any(|s| refs(m, s).is_some())
}

/// The half-spans of a wand's following seeds over `lo..hi` on the owner's grid, each with its seed and the wand's facts. `step` is the
/// grid of the timeline the owner stands on.
fn spans_of(o: &Owner, m: &kt_model::Mask, lo: i64, hi: i64, step: i64) -> Vec<(WandFacts, kt_model::Seed, HalfSpan)> {
    let (Some(facts), MaskShape::Wand { seeds, .. }) = (WandFacts::of(&m.shape), &m.shape) else { return Vec::new() };
    seeds
        .iter()
        .filter_map(|s| Some((facts, *s, refs_of(o, m, s, step)?)))
        .flat_map(|(facts, s, r)| half_spans(s.id, &r, lo, hi, o.step).into_iter().map(move |span| (facts, s, span)))
        .collect()
}

/// A seed's reference frames in the owner's OWN time: its keys stand on the animation ruler (R.33, as every automation key, and the
/// curve editor shows them there); each key's frame is the frame the plan shows at that tick of the ruler (D9.3) — an event's decoded
/// frame (`video::frame_tick`), a composition's instance the moment its plan shows there, continuous (`video::inner_tick`): the tick the
/// preview's own `own_tick` names the span by. Two ticks for one span made the plan find no path (found-defects 1266).
fn refs_of(o: &Owner, m: &kt_model::Mask, s: &kt_model::Seed, step: i64) -> Option<Vec<(i64, f64, f64)>> {
    let mut r: Vec<(i64, f64, f64)> = refs(m, s)?
        .into_iter()
        .map(|(t, x, y)| {
            let tl = kt_model::clip_timeline_at(o.c.source_in, o.c.start, o.c.duration, o.c.reversed, step, Tick(t));
            let tick = if o.instance { crate::video::inner_tick(&o.c, tl, step, o.fps) } else { crate::video::frame_tick(&o.c, tl, step, o.fps) };
            (tick.0, x, y)
        })
        .collect();
    // a speed curve that runs back turns the ruler's order around: the spans walk the frames' order
    r.sort_by_key(|(t, _, _)| *t);
    Some(r)
}

fn off(why: Unfollowed) -> MaskState {
    MaskState { unfollowed: Some(why), ..Default::default() }
}

/// The material an event's paths are laid over, `lo..hi` (`hi` exclusive), its ends on the grid of `step` ticks: an event
/// under a time-stretch effect takes the warp's span — its frames are the source's at the mapped ticks (D9.3) — and
/// everything else its linear window.
fn window(c: &ClipEvent, step: i64) -> (i64, i64) {
    match kt_model::clip_warp(c) {
        Some(w) => crate::wand_paths::warped_range(c.source_in, w.span(), c.reversed, w.blend(), step),
        None => material_range(c.source_in, c.start, c.duration, c.reversed, step),
    }
}

/// What names a media's source for a key: its identity and whether it outlives the process, by its path — answered by the opener
/// a look was configured with.
pub type IdentOf<'a> = &'a mut dyn FnMut(MediaId, &str) -> Option<(u64, bool)>;

/// A composition's identity, where a file's stands in a path's key (D9.2): the content its instances share
/// (`video::instance_content`) and the identities of the media it reads, recursively — `hash_reel` hashes clips, not the
/// media table, so a file relinked inside changes the picture and not the content. Nothing of an instance's timing is in it.
/// `ident` names a media's source and says whether its identity outlives the process; `None` — a file inside the
/// composition cannot be opened, and then so is the answer.
pub fn composition_ident(
    project: &Project,
    seq: MediaId,
    overrides: &[Override],
    ident: IdentOf<'_>,
) -> Option<(u64, bool)> {
    let mut words = Vec::new();
    let mut durable = true;
    reel_words(project, seq, overrides, &mut words, &mut durable, ident, 0)?;
    let mut h = kt_plugin_api::stream::mix(0x77a7_d0f0_11a0_0002, words[0]);
    for w in &words[1..] {
        h = kt_plugin_api::stream::mix(h, *w);
    }
    Some((h, durable))
}

fn reel_words(
    project: &Project,
    seq: MediaId,
    overrides: &[Override],
    out: &mut Vec<u64>,
    durable: &mut bool,
    ident: IdentOf<'_>,
    depth: usize,
) -> Option<()> {
    out.push(crate::video::instance_content(project, seq, overrides));
    if depth >= kt_model::MAX_NEST_DEPTH || project.sequence(seq).is_none() {
        return Some(());
    }
    let clips = crate::incremental::resolve(project, Some(seq), overrides);
    for c in clips.clips.iter().filter(|c| c.kind == ClipKind::Video) {
        match project.source(c.media) {
            Some(kt_model::Source::Seq(_)) => reel_words(project, c.media, &c.overrides, out, durable, ident, depth + 1)?,
            Some(kt_model::Source::File(f)) => {
                let (id, lives) = ident(c.media, &f.path)?;
                out.push(id);
                *durable &= lives;
            }
            // a generator's or a title's values are its event's, and the content hashes them
            None => {}
        }
    }
    Some(())
}

/// An event's own time to the ticks of the timeline it stands on, frame by frame: the linear inverse without a warp;
/// under a time-stretch effect the frame whose mapped tick is the nearest, found by a cursor (the samples of a span come
/// in one direction). The order of the pass and a row's time ask it; neither is a path.
struct TickMap<'a> {
    c: &'a ClipEvent,
    /// The grid of the timeline the event stands on.
    step: i64,
    /// The event's own grid (a reel's own fps); `None` — the timeline's.
    fps: Option<u32>,
    warped: bool,
    cursor: i64,
}

impl<'a> TickMap<'a> {
    fn new(c: &'a ClipEvent, step: i64, fps: Option<u32>) -> TickMap<'a> {
        TickMap { c, step, fps, warped: kt_model::clip_warp(c).is_some(), cursor: 0 }
    }

    /// The timeline tick at which the event shows its own tick `m`.
    fn at(&mut self, m: i64) -> i64 {
        if !self.warped {
            return kt_model::clip_timeline_at(self.c.source_in, self.c.start, self.c.duration, self.c.reversed, self.step, Tick(m)).0;
        }
        let n = self.c.duration.0 / self.step;
        let own = |i: i64| crate::video::frame_tick(self.c, Tick(self.c.start.0 + i * self.step), self.step, self.fps).0;
        let far = |i: i64| (own(i) - m).abs();
        loop {
            if self.cursor < n && far(self.cursor + 1) < far(self.cursor) {
                self.cursor += 1;
            } else if self.cursor > 0 && far(self.cursor - 1) < far(self.cursor) {
                self.cursor -= 1;
            } else {
                break;
            }
        }
        self.c.start.0 + self.cursor * self.step
    }
}

/// An owner's own time to the ROOT's ticks: its own map, then one of each instance that shows it, the nearest first.
struct ToRoot<'a> {
    maps: Vec<TickMap<'a>>,
}

impl<'a> ToRoot<'a> {
    fn new(o: &'a Owner, step: i64) -> ToRoot<'a> {
        let own = TickMap::new(&o.c, step, o.fps);
        ToRoot { maps: std::iter::once(own).chain(o.chain.iter().map(|s| TickMap::new(&s.c, step, s.fps))).collect() }
    }

    fn root(&mut self, m: i64) -> i64 {
        self.maps.iter_mut().fold(m, |t, map| map.at(t))
    }
}

// ---- the disk tier -------------------------------------------------------------------------------------------------

const KIND: &[u8; 4] = b"WPTH";
/// The entry's layout; the follow itself is in the key (`FOLLOW_REV`).
const FORMAT: u32 = 2;
const SAMPLE_BYTES: usize = 26;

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
        b.push(s.found as u8);
    }
    b
}

fn decode(b: &[u8]) -> Option<Vec<Sample>> {
    if !b.len().is_multiple_of(SAMPLE_BYTES) {
        return None;
    }
    let f = |c: &[u8]| f64::from_le_bytes(c.try_into().unwrap());
    Some(b.chunks_exact(SAMPLE_BYTES).map(|c| Sample { x: f(&c[0..8]), y: f(&c[8..16]), conf: f(&c[16..24]), lost: c[24] != 0, found: c[25] != 0 }).collect())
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

/// What names an owner's paths, from what the look opened: a file's identity and analysis size; a composition's identity
/// (D9.2) and the analysis size of its raster — and whether it outlives the process.
fn named(project: &Project, o: &Owner, opened: &HashMap<MediaId, Option<Opened>>) -> Option<(u64, (u32, u32), bool)> {
    match project.source(o.c.media) {
        Some(kt_model::Source::File(_)) => opened.get(&o.c.media)?.as_ref().map(|o| (o.ident, (o.analysis.width, o.analysis.height), o.durable)),
        Some(kt_model::Source::Seq(_)) => {
            let mut of = |m: MediaId, _: &str| opened.get(&m)?.as_ref().map(|o| (o.ident, o.durable));
            let (ident, durable) = composition_ident(project, o.c.media, &o.c.overrides, &mut of)?;
            Some((ident, reel_analysis(project, o.c.media), durable))
        }
        None => None,
    }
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

/// Frames of a file read forward in blocks: a backward span reads each block ascending, then walks it back.
const BLOCK: usize = 32;

/// Where `lay` takes a span's frames from.
trait SpanFrames {
    /// How many frames are asked at once: a file's in blocks, a composed picture one at a time.
    fn block(&self) -> usize;
    /// The frames at `ticks` (ascending): each tick's picture at the analysis size, absent where it could not be read.
    fn read(&mut self, ticks: &[i64]) -> Vec<(i64, WandPicture)>;
}

fn picture(fr: kt_media::VideoFrame, key: u64, t: i64) -> WandPicture {
    WandPicture::new(fr.width, fr.height, Arc::new(fr.rgba.into_vec()), (key ^ t as u64) | 1)
}

/// A file's source the pass opened, at the analysis size.
struct FileFrames<'a> {
    src: &'a mut dyn MediaSource,
    analysis: Quality,
    key: u64,
}

impl SpanFrames for FileFrames<'_> {
    fn block(&self) -> usize {
        BLOCK
    }

    fn read(&mut self, ticks: &[i64]) -> Vec<(i64, WandPicture)> {
        // The ticks past the source's real end are not asked: the holder answers them with its
        // last frame (render-speed-no-card D1), and a span laid on those answers never sees the
        // cut — the file gives no frame there, which is the STOP (found-defects 1523)
        let end = self.src.video_end();
        let keys: Vec<Tick> = ticks
            .iter()
            .filter(|t| end.is_none_or(|e| **t < e.0))
            .map(|t| Tick(*t))
            .collect();
        let mut frames: HashMap<i64, kt_media::VideoFrame> = HashMap::new();
        // a span the source cannot read whole falls back to a frame at a time below
        let _ = self.src.read_video_span(&keys, Some(self.analysis), &mut |pts, fr| {
            frames.insert(pts.0, fr);
        });
        ticks
            .iter()
            .filter_map(|t| match frames.remove(t) {
                Some(fr) => Some((*t, picture(fr, self.key, *t))),
                None if end.is_some_and(|e| *t >= e.0) => None,
                None => self.src.read_video_frame(Tick(*t), Some(self.analysis)).ok().map(|fr| (*t, picture(fr, self.key, *t))),
            })
            .collect()
    }
}

/// A composition's composed picture, by the pass's own renderer, cache and sources.
struct ReelFrames<'a> {
    compose: &'a mut Compose,
    exec: &'a dyn crate::VideoGpuExec,
    clip: ClipId,
    analysis: (u32, u32),
    opened: &'a mut HashMap<MediaId, Option<Opened>>,
    paths: &'a WandPaths,
    key: u64,
}

impl SpanFrames for ReelFrames<'_> {
    fn block(&self) -> usize {
        // one composite and one readback, then a look at the stop and the build (D9.1)
        1
    }

    fn read(&mut self, ticks: &[i64]) -> Vec<(i64, WandPicture)> {
        ticks
            .iter()
            .filter_map(|t| self.compose.picture(self.exec, self.clip, *t, self.analysis, (self.key ^ *t as u64) | 1, self.opened, self.paths).map(|p| (*t, p)))
            .collect()
    }
}

/// What the pass composes a composition's picture with (D9.1): a renderer of the project — the second one, on the pass's
/// thread, its reels included — its OWN cache (invariant 5), and the generators' sources raised by `gen_sources`; the
/// files are the pass's, in `opened`. The leaves are read into the cache as the reel strip's offline frame reads them
/// (`compose_offline_frame`).
struct Compose {
    video: VideoRenderer,
    cache: Arc<kt_cache::BurstCache>,
    raised: HashMap<MediaId, Box<dyn MediaSource>>,
}

impl Compose {
    fn new(project: &Project, opened: &HashMap<MediaId, Option<Opened>>) -> Compose {
        let mut facts = crate::video::SourceFacts::default();
        for (m, o) in opened {
            if let Some(o) = o {
                facts.observe(*m, o.src.info());
            }
        }
        let mut raised = HashMap::new();
        for (addr, state) in crate::video::gen_sources(project) {
            let s = kt_media::factory::open_gen(&state);
            facts.observe(addr, s.info());
            raised.insert(addr, s);
        }
        let cache = Arc::new(kt_cache::BurstCache::new(kt_cache::CacheConfig { max_audio_bytes: 1, max_video_bytes: 64 << 20 }));
        // the pass's renderer of the project is built here, once per laying that has a composition's span: counted with
        // its time (design D9.10) — the player's `engine_builds` does not count it
        let began = std::time::Instant::now();
        let mut video = VideoRenderer::new_with_facts(project, &facts);
        crate::export::adopt_sources(&cache, &mut video, opened.iter().filter_map(|(m, o)| o.as_ref().map(|o| (*m, o.src.as_ref()))));
        kt_time::work::timed(kt_time::work::Work::WandBuild, 1, began.elapsed());
        Compose { video, cache, raised }
    }

    /// What the sources named by `wanted` are: the pass's files and the raised generators; `false` — one is not here.
    fn fill(&mut self, wanted: &[(MediaId, Tick, Quality)], opened: &mut HashMap<MediaId, Option<Opened>>) -> bool {
        let mut per: HashMap<(MediaId, Quality), Vec<Tick>> = HashMap::new();
        for (media, pts, dq) in wanted {
            per.entry((*media, *dq)).or_default().push(*pts);
        }
        for ((media, dq), keys) in per {
            let sid = crate::source_id(media);
            let missing: Vec<Tick> =
                keys.into_iter().filter(|k| self.cache.get_video(sid, Some(dq), crate::video::video_cache_idx(*k)).is_none()).collect();
            if missing.is_empty() {
                continue;
            }
            let src: &mut Box<dyn MediaSource> = match opened.get_mut(&media) {
                Some(Some(o)) => &mut o.src,
                _ => match self.raised.get_mut(&media) {
                    Some(s) => s,
                    None => return false,
                },
            };
            // The ticks past the source's real end are not read: the holder would answer them
            // with its last frame (render-speed-no-card D1) and the cache would carry it as the
            // asked tick's frame — the composition's span would lay over a cut it never sees
            // (found-defects 1523, the composition half of the same class)
            let end = src.video_end();
            let missing: Vec<Tick> =
                missing.into_iter().filter(|k| end.is_none_or(|e| k.0 < e.0)).collect();
            if missing.is_empty() {
                continue;
            }
            let _ = src.read_video_span(&missing, Some(dq), &mut |k, frame| {
                self.cache.insert_video(sid, Some(dq), crate::video::video_cache_idx(k), frame.into());
            });
        }
        true
    }

    /// The composition's picture at its own tick `t`, as the live plan's instance shows it (another size only): what the
    /// plan wants read into the cache, the nest's sub-plan (`nest_plan`), composed and read back by the executor. `None` —
    /// a source is not here, or the composite is incomplete (nothing is composed of an incomplete plan).
    #[allow(clippy::too_many_arguments)]
    fn picture(
        &mut self,
        exec: &dyn crate::VideoGpuExec,
        clip: ClipId,
        t: i64,
        analysis: (u32, u32),
        id: u64,
        opened: &mut HashMap<MediaId, Option<Opened>>,
        paths: &WandPaths,
    ) -> Option<WandPicture> {
        let q = Quality::new(analysis.0.max(1), analysis.1.max(1));
        let t = Tick(t);
        let wanted = self.video.nest_layers(clip, t, q)?;
        if !self.fill(&wanted, opened) {
            return None;
        }
        let plan = self.video.nest_plan_at(clip, &self.cache, t, q, Some(paths))?;
        exec.wand_picture(&plan, id).ok().flatten()
    }
}

/// A span the source cut short (found-defects 1265): the stopgap's samples, and the cut's index in them — the
/// first FILLED (lost) sample — so `look` names the STOP's own time, apart from any tracking loss the span's
/// laid part may carry (wand-rework D8).
struct GaveUp {
    samples: Vec<Sample>,
    cut: usize,
}

/// How a span ended.
#[derive(PartialEq)]
enum Laid {
    Yes,
    /// The source cut the span short: laid to its cut and counted whole; the stopgap is kept in
    /// the store for THIS build and copied into the gave-up set; never in the folder — the next
    /// build lays the span again (found-defects 1265, the change wand-follow's 4.3). `cut` — the
    /// index of the first filled sample.
    Cut(Vec<Sample>, usize),
    /// Stopped by `keep_going` (a stop, a cancel, a newer build that no longer wants its key): nothing is kept of it.
    Stopped,
}

/// Lay one span.
#[allow(clippy::too_many_arguments)]
fn lay(
    f: &WandFollow,
    frames: &mut dyn SpanFrames,
    job: &Job,
    folder: Option<&Folder>,
    keep_going: &dyn Fn(u64) -> bool,
    done: &mut u64,
    of: u64,
    on: &mut dyn FnMut(u64, u64),
) -> Laid {
    // what this span costs the program, counted with its time (design D9.10): a file's frame, or a composed one
    let work = match job.frames {
        Frames::File(_) => kt_time::work::Work::WandFile,
        Frames::Reel { .. } => kt_time::work::Work::WandReel,
    };
    let mut follow: Option<Follow> = None;
    // the follow stands on analysis pixels: its samples carry the key's offset from the pixel it starts on, so the path
    // passes through its key exactly (the seed's handle stays where the person put it) and moves on from there
    let mut off = (0.0, 0.0);
    let mut out: Vec<Sample> = Vec::with_capacity(job.ticks.len());
    // the span's last frame is counted once its path is in the store: a count that says "done" means every path can be read
    // (found-defects 1254: said before the put, a reader that waits for the count could come a moment too soon)
    let whole = job.ticks.len() as u64;
    let mut mine = 0u64;
    let backward = job.ticks.len() > 1 && job.ticks[1] < job.ticks[0];
    let blocks: Vec<Vec<i64>> = if backward {
        job.ticks.chunks(frames.block()).map(|c| c.to_vec()).collect()
    } else {
        job.ticks.iter().map(|t| vec![*t]).collect()
    };
    for block in blocks {
        if !keep_going(job.key) {
            return Laid::Stopped;
        }
        // read ascending, walked in the span's order
        let mut asc = block.clone();
        asc.sort_unstable();
        let began = std::time::Instant::now();
        let mut got: HashMap<i64, WandPicture> = frames.read(&asc).into_iter().collect();
        // the frames stepped so far: counted even when the block fails — a pass the meter cannot see is rest to it, and D9.10's
        // meter was written to tell a pass mid-flight from rest (the reviewer's A3 of s5)
        let mut stepped = 0u64;
        for t in &block {
            let Some(pic) = got.remove(t) else {
                kt_time::work::timed(work, stepped, began.elapsed());
                // THE CUT IS NOT A FAILURE (found-defects 1265): the span is laid to its cut —
                // every tick past it holds the last good position (the key's, when nothing was
                // laid before the cut), marked lost — and is counted whole. Kept in the gave-up
                // set only: the look puts the copy back for the reader, and the next build lays
                // the span again.
                let last = out.last().map(|s| (s.x, s.y)).unwrap_or((job.seed.x, job.seed.y));
                // the cut's index: the first FILLED sample (wand-rework D8 — the STOP's own time, apart from
                // any tracking loss the laid part carried)
                let cut = out.len();
                while out.len() < job.ticks.len() {
                    out.push(Sample { x: last.0, y: last.1, conf: 0.0, lost: true, found: false });
                    *done += 1;
                }
                if whole > 0 {
                    on(*done, of);
                }
                // the store holds the stopgap for THIS build (the folder does not: a span the
                // source cut short is laid again by the next build); the set keeps a copy for the
                // look to put back when the store's bytes drop the span
                f.paths.put(job.key, out.clone().into());
                return Laid::Cut(out, cut);
            };
            f.read.fetch_add(1, Ordering::AcqRel);
            if f.record.load(Ordering::Acquire) {
                f.read_ticks.lock().unwrap().push(*t);
            }
            let s = match follow.as_mut() {
                None => match Follow::start(&pic, &job.shape, &job.seed) {
                    Some(fl) => {
                        let first = fl.first();
                        off = (job.seed.x - first.x, job.seed.y - first.y);
                        follow = Some(fl);
                        first
                    }
                    // the seed's colour takes no region at its own key: it stands there, lost from the start
                    None => Sample { x: job.seed.x, y: job.seed.y, conf: 0.0, lost: true, found: false },
                },
                Some(fl) => fl.step(&pic),
            };
            out.push(Sample { x: s.x + off.0, y: s.y + off.1, ..s });
            *done += 1;
            mine += 1;
            stepped += 1;
            if mine < whole {
                on(*done, of);
            }
        }
        kt_time::work::timed(work, block.len() as u64, began.elapsed());
    }
    if job.durable && let Some(folder) = folder {
        // no room is "not kept": the span is laid again by the next process
        let _ = kt_media::cache_folder::job(|| folder.write(&rel(job.key), KIND, FORMAT, &encode(&out)));
    }
    f.paths.put(job.key, out.into());
    f.paths.index(job.core, job.key);
    if whole > 0 {
        on(*done, of);
    }
    Laid::Yes
}

/// The `wand-follow` thread.
pub(crate) fn run(f: Arc<WandFollow>, parts: PreviewParts, stop: Arc<AtomicBool>, me: kt_time::rest::Actor) {
    let _class = kt_time::sched::with_class(kt_time::sched::Class::Background);
    // a leaf of the program's that runs while playing (F1 on S3): the decoders it opens inherit the lowered priority,
    // and they are its own (invariant 5)
    let _ = kt_time::prio::ask(kt_time::prio::Want::Background);
    // the build the spans the pass gave up on belong to: a new build asks again
    let mut gave_up_at: Option<u64> = None;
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
        // a mask gesture of a wand is open (W2's D4): the builds it publishes re-key the spans, and a look per
        // tick would lay them under the hand; the gesture's end clears the flag with a wake, and the exact key
        // lays once there. The gate is after the config's: an open gesture does not un-config the pass, it holds
        // its look
        if f.gesture.load(Ordering::Acquire) {
            f.wake.park_since(&me, seen);
            me.working("a notify");
            continue;
        }
        // an export lays on its own thread: it wakes this one when it is done
        let Ok(lane) = f.lane.try_lock() else {
            f.wake.park_since(&me, seen);
            me.working("a notify");
            continue;
        };
        if gave_up_at != Some(built.seq) {
            // a cut span's stopgap dies with its build: the next build lays the span again (4.3)
            let mut gave = f.gave_up.lock().unwrap();
            for k in gave.keys() {
                f.paths.remove(*k);
            }
            gave.clear();
            gave_up_at = Some(built.seq);
        }
        let step = built.video.grid.frame_step().max(1);
        // held for the look alone: `lay_found` takes the set's lock itself on a failed span
        let mut found = {
            let skip = f.gave_up.lock().unwrap();
            f.look(&built.project, None, step, &cfg, &skip)
        };
        if f.publish(&found) {
            parts.content_moved();
        }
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
        let wanted = std::cell::RefCell::new((built.seq, None::<Option<HashSet<u64>>>));
        let keep_going = |key: u64| {
            if stop.load(Ordering::Acquire) {
                return false;
            }
            let latest = parts.builds.latest();
            let mut w = wanted.borrow_mut();
            if latest.seq != w.0 {
                *w = (latest.seq, Some(f.wanted_keys(&latest.project, latest.video.grid.frame_step().max(1))));
            }
            w.1.as_ref().is_none_or(|keys| keys.as_ref().is_none_or(|keys| keys.contains(&key)))
        };
        // the count that says "done" is said once the states of what was laid are published: a reader that waits for the count
        // finds the paths in the store and the rows saying laid (found-defects 1254 — the states were published by the NEXT look,
        // a moment after the count)
        let complete = std::cell::RefCell::new(None::<(u64, u64)>);
        let mut count = |done: u64, of: u64| {
            if done == of {
                *complete.borrow_mut() = Some((done, of));
            } else {
                f.say(Progress { done, of });
            }
        };
        let laid = f.lay_found(found, &keep_going, &mut count, &f.gave_up);
        drop(lane);
        if laid && let Some((done, of)) = complete.take() {
            let found = {
                let skip = f.gave_up.lock().unwrap();
                f.look(&built.project, None, step, &cfg, &skip)
            };
            f.publish(&found);
            f.say(Progress { done, of });
        }
        // a laid span changes what a frame shows: the preview composes again, as after a source's retune
        parts.content_moved();
    }
}
