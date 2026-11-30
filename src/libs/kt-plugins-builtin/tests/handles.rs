//! t4231 (preview-canvas-and-gizmos D3; capability `ui-reach`): the handles a built-in effect declares are the
//! design's list, every row that is a place on the frame is among them or on the list of exceptions with its
//! reason, and a declaration naming a row the passport lacks, a choice row or a centre the effect does not
//! declare is refused at registration, naming the row.

use kt_plugin_api::{At, Family, HandleDecl, Manifest, ParamKind, ParamType, Plugin, RadiusUnit, Registry};
use std::sync::Arc;

/// The built-in rows that look like a place and have no handle, with the reason (D3).
const EXCEPTIONS: &[(&str, &str)] = &[
    // its offset is in pixels of the composing raster, not of the canvas: a handle would move with the quality
    ("drop_shadow", "the offset is in raster pixels"),
    // a 3D handle is `real-3d-groups`' work
    ("pan3d", "a 3D handle"),
];

#[test]
fn t4231_the_built_in_handles_and_their_checks() {
    let reg = kt_plugins_builtin::install();
    let mut declared: Vec<(String, Vec<HandleDecl>)> = reg
        .plugins()
        .filter(|p| !p.manifest().ui.handles.is_empty())
        .map(|p| (p.manifest().id.to_string(), p.manifest().ui.handles.to_vec()))
        .collect();
    declared.sort_by(|a, b| a.0.cmp(&b.0));
    let ids: Vec<&str> = declared.iter().map(|d| d.0.as_str()).collect();
    assert_eq!(ids, ["corner_pin", "halftone", "kaleidoscope", "radial_blur", "twirl", "vignette"], "the plugins with handles");
    let of = |id: &str| declared.iter().find(|d| d.0 == id).map(|d| d.1.clone()).unwrap_or_default();
    assert_eq!(of("radial_blur"), [HandleDecl::Centre { x: "center_x", y: "center_y" }]);
    assert_eq!(
        of("twirl"),
        [
            HandleDecl::Radius { row: "radius", at: At::FrameCentre, unit: RadiusUnit::ShortSemiAxis, from: None },
            HandleDecl::Angle { row: "angle", at: At::FrameCentre, zero: -90.0 },
        ]
    );
    let ring = RadiusUnit::Frame { kx: std::f64::consts::FRAC_1_SQRT_2, ky: std::f64::consts::FRAC_1_SQRT_2 };
    assert_eq!(
        of("vignette"),
        [
            HandleDecl::Radius { row: "radius", at: At::FrameCentre, unit: ring, from: None },
            HandleDecl::Radius { row: "softness", at: At::FrameCentre, unit: ring, from: Some("radius") },
        ]
    );
    assert_eq!(of("kaleidoscope"), [HandleDecl::Angle { row: "angle", at: At::FrameCentre, zero: 0.0 }]);
    assert_eq!(of("halftone"), [HandleDecl::Angle { row: "angle", at: At::FrameCentre, zero: 0.0 }]);
    assert_eq!(of("corner_pin"), [HandleDecl::Quad { rows: [["x0", "y0"], ["x1", "y1"], ["x2", "y2"], ["x3", "y3"]] }]);

    // every smooth row that is a place: a centre, a frame-unit radius, a corner pair
    for p in reg.plugins().filter(|p| p.manifest().media == kt_plugin_api::Media::VideoFx) {
        let m = p.manifest();
        let named: Vec<&str> = m.ui.handles.iter().flat_map(|h| h.rows()).collect();
        for r in m.passport.iter().filter(|r| r.ty == ParamType::Num && r.kind == ParamKind::Smooth) {
            let name: &str = &r.name;
            let place = name.starts_with("center_")
                || (name == "radius" && r.unit == kt_plugin_api::ParamUnit::Norm)
                || (name.len() == 2 && name.starts_with(['x', 'y']) && name[1..].chars().all(|c| c.is_ascii_digit()));
            if place {
                assert!(
                    named.contains(&name) || EXCEPTIONS.iter().any(|e| e.0 == &*m.id),
                    "{}: the row {name} is a place on the frame with no handle and no exception",
                    m.id
                );
            }
        }
    }

    // the checks of `register`
    struct With(Arc<dyn Plugin>, Manifest);
    impl Plugin for With {
        fn manifest(&self) -> &Manifest {
            &self.1
        }
        fn geo(&self) -> Option<&dyn kt_plugin_api::GeoKernel> {
            self.0.geo()
        }
    }
    let twirl = reg.get(Family::Fx, "twirl").expect("twirl").clone();
    let try_with = |handles: &'static [HandleDecl]| {
        let mut m = twirl.manifest().clone();
        m.id = "test_twirl".into();
        m.ui.handles = handles;
        Registry::new().register(Arc::new(With(twirl.clone(), m)))
    };
    assert!(try_with(twirl.manifest().ui.handles).is_ok(), "the twirl's own handles are accepted");
    let missing = try_with(&[HandleDecl::Radius { row: "size", at: At::FrameCentre, unit: RadiusUnit::ShortSemiAxis, from: None }]);
    assert!(missing.is_err_and(|e| e.reason.contains("size") && e.reason.contains("lacks")), "a radius over a missing row was registered");
    let at_centre = try_with(&[HandleDecl::Angle { row: "angle", at: At::Centre, zero: 0.0 }]);
    assert!(at_centre.is_err_and(|e| e.reason.contains("angle") && e.reason.contains("centre")), "a dial at an undeclared centre was registered");
    // a choice row: the halftone has none, the blur's spin is a flag
    let blur = reg.get(Family::Fx, "radial_blur").expect("radial_blur").clone();
    struct Blur(Arc<dyn Plugin>, Manifest);
    impl Plugin for Blur {
        fn manifest(&self) -> &Manifest {
            &self.1
        }
        fn barrier(&self) -> Option<&dyn kt_plugin_api::barrier::BarrierKernel> {
            self.0.barrier()
        }
    }
    let mut m = blur.manifest().clone();
    m.id = "test_blur".into();
    m.ui.handles = &[HandleDecl::Centre { x: "spin", y: "center_y" }];
    let r = Registry::new().register(Arc::new(Blur(blur.clone(), m)));
    assert!(r.is_err_and(|e| e.reason.contains("spin") && e.reason.contains("not a smooth number")), "a centre over a flag row was registered");
}
