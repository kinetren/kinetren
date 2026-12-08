//! ripple-and-trim-modes section 2: the post-edit ripple, the auto-ripple mode and the commands' entries, by the keys,
//! the menus and the toolbar a person uses.

use crate::app::KtApp;
use crate::controls::{Cmd, Controls, Style};
use crate::reach_tests::click_at;
use crate::ripple_ui::RippleMode;
use eframe::egui;
use egui_kittest::Harness;
use kt_model::ClipId;
use kt_time::Tick;

/// Three video events of 50 000 ticks at 0, 100 000 and 200 000 (the layout tests' scene), in English.
fn scene() -> Harness<'static, KtApp> {
    let (mut h, _) = crate::layout_tests::harness_three_clips_dt(None);
    crate::i18n::set_lang(crate::i18n::Lang::En);
    h.step();
    h
}

fn start_of(h: &Harness<'static, KtApp>, id: u64) -> Option<i64> {
    h.state().model.project().clips.iter().find(|c| c.id == ClipId(id)).map(|c| c.start.0)
}

fn press(h: &mut Harness<'static, KtApp>, m: egui::Modifiers, k: egui::Key) {
    h.key_press_modifiers(m, k);
    h.step();
}

fn error_line(h: &Harness<'static, KtApp>) -> Option<String> {
    h.state().error_status.as_ref().map(|(t, _)| t.clone())
}

/// Opens the Edit menu and gives the rectangle a probe published inside it.
fn in_edit_menu(h: &mut Harness<'static, KtApp>, probe: &str) -> Option<egui::Rect> {
    let edit = crate::widgets::field_probe::rect_of("menu.edit").expect("the Edit menu");
    click_at(h, edit.center());
    crate::widgets::field_probe::rect_of(probe)
}

#[test]
fn t3422_ripple_after_the_edit_joins_its_undo_step() {
    let mut h = scene();
    h.state_mut().select_only(ClipId(2));
    press(&mut h, egui::Modifiers::NONE, egui::Key::Delete);
    assert_eq!(start_of(&h, 2), None, "Delete did not delete");
    assert_eq!(start_of(&h, 3), Some(200_000), "the mode is off: the delete left its gap");
    // the item is there and live
    let item = in_edit_menu(&mut h, "menu.ripple").expect("Edit has no “Ripple after the edit”");
    h.hover_at(item.center());
    h.step();
    let tracks = crate::widgets::field_probe::rect_of("menu.ripple.tracks").expect("the submenu has no “Affected tracks”");
    click_at(&mut h, tracks.center());
    assert_eq!(start_of(&h, 3), Some(150_000), "the tail did not close the deleted event's span");
    assert_eq!(start_of(&h, 1), Some(0), "what stood before the edit moved");
    // one Undo gives back both the delete and the ripple
    press(&mut h, egui::Modifiers::CTRL, egui::Key::Z);
    assert_eq!((start_of(&h, 2), start_of(&h, 3)), (Some(100_000), Some(200_000)), "one Undo did not restore the delete and the tail");
    // after the Undo the footprint is stale: the key is refused with its reason, and nothing moves
    press(&mut h, egui::Modifiers::NONE, egui::Key::F);
    assert_eq!(error_line(&h).as_deref(), Some(crate::i18n::tr(crate::i18n::k::ripple::NOTHING)), "the stale ripple did not say why");
    assert_eq!(start_of(&h, 3), Some(200_000), "a stale ripple moved the tail");
    // the key after a fresh edit: F is the same body as the menu item
    h.state_mut().select_only(ClipId(2));
    press(&mut h, egui::Modifiers::NONE, egui::Key::Delete);
    press(&mut h, egui::Modifiers::NONE, egui::Key::F);
    assert_eq!(start_of(&h, 3), Some(150_000), "F does not ripple after the edit");
    // after another command the footprint is stale as well
    h.state_mut().select_only(ClipId(2));
    let id = ClipId(1);
    h.state_mut().apply(kt_model::Command::MoveClip { id, new_start: Tick(10_000), new_lane: 0 });
    h.step();
    assert!(h.state().live_footprint().is_none(), "a move left the last edit's footprint live");
}

#[test]
fn t3423_the_armed_mode_is_visible_and_ripples_a_region_cut() {
    let mut h = scene();
    let button = crate::widgets::field_probe::rect_of("tb.auto_ripple").expect("the toolbar has no auto-ripple button");
    click_at(&mut h, button.center());
    assert_eq!(h.state().start.ripple, RippleMode::Tracks, "the first press did not arm the affected tracks");
    // the status line says how to turn it off
    h.hover_at(egui::pos2(1.0, 1.0));
    h.step();
    let said = crate::tf!(crate::i18n::k::ripple::MODE_ON, crate::i18n::tr(crate::i18n::k::ripple::MODE_TRACKS));
    assert!(
        crate::reach_tests::painted_texts(&h).iter().any(|t| t.src == said),
        "the status line does not say the mode and how to turn it off"
    );
    // a region over the middle of event 2, then C: the hole closes, the remainders keep their identities
    h.state_mut().model.set_region(kt_model::Region::normalized(Tick(110_000), Tick(130_000)));
    h.step();
    press(&mut h, egui::Modifiers::NONE, egui::Key::C);
    let p = h.state().model.project().clone();
    let left = p.clips.iter().find(|c| c.id == ClipId(2)).expect("the left remainder lost its id");
    assert_eq!((left.start.0, left.duration.0), (100_000, 10_000), "the left remainder");
    let right = p.clips.iter().find(|c| c.start.0 == 110_000).expect("the right remainder did not close the hole");
    assert_eq!(right.duration.0, 20_000, "the right remainder's length");
    assert_eq!(start_of(&h, 3), Some(180_000), "the tail did not follow the region's length");
    // the armed mode does not hold the status line: what the ripple did is said there (spec-features B1, D8)
    h.hover_at(egui::pos2(1.0, 1.0));
    h.step();
    let done = crate::i18n::tr(crate::i18n::k::ripple::DONE);
    let head = &done[..done.find("{0}").expect("the count's place")];
    assert!(
        crate::reach_tests::painted_texts(&h).iter().any(|t| t.src.starts_with(head)),
        "armed, the status line does not say what the ripple moved"
    );
    // ... and when that message has expired the armed line comes back
    h.state_mut().status = None;
    h.hover_at(egui::pos2(2.0, 1.0));
    h.step();
    assert!(
        crate::reach_tests::painted_texts(&h).iter().any(|t| t.src == said),
        "the armed line did not come back after the message expired"
    );
    // three more presses: all modes, then off
    for want in [RippleMode::TracksRefs, RippleMode::All, RippleMode::Off] {
        let button = crate::widgets::field_probe::rect_of("tb.auto_ripple").expect("the button");
        click_at(&mut h, button.center());
        assert_eq!(h.state().start.ripple, want, "the button's cycle");
    }
    // the project file never holds the mode
    click_at(&mut h, button.center());
    let text = kt_model::project_file::to_text(&h.state().model.document(), None);
    assert!(!text.to_lowercase().contains("ripple"), "the project file holds the mode");
}

#[test]
fn t3424_the_armed_mode_draws_red_and_the_button_does_not_jump() {
    let mut h = scene();
    h.state_mut().select_only(ClipId(1));
    h.step();
    let strokes = |h: &Harness<'static, KtApp>| {
        fn walk(s: &egui::epaint::Shape, out: &mut Vec<egui::Stroke>) {
            use egui::epaint::Shape;
            match s {
                Shape::Vec(v) => v.iter().for_each(|s| walk(s, out)),
                Shape::LineSegment { stroke, .. } => out.push(*stroke),
                Shape::Rect(r) => out.push(r.stroke),
                _ => {}
            }
        }
        let mut out = Vec::new();
        for cs in &h.output().shapes {
            walk(&cs.shape, &mut out);
        }
        out
    };
    let red = crate::ripple_ui::RIPPLE_RED;
    assert!(!strokes(&h).iter().any(|s| s.color == red), "the mode is off and something is drawn in its red");
    let mut widths = Vec::new();
    for _ in 0..4 {
        let button = crate::widgets::field_probe::rect_of("tb.auto_ripple").expect("the button");
        widths.push(button.width());
        click_at(&mut h, button.center());
        h.step();
        let on = h.state().start.ripple.on();
        let drawn = strokes(&h);
        // the selection's outline and the playhead
        let n = drawn.iter().filter(|s| s.color == red).count();
        if on {
            assert!(n >= 2, "{:?}: the outline and the playhead are not red ({n})", h.state().start.ripple);
            assert!(drawn.iter().any(|s| s.color == red && s.width >= 3.0), "the armed playhead is not wider");
        } else {
            assert_eq!(n, 0, "off, and still red");
        }
    }
    assert!(widths.windows(2).all(|w| (w[0] - w[1]).abs() < 0.5), "the button changes its width with the mode: {widths:?}");
}

#[test]
fn t3431_the_commands_are_found_in_every_entry_and_layout() {
    // our keys: F and Ctrl+Shift+F (VEGAS's); the menu prints the table's label
    let own = Controls::default();
    assert_eq!(own.label(Cmd::RippleTracks), "F");
    assert_eq!(own.label(Cmd::RippleAll), "Ctrl+Shift+F");
    let vegas = Controls::new(crate::controls::Choice::of(Style::Vegas));
    assert_eq!(vegas.label(Cmd::AutoRipple), "Ctrl+L", "VEGAS's auto-ripple toggle");
    for s in Style::ALL {
        let c = Controls::new(crate::controls::Choice::of(s));
        for cmd in [Cmd::RippleTracks, Cmd::RippleTracksRefs, Cmd::RippleAll, Cmd::AutoRipple, Cmd::CloseGaps] {
            assert!(crate::controls::COMMANDS.iter().any(|r| r.0 == cmd), "{cmd:?} is not in the key list");
            // a key a style gives is the command's in that style
            if let Some(ch) = s.bindings().iter().find(|b| b.0 == cmd).and_then(|b| b.1.first()) {
                assert_eq!(c.lookup(*ch), Some(cmd), "{s:?}: {} does not reach {cmd:?}", ch.label());
            }
        }
    }
    // the Edit menu: the submenu with its three scopes and their keys, and close gaps
    let mut h = scene();
    h.state_mut().select_only(ClipId(2));
    press(&mut h, egui::Modifiers::NONE, egui::Key::Delete);
    let sub = in_edit_menu(&mut h, "menu.ripple").expect("Edit has no ripple submenu");
    assert!(crate::widgets::field_probe::rect_of("menu.close_gaps").is_some(), "Edit has no close gaps");
    h.hover_at(sub.center());
    h.step();
    h.step();
    let label = format!("{}\tF", crate::i18n::tr(crate::i18n::k::ripple::MENU_TRACKS));
    let texts: Vec<String> = crate::reach_tests::painted_texts(&h).into_iter().map(|t| t.src).collect();
    assert!(
        texts.iter().any(|t| t == &label),
        "the submenu does not print the scope with its key from the table: {:?}",
        texts.iter().filter(|t| t.contains("tracks")).collect::<Vec<_>>()
    );
    for p in ["menu.ripple.tracks", "menu.ripple.tracks_refs", "menu.ripple.all"] {
        assert!(crate::widgets::field_probe::rect_of(p).is_some(), "the submenu has no {p}");
    }
    h.key_press(egui::Key::Escape);
    h.step();
    h.key_press(egui::Key::Escape);
    h.step();
    // the event's right-click menu: the same items
    let g = h.state().tl_geom.clone().expect("the timeline's geometry");
    let at = egui::pos2(g.tick_to_x(25_000), g.lane_y(kt_model::ClipKind::Video, 0, 0.6));
    h.event(egui::Event::PointerMoved(at));
    for pressed in [true, false] {
        h.event(egui::Event::PointerButton { pos: at, button: egui::PointerButton::Secondary, pressed, modifiers: egui::Modifiers::NONE });
    }
    h.step();
    h.step();
    assert!(crate::widgets::field_probe::rect_of("menu.ripple").is_some(), "the event's menu has no ripple submenu");
    assert!(crate::widgets::field_probe::rect_of("menu.close_gaps").is_some(), "the event's menu has no close gaps");
    // the toolbar button with its hint key
    assert!(crate::widgets::field_probe::rect_of("tb.auto_ripple").is_some(), "no auto-ripple button");
}

/// A drag with `mods` held from the press, in three steps (the egui drag threshold).
fn drag_with(h: &mut Harness<'static, KtApp>, from: egui::Pos2, to: egui::Pos2, mods: egui::Modifiers) {
    h.event(egui::Event::ModifiersChanged(mods));
    h.hover_at(from);
    h.step();
    h.event(egui::Event::PointerButton { pos: from, button: egui::PointerButton::Primary, pressed: true, modifiers: mods });
    h.step();
    h.hover_at(from + egui::vec2(8.0, 0.0));
    h.step();
    h.hover_at(to);
    h.step();
    h.step();
}

fn release(h: &mut Harness<'static, KtApp>, at: egui::Pos2, mods: egui::Modifiers) {
    h.event(egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed: false, modifiers: mods });
    h.step();
    h.event(egui::Event::ModifiersChanged(egui::Modifiers::NONE));
    h.step();
}

/// An event's (start, duration, source_in), each rounded to the nearest 10 000 ticks: a pointer lands within a pixel
/// (1 000 ticks here) and the gesture rounds to a frame (3 000), so a 10 000-tick step reads exactly.
fn clip_of(h: &Harness<'static, KtApp>, id: u64) -> (i64, i64, i64) {
    let c = h.state().model.project().clips.iter().find(|c| c.id == ClipId(id)).expect("the event").clone();
    let r = |t: i64| (t as f64 / 10_000.0).round() as i64 * 10_000;
    (r(c.start.0), r(c.duration.0), r(c.source_in.0))
}

/// The scene's events butt-joined at 0, 50 000 and 100 000, each 20 000 ticks into a 1 s material.
fn butt_scene() -> Harness<'static, KtApp> {
    let mut h = scene();
    crate::layout_tests::edit_project(h.state_mut(), |p| {
        p.media[0].duration = Some(Tick(90_000));
        for i in 0..p.clips.len() {
            let c = p.clips.edit(i);
            c.start = Tick(i as i64 * 50_000);
            c.source_in = Tick(20_000);
        }
    });
    h.step();
    h
}

fn body(h: &Harness<'static, KtApp>, at: i64) -> egui::Pos2 {
    let g = h.state().tl_geom.clone().expect("the timeline's geometry");
    egui::pos2(g.tick_to_x(at), g.lane_y(kt_model::ClipKind::Video, 0, 0.6))
}

#[test]
fn t3427_slip_keeps_place_and_length_and_stops_visibly() {
    let mut h = butt_scene();
    let shift = egui::Modifiers::SHIFT;
    // Shift on the middle event's body, 10 000 ticks right: the material moves under it
    let from = body(&h, 75_000);
    let to = body(&h, 85_000);
    drag_with(&mut h, from, to, shift);
    assert_eq!(clip_of(&h, 2), (50_000, 50_000, 20_000), "the slip sent a command before the release");
    release(&mut h, to, shift);
    assert_eq!(clip_of(&h, 2), (50_000, 50_000, 30_000), "the slip did not move the material only");
    assert_eq!((clip_of(&h, 1).0, clip_of(&h, 3).0), (0, 100_000), "the neighbours moved");
    // past the material's end (90 000 − 30 000 − 50 000 = 10 000 left): the drag stops there, red and said
    let from = body(&h, 75_000);
    let to = body(&h, 105_000);
    drag_with(&mut h, from, to, shift);
    assert!(h.state().blocked.is_some(), "the stop is not drawn");
    assert_eq!(h.state().gesture_stop.as_deref(), Some(crate::i18n::tr(crate::i18n::k::ripple::MATERIAL_ENDS)), "the stop is not said");
    release(&mut h, to, shift);
    assert_eq!(clip_of(&h, 2), (50_000, 50_000, 40_000), "the slip went past the material's end");
    // one undo step each
    press(&mut h, egui::Modifiers::CTRL, egui::Key::Z);
    assert_eq!(clip_of(&h, 2).2, 30_000, "a slip is not one undo step");
}

#[test]
fn t4242_slide_and_roll_by_mouse_and_the_clicks_keep_their_meanings() {
    let mut h = butt_scene();
    let cs = egui::Modifiers::CTRL | egui::Modifiers::SHIFT;
    // Ctrl+Shift on the middle event's body: it moves, its neighbours give way, the ends stand
    let from = body(&h, 75_000);
    let to = body(&h, 85_000);
    drag_with(&mut h, from, to, cs);
    release(&mut h, to, cs);
    assert_eq!(clip_of(&h, 1), (0, 60_000, 20_000), "the left neighbour did not grow");
    assert_eq!(clip_of(&h, 2), (60_000, 50_000, 20_000), "the event did not slide");
    assert_eq!(clip_of(&h, 3), (110_000, 40_000, 30_000), "the right neighbour did not give way");
    press(&mut h, egui::Modifiers::CTRL, egui::Key::Z);
    assert_eq!((clip_of(&h, 1), clip_of(&h, 2).0, clip_of(&h, 3)), ((0, 50_000, 20_000), 50_000, (100_000, 50_000, 20_000)), "one Undo");
    // Shift on the edge between the second and the third: the cut moves, nothing else
    let g = h.state().tl_geom.clone().expect("geometry");
    let y = g.lane_y(kt_model::ClipKind::Video, 0, 0.6);
    let from = egui::pos2(g.tick_to_x(100_000) - 2.0, y);
    let to = egui::pos2(g.tick_to_x(110_000) - 2.0, y);
    drag_with(&mut h, from, to, egui::Modifiers::SHIFT);
    release(&mut h, to, egui::Modifiers::SHIFT);
    assert_eq!(clip_of(&h, 2), (50_000, 60_000, 20_000), "the left side of the cut did not follow the roll");
    assert_eq!(clip_of(&h, 3), (110_000, 40_000, 30_000), "the right side of the cut did not follow the roll");
    assert_eq!(clip_of(&h, 1), (0, 50_000, 20_000), "a roll moved another event");
    press(&mut h, egui::Modifiers::CTRL, egui::Key::Z);
    assert_eq!(clip_of(&h, 3), (100_000, 50_000, 20_000), "one Undo");
    // a Shift+click and a Ctrl+click still select and toggle (a click is not a drag)
    h.state_mut().selected.clear();
    let at = body(&h, 25_000);
    for pressed in [true, false] {
        h.event(egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::CTRL });
    }
    h.step();
    h.step();
    assert!(h.state().selected.contains(&ClipId(1)), "Ctrl+click does not toggle the event in");
    assert_eq!(clip_of(&h, 1), (0, 50_000, 20_000), "a Ctrl+click moved something");
    // a Shift+double click still makes the region over the event (egui's double click wants short frames)
    let (mut h, _) = crate::layout_tests::harness_three_clips_dt(Some(0.02));
    let at = body(&h, 25_000);
    h.event(egui::Event::ModifiersChanged(egui::Modifiers::SHIFT));
    h.hover_at(at);
    h.step();
    for _ in 0..2 {
        for pressed in [true, false] {
            h.event(egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::SHIFT });
            h.step();
        }
    }
    h.event(egui::Event::ModifiersChanged(egui::Modifiers::NONE));
    h.step();
    let r = h.state().model.project().region.map(|r| (r.start.0, r.end.0));
    assert_eq!(r, Some((0, 50_000)), "Shift+double click does not make the region over the event");
    assert_eq!(start_of(&h, 1), Some(0), "the double click slipped or moved the event");
}
