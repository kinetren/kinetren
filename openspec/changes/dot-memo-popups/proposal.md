# Proposal: dot-memo-popups

> fx-graph, 2026-12-17. Phase 1: proposed, nothing built (the machine is the orchestrator's until "builds allowed").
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
  ellipsis and readable nowhere;
- the whole SHA-256 of the FFmpeg build the window says it checks — its sentence carries sixteen characters of it,
  and the requirement of `ui-reach` itself promises "the full value in a hover".

Each popup also made a `String` on every frame for a `&str` (row 947).

## What Changes

- **Two hints go to the status line** through `hint_into`, their catalog words unchanged: the factory preset's
  button and **Delete** in a preset's context menu (`fx_registry.rs`).
- **Three long names go to the status line** through `hint_when`, under the length check: a chip's name, a chain
  head's label (`node_editor.rs`), the morpher's source name (`morpher_editor.rs`). A chip and a head keep their own
  hint after the name on one line ("<name>: <hint>").
- **The walk of the callers found one more of the person's class**: a preset's name elided in the picker has no full
  name anywhere either (`fx_registry.rs` 845). It goes to the status line too.
- **Two hashes become a text a person can select**: under the sentence with the shortened hash, the whole SHA-256
  stands as one selectable line, before the download and after the success (`ffmpeg_setup.rs`). The window keeps it
  whole.
- **The guard**: t4613 counts the bare `on_hover_text` calls of the interface's sources — seven today, zero with
  this change. The reader's blind sides are named where its rule is.
- **The spec says what is true**: the FFmpeg requirement's "the full value in a hover" becomes the selectable text.

## Capabilities

### Modified Capabilities

- `ui-reach`: the requirement "One hint; an impossible action is an error; there are no layers over the interface"
  gains the rule that the sources hold no bare tooltip call, and three scenarios (the two hints, the long names, the
  guard); the requirement "The FFmpeg window tells what the download does…" says where the whole hash stands and
  gains its scenario.

## Impact

- kt-app: `fx_registry.rs`, `node_editor.rs`, `morpher_editor.rs`, `ffmpeg_setup.rs` (the window's least width if a
  64-character line does not fit at 400), `reach_tests.rs` and `node_editor_tests.rs` (t4640–t4643; t950's and
  t4613's numbers).
- What a person notices: three things one could not read are read in the status line, and the FFmpeg window's hash
  can be selected and copied (What's new, kt26.12).
- No catalog string changes. No new control, window or gesture.
- Not here: the rest of row 947's open list (row 1201), and whether "factory preset" says enough in the status line
  — the owner's question (`docs/user-feedback.md`, the help notes).
