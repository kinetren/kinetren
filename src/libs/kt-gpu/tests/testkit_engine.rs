//! t4644, t4646 (found-defects 1199; capability `video-plan`): the testkit's export doors — `backends` and
//! `backends_many` — open the engine the product's export opens, which warms no shadow device (pipeline-prewarm D2b:
//! a watched software rasterizer's preview engine warms one). The MP4 export's own door is t4647, in kt-engine's
//! `export_totals.rs` (it needs an encoder). The shadow count and the shared test engine are the process's: the two
//! run in turn. Without a wgpu adapter: skip with a printout (`KT_REQUIRE_GPU=1` makes that a failure, in `no_gpu`).

use std::sync::Arc;
use std::sync::Mutex;

use kt_engine::VideoGpuExec;
use kt_gpu::testkit;

/// The two tests in turn: the shadow count and the shared engine are the process's.
static ONE: Mutex<()> = Mutex::new(());

/// Warm an engine as the MP4 export warms each of its devices before the first frame (`export.rs`, pipeline-prewarm
/// D5, through `VideoGpuExec`): the core and an effect's passes, then another effect's — two runs of the warm worker,
/// each starting where the shadow is opened.
fn warm_as_an_export(e: &Arc<dyn VideoGpuExec>) {
    e.prewarm(&["glow".to_string()]);
    e.settle_prewarm();
    e.prewarm(&["radial_blur".to_string()]);
    e.settle_prewarm();
}

fn skip(name: &str) -> bool {
    if testkit::no_gpu(kt_plugins_builtin::install) {
        eprintln!("{name} skipped: no video device");
        return true;
    }
    false
}

/// t4644: the engine of `backends` opens no shadow device. The shared test engine (`testkit::engine`, the preview's)
/// warmed the same way beside it opens one on a software Vulkan adapter — so the first half is read where the shadow
/// opens at all.
#[test]
fn t4644_the_testkits_export_engine_opens_no_shadow() {
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    if skip("t4644") {
        return;
    }
    let own = testkit::backends().video_gpu.expect("`backends` carries an engine");
    let before = kt_gpu::shadow_opens();
    warm_as_an_export(&own);
    assert_eq!(
        kt_gpu::shadow_opens(),
        before,
        "the testkit's export engine opened a shadow device: it is the preview's engine, not the export's (found-defects 1199)"
    );

    let shared = testkit::engine();
    if std::env::var("KT_GPU_SHADOW").as_deref() == Ok("0") {
        eprintln!(
            "t4644: the shadow is switched off (KT_GPU_SHADOW=0): the shared engine's half is not read"
        );
        return;
    }
    if !shared.info().software || shared.info().backend != "Vulkan" {
        eprintln!(
            "t4644: {} is not a software Vulkan adapter: no shadow opens here, the shared engine's half is not read",
            shared.info().name
        );
        return;
    }
    let before = kt_gpu::shadow_opens();
    warm_as_an_export(&(shared.clone() as Arc<dyn VideoGpuExec>));
    assert_eq!(
        kt_gpu::shadow_opens() - before,
        1,
        "the preview's engine opened no shadow device beside the export's: the first half read nothing on this machine"
    );
}

/// t4646: every engine of the many-worker path — the first and each of `video_gpu_more` — opens none.
#[test]
fn t4646_every_engine_of_backends_many_opens_no_shadow() {
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    if skip("t4646") {
        return;
    }
    let b = testkit::backends_many(3);
    let engines: Vec<Arc<dyn VideoGpuExec>> =
        b.video_gpu.iter().cloned().chain(b.video_gpu_more.iter().cloned()).collect();
    assert_eq!(engines.len(), 3, "`backends_many(3)` opens three engines");
    let before = kt_gpu::shadow_opens();
    for e in &engines {
        warm_as_an_export(e);
    }
    assert_eq!(
        kt_gpu::shadow_opens(),
        before,
        "an engine of `backends_many` opened a shadow device: it is the preview's engine, not the export's (found-defects 1199)"
    );
}
