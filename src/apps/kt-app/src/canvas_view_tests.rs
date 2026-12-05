//! The shared canvas view (canvas-view D1): its ease, its anchor and Frame all, by arithmetic and through egui's input.

use crate::canvas_view::{Axes, CanvasOpts, CanvasView, D2, DRect, PlainWheel};
use eframe::egui;

fn opts(axes: Axes) -> CanvasOpts {
    CanvasOpts { axes, zoom: (1e-9, 1e3), plain_wheel: PlainWheel::Parent, pad: 10.0, middle_pans: true, double_frames: true, fit_max: f64::INFINITY, center: true }
}

fn rect(x0: f32, y0: f32, x1: f32, y1: f32) -> egui::Rect {
    egui::Rect::from_min_max(egui::pos2(x0, y0), egui::pos2(x1, y1))
}

/// Test t4412 (canvas-view-and-pick D1, canvas-view D1.3): the ease converges and never overshoots, whatever the frame
/// time — 1/60, a stalled 0.1, the clamp's 0.25, alternating (R.9: an explicit scheme flew off at a long frame).
#[test]
fn t4412_a_glide_converges_at_any_frame_time() {
    let viewport = rect(0.0, 0.0, 800.0, 400.0);
    let o = opts(Axes::Both);
    for dts in [vec![1.0 / 60.0], vec![0.1], vec![0.25], vec![1.0 / 60.0, 0.25, 1.0 / 30.0]] {
        let mut v = CanvasView::default();
        v.frame_all(viewport, DRect::new(D2::new(0.0, 0.0), D2::new(400.0, 200.0)), &o, false);
        let start = v.zoom.x;
        v.zoom_by(4.0, egui::pos2(300.0, 100.0), viewport, &o);
        let target = start * 4.0;
        let mut n = 0;
        while v.advance(dts[n % dts.len()], viewport) {
            assert!(v.zoom.x <= target * (1.0 + 1e-9) && v.zoom.x >= start * (1.0 - 1e-9), "the zoom left its way at frame {n} ({dts:?})");
            n += 1;
            assert!(n < 10_000, "no end with {dts:?}");
        }
        assert_eq!(v.zoom.x, target, "the ease does not end on its target ({dts:?})");
    }
}

/// Test t4413 (canvas-view-and-pick D1, canvas-view D1.3, D1.5): a zoom keeps the canvas point under the pointer; Frame
/// all fits the content inside the margin and is sticky until a zoom.
#[test]
fn t4413_a_zoom_is_anchored_and_frame_all_fits() {
    let viewport = rect(0.0, 0.0, 800.0, 400.0);
    let o = opts(Axes::Both);
    let content = DRect::new(D2::new(-50.0, -20.0), D2::new(1950.0, 380.0));
    let mut v = CanvasView::default();
    v.frame_all(viewport, content, &o, false);
    let shown = v.xf(viewport).rect(content);
    assert!(viewport.shrink(9.9).contains_rect(shown), "Frame all left the content outside: {shown:?}");
    assert!((shown.width() - 780.0).abs() < 0.01 || (shown.height() - 380.0).abs() < 0.01, "Frame all does not fill an axis");
    assert!(v.fit, "Frame all is sticky");
    let at = egui::pos2(613.0, 171.0);
    let under = v.xf(viewport).canvas(at);
    v.zoom_by(1.7, at, viewport, &o);
    while v.advance(1.0 / 60.0, viewport) {}
    let now = v.xf(viewport).canvas(at);
    assert!((now.x - under.x).abs() < 1e-6 && (now.y - under.y).abs() < 1e-6, "the point under the pointer moved");
    assert!(!v.fit, "a zoom leaves Frame all");
}

/// Test t4438 (canvas-view D1.1, D1.3): over a ten-hour time axis (3.24·10⁹ ticks), three notches at a pointer: at every
/// frame of the ease the canvas point under the pointer stays within half a pixel of the pointer; the zoom ends at 1.2³
/// of the start; the ease then ends.
/// - **PATH** (the view's arithmetic under the timeline's and the curves' Ctrl+wheel)
#[test]
fn t4438_the_anchor_holds_through_the_ease_on_a_long_axis() {
    let viewport = rect(200.0, 0.0, 1400.0, 300.0);
    let o = opts(Axes::X);
    let ten_hours = 10.0 * 3600.0 * 90_000.0;
    let content = DRect::new(D2::new(0.0, 0.0), D2::new(ten_hours, 300.0));
    let mut v = CanvasView::default();
    v.frame_all(viewport, content, &o, false);
    let start = v.zoom.x;
    let at = egui::pos2(951.3, 120.0);
    let c = v.xf(viewport).canvas(at);
    v.zoom_by(crate::canvas_view::NOTCH.powi(3), at, viewport, &o);
    let mut frames = 0;
    while v.advance(1.0 / 60.0, viewport) {
        let p = v.xf(viewport).pos(c);
        assert!((p.x - at.x).abs() < 0.5, "frame {frames}: the point under the pointer drifted to {p:?} from {at:?}");
        frames += 1;
    }
    assert!(frames > 2, "scene guard: the zoom eased over frames ({frames})");
    assert!((v.zoom.x / start - 1.2f64.powi(3)).abs() < 1e-9, "the zoom does not end at 1.2³: {}", v.zoom.x / start);
    assert!(!v.moving(), "the ease did not end");
    assert_eq!(v.zoom.y, 1.0, "a time view zoomed its other axis");
}

/// Test t4439 (canvas-view D1.2, D1.3): through egui's input, Ctrl+wheel notches zoom the canvas wherever the pointer is
/// over it — over a child widget too — and are taken out of the input; after the ease no frame is asked.
/// - **PATH** (the view's reading under every canvas: Ctrl+wheel over a node of the graph zooms like over its background)
#[test]
fn t4439_notches_zoom_over_a_child_and_the_ease_then_rests() {
    let ctx = egui::Context::default();
    let id = egui::Id::new("t4439");
    let content = DRect::new(D2::new(0.0, 0.0), D2::new(1000.0, 500.0));
    let o = opts(Axes::Both);
    let screen = rect(0.0, 0.0, 1000.0, 600.0);
    let mut view = CanvasView::default();
    let mut frame = |events: Vec<egui::Event>, view: &mut CanvasView| -> (bool, Vec<egui::Event>) {
        let raw = egui::RawInput { screen_rect: Some(screen), events, predicted_dt: 1.0 / 60.0, ..Default::default() };
        let mut left = Vec::new();
        let out = ctx.run_ui(raw, |ui| {
            let viewport = rect(100.0, 100.0, 900.0, 500.0);
            view.show(ui, id, viewport, content, &o);
            // a child over the canvas: a button the pointer rests on
            ui.put(rect(400.0, 250.0, 520.0, 290.0), egui::Button::new("node"));
            left = ui.input(|i| i.events.clone());
        });
        let mut out = out;
        out.textures_delta.clear();
        let asks = out.viewport_output.values().any(|v| v.repaint_delay < std::time::Duration::from_secs(1));
        (asks, left)
    };
    let over_child = egui::pos2(450.0, 270.0);
    frame(vec![egui::Event::PointerMoved(over_child)], &mut view);
    frame(vec![], &mut view);
    let start = view.zoom.x;
    let wheel = egui::Event::MouseWheel {
        unit: egui::MouseWheelUnit::Line,
        delta: egui::vec2(0.0, 1.0),
        modifiers: egui::Modifiers::CTRL,
        phase: egui::TouchPhase::Move,
    };
    let (_, left) = frame(vec![wheel.clone(), wheel.clone(), wheel], &mut view);
    assert!(!left.iter().any(|e| matches!(e, egui::Event::MouseWheel { .. })), "the notches the canvas used were left in the input");
    let deadline = kt_time::test_deadline();
    let mut asks = true;
    while view.moving() {
        asks = frame(vec![], &mut view).0;
        assert!(std::time::Instant::now() < deadline, "the ease never ended");
    }
    assert!((view.zoom.x / start - 1.2f64.powi(3)).abs() < 1e-6, "three notches over a child did not zoom 1.2³: {}", view.zoom.x / start);
    let _ = asks;
    let (rests, _) = frame(vec![], &mut view);
    assert!(!rests, "a frame is asked after the ease ended");
}
