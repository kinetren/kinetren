//! Test 1019 (plugin-api-stage1, stage 5; capability `plugins`): the transition kinds keep their
//! pixels when they move into plugins.
//!
//! Every kind's numbers — its packed numbers (`TransMix::of`) and the volumetric panels (`trans_ext`) at five phases, at
//! the defaults and with every number row at 70 % of its range — are held to their stored values
//! (`references/t1019_<tag>.bin`) within a relative 1e-5, far under a pixel (determinism-relaxed D5: a platform's `sin`
//! or `atan2` may move a last bit). The pixels are t224's (the stored frames per mode) and t459's (the closed form on
//! ramps).

use kt_engine::transitions::{TransMix, trans_ext};
use kt_model::TransitionKind;

/// The kind with every NUMBER row at 70 % of its range (the choice/flag rows keep their value).
fn tuned(kind: &TransitionKind) -> TransitionKind {
    let mut k = kind.clone();
    let specs: Vec<_> = k.param_specs().to_vec();
    for s in specs.iter().filter(|s| s.ty == kt_model::ParamType::Num) {
        k.set_param(&s.name, s.min + 0.7 * (s.max - s.min));
    }
    k
}

/// The kind's numbers, in a fixed order: the packed numbers and the five phases' panels, default then tuned.
fn numbers(kind: &TransitionKind) -> Vec<f32> {
    let mut out = Vec::new();
    for kk in [kind.clone(), tuned(kind)] {
        let m = TransMix::of(&kk);
        out.extend_from_slice(&m.p);
        for k in [0u32, 1024, 2048, 3072, 4096] {
            out.extend_from_slice(&trans_ext(&m, k));
        }
    }
    out
}

fn refs() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("references")
}

#[test]
fn t1019_a_moved_transition_kind_keeps_its_pixels() {
    kt_plugins_builtin::install();
    let mut problems = Vec::new();
    for k in TransitionKind::all() {
        let got = numbers(k);
        let name = format!("t1019_{}", k.tag());
        let want = kt_time::testing::bytes_f32(&kt_time::testing::reference(&refs(), &name, || kt_time::testing::f32_bytes(&got)));
        if want.len() != got.len() {
            problems.push(format!("{}: {} numbers, the reference {}", k.tag(), got.len(), want.len()));
            continue;
        }
        for (i, (g, w)) in got.iter().zip(&want).enumerate() {
            let d = (g - w).abs();
            if d.is_nan() || d > 1e-5 * w.abs().max(1.0) {
                problems.push(format!("{} number {i}: {g} against {w}", k.tag()));
                break;
            }
        }
    }
    assert!(problems.is_empty(), "a transition kind's numbers moved: {problems:#?}");
}
