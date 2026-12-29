//! ui-frame-cost (kkt-26.11.07b item 1): a UI frame costs what is visible, not the project. On the
//! owner's 1974 events a pointer over a still preview took a quarter of the processor: the media bin
//! copied the whole project several times a frame, the timeline built every event's speed map for a
//! hatching it then culled, and the waveform laid the speed curve out again for each pixel column.
//! The numbers on his project and on the heavy showcase are the live scenario `ui_frame`.

use crate::app::KtApp;
use crate::frame_cost::{thread_ns, visits};
use crate::layout_tests::harness_lang_dt;
use eframe::egui;
use egui_kittest::Harness;
use kt_model::*;
use kt_time::Tick;

/// Where the view ends: the scene's view starts at 0 with 1000 ticks a point.
const OFF_VIEW: i64 = 20_000_000;

fn event(id: u64, kind: ClipKind, lane: u32, start: i64, media: u64) -> ClipEvent {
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
        kind,
        lane,
        start: Tick(start),
        duration: Tick(50_000),
        source_in: Tick(0),
        media: MediaId(media),
        gain_db: 0.0,
        reversed: false,
        // a speed map on every event: what the waveform and the tail past the material ask
        fx: vec![FxInstance::slowed_reverb(0.5, 0.0, 85.0)],
        fx_bypass: vec![],
        fx_auto: vec![],
        opacity: 1.0,
        fx_off: false,
        fx_in: Vec::new(),
    }
}

/// Three events in view on each of two rows, and `off` more past the view's right edge; the bin
/// holds `files` files, 30 of them already more than its column shows. Every file is shorter than
/// its events: each event has a tail past its material.
fn scene(off: usize, files: usize) -> Harness<'static, KtApp> {
    let mut h = harness_lang_dt(crate::i18n::Lang::En, Some(0.02));
    {
        let app = h.state_mut();
        let mut p = app.model.project().clone();
        for m in 0..files {
            let mut r = MediaRef::new(MediaId(m as u64 + 1), format!("synth:{}", m + 1));
            r.duration = Some(Tick(10_000));
            p.media.push(r);
        }
        let mut id = 0;
        for (i, start) in [0i64, 100_000, 200_000].into_iter().enumerate() {
            for kind in [ClipKind::Video, ClipKind::Audio] {
                id += 1;
                p.clips.push(event(id, kind, 0, start, 1 + (i % files) as u64));
            }
        }
        for i in 0..off {
            id += 1;
            let kind = if i % 2 == 0 { ClipKind::Video } else { ClipKind::Audio };
            p.clips.push(event(id, kind, 0, OFF_VIEW + (i as i64 / 2) * 60_000, 1 + (i % files) as u64));
        }
        app.model = TimelineModel::new(p);
        app.model_rev += 1;
        app.view_start = 0.0;
        app.ticks_per_px = 1000.0;
        app.player.seek(Tick(0));
    }
    // the caches of the new state are built here, once
    for _ in 0..4 {
        h.step();
    }
    h
}

/// A frame that is not a hover: it lays the events out again, as playback does.
fn full_frame(h: &mut Harness<'_, KtApp>) {
    h.input_mut().events.push(egui::Event::Key {
        key: egui::Key::F20,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Default::default(),
    });
    h.step();
}

/// Ten frames' processor time of each scene, the cheapest of seven rounds, the scenes' rounds
/// INTERLEAVED (test-hygiene, found-defects 126). Measured one scene after the other, the two
/// numbers came from different moments of a loaded machine: at load ~60 t1914 read 8.5 ms against
/// 4.2 ms on correct code. Taken in turns, each scene's quietest round meets the other's.
fn frame_costs(scenes: &mut [&mut Harness<'_, KtApp>]) -> Vec<u64> {
    let mut best = vec![u64::MAX; scenes.len()];
    for _ in 0..7 {
        for (h, b) in scenes.iter_mut().zip(best.iter_mut()) {
            let t0 = thread_ns();
            for _ in 0..10 {
                full_frame(h);
            }
            *b = (*b).min(thread_ns() - t0);
        }
    }
    best
}

fn visits_per_frame(h: &mut Harness<'_, KtApp>) -> u64 {
    let v0 = visits();
    for _ in 0..8 {
        full_frame(h);
    }
    (visits() - v0) / 8
}

/// Test t1912: events, files and their tails outside the view add no drawing work to a frame.
/// Before the change the bin painted every card of its scroll, and the hatching of a tail past the
/// material built the speed map of every event of the project.
#[test]
fn t1912_what_is_outside_the_view_adds_no_work_to_a_frame() {
    crate::alone::own_process!();
    let mut small = scene(0, 30);
    let mut big = scene(2000, 30);
    let mut files = scene(0, 300);
    let (a, b, c) = (visits_per_frame(&mut small), visits_per_frame(&mut big), visits_per_frame(&mut files));
    assert!(a >= 6, "the scene's own events were not drawn: {a} visits a frame");
    assert_eq!(a, b, "2000 events outside the view changed a frame's work");
    assert_eq!(a, c, "270 files below the bin's fold changed a frame's work");
    // the tails: the facts of the state hold every one, the frame draws those in view
    let events = big.state_mut().tl_facts();
    assert_eq!(events.tails.iter().flatten().count(), 2006, "every event is longer than its file");
    // the index answers the view with the view's events, and the hidden ones from their own place
    assert_eq!(events.hits(0, 300_000).count(), 6);
    assert_eq!(events.hits(OFF_VIEW, OFF_VIEW + 1).count(), 2);
}

/// Test t1913: a frame's processor time does not grow with the events outside the view, nor with
/// the files below the bin's fold. The time
/// is the test thread's own (`frame_cost::thread_ns`): a busy machine slows the frame but does not
/// charge it, and the bound is a ratio of two runs of this one thread. On the code before the
/// change the frame with 20000 hidden events cost several times the small one (a project copy per
/// bin question, a speed map per event for the tails).
///
/// The scenes are large enough for the effect to dominate the noise (found-defects 176): a thread's own
/// time is charged for the caches and the core's other thread a loaded machine takes, ×1.9 at load ~300.
/// The bounds stand past it and are still the stricter ones per event (1.8 ns against 4.5 of the
/// former 20000 under ×1.5) and per file (180 ns against 250 of the former 1000).
#[test]
fn t1913_a_frames_processor_time_does_not_follow_the_project() {
    crate::alone::own_process!();
    let mut small = scene(0, 30);
    let mut big = scene(200_000, 30);
    let mut files = scene(0, 4000);
    let costs = frame_costs(&mut [&mut small, &mut big, &mut files]);
    let (a, b, c) = (costs[0], costs[1], costs[2]);
    assert!(
        (b as f64) < (a as f64) * 3.0,
        "ten frames cost {:.1} ms with 200000 events outside the view against {:.1} ms without",
        b as f64 / 1e6,
        a as f64 / 1e6
    );
    // the bin's cards below the fold keep their rectangles (the selection band and the group
    // frames need them), and that arithmetic is all they cost
    assert!(
        (c as f64) < (a as f64) * 5.0,
        "ten frames cost {:.1} ms with 4000 files in the bin against {:.1} ms with 30",
        c as f64 / 1e6,
        a as f64 / 1e6
    );
}

/// Test t1914: an open window's frame does not grow with the project either. The effects window
/// copied the whole document three times a frame, the transition, camera, composition, render,
/// project settings and published-parameters windows once or twice each; on the owner's project
/// with the effects window open a frame cost 280 ms of the UI thread (with a value clamped every
/// frame into a false edit, which `input-without-work` removed).
#[test]
fn t1914_an_open_window_does_not_follow_the_project() {
    let open = |h: &mut Harness<'_, KtApp>| {
        h.state_mut().open_fx_editor(ClipId(1));
        h.state_mut().open_project_settings();
        for _ in 0..4 {
            h.step();
        }
        assert!(h.state().fx_editors.iter().any(|e| e.open), "the effects window did not open");
    };
    let mut small = scene(0, 30);
    let mut big = scene(200_000, 30);
    open(&mut small);
    open(&mut big);
    let costs = frame_costs(&mut [&mut small, &mut big]);
    let (a, b) = (costs[0], costs[1]);
    assert!(
        (b as f64) < (a as f64) * 3.0,
        "with the windows open ten frames cost {:.1} ms with 200000 events outside the view against {:.1} ms",
        b as f64 / 1e6,
        a as f64 / 1e6
    );
}

/// Test t4436 (controls-preset-look 3.2): a look costs a frame nothing the project could grow. Under each tile's look
/// (rectified, summed, dynamic, the head-and-tail strips, the numbered names) a frame visits what ours visits, and
/// 2000 events outside the view add nothing to it. The look reads the event's own level and the cell's place, never a
/// walk.
#[test]
fn t4436_a_look_adds_no_work_to_a_frame() {
    use crate::controls::{Choice, Controls, Style};
    crate::alone::own_process!();
    let mut small = scene(0, 30);
    let mut big = scene(2000, 30);
    let ours = visits_per_frame(&mut small);
    // ours with only the look of a tile: the tiles' panels would change what the bin shows, not what a look costs
    let look_of = |s: Style| Choice { look: Choice::of(s).look, ..Choice::default() };
    let mut every = look_of(Style::Resolve);
    every.look.summed = true;
    every.look.wave_gain = true;
    for c in [look_of(Style::Vegas), look_of(Style::Premiere), every] {
        for h in [&mut small, &mut big] {
            h.state_mut().start.controls = Controls::new(c.clone());
            for _ in 0..4 {
                h.step();
            }
        }
        let (a, b) = (visits_per_frame(&mut small), visits_per_frame(&mut big));
        assert_eq!(a, ours, "{:?}: the look changed a frame's work", c.look);
        assert_eq!(a, b, "{:?}: 2000 events outside the view changed a frame's work under the look", c.look);
    }
}

// ---- auto-ducking-by-role 3.3: the section's frame does not follow the project ----------

/// The Auto-ducking scene for the frame-cost instrument: the ducking scene's three audio
/// tracks with the section's rules set on the background, and `off` events outside the view
/// on the same track (the t1914 class: the section's per-frame walks are per role over the
/// whole track's content — the project must not follow into the frame).
fn ducking_cost_scene(off: usize) -> Harness<'static, KtApp> {
    let mut h = crate::layout_tests::harness_ducking_scene();
    {
        let app = h.state_mut();
        let music = app
            .model
            .project()
            .tracks
            .iter()
            .find(|t| t.name == "Музыка")
            .unwrap()
            .id;
        let duck = kt_model::Ducking {
            content: kt_model::ContentRule {
                reduce_db: -12.0,
                fade_ms: 250,
                key: kt_model::KeySet {
                    tracks: vec![music],
                    roles: Vec::new(),
                },
            },
            titles: vec![kt_model::roles::TitleRule::titled()],
        };
        app.apply(kt_model::Command::SetDucking { track: music, ducking: Some(duck) });
        let mut p = app.model.project().clone();
        let mut id = 100u64;
        for i in 0..off {
            id += 1;
            let mut c = kt_model::ClipEvent {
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
                id: kt_model::ClipId(id),
                link_group: None,
                kind: kt_model::ClipKind::Audio,
                lane: 0,
                start: kt_time::Tick(20_000_000 + (i as i64 / 2) * 60_000),
                duration: kt_time::Tick(50_000),
                source_in: kt_time::Tick(0),
                media: kt_model::MediaId(1),
                gain_db: 0.0,
                reversed: false,
                fx: Vec::new(),
                fx_bypass: Vec::new(),
                fx_auto: Vec::new(),
                opacity: 1.0,
                fx_off: false,
                fx_in: Vec::new(),
            };
            c.role = Some("Фон".into());
            p.clips.push(c);
        }
        app.model = kt_model::TimelineModel::new(p);
        app.model_rev += 1;
        app.player.seek(kt_time::Tick(0));
    }
    // the track window OPEN on the background track: the section's per-frame walks, if any,
    // run under this harness's frames
    {
        let app = h.state_mut();
        let music = app
            .model
            .project()
            .tracks
            .iter()
            .find(|t| t.name == "Музыка")
            .unwrap()
            .id;
        app.open_track_window(music);
    }
    for _ in 0..4 {
        h.step();
    }
    assert!(
        h.state()
            .track_win
            .as_ref()
            .is_some_and(|w| w.open),
        "the track window did not open"
    );
    h
}

/// t4301 (auto-ducking-by-role 3.3): the section's open frame does not follow the project.
/// The section's marked list counts the marked things per role — the count's walk over the
/// whole track content runs per frame while the window stands; on the owner's rule (the rest
/// cost is measured, not assumed) the walk must not reach the frame: a ducked project with
/// 20000 events outside the view costs a frame the same as the small one (the t1914 form).
#[test]
fn t4301_the_sections_frame_does_not_follow_the_project() {
    crate::alone::own_process!();
    let mut small = ducking_cost_scene(0);
    let mut big = ducking_cost_scene(20_000);
    let costs = frame_costs(&mut [&mut small, &mut big]);
    let (a, b) = (costs[0], costs[1]);
    assert!(
        (b as f64) < (a as f64) * 3.0,
        "with the Auto-ducking section open ten frames cost {:.1} ms with 20000 events \
         outside the view against {:.1} ms without",
        b as f64 / 1e6,
        a as f64 / 1e6
    );
}
