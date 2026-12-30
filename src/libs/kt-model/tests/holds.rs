//! frame-hold-kinds (the owner's kkt-26.12.05 H30): a synced frame hold is the event's own pause, with no copy.

use kt_model::*;
use kt_time::Tick;

const S: i64 = 90_000;

fn clip(id: u64, kind: ClipKind, group: Option<u64>) -> ClipEvent {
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
        start: Tick(2 * S),
        duration: Tick(10 * S),
        source_in: Tick(S),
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

fn project() -> Project {
    let mut p = Project::new(ProjectSettings {
        fps: 25,
        width: 1280,
        height: 720,
        sample_rate: 48000,
        pitch_engine: Default::default(),
        default_shape: Default::default(),
        conform: Default::default(),
        settings_explicit: false, precision: Default::default(),
    });
    p.media.push(MediaRef::new(MediaId(1), "a.mp4"));
    let mut v = clip(10, ClipKind::Video, Some(1));
    v.fx = vec![FxInstance::plugin("blur").expect("blur is registered")];
    v.fx_auto = vec![vec![ParamCurve {
        param: "radius".into(),
        keys: AutoKey::linear(vec![AutoKey::at(Tick(S), 2.0), AutoKey::at(Tick(11 * S), 12.0)]),
        source: Default::default(),
    }]];
    p.clips.push(v);
    p.clips.push(clip(11, ClipKind::Audio, Some(1)));
    p
}

fn get(m: &TimelineModel, id: u64) -> ClipEvent {
    m.project().clips.iter().find(|c| c.id == ClipId(id)).cloned().expect("the event")
}

/// The engine's pieces of an event, in time order.
fn pieces(p: &Project, id: u64) -> Vec<ClipEvent> {
    let mut v: Vec<ClipEvent> =
        p.effective_clips().iter().filter(|c| same_clip(c.id, ClipId(id))).map(ClipEvent::clone).collect();
    v.sort_by_key(|c| c.start);
    v
}

/// The held piece: the one whose map stands.
fn held(p: &Project, id: u64) -> Vec<ClipEvent> {
    pieces(p, id).into_iter().filter(|c| clip_warp(c).is_some_and(|w| w.used() == 0)).collect()
}

fn radius_at_start(c: &ClipEvent) -> f64 {
    curve_value(&c.fx_auto[0][0].keys, c.source_in)
}

/// t4420 (frame-hold-kinds D1, D3 with ripple off): a hold is the event's own pause. It keeps the event's length; the
/// engine gets the event cut around it, the held piece standing on that frame with the look there; a later edit of a
/// curve reaches the held frame; a split, a trim and a reverse carry the hold with its frame; a composition holds too.
#[test]
fn t4420_a_synced_hold_follows_its_event() {
    kt_plugins_builtin::install();
    let mut m = TimelineModel::new(project());
    // the playhead at 6 s: material 5 s
    m.apply_batch(vec![
        Command::AddHold { id: ClipId(10), at: Tick(6 * S), len: Tick(2 * S), insert: false },
        Command::AddHold { id: ClipId(11), at: Tick(6 * S), len: Tick(2 * S), insert: false },
    ])
    .expect("the hold was refused");
    let v = get(&m, 10);
    assert_eq!((v.start, v.duration), (Tick(2 * S), Tick(10 * S)), "the event keeps its length");
    assert_eq!(v.holds, vec![Hold { at: Tick(5 * S), len: Tick(2 * S) }]);
    assert_eq!(m.project().clips.len(), 2, "no copy");
    let ps = pieces(m.project(), 10);
    let spans: Vec<(i64, i64, i64)> = ps.iter().map(|c| (c.start.0 / S, c.duration.0 / S, c.source_in.0 / S)).collect();
    assert_eq!(spans, [(2, 4, 1), (6, 2, 5), (8, 4, 5)], "before, the hold, after: (start, length, material)");
    let h = &held(m.project(), 10)[0];
    // the look at that moment: the blur's radius at material 5 s, held over the whole hold
    let want = curve_value(&v.fx_auto[0][0].keys, Tick(5 * S));
    assert!((radius_at_start(h) - want).abs() < 1e-9, "the held frame's look is the frame's");
    assert_eq!(h.fx_auto[0][0].keys.len(), 1, "the held look does not move");
    // the partner's sound stands with it: its piece is a hold (silence, R.57's floor)
    assert_eq!(held(m.project(), 11).len(), 1, "the partner's sound does not stand");

    // a later edit reaches the held frame (no copy was taken)
    let mut auto = v.fx_auto.clone();
    auto[0][0].keys = AutoKey::linear(vec![AutoKey::at(Tick(S), 20.0), AutoKey::at(Tick(11 * S), 40.0)]);
    m.apply(Command::SetFxAuto { id: ClipId(10), auto }).unwrap();
    let h = &held(m.project(), 10)[0];
    assert!((radius_at_start(h) - 28.0).abs() < 1e-9, "the edit did not reach the held frame: {}", radius_at_start(h));

    // a split before the hold: the right piece holds it, on the same frame
    m.apply(Command::Split { id: ClipId(10), at: Tick(4 * S), new_id: ClipId(20), new_group: None }).unwrap();
    assert!(get(&m, 10).holds.is_empty(), "the left piece took the hold");
    assert_eq!(get(&m, 20).holds, vec![Hold { at: Tick(5 * S), len: Tick(2 * S) }]);
    let h = &held(m.project(), 20)[0];
    assert_eq!((h.start, h.source_in), (Tick(6 * S), Tick(5 * S)), "the split moved the hold");
    // a split inside the hold: each side holds the same frame for its part
    m.apply(Command::Split { id: ClipId(20), at: Tick(7 * S), new_id: ClipId(21), new_group: None }).unwrap();
    assert_eq!(get(&m, 20).holds.iter().map(|h| h.len).collect::<Vec<_>>(), [Tick(S)]);
    assert_eq!(get(&m, 21).holds.iter().map(|h| h.len).collect::<Vec<_>>(), [Tick(S)]);
    for id in [20, 21] {
        let h = &held(m.project(), id)[0];
        assert_eq!(h.source_in, Tick(5 * S), "event {id}: the held frame moved");
    }
    let h21 = &held(m.project(), 21)[0];
    assert_eq!((h21.start, h21.duration), (Tick(7 * S), Tick(S)));
    // a trim of the start of the right side keeps the hold where its frame is
    m.apply(Command::TrimStart { id: ClipId(21), new_start: Tick(7 * S + S / 2) }).unwrap();
    assert_eq!(get(&m, 21).holds, vec![Hold { at: Tick(5 * S), len: Tick(S / 2) }], "a trim into the hold shortens it");
    m.project().validate().unwrap();

    // a reverse: the hold stands on the same frame, mirrored in time
    let mut m = TimelineModel::new(project());
    m.apply(Command::AddHold { id: ClipId(10), at: Tick(4 * S), len: Tick(2 * S), insert: false }).unwrap();
    m.apply(Command::SetReversed { id: ClipId(10), reversed: true }).unwrap();
    let v = get(&m, 10);
    assert!(holds_valid(&v));
    let h = &held(m.project(), 10)[0];
    assert_eq!(h.source_in, Tick(3 * S), "a reversed event holds the same frame");

    // a composition holds: its instance stands at its reel time, the reel inside untouched
    let mut p = project();
    let mut inside = clip(30, ClipKind::Video, None);
    inside.start = Tick(0);
    let seq = MediaId(50);
    let mut reel = Sequence::new(seq, "inner");
    reel.clips = vec![inside].into();
    p.sequences.push(reel);
    let mut inst = clip(40, ClipKind::Video, None);
    inst.media = seq;
    inst.source_in = Tick(0);
    p.clips = vec![inst].into();
    p.validate().unwrap();
    let mut m = TimelineModel::new(p);
    m.apply(Command::AddHold { id: ClipId(40), at: Tick(5 * S), len: Tick(S), insert: false }).unwrap();
    let h = &held(m.project(), 40);
    assert_eq!(h.len(), 1, "the composition does not hold");
    assert_eq!((h[0].media, h[0].source_in), (seq, Tick(3 * S)), "the instance stands on its reel time");
}

/// t4422 (frame-hold-kinds D5): a hold raises the project file to format 17 by content and travels in it; a file
/// with none stays at its version; a hold out of the event's material is refused by the reader.
#[test]
fn t4422_holds_in_the_project_file() {
    kt_plugins_builtin::install();
    let p = project();
    assert!(project_file::version_for(&p) < project_file::PROJECT_FILE_VERSION_HOLDS);
    assert!(!project_file::to_text(&p, None).contains("\"holds\""), "no hold, no field");
    let mut m = TimelineModel::new(p);
    m.apply(Command::AddHold { id: ClipId(10), at: Tick(6 * S), len: Tick(2 * S), insert: false }).unwrap();
    let p = m.project().clone();
    assert_eq!(project_file::version_for(&p), project_file::PROJECT_FILE_VERSION_HOLDS);
    let text = project_file::to_text(&p, None);
    let back = project_file::from_text(&text).expect("readable");
    assert_eq!(back.project.clips[0].holds, p.clips[0].holds, "the hold round trips");
    assert_eq!(project_file::to_text(&back.project, None), text, "byte stable");
    // a hold beyond the event's material is refused, naming the event
    let mut bad = p.clone();
    bad.clips[0].holds[0].at = Tick(40 * S);
    assert!(matches!(bad.validate(), Err(ProjectError::BadHold(ClipId(10)))));
}
