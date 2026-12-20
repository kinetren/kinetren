# Registry of the owner's message `kkt-26.12.20`

Source — [`kkt-26.12.20.txt`](kkt-26.12.20.txt) (verbatim, his message of 20.12.2026, 03:38). Columns and states
— as in [`v26.10-index.md`](v26.10-index.md).

## Registry

| # | Line | Claim (brief) | State | Address | Stage |
|---|---|---|---|---|---|
| M1 | 4 | "should I push master? did you fix everything?" | partial → answered at 03:45 and corrected at 03:50 by his next word (M2): master (`0a17e0fc`) does not carry the fix yet — it comes to master with stage 29, after its finish run, and the job's first green run is that push of master alone. **What is fixed:** both causes of `windows-picture` (found-defects 855) — the manifest of lavapipe in the registry, where an administrator's loader reads it, and FFmpeg for Windows taken as the `windows-test` job takes it — are in orch (`b6ac3286`, `82ed7832`), merge-ok of the reviewer, the guard t4645 with 33 cases; **the green is not shown yet** — only a run of the CI shows it, and that run is the push of master that closes the next stage. `windows-test` (found-defects 856) needed no fix of ours: the site's 503 stopped its download | `docs/found-defects.md` rows 855, 856; `.github/workflows/ci.yml` | 29 |
| M2 | 8 | "I will never push anything but master; you may not even suggest it" | no → a rule of his, not a claim of the program: he pushes master alone, and a push of any other branch is never offered to him again — not as a step, not as an option. What only the CI can show waits for the next stage's push of master and is named as not verified until then. The words that offered it are corrected where they stood: row M1 of this registry, `docs/build-queue.md` ("The owner's push"), `docs/orchestrator.md` › Reports to the owner (the rule written), `docs/user-feedback.md` | `docs/orchestrator.md` › Reports to the owner; `docs/build-queue.md` | 29 |
