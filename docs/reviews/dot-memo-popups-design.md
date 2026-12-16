# Review: dot-memo-popups — the design before anything is built — 37c92b80482b965ddeb8f9085aaa1f2153c8504f (fx-graph, on orch 4c357d3b; with 71d1bdee)

Reviewer: spec. Scope: the propose phase of the change `dot-memo-popups` — `git show 37c92b80` (five files under
`openspec/changes/dot-memo-popups/`) and `git show 71d1bdee` (my advisories A1, A2, A4, A5 on 6ab596b7 as text: two
rows, kt-app's CLAUDE.md, `hint_when`'s doc, t4613's constants and reader). Read only; nothing built or run. From an
export of the tip, no checkout: `openspec validate --all --strict` is 92 of 92. egui 0.36.1 and epaint 0.36.1 were read
from the registry. Line numbers are the tip's; `design.md`, `spec.md`, `proposal.md` and `tasks.md` are the change's
own files.

**Verdict: НЕ merge-ok 37c92b80482b965ddeb8f9085aaa1f2153c8504f as a design — not "builds allowed" yet: five things in
the design's files (F1–F5), each small to close.** The direction holds and nothing is to be redrawn: the two hints and
the cut names go to the status line, the hash becomes a text one can copy, t4613 holds the door. What is missing is
one class walk completed (F1), a check that is the place's and not the old pop-up's (F2), one decision on the hash's
line written the same in four files (F3), and two sentences of the delta made true (F4, F5). 71d1bdee is right as
written; its test edits are unbuilt, as its message says.

## What holds

- **One door, seven callers — true.** At the tip, over the whole of `src`: `on_hover_text(` is the only tooltip door
  the product calls — `ffmpeg_setup.rs:870`, `:894`; `fx_registry.rs:861`, `:873`; `morpher_editor.rs:138`;
  `node_editor.rs:1299`, `:1441` — and no other door (`on_hover_ui`, `on_disabled_hover_text`,
  `on_hover_text_at_pointer`, `Order::Tooltip`) and no other crate has a caller.
- **They open nothing — true.** `theme.rs:129-130` sets `tooltip_delay = 1.0e6` and `tooltip_grace_time = 0.0`; egui
  0.36.1 opens a tooltip only after that stillness (`containers/tooltip.rs`). So the two hints were shown in no
  language, and row 947's "a Tooltip layer when hovered" was not true.
- **The owner's bar is met in direction.** Rule 10 (`src/apps/kt-app/CLAUDE.md:387`): one hint, in the status line.
  What Delete does belongs in a hint by his own decision (`docs/user-feedback.md:860`: "deletion warns about this
  with a hint"); that hint was shown nowhere, which is the unfinished item he cried about (`:62`). The ban stands
  (`:573`), and the reconnaissance was "not for a return of popups" (`:588`): D5's rejections are right.
- **The delta's form.** Both MODIFIED requirements carry every scenario of the main spec (`openspec/specs/ui-reach/spec.md:182-201`
  and `:1401-1444`) and the new ones after them; each new scenario has its PATH and its TEST line.
- **D3's reading of egui.** A read-only `TextEdit` selects nothing (`widgets/text_edit/builder.rs:295`: "neither edit
  or select it"), so refusing it is right. A `Label` with `selectable(true)` overrides the style
  (`widgets/label.rs:141-143`), senses click and drag and takes no focus (`:161-166`), and a double-click selects a
  word — for a hash, the whole of it — a triple-click the paragraph (`text_selection/text_cursor_state.rs:68-73`).
- **71d1bdee.** Rows 1200 and 1201 say what is true; kt-app's CLAUDE.md has the bullet in "UI texts" and the clause in
  item 10. `BARE_POPUPS = 7` and `CALLS_SEEN = 66` are the counts I had from a scratch replica of t4613's reader on
  4c357d3b.

## F1 (blocks the build) — the class "a name too long for its place" is walked through the helpers only

The design says the person's class is wider than the door (`design.md:21-22`) and then walks the callers of
`elided_name`, `node_name` and `elide_galley` (`:24-32`). Two things stand outside that walk.

**(a) The preset's name has a second form, and it is not named.** With the thumbnail service up and a video preset,
the picker draws the preset by `preview_cell(ui, &mut preview, &chain, "", &r.name, ..)` (`fx_registry.rs:843`): the
name is the caption under the picture, laid out to `CELL_DRAW_W` with an overflow character (`:606-628`). The button of
`:845-851` is the other form — no preview, or a preset without video. The design's table names the button alone
(`design.md:28`, task 1.3). One `hint_into` on `resp` serves both (`:828`, `:851`); the check is not the same for them.

**(b) Six places cut a person's name without the helpers.** Each needs one line in the table with where the whole
name is readable today, or "here":

- `masks.rs:142` — a mask's name, `chars().take(18)` by hand, beside a catalog hint (`:144`).
- `toolbar.rs:116-127` (`cut_name`, a second helper, though its own comment says "one truncation helper for all
  places", `:115`) — a crumb's name at 18, painted (`:293-298`), so no Response and no hint; `app.rs:10578` and
  `:10588` — an event's label on the timeline at 24 and 40.
- `fx_registry.rs:606-628` and `fx_thumbs.rs:613-622` — a cell's caption under a picture (an effect's catalog name, a
  preset's name).
- `timeline.rs:6982-6991` — a lane's label (`LANE_LABEL_MAX_W`).

Item 7 says the helper is one for all places (`CLAUDE.md:384`); the first two are a second rule by a count of letters.

Of the two the table leaves "not read one by one" (`design.md:32`), I read both, so they are decided:

- a bin card's caption (`bin_panel.rs:1335`) is readable: its hover hint carries the whole path (`:1356`) — reachable,
  left;
- "a folder in Preferences" (`prefs_window.rs:289`) is not a folder: it is the caption of a controls-style tile, a
  string of the catalog (`:268-290`) — not a person's name, not of this class.

## F2 (blocks the build) — the check is the old pop-up's, not the place's

`design.md:49`: "The length check is the popup's own (`chars().count() > SLOT_NAME_CHARS`, 22)"; the scenario's WHEN
says the same (`spec.md:35`). But a chip is cut by width: its name is laid out to `inner.width() - 58.0`
(`node_editor.rs:1411`, `:1413`) of `CHIP_W = 124.0` (`:55`) — about 66 points, about ten characters at the Button
size — and `node_name`'s own doc says it is "with the node's width instead of a count of letters" (`:2051-2052`). A
head: `HEAD_W = 168.0` (`:48`) less 28 (`:1273`), about twenty characters. `elided_name` is a width too, that of
twenty-two 'M's (`widgets.rs:2386-2394`): a wide name of twenty letters is cut, a narrow one of twenty-four is not.

So "Chromatic aberration" (19) is cut on every chip, and by this design stays unreadable; the three pop-ups this
change replaces covered only the names over 22. The class the scenario names — "a name too long for its place" —
is larger than what the check lets through.

What to do: the check is "the label was cut", measured, for all five sites — the rule item 7 already gives ("measure
`layout_no_wrap` + `galley.size()` and decide", `CLAUDE.md:384`; the helpers at `widgets.rs:2339-2345`); the scenario's
WHEN reads "is cut with an ellipsis"; and t4641 holds a name under 22 characters on a chip, which is red on the
design's own condition.

## F3 (blocks the build) — the hash's line: four texts disagree, and by arithmetic the window grows

- The scenario: "one line of 64 hexadecimal characters that never wraps and never grows the window" (`spec.md:97`).
- The design: "If it does not fit at 400, the window's least width grows to hold it — one number, measured in phase 2"
  (`design.md:66-68`); the proposal and task 2.1 say the same (`proposal.md:50-51`, `tasks.md:17-20`).
- The window today: default 560, least 400 (`ffmpeg_setup.rs:805`).

The "if" is a certainty at any size a person can compare a hash by. The interface loads egui's default fonts and sets
no text size of its own outside the graph (`icons.rs:110`; no `text_styles` elsewhere in kt-app's sources): Monospace
is 13 points (`egui-0.36.1/src/style.rs:1421`) in Hack (epaint's default for the family,
`epaint-0.36.1/src/text/fonts.rs:540-548`; 0.6 em), so the line is 64 × 13 × 0.6 ≈ 500 points — not "about 460". A
400-point window has less room than that by any margin: the least width goes from 400 to about the default, and the
window can no longer be narrowed. Only at 9 points (≈ 346) does the line fit at 400, and the design names no size.
That is item 29's matter
(`CLAUDE.md:424`: guards t779, t1125, t1127 and the live `forms` scenes), and this window's own earlier decision: "the
body must not widen the 560 px window" (`openspec/specs/ui-reach/design.md:316-317`).

What to do — choose one and write it the same in the four files:

1. **(Recommended.) The program's own form for data a person copies**, from Preferences' code row
   (`prefs_window.rs:397-408`): a selectable monospace label beside a **Copy** button. Its words are in the five
   catalogs already (`k::controls::code::COPY`, `HINT_COPY`), so the cost the design counts against a button
   (`design.md:60-61`) is not there. The label may then wrap at 400 — the button puts exactly the 64 characters on the
   clipboard — and Arabic needs no exception: there the label stays unselectable, as the style's rule says, and the
   button copies.
2. One line that never wraps: then the least width is a number, measured, written into the scenario and D3 in place of
   "never grows the window", with item 29's guards run at the new least.

## F4 (blocks the build) — a rule is added whose class is not walked

The delta adds to the requirement: "and data a person must copy is a text that can be selected" (`spec.md:5`). The
design does not walk that class, and its first members are in the window this change edits: the mismatch line carries
the two whole hashes in a plain label (`ffmpeg_setup.rs:318`: "checksum mismatch: expected …, got …", listed by the
failure state), and the destination and the installed folder are paths (`:871`, `:892`). Archived as it stands, the
requirement is broken by its own window on the day it is written.

What to do: walk it in the design — hashes, paths, codes a person must copy (the Preferences code is in it, and is
done) — and take each or name it with its reason; or narrow the sentence to what the change does ("the hash the
FFmpeg window checks is a text a person can select").

## F5 (blocks the build) — the scenario promises "why"; the words say "what"

`spec.md:30`: the status line shows "why the factory preset has no menu ("factory preset")". The comment at the site
says the same ("the hint says why", `fx_registry.rs:858-859`), and item 33 is the owner's rule — "a text says what the
person cannot see" (`CLAUDE.md:432`). "factory preset" (`i18n/en.toml:1156`) names the kind; the reason is in the
comment: such a preset is not renamed or deleted. The string has one use (`fx_registry.rs:861`).

What to do, one of the two: the words get their reason here — one string, five catalogs; the catalog and font guards
are the change's own (`spec.md:89-93`); or the words stay and the THEN says "that it is a factory preset". This is not
a question to pass to the owner: item 33 is his answer already.

## The five questions

1. **D1's words.** Here, not later — F5.
2. **`<name>: <hint>`.** Right, and the name first. The status line is one unwrapped line whose plate is clamped at
   the strip's left (`app.rs:3308-3312`: "a long hint quietly overwrites the metrics on the left"): what a line too
   long loses is its tail. Name first, the tail is the slot's own hint, which every chip whose name fits still shows.
   Say in D2 what happens beyond the strip's room: the name alone. The reconnaissance's "one line of ≤160 characters
   … Nobody decided this" (`docs/user-feedback.md:584`) is not a rule to count by — measure the galley against the
   strip, as F2 says for the label.
3. **The hash.** The `.selectable(true)` exception is safe by reading: `set_lang_ctx` turns selection off for a
   right-to-left language only (`i18n/mod.rs:88-92`), a Latin-only string is not reordered (`i18n/bidi.rs`), and the
   label overrides the style (`label.rs:141-143`). Under F3's first form the exception is not needed at all. The
   width is F3.
4. **Scope.** The preset's name belongs here, in both its forms (F1a). Of the rest: nothing else is built in this
   change, provided the table says of each place where the name is whole (F1).
5. **t83.** Outside it, in its manner (`layout_tests.rs:295-329`: hover, then read the status line's drawn text and
   its kind in the same frame — what is drawn is what is checked); t83 does not change. One thing about its last
   assertion is in A2.

## Advisories

- A1. `spec.md:74`: t950's PATH still ends "hover the hash → the full 64 digits". Task 2.1 made the THEN true; the
  PATH was left behind.
- A2. The barrier itself has no guard. "No egui layer has the `Tooltip` order" after two frames (`spec.md:17-20`,
  `layout_tests.rs:319`) is true whatever the sources hold while `tooltip_delay` is an hour, and would stay true with
  a delay of a second; no test reads the number (`theme.rs:129` is its only line outside a comment,
  `reach_tests.rs:10467`). One assertion in t4640 — the applied style's `tooltip_delay` is an hour or more — and the
  delta's scenario may say which test holds the symptom and which the cause.
- A3. Words "in the hover" that stay in the tree until the archive: `short_hash`'s doc (`ffmpeg_setup.rs:698-702`,
  with the code in task 2.1), the main design (`openspec/specs/ui-reach/design.md:316-317`) and the main spec
  (`:1404`, `:1428`; the delta carries both). Task 3.2 names them; I will look for them at the re-read.
- A4. Under F3's first form the proposal's "No new control, window or gesture" (`proposal.md:55`) is no longer true:
  a button has a hint (`HINT_COPY`), a `field_probe::note` as the precedent does (`prefs_window.rs:402-404`), and a
  place in the report's checklist walk.
- A5. t4643's Arabic half should read the copy from the context's output (`Output::copied_text`), not from a widget's
  state; the left-to-right half reads it at the window's least width.
- A6. Row 1200 and the What's new line (`proposal.md:53-54`): say what the person gains in his words — a cut name is
  read, what Delete does is said, the hash can be copied — and keep "bare pop-up" for the developer's texts.

## Not verified

- The width of the hash's line: arithmetic from the default font's metrics, not a measurement; the author measures in
  phase 2.
- That a context menu's hint reaches the status line in the same frame (D1, `design.md:39-40`): by reading of egui
  it should; t4640 shows it.
- The host runs, `windows-test.sh --check`, and the red-on-old-code of t4640–t4643: phase 2's.
- Where a mask's name and a crumb's name are whole today: not read (F1b) — the author's table says.

## Re-check: the second reading — adfa432e35d4257f74e6b78b482a318d7f85f5c5 (2026-12-17)

Reviewer: spec. Scope: `git diff 37c92b80..adfa432e` — the change's four files, `docs/found-defects.md` (1200 rewritten,
1202 and 1203 new) and the five catalogues (`msg.preset_factory`, their line 1156). Read only; nothing built or run. From
an export of the tip: `openspec validate --all --strict` is 92 of 92, and the change is valid; the delta carries every
scenario of the main spec's two requirements. The fonts' character maps and epaint were read from the commit and from
the registry.

**Verdict: merge-ok adfa432e35d4257f74e6b78b482a318d7f85f5c5 as a design — builds are allowed.** F1–F5 are closed and A1–A6
stand where they should; no blocker; three advisories (A7–A9), none of them before the build.

### The findings, one by one

- **F1 — closed** (`design.md:29-62`). The table is by places: every place of my list is a row with how it is cut and
  where its name is whole, and I read the verdicts again: the rename doors of a crumb (`bin_panel.rs:1386`,
  `timeline.rs:7432`), the context box's window (`node_editor.rs:1305`), the track's field (`track_window.rs:215`), the
  three kind cells (`gen_ui.rs:694`, `transition_editor.rs:182`, `fx_registry.rs:946`). The third form of a preset's name
  exists and is taken: `preview_cell(.., "", &r.name, ..)` at `fx_registry.rs:999`, with the variant's hint on its
  Response (`:1008`). A mask's name is never cut by the program: `next_mask_name` makes "<stem> N"
  (`kt-model/src/mask.rs:901-906`), the stems are at most seven letters ("Палочка") in the five catalogues, and nothing
  else writes a mask's name.
- **F2 — closed.** `Galley::elided` is public — "Set to true the text was truncated due to `TextWrapping::max_rows`"
  (`epaint-0.36.1/src/text/text_layout_types.rs:750-751`) — set where a row is dropped (`text/text_layout.rs:596-598`,
  `:658-660`, `:725-726`), and the overflow character then replaces the last glyph (`:147-152`). `elided_name` returns
  the finished galley (`widgets.rs:2397`), as `node_name` and a cell's caption do. t3759 already reads `.elided` off a
  painted text (`reach_tests.rs:10284`): the precedent. The WHEN says "cut with an ellipsis — whatever its count of
  letters" (`spec.md:36`); task 1.3 holds a name under 22 letters on a chip.
- **F3 — closed.** The four files say one thing (`design.md:119-149`, `proposal.md:36-38`, `:64-66`, `tasks.md:27-35`,
  `spec.md:50-51`, `:56-57`, `:98-102`): Preferences' form, the word `k::controls::code::COPY`, a hint of its own (the
  precedent's says "Keep this code…"), 560 and [400, 120] unchanged, no exception for Arabic. The PATH's double-click is
  right on a wrapped label too: a word is selected in `galley.text()`, which is the whole text
  (`text_layout_types.rs:1012-1014`, `text_cursor_state.rs:108-129`).
- **F4 — closed.** The sentence left the general requirement (`spec.md:5`); the FFmpeg requirement carries the hash
  alone (`:50-51`); D6 names the rest with its verdicts (`design.md:177-184`) and row 1203 holds the walk.
- **F5 — closed.** Five catalogues changed (`ar.toml`, `en.toml`, `es.toml`, `ru.toml`, `zh-Hans.toml:1156`); the one use
  is `fx_registry.rs:861`; Delete's words stand. By reading the bundled fonts' character maps at the tip, every non-ASCII
  character of the Arabic line — its damma is used elsewhere in the catalogue — and of the Chinese line is in the subsets
  (255 and 977 code points), and none of t3759's denied phrases (`reach_tests.rs:10246-10253`) is in the new words. The
  guards themselves are phase 2's.
- **A1** `spec.md:77`; **A2** `spec.md:20-21` and task 1.1; **A3** tasks 2.2 and 3.3; **A4** `proposal.md:64-66`;
  **A5** task 2.1 and `spec.md:102`; **A6** row 1200.
- The five questions are answered in the design as recommended: Q1 in D1, Q2 at `design.md:108-115` (the name alone
  beyond the strip), Q3 in D3, Q4 by the table, Q5 in the tasks' header.
- Rows 1200–1203 are on the branch and none of them on orch; 1204 is the next free.

### Advisories

- A7. `design.md:97-107`, task 1.4. A caption's galley is local to `preview_cell` (`fx_registry.rs:610-628`), which
  returns `(Response, Option<..>)`. Say how `elided` comes out of it — one more return, or a small struct — so that phase 2
  does not invent two ways for the three call sites (`:843`, `:946`, `:999`).
- A8. `spec.md:31` ("each line fits the status strip"), `design.md:86-87`. t4640 runs in one language. The longest of
  each key's five lines is the one to measure — `preset_factory`: ru, 51 characters; `delete_preset_hint`: en, 58;
  `slot_hint` behind a name: ru, 67 — or the fit is a unit check over the five catalogues, a laid-out line against
  `self.statusbar_rect` (`app.rs:3209`), which needs no hover.
- A9. The author's "found, not fixed" about `tomllib` is a defect with a class of three, and it needs a row. In each of
  the five catalogues the table `[trn]` has the keys `kind`, `dir`, `shape` (`en.toml:1316-1318`) and the tables
  `[trn.kind]`, `[trn.dir]`, `[trn.shape]` stand further down (`:1338`, `:1379`, `:1385`): a key that is also a table is
  not strict TOML, and `tomllib` refuses every file at 1338. It is there since cc671cd3 (2026-09-06); `build.rs` reads
  line by line, so the product is right, and a strict reader — an editor, a linter, a script that ever parses the
  catalogues — is not. One row; the fix is a rename of three keys or three tables and their uses. Rows 47 and 134 twice
  are B8 of `win-ui-reds.md`, the orchestrator's.

### Not verified

- All of phase 2: the red-on-old-code of t4640–t4643, the catalog and font guards over the changed key, the host runs,
  `windows-test.sh --check`, the three measurements the design names (the strip's width, the hash at 400, a catalogue
  word in an 80-point cell).
- That the new hint lines fit the strip in the four languages t4640 does not run in (A8).
