//! The node editor of an effect chain (fx-graph v1b; capability `ui-reach`).
//!
//! The owner, kkt-26.11.18b items 3 and U7–U8: the chain strip's control was clumsy, "there needs to be something
//! like a compact convenient graph", "in all the different windows, one style in one place so as not
//! to scroll … like in blender", "2-3 sliders, but … how to fit huge effects like isp".
//! It replaces `chain_strip` everywhere a chain is edited (the effects window, the morpher, the
//! track) and edits the SAME vectors through the SAME `ChainEdit`: it adds no model.
//!
//! - **Lanes.** A chain of both kinds (the morpher) is two lanes, picture over sound; a single-kind
//!   chain is one. A slot never leaves its lane: a drag onto the other lane is refused with a reason.
//! - **A device is one node.** The two halves of a simulated device stand in one column inside one
//!   frame, each half with its own switch (fx-graph D2); halves standing in crossing orders are tied
//!   by a dotted line instead.
//! - **Laid out by order, nothing stored** (his Q1): the columns are the processing order. A node
//!   shows at most three main rows (`kt_plugin_api::main_rows`, his Q2); the whole form of the
//!   selected node stays below the graph.
//! - **It fits without scrolling** — by LEVEL OF DETAIL, not by scaling the drawing: the detailed
//!   nodes when they fit the width, else small chips wrapped into bands. The wheel over the graph
//!   switches detail ↔ chips (it is consumed only when it switches), a middle drag pans the detail,
//!   Fit or a double click on empty space returns to the fit. A scaled layer would blur the text and
//!   egui's accessibility rectangles ignore a layer transform — the harness and the live scenarios
//!   press nodes by those rectangles.
//! - **At rest it costs nothing**: no animation, no repaint request; the layout is a few
//!   rectangles a frame and only while the window draws.
//!
//! No new keys in v1b: M/X/Home would collide with the timeline's keys (marker, delete, start);
//! they join the one key table (`controls.rs`) with v1c.

use crate::i18n::{k, tr};
use crate::widgets::{ChainChanged, ChainCtx, ChainEdit, ChainSel, SLOT_GRAB_PAD};

use eframe::egui;
use kt_model::FxInstance;
use kt_model::fx_graph::{GraphWhy, MatteFrom, MergeMode, Node, Socket};
use kt_model::fx_strip::{Links, Strip, To};
use crate::graph_layout::{Edge, LaneLayout, Via};

/// Width of a detailed node: a main row is a label, a number and a short slider.
const NODE_W: f32 = 212.0;
/// Width of a detailed node without main rows (the geometry node, the layer strength, an effect
/// with no number): its name, its switch and its cross.
const NARROW_W: f32 = 132.0;
/// The wire between two columns.
const GAP: f32 = 20.0;
/// The In / Out ends of a lane.
const END_W: f32 = 36.0;
/// The source head (a morpher's swap, a generator's source).
const HEAD_W: f32 = 168.0;
const HEADER_H: f32 = 22.0;
const ROW_H: f32 = 22.0;
/// The label of a main row in a node: elided, the full name is in the form below.
const LABEL_W: f32 = 70.0;
const NODE_PAD: f32 = 2.0;
const LANE_GAP: f32 = 12.0;
const CHIP_W: f32 = 124.0;
const CHIP_H: f32 = 22.0;
const CHIP_GAP: f32 = 12.0;
const PAD: f32 = 3.0;
/// The most of the window's visible height the detailed graph opens with; past it, chips.
const DETAIL_SHARE: f32 = 0.4;
/// The graph's viewport height: its content's, bounded by `DETAIL_SHARE` of the window's visible height. No floor
/// above the content: four chip rows for a chain of one row pushed the form and its curve graph under the window's
/// fold (found-defects 937, as fx-form-width's rows did in 904); the zoom never grows the window either way.
fn viewport_h(content: f32, room_h: f32) -> f32 {
    content.min((room_h * DETAIL_SHARE).max(CHIP_H * 2.0)).max(CHIP_H)
}
/// A context box (a layer over the event, its track).
const CTX_W: f32 = 150.0;
/// A sidechain key's box under the lane.
const KEY_H: f32 = 18.0;
/// Between the rows of a lane that branches.
const ARM_GAP: f32 = 8.0;
/// A wire no row carries runs on a track of this height under the rows.
const TRACK_H: f32 = 8.0;
/// Below the graph a dropped wire still starts a branch: a graph of one row has no empty space.
const BRANCH_ZONE: f32 = 44.0;
/// How near a wire a dropped node lands on it.
const WIRE_GRAB: f32 = 9.0;
/// The row under the nodes their source dots stand in (canvas-view-and-pick D5).
const DOT_ROOM: f32 = 14.0;
/// The distance between a node's extra output dots (fx-graph-outputs D5).
const OUT_STEP: f32 = 12.0;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Lane {
    Picture,
    Sound,
}

/// The view of one graph, kept for the window's session (egui's temporary memory: nothing is stored in the project):
/// the shared canvas view (canvas-view D1, D2). The layout's geometry and type are multiplied by its zoom and moved by
/// its pan; the level of detail follows the zoom (`Lod`), each level drawn where the nodes stand, so nothing reflows as
/// the zoom passes a threshold.
#[derive(Clone, Copy, Debug)]
struct View {
    cv: crate::canvas_view::CanvasView,
    /// The level of detail, with hysteresis (canvas-view D2.4).
    lod: Lod,
    /// What a key or the Frame all button asked, done when the canvas is measured: Frame all, or a zoom factor.
    ask: Option<Ask>,
    /// The banded overview (canvas-view D2.5): while framed, a chain whose one row would land below `BAND_Z` is shown
    /// as chips wrapped into bands at their natural size ("so as not to scroll", kkt-26.11.18b U7); a zoom or a pan leaves
    /// it for the one-row layout at scale 1 about the node under the pointer, Frame all comes back to it.
    banded: bool,
    /// The layout's size at scale 1 last frame: a fitted view takes this frame's fit BEFORE the layout is laid out at its
    /// zoom (a window opening grows over frames, and a fit taken after the layout drew one frame behind it).
    content1: Option<(f32, f32)>,
    /// The banded overview's scale: 1, or less while its bands would stand taller than `DETAIL_SHARE` of the window
    /// (found-defects 937's class walk: the morpher's patch chain pushed its curve graph under the fold). It steps
    /// down by `BAND_Z_STEP` a frame until the bands fit (their height falls as the scale does, more chips a band), so
    /// it settles on the largest step that fits and cannot flip between two layouts; it is 1 again when the bands go
    /// or the room grows past the one the fit started in (a smaller room keeps stepping down from where it is).
    band_z: f32,
    /// The room (width, height) the fit started in, from full size.
    band_room: (f32, f32),
}

/// A graph's level of detail by its zoom (canvas-view D2.4): the nodes with their widgets from `WIDGETS_Z`, the same
/// nodes with their rows' values as text between `CHIP_Z` and it (a click selects, the form below edits), chips under
/// `CHIP_Z`. Each threshold has a hysteresis of `LOD_HYST`, so an ease through it changes the level once.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Lod {
    Chip,
    Text,
    Widgets,
}

impl Lod {
    /// The level at `z`, coming from `self`.
    pub(crate) fn at(self, z: f32) -> Lod {
        let up = |t: f32, was_above: bool| if was_above { z >= t - LOD_HYST } else { z > t + LOD_HYST };
        let above_chip = up(CHIP_Z, self >= Lod::Text);
        let above_text = up(WIDGETS_Z, self >= Lod::Widgets);
        if !above_chip {
            Lod::Chip
        } else if !above_text {
            Lod::Text
        } else {
            Lod::Widgets
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Ask {
    Frame,
    Zoom(f64),
}

impl Default for View {
    fn default() -> View {
        View { cv: crate::canvas_view::CanvasView::default(), lod: Lod::Widgets, ask: None, banded: false, content1: None, band_z: 1.0, band_room: (0.0, 0.0) }
    }
}

impl View {
    fn frame_all(&mut self) {
        self.ask = Some(Ask::Frame);
    }

    /// The scale shown, as the layout's multiplier (the banded overview at its own scale, 1 unless bounded).
    fn z(&self) -> f32 {
        if self.banded { self.band_z } else { self.cv.zoom.x as f32 }
    }
}

/// The graph's canvas options: both axes, the plain wheel left to the window (kkt-26.11.18b), Frame all no larger than
/// the layout's natural size.
fn graph_opts() -> crate::canvas_view::CanvasOpts {
    crate::canvas_view::CanvasOpts {
        axes: crate::canvas_view::Axes::Both,
        zoom: (Z_MIN as f64, Z_MAX as f64),
        plain_wheel: crate::canvas_view::PlainWheel::Parent,
        pad: 0.0,
        middle_pans: true,
        double_frames: true,
        fit_max: 1.0,
        center: false,
    }
}

/// A node's child UI at the view's zoom (canvas-view D2.3): its type, spacing and controls multiplied, the type's size
/// QUANTIZED to whole screen pixels so the glyph atlas holds one set per size passed (risk R1).
fn scale_ui(ui: &mut egui::Ui, z: f32) {
    if (z - 1.0).abs() < 1e-3 {
        return;
    }
    let st = ui.style_mut();
    for f in st.text_styles.values_mut() {
        f.size = (f.size * z).round().max(1.0);
    }
    st.spacing.item_spacing *= z;
    st.spacing.button_padding *= z;
    st.spacing.interact_size *= z;
    st.spacing.icon_width *= z;
    st.spacing.icon_width_inner *= z;
    st.spacing.icon_spacing *= z;
    st.spacing.slider_width *= z;
}

/// The scale bounds of a graph, and the thresholds of its levels of detail (canvas-view D2.4).
const Z_MIN: f32 = 0.2;
const Z_MAX: f32 = 2.0;
const WIDGETS_Z: f32 = 0.75;
const CHIP_Z: f32 = 0.45;
const LOD_HYST: f32 = 0.03;
/// The smallest scale the banded overview is drawn at to keep within its share of the window, and its step.
const BAND_Z_MIN: f32 = 0.5;
const BAND_Z_STEP: f32 = 0.1;
/// Below this Frame all's scale, the one row gives way to the banded overview (canvas-view D2.5).
const BAND_Z: f32 = 0.45;

/// A command of the key table acting on the graph under the pointer (fx-graph v1c): the table's
/// own keys, scoped by where the pointer is, as the mask keys are on the preview — no new key and
/// no second meaning to learn. `KtApp::graph_keys` takes them before the timeline does.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum GraphKey {
    /// Delete: the selected node goes (a device: both halves, the model's rule)
    Remove,
    /// the mute key: the selected node's switch
    Mute,
    /// zoom to fit: Frame all
    Fit,
    /// zoom in / out: a notch about the pointer
    ZoomIn,
    ZoomOut,
}

/// Where a graph was under the pointer in the frame before: (its view, its canvas, the frame).
pub(crate) fn hover_slot() -> egui::Id {
    egui::Id::new("kt_fx_graph_hover")
}

/// A command for the graph of a view, left by `KtApp::graph_keys` for the graph's next draw.
pub(crate) fn key_slot() -> egui::Id {
    egui::Id::new("kt_fx_graph_key")
}

/// A column of the layout: the slot on each lane (picture, sound).
type Col = [Option<usize>; 2];

fn lane_of(f: &FxInstance) -> Lane {
    if f.class() == kt_model::FxClass::Audio { Lane::Sound } else { Lane::Picture }
}

/// A matte output's colour (fx-graph-outputs D5): a coverage, not a picture or a sound — its dot and its wires.
const MATTE_COLOR: egui::Color32 = egui::Color32::from_rgb(200, 200, 206);

/// The colour of what an extra output carries: a matte its own, a picture or a sound its lane's.
fn output_color(f: &FxInstance, out: u8, lane: Lane) -> egui::Color32 {
    match f.outputs_in_use().get((out as usize).wrapping_sub(1)) {
        Some(o) if o.kind == kt_plugin_api::OutputKind::Matte => MATTE_COLOR,
        _ => lane_color(lane),
    }
}

fn lane_color(l: Lane) -> egui::Color32 {
    match l {
        Lane::Picture => egui::Color32::from_rgb(214, 178, 64),
        Lane::Sound => egui::Color32::from_rgb(88, 182, 112),
    }
}

/// The halves of simulated devices: picture slot → sound slot, the n-th occurrence of a kind to the
/// n-th of its counterpart (the model's rule, `kt_model::model::mirror_halves`).
fn device_pairs(fx: &[FxInstance], pic: &[usize], snd: &[usize]) -> Vec<(usize, usize)> {
    let reg = kt_model::plugin_slot::registry();
    let mut used = vec![false; snd.len()];
    let mut out = Vec::new();
    for &p in pic {
        let FxInstance::Plugin(slot) = &fx[p] else { continue };
        let Some(other) = reg.counterpart(&slot.id) else { continue };
        if let Some(k) = snd
            .iter()
            .enumerate()
            .position(|(k, &s)| !used[k] && matches!(&fx[s], FxInstance::Plugin(q) if q.id == other))
        {
            used[k] = true;
            out.push((p, snd[k]));
        }
    }
    out
}

/// The columns: both lanes in their own order, a device's halves in one column when the orders
/// allow it; two unrelated slots share a column (compact).
fn columns(pic: &[usize], snd: &[usize], pairs: &[(usize, usize)]) -> Vec<Col> {
    let pos = |list: &[usize], i: usize| list.iter().position(|&x| x == i);
    let partner_of_pic = |p: usize| pairs.iter().find(|(a, _)| *a == p).map(|(_, b)| *b);
    let partner_of_snd = |s: usize| pairs.iter().find(|(_, b)| *b == s).map(|(a, _)| *a);
    let (mut a, mut b) = (0, 0);
    let mut cols = Vec::new();
    while a < pic.len() || b < snd.len() {
        match (pic.get(a).copied(), snd.get(b).copied()) {
            (Some(p), Some(s)) => {
                let waits_p = partner_of_pic(p).and_then(|x| pos(snd, x)).is_some_and(|x| x > b);
                let waits_s = partner_of_snd(s).and_then(|x| pos(pic, x)).is_some_and(|x| x > a);
                if partner_of_pic(p) == Some(s) || (!waits_p && !waits_s) {
                    cols.push([Some(p), Some(s)]);
                    a += 1;
                    b += 1;
                } else if waits_p && !waits_s {
                    cols.push([None, Some(s)]);
                    b += 1;
                } else {
                    cols.push([Some(p), None]);
                    a += 1;
                }
            }
            (Some(p), None) => {
                cols.push([Some(p), None]);
                a += 1;
            }
            (None, Some(s)) => {
                cols.push([None, Some(s)]);
                b += 1;
            }
            (None, None) => break,
        }
    }
    cols
}

/// The rows a node of this slot shows: the plugin's main set (fx-graph D4a), nothing for the
/// host's own nodes (geometry, the layer strength — the form edits them).
fn main_specs(f: &FxInstance) -> Vec<kt_model::ParamSpec> {
    if f.is_merge() {
        return f.param_specs().to_vec();
    }
    let FxInstance::Plugin(p) = f else { return Vec::new() };
    let names = kt_plugin_api::main_rows(p.manifest());
    names.iter().filter_map(|n| f.param_specs().iter().find(|s| s.name == *n).cloned()).collect()
}

/// A choice row's caption: the panels' own catalogue entries, else the key itself (the codec
/// sizes and bitrates are numbers).
fn choice_caption(row: &str, key: &str) -> String {
    let deck = match (row, key) {
        ("speed", "sp") => Some(tr(k::deck::SP)),
        ("speed", "lp") => Some(tr(k::deck::LP)),
        ("speed", "ep") => Some(tr(k::deck::EP)),
        ("audio_out", "hifi") => Some(tr(k::deck::HIFI)),
        ("audio_out", "normal") => Some(tr(k::deck::NORMAL)),
        ("audio_out", "mix") => Some(tr(k::deck::MIX)),
        ("phase", "minimum") => Some(tr(k::fx::PHASE_MIN)),
        ("phase", "linear") => Some(tr(k::fx::PHASE_LIN)),
        _ => None,
    };
    deck.or_else(|| crate::isp_panel::choice_label(row, key)).map(str::to_string).unwrap_or_else(|| key.to_string())
}

/// A node dragged by its name.
#[derive(Clone, Copy)]
struct NodeDrag {
    view: egui::Id,
    slot: usize,
    lane: u8,
}

/// A wire dragged from an output (`was: None`) or off the socket it stands in.
#[derive(Clone, Copy)]
struct WireDrag {
    view: egui::Id,
    lane: u8,
    from: Node,
    was: Option<(usize, Socket)>,
}

/// A branch waiting for its effect: the picker stands where the wire was dropped.
#[derive(Clone, Copy)]
struct Pending {
    lane: u8,
    from: Node,
    at: egui::Pos2,
}

/// A slot with what belongs to it.
type Item = (FxInstance, bool, Vec<kt_model::ParamCurve>);

/// One gesture on the graph (fx-graph-dag D8): every edit of the slots and the wires is one of these.
enum Op {
    /// The picker, a preset or a paste: after the selected node of a lane that branches, else at the
    /// end. `fx_in` — the block's own wiring.
    Add { items: Vec<Item>, fx_in: Vec<kt_model::SlotInputs> },
    /// A new arm.
    Branch { lane: u8, from: Node, items: Vec<Item>, fx_in: Vec<kt_model::SlotInputs> },
    /// A Merge before the Output; `from` goes to its Foreground.
    Merge { lane: u8, from: Option<Node> },
    Remove(usize),
    Shift(usize, To),
    Connect(usize, Socket, Node),
    Disconnect(usize, Socket),
    /// The Output reads this slot.
    Out(usize),
    /// What a Merge's matte is made of.
    By(usize, MatteFrom),
    /// The slot's source input (second-source-input): set, changed in its box, or taken off.
    Source(usize, Option<kt_model::sources::SourceRef>),
}

/// What a layout is made of: the wiring, the devices, the lanes, the time kinds.
type LaidKey = (Strip, Vec<(usize, usize)>, bool, Vec<bool>);

/// The plan's answer for an extra output's dot (`kt_fx::plan::reads_beside`) and the chain, strip (its wiring) and
/// place it was asked for.
#[derive(Clone)]
struct BesideMemo {
    fx: Vec<kt_model::FxInstance>,
    strip: Strip,
    at: usize,
    beside: bool,
}

/// The layout of a graph: a column per slot, the lanes' rows and wires, the slots that reach the
/// Output, the slots that read the source again.
struct Laid {
    col: Vec<usize>,
    lanes: Vec<LaneLayout>,
    live: Vec<bool>,
    reads: Vec<usize>,
}

/// The slot new effects go after: the selected one of a lane that branches, unless it is the Output.
fn add_after(s: &Strip, lane: u8, sel: Option<usize>) -> Option<usize> {
    sel.filter(|i| s.lane.get(*i) == Some(&lane) && !s.is_line(lane) && s.out[usize::from(lane == 1)] != Some(*i))
}

/// Why a gesture was refused, in words (rule 16).
fn why_text(why: GraphWhy) -> String {
    use kt_model::fx_graph::{MAX_HELD, MAX_READS};
    match why {
        GraphWhy::Forward => tr(k::fx::graph::WHY_LOOP).to_string(),
        GraphWhy::SocketOnPlain | GraphWhy::TooLong => tr(k::fx::graph::WHY_SOCKET).to_string(),
        GraphWhy::LeadInArm => tr(k::fx::graph::WHY_LEAD).to_string(),
        GraphWhy::TooManyHeld => crate::tf!(k::fx::graph::WHY_HELD, MAX_HELD),
        GraphWhy::TooManyReads => crate::tf!(k::fx::graph::WHY_READS, MAX_READS),
        GraphWhy::MatteOnSound => tr(k::fx::graph::WHY_MATTE_SOUND).to_string(),
        GraphWhy::ReadBranches => tr(k::fx::graph::WHY_READ_BRANCHES).to_string(),
        GraphWhy::ModeOnLane => tr(k::fx::graph::WHY_MODE).to_string(),
        GraphWhy::NoSuchOutput => tr(k::fx::graph::WHY_OUTPUT).to_string(),
    }
}

/// The graph a gesture would leave, checked by the model's own rules lane by lane.
fn check(fx: &[FxInstance], s: &Strip, sound: impl Fn(u8) -> bool) -> Result<(), GraphWhy> {
    for lane in [0u8, 1] {
        let mut of: Vec<FxInstance> = (0..fx.len()).filter(|i| s.lane[*i] == lane).map(|i| fx[i].clone()).collect();
        let mut w = s.wiring(lane);
        let mut pos = 0;
        if let Some(l) = of.iter().position(|f| f.is_lead_geometry()) {
            w = kt_model::fx_strip::without_lead(&w, of.len(), l)?;
            of.remove(l);
            pos = l;
        }
        kt_model::fx_graph::check_lane(&of, &w, pos, sound(lane)).map_err(|e| e.why)?;
    }
    Ok(())
}

/// The slots of `lane` that open a second read of the source (fx-graph-dag D2).
fn read_slots(fx: &[FxInstance], s: &Strip, lane: u8) -> Vec<usize> {
    if s.is_line(lane) {
        return Vec::new();
    }
    let mine: Vec<usize> = (0..fx.len()).filter(|i| s.lane[*i] == lane).collect();
    let of: Vec<FxInstance> = mine.iter().map(|i| fx[*i].clone()).collect();
    kt_model::fx_graph::reads(&of, &s.wiring(lane)).iter().map(|r| mine[r.slot]).collect()
}

/// Carry out a gesture: wire, order, check, and only then write — a refusal changes nothing.
fn perform(op: Op, edit: &mut ChainEdit<'_>, lanes: &[u8], sound: impl Fn(u8) -> bool, kind_lane: impl Fn(&FxInstance) -> u8, ch: &mut ChainChanged) {
    let n = edit.fx.len();
    let old = Strip::new(edit.links, lanes);
    let mut s = old.clone();
    let mut added: Vec<Item> = Vec::new();
    // the slot the gesture leaves selected, by its number in `Strip::from`
    let mut select = edit.selected.fx();
    let mut what = String::new();
    match op {
        Op::Add { items, fx_in } => {
            let of: Vec<u8> = items.iter().map(|(f, _, _)| kind_lane(f)).collect();
            let wired = if fx_in.is_empty() { kt_model::fx_strip::line_links(&of) } else { kt_model::fx_strip::links_of(&fx_in, of.len(), 0) };
            let fresh = fx_in.is_empty();
            for lane in [0u8, 1] {
                let mine: Vec<Item> = items.iter().zip(&of).filter(|(_, l)| **l == lane).map(|(x, _)| x.clone()).collect();
                let w = kt_model::fx_strip::wiring_of(&wired, &of, lane);
                let after = add_after(&old, lane, edit.selected.fx());
                let slots = s.block(lane, after, &w, mine.len());
                // a crossover (`joins_back`), picked fresh, comes with its parts joined back (fx-graph-outputs D5):
                // ONE Sum before the Output takes every part — its Foreground the first, its further inputs the
                // rest (D9) — so the sound is the input's until a part is processed
                let joins: Vec<(usize, u8)> = slots
                    .iter()
                    .zip(&mine)
                    .filter(|(_, (f, _, _))| fresh && sound(lane) && f.joins_back())
                    .map(|(&slot, (f, _, _))| (slot, f.outputs_in_use().len() as u8))
                    .filter(|(_, parts)| *parts > 0)
                    .collect();
                added.extend(mine);
                for (slot, parts) in joins {
                    let sum = s.merge(lane, Node::Slot(slot, 1));
                    for k in 2..=parts {
                        s.connect(sum, Socket::More(k - 2), Node::Slot(slot, k));
                    }
                    added.push((FxInstance::Merge { mode: MergeMode::Sum, mix: 1.0 }, false, Vec::new()));
                }
            }
            select = (!added.is_empty()).then_some(n + added.len().saturating_sub(1)).or(select);
        }
        Op::Branch { lane, from, items, fx_in } => {
            what = "a branch".into();
            let Some(first) = items.first().cloned() else { return };
            if fx_in.is_empty() && items.len() == 1 {
                // from a node's EXTRA output the new slot stands on that output's wires (its band is processed
                // where it is joined back); from anywhere else it is a new arm
                if matches!(from, Node::Slot(_, k) if k > 0) {
                    s.tap(lane, from);
                } else {
                    s.branch(lane, from);
                }
                added.push(first);
            } else {
                // a preset as an arm: its first slot starts it, the block's wiring follows
                let base = s.links.len();
                let out = s.out;
                s.block(lane, None, &fx_in, items.len());
                let src = out[usize::from(lane == 1)].map_or(Node::Source, |j| Node::Slot(j, 0));
                if from != src {
                    for i in base..s.links.len() {
                        for (x, sk) in s.links[i].each().collect::<Vec<_>>() {
                            if x == src {
                                s.connect(i, sk, from);
                            }
                        }
                    }
                    s.out = out;
                }
                added = items;
            }
            select = Some(n + added.len() - 1);
        }
        Op::Merge { lane, from } => {
            what = "a Merge".into();
            s.merge(lane, from.unwrap_or(s.out[usize::from(lane == 1)].map_or(Node::Source, |j| Node::Slot(j, 0))));
            let mode = if sound(lane) { MergeMode::Sum } else { MergeMode::default() };
            added.push((FxInstance::Merge { mode, mix: 1.0 }, false, Vec::new()));
            select = Some(n);
        }
        Op::Remove(i) => s.remove(i),
        Op::Shift(i, to) => {
            s.shift(i, to);
            select = Some(i);
        }
        Op::Connect(i, socket, node) => {
            what = "a wire".into();
            s.connect(i, socket, node);
        }
        Op::Disconnect(i, socket) => {
            what = "a wire off".into();
            s.disconnect(i, socket);
        }
        Op::Out(i) => {
            what = "the Output".into();
            s.set_out(i);
        }
        Op::By(i, by) => {
            if let Some(m) = s.links[i].matte.as_mut() {
                m.1 = by;
            }
        }
        Op::Source(i, src) => {
            what = "a source".into();
            if let Some(l) = s.links.get_mut(i) {
                l.source = src;
            }
        }
    }
    if s == old {
        return;
    }
    let slot = |id: usize, edit: &ChainEdit<'_>| -> Item {
        match id.checked_sub(n) {
            Some(k) => added[k].clone(),
            None => (edit.fx[id].clone(), edit.bypass[id], edit.auto.get(id).cloned().unwrap_or_default()),
        }
    };
    let settled = s.settle().map(|_| ());
    let slots: Vec<Item> = s.from.iter().map(|id| slot(*id, edit)).collect();
    let fx: Vec<FxInstance> = slots.iter().map(|x| x.0.clone()).collect();
    if let Err(why) = settled.and_then(|()| check(&fx, &s, sound)) {
        ch.refused = Some(why_text(why));
        return;
    }
    let line = |s: &Strip| s.is_line(0) && s.is_line(1);
    let wires = !line(&old) || !line(&s);
    let appended = s.from.len() >= n && s.from.iter().take(n).copied().eq(0..n);
    if wires && !what.is_empty() {
        crate::tele_journal::record(crate::tele_journal::Kind::Act, &format!("graph: {what}"));
    }
    ch.wires |= wires;
    if s.from.len() != n || !appended {
        ch.fx = true;
        // a slot added at the end moves nothing that stood: its switch and its curves go only when
        // it brought them (a preset, a paste)
        let brought = added.iter().any(|(_, off, c)| *off || !c.is_empty());
        ch.bypass |= !appended || brought || added.len() > 1;
        ch.auto |= !appended || brought || added.len() > 1;
        if !appended {
            ch.from = Some(s.from.iter().map(|id| Some(*id).filter(|id| *id < n)).collect());
        }
    }
    edit.bypass.clear();
    edit.auto.clear();
    for (_, off, curves) in slots {
        edit.bypass.push(off);
        edit.auto.push(curves);
    }
    *edit.fx = fx;
    if let Some(l) = edit.lane_of.as_deref_mut() {
        *l = s.lane.clone();
    }
    *edit.links = s.links;
    if let Some(sel) = select {
        // the selected slot where it stands now; one removed leaves its place to the next
        *edit.selected = match s.from.iter().position(|id| *id == sel) {
            Some(at) => ChainSel::Fx(at),
            None if edit.fx.is_empty() => ChainSel::Head,
            None => ChainSel::Fx(sel.min(edit.fx.len() - 1)),
        };
    }
}

/// The points of a wire along its way (`y` — the row or track it runs on; `wrap` — to another band of
/// chips, its socket's number keeping it beside the wires that go the same way).
fn wire_points(a: egui::Pos2, b: egui::Pos2, y: Option<f32>, gap: f32, wrap: Option<usize>) -> Vec<egui::Pos2> {
    let curve = |a: egui::Pos2, b: egui::Pos2, out: &mut Vec<egui::Pos2>| {
        let dx = ((b.x - a.x) * 0.5).max(gap * 0.6);
        let (c, d) = (egui::pos2(a.x + dx, a.y), egui::pos2(b.x - dx, b.y));
        for n in 0..=10 {
            let t = n as f32 / 10.0;
            let u = 1.0 - t;
            let w = [u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t];
            out.push(egui::pos2(
                w[0] * a.x + w[1] * c.x + w[2] * d.x + w[3] * b.x,
                w[0] * a.y + w[1] * c.y + w[2] * d.y + w[3] * b.y,
            ));
        }
    };
    let mut out = Vec::new();
    if b.x < a.x - 1.0 || wrap.is_some() {
        // a wrap to the next band of chips: down the column gap, back along the gap above the
        // destination's row, never across a node
        let k = wrap.unwrap_or(0) as f32 * 3.5;
        let gx = a.x + CHIP_GAP * 0.5 - k * 0.6;
        let gy = b.y - CHIP_H * 0.5 - LANE_GAP * 0.5 - k;
        let bx = b.x - CHIP_GAP * 0.5 + k * 0.6;
        return vec![a, egui::pos2(gx, a.y), egui::pos2(gx, gy), egui::pos2(bx, gy), egui::pos2(bx, b.y), b];
    }
    match y {
        Some(y) if b.x - a.x > gap * 2.0 => {
            curve(a, egui::pos2(a.x + gap, y), &mut out);
            curve(egui::pos2(b.x - gap, y), b, &mut out);
        }
        _ => curve(a, b, &mut out),
    }
    out
}

/// The distance of `p` to a wire.
fn off_wire(p: egui::Pos2, pts: &[egui::Pos2]) -> f32 {
    pts.windows(2)
        .map(|w| {
            let (a, d) = (w[0], w[1] - w[0]);
            let t = if d.length_sq() > 0.0 { ((p - a).dot(d) / d.length_sq()).clamp(0.0, 1.0) } else { 0.0 };
            (a + d * t).distance(p)
        })
        .fold(f32::INFINITY, f32::min)
}

/// The node graph of a chain — the drop-in successor of the chain strip, with its signature.
#[allow(clippy::too_many_arguments)]
pub fn chain_graph(
    ui: &mut egui::Ui,
    id: impl std::hash::Hash + std::fmt::Debug + Copy,
    mut edit: ChainEdit<'_>,
    kinds: impl Into<crate::fx_registry::PickKinds>,
    query: &mut String,
    clipboard: &mut Option<kt_model::ops::FxChainBlock>,
    src_in: kt_time::Tick,
    hover: &mut Option<String>,
    ctx: &mut ChainCtx<'_>,
    mut preview: Option<&mut crate::fx_thumbs::PickerCtx<'_>>,
) -> ChainChanged {
    let kinds = kinds.into();
    // two lanes: a chain of both kinds (the morpher), or a pair's virtual chain with its slots'
    // lanes given (fx-graph D10: the video event's slowed stays on the picture lane though it is
    // an audio kind)
    let both = matches!(kinds, crate::fx_registry::PickKinds::Both) || edit.lane_of.is_some();
    let mut ch = ChainChanged::default();
    edit.bypass.resize(edit.fx.len(), false);
    edit.auto.resize(edit.fx.len(), Vec::new());
    let view_id = egui::Id::new((&id, "fx_graph_view"));
    let mut view: View = ui.data(|d| d.get_temp(view_id)).unwrap_or_default();
    // the scale shown (canvas-view D2): the layout below is drawn at it; the canvas's frame (`CanvasView::show`, after
    // the canvas is measured) eases it and reads the input
    if view.cv.fit
        && !view.banded
        && !ui.input(|i| i.pointer.any_down())
        && let Some((w1, h1)) = view.content1
    {
        // the viewport's size this frame, by the rule below (only its size decides the fit)
        let room_h = ui.clip_rect().height().max(1.0);
        let height = viewport_h(h1, room_h);
        let vp = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(ui.available_width().max(200.0), height));
        let content = crate::canvas_view::DRect::new(crate::canvas_view::D2::new(0.0, 0.0), crate::canvas_view::D2::new(w1 as f64, h1 as f64));
        view.cv.frame_all(vp, content, &graph_opts(), false);
    }
    let z = view.z();
    view.lod = if view.banded { Lod::Chip } else { view.lod.at(z) };
    #[cfg(test)]
    seen::LAST.with(|c| c.set((z, view.lod)));
    // a key of the table pressed over this graph in the frame before
    let mut key_remove: Option<usize> = None;
    if let Some((vid, key)) = ui.data(|d| d.get_temp::<(egui::Id, GraphKey)>(key_slot()))
        && vid == view_id
    {
        ui.data_mut(|d| d.remove::<(egui::Id, GraphKey)>(key_slot()));
        match (key, edit.selected.fx()) {
            (GraphKey::Remove, Some(i)) if i < edit.fx.len() && !edit.fx[i].is_lead_geometry() => key_remove = Some(i),
            (GraphKey::Mute, Some(i)) if i < edit.bypass.len() => {
                edit.bypass[i] = !edit.bypass[i];
                ch.bypass = true;
            }
            (GraphKey::Fit, _) => view.frame_all(),
            (GraphKey::ZoomIn, _) => view.ask = Some(Ask::Zoom(crate::canvas_view::NOTCH)),
            (GraphKey::ZoomOut, _) => view.ask = Some(Ask::Zoom(1.0 / crate::canvas_view::NOTCH)),
            _ => {}
        }
    }

    // the lanes
    let single = match kinds {
        crate::fx_registry::PickKinds::Audio => Lane::Sound,
        _ => Lane::Picture,
    };
    let sound = move |lane: u8| if both { lane == 1 } else { single == Lane::Sound };
    let kind_lane = move |f: &FxInstance| u8::from(both && lane_of(f) == Lane::Sound);
    if edit.links.len() != edit.fx.len() {
        // an owner that changed its slots without the wires: the chain as a line
        let of: Vec<u8> = edit.fx.iter().map(kind_lane).collect();
        *edit.links = kt_model::fx_strip::line_links(&of);
    }
    let lanes_now = |edit: &ChainEdit<'_>| -> Vec<u8> {
        match edit.lane_of.as_deref() {
            Some(l) => (0..edit.fx.len()).map(|i| l.get(i).copied().unwrap_or_else(|| kind_lane(&edit.fx[i]))).collect(),
            None => edit.fx.iter().map(kind_lane).collect(),
        }
    };
    let before = lanes_now(&edit);
    if let Some(op) = toolbar(ui, &mut edit, &before, kinds, query, clipboard, src_in, hover, preview.as_deref_mut(), ctx, &mut ch, &mut view) {
        perform(op, &mut edit, &before, sound, kind_lane, &mut ch);
    }

    let (mut pic, mut snd) = (Vec::new(), Vec::new());
    // a single-kind chain is ONE lane, the layout's first (its kind is only its colour): a sound
    // chain put into the second slot was never laid out, and an audio event's nodes did not show
    // (found-defects 811)
    let of = lanes_now(&edit);
    for (i, l) in of.iter().enumerate() {
        if both && *l == 1 { snd.push(i) } else { pic.push(i) }
    }
    let strip = Strip::new(edit.links, &of);
    let lanes: Vec<Lane> = if both { vec![Lane::Picture, Lane::Sound] } else { vec![single] };
    let pairs = if both { device_pairs(edit.fx, &pic, &snd) } else { Vec::new() };
    let lane_slots = |l: Lane| if l == Lane::Picture || !both { 0 } else { 1 };
    // the layout: a chain that does not branch is one row in its order, as ever; one that does has
    // its arms as rows under it (fx-graph-dag D8)
    let memo_id = view_id.with("laid");
    // the key is compared where the kept layout holds it, never built to be compared (found-defects 947: a clone of
    // the strip, of the pairs and a Vec on every frame to find the memo); it is made only when the layout is laid out
    let kept = ui.data(|d| d.get_temp::<std::sync::Arc<(LaidKey, Laid)>>(memo_id)).filter(|m| {
        (m.0).0 == strip && (m.0).1 == pairs && (m.0).2 == both
            && (m.0).3.len() == edit.fx.len()
            && (m.0).3.iter().zip(edit.fx.iter()).all(|(t, f)| *t == f.is_time_kind())
    });
    // laid out once per wiring: a hover draws what is kept
    let plan = kept.unwrap_or_else(|| {
        let col: Vec<usize> = if strip.is_line(0) && strip.is_line(1) {
            let mut col = vec![0; edit.fx.len()];
            for (c, slots) in columns(&pic, &snd, &pairs).iter().enumerate() {
                for i in slots.iter().flatten() {
                    col[*i] = c;
                }
            }
            col
        } else {
            crate::graph_layout::columns(&strip, &pairs)
        };
        let lane_ids: Vec<u8> = if both { vec![0, 1] } else { vec![0] };
        let lanes: Vec<LaneLayout> = lane_ids.iter().map(|l| crate::graph_layout::lane(&strip, *l, &col)).collect();
        let mut live = vec![false; edit.fx.len()];
        for l in &lane_ids {
            for (a, b) in live.iter_mut().zip(strip.live(*l)) {
                *a |= b;
            }
        }
        let reads = lane_ids.iter().flat_map(|l| read_slots(edit.fx, &strip, *l)).collect();
        let key = (strip.clone(), pairs.clone(), both, edit.fx.iter().map(|f| f.is_time_kind()).collect::<Vec<bool>>());
        let m = std::sync::Arc::new((key, Laid { col, lanes, live, reads }));
        ui.data_mut(|d| d.insert_temp(memo_id, m.clone()));
        m
    });
    let Laid { col, lanes: laid, live, reads } = &plan.1;
    let n_fx = col.iter().map(|c| c + 1).max().unwrap_or(0);
    // rows a node has beyond its parameters: a Merge's mode and matte, a second read's word
    let extra_rows = |edit: &ChainEdit<'_>, i: usize| -> usize {
        let f = &edit.fx[i];
        let merge = if f.is_merge() {
            1 + usize::from(strip.links[i].matte.is_some()) + more_shown(f, &strip.links[i])
        } else if !f.picture_inputs().is_empty() {
            // a kind's named inputs (a channel join, D11): a row per socket past the main one
            1 + more_shown(f, &strip.links[i])
        } else {
            0
        };
        merge + usize::from(reads.contains(&i))
    };

    // the fit: the detailed nodes when they fit the width, else chips in bands
    let aw = ui.available_width().max(200.0);
    let head_full = if edit.head.is_some() { HEAD_W * z } else { END_W * z };
    let head_chip = if edit.head.is_some() { CHIP_W * z } else { END_W * z };
    // a column is as wide as its widest node: one with sliders, or a narrow one without
    let mut col_w: Vec<f32> = vec![NARROW_W * z; n_fx];
    for (i, c) in col.iter().enumerate() {
        if !main_specs(&edit.fx[i]).is_empty() || reads.contains(&i) {
            col_w[*c] = NODE_W * z;
        }
    }
    // the context boxes (the layers over the event, its track) are columns after the chain's own
    // each lane's boxes after its own nodes (a pair: the video event's on the picture lane, the
    // audio event's on the sound lane)
    let ctx_in = |lane: u8| edit.context.iter().filter(move |b| b.lane == lane).count();
    let n_ctx = ctx_in(0).max(ctx_in(1));
    let total = n_fx + n_ctx;
    col_w.extend(std::iter::repeat_n(CTX_W * z, n_ctx));
    let col_x: Vec<f32> = col_w.iter().scan(0.0, |acc, w| {
        let x = *acc;
        *acc += w + (GAP * z);
        Some(x)
    }).collect();
    let detail_w = (PAD * z) * 2.0 + head_full + (GAP * z) + col_w.iter().map(|w| w + (GAP * z)).sum::<f32>() + (END_W * z);
    // the detailed nodes when they fit the width AND leave the form below its room: at most
    // `DETAIL_SHARE` of the window's visible height (a pair's two lanes of sliders took half a
    // window, and the form's fields went under the fold — live `formula`, `vhs_sound`)
    let node_h = |edit: &ChainEdit<'_>, i: usize| (HEADER_H * z) + (main_specs(&edit.fx[i]).len() + extra_rows(edit, i)) as f32 * (ROW_H * z) + (NODE_PAD * z) * 2.0;
    // the height of every row of every lane, and of the lane with its tracks
    let rows_of = |detail: bool| -> Vec<Vec<f32>> {
        lanes
            .iter()
            .zip(laid)
            .map(|(&l, lay)| {
                let li = lane_slots(l) as u8;
                (0..lay.rows)
                    .map(|r| {
                        if !detail {
                            return CHIP_H * z;
                        }
                        let nodes = (0..of.len())
                            .filter(|i| (!both || of[*i] == li) && lay.row[*i] == r)
                            .map(|i| node_h(&edit, i))
                            .fold((HEADER_H * z) + (NODE_PAD * z) * 2.0, f32::max);
                        // a lane's context box with a key has a second line
                        let keyed = r == 0 && edit.context.iter().any(|b| b.lane == li.min(1) && b.key.is_some());
                        if keyed { nodes.max((HEADER_H * z) + (ROW_H * z)) } else { nodes }
                    })
                    .collect()
            })
            .collect()
    };
    let height_of = |rows: &[f32], lay: &LaneLayout| rows.iter().sum::<f32>() + (ARM_GAP * z) * (rows.len() as f32 - 1.0) + (TRACK_H * z) * lay.tracks as f32;
    let detail_rows = rows_of(true);
    let detail_h = (PAD * z) * 2.0
        + detail_rows.iter().zip(laid).map(|(r, l)| height_of(r, l)).sum::<f32>()
        + (lanes.len() as f32 - 1.0) * (LANE_GAP * z);
    let room_h = ui.clip_rect().height().max(1.0);
    // chips are a level of detail of the one layout (canvas-view-and-pick D2): they stand where the nodes stand, in
    // the nodes' rows, so passing the scale moves nothing
    let detail = view.lod != Lod::Chip;
    let widgets = view.lod == Lod::Widgets;
    let banded = view.banded;
    let head_w = if banded { head_chip } else { head_full };
    let row_h: Vec<Vec<f32>> = if banded { rows_of(false) } else { detail_rows };
    let per_band = if banded {
        (((aw - (PAD * z) * 2.0 - head_w - (END_W * z) - (GAP * z) * 2.0) / ((CHIP_W * z) + (CHIP_GAP * z))).floor() as usize).max(1)
    } else {
        usize::MAX / 2
    };
    let bands = if banded { total.div_ceil(per_band).max(1) } else { 1 };
    let band_of = |c: usize| if detail { 0 } else { c / per_band };
    let band_of_node = |x: Node| match x {
        Node::Slot(j, _) => band_of(col[j]),
        Node::Source => 0,
    };
    // a band of chips is as tall as the arms that stand in it
    let lane_rows: Vec<Vec<usize>> = (0..bands)
        .map(|b| {
            lanes
                .iter()
                .zip(laid)
                .map(|(&l, lay)| {
                    let li = lane_slots(l) as u8;
                    (0..of.len()).filter(|i| (!both || of[*i] == li) && band_of(col[*i]) == b).map(|i| lay.row[i] + 1).max().unwrap_or(1)
                })
                .collect()
        })
        .collect();
    let lane_h: Vec<Vec<f32>> = lane_rows
        .iter()
        .enumerate()
        .map(|(b, rows)| {
            rows.iter()
                .enumerate()
                .map(|(n, r)| {
                    let tracks = laid[n].edges.iter().filter(|e| matches!(e.via, Via::Track(_)) && band_of_node(e.from) == b && band_of(col[e.to]) == b).count().min(laid[n].tracks);
                    row_h[n][..*r].iter().sum::<f32>() + (ARM_GAP * z) * (*r as f32 - 1.0) + (TRACK_H * z) * tracks as f32
                })
                .collect()
        })
        .collect();
    let band_h: Vec<f32> = lane_h.iter().map(|h| h.iter().sum::<f32>() + (LANE_GAP * z) * (lanes.len() as f32 - 1.0)).collect();
    let keys_h = if edit.keys.is_empty() { 0.0 } else { (KEY_H * z) + (LANE_GAP * z) };
    // the source dots hang under their nodes: the canvas keeps their row (canvas-view-and-pick D5). A dot under a
    // node of the lowest row stood past the canvas's edge, over the form below, which took the press: Datamosh's
    // vectors could not be dragged out (the owner's z5), the ducking key had the keys' strip under it
    let dotted = ctx.sources.is_some() && edit.fx.iter().any(|f| crate::source_ui::declared(f).is_some());
    let homed = ctx.sound_home.is_some()
        && edit.fx.iter().any(|f| matches!(f, FxInstance::Plugin(p)
            if p.manifest().media == kt_plugin_api::Media::AudioFx && kt_model::plugin_slot::registry().counterpart(&p.id).is_some()));
    let dots_h = if dotted || homed { DOT_ROOM * z } else { 0.0 };
    let content_h = (PAD * z) * 2.0 + band_h.iter().sum::<f32>() + (bands as f32 - 1.0) * (LANE_GAP * z) * 1.5 + keys_h + dots_h;
    // the canvas is a viewport of its own: the layout's height at scale 1, bounded by the share of the window the
    // form below keeps (live `formula`, `vhs_sound`); zooming does not grow the window
    let (w1, h1) = (detail_w / z, content_h / z);
    // the overview shows every band, as the banded fit always did (no scroll for a long chain), and no taller than the
    // share of the window the form below keeps: past it the bands are drawn smaller, to half their size at most
    let height = if view.banded {
        let cap = (room_h * DETAIL_SHARE).max(CHIP_H * 2.0);
        // the fit starts over from full size only in a room larger than the one it started in; a smaller room keeps
        // stepping down from where it is, so dragging the window's edge (whose width egui dips for a frame of the
        // resize) does not make the bands jump to full size (spec-features' advisory on window-fold-guard; t4607)
        if view.band_z >= 1.0 {
            view.band_room = (aw, room_h);
        }
        let grew = aw > view.band_room.0 + 0.5 || room_h > view.band_room.1 + 0.5;
        if grew && view.band_z < 1.0 {
            view.band_z = 1.0;
            view.band_room = (aw, room_h);
            ui.ctx().request_repaint();
        } else if content_h > cap && view.band_z > BAND_Z_MIN + 0.001 {
            view.band_z = (view.band_z - BAND_Z_STEP).max(BAND_Z_MIN);
            ui.ctx().request_repaint();
        }
        // this frame's layout was made at this frame's scale: its height is the layout's; a smaller scale is the next
        // frame's
        content_h.max(CHIP_H * 2.0)
    } else {
        view.band_z = 1.0;
        viewport_h(h1, room_h)
    };
    let (canvas, _) = ui.allocate_exact_size(egui::vec2(aw, height), egui::Sense::hover());
    // the shared canvas (canvas-view D1, D2.7): Ctrl+wheel and a pinch anywhere over the canvas, nodes included (the
    // former `hovered()` of the background made it work only "aimed into emptiness"), eased about the pointer; a middle
    // drag pans; a double click on empty canvas is Frame all; the plain wheel stays the window's
    let content = crate::canvas_view::DRect::new(crate::canvas_view::D2::new(0.0, 0.0), crate::canvas_view::D2::new(w1 as f64, h1 as f64));
    let opts = graph_opts();
    match view.ask.take() {
        Some(Ask::Frame) => view.cv.frame_all(canvas, content, &opts, true),
        Some(Ask::Zoom(f)) => {
            let at = ui.input(|i| i.pointer.latest_pos()).filter(|p| canvas.contains(*p)).unwrap_or(canvas.center());
            view.cv.zoom_by(f, at, canvas, &opts);
        }
        None => {}
    }
    // the overview: framed, a one row that would land below BAND_Z shows as bands (decided for the next frame)
    let one_row = ((aw / (detail_w / z)).min(height / (detail_h / z))) < BAND_Z;
    let want_band = view.cv.fit && one_row;
    if want_band != view.banded && (want_band || view.cv.fit) {
        view.banded = want_band;
        ui.ctx().request_repaint();
    }
    let (_, canvas_resp) = view.cv.show(ui, view_id.with("canvas"), canvas, content, &opts);
    view.cv.keep_in(canvas, content, 40.0);
    crate::widgets::field_probe::note("fx.graph", canvas);
    // the table's keys act here while the pointer is over the graph (`KtApp::graph_keys`)
    if ui.rect_contains_pointer(canvas) {
        let frame = ui.ctx().cumulative_frame_nr();
        ui.data_mut(|d| d.insert_temp(hover_slot(), (view_id, canvas, frame)));
    }
    if canvas_resp.hovered() {
        crate::app::hint_into(hover, canvas_resp.clone(), tr(k::fx::graph::FIT_HINT));
    }
    // the layout's offset on the canvas this frame, screen points
    let pan_s = if view.banded { egui::Vec2::ZERO } else { egui::vec2((-view.cv.pan.x * z as f64) as f32, (-view.cv.pan.y * z as f64) as f32) };
    // Ctrl+Shift+click on empty space: the whole picture again
    if edit.viewer && canvas_resp.clicked() && ctrl_shift(ui) {
        ch.viewer = Some(None);
    }
    let painter = ui.painter_at(canvas);
    painter.rect_filled(canvas, 4.0, ui.visuals().extreme_bg_color);

    // geometry of every node
    let mut rects: Vec<Option<egui::Rect>> = vec![None; edit.fx.len()];
    let mut ctx_rects: Vec<Option<egui::Rect>> = vec![None; edit.context.len()];
    let mut ends: Vec<(Lane, egui::Rect, egui::Rect)> = Vec::new(); // (lane, in, out)
    let lane_y = |li: usize, band: usize| -> f32 {
        let base = canvas.top() + pan_s.y + (PAD * z) + band_h[..band].iter().map(|h| h + (LANE_GAP * z) * 1.5).sum::<f32>();
        base + lane_h[band][..li].iter().sum::<f32>() + (LANE_GAP * z) * li as f32
    };
    let x0 = canvas.left() + (PAD * z) + pan_s.x;
    for (li, &l) in lanes.iter().enumerate() {
        let lslot = lane_slots(l);
        let row_y = |r: usize| row_h[li][..r].iter().map(|h| h + (ARM_GAP * z)).sum::<f32>();
        let input = egui::Rect::from_min_size(egui::pos2(x0, lane_y(li, 0)), egui::vec2(head_w, if detail { HEADER_H * z } else { CHIP_H * z }));
        for i in (0..of.len()).filter(|i| !both || usize::from(of[*i] == 1) == lslot) {
            let c = col[i];
            // a chip stands where its node stands (canvas-view D2.4); the overview wraps chips into bands
            let (band, k) = if banded { (c / per_band, c % per_band) } else { (0, c) };
            let w = if detail { col_w[c] } else { col_w[c].min(CHIP_W * z) };
            let x = if banded { x0 + head_w + (GAP * z) + k as f32 * ((CHIP_W * z) + (CHIP_GAP * z)) } else { x0 + head_w + (GAP * z) + col_x[c] };
            let r = laid[li].row[i];
            let nh = if detail { node_h(&edit, i) } else { CHIP_H * z };
            rects[i] = Some(egui::Rect::from_min_size(egui::pos2(x, lane_y(li, band) + row_y(r)), egui::vec2(w, nh.min(row_h[li][r]))));
        }
        let mine: Vec<usize> = edit.context.iter().enumerate().filter(|(_, b)| b.lane as usize == lslot).map(|(n, _)| n).collect();
        {
            for (m, &n) in mine.iter().enumerate() {
                let c = n_fx + m;
                let (band, k) = if banded { (c / per_band, c % per_band) } else { (0, c) };
                let w = if detail { CTX_W * z } else { (CTX_W * z).min(CHIP_W * z) };
                let x = if banded { x0 + head_w + (GAP * z) + k as f32 * ((CHIP_W * z) + (CHIP_GAP * z)) } else { x0 + head_w + (GAP * z) + col_x[c] };
                let hh = if !detail {
                    CHIP_H * z
                } else if edit.context[n].key.is_some() {
                    (HEADER_H * z) + (ROW_H * z)
                } else {
                    HEADER_H * z
                };
                ctx_rects[n] = Some(egui::Rect::from_min_size(egui::pos2(x, lane_y(li, band)), egui::vec2(w, hh)));
            }
        }
        let cols_here = n_fx + mine.len();
        let (last_band, last_k) = if !banded || cols_here == 0 { (0, cols_here) } else { ((cols_here - 1) / per_band, (cols_here - 1) % per_band + 1) };
        let out_x = if banded {
            x0 + head_w + (GAP * z) + last_k as f32 * ((CHIP_W * z) + (CHIP_GAP * z))
        } else {
            x0 + head_w + (GAP * z) + col_w[..cols_here].iter().map(|w| w + (GAP * z)).sum::<f32>()
        };
        let output = egui::Rect::from_min_size(egui::pos2(out_x, lane_y(li, last_band)), egui::vec2(END_W * z, if detail { HEADER_H * z } else { CHIP_H * z }));
        ends.push((l, input, output));
    }

    // the sockets of a slot: its main input; a Merge's Foreground and Matte; a Sum's further inputs, the wired
    // ones and one free (fx-graph-outputs D9); a keyed effect's key
    let sockets = |edit: &ChainEdit<'_>, i: usize| -> Vec<Socket> {
        let snd = sound(of[i]);
        let mut v = vec![Socket::Main];
        if edit.fx[i].is_merge() || (snd && edit.fx[i].has_key_socket()) || !edit.fx[i].picture_inputs().is_empty() {
            v.push(Socket::Second);
        }
        if edit.fx[i].is_merge() && !snd {
            v.push(Socket::Matte);
        }
        v.extend((0..more_shown(&edit.fx[i], &strip.links[i])).map(|k| Socket::More(k as u8)));
        v
    };
    let in_pos = |edit: &ChainEdit<'_>, r: egui::Rect, i: usize, socket: Socket| -> egui::Pos2 {
        let many = sockets(edit, i).len();
        let y = match (socket, detail) {
            (Socket::Main, true) => (HEADER_H * z) * 0.5,
            (Socket::Second, true) => (HEADER_H * z) + (ROW_H * z) * 0.5,
            (Socket::Matte, true) => (HEADER_H * z) + (ROW_H * z) * 1.5,
            // a Sum has no Matte: its further inputs take the rows after its Foreground's
            (Socket::More(k), true) => (HEADER_H * z) + (ROW_H * z) * (1.5 + f32::from(k)),
            // a chip with more than three sockets spreads them down its edge
            (_, false) if many > 3 => {
                let at = sockets(edit, i).iter().position(|x| *x == socket).unwrap_or(0);
                (CHIP_H * z) * (0.14 + 0.72 * at as f32 / (many - 1) as f32)
            }
            (Socket::Main, false) => if many > 1 { (CHIP_H * z) * 0.22 } else { (CHIP_H * z) * 0.5 },
            (Socket::Second, false) => (CHIP_H * z) * 0.55,
            (Socket::Matte | Socket::More(_), false) => (CHIP_H * z) * 0.86,
        };
        egui::pos2(r.left(), r.top() + y)
    };
    let out_pos = |r: egui::Rect| egui::pos2(r.right(), r.top() + (HEADER_H * z) * 0.5);
    // an extra output k (fx-graph-outputs D5): a node shows a dot under the main one on its right edge; a chip (one
    // row high) along its bottom edge from the right, `OUT_STEP` apart — stacked in its 22 points, the dots' grab zones
    // overlapped and the last one took a press aimed at the first (t4308)
    let out_pos_k = |r: egui::Rect, k: u8| {
        if k == 0 {
            return out_pos(r);
        }
        if detail {
            egui::pos2(r.right(), r.top() + (HEADER_H * z) * 0.5 + (OUT_STEP * z) * f32::from(k))
        } else {
            egui::pos2(r.right() - (OUT_STEP * z) * f32::from(k), r.bottom())
        }
    };
    let gap_x = if detail { GAP * z } else { CHIP_GAP * z };
    // every wire with its points: a node's input (`to`), or the lane's Out (`None`)
    struct Wire {
        lane: u8,
        from: Node,
        to: Option<(usize, Socket)>,
        pts: Vec<egui::Pos2>,
    }
    let mut wires: Vec<Wire> = Vec::new();
    for (n, &(l, input, output)) in ends.iter().enumerate() {
        let lslot = lane_slots(l);
        let start = |x: Node| match x {
            Node::Slot(j, k) => rects[j].map(|r| out_pos_k(r, k)),
            Node::Source => Some(input.right_center()),
        };
        let tracks_top = |band: usize| lane_y(n, band) + row_h[n][..lane_rows[band][n]].iter().map(|h| h + (ARM_GAP * z)).sum::<f32>() - (ARM_GAP * z);
        for e in &laid[n].edges {
            let e: &Edge = e;
            let (Some(a), Some(r)) = (start(e.from), rects[e.to]) else { continue };
            let b = in_pos(&edit, r, e.to, e.socket);
            let from_band = band_of_node(e.from);
            let wrap = (from_band != band_of(col[e.to])).then_some(match e.socket {
                Socket::Main => 0,
                Socket::Second => 1,
                Socket::Matte => 2,
                Socket::More(k) => 3 + usize::from(k),
            });
            let row_mid = |k: usize| lane_y(n, from_band) + row_h[n][..k].iter().map(|h| h + (ARM_GAP * z)).sum::<f32>() + (HEADER_H * z) * 0.5;
            let y = match e.via {
                Via::Direct => None,
                Via::Row(k) => Some(row_mid(k)),
                Via::Track(t) => Some(tracks_top(from_band) + (TRACK_H * z) * (t as f32 + 0.75)),
            };
            wires.push(Wire { lane: lslot as u8, from: e.from, to: Some((e.to, e.socket)), pts: wire_points(a, b, y.filter(|_| wrap.is_none()), gap_x, wrap) });
        }
        // the Output, through the context boxes
        let from = strip.out[lslot].map_or(Node::Source, |j| Node::Slot(j, 0));
        let Some(mut a) = start(from) else { continue };
        for r in edit.context.iter().zip(ctx_rects.iter()).filter(|(b, _)| b.lane as usize == lslot).filter_map(|(_, r)| r.as_ref()) {
            let y = r.top() + r.height().min(HEADER_H * z) * 0.5;
            wires.push(Wire { lane: lslot as u8, from, to: None, pts: wire_points(a, egui::pos2(r.left(), y), None, gap_x, None) });
            a = egui::pos2(r.right(), y);
        }
        let b = egui::pos2(output.left(), output.top() + output.height().min(HEADER_H * z) * 0.5);
        wires.push(Wire { lane: lslot as u8, from, to: None, pts: wire_points(a, b, None, gap_x, None) });
    }
    // what is dragged over this graph
    let pointer = ui.input(|i| i.pointer.interact_pos());
    let released = ui.input(|i| i.pointer.any_released());
    let node_drag = egui::DragAndDrop::payload::<NodeDrag>(ui.ctx()).filter(|d| d.view == view_id).map(|d| *d);
    let wire_drag = egui::DragAndDrop::payload::<WireDrag>(ui.ctx()).filter(|d| d.view == view_id).map(|d| *d);
    let over_node = pointer.and_then(|p| rects.iter().position(|r| r.is_some_and(|r| r.expand(1.0).contains(p))));
    // a node dropped off every node, near a wire of its lane, goes onto that wire
    let onto = match (node_drag, pointer) {
        (Some(d), Some(p)) if over_node.is_none() && canvas.contains(p) => wires
            .iter()
            .enumerate()
            .map(|(n, w)| (n, off_wire(p, &w.pts)))
            .filter(|(_, x)| *x <= WIRE_GRAB)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .filter(|(n, _)| !matches!(wires[*n].from, Node::Slot(j, _) if j == d.slot) && wires[*n].to.is_none_or(|t| t.0 != d.slot))
            .map(|x| x.0),
        _ => None,
    };
    for (n, w) in wires.iter().enumerate() {
        let dead = |x: usize| !live[x] || edit.bypass[x];
        let dim = matches!(w.from, Node::Slot(j, _) if dead(j)) || w.to.is_some_and(|(i, _)| !live[i]);
        let lane = if both && w.lane == 1 { Lane::Sound } else if both { Lane::Picture } else { single };
        let color = match w.from {
            Node::Slot(j, k) if k > 0 => output_color(&edit.fx[j], k, lane),
            _ => lane_color(lane),
        };
        // the wire in the hand is drawn to the pointer, not where it stood
        if wire_drag.is_some_and(|d| d.was.is_some() && d.was == w.to) {
            continue;
        }
        let width = if onto == Some(n) { 3.5 } else { 1.6 };
        painter.add(egui::Shape::line(w.pts.clone(), egui::Stroke::new(width, if dim { color.gamma_multiply(0.4) } else { color })));
        if crate::widgets::field_probe::on() || cfg!(test) {
            // the middle of a wire, where a node is dropped on it
            let name = match w.to {
                Some((i, Socket::Main)) => format!("fx.wire.{i}"),
                Some((i, Socket::Second)) => format!("fx.wire.{i}.fg"),
                Some((i, Socket::Matte)) => format!("fx.wire.{i}.matte"),
                Some((i, Socket::More(k))) => format!("fx.wire.{i}.more{k}"),
                None => format!("fx.wire.out.{}", w.lane),
            };
            crate::widgets::field_probe::note(&name, egui::Rect::from_center_size(w.pts[w.pts.len() / 2], egui::vec2(4.0, 4.0)));
        }
    }
    // a device's frame around both halves; crossing halves are tied by a dotted line
    for &(p, s) in &pairs {
        let (Some(a), Some(b)) = (rects[p], rects[s]) else { continue };
        if (a.left() - b.left()).abs() < 0.5 {
            painter.rect_stroke(a.union(b).expand(3.0), 6.0, egui::Stroke::new(1.0, ui.visuals().weak_text_color()), egui::StrokeKind::Outside);
            painter.line_segment([a.center_bottom(), b.center_top()], egui::Stroke::new(1.5, ui.visuals().weak_text_color()));
        } else {
            painter.extend(egui::Shape::dashed_line(&[a.center(), b.center()], egui::Stroke::new(1.0, ui.visuals().weak_text_color()), 3.0, 3.0));
        }
    }

    // the ends
    for &(l, input, output) in &ends {
        // with a head, every lane starts from it (it spans the lanes); the lane's kind is its colour
        // and its name is the hint
        if edit.head.is_none() {
            end_node(&painter, ui, input, lane_color(l), tr(k::fx::graph::INPUT));
            // a pair's lanes each carry their event's master switch (fx-graph D10)
            if let Some(m2) = edit.master2.as_deref_mut() {
                let on = if lane_slots(l) == 0 { &mut *edit.master_on } else { m2 };
                let cb_rect = egui::Rect::from_min_size(input.left_top() - egui::vec2(0.0, 0.0), egui::vec2(18.0, input.height()));
                let mut child = ui.new_child(egui::UiBuilder::new().max_rect(cb_rect.translate(egui::vec2(-20.0, 0.0)).intersect(canvas)));
                if crate::app::hint_into(hover, child.checkbox(on, ""), tr(k::fx::CHAIN_ON_HINT)).changed() {
                    ch.master = true;
                    if lane_slots(l) == 1 {
                        ch.master2 = true;
                    }
                }
                if crate::widgets::field_probe::on() || cfg!(test) {
                    crate::widgets::field_probe::note(&format!("fx.lane.{}.on", lane_slots(l)), cb_rect);
                }
            }
            let name = match l {
                Lane::Picture => tr(k::fx::graph::PICTURE),
                Lane::Sound => tr(k::fx::graph::SOUND),
            };
            if ui.rect_contains_pointer(input) {
                *hover = Some(name.to_string());
            }
        }
        end_node(&painter, ui, output, lane_color(l), tr(k::fx::graph::OUTPUT));
        crate::widgets::field_probe::note(&format!("fx.dst.{}", lane_slots(l)), output);
        // the Source's own output: a wire from it starts a branch at the very beginning
        let at = input.right_center();
        let r = egui::Rect::from_min_max(egui::pos2(at.x - 3.0, at.y - 8.0), egui::pos2(at.x + gap_x * 0.5, at.y + 8.0));
        crate::widgets::field_probe::note(&format!("fx.src.{}", lane_slots(l)), r);
        let resp = ui.interact(r.intersect(canvas), egui::Id::new((&id, "src", lane_slots(l))), egui::Sense::drag());
        painter.circle_filled(at, if resp.hovered() { 5.0 } else { 3.0 }, lane_color(l));
        let resp = crate::app::hint_into(hover, resp, tr(k::fx::graph::OUT_SOCKET_HINT));
        if resp.drag_started_by(egui::PointerButton::Primary) {
            egui::DragAndDrop::set_payload(ui.ctx(), WireDrag { view: view_id, lane: lane_slots(l) as u8, from: Node::Source, was: None });
        }
    }
    // the head: one node in front of every lane (a morpher's swap acts on both)
    if let Some(h) = edit.head.as_mut() {
        let top = ends.first().map(|e| e.1.top()).unwrap_or(canvas.top() + (PAD * z));
        let bottom = ends.last().map(|e| e.1.bottom()).unwrap_or(top + (HEADER_H * z));
        let r = egui::Rect::from_min_max(egui::pos2(x0, top), egui::pos2(x0 + head_w, bottom));
        painter.rect_filled(r, 5.0, ui.visuals().faint_bg_color);
        painter.rect_stroke(r, 5.0, egui::Stroke::new(1.0, h.color), egui::StrokeKind::Inside);
        let inner = r.shrink2(egui::vec2(NODE_PAD * z, NODE_PAD * z));
        // a child the parent does not grow by: the graph's height is the canvas's, whatever stands in it
        let clip = canvas.intersect(ui.clip_rect());
        let ui = &mut ui.new_child(egui::UiBuilder::new().max_rect(inner).layout(egui::Layout::left_to_right(egui::Align::Min)));
        scale_ui(ui, z);
        ui.set_clip_rect(clip);
        {
            if let Some(on) = h.on.as_deref_mut()
                && crate::app::hint_into(hover, ui.checkbox(on, ""), h.hint).changed()
            {
                ch.head = true;
            }
            let head_on = h.on.as_deref().copied().unwrap_or(true);
            let text = node_name(ui, &h.label, h.color, !head_on, inner.width() - 28.0);
            // a cut label is read whole in the status line: the name first, then the head's own hint,
            // on one line — beyond the strip's room the name alone (dot-memo-popups D2). The check is
            // the layout's own `Galley::elided`, never a count of letters.
            let head_cut = crate::widgets::text_elided(&text);
            let resp = ui.selectable_label(*edit.selected == ChainSel::Head, text);
            let resp = if head_cut {
                crate::app::hint_when(hover, resp, || crate::widgets::name_hint_line(ui, &h.label, h.hint))
            } else {
                crate::app::hint_into(hover, resp, h.hint)
            };
            crate::widgets::field_probe::note("fx.head", resp.rect);
            if resp.clicked() {
                *edit.selected = ChainSel::Head;
                crate::tele_journal::record(crate::tele_journal::Kind::Act, &format!("effect selected: {} (the head)", h.label));
            }
            let head_label = h.label.clone();
            let switchable = h.on.is_some();
            let mut head_toggle = false;
            resp.clone().context_menu(|ui| {
                *ctx.picked = Some(crate::ctx_menu::PanelTarget::FxHead { chain: ctx.chain });
                ui.label(egui::RichText::new(head_label.clone()).strong());
                if switchable {
                    let label = if head_on { tr(k::fx::DISABLE) } else { tr(k::fx::ENABLE) };
                    if ui.button(label).clicked() {
                        head_toggle = true;
                        ui.close();
                    }
                }
            });
            if head_toggle && let Some(on) = h.on.as_deref_mut() {
                *on = !head_on;
                ch.head = true;
            }
        }
    }

    // the context boxes: read-only, a double click opens their own window
    for (n, (b, r)) in edit.context.iter().zip(ctx_rects.iter()).enumerate() {
        let Some(r) = r else { continue };
        let (glyph, color) = match b.target {
            crate::widgets::ContextTarget::Layer(_) => (crate::icons::CARET_RIGHT, crate::theme::MORPH_SLOT),
            crate::widgets::ContextTarget::Track(_) => (crate::icons::CAT_VIDEO, ui.visuals().weak_text_color()),
        };
        painter.rect_filled(*r, 5.0, ui.visuals().faint_bg_color);
        painter.rect_stroke(*r, 5.0, egui::Stroke::new(1.0, color), egui::StrokeKind::Inside);
        let text = format!("{glyph} {} ({})", b.label, b.count);
        // a chip has one line: the key follows the name after an arrow; the box's accessible label
        // always names it
        let shown = match (&b.key, detail) {
            (Some(key), false) => format!("{text} {} {key}", crate::icons::ARROW_LEFT),
            _ => text.clone(),
        };
        let spoken = match &b.key {
            Some(key) => format!("{text} {}", crate::tf!(k::fx::graph::KEY, key)),
            None => text.clone(),
        };
        let room = r.width() - 8.0;
        let galley = node_name(ui, &shown, ui.visuals().text_color(), false, room).into_galley(
            ui,
            Some(egui::TextWrapMode::Truncate),
            room,
            egui::TextStyle::Button,
        );
        let gy = r.top() + (r.height().min(HEADER_H * z) - galley.size().y) * 0.5;
        painter.galley(egui::pos2(r.left() + 4.0, gy), galley, ui.visuals().text_color());
        if let Some(key) = &b.key
            && detail
        {
            painter.text(
                egui::pos2(r.left() + 4.0, r.top() + (HEADER_H * z) + (ROW_H * z) * 0.5 - 2.0),
                egui::Align2::LEFT_CENTER,
                crate::tf!(k::fx::graph::KEY, key),
                egui::TextStyle::Small.resolve(ui.style()),
                ui.visuals().weak_text_color(),
            );
        }
        let resp = ui.interact(r.intersect(canvas), egui::Id::new((&id, "ctx", n)), egui::Sense::click());
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, &spoken));
        crate::widgets::field_probe::note(&format!("fx.ctx.{n}"), *r);
        let resp = crate::app::hint_into(hover, resp, tr(k::fx::graph::CONTEXT_HINT));
        if crate::clicks::double(&resp) {
            ch.open = Some(b.target);
        }
    }

    // the nodes
    let mut op: Option<Op> = key_remove.map(Op::Remove);
    for (i, r) in rects.iter().enumerate() {
        let Some(r) = *r else { continue };
        // a node panned out of the canvas has no widgets (they would stand outside the window)
        if !r.intersects(canvas) {
            continue;
        }
        let lane = if !both { single } else if of[i] == 1 { Lane::Sound } else { Lane::Picture };
        let off = edit.bypass[i];
        let dead = off || !live[i];
        let selected = *edit.selected == ChainSel::Fx(i);
        let stroke = if selected {
            ui.visuals().selection.stroke
        } else {
            egui::Stroke::new(1.0, lane_color(lane).gamma_multiply(if dead { 0.35 } else { 0.8 }))
        };
        painter.rect_filled(r, 5.0, if dead { ui.visuals().extreme_bg_color } else { ui.visuals().faint_bg_color });
        if crate::widgets::field_probe::on() || cfg!(test) {
            crate::widgets::field_probe::note(&format!("fx.node.{i}"), r);
        }
        painter.rect_stroke(r, 5.0, stroke, egui::StrokeKind::Inside);
        let name = crate::fx_editor::fx_display_name(&edit.fx[i]);
        // a device's sound half carries the picture's name: the speaker tells them apart
        let sound_half = matches!(&edit.fx[i], FxInstance::Plugin(p)
            if p.manifest().media == kt_plugin_api::Media::AudioFx
                && kt_model::plugin_slot::registry().counterpart(&p.id).is_some());
        let marked;
        let name = if both && sound_half {
            marked = format!("{} {name}", crate::icons::CAT_VOLUME);
            marked.as_str()
        } else {
            name
        };
        // THE 8-BIT MARK (hdr-sources-to-sdr D12): an island effect's node says so in a deep
        // chain — the person sees which effects limit the picture's HDR highlights. The hint is
        // the hover. A person who asked for nothing (an 8-bit chain) sees no mark.
        let island_marked;
        let name = if edit.deep && kt_fx::plan::is_island_effect(&edit.fx[i]) {
            island_marked = format!("{name} · 8-bit");
            island_marked.as_str()
        } else {
            name
        };
        if edit.deep && kt_fx::plan::is_island_effect(&edit.fx[i]) {
            // the hint: the hover over the node's rect (a hover sense never steals the clicks);
            // the words go through the status line's hint door - no bare popups (t4613)
            let hint = ui.interact(r, ui.id().with("island_hint"), egui::Sense::hover());
            if hint.hovered() {
                crate::app::hint_into(hover, hint, tr(k::fx::EIGHT_BIT_HINT));
            }
        }
        let inner = r.shrink2(egui::vec2(NODE_PAD * z, (NODE_PAD * z) * 0.5));
        let clip = canvas.intersect(ui.clip_rect());
        let mut node_ui = ui.new_child(egui::UiBuilder::new().max_rect(inner).layout(egui::Layout::top_down(egui::Align::Min)));
        node_ui.set_clip_rect(clip);
        scale_ui(&mut node_ui, z);
        // a click anywhere on the node selects it, and its effect opens below (the owner's з5: "a click on a graph node does
        // not open the effect in fx below" — only the name did); the controls inside keep their own action
        let clicked_in = ui.input(|i| i.pointer.primary_clicked() && i.pointer.interact_pos().is_some_and(|p| r.contains(p) && clip.contains(p)));
        if clicked_in && !(edit.viewer && ctrl_shift(ui)) && *edit.selected != ChainSel::Fx(i) {
            *edit.selected = ChainSel::Fx(i);
        }
        {
            let ui = &mut node_ui;
            ui.horizontal(|ui| {
                let mut on = !off;
                let cb = crate::app::hint_into(hover, ui.checkbox(&mut on, ""), if off { tr(k::fx::ENABLE) } else { tr(k::fx::DISABLE) });
                if cb.changed() {
                    edit.bypass[i] = !on;
                    ch.bypass = true;
                }
                if crate::widgets::field_probe::on() {
                    crate::widgets::field_probe::note(&format!("fx.slot.{i}.on"), cb.rect);
                }
                // the switch, the cross and their gaps: the cross stays off the output socket
                let room = inner.width() - 58.0;
                let color = if live[i] { ui.visuals().text_color() } else { ui.visuals().weak_text_color() };
                let text = node_name(ui, name, color, off, room);
                // a cut name is read whole in the status line: the name first, then the slot's own
                // hint, on one line — beyond the strip's room the name alone (dot-memo-popups D2).
                // The check is the layout's own `Galley::elided`, never a count of letters.
                let chip_cut = crate::widgets::text_elided(&text);
                let own = if live[i] { tr(k::fx::SLOT_HINT) } else { tr(k::fx::graph::DANGLING) };
                let drawn = ui.selectable_label(selected, text);
                let slot_id = egui::Id::new((&id, "slot", i));
                let resp = if chip_cut {
                    crate::app::hint_when(
                        hover,
                        ui.interact(drawn.rect.expand2(egui::vec2(0.0, SLOT_GRAB_PAD)), slot_id, egui::Sense::click_and_drag()),
                        || crate::widgets::name_hint_line(ui, name, own),
                    )
                } else {
                    crate::app::hint_into(
                        hover,
                        ui.interact(drawn.rect.expand2(egui::vec2(0.0, SLOT_GRAB_PAD)), slot_id, egui::Sense::click_and_drag()),
                        own,
                    )
                };
                if crate::widgets::field_probe::on() {
                    crate::widgets::field_probe::note(&format!("fx.slot.{i}"), resp.rect);
                }
                // Ctrl+Shift+click: the Viewer — the picture after this node (Blender's viewer node,
                // fx-graph D11), a pointer gesture of the graph like a drag
                let viewer_click = edit.viewer && resp.clicked() && ctrl_shift(ui);
                if viewer_click {
                    ch.viewer = Some(Some(i));
                } else if resp.clicked() {
                    *edit.selected = ChainSel::Fx(i);
                    crate::tele_journal::record(crate::tele_journal::Kind::Act, &format!("effect selected: {name} (slot {i})"));
                }
                if crate::clicks::double(&resp) && !detail {
                    // a chip opens to the detailed nodes: the view zooms to their scale around it
                    view.cv.zoom_by(1.0 / view.cv.target_zoom().x, r.center(), canvas, &opts);
                }
                if resp.drag_started_by(egui::PointerButton::Primary) {
                    egui::DragAndDrop::set_payload(ui.ctx(), NodeDrag { view: view_id, slot: i, lane: of[i] });
                }
                if let Some(d) = node_drag
                    && resp.contains_pointer()
                {
                    if d.lane != of[i] {
                        *hover = Some(tr(k::fx::graph::LANE_REFUSED).to_string());
                    } else if released && d.slot != i {
                        // onto a later node — after it; onto an earlier one — before it
                        op = Some(Op::Shift(d.slot, if d.slot < i { To::After(i) } else { To::Before(i) }));
                    }
                }
                resp.context_menu(|ui| {
                    *ctx.picked = Some(crate::ctx_menu::PanelTarget::FxSlot { chain: ctx.chain, slot: i });
                    ui.label(egui::RichText::new(name).strong());
                    let label = if off { tr(k::fx::ENABLE) } else { tr(k::fx::DISABLE) };
                    if ui.button(label).clicked() {
                        edit.bypass[i] = !off;
                        ch.bypass = true;
                        ui.close();
                    }
                    if ui.button(tr(k::fx::REMOVE_SLOT)).clicked() {
                        op = Some(Op::Remove(i));
                        ui.close();
                    }
                    // the same as dragging the wire off its socket (rule 17)
                    if strip.links[i].second.is_some() && ui.button(crate::tf!(k::fx::graph::TAKE_OFF, socket_name(&edit.fx[i], Socket::Second))).clicked() {
                        op = Some(Op::Disconnect(i, Socket::Second));
                        ui.close();
                    }
                    if strip.links[i].matte.is_some() && ui.button(crate::tf!(k::fx::graph::TAKE_OFF, socket_name(&edit.fx[i], Socket::Matte))).clicked() {
                        op = Some(Op::Disconnect(i, Socket::Matte));
                        ui.close();
                    }
                    for k in 0..strip.links[i].more_len() as u8 {
                        if ui.button(crate::tf!(k::fx::graph::TAKE_OFF, socket_name(&edit.fx[i], Socket::More(k)))).clicked() {
                            op = Some(Op::Disconnect(i, Socket::More(k)));
                            ui.close();
                        }
                    }
                    if let Some((_, by)) = strip.links[i].matte {
                        for b in MATTES {
                            if ui.selectable_label(by == b, matte_name(b)).clicked() {
                                op = Some(Op::By(i, b));
                                ui.close();
                            }
                        }
                    }
                    if edit.viewer && ui.button(tr(k::fx::graph::VIEWER_MENU)).clicked() {
                        ch.viewer = Some(Some(i));
                        ui.close();
                    }
                });
                // every node has its cross, a chip too (R.33: removing is one click on the slot)
                if crate::app::hint_into(hover, ui.small_button(crate::icons::CLEAR), tr(k::fx::REMOVE_SLOT)).clicked() {
                    op = Some(Op::Remove(i));
                }
            });
            if detail {
                if let FxInstance::Merge { mode, .. } = &mut edit.fx[i] {
                    ui.horizontal(|ui| {
                        row_label(ui, tr(k::fx::graph::MODE), z);
                        if widgets {
                            ch.fx |= merge_mode_combo(ui, (&id, "mode", i), mode, 96.0);
                        } else {
                            ui.label(merge_mode_name(*mode));
                        }
                    });
                }
                main_rows_of(ui, &id, i, &mut edit, hover, &mut ch, z, widgets);
                if let Some((_, by)) = strip.links[i].matte
                    && !widgets
                {
                    ui.label(matte_name(by));
                } else if let Some((_, by)) = strip.links[i].matte {
                    let mut pick = by;
                    egui::ComboBox::from_id_salt((&id, "by", i)).width((NODE_W * z) - 16.0).selected_text(matte_name(by)).show_ui(ui, |ui| {
                        for b in MATTES {
                            ui.selectable_value(&mut pick, b, matte_name(b));
                        }
                    });
                    if pick != by {
                        op = Some(Op::By(i, pick));
                    }
                }
                if reads.contains(&i) {
                    let l = ui.weak(format!("{} {}", crate::icons::LOOP, tr(k::fx::graph::READS_AGAIN)));
                    crate::widgets::field_probe::note(&format!("fx.read.{i}"), l.rect);
                    crate::app::hint_into(hover, l, tr(k::fx::graph::READS_AGAIN_HINT));
                }
            }
        }
        if !detail && reads.contains(&i) {
            // a chip says it by a mark at its corner
            let at = egui::Rect::from_center_size(r.right_bottom() - egui::vec2(6.0, 1.0), egui::vec2(11.0, 11.0));
            painter.circle_filled(at.center(), 6.0, ui.visuals().extreme_bg_color);
            painter.text(at.center(), egui::Align2::CENTER_CENTER, crate::icons::LOOP, egui::FontId::proportional(10.0), lane_color(lane));
            crate::widgets::field_probe::note(&format!("fx.read.{i}"), at);
            if ui.rect_contains_pointer(at) {
                *hover = Some(tr(k::fx::graph::READS_AGAIN_HINT).to_string());
            }
        }
        // the sockets, over the node: drag a wire out of the output, off an input
        let socket_rect = |at: egui::Pos2, out: bool, h: f32| {
            let (inn, outw) = (3.0, gap_x * 0.5);
            let x = if out { (at.x - inn, at.x + outw) } else { (at.x - outw, at.x + inn) };
            egui::Rect::from_min_max(egui::pos2(x.0, at.y - h), egui::pos2(x.1, at.y + h))
        };
        let at = out_pos(r);
        // the main output's zone stops where the first extra dot's begins
        let main_h = if detail && !edit.fx[i].outputs_in_use().is_empty() { (OUT_STEP * z) * 0.5 - 0.5 } else { 8.0 };
        let sr = socket_rect(at, true, main_h);
        crate::widgets::field_probe::note(&format!("fx.out.{i}"), sr);
        let resp = ui.interact(sr.intersect(canvas), egui::Id::new((&id, "out", i)), egui::Sense::drag());
        painter.circle_filled(at, if resp.hovered() { 5.0 } else { 3.5 }, lane_color(lane));
        let resp = crate::app::hint_into(hover, resp, tr(k::fx::graph::OUT_SOCKET_HINT));
        if resp.drag_started_by(egui::PointerButton::Primary) {
            egui::DragAndDrop::set_payload(ui.ctx(), WireDrag { view: view_id, lane: of[i], from: Node::Slot(i, 0), was: None });
        }
        // the extra outputs (fx-graph-outputs D5): a dot each, named on hover; a wire drags out of it as out of
        // the main one, and dropped on empty space it opens the picker there
        for (n, o) in edit.fx[i].outputs_in_use().iter().enumerate() {
            let k = (n + 1) as u8;
            let at = out_pos_k(r, k);
            // a grab zone of its own, no wider than the step to the next dot
            let sr = if detail {
                socket_rect(at, true, (OUT_STEP * z) * 0.5 - 0.5)
            } else {
                egui::Rect::from_center_size(at, egui::vec2(OUT_STEP * z - 1.0, OUT_STEP * z - 1.0))
            };
            crate::widgets::field_probe::note(&format!("fx.out.{i}.{k}"), sr);
            let resp = ui.interact(sr.intersect(canvas), egui::Id::new((&id, "out", i, k)), egui::Sense::drag());
            painter.circle_stroke(at, if resp.hovered() { 4.5 } else { 3.0 }, egui::Stroke::new(1.5, output_color(&edit.fx[i], k, lane)));
            // reading it runs the effect a second time where the plan makes it beside the line (fx-graph-outputs 4.3):
            // asked of the plan only while the dot is hovered, and once per chain, wiring and place (spec-features' A1:
            // a plan at every repaint while the pointer moved over the dot), kept beside the view
            let beside = resp.hovered() && !edit.fx[i].is_audio() && {
                // the memo's check collects nothing (spec-features' A1'): the lane's slots are walked, not collected, and
                // the wiring is keyed by the strip it comes from
                let mine = || (0..of.len()).filter(|j| of[*j] == of[i]);
                let at = mine().position(|j| j == i).unwrap_or(0);
                let memo_id = egui::Id::new((&id, "beside", i, k));
                let kept = ui.data(|d| d.get_temp::<std::sync::Arc<BesideMemo>>(memo_id)).filter(|m| {
                    m.at == at && m.strip == strip && m.fx.len() == mine().count() && mine().zip(&m.fx).all(|(j, f)| edit.fx[j] == *f)
                });
                match kept {
                    Some(m) => m.beside,
                    None => {
                        let fx: Vec<kt_model::FxInstance> = mine().map(|j| edit.fx[j].clone()).collect();
                        #[cfg(test)]
                        seen::BESIDE_ASKED.with(|n| n.set(n.get() + 1));
                        let beside = kt_fx::plan::reads_beside(&fx, &strip.wiring(of[i]), at, k);
                        ui.data_mut(|d| d.insert_temp(memo_id, std::sync::Arc::new(BesideMemo { fx, strip: strip.clone(), at, beside })));
                        beside
                    }
                }
            };
            // the dot's name and the words are made on the frame that shows them (found-defects 947: formatted on
            // every frame, they were an allocation per dot per frame, hovered or not)
            let resp = crate::app::hint_when(hover, resp, || {
                let name = crate::i18n::key_by_name(o.name_key).map_or("", tr);
                if beside { crate::tf!(k::fx::graph::OUT_EXTRA_BESIDE_HINT, name) } else { crate::tf!(k::fx::graph::OUT_EXTRA_HINT, name) }
            });
            if resp.drag_started_by(egui::PointerButton::Primary) {
                egui::DragAndDrop::set_payload(ui.ctx(), WireDrag { view: view_id, lane: of[i], from: Node::Slot(i, k), was: None });
            }
        }
        let mine = sockets(&edit, i);
        for &sk in &mine {
            let at = in_pos(&edit, r, i, sk);
            let sr = socket_rect(at, false, if detail { 8.0 } else if mine.len() > 1 { 3.5 } else { 8.0 });
            let tail = match sk {
                Socket::Main => "in".to_string(),
                Socket::Second => "fg".to_string(),
                Socket::Matte => "matte".to_string(),
                Socket::More(k) => format!("more{k}"),
            };
            crate::widgets::field_probe::note(&format!("fx.{tail}.{i}"), sr);
            let resp = ui.interact(sr.intersect(canvas), egui::Id::new((&id, &tail, i)), egui::Sense::drag());
            let wired = strip.links[i].get(sk);
            let lit = resp.contains_pointer() && (wire_drag.is_some() || resp.hovered());
            let radius = if lit { 5.0 } else { 3.5 };
            if wired.is_some() {
                painter.circle_filled(at, radius, lane_color(lane));
            } else {
                painter.circle_filled(at, radius, ui.visuals().extreme_bg_color);
                painter.circle_stroke(at, radius, egui::Stroke::new(1.2, lane_color(lane)));
            }
            // the socket's name and the words are made on the frame that shows them (found-defects 947)
            let resp =
                crate::app::hint_when(hover, resp, || crate::tf!(k::fx::graph::IN_SOCKET_HINT, socket_name(&edit.fx[i], sk)));
            if resp.drag_started_by(egui::PointerButton::Primary)
                && let Some(from) = wired
            {
                egui::DragAndDrop::set_payload(ui.ctx(), WireDrag { view: view_id, lane: of[i], from, was: Some((i, sk)) });
            }
        }
    }
    // a node dropped on a wire
    if released
        && let (Some(d), Some(n)) = (node_drag, onto)
    {
        let w = &wires[n];
        if w.lane != d.lane {
            ch.refused = Some(tr(k::fx::graph::LANE_REFUSED).to_string());
        } else {
            op = Some(Op::Shift(d.slot, match w.to {
                Some((i, sk)) => To::Wire(i, sk),
                None => To::Out,
            }));
        }
    }
    // the wire in the hand, and where it is let go
    let zone = egui::Rect::from_min_max(canvas.min, egui::pos2(canvas.right(), (canvas.bottom() + BRANCH_ZONE).min(ui.clip_rect().bottom())));
    let pending_id = view_id.with("branch");
    if let (Some(d), Some(p)) = (wire_drag, pointer) {
        let at = match d.from {
            Node::Slot(j, k) => rects.get(j).copied().flatten().map(|r| out_pos_k(r, k)),
            Node::Source => ends.iter().find(|e| lane_slots(e.0) as u8 == d.lane).map(|e| e.1.right_center()),
        };
        if let Some(at) = at {
            let color = lane_color(if sound(d.lane) { Lane::Sound } else { Lane::Picture });
            let hand = ui.painter().with_clip_rect(zone);
            hand.add(egui::Shape::line(wire_points(at, p, None, gap_x, None), egui::Stroke::new(2.0, color)));
        }
        if d.was.is_none() {
            *hover = Some(tr(k::fx::graph::OUT_SOCKET_HINT).to_string());
        }
        if released {
            // the socket under the pointer, else the node it stands on: a Merge takes the wire into
            // its free Foreground, any other node into its main input
            let near = (0..rects.len())
                .filter_map(|i| rects[i].map(|r| (i, r)))
                .flat_map(|(i, r)| sockets(&edit, i).into_iter().map(move |sk| (i, r, sk)))
                .map(|(i, r, sk)| (i, sk, in_pos(&edit, r, i, sk).distance(p)))
                .filter(|x| x.2 <= if detail { 12.0 } else { 9.0 })
                .min_by(|a, b| a.2.total_cmp(&b.2))
                .map(|x| (x.0, x.1));
            let target = near.or_else(|| {
                over_node.map(|i| {
                    let l = &strip.links[i];
                    let sk = if (edit.fx[i].is_merge() || !edit.fx[i].picture_inputs().is_empty()) && l.second.is_none() {
                        Socket::Second
                    } else if l.more_len() < edit.fx[i].more_inputs() {
                        // a Sum with its Foreground wired takes the wire into its next further input (D9)
                        Socket::More(l.more_len() as u8)
                    } else {
                        Socket::Main
                    };
                    (i, sk)
                })
            });
            let to_out = ends.iter().find(|e| e.2.expand(6.0).contains(p)).map(|e| lane_slots(e.0) as u8);
            let refuse = |ch: &mut ChainChanged, t: &str| ch.refused = Some(t.to_string());
            match (target, to_out) {
                (Some((i, _)), _) if of[i] != d.lane => refuse(&mut ch, tr(k::fx::graph::LANE_REFUSED)),
                (Some((i, sk)), _) if d.was == Some((i, sk)) => {}
                (Some((i, sk)), _) => {
                    if matches!(d.from, Node::Slot(j, _) if j == i) {
                        refuse(&mut ch, tr(k::fx::graph::WHY_LOOP));
                    } else {
                        op = Some(Op::Connect(i, sk, d.from));
                    }
                }
                (None, Some(l)) if l != d.lane => refuse(&mut ch, tr(k::fx::graph::LANE_REFUSED)),
                (None, Some(_)) => match d.from {
                    Node::Slot(j, 0) if strip.out[usize::from(d.lane == 1)] == Some(j) => {}
                    Node::Slot(j, 0) if strip.readers(d.lane, d.from).is_empty() => op = Some(Op::Out(j)),
                    _ => refuse(&mut ch, tr(k::fx::graph::WHY_OUT)),
                },
                (None, None) if zone.contains(p) => match d.was {
                    Some((_, Socket::Main)) => refuse(&mut ch, tr(k::fx::graph::WHY_MAIN)),
                    Some((i, sk)) => op = Some(Op::Disconnect(i, sk)),
                    None => {
                        ui.data_mut(|m| m.insert_temp(pending_id, Pending { lane: d.lane, from: d.from, at: p }));
                        egui::Popup::open_id(ui.ctx(), pending_id);
                    }
                },
                (None, None) => {}
            }
        }
    }
    // the picker of a branch, where its wire was dropped
    if egui::Popup::is_id_open(ui.ctx(), pending_id)
        && let Some(pend) = ui.data(|m| m.get_temp::<Pending>(pending_id))
    {
        let snd = sound(pend.lane);
        let pk = if snd { crate::fx_registry::PickKinds::Audio } else { crate::fx_registry::PickKinds::from(false) };
        let arm_pv = preview.filter(|_| !snd).and_then(|p| p.place_arm(ctx.chain, pend.from).then_some(p));
        let rows = edit.presets.rows;
        match crate::fx_registry::fx_picker_at(ui, pending_id, pend.at, pk, query, rows, hover, arm_pv) {
            Some(crate::fx_registry::Picked::Fx(f)) => op = Some(Op::Branch { lane: pend.lane, from: pend.from, items: vec![(f, false, Vec::new())], fx_in: Vec::new() }),
            Some(crate::fx_registry::Picked::Merge) => op = Some(Op::Merge { lane: pend.lane, from: Some(pend.from) }),
            Some(crate::fx_registry::Picked::Preset(i)) => {
                if let Some(row) = rows.get(i) {
                    op = Some(Op::Branch { lane: pend.lane, from: pend.from, items: items_of(&row.block, src_in), fx_in: row.block.fx_in.clone() });
                }
            }
            Some(crate::fx_registry::Picked::PresetAction(a)) => *edit.presets.action = Some(a),
            Some(crate::fx_registry::Picked::Head) | None => {}
        }
    }

    // the sidechain keys: a box under the lane, a dashed wire into its compressor
    for (slot, name) in &edit.keys {
        let Some(r) = rects.get(*slot).copied().flatten() else { continue };
        let kr = egui::Rect::from_min_size(
            egui::pos2(r.left(), canvas.bottom() - (PAD * z) - (KEY_H * z)),
            egui::vec2(r.width().min(CTX_W * z), KEY_H * z),
        );
        painter.rect_stroke(kr, 8.0, egui::Stroke::new(1.0, lane_color(Lane::Sound)), egui::StrokeKind::Inside);
        let label = crate::tf!(k::fx::graph::KEY, name);
        painter.text(
            kr.left_center() + egui::vec2(6.0, 0.0),
            egui::Align2::LEFT_CENTER,
            &label,
            egui::TextStyle::Small.resolve(ui.style()),
            ui.visuals().text_color(),
        );
        painter.extend(egui::Shape::dashed_line(
            &[kr.center_top(), egui::pos2(kr.center().x, r.bottom())],
            egui::Stroke::new(1.2, lane_color(Lane::Sound)),
            4.0,
            3.0,
        ));
        crate::widgets::field_probe::note(&format!("fx.key.{slot}"), kr);
    }

    // THE SOURCES (second-source-input D4): a dot under the input of a node whose kind reads a source; dragged,
    // it arms the pick on the timeline (the window turns it into its owner's); a source shows its name by the
    // dot, and under the selected node its box: Raw, This place, a cross
    let mut boxed: Option<(usize, kt_model::sources::SourceRef, bool)> = None;
    // a video track's devices sound on its sound track: their sound halves' dot picks it (D11 (a))
    if let Some(home) = ctx.sound_home {
        for (i, r) in rects.iter().enumerate() {
            let Some(r) = *r else { continue };
            let half = matches!(&edit.fx[i], FxInstance::Plugin(p)
                if p.manifest().media == kt_plugin_api::Media::AudioFx
                    && kt_model::plugin_slot::registry().counterpart(&p.id).is_some());
            if !half || !r.intersects(canvas) {
                continue;
            }
            let at = egui::pos2(r.left() + 8.0, r.bottom() + 7.0);
            if crate::source_ui::dot(ui, at, egui::Id::new((&id, "home_dot", i)), tr(k::fxsrc::SOUND_HOME), true, &format!("fx.homedot.{i}"), hover) {
                ch.pick_home = true;
            }
            ui.painter().with_clip_rect(canvas).text(
                at + egui::vec2(9.0, 0.0),
                egui::Align2::LEFT_CENTER,
                home,
                egui::FontId::proportional(10.0),
                ui.visuals().weak_text_color(),
            );
        }
    }
    for (i, r) in rects.iter().enumerate() {
        let Some(r) = *r else { continue };
        let Some((key, takes_sound)) = crate::source_ui::declared(&edit.fx[i]) else { continue };
        // with no reel to name sources in (the morpher's patch) nobody turns a dot into a pick: no dead control
        if !r.intersects(canvas) || ctx.sources.is_none() {
            continue;
        }
        let src = strip.links.get(i).and_then(|l| l.source);
        let at = egui::pos2(r.left() + 8.0, r.bottom() + 7.0);
        let name = crate::source_ui::input_name(key);
        if crate::source_ui::dot(ui, at, egui::Id::new((&id, "src_dot", i)), name, src.is_some(), &format!("fx.srcdot.{i}"), hover) {
            ch.pick_source = Some(i);
        }
        let Some(src) = src else { continue };
        let Some(view) = ctx.sources else { continue };
        let painter = ui.painter().with_clip_rect(canvas);
        painter.text(
            at + egui::vec2(9.0, 0.0),
            egui::Align2::LEFT_CENTER,
            view.name(&src, takes_sound),
            egui::FontId::proportional(10.0),
            ui.visuals().weak_text_color(),
        );
        if *edit.selected == ChainSel::Fx(i) {
            boxed = Some((i, src, takes_sound));
        }
    }
    // the selected node's box, under the graph in the window's flow (the canvas is fitted to the nodes)
    if let (Some((i, src, takes_sound)), Some(view)) = (boxed, ctx.sources) {
        let b = crate::source_ui::source_box(ui, &src, view, takes_sound, &format!("fx.srcbox.{i}"), hover);
        if let Some(set) = b.set {
            op = Some(Op::Source(i, set));
        }
        if b.show {
            // a place is resolved here, where the owner's row is known: the track standing there now
            let shown = match src.of {
                kt_model::sources::SourceOf::Place(_) => view.flip(&src, takes_sound).unwrap_or(src),
                _ => src,
            };
            ch.show_source = Some((shown, takes_sound));
        }
    }

    view.content1 = Some((w1, h1));
    // a zoom or a pan over the overview leaves it: the one row at scale 1, the node under the pointer in the middle
    if view.banded && !view.cv.fit {
        let p = ui.input(|i| i.pointer.latest_pos()).unwrap_or(canvas.center());
        let i = rects.iter().position(|r| r.is_some_and(|r| r.contains(p))).unwrap_or(0);
        let node_x = (PAD + head_full / z + GAP) as f64 + col.get(i).map_or(0.0, |c| col_x[*c] / z) as f64;
        view.cv.jump_to(crate::canvas_view::D2::new(1.0, 1.0), crate::canvas_view::D2::new(node_x - (aw * 0.5) as f64, 0.0));
        view.banded = false;
        view.lod = Lod::Widgets;
        ui.ctx().request_repaint();
    }
    ui.data_mut(|d| d.insert_temp(view_id, view));

    if let Some(op) = op {
        perform(op, &mut edit, &of, sound, kind_lane, &mut ch);
    }
    if edit.fx.is_empty() {
        ui.weak(tr(k::fx::CHAIN_EMPTY));
    }
    ch
}

const MATTES: [MatteFrom; 4] = [MatteFrom::Luma, MatteFrom::InvLuma, MatteFrom::Alpha, MatteFrom::InvAlpha];

fn matte_name(b: MatteFrom) -> &'static str {
    match b {
        MatteFrom::Luma => tr(k::fx::graph::BY_LUMA),
        MatteFrom::InvLuma => tr(k::fx::graph::BY_INV_LUMA),
        MatteFrom::Alpha => tr(k::fx::graph::BY_ALPHA),
        MatteFrom::InvAlpha => tr(k::fx::graph::BY_INV_ALPHA),
    }
}

/// An input's name for its hint.
fn socket_name(f: &FxInstance, s: Socket) -> String {
    // a kind that names its inputs (a channel join, D11): its catalogue's names
    let named = f.picture_inputs();
    let main = match f {
        FxInstance::Plugin(p) => p.plugin().and_then(|pl| pl.manifest().decl.main_input),
        _ => None,
    };
    let name = |key: &str| crate::i18n::key_by_name(key).map(tr);
    let own = match s {
        Socket::Main => main.and_then(name),
        Socket::Second => named.first().and_then(|k| name(k)),
        Socket::More(k) => named.get(usize::from(k) + 1).and_then(|k| name(k)),
        Socket::Matte => None,
    };
    if let Some(n) = own {
        return n.to_string();
    }
    match s {
        Socket::Main if f.is_merge() => tr(k::fx::graph::BACKGROUND).to_string(),
        Socket::Main => tr(k::fx::graph::INPUT).to_string(),
        Socket::Second if f.is_merge() => tr(k::fx::graph::FOREGROUND).to_string(),
        Socket::Second => tr(k::fx::graph::KEY_SOCKET).to_string(),
        Socket::Matte => tr(k::fx::graph::MATTE).to_string(),
        // a Sum's third input is "Input 3": the Background and the Foreground are its first two
        Socket::More(k) => crate::tf!(k::fx::graph::MORE_INPUT, usize::from(k) + 3),
    }
}

/// How many further-input sockets a node shows (fx-graph-outputs D9): the wired ones and one free, once its
/// Foreground is wired — a Sum grows one input at a time. A kind that names its inputs (a channel join, D11) grows the
/// same way: the further inputs are a packed list, so a later one (the alpha) is offered only after the earlier (blue).
fn more_shown(f: &FxInstance, l: &Links) -> usize {
    let cap = f.more_inputs();
    if cap == 0 || l.second.is_none() {
        return l.more_len().min(cap);
    }
    (l.more_len() + 1).min(cap)
}

fn merge_mode_name(m: MergeMode) -> &'static str {
    match m {
        MergeMode::Blend(b) => crate::track_window::blend_label(b),
        MergeMode::Sum => tr(k::fx::graph::SUM),
        MergeMode::Crossfade => tr(k::fx::graph::CROSSFADE),
    }
}

/// A Merge's mode: the lane's own list (the picture's blend modes, the sound's sum and crossfade).
pub(crate) fn merge_mode_combo(ui: &mut egui::Ui, salt: impl std::hash::Hash + std::fmt::Debug, mode: &mut MergeMode, w: f32) -> bool {
    let name = merge_mode_name;
    let all: Vec<MergeMode> = if mode.is_sound() {
        vec![MergeMode::Sum, MergeMode::Crossfade]
    } else {
        kt_model::BlendMode::ALL.iter().map(|b| MergeMode::Blend(*b)).collect()
    };
    let was = *mode;
    let r = egui::ComboBox::from_id_salt(salt).width(w).selected_text(name(was)).show_ui(ui, |ui| {
        for m in all {
            let r = ui.selectable_value(mode, m, name(m));
            let tag = match m {
                MergeMode::Blend(b) => b.tag(),
                MergeMode::Sum => "sum",
                MergeMode::Crossfade => "crossfade",
            };
            crate::widgets::field_probe::note(&format!("fx.mode.{tag}"), r.rect);
        }
    });
    crate::widgets::field_probe::note("fx.mode", r.response.rect);
    *mode != was
}

/// A block's slots with their keys moved to this carrier's domain ("input to input").
fn items_of(block: &kt_model::ops::FxChainBlock, src_in: kt_time::Tick) -> Vec<Item> {
    let (mut fx, mut bypass, mut auto) = (Vec::new(), Vec::new(), Vec::new());
    kt_model::ops::append_chain_block(&mut fx, &mut bypass, &mut auto, block, src_in);
    fx.into_iter().zip(bypass).zip(auto).map(|((f, b), a)| (f, b, a)).collect()
}

/// A node's main rows (fx-graph D4a): the common row widget at node width; a row under a curve is
/// shown, not edited here — the form below sets its key at the cursor, the one rule of a curved
/// row.
#[allow(clippy::too_many_arguments)]
fn main_rows_of(
    ui: &mut egui::Ui,
    id: &(impl std::hash::Hash + std::fmt::Debug),
    i: usize,
    edit: &mut ChainEdit<'_>,
    hover: &mut Option<String>,
    ch: &mut ChainChanged,
    z: f32,
    widgets: bool,
) {
    for spec in main_specs(&edit.fx[i]) {
        // a row under a curve is named, not edited, here: the form below sets its key at the
        // cursor (the one rule of a curved row)
        if edit.auto.get(i).is_some_and(|c| c.iter().any(|c| c.param == spec.name)) {
            let l = ui.weak(format!("{} {}", crate::icons::CAT_DISTORT, node_row_name(&spec.name)));
            crate::app::hint_into(hover, l, tr(k::fx::graph::CURVED));
            continue;
        }
        ui.horizontal(|ui| {
            if !widgets {
                // the text level (canvas-view D2.4): the row's value read, no control to aim at
                row_label(ui, &node_row_name(&spec.name), z);
                let v = edit.fx[i].get_param(&spec.name).unwrap_or(0.0);
                let shown = match &spec.ty {
                    kt_model::ParamType::Choice { variants } => variants.get(v.round() as usize).map(|c| choice_caption(&spec.name, c)).unwrap_or_default(),
                    _ => crate::widgets::param_text(&spec, v),
                };
                ui.label(shown);
            } else if let kt_model::ParamType::Choice { variants } = &spec.ty {
                row_label(ui, &node_row_name(&spec.name), z);
                let cur = edit.fx[i].get_param(&spec.name).unwrap_or(0.0).round() as usize;
                let shown = variants.get(cur).map(|v| choice_caption(&spec.name, v)).unwrap_or_default();
                let mut pick = cur;
                egui::ComboBox::from_id_salt((id, "main", i, &*spec.name)).width((ui.available_width() - 8.0).max(48.0)).selected_text(shown).show_ui(ui, |ui| {
                    for (n, v) in variants.iter().enumerate() {
                        ui.selectable_value(&mut pick, n, choice_caption(&spec.name, v));
                    }
                });
                if pick != cur && edit.fx[i].set_param(&spec.name, pick as f64) {
                    ch.fx = true;
                }
            } else {
                // the common number of a passport row (`param_value`: range, step, unit) and a
                // slider to the node's edge; written only on a human gesture, and a value the slot
                // already holds is no edit (input-without-work)
                let Some(base) = edit.fx[i].get_param(&spec.name) else { return };
                let mut v = base;
                row_label(ui, &node_row_name(&spec.name), z);
                let r = crate::widgets::param_value(ui, &spec, &mut v);
                ui.spacing_mut().slider_width = (ui.available_width() - 4.0).max(24.0);
                let sl = ui.add(egui::Slider::new(&mut v, spec.min..=spec.max).show_value(false).clamping(egui::SliderClamping::Edits));
                let gesture = |r: &egui::Response| r.dragged() || r.drag_stopped() || r.has_focus() || r.lost_focus() || r.clicked();
                if ((r.changed() && gesture(&r)) || (sl.changed() && gesture(&sl)))
                    && edit.fx[i].set_param(&spec.name, v)
                    && edit.fx[i].get_param(&spec.name) != Some(base)
                {
                    ch.fx = true;
                }
            }
        });
    }
}

/// A main row's caption in a node: the device panels' own captions (the ISP's rows), the common
/// passport captions, and for the rows only a device's face names by its switches (the tape speed,
/// the sound out, the codec size, the audio bitrate) a caption of the graph's own — never the raw
/// row name.
fn node_row_name(name: &str) -> String {
    let own = match name {
        "speed" => Some(tr(k::fx::graph::ROW_SPEED)),
        "audio_out" => Some(tr(k::fx::graph::ROW_SOUND)),
        "lines" => Some(tr(k::fx::graph::ROW_LINES)),
        "audio_kbps" => Some(tr(k::fx::graph::ROW_AUDIO_KBPS)),
        _ => None,
    };
    if let Some(t) = own.or_else(|| crate::isp_panel::row_label(name)) {
        return t.trim_end_matches(':').to_string();
    }
    crate::widgets::param_label(name).trim_end_matches(':').to_string()
}

/// A main row's name in a node: painted, elided to `LABEL_W`. Not a `Label` on purpose — the row's
/// label with its doors (reset by double click, publication by right click) is the form's below;
/// a second widget of the same name would be a second door that does less (rule 17).
fn row_label(ui: &mut egui::Ui, text: &str, z: f32) {
    let (r, _) = ui.allocate_exact_size(egui::vec2(LABEL_W * z, (ROW_H * z) - 4.0), egui::Sense::hover());
    let font = egui::TextStyle::Body.resolve(ui.style());
    let mut job = egui::text::LayoutJob::single_section(
        text.to_string(),
        egui::TextFormat { font_id: font, color: ui.visuals().text_color(), ..Default::default() },
    );
    job.wrap = egui::text::TextWrapping { max_width: (LABEL_W * z) - 2.0, max_rows: 1, overflow_character: Some('…'), ..Default::default() };
    let galley = ui.fonts_mut(|f| f.layout_job(job));
    ui.painter().galley(egui::pos2(r.left(), r.center().y - galley.size().y * 0.5), galley, ui.visuals().text_color());
}

/// A slot's name in one line elided to the node's room — the strip's `elided_name` with the node's
/// width instead of a count of letters.
fn node_name(ui: &egui::Ui, name: &str, color: egui::Color32, off: bool, max_w: f32) -> egui::WidgetText {
    let font = egui::TextStyle::Button.resolve(ui.style());
    let mut job = egui::text::LayoutJob::single_section(
        name.to_string(),
        egui::TextFormat {
            font_id: font,
            color,
            strikethrough: if off { egui::Stroke::new(1.0, color) } else { egui::Stroke::NONE },
            ..Default::default()
        },
    );
    job.wrap = egui::text::TextWrapping { max_width: max_w.max(24.0), max_rows: 1, overflow_character: Some('…'), ..Default::default() };
    egui::WidgetText::Galley(ui.fonts_mut(|f| f.layout_job(job)))
}

fn end_node(painter: &egui::Painter, ui: &egui::Ui, r: egui::Rect, color: egui::Color32, text: &str) {
    painter.rect_filled(r, 10.0, ui.visuals().faint_bg_color);
    painter.rect_stroke(r, 10.0, egui::Stroke::new(1.0, color), egui::StrokeKind::Inside);
    painter.text(r.center(), egui::Align2::CENTER_CENTER, text, egui::TextStyle::Small.resolve(ui.style()), ui.visuals().text_color());
}

/// The bar above the graph: the master switch, the picker, the presets, copy-paste and Fit — the
/// strip's own buttons, so every door stays where a person and a live scenario find it.
#[allow(clippy::too_many_arguments)]
fn toolbar(
    ui: &mut egui::Ui,
    edit: &mut ChainEdit<'_>,
    lanes: &[u8],
    kinds: crate::fx_registry::PickKinds,
    query: &mut String,
    clipboard: &mut Option<kt_model::ops::FxChainBlock>,
    src_in: kt_time::Tick,
    hover: &mut Option<String>,
    mut preview: Option<&mut crate::fx_thumbs::PickerCtx<'_>>,
    ctx: &ChainCtx<'_>,
    ch: &mut ChainChanged,
    view: &mut View,
) -> Option<Op> {
    let strip = Strip::new(edit.links, lanes);
    let sel = edit.selected.fx();
    let mut op = None;
    // the cells show what the click does: in a chain that branches it adds after the selected node
    if let (Some(p), Some(i)) = (preview.as_mut(), add_after(&strip, 0, sel)) {
        p.place_after(ctx.chain, i);
    }
    ui.horizontal_wrapped(|ui| {
        // a pair's switches stand at its lanes' In nodes (fx-graph D10)
        if edit.master2.is_none() {
            if crate::app::hint_into(hover, ui.checkbox(edit.master_on, tr(k::fx::CHAIN_ON)), tr(k::fx::CHAIN_ON_HINT)).changed() {
                ch.master = true;
            }
            ui.separator();
        }
        let head_name = edit.head.as_ref().map(|h| h.label.clone());
        match crate::fx_registry::fx_picker_with_head(ui, kinds, query, head_name.as_deref(), edit.presets.rows, hover, preview) {
            Some(crate::fx_registry::Picked::Preset(i)) => {
                if let Some(row) = edit.presets.rows.get(i) {
                    op = Some(Op::Add { items: items_of(&row.block, src_in), fx_in: row.block.fx_in.clone() });
                }
            }
            Some(crate::fx_registry::Picked::PresetAction(a)) => *edit.presets.action = Some(a),
            Some(crate::fx_registry::Picked::Fx(tmpl)) => {
                op = Some(Op::Add { items: vec![(tmpl, false, Vec::new())], fx_in: Vec::new() });
            }
            // in the selected node's lane: the selected node to the Foreground
            Some(crate::fx_registry::Picked::Merge) => {
                let lane = sel.and_then(|i| lanes.get(i).copied()).unwrap_or(0);
                op = Some(Op::Merge { lane, from: sel.filter(|_| !strip.is_line(lane)).map(|j| Node::Slot(j, 0)) });
            }
            Some(crate::fx_registry::Picked::Head) => *edit.selected = ChainSel::Head,
            None => {}
        }
        let block = |edit: &ChainEdit<'_>| kt_model::ops::FxChainBlock {
            slots: edit
                .fx
                .iter()
                .enumerate()
                .map(|(i, f)| kt_model::ops::FxSlotBlock {
                    fx: f.clone(),
                    bypass: edit.bypass[i],
                    curves: edit.auto.get(i).cloned().unwrap_or_default(),
                    masks: Vec::new(),
                })
                .collect(),
            src_in,
            fx_off: !*edit.master_on,
            // a chain that does not branch is copied as ever: no wiring
            fx_in: if strip.is_line(0) && strip.is_line(1) { Vec::new() } else { kt_model::fx_strip::wiring_of(edit.links, &vec![0; edit.fx.len()], 0) },
        };
        if !edit.fx.is_empty() && crate::app::hint_into(hover, ui.button(tr(k::fx::SAVE_PRESET)), tr(k::fx::SAVE_PRESET_HINT)).clicked() {
            *edit.presets.save = Some(block(edit));
        }
        let hint = Some(tr(k::fx::COPY_CHAIN_HINT));
        if !edit.fx.is_empty() && crate::widgets::icon_action(ui, hover, crate::icons::COPY, tr(k::fx::COPY_CHAIN), hint, true).clicked() {
            let b = block(edit);
            if let Ok(json) = serde_json::to_string_pretty(&b) {
                ui.ctx().copy_text(json);
            }
            *clipboard = Some(b);
        }
        let hint = Some(tr(k::fx::PASTE_CHAIN_HINT));
        if crate::widgets::icon_action(ui, hover, crate::icons::CLIPBOARD, tr(k::fx::PASTE_CHAIN), hint, clipboard.is_some()).clicked()
            && let Some(b) = clipboard.clone()
        {
            op = Some(Op::Add { items: items_of(&b, src_in), fx_in: b.fx_in.clone() });
        }
        let fit = crate::app::hint_into(hover, ui.button(tr(k::fx::graph::FIT)), tr(k::fx::graph::FIT_HINT));
        if crate::widgets::field_probe::on() {
            crate::widgets::field_probe::note("fx.graph.fit", fit.rect);
        }
        if fit.clicked() {
            view.frame_all();
        }
    });
    op
}

/// The Viewer (fx-graph D11): the preview shows the project with ONE event's chain cut to a node and
/// what it is made from — the same composition path, the same sound path (a sound node is heard up to
/// it). In a chain that branches this is the node's ancestors (fx-graph-dag D3), not a prefix.
#[derive(Debug, Clone, PartialEq)]
pub struct Viewer {
    pub clip: kt_model::ClipId,
    /// The model's slots that stay, ascending: the node and its ancestors.
    pub keep: Vec<usize>,
    /// The leading Geometry node stays: the node is at or after it.
    pub lead_on: bool,
    /// The node's name, for the badge over the preview.
    pub name: String,
    /// What is looked at: the picture, or the matte the node leaves (chroma-key-upgrade D6). A state of the
    /// Viewer alone: another node begins with the picture.
    pub view: ViewMode,
    /// The views this node has: none for a sound node; the screen only for a key.
    pub views: &'static [ViewMode],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ViewMode {
    #[default]
    Composite,
    Matte,
    Status,
    /// What the key takes for its screen, before its clips.
    Screen,
}

impl ViewMode {
    const VIDEO: &'static [ViewMode] = &[ViewMode::Composite, ViewMode::Matte, ViewMode::Status];
    const KEY: &'static [ViewMode] = &[ViewMode::Composite, ViewMode::Matte, ViewMode::Status, ViewMode::Screen];

    /// The views of a node of this kind (`None` — the leading Geometry or the source).
    pub fn of(kind: kt_model::ClipKind, fx: Option<&kt_model::FxInstance>) -> &'static [ViewMode] {
        if kind != kt_model::ClipKind::Video {
            &[]
        } else if fx.is_some_and(|f| f.tag() == "greenscreen") {
            Self::KEY
        } else {
            Self::VIDEO
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            ViewMode::Composite => tr(k::fx::graph::VIEW_COMPOSITE),
            ViewMode::Matte => tr(k::fx::graph::VIEW_MATTE),
            ViewMode::Status => tr(k::fx::graph::VIEW_STATUS),
            ViewMode::Screen => tr(k::fx::graph::VIEW_SCREEN),
        }
    }

    pub fn probe(self) -> &'static str {
        match self {
            ViewMode::Composite => "preview.viewer.view.composite",
            ViewMode::Matte => "preview.viewer.view.matte",
            ViewMode::Status => "preview.viewer.view.status",
            ViewMode::Screen => "preview.viewer.view.screen",
        }
    }
}

impl Viewer {
    /// The project the player holds while the Viewer is on: the event (at the root or in a reel)
    /// with its chain cut, its wiring, curves and slot masks with it; nothing else moves.
    pub fn cut(&self, p: &mut kt_model::Project) {
        if let Some(c) = p.clips.edit_where(|c| c.id == self.clip) {
            self.cut_event(c);
        } else if let Some(c) = p.sequences.iter_mut().find_map(|s| s.clips.edit_where(|c| c.id == self.clip)) {
            self.cut_event(c);
        }
    }

    /// The event's chain cut to the node and its ancestors.
    pub fn cut_event(&self, c: &mut kt_model::ClipEvent) {
        let keep: Vec<usize> = self.keep.iter().copied().filter(|i| *i < c.fx.len()).collect();
        c.fx_in = kt_model::fx_graph::derive(&c.fx_in, &keep);
        c.geometry_pos = keep.iter().filter(|i| **i < c.geometry_pos).count();
        c.fx = keep.iter().map(|i| c.fx[*i].clone()).collect();
        c.fx_bypass = keep.iter().map(|i| c.fx_bypass.get(*i).copied().unwrap_or(false)).collect();
        c.fx_auto = keep.iter().map(|i| c.fx_auto.get(*i).cloned().unwrap_or_default()).collect();
        c.masks.slots = keep.iter().map(|i| c.masks.slot(*i).to_vec()).collect();
        c.masks.canonicalize();
        if !self.lead_on {
            c.geometry = Default::default();
            c.geometry_auto.clear();
        }
        self.look_at(c);
    }

    /// The internal stage that draws the matte, at the copy's end (chroma-key-upgrade D6).
    fn look_at(&self, c: &mut kt_model::ClipEvent) {
        let mode = match self.view {
            ViewMode::Composite => return,
            ViewMode::Matte => 0.0,
            ViewMode::Status => 1.0,
            ViewMode::Screen => 2.0,
        };
        // the screen-ness before the clips: a key asked for the whole ramp gives its complement as alpha
        if self.view == ViewMode::Screen
            && let Some(i) = c.fx.len().checked_sub(1)
            && let kt_model::FxInstance::Plugin(slot) = &c.fx[i]
            && let Some(kernel) = slot.plugin().and_then(|p| p.video())
        {
            let excess = match kernel.cook(&slot.values)[2] {
                e if e > 0.0 => e.round(),
                _ => 255.0,
            };
            for (row, v) in [("tolerance", excess), ("softness", excess), ("choke", 0.0), ("soften", 0.0)] {
                c.fx[i].set_param(row, v);
                c.fx_auto[i].retain(|curve| curve.param != row);
            }
        }
        let Some(view) = kt_model::FxInstance::plugin_with("matte_view", &[mode]) else { return };
        c.fx.push(view);
        c.fx_bypass.push(false);
        c.fx_auto.push(Vec::new());
        if !c.fx_in.is_empty() {
            c.fx_in.push(Default::default());
        }
        c.masks.slots.push(Vec::new());
        c.masks.canonicalize();
    }
}

/// Ctrl+Shift held for this frame's click: the modifiers the press itself carried (a press and its
/// release can come in one frame, before the input's held modifiers say so), or the held ones.
fn ctrl_shift(ui: &egui::Ui) -> bool {
    ui.input(|i| {
        (i.modifiers.ctrl && i.modifiers.shift)
            || i.events.iter().any(|e| matches!(e, egui::Event::PointerButton { modifiers, .. } if modifiers.ctrl && modifiers.shift))
    })
}

/// What the last graph drawn showed: its scale and level of detail (canvas-view's t4442 reads the sweep by it).
#[cfg(test)]
pub(crate) mod seen {
    thread_local!(pub(crate) static LAST: std::cell::Cell<(f32, super::Lod)> = const { std::cell::Cell::new((1.0, super::Lod::Widgets)) });
    // how many times a dot's hover asked the plan (t4612)
    thread_local!(pub(crate) static BESIDE_ASKED: std::cell::Cell<usize> = const { std::cell::Cell::new(0) });
}
