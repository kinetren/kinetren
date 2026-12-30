//! loudness-norms in the interface: the target, the program stage, the report.

use crate::app::KtApp;
use crate::i18n::{Lang, k, tr};
use crate::layout_tests::harness_lang_dt;
use crate::reach_tests::click_at;
use eframe::egui;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use kt_model::*;
use kt_time::Tick;

const S: i64 = 90_000;

fn event(id: u64, lane: u32, start: i64, dur: i64, gain_db: f32) -> ClipEvent {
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
        link_group: None,
        kind: ClipKind::Audio,
        lane,
        start: Tick(start),
        duration: Tick(dur),
        source_in: Tick(0),
        media: MediaId(1),
        gain_db,
        reversed: false,
        fx: vec![],
        fx_bypass: vec![],
        fx_auto: vec![],
        opacity: 1.0,
        fx_off: false,
        fx_in: Vec::new(),
    }
}

/// Two dialogue lines of one track and a title-less edit: 4 s each, 8 dB apart.
fn scene() -> Harness<'static, KtApp> {
    let mut h = harness_lang_dt(Lang::En, Some(0.02));
    crate::layout_tests::edit_project(h.state_mut(), |p| {
        let mut m = MediaRef::new(MediaId(1), "synth:sine:1000");
        m.duration = Some(Tick(600 * S));
        p.media.push(m);
        p.ensure_tracks(LaneKind::Audio, 1);
        p.clips.push(event(1, 0, 0, 4 * S, -18.0));
        p.clips.push(event(2, 0, 5 * S, 4 * S, -10.0));
    });
    for _ in 0..3 {
        h.step();
    }
    h
}

fn press(h: &mut Harness<'static, KtApp>, probe: &str) {
    let r = crate::widgets::field_probe::rect_of(probe).unwrap_or_else(|| panic!("no “{probe}” on screen"));
    click_at(h, r.center());
    h.step();
    h.step();
}

fn shown(probe: &str) -> bool {
    crate::widgets::field_probe::rect_of(probe).is_some()
}

/// Until `ok`, and the frame that shows it.
fn until(h: &mut Harness<'static, KtApp>, what: &str, ok: impl Fn(&KtApp) -> bool) {
    crate::layout_tests::step_until(h, what, ok);
    h.step();
}

fn idle(app: &KtApp) -> bool {
    app.analysis.current().is_none() && app.analysis.queued() == 0
}

/// The row's probes of this frame only: an old frame's rectangle is no answer.
fn fresh(h: &mut Harness<'static, KtApp>) {
    crate::widgets::field_probe::clear_seen();
    h.step();
}

/// t3922: Streaming is set in Project settings → the program is matched from the row under the meters: the
/// stage has a gain, what was measured and reaches the target, and one Undo takes it away. (The owner's K5,
/// kkt-26.12.09 line 18: the "Match loudness…" window this test once matched the lines in is gone, with its
/// remembered pick, and neither the event's menu nor the track's offers it; the "Auto-level loudness" switch replaces
/// it, t4540–t4550.)
#[test]
fn t3922_the_target_and_the_program() {
    let mut h = scene();
    // no Match in the event's menu nor in the track's (K5): each menu is seen open, its Match items are not there
    let g = h.state().tl_geom.clone().unwrap();
    let y = g.lane_top(ClipKind::Audio, 0) + 20.0;
    for (at, guard, gone) in [
        (2 * S, "clip.menu.reset_gain", &["clip.menu.match", "clip.menu.clear_match"][..]),
        (11 * S, "track.menu.props", &["track.menu.match", "track.menu.match_track", "track.menu.clear_match"][..]),
    ] {
        crate::widgets::field_probe::clear_seen();
        crate::reach_tests::right_click(&mut h, egui::pos2(g.tick_to_x(at), y));
        assert!(shown(guard), "scene guard: the menu at {at} did not open");
        for probe in gone {
            assert!(!shown(probe), "“{probe}” is offered again");
        }
        h.key_press(egui::Key::Escape);
        h.step();
        h.step();
    }
    h.state_mut().open_project_settings();
    h.step();
    h.step();
    press(&mut h, "settings.loud");
    press(&mut h, "settings.loud.streaming");
    press(&mut h, "settings.apply");
    assert_eq!(h.state().model.doc().loudness, LoudnessTarget::of(LoudnessStandard::Streaming));

    press(&mut h, "program.row");
    assert!(h.state().program_win && shown("program.match"), "the row opens the stage's window");
    press(&mut h, "program.match");
    until(&mut h, "the program was never matched", idle);
    let g = h.state().model.doc().program.expect("the stage is there");
    let m = g.measured.expect("and what was measured");
    assert!((m.reached + 14.0).abs() < 0.1 && (m.lufs + m.gain_db - m.reached).abs() < 0.2, "{g:?}");
    until(&mut h, "the row never says the gain", |_| shown("program.gain"));
    assert!(h.query_by_label_contains("Measured:").is_some(), "the window names what was measured");
    h.state_mut().undo();
    h.step();
    assert_eq!(h.state().model.doc().program, None, "one Undo takes the stage away");
}

/// t3923: after the program is matched an event's level is raised: the row and the window say "changed
/// since measured" until it is matched again; a picture event says nothing.
#[test]
fn t3923_an_edit_marks_the_program_as_changed() {
    let mut h = scene();
    h.state_mut().match_program();
    until(&mut h, "the program was never matched", idle);
    assert!(h.state().model.doc().program.is_some());
    // the builder's count of what is heard lands in a later frame
    until(&mut h, "the builder never counted the sound", |a| a.player.built().sound.is_some());
    fresh(&mut h);
    assert!(shown("program.row") && !shown("program.changed"), "nothing changed yet");

    let mut title = event(9, 0, 0, S, 0.0);
    title.kind = ClipKind::Video;
    assert!(h.state_mut().apply(Command::AddClip(title)));
    let heard = h.state().model.doc().program.unwrap().measured.unwrap().sound;
    until(&mut h, "the builder is behind", |a| a.player.wait_built().sound == Some(heard));
    fresh(&mut h);
    assert!(!shown("program.changed"), "a picture is not heard");

    assert!(h.state_mut().apply(Command::SetGain { id: ClipId(1), gain_db: -6.0 }));
    until(&mut h, "the builder never saw the louder event", |a| a.player.wait_built().sound != Some(heard));
    fresh(&mut h);
    assert!(shown("program.changed"), "the row does not say the sound changed");
    h.state_mut().program_win = true;
    h.step();
    fresh(&mut h);
    assert!(shown("program.win_changed"), "the window does not say it");
    press(&mut h, "program.match");
    until(&mut h, "the program was never matched again", idle);
    let heard = h.state().model.doc().program.unwrap().measured.unwrap().sound;
    until(&mut h, "the builder is behind", |a| a.player.wait_built().sound == Some(heard));
    fresh(&mut h);
    assert!(!shown("program.changed"), "the mark goes when it is matched");
}

/// t4203 (background-during-play D3): the measuring job waits while the play is short of time (its pressure vote) and
/// goes on after it; a sound edited before it ends drops its result with a notice, and no gain is written; asked again
/// it lands. A play alone holds nothing (t4506): the test holds the job by the pressure itself, raised every frame —
/// a play alone let the job end before the edit when the machine was idle, and the old "the play holds it" was green
/// alone and red under load only by that race (found-defects 1032).
#[test]
fn t4203_the_job_yields_to_pressure_and_to_edits() {
    crate::alone::own_process!();
    let mut h = scene();
    let short = |h: &Harness<'static, KtApp>| h.state().player.shared.pressure.raise(kt_engine::player::press_sign::SKIP);
    h.state_mut().player.play();
    short(&h);
    h.step();
    h.state_mut().match_program();
    for _ in 0..40 {
        short(&h);
        h.step();
        std::thread::sleep(std::time::Duration::from_millis(5));
        assert!(!idle(h.state()) && h.state().model.doc().program.is_none(), "the job ran under the play's pressure");
    }
    assert!(h.state_mut().apply(Command::SetGain { id: ClipId(1), gain_db: -3.0 }));
    h.state_mut().player.pause();
    until(&mut h, "the job never went on after the play", idle);
    assert_eq!(h.state().model.doc().program, None, "a gain of another sound was written");
    let said = h.state().notices.iter().any(|n| n.text == tr(k::loudness::SOUND_CHANGED));
    assert!(said, "nothing says why");
    h.state_mut().match_program();
    until(&mut h, "the second job never ended", idle);
    assert!(h.state().model.doc().program.is_some(), "asked again it lands");
}

/// t4506 (program-loudness-levels D5 under background-during-play D3, the owner's H27 and H28): "Match the program"
/// shows its bar in the program window; a play alone does not hold it, and nothing says it waits; while the play is
/// short of time its pressure holds it and the window says so, and that playing it through measures it too; the
/// pressure gone, the waiting words go while the play goes on; a render holds it with its own reason.
/// - **PATH** click the readout → the Loudness panel → "Match the program" → a bar → Space: the bar moves on, and
///   "Playing it through to the end measures it too" stands under it → the play falls short of time: "Waiting while the
///   play needs the machine: it goes on after" on the bar → it keeps up again: the words go, the bar moves on → a
///   render runs: "Paused while the render runs"
#[test]
fn t4506_the_measuring_job_says_why_it_waits() {
    crate::alone::own_process!();
    let mut h = scene();
    let texts = |h: &Harness<'static, KtApp>| crate::reach_tests::painted_texts(h).into_iter().map(|t| t.src).collect::<Vec<_>>();
    let play = tr(k::win::ANALYSIS_PAUSED_PLAY);
    let pressed = |h: &Harness<'static, KtApp>| h.state().player.shared.pressure.is_up();
    let short = |h: &Harness<'static, KtApp>| h.state().player.shared.pressure.raise(kt_engine::player::press_sign::SKIP);
    press(&mut h, "program.row");
    assert!(h.state().program_win, "the readout opens the Loudness panel");
    // the play short of time from its first frame, so the job is held while the window is read
    h.state_mut().player.play();
    short(&h);
    h.step();
    press(&mut h, "program.match");
    for _ in 0..3 {
        short(&h);
        h.step();
    }
    assert!(shown("program.progress"), "the job has no bar");
    assert!(texts(&h).iter().any(|t| t.contains(play)), "under the play's pressure the bar does not say what holds it: {:?}", texts(&h));
    assert!(shown("program.play_measures"), "nothing says the play measures it too");
    // the pressure gone, the play alone holds nothing: the words go with it (said exactly while it is up — the
    // harness's own play may be short of time too)
    let deadline = kt_time::test_deadline();
    while pressed(&h) && !idle(h.state()) {
        h.step();
        assert!(std::time::Instant::now() < deadline, "the play's pressure never went down");
    }
    for _ in 0..3 {
        h.step();
        let up = pressed(&h);
        assert_eq!(h.state().analysis_held() == Some(k::win::ANALYSIS_PAUSED_PLAY), up && !idle(h.state()), "the hold is said {} the pressure", if up { "without" } else { "against" });
        assert!(up || !texts(&h).iter().any(|t| t.contains(play)), "the play alone is said to hold the job: {:?}", texts(&h));
    }
    h.state_mut().player.pause();
    until(&mut h, "the job never went on after the play", idle);
    fresh(&mut h);
    assert!(!shown("program.play_measures"), "the play line stays after the play");
    // a render holds a job with its own reason
    let (tx, rx) = std::sync::mpsc::channel::<()>();
    h.state_mut().analysis.request_with(crate::analysis::AnalysisKind::Program, 0, true, move |_ctl, send| {
        send.send(0.3);
        let _ = rx.recv_timeout(std::time::Duration::from_secs(60));
        Err("stopped by the test".into())
    });
    crate::layout_tests::scripted_render(h.state_mut());
    for _ in 0..4 {
        h.step();
    }
    let render = tr(k::win::ANALYSIS_PAUSED_RENDER);
    assert!(texts(&h).iter().any(|t| t.contains(render)), "the bar does not say the render holds it: {:?}", texts(&h));
    let _ = tx.send(());
    if let Some(j) = h.state_mut().render_job.as_mut() {
        j.job.cancel();
    }
}

/// t4510 (spec-features' B2 of program-loudness-levels, the owner's H27 "нет прогресс бара никакого", checklist 35):
/// while "Match the program" waits for the play, the analysis window SHOWS its bar and the line saying the play
/// measures it too — not a title and Cancel over a body fitted to nothing; the same when the window comes back from an
/// earlier, shorter opening.
/// - **PATH** Space → click the readout → "Match the program" while the play is short of time → the analysis window at
///   the bottom right: the bar "Waiting while the play needs the machine: it goes on after" and under it "Playing it
///   through to the end measures it too", then Cancel
#[test]
fn t4510_the_waiting_analysis_shows_its_bar_and_line() {
    crate::alone::own_process!();
    let mut h = scene();
    let seen = |probe: &str| crate::widgets::field_probe::rect_of(probe).map_or(0.0, |r| r.height().max(0.0));
    // an earlier opening with the bar alone: the window keeps its size, and does not refit when the line comes
    let (tx, rx) = std::sync::mpsc::channel::<()>();
    h.state_mut().analysis.request_with(crate::analysis::AnalysisKind::Program, 0, true, move |_ctl, send| {
        send.send(0.2);
        let _ = rx.recv_timeout(std::time::Duration::from_secs(60));
        Err("stopped by the test".into())
    });
    for _ in 0..4 {
        h.step();
    }
    fresh(&mut h);
    assert!(seen("analysis.bar") > 10.0, "the analysis window's bar is not seen");
    let _ = tx.send(());
    until(&mut h, "the first job never ended", idle);
    h.state_mut().analysis.open = false;
    h.step();
    press(&mut h, "program.row");
    // the play's pressure holds the job while the window is read (a play alone holds nothing since
    // background-during-play: the job could end before the read)
    let short = |h: &Harness<'static, KtApp>| h.state().player.shared.pressure.raise(kt_engine::player::press_sign::SKIP);
    h.state_mut().player.play();
    short(&h);
    h.step();
    press(&mut h, "program.match");
    for _ in 0..4 {
        short(&h);
        h.step();
    }
    short(&h);
    fresh(&mut h);
    assert!(h.state().analysis.open, "the analysis window did not open");
    assert!(seen("analysis.bar") > 10.0, "waiting for the play, the analysis window's bar is not seen");
    assert!(
        seen("analysis.play_measures") > 6.0,
        "waiting for the play, the line under the bar is not seen: {:?}, bar {:?}",
        crate::widgets::field_probe::rect_of("analysis.play_measures"),
        crate::widgets::field_probe::rect_of("analysis.bar")
    );
    h.state_mut().player.pause();
    until(&mut h, "the job never went on after the play", idle);
}

/// t4507 (program-loudness-levels D1, rest-costs-nothing): after a play the readout under the meters holds what the
/// program output measured; paused, with the pointer moving over the meters, the meter publishes nothing, the readout
/// asks for no frame, and its value stays.
/// - **PATH** Space, a few seconds → Space: the readout under the meters keeps "−x LUFS · −y dBTP" → move the mouse over
///   the meters: nothing else moves
#[test]
fn t4507_the_readout_costs_nothing_at_rest() {
    crate::alone::own_process!();
    let mut h = scene();
    let deadline = kt_time::test_deadline();
    let notices = h.state().notices.len();
    // the device's own notice: `warn`'s, whose text begins with the catalog's words of AUDIO_DEVICE — what follows them is
    // the device's error; a notice of another kind in these steps ends nothing (the review's A2 of found-defects 1204)
    let device_words = tr(k::msg::AUDIO_DEVICE).split("{0}").next().unwrap_or_default().to_string();
    h.state_mut().player.play();
    for _ in 0..10 {
        h.step();
    }
    // The Play's device is opened on the audio thread (kept-mix-settle D5) and answers in its own time: with a device it
    // opens; without one — under wine — its failure comes back some tens of milliseconds later and goes to the bell, and
    // that warning's line asks for the status line's end in 6 s (found-defects 1204). Read after the pause, the answer
    // landed in the hover below, and the rest was never there. It is waited for while the play still asks for the
    // device; bounded by the deadline, never by a count of steps (t1671).
    until(&mut h, "the Play's device never answered", |app: &KtApp| {
        app.audio.as_ref().is_some_and(|a| a.ctl().open.load(std::sync::atomic::Ordering::Acquire))
            || app.notices.iter().skip(notices).any(|n| {
                n.severity == crate::app::Severity::Warn && n.text.starts_with(&device_words)
            })
    });
    // what a play of the program measured (the harness's play measures nothing here, with a sound device or without:
    // t4500 holds the engine's path)
    let r = kt_fx::audio::loudness::LiveReading {
        momentary: Some(-15.0),
        short_term: Some(-15.5),
        integrated: Some(-16.2),
        lra: 3.0,
        dbtp: -1.3,
        frames: 5 * 48_000,
    };
    // the play's measure is in when the pause comes; its record counts -1 frames: the meter's own count never is below
    // zero
    let put_in = |h: &Harness<'static, KtApp>| {
        h.state().player.live.publish_for_tests(kt_engine::program::LiveState {
            post: r,
            pre: r,
            record: kt_engine::program::PlayRecord { frames: -1, ..Default::default() },
            ..Default::default()
        });
    };
    put_in(&h);
    h.state_mut().player.pause();
    // the warning's line ends by the wall clock in STATUS_TTL_MS: aged past its end here, as t4615 ages it — the rest
    // read below is the readout's, not the line's
    if let Some((_, at)) = h.state_mut().status.as_mut() {
        *at = std::time::Instant::now()
            - std::time::Duration::from_millis(crate::app::STATUS_TTL_MS + 20);
    }
    // the pause settles before the rest is read: a device's callback in flight at the pause still hands out its block
    // and the playhead takes it (the frame of that moment is composed), and the render thread makes its two timed passes
    // before it parks (PAUSE_TAIL_PASSES) — the rest read below is the readout's, not the pause's
    match kt_time::rest::reached_by(deadline, |name| name == "audio-render") {
        Ok(_) => {}
        Err(busy) => {
            panic!("the render thread never parked after the pause: {}", kt_time::rest::said(&busy))
        }
    }
    until(&mut h, "the pause's last frame never came out", |app: &KtApp| {
        app.preview_current || !app.player.video_executor_ready()
    });
    // The pause kept the play's measure. A pass of the play that ended after the reading was put in publishes the
    // meter's own step, with the meter's record: then the reading is put in again, with nothing in flight.
    let (kept, measure) = {
        let live = h.state().player.live.read();
        (live.record.frames < 0, live.post)
    };
    if kept {
        assert_eq!(measure, r, "the pause did not keep the play's measure");
    } else {
        eprintln!(
            "t4507: the meter published after the reading was put in; the reading is put in again, with nothing in flight"
        );
        put_in(&h);
    }
    let next = |h: &Harness<'static, KtApp>| h.output().viewport_output[&egui::ViewportId::ROOT].repaint_delay;
    while next(&h) < std::time::Duration::from_secs(3600) {
        assert!(std::time::Instant::now() < deadline, "the paused program never came to rest");
        h.step();
    }
    fresh(&mut h);
    assert!(shown("program.readout"), "the readout does not hold the play's measure");
    let said = format!("{}\n{}", crate::tf!(k::loudness::READOUT, "-16.2"), crate::tf!(k::loudness::READOUT_TP, "-1.3"));
    assert!(crate::reach_tests::painted_texts(&h).iter().any(|t| t.src == said), "the readout does not read “{said}”");
    let (held, seq) = (h.state().player.live.read().post, h.state().player.live.read().seq);
    let meters = crate::widgets::field_probe::rect_of("program.row").expect("the readout");
    let composites = h.state().composites;
    for i in 0..30 {
        h.input_mut().events.push(egui::Event::PointerMoved(meters.center() - egui::vec2(0.0, 40.0 + i as f32)));
        h.step();
    }
    // the moves were input: the frame after the last one settles its hint (egui), then nothing asks for another
    h.step();
    h.step();
    assert!(next(&h) > std::time::Duration::from_secs(3600), "after a hover over the meters the program asks for a frame in {:?}", next(&h));
    assert_eq!(h.state().composites, composites, "a hover over the meters recomposed the preview");
    std::thread::sleep(std::time::Duration::from_millis(300));
    assert_eq!(h.state().player.live.read().seq, seq, "the meter published at rest");
    assert_eq!(h.state().player.live.read().post, held, "the readout's value moved at rest");
}

/// t4508 (program-loudness-levels D4, D6, D8): the readout opens the Loudness panel; a clean play of the project lands
/// the program stage with what it measured; the render's settings take "the project's target" and the finished render
/// says what its normalization did. (The owner's K5, kkt-26.12.09 line 18: the track row's Match… this test once
/// matched a track with is gone; the "Auto-level loudness" switch replaces it, t4540–t4550, and 5.4 rewrites this path
/// with it.)
/// - **PATH** click the readout → the Loudness panel → play the project through → "Use the measurement of this play" →
///   Program stage: the gain and "Measured" → File › Render… → Sound → Normalize: "The project's target" → the render's
///   result reads "Normalized: …"
/// t4508 (ui-reach "Measure, match a track, use a play, render normalized", the revision of
/// 2026-12-09): the track's aim is set to Music, the switch levels the events (the chips read the
/// aim), a clean play of the project lands the program stage by "Use the measurement of this play",
/// and the render normalizes itself to the project's target without changing the project.
/// - **PATH** the readout → Tracks: the Music row's aim "Music (−8)" → check "Auto-level loudness" →
///   the events' chips "≈−22" → the play from the start to the end → "Use the measurement of this
///   play" → Render… → Sound → Normalize: "Project target (−14 LUFS)" → the report names its gain
#[test]
fn t4508_measure_use_a_play_render_normalized() {
    crate::alone::own_process!();
    let mut h = scene();
    crate::layout_tests::edit_project(h.state_mut(), |p| {
        p.loudness = LoudnessTarget::of(LoudnessStandard::Streaming);
    });
    h.step();
    h.step();
    press(&mut h, "program.row");
    assert!(shown("loud.live"), "the readout does not open the Loudness panel");
    // the track's aim is Music (−8) and the switch levels the events first (the revision of
    // 2026-12-09): the chips read the aim the program levelled them to
    crate::layout_tests::pick_combo(&mut h, "Dialogue", &crate::tf!(k::loudness::AIM_MUSIC));
    assert!(h.state().model.doc().levels.iter().any(|l| l.aim_lu == -8.0), "the aim landed");
    press(&mut h, "loud.auto_level");
    until(&mut h, "the leveling job never finished", idle);
    h.step();
    h.step();
    assert!(shown("tl.level.chip.1"), "the leveled event shows its aim chip");
    // a clean play of the whole project (the harness has no sound device: the record the render thread publishes)
    let end = kt_engine::export::project_range(h.state().model.doc()).to_audio_frames();
    let r = kt_fx::audio::loudness::LiveReading { integrated: Some(-20.0), dbtp: -12.0, frames: end as u64, ..Default::default() };
    let record = kt_engine::program::PlayRecord { fed: true, start: 0, frames: end, end, ..Default::default() };
    h.state().player.live.publish_for_tests(kt_engine::program::LiveState { post: r, pre: r, record, seq: 0 });
    let plays = h.state().player.shared.plays.load(std::sync::atomic::Ordering::Acquire);
    let heard = kt_engine::program::sound(h.state().model.doc());
    h.state_mut().loud.play_sound = Some((plays, heard));
    fresh(&mut h);
    press(&mut h, "loud.use_play");
    let g = h.state().model.doc().program.expect("the play landed the stage");
    let m = g.measured.expect("with what it measured");
    assert!(
        (m.lufs + 20.0).abs() < 1e-9 && (m.gain_db - 6.0).abs() < 0.01 && g.trim_db == 0.0,
        "the play's −20 to the Streaming target −14: {g:?}"
    );
    // the render's settings: Normalize → the project's target
    h.state_mut().program_win = false;
    crate::layout_tests::render_settings_scene(&mut h);
    // the window fits its content for its first frames: the combo stands still after them
    for _ in 0..4 {
        h.step();
    }
    let item = crate::tf!(k::render::NORMALIZE_PROJECT, "-14.0", "-1.0");
    crate::layout_tests::pick_combo(&mut h, tr(k::render::NORMALIZE_OFF), &item);
    assert_eq!(h.state().render_setup.normalize_to, Some(kt_engine::export::NormalizeTo::Project));
    assert_eq!(h.state().render_setup.options().normalize_to, Some(kt_engine::export::NormalizeTo::Project), "the setting does not reach the export");
    h.state_mut().render_setup.open = false;
    crate::layout_tests::scripted_render(h.state_mut());
    h.step();
    let stats = kt_engine::export::ExportStats {
        normalized: Some(kt_engine::export::NormalizeReport {
            step: kt_engine::export::NormalizeStep { gain_db: 2.4, target: -23.0, ceiling_dbtp: -1.0 },
            took_lu: 0.3,
        }),
        ..Default::default()
    };
    h.state_mut().render_job.as_mut().unwrap().result = Some(Ok(stats));
    for _ in 0..3 {
        h.step();
    }
    assert!(shown("render.normalized"), "the render's result does not say its normalization");
    if let Some(j) = h.state_mut().render_job.as_mut() {
        j.job.cancel();
    }
}

/// t4511 (UI checklist 7; spec-features' advisory on 1c2a2559: the analysis bar's text was cut mid-word at 260 points):
/// what holds an analysis stands under its bar, wrapped and whole; a progress bar's own text (the FFmpeg download, the
/// render's measuring) is one row within the bar, cut with an ellipsis, in every language.
/// - **PATH** Space → click the readout → "Match the program" while the play is short of time → the analysis window:
///   "0%" on the bar, "Waiting while the play needs the machine: it goes on after" wrapped under it, whole
#[test]
fn t4511_a_bar_text_fits_its_bar() {
    let ctx = egui::Context::default();
    let mut checked = 0;
    ctx.run_ui(egui::RawInput::default(), |ui| {
        for lang in crate::i18n::Lang::ALL {
            crate::i18n::set_lang(lang);
            let text = crate::tf!(k::render::MEASURING, 40);
            for w in [120.0f32, 200.0, 260.0] {
                let egui::WidgetText::Galley(g) = crate::widgets::bar_text(ui, &text, w) else {
                    panic!("the bar's text is not laid out")
                };
                assert_eq!(g.rows.len(), 1, "{lang:?} at {w}: the bar's text takes {} rows", g.rows.len());
                assert!(g.size().x <= w, "{lang:?} at {w}: the bar's text is {} wide", g.size().x);
                checked += 1;
            }
        }
        crate::i18n::set_lang(crate::i18n::Lang::En);
    })
    .textures_delta
    .clear();
    assert!(checked >= 15);
}

// ---- program-loudness-levels 5.4 (D12–D14, ui-reach) -------------------------------------------

/// t4548 (ui-reach "A leveled event shows both parts of its level"): the switch levels everything,
/// the count reads everything is leveled, the chips show the aim, the person drags one level line
/// up 2 dB — only his part moves, the chip shows the correction, the hover names both parts — and
/// "Remove my correction" puts his part back to 0 with the computed part never moving.
/// - **PATH** click the readout → the panel shows "Auto-level loudness" unchecked and "Level again"
///   greyed → check the switch → the bar runs → the count reads "everything is leveled" and the
///   events show "≈−14" → drag one event's level line up → its chip reads "≈−14 +2" → hover it →
///   the hover names both parts → right-click it → "Remove my correction" → the line goes back to
///   its tick and the chip to "≈−14"
#[test]
fn t4548_correct_a_leveled_event_and_see_both_parts() {
    crate::alone::own_process!();
    let mut h = scene();
    crate::layout_tests::edit_project(h.state_mut(), |p| {
        p.loudness = LoudnessTarget::of(LoudnessStandard::Streaming);
    });
    h.step();
    h.step();
    press(&mut h, "program.row");
    assert!(shown("loud.auto_level"), "the switch is at the panel's top");
    assert!(shown("loud.level_again.off"), "“Level again” is greyed with its reason while the switch is off");
    press(&mut h, "loud.auto_level");
    until(&mut h, "the leveling job never finished", idle);
    h.step();
    h.step();
    let (auto, levels) = {
        let d = h.state().model.doc().clone();
        (d.auto_level, d.levels.clone())
    };
    assert!(auto && levels.len() == 2, "both events leveled: auto {auto}, {} entries", levels.len());
    // the count reads "everything is leveled" beside the switch
    fresh(&mut h);
    let done = crate::tf!(k::loudness::COUNT_DONE);
    assert!(
        crate::reach_tests::painted_texts(&h).iter().any(|t| t.src.contains(&done)),
        "the count does not read “{done}”"
    );
    // the chips of the leveled events
    assert!(shown("tl.level.chip.1") && shown("tl.level.chip.2"), "the chips of both leveled events");
    // the person drags event 1's level line up 2 dB: only his part moves
    let person_before = h.state().model.doc().clips.iter().find(|c| c.id == ClipId(1)).unwrap().gain_db;
    let computed_before = levels
        .iter()
        .find(|l| matches!(l.target, kt_model::LevelTarget::Clip(c) if c == ClipId(1)))
        .unwrap()
        .computed
        .unwrap()
        .db;
    let heard = person_before + computed_before as f32;
    let g = h.state().tl_geom.clone().expect("the timeline's geometry");
    let top = g.lane_top(ClipKind::Audio, 0);
    let lane_h = g.lane_h_of(ClipKind::Audio, 0);
    let x = g.tick_to_x(2 * S);
    let y0 = crate::timeline::level_y(crate::timeline::gain_to_level(heard), top, lane_h);
    h.hover_at(egui::pos2(x, y0));
    h.step();
    h.drag_at(egui::pos2(x, y0));
    h.step();
    // the drag pulls past the event's rail: at −26 dB the fader law's travel for a couple of dB is
    // under egui's drag threshold, so the pointer goes to the line's top — his part lands at the
    // rail (+6.02), the computed part below it never moving (D14's "held" at the rail)
    let y1 = crate::timeline::level_y(crate::timeline::gain_to_level(heard + 30.0), top, lane_h);
    h.hover_at(egui::pos2(x, y1));
    h.step();
    h.drop_at(egui::pos2(x, y1));
    h.step();
    h.step();
    let person_after = h.state().model.doc().clips.iter().find(|c| c.id == ClipId(1)).unwrap().gain_db;
    assert!(
        person_after - person_before > 20.0 && (person_after - kt_model::EVENT_GAIN_TOP_DB as f32).abs() < 0.2,
        "the drag lifted his part to the rail: {person_before} → {person_after}"
    );
    let computed_after = h
        .state()
        .model
        .doc()
        .levels
        .iter()
        .find(|l| matches!(l.target, kt_model::LevelTarget::Clip(c) if c == ClipId(1)))
        .unwrap()
        .computed
        .unwrap()
        .db;
    assert_eq!(computed_after, computed_before, "the computed part never moved");
    // the hover names both parts and their sum: the pointer rests on the chip's cube
    let cube = crate::widgets::field_probe::rect_of("tl.level.chip.1").expect("the chip's cube");
    h.hover_at(cube.center());
    // egui's tooltip stands up after its own delay: the steps walk it through
    for _ in 0..30 {
        h.step();
    }
    let hover = crate::tf!(
        k::loudness::CHIP_HOVER,
        format!("{:+.1}", computed_before),
        format!("{:+.1}", person_after as f64),
        format!("{:+.1}", computed_before + person_after as f64)
    );
    let _ = &hover;
    assert!(
        crate::reach_tests::painted_texts(&h).iter().any(|t| t.src.contains(&hover)),
        "the hover does not read “{hover}”"
    );
    // right-click the event: "Remove my correction" puts his part back to 0
    crate::reach_tests::right_click(&mut h, egui::pos2(x, top + lane_h / 2.0));
    assert!(shown("clip.menu.remove_correction"), "the menu does not offer the removal");
    press(&mut h, "clip.menu.remove_correction");
    let person_back = h.state().model.doc().clips.iter().find(|c| c.id == ClipId(1)).unwrap().gain_db;
    assert!(person_back.abs() < 1e-6, "his part went to 0: {person_back}");
    let computed_back = h
        .state()
        .model
        .doc()
        .levels
        .iter()
        .find(|l| matches!(l.target, kt_model::LevelTarget::Clip(c) if c == ClipId(1)))
        .unwrap()
        .computed
        .unwrap()
        .db;
    assert_eq!(computed_back, computed_before, "the computed part never moved");
}

/// t4549 (ui-reach "The panel's count costs nothing at rest"; the owner's rule of 2026-11-07): the
/// leveled project paused, the Loudness panel open — the mouse moves over the panel and over the
/// timeline and nothing asks for a repaint of its own and no picture work runs.
/// - **PATH** level the project → pause → the panel reads "everything is leveled" → move the mouse
///   over the panel and the timeline → nothing on screen changes but the hover
#[test]
fn t4549_the_panel_count_costs_nothing_at_rest() {
    crate::alone::own_process!();
    let mut h = scene();
    crate::layout_tests::edit_project(h.state_mut(), |p| {
        p.loudness = LoudnessTarget::of(LoudnessStandard::Streaming);
    });
    h.step();
    h.step();
    press(&mut h, "program.row");
    press(&mut h, "loud.auto_level");
    until(&mut h, "the leveling job never finished", idle);
    h.step();
    h.step();
    let deadline = kt_time::test_deadline();
    let next = |h: &Harness<'static, KtApp>| h.output().viewport_output[&egui::ViewportId::ROOT].repaint_delay;
    // The leveled project's rest: the landing dirtied the content, so the floor is the project's
    // own autosave tick (~30 s) — nothing SMALLER asks: no meter, no count recompute, no chips, no
    // analysis, no leveling bar (the count and the chips are laid out once per model revision).
    while next(&h) < std::time::Duration::from_secs(25) {
        assert!(std::time::Instant::now() < deadline, "the leveled program never came to rest");
        h.step();
    }
    fresh(&mut h);
    assert!(shown("loud.count"), "the count is not on the open panel");
    let composites = h.state().composites;
    let rev = h.state().model_rev;
    let rect = crate::widgets::field_probe::rect_of("loud.count").expect("the count");
    for i in 0..30 {
        h.input_mut().events.push(egui::Event::PointerMoved(
            rect.center() + egui::vec2((i % 7) as f32 - 3.0, (i % 5) as f32 - 2.0),
        ));
        h.step();
    }
    // over the timeline too (the chips' row): the same rest
    let g = h.state().tl_geom.clone().expect("the geometry");
    for i in 0..20 {
        h.input_mut().events.push(egui::Event::PointerMoved(egui::pos2(
            g.tick_to_x(2 * S + i as i64 * 90_000),
            g.lane_top(ClipKind::Audio, 0) + 14.0,
        )));
        h.step();
    }
    h.step();
    h.step();
    assert_eq!(h.state().composites, composites, "no picture work at rest");
    assert_eq!(h.state().model_rev, rev, "the count and the chips re-laid themselves for nothing");
    while next(&h) < std::time::Duration::from_secs(25) {
        assert!(std::time::Instant::now() < deadline, "the rest never returned after the moves");
        h.step();
    }
}
