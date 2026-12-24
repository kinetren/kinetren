# Review: the merge `dd1a5a21` — orch (with bad-gpu-is-said + telemetry + the consent gate) merged into `native-report-windows` — the four asks of 23:08 — 2026-12-24, 23:12

Reviewer: spec. Scope: the order of 23:08; the merge read at its four points (the absorb's position and its textual sign, the t1311 list, the rows' ownership, the
rows block). Nothing was built or run — her numbers on the merged tree: kt-app whole 981 run / 980 passed (t1621 red under a foreign parallel suite, GREEN alone at
2.1 s, the rerun named), the container check 0 errors, dist_guard 37/37, the eight guards, validate 82/82, wine whole kt-app 977/977. The four document guards rc 0
in my tree.

**Verdict: merge-ok dd1a5a21** by all four asks; the merge of `native-report-windows` into orch awaits the stand r16c and the fix's verdict, as you ordered.

1. **The seam reads right on a refused launch.** `absorb_native_report()` is the FIRST statement of `app::run()` (`app.rs:13672`), ABOVE the refusal block
   (`:13680`-`:13711`) — the call site's comment names the r11 case itself ("the launch that itself refuses and exits must absorb it too, or a real death would sit
   in `kt-app-crash.raw` through a refused start and never reach a report"). The sign is textual (`fault-record[` / `signal: `), and the comment names why nothing
   of this process's own can be gathered by mistake ("this process has written nothing yet"). The gather renames the raw to `.seen` (supervisor::gather's
   `replace_file`), so **the second run after a death finds nothing — one report, not two**; a refused start that itself dies natively writes a REAL record after
   the absorb, and the next start gathers it (correct — it was a death).
2. **t1311's list names the token, the file, the exact count — with the reason at the entry**, not the five places individually. The ALLOWED entry is
   `("journal.rs", "eframe::storage_dir(", 3)` and the comment at the entry names the two of the three: the old folder's own formula (row 1368) and the t4941 seam
   with the real eframe ("a path that is read and compared, no file touched"). The scan truncates the file at t1311's own position, so the test-module uses
   (t4938/t4941's two) are not counted — the five places you name = three counted + two test-side. t1311 green at `dd1a5a21`. The count form is the stricter one:
   any ADDED use anywhere in journal.rs's code is red immediately.
3. **The rows' ownership resolved exactly as stated.** 1370/1372/1373 = hers, five cells each, no blank inner cells; 1366/1367/1368/1369/1371/1375/1376 = orch's —
   byte-for-byte equal to `fd749d6b`'s (md5 per row, checked). Row 1370's what-cell in the past tense ("stood only behind KT_FAULT_RECORD" — the cure stands the
   catcher ALWAYS), as said.
4. **Rows 1387–1399 do not exist at `dd1a5a21`** (nor on her branch before the merge). The rows the merge carries in the 1370s are 1370/1371/1372/1373/1375/1376,
   five cells each. If `1387–1399` is the reserved block for her next rows, it is empty in this tree — the numbers land when the rows do.

## Not verified — what a run would tell

The stand r16c (two launches in one folder: the death with the catcher's record, then the refusal with the absorb) — running; its result + my line on the fix =
the merge decision for `native-report-windows` into orch.
