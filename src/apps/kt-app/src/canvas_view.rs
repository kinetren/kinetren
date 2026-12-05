//! One view behaviour for every zoomable canvas (canvas-view-and-pick D1; the owner's kkt-26.12.05 з5/з6: "Frame all не
//! работает в графе, колесико для драга тоже, ctrl+wheel работает очень странно через раз … нет (ан-)зума плавного";
//! "у превью просмотра та же проблема — дешевизна"). The graph, the preview and the automation curves read their input
//! and move through this module; no canvas keeps a gesture reading or a motion of its own.
//!
//! - [`read`]: what the pointer did to the canvas this frame. It is read while the POINTER is in the canvas's rectangle,
//!   never by a response's `hovered()`: a node, a handle or a picture over the canvas is a widget of its own, and the
//!   graph's Ctrl+wheel worked only over its empty background ("будто бы в пустоту его надо наводить"). Ctrl+wheel and a
//!   pinch zoom around the pointer; the wheel pans an axis the content overflows (the parent scrolls otherwise, and a
//!   wheel the canvas used is taken out of the input so it does not scroll the window too); a middle drag pans.
//! - [`Glide`]: the shown rectangle approaches the target one by an exponential approach, analytic in the frame time
//!   (R.9: a scheme that diverges at a long frame is not allowed), in the log of the size so a zoom feels even; it asks a
//!   frame only while it moves (idle-cpu).
//! - [`CanvasView`]: a continuous scale and a centre over content units, built on both; `frame_all` fits the content.

use eframe::egui;

/// The approach's time constant, seconds: a zoom reaches 95 % of its way in three of them.
pub const TAU: f32 = 0.06;
/// Where a glide stops: within a hundredth of a point at every edge.
const DONE_PT: f32 = 0.01;

/// What the pointer did to a canvas in one frame.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ViewInput {
    /// A zoom factor (1 — none) and where it is anchored.
    pub zoom: f32,
    pub at: Option<egui::Pos2>,
    /// A pan in screen points (the wheel's, a middle drag's), the content moving with the pointer.
    pub pan: egui::Vec2,
    /// A middle drag is going on.
    pub dragging: bool,
}

impl ViewInput {
    pub fn none() -> ViewInput {
        ViewInput { zoom: 1.0, at: None, pan: egui::Vec2::ZERO, dragging: false }
    }
}

/// Read the canvas's input this frame. `mid` keeps a middle drag that began over this canvas (it goes on outside it);
/// `pannable` names the axes the wheel pans (the content overflows them) — a wheel on another axis is left to the parent.
pub fn read(ui: &mut egui::Ui, rect: egui::Rect, mid: &mut bool, pannable: [bool; 2]) -> ViewInput {
    use egui::PointerButton::Middle;
    let over = ui.rect_contains_pointer(rect);
    let (zoom, scroll, mid_down, mid_pressed, delta, at) = ui.input(|i| {
        (i.zoom_delta(), i.smooth_scroll_delta, i.pointer.button_down(Middle), i.pointer.button_pressed(Middle), i.pointer.delta(), i.pointer.latest_pos())
    });
    let mut out = ViewInput::none();
    if over {
        out.at = at;
        if zoom != 1.0 && zoom > 0.0 {
            out.zoom = zoom;
        }
        // the wheel pans what overflows; egui turns Shift+wheel into a horizontal scroll itself
        let d = egui::vec2(if pannable[0] { scroll.x } else { 0.0 }, if pannable[1] { scroll.y } else { 0.0 });
        if d != egui::Vec2::ZERO {
            out.pan += d;
            ui.input_mut(|i| {
                if pannable[0] {
                    i.smooth_scroll_delta.x = 0.0;
                }
                if pannable[1] {
                    i.smooth_scroll_delta.y = 0.0;
                }
            });
        }
    }
    if mid_pressed && over {
        *mid = true;
    }
    if !mid_down {
        *mid = false;
    } else if *mid {
        out.pan += delta;
        out.dragging = true;
        ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
    }
    out
}

/// One frame of the approach of `shown` to `target` over `dt` seconds: the centre linearly, the size in its log.
pub fn approach(shown: egui::Rect, target: egui::Rect, dt: f32) -> egui::Rect {
    let k = 1.0 - (-dt.max(0.0) / TAU).exp();
    let c = shown.center() + (target.center() - shown.center()) * k;
    let ln = |v: f32| v.max(1e-3).ln();
    let w = (ln(shown.width()) + (ln(target.width()) - ln(shown.width())) * k).exp();
    let h = (ln(shown.height()) + (ln(target.height()) - ln(shown.height())) * k).exp();
    egui::Rect::from_center_size(c, egui::vec2(w, h))
}

fn close(a: egui::Rect, b: egui::Rect) -> bool {
    (a.min - b.min).length() < DONE_PT && (a.max - b.max).length() < DONE_PT
}

/// A rectangle shown on its way to a target.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Glide {
    shown: Option<egui::Rect>,
    /// A glide was started (a zoom, a step, Frame all) and has not arrived: only then does the shown rectangle lag.
    /// A target that moves for any other reason (the canvas laid out, a window resized) is shown at once — a layout
    /// gliding into place was frames asked at rest.
    going: bool,
}

impl Glide {
    /// Start a glide from what is shown now: the view's target moved by a zoom, a step or Frame all.
    pub fn start(&mut self) {
        self.going = self.shown.is_some();
    }

    /// The rectangle to show this frame on the way to `target`; a frame is asked while it moves. With no glide started,
    /// the first frame and a `jump`, the target itself.
    pub fn step(&mut self, ctx: &egui::Context, target: egui::Rect) -> egui::Rect {
        if !self.going {
            self.shown = Some(target);
            return target;
        }
        // a target with no size or a NaN (a preview not laid out yet) is shown as it is: a glide toward it would never
        // arrive and would ask a frame for ever
        let finite = |r: egui::Rect| r.min.x.is_finite() && r.min.y.is_finite() && r.max.x.is_finite() && r.max.y.is_finite();
        if !finite(target) || !target.is_positive() || self.shown.is_some_and(|s| !finite(s) || !s.is_positive()) {
            self.shown = Some(target);
            return target;
        }
        let dt = ctx.input(|i| i.stable_dt);
        let next = match self.shown {
            Some(s) if !close(s, target) => {
                let n = approach(s, target, dt);
                if close(n, target) { target } else { n }
            }
            _ => target,
        };
        if next != target {
            ctx.request_repaint();
        } else {
            self.going = false;
        }
        self.shown = Some(next);
        next
    }

    /// Show the target at once from the next step (a drag: the content follows the pointer, it does not glide after it).
    pub fn jump(&mut self) {
        self.shown = None;
        self.going = false;
    }

    /// Still on the way.
    pub fn moving(&self, target: egui::Rect) -> bool {
        self.going && self.shown.is_some_and(|s| !close(s, target))
    }
}

/// The bounds of a canvas's scale (screen points per content unit).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Limits {
    pub min: f32,
    pub max: f32,
}

/// A continuous view over content units: the TARGET scale and centre (the content point at the canvas's centre), shown
/// through a [`Glide`]. Following Frame all until the person moves it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CanvasView {
    pub scale: f32,
    pub center: egui::Pos2,
    /// Frame all keeps the content fitted (a resized window, a new node) until a zoom or a pan.
    pub fitting: bool,
    mid: bool,
    glide: Glide,
}

impl Default for CanvasView {
    fn default() -> CanvasView {
        CanvasView { scale: 1.0, center: egui::Pos2::ZERO, fitting: true, mid: false, glide: Glide::default() }
    }
}

impl CanvasView {
    /// Where the content rectangle `content` stands on the canvas `rect` at the target.
    pub fn target_rect(&self, rect: egui::Rect, content: egui::Rect) -> egui::Rect {
        egui::Rect::from_min_max(self.to_screen(rect, content.min), self.to_screen(rect, content.max))
    }

    /// A content point on the canvas at the target.
    pub fn to_screen(&self, rect: egui::Rect, p: egui::Pos2) -> egui::Pos2 {
        rect.center() + (p - self.center) * self.scale
    }

    /// The canvas point's content point at the target.
    pub fn to_content(&self, rect: egui::Rect, s: egui::Pos2) -> egui::Pos2 {
        self.center + (s - rect.center()) / self.scale
    }

    /// The scale and centre that fit `content` into `rect` with `margin` points around it.
    pub fn fit_of(rect: egui::Rect, content: egui::Rect, margin: f32, limits: Limits) -> (f32, egui::Pos2) {
        let room = (rect.size() - egui::vec2(margin, margin) * 2.0).max(egui::vec2(1.0, 1.0));
        let size = content.size().max(egui::vec2(1e-3, 1e-3));
        let scale = (room.x / size.x).min(room.y / size.y).clamp(limits.min, limits.max);
        (scale, content.center())
    }

    /// Frame all: the content fitted, and kept fitted until the person moves the view.
    pub fn frame_all(&mut self, rect: egui::Rect, content: egui::Rect, margin: f32, limits: Limits) {
        let was = (self.scale, self.center);
        (self.scale, self.center) = CanvasView::fit_of(rect, content, margin, limits);
        // asked by the person (not kept by `fitting` as the layout moves): it glides
        if !self.fitting && was != (self.scale, self.center) {
            self.glide.start();
        }
        self.fitting = true;
    }

    /// Zoom by `factor` around the canvas point `at`: the content point under it stays under it.
    pub fn zoom_at(&mut self, rect: egui::Rect, factor: f32, at: egui::Pos2, limits: Limits) {
        let c = self.to_content(rect, at);
        self.scale = (self.scale * factor).clamp(limits.min, limits.max);
        self.center = c - (at - rect.center()) / self.scale;
        self.fitting = false;
        self.glide.start();
    }

    /// Pan by a screen move: the content follows the pointer at once (a drag does not glide behind it).
    pub fn pan_by(&mut self, d: egui::Vec2) {
        if d == egui::Vec2::ZERO {
            return;
        }
        self.center -= d / self.scale;
        self.fitting = false;
        self.glide.jump();
    }

    /// Keep the centre inside the content, so a pan cannot lose it.
    pub fn clamp(&mut self, content: egui::Rect) {
        self.center = self.center.clamp(content.min, content.max);
    }

    /// Read the input over `rect` and apply it; `content` bounds the pan and decides what the wheel pans. Fitting, the
    /// view follows the content. Returns the content's rectangle to SHOW this frame (gliding toward the target).
    pub fn input(&mut self, ui: &mut egui::Ui, rect: egui::Rect, content: egui::Rect, margin: f32, limits: Limits) -> egui::Rect {
        if self.fitting {
            self.frame_all(rect, content, margin, limits);
        }
        let shown = self.target_rect(rect, content);
        let pannable = [shown.width() > rect.width() + 0.5, shown.height() > rect.height() + 0.5];
        let i = read(ui, rect, &mut self.mid, pannable);
        if let Some(at) = i.at
            && i.zoom != 1.0
        {
            self.zoom_at(rect, i.zoom, at, limits);
        }
        self.pan_by(i.pan);
        self.clamp(content);
        let target = self.target_rect(rect, content);
        self.glide.step(ui.ctx(), target)
    }

    /// The map from content to the canvas as SHOWN this frame, given the shown content rectangle from [`input`].
    pub fn shown_map(content: egui::Rect, shown: egui::Rect) -> impl Fn(egui::Pos2) -> egui::Pos2 {
        let k = shown.width() / content.width().max(1e-3);
        move |p| shown.min + (p - content.min) * k
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn r(x0: f32, y0: f32, x1: f32, y1: f32) -> egui::Rect {
        egui::Rect::from_min_max(egui::pos2(x0, y0), egui::pos2(x1, y1))
    }

    /// Test t4412 (canvas-view-and-pick D1): the approach converges and never overshoots, whatever the frame time —
    /// 1/60, a stalled 0.1, the clamp's 0.25, alternating (R.9: an explicit scheme flew off at a long frame).
    #[test]
    fn t4412_a_glide_converges_at_any_frame_time() {
        let target = r(100.0, 50.0, 900.0, 500.0);
        for dts in [vec![1.0 / 60.0], vec![0.1], vec![0.25], vec![1.0 / 60.0, 0.25, 1.0 / 30.0]] {
            let mut s = r(400.0, 200.0, 500.0, 260.0);
            let mut last = f32::MAX;
            for n in 0..400 {
                s = approach(s, target, dts[n % dts.len()]);
                let gap = (s.min - target.min).length() + (s.max - target.max).length();
                assert!(gap <= last + 1e-3, "the glide moved away from its target at frame {n} ({dts:?})");
                assert!(s.width() <= target.width() + 1e-3 && s.width() >= 100.0 - 1e-3, "an overshoot of the size ({dts:?})");
                last = gap;
            }
            assert!(close(s, target) || last < 0.05, "no convergence with {dts:?}: {last}");
        }
    }

    /// Test t4413 (D1): a zoom keeps the content point under the pointer; Frame all fits the content inside the margin.
    #[test]
    fn t4413_a_zoom_is_anchored_and_frame_all_fits() {
        let rect = r(0.0, 0.0, 800.0, 400.0);
        let limits = Limits { min: 0.05, max: 20.0 };
        let mut v = CanvasView::default();
        let content = r(-50.0, -20.0, 1950.0, 380.0);
        v.frame_all(rect, content, 10.0, limits);
        let shown = v.target_rect(rect, content);
        assert!(rect.shrink(9.9).contains_rect(shown), "Frame all left the content outside: {shown:?}");
        assert!((shown.width() - 780.0).abs() < 0.01 || (shown.height() - 380.0).abs() < 0.01, "Frame all does not fill an axis");
        let at = egui::pos2(613.0, 171.0);
        let under = v.to_content(rect, at);
        v.zoom_at(rect, 1.7, at, limits);
        assert!((v.to_content(rect, at) - under).length() < 1e-3, "the point under the pointer moved");
        assert!(!v.fitting, "a zoom leaves Frame all");
        v.zoom_at(rect, 1e6, at, limits);
        assert_eq!(v.scale, limits.max, "the zoom is bounded");
    }
}
