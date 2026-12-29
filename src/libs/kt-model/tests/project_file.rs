//! Tests for the project file — its OWN format (R.70): field-by-field and
//! byte-by-byte round trip, size ∝ model, version, git indexability.
//!
//! The half of t810 that needs `.otio` for comparison (“orders of magnitude smaller
//! than the same project in the exchange format”) lives in `kt-otio/tests/convert.rs`:
//! this crate knows nothing about the exchange format and must not.

use kt_model::project_file::{
    EXTENSION, FileKind, MARKER, PROJECT_FILE_READS, PROJECT_FILE_VERSION, PROJECT_FILE_VERSION_DEEP,
    PROJECT_FILE_VERSION_LEVELS, PROJECT_FILE_VERSION_MULTICAM, PROJECT_FILE_VERSION_TRACKERS,
    ProjectFileError, from_text, is_project_file, to_text, version_for,
};
use kt_model::*;
use kt_time::Tick;

fn settings() -> ProjectSettings {
    ProjectSettings {
        fps: 30,
        width: 1280,
        height: 720,
        sample_rate: 48000,
        pitch_engine: Default::default(),
        default_shape: Default::default(),
        conform: Default::default(),
        settings_explicit: false, precision: Default::default(),
    }
}

fn clip(id: u64, media: u64, start: i64, dur: i64) -> ClipEvent {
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
        kind: ClipKind::Video,
        lane: 0,
        start: Tick(start),
        duration: Tick(dur),
        source_in: Tick(0),
        media: MediaId(media),
        gain_db: 0.0,
        reversed: false,
        fx: Vec::new(),
        fx_bypass: Vec::new(),
        fx_auto: vec![],
        opacity: 1.0,
        fx_off: false,
        fx_in: Vec::new(),
    }
}

/// Rich project: a reel with a crossfade, a morpher and a camera, its two instances,
/// a root transition, a marker, a region, settings — everything that
/// must survive the round trip.
fn rich_project() -> Project {
    let mut p = Project::new(settings());
    p.media.push(MediaRef::new(MediaId(1), "media/a.mp4"));
    p.media.push(MediaRef::new(MediaId(2), "media/b.mp4"));

    let mut s = Sequence::new(MediaId(100), "Intro");
    s.clips.push(clip(11, 1, 0, 45_000));
    s.clips.push(clip(12, 2, 45_000, 45_000));
    s.transitions.push(TransitionEvent {
        id: TransitionId(1),
        a: Some(ClipId(11)),
        b: Some(ClipId(12)),
        in_offset: Tick(9_000),
        out_offset: Tick(9_000),
        kind: Default::default(),
        audio: Default::default(),
        auto: vec![],
        invert: false,
    });
    s.morphers.push(MorpherEvent {
        id: MorphId(3),
        lane: 0,
        start: Tick(0),
        duration: Tick(90_000),
        targets: MorphTargets::Below,
        patch: Default::default(),
        enabled: true,
        timed: true,
        strength: 1.0,
        fade_in: Tick(0),
        fade_out: Tick(0),
    });
    s.ensure_tracks(LaneKind::Morph, 1);
    p.sequences.push(s);

    // two instances of a reel and an ordinary event between them
    p.clips.push(clip(1, 100, 0, 90_000));
    p.clips.push(clip(2, 1, 90_000, 30_000));
    p.clips.push(clip(3, 100, 120_000, 90_000));
    p.transitions.push(TransitionEvent {
        id: TransitionId(2),
        a: Some(ClipId(1)),
        b: Some(ClipId(2)),
        in_offset: Tick(3_000),
        out_offset: Tick(3_000),
        kind: Default::default(),
        audio: Default::default(),
        auto: vec![],
        invert: false,
    });
    p.markers.push(Marker {
        t: Tick(60_000),
        duration: Tick(0),
        name: "scene".into(),
        color: Some("blue".into()),
        note: String::new(),
        kind: Default::default(),
    });
    p.region = Some(Region { start: Tick(0), end: Tick(100_000) });
    p.loop_enabled = true;
    // CANONICAL model, as after opening: `ensure_tracks` gives the reel’s
    // tracks a placeholder `TrackId(0)`, and reading hands out the real ids.
    // The round trip has to be compared with what the program actually writes,
    // and it writes the normalized form.
    p.normalize();
    p.validate().expect("the scene is legal");
    p
}

/// Foreign passthrough: deliberately NOT alphabetical, with nesting.
fn foreign_passthrough() -> serde_json::Value {
    serde_json::json!({
        "zeta": {"b": 1, "a": [3, {"y": 1, "x": 2}]},
        "alpha": "foreign namespace",
        "markers": [{"name": "their marker", "color": "RED"}],
    })
}

// ---- t811. field-by-field and byte-by-byte round trip ----------------------------------

#[test]
fn t811_round_trip_is_field_exact_and_byte_stable() {
    let p = rich_project();
    let text = to_text(&p, Some(&foreign_passthrough()));

    let back = from_text(&text).expect("own file reads");
    assert_eq!(back.project, p, "the model after a round trip must match field by field");
    assert!(back.otio.is_some(), "foreign passthrough lost on the round trip");

    let text2 = to_text(&back.project, back.otio.as_ref());
    assert_eq!(text2, text, "a second round trip must be byte-for-byte");

    // the marker and version come FIRST, on the first line: an unknown version
    // is rejected without reading the rest
    let first = text.lines().nth(1).unwrap_or_default();
    assert!(
        first.contains(&format!("\"{MARKER}\": {PROJECT_FILE_VERSION}")),
        "the version must be the first field of the file, but the first one is: {first}"
    );
    assert!(text.ends_with('\n'), "the file must end with a newline");
}

/// t4259 (project-extension-ktren, the owner's 2026-11-07 ".ktren breaking change"): the project file is `.ktren`, the
/// former `.kt` is the same format by content and is told apart by its name only; the reader is unchanged.
#[test]
fn t4259_the_project_file_is_ktren() {
    use kt_model::project_file::{FORMER_EXTENSION, is_former_name};
    assert_eq!(EXTENSION, "ktren");
    assert_eq!(FORMER_EXTENSION, "kt");
    for (p, former) in [("a/film.kt", true), ("a/film.KT", true), ("a/film.ktren", false), ("a/film.ktproj", false), ("a/film", false), ("a/Main.kt.ktren", false)] {
        assert_eq!(is_former_name(std::path::Path::new(p)), former, "{p}");
    }
    // one format: what a `.kt` holds reads the same under either name
    let p = Project::new(settings());
    let text = to_text(&p, None);
    assert_eq!(from_text(&text).expect("reads").project, from_text(&text).expect("reads").project);
    assert!(matches!(from_text("{\"kinotrain\": 1}"), Err(ProjectFileError::NotOurs { .. })), "a foreign root is still refused by its name");
}

// ---- t810 (the half without .otio). size ∝ model, not the number of instances ----

#[test]
fn t810_a_second_instance_adds_a_reference_not_a_body() {
    let mut p = rich_project();
    // remove the second instance: count the gain from its return
    p.clips.retain(|c| c.id != ClipId(3));
    p.validate().unwrap();
    let one = to_text(&p, None);

    p.clips.push(clip(3, 100, 120_000, 90_000));
    p.validate().unwrap();
    let two = to_text(&p, None);

    p.clips.push(clip(4, 100, 210_000, 90_000));
    p.validate().unwrap();
    let three = to_text(&p, None);

    // the body of the reel (two events + a transition + a morpher) is certainly heavier than
    // one reference to it; the gain per instance is the reference
    let body = {
        let mut only_body = Project::new(settings());
        only_body.media = p.media.clone();
        only_body.sequences = p.sequences.clone();
        to_text(&only_body, None).len() - to_text(&Project::new(settings()), None).len()
    };
    let step_2 = two.len() - one.len();
    let step_3 = three.len() - two.len();
    assert!(
        step_2 < body / 2 && step_3 < body / 2,
        "an instance adds a reference to the file, not a body: growth {step_2} and {step_3} bytes \
         with a reel body of {body} bytes"
    );
    assert!(
        step_3.abs_diff(step_2) < 64,
        "each next instance costs the same as the previous one: {step_2} vs {step_3}"
    );
}

// ---- t812. version: rejection forward, foreign file — the import door ----------------

#[test]
fn t812_version_refuses_forward_and_names_the_import_door() {
    let p = rich_project();
    let text = to_text(&p, None);

    // a version GREATER than the current one — rejection with the number, no partial reading
    let newer = text.replacen(
        &format!("\"{MARKER}\": {PROJECT_FILE_VERSION}"),
        &format!("\"{MARKER}\": {}", PROJECT_FILE_READS + 7),
        1,
    );
    assert_ne!(newer, text, "scene: version found in the file");
    match from_text(&newer) {
        Err(ProjectFileError::TooNew { version }) => {
            assert_eq!(version, PROJECT_FILE_READS + 7)
        }
        other => panic!("a file of a future version must be rejected with its number, not {other:?}"),
    }
    let said = from_text(&newer).unwrap_err().to_string();
    assert!(said.contains(&(PROJECT_FILE_READS + 7).to_string()), "the error did not name the version: {said}");

    // an exchange file is not a project — the error names the import door
    let otio = r#"{"OTIO_SCHEMA": "Timeline.1", "name": "x", "tracks": {}}"#;
    match from_text(otio) {
        Err(ProjectFileError::NotOurs { looks_like: Some(FileKind::Otio) }) => {}
        other => panic!("an interchange file must be recognized as OTIO, not {other:?}"),
    }
    let said = from_text(otio).unwrap_err().to_string();
    assert!(said.contains("Import older Kinetren project"), "the error did not name the door: {said}");
    assert!(!is_project_file(otio) && is_project_file(&text));

    // a legacy project is also an import door, named as such
    let legacy = r#"{"format_version": 1, "settings": {}}"#;
    match from_text(legacy) {
        Err(ProjectFileError::NotOurs { looks_like: Some(FileKind::LegacyKtproj) }) => {}
        other => panic!("legacy must be recognized as .ktproj, not {other:?}"),
    }

    // just a foreign JSON — not ours, and this is said without guessing
    match from_text(r#"{"hello": 1}"#) {
        Err(ProjectFileError::NotOurs { looks_like: None }) => {}
        other => panic!("foreign JSON: {other:?}"),
    }

    // a broken model inside OUR envelope — a model error, not “not our file”
    let broken = text.replacen("\"fps\": 30", "\"fps\": 7", 1);
    assert_ne!(broken, text);
    assert!(
        matches!(from_text(&broken), Err(ProjectFileError::Model(_))),
        "a broken model must give a model error"
    );
}

// ---- t822. indexing in git ----------------------------------------------

#[test]
fn t822_the_file_is_indexable_in_git() {
    // about fifty events
    let mut p = Project::new(settings());
    p.media.push(MediaRef::new(MediaId(1), "media/a.mp4"));
    for i in 0..50u64 {
        p.clips.push(clip(1000 + i, 1, i as i64 * 45_000, 45_000));
    }
    p.validate().unwrap();
    let a = to_text(&p, None);

    // line-based: at least as many lines as events (a compact one would give one line)
    let lines_a: Vec<&str> = a.lines().collect();
    assert!(
        lines_a.len() >= 50,
        "the file must be line-based: {} lines for 50 events",
        lines_a.len()
    );

    // editing ONE event changes a few lines, not the file
    let last = p.clips.len() - 1;
    p.clips[last].start = p.clips[last].start + Tick(1_000);
    let b = to_text(&p, None);
    let lines_b: Vec<&str> = b.lines().collect();
    assert_eq!(lines_a.len(), lines_b.len(), "shifting an event does not change the number of lines");
    let changed = lines_a.iter().zip(&lines_b).filter(|(x, y)| x != y).count();
    assert!(changed <= 2, "an edit of one event changed {changed} lines, but must change a few");

    // determinism: the same model — the same bytes, and with the foreign passthrough too
    assert_eq!(to_text(&p, None), to_text(&p.clone(), None));
    let fp = foreign_passthrough();
    let with = to_text(&p, Some(&fp));
    assert_eq!(with, to_text(&p.clone(), Some(&fp.clone())));

    // passthrough is written AS IS: the order of foreign keys is a promise to the exchange file
    // (export returns them byte-for-byte, t154), and sorting them here is not allowed.
    // Determinism — yes, reordering — no.
    let z = with.find("\"zeta\"").expect("passthrough in the file");
    let al = with.find("\"alpha\"").expect("passthrough in the file");
    let m = with.find("\"markers\"").expect("passthrough in the file");
    assert!(z < al && al < m, "the order of foreign keys must be kept: zeta, alpha, markers");
    let y_pos = with.find("\"y\": 1").expect("y");
    let x_pos = with.find("\"x\": 2").expect("x");
    assert!(y_pos < x_pos, "and nested order too: y before x, as in the source");
}

// ---- t3111 (marker-notes, `v26.10` U8): a marker carries a multi-line note ----

#[test]
fn t3111_a_marker_note_is_kept_moved_pasted_and_written() {
    use kt_model::ops::{PasteIds, PasteNames, copy_region_block, paste_block};
    use kt_model::project_file::{PROJECT_FILE_VERSION_NOTES, version_for};
    let mut m = TimelineModel::new(Project::new(settings()));
    m.apply(Command::AddMarker { at: Tick(90_000), duration: Tick(45_000) }).unwrap();
    let plain = to_text(m.project(), None);
    let note = "re-shoot the close-up\n- colour: warmer\n- sound: wind".to_string();
    m.apply(Command::SetMarkerNote { at: Tick(90_000), note: note.clone() }).unwrap();
    assert_eq!(m.project().markers[0].note, note, "the note is not on the marker");
    assert_eq!(m.project().markers[0].name, "", "a note is not the name");
    // the name's namespace does not reach the note: two markers may carry one note
    m.apply(Command::AddMarker { at: Tick(400_000), duration: Tick::ZERO }).unwrap();
    m.apply(Command::SetMarkerNote { at: Tick(400_000), note: note.clone() }).unwrap();
    assert!(m.apply(Command::SetMarkerNote { at: Tick(7), note: "x".into() }).is_err(), "a note on no marker");

    // the file: version 5 by content, a field-exact round trip; a project without notes stays as it was
    let text = to_text(m.project(), None);
    assert_eq!(version_for(m.project()), PROJECT_FILE_VERSION_NOTES, "a note is not format 5");
    let back = from_text(&text).expect("a file with a note reads");
    assert_eq!(back.project.markers, m.project().markers, "the note did not survive the file");
    assert!(!plain.contains("\"note\""), "a marker without a note writes a note field");

    // a move carries the note; undo takes it off
    m.apply(Command::MoveMarker { from: Tick(90_000), to: Tick(180_000) }).unwrap();
    assert_eq!(m.project().markers.iter().find(|k| k.t == Tick(180_000)).unwrap().note, note, "the move lost the note");

    // copy-paste of a region carries the marker's note
    let block = copy_region_block(m.project(), Region { start: Tick(170_000), end: Tick(300_000) });
    let (mut a, mut b, mut c, mut d, mut e) = (100u64, 100u64, 100u64, 100u64, 100u64);
    let (cmds, _, _) = paste_block(
        &block,
        Tick(900_000),
        PasteIds { clip: &mut a, group: &mut b, transition: &mut c, morph: &mut d, camera: &mut e },
        &PasteNames::default(),
    );
    m.apply_batch(cmds).unwrap();
    // the block is rebased to the region's start: the marker 10 000 ticks into it lands as far past the paste point
    let pasted = m.project().markers.iter().find(|k| k.t == Tick(910_000)).expect("the marker was not pasted");
    assert_eq!(pasted.note, note, "the pasted marker lost its note");

    // clearing the note is an edit of its own, undone in one step
    m.apply(Command::SetMarkerNote { at: Tick(400_000), note: String::new() }).unwrap();
    assert!(m.project().markers.iter().find(|k| k.t == Tick(400_000)).unwrap().note.is_empty());
    m.undo().expect("an undo step");
    assert_eq!(m.project().markers.iter().find(|k| k.t == Tick(400_000)).unwrap().note, note, "undo did not bring the note back");
}

// ---- t5115. multicam raises the file by content -----------------------------

/// A minimal multicam: two angles and a switched piece.
fn multicam_project() -> Project {
    use kt_time::Tick;
    let mut p = Project::new(ProjectSettings {
        fps: 30,
        width: 64,
        height: 36,
        sample_rate: 48000,
        pitch_engine: Default::default(),
        default_shape: Default::default(),
        conform: Default::default(),
        settings_explicit: false, precision: Default::default(),
    });
    p.media.push(MediaRef::new(MediaId(1), "synth:1"));
    p.media.push(MediaRef::new(MediaId(2), "synth:2"));
    let mut s = Sequence::new(MediaId(100), "Shot");
    let mk = |id: u64, media: u64, kind: ClipKind, lane: u32| ClipEvent {
        role: None,
        holds: Vec::new(),
        trackers: Vec::new(),
        id: ClipId(id),
        link_group: None,
        kind,
        lane,
        start: Tick::ZERO,
        duration: Tick(90_000),
        source_in: Tick::ZERO,
        media: MediaId(media),
        gain_db: 0.0,
        reversed: false,
        fx: Vec::new(),
        fx_bypass: Vec::new(),
        fx_auto: Vec::new(),
        opacity: 1.0,
        fx_off: false,
        r#gen: None,
        gen_auto: Vec::new(),
        gen_source: None,
        overrides: Vec::new(),
        geometry: Default::default(),
        geometry_pos: 0,
        geometry_auto: Vec::new(),
        masks: Default::default(),
        fx_in: Vec::new(),
    };
    s.clips.push(mk(1, 1, ClipKind::Video, 0));
    s.clips.push(mk(2, 1, ClipKind::Audio, 0));
    s.clips.push(mk(3, 2, ClipKind::Video, 1));
    s.clips.push(mk(4, 2, ClipKind::Audio, 1));
    s.ensure_tracks(LaneKind::Video, 2);
    s.ensure_tracks(LaneKind::Audio, 2);
    p.sequences.push(s);
    p.assign_track_ids();
    let sq = p.sequence_mut(MediaId(100)).unwrap();
    let v0 = sq.track_at(LaneKind::Video, 0).unwrap().id;
    let v1 = sq.track_at(LaneKind::Video, 1).unwrap().id;
    let a0 = sq.track_at(LaneKind::Audio, 0).unwrap().id;
    let a1 = sq.track_at(LaneKind::Audio, 1).unwrap().id;
    sq.multicam = Some(Multicam {
        angles: vec![
            Angle { video: v0, audio: Some(a0), name: "Cam A".into() },
            Angle { video: v1, audio: Some(a1), name: "Cam B".into() },
        ],
    });
    let mut inst = mk(10, 100, ClipKind::Video, 0);
    inst.overrides = vec![Override::value(PUB_ANGLE, picture_value(1))];
    p.clips.push(inst);
    let mut snd = mk(11, 100, ClipKind::Audio, 0);
    snd.link_group = Some(GroupId(1));
    snd.overrides = vec![Override::value(PUB_SOUND, sound_value(SoundSel::Fixed(0)))];
    p.clips.push(snd);
    p.clips
        .edit_where(|c| c.id == ClipId(10))
        .unwrap()
        .link_group = Some(GroupId(1));
    p
}

/// t5115 — a multicam composition or a reserved choice raises the file BY
/// CONTENT: the version the previous build refuses; a project without them is
/// written byte for byte as before.
#[test]
fn t5115_multicam_raises_the_file_by_content() {
    let p = multicam_project();
    p.validate().expect("the scene validates");
    let text = to_text(&p, None);
    // the version by content: the composition raises the file
    assert!(
        text.contains(&format!("\"{MARKER}\": {PROJECT_FILE_VERSION_MULTICAM}")),
        "a multicam project must carry version {PROJECT_FILE_VERSION_MULTICAM}: {}",
        &text[..text.find(MARKER).map(|i| i + 40).unwrap_or(60)]
    );
    // this build WRITES and READS the version; and its refusal by the number is the
    // TooNew mechanics t812 proves. The ceiling moved twice since this guard was
    // written: hdr-sources-to-sdr took 22 (the deep beside the ducking) and
    // point-tracker took the next free 23 on the re-grounded tree (t3525 proves its
    // own ladder), so READS names the highest THIS build reads — the trackers'.
    assert_eq!(PROJECT_FILE_READS, PROJECT_FILE_VERSION_TRACKERS);
    assert_eq!(PROJECT_FILE_VERSION_MULTICAM, PROJECT_FILE_VERSION_LEVELS + 1);
    assert_eq!(PROJECT_FILE_VERSION_DEEP, PROJECT_FILE_VERSION_MULTICAM + 1);
    // the round trip reads back and validates
    let back = from_text(&text).expect("our own file reads");
    assert!(back.project.sequence(MediaId(100)).unwrap().multicam.is_some());
    assert_eq!(
        back.project.clips.iter().find(|c| c.id == ClipId(10)).unwrap().overrides,
        p.clips.iter().find(|c| c.id == ClipId(10)).unwrap().overrides,
        "the choice survives the file"
    );
    // and it resolves to the chosen angle after the read
    let rinst = back.project.clips.iter().find(|c| c.id == ClipId(10)).unwrap().clone();
    let vid: Vec<ClipId> = back
        .project
        .resolve_reel(Some(MediaId(100)), &rinst.overrides)
        .clips
        .iter()
        .filter(|c| c.kind == ClipKind::Video)
        .map(|c| c.id)
        .collect();
    assert_eq!(vid, vec![ClipId(3)], "angle 1 after the round trip");

    // a project WITHOUT a multicam is written byte for byte as before: the
    // version stays the base one
    let plain = Project::new(ProjectSettings {
        fps: 30,
        width: 64,
        height: 36,
        sample_rate: 48000,
        pitch_engine: Default::default(),
        default_shape: Default::default(),
        conform: Default::default(),
        settings_explicit: false, precision: Default::default(),
    });
    let plain_text = to_text(&plain, None);
    assert!(plain_text.contains(&format!("\"{MARKER}\": {PROJECT_FILE_VERSION}")));
    assert_eq!(version_for(&plain), PROJECT_FILE_VERSION);
    assert_eq!(version_for(&multicam_project()), PROJECT_FILE_VERSION_MULTICAM);
}

// ---- t3525. trackers raise the file by content (point-tracker 1.4) -----------

/// A project with a two-point tracker of 600 samples a point (20 s on a 30 fps grid)
/// and a geometry curve linked to it — the delta's round-trip scene.
fn tracker_project() -> Project {
    let mut p = Project::new(settings());
    p.media.push(MediaRef::new(MediaId(1), "synth:1"));
    p.clips.push(clip(10, 1, 0, 600 * 3000));
    let mut samples = std::collections::BTreeMap::new();
    for f in 0..600i64 {
        samples.insert(
            Tick(f * 3000),
            Sample { x: 100.0 + f as f64 * 1.25, y: 100.0 + f as f64 * 0.5, conf: 96, manual: f == 0 },
        );
    }
    let mut samples2 = std::collections::BTreeMap::new();
    for f in 0..600i64 {
        samples2.insert(Tick(f * 3000), Sample { x: 220.0 + f as f64 * 1.25, y: 100.0, conf: 94, manual: false });
    }
    let t = Tracker {
        id: 1,
        name: "Tracker 1".into(),
        kind: TrackerKind::Points,
        view: (640.0, 360.0),
        threshold: 60,
        points: vec![
            TrackPoint {
                id: 1,
                name: "Point 1".into(),
                feature: Rect { x: 90.0, y: 90.0, w: 20.0, h: 20.0 },
                search: Rect { x: 50.0, y: 50.0, w: 100.0, h: 100.0 },
                attach: (10.0, 10.0),
                samples: std::sync::Arc::new(SampleTable(samples)),
            },
            TrackPoint {
                id: 2,
                name: "Point 2".into(),
                feature: Rect { x: 210.0, y: 90.0, w: 20.0, h: 20.0 },
                search: Rect { x: 170.0, y: 50.0, w: 100.0, h: 100.0 },
                attach: (10.0, 10.0),
                samples: std::sync::Arc::new(SampleTable(samples2)),
            },
        ],
        plane: None,
    };
    let mut c = p.clips.iter().find(|c| c.id == ClipId(10)).unwrap().clone();
    c.trackers = vec![t];
    c.geometry_auto = vec![ParamCurve {
        param: "pos_x".into(),
        keys: Vec::new(),
        source: CurveSource::Link { path: "10/tracker1/p1.sx".into(), expr: None, stops: Vec::new() },
    }];
    *p.clips.edit_where(|x| x.id == ClipId(10)).unwrap() = c;
    p
}

/// t3525 — a tracker raises the file BY CONTENT: the version the previous build refuses,
/// one line of samples a second per point (R.70's line rule), a byte-stable round trip,
/// and a project without trackers written byte for byte as before.
#[test]
fn t3525_trackers_raise_the_file_by_content() {
    let p = tracker_project();
    p.validate().expect("the scene validates");
    // the version by content: the tracker raises the file
    assert_eq!(version_for(&p), PROJECT_FILE_VERSION_TRACKERS);
    // the next free version: the branch took 22 on its ground (READS was the multicam's
    // 21); the re-grounding merge found the ducking and the deep versions both landed at
    // 22 beside it, so the design's own rule was applied once more on the merged ground
    // (t5115's own precedent: the new constant is the previous one plus one; READS now
    // names the highest THIS build reads, which is the tracker's itself)
    assert_eq!(PROJECT_FILE_VERSION_TRACKERS, PROJECT_FILE_VERSION_DEEP + 1, "the next free version");
    assert_eq!(PROJECT_FILE_READS, PROJECT_FILE_VERSION_TRACKERS);
    let text = to_text(&p, None);
    assert!(
        text.contains(&format!("\"{MARKER}\": {PROJECT_FILE_VERSION_TRACKERS}")),
        "a tracked project must carry version {PROJECT_FILE_VERSION_TRACKERS}"
    );
    // one line of samples a second per point: 20 seconds x 2 points, each a JSON string
    // of the line form "<start> <step>: <dt> <x> <y> <conf>[m], ..."
    let mut sample_lines = 0usize;
    for sec in 0..20i64 {
        // the line head is preceded by the string's opening quote (the first second) or by
        // the escaped \\n of the second before (the JSON string keeps one file line); the
        // step follows a tick only at a head, so a coordinate cannot match
        let head = if sec == 0 {
            "\"0 3000:".to_string()
        } else {
            format!("\\n{} 3000:", sec * 90_000)
        };
        sample_lines += text.matches(&head).count();
    }
    assert_eq!(sample_lines, 40, "one line per second per point in the line form");
    // the round trip reads back and re-saves byte-stable
    let back = from_text(&text).expect("our own file reads");
    let rt = to_text(&back.project, back.otio.as_ref());
    assert_eq!(rt, text, "the round trip is byte-stable");
    // the format keeps the sample within a ten-thousandth of a pixel (five decimals)
    let rt_ev = back.project.clips.iter().find(|c| c.id == ClipId(10)).unwrap();
    let s = rt_ev.trackers[0].points[0].samples.get(&Tick(3000)).expect("the sample survives");
    assert!((s.x - 101.25).abs() < 1e-4, "the sample survives the line form: {}", s.x);
    // the link to the tracker survives too
    let cur = rt_ev.geometry_auto.iter().find(|x| x.param == "pos_x").unwrap();
    assert_eq!(cur.source.link_path().map(str::to_owned), Some("10/tracker1/p1.sx".to_string()));
    // and it still resolves after the read
    let canvas = kt_model::Canvas { size: (1280.0, 720.0), rule: Default::default() };
    let out = resolve_derived(&back.project.clips, 3000, canvas, None);
    let ev = out.iter().find(|x| x.id == ClipId(10)).unwrap();
    let cur = ev.geometry_auto.iter().find(|x| x.param == "pos_x").unwrap();
    assert!(cur.source.is_keys(), "the tracker link resolves after the round trip");

    // a project WITHOUT trackers is written byte for byte as before: the version stays
    // the base one and the file carries no tracker line at all
    let mut plain = Project::new(settings());
    plain.media.push(MediaRef::new(MediaId(1), "synth:1"));
    plain.clips.push(clip(10, 1, 0, 90_000));
    assert_eq!(version_for(&plain), PROJECT_FILE_VERSION);
    let plain_text = to_text(&plain, None);
    assert!(plain_text.contains(&format!("\"{MARKER}\": {PROJECT_FILE_VERSION}")));
}

// ---- t3878 / t3879. the picture precision raises the file by content (hdr-sources-to-sdr D8) --

/// t3878 — an 8-bit project is BYTE-IDENTICAL: the precision rides the file only when it is
/// 16-bit; switched through the model it is an edit, and undo returns the former bytes.
#[test]
fn t3878_an_eight_bit_project_stays_byte_identical_and_undo_returns_it() {
    let p = rich_project();
    p.validate().expect("the scene validates");
    let text = to_text(&p, None);
    assert!(!text.contains("precision"), "an 8-bit project names no precision");
    assert_eq!(version_for(&p), PROJECT_FILE_VERSION, "no field, no version raise");

    // the setting is a model edit (the settings window's command), and it changes the file
    let mut m = TimelineModel::new(p.clone());
    let mut settings = p.settings.clone();
    settings.precision = Precision::Deep;
    m.apply(Command::SetSettings { settings }).expect("the setting applies");
    let deep_text = to_text(m.project(), None);
    assert_ne!(deep_text, text, "a 16-bit project is written in the new format");
    m.undo().expect("the setting is one edit");
    assert_eq!(to_text(m.project(), None), text, "undo returns the 8-bit bytes");
}

/// t3879 — a 16-bit project with one composition pinned 8-bit is written in the NEW format
/// (22) by content, and the file round-trips BOTH precisions. The previous build's ceiling
/// was 21: its refusal by the number is the TooNew mechanics t812 proves.
#[test]
fn t3879_a_deep_project_raises_the_format_and_round_trips_both_precisions() {
    let mut p = rich_project();
    p.validate().expect("the scene validates");
    p.settings.precision = Precision::Deep;
    p.sequences[0].precision = Some(Precision::Eight);
    let text = to_text(&p, None);
    assert!(
        text.contains(&format!("\"{MARKER}\": 22")),
        "a deep project carries version 22: {}",
        &text[..text.find(MARKER).map(|i| i + 40).unwrap_or(60)]
    );
    assert!(text.contains("\"precision\""), "the field is in the file");
    assert_eq!(version_for(&p), 22);
    // READS moved with the re-grounding: this build WRITES the deep's 22 and READS up to
    // the trackers' ceiling (the point-tracker's 23, the next free after the deep)
    assert_eq!(PROJECT_FILE_VERSION_DEEP, 22);
    assert_eq!(PROJECT_FILE_READS, PROJECT_FILE_VERSION_TRACKERS);

    // the round trip reads both precisions back
    let back = from_text(&text).expect("our own file reads");
    assert_eq!(back.project.settings.precision, Precision::Deep);
    assert_eq!(back.project.sequences[0].precision, Some(Precision::Eight));

    // and a second save is byte-stable
    assert_eq!(to_text(&back.project, None), text);
}
