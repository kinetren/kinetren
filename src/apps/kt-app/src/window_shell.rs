//! The window shell (shared-window-shell): EVERY window of the program is built here.
//!
//! Each of the twenty-three windows used to build its own `egui::Window`, and each drifted a
//! little: seven kept egui's collapse arrow by default, four kept a window-level scroll (the
//! morpher window widened by one physical pixel per frame at the owner's zoom 1.1 — kkt item 2),
//! six did not react to Esc (the camera window — ktprompts 26.10.18 item 6). The owner: "I asked
//! that all widgets and windows reuse code and have the widest behaviour".
//!
//! A window site declares only its KIND and, where the kind allows it, its size and place; the
//! shell sets the rest:
//!
//! * the title cross — for tool windows and dialogs, never for progress;
//! * no collapsing, ever (nobody chose the arrow; a folded window still covers the timeline);
//! * NO window-level scroll: the body scrolls in `widgets::window_body` (R.66/R.67 — one scroll
//!   per window); a scroll of the window itself is the width ratchet of kkt item 2;
//! * EVERY window is resizable and its body fills it (windows-fill-their-area, kkt-26.11.01
//!   item 12: "you look through a needle's eye on a big window … and so everywhere"): a site gives
//!   its size and minimum, or takes its kind's; a window opened per object remembers the size its
//!   FAMILY was last given (`remember`), a single window keeps egui's persisted resize state;
//! * Esc: the window ON TOP for the person closes, one per press (`escape_action` picks it
//!   from the list of the previous frame, `arm_esc` hands it back, `show` reports it). The
//!   cross and Esc come back to the site as the same `Closed`, so they take one path.
//!
//! The guard is t921: `egui::Window::new`, `Modal::new`, `.vscroll(`, `.hscroll(` and
//! `.collapsible(` stand in this file and nowhere else.
//!
//! **A window may stand outside the main window** (detached-windows; the owner, v26.10 line 65: "outside the
//! main window, with no loss of performance and with exactly the same style"). A site opts in with
//! `detachable("<registry id>")`; detached, the shell registers a DEFERRED viewport, which is painted only when
//! it asks (its input, or `request_repaint_of` when the window's stamp moved), never with the main window's
//! frames. Its callback is the app's `Host`: it locks the app and runs the window sites in a CHILD PASS, where
//! every `show` but the target's returns at once and the target's draws its title row and body in the OS window
//! (design D1, D2). An immediate viewport was painted with every frame of its parent (design rev 2).

use eframe::egui;

/// What a window is, and so what its cross and Esc mean.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    /// A tool window (effects, morpher, camera, lists): the cross and Esc close it and KEEP
    /// its edits — they are already in the model, the session is one undo step.
    Tool,
    /// A dialog: the cross and Esc take the action that loses nothing (Cancel, No, Later).
    Dialog,
    /// A progress window: no cross, and Esc does not touch it — a job of minutes must not die
    /// from a key meant for something else. The reason is written in words (≥ 25 characters).
    Progress { why: &'static str },
}

impl Kind {
    fn has_cross(self) -> bool {
        !matches!(self, Kind::Progress { .. })
    }

    fn takes_esc(self) -> bool {
        !matches!(self, Kind::Progress { .. })
    }

    /// The width and the minimum size of a window whose site gives none; its height fits its
    /// content when it first appears (see `show`), and the person can pull it larger after.
    fn default_size(self) -> (f32, egui::Vec2) {
        match self {
            Kind::Tool => (520.0, egui::vec2(360.0, 200.0)),
            Kind::Dialog | Kind::Progress { .. } => (420.0, egui::vec2(280.0, 60.0)),
        }
    }
}

/// Where a window family's last size lives (persisted egui memory: eframe writes it to `app.ron`).
fn family_id(family: &'static str) -> egui::Id {
    egui::Id::new(("kt_win_size", family))
}

/// How the window was closed this frame. The cross and Esc are ONE path at the site: both
/// arrive here, and the site runs the action of its kind (close and keep, or cancel).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Closed {
    Cross,
    Esc,
}

/// The result of one `show`: how the window was closed (if it was) and its response (the frame
/// rectangle). The body talks to its site through the variables it captures, as before.
pub(crate) struct Shown {
    pub closed: Option<Closed>,
    pub response: Option<egui::Response>,
}

impl Shown {
    pub fn closed(&self) -> bool {
        self.closed.is_some()
    }
}

/// A window under construction: the id and the title, its kind, and the size and place the
/// site may give. Everything else is the shell's.
pub(crate) struct Shell {
    id: egui::Id,
    title: egui::WidgetText,
    kind: Kind,
    default_size: Option<egui::Vec2>,
    min_size: Option<egui::Vec2>,
    default_width: Option<f32>,
    anchor: Option<(egui::Align2, egui::Vec2)>,
    default_pos: Option<egui::Pos2>,
    probe: Option<&'static str>,
    refit: Option<u64>,
    family: Option<&'static str>,
    detach: Option<&'static str>,
    stamp: u64,
}

impl Shell {
    pub fn new(id: egui::Id, title: impl Into<egui::WidgetText>, kind: Kind) -> Self {
        if let Kind::Progress { why } = kind {
            debug_assert!(why.chars().count() >= 25, "a progress window says why Esc does not touch it");
        }
        Shell {
            id,
            title: title.into(),
            kind,
            default_size: None,
            min_size: None,
            default_width: None,
            anchor: None,
            default_pos: None,
            probe: None,
            refit: None,
            family: None,
            detach: None,
            stamp: 0,
        }
    }

    /// The window may stand outside the main window (detached-windows D1). The key is its row in the
    /// `WINDOWS` registry; whether it is out, its size and place are kept per machine under it.
    pub fn detachable(mut self, key: &'static str) -> Self {
        self.detach = Some(key);
        self
    }

    /// What moves in the window by itself (a sample counter, a meter, a progress): a detached window is
    /// repainted when it or the app's stamp changes, never by the main window's frames (D2).
    pub fn stamp(mut self, n: u64) -> Self {
        self.stamp = n;
        self
    }

    /// The window's default size and the minimum the person can shrink it to. Every window is
    /// resizable; a site without a size takes its kind's width and fits its content's height.
    pub fn size(mut self, default: [f32; 2], min: [f32; 2]) -> Self {
        self.default_size = Some(default.into());
        self.min_size = Some(min.into());
        self
    }

    pub fn default_size(mut self, size: [f32; 2]) -> Self {
        self.default_size = Some(size.into());
        self
    }

    /// The default width and the minimum size; the height fits the content when it first appears.
    /// The minimum height stays UNDER the content's, or the window would open fitted and then
    /// jump to its minimum.
    pub fn width(mut self, w: f32, min: [f32; 2]) -> Self {
        self.default_width = Some(w);
        self.min_size = Some(min.into());
        self
    }

    /// A window opened per object (an event's effects, a morpher, a transition…) opens at the
    /// size its FAMILY was last given: egui keeps a size per window id, and these ids are per
    /// object, so without this every new event's window came back small (design D3).
    pub fn remember(mut self, family: &'static str) -> Self {
        self.family = Some(family);
        self
    }

    pub fn anchor(mut self, align: egui::Align2, offset: impl Into<egui::Vec2>) -> Self {
        self.anchor = Some((align, offset.into()));
        self
    }

    pub fn default_pos(mut self, pos: egui::Pos2) -> Self {
        self.default_pos = Some(pos);
        self
    }

    /// The window fits its content again when `key` changes: a window whose lines come and go (a progress that gains a
    /// line saying what holds it) kept the size of an earlier opening, and a new line went into its scroll unseen
    /// (spec-features' B2 of program-loudness-levels). It only grows: a fitted window keeps its size after.
    pub fn refit_on(mut self, key: u64) -> Self {
        self.refit = Some(key);
        self
    }

    /// The name under which the window's frame is published to live scenarios (R.27).
    pub fn probe(mut self, name: &'static str) -> Self {
        self.probe = Some(name);
        self
    }

    pub fn show<R>(self, ctx: &egui::Context, body: impl FnOnce(&mut egui::Ui) -> R) -> Shown {
        let id = self.id;
        let kind = self.kind;
        // a child pass draws ONE window, in its OS window; every other site returns untouched
        if let Some(target) = CHILD.get() {
            if target != id {
                return Shown { closed: None, response: None };
            }
            return self.show_outside(ctx, body);
        }
        // out or in is the WINDOW's (spec-features' B1: one effects window dragged out pulled its whole family out); a
        // window of the family with no state of its own yet opens where the family's last one stood
        let out = self.detach.is_some_and(|k| window_out(ctx, id).unwrap_or_else(|| placement(ctx, k).on));
        if out && let Some(host) = host(ctx) {
            return self.register_outside(ctx, host);
        }
        let family = self.family.map(family_id);
        let remembered = family.and_then(|f| ctx.data_mut(|d| d.get_persisted::<egui::Vec2>(f)));
        let (kind_default, kind_min) = kind.default_size();
        let min_size = self.min_size.unwrap_or(kind_min);
        // A window whose site gives no height FITS its content when it first appears: its
        // default height is the minimum, and for a few frames the body is content-sized (egui
        // raises a resizable window to its content). From then on the body fills whatever size
        // the window has — the person's (design D2). A window egui already knows (its area state
        // lives in memory, persisted across runs) or whose family has a size does not refit.
        let fresh = egui::AreaState::load(ctx, id).is_none() && remembered.is_none();
        // counted in FRAMES, not passes: egui's sizing pass asks for a discard, so one frame can
        // run the window twice, and a pass count ended the fit before the window had its size
        let fit_id = id.with("kt_fit");
        let frame = ctx.cumulative_frame_nr();
        if fresh && self.default_size.is_none() {
            ctx.data_mut(|d| d.insert_temp(fit_id, frame));
        }
        if let Some(key) = self.refit {
            let was = ctx.data_mut(|d| d.get_temp::<u64>(id.with("kt_refit")));
            ctx.data_mut(|d| d.insert_temp(id.with("kt_refit"), key));
            if was.is_some_and(|w| w != key) {
                ctx.data_mut(|d| d.insert_temp(fit_id, frame));
            }
        }
        let fitting = ctx
            .data(|d| d.get_temp::<u64>(fit_id))
            .is_some_and(|first| frame < first + FIT_FRAMES);
        // the frame this window was first drawn in this run: its first frame is egui's sizing
        // pass, whose content size must not overwrite the family's remembered size
        let seen = ctx.data_mut(|d| *d.get_temp_mut_or_insert_with(id.with("kt_seen"), || frame));
        let settled = frame >= seen + 2;
        let default_size = remembered.or(self.default_size).unwrap_or_else(|| {
            egui::vec2(self.default_width.unwrap_or(kind_default), min_size.y)
        });
        let opened = ctx.data_mut(|d| {
            let f = d.get_temp_mut_or_default::<Frame>(key());
            if f.open.iter().any(|(o, _)| *o == id) {
                return None;
            }
            let title = self.title.text().to_string();
            f.open.push((id, title.clone()));
            Some(title)
        });
        if let Some(t) = opened {
            crate::tele_journal::record(crate::tele_journal::Kind::Act, &format!("window opened: {t}"));
            // the frame it appeared THIS time (Esc weighs a newer region against it, item 36)
            ctx.data_mut(|d| d.insert_temp(id.with("kt_opened"), frame));
        }
        let mut open = true;
        let title_h = title_height(ctx);
        // a long title is cut before the detach button, not under it
        let gap = egui::Atom::custom(id.with("kt_detach_gap"), egui::vec2(if out { title_h } else { 0.0 }, 0.0));
        let mut w = egui::Window::new((self.title, gap))
            .id(id)
            .collapsible(false)
            .resizable(true)
            .default_size(default_size)
            .min_size(min_size);
        if kind.has_cross() {
            w = w.open(&mut open);
        }
        // an anchor is where the window FIRST appears, never a pin: egui's `anchor` fixes a window in place, and the
        // render settings window could not be moved off the compliance markers it lists (the owner's H15; checklist
        // item 30, t3904)
        // a window placed by its bottom edge grows UP as it fits (egui keeps its pivot): its body may fit up to the
        // screen's top, not only down to the bottom edge it already stands on (spec-features' B2: the analysis
        // window's body fitted to nothing, its bar unseen)
        let grows_up = self.anchor.is_some_and(|(a, _)| a.y() == egui::Align::Max);
        if let Some((a, o)) = self.anchor {
            let screen = ctx.content_rect();
            w = w.pivot(a).default_pos(a.pos_in_rect(&screen) + o);
        }
        if let Some(p) = self.default_pos {
            w = w.default_pos(p);
        } else if self.anchor.is_none() && egui::AreaState::load(ctx, id).is_none() {
            // a window the site gives no place stood at the screen's top-left, over File/Edit/View/Help: egui places it
            // (beside the windows already open) in a screen that starts under the menu bar, for its first frame only —
            // after it the window goes anywhere (spec-features' B1 of program-loudness-levels, checklist 15 and 30, t4509)
            let mut screen = ctx.content_rect();
            let below = ctx.data(|d| d.get_temp::<f32>(menu_bottom_id())).unwrap_or(screen.top() + 24.0);
            screen.min.y = screen.min.y.max(below - 8.0);
            w = w.constrain_to(screen);
        }
        let r = w.show(ctx, |ui| {
            FITTING.set(fitting);
            GROWS_UP.set(grows_up);
            let r = body(ui);
            FITTING.set(false);
            GROWS_UP.set(false);
            crate::widgets::fill_probe::measure_tail(ui);
            r
        });
        // The family keeps the OUTER size (egui's `default_size` is the outer footprint, read from
        // the area's state: the show's response keeps the first frame's). It is written when THIS
        // window's size changed — the person resized it: two windows of one family open at once
        // must not overwrite each other every frame.
        if let (Some(f), Some(area)) = (family, egui::AreaState::load(ctx, id))
            && r.is_some()
            && settled
        {
            let size = area.rect().size().round();
            let changed = ctx.data_mut(|d| {
                let last = d.get_temp_mut_or_insert_with(id.with("kt_size"), || size);
                std::mem::replace(last, size) != size
            });
            let kept = ctx.data_mut(|d| d.get_persisted::<egui::Vec2>(f));
            if changed || kept.is_none() {
                ctx.data_mut(|d| d.insert_persisted(f, size));
            }
        }
        // a window dragged by its title out of the main window stands outside from then on (the owner, H3: "you drag the
        // window outside the main one - so it is already dragged out, that is it"): the pointer leaving the main window while
        // the title is held detaches it under the pointer. No button does it.
        if let (Some(key), Some(r)) = (self.detach, r.as_ref())
            && !out
        {
            // egui moves a window by its area's "move" widget, or by the title row in its title-bar drag mode
            let held = ctx.dragged_id().is_some_and(|d| d == id.with("move") || d == id.with("__title_click"));
            let at = ctx.input(|i| i.pointer.latest_pos());
            if held && let Some(at) = at && !ctx.content_rect().shrink(1.0).contains(at) {
                let origin = ctx.input(|i| i.viewport().inner_rect).map(|v| v.min.to_vec2()).unwrap_or_default();
                let rect = r.response.rect;
                // the window under the pointer, held where its title was taken
                let grab = ctx.input(|i| i.pointer.press_origin()).map(|p| p - rect.min).unwrap_or(egui::vec2(rect.width() / 2.0, title_h / 2.0));
                let monitor = main_monitor(ctx);
                let pos: [f32; 2] = fit_on_monitor(at + origin, grab, rect.size(), monitor).into();
                set_placement(ctx, key, |p| {
                    p.on = true;
                    p.size = Some(rect.size().into());
                    p.pos = Some(pos);
                });
                set_window_place(ctx, id, true, Some(pos), Some(rect.size().into()));
                ctx.stop_dragging();
                crate::tele_journal::record(crate::tele_journal::Kind::Act, &format!("window detached: {key}"));
                ctx.request_repaint();
            }
        }
        // with no OS window to stand in (the harness), a window that is out stays inside with its dock button
        if let (Some(key), Some(r)) = (self.detach, r.as_ref())
            && out
        {
            let frame = egui::Frame::window(&ctx.global_style());
            let m = frame.inner_margin;
            let cross = if kind.has_cross() { title_h + ctx.global_style().spacing.item_spacing.x } else { 0.0 };
            let min = egui::pos2(r.response.rect.right() - m.right as f32 - cross - title_h, r.response.rect.top() + m.top as f32);
            let mut ui = egui::Ui::new(
                ctx.clone(),
                id.with("kt_detach_btn"),
                egui::UiBuilder::new().layer_id(r.response.layer_id).max_rect(egui::Rect::from_min_size(min, egui::vec2(title_h, title_h))),
            );
            if dock_button(&mut ui, title_h) {
                set_placement(ctx, key, |p| p.on = false);
                let (_, pos, size) = window_state(ctx, id);
                set_window_place(ctx, id, false, pos, size);
                ctx.request_repaint();
            }
        }
        // a window shown inside keeps "inside" as its own state: a sibling dragged out later does not pull it out
        if self.detach.is_some() && !out && window_out(ctx, id).is_none() {
            set_window_place(ctx, id, false, None, None);
        }
        let esc = take_armed(ctx, id);
        let response = r.map(|r| {
            // a window told to close this frame is not what the NEXT frame's Esc closes (found-defects
            // 905): still listed, it took a second press that came one frame later
            record(ctx, id, r.response.layer_id, kind.takes_esc() && !esc && open);
            if let Some(p) = self.probe {
                crate::widgets::field_probe::note(p, r.response.rect);
            }
            r.response
        });
        let closed = if esc && kind.takes_esc() {
            Some(Closed::Esc)
        } else if !open {
            Some(Closed::Cross)
        } else {
            None
        };
        Shown { closed, response }
    }
}

/// A modal window (the recovery offer, a question): it has no cross, and Esc gives its safe
/// answer — the site maps `Closed::Esc` to Later / Cancel.
pub(crate) fn modal<R>(
    ctx: &egui::Context,
    id: egui::Id,
    body: impl FnOnce(&mut egui::Ui) -> R,
) -> Shown {
    // a question stays over the main window: a detached window's pass never draws it (Q66 a)
    if in_child_pass() {
        return Shown { closed: None, response: None };
    }
    // and no window kept on top covers it
    let frame = ctx.cumulative_frame_nr();
    ctx.data_mut(|d| d.insert_temp(question_id(), frame));
    // a modal cannot be resized: its body must not fill (it would take the whole screen) —
    // `window_body` reads this flag and keeps the content-sized, screen-capped body
    let r = egui::Modal::new(id).show(ctx, |ui| {
        IN_MODAL.set(true);
        let r = body(ui);
        IN_MODAL.set(false);
        r
    });
    let esc = take_armed(ctx, id);
    record(ctx, id, r.response.layer_id, !esc);
    Shown {
        closed: esc.then_some(Closed::Esc),
        response: Some(r.response),
    }
}

/// How many frames a fresh window's body stays content-sized: the first frame of a window is
/// egui's invisible sizing pass, the second raises the window to the content. Content that
/// arrives later (a poster, a section filled in the background) goes into the scroll, it does not
/// stretch an open window under the person's hand (t918).
const FIT_FRAMES: u64 = 2;


impl Shell {
    /// The main pass of a detached window: register its OS window (it runs nothing here) and ask it a repaint
    /// only when its stamp moved (D2). What its child pass decided (closed) is handed back here.
    fn register_outside(self, ctx: &egui::Context, host: Host) -> Shown {
        let id = self.id;
        let p = placement(ctx, self.detach.unwrap_or_default());
        let (kind_default, kind_min) = self.kind.default_size();
        let min = self.min_size.unwrap_or(kind_min);
        // each window keeps its own place (H7: a second effects window opened over the first, and the family's one
        // place made the two follow each other); a new window of the family opens a step below the last one
        let (_, mine_pos, mine_size) = window_state(ctx, id);
        let site = self.detach.unwrap_or_default();
        let frame = ctx.cumulative_frame_nr();
        let nth = ctx.data_mut(|d| {
            let c = d.get_temp_mut_or_insert_with(egui::Id::new(("kt_out_count", site)), || (frame, 0u32));
            if c.0 != frame {
                *c = (frame, 0);
            }
            c.1 += 1;
            c.1 - 1
        });
        let pos = mine_pos.or_else(|| p.pos.map(|q| [q[0] + 32.0 * nth as f32, q[1] + 32.0 * nth as f32]));
        if mine_pos.is_none() && pos.is_some() {
            set_window_place(ctx, id, true, pos, mine_size.or(p.size));
        }
        let size = mine_size.or(p.size).map(egui::Vec2::from).or(self.default_size).unwrap_or(egui::vec2(self.default_width.unwrap_or(kind_default), min.y.max(240.0)));
        let mut b = egui::ViewportBuilder::default()
            .with_title(self.title.text())
            .with_app_id(crate::app::APP_ID)
            .with_decorations(false)
            .with_resizable(true)
            .with_inner_size(size)
            .with_min_inner_size(min);
        if let Some(pos) = pos {
            b = b.with_position(egui::Pos2::from(pos));
        }
        // a tool window is OWNED by the program: above the main window while one of the program's windows has the
        // focus (a click on the main window raised it over the detached one, which a single screen then hid), and an
        // ordinary window when the person is in another program. egui gives no owner, so the level stands for it
        let ours = ctx.input(|i| i.raw.viewports.values().any(|v| v.focused == Some(true)));
        // a question over the main window (save on close, a name) is never covered by a window kept on top
        let asking = ctx.data(|d| d.get_temp::<u64>(question_id())).is_some_and(|f| f + 1 >= ctx.cumulative_frame_nr());
        b = b.with_window_level(if ours && !asking { egui::WindowLevel::AlwaysOnTop } else { egui::WindowLevel::Normal });
        let vid = viewport_of(id);
        #[cfg(test)]
        let embedded = TESTING_HOST.get();
        #[cfg(not(test))]
        let embedded = false;
        if !embedded {
            ctx.show_viewport_deferred(vid, b, move |ui, _| host(ui, id, site));
        }
        // the journal knows the window as open, in or out
        ctx.data_mut(|d| {
            let f = d.get_temp_mut_or_default::<Frame>(key());
            if !f.open.iter().any(|(o, _)| *o == id) {
                f.open.push((id, self.title.text().to_string()));
            }
            f.shown.push((id, egui::LayerId::background(), false));
        });
        let mut stamp = ctx.data(|d| d.get_temp::<u64>(stamp_id())).unwrap_or(0) ^ self.stamp.rotate_left(17);
        // a window whose last pass drew the playhead (an automation graph) follows it, as it does inside
        if ctx.data(|d| d.get_temp::<bool>(id.with("kt_out_time"))).unwrap_or(false) {
            stamp ^= ctx.data(|d| d.get_temp::<u64>(time_id())).unwrap_or(0).rotate_left(41);
        }
        let moved = ctx.data_mut(|d| {
            let last = d.get_temp_mut_or_insert_with(id.with("kt_out_stamp"), || !stamp);
            std::mem::replace(last, stamp) != stamp
        });
        if moved {
            OUT_ASKS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            ctx.request_repaint_of(vid);
        }
        // its cross and Esc are seen by its own pass, where the site closes it
        Shown { closed: None, response: None }
    }

    /// The child pass of the target: the title row (title, dock, cross) and the body in the whole OS window,
    /// drawn in the window's own frame. Its title row drags the window, its edges resize it.
    fn show_outside<R>(self, ctx: &egui::Context, body: impl FnOnce(&mut egui::Ui) -> R) -> Shown {
        let id = self.id;
        let key = self.detach.unwrap_or_default();
        let screen = ctx.content_rect();
        let mut closed = None;
        // the edges resize the window (no decorations): corners wider than edges, as the main window's
        let pos = ctx.input(|i| i.pointer.hover_pos());
        // the title row's buttons stand in the top-right corner zone: a press there is the cross's or the dock's, never a
        // resize (spec-features' B3, checklist 15)
        let title_h = title_height(ctx);
        let frame = egui::Frame::window(&ctx.global_style()).corner_radius(0).shadow(egui::epaint::Shadow::NONE);
        let buttons = egui::Rect::from_min_max(
            egui::pos2(screen.right() - frame.total_margin().right - 2.0 * (title_h + ctx.global_style().spacing.item_spacing.x) - 2.0, screen.top()),
            egui::pos2(screen.right(), screen.top() + frame.total_margin().top + title_h + 2.0),
        );
        let zone = pos.filter(|p| !buttons.contains(*p)).and_then(|p| crate::app::resize_zone(screen, p, 5.0, 12.0));
        if let Some(dir) = zone {
            ctx.set_cursor_icon(crate::app::resize_cursor(dir));
            if ctx.input(|i| i.pointer.primary_pressed()) {
                ctx.send_viewport_cmd(egui::ViewportCommand::BeginResize(dir));
                crate::app::KtApp::release_pointer_after_wm_grab(ctx);
            }
        }
        // where the person put it: kept per machine (on Wayland the system gives no place: only the size)
        let (outer, inner) = ctx.input(|i| (i.viewport().outer_rect, i.viewport().inner_rect));
        let place = outer.map(|r| <[f32; 2]>::from(r.min));
        let size = inner.map(|r| <[f32; 2]>::from(r.size()));
        // the place and size of a window that IS out: a pass that runs after a dock or a reset (the OS window lives until
        // the next main pass) must not write it back out — it did, and the window came back outside, passing for ever
        let (now, was_pos, was_size) = window_state(ctx, id);
        if now == Some(true) && ((place.is_some() && place != was_pos) || (size.is_some() && size != was_size)) {
            set_window_place(ctx, id, true, place.or(was_pos), size.or(was_size));
            // the family's next window opens where the person last put one
            set_placement(ctx, key, |p| {
                p.pos = place.or(p.pos);
                p.size = size.or(p.size);
            });
        }
        // it stands anywhere, over the main window too (H2: a drop over the main window docked it, and the first drag
        // by the title read the window's place before the system had moved it): only its dock button brings it back
        let mut dock = false;
        let esc = ctx.input(|i| i.key_pressed(egui::Key::Escape));
        if esc && self.kind.takes_esc() {
            closed = Some(Closed::Esc);
        }
        if ctx.input(|i| i.viewport().close_requested()) {
            if self.kind.has_cross() {
                closed = closed.or(Some(Closed::Cross));
            } else {
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            }
        }
        let r = egui::Area::new(id.with("kt_out"))
            .fixed_pos(screen.min)
            .order(egui::Order::Background)
            // a pass runs only on the window's own news: an area fading in again at each one dimmed what it drew
            .fade_in(false)
            .constrain(false)
            .show(ctx, |ui| {
                // the window's frame painted over the whole OS window, and the content laid out inside it at its own
                // size: a content stretched to the window made the body's reserve for the buttons below it (measured
                // the pass before, `fill_probe::tail`) the distance to the window's bottom, so it swung from pass to
                // pass and the buttons slid past the edge and back (H5)
                let content = screen - frame.total_margin();
                ui.painter().add(frame.paint(content));
                ui.scope_builder(egui::UiBuilder::new().max_rect(content), |ui| {
                    // the title row: the same heading, fill and buttons as the inner window's
                    let row = ui.horizontal(|ui| {
                        ui.set_min_height(title_h);
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if self.kind.has_cross() && close_button(ui, title_h) {
                                closed = closed.or(Some(Closed::Cross));
                            }
                            if dock_button(ui, title_h) {
                                dock = true;
                            }
                            // the title centred over the window, as egui's title row has it inside
                            ui.centered_and_justified(|ui| {
                                ui.add(egui::Label::new(self.title.clone().heading()).truncate().selectable(false));
                            });
                        });
                    });
                    // the title row drags the window, but not over its buttons: a widget registered later wins the hit
                    let buttons = 2.0 * (title_h + ui.spacing().item_spacing.x);
                    let free = row.response.rect.with_max_x(row.response.rect.right() - buttons);
                    let grab = ui.interact(free, id.with("kt_out_title"), egui::Sense::click_and_drag());
                    if grab.drag_started() && zone.is_none() {
                        ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
                        crate::app::KtApp::release_pointer_after_wm_grab(ctx);
                    }
                    ui.separator();
                    SHOWS_TIME.set(false);
                    let r = body(ui);
                    let time = SHOWS_TIME.take();
                    ctx.data_mut(|d| d.insert_temp(id.with("kt_out_time"), time));
                    crate::widgets::fill_probe::measure_tail(ui);
                    r
                })
                .inner
            });
        if let Some(p) = self.probe {
            crate::widgets::field_probe::note(p, r.response.rect);
        }
        crate::widgets::field_probe::note(&format!("out.{key}"), screen);
        if dock {
            set_placement(ctx, key, |p| p.on = false);
            set_window_place(ctx, id, false, place, size);
            crate::tele_journal::record(crate::tele_journal::Kind::Act, &format!("window docked: {key}"));
            CHILD_NEWS.set(true);
        }
        if closed.is_some() {
            CHILD_NEWS.set(true);
        }
        Shown { closed, response: Some(r.response) }
    }
}

/// The dock button of a window that stands outside, at the title row's height.
fn dock_button(ui: &mut egui::Ui, h: f32) -> bool {
    use crate::i18n::{k, tr};
    let r = ui.add_sized([h, h], egui::Button::new(crate::icons::DOCK).frame(false));
    if r.hovered() {
        crate::widgets::hint_sink::put(tr(k::win::DOCK));
    }
    crate::widgets::field_probe::note("win.dock", r.rect);
    r.clicked()
}

/// The cross of the detached title row: egui's own is private to `Window`, this one paints the same X.
fn close_button(ui: &mut egui::Ui, h: f32) -> bool {
    let size = ui.spacing().icon_width;
    let (rect, r) = ui.allocate_exact_size(egui::vec2(h, h), egui::Sense::click());
    let rect = egui::Rect::from_center_size(rect.center(), egui::vec2(size, size));
    let stroke = ui.style().interact(&r).fg_stroke;
    let p = ui.painter();
    p.line_segment([rect.left_top(), rect.right_bottom()], stroke);
    p.line_segment([rect.right_top(), rect.left_bottom()], stroke);
    crate::widgets::field_probe::note("win.out_close", r.rect);
    r.clicked()
}

fn title_height(ctx: &egui::Context) -> f32 {
    let style = ctx.global_style();
    ctx.fonts_mut(|f| f.row_height(&egui::TextStyle::Heading.resolve(&style)))
}

/// The OS window of a detached window.
pub(crate) fn viewport_of(id: egui::Id) -> egui::ViewportId {
    egui::ViewportId(id.with("kt_detached"))
}

/// Where a detachable window stands, kept per machine in egui's persisted memory (eframe writes it to `app.ron`
/// beside the windows' sizes), never in the project (D4).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Placement {
    pub on: bool,
    /// The OS window's outer top-left, in points of the screen; none on Wayland, where the system places it.
    pub pos: Option<[f32; 2]>,
    pub size: Option<[f32; 2]>,
}

fn placement_id(key: &str) -> egui::Id {
    egui::Id::new(("kt_detached", key))
}

pub(crate) fn placement(ctx: &egui::Context, key: &str) -> Placement {
    ctx.data_mut(|d| d.get_persisted::<(bool, Option<[f32; 2]>, Option<[f32; 2]>)>(placement_id(key)))
        .map(|(on, pos, size)| Placement { on, pos, size })
        .unwrap_or_default()
}

pub(crate) fn set_placement(ctx: &egui::Context, key: &str, f: impl FnOnce(&mut Placement)) {
    let mut p = placement(ctx, key);
    f(&mut p);
    ctx.data_mut(|d| d.insert_persisted(placement_id(key), (p.on, p.pos, p.size)));
}

/// The windows that may stand outside the main window: the owner's Q66 (a) — the 14 tools, the project settings and
/// the render's progress. Each site says `.detachable(<one of these>)` (t3901 holds the two lists equal).
pub(crate) const DETACHABLE: &[&str] = &[
    "fx", "morph", "transition", "camera", "track_window", "kt_program", "kt_search", "kt_notices", "kt_diag", "kt_guide",
    "published_win", "kt_prefs", "kt_controls", "kt_ffmpeg", "project_settings", "kt_render_progress",
];

fn places_gen(ctx: &egui::Context) -> u32 {
    ctx.data_mut(|d| d.get_persisted::<u32>(egui::Id::new("kt_detached_gen"))).unwrap_or(0)
}

fn window_place_id(ctx: &egui::Context, id: egui::Id) -> egui::Id {
    egui::Id::new(("kt_detached_win", places_gen(ctx))).with(id)
}

/// One window's own state: out or in, its outer top-left outside (none on Wayland) and its size; `None` for out — the
/// window has no state of its own yet.
pub(crate) fn window_state(ctx: &egui::Context, id: egui::Id) -> (Option<bool>, Option<[f32; 2]>, Option<[f32; 2]>) {
    let key = window_place_id(ctx, id);
    ctx.data_mut(|d| d.get_persisted::<(bool, Option<[f32; 2]>, Option<[f32; 2]>)>(key))
        .map_or((None, None, None), |(on, pos, size)| (Some(on), pos, size))
}

/// Whether this window stands outside, by its own state.
pub(crate) fn window_out(ctx: &egui::Context, id: egui::Id) -> Option<bool> {
    window_state(ctx, id).0
}

fn set_window_place(ctx: &egui::Context, id: egui::Id, on: bool, pos: Option<[f32; 2]>, size: Option<[f32; 2]>) {
    let key = window_place_id(ctx, id);
    ctx.data_mut(|d| d.insert_persisted(key, (on, pos, size)));
}

fn question_id() -> egui::Id {
    egui::Id::new("kt_window_question")
}

/// Where a window dragged out opens (spec-features' B2): under the pointer, held where its title was taken — but wholly
/// on the main window's monitor when the pointer is still on it (a maximized main window's only "outside" is its last
/// pixel, and the window opened mostly off the screen). A pointer on another monitor keeps its place there.
pub(crate) fn fit_on_monitor(at: egui::Pos2, grab: egui::Vec2, size: egui::Vec2, monitor: Option<egui::Rect>) -> egui::Pos2 {
    let want = at - grab;
    let Some(mon) = monitor else { return want };
    if !mon.contains(at) {
        return want;
    }
    egui::pos2(
        want.x.clamp(mon.left(), (mon.right() - size.x).max(mon.left())),
        want.y.clamp(mon.top(), (mon.bottom() - size.y).max(mon.top())),
    )
}

/// The main window's monitor in screen points. egui gives its size, not where it starts: a main window that fills the
/// monitor (maximized, the case where "outside" is its last pixel) starts it; otherwise the monitor is taken at the
/// origin (spec-features' review: on a secondary monitor a window not maximized is not clamped — design D3 says so).
fn main_monitor(ctx: &egui::Context) -> Option<egui::Rect> {
    let (mon, outer) = ctx.input(|i| (i.viewport().monitor_size, i.viewport().outer_rect));
    let mon = mon?;
    Some(match outer {
        Some(o) if (o.width() - mon.x).abs() <= 64.0 && (o.height() - mon.y).abs() <= 96.0 => egui::Rect::from_min_size(o.min, mon),
        _ => egui::Rect::from_min_size(egui::Pos2::ZERO, mon),
    })
}

/// Every window back inside the main window, every remembered place forgotten (H6: a window lost on a screen that is
/// gone, or forgotten). Preferences and View › Reset window positions call it.
pub(crate) fn reset_places(ctx: &egui::Context) {
    for k in DETACHABLE {
        ctx.data_mut(|d| d.remove::<(bool, Option<[f32; 2]>, Option<[f32; 2]>)>(placement_id(k)));
    }
    let next = places_gen(ctx).wrapping_add(1);
    ctx.data_mut(|d| d.insert_persisted(egui::Id::new("kt_detached_gen"), next));
    crate::tele_journal::record(crate::tele_journal::Kind::Act, "window positions reset");
    ctx.request_repaint();
}

/// What draws a detached window: the app's lock and its window sites (installed once by `run`). The harness has
/// none: a window that is out is drawn inside there, with its dock button.
pub(crate) type Host = std::sync::Arc<dyn Fn(&mut egui::Ui, egui::Id, &'static str) + Send + Sync>;

/// The process's host: set once by `run` (egui's temporary memory does not outlive the start).
static HOST: std::sync::Mutex<Option<Host>> = std::sync::Mutex::new(None);

pub(crate) fn set_host(host: Host) {
    *HOST.lock().unwrap_or_else(|p| p.into_inner()) = Some(host);
}

fn host(ctx: &egui::Context) -> Option<Host> {
    #[cfg(test)]
    if TESTING_HOST.get() {
        return Some(std::sync::Arc::new(|_: &mut egui::Ui, _: egui::Id, _: &'static str| {}));
    }
    if ctx.embed_viewports() {
        return None;
    }
    HOST.lock().unwrap_or_else(|p| p.into_inner()).clone()
}

/// The repaints the main passes asked of detached windows (t3903 counts them: a playing main window over a still
/// window asks none).
static OUT_ASKS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);


fn stamp_id() -> egui::Id {
    egui::Id::new("kt_window_stamp")
}

/// The app's stamp of this main frame: what every detached window may show moved (D2).
pub(crate) fn set_stamp(ctx: &egui::Context, stamp: u64) {
    ctx.data_mut(|d| d.insert_temp(stamp_id(), stamp));
}

fn time_id() -> egui::Id {
    egui::Id::new("kt_window_time")
}

/// The frame the video playhead shows: what a window drawing the playhead follows (D2).
pub(crate) fn set_time(ctx: &egui::Context, frame: u64) {
    ctx.data_mut(|d| d.insert_temp(time_id(), frame));
}

/// The body drawn now shows the playhead (the automation graph says so): its window, out, follows it.
pub(crate) fn shows_time() {
    SHOWS_TIME.set(true);
}

/// Run the window sites for one detached window (`target`): its `show` draws it, every other returns at once.
/// Says whether the pass did something the main window shows (docked, closed).
pub(crate) fn child_pass(target: egui::Id, sites: impl FnOnce()) -> bool {
    CHILD_PASSES.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    CHILD.set(Some(target));
    CHILD_NEWS.set(false);
    sites();
    CHILD.set(None);
    CHILD_NEWS.take()
}

static CHILD_PASSES: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// The passes the detached windows were painted in (the live dump's `detached_passes`).
pub(crate) fn child_passes() -> u64 {
    CHILD_PASSES.load(std::sync::atomic::Ordering::Relaxed)
}

/// Is a child pass running (the sites skip what a detached window's pass must not do)?
pub(crate) fn in_child_pass() -> bool {
    CHILD.get().is_some()
}

thread_local! {
    static CHILD: std::cell::Cell<Option<egui::Id>> = const { std::cell::Cell::new(None) };
    static CHILD_NEWS: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    static SHOWS_TIME: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    static IN_MODAL: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    static FITTING: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    static GROWS_UP: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Is the body being drawn inside a modal (which cannot be resized)?
pub(crate) fn in_modal() -> bool {
    IN_MODAL.get()
}

/// Is a fresh window still fitting its content (its body content-sized, not filling)?
pub(crate) fn fitting() -> bool {
    FITTING.get()
}

fn menu_bottom_id() -> egui::Id {
    egui::Id::new("kt_menu_bottom")
}

/// The menu bar's bottom edge this frame: the first place of a window with none of its own is under it.
pub(crate) fn note_menu_bottom(ctx: &egui::Context, y: f32) {
    ctx.data_mut(|d| d.insert_temp(menu_bottom_id(), y));
}

/// Does the window being drawn grow up as it fits (placed by its bottom edge)?
pub(crate) fn grows_up() -> bool {
    GROWS_UP.get()
}

/// Windows drawn during one frame, in the order they were shown.
#[derive(Clone, Default)]
struct Frame {
    shown: Vec<(egui::Id, egui::LayerId, bool)>,
    /// The windows Esc closes this frame: a slow frame reads several presses, one window each.
    armed: Vec<egui::Id>,
    /// The windows open as the telemetry journal knows them, with their titles: a window that
    /// appears is journaled once, one that a frame no longer draws is journaled closed
    /// (telemetry-journal). Allocates only when a window opens.
    open: Vec<(egui::Id, String)>,
}

fn key() -> egui::Id {
    egui::Id::new("kt_window_shell")
}

fn record(ctx: &egui::Context, id: egui::Id, layer: egui::LayerId, esc: bool) {
    ctx.data_mut(|d| d.get_temp_mut_or_default::<Frame>(key()).shown.push((id, layer, esc)));
}

fn take_armed(ctx: &egui::Context, id: egui::Id) -> bool {
    ctx.data_mut(|d| {
        let f = d.get_temp_mut_or_default::<Frame>(key());
        let n = f.armed.len();
        f.armed.retain(|a| *a != id);
        f.armed.len() < n
    })
}

/// Start of a frame: the windows of the PREVIOUS frame that take Esc, bottom to top by the layer
/// order the person sees. `escape_action` closes the last one.
pub(crate) fn begin_frame(ctx: &egui::Context) -> Vec<egui::Id> {
    let (shown, closed) = ctx.data_mut(|d| {
        let f = d.get_temp_mut_or_default::<Frame>(key());
        f.armed.clear();
        let shown = std::mem::take(&mut f.shown);
        let mut closed = Vec::new();
        f.open.retain(|(id, title)| {
            let still = shown.iter().any(|(s, _, _)| s == id);
            if !still {
                closed.push(title.clone());
            }
            still
        });
        (shown, closed)
    });
    for t in closed {
        crate::tele_journal::record(crate::tele_journal::Kind::Act, &format!("window closed: {t}"));
    }
    let order: Vec<egui::LayerId> = ctx.memory(|m| m.layer_ids().collect());
    let mut v: Vec<(usize, egui::Id)> = shown
        .into_iter()
        .filter(|(_, _, esc)| *esc)
        .map(|(id, layer, _)| (order.iter().position(|l| *l == layer).unwrap_or(0), id))
        .collect();
    v.sort_by_key(|(pos, _)| *pos);
    v.into_iter().map(|(_, id)| id).collect()
}

/// The frame a window appeared, this time it is open (Esc weighs it against a region made after it, item 36).
pub(crate) fn first_frame(ctx: &egui::Context, id: egui::Id) -> Option<u64> {
    ctx.data(|d| d.get_temp::<u64>(id.with("kt_opened")))
}

/// Hand Esc to the windows `escape_action` picked: the `show` of each this frame reports `Closed::Esc`.
pub(crate) fn arm_esc(ctx: &egui::Context, ids: Vec<egui::Id>) {
    if !ids.is_empty() {
        ctx.data_mut(|d| d.get_temp_mut_or_default::<Frame>(key()).armed = ids);
    }
}

// ---- test seams (at the end: the catalog scanners cut a file at its first `#[cfg(test)]`) ----

#[cfg(test)]
pub(crate) fn out_asks() -> u64 {
    OUT_ASKS.load(std::sync::atomic::Ordering::Relaxed)
}

/// The harness embeds viewports, so a window that is out has no host there: this seam gives it one that draws
/// nothing, and the main pass registers no viewport — what is tested is the main pass's decision.
#[cfg(test)]
pub(crate) fn testing_host(on: bool) {
    TESTING_HOST.set(on);
}

#[cfg(test)]
thread_local! {
    static TESTING_HOST: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// A child pass runs in the SAME context as the main pass, which marked the window out; a test that runs the child
/// pass in a context of its own marks it there.
#[cfg(test)]
pub(crate) fn testing_mark_out(ctx: &egui::Context, id: egui::Id) {
    set_window_place(ctx, id, true, None, None);
}

/// One window's own place outside: its outer top-left and its size.
#[cfg(test)]
pub(crate) fn window_place(ctx: &egui::Context, id: egui::Id) -> (Option<[f32; 2]>, Option<[f32; 2]>) {
    let (_, pos, size) = window_state(ctx, id);
    (pos, size)
}
