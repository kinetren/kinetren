//! mass-edge-edits: the edges of a selection move together (D1), each edge snaps to the cuts of its own material (D2),
//! and the fills and trims to the playhead act on the whole selection (D4).
//!
//! The material cuts are the places in a source where any event of that media starts or ends, laid out once per
//! revision in the per-state index (`EventIndex::cuts`); an event finds its targets through the one map of its body
//! (`ClipWarp`), so a stretched or reversed event snaps where it plays.

use crate::app::KtApp;
use crate::i18n::{k, tr};
use crate::ripple_ui::{LiveEdges, TrimGesture};
use kt_model::{ClipEvent, ClipId, ClipKind, Command, MIN_CLIP_DURATION};
use kt_time::Tick;

/// The material offset (from `source_in`) an event reads `tl` ticks into its body: its warp's map, or the straight one.
fn material_off(c: &ClipEvent, tl: i64) -> i64 {
    let dur = c.duration.0;
    match kt_model::clip_warp(c) {
        Some(w) => w.material_off(c.duration, c.reversed, tl),
        None if c.reversed => dur - tl,
        None => tl,
    }
}

/// The two material ticks an event's edges stand on: (start edge, end edge).
pub(crate) fn edge_material(c: &ClipEvent) -> (i64, i64) {
    (c.source_in.0 + material_off(c, 0), c.source_in.0 + material_off(c, c.duration.0))
}

/// The timeline tick at which `c`, its material anchored as it stands, plays the material tick `m`; `None` when its map
/// does not reach it. A straight event reaches past its body (its trim extends there); a warped one only inside it.
pub(crate) fn timeline_of(c: &ClipEvent, m: i64) -> Option<i64> {
    let rel = m - c.source_in.0;
    let dur = c.duration.0;
    if kt_model::clip_warp(c).is_none() {
        return Some(c.start.0 + if c.reversed { dur - rel } else { rel });
    }
    // the warped map is monotonic over the body: halve on it
    let (a, b) = (material_off(c, 0), material_off(c, dur));
    let rising = b >= a;
    if rel < a.min(b) || rel > a.max(b) {
        return None;
    }
    let (mut lo, mut hi) = (0i64, dur);
    while hi - lo > 1 {
        let mid = lo + (hi - lo) / 2;
        let v = material_off(c, mid);
        if (v < rel) == rising {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    Some(c.start.0 + hi)
}

/// What one frame of an edge drag does to a selection's other edges (D1, D2).
pub(crate) struct SharedTrim {
    pub gesture: TrimGesture,
    /// The shared delta after every event's bound.
    pub delta: i64,
    /// The event whose bound stopped the others (drawn red).
    pub holder: Option<ClipId>,
    /// The edges that sit on a material cut: (tick, the event).
    pub on_cut: Vec<(i64, ClipId)>,
    pub count: usize,
    /// The cuts each edge stepped over (0: one delta, no cut steps).
    pub steps: usize,
}

impl KtApp {
    /// The bounds of the delta an edge trim of `c` may take: its minimum length, its material and the time floor.
    fn edge_bounds(&self, c: &ClipEvent, start_edge: bool) -> (i64, i64) {
        let (s, e) = (c.start.0, (c.start + c.duration).0);
        let p = self.model.project();
        let len = p.media_duration(c.media);
        // a reversed event plays its material backwards: its left edge reads the material's far end, its right edge
        // the entry (item 16: its left trim does not touch `source_in`)
        let far_room = || len.map_or(i64::MAX / 8, |l| (l.0 - c.source_in.0 - c.duration.0).max(0));
        if start_edge {
            let room = if c.reversed { far_room() } else { c.source_in.0 };
            let min_start = (s - room).max(self.time_floor());
            (min_start - s, e - MIN_CLIP_DURATION.0 - s)
        } else {
            let max_end = if c.reversed {
                e + c.source_in.0
            } else {
                kt_model::trim_max_end_in(c, len).0.max(e)
            };
            (s + MIN_CLIP_DURATION.0 - e, max_end - e)
        }
    }

    /// The timeline places of `c`'s material cuts (its own two edges aside: that is where it stands), sorted.
    fn cut_places(&mut self, c: &ClipEvent) -> Vec<i64> {
        let facts = self.tl_facts();
        let Some(cuts) = facts.cuts.get(&c.media) else { return Vec::new() };
        let own = edge_material(c);
        let mut v: Vec<i64> =
            cuts.iter().filter(|m| **m != own.0 && **m != own.1).filter_map(|m| timeline_of(c, *m)).collect();
        v.sort_unstable();
        v.dedup();
        v
    }

    /// The nearest material cut of `c`'s media within the magnet's threshold of `edge` (D2), inside `lo..=hi`.
    pub(crate) fn snap_to_cut(&mut self, c: &ClipEvent, edge: i64, lo: i64, hi: i64) -> Option<i64> {
        let threshold = crate::timeline::snap_threshold(self.ticks_per_px);
        self.cut_places(c)
            .into_iter()
            .filter(|t| *t >= lo && *t <= hi && (t - edge).abs() <= threshold)
            .min_by_key(|t| ((t - edge).abs(), *t))
    }

    /// The cut places of `c` that an edge at `base` meets going the way of `sign` (−1 left, +1 right on the timeline), in
    /// order, within the edge's bounds `base + lo ..= base + hi`.
    fn cuts_ahead(&mut self, c: &ClipEvent, base: i64, sign: i64, lo: i64, hi: i64) -> Vec<i64> {
        let mut v: Vec<i64> = self
            .cut_places(c)
            .into_iter()
            .filter(|t| if sign < 0 { *t < base && *t >= base + lo } else { *t > base && *t <= base + hi })
            .collect();
        v.sort_by_key(|t| (t - base).abs());
        v
    }

    /// One frame of a selection's edge drag (D1, D2, revision 3), the dragged event's edge standing at `edge` (snapped
    /// by the magnet or its own cut). `others` are one event per link group.
    ///
    /// - **Cut steps**: when the dragged edge sits on a cut of its material, having stepped over `n` of them (strictly
    ///   after its starting place, up to and including the landing one), every other edge steps over `n` of ITS OWN
    ///   cuts the same timeline way. A member with fewer within its bounds stops the whole gesture at the most every
    ///   member reaches, the leader stepping back with them, and it is the one drawn red.
    /// - **Otherwise** one delta for all, bounded by each (the first to reach its bound stops them all and is named),
    ///   each edge then snapping alone to its nearest cut within the magnet's threshold.
    pub(crate) fn shared_trim(&mut self, dragged: &ClipEvent, others: &[ClipId], start_edge: bool, edge: i64, snap: bool) -> SharedTrim {
        let orig_edge = if start_edge { dragged.start.0 } else { (dragged.start + dragged.duration).0 };
        let evs: Vec<ClipEvent> = others.iter().filter_map(|id| self.model.clip(*id).cloned()).collect();
        let base_of = |c: &ClipEvent| if start_edge { c.start.0 } else { (c.start + c.duration).0 };
        let mut g = TrimGesture::default();
        let place = |c: &ClipEvent, at: i64, g: &mut TrimGesture| {
            let (s, e) = (c.start.0, (c.start + c.duration).0);
            let (start, end) = if start_edge { (at, e) } else { (s, at) };
            g.cmds.push(if start_edge {
                Command::TrimStart { id: c.id, new_start: Tick(at) }
            } else {
                Command::TrimEnd { id: c.id, new_end: Tick(at) }
            });
            g.live.push(LiveEdges { id: c.id, start, end, src_shift: if start_edge { at - s } else { 0 } });
        };
        let count = 1 + evs.len();

        // ---- cut steps -----------------------------------------------------------------------------------------------
        let sign = (edge - orig_edge).signum();
        if snap && sign != 0 {
            let (lo, hi) = self.edge_bounds(dragged, start_edge);
            let lead = self.cuts_ahead(dragged, orig_edge, sign, lo, hi);
            if let Some(n) = lead.iter().position(|t| *t == edge).map(|i| i + 1) {
                let mut paths: Vec<(ClipId, i64, Vec<i64>)> = Vec::new();
                for c in &evs {
                    let (lo, hi) = self.edge_bounds(c, start_edge);
                    let base = base_of(c);
                    paths.push((c.id, base, self.cuts_ahead(c, base, sign, lo, hi)));
                }
                // the most every member reaches; the one that reaches least holds the others
                let short = paths.iter().min_by_key(|p| p.2.len()).filter(|p| p.2.len() < n);
                let reach = short.map_or(n, |p| p.2.len());
                let holder = short.map(|p| p.0);
                let main_at = if reach == 0 { orig_edge } else { lead[reach - 1] };
                place(dragged, main_at, &mut g);
                let mut on_cut = Vec::new();
                if reach > 0 {
                    on_cut.push((main_at, dragged.id));
                }
                for (c, (_, base, path)) in evs.iter().zip(&paths) {
                    let at = if reach == 0 { *base } else { path[reach - 1] };
                    if reach > 0 {
                        on_cut.push((at, c.id));
                    }
                    place(c, at, &mut g);
                }
                return SharedTrim { gesture: g, delta: main_at - orig_edge, holder, on_cut, count, steps: reach };
            }
        }

        // ---- one delta, then each to its nearest cut ------------------------------------------------------------------
        let mut delta = edge - orig_edge;
        let mut holder = None;
        for c in &evs {
            let (lo, hi) = self.edge_bounds(c, start_edge);
            if delta < lo {
                delta = lo;
                holder = Some(c.id);
            } else if delta > hi {
                delta = hi;
                holder = Some(c.id);
            }
        }
        let main_at = orig_edge + delta;
        let mut on_cut = Vec::new();
        place(dragged, main_at, &mut g);
        if snap && self.cut_places(dragged).contains(&main_at) {
            on_cut.push((main_at, dragged.id));
        }
        for c in &evs {
            let base = base_of(c);
            let (lo, hi) = self.edge_bounds(c, start_edge);
            let mut at = (base + delta).clamp(base + lo, base + hi);
            if snap && let Some(t) = self.snap_to_cut(c, at, base + lo, base + hi) {
                at = t;
                on_cut.push((t, c.id));
            }
            place(c, at, &mut g);
        }
        SharedTrim { gesture: g, delta, holder, on_cut, count, steps: 0 }
    }

    /// The other selected events an edge drag of `id` carries: one per link group, not `id`'s own group.
    pub(crate) fn edge_carried(&self, id: ClipId) -> Vec<ClipId> {
        let p = self.model.project();
        let own = p.clips.iter().find(|c| c.id == id).and_then(|c| c.link_group);
        let mut groups = std::collections::HashSet::new();
        let mut out = Vec::new();
        let mut sel: Vec<&ClipEvent> = p.clips.iter().filter(|c| self.selected.contains(&c.id) && c.id != id).collect();
        sel.sort_by_key(|c| c.id);
        for c in sel {
            match c.link_group {
                Some(g) if Some(g) == own => continue,
                Some(g) if !groups.insert(g) => continue,
                _ => out.push(c.id),
            }
        }
        out
    }

    /// One frame of an edge drag (D1, D2), after the single trim's own snap and clamp put the dragged edge in
    /// `d.cur_start`/`d.cur_end` within `lo..=hi`: the edge catches its own material's cuts when the magnet caught
    /// nothing, and a selection's other edges follow it, each to its own cut.
    pub(crate) fn edge_drag_frame(&mut self, d: &mut crate::timeline::DragState, start_edge: bool, lo: i64, hi: i64) {
        let mut edge = if start_edge { d.cur_start } else { d.cur_end };
        let snap = !self.snap_off;
        if snap
            && self.snap_line.is_none()
            && let Some(t) = self.snap_to_cut(&d.orig, edge, lo, hi)
        {
            edge = t;
            self.cut_lines.push((t, d.orig.kind, d.orig.lane));
        }
        let others = self.edge_carried(d.id);
        if others.is_empty() {
            d.live = TrimGesture::default();
        } else {
            let st = self.shared_trim(&d.orig, &others, start_edge, edge, snap);
            let orig_edge = if start_edge { d.orig.start.0 } else { (d.orig.start + d.orig.duration).0 };
            edge = orig_edge + st.delta;
            for (t, id) in &st.on_cut {
                if let Some(c) = self.model.clip(*id) {
                    self.cut_lines.push((*t, c.kind, c.lane));
                }
            }
            if let Some(c) = st.holder.and_then(|h| self.model.clip(h)) {
                self.blocked =
                    Some(crate::timeline::Blocked { span: (c.start.0, (c.start + c.duration).0), kind: c.kind, lane: c.lane });
            }
            self.hover_hint = Some(self.shared_trim_said(&st));
            d.live = st.gesture;
        }
        if start_edge {
            d.cur_start = edge;
        } else {
            d.cur_end = edge;
        }
    }

    /// Shift+click (D3): the events of `id`'s track from the anchor's start to `id`'s, both ends included, replace the
    /// selection (link partners travel with them as with any selection); the count is said. No undo step.
    pub(crate) fn select_run(&mut self, anchor: ClipId, id: ClipId) {
        let p = self.model.project();
        let (Some(a), Some(c)) = (p.clips.iter().find(|x| x.id == anchor), p.clips.iter().find(|x| x.id == id)) else { return };
        let (lo, hi) = (a.start.min(c.start), a.start.max(c.start));
        let run: Vec<ClipId> = p
            .clips
            .iter()
            .filter(|x| x.kind == c.kind && x.lane == c.lane && x.start >= lo && x.start <= hi)
            .map(|x| x.id)
            .collect();
        self.selected.clear();
        self.selected.extend(run.iter().copied());
        self.note(crate::tf!(k::mass::SELECTED, run.len()));
    }

    /// The status line of a shared edge drag (D5): the count, the delta, how many sit on a cut.
    pub(crate) fn shared_trim_said(&self, t: &SharedTrim) -> String {
        if t.steps > 0 {
            crate::tf!(k::mass::STEPPED, t.on_cut.len(), t.count, t.steps)
        } else {
            crate::tf!(k::mass::TRIMMING, t.count, format!("{:+.2}", t.delta as f64 / 90_000.0), t.on_cut.len())
        }
    }

    /// The edge zone's double click (D4): `id`'s edge — and, on a selected event, every selected event's same edge —
    /// grows to the neighbouring event on its track, or to its material's end if that comes first. An edge already
    /// touching, or at a transition, stays; the status line counts what was filled, what ran out of material and what
    /// stayed. One batch.
    pub fn fill_edges(&mut self, id: ClipId, start_edge: bool) {
        let mut ids = vec![id];
        if self.is_selected(id) {
            ids.extend(self.edge_carried(id));
        }
        let mut cmds = Vec::new();
        let (mut filled, mut short, mut stayed) = (0usize, 0usize, 0usize);
        for id in ids {
            let Some(c) = self.model.clip(id).cloned() else { continue };
            let (s, e) = (c.start, c.start + c.duration);
            let p = self.model.project();
            let same_row = |x: &&ClipEvent| x.id != c.id && x.kind == c.kind && x.lane == c.lane;
            let (lo, hi) = self.edge_bounds(&c, start_edge);
            if start_edge {
                let prev = p.clips.iter().filter(same_row).map(|x| x.start + x.duration).filter(|t| *t <= s).max();
                // a joint's transition stops it; a fade on the free edge does not (A1)
                let joined = prev.is_some_and(|t| t == s) || p.transitions.iter().any(|t| t.b == Some(c.id) && t.a.is_some());
                let want = prev.map_or(s.0 + lo, |t| t.0.max(s.0 + lo));
                if joined || want >= s.0 {
                    stayed += 1;
                    continue;
                }
                if prev.is_none_or(|t| want > t.0) {
                    short += 1;
                }
                cmds.push(Command::TrimStart { id, new_start: Tick(want) });
            } else {
                let next = p.clips.iter().filter(same_row).map(|x| x.start).filter(|t| *t >= e).min();
                let joined = next.is_some_and(|t| t == e) || p.transitions.iter().any(|t| t.a == Some(c.id) && t.b.is_some());
                let want = next.map_or(e.0 + hi, |t| t.0.min(e.0 + hi));
                if joined || want <= e.0 {
                    stayed += 1;
                    continue;
                }
                if next.is_none_or(|t| want < t.0) {
                    short += 1;
                }
                cmds.push(Command::TrimEnd { id, new_end: Tick(want) });
            }
            filled += 1;
        }
        if !cmds.is_empty() && !self.apply_batch_restoring(cmds) {
            return;
        }
        self.note(crate::tf!(k::mass::FILLED, filled, short, stayed));
    }

    /// A level drag's release (the live value in `live_opacity`/`live_gain`): on a selected event every selected level of
    /// its kind moves by the same amount (4.2) — gain by the same dB, opacity by the same step. One batch.
    pub(crate) fn commit_level(&mut self, id: ClipId) {
        // on a selected event every selected level of its kind moves by the same amount (mass-edge-edits
        // 4.2): gain by the same dB, opacity by the same step; one batch, one undo step
        let carried: Vec<ClipEvent> = if self.is_selected(id) {
            self.edge_carried(id).into_iter().filter_map(|o| self.model.clip(o).cloned()).collect()
        } else {
            Vec::new()
        };
        let orig = self.model.clip(id).cloned();
        let mut cmds = Vec::new();
        if let Some((oid, op)) = self.live_opacity.take_if(|(o, _)| *o == id) {
            cmds.push(Command::SetOpacity { id: oid, opacity: op });
            let d = op - orig.as_ref().map_or(op, |c| c.opacity);
            for c in carried.iter().filter(|c| c.kind == ClipKind::Video) {
                cmds.push(Command::SetOpacity { id: c.id, opacity: (c.opacity + d).clamp(0.0, 1.0) });
            }
        }
        if let Some((gid, gain)) = self.live_gain.take_if(|(g, _)| *g == id) {
            // the drag moved the heard level; what lands is the person's part — the computed part
            // stays (program-loudness-levels D14). For a plain event the two are the same.
            let person = self.person_of_heard(gid, gain);
            cmds.push(Command::SetGain { id: gid, gain_db: person });
            let d = person - orig.as_ref().map_or(person, |c| c.gain_db);
            for c in carried.iter().filter(|c| c.kind == ClipKind::Audio) {
                cmds.push(Command::SetGain { id: c.id, gain_db: (c.gain_db + d).clamp(kt_model::EVENT_GAIN_FLOOR_DB, crate::timeline::RAIL_DB_SPAN / 2.0) });
            }
        }
        if !cmds.is_empty() {
            self.apply_batch(cmds);
        }
    }

    /// A selection's trims (`TrimStart`/`TrimEnd` per event, one per link group) as one batch. With auto-ripple armed an
    /// inward trim closes up what follows each edge, as a single trim does (`apply_freeing` with every freed span); an
    /// outward one is refused with its reason rather than silently not rippling (spec-features B1). Off: the batch.
    pub(crate) fn apply_selection_trims(&mut self, cmds: Vec<Command>) -> bool {
        if !self.start.ripple.on() {
            return self.apply_batch_restoring(cmds);
        }
        // one edge is one event's trim, which opens time as well as closing it (B1b)
        match cmds.as_slice() {
            [Command::TrimStart { id, new_start }] => return self.apply_trim(*id, true, *new_start),
            [Command::TrimEnd { id, new_end }] => return self.apply_trim(*id, false, *new_end),
            _ => {}
        }
        let mut spans = Vec::new();
        let mut ids = Vec::new();
        for c in &cmds {
            let (id, freed) = match c {
                Command::TrimStart { id, new_start } => {
                    let Some(e) = self.model.clip(*id) else { continue };
                    (*id, (*new_start > e.start).then_some((e.start, *new_start)))
                }
                Command::TrimEnd { id, new_end } => {
                    let Some(e) = self.model.clip(*id) else { continue };
                    let end = e.start + e.duration;
                    (*id, (*new_end < end).then_some((*new_end, end)))
                }
                _ => continue,
            };
            match freed {
                Some(span) => spans.push(span),
                None => {
                    self.refuse(tr(k::mass::OUTWARD_NO_RIPPLE));
                    return false;
                }
            }
            ids.push(id);
        }
        let rows = self.rows_of(&ids);
        self.apply_freeing(cmds, spans, rows)
    }

    /// Trims to the playhead for the selection (D4): `which` the start, the end, or the nearer edge of each event; the
    /// events the playhead does not reach are counted and said, not refused.
    pub fn edges_to_playhead(&mut self, which: EdgeWhich) {
        let at = self.player.transport.playhead();
        let ids: Vec<ClipId> = {
            let mut v: Vec<ClipId> = self.selected.iter().copied().collect();
            v.sort();
            let p = self.model.project();
            let mut groups = std::collections::HashSet::new();
            v.retain(|id| p.clips.iter().find(|c| c.id == *id).and_then(|c| c.link_group).is_none_or(|g| groups.insert(g)));
            v
        };
        if ids.is_empty() {
            self.note(tr(k::msg::PICK_CLIP));
            return;
        }
        let mut cmds = Vec::new();
        let mut unreached = 0;
        for id in &ids {
            let Some(c) = self.model.clip(*id).cloned() else { continue };
            let (s, e) = (c.start.0, (c.start + c.duration).0);
            let start_edge = match which {
                EdgeWhich::Start => true,
                EdgeWhich::End => false,
                EdgeWhich::Nearest => (at.0 - s).abs() <= (at.0 - e).abs(),
            };
            let (lo, hi) = self.edge_bounds(&c, start_edge);
            let base = if start_edge { s } else { e };
            let d = at.0 - base;
            // a trim reaches only inside the body; Extend (Nearest) may also grow the edge out to the playhead
            let inside = if start_edge { d > 0 } else { d < 0 };
            if d == 0 || d < lo || d > hi || (which != EdgeWhich::Nearest && !inside) {
                unreached += 1;
                continue;
            }
            cmds.push(if start_edge { Command::TrimStart { id: *id, new_start: at } } else { Command::TrimEnd { id: *id, new_end: at } });
        }
        if cmds.is_empty() {
            self.note(tr(k::msg::CURSOR_OUTSIDE));
            return;
        }
        if self.apply_selection_trims(cmds) && unreached > 0 {
            self.note(crate::tf!(k::mass::UNREACHED, unreached, ids.len()));
        }
    }
}

/// Which edge `edges_to_playhead` moves.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum EdgeWhich {
    Start,
    End,
    /// Extend to playhead: the nearer edge of each event, by trim or by extend.
    Nearest,
}
