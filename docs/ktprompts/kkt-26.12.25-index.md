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
| з4 | 7 | maybe jemalloc by default — HIS WORD 25.12 late: «все же я хотел бы попробовать по умолчанию jemalloc» — the default try is ORDERED over the research recommendation | **partial → P7** (the default flip lands behind the measurement; the research doc memory-pools-research is merged, orch 4229ee41) | the allocator default flip + the A/B measurement — no note (no F-card named yet) | the memory agent ordered 25.12 late: jemalloc as the desktop default, the glibc fallback a feature, the A/B numbers against the research plan |
| з5 | 8 | convenient multicam; the morpher already swaps sources, but NOT "dumbly through the morpher UI" — it must be convenient, features are not thrown somewhere random — forbidden | **no → P5** | a multicam propose on the morpher engine ground — no note (no F-card named yet) | the cameras strip, cut-on-the-fly, the angles keys; designed for the flow |
| з6 | 9–10 | a cool point tracker (as in AE); it cannot be applied anywhere — the property system (binding one thing to another) is still not good; a separate request: implement the property system; we tried before with no visible results | **no → P6 the tracker; P4 the property system before it** | the property system first (the previous attempt ground found and read) — no note (no F-card named yet) | the tracker on top of the property system; both after з1/з7 |
| з7 | 11 | a convenient mechanism of classic masks; the current one is a mess | **no → P3, one area with з1** | a classic-masks propose to be written — no note (no F-card named yet) | the shape-masks flow beside the wand rework; one masks-area ground |
| з8 | 12 | compose new feature-request prompts from kt-prompts, from the indexed foreign features (docs/features), and from the internet — what editors live on | **no → P8, a research agent, parallel** | the compose itself — no note (a meta-request, no feature card) | a ranked list of new feature prompts for the owner word |
| з9 | — (26.12 late) | a benchmarking BINARY; the main code built as a LIB with thin executables pulling what they need — this also shortens the build | **no → P7, with з4** (the bench binary serves the jemalloc A/B) | the kt-app lib restructure propose (bin-only crate today) — no note (no F-card named yet) | the benchmark binary + the lib split, designed not to lengthen the build |
| CI | 1 | «Чини CI» — the two job logs of master e600b0b2 given by signed links | **no → P1, before everything** | the two reds named from the logs at 14:1x — t3729 (the exchange version 23 vs the test 19; the loudness cascade) and t4933 (the crash window event loop on a non-main thread on real Windows); both ordered to agents 25.12 | no note (CI cures, no feature card) |

His own priority order is quoted above; the CI cures and the wand/masks reworks are the P1/P2/P3 agents of 25.12.
