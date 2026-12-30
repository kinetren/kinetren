//! loudness-norms (project-format): the loudness target and the program stage in the file.

use kt_model::*;

fn project() -> Project {
    Project::new(ProjectSettings {
        fps: 30,
        width: 320,
        height: 180,
        sample_rate: 48000,
        pitch_engine: Default::default(),
        default_shape: Default::default(),
        conform: Default::default(),
        settings_explicit: false, precision: Default::default(),
    })
}

fn text(p: &Project) -> String {
    project_file::to_text(p, None)
}

/// t3966: the target and the stage round trip and raise the format to 9 by content; a project at the
/// defaults writes not a byte more; a reader of the former version refuses; the commands refuse what is
/// out of range and undo; a reel standing as the root has no program.
#[test]
fn t3966_the_loudness_is_written_by_content() {
    kt_plugins_builtin::install();
    let p = project();
    assert_eq!(project_file::version_for(&p), 1, "the defaults keep format 1");
    let plain = text(&p);
    assert!(!plain.contains("loudness") && !plain.contains("program"), "the defaults are written: {plain}");

    let mut q = p.clone();
    q.loudness = LoudnessTarget::of(LoudnessStandard::Streaming);
    q.program = Some(ProgramStage {
        trim_db: 0.0,
        measured: Some(ProgramMeasured { lufs: -19.5, dbtp: 1.0, reached: -14.0, target: -14.0, ceiling: -1.0, gain_db: 5.5, sound: u64::MAX - 1 }),
    });
    q.validate().unwrap();
    // the stage's new form has no `gain_db` row: a build of 19 or older would fail to parse the
    // file instead of refusing it - the version is what tells it (program-loudness-levels D16)
    assert_eq!(project_file::version_for(&q), project_file::PROJECT_FILE_VERSION_LEVELS);
    let t = text(&q);
    assert_eq!(project_file::from_text(&t).unwrap().project, q, "the round trip");
    // a reader of a lower version is told the version: the same text, its number past what is read
    let above = t.replacen(
        &format!("\": {}", project_file::PROJECT_FILE_VERSION_LEVELS),
        &format!("\": {}", project_file::PROJECT_FILE_READS + 1),
        1,
    );
    assert_ne!(above, t);
    let refused = format!("{:?}", project_file::from_text(&above).expect_err("a newer format is refused"));
    assert!(refused.contains(&(project_file::PROJECT_FILE_READS + 1).to_string()), "the refusal names the version: {refused}");
    // the stage alone raises it too: the loudness target alone still raises only its own
    let mut only = p.clone();
    only.program = Some(ProgramStage::default());
    assert_eq!(project_file::version_for(&only), project_file::PROJECT_FILE_VERSION_LEVELS);
    let mut loud_only = p.clone();
    loud_only.loudness = LoudnessTarget::of(LoudnessStandard::Streaming);
    assert_eq!(project_file::version_for(&loud_only), project_file::PROJECT_FILE_VERSION_LOUDNESS);

    let mut m = TimelineModel::new(p.clone());
    m.apply(Command::SetLoudness { target: q.loudness }).unwrap();
    m.apply(Command::SetProgram { stage: q.program }).unwrap();
    assert_eq!((m.project().loudness, m.project().program), (q.loudness, q.program));
    let off = LoudnessTarget { standard: LoudnessStandard::Streaming, target_lufs: -20.0, ceiling_dbtp: -1.0 };
    assert!(m.apply(Command::SetLoudness { target: off }).is_err(), "a standard carries its own numbers");
    let deaf = LoudnessTarget { standard: LoudnessStandard::Custom, target_lufs: f64::NAN, ceiling_dbtp: -1.0 };
    assert!(m.apply(Command::SetLoudness { target: deaf }).is_err());
    assert!(m
        .apply(Command::SetProgram {
            stage: Some(ProgramStage {
                trim_db: 0.0,
                measured: Some(ProgramMeasured { lufs: -14.0, dbtp: 1.0, reached: -14.0, target: -14.0, ceiling: -1.0, gain_db: 99.0, sound: 3 }),
            }),
        })
        .is_err(), "the computed gain is held in PROGRAM_GAIN_DB");
    m.undo().and_then(|_| m.undo()).unwrap();
    assert_eq!((m.project().loudness, m.project().program), (p.loudness, p.program), "one undo each");

    let mut reels = q.clone();
    reels.sequences.push(Sequence::new(MediaId(7), "R"));
    assert_eq!(reels.reel_as_root(MediaId(7)).unwrap().program, None, "a reel is not the program");
}

/// t4540 (program-loudness-levels 5.1, D10/D17): two layers on every level — the door adds the
/// computed part while auto-level is on, a mute stays a mute, the sum is held at the event's top;
/// `SetLevels` never writes the person's field and `SetGain` never touches the list; a project
/// without levels keeps its version.
#[test]
fn t4540_two_layers_computed_and_the_persons() {
    kt_plugins_builtin::install();
    let mut p = project();
    p.media.push(MediaRef::new(MediaId(1), "synth:sine"));
    p.ensure_tracks(LaneKind::Audio, 1);
    let c: ClipEvent = serde_json::from_value(serde_json::json!({
        "id": 1, "kind": "audio", "lane": 0, "start": 0, "duration": 3 * 90_000,
        "source_in": 0, "media": 1, "gain_db": 0.0
    }))
    .unwrap();
    p.clips.push(c);
    p.validate().unwrap();
    assert!(
        project_file::version_for(&p) < project_file::PROJECT_FILE_VERSION_LEVELS,
        "no levels: no bump"
    );

    let level = |db: f64| Level {
        target: LevelTarget::Clip(ClipId(1)),
        off: false,
        aim_lu: 0.0,
        computed: Some(Computed { db, measured_lufs: -17.0, aim_lufs: -14.0, sound: 7, held: false }),
    };
    let heard = |p: &Project| {
        p.resolve_reel(None, &[]).clips.iter().find(|c| c.id == ClipId(1)).unwrap().gain_db
    };

    let mut m = TimelineModel::new(p.clone());
    m.apply(Command::SetLevels { auto_level: true, levels: vec![level(-3.0)], reels: vec![] }).unwrap();
    assert!(m.project().auto_level, "the switch is on");
    let g = heard(m.project());
    assert!((g - (-3.0)).abs() < 1e-4, "the door adds the computed part: {g}");
    assert_eq!(
        m.project().clips.iter().find(|c| c.id == ClipId(1)).unwrap().gain_db,
        0.0,
        "the person's field is not written by SetLevels (nothing baked)"
    );

    // a mute stays a mute: the person's floor wins over the computed part
    m.apply(Command::SetGain { id: ClipId(1), gain_db: -60.0 }).unwrap();
    assert_eq!(heard(m.project()), -60.0, "a mute stays a mute");

    // the sum is held at the event's top
    m.apply(Command::SetGain { id: ClipId(1), gain_db: 3.0 }).unwrap();
    m.apply(Command::SetLevels { auto_level: true, levels: vec![level(10.0)], reels: vec![] }).unwrap();
    let g = heard(m.project());
    assert!((g - kt_model::EVENT_GAIN_TOP_DB).abs() < 1e-3, "held at the top: {g}");

    // SetGain edits the person's part and never touches the list
    let levels_before = m.project().levels.clone();
    m.apply(Command::SetGain { id: ClipId(1), gain_db: 1.0 }).unwrap();
    assert_eq!(m.project().levels, levels_before, "SetGain never touches the list");

    // the ON action is one undo step (D12): a fresh model, the switch on — and one undo turns it
    // off WITH its levels; redo hears it at once
    let mut m2 = TimelineModel::new(p.clone());
    m2.apply(Command::SetLevels { auto_level: true, levels: vec![level(-3.0)], reels: vec![] }).unwrap();
    assert!(m2.project().auto_level);
    m2.undo().unwrap();
    assert!(!m2.project().auto_level, "the ON step's undo turns it off with its levels");
    assert!(m2.project().levels.is_empty());
    m2.redo().unwrap();
    assert!(m2.project().auto_level, "redo hears it at once");
}

/// t4545 (program-loudness-levels 5.1, D14/D17): "Not leveled" — the computed part goes, the
/// person's part stays, and the state survives a re-`SetLevels`, Undo and the file (format 20 by
/// content).
#[test]
fn t4545_not_leveled_survives() {
    kt_plugins_builtin::install();
    let mut p = project();
    p.media.push(MediaRef::new(MediaId(1), "synth:sine"));
    p.ensure_tracks(LaneKind::Audio, 1);
    let c: ClipEvent = serde_json::from_value(serde_json::json!({
        "id": 1, "kind": "audio", "lane": 0, "start": 0, "duration": 3 * 90_000,
        "source_in": 0, "media": 1, "gain_db": 2.0
    }))
    .unwrap();
    p.clips.push(c);
    p.validate().unwrap();

    let mut m = TimelineModel::new(p.clone());
    let level = |db: f64| Level {
        target: LevelTarget::Clip(ClipId(1)),
        off: false,
        aim_lu: 0.0,
        computed: Some(Computed { db, measured_lufs: -17.0, aim_lufs: -14.0, sound: 7, held: false }),
    };
    m.apply(Command::SetLevels { auto_level: true, levels: vec![level(-3.0)], reels: vec![] }).unwrap();
    let heard = |p: &Project| {
        p.resolve_reel(None, &[]).clips.iter().find(|c| c.id == ClipId(1)).unwrap().gain_db
    };
    assert!((heard(m.project()) - (-1.0)).abs() < 1e-4, "heard: 2.0 + (-3.0)");

    // "Not leveled": the computed part goes, the person's part stays
    m.apply(Command::SetLevels {
        auto_level: true,
        levels: vec![Level {
            target: LevelTarget::Clip(ClipId(1)),
            off: true,
            aim_lu: 0.0,
            computed: None,
        }],
        reels: vec![],
    })
    .unwrap();
    assert_eq!(heard(m.project()), 2.0, "off: the person's part alone is heard");

    // the model stores what the job says: a fresh computed list under the off stays unheard (the
    // job itself keeps the mark — 5.2)
    m.apply(Command::SetLevels { auto_level: true, levels: vec![level(-4.0)], reels: vec![] }).unwrap();
    m.apply(Command::SetLevels {
        auto_level: true,
        levels: vec![Level {
            target: LevelTarget::Clip(ClipId(1)),
            off: true,
            aim_lu: 0.0,
            computed: Some(Computed { db: -4.0, measured_lufs: -17.0, aim_lufs: -14.0, sound: 9, held: false }),
        }],
        reels: vec![],
    })
    .unwrap();
    assert_eq!(heard(m.project()), 2.0, "the off keeps the computed part unheard");

    // Undo lands on the previous state and back
    m.undo().unwrap();
    assert!((heard(m.project()) - (-2.0)).abs() < 1e-4, "undo of the off: the computed heard again");
    m.redo().unwrap();
    assert_eq!(heard(m.project()), 2.0);

    // the file: format 20 by content, the off round-trips
    let q = m.project().clone();
    assert_eq!(project_file::version_for(&q), project_file::PROJECT_FILE_VERSION_LEVELS);
    assert_eq!(project_file::PROJECT_FILE_VERSION_LEVELS, 20);
    let text = text(&q);
    let back = project_file::from_text(&text).unwrap().project;
    assert_eq!(back.levels, q.levels, "the levels round trip");
    assert!(back.levels[0].off, "the off survives the file");
}
