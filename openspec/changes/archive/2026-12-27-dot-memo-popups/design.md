# Design: dot-memo-popups

> fx-graph. Phase 1, second reading (2026-12-17), after `docs/reviews/dot-memo-popups-design.md`: F1–F5 are closed in this file.
> Nothing was built or run. Where a number needs a build, the text says "not measured" and which run would tell.
> Put on orch `ec1929e5` on 2026-12-21 (the port of the three commits, their content unchanged), with the re-check's
> three advisories taken in words: A7 in D2, A8 in D1, A9 in D6 (row 1213). The line numbers were read again on that
> tree: 25 stand where they were; those that moved are the port's — the two of `ffmpeg_setup.rs` and the rest of its
> lines, the two of `app.rs`'s event name, the strip's two, t83's; every other is read again at the apply.
> At the apply the change's four tests were renumbered t4640–t4643 → t5100–t5103 (the orchestrator's word: the
> t464x range was taken on the tree); the numbers below are the renumbered ones.

## What the walk found (on 4c357d3b, by reading; nothing was run)

**The door is one, and it has seven callers.** Of egui's tooltip doors, only `on_hover_text(` is called in kt-app's
sources; `on_hover_text_at_pointer(`, `on_hover_ui(`, `show_tooltip`, `on_disabled_hover_text` and `Order::Tooltip`
have no caller there. The seven: `fx_registry.rs` 861 (a factory preset's button in the picker), 873 (**Delete** in
a preset's context menu); `node_editor.rs` 1299 (a chain head whose label is long), 1441 (a chip whose name is
long); `morpher_editor.rs` 138 (the morpher's source name when long); `ffmpeg_setup.rs` 954 (the sentence before a
download), 976–978 (the line after a success).

**The pop-ups open nothing.** `theme.rs` sets `interaction.tooltip_delay = 1.0e6` (item 14 of round 8) and
`tooltip_grace_time = 0.0`. egui 0.36.1 opens a tooltip when the pointer, the scroll and the last click have all
been still for `tooltip_delay`, or within `tooltip_grace_time` of the last tooltip (`containers/tooltip.rs`): neither
happens. So row 947's "a Tooltip layer when hovered" was not true — there is no layer and there are no words. t83
(there are no tooltips) is green for the same reason, and it is what the change keeps.

**The barrier itself had no guard** (the review's A2). t83 holds the symptom — no layer of the `Tooltip` order — and
would stay green with a delay of one second; no test read the number (`theme.rs:129` is its only line outside a
comment). t5100 reads the applied style's `tooltip_delay` and holds it at an hour or more: the symptom and the cause
each have their test.

**The spec promised the hover too.** `ui-reach`, the FFmpeg window's requirement: "the check against the SHA-256
built into Kinetren (shortened, the full value in a hover)", and t950's THEN "(the full value in the hover)".

## The class "a name too long for its place" (F1)

The class is walked by places, not by the helpers. Four helpers cut by width (`widgets::elided_name`, `node_name`,
`elide_galley`, `one_row`), and six places cut by hand. For each place the whole name was looked for once, by reading;
"here" means the change gives it the status line. A word of the catalog is not a name of this class and has its own
lines at the end.

| place | how the name is cut | the whole name today | in this change |
|---|---|---|---|
| a chip's name (`node_editor.rs` 1413) | `node_name`: one row to the node's room, by width — `CHIP_W` 124 less 58, about ten letters | only by matching the cut name against the picker's cards, whose buttons carry the whole names (`fx_registry.rs` 917); the context box that shows it cuts the same way (`node_editor.rs` 1325) | **here** |
| a chain head's label (`node_editor.rs` 1273) | the same, `HEAD_W` 168 less 28 | the first line of its context menu (`node_editor.rs` 1286) | **here** |
| the morpher's source (`morpher_editor.rs` 130) | `elided_name`: the width of twenty-two 'M's | the source picker's list of project media (`media_picker`, `morpher_editor.rs` 141 — read by its comment, not line by line); the pop-up that was to show it never opened | **here** |
| a preset's button (`fx_registry.rs` 845) | `elided_name` | a preset of the person's own: the Rename field of its context menu; a factory preset: nowhere — no menu | **here** |
| a preset's caption under its picture — in the Presets row (`fx_registry.rs` 843) and as a single-effect preset's cell under its effect's card (999), both through `preview_cell`, 518–629 | a galley to `CELL_DRAW_W`, 80 points | the same | **here**: the whole name; on the cell of 999, which has the variant's hint, the hint follows it |
| a context box's name (`node_editor.rs` 1325) | `node_name` | its own window (a double click, `node_editor.rs` 1305) | left: reachable |
| the Title family combo (`gen_ui.rs` 1038) | `elided_name` | the combo's open list | left: reachable |
| a track's name in the loudness list (`program_ui.rs` 372) | `elided_name` | the track window's name field (`track_window.rs` 215) | left: reachable |
| a bin card's caption (`bin_panel.rs` 1335) | `elide_galley` | the card's hover hint carries the whole path (`bin_panel.rs` 1356) | left: reachable |
| a lane's label (`timeline.rs` 6982–6991) | a galley to `LANE_LABEL_MAX_W`, 160 points | a track's own name: the track window's field; a reel's name inside a nested block: the reel name window | left: reachable |
| a crumb (`toolbar.rs` 116–127) | `cut_name(name, 18)`: by a count of letters | the reel name window — Rename on the reel's card in the bin (`bin_panel.rs` 1386) or in the timeline's nest menu (`timeline.rs` 7432) | left: reachable |
| an event's name in a window's title and in a line of a message (`event_name`, `app.rs` 10634, 10644) | `cut_name`, 24 and 40 | a file: the bin card's hover hint; a text generator's text: its own field; a reel: the reel name window | left: readable where the name is owned |
| a mask's name (`masks.rs` 142) | by hand: `chars().take(18)`, no ellipsis | not a person's name: the program's own "<stem> N", and the stems are at most seven letters in the five catalogs (`masks.stem`, `wand_stem`) — 18 is not reached; no field renames a mask | left: never cut through the program |
| a controls-style tile in Preferences (`prefs_window.rs` 289) | `elide_galley` | a word of the catalog, not a name | not of this class |

So five sites are taken: a chip, a head, the morpher's source, a preset's button and that preset's caption (two
cells). Nothing else is built here: each other place names where its name is whole.

**A word of the catalog under a picture** — an effect's variants (`fx_registry.rs` 946), a generator's kinds
(`gen_ui.rs` 694), a transition's kinds (`transition_editor.rs` 182), all through `kind_cell` (`fx_thumbs.rs`
613–622, to `CELL_DRAW_W`). These cells have no hint. An effect's own name is whole on its card's button; a variant's
and a kind's name is the cell's caption alone. **Not measured** whether any of them is cut at 80 points (the fonts
are a build's): one run in phase 2 lays every variant's and kind's name of the five catalogs in the Small size
against `CELL_DRAW_W`. A word that is cut is a matter of the cell's room or of the word (item 7), not a status-line
hint: row 1202 holds it.

## D1 — The hints go to the status line; the factory preset's words get their reason

The factory preset's button and **Delete** give their catalog hint through `hint_into(hover, resp, tr(..))`: where
every hint is shown, in the same frame (a context menu runs its closure at once in egui 0.36.1:
`Popup::context_menu(..).show(..)`), with no `String` made on any frame (`tr` returns a `&'static str`).

**The factory preset's words change (F5).** "factory preset" named the kind, which the person sees. The status line is
the only place these words are ever shown, and a text says what the person cannot see (item 33) — here, why there is
no menu: such a preset is not renamed or deleted. One string, five catalogs; its one use is `fx_registry.rs` 861:

| catalog | was | is |
|---|---|---|
| en | factory preset | A factory preset: it is not renamed or deleted |
| es | preajuste de fábrica | Preajuste de fábrica: no se renombra ni se elimina |
| ru | “заводской пресет” | “Заводской пресет: его не переименовать и не удалить” |

| ar | “إعداد من المصنع” | “إعداد من المصنع: لا يُعاد تسميته ولا يُحذف” |

| zh-Hans | “出厂预设” | “出厂预设：不能重命名或删除” |

**Delete's words stay** ("Deletes the preset file entry: undo does not bring it back"): the owner's decision that
"deletion warns about this with a hint" (`docs/user-feedback.md:860`), in its own words. The scenario's THEN quotes
the words, and the words say why.

Not measured: whether each language's line fits the status strip in the harness's window — t5100's run tells (it
reads the drawn galley's width against the strip).

**The fit is held in the five languages, not in t5100's one (the re-check's A8).** t5100 runs in one language; a
line that fits in English may not in Russian. The line to measure is the longest of each key's five — read from the
catalogues on 2026-12-21: `msg.preset_factory` — ru, 51 characters (es 50, en 46, ar 42, zh-Hans 13);
`fx.delete_preset_hint` — en, 58 (es 55, ru 51, ar 37, zh-Hans 18); a slot's own hint behind a name — ru, 67
(`fx.slot_hint`; en 55, es 55). So the fit is a unit check that needs no hover: each key's five lines are laid out
as the status line lays them and measured against the strip's rect (`self.statusbar_rect`, `app.rs:3219`), the
`"<name>: <hint>"` line with the longest name the harness has. t5100 keeps the line it draws in its own language;
the check over the catalogues is task 1.1's second half.

## D2 — A long name: the name first, then the control's own hint, on one line

The status line holds one hint. A chip already says what a slot does; a head says what the head is. A person who
hovers a cut-off name wants the name, and loses nothing of the hint if both stand on the line: `"<name>: <hint>"`
through `hint_when`, made on the hovered frame only. The morpher's source and a preset have no other hint: the name
alone, through `hint_when` too. The label itself does not change: rule 7 keeps its ellipsis, and no layout moves
(rule 3).

- **The check is "the label was cut", and the layout itself measures it (F2).** epaint 0.36.1 sets `Galley::elided`
  when it truncated a row ("the text was truncated due to `max_rows`", `text_layout_types.rs`), and with an overflow
  character the row ends in "…". `elided_name` and `node_name` return that finished galley (`WidgetText::Galley`), and
  a cell's caption is one too. The check reads `elided` from the galley the place makes on its own frame: no count of
  letters, no second layout, nothing made on a frame that is not hovered. So "Chromatic aberration" (19 letters) — cut
  on every chip, whose room is about ten letters — is read now; the old pop-up's check (more than 22 letters) let it
  through unreadable. And a width is not a count: `elided_name` is the width of twenty-two 'M's (`widgets.rs`
  2386–2394) — a wide name of twenty letters is cut, a narrow one of twenty-four is not.
- **The three forms of a preset's name.** The button's galley (845) is `elided_name`'s; a caption's (843, 999) is the
  caption's own. Any of them cut, and the hint is the name: alone on the button and on the cell of the Presets row,
  which have no other hint; on the cell of 999 the variant's hint follows it, as on a chip.
- **How a caption's cut comes out of `preview_cell` (the re-check's A7).** A caption's galley is local to
  `preview_cell` (`fx_registry.rs` 518–629; the caption is laid out at 609–629), which answers `(Response,
  Option<…>)` today. From phase 2 on it answers one small struct — the `Response`, the `Option` it answers now, and
  `caption_elided: bool`, read off the galley it made (`galley.elided`) before the galley is painted — so that its
  three call sites (843, 946, 999) ask it the same way and none lays a caption out a second time. The button's galley
  (845) is `elided_name`'s and is read where it is made. One way for every caption under a picture; a second way is
  not invented at a call site.
- **Beyond the strip's room: the name alone.** The status line is one unwrapped line, its plate clamped at the
  strip's left (`app.rs:3318–3322`), so a line too long loses its tail. The name comes first; where the two do not
  fit the strip's width, the slot's own hint is left out — every chip whose name fits still shows it. "Fit" is
  measured on the hovered frame, the laid-out line against the strip; no count of characters is a rule
  (`docs/user-feedback.md:584`: "one line of ≤160 characters … Nobody decided this").
- **Outside t83, in its manner** (`layout_tests.rs:305–332`: hover, then read the status line's drawn text and its
  kind in the same frame — what is drawn is what is checked). t83 does not change. t5101 holds a name under 22
  letters on a chip, and a line beyond the strip's room.

Not measured: the strip's width in the harness's window, then the name and hint that overflow it — t5101's run tells.

## D3 — The hash: the program's own form for data a person copies (F3)

A person verifies a download by comparing the whole hash, or by pasting it into a check. Preferences already has the
form for such data, its code row (`prefs_window.rs:397–408`): a selectable monospace label beside a **Copy** button.
The FFmpeg window takes the same form under the sentence before the download and under the line after a success.

- **The label.** The 64 characters in monospace. It follows the style, as the style's own rule says
  (`i18n::set_lang_ctx`, `i18n/mod.rs:88–92`): in a left-to-right language the pointer can select it; in Arabic it is
  not selectable — labels lie there in the visual order, and a copy from them would be garbled — and the button
  copies. No exception to the style is made in this window; the precedent's `.selectable(true)` is not carried over,
  because here the button is the way.
- **The button.** `Context::copy_text(sha)`: exactly the 64 characters, whatever width the label took. Its word is
  the catalog's (`k::controls::code::COPY` — "Copy" in the five). Its hint is one new string, `ffmpeg.copy_hash_hint`
  ("Puts the whole SHA-256 on the clipboard"), in the five catalogs — added in phase 2 with the button: t125 fails
  a key nobody uses, so the catalogs do not carry it before the code does. A button has its hint (rule 10). Its place is
  found by a probe, `field_probe::note("ffmpeg.hash_copy")`, as the precedent's `controls.code_copy`.
- **The widths do not change.** The label wraps as any label does at the window's width; nothing in the body is
  wider than before. The window keeps its default 560 and its least 400 (`ffmpeg_setup.rs:889`): item 29's guards
  (t779, t1125, t1127) are not touched, and this window's own earlier decision stands — "the body must not widen the
  560 px window" (`openspec/specs/ui-reach/design.md:316–317`).

**Why not one unwrapped line.** By arithmetic, not a measurement: the interface loads egui's default fonts and sets
no text size of its own outside the graph, Monospace is 13 points in Hack (0.6 em), so 64 characters are about 500
points; the least width, 400, would have to grow to about the default, and the window could not be narrowed — the
matter of item 29. Rejected (D5).

**Why not a read-only `TextEdit`.** egui 0.36.1's `interactive(false)` makes the text one can "neither edit or select".

Not measured: how the label lies at the least width (400) — one line or two, and where it breaks: t5103's
left-to-right half runs at the least width and holds the copy from the context's output (`Output::copied_text`). The
width of the hash's line is arithmetic until then.

## D4 — The guard holds the door, and says what it cannot see

t4613's reader counts `on_hover_text(` in the interface's sources and holds the number: seven in the tree today,
zero with this change; a failure names each file and line. The reader's own rule is a door, not the property: it
marks a text made under `hovered()` and passed to `hint_into`, and it is blind to a `String` a function returns, to a
text that comes through a parameter, and to another door — written in its comment (spec's A1 and A2). The floor of
`hint_into` calls read is 66, today's count, and rises with the calls this change adds.

## D5 — Rejected

- **To let these seven tooltips open.** Rule 10 and the owner's decision ("there are no pop-up hints at all",
  item 14 of R.8). `docs/user-feedback.md` unfroze it for one reconnaissance, at a high cost, and says it looks
  "not for a return of popups".
- **The hash on hover in the status line.** Readable, not copyable; 64 characters compared by eye.
- **The hash as one unwrapped line that grows the window's least width** (D3).
- **To leave the hash where it is** because the window says "matches": the person who wants to see what matched has
  sixteen characters.
- **The old check, a count of letters.** A chip cuts at about ten letters, a head at about twenty, `elided_name` at
  the width of twenty-two 'M's: one count cannot stand for three places (D2).

## D6 — What this change does not do

- Row 1201 keeps the rest of row 947's list (Preferences' two `hint_text` strings, the picker's axis hint, the graph's
  per-frame work): one change with a load measurement.
- Row 1202 keeps the cuts by hand and the helpers' number (item 7 says one helper; there are four and six places by
  hand) and the measurement of the catalog's words in a cell: a measurement's change.
- **The class "data a person must copy" is not walked through the program (F4).** The requirement's sentence is
  narrowed to what this change does: the whole SHA-256 the FFmpeg window checks. Its first members, read: the pinned
  hash before the download and the installed build's after a success — here; the mismatch line after a failed check
  (`ffmpeg_setup.rs:348`), two whole hashes in a wrapping label, drawn again under "Tried:" for each mirror that
  failed so (966–970) — readable, not selectable, and a text of a failure inside a list of reasons: not taken here;
  the destination folder before the download (955) and the installed folder after it (976) — paths, whose door is
  **Open folder**: not taken here; Preferences' code (`prefs_window.rs:397–408`): the form's source, done. Row 1203
  is the walk of the rest.
- **The catalogues are not strict TOML (row 1213; the re-check's A9).** In each of the five, the table `[trn]`
  (`en.toml:1313`) has the keys `kind`, `dir` and `shape` (1316–1318), and the tables `[trn.kind]`, `[trn.dir]` and
  `[trn.shape]` stand further down (1338, 1379, 1385): a key that is also a table is refused by a strict reader —
  Python's `tomllib` stops every one of the five files at 1338, "Cannot overwrite a value" (read on 2026-12-21).
  There since cc671cd3 (2026-09-06). The product is right — `build.rs` reads the catalogues line by line; a strict
  reader — an editor, a linter, a script that parses the catalogues — is not. The fix is a rename of three keys or
  three tables and their uses: row 1213's, not this change's.
