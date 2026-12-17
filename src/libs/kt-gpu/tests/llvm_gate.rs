//! t4551, t4552 (found-defects 1187; capability `video-plan`): on a CPU adapter the process's LLVM has one user at a
//! time, and the warm worker's shadow device opens once for the life of its pipelines. Lavapipe on Mesa 23.2 with
//! LLVM 15 faulted inside its code generation while the warm worker compiled beside other users of the same screen.
//! Its own binary: the gate's seam and its counters are process-wide. Without a wgpu adapter: skip with a printout.

use std::time::{Duration, Instant};

use kt_engine::VideoGpuExec;
use kt_gpu::{GpuContext, GpuFxEngine, llvm_gate};

/// The two tests in turn: the shadow count and the gate are the process's.
static ONE: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// t4551: a warm worker parked inside the gate holds every other LLVM use of the process: a second device's engine
/// build waits at the gate until it is released, and never two are inside at once. The gate stands on every adapter
/// for the test, so a card's machine runs it too.
#[test]
fn t4551_a_cpu_adapters_llvm_has_one_user_at_a_time() {
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    kt_plugins_builtin::install();
    let Ok(ctx) = GpuContext::new_headless() else {
        // the flag's teeth (the class of found-defects 949): a machine that must have the device does not skip
        assert_ne!(std::env::var("KT_REQUIRE_GPU").as_deref(), Ok("1"), "KT_REQUIRE_GPU=1, but no wgpu adapter");
        eprintln!("t4551 skipped: no wgpu adapter");
        return;
    };
    llvm_gate::set_every_adapter_for_tests(true);
    let first = GpuFxEngine::new(ctx).expect("the first engine");
    first.settle();
    llvm_gate::park_warm_for_tests();
    // the core and an effect's pipelines: work for the worker
    first.prewarm_effects(&["glow".to_string()]);
    let deadline = kt_time::test_deadline();
    while !llvm_gate::parked_for_tests() {
        assert!(Instant::now() < deadline, "the warm worker never entered the gate");
        std::thread::sleep(Duration::from_millis(5));
    }
    let second = std::thread::spawn(|| GpuFxEngine::new(GpuContext::new_headless().expect("a second device")).expect("the second engine"));
    while llvm_gate::counts_for_tests().0 == 0 {
        assert!(!second.is_finished(), "the second engine compiled beside the parked warm worker");
        assert!(Instant::now() < deadline, "the second engine never reached the gate");
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(!second.is_finished(), "past the gate while it was held");
    llvm_gate::release_for_tests();
    let second = second.join().expect("the second engine's thread");
    first.settle();
    second.settle();
    assert_eq!(llvm_gate::counts_for_tests().1, 1, "two users of LLVM inside the gate at once");
    llvm_gate::set_every_adapter_for_tests(false);
}

/// t4552: on a software adapter the warm worker that runs, empties and runs again opens its shadow device once; it is
/// dropped with its pipelines, inside the gate. A run shape the kept shadow compiles moves no run form: the revision
/// moves once for a shape, on the device a frame composes on.
#[test]
fn t4552_the_shadow_opens_once_for_its_pipelines() {
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    kt_plugins_builtin::install();
    let before = kt_gpu::shadow_opens();
    let Ok(ctx) = GpuContext::new_headless() else {
        // the flag's teeth (the class of found-defects 949): a machine that must have the device does not skip
        assert_ne!(std::env::var("KT_REQUIRE_GPU").as_deref(), Ok("1"), "KT_REQUIRE_GPU=1, but no wgpu adapter");
        eprintln!("t4552 skipped: no wgpu adapter");
        return;
    };
    let engine = GpuFxEngine::new(ctx).expect("the engine");
    if std::env::var("KT_GPU_SHADOW").as_deref() == Ok("0") {
        eprintln!("t4552 skipped: the shadow is switched off (KT_GPU_SHADOW=0)");
        return;
    }
    if !engine.info().software {
        eprintln!("t4552 skipped: not a software adapter, no shadow ({})", engine.info().name);
        return;
    }
    // two runs of the worker: each starts with work and ends with its queue empty
    engine.prewarm_effects(&["glow".to_string()]);
    engine.settle();
    engine.prewarm_effects(&["radial_blur".to_string()]);
    engine.settle();
    assert_eq!(kt_gpu::shadow_opens() - before, 1, "the shadow opened again for the second run");
    // the kept shadow compiles a run shape too, beside the watched device's compile, and moves no run form: the
    // revision moves once, for the device a frame composes on (t2515 was red on lavapipe without it)
    let rev = kt_gpu::forms_revision();
    engine.prewarm_point_runs(&[vec!["duotone".into(), "posterize".into(), "duotone".into()]]);
    engine.settle();
    assert_eq!(kt_gpu::forms_revision(), rev + 1, "a run shape moved the forms twice: the shadow's compile counts");
}
