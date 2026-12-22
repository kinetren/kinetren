# Tasks: arm-build

> Revision 3 (2026-12-21, on orch): the design read again after the audit's list D; the instrument of the measurement is
> of this change now (tasks 0.4–0.6), and what the apply builds stays in section 1 — each by the orchestrator's word
> after the owner's word about the runner. Q1 decided (D5: Linux aarch64 first). Tests of the apply: t3980–t3982.

## 0. Design and the instrument

- [x] 0.1 note F-EXT-007
- [x] 0.2 proposal (the owner's two items and this design's reading), design (D1–D4), delta `distribution`; `openspec validate arm-build --strict`
- [x] 0.3 the owner's answer folded in (D5: Linux aarch64 first)
- [x] 0.4 the design's revision 3 on orch: the pointers to the archived determinism-relaxed, the measurement's table in D2, nextest and the GPU doors in D3, the Flatpak manifest
- [x] 0.5 the instrument of the measurement: `src/packaging/Dockerfile.aarch64` (the base and the toolchain of the build container; the cross compiler, the arm64 libc, the target, nextest, qemu-user), `src/scripts/aarch64-test.sh` (through `heavy.sh`, `CMAX`, `CARGO_INCREMENTAL=0`, exit 75 as "not run", its own target behind a door with the size named), the script in t3686's two lists with its variables named, the distribution guard's rule for the one instrument and its cases
- [x] 0.6 the measurement under the lock on the instrument's tree: D2's second row, with the tree's sha (2026-12-22, on `fc6f6be5`: 10 of 495 audio cases moved, all fourteen tests ended in 83 s under qemu; judged 13 of 14 — row 1214; no frame line under qemu, so frames are not measured)
- [x] 0.7 the instrument run on every path before its report (2026-12-22): on stand-ins for docker and `heavy.sh` (the door's refusal, `--check` well and failed, the measurement, `--judge`, the watcher's stop — two processes while a container runs, none after each exit), then `--check` for real (`Finished` in 1 min 35 s; its one warning is row 1215). Two defects of the instrument cured in the same commit: the check branch left its watcher behind on a failure; the summary's lines of LU, a band and RMS printed the max column

## 1. Build and CI — the apply

- [ ] 1.1 the aarch64 Dockerfile stage (an arm64 base by a manifest-list digest or a second `ARG`), `release-build.sh --target linux-aarch64`, the checks
- [ ] 1.2 the ARM CI job (`ubuntu-24.04-arm`: nextest, `KT_REQUIRE_GPU=1`, the adapter's name in its first lines); the stored references within the classes; t3980. The measurements under qemu — 2026-12-01 on orch `273c2ded` and the one of task 0.6 — are the design's D2 table; they are current numbers only for the trees they name. Row 1215 (`WarpSinc.avx` never read on aarch64) is cured here, before the job refuses warnings
- [ ] 1.3 the tarball test with the system FFmpeg; t3981; the crash report; t3982
- [ ] 1.4 the release artifact; the Flatpak: the manifest `src/packaging/flatpak/com.kinetren.Kinetren.yml` names no architecture today — read which arches Flathub builds from it and name aarch64 there if the builder needs it (the shape's guards t966–t968)

## 2. Close

- [ ] 2.1 What's new; F-EXT-007 verdict; registry M4 moved
- [ ] 2.2 `src/scripts/finish.sh` (orchestrator), version in the report
