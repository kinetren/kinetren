# Proposal: repo-english-only

> Ordered by the owner in chat, 2027-01-02. The repository is written in English, everywhere.

## Why

The owner walked the tree with the orchestrator and found the owner's own words quoted verbatim
inside code comments, scripts, CI comments, specs and internal docs (e.g. `src/libs/kt-model/src/multicam.rs:6`,
`src/apps/kt-app/src/reach_tests.rs:11537`, `src/scripts/live/bindings.py:5-8`, `.github/workflows/ci.yml` x7).
A quote of a request or a decision pasted into the code is not acceptable to him. He decided:

1. Everything in the repository is written in English — declared outright, without naming any script.
2. The archive is translated too (`openspec/changes/archive/`).
3. The registries are translated too (`docs/user-feedback.md`, `docs/ktprompts/*`) — the verbatim-wording
   rule of `docs/user-feedback.md` is retired by this same decision.
4. Commit messages are not touched (48 historical subjects keep their quotes); the rule holds from now on.
5. A guard enforces it.

## What Changes

- All Russian text in code comments, doc comments, scripts, CI comments, specs, docs, registries and
  archived changes becomes English (a faithful translation; pointers to `kkt-*` files keep their item ids).
- `docs/ktprompts/*.txt` registries are translated line-by-line (one output line per input line) so that
  every "line N" pointer in the tree stays true.
- The root `CLAUDE.md` gains the standing rule; `AGENTS.md` keeps pointing at it.
- A source-scanning guard (`src/scripts/lang-en.py`, wired like the other guards) fails the build on any
  non-English text outside the product's i18n catalogs (`src/apps/kt-app/i18n/`) and outside test data
  (Cyrillic inside Rust string literals — localized product mirrors and text-shaping fixtures — is data, not prose).

## Capabilities

- New: `repo-language` (the rule and the guard).
