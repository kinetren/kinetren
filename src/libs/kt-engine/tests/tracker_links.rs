//! t3523/t3524 (point-tracker 3.1b, the engine halves): a tracked point applied to
//! consumers drives the RENDER — the composite of the linked project at a moment is byte
//! for byte equal to the composite of the project with the consumers' values STATICALLY
//! set to what the links resolve at that moment (t191's pattern: the render follows the
//! resolution exactly). The model halves (t3523m/t3524m: the gestures write the links,
//! the keep-where at the apply frame) live in kt-model's tracker_apply tests.
//!
//! Named deviations, recorded in the tasks' reconciliation R11: the scenario's "a
//! Pixelate's centre" has no centre row in the passport (its only row is `size`) — the
//! centred-pair consumer is radial_blur (`center_x`/`center_y`, the same Norm −1..1
//! canvas-centred space); the scenario's mask consumer rides 3.2's gesture
//! (`Mask.attached` and its ClipMaskPlan evaluation land there) and completes the third
//! leg then.

use kt_engine::VideoRenderer;
use kt_model::*;
use kt_time::Tick;
use std::sync::Arc;

const W: u32 = 320;
const H: u32 = 180;
const SPAN: i64 = 90_000 * 6;
const FRAME: i64 = 90_000 / 30;
const VIEW: (f64, f64) = (320.0, 180.0);

/// The layers' fixtures. The second media's pattern is the first one INVERTED: the
/// ride's mask must be VISIBLE in the composite (found while writing t3529b — two
/// layers on one picture made the mask's crop read the same bytes inside and out, and
/// a twin test on it would hold vacuously).
fn frame_of(inverted: bool) -> Arc<kt_media::VideoFrame> {
    let mut rgba = vec![0u8; (W * H * 4) as usize];
    for y in 0..H {
        for x in 0..W {
            let i = ((y * W + x) * 4) as usize;
            rgba[i] = if inverted { 255 - (x * 4) as u8 } else { (x * 4) as u8 };
            rgba[i + 1] = if inverted { 255 - (y * 7) as u8 } else { (y * 7) as u8 };
            rgba[i + 2] = ((x + y) * 3) as u8;
            rgba[i + 3] = 255;
        }
    }
    Arc::new(kt_media::VideoFrame {
        pts: Tick(0),
        width: W,
        height: H,
        rgba: rgba.into_boxed_slice(),
        has_alpha: false,
        form: kt_media::Form::Rgba8,
    })
}

/// The tracked carrier on lane 0 (a two-point tracker walking ±0.1 of the canvas around
/// the centre over the whole span) and the two consumers: the geometry twin on lane 1,
/// the radial blur on lane 2.
fn scene() -> Project {
    let mut p = Project::new(ProjectSettings {
        fps: 30,
        width: W,
        height: H,
        sample_rate: 48000,
        pitch_engine: Default::default(),
        default_shape: Default::default(),
        conform: Default::default(),
        settings_explicit: false, precision: Default::default(),
    });
    p.media.push(MediaRef::new(MediaId(1), "synth:ramp"));
    let mk = |id: u64, lane: u32| ClipEvent {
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
        kind: ClipKind::Video,
        lane,
        start: Tick(0),
        duration: Tick(SPAN),
        source_in: Tick(0),
        media: MediaId(1),
        gain_db: 0.0,
        reversed: false,
        fx: vec![],
        fx_bypass: vec![],
        fx_auto: vec![],
        opacity: 1.0,
        fx_off: false,
        fx_in: Vec::new(),
    };
    // the tracked carrier
    let mut ev1 = mk(1, 0);
    let mut samples1 = std::collections::BTreeMap::new();
    let mut samples2 = std::collections::BTreeMap::new();
    for f in 0..180i64 {
        let x1 = VIEW.0 / 2.0 + 0.1 * VIEW.0 / 2.0 * (f as f64 / 180.0);
        samples1.insert(Tick(f * FRAME), Sample { x: x1, y: VIEW.1 / 2.0, conf: 96, manual: false });
        samples2.insert(Tick(f * FRAME), Sample { x: x1 + 0.2 * VIEW.0 / 2.0, y: VIEW.1 / 2.0, conf: 96, manual: false });
    }
    ev1.trackers = vec![Tracker {
        id: 1,
        name: "Tracker 1".into(),
        kind: TrackerKind::Points,
        view: VIEW,
        threshold: 60,
        points: vec![
            TrackPoint {
                id: 1,
                name: "Point 1".into(),
                feature: Rect { x: 150.0, y: 80.0, w: 24.0, h: 24.0 },
                search: Rect { x: 110.0, y: 40.0, w: 104.0, h: 104.0 },
                attach: (12.0, 12.0),
                samples: std::sync::Arc::new(SampleTable(samples1)),
            },
            TrackPoint {
                id: 2,
                name: "Point 2".into(),
                feature: Rect { x: 194.0, y: 80.0, w: 24.0, h: 24.0 },
                search: Rect { x: 154.0, y: 40.0, w: 104.0, h: 104.0 },
                attach: (12.0, 12.0),
                samples: std::sync::Arc::new(SampleTable(samples2)),
            },
        ],
        plane: None,
    }];
    p.clips.push(ev1);
    // the geometry consumer: at (0.1, -0.2)
    let mut ev2 = mk(2, 1);
    ev2.geometry.pos_x = 0.1;
    ev2.geometry.pos_y = -0.2;
    p.clips.push(ev2);
    // the effect-centre consumer: radial blur's centred pair
    let mut ev3 = mk(3, 2);
    ev3.fx = vec![FxInstance::plugin("radial_blur").expect("radial_blur is registered")];
    p.clips.push(ev3);
    p.normalize();
    p.validate().unwrap();
    p
}

/// The consumers' resolved values at the TIMELINE moment `t`: the geometry twin's
/// pos_x/pos_y and the blur's centre pair.
fn resolved_at(p: &Project, t: Tick) -> [(f64, f64, &str); 4] {
    let step = FRAME;
    // THE RENDERER'S DOOR: `resolve_reel` → `morph_pass` resolves the links (with the
    // canvas from the settings); `effective_clips`' fast path returns the clips RAW when
    // no morphers/sequences/holds exist (measured: the twin read unresolved rows)
    let out = p.resolve_reel(None, &[]).clips.to_owned();
    let ev2 = out.iter().find(|c| c.id == ClipId(2)).unwrap().clone();
    let ev3 = out.iter().find(|c| c.id == ClipId(3)).unwrap().clone();
    let mat2 = clip_material_at(ev2.source_in, ev2.start, ev2.duration, ev2.reversed, step, t);
    let mat3 = clip_material_at(ev3.source_in, ev3.start, ev3.duration, ev3.reversed, step, t);
    let geo = |param: &str| -> f64 {
        let cur = ev2.geometry_auto.iter().find(|x| x.param == param).expect("the linked row");
        curve_value(&cur.keys, mat2)
    };
    let ctr = |param: &str| -> f64 {
        let cur = ev3.fx_auto[0].iter().find(|x| x.param == param).expect("the linked row");
        curve_value(&cur.keys, mat3)
    };
    [(geo("pos_x"), geo("pos_y"), "geo"), (ctr("center_x"), ctr("center_y"), "ctr"), (0.0, 0.0, ""), (0.0, 0.0, "")]
}

/// The static twin of the scene at the moment `t`: the consumers' values set to what the
/// links resolve there — the composites must be byte for byte equal.
fn static_twin(p: &Project, t: Tick) -> Project {
    let mut twin = p.clone();
    let vals = resolved_at(p, t);
    let geo = twin.clips.edit_where(|c| c.id == ClipId(2)).unwrap();
    geo.geometry.pos_x = vals[0].0;
    geo.geometry.pos_y = vals[0].1;
    let ev3 = twin.clips.edit_where(|c| c.id == ClipId(3)).unwrap();
    ev3.fx[0].set_param("center_x", vals[1].0);
    ev3.fx[0].set_param("center_y", vals[1].1);
    twin
}

fn compose(p: &Project, t: Tick, cache: &kt_cache::BurstCache) -> Vec<u8> {
    let vr = VideoRenderer::new(p);
    let q = kt_media::Quality { width: W, height: H, deep: false };
    for (media, src_pts, q) in vr.layers_at(t, q) {
        cache.insert_video(
            kt_engine::source_id(media),
            Some(q),
            kt_engine::video::video_cache_idx(src_pts),
            frame_of(media.0 == 2),
        );
    }
    let (bytes, _) = kt_gpu::testkit::compose(&vr, cache, t, q);
    bytes
}

#[test]
fn t3523_one_track_drives_the_consumers() {
    if kt_gpu::testkit::no_gpu(kt_plugins_builtin::install) {
        return;
    }
    let p = scene();
    // the gestures apply (the model halves proved their shapes)
    let at = Tick(3 * 90_000);
    let mut m = TimelineModel::new(p.clone());
    let cmds = kt_model::tracker_apply::attach_event(&p, ClipId(1), 1, ClipId(2), at).expect("attach applies");
    m.apply_batch(cmds).expect("the batch applies");
    let cmds = kt_model::tracker_apply::attach_effect_centre(m.project(), ClipId(1), 1, ClipId(3), 0, at).expect("the centre applies");
    m.apply_batch(cmds).expect("the batch applies");
    let p = m.project().clone();

    // the linked composite at a moment is byte for byte the static twin's
    let cache = kt_cache::BurstCache::new(kt_cache::CacheConfig::default());
    for t in [Tick(3 * 90_000), Tick(4 * 90_000 + FRAME), Tick(5 * 90_000)] {
        let linked = compose(&p, t, &cache);
        let twin = static_twin(&p, t);
        let st = compose(&twin, t, &cache);
        assert_eq!(linked, st, "the render follows the links at {:?}", t);
    }
}

#[test]
fn t3524_four_points_pin_and_two_stabilize() {
    if kt_gpu::testkit::no_gpu(kt_plugins_builtin::install) {
        return;
    }
    // the carrier grows two more points (four pin) and a second carrier stabilizes
    let mut p = scene();
    let at = Tick(3 * 90_000);
    let mut ev1 = p.clips.iter().find(|c| c.id == ClipId(1)).unwrap().clone();
    let mut t = ev1.trackers[0].clone();
    for k in 3..=4 {
        let mut samples = std::collections::BTreeMap::new();
        for f in 0..180i64 {
            samples.insert(
                Tick(f * FRAME),
                Sample {
                    x: VIEW.0 / 2.0 + (k as f64 - 2.0) * 20.0,
                    y: VIEW.1 / 2.0 - (k as f64 - 2.0) * 12.0,
                    conf: 96,
                    manual: false,
                },
            );
        }
        t.points.push(TrackPoint {
            id: k as u8,
            name: format!("Point {k}"),
            feature: Rect { x: 150.0, y: 80.0, w: 24.0, h: 24.0 },
            search: Rect { x: 110.0, y: 40.0, w: 104.0, h: 104.0 },
            attach: (12.0, 12.0),
            samples: std::sync::Arc::new(SampleTable(samples)),
        });
    }
    ev1.trackers[0] = t;
    *p.clips.edit_where(|c| c.id == ClipId(1)).unwrap() = ev1;
    // the pinned consumer: a fourth event with a Corner Pin
    let mut ev4 = {
        let mut e = p.clips.iter().find(|c| c.id == ClipId(2)).unwrap().clone();
        e.id = ClipId(4);
        e.lane = 0; // the pinned layer stands over the tracked carrier's lane (a track exists there)
        e.fx = vec![FxInstance::plugin("corner_pin").expect("corner_pin is registered")];
        e
    };
    ev4.geometry.pos_x = 0.0;
    ev4.geometry.pos_y = 0.0;
    p.clips.push(ev4);

    // Corner pin: the fresh slot is added and its rows linked
    let mut m = TimelineModel::new(p.clone());
    let cmds = kt_model::tracker_apply::attach_corner_pin(&p, ClipId(1), 1, ClipId(4), None, at).expect("the pin applies");
    m.apply_batch(cmds).expect("the batch applies");
    let cmds = kt_model::tracker_apply::stabilize(m.project(), ClipId(1), 1, at).expect("stabilize applies");
    m.apply_batch(cmds).expect("the batch applies");
    let p = m.project().clone();

    // the pinned+stabilized composite equals the static twins'
    let cache = kt_cache::BurstCache::new(kt_cache::CacheConfig::default());
    for t in [Tick(3 * 90_000), Tick(4 * 90_000 + FRAME), Tick(5 * 90_000)] {
        // the pinned event's rows resolve to the corners: the static twin reads the same
        // resolution and pins its Corner Pin rows statically
        let mut twin = p.clone();
        let step = FRAME;
        let out = twin.resolve_reel(None, &[]).clips.to_owned();
        let ev4 = out.iter().find(|c| c.id == ClipId(4)).unwrap().clone();
        let mat4 = clip_material_at(ev4.source_in, ev4.start, ev4.duration, ev4.reversed, step, t);
        let mut pin = twin.clips.edit_where(|c| c.id == ClipId(4)).unwrap().clone();
        for row in ["x0", "y0", "x1", "y1", "x2", "y2", "x3", "y3"] {
            if let Some(cur) = ev4.fx_auto.last().and_then(|rows| rows.iter().find(|x| x.param == row)) {
                let v = curve_value(&cur.keys, mat4);
                pin.fx.last_mut().unwrap().set_param(row, v);
                pin.fx_auto.last_mut().unwrap().retain(|x| x.param != row);
            }
        }
        *twin.clips.edit_where(|c| c.id == ClipId(4)).unwrap() = pin;
        // the stabilized event: its geometry rows resolve to the inverse corrections
        let ev1 = out.iter().find(|c| c.id == ClipId(1)).unwrap().clone();
        let mat1 = clip_material_at(ev1.source_in, ev1.start, ev1.duration, ev1.reversed, step, t);
        let mut st = twin.clips.edit_where(|c| c.id == ClipId(1)).unwrap().clone();
        for row in ["pos_x", "pos_y", "rot", "zoom"] {
            if let Some(cur) = ev1.geometry_auto.iter().find(|x| x.param == row) {
                let v = curve_value(&cur.keys, mat1);
                match row {
                    "pos_x" => st.geometry.pos_x = v,
                    "pos_y" => st.geometry.pos_y = v,
                    "rot" => st.geometry.rot = v,
                    _ => st.geometry.zoom = v,
                }
                st.geometry_auto.retain(|x| x.param != row);
            }
        }
        *twin.clips.edit_where(|c| c.id == ClipId(1)).unwrap() = st;
        let linked = compose(&p, t, &cache);
        let stc = compose(&twin, t, &cache);
        assert_eq!(linked, stc, "the pin and the stabilize follow the links at {:?}", t);
    }
}

// ---- 3.2: the mask rides the plane; the wand's seed rides the point ----------

/// The plane tracker's carrier (the t3528 plane: a pure translate path over 120 frames).
/// The masked event reads its OWN media (the inverted pattern) and stands on the LOWER
/// lane number — the one the composite draws OVER the carrier (masks.rs's two_layers):
/// a ride must be VISIBLE in the composite, and a masked layer under an opaque one
/// makes every mask's crop read the same bytes inside and out.
fn plane_scene() -> Project {
    let mut p = scene();
    p.media.push(MediaRef::new(MediaId(2), "synth:ramp2"));
    let mut ev1 = p.clips.iter().find(|c| c.id == ClipId(1)).unwrap().clone();
    ev1.lane = 1;
    let mut samples = std::collections::BTreeMap::new();
    for f in 0..180i64 {
        samples.insert(Tick(f * FRAME), PlaneSample {
            h: [1.0, 0.0, 40.0 + f as f64 * 0.5, 0.0, 1.0, 30.0, 0.0, 0.0],
            conf: 95,
            manual: false,
        });
    }
    ev1.trackers[0].kind = TrackerKind::Plane;
    ev1.trackers[0].points = Vec::new();
    ev1.trackers[0].plane = Some(Plane {
        quad: [(40.0, 40.0), (136.0, 40.0), (136.0, 136.0), (40.0, 136.0)],
        ref_frame: 0,
        ignore: None,
        samples: std::sync::Arc::new(PlaneTable(samples)),
    });
    *p.clips.edit_where(|c| c.id == ClipId(1)).unwrap() = ev1;
    // the mask on the second event (the picture's own masks), a rectangle riding
    let mut ev2 = p.clips.iter().find(|c| c.id == ClipId(2)).unwrap().clone();
    ev2.lane = 0;
    ev2.media = MediaId(2);
    ev2.masks.picture.push(Mask::new(
        1,
        "Ride".to_string(),
        MaskShape::Rect { cx: 0.25, cy: 0.25, w: 0.25, h: 0.25, rot: 0.0, round: 0.0 },
    ));
    *p.clips.edit_where(|c| c.id == ClipId(2)).unwrap() = ev2;
    p
}

/// t3529's carry half — the plane applied to a mask: the mask's points carried by the
/// plane's motion since the ride's tick (the delta homography in canvas px), over the
/// mask's own curves.
#[test]
fn t3529_carry_the_mask_by_the_plane() {
    if kt_gpu::testkit::no_gpu(kt_plugins_builtin::install) {
        return;
    }
    let p = plane_scene();
    let at = Tick(3 * 90_000);
    let mut m = TimelineModel::new(p.clone());
    let cmds = kt_model::tracker_apply::attach_mask(m.project(), ClipId(1), 1, ClipId(2), 1, at).expect("the ride applies");
    m.apply_batch(cmds).expect("the batch applies");
    let p = m.project().clone();

    // the mask's carried centre at a moment: the plane's motion since ref (a pure
    // translate) shifts the centre by the same delta as the quad's corners
    let step = FRAME;
    // the asserted moments stay INSIDE the samples' coverage (the last sample stands at
    // the span's last frame grid point; the end boundary itself is the next frame)
    for t in [Tick(4 * 90_000), Tick(5 * 90_000)] {
        let out = p.resolve_reel(None, &[]).clips.to_owned();
        let ev2 = out.iter().find(|c| c.id == ClipId(2)).unwrap().clone();
        let mat2 = clip_material_at(ev2.source_in, ev2.start, ev2.duration, ev2.reversed, step, t);
        let carried = ev2
            .masks
            .picture
            .iter()
            .map(|mask| match &mask.attached {
                Some(a) => {
                    let carrier = out.iter().find(|c| c.id == a.event).unwrap().clone();
                    let tracker = &carrier.trackers[0];
                    let basis = kt_model::mask_carry::basis_at(&carrier, tracker, a.ref_tick, VIEW).expect("the basis");
                    let mat_t = kt_model::mask_carry::Carry {
                        mask_id: mask.id,
                        carrier: carrier.clone(),
                        tracker: tracker.clone(),
                        ref_tick: a.ref_tick,
                        basis: basis.clone(),
                        step,
                        canvas: VIEW,
                        masked_source_in: ev2.source_in,
                        masked_start: ev2.start,
                        masked_duration: ev2.duration,
                        masked_reversed: ev2.reversed,
                    }
                    .tracker_mat(mat2);
                    let motion = kt_model::mask_carry::motion_at(&carrier, tracker, &basis, mat_t, VIEW)
                        .expect("the motion at the tick");
                    (mask.id, kt_model::mask_carry::carried(mask, &motion, VIEW))
                }
                None => (mask.id, mask.clone()),
            })
            .collect::<Vec<_>>();
        let (_, carried_mask) = &carried[0];
        let MaskShape::Rect { cx, cy, .. } = &carried_mask.shape else { panic!("the rect") };
        // the plane's motion since ref: the translate walks (0.5, 0) px a frame; the
        // mask's centre in normalized space carries the same px
        let walked_px = 0.5 * ((t.0 - at.0) as f64 / FRAME as f64);
        let want_cx = 0.25 + walked_px / VIEW.0;
        assert!(
            (cx - want_cx).abs() < 0.5 / VIEW.0,
            "the mask's centre carries the plane's translate: {cx} vs {want_cx}"
        );
        assert!((cy - 0.25).abs() < 0.5 / VIEW.1, "the y carries nothing: {cy}");
    }
}

/// t4905's engine half — the wand's seed rides the tracked point by a link on its rows.
#[test]
fn t4905_the_seed_rides_the_point() {
    if kt_gpu::testkit::no_gpu(kt_plugins_builtin::install) {
        return;
    }
    let mut p = scene();
    // the wand with a seed on the second event
    let mut ev2 = p.clips.iter().find(|c| c.id == ClipId(2)).unwrap().clone();
    ev2.geometry.pos_x = 0.0;
    ev2.geometry.pos_y = 0.0;
    ev2.masks.picture.push(Mask {
        id: 1,
        name: "Wand".to_string(),
        shape: MaskShape::Wand {
            seeds: vec![Seed { id: 1, x: 0.4, y: 0.3, sub: false, follow: false }],
            tol: 12.0,
            range: false,
            space: WandSpace::Rgb,
            fill: true,
        },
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
    let at = Tick(3 * 90_000);
    let mut m = TimelineModel::new(p.clone());
    let cmds = kt_model::tracker_apply::attach_seed(m.project(), ClipId(1), 1, ClipId(2), 1, 1, at).expect("the seed links");
    m.apply_batch(cmds).expect("the batch applies");
    let p = m.project().clone();

    // the seed's rows resolve through the render's own door: the seed's x follows the
    // point's canvas x mapped into the 0..1 fractions
    let cache = kt_cache::BurstCache::new(kt_cache::CacheConfig::default());
    // the point's canvas x at the apply frame — the keep-where's anchor
    let p1_at_apply = {
        let out = p.resolve_reel(None, &[]).clips.to_owned();
        let ev1 = out.iter().find(|c| c.id == ClipId(1)).unwrap();
        let mat1 = clip_material_at(ev1.source_in, ev1.start, ev1.duration, ev1.reversed, FRAME, at);
        let canvas = kt_model::Canvas { size: VIEW, rule: ConformRule::Fit };
        ev1.trackers[0].channel_on(ev1, "p1.x", mat1, canvas).expect("the channel at the apply")
    };
    for t in [Tick(3 * 90_000), Tick(4 * 90_000 + FRAME)] {
        let step = FRAME;
        let out = p.resolve_reel(None, &[]).clips.to_owned();
        let ev2 = out.iter().find(|c| c.id == ClipId(2)).unwrap().clone();
        let mat2 = clip_material_at(ev2.source_in, ev2.start, ev2.duration, ev2.reversed, step, t);
        let canvas = kt_model::Canvas { size: VIEW, rule: ConformRule::Fit };
        let mask = &ev2.masks.picture[0];
        let MaskShape::Wand { .. } = &mask.shape else { panic!("the wand") };
        let sx = mask
            .auto
            .iter()
            .find(|x| x.param == "s1.x")
            .map(|cur| curve_value(&cur.keys, mat2))
            .expect("the seed's x row resolves");
        let p1x = {
            let ev1 = out.iter().find(|c| c.id == ClipId(1)).unwrap();
            let mat1 = clip_material_at(ev1.source_in, ev1.start, ev1.duration, ev1.reversed, step, t);
            ev1.trackers[0].channel_on(ev1, "p1.x", mat1, canvas).expect("the channel")
        };
        // the keep-where mapping the gesture wrote: seed = p1.x * 0.5 + (seed0 − p1(at) * 0.5)
        // — the seed stands where it stood at the apply frame and follows the point's
        // canvas x at half scale into its own 0..1 space
        let want = 0.4 + 0.5 * (p1x - p1_at_apply);
        assert!(
            (sx - want).abs() < 1e-6,
            "the seed's x follows the point by the keep-where mapping: {sx} vs {want}"
        );
        assert!((0.0..=1.0).contains(&sx), "the seed's x stays a fraction: {sx}");
        // the composite changes as the seed's mask boundary walks — the render answers
        let linked = compose(&p, t, &cache);
        assert!(!linked.is_empty(), "the render composes with the riding seed");
    }
}

/// The static twin of a riding scene at the timeline moment `t` (t191's pattern): the
/// ride detached and the mask set to the form the ride hands the render at the SHOWN
/// moment — carried by the plane's motion at the CARRIER's material at the same
/// timeline moment, through the exact doors (`clip_material_at` both ways).
fn ride_twin(p: &Project, t: Tick, step: i64) -> Project {
    let mut twin = p.clone();
    let out = p.resolve_reel(None, &[]).clips.to_owned();
    let ev2 = out.iter().find(|c| c.id == ClipId(2)).unwrap().clone();
    let a = ev2.masks.picture[0].attached.expect("the ride");
    let carrier = out.iter().find(|c| c.id == a.event).unwrap().clone();
    let tracker = carrier.trackers.first().unwrap().clone();
    let basis = kt_model::mask_carry::basis_at(&carrier, &tracker, a.ref_tick, VIEW).expect("the basis");
    // the carrier's material at the shown timeline moment: the ride anchors to the
    // TIMELINE, so this is the motion the shown frame carries
    let mat1 = clip_material_at(carrier.source_in, carrier.start, carrier.duration, carrier.reversed, step, t);
    let motion = kt_model::mask_carry::motion_at(&carrier, &tracker, &basis, mat1, VIEW).expect("the motion");
    let masks = &mut twin.clips.edit_where(|c| c.id == ClipId(2)).unwrap().masks;
    for m in masks.picture.iter_mut() {
        if m.attached.take().is_some() {
            *m = kt_model::mask_carry::carried(m, &motion, VIEW);
        }
    }
    twin
}

/// t3529's ride leg through the RENDER, with the events' reversal named (found-defects
/// 1501): the ride anchors to the TIMELINE — a REVERSED masked event's shown frame
/// still carries the plane's motion of the moment it is shown, and a REVERSED carrier
/// carries its mirror material's motion; the composite is byte for byte the static
/// twin's, where the twin reads the doors directly.
#[test]
fn t3529b_the_ride_follows_the_timeline_through_reversed_events() {
    if kt_gpu::testkit::no_gpu(kt_plugins_builtin::install) {
        return;
    }
    let cache = kt_cache::BurstCache::new(kt_cache::CacheConfig::default());
    let apply_ride = |p: &Project| -> Project {
        let mut m = TimelineModel::new(p.clone());
        let cmds =
            kt_model::tracker_apply::attach_mask(m.project(), ClipId(1), 1, ClipId(2), 1, Tick(3 * 90_000)).expect("the ride applies");
        m.apply_batch(cmds).expect("the batch applies");
        m.project().clone()
    };
    // the masked event reversed: its material runs the mirror, the ride follows the
    // timeline all the same
    {
        let mut p = plane_scene();
        let mut ev2 = p.clips.iter().find(|c| c.id == ClipId(2)).unwrap().clone();
        ev2.reversed = true;
        *p.clips.edit_where(|c| c.id == ClipId(2)).unwrap() = ev2;
        let p = apply_ride(&p);
        for t in [Tick(4 * 90_000), Tick(5 * 90_000)] {
            let linked = compose(&p, t, &cache);
            let twin = ride_twin(&p, t, FRAME);
            let st = compose(&twin, t, &cache);
            assert_eq!(linked, st, "the reversed masked event's ride follows the timeline at {:?}", t);
            // the ride's mask must SHOW: the same scene without it composes other bytes
            let mut bare = p.clone();
            bare.clips.edit_where(|c| c.id == ClipId(2)).unwrap().masks.picture.clear();
            assert_ne!(compose(&bare, t, &cache), linked, "the ride's mask shows in the composite at {:?}", t);
        }
    }
    // the carrier reversed: the plane's material is the mirror's, the ride reads it
    // through the same door
    {
        let mut p = plane_scene();
        let mut ev1 = p.clips.iter().find(|c| c.id == ClipId(1)).unwrap().clone();
        ev1.reversed = true;
        *p.clips.edit_where(|c| c.id == ClipId(1)).unwrap() = ev1;
        let p = apply_ride(&p);
        for t in [Tick(4 * 90_000), Tick(5 * 90_000)] {
            let linked = compose(&p, t, &cache);
            let twin = ride_twin(&p, t, FRAME);
            let st = compose(&twin, t, &cache);
            assert_eq!(linked, st, "the reversed carrier's ride reads the mirror material at {:?}", t);
            // the ride's mask must SHOW: the same scene without it composes other bytes
            let mut bare = p.clone();
            bare.clips.edit_where(|c| c.id == ClipId(2)).unwrap().masks.picture.clear();
            assert_ne!(compose(&bare, t, &cache), linked, "the ride's mask shows in the composite at {:?}", t);
        }
    }
}
