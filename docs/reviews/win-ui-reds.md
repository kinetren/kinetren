# Review: fx-outputs-dot-memo's answer to F1, and win-ui-reds (found-defects 947–949, 1188, 1189) — 6ab596b75b5304419bb2ea998e1e46f37e440b72 and 0deb0b2913af545b67e8620f63695562f2aaea57 (fx-graph)

Reviewer: spec. Scope: `git show 6ab596b7` (8 files, +281/−17) and `git diff 45b2590a..0deb0b29` (32 files,
+962/−68; the first is inside the second, and so is 661196dc, the dots themselves). Read only; nothing built or run.
The runs are fx-graph's and the orchestrator's (the host: 958 of 958 with a device, 956 of 958 with no video and no
sound device; wine on dc0cb916: 37 of 37). From exports, no checkout: `openspec validate --all --strict` on the
branch's `openspec/` is 91 of 91; a trial merge of the branch into orch in memory (`git merge-tree`) has one
conflict, in `docs/guide/whats-new.md`. Line numbers are the tip's.

**Verdict: merge-ok 6ab596b75b5304419bb2ea998e1e46f37e440b72.** F1 of `fx-outputs-dot-memo-a1prime.md` is closed:
the four sites make their words on the frame that shows them, and the class is walked and written (row 947, a design
section). No blocker; five advisories.

**Verdict: merge-ok 0deb0b2913af545b67e8620f63695562f2aaea57** — into orch now; for master once the Windows job
and the whole crate are green on the merged sha (the wine run is on dc0cb916; the code after it differs in comments
only). No blocker; ten advisories, the first one a decision to take before master.

## Part 1 — 6ab596b7

### What holds

- **The door.** `app::hint_when(out, r, text)` runs its closure where `hint_into` used to copy, and `hint_into` goes
  through it (`src/apps/kt-app/src/app.rs:11275-11289`): one place decides when a hint shows, the rule 33 branch (a
  disabled control under the pointer) is kept, and the shown text is written without a second copy.
- **The four sites.** The extra output dots make the dot's name and the text inside the closure
  (`node_editor.rs:1600-1603`), the input sockets theirs (`:1631-1632`), the source dot its (`source_ui.rs:152`). The
  curve key's hint stands under `if let Some(hp) = resp.hover_pos()` (`automation.rs:1219-1229`), and in egui 0.36.1
  `hover_pos()` answers `Some` only when `hovered()` (`egui-0.36.1/src/response.rs:572-582`, the registry's copy): the
  frames that show it are the same as before. The condition is `automation.rs:1213`.
- **The layout memo's key.** Compared where the kept layout holds it (`node_editor.rs:781-785`), built on a miss only
  (`:808`). `LaidKey` is `(Strip, Vec<(usize, usize)>, bool, Vec<bool>)` (`:402`): the old tuple compare and the new
  field compare are one relation (a `Vec` is equal when the lengths are and every pair is), so no layout is reused
  that the old code would have laid out again. The check collects nothing.
- **The walk is written** (row 947, `openspec/specs/ui-reach/design.md:800-846`) and says what I find: the seven bare
  `on_hover_text` are where the row puts them (`node_editor.rs:1299`, `:1441`; `fx_registry.rs:861`, `:873`;
  `morpher_editor.rs:138`; `ffmpeg_setup.rs:870`, `:894`); `hint_key` builds under `hovered()`
  (`app.rs:3634-3639`); the four direct `hover_hint = Some(tf!(..))` stand inside a gesture (`source_ui.rs:395`,
  `:402`; `stretch_ui.rs:88`; `app.rs:3636`); `formula_field`'s two callers give `tr(..)` (`automation.rs:2132`,
  `:2163`); `Row::hint` and `HeadSlot::hint` are `&str` fields (`widgets.rs:1382`, `:2243`), and no `hint:` I grepped
  is given a made text (not read one by one).
- **t4613 is red on the old code** by its own rule: `&crate::tf!(..)` and `&format!(..)` contain what the reader
  looks for, and the dot's `&text` is bound to a `tf!` two lines above.
- **661196dc** was spec-features' (its subject answers A1/A2). I read its memo check with 0a27e0d0 and its words
  here: the one changed catalog line is in all five catalogs.

### (d) The reader's rule and its floor

- **The count is true.** I ran the reader's own logic over the tree of 6ab596b7 (a scratch script, nothing of the
  product): 66 calls read, and 67 occurrences of `hint_into(` in the interface's sources before the comment stripper,
  one of them the definition. So the stripper cuts none today, and "the other 66" in the row is exact.
- **The floor does not rot by itself and says little.** 66 against 60: a cut of six calls or fewer is green (one
  function's worth; no whole file of today's is that small). It is lowered by hand only, but every call added widens
  the gap. (A1.)
- **The rule is exact for the shapes it names** — an inline `tf!`, `format!`, `to_string`, `to_owned`, `clone`,
  `String::`, and a variable bound straight to one of them — and stricter than the property: it flags
  `if resp.hovered() { let text = tf!(..); hint_into(h, r, &text) }`, the form my F1 suggested, with the message "made
  on every frame, hovered or not", which is false for it. The reader asks for the door, not for the property; its doc
  comment should say so. (A1.)
- **Three blind sides, one of them occupied today.** A text that a function returns as a `String` passes
  (`let hint = socket_name(&fx, sk);` — the old socket defect's first half); so does a text passed through a
  parameter or a field (`formula_field(.., hint: &str, ..)`), and any other door (`on_hover_text`, a helper to come).
  `fx_registry.rs:963-973` passes the reader and makes its text on every frame of a drag (`axis_hint`, bound through
  `pick.as_ref().map(..)`): the row has it as left open, so the walk is honest; the doc comment of `hint_when` ("none
  of them makes its own words") is not. (A2.)
- `strip_comments` is not a tokenizer (`reach_tests.rs:29-31` says so): a string with `//` or `/*` cuts the rest of
  the line or opens a "comment", and a call whose parenthesis is lost is skipped without being counted.

### The checklist, by number

- **10** (still one hint in one place, through the same accumulator), **12** (less at rest: the words at rest are
  not made), **2**, **3** (no layout change), **33** and **26** (the scenario has its PATH and TEST lines,
  `openspec/specs/ui-reach/spec.md:201-205`) hold.
- **7, 11**: no text of this commit.
- **1, 4–6, 8–9, 13–25, 27–32, 34–43**: not touched — no new control, word, gesture or option.

### Advisories

- A1. t4613 (`reach_tests.rs:10470`): the floor to 66, or to 64; and one sentence in its doc comment: the reader asks
  for the door, a text made under `hovered()` and passed to `hint_into` is right but is refused.
- A2. Hold the other door: the reader counts `on_hover_text(` in the interface's sources and holds the number
  (seven today, zero when A3 is done), or the class returns by it. And the doc comment of `hint_when`
  (`app.rs:11279-11281`): "none of them" → "the reader sees none of them make its own words".
- A3. **Rule 10's question** (row 947 asks the reviewer): by the letter all seven are pop-ups. Two are hints
  (`fx_registry.rs:861`, `:873`), three are a name too long for its place (`node_editor.rs:1299`, `:1441`;
  `morpher_editor.rs:138`), two are data, a hash (`ffmpeg_setup.rs:870`, `:894`). The first five go to the status line
  through `hint_into` under the length check — which also takes their per-frame `String` away; the hash is a text a
  person can select, or the status line. One change, a row of its own, and t83 taught to hover each place.
- A4. `src/apps/kt-app/CLAUDE.md`, one bullet by `:643` and item 10: a hint with words of its own goes through
  `app::hint_when` (found-defects 947, t4613).
- A5. Row 947's verdict is "fixed in part; open: the list above", and the list is long (seven tooltips, two
  checkboxes of Preferences, the axis hint, the probe names — 14 in the graph, 86 in kt-app — `tail`, `sockets()`,
  the lanes' and rows' `Vec`s, `w.pts.clone()`). An open part inside a fixed row is scheduled by nobody: give it a
  row of its own with a change's name and a load measurement, as the row itself says the rest needs.

## Part 2 — 0deb0b29 (win-ui-reds)

### (a) 1188: no executor against a device on its way

Told truly, on every path there is:

- **The gate** is `video_executor_ready() || gpu_building.is_some()` (`app.rs:8626-8627`); `video_executor_ready()`
  is `poisoned.is_none() && exec.is_some()` (`src/libs/kt-engine/src/player.rs:1556-1559`).
- **An executor is set in two places only.** `take_video_gpu` (`app.rs:1000`), which runs after `gpu_building` was
  `Some` from `init_video_gpu` (`:977`): a device on its way is asked as ever, and the Loading over it is the truth.
  And the harness's offline engine under `cfg!(test)` (`:1034-1036`). `set_video_gpu` adds one to the epoch every
  time (`player.rs:1525-1531`), and the epoch is in the preview's key (`app.rs:8603-8613`): an executor that stands
  asks the frame anew, with no click — also after edits made while nothing stood, because the memo's fields moved
  with them (`:8628-8630`) and the device is what differs.
- **Start without a card**: `init_video_gpu` warns once (`:949`) or the build fails and `take_video_gpu` warns once
  (`:990`, `:1021`); `compose` is false from the first frame: nothing asked, `preview_asked` emptied, an incomplete
  key dropped, `incomplete_since` empty (`app.rs:8761-8770`, `:8772-8776`), so `rest_wake` asks for nothing
  (`:3163-3168`).
- **The loss**: the compose thread sets `poisoned` (`player.rs:2203`); the epoch does not move, `gpu_building` is
  empty by then; an ask in flight is answered above and its "incomplete" dropped. There is no return in the process
  ("poisoned until the end of the session", `player.rs:420-422`): the return is a new `KtApp`, whose state is new.
- **The notices are said once**, and the lost one says what to do: "GPU video renderer lost ({0}) — the picture is
  off until a restart" behind `gpu_fx_lost_notified` (`app.rs:2144-2150`;
  `src/apps/kt-app/i18n/en.toml:1127`). "No video device, the picture and the render are off: {0}" (`:1126`) names
  the consequence and the system's reason, no remedy — it is the older text, and in the program there is none. The
  Performance line says why by name (`app.rs:9615-9627`). What is left for a person is B1.

### (b) `wine_decides(under_wine, test_build)`

- `cfg!(test)` is the harness's build in any profile: a release test run takes the program's frame under wine too,
  which is the intent ("a test build is the program's look"). kt-app has no `tests/` folder, so no crate links it
  built without the flag and draws a frame. The program itself is as it was: `wine_decides(under_wine, false)` is
  `under_wine` (`window_frame.rs:42-44`), the only use of it (`:38`). `KT_DECORATIONS` still wins, and t863 sets the
  frame itself.
- t4614 (`window_frame.rs:141`) holds the rule as a table, and reads the harness's own app — the half that was red
  under wine only.

### (c) The sixteen skips

- Sixteen `if crate::layout_tests::no_device() { return; }` were added (I counted the added lines): t1832, t4391,
  t4447, t4600, t4601, t3123, t3124, t3125, t541, t600, t640, t905, t1312, t4229, t3598, t3642 — the thirteen and
  the three of the row.
- Each is honest: `no_device()` (`layout_tests.rs:21-29`) prints "skipped: no video device" and asserts under
  `KT_REQUIRE_GPU=1`, so the flag turns each into a failure. Each test reads a picture, a poster, a strip or the
  preview's stillness, was red under wine, and ran green on the host with a device.
- t1832, t541 and t905 are the honest kind twice: their old scene took the incomplete frame the missing device
  answered; t541 now requires a complete key and skips where none can come.
- No test is weakened, with one line to name (B5, t3634). Two skips of the same class keep no teeth (B2).

### The tests new and rewritten

- **t4615** (`idle_tests.rs:2293`): its scene removes the executor itself, so it is red on the old code on any
  machine — the old code asks at once and reads the answer as loading. It covers no device, an edit, a lost GPU
  (said once, counted), the warning line's end, and a rest past an hour; the last half (an executor that stands asks
  anew) is the old t3634's rule.
- **t3903** waits for the sound device's answer to Play and counts a refusal as its one ask: on a machine where it
  opens, the count is what it was; where it refuses, exactly one more. Not weakened.
- **t3634** (`ui_wait_tests.rs:775`) is the new rule's: ten quiet frames, then the device stands and the next frame
  asks.

### (e) The numbers 950 and 951 → 1188 and 1189

- True everywhere but history: the rows, the sources' comments and the specs say 1188 and 1189; the only "found-defects
  950" in the changed sources is an older comment for the old row 950 (`idle_tests.rs:959`). The message of dc0cb916
  says 950, 951 — it stays as it is.
- **1188 and 1189 are free today**: orch's rows end at 1187, and the four mosh and datamosh branches are all in orch
  with no row above 1187. By `docs/orchestrator.md` ("A collision found at a merge is renumbered on the later
  branch"): this branch merges now, so the mosh-sharp branch that takes 1188 and 1189 after it is the one to
  renumber; if such a branch merges first, this one renumbers at its merge.
- fx-graph's own block, 900–949, is exhausted by this step. (B7.)

### (f) The archived change

- The four MODIFIED requirements are the main specs' text, requirement for requirement (compared by a script on an
  export: equal, with 4, 3, 4 and 4 scenarios in each), and no scenario of the base was dropped: three gained one,
  the fourth rewrote one WHEN/THEN under its own name and gained one.
- **True to the code**, with one sentence not (B4): the frame, the gate and the device on its way, the rest without a
  device, the notice once, the picture held, the skips and the flag.
- Proposal, design, tasks (all `[x]`) and What's new are there. An archived change is not an item of `openspec
  validate` ("Unknown item"), so its own validation is fx-graph's word; `--all --strict` on the export is 91 of 91.

### (g) The rows

One mechanism each, and each says what it rests on: 1188 (every ask answered with no picture, read as loading — the
host with the devices hidden, t4615, wine), 948 (`under_wine()` alone — the wine run), 949 (no `no_device()` — the
counts of skip lines), 1189 (a notice is one repaint ask — the host with `ALSA_CONFIG_PATH` pointed nowhere, wine).
The first cut's design error (nothing asked for a device on its way) is in 1188 as it was found: good.

### The merge into orch

- **No collision in code.** In memory: `docs/found-defects.md` and `src/apps/kt-app/src/reach_tests.rs` auto-merge
  (orch adds t986's skip; this branch adds t3642's and t3598's, and t4613 at the file's end);
  `docs/guide/whats-new.md` conflicts, two lines added at the same place. Keep both, the newer first. (B3.)
- After the merge t985's poster half and t986 skip (win-paths-folders, orch 448016a7), which makes the scenario "A
  test that reads the picture skips…" true as it is written: on this branch alone the two were red.

### The checklist, by number

- **34**: the eternal Loading is gone where nothing can come; a device on its way keeps it, truthfully. What stands
  still says why in the bell and in Performance — not on the place (B1).
- **12**: no retries, no scrim clock, no wake after an edit; t4615's rest past an hour.
- **3, 10**: no layout and no hint change in the program. **15**: under wine the nine now find our edges and buttons.
- **26**: four scenarios new and one rewritten, each with PATH and TEST lines; none walked by hand — not verified.
- **7, 11**: What's new's line and 661196dc's catalog line.
- **1, 2, 4–6, 8–9, 13–14, 16–25, 27–33, 35–43**: not touched.

### Advisories

- B1. **A decision before master.** After a loss the picture shown before it stays, clean and silent, while the
  playhead moves; before this change a false Loading stood over it, which was wrong but said "not current". With
  no device the empty place says nothing either. Checklist 34 ("what stands still says why") and the owner's M1
  ("введение в заблуждение"). Either the place is emptied at the loss, or it carries the words that exist
  — `tr(k::perf::VIDEO_FX_LOST)`, `VIDEO_FX_NONE` (`app.rs:9621-9626`) — in place of Loading, under `!compose`.
- B2. Two skips of 949's class keep no teeth. t4615's last half: `if let Some(engine) = kt_gpu::offline_engine()`
  — no reason printed, no assertion under `KT_REQUIRE_GPU=1`; a GPU runner whose offline device fails is green
  there. And the three older "skipped: no wgpu adapter" (`idle_tests.rs:1014`, `reach_tests.rs:8780`,
  `ui_wait_tests.rs:778`) print a reason and skip, whatever the flag says. One helper, used by all four.
- B3. At the merge: `docs/guide/whats-new.md` (both lines, the newer first); a line in 949's verdict that t985 and
  t986 skip since win-paths-folders; and the whole crate and the Windows job on the merged sha — fx-graph's 958 of
  958 is its own tree, and orch moved under it.
- B4. `openspec/specs/video-plan/spec.md`, the PATH of "With no video device, or a lost one, the preview loads
  nothing and rests": "the device is lost: one notice says so, the place is empty" — the place keeps the picture
  held, as the requirement and the other PATH say. Fix the words.
- B5. t3634 lost its last guard ("the cache brought nothing: what asked again was the device"). It holds by
  construction — a device-less scene asks no decodes — and one step after the device stands shows an ask; the guard
  was the proof. Restore it if it is cheap: the cache's epoch equal before and after that step.
- B6. t4615's lower bound (`next_repaint > COMPOSE_RETRY_MIN`) leans on ten frames passing inside 5.75 s
  (`STATUS_TTL_MS − COMPOSE_RETRY_MIN`): a machine slower than 575 ms a frame turns it red. If it reddens under
  load, that is the cause.
- B7. Give fx-graph a row block of its own in `docs/orchestrator.md` before its next row: 900–949 is exhausted, and
  1188 and 1189 are borrowed from mosh-sharp's.
- B8. Rows 47 and 134 are numbered twice at the tip (confirmed). The list has no guard for a number twice; one for
  the orchestrator, and a renumbering.
- B9. Two open items sit inside "fixed" rows and one decision inside a cell: the harness's real sound device behind
  17 `play()` sites (1189's verdict; `KT_AUDIO_DEVICE=wall` is the job's decision), and whether the Windows job gets
  a device and `KT_REQUIRE_GPU=1` (949's READING). Rows of their own, so the stage schedules them.
- B10. Row 1188 says "the panel's line and the notice say why" for the no-device state, and the notice
  (`en.toml:1126`) has no remedy in it. If there is one a person can take (a driver, another adapter, the
  Performance line's name of the device), say it; if there is none, say "start the program again after…".

## Not verified

- The host runs, the wine run, check and clippy: fx-graph's and the orchestrator's, read and not repeated.
- The PATH lines by hand: a machine with no video device, and a loss in a real window, were driven by nobody — the
  harness (t4615) and the wine run stand for them.
- The whole crate and the Windows job on the merged sha; the merged tree's t985 and t986.
- The archived change's own `openspec validate`; `Row`'s construction sites one by one; the three older adapter
  skips' tests by name.
