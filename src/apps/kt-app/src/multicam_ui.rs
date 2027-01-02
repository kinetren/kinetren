//! The multicam's interface (multicam-convenience 3.1/3.3): the creation
//! window and the switch. The owner's M1: «A convenient multicam… not through the
//! morpher's UI "dumbly"… features are not thrown any old where» — the window is where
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

use kt_model::{picture_value, sound_value, AngleWhat, Command, MediaId, Override, PubId, PUB_ANGLE, PUB_SOUND};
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
            // By sound (the preselected method): the offsets compute HERE, synchronously —
            // the SAME door the pair sync uses (the peaks lock, `offset_from_pyramids` on
            // the UI thread); a camera whose peaks are absent or whose sound does not
            // match goes to the not-found row, never a silent zero
            let mut shifts: std::collections::HashMap<MediaId, Option<Tick>> =
                std::collections::HashMap::new();
            {
                let peaks = self.peaks.lock().unwrap();
                let levels = |m: &MediaId| {
                    peaks.get(m).map(|py| {
                        py.iter().map(|(l, _)| l.clone()).collect::<Vec<Vec<(i16, i16)>>>()
                    })
                };
                let (ref_media, ref_group) = &cameras[0];
                let ref_levels = levels(ref_media);
                let step = kt_media::PEAK_BLOCK_FRAMES;
                let fps = 90_000 / self.model.project().settings.fps.max(1) as i64;
                for (m, g) in &cameras {
                    if m == ref_media {
                        shifts.insert(*m, Some(Tick::ZERO));
                        continue;
                    }
                    let (Some(la), Some(lb)) = (ref_levels.as_ref(), levels(m)) else {
                        shifts.insert(*m, None);
                        continue;
                    };
                    match kt_media::sync::offset_from_pyramids(&la, &lb, step) {
                        Some(off) => {
                            // the SAME direction the pair sync moves: the camera's start
                            // adjusts so its sound aligns with the reference's
                            let a = ref_group.iter().find(|c| c.kind == kt_model::ClipKind::Video);
                            let b = g.iter().find(|c| c.kind == kt_model::ClipKind::Video);
                            let (Some(a), Some(b)) = (a, b) else {
                                shifts.insert(*m, None);
                                continue;
                            };
                            let mat_a = kt_model::clip_material_at(
                                a.source_in, a.start, a.duration, a.reversed, fps, a.start,
                            );
                            let mat_b = Tick(mat_a.0 + off.ticks.0);
                            let now = kt_model::clip_timeline_at(
                                b.source_in, b.start, b.duration, b.reversed, fps, mat_b,
                            );
                            shifts.insert(*m, Some(Tick(a.start.0 - now.0)));
                        }
                        None => {
                            shifts.insert(*m, None);
                        }
                    }
                }
            }
            self.multicam_create = Some(crate::multicam_ui::McCreate {
            ids,
            method: crate::multicam_ui::McMethod::Sound,
            rows: cameras
                .into_iter()
                .map(|(m, g)| {
                    let mut r = row(m, &g);
                    r.shift = shifts.get(&m).copied().flatten();
                    r.missing = r.shift.is_none();
                    r
                })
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
                    for (i, row) in mc.rows.iter_mut().chain(mc.recorder.iter_mut()).enumerate() {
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
                                // the not-found row: the three answers (D1), until answered;
                                // the probes are per row (the live walk answers each)
                                let leave_name: &'static str = Box::leak(
                                    format!("mc.row.leave.{i}").into_boxed_str(),
                                );
                                let li = ui.button(tr(k::mc::LEAVE));
                                crate::widgets::field_probe::note(leave_name, li.rect);
                                if li.clicked() {
                                    row.shift = Some(Tick::ZERO);
                                    row.missing = false;
                                }
                                let hand_name: &'static str = Box::leak(
                                    format!("mc.row.by_hand.{i}").into_boxed_str(),
                                );
                                let bh = ui.button(tr(k::mc::BY_HAND));
                                crate::widgets::field_probe::note(hand_name, bh.rect);
                                if bh.clicked() {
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
                    let okr = ui.button(tr(k::mc::CREATE));
                    crate::widgets::field_probe::note("mc.create.ok", okr.rect);
                    if okr.clicked() {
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
                    let cx = ui.button(tr(k::mc::CANCEL));
                    crate::widgets::field_probe::note("mc.create.cancel", cx.rect);
                    if cx.clicked() {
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
    pub fn multicam_menu_items(&mut self, ui: &mut egui::Ui, id: kt_model::ClipId, probe: &'static str) {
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
        let check = ui.add(egui::Checkbox::new(&mut on, tr(k::mc::AUDIO_FOLLOWS)));
        crate::widgets::field_probe::note(probe, check.rect);
        if check.clicked() {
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

    /// The DIGIT (multicam-convenience 3.3): the DIGIT is 1-based (the
    /// camera's number under the cell), the ANGLE INDEX is d-1. Bare d
    /// cuts-and-switches, Shift+d switches the piece under the playhead; on
    /// the angle the piece already shows — nothing (cut_switch answers an
    /// empty list). The moment is the SHOWN frame's tick.
    pub fn mc_digit(&mut self, d: u32, shift_held: bool) {
        let angle = d.saturating_sub(1);
        let at = Tick(self.player.video_playhead().0);
        let Some(pic) = self.multicam_pic_at(at) else { return };
        let proj = self.model.project();
        if shift_held {
            // switch-only: the piece under the playhead keeps its id
            self.apply(Command::SetAngle {
                id: pic,
                what: AngleWhat::Picture,
                value: kt_model::picture_value(angle),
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
        match kt_model::ops::cut_switch(proj, pic, at, angle, nc) {
            Ok(cmds) if cmds.is_empty() => {}
            Ok(cmds) => {
                self.apply_batch(cmds);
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

// ---- 3.2/3.4: the angle viewer ----------------------------------------------
//
// The orchestrator is the REEL PREVIEW SERVICE (the reel-strip precedent): the
// app enumerates the composition's angles, hands an override-set each to
// `request_reel_preview`, and the ordinary reel renders compose off the UI
// thread (the engine sees ordinary reel renders; no multicam path in the
// engine). The cells' composed pictures are accounted on the ledger under
// `Tenant::AngleCells`.

/// The angle viewer's session: the split (the grid's share of the preview
/// area), the per-angle composed frames and their textures.
pub struct McViewer {
    /// The grid's share of the preview area's width, 0.25..0.75. Remembered.
    pub split: f32,
    /// The composition the viewer was opened on.
    pub seq: MediaId,
    /// The pair the viewer was opened on: the cut and the switch land here.
    pub piece: kt_model::ClipId,
    /// Per angle: the name, the overrides (ANGLE=i, SOUND=the pair's pick).
    pub angles: Vec<(String, Vec<Override>)>,
    /// The hashes the angle keys were built with (the withdrawal's set).
    pub hashes: Vec<u64>,
    /// The ready cell pictures (the frame nearest the shown moment per angle).
    pub pics: Vec<Option<std::sync::Arc<egui::ColorImage>>>,
    /// The uploaded textures, one per angle, rebuilt when the picture changes.
    pub tex: Vec<Option<egui::TextureHandle>>,
    /// The picture stamps (the bytes' hash): what the texture was built from.
    pub stamps: Vec<u64>,
    /// The moment the cells were composed at (the shown tick rounded to the frame).
    pub moment: i64,
}

impl McViewer {
    fn account(&self) -> kt_time::mem::Account {
        kt_time::mem::open(kt_time::mem::Tenant::AngleCells, 0)
    }
    fn bytes(&self) -> u64 {
        self.pics
            .iter()
            .flatten()
            .map(|p| (p.pixels.len() * 4) as u64)
            .sum()
    }
}

impl crate::app::KtApp {
    /// The corner "Angles" button (D4): beside the geometry toggle's place, on
    /// the frame itself. Visible while the playhead stands on a multicam piece
    /// (paused — the corner controls' rule) and ALWAYS while the grid is open
    /// (a thing that can be opened never loses its off switch).
    pub fn mc_corner_button(&mut self, ui: &mut egui::Ui, img: egui::Rect) {
        let playing = self.player.transport.is_playing();
        let open = self.mc_viewer.is_some();
        // while the grid is open the button stands in the SPLIT LAYOUT's own
        // corner (draw_multicam_viewer draws it beside the grid, through
        // playback); closed, the geomctl rule: paused and on a piece only.
        // THE GATE IS TWO-LEVEL (a frame costs what is visible): a project
        // without a multicam composition answers at O(sequences) — the clips
        // walk never happens; a multicam project's piece walk is cached by
        // (model revision, playhead frame) — recomputed only when either moves
        if !open && !self.has_multicam_cached() {
            return;
        }
        let on_piece = self.multicam_pic_at_cached();
        let size = egui::vec2(46.0, 22.0);
        let rect = egui::Rect::from_min_size(egui::pos2(img.left() + 6.0, img.top() + 6.0), size);
        let on = self.mc_viewer.is_some();
        let r = ui.put(rect, egui::Button::selectable(on, tr(k::mc::ANGLES)));
        crate::widgets::field_probe::note("preview.mc_angles", r.rect);
        if r.clicked() {
            if on {
                self.mc_viewer_close();
            } else {
                self.mc_viewer_open();
            }
        }
        if r.hovered() {
            self.hint(r, tr(k::mc::ANGLES_HINT));
        }
    }

    /// Open the viewer on the piece under the playhead: an override-set per
    /// angle (ANGLE=i, SOUND=the pair's pick).
    pub fn mc_viewer_open(&mut self) {
        let at = Tick(self.player.video_playhead().0);
        let Some(piece) = self.multicam_pic_at(at) else {
            return;
        };
        let proj = self.model.project();
        let Some(c) = proj.clips.iter().find(|c| c.id == piece) else { return };
        let Some(seq) = proj.sequence(c.media) else { return };
        let Some(mc) = seq.multicam.clone() else { return };
        let sound = c
            .link_group
            .and_then(|g| {
                proj.clips.iter().find(|x| {
                    x.link_group == Some(g) && x.kind == kt_model::ClipKind::Audio && x.media == c.media
                })
            })
            .and_then(|sc| sc.overrides.iter().find(|o| o.pub_id == PUB_SOUND))
            .map(|o| o.value.clone())
            .unwrap_or_else(|| sound_value(kt_model::SoundSel::Fixed(0)));
        let mut sets: Vec<(String, Vec<Override>)> = Vec::new();
        let mut hashes = Vec::new();
        let doc = self.model.doc_arc();
        for (i, a) in mc.angles.iter().enumerate() {
            let ov = vec![
                Override::value(PUB_ANGLE, picture_value(i as u32)),
                Override::value(PUB_SOUND, sound.clone()),
            ];
            let h = kt_engine::instance_content(&doc, seq.id, &ov);
            hashes.push(h);
            sets.push((a.name.clone(), ov));
        }
        let split = self.workspace.mc_split.unwrap_or(0.32);
        self.mc_viewer = Some(McViewer {
            split,
            seq: seq.id,
            piece,
            angles: sets,
            hashes,
            pics: Vec::new(),
            tex: Vec::new(),
            stamps: Vec::new(),
            moment: at.0,
        });
        self.mc_ask_angles();
    }

    pub fn mc_viewer_close(&mut self) {
        if let Some(v) = self.mc_viewer.take() {
            let live: std::collections::HashSet<u64> = v.hashes.iter().copied().collect();
            self.reel_previews.invalidate_seq(v.seq, &live);
            v.account().set(0);
        }
    }

    /// Ask the reel-preview service for every angle: the app's OWN wrapper
    /// does the whole bake (the reserved handles splice first, the SAME
    /// apply_overrides body resolve_reel calls).
    fn mc_ask_angles(&mut self) {
        let Some(v) = self.mc_viewer.as_ref() else { return };
        let (seq, hashes) = (v.seq, v.hashes.clone());
        let angles = v.angles.clone();
        for (i, (_, ov)) in angles.iter().enumerate() {
            let key = crate::reel_preview::ReelKey { seq, hash: hashes[i] };
            self.request_reel_preview(key, ov);
        }
    }

    /// The viewer's draw: the grid beside the picture, the cells composed off
    /// thread by the reel-preview service, the clicks landing cuts and
    /// switches. While playing the cells hold their last picture dimmed (the
    /// service's lane pauses with the play) — the starved cell is the
    /// delta's dimmed hold, never ahead of the program frame.
    pub fn draw_multicam_viewer(&mut self, ui: &mut egui::Ui, img: egui::Rect) {
        let Some(mut v) = self.mc_viewer.take() else { return };
        let playing = self.player.transport.is_playing();
        let at = self.player.video_playhead();
        // a pause composes each cell once per (moment, revision)
        if !playing && at.0 != v.moment {
            v.moment = at.0;
            self.mc_ask_angles();
        }
        let keys: Vec<crate::reel_preview::ReelKey> = v
            .hashes
            .iter()
            .map(|&h| crate::reel_preview::ReelKey { seq: v.seq, hash: h })
            .collect();
        v.pics = keys
            .iter()
            .map(|key| {
                self.reel_previews
                    .get(key)
                    .and_then(|rp| rp.strip.as_ref().and_then(|st| st.at(at.0).cloned()))
            })
            .collect();
        let used = v.pics.iter().flatten().map(|p| (p.pixels.len() * 4) as u64).sum();
        v.account().set(used);

        // the split: the grid takes the right share, dragged
        let w = img.width() * v.split.clamp(0.25, 0.75);
        let grid_rect = egui::Rect::from_min_size(egui::pos2(img.right() - w, img.top()), egui::vec2(w, img.height()));
        let n = v.angles.len();
        let cols = if n <= 4 { 2 } else if n <= 9 { 3 } else { 4 };
        let rows = n.div_ceil(cols);
        let cell_w = grid_rect.width() / cols as f32;
        let cell_h = (grid_rect.height() - rows as f32 * 14.0) / rows as f32;
        let painter = ui.painter_at(img);
        painter.rect_filled(grid_rect, 0.0, egui::Color32::from_gray(24));
        let mut clicked: Option<(usize, bool)> = None;
        for (i, (name, _)) in v.angles.iter().enumerate() {
            let cx = grid_rect.left() + (i % cols) as f32 * cell_w;
            let cy = grid_rect.top() + (i / cols) as f32 * (cell_h + 14.0);
            let cell = egui::Rect::from_min_size(egui::pos2(cx, cy), egui::vec2(cell_w, cell_h));
            let active = self.mc_cell_active(at, i);
            if let Some(tex) = v.tex.get(i)
                && let Some(t) = tex
            {
                let scale = (cell.width() / t.size()[0] as f32).min(cell.height() / t.size()[1] as f32);
                let sz = egui::vec2(t.size()[0] as f32 * scale, t.size()[1] as f32 * scale);
                let inner = egui::Rect::from_center_size(cell.center(), sz);
                let tint = if active { egui::Color32::WHITE } else { egui::Color32::from_gray(130) };
                painter.image(t.id(), inner, egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(1.0, 1.0)), tint);
            } else {
                // the placeholder: grey + the number (the poster's honest stand-in)
                painter.rect_filled(cell, 2.0, egui::Color32::from_gray(48));
                painter.text(cell.center(), egui::Align2::CENTER_CENTER, format!("{}", i + 1), egui::FontId::proportional(14.0), egui::Color32::from_gray(160));
            }
            if active {
                painter.rect_stroke(cell, 2.0, egui::Stroke::new(2.0, egui::Color32::from_rgb(80, 160, 255)), egui::StrokeKind::Inside);
            }
            painter.text(
                egui::pos2(cell.left() + 2.0, cell.bottom() + 1.0),
                egui::Align2::LEFT_TOP,
                format!("{} · {}", i + 1, name),
                egui::FontId::proportional(11.0),
                if active { egui::Color32::WHITE } else { egui::Color32::from_gray(150) },
            );
            let r = ui.allocate_rect(cell, egui::Sense::click());
            if r.clicked() {
                clicked = Some((i, ui.input(|inp| inp.modifiers.shift)));
            }
            if r.hovered() {
                let words = crate::i18n::interp(
                    crate::i18n::tr(k::mc::CELL_HINT),
                    &[(&(i + 1) as &dyn std::fmt::Display)],
                );
                self.hover_hint = Some(words);
            }
        }
        // the button in the SPLIT LAYOUT's corner: the off switch stands beside
        // the grid through playback (D4)
        {
            let playing = self.player.transport.is_playing();
            let size = egui::vec2(46.0, 22.0);
            let rect = egui::Rect::from_min_size(
                egui::pos2(grid_rect.left() + 6.0, if playing { img.top() + 6.0 } else { img.top() + 6.0 }),
                size,
            );
            let r = ui.put(rect, egui::Button::selectable(true, tr(k::mc::ANGLES)));
            if r.clicked() {
                self.mc_viewer_close();
            }
        }
        // the drag handle of the split
        let handle = egui::Rect::from_center_size(egui::pos2(grid_rect.left(), img.center().y), egui::vec2(8.0, img.height()));
        let hr = ui.allocate_rect(handle, egui::Sense::drag());
        if hr.dragged()
            && let Some(pos) = hr.interact_pointer_pos()
        {
            let frac = ((img.right() - pos.x) / img.width()).clamp(0.25, 0.75);
            v.split = frac;
            self.workspace.mc_split = Some(frac);
        }
        // the textures: rebuilt when the picture's stamp changes
        while v.tex.len() < v.pics.len() {
            v.tex.push(None);
        }
        while v.stamps.len() < v.pics.len() {
            v.stamps.push(0);
        }
        for (i, pic) in v.pics.iter().enumerate() {
            let Some(p) = pic else { continue };
            let stamp = xxhash_rust::xxh3::xxh3_64(bytemuck_bytes(p));
            if v.stamps[i] != stamp {
                v.stamps[i] = stamp;
                v.tex[i] = Some(ui.ctx().load_texture(
                    format!("mc.cell.{i}.{stamp}"),
                    (**p).clone(),
                    egui::TextureOptions::LINEAR,
                ));
            }
        }
        self.mc_viewer = Some(v);
        if let Some((i, shift)) = clicked {
            let at = Tick(self.player.video_playhead().0);
            let Some(pic) = self.multicam_pic_at(at) else { return };
            if shift {
                self.apply(Command::SetAngle {
                    id: pic,
                    what: AngleWhat::Picture,
                    value: kt_model::picture_value(i as u32),
                });
            } else {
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
                    kt_model::ops::cut_switch(proj, pic, at, i as u32, nc)
                };
                match created {
                    Ok(cmds) if !cmds.is_empty() => {
                        if self.apply_batch(cmds) {
                            self.note(crate::tf!(k::mc::SWITCHED, i as i64, (at.0 as f64 / 90_000.0)));
                        }
                    }
                    Ok(_) => {}
                    Err(e) => self.warn(e.to_string()),
                }
            }
        }
    }

    /// Whether the cell `i` is the angle the pair under the playhead shows.
    fn mc_cell_active(&self, at: Tick, i: usize) -> bool {
        let proj = self.model.project();
        let Some(c) = proj.clips.iter().find(|c| {
            c.kind == kt_model::ClipKind::Video
                && c.start <= at
                && at < c.start + c.duration
                && proj.sequence(c.media).is_some_and(|s| s.multicam.is_some())
        }) else {
            return i == 0;
        };
        match c.overrides.iter().find(|o| o.pub_id == PUB_ANGLE).and_then(|o| kt_model::angle_of(&o.value)) {
            Some(a) => a as usize == i,
            None => i == 0,
        }
    }
}

/// The bytes of a ColorImage, for the cell stamp.
fn bytemuck_bytes(p: &egui::ColorImage) -> &[u8] {
    unsafe {
        std::slice::from_raw_parts(p.pixels.as_ptr() as *const u8, p.pixels.len() * 4)
    }
}


impl crate::app::KtApp {
    /// The multicam-anywhere answer, cached by the model revision: the gate of
    /// the corner button (a project without a multicam pays no clips walk).
    pub(crate) fn has_multicam_cached(&mut self) -> bool {
        let rev = self.model_rev;
        if self.mc_any_cache.0 != Some(rev) {
            let any = self
                .model
                .project()
                .sequences
                .iter()
                .any(|s| s.multicam.is_some());
            self.mc_any_cache = (Some(rev), any);
        }
        self.mc_any_cache.1
    }

    /// The picture piece under the playhead, cached by (model revision,
    /// playhead frame): the corner button's visibility reads it per frame, and
    /// while paused the answer changes only on a seek or an edit.
    pub(crate) fn multicam_pic_at_cached(&mut self) -> bool {
        let rev = self.model_rev;
        let head = self.player.transport.playhead().0;
        if self.mc_piece_cache.0 != Some((rev, head)) {
            let at = Tick::from_audio_frames(head);
            let on = self.multicam_pic_at(at).is_some();
            self.mc_piece_cache = (Some((rev, head)), on);
        }
        self.mc_piece_cache.1
    }
}
