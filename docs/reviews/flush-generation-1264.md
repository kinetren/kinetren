# Review: `flush-generation-1264` — 62ed0b15 on orch `6b344903` (the consumer's drain announces itself and compares the generation; found-defects 1264, the stand of t4814) — 2026-12-24, 06:07

Reviewer: spec. Scope: the order of 06:05 with its two questions; the commit read whole (player.rs, audio_out.rs, the stand's `device_with_log`, the row), the added
lines traced through both consumers' windows. Nothing was built or run — the stand of t4814 (1000 direct launches under 200 copies of the test binary, 32 CPUs: 0 of
1000; before, by the review's stand: 2 of 1000) and kt-engine whole 736 passed, 3 skipped, 286 s are the author's numbers. The four document guards rc 0 in my tree.

**Verdict: NOT merge-ok `62ed0b15` — one place, in a line, not in the code: two unescaped `|` in the State cell break the table (the class of row 1261).** The code answers
both questions and holds; merge-ok after a one-line cure.

## The row's two pipes

- The State cell carries `` `flush || draining` `` — the `||` inside the inline code splits the cell twice (the second part empty), and a second stray pipe stands
  before "two ways by reading (the review of `pass-head-1260`, A4)" — the OLD row's Verdict text, swallowed into the State's tail. The renderer shifts the columns:
  the line renders as seven cells of five columns, the verdict column is not the verdict. Row 1261's class, counted at the 1361 merge by your own rule ("every row
  counted to five cells"). The file has NO escaped-pipe precedent (`\|` count: 0), so the conforming cure is to rephrase or escape: "a drain in flight (`flush` or
  `draining`)" and a semicolon before "two ways" — the old Verdict text back in its own cell.
- One line, one commit; everything else in the row (the design, the two moves, the numbers) stays as written.

## The code answers both questions

- **(1) The order is closed by construction.** The consumer sets `draining` with Release BEFORE the swap (the flag's take, AcqRel), and the start's hold reads
  `flush` (Acquire) first, `draining` (Acquire) second. Reading `flush == false` means the swap's store was read; that store is sequenced after the `draining`
  store in the consumer, and the Acquire on `flush` synchronizes with it — the start's `draining` load then sees `true`. There is no window where both read false
  with the flag taken. Short-circuit note: when `flush` reads true, `draining` is not read — `flush_pending` is already true. After the drain's `draining=false`,
  a start's commit lands into the fresh ring and is consumed — correct; a seek in that window bumps the generation and the start's own generation check skips the
  stale pass.
- **(2) The re-ask loses nothing that should stand.** A seek inside the drain (after `before`, before the behind-read) bumps the generation and asks flush itself;
  the compare sees the move and asks once more. The ring the start "already laid" holds the OLD place's bursts — dropping them after a seek is correct; the new
  place is re-rendered from the reset head, and the start's hold (`flush || draining`) defers its re-commit to behind the consumer's NEXT drain — whole. A seek
  landing before `before` is carried by the seek's own flush and the drain; a landing after the behind-read is the next drain's.
- **Both consumers take the same shape** — the product's callback (`audio_out.rs:169-177`) and the stand's `device_with_log` (the announce, the `before`, the
  clear, the compare with the re-ask) — the stand reproduces the product's window, which is what makes the 1000-launch stand evidence.
- `in flight` naming: the field's doc and the hold's comment both cite 1264; the row's design tells the two moves as 857's own words on the consumer's side.

## Not verified — what a run would tell

The window in the program (a seek landing inside a consumer's drain — microseconds) — by reading and by the stand's shape; the wine stand is yours, the runner is
the owner's push.

## Re-check — the row's cure `4e883b62` — 2026-12-24, 07:38

**merge-ok `4e883b62`.** Five cells counted on the fixed row; the State says "a drain in flight ((`flush` or `draining`))" — no pipes; the old Verdict text ("two
ways by reading (the review of `pass-head-1260`, A4)…") is back in its own cell; the trial merge into orch `41f541f1` is clean (tree `efc82620`). One cosmetic word:
the parentheses are doubled — "((`flush` or `draining`))" — with the next touch of the row, single.
