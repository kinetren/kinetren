# Proposal: docs-live-only

> Ordered by the owner in chat, 2027-01-02: "No history — to the trash. What is truly valuable should have been
> in the specs."

## Why

Asked what `docs/reviews/`, `found-defects`, `user-feedback`, `build-queue` and the dated audits are for, the
owner's answer was that they are dumps: append-only, hard to read, and whatever is worth keeping is — or should
be — in the specs. Measured before the order: 119 review files of which living documents named 2; 650 defect
rows of which 326 were closed although the file's own rule since 2026-11-04 says a fixed row leaves it; 3 584
lines of feedback of which the rounds of September–December took all but the first 30; a queue journal around
three paragraphs of test-number blocks; three audits read by nothing but pointers. Every "write it down so it
does not happen again" had been answered by appending to a file.

## What Changes

- **Deleted** (124 files): `docs/reviews/`, `docs/engine-audit.md`, `docs/cache-audit.md`,
  `docs/architecture-review-26.11.17.md`, `docs/build-queue.md`, `docs/owner-questions.md`.
- **`docs/found-defects.md`**: the closed rows leave (326 of 650); the open, the unclear and the partly fixed
  stay (324); the head states the rule and the order.
- **`docs/user-feedback.md`**: the rules of keeping it and the cross-cutting table stay (30 lines); the 31
  rounds and the dated entries leave; one note says where a won rule stands. New rounds are written there as
  before.
- **`docs/orchestrator.md`**: the stage paragraphs 28–30, "Current plan (2026-11-06)" and "Standing go
  (2026-11-09)" leave (history and a table that is gone); the blocks of test numbers stay in it, as the place
  the queue file used to hold; a fixed defect row now leaves the list.
- **Pointers in living places** follow: twelve "Why:" lines of the specs, two crate instruction files, eight
  code comments, three feature notes, `owner-checks.md`, the channel plan, the root rule about a limit set
  before 2027-01-02. Records keep their words: the owner's claims and their registries, the archived changes.
- **Kept as live**: `docs/guide/` (the program's own help), `docs/features/` (the reconnaissance the owner's
  rule asks for), `docs/ktprompts/`, `owner-checks.md`, `future-items.md` (his deferred items),
  `owner-check-deadline-priority.md` (check C21 is open), `architecture.md`, `file-format.md`,
  `media-index.md`, `flatpak.md`, `youtube/`.

## Capabilities

- None of the product: documents.
