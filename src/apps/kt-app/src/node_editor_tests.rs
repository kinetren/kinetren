//! fx-graph v1b (capability `ui-reach`): the node editor in the windows that edit a chain — a
//! device's halves in one column, a drag that reorders within its lane and is refused across lanes,
//! a cross on every node, the fit without scrolling, a huge device kept small.

use crate::app::KtApp;
use crate::i18n::{k, tr};
use crate::layout_tests::harness;
use eframe::egui;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use kt_model::*;

pub(crate) fn clip(id: u64, kind: ClipKind, fx: Vec<FxInstance>) -> ClipEvent {
    ClipEvent {
        role: None, holds: Vec::new(),
        trackers: Vec::new(),
        r#gen: None,
        gen_auto: Vec::new(),
        gen_source: None,
        overrides: Vec::new(),
        geometry: Default::default(),
        geometry_pos: 0,
        geometry_auto: Vec::new(),
        masks: Default::default(),
        id: ClipId(id),
        link_group: Some(GroupId(1)),
        kind,
        lane: 0,
        start: kt_time::Tick(0),
        duration: kt_time::Tick(180_000),
        source_in: kt_time::Tick(0),
        media: MediaId(1),
        gain_db: 0.0,
        reversed: false,
        fx_bypass: vec![],
        fx_auto: vec![],
        fx,
        opacity: 1.0,
        fx_off: false,
        fx_in: Vec::new(),
    }
}

/// A linked pair under a morpher layer carrying `patch`; the layer's window is open.
fn morpher_harness(patch: MorphPatch) -> Harness<'static, KtApp> {
    crate::plugins::install();
    let mut h = harness();
    let app = h.state_mut();
    let mut p = app.model.project().clone();
    p.media.push(MediaRef::new(MediaId(1), "synth:ramp"));
    p.clips.push(clip(1, ClipKind::Video, vec![]));
    p.clips.push(clip(2, ClipKind::Audio, vec![]));
    p.ensure_tracks(LaneKind::Morph, 1);
    p.validate().unwrap();
    app.model = TimelineModel::new(p);
    assert!(app.apply(Command::AddMorpher(MorpherEvent {
        id: MorphId(1),
        lane: 0,
        start: kt_time::Tick(0),
        duration: kt_time::Tick(180_000),
        targets: MorphTargets::Clips { ids: vec![ClipId(1), ClipId(2)] },
        patch,
        timed: true,
        strength: 1.0,
        fade_in: kt_time::Tick::ZERO,
        fade_out: kt_time::Tick::ZERO,
        enabled: true,
    })));
    app.open_morph_editor(MorphId(1));
    h.step();
    h.step();
    settle_graph(&mut h);
    h
}

/// Draw until the graph stands and asks no frame: a window opening grows over frames and the framed graph follows it (canvas-view D1.5);
/// a press aimed at a node before it stood would miss it, as a person's would.
pub(crate) fn settle_graph(h: &mut Harness<'static, KtApp>) {
    let deadline = kt_time::test_deadline();
    let probe = || (crate::widgets::field_probe::rect_of("fx.graph"), crate::widgets::field_probe::rect_of("fx.node.0"));
    let mut last = probe();
    while std::time::Instant::now() < deadline {
        h.step();
        let now = probe();
        // an ease moves the nodes from the frame after the one that started it: it asks that frame
        if now == last && !crate::layout_tests::asks_frame(h) {
            return;
        }
        last = now;
    }
    panic!("the graph never stood still");
}

/// The name label of a node (the speaker marks a device's sound half).
fn node_label(h: &Harness<'_, KtApp>, name: &str) -> egui::Rect {
    h.query_by_label(name).unwrap_or_else(|| panic!("no node “{name}”")).rect()
}

fn sound(name: &str) -> String {
    format!("{} {name}", crate::icons::CAT_VOLUME)
}

/// A drag of the mouse from one place to another, as explicit events.
fn drag(h: &mut Harness<'_, KtApp>, from: egui::Pos2, to: egui::Pos2) {
    h.hover_at(from);
    h.step();
    h.event(egui::Event::PointerButton { pos: from, button: egui::PointerButton::Primary, pressed: true, modifiers: egui::Modifiers::NONE });
    h.step();
    for n in 1..=8 {
        let t = n as f32 / 8.0;
        h.hover_at(from + (to - from) * t);
        h.step();
    }
    h.event(egui::Event::PointerButton { pos: to, button: egui::PointerButton::Primary, pressed: false, modifiers: egui::Modifiers::NONE });
    h.step();
    h.step();
}

fn patch(h: &Harness<'_, KtApp>) -> MorphPatch {
    h.state().model.project().morphers[0].patch.clone()
}

fn tags(fx: &[FxInstance]) -> Vec<&str> {
    fx.iter().map(|f| f.tag()).collect()
}

/// t2994 (fx-graph v1b): a device is one node — in the morpher's node editor VHS Tape's picture half
/// stands over its sound half in one column, the sound half marked with the speaker; the other
/// effects keep their lanes (the blur on the picture, the gain on the sound).
/// - **PATH** double click a morpher block carrying a Blur, VHS Tape and a Gain → the morpher window
///   shows its node editor: the purple source node, Blur and VHS Tape on the picture lane, Gain and
///   VHS Tape's sound on the sound lane, the tape's two halves one above the other in one frame
#[test]
fn t2994_a_device_s_halves_stand_in_one_column() {
    crate::plugins::install();
    let mut h = morpher_harness(MorphPatch {
        video_fx: vec![FxInstance::blur(4), FxInstance::builtin("vhs_tape")],
        audio_fx: vec![FxInstance::plugin("gain").unwrap()],
        ..Default::default()
    });
    h.step();
    let p = patch(&h);
    assert_eq!(tags(&p.audio_fx), ["gain", "vhs_tape_sound"], "the layer does not hold the tape's sound");
    let tape = node_label(&h, "VHS Tape");
    let tape_sound = node_label(&h, &sound("VHS Tape"));
    let blur = node_label(&h, crate::fx_editor::fx_display_name(&FxInstance::blur(4)));
    let gain = node_label(&h, crate::fx_editor::fx_display_name(&FxInstance::plugin("gain").unwrap()));
    assert!((tape.left() - tape_sound.left()).abs() < 1.0, "the halves are not one column: {tape:?} {tape_sound:?}");
    assert!(tape_sound.top() > tape.bottom(), "the sound half is not under the picture half");
    assert!((blur.top() - tape.top()).abs() < 1.0, "Blur left the picture lane");
    assert!((gain.top() - tape_sound.top()).abs() < 1.0, "Gain left the sound lane");
    assert!(blur.left() < tape.left() && gain.left() < tape_sound.left(), "the order of the lanes is not the chain's");
    assert!(crate::widgets::field_probe::rect_of("fx.graph").is_some(), "no node editor in the morpher window");
}

/// t2995 (fx-graph v1b): a drag reorders within its lane and is refused across lanes; every node
/// has its cross, and the device's cross takes both halves.
/// - **PATH** in the morpher's node editor drag Blur onto VHS Tape → Blur stands after the tape →
///   drag Gain onto VHS Tape (another lane) → nothing changes → click the cross of VHS Tape's
///   picture half → both halves go
#[test]
fn t2995_reorder_within_a_lane_refuse_across_remove_a_device() {
    crate::plugins::install();
    let mut h = morpher_harness(MorphPatch {
        video_fx: vec![FxInstance::blur(4), FxInstance::builtin("vhs_tape")],
        audio_fx: vec![FxInstance::plugin("gain").unwrap()],
        ..Default::default()
    });
    let blur_name = crate::fx_editor::fx_display_name(&FxInstance::blur(4));
    let gain_name = crate::fx_editor::fx_display_name(&FxInstance::plugin("gain").unwrap());
    let (from, to) = (node_label(&h, blur_name).center(), node_label(&h, "VHS Tape").center());
    drag(&mut h, from, to);
    assert_eq!(tags(&patch(&h).video_fx), ["vhs_tape", "blur"], "the drag within the lane did not reorder");
    let before = patch(&h);
    let (from, to) = (node_label(&h, gain_name).center(), node_label(&h, "VHS Tape").center());
    drag(&mut h, from, to);
    assert_eq!(patch(&h), before, "a drag across the lanes changed the chain");
    // every node has its cross; the tape's (on its row, right of its name) takes both halves
    let crosses: Vec<egui::Rect> = h.query_all_by_label(crate::icons::CLEAR).map(|n| n.rect()).collect();
    assert!(crosses.len() >= 4, "a node without its cross: {}", crosses.len());
    let tape = node_label(&h, "VHS Tape");
    let x = crosses
        .iter()
        .filter(|r| (r.center().y - tape.center().y).abs() < 8.0 && r.left() > tape.right() - 1.0)
        .min_by(|a, b| a.left().total_cmp(&b.left()))
        .copied()
        .expect("VHS Tape's cross");
    h.hover_at(x.center());
    h.step();
    for pressed in [true, false] {
        h.event(egui::Event::PointerButton { pos: x.center(), button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE });
    }
    h.step();
    h.step();
    let p = patch(&h);
    assert_eq!(tags(&p.video_fx), ["blur"], "the device's cross left a half on the picture");
    assert_eq!(tags(&p.audio_fx), ["gain"], "the device's cross left its sound");
}

/// The event's effects window over one video event carrying `fx`.
pub(crate) fn fx_harness(fx: Vec<FxInstance>) -> Harness<'static, KtApp> {
    fx_harness_on(harness(), fx)
}

/// The same window in a given harness (a double click needs a short step).
pub(crate) fn fx_harness_on(mut h: Harness<'static, KtApp>, fx: Vec<FxInstance>) -> Harness<'static, KtApp> {
    crate::plugins::install();
    let app = h.state_mut();
    let mut p = app.model.project().clone();
    p.media.push(MediaRef::new(MediaId(1), "synth:ramp"));
    let mut c = clip(1, ClipKind::Video, fx);
    c.link_group = None;
    c.fx_bypass = vec![false; c.fx.len()];
    p.clips.push(c);
    p.validate().unwrap();
    app.model = TimelineModel::new(p);
    app.open_fx_editor(ClipId(1));
    h.step();
    h.step();
    h
}

fn fx_window(h: &Harness<'_, KtApp>) -> egui::Rect {
    h.ctx.memory(|m| m.area_rect(egui::Id::new(("fx", ClipId(1))))).expect("the effects window")
}

/// t2999 (fx-graph D4a): a huge device stays a small node — Camera ISP's node shows at most three
/// rows whatever its passport holds, and dragging its exposure slider in the node sets the row in
/// the model in one step.
/// - **PATH** add Camera ISP to an event → its node shows two or three sliders, no more → drag the
///   exposure slider in the node to the right → the preview brightens; the ISP panel stays below
#[test]
fn t2999_a_huge_device_stays_a_small_node() {
    crate::plugins::install();
    let isp = FxInstance::plugin("camera_isp").expect("camera_isp");
    let rows = isp.param_specs().len();
    let mut h = fx_harness(vec![isp]);
    // the ISP's node: the one holding its name (the event's leading Geometry node stands first)
    let name = node_label(&h, "Camera ISP");
    let node = (0..4)
        .filter_map(|i| crate::widgets::field_probe::rect_of(&format!("fx.node.{i}")))
        .find(|r| r.contains_rect(name))
        .expect("the ISP node");
    let sliders: Vec<egui::Rect> =
        h.query_all_by_role(egui::accesskit::Role::Slider).map(|n| n.rect()).filter(|r| node.contains_rect(*r)).collect();
    assert!(!sliders.is_empty() && sliders.len() <= 3, "{} sliders in a node of a {rows}-row device", sliders.len());
    assert!(node.height() <= 22.0 + 3.0 * 22.0 + 4.0 + 0.5, "the node grows with the passport: {node:?}");
    let before = h.state().model.project().clips[0].fx[0].get_param("exposure_ev").unwrap();
    let s = sliders[0];
    drag(&mut h, s.center(), s.center() + egui::vec2(s.width() * 0.4, 0.0));
    let after = h.state().model.project().clips[0].fx[0].get_param("exposure_ev").unwrap();
    assert!(after > before, "the node's exposure slider did not reach the model: {before} → {after}");
}

/// t3001 (fx-graph v1b): a long chain fits without scrolling — 24 effects open as chips inside the
/// window's width; Ctrl+wheel over the graph opens the detailed nodes, "Frame all" returns the fit.
/// - **PATH** open the effects window of an event with 24 effects → every node is in view as a chip
///   → Ctrl+wheel over the graph → the detailed nodes with their sliders → click "Frame all" → all
///   the chips again
#[test]
fn t3001_a_long_chain_fits_without_scrolling() {
    crate::plugins::install();
    let fx: Vec<FxInstance> = (0..24).map(|i| if i % 2 == 0 { FxInstance::blur(2) } else { FxInstance::builtin("vignette") }).collect();
    let mut h = fx_harness(fx);
    let win = fx_window(&h);
    let nodes = |_: &Harness<'_, KtApp>| -> Vec<egui::Rect> {
        (0..24).map(|i| crate::widgets::field_probe::rect_of(&format!("fx.node.{i}")).expect("a node")).collect()
    };
    for r in nodes(&h) {
        assert!(r.left() >= win.left() && r.right() <= win.right(), "a node outside the window's width: {r:?} in {win:?}");
        assert!(r.height() < 30.0, "the long chain did not fold to chips: {r:?}");
    }
    let graph = crate::widgets::field_probe::rect_of("fx.graph").expect("the graph");
    h.hover_at(graph.center());
    h.step();
    h.event(egui::Event::Zoom(1.3));
    h.step();
    h.step();
    assert!(nodes(&h).iter().any(|r| r.height() > 30.0), "Ctrl+wheel did not open the detailed nodes");
    h.get_by_label(tr(k::fx::graph::FIT)).click();
    h.step();
    h.step();
    assert!(nodes(&h).iter().all(|r| r.height() < 30.0), "Frame all did not return the fit");
}

/// t2996 (fx-graph v1c, the owner's Q3 "Yes, as boxes"): what applies to an event AFTER its own
/// effects stands in its graph as read-only boxes in the render's order — the morpher layers over
/// it bottom up, then its track's stage with the sidechain key — and a double click on a layer's
/// box opens that layer's window; the track window draws the key as a box wired into its compressor.
/// - **PATH** double click an audio event under two morpher layers on a track whose compressor is
///   keyed by the music track → its effects window shows the event's nodes, then two purple layer
///   boxes, then the track's box with "Key: …" → double click the first layer box → that morpher's
///   window opens → open the track's window → the key box stands under its compressor
#[test]
fn t2996_layers_and_the_track_stand_after_the_event() {
    crate::plugins::install();
    // a double click is two presses closer than egui's 0.3 s: the harness steps 20 ms
    let mut h = crate::layout_tests::harness_lang_dt(crate::i18n::Lang::Ru, Some(0.02));
    let app = h.state_mut();
    let mut p = app.model.project().clone();
    p.media.push(MediaRef::new(MediaId(1), "synth:sine"));
    let mut a = clip(1, ClipKind::Audio, vec![FxInstance::plugin("gain").unwrap()]);
    a.link_group = None;
    p.clips.push(a);
    p.ensure_tracks(LaneKind::Audio, 2);
    p.ensure_tracks(LaneKind::Morph, 2);
    let music = p.track_at(LaneKind::Audio, 1).unwrap().id;
    let comp = FxInstance::plugin("compressor").unwrap();
    let track = p.track_at(LaneKind::Audio, 0).unwrap().id;
    if let Some(t) = p.track_at_mut(LaneKind::Audio, 0) {
        t.fx = vec![comp];
        t.fx_bypass = vec![false];
        // the key is the slot's source (second-source-input)
        let src = kt_model::sources::SourceRef::new(kt_model::sources::SourceOf::Track(music));
        assert!(kt_model::set_key_source(&t.fx, &mut t.fx_in, 0, Some(src)));
    }
    for (id, lane) in [(1u64, 0u32), (2, 1)] {
        p.morphers.push(MorpherEvent {
            id: MorphId(id),
            lane,
            start: kt_time::Tick(0),
            duration: kt_time::Tick(180_000),
            targets: MorphTargets::Clips { ids: vec![ClipId(1)] },
            patch: MorphPatch { audio_fx: vec![FxInstance::plugin("gain").unwrap()], ..Default::default() },
            timed: true,
            strength: 1.0,
            fade_in: kt_time::Tick::ZERO,
            fade_out: kt_time::Tick::ZERO,
            enabled: true,
        });
    }
    p.validate().unwrap();
    let order = p.layers_over(&p.clips[0].clone());
    assert_eq!(order.len(), 2, "both layers reach the event");
    app.model = TimelineModel::new(p);
    app.open_fx_editor(ClipId(1));
    h.step();
    h.step();
    let boxes: Vec<egui::Rect> = (0..3).map(|n| crate::widgets::field_probe::rect_of(&format!("fx.ctx.{n}")).expect("a context box")).collect();
    // the reading order: a band, then left to right (the chips wrap into bands)
    let read = |r: &egui::Rect| (r.top().round() as i32, r.left().round() as i32);
    assert!(read(&boxes[0]) < read(&boxes[1]) && read(&boxes[1]) < read(&boxes[2]), "the boxes are not in the render's order: {boxes:?}");
    let gain = crate::widgets::field_probe::rect_of("fx.node.0").expect("the event's own node");
    assert!(read(&gain) < read(&boxes[0]), "a layer stands before the event's own effects");
    let first = tr(k::fx::graph::LAYER).replace("{0}", &order[0].0.to_string());
    assert!(h.query_all_by_label_contains(&first).next().is_some(), "the first box is not the lower layer “{first}”");
    let music_name = crate::track_window::track_name(h.state().model.project(), music).unwrap();
    let key = tr(k::fx::graph::KEY).replace("{0}", &music_name);
    assert!(h.query_all_by_label_contains(&key).next().is_some(), "the track's box does not name its key “{key}”");
    // a double click on the first layer's box opens its window
    let c = boxes[0].center();
    h.hover_at(c);
    h.step();
    for _ in 0..2 {
        for pressed in [true, false] {
            h.event(egui::Event::PointerButton { pos: c, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE });
            h.step();
        }
    }
    h.step();
    h.step();
    assert!(h.state().morph_editors.iter().any(|e| e.id == order[0] && e.open), "the layer's window did not open");
    // the track window: the key box under the compressor
    h.state_mut().open_track_window(track);
    h.step();
    h.step();
    assert!(crate::widgets::field_probe::rect_of("fx.key.0").is_some(), "the track window draws no key box");
}

/// t3000 (fx-graph v1b-live, found-defects 811): a single-lane SOUND chain draws its nodes — an
/// audio event's effects window shows its Gain and Pitch Shift as nodes, not In → Out alone.
/// - **PATH** double click an audio event carrying Gain and Pitch Shift → its effects window shows
///   both as nodes between In and Out
#[test]
fn t3000_an_audio_event_s_chain_draws_its_nodes() {
    crate::plugins::install();
    let mut h = harness();
    let app = h.state_mut();
    let mut p = app.model.project().clone();
    p.media.push(MediaRef::new(MediaId(1), "synth:sine"));
    let mut a = clip(1, ClipKind::Audio, vec![FxInstance::plugin("gain").unwrap(), FxInstance::plugin("pitch_shift").unwrap()]);
    a.link_group = None;
    a.fx_bypass = vec![false, false];
    p.clips.push(a);
    p.validate().unwrap();
    app.model = TimelineModel::new(p);
    app.open_fx_editor(ClipId(1));
    h.step();
    h.step();
    for i in 0..2 {
        assert!(crate::widgets::field_probe::rect_of(&format!("fx.node.{i}")).is_some(), "the audio event's node {i} is not drawn");
    }
}

/// A key of the table pressed as a person does: down and up with its modifiers.
fn press(h: &mut Harness<'_, KtApp>, chord: crate::controls::Chord) {
    let modifiers = egui::Modifiers { alt: chord.alt, ctrl: chord.ctrl, shift: chord.shift, command: chord.ctrl, mac_cmd: false };
    for pressed in [true, false] {
        h.event(egui::Event::Key { key: chord.key, physical_key: None, pressed, repeat: false, modifiers });
    }
    h.step();
    h.step();
}

/// t3002 (fx-graph v1c): the key table's own commands act on the graph under the pointer — the
/// mute key switches the selected node, Delete removes it, zoom in opens the detailed nodes and zoom
/// to fit returns the fit (in a style that binds zoom keys; the owner's zooms with the wheel) — and
/// the timeline's event under the window stays untouched.
/// - **PATH** in an event's effects window click the Blur node → with the pointer over the graph press
///   the mute key → Blur is struck through → press Delete → Blur goes, the event stays on the timeline
///   → press zoom in → the detailed nodes → press zoom to fit → the fit again
#[test]
fn t3002_the_table_s_keys_act_on_the_graph_under_the_pointer() {
    use crate::controls::Cmd;
    crate::plugins::install();
    let fx: Vec<FxInstance> = (0..10).map(|i| if i == 0 { FxInstance::blur(2) } else { FxInstance::builtin("vignette") }).collect();
    let mut h = fx_harness(fx);
    let blur = node_label(&h, crate::fx_editor::fx_display_name(&FxInstance::blur(2)));
    h.hover_at(blur.center());
    h.step();
    for pressed in [true, false] {
        h.event(egui::Event::PointerButton { pos: blur.center(), button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE });
    }
    h.step();
    h.step();
    let keys = |h: &Harness<'_, KtApp>, c: Cmd| h.state().start.controls.choice.keys_of(c).first().copied().expect("a bound key");
    let mute = keys(&h, Cmd::TrackMute);
    press(&mut h, mute);
    let c = h.state().model.project().clips[0].clone();
    assert_eq!(c.fx_bypass.first().copied(), Some(true), "the mute key did not switch the selected node");
    let del = keys(&h, Cmd::Delete);
    press(&mut h, del);
    let p = h.state().model.project();
    assert_eq!(p.clips.len(), 1, "Delete over the graph deleted the timeline's event");
    assert!(p.clips[0].fx.iter().all(|f| f.tag() != "blur"), "Delete over the graph did not remove the selected node");
    let nodes = || (1..10).filter_map(|i| crate::widgets::field_probe::rect_of(&format!("fx.node.{i}"))).collect::<Vec<_>>();
    assert!(nodes().iter().all(|r| r.height() < 30.0), "the scene starts from the chips");
    // the owner's own style zooms with the wheel and binds no zoom key: the zoom keys are a style's
    h.state_mut().start.controls = crate::controls::Controls::new(crate::controls::Choice::of(crate::controls::Style::Premiere));
    let zin = keys(&h, Cmd::ZoomIn);
    press(&mut h, zin);
    assert!(nodes().iter().any(|r| r.height() > 30.0), "zoom in over the graph did not open the detailed nodes");
    let fit = keys(&h, Cmd::ZoomFit);
    press(&mut h, fit);
    assert!(nodes().iter().all(|r| r.height() < 30.0), "zoom to fit over the graph did not return the fit");
    // the '+' key zooms the graph in every style, the owner's included (canvas-view D1.6); with Ctrl it is not a zoom
    h.state_mut().start.controls = crate::controls::Controls::new(crate::controls::Choice::of(crate::controls::Style::Own));
    let plus = crate::controls::Chord { key: egui::Key::Plus, ctrl: false, shift: false, alt: false };
    press(&mut h, crate::controls::Chord { ctrl: true, ..plus });
    assert!(nodes().iter().all(|r| r.height() < 30.0), "Ctrl+'+' over the graph zoomed it");
    for _ in 0..3 {
        press(&mut h, plus);
    }
    assert!(nodes().iter().any(|r| r.height() > 30.0), "the '+' key over the graph did not zoom it in");
}

/// t3004 (fx-graph D10): an event and its linked audio are ONE graph — VHS Tape put on the picture
/// stands as one device over both events, its sound half on the sound lane under its picture half;
/// the sound half's switch turns the AUDIO event's slot off and leaves the picture's; the picture
/// half's cross takes the device off both events.
/// - **PATH** double click a video event linked to its audio, carrying VHS Tape → the effects window
///   shows one graph: the picture lane with VHS Tape, the sound lane with its sound half under it →
///   click the sound half's checkbox → it is struck through, the picture keeps the tape → click the
///   picture half's cross → the tape goes from both events
#[test]
fn t3004_an_event_and_its_audio_are_one_graph() {
    crate::plugins::install();
    let mut h = harness();
    let app = h.state_mut();
    let mut p = app.model.project().clone();
    p.media.push(MediaRef::new(MediaId(1), "synth:ramp"));
    p.clips.push(clip(1, ClipKind::Video, vec![]));
    p.clips.push(clip(2, ClipKind::Audio, vec![FxInstance::plugin("gain").unwrap()]));
    p.validate().unwrap();
    app.model = TimelineModel::new(p);
    assert!(app.apply(Command::SetFx { id: ClipId(1), fx: vec![FxInstance::builtin("vhs_tape")] }));
    app.open_fx_editor(ClipId(1));
    h.step();
    h.step();
    let tape = node_label(&h, "VHS Tape");
    let tape_sound = node_label(&h, &sound("VHS Tape"));
    assert!((tape.left() - tape_sound.left()).abs() < 1.0, "the halves are not one column: {tape:?} {tape_sound:?}");
    assert!(tape_sound.top() > tape.bottom(), "the sound half is not under the picture half");
    // the sound half's own switch: the audio event's slot
    let boxes: Vec<egui::Rect> = h.query_all_by_role(egui::accesskit::Role::CheckBox).map(|n| n.rect()).collect();
    let cb = boxes
        .iter()
        .filter(|r| (r.center().y - tape_sound.center().y).abs() < 8.0 && r.right() <= tape_sound.left() + 1.0)
        .max_by(|a, b| a.right().total_cmp(&b.right()))
        .copied()
        .expect("the sound half's checkbox");
    click_at(&mut h, cb.center());
    let m = &h.state().model;
    let a = m.clip(ClipId(2)).unwrap();
    let ai = a.fx.iter().position(|f| f.tag() == "vhs_tape_sound").expect("the audio holds the sound half");
    assert_eq!(a.fx_bypass.get(ai).copied(), Some(true), "the sound half's switch did not reach the audio event");
    assert!(!m.clip(ClipId(1)).unwrap().fx_bypass.first().copied().unwrap_or(false), "the picture's tape was switched off with it");
    // the picture half's cross takes the device off both events
    let crosses: Vec<egui::Rect> = h.query_all_by_label(crate::icons::CLEAR).map(|n| n.rect()).collect();
    let tape = node_label(&h, "VHS Tape");
    let x = crosses
        .iter()
        .filter(|r| (r.center().y - tape.center().y).abs() < 8.0 && r.left() > tape.right() - 1.0)
        .min_by(|a, b| a.left().total_cmp(&b.left()))
        .copied()
        .expect("the picture half's cross");
    click_at(&mut h, x.center());
    let m = &h.state().model;
    assert!(m.clip(ClipId(1)).unwrap().fx.iter().all(|f| f.tag() != "vhs_tape"), "the tape stayed on the picture");
    assert!(m.clip(ClipId(2)).unwrap().fx.iter().all(|f| f.tag() != "vhs_tape_sound"), "the device's sound outlived it");
    assert!(m.clip(ClipId(2)).unwrap().fx.iter().any(|f| f.tag() == "gain"), "the audio's own effect went too");
}

fn click_at(h: &mut Harness<'_, KtApp>, at: egui::Pos2) {
    h.hover_at(at);
    h.step();
    for pressed in [true, false] {
        h.event(egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE });
    }
    h.step();
    h.step();
}

/// t2997 (fx-graph D11): the Viewer — Ctrl+Shift+click on a node gives the preview the project with
/// that event's chain cut after the node (the one composition path draws it), the right-click menu
/// does the same; Esc gives the whole project back and the window stays; the model never changes.
/// - **PATH** in an event's effects window Ctrl+Shift+click the Blur node → the preview shows the
///   picture after Blur with the badge "Viewer: Blur" → press Esc → the whole picture, the window open
#[test]
fn t2997_the_viewer_shows_the_picture_after_a_node() {
    crate::plugins::install();
    let mut h = fx_harness(vec![FxInstance::blur(3), FxInstance::builtin("vignette")]);
    let model_before = h.state().model.project().clone();
    let blur = node_label(&h, crate::fx_editor::fx_display_name(&FxInstance::blur(3)));
    h.hover_at(blur.center());
    h.step();
    let mods = egui::Modifiers { ctrl: true, shift: true, command: true, ..Default::default() };
    for pressed in [true, false] {
        h.event(egui::Event::PointerButton { pos: blur.center(), button: egui::PointerButton::Primary, pressed, modifiers: mods });
    }
    h.step();
    h.step();
    let v = h.state().viewer.clone().expect("Ctrl+Shift+click did not turn the Viewer on");
    assert_eq!(v.clip, ClipId(1));
    let tags_in = |p: &Project| p.clips.iter().find(|c| c.id == ClipId(1)).map(|c| c.fx.iter().map(|f| f.tag().to_string()).collect::<Vec<_>>());
    assert_eq!(tags_in(&h.state().player.project()), Some(vec!["blur".to_string()]), "the preview's project is not cut after Blur");
    assert_eq!(h.state().model.project(), &model_before, "the Viewer changed the model");
    // Esc: the whole picture, the window stays
    h.key_press(egui::Key::Escape);
    h.step();
    h.step();
    assert!(h.state().viewer.is_none(), "Esc did not end the Viewer");
    assert_eq!(tags_in(&h.state().player.project()), Some(vec!["blur".to_string(), "vignette".to_string()]), "the whole chain did not come back");
    assert!(h.state().fx_editors.iter().any(|e| e.open), "Esc closed the window instead of ending the Viewer");
}

/// t3235 (track-device-sound, kkt-26.11.18b line 29): VHS Tape on a whole video
/// track — its window draws the track and its sound track as one graph, the tape's halves one
/// column; the sound half's switch reaches the audio track only; "Device sound: None" takes the
/// half off; Cancel restores both tracks.
/// - **PATH** right click Video 1's header → Track properties → the track window opens → add VHS
///   Tape → the graph shows the picture lane and the sound lane with the tape's two halves in one
///   column, and the row "Device sound: Audio 1" appears → click the sound half's switch → it is
///   off, the picture half stays on → pick "None" in the row → the sound lane goes, the row stays
#[test]
fn t3235_a_track_device_and_its_sound_track_are_one_graph() {
    crate::plugins::install();
    let mut h = harness();
    let app = h.state_mut();
    let v1 = app.model.project().track_at(LaneKind::Video, 0).unwrap().id;
    let a1 = app.model.project().track_at(LaneKind::Audio, 0).unwrap().id;
    let before = (app.model.project().track(v1).cloned(), app.model.project().track(a1).cloned());
    app.open_track_window(v1);
    h.step();
    // the tape, as the picker's click sends it: the model links the sound track of the same number
    {
        let app = h.state_mut();
        let g = app.track_win.as_ref().unwrap().gesture;
        app.apply_coalesced(Command::SetTrackFx { id: v1, fx: vec![FxInstance::builtin("vhs_tape")], bypass: vec![] }, g);
    }
    h.step();
    h.step();
    assert_eq!(h.state().model.project().track(v1).unwrap().sound, Some(a1));
    assert!(crate::widgets::field_probe::rect_of("track.sound").is_some(), "the Device sound row is not drawn");
    let tape = node_label(&h, "VHS Tape");
    let tape_sound = node_label(&h, &sound("VHS Tape"));
    assert!((tape.left() - tape_sound.left()).abs() < 1.0, "the halves are not one column: {tape:?} {tape_sound:?}");
    assert!(tape_sound.top() > tape.bottom(), "the sound half is not under the picture half");
    let boxes: Vec<egui::Rect> = h.query_all_by_role(egui::accesskit::Role::CheckBox).map(|n| n.rect()).collect();
    let cb = boxes
        .iter()
        .filter(|r| (r.center().y - tape_sound.center().y).abs() < 8.0 && r.right() <= tape_sound.left() + 1.0)
        .max_by(|a, b| a.right().total_cmp(&b.right()))
        .copied()
        .expect("the sound half's checkbox");
    click_at(&mut h, cb.center());
    let p = h.state().model.project();
    let a = p.track(a1).unwrap();
    let ai = a.fx.iter().position(|f| f.tag() == "vhs_tape_sound").expect("the audio track holds the sound half");
    assert_eq!(a.fx_bypass.get(ai).copied(), Some(true), "the sound half's switch did not reach the audio track");
    assert!(!p.track(v1).unwrap().fx_bypass.first().copied().unwrap_or(false), "the picture half went off with it");
    // "Device sound: None"
    click_at(&mut h, crate::widgets::field_probe::rect_of("track.sound").unwrap().center());
    let none = crate::widgets::field_probe::rect_of("track.sound.none").expect("the None item");
    click_at(&mut h, none.center());
    let p = h.state().model.project();
    assert_eq!(p.track(v1).unwrap().sound, None);
    assert!(p.track(a1).unwrap().fx.is_empty(), "clearing the link left the half");
    assert!(h.query_by_label(&sound("VHS Tape")).is_none(), "the sound lane stayed");
    assert!(crate::widgets::field_probe::rect_of("track.sound").is_some(), "the row went with the link");
    // Cancel restores both tracks
    click_at(&mut h, crate::widgets::field_probe::rect_of("track.cancel").unwrap().center());
    let p = h.state().model.project();
    assert_eq!((p.track(v1).cloned(), p.track(a1).cloned()), before, "Cancel left a track changed");
}

/// t3237 (found-defects 820): Datamosh picked in a video TRACK's window is refused aloud — a stream
/// stage decodes an event's own stream and the engine skips the slot on a track — and the chain
/// stays as it was; another effect from the same picker lands.
/// - **PATH** right click Video 1's header → Track properties → open the graph's picker → type
///   "mosh" → click Datamosh → the status line says Datamosh breaks an event's own stream and a
///   track has none, the graph holds no Datamosh node → pick Blur → it stands on the track
#[test]
fn t3237_datamosh_on_a_track_is_refused_with_its_reason() {
    crate::plugins::install();
    let mut h = harness();
    let v1 = h.state().model.project().track_at(LaneKind::Video, 0).unwrap().id;
    h.state_mut().open_track_window(v1);
    h.step();
    h.step();
    let pick = |h: &mut Harness<'_, KtApp>, query: &str, tag: &str| {
        click_at(h, crate::widgets::field_probe::rect_of("fxreg.add").expect("the graph's picker").center());
        h.event(egui::Event::Text(query.into()));
        h.step();
        h.step();
        let cell = crate::widgets::field_probe::rect_of(&format!("fxreg.tpl.{tag}")).unwrap_or_else(|| panic!("no {tag} in the picker"));
        click_at(h, cell.center());
    };
    pick(&mut h, "mosh", "datamosh");
    let app = h.state();
    assert!(app.model.project().track(v1).unwrap().fx.is_empty(), "Datamosh landed on the track");
    let said = app.error_status.as_ref().map(|(t, _)| t.clone()).unwrap_or_default();
    assert_eq!(said, tr(k::track::NO_STREAM), "the refusal did not name its reason");
    pick(&mut h, "blur", "blur");
    assert_eq!(h.state().model.project().track(v1).unwrap().fx.len(), 1, "an ordinary effect did not land");
}

// ---- fx-graph-dag v2d: branches and merges ------------------------------------------------------

fn at(name: &str) -> egui::Pos2 {
    crate::widgets::field_probe::rect_of(name).unwrap_or_else(|| panic!("nothing published “{name}”")).center()
}

/// The node (its strip index) whose name label is `name`.
fn node_of(h: &Harness<'_, KtApp>, name: &str) -> usize {
    let label = node_label(h, name);
    (0..16)
        .find(|i| crate::widgets::field_probe::rect_of(&format!("fx.node.{i}")).is_some_and(|r| r.expand(1.0).contains_rect(label)))
        .unwrap_or_else(|| panic!("“{name}” stands in no node"))
}

/// A wire let go on the empty space under the graph, then a row of the picker that opens there.
fn branch(h: &mut Harness<'_, KtApp>, from: &str, search: &str, probe: &str) {
    let g = crate::widgets::field_probe::rect_of("fx.graph").expect("the graph");
    let to = egui::pos2(g.center().x, g.bottom() + 12.0);
    drag(h, at(from), to);
    pick_row(h, search, probe);
}

fn pick_row(h: &mut Harness<'_, KtApp>, search: &str, probe: &str) {
    h.step();
    h.event(egui::Event::Text(search.to_string()));
    h.step();
    h.step();
    let c = at(probe);
    h.hover_at(c);
    h.step();
    click_at(h, c);
    h.step();
}

fn event(h: &Harness<'_, KtApp>) -> ClipEvent {
    h.state().model.project().clips.iter().find(|c| c.id == ClipId(1)).unwrap().clone()
}

/// The wiring by names: slot → what its main, second and matte inputs read.
fn wired(h: &Harness<'_, KtApp>) -> Vec<String> {
    use kt_model::fx_graph::{Node, Socket, reads_of};
    let c = event(h);
    let name = |n: Node| match n {
        Node::Source => "source".to_string(),
        Node::Slot(j, _) => c.fx[j].tag().to_string(),
    };
    (0..c.fx.len())
        .map(|i| {
            let ins: Vec<String> = reads_of(&c.fx_in, i)
                .map(|(n, s)| match s {
                    Socket::Main => name(n),
                    Socket::Second => format!("fg:{}", name(n)),
                    Socket::Matte => format!("matte:{}", name(n)),
                    Socket::More(k) => format!("more{k}:{}", name(n)),
                })
                .collect();
            format!("{}<{}", c.fx[i].tag(), ins.join(","))
        })
        .collect()
}

fn said(h: &Harness<'_, KtApp>) -> String {
    h.state().error_status.as_ref().map(|(t, _)| t.clone()).unwrap_or_default()
}

/// t3218 (fx-graph-dag D8): a wire from a node's output let go on empty space opens the picker
/// there; the picked effect is a new arm (a row under the trunk, dim until it reaches Out); Merge is
/// the picker's first row and takes the Output as its Background; a wire onto a Merge's Matte socket
/// connects it; Slowed picked on the selected arm stands in the arm and is marked as a second read.
/// Each gesture is one undo step, and "Cancel" of the window gives the line back.
/// - **PATH** double click an event carrying a Blur → its node editor shows In → Geometry → Blur →
///   Out → drag a wire from Geometry's output to the empty space below → the picker opens there →
///   pick Vignette → a second row appears under the trunk with Vignette wired from Geometry → drag
///   from Blur's output to the empty space → pick Merge → Merge stands before Out with Blur in
///   Background → drag a wire from Vignette's output onto Merge's Matte socket → it connects →
///   click Vignette and pick Slowed+Reverb → it stands after Vignette in the arm, marked "Reads the
///   source again"
#[test]
fn t3218_a_branch_a_merge_and_a_matte_by_gestures() {
    crate::plugins::install();
    let mut h = fx_harness(vec![FxInstance::blur(3)]);
    let line = event(&h);
    let undo0 = h.state().model.undo_depth();
    let lead = node_of(&h, crate::fx_editor::fx_display_name(&FxInstance::geometry()));
    branch(&mut h, &format!("fx.out.{lead}"), "vignette", "fxreg.tpl.vignette");
    assert_eq!(wired(&h), ["vignette<source", "blur<source"], "the arm did not start at the Geometry's output");
    assert_eq!(h.state().model.undo_depth(), undo0 + 1, "the branch is not one undo step");
    let (v, b) = (node_of(&h, "Vignette"), node_of(&h, "Blur"));
    let r = |i: usize| crate::widgets::field_probe::rect_of(&format!("fx.node.{i}")).unwrap();
    assert!(r(v).top() > r(b).bottom() - 1.0, "the arm is not a row under the trunk: {:?} {:?}", r(v), r(b));

    branch(&mut h, &format!("fx.out.{b}"), "merge", "fxreg.merge");
    assert_eq!(wired(&h), ["vignette<source", "blur<source", "merge<blur"], "Merge does not stand before Out on the blur");
    assert_eq!(h.state().model.undo_depth(), undo0 + 2);

    let (v, m) = (node_of(&h, "Vignette"), node_of(&h, "Merge"));
    drag(&mut h, at(&format!("fx.out.{v}")), at(&format!("fx.matte.{m}")));
    assert_eq!(wired(&h)[2], "merge<blur,matte:vignette", "the wire did not reach the Matte socket");
    assert_eq!(h.state().model.undo_depth(), undo0 + 3);

    // the picker's click adds after the selected node of a chain that branches
    let label = node_label(&h, "Vignette").center();
    h.hover_at(label);
    h.step();
    click_at(&mut h, label);
    let add = at("fxreg.add");
    h.hover_at(add);
    h.step();
    click_at(&mut h, add);
    pick_row(&mut h, "slowed", "fxreg.tpl.slowed_reverb");
    assert_eq!(
        wired(&h),
        ["vignette<source", "blur<source", "slowed_reverb<vignette", "merge<blur,matte:slowed_reverb"],
        "Slowed did not land in the arm"
    );
    assert_eq!(h.state().model.undo_depth(), undo0 + 4);
    let s = node_of(&h, "Slowed+Reverb");
    assert!(crate::widgets::field_probe::rect_of(&format!("fx.read.{s}")).is_some(), "the second read is not marked");
    let c = event(&h);
    assert_eq!(kt_model::fx_graph::read_count(&c.fx, &c.fx_in), 2);

    // four steps back: the line the window opened with, and forward again
    for _ in 0..4 {
        h.state_mut().undo();
    }
    h.step();
    assert_eq!(event(&h), line, "four undos did not give the line back");
    for _ in 0..4 {
        h.state_mut().redo();
    }
    h.step();
    h.step();
    // the window's Cancel takes its whole session back, wires with slots
    let cancel = at("fx.cancel");
    h.hover_at(cancel);
    h.step();
    click_at(&mut h, cancel);
    h.step();
    assert_eq!(event(&h), line, "Cancel left the branches");
}

/// t3219 (fx-graph-dag D8): a wire dragged off a Merge's Foreground disconnects it and the arm, kept,
/// is drawn dim; a node dropped on a wire of an arm stands on that wire; the cross on a slot of a
/// chain that branches keeps the wiring (found-defects 903); the key of the table does the same.
/// - **PATH** an event with Blur on the trunk, Vignette in an arm and a Merge → drag the wire off
///   Merge's Foreground socket to empty space → Vignette is dim, the picture is the trunk's → drag
///   from Vignette's output back onto the Foreground socket → drag Glow from the trunk onto the
///   arm's wire → Glow stands in the arm → click the cross of Merge → Blur is the Output, the arm stays
#[test]
fn t3219_disconnect_insert_on_a_wire_and_remove() {
    use kt_model::fx_graph::{FxIn, SlotInputs};
    crate::plugins::install();
    let mut h = fx_harness(vec![FxInstance::blur(3)]);
    let merge = FxInstance::Merge { mode: MergeMode::Blend(BlendMode::Screen), mix: 1.0 };
    // vignette(0, source) glow(1, source) blur(2) merge(3: blur, fg vignette)
    let w = vec![
        SlotInputs::default(),
        SlotInputs { main: FxIn::Source, ..Default::default() },
        SlotInputs::default(),
        SlotInputs { main: FxIn::Prev, second: Some(FxIn::Slot(0)), matte: None, ..Default::default() },
    ];
    let fx = vec![FxInstance::builtin("vignette"), FxInstance::builtin("glow"), FxInstance::blur(3), merge];
    assert!(h.state_mut().apply_batch(vec![
        Command::SetFx { id: ClipId(1), fx },
        Command::SetFxIn { id: ClipId(1), fx_in: w },
    ]));
    h.step();
    h.step();
    assert_eq!(wired(&h), ["vignette<source", "glow<source", "blur<glow", "merge<blur,fg:vignette"]);
    let g = crate::widgets::field_probe::rect_of("fx.graph").unwrap();
    let undo0 = h.state().model.undo_depth();
    let m = node_of(&h, "Merge");
    drag(&mut h, at(&format!("fx.fg.{m}")), egui::pos2(g.center().x, g.bottom() + 12.0));
    assert_eq!(wired(&h)[3], "merge<blur", "the wire did not come off");
    assert_eq!(event(&h).fx.len(), 4, "the arm went with its wire");
    assert_eq!(h.state().model.undo_depth(), undo0 + 1);
    let v = node_of(&h, "Vignette");
    drag(&mut h, at(&format!("fx.out.{v}")), at(&format!("fx.fg.{m}")));
    assert_eq!(wired(&h)[3], "merge<blur,fg:vignette");
    // Glow onto the wire from the arm into the Merge
    let (glow, wire) = (node_label(&h, "Glow").center(), at(&format!("fx.wire.{m}.fg")));
    drag(&mut h, glow, wire);
    assert_eq!(wired(&h), ["vignette<source", "glow<vignette", "blur<source", "merge<blur,fg:glow"], "Glow is not on the arm's wire");
    // Delete over the graph: the selected node of a chain that branches goes with its wires kept
    let label = node_label(&h, "Glow").center();
    h.hover_at(label);
    h.step();
    click_at(&mut h, label);
    h.key_press(egui::Key::Delete);
    h.step();
    h.step();
    assert_eq!(wired(&h), ["vignette<source", "blur<source", "merge<blur,fg:vignette"], "Delete broke the wiring");
    // the Merge's cross: its Background is the Output again, the arm stays and dangles
    let m = node_of(&h, "Merge");
    let node = crate::widgets::field_probe::rect_of(&format!("fx.node.{m}")).unwrap();
    let x = h.query_all_by_label(crate::icons::CLEAR).map(|n| n.rect()).find(|r| node.contains_rect(*r)).expect("Merge's cross");
    h.hover_at(x.center());
    h.step();
    click_at(&mut h, x.center());
    h.step();
    assert_eq!(wired(&h), ["vignette<source", "blur<source"]);
    let c = event(&h);
    assert_eq!(kt_model::fx_graph::reaches_output(&c.fx_in, 2), [false, true], "the blur is not the Output");
}

/// t3220 (fx-graph-dag D8, rule 16): what the graph cannot do is refused in the status line and
/// changes nothing — the leading Geometry into an arm, a wire that closes a loop, a wire across
/// lanes, a fifth read, a picture's Merge mode never offered on the sound lane.
/// - **PATH** in a graph with an arm drag the Geometry node onto the arm's wire → the status line
///   says it stays before the first branch → drag a wire from Merge onto Blur's input → "would close
///   a loop" → in a morpher drag a wire from a picture node onto a sound node → refused → add a Merge
///   on the sound lane → its mode list is Sum and Crossfade
#[test]
fn t3220_refusals_name_their_reason_and_change_nothing() {
    use kt_model::fx_graph::{FxIn, SlotInputs};
    crate::plugins::install();
    let mut h = fx_harness(vec![FxInstance::blur(3)]);
    let mosh = FxInstance::plugin("datamosh").unwrap();
    let merge = || FxInstance::Merge { mode: MergeMode::default(), mix: 1.0 };
    let src = || SlotInputs { main: FxIn::Source, ..Default::default() };
    let onto = |main: u32| SlotInputs { main: FxIn::Slot(main), second: Some(FxIn::Prev), matte: None, ..Default::default() };
    // three Datamosh arms merged one by one over a blur: four reads
    let fx = vec![FxInstance::blur(3), mosh.clone(), merge(), mosh.clone(), merge(), mosh, merge()];
    let w = vec![SlotInputs::default(), src(), onto(0), src(), onto(2), src(), onto(4)];
    assert!(h.state_mut().apply_batch(vec![Command::SetFx { id: ClipId(1), fx }, Command::SetFxIn { id: ClipId(1), fx_in: w }]));
    h.step();
    h.step();
    let c = event(&h);
    assert_eq!(kt_model::fx_graph::read_count(&c.fx, &c.fx_in), kt_model::fx_graph::MAX_READS, "scene");
    let lead = node_of(&h, crate::fx_editor::fx_display_name(&FxInstance::geometry()));
    // a fifth read
    branch(&mut h, &format!("fx.out.{lead}"), "slowed", "fxreg.tpl.slowed_reverb");
    // dangling it opens nothing: the read is refused where it would reach Out
    let dangling = event(&h);
    let s = node_of(&h, "Slowed+Reverb");
    let last = (0..16).filter(|i| crate::widgets::field_probe::rect_of(&format!("fx.matte.{i}")).is_some()).max().unwrap();
    drag(&mut h, at(&format!("fx.out.{s}")), at(&format!("fx.matte.{last}")));
    assert_eq!(event(&h), dangling, "a fifth read was made");
    assert_eq!(said(&h), crate::tf!(k::fx::graph::WHY_READS, kt_model::fx_graph::MAX_READS));
    // a loop: the Output into the first blur
    let b = node_of(&h, "Blur");
    drag(&mut h, at(&format!("fx.out.{last}")), at(&format!("fx.in.{b}")));
    assert_eq!(event(&h), dangling, "a loop was made");
    assert_eq!(said(&h), tr(k::fx::graph::WHY_LOOP));
    // the lead into an arm: onto Slowed's wire
    let geo = crate::widgets::field_probe::rect_of(&format!("fx.slot.{lead}")).unwrap_or_else(|| node_label(&h, crate::fx_editor::fx_display_name(&FxInstance::geometry())));
    let to = node_label(&h, "Slowed+Reverb").center();
    drag(&mut h, geo.center(), to);
    assert_eq!(event(&h), dangling, "the lead moved into an arm");
    assert_eq!(said(&h), tr(k::fx::graph::WHY_LEAD));

    // across lanes, and the sound lane's Merge
    let mut h = morpher_harness(MorphPatch {
        video_fx: vec![FxInstance::blur(4)],
        audio_fx: vec![FxInstance::plugin("gain").unwrap()],
        ..Default::default()
    });
    let before = patch(&h);
    let (b, g) = (node_of(&h, "Blur"), node_of(&h, crate::fx_editor::fx_display_name(&FxInstance::plugin("gain").unwrap())));
    drag(&mut h, at(&format!("fx.out.{b}")), at(&format!("fx.in.{g}")));
    assert_eq!(patch(&h), before, "a wire crossed the lanes");
    assert_eq!(said(&h), tr(k::fx::graph::LANE_REFUSED));
    let gr = crate::widgets::field_probe::rect_of("fx.graph").unwrap();
    drag(&mut h, at(&format!("fx.out.{g}")), egui::pos2(gr.center().x, gr.bottom() + 12.0));
    pick_row(&mut h, "merge", "fxreg.merge");
    let p = patch(&h);
    assert_eq!(tags(&p.audio_fx), ["gain", "merge"], "the Merge is not on the sound lane");
    assert!(matches!(p.audio_fx[1], FxInstance::Merge { mode: MergeMode::Sum, .. }), "{:?}", p.audio_fx[1]);
    assert_eq!(tags(&p.video_fx), ["blur"]);
}

/// t3207 (fx-graph-dag D3): the Viewer on a node of an arm gives the player the node and what it is
/// made from — not the slots that stand before it in the list; Esc gives the whole graph back and
/// the model never changes.
/// - **PATH** an event with Glow on the trunk and Vignette in an arm, merged → Ctrl+Shift+click
///   Vignette → the preview shows the vignette alone with the badge "Viewer: Vignette" → press Esc →
///   the full picture
#[test]
fn t3207_the_viewer_shows_a_node_of_an_arm_by_its_ancestors() {
    use kt_model::fx_graph::{FxIn, SlotInputs};
    crate::plugins::install();
    let mut h = fx_harness(vec![FxInstance::blur(3)]);
    let fx = vec![FxInstance::builtin("glow"), FxInstance::builtin("vignette"), FxInstance::Merge { mode: MergeMode::default(), mix: 1.0 }];
    let w = vec![
        SlotInputs::default(),
        SlotInputs { main: FxIn::Source, ..Default::default() },
        SlotInputs { main: FxIn::Slot(0), second: Some(FxIn::Prev), matte: None, ..Default::default() },
    ];
    assert!(h.state_mut().apply_batch(vec![Command::SetFx { id: ClipId(1), fx }, Command::SetFxIn { id: ClipId(1), fx_in: w }]));
    h.step();
    h.step();
    let before = h.state().model.project().clone();
    let label = node_label(&h, "Vignette");
    h.hover_at(label.center());
    h.step();
    let mods = egui::Modifiers { ctrl: true, shift: true, command: true, ..Default::default() };
    for pressed in [true, false] {
        h.event(egui::Event::PointerButton { pos: label.center(), button: egui::PointerButton::Primary, pressed, modifiers: mods });
    }
    h.step();
    h.step();
    assert_eq!(h.state().viewer.as_ref().map(|v| v.name.clone()), Some("Vignette".to_string()));
    let played = |h: &Harness<'_, KtApp>| {
        let p = h.state().player.project();
        let c = p.clips.iter().find(|c| c.id == ClipId(1)).unwrap().clone();
        (c.fx.iter().map(|f| f.tag().to_string()).collect::<Vec<_>>(), c.fx_in.clone())
    };
    assert_eq!(played(&h), (vec!["vignette".to_string()], vec![]), "the player did not get the arm alone");
    assert_eq!(h.state().model.project(), &before, "the Viewer changed the model");
    h.key_press(egui::Key::Escape);
    h.step();
    h.step();
    assert_eq!(played(&h).0.len(), 3, "Esc did not give the graph back");
}

/// One video event of a checker generator, a green screen's colour against a grey "subject", with `fx`
/// and its effects window: a picture a key can be analyzed on with no file.
pub(crate) fn green_harness(fx: Vec<FxInstance>) -> Harness<'static, KtApp> {
    let mut h = fx_harness(fx);
    let app = h.state_mut();
    let mut p = app.model.project().clone();
    let rows = [("a_r", 31.0), ("a_g", 178.0), ("a_b", 64.0), ("b_r", 180.0), ("b_g", 150.0), ("b_b", 140.0)];
    let kind = kt_model::GeneratorKind::plugin_with("checker", &rows).unwrap();
    p.media[0] = MediaRef::new(MediaId(1), kt_model::gen_kind_path(&kind));
    p.clips[0].r#gen = Some(kind);
    p.validate().unwrap();
    app.model = TimelineModel::new(p);
    app.model_rev += 1;
    app.push_project_to_player();
    app.sync_media_sources();
    for ed in &mut app.fx_editors {
        ed.selected.insert(ClipId(1), crate::widgets::ChainSel::Fx(0));
    }
    h.step();
    h.step();
    h
}

/// The analysis that was asked runs to its end.
pub(crate) fn analysis_ends(h: &mut Harness<'_, KtApp>) {
    let wait = kt_time::test_deadline();
    while h.state().analysis.open {
        assert!(std::time::Instant::now() < wait, "the analysis never ended");
        h.step();
    }
    h.step();
}

/// t3563 (chroma-key-upgrade D6, D7): "Analyze" sets the key in one undo step and says what it found; the
/// Viewer's badge over the preview offers the picture, the matte, its status and, for a key, the screen;
/// the view is the Viewer's alone and ends with it.
/// - **PATH** effects window → the greenscreen's form → "Analyze" → the status line "Screen: green (31, 178,
///   64)…" → Ctrl+Shift+click the key's node → the badge with four chips → "Status" → "Screen" → Esc → the
///   composite
#[test]
fn t3563_a_key_is_analyzed_and_its_matte_looked_at() {
    if crate::layout_tests::no_device() {
        return;
    }
    let mut h = green_harness(vec![FxInstance::builtin("greenscreen")]);
    let undo = h.state().model.project().clone();
    let r = crate::widgets::field_probe::rect_of("fx.key.analyze").expect("no Analyze beside the key colour");
    click_at(&mut h, r.center());
    analysis_ends(&mut h);
    let get = |h: &Harness<'_, KtApp>, n: &str| kt_model::HasParams::get_param(&h.state().model.clip(ClipId(1)).unwrap().fx[0], n).unwrap();
    let key = ["key_r", "key_g", "key_b"].map(|n| get(&h, n));
    for (got, want) in key.iter().zip([31.0, 178.0, 64.0]) {
        assert!((got - want).abs() <= 2.0, "the key colour: {key:?}");
    }
    assert_eq!(get(&h, "spill"), 1.0);
    let said = h.state().status.as_ref().map(|s| s.0.clone()).unwrap_or_default();
    assert!(said.contains("178"), "the status does not name the screen: {said:?}");
    assert!(h.state_mut().model.undo().is_ok());
    assert_eq!(h.state().model.project(), &undo, "Analyze was not one undo step");
    h.state_mut().model.redo().unwrap();
    h.step();

    let before = h.state().model.project().clone();
    let name = crate::fx_editor::fx_display_name(&FxInstance::builtin("greenscreen")).to_string();
    let label = node_label(&h, &name);
    h.hover_at(label.center());
    h.step();
    let mods = egui::Modifiers { ctrl: true, shift: true, command: true, ..Default::default() };
    for pressed in [true, false] {
        h.event(egui::Event::PointerButton { pos: label.center(), button: egui::PointerButton::Primary, pressed, modifiers: mods });
    }
    h.step();
    h.step();
    let played = |h: &Harness<'_, KtApp>| -> Vec<(String, Option<f64>)> {
        let p = h.state().player.project();
        p.clips[0].fx.iter().map(|f| (f.tag().to_string(), kt_model::HasParams::get_param(f, "mode"))).collect()
    };
    assert_eq!(played(&h).len(), 1, "the Viewer begins with the picture");
    for (mode, n) in [("matte", 0.0), ("status", 1.0), ("screen", 2.0)] {
        let chip = crate::widgets::field_probe::rect_of(&format!("preview.viewer.view.{mode}")).expect("a chip of the badge");
        click_at(&mut h, chip.center());
        let fx = played(&h);
        assert_eq!(fx.last(), Some(&("matte_view".to_string(), Some(n))), "{mode}: {fx:?}");
    }
    assert_eq!(h.state().model.project(), &before, "the view reached the model");
    h.key_press(egui::Key::Escape);
    h.step();
    h.step();
    assert!(h.state().viewer.is_none());
    assert_eq!(played(&h).len(), 1, "Esc did not give the composite back");
}

/// t3299 (fx-graph-dag D2, D3): the coverage strip and the picker's cells know the graph — an event
/// with Slowed in an arm has a second row over its own line whose ticks are what that read has warm,
/// and a candidate cell stands after the selected node of an arm, a branch's on the arm alone.
/// - **PATH** put Slowed in an arm of an event → a second thin row stands over the event's coverage
///   line on the timeline → open Diagnostics → the performance section says "Reads ×1: #1
///   Slowed+Reverb"
#[test]
fn t3299_a_read_has_its_row_and_a_cell_its_place() {
    use kt_model::fx_graph::{FxIn, Node, SlotInputs};
    crate::plugins::install();
    let mut h = fx_harness(vec![FxInstance::blur(3)]);
    let fx = vec![FxInstance::slowed_reverb(0.5, 0.35, 100.0), FxInstance::blur(3), FxInstance::Merge { mode: MergeMode::default(), mix: 1.0 }];
    let w = vec![
        SlotInputs::default(),
        SlotInputs { main: FxIn::Source, ..Default::default() },
        SlotInputs { main: FxIn::Prev, second: Some(FxIn::Slot(0)), matte: None, ..Default::default() },
    ];
    assert!(h.state_mut().apply_batch(vec![Command::SetFx { id: ClipId(1), fx }, Command::SetFxIn { id: ClipId(1), fx_in: w }]));
    let wait = kt_time::test_deadline();
    while h.state().player.video_read_rows().is_empty() {
        assert!(std::time::Instant::now() < wait, "the engine never listed the read");
        h.step();
    }
    let row = h.state().player.video_read_rows().remove(0);
    assert_eq!((row.clip, row.opens.tag()), (ClipId(1), "slowed_reverb"));
    // half the speed walks half the material over the same window
    assert_eq!((row.end - row.start).0, 180_000);
    assert_eq!(row.material.1 - row.material.0, 90_000);
    while crate::widgets::field_probe::rect_of("clip.1.read.0").is_none() {
        assert!(std::time::Instant::now() < wait, "no row of the read over the event's line");
        h.step();
    }

    // the cells: after the selected node of the arm; a branch — the arm alone
    let p = h.state().model.project().clone();
    let cand = [FxInstance::builtin("glow")];
    let chain = |place| {
        let q = crate::fx_thumbs::with_candidate(&p, place, &cand, None).expect("a scene");
        let c = q.clips.iter().find(|c| c.id == ClipId(1)).unwrap().clone();
        q.validate().expect("the cell's project is valid");
        (c.fx.iter().map(|f| f.tag().to_string()).collect::<Vec<_>>(), c.fx_in)
    };
    use crate::fx_thumbs::Place;
    // the strip: Geometry 0, Slowed 1, Blur 2, Merge 3
    let (tags, w) = chain(Place::After(ClipId(1), 1));
    assert_eq!(tags, ["slowed_reverb", "blur", "glow", "merge"]);
    assert_eq!((w[2].main, w[3].main, w[3].second), (FxIn::Slot(0), FxIn::Slot(1), Some(FxIn::Prev)), "the candidate is not on the arm into the Merge");
    assert_eq!(chain(Place::Arm(ClipId(1), Node::Slot(2, 0))), (vec!["blur".into(), "glow".into()], vec![]));
    assert_eq!(chain(Place::Clip(ClipId(1))).0, ["slowed_reverb", "blur", "merge", "glow"], "the tail is not the tail");
}

/// t3240 (fx-graph-dag D6, D8): branches where a chain is not one event's line — the sound lane of a
/// pair's one editor (the video event's wiring untouched), a device's halves leaving a pair whose
/// sound branches, a track's chain with the window's Cancel, and a copied graph pasted after itself.
/// - **PATH** double click a linked event carrying Blur, VHS Tape and a Gain on its sound → drag a
///   wire from Gain's output to empty space → pick Compressor → Merge it → only the sound lane has a
///   second row → click the cross of VHS Tape → both halves go, the sound's branch stays → Copy the
///   chain, Paste → the branches come twice → open the video track's window, branch from In → Cancel
///   → the track is as it was
#[test]
fn t3240_branches_on_a_pair_a_device_a_track_and_a_paste() {
    crate::plugins::install();
    let mut h = harness();
    let app = h.state_mut();
    let mut p = app.model.project().clone();
    p.media.push(MediaRef::new(MediaId(1), "synth:ramp"));
    p.clips.push(clip(1, ClipKind::Video, vec![FxInstance::blur(3)]));
    p.clips.push(clip(2, ClipKind::Audio, vec![FxInstance::plugin("gain").unwrap()]));
    p.validate().unwrap();
    app.model = TimelineModel::new(p);
    assert!(app.apply(Command::SetFx { id: ClipId(1), fx: vec![FxInstance::blur(3), FxInstance::builtin("vhs_tape")] }));
    app.open_fx_editor(ClipId(1));
    h.step();
    h.step();
    let of = |h: &Harness<'_, KtApp>, id: u64| h.state().model.clip(ClipId(id)).unwrap().clone();
    assert_eq!(tags(&of(&h, 2).fx), ["gain", "vhs_tape_sound"], "scene");
    let gain = node_of(&h, crate::fx_editor::fx_display_name(&FxInstance::plugin("gain").unwrap()));
    branch(&mut h, &format!("fx.out.{gain}"), "compressor", "fxreg.tpl.compressor");
    let comp = node_of(&h, crate::fx_editor::fx_display_name(&FxInstance::plugin("compressor").unwrap()));
    branch(&mut h, &format!("fx.out.{comp}"), "merge", "fxreg.merge");
    let a = of(&h, 2);
    assert_eq!(tags(&a.fx), ["gain", "compressor", "vhs_tape_sound", "merge"], "{:?}", a.fx_in);
    assert!(!a.fx_in.is_empty() && of(&h, 1).fx_in.is_empty(), "the wiring is not the sound lane's alone");
    assert_eq!(kt_model::fx_graph::reaches_output(&a.fx_in, 4), [true; 4]);
    // the device leaves both lanes by one cross: the sound's branch stays and the project is valid
    let tape = node_label(&h, "VHS Tape");
    let x = h
        .query_all_by_label(crate::icons::CLEAR)
        .map(|n| n.rect())
        .filter(|r| (r.center().y - tape.center().y).abs() < 8.0 && r.left() > tape.right() - 1.0)
        .min_by(|a, b| a.left().total_cmp(&b.left()))
        .expect("VHS Tape's cross");
    h.hover_at(x.center());
    h.step();
    click_at(&mut h, x.center());
    h.step();
    let a = of(&h, 2);
    assert_eq!((tags(&of(&h, 1).fx), tags(&a.fx)), (vec!["blur"], vec!["gain", "compressor", "merge"]));
    assert_eq!(kt_model::fx_graph::reaches_output(&a.fx_in, 3), [true; 3], "{:?}", a.fx_in);
    assert!(said(&h).is_empty(), "an edit was refused: {}", said(&h));
    h.state().model.project().validate().unwrap();

    // a copied graph pasted after itself keeps its branches
    let mut h = fx_harness(vec![FxInstance::blur(3)]);
    let lead = node_of(&h, crate::fx_editor::fx_display_name(&FxInstance::geometry()));
    branch(&mut h, &format!("fx.out.{lead}"), "vignette", "fxreg.tpl.vignette");
    let v = node_of(&h, "Vignette");
    branch(&mut h, &format!("fx.out.{v}"), "merge", "fxreg.merge");
    assert_eq!(wired(&h), ["vignette<source", "blur<source", "merge<blur,fg:vignette"]);
    let c = event(&h);
    let block = kt_model::ops::FxChainBlock {
        slots: c.fx.iter().map(|f| kt_model::ops::FxSlotBlock { fx: f.clone(), bypass: false, curves: vec![], masks: vec![] }).collect(),
        src_in: kt_time::Tick(0),
        fx_off: false,
        fx_in: c.fx_in.clone(),
    };
    h.state_mut().fx_clipboard = Some(block);
    // nothing selected in the lane's middle: the paste goes after the Output
    let m = node_label(&h, "Merge").center();
    h.hover_at(m);
    h.step();
    click_at(&mut h, m);
    h.step();
    let paste = h.get_by_label(tr(k::fx::PASTE_CHAIN)).rect().center();
    h.hover_at(paste);
    h.step();
    click_at(&mut h, paste);
    h.step();
    assert_eq!(
        wired(&h)[3..],
        ["vignette<merge", "blur<merge", "merge<blur,fg:vignette"],
        "the pasted graph is not its branches over the Output"
    );

    // a video track's chain: In has no Geometry after it, a branch starts right there
    let mut h = harness();
    let v1 = h.state().model.project().track_at(LaneKind::Video, 0).unwrap().id;
    assert!(h.state_mut().apply(Command::SetTrackFx { id: v1, fx: vec![FxInstance::blur(3)], bypass: vec![] }));
    let before = h.state().model.project().track(v1).cloned();
    h.state_mut().open_track_window(v1);
    h.step();
    h.step();
    branch(&mut h, "fx.src.0", "vignette", "fxreg.tpl.vignette");
    let t = h.state().model.project().track(v1).unwrap().clone();
    assert_eq!((tags(&t.fx), t.fx_in.len()), (vec!["vignette", "blur"], 2), "the track has no branch");
    click_at(&mut h, crate::widgets::field_probe::rect_of("track.cancel").unwrap().center());
    h.step();
    assert_eq!(h.state().model.project().track(v1).cloned(), before, "Cancel left the track's branch");
}

/// t3245 (found-defects 906): in the effects window a node dragged to another place takes its addresses
/// along — another event's link follows the effect it was led by, the curve view stays with its slot —
/// a branch started in front of it moves them on, a cross frees the follower, and Cancel gives all of it
/// back; undo does too.
/// - **PATH** an event with Blur, Glow, Vignette and another event whose blur is led by the Glow's
///   strength → in the first event's effects window drag Glow onto Blur → the other event still follows
///   the Glow → start a branch from Geometry → still the Glow → Cancel → the chain and the link as they were
#[test]
fn t3245_addresses_follow_a_node_and_cancel_gives_them_back() {
    crate::plugins::install();
    let mut h = fx_harness(vec![FxInstance::blur(3), FxInstance::builtin("glow"), FxInstance::builtin("vignette")]);
    let mut p = h.state().model.project().clone();
    let mut b = clip(2, ClipKind::Video, vec![FxInstance::blur(4)]);
    (b.link_group, b.lane) = (None, 1);
    let led = |path: &str| vec![vec![ParamCurve { param: "radius".into(), keys: vec![], source: CurveSource::Link { path: path.into(), expr: None, stops: vec![] } }]];
    b.fx_auto = led("1/fx1/strength");
    p.clips.push(b);
    p.ensure_tracks(LaneKind::Video, 2);
    p.validate().unwrap();
    h.state_mut().model = TimelineModel::new(p);
    h.state_mut().fx_editors.clear();
    h.state_mut().open_fx_editor(ClipId(1));
    h.step();
    h.step();
    let path = |h: &Harness<'_, KtApp>| {
        let c = h.state().model.clip(ClipId(2)).unwrap();
        c.fx_auto.first().and_then(|l| l.first()).and_then(|c| c.source.link_path()).map(str::to_string)
    };
    let names = |h: &Harness<'_, KtApp>| event(h).fx.iter().map(|f| f.tag().to_string()).collect::<Vec<_>>();
    let start = (event(&h), path(&h));
    let (from, to) = (node_label(&h, "Glow").center(), node_label(&h, "Blur").center());
    drag(&mut h, from, to);
    assert_eq!(names(&h), ["glow", "blur", "vignette"], "scene");
    assert_eq!(path(&h).as_deref(), Some("1/fx0/strength"), "the follower lost its Glow");
    // a branch in front: the arm's slot stands before them
    let lead = node_of(&h, crate::fx_editor::fx_display_name(&FxInstance::geometry()));
    branch(&mut h, &format!("fx.out.{lead}"), "posterize", "fxreg.tpl.posterize");
    let moved = names(&h).iter().position(|n| n == "glow").unwrap();
    assert_eq!(path(&h), Some(format!("1/fx{moved}/strength")), "{:?}", names(&h));
    h.state_mut().undo();
    h.step();
    h.step();
    assert_eq!(path(&h).as_deref(), Some("1/fx0/strength"), "undo left the address");
    // Cancel: the window's whole session back
    let cancel = at("fx.cancel");
    h.hover_at(cancel);
    h.step();
    click_at(&mut h, cancel);
    h.step();
    assert_eq!((event(&h), path(&h)), start, "Cancel left the slots or their addresses");
    // a cross: the leader is gone, its follower is free
    h.state_mut().open_fx_editor(ClipId(1));
    h.step();
    h.step();
    let glow = node_of(&h, "Glow");
    let node = crate::widgets::field_probe::rect_of(&format!("fx.node.{glow}")).unwrap();
    let x = h.query_all_by_label(crate::icons::CLEAR).map(|n| n.rect()).find(|r| node.contains(r.center())).expect("Glow's cross");
    h.hover_at(x.center());
    h.step();
    click_at(&mut h, x.center());
    h.step();
    assert_eq!(names(&h), ["blur", "vignette"], "scene");
    assert_eq!(path(&h), None, "the follower follows the Vignette that took the Glow's number");
}


// ---- second-source-input 3.1: the source dot, the pick, the box ------------------------------------------

/// Test t4398 (second-source-input D4): Datamosh's node has a "Vectors" dot under its input; dragged onto an event
/// on another track it sets the slot's source to that event in one undo step; the selected node's box names it,
/// its "Raw" switch reads it without its effects, "This place" turns it into the row it stands on, and Ctrl+Z
/// gives back the switch.
/// - **PATH** double click an event with Datamosh → the graph shows the node with a small dot under its input,
///   "Vectors: drag onto…" on hover → drag from the dot onto the event on video track 2 → the event is outlined
///   and the status line names it → release → the dot fills and the node reads the event's name → click the node
///   → a box "Source: … #2" with "Raw", "This place" and a cross → click "Raw" → it is lit → Ctrl+Z → it is off
///   again → click "This place" → the box names video track 2 → double click the box's name → the event on
///   video track 2 is selected; dragging the dot onto the composition placed on that track is refused: outlined red,
///   the status line says its picture cannot be a source yet
#[test]
fn t4398_vectors_are_picked_on_the_timeline_and_switched_in_the_box() {
    use kt_model::sources::{Place, SourceAs, SourceOf, SourceRef};
    crate::plugins::install();
    // a double click is two presses closer than egui's 0.3 s: the harness steps 20 ms
    let mut h = crate::layout_tests::harness_lang_dt(crate::i18n::Lang::En, Some(0.02));
    {
        let app = h.state_mut();
        let mut p = app.model.project().clone();
        p.media.push(MediaRef::new(MediaId(1), "synth:ramp"));
        let mut a = clip(1, ClipKind::Video, vec![FxInstance::plugin("datamosh").unwrap()]);
        a.link_group = None;
        a.fx_bypass = vec![false];
        let mut b = clip(2, ClipKind::Video, vec![]);
        b.link_group = None;
        b.lane = 1;
        p.clips.push(a);
        p.clips.push(b);
        // a composition placed on video track 2, after event 2: its picture is no source yet
        let mut seq = Sequence::new(MediaId(100), "Drums");
        seq.clips.push(ClipEvent { id: ClipId(30), lane: 0, ..clip(30, ClipKind::Video, vec![]) });
        p.sequences.push(seq);
        let mut inst = clip(3, ClipKind::Video, vec![]);
        inst.link_group = None;
        inst.lane = 1;
        inst.media = MediaId(100);
        inst.start = kt_time::Tick(180_000);
        p.clips.push(inst);
        p.ensure_tracks(LaneKind::Video, 2);
        p.validate().unwrap();
        app.model = TimelineModel::new(p);
        app.open_fx_editor(ClipId(1));
    }
    for _ in 0..3 {
        h.step();
    }
    let i = (0..8).find(|i| crate::widgets::field_probe::rect_of(&format!("fx.srcdot.{i}")).is_some()).expect("Datamosh's node has no source dot");
    let source = |h: &Harness<'_, KtApp>| event(h).fx_in.first().and_then(|x| x.source);
    assert_eq!(source(&h), None);
    let target = {
        let g = h.state().tl_geom.clone().expect("the timeline");
        let x = g.tick_to_x(90_000).max(g.rect.left() + 20.0);
        egui::pos2(x, g.lane_top(ClipKind::Video, 1) + g.lane_h_of(ClipKind::Video, 1) * 0.5)
    };
    // the composition's instance: refused with why, nothing set
    let on_instance = {
        let g = h.state().tl_geom.clone().expect("the timeline");
        egui::pos2(g.tick_to_x(270_000), g.lane_top(ClipKind::Video, 1) + g.lane_h_of(ClipKind::Video, 1) * 0.5)
    };
    drag(&mut h, at(&format!("fx.srcdot.{i}")), on_instance);
    assert_eq!(source(&h), None, "a composition's picture became the vectors' source");
    let said = h.state().status.as_ref().map(|(t, _)| t.clone()).unwrap_or_default();
    assert_eq!(said, crate::tf!(k::fxsrc::NO_INSTANCE_PICTURE, "Drums"), "the refusal does not say why");
    let depth = h.state().model.undo_depth();
    drag(&mut h, at(&format!("fx.srcdot.{i}")), target);
    assert_eq!(source(&h), Some(SourceRef::new(SourceOf::Event(ClipId(2)))), "the pick did not set the vectors' source");
    assert_eq!(h.state().model.undo_depth(), depth + 1, "the pick is one undo step");
    // the box under the selected node
    click_at(&mut h, at(&format!("fx.node.{i}")));
    for _ in 0..2 {
        h.step();
    }
    click_at(&mut h, at(&format!("fx.srcbox.{i}.raw")));
    for _ in 0..3 {
        h.step();
    }
    assert_eq!(source(&h).map(|s| s.as_), Some(SourceAs::Raw), "Raw did not reach the slot");
    h.state_mut().undo();
    h.step();
    h.step();
    assert_eq!(source(&h).map(|s| s.as_), Some(SourceAs::Made), "Ctrl+Z did not give back the switch");
    click_at(&mut h, at(&format!("fx.srcbox.{i}.place")));
    for _ in 0..3 {
        h.step();
    }
    assert_eq!(source(&h).map(|s| s.of), Some(SourceOf::Place(Place::Below(1))), "This place did not turn the event into its row");
    // a double click on the box's name selects what stands there: the place's track's events
    h.state_mut().selected.clear();
    let name = at(&format!("fx.srcbox.{i}.name"));
    // the clicks before stand inside egui's double-click window: past it, two clicks are a double, not a triple
    h.hover_at(name);
    for _ in 0..40 {
        h.step();
    }
    for _ in 0..2 {
        h.event(egui::Event::PointerButton { pos: name, button: egui::PointerButton::Primary, pressed: true, modifiers: egui::Modifiers::NONE });
        h.step();
        h.event(egui::Event::PointerButton { pos: name, button: egui::PointerButton::Primary, pressed: false, modifiers: egui::Modifiers::NONE });
        h.step();
    }
    h.step();
    // the place is the row: both its events, the composition's instance among them
    assert_eq!(h.state().selected.iter().copied().collect::<Vec<_>>(), vec![ClipId(2), ClipId(3)], "the double click did not select the source");
}

/// Test t4399 (second-source-input D11 (a), a video track's device sound): the sound half of a video track's VHS
/// Tape carries a dot named by the sound track; dragged onto the header of another audio track, the device sounds
/// there (`Track.sound`, the owner's line 29 field) in one undo step; dropped on a video track's header it changes
/// nothing.
/// - **PATH** open video track 1's window → add VHS Tape → its sound half's node has a dot "Sounds on" with "A1"
///   beside it → drag the dot onto audio track 2's header → the header is outlined, the status line names it →
///   release → the dot reads "A2", the Device sound row too → drag it onto video track 1's header → nothing changes
#[test]
fn t4399_a_track_device_sounds_where_its_dot_is_dropped() {
    crate::plugins::install();
    let mut h = harness();
    crate::layout_tests::edit_project(h.state_mut(), |p| p.ensure_tracks(LaneKind::Audio, 2));
    h.step();
    let app = h.state_mut();
    let v1 = app.model.project().track_at(LaneKind::Video, 0).unwrap().id;
    let a1 = app.model.project().track_at(LaneKind::Audio, 0).unwrap().id;
    let a2 = app.model.project().track_at(LaneKind::Audio, 1).unwrap().id;
    app.open_track_window(v1);
    h.step();
    {
        let app = h.state_mut();
        let g = app.track_win.as_ref().unwrap().gesture;
        app.apply_coalesced(Command::SetTrackFx { id: v1, fx: vec![FxInstance::builtin("vhs_tape")], bypass: vec![] }, g);
    }
    for _ in 0..3 {
        h.step();
    }
    assert_eq!(h.state().model.project().track(v1).unwrap().sound, Some(a1));
    // the track window opens over the headers in the harness's screen: moved aside by its title, as a person would, so
    // the header the dot is dropped on is seen (a target a window covers is none — canvas-view-and-pick D5)
    let g = h.state().tl_geom.clone().expect("the timeline");
    let row = g.rows.iter().position(|r| *r == (LaneKind::Audio, 1)).expect("the row");
    crate::layout_tests::uncover(&mut h, egui::pos2(g.rect.left() - 12.0, g.row_top(row) + g.row_h(row) * 0.5));
    let dot = (0..8).find_map(|i| crate::widgets::field_probe::rect_of(&format!("fx.homedot.{i}"))).expect("the sound half has no dot");
    let header = |h: &Harness<'_, KtApp>, kind: LaneKind, lane: u32| {
        let g = h.state().tl_geom.clone().expect("the timeline");
        let row = g.rows.iter().position(|r| *r == (kind, lane)).expect("the row");
        egui::pos2(g.rect.left() - 12.0, g.row_top(row) + g.row_h(row) * 0.5)
    };
    let depth = h.state().model.undo_depth();
    let to = header(&h, LaneKind::Audio, 1);
    drag(&mut h, dot.center(), to);
    h.step();
    assert_eq!(h.state().model.project().track(v1).unwrap().sound, Some(a2), "the device does not sound on the dropped track");
    assert_eq!(h.state().model.undo_depth(), depth + 1, "the pick is one undo step");
    let dot = (0..8).find_map(|i| crate::widgets::field_probe::rect_of(&format!("fx.homedot.{i}"))).unwrap();
    let to = header(&h, LaneKind::Video, 0);
    drag(&mut h, dot.center(), to);
    h.step();
    assert_eq!(h.state().model.project().track(v1).unwrap().sound, Some(a2), "a video track's header became the sound track");
}

/// The scene of the source picks (canvas-view-and-pick D5): Datamosh on video event 1, a video event 2 on video track
/// 2, an audio event 3; event 1's effects window open.
fn pick_scene() -> (Harness<'static, KtApp>, usize) {
    crate::plugins::install();
    let mut h = crate::layout_tests::harness_lang_dt(crate::i18n::Lang::En, Some(0.02));
    {
        let app = h.state_mut();
        let mut p = app.model.project().clone();
        p.media.push(MediaRef::new(MediaId(1), "synth:ramp"));
        let mut a = clip(1, ClipKind::Video, vec![FxInstance::plugin("datamosh").unwrap()]);
        a.link_group = None;
        a.fx_bypass = vec![false];
        let mut b = clip(2, ClipKind::Video, vec![]);
        b.link_group = None;
        b.lane = 1;
        let mut c = clip(3, ClipKind::Audio, vec![]);
        c.link_group = None;
        p.clips.push(a);
        p.clips.push(b);
        p.clips.push(c);
        p.ensure_tracks(LaneKind::Video, 2);
        p.validate().unwrap();
        app.model = TimelineModel::new(p);
        app.open_fx_editor(ClipId(1));
    }
    for _ in 0..3 {
        h.step();
    }
    let i = (0..8).find(|i| crate::widgets::field_probe::rect_of(&format!("fx.srcdot.{i}")).is_some()).expect("Datamosh's node has no source dot");
    (h, i)
}

/// The middle of event `id`'s body on the timeline.
fn on_event(h: &Harness<'_, KtApp>, id: u64) -> egui::Pos2 {
    let g = h.state().tl_geom.clone().expect("the timeline");
    let c = h.state().model.clip(ClipId(id)).unwrap().clone();
    let x = g.tick_to_x((c.start + kt_time::Tick(c.duration.0 / 2)).0).max(g.rect.left() + 20.0);
    egui::pos2(x, g.lane_top(c.kind, c.lane) + g.lane_h_of(c.kind, c.lane) * 0.5)
}

/// t4415 (canvas-view-and-pick D5; the owner's з5: "just clicking the little circle is enough.. and there is no way at all to
/// cancel the pick", "the little circle … I drag it … and nothing happens"): Datamosh's vectors dot stands inside its graph
/// (it hung past the canvas, over the form, which took the press); a click on it arms the pick with the crosshair
/// and waits for a click: on the audio event it is refused before anything is set, the pick stays; on the video event
/// it sets the source as one undo step. Armed again, a click on empty space, a right click and Esc each put it down,
/// and Esc leaves the effects window open.
/// - **PATH** double click an event with Datamosh → its node shows the vectors dot under it, inside the graph → click
///   the dot → the pointer is a crosshair, the status line says what to click and how to cancel → hover the audio
///   event → it is tinted red, the status line says it has no picture → click it → nothing is set, still armed →
///   click the event on video track 2 → the dot fills, one undo step → click the dot, click the empty ruler → the
///   crosshair goes, nothing changed → click the dot, right click → it goes → click the dot, Esc → it goes, the
///   effects window stays open
#[test]
fn t4415_a_source_is_picked_by_a_click_and_the_pick_cancels() {
    use kt_model::sources::{SourceOf, SourceRef};
    let (mut h, i) = pick_scene();
    let dot = at(&format!("fx.srcdot.{i}"));
    let graph = crate::widgets::field_probe::rect_of("fx.graph").expect("the graph");
    assert!(graph.contains(dot), "the vectors dot stands outside its graph ({dot:?} in {graph:?}): the form below takes its press");
    let source = |h: &Harness<'_, KtApp>| event(h).fx_in.first().and_then(|x| x.source);
    let armed = |h: &Harness<'_, KtApp>| h.state().source_pick.is_some();
    // a click arms and waits
    click_at(&mut h, dot);
    h.step();
    assert!(armed(&h), "a click on the dot did not arm the pick");
    h.hover_at(on_event(&h, 3));
    h.step();
    assert_eq!(h.output().platform_output.cursor_icon, egui::CursorIcon::Crosshair, "an armed pick has no cursor of its own");
    assert!(h.state().pick_refusal.is_some(), "the audio event under a picture pick is not refused before the click");
    let t = on_event(&h, 3);
    click_at(&mut h, t);
    h.step();
    assert_eq!(source(&h), None, "a refused target was set");
    assert!(armed(&h), "a click on a refused target put the pick down: the person picks another");
    let depth = h.state().model.undo_depth();
    let t = on_event(&h, 2);
    click_at(&mut h, t);
    for _ in 0..2 {
        h.step();
    }
    assert_eq!(source(&h), Some(SourceRef::new(SourceOf::Event(ClipId(2)))), "the click on the video event did not set the vectors");
    assert_eq!(h.state().model.undo_depth(), depth + 1, "the pick is one undo step");
    assert!(!armed(&h), "the pick stayed armed after it took its target");
    // the three ways to put it down
    let empty = {
        let g = h.state().tl_geom.clone().unwrap();
        egui::pos2(g.rect.right() - 30.0, g.rect.bottom() - 6.0)
    };
    click_at(&mut h, dot);
    h.step();
    assert!(armed(&h), "scene guard: armed again");
    click_at(&mut h, empty);
    h.step();
    assert!(!armed(&h), "a click on empty space did not cancel the pick");
    click_at(&mut h, dot);
    h.step();
    h.event(egui::Event::PointerButton { pos: empty, button: egui::PointerButton::Secondary, pressed: true, modifiers: egui::Modifiers::NONE });
    h.step();
    h.event(egui::Event::PointerButton { pos: empty, button: egui::PointerButton::Secondary, pressed: false, modifiers: egui::Modifiers::NONE });
    h.step();
    assert!(!armed(&h), "a right click did not cancel the pick");
    click_at(&mut h, dot);
    h.step();
    h.key_press(egui::Key::Escape);
    h.step();
    assert!(!armed(&h), "Esc did not cancel the pick");
    assert!(h.state().fx_editors.iter().any(|e| e.open), "Esc closed the effects window together with the pick");
    assert_eq!(source(&h), Some(SourceRef::new(SourceOf::Event(ClipId(2)))), "a cancelled pick changed the source");
}

/// A Ctrl+wheel turn of `notches` with the pointer at `at`, then the ease drawn to its end.
fn ctrl_wheel(h: &mut Harness<'static, KtApp>, at: egui::Pos2, notches: f32) {
    h.hover_at(at);
    h.step();
    h.event(egui::Event::MouseWheel {
        unit: egui::MouseWheelUnit::Line,
        delta: egui::vec2(0.0, notches),
        modifiers: egui::Modifiers::CTRL,
        phase: egui::TouchPhase::Move,
    });
    settle_graph(h);
}

/// A drag with the middle button, as explicit events in three steps.
pub(crate) fn middle_drag_by(h: &mut Harness<'static, KtApp>, from: egui::Pos2, by: egui::Vec2) {
    middle_drag(h, from, by);
}

fn middle_drag(h: &mut Harness<'static, KtApp>, from: egui::Pos2, by: egui::Vec2) {
    h.hover_at(from);
    h.step();
    h.event(egui::Event::PointerButton { pos: from, button: egui::PointerButton::Middle, pressed: true, modifiers: egui::Modifiers::NONE });
    h.step();
    for n in 1..=8 {
        h.hover_at(from + by * (n as f32 / 8.0));
        h.step();
    }
    h.event(egui::Event::PointerButton { pos: from + by, button: egui::PointerButton::Middle, pressed: false, modifiers: egui::Modifiers::NONE });
    settle_graph(h);
}

pub(crate) fn graph_node(i: usize) -> egui::Rect {
    crate::widgets::field_probe::rect_of(&format!("fx.node.{i}")).unwrap_or_else(|| panic!("no node {i}"))
}

/// A point of the graph's canvas no node stands on.
pub(crate) fn empty_spot(n: usize) -> egui::Pos2 {
    let g = crate::widgets::field_probe::rect_of("fx.graph").expect("the graph");
    let taken = |p: egui::Pos2| {
        (0..n).any(|i| crate::widgets::field_probe::rect_of(&format!("fx.node.{i}")).is_some_and(|r| r.expand(16.0).contains(p)))
    };
    (0..12)
        .flat_map(|j| (0..24).map(move |i| egui::pos2(g.right() - 8.0 - i as f32 * (g.width() - 16.0) / 23.0, g.bottom() - 4.0 - j as f32 * (g.height() - 8.0) / 11.0)))
        .find(|p| !taken(*p))
        .expect("no empty spot on the graph")
}

/// The effects window widened by `dx`: six detailed nodes then frame as one row, not as the banded overview.
pub(crate) fn widen(h: &mut Harness<'static, KtApp>, dx: f32) {
    let win = fx_window(h);
    drag(h, win.right_bottom() - egui::vec2(3.0, 3.0), win.right_bottom() + egui::vec2(dx, -3.0));
    settle_graph(h);
}

/// The six-effect chain of the canvas tests: blur and vignette in turn after the event's Geometry node.
pub(crate) fn six() -> Vec<FxInstance> {
    (0..6).map(|i| if i % 2 == 0 { FxInstance::blur(2) } else { FxInstance::builtin("vignette") }).collect()
}

/// The height of a node's name: its type at the view's scale.
fn name_h(h: &Harness<'_, KtApp>, node: egui::Rect) -> f32 {
    let name = crate::fx_editor::fx_display_name(&FxInstance::blur(2));
    h.query_all_by_label(name).map(|n| n.rect()).find(|r| node.contains_rect(*r)).map(|r| r.height()).expect("the node's name")
}

/// t4440 (canvas-view D2): the graph zooms about the pointer over a node and over empty canvas, its type growing with
/// it; a middle drag moves it both ways; Frame all brings every node into view; a resize re-frames only while framed.
/// - **PATH** open an event with six effects → double-click it → the graph shows all six → turn Ctrl+wheel up over the
///   third node → the graph grows smoothly around that node, its sliders larger → turn it down over empty space → it
///   shrinks around the pointer → hold the wheel and drag → the graph slides → press Frame all → the six nodes ease
///   into view
#[test]
fn t4440_the_graph_zooms_over_a_node_pans_and_frames_all() {
    crate::plugins::install();
    let mut h = fx_harness(six());
    settle_graph(&mut h);
    widen(&mut h, 700.0);
    let n = 7;
    // over the third effect, a third of the way into its node
    let before = graph_node(3);
    let at = before.min + before.size() * egui::vec2(0.3, 0.3);
    let type_before = name_h(&h, before);
    let z0 = crate::node_editor::seen::LAST.with(|c| c.get().0);
    ctrl_wheel(&mut h, at, 2.0);
    let z1 = crate::node_editor::seen::LAST.with(|c| c.get().0);
    assert!(z1 > z0 * 1.3, "two notches did not zoom in: {z0} → {z1}");
    let after = graph_node(3);
    let held = after.min + after.size() * egui::vec2(0.3, 0.3);
    assert!(held.distance(at) < 1.0, "the node's point left the pointer: {at:?} → {held:?}");
    assert!(name_h(&h, after) > type_before, "the node's type did not grow with the zoom");
    // over empty canvas: the scale about the pointer, each node moving away from it by the factor
    let spot = empty_spot(n);
    let r = graph_node(3);
    ctrl_wheel(&mut h, spot, -1.0);
    let z2 = crate::node_editor::seen::LAST.with(|c| c.get().0);
    let k = z2 / z1;
    assert!(k < 0.95, "a notch over empty canvas did not zoom out: {z1} → {z2}");
    let want = spot + (r.min - spot) * k;
    assert!(graph_node(3).min.distance(want) < 1.0, "the zoom over empty canvas was not about the pointer: {:?} vs {want:?}", graph_node(3).min);
    // the middle drag, both ways
    let x0 = graph_node(3).left();
    middle_drag(&mut h, spot, egui::vec2(-60.0, 0.0));
    let x1 = graph_node(3).left();
    assert!((x1 - (x0 - 60.0)).abs() < 1.0, "the middle drag did not move the graph left: {x0} → {x1}");
    middle_drag(&mut h, spot, egui::vec2(40.0, 0.0));
    assert!((graph_node(3).left() - (x1 + 40.0)).abs() < 1.0, "the middle drag did not move the graph right");
    // Frame all
    h.get_by_label(tr(k::fx::graph::FIT)).click();
    settle_graph(&mut h);
    let g = crate::widgets::field_probe::rect_of("fx.graph").expect("the graph");
    for i in 0..n {
        assert!(g.expand(0.5).contains_rect(graph_node(i)), "Frame all left node {i} out: {:?} in {g:?}", graph_node(i));
    }
    // a resize while framed re-frames
    let win = fx_window(&h);
    drag(&mut h, win.right_bottom() - egui::vec2(3.0, 3.0), win.right_bottom() - egui::vec2(160.0, 3.0));
    settle_graph(&mut h);
    let g = crate::widgets::field_probe::rect_of("fx.graph").expect("the graph");
    assert!(fx_window(&h).width() < win.width() - 100.0, "the window did not narrow");
    for i in 0..n {
        assert!(g.expand(0.5).contains_rect(graph_node(i)), "the framed graph did not follow the resize: node {i}");
    }
    // after a zoom, a resize moves no node
    ctrl_wheel(&mut h, graph_node(1).center(), 1.0);
    let stood = graph_node(1);
    let win = fx_window(&h);
    drag(&mut h, win.right_bottom() - egui::vec2(3.0, 3.0), win.right_bottom() + egui::vec2(80.0, -3.0));
    settle_graph(&mut h);
    assert!(fx_window(&h).width() > win.width() + 40.0, "the window did not widen");
    assert!(graph_node(1).min.distance(stood.min) < 0.5, "a resize after a zoom moved a node: {stood:?} → {:?}", graph_node(1));
}

/// t4442 (canvas-view D2.4, risk R1): swept from 2 to 0.3 and back in eased steps, the graph's level of detail changes
/// once each way at each threshold, held at 0.75 ± 0.02 it does not flicker, and two rounds on different steps fill the
/// glyph atlas only by the whole pixel sizes passed.
/// - **PATH** in the effects window turn Ctrl+wheel down slowly → the detailed nodes become text nodes at one point,
///   then chips at another, each change once → turn it back up → they return once each
#[test]
fn t4442_levels_of_detail_without_flicker_and_a_bounded_atlas() {
    use crate::node_editor::Lod;
    crate::plugins::install();
    let mut h = fx_harness(six());
    settle_graph(&mut h);
    widen(&mut h, 700.0);
    let spot = empty_spot(7);
    let seen = || crate::node_editor::seen::LAST.with(|c| c.get());
    let pinch = |h: &mut Harness<'static, KtApp>, f: f32| {
        h.hover_at(spot);
        h.step();
        h.event(egui::Event::Zoom(f));
        settle_graph(h);
        seen()
    };
    // a sweep to `to` by `f`, the levels it passed in order with the scale each began at
    let sweep = |h: &mut Harness<'static, KtApp>, f: f32, to: f32| -> Vec<(f32, Lod)> {
        let mut out = vec![seen()];
        let deadline = kt_time::test_deadline();
        while (f < 1.0 && seen().0 > to) || (f > 1.0 && seen().0 < to) {
            assert!(std::time::Instant::now() < deadline, "the sweep never reached {to}");
            let s = pinch(h, f);
            if s.1 != out.last().unwrap().1 {
                out.push(s);
            }
        }
        out
    };
    let start = h.ctx.fonts(|f| f.font_atlas_fill_ratio());
    while seen().0 < 1.9 {
        pinch(&mut h, 1.2);
    }
    // the first round on steps fine enough to pass every whole pixel size of the type on the way
    let down = sweep(&mut h, 0.97, 0.3);
    assert_eq!(down.iter().map(|s| s.1).collect::<Vec<_>>(), [Lod::Widgets, Lod::Text, Lod::Chip], "the levels going down: {down:?}");
    assert!(down[1].0 < 0.75 - 0.02 && down[1].0 > 0.75 - 0.03 - 0.03, "the text level began off its threshold: {down:?}");
    assert!(down[2].0 < 0.45 - 0.02 && down[2].0 > 0.45 - 0.03 - 0.02, "the chips began off their threshold: {down:?}");
    let up = sweep(&mut h, 1.0 / 0.97, 1.95);
    assert_eq!(up.iter().map(|s| s.1).collect::<Vec<_>>(), [Lod::Chip, Lod::Text, Lod::Widgets], "the levels going up: {up:?}");
    assert!(up[1].0 > 0.45 + 0.02 && up[2].0 > 0.75 + 0.02, "a level came back below its threshold: {up:?}");
    let atlas = h.ctx.fonts(|f| f.font_atlas_fill_ratio());
    // a second round on other steps
    sweep(&mut h, 0.91, 0.3);
    sweep(&mut h, 1.0 / 0.91, 1.95);
    let again = h.ctx.fonts(|f| f.font_atlas_fill_ratio());
    // whole-pixel sizes: about a twentieth of the atlas over both rounds; a fractional size per eased frame filled
    // half of it (measured: 0.07 against 0.48 from 0.02)
    assert!(again - start < 0.15, "the sweeps filled the glyph atlas: {start} → {atlas} → {again}");
    // held about the threshold: no flicker
    while seen().0 > 0.77 {
        pinch(&mut h, 0.97);
    }
    let held = seen().1;
    for n in 0..10 {
        let s = pinch(&mut h, if n % 2 == 0 { 0.98 } else { 1.0 / 0.98 });
        assert!((s.0 - 0.75).abs() <= 0.03, "the hold left 0.75 ± 0.02: {s:?}");
        assert_eq!(s.1, held, "the level flickered at {}", s.0);
    }
}

/// t4443 (canvas-view D2.5): a long chain opens framed in bands with nothing hidden, a wider window re-bands it while
/// framed, and after a zoom (which leaves the bands for the one row about the pointer) a narrower window moves no node.
/// - **PATH** open an event with thirty effects in the effects window → the graph shows them in bands with nothing
///   hidden → widen the window → the bands re-flow → turn Ctrl+wheel once → narrow the window → no node moves
#[test]
fn t4443_a_long_chain_opens_banded_and_a_zoomed_graph_holds_on_a_resize() {
    crate::plugins::install();
    let fx: Vec<FxInstance> = (0..30).map(|i| if i % 2 == 0 { FxInstance::blur(2) } else { FxInstance::builtin("vignette") }).collect();
    let mut h = fx_harness(fx);
    settle_graph(&mut h);
    let n = 31;
    let rows = || {
        let mut tops: Vec<i32> = (1..n).map(|i| graph_node(i).top().round() as i32).collect();
        tops.sort();
        tops.dedup();
        tops.len()
    };
    let all_in = |what: &str| {
        let g = crate::widgets::field_probe::rect_of("fx.graph").expect("the graph");
        for i in 0..n {
            assert!(g.expand(0.5).contains_rect(graph_node(i)), "{what}: node {i} hidden, {:?} in {g:?}", graph_node(i));
        }
    };
    let opened = rows();
    assert!(opened >= 2, "thirty effects did not open in bands");
    all_in("opened");
    let win = fx_window(&h);
    drag(&mut h, win.right_bottom() - egui::vec2(3.0, 3.0), win.right_bottom() + egui::vec2(260.0, -3.0));
    settle_graph(&mut h);
    assert!(fx_window(&h).width() > win.width() + 200.0, "the window did not widen");
    assert!(rows() < opened, "the bands did not re-flow to the wider window: {opened} → {}", rows());
    all_in("widened");
    ctrl_wheel(&mut h, graph_node(5).center(), 1.0);
    let stood: Vec<egui::Rect> = (0..n).map(graph_node).collect();
    let win = fx_window(&h);
    drag(&mut h, win.right_bottom() - egui::vec2(3.0, 3.0), win.right_bottom() - egui::vec2(200.0, 3.0));
    settle_graph(&mut h);
    assert!(fx_window(&h).width() < win.width() - 150.0, "the window did not narrow");
    for (i, r) in stood.iter().enumerate() {
        assert!(graph_node(i).min.distance(r.min) < 0.5, "a narrower window moved node {i}: {r:?} → {:?}", graph_node(i));
    }
}

/// The test chains of t4441: the six-effect line, a device of both lanes, eight effects.
fn fixture_chains() -> Vec<Vec<FxInstance>> {
    vec![
        six(),
        vec![FxInstance::plugin("vhs_tape").expect("vhs_tape"), FxInstance::blur(2)],
        (0..8).map(|i| if i % 3 == 0 { FxInstance::blur(2) } else { FxInstance::builtin("vignette") }).collect(),
    ]
}

/// Every node's rect against the graph's top-left at the opening zoom of 1 (the window widened so the fit is 1).
fn layout_at_1(fx: Vec<FxInstance>) -> Vec<[i32; 4]> {
    let n = fx.len() + 1;
    let mut h = fx_harness(fx);
    h.set_size(egui::vec2(3200.0, 1400.0));
    settle_graph(&mut h);
    let win = fx_window(&h);
    drag(&mut h, win.right_bottom() - egui::vec2(3.0, 3.0), win.right_bottom() + egui::vec2(1800.0, 1000.0));
    settle_graph(&mut h);
    let z = crate::node_editor::seen::LAST.with(|c| c.get().0);
    assert!((z - 1.0).abs() < 1e-6, "the widened window did not open at zoom 1: {z} in {:?}", fx_window(&h));
    let g = crate::widgets::field_probe::rect_of("fx.graph").expect("the graph");
    (0..n)
        .map(|i| {
            let r = graph_node(i).translate(-g.min.to_vec2());
            [r.left(), r.top(), r.width(), r.height()].map(|v| (v * 4.0).round() as i32)
        })
        .collect()
}

/// t4441 (canvas-view D2.1): at zoom 1 every node of the test chains stands where the layout put it before the graph
/// went on the canvas (quarter points against the graph's top-left; the layout's numbers are canvas units, at zoom 1
/// screen points).
/// - **PATH** open the effects window of each test chain → at the opening zoom of 1 every node stands where it stood
///   before this change
#[test]
fn t4441_the_graph_s_layout_is_today_s_at_zoom_1() {
    crate::plugins::install();
    let want: [&[[i32; 4]]; 3] = [
        &[[236, 12, 528, 104], [844, 12, 848, 280], [1772, 12, 848, 368], [2700, 12, 848, 280], [3628, 12, 848, 368], [4556, 12, 848, 280], [5484, 12, 848, 368]],
        &[[236, 12, 528, 104], [844, 12, 848, 368], [1772, 12, 848, 280]],
        &[
            [236, 12, 528, 104],
            [844, 12, 848, 280],
            [1772, 12, 848, 368],
            [2700, 12, 848, 368],
            [3628, 12, 848, 280],
            [4556, 12, 848, 368],
            [5484, 12, 848, 368],
            [6412, 12, 848, 280],
            [7340, 12, 848, 368],
        ],
    ];
    let got: Vec<Vec<[i32; 4]>> = fixture_chains().into_iter().map(layout_at_1).collect();
    assert_eq!(got, want.map(|w| w.to_vec()), "the layout at zoom 1 moved");
}

// ---- fx-graph-outputs 4.1: a node's parts as outputs ---------------------------------------------------------

/// Test t4308 (fx-graph-outputs D5, D9): a Band split picked for a sound chain comes with its bands joined back by one
/// Sum before the Output (the sound is the input's until a band is processed); its node shows a dot per band past
/// the low one; a wire dragged out of the mid band's dot onto empty space opens the picker there, and the picked
/// compressor stands ON the mid band's wire — it reads the band, and the Sum that joined the band reads it.
/// - **PATH** effects window of an audio event → "+ effect…" → type "band" → click "Band split" → a Band split node
///   with two hollow dots on its right under the main one, named "Mid" and "High" on hover, and one Sum node before
///   Out → drag from the Mid dot to the empty space under the graph → the picker opens there → type "compressor" →
///   click "Compressor" → a compressor node on the Mid wire, the Sum after it reads the compressor
#[test]
fn t4308_a_band_is_wired_on_by_mouse() {
    use kt_model::fx_graph::{FxIn, Node, reads_of};
    crate::plugins::install();
    let mut h = harness();
    {
        let app = h.state_mut();
        let mut p = app.model.project().clone();
        p.media.push(MediaRef::new(MediaId(1), "synth:sine"));
        let mut c = clip(1, ClipKind::Audio, vec![]);
        c.link_group = None;
        p.clips.push(c);
        p.validate().unwrap();
        app.model = TimelineModel::new(p);
        app.open_fx_editor(ClipId(1));
    }
    h.step();
    h.step();
    click_at(&mut h, at("fxreg.add"));
    h.event(egui::Event::Text("band".into()));
    h.step();
    h.step();
    click_at(&mut h, at("fxreg.tpl.band_split"));
    for _ in 0..3 {
        h.step();
    }
    let c = event(&h);
    assert_eq!(tags(&c.fx), ["band_split", "merge"], "the bands were not joined back by one Sum");
    let sum = kt_model::fx_graph::inputs(&c.fx_in, 1);
    assert_eq!((sum.second, sum.more), (Some(FxIn::Out(0, 1)), kt_model::More::of(&[FxIn::Out(0, 2)])), "the Sum does not read the bands");
    assert!(crate::widgets::field_probe::rect_of("fx.out.0.1").is_some() && crate::widgets::field_probe::rect_of("fx.out.0.2").is_some(), "the band dots are missing");
    assert!(crate::widgets::field_probe::rect_of("fx.out.0.3").is_none(), "a dot for a band three bands do not have");
    branch(&mut h, "fx.out.0.1", "compressor", "fxreg.tpl.compressor");
    for _ in 0..3 {
        h.step();
    }
    let c = event(&h);
    let comp = c.fx.iter().position(|f| f.tag() == "compressor").expect("the compressor was not added");
    let reads: Vec<Node> = reads_of(&c.fx_in, comp).map(|(n, _)| n).collect();
    assert_eq!(reads, [Node::Slot(0, 1)], "the compressor does not read the mid band");
    let joined = (0..c.fx.len()).any(|i| reads_of(&c.fx_in, i).any(|(n, _)| n == Node::Slot(comp, 0)) && c.fx[i].tag() == "merge");
    assert!(joined, "the Sum does not read the compressor: the band is not processed where it is joined");
}

/// Test t4308b (fx-graph-outputs D5, D9): a Sum takes further inputs by mouse — with its Foreground wired it shows one
/// free socket under the wired ones, a wire let go on it becomes its next input and the next free socket appears; a
/// wire dragged off a further input takes it off and the later ones move up. A kind whose outputs are not parts of
/// its input (a filter, an echo, a compressor) picked fresh comes with no Sum: joined to its line it would undo or
/// double its own sound.
/// - **PATH** effects window of an audio event → "+ effect…" → type "filter" → click "Filter" → a Filter node and
///   Out, no Sum → a chain of a four-band Band split, a Compressor on its top band and a Sum of the low, mid and
///   high-mid bands → the Sum shows "Input 4", a free socket under "Input 3" → drag from the Compressor's output onto
///   "Input 4" → the Sum reads the compressed top band, "Input 5" appears free → drag the wire off "Input 3" to the
///   empty space under the graph → the Sum reads the low, the mid and the compressed top band
#[test]
fn t4308b_a_sum_grows_its_inputs_by_mouse() {
    use kt_model::fx_graph::{FxIn, SlotInputs};
    crate::plugins::install();
    let mut h = harness();
    {
        let app = h.state_mut();
        let mut p = app.model.project().clone();
        p.media.push(MediaRef::new(MediaId(1), "synth:sine"));
        let mut c = clip(1, ClipKind::Audio, vec![]);
        c.link_group = None;
        p.clips.push(c);
        p.validate().unwrap();
        app.model = TimelineModel::new(p);
        app.open_fx_editor(ClipId(1));
    }
    h.step();
    h.step();
    for (search, probe) in [("filter", "fxreg.tpl.filter"), ("echo", "fxreg.tpl.delay"), ("compressor", "fxreg.tpl.compressor")] {
        h.state_mut().apply_batch(vec![Command::SetFxIn { id: ClipId(1), fx_in: vec![] }, Command::SetFx { id: ClipId(1), fx: vec![] }]);
        h.step();
        h.step();
        click_at(&mut h, at("fxreg.add"));
        h.event(egui::Event::Text(search.into()));
        h.step();
        h.step();
        click_at(&mut h, at(probe));
        for _ in 0..3 {
            h.step();
        }
        assert!(!event(&h).fx.iter().any(FxInstance::is_merge), "{search}: a Sum joined a kind whose outputs are not parts");
        assert!(!event(&h).fx.is_empty(), "{search}: nothing was picked");
    }
    let split = FxInstance::plugin_with("band_split", &[4.0, 150.0, 1_500.0, 6_000.0]).unwrap();
    let comp = FxInstance::plugin("compressor").unwrap();
    let sum = FxInstance::Merge { mode: MergeMode::Sum, mix: 1.0 };
    let w = vec![
        SlotInputs::default(),
        SlotInputs { main: FxIn::Out(0, 3), ..Default::default() },
        SlotInputs { main: FxIn::Slot(0), second: Some(FxIn::Out(0, 1)), more: kt_model::More::of(&[FxIn::Out(0, 2)]), ..Default::default() },
    ];
    assert!(h.state_mut().apply_batch(vec![
        Command::SetFxIn { id: ClipId(1), fx_in: vec![] },
        Command::SetFx { id: ClipId(1), fx: vec![split, comp, sum] },
        Command::SetFxIn { id: ClipId(1), fx_in: w },
    ]));
    h.step();
    h.step();
    assert_eq!(wired(&h)[2], "merge<band_split,fg:band_split,more0:band_split");
    assert!(crate::widgets::field_probe::rect_of("fx.more1.2").is_some(), "no free socket under the wired one");
    assert!(crate::widgets::field_probe::rect_of("fx.more2.2").is_none(), "two free sockets");
    drag(&mut h, at("fx.out.1"), at("fx.more1.2"));
    assert_eq!(wired(&h)[2], "merge<band_split,fg:band_split,more0:band_split,more1:compressor", "the wire did not become the next input");
    assert!(crate::widgets::field_probe::rect_of("fx.more2.2").is_some(), "the next free socket did not appear");
    // the new wire lays the graph out again (the Sum's column moves): the sockets are read where they now stand
    settle_graph(&mut h);
    let g = crate::widgets::field_probe::rect_of("fx.graph").unwrap();
    drag(&mut h, at("fx.more0.2"), egui::pos2(g.center().x, g.bottom() + 12.0));
    assert_eq!(wired(&h)[2], "merge<band_split,fg:band_split,more0:compressor", "the later input did not move up");
}

/// Test t4308c (fx-graph-outputs D10): the crossover's phase is a choice in its effects window — Minimum (no delay)
/// or Linear (85 ms delay), its hint naming the trade; picking Linear writes the slot's phase row, and the chain's
/// reported delay becomes the linear crossover's.
/// - **PATH** effects window of an audio event with a Band split → click the Band split node → the "Phase:" row
///   shows "Minimum (no delay)" → click it → the list opens → click "Linear (85 ms delay)" → the row shows it
#[test]
fn t4308c_the_crossover_phase_is_picked() {
    crate::plugins::install();
    let mut h = harness();
    {
        let app = h.state_mut();
        let mut p = app.model.project().clone();
        p.media.push(MediaRef::new(MediaId(1), "synth:sine"));
        let mut c = clip(1, ClipKind::Audio, vec![FxInstance::plugin("band_split").unwrap()]);
        c.link_group = None;
        c.fx_bypass = vec![false];
        p.clips.push(c);
        p.validate().unwrap();
        app.model = TimelineModel::new(p);
        app.open_fx_editor(ClipId(1));
        for ed in &mut app.fx_editors {
            ed.selected.insert(ClipId(1), crate::widgets::ChainSel::Fx(0));
        }
    }
    for _ in 0..3 {
        h.step();
    }
    let (min, lin) = (crate::i18n::tr(crate::i18n::k::fx::PHASE_MIN), crate::i18n::tr(crate::i18n::k::fx::PHASE_LIN));
    let phase = |h: &Harness<'_, KtApp>| match &event(h).fx[0] {
        FxInstance::Plugin(p) => p.get("phase"),
        _ => None,
    };
    assert_eq!(phase(&h), Some(0.0), "a fresh crossover is not minimum phase");
    // the hint names the trade, in the status line
    h.hover_at(at("fx.phase"));
    h.step();
    h.step();
    assert!(h.state().status_line_shown.0.starts_with(crate::i18n::tr(crate::i18n::k::fx::PHASE_HINT)), "no hint for the phase row");
    {
        use egui_kittest::kittest::{Queryable, by};
        assert!(h.query(by().role(egui::accesskit::Role::ComboBox).value(min)).is_some(), "the default Minimum is not shown");
        h.get(by().role(egui::accesskit::Role::ComboBox).value(min)).click();
    }
    h.step();
    h.step();
    h.get_by_label(lin).click();
    for _ in 0..3 {
        h.step();
    }
    assert_eq!(phase(&h), Some(1.0), "picking Linear did not write the phase row");
    {
        use egui_kittest::kittest::{Queryable, by};
        assert!(h.query(by().role(egui::accesskit::Role::ComboBox).value(lin)).is_some(), "the row does not show Linear");
    }
    let p = h.state().model.project().clone();
    let c = p.clips.iter().find(|c| c.id == ClipId(1)).unwrap();
    assert_eq!(kt_fx::audio::chain_lookahead_in(&c.fx, &Default::default(), &Default::default()), fx_audio_tone::LIN_LATENCY, "the chain's delay is not the linear crossover's");
}

/// Test t4308d (fx-graph-outputs D11): a Channel join's inputs are named and wired by mouse — its main input is
/// "Red", its second "Green", the next appears as "Blue" once green is wired; a channel split's dots feed them.
/// - **PATH** an event with a Channel split and a Channel join, red wired → hover the join's second socket → the
///   status line names it "Green" → drag from the split's green dot onto it → a "Blue" socket appears under it →
///   drag from the split's blue dot onto it → the join reads red, green and blue
#[test]
fn t4308d_a_channel_join_is_wired_by_mouse() {
    use kt_model::fx_graph::{FxIn, SlotInputs};
    crate::plugins::install();
    let split = FxInstance::plugin("channels").unwrap();
    let join = FxInstance::plugin("channels_merge").unwrap();
    let mut h = fx_harness(vec![split, join]);
    assert!(h.state_mut().apply_batch(vec![Command::SetFxIn {
        id: ClipId(1),
        fx_in: vec![SlotInputs::default(), SlotInputs { main: FxIn::Out(0, 1), ..Default::default() }],
    }]));
    settle_graph(&mut h);
    // the graph's first node is the event's leading Geometry node: the split is node 1, the join node 2
    assert!(crate::widgets::field_probe::rect_of("fx.more0.2").is_none(), "a further socket before green is wired");
    h.hover_at(at("fx.fg.2"));
    h.step();
    h.step();
    let green = crate::i18n::tr(crate::i18n::k::fxout::GREEN);
    assert!(h.state().status_line_shown.0.contains(green), "the second socket is not named Green: {:?}", h.state().status_line_shown.0);
    drag(&mut h, at("fx.out.1.2"), at("fx.fg.2"));
    settle_graph(&mut h);
    assert_eq!(wired(&h)[1], "channels_merge<channels,fg:channels", "green did not wire");
    assert!(crate::widgets::field_probe::rect_of("fx.more0.2").is_some(), "the Blue socket did not appear");
    drag(&mut h, at("fx.out.1.3"), at("fx.more0.2"));
    settle_graph(&mut h);
    let s = kt_model::fx_graph::inputs(&event(&h).fx_in, 1);
    assert_eq!((s.main, s.second, s.more), (FxIn::Out(0, 1), Some(FxIn::Out(0, 2)), kt_model::More::of(&[FxIn::Out(0, 3)])), "the join does not read red, green and blue");
}

/// t4308e (fx-graph-outputs D5, 4.1): the crossover's band view. Band split's form shows its bands on the audible range
/// with a line at each crossover; a line dragged by the mouse moves that crossover in the model (through the same write
/// as the number field), and it stops short of its neighbour, so the bands keep their order.
/// - **PATH** effects window of an audio event with a Band split → a strip of three tinted bands over the spectrum with
///   two lines → drag the first line to the right → the low band grows and the number field shows the new frequency →
///   drag it on past the second line → it stops just before it
#[test]
fn t4308e_the_crossover_is_dragged_on_its_band_view() {
    crate::plugins::install();
    let mut h = harness();
    {
        let app = h.state_mut();
        let mut p = app.model.project().clone();
        p.media.push(MediaRef::new(MediaId(1), "synth:sine"));
        let mut c = clip(1, ClipKind::Audio, vec![FxInstance::plugin("band_split").expect("band_split")]);
        c.link_group = None;
        p.clips.push(c);
        p.validate().unwrap();
        app.model = TimelineModel::new(p);
        app.open_fx_editor(ClipId(1));
    }
    for _ in 0..3 {
        h.step();
    }
    let param = |h: &Harness<'_, KtApp>, n: &str| event(h).fx[0].get_param(n).expect("a band_split row");
    assert!(crate::widgets::field_probe::rect_of("band_graph").is_some(), "Band split's form shows no band view");
    assert!(crate::widgets::field_probe::rect_of("band_graph.cross.1").is_some(), "three bands show no second crossover line");
    assert!(crate::widgets::field_probe::rect_of("band_graph.cross.2").is_none(), "three bands show a third crossover line");
    let (low0, mid0) = (param(&h, "low_hz"), param(&h, "mid_hz"));
    let from = at("band_graph.cross.0");
    drag(&mut h, from, from + egui::vec2(40.0, 0.0));
    let low1 = param(&h, "low_hz");
    assert!(low1 > low0 * 1.2, "the first line dragged right did not raise the crossover: {low0} → {low1}");
    assert_eq!(param(&h, "mid_hz"), mid0, "the drag moved the other crossover");
    let from = at("band_graph.cross.0");
    let past = at("band_graph.cross.1") + egui::vec2(60.0, 0.0);
    drag(&mut h, from, egui::pos2(past.x, from.y));
    let low2 = param(&h, "low_hz");
    assert!(low2 < mid0 && low2 > low1, "the crossover passed its neighbour or did not follow: {low1} → {low2} against {mid0}");
}

/// t4308f (fx-graph-outputs 4.1, spec-features' B1): the band view draws and bounds the crossovers the kernel plays
/// (`fx_audio_tone::band_freqs`), not the stored rows: with the three set within 5 % of each other, or out of order,
/// each line is drawn in the played order, and dragging each line either way never panics (the bounds of a line
/// with no room between its neighbours used to cross) and leaves the played crossovers in order.
/// - **PATH** effects window of an audio event with a Band split whose three crossovers stand at 1000, 1050 and
///   1100 Hz → three lines close together in order → drag each line right, then left → each stops at its neighbour
#[test]
fn t4308f_crowded_or_disordered_crossovers_drag_without_a_panic() {
    crate::plugins::install();
    for (what, set) in [("crowded", [1000.0, 1050.0, 1100.0]), ("disordered", [1500.0, 500.0, 300.0])] {
        let mut h = harness();
        {
            let app = h.state_mut();
            let mut p = app.model.project().clone();
            p.media.push(MediaRef::new(MediaId(1), "synth:sine"));
            let mut split = FxInstance::plugin("band_split").expect("band_split");
            assert!(split.set_param("bands", 4.0));
            for (n, v) in ["low_hz", "mid_hz", "high_hz"].iter().zip(set) {
                assert!(split.set_param(n, v), "{what}: {n}");
            }
            let mut c = clip(1, ClipKind::Audio, vec![split]);
            c.link_group = None;
            p.clips.push(c);
            p.validate().unwrap();
            app.model = TimelineModel::new(p);
            app.open_fx_editor(ClipId(1));
        }
        for _ in 0..3 {
            h.step();
        }
        let xs = || (0..3).map(|i| at(&format!("band_graph.cross.{i}")).x).collect::<Vec<_>>();
        let drawn = xs();
        assert!(drawn.windows(2).all(|w| w[0] < w[1]), "{what}: the lines are not drawn in the played order: {drawn:?}");
        let played_now = |h: &Harness<'_, KtApp>| {
            let c = event(h);
            fx_audio_tone::band_freqs(["low_hz", "mid_hz", "high_hz"].map(|n| c.fx[0].get_param(n).expect("a crossover") as f32))
        };
        // a line with room follows the drag: the highest dragged right (spec-features' advisory: the order alone holds
        // by `band_freqs` whatever the view does)
        let before = played_now(&h)[2];
        let from = at("band_graph.cross.2");
        drag(&mut h, from, from + egui::vec2(80.0, 0.0));
        assert!(played_now(&h)[2] > before * 1.1, "{what}: the highest line dragged right did not move: {before} → {}", played_now(&h)[2]);
        for i in 0..3 {
            for dx in [80.0, -80.0] {
                let from = at(&format!("band_graph.cross.{i}"));
                drag(&mut h, from, from + egui::vec2(dx, 0.0));
                let played = played_now(&h);
                assert!(played.windows(2).all(|w| w[1] >= w[0] * 1.05 - 0.5), "{what}: line {i} by {dx}: the played crossovers left their order: {played:?}");
                let drawn = xs();
                assert!(drawn.windows(2).all(|w| w[0] < w[1]), "{what}: line {i} by {dx}: the lines crossed on screen: {drawn:?}");
            }
        }
    }
}

/// t4607 (found-defects 937's walk, spec-features' advisory on window-fold-guard): a long chain's banded overview drawn
/// smaller to fit its share of the window keeps its scale while the window is made smaller by its edge: no frame of
/// the drag shows the bands at full size again (the scale started over at every change of the room); a window made
/// larger starts the fit from full size again.
/// - **PATH** open the effects window of an event with thirty effects → the bands stand smaller to fit → drag the
///   window's bottom edge up → the bands never jump to full size during the drag
#[test]
fn t4607_bands_drawn_smaller_hold_while_the_window_shrinks() {
    crate::plugins::install();
    let fx: Vec<FxInstance> = (0..30).map(|i| if i % 2 == 0 { FxInstance::blur(2) } else { FxInstance::builtin("vignette") }).collect();
    let mut h = fx_harness(fx);
    settle_graph(&mut h);
    let graph_h = || crate::widgets::field_probe::rect_of("fx.graph").expect("the graph").height();
    let node_h = || graph_node(1).height();
    let settled = (graph_h(), node_h());
    // the scene: the bands stand smaller than their natural size
    let win = fx_window(&h);
    let (from, to) = (win.right_bottom() - egui::vec2(3.0, 3.0), win.right_bottom() - egui::vec2(3.0, 90.0));
    h.hover_at(from);
    h.step();
    h.event(egui::Event::PointerButton { pos: from, button: egui::PointerButton::Primary, pressed: true, modifiers: egui::Modifiers::NONE });
    h.step();
    let mut worst = (0.0f32, 0.0f32);
    for n in 1..=8 {
        h.hover_at(from + (to - from) * (n as f32 / 8.0));
        h.step();
        worst = (worst.0.max(graph_h()), worst.1.max(node_h()));
    }
    h.event(egui::Event::PointerButton { pos: to, button: egui::PointerButton::Primary, pressed: false, modifiers: egui::Modifiers::NONE });
    h.step();
    assert!(fx_window(&h).height() < win.height() - 60.0, "the window did not shrink");
    assert!(worst.1 <= settled.1 + 0.5, "a frame of the drag showed the chips larger than they stood: {} → {}", settled.1, worst.1);
    assert!(worst.0 <= settled.0 + 0.5, "a frame of the drag showed the bands taller than they stood: {} → {}", settled.0, worst.0);
}

/// t4609 (fx-graph-outputs 4.3; spec-engine on de3ee950, 88f8acb0): an extra output's dot says, while hovered, when
/// reading it runs its effect a second time — the plan's answer (made beside the line: a geometry window, a run, a K×
/// stretch), never a guess by kind. A Vignette between two Geometry nodes: its mask's dot says so; a Greenscreen alone:
/// its matte's dot names the output only.
/// - **PATH** open an event's effects with a Vignette between two Geometry nodes → hover the Vignette's mask dot → the
///   status line names the mask and says reading it runs the Vignette a second time, the picture kept → open an event
///   with a Greenscreen alone → hover its matte dot → the status line names the matte and nothing more
#[test]
fn t4609_an_output_dot_says_when_reading_it_runs_the_effect_twice() {
    crate::plugins::install();
    let shown = |fx: Vec<FxInstance>| {
        let mut h = crate::layout_tests::harness_lang_dt(crate::i18n::Lang::En, None);
        {
            let app = h.state_mut();
            let mut p = app.model.project().clone();
            p.media.push(MediaRef::new(MediaId(1), "synth:ramp"));
            let mut c = clip(1, ClipKind::Video, fx);
            c.link_group = None;
            p.clips.push(c);
            p.validate().unwrap();
            app.model = TimelineModel::new(p);
            app.open_fx_editor(ClipId(1));
        }
        for _ in 0..3 {
            h.step();
        }
        let dot = (0..8).find_map(|i| crate::widgets::field_probe::rect_of(&format!("fx.out.{i}.1"))).expect("no output dot");
        h.hover_at(dot.center());
        for _ in 0..3 {
            h.step();
        }
        h.state().status_line_shown.0.clone()
    };
    let beside = tr(k::fx::graph::OUT_EXTRA_BESIDE_HINT);
    let tail = beside.split_once("{0}").map_or(beside, |(_, t)| t).to_string();
    let mask = crate::i18n::key_by_name("fxout.mask").map_or("", tr).to_string();
    let vignette = shown(vec![FxInstance::geometry_at(0.05, -0.04, 1.3), FxInstance::plugin("vignette").unwrap(), FxInstance::geometry_zoom(1.15)]);
    assert!(vignette.contains(&mask) && vignette.contains(&tail), "the mask's dot does not say it runs twice: {vignette}");
    let key = shown(vec![FxInstance::plugin("greenscreen").unwrap()]);
    assert!(!key.contains(&tail), "a lone key's matte dot says it runs twice: {key}");
    assert!(!key.is_empty(), "scene guard: the matte dot says nothing");
}

/// t4612 (spec-features' A1 on fx-graph-outputs 4.3): the dot's hover asks the plan once per chain, wiring and place,
/// never at each repaint while the pointer moves over it; a change of the chain asks it again, and the words follow.
/// - **PATH** open an event's effects with a Vignette between two Geometry nodes → hover the Vignette's mask dot and
///   move the pointer over it → the status line says reading it runs the Vignette a second time, and nothing is
///   planned again while the pointer moves → the event's last Geometry node is removed → the status line names the
///   mask only
#[test]
fn t4612_a_dot_asks_the_plan_once_per_chain() {
    crate::plugins::install();
    let mut h = crate::layout_tests::harness_lang_dt(crate::i18n::Lang::En, None);
    {
        let app = h.state_mut();
        let mut p = app.model.project().clone();
        p.media.push(MediaRef::new(MediaId(1), "synth:ramp"));
        let mut c = clip(
            1,
            ClipKind::Video,
            vec![FxInstance::geometry_at(0.05, -0.04, 1.3), FxInstance::plugin("vignette").unwrap(), FxInstance::geometry_zoom(1.15)],
        );
        c.link_group = None;
        p.clips.push(c);
        p.validate().unwrap();
        app.model = TimelineModel::new(p);
        app.open_fx_editor(ClipId(1));
    }
    for _ in 0..3 {
        h.step();
    }
    let dot = (0..8).find_map(|i| crate::widgets::field_probe::rect_of(&format!("fx.out.{i}.1"))).expect("no mask dot on the Vignette");
    let beside = tr(k::fx::graph::OUT_EXTRA_BESIDE_HINT);
    let tail = beside.split_once("{0}").map_or(beside, |(_, t)| t).to_string();
    let asked = || crate::node_editor::seen::BESIDE_ASKED.with(|n| n.get());
    let before = asked();
    for n in 0..12 {
        // the pointer moves within the dot: every frame repaints
        h.hover_at(dot.center() + egui::vec2((n % 3) as f32 - 1.0, 0.0));
        h.step();
    }
    assert!(h.state().status_line_shown.0.contains(&tail), "scene guard: the mask's dot does not say it runs twice");
    assert_eq!(asked() - before, 1, "the hover planned at every repaint");
    // the chain changes under the pointer: asked again, and the words follow
    {
        let app = h.state_mut();
        let mut p = app.model.project().clone();
        p.clips.edit_all().for_each(|c| {
            c.fx.pop();
        });
        app.model = TimelineModel::new(p);
        app.open_fx_editor(ClipId(1));
    }
    for _ in 0..3 {
        h.hover_at(dot.center());
        h.step();
    }
    assert_eq!(asked() - before, 2, "a changed chain kept the former answer");
    assert!(!h.state().status_line_shown.0.contains(&tail), "the words kept the former chain's answer");
}

/// t5101 (dot-memo-popups, task 1.3; the change's t4641): a name too long for its place is read in
/// the status line. The check is the layout's own `Galley::elided` — never a count of letters: a
/// node cuts at about ten letters, so the Chromatic Aberration's name is cut on every node and was
/// readable nowhere (the old pop-up covered only names over 22 letters, "Chromatic aberration",
/// nineteen, among them). A cut name under the pointer → the whole name first, then the control's
/// own hint, on one line; where the two do not fit the status strip's room, the name alone — the
/// chain head's label is the reel's name, long enough to leave the hint no room.
/// - **PATH** open an event's effects with a Chromatic Aberration → hover its node's name → the
///   status line says the name, then what a slot does → a reel instance with a long name → hover
///   the chain's head → its whole name
#[test]
fn t5101_a_cut_name_is_read_in_the_status_line() {
    crate::plugins::install();
    // the node's name: cut by the node's room, under 22 letters — the old check let it through
    let ca = FxInstance::builtin("chromatic_aberration");
    let ca_name = crate::fx_editor::fx_display_name(&ca);
    let mut h = fx_harness(vec![ca]);
    settle_graph(&mut h);
    // the window opens at the widgets' level of detail, where the node has room for its name: the
    // cut the change reads is the chip's — a person zooms out and the nodes fold to chips
    // (canvas-view D2.4, CHIP_Z), as t3001's Ctrl+wheel does
    let graph = crate::widgets::field_probe::rect_of("fx.graph").expect("the graph");
    h.hover_at(graph.center());
    h.step();
    h.event(egui::Event::Zoom(0.4));
    h.step();
    h.step();
    settle_graph(&mut h);
    let node = h
        .query_all_by_label_contains(&ca_name[..8])
        .next()
        .expect("the effect's node is not drawn")
        .rect();
    h.hover_at(node.center());
    h.step();
    let (text, kind) = h.state().status_line_shown.clone();
    assert_eq!(kind, crate::app::HintKind::Hover, "the node's name hint is not a hover hint");
    let want = format!("{ca_name}: {}", tr(k::fx::SLOT_HINT));
    assert_eq!(text, want, "the cut node name is not read whole, with the slot's own hint: {text:?}");
    drop(h);

    // the chain head of a reel instance: its label is the reel's name — long enough that the head's
    // own hint does not fit beside it on the strip, and the name alone is said
    let long = format!(
        "a-reel-with-a-name-long-enough-to-leave-no-room-for-its-own-hint-{}",
        "x".repeat(105)
    );
    let mut h = harness();
    {
        let app = h.state_mut();
        let mut p = app.model.project().clone();
        p.media.push(MediaRef::new(MediaId(1), "synth:ramp"));
        let mut c = clip(1, ClipKind::Video, vec![]);
        c.link_group = None;
        p.clips.push(c);
        p.validate().unwrap();
        app.model = TimelineModel::new(p);
    }
    h.step();
    h.state_mut().select_only(ClipId(1));
    h.step();
    h.state_mut().collapse_selection();
    h.step();
    let seq = h
        .state()
        .model
        .document()
        .sequences
        .first()
        .map(|s| s.id)
        .expect("the reel exists after the collapse");
    h.state_mut().apply(Command::RenameSequence { id: seq, name: long.clone() });
    h.step();
    let pin = format!("{} ", crate::icons::PIN);
    // the reel head belongs to the composition clip's graph: its media is the sequence
    // (`fx_editor`'s `is_nest`), so the editor opens on the OUTER clip the collapse made
    let outer = {
        let app = h.state();
        let p = app.model.project();
        let seq_media: std::collections::HashSet<_> = p.sequences.iter().map(|s| s.id).collect();
        p.clips.iter().find(|c| seq_media.contains(&c.media)).map(|c| c.id)
    }
    .expect("the composition clip is not in the project");
    h.state_mut().open_fx_editor(outer);
    h.step();
    h.step();
    settle_graph(&mut h);
    let head = h
        .query_all_by_label_contains(&pin)
        .next()
        .expect("the chain's head is not drawn")
        .rect();
    h.hover_at(head.center());
    h.step();
    let (text, kind) = h.state().status_line_shown.clone();
    assert_eq!(kind, crate::app::HintKind::Hover, "the head's label hint is not a hover hint");
    // the name comes first, whole; the head's own hint follows only while the two fit the strip's
    // room — the decision is read off the same fonts the status line lays the line with
    let label = format!("{pin}{long}");
    let hint = tr(k::pubp::INST_OPEN).to_string();
    let strip = h.state().statusbar_rect.width() - crate::widgets::HINT_PLATE_PAD;
    let at = |s: &str| {
        h.ctx
            .fonts_mut(|f| f.layout_no_wrap(s.to_string(), egui::FontId::proportional(12.0), egui::Color32::WHITE))
            .size()
            .x
    };
    let want = if at(&label) + at(&hint) <= strip { format!("{label}: {hint}") } else { label };
    assert_eq!(text, want, "the head's cut label is not read whole in the status line: {text:?}");
}
