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
        settings_explicit: false, precision: Default::default(),
    }
}

fn clip(id: u64, media: u64, kind: ClipKind, lane: u32) -> ClipEvent {
    ClipEvent {
        role: None,
        holds: Vec::new(),
        trackers: Vec::new(),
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

fn video_of_seq(p: &Project, seq: MediaId, overrides: &[Override]) -> Vec<ClipId> {
    p.resolve_reel(Some(seq), overrides)
        .clips
        .iter()
        .filter(|c| c.kind == ClipKind::Video)
        .map(|c| c.id)
        .collect()
}

fn audio_of_seq(p: &Project, seq: MediaId, overrides: &[Override]) -> Vec<ClipId> {
    p.resolve_reel(Some(seq), overrides)
        .clips
        .iter()
        .filter(|c| c.kind == ClipKind::Audio)
        .map(|c| c.id)
        .collect()
}

fn video_of(p: &Project, overrides: &[Override]) -> Vec<ClipId> {
    video_of_seq(p, SEQ, overrides)
}

fn audio_of(p: &Project, overrides: &[Override]) -> Vec<ClipId> {
    audio_of_seq(p, SEQ, overrides)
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
    assert_eq!(video_of(p2, &inst2.overrides), vec![CAM1], "the piece still shows angle 1");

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
    assert_eq!(video_of(p3, &right.overrides), vec![CAM1], "the right half shows angle 1");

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
    assert_eq!(video_of(p4, &pasted.overrides), vec![CAM1], "the pasted piece shows angle 1");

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
    let s = p.sequence_mut(SEQ).unwrap();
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

// ---- section 1.2/1.3: cameras on the root, the cut-and-switch ----------------

const V0: ClipId = ClipId(1);
const A0: ClipId = ClipId(2);
const V1: ClipId = ClipId(3);
const A1: ClipId = ClipId(4);
const V2: ClipId = ClipId(5);
const A2: ClipId = ClipId(6);
const REC_C: ClipId = ClipId(7);

const FRAME_I: i64 = 90_000 / FPS as i64;

fn clip_at(id: u64, media: u64, kind: ClipKind, lane: u32, start: Tick) -> ClipEvent {
    let mut c = clip(id, media, kind, lane);
    c.start = start;
    c
}

/// Three camera files (media 1..3, each video+audio) and a recorder file
/// (media 4, audio only) laid on the ROOT at their own starts.
fn cameras_scene() -> Project {
    let mut p = Project::new(settings());
    for m in 1..=4 {
        p.media.push(MediaRef::new(MediaId(m), format!("synth:{m}")));
    }
    p.clips.push(clip_at(V0.0, 1, ClipKind::Video, 0, Tick::ZERO));
    p.clips.push(clip_at(A0.0, 1, ClipKind::Audio, 0, Tick::ZERO));
    p.clips.push(clip_at(V1.0, 2, ClipKind::Video, 0, Tick(FRAME_I * 10)));
    p.clips.push(clip_at(A1.0, 2, ClipKind::Audio, 1, Tick(FRAME_I * 10)));
    p.clips.push(clip_at(V2.0, 3, ClipKind::Video, 1, Tick::ZERO));
    p.clips.push(clip_at(A2.0, 3, ClipKind::Audio, 2, Tick::ZERO));
    p.clips.push(clip_at(REC_C.0, 4, ClipKind::Audio, 3, Tick::ZERO));
    p
}

struct NestCounters(u64, u64, u64, u64, u64, u64);

fn nest_of(c: &mut NestCounters) -> ops::NestIds<'_> {
    ops::NestIds {
        media: &mut c.0,
        clip: &mut c.1,
        group: &mut c.2,
        transition: &mut c.3,
        morph: &mut c.4,
        camera: &mut c.5,
    }
}

/// The angle order of a creation: the cameras' own order by their earliest
/// clip (ties by media id) — media 1 (at 0), media 3 (at 0), media 2 (later).
fn by_sound() -> ops::McSync {
    // cam 1 sits 1.2 s + half a granule later, cam 2 (media 3) 0.4 s + half a
    // granule earlier; the audio granule is 480 ticks, the frame at 30 fps is
    // 3000 — so the picture lands frame-rounded and the sound keeps the rest
    ops::McSync::Sound(vec![
        (MediaId(1), Tick::ZERO),
        (MediaId(2), Tick(1200 * 90 + 240)),
        (MediaId(3), Tick(-400 * 90 - 240)),
    ])
}

/// t5111 — "Create multicam..." folds the cameras into ONE composition in one
/// undo step: per camera a video track and an audio track, the recorder as a
/// plain audio track and the instance's default sound; the picture shift
/// frame-rounded, the sound shift kept (the granule); one linked pair of
/// instances replaces the selection.
#[test]
fn t5111_create_multicam_folds_the_cameras_into_one_composition() {
    let p = cameras_scene();
    let ids = [V0, A0, V1, A1, V2, A2, REC_C];
    let mut counters = NestCounters(900, 950, 60, 5, 5, 5);
    let (cmds, made) =
        ops::create_multicam(&p, &ids, "Shot", &by_sound(), nest_of(&mut counters))
            .expect("the creation plans");

    let mut m = TimelineModel::new(p);
    let rev0 = m.revision();
    m.apply_batch(cmds).expect("the creation applies");
    assert_eq!(m.revision(), rev0 + 1, "ONE undo step for the whole fold");
    let q = m.project();

    // the composition: three angles in the cameras' own order, the recorder's
    // audio track beside them
    let mc = q.sequence(made.seq).unwrap().multicam.as_ref().unwrap();
    assert_eq!(mc.angles.len(), 3, "three cameras, three angles");
    assert_eq!(mc.angles[0].name, "synth:1", "the angle's name is the camera file's");
    assert_eq!(q.sequence(made.seq).unwrap().lanes(LaneKind::Audio), 4, "3 angle audios + the recorder");

    // the shifts: media 1 at 0, media 3 at −(0.4 s + 240) = −36240, media 2 at
    // 10 f + (1.2 s + 240); normalized so the earliest content stands at zero
    // (everyone moves by +36240). The PICTURE lands frame-rounded, the SOUND
    // keeps the granule rest.
    let in_reel = |id: ClipId| q.sequence(made.seq).unwrap().clips.iter().find(|c| c.id == id).unwrap().clone();
    // the content's clip ids are the originals' (the fold keeps them, as collapse does)
    assert_eq!(in_reel(V0).start.0, 36240, "media 1 keeps its place against the normalized axis");
    assert_eq!(in_reel(A0).start.0, 36240);
    assert_eq!(in_reel(V2).start.0, 240, "media 3's picture: frame-rounded (−36000)");
    assert_eq!(in_reel(A2).start.0, 0, "media 3's sound: the granule kept (−36240)");
    assert_eq!(in_reel(V1).start.0, FRAME_I * 10 + 108000 + 36240, "media 2's picture");
    assert_eq!(in_reel(A1).start.0, FRAME_I * 10 + 108240 + 36240, "media 2's sound");
    assert_eq!(in_reel(REC_C).start.0, 36240, "the recorder is not a camera: no shift");

    // the instance pair: linked, over the union, angle 0, the recorder's sound
    let pic = q.clips.iter().find(|c| c.id == made.picture).unwrap();
    let snd = q.clips.iter().find(|c| c.id == made.sound).unwrap();
    assert_eq!(pic.link_group, snd.link_group, "the pair is linked");
    assert_eq!(pic.overrides, vec![Override::value(PUB_ANGLE, picture_value(0))]);
    let rec_track = made.recorder.expect("the recorder's track");
    assert_eq!(snd.overrides, vec![Override::value(PUB_SOUND, sound_value(SoundSel::Track(rec_track)))]);
    assert_eq!(q.clips.len(), 2, "only the pair remains at the root");

    // what plays with no override of its own: angle 0 and the recorder — the
    // defaults agree with the creation's values
    let vid = video_of_seq(q, made.seq, &[]);
    assert!(matches!(vid.as_slice(), [_]), "angle 0's video only");
    assert_eq!(audio_of_seq(q, made.seq, &[]).len(), 1, "the recorder's audio only");

    // ONE undo brings the four files back whole
    m.undo().expect("undo");
    let q2 = m.project();
    assert_eq!(q2.clips.len(), 7, "the originals are back");
    assert!(q2.sequence(made.seq).is_none(), "the fold is gone");
}

/// t5111's other answers: by timecode (the files stand by their own
/// timecodes), by start, and the refusals naming the file that carries no
/// data — never a silent zero.
#[test]
fn t5111b_timecode_start_and_the_honest_refusals() {
    let p = cameras_scene();
    let ids = [V0, A0, V1, A1, V2, A2, REC_C];

    // by timecode: media 1 at 01:00:00 (the reference), media 2 ten seconds
    // later, media 3 five seconds earlier — frame-exact, picture == sound
    let tc = ops::McSync::Timecode(vec![
        (MediaId(1), Tick(3600 * 90_000)),
        (MediaId(2), Tick(3610 * 90_000)),
        (MediaId(3), Tick(3595 * 90_000)),
    ]);
    let mut counters = NestCounters(900, 950, 60, 5, 5, 5);
    let (cmds, made) =
        ops::create_multicam(&p, &ids, "Shot", &tc, nest_of(&mut counters)).expect("plans");
    let mut m = TimelineModel::new(p);
    m.apply_batch(cmds).expect("applies");
    let q = m.project();
    let in_reel = |id: ClipId| q.sequence(made.seq).unwrap().clips.iter().find(|c| c.id == id).unwrap().clone();
    // the axis: media 1 at 0, media 3 at −5 s, media 2 at +10 s; normalized by
    // the earliest (media 3): +5 s on everyone. The timecode shift is
    // frame-exact: the picture and the sound stand together.
    assert_eq!(in_reel(V0).start.0, 5 * 90_000);
    assert_eq!(in_reel(V2).start.0, 0);
    assert_eq!(in_reel(V2).start.0, in_reel(A2).start.0, "by timecode: picture == sound");
    // the shift adds to the camera's OWN start: +10 s of timecode on top of
    // its 10-frame start, then the +5 s normalization
    assert_eq!(in_reel(V1).start.0, FRAME_I * 10 + 10 * 90_000 + 5 * 90_000);
    m.undo().expect("undo");

    // by start: nobody moves, nothing normalizes
    let p = cameras_scene();
    let (cmds, made) = ops::create_multicam(
        &p,
        &ids,
        "Shot",
        &ops::McSync::Start,
        nest_of(&mut NestCounters(900, 950, 60, 5, 5, 5)),
    )
    .expect("plans");
    let mut m = TimelineModel::new(p);
    m.apply_batch(cmds).expect("applies");
    let q = m.project();
    let in_reel = |id: ClipId| q.sequence(made.seq).unwrap().clips.iter().find(|c| c.id == id).unwrap().clone();
    assert_eq!(in_reel(V0).start.0, 0);
    assert_eq!(in_reel(V1).start.0, FRAME_I * 10, "by start: the camera keeps its own start");

    // the refusals name the file: a camera with no sound match, a file with no
    // timecode, and too few cameras
    let p = cameras_scene();
    let half = ops::McSync::Sound(vec![(MediaId(1), Tick::ZERO), (MediaId(3), Tick(90))]);
    assert_eq!(
        ops::create_multicam(&p, &ids, "Shot", &half, nest_of(&mut NestCounters(900, 950, 60, 5, 5, 5))),
        Err(ops::CreateMulticamError::OffsetMissing(MediaId(2))),
        "below the confidence is a row that asks the person, never a silent zero"
    );
    let p = cameras_scene();
    let part = ops::McSync::Timecode(vec![(MediaId(1), Tick::ZERO), (MediaId(2), Tick(90))]);
    assert_eq!(
        ops::create_multicam(&p, &ids, "Shot", &part, nest_of(&mut NestCounters(900, 950, 60, 5, 5, 5))),
        Err(ops::CreateMulticamError::TimecodeMissing(MediaId(3))),
        "the file without a timecode refuses the choice naming it"
    );
    let p = cameras_scene();
    let one_cam = [V0, A0, REC_C];
    assert_eq!(
        ops::create_multicam(&p, &one_cam, "Shot", &ops::McSync::Start, nest_of(&mut NestCounters(900, 950, 60, 5, 5, 5))),
        Err(ops::CreateMulticamError::TooFewCameras),
        "one camera and a recorder are not a multicam yet"
    );
}

/// t5112 — the cut-and-switch: the pair splits at the frame-aligned moment
/// into ONE new link group, the right picture piece takes the new angle, the
/// right sound piece follows its mode; on a boundary only the override; on the
/// angle already shown — nothing; inside a transition's window the refusal
/// names the nearest legal frames.
#[test]
fn t5112_cut_switch_splits_the_pair_and_switches_the_right_piece() {
    let mut m = TimelineModel::new(scene());
    let mut counters = NestCounters(900, 300, 70, 5, 5, 5);
    let mid = Tick(LEN.0 / 2 / FRAME_I * FRAME_I); // frame-aligned middle
    let cmds = ops::cut_switch(m.project(), INST, mid, 0, nest_of(&mut counters))
        .expect("the cut plans");
    assert_eq!(cmds.len(), 4, "two splits + the picture angle + the follow copy");
    m.apply_batch(cmds).expect("applies");
    let q = m.project();

    // the right halves are linked in ONE new group; the lefts keep the old one
    let left = q.clips.iter().find(|c| c.id == INST).unwrap().clone();
    let right = q.clips.iter().find(|c| c.id == ClipId(300)).unwrap().clone();
    let left_s = q.clips.iter().find(|c| c.id == INST_S).unwrap().clone();
    let right_s = q.clips.iter().find(|c| c.id == ClipId(301)).unwrap().clone();
    assert_eq!(left.link_group, left_s.link_group, "the left pair stays linked");
    assert_eq!(right.link_group, right_s.link_group, "the right pair is linked");
    assert_ne!(left.link_group, right.link_group, "a piece can be trimmed or deleted alone");
    assert_eq!(right.overrides, vec![Override::value(PUB_ANGLE, picture_value(0))], "the right piece switched");
    assert_eq!(
        right_s.overrides,
        vec![Override::value(PUB_SOUND, sound_value(SoundSel::Follow(0)))],
        "the right sound piece's follow copy kept equal"
    );
    assert_eq!(left.overrides, vec![Override::value(PUB_ANGLE, picture_value(1))], "the left keeps its angle");
    assert_eq!(video_of(q, &right.overrides), vec![CAM0], "the right piece resolves angle 0");

    // on a boundary: only the override, no splits (the scene has two angles:
    // the right piece goes back to angle 1)
    let start_of_right = right.start;
    let cmds = ops::cut_switch(m.project(), INST, start_of_right, 1, nest_of(&mut counters))
        .expect("the boundary cut plans");
    assert_eq!(cmds.len(), 2, "the picture and the follow copy, no splits");
    m.apply_batch(cmds).expect("applies");

    // on the angle the piece already shows: nothing at all
    let rev = m.revision();
    let cmds = ops::cut_switch(m.project(), INST, start_of_right, 1, nest_of(&mut counters))
        .expect("the no-op plans");
    assert!(cmds.is_empty(), "no cut, no step");
    m.apply_batch(cmds).expect("an empty batch is no edit");
    assert_eq!(m.revision(), rev, "the revision did not move");

    // a direct SetAngle keeps the linked sound's follow copy equal in ONE step;
    // a fixed sound keeps its number
    m.apply(Command::SetAngle {
        id: INST,
        what: crate::multicam::AngleWhat::Picture,
        value: picture_value(0),
    })
    .expect("set the angle");
    let q = m.project();
    let snd = q.clips.iter().find(|c| c.id == INST_S).unwrap();
    assert_eq!(
        snd.overrides,
        vec![Override::value(PUB_SOUND, sound_value(SoundSel::Follow(0)))],
        "the follow copy moved with the picture in the same step"
    );
    m.apply(Command::SetAngle {
        id: INST_S,
        what: crate::multicam::AngleWhat::Sound,
        value: sound_value(SoundSel::Fixed(0)),
    })
    .expect("fix the sound");
    m.apply(Command::SetAngle {
        id: INST,
        what: crate::multicam::AngleWhat::Picture,
        value: picture_value(0),
    })
    .expect("switch again");
    let q = m.project();
    let snd = q.clips.iter().find(|c| c.id == INST_S).unwrap();
    assert_eq!(
        snd.overrides,
        vec![Override::value(PUB_SOUND, sound_value(SoundSel::Fixed(0)))],
        "a fixed sound keeps its number whatever the picture does"
    );

    // the honest refusals
    assert_eq!(
        ops::cut_switch(m.project(), INST, mid, 9, nest_of(&mut counters)),
        Err(ops::CutSwitchError::NoSuchAngle(9)),
    );
    // a plain file clip on the same project: not a multicam instance
    let mut plain = clip_at(30, 1, ClipKind::Video, 2, Tick::ZERO);
    plain.duration = LEN;
    m.apply(Command::AddClip(plain)).expect("the plain clip stands");
    assert_eq!(
        ops::cut_switch(m.project(), ClipId(30), mid, 0, nest_of(&mut counters)),
        Err(ops::CutSwitchError::NotMulticam(ClipId(30))),
        "a plain file is not a multicam instance"
    );
    assert_eq!(
        ops::cut_switch(m.project(), ClipId(999), mid, 0, nest_of(&mut counters)),
        Err(ops::CutSwitchError::ClipNotFound(ClipId(999))),
    );
}

/// t5112's transition case: a cut inside a crossfade's window is refused,
/// naming the nearest legal frames.
#[test]
fn t5112b_a_cut_inside_a_transition_names_the_nearest_legal_frames() {
    let mut m = TimelineModel::new(scene());
    let mut counters = NestCounters(900, 300, 70, 40, 5, 5);
    let mid = Tick(LEN.0 / 2 / FRAME_I * FRAME_I);
    let cmds = ops::cut_switch(m.project(), INST, mid, 0, nest_of(&mut counters)).expect("plans");
    m.apply_batch(cmds).expect("applies");
    // a crossfade over the joint, two frames each way
    let left = m.project().clips.iter().find(|c| c.id == INST).unwrap().clone();
    let right = m.project().clips.iter().find(|c| c.id == ClipId(300)).unwrap().clone();
    m.apply(Command::AddTransition(TransitionEvent {
        id: TransitionId(1),
        a: Some(left.id),
        b: Some(right.id),
        in_offset: Tick(FRAME_I * 2),
        out_offset: Tick(FRAME_I * 2),
        kind: TransitionKind::default(),
        audio: Default::default(),
        auto: Vec::new(),
        invert: false,
    }))
    .expect("the crossfade stands");
    let joint = left.start + left.duration;
    let inside = Tick(joint.0 - FRAME_I);
    // the piece under the moment shows angle 1; the OTHER angle (0) is a real
    // switch, so the refusal is reached
    match ops::cut_switch(m.project(), INST, inside, 0, nest_of(&mut counters)) {
        Err(ops::CutSwitchError::TransitionInTheWay { at, before, after }) => {
            assert_eq!(at, inside);
            assert_eq!(before, Some(Tick(joint.0 - FRAME_I * 2)), "the window's near edge");
            assert_eq!(after, Some(Tick(joint.0 + FRAME_I * 2)), "the window's far edge");
        }
        other => panic!("a cut inside a transition window must name the nearest legal frames: {other:?}"),
    }
    // on the window's edge the cut is legal (Split retargets the transition)
    let at_edge = Tick(joint.0 - FRAME_I * 2);
    let edge = ops::cut_switch(m.project(), INST, at_edge, 1, nest_of(&mut counters));
    assert!(edge.is_ok(), "the window's edge is a legal frame: {:?}", edge.err());
}

/// t5113 — the live pass: three cuts in one Play…Stop are ONE undo step (the
/// batches amend through `amend_batch`), and a fourth press on the angle the
/// piece already shows adds neither a cut nor a step.
#[test]
fn t5113_three_live_cuts_are_one_undo_step() {
    let mut m = TimelineModel::new(scene());
    let mut counters = NestCounters(900, 300, 70, 5, 5, 5);
    let at = |f: i64| Tick(FRAME_I * f);

    let cmds = ops::cut_switch(m.project(), INST, at(5), 0, nest_of(&mut counters)).expect("plans");
    m.apply_batch(cmds).expect("the first cut lands");
    let rev1 = m.revision();
    let cmds = ops::cut_switch(m.project(), INST, at(10), 1, nest_of(&mut counters)).expect("plans");
    m.amend_batch(cmds, rev1).expect("the second cut joins the pass");
    let rev2 = m.revision();
    let cmds = ops::cut_switch(m.project(), INST, at(15), 0, nest_of(&mut counters)).expect("plans");
    m.amend_batch(cmds, rev2).expect("the third cut joins the pass");

    let q = m.project();
    let pieces: Vec<_> = q
        .clips
        .iter()
        .filter(|c| c.media == SEQ && c.kind == ClipKind::Video)
        .map(|c| (c.start, c.duration, c.overrides.clone()))
        .collect();
    assert_eq!(pieces.len(), 4, "three cuts made four pieces");
    assert_eq!(pieces[0].2, vec![Override::value(PUB_ANGLE, picture_value(1))]);
    assert_eq!(pieces[1].2, vec![Override::value(PUB_ANGLE, picture_value(0))]);
    assert_eq!(pieces[2].2, vec![Override::value(PUB_ANGLE, picture_value(1))]);
    assert_eq!(pieces[3].2, vec![Override::value(PUB_ANGLE, picture_value(0))]);

    // ONE undo removes all three cuts
    m.undo().expect("undo");
    let q = m.project();
    let whole = q.clips.iter().find(|c| c.id == INST).unwrap();
    assert_eq!(whole.duration, LEN, "the pair is whole again");
    assert_eq!(whole.overrides, vec![Override::value(PUB_ANGLE, picture_value(1))]);
    assert_eq!(q.clips.len(), 2, "back to the pair");

    // a fourth press on the angle already shown: no cut, no step
    let rev = m.revision();
    let cmds = ops::cut_switch(m.project(), INST, at(3), 1, nest_of(&mut counters)).expect("plans");
    assert!(cmds.is_empty());
    m.apply_batch(cmds).expect("an empty batch is no edit");
    assert_eq!(m.revision(), rev);
}
