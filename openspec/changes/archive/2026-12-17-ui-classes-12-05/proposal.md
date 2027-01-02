# Proposal: ui-classes-12-05

## Why

The owner's remarks of 2026-12-05 (`docs/ktprompts/kkt-26.12.05.txt`, rows H14–H18, H27, H32, H33) and his closing line:
"everything I listed on usability - these are examples, such screw-ups must be fixed everywhere and not allowed in the future". Each
item is a CLASS of kt-app's UI checklist (items 28–41); the fix goes to every place of the class and a guard holds it.

## What Changes

- Every window moves by its title (H15; item 30): an anchor places a window first, never pins it.
- Further items of the round as they land (H14 control width, H16 compliance scope, H17 markers clear/resolve/ignore,
  H18 a note readable, H27 analysis progress, H32 Esc order, H33 Enter applies).

## Capabilities

### Modified Capabilities

- `ui-reach`: windows movable.

## Impact

kt-app only.
