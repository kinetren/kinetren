# Review: dot-memo-popups on orch — the port, 0761e429b74c1d4e1346b4f33c01520322887e54 (fx-graph's branch `dot-memo-popups-port`, four commits from orch `ec1929e5`) — 2026-12-21, 12:56

Reviewer: spec. Scope: a propose and its design carried from the branch `dot-memo-popups` (`adfa432e`, three commits over orch
`4c357d3b`, 2026-12-17) onto orch `ec1929e5` by content — `b04af065`, `e53167ba`, `7fde18c3` — and `0761e429`, which takes the
re-check's A7–A9 in words, refreshes the delta onto today's main spec and writes row 1213. Read against my two readings of
12-17 (`docs/reviews/dot-memo-popups-design.md`: merge-ok as a design, A7–A9), the order (`/tmp/kt-handover/
order-fx-graph-d-list.md`, section 1) and the code on the merged tree. A review by reading: no build, no test, no GUI; the scripts
below read only. Numbers were not taken. Orch's tip moved while I read — `13c21b98`, then `512821ab` (my own two commits); the
port's tip did not move.

**Verdict: merge-ok `0761e429b74c1d4e1346b4f33c01520322887e54` — as a PROPOSE (phase 2 waits for the orchestrator's word), with the
conflict in `docs/found-defects.md` resolved by rows: the file is `/tmp/spec-r62-dmp-8ui6Ui/fd-resolved-full.txt`.** The port is
the old branch's content to the line; A7–A9 are taken where each was asked; the delta keeps every scenario of the main spec of
today and neither of its two requirements is touched by another active change; row 1213 is A9's, five cells as its table's header,
and was free. No finding. Four advisories, all words.

## (1) The port, by content

- **Three cherry-picks and nothing else.** `git range-diff 4c357d3b..adfa432e ec1929e5..7fde18c3`: the messages carry "(cherry
  picked from commit …)"; the differences are context lines of `docs/found-defects.md` (its neighbours moved: 1197–1199 stand
  above, 1204 and on below). By a script that compares, per file, the lines each range adds and removes: 14 files on both sides,
  13 equal line for line (the change's folder — five files; `kt-app/CLAUDE.md`, 5; the five catalogues, 2 each; `app.rs`, 13;
  `reach_tests.rs`, 48); `docs/found-defects.md` — the same six lines in another place.
- **What stands on the port.** The change's folder whole. Rows 1200–1203 between 1199 and 1204. `kt-app/CLAUDE.md`: the bullet
  "All hints go through `KtApp::hint()`" says the status line alone and names t4613; item 10's clause for `app::hint_when`. The
  doc comments of `hint()` and `hint_when()` (`app.rs`): the door, its three blind sides, the picker's `axis_hint` (row 1201).
  t4613 (`reach_tests.rs:10601`): `CALLS_SEEN = 66` (`:10607`), `BARE_POPUPS = 7` (`:10610`) and the reader of the bare calls
  (`:10745-10767`). The five catalogues: `msg.preset_factory` with its reason (F5's words).
- **t4613 by hand, on the merged tree** — a replica of its reader by a read-only script: the files `font_tests::sources()` gives
  (90: `*.rs` under `src/`, none ending `_tests.rs`, each cut at its first column-0 `#[cfg(test)]`), comments stripped. It finds
  66 calls of `hint_into(` — the floor, exactly — and seven bare `on_hover_text(`: `ffmpeg_setup.rs:954`, `:978`,
  `fx_registry.rs:861`, `:873`, `morpher_editor.rs:138`, `node_editor.rs:1299`, `:1441`. The reader's own literals are not seen:
  `reach_tests.rs` ends `_tests.rs`. The port adds no line under a cfg predicate (walked by its diff).
- t4640–t4643 are used nowhere in the tree's `src/`, `scripts/` and main specs.

## (2) A7–A9 — taken, by letters

- **A7** (how `elided` comes out of `preview_cell`) — design D2, "How a caption's cut comes out of `preview_cell`", and task 1.4:
  one small struct — the `Response`, the `Option` it answers today, `caption_elided: bool` read off the galley it made — and the
  three call sites (`fx_registry.rs:843`, `:946`, `:999`) ask it the same way. What the advisory asked.
- **A8** (the fit of a hint's line in the five languages) — design D1 and task 1.1's second half: a unit check that lays each
  key's five lines against the strip's rect (`self.statusbar_rect`, `app.rs:3219`) and needs no hover; the longest named. The
  lengths read again from the catalogues today, by a script: `msg.preset_factory` ru 51 (es 50, en 46, ar 42, zh-Hans 13);
  `fx.delete_preset_hint` en 58 (es 55, ru 51, ar 37, zh-Hans 18); `fx.slot_hint` ru 67 (en 55, es 55) — as the design says.
- **A9** (a row for the catalogues that are not strict TOML) — design D6 and row 1213. By a script today: `tomllib` refuses each
  of the five — "Cannot overwrite a value (at line 1338, column 10)"; `en.toml:1313` is `[trn]`, `:1316-1318` its keys `kind`,
  `dir`, `shape`, `:1338`, `:1379`, `:1385` the tables of the same names.
- **The line numbers, read again on the port** — on the merged tree: the seven callers as above; `ffmpeg_setup.rs:954` and
  `:976-978` (the two callers), `:889` (`.width(560.0, [400.0, 120.0])`), `:348` (the mismatch line), `:782-783` (`short_hash`'s
  doc); `app.rs:10634`, `:10644` (`cut_name` 24 and 40), `:3219`, `:3318-3322` (the strip's plate); t83 at
  `layout_tests.rs:305-332`; `preview_cell` at `fx_registry.rs:518`, its caption `:609-629`. Twenty-four of the design's other cites
  were spot-checked with the word each names at its line (`node_editor.rs` 1273, 1286, 1299, 1305, 1325, 1441;
  `morpher_editor.rs` 130, 138; `fx_registry.rs` 843, 845, 946, 999; `gen_ui.rs` 1038; `program_ui.rs` 372; `track_window.rs`
  215; `bin_panel.rs` 1335, 1356, 1386; `timeline.rs` 6982, 7432; `toolbar.rs` 116; `masks.rs` 142; `prefs_window.rs` 289, 397) —
  all as cited.

## (3) The delta against the main spec of today

Two MODIFIED requirements of `ui-reach`: "One hint; an impossible action is an error; there are no layers over the interface" and
"The FFmpeg window tells what the download does, how fast, and where it went". By script on the merged export:

- No scenario dropped. Byte-equal to main: "A blocked move is an error with the address of the obstacle", "A hint's words are made
  on the frame that shows it", "Speed and time left are honest numbers", "During the download the window shows source, speed and
  time left", and "A folder that appeared meanwhile is kept, and the window says so" (t4802 — orch's since `4c357d3b`, brought into
  the delta by the fourth commit verbatim, with orch's three sentences of the paragraph).
- Changed as the design says: "There are no tooltips" (its PATH and the cause read apart), "Before the click the window says what
  will happen", "After the download the window says where it went, or why it did not", "The new texts are in every catalog and
  every font". New: four scenarios, each with its PATH and its TEST.
- No ADDED. Neither title is MODIFIED by any other active change (55 active on the merged tree).

## (4) Row 1213

- **What it is:** A9's row — the five catalogues are not strict TOML; where (`i18n/*.toml`, and their reader `build.rs`, which
  reads line by line); "OPEN — not ordered: the fix is a rename of three keys or three tables and their uses"; what a person
  suffers: nothing in the product. Found 2026-12-17, written as a row on 2026-12-21.
- **Five cells** — `#`, Item, Where, State, Verdict: the shape of the Internal table's header (`docs/found-defects.md:144`), where
  it stands after 1212.
- **It was free.** `git log --all -S'| 1213 |' -- docs/found-defects.md` finds one commit, the port's (11:38); orch's highest row
  was 1212 since `d5d47727` (10:45). The proposal `video-device-recovery` held 1213 in words alone ("Rows at the apply, from
  1213" — `proposal.md:85`, `tasks.md:5`, `:126` on orch); your order of the vdr design revision already moves it to "the next free
  row at the apply" (`/tmp/kt-handover/order-fx-graph-vdr-design.md:18`).
- **Its neighbours.** Rows 1200–1203, as written on 12-17, have six cells under the five columns, as 1205, 1207 and 1209–1211
  do (B1).

## (5) The trial merge into orch

`git merge-tree orch-26-11-01 0761e429`: a conflict in `docs/found-defects.md` alone (tree `9705f84a` on orch `13c21b98`; orch
`512821ab` adds my two review files and changes nothing of it). Resolved by rows, against orch's file:

- row 947's State cell by the port's — orch's 947 is the base's, so nothing of content competes: "… — the seven pop-ups are
  row 1200 (the change `dot-memo-popups`), the rest is row 1201 (spec's A5 on 6ab596b7)";
- rows 1200, 1201, 1202, 1203 after 1199;
- row 1213 after 1212 — both sides added after 1211 (orch its 1212, the port its 1213), which is the conflict.

The file: `/tmp/spec-r62-dmp-8ui6Ui/fd-resolved-full.txt` — 578 lines, orch's 573 and five more; `diff` against orch's:
`319c319`, `565a566,569`, `572a577`. Every other orch line stands in its order; the six rows are byte-equal to the port's. The
folder also holds `orch.md`, `port.md`, `base.md` and the two scripts.

## (6) On the merged tree

The export of tree `9705f84a` with the resolved file in place of the conflicted one (`/tmp/spec-r62-dmpx-XwAxJG`):
`openspec validate --all --strict` 77 of 77; six guards rc 0 — `features-index` (264 notes, 0 errors), `live-coverage`,
`specs-user-path`, `ktprompts-index`, `capture-guard` (27 allowed), `dist-check`.

**Orch's tip `38873da8`, after the body above was written** (the owner's answers of 12:20; one change archived,
`loop-play-latency-hold`; `docs/found-defects.md` changed in row 16's last cell alone). The resolution was computed again against
that file — the same three hunks, the same six rows; `fd-resolved-full.txt` in the folder is this one (the one against `13c21b98`
beside it). The trial merge into the tip: the same one conflict (tree `99addc50`). On a fresh export of that tree with the resolved
file: validate 76 of 76 (54 active and 22 specs), six guards rc 0.

## Advisories — words

- **B1.** Rows 1200–1203 carry six cells under the Internal table's five columns, as they did on 12-17 and as their neighbours
  1205–1211 do; on GitHub the sixth — what a person suffers — is not shown. Row 1213 has the table's shape.
- **B2.** `design.md:4` ("Nothing was built or run") and `:10` ("What the walk found (on 4c357d3b, by reading; nothing was
  run)") are 12-17's truth; the port's commit ran `cargo check -p kt-app --all-targets` and seven tests, its message says. One
  clause with its date — "at the port, 2026-12-21: cargo check rc 0, t4613 and the six catalogue guards green" — keeps the header
  true.
- **B3.** t4613's floor is exactly today's count (66 of 66, by the replica): one `hint_into(` removed anywhere before the merge
  turns the test red — as its comment says it should ("then the number is lowered by hand").
- **B4.** For the follow-up's brief (`/tmp/kt-handover/order-fx-graph-859-followup.md`): its parenthetical says 1213 is held by
  the proposal `video-device-recovery`; it is the port's row now, and the vdr order (`:18`) has it right — so that fx-graph does
  not write "1213 (vdr's)" in a comment.

## Not verified

No build and no run here: the author's numbers of the port (`cargo check` rc 0; 7 of 7 — t4613, t100, t125 twice, t128, t171,
t953) were not run again; the replica of t4613's reader is by reading. Phase 2's list stands as in the re-check of 12-17.
