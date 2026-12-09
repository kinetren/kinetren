//! fx-graph-outputs D2 (capability `video-plan`): an extra output enters the plan only when a wire reads it, and then
//! in the producing slot's own pass — the slot's op is followed at once by the hold that keeps the output.

use kt_fx::plan::{PlanOp, lower, plan_graph_in};
use kt_model::fx_graph::{FxIn, Matte, SlotInputs};
use kt_model::{BlendMode, FxInstance, MatteFrom, MergeMode};

const W: u32 = 320;
const H: u32 = 180;

fn ops(fx: &[FxInstance], fx_in: &[SlotInputs]) -> Vec<String> {
    let g = lower(fx, fx_in);
    plan_graph_in(fx, g.as_ref(), &[], W, H, 1, W, H, 0.5, None, 90_000, &[], None)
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

/// Test t4307j (fx-graph-outputs D12; the plan owns the cut, invariant 7): a vignette between two geometry nodes fuses
/// into their window while nothing reads its mask; with the mask read the plan stands it as its own op, the window
/// split before and after it, and holds the mask right after it. kt-gpu's barrier arm only carries out what the plan
/// decided.
#[test]
fn t4307j_the_plan_cuts_a_window_round_a_read_output() {
    kt_plugins_builtin::install();
    let vignette = || FxInstance::plugin("vignette").unwrap();
    let merge = || FxInstance::Merge { mode: MergeMode::Blend(BlendMode::Normal), mix: 0.0 };
    let line = vec![FxInstance::geometry_at(0.05, -0.04, 1.3), vignette(), FxInstance::geometry_zoom(1.15), merge()];
    let plain = vec![SlotInputs::default(); 4];
    let mut wired = plain.clone();
    wired[3] = SlotInputs { main: FxIn::Slot(2), second: Some(FxIn::Out(1, 1)), matte: None, ..Default::default() };
    let before = ops(&line, &plain);
    let after = ops(&line, &wired);
    // a window `geo{i}..{j}` (half-open) that takes slot 1 in
    let takes_in = |o: &String| {
        o.strip_prefix("geo").and_then(|r| r.split_once("..")).is_some_and(|(i, j)| i.parse::<usize>().unwrap() <= 1 && j.parse::<usize>().unwrap() > 1)
    };
    assert!(before.iter().any(takes_in), "scene guard: the vignette did not fuse into the geometry window: {before:?}");
    assert!(!after.iter().any(takes_in), "a window took the wired vignette in: {after:?}");
    let at = after.iter().position(|o| o.starts_with("bar1@")).expect("the wired vignette stands as its own op");
    assert!(after[at + 1..].iter().take_while(|o| o.starts_with("hold")).any(|o| o.ends_with(":1")), "the mask is not held right after the vignette: {after:?}");
    // a point-wise run before it: the hold after the vignette cuts only AFTER it, so the plan cuts before it too
    // (`Lowered::cuts`), or the run takes the vignette in as its tap and its mask is never made
    let line = vec![FxInstance::plugin("duotone").unwrap(), vignette(), merge()];
    let plain = vec![SlotInputs::default(); 3];
    let mut wired = plain.clone();
    wired[2] = SlotInputs { main: FxIn::Slot(1), second: Some(FxIn::Out(1, 1)), matte: None, ..Default::default() };
    let before = ops(&line, &plain);
    assert!(before.iter().any(|o| o.starts_with("run0..")), "scene guard: no point-wise run: {before:?}");
    let after = ops(&line, &wired);
    let at = after.iter().position(|o| o.starts_with("bar1@")).unwrap_or_else(|| panic!("a run took the wired vignette in: {after:?}"));
    assert!(after[at + 1..].iter().take_while(|o| o.starts_with("hold")).any(|o| o.ends_with(":1")), "the mask is not held right after the vignette: {after:?}");
}
