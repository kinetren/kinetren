# Registry of the owner's message `kkt-26.12.25`

Source — [`kkt-26.12.25.txt`](kkt-26.12.25.txt) (verbatim, his messages of 25.12.2026, about 14:05–14:20, with the two
signed log links of the CI jobs of master `e600b0b2`). Columns and states — as in [`v26.10-index.md`](v26.10-index.md).

His own priority order (verbatim: «Зарегистрируй запросы, нужно отдельно расприотизировать их, очевидно что не надо
лететь сразу делать pointracker т.к. например у нас криворукий magicwand совершенно неудобный и криво работающий,
поэтому его починка будет приоритетнее, а еще приоритетнее это починка ci, но параллельно можно другие задачи брать»):

**P1 the CI reds of `windows-test`/`windows-picture` → P2 the magic wand (з1) → P3 classic masks (з7, one area with
з1) → P4 the property system (з6's second half — the ground з6 stands on) → P5 multicam (з5) → P6 the tracker (з6's
first half, after the property system) → P7 the memory/allocator questions (з2+з3+з4, an investigation first) →
P8 the new feature-prompt composing (з8, a research agent) — P7 and P8 run in parallel with P2–P6.**

## Registry

| # | Line | Claim (brief) | State | Address | Note |
|---|---|---|---|---|---|
| з1 | 4 | the magic wand works awfully, is very inconvenient and unclear how to use | **no → P2, the top feature** | the wand-follow change is the address — no note (no F-card named yet) | the UX halves: the row, the keying, the review flow + a UX propose of the whole wand flow |
| з2 | 5 | the Diagnostics caches row "device" (~1000, jumps to 789) — what are these? heavy handles thrown around during playback without reuse? | **no → P7, an investigation first** | kt-gpu device/cache accounting + the diagnostics surface — no note (no F-card named yet) | a research agent answers with the numbers, then the reuse propose |
| з3 | 6 | do we hit the system allocator for every little thing — where are our own light pools? | **no → P7, with з2** | an allocation audit of the hot paths — no note (no F-card named yet) | frames, keys, the pass samples; research first, pools second |
| з4 | 7 | maybe jemalloc by default — HIS WORD 25.12 late: «все же я хотел бы попробовать по умолчанию jemalloc» — the default try is ORDERED over the research recommendation | **done memory-pools-research (kt-alloc, agent-mem-1 2e77dd400): jemalloc the desktop default; Windows keeps the system allocator (no msvc jemalloc); `KINETREN_ALLOC=system` the kill-switch; tests t9000 t9001 t9002 t9003 t9004 t9005; the A/B per the research plan — parity, jemalloc marginally ahead (~0.5 % V-fps, ~1 % CPU), the table in the research addendum 72ba87b03; `scripts/windows-test.sh --check` green** | the allocator `src/libs/kt-alloc` — no note (no F-card named yet) | the flip landed FIRST as he ordered, the numbers decided after; the recommendation "not a default flip" is overridden by his word and recorded in user-feedback.md |
| з5 | 8 | convenient multicam; the morpher already swaps sources, but NOT "dumbly through the morpher UI" — it must be convenient, features are not thrown somewhere random — forbidden | **no → P5** | a multicam propose on the morpher engine ground — no note (no F-card named yet) | the cameras strip, cut-on-the-fly, the angles keys; designed for the flow |
| з6 | 9–10 | a cool point tracker (as in AE); it cannot be applied anywhere — the property system (binding one thing to another) is still not good; a separate request: implement the property system; we tried before with no visible results | **no → P6 the tracker; P4 the property system before it** | the property system first (the previous attempt ground found and read) — no note (no F-card named yet) | the tracker on top of the property system; both after з1/з7 |
| з7 | 11 | a convenient mechanism of classic masks; the current one is a mess | **no → P3, one area with з1** | a classic-masks propose to be written — no note (no F-card named yet) | the shape-masks flow beside the wand rework; one masks-area ground |
| з8 | 12 | compose new feature-request prompts from kt-prompts, from the indexed foreign features (docs/features), and from the internet — what editors live on | **no → P8, a research agent, parallel** | the compose itself — no note (a meta-request, no feature card) | a ranked list of new feature prompts for the owner word |
| з9 | — (26.12 late) | a benchmarking BINARY; the main code built as a LIB with thin executables pulling what they need — this also shortens the build | **done app-lib-bench (agent-mem-1 0ce229558): kt_app the lib (the whole module tree), `kinetren` the thin executable; `kt-bench` runs decode-frames / ledger-probe / audio-quantum with ns + allocation counts per op; the build measured NOT lengthened (a warm dev rebuild of kt-app 35.7 s → 32.1 s); the kt-app suite 991 green; the audio-quantum bench is the live form of t2684; windows --check green 36cfc0df9** | the lib split + `src/apps/kt-bench` — no note (no F-card named yet) | propose 233fe7830, apply 0ce229558; the review of 26.12.26 cured in agent-mem-1 (the arena's base alignment, the exactly-full counter, the crate's CLAUDE.md, user-feedback, these rows) |
| CI | 1 | «Чини CI» — the two job logs of master e600b0b2 given by signed links | **no → P1, before everything** | the two reds named from the logs at 14:1x — t3729 (the exchange version 23 vs the test 19; the loudness cascade) and t4933 (the crash window event loop on a non-main thread on real Windows); both ordered to agents 25.12 | no note (CI cures, no feature card) |

His own priority order is quoted above; the CI cures and the wand/masks reworks are the P1/P2/P3 agents of 25.12.
