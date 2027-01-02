# The audit of the 54 active changes and the 22 main specs — orch `967d1ff9`, 2026-12-20

Reviewer: spec. Ordered by the orchestrator on the owner's word of kkt-26.12.20 M8 (z4: "we seem to have many unarchived specs, and probably even
unmerged ones — we must archive and merge them carefully, and some may already be outdated. there are other specs we have, they too must be thought about").
By reading only: no build, no test, nothing archived, nothing under `openspec/` touched, no row or test number taken. Everything was read from an
export of orch `967d1ff9` (orch moved to `52f000a2` at 19:46: seven files under `docs/`, no change to this reading) and from git. The scripts'
outputs stay in the scratch folder `/tmp/spec-r62-audit-iaqNIk/`, left as it stands.

**The four lists:** A — archive now, **4** · B — in work, **48** (6 one run from their archive, 5 built in part, 37 designed with nothing built) ·
C — obsolete or superseded, **2** (none of the 54 is obsolete as a whole) · D — built and not in master, **7 items**. The build queue's truth
table is right in 52 of 54; the two differences are in section 0, item 6.

## 0. What the lists rest on

1. **Master holds everything the 54 built.** master `ddbc7f7f` (stage 29) is orch `9da30ca6` under `src`, `scripts` and `.github` with no line of
   difference; orch's two commits after it are documents. 46 changes name commit shas in their own documents: every one is in master and in orch.
   The eight that name none are geometry-curves, ui-disk-calls, datamosh-hand-keyframes, speed-ramp-presets, title-motion-slots, told-before-render,
   transitions-w5 and voice-presets — the first two are held by their tests (section 1), the other six built nothing.
2. **15 changes are built in part or whole; 39 have no line built.** Each of the 15 has a witness test in master's tree (section 1). In each of the
   39 every tick stands in section "0" of its `tasks.md` — the proposal, the design, the owner's answers — and the test numbers their tasks reserve
   are in no tree.
3. **Deltas, by script, as at an archive.** 128 delta files carry `ADDED` requirements, none deployed (as it must be before an archive). 12
   `MODIFIED` requirements in 10 delta files: nine differ from main's text by the change's own edit; three sit under a `RENAMED` heading in two
   files (disk-cache-during-play → `video-plan`; fractional-frame-rate → `time-model`), which is the right form. Two `REMOVED` pending
   (memory-breakdown → `ui-timeline`; track-stream-stage → `ui-reach`). Eight capabilities have no main spec yet — edit-versions,
   material-analysis, scopes, simulation, speech, subtitles, tracking, transcript — over seven changes.
4. **No requirement's title is touched by two active changes** (by script). The deltas are disjoint by text; where changes meet, they meet in code
   and in order (section 5).
5. **Tasks' counts** are the orchestrator's, confirmed from each `tasks.md`; every change's folder as it stands on orch is in master.
6. **Where this reading differs from the build queue** (its truth table of orch `2379eed1`).
   - The queue's order row 5 has `geometry-curves` 2.3 "two tests" to build, and says two designed changes wait on exactly that task
     (`point-tracker` 1.2 and `edit-analysis` 4.1). **2.3 is built**: `13e39a46` of 11-25, in master since stage 25, t3273
     (`src/libs/kt-model/tests/links.rs:679`) and t3274 (`src/libs/kt-engine/tests/gen_event.rs:316`) in the tree, row 838 naming both. So
     geometry-curves is one tick from its archive, and point-tracker 1.2 and edit-analysis 4.1 wait on nothing.
   - `wand-follow` is 9/10, not 7/10: 2.4 and 3.3 were built in stage 29.

## 1. The 15 built changes — in master, by what

| Change (what is built) | In master since | By what | Witness test in master's tree |
|---|---|---|---|
| loop-play-latency-hold (1.1–4.1) | before stage 25 | its 4.1's record, `8ced70e8` | t901 |
| geometry-curves (1.1–2.3; 2.3 unticked) | stage 25 | `13e39a46` (11-25) | t3273, t3274 |
| ui-disk-calls (1–3) | stage 25 | `ecdf3037`, `dae01966` (11-25) | t3735 |
| hdr-sources-to-sdr (stages 1–4, the 8-bit path) | stage 25 | `b714b7a2` | t3801 |
| deadline-thread-priority (sections 1–2) | stage 26 | `3be73279` (11-30) | t4176 |
| save-frame (1.1–3.1, 2b, 4.1) | stage 27 | `4eea2909` | t4350 |
| space-hold-steady (1–3.1) | stage 27 | `6e2889a1` | t4455 |
| track-stage-preroll (0–2.5) | stage 27 | `972919ef` (12-07) | t3361 |
| disk-cache-during-play (0–4, 5.2, 5.3) | stage 27 | `a28d1225` (12-07) | t4526 |
| partial-repaint (1–4) | stage 28 | `f3a90707` | t4482 |
| cached-final-render (0–2.2; 3.1 built 12-09, unticked) | stage 28 | `c67921a3` (12-09) | t3329 |
| program-loudness-levels (0.1–4.3, 5.4a) | stage 28 | `a349a310` (12-09) | t4506 |
| flatpak-flathub (0–3.2, 4.2, 5.1; 2.2, 2.5, 3.3, 3.4 built, unticked) | stage 28 | no merge names it; its manifest, `flatpak-check.sh`, the CI job (`ci.yml:130`) are in the tree | t971 (`kt-cli/tests/dist_guard.rs:1053`) |
| wand-follow (S1–S4, 2.4, 3.0–3.3) | stages 28 and 29 | `a0488359` | t4621 |
| windows-picture-icd-registry (1.1–3.2, 5.1–5.3) | stage 29 | `82ed7832` | t4645 |

## 2. A. Archive now — 4

**Taken 2026-12-21 — the first two, by the orchestrator (`b593cb80`, merge-ok in `docs/reviews/archive-a.md`): geometry-curves and ui-disk-calls
are under `openspec/changes/archive/2026-12-21-`, their seven requirements in the main specs word for word. Two of the four are left:
loop-play-latency-hold and windows-picture-icd-registry.**

| Change | What to do before `openspec archive` | The delta's state |
|---|---|---|
| **geometry-curves** | Tick 2.3 by `13e39a46` and row 838. 3.1 is the archive itself. The dry run in a `mktemp -d` copy; nothing else is open. | 4 `ADDED` pending (`automation` ×3, `video-plan` ×1), nothing deployed; no `MODIFIED` — nothing to re-sync. |
| **ui-disk-calls** | Tick 4 by the finish runs: stage 29's run on `2d65d36f` took the live scenarios 150 of 150, the eleven scenarios the task names are on disk, and the live-coverage guard reads the specs against them (rc 0 on this export). **Do not merge the archive commit `41fe05b2` on `archive-disk-chroma`** (11-30): main's text moved after it — archive afresh. | 3 `ADDED` pending (`distribution`, `durability`, `generators`). |
| **loop-play-latency-hold** | Its three open tasks are the owner's: 1.3 (a probe on wine on a machine with a sound device) and 3.5 (his repeat of item 1) — owner-check C17 already asks the repeat; add 1.3's probe to C17's text and archive; 4.2 (the "why" into `openspec/specs/transport/design.md`) is done at the archive, with the wine numbers if he ran the probe and without them if not. Row 16 stays open until his answer. **A question for the owner — section 7.** | `transport`: 1 `MODIFIED`, differs by additions only (main's lines all kept, 53 added; main 287 words, the delta 1402): safe to deploy by text. The delta is seven weeks older than the code: before deploying, read its added lines against the transport requirements of stages 14–16 (`loop-keeps-its-lap`, `loop-laps-regression`). |
| **windows-picture-icd-registry** | Tick 4.3 by stage 29's finish run and the Windows job whole on the final tree (2840 of 2840). 3.3, 4.1 and 4.2 wait for the CI's first green run of master `ddbc7f7f`: `origin/master` is `ddbc7f7f` on this machine, so the push was made; the run's result was not read here (no `gh`). On the green: the run's number and lines into row 855, row 103 closed, `continue-on-error` out, the archive. On a red: the design's Migration Plan names which of the three unknowns it was. | 2 `ADDED` pending (`distribution`). |

Not in A, although nothing of theirs is to build: save-frame, space-hold-steady, partial-repaint and track-stage-preroll — each holds one
measurement that no run has made yet (B1).

## 3. B. In work — 48

Every change has its row in the build queue's truth table; the order's rows are named where they exist.

### B1. One run from the archive — 6 (the queue's order row 4, "the measurement batch")

| Change | Open tasks | What pays them |
|---|---|---|
| disk-cache-during-play | 5.1 — 2.3 again with the cost apart from the gain | a machine with a card: the owner's C24. First try (12-07) met a loaded machine — found-defects 1165. Delta: `video-plan` 1 `RENAMED` + `MODIFIED`, `audio-render` 1 `ADDED`. |
| save-frame | 3.2 — idle on a project with heavy effects; 3.3 — a tick by the finish runs of stages 27–29 | one live `idle`. Delta: 6 `ADDED` pending. |
| space-hold-steady | 3.2 — live `idle` unchanged; 3.3 — a tick by the same runs | one live `idle`. Delta: 1 `ADDED` (`transport`). |
| partial-repaint | 5.1, 5.2, 5.3 — measurements and row 847's part 7; 5.4 — a tick by the same runs; 5.5 — OPEN, "a change of its own" by its own words | live `idle` with the damage area printed and a `KT_FULL_PAINT=1` run before it; t4489, which 5.1 names, is in no tree. Before the archive: 5.5 out to a found-defects row or a new change. Delta: 1 `ADDED` (`ui-timeline`). |
| track-stage-preroll | 3.1 — the pre-roll's cost by `kt-cli probe --time` on a release build; 3.2 — the idle check on the heavy showcase; 2.6 and 3.3 — ticks (2.6's list ran green in every whole-crate run of the finish; the What's new line is at `docs/guide/whats-new.md:68`) | a run on the release build (`kt26.12.20-ddbc7f7f`). Delta: `audio-render` 1 `ADDED`, 1 `MODIFIED` — the change's own edit, carrying t2373 → t3365; it cures the stale name in main at the archive. |
| wand-follow | 3.2 — the live half: live `idle` with three wands and D9.4's numbers; the harness's half is built (t4626, `wand-follow-s4`) | one live run (order row 1). Delta: 2 `ADDED` (`video-fx`). |

### B2. Built in part, a build left — 5

| Change | Built | Left, and its size | Needs first | Queue |
|---|---|---|---|---|
| cached-final-render | 1.1–2.2, 3.1 (`c67921a3`; t3329 is in the tree, t3328 — which 3.1 also names — is not: read at the tick) | **Tick 3.1.** Build 2.3 (`Tenant::Render`, `renders/`), 3.2 (the spans in the export), 4.1–4.3 (the section in the window, `kt-cli export --cached`, What's new), 5.1 (the draft mode): about five sessions. A person sees nothing of what is built until 4.1. | 2.3 waits for cache-blob-store 2.2–2.4 (`cache_folder.rs`) | order row 6 |
| deadline-thread-priority | sections 1–2 | 3.1 (the panel's line, t4178) and 3.2 (the pass's processor wait) — two small builds; 3.3 (D8 on a bare-metal host) and 3.4 (idle) — measurements; 4.1–4.3 — the close (row 933, What's new, the owner's row C21) | a bare-metal host (steal under 2 %); the owner's C21 | truth table C |
| flatpak-flathub | stages 0–3: the manifest, `cargo-sources.json`, `flatpak-check.sh`, the CI job, t971 | **Ticks 2.2, 2.5, 3.3, 3.4** (the files are in the tree; the first CI run of master `0a17e0fc` built the sandbox and passed the check). Left: 2.3's record (measured by that run: FFmpeg 7 of runtime 25.08, libx264 + AAC), 2.4 (D4: the finish-args of Kdenlive and Shotcut; a project with media outside `$HOME`); 4.1 (GPU in the sandbox) and 5.2 (the Flathub PR) are the owner's — cut them to owner-check rows; 4.3, 4.4 — text and commits | the owner: his machines, the PR | truth table C |
| hdr-sources-to-sdr | stages 1–4, the 8-bit path | section 5, the 16-bit path, 5.1–5.6: six sessions; 5.5b vendors egui-wgpu | after track-stream-stage and scopes; the owner's C16 | truth table C |
| program-loudness-levels | 1.1–4.3, 5.4a (K4 and the removal half of K5) | 0.2 — a text: kkt-26.12.09's line 14 (D9's question) into `docs/user-feedback.md`; 5.1–5.5 — the auto-level switch of K5: two or three sessions | nothing | truth table C |

### B3. Designed, nothing built — 37

"Ready" is the proposal's own word; "needs first" is the build queue's column, read against the proposal; "★" is the owner's "build now" of
kkt-26.11.20. Size is the count of tasks.

| Change | Tasks | Ready | Needs first | The owner's word |
|---|---|---|---|---|
| multicam ★ | 2/12 | design r2, implementation-ready | nothing | A18 (Q28–Q30) |
| title-word-effects ★ | 3/9 | design r3, implementation-ready | nothing; not beside another MASKS change | B8 |
| download-library | 3/16 | design r3 (stages 1–4) | nothing; 4.3 with subtitles-and-text-editing, 5.2 with the wasm host | B3; Q4 (G12) |
| speech-voiceover | 2/28 | DESIGN ONLY, revised 11-30 | stage A nothing; stage B after download-library 2 and 4; 0.4 is answered (Q83–Q87) — a tick | G13, G15, G16, G19 |
| subtitles-and-text-editing ★14 | 2/15 | design r2 (stage A) | stage A nothing; stage B after download-library 2 and 4 | A11 |
| motion-driven-params | 2/12 | IMPLEMENTATION-READY r3 | nothing; fx-graph's, after testkit-export-engines and dot-memo-popups phase 2 | B7 |
| track-stream-stage | 3/16 | IMPLEMENTATION-READY r2 (1.0 was built by `track-graph-picture`) | 1.1 nothing; 1.2–5 after motion-driven-params 2; 6 after durable-history-and-mix (built) | A23 |
| wasm-plugin-host | 3/12 | IMPLEMENTATION-READY r2 | nothing; before openfx-host; 3.1 with download-library 5.2 | B11 |
| openfx-host | 3/15 | IMPLEMENTATION-READY r3 | after wasm-plugin-host; 3.3 a machine where the software stack can | D4 |
| simulated-elements | 3/23 | IMPLEMENTATION-READY r4 | after motion-driven-params | D3 |
| real-3d-groups | 3/13 | IMPLEMENTATION-READY r2 | nothing; not beside scopes (`engine.rs`) | B10 |
| scopes | 2/11 | design r2 | nothing; not beside real-3d-groups | A8 (Q6–Q7) |
| temporal-barrier-3dnr | 2/11 | design r2 | nothing for events; not beside track-stream-stage; a track's camera after it | A21 (Q36–Q37) |
| frame-format-variants | 3/15 | design r2 | nothing; before edit-versions (2.1 `Context`) | A17 (Q26–Q27) |
| edit-versions | 0/11 | design r2, rebuilt on his refusal of revision 1 | after frame-format-variants | G14 (Q88) |
| edit-analysis | 1/13 | design r2, by stages | 1.1–1.2 and 2.1 nothing; 4.1 — nothing any more (section 0, item 6); "speech" after pause-detection; stage B after download-library | — |
| pause-detection | 1/8 | design r2 | nothing | N4 |
| fx-preset-change | 2/7 | design r3 | nothing; before presets-everywhere | A4 |
| presets-everywhere | 3/11 | DESIGN ONLY | after fx-preset-change | E3, E4 (A2, A3) |
| fx-lens-and-camera | 2/14 | revision 2 | nothing: the three contracts are in | W1 of F-FX-007 |
| fx-looks-w2 | 0/9 | DESIGN ONLY | nothing; after fx-lens-and-camera in `fx-video-blur` | W2 |
| title-motion-slots | 0/4 | DESIGN ONLY | nothing; not beside timecode-is-text (`gen_ui.rs`) | W3 |
| speed-ramp-presets | 0/4 | DESIGN ONLY | nothing | W4 |
| transitions-w5 | 0/5 | DESIGN ONLY | nothing | W5 |
| fx-buffer-and-relief | 0/7 | DESIGN ONLY | nothing (its two needs are archived) | W6 |
| voice-presets | 0/4 | DESIGN ONLY | nothing; the preset file beside fx-preset-change and presets-everywhere as a text merge | W7 |
| geometry-fx-flex | 2/10 | design r2 | nothing | A24 (Q44–Q45) |
| pro-keyer | 2/10 | design r2 | nothing | A22 |
| timecode-is-text | 0/8 | DESIGN ONLY | nothing | his answer 5 (G3) |
| told-before-render | 0/4 | DESIGN ONLY | nothing; it extends `kt-model/src/lint.rs` | his answer 6 of 2026-11-07 (rows 76, 95) |
| auto-ducking-by-role | 3/15 | DESIGN ONLY, revision 4 | nothing | Q74 (E1, E2) |
| memory-breakdown | 2/11 | DESIGN ONLY r3, made implementation-ready | nothing | B12 |
| project-scale | 2/14 | DESIGN ONLY r2 | 1 nothing; released with fractional-frame-rate 4 | G3/G4 |
| fractional-frame-rate | 1/16 | DESIGN ONLY | 1 nothing; 2 in a quiet window between stages; 4 with project-scale 2 | G11 (Q81: "I am for breaking changes") |
| cache-blob-store | 1/11 | DESIGN | 1.1–1.2 nothing; 2.x after disk-cache-during-play's archive, on the bench's verdict; the owner: 0.2 `kt-cli cache-bench` | z3 (H10) |
| datamosh-hand-keyframes | 0/4 | DESIGN ONLY | his word; not beside track-stream-stage | K9, "for the future" |
| arm-build | 3/9 | DESIGN ONLY | an aarch64 runner; its branch holds a newer design (section 4, D2) | D5: Linux aarch64 first |

## 4. C. Obsolete or superseded — 2; and D. Not merged — 7 items

### C. By reading, none of the 54 is obsolete as a whole

Every design names the owner's word that asked for it (an A, B, D, E, G, H, K, N, Q row or a ★ of his registries), and I found no later word of
his that takes one back, in `docs/user-feedback.md`, the registries or `docs/owner-checks.md`. Closing a change is his word; nothing here is
proposed for closing. Two are superseded in part, and want a cut before their turn:

| Change | Why it is here | What to do | What to tell the owner |
|---|---|---|---|
| **point-tracker** | Its design (r3, 11-25) is behind the tree: 2.1's first half is built by wand-follow S1 — the luma pyramid and the ZNCC step in `kt-fx/track.rs` (the design said `kt_media::tracker`), wand-follow's task 1.1 says so in its own words; 3.2's `Mask.follow` stands as `Seed.follow` (wand-follow 2.1). 1.2 "after row 838's class" has waited on nothing since 11-25. | Revision 4 on top of the wand before its turn; not to close — A20 is his word. | "Point tracker (A20): the matcher and the following are already built in the magic wand; we will rewrite the design on top — I do not propose closing." |
| **cpu-second-executor** | 0/3; by its own task 1.3 it closes by a number: below the threshold of D3 it is "measured, dropped", archived with the flag alone; above — revision 2. Even the measurement needs a card. | One run on a card, the same sitting as C24; then revision 2 or the archive by the number. | "S6 (a second executor on the card): nothing is built; by its own design it is settled by one measurement on your card." |

Cut before the turn, but staying in B: partial-repaint 5.5 (a change of its own), flatpak-flathub 4.1 and 5.2 (owner-check rows).

### D. Built or written, and not in master

1. **`autosave-rest` `563d51fa`** (with `24157b69`, 12-01, 10:12 — ten files, 180 lines): the fix of found-defects 1110, the live `edit_drag`
   red on its first try because the edits' autosave, held by playback, came due right after the pause. `kt-time/src/rest.rs` ("a service with no
   thread of its own says a timed wake of designed work is due at `at`"), `app.rs`, idle tests t4410/t4411, `kt_live.py`, two spec deltas, the
   row. **In neither orch nor master; row 1110 is in no found-defects on orch; t4410 and t4411 are nowhere in the tree; no commit on master
   names it.** Whether the class is alive was not measured; a lesson of 2026-12-20 in the executors' notes says a dirty project still asks a
   frame every 30 s. What I would do: stand it on orch, ask whether `edit_drag`'s first try is still red (row 1179's rule: a first-try red is
   explained), and merge it with its row or drop it with a row saying why.
2. **`arm-build` `c7a0eeb6`** (12-01, three commits over orch): design revision 2 (the change's four files, +26/−19 against orch's folder), an
   aarch64-cross stage of `src/packaging/Dockerfile` (+22) and `src/scripts/aarch64-test.sh` (+27), the first measurement under qemu. The
   change's design on orch is a revision behind; the queue's row says "a first measurement" — it holds the newer design too.
3. **`dot-memo-popups` `adfa432e`** (12-17): a whole change — the propose and the design after the review — that exists on its branch alone.
   Two changes more than the 54. Waits for the orchestrator's word by design (order row 3).
4. **`windows-check-refuse-warnings` `99c2b2b1`** (12-20): the propose on its branch alone; waits for its apply after stage 29.
5. **`archive-disk-chroma` `41fe05b2`** (11-30): an archive of ui-disk-calls (and chroma-key-upgrade, archived since by another way) that was
   never merged. Drop it; ui-disk-calls is archived afresh (A).
6. **Six review files on other reviewers' branches, in neither orch nor master**: `cached-final-render-1-2.md`, `cached-final-render-2-1.md`
   (`claude/spec-engine-be18cf-r58`), `found-defects-946.md` (r60), `fx-outputs-dot-memo.md` (`claude/spec-features-dot-memo-r`),
   `loudness-k5.md` (`claude/spec-features-loudness-k5-r`), `stage28-reds-7.md` (r46). Merge or drop at the orchestrator's word.
7. **Four parked branches** whose content is in orch by other commits: `testkit-engine-as-product-fx-graph` (one commit, the parked t4644 —
   kept on purpose), `bg-during-play-wip` (one), `claude/features-slow-2b18bc` (three, an old queue document), `stage26-queue` (one).

## 5. Intersections — what to merge or to order

By delta text nothing is to merge: no requirement's title is touched twice. The three that matter are in code and in order:

1. **point-tracker ∩ wand-follow.** The wand took the tracker's matcher and built a follow of its own (`Seed.follow`); point-tracker's design
   says `kt_media::tracker` and `Mask.follow`. Nothing to merge; point-tracker is re-proposed on top of the wand (C).
2. **The caches.** cached-final-render 2.3 (`Tenant::Render`) and cache-blob-store 2.2–2.4 meet in `cache_folder.rs`; cache-blob-store's 2.x
   waits for the verdict of the bench that is disk-cache-during-play 5.1 (C24). And the person's half of cached-final-render is not built: an
   engine that copies whole matching GOPs is in master and reaches no window (4.1) and no command (4.2). One order: the bench (C24) →
   cached-final-render 3.2 and 4.1–4.3 → cache-blob-store → cached-final-render 2.3.
3. **fx-lens-and-camera ∩ fx-looks-w2** — and the other five waves of F-FX-007 (title-motion-slots, speed-ramp-presets, transitions-w5,
   fx-buffer-and-relief, voice-presets): one card, seven changes, by family; fx-lens-and-camera and fx-looks-w2 both write `fx-video-blur`, so
   they are a sequence (W1, then W2), not a merge. I would keep seven: each is one session's size, and the card's table names its wave per row.

Smaller, an order and not a merge:
- **The speech cluster** — speech-voiceover, subtitles-and-text-editing, pause-detection, edit-analysis: both large designs say "the new
  `kt-speech`"; the second to start re-reads its design against the first's crate. edit-analysis and pause-detection both add to
  `material-analysis`, a capability with no spec yet. download-library 2 and 4 is the door of both.
- **The project model** — frame-format-variants (`Project::in_format`) → edit-versions (2.1 `Context`) → save-frame's shown target (its 2.4:
  "the version and the frame format wait on `edit-versions`, `frame-format-variants`"); fractional-frame-rate and project-scale in a quiet
  window, one release (4). A version is a deliverable composition saved with the project (edit-versions D1): nothing doubles a saving path.
- **The plugin hosts** — wasm-plugin-host → openfx-host; download-library 5.2 with wasm 3.1.
- **fx-preset-change → presets-everywhere**; voice-presets shares the preset file as a text merge.
- **hdr-sources-to-sdr's section 5 after track-stream-stage and scopes** (it doubles what they write); **simulated-elements after
  motion-driven-params**; **real-3d-groups not beside scopes** (`engine.rs`).

## 6. The 22 main specs

| Spec | Requirements | Scenarios | `spec.md` last touched | Active changes over it (pending requirements) |
|---|---|---|---|---|
| ui-reach | 80 | 197 | 12-20 | 26 (32) |
| video-plan | 78 | 257 | 12-20 | 9 (9) |
| ui-timeline | 80 | 270 | 12-20 | 3 (3) |
| project-format | 41 | 93 | 12-17 | 17 (22) |
| video-fx | 46 | 158 | 12-17 | 11 (22) |
| export | 61 | 143 | 12-17 | 8 (16) |
| automation | 33 | 119 | 12-17 | 7 (11) |
| plugins | 34 | 84 | 12-17 | 6 (9) |
| generators | 19 | 79 | 12-17 | 6 (7) |
| media-index | 48 | 184 | 12-20 | 5 (10) |
| audio-render | 35 | 118 | 12-17 | 5 (10) |
| distribution | 29 | 56 | 12-17 | 4 (9) |
| compositions | 33 | 111 | 12-08 | 3 (4) |
| audio-fx | 31 | 95 | 12-17 | 3 (3) |
| transport | 36 | 102 | 12-09 | 3 (3) |
| telemetry | 50 | 94 | 12-17 | 2 (2) |
| durability | 35 | 117 | 12-17 | 2 (2) |
| morpher | 20 | 42 | 12-17 | none |
| ui-controls | 17 | 44 | 12-17 | none |
| time-model | 6 | 14 | 11-15 | 1 (2) |
| transitions | 15 | 34 | 11-15 | 1 (1) |
| showcase | 4 | 11 | 11-03 | none |
| **22** | **831** | **2422** | | |

The oldest designs: `transitions` (10-22), `ui-controls` (11-19), `morpher` (11-20), `time-model` (11-20), `generators` (11-22); `showcase` was
touched last on 11-03. The three with no change over them — morpher, ui-controls, showcase — and transitions and time-model are "the other
specs" of the owner's word by my reading: built and quiet.

**What asks for work in them:**
- **By word: nothing.** No "owed" in any `spec.md`; the six hits of "not verified" and "after the stage" in `video-fx` are the product's own
  words (`[NOT VERIFIED]` on a market side; "after the stage" — the stream stage), not marks of work.
- **By script: every requirement and scenario has a `TEST` line** (831 and 2422, none without). Of the names on those lines, 44 are no `fn` of the
  tree: 26 are live scenarios' numbers, which exist in the specs alone (the scenarios are on disk; `live-coverage.py --check` rc 0 on this
  export); the rest are parts of other tests' names or aliases the line itself names. Four names are stale, and no line says so:
  `audio-render/spec.md:567` names t2373 (rewritten as t3365; track-stage-preroll's delta carries the correction — deploys at its archive);
  `export/spec.md:404` names t318 and t452b, and `project-format/spec.md:426` names t787d — no function of the tree bears these three names,
  and none did in the history the branches hold (`git log -S`): three lines to fix at the next touch of those specs.
- **Main lags the product where a built change is not archived:** the 15 built changes hold 55 `ADDED` and 6 `MODIFIED` requirements that stand
  in master and are not in the main specs (for program-loudness-levels and flatpak-flathub the main text is the older one). Each archive in A
  and B1 shortens this.
- **Eight capabilities with no spec yet** (section 0, item 3): 33 requirements that will open eight specs at their changes' archives.
- **The registry** (`docs/features`, 265 cards: 85 done, 15 in-progress, 3 accepted, 43 researched, 107 candidate, 7 already-have, 5 rejected).
  By card id, no change — active or archived — names three candidates of priority A: **F-CLR-001** (lift/gamma/gain wheels), **F-CLR-002**
  (RGB/luma curves), **F-RES-009** ("it does not open my file"); nor one card in progress: **F-TXT-011** (audio-reactive generators). Thirteen
  statuses lag behind their changes (2 accepted and 11 in-progress whose changes are archived) — a count for the next cards pass, not for stage 30.
- `ui-controls/design.md` carries three open questions for the owner since its birth ("like Vegas" towards real VEGAS; the order of the tiles;
  whether the code should carry the language).

## 7. What I would offer the owner as stage 30 — by importance to a person

1. **What is built and he cannot see.** The four archives of A (text and ticks, no slot); then cached-final-render 3.2 and 4.1–4.3 — "a second
   render of a project copies what did not change" (his X1, U5; A16) is built to the engine and offered nowhere; program-loudness-levels 5.1–5.5,
   the auto-level switch (his K5).
2. **One sitting of measurements** — B1: six changes are one run from their archive, and C24 (his card) opens cache-blob-store as well.
3. **His stars not built:** title-word-effects (B8) and multicam (A18) need nothing; subtitles (★14) and speech wait only for download-library
   2 and 4. Beside them, what the stage already ordered: the device's recovery (his M8), windows-check-refuse-warnings, dot-memo-popups.

**Questions to show him (options, one recommendation):**
- **loop-play-latency-hold:** archive now, with the wine probe moved to owner-check C17 — or hold the change until he runs C17 on his machine?
  *Recommendation: archive now* — its build has been in every release since kt26.10.28, and row 16 and C17 keep his check honest either way.
- **Three cards of priority A with no change** (F-CLR-001, F-CLR-002, F-RES-009): open changes in stage 30–31, or leave them candidates?
  *Recommendation: F-RES-009 first* ("it does not open my file" is the first thing a person meets), the two colour cards after hdr's 16-bit path.
- **point-tracker:** re-propose on top of the wand (recommendation) — or, if the wand's follow already covers what he wanted of A20, close it.

## Not verified

- The CI's first run of master `ddbc7f7f` (no `gh` on this machine): windows-picture-icd-registry's A stands on a green that was not read.
- Whether the class of found-defects 1110 is alive in master (D1): a run would tell.
- Whether loop-play-latency-hold's added 53 lines still describe the clock after stages 14–16: a reading against the code at the archive, not
  made here.
- The 39 designs' "needs first" is the queue's column read against each proposal; no design was re-reviewed against today's code except
  point-tracker's two places.
