//! The preview's zoom and pan (preview-canvas-and-gizmos D1, the owner's B9: "нет возможности отзумиться в
//! превью чтобы поправить большой зум, или задать поворот").
//!
//! The canvas is shown at Fit or at a step of [`STEPS`] percent of the PROJECT's pixels, moved by a pan;
//! nothing is composed for it: the presented picture is drawn scaled. [`Viewer2d::canvas_rect`] is the one
//! place the canvas's rectangle comes from, for the picture and for every control drawn over it (the frame,
//! masks, effect handles, the title). Not stored (A26: "не запоминать"): a project opens at Fit.

use crate::canvas_view::{Axes, CanvasOpts, CanvasView, D2, DRect, PlainWheel};
use eframe::egui;

/// The zoom's steps, percent of the project's pixels.
pub const STEPS: [u16; 6] = [25, 33, 50, 100, 200, 400];
/// The part of the canvas kept inside the preview by the pan's clamp, per axis.
const KEEP: f32 = 0.1;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Zoom {
    #[default]
    Fit,
    Pct(u16),
}

impl Zoom {
    /// The corner button's text and the menu's: "Fit" or "33 %".
    pub fn label(self) -> String {
        match self {
            Zoom::Fit => crate::i18n::tr(crate::i18n::k::preview::zoom::FIT).to_string(),
            Zoom::Pct(z) => format!("{z} %"),
        }
    }

    /// The display texture's filter: nearest from 200 % up (a project pixel is a block), else the person's
    /// smoothing.
    pub fn smooth(self, smoothing: bool) -> bool {
        smoothing && !matches!(self, Zoom::Pct(z) if z >= 200)
    }
}

/// The preview's view (canvas-view D3): the shared [`CanvasView`] over the project's pixels — `Fit` is its sticky Frame
/// all, a percent is its zoom times the screen's points per pixel. Continuous within [`RANGE`]; the menu's and the keys'
/// steps are eased targets.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Viewer2d {
    pub view: CanvasView,
    /// A zoom asked before the preview was measured (a test's `at`): applied at the first frame.
    pending: Option<Zoom>,
    /// The frame it was last measured by: Fit and the percent are answered from it between frames.
    last: Option<Frame>,
    /// A pan asked before the preview was measured: applied with `pending`.
    pending_pan: Option<egui::Vec2>,
}

/// The continuous zoom's range, percent of the project's pixels.
pub const RANGE: (f32, f32) = (10.0, 800.0);

/// What the canvas is measured by: the preview's rectangle, the raster shown (the preview's quality), the
/// project's size and the screen's points per pixel.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Frame {
    pub rect: egui::Rect,
    pub raster: (u32, u32),
    pub project: (u32, u32),
    pub ppp: f32,
}

impl Frame {
    /// Fit's rectangle: the arithmetic `draw_preview` always had, bit for bit.
    pub fn fit(&self) -> egui::Rect {
        let (w, h) = (self.raster.0.max(1) as f32, self.raster.1.max(1) as f32);
        let scale = (self.rect.width() / w).min(self.rect.height() / h).max(0.05);
        egui::Rect::from_center_size(self.rect.center(), egui::vec2(w * scale, h * scale))
    }

    /// The percent Fit shows now.
    fn fit_pct(&self) -> f32 {
        self.fit().width() * self.ppp.max(0.1) / self.project.0.max(1) as f32 * 100.0
    }

    /// The canvas: the project's pixels.
    fn content(&self) -> DRect {
        DRect::new(D2::new(0.0, 0.0), D2::new(self.project.0.max(1) as f64, self.project.1.max(1) as f64))
    }

    /// Screen points per project pixel at `pct` percent.
    fn zoom_of(&self, pct: f32) -> f64 {
        pct as f64 / 100.0 / self.ppp.max(0.1) as f64
    }

    fn opts(&self) -> CanvasOpts {
        CanvasOpts {
            axes: Axes::Both,
            zoom: (self.zoom_of(RANGE.0), self.zoom_of(RANGE.1)),
            plain_wheel: PlainWheel::Pan,
            pad: 0.0,
            middle_pans: true,
            // a double click of the left button detaches the preview: Frame all is the middle button's
            double_frames: false,
            fit_max: f64::INFINITY,
            center: true,
        }
    }
}

impl Viewer2d {
    /// What the view shows, or goes to: Fit, or the percent of its target zoom.
    pub fn zoom(&self) -> Zoom {
        if let Some(z) = self.pending {
            return z;
        }
        if self.view.fit {
            return Zoom::Fit;
        }
        let ppp = self.last.map_or(1.0, |f| f.ppp.max(0.1)) as f64;
        Zoom::Pct((self.view.target_zoom().x * ppp * 100.0).round().clamp(1.0, u16::MAX as f64) as u16)
    }

    /// The canvas's rectangle as shown this frame. At rest on Fit it is Fit's own arithmetic, bit for bit; zoomed, a
    /// tenth of the canvas stays inside the preview (a resized or detached preview stays sane).
    pub fn canvas_rect(&mut self, f: &Frame) -> egui::Rect {
        self.last = Some(*f);
        if let Some(z) = self.pending.take() {
            self.view.frame_all(f.rect, f.content(), &f.opts(), false);
            if let Zoom::Pct(p) = z {
                let c = f.rect.center();
                self.view.zoom_by(f.zoom_of(p as f32) / self.view.zoom.x, c, f.rect, &f.opts());
                while self.view.advance(1.0, f.rect) {}
            }
        }
        self.view.refit(f.rect, f.content(), &f.opts());
        if let Some(p) = self.pending_pan.take() {
            let off = self.view.xf(f.rect).rect(f.content()).center() - f.rect.center();
            self.view.pan_by(p - off, &f.opts());
            self.view.fit = false;
        }
        if self.view.fit && !self.view.moving() {
            return f.fit();
        }
        let r = self.view.xf(f.rect).rect(f.content());
        if self.view.fit {
            return r;
        }
        // the pan's clamp: a tenth of the canvas stays in the preview on each axis
        let lim = |room: f32, s: f32| ((room + s) * 0.5 - KEEP * s).max(0.0);
        let off = r.center() - f.rect.center();
        let want = egui::vec2(
            off.x.clamp(-lim(f.rect.width(), r.width()), lim(f.rect.width(), r.width())),
            off.y.clamp(-lim(f.rect.height(), r.height()), lim(f.rect.height(), r.height())),
        );
        if want != off {
            self.view.pan_by(want - off, &f.opts());
            self.view.fit = false;
            return self.view.xf(f.rect).rect(f.content());
        }
        r
    }

    /// The canvas's centre from the preview's centre, screen points (zero at Fit). Read by the idle and layout tests.
    #[cfg_attr(not(test), allow(dead_code))]
    pub fn pan(&self) -> egui::Vec2 {
        match self.last {
            Some(f) if !self.view.fit => self.view.xf(f.rect).rect(f.content()).center() - f.rect.center(),
            _ => egui::Vec2::ZERO,
        }
    }

    /// Put the canvas's centre at `p` from the preview's centre (a test's scene; applied at the next measure).
    #[cfg(test)]
    pub fn set_pan(&mut self, p: egui::Vec2) {
        self.pending_pan = Some(p);
    }

    /// A viewer at `zoom`, centred.
    #[cfg(test)]
    pub fn at(zoom: Zoom) -> Viewer2d {
        Viewer2d { pending: Some(zoom), ..Viewer2d::default() }
    }

    /// Fit, eased from what is shown (`PreviewFit`, the corner's Fit).
    pub fn fit(&mut self) {
        self.pending = None;
        match self.last {
            Some(f) => self.view.frame_all(f.rect, f.content(), &f.opts(), true),
            None => self.view.fit = true,
        }
    }

    /// Go to `zoom`, eased, the canvas point under `at` staying under it.
    pub fn zoom_to(&mut self, zoom: Zoom, at: egui::Pos2, f: &Frame) {
        self.canvas_rect(f);
        match zoom {
            Zoom::Fit => self.fit(),
            Zoom::Pct(z) => {
                let factor = f.zoom_of(z as f32) / self.view.target_zoom().x;
                self.view.zoom_by(factor, at, f.rect, &f.opts());
            }
        }
    }

    /// One step in (`dir` > 0) or out from what is shown, around `at`; from Fit, the step past Fit's percent.
    pub fn step(&mut self, dir: i32, at: egui::Pos2, f: &Frame) {
        let now = match self.zoom() {
            Zoom::Pct(z) => z as f32,
            Zoom::Fit => f.fit_pct(),
        };
        let next = if dir > 0 {
            STEPS.iter().find(|s| **s as f32 > now + 0.01)
        } else {
            STEPS.iter().rev().find(|s| (**s as f32) < now - 0.01)
        };
        if let Some(z) = next {
            self.zoom_to(Zoom::Pct(*z), at, f);
        }
    }

    /// One step about `at`, in the frame last measured (a key over the preview).
    pub fn step_at(&mut self, dir: i32, at: egui::Pos2) {
        if let Some(f) = self.last {
            self.step(dir, at, &f);
        }
    }

    /// A screen move of the canvas; nothing at Fit (the wheel and a middle drag pan only a zoomed canvas).
    #[cfg_attr(not(test), allow(dead_code))]
    pub fn pan_by(&mut self, d: egui::Vec2, f: &Frame) -> bool {
        self.canvas_rect(f);
        if self.zoom() == Zoom::Fit || d == egui::Vec2::ZERO {
            return false;
        }
        let before = self.view.pan;
        self.view.pan_by(d, &f.opts());
        self.canvas_rect(f);
        self.view.pan != before
    }
}

impl crate::app::KtApp {
    /// Ctrl+wheel (a pinch) zooms around the pointer, the wheel and Shift+wheel pan, a middle drag pans: read
    /// while the pointer is over the preview. A click stays play/pause and a double click detach.
    pub(crate) fn viewer_gestures(&mut self, ui: &mut egui::Ui, f: &Frame) {
        // the shared canvas (canvas-view D1, D3): Ctrl+wheel and a pinch about the pointer, eased; the wheel and a middle
        // drag pan a zoomed canvas; a middle double click is Frame all. At Fit nothing pans: the pan is left to a zoom.
        let fit = self.viewer2d.view.fit && !self.viewer2d.view.moving();
        let mut opts = f.opts();
        if fit {
            opts.plain_wheel = PlainWheel::Parent;
            opts.middle_pans = false;
        }
        self.viewer2d.canvas_rect(f);
        self.viewer2d.view.show(ui, egui::Id::new("kt_preview_canvas"), f.rect, f.content(), &opts);
    }

    /// The zoom's button at the preview's lower right, "Fit" or "33 %", and its menu of the seven; drawn while
    /// the pointer is over the preview, the zoom is not Fit or the menu is open.
    pub(crate) fn viewer_corner(&mut self, ui: &mut egui::Ui, f: &Frame, zoomed: bool) {
        use crate::i18n::{k, tr};
        if !(zoomed || self.viewer_menu_open || ui.rect_contains_pointer(f.rect)) {
            return;
        }
        let text = self.viewer2d.zoom().label();
        let w = ui
            .painter()
            .layout_no_wrap(text.clone(), egui::TextStyle::Button.resolve(ui.style()), egui::Color32::WHITE)
            .size()
            .x
            + 16.0;
        let at = egui::Rect::from_min_size(f.rect.right_bottom() - egui::vec2(w + 8.0, 30.0), egui::vec2(w, 22.0));
        let resp = ui.put(at, egui::Button::new(text));
        crate::widgets::field_probe::note("preview.zoom", resp.rect);
        let resp = self.hint(resp, tr(k::preview::zoom::HINT));
        let (now, key) = (self.viewer2d.zoom(), self.start.controls.label(crate::controls::Cmd::PreviewFit).to_string());
        let mut pick = None;
        let body = egui::Popup::menu(&resp).align(egui::RectAlign::TOP_END).show(|ui| {
            for z in std::iter::once(Zoom::Fit).chain(STEPS.iter().map(|z| Zoom::Pct(*z))) {
                let mut b = egui::Button::new(z.label()).selected(z == now);
                if z == Zoom::Fit {
                    b = b.shortcut_text(key.clone());
                }
                let r = ui.add(b);
                let tag = match z {
                    Zoom::Fit => "fit".to_string(),
                    Zoom::Pct(p) => p.to_string(),
                };
                crate::widgets::field_probe::note(&format!("preview.zoom.{tag}"), r.rect);
                if r.clicked() {
                    pick = Some(z);
                }
            }
        });
        self.viewer_menu_open = body.is_some();
        if let Some(z) = pick {
            self.viewer2d.zoom_to(z, f.rect.center(), f);
        }
    }
}
