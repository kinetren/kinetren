# Registry of the owner's message `kkt-26.12.20`

Source — [`kkt-26.12.20.txt`](kkt-26.12.20.txt) (verbatim, his message of 20.12.2026, 03:38). Columns and states
— as in [`v26.10-index.md`](v26.10-index.md).

## Registry

| # | Line | Claim (brief) | State | Address | Stage |
|---|---|---|---|---|---|
| M1 | 3 | "should I push master? did you fix everything?" | partial → **Not master for this:** master (`0a17e0fc`) does not carry the fix, so its push would show the same red `windows-picture`; master gets the fix with the next stage, after its finish run. **What is fixed:** both causes of `windows-picture` (found-defects 855) — the manifest of lavapipe in the registry, where an administrator's loader reads it, and FFmpeg for Windows taken as the `windows-test` job takes it — are in orch (`b6ac3286`, `82ed7832`), merge-ok of the reviewer, the guard t4645 with 33 cases; **the green is not shown yet** — only a run of the CI shows it, and the CI runs on every push of any branch: `git push origin orch-26-11-01:ci/windows-picture-855` tries the job without touching master (the job stays `continue-on-error`; a release is made by a tag `v*` alone). `windows-test` (found-defects 856) needed no fix of ours: the site's 503 stopped its download; that run would repeat it | `docs/found-defects.md` rows 855, 856; `.github/workflows/ci.yml` | 29 |
