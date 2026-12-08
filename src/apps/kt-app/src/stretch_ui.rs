//! edge-rate-stretch: Ctrl+drag of an event's edge stretches its time (D1) — the edge follows the pointer with the
//! magnet on, every selected event's same edge by the same delta, each with its own speed; the limits stop the gesture
//! at the event that holds the others, drawn red. The model's `StretchClip` does the arithmetic (D2).

use crate::app::KtApp;
use crate::i18n::{k, tr};
use crate::ripple_ui::{LiveEdges, TrimGesture};
use kt_model::{ClipEvent, ClipId, Command, StretchEdge, MIN_CLIP_DURATION};
use kt_time::Tick;

/// The speed chip after the event's name (D5): `None` at 1× with no curve.
pub(crate) fn speed_chip(c: &ClipEvent) -> Option<String> {
    let (base, curved) = kt_model::stretch::speed_of(c);
    if curved {
        return Some("×~".to_string());
    }
    if (base - 1.0).abs() < 1e-9 || kt_model::fx_graph::own_warp(&c.fx, &c.fx_in).is_none() {
        return None;
    }
    if base == 0.0 {
        return Some(tr(k::stretch::CHIP_FREEZE).to_string());
    }
    Some(format!("×{base:.2}"))
}

impl KtApp {
    /// One frame of a stretch (D1): the dragged edge at `edge` (snapped), the selection's same edges by the same delta,
    /// the limits of each (the minimum length, 32× and 0.01×) bounding the shared delta; the one that holds is red.
    /// Returns the gesture and moves `d`'s live edge.
    pub(crate) fn stretch_frame(&mut self, d: &mut crate::timeline::DragState, start_edge: bool, edge: i64) {
        let orig = d.orig.clone();
        let orig_edge = if start_edge { orig.start.0 } else { (orig.start + orig.duration).0 };
        let mut units = vec![orig.clone()];
        if self.is_selected(orig.id) {
            units.extend(self.edge_carried(orig.id).into_iter().filter_map(|id| self.model.clip(id).cloned()));
        }
        let mut delta = edge - orig_edge;
        let mut holder: Option<(ClipId, Option<&'static str>)> = None;
        for c in &units {
            // the event's length moves by +delta at its end, by −delta at its start
            let holds = c.holds_len().0;
            let (least, most) = kt_model::stretch::played_bounds(c);
            let least = least.max(MIN_CLIP_DURATION.0 - holds).max(1) + holds;
            let most = most.saturating_add(holds);
            let len = c.duration.0;
            let (lo, hi) = if start_edge { (len - most, len - least) } else { (least - len, most - len) };
            if delta < lo {
                delta = lo;
                holder = Some((c.id, Some(if start_edge { "0.01" } else { "32" })));
            } else if delta > hi {
                delta = hi;
                holder = Some((c.id, Some(if start_edge { "32" } else { "0.01" })));
            }
        }
        let mut g = TrimGesture::default();
        for c in &units {
            let (s, e) = (c.start.0, (c.start + c.duration).0);
            let (edge_kind, to, start, end) =
                if start_edge { (StretchEdge::Start, s + delta, s + delta, e) } else { (StretchEdge::End, e + delta, s, e + delta) };
            if delta != 0 {
                g.cmds.push(Command::StretchClip { id: c.id, edge: edge_kind, to: Tick(to) });
            }
            g.live.push(LiveEdges { id: c.id, start, end, src_shift: 0 });
        }
        if let Some((id, limit)) = holder
            && let Some(c) = self.model.clip(id)
        {
            let at = if start_edge { c.start.0 + delta } else { (c.start + c.duration).0 + delta };
            self.blocked = Some(crate::timeline::Blocked { span: (at - 1, at + 1), kind: c.kind, lane: c.lane });
            // the length a person cannot go past is the speed's or the minimum's
            let rate_bound = kt_model::stretch::speed_after(
                c,
                if start_edge { StretchEdge::Start } else { StretchEdge::End },
                Tick(at),
            )
            .is_some_and(|r| r.abs() >= kt_model::stretch::RATE_MAX - 1e-6 || r.abs() <= kt_model::stretch::RATE_MIN + 1e-9);
            self.gesture_stop = Some(match limit {
                Some(l) if rate_bound => crate::tf!(k::stretch::LIMIT, l),
                _ => tr(k::stretch::TOO_SHORT).to_string(),
            });
        }
        // the status line: the dragged event's speed it will set, the one it had, its length
        let edge_kind = if start_edge { StretchEdge::Start } else { StretchEdge::End };
        let to = orig_edge + delta;
        let was = kt_model::stretch::speed_of(&orig).0;
        if let Some(now) = kt_model::stretch::speed_after(&orig, edge_kind, Tick(to)) {
            let len = if start_edge { (orig.start + orig.duration).0 - to } else { to - orig.start.0 };
            self.hover_hint = Some(crate::tf!(k::stretch::SPEED, format!("{now:.2}"), format!("{was:.2}"), format!("{:.2}", len as f64 / 90_000.0)));
        }
        if start_edge {
            d.cur_start = to;
        } else {
            d.cur_end = to;
        }
        d.live = g;
    }

    /// A stretch's release: one batch, one undo step. With auto-ripple armed (D3) a stretch of the end moves what
    /// follows as a trim of the end does — a shorter end closes up (`apply_freeing`), a longer one opens time for one
    /// event and is refused with its reason for several; a stretch of the start keeps the end, so nothing ripples.
    pub(crate) fn apply_stretches(&mut self, cmds: Vec<Command>) -> bool {
        if !self.start.ripple.on() {
            return self.apply_batch(cmds);
        }
        let mut spans = Vec::new();
        let mut outward = Vec::new();
        let mut ids = Vec::new();
        for c in &cmds {
            let Command::StretchClip { id, edge: StretchEdge::End, to } = c else { continue };
            let Some(e) = self.model.clip(*id) else { continue };
            let end = e.start + e.duration;
            if *to < end {
                spans.push((*to, end));
            } else if *to > end {
                outward.push((end, *to - end));
            }
            ids.push(*id);
        }
        let rows = self.rows_of(&ids);
        match (outward.as_slice(), cmds.len()) {
            ([], _) => self.apply_freeing(cmds, spans, rows),
            ([(at, len)], 1) => {
                let Some((scope, band)) = self.auto_ripple(&rows) else { return self.apply_batch(cmds) };
                match kt_model::ripple_plan(self.model.project(), *at, *len, &scope, band.as_ref(), self.model.bands()) {
                    Ok(plan) => self.apply_batch(plan.cmds.into_iter().chain(cmds).collect()),
                    Err(r) => {
                        self.ripple_refused(&r);
                        false
                    }
                }
            }
            _ => {
                self.refuse(tr(k::mass::OUTWARD_NO_RIPPLE));
                false
            }
        }
    }
}
