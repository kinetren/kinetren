//! Window “Project settings” (R.62): raster, frame rate, audio rate,
//! default conform rule, pitch engine, keyframe form.
//!
//! One body with the combo of the preview panel: both doors send `Command::SetSettings`
//! (rule 17). Applying sets `settings_explicit` — from this moment on
//! the first clip into an empty project does not touch the settings (rule 20).
//! An impossible value (odd raster, 29.97) is refused with a reason, not
//! silence (rule 16).

use crate::app::KtApp;
use crate::i18n::{k, tr};
use eframe::egui;
use kt_model::{Command, ConformRule, LoudnessStandard, LoudnessTarget, PitchEngine, SegShape};

/// Divisors of 90 000 within 1…120 — frame rates that the tick grid
/// expresses exactly. 29.97 does not fall here by construction.
pub const FPS_CHOICES: [u32; 12] = [12, 15, 18, 20, 24, 25, 30, 36, 45, 48, 50, 60];

pub struct SettingsWindow {
    /// `Some` — the window edits the REEL (the working view inside it): only raster and
    /// fps, each with an “as in project” checkbox (R.62).
    pub reel: Option<kt_model::MediaId>,
    pub inherit_size: bool,
    pub inherit_fps: bool,
    pub width: String,
    pub height: String,
    pub fps: String,
    pub conform: ConformRule,
    pub pitch: PitchEngine,
    pub shape: SegShape,
    pub loudness: LoudnessTarget,
    pub error: Option<String>,
    pub focus: bool,
    /// "Save as template…" pressed: the name is typed IN PLACE of the button row
    /// (welcome-window-and-tour D6) — no extra window (R.63 item 12).
    pub template_name: Option<String>,
}

/// Raster: both numbers are even and within 16…8192.
pub fn parse_size(w: &str, h: &str) -> Result<(u32, u32), String> {
    let one = |s: &str| -> Option<u32> {
        let v: u32 = s.trim().parse().ok()?;
        ((16..=8192).contains(&v) && v.is_multiple_of(2)).then_some(v)
    };
    match (one(w), one(h)) {
        (Some(w), Some(h)) => Ok((w, h)),
        _ => Err(tr(k::settings::BAD_SIZE).to_string()),
    }
}

/// Frame rate: an integer divisor of 90 000 within 1…120. “29.97” is
/// not an integer, “7” is not a divisor; both are refused with a reason.
pub fn parse_fps(s: &str) -> Result<u32, String> {
    let v: f64 = s.trim().parse().map_err(|_| tr(k::settings::BAD_FPS).to_string())?;
    let n = v.round();
    if (v - n).abs() > 1e-9 || !(1.0..=120.0).contains(&n) || 90_000 % (n as i64) != 0 {
        return Err(tr(k::settings::BAD_FPS).to_string());
    }
    Ok(n as u32)
}

fn shape_label(s: &SegShape) -> &'static str {
    match s {
        SegShape::Linear => tr(k::fx::SHAPE_LINEAR),
        SegShape::Smooth { .. } => tr(k::fx::SHAPE_SMOOTH),
        SegShape::Hold => tr(k::fx::SHAPE_HOLD),
        SegShape::EaseIn { .. } => tr(k::fx::SHAPE_EASE_IN),
        SegShape::EaseOut { .. } => tr(k::fx::SHAPE_EASE_OUT),
        _ => tr(k::fx::SHAPE_ZIGZAG),
    }
}

pub(crate) fn standard_label(s: LoudnessStandard) -> &'static str {
    match s {
        LoudnessStandard::EbuR128 => tr(k::loudness::STD_EBU),
        LoudnessStandard::AtscA85 => tr(k::loudness::STD_ATSC),
        LoudnessStandard::Streaming => tr(k::loudness::STD_STREAMING),
        LoudnessStandard::Podcast => tr(k::loudness::STD_PODCAST),
        LoudnessStandard::Custom => tr(k::loudness::STD_CUSTOM),
    }
}

fn standard_probe(s: LoudnessStandard) -> &'static str {
    match s {
        LoudnessStandard::EbuR128 => "settings.loud.ebu",
        LoudnessStandard::AtscA85 => "settings.loud.atsc",
        LoudnessStandard::Streaming => "settings.loud.streaming",
        LoudnessStandard::Podcast => "settings.loud.podcast",
        LoudnessStandard::Custom => "settings.loud.custom",
    }
}

/// Name of the rule probe for live scenarios (`settings.conform.<rule>`).
fn rule_probe(r: ConformRule) -> &'static str {
    match r {
        ConformRule::Fit => "settings.conform.fit",
        ConformRule::Fill => "settings.conform.fill",
        ConformRule::Stretch => "settings.conform.stretch",
        ConformRule::AsIs => "settings.conform.as_is",
    }
}

pub fn rule_label(r: ConformRule) -> &'static str {
    match r {
        ConformRule::Fit => tr(k::fx::CONFORM_FIT),
        ConformRule::Fill => tr(k::fx::CONFORM_FILL),
        ConformRule::Stretch => tr(k::fx::CONFORM_STRETCH),
        ConformRule::AsIs => tr(k::fx::CONFORM_AS_IS),
    }
}

impl KtApp {
    /// Open the window on the DOCUMENT's current settings (settings are a property
    /// of the document, not of the opened reel).
    pub fn open_project_settings(&mut self) {
        let s = self.model.document().settings.clone();
        // inside a reel the same door edits the REEL: it has its own raster and fps
        let reel = self.model.editing();
        let seq = reel.and_then(|id| self.model.document().sequence(id).cloned());
        let (inherit_size, inherit_fps, w, h, fps) = match seq {
            Some(seq) => (
                seq.raster.is_none(),
                seq.fps.is_none(),
                seq.raster.map(|r| r.0).unwrap_or(s.width),
                seq.raster.map(|r| r.1).unwrap_or(s.height),
                seq.fps.unwrap_or(s.fps),
            ),
            None => (false, false, s.width, s.height, s.fps),
        };
        self.settings_win = Some(SettingsWindow {
            reel,
            inherit_size,
            inherit_fps,
            width: w.to_string(),
            height: h.to_string(),
            fps: fps.to_string(),
            conform: s.conform,
            pitch: s.pitch_engine,
            shape: s.default_shape,
            loudness: self.model.document().loudness,
            error: None,
            focus: true,
            template_name: None,
        });
    }

    pub(crate) fn draw_settings_window(&mut self, ctx: &egui::Context) {
        let Some(mut d) = self.settings_win.take() else { return };
        let mut open = true;
        let mut apply = false;
        let mut cancel = false;
        let mut save_template: Option<String> = None;
        let cur = self.model.doc().settings.clone();
        let reel_name =
            d.reel.and_then(|id| {
                self.model
                    .doc()
                    .sequence(id)
                    .map(|s| crate::i18n::reel_display_name(&s.name).into_owned())
            });
        let title = match &reel_name {
            Some(n) => crate::tf!(k::settings::REEL_TITLE, n),
            None => tr(k::settings::TITLE).to_string(),
        };
        let is_reel = d.reel.is_some();
        let win = crate::window_shell::Shell::new(
            egui::Id::new("project_settings"),
            title,
            crate::window_shell::Kind::Dialog,
        )
            .detachable("project_settings")
            .width(560.0, [420.0, 240.0])
            .show(ctx, |ui| {
                crate::widgets::window_body(ui, |ui| {
                // GROUPS modeled on “Transform” (R.66): frame, audio,
                // curves. The collapsed state belongs to the window, not to the project.
                // the groups are cards in columns (fx-form-width): a card is never narrower than
                // the window's own minimum, the width its rows are made to fit
                let mut flow = crate::widgets::CardFlow::new(ui, "settings_groups", 420.0);
                flow.group("settings.frame", tr(k::grp::FRAME), |ui| {
                egui::Grid::new("project_settings_grid").num_columns(2).show(ui, |ui| {
                    ui.label(tr(k::settings::SIZE));
                    ui.horizontal(|ui| {
                        if is_reel {
                            ui.checkbox(&mut d.inherit_size, tr(k::settings::INHERIT));
                        }
                        let rw = ui.add_enabled(
                            !(is_reel && d.inherit_size),
                            egui::TextEdit::singleline(&mut d.width)
                                .id(egui::Id::new("settings_w"))
                                .desired_width(56.0),
                        );
                        crate::widgets::field_probe::note("settings.width", rw.rect);
                        if d.focus {
                            rw.request_focus();
                            d.focus = false;
                        }
                        ui.label("×");
                        let rh = ui.add_enabled(
                            !(is_reel && d.inherit_size),
                            egui::TextEdit::singleline(&mut d.height)
                                .id(egui::Id::new("settings_h"))
                                .desired_width(56.0),
                        );
                        crate::widgets::field_probe::note("settings.height", rh.rect);
                    });
                    ui.end_row();
                    ui.label(tr(k::settings::FPS));
                    ui.horizontal(|ui| {
                        if is_reel {
                            ui.checkbox(&mut d.inherit_fps, tr(k::settings::INHERIT));
                        }
                        let rf = ui.add_enabled(
                            !(is_reel && d.inherit_fps),
                            egui::TextEdit::singleline(&mut d.fps)
                                .id(egui::Id::new("settings_fps"))
                                .desired_width(48.0),
                        );
                        crate::widgets::field_probe::note("settings.fps", rf.rect);
                        for f in FPS_CHOICES {
                            if ui
                                .selectable_label(d.fps.trim() == f.to_string(), f.to_string())
                                .clicked()
                            {
                                d.fps = f.to_string();
                            }
                        }
                    });
                    ui.end_row();
                    if is_reel {
                        return;
                    }
                    ui.label(tr(k::settings::CONFORM));
                    ui.horizontal(|ui| {
                        for r in [
                            ConformRule::Fit,
                            ConformRule::Fill,
                            ConformRule::Stretch,
                            ConformRule::AsIs,
                        ] {
                            let resp = ui.selectable_value(&mut d.conform, r, rule_label(r));
                            crate::widgets::field_probe::note(rule_probe(r), resp.rect);
                        }
                    });
                    ui.end_row();
                    ui.end_row();
                });
                });
                flow.group("settings.audio", tr(k::grp::AUDIO), |ui| {
                egui::Grid::new("project_settings_audio").num_columns(2).show(ui, |ui| {
                    ui.label(tr(k::settings::SAMPLE_RATE));
                    ui.label(format!("{} Hz", cur.sample_rate));
                    ui.end_row();
                    ui.label(tr(k::settings::PITCH));
                    ui.horizontal(|ui| {
                        ui.selectable_value(
                            &mut d.pitch,
                            PitchEngine::Wsola,
                            tr(k::fx::PITCH_WSOLA),
                        );
                        ui.selectable_value(
                            &mut d.pitch,
                            PitchEngine::Vocoder,
                            tr(k::fx::PITCH_VOCODER),
                        );
                    });
                    ui.end_row();
                    // the document's loudness (loudness-norms, the owner's B6): a reel has none
                    if is_reel {
                        return;
                    }
                    ui.label(tr(k::loudness::STANDARD));
                    let mut pick = d.loudness.standard;
                    let cb = egui::ComboBox::from_id_salt("settings_loudness")
                        .selected_text(standard_label(pick))
                        .show_ui(ui, |ui| {
                            for st in LoudnessStandard::ALL {
                                let r = ui.selectable_value(&mut pick, st, standard_label(st));
                                crate::widgets::field_probe::note(standard_probe(st), r.rect);
                            }
                        });
                    crate::widgets::field_probe::note("settings.loud", cb.response.rect);
                    if pick != d.loudness.standard {
                        // Custom starts from the numbers that stand
                        d.loudness = match pick {
                            LoudnessStandard::Custom => LoudnessTarget { standard: pick, ..d.loudness },
                            st => LoudnessTarget::of(st),
                        };
                    }
                    ui.end_row();
                    ui.label(tr(k::loudness::TARGET));
                    ui.horizontal(|ui| {
                        let row = |probe, r: &std::ops::RangeInclusive<f64>, unit| crate::widgets::NumRow {
                            label: "",
                            probe,
                            unit,
                            min: *r.start(),
                            max: *r.end(),
                            step: 0.1,
                            slider: None,
                        };
                        let lufs = row("settings.loud.target", &kt_model::TARGET_LUFS, kt_model::ParamUnit::None);
                        let a = crate::widgets::plain_row(ui, &lufs, &mut d.loudness.target_lufs).changed();
                        ui.label("LUFS");
                        ui.label(tr(k::loudness::CEILING));
                        let peak = row("settings.loud.ceiling", &kt_model::CEILING_DBTP, kt_model::ParamUnit::None);
                        let b = crate::widgets::plain_row(ui, &peak, &mut d.loudness.ceiling_dbtp).changed();
                        ui.label("dBTP");
                        if a || b {
                            d.loudness.standard = LoudnessStandard::Custom;
                        }
                    });
                    ui.end_row();
                    ui.end_row();
                });
                });
                flow.group("settings.curves", tr(k::grp::CURVES), |ui| {
                egui::Grid::new("project_settings_curves").num_columns(2).show(ui, |ui| {
                    ui.label(tr(k::settings::SHAPE));
                    ui.horizontal(|ui| {
                        for s in [
                            SegShape::Linear,
                            SegShape::DEFAULT,
                            SegShape::Hold,
                            SegShape::EaseIn { tension: 1.0 },
                            SegShape::EaseOut { tension: 1.0 },
                        ] {
                            let same =
                                std::mem::discriminant(&d.shape) == std::mem::discriminant(&s);
                            // FRAMED even when not chosen: egui adds the frame's stroke to a
                            // frameless button's size only while it is hovered, and this row sets
                            // the window's width — every hover widened the window by two points
                            // for good (t918, shared-window-shell)
                            let b = egui::Button::selectable(same, shape_label(&s))
                                .frame_when_inactive(true);
                            if ui.add(b).clicked() {
                                d.shape = s;
                            }
                        }
                    });
                    ui.end_row();
                });
                });
                flow.end(ui);
                if let Some(e) = &d.error {
                    ui.colored_label(crate::app::HINT_ERROR, e);
                }
                ui.label(
                    egui::RichText::new(if is_reel {
                        tr(k::settings::REEL_NOTE)
                    } else if cur.settings_explicit {
                        tr(k::settings::EXPLICIT_NOTE)
                    } else {
                        tr(k::settings::ADOPT_NOTE)
                    })
                    .weak()
                    .small(),
                );
                });
                crate::widgets::window_actions(ui, |ui| {
                ui.horizontal(|ui| {
                    let ra = ui.button(tr(k::settings::APPLY));
                    crate::widgets::field_probe::note("settings.apply", ra.rect);
                    if ra.clicked() {
                        apply = true;
                    }
                    if ui.button(tr(k::settings::CANCEL)).clicked() {
                        cancel = true;
                    }
                    // the frame size and rate as a template of the welcome window (D6);
                    // a reel's settings are not a project's, so the door is the project's only
                    if !is_reel {
                        ui.separator();
                        match d.template_name.as_mut() {
                            None => {
                                let r = ui.button(tr(k::settings::SAVE_TEMPLATE));
                                crate::widgets::field_probe::note("settings.save_template", r.rect);
                                crate::widgets::hint(&r, tr(k::settings::SAVE_TEMPLATE_HINT));
                                if r.clicked() {
                                    d.template_name = Some(String::new());
                                }
                            }
                            Some(name) => {
                                let r = ui.add(
                                    egui::TextEdit::singleline(name)
                                        .id(egui::Id::new("settings_tpl"))
                                        .hint_text(tr(k::settings::TEMPLATE_NAME))
                                        .desired_width(120.0),
                                );
                                crate::widgets::field_probe::note("settings.template_name", r.rect);
                                if !r.has_focus() && name.is_empty() && !r.lost_focus() {
                                    r.request_focus();
                                }
                                let enter = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                                let rs = ui.button(tr(k::settings::TEMPLATE_SAVE));
                                crate::widgets::field_probe::note("settings.template_save", rs.rect);
                                if (enter || rs.clicked()) && !name.trim().is_empty() {
                                    save_template = Some(name.trim().to_string());
                                }
                            }
                        }
                    }
                });
                });
            });
        if win.closed() {
            open = false;
        }
        if let Some(name) = save_template {
            match (parse_size(&d.width, &d.height), parse_fps(&d.fps)) {
                (Ok((width, height)), Ok(fps)) => {
                    self.start.store.add_template(crate::user_store::UserTemplate {
                        name: name.clone(),
                        width,
                        height,
                        fps,
                    });
                    self.note(crate::tf!(k::settings::TEMPLATE_SAVED, name));
                    d.template_name = None;
                    ctx.memory_mut(|m| m.surrender_focus(egui::Id::new("settings_tpl")));
                }
                (size, fps) => {
                    let e = size.err().or(fps.err()).unwrap_or_default();
                    self.refuse(e.clone());
                    d.error = Some(e);
                }
            }
        }
        if apply && let Some(id) = d.reel {
            let raster =
                if d.inherit_size { Ok(None) } else { parse_size(&d.width, &d.height).map(Some) };
            let fps = if d.inherit_fps { Ok(None) } else { parse_fps(&d.fps).map(Some) };
            match (raster, fps) {
                (Ok(raster), Ok(fps)) => {
                    self.apply(Command::SetSequenceSettings { id, raster, fps, precision: None });
                    open = false;
                }
                (r, f) => {
                    let e = r.err().or(f.err()).unwrap_or_default();
                    self.refuse(e.clone());
                    d.error = Some(e);
                }
            }
        } else if apply {
            match (parse_size(&d.width, &d.height), parse_fps(&d.fps)) {
                (Ok((w, h)), Ok(fps)) => {
                    let mut st = cur.clone();
                    st.width = w;
                    st.height = h;
                    st.fps = fps;
                    st.conform = d.conform;
                    st.pitch_engine = d.pitch;
                    st.default_shape = d.shape;
                    st.settings_explicit = true;
                    // one Apply is one undo step
                    let mut cmds: Vec<Command> = Vec::new();
                    if d.loudness != self.model.doc().loudness {
                        cmds.push(Command::SetLoudness { target: d.loudness });
                    }
                    if st != cur {
                        // the share of the preview is kept, not the pixels (item 20 round 7)
                        let pq = self.player.preview_quality();
                        let frac = pq.width as f32 / cur.width.max(1) as f32;
                        cmds.push(Command::SetSettings { settings: st });
                        self.apply_batch(cmds);
                        self.player
                            .set_preview_quality(crate::app::preview_quality_for(w, h, frac));
                    } else if !cur.settings_explicit {
                        let mut st = cur.clone();
                        st.settings_explicit = true;
                        cmds.push(Command::SetSettings { settings: st });
                        self.apply_batch(cmds);
                    } else if !cmds.is_empty() {
                        self.apply_batch(cmds);
                    }
                    open = false;
                }
                (size, fps) => {
                    let e = size.err().or(fps.err()).unwrap_or_default();
                    self.refuse(e.clone());
                    d.error = Some(e);
                }
            }
        }
        if cancel {
            open = false;
        }
        if open {
            self.settings_win = Some(d);
        } else {
            // everything that takes focus must GIVE IT BACK (rule 14)
            for id in ["settings_w", "settings_h", "settings_fps", "settings_tpl"] {
                ctx.memory_mut(|m| m.surrender_focus(egui::Id::new(id)));
            }
        }
    }
}
