# Tasks: agents-md

- [x] 1. The name. `git mv` of the eighteen `CLAUDE.md` to `AGENTS.md`; the root file gets the
  read-first list as its head (D2). The mentions rewritten by D8: code comments, `docs/`,
  `openspec/specs`, the active changes, the archive; the registries' pointer cells; the owner's
  order recorded in `docs/user-feedback.md`.
- [x] 2. The guards follow: `t4801` (the head's items, the root's own headings, the new list of
  paths), `t422` reads `AGENTS.md`.
- [x] 3. `.agents/` the home, `.claude/` the links (D3); the six commands thin, the archive skill
  complete (D4); `t4800` on the two links.
- [x] 4. `src/apps/kt-app/AGENTS.md`: the map of its sections and the repaired line (D5).
- [x] 5. `src/apps/kt-cli/AGENTS.md` (D6).
- [x] 6. `docs/orchestrator.md` without the Claude Code tools (D7).
- [x] 7. Proven on the branch tip: `cargo nextest run -p kt-cli` whole (130 passed, 1 skipped by its own reason),
  kt-engine's `t422`, clippy of kt-cli and kt-engine (rc 0, no warning on a changed line), the python guards
  (`lang-en`, `ktprompts-index`, `features-index`, `readme-check`, `specs-user-path`, `dist-check`),
  `openspec validate --all --strict` (85 of 85); t4800 and t4801 red on a broken tree first. NOT run here, by
  the disk (29 GB free against the whole rule's floor of 25; five trees' targets stand on it): kt-app's readers
  (`i18n_tests`, `reach_tests`, `font_tests::t100`) and the whole merge rule — `src/scripts/merge-rule.sh` runs
  at the merge, in a tree with room.
