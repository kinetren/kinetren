//! t5110–t5110c: the multicam composition's MODEL half (multicam-convenience,
//! task 1.1): the reserved `ANGLE`/`SOUND` handles, the angle travelling as a
//! composition parameter (copy, split, paste, save), the resolution in the
//! single output point, the validation, the publication refusals.
//!
//! The owner's answers that stand (A18): a composition of angles — not the
//! morpher's UI, not takes on events; one sound through every cut with the
//! per-instance option; no override = angle 0 and the composition's first sound.

use kt_model::*;
use kt_time::Tick;

const FPS: u32 = 30;
const FRAME: i64 = 90_000 / FPS as i64;
const LEN: Tick = Tick(FRAME * 20);

const SEQ: MediaId = MediaId(100);
const CAM0: ClipId = ClipId(1);
const CAM1: ClipId = ClipId(2);
const CAM0_S: ClipId = ClipId(3);
const CAM1_S: ClipId = ClipId(4);
const REC: ClipId = ClipId(5);
const INST: ClipId = ClipId(10);
const INST_S: ClipId = ClipId(11);

fn settings() -> ProjectSettings {
    ProjectSettings {
        fps: FPS,
        width: 64,
        height: 36,
        sample_rate: 48000,
        pitch_engine: Default::default(),
        default_shape: Default::default(),
        conform: Default::default(),
        settings_explicit: false,
    }
}

fn clip(id: u64, media: u64, kind: ClipKind, lane: u32) -> ClipEvent {
    ClipEvent {
        holds: Vec::new(),
        id: ClipId(id),
        link_group: None,
        kind,
        lane,
        start: Tick::ZERO,
        duration: LEN,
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
    }
}

/// Two cameras and a recorder folded into a multicam composition: angle 0 =
/// "Cam A" (video track 0 + audio track 0), angle 1 = "Cam B" (video track 1 +
/// audio track 1); the recorder is the third audio track, named by no angle.
/// One linked pair of instances over the union (D1 step 4): the picture piece
/// carries ANGLE 1, the sound piece carries SOUND follow-1.
fn scene() -> Project {
    let mut p = Project::new(settings());
    p.media.push(MediaRef::new(MediaId(1), "synth:1"));
    p.media.push(MediaRef::new(MediaId(2), "synth:2"));
    p.media.push(MediaRef::new(MediaId(3), "synth:3"));
    let mut s = Sequence::new(SEQ, "Multicam");
    s.clips.push(clip(CAM0.0, 1, ClipKind::Video, 0));
    s.clips.push(clip(CAM1.0, 2, ClipKind::Video, 1));
    s.clips.push(clip(CAM0_S.0, 1, ClipKind::Audio, 0));
    s.clips.push(clip(CAM1_S.0, 2, ClipKind::Audio, 1));
    s.clips.push(clip(REC.0, 3, ClipKind::Audio, 2));
    s.ensure_tracks(LaneKind::Video, 2);
    s.ensure_tracks(LaneKind::Audio, 3);
    p.sequences.push(s);
    p.assign_track_ids();
    let s = p.sequence_mut(SEQ).unwrap();
    let vid0 = s.track_at(LaneKind::Video, 0).unwrap().id;
    let vid1 = s.track_at(LaneKind::Video, 1).unwrap().id;
    let aud0 = s.track_at(LaneKind::Audio, 0).unwrap().id;
    let aud1 = s.track_at(LaneKind::Audio, 1).unwrap().id;
    s.multicam = Some(Multicam {
        angles: vec![
            Angle { video: vid0, audio: Some(aud0), name: "Cam A".into() },
            Angle { video: vid1, audio: Some(aud1), name: "Cam B".into() },
        ],
    });

    let mut inst = clip(INST.0, SEQ.0, ClipKind::Video, 0);
    inst.link_group = Some(GroupId(1));
    inst.overrides = vec![Override::value(PUB_ANGLE, picture_value(1))];
    p.clips.push(inst);
    let mut inst_s = clip(INST_S.0, SEQ.0, ClipKind::Audio, 0);
    inst_s.link_group = Some(GroupId(1));
    inst_s.overrides = vec![Override::value(PUB_SOUND, sound_value(SoundSel::Follow(1)))];
    p.clips.push(inst_s);
    p
}

fn video_of(p: &Project, overrides: &[Override]) -> Vec<ClipId> {
    p.resolve_reel(Some(SEQ), overrides)
        .clips
        .iter()
        .filter(|c| c.kind == ClipKind::Video)
        .map(|c| c.id)
        .collect()
}

fn audio_of(p: &Project, overrides: &[Override]) -> Vec<ClipId> {
    p.resolve_reel(Some(SEQ), overrides)
        .clips
        .iter()
        .filter(|c| c.kind == ClipKind::Audio)
        .map(|c| c.id)
        .collect()
}

/// t5110 — the angle travels as a composition parameter: the piece shows its
/// angle and only its angle, the sound follows its own handle, a split keeps
/// the choice on both halves, a paste into another project keeps it, a save
/// round-trips it, and the model door the instance form reads answers it.
#[test]
fn t5110_an_angle_travels_as_a_composition_parameter() {
    let p = scene();
    let inst = p.clips.iter().find(|c| c.id == INST).unwrap().clone();
    let inst_s = p.clips.iter().find(|c| c.id == INST_S).unwrap().clone();

    // The picture piece (ANGLE 1): Cam B's video only — Cam A's video and the
    // transitions among what is dropped are gone (D2).
    assert_eq!(video_of(&p, &inst.overrides), vec![CAM1], "the piece shows angle 1 only");
    // The sound leg of the SAME resolve runs on the composition's default
    // (this piece carries no SOUND handle): the composition's first sound is
    // the RECORDER — an audio track named by no angle (D1 step 4, D2).
    assert_eq!(
        audio_of(&p, &inst.overrides),
        vec![REC],
        "no SOUND override: the composition's first sound, the recorder (D2)"
    );
    // The sound piece (SOUND follow-1): Cam B's audio — the recorder and
    // Cam A's audio are dropped (D2).
    assert_eq!(audio_of(&p, &inst_s.overrides), vec![CAM1_S], "follow-1 keeps Cam B's audio");

    // No override at all = angle 0 and the composition's first sound — the
    // recorder (an audio track named by no angle, D2).
    assert_eq!(video_of(&p, &[]), vec![CAM0], "no override: angle 0");
    assert_eq!(audio_of(&p, &[]), vec![REC], "no override: the composition's first sound");

    // The model door the instance form reads: the effective value of the
    // reserved handle at the piece.
    assert_eq!(p.instance_value(&inst, PUB_ANGLE), Some(picture_value(1)));
    assert_eq!(p.instance_value(&inst_s, PUB_SOUND), Some(sound_value(SoundSel::Follow(1))));

    // A hidden angle is edited: the piece keeps its angle and its resolution —
    // the edit of what it does not show changes nothing about what it shows.
    let mut m = TimelineModel::new(scene());
    m.set_editing(Some(SEQ));
    m.apply(Command::SetOpacity { id: CAM0, opacity: 0.5 }).expect("edit the hidden angle");
    m.set_editing(None); // back out: the pieces live at the root again
    let p2 = m.project();
    let inst2 = p2.clips.iter().find(|c| c.id == INST).unwrap().clone();
    assert_eq!(inst2.overrides, inst.overrides, "the hidden edit touches no override of the piece");
    assert_eq!(video_of(&p2, &inst2.overrides), vec![CAM1], "the piece still shows angle 1");

    // A SPLIT keeps the choice on both halves (a piece can be trimmed or
    // deleted alone, D3).
    let mut m = TimelineModel::new(scene());
    m.apply(Command::Split {
        id: INST,
        at: Tick(LEN.0 / 2),
        new_id: ClipId(12),
        new_group: Some(GroupId(2)),
    })
    .expect("split the picture piece");
    let p3 = m.project();
    let right = p3.clips.iter().find(|c| c.id == ClipId(12)).unwrap();
    assert_eq!(right.overrides, inst.overrides, "the right half carries the angle");
    assert_eq!(video_of(&p3, &right.overrides), vec![CAM1], "the right half shows angle 1");

    // A PASTE into another project that has the composition keeps the choice.
    let block = kt_model::ops::copy_clips(&p, &[INST]);
    let mut other = scene();
    other.clips.retain(|c| c.id != INST && c.id != INST_S);
    let (mut n_clip, mut n_group, mut n_tr, mut n_morph, mut n_cam) = (50u64, 9u64, 5u64, 5u64, 5u64);
    let next = kt_model::ops::PasteIds {
        clip: &mut n_clip,
        group: &mut n_group,
        transition: &mut n_tr,
        morph: &mut n_morph,
        camera: &mut n_cam,
    };
    let (cmds, _, _) =
        kt_model::ops::paste_block(&block, Tick::ZERO, next, &kt_model::ops::PasteNames::default());
    let mut m = TimelineModel::new(other);
    m.apply_batch(cmds).expect("paste the piece");
    let p4 = m.project();
    let pasted = p4.clips.iter().find(|c| c.id == ClipId(50)).expect("the pasted piece");
    assert_eq!(pasted.overrides, inst.overrides, "the paste carries the angle");
    assert_eq!(video_of(&p4, &pasted.overrides), vec![CAM1], "the pasted piece shows angle 1");

    // A SAVE round-trips the composition, the reserved handles and the values.
    let text = kt_model::project_file::to_text(&p, None);
    let read = kt_model::project_file::from_text(&text).expect("the file reads");
    let rp = read.project;
    let mc = rp.sequence(SEQ).unwrap().multicam.as_ref().expect("the composition survives");
    assert_eq!(mc.angles.len(), 2);
    assert_eq!(mc.angles[1].name, "Cam B");
    let rinst = rp.clips.iter().find(|c| c.id == INST).unwrap();
    assert_eq!(rinst.overrides, inst.overrides, "the angle override survives the file");
    assert_eq!(video_of(&rp, &rinst.overrides), vec![CAM1], "and it still resolves to angle 1");
}

/// t5110b — the validation of a multicam composition: distinct existing tracks,
/// at least one angle, at most one multicam level in a chain of nests, the
/// reserved ids refused in the author's list, and a reserved override whose
/// value does not name a real angle/track is refused (not silently angle 0).
#[test]
fn t5110b_validation_refuses_a_broken_multicam() {
    // empty angles
    let mut p = scene();
    p.sequence_mut(SEQ).unwrap().multicam = Some(Multicam { angles: Vec::new() });
    assert!(
        matches!(p.validate(), Err(ProjectError::MulticamNoAngles(_))),
        "at least one angle (D1)"
    );

    // a track that is not of the reel
    let mut p = scene();
    let s = p.sequence_mut(SEQ).unwrap();
    let mc = s.multicam.as_mut().unwrap();
    mc.angles[0].video = TrackId(999);
    assert!(
        matches!(p.validate(), Err(ProjectError::MulticamTrackUnknown(..))),
        "an angle's track is of this reel (D1)"
    );

    // two angles on one track
    let mut p = scene();
    let s = p.sequence_mut(SEQ).unwrap();
    let dup = s.multicam.as_ref().unwrap().angles[0].video;
    let mc = s.multicam.as_mut().unwrap();
    mc.angles[1].video = dup;
    assert!(
        matches!(p.validate(), Err(ProjectError::MulticamTrackDuplicate(..))),
        "distinct tracks of the reel (D1)"
    );

    // a multicam inside a multicam's chain: an angle may hold a composition,
    // not another multicam (D1)
    let mut p = scene();
    let mut inner = Sequence::new(MediaId(101), "Inner");
    inner.clips.push(clip(CAM0.0, 1, ClipKind::Video, 0));
    inner.ensure_tracks(LaneKind::Video, 1);
    p.sequences.push(inner);
    p.assign_track_ids();
    let inner_id = p
        .sequence(MediaId(101))
        .unwrap()
        .track_at(LaneKind::Video, 0)
        .unwrap()
        .id;
    p.sequence_mut(MediaId(101)).unwrap().multicam = Some(Multicam {
        angles: vec![Angle { video: inner_id, audio: None, name: "Deep".into() }],
    });
    // the inner composition sits on Cam A's video track of the outer one
    let mut s = p.sequence_mut(SEQ).unwrap();
    let vid0 = s.track_at(LaneKind::Video, 0).unwrap().id;
    let aud0 = s.track_at(LaneKind::Audio, 0).unwrap().id;
    s.multicam = Some(Multicam {
        angles: vec![
            Angle { video: vid0, audio: Some(aud0), name: "Cam A".into() },
            Angle { video: s.track_at(LaneKind::Video, 1).unwrap().id, audio: None, name: "Cam B".into() },
        ],
    });
    let mut nested = clip(20, 101, ClipKind::Video, 0);
    nested.start = Tick::ZERO;
    nested.duration = LEN;
    s.clips.push(nested);
    assert!(
        matches!(p.validate(), Err(ProjectError::MulticamNested(..))),
        "at most one multicam level in a chain of nests (D1)"
    );

    // a reserved id in the AUTHOR's list — refused by construction (D1)
    let mut p = scene();
    p.sequence_mut(SEQ).unwrap().published.push(PublishedParam {
        id: PUB_ANGLE,
        name: "Angle".into(),
        target: ParamAddr::new(CAM0, ParamOwner::ClipAttr, "opacity"),
        ty: ParamType::Num,
        range: PubRange::default(),
    });
    assert!(
        matches!(p.validate(), Err(ProjectError::ReservedPubId(..))),
        "the reserved handles are never written in published (D1)"
    );

    // a reserved override whose value names no real angle
    let mut p = scene();
    p.clips
        .edit_where(|c| c.id == INST)
        .unwrap()
        .overrides = vec![Override::value(PUB_ANGLE, picture_value(9))];
    assert!(
        matches!(p.validate(), Err(ProjectError::OverrideBadValue(..))),
        "angle 9 of a two-angle composition is refused, not silently angle 0"
    );

    // a SOUND override naming a track the reel does not have
    let mut p = scene();
    p.clips
        .edit_where(|c| c.id == INST_S)
        .unwrap()
        .overrides = vec![Override::value(PUB_SOUND, sound_value(SoundSel::Track(TrackId(777))))];
    assert!(
        matches!(p.validate(), Err(ProjectError::OverrideBadValue(..))),
        "a sound track that is not of the reel is refused"
    );

    // the valid scene of the file above: the whole set validates
    assert!(scene().validate().is_ok(), "the valid multicam scene validates");
}

/// t5110c — the reserved handles are refused everywhere a person could publish
/// them: PublishParam, SetPublished (a rename/narrowing of the reserved
/// declaration) and UnpublishParam all refuse by the ID (D1).
#[test]
fn t5110c_the_reserved_handles_refuse_the_publication_doors() {
    let mut p = scene();
    // the refusal must name the ID, not trip over the pieces' overrides
    p.clips.edit_if(|c| c.id == INST || c.id == INST_S, |c| c.overrides.clear());
    let mut m = TimelineModel::new(p);

    let param = PublishedParam {
        id: PUB_ANGLE,
        name: "Angle".into(),
        target: ParamAddr::new(CAM0, ParamOwner::ClipAttr, "opacity"),
        ty: ParamType::Num,
        range: PubRange::default(),
    };
    assert!(
        m.apply(Command::PublishParam { seq: SEQ, param: Box::new(param.clone()) }).is_err(),
        "publishing over a reserved id is refused"
    );
    assert!(
        m.apply(Command::SetPublished { seq: SEQ, param: Box::new(param) }).is_err(),
        "redeclaring a reserved id is refused"
    );
    assert!(
        m.apply(Command::UnpublishParam { seq: SEQ, id: PUB_ANGLE }).is_err(),
        "unpublishing a reserved id is refused"
    );
    assert!(
        m.apply(Command::UnpublishParam { seq: SEQ, id: PUB_SOUND }).is_err(),
        "the SOUND handle is refused the same way"
    );
    // the composition's own list stays empty through all of it
    assert!(m.project().sequence(SEQ).unwrap().published.is_empty());
}
