# Review: two small answers to the t1671 guard — `c8cf0d8d` (start-window-1262's new tip) and `16a75319` (media-identity-fresh's new tip) — 2026-12-24, 05:32

Reviewer: spec. Scope: the order of 05:28. Two commits of three-to-seven lines, read whole against their parents. Nothing was built or run — the author's numbers:
t4834 green after the edit (0.044 s); `test(/t1671/)` green, the filter 8 of 8, kt-media whole 146/146 on `16a75319`; her wine stand proved the eight tests on
`a5e45228`, and `a5e45228..16a75319` touches only `dist_guard.rs` — no new stand needed, no Windows-only lines in either range (her grep). The four document guards
rc 0 in my tree.

**Verdict: merge-ok c8cf0d8d, merge-ok 16a75319.**

- **`c8cf0d8d`** — t4834's poll is bounded by `kt_time::test_deadline()` instead of the test's own 2 s, the caught assert keeps saying what a miss means ("the press
  is caught between the halves: … at once — not never"), and the comment names t1671. **My verdict on `0f29efac` stands in full**: the `RenderHold::Commit` gate is
  the race's place in both codes, the reset is proven "at once — not never" by a deadline-bounded wait whose failure names itself, and `forward_fill == 0` past the
  first quantum is untouched.
- **`16a75319`** — my W-A taken by the third way, the conforming one: the 5 s bound is not dropped, it is REGISTERED in `LIMIT_IS_THE_CHECK` as what it is — a
  ghost-join detector whose bound IS the check (a leftover registration hangs the ensure for the whole `HASH_JOIN_CAP`; the class is close-while-busy's bounded
  close). t1671's guard accepts a named limit-check; the pair's comment carries the class and the row. W-A answered.

## Re-check — `48b466b9` (media-identity-fresh's new tip) — 2026-12-24, 05:44

**merge-ok `48b466b9`.** The author took both halves of my W-A's "drop or print": the 5 s assert is gone from t4833, the third ensure's time is printed with the
comment that says which number is which (a leftover registration holds the ensure the whole `HASH_JOIN_CAP`, correct code returns in milliseconds), and the
`LIMIT_IS_THE_CHECK` pair went with the line. The two lanes' waits stay bounded by `test_deadline()` as they were; the direct third call hangs only if the product
hangs — the class of any direct call, and the ghost scenario cannot hang it (a fresh ensure leads itself and errors at once). Her numbers: `test(/t1671/)` green,
the filter 8 of 8, kt-media whole 146/146, guards rc 0, validate 80/80; her wine stand of the eight on this tip is running, as she promised.
