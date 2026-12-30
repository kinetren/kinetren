//! t3521/t4904 (point-tracker 1.1, 1.3): the samples are tied to the material (split,
//! trim, move and speed never shift them) and held behind one pointer (a document's clone
//! never copies them); the tracker's value at a timeline tick is the sample of the material
//! frame shown there — read through the LINK door (`self/tracker<id>/<channel>`).
//!
//! The design's facts these hold (design D1/D2, delta `tracking`): keys on the material
//! tick of the project's frame grid; `Arc<BTreeMap>` behind one pointer; channels in the
//! source fractions and on the canvas through the ONE placement (`kt_model::placement`).

use kt_model::*;
use kt_time::Tick;

const FPS: u32 = 30;
const FRAME: i64 = 90_000 / FPS as i64;
const S: i64 = 90_000;
const VIEW: (f64, f64) = (640.0, 360.0);
/// The scene's own canvas — the settings the event stands in.
const CANVAS: kt_model::Canvas = kt_model::Canvas { size: VIEW, rule: kt_model::ConformRule::Fit };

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
        start: Tick(2 * S),
        duration: Tick(10 * S),
        source_in: Tick(S),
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

fn project() -> Project {
    let mut p = Project::new(ProjectSettings {
        fps: FPS,
        width: 640,
        height: 360,
        sample_rate: 48000,
        pitch_engine: Default::default(),
        default_shape: Default::default(),
        conform: Default::default(),
        settings_explicit: false, precision: Default::default(),
    });
    p.media.push(MediaRef::new(MediaId(1), "synth:1"));
    p.clips.push(clip(1, ClipKind::Video));
    p.clips.push(clip(2, ClipKind::Audio));
    p
}

/// The tracker of the scene: `points` points, `frames` samples each, a known sub-pixel
/// path — point 1 walks (100 + 1.25·f, 100 + 0.5·f), point k>1 sits (60·k) px right of it.
fn tracker_with(points: usize, frames: i64) -> Tracker {
    let mut pts = Vec::new();
    for k in 0..points {
        let base = (100.0 + 60.0 * k as f64, 100.0);
        let mut samples = std::collections::BTreeMap::new();
        for f in 0..frames {
            samples.insert(
                Tick(S + f * FRAME),
                Sample {
                    x: base.0 + f as f64 * 1.25,
                    y: base.1 + f as f64 * 0.5,
                    conf: 96,
                    manual: f == 0,
                },
            );
        }
        pts.push(TrackPoint {
            id: k as u8 + 1,
            name: format!("Point {}", k + 1),
            feature: Rect { x: base.0 - 8.0, y: base.1 - 8.0, w: 16.0, h: 16.0 },
            search: Rect { x: base.0 - 48.0, y: base.1 - 48.0, w: 96.0, h: 96.0 },
            attach: (8.0, 8.0),
            samples: std::sync::Arc::new(SampleTable(samples)),
        });
    }
    Tracker {
        id: 1,
        name: "Tracker 1".into(),
        kind: TrackerKind::Points,
        view: VIEW,
        threshold: 60,
        points: pts,
        plane: None,
    }
}

fn scene_with(points: usize, frames: i64) -> Project {
    let mut p = project();
    let t = tracker_with(points, frames);
    p.clips.edit_where(|c| c.id == ClipId(1)).unwrap().trackers = vec![t];
    p
}

fn tracked(m: &TimelineModel, id: u64) -> Tracker {
    m.project()
        .clips
        .iter()
        .find(|c| c.id == ClipId(id))
        .unwrap()
        .trackers[0]
        .clone()
}

fn sample_of(t: &Tracker, point: u8, f: i64) -> Sample {
    *t.points.iter().find(|p| p.id == point).unwrap().samples.get(&Tick(S + f * FRAME)).unwrap()
}

/// t4904 — the samples are behind one pointer: a document's clone shares the tables;
/// a correction makes ONE new table and leaves the old ones whole.
#[test]
fn t4904_the_samples_are_behind_one_pointer() {
    let mut m = TimelineModel::new(scene_with(4, 600));
    let before = m.document();
    let live = m.project().clips.iter().find(|c| c.id == ClipId(1)).unwrap().trackers[0].clone();
    // the clone shares the four tables by pointer (Model::document copies the project for a
    // save — 4 × 600 samples would go around with it otherwise)
    let before_t = &before.clips.iter().find(|c| c.id == ClipId(1)).unwrap().trackers[0];
    for k in 0..4 {
        assert!(
            std::sync::Arc::ptr_eq(&before_t.points[k].samples, &live.points[k].samples),
            "point {}'s table is copied by the document's clone",
            k + 1
        );
    }
    // a correction of ONE point in the original: one new table, the other three whole
    let mut fixed = live.clone();
    let mut table = (*fixed.points[0].samples).clone();
    table.insert(Tick(S + 300 * FRAME), Sample { x: 111.5, y: 222.25, conf: 100, manual: true });
    fixed.points[0].samples = std::sync::Arc::new(table);
    m.apply(Command::SetTrackers { id: ClipId(1), trackers: vec![fixed] }).unwrap();
    let after_doc = m.document();
    let after = &after_doc.clips.iter().find(|c| c.id == ClipId(1)).unwrap().trackers[0];
    assert!(
        !std::sync::Arc::ptr_eq(&after.points[0].samples, &before_t.points[0].samples),
        "the corrected point must hold a new table"
    );
    for k in 1..4 {
        assert!(
            std::sync::Arc::ptr_eq(&after.points[k].samples, &before_t.points[k].samples),
            "point {}'s old table must stay whole behind the pointer",
            k + 1
        );
    }
    // equality is by the TABLE, not the pointer
    let same = tracker_with(4, 600);
    assert_eq!(after.points[1].samples, same.points[1].samples);
    // and the correction is where the hand put it
    let got = sample_of(after, 1, 300);
    assert_eq!((got.x, got.y, got.conf, got.manual), (111.5, 222.25, 100, true));
}

/// t3521 — edits never shift samples: split, trim, move and a slow to 0.5 leave the
/// tables as they were, and the tracker's value at a timeline tick is the sample of the
/// material frame shown there.
#[test]
fn t3521_edits_never_shift_samples() {
    let mut m = TimelineModel::new(scene_with(2, 120));
    let t0 = tracked(&m, 1);
    // the material frame the event shows at the timeline tick `t`
    let mat_at = |p: &Project, id: u64, t: i64| -> Tick {
        let c = p.clips.iter().find(|c| c.id == ClipId(id)).unwrap();
        clip_material_at(c.source_in, c.start, c.duration, c.reversed, FRAME, Tick(t))
    };
    let sx_at = |p: &Project, id: u64, t: i64| -> Option<f64> {
        let c = p.clips.iter().find(|c| c.id == ClipId(id)).unwrap();
        c.trackers[0].channel_on(c, "p1.sx", mat_at(p, id, t), CANVAS)
    };
    // the sample the tracker holds AT the material frame shown at the timeline tick `t`
    let sample_shown = |p: &Project, id: u64, t: i64| -> Option<Sample> {
        let c = p.clips.iter().find(|c| c.id == ClipId(id)).unwrap();
        let mat = mat_at(p, id, t);
        c.trackers[0].points.iter().find(|p| p.id == 1).unwrap().samples.get(&mat).copied()
    };

    // split at 4 s: both halves hold the tracker, the same tables
    m.apply(Command::Split { id: ClipId(1), at: Tick(2 * S + 4 * S), new_id: ClipId(20), new_group: None }).unwrap();
    let left = tracked(&m, 1);
    let right = tracked(&m, 20);
    assert_eq!(left, t0, "the split's left half carries the tracker");
    assert_eq!(right, t0, "the split's right half carries the tracker");

    // trim the start by 0.5 s
    m.apply(Command::TrimStart { id: ClipId(1), new_start: Tick(2 * S + S / 2) }).unwrap();
    assert_eq!(tracked(&m, 1), t0, "the trim must not shift a sample");

    // move +1 s
    m.apply(Command::MoveClip { id: ClipId(1), new_start: Tick(2 * S + S / 2 + S), new_lane: 0 }).unwrap();
    assert_eq!(tracked(&m, 1), t0, "the move must not shift a sample");
    // the value follows the frame SHOWN: at the tick that shows material frame f, the
    // sample of f (the source fraction x / view width)
    let p = m.project();
    for dt in [0i64, 10 * FRAME, 60 * FRAME, 119 * FRAME] {
        let t = 3 * S + S / 2 + dt;
        let Some(s) = sample_shown(p, 1, t) else { continue };
        let want = s.x / VIEW.0;
        let got = sx_at(p, 1, t).unwrap_or_else(|| panic!("no value at tick {t}"));
        assert!((got - want).abs() < 1e-9, "tick {t}: {got} != {want}");
    }

    // slow to 0.5 (the event doubles in length, the material stays)
    m.apply(Command::StretchClip { id: ClipId(1), edge: StretchEdge::End, to: Tick(2 * S + S / 2 + S + 9 * S * 2) }).unwrap();
    assert_eq!(tracked(&m, 1), t0, "the stretch must not shift a sample");
    let p = m.project();
    for dt in [0i64, 10 * FRAME, 60 * FRAME, 119 * FRAME] {
        let t = 3 * S + S / 2 + dt;
        let Some(s) = sample_shown(p, 1, t) else { continue };
        let want = s.x / VIEW.0;
        let got = sx_at(p, 1, t).unwrap_or_else(|| panic!("no value at tick {t} after the stretch"));
        assert!((got - want).abs() < 1e-9, "tick {t} after the stretch: {got} != {want}");
    }
}

/// The model half of the link reading (point-tracker 1.3): a curve linked to
/// `self/tracker1/p1.sx` resolves to the samples — linear between them, the nearest
/// outside, a frame below the threshold holding the last good sample.
#[test]
fn t3521b_the_link_reads_the_tracker_channels() {
    let mut p = scene_with(2, 120);
    let ev = p.clips.iter().find(|c| c.id == ClipId(1)).unwrap().clone();
    // the geometry's pos_x led by the tracker's source fraction
    let mut c = p.clips.iter().find(|x| x.id == ClipId(1)).unwrap().clone();
    c.geometry_auto = vec![ParamCurve {
        param: "pos_x".into(),
        keys: Vec::new(),
        source: CurveSource::Link { path: "self/tracker1/p1.sx".into(), expr: None, stops: Vec::new() },
    }];
    *p.clips.edit_where(|x| x.id == ClipId(1)).unwrap() = c;
    let step = FRAME;
    let out = resolve_derived(&p.clips, step, CANVAS, None);
    let resolved = out.iter().find(|x| x.id == ClipId(1)).unwrap();
    let cur = resolved.geometry_auto.iter().find(|x| x.param == "pos_x").unwrap();
    assert!(cur.source.is_keys(), "the link to the tracker must resolve into keys");
    let f0 = cur.keys.iter().find(|k| k.t == Tick(S)).expect("a key at the first material frame");
    assert!(
        (f0.v - sample_of(&ev.trackers[0], 1, 0).x / VIEW.0).abs() < 1e-9,
        "the resolved value at the first frame is the sample's source fraction"
    );
}
