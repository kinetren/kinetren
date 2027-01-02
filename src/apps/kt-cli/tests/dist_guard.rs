//! t834/t835 (github-ci-docker-build): the guard of how Kinetren reaches
//! people — `src/scripts/dist-check.py`. One build container with one pinned
//! toolchain shared with CI, a release script without a recipe of its own,
//! the documented make targets, a read-only CI that keeps nothing but a
//! short-lived failure log, releases only from `v*` tags, `make install` in
//! the README, and the GUI binary called `kinetren` wherever a person meets it.

use std::path::{Path, PathBuf};
use std::process::Command;

fn repo() -> PathBuf {
    // CARGO_MANIFEST_DIR = src/apps/kt-cli
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..").canonicalize().unwrap()
}

fn guard(root: &Path) -> (bool, String) {
    let out = Command::new("python3")
        .arg(repo().join("src/scripts/dist-check.py"))
        .arg("--check")
        .arg("--root")
        .arg(root)
        .output()
        .expect("python3 for the distribution guard");
    let text = String::from_utf8_lossy(&out.stdout).into_owned() + &String::from_utf8_lossy(&out.stderr);
    (out.status.success(), text)
}

#[test]
fn t834_the_committed_tree_is_consistent() {
    if cfg!(windows) {
        eprintln!("t834 skipped on Windows: a repository guard run by python3; it runs in the Linux job");
        return;
    }
    let (ok, text) = guard(&repo());
    assert!(ok, "distribution guard is red:\n{text}");
}

/// The files the guard reads, copied from the repository as they are.
const FILES: &[&str] = &[
    "src/packaging/Dockerfile",
    // the instrument of arm-build and the script that builds it (t835: a second container, a release path naming it)
    "src/packaging/Dockerfile.aarch64",
    "src/scripts/aarch64-test.sh",
    "src/scripts/release-build.sh",
    // the scripts that mount the cargo registry, and the one body they take it from (t1064)
    "src/scripts/cargo-registry.sh",
    "src/scripts/ffmpeg-test.sh",
    "src/scripts/windows-test.sh",
    "Makefile",
    ".github/workflows/ci.yml",
    ".github/workflows/release.yml",
    "README.md",
    "src/apps/kt-app/Cargo.toml",
    "src/packaging/com.kinetren.Kinetren.desktop",
    "src/packaging/com.kinetren.Kinetren.xml",
    "src/packaging/install.sh",
    "src/scripts/vendor-ffmpeg-headers.sh",
    "src/scripts/fetch-ffmpeg-win.sh",
    "src/apps/kt-app/src/ffmpeg_setup.rs",
    "src/libs/kt-dirs/src/lib.rs",
    // the one application ID (flatpak-flathub): the constant and the files it names
    "src/apps/kt-app/src/app.rs",
    "src/packaging/com.kinetren.Kinetren.svg",
    "src/packaging/icons/16/com.kinetren.Kinetren.png",
    "src/packaging/icons/22/com.kinetren.Kinetren.png",
    "src/packaging/icons/24/com.kinetren.Kinetren.png",
    "src/packaging/icons/32/com.kinetren.Kinetren.png",
    "src/packaging/icons/48/com.kinetren.Kinetren.png",
    "src/packaging/icons/64/com.kinetren.Kinetren.png",
    "src/packaging/icons/128/com.kinetren.Kinetren.png",
    "src/packaging/icons/256/com.kinetren.Kinetren.png",
    // the Flatpak (flatpak-flathub): the manifest, the branch table, the loader's majors, the sources
    "src/packaging/flatpak/com.kinetren.Kinetren.yml",
    "src/packaging/flatpak/runtime-ffmpeg.txt",
    "src/libs/kt-ffmpeg/src/search.rs",
    "src/packaging/flatpak/cargo-sources.json",
    "src/Cargo.lock",
    "src/scripts/flatpak-cargo-sources.py",
    "src/packaging/com.kinetren.Kinetren.metainfo.xml",
    "LICENSE",
    "docs/flatpak.md",
    "src/scripts/flatpak-build.sh",
    // the AppStream compose before the build (ci-red-again, t1380, t1381)
    "src/scripts/appstream-compose-check.sh",
    "src/scripts/ui-probe.py",
    // the repository's written language (repo-english-only, t9006): the guard script the
    // finish stage runs beside readme-check.py
    "src/scripts/lang-en.py",
    // the test order (ci-speedup, t1422): the profile and a file of each test it names
    "src/.config/nextest.toml",
    "src/apps/kt-app/src/util.rs",
    "src/libs/kt-media/tests/index_db.rs",
    "src/apps/kt-app/src/layout_tests.rs",
    "src/apps/kt-cli/tests/cli.rs",
    "src/plugins/fx-video-tape/tests/physics.rs",
    "src/libs/kt-engine/tests/pitch_edges.rs",
    "src/libs/kt-gpu/tests/camera_isp.rs",
    "src/libs/kt-gpu/tests/compute_start.rs",
    // the suite's poles, started first since 2026-12-30 (the CI review): a file of each of them
    "src/libs/kt-gpu/tests/no_creation.rs",
    "src/libs/kt-gpu/tests/prewarm.rs",
    "src/libs/kt-gpu/tests/local_cost.rs",
    "src/libs/kt-gpu/tests/arbiter.rs",
    "src/libs/kt-engine/tests/export_pipeline.rs",
    "src/apps/kt-app/src/idle_tests.rs",
    // the plays against the bench's wall-clock device that run with the machine (render-starve, row 933)
    "src/libs/kt-engine/tests/mix_player.rs",
    "src/libs/kt-engine/tests/start_pass.rs",
    "src/libs/kt-engine/tests/preview_throughput.rs",
    "src/libs/kt-engine/tests/player_dynamic.rs",
    "src/libs/kt-engine/tests/play_start.rs",
    "src/libs/kt-engine/tests/decode_storm.rs",
    "src/libs/kt-engine/tests/mix_durable.rs",
];

fn copy_tree(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("kt-dist-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    for f in FILES {
        let to = dir.join(f);
        std::fs::create_dir_all(to.parent().unwrap()).unwrap();
        std::fs::copy(repo().join(f), &to).unwrap();
    }
    dir
}

fn edit(dir: &Path, file: &str, from: &str, to: &str) {
    let p = dir.join(file);
    let text = std::fs::read_to_string(&p).unwrap();
    assert!(text.contains(from), "{file} no longer contains {from:?}: update the test case");
    std::fs::write(&p, text.replacen(from, to, 1)).unwrap();
}

#[test]
fn t835_guard_catches_each_class_of_drift() {
    if cfg!(windows) {
        eprintln!("t835 skipped on Windows: a repository guard run by python3; it runs in the Linux job");
        return;
    }
    let dir = copy_tree("clean");
    let (ok, text) = guard(&dir);
    assert!(ok, "an unchanged copy must pass:\n{text}");
    let _ = std::fs::remove_dir_all(&dir);

    type Break = fn(&Path);
    let cases: [(&str, Break, &str); 14] = [
        (
            "toolchain",
            |d| edit(d, ".github/workflows/ci.yml", "RUST_TOOLCHAIN: \"", "RUST_TOOLCHAIN: \"9"),
            ".github/workflows/ci.yml: RUST_TOOLCHAIN",
        ),
        (
            "inline-recipe",
            |d| edit(d, "src/scripts/release-build.sh", "set -euo pipefail\n", "set -euo pipefail\ncat <<'EOF'\nFROM ubuntu:22.04\nEOF\n"),
            "src/scripts/release-build.sh: an inline image recipe",
        ),
        (
            "make-target",
            |d| edit(d, "Makefile", "\nclean:", "\ntidy:"),
            "Makefile: target `clean` is missing",
        ),
        (
            "retention",
            |d| edit(d, ".github/workflows/ci.yml", "retention-days: 3", "retention-days: 30"),
            ".github/workflows/ci.yml: every artifact upload",
        ),
        (
            "release-trigger",
            |d| edit(d, ".github/workflows/release.yml", "tags: ['v*']", "branches: [master]"),
            ".github/workflows/release.yml: must run only on pushed tags",
        ),
        (
            "readme",
            |d| edit(d, "README.md", "make install\n", "sudo make install-everything\n"),
            "README.md: the install section must show",
        ),
        (
            "desktop",
            |d| edit(d, "src/packaging/com.kinetren.Kinetren.desktop", "Exec=kinetren", "Exec=kt-app"),
            "src/packaging/com.kinetren.Kinetren.desktop: `Exec=kinetren`",
        ),
        (
            "tarball",
            |d| edit(d, "src/scripts/release-build.sh", "BINS=\"kinetren kt-cli\"", "BINS=\"kt-app kt-cli\""),
            "src/scripts/release-build.sh: the tarball must carry",
        ),
        (
            "second-dockerfile",
            |d| std::fs::write(d.join("Dockerfile"), "FROM ubuntu:24.04\n").unwrap(),
            "src/packaging/Dockerfile: exactly one build container",
        ),
        (
            "instrument-other-digest",
            |d| edit(d, "src/packaging/Dockerfile.aarch64", "ARG UBUNTU_DIGEST=sha256:b000e69a", "ARG UBUNTU_DIGEST=sha256:00000000"),
            "src/packaging/Dockerfile.aarch64: must take the base by the build container's digest",
        ),
        (
            "instrument-other-toolchain",
            |d| edit(d, "src/packaging/Dockerfile.aarch64", "ARG RUST_TOOLCHAIN=1.97.1", "ARG RUST_TOOLCHAIN=1.97.0"),
            "src/packaging/Dockerfile.aarch64: must pin the build container's toolchain",
        ),
        (
            "instrument-by-a-release-path",
            |d| edit(d, "src/scripts/release-build.sh", "set -euo pipefail\n", "set -euo pipefail\n# packaging/Dockerfile.aarch64\n"),
            "src/scripts/release-build.sh: names the instrument",
        ),
        (
            // the GUI compiles in docs/guide/*.md: a container that sees src/ alone fails every
            // release build (2026-10-31)
            "src-only-mount",
            |d| edit(d, "src/scripts/release-build.sh", "-v \"$PWD/..:/work\" -w /work/src", "-v \"$PWD:/work\" -w /work"),
            "src/scripts/release-build.sh: the build container must mount the repository root",
        ),
        (
            // the picture job left the push pipeline (owner, 2026-12-27: «let's move it over»): a
            // gate gone, the job would run on the nightly and on a dispatch again
            "test-on-nightly",
            |d| edit(
                d,
                ".github/workflows/ci.yml",
                "    if: github.event_name == 'push' || github.event_name == 'pull_request'\n",
                "",
            ),
            "the `test` job must skip the nightly",
        ),
    ];
    for (tag, brk, want) in cases {
        let dir = copy_tree(tag);
        brk(&dir);
        let (ok, text) = guard(&dir);
        assert!(!ok, "{tag}: the guard must fail:\n{text}");
        assert!(text.contains(want), "{tag}: expected {want:?} in:\n{text}");
        let _ = std::fs::remove_dir_all(&dir);
    }
}

/// t860 (windows-build, distribution): the Windows parts of the tree are consistent, and the
/// guard catches each Windows class of drift.
#[test]
fn t860_guard_catches_windows_drift() {
    if cfg!(windows) {
        eprintln!("t860 skipped on Windows: a repository guard run by python3; it runs in the Linux job");
        return;
    }
    let dir = copy_tree("win-clean");
    let (ok, text) = guard(&dir);
    assert!(ok, "an unchanged copy must pass:\n{text}");
    let _ = std::fs::remove_dir_all(&dir);

    type Break = fn(&Path);
    let cases: [(&str, Break, &str); 11] = [
        (
            "stage",
            |d| edit(d, "src/packaging/Dockerfile", "FROM base AS windows-cross", "FROM base AS win"),
            "src/packaging/Dockerfile: no `FROM base AS windows-cross` stage",
        ),
        (
            "last-stage",
            |d| edit(d, "src/packaging/Dockerfile", "\nFROM base AS linux\n", "\n"),
            "src/packaging/Dockerfile: the last stage must be `FROM base AS linux`",
        ),
        (
            "make-windows-test",
            |d| edit(d, "Makefile", "\nwindows-test:", "\nwin-test:"),
            "Makefile: target `windows-test` is missing",
        ),
        (
            "release-zip",
            |d| edit(d, ".github/workflows/release.yml", "release-build.sh --target windows", "release-build.sh"),
            ".github/workflows/release.yml: must build the Windows zip",
        ),
        (
            "ci-job",
            |d| edit(d, ".github/workflows/ci.yml", "\n  windows-test:\n", "\n  win-test:\n"),
            ".github/workflows/ci.yml: no `windows-test` job",
        ),
        (
            "ci-compiles",
            |d| edit(d, ".github/workflows/ci.yml", "      - name: Tests (the cross-built archive, no compilation)\n", "      - name: Build\n        run: cargo build\n\n      - name: Tests (the cross-built archive, no compilation)\n"),
            ".github/workflows/ci.yml: nothing is compiled on the Windows runner",
        ),
        (
            "pe-check",
            |d| edit(d, "src/scripts/release-build.sh", "pe_checks() {", "pe_skipped() {"),
            "src/scripts/release-build.sh: no PE import check",
        ),
        (
            "dll-in-zip",
            |d| edit(d, "src/scripts/release-build.sh", "    cp packaging/README-windows.txt \"$STAGE/\"\n", "    cp packaging/README-windows.txt \"$STAGE/\"\n    cp target/ffmpeg-win/8.1.2/avcodec-62.dll \"$STAGE/\"\n"),
            "src/scripts/release-build.sh: the zip must carry no DLL",
        ),
        // ffmpeg-9: the tests load the build people download — one pin in four places
        (
            "pin-fetch-hash",
            |d| edit(d, "src/scripts/fetch-ffmpeg-win.sh", "SHA256=4d", "SHA256=5d"),
            "src/scripts/fetch-ffmpeg-win.sh: the Windows FFmpeg pin must be",
        ),
        (
            "pin-ci-version",
            |d| edit(d, ".github/workflows/ci.yml", "packages/ffmpeg-9.0.2-full_build", "packages/ffmpeg-9.0.1-full_build"),
            ".github/workflows/ci.yml: the Windows FFmpeg pin must be",
        ),
        (
            "pin-dirs-version",
            |d| edit(d, "src/libs/kt-dirs/src/lib.rs", "FFMPEG_DOWNLOAD_VERSION: &str = \"9.0.2\"", "FFMPEG_DOWNLOAD_VERSION: &str = \"8.1.2\""),
            "src/libs/kt-dirs/src/lib.rs: the Windows FFmpeg pin must be",
        ),
    ];
    for (tag, brk, want) in cases {
        let dir = copy_tree(&format!("win-{tag}"));
        brk(&dir);
        let (ok, text) = guard(&dir);
        assert!(!ok, "{tag}: the guard must fail:\n{text}");
        assert!(text.contains(want), "{tag}: expected {want:?} in:\n{text}");
        let _ = std::fs::remove_dir_all(&dir);
    }
}

/// t866 (ffmpeg-9, distribution): the FFmpeg 9 parts of the tree are consistent — the
/// test-only `ffmpeg-test` stage and its hash check, the vendored headers' pin equal to the
/// stage's, `make ffmpeg-test`, the `ffmpeg9` CI job with the expected major — and no release
/// takes from that stage.
#[test]
fn t866_guard_catches_ffmpeg9_drift() {
    if cfg!(windows) {
        eprintln!("t866 skipped on Windows: a repository guard run by python3; it runs in the Linux job");
        return;
    }
    let dir = copy_tree("ff9-clean");
    let (ok, text) = guard(&dir);
    assert!(ok, "an unchanged copy must pass:\n{text}");
    let _ = std::fs::remove_dir_all(&dir);

    type Break = fn(&Path);
    let cases: [(&str, Break, &str); 12] = [
        (
            "stage",
            |d| edit(d, "src/packaging/Dockerfile", "FROM base-noble AS ffmpeg-test", "FROM base-noble AS ff-test"),
            "src/packaging/Dockerfile: no `FROM base-noble AS ffmpeg-test` stage",
        ),
        (
            "base-by-digest",
            |d| edit(d, "src/packaging/Dockerfile", "FROM ubuntu:22.04@${UBUNTU_DIGEST} AS base", "FROM ubuntu:22.04 AS base"),
            "src/packaging/Dockerfile: no `FROM ubuntu:22.04@${UBUNTU_DIGEST} AS base`",
        ),
        (
            "noble-base-by-digest",
            |d| {
                edit(
                    d,
                    "src/packaging/Dockerfile",
                    "FROM ubuntu:24.04@${UBUNTU_NOBLE_DIGEST} AS base-noble",
                    "FROM ubuntu:24.04 AS base-noble",
                )
            },
            "src/packaging/Dockerfile: no `FROM ubuntu:24.04@${UBUNTU_NOBLE_DIGEST} AS base-noble`",
        ),
        (
            "noble-arg-after-first-from",
            |d| {
                let line = "ARG UBUNTU_NOBLE_DIGEST=sha256:b70dd3c4c01054b2d52f59986b17a9b070612a0a8eee1bc8a8dde885bd120e18\n";
                edit(d, "src/packaging/Dockerfile", line, "");
                edit(
                    d,
                    "src/packaging/Dockerfile",
                    "FROM ubuntu:22.04@${UBUNTU_DIGEST} AS base\n",
                    "FROM ubuntu:22.04@${UBUNTU_DIGEST} AS base\nARG UBUNTU_NOBLE_DIGEST=sha256:b70dd3c4c01054b2d52f59986b17a9b070612a0a8eee1bc8a8dde885bd120e18\n",
                )
            },
            "src/packaging/Dockerfile: `ARG UBUNTU_NOBLE_DIGEST` must stand before the first FROM",
        ),
        (
            "noble-digest-not-a-hash",
            |d| edit(d, "src/packaging/Dockerfile", "ARG UBUNTU_NOBLE_DIGEST=sha256:b70dd3c4c", "ARG UBUNTU_NOBLE_DIGEST=sha256:latest"),
            "src/packaging/Dockerfile: no `ARG UBUNTU_NOBLE_DIGEST=sha256:<64 hex digits>` for the base of `base-noble`",
        ),
        (
            "toolchain-differs-between-bases",
            |d| edit(d, "src/packaging/Dockerfile", "AS base-noble\nARG RUST_TOOLCHAIN=1.97.1", "AS base-noble\nARG RUST_TOOLCHAIN=1.97.2"),
            "src/packaging/Dockerfile: ARG RUST_TOOLCHAIN differs between the bases",
        ),
        (
            "hash-check",
            |d| edit(d, "src/packaging/Dockerfile", "/tmp/ffmpeg.tar.xz\" | sha256sum -c", "/tmp/ffmpeg.tar.xz\""),
            "src/packaging/Dockerfile: the ffmpeg-test stage checks the tarball's SHA-256",
        ),
        (
            "headers-pin",
            |d| edit(d, "src/scripts/vendor-ffmpeg-headers.sh", "VERSION=\"${1:-9.0.2}\"", "VERSION=\"${1:-9.0.1}\""),
            "src/scripts/vendor-ffmpeg-headers.sh: the headers' pin must equal",
        ),
        (
            "make-target",
            |d| edit(d, "Makefile", "\nffmpeg-test:", "\nff-test:"),
            "Makefile: target `ffmpeg-test`",
        ),
        (
            "ci-job",
            |d| edit(d, ".github/workflows/ci.yml", "\n  ffmpeg9:\n", "\n  ff9:\n"),
            ".github/workflows/ci.yml: no `ffmpeg9` job",
        ),
        (
            "expected-major",
            |d| edit(d, ".github/workflows/ci.yml", "      KT_EXPECT_FFMPEG_MAJOR: \"9\"\n", ""),
            ".github/workflows/ci.yml: the ffmpeg9 job sets `KT_EXPECT_FFMPEG_MAJOR",
        ),
        (
            "shipped",
            |d| edit(d, "src/scripts/release-build.sh", "set -euo pipefail\n", "set -euo pipefail\n# docker build --target ffmpeg-test\n"),
            "src/scripts/release-build.sh: takes from the ffmpeg-test stage",
        ),
    ];
    for (tag, brk, want) in cases {
        let dir = copy_tree(&format!("ff9-{tag}"));
        brk(&dir);
        let (ok, text) = guard(&dir);
        assert!(!ok, "{tag}: the guard must fail:\n{text}");
        assert!(text.contains(want), "{tag}: expected {want:?} in:\n{text}");
        let _ = std::fs::remove_dir_all(&dir);
    }
}

/// Test 931 (i18n-gaps, D2): the MIME file names our files and only ours.
///
/// The project is `*.ktren` (project-extension-ktren): `*.kt` is Kotlin's glob and never ours;
/// `*.ktproj` is its own legacy type (the former program's format, opened to name the import door);
/// the desktop entry lists exactly the three types. Each class of drift is red on a copy.
#[test]
fn t931_mime_names_our_files_and_only_ours() {
    if cfg!(windows) {
        eprintln!("t931 skipped on Windows: a repository guard run by python3; it runs in the Linux job");
        return;
    }
    type Break = fn(&Path);
    let cases: [(&str, Break, &str); 5] = [
        (
            "kotlin-glob",
            |d| {
                edit(
                    d,
                    "src/packaging/com.kinetren.Kinetren.xml",
                    "<glob pattern=\"*.ktren\"/>",
                    "<glob pattern=\"*.ktren\"/>\n    <glob pattern=\"*.kt\"/>",
                )
            },
            "must not claim `*.kt`",
        ),
        (
            "no-magic",
            |d| edit(d, "src/packaging/com.kinetren.Kinetren.xml", "offset=\"0:64\"", "offset=\"x\""),
            "the magic rule on its root marker",
        ),
        (
            "ktproj-in-project",
            |d| {
                edit(
                    d,
                    "src/packaging/com.kinetren.Kinetren.xml",
                    "<glob pattern=\"*.ktren\"/>",
                    "<glob pattern=\"*.ktren\"/>\n    <glob pattern=\"*.ktproj\"/>",
                )
            },
            "`*.ktproj` belongs to the legacy type only",
        ),
        (
            "no-legacy-type",
            |d| edit(d, "src/packaging/com.kinetren.Kinetren.xml", "<glob pattern=\"*.ktproj\"/>", ""),
            "the legacy type must glob `*.ktproj`",
        ),
        (
            "mimetype-list",
            |d| {
                edit(
                    d,
                    "src/packaging/com.kinetren.Kinetren.desktop",
                    "application/x-kinotrain-legacy-project;",
                    "",
                )
            },
            "`MimeType=` must list exactly",
        ),
    ];
    for (tag, brk, want) in cases {
        let dir = copy_tree(tag);
        brk(&dir);
        let (ok, text) = guard(&dir);
        assert!(!ok, "{tag}: the guard must fail:\n{text}");
        assert!(text.contains(want), "{tag}: expected {want:?} in:\n{text}");
        let _ = std::fs::remove_dir_all(&dir);
    }
}

/// Test 935 (i18n-gaps, D2; ci-red-again, D1): the system's MIME database tells our project from
/// Kotlin, asked as a file manager asks it.
///
/// In a temporary `XDG_DATA_HOME` the MIME file is installed next to the system's own database
/// (which declares `text/x-kotlin` with `*.kt`), `update-mime-database` builds it, and GIO — what
/// Nautilus, Nemo, Caja and Thunar ask, and xdg-mime on those desktops — is asked the type of
/// three files: a project written by `project_file::to_text`, a Kotlin source and the legacy
/// fixture. Where perl's `mimetype` exists (xdg-mime without a desktop, so `xdg-open` under a bare
/// window manager), it is asked about our two files only: it takes the first of two equal-weight
/// globs without reading the file, and that order differs between shared-mime-info versions (CI of
/// 9e1f1a45 got our type for `Main.kt`). Without `update-mime-database` or `gio` the test says why
/// it did not run; CI and the build container install both, held by t1380.
#[test]
fn t935_the_mime_database_tells_our_project_from_kotlin() {
    let have = |tool: &str| {
        std::process::Command::new("sh")
            .args(["-c", &format!("command -v {tool}")])
            .output()
            .is_ok_and(|o| o.status.success())
    };
    if cfg!(windows) || !have("update-mime-database") {
        eprintln!("t935 not run: update-mime-database (shared-mime-info) is not on this machine");
        return;
    }
    if !have("gio") {
        eprintln!("t935 not run: no `gio` (libglib2.0-bin) — the oracle a file manager asks");
        return;
    }
    let dir = std::env::temp_dir().join(format!("kt-mime-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let data = dir.join("data");
    let packages = data.join("mime/packages");
    std::fs::create_dir_all(&packages).unwrap();
    std::fs::copy(repo().join("src/packaging/com.kinetren.Kinetren.xml"), packages.join("com.kinetren.Kinetren.xml"))
        .unwrap();
    // the system's own definitions (Kotlin's `*.kt` among them) are part of the question
    let freedesktop = Path::new("/usr/share/mime/packages/freedesktop.org.xml");
    if freedesktop.exists() {
        std::fs::copy(freedesktop, packages.join("freedesktop.org.xml")).unwrap();
    }
    let st = std::process::Command::new("update-mime-database")
        .arg(data.join("mime"))
        .env("XDG_DATA_HOME", &data)
        .env("XDG_DATA_DIRS", &data)
        .status()
        .unwrap();
    assert!(st.success(), "update-mime-database failed");
    let files = dir.join("files");
    std::fs::create_dir_all(&files).unwrap();
    let p = kt_model::Project::new(kt_model::ProjectSettings {
        fps: 30,
        width: 320,
        height: 180,
        sample_rate: 48000,
        pitch_engine: Default::default(),
        default_shape: Default::default(),
        conform: Default::default(),
        settings_explicit: false, precision: Default::default(),
    });
    std::fs::write(files.join("film.ktren"), kt_model::project_file::to_text(&p, None)).unwrap();
    std::fs::write(files.join("Main.kt"), "package demo\n\nfun main() {\n    println(\"hi\")\n}\n")
        .unwrap();
    std::fs::copy(repo().join("src/fixtures/demo.ktproj"), files.join("demo.ktproj")).unwrap();
    let gio = |f: &str| -> String {
        let out = std::process::Command::new("gio")
            .args(["info", "-a", "standard::content-type"])
            .arg(files.join(f))
            .env("XDG_DATA_HOME", &data)
            .env("XDG_DATA_DIRS", &data)
            // the local file, not a gvfs daemon of the desktop the test may run under
            .env("GIO_USE_VFS", "local")
            .output()
            .unwrap();
        let text = String::from_utf8_lossy(&out.stdout).into_owned();
        text.lines()
            .find_map(|l| l.trim().strip_prefix("standard::content-type:"))
            .map(|t| t.trim().to_string())
            .unwrap_or_else(|| format!("(no answer: {text:?} {:?})", String::from_utf8_lossy(&out.stderr)))
    };
    assert_eq!(gio("film.ktren"), "application/x-kinetren-project", "GIO: our project");
    if freedesktop.exists() {
        assert_eq!(gio("Main.kt"), "text/x-kotlin", "GIO: a Kotlin source is not ours");
    }
    assert_eq!(gio("demo.ktproj"), "application/x-kinotrain-legacy-project", "GIO: the older format");
    // perl's File::MimeInfo reads the priority-80 magic before the globs: our files stay ours
    if have("mimetype") {
        let perl = |f: &str| -> String {
            let out = std::process::Command::new("mimetype")
                .args(["--brief", "--dereference"])
                .arg(files.join(f))
                .env("XDG_DATA_HOME", &data)
                .env("XDG_DATA_DIRS", &data)
                .output()
                .unwrap();
            String::from_utf8_lossy(&out.stdout).trim().to_string()
        };
        assert_eq!(perl("film.ktren"), "application/x-kinetren-project", "mimetype: our project");
        assert_eq!(perl("demo.ktproj"), "application/x-kinotrain-legacy-project", "mimetype: the older format");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// t1060 (ci-green-again): a package installed without its Recommends names the one a check
/// needs, in every workflow and Dockerfile.
///
/// CI of 94e36e9e lost two jobs to `--no-install-recommends`: the Flatpak build had no `eu-strip`
/// (elfutils, a Recommends of flatpak-builder) and t935 got `application/json` for our project,
/// because xdg-mime without a desktop asks `mimetype` (libfile-mimeinfo-perl, a Recommends of
/// xdg-utils) and fell back to libmagic. Each break is one of those lines losing its package.
#[test]
fn t1060_packages_without_recommends_name_what_the_checks_need() {
    if cfg!(windows) {
        eprintln!("t1060 skipped on Windows: a repository guard run by python3; it runs in the Linux job");
        return;
    }
    let cases: [Break; 4] = [
        (
            "ci-elfutils",
            |d| edit(d, ".github/workflows/ci.yml", "flatpak-builder appstream elfutils", "flatpak-builder appstream"),
            "`flatpak-builder` without recommends must install `elfutils`",
        ),
        (
            "release-elfutils",
            |d| edit(d, ".github/workflows/release.yml", "flatpak-builder appstream elfutils", "flatpak-builder appstream"),
            "release.yml: `flatpak-builder` without recommends must install `elfutils`",
        ),
        (
            "ci-mimetype",
            |d| edit(d, ".github/workflows/ci.yml", "xdg-utils libfile-mimeinfo-perl", "xdg-utils"),
            "ci.yml: `xdg-utils` without recommends must install `libfile-mimeinfo-perl`",
        ),
        (
            "container-mimetype",
            |d| edit(d, "src/packaging/Dockerfile", "xdg-utils libfile-mimeinfo-perl", "xdg-utils"),
            "Dockerfile: `xdg-utils` without recommends must install `libfile-mimeinfo-perl`",
        ),
    ];
    expect_red(&cases);
}

/// t1380 (ci-red-again): the SVG loader compose needs, the MIME oracle t935 asks and the compose
/// pre-flight are named.
///
/// CI of 9e1f1a45: flatpak-builder's `appstreamcli compose` could not read our SVG icon (gdk-pixbuf's
/// SVG loader is librsvg2-common, a Recommends of librsvg2-2), and t935's xdg-mime asked perl's
/// `mimetype`, which called a Kotlin source ours; t935 asks `gio` now (libglib2.0-bin). The compose
/// learnt of the loader only after a ten-minute build, so `flatpak-build.sh` runs it first.
#[test]
fn t1380_the_svg_loader_the_mime_oracle_and_the_compose_preflight_are_named() {
    if cfg!(windows) {
        eprintln!("t1380 skipped on Windows: a repository guard run by python3; it runs in the Linux job");
        return;
    }
    let cases: [Break; 6] = [
        (
            "ci-rsvg",
            |d| edit(d, ".github/workflows/ci.yml", "elfutils librsvg2-common", "elfutils"),
            "ci.yml: `flatpak-builder` without recommends must install `librsvg2-common`",
        ),
        (
            "release-rsvg",
            |d| edit(d, ".github/workflows/release.yml", "elfutils librsvg2-common", "elfutils"),
            "release.yml: `flatpak-builder` without recommends must install `librsvg2-common`",
        ),
        (
            "ci-gio",
            |d| edit(d, ".github/workflows/ci.yml", "shared-mime-info libglib2.0-bin", "shared-mime-info"),
            "ci.yml: `shared-mime-info` without recommends must install `libglib2.0-bin`",
        ),
        (
            "container-gio",
            |d| edit(d, "src/packaging/Dockerfile", "shared-mime-info libglib2.0-bin", "shared-mime-info"),
            "Dockerfile: `shared-mime-info` without recommends must install `libglib2.0-bin`",
        ),
        (
            "no-preflight",
            |d| edit(d, "src/scripts/flatpak-build.sh", "src/scripts/appstream-compose-check.sh\n", "\n"),
            "the compose pre-flight `src/scripts/appstream-compose-check.sh` must run before flatpak-builder",
        ),
        (
            "no-script",
            |d| std::fs::remove_file(d.join("src/scripts/appstream-compose-check.sh")).unwrap(),
            "src/scripts/appstream-compose-check.sh: missing",
        ),
    ];
    expect_red(&cases);
}

/// `appstream-compose-check.sh` on a tree, its exit and its output.
fn compose_check(root: &Path) -> (bool, String) {
    let out = Command::new("bash")
        .arg(repo().join("src/scripts/appstream-compose-check.sh"))
        .arg(root)
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&out.stdout).into_owned() + &String::from_utf8_lossy(&out.stderr);
    (out.status.success(), text)
}

/// Whether the compose pre-flight can run here: `appstreamcli compose` is installed and the
/// listing's first screenshot is reachable (compose fetches them); if not, `test` says why it did
/// not run. The Flatpak CI job runs the script through `flatpak-build.sh` either way.
fn compose_can_run(test: &str) -> bool {
    let compose = Command::new("appstreamcli").args(["compose", "--help"]).output();
    if cfg!(windows) || !compose.is_ok_and(|o| o.status.success()) {
        eprintln!("{test} not run: no `appstreamcli compose` (appstream-compose) on this machine");
        return false;
    }
    let metainfo = std::fs::read_to_string(repo().join("src/packaging/com.kinetren.Kinetren.metainfo.xml")).unwrap();
    let url = metainfo.split("<image>").nth(1).and_then(|t| t.split("</image>").next()).unwrap();
    let head = Command::new("curl").args(["-sfIL", "--max-time", "20", "-o", "/dev/null", url]).status();
    if !head.is_ok_and(|s| s.success()) {
        eprintln!("{test} not run: the screenshot {url} is not reachable from here (compose fetches it)");
        return false;
    }
    true
}

/// t1381 (ci-red-again, D3): the AppStream listing composes as flatpak-builder composes it, and a
/// broken icon is caught by the pre-flight, not after the build.
///
/// `appstream-compose-check.sh` installs the manifest's own `/app/share` lines into a temporary
/// folder and runs `appstreamcli compose` with flatpak-builder's arguments. Where compose is
/// not installed (the package appstream-compose; flatpak-builder depends on it) or the screenshots
/// cannot be fetched, the test says why it did not run.
#[test]
fn t1381_the_appstream_listing_composes_before_the_flatpak_build() {
    if !compose_can_run("t1381") {
        return;
    }
    let (ok, text) = compose_check(&repo());
    assert!(ok, "the listing must compose:\n{text}");
    assert!(text.contains("com.kinetren.Kinetren composes"), "{text}");
    let dir = copy_tree("compose-icon");
    std::fs::write(dir.join("src/packaging/com.kinetren.Kinetren.svg"), "not an image\n").unwrap();
    let (ok, text) = compose_check(&dir);
    assert!(!ok, "a broken icon must fail the pre-flight:\n{text}");
    assert!(text.contains("file-read-error"), "{text}");
    assert!(text.contains("com.kinetren.Kinetren.svg"), "{text}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// t1410 (ci-flatpak-screenshots, D1–D2): the screenshots are mirrored as Flathub's linter wants.
///
/// CI of 21505ad2 built and installed the Flatpak, then `flatpak-builder-lint repo` refused it:
/// `appstream-missing-screenshots` (compose had dropped all four WebP screenshots: gdk-pixbuf had no
/// WebP loader) and `appstream-screenshots-not-mirrored-in-ostree` (flatpak-builder ran without
/// `--mirror-screenshots-url`, so no `screenshots/<arch>` ref). The linter also wants the URLs
/// under `https://dl.flathub.org/media` in full, which `--compose-url-policy=full` gives, and that
/// needs flatpak-builder 1.4.6+ from `ppa:flatpak/stable` (Ubuntu 24.04 ships 1.4.2).
#[test]
fn t1410_the_screenshots_are_mirrored_as_flathubs_linter_wants() {
    if cfg!(windows) {
        eprintln!("t1410 skipped on Windows: a repository guard run by python3; it runs in the Linux job");
        return;
    }
    let cases: [Break; 8] = [
        (
            "ci-webp",
            |d| edit(d, ".github/workflows/ci.yml", "librsvg2-common webp-pixbuf-loader", "librsvg2-common"),
            "ci.yml: `flatpak-builder` without recommends must install `webp-pixbuf-loader`",
        ),
        (
            "release-webp",
            |d| edit(d, ".github/workflows/release.yml", "librsvg2-common webp-pixbuf-loader", "librsvg2-common"),
            "release.yml: `flatpak-builder` without recommends must install `webp-pixbuf-loader`",
        ),
        (
            "ci-ppa",
            |d| edit(d, ".github/workflows/ci.yml", "sudo add-apt-repository -y ppa:flatpak/stable\n", ""),
            "ci.yml: flatpak-builder comes from `ppa:flatpak/stable`",
        ),
        (
            "release-ppa",
            |d| edit(d, ".github/workflows/release.yml", "sudo add-apt-repository -y ppa:flatpak/stable\n", ""),
            "release.yml: flatpak-builder comes from `ppa:flatpak/stable`",
        ),
        (
            "no-mirror",
            |d| edit(d, "src/scripts/flatpak-build.sh", "--mirror-screenshots-url=\"$MEDIA_URL\" ", ""),
            "flatpak-build.sh: the screenshots must be mirrored as Flathub's linter wants (`--mirror-screenshots-url",
        ),
        (
            "partial-urls",
            |d| edit(d, "src/scripts/flatpak-build.sh", " --compose-url-policy=full", ""),
            "flatpak-build.sh: the screenshots must be mirrored as Flathub's linter wants (`--compose-url-policy=full`)",
        ),
        (
            "preflight-no-mirror",
            |d| edit(d, "src/scripts/appstream-compose-check.sh", "--media-baseurl=\"$MEDIA_URL\" ", ""),
            "appstream-compose-check.sh: the screenshots must be mirrored as Flathub's linter wants (`--media-baseurl",
        ),
        (
            "preflight-partial-urls",
            |d| edit(d, "src/scripts/appstream-compose-check.sh", " --no-partial-urls", ""),
            "appstream-compose-check.sh: the screenshots must be mirrored as Flathub's linter wants (`--no-partial-urls`)",
        ),
    ];
    expect_red(&cases);
}

/// t1411 (ci-flatpak-screenshots, D3): the pre-flight composes every screenshot of the listing into
/// the catalogue under Flathub's media URL, and a screenshot compose cannot read fails it in
/// seconds, not after the build and the linter.
///
/// On the runner of 21505ad2 compose said `Success!` and dropped all four screenshots with a
/// `screenshot-save-error` hint ("Unrecognized image file format": no WebP loader). The red copy
/// points one screenshot at a text file of the same release tag, which fails the same way on any
/// machine.
#[test]
fn t1411_the_preflight_keeps_every_screenshot() {
    if !compose_can_run("t1411") {
        return;
    }
    let (ok, text) = compose_check(&repo());
    assert!(ok, "every screenshot must reach the catalogue:\n{text}");
    assert!(text.contains("4 screenshots mirrored"), "{text}");
    let dir = copy_tree("compose-shots");
    edit(
        &dir,
        "src/packaging/com.kinetren.Kinetren.metainfo.xml",
        "docs/images/morpher.webp",
        "README.md",
    );
    let (ok, text) = compose_check(&dir);
    assert!(!ok, "a screenshot compose cannot read must fail the pre-flight:\n{text}");
    assert!(text.contains("3 of 4 screenshots reached the catalogue"), "{text}");
    assert!(text.contains("screenshot-save-error"), "{text}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// t1064 (ci-green-again): every script that mounts the crates.io registry into a container takes
/// it from `cargo-registry.sh`, and that script hands a fresh volume to the user.
///
/// The ffmpeg9 CI job of 94e36e9e died in `cargo metadata`: the runner has no `~/.cargo/registry`,
/// `ffmpeg-test.sh` mounted a fresh named volume (root's), and the container runs as the runner's
/// user. `release-build.sh` handed the volume over; the two test scripts had their own copy
/// without it.
#[test]
fn t1064_a_registry_volume_is_handed_to_the_user() {
    if cfg!(windows) {
        eprintln!("t1064 skipped on Windows: a repository guard run by python3; it runs in the Linux job");
        return;
    }
    let cases: [Break; 3] = [
        (
            "own-copy",
            |d| {
                edit(
                    d,
                    "src/scripts/ffmpeg-test.sh",
                    "REGISTRY=\"$(scripts/cargo-registry.sh \"$IMAGE\")\"",
                    "REGISTRY=kinetren-cargo-registry",
                )
            },
            "ffmpeg-test.sh: mounts the cargo registry without scripts/cargo-registry.sh",
        ),
        (
            "no-chown",
            |d| edit(d, "src/scripts/cargo-registry.sh", "chown", "true"),
            "a fresh volume must be handed to the user",
        ),
        (
            "no-helper",
            |d| std::fs::remove_file(d.join("src/scripts/cargo-registry.sh")).unwrap(),
            "cargo-registry.sh: missing",
        ),
    ];
    expect_red(&cases);
}

/// t966 (flatpak-flathub, D1): every copy of the application ID is the same string.
///
/// A desktop ties the running window to its menu entry by this string, and Flathub rejects a
/// listing whose desktop file, metainfo and manifest disagree. It used to be `kinetren` in five
/// hand-written places; the constant in kt-app is now the one source, and each copy is checked.
#[test]
fn t966_every_copy_of_the_app_id_is_the_same_string() {
    if cfg!(windows) {
        eprintln!("t966 skipped on Windows: a repository guard run by python3; it runs in the Linux job");
        return;
    }
    let id = "com.kinetren.Kinetren";
    let dir = copy_tree("t966-clean");
    let (ok, text) = guard(&dir);
    assert!(ok, "an unchanged copy must pass:\n{text}");
    let _ = std::fs::remove_dir_all(&dir);

    type Break = fn(&Path);
    let cases: [(&str, Break, &str); 5] = [
        (
            "ui-probe",
            |d| edit(d, "src/scripts/ui-probe.py", "WM_CLASS = \"com.kinetren.Kinetren\"", "WM_CLASS = \"kinetren\""),
            "src/scripts/ui-probe.py: `WM_CLASS = \"kinetren\"` differs from APP_ID",
        ),
        (
            "metainfo-id",
            |d| {
                let meta = d.join("src/packaging/com.kinetren.Kinetren.metainfo.xml");
                std::fs::write(
                    meta,
                    "<component><id>io.github.kinetren.Kinetren</id>\
                     <launchable type=\"desktop-id\">com.kinetren.Kinetren.desktop</launchable></component>",
                )
                .unwrap()
            },
            "src/packaging/com.kinetren.Kinetren.metainfo.xml: `<id>io.github.kinetren.Kinetren</id>` differs from APP_ID `com.kinetren.Kinetren`",
        ),
        (
            "desktop-icon",
            |d| edit(d, "src/packaging/com.kinetren.Kinetren.desktop", "Icon=com.kinetren.Kinetren", "Icon=kinetren"),
            "src/packaging/com.kinetren.Kinetren.desktop: `Icon=kinetren` differs from APP_ID `com.kinetren.Kinetren`",
        ),
        (
            "wm-class",
            |d| edit(d, "src/packaging/com.kinetren.Kinetren.desktop", "StartupWMClass=com.kinetren.Kinetren", "StartupWMClass=kinetren"),
            "`StartupWMClass=kinetren` differs from APP_ID `com.kinetren.Kinetren`",
        ),
        (
            "constant",
            |d| {
                edit(
                    d,
                    "src/apps/kt-app/src/app.rs",
                    "pub const APP_ID: &str = \"com.kinetren.Kinetren\";",
                    "pub const APP_ID: &str = \"com.kinetren.Editor\";",
                )
            },
            "src/packaging/com.kinetren.Editor.desktop: missing",
        ),
    ];
    for (tag, brk, want) in cases {
        let dir = copy_tree(tag);
        brk(&dir);
        let (ok, text) = guard(&dir);
        assert!(!ok, "{tag}: the guard must fail:\n{text}");
        assert!(text.contains(want), "{tag}: expected {want:?} in:\n{text}");
        let _ = std::fs::remove_dir_all(&dir);
    }
    // the window's id is the constant: the guard reads the same line kt-app compiles
    let app = std::fs::read_to_string(repo().join("src/apps/kt-app/src/app.rs")).unwrap();
    assert!(app.contains(".with_app_id(APP_ID)"), "the window does not use APP_ID");
    assert!(app.contains(&format!("pub const APP_ID: &str = \"{id}\";")));
}

/// One break of a guard test: its tag, the edit of a fresh copy, the text the guard must name.
type Break = (&'static str, fn(&Path), &'static str);

/// Run each break on a fresh copy and expect the guard to name it.
fn expect_red(cases: &[Break]) {
    for (tag, brk, want) in cases {
        let dir = copy_tree(tag);
        brk(&dir);
        let (ok, text) = guard(&dir);
        assert!(!ok, "{tag}: the guard must fail:\n{text}");
        assert!(text.contains(want), "{tag}: expected {want:?} in:\n{text}");
        let _ = std::fs::remove_dir_all(&dir);
    }
}

const MANIFEST: &str = "src/packaging/flatpak/com.kinetren.Kinetren.yml";

/// t967 (flatpak-flathub, D2–D6): the manifest's shape is guarded.
///
/// A runtime bump onto an FFmpeg major the loader has no module for, the replaced `ffmpeg-full`
/// extension, a broad permission, a permission without its reason, a bundled FFmpeg or a build that
/// says `nogit` — each would reach Flathub's review or the user before anyone noticed.
#[test]
fn t967_flatpak_manifest_shape_is_guarded() {
    if cfg!(windows) {
        eprintln!("t967 skipped on Windows: a repository guard run by python3; it runs in the Linux job");
        return;
    }
    let cases: [Break; 7] = [
        (
            "unsupported-major",
            |d| {
                edit(d, "src/packaging/flatpak/runtime-ffmpeg.txt", "26.08     8", "26.08     10");
                edit(d, MANIFEST, "runtime-version: '25.08'", "runtime-version: '26.08'");
            },
            "runtime-version 26.08 has FFmpeg 10, the loader supports",
        ),
        (
            "ffmpeg-full",
            |d| edit(d, MANIFEST, "command: kinetren", "add-extensions:\n  org.freedesktop.Platform.ffmpeg-full: {}\ncommand: kinetren"),
            "`ffmpeg-full` on runtime 25.08",
        ),
        ("device-all", |d| edit(d, MANIFEST, "- --device=dri", "- --device=all"), "finish-args `--device=all` is forbidden"),
        ("x11", |d| edit(d, MANIFEST, "- --socket=fallback-x11", "- --socket=x11"), "finish-args `--socket=x11` is forbidden"),
        (
            "no-reason",
            |d| edit(d, MANIFEST, "  # the window on Wayland\n", ""),
            "finish-args `--socket=wayland` has no reason comment",
        ),
        (
            "bundled-ffmpeg",
            |d| edit(d, MANIFEST, "modules:\n", "modules:\n  - name: ffmpeg\n    buildsystem: autotools\n"),
            "a module ships FFmpeg",
        ),
        (
            "no-version",
            |d| edit(d, MANIFEST, "    KT_VERSION_FULL: ", "    KT_VERSION_X: "),
            "the version environment `KT_VERSION_FULL` is missing",
        ),
    ];
    expect_red(&cases);
}

/// t968 (flatpak-flathub, D6): the offline crate sources follow `src/Cargo.lock`.
///
/// flatpak-builder builds without network: a crate bumped in the lock but absent from
/// `cargo-sources.json` fails the store build, not ours — so the guard compares them on every run.
#[test]
fn t968_offline_crate_sources_follow_the_lock() {
    if cfg!(windows) {
        eprintln!("t968 skipped on Windows: a repository guard run by python3; it runs in the Linux job");
        return;
    }
    let cases: [Break; 1] = [(
        "bumped-crate",
        |d| {
            let lock = std::fs::read_to_string(d.join("src/Cargo.lock")).unwrap();
            // the first registry package: its version moves on by one patch
            let at = lock.find("source = \"registry+").expect("a registry package");
            let head = &lock[..at];
            let v = head.rfind("version = \"").unwrap() + "version = \"".len();
            let end = v + lock[v..].find('"').unwrap();
            let bumped = format!("{}{}.999{}", &lock[..v], &lock[v..end], &lock[end..]);
            std::fs::write(d.join("src/Cargo.lock"), bumped).unwrap();
        },
        "is not in cargo-sources.json — run `make flatpak-sources`",
    )];
    expect_red(&cases);
}

const METAINFO: &str = "src/packaging/com.kinetren.Kinetren.metainfo.xml";

/// t969 (flatpak-flathub, D7): the listing is complete and the GPU guide names its commands.
///
/// Flathub lists an app only with valid metainfo that matches the manifest, and the owner asked
/// "at least give recommendations how to grant the application access in flatpak": a listing
/// without its translation, a screenshot that moves, a version of another form or a guide without
/// the undo would each reach a person.
#[test]
fn t969_metainfo_is_complete_and_the_guide_names_its_commands() {
    if cfg!(windows) {
        eprintln!("t969 skipped on Windows: a repository guard run by python3; it runs in the Linux job");
        return;
    }
    let cases: [Break; 5] = [
        (
            "no-ru",
            |d| {
                // every Russian paragraph goes
                let p = d.join(METAINFO);
                let t = std::fs::read_to_string(&p).unwrap();
                std::fs::write(&p, t.replace("<p xml:lang=\"ru\">", "<p xml:lang=\"xx\">")).unwrap();
            },
            "the ru description is missing",
        ),
        (
            "http-shot",
            |d| edit(d, METAINFO, "<image>https://", "<image>http://"),
            "is not an HTTPS URL of a release tag",
        ),
        (
            "version-form",
            |d| edit(d, METAINFO, "<release version=\"", "<release version=\"kt-"),
            "is not of the release tag form YY.MM.DD",
        ),
        (
            "no-undo",
            |d| edit(d, "docs/flatpak.md", "flatpak override --user --reset", "flatpak override --user --show"),
            "the guide lacks `flatpak override --user --reset com.kinetren.Kinetren`",
        ),
        (
            "no-guide-link",
            |d| edit(d, METAINFO, "<url type=\"help\">", "<url type=\"faq\">"),
            "the listing does not link the GPU guide docs/flatpak.md",
        ),
    ];
    expect_red(&cases);
    // the real metainfo also passes appstreamcli's strict check when the tool is here
    let have = std::process::Command::new("sh").args(["-c", "command -v appstreamcli"]).output();
    if have.is_ok_and(|o| o.status.success()) {
        let out = std::process::Command::new("appstreamcli")
            .args(["validate", "--strict", "--no-net"])
            .arg(repo().join(METAINFO))
            .output()
            .unwrap();
        assert!(out.status.success(), "appstreamcli validate --strict:\n{}", String::from_utf8_lossy(&out.stdout));
    }
}

/// t971 (flatpak-flathub, D9): the Flatpak job and the release bundle keep their shape.
///
/// The runner has no GPU, so CI proves the sandbox's software path — exactly the failure "the
/// package found the encoder-less FFmpeg" — and the free-plan decision keeps uploads out of CI.
/// The run itself is `src/scripts/flatpak-check.sh` in that job.
#[test]
fn t971_flatpak_job_and_release_bundle_keep_their_shape() {
    if cfg!(windows) {
        eprintln!("t971 skipped on Windows: a repository guard run by python3; it runs in the Linux job");
        return;
    }
    let cases: [Break; 5] = [
        ("no-job", |d| edit(d, ".github/workflows/ci.yml", "\n  flatpak:\n", "\n  flatpak-gone:\n"), "no `flatpak` job"),
        (
            "upload",
            |d| {
                edit(
                    d,
                    ".github/workflows/ci.yml",
                    "        run: src/scripts/flatpak-build.sh\n",
                    "        run: src/scripts/flatpak-build.sh\n      - uses: actions/upload-artifact@v4\n",
                )
            },
            "the flatpak job uploads nothing",
        ),
        (
            "no-lint",
            |d| edit(d, "src/scripts/flatpak-build.sh", "flatpak-builder-lint org.flatpak.Builder repo", "true"),
            "the linter on the repository is missing",
        ),
        (
            "no-bundle",
            |d| edit(d, ".github/workflows/release.yml", " \\\n            kinetren-*-linux-x86_64.flatpak kinetren-*-linux-x86_64.flatpak.sha256", ""),
            "the release must build and attach",
        ),
        ("no-make", |d| edit(d, "Makefile", "\nflatpak: ##", "\nflatpak-gone: ##"), "target `flatpak` must run flatpak-build.sh"),
    ];
    expect_red(&cases);
}

const CI: &str = ".github/workflows/ci.yml";
const MAIN_ONLY: &str = "github.ref == format('refs/heads/{0}', github.event.repository.default_branch)";

fn assert_each_is_caught(tag: &str, cases: &[(&str, fn(&Path), &str)]) {
    let dir = copy_tree(tag);
    let (ok, text) = guard(&dir);
    assert!(ok, "an unchanged copy must pass:\n{text}");
    let _ = std::fs::remove_dir_all(&dir);
    for (name, breaks, says) in cases {
        let dir = copy_tree(&format!("{tag}-{name}"));
        breaks(&dir);
        let (ok, text) = guard(&dir);
        assert!(!ok, "{name}: the guard must go red");
        assert!(text.contains(says), "{name}: expected {says:?} in\n{text}");
        let _ = std::fs::remove_dir_all(&dir);
    }
}

/// t1420 (ci-speedup): only the default branch writes a cache. Side branches compete with master's
/// entries for the repository's 10 GB.
#[test]
fn t1420_only_the_default_branch_writes_a_cache() {
    if cfg!(windows) {
        eprintln!("t1420 skipped on Windows: a repository guard run by python3; it runs in the Linux job");
        return;
    }
    let cases: [(&str, fn(&Path), &str); 3] = [
        (
            "bare-cache",
            |d| edit(d, CI, "uses: actions/cache/restore@v4\n        with:\n          path: .flatpak-builder", "uses: actions/cache@v4\n        with:\n          path: .flatpak-builder"),
            "flatpak: `actions/cache` saves from any branch",
        ),
        (
            "save-anywhere",
            |d| edit(d, CI, &format!("if: {MAIN_ONLY} && steps.builder-cache.outputs.cache-hit != 'true'\n        uses: actions/cache/save@v4"), "uses: actions/cache/save@v4"),
            "flatpak: an `actions/cache/save` step without a condition",
        ),
        (
            "rust-cache-anywhere",
            |d| edit(d, CI, "save-if: ${{ github.ref == format('refs/heads/{0}', github.event.repository.default_branch) }}", "save-if: true"),
            "test: `Swatinem/rust-cache` without a `save-if`",
        ),
    ];
    assert_each_is_caught("t1420", &cases);
}

/// t1421 (ci-speedup): every compiling job restores a cache keyed by what decides its content.
#[test]
fn t1421_every_compiling_job_restores_a_cache_keyed_by_its_inputs() {
    if cfg!(windows) {
        eprintln!("t1421 skipped on Windows: a repository guard run by python3; it runs in the Linux job");
        return;
    }
    let cases: [(&str, fn(&Path), &str); 6] = [
        (
            "flatpak-no-restore",
            |d| edit(d, CI, "uses: actions/cache/restore@v4\n        with:\n          path: .flatpak-builder", "uses: actions/checkout@v4\n        with:\n          path: .flatpak-keep"),
            "flatpak: compiles without restoring .flatpak-builder",
        ),
        (
            "windows-no-restore",
            |d| edit(d, CI, "uses: actions/cache/restore@v4\n        with:\n          path: |\n            src/target/win-container", "uses: actions/checkout@v4\n        with:\n          path: |\n            src/target/win-keep"),
            "windows-build: compiles without restoring src/target/win-container",
        ),
        (
            "ffmpeg9-no-restore",
            |d| edit(d, CI, "uses: actions/cache/restore@v4\n        with:\n          path: |\n            src/target/ffmpeg-test-container", "uses: actions/checkout@v4\n        with:\n          path: |\n            src/target/ffmpeg-keep"),
            "ffmpeg9: compiles without restoring src/target/ffmpeg-test-container",
        ),
        (
            "key-without-lock",
            |d| edit(d, CI, "key: windows-target-${{ env.RUST_TOOLCHAIN }}-${{ hashFiles('src/packaging/Dockerfile') }}-${{ hashFiles('src/Cargo.lock') }}", "key: windows-target-${{ env.RUST_TOOLCHAIN }}-${{ hashFiles('src/packaging/Dockerfile') }}"),
            "windows-build: the key of `src/target/` lacks hashFiles('src/Cargo.lock')",
        ),
        (
            "key-without-toolchain",
            |d| edit(d, CI, "key: ffmpeg-test-target-${{ env.RUST_TOOLCHAIN }}-", "key: ffmpeg-test-target-"),
            "ffmpeg9: the key of `src/target/` lacks env.RUST_TOOLCHAIN",
        ),
        (
            "key-by-run",
            |d| edit(d, CI, "key: windows-cross-image-${{ hashFiles('src/packaging/Dockerfile') }}", "key: windows-cross-image-${{ hashFiles('src/packaging/Dockerfile') }}-${{ github.run_id }}"),
            "windows-build: a cache key names a run or a date",
        ),
    ];
    assert_each_is_caught("t1421", &cases);
}

/// t1422 (ci-speedup): the tests the nextest profile starts first exist; a renamed test would
/// silently fall out of the order.
#[test]
fn t1422_the_ordered_tests_exist() {
    if cfg!(windows) {
        eprintln!("t1422 skipped on Windows: a repository guard run by python3; it runs in the Linux job");
        return;
    }
    let cases: [(&str, fn(&Path), &str); 2] = [
        (
            "missing-test",
            |d| edit(d, "src/.config/nextest.toml", "test(t399_)", "test(t9999_)"),
            "src/.config/nextest.toml: no `#[test]` named t9999_",
        ),
        (
            "no-profile",
            |d| std::fs::remove_file(d.join("src/.config/nextest.toml")).unwrap(),
            "src/.config/nextest.toml: missing",
        ),
    ];
    assert_each_is_caught("t1422", &cases);
}

/// t1670 (test-stability): fixture generation runs meet. A full run starts one per test process,
/// and on a fresh tree all of them find the fixtures missing; on a shared temp name one moved
/// another's half-written file into place and then failed on its own `mv` (t939, t796c red, green
/// alone). A stand-in `ffmpeg` writes its output in two steps: a file that reached `out/` before
/// its writer ended says so.
#[test]
fn t1670_fixture_runs_that_meet_do_not_spoil_each_other() {
    if cfg!(windows) {
        eprintln!("t1670 skipped on Windows: the fixtures come generated with the test archive");
        return;
    }
    let dir = std::env::temp_dir().join(format!("kt-t1670-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let bin = dir.join("bin");
    std::fs::create_dir_all(&bin).unwrap();
    std::fs::copy(repo().join("src/fixtures/gen.sh"), dir.join("gen.sh")).unwrap();
    let stand_in = "#!/usr/bin/env bash\nfor out; do :; done\nprintf half > \"$out\"\nsleep 0.05\nprintf whole > \"$out\"\n";
    std::fs::write(bin.join("ffmpeg"), stand_in).unwrap();
    std::fs::write(bin.join("python3"), "#!/usr/bin/env bash\nexit 0\n").unwrap();
    for f in ["ffmpeg", "python3"] {
        assert!(Command::new("chmod").arg("+x").arg(bin.join(f)).status().unwrap().success());
    }
    let path = format!("{}:{}", bin.display(), std::env::var("PATH").unwrap());
    let runs: Vec<_> = (0..6)
        .map(|_| {
            Command::new("bash")
                .arg(dir.join("gen.sh"))
                .env("PATH", &path)
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::piped())
                .spawn()
                .expect("bash for gen.sh")
        })
        .collect();
    for run in runs {
        let out = run.wait_with_output().unwrap();
        assert!(out.status.success(), "a run failed: {}", String::from_utf8_lossy(&out.stderr));
    }
    let mut made = 0;
    for f in std::fs::read_dir(dir.join("out")).unwrap().flatten() {
        let name = f.file_name().to_string_lossy().into_owned();
        if !name.starts_with('.') {
            made += 1;
            assert_eq!(std::fs::read_to_string(f.path()).unwrap(), "whole", "{name}: half-written");
        }
    }
    assert!(made >= 10, "scene guard: the script made its fixtures: {made}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// Test t3613 (found-defects 1068, the class): an offline job's frame cache adopts its sources' names. A memo
/// of the process is keyed by what a cache says of its sources; one that says nothing is keyed by media id.
#[test]
fn t3613_every_offline_cache_adopts_its_sources() {
    // file, how many caches of it adopt elsewhere or decode no file, why
    const ELSEWHERE: &[(&str, usize, &str)] = &[
        ("libs/kt-engine/src/player.rs", 1, "the player's workers adopt, each before its first decode"),
        ("apps/kt-app/src/fx_thumbs.rs", 1, "`open_wanted` adopts each source as it opens it"),
        ("apps/kt-cli/src/framecost.rs", 1, "measures plans and orders: nothing is decoded or composed"),
        ("apps/kt-cli/src/main.rs", 2, "`probe --time`'s audio fetcher, and the simulated playback of blank frames"),
    ];
    fn walk(d: &Path, out: &mut Vec<PathBuf>) {
        for e in std::fs::read_dir(d).unwrap().flatten() {
            let p = e.path();
            if p.is_dir() {
                walk(&p, out);
            } else if p.extension().is_some_and(|x| x == "rs") {
                out.push(p);
            }
        }
    }
    let src = repo().join("src");
    let mut files = Vec::new();
    for d in ["apps", "libs"] {
        walk(&src.join(d), &mut files);
    }
    let (mut bad, mut seen) = (Vec::new(), 0);
    for f in files {
        let rel = f.strip_prefix(&src).unwrap().to_string_lossy().replace('\\', "/");
        if rel.contains("/tests/") || rel.ends_with("_tests.rs") || rel.ends_with("tests.rs") || rel.starts_with("libs/kt-cache/") {
            continue;
        }
        let text = std::fs::read_to_string(&f).unwrap();
        let lines: Vec<&str> = text.lines().collect();
        let end = lines.iter().position(|l| l.starts_with("#[cfg(test)]")).unwrap_or(lines.len());
        let mut bare = 0;
        for n in (0..end).filter(|&n| lines[n].contains("BurstCache::new(")) {
            seen += 1;
            if !lines[n..(n + 14).min(end)].iter().any(|l| l.contains("adopt_source")) {
                bare += 1;
            }
        }
        let allowed = ELSEWHERE.iter().find(|e| e.0 == rel).map_or(0, |e| e.1);
        if bare != allowed {
            bad.push(format!("{rel}: {bare} caches with no `adopt_sources` beside them, {allowed} explained"));
        }
    }
    assert!(seen >= 8, "the walk found {seen} caches: it misses the code");
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// Test t3271 (found-defects 845; capability `distribution`): a live scenario reads the screen's picture only
/// through a reader that waits for the picture of the last gesture: `kt_live`'s own readers call `picture()`,
/// and a scenario that reads the screen itself calls it too.
#[test]
fn t3271_a_live_reader_waits_for_its_picture() {
    let live = repo().join("src/scripts/live");
    let lib = std::fs::read_to_string(live.join("kt_live.py")).unwrap();
    let body = |name: &str| {
        let at = lib.find(&format!("    def {name}(self")).unwrap_or_else(|| panic!("kt_live.{name}"));
        let rest = &lib[at + 8..];
        rest[..rest.find("\n    def ").unwrap_or(rest.len())].to_string()
    };
    for name in ["pixel", "ink_box", "pixel_settled"] {
        assert!(body(name).contains("self.picture()"), "kt_live.{name} reads a picture nobody waited for");
    }
    for name in ["brightness", "brightness_red"] {
        assert!(body(name).contains("self.pixel("), "kt_live.{name} reads past `pixel`");
    }
    assert!(body("_after_gesture").contains("self._gestured = True"), "a gesture makes the picture one to wait for");
    for e in std::fs::read_dir(&live).unwrap().flatten() {
        let name = e.file_name().to_string_lossy().into_owned();
        // the README's pictures wait for a still frame with no Loading (its own `settled`)
        if !name.ends_with(".py") || ["kt_live.py", "readme_shots.py"].contains(&name.as_str()) {
            continue;
        }
        let text = std::fs::read_to_string(e.path()).unwrap();
        if ["probe.pixels(", "screen_image()", "_pixel_direct(", "_pixel_shot("].iter().any(|r| text.contains(r)) {
            assert!(text.contains(".picture()"), "{name} reads the screen itself and waits for no picture");
        }
    }
}

/// t1671 (test-stability): a test waits for what must happen with `kt_time::test_deadline()`. A
/// bound of its own measures the machine: "the download did not end" in 20 s, "probe not
/// published" in 45 s, "writing the restore record took 44 s", all on correct code. What is left
/// is a limit that IS the check, and each of those says so here.
#[test]
fn t1671_a_test_does_not_bound_its_wait_by_the_clock() {
    const LIMIT_IS_THE_CHECK: &[(&str, &str)] = &[
        // the output ring is the yardstick of audio after a jump, and the video must follow it
        ("libs/kt-engine/tests/video_stall.rs", "from_millis(250)"),
        ("libs/kt-engine/tests/video_stall.rs", "from_millis(900)"),
        // a call that waits for the black hole takes the whole request timeout: the bound IS that
        // wait, and correct code takes milliseconds (test-hygiene)
        ("apps/kt-app/src/telemetry.rs", "enqueue blocked"),
        ("apps/kt-app/src/telemetry.rs", "exit held"),
        ("apps/kt-app/src/update_check.rs", "start or exit held"),
        // the test thread's own processor time, two scenes' rounds interleaved, the cheapest of
        // seven: a ratio of the frame's cost, judged against what the machine gave both (t1913, t1914)
        ("apps/kt-app/src/frame_cost_tests.rs", "let t0 = thread_ns();"),
        ("apps/kt-app/src/frame_cost_tests.rs", "*b = (*b).min(thread_ns() - t0);"),
        // the window the display's latencies are sampled over while the other classes load the
        // ring: a fixed span of presents, not a wait for something to happen (gpu-arbiter, t2254)
        ("libs/kt-gpu/tests/arbiter.rs", "while start.elapsed() < run {"),
        // a background job's own length: each spins a millisecond of processor between its
        // checkpoints, as the real lanes' work does; the work, not a wait (background-during-play, t4537)
        ("libs/kt-engine/tests/player_dynamic.rs", "while t.elapsed() < std::time::Duration::from_millis(1) {"),
        // the output thread measures the first callback after an open or a resume; past a second the
        // play goes on and the open is reported as it is (kept-mix-settle, D7): the bound IS the
        // measurement. A seek's drain while paused is given the same second, then the stream is
        // closed and the output thread drains it itself (play-start-and-prefetch D5)
        ("apps/kt-app/src/audio_out.rs", "let deadline = std::time::Instant::now() + std::time::Duration::from_secs(1);"),
        // a close's wait IS bounded: the join must give up at its deadline, and a close that waits
        // for a whole span or a stuck thread is the defect (close-while-busy, t2950-t2952)
        ("libs/kt-time/src/shutdown.rs", "Instant::now() + Duration::from_millis(50)"),
        ("libs/kt-time/src/shutdown.rs", "t0.elapsed() < Duration::from_secs(5)"),
        ("apps/kt-app/src/exit_watch.rs", "Instant::now() + Duration::from_millis(20)"),
        ("libs/kt-engine/tests/decode_storm.rs", "t0.elapsed() < kt_time::shutdown::WAIT"),
        // the exit watcher's moment as the program sets it: what ends under it is the check (found-defects 972)
        ("libs/kt-engine/tests/close_segment.rs", "Instant::now() + std::time::Duration::from_secs(8)"),
        ("libs/kt-gpu/tests/exit_hook.rs", "Instant::now() + Duration::from_millis(1200)"),
    ];
    fn walk(d: &Path, out: &mut Vec<PathBuf>) {
        for e in std::fs::read_dir(d).unwrap().flatten() {
            let p = e.path();
            if p.is_dir() {
                walk(&p, out);
            } else if p.extension().is_some_and(|x| x == "rs") {
                out.push(p);
            }
        }
    }
    let src = repo().join("src");
    let mut files = Vec::new();
    for d in ["apps", "libs", "plugins"] {
        walk(&src.join(d), &mut files);
    }
    let (bound, elapsed) = ("Instant::now() + ", ".elapsed() < ");
    let clock = |l: &str| {
        let at = l.find(bound).map(|i| i + bound.len()).or(l.find(elapsed).map(|i| i + elapsed.len()));
        at.is_some_and(|i| l[i..].trim_start_matches("std::time::").starts_with("Duration::from_"))
    };
    // test-hygiene: in TEST code any bound on `.elapsed()` but the ten-minute guard, and any
    // processor-time reading, is a clock in the check too (t1914 read `thread_ns` and split 8.5 ms
    // against 4.2 ms under load; the telemetry bounds were constants, not `Duration::from_`)
    let test_clock = |l: &str| {
        let bounded = [".elapsed() < ", ".elapsed() <= "].iter().any(|p| {
            l.find(p).is_some_and(|i| {
                let rhs = l[i + p.len()..].trim_start_matches("kt_time::");
                !rhs.starts_with("TEST_WAIT") && !rhs.starts_with("test_deadline")
            })
        });
        bounded || (l.contains("thread_ns()") && !l.trim_start().starts_with("//") && !l.contains("use "))
    };
    let mut seen = Vec::new();
    let mut bad = Vec::new();
    for f in files {
        let rel = f.strip_prefix(&src).unwrap().to_string_lossy().replace('\\', "/");
        let text = std::fs::read_to_string(&f).unwrap();
        // the guard's own patterns are not clocks
        if rel.ends_with("kt-cli/tests/dist_guard.rs") {
            continue;
        }
        // test code: a file of tests, or what follows a file's first `#[cfg(test)]`
        let whole = rel.contains("/tests/") || rel.ends_with("_tests.rs");
        let from = if whole { 0 } else { text.lines().position(|l| l.starts_with("#[cfg(test)]")).unwrap_or(usize::MAX) };
        let hit = |n: usize, l: &str| clock(l) || (n >= from && test_clock(l));
        for (n, l) in text.lines().enumerate().filter(|(n, l)| hit(*n, l)) {
            match LIMIT_IS_THE_CHECK.iter().find(|(p, w)| *p == rel && l.contains(w)) {
                Some(e) => seen.push(*e),
                None => bad.push(format!("{rel}:{}: {}", n + 1, l.trim())),
            }
        }
    }
    assert!(bad.is_empty(), "a wait bounded by the clock, use kt_time::test_deadline():\n{}", bad.join("\n"));
    for e in LIMIT_IS_THE_CHECK {
        assert!(seen.contains(e), "the list names a limit that is gone: {e:?}");
    }
}

/// t3238 (found-defects 822): the live rig waits for the program's window as a consequence, up to
/// the test's guard. `ui-probe.window()` answers at once and exits when no window is found, so a
/// bare call is a clock limit of zero: every call in `scripts/live` goes through `kt_live.the_window`
/// or stands in a `try` that catches the exit; the start waits (`_wait_window`, the stand's first
/// frame and its settled geometry) are bounded by `TEST_DEADLINE`, not by a number of seconds.
#[test]
fn t3238_the_live_rig_waits_for_the_window() {
    let dir = repo().join("src/scripts/live");
    let mut bare = Vec::new();
    for e in std::fs::read_dir(&dir).unwrap() {
        let p = e.unwrap().path();
        if p.extension().and_then(|x| x.to_str()) != Some("py") {
            continue;
        }
        let text = std::fs::read_to_string(&p).unwrap();
        let lines: Vec<&str> = text.lines().collect();
        let mut in_door = false;
        for (i, l) in lines.iter().enumerate() {
            if l.starts_with("def ") {
                in_door = l.starts_with("def the_window(");
            }
            let code = l.split('#').next().unwrap_or("");
            // prose names the call in backticks (a docstring): not a call
            if !code.contains("probe.window()") || code.contains("`probe.window()`") || in_door {
                continue;
            }
            let before = lines[i.saturating_sub(3)..i].iter().any(|b| b.trim_start().starts_with("try:"));
            let after = lines[i + 1..(i + 6).min(lines.len())].iter().any(|a| a.contains("SystemExit"));
            if !(before && after) {
                bare.push(format!("{}:{}", p.file_name().unwrap().to_string_lossy(), i + 1));
            }
        }
    }
    assert!(bare.is_empty(), "a bare window lookup in the live rig (use kt_live.the_window): {bare:?}");
    let kt_live = std::fs::read_to_string(dir.join("kt_live.py")).unwrap();
    assert!(kt_live.contains("def _wait_window(self, timeout=TEST_DEADLINE)"), "the start wait is not the test's guard");
    let worker = std::fs::read_to_string(dir.join("worker.py")).unwrap();
    assert_eq!(worker.matches("deadline = time.time() + TEST_DEADLINE").count(), 2, "the stand's start waits are not the test's guard");
}

/// t3239 (found-defects 824): a live wait that finds no window names why and ends at once when the
/// program cannot bring one. `_why` is run on stand-ins with no display: a process that ended is
/// dead with its code; a supervisor whose child ended is dead (the crash window is not the
/// program's); a live one with no askable X server is "still starting". The stand and `kt_live`
/// ask `_why.dead` in every wait for the window and print the start line (display, pid, log).
/// Found-defects 1212: a child in its death reads dead at every ask — the wait asks again the
/// moment it ends, as a stand does when it reports, and the letters of `/proc` a process dies
/// through are named here; a failed ask kills its supervisor, or the test waits its 30 s out.
#[test]
fn t3239_a_window_wait_names_why_and_ends_on_a_dead_program() {
    let dir = repo().join("src/scripts/live");
    let texts = || {
        let worker = std::fs::read_to_string(dir.join("worker.py")).unwrap();
        let kt_live = std::fs::read_to_string(dir.join("kt_live.py")).unwrap();
        for (name, text) in [("worker.py", &worker), ("kt_live.py", &kt_live)] {
            assert!(text.contains("_why.dead("), "{name} does not end its window wait on a dead program");
            assert!(text.contains("_why.start_line("), "{name} does not print its start line");
        }
    };
    // the stand-ins are the live rig's own: Unix processes started by python3, a display asked of an X server. The rig
    // runs on Linux; under Windows (wine and a runner alike) python3 is not on the PATH and there is no `sh` — the
    // stand-ins are skipped there with this reason, the rig's texts are read everywhere (found-defects 1193)
    if !cfg!(target_os = "linux") {
        eprintln!("skipped: the live rig's stand-ins (python3, sh, an X display) run on Linux only");
        texts();
        return;
    }
    let script = r#"
import subprocess, sys, time
sys.path.insert(0, sys.argv[1])
import _why
log = sys.argv[2]
open(log, "w").write("\nfirst line of the program\nsecond\n")
p = subprocess.Popen(["sh", "-c", "exit 3"]); p.wait()
seen = []
assert _why.dead(p, seen), "an ended program is not dead"
s = _why.state(":9999", p, log, seen)
assert "ended (code 3)" in s and "first line of the program" in s, s
# the letters /proc/<pid>/stat reads a dead process in (found-defects 1212): named here, so the cure cannot be undone unnoticed
assert all(_why._dead(c) for c in "ZXx") and not any(_why._dead(c) for c in "RSDtTIPW"), "a dead letter read alive, or a live one read dead"
sup = subprocess.Popen(["sh", "-c", "sleep 30 & wait; exec sleep 30"])
try:
    deadline = time.time() + 600
    seen = []
    while not seen and time.time() < deadline:
        _why.dead(sup, seen); time.sleep(0.05)
    assert seen, "the child was never seen"
    s = _why.state(":9999", sup, log, seen)
    assert "still starting" in s, s
    subprocess.run(["kill", str(seen[0])])
    # the wait asks, and asks once more the moment it ends - as a stand does when it reports; a child in its death
    # must read dead at every ask (found-defects 1212: the second ask met `X` and the test failed)
    while not _why.dead(sup, seen) and time.time() < deadline:
        time.sleep(0.05)
    assert _why.dead(sup, seen), "a supervisor whose child ended is not dead"
    assert "editor process ended" in _why.state(":9999", sup, log, seen)
finally:
    # a failed ask must not leave the supervisor behind: after its exec it is `sleep 30`, and it holds this
    # process's pipes, which the test waits on for its whole life (30 s a red, and a stand-in left on the machine)
    sup.kill(); sup.wait()
print("ok")
"#;
    let log = std::env::temp_dir().join(format!("t3239-{}.log", std::process::id()));
    let out = std::process::Command::new("python3")
        .args(["-c", script, dir.to_str().unwrap(), log.to_str().unwrap()])
        .output()
        .expect("python3");
    let _ = std::fs::remove_file(&log);
    assert!(out.status.success(), "{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
    texts();
}

/// Test t3633 (found-defects 989): the showcase is cut from a list of sources by name. `fixtures/out` is the conformance
/// tests' pool and grows with every change that needs a file; copied whole, the HDR fixtures (2 s each) became the
/// showcase's montage and every live scenario that looks for a 4-second event found none. Both copiers read
/// `fixtures/showcase-sources.txt`, no script or test copies the pool by extension, and every listed name is one gen.sh
/// makes.
#[test]
fn t3633_the_showcase_is_cut_from_a_named_list() {
    let src = repo().join("src");
    let list = std::fs::read_to_string(src.join("fixtures/showcase-sources.txt")).unwrap();
    let names: Vec<&str> = list.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')).collect();
    assert!(names.len() >= 4, "the list names {names:?}");
    let gen_sh = std::fs::read_to_string(src.join("fixtures/gen.sh")).unwrap();
    for n in &names {
        assert!(gen_sh.contains(n), "{n} is listed but gen.sh does not make it");
    }
    for (file, reads) in [
        ("scripts/live/readme_shots.py", "showcase-sources.txt"),
        ("apps/kt-cli/tests/cli.rs", "showcase-sources.txt"),
    ] {
        let text = std::fs::read_to_string(src.join(file)).unwrap();
        assert!(text.contains(reads), "{file} does not read the list");
    }
    // nothing copies the pool by extension: a scenario or a test that globs `out/` takes every future fixture with it
    let mut bad = Vec::new();
    let globs = [r#"endswith(".mp4")"#, r#"x == "mp4""#];
    for dir in ["scripts", "apps/kt-cli/tests", "apps/kt-app/src"] {
        let mut stack = vec![src.join(dir)];
        while let Some(d) = stack.pop() {
            for e in std::fs::read_dir(&d).unwrap().flatten() {
                let p = e.path();
                if p.is_dir() {
                    stack.push(p);
                } else if p.extension().is_some_and(|x| x == "py" || x == "rs" || x == "sh") && !p.ends_with("dist_guard.rs") {
                    let text = std::fs::read_to_string(&p).unwrap_or_default();
                    if text.contains("fixtures") && globs.iter().any(|g| text.contains(g)) {
                        bad.push(p.strip_prefix(&src).unwrap().display().to_string());
                    }
                }
            }
        }
    }
    assert!(bad.is_empty(), "copies the fixture pool by extension: {bad:?}");
}

/// Test t4117 (rest-is-said D1, design Risks): every thread the product starts by name is an actor of `kt_time::rest`, or
/// stands here with the reason it is none. A thread forgotten makes `rest::reached` say rest too early, as before.
#[test]
fn t4117_every_named_thread_is_an_actor_or_says_why_not() {
    const NOT_ACTORS: &[(&str, &str)] = &[
        ("trace-writer", "recording is not work: the trace's own state, outside the rest's epoch"),
        ("audio-wall", "the live stand's sound device (found-defects 1176): a device's callback, asleep with no clock on a pause"),
        ("copy-make", "a lowered leaf of source-copies for one copy's make (background-during-play D6): its parent's actor says the work, and it ends with it"),
        ("load-watch", "its second is its design; it records nothing at rest"),
        ("audio-drop", "a drop handed off the render thread; it ends"),
        ("app-drop", "a closed project's drop; it ends"),
        ("journal", "writes what others did; never wakes by itself"),
        ("tele-journal", "writes what others did; never wakes by itself"),
        ("kt-telemetry", "sends what others did, by the person's consent; never wakes by itself"),
        ("small-files", "writes what others asked; never wakes by itself"),
        ("map-watch", "waits on the system's notice of a mapping; asks no work of the program"),
        ("kt-update-check", "one fetch at the start; it ends"),
        ("exit-watch", "the close's bound"),
        ("fault-watchdog", "the fault record's bound (found-defects 860): behind KT_FAULT_RECORD, it ends the process if the handler stands for 20 s; it takes no work"),
        ("close-", "the close's own writes"),
        ("offline-park", "the close's"),
        ("live-", "the live bench's"),
        ("t2084-fault", "a test's"),
        ("t2740-holder", "a test's"),
        ("t4682-never-parks", "a test's: the catcher's own (found-defects 1219), by hand with KT_FAULT_RECORD=1; it dies at once"),
        ("kt-cli-probe", "kt-cli's own measurement"),
    ];
    let root = repo().join("src");
    let mut files = Vec::new();
    let mut walk = vec![root.join("libs"), root.join("apps"), root.join("plugins")];
    while let Some(d) = walk.pop() {
        for e in std::fs::read_dir(&d).unwrap().flatten() {
            let p = e.path();
            let name = p.file_name().unwrap().to_string_lossy().into_owned();
            if p.is_dir() && name != "tests" && name != "target" && name != "vendor" {
                walk.push(p);
            } else if name.ends_with(".rs") && !name.ends_with("_tests.rs") && name != "tests.rs" {
                files.push(p);
            }
        }
    }
    // the product's part of a file: up to its first test module at zero indentation
    let text = |p: &std::path::Path| {
        let s = std::fs::read_to_string(p).unwrap();
        s.find("\n#[cfg(test)]").map_or(s.clone(), |i| s[..i].to_string())
    };
    let literal = |s: &str, at: usize| -> Option<String> {
        let rest = &s[at..];
        let q = rest.find('"')?;
        let body = &rest[q + 1..];
        let end = body.find(|c| c == '"' || c == '{')?;
        Some(body[..end].to_string())
    };
    let mut actors = Vec::new();
    // each actor with the product text of the file it is made in: its priority class is asked there
    let mut actor_files: Vec<(String, String)> = Vec::new();
    let mut threads = Vec::new();
    for p in &files {
        let s = text(p);
        let mut i = 0;
        while let Some(j) = s[i..].find("rest::Actor::new(") {
            let at = i + j + "rest::Actor::new(".len();
            if let Some(n) = literal(&s, at) {
                actor_files.push((n.clone(), s.clone()));
                actors.push(n);
            }
            i = at;
        }
        let mut i = 0;
        while let Some(j) = s[i..].find("thread::Builder::new()") {
            let at = i + j;
            let window = &s[at..(at + 200).min(s.len())];
            let rel = p.strip_prefix(&root).unwrap().display().to_string();
            match window.find(".name(") {
                Some(k) if window[k..].starts_with(".name(\"") || window[k..].starts_with(".name(format!(\"") => {
                    threads.push((literal(window, k).unwrap(), rel));
                }
                // a name made at run time: its file must hold an actor
                _ => threads.push((format!("<{rel}>"), rel)),
            }
            i = at + 1;
        }
    }
    let mut missing = Vec::new();
    for (name, file) in &threads {
        let registered = if name.starts_with('<') {
            files.iter().any(|p| p.ends_with(file) && text(p).contains("rest::Actor::new("))
        } else {
            // the same literal, both cut at a `format!` hole: a prefix ("render-cache") covered more than it names (the
            // review of 666d2620, LOW 9)
            actors.iter().any(|a| !a.is_empty() && name == a)
                // a reason given for a family says so by its trailing dash ("live-": every live bench thread)
                || NOT_ACTORS.iter().any(|(n, _)| name == n || (n.ends_with('-') && name.starts_with(n)))
        };
        if !registered {
            missing.push(format!("{name} ({file})"));
        }
    }
    assert!(threads.len() > 20, "scene guard: {} named threads found", threads.len());
    assert!(missing.is_empty(), "a thread neither an actor nor named with its reason: {missing:#?}");

    // deadline-thread-priority D6 (task 1.4): every actor names its priority class. A thread is lowered only if it is a
    // LEAF: it starts no shared thread, directly or by waking a lazy one (the scheduler's pool, the compute host, a media
    // worker), because on Linux a new thread inherits its creator's nice (heavy_loop's first try; the review of 73b25c86,
    // B1 and B2). t3636's player run reads every thread's nice. "background" and "render" are asked
    // where the actor is made (`Want::Background`, `Want::Render`); the rest say why they stay as they are. A new actor
    // without a row is red: the walk of who competes with the sound cannot fall behind silently.
    const CLASSES: &[(&str, &str)] = &[
        ("audio-render", "render"),
        ("audio-output", "unchanged: it opens the device and asks real time for the callback's thread (Want::Device)"),
        ("prefetch", "unchanged: it feeds the render; raised, it would compete with what it feeds"),
        ("media-worker-", "unchanged: one thread serves playback and background requests alike"),
        ("sched-", "unchanged: the normal pool runs now, answer, near and offline (background-during-play D2)"),
        ("sched-low-", "lowered by Want::Pool (CPU and idle I/O) at each worker's start: the pausable classes run there (background-during-play D2)"),
        ("sched-queue", "unchanged: a queue, no thread"),
        ("preview-compose", "unchanged: a late frame is skipped, the sound is not (the owner's rule)"),
        ("engine-build", "unchanged: an edit's build, off the UI"),
        ("geom-dump", "unchanged: the live bench's dump"),
        ("offline-engine", "unchanged: builds the slow route's engine once"),
        ("render-cache", "unchanged: the prerender wakes shared threads (the scheduler's pool, the compute host, workers' spans) that would inherit its nice"),
        ("render-cache-read", "unchanged: it decodes the disk tier's moments the preview restores, which a composite waits on"),
        ("source-copies", "unchanged: a swap starts the source's media worker, which serves playback and would inherit its nice"),
        ("job-", "unchanged: an export, a clipboard read, a download — what a person waits for; the export's threads inherit its priority"),
        ("fonts", "background"),
        ("kt-poster-load", "background"),
        ("mix-disk", "background"),
        ("render-cache-write", "background"),
        ("wand-follow", "background"),
        ("front-prewarm", "unchanged: it may make a device, whose driver threads inherit its priority and serve the preview"),
        ("pipeline-warm", "unchanged: a driver compiles on it and may start threads that inherit its priority"),
        ("pass-times", "unchanged: it times the display device's passes; a lowered one would time the wrong device"),
        ("compute-open", "unchanged: it opens the compute device, whose driver threads inherit its priority"),
        ("compute-warm", "unchanged: it opens and warms the compute device, whose driver threads inherit its priority"),
        ("t4678", "a test's: kt-time's fault tests sit in the file's Windows half, ahead of its first test module at zero indentation"),
        ("com-anchor", "unchanged (Windows alone): it holds COM's multithreaded apartment for the process's life and parks at once (found-defects 1216); nothing to lower"),
        ("t4682-hand", "a test's: the catcher's own, it parks once for the record (found-defects 1219)"),
        ("t4680-early", "a test's: the catcher's own"),
        ("t4680-later", "a test's: the catcher's own"),
    ];
    let mut unclassed = Vec::new();
    for (name, text) in &actor_files {
        match CLASSES.iter().find(|(n, _)| n == name).map(|(_, c)| *c) {
            None => unclassed.push(format!("{name}: no priority class")),
            Some("background") if !text.contains("Want::Background") => unclassed.push(format!("{name}: background, never asked")),
            Some("render") if !text.contains("Want::Render") => unclassed.push(format!("{name}: render, never asked")),
            _ => {}
        }
    }
    assert!(unclassed.is_empty(), "{unclassed:#?}");
}

/// Test t4122 (rest-is-said D5): a red run's message survives the green run after it. `scripts/red.sh` copies the
/// junit of a run with one failure; a green run then overwrites nextest's file; the copy still holds the test's
/// name and its assertion, and the script printed them.
#[test]
fn t4122_a_reds_message_survives_the_rerun() {
    if cfg!(windows) {
        return;
    }
    let dir = std::env::temp_dir().join(format!("kt-t4122-{}", std::process::id()));
    let junit = dir.join("nextest/default/junit.xml");
    std::fs::create_dir_all(junit.parent().unwrap()).unwrap();
    let red = r#"<?xml version="1.0" encoding="UTF-8"?><testsuites><testsuite name="kt-engine::mix_player"><testcase name="t1935_covered_loop_replays" classname="kt-engine::mix_player"><failure message="test failed">thread 't1935' panicked at libs/kt-engine/tests/mix_player.rs:149:9:
assertion `left == right` failed: the sound stopped (a rebuild took 902ms)</failure></testcase></testsuite></testsuites>"#;
    std::fs::write(&junit, red).unwrap();
    let out = Command::new("bash").arg(repo().join("src/scripts/red.sh")).env("KT_TARGET", &dir).output().unwrap();
    let said = String::from_utf8_lossy(&out.stdout).into_owned();
    assert!(out.status.success(), "{said}{}", String::from_utf8_lossy(&out.stderr));
    assert!(said.contains("t1935_covered_loop_replays") && said.contains("the sound stopped"), "{said}");
    // the green run after it
    std::fs::write(&junit, r#"<?xml version="1.0"?><testsuites><testsuite name="x"><testcase name="ok"/></testsuite></testsuites>"#).unwrap();
    let kept: Vec<_> = std::fs::read_dir(dir.join("reds")).unwrap().flatten().collect();
    assert_eq!(kept.len(), 1);
    let text = std::fs::read_to_string(kept[0].path()).unwrap();
    assert!(text.contains("t1935_covered_loop_replays") && text.contains("the sound stopped"), "{text}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// t3675 (stage 28, the second-try journal; spec-engine's F1; the acknowledgement moved into the scenario's own
/// file by docs-rulebook, 2027-01-02 — no list of defects is kept): a live scenario green only on its lone retry
/// fails `second-tries.py` until a comment line of its own file under `src/scripts/live/` says "second try" AND
/// that run (the commit or the time of its journal line). An old line about the same scenario does not cover a new
/// second try; a line in another scenario's file covers nothing; an empty journal passes. finish.sh runs the check
/// after the live stage, so an unrecorded first-try red no longer passes in silence.
#[test]
fn t3675_a_second_try_without_its_acknowledgement_fails_the_check() {
    if cfg!(windows) {
        eprintln!("t3675 skipped on Windows: a repository guard run by python3; it runs in the Linux job");
        return;
    }
    let dir = std::env::temp_dir().join(format!("kt-t3675-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let (journal, live) = (dir.join("second-tries.txt"), dir.join("live"));
    std::fs::create_dir_all(&live).unwrap();
    // the scenario files the journal can name: `space_hold.py` gets the lines under test, `journal.py` another's
    std::fs::write(live.join("journal.py"), "").unwrap();
    let run = |text: &str, lines: &str| {
        std::fs::write(&journal, text).unwrap();
        std::fs::write(live.join("space_hold.py"), lines).unwrap();
        Command::new("python3")
            .arg(repo().join("src/scripts/second-tries.py"))
            .arg(&journal)
            .arg("--live")
            .arg(&live)
            .output()
            .expect("python3 for the second-try check")
    };
    let old = "# Second try of stage 27 (b4bd621d): the device's open.\n";
    let try_ = "space_hold\t2026-12-08T10:00:00Z\tabc1234\t/x/first-try\n";
    // the same scenario, an old acknowledgement, a new second try: not acknowledged (F1)
    let out = run(try_, old);
    assert!(!out.status.success(), "an old line covered a new second try");
    assert!(String::from_utf8_lossy(&out.stderr).contains("space_hold"), "the check names the unacknowledged scenario");
    // a line naming the run's commit, or its time, acknowledges it
    let by_commit = format!("{old}# Second try at abc1234: the device's open\n");
    assert!(run(try_, &by_commit).status.success(), "a line naming the run's commit did not acknowledge it");
    let by_time = format!("{old}# Second try 2026-12-08T10:00:00Z: the device's open\n");
    assert!(run(try_, &by_time).status.success(), "a line naming the run's time did not acknowledge it");
    // the run named in another scenario's file: not acknowledged
    std::fs::write(live.join("journal.py"), "# Second try at abc1234\n").unwrap();
    assert!(!run(try_, old).status.success(), "a line in another scenario's file acknowledged this one");
    assert!(run("", old).status.success(), "an empty journal failed");
    let _ = std::fs::remove_dir_all(&dir);
}

/// t3683 (found-defects 1161, spec-engine's M1 on d28cc2d0): `live-check.sh` warns when the disk is under the cache
/// folders' reserve by the same rule the folder keeps (`RESERVE` and a fiftieth of the disk in kt-media
/// `cache_folder.rs`): a change of either without the other would make the warning silently wrong.
#[test]
fn t3683_live_check_warns_by_the_folders_own_reserve() {
    let src = std::fs::read_to_string(repo().join("src/libs/kt-media/src/cache_folder.rs")).unwrap();
    let script = std::fs::read_to_string(repo().join("src/scripts/live-check.sh")).unwrap();
    let reserve = src
        .lines()
        .find_map(|l| l.trim().strip_prefix("const RESERVE: u64 = ").map(|v| v.trim_end_matches(';').replace('_', "")))
        .expect("RESERVE in cache_folder.rs");
    assert!(src.contains("RESERVE.max(total / 50)"), "the folder's rule changed: a fiftieth of the disk is gone; update live-check.sh");
    assert!(script.contains("reserve=$((size / 50))"), "live-check.sh no longer takes a fiftieth of the disk");
    assert!(
        script.contains(&format!("[ \"$reserve\" -lt {reserve} ] && reserve={reserve}")),
        "live-check.sh's floor is not the folder's RESERVE ({reserve})"
    );
}

/// t3685 (found-defects 849, the owner's kkt-26.12.09 K1: the machine went down out of memory twice): every heavy script
/// runs itself through `heavy.sh` before its first command, and `heavy.sh` bounds the run in a systemd user slice with
/// runtime properties only (a drop-in under /run; nothing written into ~/.config), a ceiling for all heavy work and one
/// per session, no swap.
#[test]
fn t3685_heavy_scripts_run_inside_the_memory_bound() {
    let scripts = repo().join("src/scripts");
    let wrap = r#"[ -n "${KT_HEAVY_INSIDE:-}" ] || exec "$(dirname "$0")/heavy.sh" "$0" "$@""#;
    for name in ["finish.sh", "live-check.sh", "release-build.sh", "ffmpeg-test.sh", "windows-test.sh", "flatpak-build.sh"] {
        let text = std::fs::read_to_string(scripts.join(name)).unwrap();
        let at = text.find(wrap).unwrap_or_else(|| panic!("{name} does not run itself through heavy.sh"));
        let first = text.lines().position(|l| !l.is_empty() && !l.starts_with('#')).unwrap();
        let wrap_line = text[..at].lines().count();
        assert_eq!(wrap_line, first, "{name}: a command runs before it enters the memory bound");
    }
    let heavy = std::fs::read_to_string(scripts.join("heavy.sh")).unwrap();
    for must in ["set-property --runtime kinetren-heavy.slice", "MemorySwapMax=0", "systemd-run --user --scope", "--slice=\"$slice\"", "KT_SESSION_MAX"] {
        assert!(heavy.contains(must), "heavy.sh lost `{must}`");
    }
    assert!(!heavy.contains(".config"), "heavy.sh writes into ~/.config: runtime properties only");
    // the container gate (`--yield`) waits for the slice's WORK — anonymous and shared memory, the dirty pages and
    // the kernel's part, read from the cgroup's `memory.stat` — and reads `MemoryCurrent` only where that file is
    // not readable: `MemoryCurrent` is nearly all page cache, and a gate on it refused every container stage for
    // an hour while the slice held 1 MB of work (found-defects 1048)
    let gate = heavy.find("slice_work_kb() {").unwrap_or_else(|| panic!("heavy.sh lost the container gate's slice_work_kb"));
    let gate = &heavy[gate..];
    let stat = gate.find("/memory.stat").unwrap_or_else(|| panic!("the container gate no longer reads the slice's work from memory.stat"));
    let work = gate.find("\"anon shmem ").unwrap_or_else(|| panic!("the container gate's work no longer counts anonymous and shared memory"));
    let current = gate.find("-p MemoryCurrent").unwrap_or_else(|| panic!("heavy.sh lost the MemoryCurrent fallback of the gate"));
    assert!(stat < current && work < current, "heavy.sh's container gate reads `MemoryCurrent` before the slice's work: page cache would shut it again (found-defects 1048)");
    assert!(heavy.contains("now=$(slice_work_kb)"), "the container gate's loop no longer asks the slice's work");
    // the system's Docker runs a container outside the user slice (the review's F1): each docker run is bounded by its
    // own --memory and --memory-swap, and the heavy slice gives that much up while it runs
    for name in ["ffmpeg-test.sh", "windows-test.sh", "aarch64-test.sh"] {
        let text = std::fs::read_to_string(scripts.join(name)).unwrap();
        for (n, l) in text.lines().enumerate().filter(|(_, l)| l.contains("docker run")) {
            assert!(
                l.contains("--yield \"$CMAX\" docker run"),
                "{name}:{}: a docker run outside heavy.sh --yield",
                n + 1
            );
            assert!(l.contains("--memory=\"$CMAX\"") && l.contains("--memory-swap=\"$CMAX\""), "{name}:{}: a docker run with no memory bound", n + 1);
        }
    }
}

/// t3686 (found-defects 850, the owner's kkt-26.12.09 K3: the stages' tests pass and the CI's fail): every environment variable the CI's jobs set, and every one the container scripts pass in, is named here
/// with the reason it differs from the stage's finish.sh, or is the same. A `CARGO_PROFILE_*` is never one of them: the
/// CI built another profile (`debug = 0`) and the crash-report tests were red there and green here.
#[test]
fn t3686_the_cis_configuration_differs_from_the_stage_only_by_named_reasons() {
    const NAMED: &[(&str, &str)] = &[
        ("RUST_TOOLCHAIN", "the runner installs this toolchain; the stage uses rust-toolchain's pin, the same version (dist-check.py)"),
        ("RUSTFLAGS", "empty: the runner and the containers have no mold, which src/.cargo/config.toml links with"),
        ("CARGO_INCREMENTAL", "0: a clean build per CI run, incremental state helps nobody there; the result is the same code"),
        ("CARGO_TERM_COLOR", "the log's colours only"),
        ("CARGO_TARGET_DIR", "the containers build into their own target beside the host's"),
        ("HOME", "the containers run as the host's user with no home of their own"),
        ("CARGO_BUILD_JOBS", "the container's jobs follow the session's memory bound, as heavy.sh sets them on the host (the review's F3)"),
        ("NEXTEST_TEST_THREADS", "the container's test threads follow the session's memory bound, as on the host (the review's F3)"),
        ("KT_REQUIRE_GPU", "a missing video device is a red, not a skip; the stage's machine has its device"),
        ("KT_EXPECT_FFMPEG_MAJOR", "the FFmpeg 9 job checks that 9 is what loaded (t865); the stage loads the system's"),
        ("KT_FFMPEG_TEST_IMAGE_READY", "the CI loaded the image from its cache; the stage builds or reuses it"),
        ("KT_FFMPEG_WIN_DIR", "the Windows job's FFmpeg folder inside the container"),
        ("KT_PRINT_DIFF", "only: arm-build's instrument measures — every comparison prints its distance to the reference and judges nothing (determinism-relaxed D2); the stage judges"),
        ("KINETREN_FFMPEG_DIR", "the Windows job's FFmpeg folder as the program looks for it"),
        ("WINEPREFIX", "the Windows tests' wine prefix inside the container"),
        ("WGPU_BACKEND", "the Windows job under wine: the backend wine's software device takes"),
        ("KT_FLATPAK_CCACHE", "the Flatpak job's compiler cache"),
        ("KT_FAULT_RECORD", "1: the Windows job's tests record a native death in their own stderr before it goes on — WER kept nothing on the runner (found-defects 860); the finish stage sets it as the job does (found-defects 1363)"),
    ];
    let named = |k: &str| NAMED.iter().any(|(n, _)| *n == k);
    let ci = std::fs::read_to_string(repo().join(".github/workflows/ci.yml")).unwrap();
    let mut keys = Vec::new();
    let mut block: Option<usize> = None;
    for l in ci.lines() {
        let ind = l.len() - l.trim_start().len();
        if l.trim_start().starts_with("env:") {
            block = Some(ind);
            continue;
        }
        if let Some(b) = block {
            let t = l.trim_start();
            if t.is_empty() || t.starts_with('#') {
                continue;
            }
            if ind <= b || t.starts_with('-') {
                block = None;
            } else if let Some((k, _)) = t.split_once(':') {
                keys.push(k.to_string());
            }
        }
    }
    for script in ["src/scripts/ffmpeg-test.sh", "src/scripts/windows-test.sh", "src/scripts/aarch64-test.sh"] {
        let text = std::fs::read_to_string(repo().join(script)).unwrap();
        for part in text.split(" -e ").skip(1) {
            let k: String = part.chars().take_while(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || *c == '_').collect();
            if !k.is_empty() {
                keys.push(k);
            }
        }
    }
    assert!(keys.iter().any(|k| k == "RUSTFLAGS"), "scene guard: the CI's env was read");
    for k in &keys {
        assert!(!k.starts_with("CARGO_PROFILE_"), "the CI or a container sets {k}: another profile than the stage's");
        assert!(named(k), "the CI or a container sets {k}, which differs from the stage for no named reason");
    }
    // found-defects 1363: the stage «Windows tests under wine (the CI's windows job)» sets the job's catcher variable as
    // the job does — the stage reproduces the job's environment, not its tests alone
    let finish = std::fs::read_to_string(repo().join("src/scripts/finish.sh")).unwrap();
    assert!(
        finish.contains(r#"env "KT_FAULT_RECORD=${KT_FAULT_RECORD:-1}" "./scripts/$script""#),
        "finish.sh's windows stage does not set KT_FAULT_RECORD=1 as the job does (found-defects 1363)"
    );
}

// The steps of the picture job by name (t4645 takes them out and moves them by these), and the
// windows-build step that fetches FFmpeg for Windows into the artifact (the pin's place since the
// CDN fetch left the windows-latest jobs, the 2026-12-27 survey).
const WP_REGISTRATION: &str = "Lavapipe's manifest where the loader looks for an administrator";
const WP_VULKANINFO: &str = "The loader's own words (lavapipe is listed)";
const WP_UNPACK: &str = "Unpack the archive where the guard and the tests read it";
const WP_LOADER: &str = "The loader the tests will load, beside their executables";
const WP_TESTS: &str = "The picture tests on Vulkan";
const WP_FFMPEG: &str = "The pinned FFmpeg build from the artifact (sums checked, as windows-test takes it)";
const WP_UPLOAD: &str = "Upload the logs";
const WB_FFMPEG: &str = "The pinned FFmpeg build for Windows (gyan.dev 9.0.2, hash checked)";
/// A drift of the workflow, the edit that makes it and the words with which the guard names it.
type Drift = (&'static str, fn(&Path), &'static str);

/// A step's first line, by its name.
fn step_head(name: &str) -> String {
    format!("      - name: {name}\n")
}

/// Where a step of the workflow starts and where the next one does: the blank line between two
/// steps belongs to the first.
fn step_span(ci: &str, name: &str) -> (usize, usize) {
    const MARK: &str = "      - ";
    let head = step_head(name);
    let at = ci
        .find(&head)
        .unwrap_or_else(|| panic!("ci.yml has no step named {name:?}: update the case"));
    let next = format!("\n{MARK}");
    let end = ci[at + MARK.len()..]
        .find(&next)
        .map_or(ci.len(), |i| at + MARK.len() + i + 1);
    (at, end)
}

/// The step `name` is taken out of the copy's workflow (t4645: the registration or a probe gone).
fn remove_step(dir: &Path, name: &str) {
    let p = dir.join(CI);
    let ci = std::fs::read_to_string(&p).unwrap();
    let (at, end) = step_span(&ci, name);
    std::fs::write(&p, [&ci[..at], &ci[end..]].concat()).unwrap();
}

/// The step `name` stands after the step `after` in the copy's workflow (t4645: after the tests).
fn step_after(dir: &Path, name: &str, after: &str) {
    let p = dir.join(CI);
    let ci = std::fs::read_to_string(&p).unwrap();
    let (at, end) = step_span(&ci, name);
    let block = ci[at..end].to_string();
    let ci = [&ci[..at], &ci[end..]].concat();
    let end = step_span(&ci, after).1;
    std::fs::write(&p, [&ci[..end], &block, &ci[end..]].concat()).unwrap();
}

/// The first run's own line is back after the PATH line: a driver named by a variable
/// (found-defects 855).
fn driver_by_variable(dir: &Path, var: &str) {
    let path_line = "          echo \"$(cygpath -w \"$PWD/vk\")\" >> \"$GITHUB_PATH\"\n";
    let line = format!(
        "          echo \"{var}=$(cygpath -w \"$PWD/vk/lvp_icd.x86_64.json\")\" >> \"$GITHUB_ENV\"\n"
    );
    edit(dir, CI, path_line, &format!("{path_line}{line}"));
}

/// The first `from` after `anchor` in the file is replaced: the picture job's copy of a line the
/// `windows-test` job has too (t4645: FFmpeg's pin and the folder its tests are told).
fn edit_after(dir: &Path, file: &str, anchor: &str, from: &str, to: &str) {
    let p = dir.join(file);
    let text = std::fs::read_to_string(&p).unwrap();
    let head = text
        .find(anchor)
        .unwrap_or_else(|| panic!("{file} no longer contains {anchor:?}: update the case"));
    let at = text[head..]
        .find(from)
        .unwrap_or_else(|| panic!("{file} has no {from:?} after {anchor:?}: update the case"));
    let at = head + at;
    std::fs::write(&p, [&text[..at], to, &text[at + from.len()..]].concat()).unwrap();
}

/// t4645 (windows-picture-icd-registry, distribution): the picture job of Windows names lavapipe
/// to the loader where an administrator's process reads it, and takes FFmpeg for Windows from the
/// windows-tests artifact, checked by the sums it travels with. GitHub's runner runs the job with
/// an administrator's token, and the
/// loader of the pin gives such a process none of `VK_DRIVER_FILES`; and the job's filter takes
/// `package(kt-media)`, whose tests need FFmpeg (found-defects 855: the job's first run was red by
/// both — 155 tests on the adapter, 32 on `FFmpeg not found`). Each class of drift is red on a copy
/// — a driver named by a variable again, the registration gone, of another shape, in another shell
/// or after the tests, either probe gone, weakened or after the tests, the FFmpeg step gone, after
/// the tests, of another pin or another folder, its folder not named to the tests — and the job as
/// its first run had it is red. And the job is off the push pipeline (owner, 2026-12-27: «let's
/// move it over»): the nightly (`schedule`, 03:00 UTC) and a manual `workflow_dispatch` are its only
/// two doors — the gate back on the job, the cron or the dispatch gone from `on:` is red. The logs the steps write are the logs the upload step takes: a
/// step with no working directory writes `../x.log` one above the workspace, where nothing reads
/// it. A comment's words are not a check met: `registration-not-cmd` leaves `shell: cmd` quoted in
/// the step's comment, `copy-removed` leaves the step's own words about the copy.
#[test]
fn t4645_guard_catches_the_windows_picture_drift() {
    if cfg!(windows) {
        eprintln!("t4645 skipped on Windows: a repository guard run by python3; it runs in the Linux job");
        return;
    }
    // the anchors of the anchors (the review's W-4): `step_span` finds the FIRST match of a step's head line
    // in the whole file, so a head line that occurs twice would silently bind the wrong job's step — every
    // name these cases anchor on must occur in `ci.yml` exactly once.
    let ci = std::fs::read_to_string(repo().join(".github/workflows/ci.yml")).unwrap();
    const ANCHORS: [&str; 12] = [
        WP_REGISTRATION,
        WP_VULKANINFO,
        WP_UNPACK,
        WP_LOADER,
        WP_TESTS,
        WP_FFMPEG,
        WP_UPLOAD,
        WB_FFMPEG,
        WT_DUMPS,
        WT_TESTS,
        WT_SEEN,
        WT_UPLOAD,
    ];
    for name in ANCHORS {
        let head = step_head(name);
        let count = ci.matches(&head).count();
        assert_eq!(count, 1, "the anchor {name:?} occurs {count} times in ci.yml: step_span takes the first match — a second one would bind the wrong job's step");
    }
    const REGISTERED: &str = "the windows-picture job registers lavapipe's manifest in \
        `HKLM\\SOFTWARE\\Khronos\\Vulkan\\Drivers` by a `reg add` before its tests";
    const WORDS: &str = "the windows-picture job runs `vulkaninfo.exe --summary` with \
        `VK_LOADER_DEBUG=error,warn` before its tests";
    const BESIDE_THEIRS: &str = "the windows-picture job moves the junction up (`mklink /J D:\\kt`, what `--workspace-remap` names — its root manifest must exist), unpacks the archive BEFORE its loader guard (`mkdir -p bin/extracted` — nextest makes no destination folder — then `nextest list --archive-file … --extract-to bin/extracted --extract-overwrite --workspace-remap`), copies its `vulkan-1.dll` beside the tests' executables there (`src\\bin\\extracted\\target\\x86_64-pc-windows-gnu\\debug\\deps`), loads it by its FULL path before its tests, red unless the module loaded is that copy; the tests step re-extracts with `--extract-to bin/extracted --extract-overwrite` (an existing destination without it is an error, and with it the archive's files are rewritten and the copy — which the archive does not hold — stays)";
    const TAKES_FFMPEG: &str = "the windows-picture job takes FFmpeg for Windows from the windows-tests artifact, \
        checked by its sums (`sha256sum -c`) before its tests";
    const NAMES_FFMPEG: &str = "the windows-picture job's tests name FFmpeg's folder by `KT_FFMPEG_WIN_DIR` and \
        `KINETREN_FFMPEG_DIR`";
    const NIGHTLY_ONLY: &str = "the windows-picture job runs on the nightly (`schedule`) and a manual dispatch only, \
        not on `push` or `pull_request`";
    const ON_SCHEDULE: &str = "the workflow's `on:` carries `schedule:` with a cron";
    const ON_DISPATCH: &str = "the workflow's `on:` carries `workflow_dispatch:`";
    const FFMPEG_PIN: &str = ".github/workflows/ci.yml: the Windows FFmpeg pin must be";
    const FFMPEG_WIN_DIR_LINE: &str =
        "          KT_FFMPEG_WIN_DIR: ${{ github.workspace }}\\src\\target\\ffmpeg-win\\9.0.2\n";
    const KINETREN_FFMPEG_DIR_LINE: &str =
        "          KINETREN_FFMPEG_DIR: ${{ github.workspace }}\\src\\target\\ffmpeg-win\\9.0.2\n";
    const WRITES_ITS_LOG: &str = "the windows-picture job's vulkaninfo step writes its log by `tee`";
    const LOG_OUTSIDE: &str = "`../vulkaninfo.log` is written by a step and not taken by the upload step";
    const LOG_NOT_TAKEN: &str = "`vulkaninfo.log` is written by a step and not taken by the upload step";
    const TEST_LOG_NOT_TAKEN: &str =
        "`nextest-picture.log` is written by a step and not taken by the upload step";
    const LOG_OF_ANOTHER_FOLDER: &str = "`vk/vulkaninfo.log` is written by a step and not taken by the upload step";
    let cases: [Drift; 42] = [
        (
            "job",
            |d| edit(d, CI, "\n  windows-picture:\n", "\n  win-picture:\n"),
            "no `windows-picture` job",
        ),
        (
            "driver-by-variable",
            |d| driver_by_variable(d, "VK_DRIVER_FILES"),
            "the windows-picture job sets `VK_DRIVER_FILES`",
        ),
        (
            "icd-by-variable",
            |d| driver_by_variable(d, "VK_ICD_FILENAMES"),
            "the windows-picture job sets `VK_ICD_FILENAMES`",
        ),
        (
            "add-drivers-by-variable",
            |d| driver_by_variable(d, "VK_ADD_DRIVER_FILES"),
            "the windows-picture job sets `VK_ADD_DRIVER_FILES`",
        ),
        (
            // the tests' own `env:` block is a door too
            "driver-in-the-tests-env",
            |d| {
                edit(
                    d,
                    CI,
                    "          WGPU_BACKEND: vulkan\n",
                    "          WGPU_BACKEND: vulkan\n          VK_DRIVER_FILES: vk\\lvp_icd.x86_64.json\n",
                )
            },
            "the windows-picture job sets `VK_DRIVER_FILES`",
        ),
        ("no-registration", |d| remove_step(d, WP_REGISTRATION), REGISTERED),
        ("registration-after-the-tests", |d| step_after(d, WP_REGISTRATION, WP_TESTS), REGISTERED),
        (
            "registration-not-a-dword-zero",
            |d| edit(d, CI, "/t REG_DWORD /d 0 /f", "/t REG_DWORD /d 1 /f"),
            "the windows-picture job registers the manifest as a `REG_DWORD` 0 whose name is the path",
        ),
        (
            "registration-names-another-manifest",
            |d| {
                edit(
                    d,
                    CI,
                    r#"\vk\lvp_icd.x86_64.json" /t REG_DWORD"#,
                    r#"\vk\other.json" /t REG_DWORD"#,
                )
            },
            "the windows-picture job registers the manifest as a `REG_DWORD` 0 whose name is the path",
        ),
        (
            // `shell: cmd` stays quoted in the step's comment: the guard reads the key, not the words
            "registration-not-cmd",
            |d| edit(d, CI, "        shell: cmd\n        run: reg add", "        run: reg add"),
            "the windows-picture job registers the manifest in a `shell: cmd` step",
        ),
        ("no-vulkaninfo", |d| remove_step(d, WP_VULKANINFO), WORDS),
        (
            "no-vulkaninfo-debug",
            |d| edit(
                d,
                CI,
                "VK_LOADER_DEBUG=error,warn vk/vulkaninfo.exe --summary",
                "vk/vulkaninfo.exe --summary",
            ),
            WORDS,
        ),
        (
            "no-llvmpipe-check",
            |d| edit(d, CI, "grep -q llvmpipe vulkaninfo.log", "grep -q GPU vulkaninfo.log"),
            "the windows-picture job runs `vulkaninfo.exe --summary` with `VK_LOADER_DEBUG=error,warn` \
             before its tests and is red unless `llvmpipe` is listed",
        ),
        ("vulkaninfo-after-the-tests", |d| step_after(d, WP_VULKANINFO, WP_TESTS), WORDS),
        ("no-beside-copy", |d| remove_step(d, WP_LOADER), BESIDE_THEIRS),
        (
            // no mkdir: nextest makes no destination folder ("error canonicalizing destination directory")
            "no-mkdir",
            |d| edit(d, CI, "          mkdir -p bin/extracted\n", ""),
            BESIDE_THEIRS,
        ),
        (
            // the unpack after the loader guard: the guard's folder is not there when the guard reads it
            "unpack-after-the-guard",
            |d| step_after(d, WP_UNPACK, WP_LOADER),
            BESIDE_THEIRS,
        ),
        (
            // the tests step without `--extract-overwrite`: an existing destination is an error
            "tests-without-overwrite",
            |d| {
                edit(
                    d,
                    CI,
                    "cargo nextest run --archive-file target/windows-tests.tar.zst --extract-to bin/extracted --extract-overwrite --workspace-remap /d/kt/src",
                    "cargo nextest run --archive-file target/windows-tests.tar.zst --extract-to bin/extracted --workspace-remap /d/kt/src",
                )
            },
            BESIDE_THEIRS,
        ),
        ("no-unpack", |d| remove_step(d, WP_UNPACK), BESIDE_THEIRS),
        (
            // the tests step without `--extract-to`: the copy lands nowhere the tests' processes see
            "no-extract-to",
            |d| {
                edit(
                    d,
                    CI,
                    "cargo nextest run --archive-file target/windows-tests.tar.zst --extract-to bin/extracted --extract-overwrite --workspace-remap /d/kt/src",
                    "cargo nextest run --archive-file target/windows-tests.tar.zst --workspace-remap /d/kt/src",
                )
            },
            BESIDE_THEIRS,
        ),
        (
            // the copy taken back out: the step's own words stay, the copy is gone
            "copy-removed",
            |d| edit(d, CI, "          Copy-Item $job $deps -Force\n", ""),
            BESIDE_THEIRS,
        ),
        (
            // the destination of the copy renamed: the copy lands beside executables the step does not read
            "copy-elsewhere",
            |d| {
                edit(
                    d,
                    CI,
                    "Copy-Item $job $deps -Force",
                    "Copy-Item $job (Join-Path $env:GITHUB_WORKSPACE 'elsewhere') -Force",
                )
            },
            BESIDE_THEIRS,
        ),
        (
            // the judgement back by the bare name, its comparison gone with it: the guard reads the call,
            // not the step's logic (the runner's System32 wins by a bare name, found-defects 1358)
            "any-loader-passes",
            |d| {
                edit(
                    d,
                    CI,
                    "$h = $k::LoadLibraryExW((Join-Path $first.DirectoryName 'vulkan-1.dll'), [IntPtr]::Zero, 0)",
                    "$h = $k::LoadLibraryExW('vulkan-1.dll', [IntPtr]::Zero, 0)",
                )
            },
            BESIDE_THEIRS,
        ),
        ("loader-after-the-tests", |d| step_after(d, WP_LOADER, WP_TESTS), BESIDE_THEIRS),
        (
            "no-tests-step",
            |d| {
                edit(
                    d,
                    CI,
                    "cargo nextest run --archive-file target/windows-tests.tar.zst --extract-to bin/extracted --extract-overwrite --workspace-remap /d/kt/src",
                    "cargo nextest list --archive-file target/windows-tests.tar.zst --extract-to bin/extracted --extract-overwrite --workspace-remap /d/kt/src",
                )
            },
            "the windows-picture job runs `cargo nextest run`",
        ),
        (
            // the job as its first run had it: the variable, no registration, no probes, no FFmpeg
            "first-run",
            |d| {
                driver_by_variable(d, "VK_DRIVER_FILES");
                remove_step(d, WP_REGISTRATION);
                remove_step(d, WP_VULKANINFO);
                remove_step(d, WP_LOADER);
                remove_step(d, WP_FFMPEG);
                edit_after(d, CI, &step_head(WP_TESTS), FFMPEG_WIN_DIR_LINE, "");
                edit_after(d, CI, &step_head(WP_TESTS), KINETREN_FFMPEG_DIR_LINE, "");
            },
            "the windows-picture job sets `VK_DRIVER_FILES`",
        ),
        // FFmpeg for Windows, as the `windows-test` job takes it: the second cause of the first run
        ("no-ffmpeg", |d| remove_step(d, WP_FFMPEG), TAKES_FFMPEG),
        ("ffmpeg-after-the-tests", |d| step_after(d, WP_FFMPEG, WP_TESTS), TAKES_FFMPEG),
        (
            "no-win-dir",
            |d| edit_after(d, CI, &step_head(WP_TESTS), FFMPEG_WIN_DIR_LINE, ""),
            NAMES_FFMPEG,
        ),
        (
            "no-ffmpeg-dir",
            |d| edit_after(d, CI, &step_head(WP_TESTS), KINETREN_FFMPEG_DIR_LINE, ""),
            NAMES_FFMPEG,
        ),
        (
            // the pin lives where the fetch is: windows-build's step (the 2026-12-27 survey moved
            // the CDN fetch out of the windows-latest jobs)
            "ffmpeg-pin",
            |d| {
                edit_after(
                    d,
                    CI,
                    &step_head(WB_FFMPEG),
                    "packages/ffmpeg-9.0.2-full_build",
                    "packages/ffmpeg-9.0.1-full_build",
                )
            },
            FFMPEG_PIN,
        ),
        (
            "ffmpeg-hash",
            |d| {
                edit_after(
                    d,
                    CI,
                    &step_head(WB_FFMPEG),
                    "echo \"4d2060a8b34a940a",
                    "echo \"5d2060a8b34a940a",
                )
            },
            FFMPEG_PIN,
        ),
        (
            "ffmpeg-another-folder",
            |d| {
                edit_after(
                    d,
                    CI,
                    &step_head(WB_FFMPEG),
                    "-osrc/target/ffmpeg-win/9.0.2 ffmpeg.7z",
                    "-osrc/target/ffmpeg-win/other ffmpeg.7z",
                )
            },
            "windows-build unpacks the pinned build into `src/target/ffmpeg-win/<the pinned version>`",
        ),
        // The logs the steps write are the logs the upload takes: the step of `vulkaninfo` has no
        // working directory, and `tee ../vulkaninfo.log` wrote one above the workspace
        (
            "log-outside-the-workspace",
            |d| edit(d, CI, "| tee vulkaninfo.log\n", "| tee ../vulkaninfo.log\n"),
            LOG_OUTSIDE,
        ),
        (
            "log-not-uploaded",
            |d| {
                edit(
                    d,
                    CI,
                    "            nextest-picture.log\n            vulkaninfo.log\n",
                    "            nextest-picture.log\n",
                )
            },
            LOG_NOT_TAKEN,
        ),
        (
            "test-log-not-uploaded",
            |d| {
                edit(
                    d,
                    CI,
                    "            nextest-picture.log\n            vulkaninfo.log\n",
                    "            vulkaninfo.log\n",
                )
            },
            TEST_LOG_NOT_TAKEN,
        ),
        (
            "log-of-another-folder",
            |d| {
                let head = step_head(WP_VULKANINFO);
                edit(d, CI, &head, &format!("{head}        working-directory: vk\n"))
            },
            LOG_OF_ANOTHER_FOLDER,
        ),
        (
            "log-not-written",
            |d| edit(d, CI, " | tr -d '\\r' | tee vulkaninfo.log\n", " | tr -d '\\r'\n"),
            WRITES_ITS_LOG,
        ),
        (
            "no-upload-step",
            |d| remove_step(d, WP_UPLOAD),
            "the windows-picture job uploads its logs: no `actions/upload-artifact` step",
        ),
        // Off the push pipeline (owner, 2026-12-27: «let's move it over»): the gate back on the job
        // would run it on every push and PR again; the nightly cron and the dispatch button are
        // its only two doors
        (
            "on-push",
            |d| edit(
                d,
                CI,
                "    if: github.event_name == 'schedule' || github.event_name == 'workflow_dispatch'\n",
                "",
            ),
            NIGHTLY_ONLY,
        ),
        (
            "no-cron",
            |d| edit(d, CI, "    - cron: \"0 3 * * *\"\n", ""),
            ON_SCHEDULE,
        ),
        (
            "no-dispatch",
            |d| edit(d, CI, "  workflow_dispatch:\n", ""),
            ON_DISPATCH,
        ),
    ];
    assert_each_is_caught("t4645", &cases);
}

const WT_DUMPS: &str = "WER keeps a dump of a test that dies (LocalDumps)";
const WT_TESTS: &str = "Tests (the cross-built archive, no compilation)";
const WT_SEEN: &str = "What WER saw (a test that died natively names its module)";
const WT_UPLOAD: &str = "Upload the dumps of a failed run";

/// t4658 (found-defects 860): the `windows-test` job keeps WER's evidence of a test that dies natively — t4455
/// died with `0xc0000005` on the real runner and the log holds no stack. Before the tests a step that never
/// fails the job turns WER on, shows no dialog, prints WER's policy key and sets LocalDumps (mini dumps, into
/// `wer-dumps` of the workspace, counted, the moment written to `WER_SINCE` in ascii); after them, at a failure
/// and before the upload, a step prints the Application log's errors since that moment — Id 1000 and 1001 of
/// WER's two providers — and writes them to `wer-application.log` in the workflow's root as UTF-8 with no BOM;
/// an upload at a failure takes the dumps and the log, kept three days. Each class of drift is red on a copy —
/// a step gone, moved after the tests or before them, of another shell, a step that may fail the job, WER off
/// or with its dialog, the policy key unread, dumps of another type or folder, uncounted, the moment lost or
/// written in UTF-8, a log of one Id or of any provider, of the whole day, written outside the root or by
/// nobody or in UTF-16, read after the upload, an upload that takes neither, at any outcome, kept longer, and a
/// key quoted in a comment alone — one drift, one error — and `dist-check.py` is green on the workflow as it
/// stands (t834). The tests' step sets `KT_FAULT_RECORD` for them (found-defects 860, the second death: the
/// process records itself) — gone or set to 0 is red too.
#[test]
fn t4658_guard_catches_the_windows_test_wer_drift() {
    if cfg!(windows) {
        eprintln!("t4658 skipped on Windows: a repository guard run by python3; it runs in the Linux job");
        return;
    }
    // the first `from` of a step: its own lines, not another step's
    fn dumps(d: &Path, from: &str, to: &str) {
        edit_after(d, CI, &step_head(WT_DUMPS), from, to)
    }
    fn seen(d: &Path, from: &str, to: &str) {
        edit_after(d, CI, &step_head(WT_SEEN), from, to)
    }
    fn upload(d: &Path, from: &str, to: &str) {
        edit_after(d, CI, &step_head(WT_UPLOAD), from, to)
    }
    fn tests(d: &Path, from: &str, to: &str) {
        edit_after(d, CI, &step_head(WT_TESTS), from, to)
    }
    let cases: [Drift; 29] = [
        ("no-dumps-step", |d| remove_step(d, WT_DUMPS), "the windows-test job sets WER's LocalDumps before its tests: a test that dies natively leaves a dump (found-defects 860)"),
        ("dumps-after-the-tests", |d| step_after(d, WT_DUMPS, WT_TESTS), "the windows-test job sets WER's LocalDumps before its tests"),
        ("dumps-in-bash", |d| dumps(d, "        shell: powershell\n", "        shell: bash\n"), "the windows-test job sets WER's LocalDumps in a `shell: powershell` step"),
        ("full-dumps", |d| dumps(d, "DumpType -Value 1", "DumpType -Value 2"), "the windows-test job's LocalDumps are mini dumps (`DumpType` 1)"),
        ("dumps-of-another-folder", |d| dumps(d, "Join-Path $env:GITHUB_WORKSPACE 'wer-dumps'", "Join-Path $env:RUNNER_TEMP 'wer-dumps'"), "the windows-test job's LocalDumps go to `wer-dumps` of the workspace"),
        ("dumps-uncounted", |d| dumps(d, "          New-ItemProperty -Path $local -Name DumpCount -Value 32 -PropertyType DWord -Force | Out-Null\n", ""), "the windows-test job's LocalDumps are counted (`DumpCount`)"),
        ("no-since", |d| dumps(d, "GITHUB_ENV", "GITHUB_OUTPUT"), "the windows-test job's LocalDumps step writes the moment to `WER_SINCE`"),
        ("key-in-a-comment", |d| dumps(d, "$local = \"$wer\\LocalDumps\"", "$local = \"$wer\\Dumps\""), "the windows-test job sets WER's LocalDumps before its tests: a test that dies natively leaves a dump (found-defects 860)"),
        ("no-wer-step", |d| remove_step(d, WT_SEEN), "the windows-test job prints the Application log's errors after its tests, at a failure"),
        ("wer-before-the-tests", |d| step_after(d, WT_TESTS, WT_SEEN), "the windows-test job prints the Application log's errors after its tests"),
        ("wer-at-any-outcome", |d| seen(d, "        if: failure()\n", ""), "the windows-test job prints the Application log's errors at a failure"),
        ("wer-of-one-id", |d| seen(d, "Id = 1000, 1001", "Id = 1000"), "the windows-test job reads the Application log's errors of Id 1000 and 1001: the faulting module and the dump"),
        ("wer-since-not-read", |d| seen(d, "StartTime = $since", "StartTime = (Get-Date).AddDays(-1)"), "the windows-test job reads the Application log since the LocalDumps step (`WER_SINCE`)"),
        ("wer-log-not-written", |d| seen(d, "          [System.IO.File]::WriteAllText((Join-Path $env:GITHUB_WORKSPACE 'wer-application.log'), $text)\n", ""), "the windows-test job's WER step writes the Application log's errors to `wer-application.log` in the workflow's root"),
        ("wer-log-outside", |d| seen(d, "Join-Path $env:GITHUB_WORKSPACE 'wer-application.log'", "Join-Path $env:RUNNER_TEMP 'wer-application.log'"), "the windows-test job's WER step writes the Application log's errors to `wer-application.log` in the workflow's root"),
        ("dumps-not-uploaded", |d| upload(d, "            wer-dumps/\n", ""), "the windows-test job uploads WER's dumps (`wer-dumps/`)"),
        ("log-not-uploaded", |d| upload(d, "            wer-application.log\n", ""), "the windows-test job's upload of the dumps takes `wer-application.log` too"),
        ("upload-at-any-outcome", |d| upload(d, "        if: failure()\n", ""), "the windows-test job's upload of the dumps runs at a failure only"),
        ("upload-kept-longer", |d| upload(d, "          retention-days: 3\n", "          retention-days: 30\n"), "the windows-test job's upload of the dumps is kept as the test log is (`retention-days: 3`)"),
        // the review of `501c04ad` (A4, A5): what the first writing did not hold
        ("dumps-may-fail-the-job", |d| dumps(d, "        continue-on-error: true\n", ""), "the windows-test job's LocalDumps step never fails the job (`continue-on-error: true`)"),
        ("wer-dialog", |d| dumps(d, "          New-ItemProperty -Path $wer -Name DontShowUI -Value 1 -PropertyType DWord -Force | Out-Null\n", ""), "the windows-test job's LocalDumps step shows no WER dialog (`DontShowUI` 1)"),
        ("wer-turned-off", |d| dumps(d, "-Name Disabled -Value 0", "-Name Disabled -Value 1"), "the windows-test job's LocalDumps step turns WER on (`Disabled` 0)"),
        ("wer-policy-not-printed", |d| dumps(d, "$policy = Get-ItemProperty -Path 'HKLM:\\SOFTWARE\\Policies\\Microsoft\\Windows\\Windows Error Reporting' -Name Disabled -ErrorAction SilentlyContinue\n", "$policy = $null\n"), "the windows-test job's LocalDumps step prints WER's policy key"),
        ("wer-since-in-utf8", |d| dumps(d, "-Append -Encoding ascii", "-Append -Encoding utf8"), "the windows-test job's LocalDumps step writes `WER_SINCE` in ascii"),
        ("wer-of-any-provider", |d| seen(d, "ProviderName = 'Application Error', 'Windows Error Reporting'; ", ""), "the windows-test job reads the Application log's errors of WER's two providers alone"),
        ("wer-after-the-upload", |d| step_after(d, WT_SEEN, WT_UPLOAD), "the windows-test job prints the Application log's errors before the upload that takes them"),
        ("wer-log-in-utf16", |d| seen(d, "[System.IO.File]::WriteAllText((Join-Path $env:GITHUB_WORKSPACE 'wer-application.log'), $text)", "$text | Tee-Object -FilePath (Join-Path $env:GITHUB_WORKSPACE 'wer-application.log')"), "the windows-test job's WER step writes `wer-application.log` as UTF-8 with no BOM"),
        // the process records itself (found-defects 860, the second death): the variable the tests run with
        ("catcher-not-asked", |d| tests(d, "          KT_FAULT_RECORD: \"1\"\n", ""), "the windows-test job sets `KT_FAULT_RECORD` to 1 for its tests: a test that dies natively records itself on its stderr — the code, its module and offset, the frames (found-defects 860)"),
        ("catcher-off", |d| tests(d, "KT_FAULT_RECORD: \"1\"", "KT_FAULT_RECORD: \"0\""), "the windows-test job sets `KT_FAULT_RECORD` to 1 for its tests"),
    ];
    assert_each_is_caught("t4658", &cases);
}

/// t4800 (found-defects 852; spec's A8 on a7be1946; turned around by agents-md, 2027-01-02): the OpenSpec steps
/// and skills live in `.agents/`, the tool-neutral home a tool that reads `AGENTS.md` finds by itself, and
/// `.claude/` holds the two links that give them to a tool that reads only `.claude/`: `commands/opsx` and
/// `skills`, each to the path of its own name under `.agents/`. A dropped or a renamed target would leave the
/// link pointing at nothing, and no test said it. Each link exists, resolves inside the repository to the folder
/// of its own name, and that folder carries what it must (the commands, the skills). `.claude/` is not walked:
/// it holds the sessions' worktrees, each a whole tree of its own.
#[test]
fn t4800_agents_links_resolve_to_the_folders_they_name() {
    if cfg!(windows) {
        eprintln!("t4800 skipped on Windows: `.claude` holds symbolic links, which a checkout there may write as files; it runs in the Linux job");
        return;
    }
    let root = repo();
    for (rel, must) in [
        (".claude/commands/opsx", vec!["propose.md", "apply.md", "archive.md", "sync.md", "update.md", "explore.md"]),
        (".claude/skills", vec!["openspec-propose/SKILL.md", "openspec-apply-change/SKILL.md", "openspec-archive-change/SKILL.md"]),
    ] {
        let link = root.join(rel);
        let target = std::fs::read_link(&link).unwrap_or_else(|e| panic!("{} is no longer a link: {e}", link.display()));
        let resolved = std::fs::canonicalize(&link)
            .unwrap_or_else(|e| panic!("{} -> {} resolves to nothing: {e}", link.display(), target.display()));
        assert!(resolved.is_dir(), "{} -> {} is not a folder", link.display(), resolved.display());
        assert_eq!(
            resolved.file_name(),
            link.file_name(),
            "{} -> {} does not resolve to a folder of the link's own name",
            link.display(),
            resolved.display()
        );
        let home = root.join(".agents").join(rel.strip_prefix(".claude/").unwrap());
        assert!(resolved == home, "{} -> {} resolves to {}, not to the tool-neutral home {}", link.display(), target.display(), resolved.display(), home.display());
        assert!(resolved.starts_with(&root), "{} -> {} leaves the repository", link.display(), resolved.display());
        for m in must {
            assert!(resolved.join(m).is_file(), "{} -> {} lacks {m}: the OpenSpec step or skill is gone", link.display(), resolved.display());
        }
    }
}

/// A segment of a path as `AGENTS.md` writes it for every match: `*` and a `<placeholder>` stand for any text
/// of the segment (`src/libs/*/AGENTS.md`, `openspec/specs/<cap>/spec.md`, `openspec-*/SKILL.md`).
fn wildcard_match(pattern: &str, text: &str) -> bool {
    // a `<placeholder>` is any text of the segment: it stands as one `*`
    let mut plain = String::new();
    let mut inside = false;
    for c in pattern.chars() {
        match c {
            '<' => {
                if !inside {
                    plain.push('*');
                }
                inside = true;
            }
            '>' => inside = false,
            _ if !inside => plain.push(c),
            _ => {}
        }
    }
    let (p, t): (Vec<char>, Vec<char>) = (plain.chars().collect(), text.chars().collect());
    let (mut pi, mut ti, mut star, mut back) = (0, 0, None, 0);
    while ti < t.len() {
        if pi < p.len() && p[pi] == '*' {
            star = Some(pi);
            pi += 1;
            back = ti;
        } else if pi < p.len() && p[pi] == t[ti] {
            pi += 1;
            ti += 1;
        } else if let Some(s) = star {
            back += 1;
            ti = back;
            pi = s + 1;
        } else {
            return false;
        }
    }
    while pi < p.len() && p[pi] == '*' {
        pi += 1;
    }
    pi == p.len()
}

/// What a path of `AGENTS.md` names under `from`: the path itself, or every match where a segment is a pattern.
fn matches_of(pattern: &str, from: &Path) -> Vec<PathBuf> {
    let mut at = vec![from.to_path_buf()];
    for seg in pattern.split('/') {
        let mut next = Vec::new();
        for dir in &at {
            if seg.contains(['*', '<']) {
                if let Ok(rd) = std::fs::read_dir(dir) {
                    next.extend(rd.flatten().filter(|e| wildcard_match(seg, &e.file_name().to_string_lossy())).map(|e| e.path()));
                }
            } else if dir.join(seg).exists() {
                next.push(dir.join(seg));
            }
        }
        at = next;
    }
    at
}

fn names_a_path(span: &str) -> bool {
    span.contains('/')
        || span.rsplit_once('.').is_some_and(|(_, ext)| !ext.is_empty() && ext.len() <= 4 && ext.chars().all(|c| c.is_ascii_alphanumeric()))
}

/// Where a path `AGENTS.md` names is: from the repository's root; a bare file name beside the path named before
/// it in the same item (`propose.md` in `.agents/commands/opsx/`, `design.md` next to a spec), else in the root
/// (`AGENTS.md`), else where a path the file names in full elsewhere ends with it (`heavy.sh`, of
/// `src/scripts/heavy.sh` — `tails` holds every such path with its places); a path of more than one segment also
/// from `src/`, where a script is written as its readers call it (`scripts/live-check.sh`).
fn located(span: &str, beside: &[PathBuf], root: &Path, tails: &[(String, Vec<PathBuf>)]) -> Result<Vec<PathBuf>, String> {
    let found = |from: &Path| matches_of(span.trim_end_matches('/'), from);
    let mut at = if span.contains('/') { found(root) } else { Vec::new() };
    if at.is_empty() && !span.contains('/') {
        at.extend(beside.iter().filter(|d| d.join(span).exists()).map(|d| d.join(span)));
    }
    if at.is_empty() {
        at = found(root);
    }
    if at.is_empty() && !span.contains('/') {
        at.extend(tails.iter().filter(|(t, _)| *t == span).flat_map(|(_, at)| at.clone()));
    }
    if at.is_empty() && span.contains('/') {
        at = found(&root.join("src"));
    }
    if at.is_empty() {
        Err(format!("`{span}` names nothing: not from the repository's root, not beside the path before it, not from `src/`"))
    } else if span.ends_with('/') && !at.iter().all(|p| p.is_dir()) {
        Err(format!("`{span}` is written as a folder and is not one"))
    } else {
        Ok(at)
    }
}

fn has_heading(file: &Path, text: &str) -> bool {
    let Ok(t) = std::fs::read_to_string(file) else { return false };
    t.lines().any(|l| {
        let l = l.trim_start();
        l.starts_with('#') && l.trim_start_matches('#').trim_start().starts_with(text)
    })
}

fn starts_item(line: &str) -> bool {
    let digits = line.bytes().take_while(u8::is_ascii_digit).count();
    digits > 0 && line[digits..].starts_with(". ")
}

/// t4801 (found-defects 852): each place the root `AGENTS.md` points at exists. The file's head is read as
/// numbered items: its section "Read first", from that heading to the next `## ` (the rulebook below has
/// numbered lists of its own — "Invariants" — whose backticked spans are code, not paths; until the rename
/// of 2027-01-02 the head was a file of its own). In an item every backticked path is looked for — from
/// the repository's root, and from `src/` where a script is written as its readers call it
/// (`scripts/live-check.sh`); a segment with `*` or a `<placeholder>` stands for every match and must have
/// one (`src/libs/*/AGENTS.md`, `openspec/specs/<cap>/spec.md`); a bare file name stands beside the path
/// named before it in the item (`propose.md` in `.agents/commands/opsx/`, `design.md` next to a spec) or in
/// the root (`AGENTS.md`), or it is the end of a path the file names in full elsewhere (`heavy.sh`, of
/// `src/scripts/heavy.sh`). A double-quoted string in an item is a heading of the root file itself or of an
/// `AGENTS.md` the item names (the root's "Invariants" and "Rules for agents"; kt-app's "UI/UX is made FOR
/// THE USER", its checklist and its numbered classes). A path of the host (`~/…`) and a worktree of a
/// session (a fresh checkout has none) are not the repository's and are not asked. Then the map of kt-app's
/// own file: its section "Read first" names every section by the start of its heading, and no heading that is
/// gone (agents-md).
#[test]
fn t4801_agents_md_names_what_exists() {
    if cfg!(windows) {
        eprintln!("t4801 skipped on Windows with t4800: the links it stands beside are a Linux checkout's; the paths and the headings are read by the Linux job");
        return;
    }
    let root = repo();
    let whole = std::fs::read_to_string(root.join("AGENTS.md")).expect("AGENTS.md in the repository's root");
    // the head: the section "Read first", up to the next `## ` heading
    let mut lines = whole.lines();
    let head = loop {
        match lines.next() {
            None => panic!("AGENTS.md has no section \"Read first\": the items a tool that reads this file takes first are gone"),
            Some(l) if l.trim() == "## Read first" => {
                break lines.take_while(|l| !l.starts_with("## ")).collect::<Vec<_>>().join("\n");
            }
            Some(_) => {}
        }
    };
    let text: &str = &head;
    // `.claude/worktrees/<name>`: a session makes it; a fresh checkout has none
    const NOT_THE_REPOSITORY: &[&str] = &[".claude/worktrees/<name>"];
    // every path of more than one segment the file names, with where it is: a bare file name that ends one of
    // them is a mention of it
    let tails: Vec<(String, Vec<PathBuf>)> = text
        .split('`')
        .skip(1)
        .step_by(2)
        .filter(|s| s.contains('/') && !NOT_THE_REPOSITORY.contains(s) && !s.starts_with('~'))
        .filter_map(|s| {
            located(s, &[], &root, &[]).ok().map(|at| (s.trim_end_matches('/').rsplit('/').next().unwrap_or(s).to_string(), at))
        })
        .collect();
    let mut checked = Vec::new();
    let mut quoted = 0;
    let mut read_item = |no: usize, text: &str| {
        assert_eq!(text.matches('`').count() % 2, 0, "AGENTS.md, item {no}: a backtick is not closed");
        assert_eq!(text.matches('"').count() % 2, 0, "AGENTS.md, item {no}: a double quote is not closed");
        let quotes: Vec<&str> = text.split('"').skip(1).step_by(2).collect();
        let (mut beside, mut books) = (Vec::new(), Vec::new());
        for span in text.split('`').skip(1).step_by(2) {
            if NOT_THE_REPOSITORY.contains(&span) || span.starts_with('~') || !names_a_path(span) {
                continue;
            }
            let at = located(span, &beside, &root, &tails).unwrap_or_else(|e| panic!("AGENTS.md, item {no}: {e}"));
            checked.push(span.to_string());
            beside = if span.ends_with('/') { at.clone() } else { at.iter().filter_map(|p| p.parent().map(Path::to_path_buf)).collect() };
            books.extend(at.iter().filter(|p| p.file_name().is_some_and(|n| n == "AGENTS.md")).cloned());
        }
        for q in &quotes {
            // a quote wraps with its line in the file: one space where the line broke
            let q = q.split_whitespace().collect::<Vec<_>>().join(" ");
            assert!(
                has_heading(&root.join("AGENTS.md"), &q) || books.iter().any(|f| has_heading(f, &q)),
                "AGENTS.md, item {no}: \"{q}\" is a heading neither of this file nor of an `AGENTS.md` named in the item"
            );
        }
        quoted += quotes.len();
    };
    let (mut no, mut item) = (0, String::new());
    for line in text.lines() {
        if starts_item(line) {
            read_item(no, &item);
            no += 1;
            item.clear();
        }
        item.push_str(line);
        item.push('\n');
    }
    read_item(no, &item);
    assert!(no >= 7, "AGENTS.md, \"Read first\": {no} items were read; the list had 7 (a tool that reads this file takes them first)");
    // the guard read the file as it is, not an empty list
    for must in [
        "src/libs/*/AGENTS.md",
        "src/apps/kt-app/AGENTS.md",
        "docs/ktprompts/",
        "src/scripts/heavy.sh",
        "scripts/live-check.sh",
        ".agents/commands/opsx/",
    ] {
        assert!(checked.contains(&must.to_string()), "AGENTS.md no longer names `{must}`, or the guard did not read it (found-defects 852's list, after the rename of 2027-01-02)");
    }
    assert!(quoted >= 5, "AGENTS.md names {quoted} headings in quotes; the root's two, kt-app's section, its checklist and its classes were 5");

    // the map of kt-app's file (agents-md, 2027-01-02): its section "Read first" names every section of the file
    // by the start of its heading, and names no heading that is gone — the file has 59 sections and a reader
    // needs the way in; a new section is named there in the same change
    let kt_app_path = root.join("src/apps/kt-app/AGENTS.md");
    let kt_app = std::fs::read_to_string(&kt_app_path).expect("src/apps/kt-app/AGENTS.md");
    let map: Vec<&str> = kt_app
        .lines()
        .skip_while(|l| l.trim() != "## Read first")
        .skip(1)
        .take_while(|l| !l.starts_with("## "))
        .collect();
    assert!(!map.is_empty(), "src/apps/kt-app/AGENTS.md has no section \"Read first\" with the map of its sections");
    let named: Vec<String> = map
        .join("\n")
        .split('"')
        .skip(1)
        .step_by(2)
        .map(|q| q.split_whitespace().collect::<Vec<_>>().join(" "))
        .collect();
    let headings: Vec<&str> = kt_app.lines().filter_map(|l| l.strip_prefix("## ")).filter(|h| *h != "Read first").collect();
    for h in &headings {
        let title = h.split(" (").next().unwrap_or(h);
        assert!(named.iter().any(|n| n == title), "src/apps/kt-app/AGENTS.md: the section \"{h}\" is not named in the map of its \"Read first\" (a new section is named there in the same change)");
    }
    for n in &named {
        assert!(has_heading(&kt_app_path, n), "src/apps/kt-app/AGENTS.md: the map names \"{n}\", which is the start of no heading of the file");
    }
}

// ---- finish-ci-green: `finish.sh --ci-green <run id>` --------------------------
//
// The owner, 2026-12-30, on skipping the Linux suite when CI is green on the same sha: «yes, I agree with
// 1 and 4». The gate asks the public runs API itself and refuses BEFORE the first stage; the
// skipped stage keeps its line in the budget through the same timed wrapper, naming the run.

/// Runs `src/scripts/finish.sh` as the catchers may: `KT_HEAVY_INSIDE=1` (a refusal costs nothing —
/// the door t3685 checks the script's wrap by) and `KT_FINISH_RUNS_API` pointing at a stand-in
/// whose files are NAMED BY THE RUN ID (the script appends the id to the prefix). Returns
/// (exit code, combined output).
fn finish_ci_green(api_dir: &Path, args: &[&str]) -> (i32, String) {
    let out = Command::new("bash")
        .arg(repo().join("src/scripts/finish.sh"))
        .args(args)
        .env("KT_HEAVY_INSIDE", "1")
        .env("KT_FINISH_RUNS_API", format!("file://{}/", api_dir.display()))
        .output()
        .expect("bash for finish.sh");
    let text = String::from_utf8_lossy(&out.stdout).into_owned() + &String::from_utf8_lossy(&out.stderr);
    (out.status.code().unwrap_or(-1), text)
}

/// t5400 (finish-ci-green): a `--ci-green` run that proves nothing is refused BEFORE the first
/// stage. The refusals run on the real script: each exits 2, names its reason, prints no stage
/// header and no build line, and leaves `target/finish-times.txt` untouched. The answers come from
/// the stand-in API (no network, no rate limit — the same door as t801's substitute scenario
/// directory); the gate also stands before the machine lock in the script's text, so a refusal
/// waits for nobody. The gate asks `git rev-parse HEAD` itself, and the FFmpeg 9 test image carries
/// no git (`packaging/Dockerfile`: python3 for the repository guards, no git) — there the refusals
/// cannot be told apart and the test says why it did not run; the Linux test job runs it (the
/// ffmpeg9 job's red of 2026-12-30, run 52810680876: the first catcher under this selection that
/// calls git).
#[test]
fn t5400_a_run_that_proves_nothing_is_refused_before_the_first_stage() {
    if cfg!(windows) {
        eprintln!("t5400 not run: the refusals run the stage's bash script, not the wine suite");
        return;
    }
    let have_git = Command::new("sh").args(["-c", "command -v git"]).output().is_ok_and(|o| o.status.success());
    if !have_git {
        eprintln!("t5400 not run: no git on this machine — the script's gate asks git rev-parse HEAD");
        return;
    }
    let times = repo().join("src/target/finish-times.txt");
    let before = std::fs::read(&times).ok();
    let tree_sha = String::from_utf8(
        Command::new("git").args(["rev-parse", "HEAD"]).current_dir(repo()).output().unwrap().stdout,
    ).unwrap().trim().to_string();
    let api = std::env::temp_dir().join(format!("kt-finish-green-t5400-{}", std::process::id()));
    std::fs::create_dir_all(&api).unwrap();
    // the canned answers: not finished; finished red; green on ANOTHER sha; the absent id answers
    // "cannot fetch"
    std::fs::write(api.join("11111111111"), format!(r#"{{"status": "in_progress", "conclusion": null, "head_sha": "{tree_sha}"}}"#)).unwrap();
    std::fs::write(api.join("22222222222"), format!(r#"{{"status": "completed", "conclusion": "failure", "head_sha": "{tree_sha}"}}"#)).unwrap();
    std::fs::write(api.join("33333333333"), r#"{"status": "completed", "conclusion": "success", "head_sha": "998e4c4f4deadbeef998e4c4f4deadbeef998e4c"}"#).unwrap();

    let cases: &[(&[&str], &str)] = &[
        (&["--ci-green"], "give the CI run id"),
        (&["--ci-green", "12ab"], "the run id is a number"),
        (&["--ci-green", "44444444444"], "cannot fetch run"),
        (&["--ci-green", "11111111111"], "is not finished"),
        (&["--ci-green", "22222222222"], "is not green"),
        (&["--ci-green", "33333333333"], "a green run on another sha proves nothing"),
    ];
    for (args, must_name) in cases {
        let (code, text) = finish_ci_green(&api, args);
        assert_eq!(code, 2, "{args:?}: a refusal exits 2, got {code}: {text}");
        assert!(text.contains("--ci-green refused"), "{args:?}: the refusal names itself: {text}");
        assert!(text.contains(must_name), "{args:?}: the refusal must name `{must_name}`: {text}");
        assert!(!text.contains("== "), "{args:?}: a refusal must happen before the first stage header: {text}");
        assert!(!text.contains("build of what the user runs"), "{args:?}: a refusal must happen before the build: {text}");
    }
    let after = std::fs::read(&times).ok();
    assert_eq!(before, after, "a refusal must not touch target/finish-times.txt");
    std::fs::remove_dir_all(&api).unwrap();

    // the gate stands before the machine lock in the script's text: a refusal waits for nobody
    let finish = std::fs::read_to_string(repo().join("src/scripts/finish.sh")).unwrap();
    let gate = finish.find("--ci-green refused").expect("the gate's refusals");
    let lock = finish.find("kinetren-finish.lock").expect("the machine lock");
    assert!(gate < lock, "the --ci-green gate must stand before the machine lock: a refusal waits for nobody");
}

/// t5401 (finish-ci-green): with the flag the workshop stage is not run here, and it cannot
/// vanish in silence: the skip branch stands BEFORE the suite call and goes through the SAME
/// timed wrapper (`stage … true` — the guard `finish-budget.py --check-script` holds one law
/// about stage headers), its name carries the run and the sha, the verdict line and the
/// `finish-status` line name the run (`workspace not-run`, never a silent ok).
#[test]
fn t5401_with_the_flag_the_suite_is_skipped_by_name() {
    let finish = std::fs::read_to_string(repo().join("src/scripts/finish.sh")).unwrap();
    let skip = finish.find(r#"stage "workshop tests (skipped: CI run"#)
        .expect("the skipped stage goes through the timed wrapper");
    let suite = finish.find(r#"elif stage_log "workshop tests""#).expect("the suite call");
    assert!(skip < suite, "the skip branch must stand before the suite call: with the flag the suite is not run");
    assert!(finish.contains(r#"workshop tests (skipped: CI run $CI_GREEN_RUN green on ${CI_GREEN_SHA:0:8})" true"#),
        "the skip's wrapper call must name the run and the sha in the stage's name");
    assert!(finish.contains("the suite ran in CI on this sha; --ci-green"),
        "the skipped stage's verdict line must name why");
    assert!(finish.contains(r#"printf 'workspace\tnot-run\t%s\n' "$WS_SKIPPED""#),
        "finish-status must say workspace not-run with the run — a job that did not run is never a silent ok");
    // the skip stands only behind the flag's check; the wrapper is the timed one (t800's selftest
    // keeps the table's arithmetic on such a line)
    assert!(finish.contains("if [ -n \"${CI_GREEN_RUN:-}\" ]; then"), "the skip branch must be guarded by the flag alone");
}

/// t5402 (finish-ci-green): without the flag the script is the old script. The suite runs through
/// `stage_log` with `WS_CMD` as before; the gate stands only behind the flag's check; an unknown
/// key is refused with the same words as before (run for proof — the refusal happens in the
/// argument parser, before everything).
#[test]
fn t5402_without_the_flag_nothing_changes() {
    if cfg!(windows) {
        eprintln!("t5402 not run: the refusal runs the stage's bash script, not the wine suite");
        return;
    }
    let finish = std::fs::read_to_string(repo().join("src/scripts/finish.sh")).unwrap();
    // the suite's old path is intact: WS_CMD is chosen first, the stage call keeps its name
    assert!(finish.contains("WS_CMD=(cargo nextest run --workspace --no-fail-fast)"), "the nextest suite call moved");
    assert!(finish.contains(r#"elif stage_log "workshop tests" "${WS_CMD[@]}"; then"#),
        "without the flag the suite runs through stage_log as before");
    assert!(finish.contains(r#"echo "workshop tests: ok""#), "the suite's verdict line moved");
    // and the refusal still runs: an unknown key exits 2 before any stage header
    let out = Command::new("bash")
        .arg(repo().join("src/scripts/finish.sh"))
        .arg("--bogus")
        .env("KT_HEAVY_INSIDE", "1")
        .output()
        .expect("bash for finish.sh");
    let text = String::from_utf8_lossy(&out.stdout).into_owned() + &String::from_utf8_lossy(&out.stderr);
    assert_eq!(out.status.code(), Some(2), "an unknown key exits 2: {text}");
    assert!(text.contains("unknown key: --bogus"), "the old refusal's words moved: {text}");
    assert!(!text.contains("== "), "the unknown key must be refused before any stage header: {text}");
}
