//! The paths of followed wand seeds (wand-follow D2, D3): which half-spans a seed's keys lay, what names each one (the
//! path cache's key), the store of known paths, and a seed's position at a frame read from them.
//!
//! - **Reference frames.** A following seed's keys on its rows `s<id>.x`/`.y` are its reference frames (the gesture that
//!   puts a seed keys it there, `Mask::key_new_seed`). A seed with a formula or a link on a row, one switched off, or one
//!   with no key does not follow: its value is the person's rule.
//! - **Half-spans.** From each key forward to the frame before the midpoint of the gap to the next key, and backward to
//!   the midpoint; before the first key backward to the event's material start, after the last forward to its end. A key
//!   changed re-lays its two half-spans only: every other span keeps its key, so its path comes from the store.
//! - **The key** holds only what determines the path: the media's identity at the analysis size, the reference (tick,
//!   x, y), the wand's tolerance, space and range, the direction, the frame step and `FOLLOW_REV` — not the span's end:
//!   a follow from one reference is the same samples however far it goes, so a span cut shorter by a new key (frame 30's
//!   forward span when a key comes at frame 50) is read from the path laid before, and only the new key's spans are
//!   laid. The store keeps the longest path of a key; a span is known when it reaches the span's length.
//! - **The store** keeps paths by key, bounded by bytes on the ledger (`Tenant::WandPaths`); at rest a known path costs a
//!   binary search per seed per frame (invariant 12).

use kt_fx::wand_follow::Sample;
use kt_model::{CurveSource, Mask, MaskShape, Seed, WandSpace};
use kt_time::Tick;
use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Mutex};

/// The follow's code version: a change of the matcher or the step moves it, and every stored path is laid again.
pub const FOLLOW_REV: u64 = 3;

/// The memory the store keeps (bytes); past it the oldest path goes.
pub const STORE_BYTES: u64 = 64 << 20;

/// One half-span of a seed's path: laid from its reference key `at` (material ticks) in `dir` (+1 forward, −1 backward)
/// to `end` inclusive, a sample every `step` ticks.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HalfSpan {
    pub seed: u32,
    pub at: i64,
    pub x: f64,
    pub y: f64,
    pub dir: i8,
    pub end: i64,
}

impl HalfSpan {
    /// Samples in the span: the reference and every step to `end`.
    pub fn len(&self, step: i64) -> usize {
        ((self.end - self.at).abs() / step.max(1)) as usize + 1
    }

    pub fn is_empty(&self) -> bool {
        false
    }

    /// Whether the material tick `t` lies in the span.
    pub fn covers(&self, t: i64) -> bool {
        if self.dir > 0 { self.at <= t && t <= self.end } else { self.end <= t && t <= self.at }
    }
}

/// A following seed's reference frames: (material tick, x, y) of each key on its rows, ascending; `None` — it does not
/// follow (switched off, a formula or a link on a row, no key).
pub fn refs(mask: &Mask, seed: &Seed) -> Option<Vec<(i64, f64, f64)>> {
    if !seed.follow {
        return None;
    }
    let rows = [format!("s{}.x", seed.id), format!("s{}.y", seed.id)];
    let curves: Vec<_> = rows.iter().map(|r| mask.auto.iter().find(|c| &c.param == r)).collect();
    if curves.iter().flatten().any(|c| !matches!(c.source, CurveSource::Keys)) {
        return None;
    }
    let mut ticks: Vec<i64> = curves.iter().flatten().flat_map(|c| c.keys.iter().map(|k| k.t.0)).collect();
    ticks.sort_unstable();
    ticks.dedup();
    if ticks.is_empty() {
        return None;
    }
    let value = |i: usize, t: i64, base: f64| match curves[i] {
        Some(c) if !c.keys.is_empty() => kt_model::curve_value(&c.keys, kt_time::Tick(t)),
        _ => base,
    };
    Some(ticks.into_iter().map(|t| (t, value(0, t, seed.x), value(1, t, seed.y))).collect())
}

/// The material an event shows, `lo..hi` (`hi` exclusive), its ends on the frame grid: the first and the last frame it
/// shows. The plan and the pass both ask it, so the spans they key are one (an end one tick short of a frame put a
/// frame past the material into the last span, t4622).
pub fn material_range(source_in: Tick, start: Tick, duration: Tick, reversed: bool, step: i64) -> (i64, i64) {
    let step = step.max(1);
    let at = |t: Tick| kt_model::clip_material_at(source_in, start, duration, reversed, step, t).0;
    let (a, b) = (at(start), at(Tick((start.0 + duration.0 - 1).max(start.0))));
    let floor = |m: i64| m - m.rem_euclid(step);
    (floor(a.min(b)), floor(a.max(b)) + step)
}

/// The material an event under a time-stretch effect shows, `lo..hi` (`hi` exclusive), on the grid of `step` ticks: its frames
/// are the source's at the mapped ticks, whose range from the entry point is `span` (R.57) — the same rule as the plan's position
/// (`video::material_pos`): a speed that runs back past the entry point holds the file's first frame, so the window starts there
/// and never below zero; a reversed event mirrors the consumed stream and stands a frame lower (WARP, THEN MIRROR); a blending one
/// also reads the frame after each position that stands between frames. The plan and the pass both ask it, as [`material_range`].
pub fn warped_range(source_in: Tick, span: (i64, i64), reversed: bool, blend: bool, step: i64) -> (i64, i64) {
    let step = step.max(1);
    let (a, b) = span;
    let floor = |m: i64| m - m.rem_euclid(step);
    let low = (source_in.0 + a.min(b)).max(0);
    let high = source_in.0 + if reversed { a.max(b) - step } else { a.max(b) };
    let high = if blend && high.rem_euclid(step) != 0 { floor(high) + step } else { high };
    let (lo, hi) = (floor(low), floor(high) + step);
    (lo, hi.max(lo + step))
}

/// The half-spans of a seed's reference keys over the material `lo..hi` (`hi` exclusive) on a grid of `step` ticks.
pub fn half_spans(seed: u32, refs: &[(i64, f64, f64)], lo: i64, hi: i64, step: i64) -> Vec<HalfSpan> {
    let step = step.max(1);
    let last = lo + ((hi - 1 - lo).max(0) / step) * step;
    let mut out = Vec::new();
    for (i, &(at, x, y)) in refs.iter().enumerate() {
        let at = at.clamp(lo, last);
        // backward: to the start, or to the frame after the midpoint to the previous key
        let back = match i.checked_sub(1).map(|j| refs[j].0.clamp(lo, last)) {
            None => lo,
            Some(prev) => prev + ((at - prev) / 2 / step) * step + step,
        };
        // forward: to the end, or to the midpoint to the next key
        let fwd = match refs.get(i + 1).map(|r| r.0.clamp(lo, last)) {
            None => last,
            Some(next) => at + ((next - at) / 2 / step) * step,
        };
        if back <= at {
            out.push(HalfSpan { seed, at, x, y, dir: -1, end: back.min(at) });
        }
        if fwd > at {
            out.push(HalfSpan { seed, at, x, y, dir: 1, end: fwd });
        }
    }
    out
}

/// What makes one wand's paths: its tolerance, space and range (the seeds' own positions are in each span).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WandFacts {
    pub tol: f64,
    pub space: WandSpace,
    pub range: bool,
}

impl WandFacts {
    pub fn of(shape: &MaskShape) -> Option<WandFacts> {
        match shape {
            MaskShape::Wand { tol, space, range, .. } => Some(WandFacts { tol: *tol, space: *space, range: *range }),
            _ => None,
        }
    }
}

/// The key of a half-span's path: the media's identity at the analysis size, the span's reference and direction, the
/// wand's facts, the step and `FOLLOW_REV` — nothing else (not the span's end, see the module's note).
pub fn path_key(ident: u64, analysis: (u32, u32), span: &HalfSpan, w: WandFacts, step: i64) -> u64 {
    let words: [u64; 11] = [
        FOLLOW_REV,
        ident,
        analysis.0 as u64,
        analysis.1 as u64,
        span.at as u64,
        span.x.to_bits(),
        span.y.to_bits(),
        span.dir as u64,
        w.tol.to_bits(),
        (w.space as u64) << 1 | w.range as u64,
        step as u64,
    ];
    let mut h = kt_plugin_api::stream::mix(0x77a7_d0f0_11a0_0001, words[0]);
    for w in &words[1..] {
        h = kt_plugin_api::stream::mix(h, *w);
    }
    h
}

/// The key of a half-span's path WITHOUT the wand's facts (wand-rework D4, door c): the media's identity, the
/// span's reference and direction, the step and `FOLLOW_REV` — what the held paths of one reference share whatever
/// the tolerance or the space is being dragged to. Never a path key itself (its own mixing constant).
pub fn path_key_core(ident: u64, analysis: (u32, u32), span: &HalfSpan, step: i64) -> u64 {
    let words: [u64; 9] = [
        FOLLOW_REV,
        ident,
        analysis.0 as u64,
        analysis.1 as u64,
        span.at as u64,
        span.x.to_bits(),
        span.y.to_bits(),
        span.dir as u64,
        step as u64,
    ];
    let mut h = kt_plugin_api::stream::mix(0x0c0e_5b1e_5eed_0001, words[0]);
    for w in &words[1..] {
        h = kt_plugin_api::stream::mix(h, *w);
    }
    h
}

/// The samples of one half-span, from its reference outward.
pub type Path = Arc<[Sample]>;

/// What the pass found of a composition, by the content its instances share (`video::instance_content`; wand-follow D9.1, D9.2). A
/// composition is a source: its identity stands in its paths' keys where a file's does — and only the pass knows it, which opens the
/// composition's sources — so it is published here, and the reader asks the store as it asks the cache for a file's identity.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Instance {
    /// Followed: its identity, and the analysis size of its raster (what `path_key` takes of a file's identity and native size).
    Followed {
        ident: u64,
        analysis: (u32, u32),
    },
    /// Not followed: a source inside it the pass cannot open, or no executor to compose its picture. Its seeds stand at their keys, and
    /// the row says why.
    Unfollowed,
}

/// The known paths, by key, bounded by bytes (oldest first out).
pub struct WandPaths {
    inner: Mutex<Store>,
    /// A pass is configured to lay what is missing: only then is a frame whose path is not known incomplete. With none
    /// (the CLI, a player whose host gave no opener) seeds stand at their keys, as before following.
    active: std::sync::atomic::AtomicBool,
    /// Moves with every path kept: a reader that keeps a result made while a path was not known keys it by this
    /// (the effect cells, spec-engine's note on S4 3.0).
    generation: std::sync::atomic::AtomicU64,
    /// What the pass found of the compositions in use, by content; replaced as one at each look, so a reader never sees a
    /// half-looked project. A content not here yet was not looked at: its path may be coming.
    instances: Mutex<HashMap<u64, Instance>>,
    /// The held path of each reference, by its facts-free key (wand-rework D4, door c): what a mask gesture's
    /// preview reads while the exact key under the dragged facts is not laid. One entry per reference, the newest
    /// put wins; a stale entry's key simply answers nothing, and the frame is incomplete as without it.
    refs_idx: Mutex<HashMap<u64, u64>>,
    /// A mask gesture of a wand is open (the same door b, read through the store the plan already holds): the
    /// plan's preview may fall back to the held path of the reference.
    gesture: std::sync::atomic::AtomicBool,
}

struct Store {
    map: HashMap<u64, Path>,
    order: VecDeque<u64>,
    bytes: u64,
    account: Option<kt_time::mem::Account>,
}

fn bytes_of(p: &Path) -> u64 {
    (p.len() * std::mem::size_of::<Sample>()) as u64
}

impl Default for WandPaths {
    fn default() -> Self {
        WandPaths {
            inner: Mutex::new(Store { map: HashMap::new(), order: VecDeque::new(), bytes: 0, account: None }),
            active: Default::default(),
            generation: Default::default(),
            instances: Mutex::new(HashMap::new()),
            refs_idx: Mutex::new(HashMap::new()),
            gesture: Default::default(),
        }
    }
}

impl WandPaths {
    pub fn set_active(&self, on: bool) {
        self.active.store(on, std::sync::atomic::Ordering::Release);
    }

    pub fn is_active(&self) -> bool {
        self.active.load(std::sync::atomic::Ordering::Acquire)
    }

    /// A mask gesture of a wand is open (wand-rework D4): the plan's preview may read the held path of the same
    /// reference while the exact key under the dragged facts is not laid. `WandFollow::set_gesture` drives it.
    pub fn set_gesture(&self, open: bool) {
        self.gesture.store(open, std::sync::atomic::Ordering::Release);
    }

    pub fn is_gesture(&self) -> bool {
        self.gesture.load(std::sync::atomic::Ordering::Acquire)
    }

    /// Name the held path of a reference (door c): the newest put of the facts-free key `core`. A stale entry
    /// names a key the store no longer holds, and the lookup answers nothing.
    pub fn index(&self, core: u64, key: u64) {
        self.refs_idx.lock().unwrap().insert(core, key);
    }

    pub fn same_reference(&self, core: u64) -> Option<u64> {
        self.refs_idx.lock().unwrap().get(&core).copied()
    }

    /// How many paths were kept so far (see the field).
    pub fn generation(&self) -> u64 {
        self.generation.load(std::sync::atomic::Ordering::Acquire)
    }

    /// What the pass found of every composition in use at its last look (see the field).
    pub fn set_instances(&self, found: HashMap<u64, Instance>) {
        *self.instances.lock().unwrap() = found;
    }

    /// What the pass found of the composition of content `content`; `None` — not looked at.
    pub fn instance(&self, content: u64) -> Option<Instance> {
        self.instances.lock().unwrap().get(&content).copied()
    }

    pub fn get(&self, key: u64) -> Option<Path> {
        self.inner.lock().unwrap().map.get(&key).cloned()
    }

    /// Whether the store holds the path of `key` at least `len` samples long.
    pub fn holds(&self, key: u64, len: usize) -> bool {
        self.inner.lock().unwrap().map.get(&key).is_some_and(|p| p.len() >= len)
    }

    /// Keep `path` under `key`, unless a longer one is there (a follow from one reference is the same samples).
    pub fn put(&self, key: u64, path: Path) {
        let mut s = self.inner.lock().unwrap();
        if s.map.get(&key).is_some_and(|p| p.len() >= path.len()) {
            return;
        }
        s.bytes += bytes_of(&path);
        if let Some(old) = s.map.insert(key, path) {
            s.bytes -= bytes_of(&old);
        } else {
            s.order.push_back(key);
        }
        while s.bytes > STORE_BYTES && s.order.len() > 1 {
            let Some(k) = s.order.pop_front() else { break };
            if let Some(p) = s.map.remove(&k) {
                s.bytes -= bytes_of(&p);
            }
        }
        self.generation.fetch_add(1, std::sync::atomic::Ordering::AcqRel);
        let b = s.bytes;
        s.account.get_or_insert_with(|| kt_time::mem::open(kt_time::mem::Tenant::WandPaths, 0)).set(b);
    }

    /// Drop `key` — a cut span's stopgap dies with its build, and the next build lays the span
    /// again (the change wand-follow's 4.3). The generation moves: the plan's cells ask again.
    pub fn remove(&self, key: u64) {
        let mut s = self.inner.lock().unwrap();
        if let Some(p) = s.map.remove(&key) {
            s.bytes -= bytes_of(&p);
            s.order.retain(|k| *k != key);
            self.generation.fetch_add(1, std::sync::atomic::Ordering::AcqRel);
            let b = s.bytes;
            s.account.get_or_insert_with(|| kt_time::mem::open(kt_time::mem::Tenant::WandPaths, 0)).set(b);
        }
    }

    pub fn len(&self) -> usize {
        self.inner.lock().unwrap().map.len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

/// A following seed's position at the material tick `t`, from the path of the half-span covering it: `Some(Some(s))` the
/// sample, `Some(None)` the span's path is not known yet (the frame is incomplete), `None` — the seed does not follow
/// or `t` is in no span. `key` names a span's path (it carries the media and the wand's facts).
pub fn seed_at(spans: &[HalfSpan], t: i64, step: i64, paths: &WandPaths, key: impl Fn(&HalfSpan) -> u64) -> Option<Option<Sample>> {
    let span = spans.iter().find(|s| s.covers(t))?;
    if t == span.at {
        // the key's own frame is complete from the key alone (wand-rework D3): the position IS the key, and a laid
        // path's first sample is exactly it (the pass lays the key's offset in), so the store is asked for nothing
        // at this frame and no number moves
        return Some(Some(Sample { x: span.x, y: span.y, conf: 100.0, lost: false, found: true }));
    }
    let Some(path) = paths.get(key(span)) else { return Some(None) };
    let i = ((t - span.at).abs() / step.max(1)) as usize;
    // a path shorter than the span is not known there (laid for a shorter span, or stopped)
    Some(path.get(i).copied())
}

/// A following seed's position at the material tick `t` for a mask gesture's PREVIEW (wand-rework D4): the held
/// path of the same reference — the key differing only in the facts — answers the positions, and the region is
/// computed with the dragged tolerance on them. `None` — the seed does not follow or `t` is in no span;
/// `Some(None)` — no held path reaches there, and the frame is incomplete as without the fallback. The export and
/// every non-gesture read take the exact key only (`seed_at`).
pub fn seed_at_preview(spans: &[HalfSpan], t: i64, step: i64, paths: &WandPaths, core: impl Fn(&HalfSpan) -> u64) -> Option<Option<Sample>> {
    let span = spans.iter().find(|s| s.covers(t))?;
    if t == span.at {
        return Some(Some(Sample { x: span.x, y: span.y, conf: 100.0, lost: false, found: true }));
    }
    let Some(path) = paths.same_reference(core(span)).and_then(|k| paths.get(k)) else {
        // a stale entry (the held path was evicted, the reference never laid) is NOT "the seed does not
        // follow": it is the frame incomplete, as without the fallback (the review of W2, MF-1) - the outer
        // None would complete the frame on a seed position nothing answers for
        return Some(None);
    };
    let i = ((t - span.at).abs() / step.max(1)) as usize;
    Some(path.get(i).copied())
}

#[cfg(test)]
mod tests {
    use super::*;

    const STEP: i64 = 3000;

    fn facts() -> WandFacts {
        WandFacts { tol: 20.0, space: WandSpace::Rgb, range: false }
    }

    /// One key at frame 30 of 60: backward to the start, forward to the end; the spans cover every frame once.
    #[test]
    fn one_key_lays_two_spans_over_the_whole_event() {
        let s = half_spans(1, &[(30 * STEP, 0.5, 0.5)], 0, 60 * STEP, STEP);
        assert_eq!(s.len(), 2);
        assert_eq!((s[0].dir, s[0].at, s[0].end), (-1, 30 * STEP, 0));
        assert_eq!((s[1].dir, s[1].at, s[1].end), (1, 30 * STEP, 59 * STEP));
        for f in 0..60 {
            assert_eq!(s.iter().filter(|h| h.covers(f * STEP)).count(), 1 + usize::from(f == 30), "frame {f}");
        }
    }

    /// A key added at frame 50 lays only its own two half-spans: frame 30's spans keep their keys (its forward one, cut
    /// at the midpoint, reads the start of the path laid before), and every frame stays in one span (wand-follow D2).
    #[test]
    fn a_new_key_re_lays_only_its_neighbours() {
        let key = |s: &HalfSpan| path_key(7, (640, 360), s, facts(), STEP);
        let before = half_spans(1, &[(30 * STEP, 0.5, 0.5)], 0, 60 * STEP, STEP);
        let after = half_spans(1, &[(30 * STEP, 0.5, 0.5), (50 * STEP, 0.7, 0.5)], 0, 60 * STEP, STEP);
        let new: Vec<&HalfSpan> = after.iter().filter(|a| !before.iter().any(|b| key(b) == key(a))).collect();
        assert_eq!(new.len(), 2, "only the new key's spans are new: {new:?}");
        assert!(new.iter().all(|s| s.at == 50 * STEP));
        // the store: frame 30's forward path, laid to frame 59, holds the shortened span too
        let paths = WandPaths::default();
        let long: Path = (0..30).map(|i| Sample { x: i as f64, y: 0.0, conf: 80.0, lost: false, found: true }).collect();
        paths.put(key(&before[1]), long);
        let f30 = after.iter().find(|s| s.at == 30 * STEP && s.dir == 1).unwrap();
        assert!(paths.holds(key(f30), f30.len(STEP)), "the cut span is not read from the longer path");
        // the midpoint: frame 30's forward span ends at 40, frame 50's backward one at 41
        let f30 = after.iter().find(|s| s.at == 30 * STEP && s.dir == 1).unwrap();
        let b50 = after.iter().find(|s| s.at == 50 * STEP && s.dir == -1).unwrap();
        assert_eq!((f30.end, b50.end), (40 * STEP, 41 * STEP));
        for f in 0..60 {
            let n = after.iter().filter(|h| h.covers(f * STEP)).count();
            assert_eq!(n, 1 + usize::from(f == 30 || f == 50), "frame {f}");
        }
    }

    /// A seed reads its sample from the covering span's path; a span whose path is not known yet is `Some(None)`.
    #[test]
    fn a_seed_reads_its_path_or_says_it_is_not_known() {
        let spans = half_spans(1, &[(30 * STEP, 0.5, 0.5)], 0, 60 * STEP, STEP);
        let key = |s: &HalfSpan| path_key(7, (640, 360), s, facts(), STEP);
        let paths = WandPaths::default();
        assert_eq!(seed_at(&spans, 10 * STEP, STEP, &paths, key), Some(None));
        let back: Path = (0..=30).map(|i| Sample { x: i as f64, y: 0.0, conf: 80.0, lost: false, found: true }).collect();
        paths.put(key(&spans[0]), back);
        assert_eq!(seed_at(&spans, 10 * STEP, STEP, &paths, key).flatten().map(|s| s.x), Some(20.0));
        assert_eq!(seed_at(&spans, 45 * STEP, STEP, &paths, key), Some(None), "the forward span is not known");
        // a path shorter than its span is not known past its end
        paths.put(key(&spans[1]), (0..5).map(|i| Sample { x: i as f64, y: 1.0, conf: 80.0, lost: false, found: true }).collect());
        assert!(seed_at(&spans, 33 * STEP, STEP, &paths, key).flatten().is_some());
        assert_eq!(seed_at(&spans, 45 * STEP, STEP, &paths, key), Some(None), "past a short path's end");
    }

    /// Test t4808 (wand-follow D9.3): the window of an event under a time-stretch effect is the warp's span from the entry
    /// point, as the plan's position has it — where a speed runs back past the file's start the window starts at the first
    /// frame, never below zero; a reversed event mirrors the stream and stands a frame lower; a blending one takes the frame
    /// after a position that stands between frames, and none after one on the grid.
    #[test]
    fn t4808_the_window_of_a_time_stretched_event() {
        let f = |n: i64| n * STEP;
        // backward from frame 59 at −1 over 60 frames: the run past the start holds the first frame
        assert_eq!(warped_range(Tick(f(59)), (f(-60), 0), false, false, STEP), (0, f(60)));
        assert_eq!(warped_range(Tick(f(59)), (f(-60), 0), false, true, STEP), (0, f(60)), "a speed on the grid: no frame after");
        // −1.5 from frame 59: the same frames, the positions between them
        assert_eq!(warped_range(Tick(f(59)), (f(-90), 0), false, true, STEP), (0, f(60)));
        // half speed from frame 0 over 60 frames: the source's frames 0 to 30 (29.5 rounds up in the warp)
        assert_eq!(warped_range(Tick(0), (0, f(30)), false, false, STEP), (0, f(31)));
        // a file that runs back from a point it does not reach: from frame 10 the run reaches frame 0
        assert_eq!(warped_range(Tick(f(10)), (f(-20), 0), false, false, STEP), (0, f(11)));
        // the entry point between frames, "blend": the frame after the highest position's
        assert_eq!(warped_range(Tick(f(59) + STEP / 2), (f(-60), 0), false, true, STEP), (0, f(61)));
        assert_eq!(warped_range(Tick(f(59) + STEP / 2), (f(-60), 0), false, false, STEP), (0, f(60)));
        // reversed: the mirror of the consumed stream, a frame lower — forward from 0 over 60 frames shows frames 0 to 59
        assert_eq!(warped_range(Tick(0), (0, f(60)), true, false, STEP), (0, f(60)));
        assert_eq!(warped_range(Tick(f(10)), (f(-20), 0), true, false, STEP), (0, f(10)));
        // reversed at −1 from frame 0: the mirror runs ahead of the start, and the first frame is held
        assert_eq!(warped_range(Tick(0), (f(-60), 0), true, false, STEP), (0, f(1)));
    }
}
