//! The curve editor of a plugin's curve rows (color-curves D5, capability `ui-controls`): ONE
//! rectangle with the curves as tabs inside it (rule 13: a second graph does not get a second
//! strip), the selected curve's points on a fixed 0..1 square — the diagonal is "do nothing" and
//! the axes NEVER rescale. A colour curve is NOT a keyframe curve: its axis is a value, and the
//! rule of the one widget names KEYFRAME editors (the rule book, the automation section). The
//! point gestures are the shared `point_gestures` (D6): the same grab zone, the same press rule
//! as the keyframe graph. Everything is written through `PluginSlot::set_curve` — the slot's own
//! storage — so one gesture is the window session's one undo step, like any base edit.

use eframe::egui::{self, Color32, Pos2, Stroke, pos2};
use kt_model::{FxInstance, ParamType, PluginSlot};
use kt_plugin_api::curve::{curve_at, normalize, shape_of, CurveShape};
use kt_plugin_api::MAX_CURVE_POINTS;

use crate::i18n::{k, tr};

/// The tab colours: the selected curve in its own colour, no labels — the colour of the line is
/// the label (D5; the checklist's rule 9). The four tone rows keep the industry's colours.
fn row_color(name: &str) -> Color32 {
    match name {
        "luma" => Color32::WHITE,
        "red" => Color32::from_rgb(231, 76, 60),
        "green" => Color32::from_rgb(46, 204, 113),
        "blue" => Color32::from_rgb(52, 152, 219),
        "hue_hue" => Color32::from_rgb(232, 67, 147),
        "hue_sat" => Color32::from_rgb(230, 126, 34),
        "hue_lum" => Color32::from_rgb(26, 188, 156),
        "lum_sat" => Color32::from_rgb(241, 196, 15),
        "sat_sat" => Color32::from_rgb(155, 89, 182),
        _ => Color32::from_gray(160),
    }
}

/// Whether the slot's form is this editor: any passport row of a curve type (a slot without one
/// is the numeric grid's).
pub fn is_curves(f: &FxInstance) -> bool {
    matches!(f, FxInstance::Plugin(p) if p.specs().iter().any(|s| matches!(s.ty, ParamType::Curve { .. })))
}

/// The curve rows in passport order: (name, cyclic, shape).
type RowName = std::borrow::Cow<'static, str>;

fn rows(p: &PluginSlot) -> Vec<(RowName, bool, CurveShape)> {
    p.specs()
        .iter()
        .filter_map(|s| match s.ty {
            ParamType::Curve { cyclic } => Some((s.name.clone(), cyclic, shape_of(&s.name, cyclic))),
            _ => None,
        })
        .collect()
}

/// The tab's caption from the catalog; a row this build has no word for is drawn by its passport
/// name — the passport's text is data, like a published handle's name (t684's rule).
fn tab_label(name: &str) -> std::borrow::Cow<'static, str> {
    match name {
        "luma" => tr(k::fx::CURVE_TAB_LUMA).into(),
        "red" => tr(k::fx::CURVE_TAB_RED).into(),
        "green" => tr(k::fx::CURVE_TAB_GREEN).into(),
        "blue" => tr(k::fx::CURVE_TAB_BLUE).into(),
        "hue_hue" => tr(k::fx::CURVE_TAB_HUE_HUE).into(),
        "hue_sat" => tr(k::fx::CURVE_TAB_HUE_SAT).into(),
        "hue_lum" => tr(k::fx::CURVE_TAB_HUE_LUM).into(),
        "lum_sat" => tr(k::fx::CURVE_TAB_LUM_SAT).into(),
        "sat_sat" => tr(k::fx::CURVE_TAB_SAT_SAT).into(),
        other => std::borrow::Cow::Owned(other.to_string()),
    }
}

/// What the X axis of a row reads: a hue (the ring strip under the square), a saturation (the
/// colour ramp) or a value (the grey ramp). The hue-tab trio reads the hue; `lum_sat` the luma;
/// `sat_sat` the saturation (design D4's table).
fn x_axis_kind(name: &str) -> Axis {
    match name {
        "hue_hue" | "hue_sat" | "hue_lum" => Axis::Hue,
        "sat_sat" => Axis::Sat,
        _ => Axis::Value,
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Axis {
    Hue,
    Value,
    Sat,
}

/// The editor's selection, in the window's memory: which tab, which point of it.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
struct Sel {
    tab: usize,
    point: Option<usize>,
}

/// RGB (each 0..255) to HSV: hue in turns 0..1, saturation and value 0..1 — the same HSV the
/// pass computes (`color_curves.wgsl`).
fn rgb_to_hsv(r: u8, g: u8, b: u8) -> (f64, f64, f64) {
    let (r, g, b) = (r as f64 / 255.0, g as f64 / 255.0, b as f64 / 255.0);
    let mx = r.max(g).max(b);
    let mn = r.min(g).min(b);
    let d = mx - mn;
    let s = if mx > 0.0 { d / mx } else { 0.0 };
    let h = if d <= 0.0 {
        0.0
    } else if mx == r {
        (((g - b) / d) / 6.0 + 1.0) % 1.0
    } else if mx == g {
        ((b - r) / d + 2.0) / 6.0
    } else {
        ((r - g) / d + 4.0) / 6.0
    };
    (h, s, mx)
}

/// The program's integer luma of a colour (the tone stage's `(77r + 150g + 29b) / 256`), as the
/// curve's 0..1 coordinate.
fn luma01(r: u8, g: u8, b: u8) -> f64 {
    ((77 * r as u32 + 150 * g as u32 + 29 * b as u32) / 256) as f64 / 255.0
}

pub fn draw(
    ui: &mut egui::Ui,
    f: &mut FxInstance,
    hover: &mut Option<String>,
) -> crate::widgets::ParamsChanged {
    let mut ch = crate::widgets::ParamsChanged::default();
    let FxInstance::Plugin(p) = f else { return ch };
    let tab_row = rows(p);
    if tab_row.is_empty() {
        return ch;
    }
    let sel_id = ui.id().with("curves_sel");
    let mut sel: Sel = ui.data(|d| d.get_temp::<Sel>(sel_id)).unwrap_or_default();
    if sel.tab >= tab_row.len() {
        sel.tab = 0;
    }

    // --- the gestures' home: the square is allocated below; its state -------------------------
    let (name, cyclic, shape) = tab_row[sel.tab].clone();

    // --- the eyedropper at the LEFT of the tab row; the nine tabs inside ONE rectangle; the
    // reset of the selected curve at the row's end (D5, D7) ------------------------------------
    let armed_on_hue = matches!(x_axis_kind(&name), Axis::Hue);
    ui.horizontal(|ui| {
        let pick = crate::eyedropper::button(ui, egui::Id::new(("curves_pick", p.id.as_str())), Some("curves.pick"));
        if let Some(rgb) = pick {
            sel.point = place_pick(p, &tab_row, rgb, sel.tab);
            ch.base = true;
        }
        // the tab row scrolls at a narrow width and never wraps into a second strip (D5); the
        // drag-to-scroll sensor is OFF — it steals the presses of the tabs on a touch-screen
        // input (the harness reports one), and a drag on a tab row is nothing a person does
        egui::ScrollArea::horizontal()
            .scroll_source(egui::containers::scroll_area::ScrollSource {
                drag: egui::containers::scroll_area::DragScroll::Never,
                ..Default::default()
            })
            .show(ui, |ui| {
            ui.horizontal(|ui| {
                for (i, (rname, _, _)) in tab_row.iter().enumerate() {
                    let tb = ui.selectable_label(sel.tab == i, tab_label(rname));
                    crate::widgets::field_probe::note(&format!("curves.tab.{}", rname), tb.rect);
                    // the click is asked BY LAYER (`contains_pointer`), not by `tb.clicked()`:
                    // egui's hover can be suppressed on a row inside a scroll area (a window or
                    // a canvas layer standing over it — the checklist's rule 33), and the press
                    // must reach the target the first time (rule 1). A drag's release is not a
                    // click (`button_clicked` is false after a threshold drag).
                    let tab_click = tb.contains_pointer()
                        && ui.input(|i| i.pointer.button_clicked(egui::PointerButton::Primary));
                    if tab_click {
                        sel.tab = i;
                        sel.point = None;
                    }
                }
            });
        });
        // the reset of the selected curve (D5) — an empty list clears the field: the curve at rest
        // IS the neutral and the file writes nothing. It stands at the END of the tab row, AFTER
        // the scrolling tabs: always reachable (rule 28 — nothing created is a dead end; inside
        // the scrolling row it could sit past the card's clip for good)
        let rb = ui.small_button(tr(k::fx::CURVE_RESET));
        crate::widgets::field_probe::note("curves.reset", rb.rect);
        let reset_click = rb.contains_pointer()
            && ui.input(|i| i.pointer.button_clicked(egui::PointerButton::Primary));
        if reset_click {
            let (rname, _, _) = &tab_row[sel.tab];
            p.set_curve(rname, &[]);
            sel.point = None;
            ch.base = true;
        }
    });
    if crate::eyedropper::armed() {
        // the mode's hint stands while armed, wherever the pointer is; on the Hue tabs it says
        // where the colour is taken from (D7's honesty line, the ui-reach delta)
        let hint = if armed_on_hue { tr(k::fx::CURVE_HINT_PICK_HUE) } else { tr(k::fx::CURVE_HINT_PICK) };
        *hover = Some(hint.to_string());
    }
    let mut pts = p.get_curve(&name).unwrap_or_else(|| shape.neutral());
    let _ = cyclic;

    // --- the header: the selected point's X and Y in codes 0..255 (the keyboard's way, D5) -----
    if let Some(pi) = sel.point {
        if pi >= pts.len() {
            sel.point = None;
        } else {
            let (xc, yc) = ((pts[pi][0] * 255.0).round() as i32, (pts[pi][1] * 255.0).round() as i32);
            let mut changed = false;
            // the codes ride the shared number row (t779: a number of its own carries a second
            // set of limits and a second unit); the probes keep the live walk's aims
            // (`curves.x` / `curves.y`), the disabled states keep the shape's doors
            let code_row = |probe: &'static str| crate::widgets::NumRow {
                label: "",
                probe,
                unit: kt_model::ParamUnit::None,
                min: 0.0,
                max: 255.0,
                step: 1.0,
                slider: None,
            };
            ui.horizontal(|ui| {
                let mut x_code = xc as f64;
                let fx = ui
                    .add_enabled_ui(point_x_free(&pts, pi, shape), |ui| {
                        crate::widgets::plain_row(ui, &code_row("curves.x"), &mut x_code)
                    })
                    .inner;
                if fx.changed()
                    && let Some(nx) = clamp_x(&pts, pi, x_code.round() / 255.0, shape)
                {
                    pts[pi][0] = nx;
                    changed = true;
                }
                ui.label(tr(k::fx::CURVE_X));
                let mut y_code = yc as f64;
                let fy = ui
                    .add_enabled_ui(point_y_free(&pts, pi, shape), |ui| {
                        crate::widgets::plain_row(ui, &code_row("curves.y"), &mut y_code)
                    })
                    .inner;
                if fy.changed() {
                    pts[pi][1] = y_code.round() / 255.0;
                    changed = true;
                }
                ui.label(tr(k::fx::CURVE_Y));
            });
            if changed {
                // THE MODEL DOOR: without this write the typed code updated only the local
                // points and was lost on the frame's end (row 1473's root cause) — the field's
                // changed() flag alone does not write the slot's storage
                pts = normalize(&pts);
                sel.point = Some(pi.min(pts.len().saturating_sub(1)));
                p.set_curve(&name, &pts);
                ch.base = true;
            }
        }
    }

    // --- the square: the side is the lesser of the form's width and 320 logical px; both axes
    // 0..1 and never rescaled (D5) ------------------------------------------------------------
    let side = ui.available_width().min(320.0).max(120.0);
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(side, side), egui::Sense::click_and_drag());
    let pn = ui.painter_at(rect);
    pn.rect_filled(rect, 2.0, Color32::from_gray(20));
    for q in 1..4 {
        let t = q as f32 / 4.0;
        pn.line_segment(
            [pos2(rect.left() + side * t, rect.top()), pos2(rect.left() + side * t, rect.bottom())],
            Stroke::new(1.0, Color32::from_gray(38)),
        );
        pn.line_segment(
            [pos2(rect.left(), rect.top() + side * t), pos2(rect.right(), rect.top() + side * t)],
            Stroke::new(1.0, Color32::from_gray(38)),
        );
    }
    // the faint diagonal: "do nothing" — it never moves, because the axes never rescale
    pn.line_segment(
        [pos2(rect.left(), rect.bottom()), pos2(rect.right(), rect.top())],
        Stroke::new(1.0, Color32::from_gray(55)),
    );

    let to_screen = |pt: [f32; 2]| -> Pos2 { pos2(rect.left() + pt[0] * side, rect.bottom() - pt[1] * side) };

    // the curves: the selected tab in its colour, 2 px; on a tone tab the other three tone curves
    // faint — the Photoshop way, to see where the channels part (D5)
    let active_tone = matches!(shape, CurveShape::Tone);
    for (i, (rname, _rc, rshape)) in tab_row.iter().enumerate() {
        if i != sel.tab && !(active_tone && matches!(rshape, CurveShape::Tone)) {
            continue;
        }
        let rpts = p.get_curve(rname).unwrap_or_else(|| rshape.neutral());
        let col = if i == sel.tab { row_color(rname) } else { Color32::from_gray(70) };
        let w = if i == sel.tab { 2.0 } else { 1.0 };
        let n = 128;
        let mut prev: Option<Pos2> = None;
        for k in 0..=n {
            let x = k as f64 / n as f64;
            let y = curve_at(*rshape, &rpts, x);
            let sp = to_screen([x as f32, y as f32]);
            if let Some(pp) = prev {
                pn.line_segment([pp, sp], Stroke::new(w, col));
            }
            prev = Some(sp);
        }
    }

    // the points of the active curve: 4 px circles; the selected white with a ring, a hovered one
    // ringed (D5)
    let marks: Vec<[f32; 2]> = pts.iter().map(|q| [q[0] as f32, q[1] as f32]).collect();
    let hovered = resp.hover_pos().and_then(|hp| crate::point_gestures::hit(&marks, hp, to_screen));
    for (i, q) in pts.iter().enumerate() {
        let sp = to_screen([q[0] as f32, q[1] as f32]);
        let col = if sel.point == Some(i) { Color32::WHITE } else { row_color(&name) };
        pn.circle_filled(sp, 4.0, col);
        if sel.point == Some(i) || hovered == Some(i) {
            pn.circle_stroke(sp, 7.0, Stroke::new(1.5, Color32::WHITE));
        }
    }

    // the thin strip of the axis under the square: the hue ring for a hue curve, a grey ramp for
    // luma and the tone rows, a saturation ramp for the saturation (D5)
    let strip = egui::Rect::from_min_size(pos2(rect.left(), rect.bottom() + 2.0), egui::vec2(side, 8.0));
    let n = 64;
    for k in 0..n {
        let col = match x_axis_kind(&name) {
            Axis::Hue => hsv_color(k as f32 / n as f32, 1.0, 1.0),
            Axis::Sat => hsv_color(0.0, k as f32 / n as f32, 1.0),
            Axis::Value => Color32::from_gray(20 + (215.0 * k as f32 / n as f32) as u8),
        };
        pn.rect_filled(
            egui::Rect::from_min_size(
                pos2(strip.left() + k as f32 * side / n as f32, strip.top()),
                egui::vec2(side / n as f32 + 1.0, 8.0),
            ),
            0.0,
            col,
        );
    }

    // the editor's square for the harness and the live scenario (the auto.graph precedent)
    crate::widgets::field_probe::note("curves.square", rect);

    let Some(pos) = resp.interact_pointer_pos() else {
        ui.data_mut(|d| d.insert_temp(sel_id, sel));
        return ch;
    };
    let press = ui.input(|i| i.pointer.press_origin()).unwrap_or(pos);
    let classification = crate::point_gestures::press(&marks, press, to_screen);

    // the hint names the gesture (rule 10: one hint, the status line; no tooltips)
    if hovered.is_some() {
        crate::app::hint_into(hover, resp.clone(), tr(k::fx::CURVE_HINT_POINT));
    } else if resp.hovered() {
        crate::app::hint_into(hover, resp.clone(), tr(k::fx::CURVE_HINT_SQUARE));
    }

    // a double click on a point deletes it — never an end; a ring has no ends, but the curve
    // keeps at least two points
    if crate::clicks::double(&resp) {
        if let crate::point_gestures::Press::Point(i) = classification
            && deletable(&pts, i, shape)
        {
            pts.remove(i);
            sel.point = None;
            p.set_curve(&name, &pts);
            ch.base = true;
        }
        ui.data_mut(|d| d.insert_temp(sel_id, sel));
        return ch;
    }

    // a click on empty space adds a point ON the curve at that x, and selects it (D5)
    if resp.clicked()
        && let crate::point_gestures::Press::Empty { at } = classification
        && pts.len() < MAX_CURVE_POINTS
    {
        let x = ((at[0] - rect.left()) / side).clamp(0.0, 1.0) as f64;
        let y = curve_at(shape, &pts, x);
        pts.push([x, y]);
        pts = normalize(&pts);
        sel.point = pts.iter().position(|q| q[0] == x).or(sel.point);
        p.set_curve(&name, &pts);
        ch.base = true;
    }

    // a drag moves the point the press took: y clamped to the square, x free between its
    // neighbours; an end of a tone curve moves along X only, an end of an attribute curve along
    // Y only; a point of a cyclic curve dragged past an edge comes in at the other (D5)
    if (resp.drag_started() || resp.clicked())
        && let crate::point_gestures::Press::Point(i) = classification
    {
        sel.point = Some(i);
    }
    if resp.dragged()
        && let Some(i) = sel.point
        && i < pts.len()
    {
        let nx = if matches!(shape, CurveShape::Ring) {
            ((pos.x - rect.left()) / side).rem_euclid(1.0) as f64
        } else {
            (((pos.x - rect.left()) / side).clamp(0.0, 1.0)) as f64
        };
        let ny = ((rect.bottom() - pos.y) / side).clamp(0.0, 1.0) as f64;
        if let Some(moved) = drag_point(&pts, i, nx, ny, shape)
            && moved != pts[i]
        {
            pts[i] = moved;
            pts = normalize(&pts);
            sel.point = Some(i.min(pts.len().saturating_sub(1)));
            p.set_curve(&name, &pts);
            ch.base = true;
        }
    }

    // --- the keyboard: the arrows move the selected point by 1/255; Delete or Backspace deletes
    // the selected; Home/End go to the first/last point (D5). The gate is BY LAYER
    // (`contains_pointer`, the checklist's rule 33) — the same suppression-proof ask the tabs use.
    if (resp.contains_pointer() || resp.dragged())
        && let Some(pi) = sel.point
        && pi < pts.len()
    {
        let (mut dx, mut dy) = (0.0f64, 0.0f64);
        ui.input(|i| {
            for e in &i.events {
                if let egui::Event::Key { key, pressed: true, repeat: false, .. } = e {
                    match key {
                        egui::Key::ArrowLeft => dx = -1.0 / 255.0,
                        egui::Key::ArrowRight => dx = 1.0 / 255.0,
                        egui::Key::ArrowUp => dy = 1.0 / 255.0,
                        egui::Key::ArrowDown => dy = -1.0 / 255.0,
                        egui::Key::Home => sel.point = Some(0),
                        egui::Key::End => sel.point = Some(pts.len() - 1),
                        egui::Key::Delete | egui::Key::Backspace => {
                            if deletable(&pts, pi, shape) {
                                pts.remove(pi);
                                sel.point = None;
                                p.set_curve(&name, &pts);
                                ch.base = true;
                            }
                        }
                        _ => {}
                    }
                }
            }
        });
        if (dx != 0.0 || dy != 0.0)
            && let Some(moved) =
                drag_point(&pts, pi, pts[pi][0] + dx, (pts[pi][1] + dy).clamp(0.0, 1.0), shape)
            && moved != pts[pi]
        {
            pts[pi] = moved;
            pts = normalize(&pts);
            sel.point = Some(pi.min(pts.len().saturating_sub(1)));
            p.set_curve(&name, &pts);
            ch.base = true;
        }
    }

    ui.data_mut(|d| d.insert_temp(sel_id, sel));
    ch
}

/// The eyedropper's placement (D7): on a tone tab a point on EACH of the four curves at the
/// picked colour's value, with `y` equal to the curve's value there — the picture does not
/// change until a point is dragged; on an attribute tab a TRIPLE — the centre at the picked
/// hue, luma or saturation with `y` equal to the curve's value there (selected), and two
/// boundaries at ±0.1 (wrapped around for hue) with the neutral `y = 0.5`, placed only where
/// the curve has no point within 0.02. A centre at a domain end carries its value at BOTH ends:
/// the hue domain is closed, 0 ≡ 1 (the t4918 form).
pub fn place_pick(
    p: &mut PluginSlot,
    tab_row: &[(RowName, bool, CurveShape)],
    rgb: [u8; 3],
    active_idx: usize,
) -> Option<usize> {
    let (r, g, b) = (rgb[0], rgb[1], rgb[2]);
    let (hue, sat, _v) = rgb_to_hsv(r, g, b);
    let lum = luma01(r, g, b);
    let mut placed = None;
    for (i, (name, cyclic, shape)) in tab_row.iter().enumerate() {
        let row_pts = p.get_curve(&name).unwrap_or_else(|| shape.neutral());
        match shape {
            CurveShape::Tone => {
                let x = match name.as_ref() {
                    "luma" => lum,
                    "red" => r as f64 / 255.0,
                    "green" => g as f64 / 255.0,
                    _ => b as f64 / 255.0,
                };
                if let Some(np) = add_once(&row_pts, x, curve_at(CurveShape::Tone, &row_pts, x)) {
                    p.set_curve(name, &np);
                }
            }
            CurveShape::Attribute | CurveShape::Ring => {
                let cx = match x_axis_kind(name) {
                    Axis::Hue => hue,
                    Axis::Sat => sat,
                    Axis::Value => lum,
                };
                let cy = curve_at(*shape, &row_pts, cx);
                let mut np = add_once(&row_pts, cx, cy).unwrap_or_else(|| row_pts.clone());
                // the boundaries at ±0.1, wrapped for hue, at the neutral — where free
                for delta in [-0.1f64, 0.1] {
                    let bx = if matches!(shape, CurveShape::Ring) {
                        (cx + delta).rem_euclid(1.0)
                    } else {
                        (cx + delta).clamp(0.0, 1.0)
                    };
                    if no_point_within(&np, bx, 0.02) {
                        np.push([bx, 0.5]);
                    }
                }
                // the closed domain: a centre at an end puts its value at BOTH ends (0 ≡ 1)
                if matches!(shape, CurveShape::Attribute) && !*cyclic {
                    if cx < 0.02 && no_point_within(&np, 1.0, 0.02) {
                        np.push([1.0, cy]);
                    }
                    if cx > 0.98 && no_point_within(&np, 0.0, 0.02) {
                        np.push([0.0, cy]);
                    }
                }
                np = normalize(&np);
                p.set_curve(name, &np);
                if i == active_idx {
                    placed = np.iter().position(|q| (q[0] - cx).abs() < 0.005);
                }
            }
        }
    }
    placed
}

/// A point at `x` with the value `y`, only where the curve has no point within 0.02 (D7).
fn add_once(pts: &[[f64; 2]], x: f64, y: f64) -> Option<Vec<[f64; 2]>> {
    if !no_point_within(pts, x, 0.02) {
        return None;
    }
    let mut np = pts.to_vec();
    np.push([x, y]);
    Some(normalize(&np))
}

fn no_point_within(pts: &[[f64; 2]], x: f64, tol: f64) -> bool {
    pts.iter().all(|q| (q[0] - x).abs() > tol)
}

/// Whether a point may be deleted: never an end of a tone or an attribute curve; a ring has no
/// ends — any point, while two remain.
fn deletable(pts: &[[f64; 2]], i: usize, shape: CurveShape) -> bool {
    if pts.len() <= 2 {
        return false;
    }
    !matches!(shape, CurveShape::Tone | CurveShape::Attribute) || (i > 0 && i + 1 < pts.len())
}

/// Which of the point's axes a gesture may move: an end of a tone curve slides along X (its `y`
/// is the black and the white), an end of an attribute curve along Y.
fn point_x_free(pts: &[[f64; 2]], i: usize, shape: CurveShape) -> bool {
    match shape {
        CurveShape::Tone => true,
        CurveShape::Attribute => i > 0 && i + 1 < pts.len(),
        CurveShape::Ring => true,
    }
}

fn point_y_free(pts: &[[f64; 2]], i: usize, shape: CurveShape) -> bool {
    match shape {
        CurveShape::Tone => i > 0 && i + 1 < pts.len(),
        CurveShape::Attribute | CurveShape::Ring => true,
    }
}

/// The point moved to (`nx`, `ny`) under the shape's rules, or None where the move is refused
/// (an arc that would pass a neighbour on the ring).
fn drag_point(pts: &[[f64; 2]], i: usize, nx: f64, ny: f64, shape: CurveShape) -> Option<[f64; 2]> {
    let n = pts.len();
    if i >= n {
        return None;
    }
    let mut out = pts[i];
    if point_y_free(pts, i, shape) {
        out[1] = ny.clamp(0.0, 1.0);
    }
    if point_x_free(pts, i, shape) {
        out[0] = nx;
    }
    match shape {
        CurveShape::Ring => {
            let prev = pts[(i + n - 1) % n][0];
            let next = pts[(i + 1) % n][0];
            // neighbours at 0 and 1 are ONE position on the ring (the neutral hue curve): the
            // whole circle but it is open
            let span = (next - prev).rem_euclid(1.0);
            let span = if span <= 0.0 { 1.0 } else { span };
            let at = (out[0] - prev).rem_euclid(1.0);
            if at <= 0.0 || at >= span {
                return None;
            }
        }
        CurveShape::Tone => {
            if i == 0 {
                out[0] = out[0].clamp(0.0, 0.5).min(pts[1][0]);
                out[1] = 0.0;
            } else if i == n - 1 {
                out[0] = out[0].clamp(0.5, 1.0).max(pts[n - 2][0]);
                out[1] = 1.0;
            } else {
                out[0] = out[0].clamp(pts[i - 1][0], pts[i + 1][0]);
            }
        }
        CurveShape::Attribute => {
            if i == 0 {
                out[0] = 0.0;
            } else if i == n - 1 {
                out[0] = 1.0;
            } else {
                out[0] = out[0].clamp(pts[i - 1][0], pts[i + 1][0]);
            }
        }
    }
    Some(out)
}

/// `x` clamped between the point's neighbours for the shape (None — no room on the ring).
fn clamp_x(pts: &[[f64; 2]], i: usize, x: f64, shape: CurveShape) -> Option<f64> {
    let n = pts.len();
    if i >= n {
        return None;
    }
    match shape {
        CurveShape::Ring => {
            let prev = pts[(i + n - 1) % n][0];
            let next = pts[(i + 1) % n][0];
            let span = (next - prev).rem_euclid(1.0);
            let span = if span <= 0.0 { 1.0 } else { span };
            let at = (x - prev).rem_euclid(1.0);
            (at > 0.0 && at < span).then_some(x)
        }
        _ => {
            let lo = if i == 0 { 0.0 } else { pts[i - 1][0] };
            let hi = if i == n - 1 { 1.0 } else { pts[i + 1][0] };
            Some(x.clamp(lo, hi))
        }
    }
}

fn hsv_color(h: f32, s: f32, v: f32) -> Color32 {
    let (h, s, v) = (h as f64, s as f64, v as f64);
    let c = v * s;
    let hp = h.rem_euclid(1.0) * 6.0;
    let x = c * (1.0 - (hp % 2.0 - 1.0).abs());
    let m = v - c;
    let (r, g, b) = if hp < 1.0 {
        (c, x, 0.0)
    } else if hp < 2.0 {
        (x, c, 0.0)
    } else if hp < 3.0 {
        (0.0, c, x)
    } else if hp < 4.0 {
        (0.0, x, c)
    } else if hp < 5.0 {
        (x, 0.0, c)
    } else {
        (c, 0.0, x)
    };
    Color32::from_rgb(
        ((r + m) * 255.0).round() as u8,
        ((g + m) * 255.0).round() as u8,
        ((b + m) * 255.0).round() as u8,
    )
}
