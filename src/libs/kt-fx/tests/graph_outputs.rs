//! fx-graph-outputs D2 (capability `video-plan`): an extra output enters the plan only when a wire reads it, and then
//! in the producing slot's own pass — the slot's op is followed at once by the hold that keeps the output.

use kt_fx::plan::{PlanOp, lower, plan_graph_in};
use kt_model::fx_graph::{FxIn, Matte, SlotInputs};
use kt_model::{BlendMode, FxInstance, MatteFrom, MergeMode};

const W: u32 = 320;
const H: u32 = 180;

fn ops(fx: &[FxInstance], fx_in: &[SlotInputs]) -> Vec<String> {
    let g = lower(fx, fx_in);
    plan_graph_in(fx, g.as_ref(), &[], W, H, 1, W, H, 0.5, None, 90_000, &[], None, false)
        .ops
        .iter()
        .map(|o| match o {
            PlanOp::Run { i, j, .. } => format!("geo{i}..{j}"),
            PlanOp::Barrier { idx, res_scale } => format!("bar{idx}@{res_scale}"),
            PlanOp::PointRun { i, j, res_scale } => format!("run{i}..{j}@{res_scale}"),
            PlanOp::Snapshot => "snap".into(),
            PlanOp::Mix { idx } => format!("mix{idx}"),
            PlanOp::Hold { reg, out: 0, .. } => format!("hold{reg}"),
            PlanOp::Hold { reg, out, .. } => format!("hold{reg}:{out}"),
            PlanOp::Load { reg, .. } => format!("load{reg}"),
            PlanOp::Merge { idx, fg, matte } => format!("merge{idx}<{fg}{}", matte.map_or(String::new(), |(r, by)| format!(" matte{r}:{by:?}"))),
            PlanOp::Input { k, .. } => format!("read{k}"),
            PlanOp::Island { open } => format!("island{}", if *open { "open" } else { "close" }),
        })
        .collect()
}

/// Test t4305 (fx-graph-outputs D2): a greenscreen whose matte nobody reads plans as it did — the same ops as the
/// same graph with no outputs declared anywhere, and no hold of an extra output; wired into a Merge's Matte, the
/// matte is held right after the key's own barrier (no pass of its own in the plan) and the Merge reads it.
#[test]
fn t4305_an_output_nobody_reads_costs_nothing() {
    kt_plugins_builtin::install();
    let key = FxInstance::plugin("greenscreen").unwrap();
    let merge = FxInstance::Merge { mode: MergeMode::Blend(BlendMode::Normal), mix: 1.0 };
    // 0 key ; 1 blur (from the Source) ; 2 merge(bg 1, fg 0)
    let fx = vec![key, FxInstance::blur(4), merge];
    let plain = vec![
        SlotInputs::default(),
        SlotInputs { main: FxIn::Source, ..Default::default() },
        SlotInputs { main: FxIn::Prev, second: Some(FxIn::Slot(0)), matte: None, ..Default::default() },
    ];
    let before = ops(&fx, &plain);
    assert!(!before.iter().any(|o| o.contains(':') && o.starts_with("hold")), "an unread output was held: {before:?}");
    // the same graph with the matte read by the Merge
    let mut wired = plain.clone();
    wired[2].matte = Some(Matte { from: FxIn::Out(0, 1), by: MatteFrom::Alpha });
    let after = ops(&fx, &wired);
    let at = after.iter().position(|o| o.starts_with("bar0@")).expect("the key runs as its own barrier");
    // among the holds that follow the key's op, before the next op of a slot
    let held = after[at + 1..].iter().take_while(|o| o.starts_with("hold")).position(|o| o.ends_with(":1"));
    let Some(k) = held else { panic!("the matte is not held right after the key's pass: {after:?}") };
    let hold = after[at + 1 + k].clone();
    let reg = &hold["hold".len()..hold.len() - 2];
    assert!(
        after.iter().any(|o| o.starts_with("merge2<") && o.ends_with(&format!(" matte{reg}:Alpha"))),
        "the Merge does not read the held matte: {after:?}"
    );
    // nothing else moved: the plan with the matte wire, minus its hold and the Merge's matte, is the plan without it
    let stripped: Vec<String> =
        after.iter().enumerate().filter(|(i, _)| *i != at + 1 + k).map(|(_, o)| o.split(" matte").next().unwrap().to_string()).collect();
    assert_eq!(stripped, before, "reading the matte changed the plan beyond its hold");
}

/// Test t4307j (fx-graph-outputs D12's fix (b), found-defects 941; the plan decides, invariant 7): a read output of a
/// slot whose barrier exists for its outputs is made BESIDE the window that slot fuses into. The window stays the one
/// of the unwired chain, and a side program in front of it makes the output: the window's input held, the cut plan's
/// ops through the slot's barrier, the output held, the input loaded back. Holds behind a geometry node and behind a
/// point-wise run.
#[test]
fn t4307j_a_read_output_is_made_beside_its_window() {
    kt_plugins_builtin::install();
    let vignette = || FxInstance::plugin("vignette").unwrap();
    let merge = || FxInstance::Merge { mode: MergeMode::Blend(BlendMode::Normal), mix: 0.0 };
    // the vignette is slot 1, the merge the last slot reading the slot before it and the mask
    let case = |line: Vec<FxInstance>| {
        let n = line.len();
        let plain = vec![SlotInputs::default(); n];
        let mut wired = plain.clone();
        wired[n - 1] = SlotInputs { main: FxIn::Slot((n - 2) as _), second: Some(FxIn::Out(1, 1)), matte: None, ..Default::default() };
        (ops(&line, &plain), ops(&line, &wired))
    };
    // behind a geometry node: the window geo0..3 takes the vignette in, wired or not
    let (before, after) = case(vec![FxInstance::geometry_at(0.05, -0.04, 1.3), vignette(), FxInstance::geometry_zoom(1.15), merge()]);
    assert_eq!(before, ["geo0..3"], "scene guard: the vignette does not fuse into the geometry window");
    assert_eq!(after, ["hold1", "geo0..1", "bar1@1", "hold0:1", "load1", "geo0..3", "merge3<0"], "the mask beside the window");
    // behind a point-wise run: the run keeps the vignette's tap, the side program runs the duotone and the vignette alone
    let (before, after) = case(vec![FxInstance::plugin("duotone").unwrap(), vignette(), merge()]);
    assert_eq!(before, ["run0..2@1"], "scene guard: no point-wise run");
    assert_eq!(after, ["hold1", "bar0@1", "bar1@1", "hold0:1", "load1", "run0..2@1", "merge2<0"], "the mask beside the run");
}

/// Test t4307r (fx-graph-outputs 4.3; spec-engine on 88f8acb0): the plan tells whether reading an output runs its
/// effect a second time — one fact for both axes. A vignette in a geometry window (D12) and a camera behind a K×
/// chain (D13.5) read beside the line: yes; a greenscreen alone, its output held right after its own barrier: no.
#[test]
fn t4307r_the_plan_says_when_an_output_is_read_beside() {
    kt_plugins_builtin::install();
    let vignette = FxInstance::plugin("vignette").unwrap();
    let window = vec![FxInstance::geometry_at(0.05, -0.04, 1.3), vignette, FxInstance::geometry_zoom(1.15)];
    assert!(kt_fx::plan::reads_beside(&window, &[], 1, 1), "the vignette's mask in a geometry window is not made beside");
    let cam = FxInstance::plugin("camera_isp").unwrap();
    let k2 = vec![FxInstance::plugin_with("event_grid", &[2.0, 2.0, 0.0]).unwrap(), cam, FxInstance::geometry_zoom(2.0)];
    assert!(kt_fx::plan::reads_beside(&k2, &[], 1, 6), "the camera's luma behind a K× chain is not made beside");
    let key = vec![FxInstance::plugin("greenscreen").unwrap()];
    assert!(!kt_fx::plan::reads_beside(&key, &[], 0, 1), "a lone key's matte is said to run twice");
}
