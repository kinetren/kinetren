//! edge-rate-stretch section 2: Ctrl+drag of an event's edge stretches its time, by the real pointer.

use crate::app::KtApp;
use eframe::egui;
use egui_kittest::Harness;
use kt_model::{ClipEvent, ClipId, ClipKind, FxInstance, MediaId, MediaRef};
use kt_time::Tick;

const S: f64 = 90_000.0;

fn t(s: f64) -> Tick {
    Tick((s * S).round() as i64)
}

fn ev(id: u64, lane: u32, start: f64, dur: f64, src: f64) -> ClipEvent {
    let mut c = crate::node_editor_tests::clip(id, ClipKind::Video, vec![]);
    (c.link_group, c.lane, c.start, c.duration, c.source_in, c.media) = (None, lane, t(start), t(dur), t(src), MediaId(1));
    c
}

fn scene(clips: Vec<ClipEvent>, view: f64) -> Harness<'static, KtApp> {
    kt_plugins_builtin::install();
    let (mut h, _) = crate::layout_tests::harness_three_clips_dt(None);
    crate::i18n::set_lang(crate::i18n::Lang::En);
    {
        let app = h.state_mut();
        let mut p = app.model.project().clone();
        p.clips = Default::default();
        p.media = vec![MediaRef { id: MediaId(1), path: "synth:1".into(), duration: Some(t(30.0)), still_of: None }];
        p.ensure_tracks(kt_model::LaneKind::Video, 3);
        p.ensure_tracks(kt_model::LaneKind::Audio, 1);
        for c in clips {
            p.clips.push(c);
        }
        p.validate().expect("the scene is legal");
        app.model = kt_model::TimelineModel::new(p);
        app.model_rev += 1;
        app.view_start = view * S;
        app.ticks_per_px = 1000.0;
        app.selected.clear();
    }
    h.step();
    h.step();
    h
}

fn at(h: &Harness<'static, KtApp>, tick: Tick, kind: ClipKind, lane: u32, inside_by: f32) -> egui::Pos2 {
    let g = h.state().tl_geom.clone().expect("the timeline's geometry");
    egui::pos2(g.tick_to_x(tick.0) + inside_by, g.lane_y(kind, lane, 0.6))
}

/// A drag with `press` held at the press; `after` pressed once the drag began.
fn drag(h: &mut Harness<'static, KtApp>, from: egui::Pos2, to: egui::Pos2, press: egui::Modifiers, after: egui::Modifiers) {
    h.event(egui::Event::ModifiersChanged(press));
    h.hover_at(from);
    h.step();
    h.event(egui::Event::PointerButton { pos: from, button: egui::PointerButton::Primary, pressed: true, modifiers: press });
    h.step();
    h.hover_at(from + egui::vec2(if to.x < from.x { -8.0 } else { 8.0 }, 0.0));
    h.step();
    h.event(egui::Event::ModifiersChanged(after));
    h.hover_at(to);
    h.step();
    h.step();
}

fn release(h: &mut Harness<'static, KtApp>, pos: egui::Pos2) {
    h.event(egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed: false, modifiers: egui::Modifiers::NONE });
    h.step();
    h.event(egui::Event::ModifiersChanged(egui::Modifiers::NONE));
    h.step();
}

fn clip(h: &Harness<'static, KtApp>, id: u64) -> ClipEvent {
    h.state().model.project().clips.iter().find(|c| c.id == ClipId(id)).expect("the event").clone()
}

fn speed(c: &ClipEvent) -> Option<f64> {
    c.fx.iter().find_map(|f| f.warp_rate())
}

fn near(a: Tick, b: Tick) -> bool {
    (a.0 - b.0).abs() <= 3000
}

#[test]
fn t4458_ctrl_drag_of_the_end_slows_the_event_and_keeps_its_picture() {
    let mut h = scene(vec![ev(1, 0, 0.0, 4.0, 2.0)], 0.0);
    let depth = h.state().model.undo_depth();
    let from = at(&h, t(4.0), ClipKind::Video, 0, -2.0);
    let to = at(&h, t(8.0), ClipKind::Video, 0, -2.0);
    drag(&mut h, from, to, egui::Modifiers::CTRL, egui::Modifiers::CTRL);
    let said = h.state().hover_hint.clone().unwrap_or_default();
    assert!(said.starts_with("Speed 0.5"), "the status line does not say the speed it will set: {said:?}");
    release(&mut h, to);
    let c = clip(&h, 1);
    assert!(near(c.start + c.duration, t(8.0)) && c.start == t(0.0), "the end did not go to 8 s from the same start: {:?}", (c.start, c.duration));
    assert_eq!(c.source_in, t(2.0), "the material moved");
    let r = speed(&c).expect("no speed slot was added");
    assert!((r - 4.0 / (c.duration.0 as f64 / S)).abs() < 1e-9, "the speed does not follow the length: {r}");
    assert!(crate::stretch_ui::speed_chip(&c).is_some_and(|s| s.starts_with("×0.5")), "the chip does not read the speed");
    assert_eq!(h.state().model.undo_depth(), depth + 1, "the stretch is not one undo step");
    h.state_mut().undo();
    h.step();
    let c = clip(&h, 1);
    assert_eq!((c.duration, speed(&c)), (t(4.0), None), "Undo did not give the 4 s event back with no slot");
}

#[test]
fn t4461_the_left_edge_keeps_the_end_and_the_pair_stretches_together() {
    kt_plugins_builtin::install();
    let mut v = ev(1, 0, 10.0, 4.0, 0.0);
    let mut a = ev(2, 0, 10.0, 4.0, 0.0);
    a.kind = ClipKind::Audio;
    for c in [&mut v, &mut a] {
        c.link_group = Some(kt_model::GroupId(1));
        c.fx = vec![FxInstance::plugin("slowed_reverb").expect("slowed_reverb")];
    }
    let mut h = scene(vec![v, a], 9.0);
    let from = at(&h, t(10.0), ClipKind::Video, 0, 2.0);
    let to = at(&h, t(12.0), ClipKind::Video, 0, 2.0);
    drag(&mut h, from, to, egui::Modifiers::CTRL, egui::Modifiers::CTRL);
    release(&mut h, to);
    for id in [1, 2] {
        let c = clip(&h, id);
        assert_eq!(c.start + c.duration, t(14.0), "event {id} did not keep its end");
        assert!(near(c.start, t(12.0)), "event {id}'s start: {:?}", c.start);
        let r = speed(&c).expect("speed");
        assert!((r - 4.0 / (c.duration.0 as f64 / S)).abs() < 1e-9, "event {id}'s speed {r}");
        assert_eq!(c.fx.len(), 1, "event {id} got a second speed slot");
    }
}

#[test]
fn t4462_the_limits_are_said_a_freeze_is_trimmed_ctrl_later_is_the_magnet() {
    kt_plugins_builtin::install();
    let mut fast = ev(1, 0, 0.0, 5.0, 0.0);
    let mut sl = FxInstance::plugin("slowed").expect("slowed");
    sl.set_warp_rate(8.0);
    fast.fx = vec![sl];
    let mut frozen = ev(2, 1, 0.0, 2.0, 0.0);
    let mut fz = FxInstance::plugin("slowed").expect("slowed");
    fz.set_warp_rate(0.0);
    frozen.fx = vec![fz];
    let plain = ev(3, 2, 0.0, 3.0, 0.0);
    let mut h = scene(vec![fast, frozen, plain], 0.0);
    // rate 8 to a fifth of its length (40×): it stops at 32×, red, the limit said
    let from = at(&h, t(5.0), ClipKind::Video, 0, -2.0);
    let to = at(&h, t(1.0), ClipKind::Video, 0, -2.0);
    drag(&mut h, from, to, egui::Modifiers::CTRL, egui::Modifiers::CTRL);
    assert!(h.state().blocked.is_some(), "the stop is not drawn");
    assert_eq!(h.state().gesture_stop.as_deref(), Some(crate::tf!(crate::i18n::k::stretch::LIMIT, "32").as_str()), "the limit is not said");
    release(&mut h, to);
    let r = speed(&clip(&h, 1)).unwrap();
    assert!((r - 32.0).abs() < 1e-6, "it did not stop at 32×: {r}");
    // a frozen frame: a trim, and the status line says why
    let from = at(&h, t(2.0), ClipKind::Video, 1, -2.0);
    let to = at(&h, t(1.5), ClipKind::Video, 1, -2.0);
    drag(&mut h, from, to, egui::Modifiers::CTRL, egui::Modifiers::CTRL);
    release(&mut h, to);
    let c = clip(&h, 2);
    assert!(c.duration < t(2.0) && speed(&c) == Some(0.0), "the frozen frame was not trimmed");
    let said = h.state().status.as_ref().map(|s| s.0.clone()).unwrap_or_default();
    assert_eq!(said, crate::i18n::tr(crate::i18n::k::stretch::FROZEN), "the status line does not say why");
    // Ctrl pressed after the drag began: a trim with the magnet off, no speed slot
    let from = at(&h, t(3.0), ClipKind::Video, 2, -2.0);
    let to = at(&h, t(2.5), ClipKind::Video, 2, -2.0);
    drag(&mut h, from, to, egui::Modifiers::NONE, egui::Modifiers::CTRL);
    release(&mut h, to);
    let c = clip(&h, 3);
    assert!(c.duration < t(3.0) && speed(&c).is_none(), "a later Ctrl made a stretch");
}

#[test]
fn t4463_a_selection_stretches_together_each_by_the_same_edge_delta() {
    let mut h = scene(vec![ev(1, 0, 0.0, 2.0, 0.0), ev(2, 1, 0.0, 3.0, 0.0), ev(3, 2, 0.0, 4.0, 0.0)], 0.0);
    for id in [1, 2, 3] {
        h.state_mut().toggle_selected(ClipId(id));
    }
    let depth = h.state().model.undo_depth();
    let from = at(&h, t(2.0), ClipKind::Video, 0, -2.0);
    let to = at(&h, t(3.0), ClipKind::Video, 0, -2.0);
    drag(&mut h, from, to, egui::Modifiers::CTRL, egui::Modifiers::CTRL);
    release(&mut h, to);
    let d = clip(&h, 1).duration - t(2.0);
    assert!(near(d, t(1.0)), "the first did not grow by a second: {d:?}");
    for (id, len) in [(1, 2.0), (2, 3.0), (3, 4.0)] {
        let c = clip(&h, id);
        assert_eq!(c.start, t(0.0), "event {id}'s start moved");
        assert_eq!(c.duration, t(len) + d, "event {id} did not take the same delta");
        let r = speed(&c).expect("speed");
        let want = len / ((t(len) + d).0 as f64 / S);
        assert!((r - want).abs() < 1e-9, "event {id}'s speed {r}, want {want}");
    }
    assert_eq!(h.state().model.undo_depth(), depth + 1, "the selection's stretch is not one undo step");
}

#[test]
fn t4466_a_stretch_with_auto_ripple_armed() {
    use kt_model::{Command, StretchEdge};
    let mut h = scene(
        vec![ev(1, 0, 0.0, 2.0, 0.0), ev(2, 0, 2.5, 1.0, 5.0), ev(3, 1, 0.0, 2.0, 0.0), ev(4, 1, 2.5, 1.0, 5.0)],
        0.0,
    );
    h.state_mut().start.ripple = crate::ripple_ui::RippleMode::Tracks;
    let stretch = |h: &mut Harness<'static, KtApp>, cmds: Vec<Command>| {
        // the release body of the gesture
        h.state_mut().apply_stretches(cmds);
        h.step();
    };
    // the end inward by 0.5 s: what follows closes up by it
    stretch(&mut h, vec![Command::StretchClip { id: ClipId(1), edge: StretchEdge::End, to: t(1.5) }]);
    assert_eq!(clip(&h, 2).start, t(2.0), "the next event did not close up");
    // out again by 0.5 s: the next event is pushed by it
    stretch(&mut h, vec![Command::StretchClip { id: ClipId(1), edge: StretchEdge::End, to: t(2.0) }]);
    assert_eq!(clip(&h, 2).start, t(2.5), "the next event was not pushed");
    // two ends outward at once: refused with its reason, nothing changes
    let depth = h.state().model.undo_depth();
    let before = h.state().model.document();
    stretch(
        &mut h,
        vec![
            Command::StretchClip { id: ClipId(1), edge: StretchEdge::End, to: t(2.3) },
            Command::StretchClip { id: ClipId(3), edge: StretchEdge::End, to: t(2.3) },
        ],
    );
    assert_eq!(h.state().model.undo_depth(), depth, "two outward ends changed the undo history");
    assert_eq!(h.state().model.document(), before, "two outward ends changed the project");
    let said = h.state().error_status.as_ref().map(|e| e.0.clone()).unwrap_or_default();
    assert_eq!(said, crate::i18n::tr(crate::i18n::k::mass::OUTWARD_NO_RIPPLE), "the refusal does not say why");
    // the start stretched: the end stays, nothing after it moves
    stretch(&mut h, vec![Command::StretchClip { id: ClipId(3), edge: StretchEdge::Start, to: t(0.5) }]);
    let c = clip(&h, 3);
    assert_eq!((c.start, c.start + c.duration), (t(0.5), t(2.0)), "the start's stretch moved the end");
    assert_eq!(clip(&h, 4).start, t(2.5), "the start's stretch moved what follows");
}
