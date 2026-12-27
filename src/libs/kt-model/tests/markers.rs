//! marker-kinds (the owner's G5, `kkt-26.11.30.txt` line 8: we should probably type the markers so as not to get
//! confused in my own markers and make a mess; G18, line 23: a "Chapter" kind of marker): a marker has a kind, the
//! program's runs replace their own markers and never touch the person's.

use kt_model::project_file::{PROJECT_FILE_VERSION_MARKER_KINDS, PROJECT_FILE_VERSION_NOTES, from_text, to_text, version_for};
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

const FRAME: i64 = 3_000;

fn check(name: &str) -> MarkerKind {
    MarkerKind::Check { check: name.into() }
}

fn found(t: i64, kind: &MarkerKind, note: &str) -> Marker {
    Marker { note: note.into(), kind: kind.clone(), ..Marker::at(Tick(t)) }
}

fn kinds(m: &TimelineModel) -> Vec<(i64, MarkerKind)> {
    m.project().markers.iter().map(|k| (k.t.0, k.kind.clone())).collect()
}

/// t4400: three Mine and two Chapter markers; the black-frames check marks four places, runs again and marks two;
/// one of its markers is kept as mine and survives the next run; a finding on a Mine marker's tick stands a frame
/// after it; a run never makes or removes Mine; the kind is written only when not Mine (format 12 by content).
#[test]
fn t4400_a_check_replaces_its_own_markers_only() {
    let mut m = TimelineModel::new(Project::new(settings()));
    for t in [90_000, 180_000, 270_000] {
        m.apply(Command::AddMarker { at: Tick(t), duration: Tick::ZERO }).unwrap();
    }
    for t in [0, 450_000] {
        m.apply(Command::AddMarker { at: Tick(t), duration: Tick::ZERO }).unwrap();
        m.apply(Command::SetMarkerKind { at: Tick(t), kind: MarkerKind::Chapter }).unwrap();
    }
    let plain = to_text(m.project(), None);
    assert!(!plain.contains("\"kind\": {\"of\": \"mine\"") && !plain.contains("\"of\": \"mine\""), "a Mine marker writes its kind");
    let person: Vec<(i64, MarkerKind)> = kinds(&m);
    let black = check("black_frames");
    let other = check("loudness");

    // a marker of another check stands, and is not this check's to replace
    m.apply(Command::ReplaceMarkersOfKind { kind: other.clone(), markers: vec![found(600_000, &other, "too loud")] }).unwrap();
    // the first run: four findings, one on the tick of a Mine marker
    let run1 = vec![
        found(30_000, &black, "black 0.4 s"),
        found(180_000, &black, "black 1 s"),
        found(300_000, &black, "black 0.2 s"),
        found(360_000, &black, "black 2 s"),
    ];
    let depth = m.undo_depth();
    m.apply(Command::ReplaceMarkersOfKind { kind: black.clone(), markers: run1 }).unwrap();
    assert_eq!(m.undo_depth(), depth + 1, "a run is one undo step");
    let of = |m: &TimelineModel, k: &MarkerKind| -> Vec<i64> {
        m.project().markers.iter().filter(|x| x.kind == *k).map(|x| x.t.0).collect()
    };
    assert_eq!(of(&m, &black), vec![30_000, 180_000 + FRAME, 300_000, 360_000], "the finding on a Mine marker stands a frame after it");
    assert!(m.project().markers.iter().any(|x| x.t == Tick(180_000) && x.kind.is_mine()), "the person's marker under the finding moved or changed");

    // keep one as mine; the second run marks two
    m.apply(Command::SetMarkerKind { at: Tick(300_000), kind: MarkerKind::Mine }).unwrap();
    m.apply(Command::ReplaceMarkersOfKind {
        kind: black.clone(),
        markers: vec![found(60_000, &black, "black 1 s"), found(390_000, &black, "black 0.5 s")],
    })
    .unwrap();
    assert_eq!(of(&m, &black), vec![60_000, 390_000], "the second run did not replace the first");
    assert_eq!(of(&m, &other), vec![600_000], "a run replaced another check's markers");
    let mine: Vec<i64> = m.project().markers.iter().filter(|x| x.kind.is_mine()).map(|x| x.t.0).collect();
    assert_eq!(mine, vec![90_000, 180_000, 270_000, 300_000], "the person's markers and the kept one are all there");
    let chapters: Vec<i64> = m.project().markers.iter().filter(|x| x.kind == MarkerKind::Chapter).map(|x| x.t.0).collect();
    assert_eq!(chapters, vec![0, 450_000]);
    for p in &person {
        assert!(kinds(&m).contains(p), "a run touched the person's marker {p:?}");
    }

    // what a run may not do
    assert!(m.apply(Command::ReplaceMarkersOfKind { kind: MarkerKind::Mine, markers: vec![] }).is_err(), "a run removed Mine markers");
    assert!(m.apply(Command::ReplaceMarkersOfKind { kind: MarkerKind::Chapter, markers: vec![] }).is_err(), "a run removed the chapters");
    assert!(
        m.apply(Command::ReplaceMarkersOfKind { kind: black.clone(), markers: vec![Marker::at(Tick(5))] }).is_err(),
        "a run made a Mine marker"
    );
    assert!(
        m.apply(Command::ReplaceMarkersOfKind { kind: black.clone(), markers: vec![found(5, &other, "")] }).is_err(),
        "a run made another check's marker"
    );
    assert!(m.apply(Command::SetMarkerKind { at: Tick(90_000), kind: black.clone() }).is_err(), "a person made a check's marker by hand");
    assert!(m.apply(Command::SetMarkerKind { at: Tick(7), kind: MarkerKind::Chapter }).is_err(), "a kind on no marker");
    // a Section by hand is allowed, and back
    m.apply(Command::SetMarkerKind { at: Tick(270_000), kind: MarkerKind::Section { role: "speech".into() } }).unwrap();
    m.apply(Command::SetMarkerKind { at: Tick(270_000), kind: MarkerKind::Mine }).unwrap();

    // the transcript's run replaces pauses and fillers together
    let pause = MarkerKind::Speech { what: SpeechMark::Pause };
    let filler = MarkerKind::Speech { what: SpeechMark::Filler };
    m.apply(Command::ReplaceMarkersOfKind { kind: pause.clone(), markers: vec![found(120_000, &pause, ""), found(150_000, &filler, "um")] })
        .unwrap();
    m.apply(Command::ReplaceMarkersOfKind { kind: pause.clone(), markers: vec![found(210_000, &filler, "uh")] }).unwrap();
    let speech: Vec<i64> = m.project().markers.iter().filter(|x| x.kind.show() == MarkerShow::Speech).map(|x| x.t.0).collect();
    assert_eq!(speech, vec![210_000], "a new transcript keeps an old one's pause");

    // the file: format 12 by content, the kinds round-trip; undo takes the run back
    assert_eq!(version_for(m.project()), PROJECT_FILE_VERSION_MARKER_KINDS);
    let text = to_text(m.project(), None);
    let back = from_text(&text).expect("a file with kinds reads");
    assert_eq!(back.project.markers, m.project().markers, "the kinds did not survive the file");
    let mut only_mine = Project::new(settings());
    only_mine.markers = vec![Marker { note: "n".into(), ..Marker::at(Tick(1)) }];
    assert_eq!(version_for(&only_mine), PROJECT_FILE_VERSION_NOTES, "Mine markers moved the format");
    m.undo().unwrap();
    let speech: Vec<i64> = m.project().markers.iter().filter(|x| x.kind.show() == MarkerShow::Speech).map(|x| x.t.0).collect();
    assert_eq!(speech, vec![120_000, 150_000], "undo did not bring the earlier run back");
}

/// t4404: the markers after an edit point move by a freed length whatever their kind, each keeping it — the batch
/// of `MoveMarker` the ripple modes (ripple-and-trim-modes) send for their "with markers" scopes; nothing filters
/// markers by kind on that path.
#[test]
fn t4404_markers_of_every_kind_move_with_the_edit() {
    let mut m = TimelineModel::new(Project::new(settings()));
    let black = check("black_frames");
    m.apply(Command::AddMarker { at: Tick(30_000), duration: Tick::ZERO }).unwrap();
    m.apply(Command::AddMarker { at: Tick(200_000), duration: Tick(30_000) }).unwrap();
    m.apply(Command::AddMarker { at: Tick(300_000), duration: Tick::ZERO }).unwrap();
    m.apply(Command::SetMarkerKind { at: Tick(300_000), kind: MarkerKind::Chapter }).unwrap();
    m.apply(Command::ReplaceMarkersOfKind { kind: black.clone(), markers: vec![found(400_000, &black, "black")] }).unwrap();
    let before = kinds(&m);
    let freed = 90_000;
    let after: Vec<i64> = m.project().markers.iter().filter(|x| x.t.0 >= 100_000).map(|x| x.t.0).collect();
    let moves: Vec<Command> = after.iter().map(|t| Command::MoveMarker { from: Tick(*t), to: Tick(t - freed) }).collect();
    m.apply_batch(moves).unwrap();
    let now = kinds(&m);
    assert_eq!(now.len(), before.len());
    for (t, k) in before {
        let want = if t >= 100_000 { t - freed } else { t };
        assert!(now.contains(&(want, k.clone())), "{k:?} at {t} did not move to {want} with its kind: {now:?}");
    }
    assert_eq!(m.project().markers.iter().find(|x| x.t == Tick(110_000)).map(|x| x.duration), Some(Tick(30_000)), "a range kept its length");
}
