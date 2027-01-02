# Proposal: docs-rulebook

> Ordered by the owner in chat, 2027-01-02, on `docs-live-only`: "Let's clean more… I thought defects, feedback
> and orch would be deleted too."

## Why

`docs-live-only` cut the three registries to what is in force; the owner meant them gone. What kept them alive
was not their content — the rules won in them stand in the checklist and the specs, his words in `docs/ktprompts/` —
but the places that sent to them: two spec requirements (the owner's answer "recorded in `docs/user-feedback.md`";
a second try acknowledged by "a found-defects row"), the OpenSpec context every proposal is given, the second-try
check of `finish.sh`, a guard's list, and about a hundred pointers.

## What Changes

- **Deleted**: `docs/found-defects.md`, `docs/user-feedback.md`, `docs/orchestrator.md`.
- **The orchestrator's rules, condensed** (415 → 187 lines, history and repeats out) into the root `AGENTS.md`
  as the section "The orchestrating session"; the root's items 3 and 4 and the rules that sent to the three
  files say where a thing goes now: his words to `docs/ktprompts/`, a found defect to the spec of the change
  that fixes it, a round's rule to the checklist or a spec in the same change.
- **The second-try check** (`src/scripts/second-tries.py`, t3675): a live scenario green only on its retry is
  acknowledged by a comment line of its own file (`src/scripts/live/<name>.py`: "second try" and that run, naming
  the cause), not by a row of a list; the line leaves with the fix. The merge rule's defect-row stage is gone.
- **Specs**: `durability` — the owner's answer is recorded in `docs/ktprompts/`; `distribution` — the second try
  is acknowledged in its scenario file.
- **Pointers** (107 lines in 75 files): features notes, the Why-lines of specs, CONTRIBUTING, owner-checks, the
  channel plan, the crate instruction files, code comments and scripts name the thing, not the file.
- `openspec/config.yaml`: no "chronicles" file; a round is registered in `docs/ktprompts/` and its rule goes into
  the checklist or a spec.

## Capabilities

- `durability`, `distribution` (one requirement each, modified); the rest is documents.
