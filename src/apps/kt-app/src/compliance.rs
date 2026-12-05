//! The checks of an edit, its picture and its sound, each with its own switch (picture-check D6, the owner's G6:
//! "нужно по всем проверкам делать галочку в рендере отдельную типо в раздел комплаенса"), and their findings as
//! one list: a row moves the playhead to its place and selects its event, "Mark" puts the findings of a check on the
//! ruler as that check's markers (`marker-kinds`, the owner's G5), replacing its former ones and never his.

use crate::app::KtApp;
use crate::i18n::{Key, k, tr};
use eframe::egui;
use kt_model::lint::LintKind;
use kt_model::{ClipId, Command, Marker, MarkerKind};
use kt_time::Tick;

/// Where a check looks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Group {
    /// The edit, from the model: instantly, any time.
    Edit,
    /// The picture, in the export pass.
    Picture,
    /// The sound, in the export pass.
    Sound,
}

/// One check: its id (its Check markers' and its switch's name), its name and its rule.
pub(crate) struct CheckDef {
    pub id: &'static str,
    pub group: Group,
    pub name: Key,
    pub rule: Key,
}

pub(crate) const CHECKS: &[CheckDef] = &[
    CheckDef { id: "flash_frames", group: Group::Edit, name: k::compliance::FLASH, rule: k::compliance::FLASH_RULE },
    CheckDef { id: "gaps", group: Group::Edit, name: k::compliance::GAP, rule: k::compliance::GAP_RULE },
    CheckDef { id: "missing_media", group: Group::Edit, name: k::compliance::MISSING, rule: k::compliance::MISSING_RULE },
    CheckDef { id: "missing_plugins", group: Group::Edit, name: k::compliance::PLUGIN, rule: k::compliance::PLUGIN_RULE },
    CheckDef { id: "bars", group: Group::Edit, name: k::compliance::BARS, rule: k::compliance::BARS_RULE },
    CheckDef { id: "black", group: Group::Picture, name: k::compliance::BLACK, rule: k::compliance::BLACK_RULE },
    CheckDef { id: "frozen", group: Group::Picture, name: k::compliance::FROZEN, rule: k::compliance::FROZEN_RULE },
    CheckDef { id: "levels", group: Group::Picture, name: k::compliance::LEVELS, rule: k::compliance::LEVELS_RULE },
    CheckDef { id: "flashing", group: Group::Picture, name: k::compliance::FLASHING, rule: k::compliance::FLASHING_RULE },
    CheckDef { id: "over_ceiling", group: Group::Sound, name: k::compliance::OVER, rule: k::compliance::OVER_RULE },
    CheckDef { id: "silent_channel", group: Group::Sound, name: k::compliance::SILENT, rule: k::compliance::SILENT_RULE },
    CheckDef { id: "louder_channel", group: Group::Sound, name: k::compliance::LOUDER, rule: k::compliance::LOUDER_RULE },
];

/// The edit check's last list and everything it is a function of (picture-check D5).
pub(crate) struct CheckCache {
    rev: u64,
    off: Vec<String>,
    sources: u64,
    missing: u64,
    lang: crate::i18n::Lang,
    ignored: usize,
    rows: std::sync::Arc<[Row]>,
}

/// A finding of any check, as the list shows it.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Row {
    pub check: &'static str,
    pub start: Tick,
    pub end: Tick,
    pub clip: Option<ClipId>,
    pub text: String,
}

/// What a click in the list asks for.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum ListAct {
    Go(Tick, Option<ClipId>),
    /// Mark the findings of these checks.
    Mark(Vec<&'static str>),
    /// "Mark all": every check of these groups that is on, so one with nothing found now clears its former markers.
    MarkGroups(Vec<Group>),
    /// Stop showing this row's finding in this project; its marker goes (H17).
    Ignore(usize),
    /// Take every compliance marker off the ruler (H17: they could be put, not removed).
    ClearMarks,
    /// Show this project's ignored findings again (an ignore is never a dead end either, item 28).
    ShowIgnored,
}

/// A finding's key in the ignored list: its check and its start (a finding that moves is another finding).
pub(crate) fn finding_key(check: &str, start: Tick) -> String {
    format!("{check}@{}", start.0)
}

/// Rows shown; more are counted.
const SHOWN: usize = 14;

/// Which list a place belongs to: its probe names are written out whole, so the live coverage guard reads each
/// (a name built from a variable reads as any name at all).
#[derive(Clone, Copy)]
pub(crate) enum ListAt {
    RenderEdit,
    RenderFound,
    Diag,
}

fn row_probe(at: ListAt, i: usize) -> String {
    match at {
        ListAt::RenderEdit => format!("render.edit_found.{i}"),
        ListAt::RenderFound => format!("render.found.{i}"),
        ListAt::Diag => format!("diag.edit_found.{i}"),
    }
}

fn mark_probe(at: ListAt, check: &str) -> String {
    match at {
        ListAt::RenderEdit => format!("render.edit_found.mark.{check}"),
        ListAt::RenderFound => format!("render.found.mark.{check}"),
        ListAt::Diag => format!("diag.edit_found.mark.{check}"),
    }
}

fn def(id: &str) -> Option<&'static CheckDef> {
    CHECKS.iter().find(|c| c.id == id)
}

/// The sound finder's check id of a span.
fn sound_check(s: &kt_fx::audio::findings::SoundSpan) -> &'static str {
    use kt_fx::audio::findings::SoundFinding as F;
    match s.what {
        F::OverCeiling => "over_ceiling",
        F::Silent(_) => "silent_channel",
        F::Louder(_) => "louder_channel",
    }
}

impl KtApp {
    /// Whether a check runs: every check is on until the person turns it off (his Q73: a warning, blocking nothing).
    pub(crate) fn check_on(&self, id: &str) -> bool {
        !self.workspace.compliance_off.iter().any(|x| x == id)
    }

    pub(crate) fn set_check_on(&mut self, id: &str, on: bool) {
        self.workspace.compliance_off.retain(|x| x != id);
        if !on {
            self.workspace.compliance_off.push(id.to_string());
        }
        self.dirty_ui = true;
    }

    /// The ids of these groups' checks that are on (asked by a Mark all click, never per frame).
    pub(crate) fn checks_on(&self, groups: &[Group]) -> Vec<&'static str> {
        CHECKS.iter().filter(|c| groups.contains(&c.group) && self.check_on(c.id)).map(|c| c.id).collect()
    }

    /// The picture checks the export runs.
    pub(crate) fn picture_checks(&self) -> kt_engine::picture::PictureChecks {
        kt_engine::picture::PictureChecks {
            black: self.check_on("black"),
            frozen: self.check_on("frozen"),
            levels: self.check_on("levels"),
            flashing: self.check_on("flashing"),
        }
    }

    /// The edit check now (picture-check D1): pure and instant; asked by the Edit menu and once per state while the
    /// render window is open (`compliance_cache`), never per frame of a project at rest.
    ///
    /// The list is a function of the model, the checks off, the sources' facts (a picture's size for bars), the
    /// files missing now and the language of its words: each is in the key, so a file that comes back or a size
    /// that arrives after the probe is never a stale row. A hit hands the same rows out, nothing copied.
    pub(crate) fn edit_check_rows(&mut self) -> std::sync::Arc<[Row]> {
        let (rev, sources, lang) = (self.model.revision(), self.player.sources_epoch(), crate::i18n::current());
        // the set's own hash, order-free: no set is copied to ask it
        let missing_now = self.placeholder_media.iter().fold(0u64, |h, m| h ^ m.0.wrapping_mul(0x9e37_79b9_7f4a_7c15).rotate_left(17));
        if let Some(c) = &self.compliance_cache
            && (c.rev, c.sources, c.missing, c.lang) == (rev, sources, missing_now, lang)
            && c.off == self.workspace.compliance_off
            && c.ignored == self.workspace.ignored_of(self.project_path.as_deref()).len()
        {
            return c.rows.clone();
        }
        let missing = |m: kt_model::MediaId| self.placeholder_media.contains(&m);
        let size = |m: kt_model::MediaId| self.player.source_view(m);
        let on = |kd: LintKind| self.check_on(kd.id());
        let found = kt_model::lint::check(
            self.model.project(),
            &kt_model::lint::LintCtx { flash_frames: 2, missing_media: &missing, source_size: &size, on: &on },
        );
        let rows: Vec<Row> = found
            .iter()
            .map(|f| {
                let name = f.clip.map(|c| self.event_name(c)).unwrap_or_default();
                let text = match f.kind {
                    LintKind::Flash => crate::tf!(k::compliance::FLASH_ROW, f.value as u64, name),
                    LintKind::Gap => crate::tf!(k::compliance::GAP_ROW, f.value as u64),
                    LintKind::MissingMedia => crate::tf!(k::compliance::MISSING_ROW, name),
                    LintKind::MissingPlugin => crate::tf!(k::compliance::PLUGIN_ROW, name, f.value as u64),
                    LintKind::Bars => crate::tf!(k::compliance::BARS_ROW, name, format!("{:.0}", f.value.abs() * 100.0)),
                };
                Row { check: f.kind.id(), start: f.start, end: f.end, clip: f.clip, text }
            })
            .collect();
        let rows: std::sync::Arc<[Row]> = rows.into();
        // Resolve's ignore follows its marker through the history: a marker of the finding that came back (Ctrl+Z after
        // Resolve) shows the finding again — one step, as the person sees it (spec-features' review)
        let back: Vec<String> = self
            .model
            .project()
            .markers
            .iter()
            .filter_map(|m| match &m.kind {
                MarkerKind::Check { check } => Some(finding_key(check, m.t)),
                _ => None,
            })
            .filter(|k| self.workspace.ignored_of(self.project_path.as_deref()).contains(k))
            .collect();
        for k in back {
            self.workspace.unignore(self.project_path.as_deref(), &k);
        }
        let ignored = self.workspace.ignored_of(self.project_path.as_deref());
        let rows: std::sync::Arc<[Row]> = rows.iter().filter(|r| !ignored.contains(&finding_key(r.check, r.start))).cloned().collect();
        self.compliance_cache = Some(CheckCache {
            rev,
            off: self.workspace.compliance_off.clone(),
            sources,
            missing: missing_now,
            lang,
            ignored: ignored.len(),
            rows: rows.clone(),
        });
        rows
    }

    /// The export's picture and sound findings as rows: frames and audio frames counted from the range's start.
    pub(crate) fn export_rows(&self, stats: &kt_engine::export::ExportStats, from: Tick, fps: u32) -> Vec<Row> {
        let step = 90_000 / fps.max(1) as i64;
        let mut rows: Vec<Row> = stats
            .picture
            .spans
            .iter()
            .map(|s| {
                use kt_engine::picture::PictureFinding as P;
                let text = match s.what {
                    P::Black => tr(k::compliance::BLACK).to_string(),
                    P::Frozen => tr(k::compliance::FROZEN).to_string(),
                    P::Levels => crate::tf!(k::compliance::LEVELS_ROW, format!("{:.0}", s.value * 100.0)),
                    P::Flashing => crate::tf!(k::compliance::FLASHING_ROW, s.value as u64),
                };
                Row { check: s.what.id(), start: Tick(from.0 + s.from as i64 * step), end: Tick(from.0 + s.to as i64 * step), clip: None, text }
            })
            .collect();
        rows.extend(stats.spans.iter().filter(|s| self.check_on(sound_check(s))).map(|s| Row {
            check: sound_check(s),
            start: from + Tick::from_audio_frames(s.from as i64),
            end: from + Tick::from_audio_frames(s.to as i64),
            clip: None,
            text: crate::render_dialog::finding_text(s),
        }));
        rows.sort_by_key(|r| r.start);
        rows
    }

    /// Put the findings of `checks` on the ruler as Check markers, one undo step: each check's former markers go,
    /// the person's stay (`ReplaceMarkersOfKind`). A check with no finding now clears its old markers.
    pub(crate) fn mark_findings(&mut self, rows: &[Row], checks: &[&'static str]) {
        let cmds: Vec<Command> = checks
            .iter()
            .map(|id| {
                let kind = MarkerKind::Check { check: id.to_string() };
                let markers = rows
                    .iter()
                    .filter(|r| r.check == *id)
                    .map(|r| Marker {
                        duration: Tick((r.end.0 - r.start.0).max(0)),
                        note: r.text.clone(),
                        kind: kind.clone(),
                        ..Marker::at(r.start)
                    })
                    .collect();
                Command::ReplaceMarkersOfKind { kind, markers }
            })
            .collect();
        if !cmds.is_empty() {
            self.apply_batch(cmds);
        }
    }

    /// Stop showing a finding in this project and take its marker off the ruler (H17; a marker's Resolve too).
    pub(crate) fn ignore_finding(&mut self, check: &str, start: Tick) {
        self.workspace.ignore(self.project_path.as_deref(), finding_key(check, start));
        self.dirty_ui = true;
        let kind = MarkerKind::Check { check: check.to_string() };
        let left: Vec<Marker> = self.model.project().markers.iter().filter(|m| m.kind == kind && m.t != start).cloned().collect();
        if left.len() != self.model.project().markers.iter().filter(|m| m.kind == kind).count() {
            self.apply_batch(vec![Command::ReplaceMarkersOfKind { kind, markers: left }]);
        }
    }

    /// Every compliance marker off the ruler, in one undo step; the person's markers stay.
    pub(crate) fn clear_check_markers(&mut self) {
        let mut kinds: Vec<MarkerKind> = Vec::new();
        for m in &self.model.project().markers {
            if matches!(m.kind, MarkerKind::Check { .. }) && !kinds.contains(&m.kind) {
                kinds.push(m.kind.clone());
            }
        }
        let cmds: Vec<Command> = kinds.into_iter().map(|kind| Command::ReplaceMarkersOfKind { kind, markers: Vec::new() }).collect();
        if !cmds.is_empty() {
            self.apply_batch(cmds);
        }
    }

    /// The range a render of the window's settings covers: the region unless "whole", else the project.
    pub(crate) fn render_span(&self) -> (Tick, Tick) {
        let p = self.model.project();
        match p.region.filter(|_| !self.render_setup.whole) {
            Some(r) => (r.start, r.end),
            None => (Tick(0), kt_engine::export::project_range(p)),
        }
    }

    /// A row's click: the playhead at the finding, its event selected.
    pub(crate) fn go_to_finding(&mut self, at: Tick, clip: Option<ClipId>) {
        self.player.seek(at);
        if let Some(c) = clip
            && self.model.clip(c).is_some()
        {
            self.select_only(c);
        }
    }

    /// Carry out what a list asked.
    pub(crate) fn findings_act(&mut self, rows: &[Row], act: Option<ListAct>) {
        match act {
            Some(ListAct::Go(t, c)) => self.go_to_finding(t, c),
            Some(ListAct::Mark(ids)) => self.mark_findings(rows, &ids),
            Some(ListAct::MarkGroups(gs)) => {
                let ids = self.checks_on(&gs);
                self.mark_findings(rows, &ids);
            }
            Some(ListAct::Ignore(i)) => {
                if let Some(r) = rows.get(i) {
                    self.ignore_finding(r.check, r.start);
                }
            }
            Some(ListAct::ClearMarks) => self.clear_check_markers(),
            Some(ListAct::ShowIgnored) => {
                self.workspace.unignore_all(self.project_path.as_deref());
                self.dirty_ui = true;
            }
            None => {}
        }
    }

    /// The Compliance card of the render window: a switch per check with its rule as the hint and the edit's last
    /// result beside it, then the edit's findings now (the render's come with its result).
    pub(crate) fn compliance_group(&mut self, ui: &mut egui::Ui) {
        // the render window lists what the render covers (H16, UI checklist item 39): a gap outside the region is none of
        // this render's
        let (a, b) = self.render_span();
        let rows: Vec<Row> = self.edit_check_rows().iter().filter(|r| r.end > a && r.start < b).cloned().collect();
        let mut flip = None;
        let mut act = None;
        crate::widgets::group(ui, "compliance", tr(k::compliance::TITLE), |ui| {
            for (g, title) in [(Group::Edit, k::compliance::G_EDIT), (Group::Picture, k::compliance::G_PICTURE), (Group::Sound, k::compliance::G_SOUND)] {
                ui.label(egui::RichText::new(tr(title)).strong());
                ui.horizontal_wrapped(|ui| {
                    for c in CHECKS.iter().filter(|c| c.group == g) {
                        let mut on = self.check_on(c.id);
                        let n = rows.iter().filter(|r| r.check == c.id).count();
                        let label = if g == Group::Edit && on && n > 0 { format!("{} · {n}", tr(c.name)) } else { tr(c.name).to_string() };
                        let r = ui.checkbox(&mut on, label);
                        crate::widgets::field_probe::note(&format!("render.check.{}", c.id), r.rect);
                        crate::widgets::hint(&r, tr(c.rule));
                        if r.changed() {
                            flip = Some((c.id, on));
                        }
                    }
                });
            }
            ui.add_space(4.0);
            // what the list is: the edit as it stands, before a render (the owner read it as a render's result, H16)
            ui.label(egui::RichText::new(tr(k::compliance::SCOPE)).weak().small());
            act = findings_list(ui, &rows, ListAt::RenderEdit, &[Group::Edit]);
            // what was ignored or resolved can be brought back (item 28: nothing created is a dead end)
            let ignored = self.workspace.ignored_of(self.project_path.as_deref()).len();
            if ignored > 0 {
                let r = ui.link(crate::tf!(k::compliance::IGNORED_SHOW, ignored));
                crate::widgets::field_probe::note("render.edit_found.show_ignored", r.rect);
                if r.clicked() {
                    act = Some(ListAct::ShowIgnored);
                }
            }
        });
        if let Some((id, on)) = flip {
            self.set_check_on(id, on);
        }
        self.findings_act(&rows, act);
    }
}

/// The findings, one a row: a click moves the playhead there; "Mark" beside a check's first row, "Mark all" under
/// them. Nothing is changed by itself (rule 20).
pub(crate) fn findings_list(ui: &mut egui::Ui, rows: &[Row], at: ListAt, scope: &[Group]) -> Option<ListAct> {
    let mut act = None;
    if rows.is_empty() {
        ui.weak(tr(k::compliance::NONE));
    }
    let mut seen: Vec<&str> = Vec::new();
    for (i, r) in rows.iter().take(SHOWN).enumerate() {
        ui.horizontal(|ui| {
            let text = format!("{}–{}  {}", crate::render_dialog::tick_text(r.start), crate::render_dialog::tick_text(r.end), r.text);
            let l = ui.link(egui::RichText::new(text).color(egui::Color32::from_rgb(255, 190, 120)));
            if i == 0 {
                let first = match at {
                    ListAt::RenderEdit => "render.edit_found",
                    ListAt::RenderFound => "render.found",
                    ListAt::Diag => "diag.edit_found",
                };
                crate::widgets::field_probe::note(first, l.rect);
            }
            crate::widgets::field_probe::note(&row_probe(at, i), l.rect);
            if l.clicked() {
                act = Some(ListAct::Go(r.start, r.clip));
            }
            let ig = ui.small_button(tr(k::compliance::IGNORE));
            crate::widgets::field_probe::note(&format!("{}.ignore", row_probe(at, i)), ig.rect);
            crate::widgets::hint(&ig, tr(k::compliance::IGNORE_HINT));
            if ig.clicked() {
                act = Some(ListAct::Ignore(i));
            }
            if !seen.contains(&r.check) {
                seen.push(r.check);
                let b = ui.small_button(tr(k::compliance::MARK));
                crate::widgets::field_probe::note(&mark_probe(at, r.check), b.rect);
                if let Some(d) = def(r.check) {
                    crate::widgets::hint(&b, &crate::tf!(k::compliance::MARK_HINT, tr(d.name)));
                }
                if b.clicked() {
                    act = Some(ListAct::Mark(vec![r.check]));
                }
            }
        });
    }
    if rows.len() > SHOWN {
        ui.weak(crate::tf!(k::render::FOUND_MORE, rows.len() - SHOWN));
    }
    // every check of the list's scope: one with nothing found now clears its former markers; and off the ruler again
    let (all, clear) = ui
        .horizontal(|ui| (ui.button(tr(k::compliance::MARK_ALL)), ui.button(tr(k::compliance::CLEAR_MARKS))))
        .inner;
    crate::widgets::field_probe::note(
        match at {
            ListAt::RenderEdit => "render.edit_found.clear_marks",
            ListAt::RenderFound => "render.found.clear_marks",
            ListAt::Diag => "diag.edit_found.clear_marks",
        },
        clear.rect,
    );
    crate::widgets::hint(&clear, tr(k::compliance::CLEAR_MARKS_HINT));
    if clear.clicked() {
        act = Some(ListAct::ClearMarks);
    }
    let name = match at {
        ListAt::RenderEdit => "render.edit_found.mark_all",
        ListAt::RenderFound => "render.found.mark_all",
        ListAt::Diag => "diag.edit_found.mark_all",
    };
    crate::widgets::field_probe::note(name, all.rect);
    crate::widgets::hint(&all, tr(k::compliance::MARK_ALL_HINT));
    if all.clicked() {
        act = Some(ListAct::MarkGroups(scope.to_vec()));
    }
    act
}
