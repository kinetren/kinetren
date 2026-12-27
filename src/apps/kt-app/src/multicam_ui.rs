//! The multicam's interface (multicam-convenience 3.1/3.3): the creation
//! window and the switch. The owner's M1: «Удобный multicam… не через ui
//! морфера "в тупую"… не выкидывать фичи куда-попало» — the window is where
//! the creation happens, the switch is on the picture he judges and on the
//! digits, the angle and the sound ride the instance's own composition
//! parameters.
//!
//! Named reading (tasks.md): v1's method combo offers By sound and By start —
//! both complete; By timecode's model half and read are done (2.1, McSync),
//! its WINDOW half needs the media infos at hand and lands with the next
//! slice — a method that cannot answer is not offered (rule 16), the choice
//! list stays whole for what v1 delivers (checklist 32).

use crate::i18n::{k, tr};
use eframe::egui;

use kt_model::{AngleWhat, Command, MediaId, PubId};
use kt_time::Tick;

/// The method the window matches the cameras by (D1).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum McMethod {
    /// `offset_from_pyramids` of each camera against the reference.
    Sound,
    /// Every camera stands where it stands.
    Start,
}

/// One camera row of the window: its media, its shown name, and the shift the
/// match found (`None` until found, or after the person pinned zero).
pub struct McRow {
    pub media: MediaId,
    pub name: String,
    pub shift: Option<Tick>,
    pub missing: bool,
}

/// The creation window's session (one at a time).
pub struct McCreate {
    pub ids: Vec<kt_model::ClipId>,
    pub method: McMethod,
    pub rows: Vec<McRow>,
    pub recorder: Vec<McRow>,
}

impl crate::app::KtApp {
    /// The ONE body of "Create multicam…" (rule 17): the selection's
    /// right-click item and the Edit menu item both call this. The rows are
    /// the selection grouped by MEDIA, the cameras ordered by their earliest
    /// clip (the create's own order), a file without picture — the recorder.
    pub fn begin_create_multicam(&mut self) {
        let ids: Vec<kt_model::ClipId> = self.selected.iter().copied().collect();
        if ids.len() < 2 {
            self.warn(tr(k::mc::NEED_TWO));
            return;
        }
        let proj = self.model.project();
        let mut groups: Vec<(MediaId, Vec<&kt_model::ClipEvent>)> = Vec::new();
        for id in &ids {
            let Some(c) = proj.clips.iter().find(|c| c.id == *id) else { continue };
            match groups.iter_mut().find(|(m, _)| *m == c.media) {
                Some((_, g)) => g.push(c),
                None => groups.push((c.media, vec![c])),
            }
        }
        eprintln!("DBG mc: ids={} proj.clips={}", ids.len(), proj.clips.iter().count());
        if groups.len() < 2 {
            self.warn(tr(k::mc::NEED_TWO));
            return;
        }
        let row = |m: MediaId, g: &[&kt_model::ClipEvent]| crate::multicam_ui::McRow {
            media: m,
            name: proj
                .media
                .iter()
                .find(|f| f.id == m)
                .map(|f| {
                    std::path::Path::new(&f.path)
                        .file_name()
                        .map(|x| x.to_string_lossy().into_owned())
                        .unwrap_or_else(|| f.path.clone())
                })
                .unwrap_or_else(|| m.0.to_string()),
            shift: None,
            missing: false,
        };
        let (mut cameras, recorders): (Vec<_>, Vec<_>) = groups
            .into_iter()
            .partition(|(_, g)| g.iter().any(|c| c.kind == kt_model::ClipKind::Video));
        cameras.sort_by_key(|(m, g)| {
            (g.iter().map(|c| c.start.0).min().unwrap_or(0), m.0)
        });
        if cameras.len() < 2 {
            self.warn(tr(k::mc::NEED_TWO));
            return;
        }
        eprintln!("DBG mc: session opened, rows={}", cameras.len());
        self.multicam_create = Some(crate::multicam_ui::McCreate {
            ids,
            method: crate::multicam_ui::McMethod::Sound,
            rows: cameras
                .into_iter()
                .map(|(m, g)| row(m, &g))
                .collect(),
            recorder: recorders.into_iter().map(|(m, g)| row(m, &g)).collect(),
        });
    }

    /// The window's draw (one at a time; the registry row `mc_create`).
    pub fn draw_multicam_create(&mut self, ctx: &egui::Context) {
        let Some(mut mc) = self.multicam_create.take() else { return };
        let mut go = false;
        let mut cancel = false;
        let win = crate::window_shell::Shell::new(
            egui::Id::new("mc_create"),
            tr(k::mc::TITLE),
            crate::window_shell::Kind::Dialog,
        )
        .probe("mc_create")
        .show(ctx, |ui| {
            crate::widgets::window_body(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(tr(k::mc::METHOD));
                    let (snd, st) = (
                        tr(k::mc::METHOD_SOUND),
                        tr(k::mc::METHOD_START),
                    );
                    egui::ComboBox::from_id_salt("mc.method")
                        .selected_text(match mc.method {
                            crate::multicam_ui::McMethod::Sound => snd,
                            crate::multicam_ui::McMethod::Start => st,
                        })
                        .show_ui(ui, |ui| {
                            ui.selectable_value(
                                &mut mc.method,
                                crate::multicam_ui::McMethod::Sound,
                                snd,
                            );
                            ui.selectable_value(
                                &mut mc.method,
                                crate::multicam_ui::McMethod::Start,
                                st,
                            );
                        });
                });
                ui.separator();
                ui.label(tr(k::mc::CAMERAS));
                // the cameras can outgrow the window: the rows scroll
                egui::ScrollArea::vertical().show(ui, |ui| {
                    let proj = self.model.project();
                    let names: std::collections::HashMap<MediaId, String> = proj
                        .media
                        .iter()
                        .map(|f| (f.id, f.path.clone()))
                        .collect();
                    for row in mc.rows.iter_mut().chain(mc.recorder.iter_mut()) {
                        ui.horizontal(|ui| {
                            let file = names
                                .get(&row.media)
                                .map(|p| {
                                    std::path::Path::new(p)
                                        .file_name()
                                        .map(|x| x.to_string_lossy().into_owned())
                                        .unwrap_or_else(|| p.clone())
                                })
                                .unwrap_or_default();
                            ui.label(file);
                            if let Some(sh) = row.shift {
                                ui.colored_label(
                                    egui::Color32::from_rgb(160, 200, 160),
                                    format!("{:+.2} s", sh.0 as f64 / 90_000.0),
                                );
                            } else if row.missing {
                                // the not-found row: the three answers (D1), until answered
                                if ui.button(tr(k::mc::LEAVE)).clicked() {
                                    row.shift = Some(Tick::ZERO);
                                    row.missing = false;
                                }
                                if ui.button(tr(k::mc::BY_HAND)).clicked() {
                                    row.shift = Some(Tick::ZERO);
                                    row.missing = false;
                                }
                            } else {
                                ui.weak("…");
                            }
                        });
                    }
                });
                ui.separator();
                ui.horizontal(|ui| {
                    let undecided = mc.rows.iter().filter(|r| r.shift.is_none()).count();
                    if ui.button(tr(k::mc::CREATE)).clicked() {
                        if undecided == 0 {
                            go = true;
                        } else {
                            // rule 16: what is undecided is said in words, in the error's place
                            let names: Vec<String> = mc
                                .rows
                                .iter()
                                .filter(|r| r.shift.is_none())
                                .map(|r| r.name.clone())
                                .collect();
                            self.warn(tr(k::mc::NOT_FOUND)
                                .replace("{0}", &names.join(", "))
                                .replace("{1}", &mc.rows.first().map(|r| r.name.clone()).unwrap_or_default()));
                        }
                    }
                    if ui.button(tr(k::mc::CANCEL)).clicked() {
                        cancel = true;
                    }
                });
            });
        });
        if win.closed() || cancel {
            return; // the session is dropped: nothing was created
        }
        self.multicam_create = Some(mc);
        if !go {
            return;
        }
        // OK: build the plan and create, ONE undo step
        let mc = self.multicam_create.take().expect("the session stands");
        let sync = match mc.method {
            crate::multicam_ui::McMethod::Start => kt_model::ops::McSync::Start,
            crate::multicam_ui::McMethod::Sound => kt_model::ops::McSync::Sound(
                mc.rows
                    .iter()
                    .map(|r| (r.media, r.shift.expect("all set to go")))
                    .collect(),
            ),
        };
        let proj = self.model.project();
        let created = {
            let mut nc = kt_model::ops::NestIds {
                media: &mut (proj.media.iter().map(|m| m.id.0).max().unwrap_or(0) + 1),
                clip: &mut (proj.max_clip_id() + 1),
                group: &mut (proj.max_group_id() + 1),
                transition: &mut 1,
                morph: &mut 1,
                camera: &mut 1,
            };
            kt_model::ops::create_multicam(proj, &mc.ids, "Multicam", &sync, nc)
        };
        let (cmds, _made) = match created {
            Ok(r) => r,
            Err(e) => {
                self.warn(e.to_string());
                return;
            }
        };
        if self.apply_batch(cmds) {
            self.note(tr(k::mc::CREATE));
        }
    }

    /// The instance's multicam items inside the event menu (rule 17): the
    /// audio mode. "Expand multicam" is the generic EXPAND HERE (it already
    /// covers the multicam piece; a second item doing the same is rule 9).
    pub fn multicam_menu_items(&mut self, ui: &mut egui::Ui, id: kt_model::ClipId) {
        let proj = self.model.project();
        let Some(c) = proj.clips.iter().find(|c| c.id == id) else { return };
        let Some(seq) = proj.sequence(c.media) else { return };
        let Some(mc) = seq.multicam.as_ref() else { return };
        // the sound piece of the pair carries the mode
        let (snd_id, follows, pic_angle) = {
            let pic = proj
                .clips
                .iter()
                .find(|x| c.link_group.is_some() && x.link_group == c.link_group && x.kind == kt_model::ClipKind::Video);
            let pic_angle = pic
                .and_then(|pc| pc.overrides.iter().find(|o| o.pub_id == PubId(u64::MAX - 1)))
                .and_then(|o| kt_model::angle_of(&o.value))
                .unwrap_or(0);
            let snd = proj
                .clips
                .iter()
                .find(|x| c.link_group.is_some() && x.link_group == c.link_group && x.kind == kt_model::ClipKind::Audio);
            let follows = snd
                .and_then(|sc| sc.overrides.iter().find(|o| o.pub_id == PubId(u64::MAX)))
                .and_then(|o| kt_model::sound_of(&o.value))
                .is_some_and(|s| matches!(s, kt_model::SoundSel::Follow(_)));
            (snd.map(|s| s.id), follows, pic_angle)
        };
        let Some(snd_id) = snd_id else { return };
        let mut on = follows;
        if ui
            .add(egui::Checkbox::new(&mut on, tr(k::mc::AUDIO_FOLLOWS)))
            .clicked()
        {
            let pick = if on {
                kt_model::sound_value(kt_model::SoundSel::Follow(pic_angle))
            } else {
                kt_model::sound_value(kt_model::SoundSel::Fixed(pic_angle))
            };
            self.apply(Command::SetAngle {
                id: snd_id,
                what: AngleWhat::Sound,
                value: pick,
            });
            ui.close();
        }
    }

    /// The DIGIT (multicam-convenience 3.3): bare d cuts-and-switches, Shift+d
    /// switches the piece under the playhead; on the angle the piece already
    /// shows — nothing (cut_switch answers an empty list). The moment is the
    /// SHOWN frame's tick.
    pub fn mc_digit(&mut self, d: u32, shift_held: bool) {
        let at = Tick(self.player.video_playhead().0);
        let Some(pic) = self.multicam_pic_at(at) else { return };
        let proj = self.model.project();
        if shift_held {
            // switch-only: the piece under the playhead keeps its id
            self.apply(Command::SetAngle {
                id: pic,
                what: AngleWhat::Picture,
                value: kt_model::picture_value(d),
            });
            return;
        }
        let mut nc = kt_model::ops::NestIds {
            media: &mut (proj.media.iter().map(|m| m.id.0).max().unwrap_or(0) + 1),
            clip: &mut (proj.max_clip_id() + 1),
            group: &mut (proj.max_group_id() + 1),
            transition: &mut 1,
            morph: &mut 1,
            camera: &mut 1,
        };
        match kt_model::ops::cut_switch(proj, pic, at, d, nc) {
            Ok(cmds) if cmds.is_empty() => {}
            Ok(cmds) => {
                if self.apply_batch(cmds) {
                    self.note(crate::tf!(k::mc::SWITCHED, d as i64, (at.0 as f64 / 90_000.0)));
                }
            }
            Err(e) => self.warn(e.to_string()),
        }
    }

    /// The multicam PICTURE piece under the playhead — the gate of the digits.
    pub fn multicam_pic_at(&self, at: Tick) -> Option<kt_model::ClipId> {
        let proj = self.model.project();
        proj.clips
            .iter()
            .find(|c| {
                c.kind == kt_model::ClipKind::Video
                    && c.start <= at
                    && at < c.start + c.duration
                    && proj
                        .sequence(c.media)
                        .is_some_and(|s| s.multicam.is_some())
            })
            .map(|c| c.id)
    }
}
