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
    let frame = |events: Vec<egui::Event>, view: &mut CanvasView| -> (bool, Vec<egui::Event>) {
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

/// One canvas of `CANVASES` in the harness: how it opens, where its content stands and how a person frames it.
struct Case {
    name: &'static str,
    open: fn() -> egui_kittest::Harness<'static, crate::app::KtApp>,
    /// The screen rect of the content the gestures are judged by.
    content: fn(&egui_kittest::Harness<'static, crate::app::KtApp>) -> egui::Rect,
    /// The canvas's viewport.
    viewport: fn(&egui_kittest::Harness<'static, crate::app::KtApp>) -> egui::Rect,
    /// A point over a child of the canvas (a node, the frame over the picture, a key, an event) and one over empty
    /// canvas.
    child: fn(&egui_kittest::Harness<'static, crate::app::KtApp>) -> egui::Pos2,
    empty: fn(&egui_kittest::Harness<'static, crate::app::KtApp>) -> egui::Pos2,
    /// Frame all as a person does it here.
    frame_all: fn(&mut egui_kittest::Harness<'static, crate::app::KtApp>),
}

/// Frames until the canvas stands and asks no frame: an ease asks every frame while it moves, and nothing after.
fn rest(h: &mut egui_kittest::Harness<'static, crate::app::KtApp>, what: &str) {
    let deadline = kt_time::test_deadline();
    loop {
        h.step();
        if !crate::layout_tests::asks_frame(h) {
            return;
        }
        assert!(std::time::Instant::now() < deadline, "{what}: the canvas never came to rest");
    }
}

fn ctrl_wheel(h: &mut egui_kittest::Harness<'static, crate::app::KtApp>, at: egui::Pos2, notches: f32) {
    h.hover_at(at);
    h.step();
    h.event(egui::Event::MouseWheel {
        unit: egui::MouseWheelUnit::Line,
        delta: egui::vec2(0.0, notches),
        modifiers: egui::Modifiers::CTRL,
        phase: egui::TouchPhase::Move,
    });
}

fn middle_drag(h: &mut egui_kittest::Harness<'static, crate::app::KtApp>, from: egui::Pos2, by: egui::Vec2) {
    h.hover_at(from);
    h.step();
    h.event(egui::Event::PointerButton { pos: from, button: egui::PointerButton::Middle, pressed: true, modifiers: egui::Modifiers::NONE });
    h.step();
    for n in 1..=8 {
        h.hover_at(from + by * (n as f32 / 8.0));
        h.step();
    }
    h.event(egui::Event::PointerButton { pos: from + by, button: egui::PointerButton::Middle, pressed: false, modifiers: egui::Modifiers::NONE });
    h.step();
}

fn cases() -> Vec<Case> {
    use crate::node_editor_tests as ne;
    use egui_kittest::kittest::Queryable;
    fn graph_nodes() -> egui::Rect {
        (0..7).filter_map(|i| crate::widgets::field_probe::rect_of(&format!("fx.node.{i}"))).fold(egui::Rect::NOTHING, |a, r| a.union(r))
    }
    fn graph() -> egui::Rect {
        crate::widgets::field_probe::rect_of("fx.graph").expect("the graph")
    }
    fn keys(h: &egui_kittest::Harness<'static, crate::app::KtApp>) -> egui::Rect {
        let v = h.state().fx_editors[0].auto_views.get(&(kt_model::ClipId(1), 0)).expect("the lane's view");
        let pts: Vec<egui::Pos2> = v.key_marks.iter().filter(|m| m.0 == 0).map(|m| m.2).collect();
        egui::Rect::from_points(&pts).expand2(egui::vec2(0.0, 4.0))
    }
    fn lane() -> egui::Rect {
        crate::widgets::field_probe::rect_of("auto.graph").expect("the lane's graph")
    }
    fn clip2(h: &egui_kittest::Harness<'static, crate::app::KtApp>) -> egui::Rect {
        let g = h.state().tl_geom.clone().expect("the timeline");
        let y = g.lane_y(kt_model::ClipKind::Video, 0, 0.5);
        egui::Rect::from_x_y_ranges(g.tick_to_x(100_000)..=g.tick_to_x(150_000), y - 4.0..=y + 4.0)
    }
    vec![
        Case {
            name: "graph",
            open: || {
                crate::plugins::install();
                // a short step: egui's double click is two clicks within 0.3 s of the harness's clock
                let mut h = ne::fx_harness_on(crate::layout_tests::harness_lang_dt(crate::i18n::Lang::Ru, Some(0.02)), ne::six());
                ne::settle_graph(&mut h);
                ne::widen(&mut h, 700.0);
                h
            },
            // one node: a node panned out of the canvas publishes no fresh rect
            content: |_| ne::graph_node(3),
            viewport: |_| graph(),
            child: |_| ne::graph_node(3).center(),
            empty: |_| ne::empty_spot(7),
            frame_all: |h| {
                let g = graph();
                // a double click on empty canvas, then the button: both are Frame all
                let p = ne::empty_spot(7);
                h.hover_at(p);
                h.step();
                for _ in 0..2 {
                    for pressed in [true, false] {
                        h.event(egui::Event::PointerButton { pos: p, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE });
                    }
                    h.step();
                }
                rest(h, "graph: the double click");
                assert!(g.expand(0.5).contains_rect(graph_nodes()), "graph: a double click on empty canvas did not frame every node");
                ne::middle_drag_by(h, p, egui::vec2(120.0, 0.0));
                h.get_by_label(crate::i18n::tr(crate::i18n::k::fx::graph::FIT)).click();
                rest(h, "graph: Frame all");
                assert!(g.expand(0.5).contains_rect(graph_nodes()), "graph: Frame all did not frame every node");
            },
        },
        Case {
            name: "preview",
            open: || {
                let (mut h, _) = crate::layout_tests::harness_geom_ctl();
                rest(&mut h, "preview: open");
                h
            },
            content: |h| h.state().preview_img_rect,
            viewport: |h| h.state().preview_img_rect.union(crate::widgets::field_probe::rect_of("mask.picture").unwrap_or(egui::Rect::NOTHING)),
            child: |h| h.state().preview_img_rect.center(),
            empty: |h| h.state().preview_img_rect.lerp_inside(egui::vec2(0.9, 0.85)),
            frame_all: |h| {
                // Shift with the numpad's 0 under NumLock arrives as Insert
                for pressed in [true, false] {
                    h.event(egui::Event::Key { key: egui::Key::Insert, physical_key: Some(egui::Key::Num0), pressed, repeat: false, modifiers: egui::Modifiers::SHIFT });
                }
            },
        },
        Case {
            name: "curves",
            open: || {
                let mut h = crate::layout_tests::harness_with_fx_window();
                h.state_mut().auto_axis_linked = false;
                rest(&mut h, "curves: open");
                h
            },
            content: keys,
            viewport: |_| lane(),
            child: |h| {
                let v = h.state().fx_editors[0].auto_views.get(&(kt_model::ClipId(1), 0)).expect("the lane's view");
                v.key_marks.iter().find(|m| m.0 == 0 && m.1 == 1).map(|m| m.2).expect("a key")
            },
            empty: |_| {
                let l = lane();
                egui::pos2(l.left() + l.width() * 0.85, l.bottom() - 10.0)
            },
            frame_all: |h| {
                let g = lane();
                let fit = h
                    .query_all_by_label(crate::icons::ARROWS_OUT)
                    .filter(|n| n.rect().bottom() <= g.top() && n.rect().left() >= g.left() - 1.0 && n.rect().right() <= g.right() + 1.0)
                    .max_by(|a, b| a.rect().bottom().total_cmp(&b.rect().bottom()))
                    .expect("the lane's fit button")
                    .rect()
                    .center();
                for pressed in [true, false] {
                    h.event(egui::Event::PointerButton { pos: fit, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE });
                }
            },
        },
        Case {
            name: "timeline",
            open: || crate::layout_tests::harness_three_clips_dt(None).0,
            content: clip2,
            viewport: |h| h.state().tl_geom.clone().expect("the timeline").rect,
            child: |h| clip2(h).center(),
            empty: |h| {
                let g = h.state().tl_geom.clone().expect("the timeline");
                egui::pos2(g.tick_to_x(175_000), g.lane_y(kt_model::ClipKind::Video, 0, 0.5))
            },
            frame_all: |h| h.state_mut().zoom_fit(),
        },
    ]
}

/// t4447 (canvas-view D6): every canvas of `CANVASES` answers every gesture by the content's screen rect — Ctrl+wheel
/// over a child and over empty canvas zooms about the pointer, a middle drag pans, Frame all fits (Shift with the
/// numpad's 0 on the preview) — and rests after each; a file that holds a `CanvasView` is in the list.
/// - **PATH** open the effects window, the preview, an automation lane and the timeline in turn → in each, Ctrl+wheel
///   over a child and over empty space zooms around the pointer, a middle drag pans, Frame all fits, Shift with the
///   numpad's 0 fits where it is bound
#[test]
fn t4447_every_canvas_answers_every_gesture_and_rests() {
    // the registry holds every holder of the shared view
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let listed: Vec<&str> = crate::canvas_view::CANVASES.iter().flat_map(|c| c.1.iter().copied()).collect();
    for e in std::fs::read_dir(&dir).expect("the sources") {
        let p = e.expect("an entry").path();
        let name = p.file_name().and_then(|n| n.to_str()).unwrap_or_default().to_string();
        if !name.ends_with(".rs") || name.ends_with("_tests.rs") || name == "canvas_view.rs" {
            continue;
        }
        let text = std::fs::read_to_string(&p).expect("a source");
        let text = text.split("\n#[cfg(test)]").next().unwrap_or_default();
        if text.contains("CanvasView") {
            assert!(listed.contains(&name.as_str()), "{name} holds a CanvasView and is not in CANVASES");
        }
    }
    let cases = cases();
    assert_eq!(
        cases.iter().map(|c| c.name).collect::<Vec<_>>(),
        crate::canvas_view::CANVASES.iter().map(|c| c.0).collect::<Vec<_>>(),
        "every entry of CANVASES has its case"
    );
    for c in cases {
        if c.name == "preview" && crate::layout_tests::no_device() {
            continue;
        }
        let mut h = (c.open)();
        rest(&mut h, c.name);
        // Ctrl+wheel over a child, then over empty canvas: the point under the pointer stays, the content scales
        for (spot, notches, grows) in [((c.child)(&h), 2.0, true), ((c.empty)(&h), -1.0, false)] {
            let r0 = (c.content)(&h);
            let u = (spot.x - r0.left()) / r0.width();
            ctrl_wheel(&mut h, spot, notches);
            rest(&mut h, c.name);
            let r = (c.content)(&h);
            let held = r.left() + u * r.width();
            assert!((held - spot.x).abs() < 1.5, "{}: the content point under the pointer moved: {} → {held}", c.name, spot.x);
            if grows {
                assert!(r.width() > r0.width() * 1.2, "{}: Ctrl+wheel over a child did not zoom in: {r0:?} → {r:?}", c.name);
            } else {
                assert!(r.width() < r0.width() * 0.95, "{}: Ctrl+wheel over empty canvas did not zoom out: {r0:?} → {r:?}", c.name);
            }
        }
        // a middle drag pans
        let r0 = (c.content)(&h);
        let from = (c.empty)(&h);
        middle_drag(&mut h, from, egui::vec2(-40.0, 0.0));
        rest(&mut h, c.name);
        let r = (c.content)(&h);
        assert!((r.left() - (r0.left() - 40.0)).abs() < 1.5, "{}: the middle drag did not pan: {r0:?} → {r:?}", c.name);
        // Frame all
        (c.frame_all)(&mut h);
        rest(&mut h, c.name);
        let (r, vp) = ((c.content)(&h), (c.viewport)(&h));
        assert!(
            r.left() >= vp.left() - 0.5 && r.right() <= vp.right() + 0.5,
            "{}: Frame all left the content out: {r:?} in {vp:?}",
            c.name
        );
    }
}
