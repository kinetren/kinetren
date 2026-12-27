//! Floating toolbar over the timeline (port of TimelineToolChrome):
//! a semi-transparent gradient strip with a shadow, buttons 30×28, hints
//! duplicated in the status bar.

use crate::app::KtApp;
use crate::controls::Cmd;
use crate::i18n::{k, tr};
use eframe::egui;
use kt_model::ClipKind;

/// The bottom row's button groups (transport, timecode, tracks, edit, zoom, region, history,
/// output) and how many of them never move into the "more" menu (transport and timecode).
pub(crate) const TB_GROUPS: usize = 8;
const TB_KEEP: usize = 2;

pub fn gradient_rect(
    painter: &egui::Painter,
    rect: egui::Rect,
    top: egui::Color32,
    bottom: egui::Color32,
) {
    let mut mesh = egui::Mesh::default();
    let i = mesh.vertices.len() as u32;
    for (pos, col) in [
        (rect.left_top(), top),
        (rect.right_top(), top),
        (rect.right_bottom(), bottom),
        (rect.left_bottom(), bottom),
    ] {
        mesh.vertices.push(egui::epaint::Vertex { pos, uv: egui::epaint::WHITE_UV, color: col });
    }
    mesh.indices.extend_from_slice(&[i, i + 1, i + 2, i, i + 2, i + 3]);
    painter.add(egui::Shape::mesh(mesh));
}

/// Programme logo (item 6 round 7.1): a film frame with the monogram “kt” —
/// drawn by the painter, the same silhouette as in packaging/com.kinetren.Kinetren.svg.
pub fn draw_logo(painter: &egui::Painter, rect: egui::Rect) {
    let a = crate::theme::ACCENT;
    let body = egui::Rect::from_center_size(rect.center(), rect.size() * 0.92);
    painter.rect_filled(body, 1.0, egui::Color32::from_rgb(18, 20, 24));
    painter.rect_stroke(body, 1.0, egui::Stroke::new(1.0, a), egui::StrokeKind::Middle);
    // film perforation: two “holes” on the left and two on the right
    let hole_w = body.width() * 0.13;
    let hole_h = body.height() * 0.17;
    for i in 0..2 {
        let y = body.top() + body.height() * (0.22 + 0.44 * i as f32);
        for x in [body.left() + hole_w * 0.55, body.right() - hole_w * 0.55] {
            painter.rect_filled(
                egui::Rect::from_center_size(egui::pos2(x, y), egui::vec2(hole_w, hole_h)),
                0.0,
                egui::Color32::from_rgb(70, 78, 92),
            );
        }
    }
    painter.text(
        body.center() + egui::vec2(0.0, 0.5),
        egui::Align2::CENTER_CENTER,
        "kt",
        egui::FontId::proportional(body.height() * 0.62),
        egui::Color32::from_rgb(228, 233, 242),
    );
}

/// Borderless title-bar window button, ICONS ARE DRAWN by the painter (item 22 round 6:
/// font glyphs ✕/❐ rendered as “tofu” squares). kind: 0=minimise,
/// 1=maximise/restore, 2=close (red hover).
/// The width of one window button.
pub const WINDOW_BUTTON_W: f32 = 22.0;

fn window_button(ui: &mut egui::Ui, kind: u8, maximized: bool) -> egui::Response {
    // 22 px: three buttons fit in a narrow metres column (item 15 round 8).
    // The sense is precisely click: with click_and_drag egui counts the press as the start
    // of a drag, and clicked() does not happen at all (checked t101). A window drag
    // from the button stays with the strip under it — this is the usual title-bar
    // behaviour, and the click itself now gets through (item 9 round 12).
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(WINDOW_BUTTON_W, 20.0), egui::Sense::click());
    let p = ui.painter();
    if resp.hovered() {
        let fill =
            if kind == 2 { egui::Color32::from_rgb(178, 44, 44) } else { crate::theme::HOVER };
        p.rect_filled(rect, 0.0, fill);
    }
    let c = rect.center();
    let s = egui::Stroke::new(1.2, egui::Color32::from_gray(210));
    match kind {
        0 => {
            p.line_segment([c + egui::vec2(-4.5, 3.0), c + egui::vec2(4.5, 3.0)], s);
        }
        1 if maximized => {
            // “restore”: two overlapping squares
            let r0 = egui::Rect::from_center_size(c + egui::vec2(1.5, -1.5), egui::vec2(7.0, 7.0));
            let r1 = egui::Rect::from_center_size(c + egui::vec2(-1.5, 1.5), egui::vec2(7.0, 7.0));
            p.rect_stroke(r0, 0.0, s, egui::StrokeKind::Middle);
            p.rect_filled(r1, 0.0, crate::theme::WINDOW);
            p.rect_stroke(r1, 0.0, s, egui::StrokeKind::Middle);
        }
        1 => {
            p.rect_stroke(
                egui::Rect::from_center_size(c, egui::vec2(8.5, 8.5)),
                0.0,
                s,
                egui::StrokeKind::Middle,
            );
        }
        _ => {
            p.line_segment([c + egui::vec2(-4.0, -4.0), c + egui::vec2(4.0, 4.0)], s);
            p.line_segment([c + egui::vec2(-4.0, 4.0), c + egui::vec2(4.0, -4.0)], s);
        }
    }
    resp
}

/// Reel name for the crumb: a long one is truncated, not breaking the row
/// (checklist rule 7; one truncation helper for all places).
fn crumb_label(name: &str) -> String {
    cut_name(name, 18)
}

/// A name of at most `max` characters, the rest an ellipsis.
pub(crate) fn cut_name(name: &str, max: usize) -> String {
    if name.chars().count() <= max {
        return name.to_string();
    }
    let head: String = name.chars().take(max - 1).collect();
    format!("{head}…")
}

/// The cut edges of a slid toolbar row fade into its ground: there is more on that side.
fn tb_fade(ui: &egui::Ui, view: egui::Rect, off: f32, most: f32) {
    const FADE: f32 = 12.0;
    let ground = crate::theme::WINDOW;
    let clear = egui::Color32::from_rgba_unmultiplied(ground.r(), ground.g(), ground.b(), 0);
    let mut mesh = egui::Mesh::default();
    let mut edge = |x: f32, inward: f32| {
        let i = mesh.vertices.len() as u32;
        for (px, col) in [(x, ground), (x + inward, clear)] {
            mesh.colored_vertex(egui::pos2(px, view.top()), col);
            mesh.colored_vertex(egui::pos2(px, view.bottom()), col);
        }
        mesh.indices.extend_from_slice(&[i, i + 1, i + 2, i + 1, i + 2, i + 3]);
    };
    if off > 0.0 {
        edge(view.left(), FADE);
    }
    if off < most {
        edge(view.right(), -FADE);
    }
    ui.painter().add(egui::Shape::mesh(mesh));
}

impl KtApp {
    /// The header of the LEFT column (items 15, 6, 7 round 8): logo + menu + project name with
    /// version. The full-width strip is gone — the centre is given to the
    /// preview from above. The project name is drawn by the painter OUTSIDE the layout: if it does not
    /// fit into the column, it quietly spills to the right over the preview (the user’s decision),
    /// and does not inflate the panel width.
    pub fn draw_column_header(&mut self, ui: &mut egui::Ui) {
        let strip = egui::Rect::from_min_size(
            ui.available_rect_before_wrap().min,
            egui::vec2(ui.available_width(), 22.0),
        );
        let painter = ui.painter_at(strip);
        painter.rect_filled(strip, 0.0, crate::theme::WINDOW);
        // window drag from the empty part of the header
        let bg = ui.interact(strip, ui.id().with("header-drag"), egui::Sense::click_and_drag());
        self.window_drag_from(&bg, ui.ctx());
        // logo
        let logo = egui::Rect::from_min_size(
            egui::pos2(strip.left() + 3.0, strip.top() + 3.0),
            egui::vec2(16.0, 16.0),
        );
        draw_logo(&painter, logo);
        // menu: three items if they fit, otherwise a burger (the panel must not
        // inflate to fit the content — regression round 7.1)
        let menu_left = logo.right() + 5.0;
        let wide = strip.right() - menu_left >= 150.0;
        let mut child = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(egui::Rect::from_min_max(
                    egui::pos2(menu_left, strip.top()),
                    egui::pos2(strip.right(), strip.bottom()),
                ))
                .layout(egui::Layout::left_to_right(egui::Align::Center)),
        );
        // the ACTUAL end of the last menu button: the min_rect of the MenuBar itself
        // is stretched over the full available width, and because of this the project
        // name flew to the right edge of the column (item 5 round 12)
        let menu_end = if wide {
            self.draw_menus(&mut child)
        } else {
            let r = child.menu_button(crate::icons::LIST, |ui| {
                let _ = self.menu_items(ui);
            });
            r.response.rect.right()
        };
        // the menu also sits on the window edge: without this the top quarter of
        // the “File/Edit/View” buttons went into the resize zone (item 9 round 12)
        // ONLY the menu buttons: the logo is not interactive, and if it were grabbed
        // the NW window corner would die (t76 catches it — dragging by the corner stopped).
        self.no_resize_rects.push(egui::Rect::from_min_max(
            egui::pos2(menu_left - 2.0, strip.top() - 4.0),
            egui::pos2(menu_end + 2.0, strip.bottom() + 2.0),
        ));
        ui.advance_cursor_after_rect(strip);
        // project name + version — over the panels, under every window (`v26.10` T9), starting
        // past the menu
        let fg = ui.ctx().layer_painter(crate::app::under_windows());
        // a newer release (update-check): the translated word after the version, in the
        // bell's warning colour, on the row that is already there (rule 13); hovering it says
        // which version is out and where — in the status bar, not a window (rule 10)
        let word = tr(k::update::OUTDATED);
        let base = self
            .last_title
            .strip_suffix(word)
            .and_then(|t| t.strip_suffix(' '))
            .filter(|_| self.title_outdated)
            .unwrap_or(&self.last_title);
        let title_at = fg.text(
            egui::pos2(menu_end + 10.0, strip.center().y),
            egui::Align2::LEFT_CENTER,
            base,
            egui::FontId::proportional(11.5),
            egui::Color32::from_gray(125),
        );
        crate::widgets::field_probe::note("title.project", title_at);
        let mut title_end = title_at.right();
        if base.len() < self.last_title.len() {
            let word_at = fg.text(
                egui::pos2(title_end + 4.0, strip.center().y),
                egui::Align2::LEFT_CENTER,
                word,
                egui::FontId::proportional(11.5),
                egui::Color32::from_rgb(255, 170, 80),
            );
            title_end = word_at.right();
            // hit-tested by the pointer, not by a widget: the title spills over the preview
            // (the user's decision above), whose widgets would win the hover there
            let zone = word_at.expand2(egui::vec2(2.0, 3.0));
            crate::widgets::field_probe::note("title.outdated", zone);
            let ctx = ui.ctx();
            let over = ctx.pointer_hover_pos().is_some_and(|p| {
                zone.contains(p) && ctx.layer_id_at(p).is_none_or(|l| l.order < egui::Order::Middle)
            });
            if over && let Some(new) = self.update.as_ref().and_then(|u| u.outdated()) {
                self.hover_hint = Some(crate::update_check::title_hint(&new));
            }
        }
        // PATH CRUMBS — on an ALREADY OCCUPIED row, to the right of the project name
        // (checklist rule 13: a separate strip for a label that appears rarely is not
        // made). Each crumb is clickable: this is also the way to reach any
        // level at once.
        let crumbs = self.nest_crumbs();
        if crumbs.is_empty() {
            return;
        }
        // THE PROJECT NAME ITSELF is the first crumb: by clicking it, the person
        // goes to the root in one movement. Without this a path of depth 1 would have no
        // clickable crumbs at all.
        // The title and the crumbs SPILL past the column over the preview (the user's decision),
        // and `ui.interact` clips a click area to the column: once the menu row grew a fourth
        // item (Help), the project name moved past the column's edge and stopped answering
        // (live `nestdead`). The clicks live where the text is drawn — on the title's own layer,
        // with the screen as the clip.
        let screen = ui.ctx().content_rect();
        let mut over = ui.new_child(
            egui::UiBuilder::new()
                .layer_id(crate::app::under_windows())
                .max_rect(screen),
        );
        over.set_clip_rect(screen);
        let root_hit = over.interact(
            title_at.expand2(egui::vec2(2.0, 3.0)),
            ui.id().with("crumb-root"),
            egui::Sense::click(),
        );
        crate::widgets::field_probe::note("nest.root", root_hit.rect);
        let to_root = self.hint(root_hit, tr(k::msg::NEST_CRUMB_HINT)).clicked();
        let mut x = title_end + 8.0;
        let font = egui::FontId::proportional(11.5);
        let mut back_to: Option<usize> = None;
        for (i, name) in crumbs.iter().enumerate() {
            let sep = fg.text(
                egui::pos2(x, strip.center().y),
                egui::Align2::LEFT_CENTER,
                crate::icons::CARET_RIGHT,
                font.clone(),
                egui::Color32::from_gray(90),
            );
            x = sep.right() + 4.0;
            let last = i + 1 == crumbs.len();
            let col = if last { crate::theme::ACCENT } else { egui::Color32::from_gray(150) };
            let r = fg.text(
                egui::pos2(x, strip.center().y),
                egui::Align2::LEFT_CENTER,
                // a long name is truncated, not breaking the row (rule 7):
                // by the same helper as everywhere
                crumb_label(name),
                font.clone(),
                col,
            );
            x = r.right() + 2.0;
            let hit = over.interact(
                r.expand2(egui::vec2(2.0, 3.0)),
                ui.id().with(("crumb", i)),
                egui::Sense::click(),
            );
            crate::widgets::field_probe::note(
                match i {
                    0 => "nest.crumb0",
                    1 => "nest.crumb1",
                    _ => "nest.crumb",
                },
                hit.rect,
            );
            if self.hint(hit, tr(k::msg::NEST_CRUMB_HINT)).clicked() && !last {
                back_to = Some(i);
            }
        }
        // clicking a crumb is an exit TO IT: as many steps outward as there are
        // levels below it; clicking the project name — straight to the root
        if to_root {
            while !self.nest_path.is_empty() {
                self.leave_nest();
            }
        } else if let Some(i) = back_to {
            for _ in 0..(crumbs.len() - 1 - i) {
                self.leave_nest();
            }
        }
    }

    /// Window buttons — a compact block in the header of the metres panel (item 15 round 8:
    /// no full-width strip, and no overlay over the metres either).
    pub fn draw_window_buttons(&mut self, ui: &mut egui::Ui) {
        // the system frame has its own buttons (`window_frame`)
        if self.window_frame == crate::window_frame::Frame::System {
            return;
        }
        let strip = egui::Rect::from_min_size(
            ui.available_rect_before_wrap().min,
            egui::vec2(ui.available_width(), 22.0),
        );
        ui.painter_at(strip).rect_filled(strip, 0.0, crate::theme::WINDOW);
        let bg = ui.interact(strip, ui.id().with("wbtn-drag"), egui::Sense::click_and_drag());
        self.window_drag_from(&bg, ui.ctx());
        let mut row = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(strip)
                .layout(egui::Layout::right_to_left(egui::Align::Center)),
        );
        row.spacing_mut().item_spacing.x = 0.0;
        let ctx = row.ctx().clone();
        let close = window_button(&mut row, 2, false);
        self.no_resize_rects.push(close.rect.expand(2.0));
        if self.hint(close, tr(k::win::CLOSE)).clicked() {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
        let max = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
        let h = if max { tr(k::win::RESTORE) } else { tr(k::win::MAXIMIZE) };
        let maxi = window_button(&mut row, 1, max);
        self.no_resize_rects.push(maxi.rect.expand(2.0));
        if self.hint(maxi, h).clicked() {
            self.toggle_maximized(&ctx);
        }
        let mini = window_button(&mut row, 0, false);
        let mini_left = mini.rect.left();
        self.no_resize_rects.push(mini.rect.expand(2.0));
        if self.hint(mini, tr(k::win::MINIMIZE)).clicked() {
            ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true));
        }
        // the strip's free part, where a double click maximizes (live `resize_loop`)
        let mut free = strip;
        free.max.x = mini_left;
        crate::widgets::field_probe::note("title.drag", free);
        ui.advance_cursor_after_rect(strip);
    }

    /// The common handling of a window drag from the “empty space” of the strip (item 10 round 8:
    /// from the expanded state the window is first restored, and only
    /// on the NEXT frame does dragging start — X11 does not handle
    /// both commands in one frame).
    pub(crate) fn window_drag_from(&mut self, bg: &egui::Response, ctx: &egui::Context) {
        if bg.drag_started() {
            if ctx.input(|i| i.viewport().maximized.unwrap_or(false)) {
                self.restore_window(ctx, bg.interact_pointer_pos());
                self.pending_unmax_drag = true;
            } else {
                ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
                KtApp::release_pointer_after_wm_grab(ctx);
            }
        }
        if crate::clicks::double(bg) {
            self.toggle_maximized(ctx);
        }
    }

    fn toggle_maximized(&mut self, ctx: &egui::Context) {
        if ctx.input(|i| i.viewport().maximized.unwrap_or(false)) {
            self.restore_window(ctx, None);
        } else {
            ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(true));
        }
    }

    /// Back from maximized. A window that STARTED maximized has no normal size in the window
    /// manager (eframe saves the size it was closed with — the maximized one — so "restored" it kept
    /// the whole screen, `v26.10` T5): it is given its remembered size, or 80 % of the screen. A drag
    /// puts it under the pointer.
    fn restore_window(&mut self, ctx: &egui::Context, grab: Option<egui::Pos2>) {
        use egui::ViewportCommand as V;
        ctx.send_viewport_cmd(V::Maximized(false));
        let (monitor, outer, now) = ctx.input(|i| (i.viewport().monitor_size, i.viewport().outer_rect, i.content_rect()));
        let remembered = crate::window_frame::normal_size(ctx);
        let size = match monitor {
            Some(m) => crate::window_frame::restored_size(remembered, m),
            None => match remembered {
                Some(s) => s,
                None => return,
            },
        };
        if !self.window_was_normal {
            ctx.send_viewport_cmd(V::InnerSize(size));
        }
        if let (Some(p), Some(outer)) = (grab, outer) {
            let across = (p.x / now.width().max(1.0)).clamp(0.0, 1.0);
            ctx.send_viewport_cmd(V::OuterPosition(outer.min + egui::vec2(p.x - across * size.x, 0.0)));
        } else if let (false, Some(m)) = (self.window_was_normal, monitor) {
            ctx.send_viewport_cmd(V::OuterPosition(((m - size) * 0.5).to_pos2()));
        }
    }

    /// A menu item with a hotkey. The label is assembled HERE, not kept in the
    /// catalogue: the translator must have no way to break the accelerator, and a
    /// Latin label inside an Arabic string would move on reordering.
    fn menu_btn(ui: &mut egui::Ui, label: &str, accel: &str) -> bool {
        crate::widgets::menu_item(ui, label, Some(accel))
    }

    fn menu_btn_probed(ui: &mut egui::Ui, label: &str, accel: &str) -> (bool, egui::Rect) {
        crate::widgets::menu_item_probed(ui, label, Some(accel))
    }

    /// Menu items (four root ones). Separate from the container, so that the
    /// burger shows them too when the column is narrow.
    fn menu_items(&mut self, ui: &mut egui::Ui) -> f32 {
        let file_btn = ui.menu_button(tr(k::menu::file::TITLE), |ui| {
            if Self::menu_btn(ui, tr(k::menu::file::NEW), self.start.controls.label(Cmd::NewProject)) {
                self.new_project();
                ui.close();
            }
            let (open, r) =
                Self::menu_btn_probed(ui, tr(k::menu::file::OPEN), self.start.controls.label(Cmd::OpenProject));
            crate::widgets::field_probe::note("file.open", r);
            if open {
                self.open_project_dialog();
                ui.close();
            }
            // Round 67/70: one import door — legacy .ktproj, the old and
            // foreign .otio; a project of an OLD VERSION of the envelope is repaired by the import, not the reader
            let r = ui.button(tr(k::menu::file::IMPORT_OLDER));
            crate::widgets::field_probe::note("file.import_older", r.rect);
            let r = self.hint(r, tr(k::hint::IMPORT_OLDER));
            if r.clicked() {
                self.import_older_dialog();
                ui.close();
            }
            ui.separator();
            if Self::menu_btn(ui, tr(k::menu::file::SAVE), self.start.controls.label(Cmd::Save)) {
                self.save();
                ui.close();
            }
            if Self::menu_btn(ui, tr(k::menu::file::SAVE_AS), self.start.controls.label(Cmd::SaveAs)) {
                self.save_as();
                ui.close();
            }
            if ui.button(tr(k::menu::file::RECOVER)).clicked() {
                self.offer_recovery(false);
                ui.close();
            }
            // R.70: export to the exchange format is a SEPARATE named action,
            // not a save; the project remains .kt
            let export = ui.menu_button(tr(k::menu::file::EXPORT), |ui| {
                let r = ui.button(tr(k::menu::file::EXPORT_OTIO));
                crate::widgets::field_probe::note("file.export_otio", r.rect);
                let r = self.hint(r, tr(k::hint::EXPORT_OTIO));
                if r.clicked() {
                    self.export_otio_dialog();
                    ui.close();
                }
                // the frame shown as a picture (save-frame D5): the preview menu's submenu, one body
                let (raster, last) = (self.shown_raster(), self.last_frame_size());
                let key = self.start.controls.label(Cmd::SaveFrame).to_string();
                let hint = self.frame_hint(&key);
                let fr = ui.menu_button(tr(k::frame::FILE_MENU), |ui| {
                    if let Some(p) = KtApp::frame_sizes_menu(ui, raster, last, &key) {
                        self.frame_pick(p);
                    }
                });
                crate::widgets::field_probe::note("file.export_frame", fr.response.rect);
                self.hint(fr.response, &hint);
            });
            crate::widgets::field_probe::note("file.export", export.response.rect);
            ui.separator();
            let r = crate::widgets::menu_button(ui, tr(k::menu::file::RENDER), self.start.controls.label(Cmd::Render));
            crate::widgets::field_probe::note("file.render", r.rect);
            crate::widgets::lesson_mark::item(ui, k::menu::file::RENDER, r.rect);
            if r.clicked() {
                self.start_render();
                ui.close();
            }
            // R.62: the project settings window — one body with the preview panel combo
            let r = ui.button(tr(k::menu::file::PROJECT_SETTINGS));
            crate::widgets::field_probe::note("file.project_settings", r.rect);
            let r = self.hint(r, tr(k::hint::PROJECT_SETTINGS));
            if r.clicked() {
                self.open_project_settings();
                ui.close();
            }
            // the program's preferences (welcome-window-and-settings): per machine, outside any
            // project — next to the project's own settings, named by industry (rule 21)
            let r = ui.button(tr(k::menu::file::PREFERENCES));
            crate::widgets::field_probe::note("file.preferences", r.rect);
            let r = self.hint(r, tr(k::hint::PREFERENCES));
            if r.clicked() {
                self.start.prefs_open = true;
                ui.close();
            }
            ui.separator();
            let r = ui.button(tr(k::menu::file::QUIT));
            crate::widgets::field_probe::note("file.quit", r.rect);
            if r.clicked() {
                ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
            }
        });
        crate::widgets::field_probe::note("menu.file", file_btn.response.rect);
        // the menu roots by catalog key: a lesson's "Show" opens the root of its target's path
        ui.ctx().data_mut(|d| d.insert_temp(egui::Id::new(("kt_menu_root", k::menu::file::TITLE.0)), file_btn.response.id));
        let edit_btn = ui.menu_button(tr(k::menu::edit::TITLE), |ui| {
            if Self::menu_btn(ui, tr(k::menu::edit::UNDO), self.start.controls.label(Cmd::Undo)) {
                self.undo();
                ui.close();
            }
            if Self::menu_btn(ui, tr(k::menu::edit::REDO), self.start.controls.label(Cmd::Redo)) {
                self.redo();
                ui.close();
            }
            // the "Auto-level loudness" switch stands here too (program-loudness-levels D12): the
            // same one action the Loudness panel's switch makes — on starts the job, its landing
            // joins the switch's step
            let mut auto = self.model.doc().auto_level;
            let r = ui.checkbox(&mut auto, tr(k::loudness::AUTO_LEVEL));
            if r.clicked() {
                self.switch_auto_level(auto);
                ui.close();
            }
            ui.separator();
            // rectangles — outward for live scenarios (R.27):
            // the system clipboard in the virtual screen may not exist at all,
            // and the hand goes to the menu, and their path is one (rule 17)
            let (hit, r) = Self::menu_btn_probed(ui, tr(k::menu::edit::CUT), self.start.controls.label(Cmd::Cut));
            crate::widgets::field_probe::note("edit.cut", r);
            if hit {
                self.cut_selection();
                ui.close();
            }
            let (hit, r) = Self::menu_btn_probed(ui, tr(k::menu::edit::COPY), self.start.controls.label(Cmd::Copy));
            crate::widgets::field_probe::note("edit.copy", r);
            if hit {
                self.copy_selection();
                ui.close();
            }
            let (hit, r) = Self::menu_btn_probed(ui, tr(k::menu::edit::PASTE), self.start.controls.label(Cmd::Paste));
            crate::widgets::field_probe::note("edit.paste", r);
            if hit {
                self.paste_at_cursor();
                ui.close();
            }
            // ONE BODY with the event menu item (rule 17)
            if ui.button(tr(k::tl::menu::COLLAPSE)).clicked() {
                self.collapse_selection();
                ui.close();
            }
            // THE SAME BODY as the bin’s empty-space menu and a track's right-click menu
            // (rule 17). R.55 put it in File; the owner moved it here (kkt-26.11.01 item 4:
            // "WHY THE HELL LEAVE IT IN FILE?!"). Created at the cursor; the tour step's target
            // outlines itself inside, wherever the menu is drawn.
            ui.separator();
            if crate::gen_ui::generator_item(ui) {
                self.create_generator_by_selection();
                ui.close();
            }
            ui.separator();
            if ui.button(tr(k::menu::edit::REMOVE_UNUSED_SEQS)).clicked() {
                self.remove_unused_seqs();
                ui.close();
            }
            // the edit check (picture-check D3): its list in the Diagnostics window
            let b = ui.button(tr(k::menu::edit::CHECK_EDIT));
            crate::widgets::field_probe::note("menu.edit.check", b.rect);
            if b.clicked() {
                self.edit_check_open = true;
                self.perf.diag_open = true;
                ui.close();
            }
            if ui.button(tr(k::tl::menu::SYNC_AUDIO)).clicked() {
                // one body for both paths (rule 17): the event menu item
                // and the main menu item do exactly the same thing
                self.sync_selected_by_audio();
                ui.close();
            }
            let r = ui.button(tr(k::mc::CREATE));
            crate::widgets::field_probe::note("menu.edit.mc_create", r.rect);
            if r.clicked() {
                // one body for both paths (rule 17): the selection menu's
                // item and the Edit menu's item do exactly the same thing
                self.begin_create_multicam();
                ui.close();
            }
            if Self::menu_btn(ui, tr(k::menu::edit::DELETE), self.start.controls.label(Cmd::Delete)) {
                self.delete_action();
                ui.close();
            }
            // the empty-space item's body and its key (F-TL-015): a person who draws the region
            // with the keyboard finds the cut here, with its key beside it
            let (hit, r) = Self::menu_btn_probed(ui, tr(k::tl::menu::PUNCH_OUT), self.start.controls.label(Cmd::PunchOut));
            crate::widgets::field_probe::note("menu.edit.punch_out", r);
            if hit {
                self.punch_out_action();
                ui.close();
            }
            // the post-edit ripple and close gaps: the event menu's body (rule 17)
            self.ripple_menu_items(ui);
            // The option “trim stretches the animation together with the event”
            // (R.40). It lives in the EDIT menu, not the view: it changes the
            // result of editing, not how it is shown.
            // Off by default — the key stays on its own frame.
            let mut stretch = self.model.project().trim_stretches_auto;
            if ui.checkbox(&mut stretch, tr(k::menu::edit::TRIM_STRETCHES_AUTO)).changed() {
                self.apply(kt_model::Command::SetTrimStretchesAuto { on: stretch });
            }
            ui.separator();
            if Self::menu_btn(ui, tr(k::tl::menu::SPLIT), self.start.controls.label(Cmd::Split)) {
                self.cut_action();
                ui.close();
            }
        });
        crate::widgets::field_probe::note("menu.edit", edit_btn.response.rect);
        ui.ctx().data_mut(|d| d.insert_temp(egui::Id::new(("kt_menu_root", k::menu::edit::TITLE.0)), edit_btn.response.id));
        let view_btn = ui.menu_button(tr(k::menu::view::TITLE), |ui| {
            let detach_label = if self.preview_detached {
                tr(k::menu::view::ATTACH_PREVIEW)
            } else {
                tr(k::menu::view::DETACH_PREVIEW)
            };
            if ui.button(detach_label).clicked() {
                self.preview_detached =
                    crate::app::preview_detached_next(self.preview_detached, true, false);
                ui.close();
            }
            // View keeps only what changes what is viewed: the program's preferences (language,
            // Economy UI, statistics, the update check, FFmpeg, the welcome switch) are in
            // File › Preferences… (welcome-window-and-settings, kkt-26.11.01 item 13)
            ui.separator();
            let r = ui.button(tr(k::menu::view::DIAGNOSTICS));
            crate::widgets::field_probe::note("view.diagnostics", r.rect);
            if r.clicked() {
                self.perf.diag_open = true;
                ui.close();
            }
            if ui.button(tr(k::menu::view::NOTICES)).clicked() {
                self.notices_open = true;
                ui.close();
            }
            // a detached window lost on a screen that is gone comes back from here, as from Preferences (H6)
            ui.separator();
            let r = ui.button(tr(k::menu::view::RESET_WINDOWS));
            crate::widgets::field_probe::note("view.reset_windows", r.rect);
            let r = self.hint(r, tr(k::menu::view::RESET_WINDOWS_HINT));
            if r.clicked() {
                crate::window_shell::reset_places(ui.ctx());
                ui.close();
            }
        });
        crate::widgets::field_probe::note("menu.view", view_btn.response.rect);
        // Help (welcome-window-and-tour): the Guide, the tour, the welcome window, What's new
        let last = ui.menu_button(tr(k::help::TITLE), |ui| {
            let r = ui.button(tr(k::help::GUIDE));
            crate::widgets::field_probe::note("help.guide", r.rect);
            if r.clicked() {
                self.start.guide.open = true;
                self.start.guide.focus = true;
                ui.close();
            }
            let r = ui.button(tr(k::help::TOUR));
            crate::widgets::field_probe::note("help.tour", r.rect);
            if r.clicked() {
                let lesson = crate::lessons::next_step(&self.start.store.tour).map(|(l, _)| l).unwrap_or(1);
                self.start_go(crate::welcome::StartGo::Lesson { lesson, fresh: false });
                ui.close();
            }
            let r = ui.button(tr(k::help::START_OVER));
            crate::widgets::field_probe::note("help.start_over", r.rect);
            let r = self.hint(r, tr(k::lessons::START_OVER_HINT));
            if r.clicked() {
                self.start_go(crate::welcome::StartGo::Lesson { lesson: 1, fresh: true });
                ui.close();
            }
            ui.separator();
            let r = ui.button(tr(k::help::WELCOME));
            crate::widgets::field_probe::note("help.welcome", r.rect);
            if r.clicked() {
                self.open_welcome(ui.ctx(), None, false);
                ui.close();
            }
            let r = ui.button(tr(k::help::WHATS_NEW));
            crate::widgets::field_probe::note("help.whats_new", r.rect);
            if r.clicked() {
                self.open_welcome(ui.ctx(), None, true);
                ui.close();
            }
        });
        crate::widgets::field_probe::note("menu.help", last.response.rect);
        // a window with no place of its own first stands under the menu bar (t4509)
        crate::window_shell::note_menu_bottom(ui.ctx(), last.response.rect.bottom());
        last.response.rect.right()
    }

    /// Draws the three root menus and returns the x of the end of the LAST button.
    fn draw_menus(&mut self, ui: &mut egui::Ui) -> f32 {
        let mut end = ui.min_rect().left();
        egui::MenuBar::new().ui(ui, |ui| {
            end = self.menu_items(ui);
        });
        end
    }

    /// Toolbar button: fixed size, hover hint + status hint.
    fn tb(&mut self, ui: &mut egui::Ui, label: &str, hint: &str) -> bool {
        let r = ui.add_sized([30.0, 26.0], egui::Button::new(label).frame(false));
        self.hint(r, hint).clicked()
    }

    /// A strip button whose hint names the style's key for it.
    fn tb_key(&mut self, ui: &mut egui::Ui, label: &str, hint: crate::i18n::Key, cmd: Cmd) -> bool {
        let r = ui.add_sized([30.0, 26.0], egui::Button::new(label).frame(false));
        self.hint_key(r, hint, cmd).clicked()
    }

    /// The button strip at the BOTTOM of the timeline panel (port: buttons below),
    /// a gradient background over the full width — nothing sticks out.
    pub fn draw_toolbar_strip(&mut self, ui: &mut egui::Ui) {
        let strip = egui::Rect::from_min_size(
            ui.available_rect_before_wrap().min,
            egui::vec2(ui.available_width(), 34.0),
        );
        let painter = ui.painter();
        // flat background + 1px seam (theme round 6 — no gradients)
        painter.rect_filled(strip, 0.0, crate::theme::WINDOW);
        painter.line_segment(
            [strip.left_bottom(), strip.right_bottom()],
            egui::Stroke::new(1.0, crate::theme::SEAM),
        );
        // borderless (item 22 round 6): window drag from the empty zones of the row,
        // double-click = maximise; strictly within the frame of drag_started
        let bg = ui.interact(strip, ui.id().with("titlebar-drag"), egui::Sense::click_and_drag());
        // (the strip had a drag of its own that moved a maximized window without restoring it, T5)
        self.window_drag_from(&bg, ui.ctx());
        let mut child = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(strip.shrink2(egui::vec2(8.0, 2.0)))
                .layout(egui::Layout::left_to_right(egui::Align::Center)),
        );
        ui.advance_cursor_after_rect(strip);
        let ui = &mut child;
        // Groups that do not fit move, whole and from the end, into a "more" menu at the row's
        // right end (windows-fill-their-area: the row needs ~1460 points, and a narrower window cut
        // Render, Search, Diagnostics and Save off with no way to reach them). The widths come from
        // the last frame each group was drawn IN the row; the first frame draws all and measures.
        let gap = ui.spacing().item_spacing.x;
        let avail = ui.max_rect().width();
        let need = |from: usize, to: usize, w: &[f32; TB_GROUPS]| -> f32 { w[from..to].iter().sum() };
        let w = self.tb_group_w;
        let measured = w.iter().all(|x| *x > 0.0);
        let more_w = 30.0 + 2.0 * gap + 6.0;
        let keep = if !measured || need(0, TB_GROUPS, &w) <= avail {
            TB_GROUPS
        } else {
            (TB_KEEP..TB_GROUPS).rev().find(|k| need(0, *k, &w) + more_w <= avail).unwrap_or(TB_KEEP)
        };
        // The wheel moves a row that does not fit sideways (`v26.10` U10): the transport stays, the
        // groups after it slide under it, and the menu holds what is not wholly in view.
        let slide = need(TB_KEEP, TB_GROUPS, &w) - (avail - need(0, TB_KEEP, &w) - more_w);
        if keep == TB_GROUPS {
            self.tb_scroll = 0.0;
        } else if ui.rect_contains_pointer(strip) {
            let d = ui.input_mut(|i| std::mem::take(&mut i.smooth_scroll_delta));
            self.tb_scroll -= d.x + d.y;
        }
        self.tb_scroll = self.tb_scroll.clamp(0.0, slide.max(0.0));
        let mut shown = [false; TB_GROUPS];
        let in_row = if self.tb_scroll > 0.0 { TB_KEEP } else { keep };
        for (g, shown) in shown.iter_mut().enumerate().take(in_row) {
            let x0 = ui.cursor().left();
            if g > 0 {
                ui.separator();
            }
            self.tb_group(ui, g);
            self.tb_group_w[g] = ui.cursor().left() - x0;
            *shown = true;
        }
        if self.tb_scroll > 0.0 {
            let mut view = ui.max_rect();
            view.min.x = ui.cursor().left();
            view.max.x = (ui.max_rect().right() - more_w).max(view.min.x);
            let row = egui::Rect::from_min_size(
                egui::pos2(view.left() - self.tb_scroll, view.top()),
                egui::vec2(need(TB_KEEP, TB_GROUPS, &w), view.height()),
            );
            let mut slid = ui.new_child(
                egui::UiBuilder::new().max_rect(row).layout(egui::Layout::left_to_right(egui::Align::Center)),
            );
            slid.set_clip_rect(view.intersect(ui.clip_rect()));
            let mut x = row.left();
            for g in TB_KEEP..TB_GROUPS {
                let end = x + w[g];
                if end <= view.left() || x >= view.right() {
                    slid.add_space(w[g]);
                } else {
                    slid.separator();
                    self.tb_group(&mut slid, g);
                    shown[g] = x >= view.left() - 0.5 && end <= view.right() + gap;
                }
                x = end;
            }
            tb_fade(ui, view, self.tb_scroll, slide);
            crate::widgets::field_probe::note("tb.slid", view);
            ui.advance_cursor_after_rect(view);
        }
        if keep < TB_GROUPS {
            ui.separator();
            // no frame around the dots, a menu that opens UP over the row, square, and as wide as the
            // window lets it, the groups wrapping into rows (kkt-26.11.29 F11: the hints of the status
            // line lay over a menu that opened down onto them, and a narrow window cut it)
            let btn = ui.add(egui::Button::new(egui::RichText::new(crate::icons::MORE)).frame(false));
            let room = ui.ctx().content_rect().shrink(MORE_MARGIN);
            let body = egui::Popup::menu(&btn)
                .align(egui::RectAlign::TOP_END)
                .align_alternatives(&[egui::RectAlign::TOP_START, egui::RectAlign::TOP])
                .gap(MORE_GAP)
                .frame(egui::Frame::menu(ui.style()).corner_radius(0.0))
                .show(|ui| {
                    ui.set_max_width(room.width() - 2.0 * MORE_MARGIN);
                    ui.horizontal_wrapped(|ui| {
                        for (n, g) in (0..TB_GROUPS).filter(|g| !shown[*g]).enumerate() {
                            if n > 0 {
                                ui.separator();
                            }
                            self.tb_group(ui, g);
                        }
                    });
                    ui.min_rect()
                });
            if let Some(r) = body {
                crate::widgets::field_probe::note("tb.more.menu", r.response.rect);
            }
            crate::widgets::field_probe::note("tb.more", btn.rect);
            self.hint(btn, tr(k::tb::MORE));
        }
    }
}

/// The gap between the row and the menu over it, and the menu's margin to the window's edges.
const MORE_GAP: f32 = 4.0;
const MORE_MARGIN: f32 = 6.0;

impl KtApp {
    /// One group of the bottom row, drawn in the row or in its "more" menu by the same body
    /// (checklist rule 17: one action, one body).
    fn tb_group(&mut self, ui: &mut egui::Ui, g: usize) {
        match g {
            0 => {
                let playing = self.player.transport.is_playing();
                if self.tb_key(
                    ui,
                    if playing { crate::icons::PAUSE } else { crate::icons::PLAY },
                    k::tb::PLAY_PAUSE,
                    Cmd::PlayPause,
                ) {
                    self.on_transport_toggle();
                }
                // Shift here is “drag the region” (like Shift+A/D, item 2 round 16); “to
                // the very start/end” remains on Shift+Home/End
                // Ctrl — one frame, as the arrows (T11, the owner's "Ctrl instead of Shift?")
                for (icon, hint, cmd, forward) in [
                    (crate::icons::SKIP_BACK, k::tb::BACK, Cmd::NavPrev, false),
                    (crate::icons::SKIP_FWD, k::tb::FORWARD, Cmd::NavNext, true),
                ] {
                    if self.tb_key(ui, icon, hint, cmd) {
                        let (ctrl, shift) =
                            ui.input(|i| (i.modifiers.command || i.modifiers.ctrl, i.modifiers.shift));
                        if ctrl && shift {
                            // a frame, dragging the region: the keys' Shift+Ctrl+A/D (F-TL-018, rule 17)
                            self.frame_step_region(forward);
                        } else if ctrl {
                            self.frame_step(forward);
                        } else {
                            self.nav_jump(forward, false, shift);
                        }
                    }
                }
            }
            1 => {
                // ---- timecode and input mask (item 4 round 10, redone item 9 round 11) ----
                // The input is drawn IN THE SAME RECTANGLE and WITH THE SAME FONT as
                // the timecode itself: the width is taken from the full format, so the
                // toolbar layout does not jump when the mask opens (there was a
                // TextEdit of 96 px against 150 px of text). It works during playback too —
                // the player can seek on the fly.
                {
                    let fps = self.model.project().settings.fps;
                    // the DISPLAY position: the raw playhead during play jumps in quanta
                    // of the audio callback (item 12 of the root CLAUDE.md)
                    let live = self.player.video_playhead();
                    let font = egui::FontId::monospace(15.0);
                    let bright = egui::Color32::from_rgb(235, 235, 240);
                    let dim = egui::Color32::from_gray(120);
                    let full = crate::util::format_timecode(live, fps);
                    let size = ui.painter().layout_no_wrap(full.clone(), font.clone(), bright).size()
                        + egui::vec2(6.0, 0.0);
                    let (rect, r) = ui.allocate_exact_size(size, egui::Sense::click());
                    crate::widgets::field_probe::note("tb.timecode", rect);
                    let editing = self.tc_edit.is_some();
                    let r = if editing {
                        self.hint(r, tr(k::tb::TIMECODE_EDIT))
                    } else {
                        self.hint_key(r, k::tb::TIMECODE, Cmd::GotoTimecode)
                    };
                    if crate::clicks::double(&r) && !editing {
                        self.tc_edit = Some(String::new());
                        self.tc_edit_focus = true;
                    }
                    if let Some(input) = self.tc_edit.clone() {
                        if self.tc_edit_focus {
                            r.request_focus();
                            self.tc_edit_focus = false;
                        }
                        // arrows/Tab must not take the focus out of the mask
                        ui.memory_mut(|m| {
                            m.set_focus_lock_filter(
                                r.id,
                                egui::EventFilter {
                                    tab: true,
                                    horizontal_arrows: true,
                                    vertical_arrows: true,
                                    escape: false,
                                },
                            )
                        });
                        // the events are CONSUMED: otherwise the digits and Enter would leak into the hotkeys
                        let mut input = input;
                        let mut apply = false;
                        let mut cancel = false;
                        ui.input_mut(|i| {
                            i.events.retain(|e| match e {
                                egui::Event::Text(t) if t.chars().all(|c| c.is_ascii_digit()) => {
                                    input.push_str(t);
                                    false
                                }
                                // pasting a ready timecode (“1:02:03”) — we parse it
                                // and lay it out into the mask's digit positions
                                egui::Event::Text(t) => match crate::util::parse_timecode(t, fps) {
                                    Some(at) => {
                                        input = crate::util::tick_to_mask(at);
                                        false
                                    }
                                    None => true,
                                },
                                egui::Event::Key { key: egui::Key::Backspace, pressed: true, .. } => {
                                    input.pop();
                                    false
                                }
                                egui::Event::Key { key: egui::Key::Enter, pressed: true, .. } => {
                                    apply = true;
                                    false
                                }
                                egui::Event::Key { key: egui::Key::Escape, pressed: true, .. } => {
                                    cancel = true;
                                    false
                                }
                                _ => true,
                            })
                        });
                        let painter = ui.painter_at(rect);
                        painter.rect_filled(rect, 1.0, egui::Color32::from_rgb(22, 24, 28));
                        painter.line_segment(
                            [
                                egui::pos2(rect.left() + 2.0, rect.bottom() - 1.0),
                                egui::pos2(rect.right() - 2.0, rect.bottom() - 1.0),
                            ],
                            egui::Stroke::new(1.0, crate::theme::ACCENT),
                        );
                        let (live_part, typed_part) = crate::util::mask_text(&input);
                        let mut x = rect.left() + 3.0;
                        for (txt, col) in [(live_part, dim), (typed_part, bright)] {
                            if txt.is_empty() {
                                continue;
                            }
                            let g = painter.layout_no_wrap(txt, font.clone(), col);
                            let w = g.size().x;
                            painter.galley(egui::pos2(x, rect.center().y - g.size().y * 0.5), g, col);
                            x += w;
                        }
                        if apply {
                            let t = crate::util::mask_to_tick(&input, fps);
                            self.player.seek(t);
                            self.pending_reveal = Some(t.0);
                            self.tc_edit = None;
                        } else if cancel || (r.lost_focus() && !r.has_focus()) {
                            self.tc_edit = None;
                        } else {
                            self.tc_edit = Some(input);
                        }
                        // FOCUS MUST RETURN (item 8 round 12): the widget lives each frame with the same id,
                        // so “just close it” is not enough —
                        // egui went on counting it as focused, and
                        // handle_keys is gated by egui_wants_keyboard_input(), and
                        // Ctrl+L fired exactly once, until a mouse click.
                        if self.tc_edit.is_none() {
                            ui.memory_mut(|m| m.surrender_focus(r.id));
                        }
                    } else {
                        ui.painter_at(rect).text(
                            egui::pos2(rect.left() + 3.0, rect.center().y),
                            egui::Align2::LEFT_CENTER,
                            full,
                            font,
                            bright,
                        );
                    }
                }
                self.draw_speed_control(ui);
            }
            2 => {
                if self.tb_key(ui, crate::icons::FLAG, k::tb::MARKER, Cmd::Marker) {
                    self.marker_toggle_at_cursor();
                }
                if self.tb(ui, "+V", tr(k::tb::ADD_VIDEO_LANE)) {
                    self.add_track(ClipKind::Video);
                }
                if self.tb(ui, "+A", tr(k::tb::ADD_AUDIO_LANE)) {
                    self.add_track(ClipKind::Audio);
                }
                // the morpher layer (R.35 item 5): the track is created ON TOP of all —
                // otherwise “everything below” would be empty
                if self.tb(ui, "+M", tr(k::tb::ADD_MORPHER)) {
                    self.add_morph_layer();
                }
                // camera (R.40 item 5): until this round the camera track could not be
                // created or filled with anything, except via RMB on the 34-pixel
                // header of a FOREIGN row — “what is it for?????”
                if self.tb(ui, "+C", tr(k::tb::ADD_CAMERA)) {
                    self.add_camera_layer();
                }
                // a named area from the last selection frame (R.35 item 2)
                if self.tb(ui, crate::icons::AREA_SAVE, tr(k::tb::SAVE_AREA)) {
                    self.save_marked_area();
                }
            }
            3 => {
                if self.tb_key(ui, crate::icons::SCISSORS, k::tb::CUT, Cmd::Split) {
                    self.cut_action();
                }
                if self.tb_key(ui, crate::icons::COPY, k::tb::COPY, Cmd::Copy) {
                    self.copy_selection();
                }
                if self.tb_key(ui, crate::icons::CLIPBOARD, k::tb::PASTE, Cmd::Paste) {
                    self.paste_at_cursor();
                }
                if self.tb_key(ui, crate::icons::TRASH, k::tb::DELETE, Cmd::Delete) {
                    self.delete_action();
                }
                self.ripple_mode_button(ui);
                if self.tb(ui, crate::icons::TRIM_START, tr(k::tb::TRIM_START)) {
                    self.trim_selected_start_to_cursor();
                }
                if self.tb(ui, crate::icons::TRIM_END, tr(k::tb::TRIM_END)) {
                    self.trim_selected_end_to_cursor();
                }
                if self.tb(ui, crate::icons::LANE_UP, tr(k::tb::LANE_UP)) {
                    self.move_selected_lane(-1);
                }
                if self.tb(ui, crate::icons::LANE_DOWN, tr(k::tb::LANE_DOWN)) {
                    self.move_selected_lane(1);
                }
            }
            4 => {
                let r = ui.add_sized([30.0, 26.0], egui::Button::new(crate::icons::MINUS).frame(false));
                if r.hovered() {
                    self.hover_hint = Some(match self.start.controls.choice.wheel.zoom_prefix() {
                        Some(prefix) => crate::tf!(k::tb::ZOOM_OUT, prefix),
                        None => tr(k::controls::cmd::ZOOM_OUT).to_string(),
                    });
                }
                if r.clicked() {
                    self.zoom_at_playhead(1.25);
                }
                if self.tb(ui, crate::icons::PLUS, tr(k::tb::ZOOM_IN)) {
                    self.zoom_at_playhead(0.8);
                }
            }
            5 => {
                if self.tb_key(ui, crate::icons::REGION_IN, k::tb::REGION_IN, Cmd::RegionIn) {
                    self.set_region_edge_from_cursor(true);
                }
                if self.tb_key(ui, crate::icons::REGION_OUT, k::tb::REGION_OUT, Cmd::RegionOut) {
                    self.set_region_edge_from_cursor(false);
                }
                if self.tb(ui, crate::icons::CLEAR, tr(k::tb::REGION_CLEAR)) {
                    self.clear_region();
                }
                // the selection tool mode (R.33 item 7, “as in Vegas —
                // toggle button”): in it an ordinary drag over empty space draws a frame
                // instead of a region. Ctrl+drag draws it without the mode too.
                let sel_tool = self.sel_tool;
                let r = ui.add_sized(
                    [30.0, 26.0],
                    egui::Button::selectable(sel_tool, egui::RichText::new(crate::icons::SELECTION)),
                );
                crate::widgets::field_probe::note("tb.select_tool", r.rect);
                if self.hint(r, tr(k::tb::SELECT_TOOL)).clicked() {
                    self.sel_tool = !sel_tool;
                }
                // three states (item 3 round 11): off / on with a region /
                // ARMED without a region (Esc removed the region, the intent stayed) —
                // a muted icon, the hint explains what is missing
                let (loop_on, has_region) = {
                    let p = self.model.project();
                    (p.loop_enabled, p.region.is_some())
                };
                let armed = loop_on && !has_region;
                let label = if armed {
                    egui::RichText::new(crate::icons::LOOP).color(egui::Color32::from_gray(120))
                } else {
                    egui::RichText::new(crate::icons::LOOP)
                };
                let hint = if armed { k::tb::LOOP_ARMED } else { k::tb::LOOP };
                let r = ui.add_sized([30.0, 26.0], egui::Button::selectable(loop_on, label));
                crate::widgets::lesson_mark::control(ui, "tb.loop", &r);
                if self.hint_key(r, hint, Cmd::Loop).clicked() {
                    self.toggle_loop();
                }
            }
            6 => {
                if self.tb_key(ui, crate::icons::UNDO, k::tb::UNDO, Cmd::Undo) {
                    self.undo();
                }
                if self.tb_key(ui, crate::icons::REDO, k::tb::REDO, Cmd::Redo) {
                    self.redo();
                }
            }
            7 => {
                let r = ui.add_sized([30.0, 26.0], egui::Button::new(crate::icons::RENDER).frame(false));
                crate::widgets::lesson_mark::control(ui, "tb.render", &r);
                if self.hint(r, tr(k::tb::RENDER)).clicked() {
                    self.start_render();
                }
                if self.tb_key(ui, crate::icons::SEARCH, k::tb::SEARCH, Cmd::Find) {
                    self.search_open = true;
                    self.search_focus = true;
                }
                // the gauge button publishes its rectangle: the README screenshots
                // (src/scripts/live/readme_shots.py) open the diagnostics through it
                let diag = ui.add_sized([30.0, 26.0], egui::Button::new(crate::icons::GAUGE).frame(false));
                crate::widgets::field_probe::note("tb.diag", diag.rect);
                if self.hint(diag, tr(k::tb::DIAG)).clicked() {
                    self.perf.diag_open = true;
                }
                // item 6 round 10: “●” is in none of the Proportional family fonts —
                // a placeholder square was drawn. The asterisk is present everywhere.
                let save_label = if self.dirty_content {
                    format!("{} *", crate::icons::SAVE)
                } else {
                    crate::icons::SAVE.to_string()
                };
                if self.tb_key(ui, &save_label, k::tb::SAVE, Cmd::Save) {
                    self.save();
                }
            }
            _ => {}
        }
    }
}
