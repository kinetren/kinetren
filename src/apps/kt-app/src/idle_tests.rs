//! idle-cpu (kkt-26.11.07 items E1, E2, E4): the program at rest costs nothing. What a harness can
//! see of it; the numbers on the heavy project are the live scenario `idle`.

use crate::app::{KtApp, STATUS_TTL_MS};
use crate::layout_tests::harness_lang_dt;
use crate::reel_preview::{MAX_REELS_READY, ReelKey, ReelPreview, ReelPreviews, reel_row};
use eframe::egui;
use egui_kittest::Harness;
use kt_model::{MediaId, Override, ParamValue, PubId};
use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

fn rest_harness() -> Harness<'static, KtApp> {
    let mut h = harness_lang_dt(crate::i18n::Lang::En, Some(0.02));
    for _ in 0..6 {
        h.step();
    }
    h
}

/// Step until the preview shows the complete picture of the playhead's moment, nothing is asked, and the status bar's
/// V-fps second has passed with no new picture (found-defects 939, `KtApp::preview_stands`): under load a composite
/// came during a test's measured frames and the V-fps reading changed the status bar, which the test took for a
/// hover's change. Waits on the deadline, not a frame count.
fn until_preview_still(h: &mut Harness<'static, KtApp>) {
    crate::layout_tests::step_until(h, "the preview showed its moment's complete picture and its V-fps second passed", KtApp::preview_stands);
}

fn next_repaint(h: &Harness<'_, KtApp>) -> Duration {
    h.output().viewport_output[&egui::ViewportId::ROOT].repaint_delay
}

fn complete() -> ReelPreview {
    ReelPreview { strip: None, peaks: Some(Default::default()) }
}

/// Test t1830 (E1, E4): with more live releases of a composition than the service's cap, nothing is
/// evicted and nothing is asked again. The cap once evicted the oldest release, the frame asked it
/// again, its job evicted the next one: a circle of jobs for as long as the program stood on a
/// pause (the scenario `idle` counts 2 to 4 jobs a second on the old code).
#[test]
fn t1830_more_live_releases_than_the_cap_do_not_go_round() {
    crate::alone::own_process!();
    let mut svc = ReelPreviews::default();
    let keys: Vec<ReelKey> =
        (0..MAX_REELS_READY as u64 + 3).map(|i| ReelKey { seq: MediaId(1000), hash: i }).collect();
    let live: HashMap<ReelKey, i64> = keys.iter().map(|k| (*k, 1000)).collect();
    svc.set_live(live, Arc::new(Vec::new()));
    for k in &keys {
        svc.put(*k, complete());
    }
    for k in &keys {
        assert!(svc.get(k).is_some(), "a release an event shows was evicted: {k:?}");
        assert!(!svc.wants(k), "a finished release asks for a job again: {k:?}");
    }
    // what no event shows is what the cap bounds
    svc.set_live(HashMap::new(), Arc::new(Vec::new()));
    svc.put(ReelKey { seq: MediaId(1), hash: 1 }, complete());
    assert_eq!(svc.ready_keys().len(), MAX_REELS_READY, "the cap still holds for what nothing shows");
}

/// Test t1831 (E4): two releases have two rows in the sidecar. With one row per reel each release
/// overwrote the other, and all but the last rendered again on every opening.
#[test]
fn t1831_each_release_has_its_own_row() {
    crate::alone::own_process!();
    let seq = MediaId(1000);
    let set = |t: &str| vec![Override::value(PubId(1), ParamValue::Text(t.into()))];
    assert_eq!(reel_row(seq, &[]), 1000, "an instance with no overrides keeps the row it always had");
    let (a, b) = (reel_row(seq, &set("A")), reel_row(seq, &set("B")));
    assert_ne!(a, b, "two releases share a row");
    assert!(a < 0 && b < 0, "a release's row collides with a reel's id");
    assert_eq!(a, reel_row(seq, &set("A")), "the row must not depend on anything but the set");
    let dir = std::env::temp_dir().join(format!("kt-t1831-{}", std::process::id()));
    let _ = std::fs::create_dir_all(&dir);
    let db_path = dir.join("kinetren-cache");
    let mut db = kt_media::index::ReelStore::open(&db_path, None).unwrap();
    let frame: &[u8] = b"jpeg";
    db.put_reel_frames(a, 11, 5, 90_000, 90_000, &[Some(frame)]).unwrap();
    db.put_reel_frames(b, 22, 5, 90_000, 90_000, &[Some(frame)]).unwrap();
    assert!(db.reel_preview(a, 11, 5).unwrap().is_some(), "release A lost its row to release B");
    assert!(db.reel_preview(b, 22, 5).unwrap().is_some());
    db.prune_reels(&[a]).unwrap();
    assert!(db.reel_preview(b, 22, 5).unwrap().is_none(), "a row nothing uses stays");
    drop(db);
    let _ = std::fs::remove_dir_all(&dir);
}

/// Test t1832 (E2, E8): a frame that came out incomplete is not composed again on every UI frame.
/// The harness opens no source, so every composite is incomplete and nothing ever arrives: the
/// frames below are the mouse moving over a picture that lacks something. Each used to pay the
/// whole chain. An incomplete frame needs a device to answer the ask (found-defects 1188: with none
/// nothing is asked), so the test skips where none stands.
#[test]
fn t1832_a_moving_pointer_does_not_recompose_an_incomplete_frame() {
    crate::alone::own_process!();
    if crate::layout_tests::no_device() {
        return;
    }
    let (mut h, _) = crate::layout_tests::harness_three_clips_dt(Some(0.02));
    h.state_mut().push_project_to_player();
    h.state_mut().player.seek(kt_time::Tick(10_000));
    for _ in 0..3 {
        h.step();
    }
    assert!(h.state().incomplete_since.is_some(), "the scene must hold an incomplete frame");
    // past the retries on a clock, or a slow machine is a retry and this test measures the machine
    h.state_mut().compose_retry_gap = crate::app::COMPOSE_RETRY_MAX * 2;
    let before = h.state().composites;
    for i in 0..40 {
        h.input_mut().events.push(egui::Event::PointerMoved(egui::pos2(300.0 + i as f32, 300.0)));
        h.step();
    }
    let n = h.state().composites - before;
    assert!(n <= 1, "{n} composites over 40 frames of a moving pointer");
}

/// Test t1833 (E1): at rest the program asks for no frame at all, and a timed state asks for
/// exactly the frame it needs. The tick of 4 Hz drew the whole window for nobody.
#[test]
fn t1833_at_rest_nothing_asks_for_a_frame() {
    crate::alone::own_process!();
    let mut h = rest_harness();
    h.step();
    assert!(next_repaint(&h) > Duration::from_secs(3600), "a program at rest asks for a frame in {:?}", next_repaint(&h));

    // a status line must go away by itself
    h.state_mut().status = Some(("x".to_string(), std::time::Instant::now()));
    h.step();
    let d = next_repaint(&h);
    assert!(d <= Duration::from_millis(STATUS_TTL_MS + 5), "a status line asks for its end in {d:?}");
    h.state_mut().status = None;

    // unsaved work must reach the recovery file with no input
    h.state_mut().dirty_content = true;
    h.state_mut().last_autosave = std::time::Instant::now();
    for _ in 0..4 {
        h.step();
    }
    let d = next_repaint(&h);
    assert!(
        d > Duration::from_secs(1) && d <= Duration::from_secs(h.state().autosave_secs) + Duration::from_millis(5),
        "autosave asks for its frame in {d:?}"
    );
    h.state_mut().dirty_content = false;
}

/// Test t1938 (cached-range-plays): the bright "plays without work" layer of the strips does not
/// cost a hover. Kept ranges over the events: a pointer passing over them lays the events out once
/// and the layer stays drawn — the bars' refresh is keyed by what the stores report, never by the
/// frame.
#[test]
fn t1938_a_hover_over_kept_ranges_does_not_lay_out_the_events() {
    crate::alone::own_process!();
    let (mut h, g) = crate::layout_tests::harness_three_clips_dt(Some(0.02));
    let span = h.state().model.project().clips.iter().map(|c| (c.start + c.duration).0).max().unwrap_or(0);
    let kept: Vec<std::ops::Range<i64>> = std::iter::once(0..span).collect();
    h.state_mut().coverage_cache.final_runs =
        std::sync::Arc::new(crate::app::FinalRuns { video: kept.clone(), audio: kept, disk: Vec::new() });
    let hover = |h: &mut Harness<'_, KtApp>, p: egui::Pos2| {
        h.input_mut().events.push(egui::Event::PointerMoved(p));
        h.step();
    };
    // over the events of the first row, which the kept ranges cover
    let y = g.row_top(0) + 8.0;
    let x = g.rect.left() + 60.0;
    hover(&mut h, egui::pos2(x, y));
    hover(&mut h, egui::pos2(x + 1.0, y));
    let before = h.state().event_passes;
    for i in 2..30 {
        hover(&mut h, egui::pos2(x + i as f32 * 0.5, y));
    }
    assert_eq!(h.state().event_passes, before, "the pointer over kept ranges laid the events out again");
    assert!(h.state().event_paint.is_some());
    assert!(!h.state().coverage_cache.final_runs.video.is_empty(), "scene guard: the kept layer is drawn");
}

/// Test t1834 (E2): a pointer passing over static things lays the events out once, and only a
/// change of what lies under it does so again. Without this the cost of a hover frame scaled
/// with what the view held, so with the scroll (kkt-26.11.07 item E2).
#[test]
fn t1834_a_hover_frame_does_not_lay_out_the_events() {
    crate::alone::own_process!();
    let (mut h, g) = crate::layout_tests::harness_three_clips_dt(Some(0.02));
    let hover = |h: &mut Harness<'_, KtApp>, p: egui::Pos2| {
        h.input_mut().events.push(egui::Event::PointerMoved(p));
        h.step();
    };
    // the empty end of the first row, past the three events
    let y = g.row_top(0) + 8.0;
    let x = g.rect.right() - 40.0;
    hover(&mut h, egui::pos2(x, y));
    hover(&mut h, egui::pos2(x - 1.0, y));
    let before = h.state().event_passes;
    for i in 2..30 {
        hover(&mut h, egui::pos2(x - i as f32, y));
    }
    assert_eq!(h.state().event_passes, before, "the pointer alone laid the events out again");
    assert!(h.state().event_paint.is_some());

    // anything but the pointer drops what was kept: a stale picture is worse than a slow one
    h.state_mut().view_start += 1.0;
    h.input_mut().events.push(egui::Event::Key {
        key: egui::Key::F20,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Default::default(),
    });
    h.step();
    assert!(h.state().event_passes > before, "a frame with other input reused the events");
    assert!(h.state().event_paint.is_none());
}

/// Test t4390 (found-defects 847; the owner's "the program at rest costs nothing"): egui asks one empty frame after
/// every frame with input. A pointer moving slower than the frames makes them alternate — a move, the empty frame —
/// and the empty one laid every event out again: half the frames of a static hover.
/// The empty frames within `still_frame::AFTER_MOVE` of a move replay the events as the move did; an empty frame past
/// it still lays them out (it came for a reason the stamp may not name).
/// - **PATH** rest the mouse over the timeline's empty end → move it a pixel at a time, slowly → nothing is laid out
///   again after the first frame
#[test]
fn t4390_the_empty_frame_after_a_move_replays_the_events() {
    crate::alone::own_process!();
    let (mut h, g) = crate::layout_tests::harness_three_clips_dt(Some(0.02));
    let y = g.row_top(0) + 8.0;
    let x = g.rect.right() - 40.0;
    h.input_mut().events.push(egui::Event::PointerMoved(egui::pos2(x, y)));
    h.step();
    h.step();
    let before = h.state().event_passes;
    for i in 1..20 {
        // one move, then the frame egui asks after it, with no input
        h.input_mut().events.push(egui::Event::PointerMoved(egui::pos2(x - i as f32, y)));
        h.step();
        assert!(h.input().events.is_empty(), "scene guard: the follow-up frame has input");
        h.step();
    }
    assert_eq!(h.state().event_passes, before, "the empty frame after a move laid the events out again");
    // an empty frame past the window of a move is not its follow-up (the harness steps 20 ms)
    for _ in 0..3 {
        h.step();
    }
    assert!(h.state().event_passes > before, "an empty frame long after the move reused the events");
}

/// Test t4391 (found-defects 847, part 2; the owner's "the program at rest costs nothing"): a pointer moving over a
/// static place repaints the whole window on llvmpipe — one full frame per move plus egui's follow-up, ~400 % of a
/// core. The vendored eframe does not paint a frame that only a pointer move (or egui's empty frame after one)
/// started when its output equals the frame painted before. Here: the program's real frames over a static place, fed
/// to the vendored check as eframe feeds it — after the first, none is painted; a click, a touched native texture, a
/// changed size or another picture paints.
/// - **PATH** rest the mouse over the timeline's empty end, then over the status bar → move it slowly → the window is
///   not painted again while nothing under the pointer changes its look
#[test]
fn t4391_a_pointer_move_over_a_static_place_paints_nothing() {
    crate::alone::own_process!();
    if crate::layout_tests::no_device() {
        return;
    }
    use eframe::still_frame::{AFTER_MOVE, Start, check_cost, skipped, unchanged};
    let (mut h, g) = crate::layout_tests::harness_three_clips_dt(Some(0.02));
    until_preview_still(&mut h);
    let vp = egui::ViewportId::ROOT;
    let size = [1440u32, 900];
    // the frames' own clock, 20 ms a step as the harness's: a loaded machine's slow step cannot move a frame out of
    // the window of its move (spec-features' B1), and the window is checked by these instants, not by a sleep
    let clock = std::cell::Cell::new(std::time::Instant::now());
    let tick = |d: std::time::Duration| clock.set(clock.get() + d);
    let paint = |h: &Harness<'static, KtApp>, start: Start| {
        let out = h.output();
        let quiet = out.textures_delta.is_empty();
        tick(std::time::Duration::from_millis(20));
        !unchanged(vp, start, clock.get(), size, out.pixels_per_point, [0.0; 4], h.ctx.tessellation_options(|o| *o), &out.shapes, quiet)
    };
    // the empty middle of the first row: the jump zones at the edges draw their gradient by the pointer (a look that
    // follows it, and paints)
    let y = g.row_top(0) + 8.0;
    let x = g.rect.center().x;
    h.input_mut().events.push(egui::Event::PointerMoved(egui::pos2(x, y)));
    h.step();
    assert!(paint(&h, Start::Moves), "the first frame over the place is not painted");
    h.step();
    paint(&h, Start::Empty);
    let before = skipped();
    for i in 1..20 {
        h.input_mut().events.push(egui::Event::PointerMoved(egui::pos2(x - i as f32, y)));
        h.step();
        assert!(!paint(&h, Start::Moves), "move {i} over a static place painted the window");
        h.step();
        assert!(!paint(&h, Start::Empty), "egui's empty frame after move {i} painted the window");
    }
    assert!(skipped() - before >= 38, "the unpainted frames are not counted");
    // the class walk (found-defects 847): the status bar, the preview, the bin's empty space, an effects window's graph
    let sweep = |h: &mut Harness<'static, KtApp>, name: &str, at: egui::Pos2| {
        h.input_mut().events.push(egui::Event::PointerMoved(at));
        h.step();
        paint(h, Start::Moves);
        h.step();
        paint(h, Start::Empty);
        for i in 1..8 {
            h.input_mut().events.push(egui::Event::PointerMoved(at + egui::vec2(i as f32, 0.0)));
            h.step();
            assert!(!paint(h, Start::Moves), "{name}: move {i} over a static place painted the window");
            h.step();
            assert!(!paint(h, Start::Empty), "{name}: egui's empty frame after move {i} painted the window");
        }
    };
    let (status, preview, bin) = (h.state().statusbar_rect, h.state().preview_rect, h.state().bin_rect);
    sweep(&mut h, "the status bar", status.center() - egui::vec2(status.width() * 0.2, 0.0));
    sweep(&mut h, "the preview", preview.center());
    sweep(&mut h, "the bin", egui::pos2(bin.center().x, bin.bottom() - 30.0));
    let mut fx = crate::node_editor_tests::fx_harness_on(crate::layout_tests::harness_lang_dt(crate::i18n::Lang::Ru, Some(0.02)), crate::node_editor_tests::six());
    crate::node_editor_tests::settle_graph(&mut fx);
    sweep(&mut fx, "the effect graph", crate::node_editor_tests::empty_spot(7));
    // what must paint: another input, a second empty frame, a touched native texture, a new size, another picture
    h.step();
    let compared = check_cost().0;
    assert!(paint(&h, Start::Other), "a frame of other input stood unpainted");
    // every painted frame is compared now, once: its damage is what it draws (partial-repaint D1, which replaces
    // spec-engine's C1 "a frame that cannot be skipped is not compared")
    assert_eq!(check_cost().0, compared + 1, "a painted frame was not compared once (partial-repaint D1)");
    assert!(paint(&h, Start::Empty), "an empty frame after other input stood unpainted (it may be an exposure)");
    // past the window of a move an empty frame paints (the frames' clock, not the wall's)
    h.input_mut().events.push(egui::Event::PointerMoved(egui::pos2(x + 1.0, y)));
    h.step();
    paint(&h, Start::Moves);
    tick(AFTER_MOVE);
    h.step();
    assert!(paint(&h, Start::Empty), "an empty frame long after a move stood unpainted (it may be an exposure)");
    h.input_mut().events.push(egui::Event::PointerMoved(egui::pos2(x, y)));
    h.step();
    eframe::still_frame::touch();
    assert!(paint(&h, Start::Moves), "a frame after a native texture's new picture stood unpainted");
    let out = h.output();
    let shapes = &out.shapes;
    assert!(!unchanged(vp, Start::Moves, clock.get(), [1280, 900], out.pixels_per_point, [0.0; 4], h.ctx.tessellation_options(|o| *o), shapes, true), "a resized window stood unpainted");
    assert!(!unchanged(vp, Start::Moves, clock.get(), [1280, 900], out.pixels_per_point, [0.0; 4], h.ctx.tessellation_options(|o| *o), &shapes[..shapes.len() - 1], true), "another picture stood unpainted");
    assert!(!unchanged(vp, Start::Moves, clock.get(), [1280, 900], out.pixels_per_point, [0.0; 4], h.ctx.tessellation_options(|o| *o), &shapes[..shapes.len() - 1], false), "a texture change stood unpainted");
    // a text whose galley is another value at the same place paints: the comparison is by value, not by pointer only
    let mut other = shapes[..shapes.len() - 1].to_vec();
    let at = other.iter().position(|c| matches!(c.shape, egui::Shape::Text(_))).expect("a text on screen");
    if let egui::Shape::Text(t) = &mut other[at].shape {
        let mut g = (*t.galley).clone();
        g.rect = g.rect.translate(egui::vec2(1.0, 0.0));
        t.galley = std::sync::Arc::new(g);
    }
    assert!(!unchanged(vp, Start::Moves, clock.get(), [1280, 900], out.pixels_per_point, [0.0; 4], h.ctx.tessellation_options(|o| *o), &other, true), "another galley stood unpainted");
    // a paint callback draws what no shape says: it always paints
    let cb = egui::Shape::Callback(egui::epaint::PaintCallback { rect: egui::Rect::ZERO, callback: std::sync::Arc::new(()) });
    let with_cb: Vec<_> = other.iter().cloned().chain([egui::epaint::ClippedShape { clip_rect: egui::Rect::EVERYTHING, shape: cb }]).collect();
    assert!(!unchanged(vp, Start::Moves, clock.get(), [1280, 900], out.pixels_per_point, [0.0; 4], h.ctx.tessellation_options(|o| *o), &with_cb, true), "a frame with a paint callback stood unpainted");
    assert!(!unchanged(vp, Start::Moves, clock.get(), [1280, 900], out.pixels_per_point, [0.0; 4], h.ctx.tessellation_options(|o| *o), &with_cb, true), "a frame with a paint callback was kept and stood unpainted");
    // the tessellator reads its options as it reads the shapes: other options paint (spec-engine's H1)
    let opts = h.ctx.tessellation_options(|o| *o);
    unchanged(vp, Start::Moves, clock.get(), [1280, 900], out.pixels_per_point, [0.0; 4], opts, &other, true);
    assert!(unchanged(vp, Start::Moves, clock.get(), [1280, 900], out.pixels_per_point, [0.0; 4], opts, &other, true), "scene guard: the same frame painted again");
    let mut other_opts = opts;
    other_opts.feathering = !other_opts.feathering;
    assert!(!unchanged(vp, Start::Moves, clock.get(), [1280, 900], out.pixels_per_point, [0.0; 4], other_opts, &other, true), "other tessellation options stood unpainted");
}

/// The process's processor time so far (user + system), from `/proc/self/stat`; `None` elsewhere.
fn cpu_time() -> Option<Duration> {
    let s = std::fs::read_to_string("/proc/self/stat").ok()?;
    let rest = &s[s.rfind(')')? + 2..];
    let f: Vec<&str> = rest.split_whitespace().collect();
    let ticks: u64 = f.get(11)?.parse::<u64>().ok()? + f.get(12)?.parse::<u64>().ok()?;
    Some(Duration::from_millis(ticks * 10))
}

/// Test t2559 (chain-everywhere): the effects gallery of a heavy event (Datamosh then VHS Tape) costs
/// nothing at rest once its cells are composed — the real-frame cells are computed once, a pointer
/// moving over the open gallery renders no cell and leaves no cell asked, and the program asks for
/// no frame on its account.
/// - **PATH** select an event carrying Datamosh and VHS Tape, open its effects window, click
///   "+ effect…": the cells read "Loading", then each shows the event's mosh with the candidate;
///   moving the mouse over the gallery changes nothing and the processor stays idle
#[test]
fn t2559_an_open_gallery_of_a_heavy_event_costs_nothing_at_rest() {
    crate::alone::own_process!();
    use egui_kittest::kittest::Queryable;
    use kt_model::*;
    crate::plugins::install();
    if kt_gpu::offline_engine().is_none() {
        eprintln!("skipped: no offline device");
        return;
    }
    kt_plugin_api::compute::install(kt_gpu::compute::open);
    crate::i18n::set_lang(crate::i18n::Lang::En);
    let mut h = crate::layout_tests::harness();
    let app = h.state_mut();
    let p = mosh_scene(app.model.project().clone());
    app.model = kt_model::TimelineModel::new(p);
    app.push_project_to_player();
    app.open_fx_editor(ClipId(1));
    for ed in app.fx_editors.iter_mut() {
        ed.opened_at -= crate::fx_thumbs::DECODE_GUARD * 2;
    }
    h.step();
    h.step();
    let add = crate::i18n::tr(crate::i18n::k::fxreg::ADD).to_string();
    h.get_by_label(&add).click();
    h.step();

    // the cells come: the real frames, once
    let fill = cpu_time();
    let deadline = kt_time::test_deadline();
    let mut quiet = 0;
    while quiet < 5 {
        h.step();
        quiet = if h.state().fx_thumbs.pending() { 0 } else { quiet + 1 };
        assert!(std::time::Instant::now() < deadline, "the cells never settled");
        std::thread::sleep(Duration::from_millis(20));
    }
    let renders = kt_time::work::count(kt_time::work::Work::FxThumb);
    assert!(renders > 0, "no cell was composed");

    // at rest, the pointer over the gallery
    let rest = cpu_time();
    for i in 0..60 {
        h.input_mut().events.push(egui::Event::PointerMoved(egui::pos2(300.0 + (i % 30) as f32 * 8.0, 300.0)));
        h.step();
    }
    let after = cpu_time();
    assert_eq!(kt_time::work::count(kt_time::work::Work::FxThumb), renders, "a moving pointer rendered cells");
    assert!(!h.state().fx_thumbs.pending(), "cells were asked again at rest");
    if let (Some(a), Some(b), Some(c)) = (fill, rest, after) {
        eprintln!("t2559: {renders} cells composed in {:?} of processor time; 60 frames of a moving pointer {:?}", b - a, c - b);
    }
}

/// Test t2813 (render-settings): the render settings window open over a heavy event (Datamosh and
/// VHS Tape) costs nothing at rest: still or with the pointer moving over the window, the program
/// asks for no frame on its account, composes nothing new and starts no export.
/// - **PATH** a project with an event carrying Datamosh and VHS Tape and two chapter markers → File → Render… → the
///   settings window stands open with its Chapters line and a red finding; the mouse rests, then moves over the window: nothing redraws by
///   itself and the processor stays idle
#[test]
fn t2813_an_open_render_settings_window_costs_nothing_at_rest() {
    crate::alone::own_process!();
    use kt_model::*;
    crate::plugins::install();
    crate::i18n::set_lang(crate::i18n::Lang::En);
    let mut h = rest_harness();
    let app = h.state_mut();
    let mut p = app.model.project().clone();
    p.media.push(MediaRef::new(MediaId(1), "synth:ramp"));
    let fx = vec![FxInstance::plugin("datamosh").expect("datamosh"), FxInstance::plugin("vhs_tape").expect("vhs_tape")];
    p.clips.push(ClipEvent {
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
        id: ClipId(1),
        link_group: None,
        kind: ClipKind::Video,
        lane: 0,
        start: kt_time::Tick(0),
        duration: kt_time::Tick(90_000),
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
    });
    // chapter markers with a broken rule (chapters-from-markers D11): the window's Chapters line and its finding
    // are drawn, and at rest they cost nothing either
    for (t, name) in [(0, "Intro"), (30_000, "Cut")] {
        p.markers.push(Marker { name: name.into(), kind: MarkerKind::Chapter, ..Marker::at(kt_time::Tick(t)) });
    }
    p.validate().unwrap();
    app.model = kt_model::TimelineModel::new(p);
    app.push_project_to_player();
    // the heavy event warms its history first: the project itself settles, then the window opens
    let deadline = kt_time::test_deadline();
    let mut quiet = 0;
    while quiet < 10 {
        h.step();
        quiet = if next_repaint(&h) > Duration::from_secs(3600) { quiet + 1 } else { 0 };
        assert!(std::time::Instant::now() < deadline, "the project never came to rest");
        std::thread::sleep(Duration::from_millis(20));
    }
    crate::layout_tests::render_settings_scene(&mut h);
    for _ in 0..20 {
        h.step();
    }
    assert!(crate::widgets::field_probe::rect_of("render.chapters.count").is_some(), "the window has no Chapters line");
    let composites = h.state().composites;
    let cpu0 = cpu_time();
    for _ in 0..120 {
        h.step();
    }
    assert!(next_repaint(&h) > Duration::from_secs(3600), "the open window asks for a frame in {:?}", next_repaint(&h));
    let win = crate::widgets::field_probe::rect_of("win.render");
    let c = win.map_or(egui::pos2(500.0, 400.0), |r| r.center());
    for i in 0..120 {
        h.input_mut().events.push(egui::Event::PointerMoved(c + egui::vec2((i % 40) as f32 * 3.0 - 60.0, (i % 7) as f32 * 4.0)));
        h.step();
    }
    // a hovered button fades its highlight for a few frames, then the window is still again
    for _ in 0..15 {
        h.step();
    }
    assert!(next_repaint(&h) > Duration::from_secs(3600), "after the pointer the window asks for a frame in {:?}", next_repaint(&h));
    assert!(h.state().composites - composites <= 1, "the open window recomposed the preview");
    assert!(h.state().render_job.is_none(), "an export started by itself");
    if let (Some(a), Some(b)) = (cpu0, cpu_time()) {
        eprintln!("t2813: 240 frames with the render settings open cost {:?} of processor", b.saturating_sub(a));
    }
}

/// Test t3003 (fx-graph v1b): the effects window's node editor over a heavy event (Datamosh, VHS
/// Tape, Camera ISP) costs nothing at rest: still, or with the pointer moving over the graph, it
/// asks for no frame of its own.
/// - **PATH** a project with an event carrying Datamosh, VHS Tape and Camera ISP → double click it →
///   the effects window's node editor stands open; the mouse rests, then moves over the nodes:
///   nothing redraws by itself
#[test]
fn t3003_an_open_node_editor_costs_nothing_at_rest() {
    crate::alone::own_process!();
    use kt_model::*;
    crate::plugins::install();
    let mut h = rest_harness();
    let app = h.state_mut();
    let mut p = app.model.project().clone();
    p.media.push(MediaRef::new(MediaId(1), "synth:ramp"));
    let fx = ["datamosh", "vhs_tape", "camera_isp"].iter().map(|id| FxInstance::plugin(id).expect(id)).collect::<Vec<_>>();
    p.clips.push(ClipEvent {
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
        id: ClipId(1),
        link_group: None,
        kind: ClipKind::Video,
        lane: 0,
        start: kt_time::Tick(0),
        duration: kt_time::Tick(90_000),
        source_in: kt_time::Tick(0),
        media: MediaId(1),
        gain_db: 0.0,
        reversed: false,
        fx_bypass: vec![false; 3],
        fx_auto: vec![],
        fx,
        opacity: 1.0,
        fx_off: false,
        fx_in: Vec::new(),
    });
    p.validate().unwrap();
    app.model = kt_model::TimelineModel::new(p);
    app.open_fx_editor(ClipId(1));
    // past the window's misclick guard, which asks for the frame that ends it
    for ed in app.fx_editors.iter_mut() {
        ed.opened_at -= crate::fx_thumbs::DECODE_GUARD * 2;
    }
    for _ in 0..6 {
        h.step();
    }
    let graph = crate::widgets::field_probe::rect_of("fx.graph").expect("the node editor is open");
    assert!(next_repaint(&h) > Duration::from_secs(3600), "the open node editor asks for a frame in {:?}", next_repaint(&h));
    for i in 0..30 {
        h.input_mut().events.push(egui::Event::PointerMoved(graph.left_center() + egui::vec2(8.0 + i as f32 * 12.0, 0.0)));
        h.step();
    }
    // the pointer rests where it stopped: the frames of the last move settle
    for _ in 0..6 {
        h.step();
    }
    assert!(next_repaint(&h) > Duration::from_secs(3600), "after a hover the node editor asks for a frame in {:?}", next_repaint(&h));
}

/// Test t3006 (fx-graph v1c): the event's effects window and the morpher's window open TOGETHER over
/// heavy chains (Datamosh, VHS Tape and Camera ISP in the one, VHS Tape and Datamosh with their sound
/// halves in the other) cost nothing at rest: still, or with the pointer moving over both graphs, no
/// frame is asked, nothing is composed again and neither graph is laid out again.
/// - **PATH** open the effects window of an event carrying Datamosh, VHS Tape and Camera ISP and the
///   window of the morpher layer over it → both graphs stand open; the mouse rests, then moves over
///   the nodes of one and of the other: nothing redraws by itself
#[test]
fn t3006_the_event_s_and_the_morpher_s_windows_together_cost_nothing_at_rest() {
    use kt_model::*;
    crate::plugins::install();
    let mut h = rest_harness();
    let app = h.state_mut();
    let mut p = app.model.project().clone();
    p.media.push(MediaRef::new(MediaId(1), "synth:ramp"));
    let fx = |ids: &[&str]| ids.iter().map(|id| FxInstance::plugin(id).expect(id)).collect::<Vec<_>>();
    let mut c = kt_model::demo::demo_project(kt_model::demo::DemoSources::Synth).clips.into_iter().find(|c| c.kind == ClipKind::Video).expect("a video event");
    (c.id, c.lane, c.start, c.duration, c.source_in, c.media, c.link_group) = (ClipId(1), 0, kt_time::Tick(0), kt_time::Tick(90_000), kt_time::Tick(0), MediaId(1), None);
    c.fx = fx(&["datamosh", "vhs_tape", "camera_isp"]);
    (c.fx_bypass, c.fx_auto, c.geometry_pos) = (vec![false; 3], vec![], 0);
    p.clips.push(c);
    p.ensure_tracks(LaneKind::Morph, 1);
    p.morphers.push(MorpherEvent {
        id: MorphId(1),
        lane: 0,
        start: kt_time::Tick(0),
        duration: kt_time::Tick(90_000),
        targets: MorphTargets::Clips { ids: vec![ClipId(1)] },
        patch: MorphPatch { video_fx: fx(&["vhs_tape", "datamosh"]), audio_fx: fx(&["vhs_tape_sound", "datamosh_sound"]), ..Default::default() },
        timed: true,
        strength: 1.0,
        fade_in: kt_time::Tick::ZERO,
        fade_out: kt_time::Tick::ZERO,
        enabled: true,
    });
    p.validate().unwrap();
    app.model = TimelineModel::new(p);
    app.open_fx_editor(ClipId(1));
    h.step();
    h.state_mut().open_morph_editor(MorphId(1));
    // past the windows' misclick guards, which ask for the frame that ends them
    let guard = crate::fx_thumbs::DECODE_GUARD * 2;
    let app = h.state_mut();
    app.fx_editors.iter_mut().for_each(|e| e.opened_at -= guard);
    app.morph_editors.iter_mut().for_each(|e| e.opened_at -= guard);
    for _ in 0..8 {
        h.step();
    }
    let rects: Vec<egui::Rect> = [egui::Id::new(("fx", ClipId(1))), egui::Id::new(("morph", 1u64))]
        .iter()
        .filter_map(|id| h.ctx.memory(|m| m.area_rect(*id)))
        .collect();
    assert_eq!(rects.len(), 2, "scene: both windows have a place");
    let (fx_open, morph_open) = (h.state().fx_editors.iter().any(|e| e.open), h.state().morph_editors.iter().any(|e| e.open));
    assert!(fx_open && morph_open, "scene: both windows are open");
    assert!(next_repaint(&h) > Duration::from_secs(3600), "two open node editors ask for a frame in {:?}", next_repaint(&h));
    let laid = crate::graph_layout::LAID.with(|c| c.get());
    let composites = h.state().composites;
    for r in &rects {
        for i in 0..30 {
            h.input_mut().events.push(egui::Event::PointerMoved(r.left_top() + egui::vec2(20.0 + i as f32 * 12.0, 70.0)));
            h.step();
        }
    }
    for _ in 0..6 {
        h.step();
    }
    assert!(next_repaint(&h) > Duration::from_secs(3600), "after a hover over both graphs a frame is asked in {:?}", next_repaint(&h));
    assert_eq!(crate::graph_layout::LAID.with(|c| c.get()), laid, "a hover laid a graph out again");
    assert!(h.state().composites - composites <= 1, "a hover recomposed the preview");
}

/// Test t3221 (fx-graph-dag D8): a graph that branches (Datamosh on the trunk, VHS Tape and Slowed in
/// arms, Camera ISP after the merges) costs nothing at rest: still, or with the pointer moving over
/// it, it asks for no frame of its own, lays nothing out and recomposes nothing.
/// - **PATH** open a heavy event whose graph branches: double click it → its effects window shows
///   the arms under the trunk → the mouse rests, then moves over the nodes → nothing redraws by itself
#[test]
fn t3221_an_open_branched_graph_costs_nothing_at_rest() {
    use kt_model::*;
    crate::plugins::install();
    let mut h = rest_harness();
    let app = h.state_mut();
    let mut p = app.model.project().clone();
    p.media.push(MediaRef::new(MediaId(1), "synth:ramp"));
    let fx = |id: &str| FxInstance::plugin(id).expect(id);
    let merge = || FxInstance::Merge { mode: MergeMode::Blend(BlendMode::Screen), mix: 0.5 };
    let fx = vec![fx("datamosh"), fx("vhs_tape"), merge(), FxInstance::slowed_reverb(0.5, 0.35, 100.0), merge(), fx("camera_isp")];
    let from = |main: FxIn| SlotInputs { main, ..Default::default() };
    let onto = |main: FxIn| SlotInputs { main, second: Some(FxIn::Prev), matte: None, ..Default::default() };
    let fx_in = vec![from(FxIn::Prev), from(FxIn::Source), onto(FxIn::Slot(0)), from(FxIn::Source), onto(FxIn::Slot(2)), from(FxIn::Prev)];
    p.clips.push(ClipEvent {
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
        id: ClipId(1),
        link_group: None,
        kind: ClipKind::Video,
        lane: 0,
        start: kt_time::Tick(0),
        duration: kt_time::Tick(90_000),
        source_in: kt_time::Tick(0),
        media: MediaId(1),
        gain_db: 0.0,
        reversed: false,
        fx_bypass: vec![false; 6],
        fx_auto: vec![],
        fx,
        opacity: 1.0,
        fx_off: false,
        fx_in,
    });
    p.validate().unwrap();
    app.model = kt_model::TimelineModel::new(p);
    app.open_fx_editor(ClipId(1));
    // past the window's misclick guard, which asks for the frame that ends it
    for ed in app.fx_editors.iter_mut() {
        ed.opened_at -= crate::fx_thumbs::DECODE_GUARD * 2;
    }
    for _ in 0..6 {
        h.step();
    }
    let graph = crate::widgets::field_probe::rect_of("fx.graph").expect("the node editor is open");
    assert!(crate::widgets::field_probe::rect_of("fx.read.4").is_some(), "the second read is not drawn");
    let laid = crate::graph_layout::LAID.with(|c| c.get());
    let composites = h.state().composites;
    assert!(next_repaint(&h) > Duration::from_secs(3600), "the open node editor asks for a frame in {:?}", next_repaint(&h));
    for i in 0..30 {
        h.input_mut().events.push(egui::Event::PointerMoved(graph.left_center() + egui::vec2(8.0 + i as f32 * 12.0, 0.0)));
        h.step();
    }
    // the pointer rests where it stopped: the frames of the last move settle
    for _ in 0..6 {
        h.step();
    }
    assert!(next_repaint(&h) > Duration::from_secs(3600), "after a hover the node editor asks for a frame in {:?}", next_repaint(&h));
    assert_eq!(crate::graph_layout::LAID.with(|c| c.get()), laid, "a hover laid the graph out again");
    assert!(h.state().composites - composites <= 1, "a hover recomposed the preview");
}

/// t3569 (chroma-key-upgrade D10): the Viewer on a key's Status over a heavy chain (VHS Tape, Camera ISP,
/// a choked and softened key), the effects window open with the key's form, costs nothing at rest: still, or
/// with the pointer moving over the badge and the form, it asks for no frame and recomposes nothing.
/// - **PATH** a heavy event with a Greenscreen → its effects window → Ctrl+Shift+click the key's node →
///   "Status" → the mouse rests, then moves over the chips and the form → nothing redraws by itself
#[test]
fn t3569_a_matte_looked_at_costs_nothing_at_rest() {
    use crate::node_editor::{ViewMode, Viewer};
    use kt_model::*;
    if crate::layout_tests::no_device() {
        return;
    }
    let mut h = rest_harness();
    let app = h.state_mut();
    let mut p = app.model.project().clone();
    p.media.push(MediaRef::new(MediaId(1), "synth:ramp"));
    let mut key = FxInstance::builtin("greenscreen");
    key.set_param("choke", 3.0);
    key.set_param("soften", 6.0);
    let mut c = crate::layout_tests::sample_clip(ClipId(1));
    c.media = MediaId(1);
    c.fx = vec![FxInstance::builtin("vhs_tape"), FxInstance::builtin("camera_isp"), key];
    c.fx_bypass = vec![false; 3];
    p.clips.push(c);
    p.validate().unwrap();
    app.model = TimelineModel::new(p);
    app.model_rev += 1;
    app.push_project_to_player();
    app.sync_media_sources();
    app.open_fx_editor(ClipId(1));
    for ed in app.fx_editors.iter_mut() {
        ed.opened_at -= crate::fx_thumbs::DECODE_GUARD * 2;
        ed.selected.insert(ClipId(1), crate::widgets::ChainSel::Fx(2));
    }
    app.set_viewer(Some(Viewer {
        clip: ClipId(1),
        keep: vec![0, 1, 2],
        lead_on: true,
        name: "Greenscreen".into(),
        view: ViewMode::Status,
        views: ViewMode::of(ClipKind::Video, Some(&FxInstance::builtin("greenscreen"))),
    }));
    // the status is drawn whole before the rest is judged: until then "Loading…" has its own clock
    let (wait, was) = (kt_time::test_deadline(), h.state().complete_composites);
    for _ in 0..8 {
        h.step();
    }
    while h.state().complete_composites == was || next_repaint(&h) < Duration::from_secs(3600) {
        assert!(
            std::time::Instant::now() < wait,
            "the status never came to rest: {} complete, a frame asked in {:?}",
            h.state().complete_composites,
            next_repaint(&h)
        );
        std::thread::sleep(Duration::from_millis(5));
        h.step();
    }
    assert!(h.state().viewer.is_some(), "the Viewer is on");
    let form = crate::widgets::field_probe::rect_of("fx.key.analyze").expect("the key's form is open");
    let chip = crate::widgets::field_probe::rect_of("preview.viewer.view.status").expect("the badge has its chips");
    let composites = h.state().composites;
    assert!(next_repaint(&h) > Duration::from_secs(3600), "the Viewer's status asks for a frame in {:?}", next_repaint(&h));
    for at in [chip.center(), form.center()] {
        for i in 0..20 {
            h.input_mut().events.push(egui::Event::PointerMoved(at + egui::vec2(i as f32 * 2.0, 0.0)));
            h.step();
        }
        for _ in 0..6 {
            h.step();
        }
        assert!(next_repaint(&h) > Duration::from_secs(3600), "after a hover a frame is asked in {:?}", next_repaint(&h));
    }
    assert!(h.state().composites - composites <= 1, "a hover recomposed the preview");
}

/// t3236 (track-device-sound): a video track's window with VHS Tape and Camera ISP and its sound
/// track — one graph of both chains and the Device sound row — costs nothing at rest: still, or with
/// the pointer moving over the graph. Its name field holds the focus, and a focused field's caret
/// does not blink (found-defects 821: egui's blink asked a frame every half second for ever; the
/// harness's text edit paints no caret, so the style itself is held here and live `idle` measures).
/// - **PATH** a video track carrying VHS Tape and Camera ISP, linked to Audio 1 → Track properties →
///   the track window's graph shows both lanes; the mouse rests, then moves over the nodes: nothing
///   redraws by itself
#[test]
fn t3236_an_open_track_pair_costs_nothing_at_rest() {
    crate::alone::own_process!();
    use kt_model::*;
    crate::plugins::install();
    let mut h = rest_harness();
    // the program's window has the keyboard focus, as on a person's desktop: egui blinks a focused
    // text field's caret only then (the harness's window has none by default, and the live `idle`
    // found what this hid: the track window's name field took the focus and blinked for ever)
    h.input_mut().focused = true;
    let app = h.state_mut();
    let v1 = app.model.project().track_at(LaneKind::Video, 0).unwrap().id;
    let fx = ["vhs_tape", "camera_isp"].iter().map(|id| FxInstance::plugin(id).expect(id)).collect::<Vec<_>>();
    // the model built, not edited: an edit arms the autosave's clock, which is not the window's cost
    let mut m = kt_model::TimelineModel::new(app.model.project().clone());
    m.apply(Command::SetTrackFx { id: v1, fx, bypass: vec![] }).unwrap();
    assert!(m.project().track(v1).unwrap().sound.is_some(), "the pair is not linked");
    app.model = kt_model::TimelineModel::new(m.project().clone());
    app.open_track_window(v1);
    for _ in 0..6 {
        h.step();
    }
    let graph = crate::widgets::field_probe::rect_of("fx.graph").expect("the node editor is open");
    assert!(h.ctx.memory(|m| m.focused()).is_some(), "the window's name field holds the focus");
    assert!(!h.ctx.global_style().visuals.text_cursor.blink, "a focused field's caret blinks: a repaint every half second at rest");
    assert!(crate::widgets::field_probe::rect_of("track.sound").is_some(), "the pair's row is not drawn");
    assert!(next_repaint(&h) > Duration::from_secs(3600), "the open track pair asks for a frame in {:?}", next_repaint(&h));
    for i in 0..30 {
        h.input_mut().events.push(egui::Event::PointerMoved(graph.left_center() + egui::vec2(8.0 + i as f32 * 12.0, 0.0)));
        h.step();
    }
    for _ in 0..6 {
        h.step();
    }
    assert!(next_repaint(&h) > Duration::from_secs(3600), "after a hover the track pair asks for a frame in {:?}", next_repaint(&h));
}

/// The scene of t2559 and t4124 over `p`: a second of `synth:ramp` under a Datamosh and a VHS Tape.
fn mosh_scene(mut p: kt_model::Project) -> kt_model::Project {
    use kt_model::*;
    p.media.push(MediaRef::new(MediaId(1), "synth:ramp"));
    let mut mosh = FxInstance::plugin("datamosh").expect("datamosh");
    for (name, v) in [("lines", 0.0), ("before", 0.0), ("mosh", 1.0), ("gop", 12.0)] {
        assert!(mosh.set_param(name, v), "{name}");
    }
    let clip = |id: u64, start: i64, fx: Vec<FxInstance>| ClipEvent {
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
        link_group: None,
        kind: ClipKind::Video,
        lane: 0,
        start: kt_time::Tick(start),
        duration: kt_time::Tick(90_000),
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
    };
    p.clips.push(clip(1, 0, vec![mosh, FxInstance::plugin("vhs_tape").expect("vhs_tape")]));
    p.validate().unwrap();
    p
}

/// Test t3822 (stream-picture-stays D2, D3): a paused Datamosh moment on one device costs nothing at
/// rest. The compute host holds the mosh's pictures and the preview composes on its device; once the
/// history is walked and the frame shown, a pointer moving over the preview walks no position, composes
/// nothing, submits nothing to the device, runs no prefetch pass, and no frame is asked.
/// - **PATH** the heavy showcase with a Datamosh loop → Space plays a lap → Space stops → the mouse
///   rests, then moves over the preview → nothing redraws or walks by itself
#[test]
fn t3822_a_paused_mosh_on_one_device_costs_nothing() {
    crate::alone::own_process!();
    use kt_model::*;
    use kt_time::work::{count, Work};
    crate::plugins::install();
    kt_plugin_api::compute::install(kt_gpu::compute::open);
    kt_gpu::compute::hold_pictures_for_tests();
    let Some(engine) = kt_gpu::front_on_compute() else {
        eprintln!("skipped: no compute device");
        return;
    };
    let mut h = rest_harness();
    let app = h.state_mut();
    // the first sync only records the paths; the second (below) raises the new source on the player
    app.model_rev += 1;
    app.sync_media_sources();
    let mut p = app.model.project().clone();
    p.media.push(MediaRef::new(MediaId(1), "synth:ramp"));
    let mut mosh = FxInstance::plugin("datamosh").expect("datamosh");
    for (name, v) in [("lines", 0.0), ("before", 12.0), ("mosh", 1.0), ("gop", 12.0)] {
        assert!(mosh.set_param(name, v), "{name}");
    }
    let clip = |id: u64, start: i64, fx: Vec<FxInstance>| ClipEvent {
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
        link_group: None,
        kind: ClipKind::Video,
        lane: 0,
        start: kt_time::Tick(start),
        duration: kt_time::Tick(90_000),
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
    };
    p.clips.push(clip(1, 0, vec![]));
    p.clips.push(clip(2, 90_000, vec![mosh]));
    p.validate().unwrap();
    app.model = kt_model::TimelineModel::new(p);
    app.model_rev += 1;
    app.sync_media_sources();
    app.push_project_to_player();
    app.player.set_video_gpu(Some(engine as std::sync::Arc<dyn kt_engine::VideoGpuExec>));
    app.player.seek(kt_time::Tick(120_000));
    app.preview_key = None;

    // the history walks and the frame comes: the walk first — a run of still counters before it is
    // a source still loading under load, not rest (found-defects 950's class)
    let snapshot = || {
        (
            kt_plugin_api::stream::positions_walked(),
            count(Work::Composite),
            count(Work::DeviceSubmit),
            count(Work::PrefetchPass),
        )
    };
    let deadline = kt_time::test_deadline();
    while kt_plugin_api::stream::positions_walked() == 0 || h.state().preview_catching_up > 0 {
        // the harness hears no wake (`wake::news` is 0 under test): the frame the walk completes is
        // asked again here, as the program's wake asks it
        h.state_mut().preview_key = None;
        h.step();
        std::thread::sleep(Duration::from_millis(20));
        assert!(std::time::Instant::now() < deadline, "the history was never walked to a complete frame");
    }
    // then nothing moves for a while
    let (mut last, mut still) = (snapshot(), 0);
    while still < 25 {
        h.step();
        std::thread::sleep(Duration::from_millis(20));
        let now = snapshot();
        still = if now == last { still + 1 } else { 0 };
        last = now;
        assert!(std::time::Instant::now() < deadline, "the paused mosh never came to rest");
    }
    // at rest, the pointer over the preview
    for i in 0..60 {
        h.input_mut().events.push(egui::Event::PointerMoved(egui::pos2(600.0 + (i % 30) as f32 * 4.0, 200.0)));
        h.step();
    }
    assert_eq!(snapshot(), last, "a moving pointer walked, composed, submitted or passed (walked, composites, submits, passes)");
    // the pointer stops: a hover's own frames end, and nothing asks another
    for _ in 0..6 {
        h.step();
    }
    assert!(next_repaint(&h) > Duration::from_secs(3600), "a program at rest asks for a frame in {:?}", next_repaint(&h));
    assert_eq!(snapshot(), last, "the rest after the pointer ran work");
}

/// Test t3843 (project-cache-folder D3): after a prerender wrote into a full folder — its oldest segments
/// replaced, the notice told — the program at rest, and with the pointer moving over the preview, walks no
/// cache folder, drops nothing, reads and writes nothing, composes and submits nothing, and asks no frame.
/// - **PATH** the heavy showcase opens → Space plays a lap → Space stops → the mouse rests, then moves over
///   the preview → nothing redraws or works by itself once the writes are done
#[test]
fn t3843_the_program_at_rest_after_cyclic_writing_costs_nothing() {
    crate::alone::own_process!();
    use kt_media::cache_folder::{Folder, Tenant};
    use kt_time::work::{count, Work};
    crate::plugins::install();
    let mut h = rest_harness();
    if matches!(h.state().player.video_backend(), kt_engine::VideoBackendStatus::Missing) {
        eprintln!("skipped: no wgpu adapter");
        return;
    }
    let dir = std::env::temp_dir().join(format!("kt-t3843-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let root = kt_media::cache_folder::beside(&dir.join("film.kt"));
    let folder = Folder::open(&root).unwrap();
    folder.set_protect_for_tests(Some(Duration::ZERO));
    let app = h.state_mut();
    app.player.set_preview_quality(kt_media::Quality::new(160, 90));
    folder.set_cap(8 * 160 * 90 * 4);
    let p = kt_model::demo::demo_project(kt_model::demo::DemoSources::Generators);
    app.model = kt_model::TimelineModel::new(p);
    app.model_rev += 1;
    app.sync_media_sources();
    app.push_project_to_player();
    app.player.seek(kt_time::Tick(4 * 90_000));
    app.player.render_cache().set_heavy_for_tests(Some(1));
    app.player.set_render_cache(Some(kt_engine::render_cache::Config {
        codec: std::sync::Arc::new(kt_engine::render_cache::RawSegments),
        root: root.clone(),
        made: kt_engine::render_cache::Made::of(60),
        cap: None,
    }));
    // a stretch longer than the folder holds is measured slow: the prerender writes it in a cycle
    let step = app.player.video_grid().frame_step();
    let start = app.player.video_grid().align_floor(kt_time::Tick(4 * 90_000)).0;
    let deadline = kt_time::test_deadline();
    while folder.counts(Tenant::Frames).2 == 0 {
        for k in 0..30 {
            h.state().player.note_preview_cost(kt_time::Tick(start + k * step), 1_000_000_000, (160, 90));
        }
        h.state().player.render_cache().kick();
        h.step();
        std::thread::sleep(Duration::from_millis(20));
        assert!(std::time::Instant::now() < deadline, "the folder never wrote in its cycle: {:?}", folder.known_sizes());
    }
    // every moment is heavy to this test's threshold, and the prerender would walk on to the project's end
    h.state().player.render_cache().set_heavy_for_tests(Some(u64::MAX));
    h.state().player.render_cache().kick();
    let snapshot = || {
        (
            (folder.walks_for_tests(), folder.counts(Tenant::Frames), folder.known_sizes()),
            count(Work::Composite),
            count(Work::DeviceSubmit),
            count(Work::PrefetchPass),
        )
    };
    let (mut last, mut still) = (snapshot(), 0);
    // the notice of the full folder stands in the status line some seconds: its going is the last frame
    while still < 25 || h.state().status.is_some() || !h.state().player.render_cache().settled() || h.state().incomplete_since.is_some() || h.state().meter.is_active() {
        if h.state().incomplete_since.is_some() {
            // the harness hears no wake: the frame whose sources came is asked again here
            h.state_mut().preview_key = None;
        }
        h.step();
        std::thread::sleep(Duration::from_millis(20));
        let now = snapshot();
        still = if now == last { still + 1 } else { 0 };
        last = now;
        assert!(std::time::Instant::now() < deadline, "the prerender never came to rest");
    }
    for i in 0..60 {
        h.input_mut().events.push(egui::Event::PointerMoved(egui::pos2(600.0 + (i % 30) as f32 * 4.0, 200.0)));
        h.step();
    }
    assert_eq!(snapshot(), last, "a moving pointer walked, dropped, composed or submitted");
    for _ in 0..6 {
        h.step();
    }
    assert!(
        next_repaint(&h) > Duration::from_secs(3600),
        "a program at rest asks for a frame in {:?}: {:?}",
        next_repaint(&h),
        h.ctx.repaint_causes()
    );
    assert_eq!(snapshot(), last, "the rest after the pointer ran work");
    let _ = std::fs::remove_dir_all(&dir);
}

/// Test t3281 (found-defects 932, stage 25's `edit_drag` check): a refusal's red line ends by itself and
/// then asks for nothing. `error_status` and `blocked_track` were never cleared: past their six seconds
/// `rest_wake` gave their expiry, 5 ms, on every frame, and the program drew ~140 frames a second for good
/// after any refused action (a locked track, an impossible paste).
#[test]
fn t3281_an_expired_refusal_asks_for_no_frame() {
    crate::alone::own_process!();
    let mut h = rest_harness();
    let gone = std::time::Instant::now() - Duration::from_millis(STATUS_TTL_MS + 100);
    h.state_mut().error_status = Some(("refused".to_string(), gone));
    h.state_mut().blocked_track = Some((kt_model::TrackId(1), gone));
    for _ in 0..3 {
        h.step();
    }
    assert!(h.state().error_status.is_none() && h.state().blocked_track.is_none(), "an expired refusal stays");
    assert!(next_repaint(&h) > Duration::from_secs(3600), "past its end a refusal asks for a frame in {:?}", next_repaint(&h));
    // a live one asks for its end, once
    h.state_mut().error_status = Some(("refused".to_string(), std::time::Instant::now()));
    h.step();
    let d = next_repaint(&h);
    assert!(d > Duration::from_secs(1) && d <= Duration::from_millis(STATUS_TTL_MS + 5), "a refusal asks for its end in {d:?}");
}

/// Test t3599 (preview-canvas-and-gizmos D5): zooming and panning a paused preview composes nothing, decodes
/// nothing and asks no compose; after the last gesture no frame is asked. The display draws the presented
/// picture scaled (A26: "Outlines"), the preview's key is the moment and the raster, not the rectangle.
#[test]
fn t3599_a_look_at_the_preview_composes_nothing() {
    crate::alone::own_process!();
    if crate::layout_tests::no_device() {
        return;
    }
    use crate::viewer::{STEPS, Zoom};
    let (mut h, _) = crate::layout_tests::harness_geom_ctl();
    let deadline = kt_time::test_deadline();
    while !h.state().preview_current {
        assert!(std::time::Instant::now() < deadline, "the paused frame never came out complete");
        std::thread::sleep(Duration::from_millis(5));
        h.step();
    }
    let seen = |h: &Harness<'_, KtApp>| {
        (h.state().composites, h.state().preview_asked.map(|a| a.0), h.state().player.cache.video_inserted())
    };
    // the pause settles first: the prefetch around the playhead fills and the frame comes out, with no gesture
    let mut still = 0;
    let mut last = seen(&h);
    while still < 30 {
        assert!(std::time::Instant::now() < deadline, "the pause never settled: {last:?}");
        std::thread::sleep(Duration::from_millis(10));
        h.step();
        let now = seen(&h);
        still = if now == last { still + 1 } else { 0 };
        last = now;
    }
    let before = seen(&h);
    let rect = h.state().preview_rect;
    let at = rect.center() + egui::vec2(rect.width() * 0.2, rect.height() * 0.1);
    // the zoom is continuous (canvas-view-and-pick D3): the wheel walks it until the range's end holds it
    for _ in 0..12 * STEPS.len() {
        crate::layout_tests::ctrl_wheel(&mut h, at, 1.0);
    }
    // the continuous range's ends (canvas-view D3: 10–800 %)
    assert_eq!(h.state().viewer2d.zoom(), Zoom::Pct(crate::viewer::RANGE.1 as u16), "Ctrl+wheel up walks to the range's top");
    for _ in 0..12 * STEPS.len() {
        crate::layout_tests::ctrl_wheel(&mut h, at, -1.0);
    }
    assert_eq!(h.state().viewer2d.zoom(), Zoom::Pct(crate::viewer::RANGE.0 as u16), "and down to its bottom");
    // the wheel and a middle drag pan
    let pan0 = h.state().viewer2d.pan();
    h.hover_at(at);
    h.event(egui::Event::MouseWheel {
        unit: egui::MouseWheelUnit::Point,
        delta: egui::vec2(0.0, -40.0),
        modifiers: egui::Modifiers::NONE,
        phase: egui::TouchPhase::Move,
    });
    h.step();
    h.step();
    h.event(egui::Event::PointerButton { pos: at, button: egui::PointerButton::Middle, pressed: true, modifiers: egui::Modifiers::NONE });
    h.step();
    for k in 1..=4 {
        h.hover_at(at + egui::vec2(15.0 * k as f32, 0.0));
        h.step();
    }
    h.event(egui::Event::PointerButton {
        pos: at + egui::vec2(60.0, 0.0),
        button: egui::PointerButton::Middle,
        pressed: false,
        modifiers: egui::Modifiers::NONE,
    });
    h.step();
    let pan1 = h.state().viewer2d.pan();
    assert!(pan1.x > pan0.x + 20.0 && pan1.y != pan0.y, "the wheel and the middle drag pan: {pan0:?} → {pan1:?}");
    assert!(!h.state().player.transport.is_playing(), "a middle drag is not a click");
    assert_eq!(seen(&h), before, "(composites, compose asked, decoded) moved for a look");
    // hands off: nothing asks a frame (the scene's own status line and the autosave of the generator it made are
    // not the look's)
    h.state_mut().status = None;
    h.state_mut().dirty_content = false;
    h.event(egui::Event::PointerGone);
    for _ in 0..4 {
        h.step();
    }
    assert!(next_repaint(&h) > Duration::from_secs(3600), "after the look a frame is asked in {:?}", next_repaint(&h));
    // the pointer resting over the zoomed preview, its corner button shown: nothing is asked either
    h.hover_at(at);
    for _ in 0..4 {
        h.step();
    }
    assert!(next_repaint(&h) > Duration::from_secs(3600), "the pointer resting over the zoomed preview asks a frame in {:?}", next_repaint(&h));
    assert_eq!(seen(&h), before, "nothing was composed after the look");
}

/// A `synth:ramp` whose pictures wait until the test lets them through, one by one (t4124); its sound is free.
struct HeldPictures {
    inner: kt_media::synthetic::SyntheticSource,
    gate: std::sync::Arc<(std::sync::Mutex<u64>, std::sync::Condvar)>,
}

impl kt_media::MediaSource for HeldPictures {
    fn info(&self) -> &kt_media::MediaInfo {
        self.inner.info()
    }
    // a name of its own: the ramp it wraps names its frames by its values, and what the ramp before it decoded and composed
    // would stand for these held pictures
    fn identity(&self) -> Option<kt_media::SourceIdent> {
        None
    }
    fn read_audio_burst(&mut self, idx: i64) -> Result<kt_media::AudioBurst, kt_media::MediaError> {
        self.inner.read_audio_burst(idx)
    }
    fn read_video_frame(
        &mut self,
        pts: kt_time::Tick,
        quality: Option<kt_media::Quality>,
    ) -> Result<kt_media::VideoFrame, kt_media::MediaError> {
        let (n, cv) = &*self.gate;
        let mut left = n.lock().unwrap();
        while *left == 0 {
            left = cv.wait(left).unwrap();
        }
        *left -= 1;
        drop(left);
        self.inner.read_video_frame(pts, quality)
    }
    fn keyframe_before(&self, pts: kt_time::Tick) -> Option<kt_time::Tick> {
        self.inner.keyframe_before(pts)
    }
}

/// Test t4124 (rest-is-said D6; t3822's scene as a person has it): a paused Datamosh whose source holds every picture.
/// The prefetch parks waiting for the next frame, then the preview arms its own wait for it; one frame comes, and BOTH
/// are called: the preview asks a frame, the prefetch passes. A single waiter of the cache let the preview's arming
/// replace the prefetch's, and that one never passed again (found-defects 960).
/// - **PATH** a project with a Datamosh over a file that is slow to open → the playhead stands on the mosh, paused →
///   the preview says Loading and nothing runs → the file gives a frame → the preview and the look-ahead both move
#[test]
fn t4124_a_frame_wakes_the_preview_and_the_prefetch() {
    crate::alone::own_process!();
    use kt_time::work::{count, Work};
    crate::plugins::install();
    kt_plugin_api::compute::install(kt_gpu::compute::open);
    kt_gpu::compute::hold_pictures_for_tests();
    let Some(engine) = kt_gpu::front_on_compute() else {
        eprintln!("skipped: no compute device");
        return;
    };
    let mut h = rest_harness();
    let app = h.state_mut();
    app.model_rev += 1;
    app.sync_media_sources();
    let p = mosh_scene(app.model.project().clone());
    app.model = kt_model::TimelineModel::new(p);
    app.model_rev += 1;
    app.sync_media_sources();
    app.push_project_to_player();
    // the ramp is raised on the media lane: the held source takes its place once it stands, or the raise lands after the
    // swap and the ramp decodes
    let deadline = kt_time::test_deadline();
    while !h.state().media_asks.is_empty() {
        assert!(std::time::Instant::now() < deadline, "the sources were never raised");
        h.step();
        std::thread::sleep(Duration::from_millis(10));
    }
    let app = h.state_mut();
    // what the ramp decoded or walked is dropped, or it stands for the held pictures (the cache's entries and the
    // process's stream memo)
    let gate = std::sync::Arc::new((std::sync::Mutex::new(0u64), std::sync::Condvar::new()));
    let held = HeldPictures {
        inner: kt_media::synthetic::SyntheticSource::new(
            kt_time::Tick(90_000 * 3600),
            kt_media::synthetic::AudioPattern::Ramp,
        ),
        gate: gate.clone(),
    };
    app.player.replace_media(kt_model::MediaId(1), Box::new(held));
    app.player.cache.invalidate_source(kt_engine::source_id(kt_model::MediaId(1)));
    kt_engine::video::stream_memo().clear();
    app.player.set_video_gpu(Some(engine as std::sync::Arc<dyn kt_engine::VideoGpuExec>));
    app.player.seek(kt_time::Tick(60_000));
    app.preview_key = None;
    // let every picture through at the end, a red included: the player's drop joins its workers
    struct Open(std::sync::Arc<(std::sync::Mutex<u64>, std::sync::Condvar)>);
    impl Drop for Open {
        fn drop(&mut self) {
            *self.0.0.lock().unwrap_or_else(|p| p.into_inner()) = u64::MAX / 2;
            self.0.1.notify_all();
        }
    }
    let _open = Open(gate.clone());

    // the preview composes the moment short and the prefetch, its requests out, parks with no clock
    // asked once: an ask each step replaced the one being composed before it was answered
    let deadline = kt_time::test_deadline();
    while h.state().incomplete_since.is_none() {
        h.step();
        std::thread::sleep(Duration::from_millis(20));
        assert!(std::time::Instant::now() < deadline, "the held moment never came out incomplete");
    }
    let rest = match kt_time::rest::reached_for(deadline, &[&h.state().player.prefetch_hand()]) {
        Ok(r) => r,
        Err(busy) => panic!("the prefetch never parked: {}", kt_time::rest::said(&busy)),
    };
    let passes = count(Work::PrefetchPass);
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!(rest.still(), Ok(()), "the paused prefetch woke with nothing arrived");
    assert_eq!(count(Work::PrefetchPass), passes, "a pass ran with nothing arrived");
    // the preview arms its wait AFTER the prefetch's: the arming the single waiter lost
    h.state_mut().preview_key = None;
    h.step();
    assert!(h.state().incomplete_since.is_some(), "scene guard: the moment is still short");
    let wakes = crate::wake::count();
    // one frame
    {
        let (n, cv) = &*gate;
        *n.lock().unwrap() = 1;
        cv.notify_all();
    }
    while count(Work::PrefetchPass) == passes || crate::wake::count() == wakes {
        assert!(
            std::time::Instant::now() < deadline,
            "one frame came: prefetch passes {} → {}, preview wakes {wakes} → {}",
            passes,
            count(Work::PrefetchPass),
            crate::wake::count()
        );
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// t4447 (canvas-view D6, the owner's "the program at rest costs nothing"): the four canvases open together on a heavy
/// chain — the effect graph and an automation lane in the effects window, the preview and the timeline — each zoomed
/// once and eased to its end, ask for no frame at rest, nor after the pointer moved over each of them.
/// - **PATH** open the effects window of an event carrying a blur with a curve, Datamosh, VHS Tape and Camera ISP → turn
///   Ctrl+wheel once over the graph, the lane, the preview and the timeline → leave all four open and move the mouse
///   over each → nothing redraws
#[test]
fn t4447_four_canvases_open_cost_nothing_at_rest() {
    crate::alone::own_process!();
    if crate::layout_tests::no_device() {
        return;
    }
    use kt_model::*;
    crate::plugins::install();
    let mut h = rest_harness();
    let app = h.state_mut();
    app.auto_axis_linked = false;
    let mut p = app.model.project().clone();
    p.media.push(MediaRef::new(MediaId(1), "synth:ramp"));
    let mut fx = vec![FxInstance::blur(8)];
    fx.extend(["datamosh", "vhs_tape", "camera_isp"].iter().map(|id| FxInstance::plugin(id).expect(id)));
    p.clips.push(ClipEvent {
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
        id: ClipId(1),
        link_group: None,
        kind: ClipKind::Video,
        lane: 0,
        start: kt_time::Tick(0),
        duration: kt_time::Tick(180_000),
        source_in: kt_time::Tick(0),
        media: MediaId(1),
        gain_db: 0.0,
        reversed: false,
        fx_bypass: vec![false; 4],
        fx_auto: vec![vec![ParamCurve {
            param: "radius".into(),
            keys: AutoKey::linear(vec![AutoKey::at(kt_time::Tick(30_000), 1.0), AutoKey::at(kt_time::Tick(120_000), 48.0)]),
            source: Default::default(),
        }]],
        fx,
        opacity: 1.0,
        fx_off: false,
        fx_in: Vec::new(),
    });
    p.validate().unwrap();
    app.model = kt_model::TimelineModel::new(p);
    app.open_fx_editor(ClipId(1));
    for ed in app.fx_editors.iter_mut() {
        ed.opened_at -= crate::fx_thumbs::DECODE_GUARD * 2;
        // the blur's node selected: its form and its lane stand under the graph
        ed.selected.insert(ClipId(1), crate::widgets::ChainSel::Fx(0));
    }
    for _ in 0..6 {
        h.step();
    }
    let probe = |n: &str| crate::widgets::field_probe::rect_of(n).unwrap_or_else(|| panic!("{n} is not open"));
    let spots = |h: &Harness<'static, KtApp>| {
        let tl = h.state().tl_geom.clone().expect("the timeline").rect;
        [probe("fx.graph").center(), probe("auto.graph").center(), h.state().preview_img_rect.center(), tl.center()]
    };
    // each canvas zoomed once, its ease drawn to the end
    for at in spots(&h) {
        h.input_mut().events.push(egui::Event::PointerMoved(at));
        h.step();
        h.input_mut().events.push(egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Line,
            delta: egui::vec2(0.0, 1.0),
            modifiers: egui::Modifiers::CTRL,
            phase: egui::TouchPhase::Move,
        });
        let deadline = kt_time::test_deadline();
        loop {
            h.step();
            if next_repaint(&h) >= Duration::from_millis(100) {
                break;
            }
            assert!(std::time::Instant::now() < deadline, "the ease over {at:?} never ended");
        }
    }
    for _ in 0..6 {
        h.step();
    }
    assert!(next_repaint(&h) > Duration::from_secs(3600), "four canvases at rest ask for a frame in {:?}", next_repaint(&h));
    for at in spots(&h) {
        for i in 0..10 {
            h.input_mut().events.push(egui::Event::PointerMoved(at + egui::vec2(i as f32 * 6.0, 0.0)));
            h.step();
        }
    }
    for _ in 0..6 {
        h.step();
    }
    assert!(next_repaint(&h) > Duration::from_secs(3600), "after a hover over each canvas a frame is asked in {:?}", next_repaint(&h));
}

/// Test t3903 (detached-windows D2): a detached effects window over a still chain is asked to repaint only when
/// what it shows moves — never by the main window's frames: not with the pointer moving over the main window, not
/// while the project plays; an edit, the start and the stop of play and a seek on a pause ask it once each.
/// - **PATH** double-click an event → the effects window → its detach button → it stands outside → the mouse moves
///   over the timeline → Space: the project plays → the detached window stays still → Space → an effect's value is
///   changed → the detached window shows it
#[test]
fn t3903_a_detached_window_is_not_painted_with_the_main_window() {
    crate::alone::own_process!();
    use kt_model::*;
    crate::plugins::install();
    crate::i18n::set_lang(crate::i18n::Lang::En);
    let mut h = rest_harness();
    let app = h.state_mut();
    let mut p = app.model.project().clone();
    p.media.push(MediaRef::new(MediaId(1), "synth:ramp"));
    let mut c = crate::node_editor_tests::clip(1, ClipKind::Video, vec![FxInstance::blur(3)]);
    c.link_group = None;
    c.fx_bypass = vec![false];
    p.clips.push(c);
    p.validate().unwrap();
    app.model = TimelineModel::new(p);
    app.push_project_to_player();
    app.open_fx_editor(ClipId(1));
    crate::window_shell::set_placement(&h.ctx, "fx", |p| p.on = true);
    crate::window_shell::testing_host(true);
    for _ in 0..4 {
        h.step();
    }
    let asks = crate::window_shell::out_asks;
    let first = asks();
    assert!(first >= 1, "the window that went out was never asked to paint");
    // the pointer over the main window: nothing the detached window shows moves
    for i in 0..30 {
        h.event(egui::Event::PointerMoved(egui::pos2(200.0 + i as f32 * 9.0, 500.0)));
        h.step();
    }
    assert_eq!(asks(), first, "a pointer over the main window repainted the detached window");
    // playing: the main window paints its frames, the window over a still chain none
    let opens = h.state().audio.as_ref().map_or(0, |a| a.ctl().opens.load(std::sync::atomic::Ordering::Relaxed));
    let notices = h.state().notices.len();
    h.state_mut().player.play();
    h.step();
    // the sound device of THIS machine answers the start now: it opens, or says once that it cannot (a runner, a
    // container without a card: found-defects 1189), and its notice is news to the window once, like the start. The
    // measurement begins when the device has answered (red on a machine without a sound card before: 3 against 2)
    crate::layout_tests::step_until(&mut h, "the sound device's answer to Play", |a| {
        a.notices.len() > notices
            || a.audio.as_ref().is_some_and(|o| o.ctl().opens.load(std::sync::atomic::Ordering::Relaxed) > opens)
    });
    for _ in 0..2 {
        h.step();
    }
    let refused = u64::from(h.state().notices.len() > notices);
    let playing = asks();
    assert_eq!(playing, first + 1 + refused, "the start of play is news to the window once (a sound device that cannot open: once more)");
    for _ in 0..60 {
        h.step();
        std::thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(asks(), playing, "the detached window was repainted with the playing main window");
    h.state_mut().player.pause();
    h.step();
    assert_eq!(asks(), playing + 1, "the stop of play is news once");
    // an edit is news
    let edited = h.state_mut().apply(Command::SetFxOff { id: ClipId(1), off: true });
    assert!(edited, "scene: the edit did not land");
    h.step();
    assert_eq!(asks(), playing + 2, "an edit did not reach the detached window");
    // a seek on a pause moves what an automation graph shows
    h.state_mut().player.seek(kt_time::Tick(90_000));
    h.step();
    h.step();
    assert!(asks() >= playing + 3, "a seek on a pause did not reach the detached window");
    crate::window_shell::testing_host(false);
}

/// Test t3903b (detached-windows D2, spec-features' review): a detached window whose last pass drew the playhead (an
/// automation graph) follows it while the project plays, as it does inside; one that drew none stays still (t3903).
/// - **PATH** the effects window stands outside with a curve shown → Space → its playhead line moves with the play
#[test]
fn t3903b_a_detached_window_showing_the_playhead_follows_it() {
    crate::alone::own_process!();
    use kt_model::*;
    crate::plugins::install();
    crate::i18n::set_lang(crate::i18n::Lang::En);
    let mut h = rest_harness();
    let app = h.state_mut();
    let mut p = app.model.project().clone();
    p.media.push(MediaRef::new(MediaId(1), "synth:ramp"));
    let mut c = crate::node_editor_tests::clip(1, ClipKind::Video, vec![FxInstance::blur(3)]);
    c.link_group = None;
    c.fx_bypass = vec![false];
    c.fx_auto = vec![vec![ParamCurve::constant("radius", kt_time::Tick(0), kt_time::Tick(180_000), 3.0, SegShape::Linear)]];
    p.clips.push(c);
    p.validate().unwrap();
    app.model = TimelineModel::new(p);
    app.push_project_to_player();
    app.open_fx_editor(ClipId(1));
    crate::window_shell::set_placement(&h.ctx, "fx", |p| p.on = true);
    crate::window_shell::testing_host(true);
    for _ in 0..4 {
        h.step();
    }
    let fx = egui::Id::new(("fx", ClipId(1)));
    // the window's own pass, on the program's one context: its automation graph draws the playhead
    for _ in 0..2 {
        let raw = crate::reach_tests::child_input(fx, egui::vec2(900.0, 900.0));
        let ctx = h.ctx.clone();
        ctx.run_ui(raw, |ui| h.state_mut().draw_detached(ui, fx, "fx")).textures_delta.clear();
    }
    let shows = h.ctx.data(|d| d.get_temp::<bool>(fx.with("kt_out_time"))).unwrap_or(false);
    assert!(shows, "the detached effects window drew its curve's graph and did not say it shows the playhead");
    h.state_mut().player.play();
    h.step();
    let asks = crate::window_shell::out_asks;
    let playing = asks();
    for i in 1..=5 {
        h.state_mut().player.seek(kt_time::Tick(i * 30_000));
        h.step();
        h.step();
    }
    assert!(asks() >= playing + 3, "a window showing the playhead did not follow it while playing ({} asks)", asks() - playing);
    h.state_mut().player.pause();
    crate::window_shell::testing_host(false);
}

/// Test t4600 (found-defects 847, hover-rest-2; the owner's "the program at rest costs nothing"): what stands under a
/// window does not react to a pointer moving over that window. The timeline's scrollbar asked for the pointer by
/// position, not by layer: under the render dialog it faded in and out with every pass of the pointer, a full paint a
/// frame (live `idle`: 104 of 226 frames over the render dialog, 310 % of a core). Here the drawing outside the dialog
/// (the timeline under it, the panels) stays the same while the pointer crosses the dialog over the timeline.
/// - **PATH** File → Render… → the settings window stands over the timeline → move the mouse slowly over the window
///   where the timeline lies under it → the timeline's scrollbar does not show
#[test]
fn t4600_a_window_over_the_timeline_hides_it_from_the_pointer() {
    crate::alone::own_process!();
    if crate::layout_tests::no_device() {
        return;
    }
    let (mut h, _) = crate::layout_tests::harness_three_clips_dt(Some(0.02));
    // more video tracks than the timeline shows: its vertical scrollbar stands
    {
        let app = h.state_mut();
        let mut p = app.model.project().clone();
        for lane in 1..16u32 {
            let mut c = p.clips[0].clone();
            c.id = kt_model::ClipId(100 + u64::from(lane));
            c.lane = lane;
            p.clips.push(c);
        }
        p.ensure_tracks(kt_model::LaneKind::Video, 16);
        p.validate().unwrap();
        app.model = kt_model::TimelineModel::new(p);
    }
    for _ in 0..3 {
        h.step();
    }
    assert!(crate::widgets::field_probe::rect_of("tl.vscroll.handle").is_some(), "scene guard: the timeline has no scrollbar");
    let g = h.state().tl_geom.clone().expect("the timeline");
    crate::layout_tests::render_settings_scene(&mut h);
    for _ in 0..4 {
        h.step();
    }
    let win = crate::widgets::field_probe::rect_of("win.render").expect("the render dialog");
    let over = win.intersect(g.rect);
    assert!(over.width() > 40.0 && over.height() > 20.0, "scene guard: the dialog does not stand over the timeline ({win:?}, {:?})", g.rect);
    // the drawing that is not the dialog's: shapes clipped outside it (the window's own frame and shadow are clipped to the
    // screen and do not change while the pointer is inside it, away from its edges)
    let outside = |h: &Harness<'static, KtApp>| -> Vec<egui::epaint::ClippedShape> {
        h.output().shapes.iter().filter(|c| !win.expand(1.0).contains_rect(c.clip_rect)).cloned().collect()
    };
    // to and fro across the timeline's top edge, inside the dialog: the pointer enters and leaves the place the
    // timeline has under the dialog, as the live sweep did
    let (above, below) = (egui::pos2(over.center().x, over.top() - 30.0), egui::pos2(over.center().x, over.top() + 30.0));
    assert!(win.contains(above) && win.contains(below), "scene guard: the dialog does not reach above the timeline");
    until_preview_still(&mut h);
    h.input_mut().events.push(egui::Event::PointerMoved(above));
    for _ in 0..10 {
        h.step();
    }
    // each frame against the one before, as the vendored eframe compares; the first move is the hover's start (the
    // timeline's events go from shapes to their kept meshes, found-defects 847) and paints once
    let mut prev = outside(&h);
    let mut changed = 0;
    for i in 0..60 {
        let k = (i % 20) as f32 / 19.0;
        let k = if (i / 20) % 2 == 0 { k } else { 1.0 - k };
        h.input_mut().events.push(egui::Event::PointerMoved(above + (below - above) * k));
        h.step();
        let now = outside(&h);
        changed += usize::from(i > 0 && now != prev);
        prev = now;
    }
    assert_eq!(changed, 0, "the drawing under the dialog changed in {changed} frames while the pointer moved over the dialog");
}

/// Test t4601 (found-defects 847, hover-rest-2): a look the pointer changes paints once, not twice. The timeline keeps
/// its events as meshes across the frames of a hover; the frame that made them drew the events as shapes and the next
/// replayed the meshes — the same picture in two lists, so the vendored eframe painted the move AND its follow-up at
/// every start of a hover and at every event edge the pointer crossed. The capture frame now shows the meshes too.
/// - **PATH** rest the mouse in the gap between two events → move it slowly onto the second event and along it → the
///   event's trim edge and outline light as the mouse crosses them, each change painted once
#[test]
fn t4601_entering_an_event_paints_once() {
    crate::alone::own_process!();
    if crate::layout_tests::no_device() {
        return;
    }
    use eframe::still_frame::{Start, unchanged};
    let (mut h, _) = crate::layout_tests::harness_three_clips_dt(Some(0.02));
    // 100 ticks a point: the events stand at 0–500, 1000–1500 and 2000–2500 px, the gap and the second event's start
    // in the timeline's middle, away from the jump zones at its edges (they draw a gradient by the pointer)
    h.state_mut().ticks_per_px = 100.0;
    h.step();
    h.step();
    until_preview_still(&mut h);
    let g = h.state().tl_geom.clone().expect("the timeline");
    let vp = egui::ViewportId::from_hash_of("t4601");
    let clock = std::cell::Cell::new(std::time::Instant::now());
    let paint = |h: &Harness<'static, KtApp>, start: Start| {
        let out = h.output();
        clock.set(clock.get() + std::time::Duration::from_millis(20));
        !unchanged(vp, start, clock.get(), [1440, 900], out.pixels_per_point, [0.0; 4], h.ctx.tessellation_options(|o| *o), &out.shapes, out.textures_delta.is_empty())
    };
    // the row's top part: its middle holds the level line, which follows the pointer with its value
    let y = g.row_top(0) + 8.0;
    let x = |px: f32| g.rect.left() + px;
    assert!(g.rect.width() > 1100.0, "scene guard: the timeline is narrower than the scene");
    h.input_mut().events.push(egui::Event::PointerMoved(egui::pos2(x(950.0), y)));
    h.step();
    paint(&h, Start::Moves);
    h.step();
    paint(&h, Start::Empty);
    let mut painted = Vec::new();
    for px in (952..=1060).step_by(2) {
        h.input_mut().events.push(egui::Event::PointerMoved(egui::pos2(x(px as f32), y)));
        h.step();
        if paint(&h, Start::Moves) {
            painted.push(px);
        }
        h.step();
        if paint(&h, Start::Empty) {
            painted.push(px);
        }
    }
    assert!(!painted.is_empty(), "scene guard: entering the event changed nothing (no outline?)");
    // the edge zone, the body, the edge zone left: a few changes, each the move's own frame and not its follow-up
    let mut twice = painted.clone();
    twice.dedup();
    assert_eq!(twice, painted, "a move and its follow-up both painted at {painted:?}: one picture in two lists");
}

/// Test t4602 (found-defects 847, hover-rest-2; the orchestrator's decision on Diagnostics): a live instrument moves only
/// with what it shows. Open Diagnostics asked a frame every 500 ms for ever (live `idle`: 52 % of a core at rest, a
/// whole window painted each time, and each frame counted itself into the graphs). Now the window asks no frame of its
/// own; the load watch asks one when work the graphs count moved (not the frame's own counting: a UI frame and its
/// timeline layout), and a sample that repeats the last adds no column.
/// - **PATH** the toolbar's gauge → Diagnostics opens with its three graphs → leave the mouse still → the graphs stand
///   still and the processor stays idle; play a moment → they move; pause → they record the drop and stand still again
#[test]
fn t4602_an_open_diagnostics_window_stands_still_at_rest() {
    crate::alone::own_process!();
    use kt_time::work::Work;
    let mut h = rest_harness();
    h.state_mut().perf.diag_open = true;
    let deadline = kt_time::test_deadline();
    let mut quiet = 0;
    while quiet < 10 {
        h.step();
        quiet = if next_repaint(&h) > Duration::from_secs(3600) { quiet + 1 } else { 0 };
        assert!(std::time::Instant::now() < deadline, "an open Diagnostics never came to rest: it asks frames of its own");
        std::thread::sleep(Duration::from_millis(20));
    }
    // a sample that repeats the last adds no column
    let g = &mut h.state_mut().perf.decode;
    g.push(&[0.0; 5]);
    let n = g.series[0].data.len();
    assert!(g.is_last(&[0.0; 5]), "the sample just pushed is not the last");
    assert!(!g.is_last(&[1.0, 0.0, 0.0, 0.0, 0.0]), "another sample reads as the last");
    assert_eq!(g.series[0].data.len(), n);
    // the watch's test of movement: a frame's own counting is not the graphs' news, any other work is
    let at = |w: Work| Work::ALL.iter().position(|x| *x == w).unwrap();
    let was = [0u64; Work::ALL.len()];
    let mut now = was;
    now[at(Work::UiFrame)] = 3;
    now[at(Work::EventPass)] = 3;
    assert!(!crate::load_watch::graphs_moved(&now, &was), "a UI frame's own counting moved the graphs");
    now[at(Work::Decoded)] = 1;
    assert!(crate::load_watch::graphs_moved(&now, &was), "decoding did not move the graphs");
    // the watch's request path, period by period (spec-features' B1): a moved counter asks, the period after asks once
    // more, a still one asks nothing, and a shown value that no counter counts asks when it changes
    use crate::load_watch::diag_step;
    let (mut last, mut tail) = (None, false);
    assert!(!diag_step(false, 7, &mut last, &mut tail), "the first look at a still program asked a frame");
    assert!(!diag_step(false, 7, &mut last, &mut tail), "a still program asked a frame");
    assert!(diag_step(true, 7, &mut last, &mut tail), "moved work asked no frame");
    assert!(diag_step(false, 7, &mut last, &mut tail), "the period after the work asked no frame (the drop to zero)");
    assert!(!diag_step(false, 7, &mut last, &mut tail), "the tail asked twice");
    assert!(diag_step(false, 8, &mut last, &mut tail), "a shown value changing with no counted work asked no frame");
    assert!(diag_step(false, 8, &mut last, &mut tail), "the period after the value's change asked no frame");
    assert!(!diag_step(false, 8, &mut last, &mut tail), "a still value asked a frame");
    // a sample resuming after a still stretch marks one break column, never two in a row (spec-features' A2)
    let g = &mut h.state_mut().perf.decode;
    g.push(&[1.0; 5]);
    g.push_gap();
    g.push_gap();
    g.push(&[2.0; 5]);
    let tail: Vec<f32> = g.series[0].data.iter().rev().take(3).copied().collect();
    assert!(tail[0] == 2.0 && tail[1].is_nan() && tail[2] == 1.0, "the break column is not one gap between the runs: {tail:?}");
    // past the quiet that parks the watch, it keeps reading while Diagnostics is open (spec-features' B1b): a value that
    // moves after five still seconds is seen
    use crate::load_watch::may_park;
    assert!(may_park(5, false) && !may_park(4, false), "scene guard: the watch parks after five quiet periods");
    assert!(!may_park(5, true) && !may_park(500, true), "the watch parks with Diagnostics open");
    let (mut last, mut tail) = (None, false);
    for _ in 0..10 {
        assert!(!diag_step(false, 9, &mut last, &mut tail), "a still program asked a frame");
    }
    assert!(diag_step(false, 10, &mut last, &mut tail), "a value moved after ten still periods asked no frame");
    // the shown values without a counter are in the signature: the caches' ledger (as the process's memory) moves it
    let before = crate::load_watch::diag_signature(None);
    let account = kt_time::mem::open(kt_time::mem::Tenant::Transient, 0);
    account.set(account.held() + (8 << 20));
    assert_ne!(crate::load_watch::diag_signature(None), before, "the caches' memory moved and the signature did not");
}

/// One frame of t4482's scene at `ppp`: `b` changes a tint in place, a sharp polyline and a label; a circle whose
/// feather crosses into the tint's damage, a translucent rectangle over the damage's edge and a still label stay.
fn t4482_frame(ctx: &egui::Context, size: [u32; 2], ppp: f32, b: bool) -> egui::FullOutput {
    let mut raw = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(size[0] as f32, size[1] as f32) / ppp)),
        ..Default::default()
    };
    raw.viewports.entry(egui::ViewportId::ROOT).or_default().native_pixels_per_point = Some(ppp);
    ctx.run_ui(raw, |ui| {
        let p = ui.ctx().layer_painter(egui::LayerId::background());
        let tint = if b { egui::Color32::from_rgb(90, 140, 220) } else { egui::Color32::from_rgb(60, 60, 70) };
        p.rect_filled(egui::Rect::from_min_max(egui::pos2(40.3, 40.6), egui::pos2(140.2, 80.4)), 4.0, tint);
        p.circle_filled(egui::pos2(151.0, 60.0), 11.5, egui::Color32::from_rgb(200, 120, 40));
        let bend = if b { 30.0 } else { 70.0 };
        p.add(egui::Shape::line(
            vec![egui::pos2(60.0, 200.0), egui::pos2(120.0, 200.0 - bend), egui::pos2(124.0, 210.0), egui::pos2(200.0, 150.0)],
            egui::Stroke::new(6.0, egui::Color32::from_rgb(230, 230, 90)),
        ));
        p.rect_filled(egui::Rect::from_min_max(egui::pos2(100.0, 70.0), egui::pos2(220.0, 125.0)), 0.0, egui::Color32::from_rgba_unmultiplied(40, 200, 120, 128));
        p.text(egui::pos2(240.0, 60.0), egui::Align2::LEFT_TOP, if b { "Hover!" } else { "Hover" }, egui::FontId::proportional(14.0), egui::Color32::WHITE);
        p.text(egui::pos2(240.0, 120.0), egui::Align2::LEFT_TOP, "still", egui::FontId::proportional(14.0), egui::Color32::LIGHT_GRAY);
        // glyphs that reach past their galley (spec-engine's N3): Arabic and CJK labels changed in place
        p.text(egui::pos2(240.0, 160.0), egui::Align2::LEFT_TOP, if b { "مرحبا بالعالم" } else { "مرحبا" }, egui::FontId::proportional(15.0), egui::Color32::WHITE);
        p.text(egui::pos2(240.0, 200.0), egui::Align2::LEFT_TOP, if b { "坦克 相位" } else { "坦克" }, egui::FontId::proportional(15.0), egui::Color32::WHITE);
    })
}

fn t4482_read(gpu: &kt_gpu::GpuContext, tex: &eframe::wgpu::Texture, size: [u32; 2]) -> Vec<u8> {
    use eframe::wgpu;
    let row = (size[0] * 4).div_ceil(256) * 256;
    let buf = gpu.device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("t4482"),
        size: (row * size[1]) as u64,
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut enc = gpu.device.create_command_encoder(&Default::default());
    enc.copy_texture_to_buffer(
        tex.as_image_copy(),
        wgpu::TexelCopyBufferInfo { buffer: &buf, layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(row), rows_per_image: None } },
        wgpu::Extent3d { width: size[0], height: size[1], depth_or_array_layers: 1 },
    );
    gpu.queue.submit([enc.finish()]);
    let slice = buf.slice(..);
    slice.map_async(wgpu::MapMode::Read, |_| {});
    gpu.device.poll(wgpu::PollType::wait_indefinitely()).expect("poll");
    let data = slice.get_mapped_range().expect("mapped");
    let mut out = Vec::with_capacity((size[0] * size[1] * 4) as usize);
    for y in 0..size[1] as usize {
        out.extend_from_slice(&data[y * row as usize..y * row as usize + size[0] as usize * 4]);
    }
    out
}

/// t4482 (partial-repaint D2, D6; the gate before anything else is built): with the app's renderer options (dithering
/// on, hardware sampling), a gamma surface format, `Nearest` and an opaque clear, frame A painted in full into the kept
/// target, then frame B painted only on its damage (the shapes whose grown rectangle meets it, tessellated with their
/// own clips) and presented through the kept target's quad, equals B painted in full, byte for byte, at 1.0, 1.25 and
/// 1.5 points per pixel. B changes a tint in place beside a circle whose feather crosses into the damage, a sharp
/// polyline, a label and Arabic and CJK labels with the program's fonts (glyphs past their galley); a translucent rectangle stands over the damage's edge; the tint's and the polyline's damages
/// touch and are merged.
#[test]
fn t4482_a_partial_frame_presents_the_bytes_of_a_full_one() {
    use eframe::egui_wgpu;
    use eframe::partial;
    let Ok(gpu) = kt_gpu::GpuContext::new_headless() else {
        assert!(std::env::var_os("KT_REQUIRE_GPU").is_none(), "t4482: no device");
        eprintln!("t4482: no device, skipped");
        return;
    };
    let format = eframe::wgpu::TextureFormat::Rgba8Unorm;
    println!("t4482: surface format {format:?}");
    let size = [400u32, 260];
    let clear = egui::Color32::from_rgb(27, 27, 27).to_normalized_gamma_f32();
    for ppp in [1.0f32, 1.25, 1.5] {
        let ctx = egui::Context::default();
        crate::icons::install_fonts(&ctx);
        let mut r = egui_wgpu::Renderer::new(&gpu.device, format, egui_wgpu::RendererOptions::default());
        let apply = |d: &mut egui::TexturesDelta, r: &mut egui_wgpu::Renderer| {
            for (id, deltas) in &d.set {
                for delta in deltas {
                    r.update_texture(&gpu.device, &gpu.queue, *id, delta);
                }
            }
            d.clear();
        };
        let mut a = t4482_frame(&ctx, size, ppp, false);
        apply(&mut a.textures_delta, &mut r);
        let mut b = t4482_frame(&ctx, size, ppp, true);
        apply(&mut b.textures_delta, &mut r);
        assert_eq!(a.shapes.len(), b.shapes.len(), "the scene's shapes are one list");
        let feather = ctx.tessellation_options(|o| o.feathering_size_in_pixels);
        // the damage: what differs, old and new, grown
        let mut damage = Vec::new();
        for (x, y) in a.shapes.iter().zip(&b.shapes) {
            if x != y {
                damage.extend(partial::grown(x, feather, ppp));
                damage.extend(partial::grown(y, feather, ppp));
            }
        }
        let met = damage.iter().enumerate().any(|(i, x)| damage[i + 1..].iter().any(|y| x.intersects(*y)));
        assert!(met, "scene guard: no two damages met at {ppp}");
        partial::disjoint(&mut damage);
        assert!(damage.len() >= 2, "scene guard: the damage is one rectangle at {ppp}");
        for (i, x) in damage.iter().enumerate() {
            for y in &damage[i + 1..] {
                assert!(!x.intersect(*y).is_positive(), "the damage is not disjoint at {ppp}: {x:?} {y:?}");
            }
        }
        let full_b = partial::Kept::new(&gpu.device, &mut r, size, format);
        let pb = ctx.tessellate(b.shapes.clone(), ppp);
        partial::draw(&gpu.device, &gpu.queue, &mut r, &full_b, &pb, None, clear, ppp);
        let kept = partial::Kept::new(&gpu.device, &mut r, size, format);
        let pa = ctx.tessellate(a.shapes.clone(), ppp);
        partial::draw(&gpu.device, &gpu.queue, &mut r, &kept, &pa, None, clear, ppp);
        let sub = partial::subset(&b.shapes, &damage, feather, ppp);
        assert!(sub.len() < b.shapes.len(), "scene guard: the subset is every shape at {ppp}");
        let ps = ctx.tessellate(sub, ppp);
        partial::draw(&gpu.device, &gpu.queue, &mut r, &kept, &ps, Some(&damage), clear, ppp);
        let surface = partial::Kept::new(&gpu.device, &mut r, size, format);
        partial::draw(&gpu.device, &gpu.queue, &mut r, &surface, &[partial::quad(&kept, ppp)], None, clear, ppp);
        let want = t4482_read(&gpu, full_b.texture(), size);
        let got = t4482_read(&gpu, surface.texture(), size);
        let differ = want.chunks(4).zip(got.chunks(4)).filter(|(w, g)| w != g).count();
        let first = want.chunks(4).zip(got.chunks(4)).position(|(w, g)| w != g).map(|i| (i % size[0] as usize, i / size[0] as usize));
        assert_eq!(differ, 0, "at {ppp} the partial frame's present differs from the full paint in {differ} pixels, first at {first:?}");
        // and the kept target itself holds B
        assert!(t4482_read(&gpu, kept.texture(), size) == want, "at {ppp} the kept target is not B");
    }
    // task 1.2: what the present's quad costs at 1920×1080 on this device (a printout, not a check)
    let ctx = egui::Context::default();
    let mut r = egui_wgpu::Renderer::new(&gpu.device, format, egui_wgpu::RendererOptions::default());
    let big = [1920u32, 1080];
    let kept = partial::Kept::new(&gpu.device, &mut r, big, format);
    let surface = partial::Kept::new(&gpu.device, &mut r, big, format);
    let mut f = t4482_frame(&ctx, big, 1.0, false);
    f.textures_delta.clear();
    let quad = [partial::quad(&kept, 1.0)];
    let mut times = Vec::new();
    for _ in 0..12 {
        let t0 = std::time::Instant::now();
        partial::draw(&gpu.device, &gpu.queue, &mut r, &surface, &quad, None, clear, 1.0);
        gpu.device.poll(eframe::wgpu::PollType::wait_indefinitely()).expect("poll");
        times.push(t0.elapsed().as_secs_f64() * 1000.0);
    }
    times.sort_by(f64::total_cmp);
    println!("t4482: the present's quad at 1920x1080 on {:?}: median {:.2} ms", gpu.adapter_info.name, times[times.len() / 2]);
}

/// t4483–t4488's scene: a filled rectangle as a clipped shape.
fn dmg_rect(x0: f32, y0: f32, x1: f32, y1: f32, c: egui::Color32) -> egui::epaint::ClippedShape {
    egui::epaint::ClippedShape {
        clip_rect: egui::Rect::EVERYTHING,
        shape: egui::Shape::rect_filled(egui::Rect::from_min_max(egui::pos2(x0, y0), egui::pos2(x1, y1)), 0.0, c),
    }
}

/// A mesh drawing texture `id` over a rectangle.
fn dmg_mesh(id: egui::TextureId, x0: f32, y0: f32, x1: f32, y1: f32) -> egui::epaint::ClippedShape {
    let mut m = egui::epaint::Mesh::with_texture(id);
    m.add_rect_with_uv(
        egui::Rect::from_min_max(egui::pos2(x0, y0), egui::pos2(x1, y1)),
        egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
        egui::Color32::WHITE,
    );
    egui::epaint::ClippedShape { clip_rect: egui::Rect::EVERYTHING, shape: egui::Shape::mesh(m) }
}

fn dmg_frame(shapes: &[egui::epaint::ClippedShape]) -> eframe::still_frame::Frame<'_> {
    eframe::still_frame::Frame {
        size: [800, 600],
        ppp: 1.0,
        clear: [0.1, 0.1, 0.1, 1.0],
        tess: egui::epaint::TessellationOptions::default(),
        shapes,
    }
}

fn dmg_asks(deltas: &egui::TexturesDelta) -> eframe::still_frame::Asks<'_> {
    eframe::still_frame::Asks { deltas, touched: false, touched_textures: &[], screenshot: false }
}

/// The grown rectangle of `s` at the scene's scale, as the damage takes it.
fn dmg_grown(s: &egui::epaint::ClippedShape) -> egui::Rect {
    let feather = egui::epaint::TessellationOptions::default().feathering_size_in_pixels;
    eframe::partial::grown(s, feather, 1.0).expect("the shape draws")
}

/// t4483 (partial-repaint D1.2): one shape changed in place damages its rectangle, grown by the feathering and rounded
/// out to whole pixels, and nothing else; equal frames damage nothing.
/// - **PATH** hover a button → its tint changes → only the button's rectangle is drawn again
#[test]
fn t4483_a_shape_changed_in_place_damages_its_rectangle() {
    use eframe::still_frame::{Damage, damage};
    let grey = egui::Color32::from_gray(60);
    let a = vec![dmg_rect(10.0, 10.0, 100.0, 40.0, grey), dmg_rect(200.3, 50.6, 260.2, 80.4, grey), dmg_rect(400.0, 300.0, 500.0, 340.0, grey)];
    let mut b = a.clone();
    b[1] = dmg_rect(200.3, 50.6, 260.2, 80.4, egui::Color32::from_rgb(90, 140, 220));
    let none = egui::TexturesDelta::default();
    assert_eq!(damage(Some(&dmg_frame(&a)), &dmg_frame(&a), &dmg_asks(&none)), Damage::None, "equal frames damage something");
    let d = damage(Some(&dmg_frame(&a)), &dmg_frame(&b), &dmg_asks(&none));
    let want = dmg_grown(&b[1]);
    assert_eq!(d, Damage::Rects(vec![want]), "the tint's damage");
    assert!(want.min.x == want.min.x.floor() && want.max.y == want.max.y.ceil(), "not whole pixels: {want:?}");
    assert!(want.contains_rect(egui::Rect::from_min_max(egui::pos2(199.3, 49.6), egui::pos2(261.2, 81.4))), "not grown by the feathering: {want:?}");
}

/// t4484 (partial-repaint D1.2): a shape appended (a tooltip) damages it alone; a shape inserted in the middle damages
/// only the middle by the common prefix and suffix; one removed damages its old place.
/// - **PATH** rest the pointer on a button → its tooltip appears → only the tooltip's rectangle is drawn
#[test]
fn t4484_appended_and_inserted_shapes_damage_themselves() {
    use eframe::still_frame::{Damage, damage};
    let grey = egui::Color32::from_gray(60);
    let a = vec![dmg_rect(10.0, 10.0, 100.0, 40.0, grey), dmg_rect(200.0, 50.0, 260.0, 80.0, grey), dmg_rect(400.0, 300.0, 500.0, 340.0, grey)];
    let none = egui::TexturesDelta::default();
    let tip = dmg_rect(600.0, 500.0, 700.0, 520.0, egui::Color32::BLACK);
    let mut b = a.clone();
    b.push(tip.clone());
    assert_eq!(damage(Some(&dmg_frame(&a)), &dmg_frame(&b), &dmg_asks(&none)), Damage::Rects(vec![dmg_grown(&tip)]), "the tooltip");
    let mut c = a.clone();
    c.insert(1, tip.clone());
    assert_eq!(damage(Some(&dmg_frame(&a)), &dmg_frame(&c), &dmg_asks(&none)), Damage::Rects(vec![dmg_grown(&tip)]), "the middle");
    assert_eq!(damage(Some(&dmg_frame(&b)), &dmg_frame(&a), &dmg_asks(&none)), Damage::Rects(vec![dmg_grown(&tip)]), "the removed tooltip");
}

/// t4485 (partial-repaint D1.3): a managed texture's delta damages the shapes naming it; a whole font-atlas upload is
/// Full; a partial atlas delta damages nothing by itself.
/// - **PATH** scrub a media bin card → its picture's texture changes → only the card is drawn again
#[test]
fn t4485_texture_deltas_damage_the_shapes_naming_them() {
    use eframe::still_frame::{Damage, damage};
    let thumb = egui::TextureId::Managed(7);
    let a = vec![dmg_rect(10.0, 10.0, 100.0, 40.0, egui::Color32::from_gray(60)), dmg_mesh(thumb, 300.0, 200.0, 420.0, 268.0)];
    let img = || egui::ColorImage::filled([2, 2], egui::Color32::RED);
    let mut d = egui::TexturesDelta::default();
    d.set.insert(thumb, [egui::epaint::ImageDelta::partial([0, 0], img(), Default::default())].into_iter().collect());
    assert_eq!(damage(Some(&dmg_frame(&a)), &dmg_frame(&a), &dmg_asks(&d)), Damage::Rects(vec![dmg_grown(&a[1])]), "the card's texture");
    d.clear();
    d.set.insert(egui::TextureId::default(), [egui::epaint::ImageDelta::full(img(), Default::default())].into_iter().collect());
    assert_eq!(damage(Some(&dmg_frame(&a)), &dmg_frame(&a), &dmg_asks(&d)), Damage::Full, "a whole atlas upload");
    d.clear();
    d.set.insert(egui::TextureId::default(), [egui::epaint::ImageDelta::partial([4, 4], img(), Default::default())].into_iter().collect());
    assert_eq!(damage(Some(&dmg_frame(&a)), &dmg_frame(&a), &dmg_asks(&d)), Damage::None, "a partial atlas delta");
    d.clear();
}

/// t4486 (partial-repaint D1.1): a size, scale, clear-colour or tessellation-options change is Full; the first frame
/// is Full; a paint callback is Full; a screenshot is Full.
/// - **PATH** resize the window → the whole window is drawn again
#[test]
fn t4486_what_paints_everything() {
    use eframe::still_frame::{Asks, Damage, damage};
    let a = vec![dmg_rect(10.0, 10.0, 100.0, 40.0, egui::Color32::from_gray(60))];
    let none = egui::TexturesDelta::default();
    let prev = dmg_frame(&a);
    assert_eq!(damage(None, &prev, &dmg_asks(&none)), Damage::Full, "the first frame");
    let full = |f: eframe::still_frame::Frame<'_>, what: &str| assert_eq!(damage(Some(&prev), &f, &dmg_asks(&none)), Damage::Full, "{what}");
    full(eframe::still_frame::Frame { size: [801, 600], ..dmg_frame(&a) }, "a size");
    full(eframe::still_frame::Frame { ppp: 1.25, ..dmg_frame(&a) }, "a scale");
    full(eframe::still_frame::Frame { clear: [0.2, 0.1, 0.1, 1.0], ..dmg_frame(&a) }, "a clear colour");
    let tess = egui::epaint::TessellationOptions { feathering_size_in_pixels: 2.0, ..Default::default() };
    full(eframe::still_frame::Frame { tess, ..dmg_frame(&a) }, "the tessellation options");
    let cb = egui::epaint::ClippedShape {
        clip_rect: egui::Rect::EVERYTHING,
        shape: egui::Shape::Callback(egui::epaint::PaintCallback { rect: egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(10.0, 10.0)), callback: std::sync::Arc::new(()) }),
    };
    let with_cb = vec![a[0].clone(), cb];
    full(dmg_frame(&with_cb), "a paint callback");
    let shot = Asks { screenshot: true, ..dmg_asks(&none) };
    assert_eq!(damage(Some(&prev), &prev, &shot), Damage::Full, "a screenshot");
}

/// t4487 (partial-repaint D1.3, D4): `touch_texture(id)` damages the shapes naming id only; plain `touch()` is Full.
/// - **PATH** play → the preview's picture changes → only the preview's rectangle is drawn again
#[test]
fn t4487_a_touched_texture_damages_its_shapes() {
    use eframe::still_frame::{Asks, Damage, damage};
    let preview = egui::TextureId::User(9);
    let other = egui::TextureId::User(11);
    let a = vec![dmg_mesh(preview, 100.0, 100.0, 420.0, 280.0), dmg_mesh(other, 500.0, 100.0, 600.0, 160.0)];
    let none = egui::TexturesDelta::default();
    let one = [preview];
    let touched = Asks { touched_textures: &one, ..dmg_asks(&none) };
    assert_eq!(damage(Some(&dmg_frame(&a)), &dmg_frame(&a), &touched), Damage::Rects(vec![dmg_grown(&a[0])]), "the preview alone");
    let all = Asks { touched: true, ..dmg_asks(&none) };
    assert_eq!(damage(Some(&dmg_frame(&a)), &dmg_frame(&a), &all), Damage::Full, "a plain touch");
}

/// t4488 (partial-repaint D1.4): more than four damages merge to four by the least added area and stay disjoint; a sum
/// past 60 % of the window is Full.
/// - **PATH** play with the meters, the timecode, the playhead and two hints changing → four rectangles are drawn
#[test]
fn t4488_damages_merge_to_four_and_a_large_sum_is_full() {
    use eframe::still_frame::{Damage, MAX_RECTS, damage};
    let grey = egui::Color32::from_gray(60);
    let lit = egui::Color32::from_gray(200);
    let spots = [(10.0, 10.0), (40.0, 10.0), (700.0, 10.0), (10.0, 550.0), (700.0, 550.0), (400.0, 300.0)];
    let a: Vec<_> = spots.iter().map(|&(x, y)| dmg_rect(x, y, x + 20.0, y + 20.0, grey)).collect();
    let b: Vec<_> = spots.iter().map(|&(x, y)| dmg_rect(x, y, x + 20.0, y + 20.0, lit)).collect();
    let none = egui::TexturesDelta::default();
    let Damage::Rects(r) = damage(Some(&dmg_frame(&a)), &dmg_frame(&b), &dmg_asks(&none)) else { panic!("six small changes are not rectangles") };
    assert!(r.len() <= MAX_RECTS, "{} rectangles", r.len());
    for (i, x) in r.iter().enumerate() {
        for y in &r[i + 1..] {
            assert!(!x.intersects(*y), "{x:?} and {y:?} overlap");
        }
    }
    for s in &b {
        let g = dmg_grown(s);
        assert!(r.iter().any(|x| x.contains_rect(g)), "{g:?} left out");
    }
    // the least added area first: the two neighbours at the top left share a rectangle, the centre stands alone
    assert_eq!(r.len(), MAX_RECTS, "{r:?}");
    let (tl, tl2, centre) = (dmg_grown(&b[0]), dmg_grown(&b[1]), dmg_grown(&b[5]));
    assert!(r.iter().any(|x| x.contains_rect(tl) && x.contains_rect(tl2)), "the neighbours were not merged: {r:?}");
    assert!(r.contains(&centre), "the centre was merged into another: {r:?}");
    let big_a = vec![dmg_rect(0.0, 0.0, 800.0, 400.0, grey)];
    let big_b = vec![dmg_rect(0.0, 0.0, 800.0, 400.0, lit)];
    assert_eq!(damage(Some(&dmg_frame(&big_a)), &dmg_frame(&big_b), &dmg_asks(&none)), Damage::Full, "two thirds of the window");
}

/// t4482b (partial-repaint D3, P6; hover-rest-2's H3): a present that failed (the surface hook answers `SkipFrame` while
/// a viewport presents) owes that viewport a present: the next identical pointer-only frame is not skipped but
/// presents the kept target alone (damage `None`); a present that goes through pays the debt, and the frame after
/// is skipped again.
/// - **PATH** the window is covered while a frame presents → the pointer moves over it → the window shows the frame
///   the failed present held
#[test]
fn t4482b_a_failed_present_is_owed() {
    use eframe::partial;
    use eframe::still_frame::{Damage, Start, frame};
    let v = egui::ViewportId::from_hash_of("t4482b");
    let mut cfg = eframe::egui_wgpu::WgpuConfiguration {
        on_surface_status: std::sync::Arc::new(|_| eframe::egui_wgpu::SurfaceErrorAction::SkipFrame),
        ..Default::default()
    };
    partial::watch_status(&mut cfg);
    let shapes = vec![dmg_rect(10.0, 10.0, 100.0, 40.0, egui::Color32::from_gray(60))];
    let none = egui::TexturesDelta::default();
    let t0 = std::time::Instant::now();
    let tess = egui::epaint::TessellationOptions::default();
    let run = |n: u64, owed: bool| frame(v, Start::Moves, t0 + Duration::from_millis(n), [800, 600], 1.0, [0.1, 0.1, 0.1, 1.0], tess, &shapes, &none, false, owed);
    assert!(run(0, false).is_some(), "the first frame paints");
    // its present fails: the hook runs inside the viewport's present
    partial::presenting(v, || (cfg.on_surface_status)(&eframe::wgpu::CurrentSurfaceTexture::Timeout));
    assert!(partial::owed(v), "a failed present owes nothing");
    assert_eq!(run(10, partial::owed(v)), Some(Damage::None), "the owed frame was skipped or drew");
    partial::presenting(v, || ());
    assert!(!partial::owed(v), "a present made did not pay the debt");
    assert_eq!(run(20, partial::owed(v)), None, "the frame after the paid debt was not skipped");
}

/// t4604 (partial-repaint D4, P3): the clear colour of the app the WINDOW runs (`SharedApp`, the wrapper a detached
/// window's pass shares) is opaque, as the partial path needs; the wrapper forwarded only some of KtApp's methods,
/// and eframe's default (alpha 180) turned the path off in the real window while every headless test passed.
/// - **PATH** start the program → move the mouse over a button → only the button's area is drawn again
#[test]
fn t4604_the_window_s_clear_colour_is_opaque() {
    let mut app = KtApp::new_empty(None);
    app.recovery_on_drop = false;
    let shared = crate::app::SharedApp(Arc::new(std::sync::Mutex::new(app)));
    for v in [egui::Visuals::dark(), egui::Visuals::light()] {
        let c = eframe::App::clear_color(&shared, &v);
        assert_eq!(c[3], 1.0, "the window's clear colour is not opaque: {c:?}");
    }
    // the class (spec-engine's review): the wrapper forwards EVERY method KtApp overrides, read from the source
    let src = include_str!("app.rs");
    let methods = |head: &str| -> Vec<String> {
        let at = src.find(head).unwrap_or_else(|| panic!("{head} is not in app.rs"));
        let body = &src[at..at + src[at..].find("\n}\n").expect("the impl's end")];
        body.lines().filter_map(|l| l.strip_prefix("    fn ")).map(|l| l.split('(').next().unwrap_or("").to_string()).collect()
    };
    let own = methods("impl eframe::App for KtApp {");
    let wrapped = methods("impl eframe::App for SharedApp {");
    assert!(own.len() >= 4, "scene guard: KtApp's App methods were not read: {own:?}");
    let lost: Vec<&String> = own.iter().filter(|m| !wrapped.contains(m)).collect();
    assert!(lost.is_empty(), "SharedApp does not forward {lost:?}: the window would run eframe's default");
}

/// t4605 (partial-repaint D1.2, D1.4; measured in live `cached_range`): a shape changed early in the list and one late,
/// with a block of shapes inserted between and a large panel unchanged among them, damage the two changes and the
/// block, not the panel; a thin column changed over a changed full-width strip stays a column and a strip, cut
/// disjoint, not their bounding box. During play every frame was `Full`: the timeline's row count and the meters
/// changed at both ends of the list, and the playhead's column merged with the toolbar's strip into a third of the
/// window.
/// - **PATH** play → the playhead, the timecode, the meters and the preview's picture change → only they are drawn,
///   not the panels around them
#[test]
fn t4605_far_changes_and_a_column_over_a_strip_damage_themselves() {
    use eframe::still_frame::{Damage, damage};
    let grey = egui::Color32::from_gray(60);
    let lit = egui::Color32::from_gray(200);
    let panel = dmg_rect(0.0, 0.0, 800.0, 400.0, egui::Color32::from_gray(30));
    let first = |c| dmg_rect(10.0, 450.0, 40.0, 470.0, c);
    let last = |c| dmg_rect(700.0, 560.0, 760.0, 580.0, c);
    let a = vec![first(grey), panel.clone(), dmg_rect(100.0, 100.0, 120.0, 120.0, grey), last(grey)];
    let inserted: Vec<_> = (0..5).map(|k| dmg_rect(300.0 + 10.0 * k as f32, 450.0, 308.0 + 10.0 * k as f32, 458.0, lit)).collect();
    let mut b = vec![first(lit), panel.clone()];
    b.extend(inserted.iter().cloned());
    b.push(dmg_rect(100.0, 100.0, 120.0, 120.0, grey));
    b.push(last(lit));
    let none = egui::TexturesDelta::default();
    let Damage::Rects(r) = damage(Some(&dmg_frame(&a)), &dmg_frame(&b), &dmg_asks(&none)) else { panic!("not rectangles") };
    let area: f32 = r.iter().map(|x| x.area()).sum();
    assert!(area < 0.1 * dmg_grown(&panel).area(), "the unchanged panel was damaged: {r:?}");
    for s in [&b[0], &b[b.len() - 1]] {
        let g = dmg_grown(s);
        assert!(r.iter().any(|x| x.intersects(g)), "{g:?} left out: {r:?}");
    }
    // a column over a strip
    let strip = |c| dmg_rect(0.0, 540.0, 800.0, 570.0, c);
    let column = |c| dmg_rect(400.0, 300.0, 404.0, 560.0, c);
    let a = vec![panel.clone(), strip(grey), column(grey)];
    let b = vec![panel.clone(), strip(lit), column(lit)];
    let Damage::Rects(r) = damage(Some(&dmg_frame(&a)), &dmg_frame(&b), &dmg_asks(&none)) else { panic!("not rectangles") };
    let area: f32 = r.iter().map(|x| x.area()).sum();
    let parts = dmg_grown(&b[1]).area() + dmg_grown(&b[2]).area();
    assert!(area <= parts, "the column and the strip became their bounding box: {area} > {parts}: {r:?}");
    for (i, x) in r.iter().enumerate() {
        for y in &r[i + 1..] {
            assert!(!x.intersect(*y).is_positive(), "{x:?} and {y:?} overlap");
        }
    }
}

/// t4482c (partial-repaint D2, spec-engine's F1): after a lost device the new renderer counts its user texture ids from
/// 0 again; a kept target of the old device, freed then, must not unregister the id the new renderer already gave
/// another texture (the preview's): only the renderer of its own device unregisters it.
/// - **PATH** the graphics device is lost and recreated while the preview shows a picture → the window repaints → the
///   preview still shows its picture
#[test]
fn t4482c_a_lost_device_s_kept_target_frees_nothing_of_the_new_renderer() {
    use eframe::egui_wgpu;
    use eframe::partial;
    let (Ok(old), Ok(new)) = (kt_gpu::GpuContext::new_headless(), kt_gpu::GpuContext::new_headless()) else {
        assert!(std::env::var_os("KT_REQUIRE_GPU").is_none(), "t4482c: no device");
        eprintln!("t4482c: no device, skipped");
        return;
    };
    let format = eframe::wgpu::TextureFormat::Rgba8Unorm;
    let mut r_old = egui_wgpu::Renderer::new(&old.device, format, egui_wgpu::RendererOptions::default());
    let kept = partial::Kept::new(&old.device, &mut r_old, [64, 64], format);
    // the new device's renderer registers the preview first: it gets the same user id the old kept target had
    let mut r_new = egui_wgpu::Renderer::new(&new.device, format, egui_wgpu::RendererOptions::default());
    let tex = new.device.create_texture(&eframe::wgpu::TextureDescriptor {
        label: Some("t4482c"),
        size: eframe::wgpu::Extent3d { width: 8, height: 8, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: eframe::wgpu::TextureDimension::D2,
        format,
        usage: eframe::wgpu::TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
    });
    let preview = r_new.register_native_texture(&new.device, &tex.create_view(&Default::default()), eframe::wgpu::FilterMode::Linear);
    assert_eq!(preview, kept.id, "scene guard: the new renderer's first id is not the old kept target's");
    kept.free(&mut r_new, &new.device);
    assert!(r_new.texture(&preview).is_some(), "the old device's kept target unregistered the new renderer's preview");
}

/// t4535 (background-during-play D2, the rule against inversion; found-defects 1165's class): while the project plays,
/// the pausable lanes' work (here the effect cells of a heavy event: decode, render on the offline device, the cell
/// cache) runs on the lowered pool and takes no lock of the play's path — the window's or the preview's device, its
/// engine, its GL gate, its frame state — so the render never waits behind a thread the system runs last.
/// - **PATH** select an event carrying Datamosh and VHS Tape, press Play, open its effects window, click "+ effect…":
///   the cells fill in while the project plays, and the play does not stall
#[test]
fn t4535_the_lanes_take_no_play_lock_while_playing() {
    crate::alone::own_process!();
    use egui_kittest::kittest::Queryable;
    use kt_model::*;
    crate::plugins::install();
    if kt_gpu::offline_engine().is_none() {
        eprintln!("skipped: no offline device");
        return;
    }
    kt_plugin_api::compute::install(kt_gpu::compute::open);
    crate::i18n::set_lang(crate::i18n::Lang::En);
    let mut h = crate::layout_tests::harness();
    let app = h.state_mut();
    let p = mosh_scene(app.model.project().clone());
    app.model = kt_model::TimelineModel::new(p);
    app.push_project_to_player();
    app.player.play();
    app.open_fx_editor(ClipId(1));
    for ed in app.fx_editors.iter_mut() {
        ed.opened_at -= crate::fx_thumbs::DECODE_GUARD * 2;
    }
    h.step();
    h.step();
    let add = crate::i18n::tr(crate::i18n::k::fxreg::ADD).to_string();
    h.get_by_label(&add).click();
    h.step();
    let deadline = kt_time::test_deadline();
    let mut quiet = 0;
    while quiet < 5 {
        h.step();
        quiet = if h.state().fx_thumbs.pending() { 0 } else { quiet + 1 };
        assert!(std::time::Instant::now() < deadline, "the cells never settled while playing");
        std::thread::sleep(Duration::from_millis(20));
    }
    assert!(h.state().player.transport.is_playing(), "scene guard: the project played throughout");
    assert!(kt_time::work::count(kt_time::work::Work::FxThumb) > 0, "scene guard: the cells rendered while playing");
    let taken = kt_time::sched::play_locks_taken_lowered();
    assert!(taken.is_empty(), "a lowered worker took the play's locks: {taken:?}");
    h.state_mut().player.pause();
}

/// t4615 (found-defects 1188): with no executor to compose on the preview rests. The compose thread answers every ask
/// with no picture when none stands (no video device) or the one that stands is poisoned (a lost GPU), and the preview
/// read each answer as a frame still loading: Loading for ever, its clock and the retries waking the program after every
/// change (six idle tests red in stage 28's Windows job under wine; the same on this host with the Vulkan devices
/// hidden). Now nothing is asked and nothing is waited for; an executor that stands asks the picture anew. The scene
/// removes the executor itself, so the old code is red on any machine.
/// - **PATH** a machine with no video device: the program starts → the preview's place is empty, no "Loading" in it,
///   the Performance line says "FX: no device" → an edit → nothing loads, the program rests → a device stands → the
///   picture appears
#[test]
fn t4615_with_no_executor_the_preview_asks_nothing_and_rests() {
    crate::alone::own_process!();
    crate::plugins::install();
    let mut h = rest_harness();
    // eight frames, and on each: nothing is asked and nothing loads
    fn still(h: &mut Harness<'_, KtApp>, what: &str) {
        for _ in 0..8 {
            h.step();
            let a = h.state();
            assert!(a.preview_asked.is_none(), "{what}: a frame was asked with no executor to compose it");
            assert!(a.incomplete_since.is_none(), "{what}: the preview loads with no executor to compose it");
        }
    }
    // nothing asks for a frame before `not_before`: no scrim at 180 ms and no retry up to 8 s (both were the defect)
    fn rest(h: &Harness<'_, KtApp>, what: &str, not_before: Duration) {
        let d = next_repaint(h);
        assert!(d >= not_before, "{what}: the program asks for a frame in {d:?}",);
    }
    // no video device
    h.state_mut().player.set_video_gpu(None);
    still(&mut h, "no video device");
    rest(&h, "no video device", Duration::from_secs(3600));
    // an edit of the project changes the key: still nothing is asked. The autosave's clock is the one frame an edit
    // asks for (t1833; under test its write is a day ahead): nothing shorter may
    assert!(h.state_mut().apply(kt_model::Command::AddMedia { id: kt_model::MediaId(1), path: "synth:ramp".into() }), "scene: the edit");
    still(&mut h, "no video device, after an edit");
    rest(&h, "no video device, after an edit", Duration::from_secs(h.state().autosave_secs));
    // a lost GPU: the loss is said once (t185), then the same rest
    h.state_mut().player.set_video_gpu(Some(kt_engine::testkit::LostGpu::device_lost(kt_engine::GpuBackendInfo {
        name: "lost".into(),
        backend: "Test".into(),
        software: true,
        driver: String::new(),
    })));
    crate::layout_tests::step_until(&mut h, "the loss of the GPU is noticed", |a| a.gpu_fx_lost_notified);
    assert!(matches!(h.state().player.video_backend(), kt_engine::VideoBackendStatus::Poisoned { .. }), "scene: the GPU is not lost");
    assert!(!h.state().player.video_executor_ready(), "scene: a poisoned executor is not ready");
    // the loss said once (t185), nothing is asked of the lost GPU again and again, and nothing loads
    let said = |h: &Harness<'_, KtApp>| {
        h.state()
            .notices
            .iter()
            .filter(|n| n.text == crate::tf!(crate::i18n::k::msg::VIDEO_FX_GPU_LOST, "the video device is lost"))
            .count()
    };
    still(&mut h, "a lost GPU");
    assert_eq!(said(&h), 1, "the loss is said once, then no more");
    // the loss's warning line goes away by itself (t1833): its end is the one frame left to ask for — no retry's
    let d = next_repaint(&h);
    assert!(
        d > crate::app::COMPOSE_RETRY_MIN && d <= Duration::from_millis(STATUS_TTL_MS + 5),
        "a lost GPU: the program asks for a frame in {d:?}"
    );
    // the line's end passed: from here only the autosave's clock asks
    if let Some((_, at)) = h.state_mut().status.as_mut() {
        *at = std::time::Instant::now() - Duration::from_millis(STATUS_TTL_MS + 10);
    }
    h.step();
    still(&mut h, "a lost GPU, its warning line gone");
    rest(&h, "a lost GPU", Duration::from_secs(h.state().autosave_secs));
    // an executor that stands asks the picture anew (found-defects 990); without a device on this machine the half
    // cannot run — it says so, and under KT_REQUIRE_GPU=1 that is a failure
    if let Some(engine) = kt_gpu::offline_engine() {
        h.state_mut().player.set_video_gpu(Some(engine));
        crate::layout_tests::step_until(&mut h, "the picture after an executor stood", |a| a.preview_current);
        assert!(h.state().player.video_executor_ready());
    } else {
        assert!(std::env::var("KT_REQUIRE_GPU").as_deref() != Ok("1"), "KT_REQUIRE_GPU=1, but no video device: the third scene of t4615");
        eprintln!("skipped: no video device — the third scene of t4615 (an executor that stands asks the picture anew) did not run");
    }
}

/// Test t4649 (lost-device-words): no video device at all — the place says so in words, where Loading is written;
/// before, it was an empty rectangle with no word, and the bell said why once and went by itself. And the one
/// chain of the centre (the review's A1): a Play that waits for its sound device is said first — the words do
/// not stand on that text — and when the wait ends the words are back. The scene removes the executor itself, so
/// the old code is red on any machine.
/// - **PATH** a machine with no video device: the program starts → the preview's place says that there is no video
///   device → Play while the sound device is slow to open: "Waiting for the sound device…" there → the device
///   opened: the words are back
#[test]
fn t4649_with_no_video_device_the_place_says_so() {
    crate::alone::own_process!();
    crate::plugins::install();
    let mut h = rest_harness();
    h.state_mut().player.set_video_gpu(None);
    h.step();
    h.step();
    let words = crate::i18n::tr(crate::i18n::k::preview::NO_DEVICE).to_string();
    let waiting = crate::i18n::tr(crate::i18n::k::perf::WAITING_SOUND_DEVICE).to_string();
    // the canvas by the product's note of it (`canvas_shown`): the picture's rect is `NOTHING` where no picture is
    // ever drawn — the stand without a device (found-defects 1209)
    let shown = |h: &Harness<'_, KtApp>| crate::layout_tests::canvas_shown(h.state());
    let in_place = |h: &Harness<'_, KtApp>, t: &crate::reach_tests::PaintedText| t.rect.intersects(h.state().preview_rect);
    let texts = |h: &Harness<'_, KtApp>| crate::reach_tests::painted_texts(h);
    let app = h.state();
    assert!(app.preview_asked.is_none() && app.incomplete_since.is_none(), "with no video device a frame is asked or loading");
    assert!(app.preview_texture_id().is_none(), "a picture is held with no video device");
    let canvas = shown(&h);
    let at = texts(&h).into_iter().find(|t| t.src == words).expect("the place does not say that there is no video device");
    assert!(
        canvas.contains_rect(at.rect) && at.rows == 1 && (at.rect.center() - canvas.center()).length() < 4.0,
        "the words stand outside the canvas's centre: {:?} in {canvas:?}",
        at.rect
    );
    // a Play that waits for its sound device: said first, where the words are — the words do not stand on it
    let ord = std::sync::atomic::Ordering::Release;
    h.state().player.shared.device_waiting.store(true, ord);
    h.state().player.transport.set_playing(true);
    h.state_mut().device_wait_since = Some(std::time::Instant::now() - Duration::from_secs(3));
    h.step();
    let now = texts(&h);
    assert!(now.iter().any(|t| t.src == waiting && in_place(&h, t)), "the preview does not say it waits for the sound device");
    assert!(!now.iter().any(|t| t.src == words && in_place(&h, t)), "the words stand on the sound device's wait: two texts in one centre");
    // the device opened: the words are back
    h.state().player.shared.device_waiting.store(false, ord);
    h.state().player.transport.set_playing(false);
    h.step();
    h.step();
    let now = texts(&h);
    assert!(now.iter().any(|t| t.src == words && in_place(&h, t)), "the words did not come back after the wait");
    assert!(!now.iter().any(|t| t.src == waiting), "the waiting text stayed after the device opened");
    assert!(h.state().preview_asked.is_none() && h.state().incomplete_since.is_none(), "with no video device a frame is asked or loading after a play");
}

/// Test t4650 (lost-device-words): a device that stands again after the words — the words go at the next frame,
/// the frame is asked anew, and with a device the picture lands with no word over it; the same after a loss (the
/// poisoning cleared, the epoch moved — t4615's third scene). Without a device the picture's halves do not run and
/// say so — under `KT_REQUIRE_GPU=1` that is a failure; the words' half ran before them.
/// - **PATH** the words stand in the preview's place → a device stands → the words go; Loading if the frame is
///   long, then the picture → the device is lost and stands again: the same
#[test]
fn t4650_a_device_that_stands_again_takes_the_words_away() {
    crate::alone::own_process!();
    crate::plugins::install();
    let mut h = rest_harness();
    let none = crate::i18n::tr(crate::i18n::k::preview::NO_DEVICE).to_string();
    let lost = crate::i18n::tr(crate::i18n::k::preview::DEVICE_LOST).to_string();
    let stands = |h: &Harness<'_, KtApp>, words: &str| {
        crate::reach_tests::painted_texts(h).iter().any(|t| t.src == words && t.rect.intersects(h.state().preview_rect))
    };
    // no video device: the words
    h.state_mut().player.set_video_gpu(None);
    h.step();
    h.step();
    assert!(stands(&h, &none), "the place does not say that there is no video device");
    // a device stands: the very next frame asks, and the words are gone
    if let Some(engine) = kt_gpu::offline_engine() {
        let engine = engine as Arc<dyn kt_engine::VideoGpuExec>;
        let before = h.state().preview_key;
        h.state_mut().player.set_video_gpu(Some(engine.clone()));
        h.step();
        let app = h.state();
        assert!(app.preview_asked.is_some() || app.preview_key != before, "the device stood and the frame was not asked");
        assert!(!stands(&h, &none), "the words stayed after the device stood");
        crate::layout_tests::step_until(&mut h, "the picture after an executor stood", |a| a.preview_key.is_some_and(|k| k.2));
        h.step();
        assert!(h.state().preview_texture_id().is_some() || h.state().preview_on_display, "scene guard: the picture came");
        assert!(!stands(&h, &none), "the words stand over the picture");
        // the device is lost: the words of a loss; it stands again: the words go, the picture anew
        {
            let app = h.state_mut();
            app.player.set_video_gpu(Some(kt_engine::testkit::LostGpu::device_lost(kt_engine::GpuBackendInfo {
                name: "lost".into(),
                backend: "Test".into(),
                software: true,
                driver: String::new(),
            })));
            app.preview_key = None;
        }
        crate::layout_tests::step_until(&mut h, "the loss of the device is noticed", |a| a.gpu_fx_lost_notified);
        h.step();
        h.step();
        assert!(h.state().preview_texture_id().is_none(), "the picture stays after the loss");
        assert!(stands(&h, &lost), "the place does not say that the video device is lost");
        let before = h.state().preview_key;
        h.state_mut().player.set_video_gpu(Some(engine));
        h.step();
        let app = h.state();
        assert!(app.preview_asked.is_some() || app.preview_key != before, "the device stood again and the frame was not asked");
        assert!(!stands(&h, &lost), "the words stayed after the device stood again");
        crate::layout_tests::step_until(&mut h, "the picture after the device stood again", |a| a.preview_key.is_some_and(|k| k.2));
        h.step();
        assert!(h.state().preview_texture_id().is_some() || h.state().preview_on_display, "scene guard: the picture came again");
        assert!(!stands(&h, &lost), "the words of the loss stand over the picture");
    } else {
        // no device on this machine: the half that needs one does not run, and it is said — under KT_REQUIRE_GPU=1
        // that is a failure, as a silent "passed" on the first assertion alone would lie
        assert!(std::env::var("KT_REQUIRE_GPU").as_deref() != Ok("1"), "KT_REQUIRE_GPU=1, but no video device: the picture's halves of t4650");
        eprintln!("skipped: no video device — the picture's halves of t4650 (a device stands, is lost and stands again) did not run");
    }
}

/// Test t4651 (lost-device-words): rest after the words — in both states (no device, a lost one) they ask for no
/// frame: no clock, no retry. t4615's clocks, read with the words on screen.
/// - **PATH** the words stand in the preview's place → a minute passes: nothing changes, the program rests → an
///   edit → the same words
#[test]
fn t4651_the_words_ask_for_no_frame() {
    crate::alone::own_process!();
    crate::plugins::install();
    let mut h = rest_harness();
    let none = crate::i18n::tr(crate::i18n::k::preview::NO_DEVICE).to_string();
    let lost_words = crate::i18n::tr(crate::i18n::k::preview::DEVICE_LOST).to_string();
    let stands = |h: &Harness<'_, KtApp>, words: &str| {
        crate::reach_tests::painted_texts(h).iter().any(|t| t.src == words && t.rect.intersects(h.state().preview_rect))
    };
    // no video device: the words stand, and nothing asks for a frame
    h.state_mut().player.set_video_gpu(None);
    h.step();
    h.step();
    assert!(stands(&h, &none), "the place does not say that there is no video device");
    assert!(h.state().preview_asked.is_none() && h.state().incomplete_since.is_none(), "no video device: a frame is asked or loading");
    // nothing asks for a frame before then: no scrim at 180 ms and no retry up to 8 s (both were the defect)
    let d = next_repaint(&h);
    assert!(d >= Duration::from_secs(3600), "no video device: the program asks for a frame in {d:?}");
    // an edit of the project changes the key: the same words, and the autosave's clock is the one frame left
    assert!(h.state_mut().apply(kt_model::Command::AddMedia { id: MediaId(1), path: "synth:ramp".into() }), "scene: the edit");
    // the edit draws its own frames; once they are past, only the autosave's clock asks (t4615 reads it so)
    for _ in 0..8 {
        h.step();
        assert!(stands(&h, &none), "the words left the place after an edit");
        assert!(h.state().preview_asked.is_none() && h.state().incomplete_since.is_none(), "no video device, after an edit: a frame is asked or loading");
    }
    let d = next_repaint(&h);
    assert!(d >= Duration::from_secs(h.state().autosave_secs), "no video device, after an edit: the program asks for a frame in {d:?}");
    // a lost GPU: the loss is said once (t185), the words of a loss stand, and the same rest
    h.state_mut().player.set_video_gpu(Some(kt_engine::testkit::LostGpu::device_lost(kt_engine::GpuBackendInfo {
        name: "lost".into(),
        backend: "Test".into(),
        software: true,
        driver: String::new(),
    })));
    crate::layout_tests::step_until(&mut h, "the loss of the GPU is noticed", |a| a.gpu_fx_lost_notified);
    for _ in 0..8 {
        h.step();
        assert!(h.state().preview_asked.is_none() && h.state().incomplete_since.is_none(), "a lost GPU: a frame is asked or loading");
        assert!(stands(&h, &lost_words), "a lost GPU: the words of the loss left the place");
    }
    let said = crate::tf!(crate::i18n::k::msg::VIDEO_FX_GPU_LOST, "the video device is lost");
    assert_eq!(h.state().notices.iter().filter(|n| n.text == said).count(), 1, "the loss is said once, then no more");
    // the loss's warning line goes away by itself (t1833): its end is the one frame left to ask for — no retry's
    let d = next_repaint(&h);
    assert!(
        d > crate::app::COMPOSE_RETRY_MIN && d <= Duration::from_millis(STATUS_TTL_MS + 5),
        "a lost GPU: the program asks for a frame in {d:?}"
    );
    if let Some((_, at)) = h.state_mut().status.as_mut() {
        *at = std::time::Instant::now() - Duration::from_millis(STATUS_TTL_MS + 10);
    }
    h.step();
    assert!(stands(&h, &lost_words), "the words of the loss left the place");
    assert!(h.state().preview_asked.is_none() && h.state().incomplete_since.is_none(), "a lost GPU, its line gone: a frame is asked or loading");
    let d = next_repaint(&h);
    assert!(d >= Duration::from_secs(h.state().autosave_secs), "a lost GPU, its line gone: the program asks for a frame in {d:?}");
}

/// The program comes to rest: for several frames running no frame is asked for an hour (t4447's idiom), on the deadline.
fn settled(h: &mut Harness<'_, KtApp>, what: &str) {
    let deadline = kt_time::test_deadline();
    let mut quiet = 0;
    let mut steps = 0u32;
    while quiet < 5 {
        h.step();
        quiet = if next_repaint(h) > Duration::from_secs(3600) { quiet + 1 } else { 0 };
        steps += 1;
        // fifteen seconds of the harness's clock without one quiet frame: something asks again and again — say what
        if steps.is_multiple_of(750) {
            let causes: Vec<String> = h.ctx.repaint_causes().into_iter().map(|c| format!("{}:{}", c.file.rsplit('/').next().unwrap_or(c.file), c.line)).collect();
            let a = h.state();
            panic!(
                "{what}: the program never came to rest — a frame is asked in {:?}; the repaint causes: {}; a status line {}; the preview asked {:?}, incomplete since {:?}",
                next_repaint(h),
                causes.join(", "),
                a.status.as_ref().map_or("none", |s| s.0.as_str()),
                a.preview_asked,
                a.incomplete_since
            );
        }
        assert!(std::time::Instant::now() < deadline, "{what}: the program never came to rest — a frame is asked in {:?}", next_repaint(h));
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// Test t4626 (wand-follow 3.2, the delta's "Rest costs nothing"): a following wand on an event, a following wand on a
/// composition's instance (the one case that can ask work at rest, D9.4) and a static wand on a track, their paths laid;
/// the program is paused, the instance's mask row is open and the pointer moves over the paused picture. The pass reads
/// no frame, no picture is composed for any of the three, the row shows no percentage and the program asks for no frame.
/// - **PATH** pause with the instance's mask row open, its path laid → move the mouse over the picture → the row shows
///   no "Tracking its region", the outline stands still, nothing repaints
#[test]
fn t4626_three_wands_laid_cost_nothing_at_rest() {
    crate::alone::own_process!();
    if crate::layout_tests::no_device() {
        return;
    }
    use egui_kittest::kittest::Queryable;
    let (mut h, sc) = crate::mask_tests::wands_scene(None);
    let laid = |a: &KtApp, c: kt_model::ClipId| a.player.wand_follow().mask_state((c, None, sc.mask)).is_some_and(|s| s.laid);
    crate::layout_tests::step_until(&mut h, "the event's wand was never laid", |a| laid(a, sc.clip));
    crate::layout_tests::step_until(&mut h, "the instance's wand was never laid", |a| laid(a, sc.inst));
    // the person saved: the autosave's clock (30 s, t1833) asks nothing — the wands alone are measured
    h.state_mut().dirty_content = false;
    h.state_mut().dirty_ui = false;
    // the pointer's frame: the seed's, where its path is drawn over the paused picture
    h.state_mut().player.seek(sc.key_tl);
    let read = h.state().player.wand_follow().frames_read();
    let pictures = kt_gpu::wand_pictures();
    settled(&mut h, "three wands laid");
    let cpu0 = cpu_time();
    for i in 0..40 {
        let r = h.state().preview_img_rect;
        h.input_mut().events.push(egui::Event::PointerMoved(egui::pos2(
            r.left() + r.width() * (0.3 + 0.01 * (i % 20) as f32),
            r.top() + r.height() * 0.4,
        )));
        h.step();
    }
    settled(&mut h, "after the pointer over the paused picture");
    let f = h.state().player.wand_follow();
    assert_eq!(f.frames_read(), read, "the pass read a frame at rest");
    drop(f);
    assert_eq!(kt_gpu::wand_pictures(), pictures, "a picture was composed at rest for the instance's wand");
    assert!(h.query_by_label_contains("Tracking its region").is_none(), "a laid wand's row shows a percentage");
    if let (Some(a), Some(b)) = (cpu0, cpu_time()) {
        eprintln!("t4626: 40 frames of a moving pointer over three laid wands: {:?} of processor time", b - a);
    }
}

/// Test t4626b (found-defects 1255, the third symptom of 1252): a span the pass gave up — the source gives no frame from
/// the cut — is not laid and is asked no more; the wand's row shows no percentage under a count that never moves, and
/// the program rests as in t4626.
#[test]
fn t4626b_a_wand_the_pass_gave_up_shows_no_percentage_and_rests() {
    crate::alone::own_process!();
    if crate::layout_tests::no_device() {
        return;
    }
    use egui_kittest::kittest::Queryable;
    let (mut h, sc) = crate::mask_tests::wands_scene(Some(5));
    let gave_up = |a: &KtApp, c: kt_model::ClipId| a.player.wand_follow().mask_state((c, None, sc.mask)).is_some_and(|s| s.given_up);
    crate::layout_tests::step_until(&mut h, "the pass never gave the event's span up", |a| gave_up(a, sc.clip));
    crate::layout_tests::step_until(&mut h, "the pass never gave the instance's span up", |a| gave_up(a, sc.inst));
    // the person saved (t4626)
    h.state_mut().dirty_content = false;
    h.state_mut().dirty_ui = false;
    let read = h.state().player.wand_follow().frames_read();
    settled(&mut h, "a wand the pass gave up");
    assert_eq!(h.state().player.wand_follow().frames_read(), read, "the pass read the span it gave up again");
    assert!(h.query_by_label_contains("Tracking its region").is_none(), "a wand the pass gave up shows a percentage under a count that never moves");
    assert!(next_repaint(&h) > Duration::from_secs(3600), "a wand the pass gave up asks for a frame in {:?}", next_repaint(&h));
}

/// Test t4824 (wand-follow D10's 4.6): the corner line at rest — no job runs for it, no frame is
/// composed and nothing repaints, AS WITHOUT IT (found-defects 1255's rule, for the line): the
/// playhead inside the stopped run, the line standing, the program's next repaint past an hour,
/// and the same scene with the playhead before the run measures the same rest.
/// - **PATH** pause on a frame where the red line stands → move the mouse over a still place → the
///   line stands, nothing repaints
#[test]
fn t4824_the_corner_line_costs_nothing_at_rest() {
    crate::alone::own_process!();
    if crate::layout_tests::no_device() {
        return;
    }
    let (mut h, sc) = crate::mask_tests::wands_scene(Some(5));
    let gave_up = |a: &KtApp, c: kt_model::ClipId| a.player.wand_follow().mask_state((c, None, sc.mask)).is_some_and(|s| s.given_up);
    crate::layout_tests::step_until(&mut h, "the pass never gave the event's span up", |a| gave_up(a, sc.clip));
    // the person saved (t4626): the autosave's clock is not this test's subject
    h.state_mut().dirty_content = false;
    h.state_mut().dirty_ui = false;
    let cut = h
        .state()
        .player
        .wand_follow()
        .mask_state((sc.clip, None, sc.mask))
        .and_then(|s| s.stopped_at)
        .expect("the stop's time is published");
    let step = h.state().player.video_grid().frame_step();
    // the line STANDING: the playhead inside the run
    h.state_mut().player.seek(kt_time::Tick(cut.0 + step));
    crate::widgets::field_probe::clear_seen();
    settled(&mut h, "the line standing");
    assert!(
        crate::widgets::field_probe::rect_of("preview.wand_state").is_some(),
        "scene guard: the corner line stands past the cut"
    );
    assert!(
        next_repaint(&h) > Duration::from_secs(3600),
        "the standing line asks for a frame in {:?}",
        next_repaint(&h)
    );
    // the line ABSENT: the playhead before the run — the same rest
    h.state_mut().player.seek(kt_time::Tick(cut.0 - 2 * step));
    crate::widgets::field_probe::clear_seen();
    settled(&mut h, "the line absent");
    assert!(
        crate::widgets::field_probe::rect_of("preview.wand_state").is_none(),
        "the corner line stands before the run"
    );
    assert!(
        next_repaint(&h) > Duration::from_secs(3600),
        "the scene without the line asks for a frame in {:?}",
        next_repaint(&h)
    );
}

/// Test t5002 (video-device-recovery D6, found-defects 1207): a loss the device's callback says
/// while the program RESTS reaches the player without a click — the frame reads kt-gpu's queue
/// and tells the player (`KtApp::note_video_losses`); in the live program the wake asked it. The
/// executor is [`kt_engine::testkit::LostGpu`] standing, NOT poisoned by any compose: at rest
/// nothing composes, so only the read can poison. On the old lines nobody meets the loss.
#[test]
fn t5002_a_loss_at_rest_reaches_the_player_without_a_click() {
    let mut h = rest_harness();
    h.state_mut().player.set_video_gpu(Some(kt_engine::testkit::LostGpu::device_lost(
        kt_engine::GpuBackendInfo { name: "lost".into(), backend: "Test".into(), software: true, driver: String::new() },
    )));
    // an executor stands whole; its ask (the epoch's move) composes once and settles: the poison
    // of a compose is the error's own words — after that the program RESTS, nothing asks
    h.state_mut().preview_key = None;
    crate::layout_tests::step_until(&mut h, "the compose met the dead executor", |a| {
        matches!(a.player.video_backend(), kt_engine::VideoBackendStatus::Poisoned { .. })
    });
    // the compose pipe may hold one ask past the first poisoned frame: settle it — the reason
    // stays the compose's words, and nothing asks any more (t2415's read-only-then)
    for _ in 0..5 {
        h.step();
    }
    match h.state().player.video_backend() {
        kt_engine::VideoBackendStatus::Poisoned { reason, .. } => {
            assert!(reason.contains("the video device is lost"), "the compose's own words: {reason}");
        }
        other => panic!("the executor should be poisoned by now: {other:?}"),
    }
    // THE LOSS AT REST: the device's callback says its message — in the live program the wake
    // asks the frame, here one step is that frame. The read must REPLACE the reason with the
    // callback's words: a compose alone would leave the Display's text
    kt_gpu::errors::note_lost_role(
        0xD0001,
        kt_gpu::errors::role::PREVIEW,
        "t5002: the driver reset the device",
    );
    h.step();
    assert!(
        matches!(h.state().player.video_backend(), kt_engine::VideoBackendStatus::Poisoned { .. }),
        "the loss at rest reached the player without a click"
    );
    assert!(!h.state().player.video_executor_ready(), "a poisoned executor is not ready");
    // the poison's words are the callback's message, never a Debug form
    match h.state().player.video_backend() {
        kt_engine::VideoBackendStatus::Poisoned { reason, .. } => {
            assert!(
                reason.contains("t5002") && reason.contains("the driver reset the device"),
                "the callback's message replaced the compose's words: {reason}"
            );
            assert!(!reason.contains("DeviceLost"), "never the Debug form: {reason}");
        }
        other => panic!("the backend should be poisoned: {other:?}"),
    }
}

/// Test t5110 (property-system): a project with bindings costs nothing at rest — the row
/// marks, the Bindings section and the door's menus ask no frame of their own (the
/// enumeration is built on press only).
#[test]
fn t5110_bindings_cost_nothing_at_rest() {
    crate::alone::own_process!();
    let mut h = rest_harness();
    {
        let app = h.state_mut();
        let mut p = app.model.project().clone();
        // the driven and the driver: the rest harness's project is empty
        if p.clips.iter().all(|c| c.id != kt_model::ClipId(1)) {
            let mut a0 = crate::layout_tests::sample_clip(kt_model::ClipId(1));
            a0.fx = vec![kt_model::FxInstance::blur(8)];
            a0.fx_bypass = vec![false];
            a0.fx_auto = vec![Vec::new()];
            p.clips.push(a0);
        }
        // the driver: a second event, as the two-slots fixture would have it
        if p.clips.iter().all(|c| c.id != kt_model::ClipId(2)) {
            let mut b = crate::layout_tests::sample_clip(kt_model::ClipId(2));
            b.start = kt_time::Tick(2 * 90_000);
            b.lane = 1;
            p.clips.push(b);
        }
        let a = p.clips.edit_where(|c| c.id == kt_model::ClipId(1)).unwrap();
        a.fx_auto[0].push(kt_model::ParamCurve {
            param: "radius_x".into(),
            keys: Vec::new(),
            source: kt_model::CurveSource::Link { path: "2/fx0/radius".into(), expr: None, stops: Vec::new() },
        });
        app.model = kt_model::TimelineModel::new(p);
    }
    // the effects window stands open: the marks and the section are on the screen. The
    // picker's misclick guard (800 ms, R.54) asks its one frame after the opening — the
    // wait is the guard's own, the rest that follows is the assertion's subject
    h.state_mut().open_fx_editor(kt_model::ClipId(1));
    for _ in 0..4 {
        h.step();
    }
    std::thread::sleep(crate::fx_thumbs::DECODE_GUARD + Duration::from_millis(200));
    for _ in 0..8 {
        h.step();
    }
    h.step();
    let d = next_repaint(&h);
    assert!(d > Duration::from_secs(3600), "a project with bindings asks for a frame at rest in {d:?}");
}

// ---- video-device-recovery (W2): the machine, the words, the button ----

/// A fake executor's passport for the recovery tests.
fn recovery_gpu_info(name: &str) -> kt_engine::GpuBackendInfo {
    kt_engine::GpuBackendInfo { name: name.into(), backend: "Test".into(), software: true, driver: String::new() }
}

/// The words of the place count the attempts (D7): "Restarting the video device: attempt n of 5".
fn restarting_words(n: u32) -> String {
    crate::tf!(crate::i18n::k::preview::RESTARTING, n, 5u32)
}

/// The restarting words stand in the preview's place.
fn restarting_stands(h: &Harness<'_, KtApp>, n: u32) -> bool {
    let words = restarting_words(n);
    crate::reach_tests::painted_texts(h)
        .iter()
        .any(|t| t.src == words && t.rect.intersects(h.state().preview_rect))
}

/// Step until the words stand (or [`restarting_stands`]'s n): the painted text is read from
/// the harness's frame output, which step_until's predicate (over the app) cannot reach —
/// step_until's own wait on the deadline, in place.
fn step_until_words(h: &mut Harness<'static, KtApp>, what: &str, n: u32) {
    let deadline = kt_time::test_deadline();
    while !restarting_stands(h, n) {
        assert!(std::time::Instant::now() < deadline, "{what}: never happened");
        h.step();
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// Walk the machine's attempts to giving up: each pause is backdated (the clock's shape is
/// t4667's business), no real second is slept through.
fn walk_to_given_up(h: &mut Harness<'static, KtApp>, what: &str) {
    let deadline = kt_time::test_deadline();
    while !h.state().video_recovery.given_up() {
        assert!(std::time::Instant::now() < deadline, "{what}: the machine never gave up");
        if matches!(h.state().video_recovery.state(), crate::app::video_recovery::State::Pause { .. }) {
            h.state_mut().video_recovery.backdate_pause(Duration::from_secs(10));
        }
        h.step();
    }
}

/// Test t4666 (video-device-recovery D2/D7, task 1.8): the machine rebuilds a lost executor —
/// the builder answers a lost executor twice, whole the third time — and the words of the place
/// count the attempts 1, 2, 3; the notice of the loss is said once and carries the restart
/// button; the picture stands again where the playhead stands and the project is as it was.
/// - **PATH** a picture stands → the device is lost → "Restarting the video device: attempt 1
///   of 5" → attempt 2 → attempt 3 → the picture stands again, the words are gone, one notice
#[test]
fn t4666_the_machine_rebuilds_a_lost_executor_and_the_words_count_the_attempts() {
    crate::alone::own_process!();
    crate::plugins::install();
    let Some(whole) = kt_gpu::offline_engine() else {
        assert!(std::env::var("KT_REQUIRE_GPU").as_deref() != Ok("1"), "KT_REQUIRE_GPU=1, but no video device: t4666's whole executor");
        eprintln!("skipped: no video device — t4666 (the machine rebuilds the executor) did not run");
        return;
    };
    let whole = whole as Arc<dyn kt_engine::VideoGpuExec>;
    let asked = Arc::new(std::sync::atomic::AtomicU32::new(0));
    let builder = {
        let (asked, whole) = (asked.clone(), whole.clone());
        let nth = std::sync::atomic::AtomicU32::new(0);
        Box::new(move || {
            asked.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            let n = nth.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            Some(if n < 2 {
                kt_engine::testkit::LostGpu::device_lost(recovery_gpu_info("lost")) as Arc<dyn kt_engine::VideoGpuExec>
            } else {
                whole.clone()
            })
        }) as Box<dyn FnMut() -> Option<Arc<dyn kt_engine::VideoGpuExec>> + Send>
    };
    let mut h = rest_harness();
    h.state_mut().set_video_builder_for_tests(builder);
    // a picture stands
    h.state_mut().player.set_video_gpu(Some(whole));
    crate::layout_tests::step_until(&mut h, "the picture before the loss", |a| a.preview_key.is_some_and(|k| k.2));
    // THE LOSS: a lost executor stands; its first compose poisons it and the machine runs
    h.state_mut().player.set_video_gpu(Some(kt_engine::testkit::LostGpu::device_lost(recovery_gpu_info("lost"))));
    h.state_mut().preview_key = None;
    step_until_words(&mut h, "the words of attempt 1", 1);
    let loss_notice = crate::tf!(crate::i18n::k::msg::VIDEO_FX_GPU_LOST, "the video device is lost");
    assert_eq!(h.state().notices.iter().filter(|n| n.text == loss_notice).count(), 1, "the loss is said once");
    assert!(
        h.state().notices.iter().any(|n| n.text == loss_notice && n.action == Some(crate::app::NoticeAction::RestartVideoDevice)),
        "the loss's notice carries the restart button"
    );
    assert!(asked.load(std::sync::atomic::Ordering::SeqCst) >= 1, "the first attempt began at once, without a click");
    // the attempt's executor is lost again: the pause of 1 s, then attempt 2
    crate::layout_tests::step_until(&mut h, "the pause after attempt 1", |a| {
        matches!(a.video_recovery.state(), crate::app::video_recovery::State::Pause { next: 2, .. })
    });
    h.state_mut().video_recovery.backdate_pause(Duration::from_secs(1));
    step_until_words(&mut h, "the words of attempt 2", 2);
    assert_eq!(asked.load(std::sync::atomic::Ordering::SeqCst), 2, "attempt 2 asked the builder once");
    // lost again: the pause of 2 s, then attempt 3 — the builder answers WHOLE
    crate::layout_tests::step_until(&mut h, "the pause after attempt 2", |a| {
        matches!(a.video_recovery.state(), crate::app::video_recovery::State::Pause { next: 3, .. })
    });
    h.state_mut().video_recovery.backdate_pause(Duration::from_secs(2));
    crate::layout_tests::step_until(&mut h, "attempt 3 asked the builder", |a| {
        a.video_recovery.attempt_words() == Some(3) && a.preview_key.is_some_and(|k| k.2)
    });
    h.step();
    h.step();
    // UP: the words are gone, the picture stands, no giving-up notice, the loss said once
    assert!(!restarting_stands(&h, 1) && !restarting_stands(&h, 2) && !restarting_stands(&h, 3), "the words of the attempts stayed after the machine came back");
    assert!(h.state().preview_key.is_some_and(|k| k.2), "the picture stands where the playhead stands");
    let given_up_notice = crate::tf!(crate::i18n::k::msg::VIDEO_FX_GIVEN_UP, "the video device is lost");
    assert_eq!(h.state().notices.iter().filter(|n| n.text == given_up_notice).count(), 0, "the machine came back: no words of giving up");
    assert_eq!(h.state().notices.iter().filter(|n| n.text == loss_notice).count(), 1, "the notice once per loss");
    assert!(!h.state().dirty_content, "the machine's run is not an edit of the project");
}

/// Test t4667 (video-device-recovery D2, task 1.9): the place's clock is the machine's —
/// the first attempt at once, then the pauses 1, 2, 4, 8 s (one `request_repaint_after` each,
/// no frame asked in a pause), after the fifth no clock at all, and the button pressed — the
/// first attempt at once again. The builder answers no device: every attempt fails.
/// - **PATH** the device is lost → attempt 1 at once, a 1 s pause → 2 s → 4 s → 8 s → the words
///   of giving up, no clock → the button pressed: attempt 1 again, at once
#[test]
fn t4667_the_place_s_clock_is_the_machine_s_pauses_and_the_button_s() {
    crate::alone::own_process!();
    crate::plugins::install();
    let mut h = rest_harness();
    h.state_mut().set_video_builder_for_tests(Box::new(|| None));
    // the loss: the machine runs attempt 1 in the frame that sees it
    h.state_mut().player.set_video_gpu(Some(kt_engine::testkit::LostGpu::device_lost(recovery_gpu_info("lost"))));
    h.state_mut().preview_key = None;
    step_until_words(&mut h, "the words of attempt 1", 1);
    // the pauses, each the place's ONE clock and no ask of a frame in it
    for (failed, next, pause) in [(1u32, 2u32, 1u64), (2, 3, 2), (3, 4, 4), (4, 5, 8)] {
        crate::layout_tests::step_until(&mut h, &format!("the pause after attempt {failed}"), |a| {
            matches!(a.video_recovery.state(), crate::app::video_recovery::State::Pause { next, .. } if *next == failed + 1)
        });
        // the notice's status line runs its own TTL (t1833; t4615's read): expired by hand,
        // so the pause's clock is read alone — the machine's ask, not the warn line's
        if let Some((_, at)) = h.state_mut().status.as_mut() {
            *at = std::time::Instant::now() - Duration::from_millis(STATUS_TTL_MS + 10);
        }
        h.step();
        let d = next_repaint(&h);
        assert!(
            d > Duration::from_millis(pause * 1000 - 200) && d <= Duration::from_secs(pause),
            "after attempt {failed} the place asks for a frame in {d:?}, not its pause of {pause} s"
        );
        assert!(h.state().preview_asked.is_none(), "a frame is asked in the pause after attempt {failed}");
        assert!(restarting_stands(&h, failed), "the words stopped counting the attempts at {failed}");
        let _ = next;
        h.state_mut().video_recovery.backdate_pause(Duration::from_secs(pause));
        h.step();
        if failed < 4 {
            step_until_words(&mut h, &format!("the words of attempt {next}"), next);
        }
    }
    // the fifth failed: the words of giving up, and NO clock — the machine never asks again
    walk_to_given_up(&mut h, "t4667's five attempts");
    let lost_words = crate::i18n::tr(crate::i18n::k::preview::DEVICE_LOST).to_string();
    {
        let deadline = kt_time::test_deadline();
        while !crate::reach_tests::painted_texts(&h).iter().any(|t| t.src == lost_words && t.rect.intersects(h.state().preview_rect)) {
            assert!(std::time::Instant::now() < deadline, "the words of giving up: never happened");
            h.step();
            std::thread::sleep(Duration::from_millis(5));
        }
    }
    assert!(h.state().video_recovery.given_up());
    // the given-up notice's status line runs its own TTL (t4615's read): past it, no clock
    if let Some((_, at)) = h.state_mut().status.as_mut() {
        *at = std::time::Instant::now() - Duration::from_millis(STATUS_TTL_MS + 10);
    }
    h.step();
    let d = next_repaint(&h);
    assert!(d >= Duration::from_secs(h.state().autosave_secs), "given up: the program asks for a frame in {d:?} — the machine's clock went");
    // THE BUTTON: pressed — the first attempt at once, the pauses anew
    let btn = crate::widgets::field_probe::rect_of("preview.restart").expect("the button under the words");
    crate::reach_tests::click_at(&mut h, btn.center());
    step_until_words(&mut h, "the words of attempt 1 after the press", 1);
    crate::layout_tests::step_until(&mut h, "the pause after the press's attempt 1", |a| {
        matches!(a.video_recovery.state(), crate::app::video_recovery::State::Pause { next: 2, .. })
    });
    // the click's own events may still be queued (a frame with queued input reports delay 0):
    // past them, the machine's re-armed remainder is on the books
    h.step();
    h.step();
    let d = next_repaint(&h);
    assert!(d > Duration::from_millis(800) && d <= Duration::from_secs(1), "the press's pause is the 1 s one: {d:?}");
}

/// Test t4668 (video-device-recovery D3, task 1.10): the button under the words and the button
/// in the notice are ONE body — a press on either asks the builder; disabled with its hint
/// while an attempt runs; Tab reaches it and Enter presses it.
/// - **PATH** the machine gave up → the notice's button pressed: the builder asked → the
///   attempt runs: the place's button greyed, its press asks nothing, its hover says why →
///   given up again → the place's button pressed: the builder asked → Tab until it holds the
///   focus, Enter presses it
#[test]
fn t4668_the_button_s_two_doors_are_one_body_and_tab_enter_reach_it() {
    use egui_kittest::kittest::Queryable;
    crate::alone::own_process!();
    crate::plugins::install();
    let asked = Arc::new(std::sync::atomic::AtomicU32::new(0));
    let builder = {
        let asked = asked.clone();
        Box::new(move || {
            asked.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            None
        }) as Box<dyn FnMut() -> Option<Arc<dyn kt_engine::VideoGpuExec>> + Send>
    };
    let mut h = rest_harness();
    h.state_mut().set_video_builder_for_tests(builder);
    h.state_mut().player.set_video_gpu(Some(kt_engine::testkit::LostGpu::device_lost(recovery_gpu_info("lost"))));
    h.state_mut().preview_key = None;
    walk_to_given_up(&mut h, "t4668's first run");
    let label = crate::i18n::tr(crate::i18n::k::preview::RESTART_DEVICE).to_string();
    // THE NOTICE'S DOOR: the bell open, the loss's notice carries the button — a press asks
    // the builder at once (one body)
    h.state_mut().notices_open = true;
    h.step();
    let notice_btn = crate::widgets::field_probe::rect_of("notices.restart_device").expect("the button in the loss's notice");
    crate::reach_tests::click_at(&mut h, notice_btn.center());
    crate::layout_tests::step_until(&mut h, "the attempt the notice's button began", |a| a.video_recovery.attempt_words() == Some(1));
    assert!(asked.load(std::sync::atomic::Ordering::SeqCst) >= 1, "the notice's button asked the builder");
    // WHILE AN ATTEMPT RUNS the place's button is disabled: its press asks nothing, its hover
    // says why (rule 10: the greyed control's hint is the one that says why it is greyed)
    crate::layout_tests::step_until(&mut h, "the pause after the notice's attempt", |a| {
        matches!(a.video_recovery.state(), crate::app::video_recovery::State::Pause { .. })
    });
    let btn = crate::widgets::field_probe::rect_of("preview.restart").expect("the button under the words");
    let before = asked.load(std::sync::atomic::Ordering::SeqCst);
    crate::reach_tests::click_at(&mut h, btn.center());
    h.step();
    h.step();
    assert_eq!(asked.load(std::sync::atomic::Ordering::SeqCst), before, "the disabled button's press asked the builder");
    h.hover_at(btn.center());
    h.step();
    h.step();
    // the hint is read from the SHOWN status line (the hover hint outranks the warn's line,
    // rule 10): the line the person sees at the bottom right
    let hint = crate::i18n::tr(crate::i18n::k::preview::RESTART_HINT).to_string();
    assert_eq!(h.state().status_line_shown.0, hint, "the disabled button's hover does not say why it is greyed");
    // given up again: the PLACE'S door — a press asks the builder (one body with the notice's)
    walk_to_given_up(&mut h, "t4668's second run");
    crate::reach_tests::click_at(&mut h, btn.center());
    crate::layout_tests::step_until(&mut h, "the attempt the place's button began", |a| a.video_recovery.attempt_words() == Some(1));
    assert!(asked.load(std::sync::atomic::Ordering::SeqCst) > before, "the place's button asked the builder");
    walk_to_given_up(&mut h, "t4668's third run");
    // THE KEYBOARD: Tab reaches the button, Enter presses it
    h.state_mut().notices_open = false;
    h.step();
    h.get_by_label(&label).focus();
    h.step();
    assert!(h.get_by_label(&label).is_focused(), "the keyboard's focus never took the restart button");
    let before = asked.load(std::sync::atomic::Ordering::SeqCst);
    h.key_press(egui::Key::Enter);
    h.step();
    h.step();
    assert!(asked.load(std::sync::atomic::Ordering::SeqCst) > before, "Enter on the focused button asked the builder");
}

/// Test t4669 (video-device-recovery D6/D2, task 1.11; found-defects 1207): a loss at REST —
/// the device's callback says its message, the wake asks the frame, the picture goes, the
/// words stand and the FIRST ATTEMPT begins, all without a click, an edit or a play.
/// - **PATH** a picture stands, the program rests → the device declares itself lost → the
///   words of attempt 1 stand and the builder was asked — the harness took no input at all
#[test]
fn t4669_a_loss_at_rest_begins_the_first_attempt_without_a_click() {
    crate::alone::own_process!();
    crate::plugins::install();
    let Some(whole) = kt_gpu::offline_engine() else {
        assert!(std::env::var("KT_REQUIRE_GPU").as_deref() != Ok("1"), "KT_REQUIRE_GPU=1, but no video device: t4669's standing picture");
        eprintln!("skipped: no video device — t4669 (a loss at rest) did not run");
        return;
    };
    let asked = Arc::new(std::sync::atomic::AtomicU32::new(0));
    let builder = {
        let asked = asked.clone();
        Box::new(move || {
            asked.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            Some(kt_engine::testkit::LostGpu::device_lost(recovery_gpu_info("lost")) as Arc<dyn kt_engine::VideoGpuExec>)
        }) as Box<dyn FnMut() -> Option<Arc<dyn kt_engine::VideoGpuExec>> + Send>
    };
    let mut h = rest_harness();
    h.state_mut().set_video_builder_for_tests(builder);
    // a picture stands, and the program rests: no frame is asked for an hour
    h.state_mut().player.set_video_gpu(Some(whole as Arc<dyn kt_engine::VideoGpuExec>));
    crate::layout_tests::step_until(&mut h, "the standing picture", |a| a.preview_key.is_some_and(|k| k.2));
    let d = next_repaint(&h);
    assert!(d >= Duration::from_secs(3600), "the program does not rest before the loss: {d:?}");
    // THE LOSS AT REST: the callback's message — in the live program the wake asks the frame
    // this runs on; here one step is that frame. No click, no edit, no play: no input at all
    kt_gpu::errors::note_lost_role(0xD003, kt_gpu::errors::role::PREVIEW, "t4669: the driver reset the device");
    h.step();
    assert!(
        matches!(h.state().player.video_backend(), kt_engine::VideoBackendStatus::Poisoned { .. }),
        "the loss at rest never reached the player without a click"
    );
    step_until_words(&mut h, "the words of attempt 1", 1);
    assert!(asked.load(std::sync::atomic::Ordering::SeqCst) >= 1, "the first attempt did not begin without a click");
    let loss_notice = crate::tf!(crate::i18n::k::msg::VIDEO_FX_GPU_LOST, "t4669: the driver reset the device");
    assert_eq!(h.state().notices.iter().filter(|n| n.text == loss_notice).count(), 1, "the loss at rest is said once");
}

/// Test t4670 (video-device-recovery D7, task 1.12): the notice and the Performance line name
/// the source — lost, refused, validation are three texts, and each is said once per loss.
/// No builder: the machine gives up at once (D8), so the given-up words carry the source too.
/// - **PATH** for each of the three sources: the device is lost → the notice's text names it →
///   the Performance line names it → eight frames more: still said once
#[test]
fn t4670_the_notice_and_the_performance_line_name_the_source() {
    crate::alone::own_process!();
    crate::plugins::install();
    let refused_text = "t4670: the mapping did not stand".to_string();
    let validation_text = "t4670: the frame broke a rule of the API".to_string();
    // (the source's words in the poison, the executor, the loss notice's key, the perf line's key)
    type SourceScene = (
        String,
        Box<dyn Fn() -> Arc<dyn kt_engine::VideoGpuExec>>,
        crate::i18n::Key,
        crate::i18n::Key,
    );
    let scenes: [SourceScene; 3] = [
        (
            "the video device is lost".into(),
            Box::new(|| kt_engine::testkit::LostGpu::device_lost(recovery_gpu_info("lost"))),
            crate::i18n::k::msg::VIDEO_FX_GPU_LOST,
            crate::i18n::k::perf::VIDEO_FX_LOST,
        ),
        (
            format!("the frame was refused (map): {refused_text}"),
            Box::new(move || kt_engine::testkit::LostGpu::refusing("map", refused_text.clone(), recovery_gpu_info("refused"))),
            crate::i18n::k::msg::VIDEO_FX_FRAME_REFUSED,
            crate::i18n::k::perf::VIDEO_FX_REFUSED,
        ),
        (
            format!("a rule of the API was broken by the frame: {validation_text}"),
            Box::new(move || kt_engine::testkit::LostGpu::invalid(validation_text.clone(), recovery_gpu_info("validation"))),
            crate::i18n::k::msg::VIDEO_FX_GPU_LOST,
            crate::i18n::k::perf::VIDEO_FX_LOST,
        ),
    ];
    for (source, make, loss_key, perf_key) in scenes {
        let mut h = rest_harness();
        h.state_mut().perf.diag_open = true;
        h.state_mut().player.set_video_gpu(Some(make()));
        h.state_mut().preview_key = None;
        crate::layout_tests::step_until(&mut h, "the machine answered the loss", |a| {
            matches!(a.player.video_backend(), kt_engine::VideoBackendStatus::Poisoned { .. })
                && a.video_recovery.given_up()
                && !a.notices.is_empty()
        });
        // the notice names the source in {0}, said once per loss
        let loss_text = crate::tf!(loss_key, source.clone());
        let seen: Vec<&str> = h.state().notices.iter().map(|n| n.text.as_str()).collect();
        assert_eq!(h.state().notices.iter().filter(|n| n.text == loss_text).count(), 1, "the notice of {source} is not said once: {seen:?}");
        // the given-up notice says the picture is off, the source in {0}, with the button
        let given_text = crate::tf!(crate::i18n::k::msg::VIDEO_FX_GIVEN_UP, source.clone());
        assert_eq!(h.state().notices.iter().filter(|n| n.text == given_text).count(), 1, "the given-up notice of {source}");
        assert!(
            h.state().notices.iter().any(|n| n.text == given_text && n.action == Some(crate::app::NoticeAction::RestartVideoDevice)),
            "the given-up notice carries the restart button"
        );
        // the Performance line names the source (the Diagnostics window is open)
        h.step();
        let win = egui::AreaState::load(&h.ctx, egui::Id::new("kt_diag"))
            .and_then(|a| a.rect().is_positive().then_some(a.rect()))
            .expect("the Diagnostics window is drawn");
        let perf_text = crate::tf!(perf_key, source.clone());
        assert!(
            crate::reach_tests::painted_texts(&h).iter().any(|t| t.src == perf_text && t.rect.intersects(win)),
            "the Performance line does not name the source of {source}"
        );
        // said once per loss: eight frames more change nothing
        for _ in 0..8 {
            h.step();
        }
        assert_eq!(h.state().notices.iter().filter(|n| n.text == loss_text).count(), 1, "the notice of {source} repeated");
    }
}

/// Test t4664 (video-device-recovery D5, task 1.6): the test's journal file holds ONE `GPU-LOSS`
/// record and one line per attempt after a loss in the harness; with no loss — no record. The
/// builder answers no device: the five attempts each leave their line, then the words of giving
/// up.
/// - **PATH** a loss in the harness → the journal holds one `GPU-LOSS` record and the attempts'
///   lines → a harness with no loss: no record
#[test]
fn t4664_the_journal_holds_one_gpu_loss_record_and_a_line_per_attempt() {
    // the journal file is the process's one set (kt-test-data-<pid>): another loss test's
    // records running beside this one would land in its delta (alone's own rule, as t4668-t4670)
    crate::alone::own_process!();
    // the journal file is the test's own data dir (kt-test-data-<pid>): the count before
    let path = crate::journal::path();
    let count_in = |needle: &str| {
        std::fs::read_to_string(&path)
            .map(|t| t.lines().filter(|l| l.contains(needle)).count())
            .unwrap_or(0)
    };
    let losses_before = count_in("GPU-LOSS");
    let restarts_before = count_in("GPU-RESTART attempt");
    let no_loss_harness = rest_harness();
    drop(no_loss_harness);
    assert_eq!(
        count_in("GPU-LOSS"),
        losses_before,
        "a harness with no loss wrote a GPU-LOSS record"
    );
    // THE LOSS: the builder answers no device — the five attempts each leave a line
    let mut h = rest_harness();
    h.state_mut().set_video_builder_for_tests(Box::new(|| None));
    h.state_mut().player.set_video_gpu(Some(kt_engine::testkit::LostGpu::device_lost(
        kt_engine::GpuBackendInfo { name: "lost".into(), backend: "Test".into(), software: true, driver: String::new() },
    )));
    h.state_mut().preview_key = None;
    crate::layout_tests::step_until(&mut h, "the machine gave up", |a| a.video_recovery.given_up());
    drop(h);
    let losses_after = count_in("GPU-LOSS");
    assert_eq!(
        losses_after,
        losses_before + 1,
        "the journal holds {} GPU-LOSS records, not exactly one for the loss",
        losses_after - losses_before
    );
    let restarts_after = count_in("GPU-RESTART attempt");
    assert!(
        restarts_after >= restarts_before + 5,
        "the journal holds {} attempt lines after the run, not the five attempts",
        restarts_after - restarts_before
    );
}
