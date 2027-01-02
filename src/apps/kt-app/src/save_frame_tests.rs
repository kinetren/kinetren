//! save-frame stage B (F-EXP-011): the frame the preview shows, saved as a picture from three entries by one body.

use crate::app::KtApp;
use crate::i18n::Lang;
use crate::save_frame::{FrameSize, frame_file_name, marker_at};
use eframe::egui;
use egui_kittest::Harness;
use kt_model::*;
use kt_time::Tick;

const S: i64 = 90_000;

fn video(id: u64, start: i64, dur: i64) -> ClipEvent {
    let mut c = crate::node_editor_tests::clip(id, ClipKind::Video, vec![]);
    (c.link_group, c.start, c.duration, c.source_in) = (None, Tick(start), Tick(dur), Tick(0));
    c
}

/// A 640×360 edit of a ramp 0–8 s, the playhead at 3 s 12 frames, a range marker "hook" 2–5 s.
fn scene() -> Harness<'static, KtApp> {
    let mut h = crate::layout_tests::harness_lang_dt(Lang::En, Some(0.02));
    crate::layout_tests::edit_project(h.state_mut(), |p| {
        p.settings.width = 640;
        p.settings.height = 360;
        p.media.push(MediaRef::new(MediaId(1), "synth:ramp"));
        p.clips.push(video(1, 0, 8 * S));
        p.markers.push(mark(2 * S, 3 * S, "hook"));
    });
    h.state_mut().player.seek(Tick(3 * S + 12 * 3000));
    for _ in 0..3 {
        h.step();
    }
    h
}

fn mark(t: i64, dur: i64, name: &str) -> Marker {
    let mut m = Marker::named(Tick(t), name);
    m.duration = Tick(dur);
    m
}

fn temp(name: &str) -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!("kt-save-frame-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn wait_done(h: &mut Harness<'static, KtApp>) {
    crate::layout_tests::step_until(h, "the frame's job never ended", |a| a.frame_save.job.is_none());
    h.step();
}

/// t4352 (save-frame D6): the default name is the project's, the marker's, the frame's time; a point marker on the frame
/// names it before a range around it; the program's own marks name nothing.
#[test]
fn t4352_a_frame_is_named_like_a_render() {
    let at = Tick(3 * S + 12 * 3000);
    let mut p = crate::layout_tests::harness_lang_dt(Lang::En, None).state().model.project().clone();
    p.settings.fps = 30;
    p.markers.push(mark(2 * S, 3 * S, "hook"));
    p.markers.push(mark(0, 10 * S, "whole"));
    assert_eq!(marker_at(&p, at, 30).as_deref(), Some("hook"), "the innermost range");
    assert_eq!(frame_file_name(Some("demo"), Some("hook"), at, 30, "png"), "kt-demo-hook-00h00m03s12f.png");
    p.markers.push(mark(3 * S + 12 * 3000 + 100, 0, "beat"));
    assert_eq!(marker_at(&p, at, 30).as_deref(), Some("beat"), "a point marker on the frame first");
    let mut gap = mark(at.0, 0, "gap");
    gap.kind = MarkerKind::Check { check: "gaps".into() };
    p.markers.push(gap);
    assert_eq!(marker_at(&p, at, 30).as_deref(), Some("beat"), "a check's finding named the frame");
    assert_eq!(frame_file_name(None, None, Tick(3725 * S), 25, "jpg"), "kt-untitled-01h02m05s00f.jpg");
    assert_eq!(frame_file_name(Some("my clip/2"), None, Tick(0), 30, "png"), "kt-my-clip_2-00h00m00s00f.png");
}

/// t4353 (save-frame D5, rules 17 and 22): the preview's menu, File › Export and the key reach one body: each takes the
/// frame shown at the size picked; the sizes say their pixels, 1280×720 only for a 16:9 frame larger than it.
/// - **PATH** right click the preview → Save frame as image ▸ shows "Full size (640×360)" and "Half size (320×180)" →
///   click Half size → the save dialog; File › Export ▸ Frame as image ▸ the same sizes; Ctrl+Shift+E saves at the last
///   size picked
#[test]
fn t4353_three_entries_one_body() {
    use egui_kittest::kittest::Queryable;
    let mut h = scene();
    let dir = temp("t4353");
    h.state_mut().frame_save.test_pick = Some(dir.join("missing-dir").join("f.png"));
    let pressed = |h: &Harness<'static, KtApp>| h.state().frame_save.pressed.as_ref().map(|f| (f.size, f.at));
    let at = Tick(3 * S + 12 * 3000);
    // the preview's menu
    let centre = h.state().preview_rect.center();
    crate::reach_tests::right_click(&mut h, centre);
    let sub = crate::widgets::field_probe::rect_of("preview.save_frame").expect("the preview's menu has no Save frame");
    h.hover_at(sub.center());
    for _ in 0..3 {
        h.step();
    }
    assert!(h.query_by_label("Half size (320×180)").is_some(), "the half size does not say its pixels");
    assert!(h.query_by_label("1280×720").is_none(), "1280×720 is offered for a frame smaller than it");
    // the key on the last size's row (Full by default), none on the others
    assert!(h.query_by_label("Full size (640×360)\tCtrl+Shift+E").is_some(), "the key is not on the last size's row");
    h.get_by_label("Half size (320×180)").click();
    h.step();
    assert_eq!(pressed(&h), Some(((320, 180), at)), "the preview's entry did not take the shown frame at half size");
    wait_done(&mut h);
    // File › Export ▸ Frame as image ▸
    h.state_mut().frame_save.pressed = None;
    let file = crate::widgets::field_probe::rect_of("menu.file").unwrap();
    crate::reach_tests::click_at(&mut h, file.center());
    h.step();
    let export = crate::widgets::field_probe::rect_of("file.export").expect("File › Export");
    h.hover_at(export.center());
    for _ in 0..3 {
        h.step();
    }
    let frame = crate::widgets::field_probe::rect_of("file.export_frame").expect("File › Export ▸ Frame as image");
    h.hover_at(frame.center());
    for _ in 0..3 {
        h.step();
    }
    // the last size was Half: the key stands on its row now
    h.get_by_label("Half size (320×180)\tCtrl+Shift+E").click();
    h.step();
    assert_eq!(pressed(&h), Some(((320, 180), at)), "File › Export did not take the shown frame");
    wait_done(&mut h);
    // the key: the last size picked
    h.state_mut().frame_save.pressed = None;
    assert_eq!(h.state().last_frame_size(), FrameSize::Half, "File › Export's size is not the last");
    h.state_mut().save_frame(FrameSize::Half);
    wait_done(&mut h);
    h.state_mut().frame_save.pressed = None;
    h.key_press_modifiers(egui::Modifiers::CTRL | egui::Modifiers::SHIFT, egui::Key::E);
    h.step();
    assert_eq!(pressed(&h), Some(((320, 180), at)), "Ctrl+Shift+E did not save at the last size");
    wait_done(&mut h);
    // the last size and folder outlive the session (rule 23): the workspace file carries them
    let ws = temp("t4353-ws").join("workspace.json");
    crate::user_store::save_workspace_at(&ws, &h.state().workspace);
    let back = crate::user_store::load_workspace_at(&ws);
    assert_eq!(back.frame_size.as_deref(), Some("half"));
    assert_eq!(back.frame_dir, h.state().workspace.frame_dir);
    assert!(back.frame_dir.is_some(), "the folder is not remembered");
    // the key's last size not offered for this frame: the full size, said (spec-features' B1)
    h.state_mut().workspace.frame_size = Some("hd".into());
    h.state_mut().frame_save.pressed = None;
    h.key_press_modifiers(egui::Modifiers::CTRL | egui::Modifiers::SHIFT, egui::Key::E);
    h.step();
    assert_eq!(pressed(&h), Some(((640, 360), at)), "1280×720 for a 640×360 frame did not fall back to the full size");
    assert!(h.state().notices.iter().any(|n| n.text.contains("1280×720") && n.text.contains("640×360")), "the fallback is not said");
    wait_done(&mut h);
    // a 16:9 frame larger than 1280×720 offers it
    assert_eq!(FrameSize::Hd.dims((1920, 1080)), Some((1280, 720)));
    assert_eq!(FrameSize::Hd.dims((1080, 1920)), None, "a vertical frame is offered 1280×720");
    let _ = std::fs::remove_dir_all(&dir);
}

/// t4354 (save-frame D7): an existing file is asked about with the render's question; another name opens the save step
/// again and nothing is written; Replace writes the pressed frame, whole, with no temporary left.
/// - **PATH** right click the preview → Save frame as image ▸ Full size → the same name as before → the question
///   "already exists … Replace it?" → Choose another name → the save step again → Replace → the status line "saved …
///   640×360"
#[test]
fn t4354_an_existing_frame_is_asked_about() {
    let mut h = scene();
    let dir = temp("t4354");
    let path = dir.join("cover.png");
    std::fs::write(&path, b"the person's picture").unwrap();
    h.state_mut().frame_save.test_pick = Some(path.clone());
    h.state_mut().save_frame(FrameSize::Full);
    crate::layout_tests::step_until(&mut h, "no question about the existing file", |a| a.ask.is_some());
    assert_eq!(h.state().ask, Some(crate::app::Ask::OverwriteFrame { path: path.clone() }));
    assert_eq!(std::fs::read(&path).unwrap(), b"the person's picture", "written before the answer");
    // another name: the save step again (the tests' dialog names the same file: asked again)
    h.state_mut().answer_ask(crate::app::Answer::No);
    crate::layout_tests::step_until(&mut h, "the save step did not come back", |a| a.ask.is_some());
    assert_eq!(std::fs::read(&path).unwrap(), b"the person's picture", "another name wrote the file");
    h.state_mut().answer_ask(crate::app::Answer::Yes);
    wait_done(&mut h);
    let bytes = std::fs::read(&path).unwrap();
    let said = h.state().status.as_ref().map(|s| s.0.clone()).unwrap_or_default();
    if said.contains("no video device") || h.state().error_status.is_some() {
        // a machine with no adapter: refused, the file untouched
        assert_eq!(bytes, b"the person's picture");
    } else {
        let img = image::load_from_memory(&bytes).expect("Replace wrote a picture");
        assert_eq!((img.width(), img.height()), (640, 360));
        assert!(said.contains("640×360"), "the status line does not say what was saved: {said}");
    }
    let tmp: Vec<_> = std::fs::read_dir(&dir).unwrap().flatten().filter(|e| e.file_name().to_string_lossy().ends_with(".tmp")).collect();
    assert!(tmp.is_empty(), "a temporary file was left");
    let _ = std::fs::remove_dir_all(&dir);
}

/// t4356 (save-frame D2): inside a composition the frame is the composition's own, at its raster and its time; while
/// playing it is the frame displayed at the press.
/// - **PATH** double click the composition → the preview shows it → right click the preview → Save frame as image ▸
///   Full size (360×360) → Save → Space → Ctrl+Shift+E while it plays → Save
#[test]
fn t4356_the_frame_saved_is_the_one_shown() {
    let mut h = scene();
    {
        let app = h.state_mut();
        let mut p = app.model.project().clone();
        let mut reel = Sequence::new(MediaId(50), "square");
        reel.raster = Some((360, 360));
        reel.clips = vec![video(10, 0, 6 * S)].into();
        p.sequences.push(reel);
        let mut inst = video(2, 8 * S, 6 * S);
        inst.media = MediaId(50);
        p.clips.push(inst);
        p.validate().unwrap();
        app.model = TimelineModel::new(p);
    }
    h.step();
    h.state_mut().enter_nest(ClipId(2));
    h.step();
    h.state_mut().player.seek(Tick(2 * S));
    h.step();
    h.state_mut().frame_save.test_pick = Some(temp("t4356").join("missing").join("f.png"));
    h.state_mut().save_frame(FrameSize::Full);
    let f = h.state().frame_save.pressed.clone().expect("pressed");
    assert_eq!(f.size, (360, 360), "not the composition's raster");
    assert_eq!(f.at, Tick(2 * S), "not the composition's own time");
    assert!(f.project.clips.iter().any(|c| c.id == ClipId(10)), "not the composition's own events");
    wait_done(&mut h);
    // while playing: the frame displayed at the press
    h.state_mut().player.play();
    for _ in 0..5 {
        h.step();
    }
    let shown = kt_time::FpsGrid::new(30).align_floor(h.state().player.video_playhead());
    h.state_mut().save_frame(FrameSize::Full);
    let at = h.state().frame_save.pressed.as_ref().unwrap().at;
    h.state_mut().player.pause();
    assert!((at.0 - shown.0).abs() <= 3 * 3000, "while playing the frame is not the one displayed: {at:?} vs {shown:?}");
    wait_done(&mut h);
}

/// t4357 (save-frame D12): after a frame is saved the program rests: no job, no frame asked for.
#[test]
fn t4357_after_a_save_the_program_rests() {
    crate::alone::own_process!();
    let mut h = scene();
    h.state_mut().frame_save.test_pick = Some(temp("t4357").join("f.png"));
    h.state_mut().save_frame(FrameSize::Half);
    wait_done(&mut h);
    let next = |h: &Harness<'static, KtApp>| h.output().viewport_output[&egui::ViewportId::ROOT].repaint_delay;
    let deadline = kt_time::test_deadline();
    while next(&h) < std::time::Duration::from_secs(3600) {
        assert!(std::time::Instant::now() < deadline, "after the save the program never came to rest");
        h.step();
    }
    assert!(h.state().frame_save.job.is_none());
}

/// t4359 (save-frame D7): a frame that cannot be written leaves no file and no temporary, and the status line says why in
/// the error style.
#[test]
fn t4359_a_failed_save_leaves_nothing() {
    let mut h = scene();
    let dir = temp("t4359");
    let path = dir.join("no-such-folder").join("f.png");
    h.state_mut().frame_save.test_pick = Some(path.clone());
    h.state_mut().save_frame(FrameSize::Full);
    wait_done(&mut h);
    assert!(!path.exists(), "a failed save left a file");
    assert!(!dir.join("no-such-folder").exists());
    assert!(h.state().error_status.is_some(), "the failure is not said as an error");
    let _ = std::fs::remove_dir_all(&dir);
}

/// t4392 (save-frame D13, the owner's G20 "an additional means of synchronization … without clutter in the ui"): three
/// cards saved into the bin from one moment — Off, By hand, Automatic; the edit changes at that moment; the Off card keeps
/// its picture, the hand card is marked changed until Update the frame renders it in one undo step, the automatic one
/// renders by itself at rest.
/// - **PATH** right click the preview → Save frame as image ▸ Into the bin → a still card appears → right click the card
///   → Sync › By hand → change the level of the event at that moment → the card shows the "changed" mark → right click →
///   Update the frame → the mark goes, the card shows the new frame
#[test]
fn t4392_a_still_in_the_bin_follows_the_edit_if_asked() {
    let mut h = scene();
    let dir = temp("t4392");
    h.state_mut().project_path = Some(dir.join("demo.ktren"));
    let mut ids = Vec::new();
    for _ in 0..3 {
        h.state_mut().save_frame_into_bin();
        wait_done(&mut h);
        let doc = h.state().model.doc_arc();
        let m = doc.media.iter().filter(|m| m.still_of.is_some()).map(|m| m.id).find(|id| !ids.contains(id));
        let Some(id) = m else {
            // a machine with no adapter: refused, and said
            assert!(h.state().error_status.is_some(), "no card and nothing said");
            return;
        };
        ids.push(id);
    }
    let path_of = |h: &Harness<'static, KtApp>, id: MediaId| {
        std::path::PathBuf::from(&h.state().model.doc().media.iter().find(|m| m.id == id).unwrap().path)
    };
    assert!(path_of(&h, ids[0]).starts_with(dir.join("demo frames")), "not in the frames folder");
    assert_ne!(path_of(&h, ids[0]), path_of(&h, ids[1]), "two cards share a file");
    h.state_mut().set_still_sync(ids[1], StillSync::Hand);
    h.state_mut().set_still_sync(ids[2], StillSync::Auto);
    let off_bytes = std::fs::read(path_of(&h, ids[0])).unwrap();
    let state = |h: &Harness<'static, KtApp>, id: MediaId| h.state().frame_save.states.get(&id).copied().unwrap_or_default();
    h.step();
    assert!(!state(&h, ids[1]).changed, "nothing changed yet");
    // the edit at that moment
    let before_edit = h.state().model.undo_depth();
    assert!(h.state_mut().apply(Command::SetOpacity { id: ClipId(1), opacity: 0.4 }));
    crate::layout_tests::step_until(&mut h, "the hand card is never marked changed", |a| {
        a.frame_save.states.get(&ids[1]).is_some_and(|s| s.changed)
    });
    // the automatic one renders by itself at rest, and stops being changed
    crate::layout_tests::step_until(&mut h, "the automatic card never followed", |a| {
        a.frame_save.update.is_none() && a.frame_save.states.get(&ids[2]).is_some_and(|s| !s.changed)
    });
    assert!(state(&h, ids[1]).changed, "the hand card followed by itself");
    // the automatic update is not the person's step (C1): only their edit is in the history, and its picture is a
    // new file named by its key
    assert_eq!(h.state().model.undo_depth(), before_edit + 1, "the automatic update stands in the undo history");
    assert!(path_of(&h, ids[2]).to_string_lossy().contains('@'), "the automatic update rewrote the old file");
    assert!(!state(&h, ids[0]).changed, "the Off card is marked");
    assert_eq!(std::fs::read(path_of(&h, ids[0])).unwrap(), off_bytes, "the Off card's picture changed");
    // Update the frame: one undo step, the mark goes
    let depth = h.state().model.undo_depth();
    h.state_mut().update_still(ids[1], false);
    crate::layout_tests::step_until(&mut h, "the hand update never landed", |a| a.frame_save.update.is_none());
    h.step();
    assert!(!state(&h, ids[1]).changed, "Update the frame left the mark");
    assert_eq!(h.state().model.undo_depth(), depth + 1, "the update is not one undo step");
    // its undo names the old file again, which still lies there (C1): card and picture never part
    let (old_path, new_path) = (path_of(&h, ids[1]), path_of(&h, ids[1]));
    assert!(new_path.to_string_lossy().contains('@'), "the update rewrote the old file in place");
    h.state_mut().undo();
    crate::layout_tests::step_until(&mut h, "the undo did not take the card back", |a| {
        a.model.doc().media.iter().any(|m| m.id == ids[1] && !m.path.contains('@'))
    });
    let back = path_of(&h, ids[1]);
    assert!(back.exists(), "the undo names a file that is gone");
    assert_ne!(back, old_path, "scene guard: the update changed the path");
    crate::layout_tests::step_until(&mut h, "after the undo the card is not marked changed", |a| {
        a.frame_save.states.get(&ids[1]).is_some_and(|s| s.changed)
    });
    let _ = std::fs::remove_dir_all(&dir);
}

/// t4359b (spec-features' B3 on c3cbae8c, checklist 35): a running save is said over the preview — the moment it saves
/// and a cancel — where no hover hint covers it; the cancel stops it, nothing is written, and that is said.
/// - **PATH** Ctrl+Shift+E → Save → "saving the frame 00:00:03:12…" with ✕ at the preview's bottom left, while the
///   pointer rests on a toolbar button → click ✕ → "the frame was not saved: stopped"
#[test]
fn t4359b_a_running_save_is_seen_and_can_be_stopped() {
    let mut h = scene();
    let (tx, rx) = std::sync::mpsc::channel::<()>();
    let done = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let flag = done.clone();
    // a save that waits: the drawing and the cancel, not the device's speed
    h.state_mut().frame_save.running_at = Some(Tick(3 * S + 12 * 3000));
    h.state_mut().frame_save.job = Some(crate::bg::BgJob::spawn("export-frame", move |ctl, _send| -> crate::save_frame::Saved {
        while !ctl.should_stop() && rx.recv_timeout(std::time::Duration::from_millis(20)).is_err() {}
        flag.store(true, std::sync::atomic::Ordering::Release);
        Err("stopped".into())
    }));
    // a hover hint stands in the status line: the save is still seen over the picture
    let play = crate::widgets::field_probe::rect_of("menu.file").unwrap();
    h.hover_at(play.center());
    crate::widgets::field_probe::clear_seen();
    h.step();
    h.step();
    let strip = crate::widgets::field_probe::rect_of("frame.saving").expect("the running save is not said over the preview");
    assert!(h.state().preview_rect.contains_rect(strip), "the strip is not on the picture");
    let texts: Vec<String> = crate::reach_tests::painted_texts(&h).into_iter().map(|t| t.drawn).collect();
    assert!(texts.iter().any(|t| t.contains("00:00:03")), "the moment it saves is not said: {texts:?}");
    let cancel = crate::widgets::field_probe::rect_of("frame.cancel").expect("no cancel");
    crate::reach_tests::click_at(&mut h, cancel.center());
    h.step();
    assert!(h.state().frame_save.job.is_none(), "the cancel left the job");
    let deadline = kt_time::test_deadline();
    while !done.load(std::sync::atomic::Ordering::Acquire) {
        assert!(std::time::Instant::now() < deadline, "the job never stopped");
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    crate::widgets::field_probe::clear_seen();
    h.step();
    assert!(crate::widgets::field_probe::rect_of("frame.saving").is_none(), "the strip stays after the cancel");
    let _ = tx.send(());
}

/// t4392b (save-frame D13, spec-features' C2 on 3ca60b6f): an automatic update that fails is tried once for its moment:
/// the card says why, and the rest does not render it again and again until the moment changes or the person asks.
#[test]
#[cfg(unix)] // the folder is made unwritable by its mode bits
fn t4392b_a_failed_automatic_update_is_not_retried_at_rest() {
    let mut h = scene();
    let dir = temp("t4392b");
    h.state_mut().project_path = Some(dir.join("demo.ktren"));
    h.state_mut().save_frame_into_bin();
    wait_done(&mut h);
    let Some(id) = h.state().model.doc().media.iter().find(|m| m.still_of.is_some()).map(|m| m.id) else {
        assert!(h.state().error_status.is_some(), "no card and nothing said");
        return;
    };
    h.state_mut().set_still_sync(id, StillSync::Auto);
    // the frames folder cannot be written: the update fails
    let frames = dir.join("demo frames");
    let mut perm = std::fs::metadata(&frames).unwrap().permissions();
    use std::os::unix::fs::PermissionsExt;
    perm.set_mode(0o500);
    std::fs::set_permissions(&frames, perm.clone()).unwrap();
    assert!(h.state_mut().apply(Command::SetOpacity { id: ClipId(1), opacity: 0.4 }));
    crate::layout_tests::step_until(&mut h, "the failed update is never remembered", |a| {
        a.frame_save.states.get(&id).is_some_and(|s| s.failed)
    });
    // at rest for a while: no new job
    for _ in 0..40 {
        h.step();
        assert!(h.state().frame_save.update.is_none(), "the failed update runs again at rest");
    }
    assert!(h.state().still_hint(id).is_some_and(|t| t.contains("failed")), "the card does not say it failed");
    perm.set_mode(0o700);
    std::fs::set_permissions(&frames, perm).unwrap();
    // the person asks: it runs again
    h.state_mut().update_still(id, false);
    assert!(h.state().frame_save.update.is_some(), "the person's Update the frame did not run");
    crate::layout_tests::step_until(&mut h, "the asked update never landed", |a| a.frame_save.update.is_none());
    h.step();
    assert!(!h.state().frame_save.states.get(&id).is_some_and(|s| s.failed || s.changed), "the asked update did not take");
    let _ = std::fs::remove_dir_all(&dir);
}

/// t4394c (save-frame D13, spec-features' C4 on 3ca60b6f): a synced card placed over its own moment does not follow it —
/// no update runs, the card says why, By hand and Automatic are offered disabled — and follows again once moved away.
#[test]
fn t4394c_a_still_inside_its_own_moment_does_not_follow() {
    let mut h = scene();
    let dir = temp("t4394c");
    h.state_mut().project_path = Some(dir.join("demo.ktren"));
    h.state_mut().save_frame_into_bin();
    wait_done(&mut h);
    let Some(id) = h.state().model.doc().media.iter().find(|m| m.still_of.is_some()).map(|m| m.id) else {
        assert!(h.state().error_status.is_some(), "no card and nothing said");
        return;
    };
    h.state_mut().set_still_sync(id, StillSync::Auto);
    // placed over the moment it captures (3 s 12 frames), on a track above
    let mut c = video(9, 3 * S, 2 * S);
    c.media = id;
    c.lane = 1;
    let mut p = h.state().model.project().clone();
    p.ensure_tracks(LaneKind::Video, 2);
    p.clips.push(c);
    p.validate().unwrap();
    h.state_mut().model = TimelineModel::new(p);
    h.state_mut().model_rev += 1;
    for _ in 0..30 {
        h.step();
        assert!(h.state().frame_save.update.is_none(), "a card over its own moment renders itself");
    }
    assert!(h.state().frame_save.states.get(&id).is_some_and(|s| s.own), "the card over its own moment is not seen so");
    assert!(h.state().still_hint(id).is_some_and(|t| t.contains("own moment")), "the card does not say why");
    let _ = std::fs::remove_dir_all(&dir);
}

/// t4392e (spec-features' A6 on save-frame, and its re-check B1/B2): every update writes `<stem>@<key>.png` and keeps the
/// old one for its undo; after a save the pictures THIS session's landed updates wrote that neither the document nor any
/// undo or redo state names go. Nothing else is touched: the card's first picture, a person's own file, a keyed file the
/// history names, a keyed file of another project or an earlier session in the same folder (frames folders are shared
/// after Save as), and the file of an update still running when the save comes (a held job).
#[test]
fn t4392e_a_save_collects_only_this_sessions_unnamed_pictures() {
    assert!(crate::save_frame::is_keyed_name("demo@00000000000000ff.png"));
    for name in ["demo.png", "demo@ff.png", "demo@00000000000000FF.png", "@00000000000000ff.png", "demo@00000000000000ff.txt"] {
        assert!(!crate::save_frame::is_keyed_name(name), "{name} read as an update's picture");
    }
    let mut h = scene();
    let dir = temp("t4392e");
    let project = dir.join("demo.ktren");
    h.state_mut().project_path = Some(project.clone());
    let frames = dir.join("demo frames");
    std::fs::create_dir_all(&frames).unwrap();
    let file = |name: &str| {
        let p = frames.join(name);
        std::fs::write(&p, b"png").unwrap();
        p
    };
    let path = |p: &std::path::Path| p.to_string_lossy().into_owned();
    let first = file("demo 00_00_03_12.png");
    let mine = file("my own@notes.png");
    let older = file("demo 00_00_03_12@0000000000000001.png");
    let now = file("demo 00_00_03_12@0000000000000002.png");
    let orphan = file("demo 00_00_03_12@0000000000000003.png");
    // another project after Save as, or an earlier session, wrote this one into the same folder: named by nothing here
    let foreign = file("demo 00_00_03_12@00000000000000aa.png");
    // the card's picture went first → older (an undo step) → now; this session's updates wrote older, now and orphan
    assert!(h.state_mut().apply(Command::AddMedia { id: MediaId(9), path: path(&first) }));
    assert!(h.state_mut().apply(Command::SetMediaPath { id: MediaId(9), path: path(&older) }));
    assert!(h.state_mut().apply(Command::SetMediaPath { id: MediaId(9), path: path(&now) }));
    for f in [&older, &now, &orphan] {
        h.state_mut().frame_save.written.insert(f.clone());
    }
    // an automatic update running when Ctrl+S comes: its picture is written, its card does not name it yet
    let running = frames.join("demo 00_00_03_12@0000000000000004.png");
    let (go, wait) = std::sync::mpsc::channel::<()>();
    let target = running.clone();
    h.state_mut().frame_save.update = Some(crate::save_frame::StillUpdate {
        media: MediaId(9),
        auto: true,
        key: 4,
        doc_path: path(&running),
        job: crate::bg::BgJob::spawn("still-update", move |_ctl, _send| -> crate::save_frame::Saved {
            std::fs::write(&target, b"png").unwrap();
            let _ = wait.recv();
            Ok((target, 1, 1, 3, Vec::new()))
        }),
    });
    crate::layout_tests::step_until(&mut h, "the held update never wrote its picture", |_| running.exists());
    h.state_mut().save();
    crate::layout_tests::step_until(&mut h, "the save never landed", |a| a.saving.is_none());
    crate::layout_tests::step_until(&mut h, "this session's unnamed picture was not collected", |_| !orphan.exists());
    for kept in [&first, &mine, &older, &now, &foreign, &running] {
        assert!(kept.exists(), "{} went, though it is named, not this session's, or its update still runs", kept.display());
    }
    // the update lands: the card names its picture, and the next save keeps it
    go.send(()).unwrap();
    crate::layout_tests::step_until(&mut h, "the held update never landed", |a| a.frame_save.update.is_none());
    h.state_mut().save();
    crate::layout_tests::step_until(&mut h, "the second save never landed", |a| a.saving.is_none());
    h.step();
    assert!(running.exists(), "the landed update's picture went at the next save");
    assert!(foreign.exists(), "another project's picture went");
    let _ = std::fs::remove_dir_all(&dir);
}
