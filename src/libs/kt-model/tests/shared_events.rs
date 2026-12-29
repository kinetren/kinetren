//! shared-events (capability `project-format`): an edit copies the events it writes, at any project size;
//! sharing is invisible to the file, the keys and the clipboard.

use kt_model::shared::{Events, Shared, hash_debug};
use kt_model::*;
use kt_time::cost::{Cost, meter};
use kt_time::Tick;

const S: i64 = 90_000;
const SMALL: u64 = 1357;
const BIG: u64 = 13_357;

fn clip(id: u64, kind: ClipKind, lane: u32, at: i64) -> ClipEvent {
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
        start: Tick(at),
        duration: Tick(2 * S),
        source_in: Tick(10 * S),
        media: MediaId(1),
        gain_db: 0.0,
        reversed: false,
        fx: vec![],
        fx_bypass: vec![],
        fx_auto: vec![],
        fx_in: vec![],
        opacity: 1.0,
        fx_off: false,
    }
}

fn fx(id: &str) -> FxInstance {
    FxInstance::plugin(id).unwrap_or_else(|| panic!("{id} is not registered"))
}

fn transition(id: u64, a: u64, b: u64) -> TransitionEvent {
    TransitionEvent {
        id: TransitionId(id),
        a: Some(ClipId(a)),
        b: Some(ClipId(b)),
        in_offset: Tick(S / 2),
        out_offset: Tick(S / 2),
        kind: TransitionKind::Crossfade,
        audio: Default::default(),
        auto: vec![],
        invert: false,
    }
}

fn morpher(id: u64, lane: u32, ids: &[u64]) -> MorpherEvent {
    MorpherEvent {
        id: MorphId(id),
        lane,
        start: Tick(0),
        duration: Tick(4 * S),
        targets: MorphTargets::Clips { ids: ids.iter().map(|i| ClipId(*i)).collect() },
        patch: MorphPatch { video_fx: vec![fx("blur")], ..Default::default() },
        timed: false,
        strength: 1.0,
        fade_in: Tick::ZERO,
        fade_out: Tick::ZERO,
        enabled: true,
    }
}

fn camera(id: u64, lane: u32) -> CameraEvent {
    CameraEvent {
        id: CameraId(id),
        lane,
        start: Tick(0),
        duration: Tick(S),
        name: String::new(),
        cam: CameraParams::default(),
        keyframes: vec![],
        ease: false,
        auto: vec![],
    }
}

/// `n` events on four picture and four sound lanes, butted; the first hundred hold everything an event can:
/// pairs, chains, curves, masks, a generator, an instance; layers, transitions, cameras, a reel, an area.
fn scene(n: u64) -> Project {
    kt_plugins_builtin::install();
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
    p.media.push(MediaRef::new(MediaId(1), "a.mp4"));
    let solid = GeneratorKind::solid(1, 2, 3);
    p.media.push(MediaRef::new(MediaId(2), gen_kind_path(&solid)));
    p.media.push(MediaRef::new(MediaId(3), "b.mp4"));
    for i in 0..n {
        let (k, lane) = (if i % 2 == 0 { ClipKind::Video } else { ClipKind::Audio }, (i / 2 % 4) as u32);
        p.clips.push(clip(i + 1, k, lane, (i / 8) as i64 * 2 * S));
    }
    let c = &mut p.clips;
    (c[0].link_group, c[1].link_group) = (Some(GroupId(1)), Some(GroupId(1)));
    c[8].fx = vec![fx("blur"), fx("glow")];
    c[8].fx_auto = vec![vec![ParamCurve::constant("radius", Tick(0), Tick(S), 1.0, SegShape::Linear)]];
    c[8].masks.picture = vec![Mask::new(1, "m", MaskShape::Rect { cx: 0.5, cy: 0.5, w: 0.4, h: 0.3, rot: 0.0, round: 0.0 })];
    (c[16].media, c[16].r#gen) = (MediaId(2), Some(solid.clone()));
    (c[24].media, c[24].r#gen) = (MediaId(2), Some(solid));
    c[32].media = MediaId(77);
    let mut reel = Sequence::new(MediaId(77), "reel");
    reel.clips = (0..6).map(|i| clip(n + 100 + i, ClipKind::Video, 0, i as i64 * 2 * S)).collect();
    reel.clips[0].fx = vec![fx("blur")];
    reel.published.push(PublishedParam {
        id: PubId(1),
        name: "radius".into(),
        target: ParamAddr { clip: ClipId(n + 100), owner: ParamOwner::FxSlot { slot: 0 }, param: "radius".into() },
        ty: ParamType::Num,
        range: Default::default(),
    });
    p.sequences.push(reel);
    p.transitions = [transition(1, 1, 9), transition(2, 3, 11)].into();
    p.morphers = [morpher(1, 0, &[9, 17]), morpher(2, 1, &[41])].into();
    p.cameras = [camera(1, 0), camera(2, 1)].into();
    p.areas.push(MarkedArea {
    role: None, name: "area".into(), start: Tick(0), duration: Tick(S), lanes: vec![], color: None });
    for (k, l) in [(LaneKind::Video, 4), (LaneKind::Audio, 4), (LaneKind::Morph, 2), (LaneKind::Camera, 2)] {
        p.ensure_tracks(k, l);
    }
    p.normalize();
    p.validate().unwrap();
    p
}

fn clones(f: impl FnOnce()) -> u64 {
    meter(f).1[Cost::EventClone as usize]
}

/// The cells of `b` whose value is the one `a` held in another cell: a copy nobody asked for.
fn needless<T: PartialEq>(a: &Events<T>, b: &Events<T>, same_id: impl Fn(&T, &T) -> bool) -> usize {
    let mut at = 0;
    b.cells()
        .iter()
        .filter(|c| {
            let hit = a.cells()[at..].iter().position(|x| same_id(x, c)).map(|k| at + k).or_else(|| a.cells().iter().position(|x| same_id(x, c)));
            if let Some(k) = hit {
                at = k;
            }
            hit.is_some_and(|k| !Shared::same(&a.cells()[k], c) && *a.cells()[k] == ***c)
        })
        .count()
}

/// The events of two projects that differ, and those copied for nothing: (written, needless).
fn moved(a: &Project, b: &Project) -> (usize, usize) {
    let mut written = 0;
    let mut vain = 0;
    let reels = |p: &Project| -> Vec<_> {
        std::iter::once((p.clips.clone(), p.transitions.clone(), p.morphers.clone(), p.cameras.clone()))
            .chain(p.sequences.iter().map(|s| (s.clips.clone(), s.transitions.clone(), s.morphers.clone(), s.cameras.clone())))
            .collect()
    };
    fn diff<T: PartialEq>(a: &Events<T>, b: &Events<T>) -> usize {
        let held: std::collections::HashSet<*const T> = a.iter().map(std::ptr::from_ref).collect();
        b.iter().filter(|x| !held.contains(&std::ptr::from_ref(*x))).count()
    }
    for (x, y) in reels(a).iter().zip(reels(b).iter()) {
        written += diff(&x.0, &y.0) + diff(&x.1, &y.1) + diff(&x.2, &y.2) + diff(&x.3, &y.3);
        vain += needless(&x.0, &y.0, |p, q| p.id == q.id)
            + needless(&x.1, &y.1, |p, q| p.id == q.id)
            + needless(&x.2, &y.2, |p, q| p.id == q.id)
            + needless(&x.3, &y.3, |p, q| p.id == q.id);
    }
    (written, vain)
}

/// Test t3367 (shared-events D2; capability `project-format`): one event's edit copies one event, at 1357 and at
/// 13 357 events, as a batch and as a step of a drag; the snapshot the player gets copies none, undo and redo
/// copy none.
#[test]
fn t3367_an_edit_copies_the_event_it_writes() {
    for n in [SMALL, BIG] {
        let mut m = TimelineModel::new(scene(n));
        let id = ClipId(n / 2);
        assert_eq!(clones(|| m.apply(Command::SetGain { id, gain_db: -3.0 }).unwrap()), 1, "{n}: a batch");
        assert_eq!(clones(|| drop(m.doc_arc())), 0, "{n}: the player's snapshot");
        for i in 0..3 {
            let got = clones(|| assert!(m.apply_coalesced(Command::SetGain { id, gain_db: i as f32 }, 7).is_ok()));
            assert_eq!(got, 1, "{n}: step {i} of a drag");
        }
        let preview = |m: &TimelineModel| drop(m.preview(&[Command::SetGain { id, gain_db: 5.0 }]).unwrap());
        assert_eq!(clones(|| preview(&m)), 1, "{n}: a preview");
        assert_eq!(clones(|| m.undo().unwrap()), 0, "{n}: undo");
        assert_eq!(clones(|| m.redo().unwrap()), 0, "{n}: redo");
        // an open band: the rows below it are shifted into the working view and back, and what nobody wrote
        // comes back as the canon's own cells
        assert!(m.expand_band(ClipId(33)));
        let before = m.document();
        m.apply(Command::SetGain { id, gain_db: -9.0 }).unwrap();
        assert_eq!(moved(&before, m.doc()), (1, 0), "{n}: an edit beside an open band");
        m.apply(Command::RemoveClip { id }).unwrap();
        assert_eq!(moved(&before, m.doc()), (0, 0), "{n}: a removal beside an open band");
        m.undo().unwrap();
        // two neighbours in the list at once (a picture and its sound lie side by side), five, and one put in
        for gone in [vec![id, ClipId(id.0 + 1)], (0..5).map(|k| ClipId(id.0 + k)).collect::<Vec<_>>()] {
            m.apply_batch(gone.iter().map(|&id| Command::RemoveClip { id }).collect()).unwrap();
            assert_eq!(moved(&before, m.doc()), (0, 0), "{n}: {} removed beside an open band", gone.len());
            m.undo().unwrap();
        }
        m.collapse_all_bands();
        m.set_editing(Some(MediaId(77)));
        let inner = ClipId(n + 101);
        assert_eq!(clones(|| m.apply(Command::SetGain { id: inner, gain_db: 1.0 }).unwrap()), 1, "{n}: inside a reel");
        assert_eq!(clones(|| drop((m.doc_arc(), m.reel_document()))), 0, "{n}: its documents");
    }
}

/// Test t3368 (shared-events D1; capability `project-format`): sharing is invisible — after edits, undos and redos
/// the text, the Debug-text hashes and the clipboard equal those of the project rebuilt from its text.
#[test]
fn t3368_sharing_is_invisible_to_the_file_and_the_keys() {
    let mut m = TimelineModel::new(scene(SMALL));
    let mv = |id: u64, at: i64| Command::MoveClip { id: ClipId(id), new_start: Tick(at), new_lane: 1 };
    m.apply(mv(101, 9000 * S)).unwrap();
    m.apply(Command::SetFx { id: ClipId(1), fx: vec![fx("blur")] }).unwrap();
    m.undo().unwrap();
    m.apply(Command::InsertTrack { kind: LaneKind::Video, at: 1 , copy_props_of: None }).unwrap();
    m.apply(Command::SetGain { id: ClipId(2), gain_db: -6.0 }).unwrap();
    m.undo().unwrap();
    m.redo().unwrap();
    let p = m.project();
    let text = project_file::to_text(p, None);
    let fresh = project_file::from_text(&text).unwrap().project;
    assert_eq!(*p, fresh);
    assert_eq!(project_file::to_text(&fresh, None), text);
    assert_eq!(format!("{p:?}"), format!("{fresh:?}"));
    for (a, b) in p.clips.cells().iter().zip(fresh.clips.cells()) {
        assert_eq!((a.fp(), hash_debug(&**a)), (b.fp(), b.fp()));
    }
    let block = |p: &Project| serde_json::to_string(&ops::copy_clips(p, &[ClipId(1), ClipId(2), ClipId(9)])).unwrap();
    assert_eq!(block(p), block(&fresh));
}

/// Test t3369 (shared-events D1a): three rows that trade places copy the events on them, no other.
#[test]
fn t3369_a_renumbering_copies_what_it_moves() {
    let mut m = TimelineModel::new(scene(BIG));
    let mut order = m.project().rows();
    let v: Vec<usize> = order.iter().enumerate().filter(|(_, r)| r.0 == LaneKind::Video).map(|(i, _)| i).take(3).collect();
    order.swap(v[0], v[2]);
    let on = |p: &Project| p.clips.iter().filter(|c| c.kind == ClipKind::Video && (c.lane == 0 || c.lane == 2)).count();
    let want = on(m.project()) as u64;
    assert!(want < BIG / 3);
    assert_eq!(clones(|| m.apply(Command::SetLaneOrder { order }).unwrap()), want);
}

/// Every command family, once, on a project of `n` events.
fn commands(n: u64) -> Vec<(&'static str, Vec<Command>)> {
    let id = ClipId;
    let mask = Mask::new(2, "n", MaskShape::Rect { cx: 0.5, cy: 0.5, w: 0.2, h: 0.3, rot: 0.0, round: 0.0 });
    let solid = |r| GeneratorKind::solid(r, 9, 9);
    let mut moved = clip(n + 500, ClipKind::Video, 0, 90_000 * S);
    moved.fx = vec![fx("blur")];
    let mut set = transition(1, 1, 9);
    set.in_offset = Tick(S / 4);
    let mut layer = morpher(1, 0, &[9, 17]);
    layer.strength = 0.5;
    let mut cam = camera(1, 0);
    cam.name = "x".into();
    let curve = || vec![vec![ParamCurve::constant("radius", Tick(0), Tick(S), 2.0, SegShape::Linear)]];
    vec![
        ("AddClip", vec![Command::AddClip(moved)]),
        ("RemoveClip", vec![Command::RemoveClip { id: id(9) }]),
        ("MoveClip", vec![Command::MoveClip { id: id(1), new_start: Tick(80_000 * S), new_lane: 0 }]),
        ("TrimStart", vec![Command::TrimStart { id: id(1), new_start: Tick(S / 2) }]),
        ("TrimEnd", vec![Command::TrimEnd { id: id(1), new_end: Tick(S) }]),
        ("Split", vec![Command::Split { id: id(9), at: Tick(3 * S), new_id: id(n + 600), new_group: None }]),
        ("AddHold", vec![Command::AddHold { id: id(9), at: Tick(3 * S), len: Tick(S), insert: false }]),
        ("SetGain", vec![Command::SetGain { id: id(5), gain_db: -1.0 }]),
        ("SetOpacity", vec![Command::SetOpacity { id: id(5), opacity: 0.5 }]),
        (
            "SetGeometry",
            vec![Command::SetGeometry { id: id(5), geometry: EventGeometry { zoom: 2.0, ..Default::default() }, pos: 0, auto: vec![] }],
        ),
        ("SetFxOff", vec![Command::SetFxOff { id: id(9), off: true }]),
        ("SetReversed", vec![Command::SetReversed { id: id(5), reversed: true }]),
        ("SetFxBypass", vec![Command::SetFxBypass { id: id(9), bypass: vec![true, false] }]),
        ("SetFx", vec![Command::SetFx { id: id(1), fx: vec![FxInstance::slowed_reverb(0.5, 0.3, 80.0)] }]),
        ("SetFxAuto", vec![Command::SetFxAuto { id: id(9), auto: curve() }]),
        ("SetMasks", vec![Command::SetMasks { id: id(9), masks: EventMasks { picture: vec![mask], slots: vec![] } }]),
        (
            "MapFxSlots",
            vec![Command::SetFx { id: id(9), fx: vec![fx("glow"), fx("blur")] }, Command::MapFxSlots { id: id(9), to: vec![Some(1), Some(0)] }],
        ),
        (
            "SetFxIn",
            vec![
                Command::SetFx { id: id(9), fx: vec![fx("blur"), fx("glow"), FxInstance::Merge { mode: MergeMode::Blend(BlendMode::Screen), mix: 1.0 }] },
                Command::SetFxIn {
                    id: id(9),
                    fx_in: vec![
                        Default::default(),
                        fx_graph::SlotInputs { main: fx_graph::FxIn::Source, ..Default::default() },
                        fx_graph::SlotInputs { main: fx_graph::FxIn::Prev, second: Some(fx_graph::FxIn::Slot(0)), matte: None, ..Default::default() },
                    ],
                },
            ],
        ),
        ("SetClipGen", vec![Command::SetClipGen { id: id(17), kind: Some(solid(8)) }]),
        ("ApplyGenToAll", vec![Command::ApplyGenToAll { media: MediaId(2), kind: solid(7), auto: vec![] }]),
        ("SetMediaPath", vec![Command::SetMediaPath { id: MediaId(3), path: "c.mp4".into() }]),
        ("LinkClips", vec![Command::LinkClips { ids: vec![id(3), id(4)], group: GroupId(9) }]),
        ("UnlinkClip", vec![Command::UnlinkClip { id: id(1) }]),
        ("AddTransition", vec![Command::AddTransition(transition(3, 5, 13))]),
        ("SetTransition", vec![Command::SetTransition(set)]),
        ("RemoveTransition", vec![Command::RemoveTransition { id: TransitionId(1) }]),
        ("InsertTrack", vec![Command::InsertTrack { kind: LaneKind::Audio, at: 3 , copy_props_of: None }]),
        ("RemoveTrack", vec![Command::RemoveTrack { kind: LaneKind::Morph, at: 0 }]),
        ("AddMorpher", vec![Command::AddMorpher(morpher(5, 1, &[3]))]),
        ("SetMorpher", vec![Command::SetMorpher(layer)]),
        ("RemoveMorpher", vec![Command::RemoveMorpher { id: MorphId(1) }]),
        ("BakeMorpher", vec![Command::BakeMorpher { id: MorphId(1) }]),
        ("RenameArea", vec![Command::RenameArea { from: "area".into(), to: "other".into() }]),
        ("AddCamera", vec![Command::AddCamera(camera(5, 0))]),
        ("SetCamera", vec![Command::SetCamera(cam)]),
        ("RemoveCamera", vec![Command::RemoveCamera { id: CameraId(1) }]),
        ("AddSequence", vec![Command::AddSequence { id: MediaId(78), name: "two".into() }]),
        ("SetClipMedia", vec![Command::SetClipMedia { id: id(5), media: MediaId(3) }]),
        (
            "SetOverride",
            vec![Command::SetOverride { id: id(33), ov: Box::new(Override::value(PubId(1), ParamValue::Num(4.0))) }],
        ),
        ("UnpublishParam", vec![Command::UnpublishParam { seq: MediaId(77), id: PubId(1) }]),
        ("AddMarker", vec![Command::AddMarker { at: Tick(S), duration: Tick(0) }]),
        ("SetTrackFx", vec![]),
    ]
}

/// Test t3375 (shared-events D1a, D2) and t3370 (D1): every command family, on 13 357 events whose fingerprints
/// were asked: it copies at most the events it writes, leaves every other in its own cell, and a written cell's
/// fingerprint is the hash of what it holds now.
#[test]
fn t3375_no_command_copies_what_it_does_not_write() {
    let p = scene(BIG);
    let asked = |p: &Project| {
        p.clips.cells().iter().for_each(|c| assert_eq!(c.fp(), hash_debug(&**c)));
        p.sequences.iter().flat_map(|s| s.clips.cells()).for_each(|c| assert_eq!(c.fp(), hash_debug(&**c)));
        p.transitions.cells().iter().for_each(|c| assert_eq!(c.fp(), hash_debug(&**c)));
        p.morphers.cells().iter().for_each(|c| assert_eq!(c.fp(), hash_debug(&**c)));
        p.cameras.cells().iter().for_each(|c| assert_eq!(c.fp(), hash_debug(&**c)));
    };
    asked(&p);
    for (name, mut cmds) in commands(BIG) {
        let mut m = TimelineModel::new(p.clone());
        if name == "SetTrackFx" {
            let t = p.tracks[0].id;
            cmds = vec![Command::SetTrackFx { id: t, fx: vec![fx("blur")], bypass: vec![] }];
        }
        let copied = clones(|| drop(m.apply_batch(cmds.clone()).unwrap_or_else(|e| panic!("{name}: {e}"))));
        assert_ne!(*m.project(), p, "{name} did nothing: the check holds vacuously");
        let (written, vain) = moved(&p, m.project());
        assert_eq!(vain, 0, "{name} put {vain} unchanged events into new cells");
        assert!(copied <= written as u64 + 4, "{name} copied {copied} events and wrote {written}");
        assert!(written < 4000, "{name}: {written} events written");
        asked(m.project());
    }
}

/// Test t3275 (shared-events D2): a step of an effect's number copies the event it writes, not its link group: a
/// partner that already holds the speed and the device's half stays the cell it is, and follows when they move.
#[test]
fn t3275_a_group_is_copied_only_where_it_follows() {
    let mut p = scene(SMALL);
    for i in 200..260 {
        p.clips[i].link_group = Some(GroupId(5));
    }
    let id = p.clips[200].id;
    let mut m = TimelineModel::new(p);
    let chain = |r: f64, b: f64| vec![FxInstance::slowed_reverb(r, 0.35, 100.0), FxInstance::plugin_with("blur", &[b, 0.0]).unwrap()];
    m.apply(Command::SetFx { id, fx: chain(0.5, 1.0) }).unwrap();
    let speed = |m: &TimelineModel, i: usize| m.project().clips[i].fx.iter().find_map(FxInstance::warp_rate);
    assert!((200..260).all(|i| speed(&m, i) == Some(0.5)), "the group takes the speed");
    m.apply(Command::SetFx { id, fx: chain(0.5, 2.0) }).unwrap();
    let got = clones(|| m.apply(Command::SetFx { id, fx: chain(0.5, 3.0) }).unwrap());
    assert_eq!(got, 1, "another effect's step copied the group");
    m.apply(Command::SetFx { id, fx: chain(0.6, 3.0) }).unwrap();
    assert!((200..260).all(|i| speed(&m, i) == Some(0.6)), "the group follows the speed");
}

/// Test t3378 (shared-events D4): an event no layer reaches is the event itself, whatever layers its reel holds: a mirrored one
/// whose speed crosses zero stood moved by the cut's anchor as soon as any layer was enabled in the reel.
#[test]
fn t3378_a_layer_elsewhere_does_not_move_a_mirrored_event() {
    let mut p = scene(SMALL);
    let mut c = p.clips[56].clone();
    c.reversed = true;
    c.fx = vec![FxInstance::slowed_reverb(1.0, 0.35, 100.0)];
    let (a, b) = (c.source_in, c.source_in + c.duration);
    let mut rate = ParamCurve::constant("rate", a, b, 1.0, SegShape::Linear);
    rate.keys[1].v = -1.0;
    c.fx_auto = vec![vec![rate]];
    p.clips[56] = c;
    let id = p.clips[56].id;
    let mut none = p.clone();
    none.morphers = Events::new();
    let of = |p: &Project| p.resolve_reel(None, &[]).clips.iter().find(|c| c.id == id).expect("the event").clone();
    assert!(p.morphers.iter().any(|m| m.enabled), "the scene has a layer");
    assert_eq!(of(&p), of(&none));
}
