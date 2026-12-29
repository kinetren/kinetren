//! shape-masks: the masks pass through the OTIO door in the `kt` envelope (v14 by content).

use kt_model::*;
use kt_time::Tick;

fn project() -> Project {
    kt_plugins_builtin::install();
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
    p.ensure_tracks(LaneKind::Video, 1);
    p.ensure_tracks(LaneKind::Audio, 1);
    p.clips.push(ClipEvent {
        role: None, holds: Vec::new(),
        trackers: Vec::new(),
        id: ClipId(1),
        link_group: None,
        kind: ClipKind::Video,
        lane: 0,
        start: Tick(0),
        duration: Tick(90_000),
        source_in: Tick(0),
        media: MediaId(1),
        gain_db: 0.0,
        reversed: false,
        fx: vec![FxInstance::plugin_with("blur", &[8.0, 0.0]).unwrap()],
        fx_bypass: vec![],
        fx_auto: vec![],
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
    });
    p.validate().unwrap();
    p
}

/// Test 1265: masks of the picture, a slot and a track come back from an `.otio` export; the
/// envelope is v14 only when there are masks.
#[test]
fn t1265_masks_through_the_otio_door() {
    let plain = project();
    let text0 = kt_otio::save_project(&plain, &Default::default(), None);
    let v0 = kt_otio::kt_version(&kt_otio::parse_document(&text0).unwrap());
    assert_ne!(v0, Some(14), "a maskless file was raised to v14");
    assert!(!text0.contains("\"masks\""));

    let mut p = plain.clone();
    let mut m = Mask::new(1, "Face", MaskShape::Ellipse { cx: 0.4, cy: 0.5, w: 0.3, h: 0.4, rot: 10.0 });
    m.feather = 8.0;
    m.auto.push(ParamCurve {
        param: "cx".into(),
        keys: vec![AutoKey::shaped(Tick(0), 0.4, SegShape::Linear), AutoKey::shaped(Tick(45_000), 0.6, SegShape::Linear)],
        source: CurveSource::Keys,
    });
    p.clips[0].masks.picture.push(m.clone());
    p.clips[0].masks.slots = vec![vec![Mask { name: "Slot".into(), ..m.clone() }]];
    let vt = p.tracks.iter().position(|t| t.kind == LaneKind::Video).unwrap();
    p.tracks[vt].masks.push(Mask { auto: vec![], ..m });
    let text = kt_otio::save_project(&p, &Default::default(), None);
    assert_eq!(kt_otio::kt_version(&kt_otio::parse_document(&text).unwrap()), Some(14));
    let back = kt_otio::load_project(&text, None).unwrap().project;
    assert_eq!(back.clips[0].masks, p.clips[0].masks);
    assert_eq!(back.tracks[vt].masks, p.tracks[vt].masks);
}

/// Test 1336 (the OTIO half): a pitch whose echo rings on goes through the `.otio` door and back;
/// the envelope is v15 only then.
#[test]
fn t1336_the_echo_choice_through_the_otio_door() {
    let mut p = project();
    p.clips[0].kind = ClipKind::Audio;
    p.clips[0].fx = vec![FxInstance::plugin_with("pitch_shift", &[5.0, 0.0]).unwrap()];
    p.validate().unwrap();
    let text0 = kt_otio::save_project(&p, &Default::default(), None);
    assert!(!text0.contains("echo_before"));
    assert_ne!(kt_otio::kt_version(&kt_otio::parse_document(&text0).unwrap()), Some(15));
    if let FxInstance::Plugin(s) = &mut p.clips[0].fx[0] {
        assert!(s.set("echo_before", 1.0));
    }
    let text = kt_otio::save_project(&p, &Default::default(), None);
    assert_eq!(kt_otio::kt_version(&kt_otio::parse_document(&text).unwrap()), Some(15));
    let back = kt_otio::load_project(&text, None).unwrap().project;
    assert_eq!(back.clips[0].fx, p.clips[0].fx);
}

/// Test t4809 (wand-follow D6, found-defects 1256): a wand seed switched off goes through the `.otio` door with its
/// flag, and the envelope is v22 ONLY then — a build before wand-follow ignores the field and would drop the choice
/// on its rewrite, so it refuses the file instead (R.29, as v12–v21 do). A seed that follows raises nothing: it is
/// magic-wand-mask's v14.
#[test]
fn t4809_a_wand_switched_off_raises_the_envelope() {
    let mut p = project();
    p.clips[0].masks.picture.push(Mask::new(
        1,
        "Shirt",
        MaskShape::Wand { seeds: vec![Seed { id: 0, x: 0.5, y: 0.5, sub: false, follow: true }], tol: WAND_TOL, range: false, space: WandSpace::Rgb, fill: false },
    ));
    let text0 = kt_otio::save_project(&p, &Default::default(), None);
    assert_eq!(kt_otio::kt_version(&kt_otio::parse_document(&text0).unwrap()), Some(14), "a following wand is v14");
    assert!(!text0.contains("\"follow\""), "a following seed is not written");
    if let MaskShape::Wand { seeds, .. } = &mut p.clips[0].masks.picture[0].shape {
        seeds[0].follow = false;
    }
    let text = kt_otio::save_project(&p, &Default::default(), None);
    assert!(text.contains("\"follow\": false"), "the flag the person set is not in the file");
    assert_eq!(
        kt_otio::kt_version(&kt_otio::parse_document(&text).unwrap()),
        Some(22),
        "a seed switched off does not raise the envelope: a build before wand-follow would drop the choice on its rewrite"
    );
    let back = kt_otio::load_project(&text, None).unwrap().project;
    assert_eq!(back.clips[0].masks, p.clips[0].masks);
}
