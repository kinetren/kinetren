# Design: presets-everywhere

> DESIGN ONLY, revision 2 (2026-11-29), base `d51c7e21`: the owner answered Q68 (c, ask every time) and Q69 (b, sets for
> everything); D4 asks, D6 and D7 are new. Revision 1 (2026-11-20).

## Context

- `FxPresetStore` (`src/apps/kt-app/src/user_store.rs`): chain presets with curves, raw entries kept, read-only
  for a newer file, `.broken` on a parse failure, factory presets in the binary (capability `automation`,
  "Chain presets carry curves and live in user storage").
- The clipboard blocks `FxSlotBlock`, `FxChainBlock`, `EnvelopeBlock` (`src/libs/kt-model/src/ops.rs`): a paste
  re-hangs keys on the target's entry point; an envelope pastes only into its own kind.
- Keys' domains: an effect curve in the material tick (R.33), a transition curve from the window start, a camera
  by the event's progress (kt-model CLAUDE.md).
- Links (R.61), the slot Preset menu (change `fx-preset-change`), title presets (generators).

## D1. Entities and their blocks

| Entity | Block (clipboard and preset) | Key domain on paste |
|---|---|---|
| effect slot | `FxSlotBlock` (exists) | material, re-hung on entry |
| chain | `FxChainBlock` (exists) | material, re-hung |
| curve | `EnvelopeBlock` (exists) + a relative form for presets | material; a preset fits 0..1 of the target event |
| transition | `TransitionBlock { kind, values, auto, invert, audio }` (new) | window start |
| generator values | `GenBlock { kind, values, auto }` (new, only onto the same kind) | material |
| masks | `MaskBlock { masks }` (new) | owner's material |
| camera | `CameraBlock { params, auto }` (new) | event progress |
| morpher patch | `PatchBlock { patch }` (new) | the layer's own rule |
| geometry node | `GeomBlock { geometry, auto }` (new) | material |

Each block is serde with `skip_serializing_if` (the clipboard rule of kt-model) and has a paste function that
returns commands (one batch).

## D2. The preset store

`PresetStore { kind: PresetKind, … }` generalises `FxPresetStore`: one file per kind under the user store
(`presets/<kind>.json`), the same raw/parsed/read-only/broken rules, factory presets per kind in the binary.
The existing chain file is the `chain` kind (no migration of its text). A curve preset stores keys as `(u, v)`
with u = position in 0..1 of its span and v in the row's unit with the row's spec id; pasting onto a row of
another range rescales by the row specs (refused across units, named).

## D3. The head menu

`widgets::entity_head(ui, Entity)` — one widget: Copy, Paste (enabled when the clipboard holds this entity's
block), Presets ▸ (built-in, separator, mine), Save as preset…, Take from event…. Every entity form calls it
(the effect slot head of `fx-preset-change` becomes its slot form). A guard enumerates the entity forms (the
registry windows and the chain strip) and fails when one lacks the head.

## D4. Take from event…

1. The menu item enters a pick mode (status line: "click the event to take from — Esc cancels"); the timeline's
   hover outlines eligible sources (events, transitions, camera blocks, track headers).
2. A click opens the checklist window (a registry row: "a choice of WHAT to take cannot live in a menu"): the
   source's parts as checkboxes (picture chain, sound chain, their curves, geometry, masks, level/gain,
   generator values when the kinds match), "keys: keep timing / stretch to length", and **Copy / Follow** — two buttons at the
   checklist's foot, asked every time (Q1 c); nothing remembers a former answer.
3. OK: `ops::take_from(source, targets, checklist)` → one batch over the target (or every selected event of a
   compatible kind); a part the target cannot take (a sound chain onto a video event) is skipped and counted in
   the status line, never applied half (the paste rule of `paste_block`).

## D5. Class walk — "an entity without copy or presets"

The table of D1 is the walk: every entity with values in the model, today's state and this change's block.
Not included: markers and areas (copied with blocks already), the project settings (a template is the welcome
window's), the render settings (the render window has presets).

## D6. Follow: a shared chain, an object of the project

Follow on one curve is today's link (R.61), the target row driven by the source's. Follow on a chain (picture, sound, a
track's, a layer's patch):
- the source's chain becomes `SharedChain { id, name, slots, wiring, curves_relative: bool }` in `Project.shared_chains`
  (document level, so a composition's events can follow it too — a link today cannot cross a reel's boundary); the source
  and every target get `chain_ref: Some(id)` and their own chain is the shared one; named after the source ("Blur look"),
  renamed in the chain's head.
- **Edited in one place**: editing the chain on any follower edits the shared chain (the head says "Shared: Blur look —
  41 events"), one undo step for all; the timeline draws a small chain mark on followers.
- **Own values**: a follower may not keep a value of its own while it follows; **Unfollow** in the head makes the current
  chain its own copy (one step); deleting or cutting any follower leaves the shared chain to the rest; the shared chain
  goes when nothing follows it.
- **Curves**: a shared chain's curves live in each follower's material re-hung on its entry (the paste rule), or stretched
  to each follower's length when the take said so (`curves_relative`).
- **Effect state** (invariant 3): followers are separate chains for the engine; `effective_clips` expands `chain_ref`
  before the morph pass, so FX state stays per event, and a shared edit is a `set_params` on each.
- **Copy to another project** carries the shared chain by content (a new id if the name is taken); OTIO export writes each
  event's expanded chain and the reference in `metadata["kt"]`.
- In the file: `project-scale`'s chain table writes identical chains once already; a shared chain is that table's row
  WITH a name and with followers that change together — the file shapes agree (one table).

## D7. Built-in sets for every kind (Q2 b)

Data in the binary, parsed by the same code as the user's, each preset a block of D1:
| Kind | Built-in |
|---|---|
| curves | ease in, ease out, ease in-out, bounce, overshoot, pulse, ramp up, ramp down, hold-step (9) |
| transitions | the variants of each kind, as presets (existing variants) |
| masks | circle spotlight, oval vignette, letterbox 2.39, split left/right, diagonal, rounded frame (6) |
| cameras | push in, pull out, pan left, pan right, orbit 90°, crane up, dolly zoom, handheld (8) |
| geometry | punch in, Ken Burns in, Ken Burns out, picture-in-picture (four corners), centre square crop (8) |
| layers (morpher patches) | black and white, warm, cool, old film, soft focus, VHS look (6) |
| generators and titles | the existing title presets, plus for each generator kind its gallery variants |
| chains | the five existing, plus `fx-lens-and-camera`'s, `voice-presets`' and `fx-looks-w2`'s when they ship |
Each set has a picture in the picker as the effect gallery does (the cell renders the preset on the item); a test walks
every built-in preset and applies it to an item of its kind (the variants' guard).

## Rejected

- **Take-from as a live link for everything** (Q1 b) — contradicts the owner's C2c (copies independent); the answer was c.
- **Remembering the last Copy/Follow choice** — he asked to be asked every time.
- **A preset file for all kinds together** — one broken kind would lock all; one file per kind.
