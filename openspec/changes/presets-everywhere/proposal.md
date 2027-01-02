# Proposal: presets-everywhere

> DESIGN ONLY (spec session, 2026-11-20). Registry `v26.10-index.md` A2, A3 (partial). Note F-AUT-013. Tests reserved:
> t3904–t3907.

## Why

The owner, `v26.10` lines 71–72: "the user must be able to save his own curves/presets of
fx-chain/particular effects, and also - the option, without a separate saving into an archive, to take a curve/preset
of an fx-chain/particular effect from another event (a reference)"; "For all of them (fx-chain/curves/transitions and so on and so forth) -
all of them have the option of copying curves, choosing default presets, and user presets." Today chains
(with curves) have user presets and a clipboard; single effects get a Preset menu by `fx-preset-change`; curves,
transitions, masks, cameras, generator values and morpher patches have neither presets nor one copy gesture.

## What Changes

- **One head menu for every entity with values** — an effect slot, a chain (picture, sound, a track's), a
  curve, a transition, a generator/title, a mask list, a camera, a morpher patch: Copy · Paste · Presets ▸
  (built-in, then mine) · Save as preset… · Take from event…. A guard holds that every entity form draws it.
- **One preset store with a kind per entity** (the user store; factory presets in the binary, parsed by the
  same code): chain and slot presets exist; curve, transition, mask, camera, generator and patch presets are
  added. A curve preset stores its keys relative (domain 0..1 of its span, values in the row's unit) and is
  fitted to the target row's range.
- **Take from event…** (Vegas/Premiere "Paste Attributes", by pointing instead of the clipboard): the mouse pointer
  becomes a picker, a click on another event (or transition, camera block, track header) opens a checklist of
  what it has — picture chain, sound chain, their curves, geometry, masks, level/gain, generator values — with
  "keep timing / stretch to length" for keys; OK applies to the current target (or every selected event) in one
  undo step. For a curve the dialog also offers "Link instead" (a live link, R.61) — Q1.

## Capabilities

### Modified Capabilities

- `automation`: presets for every entity kind, curve presets in relative time, take-from as a checklisted paste
  with the key domain rules.
- `ui-reach`: the one head menu on every entity form and its guard; the pick gesture.

## Impact

- kt-model: clipboard blocks for transitions, masks, cameras, generator values, patches (`ops.rs`, the
  `FxSlotBlock`/`EnvelopeBlock` family); `take_from(source, target, Checklist)` producing commands.
- kt-app: `PresetStore` (generalising `FxPresetStore` with a kind), the head menu widget, the pick mode, the
  checklist dialog (a registry window row), i18n ×5.
- Format: shared chains (`Project.shared_chains`, an event's or a track's `chain_ref`) raise the `.kt` version by content;
  presets stay in the user store. OTIO: a planned row (each event gets its chain expanded).
- Idle: nothing runs; the pick mode draws only while the pointer moves.

## The owner's answers (2026-11-29, `docs/ktprompts/kkt-26.11.29.txt` lines 6–7, rows E3, E4)

- Q68 (Q1), whole: "Ask every time" — option (c): every take asks **Copy** or **Follow**, for a single curve and for a
  whole chain alike; a chain that is followed becomes a **shared chain** of the project, with a name, edited in one place
  (design D6).
- Q69 (Q2), whole: "Sets for everything" — option (b): built-in sets for every kind at once (design D7).

No question is left.
