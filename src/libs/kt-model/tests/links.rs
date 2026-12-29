//! Tests 702-704 (R.61): a link — a value drives another property.
//!
//! Owner’s decision: ANY event of the project can be addressed. A constraint derived from the
//! invariants: a link does not cross the reel boundary — outward, because the reel would stop being
//! self-sufficient and the law E would break; inward, because public parameters of the composition
//! already exist for that.

use kt_model::*;
use kt_time::Tick;

/// The tests that never read a tracker's canvas channels stand on a synthetic one.
const CANVAS: kt_model::Canvas = kt_model::Canvas { size: (640.0, 360.0), rule: kt_model::ConformRule::Fit };

const SEC: i64 = 90_000;
const FRAME: i64 = SEC / 30;

fn clip(id: u64, start: i64, dur: i64, src_in: i64) -> ClipEvent {
    ClipEvent {
        role: None, holds: Vec::new(),
        trackers: Vec::new(),
        id: ClipId(id),
        link_group: None,
        kind: ClipKind::Video,
        lane: 0,
        start: Tick(start),
        duration: Tick(dur),
        source_in: Tick(src_in),
        media: MediaId(1),
        gain_db: 0.0,
        reversed: false,
        fx: vec![FxInstance::plugin_with("blur", &[8.0, 0.0]).unwrap()],
        fx_bypass: vec![false],
        fx_auto: vec![Vec::new()],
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

fn base() -> Project {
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
    p
}

/// a leading curve: linearly from `a` to `b` through the material
fn driver(param: &str, a: f64, b: f64, from: i64, to: i64) -> ParamCurve {
    ParamCurve {
        param: param.into(),
        keys: vec![
            AutoKey::shaped(Tick(from), a, SegShape::Linear),
            AutoKey::shaped(Tick(to), b, SegShape::Linear),
        ],
        source: CurveSource::Keys,
    }
}

#[test]
fn t702_a_link_reads_inside_the_event_and_across_events() {
    kt_plugins_builtin::install();
    let mut p = base();
    // the leading event: the radius goes 0 → 30 along its own material
    let mut lead = clip(1, 0, 3 * SEC, 0);
    lead.fx_auto[0].push(driver("radius", 0.0, 30.0, 0, 3 * SEC));
    // the led event stands LATER and with a different entry point: they have no common
    // material time, the denominator is the TIMELINE
    let follow = clip(2, 5 * SEC, 2 * SEC, 7 * SEC);
    p.clips.push(lead.clone());
    p.clips.push(follow.clone());

    let me = LinkCtx::of(&follow, FRAME, CANVAS);
    let path = LinkPath::parse("1/fx0/radius").expect("address parses");

    // the middle of the led event = 6 s of the timeline; for the leader that is 6 s of its material,
    // i.e. just past its end (3 s) → the edge value
    let at_mid = kt_model::clip_material_at(
        follow.source_in,
        follow.start,
        follow.duration,
        follow.reversed,
        FRAME,
        Tick(6 * SEC),
    );
    let v = read_link(&p, &me, &path, at_mid, None).expect("link reads");
    assert!((v - 30.0).abs() < 1e-9, "past the source body the edge value is taken: {v}");

    // and if the led event stands INSIDE the leader, the values match on the timeline
    let inside = clip(3, SEC, SEC, 0);
    let me2 = LinkCtx::of(&inside, FRAME, CANVAS);
    let mut q = base();
    q.clips.push(lead.clone());
    q.clips.push(inside.clone());
    let at = kt_model::clip_material_at(
        inside.source_in,
        inside.start,
        inside.duration,
        inside.reversed,
        FRAME,
        Tick(3 * SEC / 2),
    );
    let got = read_link(&q, &me2, &path, at, None).expect("link reads");
    let want = kt_model::curve_value(&lead.fx_auto[0][0].keys, Tick(3 * SEC / 2));
    assert!((got - want).abs() < 1e-9, "between events the denominator is not timeline: {got} vs {want}");

    // --- INSIDE one event no conversion is needed: the domain is common ----------
    let mut solo = clip(4, 2 * SEC, 2 * SEC, SEC);
    solo.fx = vec![FxInstance::plugin_with("blur", &[8.0, 0.0]).unwrap(), FxInstance::gain(0.0)];
    solo.fx_bypass = vec![false, false];
    solo.fx_auto = vec![vec![driver("radius", 4.0, 12.0, SEC, 3 * SEC)], Vec::new()];
    let mut r = base();
    r.clips.push(solo.clone());
    let me3 = LinkCtx::of(&solo, FRAME, CANVAS);
    let own = LinkPath::parse("self/fx0/radius").expect("own address");
    assert_eq!(own.clip, None, "“self” does not require knowing its own number");
    let at = Tick(2 * SEC);
    let got = read_link(&r, &me3, &own, at, None).expect("own link reads");
    let want = kt_model::curve_value(&solo.fx_auto[0][0].keys, at);
    assert!((got - want).abs() < 1e-9, "inside an event the conversion is superfluous: {got} vs {want}");

    // --- REVERSE and TRIM of the leader are accounted for by the same pair of functions ---
    let mut rev = lead.clone();
    rev.reversed = true;
    let mut t = base();
    t.clips.push(rev);
    t.clips.push(inside);
    let mirrored = read_link(&t, &me2, &path, at, None).expect("reads");
    assert!(mirrored.is_finite(), "a mirrored source does not read at all");

    // a round address: text → parse → text
    for txt in ["1/fx0/radius", "self/gen/size", "12/clip/opacity", "3/fx7/amount", "4/geometry/zoom"] {
        let pp = LinkPath::parse(txt).unwrap_or_else(|| panic!("{txt} did not parse"));
        assert_eq!(pp.to_text(), txt, "address did not survive a round trip");
    }
    for bad in ["", "1/fx0", "1/fx0/a/b", "1/wat/x", "x/fx0/a"] {
        assert!(LinkPath::parse(bad).is_none(), "{bad:?} parsed as an address");
    }
}

#[test]
fn t702b_a_link_never_crosses_the_reel_boundary() {
    kt_plugins_builtin::install();
    let mut p = base();
    let mut seq = Sequence::new(MediaId(100), "Reel");
    let mut inner = clip(10, 0, 2 * SEC, 0);
    // an event INSIDE a reel tries to behave as an event of the ROOT
    inner.fx_auto[0].push(ParamCurve {
        param: "radius".into(),
        keys: Vec::new(),
        source: CurveSource::Link { path: "1/fx0/radius".into(), expr: None, stops: Vec::new() },
    });
    seq.clips.push(inner);
    seq.ensure_tracks(LaneKind::Video, 1);
    p.sequences.push(seq);
    p.media.push(MediaRef::new(MediaId(2), "synth:2"));
    let mut root = clip(1, 0, 3 * SEC, 0);
    root.fx_auto[0].push(driver("radius", 0.0, 30.0, 0, 3 * SEC));
    p.clips.push(root);

    let err = p.validate().expect_err("a link across a reel boundary must be a rejection");
    let text = err.to_string();
    assert!(
        text.contains("outside its reel") || text.contains("self-contained"),
        "the rejection does not explain why it is not allowed: {text}"
    );
    assert!(
        text.contains("composition parameter") || text.contains("publish"),
        "the rejection does not name the legal way (public parameters): {text}"
    );

    // and a link INSIDE a reel is legitimate
    let mut q = base();
    let mut seq = Sequence::new(MediaId(100), "Reel");
    let mut lead = clip(10, 0, 3 * SEC, 0);
    lead.fx_auto[0].push(driver("radius", 0.0, 30.0, 0, 3 * SEC));
    let mut follow = clip(11, 0, 3 * SEC, 0);
    follow.lane = 0;
    follow.fx_auto[0].push(ParamCurve {
        param: "radius_y".into(),
        keys: Vec::new(),
        source: CurveSource::Link {
            path: "10/fx0/radius".into(),
            expr: Some("src / 2".into()),
            stops: Vec::new(),
        },
    });
    seq.clips.push(lead);
    seq.clips.push(follow);
    seq.ensure_tracks(LaneKind::Video, 1);
    q.sequences.push(seq);
    q.media.push(MediaRef::new(MediaId(2), "synth:2"));
    q.validate().expect("a link within one reel is legal");
}

#[test]
fn t703_cycles_are_refused_with_the_path() {
    kt_plugins_builtin::install();
    let link = |to: &str| ParamCurve {
        param: "radius".into(),
        keys: Vec::new(),
        source: CurveSource::Link { path: to.into(), expr: None, stops: Vec::new() },
    };

    // --- a pair leading each other and read by NOBODY ----------------------
    let mut p = base();
    let mut a = clip(1, 0, SEC, 0);
    let mut b = clip(2, 0, SEC, 0);
    a.fx_auto[0].push(link("2/fx0/radius"));
    b.fx_auto[0].push(link("1/fx0/radius"));
    p.clips.push(a);
    p.clips.push(b);
    let err = p.validate().expect_err("a pair in a cycle must be a rejection");
    let text = err.to_string();
    assert!(text.contains("->"), "cycle path was not printed: {text}");
    assert!(text.contains("circle") || text.contains("drive"), "{text}");

    // --- a triple through different events ----------------------------------
    let mut q = base();
    let mut a = clip(1, 0, SEC, 0);
    let mut b = clip(2, 0, SEC, 0);
    let mut c = clip(3, 0, SEC, 0);
    a.fx_auto[0].push(link("2/fx0/radius"));
    b.fx_auto[0].push(link("3/fx0/radius"));
    c.fx_auto[0].push(link("1/fx0/radius"));
    q.clips.push(a);
    q.clips.push(b);
    q.clips.push(c);
    assert!(q.validate().is_err(), "a cycle of length three passed");

    // --- a property leading ITSELF ------------------------------------------
    let mut r = base();
    let mut a = clip(1, 0, SEC, 0);
    a.fx_auto[0].push(link("1/fx0/radius"));
    r.clips.push(a);
    assert!(r.validate().is_err(), "self-reference passed");
    let mut r2 = base();
    let mut a2 = clip(1, 0, SEC, 0);
    a2.fx_auto[0].push(link("self/fx0/radius"));
    r2.clips.push(a2);
    assert!(r2.validate().is_err(), "self-reference via “self” passed");

    // --- a CHAIN without a cycle is legitimate ------------------------------
    let mut s = base();
    let mut a = clip(1, 0, SEC, 0);
    let mut b = clip(2, 0, SEC, 0);
    let mut c = clip(3, 0, SEC, 0);
    a.fx_auto[0].push(driver("radius", 0.0, 10.0, 0, SEC));
    b.fx_auto[0].push(link("1/fx0/radius"));
    c.fx_auto[0].push(link("2/fx0/radius"));
    s.clips.push(a);
    s.clips.push(b);
    s.clips.push(c);
    s.validate().expect("chain A → B → C without a cycle is legal");

    // --- a project WITHOUT links is valid as before -------------------------
    let mut plain = base();
    plain.clips.push(clip(1, 0, SEC, 0));
    plain.validate().expect("a project without links is valid");
}

#[test]
fn t704_non_numeric_targets_follow_thresholds_and_snapshots() {
    kt_plugins_builtin::install();
    let snap = |at: f64, v: ParamValue| LinkStop { at, value: v };
    let stops = vec![
        snap(0.0, ParamValue::Text("bottom".into())),
        snap(10.0, ParamValue::Text("middle".into())),
        snap(20.0, ParamValue::Text("top".into())),
    ];

    // between the marks the PREVIOUS snapshot holds:
    // the halves between the variants do not exist
    let text = |v: f64| match stop_value(&stops, v) {
        Some(ParamValue::Text(s)) => s.clone(),
        other => panic!("not text: {other:?}"),
    };
    assert_eq!(text(0.0), "bottom", "at the mark itself its own snapshot applies");
    assert_eq!(text(9.99), "bottom", "between marks the previous one holds");
    assert_eq!(text(10.0), "middle");
    assert_eq!(text(19.0), "middle");
    assert_eq!(text(20.0), "top");
    assert_eq!(text(1e9), "top", "above the last — the last");
    assert_eq!(text(-5.0), "bottom", "below the first — the FIRST snapshot, not empty");

    // a flag — the same mechanism with two marks, without jitter on equality
    let flag = vec![snap(0.0, ParamValue::Flag(false)), snap(0.5, ParamValue::Flag(true))];
    let on = |v: f64| matches!(stop_value(&flag, v), Some(ParamValue::Flag(true)));
    assert!(!on(0.49));
    assert!(on(0.5), "at the threshold itself the switch has already happened");
    assert!(on(0.51));
    // equality is treated to ONE side and does not jitter
    for _ in 0..8 {
        assert!(on(0.5), "the threshold jitters at equality");
    }

    // an empty set of marks is “nothing to substitute”, not a panic
    assert!(stop_value(&[], 1.0).is_none());

    // the marks travel to the file together with the link
    let src = CurveSource::Link { path: "1/gen/text".into(), expr: None, stops: stops.clone() };
    let j = serde_json::to_string(&src).expect("is serialized");
    let back: CurveSource = serde_json::from_str(&j).expect("reads");
    assert_eq!(back, src, "snapshots did not survive a round trip");
    // and a link WITHOUT snapshots does not write them to the file
    let bare = CurveSource::Link { path: "1/fx0/radius".into(), expr: None, stops: Vec::new() };
    let j = serde_json::to_string(&bare).expect("is serialized");
    assert!(!j.contains("stops"), "empty snapshots leaked into the file: {j}");
}

/// Test 705 (R.61): the resolution of derived sources costs ZERO when there are none, and
/// does not burden the neighbours
/// when there are.
///
/// Owner’s requirement: “if the project is simple without tricks, it must not lag at all,
/// since plugins/curves are not applied”. For sound this rule has been fulfilled from the very
/// start; here it is checked by a test, not by a promise.
#[test]
fn t705_derived_sources_cost_nothing_when_unused() {
    kt_plugins_builtin::install();
    // --- NO derived sources — the reel BORROWS -----------------------------------
    let mut plain = Vec::new();
    for i in 1..=8 {
        let mut c = clip(i, (i as i64 - 1) * SEC, SEC, 0);
        c.fx_auto[0].push(driver("radius", 1.0, 9.0, 0, SEC));
        plain.push(c);
    }
    let plain: shared::Events<ClipEvent> = plain.into();
    let got = resolve_derived(&plain, FRAME, CANVAS, None);
    assert!(
        matches!(got, std::borrow::Cow::Borrowed(_)),
        "a reel without links and formulas was copied — there must be no graph at all"
    );
    assert_eq!(*got, plain, "the borrowed reel changed");

    // --- ONE link among many: neighbours byte-for-byte as before -----------------
    let mut mixed = plain.clone();
    mixed[7].fx_auto[0].push(ParamCurve {
        param: "radius_y".into(),
        keys: Vec::new(),
        source: CurveSource::Link {
            path: "1/fx0/radius".into(),
            expr: Some("src * 2".into()),
            stops: Vec::new(),
        },
    });
    let out = resolve_derived(&mixed, FRAME, CANVAS, None);
    assert!(matches!(out, std::borrow::Cow::Owned(_)), "the link did not resolve at all");
    for i in 0..7 {
        assert_eq!(
            out[i], plain[i],
            "event {i} changed due to a link on a NEIGHBOR — the price drifted along the edit"
        );
    }

    // --- the link resolved into ordinary keys -----------------------------------
    let done = &out[7].fx_auto[0][1];
    assert!(done.source.is_keys(), "source remained raw: {:?}", done.source);
    assert!(!done.keys.is_empty(), "no keyframes after resolution");
    assert!(
        done.keys.iter().all(|k| k.shape == SegShape::Linear),
        "a derived curve must be piecewise linear: it is sampled"
    );
    // and the values are exactly twice the leader
    let lead = &plain[0].fx_auto[0][0];
    for k in &done.keys {
        let tl = kt_model::clip_timeline_at(
            plain[7].source_in,
            plain[7].start,
            plain[7].duration,
            false,
            FRAME,
            k.t,
        );
        let tl = Tick(tl.0.clamp(plain[0].start.0, plain[0].start.0 + plain[0].duration.0));
        let mat = kt_model::clip_material_at(
            plain[0].source_in,
            plain[0].start,
            plain[0].duration,
            false,
            FRAME,
            tl,
        );
        let want = kt_model::curve_value(&lead.keys, mat) * 2.0;
        assert!((k.v - want).abs() < 1e-9, "the recalculation expression was not applied: {} vs {want}", k.v);
    }

    // --- a CHAIN A → B → C is resolved entirely -----------------------------------
    let mut chain = vec![clip(1, 0, SEC, 0), clip(2, 0, SEC, 0), clip(3, 0, SEC, 0)];
    chain[0].fx_auto[0].push(driver("radius", 2.0, 2.0, 0, SEC));
    chain[1].fx_auto[0].push(ParamCurve {
        param: "radius".into(),
        keys: Vec::new(),
        source: CurveSource::Link {
            path: "1/fx0/radius".into(),
            expr: Some("src + 1".into()),
            stops: Vec::new(),
        },
    });
    chain[2].fx_auto[0].push(ParamCurve {
        param: "radius".into(),
        keys: Vec::new(),
        source: CurveSource::Link {
            path: "2/fx0/radius".into(),
            expr: Some("src + 1".into()),
            stops: Vec::new(),
        },
    });
    let chain: shared::Events<ClipEvent> = chain.into();
    let out = resolve_derived(&chain, FRAME, CANVAS, None);
    for (i, want) in [(1usize, 3.0), (2usize, 4.0)] {
        let c = &out[i].fx_auto[0][0];
        assert!(c.source.is_keys(), "link {i} of the chain remained raw");
        let v = c.keys[0].v;
        assert!(
            (v - want).abs() < 1e-9,
            "link {i} resolved before its leader: {v}, expected {want} (order is not topological)"
        );
    }
}

/// Test 707 (R.61): a formula — a source of a value, a curve without keys.
///
/// Owner: “the possibility of setting an automation curve by typing a formula
/// (without clicking the mouse)”. It is resolved by the same code as a link: the difference is
/// only that it has no address, but has a time.
#[test]
fn t707_a_formula_is_a_curve_without_keys() {
    kt_plugins_builtin::install();
    let formula = |expr: &str| ParamCurve {
        param: "radius".into(),
        keys: Vec::new(),
        source: CurveSource::Formula { expr: expr.into() },
    };

    // --- a formula FROM TIME ------------------------------------------------------
    let mut c = clip(1, 0, 2 * SEC, 0);
    c.fx_auto[0].push(formula("t * 10"));
    let only = vec![c.clone()];
    let only: shared::Events<ClipEvent> = only.into();
    let out = resolve_derived(&only, FRAME, CANVAS, None);
    let got = &out[0].fx_auto[0][0];
    assert!(got.source.is_keys(), "formula did not resolve: {:?}", got.source);
    assert!(got.keys.len() > 30, "the frame grid gave too few points: {}", got.keys.len());
    // an independent oracle: t in SECONDS from the start of the event’s material
    for k in &got.keys {
        let t_s = (k.t.0 - c.source_in.0) as f64 / 90_000.0;
        assert!(
            (k.v - t_s * 10.0).abs() < 1e-9,
            "formula evaluated wrongly: at {:?} gave {}, expected {}",
            k.t,
            k.v,
            t_s * 10.0
        );
    }

    // --- a formula READING another property goes by the same address ------
    let mut lead = clip(1, 0, 2 * SEC, 0);
    lead.fx_auto[0].push(driver("radius", 4.0, 4.0, 0, 2 * SEC));
    let mut follow = clip(2, 0, 2 * SEC, 0);
    follow.fx_auto[0].push(ParamCurve {
        param: "radius_y".into(),
        keys: Vec::new(),
        source: CurveSource::Link {
            path: "1/fx0/radius".into(),
            expr: Some("src * src".into()),
            stops: Vec::new(),
        },
    });
    let pair = vec![lead, follow];
    let pair: shared::Events<ClipEvent> = pair.into();
    let out = resolve_derived(&pair, FRAME, CANVAS, None);
    let sq = &out[1].fx_auto[0][0];
    assert!(sq.source.is_keys(), "link with an expression did not resolve");
    assert!(
        (sq.keys[0].v - 16.0).abs() < 1e-9,
        "expression over the leader was not applied: {}",
        sq.keys[0].v
    );

    // --- a formula on SPEED has the same rule as a non-straight shape --
    let mut p = base();
    let mut rate = clip(1, 0, SEC, 0);
    rate.fx = vec![FxInstance::slowed_reverb(1.0, 0.0, 85.0)];
    rate.fx_bypass = vec![false];
    rate.fx_auto = vec![vec![formula("1 + t")]];
    rate.fx_auto[0][0].param = "rate".into();
    p.clips.push(rate);
    // a formula is legitimate in itself; after resolution the keys are STRAIGHT, and therefore
    // the speed rule is not violated —
    // the sampled curve is piecewise-linear by construction
    let out = resolve_derived(&p.clips, FRAME, CANVAS, None);
    assert!(
        out[0].fx_auto[0][0].keys.iter().all(|k| k.shape == SegShape::Linear),
        "a resolved formula on speed must be piecewise linear"
    );
    assert!(
        kt_model::check_fx_auto(ClipId(1), &out[0].fx_auto).is_ok(),
        "a resolved formula on speed was rejected"
    );
}

fn mask_curve(c: &mut ClipEvent, cur: ParamCurve) {
    let mut m = Mask::new(1, "m", MaskShape::Rect { cx: 0.5, cy: 0.5, w: 0.4, h: 0.3, rot: 0.0, round: 0.0 });
    m.auto = vec![cur];
    c.masks.picture.push(m);
}

/// Test t3258 (found-defects 838; capability `automation`): a formula and a link on a row of the leading
/// Geometry node lead it. They were stored as any curve's and never resolved: the row played its keys.
/// The reel's boundary is checked as an effect's; a file that holds such a curve with no leader (nothing
/// refused it) opens, its keys play.
#[test]
fn t3258_a_geometry_row_follows_its_formula_and_its_link() {
    kt_plugins_builtin::install();
    let mut p = base();
    let mut lead = clip(1, 0, 3 * SEC, 0);
    lead.fx_auto[0].push(driver("radius", 0.0, 30.0, 0, 3 * SEC));
    let mut c = clip(2, 0, 3 * SEC, 0);
    c.lane = 1;
    let src = |source: CurveSource| ParamCurve { source, ..driver("x", 0.0, 0.1, 0, 3 * SEC) };
    let (mut f, mut l) = (src(CurveSource::Formula { expr: "k + 0.5".into() }), src(CurveSource::Link { path: "1/fx0/radius".into(), expr: Some("src / 100".into()), stops: Vec::new() }));
    f.param = "pos_x".into();
    l.param = "pos_y".into();
    c.geometry_auto = vec![f, l];
    p.clips = vec![lead, c].into();
    p.ensure_tracks(LaneKind::Video, 2);
    p.validate().unwrap();
    let out = resolve_derived(&p.clips, FRAME, CANVAS, None);
    let at = Tick(3 * SEC / 2);
    let got = &out[1].geometry_auto;
    assert!(got.iter().all(|x| x.source.is_keys()), "a Geometry curve was left derived");
    let (x, y) = (curve_value(&got[0].keys, at), curve_value(&got[1].keys, at));
    assert!((x - 0.55).abs() < 1e-9 && (y - 0.15).abs() < 1e-9, "formula {x}, link {y}");
    for (cur, want) in p.clips[1].geometry_auto.iter().zip([x, y]) {
        assert_eq!(derived_at(&p.clips, &p.clips[1], cur, FRAME, at, CANVAS, None), Some(want), "the frame over the picture reads another value");
    }
    // the leader gone: refused as an effect's link, opened from a file that was written without the check
    let mut gone = p.clone();
    gone.clips.remove(0);
    assert!(matches!(gone.validate(), Err(ProjectError::BadLink(_))), "a link out of the reel was not refused");
    gone.normalize();
    gone.validate().unwrap();
    let cur = &gone.clips[0].geometry_auto;
    assert!(!cur[0].source.is_keys() && cur[1].source.is_keys() && cur[1].keys.len() == 2);
}

/// Test t3267 (found-defects 838, the leader's half; capability `automation`): the leading Geometry node leads
/// — its live curve, its own value where it has none, through a link on a link, and a circle through it is
/// refused. A sound event has no such node: a link to it gives nothing.
#[test]
fn t3267_the_geometry_node_leads_a_link() {
    kt_plugins_builtin::install();
    let mut p = base();
    let link = |path: &str, expr: Option<&str>| CurveSource::Link { path: path.into(), expr: expr.map(str::to_string), stops: Vec::new() };
    let row = |param: &str, source: CurveSource| ParamCurve { param: param.into(), source, ..driver("x", 0.0, 1.0, 0, 3 * SEC) };
    let mut lead = clip(1, 0, 3 * SEC, 0);
    lead.geometry.rot = 7.0;
    lead.geometry_auto = vec![row("zoom", CurveSource::Keys)];
    lead.geometry_auto[0].keys = driver("zoom", 1.0, 3.0, 0, 3 * SEC).keys;
    let mut c = clip(2, 0, 3 * SEC, 0);
    c.lane = 1;
    c.geometry_auto = vec![row("pos_x", link("1/geometry/zoom", Some("src / 10"))), row("rot", link("1/geometry/rot", None))];
    c.fx_auto[0] = vec![row("radius", link("self/geometry/pos_x", Some("src * 100")))];
    p.clips = vec![lead, c].into();
    p.ensure_tracks(LaneKind::Video, 2);
    p.validate().unwrap();
    let out = resolve_derived(&p.clips, FRAME, CANVAS, None);
    let at = Tick(3 * SEC / 2);
    let of = |v: &[ParamCurve], i: usize| {
        assert!(v[i].source.is_keys(), "row {i} was left derived");
        curve_value(&v[i].keys, at)
    };
    assert!((of(&out[1].geometry_auto, 0) - 0.2).abs() < 1e-9, "the leader's curve");
    assert!((of(&out[1].geometry_auto, 1) - 7.0).abs() < 1e-9, "the leader's own value");
    assert!((of(&out[1].fx_auto[0], 0) - 20.0).abs() < 1e-9, "a link on a link waits for its leader");
    // a circle through the node
    let mut round = p.clone();
    round.clips[0].geometry_auto[0].source = link("2/fx0/radius", None);
    assert!(matches!(round.validate(), Err(ProjectError::BadLink(_))), "a circle through the Geometry node was not refused");
    // a sound event has no node to lead
    let mut a = clip(3, 0, 3 * SEC, 0);
    a.kind = ClipKind::Audio;
    let path = LinkPath::parse("3/geometry/zoom").unwrap();
    let mut t = base();
    t.clips = vec![a].into();
    let me = LinkCtx::of(&t.clips[0], FRAME, CANVAS);
    assert_eq!(read_link(&t, &me, &path, at, None), None);
}

/// Test t3259 (found-defects 838's class walk; capability `automation`): what moves an event's curves
/// moves all of them — the effects', the generator's, the Geometry node's and the masks'. The cut of a
/// warped event left the Geometry's behind; a replaced source and the stretch by a trim moved the
/// effects' alone.
#[test]
fn t3259_what_moves_an_events_curves_moves_all_of_them() {
    kt_plugins_builtin::install();
    let cur = || driver("radius", 0.0, 1.0, SEC, 3 * SEC);
    let event = |start: i64| {
        let mut c = clip(1, start, 4 * SEC, 0);
        c.fx_auto = vec![vec![cur()], vec![]];
        c.gen_auto = vec![cur()];
        c.geometry_auto = vec![cur()];
        mask_curve(&mut c, cur());
        c
    };
    let same = |c: &ClipEvent, what: &str| -> i64 {
        let keys: Vec<Vec<i64>> = c.curves().map(|x| x.keys.iter().map(|k| k.t.0).collect()).collect();
        assert_eq!(keys.len(), 4, "{what}: the event's curves");
        assert!(keys.iter().all(|k| *k == keys[0]), "{what}: {keys:?}");
        keys[0][0]
    };
    let mut c = event(0);
    c.fx.push(FxInstance::slowed_reverb(0.5, 0.35, 100.0));
    c.fx_bypass.push(false);
    let right = clip_slice(&c, kt_time::TickRange::new(Tick(2 * SEC), Tick(4 * SEC)), ClipId(2));
    assert_eq!(same(&right, "a cut of a slowed event"), 0, "the keys follow the anchor: 2 s of material became 1 s");
    // a mirrored cut goes by the same anchor, a slot's mask by the same list
    for (reversed, what) in [(true, "a cut of a mirrored slowed event"), (false, "a cut of a slowed event with a slot's mask")] {
        let mut c = event(0);
        c.reversed = reversed;
        c.fx.push(FxInstance::slowed_reverb(0.5, 0.35, 100.0));
        c.fx_bypass.push(false);
        let m = c.masks.picture.pop().expect("the mask");
        c.masks.slots = vec![vec![m]];
        same(&clip_slice(&c, kt_time::TickRange::new(Tick(2 * SEC), Tick(4 * SEC)), ClipId(2)), what);
    }
    // the zoom's VALUE across the cut, ten moments of it
    let mut whole = event(0);
    whole.geometry_auto = vec![driver("zoom", 1.0, 3.0, 0, 4 * SEC)];
    whole.fx.push(FxInstance::slowed_reverb(0.5, 0.35, 100.0));
    whole.fx_bypass.push(false);
    let right = clip_slice(&whole, kt_time::TickRange::new(Tick(2 * SEC), Tick(4 * SEC)), ClipId(2));
    for k in 0..10 {
        let t = Tick(2 * SEC + k * SEC / 5);
        let at = |c: &ClipEvent| curve_value(&c.geometry_auto[0].keys, clip_material_at(c.source_in, c.start, c.duration, c.reversed, FRAME, t));
        assert!((at(&whole) - at(&right)).abs() < 1e-6, "{t:?}: the zoom before the cut {}, after {}", at(&whole), at(&right));
    }
    let mut c = event(0);
    stretch_auto_span(&mut c, Tick(0), 4 * SEC, 2 * SEC);
    assert_eq!(same(&c, "the stretch by a trim"), SEC / 2);
    let mut p = base();
    p.clips = vec![ClipEvent { gen_auto: Vec::new(), ..event(0) }].into();
    p.morphers.push(MorpherEvent {
        id: MorphId(1),
        lane: 0,
        start: Tick(0),
        duration: Tick(4 * SEC),
        targets: MorphTargets::Clips { ids: vec![ClipId(1)] },
        patch: MorphPatch { source_in_delta: Tick(SEC), ..Default::default() },
        timed: false,
        strength: 1.0,
        fade_in: Tick::ZERO,
        fade_out: Tick::ZERO,
        enabled: true,
    });
    p.ensure_tracks(LaneKind::Morph, 1);
    let eff = p.effective_clips();
    let keys: Vec<i64> = eff[0].curves().map(|x| x.keys[0].t.0).collect();
    assert_eq!(keys, [2 * SEC; 3], "a layer's other source");
}

/// Test t3273 (found-defects 838, the carriers with a time of their own; capability `automation`): the formula
/// field stands in the transition's, the camera's and the morpher layer's windows too, and what it takes
/// plays: over the window, over the camera's event, over the block, `t` from its start and `k` the keys.
/// A reel without one lends its lists as they are.
#[test]
fn t3273_a_formula_plays_on_a_transition_a_camera_and_a_layer() {
    kt_plugins_builtin::install();
    let mut p = base();
    p.overlap_layers = false;
    let mut b = clip(2, 2 * SEC, 2 * SEC, 0);
    b.fx_auto = vec![vec![]];
    p.clips = vec![clip(1, 0, 2 * SEC, 0), b].into();
    let kind = TransitionKind::all().iter().find(|k| !k.param_specs().is_empty()).expect("a kind with a row");
    let spec = kind.param_specs()[0].clone();
    let row = |param: &str, v: f64, expr: &str| {
        let mut c = ParamCurve::constant(param, Tick(0), Tick(SEC), v, SegShape::Linear);
        c.source = CurveSource::Formula { expr: expr.into() };
        c
    };
    p.transitions.push(TransitionEvent {
        id: TransitionId(1),
        a: Some(ClipId(1)),
        b: Some(ClipId(2)),
        in_offset: Tick(SEC / 2),
        out_offset: Tick(SEC / 2),
        kind: kind.clone(),
        audio: Default::default(),
        auto: vec![row(&spec.name, 0.25, "k + t")],
        invert: false,
    });
    p.cameras.push(CameraEvent {
        ease: true,
        id: CameraId(1),
        lane: 0,
        start: Tick(SEC),
        duration: Tick(2 * SEC),
        name: String::new(),
        cam: CameraParams::default(),
        keyframes: vec![],
        auto: vec![row("fov_deg", 30.0, "k + t * 10")],
    });
    p.ensure_tracks(LaneKind::Camera, 1);
    let blur = FxInstance::builtin("blur");
    p.morphers.push(MorpherEvent {
        id: MorphId(1),
        lane: 0,
        start: Tick(SEC),
        duration: Tick(SEC),
        targets: MorphTargets::Clips { ids: vec![ClipId(1)] },
        patch: MorphPatch { video_fx: vec![blur], video_auto: vec![vec![row("radius", 2.0, "k + t * 8")]], ..Default::default() },
        timed: true,
        strength: 1.0,
        fade_in: Tick::ZERO,
        fade_out: Tick::ZERO,
        enabled: true,
    });
    p.ensure_tracks(LaneKind::Morph, 1);
    p.validate().unwrap();

    let r = p.resolve_reel(None, &[]);
    let near = |got: f64, want: f64, what: &str| assert!((got - want).abs() < 1e-9, "{what}: {got}, not {want}");
    let t = &r.transitions[0].auto[0];
    assert!(t.source.is_keys());
    near(curve_value(&t.keys, Tick(SEC / 2)), 0.75, "the transition, half a second into its window");
    near(r.cameras[0].params_at(Tick(2 * SEC)).fov_deg, 40.0, "the camera, a second into its event");
    let c = r.clips.iter().find(|c| c.id == ClipId(1)).expect("the event under the layer");
    let cur = c.fx_auto.iter().flatten().find(|x| x.param == "radius" && x.keys.len() > 2).expect("the layer's curve");
    assert!(cur.source.is_keys());
    let at = clip_material_at(c.source_in, c.start, c.duration, c.reversed, FRAME, Tick(SEC + SEC / 2));
    near(curve_value(&cur.keys, at), 6.0, "the layer, half a second into its block");

    // a link has no leader here (the window offers none): pasted, it plays its keys
    let mut linked = p.clone();
    linked.cameras[0].auto[0].source = CurveSource::Link { path: "1/fx0/radius".into(), expr: None, stops: Vec::new() };
    near(linked.resolve_reel(None, &[]).cameras[0].params_at(Tick(2 * SEC)).fov_deg, 30.0, "a camera with a pasted link");

    let mut plain = p.clone();
    plain.transitions[0].auto[0].source = CurveSource::Keys;
    plain.cameras[0].auto[0].source = CurveSource::Keys;
    let r = plain.resolve_reel(None, &[]);
    assert!(matches!((&r.transitions, &r.cameras), (std::borrow::Cow::Borrowed(_), std::borrow::Cow::Borrowed(_))));
}

/// Test t3276 (shared-events' review; capability `automation`): a layer's formula costs each event it reaches that event's own frames, not the
/// block's: five hundred events under a ten-minute layer, and the values are those of the whole block.
#[test]
fn t3276_a_layers_formula_is_laid_out_over_each_events_own_part() {
    kt_plugins_builtin::install();
    const N: i64 = 500;
    let len = 108_000;
    let mut p = base();
    p.clips = (0..N).map(|i| ClipEvent { fx: vec![], fx_bypass: vec![], fx_auto: vec![], ..clip(i as u64 + 1, i * len, len, 0) }).collect();
    let mut cur = ParamCurve::constant("radius", Tick(0), Tick(SEC), 2.0, SegShape::Linear);
    cur.source = CurveSource::Formula { expr: "k + t / 100".into() };
    p.morphers.push(MorpherEvent {
        id: MorphId(1),
        lane: 0,
        start: Tick(0),
        duration: Tick(N * len),
        targets: MorphTargets::Clips { ids: (0..N).map(|i| ClipId(i as u64 + 1)).collect() },
        patch: MorphPatch { video_fx: vec![FxInstance::builtin("blur")], video_auto: vec![vec![cur]], ..Default::default() },
        timed: true,
        strength: 1.0,
        fade_in: Tick::ZERO,
        fade_out: Tick::ZERO,
        enabled: true,
    });
    p.ensure_tracks(LaneKind::Morph, 1);
    p.validate().unwrap();
    let r = p.resolve_reel(None, &[]);
    let keys: usize = r.clips.iter().flat_map(|c| c.curves()).map(|x| x.keys.len()).sum();
    assert!(keys > 0 && keys as i64 <= N * (len / FRAME + 3), "{keys} keys");
    for c in r.clips.iter().step_by(97) {
        for t in [0, len / 3, len - 1] {
            let at = clip_material_at(c.source_in, c.start, c.duration, c.reversed, FRAME, Tick(c.start.0 + t));
            let want = 2.0 + (c.start.0 + t) as f64 / SEC as f64 / 100.0;
            let got = curve_value(&c.fx_auto[0][0].keys, at);
            assert!((got - want).abs() < 1e-3, "{:?} at {t}: {got}, not {want}", c.id);
        }
    }
}

// ---- t5104, t5105 (property-system): the source enumeration and the published handle ----

/// An event of the root with one blur slot, a mask, geometry and a generator — every owner
/// the picker must offer.
fn full(id: u64, start: i64, dur: i64) -> ClipEvent {
    let mut c = clip(id, start, dur, 0);
    c.masks.list_mut(None).push(Mask::new(
        0,
        "m",
        MaskShape::Rect { cx: 0.5, cy: 0.5, w: 0.5, h: 0.5, rot: 0.0, round: 0.0 },
    ));
    c.masks.list_mut(None)[0].set("feather", 4.0);
    // a slot's mask too: the enumeration covers the effect slots' masks (the same legs as
    // the event's own masks)
    c.masks.list_mut(Some(0)).push(Mask::new(
        1,
        "slotmask",
        MaskShape::Rect { cx: 0.5, cy: 0.5, w: 0.5, h: 0.5, rot: 0.0, round: 0.0 },
    ));
    c.masks.list_mut(Some(0))[0].set("feather", 2.0);
    c
}

#[test]
fn t5104_link_sources_enumerates_every_owner_the_passport_holds() {
    kt_plugins_builtin::install();
    let mut p = base();
    // its own event first: a blur slot, a mask row, geometry, the event's own attributes
    let me = full(1, 0, 3 * SEC);
    p.clips.push(me);
    // another event, later, with a generator whose numeric row is automatable
    let mut other = clip(2, 5 * SEC, 2 * SEC, 0);
    let mut g = GeneratorKind::default_for_tag("text").expect("text is in the registry");
    g.set_value("size", &ParamValue::Num(48.0));
    other.r#gen = Some(g);
    p.clips.push(other);
    // an instance of a composition with a published numeric handle
    let mut s = Sequence::new(MediaId(100), "Issue");
    let mut inner = clip(9, 0, 2 * SEC, 0);
    inner.media = MediaId(1);
    s.clips.push(inner);
    s.published.push(PublishedParam {
        id: PubId(1),
        name: "Strength".into(),
        target: ParamAddr { clip: ClipId(9), owner: ParamOwner::FxSlot { slot: 0 }, param: "radius".into() },
        ty: ParamType::Num,
        range: Default::default(),
    });
    p.sequences.push(s);
    let mut inst = clip(3, 8 * SEC, 2 * SEC, 0);
    inst.media = MediaId(100);
    p.clips.push(inst);

    let src = p.link_sources(None, Some(ClipId(1)));
    assert!(!src.is_empty(), "the enumeration is not empty");
    // its own event first
    assert_eq!(src.first().unwrap().path.clip, None, "the asking event stands first");
    let text: Vec<String> = src.iter().map(|s| s.path.to_text()).collect();
    let has = |t: &str| text.iter().any(|x| x == t);
    // every owner the model accepts, offered by one walk
    assert!(has("self/fx0/radius"), "a slot's row: {text:?}");
    assert!(has("self/mask0/feather"), "a mask's row: {text:?}");
    assert!(has("self/fx0.mask1/feather"), "a slot mask's row: {text:?}");
    assert!(has("self/geometry/zoom"), "the Geometry node's row: {text:?}");
    assert!(has("self/clip/opacity"), "the event's own attribute: {text:?}");
    assert!(has("self/clip/gain_db"), "the event's gain: {text:?}");
    assert!(has("2/gen/size"), "a generator's numeric row: {text:?}");
    assert!(has("3/pub1/radius"), "a published handle of a nested composition: {text:?}");
    // nothing outside the numeric passports: a flag of the event is not a source
    assert!(!text.iter().any(|x| x.contains("reversed")), "a flag is not a source: {text:?}");
    // every address parses back and matches the passport's type
    for s in &src {
        let back = LinkPath::parse(&s.path.to_text()).expect("the address parses back");
        assert_eq!(back, s.path, "to_text and parse agree");
        let addr = ParamAddr {
            // a self row resolves through the asking event
            clip: s.path.clip.unwrap_or(ClipId(1)),
            owner: s.path.owner.clone(),
            param: s.path.param.clone(),
        };
        assert_eq!(p.addr_type(None, &addr), Some(s.ty.clone()), "{} matches addr_type", s.path.to_text());
    }
}

#[test]
fn t5105_a_published_handle_drives_from_outside_its_composition() {
    kt_plugins_builtin::install();
    let mut p = base();
    let mut s = Sequence::new(MediaId(100), "Issue");
    let mut inner = clip(9, 0, 2 * SEC, 0);
    inner.fx = vec![FxInstance::plugin_with("blur", &[8.0, 0.0]).unwrap()];
    s.clips.push(inner);
    s.published.push(PublishedParam {
        id: PubId(1),
        name: "Radius".into(),
        target: ParamAddr { clip: ClipId(9), owner: ParamOwner::FxSlot { slot: 0 }, param: "radius".into() },
        ty: ParamType::Num,
        range: Default::default(),
    });
    p.sequences.push(s);
    // the sequence's id is NOT a media reference: the instance reaches the reel by it
    let mut inst = clip(1, 0, 2 * SEC, 0);
    inst.media = MediaId(100);
    p.clips.push(inst);
    // the follower binds to the HANDLE, not to the row inside
    let mut follow = clip(2, 0, 2 * SEC, 0);
    follow.fx_auto = vec![vec![ParamCurve {
        param: "radius".into(),
        keys: Vec::new(),
        source: CurveSource::Link { path: "1/pub1/radius".into(), expr: None, stops: Vec::new() },
    }]];
    p.clips.push(follow);

    // the FALLBACK leg first — the common case: no override, the target's live value
    let me = LinkCtx::of(p.clips.iter().find(|c| c.id == ClipId(2)).unwrap(), FRAME, CANVAS);
    let path = LinkPath::parse("1/pub1/radius").expect("pub<id> parses");
    let resolver = |inst: &ClipEvent, id: PubId, at: Tick| p.instance_value_at(inst, id, at);
    let v = read_link(&p, &me, &path, Tick::ZERO, Some(&resolver)).expect("the handle resolves without an override");
    assert!((v - 8.0).abs() < 1e-9, "the template's live value: {v}");
    // the OVERRIDE leg: the instance sets the handle, the link follows the overridden value
    p.clips[0].overrides.push(Override::value(PubId(1), ParamValue::Num(20.0)));
    let resolver = |inst: &ClipEvent, id: PubId, at: Tick| p.instance_value_at(inst, id, at);
    let v = read_link(&p, &me, &path, Tick::ZERO, Some(&resolver)).expect("the handle resolves with an override");
    assert!((v - 20.0).abs() < 1e-9, "the overridden value: {v}");
    // resolution into keys gives the same numbers (the one door)
    let out = resolve_derived(&p.clips, FRAME, CANVAS, Some(&resolver));
    let got = out.iter().find(|c| c.id == ClipId(2)).unwrap().fx_auto[0][0].clone();
    assert!(!got.keys.is_empty() && got.source.is_keys(), "resolved into keys");
    assert!((got.keys[0].v - 20.0).abs() < 1e-9, "the keys carry the overridden value: {}", got.keys[0].v);
    // the document with such a link is VALID
    p.validate().expect("a pub<id> link validates");
    // a handle that names nothing is refused loudly
    let mut bad = clip(3, 0, 2 * SEC, 0);
    bad.fx_auto = vec![vec![ParamCurve {
        param: "radius".into(),
        keys: Vec::new(),
        source: CurveSource::Link { path: "1/pub99/radius".into(), expr: None, stops: Vec::new() },
    }]];
    p.clips.push(bad);
    let err = p.validate().expect_err("a vanished handle is refused");
    assert!(err.to_string().contains("pub99"), "the refusal names the address: {err}");

    // `self/pub1/…` on a NON-instance event names the ASKING EVENT, not the reel's first
    // clip: clip 4 is no instance, the refusal names clip 4 (the picker produces exactly
    // this address, and a wrong clip in the error sends the person to the wrong row).
    // The previous bad clip leaves the project first, or its own refusal answers here.
    p.clips.retain(|c| c.id != ClipId(3));
    let mut selfbad = clip(4, 0, 2 * SEC, 0);
    selfbad.fx_auto = vec![vec![ParamCurve {
        param: "radius".into(),
        keys: Vec::new(),
        source: CurveSource::Link { path: "self/pub1/radius".into(), expr: None, stops: Vec::new() },
    }]];
    p.clips.push(selfbad);
    let err = p.validate().expect_err("a self handle on a non-instance is refused");
    assert!(err.to_string().contains("self/pub1/radius"), "the refusal names the address: {err}");
    assert!(err.to_string().contains("4"), "the refusal names the ASKING event: {err}");
}
