//! The program stage under the meters and the Loudness panel (loudness-norms): the project's loudness
//! target is in Project settings; here the person matches the mix to it (the owner's K5 took "Match loudness…" away).

use crate::analysis::{AnalysisKind, AnalysisOut};
use crate::app::KtApp;
use crate::i18n::{k, tr};
use eframe::egui;
use kt_model::{ClipId, ClipKind, Command, ProgramStage, Project};
use std::path::Path;

const AMBER: egui::Color32 = egui::Color32::from_rgb(255, 190, 120);
const LIT: egui::Color32 = egui::Color32::from_rgb(255, 120, 60);
/// The loudness readout under the meters: two lines, LUFS over dBTP (one line was cut in the column's width).
pub(crate) const PROGRAM_H: f32 = 32.0;
/// The monitor's row under it.
pub(crate) const MONITOR_H: f32 = 24.0;
const GREEN: egui::Color32 = egui::Color32::from_rgb(120, 220, 140);
const RED: egui::Color32 = egui::Color32::from_rgb(255, 105, 97);
/// The stage's light stays lit this long after the limiter acted.
const LIGHT_MS: u128 = 400;

/// What the Loudness panel asked this frame.
enum PanelAct {
    None,
    Reset,
    Settings,
    Scope(u8),
    Measure,
    MatchProgram,
    UsePlay,
    Close,
    /// The switch turned on (`true`) or off (D12): on is one explicit action — the switch's own
    /// step, and the job starts on the analysis lane, its landing joining that step.
    LevelSwitch(bool),
    /// "Level again" (D12): the job runs, the landing is a step of its own (none when the lists
    /// land equal). `force` — the targets a person asked for, measured whatever their state.
    LevelAgain(std::sync::Arc<[kt_model::ClipId]>),
    /// The aim of a track changed (D14): the choice lands as the track's level entry.
    Aim(kt_model::TrackId, f64, bool),
}

/// A scope's reading: (scope, range, integrated, true peak).
pub type Reading = (u8, (kt_time::Tick, kt_time::Tick), Option<f64>, f64);

/// The Loudness panel's state (program-loudness-levels D6).
#[derive(Default)]
pub struct LoudPanel {
    /// The scope of a measurement: 0 — the project, 1 — the region, 2 — the selection (D2).
    pub scope: u8,
    /// The last scope reading.
    pub reading: Option<Reading>,
    /// The Play press seen and what was heard when it began (D4: an edit during the play changes it).
    pub play_sound: Option<(u64, u64)>,
    /// The leveling job (program-loudness-levels D12): started by the switch or by "Level again",
    /// run on the analysis lane; its result arrives here and lands joining the switch's step.
    pub leveling: Option<LevelingJob>,
    /// The panel's count and the revision it was laid out at (D12): no measuring runs, the check is
    /// each event's own fingerprint — laid out once per model revision, nothing at rest.
    pub count: Option<(u64, u64)>,
    /// The leveled events' chips (D14), laid out once per model revision: the aim, the computed part,
    /// the person's correction, and whether the sound or the aim moved since.
    pub chips: std::collections::HashMap<kt_model::ClipId, Chip>,
    pub chips_rev: Option<u64>,
}

/// The leveling job in flight: the result comes through the sink, the landing joins the switch's
/// undo step while the revision is still the switch's (`amend_batch`), otherwise lands as a step of
/// its own.
pub struct LevelingJob {
    sink: std::sync::Arc<std::sync::Mutex<Option<Result<kt_engine::program::Leveled, String>>>>,
    pub join_rev: Option<u64>,
}

/// A leveled event's chip (D14): what the program aimed at, what it computed, what the person
/// corrected, and whether the sound or the aim moved since the level was laid.
#[derive(Clone, Copy)]
pub struct Chip {
    pub aim_lufs: f64,
    pub computed: f64,
    pub person: f32,
    pub stale: bool,
}

/// m:ss of a frame position.
fn time(frames: i64) -> String {
    let s = frames.max(0) / kt_time::AUDIO_SAMPLE_RATE as i64;
    format!("{}:{:02}", s / 60, s % 60)
}

/// The sources the sound of `p` needs: no picture is opened. The names of those that did not open.
pub(crate) fn open_heard(p: &Project, base: Option<&Path>) -> (crate::render_dialog::Sources, Vec<String>) {
    let mut want = std::collections::HashSet::new();
    let mut reels = vec![None];
    let mut seen = std::collections::HashSet::new();
    while let Some(r) = reels.pop() {
        for c in p.resolve_reel(r, &[]).clips.iter().filter(|c| c.kind == ClipKind::Audio) {
            want.insert(c.media);
            if p.sequence(c.media).is_some() && seen.insert(c.media) {
                reels.push(Some(c.media));
            }
        }
    }
    let mut q = Project::new(p.settings.clone());
    q.media = p.media.iter().filter(|m| want.contains(&m.id)).cloned().collect();
    crate::render_dialog::open_all(&q, base, None, crate::util::Purpose::Facts)
}

/// How the stage stands against what was measured.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum Stand {
    /// No measurement yet.
    Unmeasured,
    Measured,
    /// The sound, the target or the gain is not what was measured.
    Changed,
}

pub(crate) fn stand(g: &ProgramStage, sound: Option<u64>) -> Stand {
    let Some(m) = &g.measured else { return Stand::Unmeasured };
    // the builder has not landed yet: not known is not changed
    let heard = sound.is_none_or(|s| s == m.sound);
    // the computed part has no hand door (D13: the trim rides on top and does not stale it):
    // heard is the whole question
    if heard { Stand::Measured } else { Stand::Changed }
}

/// How far the limiter holds the program under its target; `None` — it reaches it.
pub(crate) fn held_back(g: &ProgramStage) -> Option<f64> {
    g.measured.map(|m| m.target - m.reached).filter(|d| *d > 0.3)
}

impl KtApp {
    /// What is heard now, as the builder counted it (`None` — not yet, no stage, or the Viewer holds a
    /// cut chain: the player then plays less than the document).
    fn heard_now(&self) -> Option<u64> {
        if self.viewer.is_some() {
            return None;
        }
        self.player.built().sound
    }

    /// The row under the meters: the stage's gain, its light, a mark when it was measured on another
    /// sound. The document's: inside a composition there is none.
    pub(crate) fn draw_program_row(&mut self, ui: &mut egui::Ui) {
        // the leveling job's landing is polled here: the meters row is drawn every frame, and the
        // levels must land even when the Loudness panel is closed (D12). The chips are laid out
        // here too, once per revision — the timeline reads them.
        self.poll_leveling();
        self.refresh_chips();
        if self.model.editing().is_some() {
            return;
        }
        let (stage, target) = (self.model.doc().program, self.model.doc().loudness);
        let cut = self.player.shared.program_cut.swap(0, std::sync::atomic::Ordering::Relaxed);
        if cut > 5 {
            self.program_lit = Some(std::time::Instant::now());
        }
        let lit = self.program_lit.is_some_and(|t| t.elapsed().as_millis() < LIGHT_MS);
        if lit {
            // the light goes out after a pause too, once
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(LIGHT_MS as u64));
        }
        let changed = stage.is_some_and(|g| stand(&g, self.heard_now()) == Stand::Changed);
        // it says what it is before it is pressed (the owner's H29: "the Program button … it is unclear what it does until you
        // press it"): what the program output measures since the play started (program-loudness-levels D1), coloured
        // against the target; before any play LUFS, the industry's word, with the stage's gain once it is on
        let live = self.player.live.read();
        let reading = live.post.integrated.filter(|_| live.post.frames > 0);
        let (text, colour) = match reading {
            Some(lufs) => {
                let tp = if live.post.dbtp.is_finite() { format!("{:.1}", live.post.dbtp) } else { "−∞".into() };
                let off = (lufs - target.target_lufs).abs();
                let colour = if live.post.dbtp > target.ceiling_dbtp {
                    RED
                } else if off <= 1.0 {
                    GREEN
                } else {
                    AMBER
                };
                let mark = if changed { "\u{2022} " } else { "" };
                let lines = format!("{}\n{}", crate::tf!(k::loudness::READOUT, format!("{lufs:.1}")), crate::tf!(k::loudness::READOUT_TP, tp));
                (format!("{mark}{lines}"), colour)
            }
            None => (
                match &stage {
                    None => tr(k::loudness::ROW_OFF).to_string(),
                    // two lines (the column is 64 points at its narrowest): the quantity, then the stage's gain in its unit
                    Some(g) => format!(
                        "{}\n{}",
                        tr(k::loudness::ROW_UNIT),
                        crate::tf!(k::loudness::ROW_ON, format!("{:+.1}", g.trim_db + g.measured.map(|m| m.gain_db).unwrap_or(0.0)))
                    ),
                },
                if changed {
                    AMBER
                } else {
                    egui::Color32::from_gray(if stage.is_some() { 210 } else { 130 })
                },
            ),
        };
        let text = egui::RichText::new(text).small().color(if lit { LIT } else { colour });
        let r = ui.add_sized(ui.available_size(), egui::Button::new(text));
        crate::widgets::field_probe::note("program.row", r.rect);
        if reading.is_some() {
            crate::widgets::field_probe::note("program.readout", r.rect);
        }
        if changed {
            crate::widgets::field_probe::note("program.changed", r.rect);
        }
        let hint = if changed { tr(k::loudness::CHANGED) } else { tr(k::loudness::ROW_HINT) };
        let r = self.hint(r, hint);
        if r.clicked() {
            self.program_win = !self.program_win;
        }
    }

    /// The Loudness panel (program-loudness-levels D6): the live meter, the target, the scope, the program stage, the
    /// tracks and the selection, top to bottom in signal order. A tool window of the registry (`kt_program`), detachable.
    pub(crate) fn draw_program_window(&mut self, ctx: &egui::Context) {
        if !self.program_win || self.model.editing().is_some() {
            self.program_win = false;
            return;
        }
        let (stage, target) = (self.model.doc().program, self.model.doc().loudness);
        let mut on = stage.is_some();
        let mut g = stage.unwrap_or_default();
        let mut act = PanelAct::None;
        let mut edit = false;
        let stand = stand(&g, self.heard_now());
        let busy_kinds = [AnalysisKind::Program, AnalysisKind::Reading];
        let busy = busy_kinds.iter().any(|k| self.analysis.current() == Some(*k) || self.analysis.waits(*k));
        let held = self.analysis_held();
        let live = self.player.live.read();
        let play = self.play_offer();
        let scope = self.loud.scope;
        let tracks: Vec<(kt_model::TrackId, String, f64, f64, bool)> = {
            let doc = self.model.doc();
            (0..doc.tracks.len() as u32)
                .filter_map(|l| {
                    doc.track_at(kt_model::LaneKind::Audio, l).map(|t| {
                        let e = doc.levels.iter().find(|x| matches!(x.target, kt_model::LevelTarget::Track(tid) if tid == t.id));
                        (t.id, t.label(l), t.gain_db, e.map(|x| x.aim_lu).unwrap_or(0.0), e.is_some_and(|x| x.off))
                    })
                })
                .collect()
        };
        let selected: Vec<ClipId> = {
            let doc = self.model.doc();
            self.selected.iter().copied().filter(|id| doc.clips.iter().any(|c| c.id == *id && c.kind == ClipKind::Audio)).collect()
        };
        let reading = self.loud.reading;
        let stamp = self.heard_now().unwrap_or(0)
            ^ busy as u64
            ^ ((self.analysis.progress() * 1000.0) as u64).rotate_left(20)
            ^ (held.is_some() as u64).rotate_left(40)
            ^ live.seq.rotate_left(8)
            ^ self.model_rev.rotate_left(30)
            ^ (scope as u64).rotate_left(50)
            ^ (selected.len() as u64).rotate_left(56);
        let win = crate::window_shell::Shell::new(
            egui::Id::new("kt_program"),
            tr(k::loudness::PROGRAM_TITLE),
            crate::window_shell::Kind::Tool,
        )
        .detachable("kt_program")
        .stamp(stamp)
        .size([480.0, 480.0], [320.0, 260.0])
        // its first place is beside the meters column it opens from, over the preview's right side: the timeline below
        // and the analysis window's corner stay free. With no place egui put it at the screen's top-left, over the menu
        // bar and the bin (spec-features' B1, checklist 15, 30)
        .anchor(egui::Align2::RIGHT_TOP, [-(self.meters_w + 12.0), 40.0])
        .probe("program.win")
        .show(ctx, |ui| {
            crate::widgets::window_body(ui, |ui| {
                // 0. the switch and "Level again" with the count (D12): what the program levels and
                // what waits, at the top of the panel
                let auto = self.model.doc().auto_level;
                let mut auto_on = auto;
                let r = ui.checkbox(&mut auto_on, tr(k::loudness::AUTO_LEVEL));
                crate::widgets::field_probe::note("loud.auto_level", r.rect);
                if r.changed() {
                    act = PanelAct::LevelSwitch(auto_on);
                }
                ui.horizontal(|ui| {
                    let count = match self.loud.count {
                        Some((n, rev)) if rev == self.model_rev => n,
                        _ => {
                            let n = kt_engine::program::level_todo(self.model.doc());
                            self.loud.count = Some((n, self.model_rev));
                            n
                        }
                    };
                    let r = if count == 0 {
                        ui.weak(tr(k::loudness::COUNT_DONE))
                    } else {
                        ui.colored_label(AMBER, crate::tf!(k::loudness::COUNT_SOME, count))
                    };
                    crate::widgets::field_probe::note("loud.count", r.rect);
                    let mut resp = ui.add_enabled(auto, egui::Button::new(tr(k::loudness::LEVEL_AGAIN)));
                    if !auto {
                        // greyed controls give their hint through the door under the pointer too
                        resp = crate::app::hint_into(&mut self.hover_hint, resp, tr(k::loudness::LEVEL_AGAIN_OFF));
                        crate::widgets::field_probe::note("loud.level_again.off", resp.rect);
                    }
                    crate::widgets::field_probe::note("loud.level_again", resp.rect);
                    if resp.clicked() {
                        act = PanelAct::LevelAgain(std::sync::Arc::from([]));
                    }
                });
                if self.loud.leveling.is_some() {
                    // the job's progress beside the switch that started it (D12): the same bar the
                    // analysis window shows, in the place where the person acted
                    let r = crate::app::analysis_bar(ui, self.analysis.progress(), held);
                    crate::widgets::field_probe::note("loud.leveling.bar", r.rect);
                }
                ui.separator();
                // 1. the live meter of the program output (D1)
                ui.label(egui::RichText::new(tr(k::loudness::LIVE)).strong());
                let db = |v: Option<f64>| v.map(|v| format!("{v:.1}")).unwrap_or_else(|| "—".into());
                let r = ui.label(crate::tf!(
                    k::loudness::LIVE_LINE,
                    db(live.post.momentary),
                    db(live.post.short_term),
                    db(live.post.integrated),
                    format!("{:.1}", live.post.lra),
                    if live.post.dbtp.is_finite() { format!("{:.1}", live.post.dbtp) } else { "—".into() }
                ));
                crate::widgets::field_probe::note("loud.live", r.rect);
                ui.horizontal(|ui| {
                    let span = live.post.frames as f64 / kt_time::AUDIO_SAMPLE_RATE as f64;
                    ui.weak(crate::tf!(k::loudness::LIVE_SPAN, format!("{span:.1}")));
                    let r = ui.button(tr(k::loudness::RESET));
                    crate::widgets::field_probe::note("loud.reset", r.rect);
                    if r.clicked() {
                        act = PanelAct::Reset;
                    }
                });
                if let Some(at) = live.record.starved_at {
                    ui.colored_label(AMBER, crate::tf!(k::loudness::STARVED, time(at)));
                }
                ui.separator();
                // 2. the target, the same value as Project settings (D6)
                ui.horizontal(|ui| {
                    ui.label(crate::tf!(
                        k::loudness::TARGET_IS,
                        format!("{:.1}", target.target_lufs),
                        format!("{:.1}", target.ceiling_dbtp)
                    ));
                    let r = ui.button(tr(k::loudness::TO_SETTINGS));
                    crate::widgets::field_probe::note("program.settings", r.rect);
                    if r.clicked() {
                        act = PanelAct::Settings;
                    }
                });
                // 3. the scope of a measurement (D2)
                ui.horizontal(|ui| {
                    ui.label(tr(k::loudness::SCOPE));
                    for (i, key, probe) in [
                        (0u8, k::loudness::SCOPE_PROJECT, "loud.scope.project"),
                        (1, k::loudness::SCOPE_REGION, "loud.scope.region"),
                        (2, k::loudness::SCOPE_SELECTION, "loud.scope.selection"),
                    ] {
                        let r = ui.radio(scope == i, tr(key));
                        crate::widgets::field_probe::note(probe, r.rect);
                        if r.clicked() {
                            act = PanelAct::Scope(i);
                        }
                    }
                });
                if scope != 0 {
                    ui.horizontal(|ui| {
                        let r = ui.add_enabled(!busy, egui::Button::new(tr(k::loudness::MEASURE_SCOPE)));
                        crate::widgets::field_probe::note("loud.measure", r.rect);
                        if r.clicked() {
                            act = PanelAct::Measure;
                        }
                        if let Some((sc, _, l, tp)) = reading.filter(|r| r.0 == scope) {
                            let _ = sc;
                            let r = ui.label(crate::tf!(k::loudness::READING, db(l), format!("{tp:.1}")));
                            crate::widgets::field_probe::note("loud.reading", r.rect);
                        }
                    });
                }
                ui.separator();
                // 4. the program stage
                ui.label(egui::RichText::new(tr(k::loudness::STAGE)).strong());
                let r = ui.checkbox(&mut on, tr(k::loudness::STAGE_ON));
                crate::widgets::field_probe::note("program.on", r.rect);
                if on {
                    ui.horizontal(|ui| {
                        let row = crate::widgets::NumRow {
                            label: tr(k::loudness::GAIN),
                            probe: "program.gain",
                            unit: kt_model::ParamUnit::Db,
                            min: *kt_model::PROGRAM_GAIN_DB.start(),
                            max: *kt_model::PROGRAM_GAIN_DB.end(),
                            step: 0.1,
                            slider: None,
                        };
                        edit = crate::widgets::plain_row(ui, &row, &mut g.trim_db).changed();
                    });
                    if g.measured.is_some() {
                        // the two parts of the stage's gain: what the program computed, what is his (D14)
                        let r = ui.label(crate::tf!(
                            k::loudness::COMPUTED_YOURS,
                            format!("{:+.1}", g.measured.as_ref().map(|m| m.gain_db).unwrap_or(0.0)),
                            format!("{:+.1}", g.trim_db)
                        ));
                        crate::widgets::field_probe::note("program.computed", r.rect);
                    }
                    if let Some(m) = &g.measured {
                        ui.label(crate::tf!(
                            k::loudness::MEASURED,
                            format!("{:.1}", m.lufs),
                            format!("{:.1}", m.dbtp),
                            format!("{:.1}", m.reached)
                        ));
                    }
                    match stand {
                        Stand::Changed => {
                            let r = ui.colored_label(AMBER, tr(k::loudness::CHANGED));
                            crate::widgets::field_probe::note("program.win_changed", r.rect);
                        }
                        Stand::Measured => {
                            if let Some(d) = held_back(&g) {
                                ui.colored_label(AMBER, crate::tf!(k::loudness::HELD_BACK, format!("{d:.1}")));
                            }
                        }
                        Stand::Unmeasured => {}
                    }
                }
                ui.horizontal(|ui| {
                    let r = ui.add_enabled(!busy, egui::Button::new(tr(k::loudness::MATCH_PROGRAM)));
                    crate::widgets::field_probe::note("program.match", r.rect);
                    if r.clicked() {
                        act = PanelAct::MatchProgram;
                    }
                    // a clean play of the scope stands in for the pass (D4)
                    let r = ui.add_enabled(play.is_ok() && !busy, egui::Button::new(tr(k::loudness::USE_PLAY)));
                    crate::widgets::field_probe::note("loud.use_play", r.rect);
                    if r.clicked() {
                        act = PanelAct::UsePlay;
                    }
                });
                // why this play cannot stand in is a refusal, said in the error style, not a faded hint (checklist 16)
                if let Err(why) = &play {
                    let r = ui.colored_label(RED, why.as_str());
                    crate::widgets::field_probe::note("loud.play_why", r.rect);
                }
                // measuring: its progress here, beside what it measures, and what holds it (UI checklist item 35)
                if busy {
                    let r = crate::app::analysis_bar(ui, self.analysis.progress(), held);
                    crate::widgets::field_probe::note("program.progress", r.rect);
                    if let Some(line) = self.play_measures_line() {
                        let r = ui.label(egui::RichText::new(line).small());
                        crate::widgets::field_probe::note("program.play_measures", r.rect);
                    }
                }
                ui.separator();
                // 5. the tracks: the aim, the stage's computed part, the fader as his (D14)
                ui.label(egui::RichText::new(tr(k::loudness::TRACKS)).strong());
                for (row, (tid, name, gain, aim, off)) in tracks.iter().enumerate() {
                    let entry = self.model.doc().levels.iter().find(|l| matches!(l.target, kt_model::LevelTarget::Track(t) if t == *tid));
                    let stale = entry
                        .and_then(|l| l.computed.as_ref())
                        .is_some_and(|cp| cp.sound != kt_engine::program::track_sound(self.model.doc(), *tid));
                    ui.horizontal(|ui| {
                        ui.label(crate::widgets::elided_name(ui, name, ui.visuals().text_color(), false));
                        // the stage's computed part when there is one; amber with a dot when stale (D14)
                        if let Some(cp) = entry.and_then(|l| l.computed.as_ref()).filter(|_| !off) {
                            let text = format!("{}{}", if stale { "\u{2022} " } else { "" }, crate::tf!(k::loudness::STAGE_PART, format!("{:+.1}", cp.db)));
                            let r = ui.colored_label(if stale { AMBER } else { ui.visuals().text_color() }, text);
                            crate::widgets::field_probe::note(format!("loud.track.{}.stage", tid.0).leak(), r.rect);
                        }
                        // the fader is his, as the panel says (D14)
                        ui.weak(format!("{} {gain:+.1} dB", tr(k::loudness::YOURS)));
                    });
                    // the aim: Dialogue, Music, Effects, a number, or Off (D11) — his setting, not a correction
                    ui.horizontal(|ui| {
                        ui.label(tr(k::loudness::AIM));
                        let preset = if *off { 3 } else if (aim + 8.0).abs() < 1e-9 { 1 } else if (aim + 4.0).abs() < 1e-9 { 2 } else if aim.abs() < 1e-9 { 0 } else { 4 };
                        // the salt carries no dots: the coverage guard reads dotted literals as
                        // the program's places, and a salt is an egui Id, not a place
                        let salt = format!("loud_aim_{}", tid.0);
                        let cr = egui::ComboBox::from_id_salt(if row == 0 { "loud.aim.combo" } else { salt.as_str() })
                            .selected_text(match preset {
                                0 => tr(k::loudness::AIM_DIALOGUE).to_string(),
                                1 => tr(k::loudness::AIM_MUSIC).to_string(),
                                2 => tr(k::loudness::AIM_EFFECTS).to_string(),
                                3 => tr(k::loudness::AIM_OFF).to_string(),
                                _ => crate::tf!(k::loudness::AIM_NUMBER, format!("{:.1}", *aim)),
                            })
                            .show_ui(ui, |ui| {
                                for (i, key, want) in [
                                    (0u8, k::loudness::AIM_DIALOGUE, 0.0),
                                    (1, k::loudness::AIM_MUSIC, -8.0),
                                    (2, k::loudness::AIM_EFFECTS, -4.0),
                                    (3, k::loudness::AIM_OFF, 0.0),
                                ] {
                                    let r = ui.selectable_label(preset == i, tr(key));
                                    // the FIRST audio row's aim items are probed: the live scenario
                                    // and t4508 set the first row's aim by them
                                    if row == 0 {
                                        let probe = match i {
                                            1 => Some("loud.aim.music"),
                                            0 => Some("loud.aim.dialogue"),
                                            2 => Some("loud.aim.effects"),
                                            3 => Some("loud.aim.off"),
                                            _ => None,
                                        };
                                        if let Some(pr) = probe {
                                            crate::widgets::field_probe::note(pr, r.rect);
                                        }
                                    }
                                    if r.clicked() {
                                        act = PanelAct::Aim(*tid, want, i == 3);
                                    }
                                }
                            });
                        // the combo's own place: the items' probes stand only while the popup is
                        // open, and the popup opens by a click on the combo — a salt is an egui
                        // Id, not a probe (the walk of found-defects 1489: the scenario's click
                        // on the combo never landed, and the four items' probes never stood).
                        // The FIRST AUDIO ROW is the probed one — the row of the items' own
                        // notes below, not a hard track id: a live project's audio track need
                        // not carry id 1 (the walk's track was id 2)
                        if row == 0 {
                            crate::widgets::field_probe::note("loud.aim.combo", cr.response.rect);
                        }
                        let r = ui.label(if *off {
                            tr(k::loudness::AIM_OFF).to_string()
                        } else {
                            // the row's own label names the aim; the value is the number alone (D14)
                            crate::tf!(k::loudness::AIM_NUMBER, format!("{aim:+.1}"))
                        });
                        crate::widgets::field_probe::note(format!("loud.track.{}.aim", tid.0).leak(), r.rect);
                    });
                }
                ui.label(egui::RichText::new(tr(k::loudness::PROGRAM_NOTE)).weak().small());
            });
            crate::widgets::window_actions(ui, |ui| {
                if ui.button(tr(k::track::CLOSE)).clicked() {
                    act = PanelAct::Close;
                }
            });
        });
        if on != stage.is_some() {
            self.apply(Command::SetProgram { stage: on.then_some(g) });
        } else if edit {
            self.apply_coalesced(Command::SetProgram { stage: Some(g) }, self.gesture_counter);
        }
        match act {
            PanelAct::None => {}
            PanelAct::Reset => self.player.reset_live(),
            PanelAct::Settings => self.open_project_settings(),
            PanelAct::Scope(i) => self.loud.scope = i,
            PanelAct::Measure => self.measure_scope(),
            PanelAct::MatchProgram => self.match_program(),
            PanelAct::UsePlay => self.use_play(),
            PanelAct::Close => self.program_win = false,
            PanelAct::LevelSwitch(on) => self.switch_auto_level(on),
            PanelAct::LevelAgain(force) => self.start_leveling(None, &force),
            PanelAct::Aim(id, aim, off) => self.set_track_aim(id, aim, off),
        }
        if win.closed() {
            self.program_win = false;
        }
    }

    /// The document's lists as they stand: the switch's own step keeps what is there (D12).
    pub(crate) fn doc_level_lists(&self) -> (Vec<kt_model::Level>, Vec<(kt_model::MediaId, Vec<kt_model::Level>)>) {
        let doc = self.model.doc();
        (
            doc.levels.clone(),
            doc.sequences.iter().map(|s| (s.id, s.levels.clone())).collect(),
        )
    }

    /// The switch "Auto-level loudness" (D12): on is one explicit action — the switch's own step
    /// keeps the lists, and the job starts on the analysis lane; its landing joins that step while
    /// the revision is still the switch's. Off: the computed parts stop being heard and stay stored.
    pub(crate) fn switch_auto_level(&mut self, on: bool) {
        let (levels, reels) = self.doc_level_lists();
        self.apply(Command::SetLevels { auto_level: on, levels, reels });
        if on {
            self.start_leveling(Some(self.model_rev), &[]);
        }
    }

    /// The aim of a track (D14): his setting, not a correction — one step with the lists as they stand.
    pub(crate) fn set_track_aim(&mut self, id: kt_model::TrackId, aim: f64, off: bool) {
        let (mut levels, reels) = self.doc_level_lists();
        match levels.iter_mut().find(|l| matches!(l.target, kt_model::LevelTarget::Track(t) if t == id)) {
            Some(l) => {
                l.aim_lu = aim;
                l.off = off;
            }
            None => levels.push(kt_model::Level {
                target: kt_model::LevelTarget::Track(id),
                off,
                aim_lu: aim,
                computed: None,
            }),
        }
        self.apply(Command::SetLevels { auto_level: self.model.doc().auto_level, levels, reels });
    }

    /// The leveling job (D12): the whole document is measured on the analysis lane — the play's
    /// pressure and a render hold it, a play that keeps up does not (D5) — and the lists land when
    /// it answers. `force` names the targets a person asked for: they are measured whatever their
    /// state. The result arrives through the sink and is landed by the meters row's poll.
    pub(crate) fn start_leveling(&mut self, join_rev: Option<u64>, force: &[kt_model::ClipId]) {
        if self.loud.leveling.is_some() {
            return; // one at a time: the panel's own gate
        }
        let p = self.model.doc_arc();
        let base = self.project_path.as_ref().and_then(|b| b.parent().map(|x| x.to_path_buf()));
        let force: std::collections::HashSet<kt_model::ClipId> = force.iter().copied().collect();
        let sink: std::sync::Arc<std::sync::Mutex<Option<Result<kt_engine::program::Leveled, String>>>> = std::sync::Arc::default();
        let sink2 = sink.clone();
        self.analysis.request_with(AnalysisKind::Reading, self.model_rev, true, move |ctl, send| {
            let mut missing = Vec::new();
            let mut open = |q: &Project| {
                let (s, m) = open_heard(q, base.as_deref());
                missing = m;
                s
            };
            let cancel = ctl.cancel_flag().clone();
            let r = kt_engine::program::level(&p, &force, &mut open, &cancel, &mut |done, all| {
                let _ = ctl.should_stop();
                send.send(done as f32 / all.max(1) as f32);
            });
            if ctl.should_stop() {
                return Err("cancelled".into());
            }
            if !missing.is_empty() {
                return Err(missing.join(", "));
            }
            *sink2.lock().unwrap() = Some(r.map_err(|e| e.to_string()));
            // the machinery's own carrier: a project-scope reading lands nothing (the panel's
            // reading shows only for a scope other than the project)
            Ok(AnalysisOut::Reading { scope: 0, range: (kt_time::Tick::ZERO, kt_time::Tick::ZERO), lufs: None, dbtp: 0.0 })
        });
        self.loud.leveling = Some(LevelingJob { sink, join_rev });
    }

    /// The leveling job's landing (D12): the lists and the stage in one batch — joined to the
    /// switch's step while the revision is still the switch's (`amend_batch`), otherwise a step of
    /// its own; an equal batch lands nothing. Polled from the meters row, which is drawn every frame.
    pub(crate) fn poll_leveling(&mut self) {
        let Some(job) = &self.loud.leveling else { return };
        let done = job.sink.lock().unwrap().take();
        let join_rev = job.join_rev;
        if job.sink.lock().unwrap().is_none() && done.is_none() {
            return;
        }
        self.loud.leveling = None;
        match done {
            None => {}
            Some(Ok(leveled)) => {
                let mut cmds = vec![Command::SetLevels {
                    auto_level: true,
                    levels: leveled.levels,
                    reels: leveled.reels,
                }];
                if let Some(st) = leveled.program {
                    cmds.push(Command::SetProgram { stage: Some(st) });
                }
                match join_rev {
                    Some(rev) => {
                        let _ = self.model.amend_batch(cmds, rev);
                    }
                    None => {
                        let _ = self.model.apply_batch(cmds);
                    }
                }
                self.model_rev = self.model.revision();
            }
            Some(Err(e)) if e != "cancelled" => {
                self.warn(crate::tf!(k::msg::ANALYSIS_FAILED, e));
            }
            Some(Err(_)) => {}
        }
    }

    /// The person's part of a dragged heard gain on a leveled event (D14): the drag moves the
    /// HEARD level, the computed part stays, his part takes the difference within its range.
    pub(crate) fn person_of_heard(&self, id: kt_model::ClipId, heard: f32) -> f32 {
        match self.loud.chips.get(&id) {
            Some(chip) => {
                (heard - chip.computed as f32)
                    .clamp(kt_model::EVENT_GAIN_FLOOR_DB, crate::timeline::RAIL_DB_SPAN / 2.0)
            }
            None => heard,
        }
    }

    /// The leveled events' chips (D14), laid out once per model revision: no fingerprint per frame.
    pub(crate) fn refresh_chips(&mut self) {
        if self.loud.chips_rev == Some(self.model_rev) {
            return;
        }
        self.loud.chips_rev = Some(self.model_rev);
        self.loud.chips.clear();
        let p = self.model.project();
        if !p.auto_level {
            return; // nothing computed is heard: no chips (D12)
        }
        // the bare tracks built once: the per-event fingerprint costs the event and the morphers
        // over it, never a whole-project clone (5.4's review, must-fix 3)
        let bare = kt_engine::program::bare_tracks(p);
        for c in p.clips.iter().filter(|c| c.kind == kt_model::ClipKind::Audio) {
            let Some(l) = p.levels.iter().find(|l| matches!(l.target, kt_model::LevelTarget::Clip(id) if id == c.id)) else {
                continue;
            };
            let Some(cp) = l.computed.as_ref().filter(|_| !l.off) else { continue };
            let aim = p.loudness.target_lufs
                + p.track_at(kt_model::LaneKind::Audio, c.lane)
                    .and_then(|t| p.levels.iter().find(|x| matches!(x.target, kt_model::LevelTarget::Track(tid) if tid == t.id)))
                    .map(|x| x.aim_lu)
                    .unwrap_or(0.0);
            let stale = cp.sound != kt_engine::program::clip_sound_in(p, c.id, &bare) || cp.aim_lufs != aim;
            self.loud.chips.insert(c.id, Chip { aim_lufs: cp.aim_lufs, computed: cp.db, person: c.gain_db, stale });
        }
    }

    /// "Match the program": the whole edit is measured in the background; the gain lands when it answers.
    pub(crate) fn match_program(&mut self) {
        let p = self.model.doc_arc();
        let base = self.project_path.as_deref().and_then(|p| p.parent().map(|b| b.to_path_buf()));
        self.analysis.request_with(AnalysisKind::Program, self.model_rev, true, move |ctl, send| {
            let mut missing = Vec::new();
            let mut open = |q: &Project| {
                let (s, m) = open_heard(q, base.as_deref());
                missing = m;
                s
            };
            let cancel = ctl.cancel_flag().clone();
            let r = kt_engine::program::match_program(&p, &mut open, &cancel, &mut |done, all| {
                // the play's pressure or a render holds the job here, chunk by chunk (background-during-play D3)
                let _ = ctl.should_stop();
                send.send(done as f32 / all.max(1) as f32);
            });
            if ctl.should_stop() {
                return Err("cancelled".into());
            }
            if !missing.is_empty() {
                return Err(missing.join(", "));
            }
            r.map(AnalysisOut::Program).map_err(|e| e.to_string())
        });
    }

    /// The program was measured: the stage lands if the sound is still the one measured.
    pub(crate) fn on_program_matched(&mut self, found: Option<ProgramStage>) {
        let Some(g) = found else {
            self.warn(tr(k::loudness::SILENT_PROGRAM));
            return;
        };
        let doc = self.model.doc_arc();
        let target = doc.loudness;
        let m = g.measured.expect("a match is measured");
        if m.sound != kt_engine::program::sound(&doc) || m.target != target.target_lufs || m.ceiling != target.ceiling_dbtp {
            self.warn(tr(k::loudness::SOUND_CHANGED));
            return;
        }
        if self.model.editing().is_some() {
            // the stage is the document's: a command given inside a composition would land there too
            self.warn(tr(k::loudness::SOUND_CHANGED));
            return;
        }
        self.apply(Command::SetProgram { stage: Some(g) });
        self.note(crate::tf!(
            k::loudness::PROGRAM_DONE,
            format!("{:+.1}", m.gain_db),
            format!("{:.1}", m.lufs),
            format!("{:.1}", m.reached)
        ));
    }

}

impl KtApp {
    /// The scope's range in ticks: the project, the region, the selection's span.
    fn scope_range(&self, scope: u8) -> Option<(kt_time::Tick, kt_time::Tick)> {
        let doc = self.model.doc();
        match scope {
            0 => Some((kt_time::Tick::ZERO, kt_engine::export::project_range(doc))),
            1 => self.model.project().region.map(|r| (r.start, r.end)),
            _ => {
                let sel: Vec<_> = doc.clips.iter().filter(|c| self.selected.contains(&c.id)).collect();
                let s = sel.iter().map(|c| c.start).min()?;
                let e = sel.iter().map(|c| c.start + c.duration).max()?;
                Some((s, e))
            }
        }
    }

    /// Whether the last play may stand in for the scope's analysis, or why not (D4), said in the panel.
    pub(crate) fn play_offer(&mut self) -> Result<(f64, f64), String> {
        let plays = self.player.shared.plays.load(std::sync::atomic::Ordering::Acquire);
        if self.loud.play_sound.is_none_or(|(n, _)| n != plays) && self.player.transport.is_playing() {
            self.loud.play_sound = Some((plays, kt_engine::program::sound(self.model.doc())));
        }
        let scope = self.loud.scope;
        if scope == 2 {
            return Err(tr(k::loudness::PLAY_NOT_SELECTION).to_string());
        }
        let Some((s, e)) = self.scope_range(scope) else { return Err(tr(k::loudness::PLAY_NO_REGION).to_string()) };
        let live = self.player.live.read();
        let same = self.loud.play_sound.is_some_and(|(_, was)| was == kt_engine::program::sound(self.model.doc()));
        let range = (s.to_audio_frames(), e.to_audio_frames());
        use kt_engine::program::PlayRefusal as R;
        kt_engine::program::play_measurement(&live.record, &live.pre, range, scope == 1, same).map_err(|why| match why {
            R::Nothing => tr(k::loudness::PLAY_NOTHING).to_string(),
            R::Starved(at) => crate::tf!(k::loudness::PLAY_STARVED, time(at)),
            R::Rate => tr(k::loudness::PLAY_RATE).to_string(),
            R::Sought => tr(k::loudness::PLAY_SOUGHT).to_string(),
            R::Started(at) => crate::tf!(k::loudness::PLAY_STARTED, time(at)),
            R::Short(at) => crate::tf!(k::loudness::PLAY_SHORT, time(at)),
            R::SoundChanged => tr(k::loudness::PLAY_SOUND).to_string(),
            R::Silent => tr(k::loudness::SILENT_PROGRAM).to_string(),
        })
    }

    /// "Use the measurement of this play" (D4): the project's lands as the analysis does — the stage's gain by the
    /// same rule, a second pass as a job only where the limiter would act; a region's is a reading. A queued
    /// analysis of the same scope goes.
    pub(crate) fn use_play(&mut self) {
        let Ok((lufs, dbtp)) = self.play_offer() else { return };
        if self.loud.scope == 1 {
            let range = self.scope_range(1).expect("a region");
            self.loud.reading = Some((1, range, Some(lufs), dbtp));
            self.analysis.cancel_kind(AnalysisKind::Reading);
            return;
        }
        self.analysis.cancel_kind(AnalysisKind::Program);
        match kt_engine::program::stage_from(self.model.doc(), lufs, dbtp) {
            Some(g) => self.on_program_matched(Some(g)),
            None => {
                self.note(tr(k::loudness::PLAY_PASS_TWO));
                self.match_program();
            }
        }
    }

    /// The scope's reading in the background (D2): it moves nothing.
    pub(crate) fn measure_scope(&mut self) {
        let scope = self.loud.scope;
        let Some(range) = self.scope_range(scope) else {
            self.refuse(tr(k::loudness::PLAY_NO_REGION));
            return;
        };
        let p = self.model.doc_arc();
        let base = self.project_path.as_deref().and_then(|p| p.parent().map(|b| b.to_path_buf()));
        self.analysis.request_with(AnalysisKind::Reading, self.model_rev, true, move |ctl, send| {
            let mut missing = Vec::new();
            let mut open = |q: &Project| {
                let (s, m) = open_heard(q, base.as_deref());
                missing = m;
                s
            };
            let cancel = ctl.cancel_flag().clone();
            let r = kt_engine::program::measure_range(&p, range, &mut open, &cancel, &mut |done, all| {
                let _ = ctl.should_stop();
                send.send(done as f32 / all.max(1) as f32);
            });
            if ctl.should_stop() {
                return Err("cancelled".into());
            }
            if !missing.is_empty() {
                return Err(missing.join(", "));
            }
            r.map(|l| AnalysisOut::Reading { scope, range, lufs: l.lufs, dbtp: l.dbtp }).map_err(|e| e.to_string())
        });
    }

    pub(crate) fn on_reading(&mut self, scope: u8, range: (kt_time::Tick, kt_time::Tick), lufs: Option<f64>, dbtp: f64) {
        self.loud.reading = Some((scope, range, lufs, dbtp));
        // a reading that measured nothing says nothing on the status line: the panel's reading is
        // the display, and a silent scope's "—" is not news (the leveling job's carrier reads a
        // project-scope nothing on purpose, 5.4's poll)
        if let Some(l) = lufs {
            self.note(crate::tf!(k::loudness::READING, format!("{l:.1}"), format!("{dbtp:.1}")));
        }
    }

}
