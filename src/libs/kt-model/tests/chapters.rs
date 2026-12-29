//! chapters-from-markers (the owner's Q89: a "Chapter" kind of marker): the Chapter markers of the root timeline give a
//! range's chapter list, the YouTube description text and the breaks of YouTube's rules.

use kt_model::chapters::{self, Finding};
use kt_model::ops::{ClipBlock, PasteIds, PasteNames, paste_block};
use kt_model::*;
use kt_time::Tick;

const SEC: i64 = 90_000;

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

fn chapter(t: i64, name: &str) -> Marker {
    Marker { name: name.into(), kind: MarkerKind::Chapter, ..Marker::at(Tick(t)) }
}

fn with(markers: Vec<Marker>) -> Project {
    let mut p = Project::new(settings());
    p.markers = markers;
    p
}

fn kind_at(m: &TimelineModel, t: i64) -> Option<MarkerKind> {
    m.project().markers.iter().find(|x| x.t == Tick(t)).map(|x| x.kind.clone())
}

fn paste(block: &ClipBlock, at: Tick) -> Vec<Command> {
    let (mut c, mut g, mut tr, mut mo, mut ca) = (100u64, 100u64, 100u64, 100u64, 100u64);
    let ids = PasteIds { clip: &mut c, group: &mut g, transition: &mut tr, morph: &mut mo, camera: &mut ca };
    paste_block(block, at, ids, &PasteNames::default()).0
}

/// t4360: a marker made a chapter keeps the kind through undo and redo, a move and a copy with a block; a foreign
/// block's plain marker and a marker made by "Marker here" are not chapters.
#[test]
fn t4360_the_chapter_kind_follows_every_edit() {
    let mut m = TimelineModel::new(Project::new(settings()));
    m.apply(Command::AddMarker { at: Tick(10 * SEC), duration: Tick::ZERO }).unwrap();
    assert_eq!(kind_at(&m, 10 * SEC), Some(MarkerKind::Mine), "a new marker is a chapter");
    m.apply(Command::SetMarkerKind { at: Tick(10 * SEC), kind: MarkerKind::Chapter }).unwrap();
    m.undo().unwrap();
    assert_eq!(kind_at(&m, 10 * SEC), Some(MarkerKind::Mine), "undo kept the chapter");
    m.redo().unwrap();
    assert_eq!(kind_at(&m, 10 * SEC), Some(MarkerKind::Chapter), "redo lost the chapter");
    m.apply(Command::MoveMarker { from: Tick(10 * SEC), to: Tick(12 * SEC) }).unwrap();
    assert_eq!(kind_at(&m, 12 * SEC), Some(MarkerKind::Chapter), "the move lost the chapter");

    // a block copied with the chapter and pasted later carries it; a foreign block's plain marker stays plain
    let block = ClipBlock { markers: vec![m.project().markers[0].clone()], ..Default::default() };
    let block = ClipBlock { markers: vec![Marker { t: Tick::ZERO, ..block.markers[0].clone() }], ..block };
    m.apply_batch(paste(&block, Tick(40 * SEC))).unwrap();
    assert_eq!(kind_at(&m, 40 * SEC), Some(MarkerKind::Chapter), "the paste lost the chapter");
    let foreign = ClipBlock { markers: vec![Marker::at(Tick::ZERO)], ..Default::default() };
    m.apply_batch(paste(&foreign, Tick(60 * SEC))).unwrap();
    assert_eq!(kind_at(&m, 60 * SEC), Some(MarkerKind::Mine), "a foreign plain marker became a chapter");
    // a program's marker in a block comes in as the person's: a check's kind is never made by a paste
    let check = Marker { kind: MarkerKind::Check { check: "black".into() }, ..Marker::at(Tick::ZERO) };
    m.apply_batch(paste(&ClipBlock { markers: vec![check], ..Default::default() }, Tick(80 * SEC))).unwrap();
    assert_eq!(kind_at(&m, 80 * SEC), Some(MarkerKind::Mine), "a paste made a check's marker");
}

/// t4361: chapters at 0, 40, 95 and 160 s of 200 s with a plain marker at 70 s: the whole list and the region
/// 60–150 s, opened by the chapter in effect at its start.
#[test]
fn t4361_the_list_of_the_whole_project_and_of_a_region() {
    let mut p = with(vec![chapter(0, "Intro"), chapter(40 * SEC, "Import"), chapter(95 * SEC, "The cut"), chapter(160 * SEC, "Export")]);
    p.markers.push(Marker { name: "work".into(), ..Marker::at(Tick(70 * SEC)) });
    let spans = |l: &chapters::ChapterList| -> Vec<(i64, i64, String)> {
        l.items.iter().map(|c| (c.start.0 / SEC, c.end.0 / SEC, c.title.clone())).collect()
    };
    let whole = chapters::list(&p, Tick::ZERO, Tick(200 * SEC));
    assert_eq!(
        spans(&whole),
        vec![(0, 40, "Intro".into()), (40, 95, "Import".into()), (95, 160, "The cut".into()), (160, 200, "Export".into())]
    );
    assert!(whole.findings.is_empty(), "{:?}", whole.findings);
    let region = chapters::list(&p, Tick(60 * SEC), Tick(150 * SEC));
    assert_eq!(spans(&region), vec![(0, 35, "Import".into()), (35, 90, "The cut".into())]);
    assert_eq!(region.items[0].marker, Tick(40 * SEC), "the opening chapter names its marker");
    assert!(chapters::list(&with(vec![]), Tick::ZERO, Tick(SEC)).items.is_empty());
}

/// t4362: the description text and YouTube's three rules on the written seconds; an unnamed chapter is titled by
/// its place; an hour or longer writes `h:mm:ss` on every line; no finding changes the list.
#[test]
fn t4362_the_description_list_names_every_break() {
    let ok = chapters::list(&with(vec![chapter(0, "Intro"), chapter(40 * SEC, "Import"), chapter(95 * SEC, "Cut")]), Tick::ZERO, Tick(200 * SEC));
    assert_eq!(chapters::youtube_text(&ok), "00:00 Intro\n00:40 Import\n01:35 Cut\n");
    assert!(ok.findings.is_empty(), "{:?}", ok.findings);

    let late = chapters::list(&with(vec![chapter(5 * SEC, "A"), chapter(40 * SEC, "B")]), Tick::ZERO, Tick(200 * SEC));
    assert_eq!(late.findings, vec![Finding::NoChapterAtStart { first: 5 }, Finding::TooFew(2)]);
    assert_eq!(chapters::youtube_text(&late), "00:05 A\n00:40 B\n", "a finding moved or added a chapter");

    let short = chapters::list(&with(vec![chapter(0, "A"), chapter(8 * SEC, "B"), chapter(30 * SEC, "C")]), Tick::ZERO, Tick(200 * SEC));
    assert_eq!(short.findings, vec![Finding::TooShort { title: "A".into(), at: 0, secs: 8 }]);
    // on the written seconds: 9.9 s from a floored start is still 10 written seconds apart
    let edge = chapters::list(&with(vec![chapter(0, "A"), chapter(10 * SEC + 1, "B"), chapter(30 * SEC, "C")]), Tick::ZERO, Tick(41 * SEC));
    assert!(edge.findings.is_empty(), "{:?}", edge.findings);

    let hour = chapters::list(&with(vec![chapter(0, "A"), chapter(61 * 60 * SEC, "B"), chapter(62 * 60 * SEC, "C")]), Tick::ZERO, Tick(65 * 60 * SEC));
    assert_eq!(chapters::youtube_text(&hour), "0:00:00 A\n1:01:00 B\n1:02:00 C\n");

    let unnamed = chapters::list(&with(vec![chapter(0, "A"), chapter(20 * SEC, ""), chapter(40 * SEC, "C")]), Tick::ZERO, Tick(60 * SEC));
    assert_eq!(unnamed.items[1].title, "Chapter 2");
    assert_eq!(unnamed.findings, vec![Finding::Untitled { n: 2, at: 20 }]);
    assert!(chapters::YOUTUBE_RULES.source.starts_with("https://"));
}
