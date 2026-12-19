# Review: follow-ups-s28 — 23c44268d09bbe2a5634a1a3232f7b7c94a463b1 (features-slow's branch, on orch `8e1ebec0`) — 2026-12-17

Reviewer: spec. Scope: the branch's own commits from `20edf851` to `23c44268` — 38 files, +1777/−111: the guard of
found-defects 852, the change `ffmpeg-download-keep-first` (1047, 1250), the kt-app advisories of the step-1 review,
the change `forgotten-cache-folder` (1049, 1251), the closing of the first full runs' finding (E0609), and the design
re-work of wand-follow 2.4 (`90b4964a`, its own verdict in `docs/reviews/wand-follow-s4-3.2-design.md`). Read by
reading and by scripts on an export; nothing built, nothing run.

**Verdict: merge-ok 23c44268d09bbe2a5634a1a3232f7b7c94a463b1.** No number collision with orch: the conflict the
orchestrator's trial merge shows is textual, and its resolution is to keep both sides. Three advisories, none held for.

## Verified by reading

- **Guard 852** — t4800 (`src/apps/kt-cli/tests/dist_guard.rs:1932`), t4801 (`:2079`), t3685 (`:1811`): each backticked
  path in `AGENTS.md` exists from the root — wildcards and `<placeholder>` allowed, a bare name beside the previous
  path, in the root, or as the tail of a path named in full elsewhere — and each quoted heading stands in the
  `CLAUDE.md` the same item names. Linux only, as the row says. Row 852 is fixed with its three runs named.
- **`ffmpeg-download-keep-first`.**
  - `download_and_install` (`src/apps/kt-app/src/ffmpeg_setup.rs:216-256`): a folder of the final name found at the
    rename step (`:242-243`, `symlink_metadata`) is not touched — the answer is `KEPT` (`:208`), the archive and the
    partial folder go, nothing is installed. The owner lock `.download-<pid>.lock` is made and locked before the first
    byte (`:227-230`, `attempt_lock` `:262-271`), let go after the attempt's files went and before its own file is
    removed (`:253-255`).
  - `remove_stale` (`:455-492`) judges an attempt once, before anything of it goes: with a lock file, its age and
    whether it is free (`judged`, `untouched(&lock)`, `lock_free` `:496-502`); without one, the entry's own age. The
    witness is kept when the sweep meets the lock file first — the red of the first green run, as row 1250 says. A file
    system that gives no lock is named in the doc comment (`:258-261`): the age rule stands alone there.
  - The class is in the design and the callers are walked: one product caller of `download_and_install` (`:727`, the
    window's job), and its match reads `Err(e) if e == KEPT` (`:759-763`) before the generic arm — facts forgotten, the
    mirrors' list gone, the line in the error style; every other caller is a test.
  - t4802 (`src/apps/kt-app/src/reach_tests.rs:6373`): the download's answer and the folder whole, then the window —
    the kept line shown, nothing of the success block, `installed` none, Download gone, Rescan and Open folder there;
    its wait bounded by `kt_time::test_deadline()`. t4803 (`ffmpeg_setup.rs:1417`): a child process holds the lock and
    the sweep leaves the attempt's files whatever their age. Both shown red on the old product hunks, as rows 1047 and
    1250 record.
- **The advisories of the step-1 review.** `LOCK_WAIT` is `kt_time::TEST_WAIT` under `cfg!(test)` and ten seconds
  otherwise (`src/apps/kt-app/src/app.rs:12316`); `LockAsk.past_bound` is `#[cfg(test)]` (`:12310`), and `lock_left`
  reads it under `#[cfg(test)]` (`:12292-12298`) — the read under `cfg!(test) &&` that broke the product build (E0609)
  is gone (`d76ea129`).
- **`forgotten-cache-folder`.** `Folder::forget` retires (`src/libs/kt-media/src/cache_folder.rs:474-477`,
  `retired` `:405`): a retired folder's writes keep nothing, `made()` answers "the cache folder moved or was removed"
  (`:699-700`), the stamps are not saved. `sweep_untitled` takes an ownerless `untitled-<pid>-<ms>` older than
  `OWNERLESS_STAYS` — an hour (`:172-196`, `named_at`). A refused removal is one record of the trace (`:1379`), by the
  seam `refuse_removal_for_tests` (`:1293-1304`). t4804, t4805, t4806 (`src/libs/kt-media/tests/cache_folder.rs:652`,
  `:700`, `:924`); t4805 is in the capture guard's list, as its task says.

## Verified by scripts, on an export of the branch (`openspec/` is orch's since `8e1ebec0`)

- `openspec validate --all --strict`: 93 of 93 — orch's 91 and the two new changes.
- **Every delta carries the main spec's text.** The hand edit of `openspec/specs/media-index/spec.md` (the requirement
  "A folder the program removes is let go first" reworded, a `- **PATH**` line under t3838's scenario) stands in the
  delta of `forgotten-cache-folder` word for word, so the archive deploys it and does not revert it; and the archived
  delta of `win-paths-folders` is EQUAL to that main text again (it is edited on the branch too). The two deltas of
  keep-first are main's text plus their additions (`ui-reach`: one sentence and one scenario with its PATH and TEST
  t4802; `media-index`: two sentences and two scenarios with TEST lines). Every new scenario has its `TEST tNNN (path)`
  line, and the walked one its `- **PATH**`.
- **None of the three deltas goes stale with archive-16**, in either order of merging: the seventeen main specs that
  archive-16 deploys into do not touch these three requirements — their text at `703f9feb` equal their text at
  `8e1ebec0`, by script.
- **No number collision.** The branch adds rows 1049, 1250 and 1251 (the last two in features-slow's block) and tests
  t4800–t4806; orch has none of them (the only mentions of those tests on orch are in documents). It rewords rows 852,
  1039, 1040, 1041, 1044, 1047 and 1048, and adds none of 853–856.

**The conflict, and how it resolves.** In the trial merge with orch `7959160f` (`git merge-tree --write-tree`) the
markers stand at `docs/found-defects.md:352-358` only: orch's side is rows 855 and 856, the branch's side is row 1048
reworded — rows 1042–1048 sit after row 854 in that table on both sides, as they did before. Keep orch's two rows, then
the branch's 1048. Nothing else conflicts (38 files in the merged difference, as on the branch).

## Advisories

- **A1. One tense in What's new.** The second new line (`docs/guide/whats-new.md`, "A download that stands still keeps
  its files"): "the other copy's download no longer took the waiting one's files" — the paragraph then says "Each
  download now holds its files by a lock". Write "used to take the waiting one's files", and the before and the now
  stand apart. The first new line and the unnamed-project line are right as they are.
- **A2. A clause with no assertion of its own.** t4802's doc comment and the `ui-reach` delta say "nothing is rescanned
  until the person asks", but the test has no assertion that a rescan was not asked: `rescan_wanted` is taken by the
  frame (`ffmpeg_setup.rs:856-857`) before the test reads the state, and with nothing installed a rescan would change
  nothing the test looks at. The clause stands on the arm's path — the `KEPT` arm (`:759-763`) sets no flag — which is
  right by reading. Say so in the test's comment, or count the calls of `ffmpeg_rescan` behind a `#[cfg(test)]` seam.
- **A3. Before each archive** (task 3.2 of both changes, open): the dry run in a `mktemp -d` copy, and the compare by
  script once more if `media-index` or `ui-reach` moves on orch before it — the three deltas are MODIFIED requirements,
  and the archive writes their whole text over main's.

## Not verified

- The host's numbers — the whole of kt-app 960 of 960, the whole of kt-media 140 of 140 — and the wine run on this sha
  (`<notes>/wine/followups-s28-23c44268.log`, read by me: `10 tests run: 10 passed (2 leaky), 2832 skipped`, `exit 0`;
  t4803 and t4804 are the two leaky — each starts a child process by design, which holds the pipes it inherited; on
  "leaky", `docs/reviews/rest-wake-t4507.md`).
- keep-first on a real Windows where a removal is refused: never run, the change's own words.
- The merge itself, and the guards on the merged tree.
