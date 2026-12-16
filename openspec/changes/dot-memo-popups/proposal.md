# Proposal: dot-memo-popups

> fx-graph, 2026-12-17. Phase 1: proposed, nothing built (the machine is the orchestrator's until "builds allowed");
> the design was re-read by the reviewer the same day and its five findings are closed.
> Row 1200 (found in row 947's open list; spec's A3 and A5 on 6ab596b7). Tests t4640–t4643; t4613's count.

## Why

The program has one place for a hint — the bottom right of the status line (checklist 10, `ui-reach`'s requirement
"One hint"), and `theme.rs` keeps egui's tooltips away: `tooltip_delay = 1.0e6`. Seven places still hand their words
to a bare `on_hover_text`. A tooltip opens after that long a stillness (egui 0.36.1, `containers/tooltip.rs`), and
the grace time after a previous tooltip is zero: **the seven open nothing, ever.** What they have to say is said
nowhere:

- why a factory preset has no menu (`preset_factory`), and what Delete does to a preset (`delete_preset_hint`:
  "undo does not bring it back") — translated into five catalogs, shown in no language;
- the whole name of an effect chip, of a chain head and of the morpher's source when it does not fit — cut with an
  ellipsis and readable nowhere (and only names over 22 letters had even the pop-up: "Chromatic aberration" is cut
  on every chip and had nothing);
- the whole SHA-256 of the FFmpeg build the window says it checks — its sentence carries sixteen characters of it,
  and the requirement of `ui-reach` itself promises "the full value in a hover".

Each popup also made a `String` on every frame for a `&str` (row 947).

## What Changes

- **Two hints go to the status line** through `hint_into`: the factory preset's button and **Delete** in a preset's
  context menu (`fx_registry.rs`). Delete's catalog words stay; the factory preset's words change in the five
  catalogs to say why — "A factory preset: it is not renamed or deleted".
- **Long names go to the status line** through `hint_when`, when the label was cut — the layout's own `elided`, not
  a count of letters: a chip's name, a chain head's label (`node_editor.rs`), the morpher's source name
  (`morpher_editor.rs`), a preset's name — on its button, in the caption under its picture in the Presets row and on
  a single-effect preset's cell under its effect's card (`fx_registry.rs`). A
  chip and a head keep their own hint after the name on one line ("<name>: <hint>"); where the two do not fit the
  strip, the name alone.
- **The hash takes the program's own form for data a person copies**, from Preferences' code row: a selectable
  monospace label beside a **Copy** button — under the sentence with the shortened hash, before the download and
  after the success (`ffmpeg_setup.rs`). The window's default width (560) and least width (400) do not change.
- **The guard**: t4613 counts the bare `on_hover_text` calls of the interface's sources — seven today, zero with
  this change; t4640 reads the barrier's own number, the applied `tooltip_delay`. The reader's blind sides are named
  where its rule is.
- **The spec says what is true**: the FFmpeg requirement's "the full value in a hover" becomes the selectable text
  with the button.

## Capabilities

### Modified Capabilities

- `ui-reach`: the requirement "One hint; an impossible action is an error; there are no layers over the interface"
  gains the rule that the sources hold no bare tooltip call and three scenarios (the two hints, the cut names, the
  guard), and its scenario "There are no tooltips" names the test of the cause; the requirement "The FFmpeg window
  tells what the download does…" says where the whole hash stands and with which button, and gains its scenario.

## Impact

- kt-app: `fx_registry.rs`, `node_editor.rs`, `morpher_editor.rs`, `ffmpeg_setup.rs`; the five catalogs
  (`msg.preset_factory` changes its words, `ffmpeg.copy_hash_hint` is new); `reach_tests.rs` and
  `node_editor_tests.rs` (t4640–t4643; t950's and t4613's numbers).
- **What a person notices** (What's new, kt26.12): a name cut with "…" on an effect chip, on a chain head, in the
  morpher's source and on a preset can be read whole — the pointer over it, and the whole name stands in the status
  line. What **Delete** does to a preset is said before it is pressed, and why a factory preset has no menu. The
  FFmpeg window shows the whole number it checks the download against (SHA-256): it can be read, selected or copied
  with one button.
- No new window, no new gesture. **One new control**: the **Copy** button beside the hash — the program's own form
  from Preferences (`prefs_window.rs:397–408`), with a hint in the status line (one new catalog string) and a place
  in the report's checklist walk.
- Not here: the rest of row 947's open list (row 1201); the cuts by hand and the helpers' number (row 1202); the
  walk of "data a person must copy" through the program (row 1203).
