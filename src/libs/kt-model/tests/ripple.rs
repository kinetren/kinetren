//! ripple-and-trim-modes: the one shift rule (`ripple_plan`), the commands it needs (`MoveForeign`, `SetTimelineEnd`,
//! `Slip`) and the ripple after the fact (`amend_batch`).

use kt_model::*;
use kt_time::Tick;

const S: i64 = 90_000;
const V: LaneKind = LaneKind::Video;
const A: LaneKind = LaneKind::Audio;

fn clip(id: u64, kind: ClipKind, lane: u32, start: i64, dur: i64, group: Option<u64>) -> ClipEvent {
    ClipEvent {
        role: None,
        holds: Vec::new(),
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
        link_group: group.map(GroupId),
        kind,
        lane,
        start: Tick(start),
        duration: Tick(dur),
        source_in: Tick(10 * S),
        media: MediaId(1),
        gain_db: 0.0,
        reversed: false,
        fx_bypass: vec![],
        fx_auto: vec![],
        fx: vec![],
        opacity: 1.0,
        fx_off: false,
        fx_in: Vec::new(),
    }
}

fn base() -> Project {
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
    p.ensure_tracks(V, 2);
    p.ensure_tracks(A, 2);
    p
}

fn all(refs: bool) -> RippleScope {
    RippleScope { tracks: RippleTracks::All, refs }
}

/// The edit `cmds` and its ripple at `at` by `delta`, planned on the edit's result, in one undo step.
fn rippled(m: &mut TimelineModel, cmds: Vec<Command>, at: i64, delta: i64, scope: &RippleScope) -> Result<RipplePlan, RippleRefusal> {
    let after = m.preview(&cmds).expect("the edit itself is legal");
    let plan = ripple_plan(&after, Tick(at), Tick(delta), scope, None, m.bands())?;
    let mut batch = cmds;
    batch.extend(plan.cmds.iter().cloned());
    m.apply_batch(batch).expect("the rippled batch is legal");
    Ok(plan)
}

fn start_of(m: &TimelineModel, id: u64) -> i64 {
    m.project().clips.iter().find(|c| c.id == ClipId(id)).map(|c| c.start.0).expect("no such event")
}

/// t3415 (ripple-and-trim-modes D1): a rippled delete moves everything after it — events with their transition, the
/// range marker, the named area, the morph block, the camera event, the foreign placeholder and the editing end — in
/// one undo step; Undo gives back the project byte for byte.
#[test]
fn t3415_a_rippled_delete_moves_the_tail_and_keeps_the_transitions() {
    kt_plugins_builtin::install();
    let mut p = base();
    p.ensure_tracks(LaneKind::Morph, 1);
    p.ensure_tracks(LaneKind::Camera, 1);
    p.clips.push(clip(1, ClipKind::Video, 0, 0, 2 * S, None));
    p.clips.push(clip(2, ClipKind::Video, 0, 2 * S, 2 * S, None));
    p.clips.push(clip(3, ClipKind::Video, 0, 4 * S, 2 * S, None));
    p.clips.push(clip(4, ClipKind::Video, 0, 6 * S, 2 * S, None));
    p.transitions.push(TransitionEvent {
        id: TransitionId(1),
        a: Some(ClipId(3)),
        b: Some(ClipId(4)),
        in_offset: Tick(S / 4),
        out_offset: Tick(S / 4),
        kind: TransitionKind::Crossfade,
        audio: Default::default(),
        auto: vec![],
        invert: false,
    });
    let mut range = Marker::named(Tick(7 * S), "end");
    range.duration = Tick(S);
    p.markers.push(range);
    p.areas.push(MarkedArea {
    role: None, name: "tail".into(), start: Tick(5 * S), duration: Tick(4 * S), lanes: vec![], color: None });
    p.morphers.push(MorpherEvent {
        id: MorphId(1),
        lane: 0,
        start: Tick(13 * S / 2),
        duration: Tick(S),
        targets: MorphTargets::Below,
        patch: Default::default(),
        timed: true,
        strength: 1.0,
        fade_in: Tick::ZERO,
        fade_out: Tick::ZERO,
        enabled: true,
    });
    p.cameras.push(CameraEvent {
        ease: true,
        id: CameraId(1),
        lane: 0,
        start: Tick(5 * S),
        duration: Tick(S),
        name: String::new(),
        cam: CameraParams::default(),
        keyframes: vec![],
        auto: vec![],
    });
    p.foreign.push(ForeignEvent { key: 9, kind: ClipKind::Video, lane: 0, start: Tick(9 * S), duration: Tick(S) });
    p.timeline_end = Some(Tick(12 * S));
    p.validate().unwrap();
    let mut m = TimelineModel::new(p);
    let before = m.document();
    let depth = m.undo_depth();
    rippled(&mut m, vec![Command::RemoveClip { id: ClipId(2) }], 4 * S, -2 * S, &all(true)).expect("refused");
    let p = m.project();
    assert_eq!((start_of(&m, 3), start_of(&m, 4)), (2 * S, 4 * S), "the events after the point did not move by 2 s");
    assert_eq!(start_of(&m, 1), 0, "an event before the point moved");
    let t = p.transitions.iter().find(|t| t.id == TransitionId(1)).expect("the transition died");
    assert_eq!((t.in_offset, t.out_offset), (Tick(S / 4), Tick(S / 4)), "the transition's offsets changed");
    assert_eq!((p.markers[0].t, p.markers[0].duration), (Tick(5 * S), Tick(S)), "the range marker did not move whole");
    assert_eq!((p.areas[0].start, p.areas[0].duration), (Tick(3 * S), Tick(4 * S)), "the area did not move");
    assert_eq!(p.morphers[0].start, Tick(9 * S / 2), "the morph block did not move");
    assert_eq!(p.cameras[0].start, Tick(3 * S), "the camera event did not move");
    assert_eq!(p.foreign[0].start, Tick(7 * S), "the foreign placeholder did not move");
    assert_eq!(p.timeline_end, Some(Tick(10 * S)), "the editing end did not move");
    assert_eq!(m.undo_depth(), depth + 1, "the delete and its ripple are not one undo step");
    m.undo().expect("undo");
    assert_eq!(m.document(), before, "one Undo does not give back the project byte for byte");
}

/// t3416: a pair whose audio starts a frame before its video moves once, by exactly the ripple, the offset kept.
#[test]
fn t3416_a_link_pair_moves_once_and_in_sync() {
    let mut p = base();
    p.clips.push(clip(1, ClipKind::Video, 0, 0, 2 * S, None));
    p.clips.push(clip(2, ClipKind::Video, 0, 4 * S, 2 * S, Some(1)));
    p.clips.push(clip(3, ClipKind::Audio, 0, 4 * S - 3000, 2 * S, Some(1)));
    p.validate().unwrap();
    let mut m = TimelineModel::new(p);
    rippled(&mut m, vec![], 3 * S, -S, &all(false)).expect("refused");
    assert_eq!(start_of(&m, 2), 3 * S, "the video did not move by 1 s");
    assert_eq!(start_of(&m, 3), 3 * S - 3000, "the audio moved twice or not at all, or lost its frame's offset");
}

/// t3417: a ripple that would close a gap while an event on another track spans the point is refused, naming it.
#[test]
fn t3417_a_spanning_event_refuses_the_ripple_with_its_name() {
    let mut p = base();
    p.clips.push(clip(1, ClipKind::Video, 0, 0, S, None));
    p.clips.push(clip(2, ClipKind::Video, 0, 3 * S, S, None));
    p.clips.push(clip(7, ClipKind::Audio, 1, 0, 5 * S, None));
    p.validate().unwrap();
    let mut m = TimelineModel::new(p);
    let before = m.document();
    let depth = m.undo_depth();
    let got = ripple_plan(m.project(), Tick(2 * S), Tick(-S), &all(false), None, m.bands());
    assert_eq!(got, Err(RippleRefusal::Spanning { clip: ClipId(7) }), "the spanning music event was not named");
    assert_eq!((m.document(), m.undo_depth()), (before, depth), "a refused ripple changed something");
    // on the affected track only, the music track stays and nothing spans
    let scope = RippleScope { tracks: RippleTracks::Affected(vec![(V, 0)]), refs: false };
    rippled(&mut m, vec![], 2 * S, -S, &scope).expect("the affected track's ripple was refused");
    assert_eq!(start_of(&m, 2), 2 * S);
}

/// t3418: ten adjacent markers after the point move left by less than their spacing without a collision; a ripple that
/// would put one on the tick of a marker before the point is refused naming both.
#[test]
fn t3418_markers_move_in_a_safe_order_and_never_merge() {
    let mut p = base();
    p.markers.push(Marker::named(Tick(S), "before"));
    for i in 0..10 {
        p.markers.push(Marker::named(Tick(4 * S + i * S / 10), format!("m{i}")));
    }
    p.validate().unwrap();
    let mut m = TimelineModel::new(p);
    rippled(&mut m, vec![], 3 * S, -S / 20, &all(true)).expect("refused");
    assert!(m.project().markers.iter().any(|mk| mk.t == Tick(4 * S - S / 20)), "the markers did not move");
    assert_eq!(m.project().markers.len(), 11, "a marker merged");
    // the first moved marker brought onto "before" exactly (one strictly inside the removed time refuses as
    // `MarkerInSpan` first, t3418b)
    let first = 4 * S - S / 20;
    let got = ripple_plan(m.project(), Tick(first), Tick(-(first - S)), &all(true), None, m.bands());
    assert_eq!(got, Err(RippleRefusal::MarkerCollision { moving: Tick(first), standing: Tick(S) }));
}

/// t4239: at the root with a locked music track — every unlocked row moves, the locked one stays and is named; a pair
/// with a member on the locked track refuses the ripple naming it.
#[test]
fn t4239_a_locked_track_stays_and_a_locked_pair_refuses() {
    let mut p = base();
    p.clips.push(clip(1, ClipKind::Video, 0, 0, S, None));
    p.clips.push(clip(2, ClipKind::Video, 0, 3 * S, S, None));
    p.clips.push(clip(5, ClipKind::Audio, 1, 6 * S, S, None));
    p.track_at_mut(A, 1).unwrap().lock = true;
    p.validate().unwrap();
    let music = p.track_at(A, 1).unwrap().id;
    let mut m = TimelineModel::new(p);
    let plan = rippled(&mut m, vec![], 2 * S, -S, &all(false)).expect("refused");
    assert_eq!(start_of(&m, 2), 2 * S, "the unlocked row did not move");
    assert_eq!(start_of(&m, 5), 6 * S, "the locked track moved");
    assert_eq!(plan.locked, vec![music], "the locked track was not named");
    // a pair whose audio lies on the locked track
    let mut p = m.document();
    p.track_at_mut(A, 1).unwrap().lock = false;
    p.clips.push(clip(8, ClipKind::Video, 0, 8 * S, S, Some(3)));
    p.clips.push(clip(9, ClipKind::Audio, 1, 8 * S, S, Some(3)));
    p.track_at_mut(A, 1).unwrap().lock = true;
    let m = TimelineModel::new(p);
    let got = ripple_plan(m.project(), Tick(7 * S), Tick(-S), &RippleScope { tracks: RippleTracks::Affected(vec![(V, 0)]), refs: false }, None, m.bands());
    assert_eq!(got, Err(RippleRefusal::LockedPartner { clip: ClipId(9) }), "the pair would part over the locked track");
}

/// t4240: with a composition expanded in place, a ripple at the root moves the instance as one event and nothing inside
/// it; a ripple inside the band moves the composition's own later events only.
#[test]
fn t4240_a_ripple_acts_in_the_reel_it_was_made_in() {
    let mut p = base();
    p.clips.push(clip(1, ClipKind::Video, 0, 0, S, None));
    let mut inst = clip(20, ClipKind::Video, 0, 3 * S, 2 * S, None);
    inst.media = MediaId(100);
    inst.source_in = Tick::ZERO;
    p.clips.push(inst);
    p.clips.push(clip(2, ClipKind::Video, 0, 6 * S, S, None));
    let mut s = Sequence::new(MediaId(100), "Piece");
    s.clips = vec![clip(11, ClipKind::Video, 0, 0, S, None), clip(12, ClipKind::Video, 0, S, S, None)].into();
    s.ensure_tracks(V, 1);
    p.sequences.push(s);
    p.validate().unwrap();
    let mut m = TimelineModel::new(p);
    assert!(m.expand_band(ClipId(20)), "the composition did not expand");
    let inner = |m: &TimelineModel| {
        let d = m.document();
        let s = d.sequences.iter().find(|s| s.id == MediaId(100)).unwrap();
        s.clips.iter().map(|c| (c.id.0, c.start.0)).collect::<Vec<_>>()
    };
    let inside = inner(&m);
    rippled(&mut m, vec![], 2 * S, -S, &all(false)).expect("the root's ripple was refused");
    assert_eq!((start_of(&m, 20), start_of(&m, 2)), (2 * S, 5 * S), "the root's later events did not move");
    assert_eq!(inner(&m), inside, "the ripple at the root moved events inside the composition");
    // inside the band: its second event is the point, the root's events stand
    let band = m.bands()[0];
    let at = m.project().clips.iter().find(|c| band.owns(V, c.lane) && c.start == Tick(3 * S)).map(|c| c.start).expect("the band's second event");
    let plan = ripple_plan(m.project(), at, Tick(S / 2), &all(false), Some(&band), m.bands()).expect("refused inside the band");
    m.apply_batch(plan.cmds).expect("the band's ripple is legal");
    assert_eq!(start_of(&m, 2), 5 * S, "a root event moved with the band's ripple");
    assert_eq!(inner(&m), vec![(11, 0), (12, S + S / 2)], "the composition's later event did not move inside it");
}

/// t3426 (D5): a slip moves the material under a fixed event and its partner: start and length unchanged, `source_in`
/// moved, the key stays on its material frame; a slip before the material's start is refused.
#[test]
fn t3426_slip_keeps_place_and_length() {
    kt_plugins_builtin::install();
    let mut p = base();
    let mut v = clip(1, ClipKind::Video, 0, 2 * S, 3 * S, Some(1));
    v.fx = vec![FxInstance::plugin("blur").expect("blur is registered")];
    v.fx_auto = vec![vec![ParamCurve {
        param: "radius".into(),
        keys: AutoKey::linear(vec![AutoKey::at(Tick(11 * S), 2.0), AutoKey::at(Tick(12 * S), 9.0)]),
        source: Default::default(),
    }]];
    p.clips.push(v);
    p.clips.push(clip(2, ClipKind::Audio, 0, 2 * S, 3 * S, Some(1)));
    p.validate().unwrap();
    let mut m = TimelineModel::new(p);
    m.apply(Command::Slip { id: ClipId(1), delta: Tick(S) }).expect("the slip was refused");
    for id in [1, 2] {
        let c = m.project().clips.iter().find(|c| c.id == ClipId(id)).unwrap().clone();
        assert_eq!((c.start, c.duration, c.source_in), (Tick(2 * S), Tick(3 * S), Tick(11 * S)), "event {id}: place, length or material");
    }
    let keys = &m.project().clips.iter().find(|c| c.id == ClipId(1)).unwrap().fx_auto[0][0].keys;
    assert_eq!(keys[0].t, Tick(11 * S), "the key left its material frame");
    assert!(m.apply(Command::Slip { id: ClipId(1), delta: Tick(-12 * S) }).is_err(), "a slip before the material's start passed");
    // past the material's known end (review R5): the media is 20 s, the event reads 11..14 s
    let mut p = m.document();
    p.media[0].duration = Some(Tick(20 * S));
    let mut m = TimelineModel::new(p);
    assert!(m.apply(Command::Slip { id: ClipId(1), delta: Tick(6 * S) }).is_ok(), "a slip up to the end was refused");
    assert!(m.apply(Command::Slip { id: ClipId(1), delta: Tick(S / 3) }).is_err(), "a slip past the material's end passed");
}

/// t4241 (D2): a ripple given after the edit joins the edit's undo step; after any other command it is a step of its
/// own.
#[test]
fn t4241_a_ripple_after_the_fact_joins_the_edit() {
    let mut p = base();
    p.clips.push(clip(1, ClipKind::Video, 0, 0, S, None));
    p.clips.push(clip(2, ClipKind::Video, 0, S, S, None));
    p.clips.push(clip(3, ClipKind::Video, 0, 2 * S, S, None));
    p.validate().unwrap();
    let mut m = TimelineModel::new(p);
    let before = m.document();
    let depth = m.undo_depth();
    m.apply_batch(vec![Command::RemoveClip { id: ClipId(2) }]).unwrap();
    let rev = m.revision();
    let plan = ripple_plan(m.project(), Tick(2 * S), Tick(-S), &all(false), None, m.bands()).unwrap();
    m.amend_batch(plan.cmds, rev).unwrap();
    assert_eq!(start_of(&m, 3), S, "the tail did not close the gap");
    assert_eq!(m.undo_depth(), depth + 1, "the ripple after the fact is a step of its own");
    m.undo().expect("undo");
    assert_eq!(m.document(), before, "one Undo does not give back both the delete and the ripple");
    // a stale revision: an ordinary step
    m.apply_batch(vec![Command::RemoveClip { id: ClipId(2) }]).unwrap();
    let stale = m.revision();
    m.apply(Command::SetGain { id: ClipId(1), gain_db: -3.0 }).unwrap();
    let plan = ripple_plan(m.project(), Tick(2 * S), Tick(-S), &all(false), None, m.bands()).unwrap();
    let d = m.undo_depth();
    m.amend_batch(plan.cmds, stale).unwrap();
    assert_eq!(m.undo_depth(), d + 1, "a ripple after another command joined a step that is not its edit's");
}

/// t3419 (D1 order with handles): an event joined to its left neighbour by a crossfade is deleted with ripple — the left
/// neighbour takes its handle back and the tail lands exactly at that restored end.
#[test]
fn t3419_the_handles_come_back_before_the_tail_moves() {
    let mut p = base();
    // 1 and 2 overlap by 0.5 s under a crossfade: 1's handle is that half second
    p.clips.push(clip(1, ClipKind::Video, 0, 0, 2 * S, None));
    p.clips.push(clip(2, ClipKind::Video, 0, 2 * S, 2 * S, None));
    p.clips.push(clip(3, ClipKind::Video, 0, 4 * S, S, None));
    p.transitions.push(TransitionEvent {
        id: TransitionId(1),
        a: Some(ClipId(1)),
        b: Some(ClipId(2)),
        in_offset: Tick(S / 4),
        out_offset: Tick(S / 4),
        kind: TransitionKind::Crossfade,
        audio: Default::default(),
        auto: vec![],
        invert: false,
    });
    p.validate().unwrap();
    let mut m = TimelineModel::new(p);
    let del = vec![Command::RemoveClip { id: ClipId(2) }];
    let after = m.preview(&del).unwrap();
    let mut delete = del;
    delete.extend(ops::restore_handles(m.project(), &after));
    let plan = rippled_delete(&m, delete, &[ClipId(2)], &all(false), None).expect("refused");
    m.apply_batch(plan.cmds).expect("the rippled delete is legal");
    let one = m.project().clips.iter().find(|c| c.id == ClipId(1)).unwrap().clone();
    assert_eq!(start_of(&m, 3), (one.start + one.duration).0, "the tail did not land at the left neighbour's restored end");
}

/// t3420 (D4): a rippled region cut over the middle of a linked pair keeps the left remainder's id, makes the right one
/// by Split with the pair kept, and closes the hole; the result is the manual split–trim–move.
#[test]
fn t3420_a_rippled_region_cut_keeps_the_remainders_identities() {
    let mut p = base();
    p.clips.push(clip(1, ClipKind::Video, 0, 0, 6 * S, Some(1)));
    p.clips.push(clip(2, ClipKind::Audio, 0, 0, 6 * S, Some(1)));
    p.clips.push(clip(3, ClipKind::Video, 0, 7 * S, S, None));
    p.validate().unwrap();
    let mut m = TimelineModel::new(p.clone());
    let (mut nc, mut ng) = (100, 50);
    let plan = rippled_region_cut(&m, Tick(2 * S), Tick(4 * S), &all(false), None, &mut nc, &mut ng).expect("refused");
    m.apply_batch(plan.cmds).expect("the rippled cut is legal");
    let ids: Vec<(u64, i64, i64, Option<u64>)> = {
        let mut v: Vec<_> = m.project().clips.iter().map(|c| (c.id.0, c.start.0, c.duration.0, c.link_group.map(|g| g.0))).collect();
        v.sort();
        v
    };
    assert_eq!(
        ids,
        vec![
            (1, 0, 2 * S, Some(1)),
            (2, 0, 2 * S, Some(1)),
            (3, 5 * S, S, None),
            (100, 2 * S, 2 * S, Some(50)),
            (101, 2 * S, 2 * S, Some(50)),
        ],
        "the remainders' ids, places or pairs are not the split–trim–move ones"
    );
    // the manual way: split at 4 s, trim the left part to 2 s, move the tail by −2 s
    let mut manual = TimelineModel::new(p);
    manual
        .apply_batch(vec![
            Command::Split { id: ClipId(1), at: Tick(4 * S), new_id: ClipId(100), new_group: Some(GroupId(50)) },
            Command::Split { id: ClipId(2), at: Tick(4 * S), new_id: ClipId(101), new_group: Some(GroupId(50)) },
            Command::TrimEnd { id: ClipId(1), new_end: Tick(2 * S) },
            Command::MoveClip { id: ClipId(100), new_start: Tick(2 * S), new_lane: 0 },
            Command::MoveClip { id: ClipId(3), new_start: Tick(5 * S), new_lane: 0 },
        ])
        .unwrap();
    let a = m.project().clips.iter().map(|c| format!("{c:?}")).collect::<std::collections::BTreeSet<_>>();
    let b = manual.project().clips.iter().map(|c| format!("{c:?}")).collect::<std::collections::BTreeSet<_>>();
    assert_eq!(a, b, "the rippled cut differs from the manual split–trim–move");
}

/// t3428 (D5): a slide of the middle of three butt-joined events trims only its neighbours; with a gap before it the
/// non-touching neighbour is not touched.
#[test]
fn t3428_slide_trims_only_butt_joined_neighbours() {
    let mut p = base();
    p.clips.push(clip(1, ClipKind::Video, 0, 0, 2 * S, None));
    p.clips.push(clip(2, ClipKind::Video, 0, 2 * S, 2 * S, None));
    p.clips.push(clip(3, ClipKind::Video, 0, 4 * S, 2 * S, None));
    p.clips.push(clip(4, ClipKind::Video, 1, 0, S, None));
    p.clips.push(clip(5, ClipKind::Video, 1, 2 * S, S, None));
    p.validate().unwrap();
    let mut m = TimelineModel::new(p);
    let (cmds, took) = slide_batch(m.project(), ClipId(2), Tick(S / 2)).unwrap();
    assert_eq!(took, Tick(S / 2));
    m.apply_batch(cmds).unwrap();
    let span = |m: &TimelineModel, id: u64| {
        let c = m.project().clips.iter().find(|c| c.id == ClipId(id)).unwrap();
        (c.start.0, c.duration.0)
    };
    assert_eq!((span(&m, 1), span(&m, 2), span(&m, 3)), ((0, 5 * S / 2), (5 * S / 2, 2 * S), (9 * S / 2, 3 * S / 2)));
    let (cmds, _) = slide_batch(m.project(), ClipId(5), Tick(S / 2)).unwrap();
    m.apply_batch(cmds).unwrap();
    assert_eq!((span(&m, 4), span(&m, 5)), ((0, S), (5 * S / 2, S)), "a non-touching neighbour was trimmed");
    // a linked partner that is not butt-joined on its own row stops at its neighbour there (N4)
    let mut p = base();
    p.clips.push(clip(11, ClipKind::Video, 0, 0, 2 * S, None));
    p.clips.push(clip(12, ClipKind::Video, 0, 2 * S, 2 * S, Some(7)));
    p.clips.push(clip(13, ClipKind::Video, 0, 4 * S, 2 * S, None));
    p.clips.push(clip(14, ClipKind::Audio, 0, 2 * S, 2 * S, Some(7)));
    p.clips.push(clip(15, ClipKind::Audio, 0, 4 * S + S / 4, S, None));
    p.validate().unwrap();
    let (_, took) = slide_batch(&p, ClipId(12), Tick(S)).unwrap();
    assert_eq!(took, Tick(S / 4), "the audio partner ran over the next audio event");
}

/// t3429 (D5): a roll at a plain cut trims both events by the same amount; past the right event's material start it is
/// clamped there.
#[test]
fn t3429_roll_at_a_plain_cut() {
    let mut p = base();
    p.clips.push(clip(1, ClipKind::Video, 0, 0, 2 * S, None));
    let mut b = clip(2, ClipKind::Video, 0, 2 * S, 2 * S, None);
    b.source_in = Tick(S / 3);
    p.clips.push(b);
    p.validate().unwrap();
    let mut m = TimelineModel::new(p);
    let ten = Tick(10 * 3000);
    let (cmds, took) = roll_batch(m.project(), ClipId(1), ten).unwrap();
    assert_eq!(took, ten);
    m.apply_batch(cmds).unwrap();
    assert_eq!((start_of(&m, 2), m.project().clips.iter().find(|c| c.id == ClipId(1)).unwrap().duration.0), (2 * S + ten.0, 2 * S + ten.0));
    // back past the right event's material start (it has S/3 + 10 frames before it): clamped there
    let (cmds, took) = roll_batch(m.project(), ClipId(1), Tick(-S)).unwrap();
    assert_eq!(took, Tick(-(S / 3 + ten.0)), "the roll was not clamped at the material's start");
    m.apply_batch(cmds).unwrap();
    assert_eq!(m.project().clips.iter().find(|c| c.id == ClipId(2)).unwrap().source_in, Tick::ZERO);

    // the left event's material end (review R6): 13 s of media, the left event reads 10..12 s — one second more
    let mut p = base();
    p.media[0].duration = Some(Tick(13 * S));
    p.clips.push(clip(1, ClipKind::Video, 0, 0, 2 * S, None));
    p.clips.push(clip(2, ClipKind::Video, 0, 2 * S, 2 * S, None));
    p.validate().unwrap();
    let (_, took) = roll_batch(&p, ClipId(1), Tick(3 * S)).unwrap();
    assert_eq!(took, Tick(S), "the roll was not stopped at the left event's material end");
    // ... and every member of its link group: the audio partner of the left event has less material
    let mut p = base();
    p.media.push(MediaRef { id: MediaId(2), path: "b.wav".into(), duration: Some(Tick(12 * S + S / 2)), still_of: None });
    p.clips.push(clip(1, ClipKind::Video, 0, 0, 2 * S, Some(1)));
    let mut a = clip(3, ClipKind::Audio, 0, 0, 2 * S, Some(1));
    a.media = MediaId(2);
    p.clips.push(a);
    p.clips.push(clip(2, ClipKind::Video, 0, 2 * S, 2 * S, None));
    p.validate().unwrap();
    let mut m = TimelineModel::new(p);
    let (cmds, took) = roll_batch(m.project(), ClipId(1), Tick(S)).unwrap();
    assert_eq!(took, Tick(S / 2), "the roll was not stopped at the partner's material end");
    m.apply_batch(cmds).expect("the clamped roll is legal");
    // an L-cut (N3): the left event's audio partner has the next audio event 0.25 s after its end — the roll stops there
    let mut p = base();
    p.clips.push(clip(1, ClipKind::Video, 0, 0, 2 * S, Some(1)));
    p.clips.push(clip(3, ClipKind::Audio, 0, 0, 2 * S, Some(1)));
    p.clips.push(clip(4, ClipKind::Audio, 0, 2 * S + S / 4, S, None));
    p.clips.push(clip(2, ClipKind::Video, 0, 2 * S, 2 * S, None));
    p.validate().unwrap();
    let (_, took) = roll_batch(&p, ClipId(1), Tick(S)).unwrap();
    assert_eq!(took, Tick(S / 4), "the partner ran over the next audio event");
}

/// t3430 (D6): the gaps between three selected events close from the first one's start; another track does not move;
/// one Undo restores them.
#[test]
fn t3430_gaps_of_a_selection_close() {
    let mut p = base();
    p.clips.push(clip(1, ClipKind::Video, 0, S, S, None));
    p.clips.push(clip(2, ClipKind::Video, 0, 3 * S, S, None));
    p.clips.push(clip(3, ClipKind::Video, 0, 6 * S, S, None));
    p.clips.push(clip(4, ClipKind::Video, 1, 9 * S, S, None));
    p.validate().unwrap();
    let mut m = TimelineModel::new(p);
    let before = m.document();
    m.apply_batch(close_gaps(m.project(), &[ClipId(1), ClipId(2), ClipId(3)])).unwrap();
    assert_eq!((start_of(&m, 1), start_of(&m, 2), start_of(&m, 3), start_of(&m, 4)), (S, 2 * S, 3 * S, 9 * S));
    m.undo().expect("undo");
    assert_eq!(m.document(), before);

    // a selected V/A pair whose gaps differ on its two rows (review R7): one offset, the smallest, so no member lands
    // over anything; the selected event after the partner closes up to the partner's NEW end
    let mut p = base();
    p.clips.push(clip(1, ClipKind::Video, 0, 0, S, None));
    p.clips.push(clip(2, ClipKind::Audio, 0, 0, 2 * S, None));
    p.clips.push(clip(3, ClipKind::Video, 0, 4 * S, S, Some(1)));
    p.clips.push(clip(4, ClipKind::Audio, 0, 4 * S, S, Some(1)));
    p.clips.push(clip(5, ClipKind::Audio, 0, 7 * S, S, None));
    p.validate().unwrap();
    let mut m = TimelineModel::new(p);
    m.apply_batch(close_gaps(m.project(), &[ClipId(3), ClipId(4), ClipId(5)])).unwrap();
    assert_eq!((start_of(&m, 3), start_of(&m, 4)), (2 * S, 2 * S), "the pair did not move by the smaller gap");
    assert_eq!(start_of(&m, 5), 3 * S, "the next event did not close up to the partner's new end");
}

/// t3432 (the morpher delta): a layer in `Marks` mode over two events after the point — with markers in scope the marker
/// moves and the layer keeps its two pieces; without markers the ripple is refused naming the layer and the marker.
#[test]
fn t3432_a_ripple_never_detaches_a_reference_mode_layer() {
    kt_plugins_builtin::install();
    let mut p = base();
    p.ensure_tracks(LaneKind::Morph, 1);
    p.clips.push(clip(1, ClipKind::Video, 0, 0, S, None));
    p.clips.push(clip(2, ClipKind::Video, 0, 3 * S, S, None));
    p.clips.push(clip(3, ClipKind::Video, 0, 4 * S, S, None));
    let mut range = Marker::named(Tick(3 * S), "chorus");
    range.duration = Tick(2 * S);
    p.markers.push(range);
    p.morphers.push(MorpherEvent {
        id: MorphId(4),
        lane: 0,
        start: Tick::ZERO,
        duration: Tick(S),
        targets: MorphTargets::Marks { names: vec!["chorus".into()] },
        patch: MorphPatch { video_fx: vec![FxInstance::plugin("blur").expect("blur is registered")], ..Default::default() },
        timed: true,
        strength: 1.0,
        fade_in: Tick::ZERO,
        fade_out: Tick::ZERO,
        enabled: true,
    });
    p.validate().unwrap();
    let mut m = TimelineModel::new(p);
    let without = RippleScope { tracks: RippleTracks::Affected(vec![(V, 0)]), refs: false };
    assert_eq!(
        ripple_plan(m.project(), Tick(2 * S), Tick(-S), &without, None, m.bands()),
        Err(RippleRefusal::LayerDetached { morpher: MorphId(4), reference: "chorus".into() })
    );
    // the events the layer patches (their chain grew by its effect): `effective_clips`, what plays
    let patched = |m: &TimelineModel| {
        let p = m.project();
        let mut ids: Vec<u64> = p
            .effective_clips()
            .iter()
            .filter(|e| p.clips.iter().find(|c| same_clip(c.id, e.id)).is_some_and(|c| e.fx.len() > c.fx.len()))
            .map(|e| slice_origin(e.id).unwrap_or(e.id).0)
            .collect();
        ids.sort();
        ids.dedup();
        ids
    };
    assert_eq!(patched(&m), vec![2, 3], "scene: the layer patches the two events under the marker");
    let with = RippleScope { tracks: RippleTracks::Affected(vec![(V, 0)]), refs: true };
    rippled(&mut m, vec![], 2 * S, -S, &with).expect("refused with markers in scope");
    assert_eq!(m.project().markers[0].t, Tick(2 * S), "the marker did not follow its events");
    assert_eq!(patched(&m), vec![2, 3], "the layer lost or gained pieces");
    // without markers, an event coming INTO the reference from after it is refused too (R9): the marker over 3-6 s holds
    // one event, a fifth at 8 s is rippled onto 5 s
    let layer = m.project().morphers[0].clone();
    let mut p = base();
    p.ensure_tracks(LaneKind::Morph, 1);
    p.clips.push(clip(1, ClipKind::Video, 0, 0, S, None));
    p.clips.push(clip(2, ClipKind::Video, 0, 3 * S, S, None));
    p.clips.push(clip(5, ClipKind::Video, 0, 8 * S, S, None));
    let mut range = Marker::named(Tick(3 * S), "chorus");
    range.duration = Tick(3 * S);
    p.markers.push(range);
    p.morphers.push(layer);
    p.validate().unwrap();
    let m = TimelineModel::new(p);
    assert!(
        matches!(ripple_plan(m.project(), Tick(7 * S), Tick(-3 * S), &without, None, m.bands()), Err(RippleRefusal::LayerDetached { .. })),
        "an event entering the reference was not refused"
    );
}

/// The crossfade between `a` and `b` (a quarter second into each).
fn crossfade(id: u64, a: u64, b: u64) -> TransitionEvent {
    TransitionEvent {
        id: TransitionId(id),
        a: Some(ClipId(a)),
        b: Some(ClipId(b)),
        in_offset: Tick(S / 4),
        out_offset: Tick(S / 4),
        kind: TransitionKind::Crossfade,
        audio: Default::default(),
        auto: vec![],
        invert: false,
    }
}

/// The app's rippled delete of `ids`: the removals, the handles back, the ripple.
fn delete_rippled(m: &mut TimelineModel, ids: &[u64]) -> Result<(), RippleRefusal> {
    let del: Vec<Command> = ids.iter().map(|id| Command::RemoveClip { id: ClipId(*id) }).collect();
    let after = m.preview(&del).unwrap();
    let mut delete = del;
    delete.extend(ops::restore_handles(m.project(), &after));
    let ids: Vec<ClipId> = ids.iter().map(|i| ClipId(*i)).collect();
    let plan = rippled_delete(m, delete, &ids, &all(false), None)?;
    m.apply_batch(plan.cmds).expect("the rippled delete is legal");
    Ok(())
}

/// t3419b (review R1): the deleted event's RIGHT neighbour takes its handle back and follows — the left event of a
/// crossfaded pair, and the middle of three crossfaded events.
#[test]
fn t3419b_a_right_neighbour_with_its_handle_back_follows() {
    // the left of a pair: the right one comes to the freed start with its handle
    let mut p = base();
    p.clips.push(clip(1, ClipKind::Video, 0, 0, 2 * S, None));
    p.clips.push(clip(2, ClipKind::Video, 0, 2 * S, 2 * S, None));
    p.transitions.push(crossfade(1, 1, 2));
    p.validate().unwrap();
    let mut m = TimelineModel::new(p);
    delete_rippled(&mut m, &[1]).expect("the left of a crossfaded pair cannot be deleted with ripple");
    let two = m.project().clips.iter().find(|c| c.id == ClipId(2)).unwrap().clone();
    assert_eq!(two.start.0, 0, "the right neighbour did not come to the freed start");
    assert_eq!(two.duration.0, 2 * S + S / 4, "the right neighbour has no handle back");
    // the middle of three: the third starts at the first's restored end
    let mut p = base();
    p.clips.push(clip(1, ClipKind::Video, 0, 0, 2 * S, None));
    p.clips.push(clip(2, ClipKind::Video, 0, 2 * S, 2 * S, None));
    p.clips.push(clip(3, ClipKind::Video, 0, 4 * S, 2 * S, None));
    p.transitions.push(crossfade(1, 1, 2));
    p.transitions.push(crossfade(2, 2, 3));
    p.validate().unwrap();
    let mut m = TimelineModel::new(p);
    delete_rippled(&mut m, &[2]).expect("the middle of three crossfaded events cannot be deleted with ripple");
    let one = m.project().clips.iter().find(|c| c.id == ClipId(1)).unwrap().clone();
    let three = m.project().clips.iter().find(|c| c.id == ClipId(3)).unwrap().clone();
    assert_eq!(three.start, one.start + one.duration, "the third does not start at the first's restored end");
    assert_eq!(three.duration.0, 2 * S + S / 4, "the third has no handle back");
}

/// t3416b (review R2): a partner on a track the ripple does not move, landing over an event standing there, refuses the
/// ripple naming both.
#[test]
fn t3416b_a_partner_out_of_scope_does_not_land_over_a_neighbour() {
    let mut p = base();
    p.clips.push(clip(1, ClipKind::Video, 0, 4 * S, S, Some(1)));
    p.clips.push(clip(2, ClipKind::Audio, 0, 4 * S, S, Some(1)));
    p.clips.push(clip(3, ClipKind::Audio, 0, 2 * S, S, None));
    p.validate().unwrap();
    let m = TimelineModel::new(p);
    let video = RippleScope { tracks: RippleTracks::Affected(vec![(V, 0)]), refs: false };
    assert_eq!(
        ripple_plan(m.project(), Tick(3 * S), Tick(-2 * S), &video, None, m.bands()),
        Err(RippleRefusal::PartnerCollision { clip: ClipId(2), with: ClipId(3) })
    );
    // a shorter ripple leaves the partner clear of it
    assert!(ripple_plan(m.project(), Tick(3 * S), Tick(-S), &video, None, m.bands()).is_ok());
}

/// A camera event on camera track 0 over `[start, start + dur)`.
fn p_cam(start: Tick, dur: Tick) -> CameraEvent {
    CameraEvent {
        ease: true,
        id: CameraId(2),
        lane: 0,
        start,
        duration: dur,
        name: String::new(),
        cam: CameraParams::default(),
        keyframes: vec![],
        auto: vec![],
    }
}

/// t3418b (review R3): what lies inside the time a ripple to the left removes — a camera event, a marker, an area —
/// refuses it naming the obstacle; one spanning the whole removed time shrinks.
#[test]
fn t3418b_what_lies_in_the_removed_time_refuses_the_ripple() {
    let mut p = base();
    p.ensure_tracks(LaneKind::Camera, 1);
    p.clips.push(clip(1, ClipKind::Video, 0, 4 * S, S, None));
    p.validate().unwrap();
    let scene = p.clone();
    let plan = |p: &Project| ripple_plan(p, Tick(4 * S), Tick(-2 * S), &all(true), None, &[]);
    let mut cam = CameraEvent {
        ease: true,
        id: CameraId(1),
        lane: 0,
        start: Tick(3 * S),
        duration: Tick(S / 2),
        name: String::new(),
        cam: CameraParams::default(),
        keyframes: vec![],
        auto: vec![],
    };
    p.cameras.push(cam.clone());
    assert_eq!(plan(&p), Err(RippleRefusal::BlockInSpan { kind: LaneKind::Camera, start: Tick(3 * S) }));
    // spanning the whole removed time: it shrinks by it
    let mut p = scene.clone();
    cam.start = Tick(S);
    cam.duration = Tick(4 * S);
    p.cameras.push(cam);
    let ok = plan(&p).expect("a camera event over the whole removed time refused the ripple");
    assert!(ok.cmds.iter().any(|c| matches!(c, Command::SetCamera(n) if n.duration == Tick(2 * S))), "it did not shrink");
    // one covering it from the left and ending AT the point (trimmed to the deleted event's end) shrinks to the tail's
    // landing (N1); one that is exactly the removed time refuses
    let mut p = scene.clone();
    let mut c = p_cam(Tick(S), Tick(3 * S));
    p.cameras.push(c.clone());
    let ok = plan(&p).expect("a camera event ending at the point refused the ripple");
    assert!(ok.cmds.iter().any(|x| matches!(x, Command::SetCamera(n) if n.start == Tick(S) && n.duration == Tick(S))), "it did not shrink to [1 s, 2 s)");
    let mut p = scene.clone();
    c.start = Tick(2 * S);
    c.duration = Tick(2 * S);
    p.cameras.push(c);
    assert_eq!(plan(&p), Err(RippleRefusal::BlockInSpan { kind: LaneKind::Camera, start: Tick(2 * S) }));
    let mut p = scene.clone();
    p.markers.push(Marker::at(Tick(3 * S)));
    assert_eq!(plan(&p), Err(RippleRefusal::MarkerInSpan { at: Tick(3 * S) }));
    // a point marker where the tail lands stays
    let mut p = scene.clone();
    p.markers.push(Marker::at(Tick(2 * S)));
    assert!(plan(&p).is_ok(), "a marker where the tail lands refused the ripple");
    let mut p = scene.clone();
    p.areas.push(MarkedArea {
    role: None, name: "intro".into(), start: Tick(3 * S), duration: Tick(2 * S), lanes: vec![], color: None });
    assert_eq!(plan(&p), Err(RippleRefusal::AreaInSpan { name: "intro".into() }));
}

