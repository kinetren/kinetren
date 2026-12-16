# Design: dot-memo-popups

## What the walk found (on 4c357d3b, by reading; nothing was run)

**The door is one, and it has seven callers.** Of egui's tooltip doors, only `on_hover_text(` is called in kt-app's
sources; `on_hover_text_at_pointer(`, `on_hover_ui(`, `show_tooltip`, `on_disabled_hover_text` and `Order::Tooltip`
have no caller there. The seven: `fx_registry.rs` 861 (a factory preset's button in the picker), 873 (**Delete** in
a preset's context menu); `node_editor.rs` 1299 (a chain head whose label is long), 1441 (a chip whose name is
long); `morpher_editor.rs` 138 (the morpher's source name when long); `ffmpeg_setup.rs` 870 (the sentence before a
download), 894 (the line after a success).

**The pop-ups open nothing.** `theme.rs` sets `interaction.tooltip_delay = 1.0e6` (item 14 of round 8) and
`tooltip_grace_time = 0.0`. egui 0.36.1 opens a tooltip when the pointer, the scroll and the last click have all
been still for `tooltip_delay`, or within `tooltip_grace_time` of the last tooltip (`containers/tooltip.rs`): neither
happens. So row 947's "a Tooltip layer when hovered" was not true — there is no layer and there are no words. t83
(there are no tooltips) is green for the same reason, and it is what the change keeps.

**The spec promised the hover too.** `ui-reach`, the FFmpeg window's requirement: "the check against the SHA-256
built into Kinetren (shortened, the full value in a hover)", and t950's THEN "(the full value in the hover)".

**The person's class is wider than the door.** "A name too long for its place": the elision helpers have more
callers than the three with a popup.

| place | helper | the whole name today | in this change |
|---|---|---|---|
| a chip's name (`node_editor.rs` 1413), a chain head's label (1273) | `node_name` | a popup that never opens | the status line |
| the morpher's source (`morpher_editor.rs` 130) | `elided_name` | a popup that never opens | the status line |
| a preset's button (`fx_registry.rs` 845) | `elided_name` | nowhere: factory presets have no menu, so not even the Rename field | the status line |
| a context box's name (`node_editor.rs` 1325) | `node_name` | its own window (a double click) | left: reachable |
| the Title family combo (`gen_ui.rs` 1038) | `elided_name` | the combo's open list | left: reachable |
| a track's name in the loudness list (`program_ui.rs` 372) | `elided_name` | the track window's field | left: reachable |
| a bin card's caption (`bin_panel.rs` 1335), a folder in Preferences (`prefs_window.rs` 289) | `elide_galley` | not read one by one | named: for row 1201 if a person cannot read it |

So: one door, seven callers, and one more member of the class that never had the door.

## D1 — The hints go to the status line, their words unchanged

The factory preset's button and **Delete** already have catalog strings in five languages; they were written for a
popup that never showed them. `hint_into(hover, resp, tr(..))` shows them where every hint is shown, in the same
frame (a context menu runs its closure at once in egui 0.36.1: `Popup::context_menu(..).show(..)`), with no `String`
made on any frame (`tr` returns a `&'static str`). Whether "factory preset" says enough alone on the status line is
the owner's question and is not decided here.

## D2 — A long name: the name first, then the control's own hint, on one line

The status line holds one hint. A chip already says what a slot does; a head says what the head is. A person who
hovers a cut-off name wants the name, and loses nothing of the hint if both stand on the line: `"<name>: <hint>"`
through `hint_when`, made on the hovered frame only. The morpher's source and a preset's button have no other hint:
the name alone, through `hint_into`. The length check is the popup's own (`chars().count() > SLOT_NAME_CHARS`, 22);
for the preset it is "the label was elided". The label itself does not change: rule 7 keeps its ellipsis, and no
layout moves (rule 3).

## D3 — The hash is a text a person can select, and the window keeps it whole

A person verifies a download by comparing the whole hash, or copying it into a check: the hash must be copyable as
one piece. So it is not the status line (painted, not selectable) and it does not wrap (a copy across two lines
carries a line break). Under the sentence, a monospace label with the 64 characters, `selectable(true)`.

- **Why a label.** A read-only `TextEdit` is no use: egui 0.36.1's `interactive(false)` makes the text one can
  "neither edit or select". A **Copy** button would be a new control with a word in five catalogs, for what a
  selection does.
- **Why `selectable(true)` is passed here.** `i18n::set_lang_ctx` turns label selection off for Arabic: labels lie
  in the visual order (`i18n/bidi.rs`), and text copied from them would be garbled. The hash is one Latin run, which
  the right-to-left pass leaves as it is — copied, it is the hash. The exception is this one label, and t4643's
  Arabic half holds it.
- **The width.** The FFmpeg window is 560 wide and may be narrowed to 400. A 64-character monospace line is about
  460 points. If it does not fit at 400, the window's least width grows to hold it — one number, measured in phase 2,
  and t4643 reads it at the least width. The alternative, two lines of 32, is refused: a copy would be half a hash.

## D4 — The guard holds the door, and says what it cannot see

t4613's reader counts `on_hover_text(` in the interface's sources and holds the number: seven in the tree today,
zero with this change; a failure names each file and line. The reader's own rule is a door, not the property: it
marks a text made under `hovered()` and passed to `hint_into`, and it is blind to a `String` a function returns, to a
text that comes through a parameter, and to another door — written in its comment now (spec's A1 and A2). The floor
of `hint_into` calls read is 66, today's count, and rises with the calls this change adds.

## D5 — Rejected

- **To let these seven tooltips open.** Rule 10 and the owner's decision ("there are no pop-up hints at all",
  item 14 of R.8). `docs/user-feedback.md` unfroze it for one reconnaissance, at a high cost, and says it looks
  "not for a return of popups".
- **The hash on hover in the status line.** Readable, not copyable; 64 characters compared by eye.
- **To leave the hash where it is** because the window says "matches": the person who wants to see what matched has
  sixteen characters.

## D6 — What this change does not do

Row 1201 keeps the rest of row 947's list (Preferences' two `hint_text` strings, the picker's axis hint, the graph's
per-frame work): one change with a load measurement. The two other `elide_galley` places are named there if a walk
finds a person cannot read them.
