//! One canvas behaviour for every view that zooms and pans (canvas-view D1; checklist 31; the owner's kkt-26.12.05 z5/z6:
//! "Frame all does not work in the graph, the wheel for dragging either, ctrl+wheel works very strangely, every other time … no smooth
//! (un-)zoom"; "the viewing preview has the same problem — cheapness"). The effect graph, the preview, the curves and the
//! timeline's zoom read their input and move through [`CanvasView::show`]; a view with a gesture reading or a motion of
//! its own is a defect (the `CANVASES` registry's guard, t4447).
//!
//! - **State in f64**: the timeline's axis is ticks (ten hours are 3.2·10⁹), past f32's exact range. Screen positions out
//!   are f32.
//! - **The input is the canvas's when the pointer is in its viewport AND the layer under the pointer is the canvas's**: a
//!   node or a slider over the canvas is a child of its layer and does not hide it (the graph's Ctrl+wheel worked only
//!   "aimed into emptiness"); a popup or a window above it does.
//! - **Ctrl+wheel notches come from the raw `MouseWheel` events with their modifiers**, not from egui's `zoom_delta`: egui
//!   eases that past the release of Ctrl, and the tail zoomed what the pointer passed over next. A used wheel event is
//!   taken out of the input, so the window behind does not scroll too. A pinch is `Event::Zoom`.
//! - **Smooth and about the pointer**: a notch multiplies the TARGET zoom by [`NOTCH`]; the shown zoom eases to it in its
//!   log with [`TAU`] of `stable_dt` (analytic: any frame time), and the pan is DERIVED each frame from the anchor (the
//!   canvas point under the pointer), so the anchor stays under the pointer during the ease, not only at its end. The
//!   ease ends within a quarter pixel and asks a repaint only while it moves (invariant 12).
//! - **Frame all** fills the viewport with the content plus a margin, eased; it is sticky (`fit`): while fitted, a change
//!   of the viewport or the content re-frames with no ease. Any zoom or pan leaves it.

use eframe::egui;

/// The ease's time constant, seconds.
pub const TAU: f64 = 0.08;
/// One wheel notch's zoom factor.
pub const NOTCH: f64 = 1.2;
/// Where an ease ends: a quarter of a screen pixel.
const DONE_PX: f64 = 0.25;
/// Points of a `MouseWheelUnit::Point` scroll taken as one notch.
const POINTS_PER_NOTCH: f32 = 50.0;

/// A point or a size in canvas units.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct D2 {
    pub x: f64,
    pub y: f64,
}

impl D2 {
    pub const fn new(x: f64, y: f64) -> D2 {
        D2 { x, y }
    }
}

/// A rectangle in canvas units.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct DRect {
    pub min: D2,
    pub max: D2,
}

impl DRect {
    pub fn new(min: D2, max: D2) -> DRect {
        DRect { min, max }
    }

    pub fn width(&self) -> f64 {
        self.max.x - self.min.x
    }

    pub fn height(&self) -> f64 {
        self.max.y - self.min.y
    }

    pub fn center(&self) -> D2 {
        D2::new((self.min.x + self.max.x) * 0.5, (self.min.y + self.max.y) * 0.5)
    }
}

/// Which axes the view zooms and pans: both, or time alone (the timeline, the curves).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Axes {
    Both,
    X,
}

/// What the plain wheel does over the canvas: left to the window behind (the graph: "a graph that ate the wheel stopped
/// the form from scrolling", kkt-26.11.18b), or a pan (Shift for the other axis).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlainWheel {
    Parent,
    Pan,
}

/// A canvas's options.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CanvasOpts {
    pub axes: Axes,
    /// The zoom's range, screen px per canvas unit.
    pub zoom: (f64, f64),
    pub plain_wheel: PlainWheel,
    /// Frame all's margin, screen px.
    pub pad: f32,
    /// The middle button pans (the preview takes a middle drag only when zoomed in).
    pub middle_pans: bool,
    /// A double click on empty canvas is Frame all (the preview's double click detaches it: there a double click of the
    /// middle button frames).
    pub double_frames: bool,
    /// Frame all's largest zoom (the graph frames no larger than its natural size).
    pub fit_max: f64,
    /// Frame all centres the content; otherwise it stands at the viewport's top-left (the graph reads from its start,
    /// as its layout always did).
    pub center: bool,
}

/// The transform from canvas units to the screen, for this frame.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Xf {
    pub scale: D2,
    /// The canvas point at the viewport's top-left.
    pub origin: D2,
    pub viewport: egui::Rect,
}

impl Xf {
    pub fn pos(&self, p: D2) -> egui::Pos2 {
        egui::pos2(
            self.viewport.min.x + ((p.x - self.origin.x) * self.scale.x) as f32,
            self.viewport.min.y + ((p.y - self.origin.y) * self.scale.y) as f32,
        )
    }

    pub fn rect(&self, r: DRect) -> egui::Rect {
        egui::Rect::from_min_max(self.pos(r.min), self.pos(r.max))
    }

    /// The canvas point under a screen point (the widget's tests read the anchor by it).
    #[cfg_attr(not(test), allow(dead_code))]
    pub fn canvas(&self, p: egui::Pos2) -> D2 {
        D2::new(
            self.origin.x + (p.x - self.viewport.min.x) as f64 / self.scale.x,
            self.origin.y + (p.y - self.viewport.min.y) as f64 / self.scale.y,
        )
    }
}

/// An ease on its way: the target zoom and the anchor — the canvas point (moving linearly from where it started, for
/// Frame all) kept at a screen point (relative to the viewport's top-left).
#[derive(Debug, Clone, Copy, PartialEq)]
struct Ease {
    zoom: D2,
    from_c: D2,
    to_c: D2,
    at: D2,
    /// How far the anchor's canvas point has moved, 0..1.
    k: f64,
}

/// One canvas's view, kept per canvas id in egui's temporary memory (never stored in the project).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CanvasView {
    /// Screen px per canvas unit, shown.
    pub zoom: D2,
    /// The canvas point at the viewport's top-left, shown.
    pub pan: D2,
    to: Option<Ease>,
    /// Sticky Frame all: the view follows the viewport and the content.
    pub fit: bool,
    /// What the last Frame all framed (a change re-frames while `fit`).
    framed: Option<(egui::Rect, DRect)>,
    mid: bool,
}

impl Default for CanvasView {
    fn default() -> CanvasView {
        CanvasView { zoom: D2::new(1.0, 1.0), pan: D2::default(), to: None, fit: true, framed: None, mid: false }
    }
}

impl CanvasView {
    pub fn xf(&self, viewport: egui::Rect) -> Xf {
        Xf { scale: self.zoom, origin: self.pan, viewport }
    }

    /// The zoom and pan that fit `content` with `pad` into `viewport`.
    pub fn fit_of(viewport: egui::Rect, content: DRect, opts: &CanvasOpts) -> (D2, D2) {
        let room_w = (viewport.width() - 2.0 * opts.pad).max(1.0) as f64;
        let room_h = (viewport.height() - 2.0 * opts.pad).max(1.0) as f64;
        // never a clamp over crossed bounds: `CanvasOpts` comes from several callers (found-defects 940's walk)
        let top = opts.zoom.1.min(opts.fit_max).max(opts.zoom.0);
        let zx = (room_w / content.width().max(1e-9)).clamp(opts.zoom.0, top);
        let z = match opts.axes {
            Axes::Both => {
                let zy = (room_h / content.height().max(1e-9)).clamp(opts.zoom.0, top);
                let z = zx.min(zy);
                D2::new(z, z)
            }
            Axes::X => D2::new(zx, 1.0),
        };
        let pan = if opts.center {
            let c = content.center();
            let half = D2::new(viewport.width() as f64 * 0.5 / z.x, viewport.height() as f64 * 0.5 / z.y);
            match opts.axes {
                Axes::Both => D2::new(c.x - half.x, c.y - half.y),
                Axes::X => D2::new(c.x - half.x, content.min.y),
            }
        } else {
            let pad = opts.pad as f64;
            D2::new(content.min.x - pad / z.x, content.min.y - if opts.axes == Axes::Both { pad / z.y } else { 0.0 })
        };
        (z, pan)
    }

    /// Frame all: eased (`ease`), or at once; sticky until a zoom or a pan.
    pub fn frame_all(&mut self, viewport: egui::Rect, content: DRect, opts: &CanvasOpts, ease: bool) {
        let (z, pan) = CanvasView::fit_of(viewport, content, opts);
        self.fit = true;
        self.framed = Some((viewport, content));
        if !ease {
            self.zoom = z;
            self.pan = pan;
            self.to = None;
            return;
        }
        // the anchor: the viewport's centre, its canvas point moving from what is there now to what will be
        let at = D2::new(viewport.width() as f64 * 0.5, viewport.height() as f64 * 0.5);
        let from_c = D2::new(self.pan.x + at.x / self.zoom.x, self.pan.y + at.y / self.zoom.y);
        let to_c = D2::new(pan.x + at.x / z.x, pan.y + at.y / z.y);
        self.to = Some(Ease { zoom: z, from_c, to_c, at, k: 0.0 });
    }

    /// Zoom the target by `factor` about the screen point `anchor`: the canvas point under it stays under it, during the
    /// ease too.
    pub fn zoom_by(&mut self, factor: f64, anchor: egui::Pos2, viewport: egui::Rect, opts: &CanvasOpts) {
        let at = D2::new((anchor.x - viewport.min.x) as f64, (anchor.y - viewport.min.y) as f64);
        // the canvas point under the anchor as the view is SHOWN now
        let c = D2::new(self.pan.x + at.x / self.zoom.x, self.pan.y + at.y / self.zoom.y);
        let base = self.to.map_or(self.zoom, |e| e.zoom);
        let zx = (base.x * factor).clamp(opts.zoom.0, opts.zoom.1.max(opts.zoom.0));
        let z = match opts.axes {
            Axes::Both => D2::new(zx, zx),
            Axes::X => D2::new(zx, self.zoom.y),
        };
        self.fit = false;
        self.to = Some(Ease { zoom: z, from_c: c, to_c: c, at, k: 1.0 });
    }

    /// Pan by a screen move: the content follows the pointer at once.
    pub fn pan_by(&mut self, d: egui::Vec2, opts: &CanvasOpts) {
        if d == egui::Vec2::ZERO {
            return;
        }
        let dy = if opts.axes == Axes::Both { d.y as f64 / self.zoom.y } else { 0.0 };
        self.pan.x -= d.x as f64 / self.zoom.x;
        self.pan.y -= dy;
        if let Some(e) = self.to.as_mut() {
            e.from_c.x -= d.x as f64 / self.zoom.x;
            e.to_c.x -= d.x as f64 / self.zoom.x;
            e.from_c.y -= dy;
            e.to_c.y -= dy;
        }
        self.fit = false;
    }

    /// Fitted, the view follows a resize or a new content at once (no ease on a resize: a window opening grows over
    /// frames, and an ease restarted at each of them left the canvas behind for frames — the harness pressed nodes where
    /// they had stood).
    pub fn refit(&mut self, viewport: egui::Rect, content: DRect, opts: &CanvasOpts) {
        if self.fit && self.framed != Some((viewport, content)) {
            self.frame_all(viewport, content, opts, false);
        }
    }

    /// Keep at least `margin` screen px of the content inside the viewport on each axis (a pan cannot lose it).
    pub fn keep_in(&mut self, viewport: egui::Rect, content: DRect, margin: f32) {
        let r = self.xf(viewport).rect(content);
        let m = margin.min(r.width() * 0.5).min(r.height() * 0.5);
        let dx = if r.right() < viewport.left() + m { viewport.left() + m - r.right() } else if r.left() > viewport.right() - m { viewport.right() - m - r.left() } else { 0.0 };
        let dy = if r.bottom() < viewport.top() + m { viewport.top() + m - r.bottom() } else if r.top() > viewport.bottom() - m { viewport.bottom() - m - r.top() } else { 0.0 };
        if dx != 0.0 || dy != 0.0 {
            self.pan.x -= dx as f64 / self.zoom.x;
            self.pan.y -= dy as f64 / self.zoom.y;
        }
    }

    /// Show `zoom` and `pan` at once, no ease, out of Frame all (a view that changes its layout under the pointer).
    pub fn jump_to(&mut self, zoom: D2, pan: D2) {
        self.zoom = zoom;
        self.pan = pan;
        self.to = None;
        self.fit = false;
    }

    /// Still easing.
    pub fn moving(&self) -> bool {
        self.to.is_some()
    }

    /// The zoom the view is on its way to (the shown one when it rests).
    pub fn target_zoom(&self) -> D2 {
        self.to.map_or(self.zoom, |e| e.zoom)
    }

    /// One frame of the ease over `dt` seconds; true while it moves.
    pub fn advance(&mut self, dt: f64, viewport: egui::Rect) -> bool {
        let Some(mut e) = self.to else { return false };
        let k = 1.0 - (-dt.max(0.0) / TAU).exp();
        let ease = |a: f64, b: f64| (a.ln() + (b.ln() - a.ln()) * k).exp();
        self.zoom = D2::new(ease(self.zoom.x, e.zoom.x), ease(self.zoom.y, e.zoom.y));
        e.k += (1.0 - e.k) * k;
        let c = D2::new(e.from_c.x + (e.to_c.x - e.from_c.x) * e.k, e.from_c.y + (e.to_c.y - e.from_c.y) * e.k);
        self.pan = D2::new(c.x - e.at.x / self.zoom.x, c.y - e.at.y / self.zoom.y);
        // done when every corner of the viewport stands within a quarter pixel of where the target puts it
        let w = viewport.width().max(viewport.height()) as f64;
        let off = |z: f64, t: f64| (z / t - 1.0).abs() * w;
        let anchor_off = (1.0 - e.k) * ((e.to_c.x - e.from_c.x).abs() * self.zoom.x + (e.to_c.y - e.from_c.y).abs() * self.zoom.y);
        if off(self.zoom.x, e.zoom.x) < DONE_PX && off(self.zoom.y, e.zoom.y) < DONE_PX && anchor_off < DONE_PX {
            self.zoom = e.zoom;
            self.pan = D2::new(e.to_c.x - e.at.x / e.zoom.x, e.to_c.y - e.at.y / e.zoom.y);
            self.to = None;
            return false;
        }
        self.to = Some(e);
        true
    }

    /// The canvas's frame: its input (when the pointer is over it and the layer under the pointer is the canvas's), the
    /// sticky Frame all, the ease. Returns this frame's transform and the canvas's response (a double click on empty
    /// canvas is Frame all; the caller reads clicks and drags on empty canvas from it). Call it before the children are
    /// drawn, so they take their own clicks.
    pub fn show(&mut self, ui: &mut egui::Ui, id: egui::Id, viewport: egui::Rect, content: DRect, opts: &CanvasOpts) -> (Xf, egui::Response) {
        // a canvas that frames on a double click takes clicks on its empty space; one that does not (the preview, whose
        // click plays and double click detaches) only hovers, so its own widget keeps the click
        let sense = if opts.double_frames { egui::Sense::click_and_drag() } else { egui::Sense::hover() };
        let resp = ui.interact(viewport, id, sense);
        // never re-framed under the person's hand: a drag in progress (a wire, a node) keeps the view until its release
        if !ui.input(|i| i.pointer.any_down()) {
            self.refit(viewport, content, opts);
        }
        let layer = ui.layer_id();
        let ctx = ui.ctx().clone();
        let pointer = ctx.input(|i| i.pointer.latest_pos());
        let mine = pointer.is_some_and(|p| viewport.contains(p) && ctx.layer_id_at(p) == Some(layer));
        if mine && let Some(p) = pointer {
            let mut notches = 0.0_f64;
            let mut pinch = 1.0_f64;
            let mut pan = egui::Vec2::ZERO;
            let plain_pan = opts.plain_wheel == PlainWheel::Pan;
            ui.input_mut(|i| {
                i.events.retain(|e| match e {
                    egui::Event::MouseWheel { unit, delta, modifiers, .. } if modifiers.ctrl || modifiers.command => {
                        let n = match unit {
                            egui::MouseWheelUnit::Line => delta.y,
                            egui::MouseWheelUnit::Point => delta.y / POINTS_PER_NOTCH,
                            egui::MouseWheelUnit::Page => delta.y * 3.0,
                        };
                        notches += n as f64;
                        false
                    }
                    egui::Event::Zoom(f) => {
                        pinch *= *f as f64;
                        false
                    }
                    _ => true,
                });
                if notches != 0.0 || pinch != 1.0 {
                    // the zoom egui made of the same notches must not act on anything else this frame
                    i.smooth_scroll_delta = egui::Vec2::ZERO;
                }
                if plain_pan && i.smooth_scroll_delta != egui::Vec2::ZERO {
                    pan = i.smooth_scroll_delta;
                    i.smooth_scroll_delta = egui::Vec2::ZERO;
                }
            });
            let factor = NOTCH.powf(notches) * pinch;
            if factor != 1.0 {
                self.zoom_by(factor, p, viewport, opts);
            }
            self.pan_by(pan, opts);
        }
        // a middle drag that began over the canvas pans until its release, wherever the pointer goes
        let (mid_pressed, mid_down, delta) =
            ctx.input(|i| (i.pointer.button_pressed(egui::PointerButton::Middle), i.pointer.button_down(egui::PointerButton::Middle), i.pointer.delta()));
        if opts.middle_pans && mid_pressed && mine {
            self.mid = true;
        }
        if !mid_down {
            self.mid = false;
        } else if self.mid {
            self.pan_by(delta, opts);
            ctx.set_cursor_icon(egui::CursorIcon::Grabbing);
        }
        let middle_double = ctx.input(|i| i.pointer.button_double_clicked(egui::PointerButton::Middle));
        if (opts.double_frames && crate::clicks::double(&resp)) || (mine && middle_double) {
            self.frame_all(viewport, content, opts, true);
        }
        let dt = ctx.input(|i| i.stable_dt) as f64;
        if self.advance(dt, viewport) {
            crate::wake::repaint(&ctx);
        }
        (self.xf(viewport), resp)
    }
}

/// Every view that zooms and pans (canvas-view D6, UI checklist 31): its name and the files that hold its `CanvasView`.
/// A new zoomable view joins the list, or t4447 cannot be green; t4447 runs every gesture on every entry.
#[cfg(test)]
pub(crate) const CANVASES: &[(&str, &[&str])] = &[
    ("graph", &["node_editor.rs"]),
    ("preview", &["viewer.rs"]),
    ("curves", &["automation.rs"]),
    ("timeline", &["app.rs", "timeline.rs"]),
];
