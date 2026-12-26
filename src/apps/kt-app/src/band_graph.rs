//! The crossover's band view (fx-graph-outputs D5, 4.1): Band split's bands on the audible range, its crossover
//! frequencies dragged on it.
//!
//! The same rules as the equalizer's graph (`eq_graph`): the axis is one (`eq_graph::hz_to_u`), and a drag writes
//! WHERE the numeric field would write (through `CurveBind`: the base or the selected curve key). A crossover cannot
//! pass its neighbours: the bands keep their order, as the kind's ranges and the model's checks expect.

use eframe::egui;
use kt_model::FxInstance;

use crate::eq_graph::{hz_to_u, u_to_hz};
use crate::i18n::{k, tr};

/// Height of the view: a strip, the numbers stay in the grid below.
const H: f32 = 64.0;
/// How near a crossover's line a press grabs it.
/// The half width of the grab band of a crossover's handle, in px of the FREQUENCY axis only: the
/// handles are vertical lines, dragged on x alone — a different quantity from the shared point
/// grab radius (`point_gestures::GRAB_PX`, 9 px around a point). t4922 holds the point editors'
/// radius to ONE definition.
const BAND_HALF_W_PX: f32 = 6.0;
/// The crossovers, low to high.
const CROSS: [&str; 3] = ["low_hz", "mid_hz", "high_hz"];
/// The bands' colours, as the outputs' dots name them: low, mid, high, top.
const BAND_COLORS: [egui::Color32; 4] = [
    egui::Color32::from_rgb(232, 160, 76),
    egui::Color32::from_rgb(123, 201, 111),
    egui::Color32::from_rgb(90, 167, 232),
    egui::Color32::from_rgb(190, 130, 230),
];
/// The narrowest a band may be between two crossovers, as a ratio of their frequencies: the kernel's own.
const MIN_RATIO: f64 = fx_audio_tone::BAND_GAP as f64;

/// `v` held to `[lo, hi]`, or `None` when the range is empty (the neighbours leave the line no room): never
/// `f64::clamp` over bounds that come from values (it panics on `lo > hi`).
pub(crate) fn within(v: f64, lo: f64, hi: f64) -> Option<f64> {
    (lo <= hi).then(|| v.max(lo).min(hi))
}

/// Whether `f` takes this view.
pub(crate) fn is_band_split(f: &FxInstance) -> bool {
    f.tag() == "band_split"
}

/// Draw the view and handle the drags. Returns what changed — the base or the curve (as the numeric fields do).
pub fn draw(
    ui: &mut egui::Ui,
    f: &mut FxInstance,
    mut bind: Option<&mut crate::widgets::CurveBind<'_>>,
    hover: &mut Option<String>,
) -> crate::widgets::ParamsChanged {
    let mut ch = crate::widgets::ParamsChanged::default();
    let id = ui.id().with("band_graph");
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(ui.available_width(), H), egui::Sense::click_and_drag());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Other, ui.is_enabled(), "band_graph"));
    crate::app::hint_into(hover, resp.clone(), tr(k::fx::BAND_GRAPH_HINT));
    crate::widgets::field_probe::note("band_graph", rect);
    let plot = rect.shrink2(egui::vec2(2.0, 4.0));
    let x_of = |hz: f64| plot.left() + hz_to_u(hz) * plot.width();

    let shown = |name: &str| match &bind {
        Some(b) => b.shown(f, name),
        None => f.get_param(name).unwrap_or(0.0),
    };
    let bands = (shown("bands").round() as usize).clamp(2, 4);
    let n = bands - 1;
    // the frequencies the kernel PLAYS (`fx_audio_tone::band_freqs`): the stored rows may overlap or stand out of
    // order (each field writes alone), and the view draws and bounds what is heard
    let played = fx_audio_tone::band_freqs([shown(CROSS[0]) as f32, shown(CROSS[1]) as f32, shown(CROSS[2]) as f32]);
    let hz: Vec<f64> = played[..n].iter().map(|f| *f as f64).collect();

    let p = ui.painter_at(rect);
    p.rect_filled(rect, 2.0, egui::Color32::from_gray(18));
    // the bands as tinted spans between the crossovers
    let mut edges = vec![plot.left()];
    edges.extend(hz.iter().map(|h| x_of(*h)));
    edges.push(plot.right());
    for b in 0..bands {
        let span = egui::Rect::from_min_max(egui::pos2(edges[b], plot.top()), egui::pos2(edges[b + 1], plot.bottom()));
        p.rect_filled(span, 0.0, BAND_COLORS[b].gamma_multiply(0.22));
    }
    let grid = egui::Stroke::new(1.0, egui::Color32::from_gray(38));
    for g in [100.0, 1000.0, 10_000.0] {
        let x = x_of(g);
        p.line_segment([egui::pos2(x, plot.top()), egui::pos2(x, plot.bottom())], grid);
        let label = if g >= 1000.0 { format!("{:.0}k", g / 1000.0) } else { format!("{g:.0}") };
        p.text(egui::pos2(x + 3.0, plot.bottom() - 2.0), egui::Align2::LEFT_BOTTOM, label, egui::FontId::proportional(9.0), egui::Color32::from_gray(90));
    }

    // the crossovers: a line each, white while hovered or held
    let grabbed: Option<usize> = ui.ctx().memory(|m| m.data.get_temp::<usize>(id));
    let hovered = resp.hover_pos();
    let near = |pos: egui::Pos2| (0..n).min_by(|a, b| (x_of(hz[*a]) - pos.x).abs().total_cmp(&(x_of(hz[*b]) - pos.x).abs())).filter(|i| (x_of(hz[*i]) - pos.x).abs() <= BAND_HALF_W_PX);
    for (i, h) in hz.iter().enumerate() {
        let x = x_of(*h);
        let lit = grabbed == Some(i) || (grabbed.is_none() && hovered.and_then(near) == Some(i));
        p.line_segment([egui::pos2(x, plot.top()), egui::pos2(x, plot.bottom())], egui::Stroke::new(if lit { 2.0 } else { 1.5 }, if lit { egui::Color32::WHITE } else { egui::Color32::from_gray(200) }));
        crate::widgets::field_probe::note(&format!("band_graph.cross.{i}"), egui::Rect::from_center_size(egui::pos2(x, plot.center().y), egui::vec2(2.0 * BAND_HALF_W_PX, plot.height())));
    }

    // the drag: a crossover follows the pointer within its range and between its neighbours
    // the line under the PRESS, not under the pointer when egui calls it a drag (past its threshold)
    if resp.drag_started_by(egui::PointerButton::Primary)
        && let Some(pos) = ui.input(|i| i.pointer.press_origin()).or(resp.interact_pointer_pos())
        && let Some(i) = near(pos)
    {
        ui.ctx().memory_mut(|m| m.data.insert_temp(id, i));
    }
    if resp.dragged()
        && let Some(i) = grabbed
        && i < n
        && let Some(pos) = resp.interact_pointer_pos()
    {
        let name = CROSS[i];
        let (lo, hi) = {
            let specs = kt_model::HasParams::param_specs(f);
            let s = specs.iter().find(|s| s.name == name).expect("a crossover's spec");
            (s.min, s.max)
        };
        let below = if i > 0 { hz[i - 1] * MIN_RATIO } else { lo };
        let above = if i + 1 < n { hz[i + 1] / MIN_RATIO } else { hi };
        // no room between the neighbours: the line stays where it plays
        let v = within(u_to_hz((pos.x - plot.left()) / plot.width()), lo.max(below).ceil(), hi.min(above).floor()).unwrap_or(hz[i]);
        if (v - hz[i]).abs() >= 0.5 {
            ch |= crate::eq_graph::write(f, &mut bind, name, v.round());
        }
        p.text(egui::pos2(x_of(v) + 6.0, plot.top() + 2.0), egui::Align2::LEFT_TOP, crate::eq_graph::fmt_hz(v), egui::FontId::proportional(11.0), egui::Color32::WHITE);
    }
    if resp.drag_stopped() {
        ui.ctx().memory_mut(|m| m.data.remove::<usize>(id));
    }
    ch
}
