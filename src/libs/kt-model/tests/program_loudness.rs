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
        settings_explicit: false,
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
        gain_db: 5.5,
        measured: Some(ProgramMeasured { lufs: -19.5, dbtp: 1.0, reached: -14.0, target: -14.0, ceiling: -1.0, gain_db: 5.5, sound: u64::MAX - 1 }),
    });
    q.validate().unwrap();
    assert_eq!(project_file::version_for(&q), project_file::PROJECT_FILE_VERSION_LOUDNESS);
    assert_eq!(project_file::PROJECT_FILE_VERSION_LOUDNESS, 9);
    let t = text(&q);
    assert_eq!(project_file::from_text(&t).unwrap().project, q, "the round trip");
    // a reader of a lower version is told the version: the same text, its number past what is read
    let above = t.replacen("\": 9", &format!("\": {}", project_file::PROJECT_FILE_READS + 1), 1);
    assert_ne!(above, t);
    let refused = format!("{:?}", project_file::from_text(&above).expect_err("a newer format is refused"));
    assert!(refused.contains(&(project_file::PROJECT_FILE_READS + 1).to_string()), "the refusal names the version: {refused}");
    // the target alone and the stage alone raise it too
    let mut only = p.clone();
    only.program = Some(ProgramStage::default());
    assert_eq!(project_file::version_for(&only), 9);

    let mut m = TimelineModel::new(p.clone());
    m.apply(Command::SetLoudness { target: q.loudness }).unwrap();
    m.apply(Command::SetProgram { stage: q.program }).unwrap();
    assert_eq!((m.project().loudness, m.project().program), (q.loudness, q.program));
    let off = LoudnessTarget { standard: LoudnessStandard::Streaming, target_lufs: -20.0, ceiling_dbtp: -1.0 };
    assert!(m.apply(Command::SetLoudness { target: off }).is_err(), "a standard carries its own numbers");
    let deaf = LoudnessTarget { standard: LoudnessStandard::Custom, target_lufs: f64::NAN, ceiling_dbtp: -1.0 };
    assert!(m.apply(Command::SetLoudness { target: deaf }).is_err());
    assert!(m.apply(Command::SetProgram { stage: Some(ProgramStage { gain_db: 99.0, measured: None }) }).is_err());
    m.undo().and_then(|_| m.undo()).unwrap();
    assert_eq!((m.project().loudness, m.project().program), (p.loudness, p.program), "one undo each");

    let mut reels = q.clone();
    reels.sequences.push(Sequence::new(MediaId(7), "R"));
    assert_eq!(reels.reel_as_root(MediaId(7)).unwrap().program, None, "a reel is not the program");
}


/// t4634 (program-loudness-levels 5.4a, spec-features' A2 on K5): until 5.1 removes them, the match marks a file carries
/// round trip and raise the file to 15 by content; a hand edit of a marked gain drops its mark, a rename keeps it; a
/// removed event or track takes its mark. (Nothing makes a mark since the owner's K5: t4503's match half is retired.)
#[test]
fn t4634_the_marks_a_file_carries() {
    kt_plugins_builtin::install();
    let mut p = project();
    p.media.push(MediaRef::new(MediaId(1), "synth:sine"));
    p.ensure_tracks(LaneKind::Audio, 2);
    for (id, start) in [(1u64, 0i64), (2, 4)] {
        let c: ClipEvent = serde_json::from_value(serde_json::json!({
            "id": id, "kind": "audio", "lane": 0, "start": start * 90_000, "duration": 3 * 90_000,
            "source_in": 0, "media": 1, "gain_db": 2.0
        }))
        .unwrap();
        p.clips.push(c);
    }
    p.validate().unwrap();
    let track = p.track_at(LaneKind::Audio, 1).unwrap().id;
    let mark = |target| MatchMark { target, target_lufs: -14.0, measured_lufs: -18.0, gain_before: -2.0, sound: 5 };
    p.matched = vec![mark(MarkTarget::Clip(ClipId(1))), mark(MarkTarget::Clip(ClipId(2))), mark(MarkTarget::Track(track))];
    assert_eq!(project_file::version_for(&p), project_file::PROJECT_FILE_VERSION_MATCH_MARKS);
    let t = text(&p);
    assert_eq!(project_file::from_text(&t).unwrap().project.matched, p.matched, "the file round trip");
    let mut m = TimelineModel::new(p);
    let has = |m: &TimelineModel, target| m.project().matched.iter().any(|k| k.target == target);
    // a hand edit of a marked gain drops its mark, and only its
    m.apply(Command::SetGain { id: ClipId(1), gain_db: 0.5 }).unwrap();
    assert!(!has(&m, MarkTarget::Clip(ClipId(1))), "a hand edit kept the mark");
    assert_eq!(m.project().matched.len(), 2);
    // the track's name is no gain: its mark stays
    let mut named = m.project().track(track).unwrap().props();
    named.name = "Music".into();
    m.apply(Command::SetTrackProps { id: track, props: named }).unwrap();
    assert!(has(&m, MarkTarget::Track(track)), "a rename dropped the track's mark");
    // a removed event or track takes its mark
    m.apply(Command::RemoveClip { id: ClipId(2) }).unwrap();
    assert!(!has(&m, MarkTarget::Clip(ClipId(2))), "a removed event kept its mark");
    m.apply(Command::RemoveTrack { kind: LaneKind::Audio, at: 1 }).unwrap();
    assert!(!has(&m, MarkTarget::Track(track)), "a removed track kept its mark");
}
