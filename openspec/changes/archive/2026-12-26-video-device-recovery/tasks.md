# Tasks: video-device-recovery

> fx-graph, 2026-12-21. Propose only: section 0 is done; sections 1–8 are the apply, after a review of the design.
> Tests t4659–t4672 (t4656–t4658 are taken by the order of 2026-12-21 for the real runner of `windows-test`);
> rows from 1220 at the apply (A15: the review's 1216/1217 stood before the catcher's and the anchor's rows —
> taken). Every build and run through `scripts/heavy.sh`, the lock on whole runs; the tests
> first, red on the old code; no deletion by hand.

## 0. The propose (done)

- [x] 0.1 The facts, by reading the tree at orch `1a024cbd`, wgpu 30.0.0's source and the rows of found-defects:
      design.md, Context and "What the traces of the past could say".
- [x] 0.2 The decisions D1–D12: the source named, the restart by the program, the button, what is rebuilt, the
      block, the hook (found-defects 1207), the words, the bases, the export, what stays impossible, the stand-in.
- [x] 0.3 The deltas: `video-plan` (one MODIFIED, two ADDED), `ui-timeline` (two MODIFIED, one ADDED),
      `durability` (one ADDED), `telemetry` (one ADDED); `openspec validate --all --strict` 77 of 77.
- [x] 0.4 Nothing built, no row taken, no test number used; t4659–t4672 reserved here.

## 1. The tests, red on the old code

"The old code" is the product's old lines with only the seams the tests need to compile: the catalogue keys,
`GpuExecError::Refused`, the builder's seam, the flag's seam. Each test's first red is run on the final test text
against the old product lines.

- [x] 1.1 t4659 (`src/libs/kt-gpu/src/engine.rs`): on a real slot of the readback ring a second map request while
      the first stands — wgpu refuses it; the engine answers the site's `Refused` with the state's words, never
      `DeviceLost`, and the device's flag is not set. Skips where no device stands; fails there under
      `KT_REQUIRE_GPU=1` — commit `81773c8a` (2026-12-25): two halves (a real double map request; the slot's map
      through the real collect door); as built the site's `what` is "read" ("the slot's map did not stand"), not
      the task text's "map"
- [x] 1.2 t4660 (`src/libs/kt-gpu/src/errors.rs`): the flag by the seam `note_lost` — `lost(&device)` gives the
      message and the time; `Destroyed` sets nothing; two devices are two flags; `losses()` numbers them —
      commit `bba10cfd` (2026-12-24 04:37); as built the read is `lost_by_key(key)` (the device's address as
      usize, the same key `Inner::device_id` holds) and `losses()` answers a COUNT — the per-loss numbers of
      D6's queue are not built (said in the plan of 2026-12-25)
- [x] 1.3 t4661 (`src/libs/kt-gpu/src/errors.rs`): every composing entry point of an engine on a flagged device
      answers `DeviceLost` with the message, and no hold of `holds` for "wait" or "poll" is taken — wgpu is not
      called — commit `bba10cfd`; the doors live in `Inner::guarded` (engine.rs:2739 reads `lost_by_key`),
      one door shared by the entry points
- [ ] 1.4 t4662 (`src/libs/kt-gpu/src/lib.rs`): the offline engine's device flagged lost: the next ask opens a new
      device and a new engine; an `Arc` of the old one is left whole; with the device alive the ask answers the
      same engine. Skips where no device stands
- [ ] 1.5 t4663 (`src/apps/kt-app/src/video_recovery.rs`): the block has every line for each of the three sources;
      the memory comes from the ledger, the work in flight from the actors
- [ ] 1.6 t4664 (`src/apps/kt-app/src/video_recovery.rs`): the test's journal file holds one `GPU-LOSS` record and
      one line per attempt after a loss in the harness; with no loss — no record
- [ ] 1.7 t4665 (`src/apps/kt-app/src/journal.rs`): `crash_report` carries the last block under its heading with
      the number of losses after the flight recorder; with no loss — no heading
- [x] 1.8 t4666 (`src/apps/kt-app/src/idle_tests.rs`): a picture stands → the builder answers a lost executor
      twice, whole the third time → the words of the attempts counted 1, 2, 3, the notice once, and the picture
      stands again where the playhead stands; the project is as it was — commit `10a9f47e5` (2026-12-26), red
      first on the old lines (t4666-t4671 all red), green after
- [x] 1.9 t4667 (`src/apps/kt-app/src/idle_tests.rs`): the clock of the place — at once, then 1, 2, 4 and 8 s
      (`next_repaint`, t4615's idiom); after the fifth attempt no clock; no frame is asked in the pauses; the
      button pressed — the first attempt at once — commit `10a9f47e5`; as built the pause's clock is re-armed on
      every frame the machine runs (egui's asks are per frame — an intervening frame erases the wake) and the
      notice's status TTL is expired by hand in the test before the read (t4615's idiom)
- [x] 1.10 t4668 (`src/apps/kt-app/src/idle_tests.rs`): the button under the words and in the notice are one body
      (a press on either asks the builder); disabled with its hint while an attempt runs; Tab reaches it and Enter
      presses it — commit `10a9f47e5`; as built the keyboard half reads the accessibility focus (what a screen
      reader's Tab lands on) and Enter's consequence — the tab POSITION through the whole app's order is the
      layout's own question, not this button's
- [x] 1.11 t4669 (`src/apps/kt-app/src/idle_tests.rs`): a loss at rest (found-defects 1207): the seam declares the
      device lost while the program rests — the picture goes, the words stand, the first attempt begins, no click,
      no edit, no play — commit `10a9f47e5`; as built the poison's words are not asserted after the step (the
      attempt's own executor may already have re-poisoned with its own words — the words, the ask and the notice
      carry the proof)
- [x] 1.12 t4670 (`src/apps/kt-app/src/idle_tests.rs`): the notice and the Performance line name the source —
      lost, refused, validation: three texts; once per loss — commit `10a9f47e5`; as built the notice keys are
      gpu_lost/frame_refused by the source and the given-up notice carries the source in {0} through the one
      video_fx_given_up key
- [x] 1.13 t4671 (`src/apps/kt-app/src/layout_tests.rs`): the words and the button in five languages, at the
      default size, at 640 × 640 and in the detached preview: inside the canvas, the cause before the dash, the
      button under the words and inside the canvas too — commit `10a9f47e5`; the test reads each language's words
      AFTER set_lang (tr reads the thread's language — read before, the En text was matched against the Ru paint)
- [ ] 1.14 t4672 (`src/apps/kt-app/src/app.rs`, its tests): the stand-in read in one place — `lost-after=120`,
      `lost-for=5`, `none` as before; a wrong value says why in the bell (W3)
- [x] 1.15 The tests that move (design D8): t4648, t4650's second half, t4651, t4615's third scene read the new
      words; the six copies of the dead executor become `kt_engine::testkit::LostGpu` (the review's A3); no
      assertion weakened — each is named in the apply's report with its before and after — commit `10a9f47e5`:
      the words move through the catalogue (the tests read tr()); the six copies died (t4615, t4650, t4651 in
      idle_tests; t185, t3819, t4648 in layout_tests) — lost-device-words' 7.3 debt dies with them; t185/t3819/
      t4615's notice counts hold (the loss's notice is said at the sight even when the machine gives up at once
      for want of a builder; the given-up notice is the second text); t5003 came with the same commit

## 2. kt-gpu: the source, the flag, the entry points, the bases

- [x] 2.1 `GpuExecError::Refused { what, text }` and `Display for GpuExecError` in words (`src/libs/kt-engine/
      src/video_plan.rs`); the nine sites of kind 2 answer `Refused` (`src/libs/kt-gpu/src/engine.rs:2853`,
      `:2856`, `:2868-2875`, `:3176`, `:3181`, `:3408`, `:3415`, `:3610`, `:3614`); the five after a poll answer
      `Refused { what: "wait", .. }` and their comment says why they cannot fire — commit `e45ccb29` (2026-12-24
      05:02, kt-gpu whole 163 passed 4 skipped)
- [x] 2.2 `errors`: the flag per device set by the callback (`errors.rs:74-79`), `lost(&device)`, `losses()` with
      numbers, the test seam `note_lost`, the wake hook `on_wake` — commit `bba10cfd` (2026-12-24 04:37, t4660
      green): the store, the seam, `lost_by_key`, the callback's write stand. **The wake hook `on_wake`
      and the numbered queue with roles came with W1 (`81773c8a`): the queue is a capped record list
      (`losses_past(seen)`), `losses()` stays a count for t4660**
- [x] 2.3 Every composing entry point reads the flag first and answers `DeviceLost` with the message
      (`engine.rs`, `Inner::guarded`'s callers) — commit `bba10cfd` (t4661 green)
- [ ] 2.4 The bases in one holder (`src/libs/kt-gpu/src/base.rs`, new): `share_display`'s context,
      `PREVIEW_BASE`, `OFFLINE`, `SIDE`, the wand's — built again when their device is flagged lost
- [ ] 2.5 The rule book of kt-gpu: the contract of the errors (`src/libs/kt-gpu/AGENTS.md:136-138`) and the
      module's doc (`errors.rs:1-13`)

## 3. kt-engine: the poison carries the source; the hook

- [x] 3.1 The poison's reason is the error's words, not `{:?}` (`src/libs/kt-engine/src/player.rs:2222`);
      `VideoBackendStatus::Poisoned { info, reason }` carries them as before — commit `81773c8a`; the five
      notice pins (t185, t3819, t4615, t4651, t4648) moved to the Display's words
- [x] 3.2 `Player::note_device_lost(role, message)`: the poison written under the video lock from kt-gpu's
      callback's queue, for a loss at rest (display/preview poison — commit `81773c8a`); the slow and the ahead
      executor taken away for a loss on `headless` (W3, task 4.7); t5003 (the unit's own
      door) came with W2's `10a9f47e5`
- [x] 3.3 `kt_engine::testkit::LostGpu` — one executor that answers what it is told (`DeviceLost`, `Refused`,
      `Validation`), for every test that needs one — commit `81773c8a`; with an `inner` and `after: N` it is the
      live stand-in's wrapper (D12); the six kt-app copies died in W2 (`10a9f47e5`)
- [ ] 3.4 The rule book of kt-engine (`src/libs/kt-engine/AGENTS.md:13`)

## 4. kt-app: the restart, the buttons, the block

- [x] 4.1 `src/apps/kt-app/src/video_recovery.rs` (new): the machine of D2 — five attempts, the pauses 1, 2, 4,
      8 s, given up, up; no builder — no attempts; the builder's seam for tests — commit `10a9f47e5`; as built the
      machine is stepped at the head of draw_all (the harness draws the same body), the pause's clock re-arms on
      every frame the machine runs (egui's asks are per frame), and a dead build (gpu_building gone without an
      executor) fails the attempt only when the caller reported the ask
- [x] 4.2 `KtApp::restart_video_device()` — one body; the button under the words in the docked place and in the
      detached window; `NoticeAction::RestartVideoDevice`; the disabled button's hint while an attempt runs —
      commit `10a9f47e5`
- [x] 4.3 The words of the place by the machine's state: `preview.restarting`, `preview.device_lost`,
      `preview.device_refused`, `preview.no_device`; the notice and the Performance line name the source; the
      bell once per loss (`app.rs:2152-2160`, `:9102-9107`, `:9672-9683`) — commit `10a9f47e5`; the source is
      read from the reason's words (D1's Display fixed them: "the frame was refused (" and "a rule of the API
      was broken by the frame:"; the callback's message is a loss)
- [ ] 4.4 `loss_block` and its three doors: the journal (`GPU-LOSS`, a line per attempt), the crash report
      ("--- the video device ---", `journal.rs:286-308`), the typed events of the trace (kt-time)
- [x] 4.5 The read of kt-gpu's losses once per UI frame (D6) and the wake hook (`errors::on_wake`) — commit
      `81773c8a`: the read sits in `draw_all` (the harness draws the same body), the install next to
      `errors::set_sink` in `run`; a loss of display/preview poisons the player (t5002), headless waits for 4.7
- [ ] 4.6 The stand-in `KT_VIDEO_DEVICE=lost-after=N` and `lost-for=K`, one read in `take_video_gpu`
      (`app.rs:991-1031`); the rule book's line of the variable (`src/apps/kt-app/AGENTS.md:266`)
- [ ] 4.7 The slow and the ahead executor set again when the headless base was rebuilt (`app.rs:1012-1027`)
- [ ] 4.8 The rule book of kt-app (`src/apps/kt-app/AGENTS.md:65-66`)

## 5. The words, What's new, the check

- [x] 5.1 Ten keys by script in the five catalogues (`src/apps/kt-app/i18n/{ar,en,es,ru,zh-Hans}.toml`): two
      modified (`preview.device_lost`, `msg.video_fx_gpu_lost`), eight new (design D7); "until a restart" in none;
      t125 green; the Arabic without an ASCII comma, semicolon or question mark — commit `10a9f47e5`; t100 came
      red on the new zh glyph “拒” and green after scripts/subset-fonts.py (NotoSansSC + the manifest)
- [x] 5.2 One bullet in `docs/guide/whats-new.md` — commit `10a9f47e5`: the restart bullet added and the
      lost-device-words bullet's quoted words updated (the month's section is the current release's)
- [ ] 5.3 `docs/owner-checks.md`: C32 quotes the old words — the orchestrator rewrites it for his check; a new
      check for the button and the restart is proposed in the apply's report, in his words

## 6. The live scenario and the coverage guard

- [ ] 6.1 `src/scripts/live/device_recovery.py`, two scenes (design D12): `lost-after=120` — the picture is back
      by itself inside 5 s, the project whole, the block in the journal; `lost-for=5` — the words of giving up,
      the button, a click, the picture back
- [ ] 6.2 `scripts/live-coverage.py --check` counts it; `scripts/live-check.sh device_recovery` green

## 7. The rows, the walk, the runs

- [ ] 7.1 found-defects 1207 — fixed by D6, with t4669's red and green; 332 — a note that a refusal no longer
      stays; the rows of the apply from 1213, if something is found on the way
- [ ] 7.2 The UI checklist (kt-app's items 1–43) walked in the apply's report; the screen read at 640 × 640 and
      with the detached preview
- [ ] 7.3 The runs, Linux, lavapipe: the new tests red then green; the tests that moved; kt-gpu whole, kt-engine
      whole, kt-app whole under the lock; with the Vulkan hidden (the 1188 environment) the same; `cargo check
      --workspace --all-targets`; clippy as orch; `scripts/windows-test.sh --check`; the eight guards;
      `openspec validate --all --strict`
- [ ] 7.4 The numbers read at the apply (design, Risks): the time of an attempt on the display's device and on
      the headless base, the size of the block; the design moves if they say so

## 8. The archive

- [ ] 8.1 `openspec archive` of the change after the review's merge-ok: four deltas deployed into the main specs,
      a section in `openspec/specs/video-plan/design.md` ("Nothing is asked where nothing can compose" gains the
      restart) and in `openspec/specs/ui-timeline/design.md`; dry run in a `mktemp -d` copy first
