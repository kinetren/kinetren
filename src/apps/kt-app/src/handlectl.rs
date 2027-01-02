//! An effect's handles dragged on the preview (preview-canvas-and-gizmos D3–D4, the owner's B9: "no proper
//! control of an effect in the preview"; before it fx-center-on-preview, `v26.10` T10: "I still cannot, as in Vegas,
//! set the centre by the preview itself").
//!
//! An effect declares which rows of its passport are a place on the frame (`UiDecl.handles`: a centre, a ring, a
//! dial, a quad); the selected slot of an open effects, morpher or track window shows them over the preview, on
//! a pause only, and a drag writes the rows as one history step: the key at the playhead where the row has a
//! curve, else the base, as the fields do (R.43 item 291). The frame is the one the slot works on: an event's
//! slot sees the source placed by the Geometry node before it and the canvas after it
//! (`maskctl::slot_frame_view`), a morpher's patch and a track's chain see the canvas.

use crate::app::KtApp;
use crate::i18n::{k, tr};
use crate::maskctl::{MaskOwner, View};
use eframe::egui;
use kt_model::{ClipId, Command, FxInstance, MorphId, ParamCurve, TrackId};
use kt_plugin_api::{At, HandleDecl, RadiusUnit};
use kt_time::Tick;

/// The crosshair's radius, a knob's and the dial's arm, screen px.
const R: f32 = 7.0;
const KNOB: f32 = 5.0;
const ARM: f32 = 46.0;
const GRAB: f32 = crate::geomctl::GRAB;

/// Whose slot the handles edit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HandleOwner {
    /// An event's slot (a RAW index of `fx`).
    Event(ClipId, usize),
    /// A morpher's video patch slot.
    Patch(MorphId, usize),
    /// A video track's chain slot; a track's row has no curves.
    Track(TrackId, usize),
}

/// A drag in progress: the owner, the knob (declaration, part), the gesture token and, for a dial, the turn
/// gathered past a full circle.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HandleDrag {
    pub owner: HandleOwner,
    pub knob: (usize, usize),
    pub gesture: u64,
    /// A dial: the value at the press and the pointer's angle last frame, degrees.
    turn: Option<(f64, f64, f64)>,
}

/// The slot's numbers now and the moment its curves are read at (`None`: it has none).
struct Slot {
    fx: FxInstance,
    curves: Vec<ParamCurve>,
    at: Option<Tick>,
}

impl Slot {
    fn value(&self, row: &str) -> f64 {
        self.at
            .and_then(|at| {
                self.curves.iter().find(|p| p.param == row && !p.keys.is_empty()).map(|p| kt_model::curve_value(&p.keys, at))
            })
            .unwrap_or_else(|| self.fx.get_param(row).unwrap_or(0.0))
    }

    fn range(&self, row: &str) -> (f64, f64) {
        match &self.fx {
            FxInstance::Plugin(p) => p.specs().iter().find(|s| s.name == row).map_or((f64::MIN, f64::MAX), |s| (s.min, s.max)),
            _ => (f64::MIN, f64::MAX),
        }
    }
}

/// What an effect declares; nothing for a slot that is not a plugin's.
pub fn decls(f: &FxInstance) -> &'static [HandleDecl] {
    match f {
        FxInstance::Plugin(p) => p.plugin().map_or(&[], |p| p.manifest().ui.handles),
        _ => &[],
    }
}

/// A knob on the screen: its declaration and part, its place, what it draws.
struct Knob {
    id: (usize, usize),
    at: egui::Pos2,
    kind: KnobKind,
}

#[derive(Clone, Copy, PartialEq)]
enum KnobKind {
    Centre,
    Ring,
    Dial { centre: egui::Pos2 },
    Corner,
}

impl KtApp {
    /// The selected slot with handles: an event's window first (as the centre always was), then a morpher's, then
    /// the track's.
    pub(crate) fn handle_target(&self) -> Option<HandleOwner> {
        let event = self.fx_editors.iter().filter(|ed| ed.open).find_map(|ed| {
            ed.selected.iter().find_map(|(c, sel)| match sel {
                crate::widgets::ChainSel::Fx(i) => {
                    let f = self.model.clip(*c)?.fx.get(*i)?;
                    (!decls(f).is_empty()).then_some(HandleOwner::Event(*c, *i))
                }
                _ => None,
            })
        });
        let patch = || {
            self.morph_editors.iter().filter(|ed| ed.open).find_map(|ed| match ed.sel {
                crate::widgets::ChainSel::Fx(i) => {
                    let ev = self.model.project().morphers.iter().find(|m| m.id == ed.id)?;
                    let f = ev.patch.video_fx.get(i)?;
                    (!decls(f).is_empty()).then_some(HandleOwner::Patch(ed.id, i))
                }
                _ => None,
            })
        };
        let track = || {
            let w = self.track_win.as_ref().filter(|w| w.open)?;
            let crate::widgets::ChainSel::Fx(i) = w.selected else { return None };
            let t = self.model.project().track(w.id)?;
            let f = t.fx.get(i).filter(|_| t.kind == kt_model::LaneKind::Video)?;
            (!decls(f).is_empty()).then_some(HandleOwner::Track(w.id, i))
        };
        event.or_else(patch).or_else(track)
    }

    /// The event's material moment at the playhead: an event's curves are keyed there.
    fn material_at(&self, c: ClipId) -> Option<Tick> {
        let clip = self.model.clip(c)?;
        let step = 90_000 / self.model.project().settings.fps.max(1) as i64;
        let t = self.player.transport.playhead();
        Some(kt_model::clip_material_at(clip.source_in, clip.start, clip.duration, clip.reversed, step, t))
    }

    fn handle_slot(&self, o: HandleOwner) -> Option<Slot> {
        match o {
            HandleOwner::Event(c, i) => {
                let clip = self.model.clip(c)?;
                Some(Slot { fx: clip.fx.get(i)?.clone(), curves: clip.fx_auto.get(i).cloned().unwrap_or_default(), at: self.material_at(c) })
            }
            HandleOwner::Patch(m, i) => {
                let ev = self.model.project().morphers.iter().find(|e| e.id == m)?;
                // the patch's curves live in the block's time (R.38 item 13)
                let t = self.player.transport.playhead();
                let at = Tick((t.0 - ev.start.0).clamp(0, ev.duration.0));
                Some(Slot {
                    fx: ev.patch.video_fx.get(i)?.clone(),
                    curves: ev.patch.video_auto.get(i).cloned().unwrap_or_default(),
                    at: Some(at),
                })
            }
            HandleOwner::Track(t, i) => {
                let tr = self.model.project().track(t)?;
                Some(Slot { fx: tr.fx.get(i)?.clone(), curves: Vec::new(), at: None })
            }
        }
    }

    fn handle_view(&self, o: HandleOwner, img: egui::Rect, canvas: (u32, u32)) -> Option<View> {
        match o {
            HandleOwner::Event(c, i) => {
                if !self.mask_owner_live(MaskOwner::Slot(c, i)) {
                    return None;
                }
                self.slot_frame_view(c, i, img, canvas)
            }
            HandleOwner::Patch(..) | HandleOwner::Track(..) => Some(self.canvas_view(img, canvas)),
        }
    }

    /// The handles over the picture and their drags. Called from the one place in `draw_preview` where the frame
    /// and the masks are, after them: the smaller target wins the pointer.
    pub(crate) fn handle_controls(&mut self, ui: &mut egui::Ui, painter: &egui::Painter, img: egui::Rect, canvas: (u32, u32)) {
        // during playback there are no controls (the frame's rule: they cover what is watched)
        if self.player.transport.is_playing() {
            self.handle_drag = None;
            return;
        }
        let Some(o) = self.handle_target() else {
            self.handle_drag = None;
            return;
        };
        let Some(view) = self.handle_view(o, img, canvas) else { return };
        let Some(slot) = self.handle_slot(o) else { return };
        let ds = decls(&slot.fx);
        let (rw, rh) = (view.sp.ref_w, view.sp.ref_h);
        let centre_ref = ds.iter().find_map(|d| match d {
            HandleDecl::Centre { x, y } => Some(((0.5 + slot.value(x) * 0.5) * rw, (0.5 + slot.value(y) * 0.5) * rh)),
            _ => None,
        });
        let at_of = |at: At| match (at, centre_ref) {
            (At::Centre, Some(c)) => c,
            _ => (rw * 0.5, rh * 0.5),
        };
        let line = egui::Stroke::new(1.0, egui::Color32::from_rgba_unmultiplied(120, 190, 255, 200));
        let mut knobs: Vec<Knob> = Vec::new();
        for (di, d) in ds.iter().enumerate() {
            match *d {
                HandleDecl::Centre { .. } => {
                    let c = centre_ref.unwrap_or((rw * 0.5, rh * 0.5));
                    knobs.push(Knob { id: (di, 0), at: view.to_screen(c), kind: KnobKind::Centre });
                }
                HandleDecl::Radius { row, at, unit, from } => {
                    let c = at_of(at);
                    let v = slot.value(row) + from.map_or(0.0, |f| slot.value(f));
                    let (ax, ay) = semi_axes(unit, rw, rh);
                    let ring: Vec<egui::Pos2> = (0..=64)
                        .map(|k| {
                            let t = k as f64 / 64.0 * std::f64::consts::TAU;
                            view.to_screen((c.0 + v * ax * t.cos(), c.1 + v * ay * t.sin()))
                        })
                        .collect();
                    painter.add(egui::Shape::line(ring, line));
                    // the knob of a ring measured from another stands lower on it, so the two never sit on one point
                    let t = if from.is_some() { std::f64::consts::FRAC_PI_4 } else { 0.0 };
                    knobs.push(Knob { id: (di, 0), at: view.to_screen((c.0 + v * ax * t.cos(), c.1 + v * ay * t.sin())), kind: KnobKind::Ring });
                }
                HandleDecl::Angle { row, at, zero } => {
                    let c = view.to_screen(at_of(at));
                    let a = (zero + slot.value(row)).to_radians();
                    let tip = c + egui::vec2(a.cos() as f32, a.sin() as f32) * ARM;
                    painter.circle_stroke(c, ARM, egui::Stroke::new(1.0, egui::Color32::from_rgba_unmultiplied(120, 190, 255, 90)));
                    painter.line_segment([c, tip], line);
                    knobs.push(Knob { id: (di, 0), at: tip, kind: KnobKind::Dial { centre: c } });
                }
                HandleDecl::Quad { rows } => {
                    let pts: Vec<egui::Pos2> = rows.iter().map(|[x, y]| view.to_screen((slot.value(x) * rw, slot.value(y) * rh))).collect();
                    // the kernel's order is top left, top right, bottom left, bottom right
                    painter.add(egui::Shape::closed_line(vec![pts[0], pts[1], pts[3], pts[2]], line));
                    for (k, p) in pts.into_iter().enumerate() {
                        knobs.push(Knob { id: (di, k), at: p, kind: KnobKind::Corner });
                    }
                }
            }
        }
        // a knob the preview does not show cannot be reached: the slot's hint says how to bring it in (D4)
        let rect = self.preview_rect;
        if knobs.iter().any(|kn| !rect.contains(kn.at)) && ui.rect_contains_pointer(rect) {
            crate::widgets::hint_sink::put(tr(k::preview::zoom::HANDLE_OFF));
        }
        // the centre last: the smaller and more specific target wins
        knobs.sort_by_key(|kn| kn.kind == KnobKind::Centre);
        let accent = crate::theme::ACCENT;
        let mut grabbed = None;
        for kn in &knobs {
            let grab = egui::Rect::from_center_size(kn.at, egui::vec2(2.0 * GRAB, 2.0 * GRAB));
            let probe = match ds[kn.id.0] {
                HandleDecl::Centre { .. } => "fx.center".to_string(),
                HandleDecl::Radius { row, .. } => format!("fx.handle.radius.{row}"),
                HandleDecl::Angle { row, .. } => format!("fx.handle.angle.{row}"),
                HandleDecl::Quad { rows } => format!("fx.handle.quad.{}", rows[kn.id.1][0]),
            };
            crate::widgets::field_probe::note(&probe, grab);
            let resp = if rect.contains(kn.at) {
                Some(ui.interact(grab.intersect(rect), ui.id().with(("fx-handle", o_key(o), kn.id)), egui::Sense::drag()))
            } else {
                None
            };
            let hot = resp.as_ref().is_some_and(|r| r.hovered() || r.dragged_by(egui::PointerButton::Primary));
            if hot {
                let hint = match ds[kn.id.0] {
                    HandleDecl::Centre { .. } => tr(k::fx::CENTER_DRAG_HINT).to_string(),
                    d => {
                        let row = d.rows()[if let HandleDecl::Quad { .. } = d { kn.id.1 * 2 } else { 0 }];
                        format!("{}: {:.2}", crate::widgets::param_label(row), slot.value(row))
                    }
                };
                crate::widgets::hint_sink::put(&hint);
                ui.ctx().set_cursor_icon(egui::CursorIcon::Crosshair);
            }
            let col = if hot { accent } else { egui::Color32::from_rgba_unmultiplied(255, 255, 255, 220) };
            draw_knob(painter, kn, col);
            if let Some(r) = resp {
                if r.drag_started_by(egui::PointerButton::Primary) {
                    grabbed = Some((kn.id, kn.kind));
                }
                if r.dragged_by(egui::PointerButton::Primary) {
                    grabbed.get_or_insert((kn.id, kn.kind));
                }
                if r.drag_stopped_by(egui::PointerButton::Primary) {
                    self.handle_drag = None;
                }
            }
        }
        let Some((knob, kind)) = grabbed else { return };
        let fresh = self.handle_drag.is_none_or(|d| d.owner != o || d.knob != knob);
        if fresh {
            self.gesture_counter += 1;
            self.handle_drag = Some(HandleDrag { owner: o, knob, gesture: self.gesture_counter, turn: None });
        }
        let Some(mut drag) = self.handle_drag else { return };
        let Some(pos) = ui.ctx().pointer_latest_pos() else { return };
        let shift = ui.input(|i| i.modifiers.shift);
        let (x, y) = view.screen_to_ref(pos);
        let clampv = |row: &str, v: f64| {
            let (lo, hi) = slot.range(row);
            v.clamp(lo, hi)
        };
        let want: Vec<(&'static str, f64)> = match ds[knob.0] {
            HandleDecl::Centre { x: rx, y: ry } => {
                vec![(rx, clampv(rx, (x / rw.max(1e-9)) * 2.0 - 1.0)), (ry, clampv(ry, (y / rh.max(1e-9)) * 2.0 - 1.0))]
            }
            HandleDecl::Radius { row, at, unit, from } => {
                let c = at_of(at);
                let (ax, ay) = semi_axes(unit, rw, rh);
                let e = (((x - c.0) / ax.max(1e-9)).powi(2) + ((y - c.1) / ay.max(1e-9)).powi(2)).sqrt();
                vec![(row, clampv(row, e - from.map_or(0.0, |f| slot.value(f))))]
            }
            HandleDecl::Angle { row, .. } => {
                let KnobKind::Dial { centre } = kind else { return };
                let d = pos - centre;
                let ang = (d.y as f64).atan2(d.x as f64).to_degrees();
                let (v0, last, sum) = drag.turn.unwrap_or((slot.value(row), ang, 0.0));
                // the turn gathers past a full circle, to the row's range (twirl ±720)
                let mut step = ang - last;
                if step > 180.0 {
                    step -= 360.0;
                } else if step < -180.0 {
                    step += 360.0;
                }
                let sum = sum + step;
                drag.turn = Some((v0, ang, sum));
                let mut v = v0 + sum;
                if shift {
                    v = (v / 15.0).round() * 15.0;
                }
                vec![(row, clampv(row, v))]
            }
            HandleDecl::Quad { rows } => {
                let [rx, ry] = rows[knob.1];
                vec![(rx, clampv(rx, x / rw.max(1e-9))), (ry, clampv(ry, y / rh.max(1e-9)))]
            }
        };
        self.handle_drag = Some(drag);
        self.write_handle(o, &want, drag.gesture);
    }

    /// Write the rows: the key at the moment when the row has a curve, else the base, only on a real change
    /// (input-without-work), coalesced into the drag's one history step.
    fn write_handle(&mut self, o: HandleOwner, want: &[(&'static str, f64)], gesture: u64) {
        let Some(slot) = self.handle_slot(o) else { return };
        let shape = self.model.project().settings.default_shape;
        let i = match o {
            HandleOwner::Event(_, i) | HandleOwner::Patch(_, i) | HandleOwner::Track(_, i) => i,
        };
        let edit = |fx: &mut Vec<FxInstance>, auto: &mut Vec<Vec<ParamCurve>>| {
            let (mut base, mut keyed) = (false, false);
            for (n, v) in want {
                let v = (v * 1000.0).round() / 1000.0;
                let curve =
                    auto.get_mut(i).and_then(|cs| cs.iter_mut().find(|p| p.param == *n && !p.keys.is_empty())).zip(slot.at);
                match curve {
                    Some((p, at)) => {
                        if (kt_model::curve_value(&p.keys, at) - v).abs() > 1e-9 {
                            kt_model::insert_key(&mut p.keys, at, v, shape);
                            keyed = true;
                        }
                    }
                    None => {
                        if let Some(f) = fx.get_mut(i)
                            && f.get_param(n).is_some_and(|old| (old - v).abs() > 1e-9)
                        {
                            f.set_param(n, v);
                            base = true;
                        }
                    }
                }
            }
            (base, keyed)
        };
        match o {
            HandleOwner::Event(c, _) => {
                let Some(clip) = self.model.clip(c) else { return };
                let (mut fx, mut auto) = (clip.fx.clone(), clip.fx_auto.clone());
                let (base, keyed) = edit(&mut fx, &mut auto);
                if base {
                    self.apply_coalesced(Command::SetFx { id: c, fx }, gesture);
                }
                if keyed {
                    self.apply_coalesced(Command::SetFxAuto { id: c, auto }, gesture);
                }
            }
            HandleOwner::Patch(m, _) => {
                let Some(mut ev) = self.model.project().morphers.iter().find(|e| e.id == m).cloned() else { return };
                let (base, keyed) = edit(&mut ev.patch.video_fx, &mut ev.patch.video_auto);
                if base || keyed {
                    self.apply_coalesced(Command::SetMorpher(ev), gesture);
                }
            }
            HandleOwner::Track(t, _) => {
                let Some(tr) = self.model.project().track(t) else { return };
                let (mut fx, bypass) = (tr.fx.clone(), tr.fx_bypass.clone());
                let (base, _) = edit(&mut fx, &mut Vec::new());
                if base {
                    self.apply_coalesced(Command::SetTrackFx { id: t, fx, bypass }, gesture);
                }
            }
        }
    }
}

/// A stable key of the owner for the knobs' ids.
fn o_key(o: HandleOwner) -> (u8, u64, usize) {
    match o {
        HandleOwner::Event(c, i) => (0, c.0, i),
        HandleOwner::Patch(m, i) => (1, m.0, i),
        HandleOwner::Track(t, i) => (2, t.0, i),
    }
}

/// A radius of 1 in reference units of the slot's frame, along x and y.
fn semi_axes(unit: RadiusUnit, rw: f64, rh: f64) -> (f64, f64) {
    match unit {
        RadiusUnit::ShortSemiAxis => {
            let s = rw.min(rh) * 0.5;
            (s, s)
        }
        RadiusUnit::Frame { kx, ky } => (kx * rw, ky * rh),
    }
}

fn draw_knob(painter: &egui::Painter, kn: &Knob, col: egui::Color32) {
    let shadow = egui::Stroke::new(3.0, egui::Color32::from_black_alpha(140));
    let at = kn.at;
    match kn.kind {
        KnobKind::Centre => {
            for s in [shadow, egui::Stroke::new(1.5, col)] {
                painter.circle_stroke(at, R, s);
                painter.line_segment([at - egui::vec2(R + 5.0, 0.0), at - egui::vec2(R - 3.0, 0.0)], s);
                painter.line_segment([at + egui::vec2(R - 3.0, 0.0), at + egui::vec2(R + 5.0, 0.0)], s);
                painter.line_segment([at - egui::vec2(0.0, R + 5.0), at - egui::vec2(0.0, R - 3.0)], s);
                painter.line_segment([at + egui::vec2(0.0, R - 3.0), at + egui::vec2(0.0, R + 5.0)], s);
            }
        }
        KnobKind::Ring | KnobKind::Dial { .. } => {
            painter.circle_filled(at, KNOB + 1.5, egui::Color32::from_black_alpha(140));
            painter.circle_filled(at, KNOB, col);
        }
        KnobKind::Corner => {
            let r = egui::Rect::from_center_size(at, egui::vec2(2.0 * KNOB, 2.0 * KNOB));
            painter.rect_filled(r.expand(1.5), 1.0, egui::Color32::from_black_alpha(140));
            painter.rect_filled(r, 1.0, col);
        }
    }
}

/// The centre pair's rows (the radial blur's), for the centre's tests. Last in the file: the catalogue guard
/// reads a source up to its first `#[cfg(test)]`.
#[cfg(test)]
pub const PAIR: [&str; 2] = ["center_x", "center_y"];
