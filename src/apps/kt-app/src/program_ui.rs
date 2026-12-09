//! The program stage under the meters and "Match loudness…" (loudness-norms): the project's loudness
//! target is in Project settings; here the person matches the mix, or the chosen events, to it.

use crate::analysis::{AnalysisKind, AnalysisOut};
use crate::app::KtApp;
use crate::i18n::{k, tr};
use eframe::egui;
use kt_model::{ClipId, ClipKind, Command, LoudnessTarget, ProgramStage, Project};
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
    MatchTrack(kt_model::TrackId),
    MatchEvents(Vec<ClipId>),
    Clear(Vec<kt_model::MarkTarget>),
    Close,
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
    /// The marks with their stale sign (their sound moved since measured), laid out once per model revision: the
    /// timeline's chips and the panel read it, never a fingerprint per frame.
    pub marks: std::collections::HashMap<kt_model::MarkTarget, (f64, bool)>,
    marks_rev: Option<u64>,
}

/// m:ss of a frame position.
fn time(frames: i64) -> String {
    let s = frames.max(0) / kt_time::AUDIO_SAMPLE_RATE as i64;
    format!("{}:{:02}", s / 60, s % 60)
}

/// What "Match loudness…" asks.
pub struct MatchWin {
    pub ids: Vec<ClipId>,
    /// "Match track loudness": the tracks instead of the events (D3).
    pub tracks: Vec<kt_model::TrackId>,
    /// 0 — dialogue (the project's target), 1 — music, 2 — effects, 3 — a number.
    pub pick: usize,
    pub number: f64,
}

/// LU under the project's target for music and for effects.
const MUSIC_UNDER: f64 = 8.0;
const EFFECTS_UNDER: f64 = 4.0;

impl MatchWin {
    pub fn target(&self, t: &LoudnessTarget) -> f64 {
        match self.pick {
            0 => t.target_lufs,
            1 => t.target_lufs - MUSIC_UNDER,
            2 => t.target_lufs - EFFECTS_UNDER,
            _ => self.number,
        }
    }
}

/// The sources the sound of `p` needs: no picture is opened. The names of those that did not open.
fn open_heard(p: &Project, base: Option<&Path>) -> (crate::render_dialog::Sources, Vec<String>) {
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

pub(crate) fn stand(g: &ProgramStage, target: &LoudnessTarget, sound: Option<u64>) -> Stand {
    let Some(m) = &g.measured else { return Stand::Unmeasured };
    // the builder has not landed yet: not known is not changed
    let heard = sound.is_none_or(|s| s == m.sound);
    if heard && m.gain_db == g.gain_db && m.target == target.target_lufs && m.ceiling == target.ceiling_dbtp {
        Stand::Measured
    } else {
        Stand::Changed
    }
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
        if self.model.editing().is_some() {
            return;
        }
        self.refresh_marks();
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
        let changed = stage.is_some_and(|g| stand(&g, &target, self.heard_now()) == Stand::Changed);
        // it says what it is before it is pressed (the owner's H29: "кнопка Program … не понятно что делает пока ты не
        // нажмешь"): what the program output measures since the play started (program-loudness-levels D1), coloured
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
                    Some(g) => format!("{}\n{}", tr(k::loudness::ROW_UNIT), crate::tf!(k::loudness::ROW_ON, format!("{:+.1}", g.gain_db))),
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
        self.refresh_marks();
        let (stage, target) = (self.model.doc().program, self.model.doc().loudness);
        let mut on = stage.is_some();
        let mut g = stage.unwrap_or_default();
        let mut act = PanelAct::None;
        let mut edit = false;
        let stand = stand(&g, &target, self.heard_now());
        let busy_kinds = [AnalysisKind::Program, AnalysisKind::Tracks, AnalysisKind::Reading, AnalysisKind::Clips];
        let busy = busy_kinds.iter().any(|k| self.analysis.current() == Some(*k) || self.analysis.waits(*k));
        let held = self.analysis_held();
        let live = self.player.live.read();
        let play = self.play_offer();
        let scope = self.loud.scope;
        let tracks: Vec<(kt_model::TrackId, String, f64)> = {
            let doc = self.model.doc();
            (0..doc.tracks.len() as u32)
                .filter_map(|l| doc.track_at(kt_model::LaneKind::Audio, l).map(|t| (t.id, t.label(l), t.gain_db)))
                .collect()
        };
        let selected: Vec<ClipId> = {
            let doc = self.model.doc();
            self.selected.iter().copied().filter(|id| doc.clips.iter().any(|c| c.id == *id && c.kind == ClipKind::Audio)).collect()
        };
        let marks = self.loud.marks.clone();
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
                        edit = crate::widgets::plain_row(ui, &row, &mut g.gain_db).changed();
                    });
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
                // 5. the tracks: their gain, their mark, Match (D3)
                ui.label(egui::RichText::new(tr(k::loudness::TRACKS)).strong());
                for (i, (id, name, gain)) in tracks.iter().enumerate() {
                    ui.horizontal(|ui| {
                        ui.label(crate::widgets::elided_name(ui, name, ui.visuals().text_color(), false));
                        ui.weak(format!("{gain:+.1} dB"));
                        let mark = marks.get(&kt_model::MarkTarget::Track(*id)).copied();
                        if let Some((t, stale)) = mark {
                            let text = format!("{}\u{2248}{t:.0}", if stale { "\u{2022} " } else { "" });
                            let r = ui.colored_label(if stale { AMBER } else { GREEN }, text);
                            crate::widgets::field_probe::note(&format!("loud.track.{i}.mark"), r.rect);
                        }
                        let r = ui.add_enabled(!busy, egui::Button::new(tr(k::loudness::MATCH_TRACK)));
                        crate::widgets::field_probe::note(&format!("loud.track.{i}.match"), r.rect);
                        if r.clicked() {
                            act = PanelAct::MatchTrack(*id);
                        }
                        if mark.is_some() {
                            let r = ui.button(tr(k::loudness::CLEAR_MATCH));
                            crate::widgets::field_probe::note(&format!("loud.track.{i}.clear"), r.rect);
                            if r.clicked() {
                                act = PanelAct::Clear(vec![kt_model::MarkTarget::Track(*id)]);
                            }
                        }
                    });
                }
                ui.separator();
                // 6. the selected events
                ui.label(egui::RichText::new(crate::tf!(k::loudness::SELECTION, selected.len())).strong());
                ui.horizontal(|ui| {
                    let r = ui.add_enabled(!selected.is_empty() && !busy, egui::Button::new(tr(k::loudness::MATCH_EVENTS)));
                    crate::widgets::field_probe::note("loud.sel.match", r.rect);
                    if r.clicked() {
                        act = PanelAct::MatchEvents(selected.clone());
                    }
                    let marked: Vec<kt_model::MarkTarget> = selected
                        .iter()
                        .map(|id| kt_model::MarkTarget::Clip(*id))
                        .filter(|t| marks.contains_key(t))
                        .collect();
                    if !marked.is_empty() {
                        let r = ui.button(tr(k::loudness::CLEAR_MATCH));
                        crate::widgets::field_probe::note("loud.sel.clear", r.rect);
                        if r.clicked() {
                            act = PanelAct::Clear(marked);
                        }
                    }
                });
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
            PanelAct::MatchTrack(id) => self.open_match_tracks(vec![id]),
            PanelAct::MatchEvents(ids) => self.open_match(ids),
            PanelAct::Clear(targets) => self.clear_match(&targets),
            PanelAct::Close => self.program_win = false,
        }
        if win.closed() {
            self.program_win = false;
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

    /// "Match loudness…" on events of the reel at hand.
    pub(crate) fn open_match(&mut self, ids: Vec<ClipId>) {
        let ids: Vec<ClipId> = {
            let doc = self.model.project();
            ids.into_iter().filter(|id| doc.clips.iter().any(|c| c.id == *id && c.kind == ClipKind::Audio)).collect()
        };
        if ids.is_empty() {
            self.refuse(tr(k::loudness::NO_EVENTS));
            return;
        }
        let (pick, number) = self.start.store.start.match_pick.unwrap_or((0, -14.0));
        self.match_win = Some(MatchWin { ids, tracks: Vec::new(), pick: (pick as usize).min(3), number });
    }

    /// The audio events of a track, for its menu.
    pub(crate) fn audio_events_of(&self, lane: u32) -> Vec<ClipId> {
        let p = self.model.project();
        p.clips.iter().filter(|c| c.kind == ClipKind::Audio && c.lane == lane).map(|c| c.id).collect()
    }

    pub(crate) fn draw_match_window(&mut self, ctx: &egui::Context) {
        let Some(mut w) = self.match_win.take() else { return };
        let target = self.model.doc().loudness;
        let (mut go, mut cancel) = (false, false);
        let win = crate::window_shell::Shell::new(
            egui::Id::new("kt_match_loudness"),
            tr(k::loudness::MATCH_TITLE),
            crate::window_shell::Kind::Dialog,
        )
        .width(360.0, [300.0, 160.0])
        .show(ctx, |ui| {
            crate::widgets::window_body(ui, |ui| {
                if w.tracks.is_empty() {
                    ui.label(crate::tf!(k::loudness::MATCH_N, w.ids.len()));
                } else {
                    ui.label(crate::tf!(k::loudness::MATCH_TRACKS_N, w.tracks.len()));
                }
                let rows = [
                    (k::loudness::MATCH_DIALOGUE, target.target_lufs, "match.dialogue"),
                    (k::loudness::MATCH_MUSIC, target.target_lufs - MUSIC_UNDER, "match.music"),
                    (k::loudness::MATCH_EFFECTS, target.target_lufs - EFFECTS_UNDER, "match.effects"),
                ];
                for (i, (label, lufs, probe)) in rows.into_iter().enumerate() {
                    let r = ui.radio_value(&mut w.pick, i, crate::tf!(label, format!("{lufs:.1}")));
                    crate::widgets::field_probe::note(probe, r.rect);
                }
                ui.horizontal(|ui| {
                    let r = ui.radio_value(&mut w.pick, 3, tr(k::loudness::MATCH_NUMBER));
                    crate::widgets::field_probe::note("match.number", r.rect);
                    let row = crate::widgets::NumRow {
                        label: "",
                        probe: "match.number_value",
                        unit: kt_model::ParamUnit::None,
                        min: *kt_model::TARGET_LUFS.start(),
                        max: *kt_model::TARGET_LUFS.end(),
                        step: 0.5,
                        slider: None,
                    };
                    if crate::widgets::plain_row(ui, &row, &mut w.number).changed() {
                        w.pick = 3;
                    }
                    ui.label("LUFS");
                });
                ui.label(egui::RichText::new(tr(k::loudness::MATCH_NOTE)).weak().small());
            });
            crate::widgets::window_actions(ui, |ui| {
                ui.horizontal(|ui| {
                    let r = ui.button(tr(k::loudness::MATCH_GO));
                    crate::widgets::field_probe::note("match.go", r.rect);
                    go = r.clicked();
                    cancel = ui.button(tr(k::settings::CANCEL)).clicked();
                });
            });
        });
        if go {
            self.start.store.set_match_pick(w.pick as u8, w.number);
            if w.tracks.is_empty() {
                self.match_events(&w.ids, w.target(&target));
            } else {
                self.match_tracks(&w.tracks, w.target(&target));
            }
        } else if !cancel && !win.closed() {
            self.match_win = Some(w);
        }
    }

    /// The chosen events are measured in the background; their levels move when it answers, in one step.
    pub(crate) fn match_events(&mut self, ids: &[ClipId], target: f64) {
        let p = match self.model.editing() {
            Some(_) => std::sync::Arc::new(self.model.reel_document()),
            None => self.model.doc_arc(),
        };
        let base = self.project_path.as_deref().and_then(|p| p.parent().map(|b| b.to_path_buf()));
        let ids = ids.to_vec();
        let sound = kt_engine::program::sound(&p);
        self.analysis.request_with(AnalysisKind::Clips, self.model_rev, true, move |ctl, send| {
            let mut missing = Vec::new();
            let mut open = |q: &Project| {
                let (s, m) = open_heard(q, base.as_deref());
                missing.extend(m);
                s
            };
            let cancel = ctl.cancel_flag().clone();
            let r = kt_engine::program::match_clips(&p, &ids, target, &mut open, &cancel, &mut |done, all| {
                let _ = ctl.should_stop();
                send.send(done as f32 / all.max(1) as f32);
            });
            if ctl.should_stop() {
                return Err("cancelled".into());
            }
            if !missing.is_empty() {
                missing.dedup();
                return Err(missing.join(", "));
            }
            r.map(|m| AnalysisOut::Clips { matched: m, sound }).map_err(|e| e.to_string())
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
            format!("{:+.1}", g.gain_db),
            format!("{:.1}", m.lufs),
            format!("{:.1}", m.reached)
        ));
    }

    /// The events were measured: their levels move in one undo step.
    pub(crate) fn on_clips_matched(&mut self, m: kt_engine::program::Matched, sound: u64) {
        let now = match self.model.editing() {
            Some(_) => kt_engine::program::sound(&self.model.reel_document()),
            None => kt_engine::program::sound(self.model.doc()),
        };
        if now != sound {
            self.warn(tr(k::loudness::SOUND_CHANGED));
            return;
        }
        let name = |app: &KtApp, id: &ClipId| {
            let p = app.model.project();
            // the event's source from its one home (t426b): a reel instance is named by its reel, a file by its label
            let label = match p.clips.iter().find(|c| c.id == *id).and_then(|c| p.source(c.media)) {
                Some(kt_model::Source::File(m)) => crate::util::media_label(&m.path),
                Some(kt_model::Source::Seq(s)) => s.name.clone(),
                None => String::new(),
            };
            format!("{label} #{}", id.0)
        };
        let list = |app: &KtApp, ids: &[ClipId]| ids.iter().map(|id| name(app, id)).collect::<Vec<_>>().join(", ");
        let (silent, held) = (list(self, &m.silent), list(self, &m.held));
        let n = m.gains.len();
        // the marks: at the root only (the document's list; a reel's events are matched without one)
        let marks = if self.model.editing().is_none() {
            let doc = self.model.doc();
            let mut marks: Vec<kt_model::MatchMark> = doc.matched.iter().copied().filter(|k| !m.gains.iter().any(|(id, _)| k.target == kt_model::MarkTarget::Clip(*id))).collect();
            for (id, _) in &m.gains {
                let Some(c) = doc.clips.iter().find(|c| c.id == *id) else { continue };
                let measured = m.measured.iter().find(|(i, _)| i == id).map(|(_, l)| *l).unwrap_or(m.target);
                marks.push(kt_model::MatchMark {
                    target: kt_model::MarkTarget::Clip(*id),
                    target_lufs: m.target,
                    measured_lufs: measured,
                    gain_before: c.gain_db as f64,
                    sound: 0,
                });
            }
            Some(marks)
        } else {
            None
        };
        let mut cmds: Vec<Command> = m.gains.into_iter().map(|(id, gain_db)| Command::SetGain { id, gain_db }).collect();
        if let Some(mut marks) = marks {
            // the fingerprint of each event's own sound AFTER its new gain: what the stale sign compares with
            let after = self.model.preview(&cmds).ok();
            for k in &mut marks {
                if let (kt_model::MarkTarget::Clip(id), Some(p)) = (k.target, after.as_ref())
                    && k.sound == 0
                {
                    k.sound = kt_engine::program::clip_sound(p, id);
                }
            }
            cmds.push(Command::SetMatchMarks { marks });
        }
        if n > 0 && !self.apply_batch(cmds) {
            return;
        }
        if !m.silent.is_empty() {
            self.warn(crate::tf!(k::loudness::MATCH_SILENT, silent));
        }
        if !m.held.is_empty() {
            self.warn(crate::tf!(k::loudness::MATCH_HELD, held));
        }
        if n > 0 {
            self.note(crate::tf!(k::loudness::MATCH_DONE, n));
        }
    }
}

impl KtApp {
    /// The marks' stale signs, once per model revision (D7): the sound of each marked event or track against what
    /// its match measured.
    pub(crate) fn refresh_marks(&mut self) {
        if self.loud.marks_rev == Some(self.model_rev) {
            return;
        }
        self.loud.marks_rev = Some(self.model_rev);
        self.loud.marks.clear();
        if self.model.editing().is_some() {
            return;
        }
        let doc = self.model.doc_arc();
        for m in &doc.matched {
            let now = match m.target {
                kt_model::MarkTarget::Clip(id) => kt_engine::program::clip_sound(&doc, id),
                kt_model::MarkTarget::Track(id) => kt_engine::program::track_sound(&doc, id),
            };
            self.loud.marks.insert(m.target, (m.target_lufs, now != m.sound));
        }
    }

    /// An event's mark for its chip: the target, and whether its sound moved since.
    pub(crate) fn clip_mark(&self, id: ClipId) -> Option<(f64, bool)> {
        self.loud.marks.get(&kt_model::MarkTarget::Clip(id)).copied()
    }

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
        self.note(crate::tf!(k::loudness::READING, lufs.map(|l| format!("{l:.1}")).unwrap_or_else(|| "—".into()), format!("{dbtp:.1}")));
    }

    /// "Match track loudness…": the match window with its targets, for tracks (D3).
    pub(crate) fn open_match_tracks(&mut self, tracks: Vec<kt_model::TrackId>) {
        if self.model.editing().is_some() || tracks.is_empty() {
            return;
        }
        let (pick, number) = self.start.store.start.match_pick.unwrap_or((0, -14.0));
        self.match_win = Some(MatchWin { ids: Vec::new(), tracks, pick: (pick as usize).min(3), number });
    }

    /// The tracks' stems are measured in the background; their gains move when it answers, in one step.
    pub(crate) fn match_tracks(&mut self, tracks: &[kt_model::TrackId], target: f64) {
        let p = self.model.doc_arc();
        let base = self.project_path.as_deref().and_then(|p| p.parent().map(|b| b.to_path_buf()));
        let want: Vec<(kt_model::TrackId, f64)> = tracks.iter().map(|t| (*t, target)).collect();
        let sound = kt_engine::program::sound(&p);
        self.analysis.request_with(AnalysisKind::Tracks, self.model_rev, true, move |ctl, send| {
            let mut missing = Vec::new();
            let mut open = |q: &Project| {
                let (s, m) = open_heard(q, base.as_deref());
                missing.extend(m);
                s
            };
            let cancel = ctl.cancel_flag().clone();
            let r = kt_engine::program::match_tracks(&p, &want, &mut open, &cancel, &mut |done, all| {
                let _ = ctl.should_stop();
                send.send(done as f32 / all.max(1) as f32);
            });
            if ctl.should_stop() {
                return Err("cancelled".into());
            }
            if !missing.is_empty() {
                missing.dedup();
                return Err(missing.join(", "));
            }
            r.map(|m| AnalysisOut::Tracks { matched: m, target, sound }).map_err(|e| e.to_string())
        });
    }

    /// The tracks were measured: their gains move and their marks are left, in one undo step.
    pub(crate) fn on_tracks_matched(&mut self, m: kt_engine::program::TracksMatched, target: f64, sound: u64) {
        if kt_engine::program::sound(self.model.doc()) != sound || self.model.editing().is_some() {
            self.warn(tr(k::loudness::SOUND_CHANGED));
            return;
        }
        let doc = self.model.doc_arc();
        let mut cmds = Vec::new();
        let mut marks: Vec<kt_model::MatchMark> =
            doc.matched.iter().copied().filter(|k| !m.gains.iter().any(|(id, ..)| k.target == kt_model::MarkTarget::Track(*id))).collect();
        for (id, gain, measured, _) in &m.gains {
            let Some(t) = doc.track(*id) else { continue };
            let mut props = t.props();
            props.gain_db = *gain;
            cmds.push(Command::SetTrackProps { id: *id, props });
            marks.push(kt_model::MatchMark {
                target: kt_model::MarkTarget::Track(*id),
                target_lufs: target,
                measured_lufs: *measured,
                gain_before: t.gain_db,
                sound: 0,
            });
        }
        if let Ok(after) = self.model.preview(&cmds) {
            for k in &mut marks {
                if let kt_model::MarkTarget::Track(id) = k.target
                    && k.sound == 0
                {
                    k.sound = kt_engine::program::track_sound(&after, id);
                }
            }
        }
        let n = m.gains.len();
        cmds.push(Command::SetMatchMarks { marks });
        if n > 0 && !self.apply_batch(cmds) {
            return;
        }
        if !m.silent.is_empty() {
            self.warn(tr(k::loudness::TRACK_SILENT));
        }
        if !m.held.is_empty() {
            self.warn(tr(k::loudness::TRACK_HELD));
        }
        if n > 0 {
            self.note(crate::tf!(k::loudness::TRACKS_DONE, n));
        }
    }

    /// "Clear match": the gains from before the match, the marks gone, one undo step (D7).
    pub(crate) fn clear_match(&mut self, targets: &[kt_model::MarkTarget]) {
        let doc = self.model.doc_arc();
        let mut cmds = Vec::new();
        for m in doc.matched.iter().filter(|m| targets.contains(&m.target)) {
            match m.target {
                kt_model::MarkTarget::Clip(id) => cmds.push(Command::SetGain { id, gain_db: m.gain_before as f32 }),
                kt_model::MarkTarget::Track(id) => {
                    let Some(t) = doc.track(id) else { continue };
                    let mut props = t.props();
                    props.gain_db = m.gain_before;
                    cmds.push(Command::SetTrackProps { id, props });
                }
            }
        }
        if cmds.is_empty() {
            return;
        }
        let left: Vec<kt_model::MatchMark> = doc.matched.iter().copied().filter(|m| !targets.contains(&m.target)).collect();
        cmds.push(Command::SetMatchMarks { marks: left });
        self.apply_batch(cmds);
    }
}
