//! second-source-input 1.1: a slot's source input — one address for "where from" (the owner's G1). t4395.

use kt_model::fx_graph::SlotInputs;
use kt_model::sources::{Place, SourceAs, SourceOf, SourceRef, SourceWhy};
use kt_model::*;
use kt_time::Tick;

fn clip(id: u64, kind: ClipKind, lane: u32, fx: Vec<FxInstance>) -> ClipEvent {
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
        start: Tick(0),
        duration: Tick(900_000),
        source_in: Tick(0),
        media: MediaId(1),
        gain_db: 0.0,
        reversed: false,
        fx_bypass: vec![],
        fx_auto: vec![],
        fx,
        opacity: 1.0,
        fx_off: false,
        fx_in: Vec::new(),
    }
}

fn fx(id: &str) -> FxInstance {
    kt_plugins_builtin::install();
    FxInstance::plugin(id).unwrap_or_else(|| panic!("{id} is not registered"))
}

/// Two video events on rows 0 and 1, two audio events on rows 0 and 1; event 10 carries a Datamosh, event 20
/// a compressor.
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
    p.clips.push(clip(10, ClipKind::Video, 0, vec![fx("datamosh")]));
    p.clips.push(clip(11, ClipKind::Video, 1, vec![fx("datamosh")]));
    p.clips.push(clip(20, ClipKind::Audio, 0, vec![fx("compressor")]));
    p.clips.push(clip(21, ClipKind::Audio, 1, vec![]));
    p.ensure_tracks(LaneKind::Video, 2);
    p.ensure_tracks(LaneKind::Audio, 2);
    p.validate().expect("scene guard: a legal project");
    p
}

fn with_source(mut p: Project, id: u64, slot: usize, of: SourceOf) -> Project {
    let i = p.clips.iter().position(|c| c.id == ClipId(id)).unwrap();
    let mut c = p.clips[i].clone();
    c.fx_in.resize(slot + 1, SlotInputs::default());
    c.fx_in[slot].source = Some(SourceRef::new(of));
    p.clips[i] = c;
    p
}

/// The project with a compressor on the second audio event too: both audio events can take a key.
fn keyed(mut p: Project) -> Project {
    let i = p.clips.iter().position(|c| c.id == ClipId(21)).unwrap();
    let mut c = p.clips[i].clone();
    c.fx = vec![fx("compressor")];
    p.clips[i] = c;
    p
}

fn why(p: &Project) -> Option<SourceWhy> {
    match p.validate() {
        Err(ProjectError::BadSource(_, _, w)) => Some(w),
        Err(e) => panic!("another refusal: {e}"),
        Ok(()) => None,
    }
}

/// Test t4395: a slot reads a source — an event, a track, a place — of the kind it declares; every other
/// address is refused by name, a cycle through events is refused with its path, and the address survives
/// the project file (format 13).
#[test]
fn t4395_a_slot_reads_a_source_of_its_kind() {
    let video_track = |p: &Project, lane| p.track_at(LaneKind::Video, lane).unwrap().id;
    let audio_track = |p: &Project, lane| p.track_at(LaneKind::Audio, lane).unwrap().id;
    // legal: Datamosh's vectors from another video event, a track, the row below; the key from a sound
    let p = project();
    assert_eq!(why(&with_source(project(), 10, 0, SourceOf::Event(ClipId(11)))), None);
    assert_eq!(why(&with_source(project(), 10, 0, SourceOf::Track(video_track(&p, 1)))), None);
    assert_eq!(why(&with_source(project(), 10, 0, SourceOf::Place(Place::Below(1)))), None);
    assert_eq!(why(&with_source(project(), 20, 0, SourceOf::Event(ClipId(21)))), None);
    assert_eq!(why(&with_source(project(), 20, 0, SourceOf::Track(audio_track(&p, 1)))), None);
    // the kinds: a sound into a picture input and the reverse
    assert_eq!(why(&with_source(project(), 10, 0, SourceOf::Event(ClipId(21)))), Some(SourceWhy::WrongKind));
    assert_eq!(why(&with_source(project(), 20, 0, SourceOf::Track(video_track(&p, 1)))), Some(SourceWhy::WrongKind));
    // a slot whose kind declares no source
    let mut q = project();
    let i = q.clips.iter().position(|c| c.id == ClipId(21)).unwrap();
    let mut c = q.clips[i].clone();
    c.fx = vec![fx("gain")];
    q.clips[i] = c;
    assert_eq!(why(&with_source(q, 21, 0, SourceOf::Event(ClipId(20)))), Some(SourceWhy::NotDeclared));
    // not an instance; an event of ANOTHER timeline (a composition's insides are reached through its instance)
    assert_eq!(why(&with_source(project(), 10, 0, SourceOf::Instance(ClipId(11)))), Some(SourceWhy::NotAnInstance));
    let mut inner = project();
    let mut seq = Sequence::new(MediaId(100), "Piece");
    seq.clips.push(clip(30, ClipKind::Video, 0, vec![]));
    inner.sequences.push(seq);
    assert_eq!(why(&with_source(inner, 10, 0, SourceOf::Event(ClipId(30)))), Some(SourceWhy::OutsideReel));
    // a composition instance as a PICTURE source: refused by name (its picture is not read yet), however it is
    // named — as an instance or as the event it is; the key (a sound) takes one
    let mut placed = project();
    let mut seq = Sequence::new(MediaId(100), "Piece");
    seq.clips.push(clip(31, ClipKind::Video, 0, vec![]));
    placed.sequences.push(seq);
    let mut inst = clip(12, ClipKind::Video, 1, vec![]);
    inst.media = MediaId(100);
    inst.start = Tick(1_000_000);
    placed.clips.push(inst);
    let mut ainst = clip(22, ClipKind::Audio, 1, vec![]);
    ainst.media = MediaId(100);
    ainst.start = Tick(1_000_000);
    placed.clips.push(ainst);
    // the COMMAND that sets it refuses; a project that holds one (an edit elsewhere made the event an instance)
    // is not refused for it — it reads nothing, as a gone source does
    let set = |p: &Project, id: u64, of: SourceOf| {
        let mut m = TimelineModel::new(p.clone());
        let fx_in = vec![SlotInputs { source: Some(SourceRef::new(of)), ..Default::default() }];
        m.apply(Command::SetFxIn { id: ClipId(id), fx_in })
    };
    for of in [SourceOf::Instance(ClipId(12)), SourceOf::Event(ClipId(12))] {
        match set(&placed, 10, of) {
            Err(CommandError::InvalidClip(ProjectError::BadSource(_, _, SourceWhy::InstancePicture))) => {}
            other => panic!("{of:?}: an instance's picture was accepted as the vectors: {other:?}"),
        }
        assert_eq!(why(&with_source(placed.clone(), 10, 0, of)), None, "{of:?}: validate refused a stored source");
    }
    assert_eq!(why(&with_source(placed, 20, 0, SourceOf::Instance(ClipId(22)))), None);
    // an address that names nothing NOW is no refusal (it reads nothing there): a place above the top row, a
    // number past the last, a deleted event — moving the event or deleting its source stays possible
    assert_eq!(why(&with_source(project(), 10, 0, SourceOf::Place(Place::Above(1)))), None);
    assert_eq!(why(&with_source(project(), 10, 0, SourceOf::Place(Place::Number(7)))), None);
    assert_eq!(why(&with_source(project(), 10, 0, SourceOf::Event(ClipId(999)))), None);
    // a cycle: 20's key reads 21, 21's key reads the row that holds 20 (two Datamosh reading each other are none: a
    // stream reads its source only up to the source's own stream slot, t3654)
    let cyc = with_source(with_source(keyed(project()), 20, 0, SourceOf::Event(ClipId(21))), 21, 0, SourceOf::Place(Place::Above(1)));
    match cyc.validate() {
        Err(ProjectError::SourceCycle(path)) => {
            assert!(path.contains(&ClipId(20)) && path.contains(&ClipId(21)), "the path names both: {path:?}")
        }
        other => panic!("a cycle was not refused: {other:?}"),
    }
    // the file: format 13, the address back as it was, `Raw` kept
    let mut f = with_source(project(), 10, 0, SourceOf::Event(ClipId(11)));
    let i = f.clips.iter().position(|c| c.id == ClipId(10)).unwrap();
    let mut c = f.clips[i].clone();
    c.fx_in[0].source = Some(SourceRef { of: SourceOf::Event(ClipId(11)), as_: SourceAs::Raw });
    f.clips[i] = c;
    assert_eq!(project_file::version_for(&f), project_file::PROJECT_FILE_VERSION_SOURCES);
    let back = project_file::from_text(&project_file::to_text(&f, None)).expect("the file reads back").project;
    let src = back.clips.iter().find(|c| c.id == ClipId(10)).unwrap().fx_in[0].source;
    assert_eq!(src, Some(SourceRef { of: SourceOf::Event(ClipId(11)), as_: SourceAs::Raw }));
    // a project with no source stays at its former format
    assert!(project_file::version_for(&project()) < project_file::PROJECT_FILE_VERSION_SOURCES);
}

/// Test t4395 (a generator's "Hears"): a reactive generator's event hears a SOUND source — an audio event, an
/// audio track, an audio track by number; a picture source is refused, and "the row above" from a picture event
/// names no audio row. A new reactive event hears the first audio track (the former `track` row's default).
#[test]
fn t4395_a_reactive_generator_hears_a_sound_source() {
    kt_plugins_builtin::install();
    let mut p = project();
    p.media.push(MediaRef::new(MediaId(2), "gen:waveform"));
    let mut m = TimelineModel::new(p);
    let mut g = clip(40, ClipKind::Video, 0, vec![]);
    g.media = MediaId(2);
    g.start = Tick(1_000_000);
    m.apply(Command::AddClip(g)).expect("a reactive event is added");
    let heard = |m: &TimelineModel| m.project().clips.iter().find(|c| c.id == ClipId(40)).unwrap().gen_source;
    assert_eq!(heard(&m), Some(SourceRef::new(SourceOf::Place(Place::Number(0)))), "a new reactive event hears nothing");
    let hearing = |of: SourceOf| {
        let mut p = m.project().clone();
        let i = p.clips.iter().position(|c| c.id == ClipId(40)).unwrap();
        let mut c = p.clips[i].clone();
        c.gen_source = Some(SourceRef::new(of));
        p.clips[i] = c;
        why(&p)
    };
    let audio = m.project().track_at(LaneKind::Audio, 1).unwrap().id;
    let video = m.project().track_at(LaneKind::Video, 1).unwrap().id;
    assert_eq!(hearing(SourceOf::Event(ClipId(21))), None);
    assert_eq!(hearing(SourceOf::Track(audio)), None);
    assert_eq!(hearing(SourceOf::Place(Place::Number(1))), None);
    assert_eq!(hearing(SourceOf::Track(video)), Some(SourceWhy::WrongKind));
    assert_eq!(hearing(SourceOf::Event(ClipId(11))), Some(SourceWhy::WrongKind));
    assert_eq!(hearing(SourceOf::Place(Place::Above(1))), Some(SourceWhy::NoSuchPlace));
    // a kind that hears nothing declares no source
    let mut p = m.project().clone();
    let i = p.clips.iter().position(|c| c.id == ClipId(10)).unwrap();
    let mut c = p.clips[i].clone();
    c.gen_source = Some(SourceRef::new(SourceOf::Track(audio)));
    p.clips[i] = c;
    assert_eq!(why(&p), Some(SourceWhy::NotDeclared));
}

/// Test t4395 (found-defects 1109): a morpher patch's wiring survives the project file — its slots' sources and
/// its branches. `MorphPatch`'s own reader dropped `video_in`/`audio_in`, so every reopen lost them.
#[test]
fn t4395_a_patch_keeps_its_wiring_in_the_file() {
    let mut p = project();
    p.ensure_tracks(LaneKind::Morph, 1);
    let mut patch = MorphPatch { video_fx: vec![fx("datamosh")], ..Default::default() };
    patch.video_in = vec![SlotInputs { source: Some(SourceRef::new(SourceOf::Place(Place::Below(1)))), ..Default::default() }];
    p.morphers.push(MorpherEvent {
        id: MorphId(1),
        lane: 0,
        start: Tick(0),
        duration: Tick(90_000),
        targets: MorphTargets::Clips { ids: vec![ClipId(10)] },
        patch,
        timed: true,
        strength: 1.0,
        fade_in: Tick::ZERO,
        fade_out: Tick::ZERO,
        enabled: true,
    });
    p.validate().unwrap();
    let back = project_file::from_text(&project_file::to_text(&p, None)).expect("the file reads back").project;
    let m = back.morphers.iter().next().unwrap();
    assert_eq!(m.patch.video_in.first().and_then(|i| i.source).map(|s| s.of), Some(SourceOf::Place(Place::Below(1))), "the patch's wiring was lost");
}

/// Test t3654 (found-defects 1163, the owner's kkt-26.12.07 J7: his project failed to import, "a source reads its own
/// event back"; spec-engine's R1–R3): the cycle check follows what plays. A read of a row reaches only the events the
/// reader meets in time; a stream kind reads its source only up to the source's own stream slot; a raw read takes the
/// decoded material. Two events reading each other's rows are refused only when each reads the other's whole result
/// at a moment they share.
#[test]
fn t3654_a_source_cycle_is_only_what_plays_as_one() {
    // 10 and 11 carry a Datamosh each (a stream) and read each other's rows; 11 starts `at`
    let moshed = |at: i64| {
        let mut p = with_source(with_source(project(), 10, 0, SourceOf::Place(Place::Below(1))), 11, 0, SourceOf::Place(Place::Above(1)));
        let i = p.clips.iter().position(|c| c.id == ClipId(11)).unwrap();
        let mut c = p.clips[i].clone();
        c.start = Tick(at);
        p.clips[i] = c;
        p
    };
    let ten = 900_000; // the events' length: 10 s
    moshed(ten + 60 * 90_000).validate().expect("a minute apart (the owner's project): refused");
    moshed(ten + 5 * 90_000).validate().expect("5 s apart, never meeting: refused");
    moshed(0).validate().expect("two Datamosh together reading each other's rows: refused, though each reads the other only before its stream");
    // the same through the compressor's key, which takes its source whole: together it is a cycle, apart it is none
    let keyed_rows = |at: i64, raw: bool| {
        let mut p = with_source(with_source(keyed(project()), 20, 0, SourceOf::Place(Place::Below(1))), 21, 0, SourceOf::Place(Place::Above(1)));
        let i = p.clips.iter().position(|c| c.id == ClipId(21)).unwrap();
        let mut c = p.clips[i].clone();
        c.start = Tick(at);
        if raw {
            c.fx_in[0].source = Some(SourceRef { of: SourceOf::Place(Place::Above(1)), as_: SourceAs::Raw });
        }
        p.clips[i] = c;
        p
    };
    match keyed_rows(0, false).validate() {
        Err(ProjectError::SourceCycle(path)) => assert!(path.contains(&ClipId(20)) && path.contains(&ClipId(21)), "{path:?}"),
        other => panic!("two keys reading each other's rows together were not refused: {other:?}"),
    }
    keyed_rows(ten, false).validate().expect("two keys that only touch, never meeting: refused");
    // spec-engine's C1: a crossfade into 21 at the touching point plays 21 from before its start, where 20 still sounds:
    // the two keys read each other at a moment they share, and that is a cycle
    let mut x = keyed_rows(ten, false);
    let i = x.clips.iter().position(|c| c.id == ClipId(21)).unwrap();
    let mut c = x.clips[i].clone();
    c.source_in = Tick(90_000);
    x.clips[i] = c;
    let mut before = x.clips[x.clips.iter().position(|c| c.id == ClipId(21)).unwrap()].clone();
    before.id = ClipId(23);
    before.fx = Vec::new();
    before.fx_in = Vec::new();
    before.start = Tick(0);
    x.clips.push(before);
    x.transitions.push(TransitionEvent {
        id: TransitionId(1),
        a: Some(ClipId(23)),
        b: Some(ClipId(21)),
        in_offset: Tick(9_000),
        out_offset: Tick(9_000),
        kind: Default::default(),
        audio: Default::default(),
        auto: Vec::new(),
        invert: false,
    });
    match x.validate() {
        Err(ProjectError::SourceCycle(path)) => assert!(path.contains(&ClipId(20)) && path.contains(&ClipId(21)), "{path:?}"),
        other => panic!("a crossfade's handle that meets the other key was not refused: {other:?}"),
    }
    keyed_rows(0, true).validate().expect("a raw read closed a cycle");
    // the command that sets the second source on a project that holds the first
    let mut m = TimelineModel::new(with_source(moshed(ten + 60 * 90_000), 11, 0, SourceOf::Place(Place::Above(1))));
    let fx_in = vec![SlotInputs { source: Some(SourceRef::new(SourceOf::Place(Place::Below(1)))), ..Default::default() }];
    m.apply(Command::SetFxIn { id: ClipId(10), fx_in }).expect("setting the source was refused");
}
