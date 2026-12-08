//! controls-preset-look: a style's look on the timeline — the waveform, the filmstrip, the track names.

use crate::app::KtApp;
use crate::controls::{Choice, Controls, RowNames, Strip, Style};
use eframe::egui;
use egui_kittest::Harness;
use kt_model::{ClipKind, LaneKind, MediaId, MediaRef};
use kt_time::Tick;

const COL_L: egui::Color32 = egui::Color32::from_rgba_unmultiplied_const(170, 210, 255, 230);
const COL_R: egui::Color32 = egui::Color32::from_rgba_unmultiplied_const(230, 190, 255, 230);

/// A stereo audio event of media 1 over 0–4 s on audio track 1, its peaks injected: L at half scale, R at a quarter.
fn audio_scene() -> Harness<'static, KtApp> {
    let (mut h, _) = crate::layout_tests::harness_three_clips_dt(None);
    {
        let app = h.state_mut();
        let mut p = app.model.project().clone();
        p.clips = Default::default();
        p.media = vec![MediaRef { id: MediaId(1), path: "synth:1".into(), duration: Some(Tick(10 * 90_000)), still_of: None }];
        p.ensure_tracks(LaneKind::Audio, 1);
        let mut c = crate::node_editor_tests::clip(1, ClipKind::Audio, vec![]);
        (c.link_group, c.lane, c.start, c.duration, c.source_in) = (None, 0, Tick(0), Tick(4 * 90_000), Tick(0));
        p.clips.push(c);
        p.validate().expect("the scene is legal");
        app.model = kt_model::TimelineModel::new(p);
        app.model_rev += 1;
        app.view_start = 0.0;
        app.ticks_per_px = 1000.0;
        let blocks = 4 * 48_000 / kt_media::PEAK_BLOCK_FRAMES + 2;
        let level = (vec![(-16_000i16, 16_000i16); blocks], vec![(-8_000i16, 8_000i16); blocks]);
        app.peaks.lock().unwrap().insert(MediaId(1), vec![level]);
    }
    h.step();
    h.step();
    h
}

/// The vertical extent (min y, max y) of every mesh vertex drawn in `col`.
fn extent(h: &Harness<'static, KtApp>, col: egui::Color32) -> Option<(f32, f32)> {
    fn walk(s: &egui::epaint::Shape, col: egui::Color32, out: &mut Option<(f32, f32)>) {
        match s {
            egui::epaint::Shape::Vec(v) => v.iter().for_each(|s| walk(s, col, out)),
            egui::epaint::Shape::Mesh(m) => {
                for v in m.vertices.iter().filter(|v| v.color == col) {
                    let e = out.get_or_insert((v.pos.y, v.pos.y));
                    *e = (e.0.min(v.pos.y), e.1.max(v.pos.y));
                }
            }
            _ => {}
        }
    }
    let mut out = None;
    for cs in &h.output().shapes {
        walk(&cs.shape, col, &mut out);
    }
    out
}

fn set_style(h: &mut Harness<'static, KtApp>, s: Style) {
    h.state_mut().start.controls = Controls::new(Choice::of(s));
    h.state_mut().model_rev += 1;
    h.step();
    h.step();
}

/// t4431 (controls-preset-look D1): ours draws L above the lane's middle and R below it, as before; Premiere and Resolve
/// draw each channel from its lane's bottom up; summed, one lane from the bottom.
#[test]
fn t4431_the_waveform_follows_the_style() {
    let mut h = audio_scene();
    let g = h.state().tl_geom.clone().expect("geometry");
    let mid = g.lane_y(ClipKind::Audio, 0, 0.5);
    let (l, r) = (extent(&h, COL_L).expect("no L drawn"), extent(&h, COL_R).expect("no R drawn"));
    assert!((l.1 - mid).abs() < 2.0 && l.0 < mid, "ours: L does not stand above the middle: {l:?} mid {mid}");
    assert!((r.0 - mid).abs() < 2.0 && r.1 > mid, "ours: R does not hang below the middle: {r:?}");
    let ours_below = r.1 - mid;
    set_style(&mut h, Style::Premiere);
    // the Premiere tile moves the panels too: the lane's middle is read again
    let mid = h.state().tl_geom.clone().expect("geometry").lane_y(ClipKind::Audio, 0, 0.5);
    let r2 = extent(&h, COL_R).expect("no R drawn under Premiere");
    assert!(r2.0 > mid + 1.0, "Premiere: R still starts at the middle: {r2:?} mid {mid}");
    assert!(r2.1 - mid > ours_below + 1.0, "Premiere: R does not stand on its lane's bottom: {r2:?}");
    // summed: one lane from the bottom, in L's colour, R not drawn
    let mut c = Choice::of(Style::Resolve);
    c.look.summed = true;
    h.state_mut().start.controls = Controls::new(c);
    h.state_mut().model_rev += 1;
    h.step();
    h.step();
    let mid = h.state().tl_geom.clone().expect("geometry").lane_y(ClipKind::Audio, 0, 0.5);
    assert!(extent(&h, COL_R).is_none(), "summed: R is drawn apart");
    let s = extent(&h, COL_L).expect("summed: nothing drawn");
    // one bar from the lane's bottom, as tall as the channels' mean over the whole height: (0.49 + 0.24) / 2 of it
    let height = 2.0 * (s.1 - mid);
    assert!(s.1 > mid + 1.0, "summed: the lane does not stand on its bottom: {s:?} mid {mid}");
    assert!(((s.1 - s.0) / height - 0.366).abs() < 0.03, "summed: the bar is not the channels' mean: {s:?} of {height}");
}

/// t4432 (D1): the filmstrip's cells — along the event, at head and tail, at head, centre and tail; the track names by
/// the style, a row's own name after them.
#[test]
fn t4432_the_filmstrip_and_the_track_names_follow_the_style() {
    use crate::timeline::next_cell;
    let cells = |s: Strip| {
        let mut v = Vec::new();
        let mut x = 0.0;
        while x < 1000.0 {
            v.push(x);
            x = next_cell(s, x, 0.0, 1000.0, 80.0);
        }
        v
    };
    assert_eq!(cells(Strip::Continuous).len(), 13, "the continuous strip (a cell every 83 px)");
    assert_eq!(cells(Strip::HeadTail), vec![0.0, 920.0], "head and tail");
    assert_eq!(cells(Strip::HeadCenterTail), vec![0.0, 460.0, 920.0], "head, centre and tail");
    // a narrow event shows its head only
    let mut x = 0.0;
    let mut n = 0;
    while x < 120.0 {
        n += 1;
        x = next_cell(Strip::HeadCenterTail, x, 0.0, 120.0, 80.0);
    }
    assert_eq!(n, 1, "a narrow event got more than its head");

    // the track names: ours as today, Premiere V1/A1, VEGAS one sequence; a given name after them
    let mut h = audio_scene();
    {
        let app = h.state_mut();
        let mut p = app.model.project().clone();
        p.ensure_tracks(LaneKind::Video, 2);
        if let Some(t) = p.tracks.iter_mut().find(|t| t.kind == LaneKind::Audio) {
            t.name = "Voice".into();
        }
        p.validate().unwrap();
        app.model = kt_model::TimelineModel::new(p);
        app.model_rev += 1;
    }
    let names = |h: &Harness<'static, KtApp>| {
        let a = h.state();
        (a.row_label(LaneKind::Video, 1), a.row_label(LaneKind::Audio, 0))
    };
    assert_eq!(names(&h), ("V2".to_string(), "Voice".to_string()), "ours changed its names");
    set_style(&mut h, Style::Premiere);
    assert_eq!(h.state().start.controls.choice.look.names, RowNames::Prefixed);
    assert_eq!(names(&h), ("V2".to_string(), "A1 Voice".to_string()), "Premiere's names");
    set_style(&mut h, Style::Vegas);
    let (v2, a1) = names(&h);
    let order: Vec<_> = h.state().model.project().rows().into_iter().filter(|(k, _)| matches!(k, LaneKind::Video | LaneKind::Audio)).collect();
    let want_v2 = order.iter().position(|r| *r == (LaneKind::Video, 1)).unwrap() + 1;
    let want_a1 = order.iter().position(|r| *r == (LaneKind::Audio, 0)).unwrap() + 1;
    assert_eq!((v2, a1), (want_v2.to_string(), format!("{want_a1} Voice")), "VEGAS's numbers");
}
