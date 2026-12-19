# Review: stage 28's documents before the owner — orch `8e1ebec0` (documents only) — 2026-12-17

Reviewer: spec. Scope: `docs/owner-checks.md` (C28, C29, C30), `docs/ktprompts/kkt-26.12.16-index.md` (M2),
`docs/orchestrator.md`'s paragraph (`58ab4a6f`), read with the master merge `0a17e0fc` and the third finish run's log.

**Verdict: merge-ok 8e1ebec0331776567b8eaeb26f7536d8c78381d1.** No wrong claim. Four lines for the checks — he reads them —
and one thing to know.

## Verified by reading

- master `0a17e0fc72f75be7a001bcaa5c4cb0ec767f7b3f`'s parents: `d83b48d6` (Stage 27) and orch `58ab4a6f`.
- The third finish run (`/tmp/kt-handover/finish-s28-final3.log`, 10:43:12–11:30:27, on `3e5c8f48`): the workshop
  `2831 tests run: 2831 passed, 21 skipped` (`:36`); `live scenarios: 149 of 149 green` (`:4079`); the FFmpeg 9 job — the
  pair in its first lines (`:4125-4126`), `Summary [ 247.426s] 1013 tests run: 1013 passed, 5 skipped` (`:5145`); the
  Windows job `2815 tests run: 2815 passed (5 leaky), 20 skipped` (`:8253`), t4507 in 1.068 s (`:6207`). The three lines
  with SIGSEGV in the log are the live scenarios of the crash reporter, which print the window's words (`:3166-3168`).
  `journalctl -k` since 10:43: no segfault.
- The packages, read in the main checkout's `src/target/dist-out/`: both are there, and each `sha256sum` equals its
  `.sha256` (`c24baaff…`, `1045b690…`); `LATEST` and `LATEST-windows` name `kt26.12.17-0a17e0fc` and the paths.
- The registry's M2 and the orchestrator's paragraph: their numbers are the logs'.
- C28's words against the English catalogue at master (`src/apps/kt-app/i18n/en.toml`) and What's new
  (`docs/guide/whats-new.md:6-52`): "Ripple after the edit" with F (`src/apps/kt-app/src/ripple_ui_tests.rs:176`),
  "Hold frame at playhead", "Synced", "As a picture", "Copy frame", "Persistent cache", "Magic wand", "Match the program"
  are the program's own; the six features' claims match their What's new lines. C28's parenthesis of 1187 is right as
  far as shown: all the CI's crashes were at closing, and none elsewhere is known.

## Four lines for the checks

1. **C28, "(View › Performance at rest)" — there is no such item.** The window is Performance (`en.toml:1228`) under
   View, and its line reads "Processor {n} %, at rest" (`:1284`). Write: (View › Performance: "Processor … %, at rest").
2. **C30's quotation of the README drops its parenthesis** — "(`mesa-vulkan-drivers` on Debian and Ubuntu)"
   (`README.md:160`) — with no mark. A quotation of his own file should be its text, or show the cut.
3. **C30 names "Ubuntu 22.04, Debian 12" and then speaks of 22.04's stack only.** Debian 12's pair — Mesa 22.3 / LLVM
   14 — was never run (row 1187, (1)). Say so, or the question reads as if Debian 12 were cleared.
4. **C29 asks whether the place should be "cleared with words that the device is gone"** and does not say that the
   Performance line already says "FX: no device" or "FX: GPU lost" (What's new, `docs/guide/whats-new.md:10`; t4615). He
   should know the words exist somewhere before he decides where they belong.

## One thing to know — not a wrong word

What's new has no line for the wand's follow ("Track its region", `en.toml:2301`) — the whole file has none — nor for
the graph outputs' hint ("it says when reading it runs the effect twice"). C28 is the only place the release tells him
of the follow. If that line is 2.4's to write, the release kt26.12.17 carries the feature in silence: say so, or the line
comes with the next packages.

## Re-check: fx-graph's `3c19cbf350828eb2fe79d332cbde74792fbd2dfe` — the What's new gap of the dot's word closed — 2026-12-20

**merge-ok 3c19cbf350828eb2fe79d332cbde74792fbd2dfe.** One line after the Camera ISP's (`docs/guide/whats-new.md:14`):
"**An output's dot says when reading it runs the effect twice.** In the effect graph, hover the dot of an output …:
where reading it runs this effect a second time beside the chain, the dot says so — the picture stays as it is, and
this effect costs twice."

- The words are the catalogue's: `out_extra_beside_hint = "{0}: drag a wire out of this output. Reading it runs this
  effect a second time beside the chain, so the picture stays as it is: this effect costs twice"`
  (`src/apps/kt-app/i18n/en.toml:2574`).
- The dot says it on hover: `hint_when(hover, resp, …)` with that key when `reads_beside` is true
  (`src/apps/kt-app/src/node_editor.rs:1600-1603`).
- A trial merge into orch `4688b013` is clean. The other gap of that reading — the wand's "Track its region" — waits
  for features-slow's own branch, as the orchestrator says.
