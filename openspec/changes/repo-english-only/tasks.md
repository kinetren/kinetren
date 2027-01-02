# Tasks: repo-english-only

- [ ] 1. Translate `docs/` (md + txt registries, kkt line-by-line).
- [ ] 2. Translate `openspec/specs/` and active `openspec/changes/` (not archive).
- [ ] 3. Translate comments and doc comments in `src/` (rs, py, sh), `.github/workflows/ci.yml`, root `CLAUDE.md`; string-literal test data stays.
- [ ] 4. Translate `openspec/changes/archive/`.
- [ ] 5. Root `CLAUDE.md`: the standing rule (everything is written in English; owner's words are translated, pointers keep ids); amend `docs/user-feedback.md`'s keeping-rules accordingly + record this decision.
- [ ] 6. Guard `src/scripts/lang-en.py` + test wiring (mirror the existing guards; the file lands in `dist_guard.rs` FILES).
- [ ] 7. Guards' tests + clippy + `openspec validate` green on the branch tip.
