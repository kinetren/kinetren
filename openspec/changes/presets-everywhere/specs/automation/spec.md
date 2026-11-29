## ADDED Requirements

### Requirement: Every entity with values has copy, built-in and own presets
Effect slots, chains, curves, transitions, generator values, mask lists, cameras, morpher patches and the
Geometry node SHALL each have a clipboard block and a preset kind in the user store (one file per kind, the
library's rules for raw, read-only and broken files); pasting a block or a preset SHALL be one undo step that
places keys by the entity's own time domain; a curve preset SHALL be stored in relative time of its span and
fitted to the target row's range, and refused across units with the reason.
Why: the owner, v26.10 A3 — "у всех есть возможность копирования кривых, выбор дефолтных пресетов, и
пользовательских пресетов".

#### Scenario: Curve and transition presets round-trip
- **WHEN** an opacity curve is saved as a preset, applied to a gain row and to a longer event's opacity, and a transition with curves is copied and pasted onto another transition, then the store file is read back
- **THEN** the opacity preset fits the longer event's span with the same shape; applying it to gain is refused naming the units; the transition keeps its kind, values and curves from its window start; each paste is one undo step; the files round-trip and a broken file goes to `.broken`
- **TEST** t3904 (`src/libs/kt-model/tests/presets.rs`), t3905 (`src/apps/kt-app/src/user_store.rs`)

### Requirement: Take from event is a checklisted paste
"Take from event…" SHALL let the person click a source event, transition, camera block or track header and
choose in a checklist which of its parts to take (picture chain, sound chain, their curves, geometry, masks,
level, generator values), with keys kept in timing or stretched to the target; the result SHALL apply to the
target or every selected compatible event in one undo step, skipping and counting what a target cannot take;
for a single curve "Link instead" SHALL make a live link instead of a copy.
Why: the owner, v26.10 A2 — "без отдельного сохранения в архив - взять … из другого события".

#### Scenario: Take a chain and its curves, but not the masks
- **WHEN** three selected events take from a source event its picture chain with curves (stretched) but not its masks, and one of the three is an audio event
- **THEN** the two video events get the chain and the curves stretched to their lengths and keep their own masks; the audio event is skipped and the status line counts it; one Undo removes all
- **TEST** t3906 (`src/libs/kt-model/tests/presets.rs`)

### Requirement: Following a chain makes a shared chain of the project
A take SHALL ask every time whether to copy or to follow. Following a chain SHALL put the source and the targets on one
named shared chain of the project: an edit on any follower SHALL change every follower in one undo step; a follower SHALL
have no value of its own until it is unfollowed, which makes its chain its own copy; the shared chain SHALL outlive any one
follower and go when none is left; each follower SHALL keep its own effect state. Built-in presets SHALL exist for every
kind with values, and each SHALL apply to an item of its kind.
Why: the owner, 2026-11-29 (`kkt-26.11.29.txt` lines 6–7): "Спрашивать каждый раз", "Наборы для всего".

#### Scenario: Forty events follow one look
- **WHEN** event A's chain (Blur + Colour with a curve) is taken by 40 events with Follow, A's blur is changed, then one follower is unfollowed and changed, then A is deleted
- **THEN** after the first edit all 41 have the new blur in one undo step; the unfollowed one keeps its own change alone; after A's deletion the 39 still share the chain; a project saved and read back keeps the shared chain and its followers
- **TEST** t4301 (`src/libs/kt-model/tests/shared_chains.rs`)

#### Scenario: Followers render as their own chains
- **WHEN** two followers of a reverb chain play side by side and the shared chain's mix is edited during playback
- **THEN** each keeps its own reverb tail across the edit (state per event), and the render equals that of two copies with the same values
- **TEST** t4302 (`src/libs/kt-engine/tests/shared_chains.rs`)

#### Scenario: Every built-in preset applies
- **WHEN** every built-in preset of every kind is applied to an item of its kind
- **THEN** each applies as one undo step and changes the item; none names a row its kind lacks
- **TEST** t4303 (`src/apps/kt-app/src/user_store.rs`)
