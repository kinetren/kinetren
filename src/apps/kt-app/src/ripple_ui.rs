//! The ripple commands of the interface (ripple-and-trim-modes D2, D3, D6): the last edit's footprint, the post-edit
//! ripple, the auto-ripple mode, close gaps. The shift rule itself is the model's (`kt_model::ripple`): this file only
//! says where an edit was made, in which scope, and what the refusal names.

use crate::app::KtApp;
use crate::i18n::{k, tr};
use kt_model::{Band, ClipId, Command, LaneKind, RipplePlan, RippleRefusal, RippleScope, RippleTracks};
use kt_time::Tick;

/// The armed mode's red: the selected events' outline, the playhead and the button (D3).
pub const RIPPLE_RED: eframe::egui::Color32 = eframe::egui::Color32::from_rgb(255, 40, 40);

/// The auto-ripple mode (D3, the owner's G7: VEGAS's three modes plus off). A tool's mode, the person's: it lives in
/// `Start` (File → New keeps it) and is never written anywhere, so the program starts with it off — a mode that moves
/// what is off the screen is armed knowingly.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum RippleMode {
    #[default]
    Off,
    Tracks,
    TracksRefs,
    All,
}

impl RippleMode {
    /// The toolbar button's cycle.
    pub fn next(self) -> RippleMode {
        match self {
            RippleMode::Off => RippleMode::Tracks,
            RippleMode::Tracks => RippleMode::TracksRefs,
            RippleMode::TracksRefs => RippleMode::All,
            RippleMode::All => RippleMode::Off,
        }
    }

    pub fn on(self) -> bool {
        self != RippleMode::Off
    }

    /// The scope over the rows an edit touched; `None` when off.
    pub fn scope(self, rows: &[(LaneKind, u32)]) -> Option<RippleScope> {
        let affected = || RippleTracks::Affected(rows.to_vec());
        match self {
            RippleMode::Off => None,
            RippleMode::Tracks => Some(RippleScope { tracks: affected(), refs: false }),
            RippleMode::TracksRefs => Some(RippleScope { tracks: affected(), refs: true }),
            RippleMode::All => Some(RippleScope { tracks: RippleTracks::All, refs: true }),
        }
    }

    pub fn name(self) -> crate::i18n::Key {
        match self {
            RippleMode::Off => k::ripple::MODE_OFF,
            RippleMode::Tracks => k::ripple::MODE_TRACKS,
            RippleMode::TracksRefs => k::ripple::MODE_TRACKS_REFS,
            RippleMode::All => k::ripple::MODE_ALL,
        }
    }

    /// The button's glyph. Off shows the first position's glyph muted.
    pub fn glyph(self) -> &'static str {
        match self {
            RippleMode::Off | RippleMode::Tracks => crate::icons::RIPPLE_TRACKS,
            RippleMode::TracksRefs => crate::icons::RIPPLE_TRACKS_REFS,
            RippleMode::All => crate::icons::RIPPLE_ALL,
        }
    }
}

/// What the last edit freed or took (D2). Valid while the model's revision is the one it was made at: any other
/// command, an undo or a redo makes it stale with no hook.
#[derive(Clone, Debug)]
pub struct EditFootprint {
    pub revision: u64,
    pub freed: Freed,
    /// The rows the edit touched: the scope of "affected tracks".
    pub rows: Vec<(LaneKind, u32)>,
    /// The expanded band the edit was made in (`None` — the root).
    pub band: Option<Band>,
}

#[derive(Clone, Debug)]
pub enum Freed {
    /// Spans the edit emptied (a delete, a cut, an inward trim): the tail closes each.
    Spans(Vec<(Tick, Tick)>),
    /// Time the edit took at `at` (a paste, an outward trim): the tail after it opens by `len`; `placed` are the
    /// events the edit put there, which stay.
    Took { at: Tick, len: Tick, placed: Vec<ClipId> },
}

/// One frame of a slip, slide or roll drag (D5): the batch its release sends, how the events it touches stand meanwhile,
/// and the material stop it ran into (a tick on the timeline, drawn red).
#[derive(Clone, Debug, Default)]
pub struct TrimGesture {
    pub cmds: Vec<Command>,
    pub live: Vec<LiveEdges>,
    pub stop: Option<i64>,
}

/// An event's place and its material's shift while a gesture runs (the filmstrip and the waveform read the shift).
#[derive(Clone, Copy, Debug)]
pub struct LiveEdges {
    pub id: ClipId,
    pub start: i64,
    pub end: i64,
    pub src_shift: i64,
}

impl TrimGesture {
    pub fn at(&self, id: ClipId) -> Option<&LiveEdges> {
        self.live.iter().find(|l| l.id == id)
    }
}

/// The two events a roll at `id`'s edge moves (D5): `id` and its butt-joined neighbour on that side, the earlier first;
/// `None` when there is no such neighbour or a transition lives at the joint (that joint's roll is the transition's).
pub fn roll_pair(p: &kt_model::Project, id: ClipId, start_edge: bool) -> Option<(ClipId, ClipId)> {
    let c = p.clips.iter().find(|c| c.id == id)?;
    let row = |x: &&kt_model::ClipEvent| x.id != id && x.kind == c.kind && x.lane == c.lane;
    let (a, b) = if start_edge {
        (p.clips.iter().filter(row).find(|x| x.start + x.duration == c.start)?.id, id)
    } else {
        (id, p.clips.iter().filter(row).find(|x| x.start == c.start + c.duration)?.id)
    };
    let joined = p.transitions.iter().any(|t| t.a == Some(a) && t.b == Some(b));
    (!joined).then_some((a, b))
}

/// How much more material stands after `c`'s end (`None`: no known end — a still, a generator).
fn room_after(p: &kt_model::Project, c: &kt_model::ClipEvent) -> Option<i64> {
    let len = p.media_duration(c.media)?;
    let max = kt_model::trim_max_end_in(c, Some(len)).0;
    (max < i64::MAX / 8).then(|| (max - (c.start + c.duration).0).max(0))
}

/// The post-edit ripple's three scopes (the commands `RippleTracks`, `RippleTracksRefs`, `RippleAll`).
pub fn post_edit_mode(cmd: crate::controls::Cmd) -> RippleMode {
    use crate::controls::Cmd;
    match cmd {
        Cmd::RippleTracks => RippleMode::Tracks,
        Cmd::RippleTracksRefs => RippleMode::TracksRefs,
        _ => RippleMode::All,
    }
}

impl KtApp {
    /// The expanded band whose rows the edit touched (`None` — the root).
    pub(crate) fn ripple_band(&self, rows: &[(LaneKind, u32)]) -> Option<Band> {
        self.model.bands().iter().find(|b| rows.iter().any(|(k, l)| b.owns(*k, *l))).copied()
    }

    /// The rows of these events and their link partners.
    pub(crate) fn rows_of(&self, ids: &[ClipId]) -> Vec<(LaneKind, u32)> {
        let p = self.model.project();
        let mut rows: Vec<(LaneKind, u32)> =
            p.clips.iter().filter(|c| ids.contains(&c.id)).map(|c| (kt_model::lane_key_of(c.kind), c.lane)).collect();
        rows.sort_by_key(|r| (r.0 as u8, r.1));
        rows.dedup();
        rows
    }

    /// The spans these events stand on.
    pub(crate) fn spans_of(&self, ids: &[ClipId]) -> Vec<(Tick, Tick)> {
        self.model.project().clips.iter().filter(|c| ids.contains(&c.id)).map(|c| (c.start, c.start + c.duration)).collect()
    }

    /// The rows with an event crossing `[a, b)`.
    pub(crate) fn rows_crossing(&self, a: Tick, b: Tick) -> Vec<(LaneKind, u32)> {
        let ids: Vec<ClipId> =
            self.model.project().clips.iter().filter(|c| c.start < b && c.start + c.duration > a).map(|c| c.id).collect();
        self.rows_of(&ids)
    }

    /// Remember what the edit that just landed freed or took (D2); called after a batch that changed the model.
    pub(crate) fn mark_edit(&mut self, freed: Freed, rows: Vec<(LaneKind, u32)>) {
        if self.last_edit.as_ref().is_some_and(|f| f.revision == self.model.revision()) {
            // an equal batch changed nothing (input-without-work): the edit before it is still the last
            return;
        }
        let band = self.ripple_band(&rows);
        self.last_edit = Some(EditFootprint { revision: self.model.revision(), freed, rows, band });
    }

    /// The last edit's footprint while it is still the last thing done.
    pub(crate) fn live_footprint(&self) -> Option<&EditFootprint> {
        self.last_edit.as_ref().filter(|f| f.revision == self.model.revision())
    }

    /// The scope of the auto-ripple mode over `rows`, `None` while it is off.
    pub(crate) fn auto_ripple(&self, rows: &[(LaneKind, u32)]) -> Option<(RippleScope, Option<Band>)> {
        self.start.ripple.scope(rows).map(|s| (s, self.ripple_band(rows)))
    }

    /// The post-edit ripple's submenu and close gaps: ONE body for the Edit menu and the event's right-click menu
    /// (rule 17). With no live footprint the three items are disabled and say why (D2).
    pub(crate) fn ripple_menu_items(&mut self, ui: &mut eframe::egui::Ui) {
        use crate::controls::Cmd;
        let live = self.live_footprint().is_some();
        let sub = ui.menu_button(tr(k::ripple::MENU), |ui| {
            for (cmd, text, probe) in [
                (Cmd::RippleTracks, k::ripple::MENU_TRACKS, "menu.ripple.tracks"),
                (Cmd::RippleTracksRefs, k::ripple::MENU_TRACKS_REFS, "menu.ripple.tracks_refs"),
                (Cmd::RippleAll, k::ripple::MENU_ALL, "menu.ripple.all"),
            ] {
                let r = ui.add_enabled_ui(live, |ui| crate::widgets::menu_button(ui, tr(text), self.start.controls.label(cmd))).inner;
                crate::widgets::field_probe::note(probe, r.rect);
                let r = if live { r } else { self.hint(r, tr(k::ripple::NOTHING)) };
                if r.clicked() {
                    self.ripple_after_edit(post_edit_mode(cmd));
                    ui.close();
                }
            }
        });
        crate::widgets::field_probe::note("menu.ripple", sub.response.rect);
        let r = crate::widgets::menu_button(ui, tr(k::ripple::CLOSE_GAPS), self.start.controls.label(Cmd::CloseGaps));
        crate::widgets::field_probe::note("menu.close_gaps", r.rect);
        if r.clicked() {
            self.close_gaps_action();
            ui.close();
        }
        // the selection's edges to the playhead (mass-edge-edits D4): the same body as the key
        let r = crate::widgets::menu_button(ui, tr(k::mass::EXTEND), self.start.controls.label(Cmd::ExtendToPlayhead));
        crate::widgets::field_probe::note("menu.extend_to_playhead", r.rect);
        if r.clicked() {
            self.edges_to_playhead(crate::mass_edges::EdgeWhich::Nearest);
            ui.close();
        }
    }

    /// The toolbar's auto-ripple button (D3): the mode's glyph in red while armed, muted while off, one fixed width
    /// for every position (rule 3).
    pub(crate) fn ripple_mode_button(&mut self, ui: &mut eframe::egui::Ui) {
        let mode = self.start.ripple;
        let colour = if mode.on() { RIPPLE_RED } else { eframe::egui::Color32::from_gray(150) };
        let label = eframe::egui::RichText::new(mode.glyph()).color(colour);
        let r = ui.add_sized([30.0, 26.0], eframe::egui::Button::selectable(mode.on(), label));
        crate::widgets::field_probe::note("tb.auto_ripple", r.rect);
        if self.hint_key(r, k::ripple::BUTTON, crate::controls::Cmd::AutoRipple).clicked() {
            self.cycle_ripple_mode();
        }
    }

    /// An edit that frees `spans` (a delete, a cut of the selected events' part): the app's batch with the handles
    /// back (R.26), and with the mode on the ripples that close the spans in the same batch (D3); off, the footprint
    /// for the post-edit ripple (D2).
    pub(crate) fn apply_freeing(&mut self, mut cmds: Vec<Command>, spans: Vec<(Tick, Tick)>, rows: Vec<(LaneKind, u32)>) -> bool {
        if let Ok(after) = self.model.preview(&cmds) {
            cmds.extend(kt_model::ops::restore_handles(self.model.project(), &after));
        }
        let Some((scope, band)) = self.auto_ripple(&rows) else {
            let ok = self.apply_batch(cmds);
            if ok {
                self.mark_edit(Freed::Spans(spans), rows);
            }
            return ok;
        };
        match kt_model::rippled_spans(&self.model, cmds, spans, &scope, band.as_ref()) {
            Ok(plan) => self.apply_rippled(plan),
            Err(r) => {
                self.ripple_refused(&r);
                false
            }
        }
    }

    /// The region cut (`C`, Edit › Cut with a region): with the mode on the identity-keeping rippled cut (D4: the
    /// spanning event is split at the end and trimmed to the start, nothing re-created); off, the gap-keeping cut and
    /// its footprint.
    pub(crate) fn apply_region_cut(&mut self, r: kt_model::Region) -> bool {
        let rows = self.rows_crossing(r.start, r.end);
        let mut next = self.next_clip_id();
        let Some((scope, band)) = self.auto_ripple(&rows) else {
            let cmds = kt_model::ops::punch_out_region(self.model.project(), r, &mut next);
            if cmds.is_empty() {
                self.note(tr(k::msg::REGION_MISSES));
                return false;
            }
            let ok = self.apply_batch_restoring(cmds);
            if ok {
                self.mark_edit(Freed::Spans(vec![(r.start, r.end)]), rows);
            }
            return ok;
        };
        let mut next_group = self.next_group_id();
        match kt_model::rippled_region_cut(&self.model, r.start, r.end, &scope, band.as_ref(), &mut next, &mut next_group) {
            Ok(plan) if plan.cmds.is_empty() => {
                self.note(tr(k::msg::REGION_MISSES));
                false
            }
            Ok(plan) => self.apply_rippled(plan),
            Err(e) => {
                self.ripple_refused(&e);
                false
            }
        }
    }

    /// An edge trim of `id`'s link group (a drag's release, the trim-to-playhead buttons): with the mode on the tail
    /// follows (D4: the end by what it took or gave, an inward start pulls the event and the tail left as VEGAS
    /// does, an outward start pushes them right); off, the footprint.
    pub(crate) fn apply_trim(&mut self, id: ClipId, start: bool, to: Tick) -> bool {
        let Some(c) = self.model.clip(id) else { return false };
        let (s0, e0) = (c.start, c.start + c.duration);
        let trim = if start { Command::TrimStart { id, new_start: to } } else { Command::TrimEnd { id, new_end: to } };
        let rows = self.rows_of(&[id]);
        // what the trim freed (a span) or took (the point and the length)
        let freed = match (start, to) {
            (false, e) if e < e0 => Freed::Spans(vec![(e, e0)]),
            (false, e) => Freed::Took { at: e0, len: e - e0, placed: Vec::new() },
            (true, s) if s > s0 => Freed::Spans(vec![(s0, s)]),
            (true, s) => Freed::Took { at: s0, len: s0 - s, placed: Vec::new() },
        };
        let Some((scope, band)) = self.auto_ripple(&rows) else {
            let was = self.model.revision();
            let ok = self.apply(trim);
            if ok && self.model.revision() != was {
                self.mark_edit(freed, rows);
            }
            return ok;
        };
        let plan = match freed {
            Freed::Spans(spans) => kt_model::rippled_spans(&self.model, vec![trim], spans, &scope, band.as_ref()),
            Freed::Took { at, len, .. } => {
                kt_model::ripple_plan(self.model.project(), at, len, &scope, band.as_ref(), self.model.bands()).map(|mut p| {
                    // an outward start: the event moved with the tail, its start comes back to where it stood
                    p.cmds.push(if start { Command::TrimStart { id, new_start: s0 } } else { trim });
                    p
                })
            }
        };
        match plan {
            Ok(plan) => self.apply_rippled(plan),
            Err(r) => {
                self.ripple_refused(&r);
                false
            }
        }
    }

    /// A rippled batch, and what it moved in the status line (D8).
    fn apply_rippled(&mut self, plan: RipplePlan) -> bool {
        let said = (plan.moved > 0).then(|| self.ripple_said(&plan));
        let ok = self.apply_batch(plan.cmds);
        if ok && let Some(said) = said {
            self.note(said);
        }
        ok
    }

    /// A slip, slide or roll of `orig` by `want` ticks, clamped by the materials (D5). `end_side`: a roll grabbed at
    /// the event's end.
    pub(crate) fn trim_gesture(&self, mode: crate::timeline::DragMode, orig: &kt_model::ClipEvent, end_side: bool, want: i64) -> TrimGesture {
        use crate::timeline::DragMode;
        let p = self.model.project();
        let mut g = TrimGesture::default();
        // whole frames: a slip, slide or roll moves the cut or the material by what a person steps through
        let frame = 90_000 / i64::from(p.settings.fps.max(1));
        let want = (want as f64 / frame as f64).round() as i64 * frame;
        let group: Vec<&kt_model::ClipEvent> = p
            .clips
            .iter()
            .filter(|c| c.id == orig.id || (orig.link_group.is_some() && c.link_group == orig.link_group))
            .collect();
        let (d, stop) = match mode {
            DragMode::Slip => {
                // a slip of a selected event slips the selection (mass-edge-edits 3.4): one per link group
                let carried: Vec<ClipId> = if self.is_selected(orig.id) { self.edge_carried(orig.id) } else { Vec::new() };
                let all: Vec<&kt_model::ClipEvent> = p
                    .clips
                    .iter()
                    .filter(|c| {
                        let mine = |id: ClipId| {
                            p.clips.iter().find(|x| x.id == id).is_some_and(|x| {
                                x.id == c.id || (x.link_group.is_some() && x.link_group == c.link_group)
                            })
                        };
                        group.iter().any(|m| m.id == c.id) || carried.iter().any(|id| mine(*id))
                    })
                    .collect();
                // the material's start and its known end, for every event that slips
                let lo = all.iter().map(|c| -c.source_in.0).max().unwrap_or(0);
                let hi = all.iter().filter_map(|c| room_after(p, c)).min().unwrap_or(i64::MAX);
                let d = want.clamp(lo, hi);
                let stop = (d != want).then(|| if d == hi { orig.start.0 + orig.duration.0 } else { orig.start.0 });
                if d != 0 {
                    g.cmds = std::iter::once(orig.id)
                        .chain(carried.iter().copied())
                        .map(|id| Command::Slip { id, delta: Tick(d) })
                        .collect();
                }
                (d, stop)
            }
            DragMode::Slide => {
                // the model's batch clamps by both neighbours' materials and every member of their groups
                let (cmds, took) = kt_model::slide_batch(p, orig.id, Tick(want)).unwrap_or_default();
                g.cmds = cmds;
                (took.0, (took.0 != want).then(|| orig.start.0 + took.0))
            }
            _ => {
                let Some((a, _)) = roll_pair(p, orig.id, !end_side) else { return g };
                let (cmds, took) = kt_model::roll_batch(p, a, Tick(want)).unwrap_or_default();
                g.cmds = cmds;
                let joint = p.clips.iter().find(|c| c.id == a).map_or(0, |c| (c.start + c.duration).0);
                (took.0, (took.0 != want).then_some(joint + took.0))
            }
        };
        g.stop = stop;
        if d == 0 || g.cmds.is_empty() {
            g.cmds.clear();
            return g;
        }
        if let Ok(after) = self.model.preview(&g.cmds) {
            for c in p.clips.iter() {
                let Some(n) = after.clips.iter().find(|n| n.id == c.id) else { continue };
                if (n.start, n.duration, n.source_in) != (c.start, c.duration, c.source_in) {
                    g.live.push(LiveEdges {
                        id: c.id,
                        start: n.start.0,
                        end: (n.start + n.duration).0,
                        src_shift: (n.source_in - c.source_in).0,
                    });
                }
            }
        }
        g
    }

    /// The toolbar button and `Cmd::AutoRipple`: the next mode, said in the status line.
    pub fn cycle_ripple_mode(&mut self) {
        self.start.ripple = self.start.ripple.next();
        crate::tele_journal::record(crate::tele_journal::Kind::Act, &format!("auto-ripple {:?}", self.start.ripple));
        // said as it changes, with where it is turned off (rule 19); while armed the same line stands in the mode slot
        // whenever no message is live (`draw_status_hint`), and the red outline, playhead and button show it
        let name = tr(self.start.ripple.name());
        if self.start.ripple.on() {
            self.note(crate::tf!(k::ripple::MODE_ON, name));
        } else {
            self.note(name);
        }
    }

    /// The post-edit ripple (D2): the last edit's freed or taken time closes or opens the tail in `mode`'s scope, in
    /// the same undo step as the edit. Stale or absent — it says so and changes nothing.
    pub fn ripple_after_edit(&mut self, mode: RippleMode) {
        let Some(f) = self.live_footprint().cloned() else {
            self.refuse(tr(k::ripple::NOTHING));
            return;
        };
        let Some(scope) = mode.scope(&f.rows) else { return };
        let plan = match &f.freed {
            Freed::Spans(spans) => kt_model::rippled_spans(&self.model, Vec::new(), spans.clone(), &scope, f.band.as_ref()),
            Freed::Took { at, len, placed } => {
                // the tail is planned on the project without the placed events: they stand at the point and stay
                let without: Vec<Command> = placed.iter().map(|id| Command::RemoveClip { id: *id }).collect();
                match self.model.preview(&without) {
                    Ok(p) => kt_model::ripple_plan(&p, *at, *len, &scope, f.band.as_ref(), self.model.bands()),
                    Err(e) => {
                        self.refuse_command(&e);
                        return;
                    }
                }
            }
        };
        match plan {
            Ok(plan) if plan.cmds.is_empty() => self.note(tr(k::ripple::NOTHING_MOVES)),
            Ok(plan) => {
                let said = self.ripple_said(&plan);
                if self.apply_batch_as(plan.cmds, Some(f.revision)) {
                    self.last_edit = None;
                    self.note(said);
                }
            }
            Err(r) => self.ripple_refused(&r),
        }
    }

    /// What a ripple did, for the status line (D8: the tail may move off the screen).
    pub(crate) fn ripple_said(&self, plan: &RipplePlan) -> String {
        let fps = self.model.project().settings.fps;
        let mut said = crate::tf!(k::ripple::DONE, plan.moved, crate::util::format_timecode(plan.farthest, fps));
        if !plan.locked.is_empty() {
            let p = self.model.project();
            let names: Vec<String> = p
                .rows()
                .into_iter()
                .filter_map(|(k, l)| p.track_at(k, l).filter(|t| plan.locked.contains(&t.id)).map(|t| t.label(l)))
                .collect();
            said.push_str(" ");
            said.push_str(&crate::tf!(k::ripple::LOCKED_STAYED, names.join(", ")));
        }
        said
    }

    /// A refusal names its obstacle and shows it in the error style, with where to look (rule 16).
    pub(crate) fn ripple_refused(&mut self, r: &RippleRefusal) {
        let fps = self.model.project().settings.fps;
        let mut obstacle = None;
        let text = match r {
            RippleRefusal::Spanning { clip } | RippleRefusal::LockedPartner { clip } => {
                let at = self.model.clip(*clip).map(|c| {
                    obstacle = Some(crate::timeline::Blocked {
                        span: (c.start.0, (c.start + c.duration).0),
                        kind: c.kind,
                        lane: c.lane,
                    });
                    c.start
                });
                let key =
                    if matches!(r, RippleRefusal::Spanning { .. }) { k::ripple::SPANNING } else { k::ripple::LOCKED_PARTNER };
                crate::tf!(key, self.event_name(*clip), crate::util::format_timecode(at.unwrap_or(Tick::ZERO), fps))
            }
            RippleRefusal::MarkerCollision { standing, .. } => {
                crate::tf!(k::ripple::MARKER, crate::util::format_timecode(*standing, fps))
            }
            RippleRefusal::ForeignOverlap { .. } => tr(k::ripple::FOREIGN).to_string(),
            RippleRefusal::LayerDetached { reference, .. } => crate::tf!(k::ripple::LAYER, reference),
            RippleRefusal::PartnerCollision { clip, with } => {
                let at = self.model.clip(*with).map(|c| {
                    obstacle = Some(crate::timeline::Blocked {
                        span: (c.start.0, (c.start + c.duration).0),
                        kind: c.kind,
                        lane: c.lane,
                    });
                    c.start
                });
                crate::tf!(
                    k::ripple::PARTNER,
                    self.event_name(*clip),
                    self.event_name(*with),
                    crate::util::format_timecode(at.unwrap_or(Tick::ZERO), fps)
                )
            }
            RippleRefusal::BlockInSpan { start, .. } => {
                crate::tf!(k::ripple::BLOCK_IN_SPAN, crate::util::format_timecode(*start, fps))
            }
            RippleRefusal::MarkerInSpan { at } => crate::tf!(k::ripple::MARKER_IN_SPAN, crate::util::format_timecode(*at, fps)),
            RippleRefusal::AreaInSpan { name } => crate::tf!(k::ripple::AREA_IN_SPAN, name),
            RippleRefusal::Invalid(why) => why.clone(),
        };
        if let Some(b) = obstacle {
            self.refused_obstacle = Some((b, std::time::Instant::now()));
        }
        self.refuse(text);
    }

    /// Close gaps (D6, F-TL-008): the selected events move left to the end of the event before them on their track;
    /// an empty selection — the events of the track under the playhead. With the mode on the events after the last
    /// selected follow by the total.
    ///
    /// Open (found-defects 1020): it does not ask whether a layer in reference mode loses its pieces, as the ripple does.
    pub fn close_gaps_action(&mut self) {
        let mut ids: Vec<ClipId> = self.selected_with_groups().into_iter().collect();
        if ids.is_empty() {
            // the track under the mouse (spec-features A2), else the one an event under the playhead stands on
            let at = self.player.transport.playhead();
            let p = self.model.project();
            let row = self.tl_hover_row.or_else(|| {
                p.clips.iter().find(|c| c.start <= at && at < c.start + c.duration).map(|c| (kt_model::lane_key_of(c.kind), c.lane))
            });
            if let Some(row) = row {
                ids = p.clips.iter().filter(|c| (kt_model::lane_key_of(c.kind), c.lane) == row).map(|c| c.id).collect();
            }
        }
        let cmds = kt_model::close_gaps(self.model.project(), &ids);
        if cmds.is_empty() {
            self.note(tr(k::ripple::NO_GAPS));
            return;
        }
        let rows = self.rows_of(&ids);
        let Some((scope, band)) = self.auto_ripple(&rows) else {
            self.apply_batch(cmds);
            return;
        };
        // the tail after the last selected event follows by what the gaps gave back
        let last_end = self
            .model
            .project()
            .clips
            .iter()
            .filter(|c| ids.contains(&c.id))
            .map(|c| c.start + c.duration)
            .max()
            .unwrap_or(Tick::ZERO);
        let plan = self.model.preview(&cmds).ok().and_then(|after| {
            let new_end = after.clips.iter().filter(|c| ids.contains(&c.id)).map(|c| c.start + c.duration).max()?;
            Some((after, new_end))
        });
        let Some((after, new_end)) = plan else {
            self.apply_batch(cmds);
            return;
        };
        // the moved events end at or before the old end: the tail is what starts there
        let tail = kt_model::ripple_plan(&after, last_end, new_end - last_end, &scope, band.as_ref(), self.model.bands());
        match tail {
            Ok(t) => self.apply_batch(cmds.into_iter().chain(t.cmds).collect()),
            Err(r) => {
                self.ripple_refused(&r);
                false
            }
        };
    }
}
