//! edge-rate-stretch: the stretch command (D2) and the one speed of an event (D4).

use kt_model::*;
use kt_time::Tick;

const S: i64 = 90_000;

fn clip(id: u64, kind: ClipKind, start: i64, dur: i64, src: i64, group: Option<u64>) -> ClipEvent {
    ClipEvent {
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
        id: ClipId(id),
        link_group: group.map(GroupId),
        kind,
        lane: 0,
        start: Tick(start),
        duration: Tick(dur),
        source_in: Tick(src),
        media: MediaId(1),
        gain_db: 0.0,
        reversed: false,
        fx_bypass: vec![],
        fx_auto: vec![],
        fx: vec![],
        opacity: 1.0,
        fx_off: false,
        fx_in: Vec::new(),
    }
}

fn base() -> Project {
    let mut p = Project::new(ProjectSettings {
        fps: 30,
        width: 640,
        height: 360,
        sample_rate: 48000,
        pitch_engine: Default::default(),
        default_shape: Default::default(),
        conform: Default::default(),
        settings_explicit: false, precision: Default::default(),
    });
    p.media.push(MediaRef { id: MediaId(1), path: "a.mp4".into(), duration: Some(Tick(10 * S)), still_of: None });
    p.ensure_tracks(LaneKind::Video, 1);
    p.ensure_tracks(LaneKind::Audio, 1);
    p
}

fn ev(m: &TimelineModel, id: u64) -> ClipEvent {
    m.project().clips.iter().find(|c| c.id == ClipId(id)).expect("the event").clone()
}

fn speed(c: &ClipEvent) -> f64 {
    c.fx.iter().find_map(|f| f.warp_rate()).expect("a speed slot")
}

/// t4459 (D2): the right edge of a 4 s event of a 10 s file (source_in 2 s), a blur key at its middle and no speed slot,
/// stretched to 8 s: twice as long from the same start, a Slowed slot at rate 0.5, the same material, the key at the new
/// middle; one Undo gives the event back with no slot; the file round-trips.
#[test]
fn t4459_a_stretch_of_the_end_slows_the_event_and_keeps_its_picture() {
    kt_plugins_builtin::install();
    let mut p = base();
    let mut c = clip(1, ClipKind::Video, 0, 4 * S, 2 * S, None);
    c.fx = vec![FxInstance::plugin("blur").expect("blur is registered")];
    c.fx_auto = vec![vec![ParamCurve {
        param: "radius".into(),
        keys: AutoKey::linear(vec![AutoKey::at(Tick(4 * S), 3.0)]),
        source: Default::default(),
    }]];
    p.clips.push(c);
    p.validate().unwrap();
    let mut m = TimelineModel::new(p);
    let before = m.document();
    m.apply(Command::StretchClip { id: ClipId(1), edge: StretchEdge::End, to: Tick(8 * S) }).expect("the stretch was refused");
    let c = ev(&m, 1);
    assert_eq!((c.start, c.duration, c.source_in), (Tick(0), Tick(8 * S), Tick(2 * S)), "place, length or material");
    let slot = c.fx.iter().position(|f| f.warp_rate().is_some()).expect("no Slowed slot");
    assert!(matches!(&c.fx[slot], FxInstance::Plugin(pl) if pl.manifest().id == "slowed"), "the slot added is not Slowed");
    assert_eq!(speed(&c), 0.5, "the speed did not follow the length");
    let blur = c.fx.iter().position(|f| f.warp_rate().is_none()).expect("blur");
    assert_eq!(c.fx_auto[blur][0].keys[0].t, Tick(6 * S), "the key did not move to the new middle (4 s into it)");
    // the file round-trips the stretched event
    let text = project_file::to_text(&m.document(), None);
    let back = project_file::from_text(&text).expect("the stretched project reads");
    assert_eq!(back.project, m.document(), "the file does not round-trip the stretch");
    m.undo().expect("undo");
    assert_eq!(m.document(), before, "Undo did not give the event back with no slot");

    // a reversed event (spec-engine's review): its axis reads `si + d − frame_step − u`, so a key keeps its moment at
    // `si + (a − si)·k + (k − 1)·frame_step`
    let mut p = base();
    let mut r = clip(2, ClipKind::Video, 0, 4 * S, 2 * S, None);
    r.reversed = true;
    r.fx = vec![FxInstance::plugin("blur").expect("blur")];
    r.fx_auto = vec![vec![ParamCurve {
        param: "radius".into(),
        keys: AutoKey::linear(vec![AutoKey::at(Tick(3 * S), 3.0)]),
        source: Default::default(),
    }]];
    p.clips.push(r);
    p.validate().unwrap();
    let mut m = TimelineModel::new(p);
    m.apply(Command::StretchClip { id: ClipId(2), edge: StretchEdge::End, to: Tick(8 * S) }).expect("refused");
    let r = ev(&m, 2);
    let fs = 90_000 / 30;
    let blur = r.fx.iter().position(|f| f.warp_rate().is_none()).expect("blur");
    assert_eq!(r.fx_auto[blur][0].keys[0].t, Tick(2 * S + 2 * S + fs), "the reversed key left its moment");
}

/// t4460 (D2): a linked pair with Slowed+Reverb at rate 1, its LEFT edge stretched from 10 s to 12 s: both 12–14 s, both
/// slots at rate 2, the reverb rows untouched; a hold keeps its length.
#[test]
fn t4460_the_left_edge_keeps_the_end_and_the_pair_stretches_together() {
    kt_plugins_builtin::install();
    let mut p = base();
    for (id, kind) in [(1, ClipKind::Video), (2, ClipKind::Audio)] {
        let mut c = clip(id, kind, 10 * S, 4 * S, 0, Some(1));
        let mut sr = FxInstance::plugin("slowed_reverb").expect("slowed_reverb");
        sr.set_param("mix", 0.3);
        c.fx = vec![sr];
        p.clips.push(c);
    }
    p.validate().unwrap();
    let mut m = TimelineModel::new(p);
    m.apply(Command::StretchClip { id: ClipId(1), edge: StretchEdge::Start, to: Tick(12 * S) }).expect("refused");
    for id in [1, 2] {
        let c = ev(&m, id);
        assert_eq!((c.start, c.duration), (Tick(12 * S), Tick(2 * S)), "event {id} did not keep its end");
        assert_eq!(speed(&c), 2.0, "event {id}'s speed");
        assert_eq!(c.fx.len(), 1, "event {id} got a second speed slot");
        assert_eq!(c.fx[0].get_param("mix"), Some(0.3f32 as f64), "event {id}'s reverb rows moved");
    }
    // a hold keeps its length, its place maps with the picture
    let mut p = base();
    let mut c = clip(3, ClipKind::Video, 0, 5 * S, 0, None);
    c.holds = vec![Hold { at: Tick(2 * S), len: Tick(S) }];
    p.clips.push(c);
    p.validate().unwrap();
    let mut m = TimelineModel::new(p);
    // 5 s with a 1 s hold play 4 s of material; stretched to 9 s they play 8 s: k = 2
    m.apply(Command::StretchClip { id: ClipId(3), edge: StretchEdge::End, to: Tick(9 * S) }).expect("refused");
    let c = ev(&m, 3);
    assert_eq!(c.holds[0].len, Tick(S), "the hold did not keep its length");
    assert_eq!(c.holds[0].at, Tick(4 * S), "the hold did not move with the picture");
    assert_eq!(speed(&c), 0.5);
}

/// The pair under one k (spec-engine's S1): an L-cut (the audio a second longer) stretched at the video's end ×2 keeps
/// its tail scaled, 2 s, both at half speed, the same material at the video's last frame; a J-cut (the audio a second
/// earlier) keeps its lead scaled.
#[test]
fn t4460c_l_and_j_cuts_keep_sync_under_one_speed() {
    kt_plugins_builtin::install();
    let mut p = base();
    p.clips.push(clip(1, ClipKind::Video, 0, 4 * S, 0, Some(1)));
    p.clips.push(clip(2, ClipKind::Audio, 0, 5 * S, 0, Some(1)));
    p.validate().unwrap();
    let mut m = TimelineModel::new(p);
    m.apply(Command::StretchClip { id: ClipId(1), edge: StretchEdge::End, to: Tick(8 * S) }).expect("refused");
    let (v, a) = (ev(&m, 1), ev(&m, 2));
    assert_eq!((v.start, v.duration), (Tick(0), Tick(8 * S)));
    assert_eq!((a.start, a.duration), (Tick(0), Tick(10 * S)), "the L-cut's tail did not scale to 2 s");
    assert_eq!((speed(&v), speed(&a)), (0.5, 0.5), "the pair's speeds differ");
    // the material at the video's last moment: 8 s × 0.5 into each from the same source_in
    assert_eq!(v.source_in, a.source_in, "the material moved");
    // J-cut: the audio leads by a second
    let mut p = base();
    p.clips.push(clip(1, ClipKind::Video, 2 * S, 4 * S, 0, Some(1)));
    p.clips.push(clip(2, ClipKind::Audio, S, 5 * S, 0, Some(1)));
    p.validate().unwrap();
    let mut m = TimelineModel::new(p);
    m.apply(Command::StretchClip { id: ClipId(1), edge: StretchEdge::End, to: Tick(10 * S) }).expect("refused");
    let (v, a) = (ev(&m, 1), ev(&m, 2));
    assert_eq!((v.start, v.duration), (Tick(2 * S), Tick(8 * S)));
    assert_eq!((a.start, a.duration), (Tick(0), Tick(10 * S)), "the J-cut's lead did not scale to 2 s");
    assert_eq!((speed(&v), speed(&a)), (0.5, 0.5));
}

/// spec-engine's S1b, N1, N2: a pair whose halves both hold a second ends together after a stretch, each hold a second
/// long; a reversed event's hold maps with no frame step; two keys on one tick on purpose (a step) stay on one tick.
#[test]
fn t4460d_holds_in_a_pair_reversed_holds_and_steps() {
    kt_plugins_builtin::install();
    let mut p = base();
    for (id, kind) in [(1, ClipKind::Video), (2, ClipKind::Audio)] {
        let mut c = clip(id, kind, 0, 5 * S, 0, Some(1));
        c.holds = vec![Hold { at: Tick(2 * S), len: Tick(S) }];
        p.clips.push(c);
    }
    p.validate().unwrap();
    let mut m = TimelineModel::new(p);
    // 4 s played + 1 s held, stretched to 9 s: 8 s played (k = 2) + the same second
    m.apply(Command::StretchClip { id: ClipId(1), edge: StretchEdge::End, to: Tick(9 * S) }).expect("refused");
    let (v, a) = (ev(&m, 1), ev(&m, 2));
    assert_eq!((v.start, v.duration), (Tick(0), Tick(9 * S)));
    assert_eq!((a.start, a.duration), (Tick(0), Tick(9 * S)), "the audio half's hold was scaled with its played time");
    assert_eq!((speed(&v), speed(&a)), (0.5, 0.5));
    assert_eq!((v.holds[0].len, a.holds[0].len), (Tick(S), Tick(S)), "a hold changed its length");

    // a reversed event: its hold's place takes no frame step; a step (two keys on one tick) stays a step
    let mut p = base();
    let mut r = clip(3, ClipKind::Video, 0, 5 * S, 2 * S, None);
    r.reversed = true;
    r.holds = vec![Hold { at: Tick(3 * S), len: Tick(S) }];
    r.fx = vec![FxInstance::plugin("blur").expect("blur")];
    r.fx_auto = vec![vec![ParamCurve {
        param: "radius".into(),
        keys: AutoKey::linear(vec![AutoKey::at(Tick(3 * S), 1.0), AutoKey::at(Tick(3 * S), 5.0)]),
        source: Default::default(),
    }]];
    p.clips.push(r);
    p.validate().unwrap();
    let mut m = TimelineModel::new(p);
    m.apply(Command::StretchClip { id: ClipId(3), edge: StretchEdge::End, to: Tick(9 * S) }).expect("refused");
    let r = ev(&m, 3);
    assert_eq!(r.holds[0].at, Tick(4 * S), "the reversed hold's place took a frame step");
    let blur = r.fx.iter().position(|f| f.warp_rate().is_none()).expect("blur");
    let keys = &r.fx_auto[blur][0].keys;
    assert_eq!(keys[0].t, keys[1].t, "a step's two keys were pulled apart");
}

/// t4462's model half and the limits: past 32× or below 0.01× is refused; a frozen frame has no speed to change.
#[test]
fn t4460b_the_limits_and_a_frozen_frame_are_refused() {
    kt_plugins_builtin::install();
    let mut p = base();
    let mut c = clip(1, ClipKind::Video, 0, 5 * S, 0, None);
    let mut sl = FxInstance::plugin("slowed").expect("slowed");
    sl.set_warp_rate(8.0);
    c.fx = vec![sl];
    p.clips.push(c);
    let mut f = clip(2, ClipKind::Video, 6 * S, 2 * S, 0, None);
    let mut frozen = FxInstance::plugin("slowed").expect("slowed");
    frozen.set_warp_rate(0.0);
    f.fx = vec![frozen];
    p.clips.push(f);
    p.validate().unwrap();
    let mut m = TimelineModel::new(p);
    assert_eq!(
        m.apply(Command::StretchClip { id: ClipId(1), edge: StretchEdge::End, to: Tick(S) }),
        Err(CommandError::RateOutOfRange(ClipId(1))),
        "a fifth of the length at 8× (40×) passed"
    );
    assert_eq!(
        m.apply(Command::StretchClip { id: ClipId(2), edge: StretchEdge::End, to: Tick(9 * S) }),
        Err(CommandError::NothingToStretch(ClipId(2))),
        "a frozen frame was stretched"
    );
}

/// t4465 (D4): Slowed added where Slowed+Reverb sets the speed is refused, naming Slowed+Reverb.
#[test]
fn t4465_one_speed_per_event() {
    kt_plugins_builtin::install();
    let mut p = base();
    let mut c = clip(1, ClipKind::Audio, 0, 4 * S, 0, None);
    c.fx = vec![FxInstance::plugin("slowed_reverb").expect("slowed_reverb")];
    p.clips.push(c);
    p.validate().unwrap();
    let mut m = TimelineModel::new(p);
    let before = m.document();
    let two = vec![FxInstance::plugin("slowed_reverb").unwrap(), FxInstance::plugin("slowed").unwrap()];
    let got = m.apply(Command::SetFx { id: ClipId(1), fx: two });
    assert_eq!(got, Err(CommandError::TwoTimeWarps(ClipId(1), "slowed_reverb".into())), "the refusal does not name the slot");
    assert_eq!(m.document(), before, "a refused command changed the project");
}
