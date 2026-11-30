//! second-source-input 1.2: a project file holding a row a breaking change removed opens only through the
//! import door, which turns it into the current form. t4396.

use kt_model::sources::{Place, SourceOf};
use kt_model::*;
use kt_time::Tick;

fn clip(id: u64, lane: u32) -> ClipEvent {
    ClipEvent {
        r#gen: None,
        gen_auto: Vec::new(),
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
        settings_explicit: false,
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
