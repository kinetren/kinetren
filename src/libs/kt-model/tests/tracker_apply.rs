//! t3523m/t3524m (point-tracker 3.1, the model halves of the engine tests t3523/t3524):
//! the apply gestures write ORDINARY links whose expression only keeps the consumer
//! where it stands at the apply frame — `src + offset` for the additive channels,
//! `src * factor` for the multiplicative ones — each gesture answering one batch of
//! commands (one undo step), the links resolvable through the same door the render uses.
//!
//! The engine halves (the rendered picture follows, preview and export equal) live in
//! `kt-engine/tests/tracker_links.rs`.

use kt_model::*;
use kt_time::Tick;

const FPS: u32 = 30;
const FRAME: i64 = 90_000 / FPS as i64;
const S: i64 = 90_000;
const VIEW: (f64, f64) = (1280.0, 720.0);

fn clip(id: u64, kind: ClipKind) -> ClipEvent {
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
        link_group: None,
        kind,
        lane: 0,
        start: Tick(S),
        duration: Tick(10 * S),
        source_in: Tick(0),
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

/// The tracked carrier: a two-point tracker whose samples walk a known path over 6 s —
/// point 1's canvas channel is ±0.1 around 0, point 2 sits 0.2 right of it.
fn tracked_project() -> Project {
    let mut p = Project::new(ProjectSettings {
        fps: FPS,
        width: VIEW.0 as u32,
        height: VIEW.1 as u32,
        sample_rate: 48000,
        pitch_engine: Default::default(),
        default_shape: Default::default(),
        conform: Default::default(),
        settings_explicit: false, precision: Default::default(),
    });
    p.media.push(MediaRef::new(MediaId(1), "synth:1"));
    let mut ev = clip(1, ClipKind::Video);
    let mut samples1 = std::collections::BTreeMap::new();
    let mut samples2 = std::collections::BTreeMap::new();
    for f in 0..180i64 {
        // the canvas channels ±0.1: the source x walks the view's centre band
        let x1 = VIEW.0 / 2.0 + 0.1 * VIEW.0 / 2.0 * (f as f64 / 180.0);
        samples1.insert(Tick(f * FRAME), Sample { x: x1, y: VIEW.1 / 2.0, conf: 96, manual: false });
        samples2.insert(Tick(f * FRAME), Sample { x: x1 + 0.2 * VIEW.0 / 2.0, y: VIEW.1 / 2.0, conf: 96, manual: false });
    }
    let t = Tracker {
        id: 1,
        name: "Tracker 1".into(),
        kind: TrackerKind::Points,
        view: VIEW,
        threshold: 60,
        points: vec![
            TrackPoint {
                id: 1,
                name: "Point 1".into(),
                feature: Rect { x: 600.0, y: 330.0, w: 24.0, h: 24.0 },
                search: Rect { x: 560.0, y: 290.0, w: 104.0, h: 104.0 },
                attach: (12.0, 12.0),
                samples: std::sync::Arc::new(SampleTable(samples1)),
            },
            TrackPoint {
                id: 2,
                name: "Point 2".into(),
                feature: Rect { x: 728.0, y: 330.0, w: 24.0, h: 24.0 },
                search: Rect { x: 688.0, y: 290.0, w: 104.0, h: 104.0 },
                attach: (12.0, 12.0),
                samples: std::sync::Arc::new(SampleTable(samples2)),
            },
        ],
        plane: None,
    };
    ev.trackers = vec![t];
    p.clips.push(ev);
    p.clips.push(clip(2, ClipKind::Video));
    p.clips.push(clip(3, ClipKind::Video));
    p.clips.push(clip(4, ClipKind::Video));
    p
}

/// The canvas the gestures resolve on.
fn canvas() -> kt_model::Canvas {
    kt_model::Canvas { size: VIEW, rule: ConformRule::Fit }
}

/// The tracked event's channel value at the tick (the same door the links read).
fn channel(p: &Project, param: &str, at: Tick) -> f64 {
    let c = p.clips.iter().find(|c| c.id == ClipId(1)).unwrap();
    let t = &c.trackers[0];
    let mat = clip_material_at(c.source_in, c.start, c.duration, c.reversed, FRAME, at);
    t.channel_on(c, param, mat, canvas()).expect("the channel answers")
}

/// The geometry curve's LINK text of `param`, if the gesture put one there.
fn geometry_link(c: &ClipEvent, param: &str) -> Option<(String, Option<String>)> {
    let cur = c.geometry_auto.iter().find(|x| x.param == param)?;
    Some((cur.source.link_path().map(str::to_owned)?, cur.source.expr().map(str::to_owned)))
}

/// The slot curve's LINK text of `param`, if the gesture put one there.
fn slot_link(c: &ClipEvent, slot: usize, param: &str) -> Option<(String, Option<String>)> {
    let cur = c.fx_auto.get(slot)?.iter().find(|x| x.param == param)?;
    Some((cur.source.link_path().map(str::to_owned)?, cur.source.expr().map(str::to_owned)))
}

/// t3523m — `Attach event…` and `Effect centre` write ordinary links that keep the
/// consumer where it stands at the apply frame and follow the point after.
#[test]
fn t3523m_the_gestures_write_the_links() {
    kt_plugins_builtin::install();
    let mut p = tracked_project();
    let at = Tick(S + 3 * S); // the apply frame: 4 s into the material
    // the target's geometry stands at (0.1, -0.2)
    p.clips.edit_where(|c| c.id == ClipId(2)).unwrap().geometry.pos_x = 0.1;
    p.clips.edit_where(|c| c.id == ClipId(2)).unwrap().geometry.pos_y = -0.2;

    // Attach event…: the target's pos_x/pos_y (+ the rot/zoom pair with two points)
    let cmds = tracker_apply::attach_event(&p, ClipId(1), 1, ClipId(2), at).expect("the gesture applies");
    assert!(cmds.len() == 1, "one command per gesture (one undo step): {:?}", cmds);
    let mut m = TimelineModel::new(p.clone());
    m.apply_batch(cmds.clone()).expect("the batch applies");
    let applied = m.project().clips.iter().find(|c| c.id == ClipId(2)).unwrap().clone();

    // the links are ordinary: the geometry owner's address, the keep-where expressions
    let (path_x, expr_x) = geometry_link(&applied, "pos_x").expect("pos_x is linked");
    assert_eq!(path_x, "1/tracker1/p1.x", "the link reads the tracker's canvas channel");
    let off_x = 0.1 - channel(&p, "p1.x", at);
    let want = format!("src + {off_x:.9}");
    assert_eq!(expr_x.as_deref(), Some(want.as_str()), "the expression keeps the consumer where it stands");

    // the link RESOLVES through the render's own door: at the apply frame the value is
    // the base (kept), at the last frame it follows the point's walk
    let resolved = crate_resolved(m.project(), at);
    let (rx, _ry) = resolved;
    assert!((rx - 0.1).abs() < 1e-6, "at the apply frame the value is kept: {rx}");

    let at_end = Tick(S + 9 * S);
    let (ex, _) = crate_resolved(m.project(), at_end);
    let want_end = channel(&p, "p1.x", at_end) + off_x;
    assert!((ex - want_end).abs() < 1e-6, "at the end the value follows the point: {ex} vs {want_end}");

    // Effect centre: the radial blur's centred pair on the third event's slot 0
    let mut p = p;
    let mut ev3 = p.clips.iter().find(|c| c.id == ClipId(3)).unwrap().clone();
    ev3.fx = vec![FxInstance::plugin("radial_blur").expect("radial_blur is registered")];
    *p.clips.edit_where(|c| c.id == ClipId(3)).unwrap() = ev3;
    let cmds = tracker_apply::attach_effect_centre(&p, ClipId(1), 1, ClipId(3), 0, at).expect("the gesture applies");
    let mut m = TimelineModel::new(p.clone());
    m.apply_batch(cmds).expect("the batch applies");
    let applied = m.project().clips.iter().find(|c| c.id == ClipId(3)).unwrap().clone();
    let (path_x, expr_x) = slot_link(&applied, 0, "center_x").expect("center_x is linked");
    assert_eq!(path_x, "1/tracker1/p1.x");
    let c0 = applied.fx[0].get_param("center_x").expect("the pair's value");
    let off = c0 - channel(&p, "p1.x", at);
    let want = format!("src + {off:.9}");
    assert_eq!(expr_x.as_deref(), Some(want.as_str()), "the centre keeps where it stands");
}

fn crate_resolved(p: &Project, at: Tick) -> (f64, f64) {
    let canvas = canvas();
    let step = FRAME;
    let out = resolve_derived(&p.clips, step, canvas, None);
    let ev = out.iter().find(|c| c.id == ClipId(2)).unwrap();
    let px = ev.geometry_auto.iter().find(|x| x.param == "pos_x").unwrap();
    let py = ev.geometry_auto.iter().find(|x| x.param == "pos_y").unwrap();
    let mat = clip_material_at(ev.source_in, ev.start, ev.duration, ev.reversed, step, at);
    (
        curve_value(&px.keys, mat),
        curve_value(&py.keys, mat),
    )
}

/// t3524m — the four-point Corner pin and the two-point Stabilize.
#[test]
fn t3524m_the_gestures_pin_and_stabilize() {
    kt_plugins_builtin::install();
    // four points on the carrier
    let mut p = tracked_project();
    let at = Tick(S + 3 * S);
    let mut t = p.clips.iter().find(|c| c.id == ClipId(1)).unwrap().trackers[0].clone();
    for k in 3..=4 {
        let mut samples = std::collections::BTreeMap::new();
        for f in 0..180i64 {
            samples.insert(
                Tick(f * FRAME),
                Sample { x: 640.0 + k as f64 * 30.0, y: 360.0 - k as f64 * 20.0, conf: 96, manual: false },
            );
        }
        t.points.push(TrackPoint {
            id: k as u8,
            name: format!("Point {k}"),
            feature: Rect { x: 600.0, y: 330.0, w: 24.0, h: 24.0 },
            search: Rect { x: 560.0, y: 290.0, w: 104.0, h: 104.0 },
            attach: (12.0, 12.0),
            samples: std::sync::Arc::new(SampleTable(samples)),
        });
    }
    let mut ev = p.clips.iter().find(|c| c.id == ClipId(1)).unwrap().clone();
    ev.trackers[0] = t;
    *p.clips.edit_where(|c| c.id == ClipId(1)).unwrap() = ev;

    // Corner pin: no slot named — a Corner Pin is added, its eight rows linked to the
    // corners in the KERNEL'S order (TL, TR, BL, BR)
    let cmds = tracker_apply::attach_corner_pin(&p, ClipId(1), 1, ClipId(4), None, at).expect("the gesture applies");
    assert!(cmds.len() == 2, "a slot is added and the rows linked: {:?}", cmds);
    let mut m = TimelineModel::new(p.clone());
    m.apply_batch(cmds).expect("the batch applies");
    let applied = m.project().clips.iter().find(|c| c.id == ClipId(4)).unwrap().clone();
    assert_eq!(applied.fx.last().expect("the corner pin is added").get_param("x0"), Some(0.0), "the fresh pin's default");
    for (row, want) in [("x0", "c1.x"), ("y0", "c1.y"), ("x1", "c2.x"), ("y1", "c2.y"), ("x2", "c3.x"), ("y2", "c3.y"), ("x3", "c4.x"), ("y3", "c4.y")] {
        let (path, _) = slot_link(&applied, applied.fx.len() - 1, row).unwrap_or_else(|| panic!("{row} is linked"));
        assert_eq!(path, format!("1/tracker1/{want}"), "{row} reads {want}");
    }

    // Stabilize: the tracked event's own geometry linked to the inverse channels
    let cmds = tracker_apply::stabilize(&p, ClipId(1), 1, at).expect("the gesture applies");
    assert!(cmds.len() == 1, "one command: {:?}", cmds);
    let mut m = TimelineModel::new(p.clone());
    m.apply_batch(cmds).expect("the batch applies");
    let applied = m.project().clips.iter().find(|c| c.id == ClipId(1)).unwrap().clone();
    for (row, want) in [("pos_x", "inv.x"), ("pos_y", "inv.y"), ("rot", "inv.rot"), ("zoom", "inv.zoom")] {
        let (path, _) = geometry_link(&applied, row).unwrap_or_else(|| panic!("{row} is linked"));
        assert_eq!(path, format!("1/tracker1/{want}"), "{row} reads {want}");
    }
}

/// The pin's rows resolve in the model's single output point (the engine's door).
#[test]
fn probe_pin_rows_resolve() {
    kt_plugins_builtin::install();
    let mut p = tracked_project();
    let at = Tick(S + 3 * S);
    let mut t = p.clips.iter().find(|c| c.id == ClipId(1)).unwrap().trackers[0].clone();
    for k in 3..=4 {
        let mut samples = std::collections::BTreeMap::new();
        for f in 0..180i64 {
            samples.insert(Tick(f * FRAME), Sample { x: 640.0 + k as f64 * 30.0, y: 360.0, conf: 96, manual: false });
        }
        t.points.push(TrackPoint {
            id: k as u8,
            name: format!("Point {k}"),
            feature: Rect { x: 600.0, y: 330.0, w: 24.0, h: 24.0 },
            search: Rect { x: 560.0, y: 290.0, w: 104.0, h: 104.0 },
            attach: (12.0, 12.0),
            samples: std::sync::Arc::new(SampleTable(samples)),
        });
    }
    let mut ev = p.clips.iter().find(|c| c.id == ClipId(1)).unwrap().clone();
    ev.trackers[0] = t;
    *p.clips.edit_where(|c| c.id == ClipId(1)).unwrap() = ev;
    let mut ev4 = p.clips.iter().find(|c| c.id == ClipId(4)).unwrap().clone();
    ev4.fx = vec![FxInstance::plugin("corner_pin").expect("registered")];
    *p.clips.edit_where(|c| c.id == ClipId(4)).unwrap() = ev4;
        let mut ev4 = p.clips.iter().find(|c| c.id == ClipId(4)).unwrap().clone();
    ev4.fx = vec![FxInstance::plugin("corner_pin").expect("registered")];
    *p.clips.edit_where(|c| c.id == ClipId(4)).unwrap() = ev4;
    let cmds = tracker_apply::attach_corner_pin(&p, ClipId(1), 1, ClipId(4), Some(0), at).expect("applies");
    let mut m = TimelineModel::new(p.clone());
    m.apply_batch(cmds).expect("the batch applies");
    let p2 = m.project().clone();
    let canvas = kt_model::Canvas { size: VIEW, rule: ConformRule::Fit };
    let out = resolve_derived(&p2.clips, FRAME, canvas, None);
    let ev4 = out.iter().find(|c| c.id == ClipId(4)).unwrap();
    let row = ev4.fx_auto[0].iter().find(|x| x.param == "x0").expect("the x0 row");
    eprintln!("probe pin: x0 source keys {:?} first {:?}", row.source.link_path(), row.keys.first().map(|k| (k.t.0, k.v)));
    assert!(row.source.is_keys(), "the pin's row resolved into keys");
}

/// The engine test's EXACT order: attach_event, attach_effect_centre, then the four
/// points pushed, then Corner pin (fresh slot), then Stabilize.
#[test]
fn probe_engine_scene_order() {
    kt_plugins_builtin::install();
    let mut p = tracked_project();
    let at = Tick(S + 3 * S);
    p.clips.edit_where(|c| c.id == ClipId(2)).unwrap().geometry.pos_x = 0.1;
    let cmds = tracker_apply::attach_event(&p, ClipId(1), 1, ClipId(2), at).expect("applies");
    let mut m = TimelineModel::new(p.clone());
    m.apply_batch(cmds).expect("applies");
    let mut p = m.project().clone();
    let mut ev3 = p.clips.iter().find(|c| c.id == ClipId(3)).unwrap().clone();
    ev3.fx = vec![FxInstance::plugin("radial_blur").expect("registered")];
    *p.clips.edit_where(|c| c.id == ClipId(3)).unwrap() = ev3;
    let cmds = tracker_apply::attach_effect_centre(&p, ClipId(1), 1, ClipId(3), 0, at).expect("applies");
    let mut m = TimelineModel::new(p.clone());
    m.apply_batch(cmds).expect("applies");
    let mut p = m.project().clone();
    // the four points pushed AFTER the links
    let mut t = p.clips.iter().find(|c| c.id == ClipId(1)).unwrap().trackers[0].clone();
    for k in 3..=4 {
        let mut samples = std::collections::BTreeMap::new();
        for f in 0..180i64 {
            samples.insert(Tick(f * FRAME), Sample { x: 640.0 + k as f64 * 30.0, y: 360.0, conf: 96, manual: false });
        }
        t.points.push(TrackPoint {
            id: k as u8,
            name: format!("Point {k}"),
            feature: Rect { x: 600.0, y: 330.0, w: 24.0, h: 24.0 },
            search: Rect { x: 560.0, y: 290.0, w: 104.0, h: 104.0 },
            attach: (12.0, 12.0),
            samples: std::sync::Arc::new(SampleTable(samples)),
        });
    }
    let mut ev = p.clips.iter().find(|c| c.id == ClipId(1)).unwrap().clone();
    ev.trackers[0] = t;
    *p.clips.edit_where(|c| c.id == ClipId(1)).unwrap() = ev;
    // Corner pin (fresh slot) then Stabilize
    let mut ev4 = p.clips.iter().find(|c| c.id == ClipId(4)).unwrap().clone();
    ev4.fx = vec![FxInstance::plugin("corner_pin").expect("registered")];
    *p.clips.edit_where(|c| c.id == ClipId(4)).unwrap() = ev4;
    let cmds = tracker_apply::attach_corner_pin(&p, ClipId(1), 1, ClipId(4), Some(0), at).expect("applies");
    let mut m = TimelineModel::new(p.clone());
    m.apply_batch(cmds).expect("applies");
    let p = m.project().clone();
    let cmds = tracker_apply::stabilize(&p, ClipId(1), 1, at).expect("applies");
    let mut m = TimelineModel::new(p.clone());
    m.apply_batch(cmds).expect("applies");
    let p = m.project().clone();

    let canvas = kt_model::Canvas { size: VIEW, rule: ConformRule::Fit };
    let out = resolve_derived(&p.clips, FRAME, canvas, None);
    for id in [1u64, 4] {
        let ev = out.iter().find(|c| c.id == ClipId(id)).unwrap();
        let mut line = String::new();
        for cur in ev.geometry_auto.iter() {
            line.push_str(&format!("geo {}({}); ", cur.param, if cur.source.is_keys() { "keys" } else { "link" }));
        }
        for (i, rows) in ev.fx_auto.iter().enumerate() {
            for cur in rows {
                line.push_str(&format!("fx{} {}({}); ", i, cur.param, if cur.source.is_keys() { "keys" } else { "link" }));
            }
        }
        eprintln!("probe order clip {}: {}", id, line);
    }
}

/// The engine scene's four links together: which rows resolve.
#[test]
fn probe_engine_scene_resolution() {
    kt_plugins_builtin::install();
    let p = tracked_project();
    let at = Tick(S + 3 * S);
    // ev1's stabilize
    let cmds = tracker_apply::stabilize(&p, ClipId(1), 1, at).expect("stabilize applies");
    let mut m = TimelineModel::new(p.clone());
    m.apply_batch(cmds).expect("applies");
    let mut p = m.project().clone();
    // ev2's geometry
    p.clips.edit_where(|c| c.id == ClipId(2)).unwrap().geometry.pos_x = 0.1;
    let cmds = tracker_apply::attach_event(&p, ClipId(1), 1, ClipId(2), at).expect("applies");
    let mut m = TimelineModel::new(p.clone());
    m.apply_batch(cmds).expect("applies");
    let mut p = m.project().clone();
    // ev3's centre pair
    let mut ev3 = p.clips.iter().find(|c| c.id == ClipId(3)).unwrap().clone();
    ev3.fx = vec![FxInstance::plugin("radial_blur").expect("registered")];
    *p.clips.edit_where(|c| c.id == ClipId(3)).unwrap() = ev3;
    let cmds = tracker_apply::attach_effect_centre(&p, ClipId(1), 1, ClipId(3), 0, at).expect("applies");
    let mut m = TimelineModel::new(p.clone());
    m.apply_batch(cmds).expect("applies");
    let mut p = m.project().clone();
    // ev4's pin: four points and a slot
    let mut t = p.clips.iter().find(|c| c.id == ClipId(1)).unwrap().trackers[0].clone();
    for k in 3..=4 {
        let mut samples = std::collections::BTreeMap::new();
        for f in 0..180i64 {
            samples.insert(Tick(f * FRAME), Sample { x: 640.0 + k as f64 * 30.0, y: 360.0, conf: 96, manual: false });
        }
        t.points.push(TrackPoint {
            id: k as u8,
            name: format!("Point {k}"),
            feature: Rect { x: 600.0, y: 330.0, w: 24.0, h: 24.0 },
            search: Rect { x: 560.0, y: 290.0, w: 104.0, h: 104.0 },
            attach: (12.0, 12.0),
            samples: std::sync::Arc::new(SampleTable(samples)),
        });
    }
    let mut ev = p.clips.iter().find(|c| c.id == ClipId(1)).unwrap().clone();
    ev.trackers[0] = t;
    *p.clips.edit_where(|c| c.id == ClipId(1)).unwrap() = ev;
    let mut ev4 = p.clips.iter().find(|c| c.id == ClipId(4)).unwrap().clone();
    ev4.fx = vec![FxInstance::plugin("corner_pin").expect("registered")];
    *p.clips.edit_where(|c| c.id == ClipId(4)).unwrap() = ev4;
    let cmds = tracker_apply::attach_corner_pin(&p, ClipId(1), 1, ClipId(4), Some(0), at).expect("applies");
    let mut m = TimelineModel::new(p.clone());
    m.apply_batch(cmds).expect("applies");
    let p = m.project().clone();

    let canvas = kt_model::Canvas { size: VIEW, rule: ConformRule::Fit };
    let out = resolve_derived(&p.clips, FRAME, canvas, None);
    for id in [1u64, 2, 3, 4] {
        let ev = out.iter().find(|c| c.id == ClipId(id)).unwrap();
        let mut line = String::new();
        for cur in ev.geometry_auto.iter() {
            line.push_str(&format!("geo {}({}); ", cur.param, if cur.source.is_keys() { "keys" } else { "link" }));
        }
        for (i, rows) in ev.fx_auto.iter().enumerate() {
            for cur in rows {
                line.push_str(&format!("fx{} {}({}); ", i, cur.param, if cur.source.is_keys() { "keys" } else { "link" }));
            }
        }
        eprintln!("probe scene clip {}: {}", id, line);
    }
}

// ---- 3.2: the mask rides and the seed's link (t3529/t4905's model halves) ----

/// t3529m — `Attach a mask…` writes the ride (`Mask.attached`) in one batch; the plane's
/// `Attach event…` pins the target with the quad's corners (full perspective).
#[test]
fn t3529m_the_mask_rides_and_the_plane_pins() {
    kt_plugins_builtin::install();
    // the carrier becomes a plane tracker; the mask lives on the second event
    let mut p = tracked_project();
    let at = Tick(S + 3 * S);
    let mut samples = std::collections::BTreeMap::new();
    for f in 0..180i64 {
        samples.insert(Tick(f * FRAME), PlaneSample {
            h: [1.0, 0.0, 40.0 + f as f64 * 0.5, 0.0, 1.0, 30.0, 0.0, 0.0],
            conf: 95,
            manual: false,
        });
    }
    let mut ev = p.clips.iter().find(|c| c.id == ClipId(1)).unwrap().clone();
    ev.trackers[0].kind = TrackerKind::Plane;
    ev.trackers[0].points = Vec::new();
    ev.trackers[0].plane = Some(Plane {
        quad: [(40.0, 40.0), (136.0, 40.0), (136.0, 136.0), (40.0, 136.0)],
        ref_frame: 0,
        ignore: None,
        samples: std::sync::Arc::new(PlaneTable(samples)),
    });
    *p.clips.edit_where(|c| c.id == ClipId(1)).unwrap() = ev;
    let mut ev2 = p.clips.iter().find(|c| c.id == ClipId(2)).unwrap().clone();
    ev2.masks.picture.push(Mask::new(1, "Ride", MaskShape::Rect { cx: 0.4, cy: 0.35, w: 0.25, h: 0.2, rot: 0.0, round: 0.0 }));
    *p.clips.edit_where(|c| c.id == ClipId(2)).unwrap() = ev2;

    // Attach a mask…: the ride in one batch
    let cmds = tracker_apply::attach_mask(&p, ClipId(1), 1, ClipId(2), 1, at).expect("the gesture applies");
    assert!(cmds.len() == 1, "one command: {:?}", cmds);
    let mut m = TimelineModel::new(p.clone());
    m.apply_batch(cmds).expect("the batch applies");
    let applied = m.project().clips.iter().find(|c| c.id == ClipId(2)).unwrap().clone();
    let ride = applied.masks.picture[0].attached.as_ref().expect("the mask rides");
    assert_eq!((ride.event, ride.tracker), (ClipId(1), 1), "the ride names the tracker");
    let want_ref = clip_material_at(
        p.clips.iter().find(|c| c.id == ClipId(1)).unwrap().source_in,
        p.clips.iter().find(|c| c.id == ClipId(1)).unwrap().start,
        p.clips.iter().find(|c| c.id == ClipId(1)).unwrap().duration,
        false,
        FRAME,
        at,
    );
    assert_eq!(ride.ref_tick, want_ref, "the reference tick is the tracker's material at the apply moment");

    // the plane's Attach event… pins the target's picture with the quad's corners —
    // the fresh Corner Pin is added by the gesture itself (no slot named)
    let cmds = tracker_apply::attach_event(&p, ClipId(1), 1, ClipId(3), at).expect("the gesture applies");
    assert!(!cmds.is_empty(), "the pin batch lands");
    let mut m = TimelineModel::new(p.clone());
    m.apply_batch(cmds).expect("the batch applies");
    let applied = m.project().clips.iter().find(|c| c.id == ClipId(3)).unwrap().clone();
    // the kernel's TL,TR,BL,BR order against the plane's TL,TR,BR,BL quad: rows 4..5
    // read the quad's BL (c4), rows 6..7 its BR (c3)
    for (row, want) in [("x0", "c1.x"), ("y0", "c1.y"), ("x2", "c4.x"), ("x3", "c3.x")] {
        let (path, _) = slot_link(&applied, 0, row).unwrap_or_else(|| panic!("{row} is linked"));
        assert_eq!(path, format!("1/tracker1/{want}"), "{row} reads {want}");
    }
}

/// t4905m — the wand's seed rides by a LINK on its rows, the mapping into the seed's
/// 0..1 fraction space, the offset keeping it where it stands.
#[test]
fn t4905m_the_seed_rides_by_a_link() {
    kt_plugins_builtin::install();
    let mut p = tracked_project();
    let at = Tick(S + 3 * S);
    let mut ev2 = p.clips.iter().find(|c| c.id == ClipId(2)).unwrap().clone();
    let mut shape = MaskShape::Wand {
        seeds: vec![Seed { id: 1, x: 0.4, y: 0.3, sub: false, follow: false }],
        tol: 12.0,
        range: false,
        space: WandSpace::Rgb,
        fill: true,
    };
    let _ = &mut shape;
    ev2.masks.picture.push(Mask {
        id: 2,
        name: "Wand".to_string(),
        shape,
        mode: MaskMode::Add,
        invert: false,
        opacity: 1.0,
        feather: 0.0,
        falloff: Falloff::Smooth,
        expansion: 0.0,
        auto: Vec::new(),
        attached: None,
    });
    *p.clips.edit_where(|c| c.id == ClipId(2)).unwrap() = ev2;

    let cmds = tracker_apply::attach_seed(&p, ClipId(1), 1, ClipId(2), 2, 1, at).expect("the gesture applies");
    assert!(cmds.len() == 1, "one command: {:?}", cmds);
    let mut m = TimelineModel::new(p.clone());
    m.apply_batch(cmds).expect("the batch applies");
    let applied = m.project().clips.iter().find(|c| c.id == ClipId(2)).unwrap().clone();
    let mask = &applied.masks.picture[0];
    for (row, want) in [("s1.x", "p1.x"), ("s1.y", "p1.y")] {
        let cur = mask.auto.iter().find(|x| x.param == row).unwrap_or_else(|| panic!("{row} is linked"));
        let path = cur.source.link_path().expect("the link");
        assert_eq!(path, format!("1/tracker1/{want}"), "{row} reads {want}");
        // the mapping into the seed's 0..1 space: src * 0.5 + offset
        assert!(cur.source.expr().expect("the mapping").starts_with("src * 0.5 + "), "the fraction mapping");
    }
    // the seed's own following untouched: the switch stays as the person set it
    let mask_shape = &mask.shape;
    if let MaskShape::Wand { seeds, .. } = mask_shape {
        assert!(!seeds[0].follow, "the seed's own following stays off");
    } else {
        panic!("the wand's shape");
    }
}
