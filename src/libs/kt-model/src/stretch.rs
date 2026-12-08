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
pub fn ratio(c: &ClipEvent, edge: StretchEdge, to: Tick) -> Result<(i128, i128), Refused> {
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

/// The edge of the named event that stands still: its start for a stretch of the end, its end for one of the start.
pub fn fixed_edge(c: &ClipEvent, edge: StretchEdge) -> Tick {
    match edge {
        StretchEdge::End => c.start,
        StretchEdge::Start => c.start + c.duration,
    }
}

/// `x·num/den` rounded to the nearest tick (integer arithmetic, invariant 11).
fn scaled(x: i128, num: i128, den: i128) -> i128 {
    let y = x * num;
    if y >= 0 { (y + den / 2) / den } else { (y - den / 2) / den }
}

/// A link partner's (start, duration) under the named event's stretch (S1, S1b): each of its edges moves from the named
/// event's fixed edge `fixed` by `k` times its distance from it in PLAYED time, plus the partner's own holds between
/// `fixed` and the edge, which keep their length — so a pair whose halves both hold a second ends together, and an
/// L-cut's tail and a J-cut's lead scale with the picture.
pub fn member_span(m: &ClipEvent, fixed: Tick, num: i128, den: i128) -> (Tick, Tick) {
    let f = fixed.0 as i128;
    // the partner's holds as windows on the timeline
    let holds: Vec<(i128, i128)> = crate::hold_windows(m)
        .into_iter()
        .map(|(_, x, len)| ((m.start.0 + x) as i128, (m.start.0 + x + len) as i128))
        .collect();
    let map = |t: Tick| -> i64 {
        let t = t.0 as i128;
        let (lo, hi) = if t >= f { (f, t) } else { (t, f) };
        let held: i128 = holds.iter().map(|(a, b)| (hi.min(*b) - lo.max(*a)).max(0)).sum();
        let sign = if t >= f { 1 } else { -1 };
        let played = (t - f) - sign * held;
        (f + scaled(played, num, den) + sign * held) as i64
    };
    let (s, e) = (map(m.start), map(m.start + m.duration));
    (Tick(s), Tick(e - s))
}

/// Whether one member can take the stretch by `k = num/den` to `duration`: the minimum length, a speed within the
/// limits on the base and on every non-zero key, and not a frozen frame (it consumes nothing: no speed to change).
pub fn check_member(c: &ClipEvent, num: i128, den: i128, duration: Tick) -> Result<(), Refused> {
    if duration < MIN_CLIP_DURATION {
        return Err(Refused::TooShort);
    }
    if is_frozen(c) {
        return Err(Refused::Frozen);
    }
    let (_, base, curve) = own_speed(c);
    let scaled = |v: f64| v * den as f64 / num as f64;
    let within = |v: f64| v == 0.0 || (RATE_MIN..=RATE_MAX).contains(&scaled(v).abs());
    let keys_ok = curve.is_none_or(|cu| cu.keys.iter().all(|k| within(k.v)));
    if !within(base) || !keys_ok {
        return Err(Refused::Rate);
    }
    Ok(())
}

/// Whether the named event's stretch can be made (alone; the command checks its partners with the same `k`).
pub fn check(c: &ClipEvent, edge: StretchEdge, to: Tick) -> Result<(), Refused> {
    let (num, den) = ratio(c, edge, to)?;
    check_member(c, num, den, span_after(c, edge, to).1)
}

/// Whether the event is a frozen frame: its own speed is 0 and no key of its speed curve moves it.
pub fn is_frozen(c: &ClipEvent) -> bool {
    let (slot, base, curve) = own_speed(c);
    // a curve drives the speed where one exists: its keys decide, not the base under it (M1)
    match curve.filter(|cu| !cu.keys.is_empty()) {
        Some(cu) => cu.keys.iter().all(|k| k.v == 0.0),
        None => slot.is_some() && base == 0.0,
    }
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

/// The stretch's mutation on one member (the caller checked it): its new place `(start, duration)`, its speed and its
/// speed curve's values divided by `k = num/den`, the axis of its own curves and holds mapped `a ↦ si + (a − si)·k` — exact,
/// as both lie on the axis without holds (`expand_holds`), which scales by exactly `k` while the holds keep their length
/// — plus `(k − 1)·frame_step` for the keys of a reversed event, whose curve axis reads `si + d − frame_step − u` (its
/// holds' places, `hold_offset`, have no frame step). A slot it inserted is
/// returned.
pub(crate) fn apply_member(c: &mut ClipEvent, num: i128, den: i128, place: (Tick, Tick), frame_step: i64) -> Option<usize> {
    let si = c.source_in.0 as i128;
    let rev = if c.reversed { scaled(frame_step as i128, num - den, den) } else { 0 };
    let axis = |a: Tick| -> Tick { Tick((si + scaled(a.0 as i128 - si, num, den)) as i64) };
    for cu in c.curves_mut() {
        // (original tick, new tick) of the key before
        let mut prev: Option<(Tick, Tick)> = None;
        for k in cu.keys.iter_mut() {
            let was = k.t;
            k.t = axis(k.t) + Tick(rev as i64);
            // a squeeze can bring two keys that stood apart onto one tick: they stay one tick apart, in order (M3);
            // keys that stood on one tick on purpose (a step) stay together (N2)
            if let Some((pw, pn)) = prev {
                if was == pw {
                    k.t = pn;
                } else if k.t <= pn {
                    k.t = pn + Tick(1);
                }
            }
            prev = Some((was, k.t));
        }
    }
    // a hold's place on the axis has no frame step, reversed or not (`hold_offset`, N1)
    for h in c.holds.iter_mut() {
        h.at = axis(h.at);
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
    (c.start, c.duration) = place;
    added
}
