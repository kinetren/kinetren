//! second-source-input 1.2: a project file holding a row a breaking change removed opens only through the
//! import door, which turns it into the current form. t4396.

use kt_model::sources::{Place, SourceOf};
use kt_model::TrackId;
use kt_model::*;
use kt_time::Tick;

fn clip(id: u64, lane: u32) -> ClipEvent {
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
        lane,
        start: Tick(0),
        duration: Tick(900_000),
        source_in: Tick(0),
        media: MediaId(1),
        gain_db: 0.0,
        reversed: false,
        fx_bypass: vec![],
        fx_auto: vec![],
        fx: vec![FxInstance::plugin("datamosh").unwrap()],
        opacity: 1.0,
        fx_off: false,
        fx_in: Vec::new(),
    }
}

/// A project of today with two Datamosh slots, written, then given the former row by hand: event 10 (row 1)
/// had its vectors from the track above, event 11 (row 0) its own.
fn old_text() -> String {
    kt_plugins_builtin::install();
    let mut p = Project::new(ProjectSettings {
        fps: 25,
        width: 320,
        height: 180,
        sample_rate: 48000,
        pitch_engine: Default::default(),
        default_shape: Default::default(),
        conform: Default::default(),
        settings_explicit: false, precision: Default::default(),
    });
    p.media.push(MediaRef::new(MediaId(1), "synth:1"));
    p.clips.push(clip(10, 1));
    p.clips.push(clip(11, 0));
    p.ensure_tracks(LaneKind::Video, 2);
    p.validate().unwrap();
    let mut v: serde_json::Value = serde_json::from_str(&project_file::to_text(&p, None)).unwrap();
    for c in v["project"]["clips"].as_array_mut().unwrap() {
        let from = if c["id"] == 10 { "track_above" } else { "own" };
        c["fx"][0].as_object_mut().unwrap().insert("vectors_from".into(), from.into());
    }
    v.to_string()
}

/// Test t4396: the plain reader refuses a project that still holds Datamosh's `vectors_from`, naming the row
/// (it would read as an unknown row, kept unread); the import door turns `track_above` into the slot's source
/// "the row above" and `own` into no source, says so in a notice, and leaves no trace of the row.
#[test]
fn t4396_the_import_door_turns_the_old_row_into_a_source() {
    let text = old_text();
    match project_file::from_text(&text) {
        Err(project_file::ProjectFileError::OldForm { what }) => assert!(what.contains("datamosh vectors_from"), "{what}"),
        other => panic!("the plain reader did not refuse the old form: {:?}", other.map(|_| ())),
    }
    let b = kt_otio::import_interchange(&text, None).expect("the door reads it");
    let slot = |id: u64| b.project.clips.iter().find(|c| c.id == ClipId(id)).unwrap();
    assert_eq!(slot(10).fx_in.first().and_then(|i| i.source).map(|s| s.of), Some(SourceOf::Place(Place::Above(1))));
    assert_eq!(slot(11).fx_in.first().and_then(|i| i.source), None, "own vectors: no source");
    for id in [10, 11] {
        let FxInstance::Plugin(p) = &slot(id).fx[0] else { panic!("a plugin slot") };
        assert!(!p.extra.contains_key("vectors_from"), "the row stayed in event {id}");
    }
    assert!(b.notices.iter().any(|n| n.contains("vectors_from") && n.contains("×2")), "{:?}", b.notices);
    // what the door wrote reads by the plain reader
    let again = project_file::from_text(&project_file::to_text(&b.project, None)).expect("the plain reader reads the result");
    assert_eq!(again.project.clips.len(), 2);
}

/// A project with a ducking compressor on track 0 keyed on track 1, written in the former form: the key a
/// `key` row of the device (R.65); and a compressor on an event with a key, which never sounded.
fn old_key_text() -> (String, TrackId) {
    kt_plugins_builtin::install();
    let mut p = Project::new(ProjectSettings {
        fps: 25,
        width: 320,
        height: 180,
        sample_rate: 48000,
        pitch_engine: Default::default(),
        default_shape: Default::default(),
        conform: Default::default(),
        settings_explicit: false, precision: Default::default(),
    });
    p.media.push(MediaRef::new(MediaId(1), "synth:1"));
    let mut c = clip(10, 0);
    c.kind = ClipKind::Audio;
    c.fx = vec![FxInstance::plugin("compressor").unwrap()];
    p.clips.push(c);
    p.ensure_tracks(LaneKind::Audio, 2);
    let speech = p.track_at(LaneKind::Audio, 1).unwrap().id;
    p.track_at_mut(LaneKind::Audio, 0).unwrap().fx = vec![FxInstance::plugin("compressor").unwrap()];
    p.validate().unwrap();
    let mut v: serde_json::Value = serde_json::from_str(&project_file::to_text(&p, None)).unwrap();
    for t in v["project"]["tracks"].as_array_mut().unwrap() {
        if let Some(fx) = t.get_mut("fx").and_then(|f| f.as_array_mut()) {
            for f in fx {
                f.as_object_mut().unwrap().insert("key".into(), speech.0.into());
            }
        }
    }
    v["project"]["clips"][0]["fx"][0].as_object_mut().unwrap().insert("key".into(), speech.0.into());
    (v.to_string(), speech)
}

/// Test t4396 (the compressor's key): the plain reader refuses a project whose compressor still holds the `key`
/// row, naming it; the import door turns a track's key into its slot's source (that track) and drops an
/// event's, which never sounded (the sidechain lives only in a track's chain, R.65).
#[test]
fn t4396_the_import_door_turns_the_compressor_key_into_a_source() {
    let (text, speech) = old_key_text();
    match project_file::from_text(&text) {
        Err(project_file::ProjectFileError::OldForm { what }) => assert!(what.contains("compressor key"), "{what}"),
        other => panic!("the plain reader did not refuse the old form: {:?}", other.map(|_| ())),
    }
    let b = kt_otio::import_interchange(&text, None).expect("the door reads it");
    let t = b.project.track_at(LaneKind::Audio, 0).unwrap();
    assert_eq!(kt_model::sidechain_keys(&t.fx, &t.fx_in), vec![speech], "the track's key is not its slot's source");
    let FxInstance::Plugin(pl) = &t.fx[0] else { panic!("a plugin slot") };
    assert!(!pl.extra.contains_key("key"), "the row stayed on the track");
    let c = &b.project.clips[0];
    assert!(c.fx_in.iter().all(|i| i.source.is_none()), "an event's key became a source");
    let FxInstance::Plugin(pl) = &c.fx[0] else { panic!("a plugin slot") };
    assert!(!pl.extra.contains_key("key"), "the row stayed on the event");
    assert!(b.notices.iter().any(|n| n.contains("compressor") && n.contains("×2")), "{:?}", b.notices);
    project_file::from_text(&project_file::to_text(&b.project, None)).expect("the plain reader reads the result");
}

/// Test t4396 (a reactive generator's `track`): a project whose waveform still holds the `track` row (track 3,
/// 1-based) is refused by the plain reader naming it; the door makes the event hear the audio track number 2
/// (`Place::Number(2)`), and the row is gone.
#[test]
fn t4396_the_import_door_turns_a_generator_track_into_what_it_hears() {
    kt_plugins_builtin::install();
    let mut p = Project::new(ProjectSettings {
        fps: 25,
        width: 320,
        height: 180,
        sample_rate: 48000,
        pitch_engine: Default::default(),
        default_shape: Default::default(),
        conform: Default::default(),
        settings_explicit: false, precision: Default::default(),
    });
    let wave = GeneratorKind::plugin_with("waveform", &[]).unwrap();
    p.media.push(MediaRef::new(MediaId(1), gen_kind_path(&wave)));
    let mut g = clip(10, 0);
    g.fx = vec![];
    g.r#gen = Some(wave);
    p.clips.push(g);
    p.ensure_tracks(LaneKind::Video, 1);
    p.ensure_tracks(LaneKind::Audio, 3);
    p.validate().unwrap();
    let mut v: serde_json::Value = serde_json::from_str(&project_file::to_text(&p, None)).unwrap();
    let c = &mut v["project"]["clips"][0];
    c.as_object_mut().unwrap().remove("gen_source");
    c["gen"].as_object_mut().unwrap().insert("track".into(), 3.0.into());
    let text = v.to_string();
    match project_file::from_text(&text) {
        Err(project_file::ProjectFileError::OldForm { what }) => assert!(what.contains("waveform track"), "{what}"),
        other => panic!("the plain reader did not refuse the old form: {:?}", other.map(|_| ())),
    }
    let b = kt_otio::import_interchange(&text, None).expect("the door reads it");
    let c = &b.project.clips[0];
    assert_eq!(c.gen_source.map(|s| s.of), Some(SourceOf::Place(Place::Number(2))));
    let Some(GeneratorKind::Plugin(pl)) = &c.r#gen else { panic!("a plugin kind") };
    assert!(!pl.extra.contains_key("track"), "the row stayed");
    assert!(b.notices.iter().any(|n| n.contains("generator") && n.contains("×1")), "{:?}", b.notices);
}

/// Test t4396 (spec-features' review of 9158f575): the former `vectors_from` everywhere it stood — the sound half
/// `datamosh_sound` (the pair wrote one set of values into both halves) and a morpher patch's Datamosh, in the root
/// and in a reel. The plain reader refuses each, naming it; the door drops the sound half's row and turns the
/// patch's into its slot's source, and its result reads by the plain reader.
#[test]
fn t4396_the_door_reaches_the_sound_half_and_the_morpher_patches() {
    kt_plugins_builtin::install();
    let mut p = Project::new(ProjectSettings {
        fps: 25,
        width: 320,
        height: 180,
        sample_rate: 48000,
        pitch_engine: Default::default(),
        default_shape: Default::default(),
        conform: Default::default(),
        settings_explicit: false, precision: Default::default(),
    });
    p.media.push(MediaRef::new(MediaId(1), "synth:1"));
    let mut v = clip(10, 0);
    v.fx = vec![FxInstance::plugin("datamosh").unwrap()];
    let mut a = clip(11, 0);
    a.kind = ClipKind::Audio;
    a.fx = vec![FxInstance::plugin("datamosh_sound").unwrap()];
    p.clips.push(v.clone());
    p.clips.push(a);
    p.ensure_tracks(LaneKind::Video, 2);
    p.ensure_tracks(LaneKind::Audio, 1);
    p.ensure_tracks(LaneKind::Morph, 1);
    let morpher = |id: u64, target: u64| MorpherEvent {
        id: MorphId(id),
        lane: 0,
        start: Tick(0),
        duration: Tick(90_000),
        targets: MorphTargets::Clips { ids: vec![ClipId(target)] },
        patch: MorphPatch { video_fx: vec![FxInstance::plugin("datamosh").unwrap()], ..Default::default() },
        timed: true,
        strength: 1.0,
        fade_in: Tick::ZERO,
        fade_out: Tick::ZERO,
        enabled: true,
    };
    p.morphers.push(morpher(1, 10));
    let mut s = Sequence::new(MediaId(100), "Piece");
    s.clips.push(ClipEvent { id: ClipId(20), ..v.clone() });
    s.ensure_tracks(LaneKind::Video, 1);
    s.ensure_tracks(LaneKind::Morph, 1);
    s.morphers.push(morpher(2, 20));
    p.sequences.push(s);
    p.validate().unwrap();
    let mut doc: serde_json::Value = serde_json::from_str(&project_file::to_text(&p, None)).unwrap();
    let put = |slot: &mut serde_json::Value, v: &str| {
        slot.as_object_mut().unwrap().insert("vectors_from".into(), v.into());
    };
    // the sound half alone first: it must be refused and opened by the door on its own
    let mut sound_only = doc.clone();
    put(&mut sound_only["project"]["clips"][1]["fx"][0], "track_above");
    let text = sound_only.to_string();
    match project_file::from_text(&text) {
        Err(project_file::ProjectFileError::OldForm { what }) => assert!(what.contains("datamosh_sound vectors_from"), "{what}"),
        other => panic!("the sound half's row was not refused: {:?}", other.map(|_| ())),
    }
    let b = kt_otio::import_interchange(&text, None).expect("the door opens the sound half's row");
    let FxInstance::Plugin(pl) = &b.project.clips.iter().find(|c| c.id == ClipId(11)).unwrap().fx[0] else { panic!() };
    assert!(!pl.extra.contains_key("vectors_from"), "the sound half's row stayed");
    // the patches, in the root and in the reel
    put(&mut doc["project"]["morphers"][0]["patch"]["video_fx"][0], "track_below");
    put(&mut doc["project"]["sequences"][0]["morphers"][0]["patch"]["video_fx"][0], "track_above");
    let text = doc.to_string();
    assert!(
        matches!(project_file::from_text(&text), Err(project_file::ProjectFileError::OldForm { .. })),
        "a morpher patch's row opened by the plain reader"
    );
    let b = kt_otio::import_interchange(&text, None).expect("the door opens the patches");
    let root = &b.project.morphers.iter().next().unwrap().patch;
    assert_eq!(root.video_in.first().and_then(|i| i.source).map(|s| s.of), Some(SourceOf::Place(Place::Below(1))));
    let inner = &b.project.sequences[0].morphers.iter().next().unwrap().patch;
    assert_eq!(inner.video_in.first().and_then(|i| i.source).map(|s| s.of), Some(SourceOf::Place(Place::Above(1))));
    for patch in [root, inner] {
        let FxInstance::Plugin(pl) = &patch.video_fx[0] else { panic!() };
        assert!(!pl.extra.contains_key("vectors_from"), "a patch's row stayed");
    }
    project_file::from_text(&project_file::to_text(&b.project, None)).expect("the plain reader reads the result");
}

// ---- program-loudness-levels 5.3 (D16, project-format) -----------------------------------------

/// A project of today with two audio events, an audio track and a measured stage, written, then given the
/// forms 15–19 held by hand: two matched events, a matched track, and the stage's total `gain_db` (the
/// person's +0.5 trim of the era sat in it).
fn old_marks_text() -> String {
    kt_plugins_builtin::install();
    let mut p = Project::new(ProjectSettings {
        fps: 25,
        width: 320,
        height: 180,
        sample_rate: 48000,
        pitch_engine: Default::default(),
        default_shape: Default::default(),
        conform: Default::default(),
        settings_explicit: false, precision: Default::default(),
    });
    p.media.push(MediaRef::new(MediaId(1), "synth:1"));
    let mut a1 = clip(10, 0);
    a1.kind = ClipKind::Audio;
    a1.gain_db = 2.0;
    let mut a2 = clip(11, 0);
    a2.kind = ClipKind::Audio;
    a2.gain_db = 0.5;
    p.clips.push(a1);
    p.clips.push(a2);
    p.ensure_tracks(LaneKind::Audio, 1);
    p.track_at_mut(LaneKind::Audio, 0).unwrap().gain_db = -3.0;
    p.validate().unwrap();
    let mut v: serde_json::Value = serde_json::from_str(&project_file::to_text(&p, None)).unwrap();
    v[project_file::MARKER] = serde_json::json!(15);
    let tid = v["project"]["tracks"]
        .as_array()
        .unwrap()
        .iter()
        .find(|t| t.get("kind").and_then(|k| k.as_str()) == Some("audio"))
        .unwrap()
        .get("id")
        .and_then(|x| x.as_u64())
        .unwrap();
    v["project"]["matched"] = serde_json::json!([
        { "target": { "clip": 10 }, "target_lufs": -14.0, "measured_lufs": -18.0, "gain_before": -2.0, "sound": 5 },
        { "target": { "clip": 11 }, "target_lufs": -14.0, "measured_lufs": -15.5, "gain_before": -1.5, "sound": 6 },
        { "target": { "track": tid }, "target_lufs": -14.0, "measured_lufs": -11.0, "gain_before": -3.0, "sound": 7 },
    ]);
    v["project"]["program"] = serde_json::json!({
        "gain_db": 3.5,
        "measured": { "lufs": -17.5, "dbtp": 1.0, "reached": -14.0, "target": -14.0, "ceiling": -1.0, "gain_db": 3.0, "sound": 21 },
    });
    v.to_string()
}

/// t4547 (program-loudness-levels 5.3, project-format D16): a format-15 file with two matched events, a
/// matched track and a measured stage — Open refuses it naming the import item; the import splits the
/// match into the computed part and the person's part with every heard level unchanged and auto-level on;
/// what it wrote round-trips byte for byte.
#[test]
fn t4547_the_marks_come_in_through_the_door_with_the_same_sound() {
    let text = old_marks_text();
    // the plain Open refuses, naming the import item
    match project_file::from_text(&text) {
        Err(project_file::ProjectFileError::OldForm { what }) => {
            assert!(what.contains("loudness"), "{what}");
            assert!(project_file::ProjectFileError::OldForm { what: what.clone() }.to_string().contains("Import older Kinetren project"));
        }
        other => panic!("the plain reader did not refuse the marks: {:?}", other.map(|p| p.project.auto_level)),
    }
    // the import door: the same heard levels, the split as D16 says
    let b = kt_otio::import_interchange(&text, None).expect("the door reads it");
    assert!(b.notices.iter().any(|n| n.contains("loudness-match marks")), "{:?}", b.notices);
    assert!(b.notices.iter().any(|n| n.contains("total") && n.contains("trim")), "{:?}", b.notices);
    let p = &b.project;
    assert!(p.auto_level, "a file with marks is imported with auto-level on");
    // the events: the person's part is what he had, the match's total is the computed part
    let g = |id: u64| p.clips.iter().find(|c| c.id == ClipId(id)).unwrap().gain_db;
    assert_eq!(g(10), -2.0, "his level before the match");
    assert_eq!(g(11), -1.5);
    let levels = |id: u64| {
        p.levels
            .iter()
            .find(|l| matches!(l.target, kt_model::LevelTarget::Clip(c) if c.0 == id))
            .unwrap()
            .computed
            .unwrap()
    };
    assert!((levels(10).db - 4.0).abs() < 1e-9, "the match's total 2.0 was −2.0 of his");
    assert!((levels(11).db - 2.0).abs() < 1e-9, "0.5 was −1.5 of his");
    assert_eq!((levels(10).measured_lufs, levels(10).aim_lufs, levels(10).sound), (-18.0, -14.0, 5));
    // the resolved gain is what the old file played
    let resolved = |id: u64| {
        p.resolve_reel(None, &[]).clips.iter().find(|c| c.id == ClipId(id)).unwrap().gain_db
    };
    assert_eq!(resolved(10), 2.0, "the old total, heard again");
    assert_eq!(resolved(11), 0.5);
    // the track: the same split, the same heard gain
    let tid = p.track_at(LaneKind::Audio, 0).unwrap().id;
    let tl = p.levels.iter().find(|l| matches!(l.target, kt_model::LevelTarget::Track(t) if t == tid)).unwrap();
    assert!((tl.computed.as_ref().unwrap().db - 0.0).abs() < 1e-9);
    assert_eq!(p.track_gain(tid), -3.0, "the old total −3.0, heard again");
    // the stage: the total becomes the computed gain and the person's trim
    let st = p.program.unwrap();
    assert!((st.trim_db - 0.5).abs() < 1e-9, "3.5 was 0.5 over what was measured");
    assert!((st.measured.unwrap().gain_db - 3.0).abs() < 1e-9);
    // what the door wrote reads by the plain reader and round-trips byte for byte
    let text2 = project_file::to_text(p, None);
    let back = project_file::from_text(&text2).expect("the plain reader reads the result");
    let text3 = project_file::to_text(&back.project, None);
    assert_eq!(text3, text2, "byte for byte");
}
