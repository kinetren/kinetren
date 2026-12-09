//! frame-hold-kinds stage 2 (the owner's H30): the picture hold, Copy frame, the hold's submenu under the ripple mode,
//! and Copy frame's three entries.

use crate::app::KtApp;
use crate::i18n::{Lang, k, tr};
use crate::ripple_ui::RippleMode;
use eframe::egui;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use kt_model::*;
use kt_time::Tick;

const S: i64 = 90_000;

fn event(id: u64, kind: ClipKind, lane: u32, start: i64, dur: i64, group: Option<u64>) -> ClipEvent {
    let mut c = crate::node_editor_tests::clip(id, kind, vec![]);
    (c.link_group, c.lane, c.start, c.duration, c.source_in) = (group.map(GroupId), lane, Tick(start), Tick(dur), Tick(0));
    c.media = MediaId(1);
    c
}

/// A 128×72 edit: a ramp A/V pair 0–8 s (group 7), the video shrunk to half the frame, and an event after it at 8–10 s
/// on the same video track; the playhead at 3 s, the project a file in `dir`.
fn scene(dir: &std::path::Path) -> Harness<'static, KtApp> {
    let mut h = crate::layout_tests::harness_lang_dt(Lang::En, Some(0.02));
    crate::layout_tests::edit_project(h.state_mut(), |p| {
        p.settings.width = 128;
        p.settings.height = 72;
        p.media.push(MediaRef::new(MediaId(1), "synth:ramp"));
        let mut v = event(1, ClipKind::Video, 0, 0, 8 * S, Some(7));
        v.fx = vec![FxInstance::geometry_zoom(0.5)];
        p.clips.push(v);
        p.clips.push(event(2, ClipKind::Audio, 0, 0, 8 * S, Some(7)));
        p.clips.push(event(3, ClipKind::Video, 0, 8 * S, 2 * S, None));
    });
    h.state_mut().project_path = Some(dir.join("demo.ktren"));
    h.state_mut().player.seek(Tick(3 * S));
    for _ in 0..3 {
        h.step();
    }
    h
}

fn temp(name: &str) -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!("kt-frame-hold-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn wait_done(h: &mut Harness<'static, KtApp>) {
    crate::layout_tests::step_until(h, "the frame's job never ended", |a| a.frame_save.job.is_none());
    h.step();
}

/// The events by kind, in time order: (start, duration, source_in, media).
fn spans(h: &Harness<'static, KtApp>, kind: ClipKind) -> Vec<(i64, i64, i64, u64)> {
    let mut v: Vec<_> = h
        .state()
        .model
        .project()
        .clips
        .iter()
        .filter(|c| c.kind == kind && c.lane == 0)
        .map(|c| (c.start.0, c.duration.0, c.source_in.0, c.media.0))
        .collect();
    v.sort();
    v
}

/// t4423 (frame-hold-kinds D2, D3 ripple off): "As a picture" renders the event's frame at the playhead ALONE into the
/// frames folder beside the project, transparent where the event does not cover the frame, and when it lands stands it
/// 2 s between the event's halves, linked with them, in one undo step. The event keeps its length: its right half goes
/// on from the held frame and gives its last 2 s; the audio partner leaves a 2 s gap; the event after it stays. An
/// undo gives the project back as it was.
#[test]
fn t4423_a_picture_hold_stands_between_the_halves() {
    let dir = temp("t4423");
    let mut h = scene(&dir);
    let before = h.state().model.project().clone();
    let depth = h.state().model.undo_depth();
    h.state_mut().hold_picture(&[ClipId(1)]);
    assert!(h.state().frame_save.running_at.is_some(), "the picture's render is not said over the preview");
    wait_done(&mut h);
    let Some(still) = h.state().model.project().media.iter().find(|m| m.path.ends_with(".png")).cloned() else {
        // a machine with no adapter: refused, and said
        assert!(h.state().error_status.is_some(), "no picture and nothing said");
        return;
    };
    assert_eq!(h.state().model.undo_depth(), depth + 1, "the picture hold is not one undo step");
    let path = std::path::PathBuf::from(&still.path);
    assert!(path.starts_with(dir.join("demo frames")), "the picture is not in the frames folder: {}", path.display());
    assert!(still.still_of.is_none(), "the picture hold's picture follows a moment: it never changes");
    // the event alone, transparent where its half-size picture does not cover the frame
    let png = image::open(&path).expect("the picture opens").to_rgba8();
    assert_eq!(png.dimensions(), (128, 72));
    assert_eq!(png.get_pixel(2, 2)[3], 0, "the corner is not transparent: other tracks or a background were baked in");
    assert_eq!(png.get_pixel(64, 36)[3], 255, "the event's picture is not in it");
    let m = still.id.0;
    assert_eq!(
        spans(&h, ClipKind::Video),
        vec![(0, 3 * S, 0, 1), (3 * S, 2 * S, 0, m), (5 * S, 3 * S, 3 * S, 1), (8 * S, 2 * S, 0, 1)],
        "the halves, the picture between them and the event after it"
    );
    assert_eq!(spans(&h, ClipKind::Audio), vec![(0, 3 * S, 0, 1), (5 * S, 3 * S, 3 * S, 1)], "the audio partner's gap");
    // linked: the picture with the left half, the right halves with each other
    let p = h.state().model.project();
    let group = |start: i64, kind: ClipKind| p.clips.iter().find(|c| c.kind == kind && c.lane == 0 && c.start.0 == start).unwrap().link_group;
    assert_eq!(group(3 * S, ClipKind::Video), group(0, ClipKind::Video), "the picture is not linked with the event");
    assert!(group(5 * S, ClipKind::Video).is_some() && group(5 * S, ClipKind::Video) == group(5 * S, ClipKind::Audio), "the right halves parted");
    assert_ne!(group(5 * S, ClipKind::Video), group(0, ClipKind::Video), "the right halves share the left's group");
    h.state_mut().undo();
    h.step();
    assert_eq!(h.state().model.project().clips, before.clips, "the undo did not give the edit back");
}

/// t4424 (frame-hold-kinds D4): Copy frame renders the frame the preview shows into a still card in the bin (sync Off) —
/// one undo step, the card — and puts a 2 s video event of it on the clipboard, said with the paste key; the ordinary
/// paste lays it at the playhead.
/// - **PATH** the playhead on an event → Copy frame → "saving the frame …" over the preview, then a still card in the bin
///   and "Frame copied — paste it with Ctrl+V" → move the playhead to 9 s → Ctrl+V → a 2 s event of that frame at 9 s
#[test]
fn t4424_copy_frame_is_a_card_and_a_clip_on_the_clipboard() {
    let dir = temp("t4424");
    let mut h = scene(&dir);
    let depth = h.state().model.undo_depth();
    h.state_mut().copy_frame();
    assert!(h.state().frame_save.copy, "Copy frame armed nothing");
    wait_done(&mut h);
    let Some(card) = h.state().model.project().media.iter().find(|m| m.still_of.is_some()).cloned() else {
        assert!(h.state().error_status.is_some(), "no card and nothing said");
        return;
    };
    assert_eq!(card.still_of.unwrap().sync, StillSync::Off, "the copied frame follows its moment");
    assert_eq!(h.state().model.undo_depth(), depth + 1, "the card is not one undo step");
    let block = &h.state().clipboard;
    assert_eq!(block.clips.len(), 1, "the clipboard is not one event");
    let c = &block.clips[0];
    assert_eq!((c.kind, c.media, c.duration), (ClipKind::Video, card.id, crate::app::FRAME_HOLD), "the clipboard's event");
    let paste = h.state().start.controls.label(crate::controls::Cmd::Paste).to_string();
    assert!(h.state().status.as_ref().is_some_and(|(m, _)| m.contains(&paste)), "the paste key is not said: {:?}", h.state().status);
    assert!(!h.state().frame_save.copy, "Copy frame stays armed");
    // the ordinary paste, at the playhead
    h.state_mut().player.seek(Tick(9 * S));
    h.step();
    h.state_mut().paste_at(Tick(9 * S), Some((LaneKind::Video, 1)));
    h.step();
    let pasted = h.state().model.project().clips.iter().find(|c| c.media == card.id).cloned().expect("the paste laid nothing");
    assert_eq!((pasted.start, pasted.duration), (Tick(9 * S), crate::app::FRAME_HOLD), "the pasted frame");
    // found-defects 943 (spec-features' B1 on 77b3718b): the card undone, its id free, another card takes it; the paste
    // still lays the COPIED frame (its card back in the same step), never the other card, and says no raw error
    h.state_mut().undo();
    h.state_mut().undo();
    h.step();
    assert!(!h.state().model.project().media.iter().any(|m| m.id == card.id), "the undo left the card");
    h.state_mut().player.seek(Tick(S));
    h.step();
    h.state_mut().save_frame_into_bin();
    wait_done(&mut h);
    let other = h.state().model.project().media.iter().find(|m| m.still_of.is_some()).cloned().expect("the other card");
    assert_eq!(other.id, card.id, "scene guard: the other card did not take the freed id");
    assert_ne!(other.path, card.path, "scene guard: the two cards share a file");
    let depth = h.state().model.undo_depth();
    h.state_mut().paste_at(Tick(9 * S), Some((LaneKind::Video, 1)));
    h.step();
    let p = h.state().model.project();
    let pasted = p.clips.iter().find(|c| c.start == Tick(9 * S) && c.lane == 1).cloned().expect("the paste laid nothing");
    let named = p.media.iter().find(|m| m.id == pasted.media).expect("the pasted event names no media");
    assert_eq!(named.path, card.path, "the paste laid another card's picture");
    assert_eq!(named.still_of.map(|o| o.sync), Some(StillSync::Off), "the card came back without its origin");
    assert_eq!(h.state().model.undo_depth(), depth + 1, "the card's return and the paste are not one step");
}

/// t4426 (frame-hold-kinds D3, 3.1b; `ripple-and-trim-modes` D3): the hold's submenu holds Synced and As a picture, each
/// hint saying before the click what happens to the length. With auto-ripple on, Synced inserts: the event grows by 2 s
/// and the event after it moves 2 s later; As a picture keeps the right half whole and moves it and what follows.
/// - **PATH** turn auto-ripple on → right-click an event under the playhead → hover "Hold frame at playhead" → "Synced H"
///   and "As a picture" stand in the submenu → hover "As a picture" → the status line says it inserts 2 s and what follows
///   moves → click "Synced" → the event is 2 s longer, the next event 2 s later → undo → "As a picture" → when its frame
///   lands, the picture stands 2 s between the halves and the next event is 2 s later
#[test]
fn t4426_the_hold_s_submenu_inserts_with_ripple_on() {
    let dir = temp("t4426");
    let mut h = scene(&dir);
    h.state_mut().start.ripple = RippleMode::Tracks;
    h.state_mut().select_only(ClipId(1));
    h.step();
    let g = h.state().tl_geom.clone().unwrap();
    crate::reach_tests::right_click(&mut h, egui::pos2(g.tick_to_x(6 * S), g.lane_top(ClipKind::Video, 0) + 20.0));
    let sub = crate::widgets::field_probe::rect_of("clip.hold_frame").expect("the event's menu has no hold");
    h.hover_at(sub.center());
    for _ in 0..3 {
        h.step();
    }
    let key = h.state().start.controls.label(crate::controls::Cmd::HoldFrame).to_string();
    assert!(h.query_by_label(&format!("{}\t{key}", tr(k::tl::menu::HOLD_SYNCED))).is_some(), "no Synced with its key");
    assert!(h.query_by_label(tr(k::tl::menu::HOLD_PICTURE)).is_some(), "no As a picture");
    let pic = crate::widgets::field_probe::rect_of("clip.hold_picture").expect("As a picture has no place");
    h.hover_at(pic.center());
    for _ in 0..2 {
        h.step();
    }
    assert!(
        h.state().status_line_shown.0.contains(tr(k::tl::menu::HOLD_PICTURE_RIPPLE_HINT)),
        "the status line does not say the picture inserts: {}",
        h.state().status_line_shown.0
    );
    h.get_by_label(&format!("{}\t{key}", tr(k::tl::menu::HOLD_SYNCED))).click();
    h.step();
    h.step();
    let p = h.state().model.project();
    let ev = p.clips.iter().find(|c| c.id == ClipId(1)).unwrap();
    assert_eq!((ev.start, ev.duration), (Tick(0), Tick(10 * S)), "the synced hold did not insert");
    assert_eq!(ev.holds, vec![Hold { at: Tick(3 * S), len: Tick(2 * S) }], "the hold stands on the playhead's frame");
    assert_eq!(p.clips.iter().find(|c| c.id == ClipId(3)).unwrap().start, Tick(10 * S), "the event after it did not move");
    let partner = p.clips.iter().find(|c| c.id == ClipId(2)).unwrap();
    assert_eq!(partner.duration, Tick(10 * S), "the audio partner did not hold with it");
    h.state_mut().undo();
    h.step();
    // the picture, ripple on: the right half whole, moved with what follows
    h.state_mut().hold_picture(&[ClipId(1)]);
    wait_done(&mut h);
    let Some(still) = h.state().model.project().media.iter().find(|m| m.path.ends_with(".png")).map(|m| m.id.0) else {
        assert!(h.state().error_status.is_some(), "no picture and nothing said");
        return;
    };
    assert_eq!(
        spans(&h, ClipKind::Video),
        vec![(0, 3 * S, 0, 1), (3 * S, 2 * S, 0, still), (5 * S, 5 * S, 3 * S, 1), (10 * S, 2 * S, 0, 1)],
        "the picture inserted with ripple on"
    );
    assert_eq!(spans(&h, ClipKind::Audio), vec![(0, 3 * S, 0, 1), (5 * S, 5 * S, 3 * S, 1)], "the audio partner's silence");
}

/// t4427 (frame-hold-kinds D4, 3.2): Copy frame has three entries, one body: the preview's right-click menu, the event's
/// menu and its key (Ctrl+Alt+C in our style), each starting the frame's render into a card that goes onto the clipboard.
/// - **PATH** right-click the preview → "Copy frame Ctrl+Alt+C" stands under "Save frame as image" → click it → "saving
///   the frame …" over the preview, then "Frame copied — paste it with Ctrl+V" → right-click an event → "Copy the frame
///   shown" → the same → press Ctrl+Alt+C → the same
#[test]
fn t4427_copy_frame_from_the_preview_the_event_and_the_key() {
    let dir = temp("t4427");
    let mut h = scene(&dir);
    let key = h.state().start.controls.label(crate::controls::Cmd::CopyFrame).to_string();
    assert_eq!(key, "Ctrl+Alt+C");
    let label = format!("{}\t{key}", tr(k::tl::menu::COPY_FRAME));
    let started = |h: &Harness<'static, KtApp>| h.state().frame_save.copy && h.state().frame_save.job.is_some();
    // the preview's menu
    let centre = h.state().preview_rect.center();
    crate::reach_tests::right_click(&mut h, centre);
    assert!(crate::widgets::field_probe::rect_of("preview.copy_frame").is_some(), "the preview's menu has no Copy frame");
    h.get_by_label(&label).click();
    h.step();
    assert!(started(&h), "the preview's Copy frame started nothing");
    wait_done(&mut h);
    let cards = |h: &Harness<'static, KtApp>| h.state().model.project().media.iter().filter(|m| m.still_of.is_some()).count();
    if cards(&h) == 0 {
        assert!(h.state().error_status.is_some(), "no card and nothing said");
        return;
    }
    // the event's menu
    let g = h.state().tl_geom.clone().unwrap();
    crate::reach_tests::right_click(&mut h, egui::pos2(g.tick_to_x(6 * S), g.lane_top(ClipKind::Video, 0) + 20.0));
    assert!(crate::widgets::field_probe::rect_of("clip.copy_frame").is_some(), "the event's menu has no Copy frame");
    // in an event's menu the row says it is the frame shown, not this event's (rule 18, spec-features' A1)
    h.get_by_label(&format!("{}\t{key}", tr(k::tl::menu::COPY_FRAME_SHOWN))).click();
    h.step();
    assert!(started(&h), "the event's Copy frame started nothing");
    wait_done(&mut h);
    assert_eq!(cards(&h), 2, "the event's Copy frame made no card");
    // the key
    h.key_press_modifiers(egui::Modifiers { ctrl: true, alt: true, ..Default::default() }, egui::Key::C);
    h.step();
    assert!(started(&h), "Ctrl+Alt+C started nothing");
    wait_done(&mut h);
    assert_eq!(cards(&h), 3, "the key made no card");
    assert_eq!(h.state().clipboard.clips.len(), 1, "the clipboard is not the last frame's event");
}

/// t4423b (frame-hold-kinds D1, D2, the owner's H30 "я не могу захолдить композиции"): a composition instance holds as
/// a picture: the reel's frame at the playhead stands 2 s between the instance's halves, and the picture stays as it was
/// rendered after the composition is edited. An event of the composition expanded in place says to open the
/// composition.
/// - **PATH** the playhead inside a composition on the timeline → right-click it → "Hold frame at playhead ▸ As a
///   picture" → "saving the frame …" over the preview → the composition in two halves with its frame as a 2 s picture
///   between them → change the composition → the picture stays as it was
#[test]
fn t4423b_a_composition_holds_as_a_picture() {
    let dir = temp("t4423b");
    let mut h = crate::layout_tests::harness_lang_dt(Lang::En, Some(0.02));
    crate::layout_tests::edit_project(h.state_mut(), |p| {
        p.settings.width = 128;
        p.settings.height = 72;
        p.media.push(MediaRef::new(MediaId(1), "synth:ramp"));
        let mut reel = Sequence::new(MediaId(50), "inner");
        reel.clips = vec![event(10, ClipKind::Video, 0, 0, 20 * S, None)].into();
        p.sequences.push(reel);
        let mut inst = event(1, ClipKind::Video, 0, 0, 8 * S, None);
        inst.media = MediaId(50);
        p.clips.push(inst);
    });
    h.state_mut().project_path = Some(dir.join("demo.ktren"));
    h.state_mut().player.seek(Tick(3 * S));
    for _ in 0..3 {
        h.step();
    }
    // an event of the composition expanded in place: the render cannot reach its address, and the refusal says where
    // it can (spec-features' B2 on 77b3718b)
    h.state_mut().expand_in_place(ClipId(1));
    h.step();
    let inner = h.state().model.project().clips.iter().find(|c| c.media == MediaId(1)).map(|c| c.id).expect("the band's event");
    h.state_mut().hold_picture(&[inner]);
    assert_eq!(h.state().error_status.as_ref().map(|e| e.0.as_str()), Some(tr(k::msg::PICTURE_IN_BAND)), "the band's refusal");
    assert!(h.state().frame_save.job.is_none(), "a band's event started a render");
    h.state_mut().expand_in_place(ClipId(1));
    h.step();
    assert!(h.state().model.bands().is_empty(), "scene guard: the band did not close");
    h.state_mut().hold_picture(&[ClipId(1)]);
    wait_done(&mut h);
    let Some(still) = h.state().model.project().media.iter().find(|m| m.path.ends_with(".png")).cloned() else {
        assert!(h.state().error_status.is_some(), "no picture and nothing said");
        return;
    };
    assert_eq!(
        spans(&h, ClipKind::Video),
        vec![(0, 3 * S, 0, 50), (3 * S, 2 * S, 0, still.id.0), (5 * S, 3 * S, 3 * S, 50)],
        "the composition's halves and its picture between them"
    );
    let bytes = std::fs::read(&still.path).unwrap();
    assert!(h.state_mut().apply(Command::SetOpacity { id: ClipId(1), opacity: 0.3 }));
    for _ in 0..5 {
        h.step();
    }
    assert_eq!(std::fs::read(&still.path).unwrap(), bytes, "the picture changed after the edit");
    assert_eq!(h.state().model.project().media.iter().find(|m| m.id == still.id).map(|m| m.path.clone()), Some(still.path), "the picture's card moved");
}
