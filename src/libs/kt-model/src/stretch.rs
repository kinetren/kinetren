//! The stretch (edge-rate-stretch D2): an edge of an event moves and the event keeps showing the same material — its own
//! speed follows the new length, its curves and holds stay over the same moments of its picture. One rule for the model's
//! check and its mutation; the engine is untouched (a new rate is an ordinary edit of a slot, invariant 3).

use crate::*;
use kt_time::Tick;

/// Which edge a stretch moves: the right edge keeps the start, the left keeps the end.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum StretchEdge {
    Start,
    End,
}

/// The speed limits a stretch keeps (the warp's own range, R.57; a freeze is not stretched).
pub const RATE_MIN: f64 = 0.01;
pub const RATE_MAX: f64 = 32.0;

/// Why a stretch cannot be made.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refused {
    TooShort,
    Rate,
    Frozen,
}

/// The event's (start, duration) after `edge` moves to `to`.
pub fn span_after(c: &ClipEvent, edge: StretchEdge, to: Tick) -> (Tick, Tick) {
    let end = c.start + c.duration;
    match edge {
        StretchEdge::End => (c.start, to - c.start),
        StretchEdge::Start => (to, end - to),
    }
}

/// The event's own speed: its own warp slot (not one inside an arm) with its base rate and its `rate` curve.
fn own_speed(c: &ClipEvent) -> (Option<usize>, f64, Option<&ParamCurve>) {
    match crate::fx_graph::own_warp(&c.fx, &c.fx_in) {
        Some(i) => {
            let base = c.fx[i].warp_rate().unwrap_or(1.0);
            let curve = c.fx_auto.get(i).and_then(|cs| cs.iter().find(|cu| cu.param == "rate"));
            (Some(i), base, curve)
        }
        None => (None, 1.0, None),
    }
}

/// The played length (the event's length less its holds) before and after: the ratio `k = after / before`.
fn ratio(c: &ClipEvent, edge: StretchEdge, to: Tick) -> Result<(i128, i128), Refused> {
    let (_, d) = span_after(c, edge, to);
    if d < MIN_CLIP_DURATION {
        return Err(Refused::TooShort);
    }
    let holds = c.holds_len().0;
    let (before, after) = ((c.duration.0 - holds) as i128, (d.0 - holds) as i128);
    if before <= 0 || after <= 0 {
        return Err(Refused::TooShort);
    }
    Ok((after, before))
}

/// Whether the stretch can be made: the minimum length, a speed within the limits on the base and on every non-zero key
/// of the speed curve, and not a frozen frame (it consumes nothing, so there is no speed to change).
pub fn check(c: &ClipEvent, edge: StretchEdge, to: Tick) -> Result<(), Refused> {
    let (num, den) = ratio(c, edge, to)?;
    let (_, base, curve) = own_speed(c);
    let keys: Vec<f64> = curve.map(|cu| cu.keys.iter().map(|k| k.v).collect()).unwrap_or_default();
    if base == 0.0 && keys.iter().all(|v| *v == 0.0) {
        return Err(Refused::Frozen);
    }
    let scaled = |v: f64| v * den as f64 / num as f64;
    let within = |v: f64| v == 0.0 || (RATE_MIN..=RATE_MAX).contains(&scaled(v).abs());
    if !within(base) || !keys.iter().all(|v| within(*v)) {
        return Err(Refused::Rate);
    }
    Ok(())
}

/// Whether the event is a frozen frame: its own speed is 0 and no key of its speed curve moves it.
pub fn is_frozen(c: &ClipEvent) -> bool {
    let (_, base, curve) = own_speed(c);
    base == 0.0 && curve.is_none_or(|cu| cu.keys.iter().all(|k| k.v == 0.0))
}

/// The event's own speed for display: its base and whether a curve moves it.
pub fn speed_of(c: &ClipEvent) -> (f64, bool) {
    let (_, base, curve) = own_speed(c);
    (base, curve.is_some_and(|cu| !cu.keys.is_empty()))
}

/// The bounds of the played length a stretch may give `c` (the speed limits on the base and every non-zero key):
/// `(least, most)` in ticks of played time.
pub fn played_bounds(c: &ClipEvent) -> (i64, i64) {
    let (_, base, curve) = own_speed(c);
    let free = (c.duration.0 - c.holds_len().0).max(1) as f64;
    let vals: Vec<f64> =
        std::iter::once(base).chain(curve.into_iter().flat_map(|cu| cu.keys.iter().map(|k| k.v))).map(f64::abs).filter(|v| *v > 0.0).collect();
    let hi = vals.iter().cloned().fold(0.0, f64::max);
    let lo = vals.iter().cloned().fold(f64::INFINITY, f64::min);
    if vals.is_empty() {
        return (0, i64::MAX / 4);
    }
    // speed' = v·free/L'  ⇒  L' ≥ v_max·free/32 and L' ≤ v_min·free/0.01
    ((hi * free / RATE_MAX).ceil() as i64, (lo * free / RATE_MIN).floor() as i64)
}

/// The stretch's new base speed for `c` (what the live gesture shows), `None` when it cannot be made.
pub fn speed_after(c: &ClipEvent, edge: StretchEdge, to: Tick) -> Option<f64> {
    let (num, den) = ratio(c, edge, to).ok()?;
    Some(own_speed(c).1 * den as f64 / num as f64)
}

/// The stretch's mutation on one event (the caller checked it). Returns the index of a speed slot it inserted.
pub(crate) fn apply(c: &mut ClipEvent, edge: StretchEdge, to: Tick) -> Option<usize> {
    let Ok((num, den)) = ratio(c, edge, to) else { return None };
    let (start, duration) = span_after(c, edge, to);
    let si = c.source_in.0 as i128;
    // the axis of the event's own curves and holds: `source_in + (a − source_in)·k`, in integer ticks (invariant 11)
    let map = |a: Tick| -> Tick {
        let x = (a.0 as i128 - si) * num;
        let q = if x >= 0 { (x + den / 2) / den } else { (x - den / 2) / den };
        Tick((si + q) as i64)
    };
    for cu in c.curves_mut() {
        for k in cu.keys.iter_mut() {
            k.t = map(k.t);
        }
    }
    for h in c.holds.iter_mut() {
        h.at = map(h.at);
    }
    let scale = den as f64 / num as f64;
    let added = match crate::fx_graph::own_warp(&c.fx, &c.fx_in) {
        Some(i) => {
            let base = c.fx[i].warp_rate().unwrap_or(1.0);
            c.fx[i].set_warp_rate(base * scale);
            if let Some(cs) = c.fx_auto.get_mut(i) {
                for cu in cs.iter_mut().filter(|cu| cu.param == "rate") {
                    for k in cu.keys.iter_mut() {
                        k.v *= scale;
                    }
                }
            }
            None
        }
        None => {
            let f = FxInstance::plugin("slowed")?;
            let at = c.add_time_slot(f);
            c.fx[at].set_warp_rate(scale);
            if c.fx_auto.len() < c.fx.len() && !c.fx_auto.is_empty() {
                c.fx_auto.resize(c.fx.len(), Vec::new());
            }
            if c.fx_bypass.len() < c.fx.len() && !c.fx_bypass.is_empty() {
                c.fx_bypass.resize(c.fx.len(), false);
            }
            Some(at)
        }
    };
    c.start = start;
    c.duration = duration;
    added
}
