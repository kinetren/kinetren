//! auto-ducking-by-role, section 1 (model and format): t3914 — a key cycle is refused by name
//! (D2: "Cycles refused by name", the owner's E1/E2 ground — no rule by event kind, the sections
//! are what is MARKED); t3918 — roles, the palette and the ducking rules are written by content,
//! an R.65 project (a single track key on a compressor's slot source) round-trips byte-equal
//! (D6); plus the guards of the span machinery the rules read (D3): effective roles, marked
//! spans, the merge at `2 × fade`, the marked count, the role surviving a split (D9.6).

use kt_model::project_file::{
    from_text, to_text, version_for, ProjectFileError, PROJECT_FILE_VERSION_DUCKING, PROJECT_FILE_READS,
};
use kt_time::TickRange;
use kt_model::sources::{SourceOf, SourceRef};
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

fn fx(id: &str) -> FxInstance {
    kt_plugins_builtin::install();
    FxInstance::plugin(id).unwrap_or_else(|| panic!("{id} is not registered"))
}

fn clip(id: u64, kind: ClipKind, lane: u32, fx: Vec<FxInstance>) -> ClipEvent {
    ClipEvent {
        role: None,
        holds: Vec::new(),
        trackers: Vec::new(),
        id: ClipId(id),
        link_group: None,
        kind,
        lane,
        start: Tick::ZERO,
        duration: Tick(90_000 * 5),
        source_in: Tick::ZERO,
        media: MediaId(1),
        gain_db: 0.0,
        reversed: false,
        fx,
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
    }
}

/// The working scene: a speech event on audio row 0 (track 2), one on audio row 1 (track 3),
/// a music event on audio row 0 under the first speech.
fn scene() -> TimelineModel {
    kt_plugins_builtin::install();
    let mut p = Project::new(settings());
    p.media.push(MediaRef::new(MediaId(1), "a.wav"));
    p.clips.push(clip(10, ClipKind::Audio, 0, vec![]));
    p.clips.push(clip(11, ClipKind::Audio, 1, vec![]));
    p.ensure_tracks(LaneKind::Audio, 2);
    p.validate().expect("scene guard");
    TimelineModel::new(p)
}

fn audio_track(p: &Project, rank: u32) -> TrackId {
    p.track_at(LaneKind::Audio, rank).unwrap().id
}

fn key(tracks: Vec<TrackId>, roles: &[&str]) -> KeySet {
    KeySet { tracks, roles: roles.iter().map(|s| s.to_string()).collect() }
}

fn ducking(key: KeySet) -> Ducking {
    Ducking {
        content: ContentRule { reduce_db: -12.0, fade_ms: 250, key },
        titles: vec![TitleRule { roles: vec![ROLE_TITLE.to_string()], rule: TitleAction::Raise(6.0), fade_ms: 400 }],
    }
}

/// t3914: a track that keys on itself — directly, or through a role its own events carry — and
/// two tracks that key on each other: both commands refused with `SidechainCycle` naming the
/// track, the project unchanged (D2, t3914's own scenario).
#[test]
fn t3914_a_key_cycle_is_refused_by_name() {
    let mut m = scene();
    let t0 = audio_track(m.project(), 0);
    let t1 = audio_track(m.project(), 1);

    // the direct self-listing is the key's own refusal ("or is the track itself")
    let err = m
        .apply(Command::SetDucking { track: t0, ducking: Some(ducking(key(vec![t0], &[]))) })
        .unwrap_err();
    assert_eq!(err, CommandError::SidechainKeyInvalid(t0), "the refusal must name the track: {err}");

    // a track keys on itself THROUGH a role its own events carry: its speech event feeds its own
    // key — the same closed circle, refused by name
    m.apply(Command::SetRole { clips: vec![ClipId(10)], tracks: vec![], markers: vec![], areas: vec![], role: Some("Speech".into()) }).unwrap();
    let depth = m.undo_depth();
    let err = m
        .apply(Command::SetDucking { track: t0, ducking: Some(ducking(key(vec![], &["Speech"]))) })
        .unwrap_err();
    assert_eq!(err, CommandError::SidechainCycle(t0), "the refusal must name the track: {err}");
    assert_eq!(m.undo_depth(), depth, "a refused command is no history step");

    // two tracks keying on each other: the second command closes the circle and is refused,
    // naming the track it was setting
    m.apply(Command::SetDucking { track: t0, ducking: Some(ducking(key(vec![t1], &[]))) }).unwrap();
    let text_after_legal = to_text(m.project(), None);
    let depth = m.undo_depth();
    let err = m
        .apply(Command::SetDucking { track: t1, ducking: Some(ducking(key(vec![t0], &[]))) })
        .unwrap_err();
    assert_eq!(err, CommandError::SidechainCycle(t1), "the refusal must name the track: {err}");
    assert_eq!(m.undo_depth(), depth, "a refused command is no history step");
    assert_eq!(to_text(m.project(), None), text_after_legal, "the refused key left no trace");
    // the first key stands; the project still validates
    assert!(m.project().track(t0).unwrap().ducking.is_some(), "the legal key of the pair stands");
    m.project().validate().expect("the scene stays legal");
}

/// t3918: roles on things, the palette and the ducking rules raise the file version BY CONTENT
/// (22); an R.65 project — a compressor keyed by one track on a slot source — round-trips
/// byte-equal and stays under the new version; a reader of the previous ceiling refuses the new
/// file naming the version (D6).
#[test]
fn t3918_roles_and_ducking_are_written_by_content() {
    kt_plugins_builtin::install();

    // the R.65 project: a compressor on a track chain, keyed by the other audio track
    let mut r65 = Project::new(settings());
    r65.media.push(MediaRef::new(MediaId(1), "a.wav"));
    r65.clips.push(clip(10, ClipKind::Audio, 0, vec![]));
    r65.clips.push(clip(11, ClipKind::Audio, 1, vec![]));
    r65.ensure_tracks(LaneKind::Audio, 2);
    let (a0, a1) = (audio_track(&r65, 0), audio_track(&r65, 1));
    {
        let t = r65.track_mut(a0).unwrap();
        t.fx = vec![fx("compressor")];
        t.fx_in = vec![SlotInputs { source: Some(SourceRef::new(SourceOf::Track(a1))), ..Default::default() }];
    }
    r65.validate().expect("the R.65 scene guard");
    let t65 = to_text(&r65, None);
    let back65 = from_text(&t65).unwrap();
    assert_eq!(to_text(&back65.project, None), t65, "an R.65 project is byte-equal after the round trip");
    assert!(
        version_for(&back65.project) < PROJECT_FILE_VERSION_DUCKING,
        "an R.65 project carries no ducking content: version {}",
        version_for(&back65.project)
    );

    // the new content: a palette, roles on an event, a track and an area, a Section marker, a
    // two-track key and "Mute" for titles
    let mut p = Project::new(settings());
    p.media.push(MediaRef::new(MediaId(1), "a.wav"));
    p.clips.push(clip(10, ClipKind::Audio, 0, vec![]));
    p.ensure_tracks(LaneKind::Audio, 2);
    let a0 = audio_track(&p, 0);
    let a1 = audio_track(&p, 1);
    p.roles = vec![RoleDef { name: "Sponsor".into(), color: "ff8800".into() }];
    p.clips.edit_if(|c| c.id == ClipId(10), |c| c.role = Some("Speech".into()));
    p.track_mut(a1).unwrap().role = Some(ROLE_DIALOGUE.to_string());
    p.areas.push(MarkedArea {
        role: Some(ROLE_TITLE.to_string()),
        name: "titles".into(),
        start: Tick::ZERO,
        duration: Tick(90_000),
        lanes: vec![],
        color: None,
    });
    p.track_mut(a0).unwrap().ducking = Some(Ducking {
        content: ContentRule { reduce_db: -12.0, fade_ms: 250, key: key(vec![a1], &["Speech"]) },
        titles: vec![TitleRule { roles: vec![ROLE_TITLE.to_string(), "Sponsor".into()], rule: TitleAction::Mute, fade_ms: 400 }],
    });
    assert!(p.has_ducking(), "the content predicate sees the new carriers");
    assert_eq!(version_for(&p), PROJECT_FILE_VERSION_DUCKING, "the version is raised by content");
    let t = to_text(&p, None);
    assert!(t.contains(&format!("\"kinetren\": {PROJECT_FILE_VERSION_DUCKING}")), "the file stamps its version");
    let back = from_text(&t).unwrap();
    assert_eq!(back.project, p, "the new rows read back equal");

    // a build that reads up to the previous ceiling refuses the file, naming the version.
    // The ceiling moved with the re-grounding: point-tracker took 23 beside the ducking's
    // 22, so "above the ceiling" walks THIS build's READS (the sibling tests' form).
    let above = PROJECT_FILE_READS + 1;
    let newer = t.replace(&format!("\"kinetren\": {PROJECT_FILE_VERSION_DUCKING}"), &format!("\"kinetren\": {above}"));
    assert!(matches!(from_text(&newer), Err(ProjectFileError::TooNew { version }) if version == above));
    const { assert!(PROJECT_FILE_READS >= PROJECT_FILE_VERSION_DUCKING, "this build reads what it writes") };
}

/// The addresses of a role are checked: an unknown clip, track, area or marker is named; an
/// empty role name is refused; the run kinds of markers never take a role; the palette refuses
/// duplicates. Green on arrival — the guard of the refusals the section's gestures stand on.
#[test]
fn t3914b_role_addresses_are_checked() {
    let mut m = scene();
    let t0 = audio_track(m.project(), 0);
    // a run's marker stands where its run put it (marker-kinds D2): the person cannot make one
    m.apply(Command::ReplaceMarkersOfKind {
        kind: MarkerKind::Check { check: "x".into() },
        markers: vec![Marker { note: "too loud".into(), kind: MarkerKind::Check { check: "x".into() }, ..Marker::at(Tick(90_000)) }],
    })
    .unwrap();
    m.apply(Command::AddArea(MarkedArea {
        role: None,
        name: "final".into(),
        start: Tick::ZERO,
        duration: Tick(90_000),
        lanes: vec![],
        color: None,
    }))
    .unwrap();

    let refused = |m: &mut TimelineModel, cmd: Command| m.apply(cmd).unwrap_err();
    assert_eq!(refused(&mut m, Command::SetRole { clips: vec![ClipId(99)], tracks: vec![], markers: vec![], areas: vec![], role: Some("T".into()) }), CommandError::ClipNotFound(ClipId(99)));
    assert_eq!(refused(&mut m, Command::SetRole { clips: vec![], tracks: vec![TrackId(99)], markers: vec![], areas: vec![], role: Some("T".into()) }), CommandError::TrackNotFound(TrackId(99)));
    assert_eq!(refused(&mut m, Command::SetRole { clips: vec![], tracks: vec![], markers: vec![], areas: vec!["nope".into()], role: Some("T".into()) }), CommandError::AreaNotFound("nope".into()));
    assert_eq!(refused(&mut m, Command::SetRole { clips: vec![], tracks: vec![], markers: vec![Tick(180_000)], areas: vec![], role: Some("T".into()) }), CommandError::MarkerNotFound(Tick(180_000)));
    assert_eq!(refused(&mut m, Command::SetRole { clips: vec![], tracks: vec![], markers: vec![], areas: vec![], role: Some("  ".into()) }), CommandError::RoleUnnamed);
    // a run's marker is never the person's to mark (marker-kinds D1)
    assert!(matches!(
        refused(&mut m, Command::SetRole { clips: vec![], tracks: vec![], markers: vec![Tick(90_000)], areas: vec![], role: Some("Title".into()) }),
        CommandError::MarkerKindRefused(_)
    ));
    assert_eq!(
        refused(&mut m, Command::SetRoles { roles: vec![RoleDef { name: "A".into(), color: "000000".into() }, RoleDef { name: "A".into(), color: "111111".into() }] }),
        CommandError::RoleTaken("A".into())
    );
    assert_eq!(refused(&mut m, Command::SetRoles { roles: vec![RoleDef { name: " ".into(), color: "000000".into() }] }), CommandError::RoleUnnamed);

    // ducking belongs on an audio track, in range, keyed by real audio tracks of the reel
    let video = m.project().track_at(LaneKind::Video, 0).unwrap().id;
    assert_eq!(
        refused(&mut m, Command::SetDucking { track: video, ducking: Some(ducking(key(vec![], &[]))) }),
        CommandError::DuckingTrack(video)
    );
    let mut loud = ducking(key(vec![t0], &[]));
    loud.content.reduce_db = -61.0;
    assert_eq!(refused(&mut m, Command::SetDucking { track: t0, ducking: Some(loud) }), CommandError::DuckingRange(t0));
    let mut high = ducking(key(vec![], &[]));
    high.titles = vec![TitleRule { roles: vec![], rule: TitleAction::Raise(13.0), fade_ms: 400 }];
    assert_eq!(refused(&mut m, Command::SetDucking { track: t0, ducking: Some(high) }), CommandError::DuckingRange(t0));
    assert_eq!(
        refused(&mut m, Command::SetDucking { track: t0, ducking: Some(ducking(key(vec![video], &[]))) }),
        CommandError::SidechainKeyInvalid(video)
    );
    // `None` takes the rules off a track that has none — a legal no-op
    m.apply(Command::SetDucking { track: t0, ducking: None }).unwrap();
}

/// The role travels: one command marks events, a track, a range marker and an area together (one
/// undo step), the marker's kind becomes `Section` and back to `Mine`; the effective role of an
/// event is its own, else its track's; a split keeps the role (D9.1, D9.6). Green on arrival.
#[test]
fn t3914c_the_role_travels() {
    let mut m = scene();
    let t0 = audio_track(m.project(), 0);
    m.apply(Command::AddMarker { at: Tick(90_000), duration: Tick(90_000) }).unwrap();
    m.apply(Command::AddArea(MarkedArea {
        role: None,
        name: "titles".into(),
        start: Tick::ZERO,
        duration: Tick(90_000),
        lanes: vec![],
        color: None,
    }))
    .unwrap();

    let depth = m.undo_depth();
    m.apply(Command::SetRole {
        clips: vec![ClipId(10)],
        tracks: vec![t0],
        markers: vec![Tick(90_000)],
        areas: vec!["titles".into()],
        role: Some(ROLE_TITLE.to_string()),
    })
    .unwrap();
    assert_eq!(m.undo_depth(), depth + 1, "one gesture is one undo step");
    let p = m.project();
    assert_eq!(p.clips.iter().find(|c| c.id == ClipId(10)).unwrap().role.as_deref(), Some(ROLE_TITLE));
    assert_eq!(p.track(t0).unwrap().role.as_deref(), Some(ROLE_TITLE));
    assert_eq!(p.markers[0].kind, MarkerKind::Section { role: ROLE_TITLE.to_string() }, "a marker's role is its kind");
    assert_eq!(p.areas[0].role.as_deref(), Some(ROLE_TITLE));

    // the effective role: the event's own wins over the track's; an unmarked event on the marked
    // track takes the track's role (D9.1)
    let mut m2 = m.clone();
    m2.apply(Command::AddClip(clip(12, ClipKind::Audio, 0, vec![]))).unwrap();
    let p2 = m2.project();
    assert_eq!(roles::effective_role(p2, p2.clips.iter().find(|c| c.id == ClipId(10)).unwrap()).as_deref(), Some(ROLE_TITLE));
    assert_eq!(roles::effective_role(p2, p2.clips.iter().find(|c| c.id == ClipId(12)).unwrap()).as_deref(), Some(ROLE_TITLE), "a track's events carry its role");
    assert_eq!(roles::effective_role(p2, p2.clips.iter().find(|c| c.id == ClipId(11)).unwrap()), None, "the other track carries nothing");
    m.apply(Command::SetRole { clips: vec![ClipId(10)], tracks: vec![], markers: vec![], areas: vec![], role: Some("Sponsor".into()) }).unwrap();
    let p = m.project();
    assert_eq!(roles::effective_role(p, p.clips.iter().find(|c| c.id == ClipId(10)).unwrap()).as_deref(), Some("Sponsor"), "the event's own role wins");

    // each gesture undoes whole: the first undo takes the Sponsor mark back, the second the
    // whole marking gesture — the marker returns to the person's own kind
    m.undo().unwrap();
    let p = m.project();
    assert_eq!(p.clips.iter().find(|c| c.id == ClipId(10)).unwrap().role.as_deref(), Some(ROLE_TITLE), "the first undo takes the last gesture back");
    m.undo().unwrap();
    let p = m.project();
    assert_eq!(p.track(t0).unwrap().role, None);
    assert!(p.markers[0].kind.is_mine(), "a role off a marker is the person's own kind again");
    assert_eq!(p.areas[0].role, None);

    // a split keeps the role on both halves (D9.6)
    m.apply(Command::SetRole { clips: vec![ClipId(10)], tracks: vec![], markers: vec![], areas: vec![], role: Some(ROLE_MUSIC.to_string()) }).unwrap();
    m.apply(Command::Split { id: ClipId(10), at: Tick(90_000 * 2), new_id: ClipId(20), new_group: None }).unwrap();
    let p = m.project();
    assert_eq!(p.clips.iter().filter(|c| c.id == ClipId(10) || c.id == ClipId(20)).filter(|c| c.role.as_deref() == Some(ROLE_MUSIC)).count(), 2, "both halves keep the role");
}

/// The spans of what is marked (D3): an event's own span, a marked track's events' spans, a range
/// marker's and an area's own span — merged where closer than `2 × fade`, exactly `2 × fade`
/// apart staying apart; the marked count counts the things the person marked, not the spans.
/// Green on arrival — the guard of what t3911's envelope reads.
#[test]
fn t3914d_marked_spans_and_the_merge() {
    let mut m = scene();
    let t0 = audio_track(m.project(), 0);
    // the music event on row 0 is NOT marked; a marked track's events come through the track's role
    m.apply(Command::SetRole { clips: vec![ClipId(11)], tracks: vec![], markers: vec![], areas: vec![], role: Some(ROLE_TITLE.to_string()) }).unwrap();
    m.apply(Command::AddMarker { at: Tick(90_000 * 30), duration: Tick(90_000 * 10) }).unwrap();
    m.apply(Command::SetRole { clips: vec![], tracks: vec![], markers: vec![Tick(90_000 * 30)], areas: vec![], role: Some(ROLE_TITLE.to_string()) }).unwrap();
    m.apply(Command::AddArea(MarkedArea {
        role: Some(ROLE_TITLE.to_string()),
        name: "cards".into(),
        start: Tick(90_000 * 5 + 1_800), // 20 ms after the marked event's end (5 s)
        duration: Tick(90_000 * 5),
        lanes: vec![],
        color: None,
    }))
    .unwrap();

    let p = m.project();
    assert_eq!(roles::marked_count(p, ROLE_TITLE), 3, "the event, the marker and the area are the marked things");
    assert_eq!(roles::marked_count(p, "Nobody"), 0);

    // raw spans: the marked event (0..5 s of its own), the marker (30..40 s), the area (5.02..10.02 s)
    let raw = roles::marked_spans(p, ROLE_TITLE);
    assert_eq!(raw.len(), 3, "three raw spans before the merge: {raw:?}");

    // fade 25 ms → gap 50 ms: the event's span and the area's sit 20 ms apart — ONE section;
    // the marker is far away — its own
    let fade = Tick(2_250); // 25 ms; the gap is 50 ms
    let merged = roles::merge_spans(raw.clone(), Tick(fade.0 * 2));
    assert_eq!(merged.len(), 2, "the touching pair merges: {merged:?}");

    // exactly `2 × fade` apart — two sections ("closer than" is strict)
    let (a, b) = (TickRange::new(Tick(0), Tick(1_000)), TickRange::new(Tick(1_200), Tick(2_000)));
    let out = roles::merge_spans(vec![a, b], Tick(200));
    assert_eq!(out.len(), 2, "the spans touch at the gap's end and stay apart: {out:?}");
    let out = roles::merge_spans(vec![a, TickRange::new(Tick(1_100), Tick(2_000))], Tick(200));
    assert_eq!(out.len(), 1, "closer than the gap is one span: {out:?}");

    // the index answers the same as the fresh walk
    let idx = roles::RoleSpans::of(p);
    assert_eq!(idx.spans(ROLE_TITLE, fade), roles::merge_spans(raw.clone(), Tick(fade.0 * 2)), "the index and the walk agree");
    assert_eq!(idx.spans("Nobody", fade), Vec::new());
    assert!(idx.roles().any(|r| r == ROLE_TITLE));
    assert_eq!(roles::role_spans(p, ROLE_TITLE, fade), idx.spans(ROLE_TITLE, fade), "the project method is the index's walk");

    // a point marker carries no span
    m.apply(Command::AddMarker { at: Tick(90_000 * 60), duration: Tick::ZERO }).unwrap();
    m.apply(Command::SetRole { clips: vec![], tracks: vec![], markers: vec![Tick(90_000 * 60)], areas: vec![], role: Some(ROLE_TITLE.to_string()) }).unwrap();
    let before = roles::marked_spans(m.project(), ROLE_TITLE).len();
    assert_eq!(before, raw.len(), "a point marker adds no span");
    let _ = t0;
}
