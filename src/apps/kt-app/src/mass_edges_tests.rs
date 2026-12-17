//! mass-edge-edits: a selection's edges trim together, each landing on its own material cut (D1, D2).

use crate::app::KtApp;
use eframe::egui;
use egui_kittest::Harness;
use kt_model::{ClipEvent, ClipId, ClipKind, MediaId, MediaRef};
use kt_time::Tick;

const S: f64 = 90_000.0;

fn t(s: f64) -> Tick {
    Tick((s * S).round() as i64)
}

/// An event of media 1 on video `lane` over `[start, start + dur)` reading from `src` (seconds).
fn ev(id: u64, lane: u32, start: f64, dur: f64, src: f64) -> ClipEvent {
    let mut c = crate::node_editor_tests::clip(id, ClipKind::Video, vec![]);
    (c.link_group, c.lane, c.start, c.duration, c.source_in, c.media) = (None, lane, t(start), t(dur), t(src), MediaId(1));
    c
}

/// A harness over `clips` of one 4 s file, the view from `view` seconds at 1 000 ticks a pixel.
fn scene(clips: Vec<ClipEvent>, media_len: f64, view: f64) -> Harness<'static, KtApp> {
    scene_dt(clips, media_len, view, None)
}

/// `scene` with egui's frame time (a double click wants short frames).
fn scene_dt(clips: Vec<ClipEvent>, media_len: f64, view: f64, dt: Option<f32>) -> Harness<'static, KtApp> {
    let (mut h, _) = crate::layout_tests::harness_three_clips_dt(dt);
    crate::i18n::set_lang(crate::i18n::Lang::En);
    {
        let app = h.state_mut();
        let mut p = app.model.project().clone();
        p.clips = Default::default();
        p.media = vec![MediaRef { id: MediaId(1), path: "synth:1".into(), duration: Some(t(media_len)), still_of: None }];
        p.ensure_tracks(kt_model::LaneKind::Video, 4);
        p.ensure_tracks(kt_model::LaneKind::Audio, 2);
        for c in clips {
            p.clips.push(c);
        }
        p.validate().expect("the scene is legal");
        app.model = kt_model::TimelineModel::new(p);
        // a new model under the same revision number: the per-revision caches must see it
        app.model_rev += 1;
        app.view_start = view * S;
        app.ticks_per_px = 1000.0;
        app.selected.clear();
    }
    h.step();
    h.step();
    h
}

fn edge_at(h: &Harness<'static, KtApp>, tick: Tick, lane: u32, inside_by: f32) -> egui::Pos2 {
    let g = h.state().tl_geom.clone().expect("the timeline's geometry");
    egui::pos2(g.tick_to_x(tick.0) + inside_by, g.lane_y(ClipKind::Video, lane, 0.6))
}

fn drag(h: &mut Harness<'static, KtApp>, from: egui::Pos2, to: egui::Pos2, mods: egui::Modifiers) {
    h.event(egui::Event::ModifiersChanged(mods));
    h.hover_at(from);
    h.step();
    h.event(egui::Event::PointerButton { pos: from, button: egui::PointerButton::Primary, pressed: true, modifiers: mods });
    h.step();
    h.hover_at(from + egui::vec2(if to.x < from.x { -8.0 } else { 8.0 }, 0.0));
    h.step();
    h.hover_at(to);
    h.step();
    h.step();
}

fn release(h: &mut Harness<'static, KtApp>, at: egui::Pos2) {
    h.event(egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed: false, modifiers: egui::Modifiers::NONE });
    h.step();
    h.event(egui::Event::ModifiersChanged(egui::Modifiers::NONE));
    h.step();
}

fn span(h: &Harness<'static, KtApp>, id: u64) -> (Tick, Tick, Tick) {
    let c = h.state().model.project().clips.iter().find(|c| c.id == ClipId(id)).expect("the event").clone();
    (c.start, c.start + c.duration, c.source_in)
}

/// The owner's example as a fixture (J2): four words of 0.6, 0.9, 0.5 and 1.1 s cut from one file; the 2nd and 4th
/// copied 10 s on. The numbers are the fixture's, not a rule (D8).
fn words() -> Harness<'static, KtApp> {
    scene(
        vec![
            ev(1, 0, 0.0, 0.6, 0.0),
            ev(2, 0, 0.6, 0.9, 0.6),
            ev(3, 0, 1.5, 0.5, 1.5),
            ev(4, 0, 2.0, 1.1, 2.0),
            ev(12, 1, 10.0, 0.9, 0.6),
            ev(14, 1, 12.0, 1.1, 2.0),
        ],
        3.1,
        8.5,
    )
}

#[test]
fn t4470_the_owners_example_in_two_drags() {
    let mut h = words();
    h.state_mut().select_only(ClipId(12));
    h.state_mut().toggle_selected(ClipId(14));
    let depth = h.state().model.undo_depth();
    // one copy's left edge about 0.55 s left: each left edge catches the start of the word before its own
    let from = edge_at(&h, t(10.0), 1, 2.0);
    let to = edge_at(&h, t(9.45), 1, 2.0);
    drag(&mut h, from, to, egui::Modifiers::NONE);
    let said = h.state().hover_hint.clone().unwrap_or_default();
    assert!(said.starts_with("Edges that stepped: 2 of 2"), "the status line does not say both edges stepped a cut: {said:?}");
    release(&mut h, to);
    assert_eq!(span(&h, 12), (t(9.4), t(10.9), t(0.0)), "the first copy does not start at the 1st word's start");
    assert_eq!(span(&h, 14), (t(11.5), t(13.1), t(1.5)), "the second copy does not start at the 3rd word's start");
    assert_eq!(h.state().model.undo_depth(), depth + 1, "the shared trim is not one undo step");
    // one copy's right edge about 0.9 s left: each right edge catches where its own word began
    let from = edge_at(&h, t(10.9), 1, -2.0);
    let to = edge_at(&h, t(10.0), 1, -2.0);
    drag(&mut h, from, to, egui::Modifiers::NONE);
    release(&mut h, to);
    assert_eq!(span(&h, 12).1, t(10.0), "the first copy does not end where its word began (0.6 s of material)");
    assert_eq!(span(&h, 14).1, t(12.0), "the second copy does not end where its word began (2.0 s of material)");
    assert_eq!(h.state().model.undo_depth(), depth + 2, "the second drag is not one undo step");
    // the copies are now words 1 and 3
    let (s12, e12, i12) = span(&h, 12);
    let (s14, e14, i14) = span(&h, 14);
    assert_eq!((i12, e12 - s12), (t(0.0), t(0.6)), "the first copy is not word 1");
    assert_eq!((i14, e14 - s14), (t(1.5), t(0.5)), "the second copy is not word 3");
}

#[test]
fn t4471_a_shared_trim_stops_at_the_event_that_cannot_go_further() {
    // three events of a 10 s file; the middle one has 0.2 s of material past its end; no cut of the file lies near
    // where the pointer lets go (one there would make it a cut step, t4470b)
    let mut h = scene(vec![ev(1, 0, 0.0, 1.0, 0.0), ev(2, 1, 0.0, 1.0, 8.8), ev(3, 2, 0.0, 1.0, 5.0)], 10.0, 0.0);
    for id in [1, 2, 3] {
        h.state_mut().toggle_selected(ClipId(id));
    }
    let from = edge_at(&h, t(1.0), 0, -2.0);
    let to = edge_at(&h, t(2.0), 0, -2.0);
    drag(&mut h, from, to, egui::Modifiers::NONE);
    let b = h.state().blocked.expect("the event out of material is not drawn red");
    assert_eq!((b.kind, b.lane), (ClipKind::Video, 1), "the red one is not the event out of material");
    release(&mut h, to);
    for id in [1, 2, 3] {
        assert_eq!(span(&h, id).1, t(1.2), "event {id} did not stop where the one out of material stopped");
    }
}

#[test]
fn t4472_an_unselected_edge_trims_alone_and_ctrl_drops_the_snaps() {
    let mut h = scene(
        vec![
            ev(1, 0, 0.0, 0.6, 0.0),
            ev(2, 0, 0.6, 0.9, 0.6),
            ev(3, 0, 1.5, 0.5, 1.5),
            ev(4, 0, 2.0, 1.1, 2.0),
            ev(12, 1, 10.0, 0.9, 0.6),
            ev(14, 1, 12.0, 1.1, 2.0),
            ev(16, 2, 14.4, 1.1, 2.0),
        ],
        3.1,
        8.5,
    );
    h.state_mut().select_only(ClipId(12));
    h.state_mut().toggle_selected(ClipId(14));
    // an unselected event's edge (a third copy on another track): it alone is selected and trimmed
    let from = edge_at(&h, t(15.5), 2, -2.0);
    let to = edge_at(&h, t(15.2), 2, -2.0);
    drag(&mut h, from, to, egui::Modifiers::NONE);
    release(&mut h, to);
    assert_eq!(h.state().selected.iter().copied().collect::<Vec<_>>(), vec![ClipId(16)], "the unselected event is not selected alone");
    assert!(span(&h, 16).1 < t(15.5), "the unselected event did not trim");
    assert_eq!((span(&h, 12).0, span(&h, 14).0), (t(10.0), t(12.0)), "the former selection trimmed with it");
    // Ctrl pressed after the drag began: every selected edge follows the pointer by exactly its delta, no cut caught
    h.state_mut().select_only(ClipId(12));
    h.state_mut().toggle_selected(ClipId(14));
    let from = edge_at(&h, t(10.0), 1, 2.0);
    let to = edge_at(&h, t(9.45), 1, 2.0);
    drag(&mut h, from, from + egui::vec2(-10.0, 0.0), egui::Modifiers::NONE);
    h.event(egui::Event::ModifiersChanged(egui::Modifiers::CTRL));
    h.hover_at(to);
    h.step();
    h.step();
    assert!(h.state().cut_lines.is_empty(), "a cut line is drawn with the magnet off");
    release(&mut h, to);
    let (d12, d14) = (span(&h, 12).0 - t(10.0), span(&h, 14).0 - t(12.0));
    assert_eq!(d12, d14, "with Ctrl the edges did not share one delta");
    assert_ne!(span(&h, 12).0, t(9.4), "with Ctrl the edge caught a cut");
}

fn click(h: &mut Harness<'static, KtApp>, at: egui::Pos2, mods: egui::Modifiers) {
    h.event(egui::Event::ModifiersChanged(mods));
    h.hover_at(at);
    h.step();
    for pressed in [true, false] {
        h.event(egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: mods });
    }
    h.step();
    h.event(egui::Event::ModifiersChanged(egui::Modifiers::NONE));
    h.step();
}

#[test]
fn t4473_shift_click_selects_the_run_on_the_track() {
    let mut evs: Vec<ClipEvent> = (0..8).map(|i| ev(i + 1, 0, i as f64 * 0.6, 0.5, 0.0)).collect();
    evs.push(ev(21, 1, 0.0, 0.5, 0.0));
    evs.push(ev(22, 1, 0.6, 0.5, 0.0));
    let mut h = scene(evs, 10.0, 0.0);
    let depth = h.state().model.undo_depth();
    let mid = |h: &Harness<'static, KtApp>, i: u64, lane: u32| edge_at(h, t((i as f64 - 1.0) * 0.6 + 0.25), lane, 0.0);
    let at = mid(&h, 2, 0);
    click(&mut h, at, egui::Modifiers::NONE);
    let at = mid(&h, 7, 0);
    click(&mut h, at, egui::Modifiers::SHIFT);
    let mut sel: Vec<u64> = h.state().selected.iter().map(|c| c.0).collect();
    sel.sort();
    assert_eq!(sel, vec![2, 3, 4, 5, 6, 7], "Shift+click did not select the run from the 2nd to the 7th");
    let said = h.state().status.as_ref().map(|s| s.0.clone()).unwrap_or_default();
    assert_eq!(said, crate::tf!(crate::i18n::k::mass::SELECTED, 6), "the status line does not say the count");
    // another track: its own run only
    let at = mid(&h, 1, 1);
    click(&mut h, at, egui::Modifiers::NONE);
    let at = mid(&h, 2, 1);
    click(&mut h, at, egui::Modifiers::SHIFT);
    let mut sel: Vec<u64> = h.state().selected.iter().map(|c| c.0).collect();
    sel.sort();
    assert_eq!(sel, vec![21, 22], "the run left its track");
    assert_eq!(h.state().model.undo_depth(), depth, "a selection made an undo step");
}

/// Cut steps (revision 3): the leader steps two cuts; a reversed member walks its material the other way; a member with
/// only one cut that way stops them all and is drawn red; between cuts, one delta.
#[test]
fn t4470b_cut_steps_two_cuts_reversed_short_and_between() {
    // the material is cut at 0.5, 1.2, 2.0, 2.6 and 3.0 s by the originals on track 1
    let originals = || {
        vec![
            ev(1, 0, 0.0, 0.5, 0.0),
            ev(2, 0, 0.5, 0.7, 0.5),
            ev(3, 0, 1.2, 0.8, 1.2),
            ev(4, 0, 2.0, 0.6, 2.0),
            ev(5, 0, 2.6, 0.4, 2.6),
            ev(6, 0, 3.0, 0.5, 3.0),
        ]
    };
    let leader = || ev(11, 1, 10.0, 0.6, 2.0);
    let reversed = || {
        let mut y = ev(12, 2, 12.0, 0.8, 1.2);
        y.reversed = true;
        y
    };
    // two cuts left: the leader at 8.5 s (material 0.5); the reversed one walks forward past 2.6 to 3.0 (11.0 s) — one
    // delta of −1.5 s would have put it on 3.5 (10.5 s)
    let mut h = scene([originals(), vec![leader(), reversed()]].concat(), 3.5, 7.5);
    h.state_mut().select_only(ClipId(11));
    h.state_mut().toggle_selected(ClipId(12));
    let from = edge_at(&h, t(10.0), 1, 2.0);
    let to = edge_at(&h, t(8.5), 1, 2.0);
    drag(&mut h, from, to, egui::Modifiers::NONE);
    let said = h.state().hover_hint.clone().unwrap_or_default();
    assert!(said.starts_with("Edges that stepped: 2 of 2"), "the status line does not say the step: {said:?}");
    release(&mut h, to);
    assert_eq!(span(&h, 11).0, t(8.5), "the leader did not land on its second cut");
    assert_eq!(span(&h, 12).0, t(11.0), "the reversed member did not step two of its own cuts");

    // a member with one cut that way stops them all after one, and is the red one
    let mut short = ev(13, 3, 14.0, 0.7, 0.5);
    short.reversed = false;
    let mut h = scene([originals(), vec![leader(), reversed(), short]].concat(), 3.5, 7.5);
    h.state_mut().select_only(ClipId(11));
    h.state_mut().toggle_selected(ClipId(12));
    h.state_mut().toggle_selected(ClipId(13));
    let from = edge_at(&h, t(10.0), 1, 2.0);
    let to = edge_at(&h, t(8.5), 1, 2.0);
    drag(&mut h, from, to, egui::Modifiers::NONE);
    let b = h.state().blocked.expect("the member that runs short is not drawn red");
    assert_eq!(b.lane, 3, "the red one is not the member that runs short");
    release(&mut h, to);
    assert_eq!((span(&h, 11).0, span(&h, 12).0, span(&h, 13).0), (t(9.2), t(11.4), t(13.5)), "not all stopped after one step");

    // between cuts: one delta for all, and no cut is near enough to catch
    let mut h = scene([originals(), vec![leader(), reversed()]].concat(), 3.5, 7.5);
    h.state_mut().select_only(ClipId(11));
    h.state_mut().toggle_selected(ClipId(12));
    let from = edge_at(&h, t(10.0), 1, 2.0);
    let to = edge_at(&h, t(9.6), 1, 2.0);
    drag(&mut h, from, to, egui::Modifiers::NONE);
    release(&mut h, to);
    let (d11, d12) = (span(&h, 11).0 - t(10.0), span(&h, 12).0 - t(12.0));
    assert_eq!(d11, d12, "between cuts the edges did not share one delta");
}

#[test]
fn t4475_double_click_an_edge_fills_each_selected_event_to_its_neighbour() {
    // three events with 0.3, 0.5 and 1.0 s before the next on their tracks; the last has 0.4 s of material left
    let mut h = scene_dt(
        vec![
            ev(1, 0, 0.0, 1.0, 0.0),
            ev(2, 0, 1.3, 1.0, 0.0),
            ev(3, 1, 0.0, 1.0, 0.0),
            ev(4, 1, 1.5, 1.0, 0.0),
            ev(5, 2, 0.0, 1.0, 8.6),
            ev(6, 2, 2.0, 1.0, 0.0),
        ],
        10.0,
        0.0,
        Some(0.02),
    );
    for id in [1, 3, 5] {
        h.state_mut().toggle_selected(ClipId(id));
    }
    let depth = h.state().model.undo_depth();
    let at = edge_at(&h, t(1.0), 0, -2.0);
    h.hover_at(at);
    h.step();
    for _ in 0..2 {
        for pressed in [true, false] {
            h.event(egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE });
            h.step();
        }
    }
    h.step();
    assert_eq!((span(&h, 1).1, span(&h, 3).1), (t(1.3), t(1.5)), "the first two do not touch their neighbours");
    assert_eq!(span(&h, 5).1, t(1.4), "the third did not grow to its material's end");
    assert_eq!((span(&h, 2).0, span(&h, 4).0, span(&h, 6).0), (t(1.3), t(1.5), t(2.0)), "something after them moved");
    assert_eq!(h.state().model.undo_depth(), depth + 1, "the fill is not one undo step");
    let said = h.state().status.as_ref().map(|s| s.0.clone()).unwrap_or_default();
    assert_eq!(said, crate::tf!(crate::i18n::k::mass::FILLED, 3, 1, 0), "the status line does not say the one out of material");
    assert!(h.state().fx_editors.iter().all(|e| !e.open), "the edge's double click opened the effects window");
}

#[test]
fn t4476_trims_to_the_playhead_act_on_the_selection() {
    // four events, three crossing 5 s
    let mut h = scene(
        vec![ev(1, 0, 4.0, 2.0, 0.0), ev(2, 1, 4.5, 2.0, 0.0), ev(3, 2, 3.0, 3.0, 0.0), ev(4, 3, 1.0, 2.0, 1.0)],
        10.0,
        0.0,
    );
    for id in [1, 2, 3, 4] {
        h.state_mut().toggle_selected(ClipId(id));
    }
    h.state().player.seek(t(5.0));
    h.step();
    h.state_mut().trim_selected_end_to_cursor();
    h.step();
    for id in [1, 2, 3] {
        assert_eq!(span(&h, id).1, t(5.0), "event {id} does not end at the playhead");
    }
    assert_eq!(span(&h, 4).1, t(3.0), "the event the playhead does not cross was trimmed");
    let said = h.state().status.as_ref().map(|s| s.0.clone()).unwrap_or_default();
    assert_eq!(said, crate::tf!(crate::i18n::k::mass::UNREACHED, 1, 4), "the status line does not count the unreached");
    // undo, then Extend to playhead: each nearest edge at 5 s, the one before it grown to it
    h.state_mut().undo();
    h.step();
    h.state_mut().edges_to_playhead(crate::mass_edges::EdgeWhich::Nearest);
    h.step();
    assert_eq!(span(&h, 1).0, t(5.0), "the first's nearer edge (its start) is not at the playhead");
    assert_eq!(span(&h, 2).0, t(5.0), "the second's nearer edge (its start) is not at the playhead");
    assert_eq!(span(&h, 4).1, t(5.0), "the event before the playhead did not grow to it");
}

#[test]
fn t4478_a_fade_on_a_selected_event_sets_every_selected_fade() {
    let mut h = scene(vec![ev(1, 0, 0.0, 2.0, 0.0), ev(2, 1, 1.0, 2.0, 0.0), ev(3, 2, 4.0, 0.3, 0.0)], 10.0, 0.0);
    for id in [1, 2, 3] {
        h.state_mut().toggle_selected(ClipId(id));
    }
    let depth = h.state().model.undo_depth();
    // the release body of a top-left corner dragged to 0.5 s
    h.state_mut().commit_fade_handle(ClipId(1), true, t(0.5).0);
    h.step();
    let fade_in = |h: &Harness<'static, KtApp>, id: u64| {
        h.state().model.project().transitions.iter().find(|x| x.a.is_none() && x.b == Some(ClipId(id))).map(|x| x.out_offset)
    };
    assert_eq!((fade_in(&h, 1), fade_in(&h, 2)), (Some(t(0.5)), Some(t(0.5))), "the selection's fades do not share the length");
    assert_eq!(fade_in(&h, 3), Some(t(0.3)), "a fade longer than its event's body was not kept within it");
    assert_eq!(h.state().model.undo_depth(), depth + 1, "the fades are not one undo step");
}

#[test]
fn t4479_a_level_drag_on_a_selected_event_moves_every_selected_level() {
    let a = |id: u64, lane: u32, db: f32| {
        let mut c = ev(id, lane, 0.0, 2.0, 0.0);
        c.kind = ClipKind::Audio;
        c.gain_db = db;
        c
    };
    let clips = vec![a(1, 0, 0.0), a(2, 1, -3.0), ev(3, 0, 0.0, 2.0, 0.0)];
    let mut h = scene(clips, 10.0, 0.0);
    for id in [1, 2, 3] {
        h.state_mut().toggle_selected(ClipId(id));
    }
    // the live value of a drag of event 1's level to −6 dB, then its release
    h.state_mut().live_gain = Some((ClipId(1), -6.0));
    h.state_mut().commit_level(ClipId(1));
    h.step();
    let gain = |h: &Harness<'static, KtApp>, id: u64| h.state().model.project().clips.iter().find(|c| c.id == ClipId(id)).unwrap().gain_db;
    assert_eq!((gain(&h, 1), gain(&h, 2)), (-6.0, -9.0), "the selected audio levels did not move by the same dB");
    let op = h.state().model.project().clips.iter().find(|c| c.id == ClipId(3)).unwrap().opacity;
    assert_eq!(op, 1.0, "a video event's opacity moved with an audio level");
}

#[test]
fn t4477_a_slip_of_a_selected_event_slips_the_selection() {
    let mut h = scene(vec![ev(1, 0, 1.0, 1.0, 2.0), ev(2, 1, 3.0, 1.0, 1.0), ev(3, 2, 5.0, 1.0, 0.3)], 10.0, 0.0);
    for id in [1, 2] {
        h.state_mut().toggle_selected(ClipId(id));
    }
    // Shift on the first one's body, 0.5 s left: both slip, the unselected one stays
    let from = edge_at(&h, t(1.5), 0, 0.0);
    let to = edge_at(&h, t(1.0), 0, 0.0);
    drag(&mut h, from, to, egui::Modifiers::SHIFT);
    release(&mut h, to);
    let si = |h: &Harness<'static, KtApp>, id: u64| span(h, id).2;
    assert_eq!((span(&h, 1).0, span(&h, 2).0), (t(1.0), t(3.0)), "a slip moved an event");
    let (d1, d2) = (si(&h, 1).0 - t(2.0).0, si(&h, 2).0 - t(1.0).0);
    assert!(d1 < 0 && d1 == d2, "the selection did not slip together: {d1} {d2}");
    assert_eq!(si(&h, 3), t(0.3), "an unselected event slipped");
}

#[test]
fn t4480_with_auto_ripple_armed_a_selection_trim_ripples_or_says_why_not() {
    // a gap after each first event: the edge pressed is its own, not a joint's
    let mut h = scene(vec![ev(1, 0, 0.0, 1.0, 0.0), ev(2, 0, 1.2, 1.0, 1.0), ev(3, 1, 0.0, 1.0, 2.0), ev(4, 1, 1.2, 1.0, 3.0)], 10.0, 0.0);
    h.state_mut().start.ripple = crate::ripple_ui::RippleMode::Tracks;
    h.state_mut().select_only(ClipId(1));
    h.state_mut().toggle_selected(ClipId(3));
    // both ends 0.4 s inward: each track closes up after its edge
    let from = edge_at(&h, t(1.0), 0, -2.0);
    let to = edge_at(&h, t(0.6), 0, -2.0);
    drag(&mut h, from, to, egui::Modifiers::NONE);
    release(&mut h, to);
    let end = span(&h, 1).1;
    assert!(end < t(0.8) && span(&h, 3).1 == end, "the ends did not trim together");
    let closed = t(1.2) - (t(1.0) - end);
    assert_eq!((span(&h, 2).0, span(&h, 4).0), (closed, closed), "armed, the events after the edges did not close up by the trim");
    // outward: refused with its reason, nothing changed
    let depth = h.state().model.undo_depth();
    let from = edge_at(&h, end, 0, -2.0);
    let to = edge_at(&h, end + t(0.2), 0, -2.0);
    drag(&mut h, from, to, egui::Modifiers::NONE);
    release(&mut h, to);
    assert_eq!(h.state().model.undo_depth(), depth, "an outward selection trim changed the project while armed");
    let said = h.state().error_status.as_ref().map(|e| e.0.clone()).unwrap_or_default();
    assert_eq!(said, crate::i18n::tr(crate::i18n::k::mass::OUTWARD_NO_RIPPLE), "the refusal does not say why");
}

#[test]
fn t4481_one_armed_outward_extend_pushes_the_tail() {
    let mut h = scene(vec![ev(1, 0, 0.0, 1.0, 0.0), ev(2, 0, 1.2, 1.0, 1.0)], 10.0, 0.0);
    h.state_mut().start.ripple = crate::ripple_ui::RippleMode::Tracks;
    h.state_mut().select_only(ClipId(1));
    h.state().player.seek(t(1.1));
    h.step();
    // one selected event, its end 0.1 s short of the playhead: Extend grows it, and the event after follows
    h.state_mut().edges_to_playhead(crate::mass_edges::EdgeWhich::Nearest);
    h.step();
    assert_eq!(span(&h, 1).1, t(1.1), "the edge did not reach the playhead");
    assert_eq!(span(&h, 2).0, t(1.3), "armed, the event after was not pushed by the time the edge took");
    assert!(h.state().error_status.is_none(), "one edge was refused as several");
}
