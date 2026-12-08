//! The one shift rule (ripple-and-trim-modes D1): everything at or after an edit point moves by a signed length, in one
//! batch, or the ripple is refused naming what stands in the way.
//!
//! The boundary is ONE tick for every track (F-TL-001: Vegas's per-track "edge of the edited event" desyncs a pair that
//! was a frame off). The plan is pure — a function of the project — and `apply_batch` validates it as a whole, so one
//! refusal leaves the project untouched. It works in the reel the edit was made in: the root, or one expanded band.

use crate::*;
use kt_time::{Tick, TickRange};

/// Which tracks a ripple moves (the owner's G7: affected tracks, or all).
#[derive(Clone, Debug, PartialEq)]
pub enum RippleTracks {
    /// The tracks the edit touched.
    Affected(Vec<(LaneKind, u32)>),
    /// Every track of the reel, camera tracks included.
    All,
}

/// The scope of a ripple: its tracks, and whether markers and named areas follow (`refs`).
#[derive(Clone, Debug, PartialEq)]
pub struct RippleScope {
    pub tracks: RippleTracks,
    pub refs: bool,
}

/// Why a ripple did not happen; each names its obstacle (UI rule 16: shown as an error, with where to look).
#[derive(Clone, Debug, PartialEq)]
pub enum RippleRefusal {
    /// An event spanning the point on a track in scope would be overlapped by the tail coming left (Q1 a).
    Spanning { clip: ClipId },
    /// A link group with a member on a locked track would part.
    LockedPartner { clip: ClipId },
    /// A marker would land on the tick of a marker that does not move (a marker's address is its tick).
    MarkerCollision { moving: Tick, standing: Tick },
    /// A foreign placeholder spans the point and would be overlapped.
    ForeignOverlap { key: u64 },
    /// A layer in reference mode would lose its pieces: its targets move, its reference does not.
    LayerDetached { morpher: MorphId, reference: String },
    /// A link partner on a row the ripple does not move lands over an event standing there (D1).
    PartnerCollision { clip: ClipId, with: ClipId },
    /// A morph block or camera event starts or ends inside the span a ripple to the left removes (D1, R3).
    BlockInSpan { kind: LaneKind, start: Tick },
    /// A marker (or a range marker's start or end) lies inside the span a ripple to the left removes.
    MarkerInSpan { at: Tick },
    /// A named area starts or ends inside the span a ripple to the left removes.
    AreaInSpan { name: String },
    /// The batch before the ripple is refused by the model: its own reason.
    Invalid(String),
}

/// A ripple's commands and what it says about itself.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RipplePlan {
    pub cmds: Vec<Command>,
    /// Locked tracks of the scope that stayed (the status line names them).
    pub locked: Vec<TrackId>,
    /// Events moved, and the farthest tick a moved object now reaches (the status line, D8).
    pub moved: usize,
    pub farthest: Tick,
}

/// The plan of a ripple at `at` by `delta` in `scope`, inside the reel of `band` (`None` — the root; `bands` are the
/// expanded bands of the bench `p`, whose rows belong to no other reel).
pub fn ripple_plan(
    p: &Project,
    at: Tick,
    delta: Tick,
    scope: &RippleScope,
    band: Option<&Band>,
    bands: &[Band],
) -> Result<RipplePlan, RippleRefusal> {
    let mut plan = RipplePlan::default();
    if delta.0 == 0 {
        return Ok(plan);
    }
    let root = band.is_none();
    let in_reel = |k: LaneKind, l: u32| match band {
        Some(b) => b.owns(k, l),
        None => !bands.iter().any(|b| b.owns(k, l)),
    };
    let locked = |k: LaneKind, l: u32| p.track_at(k, l).is_some_and(|t| t.lock);
    let listed = |k: LaneKind, l: u32| match &scope.tracks {
        RippleTracks::All => true,
        RippleTracks::Affected(rows) => rows.contains(&(k, l)),
    };
    // the rows a ripple moves: in the reel, in the scope, not locked (a locked one stays and is named)
    let moves = |k: LaneKind, l: u32| in_reel(k, l) && listed(k, l) && !locked(k, l);
    for (k, l) in p.rows() {
        if in_reel(k, l) && listed(k, l) && locked(k, l)
            && let Some(t) = p.track_at(k, l)
        {
            plan.locked.push(t.id);
        }
    }
    let end_of = |s: Tick, d: Tick| s + d;
    let far = |t: Tick, plan: &mut RipplePlan| plan.farthest = plan.farthest.max(t);
    let lands = at + delta;
    // a ripple to the left removes `[lands, at)`: what starts or ends strictly inside it, or is exactly it, is an obstacle;
    // what covers it from `lands` or before to `at` or after, with something left, shrinks by it (R3, N1: a camera event
    // trimmed to the deleted event's end ends AT `at` and shrinks)
    let covers = |s: Tick, e: Tick| delta.0 < 0 && s <= lands && e >= at && (e - s).0 > -delta.0;
    let in_freed = |s: Tick, e: Tick| delta.0 < 0 && s < at && e > lands && !covers(s, e);
    // the end moves with the tail: past the point, or at it when the ripple removes time
    let shrinks = |e: Tick| e > at || (delta.0 < 0 && e == at);

    // one pass lays the link groups out (a per-group scan of the project is a cost per event, builder-cost-guard)
    let mut groups: std::collections::HashMap<GroupId, Vec<&ClipEvent>> = std::collections::HashMap::new();
    for c in p.clips.iter() {
        if let Some(g) = c.link_group {
            groups.entry(g).or_default().push(c);
        }
    }

    // ---- events: every event at or after the point on a moving row, each link group once -------------------------
    let mut groups_done: std::collections::HashSet<GroupId> = std::collections::HashSet::new();
    let mut moving: std::collections::HashSet<ClipId> = std::collections::HashSet::new();
    let mut ids: Vec<&ClipEvent> = p.clips.iter().filter(|c| c.start >= at && moves(lane_key_of(c.kind), c.lane)).collect();
    ids.sort_by_key(|c| c.id);
    for c in ids {
        let members: Vec<&ClipEvent> = match c.link_group {
            Some(g) => {
                if !groups_done.insert(g) {
                    continue;
                }
                groups.get(&g).cloned().unwrap_or_else(|| vec![c])
            }
            None => vec![c],
        };
        // the pair never parts: a member on a locked track refuses the ripple
        if let Some(m) = members.iter().find(|m| locked(lane_key_of(m.kind), m.lane)) {
            return Err(RippleRefusal::LockedPartner { clip: m.id });
        }
        // `MoveClip` moves the partners by the same offset: one command per group, by its smallest id
        let anchor = members.iter().min_by_key(|m| m.id).copied().unwrap_or(c);
        plan.cmds.push(Command::MoveClip { id: anchor.id, new_start: anchor.start + delta, new_lane: anchor.lane });
        for m in &members {
            moving.insert(m.id);
            far(end_of(m.start, m.duration) + delta, &mut plan);
        }
        plan.moved += members.len();
    }
    // the tail coming left meets what stands on a moving row and reaches past where the tail lands (Q1 a)
    if delta.0 < 0
        && let Some(c) = p.clips.iter().find(|c| {
            !moving.contains(&c.id) && moves(lane_key_of(c.kind), c.lane) && c.start < at && end_of(c.start, c.duration) > lands
        })
    {
        return Err(RippleRefusal::Spanning { clip: c.id });
    }
    // a partner on a row the ripple does not move lands over what stands there (D1: refused, named)
    for m in p.clips.iter().filter(|m| moving.contains(&m.id) && !moves(lane_key_of(m.kind), m.lane)) {
        let (s0, e0) = (m.start, end_of(m.start, m.duration));
        let (s1, e1) = (s0 + delta, e0 + delta);
        if let Some(c) = p.clips.iter().find(|c| {
            !moving.contains(&c.id)
                && c.kind == m.kind
                && c.lane == m.lane
                && c.start < e1
                && end_of(c.start, c.duration) > s1
                && !(c.start < e0 && end_of(c.start, c.duration) > s0)
        }) {
            return Err(RippleRefusal::PartnerCollision { clip: m.id, with: c.id });
        }
    }

    // ---- service rows: morph blocks and camera events follow the clip rule ----------------------------------------
    for m in p.morphers.iter().filter(|m| moves(LaneKind::Morph, m.lane)) {
        let end = end_of(m.start, m.duration);
        let mut n = m.clone();
        if m.start >= at {
            n.start = m.start + delta;
        } else if in_freed(m.start, end) {
            return Err(RippleRefusal::BlockInSpan { kind: LaneKind::Morph, start: m.start });
        } else if shrinks(end) {
            n.duration = Tick((m.duration.0 + delta.0).max(MIN_CLIP_DURATION.0));
        } else {
            continue;
        }
        far(end_of(n.start, n.duration), &mut plan);
        plan.cmds.push(Command::SetMorpher(n));
    }
    for c in p.cameras.iter().filter(|c| moves(LaneKind::Camera, c.lane)) {
        let end = end_of(c.start, c.duration);
        let mut n = c.clone();
        if c.start >= at {
            n.start = c.start + delta;
        } else if in_freed(c.start, end) {
            return Err(RippleRefusal::BlockInSpan { kind: LaneKind::Camera, start: c.start });
        } else if shrinks(end) {
            n.duration = Tick((c.duration.0 + delta.0).max(MIN_CLIP_DURATION.0));
        } else {
            continue;
        }
        far(end_of(n.start, n.duration), &mut plan);
        plan.cmds.push(Command::SetCamera(n));
    }

    // ---- the root's own: foreign placeholders, the editing end, markers and areas ---------------------------------
    if root {
        for f in p.foreign.iter().filter(|f| moves(lane_key_of(f.kind), f.lane)) {
            let end = end_of(f.start, f.duration);
            if f.start >= at {
                plan.cmds.push(Command::MoveForeign { key: f.key, start: f.start + delta });
                far(end + delta, &mut plan);
            } else if delta.0 < 0 && end > at + delta {
                return Err(RippleRefusal::ForeignOverlap { key: f.key });
            }
        }
        if let Some(e) = p.timeline_end.filter(|e| *e >= at) {
            plan.cmds.push(Command::SetTimelineEnd { end: Some(e + delta) });
        }
    }
    if root && scope.refs {
        // ordered so that none runs into a neighbour that has not moved yet: ascending going left, descending going right
        // a point marker strictly inside (one at `lands` stays: the tail comes up to it); a range by its two ends
        let inside = |m: &&Marker| {
            if m.duration.0 == 0 { delta.0 < 0 && m.t > lands && m.t < at } else { m.t < at && in_freed(m.t, end_of(m.t, m.duration)) }
        };
        if let Some(m) = p.markers.iter().find(inside) {
            return Err(RippleRefusal::MarkerInSpan { at: m.t });
        }
        let mut after: Vec<&Marker> = p.markers.iter().filter(|m| m.t >= at).collect();
        after.sort_by_key(|m| m.t);
        if delta.0 > 0 {
            after.reverse();
        }
        for m in &after {
            let to = m.t + delta;
            if let Some(s) = p.markers.iter().find(|s| s.t < at && s.t == to) {
                return Err(RippleRefusal::MarkerCollision { moving: m.t, standing: s.t });
            }
            plan.cmds.push(Command::MoveMarker { from: m.t, to });
            far(end_of(to, m.duration), &mut plan);
        }
        // a range over the point keeps covering the same material: its end moves
        for m in p.markers.iter().filter(|m| m.t < at && m.duration.0 > 0 && shrinks(end_of(m.t, m.duration))) {
            plan.cmds.push(Command::SetMarkerDuration { at: m.t, duration: Tick((m.duration.0 + delta.0).max(0)) });
        }
        for a in &p.areas {
            let end = end_of(a.start, a.duration);
            let (start, duration) = if a.start >= at {
                (a.start + delta, a.duration)
            } else if in_freed(a.start, end) {
                return Err(RippleRefusal::AreaInSpan { name: a.name.clone() });
            } else if shrinks(end) {
                (a.start, Tick((a.duration.0 + delta.0).max(MIN_CLIP_DURATION.0)))
            } else {
                continue;
            };
            plan.cmds.push(Command::SetAreaRange { name: a.name.clone(), start, duration });
        }
    }

    // ---- a layer in reference mode must not lose its pieces (morpher delta) ---------------------------------------
    if !(root && scope.refs) && !moving.is_empty() {
        for m in p.morphers.iter() {
            let refs: Vec<(String, TickRange)> = match &m.targets {
                MorphTargets::Marks { names } => names.iter().filter_map(|n| p.named_range(n).map(|r| (n.clone(), r))).collect(),
                MorphTargets::Areas { names } => names
                    .iter()
                    .filter_map(|n| p.areas.iter().find(|a| &a.name == n).map(|a| (n.clone(), TickRange::new(a.start, a.start + a.duration))))
                    .collect(),
                _ => continue,
            };
            for (name, r) in refs {
                // a moving event under the reference leaves it, one coming in from after it enters it: both change
                // the layer's pieces
                let over = |s: Tick, e: Tick| s < r.end && e > r.start;
                let under = p.clips.iter().any(|c| {
                    let e = end_of(c.start, c.duration);
                    moving.contains(&c.id) && (over(c.start, e) || over(c.start + delta, e + delta))
                });
                if under {
                    return Err(RippleRefusal::LayerDetached { morpher: m.id, reference: name });
                }
            }
        }
    }
    Ok(plan)
}

/// Does a ripple in `scope` move the row (`kind`, `lane`): in the reel of `band`, in the scope, not locked.
pub fn moves_row(p: &Project, scope: &RippleScope, band: Option<&Band>, bands: &[Band], kind: LaneKind, lane: u32) -> bool {
    let in_reel = match band {
        Some(b) => b.owns(kind, lane),
        None => !bands.iter().any(|b| b.owns(kind, lane)),
    };
    let listed = match &scope.tracks {
        RippleTracks::All => true,
        RippleTracks::Affected(rows) => rows.contains(&(kind, lane)),
    };
    in_reel && listed && !p.track_at(kind, lane).is_some_and(|t| t.lock)
}

/// Two plans of one batch as one (the status line counts them together).
fn joined(mut a: RipplePlan, b: RipplePlan) -> RipplePlan {
    a.cmds.extend(b.cmds);
    for t in b.locked {
        if !a.locked.contains(&t) {
            a.locked.push(t);
        }
    }
    a.moved += b.moved;
    a.farthest = a.farthest.max(b.farthest);
    a
}

/// A rippled delete (D1, D4): `delete` (the app's batch: the events, their partners, `restore_handles`) and, per freed
/// span of the deleted events `deleted`, right to left, the ripple that closes it. The span is measured AFTER the handles
/// came back (F-TL-001 "What gets in the way"): a left neighbour that took its handle back ends inside the span, and the
/// tail lands at that end, not short of it.
pub fn rippled_delete(
    m: &TimelineModel,
    delete: Vec<Command>,
    deleted: &[ClipId],
    scope: &RippleScope,
    band: Option<&Band>,
) -> Result<RipplePlan, RippleRefusal> {
    let spans: Vec<(Tick, Tick)> =
        m.project().clips.iter().filter(|c| deleted.contains(&c.id)).map(|c| (c.start, c.start + c.duration)).collect();
    rippled_spans(m, delete, spans, scope, band)
}

/// The ripples that close the freed `spans` after the batch `base` (empty: the spans were freed by an edit already
/// made — the post-edit ripple, D2), right to left, joined after `base`. A span is measured against what `base` leaves:
/// an event of a moving row that starts before the span and ends inside it shortens the ripple to its end.
pub fn rippled_spans(
    m: &TimelineModel,
    base: Vec<Command>,
    mut spans: Vec<(Tick, Tick)>,
    scope: &RippleScope,
    band: Option<&Band>,
) -> Result<RipplePlan, RippleRefusal> {
    spans.sort();
    let mut merged: Vec<(Tick, Tick)> = Vec::new();
    for (s, e) in spans {
        match merged.last_mut() {
            Some(last) if s <= last.1 => last.1 = last.1.max(e),
            _ => merged.push((s, e)),
        }
    }
    let mut plan = RipplePlan { cmds: base, ..Default::default() };
    for (s, e) in merged.into_iter().rev() {
        let after = m.preview(&plan.cmds).map_err(|e| RippleRefusal::Invalid(e.to_string()))?;
        let moving = |c: &&ClipEvent| moves_row(&after, scope, band, m.bands(), lane_key_of(c.kind), c.lane);
        // the point: where the first event standing in the span after the batch starts — a right neighbour that took
        // its handle back (R1) — or the span's end
        let point = after.clips.iter().filter(moving).map(|c| c.start).filter(|t| *t >= s && *t < e).min().unwrap_or(e);
        let reaches = after
            .clips
            .iter()
            .filter(|c| moves_row(&after, scope, band, m.bands(), lane_key_of(c.kind), c.lane) && c.start < s)
            .map(|c| c.start + c.duration)
            .filter(|end| *end > s && *end <= e)
            .max()
            .unwrap_or(s);
        if reaches >= point {
            continue;
        }
        plan = joined(plan, ripple_plan(&after, point, reaches - point, scope, band, m.bands())?);
    }
    Ok(plan)
}

/// A rippled region cut (D4): the interior of `[a, b)` goes from every event of a moving row and the tail closes it,
/// keeping identities (invariant 3): an event over `b` is `Split` at `b` (the right half keeps the link group by Split's
/// rule) and its left part `TrimEnd` to `a` (it keeps its id); one inside is removed; nothing is re-created.
pub fn rippled_region_cut(
    m: &TimelineModel,
    a: Tick,
    b: Tick,
    scope: &RippleScope,
    band: Option<&Band>,
    next_clip: &mut u64,
    next_group: &mut u64,
) -> Result<RipplePlan, RippleRefusal> {
    let p = m.project();
    // the splits first: a trim acts on the whole link group, and a partner trimmed before its own split would lose its
    // right part
    let (mut cmds, mut trims) = (Vec::new(), Vec::new());
    let mut groups: std::collections::HashMap<GroupId, GroupId> = std::collections::HashMap::new();
    let mut clips: Vec<&ClipEvent> = p
        .clips
        .iter()
        .filter(|c| moves_row(p, scope, band, m.bands(), lane_key_of(c.kind), c.lane) && c.start < b && c.start + c.duration > a)
        .collect();
    clips.sort_by_key(|c| c.id);
    for c in clips {
        let end = c.start + c.duration;
        let left = a - c.start >= MIN_CLIP_DURATION;
        let right = end - b >= MIN_CLIP_DURATION;
        match (left, right) {
            (false, false) => trims.push(Command::RemoveClip { id: c.id }),
            (true, false) => trims.push(Command::TrimEnd { id: c.id, new_end: a }),
            (false, true) => trims.push(Command::TrimStart { id: c.id, new_start: b }),
            (true, true) => {
                let new_group = c.link_group.map(|g| {
                    *groups.entry(g).or_insert_with(|| {
                        let ng = GroupId(*next_group);
                        *next_group += 1;
                        ng
                    })
                });
                let new_id = ClipId(*next_clip);
                *next_clip += 1;
                cmds.push(Command::Split { id: c.id, at: b, new_id, new_group });
                cmds.push(Command::NoteBirth { child: new_id, parent: c.id });
                trims.push(Command::TrimEnd { id: c.id, new_end: a });
            }
        }
    }
    cmds.extend(trims);
    let after = m.preview(&cmds).map_err(|e| RippleRefusal::Invalid(e.to_string()))?;
    let tail = ripple_plan(&after, b, a - b, scope, band, m.bands())?;
    Ok(joined(RipplePlan { cmds, ..Default::default() }, tail))
}

/// The butt-joined neighbours of `c` on its row: the one ending where it starts, the one starting where it ends.
fn butt_neighbours<'a>(p: &'a Project, c: &ClipEvent) -> (Option<&'a ClipEvent>, Option<&'a ClipEvent>) {
    let row = |x: &ClipEvent| x.id != c.id && x.kind == c.kind && x.lane == c.lane;
    let end = c.start + c.duration;
    (
        p.clips.iter().find(|x| row(x) && x.start + x.duration == c.start),
        p.clips.iter().find(|x| row(x) && x.start == end),
    )
}

/// How far the start of `c` may move by `d` and keep its material and its minimum length (a trim of its start): the
/// slice must fit the source (`slice_fits_source`, the one rule of a piece — a warped event's along its own map).
fn start_room(c: &ClipEvent, d: i64) -> i64 {
    let end = c.start + c.duration;
    let d = d.min(c.duration.0 - MIN_CLIP_DURATION.0);
    let fits = |d: i64| slice_fits_source(c, TickRange::new(c.start + Tick(d), end));
    if d >= 0 || fits(d) {
        return d;
    }
    // `lo` does not fit, `hi` does (no move fits)
    let (mut lo, mut hi) = (d, 0);
    while hi - lo > 1 {
        let mid = lo + (hi - lo) / 2;
        if fits(mid) {
            hi = mid;
        } else {
            lo = mid;
        }
    }
    hi
}

/// The members of `c`'s link group (`c` alone without one): a trim acts on all of them.
fn group_of<'a>(p: &'a Project, c: &'a ClipEvent) -> Vec<&'a ClipEvent> {
    match c.link_group {
        Some(g) => p.clips.iter().filter(|m| m.link_group == Some(g)).collect(),
        None => vec![c],
    }
}

/// How far the start of `c`'s whole link group may move by `d` (`start_room` over every member); going left, also up to
/// the end of the event before each member on its own row (N3: an L-cut's partner must not run over its neighbour), the
/// events of `with` (the other side of the gesture, which moves with it) aside.
fn group_start_room(p: &Project, c: &ClipEvent, d: i64, with: &[ClipId]) -> i64 {
    group_of(p, c).into_iter().fold(d, |d, m| {
        let d = start_room(m, d);
        if d >= 0 {
            return d;
        }
        let before = p
            .clips
            .iter()
            .filter(|x| x.kind == m.kind && x.lane == m.lane && !with.contains(&x.id) && x.link_group.is_none_or(|g| Some(g) != m.link_group))
            .filter(|x| x.id != m.id && x.start + x.duration <= m.start)
            .map(|x| (x.start + x.duration).0)
            .max();
        before.map_or(d, |e| d.max(e - m.start.0))
    })
}

/// How far the end of `c`'s whole link group may move right by `d`: every member's material end (`trim_max_end_in`, the
/// trim's own limit; a member with no known length has no stop), the start of the event after each member on its own row
/// (N3), the events of `with` aside, and the minimum length going left.
fn group_end_room(p: &Project, c: &ClipEvent, d: i64, with: &[ClipId]) -> i64 {
    group_of(p, c).into_iter().fold(d, |d, m| {
        let end = (m.start + m.duration).0;
        if d >= 0 {
            let max = trim_max_end_in(m, p.media_duration(m.media)).0.max(end);
            let next = p
                .clips
                .iter()
                .filter(|x| x.kind == m.kind && x.lane == m.lane && !with.contains(&x.id) && x.link_group.is_none_or(|g| Some(g) != m.link_group))
                .filter(|x| x.id != m.id && x.start.0 >= end)
                .map(|x| x.start.0)
                .min()
                .unwrap_or(i64::MAX);
            d.min(max - end).min(next - end)
        } else {
            d.max(MIN_CLIP_DURATION.0 - m.duration.0)
        }
    })
}

/// The ids of `c`'s link group.
fn group_ids(p: &Project, c: &ClipEvent) -> Vec<ClipId> {
    group_of(p, c).into_iter().map(|m| m.id).collect()
}

/// A roll at the plain cut after `a` (D5): `a`'s end and the next event's start move together by `d`, clamped for every
/// member of both link groups by its minimum length, its material (the left side's end, the right side's start) and its
/// own neighbour on its row. `None`: no butt-joined neighbour, or a transition lives at the joint. Returns the batch and
/// the `d` it took.
pub fn roll_batch(p: &Project, a: ClipId, d: Tick) -> Option<(Vec<Command>, Tick)> {
    let ca = p.clips.iter().find(|c| c.id == a)?;
    let (_, right) = butt_neighbours(p, ca);
    let cb = right?;
    if p.transitions.iter().any(|t| t.a == Some(ca.id) && t.b == Some(cb.id)) {
        return None;
    }
    let joint = cb.start;
    // both materials, both minimums and each member's own neighbour, for every member of both link groups (D5, N3)
    let d = group_end_room(p, ca, d.0, &group_ids(p, cb));
    let d = group_start_room(p, cb, d, &group_ids(p, ca));
    if d == 0 {
        return Some((Vec::new(), Tick::ZERO));
    }
    let at = joint + Tick(d);
    // the shrinking side first: no moment of the batch has the two overlap
    let (shrink, grow) = if d > 0 {
        (Command::TrimStart { id: cb.id, new_start: at }, Command::TrimEnd { id: ca.id, new_end: at })
    } else {
        (Command::TrimEnd { id: ca.id, new_end: at }, Command::TrimStart { id: cb.id, new_start: at })
    };
    Some((vec![shrink, grow], Tick(d)))
}

/// A slide of `id` by `d` (D5): the event moves, its butt-joined neighbours trim — the left one's end follows its start,
/// the right one's start its end; a neighbour that does not touch is not touched. Clamped by the neighbours' minimum
/// length and the right neighbour's material start. Returns the batch and the `d` it took.
pub fn slide_batch(p: &Project, id: ClipId, d: Tick) -> Option<(Vec<Command>, Tick)> {
    let c = p.clips.iter().find(|c| c.id == id)?;
    let (left, right) = butt_neighbours(p, c);
    let mut d = d.0;
    // the sliding event's group moves with the gesture: it is no neighbour of the trimmed ones
    let moving = group_ids(p, c);
    if let Some(l) = left {
        d = group_end_room(p, l, d, &moving);
    }
    if let Some(r) = right {
        d = group_start_room(p, r, d, &moving);
    }
    // the sliding event's partners move whole with it (`MoveClip` moves the group): each stops at its own neighbour on
    // its row, the trimmed neighbours' groups aside (N4)
    let trimmed: Vec<ClipId> =
        left.into_iter().chain(right).flat_map(|x| group_ids(p, x)).chain(moving.iter().copied()).collect();
    for m in group_of(p, c).into_iter().filter(|m| m.id != c.id) {
        let (s0, e0) = (m.start.0, (m.start + m.duration).0);
        let others = p.clips.iter().filter(|x| x.kind == m.kind && x.lane == m.lane && !trimmed.contains(&x.id));
        if d > 0 {
            if let Some(next) = others.filter(|x| x.start.0 >= e0).map(|x| x.start.0).min() {
                d = d.min(next - e0);
            }
        } else if let Some(prev) = others.map(|x| (x.start + x.duration).0).filter(|e| *e <= s0).max() {
            d = d.max(prev - s0);
        }
    }
    if d == 0 {
        return Some((Vec::new(), Tick::ZERO));
    }
    let dt = Tick(d);
    let mv = Command::MoveClip { id, new_start: c.start + dt, new_lane: c.lane };
    let l = left.map(|l| Command::TrimEnd { id: l.id, new_end: c.start + dt });
    let r = right.map(|r| Command::TrimStart { id: r.id, new_start: c.start + c.duration + dt });
    // the side the event moves into gives way first
    let cmds: Vec<Command> = if d > 0 { r.into_iter().chain([mv]).chain(l).collect() } else { l.into_iter().chain([mv]).chain(r).collect() };
    Some((cmds, dt))
}

/// Close the gaps of the selected events (F-TL-008, D6): per row, the selected events by start, each moved left to the
/// end of the event before it on that row, selected or not. One batch; the first with nothing before it stays.
pub fn close_gaps(p: &Project, selected: &[ClipId]) -> Vec<Command> {
    // the places as they will stand, the moved ones at their new starts
    let mut start: std::collections::HashMap<ClipId, Tick> = p.clips.iter().map(|c| (c.id, c.start)).collect();
    // the units that move: a selected event with its whole link group, once, earliest first
    let mut units: Vec<Vec<&ClipEvent>> = Vec::new();
    let mut seen: std::collections::HashSet<ClipId> = std::collections::HashSet::new();
    let mut sel: Vec<&ClipEvent> = p.clips.iter().filter(|c| selected.contains(&c.id)).collect();
    sel.sort_by_key(|c| (c.start, c.id));
    for c in sel {
        if seen.contains(&c.id) {
            continue;
        }
        let members = group_of(p, c);
        seen.extend(members.iter().map(|m| m.id));
        units.push(members);
    }
    let mut cmds = Vec::new();
    for members in units {
        // one offset for the group (R7): the smallest gap any member has before it on its own row, so none lands over
        // anything; a member with nothing before it does not limit the group
        let ids: Vec<ClipId> = members.iter().map(|m| m.id).collect();
        let gap = members
            .iter()
            .filter_map(|m| {
                let s = start[&m.id];
                p.clips
                    .iter()
                    .filter(|c| !ids.contains(&c.id) && c.kind == m.kind && c.lane == m.lane && start[&c.id] < s)
                    .map(|c| start[&c.id] + c.duration)
                    .max()
                    .map(|end| (s - end).0.max(0))
            })
            .min();
        let Some(gap) = gap.filter(|g| *g > 0) else { continue };
        let anchor = members.iter().min_by_key(|m| m.id).copied().expect("a unit has a member");
        cmds.push(Command::MoveClip { id: anchor.id, new_start: start[&anchor.id] - Tick(gap), new_lane: anchor.lane });
        for m in &members {
            let s = start.get_mut(&m.id).expect("every event is laid out");
            *s = *s - Tick(gap);
        }
    }
    cmds
}
