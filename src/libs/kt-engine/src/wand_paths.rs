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
//!   x, y), the wand's tolerance, space and range, the direction, the span's last tick, the frame step and `FOLLOW_REV`.
//! - **The store** keeps paths by key, bounded by bytes on the ledger (`Tenant::WandPaths`); at rest a known path costs a
//!   binary search per seed per frame (invariant 12).

use kt_fx::wand_follow::Sample;
use kt_model::{CurveSource, Mask, MaskShape, Seed, WandSpace};
use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Mutex};

/// The follow's code version: a change of the matcher or the step moves it, and every stored path is laid again.
pub const FOLLOW_REV: u64 = 1;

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

/// The key of a half-span's path: the media's identity at the analysis size, the span, the wand's facts, the step and
/// `FOLLOW_REV` — nothing else.
pub fn path_key(ident: u64, analysis: (u32, u32), span: &HalfSpan, w: WandFacts, step: i64) -> u64 {
    let words: [u64; 12] = [
        FOLLOW_REV,
        ident,
        analysis.0 as u64,
        analysis.1 as u64,
        span.at as u64,
        span.x.to_bits(),
        span.y.to_bits(),
        span.dir as u64,
        span.end as u64,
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

/// The samples of one half-span, from its reference outward.
pub type Path = Arc<[Sample]>;

/// The known paths, by key, bounded by bytes (oldest first out).
pub struct WandPaths {
    inner: Mutex<Store>,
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
        WandPaths { inner: Mutex::new(Store { map: HashMap::new(), order: VecDeque::new(), bytes: 0, account: None }) }
    }
}

impl WandPaths {
    pub fn get(&self, key: u64) -> Option<Path> {
        self.inner.lock().unwrap().map.get(&key).cloned()
    }

    pub fn contains(&self, key: u64) -> bool {
        self.inner.lock().unwrap().map.contains_key(&key)
    }

    pub fn put(&self, key: u64, path: Path) {
        let mut s = self.inner.lock().unwrap();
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
        let b = s.bytes;
        s.account.get_or_insert_with(|| kt_time::mem::open(kt_time::mem::Tenant::WandPaths, 0)).set(b);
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
    let Some(path) = paths.get(key(span)) else { return Some(None) };
    let i = ((t - span.at).abs() / step.max(1)) as usize;
    Some(path.get(i.min(path.len().saturating_sub(1))).copied())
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

    /// A key added at frame 50 re-lays only the half-spans around it: the backward span of frame 30 keeps its key, the
    /// forward one is cut at the midpoint, and frame 50 lays its own two (wand-follow D2).
    #[test]
    fn a_new_key_re_lays_only_its_neighbours() {
        let key = |s: &HalfSpan| path_key(7, (640, 360), s, facts(), STEP);
        let before = half_spans(1, &[(30 * STEP, 0.5, 0.5)], 0, 60 * STEP, STEP);
        let after = half_spans(1, &[(30 * STEP, 0.5, 0.5), (50 * STEP, 0.7, 0.5)], 0, 60 * STEP, STEP);
        let kept: Vec<u64> = before.iter().map(key).filter(|k| after.iter().map(key).any(|a| a == *k)).collect();
        assert_eq!(kept, vec![key(&before[0])], "only the backward span of frame 30 should stay");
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
        let back: Path = (0..=30).map(|i| Sample { x: i as f64, y: 0.0, conf: 80.0, lost: false }).collect();
        paths.put(key(&spans[0]), back);
        assert_eq!(seed_at(&spans, 10 * STEP, STEP, &paths, key).flatten().map(|s| s.x), Some(20.0));
        assert_eq!(seed_at(&spans, 45 * STEP, STEP, &paths, key), Some(None), "the forward span is not known");
    }
}
