//! Camera window (R.34 K3).
//!
//! Until this round the cameras had NO editor AT ALL: an event was created
//! from the camera track's menu, drawn as a turquoise block — and that was all; neither
//! selecting, nor moving, nor deleting, nor adjusting the parameters. Moreover,
//! the comment on `add_camera_at_playhead` promised “parameters are edited in the
//! camera window (double click)” — that is, the code lied exactly as
//! the FX hint lied before item 204.
//!
//! It is built like the transition window: the same `widgets::params_grid` from the same
//! `ParamSpec` and THE SAME automation widget as the effects have — the camera no longer has
//! its own keyframe editor.

use crate::app::KtApp;
use crate::i18n::{k, tr};
use crate::widgets;
use eframe::egui;
use kt_model::{CameraEvent, CameraId, Command, HasParams, ParamCurve};
use kt_time::Tick;

pub struct CameraEditor {
    pub id: CameraId,
    /// State at the moment of opening — “Cancel” returns it.
    pub backup: CameraEvent,
    pub gesture: u64,
    pub view: crate::automation::AutoView,
    pub open: bool,
}

impl KtApp {
    pub fn open_camera_editor(&mut self, id: CameraId) {
        if let Some(ed) = self.camera_editors.iter_mut().find(|e| e.id == id) {
            ed.open = true;
            return;
        }
        let Some(c) = self.model.project().cameras.iter().find(|c| c.id == id).cloned() else {
            return;
        };
        self.gesture_counter += 1;
        self.camera_editors.push(CameraEditor {
            id,
            backup: c,
            gesture: self.gesture_counter,
            view: Default::default(),
            open: true,
        });
    }

    pub fn draw_camera_editors(&mut self, ctx: &egui::Context) {
        let mut editors = std::mem::take(&mut self.camera_editors);
        for ed in &mut editors {
            self.draw_one_camera_editor(ctx, ed);
        }
        editors.retain(|e| e.open);
        self.camera_editors = editors;
    }

    fn draw_one_camera_editor(&mut self, ctx: &egui::Context, ed: &mut CameraEditor) {
        // the publishing document — one clone per draw of the window (R.59)
        let pub_doc = self.model.doc_arc();
        let Some(cur) = self.model.project().cameras.iter().find(|c| c.id == ed.id).cloned() else {
            ed.open = false; // the camera was deleted — the window goes away
            return;
        };
        let mut hover_out: Option<String> = None;
        let mut edited: Option<CameraEvent> = None;
        let mut revert = false;
        let mut seek: Option<Tick> = None;
        let mut axis_req = crate::automation::AxisReq::default();
        let mut open = ed.open;
        let playhead = self.player.transport.playhead();
        let frame_step = 90_000 / self.model.project().settings.fps.max(1) as i64;
        let title = if cur.name.is_empty() {
            crate::tf!(k::cam::TITLE, ed.id.0)
        } else {
            crate::tf!(k::cam::TITLE_NAMED, cur.name.clone())
        };
        let win = crate::window_shell::Shell::new(
            egui::Id::new(("camera", ed.id)),
            title,
            crate::window_shell::Kind::Tool,
        )
            .detachable("camera")
            .size([560.0, 480.0], [420.0, 320.0])
            .remember("camera")
            .probe("win.camera")
            .show(ctx, |ui| {
                crate::widgets::window_body(ui, |ui| {
                let mut c = cur.clone();
                let mut changed = false;
                ui.horizontal(|ui| {
                    ui.label(tr(k::cam::NAME));
                    changed |= ui.text_edit_singleline(&mut c.name).changed();
                });
                // numeric parameters — the same grid as for effects
                // camera captions — the same publishing door (R.59): the camera
                // is a structure of the reel, and the “release zoom” is declared
                // outward exactly like the title
                let pubc = self.publish_ctx(
                    &pub_doc,
                    kt_model::ClipId(0),
                    kt_model::ParamOwner::Camera { id: ed.id },
                );
                // GROUPS modelled on “Transform” (R.66)
                if let Some(ch) = widgets::group(ui, "cam.params", tr(k::grp::PARAMS), |ui| {
                    widgets::params_grid(ui, ("camp", ed.id), &mut c.cam, &[], Some(&pubc))
                }) {
                    changed |= ch;
                }
                ui.horizontal(|ui| {
                    changed |= ui.checkbox(&mut c.cam.ortho, tr(k::cam::ORTHO)).changed();
                    // point of interest: two-node camera, as in AE
                    let mut look = c.cam.target.is_some();
                    if crate::app::hint_into(
                        &mut hover_out,
                        ui.checkbox(&mut look, tr(k::cam::LOOK_AT)),
                        tr(k::cam::LOOK_AT_HINT),
                    )
                    .changed()
                    {
                        c.cam.target = look.then_some((0.0, 0.0, 0.0));
                        changed = true;
                    }
                });
                if let Some(t) = &mut c.cam.target {
                    // point of interest — WORLD px (the units are frozen by the format
                    // R.29): the bounds and step are declared alongside, the shared row draws it
                    let row = |label: &'static str, probe: &'static str| crate::widgets::NumRow {
                        label,
                        probe,
                        unit: kt_model::ParamUnit::Px,
                        min: -100_000.0,
                        max: 100_000.0,
                        step: 1.0,
                        slider: None,
                    };
                    if let Some(ch) = widgets::group(ui, "cam.target", tr(k::grp::TARGET), |ui| {
                        let mut ch = false;
                        ui.horizontal(|ui| {
                            ch |= crate::widgets::pair_row(
                                ui,
                                "",
                                (&row(tr(k::fxp::POS_X), "cam.target.x"), &mut t.0),
                                (&row(tr(k::fxp::POS_Y), "cam.target.y"), &mut t.1),
                            );
                            ch |= crate::widgets::plain_row(
                                ui,
                                &row(tr(k::fxp::POS_Z), "cam.target.z"),
                                &mut t.2,
                            )
                            .changed();
                        });
                        ch
                    }) {
                        changed |= ch;
                    }
                }
                ui.separator();

                // ---- automation: THE SAME widget as for effects -------
                ui.horizontal(|ui| {
                    let specs = c.cam.param_specs();
                    let mut add: Option<String> = None;
                    egui::ComboBox::from_id_salt(("camauto", ed.id))
                        .selected_text(tr(k::fx::AUTO_ADD))
                        .show_ui(ui, |ui| {
                            for s in specs {
                                if c.auto.iter().any(|cu| cu.param == s.name) {
                                    continue;
                                }
                                if ui.button(widgets::param_label(&s.name)).clicked() {
                                    add = Some(s.name.to_string());
                                }
                            }
                        });
                    if let Some(name) = add {
                        let v = c.cam.get_param(&name).unwrap_or(0.0);
                        c.auto.push(ParamCurve {
                            param: name,
                            keys: vec![kt_model::AutoKey::at(Tick(0), v)],
                            source: Default::default(),
                        });
                        changed = true;
                    }
                });
                let tl_view = self.tl_view();
                // the domain of the camera curves — ticks FROM THE START of the event
                let start = c.start;
                let to_tl = move |t: Tick| Tick(start.0 + t.0);
                let to_cur = move |t: Tick| Tick(t.0 - start.0);
                let actx = crate::automation::AutoCtx {
                    links: None,
                    doc: None,
                    me: kt_model::ClipId(0),
                    specs: c.cam.param_specs(),
                    range: (Tick(0), Tick(c.duration.0.max(1))),
                    view: crate::automation::view_in_curve(&to_cur, tl_view),
                    to_timeline: &to_tl,
                    to_curve: &to_cur,
                    frame_step,
                    linked: self.auto_axis_linked,
                    default_shape: self.model.doc().settings.default_shape,
                };
                let res = crate::automation::draw(
                    ui,
                    ("camauto", ed.id.0),
                    &actx,
                    &mut c.auto,
                    &mut ed.view,
                    playhead,
                    &mut hover_out,
                );
                changed |= res.changed;
                seek = res.seek;
                // the axis lock is one per program (R.40 item 15)
                axis_req = axis_req.merge(&res);

                widgets::group(ui, "cam.length", tr(k::grp::LENGTH), |ui| {
                ui.horizontal(|ui| {
                    // LENGTH IS EDITABLE (R.38 item 5): it was a read-only caption,
                    // and the block had no edges — there was no way to change it
                    ui.label(crate::tf!(k::cam::LENGTH, ""));
                    let mut secs = cur.duration.0 as f64 / 90_000.0;
                    // duration — a value WITHOUT a spec: the bounds are named
                    // here, in one place, and the row is shared (R.66)
                    if crate::widgets::plain_row(
                        ui,
                        &crate::widgets::NumRow {
                            label: "",
                            probe: "cam.duration",
                            unit: kt_model::ParamUnit::Sec,
                            min: 0.04,
                            max: 3600.0,
                            step: 0.05,
                            slider: None,
                        },
                        &mut secs,
                    )
                    .changed()
                    {
                        c.duration = kt_time::Tick(
                            ((secs * 90_000.0) as i64).max(kt_model::MIN_CLIP_DURATION.0),
                        );
                        changed = true;
                    }
                });
                });
                if changed {
                    edited = Some(c);
                }
                });
                crate::widgets::window_actions(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.button(tr(k::fx::CANCEL)).clicked() {
                            revert = true;
                        }
                    });
                });
                });
            });
        if win.closed() {
            open = false;
        }
        ed.open = open;
        if let Some(c) = edited {
            self.apply_coalesced(Command::SetCamera(c), ed.gesture);
        }
        if revert {
            self.apply_coalesced(Command::SetCamera(ed.backup.clone()), ed.gesture);
            ed.open = false;
        }
        // the graph's requests about the AXIS are applied in one place (R.40 item 15)
        self.apply_axis_req(axis_req);
        if let Some(t) = seek {
            self.player.seek(t);
        }
        if let Some(h) = hover_out {
            self.hover_hint = Some(h);
        }
    }
}
