//! shape-masks (kkt-26.11.01 S1): the masks are drawn and edited where a person acts — on the
//! preview picture, from the preview's menu, the Geometry node, an effect slot and the track
//! window. A file of its own: the change's hunks stay out of the shared test files.

use crate::app::KtApp;
use std::time::Duration;
use crate::maskctl::{MaskOwner, MaskTool};
use eframe::egui;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use kt_model::{Command, Mask, MaskShape, Vertex};

fn press(h: &mut Harness<'_, KtApp>, pos: egui::Pos2, pressed: bool, mods: egui::Modifiers) {
    h.event(egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: mods });
}

fn click_at(h: &mut Harness<'_, KtApp>, pos: egui::Pos2, mods: egui::Modifiers) {
    h.event(egui::Event::ModifiersChanged(mods));
    h.hover_at(pos);
    h.step();
    press(h, pos, true, mods);
    h.step();
    press(h, pos, false, mods);
    h.step();
    h.event(egui::Event::ModifiersChanged(egui::Modifiers::NONE));
    h.step();
}

fn drag(h: &mut Harness<'_, KtApp>, from: egui::Pos2, to: egui::Pos2, mods: egui::Modifiers) {
    h.event(egui::Event::ModifiersChanged(mods));
    h.hover_at(from);
    h.step();
    press(h, from, true, mods);
    h.step();
    h.hover_at(from + (to - from) * 0.25);
    h.step();
    h.hover_at(to);
    h.step();
    press(h, to, false, mods);
    h.event(egui::Event::PointerGone);
    h.step();
    h.event(egui::Event::ModifiersChanged(egui::Modifiers::NONE));
    h.step();
}

fn key(h: &mut Harness<'_, KtApp>, k: egui::Key) {
    h.event(egui::Event::Key { key: k, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::NONE });
    h.step();
    h.event(egui::Event::Key { key: k, physical_key: None, pressed: false, repeat: false, modifiers: egui::Modifiers::NONE });
    h.step();
}

/// The screen point of a normalized point of the event's source frame.
fn at(h: &Harness<'_, KtApp>, owner: MaskOwner, p: (f64, f64)) -> egui::Pos2 {
    h.state().mask_point_on_screen(owner, p).expect("the owner is on screen")
}

/// Right click on the picture → Mask → `item`.
fn preview_menu(h: &mut Harness<'_, KtApp>, item: &str) {
    let pos = h.state().preview_img_rect.center();
    h.hover_at(pos);
    h.step();
    for pressed in [true, false] {
        h.event(egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Secondary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        });
    }
    h.step();
    h.step();
    let menu = crate::i18n::tr(crate::i18n::k::masks::MENU);
    h.get_all_by_label_contains(menu).next().expect("the Mask item in the preview menu").click();
    h.step();
    h.step();
    h.get_by_label(item).click();
    h.step();
    h.step();
}

fn picture(h: &Harness<'_, KtApp>, clip: kt_model::ClipId) -> Vec<Mask> {
    h.state().model.clip(clip).expect("event").masks.picture.clone()
}

/// Test 1276: Rectangle from the preview menu, drawn by one drag — one history step.
#[test]
fn t1276_a_rectangle_drawn_from_the_preview_menu_is_one_step() {
    if crate::layout_tests::no_device() {
        return;
    }
    let (mut h, clip) = crate::layout_tests::harness_geom_ctl();
    let owner = MaskOwner::Picture(clip);
    preview_menu(&mut h, crate::i18n::tr(crate::i18n::k::masks::RECT));
    assert_eq!(h.state().mask_ctl.as_ref().map(|e| e.tool), Some(MaskTool::Rect), "the menu did not arm the tool");
    let depth = h.state().model.undo_depth();
    let (a, b) = (at(&h, owner, (0.3, 0.3)), at(&h, owner, (0.6, 0.7)));
    drag(&mut h, a, b, egui::Modifiers::NONE);
    let ms = picture(&h, clip);
    assert_eq!(ms.len(), 1, "the drag drew no mask");
    let MaskShape::Rect { cx, cy, w, h: hh, .. } = ms[0].shape else { panic!("not a rectangle: {:?}", ms[0].shape) };
    for (got, want, what) in [(cx, 0.45, "cx"), (cy, 0.5, "cy"), (w, 0.3, "w"), (hh, 0.4, "h")] {
        assert!((got - want).abs() < 0.03, "{what}: {got} vs {want} — the box is not where it was dragged");
    }
    assert_eq!(h.state().model.undo_depth(), depth + 1, "the drawing is one history step");
    assert_eq!(h.state().mask_ctl.as_ref().map(|e| e.tool), Some(MaskTool::Edit), "after the drag the mask is edited");
    // the mask's handles, not the frame's
    h.state_mut().geom_ctl_drawn = false;
    h.state_mut().mask_ctl_drawn = false;
    h.step();
    assert!(h.state().mask_ctl_drawn && !h.state().geom_ctl_drawn, "two sets of handles over one picture");
    h.state_mut().undo();
    h.step();
    assert!(picture(&h, clip).is_empty(), "undo did not remove the mask in one step");
}

/// Test 1277: the pen draws a Bézier path; Esc drops an unfinished one, a second Esc leaves.
#[test]
fn t1277_the_pen_draws_a_bezier_path() {
    if crate::layout_tests::no_device() {
        return;
    }
    let (mut h, clip) = crate::layout_tests::harness_geom_ctl();
    let owner = MaskOwner::Picture(clip);
    preview_menu(&mut h, crate::i18n::tr(crate::i18n::k::masks::PEN));
    let n = egui::Modifiers::NONE;
    for p in [(0.3, 0.3), (0.7, 0.3), (0.7, 0.7)] {
        let s = at(&h, owner, p);
        click_at(&mut h, s, n);
    }
    let (s, e) = (at(&h, owner, (0.3, 0.7)), at(&h, owner, (0.25, 0.6)));
    drag(&mut h, s, e, n);
    assert_eq!(h.state().mask_ctl.as_ref().map(|e| e.pen.len()), Some(4), "four pen points");
    let first = at(&h, owner, (0.3, 0.3));
    click_at(&mut h, first, n);
    let ms = picture(&h, clip);
    assert_eq!(ms.len(), 1, "clicking the first point did not close the path");
    let MaskShape::Path { verts } = &ms[0].shape else { panic!("not a path") };
    assert_eq!(verts.len(), 4);
    assert!(verts[..3].iter().all(Vertex::is_corner), "clicked points are corners");
    let v = verts[3];
    assert!(v.ox.abs() > 0.01 && (v.ix + v.ox).abs() < 1e-9 && (v.iy + v.oy).abs() < 1e-9, "the dragged point is smooth, its handles mirrored: {v:?}");

    // an unfinished path: Esc drops it, nothing is created; a second Esc leaves the masks
    h.state_mut().arm_mask_tool(owner, MaskTool::Pen);
    for p in [(0.4, 0.4), (0.5, 0.45)] {
        let s = at(&h, owner, p);
        click_at(&mut h, s, n);
    }
    key(&mut h, egui::Key::Escape);
    assert_eq!(h.state().mask_ctl.as_ref().map(|e| e.pen.len()), Some(0), "Esc did not drop the unfinished path");
    assert_eq!(picture(&h, clip).len(), 1, "an unfinished path became a mask");
    key(&mut h, egui::Key::Escape);
    key(&mut h, egui::Key::Escape);
    assert!(h.state().mask_ctl.is_none(), "Esc did not leave mask editing");
}

fn with_path(h: &mut Harness<'_, KtApp>, clip: kt_model::ClipId) -> Mask {
    let m = Mask::new(
        1,
        "Mask 1",
        MaskShape::Path {
            verts: vec![Vertex::corner(0, 0.3, 0.3), Vertex::corner(1, 0.7, 0.3), Vertex::corner(2, 0.5, 0.7)],
        },
    );
    let mut em = h.state().model.clip(clip).unwrap().masks.clone();
    em.picture = vec![m.clone()];
    h.state_mut().model.apply(Command::SetMasks { id: clip, masks: em }).unwrap();
    h.state_mut().edit_mask(MaskOwner::Picture(clip), Some(1));
    h.step();
    m
}

/// Test 1278: dragging a point of an animated path keys the whole path; no key without a gesture.
#[test]
fn t1278_a_point_drag_on_an_animated_path_keys_the_whole_path() {
    if crate::layout_tests::no_device() {
        return;
    }
    let (mut h, clip) = crate::layout_tests::harness_geom_ctl();
    let owner = MaskOwner::Picture(clip);
    with_path(&mut h, clip);
    // idle frames over a static mask write nothing
    let depth = h.state().model.undo_depth();
    for _ in 0..10 {
        h.step();
    }
    assert_eq!(h.state().model.undo_depth(), depth, "drawing the mask wrote into the model");
    // the stopwatch of the row, in the Geometry node's Masks group
    h.state_mut().open_fx_editor(clip);
    if let Some(ed) = h.state_mut().fx_editors.first_mut() {
        ed.selected.insert(clip, crate::widgets::ChainSel::Lead);
    }
    h.step();
    h.step();
    h.get_by_label(crate::icons::TIMER).click();
    h.step();
    h.step();
    let m = picture(&h, clip).remove(0);
    assert!(m.path_animated(), "the stopwatch did not key the path");
    let t0 = m.path_key_ticks();
    assert_eq!(t0.len(), 1);
    // close the window (its session is its own step), move the playhead, drag a point
    h.state_mut().fx_editors.clear();
    let c = h.state().model.clip(clip).cloned().unwrap();
    h.state_mut().player.seek(kt_time::Tick(c.start.0 + c.duration.0 / 2 + 9000));
    h.step();
    h.state_mut().edit_mask(owner, Some(1));
    h.step();
    let depth = h.state().model.undo_depth();
    let (a, b) = (at(&h, owner, (0.3, 0.3)), at(&h, owner, (0.2, 0.25)));
    drag(&mut h, a, b, egui::Modifiers::NONE);
    let m = picture(&h, clip).remove(0);
    let ticks = m.path_key_ticks();
    assert_eq!(ticks.len(), 2, "the drag did not key the path at the new tick: {ticks:?}");
    for r in m.shape_rows() {
        let n = m.auto.iter().find(|c| c.param == r).map_or(0, |c| c.keys.len());
        assert_eq!(n, 2, "{r} is not keyed at both ticks");
    }
    let now = m.at(ticks[1]);
    assert!(now.get("v0.x").unwrap() < 0.25, "the dragged point did not move");
    assert_eq!(now.get("v1.x"), Some(0.7), "an untouched point moved");
    assert_eq!(h.state().model.undo_depth(), depth + 1, "the drag is one history step");
}

/// Test 1282: around a mask the preview still plays and pauses; during playback the handles rest.
#[test]
fn t1282_the_preview_click_and_playback_around_masks() {
    if crate::layout_tests::no_device() {
        return;
    }
    let (mut h, clip) = crate::layout_tests::harness_geom_ctl();
    let owner = MaskOwner::Picture(clip);
    with_path(&mut h, clip);
    // the playhead runs by the clock: a frame that stood for a composite played past the event (found-defects 844)
    h.state_mut().compose_grace = std::time::Duration::ZERO;
    assert!(!h.state().player.transport.is_playing());
    let corner = at(&h, owner, (0.97, 0.95));
    click_at(&mut h, corner, egui::Modifiers::NONE);
    // the single click is deferred for the double-click window (wall clock, t74): it ARRIVED
    assert!(
        h.state().preview_click_at.is_some() || h.state().player.transport.is_playing(),
        "a click away from the mask did not reach play/pause"
    );
    h.state_mut().preview_click_at = None;
    // on a slow frame the deferred click has already fired: the second toggle would stop it
    if !h.state().player.transport.is_playing() {
        h.state_mut().on_transport_toggle();
    }
    h.step();
    h.state_mut().mask_ctl_drawn = false;
    h.step();
    assert!(h.state().mask_ctl_drawn, "during playback the contour is not drawn");
    let before = picture(&h, clip);
    let (a, b) = (at(&h, owner, (0.3, 0.3)), at(&h, owner, (0.1, 0.1)));
    drag(&mut h, a, b, egui::Modifiers::NONE);
    assert_eq!(picture(&h, clip), before, "a handle was dragged during playback");
}

/// The mouse wheel over a window's body, as a person scrolls to what is below its fold.
fn wheel_down(h: &mut Harness<'_, KtApp>, at: egui::Pos2) {
    h.hover_at(at);
    h.step();
    for _ in 0..6 {
        h.event(egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: egui::vec2(0.0, -120.0),
            modifiers: egui::Modifiers::NONE,
            phase: egui::TouchPhase::Move,
        });
        h.step();
    }
    h.step();
}

/// Open the collapsed "Masks" group of a form (it is collapsed while there are no masks).
fn open_masks(h: &mut Harness<'_, KtApp>) {
    h.get_by_label(crate::i18n::tr(crate::i18n::k::masks::GROUP)).click();
    // the group opens with an animation: its body is clipped until it settles
    for _ in 0..15 {
        h.step();
    }
}

fn harness_with_slot() -> (Harness<'static, KtApp>, kt_model::ClipId) {
    let (mut h, clip) = crate::layout_tests::harness_geom_ctl();
    let fx = vec![kt_model::FxInstance::plugin("duotone").unwrap()];
    h.state_mut().model.apply(Command::SetFx { id: clip, fx }).unwrap();
    h.state_mut().open_fx_editor(clip);
    if let Some(ed) = h.state_mut().fx_editors.first_mut() {
        ed.selected.insert(clip, crate::widgets::ChainSel::Fx(0));
    }
    h.step();
    h.step();
    (h, clip)
}

/// Test 1279: an effect is limited to a mask from the effects window; Cancel rolls it back.
#[test]
fn t1279_an_effect_is_limited_to_a_mask_from_the_effects_window() {
    if crate::layout_tests::no_device() {
        return;
    }
    let (mut h, clip) = harness_with_slot();
    open_masks(&mut h);
    h.get_by_label(crate::i18n::tr(crate::i18n::k::masks::ELLIPSE)).click();
    h.step();
    let owner = MaskOwner::Slot(clip, 0);
    assert_eq!(h.state().mask_ctl.as_ref().map(|e| (e.owner, e.tool)), Some((owner, MaskTool::Ellipse)));
    let (a, b) = (at(&h, owner, (0.35, 0.35)), at(&h, owner, (0.65, 0.65)));
    drag(&mut h, a, b, egui::Modifiers::NONE);
    let c = h.state().model.clip(clip).cloned().unwrap();
    assert_eq!(c.masks.slot(0).len(), 1, "the slot has no mask");
    assert!(matches!(c.masks.slot(0)[0].shape, MaskShape::Ellipse { .. }));
    assert!(c.masks.picture.is_empty(), "the picture got the slot's mask");
    h.get_by_label(crate::i18n::tr(crate::i18n::k::masks::INVERT)).click();
    h.step();
    h.step();
    assert!(h.state().model.clip(clip).unwrap().masks.slot(0)[0].invert, "Invert did not reach the model");
    h.get_by_label(crate::i18n::tr(crate::i18n::k::fx::CANCEL)).click();
    h.step();
    h.step();
    assert!(h.state().model.clip(clip).unwrap().masks.is_empty(), "Cancel did not roll the masks back");
}

/// Test 1281: the picture masks in the Geometry node — two masks, a mode, the order.
#[test]
fn t1281_the_picture_masks_live_in_the_geometry_node() {
    if crate::layout_tests::no_device() {
        return;
    }
    let (mut h, clip) = crate::layout_tests::harness_geom_ctl();
    let owner = MaskOwner::Picture(clip);
    h.state_mut().open_fx_editor(clip);
    if let Some(ed) = h.state_mut().fx_editors.first_mut() {
        ed.selected.insert(clip, crate::widgets::ChainSel::Lead);
    }
    h.step();
    h.step();
    let open_lead = |h: &mut Harness<'_, KtApp>| {
        h.state_mut().open_fx_editor(clip);
        if let Some(ed) = h.state_mut().fx_editors.first_mut() {
            ed.selected.insert(clip, crate::widgets::ChainSel::Lead);
        }
        h.step();
        h.step();
    };
    open_masks(&mut h);
    for (tool, a, b) in [
        (crate::i18n::k::masks::RECT, (0.2, 0.2), (0.8, 0.8)),
        (crate::i18n::k::masks::ELLIPSE, (0.4, 0.4), (0.6, 0.6)),
    ] {
        h.get_by_label(crate::i18n::tr(tool)).click();
        h.step();
        // the window floats over the picture in the harness: Done, then draw
        h.get_by_label(crate::i18n::tr(crate::i18n::k::fx::DONE)).click();
        h.step();
        let (a, b) = (at(&h, owner, a), at(&h, owner, b));
        drag(&mut h, a, b, egui::Modifiers::NONE);
        open_lead(&mut h);
    }
    assert_eq!(picture(&h, clip).len(), 2);
    // the ellipse's mode → Subtract (the second row's word)
    let words = h.get_all_by_label(crate::i18n::tr(crate::i18n::k::masks::MODE_SUBTRACT)).count();
    assert_eq!(words, 2, "each mask row has its mode words");
    // a person scrolls the window's body down to the masks
    let r = h.get_all_by_label(crate::i18n::tr(crate::i18n::k::masks::MODE_SUBTRACT)).nth(1).expect("the row").rect();
    wheel_down(&mut h, r.center() - egui::vec2(0.0, 120.0));
    h.get_all_by_label(crate::i18n::tr(crate::i18n::k::masks::MODE_SUBTRACT)).nth(1).expect("the second row's mode").click();
    h.step();
    h.step();
    let modes: Vec<_> = picture(&h, clip).iter().map(|m| m.mode).collect();
    assert_eq!(modes[1], kt_model::MaskMode::Subtract, "the mode did not reach the model: {modes:?}");
    // ↑ on the second row: the order is the order of the operations
    let win = h.ctx.memory(|m| m.area_rect(egui::Id::new(("fx", clip)))).expect("the effects window");
    h.get_all_by_label(crate::icons::LANE_UP)
        .filter(|n| win.contains(n.rect().center()))
        .nth(1)
        .expect("the second row's ↑")
        .click();
    h.step();
    h.step();
    let ms = picture(&h, clip);
    assert!(matches!(ms[0].shape, MaskShape::Ellipse { .. }), "the order did not change");
}

/// Test 1280: the track window's Masks section; a track's masks are static and a curve is refused.
#[test]
fn t1280_the_track_window_has_its_masks_and_refuses_curves() {
    if crate::layout_tests::no_device() {
        return;
    }
    let (mut h, clip) = crate::layout_tests::harness_geom_ctl();
    let lane = h.state().model.clip(clip).unwrap().lane;
    let tid = h.state().model.project().track_at(kt_model::LaneKind::Video, lane).unwrap().id;
    h.state_mut().open_track_window(tid);
    h.step();
    h.step();
    assert_eq!(h.query_all_by_label(crate::icons::TIMER).count(), 0, "a track's mask offers a stopwatch");
    open_masks(&mut h);
    // the opened group grew the window's body: a person scrolls to its tools
    let r = h.get_by_label(crate::i18n::tr(crate::i18n::k::masks::RECT)).rect();
    wheel_down(&mut h, r.center() - egui::vec2(0.0, 120.0));
    h.get_by_label(crate::i18n::tr(crate::i18n::k::masks::RECT)).click();
    h.step();
    h.step();
    assert_eq!(
        h.state().mask_ctl.as_ref().map(|e| e.tool),
        Some(MaskTool::Rect),
        "the track window's Rectangle did not arm the tool"
    );
    // the window floats over the picture in the harness: close it, the tool stays armed
    h.state_mut().track_win = None;
    h.step();
    let owner = MaskOwner::Track(tid);
    let (a, b) = (at(&h, owner, (0.1, 0.1)), at(&h, owner, (0.5, 0.9)));
    drag(&mut h, a, b, egui::Modifiers::NONE);
    let t = h.state().model.project().track(tid).unwrap().masks.clone();
    assert_eq!(t.len(), 1, "the track has no mask");
    let mut keyed = t.clone();
    kt_model::set_key(&mut keyed[0].auto, "feather", kt_time::Tick(0), 3.0, kt_model::SegShape::Linear);
    let r = h.state_mut().model.apply(Command::SetTrackMasks { id: tid, masks: keyed });
    assert!(r.is_err(), "a curve on a track mask was accepted");
    assert_eq!(h.state().model.project().track(tid).unwrap().masks, t, "the refusal touched the model");
}

/// Test 1283: the mask texts exist in all five catalogs (their glyphs — t100).
#[test]
fn t1283_mask_texts_are_in_every_catalog() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("i18n");
    let keys_of = |lang: &str| -> Vec<String> {
        let text = std::fs::read_to_string(dir.join(format!("{lang}.toml"))).unwrap();
        let mut on = false;
        let mut out = Vec::new();
        for l in text.lines() {
            if l.starts_with('[') {
                on = l.trim() == "[masks]";
                continue;
            }
            if on && let Some((k, v)) = l.split_once(" = ") {
                assert!(v.trim().len() > 2, "{lang}: masks.{k} is empty");
                out.push(k.trim().to_string());
            }
        }
        out
    };
    let en = keys_of("en");
    assert!(en.len() > 40, "the masks section is missing");
    for lang in ["ru", "es", "zh-Hans", "ar"] {
        assert_eq!(keys_of(lang), en, "{lang}: the masks section differs from English");
    }
}

/// Test t2456 (class-walk-revision): every Backspace a slow frame reads takes a pen point — the
/// pen read one press a frame (test-hygiene D2's mechanism, missed here), so two Backspaces read
/// together took one point.
///
/// - **PATH** the picture's menu → Mask → Pen → three clicks on the picture → Backspace twice
///   quickly on a busy machine → one point is left
#[test]
fn t2456_backspaces_read_in_one_frame_each_take_a_pen_point() {
    if crate::layout_tests::no_device() {
        return;
    }
    let (mut h, clip) = crate::layout_tests::harness_geom_ctl();
    let owner = MaskOwner::Picture(clip);
    preview_menu(&mut h, crate::i18n::tr(crate::i18n::k::masks::PEN));
    let n = egui::Modifiers::NONE;
    for p in [(0.3, 0.3), (0.7, 0.3), (0.7, 0.7)] {
        let s = at(&h, owner, p);
        click_at(&mut h, s, n);
    }
    assert_eq!(h.state().mask_ctl.as_ref().map(|e| e.pen.len()), Some(3), "scene: three pen points");
    for _ in 0..2 {
        for pressed in [true, false] {
            h.input_mut().events.push(egui::Event::Key { key: egui::Key::Backspace, physical_key: None, pressed, repeat: false, modifiers: n });
        }
    }
    h.step();
    assert_eq!(h.state().mask_ctl.as_ref().map(|e| e.pen.len()), Some(1), "two Backspaces in one frame took one point");
}

/// Test t4230 (preview-canvas-and-gizmos D2, A26: "Outlines"): with the preview zoomed out, a rectangle drawn from the
/// grey pasteboard across the picture's edge keeps its numbers past the frame; a path's vertex outside the canvas
/// is dragged there; a title's frame is dragged on the grey and at 400 %, its position following the same numbers
/// as at Fit, laid out at Fit's size.
#[test]
fn t4230_a_mask_and_a_title_are_edited_outside_the_canvas() {
    if crate::layout_tests::no_device() {
        return;
    }
    use crate::viewer::{Viewer2d, Zoom};
    let (mut h, clip) = crate::layout_tests::harness_geom_ctl();
    let owner = MaskOwner::Picture(clip);
    h.state_mut().viewer2d = Viewer2d::at(Zoom::Pct(25));
    h.step();
    h.step();
    let (rect, img) = (h.state().preview_rect, h.state().preview_img_rect);
    assert!(rect.contains_rect(img.expand(20.0)), "scene: at 25 % the canvas has a pasteboard around it: {img:?} in {rect:?}");
    // a rectangle from the grey into the picture
    h.state_mut().arm_mask_tool(owner, MaskTool::Rect);
    h.step();
    let depth = h.state().model.undo_depth();
    let (a, b) = (egui::pos2(img.left() - 15.0, img.center().y - 10.0), at(&h, owner, (0.4, 0.7)));
    drag(&mut h, a, b, egui::Modifiers::NONE);
    let ms = picture(&h, clip);
    assert_eq!(ms.len(), 1, "a drag starting on the pasteboard drew no mask");
    let MaskShape::Rect { cx, w, .. } = ms[0].shape else { panic!("not a rectangle: {:?}", ms[0].shape) };
    assert!(cx - w / 2.0 < -0.02, "the box's left edge is not past the frame where it was drawn: cx {cx}, w {w}");
    assert_eq!(h.state().model.undo_depth(), depth + 1, "the drawing is one history step");
    // a path's vertex outside the canvas
    let m = Mask::new(
        2,
        "Mask 2",
        MaskShape::Path { verts: vec![Vertex::corner(0, 0.3, 0.3), Vertex::corner(1, 1.15, 0.4), Vertex::corner(2, 0.5, 0.7)] },
    );
    let mut em = h.state().model.clip(clip).unwrap().masks.clone();
    em.picture = vec![m];
    h.state_mut().model.apply(Command::SetMasks { id: clip, masks: em }).unwrap();
    h.state_mut().edit_mask(owner, Some(2));
    h.step();
    let from = at(&h, owner, (1.15, 0.4));
    assert!(rect.contains(from) && !img.contains(from), "scene: the vertex stands on the pasteboard: {from:?}");
    let to = at(&h, owner, (1.2, 0.5));
    drag(&mut h, from, to, egui::Modifiers::NONE);
    let ms = picture(&h, clip);
    let MaskShape::Path { verts } = &ms[0].shape else { panic!("not a path") };
    assert!((verts[1].x - 1.2).abs() < 0.03 && (verts[1].y - 0.5).abs() < 0.03, "the vertex outside the canvas did not follow: {:?}", verts[1]);
    key(&mut h, egui::Key::Escape);
    key(&mut h, egui::Key::Escape);

    // a title: half its block outside the canvas, dragged on the grey, then at 400 %
    use kt_model::GeneratorKind;
    let (mut h, _g) = crate::layout_tests::harness_three_clips_dt(Some(0.02));
    h.state_mut().create_generator(GeneratorKind::default_text());
    h.step();
    let (_id, clip) = crate::layout_tests::made_generator(&h);
    let gesture = h.state().fx_editors[0].gesture;
    let mut kind = crate::layout_tests::gen_of(&h, clip);
    if let GeneratorKind::Text { text, size, pos_x, .. } = &mut kind {
        *text = "EDGE".into();
        *size = 0.2;
        *pos_x = 0.98;
    }
    assert!(h.state_mut().apply_coalesced(Command::SetClipGen { id: clip, kind: Some(kind) }, gesture));
    let pos = |h: &Harness<'_, KtApp>| match crate::layout_tests::gen_of(h, clip) {
        GeneratorKind::Text { pos_x, pos_y, .. } => (pos_x, pos_y),
        _ => unreachable!(),
    };
    for (z, dx) in [(Zoom::Pct(25), -30.0f32), (Zoom::Pct(400), -40.0)] {
        h.state_mut().viewer2d = Viewer2d::at(z);
        if z == Zoom::Pct(400) {
            // bring the title's place to the middle of the preview
            let (rect, img) = (h.state().preview_rect, h.state().preview_img_rect);
            let (x, y) = pos(&h);
            let want = img.min + img.size() * egui::vec2(x as f32, y as f32);
            h.state_mut().viewer2d.set_pan(rect.center() - want);
        }
        h.step();
        h.step();
        let img = h.state().preview_img_rect;
        let (x0, y0) = pos(&h);
        let c = img.min + img.size() * egui::vec2(x0 as f32, y0 as f32);
        h.drag_at(c);
        h.step();
        h.hover_at(c + egui::vec2(dx * 0.2, 0.0));
        h.step();
        h.hover_at(c + egui::vec2(dx, 0.0));
        h.step();
        h.drop_at(c + egui::vec2(dx, 0.0));
        h.step();
        let (x1, _) = pos(&h);
        let want = x0 + dx as f64 / img.width() as f64;
        assert!((x1 - want).abs() < 0.01, "{z:?}: the title moved to {x1}, the same numbers as at Fit give {want}");
    }
}

/// Test t3539 (magic-wand-mask D5): Mask › Magic wand from the preview menu; a click makes a wand with that seed, its
/// outline is drawn over the paused frame once the composite has it; dragging the ring widens the tolerance in one step;
/// Ctrl+click adds a subtract seed; Backspace drops it; undo takes the steps back one by one; Esc ends the tool.
/// - **PATH** right click on the picture → "Mask" → "Magic wand" → click on the picture → an outline, a seed with a ring →
///   drag the ring outward → "Tolerance" grows → Ctrl+click elsewhere → a subtract seed → Backspace → it goes → Ctrl+Z →
///   it is back → Esc → the tool ends
#[test]
fn t3539_the_wand_by_mouse() {
    if crate::layout_tests::no_device() {
        return;
    }
    let (mut h, clip) = crate::layout_tests::harness_geom_ctl();
    let owner = MaskOwner::Picture(clip);
    preview_menu(&mut h, crate::i18n::tr(crate::i18n::k::masks::WAND));
    assert_eq!(h.state().mask_ctl.as_ref().map(|e| e.tool), Some(MaskTool::Wand), "the menu did not arm the wand");
    let n = egui::Modifiers::NONE;
    let depth = h.state().model.undo_depth();
    let s = at(&h, owner, (0.4, 0.5));
    click_at(&mut h, s, n);
    let ms = picture(&h, clip);
    assert_eq!(ms.len(), 1, "the click made no wand");
    let MaskShape::Wand { seeds, tol, .. } = &ms[0].shape else { panic!("not a wand: {:?}", ms[0].shape) };
    assert_eq!(seeds.len(), 1);
    assert!((seeds[0].x - 0.4).abs() < 0.02 && (seeds[0].y - 0.5).abs() < 0.02, "the seed is not where it was clicked: {seeds:?}");
    assert_eq!(*tol, kt_model::WAND_TOL);
    assert_eq!(h.state().model.undo_depth(), depth + 1, "the click is one step");
    // the outline comes once the composite drew the wand
    let deadline = kt_time::test_deadline();
    let shape = picture(&h, clip)[0].shape.clone();
    loop {
        h.step();
        if kt_fx::wand::contours_shown(&shape).is_some_and(|c| !c.is_empty()) {
            break;
        }
        assert!(std::time::Instant::now() < deadline, "no outline of the wand over the paused frame");
    }
    // the ring: right of the seed at its radius (8 + 0.9·tol screen px); dragged outward, the tolerance grows; one step
    let ring = s + egui::vec2(8.0 + 0.9 * kt_model::WAND_TOL as f32, 0.0);
    let depth = h.state().model.undo_depth();
    drag(&mut h, ring, ring + egui::vec2(30.0, 0.0), n);
    let MaskShape::Wand { tol, .. } = picture(&h, clip)[0].shape.clone() else { unreachable!() };
    assert!(tol > kt_model::WAND_TOL + 20.0, "the ring did not widen the tolerance: {tol}");
    assert_eq!(h.state().model.undo_depth(), depth + 1, "the ring's drag is one step");
    // Ctrl+click: a subtract seed; Backspace drops it
    let c = at(&h, owner, (0.7, 0.3));
    click_at(&mut h, c, egui::Modifiers::CTRL);
    let MaskShape::Wand { seeds, .. } = picture(&h, clip)[0].shape.clone() else { unreachable!() };
    assert_eq!(seeds.iter().map(|s| s.sub).collect::<Vec<_>>(), vec![false, true], "Ctrl+click made no subtract seed");
    key(&mut h, egui::Key::Backspace);
    let MaskShape::Wand { seeds, .. } = picture(&h, clip)[0].shape.clone() else { unreachable!() };
    assert_eq!(seeds.len(), 1, "Backspace did not drop the last seed");
    key(&mut h, egui::Key::Backspace);
    assert!(matches!(&picture(&h, clip)[0].shape, MaskShape::Wand { seeds, .. } if seeds.len() == 1), "the last seed that adds went");
    h.state_mut().undo();
    h.step();
    let MaskShape::Wand { seeds, .. } = picture(&h, clip)[0].shape.clone() else { unreachable!() };
    assert_eq!(seeds.len(), 2, "undo did not bring the subtract seed back");
    key(&mut h, egui::Key::Escape);
    assert_ne!(h.state().mask_ctl.as_ref().map(|e| e.tool), Some(MaskTool::Wand), "Esc did not end the tool");
}

/// Test t4417 (canvas-view-and-pick D5, the class of arm-and-pick): with the wand armed, a press on the picture that
/// moves before its release gives the seed a click there gives; a drag kept nothing (a hand that moves a pixel or two
/// while clicking lost the pick).
/// - **PATH** the preview's menu → Wand → press on the picture, move a few pixels, release → the wand mask with its seed
///   at the press, one undo step
#[test]
fn t4417_a_wand_pressed_and_moved_still_seeds() {
    if crate::layout_tests::no_device() {
        return;
    }
    let (mut h, clip) = crate::layout_tests::harness_geom_ctl();
    let owner = MaskOwner::Picture(clip);
    preview_menu(&mut h, crate::i18n::tr(crate::i18n::k::masks::WAND));
    assert_eq!(h.state().mask_ctl.as_ref().map(|e| e.tool), Some(MaskTool::Wand), "scene guard: the wand is armed");
    let depth = h.state().model.undo_depth();
    let s = at(&h, owner, (0.4, 0.5));
    drag(&mut h, s, s + egui::vec2(9.0, 4.0), egui::Modifiers::NONE);
    let ms = picture(&h, clip);
    assert_eq!(ms.len(), 1, "a press that moved before its release made no wand");
    let MaskShape::Wand { seeds, .. } = &ms[0].shape else { panic!("not a wand: {:?}", ms[0].shape) };
    assert_eq!(seeds.len(), 1);
    assert!((seeds[0].x - 0.4).abs() < 0.02 && (seeds[0].y - 0.5).abs() < 0.02, "the seed is not at the press: {seeds:?}");
    assert_eq!(h.state().model.undo_depth(), depth + 1, "the seed is one step");
}

/// t4444 (canvas-view D3): a mask's vertex, as its handle is drawn, stays on its picture point at every frame of the preview's eased zoom about
/// it, the corner button reads the rounded percent, and Shift with the numpad's 0 (NumLock on: Insert) or the top row's
/// 0 brings the preview back to Fit.
/// - **PATH** draw a mask on the preview → turn Ctrl+wheel over its corner → the picture grows smoothly around
///   the corner, the corner handle stays on the same spot of the picture, the corner button reads the rounded percent →
///   press Shift and the numpad's 0 (NumLock on) → the picture eases back to Fit
#[test]
fn t4444_a_mask_vertex_stays_through_the_preview_s_ease() {
    use crate::viewer::Zoom;
    if crate::layout_tests::no_device() {
        return;
    }
    let (mut h, clip) = crate::layout_tests::harness_geom_ctl();
    with_path(&mut h, clip);
    h.step();
    let probe = |tag: &str| crate::widgets::field_probe::rect_of(tag);
    // the path's first point as its handle is DRAWN (an overlay a frame behind the picture would miss its point)
    let vertex = |_: &Harness<'_, KtApp>| probe("mask.v.0").expect("a drawn vertex").center();
    let v0 = vertex(&h);
    let pic = probe("mask.picture").expect("the picture");
    let u = (v0 - pic.min) / pic.size();
    h.hover_at(v0);
    h.step();
    h.event(egui::Event::MouseWheel {
        unit: egui::MouseWheelUnit::Line,
        delta: egui::vec2(0.0, 2.0),
        modifiers: egui::Modifiers::CTRL,
        phase: egui::TouchPhase::Move,
    });
    let deadline = kt_time::test_deadline();
    let mut frames = 0;
    loop {
        assert!(std::time::Instant::now() < deadline, "the preview's ease never ended");
        h.step();
        frames += 1;
        let pic = probe("mask.picture").expect("the picture");
        let v = vertex(&h);
        let want = pic.min + u * pic.size();
        assert!(v.distance(want) < 0.5, "frame {frames}: the vertex left its picture point: {v:?} vs {want:?}");
        assert!(v.distance(v0) < 1.0, "frame {frames}: the vertex left the pointer: {v:?} vs {v0:?}");
        if !crate::layout_tests::asks_frame(&h) {
            break;
        }
    }
    assert!(frames > 1, "the zoom jumped in one frame");
    let Zoom::Pct(pct) = h.state().viewer2d.zoom() else { panic!("Ctrl+wheel did not zoom the preview") };
    let label = format!("{pct} %");
    assert!(h.query_by_label_contains(&label).is_some(), "the corner button does not read {label}");
    // Shift and the top row's 0 fit it too
    for pressed in [true, false] {
        h.event(egui::Event::Key { key: egui::Key::Num0, physical_key: Some(egui::Key::Num0), pressed, repeat: false, modifiers: egui::Modifiers::SHIFT });
    }
    crate::layout_tests::settle_view(&mut h);
    assert_eq!(h.state().viewer2d.zoom(), Zoom::Fit, "Shift+0 did not fit the preview");
}

/// A red disc standing in the middle of a textured wall until the material tick `gone`, then only the wall: the follow
/// pass's source in t4625 (the host's opener is the test's, as in kt-engine's t4622). It names itself as the player's
/// source of the same path does (its info and identity), as the program's opener opens that very file: the plan and
/// the pass key one path.
struct GoneDisc {
    info: kt_media::MediaInfo,
    ident: Option<kt_media::SourceIdent>,
    gone: i64,
}

impl kt_media::MediaSource for GoneDisc {
    fn info(&self) -> &kt_media::MediaInfo {
        &self.info
    }
    fn identity(&self) -> Option<kt_media::SourceIdent> {
        self.ident
    }
    fn read_audio_burst(&mut self, idx: i64) -> Result<kt_media::AudioBurst, kt_media::MediaError> {
        Ok(kt_media::AudioBurst::silence(idx))
    }
    fn read_video_frame(&mut self, pts: kt_time::Tick, q: Option<kt_media::Quality>) -> Result<kt_media::VideoFrame, kt_media::MediaError> {
        let q = q.unwrap_or(kt_media::Quality::new(self.info.width, self.info.height));
        let (cx, cy, r) = (q.width as f64 / 2.0, q.height as f64 / 2.0, q.height as f64 / 8.0);
        let mut rgba = vec![0u8; (q.width * q.height * 4) as usize];
        for y in 0..q.height {
            for x in 0..q.width {
                let (fx, fy) = (x as f64 + 0.5, y as f64 + 0.5);
                let c = if pts.0 < self.gone && (fx - cx).powi(2) + (fy - cy).powi(2) <= r * r {
                    [220, 30, 30]
                } else {
                    let cell = (x / 4).wrapping_mul(0x9E37_79B1) ^ (y / 4).wrapping_mul(0x85EB_CA77);
                    let g = 80 + (cell.wrapping_mul(0xC2B2_AE3D) >> 26) as u8;
                    [g, g, g]
                };
                let i = ((y * q.width + x) * 4) as usize;
                rgba[i..i + 4].copy_from_slice(&[c[0], c[1], c[2], 255]);
            }
        }
        Ok(kt_media::VideoFrame::rgba8(pts, q.width, q.height, rgba.into_boxed_slice(), false))
    }
    fn keyframe_before(&self, pts: kt_time::Tick) -> Option<kt_time::Tick> {
        Some(kt_time::Tick(pts.0.max(0)))
    }
}

/// The disc of `GoneDisc` hidden over MATERIAL-tick ranges and back after each — an occlusion: the follow
/// loses the seed over the range and re-finds it when the object comes out (wand-rework D2), so the span
/// carries MORE than one lost run. Names itself as the file's opener does (t4625).
struct HidingDisc {
    info: kt_media::MediaInfo,
    ident: Option<kt_media::SourceIdent>,
    hide: Vec<(i64, i64)>,
}

impl kt_media::MediaSource for HidingDisc {
    fn info(&self) -> &kt_media::MediaInfo {
        &self.info
    }
    fn identity(&self) -> Option<kt_media::SourceIdent> {
        self.ident
    }
    fn read_audio_burst(&mut self, idx: i64) -> Result<kt_media::AudioBurst, kt_media::MediaError> {
        Ok(kt_media::AudioBurst::silence(idx))
    }
    fn read_video_frame(&mut self, pts: kt_time::Tick, q: Option<kt_media::Quality>) -> Result<kt_media::VideoFrame, kt_media::MediaError> {
        let q = q.unwrap_or(kt_media::Quality::new(self.info.width, self.info.height));
        let (cx, cy, r) = (q.width as f64 / 2.0, q.height as f64 / 2.0, q.height as f64 / 8.0);
        let hidden = self.hide.iter().any(|(a, b)| pts.0 >= *a && pts.0 < *b);
        let mut rgba = vec![0u8; (q.width * q.height * 4) as usize];
        for y in 0..q.height {
            for x in 0..q.width {
                let (fx, fy) = (x as f64 + 0.5, y as f64 + 0.5);
                let c = if !hidden && (fx - cx).powi(2) + (fy - cy).powi(2) <= r * r {
                    [220, 30, 30]
                } else {
                    let cell = (x / 4).wrapping_mul(0x9E37_79B1) ^ (y / 4).wrapping_mul(0x85EB_CA77);
                    let g = 80 + (cell.wrapping_mul(0xC2B2_AE3D) >> 26) as u8;
                    [g, g, g]
                };
                let i = ((y * q.width + x) * 4) as usize;
                rgba[i..i + 4].copy_from_slice(&[c[0], c[1], c[2], 255]);
            }
        }
        Ok(kt_media::VideoFrame::rgba8(pts, q.width, q.height, rgba.into_boxed_slice(), false))
    }
    fn keyframe_before(&self, pts: kt_time::Tick) -> Option<kt_time::Tick> {
        Some(kt_time::Tick(pts.0.max(0)))
    }
}

/// The disc of `GoneDisc` that leaves at `gone` AND a source that gives no frame from `fail` on — a tracking
/// loss on T1 and a stop on T2 in one wand (wand-rework D8's mixed case, task 1.5's app half).
struct CutGoneDisc {
    info: kt_media::MediaInfo,
    ident: Option<kt_media::SourceIdent>,
    gone: i64,
    fail: i64,
}

impl kt_media::MediaSource for CutGoneDisc {
    fn info(&self) -> &kt_media::MediaInfo {
        &self.info
    }
    fn identity(&self) -> Option<kt_media::SourceIdent> {
        self.ident
    }
    fn read_audio_burst(&mut self, idx: i64) -> Result<kt_media::AudioBurst, kt_media::MediaError> {
        Ok(kt_media::AudioBurst::silence(idx))
    }
    fn read_video_frame(&mut self, pts: kt_time::Tick, q: Option<kt_media::Quality>) -> Result<kt_media::VideoFrame, kt_media::MediaError> {
        if pts.0 >= self.fail {
            return Err(kt_media::MediaError::Decode("cut".into()));
        }
        let q = q.unwrap_or(kt_media::Quality::new(self.info.width, self.info.height));
        let (cx, cy, r) = (q.width as f64 / 2.0, q.height as f64 / 2.0, q.height as f64 / 8.0);
        let mut rgba = vec![0u8; (q.width * q.height * 4) as usize];
        for y in 0..q.height {
            for x in 0..q.width {
                let (fx, fy) = (x as f64 + 0.5, y as f64 + 0.5);
                let c = if pts.0 < self.gone && (fx - cx).powi(2) + (fy - cy).powi(2) <= r * r {
                    [220, 30, 30]
                } else {
                    let cell = (x / 4).wrapping_mul(0x9E37_79B1) ^ (y / 4).wrapping_mul(0x85EB_CA77);
                    let g = 80 + (cell.wrapping_mul(0xC2B2_AE3D) >> 26) as u8;
                    [g, g, g]
                };
                let i = ((y * q.width + x) * 4) as usize;
                rgba[i..i + 4].copy_from_slice(&[c[0], c[1], c[2], 255]);
            }
        }
        Ok(kt_media::VideoFrame::rgba8(pts, q.width, q.height, rgba.into_boxed_slice(), false))
    }
    fn keyframe_before(&self, pts: kt_time::Tick) -> Option<kt_time::Tick> {
        Some(kt_time::Tick(pts.0.max(0)))
    }
}

/// Test t4817 (wand-follow D10's 4.1, the owner's C33): the row's reserved place names the state —
/// a stopped span's row says "Stopped at …" in the error style and the click goes to the cut's
/// frame; a track's wand's switch is greyed and its line says "Stands still"; a wand the pass does
/// not follow says "Not followed" beside its greyed switch; the reserved width is measured once.
#[test]
fn t4817_the_row_names_the_wand_s_state() {
    if crate::layout_tests::no_device() {
        return;
    }
    let (mut h, scene) = crate::mask_tests::wands_scene(Some(5));
    let step = h.state().player.video_grid().frame_step();
    // a stopped span: the pass gives the forward spans up, and the row says where it stopped
    let deadline = kt_time::test_deadline();
    let st = loop {
        h.step();
        let st = h.state().player.wand_follow().mask_state((scene.clip, None, scene.mask));
        if let Some(st) = st.filter(|s| s.given_up) {
            break st;
        }
        assert!(std::time::Instant::now() < deadline, "the pass never said the span is stopped: {st:?}");
    };
    let lost = st.stopped_at.expect("the stopped span says where it stopped (wand-rework D8's split)");
    h.state_mut().fx_editors.clear();
    h.state_mut().open_fx_editor(scene.clip);
    if let Some(ed) = h.state_mut().fx_editors.first_mut() {
        ed.selected.insert(scene.clip, crate::widgets::ChainSel::Lead);
    }
    for _ in 0..4 {
        h.step();
    }
    let r = h.get_by_label(crate::i18n::tr(crate::i18n::k::masks::MODE_SUBTRACT)).rect();
    wheel_down(&mut h, r.center() - egui::vec2(0.0, 120.0));
    let said = crate::tf!(
        crate::i18n::k::masks::FOLLOW_STOPPED,
        crate::util::format_timecode(lost, h.state().model.project().settings.fps)
    );
    // W-1 (the review of `29b4d02d`): a stopped span's row says Stopped at, NOT Lost at — two red lines with one
    // time are the design's one line broken
    let lost_said = crate::tf!(
        crate::i18n::k::masks::FOLLOW_LOST,
        crate::util::format_timecode(lost, h.state().model.project().settings.fps)
    );
    assert!(
        h.query_by_label(&lost_said).is_none(),
        "a stopped span's row also says \"{lost_said}\""
    );
    h.get_by_label(&said).click();
    h.step();
    h.step();
    let now = h.state().player.transport.playhead();
    assert!((now.0 - lost.0).abs() < step / 2, "the stopped mark's click did not go to the cut's frame: {now:?}, stopped at {lost:?}");

    // a track's wand: the switch greyed and the line "Stands still" standing in the row
    h.state_mut().fx_editors.clear();
    h.step();
    let tid = h
        .state()
        .model
        .project()
        .track_at(kt_model::LaneKind::Video, h.state().model.clip(scene.clip).unwrap().lane)
        .unwrap()
        .id;
    h.state_mut().open_track_window(tid);
    for _ in 0..6 {
        h.step();
    }
    let r = h.get_by_label(crate::i18n::tr(crate::i18n::k::masks::RECT)).rect();
    wheel_down(&mut h, r.center() - egui::vec2(0.0, 120.0));
    crate::widgets::field_probe::rect_of("masks.row.0.follow").expect("the track's wand row has its switch");
    let follow = crate::i18n::tr(crate::i18n::k::masks::FOLLOW);
    assert!(egui_kittest::kittest::NodeT::accesskit_node(&h.get_by_label(follow)).is_disabled(), "the track's switch is not greyed");
    let line = crate::widgets::field_probe::rect_of("masks.row.0.track_line").expect("the track's wand row has its standing line");
    assert!(
        h.query_by_label(crate::i18n::tr(crate::i18n::k::masks::FOLLOW_TRACK_LINE)).is_some(),
        "the track's row does not say it stands still"
    );
    // the standing line is SENSED (W-3): the hover on the state's words says the sentence, as the whole row does
    h.hover_at(line.center());
    h.step();
    h.step();
    let said = &h.state().status_line_shown.0;
    assert_eq!(said, crate::i18n::tr(crate::i18n::k::masks::FOLLOW_TRACK_STILL), "the standing line is not sensed");
    h.state_mut().track_win = None;
    h.step();

    // a wand the pass does not follow: "Not followed" beside the greyed switch
    let opener: kt_engine::wand_follow::Open = std::sync::Arc::new(|p| {
        let named = kt_media::factory::open_pseudo(p)?.ok()?;
        Some(named)
    });
    h.state().player.wand_follow().set_config(Some(kt_engine::wand_follow::Config {
        open: opener,
        root: None,
        executor: None,
    }));
    let key_at = h.state().mask_curve_at(MaskOwner::Picture(scene.clip));
    let mut masks = h.state().model.clip(scene.inst).unwrap().masks.clone();
    let mut keyed = masks.picture[0].clone();
    let (x, y) = {
        let MaskShape::Wand { seeds, .. } = &keyed.shape else { unreachable!() };
        (seeds[0].x, seeds[0].y)
    };
    for (row, v) in [("s0.x", x), ("s0.y", y)] {
        kt_model::set_key(&mut keyed.auto, row, kt_time::Tick(key_at.0 + 2 * step), v, kt_model::SegShape::default());
    }
    masks.picture = vec![keyed];
    assert!(h.state_mut().apply(Command::SetMasks { id: scene.inst, masks }), "the instance took the second key");
    let deadline = kt_time::test_deadline();
    while h.state().player.wand_follow().mask_state((scene.inst, None, scene.mask)).and_then(|s| s.unfollowed).is_none() {
        h.step();
        assert!(std::time::Instant::now() < deadline, "the pass never said the instance's wand is not followed");
    }
    h.state_mut().open_fx_editor(scene.inst);
    if let Some(ed) = h.state_mut().fx_editors.first_mut() {
        ed.selected.insert(scene.inst, crate::widgets::ChainSel::Lead);
    }
    for _ in 0..4 {
        h.step();
    }
    let r = h.get_by_label(crate::i18n::tr(crate::i18n::k::masks::MODE_SUBTRACT)).rect();
    wheel_down(&mut h, r.center() - egui::vec2(0.0, 120.0));
    let not_followed = crate::i18n::tr(crate::i18n::k::masks::FOLLOW_NOT_FOLLOWED);
    assert!(h.query_by_label(&not_followed).is_some(), "the row does not say \"{not_followed}\"");
    let _sw = crate::widgets::field_probe::rect_of("masks.row.0.follow").expect("the instance's row has its switch");
    assert!(egui_kittest::kittest::NodeT::accesskit_node(&h.get_by_label(follow)).is_disabled(), "the switch is not greyed without an executor");
}

/// The disc of `GoneDisc`, slow on its first reads: the pass lays with a real wait, so a frame whose
/// path is unknown holds the scrim while the words on it are read (t4818). The reads are counted —
/// the wait ends after `left` reads, and the pass lays the rest fast.
struct SlowDisc {
    inner: Box<dyn kt_media::MediaSource>,
    left: std::sync::atomic::AtomicU32,
}

impl kt_media::MediaSource for SlowDisc {
    fn info(&self) -> &kt_media::MediaInfo {
        self.inner.info()
    }
    fn identity(&self) -> Option<kt_media::SourceIdent> {
        self.inner.identity()
    }
    fn read_audio_burst(&mut self, idx: i64) -> Result<kt_media::AudioBurst, kt_media::MediaError> {
        self.inner.read_audio_burst(idx)
    }
    fn read_video_frame(&mut self, pts: kt_time::Tick, q: Option<kt_media::Quality>) -> Result<kt_media::VideoFrame, kt_media::MediaError> {
        if self.left.load(std::sync::atomic::Ordering::Acquire) > 0 {
            self.left.fetch_sub(1, std::sync::atomic::Ordering::AcqRel);
            std::thread::sleep(Duration::from_millis(250));
        }
        self.inner.read_video_frame(pts, q)
    }
    fn keyframe_before(&self, pts: kt_time::Tick) -> Option<kt_time::Tick> {
        self.inner.keyframe_before(pts)
    }
}

/// Test t4818 (wand-follow D10's 4.2, K2): a frame that waits for a following wand's path says what it
/// waits for where Loading is written — "Loading… — tracking the wand's region: N %", AFTER the sound
/// device's wait and the catch-up, whose words keep their places; nothing of it once the picture came.
/// The state-setting of the catch-up and of the device's wait is t2415's and t3673's documented form;
/// the wand's tracking state is the scene's own (the pass is really laying, slowed by `SlowDisc`).
/// - **PATH** make a wand on the disc, the playhead a frame past its key → while the pass lays: the
///   scrim reads the wand's words, not plain "Loading…" → with a catch-up live: the catch-up's words,
///   not the wand's → with the device standing in its open: the device's words → the pass laid: the
///   picture, no scrim at all
#[test]
fn t4818_loading_names_the_wand_s_wait_where_loading_is() {
    if crate::layout_tests::no_device() {
        return;
    }
    let (mut h, clip) = crate::layout_tests::harness_geom_ctl_file();
    let owner = MaskOwner::Picture(clip);
    let c = h.state().model.clip(clip).cloned().expect("event");
    let step = h.state().player.video_grid().frame_step();
    let key_at = h.state().mask_curve_at(owner);
    // the wand's source: the wall-and-disc pattern, its first four reads 250 ms each — the pass is
    // laying while the test reads the words
    let opener: kt_engine::wand_follow::Open = std::sync::Arc::new(|p| {
        let named = kt_media::factory::open_pseudo(p)?.ok()?;
        Some(Box::new(SlowDisc {
            inner: named,
            left: std::sync::atomic::AtomicU32::new(4),
        }) as Box<dyn kt_media::MediaSource>)
    });
    h.state().player.wand_follow().set_config(Some(kt_engine::wand_follow::Config {
        open: opener,
        root: None,
        executor: Some(std::sync::Arc::new(kt_gpu::wand_engine)),
    }));
    // the wand on the disc, keyed at the cursor's frame — the person's gesture
    preview_menu(&mut h, crate::i18n::tr(crate::i18n::k::masks::WAND));
    let s = at(&h, owner, (0.5, 0.5));
    click_at(&mut h, s, egui::Modifiers::NONE);
    let wand = picture(&h, clip)[0].clone();
    let MaskShape::Wand { seeds, .. } = &wand.shape else { unreachable!() };
    assert!(seeds.iter().all(|s| s.follow), "scene guard: the wand follows");
    // the frame the test reads: two frames past the key — the key's own frame is complete from the
    // key alone (wand-follow D3), a frame past it waits for the path. The event holds it (a scene guard)
    let at = kt_time::Tick(key_at.0 + 2 * step);
    assert!(c.start.0 <= at.0 && at.0 < (c.start + c.duration).0, "scene guard: the frame is inside the event");
    h.state_mut().player.seek(at);
    let texts = |h: &Harness<'static, KtApp>| crate::reach_tests::painted_texts(h);
    let prefix = crate::i18n::tr(crate::i18n::k::preview::WAND_TRACKING)
        .split("{0}")
        .next()
        .unwrap()
        .to_string();
    let loading = crate::i18n::tr(crate::i18n::k::perf::LOADING).to_string();
    let catching = crate::tf!(crate::i18n::k::perf::LOADING_CATCHING_UP, 5);
    let device = crate::i18n::tr(crate::i18n::k::perf::WAITING_SOUND_DEVICE).to_string();
    // while the pass lays: the scrim names the wand's wait
    let deadline = kt_time::test_deadline();
    let mut wand_said = false;
    while std::time::Instant::now() < deadline {
        h.step();
        if texts(&h).iter().any(|t| t.src.starts_with(&prefix)) {
            wand_said = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(120));
    }
    assert!(wand_said, "the scrim never said the wand's wait");
    assert!(
        !texts(&h).iter().any(|t| t.src == loading),
        "plain Loading stood beside the wand's words: one text in Loading's place"
    );
    // the causes before it keep theirs: a catch-up live — its words, not the wand's
    h.state_mut().preview_catching_up = 5;
    h.step();
    assert!(
        texts(&h).iter().any(|t| t.src == catching),
        "the catch-up's words did not stand while it was live"
    );
    assert!(
        !texts(&h).iter().any(|t| t.src.starts_with(&prefix)),
        "the wand's words took the catch-up's place"
    );
    h.state_mut().preview_catching_up = 0;
    // the device's wait — its words first (t3673's form: a PLAY whose device stands in its open;
    // the frame recomputes the wait from the play and the device each frame)
    let ord = std::sync::atomic::Ordering::Release;
    h.state().player.transport.set_playing(true);
    h.state().player.shared.device_waiting.store(true, ord);
    h.state_mut().device_wait_since = Some(std::time::Instant::now() - std::time::Duration::from_secs(3));
    h.step();
    assert!(
        texts(&h).iter().any(|t| t.src == device),
        "the device's words did not stand while it waited"
    );
    assert!(
        !texts(&h).iter().any(|t| t.src.starts_with(&prefix)),
        "the wand's words took the device's place"
    );
    h.state().player.shared.device_waiting.store(false, ord);
    h.state().player.transport.set_playing(false);
    h.state_mut().device_wait_since = None;
    // laid: the picture comes, and nothing of the wait stands at all
    let deadline = kt_time::test_deadline();
    while h
        .state()
        .player
        .wand_follow()
        .mask_state((clip, None, wand.id))
        .is_none_or(|s| !s.laid)
    {
        h.step();
        assert!(std::time::Instant::now() < deadline, "the pass never laid the wand");
    }
    let deadline = kt_time::test_deadline();
    loop {
        // draw until a frame lands no composite and no ask (t2415's read-only-then)
        let before = h.state().composites;
        h.step();
        if h.state().composites == before && h.state().preview_asked.is_none() {
            break;
        }
        assert!(std::time::Instant::now() < deadline, "the preview never stood still");
    }
    assert!(
        !texts(&h).iter().any(|t| t.src.starts_with(&prefix) || t.src == loading),
        "a word of the wait stood after the picture came"
    );
}

/// Test t4819 (wand-follow D10's 4.4, the owner's C33): the picture's corner line — at the lower left, the frame
/// save's chip's place and style. Past the loss it stands in the error colour with the whole sentence; before the
/// loss no line; a click on it goes to the run's start; with a running frame save BOTH stand, the wand's above the
/// save's chip; the line is cut to the picture's width and whole on hover (the hover holds the line's own text);
/// the detached preview carries it as the chip does. The refusal's sentence on the line is t4821's case of the same
/// walk; the rest of it is t4824's.
/// - **PATH** play past the loss → the red line at the picture's lower corner → hover it: the status line repeats
///   the sentence → click it: the playhead at the run's start → step back before the loss: no line → "Save frame as
///   image": the chip and the line above it
#[test]
fn t4819_the_corner_line_names_the_state_on_the_frame() {
    if crate::layout_tests::no_device() {
        return;
    }
    let (mut h, clip) = crate::layout_tests::harness_geom_ctl_file();
    let owner = MaskOwner::Picture(clip);
    let step = h.state().player.video_grid().frame_step();
    let key_at = h.state().mask_curve_at(owner);
    let gone = key_at.0 + 5 * step;
    let opener: kt_engine::wand_follow::Open = std::sync::Arc::new(move |p| {
        let named = kt_media::factory::open_pseudo(p)?.ok()?;
        Some(Box::new(GoneDisc { info: named.info().clone(), ident: named.identity(), gone }) as Box<dyn kt_media::MediaSource>)
    });
    h.state().player.wand_follow().set_config(Some(kt_engine::wand_follow::Config {
        open: opener,
        root: None,
        executor: Some(std::sync::Arc::new(kt_gpu::wand_engine)),
    }));
    preview_menu(&mut h, crate::i18n::tr(crate::i18n::k::masks::WAND));
    let s = at(&h, owner, (0.5, 0.5));
    click_at(&mut h, s, egui::Modifiers::NONE);
    let wand = picture(&h, clip)[0].clone();
    // laid, with the loss published: the walk reads the map, not the row
    let deadline = kt_time::test_deadline();
    let st = loop {
        h.step();
        let st = h.state().player.wand_follow().mask_state((clip, None, wand.id));
        if let Some(st) = st.filter(|s| s.laid) {
            break st;
        }
        assert!(std::time::Instant::now() < deadline, "the pass never laid the wand: {st:?}");
    };
    let lost = st.lost_at.expect("scene guard: the disc's loss is published");
    let shown = |h: &Harness<'static, KtApp>| h.state().preview_img_rect;
    let texts = |h: &Harness<'static, KtApp>| crate::reach_tests::painted_texts(h);
    let settle = |h: &mut Harness<'static, KtApp>| {
        let deadline = kt_time::test_deadline();
        loop {
            let before = h.state().composites;
            h.step();
            if h.state().composites == before && h.state().preview_asked.is_none() {
                return;
            }
            assert!(std::time::Instant::now() < deadline, "the preview never stood still");
        }
    };
    // past the loss: the line at the picture's lower left, in the error colour
    h.state_mut().player.seek(kt_time::Tick(lost.0 + 2 * step));
    settle(&mut h);
    let line = crate::widgets::field_probe::rect_of("preview.wand_state").expect("the corner line stands past the loss");
    assert!(
        shown(&h).contains(line.left_bottom()) && line.bottom() > shown(&h).bottom() - 40.0,
        "the line stands at the picture's lower left: {line:?} in {:?}",
        shown(&h)
    );
    let sentence = crate::tf!(
        crate::i18n::k::preview::WAND_LOST,
        crate::util::format_timecode(lost, h.state().model.project().settings.fps)
    );
    assert!(
        texts(&h).iter().any(|t| t.src == sentence),
        "the line carries the whole sentence"
    );
    // the hover: the status line repeats the sentence
    h.hover_at(line.center());
    h.step();
    h.step();
    assert_eq!(h.state().status_line_shown.0, sentence, "the hover does not repeat the sentence");
    // the click goes to the run's start
    click_at(&mut h, line.center(), egui::Modifiers::NONE);
    h.step();
    h.step();
    let now = h.state().player.transport.playhead();
    assert!((now.0 - lost.0).abs() < step / 2, "the line's click went to {now:?}, the loss is at {lost:?}");
    // before the loss: no line (the probe map cleared: it holds what frames noted since clear_seen)
    h.state_mut().player.seek(kt_time::Tick(lost.0 - 2 * step));
    crate::widgets::field_probe::clear_seen();
    settle(&mut h);
    assert!(
        crate::widgets::field_probe::rect_of("preview.wand_state").is_none(),
        "a frame before the loss carries a line"
    );
    // with a running frame save BOTH stand, the wand's above the save's chip
    h.state_mut().player.seek(kt_time::Tick(lost.0 + 2 * step));
    crate::widgets::field_probe::clear_seen();
    settle(&mut h);
    let pick = std::env::temp_dir().join(format!("kt-t4819-{}.png", std::process::id()));
    let _ = std::fs::remove_file(&pick);
    h.state_mut().frame_save.test_pick = Some(pick.clone());
    h.state_mut().save_frame(crate::save_frame::FrameSize::Full);
    h.step();
    let chip = crate::widgets::field_probe::rect_of("frame.saving").expect("the save's chip stands while the job runs");
    let line = crate::widgets::field_probe::rect_of("preview.wand_state").expect("the line stands beside the chip");
    assert!(line.top() < chip.top(), "the wand's line is not above the save's chip: {line:?} over {chip:?}");
    let _ = std::fs::remove_file(&pick);
    // the detached preview carries it as the chip does (the same `draw_preview` body)
    h.state_mut().preview_detached = true;
    crate::widgets::field_probe::clear_seen();
    settle(&mut h);
    assert!(
        crate::widgets::field_probe::rect_of("preview.wand_state").is_some(),
        "the detached preview has no corner line"
    );
    h.state_mut().preview_detached = false;
    settle(&mut h);
}

/// The preview stood still: the composites stopped and nothing is asked (t4819's settle, shared by the
/// shown-walk tests t5440–t5443).
fn settle_preview(h: &mut Harness<'static, KtApp>) {
    let deadline = kt_time::test_deadline();
    loop {
        let before = h.state().composites;
        h.step();
        if h.state().composites == before && h.state().preview_asked.is_none() {
            return;
        }
        assert!(std::time::Instant::now() < deadline, "the preview never stood still");
    }
}

/// The scene's file wand laid again after a model edit, its loss published: the pass re-lays on the new
/// build and the loss comes back (the opener of `wands_scene` stays).
fn scene_loss(h: &mut Harness<'static, KtApp>, scene: &WandsScene) -> kt_time::Tick {
    let deadline = kt_time::test_deadline();
    loop {
        h.step();
        let st = h.state().player.wand_follow().mask_state((scene.clip, None, scene.mask));
        if let Some(lost) = st.filter(|s| s.laid).and_then(|s| s.lost_at) {
            return lost;
        }
        assert!(std::time::Instant::now() < deadline, "the pass never laid the wand again: {st:?}");
    }
}

/// The video track's props set through the model's own door (`SetTrackProps`), so the revision, the
/// caches and the player's version move as a person's eye toggle does.
fn set_track(h: &mut Harness<'static, KtApp>, lane: u32, f: impl FnOnce(&mut kt_model::TrackProps)) {
    let tid = h.state().model.project().track_at(kt_model::LaneKind::Video, lane).unwrap().id;
    let mut props = h.state().model.project().track_at(kt_model::LaneKind::Video, lane).unwrap().props();
    f(&mut props);
    assert!(h.state_mut().apply(Command::SetTrackProps { id: tid, props }), "the track took no props");
}

/// Test t5440 (the branch's review of D10's walk, "on the tracks that are shown"): the EYE. The wand's
/// loss is a fact the row keeps naming, but the picture's line stands only where the wand's picture
/// reaches the screen: with the video track muted no line stands over the frame (the composite is the
/// canvas, the frame is not the wand's), and with the eye back the line stands again.
/// - **PATH** the loss past the seed → mute the track's eye → the corner line is gone → the eye back →
///   the red line at the picture's lower left again
#[test]
fn t5440_a_hidden_track_holds_no_corner_line() {
    if crate::layout_tests::no_device() {
        return;
    }
    let (mut h, scene) = crate::mask_tests::wands_scene(None);
    let step = h.state().player.video_grid().frame_step();
    let lost = scene_loss(&mut h, &scene);
    h.state_mut().player.seek(kt_time::Tick(lost.0 + 2 * step));
    settle_preview(&mut h);
    assert!(
        crate::widgets::field_probe::rect_of("preview.wand_state").is_some(),
        "scene guard: the line stands on the shown track"
    );
    // the eye off: the track's picture leaves the composite, the line goes with it
    set_track(&mut h, 0, |p| p.mute = true);
    crate::widgets::field_probe::clear_seen();
    let lost = scene_loss(&mut h, &scene);
    h.state_mut().player.seek(kt_time::Tick(lost.0 + 2 * step));
    settle_preview(&mut h);
    assert!(
        crate::widgets::field_probe::rect_of("preview.wand_state").is_none(),
        "a line stood over a frame the muted track does not reach"
    );
    // the eye back: the line stands again
    set_track(&mut h, 0, |p| p.mute = false);
    crate::widgets::field_probe::clear_seen();
    let lost = scene_loss(&mut h, &scene);
    h.state_mut().player.seek(kt_time::Tick(lost.0 + 2 * step));
    settle_preview(&mut h);
    assert!(
        crate::widgets::field_probe::rect_of("preview.wand_state").is_some(),
        "the shown track's loss holds no line"
    );
}

/// Test t5441 (the branch's review of D10's walk): the track's LEVEL at zero. A track the composite
/// weights by zero draws nothing of its events, so the wand's loss line does not stand there; the
/// level back — the line stands again.
/// - **PATH** the loss past the seed → the track's level to zero → the corner line is gone → the level
///   back → the red line at the picture's lower left again
#[test]
fn t5441_a_zero_level_track_holds_no_corner_line() {
    if crate::layout_tests::no_device() {
        return;
    }
    let (mut h, scene) = crate::mask_tests::wands_scene(None);
    let step = h.state().player.video_grid().frame_step();
    let lost = scene_loss(&mut h, &scene);
    h.state_mut().player.seek(kt_time::Tick(lost.0 + 2 * step));
    settle_preview(&mut h);
    assert!(
        crate::widgets::field_probe::rect_of("preview.wand_state").is_some(),
        "scene guard: the line stands at a full level"
    );
    set_track(&mut h, 0, |p| p.opacity = 0.0);
    crate::widgets::field_probe::clear_seen();
    let lost = scene_loss(&mut h, &scene);
    h.state_mut().player.seek(kt_time::Tick(lost.0 + 2 * step));
    settle_preview(&mut h);
    assert!(
        crate::widgets::field_probe::rect_of("preview.wand_state").is_none(),
        "a line stood over a frame the zero-level track does not reach"
    );
    set_track(&mut h, 0, |p| p.opacity = 1.0);
    crate::widgets::field_probe::clear_seen();
    let lost = scene_loss(&mut h, &scene);
    h.state_mut().player.seek(kt_time::Tick(lost.0 + 2 * step));
    settle_preview(&mut h);
    assert!(
        crate::widgets::field_probe::rect_of("preview.wand_state").is_some(),
        "the shown track's loss holds no line"
    );
}

/// Test t5442 (the branch's review of D10's walk): a WHOLE piece over it. The composite's foreground is
/// the SMALLER lane number (`video.rs`: the background, the large lanes, first; lane 0, the foreground,
/// last — the live scenario's own cover check reads the same), so a file event on the lane BELOW the
/// wand's, at full level on a shown, full-level, Normal track, the identity geometry, no masks, no
/// transition, paints the whole frame over the wand's picture, and the loss line does not stand over a
/// frame that is not the wand's; take the piece away — the line stands.
/// - **PATH** the loss past the seed → the wand's event on the lane above a solid file piece covering
///   the whole frame → the corner line is gone → the covering piece taken away → the red line at the
///   picture's lower left again
#[test]
fn t5442_a_whole_piece_above_holds_no_corner_line() {
    if crate::layout_tests::no_device() {
        return;
    }
    let (mut h, scene) = crate::mask_tests::wands_scene(None);
    let step = h.state().player.video_grid().frame_step();
    let lost = scene_loss(&mut h, &scene);
    h.state_mut().player.seek(kt_time::Tick(lost.0 + 2 * step));
    settle_preview(&mut h);
    assert!(
        crate::widgets::field_probe::rect_of("preview.wand_state").is_some(),
        "scene guard: the line stands with nothing over it"
    );
    // the instance's wand off (its own loss line would stand beside the file wand's whatever covers
    // whom), then the wand's event on lane 2 — the lane the composite draws OVER the cover — and the
    // cover: the ramp file on the NEW lane 1, whose track is maskless (the scene's own lane-0 track
    // carries the track wand's mask, and a masked track is no promised cover)
    {
        let mut m = h.state().model.clip(scene.inst).unwrap().masks.clone();
        m.picture.clear();
        assert!(h.state_mut().apply(Command::SetMasks { id: scene.inst, masks: m }), "the instance took no edit");
    }
    {
        let app = h.state_mut();
        let mut p = app.model.project().clone();
        p.ensure_tracks(kt_model::LaneKind::Video, 3);
        let moved = p.clips.edit_where(|c| c.id == scene.clip).expect("scene guard: the wand's event");
        moved.lane = 2;
        p.clips.push(kt_model::ClipEvent {
            role: None,
            holds: Vec::new(),
            trackers: Vec::new(),
            r#gen: None,
            gen_auto: Vec::new(),
            gen_source: None,
            overrides: Vec::new(),
            geometry: Default::default(),
            geometry_pos: 0,
            geometry_auto: Vec::new(),
            masks: Default::default(),
            id: kt_model::ClipId(90),
            link_group: None,
            kind: kt_model::ClipKind::Video,
            lane: 1,
            start: kt_time::Tick(0),
            duration: kt_time::Tick(400_000_000),
            source_in: kt_time::Tick(0),
            media: kt_model::MediaId(1),
            gain_db: 0.0,
            reversed: false,
            fx: vec![],
            fx_bypass: vec![],
            fx_auto: vec![],
            opacity: 1.0,
            fx_off: false,
            fx_in: Vec::new(),
        });
        p.validate().unwrap();
        app.model = kt_model::TimelineModel::new(p);
        app.model_rev += 1;
        app.sync_media_sources();
    }
    h.step();
    crate::widgets::field_probe::clear_seen();
    let lost = scene_loss(&mut h, &scene);
    h.state_mut().player.seek(kt_time::Tick(lost.0 + 2 * step));
    settle_preview(&mut h);
    assert!(
        crate::widgets::field_probe::rect_of("preview.wand_state").is_none(),
        "a line stood over a frame a whole piece paints"
    );
    // the piece away: the wand's picture is on the screen again
    {
        let app = h.state_mut();
        let mut p = app.model.project().clone();
        p.clips.retain(|c| c.id != kt_model::ClipId(90));
        p.validate().unwrap();
        app.model = kt_model::TimelineModel::new(p);
        app.model_rev += 1;
        app.sync_media_sources();
    }
    h.step();
    crate::widgets::field_probe::clear_seen();
    let lost = scene_loss(&mut h, &scene);
    h.state_mut().player.seek(kt_time::Tick(lost.0 + 2 * step));
    settle_preview(&mut h);
    assert!(
        crate::widgets::field_probe::rect_of("preview.wand_state").is_some(),
        "the uncovered loss holds no line"
    );
}

/// Test t5443 (the branch's review of D10's walk): the positive control of the shown-walk — a shown,
/// open track with nothing whole above keeps the line exactly as t4819 holds it; the filter may take
/// the line away only where the wand's picture does not reach the screen.
/// - **PATH** the loss past the seed on a shown track, nothing above → the red corner line stands at the
///   picture's lower left, and the click still goes to the run's start
#[test]
fn t5443_a_shown_open_track_keeps_the_corner_line() {
    if crate::layout_tests::no_device() {
        return;
    }
    let (mut h, scene) = crate::mask_tests::wands_scene(None);
    let step = h.state().player.video_grid().frame_step();
    let lost = scene_loss(&mut h, &scene);
    h.state_mut().player.seek(kt_time::Tick(lost.0 + 2 * step));
    settle_preview(&mut h);
    let line = crate::widgets::field_probe::rect_of("preview.wand_state").expect("the shown track's loss holds no line");
    assert!(h.state().preview_img_rect.contains(line.left_bottom()), "the line is not over the picture");
}

/// The bell's word of a stop and of a refusal, as the pass publishes them (t4820/t4821 read these).
fn wand_notice(h: &Harness<'static, KtApp>, name: &str) -> usize {
    h.state().notices.iter().filter(|n| n.text.contains(name)).count()
}

/// Test t4820 (wand-follow D10's 4.5): a STOP is said in the bell ONCE — one Warn naming the event
/// and the cut's time, with the button “Go there” that seeks the cut and selects the event; the
/// picture is shown past the cut (no Loading), the corner line stands; the file whole again — the
/// row tracks, then is laid, the lines go, and nothing is said again.
/// - **PATH** an event whose file ends before it does → play past the cut → the picture is there,
///   the wand stands where it was last seen, and over the lower corner a red line: “Stopped at …”
///   → open the bell → one line names the event, with a button → click it → the playhead is at the
///   cut and the event is selected → make the file whole → the line goes, the row says “Tracking
///   its region: N %”, then nothing
#[test]
fn t4820_a_stop_is_said_once_with_a_button_that_goes_there() {
    if crate::layout_tests::no_device() {
        return;
    }
    let (mut h, scene) = crate::mask_tests::wands_scene(Some(5));
    let step = h.state().player.video_grid().frame_step();
    let deadline = kt_time::test_deadline();
    let st = loop {
        h.step();
        let st = h.state().player.wand_follow().mask_state((scene.clip, None, scene.mask));
        if let Some(st) = st.filter(|s| s.given_up) {
            break st;
        }
        assert!(std::time::Instant::now() < deadline, "the pass never said the span is stopped: {st:?}");
    };
    let cut = st.stopped_at.expect("the stopped span says where it stopped");
    h.step();
    h.step();
    // ONE Warn naming the event and the cut's time, with the button to the event
    let said = crate::tf!(
        crate::i18n::k::notice::WAND_STOPPED,
        h.state().event_name(scene.clip),
        crate::util::format_timecode(cut, h.state().model.project().settings.fps)
    );
    assert_eq!(wand_notice(&h, &said), 1, "the bell does not hold ONE notice of the stop");
    let notice = h.state().notices.iter().find(|n| n.text == said).expect("the notice");
    assert_eq!(
        notice.action,
        Some(crate::app::NoticeAction::GoThere(scene.clip, cut)),
        "the notice's button does not go to the event at the cut"
    );
    // the picture is shown past the cut, no Loading, and the corner line stands
    h.state_mut().player.seek(kt_time::Tick(cut.0 + 2 * step));
    crate::widgets::field_probe::clear_seen();
    let deadline = kt_time::test_deadline();
    loop {
        let before = h.state().composites;
        h.step();
        if h.state().composites == before && h.state().preview_asked.is_none() {
            break;
        }
        assert!(std::time::Instant::now() < deadline, "the preview never stood still");
    }
    let texts = |h: &Harness<'static, KtApp>| crate::reach_tests::painted_texts(h);
    assert!(
        !texts(&h).iter().any(|t| t.src == crate::i18n::tr(crate::i18n::k::perf::LOADING)),
        "the frame past the cut holds Loading"
    );
    assert!(
        crate::widgets::field_probe::rect_of("preview.wand_state").is_some(),
        "the corner line does not stand past the cut"
    );
    // the button: the playhead to the cut, the event selected. The scene's instance wand stopped
    // beside this one (one opener for every source), so the bell holds two findings: the button is
    // pressed by its own place, whose name carries the event
    h.state_mut().notices_open = true;
    h.step();
    let go = crate::widgets::field_probe::rect_of(&format!("notices.go_there.{}", scene.clip.0))
        .expect("the stop's notice has no “Go there” button");
    click_at(&mut h, go.center(), egui::Modifiers::NONE);
    h.step();
    h.step();
    let now = h.state().player.transport.playhead();
    assert!((now.0 - cut.0).abs() < step / 2, "the button went to {now:?}, the cut is at {cut:?}");
    assert!(h.state().selected.contains(&scene.clip), "the button did not select the event");
    // the file whole again (a whole opener + a real edit: the build moves, the pass lays the span again)
    let opener: kt_engine::wand_follow::Open = std::sync::Arc::new(|p| {
        let named = kt_media::factory::open_pseudo(p)?.ok()?;
        Some(named)
    });
    h.state().player.wand_follow().set_config(Some(kt_engine::wand_follow::Config {
        open: opener,
        root: None,
        executor: Some(std::sync::Arc::new(kt_gpu::wand_engine)),
    }));
    let mut masks = h.state().model.clip(scene.clip).unwrap().masks.clone();
    if let MaskShape::Wand { tol, .. } = &mut masks.picture[0].shape {
        *tol += 1.0;
    }
    assert!(h.state_mut().apply(Command::SetMasks { id: scene.clip, masks }), "the edit refused");
    // BOTH following wands of the scene lay again (one opener for every source): the lines go when
    // the LAST of them is resolved — the instance's spans lay beside the file's
    let laid = |a: &KtApp, c: kt_model::ClipId| {
        a.player
            .wand_follow()
            .mask_state((c, None, scene.mask))
            .is_some_and(|s| s.laid && !s.given_up)
    };
    let deadline = kt_time::test_deadline();
    while !laid(h.state(), scene.clip) || !laid(h.state(), scene.inst) {
        h.step();
        assert!(std::time::Instant::now() < deadline, "the pass never laid the whole span again");
    }
    // the STOP's words go: at the seed's own frame the follow holds (the key's frame is complete
    // from the key alone), and no "Stopped at" sentence stands on the picture. A tracking LOSS of
    // this synthetic scene may still name its own frame — the ramp's colour drifts on a healthy
    // source too; the file's cut is what went away (stopped_at cleared, no gave-up fill)
    h.state_mut().player.seek(scene.key_tl);
    crate::widgets::field_probe::clear_seen();
    let deadline = kt_time::test_deadline();
    loop {
        let before = h.state().composites;
        h.step();
        if h.state().composites == before && h.state().preview_asked.is_none() {
            break;
        }
        assert!(std::time::Instant::now() < deadline, "the preview never stood still");
    }
    assert!(
        crate::widgets::field_probe::rect_of("preview.wand_state").is_none(),
        "a line stood at the seed's own frame after the span was laid again"
    );
    assert!(
        !crate::reach_tests::painted_texts(&h)
            .iter()
            .any(|t| t.src.starts_with(crate::i18n::tr(crate::i18n::k::preview::WAND_STOPPED).split("{0}").next().unwrap())),
        "a stopped sentence stood after the span was laid again"
    );
    assert_eq!(wand_notice(&h, &said), 1, "the bell said the stop again while it laid back");
}

/// Test t4821 (wand-follow D10's 4.5): a wand the pass CANNOT follow says why standing — the row's
/// line, the corner line's whole sentence, and ONE notice with the button; the cause gone — the row
/// tracks, the lines go.
/// - **PATH** an instance's mask row → its switch is greyed and the row says “Not followed” in red
///   → over the picture's lower corner the reason stands in red → open the bell → one line with a
///   button → click it → the playhead is at the instance and it is selected → the executor back →
///   the line goes
#[test]
fn t4821_a_refusal_is_said_once_and_goes_with_the_cause() {
    if crate::layout_tests::no_device() {
        return;
    }
    let (mut h, scene) = crate::mask_tests::wands_scene(None);
    let step = h.state().player.video_grid().frame_step();
    let laid = |a: &KtApp| a.player.wand_follow().mask_state((scene.inst, None, scene.mask)).is_some_and(|s| s.laid);
    crate::layout_tests::step_until(&mut h, "the instance's wand was never laid", laid);
    // no executor to compose the instance's picture with: a second key asks the look that refuses it
    let opener: kt_engine::wand_follow::Open = std::sync::Arc::new(|p| {
        let named = kt_media::factory::open_pseudo(p)?.ok()?;
        Some(named)
    });
    h.state().player.wand_follow().set_config(Some(kt_engine::wand_follow::Config {
        open: opener.clone(),
        root: None,
        executor: None,
    }));
    let key_at = h.state().mask_curve_at(MaskOwner::Picture(scene.inst));
    let mut masks = h.state().model.clip(scene.inst).unwrap().masks.clone();
    let mut keyed = masks.picture[0].clone();
    let (x, y) = {
        let MaskShape::Wand { seeds, .. } = &keyed.shape else { unreachable!() };
        (seeds[0].x, seeds[0].y)
    };
    for (row, v) in [("s0.x", x), ("s0.y", y)] {
        kt_model::set_key(&mut keyed.auto, row, kt_time::Tick(key_at.0 + 2 * step), v, kt_model::SegShape::default());
    }
    masks.picture = vec![keyed];
    assert!(h.state_mut().apply(Command::SetMasks { id: scene.inst, masks }), "the instance took the second key");
    let deadline = kt_time::test_deadline();
    while h
        .state()
        .player
        .wand_follow()
        .mask_state((scene.inst, None, scene.mask))
        .and_then(|s| s.unfollowed)
        .is_none()
    {
        h.step();
        assert!(std::time::Instant::now() < deadline, "the pass never said the instance's wand is not followed");
    }
    h.step();
    h.step();
    // ONE notice with the button; the corner line carries the reason's whole sentence
    let inst = h.state().model.clip(scene.inst).cloned().expect("the instance");
    let said = crate::tf!(
        crate::i18n::k::notice::WAND_NOT_FOLLOWED,
        h.state().event_name(scene.inst),
        crate::i18n::tr(crate::i18n::k::masks::FOLLOW_OFF_EXECUTOR)
    );
    assert_eq!(wand_notice(&h, &said), 1, "the bell does not hold ONE notice of the refusal");
    let notice = h.state().notices.iter().find(|n| n.text == said).expect("the notice");
    assert_eq!(
        notice.action,
        Some(crate::app::NoticeAction::GoThere(scene.inst, inst.start)),
        "the notice's button does not go to the instance"
    );
    h.state_mut().player.seek(inst.start);
    crate::widgets::field_probe::clear_seen();
    // the refusal's line reads the DISPLAY playhead: the frame of the instance has to land first
    // (the line's walk holds the states whose event holds the frame ON SCREEN)
    let deadline = kt_time::test_deadline();
    loop {
        let before = h.state().composites;
        h.step();
        if h.state().composites == before && h.state().preview_asked.is_none() {
            break;
        }
        assert!(std::time::Instant::now() < deadline, "the preview never stood still");
    }
    assert!(
        crate::widgets::field_probe::rect_of("preview.wand_state").is_some(),
        "the refusal's sentence does not stand on the picture"
    );
    // the button: the playhead to the instance, the event selected — by its own place, whose name
    // carries the event (the scene's file wand stopped beside it: two buttons, one label)
    h.state_mut().notices_open = true;
    h.step();
    let go = crate::widgets::field_probe::rect_of(&format!("notices.go_there.{}", scene.inst.0))
        .expect("the refusal's notice has no “Go there” button");
    click_at(&mut h, go.center(), egui::Modifiers::NONE);
    h.step();
    h.step();
    let now = h.state().player.transport.playhead();
    // the seek quantizes to the audio grid: an event's start off the frame grid lands a couple of
    // ticks early — the button went to the event's start within a frame of it
    assert!(
        now.0 >= inst.start.0 - step && now.0 <= (inst.start + inst.duration).0,
        "the button went to {now:?}"
    );
    assert!(h.state().selected.contains(&scene.inst), "the button did not select the instance");
    // the cause gone: the executor back + a real edit — the row tracks, the lines go, nothing said again
    h.state().player.wand_follow().set_config(Some(kt_engine::wand_follow::Config {
        open: opener,
        root: None,
        executor: Some(std::sync::Arc::new(kt_gpu::wand_engine)),
    }));
    let mut masks = h.state().model.clip(scene.inst).unwrap().masks.clone();
    if let MaskShape::Wand { tol, .. } = &mut masks.picture[0].shape {
        *tol += 1.0;
    }
    assert!(h.state_mut().apply(Command::SetMasks { id: scene.inst, masks }), "the edit refused");
    let deadline = kt_time::test_deadline();
    while h
        .state()
        .player
        .wand_follow()
        .mask_state((scene.inst, None, scene.mask))
        .is_none_or(|s| !s.laid || s.given_up)
    {
        h.step();
        assert!(std::time::Instant::now() < deadline, "the pass never laid the instance's wand again");
    }
    crate::widgets::field_probe::clear_seen();
    h.step();
    assert!(
        crate::widgets::field_probe::rect_of("preview.wand_state").is_none(),
        "the refusal's line stood after the cause went"
    );
    assert_eq!(wand_notice(&h, &said), 1, "the bell said the refusal again");
}

/// Test t4823 (wand-follow D10's 4.5): a state is said ONCE — not one a look — and again only when
/// the finding comes back after it was gone; nothing of a wand's state stands in the status line
/// without a hover; the corner line comes with its state and does not come and go inside one laying.
/// - **PATH** keep a stopped wand's event open while its pass looks again → the bell holds one
///   notice, not more → move the pointer away → nothing of the wand is in the status line
#[test]
fn t4823_a_state_is_said_once_and_nothing_flashes() {
    if crate::layout_tests::no_device() {
        return;
    }
    let (mut h, scene) = crate::mask_tests::wands_scene(Some(5));
    let step = h.state().player.video_grid().frame_step();
    // the scene's instance wand is taken off before the first frame: the scene's one opener stops
    // BOTH following wands, and this test holds ONE wand's bell story — the comeback's saying is
    // the collapse into "×N" (consecutive equals), which needs the notice to be the last line
    let mut alone = h.state().model.clip(scene.inst).unwrap().masks.clone();
    alone.picture = Vec::new();
    assert!(h.state_mut().apply(Command::SetMasks { id: scene.inst, masks: alone }), "the instance's wand did not go");
    let deadline = kt_time::test_deadline();
    let st = loop {
        h.step();
        let st = h.state().player.wand_follow().mask_state((scene.clip, None, scene.mask));
        if let Some(st) = st.filter(|s| s.given_up) {
            break st;
        }
        assert!(std::time::Instant::now() < deadline, "the pass never said the span is stopped: {st:?}");
    };
    let cut = st.stopped_at.expect("the stopped span says where it stopped");
    let said = crate::tf!(
        crate::i18n::k::notice::WAND_STOPPED,
        h.state().event_name(scene.clip),
        crate::util::format_timecode(cut, h.state().model.project().settings.fps)
    );
    // the finding stands through many frames of the parked pass: said once, not one a frame
    for _ in 0..12 {
        h.step();
    }
    assert_eq!(wand_notice(&h, &said), 1, "the bell said the stop more than once while it stood");
    // nothing of a wand's state in the status line without a hover (the pointer is nowhere near)
    let (text, _) = h.state().status_line_shown.clone();
    assert!(
        text != said,
        "the status line names the wand's state without a hover: {text:?}"
    );
    // the corner line does not come and go inside one laying
    h.state_mut().player.seek(kt_time::Tick(cut.0 + 2 * step));
    crate::widgets::field_probe::clear_seen();
    let deadline = kt_time::test_deadline();
    loop {
        let before = h.state().composites;
        h.step();
        if h.state().composites == before && h.state().preview_asked.is_none() {
            break;
        }
        assert!(std::time::Instant::now() < deadline, "the preview never stood still");
    }
    for i in 0..6 {
        h.step();
        let standing = crate::widgets::field_probe::rect_of("preview.wand_state").is_some();
        assert!(standing, "the line went at frame {i} of a standing state");
        crate::widgets::field_probe::clear_seen();
    }
    // again when it comes back: the file whole (laid), then cut short again on the NEW facts' key
    let whole: kt_engine::wand_follow::Open = std::sync::Arc::new(|p| {
        let named = kt_media::factory::open_pseudo(p)?.ok()?;
        Some(named)
    });
    h.state().player.wand_follow().set_config(Some(kt_engine::wand_follow::Config {
        open: whole,
        root: None,
        executor: Some(std::sync::Arc::new(kt_gpu::wand_engine)),
    }));
    let mut masks = h.state().model.clip(scene.clip).unwrap().masks.clone();
    if let MaskShape::Wand { tol, .. } = &mut masks.picture[0].shape {
        *tol += 1.0;
    }
    assert!(h.state_mut().apply(Command::SetMasks { id: scene.clip, masks }), "the edit refused");
    // the finding GONE in the design's own terms: the span laid against the WHOLE facts — the
    // published state resolved (laid, and the gave-up fill no longer names it). `laid` alone is
    // true already on the stale fill of the gave-up span
    let deadline = kt_time::test_deadline();
    while h
        .state()
        .player
        .wand_follow()
        .mask_state((scene.clip, None, scene.mask))
        .is_none_or(|s| !s.laid || s.given_up)
    {
        h.step();
        assert!(std::time::Instant::now() < deadline, "the pass never laid the whole span again");
    }
    let cut_opener: kt_engine::wand_follow::Open = std::sync::Arc::new(move |p| {
        let named = kt_media::factory::open_pseudo(p)?.ok()?;
        let disc = GoneDisc { info: named.info().clone(), ident: named.identity(), gone: cut.0 };
        Some(Box::new(CutSource { inner: Box::new(disc), from: cut.0 }) as Box<dyn kt_media::MediaSource>)
    });
    h.state().player.wand_follow().set_config(Some(kt_engine::wand_follow::Config {
        open: cut_opener,
        root: None,
        executor: Some(std::sync::Arc::new(kt_gpu::wand_engine)),
    }));
    let mut masks = h.state().model.clip(scene.clip).unwrap().masks.clone();
    if let MaskShape::Wand { tol, .. } = &mut masks.picture[0].shape {
        *tol += 1.0;
    }
    assert!(h.state_mut().apply(Command::SetMasks { id: scene.clip, masks }), "the edit refused");
    let deadline = kt_time::test_deadline();
    while h
        .state()
        .player
        .wand_follow()
        .mask_state((scene.clip, None, scene.mask))
        .is_none_or(|s| !s.given_up)
    {
        h.step();
        assert!(std::time::Instant::now() < deadline, "the pass never gave the new facts' span up");
    }
    h.step();
    h.step();
    // said AGAIN when the finding came back — as the bell's collapse of consecutive equals: the
    // one line now reads "×N", no second line, and it does not grow while the state stands
    let again = h.state().notices.iter().find(|n| n.text == said).expect("the comeback lost the notice");
    assert_eq!(again.repeats, 2, "the bell did not say the finding again when it came back");
    for _ in 0..6 {
        h.step();
    }
    assert_eq!(wand_notice(&h, &said), 1, "the comeback's saying did not hold as one line");
    let again = h.state().notices.iter().find(|n| n.text == said).expect("the notice went");
    assert_eq!(again.repeats, 2, "the bell said the standing finding again");
}

/// Test t4843 (wand-follow 4.1, the review of `29b4d02d`, W-2): the reserved width's memo carries the language —
/// after `set_lang` the row's place follows the new language's words (the rule 3 hold does not wait for a restart).
#[test]
fn t4843_the_reserved_width_follows_the_language() {
    // the width memo is the process's one set, and a row drawn beside this test would land its
    // language in it mid-measure (alone's own rule)
    crate::alone::own_process!();
    if crate::layout_tests::no_device() {
        return;
    }
    let (mut h, scene) = crate::mask_tests::wands_scene(None);
    // the harness's own language may be anything: the test measures En first, on purpose
    crate::i18n::set_lang(crate::i18n::Lang::En);
    h.step();
    let deadline = kt_time::test_deadline();
    while h
        .state()
        .player
        .wand_follow()
        .mask_state((scene.inst, None, scene.mask))
        .is_none_or(|s| !s.laid)
    {
        h.step();
        assert!(std::time::Instant::now() < deadline, "the instance's wand was never laid");
    }
    h.step();
    let pad_rect = |_h: &Harness<'_, KtApp>| {
        crate::widgets::field_probe::rect_of("masks.row.0.state_pad").expect("the reserved place probed")
    };
    let pad_r = pad_rect(&h);
    assert!(pad_r.width() > 0.0, "the reserved place was not probed");
    // the probe is touched by the mouse: a place the scenarios never hover is the coverage guard's
    // debt (t804's never-touched limit)
    h.hover_at(pad_r.center());
    h.step();
    // the memo's own measure: the row drew at En, so it holds En's width
    let (en_lang, en_w) = crate::masks::tests_helpers::state_line_width_for_tests().expect("the memo measured En's words");
    assert_eq!(en_lang, "en");
    crate::i18n::set_lang(crate::i18n::Lang::Ru);
    h.step();
    h.step();
    let (ru_lang, ru_w) = crate::masks::tests_helpers::state_line_width_for_tests().expect("the memo measured after the switch");
    assert_eq!(ru_lang, "ru", "the memo's key did not take the language");
    assert!((ru_w - en_w).abs() > 1.0, "the memo's width did not follow the language: en {en_w}, ru {ru_w}");
    crate::i18n::set_lang(crate::i18n::Lang::En);
    h.step();
    h.step();
    let (back_lang, back_w) = crate::masks::tests_helpers::state_line_width_for_tests().expect("the memo measured after the way back");
    assert_eq!(back_lang, "en");
    assert!((back_w - en_w).abs() < 1.0, "the width did not come back with the language");
}

/// A source whose frames from the material tick `from` on cannot be read: the pass gives a span it reaches that cut
/// up (found-defects 1252; the row's rest, 1255 — t4626b).
struct CutSource {
    inner: Box<dyn kt_media::MediaSource>,
    from: i64,
}

impl kt_media::MediaSource for CutSource {
    fn info(&self) -> &kt_media::MediaInfo {
        self.inner.info()
    }
    fn identity(&self) -> Option<kt_media::SourceIdent> {
        self.inner.identity()
    }
    fn read_audio_burst(&mut self, idx: i64) -> Result<kt_media::AudioBurst, kt_media::MediaError> {
        self.inner.read_audio_burst(idx)
    }
    fn read_video_frame(&mut self, pts: kt_time::Tick, q: Option<kt_media::Quality>) -> Result<kt_media::VideoFrame, kt_media::MediaError> {
        if pts.0 >= self.from {
            return Err(kt_media::MediaError::Decode("cut".into()));
        }
        self.inner.read_video_frame(pts, q)
    }
    fn keyframe_before(&self, pts: kt_time::Tick) -> Option<kt_time::Tick> {
        self.inner.keyframe_before(pts)
    }
}

/// Test t4625 (wand-follow D2, D5): a wand's seed is keyed where it is put; its row in the Geometry node says the region
/// is tracked and, once laid, where the seed is lost, in the error style; a click there moves the cursor to that frame;
/// back on the key's frame the paused picture shows the seed's path; unticking the switch is one step and leaves every
/// seed at its keys. A track's wand has no switch and its row says why (D8.2); a composition instance's wand follows its
/// composed picture on the executor the test hands (2.4, D9.1) — its switch is on and its row says "Lost at" as for a
/// file — and without an executor its switch is greyed with the reason (D8.4, spec-features' B1 on 3.1).
/// - **PATH** right click on the picture → "Mask" → "Magic wand" → click the red disc → a seed with its ring → the
///   effects window's Geometry node → "Masks" → the wand's row: "Track its region" ticked, "Lost at 00:00:…" in red
///   where the disc goes → click it → the cursor stands on that frame → back on the seed's frame the picture shows its
///   path, a thin line with a dot on the key → untick "Track its region" → the seeds stand where they were put → the
///   track window → Masks: the track's wand row has no "Track its region"; hover it → the status line says a track's
///   masks stand still and to make the wand on the event or a composition instance → collapse the event into a
///   composition and make a wand on its instance → its "Track its region" is on and its row says "Lost at …" as the
///   clip's did → a second key on it with no executor to compose with → its "Track its region" is greyed; hover it →
///   the status line says this place cannot compose the picture of a composition
#[test]
fn t4625_the_wand_row_tracks_and_says_where_it_is_lost() {
    if crate::layout_tests::no_device() {
        return;
    }
    let (mut h, clip) = crate::layout_tests::harness_geom_ctl_file();
    let owner = MaskOwner::Picture(clip);
    let c = h.state().model.clip(clip).cloned().expect("event");
    let step = h.state().player.video_grid().frame_step();
    let key_at = h.state().mask_curve_at(owner);
    // the disc goes five frames after the seed's frame
    let gone = key_at.0 + 5 * step;
    let Some(kt_model::Source::File(file)) = h.state().model.project().source(c.media) else { panic!("scene guard: the event plays a file") };
    let path = file.path.clone();
    let opener: kt_engine::wand_follow::Open = std::sync::Arc::new(move |p| {
        let named = kt_media::factory::open_pseudo(p)?.ok()?;
        Some(Box::new(GoneDisc { info: named.info().clone(), ident: named.identity(), gone }) as Box<dyn kt_media::MediaSource>)
    });
    h.state().player.wand_follow().set_config(Some(kt_engine::wand_follow::Config {
        open: opener.clone(),
        root: None,
        // the pass composes a composition's picture on the offline device's sibling, as the program hands it
        executor: Some(std::sync::Arc::new(kt_gpu::wand_engine)),
    }));
    assert!(path.starts_with("synth:"), "scene guard: the event's file is a pattern: {path}");
    preview_menu(&mut h, crate::i18n::tr(crate::i18n::k::masks::WAND));
    let s = at(&h, owner, (0.5, 0.5));
    click_at(&mut h, s, egui::Modifiers::NONE);
    let m = picture(&h, clip)[0].clone();
    let keys: Vec<i64> = m.auto.iter().filter(|r| r.param == "s0.x" || r.param == "s0.y").flat_map(|r| r.keys.iter().map(|k| k.t.0)).collect();
    assert_eq!(keys, vec![key_at.0, key_at.0], "the seed is not keyed at the frame it was put on");
    // the pass lays the seed's spans; the row's state says where it is lost
    let want = kt_model::clip_timeline_at(c.source_in, c.start, c.duration, c.reversed, step, kt_time::Tick(gone));
    let deadline = kt_time::test_deadline();
    let lost = loop {
        h.step();
        let st = h.state().player.wand_follow().mask_state((clip, None, m.id));
        if let Some(t) = st.filter(|s| s.laid).and_then(|s| s.lost_at) {
            break t;
        }
        assert!(std::time::Instant::now() < deadline, "the wand's spans were never laid with a loss: {st:?}");
    };
    assert!((lost.0 - want.0).abs() <= step, "lost at {lost:?}; the disc goes at {want:?}");
    // the row in the Geometry node
    h.state_mut().open_fx_editor(clip);
    if let Some(ed) = h.state_mut().fx_editors.first_mut() {
        ed.selected.insert(clip, crate::widgets::ChainSel::Lead);
    }
    // the Masks group is open by itself once the event has a mask
    for _ in 0..4 {
        h.step();
    }
    let follow = crate::i18n::tr(crate::i18n::k::masks::FOLLOW);
    // a person scrolls the window's body down to the mask's row
    let r = h.get_by_label(crate::i18n::tr(crate::i18n::k::masks::MODE_SUBTRACT)).rect();
    wheel_down(&mut h, r.center() - egui::vec2(0.0, 120.0));
    assert!(h.query_by_label(follow).is_some(), "the wand's row has no \"{follow}\" switch");
    let said = crate::tf!(crate::i18n::k::masks::FOLLOW_LOST, crate::util::format_timecode(lost, h.state().model.project().settings.fps));
    h.get_by_label(&said).click();
    h.step();
    h.step();
    // the cursor stands on the audio sample grid: within the frame
    let now = h.state().player.transport.playhead();
    assert!((now.0 - lost.0).abs() < step / 2, "the lost mark's click did not go to its frame: {now:?}, lost at {lost:?}");
    // back on the seed's frame: its path a second either side, drawn over the paused picture
    let key_tl = kt_model::clip_timeline_at(c.source_in, c.start, c.duration, c.reversed, step, key_at);
    h.state_mut().player.seek(key_tl);
    let deadline = kt_time::test_deadline();
    loop {
        h.step();
        // the disc stands still: the path is a point at the seed (its box may have no size), the key passing through it
        if crate::widgets::field_probe::rect_of("mask.path.0").is_some_and(|r| r.distance_to_pos(s) < 1.5) {
            break;
        }
        assert!(std::time::Instant::now() < deadline, "the seed's path was never drawn on the paused picture");
    }
    // the switch off: one step, every seed stands at its keys
    let depth = h.state().model.undo_depth();
    h.get_by_label(follow).click();
    h.step();
    h.step();
    let MaskShape::Wand { seeds, .. } = picture(&h, clip)[0].shape.clone() else { unreachable!() };
    assert!(seeds.iter().all(|s| !s.follow), "the switch did not stop following: {seeds:?}");
    assert_eq!(h.state().model.undo_depth(), depth + 1, "the switch is one step");

    // a track's wand (wand-follow D8.2): no switch, and its row says its masks stand still and where to track
    let wand = picture(&h, clip)[0].clone();
    h.state_mut().fx_editors.clear();
    let tid = h.state().model.project().track_at(kt_model::LaneKind::Video, c.lane).unwrap().id;
    let still = Mask { auto: Vec::new(), ..wand.clone() };
    assert!(h.state_mut().apply(Command::SetTrackMasks { id: tid, masks: vec![still] }), "the track took no wand");
    h.state_mut().open_track_window(tid);
    for _ in 0..6 {
        h.step();
    }
    let r = h.get_by_label(crate::i18n::tr(crate::i18n::k::masks::RECT)).rect();
    wheel_down(&mut h, r.center() - egui::vec2(0.0, 120.0));
    // D10's 4.1: the switch is on a track's row too, greyed, and the row's reserved place carries
    // the standing line "Stands still"; the hover keeps the long sentence
    let sw = crate::widgets::field_probe::rect_of("masks.row.0.follow").expect("the track's wand row has its switch");
    assert!(egui_kittest::kittest::NodeT::accesskit_node(&h.get_by_label(follow)).is_disabled(), "a track's switch is not greyed");
    assert!(h.query_by_label(crate::i18n::tr(crate::i18n::k::masks::FOLLOW_TRACK_LINE)).is_some(), "the track's wand row does not say it stands still");
    h.hover_at(sw.center());
    h.step();
    h.step();
    let said = &h.state().status_line_shown.0;
    assert_eq!(said, crate::i18n::tr(crate::i18n::k::masks::FOLLOW_TRACK_STILL), "the track's wand row does not say it stands still");
    h.state_mut().track_win = None;
    h.step();

    // a composition's instance (wand-follow 2.4, D9.1): a composition is a source — its wand follows its COMPOSED picture, on the
    // executor the test hands: the pass lays it, and the row says where the seed is lost, as for a file
    h.state_mut().selected.clear();
    h.state_mut().selected.insert(clip);
    h.state_mut().collapse_selection();
    h.step();
    let inst = {
        let p = h.state().model.project();
        p.clips.iter().find(|e| matches!(p.source(e.media), Some(kt_model::Source::Seq(_)))).map(|e| e.id).expect("the collapse made no instance")
    };
    let mut masks = h.state().model.clip(inst).unwrap().masks.clone();
    let mut keyed = wand.clone();
    if let MaskShape::Wand { seeds, .. } = &mut keyed.shape {
        seeds.iter_mut().for_each(|s| s.follow = true);
    }
    masks.picture = vec![keyed.clone()];
    assert!(h.state_mut().apply(Command::SetMasks { id: inst, masks }), "the instance took no wand");
    // the pass composes the composition a frame at a time: the row's state says laid, and where the seed is lost
    let deadline = kt_time::test_deadline();
    let st = loop {
        h.step();
        let st = h.state().player.wand_follow().mask_state((inst, None, wand.id));
        if let Some(st) = st.filter(|s| s.laid) {
            break st;
        }
        assert!(std::time::Instant::now() < deadline, "the pass never laid the instance's wand: {st:?}");
    };
    assert_eq!(st.unfollowed, None, "the instance's wand is not followed: {st:?}");
    let lost = st.lost_at.unwrap_or_else(|| panic!("the row does not say where the seed is lost: {st:?}"));
    // the instance shows the composition where the clip stood: the disc goes at the frame it went on the clip
    assert!((lost.0 - want.0).abs() <= step, "lost at {lost:?}; the disc goes at {want:?}");
    h.state_mut().open_fx_editor(inst);
    if let Some(ed) = h.state_mut().fx_editors.first_mut() {
        ed.selected.insert(inst, crate::widgets::ChainSel::Lead);
    }
    for _ in 0..4 {
        h.step();
    }
    let r = h.get_by_label(crate::i18n::tr(crate::i18n::k::masks::MODE_SUBTRACT)).rect();
    wheel_down(&mut h, r.center() - egui::vec2(0.0, 120.0));
    let sw = crate::widgets::field_probe::rect_of("masks.row.0.follow").expect("the instance's wand row has its switch");
    let n = h.get_by_label(follow);
    assert!(!egui_kittest::kittest::NodeT::accesskit_node(&n).is_disabled(), "the instance's switch is greyed");
    let said = crate::tf!(crate::i18n::k::masks::FOLLOW_LOST, crate::util::format_timecode(lost, h.state().model.project().settings.fps));
    assert!(h.query_by_label(&said).is_some(), "the instance's row does not say \"{said}\"");
    h.hover_at(sw.center());
    h.step();
    h.step();
    assert_eq!(h.state().status_line_shown.0, crate::i18n::tr(crate::i18n::k::masks::FOLLOW_HINT), "the followed switch does not say its hint");

    // without an executor to compose with, a span not laid yet is not followed (D8.4, rule 33): a second key on the instance's wand
    // asks two spans; the switch is greyed and says why
    h.state().player.wand_follow().set_config(Some(kt_engine::wand_follow::Config { open: opener.clone(), root: None, executor: None }));
    let mut two = keyed;
    let (x, y) = {
        let MaskShape::Wand { seeds, .. } = &two.shape else { unreachable!() };
        (seeds[0].x, seeds[0].y)
    };
    for (row, v) in [("s0.x", x), ("s0.y", y)] {
        kt_model::set_key(&mut two.auto, row, kt_time::Tick(key_at.0 + 2 * step), v, kt_model::SegShape::default());
    }
    let mut masks = h.state().model.clip(inst).unwrap().masks.clone();
    masks.picture = vec![two];
    assert!(h.state_mut().apply(Command::SetMasks { id: inst, masks }), "the instance took the second key");
    let deadline = kt_time::test_deadline();
    while h.state().player.wand_follow().mask_state((inst, None, wand.id)).and_then(|s| s.unfollowed).is_none() {
        h.step();
        assert!(std::time::Instant::now() < deadline, "the pass never said the instance's wand is not followed");
    }
    h.step();
    h.step();
    let sw = crate::widgets::field_probe::rect_of("masks.row.0.follow").expect("the instance's wand row has its switch");
    let n = h.get_by_label(follow);
    assert!(egui_kittest::kittest::NodeT::accesskit_node(&n).is_disabled(), "the switch is not greyed without an executor");
    h.hover_at(sw.center());
    h.step();
    h.step();
    assert_eq!(h.state().status_line_shown.0, crate::i18n::tr(crate::i18n::k::masks::FOLLOW_OFF_EXECUTOR), "the greyed switch does not say why");
}

/// The scene of the idle check (wand-follow 3.2, t4626): a following wand on the event, a static wand on its track and a
/// following wand on a composition's instance — the scene's third event collapsed — with the instance's mask row open.
pub(crate) struct WandsScene {
    pub clip: kt_model::ClipId,
    pub inst: kt_model::ClipId,
    pub mask: kt_model::MaskId,
    /// The frame the seeds were keyed at, on the timeline.
    pub key_tl: kt_time::Tick,
}

/// The three wands of t4626 on the executor the test hands, as t4625 makes them. With `cut`, the pass's sources give no
/// frame from `cut` frames after the seeds' key: the pass gives the forward spans up.
pub(crate) fn wands_scene(cut: Option<i64>) -> (Harness<'static, KtApp>, WandsScene) {
    let (mut h, clip) = crate::layout_tests::harness_geom_ctl_file();
    let owner = MaskOwner::Picture(clip);
    let c = h.state().model.clip(clip).cloned().expect("event");
    let step = h.state().player.video_grid().frame_step();
    let key_at = h.state().mask_curve_at(owner);
    // the disc goes five frames after the seed's frame
    let gone = key_at.0 + 5 * step;
    let opener: kt_engine::wand_follow::Open = std::sync::Arc::new(move |p| {
        let named = kt_media::factory::open_pseudo(p)?.ok()?;
        let disc = GoneDisc { info: named.info().clone(), ident: named.identity(), gone };
        Some(match cut {
            Some(frames) => Box::new(CutSource { inner: Box::new(disc), from: key_at.0 + frames * step }) as Box<dyn kt_media::MediaSource>,
            None => Box::new(disc),
        })
    });
    h.state().player.wand_follow().set_config(Some(kt_engine::wand_follow::Config {
        open: opener,
        root: None,
        executor: Some(std::sync::Arc::new(kt_gpu::wand_engine)),
    }));
    // a following wand on the event: one seed on the disc, keyed where it is put
    preview_menu(&mut h, crate::i18n::tr(crate::i18n::k::masks::WAND));
    let s = at(&h, owner, (0.5, 0.5));
    click_at(&mut h, s, egui::Modifiers::NONE);
    let wand = picture(&h, clip)[0].clone();
    // a static wand on the track (D8.2)
    let tid = h.state().model.project().track_at(kt_model::LaneKind::Video, c.lane).unwrap().id;
    let still = Mask { auto: Vec::new(), ..wand.clone() };
    assert!(h.state_mut().apply(Command::SetTrackMasks { id: tid, masks: vec![still] }), "the track took no wand");
    // a following wand on a composition's instance (D9.1): the scene's third event, collapsed
    h.state_mut().selected.clear();
    h.state_mut().selected.insert(kt_model::ClipId(3));
    h.state_mut().collapse_selection();
    h.step();
    let inst = {
        let p = h.state().model.project();
        p.clips.iter().find(|e| matches!(p.source(e.media), Some(kt_model::Source::Seq(_)))).map(|e| e.id).expect("the collapse made no instance")
    };
    let mut masks = h.state().model.clip(inst).unwrap().masks.clone();
    masks.picture = vec![wand.clone()];
    assert!(h.state_mut().apply(Command::SetMasks { id: inst, masks }), "the instance took no wand");
    // the instance's mask row is open, as the delta's PATH has it
    h.state_mut().open_fx_editor(inst);
    if let Some(ed) = h.state_mut().fx_editors.first_mut() {
        ed.selected.insert(inst, crate::widgets::ChainSel::Lead);
    }
    for _ in 0..4 {
        h.step();
    }
    let r = h.get_by_label(crate::i18n::tr(crate::i18n::k::masks::MODE_SUBTRACT)).rect();
    wheel_down(&mut h, r.center() - egui::vec2(0.0, 120.0));
    let key_tl = kt_model::clip_timeline_at(c.source_in, c.start, c.duration, c.reversed, step, key_at);
    (h, WandsScene { clip, inst, mask: wand.id, key_tl })
}

/// The file's wand tolerance set to `tol` (the row's numeric field is the paired way; the scene writes the model
/// once, as that field's edit lands).
fn set_tol(h: &mut Harness<'_, KtApp>, clip: kt_model::ClipId, tol: f64) {
    let mut m = h.state().model.clip(clip).expect("the clip").masks.clone();
    if let MaskShape::Wand { tol: t, .. } = &mut m.list_mut(None)[0].shape {
        *t = tol;
    }
    m.canonicalize();
    h.state_mut().apply_coalesced(Command::SetMasks { id: clip, masks: m }, 1);
    h.step();
}

/// Test t4855 (wand-rework D5): the ring is grabbed clear of the seed. The HANDLE keeps the clear offset
/// (2.5 × GRAB) at every tolerance; the press ON the circle at tolerance 0 takes the tolerance and the drag is
/// relative from the press (a grab inside the drawn radius does not jump it); the seed keeps its dot core — a
/// press within the drawn dot's reach moves the SEED; a click within GRAB of the circle adds no seed; a click
/// beyond the band adds one.
/// - **PATH** arm the wand, click an object → the tolerance 0 → the handle sits 2.5 × GRAB right of the seed → a
///   drag from it widens the tolerance and makes no seed → a press on the circle dragged outward widens from the
///   press, the seed stays → a press at the seed's dot dragged moves the seed → a click on the band adds nothing →
///   a click past the band adds a seed
#[test]
fn t4855_the_ring_is_grabbed_from_the_circle() {
    if crate::layout_tests::no_device() {
        return;
    }
    let (mut h, clip) = crate::layout_tests::harness_geom_ctl();
    let owner = MaskOwner::Picture(clip);
    preview_menu(&mut h, crate::i18n::tr(crate::i18n::k::masks::WAND));
    let n = egui::Modifiers::NONE;
    let s = at(&h, owner, (0.4, 0.5));
    click_at(&mut h, s, n);
    assert_eq!(picture(&h, clip).len(), 1, "the click made no wand");
    let clear = crate::geomctl::GRAB * 2.5;
    // the handle keeps the clear offset: a drag from its place takes the tolerance and makes no seed
    set_tol(&mut h, clip, 0.0);
    let depth = h.state().model.undo_depth();
    drag(&mut h, s + egui::vec2(clear, 0.0), s + egui::vec2(clear + 30.0, 0.0), n);
    let ms = picture(&h, clip);
    assert_eq!(ms.len(), 1, "a drag from the handle's clear offset made a seed");
    assert!(matches!(&ms[0].shape, MaskShape::Wand { tol, .. } if *tol > 20.0), "the handle's drag did not widen the tolerance");
    assert_eq!(h.state().model.undo_depth(), depth + 1, "the handle's drag is one step");
    // the press inside the band, off the circle, drags RELATIVE from the press: 0 + (40 - 14) / 0.9
    set_tol(&mut h, clip, 0.0);
    drag(&mut h, s + egui::vec2(14.0, 0.0), s + egui::vec2(40.0, 0.0), n);
    let ms = picture(&h, clip);
    assert_eq!(ms.len(), 1, "the band's drag made a seed");
    let MaskShape::Wand { seeds, tol, .. } = &ms[0].shape else { panic!("not a wand") };
    assert!((26.0..=32.0).contains(tol), "the band's drag is not relative from the press: {tol}");
    assert!((seeds[0].x - 0.4).abs() < 0.02, "the seed moved with the ring: {:?}", seeds[0]);
    // the seed's dot core: a press within the drawn dot's reach moves the SEED (the drag keys the seed's row at
    // the cursor, so the position is read EVALUATED at that cursor)
    set_tol(&mut h, clip, 0.0);
    let at_tick = h.state().mask_curve_at(owner);
    drag(&mut h, s + egui::vec2(5.0, 0.0), s + egui::vec2(25.0, 0.0), n);
    let evaluated = picture(&h, clip)[0].at(at_tick);
    let MaskShape::Wand { seeds, .. } = &evaluated.shape else { panic!("not a wand") };
    assert!(seeds[0].x > 0.42, "a press at the seed's dot took the tolerance instead: {:?}", seeds[0]);
    // the click window: a click within GRAB of the circle adds nothing; a click beyond the band adds one. The
    // seed sits where the dot-core drag keyed it, and the handle with it: both clicks are computed from the
    // seed's CURRENT place (the evaluated position at the cursor, where the drag keyed it)
    set_tol(&mut h, clip, 0.0);
    let at_tick = h.state().mask_curve_at(owner);
    let seed_now = {
        let evaluated = picture(&h, clip)[0].at(at_tick);
        let MaskShape::Wand { seeds, .. } = &evaluated.shape else { panic!("not a wand") };
        at(&h, owner, (seeds[0].x, seeds[0].y))
    };
    click_at(&mut h, seed_now + egui::vec2(14.0, 0.0), n);
    let MaskShape::Wand { seeds, .. } = &picture(&h, clip)[0].shape else { panic!("not a wand") };
    assert_eq!(seeds.len(), 1, "a click on the band added a seed");
    click_at(&mut h, seed_now + egui::vec2(85.0, 0.0), n);
    let MaskShape::Wand { seeds, .. } = &picture(&h, clip)[0].shape else { panic!("not a wand") };
    assert_eq!(seeds.len(), 2, "a click past the band added no seed");
}

/// Test t4856 (wand-rework D6): a seed drag shapes the preview live and lands as ONE history step with ONE key at
/// the cursor's frame, and the pass lays once at the release — not every tick's build.
/// - **PATH** pause on the object → drag the seed slowly across the picture → the outline follows the pointer →
///   release → the row's progress appears once, then the outline stands at the new place → Ctrl+Z → one step back
#[test]
fn t4856_a_seed_drag_lands_once_at_the_release() {
    if crate::layout_tests::no_device() {
        return;
    }
    // the FILE scene, and the pass CONFIGURED: the wand's follow rides `set_persistent_cache`
    // (wand-follow 3.0), which the generic harness never calls - without it the pass is not
    // active, nothing is ever laid, and the drag's one-lay assertion would wait for nothing
    let (mut h, clip) = crate::layout_tests::harness_geom_ctl_file();
    h.state_mut().set_persistent_cache();
    h.step();
    let owner = MaskOwner::Picture(clip);
    preview_menu(&mut h, crate::i18n::tr(crate::i18n::k::masks::WAND));
    let n = egui::Modifiers::NONE;
    let s = at(&h, owner, (0.4, 0.5));
    click_at(&mut h, s, n);
    let deadline = kt_time::test_deadline();
    let shape = picture(&h, clip)[0].shape.clone();
    loop {
        h.step();
        if kt_fx::wand::contours_shown(&shape).is_some_and(|c| !c.is_empty()) {
            break;
        }
        assert!(std::time::Instant::now() < deadline, "no outline of the wand over the paused frame");
    }
    let depth = h.state().model.undo_depth();
    let f0 = h.state().player.wand_follow().frames_read();
    // a hand that moves the seed through three positions before the release
    h.event(egui::Event::ModifiersChanged(n));
    h.hover_at(s);
    h.step();
    press(&mut h, s, true, n);
    h.step();
    h.hover_at(s + egui::vec2(12.0, 0.0));
    h.step();
    h.hover_at(s + egui::vec2(24.0, 0.0));
    h.step();
    h.hover_at(s + egui::vec2(36.0, 0.0));
    h.step();
    press(&mut h, s + egui::vec2(36.0, 0.0), false, n);
    h.event(egui::Event::PointerGone);
    h.step();
    assert_eq!(h.state().model.undo_depth(), depth + 1, "the drag is one history step");
    let ms = picture(&h, clip);
    let at_tick = h.state().mask_curve_at(owner);
    let evaluated = ms[0].at(at_tick);
    let MaskShape::Wand { seeds, .. } = &evaluated.shape else { panic!("not a wand") };
    assert_eq!(seeds.len(), 1);
    assert!((seeds[0].x - 0.4).abs() > 0.02, "the seed did not move: {:?}", seeds[0]);
    let xs = ms[0].auto.iter().filter(|c| c.param == "s0.x").count();
    assert_eq!(xs, 1, "the drag left {xs} x-keys");
    let f = h.state().player.wand_follow();
    let deadline = kt_time::test_deadline();
    loop {
        match f.mask_state((clip, None, 1)) {
            Some(st) if st.laid => break,
            _ => assert!(std::time::Instant::now() < deadline, "the release's key was never laid"),
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    let grown = f.frames_read() - f0;
    assert!(grown <= 70, "the drag laid {grown} frames - the pass looked inside the drag");
}

/// Test t4944 (the W2 review's MF-2): the pass's gesture gate is applied on EVERY exit of mask_controls. A
/// seek that carries the playhead out of the event mid-press (the owner goes not live) leaves the function at
/// its early return; the release over that frame must still clear the gate, or WandFollow::run parks at it and
/// no wand lays until the playhead returns or Esc.
/// - **PATH** arm the wand, make one, press on the seed and hold → the gate is open → a keyboard jump carries
///   the playhead past the event, the hand still down → release → the gate is closed
#[test]
fn t4944_the_gesture_gate_closes_on_the_release_over_a_gone_owner() {
    if crate::layout_tests::no_device() {
        return;
    }
    let (mut h, clip) = crate::layout_tests::harness_geom_ctl();
    let owner = MaskOwner::Picture(clip);
    preview_menu(&mut h, crate::i18n::tr(crate::i18n::k::masks::WAND));
    let n = egui::Modifiers::NONE;
    let s = at(&h, owner, (0.4, 0.5));
    click_at(&mut h, s, n);
    assert_eq!(picture(&h, clip).len(), 1, "the click made no wand");
    // the hand takes the seed, moves a little and holds: the drag opens and the gate opens with it
    h.event(egui::Event::ModifiersChanged(n));
    h.hover_at(s);
    h.step();
    press(&mut h, s, true, n);
    h.step();
    h.hover_at(s + egui::vec2(8.0, 0.0));
    h.step();
    assert!(h.state().player.wand_follow().paths.is_gesture(), "the gate did not open under the held hand");
    // a keyboard jump carries the playhead past the event mid-press: the owner is not live, the frame leaves
    // mask_controls at its early return
    h.state_mut().nav_jump(true, true, false);
    h.step();
    assert!(!h.state().mask_owner_live(owner), "the jump did not carry the playhead out of the event");
    // the release over the gone owner: the gate must clear on this exit too
    press(&mut h, s, false, n);
    h.event(egui::Event::PointerGone);
    h.step();
    assert!(!h.state().player.wand_follow().paths.is_gesture(), "the release over the gone owner never reached the gate: the pass parks until the playhead returns");
}

// ---- classic-masks-rework: t5111-t5121. Red first: these ran against the code before their
// slices (the probes, the numbers, the rename field, the feather's bottom anchor, the pick
// order and the said states did not exist).

/// The mask row's controls, by the probes the row notes.
fn row_probe(h: &Harness<'_, KtApp>, row: usize, what: &str) -> egui::Rect {
    crate::widgets::field_probe::rect_of(&format!("masks.row.{row}.{what}"))
        .unwrap_or_else(|| panic!("masks.row.{row}.{what} is not drawn"))
}

fn open_row_window(h: &mut Harness<'_, KtApp>, clip: kt_model::ClipId) {
    h.state_mut().open_fx_editor(clip);
    if let Some(ed) = h.state_mut().fx_editors.first_mut() {
        ed.selected.insert(clip, crate::widgets::ChainSel::Lead);
    }
    h.step();
    h.step();
    // the group opens BY ITSELF once the event has a mask (default_open(has_masks)); the blind
    // toggle of open_masks would close it. Click only when the row is genuinely absent THIS
    // frame: the seen probes are cleared first, so a stale rect cannot vouch for the row
    let has = !h.state().model.clip(clip).unwrap().masks.picture.is_empty();
    if !has {
        open_masks(h);
        return;
    }
    crate::widgets::field_probe::clear_seen();
    h.step();
    if crate::widgets::field_probe::rect_of("masks.row.0.invert").is_none() {
        h.get_by_label(crate::i18n::tr(crate::i18n::k::masks::GROUP)).click();
        for _ in 0..15 {
            h.step();
        }
    }
}

fn set_rect_masks(h: &mut Harness<'_, KtApp>, clip: kt_model::ClipId, masks: Vec<Mask>) {
    let mut em = h.state().model.clip(clip).unwrap().masks.clone();
    em.picture = masks;
    h.state_mut().model.apply(Command::SetMasks { id: clip, masks: em }).unwrap();
    h.step();
}

/// Type into the number field probed as `fld` (a click, the text, Enter), as t786 does.
fn type_into_field(h: &mut Harness<'_, KtApp>, fld: &str, text: &str) {
    let lr = crate::widgets::field_probe::rect_of(fld).unwrap_or_else(|| panic!("{fld} is not drawn"));
    let field = lr.center();
    h.hover_at(field);
    h.step();
    for pressed in [true, false] {
        h.event(egui::Event::PointerButton {
            pos: field,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        });
    }
    h.step();
    h.step();
    h.event(egui::Event::Text(text.into()));
    h.step();
    h.key_press(egui::Key::Enter);
    h.step();
    h.step();
}

fn path_verts(m: &Mask) -> usize {
    match &m.shape {
        MaskShape::Path { verts } => verts.len(),
        _ => 0,
    }
}

fn double_click_at(h: &mut Harness<'_, KtApp>, pos: egui::Pos2) {
    h.hover_at(pos);
    h.step();
    for _ in 0..2 {
        press(h, pos, true, egui::Modifiers::NONE);
        h.step();
        press(h, pos, false, egui::Modifiers::NONE);
        h.step();
    }
    h.step();
}

/// t5111: the primitive's shape numbers stand in the row, typing resizes in one step, and a
/// keyed shape keys the typed number at the cursor.
/// - **PATH** draw a rectangle → the Geometry node's Masks group → the row holds Centre X/Y,
///   Width/Height, Rotation, Roundness → type Width 0.5 → the mask half as wide, one step →
///   stopwatch, move the playhead, type Centre X → a key at the new tick
#[test]
fn t5111_the_shape_numbers_stand_in_the_row() {
    if crate::layout_tests::no_device() {
        return;
    }
    let (mut h, clip) = crate::layout_tests::harness_geom_ctl();
    let owner = MaskOwner::Picture(clip);
    preview_menu(&mut h, crate::i18n::tr(crate::i18n::k::masks::RECT));
    let (a, b) = (at(&h, owner, (0.3, 0.3)), at(&h, owner, (0.6, 0.7)));
    drag(&mut h, a, b, egui::Modifiers::NONE);
    open_row_window(&mut h, clip);
    for t in ["lbl.cx", "lbl.cy", "lbl.w", "lbl.h", "lbl.rot", "lbl.round"] {
        assert!(
            crate::widgets::field_probe::rect_of(t).is_some(),
            "the row has no {t} field"
        );
    }
    let depth = h.state().model.undo_depth();
    type_into_field(&mut h, "w", "50");
    let m = picture(&h, clip).remove(0);
    let MaskShape::Rect { w, .. } = m.shape else { panic!("not a rectangle") };
    assert!((w - 0.5).abs() < 0.02, "typing Width did not reach the model: {w}");
    assert_eq!(h.state().model.undo_depth(), depth + 1, "the typed width is one step");
    // the stopwatch, the playhead moves, a typed Centre X keys at the new tick
    h.get_by_label(crate::icons::TIMER).click();
    h.step();
    h.step();
    let c = h.state().model.clip(clip).cloned().unwrap();
    h.state_mut().player.seek(kt_time::Tick(c.start.0 + c.duration.0 / 2 + 9000));
    h.step();
    h.step();
    type_into_field(&mut h, "cx", "20");
    let m = picture(&h, clip).remove(0);
    // a keyed row's value lives in the CURVE: the field edits its key at the cursor
    let ticks = m.path_key_ticks();
    assert_eq!(ticks.len(), 2, "the typed centre is not keyed at the new tick: {ticks:?}");
    let at2 = m.at(ticks[1]);
    assert!((at2.get("cx").unwrap() - 0.2).abs() < 0.02, "the typed centre did not reach the key: {}", at2.get("cx").unwrap_or_default());
    assert_eq!(h.state().model.undo_depth(), depth + 3, "the stopwatch and the typed key are two more steps");
}

/// t5112: the row wraps — at the window every control of both mask rows lies inside it.
/// - **PATH** two masks, the first with a long name → the effects window → the Masks group →
///   the mode words, Invert, the stopwatch, the arrows, the × and every number field are
///   inside the window's rect
#[test]
fn t5112_the_row_wraps_and_every_control_is_inside_the_window() {
    if crate::layout_tests::no_device() {
        return;
    }
    let (mut h, clip) = crate::layout_tests::harness_geom_ctl();
    let long = "A very long mask name that must truncate with an ellipsis";
    set_rect_masks(
        &mut h,
        clip,
        vec![
            Mask::new(1, long, MaskShape::Rect { cx: 0.4, cy: 0.5, w: 0.3, h: 0.4, rot: 0.0, round: 0.0 }),
            Mask::new(2, "Mask 2", MaskShape::Rect { cx: 0.6, cy: 0.5, w: 0.2, h: 0.3, rot: 0.0, round: 0.0 }),
        ],
    );
    open_row_window(&mut h, clip);
    let win = crate::widgets::field_probe::rect_of("win.fx").expect("the effects window probed");
    for t in [
        "lbl.cx",
        "lbl.round",
        "lbl.w",
        "masks.row.0.invert",
        "masks.row.0.key",
        "masks.row.0.delete",
        "masks.row.1.invert",
        "masks.row.1.delete",
    ] {
        let r = crate::widgets::field_probe::rect_of(t).unwrap_or_else(|| panic!("{t} is not drawn"));
        assert!(
            r.right() <= win.right() + 1.0 && r.left() >= win.left() - 1.0,
            "{t} at {r:?} leaves the window's width {win:?}"
        );
    }
    let name = row_probe(&h, 0, "name");
    assert!(name.right() < win.right(), "the long name is not truncated before the window's edge");
}

/// t5113: the row's name renames by a double-click; a taken name is refused; Esc cancels.
/// - **PATH** double-click "Mask 1" → type "Face" → Enter → the row and the model read "Face" →
///   the second mask's name to "Face" → the refusal → Esc from the field → the old name stands
#[test]
fn t5113_the_row_name_renames_by_a_double_click() {
    if crate::layout_tests::no_device() {
        return;
    }
    let (mut h, clip) = crate::layout_tests::harness_geom_ctl();
    with_path(&mut h, clip);
    preview_menu(&mut h, crate::i18n::tr(crate::i18n::k::masks::RECT));
    let (a, b) = (at(&h, MaskOwner::Picture(clip), (0.65, 0.65)), at(&h, MaskOwner::Picture(clip), (0.9, 0.9)));
    drag(&mut h, a, b, egui::Modifiers::NONE);
    open_row_window(&mut h, clip);
    let name0 = row_probe(&h, 0, "name");
    let name0 = row_probe(&h, 0, "name");
    double_click_at(&mut h, name0.center());
    assert!(
        crate::widgets::field_probe::rect_of("masks.row.0.rename").is_some(),
        "the double-click did not open the rename field"
    );
    h.event(egui::Event::Text("Face".into()));
    h.step();
    h.key_press(egui::Key::Enter);
    h.step();
    h.step();
    assert_eq!(picture(&h, clip)[0].name, "Face", "Enter did not apply the name");
    // a name the OTHER mask holds is refused: the field stays, the error is shown, nothing renamed
    double_click_at(&mut h, name0.center());
    assert!(
        crate::widgets::field_probe::rect_of("masks.row.0.rename").is_some(),
        "the second double-click did not open the rename field"
    );
    // the OTHER mask's name as it is (the stem speaks the harness's language)
    let taken = picture(&h, clip)[1].name.clone();
    for ch in taken.chars() {
        h.event(egui::Event::Text(ch.to_string()));
        h.step();
    }
    h.key_press(egui::Key::Enter);
    h.step();
    h.step();
    let names: Vec<String> = picture(&h, clip).iter().map(|m| m.name.clone()).collect();
    assert!(
        h.state().error_status.is_some(),
        "a taken name was accepted in silence: names={names:?}"
    );
    assert_eq!(picture(&h, clip)[0].name, "Face", "the refusal renamed anyway");
    // Esc from the field: the old name stands, the field is gone
    double_click_at(&mut h, name0.center());
    h.event(egui::Event::Text("X".into()));
    h.step();
    key(&mut h, egui::Key::Escape);
    // the probe memory holds the open field's rect: clear it so the check reads THIS frame
    crate::widgets::field_probe::clear_seen();
    h.step();
    assert_eq!(picture(&h, clip)[0].name, "Face", "Esc did not cancel the rename");
    assert!(
        crate::widgets::field_probe::rect_of("masks.row.0.rename").is_none(),
        "the field stayed open"
    );
}

/// t5114: Delete with nothing finer selected deletes the whole mask; with a vertex selected it
/// keeps the vertex verb and its three-points refusal.
/// - **PATH** select a rectangle's body → Delete → the mask is gone, Ctrl+Z brings it back →
///   a three-point path, a vertex selected → Delete → the refusal → a four-point path →
///   Delete → the vertex is gone
#[test]
fn t5114_delete_removes_the_whole_mask_when_nothing_finer_is_selected() {
    if crate::layout_tests::no_device() {
        return;
    }
    let (mut h, clip) = crate::layout_tests::harness_geom_ctl();
    let owner = MaskOwner::Picture(clip);
    preview_menu(&mut h, crate::i18n::tr(crate::i18n::k::masks::RECT));
    let (a, b) = (at(&h, owner, (0.3, 0.3)), at(&h, owner, (0.6, 0.7)));
    drag(&mut h, a, b, egui::Modifiers::NONE);
    // the body selected (a point inside, away from the handles), nothing finer
    let pt0_0 = at(&h, owner, (0.45, 0.5));
    click_at(&mut h, pt0_0, egui::Modifiers::NONE);
    let depth = h.state().model.undo_depth();
    key(&mut h, egui::Key::Delete);
    assert!(picture(&h, clip).is_empty(), "Delete did not remove the whole mask");
    assert_eq!(h.state().model.undo_depth(), depth + 1, "the delete is one step");
    h.state_mut().undo();
    h.step();
    assert_eq!(picture(&h, clip).len(), 1, "undo did not bring the mask back");
    // a vertex selected: the vertex verb; three points keep it
    with_path(&mut h, clip);
    h.state_mut().error_status = None;
    let pt1_0 = at(&h, owner, (0.3, 0.3));
    click_at(&mut h, pt1_0, egui::Modifiers::NONE);
    key(&mut h, egui::Key::Delete);
    assert!(h.state().error_status.is_some(), "the three-points vertex refusal is silent");
    assert_eq!(path_verts(&picture(&h, clip)[0]), 3, "the refusal deleted anyway");
    // a fourth point: the vertex goes
    let m = picture(&h, clip).remove(0);
    let mut m = m;
    if let MaskShape::Path { verts } = &mut m.shape {
        verts.push(Vertex::corner(3, 0.4, 0.85));
    }
    set_rect_masks(&mut h, clip, vec![m]);
    h.state_mut().edit_mask(owner, Some(1));
    h.step();
    h.state_mut().error_status = None;
    let pt2_0 = at(&h, owner, (0.3, 0.3));
    click_at(&mut h, pt2_0, egui::Modifiers::NONE);
    key(&mut h, egui::Key::Delete);
    assert_eq!(path_verts(&picture(&h, clip)[0]), 3, "Delete did not remove the selected vertex");
    assert!(h.state().error_status.is_none(), "a four-point vertex delete refused");
}

/// t5115: the mask's verbs, each asserted from the place a person acts (t253's spirit for a
/// form entity — a Mask is not a `TlEntity`, the timeline's table does not hold it).
/// - **PATH** the row's Rectangle arms the tool → the row's name click selects on the picture →
///   the row's double-click renames → the row's × deletes
#[test]
fn t5115_the_mask_verbs_are_reachable_from_their_places() {
    if crate::layout_tests::no_device() {
        return;
    }
    let (mut h, clip) = crate::layout_tests::harness_geom_ctl();
    with_path(&mut h, clip);
    open_row_window(&mut h, clip);
    // CREATE — the row's tool arms the picture
    h.get_by_label(crate::i18n::tr(crate::i18n::k::masks::RECT)).click();
    h.step();
    h.step();
    assert_eq!(h.state().mask_ctl.as_ref().map(|e| e.tool), Some(MaskTool::Rect), "CREATE: the row's tool did not arm");
    key(&mut h, egui::Key::Escape);
    // EDIT ON THE PICTURE — the row's name click selects the mask there
    let name_r = row_probe(&h, 0, "name");
    click_at(&mut h, name_r.center(), egui::Modifiers::NONE);
    assert_eq!(h.state().mask_ctl.as_ref().and_then(|e| e.mask), Some(1), "EDIT: the row's name did not select on the picture");
    // RENAME — the row's double-click (the ground is t5113)
    let name_r = row_probe(&h, 0, "name");
    double_click_at(&mut h, name_r.center());
    h.event(egui::Event::Text("Renamed".into()));
    h.step();
    h.key_press(egui::Key::Enter);
    h.step();
    h.step();
    assert_eq!(picture(&h, clip)[0].name, "Renamed", "RENAME: the double-click did not rename");
    // DELETE — the row's × (the Delete key's ground is t5114)
    let r = row_probe(&h, 0, "delete");
    click_at(&mut h, r.center(), egui::Modifiers::NONE);
    h.step();
    h.step();
    assert!(picture(&h, clip).is_empty(), "DELETE: the row's × did not delete");
}

/// t5116: the safe creation — a shaky click makes nothing, Esc cancels a draw in its one step,
/// a resize never makes a sliver (the mirror across the centre stays).
/// - **PATH** press, twitch two pixels, release → no mask exists → draw a box, Esc mid-drag →
///   no mask, one Ctrl+Z to before the draw, the tool still armed → drag a corner through the
///   centre → the mask mirrors, no sliver
#[test]
fn t5116_the_creation_is_safe() {
    if crate::layout_tests::no_device() {
        return;
    }
    let (mut h, clip) = crate::layout_tests::harness_geom_ctl();
    let owner = MaskOwner::Picture(clip);
    preview_menu(&mut h, crate::i18n::tr(crate::i18n::k::masks::RECT));
    // (a) a jittered click: two screen pixels of drift
    let p0 = at(&h, owner, (0.3, 0.3));
    let depth = h.state().model.undo_depth();
    h.hover_at(p0);
    h.step();
    press(&mut h, p0, true, egui::Modifiers::NONE);
    h.hover_at(p0 + egui::vec2(1.0, 0.0));
    h.step();
    h.hover_at(p0 + egui::vec2(2.0, 0.0));
    h.step();
    press(&mut h, p0 + egui::vec2(2.0, 0.0), false, egui::Modifiers::NONE);
    h.step();
    h.step();
    assert!(picture(&h, clip).is_empty(), "a jittered click made a mask");
    assert_eq!(h.state().model.undo_depth(), depth, "a jittered click wrote a step");
    assert_eq!(h.state().mask_ctl.as_ref().map(|e| e.tool), Some(MaskTool::Rect), "the jitter disarmed the tool");
    // (b) Esc mid-draw: nothing made, one step to undo, the tool stays armed
    let b = at(&h, owner, (0.6, 0.7));
    h.hover_at(p0);
    h.step();
    press(&mut h, p0, true, egui::Modifiers::NONE);
    h.hover_at(p0 + (b - p0) * 0.25);
    h.step();
    key(&mut h, egui::Key::Escape);
    h.hover_at(b);
    h.step();
    press(&mut h, b, false, egui::Modifiers::NONE);
    h.step();
    h.step();
    assert!(picture(&h, clip).is_empty(), "the Esc'd draw left a mask");
    assert_eq!(h.state().model.undo_depth(), depth + 1, "the draw and its cancel are not one step");
    assert_eq!(h.state().mask_ctl.as_ref().map(|e| e.tool), Some(MaskTool::Rect), "the cancel disarmed the tool");
    h.state_mut().undo();
    h.step();
    assert_eq!(h.state().model.undo_depth(), depth, "Ctrl+Z did not return to before the draw");
    // (c) a corner dragged across the centre mirrors, never a sliver
    preview_menu(&mut h, crate::i18n::tr(crate::i18n::k::masks::RECT));
    let (a, b) = (at(&h, owner, (0.35, 0.35)), at(&h, owner, (0.65, 0.65)));
    drag(&mut h, a, b, egui::Modifiers::NONE);
    assert_eq!(picture(&h, clip).len(), 1, "the box did not draw");
    let corner = at(&h, owner, (0.65, 0.65));
    let mirror = at(&h, owner, (0.15, 0.15));
    drag(&mut h, corner, mirror, egui::Modifiers::NONE);
    let m = picture(&h, clip).remove(0);
    let MaskShape::Rect { w, h: hh, .. } = m.shape else { panic!("not a rectangle") };
    assert!(w > 0.02 && hh > 0.02, "the crossed corner made a sliver: {w}×{hh}");
}

/// t5117: the feather handle hangs BELOW the shape — clear of the corner handle, on the picture
/// at a wide feather, and it does not move while another handle's gesture runs.
/// - **PATH** a rectangle → the diamond hangs below the bottom corner → a press at it takes the
///   feather (the outward-down drag widens it), the corner takes the box → feather 800 → the
///   diamond still on the picture → rotate by the arm → the diamond does not move mid-drag
#[test]
fn t5117_the_feather_handle_hangs_below() {
    if crate::layout_tests::no_device() {
        return;
    }
    let (mut h, clip) = crate::layout_tests::harness_geom_ctl();
    let owner = MaskOwner::Picture(clip);
    preview_menu(&mut h, crate::i18n::tr(crate::i18n::k::masks::RECT));
    let (a, b) = (at(&h, owner, (0.3, 0.3)), at(&h, owner, (0.6, 0.7)));
    drag(&mut h, a, b, egui::Modifiers::NONE);
    let feather = |h: &Harness<'_, KtApp>| crate::widgets::field_probe::rect_of("mask.feather").expect("the feather handle is drawn");
    let f0 = feather(&h);
    let bottom = at(&h, owner, (0.6, 0.7));
    assert!(f0.center().y > bottom.y, "the feather handle is not below the shape: {:?} vs {bottom:?}", f0.center());
    // a press at it takes the feather: the outward-down drag widens it, the box keeps its size
    let (w0, h0) = match picture(&h, clip)[0].shape {
        MaskShape::Rect { w, h: hh, .. } => (w, hh),
        _ => panic!("not a rectangle"),
    };
    drag(&mut h, f0.center(), f0.center() + egui::vec2(0.0, 10.0), egui::Modifiers::NONE);
    let m = picture(&h, clip).remove(0);
    assert!(m.feather > 2.0, "the outward-down drag did not widen the feather: {}", m.feather);
    let MaskShape::Rect { w, h: hh, .. } = m.shape else { panic!("not a rectangle") };
    assert!((w - w0).abs() < 0.01 && (hh - h0).abs() < 0.01, "the feather drag resized the box");
    // the corner takes the box: the drag at the bottom-right corner resizes; the feather keeps
    // the value the outward drag had set (the box drag never touches it)
    let f_after_feather = picture(&h, clip)[0].feather;
    let w_cur = match picture(&h, clip)[0].shape {
        MaskShape::Rect { w, .. } => w,
        _ => panic!("not a rectangle"),
    };
    drag(&mut h, bottom, bottom + egui::vec2(12.0, 12.0), egui::Modifiers::NONE);
    let m = picture(&h, clip).remove(0);
    let MaskShape::Rect { w, .. } = m.shape else { panic!("not a rectangle") };
    assert!(w > w_cur, "the corner drag did not resize");
    assert!(
        (m.feather - f_after_feather).abs() < 0.01,
        "the corner drag touched the feather: {} vs {}",
        m.feather,
        f_after_feather
    );
    // feather 800: the handle stays on the picture; a rotation drag does not move it mid-drag
    let mut m = picture(&h, clip).remove(0);
    m.feather = 800.0;
    set_rect_masks(&mut h, clip, vec![m]);
    h.state_mut().edit_mask(owner, Some(1));
    h.step();
    h.step();
    let f1 = feather(&h);
    let pic = crate::widgets::field_probe::rect_of("mask.picture").expect("the picture probed");
    assert!(pic.contains(f1.center()), "the wide feather's handle left the picture: {:?}", f1.center());
    let rot = crate::widgets::field_probe::rect_of("mask.rot").expect("the rotation arm is drawn");
    let rp = rot.center();
    h.hover_at(rp);
    h.step();
    press(&mut h, rp, true, egui::Modifiers::NONE);
    h.hover_at(rp - egui::vec2(14.0, 0.0));
    h.step();
    let f2 = feather(&h);
    h.hover_at(rp - egui::vec2(28.0, 0.0));
    h.step();
    let f3 = feather(&h);
    press(&mut h, rp - egui::vec2(28.0, 0.0), false, egui::Modifiers::NONE);
    h.step();
    assert!(f2.intersects(f1) || f2.center().distance(f1.center()) < 1.0, "the diamond moved mid-rotation: {f1:?} -> {f2:?}");
    assert!(f3.center().distance(f1.center()) < 1.0, "the diamond drifted mid-rotation: {f1:?} -> {f3:?}");
}

/// t5118: the feather drag reads the edge's outward normal — outward on a rotated shape too.
/// - **PATH** a rectangle rotated 45° → drag the diamond away from the shape along its own
///   normal → the feather widens → reset → the same-length drag across the normal → little
#[test]
fn t5118_the_feather_drag_reads_the_edge_normal() {
    if crate::layout_tests::no_device() {
        return;
    }
    let (mut h, clip) = crate::layout_tests::harness_geom_ctl();
    let owner = MaskOwner::Picture(clip);
    set_rect_masks(
        &mut h,
        clip,
        vec![Mask::new(1, "Mask 1", MaskShape::Rect { cx: 0.5, cy: 0.5, w: 0.4, h: 0.3, rot: 45.0, round: 0.0 })],
    );
    h.state_mut().edit_mask(owner, Some(1));
    h.step();
    h.step();
    let feather = |h: &Harness<'_, KtApp>| crate::widgets::field_probe::rect_of("mask.feather").expect("the feather handle is drawn");
    // the outward normal, from the handle's own two places: feather 0 and feather 200 put the
    // diamond at anchor + normal * clamp(d, 18, 60) — 200 clears the clamp and moves it
    let fp1 = feather(&h);
    let mut m = picture(&h, clip).remove(0);
    m.feather = 200.0;
    set_rect_masks(&mut h, clip, vec![m]);
    h.state_mut().edit_mask(owner, Some(1));
    h.step();
    h.step();
    let fp2 = feather(&h);
    let delta = fp2.center() - fp1.center();
    let dir = delta / delta.length();
    assert!((delta.y) > 0.0, "the handle did not move outward (down) with the feather");
    // reset, then drag ALONG the normal: the feather widens
    let mut m = picture(&h, clip).remove(0);
    m.feather = 0.0;
    set_rect_masks(&mut h, clip, vec![m]);
    h.state_mut().edit_mask(owner, Some(1));
    h.step();
    h.step();
    let fp = feather(&h);
    drag(&mut h, fp.center(), fp.center() + dir * 25.0, egui::Modifiers::NONE);
    let along = picture(&h, clip)[0].feather;
    assert!(along > 8.0, "the outward drag along the normal did not widen: {along}");
    // the same-length drag ACROSS the normal changes it little
    let mut m = picture(&h, clip).remove(0);
    m.feather = 0.0;
    set_rect_masks(&mut h, clip, vec![m]);
    h.state_mut().edit_mask(owner, Some(1));
    h.step();
    h.step();
    let fp = feather(&h);
    let perp = egui::vec2(-dir.y, dir.x);
    drag(&mut h, fp.center(), fp.center() + perp * 25.0, egui::Modifiers::NONE);
    let across = picture(&h, clip)[0].feather;
    assert!(across < along / 2.0, "the drag across the normal widened as much: {across} vs {along}");
}

/// t5119: the click takes the FIRST row of the combine order; the selected mask's name stands
/// at its outline; the pen's first point shows the closing ring.
/// - **PATH** two overlapping rectangles, the second subtracts → a click on the overlap selects
///   the first row, its name painted at the outline → the pen's three points → the ring at the
///   first point, the click closes
#[test]
fn t5119_the_click_takes_the_first_row_and_the_name_stands_on_the_outline() {
    if crate::layout_tests::no_device() {
        return;
    }
    let (mut h, clip) = crate::layout_tests::harness_geom_ctl();
    let owner = MaskOwner::Picture(clip);
    preview_menu(&mut h, crate::i18n::tr(crate::i18n::k::masks::RECT));
    let (pt3_0, pt3_1) = (at(&h, owner, (0.25, 0.25)), at(&h, owner, (0.55, 0.55)));
    drag(&mut h, pt3_0, pt3_1, egui::Modifiers::NONE);
    preview_menu(&mut h, crate::i18n::tr(crate::i18n::k::masks::RECT));
    let (pt4_0, pt4_1) = (at(&h, owner, (0.45, 0.45)), at(&h, owner, (0.75, 0.75)));
    drag(&mut h, pt4_0, pt4_1, egui::Modifiers::NONE);
    open_row_window(&mut h, clip);
    let r0 = row_probe(&h, 0, "invert");
    wheel_down(&mut h, r0.center());
    // the SECOND row's word: both rows hold the same four words
    h.get_all_by_label(crate::i18n::tr(crate::i18n::k::masks::MODE_SUBTRACT))
        .nth(1)
        .expect("the second row's mode words")
        .click();
    h.step();
    h.step();
    assert_eq!(picture(&h, clip)[1].mode, kt_model::MaskMode::Subtract, "the second row's mode did not set");
    h.state_mut().fx_editors.clear();
    h.step();
    // the overlap click: the FIRST row (the top of the combine order)
    let pt5_0 = at(&h, owner, (0.5, 0.5));
    click_at(&mut h, pt5_0, egui::Modifiers::NONE);
    assert_eq!(h.state().mask_ctl.as_ref().and_then(|e| e.mask), Some(1), "the click did not take the first row");
    // the name painted at the outline (inside the picture, a painted text)
    let pic = crate::widgets::field_probe::rect_of("mask.picture").expect("the picture probed");
    // the name tag: probed where the overlay paints it (paint only)
    let tag = crate::widgets::field_probe::rect_of("mask.tag")
        .expect("the selected mask's name is not painted at its outline");
    assert!(pic.intersects(tag), "the name tag left the picture: {tag:?} pic={pic:?}");
    // the pen's closing ring
    preview_menu(&mut h, crate::i18n::tr(crate::i18n::k::masks::PEN));
    let n = egui::Modifiers::NONE;
    for p in [(0.2, 0.2), (0.5, 0.15), (0.55, 0.4)] {
        let s = at(&h, owner, p);
        click_at(&mut h, s, n);
    }
    let first = at(&h, owner, (0.2, 0.2));
    h.hover_at(first);
    h.step();
    assert!(crate::widgets::field_probe::rect_of("mask.pen.ring").is_some(), "the closing ring is not drawn at the first point");
    click_at(&mut h, first, n);
    assert_eq!(picture(&h, clip).len(), 3, "the ring's click did not close the path");
}

/// t5120: the states said — a press during playback refuses in the error style; the tools are
/// disabled with a reason off the playhead; the corner keeps the standing words while armed.
/// - **PATH** play → press the picture with a tool armed → the error words, nothing created →
///   the playhead off the event → the tools grey, the hover says why, the click does not arm →
///   armed and the playhead moved away → the corner words stand
#[test]
fn t5120_the_mask_states_are_said() {
    if crate::layout_tests::no_device() {
        return;
    }
    let (mut h, clip) = crate::layout_tests::harness_geom_ctl();
    let owner = MaskOwner::Picture(clip);
    preview_menu(&mut h, crate::i18n::tr(crate::i18n::k::masks::RECT));
    let (pt7_0, pt7_1) = (at(&h, owner, (0.3, 0.3)), at(&h, owner, (0.6, 0.7)));
    drag(&mut h, pt7_0, pt7_1, egui::Modifiers::NONE);
    // the pause refusal
    h.state_mut().player.play();
    h.step();
    h.state_mut().error_status = None;
    let pt8_0 = at(&h, owner, (0.8, 0.8));
    click_at(&mut h, pt8_0, egui::Modifiers::NONE);
    assert!(h.state().error_status.is_some(), "a press during playback was refused in silence");
    assert_eq!(picture(&h, clip).len(), 1, "the press during playback created a mask");
    h.state_mut().player.pause();
    h.step();
    // the tools off the playhead: grey, the hover says why, the click does not arm
    let c = h.state().model.clip(clip).cloned().unwrap();
    h.state_mut().player.seek(kt_time::Tick(c.start.0 + c.duration.0 + 90_000));
    h.step();
    h.step();
    open_row_window(&mut h, clip);
    let r = crate::widgets::field_probe::rect_of("masks.tool.rect")
        .unwrap_or_else(|| panic!("the tools are not drawn off the playhead"));
    let tool_was = h.state().mask_ctl.as_ref().map(|e| e.tool);
    click_at(&mut h, r.center(), egui::Modifiers::NONE);
    h.step();
    h.step();
    assert_eq!(h.state().mask_ctl.as_ref().map(|e| e.tool), tool_was, "the greyed tool armed");
    // the pause refusal's error word still lives and outweights the hover — clear it so the
    // greyed button's own hint is what the status line says
    h.state_mut().error_status = None;
    h.hover_at(r.center());
    h.step();
    h.step();
    let why = crate::i18n::tr(crate::i18n::k::masks::OFF_TARGET_HINT).to_string();
    assert!(
        crate::reach_tests::painted_texts(&h).iter().any(|t| t.src.contains(&why)),
        "the greyed tool's hover does not say why"
    );
    h.state_mut().fx_editors.clear();
    h.step();
    // armed and the playhead moved away: the corner words stand
    h.state_mut().player.seek(kt_time::Tick(c.start.0 + c.duration.0 / 2));
    h.step();
    preview_menu(&mut h, crate::i18n::tr(crate::i18n::k::masks::ELLIPSE));
    h.state_mut().player.seek(kt_time::Tick(c.start.0 + c.duration.0 + 90_000));
    h.step();
    h.step();
    let words = crate::i18n::tr(crate::i18n::k::masks::NO_TARGET).to_string();
    assert!(
        crate::reach_tests::painted_texts(&h).iter().any(|t| t.src.contains(&words)),
        "the corner does not keep the standing words while armed off the playhead"
    );
}

/// t5121: the words of the classic masks exist in all five catalogs, each within the length rule.
#[test]
fn t5121_the_classic_mask_words_are_in_every_catalog() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("i18n");
    let section = |lang: &str| -> Vec<(String, String)> {
        let text = std::fs::read_to_string(dir.join(format!("{lang}.toml"))).unwrap();
        let mut on = false;
        let mut out = Vec::new();
        for l in text.lines() {
            if l.starts_with('[') {
                on = l.trim() == "[masks]";
                continue;
            }
            if on && let Some((k, v)) = l.split_once(" = ") {
                out.push((k.trim().to_string(), v.trim().trim_matches('"').to_string()));
            }
        }
        out
    };
    let en = section("en");
    for key in ["pause_first", "off_target_hint", "rename_hint", "rename_taken", "falloff_hint"] {
        let (k, v) = en.iter().find(|(k, _)| k == key).unwrap_or_else(|| panic!("en: masks.{key} is missing"));
        assert!(v.len() <= 160, "en: masks.{k} is {} characters", v.len());
    }
    assert!(
        en.iter().any(|(k, v)| k == "hint_feather" && v.contains("along the edge")),
        "en: hint_feather is not the edge's word"
    );
    for lang in ["ru", "es", "zh-Hans", "ar"] {
        let keys: Vec<String> = section(lang).into_iter().map(|(k, _)| k).collect();
        let en_keys: Vec<String> = en.iter().map(|(k, _)| k.clone()).collect();
        assert_eq!(keys, en_keys, "{lang}: the masks section differs from English");
    }
}

/// The status line's notes (`status`, `error_status`) are live for `STATUS_TTL_MS` and wake once at their
/// expiry so the line switches honestly (the program's sanctioned clock, `rest_wake`): a rest measurement
/// waits them out first.
fn wait_status_notes_out(h: &mut Harness<'_, KtApp>) {
    let ttl = crate::app::STATUS_TTL_MS as u128;
    let deadline = kt_time::test_deadline();
    loop {
        let live = |f: &Option<(String, std::time::Instant)>| f.as_ref().is_some_and(|(_, at)| at.elapsed().as_millis() < ttl);
        let pending = live(&h.state().status) || live(&h.state().error_status);
        if !pending {
            return;
        }
        assert!(std::time::Instant::now() < deadline, "the status line's notes never expired");
        std::thread::sleep(Duration::from_millis(200));
        h.step();
    }
}

/// Test t4857 (wand-rework D7, task 2.3): the armed tool speaks in the MODE slot — the wand's gestures stand
/// in the status line while the pointer is off the picture and nothing is hovered, and a hover keeps its
/// priority over the line. The idle half (task 3.3): armed and untouched, the program rests — no frame asked.
/// - **PATH** arm the wand from the preview's menu → move the pointer off the picture, over nothing → the
///   status line reads the wand's gestures → move it over the seed → the seed's hint takes the line
#[test]
fn t4857_the_armed_tool_speaks_in_the_mode_slot() {
    if crate::layout_tests::no_device() {
        return;
    }
    let (mut h, clip) = crate::layout_tests::harness_geom_ctl();
    let owner = MaskOwner::Picture(clip);
    // the DISARMED rest of the same scene, read first: the arm must add no ask (see the idle half below)
    h.event(egui::Event::PointerGone);
    h.step();
    h.step();
    let disarmed_rest = h
        .output()
        .viewport_output
        .get(&egui::ViewportId::ROOT)
        .map(|o| o.repaint_delay)
        .unwrap_or(std::time::Duration::MAX);
    preview_menu(&mut h, crate::i18n::tr(crate::i18n::k::masks::WAND));
    // the scene's sync note ("unknown synth pattern: synth:1") is live for STATUS_TTL_MS and a message wins
    // the line — the contract's own rule: wait it out, then the mode slot speaks
    wait_status_notes_out(&mut h);
    // off the picture, over nothing that hints: the status bar's empty stretch (the harness window 1440x860,
    // the status bar's 20 px at the bottom)
    h.hover_at(egui::pos2(500.0, 850.0));
    h.step();
    let (text, kind) = h.state().status_line_shown.clone();
    assert_eq!(kind, crate::app::HintKind::Mode, "off the picture the armed wand owns the mode slot: {text:?}");
    assert_eq!(text, crate::i18n::tr(crate::i18n::k::masks::MODE_WAND), "the wand's gestures in the mode slot: {text:?}");
    // over the seed the hover wins (the priority hover -> mode)
    let s = at(&h, owner, (0.4, 0.5));
    click_at(&mut h, s, egui::Modifiers::NONE);
    h.hover_at(s);
    h.step();
    let (text, kind) = h.state().status_line_shown.clone();
    assert_eq!(kind, crate::app::HintKind::Hover, "the seed's hover keeps the line: {text:?}");
    assert_eq!(text, crate::i18n::tr(crate::i18n::k::masks::HINT_SEED), "the seed's hint: {text:?}");
    // the idle half (task 3.3): the ARM ADDS NO ASK — the same scene at rest measures the same delay armed
    // and disarmed, so the mode slot and the run ask cost nothing at rest. The scene's own baseline ask (0 ns
    // on this harness, armed or not — the three-clip geom scene, pre-existing) is found-defects 1477's
    wait_status_notes_out(&mut h);
    h.event(egui::Event::PointerGone);
    std::thread::sleep(Duration::from_millis(100));
    h.step();
    h.step();
    let armed_rest = h
        .output()
        .viewport_output
        .get(&egui::ViewportId::ROOT)
        .map(|o| o.repaint_delay)
        .unwrap_or(std::time::Duration::MAX);
    assert_eq!(armed_rest, disarmed_rest, "the armed wand changes the program's rest: armed {armed_rest:?}, disarmed {disarmed_rest:?}");
}

/// Test t4858 (wand-rework D8, task 3.1): the row's click-to time names the RUN the frame on screen stands
/// in (`state_at_frame`), not the standing word's own time — two occlusions, two runs: the playhead inside
/// the second run clicks to ITS start, the playhead outside any run clicks to the earliest loss (the row's
/// standing word keeps the earliest either way).
/// - **PATH** a disc hidden twice → the row says the earliest loss → stand inside the second hiding and click
///   the row's word → the playhead goes to the second run's start → stand past both and click → the playhead
///   goes to the earliest loss
#[test]
fn t4858_the_row_s_click_takes_the_run_the_frame_stands_in() {
    if crate::layout_tests::no_device() {
        return;
    }
    let (mut h, clip) = crate::layout_tests::harness_geom_ctl_file();
    h.state_mut().set_persistent_cache();
    h.step();
    let owner = MaskOwner::Picture(clip);
    let c = h.state().model.clip(clip).cloned().expect("event");
    let step = h.state().player.video_grid().frame_step();
    // two occlusions on the material's frame grid (the scene's event is [0, 50000) ticks, the cursor at 25000):
    // frames 10-11 hidden, frames 12-13 visible (the re-find's two running frames), frames 14-15 hidden, frame
    // 16 visible past them
    let hide = vec![(10 * step, 12 * step), (14 * step, 16 * step)];
    let Some(kt_model::Source::File(file)) = h.state().model.project().source(c.media) else {
        panic!("scene guard: the event plays a file")
    };
    let opener: kt_engine::wand_follow::Open = std::sync::Arc::new(move |p| {
        let named = kt_media::factory::open_pseudo(p)?.ok()?;
        Some(Box::new(HidingDisc { info: named.info().clone(), ident: named.identity(), hide: hide.clone() }) as Box<dyn kt_media::MediaSource>)
    });
    h.state().player.wand_follow().set_config(Some(kt_engine::wand_follow::Config {
        open: opener,
        root: None,
        executor: Some(std::sync::Arc::new(kt_gpu::wand_engine)),
    }));
    preview_menu(&mut h, crate::i18n::tr(crate::i18n::k::masks::WAND));
    let s = at(&h, owner, (0.5, 0.5));
    click_at(&mut h, s, egui::Modifiers::NONE);
    let m = picture(&h, clip)[0].clone();
    let fps = h.state().model.project().settings.fps;
    let tl = |k: i64| kt_model::clip_timeline_at(c.source_in, c.start, c.duration, c.reversed, step, kt_time::Tick(k));
    // the pass lays; the row's standing word is the earliest loss
    let deadline = kt_time::test_deadline();
    let lost = loop {
        h.step();
        let st = h.state().player.wand_follow().mask_state((clip, None, m.id));
        if let Some(t) = st.filter(|s| s.laid).and_then(|s| s.lost_at) {
            break t;
        }
        assert!(std::time::Instant::now() < deadline, "the wand's spans were never laid with a loss: {st:?}");
    };
    assert!((lost.0 - tl(10 * step).0).abs() <= step, "the earliest loss is the first hiding: {lost:?}");
    h.state_mut().open_fx_editor(clip);
    if let Some(ed) = h.state_mut().fx_editors.first_mut() {
        ed.selected.insert(clip, crate::widgets::ChainSel::Lead);
    }
    for _ in 0..4 {
        h.step();
    }
    let r = h.get_by_label(crate::i18n::tr(crate::i18n::k::masks::MODE_SUBTRACT)).rect();
    wheel_down(&mut h, r.center() - egui::vec2(0.0, 120.0));
    let said = crate::tf!(crate::i18n::k::masks::FOLLOW_LOST, crate::util::format_timecode(lost, fps));
    assert!(h.query_by_label(&said).is_some(), "the row's standing word is the earliest loss: {said:?}");
    // the playhead inside the SECOND run: the click goes to the second run's start
    h.state_mut().player.seek(tl(15 * step));
    h.step();
    h.get_by_label(&said).click();
    h.step();
    h.step();
    let now = h.state().player.transport.playhead();
    assert!(
        (now.0 - tl(14 * step).0).abs() < step / 2,
        "the click inside the second run went to {now:?}, its start is {:?}",
        tl(14 * step)
    );
    // the playhead outside any run, in the re-found gap (the re-find commits at frame 13: frames 10-12 stay
    // lost, 13 on is found): the click goes to the standing word's own time
    h.state_mut().player.seek(tl(13 * step));
    h.step();
    h.get_by_label(&said).click();
    h.step();
    h.step();
    let now = h.state().player.transport.playhead();
    assert!((now.0 - lost.0).abs() < step / 2, "the click outside the runs went to {now:?}, the word's time is {lost:?}");
    // the corner line (3.1's line half): inside the hidden run it stands over the picture's lower corner with
    // the run's start, and a click on it goes to that run's start; in the re-found gap it is gone — a frame
    // the follow holds again carries no loss line. The Geometry node's window is closed first: it floats over
    // the picture's corner and a floating window takes the pointer from everything under it
    h.state_mut().fx_editors.clear();
    h.step();
    h.state_mut().player.seek(tl(15 * step));
    h.step();
    let chip = crate::widgets::field_probe::rect_of("preview.wand_state");
    assert!(chip.is_some(), "the corner line stands inside the hidden run");
    if let Some(c) = chip {
        click_at(&mut h, c.center(), egui::Modifiers::NONE);
        h.step();
        h.step();
        let now = h.state().player.transport.playhead();
        let seeds = match &picture(&h, clip)[0].shape {
            MaskShape::Wand { seeds, .. } => seeds.len(),
            _ => 0,
        };
        eprintln!("PROBE-CORNER now={now:?} want={:?} seeds={seeds} chip={c:?}", tl(14 * step));
        assert!(
            (now.0 - tl(14 * step).0).abs() < step / 2,
            "the corner's click went to {now:?}, the run's start is {:?}",
            tl(14 * step)
        );
    }
    crate::widgets::field_probe::clear_seen();
    h.state_mut().player.seek(tl(13 * step));
    h.step();
    assert!(
        crate::widgets::field_probe::rect_of("preview.wand_state").is_none(),
        "the corner line stands over a frame the follow holds again"
    );
}

/// Test t4859's app half (wand-rework D8, task 3.1): the mixed case names the EARLIER cause — a tracking loss
/// on T1 and a stop on T2, T1 < T2, the row says "Lost at T1" (before the split it said the given-up word with
/// the loss's time). The engine half is t4859 in kt-engine.
/// - **PATH** the disc leaves the picture at T1 and the file ends at T2 past it → the row reads the loss's word
///   with the loss's time in the error style
#[test]
fn t4859_the_mixed_case_names_the_earlier_cause() {
    if crate::layout_tests::no_device() {
        return;
    }
    let (mut h, clip) = crate::layout_tests::harness_geom_ctl_file();
    h.state_mut().set_persistent_cache();
    h.step();
    let owner = MaskOwner::Picture(clip);
    let c = h.state().model.clip(clip).cloned().expect("event");
    let step = h.state().player.video_grid().frame_step();
    // the disc leaves from material frame 11 (the tracking loss T1) and the source gives no frame from frame 14
    // (the cut T2); the scene's event is [0, 50000) ticks with the cursor at 25000
    let (gone, fail) = (11 * step, 14 * step);
    let opener: kt_engine::wand_follow::Open = std::sync::Arc::new(move |p| {
        let named = kt_media::factory::open_pseudo(p)?.ok()?;
        Some(Box::new(CutGoneDisc { info: named.info().clone(), ident: named.identity(), gone, fail }) as Box<dyn kt_media::MediaSource>)
    });
    h.state().player.wand_follow().set_config(Some(kt_engine::wand_follow::Config {
        open: opener,
        root: None,
        executor: Some(std::sync::Arc::new(kt_gpu::wand_engine)),
    }));
    preview_menu(&mut h, crate::i18n::tr(crate::i18n::k::masks::WAND));
    let s = at(&h, owner, (0.5, 0.5));
    click_at(&mut h, s, egui::Modifiers::NONE);
    let m = picture(&h, clip)[0].clone();
    let fps = h.state().model.project().settings.fps;
    let tl = |k: i64| kt_model::clip_timeline_at(c.source_in, c.start, c.duration, c.reversed, step, kt_time::Tick(k));
    let deadline = kt_time::test_deadline();
    let (lost, stopped) = loop {
        h.step();
        let st = h.state().player.wand_follow().mask_state((clip, None, m.id));
        if let Some(s) = st.filter(|s| s.laid && s.given_up) {
            if let (Some(a), Some(b)) = (s.lost_at, s.stopped_at) {
                break (a, b);
            }
        }
        assert!(std::time::Instant::now() < deadline, "the loss and the stop were never published apart: {st:?}");
    };
    assert!((lost.0 - tl(gone).0).abs() <= step, "lost_at is the disc's leaving: {lost:?}");
    assert!((stopped.0 - tl(fail).0).abs() <= step, "stopped_at is the cut: {stopped:?}");
    // the row says the earlier cause's word with its own time
    h.state_mut().open_fx_editor(clip);
    if let Some(ed) = h.state_mut().fx_editors.first_mut() {
        ed.selected.insert(clip, crate::widgets::ChainSel::Lead);
    }
    for _ in 0..4 {
        h.step();
    }
    let r = h.get_by_label(crate::i18n::tr(crate::i18n::k::masks::MODE_SUBTRACT)).rect();
    wheel_down(&mut h, r.center() - egui::vec2(0.0, 120.0));
    let lost_line = crate::tf!(crate::i18n::k::masks::FOLLOW_LOST, crate::util::format_timecode(lost, fps));
    assert!(h.query_by_label(&lost_line).is_some(), "the row names the earlier cause, the loss: {lost_line:?}");
    let stopped_line = crate::tf!(crate::i18n::k::masks::FOLLOW_STOPPED, crate::util::format_timecode(stopped, fps));
    assert!(h.query_by_label(&stopped_line).is_none(), "the later cause's word stands beside the earlier one: {stopped_line:?}");
}

/// A source that answers a frame for EVERY tick past its end — the holder's EOF answer
/// (render-speed-no-card D1: a file whose header promises more than it holds is served its last
/// frame past the end) — but names where its data really reaches. The live shape of
/// found-defects 1523: a copy of the source cut in half under the running program still opened
/// (the index at the head), so no tick was missing, no span was cut, and the pass laid the whole
/// span with the tracker's losses past the cut — `laid` with a `lost_at`, no `given_up` — and the
/// bell, which does not notice a loss by design, never said the STOP.
struct HoldDisc {
    info: kt_media::MediaInfo,
    ident: Option<kt_media::SourceIdent>,
    /// The material tick the source's data reaches: `gone` itself is the first tick it does not
    /// give — the frames before it are the file's, from `gone` on the holder answers.
    gone: i64,
}

impl kt_media::MediaSource for HoldDisc {
    fn info(&self) -> &kt_media::MediaInfo {
        &self.info
    }
    fn identity(&self) -> Option<kt_media::SourceIdent> {
        self.ident
    }
    fn read_audio_burst(&mut self, idx: i64) -> Result<kt_media::AudioBurst, kt_media::MediaError> {
        Ok(kt_media::AudioBurst::silence(idx))
    }
    fn read_video_frame(&mut self, pts: kt_time::Tick, q: Option<kt_media::Quality>) -> Result<kt_media::VideoFrame, kt_media::MediaError> {
        let q = q.unwrap_or(kt_media::Quality::new(self.info.width, self.info.height));
        // a tick past the data is served the holder's flat frame: a picture the seed's colour
        // takes no region of (the file's last frame stands where the object has left)
        let gone = pts.0 >= self.gone;
        let mut rgba = vec![0u8; (q.width * q.height * 4) as usize];
        for y in 0..q.height {
            for x in 0..q.width {
                let (fx, fy) = (x as f64 + 0.5, y as f64 + 0.5);
                let (cx, cy, r) = (q.width as f64 / 2.0, q.height as f64 / 2.0, q.height as f64 / 8.0);
                let c = if !gone && (fx - cx).powi(2) + (fy - cy).powi(2) <= r * r {
                    [220, 30, 30]
                } else {
                    [96, 96, 96]
                };
                let i = ((y * q.width + x) * 4) as usize;
                rgba[i..i + 4].copy_from_slice(&[c[0], c[1], c[2], 255]);
            }
        }
        Ok(kt_media::VideoFrame::rgba8(pts, q.width, q.height, rgba.into_boxed_slice(), false))
    }
    fn keyframe_before(&self, pts: kt_time::Tick) -> Option<kt_time::Tick> {
        Some(kt_time::Tick(pts.0.max(0)))
    }
    fn video_end(&self) -> Option<kt_time::Tick> {
        Some(kt_time::Tick(self.gone))
    }
}

/// Test t5420 (wand-follow D10's place 4, found-defects 1523): a source that ANSWERS past its end
/// does not hide the cut from the pass — the span is laid to its cut, the state says `given_up`
/// with `stopped_at` at the data's end, and the bell holds ONE Warn naming the event and the cut,
/// with the “Go there” button, exactly as t4820 reads them. The holder's EOF answer
/// (render-speed-no-card D1) served every tick past the end, so no tick was missing and the span
/// laid whole — a loss, which the bell does not notice — while the file gave no frame past the cut.
/// - **PATH** a source that answers past its end with pictures that take no region → the pass lays
///   the span to its cut → the state says given_up with stopped_at = the data's end → the bell
///   holds one “the magic wand stopped at …” naming the event, with the button going there
#[test]
fn t5420_a_source_that_answers_past_its_end_is_said_as_a_stop() {
    if crate::layout_tests::no_device() {
        return;
    }
    let (mut h, clip) = crate::layout_tests::harness_geom_ctl_file();
    let owner = MaskOwner::Picture(clip);
    let c = h.state().model.clip(clip).cloned().expect("event");
    let step = h.state().player.video_grid().frame_step();
    let key_at = h.state().mask_curve_at(owner);
    // the data reaches five frames after the seed's frame; the event's window runs on
    let gone = key_at.0 + 5 * step;
    let opener: kt_engine::wand_follow::Open = std::sync::Arc::new(move |p| {
        let named = kt_media::factory::open_pseudo(p)?.ok()?;
        Some(Box::new(HoldDisc { info: named.info().clone(), ident: named.identity(), gone }) as Box<dyn kt_media::MediaSource>)
    });
    h.state().player.wand_follow().set_config(Some(kt_engine::wand_follow::Config {
        open: opener,
        root: None,
        executor: Some(std::sync::Arc::new(kt_gpu::wand_engine)),
    }));
    preview_menu(&mut h, crate::i18n::tr(crate::i18n::k::masks::WAND));
    let s = at(&h, owner, (0.5, 0.5));
    click_at(&mut h, s, egui::Modifiers::NONE);
    let m = picture(&h, clip)[0].clone();
    // the span laid TO ITS CUT: given_up, stopped_at at the data's end
    let deadline = kt_time::test_deadline();
    let st = loop {
        h.step();
        let st = h.state().player.wand_follow().mask_state((clip, None, m.id));
        if let Some(st) = st.filter(|s| s.given_up) {
            break st;
        }
        assert!(std::time::Instant::now() < deadline, "the pass never said the span is stopped: {st:?}");
    };
    let cut = st.stopped_at.expect("the stopped span says where it stopped");
    let want = kt_model::clip_timeline_at(c.source_in, c.start, c.duration, c.reversed, step, kt_time::Tick(gone));
    assert!((cut.0 - want.0).abs() <= step, "the stop is at the data's end: {cut:?} against {want:?}");
    h.step();
    h.step();
    // the bell's list, read as the interface reads it: ONE Warn naming the event and the cut
    let said = crate::tf!(
        crate::i18n::k::notice::WAND_STOPPED,
        h.state().event_name(clip),
        crate::util::format_timecode(cut, h.state().model.project().settings.fps)
    );
    assert_eq!(wand_notice(&h, &said), 1, "the bell does not hold ONE notice of the stop");
    let notice = h.state().notices.iter().find(|n| n.text == said).expect("the notice");
    assert_eq!(
        notice.action,
        Some(crate::app::NoticeAction::GoThere(clip, cut)),
        "the notice's button does not go to the event at the cut"
    );
}

/// Test t5421 (the branch review's own find, the forgetting's other half): a wand off the map is
/// forgotten EVEN WHEN THE WHOLE MAP EMPTIES — `wand_bell_watch`'s early return used to stand
/// before the forgetting, so the said key of a removed wand survived, and the wand back (an undo
/// away) with the same finding was never said again. The map empties only when the model holds
/// no following wand at all (the pass replaces the map whole at each look), so the scene is one
/// wand: made, its stop said, taken off the model, put back the same mask.
/// - **PATH** a source cut short → the bell holds one stop notice → the wand's masks removed →
///   the pass's map empties → the wand back, the same mask → the finding is a new one: the notice
///   says it again (×2)
#[test]
fn t5421_a_wand_off_the_empty_map_is_forgotten_and_said_again() {
    if crate::layout_tests::no_device() {
        return;
    }
    let (mut h, clip) = crate::layout_tests::harness_geom_ctl_file();
    let owner = MaskOwner::Picture(clip);
    let step = h.state().player.video_grid().frame_step();
    let key_at = h.state().mask_curve_at(owner);
    let gone = key_at.0 + 5 * step;
    let opener: kt_engine::wand_follow::Open = std::sync::Arc::new(move |p| {
        let named = kt_media::factory::open_pseudo(p)?.ok()?;
        let disc = GoneDisc { info: named.info().clone(), ident: named.identity(), gone };
        Some(Box::new(CutSource { inner: Box::new(disc), from: gone }) as Box<dyn kt_media::MediaSource>)
    });
    h.state().player.wand_follow().set_config(Some(kt_engine::wand_follow::Config {
        open: opener,
        root: None,
        executor: Some(std::sync::Arc::new(kt_gpu::wand_engine)),
    }));
    preview_menu(&mut h, crate::i18n::tr(crate::i18n::k::masks::WAND));
    let s = at(&h, owner, (0.5, 0.5));
    click_at(&mut h, s, egui::Modifiers::NONE);
    let m = picture(&h, clip)[0].clone();
    // the stop said once
    let deadline = kt_time::test_deadline();
    let cut = loop {
        h.step();
        let st = h.state().player.wand_follow().mask_state((clip, None, m.id));
        if let Some(st) = st.filter(|s| s.given_up) {
            break st.stopped_at.expect("the stopped span says where it stopped");
        }
        assert!(std::time::Instant::now() < deadline, "the pass never said the span is stopped: {st:?}");
    };
    // the watch ran at the frame's START: the state may have landed after it — the frames the
    // notice is said on follow (t4820's way)
    h.step();
    h.step();
    let said = crate::tf!(
        crate::i18n::k::notice::WAND_STOPPED,
        h.state().event_name(clip),
        crate::util::format_timecode(cut, h.state().model.project().settings.fps)
    );
    assert_eq!(
        wand_notice(&h, &said),
        1,
        "the bell does not hold ONE notice of the stop: notices={:?} state={:?}",
        h.state().notices.iter().map(|n| n.text.clone()).collect::<Vec<_>>(),
        h.state().player.wand_follow().mask_state((clip, None, m.id))
    );
    // the wand OFF THE MODEL: the map empties, and the forgetting must run on the empty map too
    let mut masks = h.state().model.clip(clip).unwrap().masks.clone();
    masks.picture.clear();
    assert!(h.state_mut().apply(Command::SetMasks { id: clip, masks }), "the masks were not removed");
    let deadline = kt_time::test_deadline();
    while !h.state().player.wand_follow().states().is_empty() {
        h.step();
        assert!(std::time::Instant::now() < deadline, "the pass never emptied the map");
    }
    h.step();
    h.step();
    // the wand BACK, the same mask: the finding is a NEW one and is said again
    let mut masks = h.state().model.clip(clip).unwrap().masks.clone();
    masks.picture.push(m);
    assert!(h.state_mut().apply(Command::SetMasks { id: clip, masks }), "the wand was not put back");
    let repeats = |h: &Harness<'static, KtApp>| {
        h.state().notices.iter().find(|n| n.text == said).map(|n| n.repeats).unwrap_or(0)
    };
    let deadline = kt_time::test_deadline();
    loop {
        h.step();
        if repeats(&h) >= 2 {
            break;
        }
        assert!(
            std::time::Instant::now() < deadline,
            "the wand back with the same finding was not said again: {} notices, repeats {}",
            wand_notice(&h, &said),
            repeats(&h)
        );
    }
    assert_eq!(wand_notice(&h, &said), 1, "the comeback collapsed into a second line: {said:?}");
}
