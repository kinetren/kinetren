#!/usr/bin/env python3
"""How Kinetren reaches people stays consistent (capability `distribution`).

One build container (src/packaging/Dockerfile) with one pinned toolchain that
CI installs too; release-build.sh builds from that file and carries no recipe
of its own; the root Makefile has the documented targets; the CI workflow is
read-only, cancels superseded runs and uploads nothing that lingers; the
release workflow runs only on `v*` tags with `contents: write` and nothing
else; the README's install section names `make` and `make install`; the GUI
binary is `kinetren` wherever a person meets it. The Windows delivery (change
windows-build): the `windows-cross` and `windows` stages of the same Dockerfile (and a final `linux`
stage, so a plain build stays Linux), `make windows` / `make windows-test`, the PE
import check and no DLL in the zip, the release attaching the zip, and the CI job
that runs the cross-built archive on windows-latest without compiling there. FFmpeg 9
on Linux (change ffmpeg-9): the test-only `ffmpeg-test` stage with its pinned source
tarball (the same pin as the vendored headers), `make ffmpeg-test` and the `ffmpeg9`
CI job with the expected major, and no release taking from that stage. The Windows picture job (change
windows-picture-icd-registry, found-defects 855): the runner is an administrator and the Vulkan loader ignores a
driver named by a variable, so the job registers lavapipe's manifest in the registry and, before its tests, makes
the loader say what it found; its first run fetched no FFmpeg for Windows either, so the pinned build is fetched
once in `windows-build`, checked by its SHA-256 and put into the windows-tests artifact, and the windows-latest
jobs check the folder they receive by the sums it travels with and name its folder to their tests. And it is off
the push pipeline (owner, 2026-12-27: «let's move it over»): the nightly (`schedule`, 03:00 UTC) and a manual
`workflow_dispatch` run windows-build — no gate, both pipelines need its artifact — and the picture's shards
alone, while every other job skips those events. The caches (change
ci-speedup): every job that compiles restores one before it compiles, only the default branch
writes one, a key names what decides the content, and the test-order profile names real tests.

The workflows are checked by line patterns, not parsed: the standard library
has no YAML parser, and these are shape guarantees, not a YAML validator.

    dist-check.py --check [--root DIR]

Exit 0 when consistent; otherwise every violation is printed as
`<file>: <what>` and the exit code is 1. Run by `cargo test` (t834, t835 in
src/apps/kt-cli/tests/dist_guard.rs) and by finish.sh.
"""

import argparse
import os
import re
import sys

DOCKERFILE = "src/packaging/Dockerfile"
# An instrument of one task stands beside the build container and is not a second one: nothing is shipped from
# it, no release path names it, one script builds it, and it takes the base and the toolchain as the build
# container does (arm-build's measuring instrument, 2026-12-21). Any other Dockerfile beside the build container
# is refused by name (change github-ci-docker-build: exactly one)
INSTRUMENTS = {"src/packaging/Dockerfile.aarch64": "src/scripts/aarch64-test.sh"}
RELEASE_BUILD = "src/scripts/release-build.sh"
MAKEFILE = "Makefile"
CI = ".github/workflows/ci.yml"
RELEASE = ".github/workflows/release.yml"
README = "README.md"
APP_MANIFEST = "src/apps/kt-app/Cargo.toml"
# One application ID (change flatpak-flathub, D1): the kt-app constant names every desktop file.
APP_ID_SRC = "src/apps/kt-app/src/app.rs"
APP_ID_RE = r'^pub const APP_ID: &str = "([^"]+)";'
ICON_SIZES = [16, 22, 24, 32, 48, 64, 128, 256]
# the names an older install left under the former desktop names (install.sh removes them)
FORMER_DESKTOP_NAMES = ["kinetren.desktop", "kinetren.svg", "kinetren.png", "kinetren-mime.xml"]
# set by `main` from the constant: the desktop file and the MIME package are named by the ID
DESKTOP = None
MIME = None
MIME_TYPES = [
    "application/x-opentimelineio",
    "application/x-kinetren-project",
    "application/x-kinotrain-legacy-project",
]
INSTALL = "src/packaging/install.sh"
UI_PROBE = "src/scripts/ui-probe.py"
RUNTIME_FFMPEG = "src/packaging/flatpak/runtime-ffmpeg.txt"
NEXTEST = "src/.config/nextest.toml"
LICENSE = "LICENSE"
FLATPAK_GUIDE = "docs/flatpak.md"
# the metainfo's languages besides English (design Open Question 3: English + Russian until a speaker
# reviews es / zh-Hans / ar — Flathub refuses machine translations)
METAINFO_LANGS = ["ru"]
LOADER_MAJORS = "src/libs/kt-ffmpeg/src/search.rs"
CARGO_SOURCES = "src/scripts/flatpak-cargo-sources.py"
# finish-args (change flatpak-flathub, D5): exactly these, each with its reason comment
FINISH_ARGS = [
    "--share=ipc",
    "--socket=wayland",
    "--socket=fallback-x11",
    "--socket=pulseaudio",
    "--device=dri",
    "--share=network",
    "--filesystem=host",
]
FORBIDDEN_ARGS = [
    "--device=all",
    "--socket=x11",
    "--filesystem=host-os",
    "--filesystem=host-etc",
    "--talk-name=org.freedesktop.Flatpak",
    "--socket=session-bus",
]
VENDOR_HEADERS = "src/scripts/vendor-ffmpeg-headers.sh"
FETCH_WIN = "src/scripts/fetch-ffmpeg-win.sh"
FFMPEG_SETUP = "src/apps/kt-app/src/ffmpeg_setup.rs"
KT_DIRS = "src/libs/kt-dirs/src/lib.rs"
MAKE_TARGETS = ["all", "build", "install", "run", "test", "clean", "help"]
SKIP_DIRS = {".git", "target", "node_modules", "vendor"}


class Report:
    def __init__(self, root):
        self.root = root
        self.errors = []

    def read(self, rel):
        try:
            with open(os.path.join(self.root, rel), encoding="utf-8") as f:
                return f.read()
        except OSError:
            self.err(rel, "missing")
            return None

    def err(self, rel, what):
        self.errors.append(f"{rel}: {what}")


def dockerfiles(root):
    found = []
    for d, dirs, files in os.walk(root):
        dirs[:] = [x for x in dirs if x not in SKIP_DIRS]
        for f in files:
            if f == "Dockerfile" or f.startswith("Dockerfile.") or f == "Containerfile":
                found.append(os.path.relpath(os.path.join(d, f), root).replace(os.sep, "/"))
    return sorted(found)


def check_container(r):
    found = dockerfiles(r.root)
    if [f for f in found if f not in INSTRUMENTS] != [DOCKERFILE]:
        r.err(DOCKERFILE, f"exactly one build container is allowed, found: {found or 'none'}")
    for instrument, script in INSTRUMENTS.items():
        check_instrument(r, instrument, script)
    df = r.read(DOCKERFILE)
    pinned = None
    if df is not None:
        m = re.search(r"^ARG RUST_TOOLCHAIN=(\d+\.\d+\.\d+)\s*$", df, re.M)
        if not m:
            r.err(DOCKERFILE, "no exact `ARG RUST_TOOLCHAIN=x.y.z`")
        else:
            pinned = m.group(1)
        if "$RUST_TOOLCHAIN" not in df:
            r.err(DOCKERFILE, "RUST_TOOLCHAIN is declared but rustup does not install it")
        # a base is taken by digest, never by the tag (found-defects 853: the tag `22.04` moved upstream on
        # 2026-12-16 and every image built again from the base); `base-noble` is the FFmpeg 9 test image's own
        # base (found-defects 1187); an ARG a FROM line uses must stand before the first FROM (declared inside the
        # stage, the noble digest left the base empty and the image did not build)
        first_from = re.search(r"^FROM\s", df, re.M)
        for arg, tag, stage in [("UBUNTU_DIGEST", "22.04", "base"), ("UBUNTU_NOBLE_DIGEST", "24.04", "base-noble")]:
            if not re.search(rf"^FROM ubuntu:{tag}@\$\{{{arg}\}} AS {stage}\s*$", df, re.M):
                r.err(DOCKERFILE, f"no `FROM ubuntu:{tag}@${{{arg}}} AS {stage}`: a base is taken by digest, not by the tag")
            if not re.search(rf"^ARG {arg}=sha256:[0-9a-f]{{64}}\s*$", df, re.M):
                r.err(DOCKERFILE, f"no `ARG {arg}=sha256:<64 hex digits>` for the base of `{stage}`")
            at = re.search(rf"^ARG {arg}=", df, re.M)
            if first_from is not None and (at is None or at.start() > first_from.start()):
                r.err(DOCKERFILE, f"`ARG {arg}` must stand before the first FROM: a FROM line cannot use it otherwise")
        # the toolchain is declared once per base, and the two must not drift apart
        if pinned is not None:
            for other in re.findall(r"^ARG RUST_TOOLCHAIN=(\d+\.\d+\.\d+)\s*$", df, re.M)[1:]:
                if other != pinned:
                    r.err(DOCKERFILE, "ARG RUST_TOOLCHAIN differs between the bases")
    rb = r.read(RELEASE_BUILD)
    if rb is not None:
        if re.search(r"^\s*FROM\s", rb, re.M):
            r.err(RELEASE_BUILD, "an inline image recipe (`FROM`): build from src/packaging/Dockerfile")
        if "-f packaging/Dockerfile" not in rb:
            r.err(RELEASE_BUILD, "does not build through `-f packaging/Dockerfile`")
        if not re.search(r"^BINS=\"kinetren kt-cli\"", rb, re.M):
            r.err(RELEASE_BUILD, "the tarball must carry `kinetren` and `kt-cli` (BINS)")
        if re.search(r"\bkt-app\b", rb.replace("-p kt-app", "")):
            r.err(RELEASE_BUILD, "names a `kt-app` binary: the GUI is `kinetren` on disk")
        # the GUI compiles in files from outside src/ (docs/guide/*.md): the build container must
        # see the repository root, or every release build fails (2026-10-31)
        if '-v "$PWD/..:/work" -w /work/src' not in rb:
            r.err(RELEASE_BUILD, "the build container must mount the repository root "
                  "(`-v \"$PWD/..:/work\" -w /work/src`): kt-app compiles in docs/guide/*.md")
    return pinned


def check_instrument(r, path, script):
    """The rules of an instrument (INSTRUMENTS): the base and the toolchain of the build container, built by its one
    script, named by no release path."""
    name = path.rsplit("/", 1)[-1]
    df = r.read(DOCKERFILE) or ""
    digest = re.search(r"^ARG UBUNTU_DIGEST=(sha256:[0-9a-f]{64})\s*$", df, re.M)
    toolchain = re.search(r"^ARG RUST_TOOLCHAIN=(\d+\.\d+\.\d+)\s*$", df, re.M)
    text = r.read(path)
    if text is not None:
        if digest is None or not re.search(rf"^ARG UBUNTU_DIGEST={re.escape(digest.group(1))}\s*$", text, re.M):
            r.err(path, "must take the base by the build container's digest (`ARG UBUNTU_DIGEST=…` equal to src/packaging/Dockerfile's)")
        if not re.search(r"^FROM ubuntu:22.04@\$\{UBUNTU_DIGEST\}\s*$", text, re.M):
            r.err(path, "no `FROM ubuntu:22.04@${UBUNTU_DIGEST}`: a base is taken by digest, not by the tag")
        if toolchain is None or not re.search(rf"^ARG RUST_TOOLCHAIN={re.escape(toolchain.group(1))}\s*$", text, re.M):
            r.err(path, "must pin the build container's toolchain (`ARG RUST_TOOLCHAIN=x.y.z` equal to src/packaging/Dockerfile's)")
    s = r.read(script)
    if s is not None and f"-f packaging/{name}" not in s:
        r.err(script, f"does not build the instrument through `-f packaging/{name}`")
    for release_path in (RELEASE_BUILD, MAKEFILE, CI, RELEASE):
        t = r.read(release_path)
        if t is not None and name in t:
            r.err(release_path, f"names the instrument `{path}`: nothing is shipped from an instrument")


def check_make(r):
    mk = r.read(MAKEFILE)
    if mk is None:
        return
    for t in MAKE_TARGETS:
        if not re.search(rf"^{t}:", mk, re.M):
            r.err(MAKEFILE, f"target `{t}` is missing")
    if "release-build.sh" not in mk:
        r.err(MAKEFILE, "`make build` must call src/scripts/release-build.sh")
    if re.search(r"\bkt-app\b", mk):
        r.err(MAKEFILE, "names `kt-app`: the GUI is `kinetren` on disk")


def check_ci(r, pinned):
    ci = r.read(CI)
    if ci is None:
        return
    on = re.search(r"^on:\s*\n((?:[ \t]+.*\n|\s*\n)*)", ci, re.M)
    block = on.group(1) if on else ""
    if not re.search(r"^\s+push:", block, re.M) or not re.search(r"^\s+pull_request:", block, re.M):
        r.err(CI, "must run on both `push` and `pull_request`")
    if re.search(r"^\s+(branches|tags|paths)(-ignore)?:", block, re.M):
        r.err(CI, "must run on every push and pull request (no branch/tag/path filters)")
    if not re.search(r"^permissions:\s*\n\s+contents:\s*read\s*$", ci, re.M):
        r.err(CI, "top-level `permissions: contents: read` is required")
    if re.search(r":\s*write\b", ci):
        r.err(CI, "no write permission in CI")
    if not re.search(r"^concurrency:", ci, re.M) or not re.search(r"cancel-in-progress:\s*true", ci):
        r.err(CI, "a concurrency group with `cancel-in-progress: true` is required")
    # the picture job left the push pipeline (owner, 2026-12-27: «let's move it over»): the nightly
    # (03:00 UTC) and a manual dispatch run windows-build and windows-picture alone — every job
    # that is not the picture's feeder must skip those events; windows-build must skip none of
    # them (a gate there would leave the nightly without its artifact, and a skipped `needs`
    # would skip the picture's shards with it)
    jobs = ci_jobs(ci)
    for name in ("test", "flatpak", "ffmpeg9", "windows-test"):
        job = jobs.get(name, "")
        if not re.search(r"^    if: github\.event_name == 'push' \|\| github\.event_name == 'pull_request'\s*$",
                         job, re.M):
            r.err(CI, f"the `{name}` job must skip the nightly and a manual dispatch "
                      "(`if: github.event_name == 'push' || github.event_name == 'pull_request'`): "
                      "those events run windows-build and windows-picture alone")
    wb = jobs.get("windows-build", "")
    if wb and re.search(r"^    if:", wb, re.M):
        r.err(CI, "windows-build carries an `if` of its own: both pipelines need its artifact — the push's "
                  "`windows-test` and the nightly's picture shards alike — so it runs on every event")
    m = re.search(r"RUST_TOOLCHAIN:\s*\"?(\d+\.\d+\.\d+)\"?", ci)
    if not m:
        r.err(CI, "no `RUST_TOOLCHAIN: x.y.z` in env")
    elif pinned and m.group(1) != pinned:
        r.err(CI, f"RUST_TOOLCHAIN {m.group(1)} differs from the Dockerfile's {pinned}")
    if not re.search(r"RUSTFLAGS:\s*\"\"", ci):
        r.err(CI, "`RUSTFLAGS: \"\"` is required (the host's mold setting is not on the runner)")
    uploads = len(re.findall(r"uses:\s*actions/upload-artifact@", ci))
    short = [int(x) for x in re.findall(r"retention-days:\s*(\d+)", ci)]
    if uploads != len([d for d in short if d <= 3]) or len(short) != uploads:
        r.err(CI, "every artifact upload needs `retention-days` of 3 or less (only releases are kept)")


def ci_jobs(ci):
    """The jobs of a workflow as {name: text}: `  name:` at two spaces under `jobs:`."""
    body = ci[ci.index("\njobs:\n"):] if "\njobs:\n" in ci else ""
    parts = re.split(r"^  ([\w-]+):\n", body, flags=re.M)
    return dict(zip(parts[1::2], parts[2::2]))


def ci_steps(job):
    """The steps of a job, each as its text (a step starts with `      - ` at six spaces)."""
    return re.split(r"^      - ", job, flags=re.M)[1:]


# what decides the content of a cache, by what its `path` holds (t1421); no date or run number
CACHE_KEYS = [
    ("src/target/", ["env.RUST_TOOLCHAIN", "hashFiles('src/packaging/Dockerfile')", "hashFiles('src/Cargo.lock')"]),
    ("-image.tar.gz", ["hashFiles('src/packaging/Dockerfile')"]),
    (".flatpak-builder", ["hashFiles('src/packaging/flatpak/"]),
]
# the jobs that compile: what they must restore, and the line that compiles
CACHED_BUILDS = [
    ("windows-build", "src/target/win-container", "cargo nextest archive"),
    ("ffmpeg9", "src/target/ffmpeg-test-container", "ffmpeg-test.sh"),
    ("test", "Swatinem/rust-cache@", "cargo build"),
    ("flatpak", ".flatpak-builder", "flatpak-build.sh"),
]


def check_ci_caches(r):
    """Only the default branch writes a cache, every compiling job restores one before it
    compiles, and a key names what decides the content (change ci-speedup, t1420, t1421). Why: a
    cache written from a side branch competes for the repository's 10 GB with master's."""
    ci = r.read(CI) or ""
    jobs = ci_jobs(ci)
    for name, job in jobs.items():
        for step in ci_steps(job):
            if re.search(r"uses:\s*actions/cache@", step):
                r.err(CI, f"{name}: `actions/cache` saves from any branch: use actions/cache/restore "
                          "and a save step on the default branch")
            if re.search(r"uses:\s*actions/cache/save@", step) and not re.search(
                r"^\s*if:.*default_branch", step, re.M
            ):
                r.err(CI, f"{name}: an `actions/cache/save` step without a condition on the default branch")
            if re.search(r"uses:\s*Swatinem/rust-cache@", step) and not re.search(
                r"save-if:.*default_branch", step
            ):
                r.err(CI, f"{name}: `Swatinem/rust-cache` without a `save-if` on the default branch")
            if not re.search(r"uses:\s*actions/cache/restore@", step):
                continue
            key = re.search(r"^\s*key:(.*)$", step, re.M)
            key = key.group(1) if key else ""
            if re.search(r"github\.(run|sha)|date", key):
                r.err(CI, f"{name}: a cache key names a run or a date, not what decides the content")
            for held, needed in CACHE_KEYS:
                if held in step:
                    for n in needed:
                        if n not in key:
                            r.err(CI, f"{name}: the key of `{held}` lacks {n}")
    for name, restores, compiles in CACHED_BUILDS:
        steps = ci_steps(jobs.get(name, ""))
        at = [i for i, s in enumerate(steps) if restores in s and re.search(r"uses:.*(cache/restore|rust-cache)@", s)]
        built = [i for i, s in enumerate(steps) if compiles in s]
        if not at or not built or at[0] > built[0]:
            r.err(CI, f"{name}: compiles without restoring {restores} first")


def check_test_order(r):
    """Every test the nextest profile starts first exists (change ci-speedup, t1422): a renamed
    test would silently fall out of the order."""
    text = r.read(NEXTEST)
    if text is None:
        r.err(NEXTEST, "missing: the long tests start first")
        return
    named = re.findall(r"test\((t\d+[a-z]?)_\)", text)
    if not named:
        r.err(NEXTEST, "names no test")
    source = ""
    for top in ("src/libs", "src/apps", "src/plugins"):
        for d, _, files in os.walk(os.path.join(r.root, top)):
            for f in files:
                if f.endswith(".rs"):
                    with open(os.path.join(d, f), encoding="utf-8", errors="replace") as fh:
                        source += fh.read()
    for t in named:
        if not re.search(rf"\bfn {t}_", source):
            r.err(NEXTEST, f"no `#[test]` named {t}_…")


def check_release(r):
    rel = r.read(RELEASE)
    if rel is None:
        return
    on = re.search(r"^on:\s*\n((?:[ \t]+.*\n|\s*\n)*)", rel, re.M)
    block = on.group(1) if on else ""
    tags = re.search(r"^\s+tags:\s*(.*)$", block, re.M)
    keys = set(re.findall(r"^  (\w[\w-]*):", block, re.M))
    if keys != {"push"} or not tags or re.sub(r"[\s\[\]'\"]", "", tags.group(1)) != "v*" \
            or re.search(r"^\s+(branches|paths)(-ignore)?:", block, re.M):
        r.err(RELEASE, "must run only on pushed tags `v*`")
    writes = re.findall(r"^\s+([\w-]+):\s*write\s*$", rel, re.M)
    if writes != ["contents"]:
        r.err(RELEASE, f"exactly `contents: write` is allowed, found: {writes or 'none'}")
    if "src/scripts/release-build.sh" not in rel:
        r.err(RELEASE, "must build with src/scripts/release-build.sh")
    if "upload-artifact" in rel:
        r.err(RELEASE, "uploads no artifacts: files go to the release itself")
    if "--verify-tag" not in rel or ".sha256" not in rel:
        r.err(RELEASE, "`gh release create --verify-tag` with the tarball and its .sha256 is required")


def check_windows(r):
    df = r.read(DOCKERFILE)
    if df is not None:
        froms = re.findall(r"^FROM\s+(.*)$", df, re.M)
        if not any(re.match(r"base\s+AS\s+windows-cross\s*$", f) for f in froms):
            r.err(DOCKERFILE, "no `FROM base AS windows-cross` stage (the Windows cross-build)")
        if not any(re.match(r"windows-cross\s+AS\s+windows\s*$", f) for f in froms):
            r.err(DOCKERFILE, "no `FROM windows-cross AS windows` stage (wine for the Windows tests here)")
        if not froms or not re.match(r"base\s+AS\s+linux\s*$", froms[-1]):
            r.err(DOCKERFILE, "the last stage must be `FROM base AS linux`: a plain build stays Linux")
    mk = r.read(MAKEFILE)
    if mk is not None:
        for t in ["windows", "windows-test"]:
            if not re.search(rf"^{t}:", mk, re.M):
                r.err(MAKEFILE, f"target `{t}` is missing")
    rb = r.read(RELEASE_BUILD)
    if rb is not None:
        if "pe_checks()" not in rb or "x86_64-w64-mingw32-objdump" not in rb:
            r.err(RELEASE_BUILD, "no PE import check (`pe_checks` with mingw objdump): invariant 10 on Windows")
        if re.search(r"^\s*cp\b[^\n]*\.dll", rb, re.M | re.I):
            r.err(RELEASE_BUILD, "the zip must carry no DLL: FFmpeg is found or downloaded, never shipped")
    rel = r.read(RELEASE)
    if rel is not None:
        if "release-build.sh --target windows" not in rel:
            r.err(RELEASE, "must build the Windows zip with `release-build.sh --target windows`")
        if "windows-x86_64.zip" not in rel or "windows-x86_64.zip.sha256" not in rel:
            r.err(RELEASE, "must attach the Windows zip and its .sha256")
    ci = r.read(CI)
    if ci is not None:
        job = re.search(r"^  windows-test:\s*\n((?:    .*\n|\s*\n)*)", ci, re.M)
        if not job:
            r.err(CI, "no `windows-test` job")
        else:
            body = job.group(1)
            if not re.search(r"runs-on:\s*windows-latest", body):
                r.err(CI, "the windows-test job runs on `windows-latest`")
            if not re.search(r"needs:\s*windows-build", body):
                r.err(CI, "the windows-test job needs `windows-build` (the cross-built archive)")
            if "nextest run --archive-file" not in body:
                r.err(CI, "the windows-test job runs `cargo nextest run --archive-file …`")
            if re.search(r"cargo (build|test)\b", body):
                r.err(CI, "nothing is compiled on the Windows runner (one toolchain: the cross-build)")
            if "sha256sum -c" not in body:
                r.err(CI, "the Windows job checks the pinned FFmpeg's SHA-256")
        wb = re.search(r"^  windows-build:\s*\n((?:    .*\n|\s*\n)*)", ci, re.M)
        if not wb:
            r.err(CI, "no `windows-build` job (the cross-built archive and the FFmpeg folder "
                      "for the windows-latest jobs)")
        else:
            # the pin is read where the fetch is: windows-build's step (the jobs that take the
            # folder check it by the sums it travels with — check_windows_picture's word)
            check_windows_pin(r, wb.group(1))


def check_windows_pin(r, ci_job):
    """One Windows FFmpeg pin (ffmpeg-9, t860): the version and SHA-256 of the program's
    Download button (`ffmpeg_setup.rs`, the folder name in kt-dirs), of the tests' fetch script
    and of CI's windows-build fetch are one — the tests must load the build people download.
    windows-build checks the archive and unpacks it into `src/target/ffmpeg-win/<the pinned
    version>`, the folder that rides in the windows-tests artifact; the windows-latest jobs
    check the folder they receive by the sums that travel with it (their own CDN fetch was the
    red-cancel outlier — the 2026-12-27 survey), which is `check_windows_picture`'s word
    (found-defects 855, its second cause)."""
    pins = {}
    v = re.search(r"ffmpeg-(\d+\.\d+(?:\.\d+)?)-full_build-shared\.7z", ci_job)
    h = re.search(r'echo "([0-9a-f]{64})  ffmpeg\.7z"', ci_job)
    pins[CI] = (v.group(1) if v else None, h.group(1) if h else None)
    fetch = r.read(FETCH_WIN)
    if fetch is not None:
        v = re.search(r"^VERSION=(\S+)\s*$", fetch, re.M)
        h = re.search(r"^SHA256=([0-9a-f]{64})\s*$", fetch, re.M)
        pins[FETCH_WIN] = (v.group(1) if v else None, h.group(1) if h else None)
    setup = r.read(FFMPEG_SETUP)
    if setup is not None:
        v = re.search(r'PINNED_ARCHIVE: &str = "ffmpeg-([^"]+)-full_build-shared\.7z"', setup)
        h = re.search(r'PINNED_SHA256: &str = "([0-9a-f]{64})"', setup)
        pins[FFMPEG_SETUP] = (v.group(1) if v else None, h.group(1) if h else None)
    dirs = r.read(KT_DIRS)
    if dirs is not None:
        v = re.search(r'FFMPEG_DOWNLOAD_VERSION: &str = "([^"]+)"', dirs)
        pins[KT_DIRS] = (v.group(1) if v else None, None)
    want = pins.get(FFMPEG_SETUP)
    if not want or None in want:
        r.err(FFMPEG_SETUP, "no `PINNED_ARCHIVE`/`PINNED_SHA256` of the Download button")
        return
    if f"-osrc/target/ffmpeg-win/{want[0]}" not in ci_job:
        r.err(CI, "windows-build unpacks the pinned build into `src/target/ffmpeg-win/<the pinned version>` "
                  "— the folder that rides in the windows-tests artifact and that the windows-latest jobs "
                  "check by the sums beside it")
    for rel, (ver, sha) in pins.items():
        if ver != want[0] or (sha is not None and sha != want[1]) or (rel != KT_DIRS and sha is None):
            r.err(rel, f"the Windows FFmpeg pin must be {want[0]} / {want[1][:12]}… (the Download button's), found {ver} / {(sha or '-')[:12]}")


def check_ffmpeg_test(r):
    """FFmpeg 9 on Linux (change ffmpeg-9, t866): the test-only `ffmpeg-test` stage builds the
    pinned source tarball, the vendored headers come from the same pin, `make ffmpeg-test` and
    the `ffmpeg9` CI job run it with the expected major, and no release takes from it."""
    df = r.read(DOCKERFILE)
    pin = None
    if df is not None:
        m = re.search(r"^FROM base-noble AS ffmpeg-test\s*\n(.*?)(?=^FROM\s)", df, re.M | re.S)
        if not m:
            r.err(DOCKERFILE, "no `FROM base-noble AS ffmpeg-test` stage (FFmpeg 9 for the Linux tests)")
        else:
            stage = m.group(1)
            v = re.search(r"^ARG FFMPEG_VERSION=(\S+)\s*$", stage, re.M)
            h = re.search(r"^ARG FFMPEG_SHA256=([0-9a-f]{64})\s*$", stage, re.M)
            if not v or not h:
                r.err(DOCKERFILE, "the ffmpeg-test stage pins `ARG FFMPEG_VERSION` and `ARG FFMPEG_SHA256`")
            else:
                pin = (v.group(1), h.group(1))
            if "sha256sum -c" not in stage:
                r.err(DOCKERFILE, "the ffmpeg-test stage checks the tarball's SHA-256")
    vendor = r.read(VENDOR_HEADERS)
    if vendor is not None and pin is not None:
        v = re.search(r'^VERSION="\$\{1:-([^}]+)\}"', vendor, re.M)
        h = re.search(r'^SHA256="\$\{2:-([0-9a-f]{64})\}"', vendor, re.M)
        if not v or not h or (v.group(1), h.group(1)) != pin:
            r.err(VENDOR_HEADERS, f"the headers' pin must equal the ffmpeg-test stage's {pin}")
    mk = r.read(MAKEFILE)
    if mk is not None and not re.search(r"^ffmpeg-test:.*\n\t.*scripts/ffmpeg-test\.sh", mk, re.M):
        r.err(MAKEFILE, "target `ffmpeg-test` calling src/scripts/ffmpeg-test.sh is missing")
    ci = r.read(CI)
    if ci is not None:
        job = re.search(r"^  ffmpeg9:\s*\n((?:    .*\n|\s*\n)*)", ci, re.M)
        if not job:
            r.err(CI, "no `ffmpeg9` job (the FFmpeg tests against FFmpeg 9)")
        else:
            body = job.group(1)
            if not re.search(r"KT_EXPECT_FFMPEG_MAJOR:\s*\"?9\"?", body):
                r.err(CI, "the ffmpeg9 job sets `KT_EXPECT_FFMPEG_MAJOR: \"9\"` (t865)")
            if "src/scripts/ffmpeg-test.sh" not in body:
                r.err(CI, "the ffmpeg9 job runs src/scripts/ffmpeg-test.sh")
    rb = r.read(RELEASE_BUILD)
    if rb is not None and "ffmpeg-test" in rb:
        r.err(RELEASE_BUILD, "takes from the ffmpeg-test stage: its FFmpeg is for tests, never shipped")


# the three variables the Vulkan loader reads through `loader_secure_getenv`, which gives a process of high
# integrity nothing (Vulkan-Loader v1.4.335, `loader/loader_environment.c`)
DRIVER_VARIABLES = ("VK_DRIVER_FILES", "VK_ICD_FILENAMES", "VK_ADD_DRIVER_FILES")
VULKAN_DRIVERS_KEY = "HKLM\\SOFTWARE\\Khronos\\Vulkan\\Drivers"
# the two variables with which the Windows jobs' tests are told FFmpeg's folder (kt-ffmpeg's search)
FFMPEG_VARIABLES = ("KT_FFMPEG_WIN_DIR", "KINETREN_FFMPEG_DIR")


def uncommented(text):
    """The lines that are not comments: what the workflow does, not what it says about it. A comment may
    quote the key or the call it explains (`shell: cmd`, `LoadLibraryExW`), and that quote is not a check met."""
    return "\n".join(line for line in text.split("\n") if not line.lstrip().startswith("#"))


def written_logs(step):
    """The `.log` files a step writes by `tee`, each against the step's working directory — the
    workflow's root when it has none, which is where `actions/upload-artifact` reads them."""
    wd = re.search(r"^\s*working-directory:\s*(\S+)\s*$", step, re.M)
    return [os.path.normpath(os.path.join(wd.group(1) if wd else "", name)).replace(os.sep, "/")
            for name in re.findall(r"\btee\s+(\S+\.log)\b", step)]


def check_windows_picture(r):
    """The picture job of Windows names lavapipe to the loader where an administrator's process reads it
    (change windows-picture-icd-registry, found-defects 855, t4645). GitHub's runner runs the job with an
    administrator's token, and the loader of the pin (VulkanRT 1.4.335.0) gives a process of high integrity none
    of `VK_DRIVER_FILES`, `VK_ICD_FILENAMES` or `VK_ADD_DRIVER_FILES`: the job's first run on the real runner found
    no driver. The manifest is registered in `HKLM\\SOFTWARE\\Khronos\\Vulkan\\Drivers` — a `REG_DWORD` 0 whose
    name is its path, by a `shell: cmd` step (in bash Git's MSYS rewrites `/v`) — and two steps before the tests
    make the next red name itself. The job also takes FFmpeg for Windows from the windows-tests artifact,
    checked by the sums it travels with — its first run fetched none, and 32 of its tests said `FFmpeg not
    found` — and names the folder to its tests by the same two variables. And the job is off the push pipeline
    (owner, 2026-12-27: «let's move it over», the survey's lever — its wall held every push back): the workflow's
    `on:` carries `schedule:` (a nightly cron, 03:00 UTC) and `workflow_dispatch:`, and the job's own `if` admits
    those two events alone — a push or a pull request does not wait for the picture (check_ci holds the other
    side: every job that is not windows-build must skip those events, and windows-build must carry no gate).
    The logs its steps write are the
    ones its upload step takes. Comments are not read: a key or a call quoted in one is not a check met."""
    ci = r.read(CI)
    if ci is None:
        return
    job = ci_jobs(ci).get("windows-picture")
    if job is None:
        r.err(CI, "no `windows-picture` job")
        return
    on = re.search(r"^on:\s*\n((?:[ \t]+.*\n|\s*\n)*)", ci, re.M)
    on_block = on.group(1) if on else ""
    if not (re.search(r"^\s+schedule:\s*$", on_block, re.M) and re.search(r"^\s+- cron: ", on_block, re.M)):
        r.err(CI, "the workflow's `on:` carries `schedule:` with a cron: the picture job's nightly home "
                  "(owner, 2026-12-27: «давай переносить» — it left the push pipeline)")
    if not re.search(r"^\s+workflow_dispatch:\s*$", on_block, re.M):
        r.err(CI, "the workflow's `on:` carries `workflow_dispatch:`: the picture job runs on demand from the UI "
                  "(owner, 2026-12-27: «давай переносить»)")
    if not re.search(r"^    if: github\.event_name == 'schedule' \|\| github\.event_name == 'workflow_dispatch'\s*$",
                     job, re.M):
        r.err(CI, "the windows-picture job runs on the nightly (`schedule`) and a manual dispatch only, not on "
                  "`push` or `pull_request` (owner, 2026-12-27: «давай переносить» — a push does not wait for "
                  "the picture)")
    code = uncommented(job)
    for var in DRIVER_VARIABLES:
        if re.search(rf"\b{var}\s*[=:]", code):
            r.err(CI, f"the windows-picture job sets `{var}`: the runner is an administrator and the loader "
                      "ignores a driver named by a variable (found-defects 855) — the manifest goes in the registry")
    steps = [uncommented(s) for s in ci_steps(job)]
    tests = [i for i, s in enumerate(steps) if "cargo nextest run" in s]
    if not tests:
        r.err(CI, "the windows-picture job runs `cargo nextest run`: its probes are placed before the tests")
    before = steps[:tests[0]] if tests else steps
    key = VULKAN_DRIVERS_KEY
    reg = [s for s in before if f'reg add "{key}"' in s]
    if not reg:
        r.err(CI, f"the windows-picture job registers lavapipe's manifest in `{key}` by a `reg add` before its "
                  "tests (found-defects 855: the runner is an administrator, and the loader ignores a driver named "
                  "by a variable)")
    else:
        s = reg[0]
        if not (re.search(r"/t REG_DWORD\b", s) and re.search(r"/d 0\b", s)
                and re.search(r'/v "%GITHUB_WORKSPACE%\\vk\\lvp_icd\.x86_64\.json"', s)):
            r.err(CI, "the windows-picture job registers the manifest as a `REG_DWORD` 0 whose name is the path "
                      "of `lvp_icd.x86_64.json`")
        if not re.search(r"^\s*shell:\s*cmd\s*$", s, re.M):
            r.err(CI, "the windows-picture job registers the manifest in a `shell: cmd` step (in bash Git's MSYS "
                      "rewrites `/v`)")
    # FFmpeg for Windows rides in the windows-tests artifact: windows-build fetches the pinned build, checks its
    # SHA-256 and uploads the unpacked folder with the sums (the CDN fetch was the red-cancel outlier — run
    # 52002762601); the job checks the folder it received by those sums before its tests and names it to them by
    # the two variables checked below (found-defects 855, the second cause: 32 tests of its first run said
    # `FFmpeg not found`)
    ffmpeg = [s for s in before if "sha256sum -c" in s and "ffmpeg-win" in s]
    version = None
    if not ffmpeg:
        r.err(CI, "the windows-picture job takes FFmpeg for Windows from the windows-tests artifact, checked by "
                  "its sums (`sha256sum -c`) before its tests: its filter takes `package(kt-media)`, whose "
                  "tests said `FFmpeg not found` (found-defects 855; the CDN fetch was the red-cancel outlier "
                  "the 2026-12-27 survey killed)")
    else:
        m = re.search(r"ffmpeg-win/(\d+\.\d+(?:\.\d+)?)", ffmpeg[0])
        version = m.group(1) if m else None
        if version is None:
            r.err(CI, "the windows-picture job's FFmpeg check names the folder "
                      "`src/target/ffmpeg-win/<the pinned version>` it received")
    if tests:
        folder = re.escape(version or "")
        named = [re.search(rf"^\s*{var}:\s*.*ffmpeg-win\\{folder}\s*$", steps[tests[0]], re.M)
                 for var in FFMPEG_VARIABLES]
        if version is None or not all(named):
            r.err(CI, "the windows-picture job's tests name FFmpeg's folder by `KT_FFMPEG_WIN_DIR` and "
                      "`KINETREN_FFMPEG_DIR`, the folder the job unpacked (as the `windows-test` job's tests do; "
                      "found-defects 855)")
    if not any(re.search(r"VK_LOADER_DEBUG=error,warn\s+vk/vulkaninfo\.exe\s+--summary\b", s)
               and re.search(r"grep\s+-q\s+llvmpipe\b", s) for s in before):
        r.err(CI, "the windows-picture job runs `vulkaninfo.exe --summary` with `VK_LOADER_DEBUG=error,warn` before "
                  "its tests and is red unless `llvmpipe` is listed")
    loader = next((s for s in before if "LoadLibraryExW" in s), "")
    tests_step = steps[tests[0]] if tests else ""
    unpack_at = next((i for i, s in enumerate(steps) if "nextest list" in s and "--extract-to bin/extracted" in s), None)
    unpack = steps[unpack_at] if unpack_at is not None else ""
    deps = "src\\bin\\extracted\\target\\x86_64-pc-windows-gnu\\debug\\deps"
    junction = next((i for i, s in enumerate(steps) if "mklink /J D:\\kt" in s), None)
    loader_at = next((i for i, s in enumerate(steps) if "LoadLibraryExW" in s), None)
    if not (unpack_at is not None
            and junction is not None and junction < unpack_at
            and loader_at is not None and unpack_at < loader_at
            and re.search(r"mkdir -p bin/extracted", unpack)
            and re.search(r"--extract-to bin/extracted --extract-overwrite", unpack)
            and re.search(r"::\s*LoadLibraryExW\s*\(\s*\(Join-Path\s+\$first\.DirectoryName\s+'vulkan-1\.dll'\)", loader)
            and "Copy-Item $job $deps -Force" in loader
            and f"'{deps}'" in loader
            and "--extract-to bin/extracted" in tests_step
            and "--extract-overwrite" in tests_step):
        r.err(CI, "the windows-picture job moves the junction up (`mklink /J D:\\kt`, what `--workspace-remap` "
                  "names — its root manifest must exist), unpacks the archive BEFORE its loader guard "
                  "(`mkdir -p bin/extracted` — nextest makes no destination folder — then `nextest list "
                  "--archive-file … --extract-to bin/extracted --extract-overwrite --workspace-remap`), copies its "
                  "`vulkan-1.dll` beside the tests' executables there (`" + deps + "`), loads it by its FULL path "
                  "before its tests, red unless the module loaded is that copy; the tests step re-extracts with "
                  "`--extract-to bin/extracted --extract-overwrite` (an existing destination without it is an "
                  "error, and with it the archive's files are rewritten and the copy — which the archive does not "
                  "hold — stays); a step AFTER the tests (`The copy outlived the tests' unpack`) is red unless the "
                  "copy stands beside the executables still (found-defects 1358: the runner's image ships its own "
                  "loader in System32, and the application's folder comes first in the search order — the loader "
                  "beside the tests is the one they load; the first cut put the guard before the extraction, the "
                  "second had no mkdir, no junction first and no overwrite in the tests step — the orchestrator's "
                  "proofs on an archive)")
    survived = next((s for s in steps if "The copy outlived the tests' unpack" in s), "")
    survived_at = next((i for i, s in enumerate(steps) if "The copy outlived the tests' unpack" in s), None)
    if tests and not (survived
                      and survived_at is not None and survived_at > tests[0]
                      and deps in survived
                      and "vulkan-1.dll" in survived
                      and "Test-Path" in survived
                      and "::error::" in survived):
        r.err(CI, "the windows-picture job checks after its tests that the loader's copy still stands beside "
                  "the tests' executables (`Test-Path` of `" + deps + "\\vulkan-1.dll`), red by its own "
                  "`::error::` — a second extraction that dropped the copy would otherwise go green on the "
                  "System32 loader (found-defects 1358)")
    # the logs the steps write are the logs the upload takes: `upload-artifact` reads the workflow's root, and a
    # step of another working directory writes `../x.log` one above the workspace (the review's A1)
    uploads = [s for s in steps if re.search(r"uses:\s*actions/upload-artifact@", s)]
    if not uploads:
        r.err(CI, "the windows-picture job uploads its logs: no `actions/upload-artifact` step")
    taken = set(re.findall(r"(\S+\.log)\b", uploads[0])) if uploads else set()
    written = {name for s in steps for name in written_logs(s)}
    for name in sorted(written ^ taken):
        r.err(CI, "the windows-picture job uploads the logs its steps write: "
                  f"`{name}` is " + ("written by a step and not taken by the upload step" if name in written
                                     else "taken by the upload step and written by none")
                  + " (`upload-artifact` reads the workflow's root; a step of another working directory writes "
                    "`../x.log` outside the workspace)")
    # a probe step that is not there is named above; one that is there must write its log for the upload
    probe = next((s for s in before if "vulkaninfo.exe --summary" in s), "")
    if probe and not written_logs(probe):
        r.err(CI, "the windows-picture job's vulkaninfo step writes its log by `tee`, for the upload step")


def check_windows_test_wer(r):
    """The `windows-test` job keeps WER's evidence of a test that dies natively (found-defects 860: t4455 died with
    0xc0000005 on the real runner and the log holds no stack; t4658). Before the tests, a `shell: powershell` step
    that never fails the job (`continue-on-error`) turns WER on, shows no dialog, sets LocalDumps — a mini dump
    (`DumpType` 1) of every process that dies, into `wer-dumps` of the workspace, counted (`DumpCount`) — prints WER's
    policy key and writes the moment to `WER_SINCE` in ascii. After the tests, at a failure and before the upload, a
    step reads the Application log's errors since that moment — Id 1000 and 1001 of WER's two providers: the
    faulting module and its offset, the report and its dump — into the job's log and into `wer-application.log` in
    the workflow's root, as UTF-8 with no BOM; and an upload step at a failure takes the dumps and that log, kept
    as the test log is. The tests' step sets `KT_FAULT_RECORD` for them (kt-time's `fault`): WER kept nothing of
    the second death, so the process records itself on its stderr before the death goes on. One drift is one
    error: each line reads the step it is about. Comments are not read."""
    ci = r.read(CI)
    if ci is None:
        return
    job = ci_jobs(ci).get("windows-test")
    if job is None:
        return  # check_windows_has said it
    # a step's lines without its name and its comments: a key or a call in the name is not a check met either
    code = [uncommented(re.sub(r"^name:[^\n]*\n", "", s, count=1)) for s in ci_steps(job)]
    tests = [i for i, s in enumerate(code) if "cargo nextest run" in s]
    if not tests:
        return  # and here
    first = tests[0]
    if not re.search(r"^\s*KT_FAULT_RECORD:\s*[\"']?1[\"']?\s*$", code[first], re.M):
        r.err(CI, "the windows-test job sets `KT_FAULT_RECORD` to 1 for its tests: a test that dies natively "
                  "records itself on its stderr — the code, its module and offset, the frames (found-defects 860)")
    uploads = [i for i, s in enumerate(code)
               if i > first and re.search(r"uses:\s*actions/upload-artifact@", s)
               and re.search(r"^\s*wer-dumps/\s*$", s, re.M)]
    dumps = [i for i, s in enumerate(code) if "DumpFolder" in s]
    if not dumps:
        r.err(CI, "the windows-test job sets WER's LocalDumps before its tests: a test that dies natively leaves a "
                  "dump (found-defects 860)")
    else:
        i, s = dumps[0], code[dumps[0]]
        if not re.search(r"\bLocalDumps\b", s):
            r.err(CI, "the windows-test job sets WER's LocalDumps before its tests: a test that dies natively "
                      "leaves a dump (found-defects 860)")
        if i > first:
            r.err(CI, "the windows-test job sets WER's LocalDumps before its tests")
        if not re.search(r"^\s*shell:\s*powershell\s*$", s, re.M):
            r.err(CI, "the windows-test job sets WER's LocalDumps in a `shell: powershell` step (in bash Git's MSYS "
                      "rewrites the arguments)")
        if not re.search(r"^\s*continue-on-error:\s*true\s*$", s, re.M):
            r.err(CI, "the windows-test job's LocalDumps step never fails the job (`continue-on-error: true`): the "
                      "evidence is a bonus, the tests are the job")
        if not re.search(r"DumpType\s+-Value\s+1\b", s):
            r.err(CI, "the windows-test job's LocalDumps are mini dumps (`DumpType` 1)")
        if not (re.search(r"Join-Path\s+\$env:GITHUB_WORKSPACE\s+'wer-dumps'", s)
                and re.search(r"DumpFolder\s+-Value\s+\$dumps\b", s)):
            r.err(CI, "the windows-test job's LocalDumps go to `wer-dumps` of the workspace")
        if not re.search(r"DumpCount\s+-Value\s+\d+\b", s):
            r.err(CI, "the windows-test job's LocalDumps are counted (`DumpCount`)")
        if not re.search(r"New-ItemProperty\s+-Path\s+\$wer\s+-Name\s+Disabled\s+-Value\s+0\b", s):
            r.err(CI, "the windows-test job's LocalDumps step turns WER on (`Disabled` 0)")
        if not re.search(r"New-ItemProperty\s+-Path\s+\$wer\s+-Name\s+DontShowUI\s+-Value\s+1\b", s):
            r.err(CI, "the windows-test job's LocalDumps step shows no WER dialog (`DontShowUI` 1): a dialog holds "
                      "a dying test until a hand dismisses it")
        if not re.search(r"Policies\\Microsoft\\Windows\\Windows Error Reporting", s):
            r.err(CI, "the windows-test job's LocalDumps step prints WER's policy key (`Disabled` under "
                      "`Policies`): it outranks the one the step sets")
        if not re.search(r"WER_SINCE=.*GITHUB_ENV", s):
            r.err(CI, "the windows-test job's LocalDumps step writes the moment to `WER_SINCE`")
        elif not re.search(r"WER_SINCE=.*-Encoding\s+ascii\b", s):
            r.err(CI, "the windows-test job's LocalDumps step writes `WER_SINCE` in ascii (Windows PowerShell's "
                      "`utf8` writes a BOM, and one before a name makes the runner miss it)")
    seen = [i for i, s in enumerate(code) if "Get-WinEvent" in s]
    if not seen:
        r.err(CI, "the windows-test job prints the Application log's errors after its tests, at a failure")
    else:
        i, s = seen[0], code[seen[0]]
        if i < first:
            r.err(CI, "the windows-test job prints the Application log's errors after its tests")
        if not re.search(r"^\s*if:\s*failure\(\)\s*$", s, re.M):
            r.err(CI, "the windows-test job prints the Application log's errors at a failure")
        if not (re.search(r"LogName\s*=\s*'Application'", s) and re.search(r"Id\s*=\s*1000\s*,\s*1001\b", s)):
            r.err(CI, "the windows-test job reads the Application log's errors of Id 1000 and 1001: the faulting "
                      "module and the dump")
        if not re.search(r"ProviderName\s*=\s*'Application Error'\s*,\s*'Windows Error Reporting'", s):
            r.err(CI, "the windows-test job reads the Application log's errors of WER's two providers alone "
                      "(`ProviderName`: Application Error, Windows Error Reporting)")
        if not (re.search(r"\$env:WER_SINCE\b", s) and re.search(r"StartTime\s*=\s*\$since\b", s)):
            r.err(CI, "the windows-test job reads the Application log since the LocalDumps step (`WER_SINCE`)")
        if not re.search(r"\[System\.IO\.File\]::WriteAllText\(\s*\(?\s*Join-Path\s+\$env:GITHUB_WORKSPACE\s+"
                         r"'wer-application\.log'", s):
            if re.search(r"Tee-Object", s):
                r.err(CI, "the windows-test job's WER step writes `wer-application.log` as UTF-8 with no BOM "
                          "(`[System.IO.File]::WriteAllText`): Windows PowerShell's `Tee-Object` writes UTF-16")
            else:
                r.err(CI, "the windows-test job's WER step writes the Application log's errors to "
                          "`wer-application.log` in the workflow's root (`upload-artifact` reads no other folder)")
        # before the upload that takes the log: after it, the artifact has no `wer-application.log`
        if uploads and seen[0] > uploads[0]:
            r.err(CI, "the windows-test job prints the Application log's errors before the upload that takes them")
    if not uploads:
        r.err(CI, "the windows-test job uploads WER's dumps (`wer-dumps/`)")
    else:
        u = code[uploads[0]]
        if not re.search(r"^\s*wer-application\.log\s*$", u, re.M):
            r.err(CI, "the windows-test job's upload of the dumps takes `wer-application.log` too")
        if not re.search(r"^\s*if:\s*failure\(\)\s*$", u, re.M):
            r.err(CI, "the windows-test job's upload of the dumps runs at a failure only")
        if not re.search(r"retention-days:\s*3\b", u):
            r.err(CI, "the windows-test job's upload of the dumps is kept as the test log is (`retention-days: 3`)")


def check_readme(r):
    md = r.read(README)
    if md is None:
        return
    m = re.search(r"^## Install\s*\n(.*?)(?=^## )", md, re.M | re.S)
    if not m:
        r.err(README, "no `## Install` section")
        return
    sec = m.group(1)
    if not re.search(r"^make\s*$", sec, re.M) or not re.search(r"^make install\s*$", sec, re.M):
        r.err(README, "the install section must show `make` and `make install`")
    if re.search(r"\bkt-app\b", sec.replace("-p kt-app", "")):
        r.err(README, "the install section names `kt-app`: the program is `kinetren`")


def check_binary_name(r):
    man = r.read(APP_MANIFEST)
    if man is not None and not re.search(
        r'^\[\[bin\]\]\s*\nname = "kinetren"\s*\npath = "src/main.rs"', man, re.M
    ):
        r.err(APP_MANIFEST, '`[[bin]] name = "kinetren"` is required')
    de = r.read(DESKTOP)
    if de is not None:
        if not re.search(r"^Exec=kinetren(\s|$)", de, re.M):
            r.err(DESKTOP, "`Exec=kinetren` is required")
    ins = r.read(INSTALL)
    if ins is not None:
        if not re.search(r"^install -m 755 kinetren kt-cli ", ins, re.M):
            r.err(INSTALL, "must install `kinetren` and `kt-cli`")
        if 'rm -f "$BIN/kt-app"' not in ins:
            r.err(INSTALL, "must remove the `kt-app` an older install left")


def read_app_id(r):
    """The application ID from the kt-app constant; `None` (with the error) when it is missing."""
    src = r.read(APP_ID_SRC)
    m = re.search(APP_ID_RE, src or "", re.M)
    if not m:
        r.err(APP_ID_SRC, "`pub const APP_ID: &str = \"…\";` is required (the one application ID)")
        return None
    app_id = m.group(1)
    if not re.fullmatch(r"[A-Za-z][A-Za-z0-9_]*(\.[A-Za-z][A-Za-z0-9_-]*){2,4}", app_id):
        r.err(APP_ID_SRC, f"APP_ID {app_id!r} is not a reverse-DNS ID of 3-5 parts")
    return app_id


def check_app_id(r, app_id):
    """Every copy of the ID is the same string (change flatpak-flathub, t966): the desktop file's name,
    `Icon=` and `StartupWMClass=`, the icon and MIME package file names, what install.sh and
    release-build.sh install and pack, and — once they exist — the Flatpak manifest and the metainfo."""
    de = r.read(DESKTOP)
    if de is not None:
        for key in ["Icon", "StartupWMClass"]:
            m = re.search(rf"^{key}=(.*)$", de, re.M)
            got = m.group(1).strip() if m else "(none)"
            if got != app_id:
                r.err(DESKTOP, f"`{key}={got}` differs from APP_ID `{app_id}` ({APP_ID_SRC})")
    for rel in [f"src/packaging/{app_id}.svg"] + [f"src/packaging/icons/{s}/{app_id}.png" for s in ICON_SIZES]:
        if not os.path.exists(os.path.join(r.root, rel)):
            r.err(rel, f"missing: the icon is named by APP_ID `{app_id}`")
    ins = r.read(INSTALL)
    if ins is not None:
        # the names are written once through `ID=<app id>` and `$ID.<ext>`, or literally
        via_var = re.search(rf"^ID={re.escape(app_id)}\s*$", ins, re.M) is not None
        for name in [f"{app_id}.desktop", f"{app_id}.svg", f"{app_id}.png", f"{app_id}.xml"]:
            ext = name[len(app_id):]
            if name not in ins and not (via_var and f"$ID{ext}" in ins):
                r.err(INSTALL, f"must install `{name}` (named by APP_ID `{app_id}`)")
        for former in FORMER_DESKTOP_NAMES:
            if not re.search(rf"^\s*rm -f .*{re.escape(former)}", ins, re.M):
                r.err(INSTALL, f"must remove `{former}` an older install left under the former desktop name")
    rb = r.read(RELEASE_BUILD)
    if rb is not None:
        for name in [f"packaging/{app_id}.desktop", f"packaging/{app_id}.svg", f"packaging/{app_id}.xml"]:
            if name not in rb:
                r.err(RELEASE_BUILD, f"the tarball must carry `{name}` (named by APP_ID `{app_id}`)")
    # the live rig finds the window by its X11 class, which is the ID (a stale copy made every
    # live scenario report "the kt-app window did not appear")
    probe = r.read(UI_PROBE)
    if probe is not None:
        m = re.search(r'^WM_CLASS = "([^"]*)"', probe, re.M)
        got = m.group(1) if m else "(none)"
        if got != app_id:
            r.err(UI_PROBE, f"`WM_CLASS = \"{got}\"` differs from APP_ID `{app_id}`")
    manifest = f"src/packaging/flatpak/{app_id}.yml"
    flatpak_dir = os.path.join(r.root, "src/packaging/flatpak")
    if os.path.isdir(flatpak_dir):
        for f in os.listdir(flatpak_dir):
            if f.endswith(".yml") and f != f"{app_id}.yml":
                r.err(f"src/packaging/flatpak/{f}", f"a manifest named `{f}` differs from APP_ID `{app_id}`")
        text = r.read(manifest)
        if text is not None:
            m = re.search(r"^id:\s*(\S+)", text, re.M)
            got = m.group(1) if m else "(none)"
            if got != app_id:
                r.err(manifest, f"`id: {got}` differs from APP_ID `{app_id}`")
    meta = f"src/packaging/{app_id}.metainfo.xml"
    meta_files = [f for f in os.listdir(os.path.join(r.root, "src/packaging")) if f.endswith(".metainfo.xml")] \
        if os.path.isdir(os.path.join(r.root, "src/packaging")) else []
    for f in meta_files:
        if f != f"{app_id}.metainfo.xml":
            r.err(f"src/packaging/{f}", f"a metainfo named `{f}` differs from APP_ID `{app_id}`")
    if meta_files:
        text = r.read(meta) or ""
        m = re.search(r"<id>([^<]+)</id>", text)
        got = m.group(1) if m else "(none)"
        if got != app_id:
            r.err(meta, f"`<id>{got}</id>` differs from APP_ID `{app_id}`")
        m = re.search(r'<launchable type="desktop-id">([^<]+)</launchable>', text)
        got = m.group(1) if m else "(none)"
        if got != f"{app_id}.desktop":
            r.err(meta, f"`<launchable>{got}</launchable>` differs from `{app_id}.desktop`")


def check_flatpak(r, app_id):
    """The manifest's shape (change flatpak-flathub, t967): the runtime branch maps to an FFmpeg major
    the loader supports, no `ffmpeg-full` on >= 25.08, exactly the finish-args of D5 with a reason
    each, no module shipping FFmpeg, the version and telemetry environment, the `ldd` check."""
    manifest = f"src/packaging/flatpak/{app_id}.yml"
    text = r.read(manifest)
    if text is None:
        return
    lines = text.splitlines()
    def field(key):
        m = re.search(rf"^{key}:\s*'?([^'\s]+)'?\s*$", text, re.M)
        return m.group(1) if m else None
    if field("runtime") != "org.freedesktop.Platform" or field("sdk") != "org.freedesktop.Sdk":
        r.err(manifest, "runtime/sdk must be org.freedesktop.Platform/org.freedesktop.Sdk")
    branch = field("runtime-version")
    table = {}
    for line in (r.read(RUNTIME_FFMPEG) or "").splitlines():
        cols = line.split()
        if len(cols) >= 3 and not line.startswith("#"):
            table[cols[0]] = int(cols[1])
    supported = [int(m) for m in re.findall(r"^\s*\((\d+), Majors", r.read(LOADER_MAJORS) or "", re.M)]
    if branch not in table:
        r.err(manifest, f"runtime-version {branch} has no row in {RUNTIME_FFMPEG} (branch -> FFmpeg major)")
    elif table[branch] not in supported:
        r.err(manifest, f"runtime-version {branch} has FFmpeg {table[branch]}, the loader supports {supported}")
    try:
        newer = branch is not None and tuple(int(x) for x in branch.split(".")) >= (25, 8)
    except ValueError:
        newer = False
    # the rules read the manifest without its comments (a comment may name what is forbidden)
    code = "\n".join(l for l in lines if not l.strip().startswith("#"))
    if newer and "ffmpeg-full" in code:
        r.err(manifest, f"`ffmpeg-full` on runtime {branch}: codecs-extra replaced it in 25.08")
    # finish-args: the block, each item preceded by a comment
    start = next((i for i, l in enumerate(lines) if l.startswith("finish-args:")), None)
    args = []
    if start is None:
        r.err(manifest, "no finish-args")
    else:
        prev_comment = False
        for l in lines[start + 1:]:
            if l and not l.startswith(" "):
                break
            t = l.strip()
            if t.startswith("#"):
                prev_comment = True
                continue
            if t.startswith("- "):
                arg = t[2:].strip()
                args.append(arg)
                if not prev_comment:
                    r.err(manifest, f"finish-args `{arg}` has no reason comment above it")
                prev_comment = False
    for a in args:
        if a in FORBIDDEN_ARGS:
            r.err(manifest, f"finish-args `{a}` is forbidden (design D5)")
        elif a not in FINISH_ARGS and not a.startswith("--env=KINETREN_FFMPEG_DIR="):
            r.err(manifest, f"finish-args `{a}` is not one of design D5")
    for a in FINISH_ARGS:
        if a not in args:
            r.err(manifest, f"finish-args lack `{a}`")
    if sum(a.startswith("--env=") for a in args) > 1:
        r.err(manifest, "at most one `--env=KINETREN_FFMPEG_DIR=…`")
    # invariant 10: nothing ships FFmpeg
    if re.search(r"^\s*-?\s*name:\s*\S*(ffmpeg|libav)", code, re.M | re.I) or re.search(
        r"^\s*(url|path):\s*\S*(ffmpeg|libav)", code, re.M | re.I
    ):
        r.err(manifest, "a module ships FFmpeg (invariant 10: the runtime's is loaded at run time)")
    for key in ["KT_VERSION_FULL", "KT_VERSION_SHORT"]:
        if not re.search(rf"^\s+{key}:\s*kt\d\d\.\d\d", text, re.M):
            r.err(manifest, f"the version environment `{key}` is missing (the build would say `nogit`)")
    if "KINETREN_POSTHOG_KEY" not in text or "src/packaging/posthog-key" not in text:
        r.err(manifest, "the telemetry key is not taken from src/packaging/posthog-key")
    if "ldd /app/bin/kinetren | grep -q libav" not in text:
        r.err(manifest, "the post-install `ldd` check of invariant 10 is missing")
    if "cargo-sources.json" not in text or "--offline" not in text:
        r.err(manifest, "the build must be offline over cargo-sources.json")


def check_metainfo(r, app_id):
    """The listing is complete and the guide names its commands (change flatpak-flathub, t969)."""
    meta = f"src/packaging/{app_id}.metainfo.xml"
    text = r.read(meta)
    if text is None:
        return
    if not re.search(r"<summary>[^<]+</summary>", text) or not re.search(r"<description>\s*<p>", text):
        r.err(meta, "the English summary and description are required")
    for lang in METAINFO_LANGS:
        if not re.search(rf'<summary xml:lang="{lang}">[^<]+</summary>', text):
            r.err(meta, f"the {lang} summary is missing")
        if not re.search(rf'<p xml:lang="{lang}">', text):
            r.err(meta, f"the {lang} description is missing")
    title = (r.read(LICENSE) or "").splitlines()[:1]
    title = title[0].strip() if title else ""
    lic = re.search(r"<project_license>([^<]+)</project_license>", text)
    if not lic or not lic.group(1).startswith("LicenseRef-proprietary=") or not lic.group(1).endswith("/LICENSE"):
        r.err(meta, "`<project_license>` must be LicenseRef-proprietary= the LICENSE file")
    if title and title not in text:
        r.err(meta, f"the description does not name the licence `{title}` (LICENSE)")
    shots = re.findall(r"<image>([^<]+)</image>", text)
    if len(shots) < 3:
        r.err(meta, f"at least three screenshots are required, there are {len(shots)}")
    for u in shots:
        if not u.startswith("https://") or not re.search(r"/v\d\d\.\d\d\.\d\d(\.\d+)?/", u):
            r.err(meta, f"the screenshot `{u}` is not an HTTPS URL of a release tag")
    rel = re.search(r'<release version="([^"]+)"', text)
    if not rel or not re.fullmatch(r"\d\d\.\d\d\.\d\d(\.\d+)?", rel.group(1)):
        got = rel.group(1) if rel else "(none)"
        r.err(meta, f"the newest <release> version `{got}` is not of the release tag form YY.MM.DD")
    if 'content_rating type="oars-1.1"' not in text or "social-info" not in text:
        r.err(meta, "the OARS rating must declare the anonymous usage counter (social-info)")
    if not re.search(rf'<url type="help">[^<]*{re.escape(FLATPAK_GUIDE)}</url>', text):
        r.err(meta, f"the listing does not link the GPU guide {FLATPAK_GUIDE}")
    guide = r.read(FLATPAK_GUIDE)
    if guide is not None:
        for cmd in [
            f"flatpak run --command=kt-cli {app_id} ffmpeg --probe-encoders",
            f"flatpak override --user --env=LIBVA_DRIVER_NAME=",
            f"flatpak override --user --device=all {app_id}",
            f"flatpak override --user --reset {app_id}",
        ]:
            if cmd not in guide:
                r.err(FLATPAK_GUIDE, f"the guide lacks `{cmd}`")


FLATPAK_BUILD = "src/scripts/flatpak-build.sh"
COMPOSE_CHECK = "src/scripts/appstream-compose-check.sh"
# Flathub's screenshot mirror, named once in each of the two scripts (ci-flatpak-screenshots, t1410)
MEDIA_LINE = "MEDIA_URL=https://dl.flathub.org/media\n"
FLATPAK_PPA = "ppa:flatpak/stable"


def check_flatpak_ci(r):
    """The Flatpak job and the release bundle (change flatpak-flathub, t971): the CI job `flatpak`
    builds, lints, validates the metainfo and checks the sandbox, uploads nothing; the release
    attaches the bundle and its .sha256; `make flatpak` runs the same script."""
    ci = r.read(CI) or ""
    job = re.search(r"^  flatpak:\s*\n((?:    .*\n|\s*\n)*)", ci, re.M)
    if not job:
        r.err(CI, "no `flatpak` job")
    else:
        body = job.group(1)
        if "src/scripts/flatpak-build.sh" not in body:
            r.err(CI, "the flatpak job must run src/scripts/flatpak-build.sh")
        if "upload-artifact" in body or "gh release" in body:
            r.err(CI, "the flatpak job uploads nothing")
    if not (re.search(r"^on:\s*\n\s+push:", ci, re.M) and "pull_request:" in ci):
        r.err(CI, "CI must run on push and pull_request")
    build = r.read(FLATPAK_BUILD) or ""
    for piece, what in [
        ("flatpak-builder --user --install-deps-from=flathub", "the build"),
        ("flatpak-builder-lint org.flatpak.Builder manifest", "the linter on the manifest"),
        ("flatpak-builder-lint org.flatpak.Builder repo", "the linter on the repository"),
        ("appstreamcli validate", "the metainfo validation"),
        ("src/scripts/flatpak-check.sh", "the sandbox check"),
    ]:
        if piece not in build:
            r.err(FLATPAK_BUILD, f"{what} is missing (`{piece}`)")
    # the metadata compose runs in seconds BEFORE the ten-minute build (ci-red-again, t1380): CI of
    # 9e1f1a45 learnt of a host without the SVG loader only after the build
    pre, full = build.find(f"{COMPOSE_CHECK}\n"), build.find("flatpak-builder --user")
    if pre < 0 or (full >= 0 and pre > full):
        r.err(FLATPAK_BUILD, f"the compose pre-flight `{COMPOSE_CHECK}` must run before flatpak-builder")
    compose = r.read(COMPOSE_CHECK)  # "missing" when it is gone
    # the screenshots are mirrored to Flathub's media URL and committed as `screenshots/<arch>`, or
    # flatpak-builder-lint refuses the repository after the whole build; the pre-flight composes
    # them the same way, so a missing WebP loader fails in seconds (change ci-flatpak-screenshots,
    # t1410). flatpak-builder 1.4.6+ has the URL policy; Ubuntu 24.04 ships 1.4.2.
    for text, rel, pieces in [
        (build, FLATPAK_BUILD, [MEDIA_LINE, '--mirror-screenshots-url="$MEDIA_URL"', "--compose-url-policy=full"]),
        (compose or "", COMPOSE_CHECK, [MEDIA_LINE, '--media-baseurl="$MEDIA_URL"', "--no-partial-urls"]),
    ]:
        if compose is None and rel == COMPOSE_CHECK:
            continue
        for piece in pieces:
            if piece not in text:
                r.err(rel, f"the screenshots must be mirrored as Flathub's linter wants (`{piece.strip()}`)")
    for rel in [CI, RELEASE]:
        text = r.read(rel) or ""
        install = next((m.start() for m in re.finditer(r"apt-get install[^\n]*flatpak-builder", text)), -1)
        ppa = text.find(f"add-apt-repository -y {FLATPAK_PPA}")
        if install >= 0 and (ppa < 0 or ppa > install):
            r.err(rel, f"flatpak-builder comes from `{FLATPAK_PPA}`, added before its install: Ubuntu's "
                  "1.4.2 cannot mirror the screenshots with full URLs (--compose-url-policy, 1.4.6)")
    rel = r.read(RELEASE) or ""
    if "flatpak-build.sh --bundle" not in rel or ".flatpak.sha256" not in rel or "linux-x86_64.flatpak " not in rel:
        r.err(RELEASE, "the release must build and attach kinetren-<version>-linux-x86_64.flatpak and its .sha256")
    mk = r.read(MAKEFILE) or ""
    if not re.search(r"^flatpak:.*\n\t.*flatpak-build\.sh", mk, re.M):
        r.err(MAKEFILE, "target `flatpak` must run flatpak-build.sh")


# A package installed with `--no-install-recommends` loses its Recommends; where a check needs
# one of them, it is named on the same line (change ci-green-again, t1060). Each row is a CI
# failure of 94e36e9e: flatpak-builder strips with `eu-strip` (elfutils), and xdg-mime without a
# desktop answers through `mimetype` (libfile-mimeinfo-perl) — without it libmagic's `file`
# called our project JSON, or nothing answered at all (t935). CI of 9e1f1a45 added two (change
# ci-red-again, t1380): flatpak-builder's `appstreamcli compose` reads the SVG icon through
# gdk-pixbuf, whose SVG loader is librsvg2-common (a Recommends of librsvg2-2), and t935 asks GIO,
# because perl's `mimetype` takes the first of two equal-weight globs without reading the file.
# CI of 21505ad2 added one more (change ci-flatpak-screenshots, t1410): compose reads the WebP
# screenshots through gdk-pixbuf too, whose WebP loader is a package of its own that nothing pulls;
# without it compose dropped all four and Flathub's linter found none.
RECOMMENDS_NEEDED = [
    ("flatpak-builder", "elfutils", "flatpak-builder strips with eu-strip"),
    ("flatpak-builder", "librsvg2-common", "appstreamcli compose reads the SVG icon through gdk-pixbuf's SVG loader"),
    ("flatpak-builder", "webp-pixbuf-loader", "appstreamcli compose reads the WebP screenshots through gdk-pixbuf's WebP loader"),
    ("xdg-utils", "libfile-mimeinfo-perl", "xdg-mime without a desktop asks `mimetype` (t935)"),
    ("shared-mime-info", "libglib2.0-bin", "t935 asks `gio`, as a file manager does"),
]


def apt_installs(text):
    """Every `apt-get install` command of a workflow or a Dockerfile, backslash continuations
    joined and cut at the next `&&`, as a list of words."""
    joined = re.sub(r"\\[ \t]*\n", " ", text)
    out = []
    for m in re.finditer(r"apt-get install([^\n]*)", joined):
        out.append(m.group(1).split("&&")[0].split())
    return out


def check_recommends(r):
    """A package installed without its Recommends names the one a check needs (t1060)."""
    for rel in [CI, RELEASE] + dockerfiles(r.root):
        text = r.read(rel)
        if text is None:
            continue
        for words in apt_installs(text):
            if "--no-install-recommends" not in words:
                continue
            for pkg, need, why in RECOMMENDS_NEEDED:
                if pkg in words and need not in words:
                    r.err(rel, f"`{pkg}` without recommends must install `{need}` too: {why}")


REGISTRY_SCRIPT = "src/scripts/cargo-registry.sh"


def check_registry(r):
    """Every script that mounts the crates.io registry into a container takes it from
    cargo-registry.sh, which hands a fresh volume to the user (t1064): a root-owned volume killed
    the ffmpeg9 CI job of 94e36e9e, whose runner has no ~/.cargo/registry."""
    helper = r.read(REGISTRY_SCRIPT)
    if helper is None:
        r.err(REGISTRY_SCRIPT, "missing: the one body that picks the registry a container mounts")
    elif not re.search(r"-u 0 .*\n?.*chown", helper):
        r.err(REGISTRY_SCRIPT, "a fresh volume must be handed to the user (`docker run -u 0 … chown`)")
    scripts = os.path.join(r.root, "src/scripts")
    for f in sorted(os.listdir(scripts)):
        rel = f"src/scripts/{f}"
        if not f.endswith(".sh") or rel == REGISTRY_SCRIPT:
            continue
        text = r.read(rel) or ""
        if ":/usr/local/cargo/registry" in text and 'REGISTRY="$(scripts/cargo-registry.sh' not in text:
            r.err(rel, "mounts the cargo registry without scripts/cargo-registry.sh (a root-owned volume)")


def check_cargo_sources(r):
    """The offline crate sources follow the lock file (change flatpak-flathub, t968)."""
    import subprocess
    out = subprocess.run(
        [sys.executable, os.path.join(r.root, CARGO_SOURCES), "--check",
         "--lock", os.path.join(r.root, "src/Cargo.lock"),
         "--out", os.path.join(r.root, "src/packaging/flatpak/cargo-sources.json")],
        capture_output=True, text=True,
    )
    if out.returncode != 0:
        for line in (out.stderr or out.stdout).strip().splitlines():
            r.err("src/packaging/flatpak/cargo-sources.json", line)


def check_mime(r):
    """The MIME file names our files and only ours (change i18n-gaps, D2): `*.kt` is shared with
    Kotlin's, so the project is `*.ktren` and `*.kt` is never ours; `*.ktproj` is the older
    format's own type; the desktop entry opens exactly our three types."""
    mime = r.read(MIME)
    if mime is None:
        return
    blocks = {}
    for b in mime.split("<mime-type ")[1:]:
        m = re.match(r'type="([^"]+)"', b)
        if m:
            blocks[m.group(1)] = b.split("</mime-type>")[0]
    proj = blocks.get("application/x-kinetren-project", "")
    if '<glob pattern="*.ktren"/>' not in proj:
        r.err(MIME, "the project type must glob `*.ktren`")
    if '<glob pattern="*.kt"/>' in mime:
        r.err(MIME, "our package must not claim `*.kt`: it is Kotlin's glob (project-extension-ktren D4)")
    if not re.search(r'<match type="string" value="&quot;kinetren&quot;" offset="0:\d+"/>', proj):
        r.err(MIME, "the project type needs the magic rule on its root marker \"kinetren\" (a renamed project)")
    for ty, b in blocks.items():
        if '<glob pattern="*.ktproj"/>' in b and ty != "application/x-kinotrain-legacy-project":
            r.err(MIME, f"`*.ktproj` belongs to the legacy type only, not {ty}")
    legacy = blocks.get("application/x-kinotrain-legacy-project", "")
    if '<glob pattern="*.ktproj"/>' not in legacy or "Kinotrain" not in legacy:
        r.err(MIME, "the legacy type must glob `*.ktproj` and name the old program (Kinotrain)")
    if '<glob pattern="*.otio"/>' not in blocks.get("application/x-opentimelineio", ""):
        r.err(MIME, "the OpenTimelineIO type must glob `*.otio`")
    de = r.read(DESKTOP)
    if de is not None:
        m = re.search(r"^MimeType=(.*)$", de, re.M)
        listed = [t for t in (m.group(1) if m else "").split(";") if t]
        if sorted(listed) != sorted(MIME_TYPES):
            r.err(DESKTOP, f"`MimeType=` must list exactly {';'.join(MIME_TYPES)}; it lists {listed}")


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--check", action="store_true", required=True)
    here = os.path.dirname(os.path.abspath(__file__))
    ap.add_argument("--root", default=os.path.normpath(os.path.join(here, "..", "..")))
    args = ap.parse_args()
    r = Report(args.root)
    global DESKTOP, MIME
    app_id = read_app_id(r) or "kinetren"
    DESKTOP = f"src/packaging/{app_id}.desktop"
    MIME = f"src/packaging/{app_id}.xml"
    pinned = check_container(r)
    check_make(r)
    check_ci(r, pinned)
    check_ci_caches(r)
    check_test_order(r)
    check_release(r)
    check_windows(r)
    check_ffmpeg_test(r)
    check_windows_picture(r)
    check_windows_test_wer(r)
    check_readme(r)
    check_binary_name(r)
    check_mime(r)
    check_app_id(r, app_id)
    check_flatpak(r, app_id)
    check_metainfo(r, app_id)
    check_flatpak_ci(r)
    check_recommends(r)
    check_registry(r)
    check_cargo_sources(r)
    if r.errors:
        for e in r.errors:
            print(e, file=sys.stderr)
        print(f"dist-check: {len(r.errors)} violation(s)", file=sys.stderr)
        return 1
    print("dist-check: container, make, workflows, README and binary name agree")
    return 0


if __name__ == "__main__":
    sys.exit(main())
