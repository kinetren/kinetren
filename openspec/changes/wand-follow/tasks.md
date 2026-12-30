# Tasks: wand-follow

> Go 2026-12-08 (orchestrator), base orch `af0b536f`. Tests t4620–t4629, t4635, t4636 (features-slow's block t4620–t4639). The matcher is
> `point-tracker` D3's and is built here, in kt-fx `track.rs` (S1); point-tracker calls it.
> Stages, each a commit and its review: S1 (1.1), S2 (2.1), S3 (2.2–2.3, an event), S3b (2.4, a composition and a
> time-stretch effect — a track stays static, D8.2), S4 (3.x), S5 (4.x — D10, the owner's C33: after 3.2's live half).

## 1. The follow step
- [x] 1.1 kt-fx: the luma pyramid and ZNCC step of `point-tracker` D3 as one shared function; the region box template
  (D1.1), the colour re-find (D1.3), the lost rule (D1.4); t4620 (`src/libs/kt-fx/tests/wand_follow.rs`)

## 2. The path
- [x] 2.1 kt-model: `Seed.follow` (default true, written when false), the creation key (D2), the format by content; t4621
  (`src/libs/kt-model/tests/masks.rs`)
- [x] 2.2 kt-engine: half-spans from the keys (D2), the path cache with its key, the byte bound on the ledger
  (`WandPaths`) and the disk tier (D3, the folder's `Paths` tenant); the seeds at a frame read the path; t4622, t4622b
  (`src/libs/kt-engine/tests/wand_follow.rs`)
- [x] 2.3 the pass: a Background job with its own offline source, at-rest start, cancel and restart on an edit, the
  wait while playing said, the order and coverage, the export's wait and progress (D4); t4623, t4624, t4624b
  (the export: t4624b, the window's phase t4631)
- [x] 2.4 S3b (D9; the reviewer's three answers of 2026-12-17, `docs/reviews/wand-follow-s4-3.2-design.md`): a
  composition is a source. (a) kt-gpu: the pass's engine — a sibling of the offline engine of its own — and ONE door
  for the picture (`wand_read`, reached by the pass and the live plan alike through `VideoGpuExec`); kt-app and kt-cli
  hand it through one kt-gpu function; `park_offline_engine` parks it. (b) kt-engine, the composition: the nest's
  construction lifted out of `layer_src` into one function both call; the pass composes the instance's picture per
  frame of its own time with sources of its own, one composite and one readback, then a look at the stop and the
  build; the key = `instance_content` + the identities of the media the composition reads, nothing of the instance's
  timing (D9.2); the sub-plan reads the store and the pass walks the composition's own clips (D9.1); a source the
  pass cannot open → `unfollowed` with a reason. (c) kt-engine, the time-stretch event: one mapping for three asks
  (`clip_frame_keys`), the warp's span as the material window, the tick floored to the grid; `Unfollowed::TimeWarp`
  goes; the `TimeWarp` declaration's doc says the rule (D9.3). (d) the readers: the four editors and the overlay in
  D4's list (done in the design, D9.5). (e) an inner span's place in the pass: keyed and laid on its
  composition's grid, ordered by the root ticks of the instance nearest the playhead; an export lays the missing
  spans of each composition whose instance the range touches (D9.1). (f) i18n ×5: `follow_off_composition` changes
  its words, `follow_off_warp` goes, `follow_off_executor` is new (D9.7); t125, t100, t128, t171. **Red first:**
  t4627, t4628 and t4636 are red on the code before by construction (both owners are `unfollowed` today, and the
  sub-plan gets no paths) — shown so, then green. t4627 (`src/libs/kt-engine/tests/wand_follow.rs`: the instance —
  three frames within one analysis pixel, one readback a pass frame, under the composition's key; one case: the
  instance under Slowed reads the same path; needs a device: skips with its reason, red under `KT_REQUIRE_GPU=1`),
  t4628 (the time-stretched event: the same three frames, no composite and no readback, under the file's key, shared
  with an unwarped event, alive after a restart; the blend case; runs wherever a decoder does), t4636 (an event's
  wand inside a composition: the instance's three frames within one analysis pixel, no composite and no readback,
  the file's key — the review's F1), t4629 rewritten (unfollowed only without an executor; a track's wand reads
  nothing), t4635 (the key: inside re-lays, beside does not, two instances read one path, equal after a load);
  kt-app t4625's composition case flips (the switch on, the progress and "Lost at" as for a file). Measured on the
  heavy showcase: the pass's time a frame for an instance's wand beside a file's, the composites it adds, and the
  builds the second renderer adds (D9.4's numbers)
  **As built (2026-12-20, branch `wand-follow-s3b`; design D9.9).** (a) `kt_gpu::wand_engine()` — the offline engine's sibling in
  a `WAND` OnceLock beside the others, parked by `park_offline_engine`; ONE door `VideoGpuExec::wand_picture(plan, id)`
  (`resolve_plan`, `wand_read`; the trait's default says Unsupported), counted by `wand_pictures()`; the executor is a giver
  (`Config::executor`), asked only by a look that has a composition's span to lay. (b) `nest_plan` is one function (`layer_src` and
  `nest_plan_at`), `Compose` the pass's second renderer with a cache of its own, `composition_ident` the key as a function, and the
  store publishes what names a composition (`WandPaths::instance`). (c) `frame_tick` and `own_tick` take a key on the ruler to its
  frame; the window is `wand_paths::warped_range` — the warp's span as the plan's position has it, never below the file's first frame
  (t4808); the keys stay on the ruler. (d) as designed. (e) an inner span is laid on its composition's grid and read through the
  store in the sub-plan; its place in the pass is ordered by the root ticks of the instance nearest the playhead (`Job.tl`, through
  `ToRoot`), and an export lays the missing spans of each composition whose instance its range touches (`owners` with a range,
  `lay_for`). The last two are built and tested by nothing yet (design, "Not verified"; the review of 2.4, A7). (f) i18n ×5 as D9.7.
  **Red first, shown** (`src/target/fs-w24-red1.log`: the old skips put back in five places, each marked): t4627 "the instance's pass:
  the pass never finished", t4629 "the slowed event's pass: the pass read nothing", t4628 "the pass looked at the wand" (`None`),
  t4636 "the seed … is off the disc", t4807 "asked the span it could not lay again … 425 against 41"; t4635 with the media identities
  out alone (`fs-w24-buildA.log`): "a file relinked inside: the key stayed". **Then green, on a cold target** (`fs-w24-c1.log` …
  `c6.log`): `tests/wand_follow.rs` 11 of 11 and t4808 (12 of 12); kt-app t4625, t125 (both), t100, t128, t171 (6 of 6); the whole
  kt-engine and kt-gpu 884 of 884 (7 skipped); `cargo check --workspace --all-targets` (c3); `cargo clippy --workspace --all-targets`
  with nothing of this change among its warnings (c4); `scripts/windows-test.sh --check` (c6).
  **Under wine** (the orchestrator, 2026-12-20, `d885be5e`): the filter's 20 of 20 passed (t4622 and t100 leaky), but three passed by skip: t4627 and t4624b
  (the `windows` container has no Vulkan driver) and t4625 (through `no_device()`). So 17 of the 20 ran their bodies; the door
  `wand_picture` and the instance's follow are not verified on the Windows loader until the CI's `windows-picture` job (design,
  "Not verified").
  **Found on the way:** found-defects 1252 (fixed, t4807); the rescans counter of commit 3c47b462 stood above the FFmpeg window's
  strings and t125 read every `ffmpeg.*` key unused (R.49) — it stands in the file's test module now.
  **Measured (D9.4), on llvmpipe with the tests' disc — not the heavy showcase:** 1.0–1.5 ms a composed frame at 320×180 and
  6.3 ms at 1920×1080, the second renderer 55–140 µs. **Not measured:** the heavy showcase, a card, the builder-cost guard —
  the numbers the task asks for are owed where a card is.

## 3. Interface and close
- [x] 3.0 the opener: kt-app sets the player's `wand_follow::Config` (its sources' factory, the project's cache folder)
  and hands `ExportBackends::wand` to the render dialog and Save frame; the poster and the effect cells read the
  player's store; kt-cli's export/render and preview/pause-scan hand its opener — the offline-path walk of D4
  (spec-engine's N1 on S3)
- [x] 3.1 the row's switch, progress and lost mark (its hint says what to do: a key where the light changed, or a wider
  tolerance — spec-engine's N1 on S2: past the tolerance the colour takes no region and the seed is lost by D1.4), the seed path on the paused preview, i18n ×5; t4625
  (`src/apps/kt-app/src/mask_tests.rs`, PATH); live step in `wand`; the seed keyed at its click (`key_new_seed`); the
  overlay's seeds on their paths; the effect cells keyed by the store's generation (spec-engine's note on 3.0)
- [x] 3.1b (D8.4, D8.5; before 3.1 merges): the pass publishes `unfollowed` with its reason for a wand it skips; the
  row greys the switch and says why in its hover; a track's wand row's hover says it stands still and where tracking
  is made; one catalog key per reason ×5; t4625 gains the track case and a composition instance case
- [x] 3.2 idle check on the heavy showcase with a following wand on an event, a following wand on a composition's
  instance (the case that can ask work at rest, D9.4) and a static wand on a track (D8.2: no pass work for any of
  them, no repaint from any); t4626; live `idle` takes the three wands. With it spec-features' advisories on 3.1
  (3a94fdaa): A1 the paused path's polylines memoized per revision (D5 promises no allocation per repaint), A2 the row
  keeps the width of "…100 %" and of the lost mark so it does not wrap and unwrap while the pass lays (rule 3), A3 the
  effect cells take the store's generation only for a scene with a following wand
  **As built (2026-12-20, branch `wand-follow-s4`) — the harness's half; the live half is owed.** t4626 (`src/apps/kt-app/src/idle_tests.rs`, the
  scene `wands_scene` of `mask_tests.rs`): a following wand on the event, one on a composition's instance and a static one on a
  track, laid, the instance's mask row open, the pointer over the paused picture — the pass reads no frame, no picture is
  composed, the row shows no percentage, no frame is asked (t4626 is a guard — its one red was its scene's autosave clock, cured by
  marking the project saved); t4626b the same for a wand whose span the pass gave up
  (found-defects 1255 — red first: the row asked a frame every 250 ms). A1: the paths' shapes are built once per revision,
  generation, frame and view (`wand_path_drawn`; cloned at each draw — found-defects 1259). A2: the row keeps the width of "…100 %" and of the lost mark. A3: the
  effect cells' key takes the store's generation only in a project where a wand follows (`Project::follows_a_wand`). With
  it found-defects 1256: the OTIO envelope is v22 when a seed is switched off (t4809, red first). **Owed:** the live `idle`
  with the three wands on the heavy showcase, and D9.4's numbers measured on it — the task stays open until they are in.
  **As built (2026-12-22, branch `wand-follow-s5`) — the live half.** The pass made visible first (design D9.10): three counters with their
  time, `WandFile`, `WandReel`, `WandBuild` (t4810, t4812); `kt-cli showcase --wands` makes the scene — a following wand on the longest plain
  cut of a file, one on the instance under the playhead at open (t4811: red first on the rule "the first instance", which put the wand on the
  intro 20 s away from the cursor), a static one on the first video track; the live scenario `idle_wands` (`src/scripts/live/idle_wands.py`)
  waits for the counters, prints D9.4's line, holds that the frame under the playhead is shown, opens the instance's row, sweeps the pointer and
  rests over the whole list. Rows: 1258 fixed (the cache holds the `Arc<Project>` and compares by identity), 1259 fixed in its first two things
  (a memo per wand, up to eight kept; the clone at each draw said in the comment and here); its third — the row lays out its two longest strings
  every frame it is drawn — is row 1268, open and said; 1257's words are in the row.
  **The runs.** (1) g1 red by the scenario's own step 2 — the wand on the intro, not on the instance under the cursor; cured in the showcase,
  t4811. (2) g2 and g3 green — over a BLACK preview: the screenshot of the row and the dump said `picture: false`, the probe `preview.loading`
  standing, the `preview-compose` thread at 0 ticks; a diagnostic run (one `eprintln` at every "frame not to be had" of the pass — never
  taken) showed the pass laid and kept every span. By reading: two names for one span when a key stands off the frame grid (found-defects
  1266, D9.11). (3) The scenario holds the picture; t4825 red on the old naming, green after the cure (`video::inner_tick`); the final run g4
  green WITH the picture — its line of D9.4 is the design's. (4) The RED variant of the rest check: the pass's park at rest taken out (the
  thread looks again five times a second) — the scenario went red at its first wait, by the program's own rest word: "still working after
  300 s of a pause … not at rest: ['wand-follow']"; the variant reverted, the file equal to the saved copy, the next run green.
- [x] 3.3 What's new (the line of D9.7, corrected by the review); F-MSK-010 verdict (the card's Cons line is
  corrected already; `status`, `tests` and the verdict with the code); the owner's row that cites H23 (its words in
  D9.7, numbered by the orchestrator — `docs/owner-checks.md` has C rows only, and C20 asks of a track's wand what
  D8 made still); the OTIO lost-list row
  **As written (2026-12-20, branch `wand-follow-s4`).** What's new: D9.7's line stands as its own bullet after the
  wand's (`docs/guide/whats-new.md`), and the wand's bullet is stage 28's again; its words are the catalogue's
  (`follow`, `follow_pct`, `follow_lost`, `loading` of `en.toml`) and the time is `format_timecode`'s. The card
  F-MSK-010: `status: done`, `we_have: yes`, `tests` with all the change's tests, t4626 and t4626b included; the verdict
  says what a card has not measured. The owner's row is C31 (the orchestrator, orch `02208dbc`; C20 closed as
  superseded). The lost list: a row of its own after `magic-wand-mask`'s; writing it found that the envelope's version
  is not raised for `Seed.follow` (found-defects 1256). With 3.3 the review's advisories of 2.4 are closed in words: A1
  (the count's rule is the pass's — kt-engine's note, D9.9, row 1254), A3 (closed by t4626 and t4626b), A4 (t4625
  skips under wine too — 17 of 20 ran), A6, A7 (the two built and untested things, under "Not verified"), A8 (a working
  tree, not a commit); A2 is row 1255; A5 (D9.4's numbers on the heavy showcase) is closed by the live `idle_wands` of 3.2 — D9.4.

## 4. The wand's state as the person sees it (D10 — the owner's C33 of kkt-26.12.20; revision 3)
The design of 2026-12-22, documents only; the code is a stage after 3.2's live half (s5). Tests t4817–t4824 (features-slow's
block); each red on the code before by construction — the words and the line do not exist, and a frame past a cut holds Loading.

- [x] 4.1 the row (`src/apps/kt-app/src/masks.rs`): a track's wand's switch greyed and its line "Stands still"; a wand not followed —
  the switch greyed, the line "Not followed" in the error style, the sentence on hover; a stopped span — "Stopped at …" in the error
  style with the click; the row as high with a line as without (the reserved width measured by the longest name, the stopped
  mark's, taken once — rule 3); the catalogue ×5 (t125, t100); t4817
  (`src/apps/kt-app/src/mask_tests.rs`)
- [x] 4.2 Loading's word (K2; `src/apps/kt-app/src/app.rs`, where Loading's one text is chosen): a frame that waits for a following
  wand's path says "Loading… — tracking the wand's region: N %", after the sound device's wait and the catch-up; the probe
  `preview.wand_tracking`; t4818 (`src/apps/kt-app/src/mask_tests.rs`)
  **As built (2026-12-28, branch `agent-wandfollow-1`).** The word is the THIRD choice of the place's one text
  (`draw_preview`'s scrim: the sound device's wait, the catch-up, then this, then Loading's own word — the order the
  design puts them in). The walk is the model's facts and ONE snapshot of the published map per repaint:
  `KtApp::wand_wait_pct` takes `WandFollow::states()` (the door the task names — added to kt-engine beside
  `mask_state`, one lock for the whole map), holds only a wand whose event holds the frame on screen and whose state
  is TRACKING (`unfollowed` none, not laid, not given up — a frame a laid or gave-up wand explains carries no word),
  and its percentage is the pass's own `Progress`. The key's tick is the frame's (`preview_key`), the probe
  `preview.wand_tracking` notes the scrim's rect. i18n ×5 (`preview.wand_tracking`, at most 160 characters — build.rs's
  gate); t125/t100/t128/t171 in the whole kt-app run. **Red first:** t4818 failed on the code before
  ("the scrim never said the wand's wait", 1 run 0 passed of 1), then green (1 passed of 1) — the test holds the word's
  presence and plain Loading's absence while a `SlowDisc`-slowed pass lays (the state-setting of the catch-up and of the
  device's wait is t2415's and t3673's documented form; the tracking state is the scene's own), the catch-up's and the
  device's words keeping their places before it, and nothing of the wait standing once the picture came.
- [x] 4.3 kt-engine: a span the pass gives up is laid to its cut and marked lost from it (`lay` fills the rest of the span with lost
  samples at the last good position and keeps it, not in the folder; the look publishes `laid`, `given_up` and `lost_at` = the cut;
  the gave-up set keeps a copy of the samples against the memo's drop); t4807 rewritten to the new facts, t4822
  (`src/libs/kt-engine/tests/wand_follow.rs`) — red first: today every frame past the cut asks a path and holds Loading
  (found-defects 1265)
- [x] 4.4 the picture's corner line (`src/apps/kt-app/src/app.rs`, beside the frame save's chip; `src/apps/kt-app/src/save_frame.rs:507–534`'s
  place and style; the probe `preview.wand_state`; `WandFollow::states()` gives one snapshot of the published map a repaint): lost,
  stopped, not followed — in the error colour, elided, whole on hover, a click where there is a place to go, above a running frame
  save, in the detached preview too; t4819, t4820 (`src/apps/kt-app/src/mask_tests.rs`)
  **As built (2026-12-28, branch `agent-wandfollow-1`; wand-rework W3/W4's loss line `draw_wand_corner` reconciled into D10's states
  walk).** `draw_frame_saving` answers the chip's rect (`Option<Rect>`) and `draw_wand_corner` takes it: the wand's lines stack ABOVE
  the running save's chip while both stand, the lowest where the single one stood. The walk is ONE snapshot of `WandFollow::states()`
  (the door 4.2 names) — every looked-at wand whose state stands on the frame on screen: a refusal (the cause's whole sentence)
  stands while its event takes part in the SHOWN frame — the key's cell `[key, key+step)` (a seek quantizes to the audio grid and
  can land a couple of ticks before an event whose first frame straddles the cell; the line must not blink there); a loss and a stop
  stand inside their run (`state_at_frame`, the click seeks the run's start; a refusal's line has no place to go — the bell's button
  has). Three lines at most, the third ending "+N"; `elide_galley` to the picture's width, whole on hover (`hint_when`, no per-frame
  allocation); the probe is `preview.wand_state` — each line's own rect (wand-rework's `wand.corner` renamed; `wand_flow.py` and
  t4858 moved with it), the edited wand's instrument panel (`wd.*`, the coverage guard's row) stays beside. Drawn where the chip is
  drawn, so the detached preview carries it. **Red first by construction** (the design's table: the keys, the probe and the walk do
  not exist on the code before — the edited-wand-only line could not stand for another event's frame): t4819's scene guard cannot
  pass there. **Green solo** (2026-12-28): t4819 1.2–3.0 s over three runs.
  **The shown filter (2026-12-30, the branch's review; D10's "on the tracks that are shown"):** the walk now reads
  «shown» as the composite's own rule from the model facts (the engine's `silent_lane`, the plan's silent skip and
  its alpha weights; the composite's FOREGROUND is the smaller lane number — `video.rs`'s composition order): a
  hidden track, a zero track level and a whole piece in front (a lower-lane event at full levels, Normal, maskless,
  no transition window on it, the identity geometry, pixels the model promises opaque) hold no line, and an event
  inside a composition is asked through the chain of instances standing over the frame; the reading errs by hiding
  — the row and the bell carry the cause meanwhile, and the line never stands over a foreign frame
  (`save_frame.rs`, the walk's own helpers; `wand_wait_pct` keeps no filter by design — the frame waits for THIS
  wand's path). t5440–t5443 (`mask_tests.rs`): red on the lines before (0 of 4 — the line stood over a muted
  track, a zero-level track and a whole covering piece), green after (4 of 4, 2.3–6.5 s). The first live
  `wand_states` run under the filter caught the direction read backwards (covers looked for a HIGHER lane, the
  timeline row's order, and the showcase's background lane hid every line — the red folder
  `wand_states.red-20261230-234658`); the direction is the composite's, and the rerun is the eight steps green.
- [x] 4.5 the bell: one Warn when the pass finds a wand not followed or stopped — `notice.wand_stopped`,
  `notice.wand_not_followed` ×5 — with the button "Go there" (a `NoticeAction` of its own: the playhead to the frame, the event
  selected); said once per finding and again when it comes back; a loss not noticed; nothing of a wand's state in the status line
  without a hover; t4820, t4821, t4823 (`src/apps/kt-app/src/mask_tests.rs`)
  **As built (2026-12-28, branch `agent-wandfollow-1`).** `KtApp::wand_bell_watch` in `draw_all` (a frame is the drawing; the
  harness draws the same body): ONE snapshot of the map a frame; ONE Warn per finding, pushed through `push_notice_action` with
  `NoticeAction::GoThere(clip, at)` — the notice window's button seeks the frame and selects the event (the row is not opened).
  Said once per finding (`KtApp::wand_said`, by event, mask and cause) and again only when the finding is GONE in the design's own
  terms — the published state resolved (`laid`, no `given_up`, no refusal), never on a re-look's transient tracking frame (the pass
  re-trying the SAME facts is not the finding going); a wand off the model is forgotten, and a look in flight for a since-removed
  wand says nothing (the finding must belong to the current project). A loss is not noticed; nothing of a wand's state in the
  status line (the notice is the bell's alone; the hovers keep theirs). The button's probe names the event
  (`notices.go_there.<clip>` — two findings in the bell at once are two buttons with one label). **Red first by construction** (the
  keys, the action and the watch do not exist on the code before). **The cured reds of the first solo runs** (2026-12-28, all real,
  none load): t4820 — two of the scene's wands stop at once, `get_by_label` met two "Go there" buttons (the per-event probe); the
  comeback's wait read `laid` off the stale gave-up fill (now waits for the resolved state, both wands), and the seed's own frame
  may still carry the tracker's own loss line on this synthetic ramp — the test holds the STOP's words gone, not an empty picture;
  t4821 — the line was read two steps after the seek with no settle (the display frame had not landed) and the button's assert met
  the seek's audio-grid snap (within a frame of the event's start); t4823 — with two stopping wands the comeback's say cannot
  collapse into the last line (the scene now holds ONE wand's bell story: the instance's wand taken off before the first frame),
  and the re-look flap re-armed the bell (the resolved gate above; the comeback shown by the ×N collapse — repeats 2, one line).
  **Green solo**: t4820 6.1–7.4 s, t4821 4.9–15.9 s, t4823 1.2–7.5 s over the runs; the six together 6 of 6.
- [x] 4.6 the corner line at rest: no wake, no repaint, no frame asked for it (found-defects 1255's rule, for the line); t4824
  (`src/apps/kt-app/src/idle_tests.rs`)
  **As built (2026-12-28, branch `agent-wandfollow-1`).** The walk draws at a repaint that came for another reason; it asks no wake
  of its own. t4824 (`idle_tests.rs`, `alone::own_process!`): the playhead inside the stopped run, the line standing, the program's
  next repaint past an hour; the same scene with the playhead before the run measures the same rest. The wand scenes' rest was
  already guarded whole (t4626/t4626b: no pass work, no composed frame, no repaint with the rows open); t4824 holds the same for
  the STATES walk's line — the new drawing of 4.4. **Red first by construction** (the test
  is new; on the code before neither the probe nor the walk exists). **Green solo**: t4824 7.3–20.1 s over three runs.
- [x] 4.7 the live scenario `wand_states` on the showcase with wands (s5's `kt-cli showcase --wands`), on copies of the sources it
  touches: eight steps, a screenshot each — the owner's evidence (C33; checklist 26); with it the What's new sentence (D10) and the
  owner's row C31's sentence, the card's line
  **As built (2026-12-30, branch `agent-wandfollow-1`) — THE EIGHT STEPS WALK; THE STOP'S BELL LINE IS OWED (found-defects 1523).**
  `src/scripts/live/wand_states.py` (committed on this branch): the eight steps of D10 on the showcase with wands, on COPIES of the
  sources (the pool's files and the owner's media untouched). The fixture of steps 1–4 is ANIMATED NOISE (`wand-states-noise.mp4`,
  the pool's own way): the delta's step-3 loss made certain the way D10 names first — the wand's own tolerance narrowed until the
  colour takes no region (a "leaving object" fixture cannot promise where the showcase's random cuts fall, and a FLAT patch keeps
  matching the seed's colour at any tolerance). The scenario picks the main-lane cut and the whole second where the cut is the
  TOPMOST on the picture (the dump's clips; an upper track's solid piece would take the seed), verifies the mottle on the screen,
  arms the tool from the preview's menu with the noise clip SELECTED (the controls' own word names the need), clicks the seed, and
  verifies by the region's contour or the ring; the words are read during a ring NUDGE (the pass lays again while the row stands in
  view); the loss is the ring dragged onto the seed; the track's row opens from the row menu's "Properties…" (the TITLES row — the
  showcase's static wand's track); steps 6–8 rename a composition's inner file away and back (the bell's refusal, its "Go there"
  button by the event-named probe) and truncate the file wand's copy at the section's half (the stop, ffprobe-computed). The rides
  are IN (the What's new sentence, C31's sentence, the card's line — commit 7b6814f38).
  **What the runs PROVED** (ten passes; the red folders keep the screenshots): the wand is made on the noise cut's own fx window
  (the lane fix — the showcase's first video row is TITLES, the noise cuts live on MAIN), the seeds and the ring stand, the corner
  line carries the Lost sentence, the row's red word, the refusal's line, the "Not followed" state, the bell's "Go there" button
  works ("the button went to the instance" passed), "the lines went with the cause", "a refused wand waits for nothing", "the
  picture is shown past the cut".
  **What the runs of 2026-12-30 cured, each a finding of its own** (the walks of ten more runs; the red folders keep the evidence):
  the arm is its own gate now — the picture's menu given three right-clicks and the armed overlay (`mask.picture`) verified before
  the seed's click, a bare click being the transport's play/pause; the wake for a published edit presses the clip's OWN body on its
  OWN lane and clamps to the timeline's own right edge (`timeline.right` of the geom dump — the meters' panel takes the rest of the
  window); the fx and track windows close before the next step's reads (the per-window `masks.row.0.*` probes share names, and an
  open window takes the next step's timeline gestures); the event's “Effects…” menu is verified before anything is clicked in it;
  the words of step 1 are read at the cut's FAR end (a span lays from its key outward — the key's own frame is laid first) on a 4K
  noise fixture: the screenshot of the 720p try shows the row's “Lost at 00:00:10.426” — at the analysis 960×540 the per-pixel
  noise is bare grain, the tracker loses the seed at once, and a LOST wand holds no word at all; from 4K the analysis sees an
  averaged mottle the tracker follows and the lay is seconds long; every editing drag releases the pass's gesture gate the way the
  person's own gesture does — a seek to a moment no wand's span covers composes complete and runs the preview's frame path that
  closes the gate; step 6 renames the sources by the RESOLVED truth (the instance's overrides resolve the reel's clip to a file the
  doc's reel does not name — the pass's own opens, printed by a temporary diagnostic, named it), and step 8's truncation cuts a
  faststart re-mux of the pool's 12 s files (an index at the tail dies with the tail; a source that cannot open refuses nothing).
  **Where the walks stand:** steps 1–7 green whole (the word, the laid row, the loss line and its hover, the track's row, the
  refusal's line and row word, ONE notice with the event-named button going to the instance, the file back with nothing said
  again), and step 8's corner line with the stop and the picture past the cut. **The one open question:** the bell never says the
  stop — the verbatim dumps of the bell's list across a 45 s wait (with the D4 pause wake in between) hold no stop line while the
  stop's corner line stands on the same frames; recorded as found-defects 1523 — the tick waits for it.
  **FOUND-DEFECTS 1523 CLOSED (2026-12-30, the same session):** the corner line of step 8 read "Lost at …", not the stop — the
  bell was innocent. The holder answers the ticks past a cut with its last frame (`kt-ffmpeg` `frame_for`'s EOF hold,
  render-speed-no-card D1), so no tick was missing, no span was cut, and the pass laid the whole span with the tracker's losses
  past the cut. Cure: `MediaSource::video_end()` (the pictures' real reach, the packet scan's last video packet plus one frame) —
  the pass (`FileFrames::read`, and `Compose::fill` for a composition's inner files) leaves the ticks past it unanswered, the span
  is laid to its cut, and the stop is said — the row, the corner line and the bell's one Warn with the button. t5420
  (`src/apps/kt-app/src/mask_tests.rs`); the scenario's step 8 green whole, one notice naming the stop and its button going to
  the cut's frame. The branch's review found beside it and the same commit cures: the bell's forgetting stood after the
  empty-map early return, so a wand off an EMPTIED map was never said again when it came back — forgotten on the empty map
  too (t5421).
- [ ] 4.8 `src/scripts/finish.sh` (orchestrator), version in the report
