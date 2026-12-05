//! The preview's zoom and pan (preview-canvas-and-gizmos D1, the owner's B9: "нет возможности отзумиться в
//! превью чтобы поправить большой зум, или задать поворот").
//!
//! The canvas is shown at Fit or at a step of [`STEPS`] percent of the PROJECT's pixels, moved by a pan;
//! nothing is composed for it: the presented picture is drawn scaled. [`Viewer2d::canvas_rect`] is the one
//! place the canvas's rectangle comes from, for the picture and for every control drawn over it (the frame,
//! masks, effect handles, the title). Not stored (A26: "не запоминать"): a project opens at Fit.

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

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Viewer2d {
    pub zoom: Zoom,
    /// The canvas's centre from the preview's centre, screen points; unused at Fit.
    pub pan: egui::Vec2,
    /// The part of a percent Ctrl+wheel gathered below the whole one the zoom holds.
    acc: f32,
    /// The canvas as shown, gliding to the target (canvas-view-and-pick D3: the steps jumped, "дешевизна").
    glide: crate::canvas_view::Glide,
    /// A middle drag that began over the preview.
    mid: bool,
    /// The zoom shown last frame: a new one starts a glide.
    last: Option<Zoom>,
}

/// What the canvas is measured by: the preview's rectangle, the raster shown (the preview's quality), the
/// project's size and the screen's points per pixel.
#[derive(Debug, Clone, Copy)]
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

    /// The canvas's size at `z` percent: one project pixel takes `z/100` physical pixels.
    fn size_at(&self, z: u16) -> egui::Vec2 {
        let k = z as f32 / 100.0 / self.ppp.max(0.1);
        egui::vec2(self.project.0.max(1) as f32 * k, self.project.1.max(1) as f32 * k)
    }

    /// The percent Fit shows now.
    fn fit_pct(&self) -> f32 {
        self.fit().width() * self.ppp.max(0.1) / self.project.0.max(1) as f32 * 100.0
    }
}

/// The pan clamped so that a tenth of the canvas stays in `rect` on each axis.
fn clamp_pan(pan: egui::Vec2, size: egui::Vec2, rect: egui::Rect) -> egui::Vec2 {
    let lim = |r: f32, s: f32| ((r + s) * 0.5 - KEEP * s).max(0.0);
    egui::vec2(
        pan.x.clamp(-lim(rect.width(), size.x), lim(rect.width(), size.x)),
        pan.y.clamp(-lim(rect.height(), size.y), lim(rect.height(), size.y)),
    )
}

impl Viewer2d {
    /// The canvas's rectangle, the pan clamped in place (a resized or detached preview stays sane).
    pub fn canvas_rect(&mut self, f: &Frame) -> egui::Rect {
        match self.zoom {
            Zoom::Fit => f.fit(),
            Zoom::Pct(z) => {
                let size = f.size_at(z);
                self.pan = clamp_pan(self.pan, size, f.rect);
                egui::Rect::from_center_size(f.rect.center() + self.pan, size)
            }
        }
    }

    /// A viewer at `zoom`, centred.
    #[cfg(test)]
    pub fn at(zoom: Zoom) -> Viewer2d {
        Viewer2d { zoom, ..Viewer2d::default() }
    }

    pub fn fit(&mut self) {
        // the glide goes on: Fit is reached as smoothly as a step
        *self = Viewer2d { glide: self.glide, last: self.last, ..Viewer2d::default() };
    }

    /// Go to `zoom`, the canvas point under `at` staying under it.
    pub fn zoom_to(&mut self, zoom: Zoom, at: egui::Pos2, f: &Frame) {
        let old = self.canvas_rect(f);
        match zoom {
            Zoom::Fit => self.fit(),
            Zoom::Pct(z) => {
                let u = (at - old.min) / old.size().max(egui::vec2(1.0, 1.0));
                let size = f.size_at(z);
                let min = at - u * size;
                self.zoom = zoom;
                self.pan = clamp_pan(min + size * 0.5 - f.rect.center(), size, f.rect);
            }
        }
    }

    /// One step in (`dir` > 0) or out from what is shown, around `at`; from Fit, the step past Fit's percent.
    pub fn step(&mut self, dir: i32, at: egui::Pos2, f: &Frame) {
        let now = match self.zoom {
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

    /// A frame's `zoom_delta` (1 = none): the percent multiplied by it, continuously within the steps' range, around
    /// `at` (the menu's and the keys' steps stay targets). True when the zoom moved.
    pub fn gather(&mut self, delta: f32, at: egui::Pos2, f: &Frame) -> bool {
        if delta == 1.0 || delta <= 0.0 {
            return false;
        }
        let now = match self.zoom {
            Zoom::Pct(z) => z as f32 + self.acc,
            Zoom::Fit => f.fit_pct(),
        };
        let (lo, hi) = (STEPS[0] as f32, STEPS[STEPS.len() - 1] as f32);
        let want = (now * delta).clamp(lo, hi);
        let z = want.round();
        self.acc = want - z;
        let before = self.zoom;
        if before != Zoom::Pct(z as u16) {
            self.zoom_to(Zoom::Pct(z as u16), at, f);
        }
        self.zoom != before
    }

    /// The canvas as SHOWN this frame: gliding to [`Viewer2d::canvas_rect`]; a drag moves it at once.
    pub fn shown_rect(&mut self, ctx: &egui::Context, f: &Frame) -> egui::Rect {
        // a new zoom glides; a resized preview or a drag shows the canvas where it is at once
        if self.last != Some(self.zoom) {
            if self.last.is_some() {
                self.glide.start();
            }
            self.last = Some(self.zoom);
        }
        let target = self.canvas_rect(f);
        self.glide.step(ctx, target)
    }

    /// The wheel's or a middle drag's move, screen points; nothing at Fit.
    pub fn pan_by(&mut self, d: egui::Vec2, f: &Frame) -> bool {
        if self.zoom == Zoom::Fit || d == egui::Vec2::ZERO {
            return false;
        }
        let before = self.pan;
        self.pan += d;
        self.canvas_rect(f);
        self.pan != before
    }
}

impl crate::app::KtApp {
    /// Ctrl+wheel (a pinch) zooms around the pointer, the wheel and Shift+wheel pan, a middle drag pans: read
    /// while the pointer is over the preview. A click stays play/pause and a double click detach.
    pub(crate) fn viewer_gestures(&mut self, ui: &mut egui::Ui, f: &Frame) {
        // the shared canvas reading (canvas-view-and-pick D1): pointer-scoped, the wheel pans when zoomed
        let zoomed = self.viewer2d.zoom != Zoom::Fit;
        let mut mid = self.viewer2d.mid;
        let i = crate::canvas_view::read(ui, f.rect, &mut mid, [zoomed, zoomed]);
        self.viewer2d.mid = mid;
        if let Some(at) = i.at {
            self.viewer2d.gather(i.zoom, at, f);
        }
        if self.viewer2d.pan_by(i.pan, f) {
            self.viewer2d.glide.jump();
        }
    }

    /// The zoom's button at the preview's lower right, "Fit" or "33 %", and its menu of the seven; drawn while
    /// the pointer is over the preview, the zoom is not Fit or the menu is open.
    pub(crate) fn viewer_corner(&mut self, ui: &mut egui::Ui, f: &Frame, zoomed: bool) {
        use crate::i18n::{k, tr};
        if !(zoomed || self.viewer_menu_open || ui.rect_contains_pointer(f.rect)) {
            return;
        }
        let text = self.viewer2d.zoom.label();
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
        let (now, key) = (self.viewer2d.zoom, self.start.controls.label(crate::controls::Cmd::PreviewFit).to_string());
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
