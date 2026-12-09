//! The fake VA driver (`fixtures/fake_va`) for the tests of this crate: built, and a test run again in a child
//! whose libva loads it.
#![allow(dead_code)]

/// The fake VA driver built in `dir`, and its "render node".
pub fn fake_va(dir: &std::path::Path) -> (std::path::PathBuf, std::path::PathBuf) {
    let driver = dir.join("ktfake_drv_video.so");
    let source = concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures/fake_va/ktfake_drv_video.c");
    let built = ["cc", "clang"].iter().any(|cc| {
        std::process::Command::new(cc)
            .args(["-shared", "-fPIC", "-O1", "-w", "-o"])
            .arg(&driver)
            .arg(source)
            .status()
            .is_ok_and(|s| s.success())
    });
    assert!(built, "no C compiler built the fake driver");
    let node = dir.join("renderD128");
    std::fs::write(&node, b"a regular file").unwrap();
    (driver, node)
}

const SURFACE_CHILD: &str = "KT_SURFACE_CHILD";

/// Run `test` again in a child with the fake driver in `mode`; its output and the driver's log. `None` — this
/// is the child, or the machine cannot run it.
pub fn in_fake_driver(test: &str, mode: &str) -> Option<(String, String)> {
    if std::env::var(SURFACE_CHILD).is_ok() {
        return None;
    }
    let can = cfg!(target_os = "linux") && kt_media::ffmpeg::backend_info().is_some();
    if !can || kt_gpu::testkit::no_gpu(kt_plugins_builtin::install) {
        eprintln!("{test} skipped: needs FFmpeg on Linux and a device");
        return None;
    }
    // asked of the FFmpeg, before the child (found-defects 1186): a child whose work never fails loudly (a prerender
    // that retries) waited out its guard instead of printing the text the skip below reads
    if !kt_media::muxer::encoder_built("h264_vaapi") {
        eprintln!("{test} skipped: this FFmpeg has no h264_vaapi");
        return None;
    }
    let dir = tempfile::tempdir().unwrap();
    let (driver, node) = fake_va(dir.path());
    let log = dir.path().join("driver.log");
    let out = std::process::Command::new(std::env::current_exe().unwrap())
        .args([test, "--exact", "--nocapture"])
        .env(SURFACE_CHILD, "1")
        .env("KT_SURFACE_COPY", "1")
        .env("KT_FAKE_VA", mode)
        .env("KT_FAKE_VA_LOG", &log)
        .env("KINETREN_VAAPI_DEVICE", &node)
        .env("LD_PRELOAD", &driver)
        .env("LIBVA_DRIVERS_PATH", dir.path())
        .env("LIBVA_DRIVER_NAME", "ktfake")
        .env_remove("KT_EXPECT_HW")
        .output()
        .unwrap();
    let all = format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
    if all.contains("not in this FFmpeg build") {
        eprintln!("{test} skipped: this FFmpeg has no h264_vaapi");
        return None;
    }
    assert!(out.status.success(), "{all}");
    Some((all, std::fs::read_to_string(&log).unwrap_or_default()))
}

/// Is this the child of `in_fake_driver`?
pub fn surface_child() -> bool {
    std::env::var(SURFACE_CHILD).is_ok() && !kt_gpu::testkit::no_gpu(kt_plugins_builtin::install)
}

pub fn log_number(log: &str, what: &str) -> Vec<u64> {
    log.lines().filter_map(|l| l.strip_prefix(what)).map(|n| n.trim().parse().unwrap()).collect()
}
