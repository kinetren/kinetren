# Review: video-device-recovery — the propose, bc7e73a1832e80a1f76902508088520a38a88af9 (fx-graph's branch, from orch `1a024cbd`) — 2026-12-21, 11:45

Reviewer: spec. Scope: the propose phase — seven files, +921, under `openspec/changes/video-device-recovery/` (the
proposal, the design D1–D12, the tasks, four deltas); no line of code, no run. Read against the owner's kkt-26.12.20 M8
(`docs/ktprompts/kkt-26.12.20.txt:30-31`, his з1 and з2), what he corrected at stage 29 (`docs/user-feedback.md:3320-3326`),
the UI checklist 1–43 (`src/apps/kt-app/CLAUDE.md:370-454`), ui-reach (`:57`, `:182`, `:207`, `:243`, `:534`), the code at
orch `ec1929e5`, wgpu, wgpu-core, wgpu-types 30.0.0 and egui-wgpu, eframe 0.36.1 under `~/.cargo/registry/`. The branch's
tip is `9281698e` (the propose and a merge of orch `ec1929e5`); a trial merge of `bc7e73a1` into orch `ec1929e5` is clean
(tree `66ec5e99`); `openspec validate --all --strict` on the merged tree: 76 of 76. A review by reading: no build, no test,
no GUI. Numbers were not taken.

**Verdict: merge-ok `bc7e73a1832e80a1f76902508088520a38a88af9` — as a PROPOSE (the apply is stage 30).** The three kinds of
place, the panic of `poll` on a lost device, the `OnceLock`s and `set_video_gpu` at any moment are read right; D11 is honest
in the design; the deltas keep every scenario they modify and add no title that exists. **At the sha sent two guards are red
on the merged tree — F1 and F2; the branch's tip `ae424720` (not sent, read on the way) cures both: on its trial merge into
orch `961a3640` six guards are green and validate 76 of 76.**
And the apply may not follow the design as written: eight advisories change what would be built — the class of what a process
keeps on a device is not walked to its end (A1), the doors into the device are eight of more than twenty (A2), and the place
blinks exactly as the owner forbade (A3). They go into the design and the deltas in the apply's first commit, before any line
of code. The rest are words.

## F1, F2 — two guards red on the merged tree of the sha sent

Six guards run read-only on the export of tree `66ec5e99`; four are green (`features-index` 264 notes 0 errors,
`ktprompts-index`, `capture-guard` 27 allowed, `dist-check`).

- **F1. `specs-user-path.py --check` is red: three scenarios of the delta `ui-timeline/spec.md` carry a kt-app test and no
  `PATH` line** — "GPU loss" (MODIFIED, `:18-21`), "The source is said" (`:133-136`), "No video device, and the button"
  (`:138-141`). The guard reads active changes too (`src/scripts/specs-user-path.py:39-45`), and it stands in `finish.sh`.
  Three lines to add, in the delta's own words:
  - "GPU loss": `- **PATH** a project plays → the device is lost: the Performance line says "FX: GPU restarting: attempt 1 of 5"
    and the bell's notice names the source → a device stands: the line is "FX: GPU (…)" again → the device stays lost: after
    the fifth attempt the line says "FX: GPU lost: <the source>"`
  - "The source is said": `- **PATH** a frame breaks a rule of the API → the bell says "GPU video renderer lost (a rule of the
    API was broken by the frame: …) — restarting it", the Performance line names the same source → a readback that does not
    stand, then a device that is really lost: each is said in its own words, once per loss`
  - "No video device, and the button": `- **PATH** a machine with no video device: the words stand in the preview's place with
    the button under them → the button, by a click or by Tab and Enter: the program looks for a device again → a device
    stands: the picture; none: the bell says why again and the words stay`
- **F2. `live-coverage.py --check` is red: the delta names a live scenario that is not on disk** — "spec refers to live
  scenario device_recovery.py which is not on disk" — at `specs/ui-timeline/spec.md:88`, `:119`, `:125`. The file is the
  apply's task 6.1. Either the three names wait for it (at `:88` the line is the main's again: "live `no_device_words.py`
  (`src/scripts/live/no_device_words.py`, via `src/scripts/live-check.sh`)"; at `:119` and `:125` the part from ", live
  `device_recovery.py`" goes), and task 6.2 puts them back with the file — or the propose stays on its branch until its apply.
  I recommend the first: one small commit on the branch, with F1. Planted into my scratch export, these six edits turn both
  guards green (the coverage line orch's: 623 places, 543 touched, 80 never).

**Read on the way — the tip `ae424720` (fx-graph, 10:39, after the sha was sent; no verdict on it).** It adds the three `PATH`
lines and takes the live scenario's path out of the two TEST lines (`specs/ui-timeline/spec.md`, +4/−1) — F1 and F2 as I would
have written them, other words. On its trial merge into orch `961a3640` (tree `6da6402b`, a fresh export): six guards rc 0,
validate 76 of 76. Two things in its new lines, for the apply with A11: the PATH of "No video device, and the button" says
the press gives «"Restarting the video device: attempt 1 of 5", the button is grey while it runs» — on a machine with no
device five attempts of "restarting" what never stood (A11 b); the PATH of "The source is said" begins with "the device is
reset by its driver → the notice … counts the attempts" — on the window's shared device that step is D11's crash; it stands
on GL and for the headless device, and the line should say so.

## (1) The facts of the code — verified by reading

- **The poison and the three kinds.** `player.rs:2199-2205`: `TooLarge` and `Unsupported` give no picture, an error behind a
  slow route gives none, any other poisons the executor with `format!("{e:?}")` (`:2203`). Kind 1: `errors::scoped`
  (`errors.rs:173-185`) — thread-local Validation and Internal scopes, the error's description as `Validation(text)`. Kind 2:
  the sites that answer `DeviceLost` while the device is alive, with no line anywhere — a refused or aborted mapping goes to
  its callback alone (wgpu-core `src/resource.rs:1036-1041`: `MapAborted` and `NotMapped` are handed to that mapping's
  callback and to nobody else). Kind 3: the callback
  (`errors.rs:74-79`) writes one line unless the reason is `Destroyed`; every hal error but those two loses the device
  (wgpu-core `device/resource.rs:701-710` → `lose`, `:5415-5425`: `valid` false, the closure fired once with
  `DeviceLostReason::Unknown`); the next `poll` panics: `check_is_valid` gives `DeviceError::Lost` (`:672-678`),
  `to_poll_error` maps `Timeout` and `WrongSubmissionIndex` alone (`device/life.rs:148-156`), the rest is
  `handle_error_fatal` (`wgpu-30.0.0/src/backend/wgpu_core.rs:1916-1927`, `:344-350`: a panic). The compose thread catches it
  frame after frame (`compose_queue.rs:257-278`). All as the design says.
- **The sites, by line.** `GpuExecError::DeviceLost` stands at fifteen lines of `engine.rs`: `:2716`, `:2845`, `:3174`,
  `:3607` and the wait half of `:3403-3408` after a poll; `:2853`, `:2856`, `:2868`, `:2870`, `:2875`, `:3176`, `:3181`,
  `:3415`, `:3610`, `:3614` and the mapping half of `:3403-3408` with the device alive. Two sites more give the word
  `Validation` to an error of neither kind: `:2717`, `:2849` — `surface.rs:456-462` returns `std::io::Result`, and an error
  of the disk is said "the surface's copy" as a broken rule (A9).
- **The bases.** `OFFLINE` (`lib.rs:201`, asked at `:198`), `SIDE` (`:211`), `WAND` (`:223`), `FRONT` (`:253`),
  `PREVIEW_BASE` (`:306`), the display's context (`compute.rs:209`), the compute host's (`compute.rs:156`, `:169`) — and
  kt-engine's `FRONT_EXEC` (`video_stream.rs:346`, `get_or_init(open)` once a process, installed by kt-app
  `plugins.rs:18`). The design names five of them; the rest is A1.
- **`set_video_gpu` at any moment** (`player.rs:1525-1541`): the poison cleared and the epoch moved under the lock, the old
  executor dropped with the lock free, a prewarm and two wakes. `init_video_gpu` (`app.rs:948-988`) runs on the first frame of
  each `KtApp` (`:13336`) — once more when a project is opened (`src/apps/kt-app/CLAUDE.md:65`) — and `take_video_gpu`
  (`:991-1031`) hands the engine to the player and the display. A fact for the owner's з2, by this: for the two kinds where
  the device is alive — the two he met, by the rows — a project opened again already built a new executor and brought the
  picture back; nobody told him, and the words said "until a restart".
- **What is impossible, is.** egui-wgpu 0.36.1 handles a lost surface and only a lost surface (`winit.rs:512-520`,
  `:608-625`: `Reconfigure`, `RecreateSurface`, `SkipFrame`); neither it nor eframe 0.36.1 names a lost device anywhere in its
  source (by grep); `Painter::new` makes the state once (`eframe-0.36.1/src/native/wgpu_integration.rs:224`) and nothing
  makes it again. D11 stands by reading.

## (2) D1–D12

### To be taken into the design and the deltas in the apply's first commit (they change what would be built)

- **A1. The class of what a process keeps on a device is not walked to its end (D4's table, D9's five, the delta's list).**
  Not named: the stream front's engine — `FRONT` (`lib.rs:246-253`: the compute host's device, or the offline engine's
  sibling) and kt-engine's own holder of it, `FRONT_EXEC` (`video_stream.rs:345-372`, asked by the first stream frame that has
  a slot in front); the compute host (`OPENED`, `SHARED`, `compute.rs:150-169`) — the role `compute` is in the block's list of
  the telemetry delta and in no row of D4's table, as `d3d12` is not; `shadow_dev` (`compiled.rs:159`, a device inside
  `Compiled`). The code's own walk of the offline device's engines already counts the front (`park_offline_engine`,
  `lib.rs:267`: `SIDE`, `FRONT`, `OFFLINE`, `WAND`). What follows if it is left: after a loss of the headless device D9 builds
  a new offline base and the front keeps the dead executor — every frame with a slot in front of a stream stage fails, the
  preview is poisoned again at each attempt, and the program gives up for good on such a project while its words say "lost" of
  a device that is back. What to change: D9 and the delta's requirement name the front and its holder in kt-engine (rebuilt
  and re-armed, or said not, with that consequence); D4 gains the `compute` role's row — rebuilt, or written in the block and
  left, with what the person then meets.
- **A2. The doors into the device are eight of more than twenty (D1, task 2.3, t4661).** `Inner::guarded` (`engine.rs:2460-2463`)
  has fifteen callers — `:1969`, `:2069`, `:2090`, `:2103`, `:2116`, `:2137`, `:2170`, `:2243`, `:2265`, `:2302`, `:2335`,
  `:2350`, `:2388`, `:2394`, `:2407` — and the trait has doors that return no `Result` or pass no `guarded`: the prewarm doors
  (`:1572`, `:2010`, `:2027-2036`), `finish_present` (`:2221`), `poll_done` (`:2047`), `wait_presented` (`:2182`),
  `sibling_exec` (`:2039`), `with_device` (`:2416-2420`, called at `:2320`, `:2328`), and the build itself in the thread
  `engine-build` (`app.rs:978-980`). On a flagged device each is a panic — on the build's door a panic per attempt. What to
  change: the flag is read in the two funnels and in these doors by name; t4661 holds the list by reading the source, as the
  scanning guards do, not eight cases by hand.
- **A3. The place blinks as designed — the class the owner forbade at C33.** D2: "while it runs the place says Loading"; the
  MODIFIED requirement's scenario "A device on its way": "at the start or during an attempt of a restart"; the ADDED: "While
  an attempt runs the button SHALL be disabled". Together: at each attempt the words go for Loading and the button under them
  goes with them; in each pause the words of the next attempt stand and the button is back, enabled — the centre changes its
  text up to nine times in fifteen seconds, the button five. The owner: "на один микрокадр который монтажер не увидет никогда?
  … такое поведение неприемлемо"; the rule written from it: "nothing that tells a cause may flash" (`docs/user-feedback.md:3326`);
  rule 30: a detached window's "buttons do not flicker" (`src/apps/kt-app/CLAUDE.md:428`). What to change: one text from the
  first sight of the loss to the end of the run — "Restarting the video device: attempt N of 5" stands through the build of
  attempt N; Loading is the start's alone (found-defects 990 keeps it there); the button is disabled from the first sight until
  the machine gives up, the pauses included. And the count is the run's: five attempts from the first loss whatever the
  reasons — a second reason writes its block and says its notice and does not start the count anew (D2 as written would never
  give up on two alternating rules).
- **A4. "The loss is written before the panic" does not hold as designed (D11; the durability delta's Why).** The block is
  built by a UI frame — D2 "A loss is seen", D5 "When: the machine's first sight of a poison" — and after the window's own
  device is lost that frame may never come: the paint of the frame in hand panics first. What to change: the callback's thread
  builds the block and stores it as the flight recorder is stored; its facts are kt-time's and `errors`' alone
  (`kt_time::mem::snapshot()`, `rest::busy()`, `errors_seen`), which the telemetry delta already demands ("on any thread");
  the UI frame only reads the number. Then the crash report's block is there whatever frame follows.
- **A5. The stand-in's counters (D12).** "the executor answers `DeviceLost` once after N composes and is whole after that" —
  read per executor, every executor handed out by `take_video_gpu` is wrapped anew and lost after N composes: with
  `lost-after=120` the program gives up after the fifth, and the first live scene fails. One sentence: the counters are the
  process's — `lost-after=N` loses the first executor alone, the executors of the attempts are whole; `lost-for=K` loses the
  first K, each at its first compose. And a loss at rest has no live stand: the wrapper answers an error at a compose, which
  is a frame asked — the way of D6 (the callback, the queue, the wake) is held by t4669 alone. By the owner's rule a live
  scenario is a condition of an item's closing (`src/apps/kt-app/CLAUDE.md:403`, ui-reach `:243`): a third value of the
  stand-in (the loss declared by kt-gpu's seam, nothing answered) and a third scene, or the orchestrator's word that the item
  stays open.
- **A6. D1 contradicts itself: `DeviceLost` "stays a unit variant" and "answers `DeviceLost` with the callback's message in the
  error's `Display`".** A unit variant carries nothing; a process-wide "last message" lies when two devices are lost in a
  row. Say `DeviceLost { message }` (t4660 and the scenario's THEN already read the message); the six dead executors'
  `Err(DeviceLost)` move with it — in the same task as their move to `LostGpu`.
- **A7. The headless loss has no trigger for its rebuild (D6, D9, task 4.7).** D6 takes the slow and the ahead executor away;
  D9 rebuilds a base "at the next ask"; 4.7 sets them again "when the headless base was rebuilt" — and nobody asks: the two
  setters are empty, the cells and strips ask the side engine on a job of their own, the slow route stays on the display's
  device for good. What to change: 4.7 is the thread `offline-engine` of the start (`app.rs:1014-1027`), started by the
  machine at the first sight of a loss on `headless`.
- **A8. Row 332's note is not true as written (task 7.1: "a card's refusal no longer stays").** An out-of-memory that wgpu
  defers loses the device: `lose_if_oom` is asked after every poll (`device/resource.rs:694-699`, `:800`) and
  `handle_hal_error` turns `OutOfMemory` into `lose` (`:701-710`) — the third kind, and on the window's device D11's crash,
  not a poison that stays or not. The note says both; row 332 stays open on a real card, as it is.

### Words and lines — the exact fix with each

- **A9. Lines of the sites.** (a) `:3403-3408` is one site of kind 2 whose wait cannot fail: `crate::wait_for(..).is_ok() &&
  matches!(rx.recv(), Ok(Ok(())))` — the mapping's answer is what can be false. It stands in both of the design's lists (among
  the nine and among the five "cannot fire"), and task 2.1 would name it `what: "wait"`: it is `what: "map"` with the
  callback's words — which the ring's callback drops today (`engine.rs:2627-2629`, `r.is_ok()`), so the apply keeps the error.
  The five after a poll, by the line of the `DeviceLost`: `:2716`, `:2845`, `:3174`, `:3408`, `:3607`. (b) `:2717`, `:2849`: an
  error of the disk (`surface.rs:456-462`, `std::io::Result`) is born `Validation("the surface's copy: …")` — a fourth birth
  of the word, the device alive and no rule broken: `Refused { what: "copy", .. }` under D1, and a row of the design's table.
- **A10. Cites.** `lib.rs:305` is no `OnceLock` — `PREVIEW_BASE` is `:306`, its `get_or_init` `:295`; the wand's `WAND` (`:223`)
  has no cite in the proposal and the delta; `compute.rs:212` is the context's line, the `OnceLock` is `:209`. The six copies
  of the dead executor: `idle_tests.rs:2321`, `:2443`, `:2518`; `layout_tests.rs:3309` (not `:3308`), `:3354` (t3819's
  `LostGpu`, uncited), `:21653` (not `:21652`). D11's "(C31's words)": C31 is the wand's check (`docs/owner-checks.md:49`);
  the trace folder is asked by C2, C3, C10, C11 (`:24`, `:25`, `:32`, `:33`). Tasks 0.3: "77 of 77" — on orch today 76 of 76
  with this change. The video-plan scenario's title "GPU loss — a warning once, then no picture" now says the opposite of its
  THEN. "Twenty-eight rows" is a reading's count — not verified by a count (a narrow pattern finds 16, a wide 111); the
  eighteen rows the design names by number were read and are as described.
- **A11. Words of the product (D7, the deltas).** (a) "the words and the notice's line are gone" (the ADDED's first PATH):
  the bell keeps its entry — a history of up to two hundred (`app.rs:5377-5398`); what goes is the status line's message
  (`warn`, `:4289-4295`). (b) With no device at all the button says "Restart the video device" of a device that is not there,
  and a press is five attempts of "Restarting … attempt N of 5" (the ADDED: "a press starts the attempts anew"; D3: "looks for a
  device again as at its start"): rule 33 — a button says what it does. A second key for that state ("Look for the video device
  again"), and its press is one look, as at the start, under the words of no device. (c) The given-up notice's `details` names where the block is (Диагностика › «Открыть папку
  трассы»): D11 asks the person for the trace folder, and no word of D7 does.
- **A12. The checklist, named for the button (D3, task 7.2).** Item 10: the disabled button's hint through `app::hint_into`
  — egui never reports a disabled widget hovered, `contains_pointer()` does (`app.rs:11338-11343`) — to the status line, no
  tooltip (ui-reach `:182`). Item 14: t4668 presses twice in a row and holds the focus given back when the button leaves with
  the picture. Item 2: the restart and the button during playback, the picture back where the playhead is. Item 26: a
  screenshot per step. The keyboard is free by reading — no handler eats Tab (`app.rs:3144-3154` only ends a gesture on it).
- **A13. What's new and the owner's check say what still needs the program's restart (tasks 5.2, 5.3).** The proposal's "What
  Changes" and the ADDED requirement do not carry D11's limit; on every machine where the preview shares the window's device
  (Vulkan, DX12, Metal — `app.rs:977-980`) a real loss of that device still ends in the crash window. His two rules of M8: "a
  state that makes the person leave his work … until it is built away, a check says so" (`docs/user-feedback.md:3323`), and "a
  state only the program can meet is said to be one, with what is recorded when it comes" (`:3322`).

### What stands as designed

- **D2's pauses and its limit** — the picture for the person: today the two kinds he met leave the picture off for the
  session; after it, at once and four times more a told wait, then the picture or honest words and a button. For the two kinds
  the five attempts are five failures (a rule once broken is broken again), each cheap on the display's device (`new_kept`
  compiles nothing, `app.rs:960-962`); "attempt N of 5" tells him how long. The numbers may stand; "about fifteen seconds" is
  a floor — five builds and five first frames add theirs, seconds each on a software adapter and for a headless base — task
  7.4 reads it. The blink is A3.
- **D3** — one body and two doors is ui-reach `:207`; a plain `egui::Button` is Tab and Enter; the button stands from giving
  up (or with no device) until the picture returns, in the bell as long as its entry; A3 makes it one look for a whole run.
- **D10, D11** — honest as far as reading goes.

## (3) The deltas against the main specs — by a script, by reading

- MODIFIED keeps all: "The GPU backend is honest; device loss is announced once" keeps its one scenario; "The preview's place
  says in words when no picture can come" keeps its seven, two byte-equal ("No device, and a Play waiting for the sound
  device", "A device that stands again"); "The GPU is the one executor; with no device there is no picture" keeps its four,
  two byte-equal. No scenario dropped; the "Why" of each is kept and grown.
- ADDED duplicates nothing: five titles, none in a main spec, none like-titled elsewhere. The button is said in the MODIFIED
  "The preview's place…" and in the ADDED — one is the place's text, the other the machine; right. Durability's "The log and
  crash report" (`openspec/specs/durability/spec.md:199-210`) lists the report's parts without "only"; the new section is an
  addition. Every scenario of the four deltas has a TEST line.
- The MODIFIED paragraph's end "Nothing of this touches the export, the compose thread or the notice, which is said once as
  before" lost its last clause, as it should — the notice is now said at the loss and once more at giving up; the ADDED says
  the second, the MODIFIED's title still says "once": a loss is announced once, a giving-up once.

## (4) The tasks, the first run's pictures, the numbers

- **The order stands** — tests red first, kt-gpu, kt-engine, kt-app, the words, the live, the rows and the runs, the archive.
  Missing: the apply's first commit is the design and the deltas with A1–A8; section 2
  gains the front's re-arming in kt-engine, the funnels, the build's door and `DeviceLost { message }`; 4.5 gains the block in
  the callback's thread (A4); 6.x gains the third scene or its reason (A5); t4652 may move with the button under the words
  (its block centred, not its text alone) — named in 1.15 if it does, not weakened.
- **What the first run of the apply shows the owner** (rule 26: a screenshot per step, under `target/live-out/<scenario>/`):
  (1) `live-check.sh device_recovery` green, and its steps in Russian at the default size — the picture before; the first
  moment: «Перезапускаем видеоустройство: попытка 1 из 5» with the button, the bell's notice with its button, the Performance
  line «FX: GPU перезапускается: попытка 1 из 5»; the picture back where the playhead stands; after the fifth attempt
  «Видеоустройство потеряно — картинки нет» and the button; after the click, the picture again; (2) one frame at 640 × 640 and
  one in the detached preview; (3) the journal of that run: the `GPU-LOSS` block and the `GPU-RESTART` lines with their times
  (task 7.4); (4) the centre's texts in order — one per state, none alternating (A3, t4667); (5) one sentence of what still
  needs the program's restart (A13); (6) his check rewritten (C32) and the new row, by his two rules.
- **The numbers are free.** t4659–t4672 (and t4673) are used nowhere in the tree's `src/`, `scripts/` and main specs; rows
  from 1213 are on no local branch, orch's highest being 1212.

## Not verified

No build and no run: the panic of the UI thread at a lost window device is by reading (no lost-device handling in egui-wgpu
or eframe 0.36.1); a real loss on a real card — nobody's machine here can make one, and D12 says so; the cost of an attempt,
the size of the block and the pauses are the apply's numbers (task 7.4). Where a run would tell, the apply's report says it.

## Re-check — the tip `ae42472059eb4b8fed68f197bcfcd44b8dd6ef0d` (sent with the order of 11:05) — 2026-12-21, 12:15

**Verdict: merge-ok `ae42472059eb4b8fed68f197bcfcd44b8dd6ef0d`.** One file, +4/−1 — `specs/ui-timeline/spec.md`: the three `PATH`
lines of F1, and the TEST line of "The device is lost and returns by itself" (`:119`) with the scenario's name and without its path.
Both guards of F1 and F2 are green: on the trial merge into orch `b1efff94` (clean, tree `c1984c2e`) six guards rc 0 and validate
76 of 76; orch `00460698` already holds the tip. Three advisories, all words of the new lines, for the apply with the main review:

- **F2 as I wrote it was broader than the guard.** `live-coverage.py` reads paths alone: `SPEC_LIVE = re.compile(r"src/scripts/live/
  ([a-z_0-9]+)\.py")` (`src/scripts/live-coverage.py:85`), and a name whose file is absent is dead (`:264-268`). Only `:119` carried a
  path; the names at `:88` and `:125` were never red. The author's one line is the exact fix; my three were more than the guard asks.
- **C1. A wrong letter.** The new TEST line ends "design, D8": the stand-in is D12 (`design.md:300-308`); D8 is the tests that stand
  and the ones that move (`:257`). `D8` → `D12`.
- **C2. The PATH of "No video device, and the button" now writes five attempts into the contract for a machine that has no device**
  — «the button, or Tab to it and Enter: "Restarting the video device: attempt 1 of 5", the button is grey while it runs». D3 says
  "looks for a device again as at its start", and at the start there is one look. With A11 (b): the press is one look under the words
  of no device, and this line says so.
- **C3. The PATH of "The source is said" begins with a step that cannot stand where the person is** — "the device is reset by its
  driver → the notice and the Performance line say that the video device was lost". On the window's shared device that reset is D11's
  crash and no notice comes; it stands on GL and for the headless device — the line says where. And "they say that it is the program's
  own error" quotes no word of D1: the person reads "a rule of the API was broken by the frame: …" — quote it.

A1–A13 of the main review stand as written.

## Re-check — the design's revision `71c0b4a1` (fx-graph's `video-device-recovery`, one commit on orch `be1eebf7`; seven documents, +768/−385) — 2026-12-23, 19:23

**Verdict: merge-ok 71c0b4a1 — the revision takes A1–A13 and C1–C3; tasks 1–8 may be applied after the orchestrator's word.** Each of the sixteen was read in the
document that claims it, not in the design's table alone. One question of the order is answered below (the kept title), and two advisories are words. On a full
export of the trial merge into orch `c57a5a83` (clean, tree `9d1a12d3`): the six guards rc 0, validate 79 of 79.

**Taken — by reading where each stands.**

- **A1** — the class walked to its end: D4's table has the stream front's engine and kt-engine's holder (`design.md:289`), the compute host's device (`:290`), the warm
  worker's shadow as a role of its own (`:291`), and `d3d12` said to have no row (`:294`); the video-plan delta's "The engines of a process are built again" names the
  front's holder re-armed, the shadow, and the compute host's device "not rebuilt by this requirement: its doors answer the loss" (`specs/video-plan/spec.md:82-93`),
  with t4673, t4674, t4675; telemetry's roles carry `compute` and `shadow`.
- **A2** — "there are more than twenty. The flag is read in four places" (`design.md:167-169`): the fifteen doors through `Inner::guarded`, every other poll of
  kt-gpu by its line, the doors without a `Result` by name, `with_device` → `try_with_device`, the thread `engine-build` before it builds (task 2.3); t4661 reads the
  sources "as the scanning guards do" (task 1.3); the delta's "No door SHALL go into a device so declared" (`specs/video-plan/spec.md:51-56`).
- **A3** — one text from the first sight to the end of the run, the number alone changing, no Loading, no blank, no scrim between the attempts; the button disabled
  through the builds and the pauses alike (`specs/ui-timeline/spec.md:34-44`, `:111-113`); five attempts counted from the first sight, a second cause said once in its
  own notice and starting no new count (`:99-101`); t4667 and t4670 hold it.
- **A4** — the block built by the thread that meets the loss, never a UI frame: D5 (`design.md:309-311`), the hooks of kt-gpu and kt-engine (tasks 3.5, 4.4), and both
  deltas say it as a SHALL (telemetry `:15`, durability `:11`); t4663, t4664.
- **A5** — the counters are the process's; `lost-for=K` loses the first K executors; `lost-at-rest=N` is the third value and the third scene of `device_recovery.py`
  (tasks 1.14, 6.1; D12); t4672.
- **A6** — `DeviceLost { message }` (`design.md:134`; the delta `:44`); the six copies move in the same task (1.18).
- **A7** — the thread `offline-engine` started by the machine at its first sight of a loss on `headless`, the front re-armed beside it (`design.md:366`; tasks 4.5, 4.7).
- **A8** — "A deferred out-of-memory is a loss, not a poison that stays" (D11, `design.md:465`); row 332 stays open on a real card, its note made true (task 7.1).
- **A9** — the nine sites with `what: "map"`, `"read"`, `"slot"`, the four after a poll that cannot fire, the bookkeeping's refusals with their site, the disk's error
  `what: "copy"`, `Validation` born at the scopes' pop alone (task 2.1; the delta's Why, `:59-65`).
- **A10** — the cites re-read: 153 cites of our tree resolve inside their files at `be1eebf7` (by my script, the short ones by their context; fourteen read by eye and
  right — `surface.rs:158` is the disk's `Validation`, `compute.rs:513` a poll's door, `arbiter.rs:506` `on_submitted_work_done`); the two into wgpu 30.0.0 are exact
  (`wgpu-core/src/resource.rs:1040` hands `MapAborted` to the mapping alone; `wgpu/src/backend/wgpu_core.rs:344-350` is `handle_error_fatal`, its callers at `:888`,
  `:1924`, `:3933`, `:4036`). D11's "C1, C2, C3, C10, C11 and C17 … C31 is the wand's check"; the six copies' lines; "77 of 77, 76 of 76, 79 of 79"; "twenty-eight
  rows" gone.
- **A11** — (a) the bell keeps the record, its button goes with the picture; (b) `preview.find_device`, one look, as at the start — in the delta (`:114-117`) and the
  scenario "No video device, and the button"; (c) `msg.video_fx_block_where` (task 4.2).
- **A12** — the checklist named for the buttons: 2, 7, 10, 14, 26 (tasks 1.8, 1.10, 1.13, 7.2).
- **A13** — "What still needs the program's restart is said" (the proposal `:109`; tasks 5.2, 5.3, by the owner's two rules).
- **C1** — the TEST line of "The device is lost and returns by itself" names D12 (`specs/ui-timeline/spec.md:130`). **C2** — the press is one look (`:150-153`). **C3** —
  the PATH of "The source is said" says where the driver's reset stands and quotes the words (`:147`).

**The order's question — the kept title.** The author is right to keep it, and right why: by OpenSpec 1.13.1 a MODIFIED block must carry every scenario the main
spec has — `openspec/dist/core/specs-apply.js:386-389`, "current spec contains scenario(s) not present in the modified block" — and this version has no rename of a
scenario (only `## RENAMED Requirements`, FROM/TO, for a whole requirement: `.claude/skills/openspec-sync-specs/SKILL.md:82`). What does not stand is the plan
"renamed at the archive" (the THEN's own last sentence, task 8.1): a hand rename in the main spec after the sync leaves the archived delta and the main spec unequal
— the rule a synced delta equals the main spec's text — and carries a condition of its own ("if no other active change carries that requirement's block"). The
conform shape needs neither: the old title is a KEY, and the old body is true under it before and after the change — the warning once, and no picture from THAT
executor ever again. So: the old scenario keeps its title and says only that (and the giving-up after the fifth attempt); the restart stands in a NEW scenario of the
same MODIFIED block, titled for it — "GPU loss — the program builds the executor again, and the picture returns". Then nothing false reaches the main spec, 8.1 loses
its hand rename, and the THEN loses its note about its own title.

**Advisories — words.**

- **A14.** `specs/video-plan/spec.md:30-33` as above: split the kept scenario; its THEN ends today with "it says the opposite of this body … and is renamed at the
  archive" — a note about the title inside the contract's THEN. Task 8.1's last sentence and D8's note go with it.
- **A15.** `tasks.md:6`: "rows from the next free row at the apply (1216 on orch `be1eebf7`)" — 1216 is taken since the night (the catcher's row); on the merged tree
  the rows stand to 1216 and the next free is 1217. The tests are right: t4659–t4675 are defined nowhere in `src` on the trial tree; t4676–t4679 are the catcher's.

**Not verified — what the apply's runs would tell.** Everything of D2's clock and D12's three scenes; the cost of an attempt (task 7.4); a real loss on a real card.
