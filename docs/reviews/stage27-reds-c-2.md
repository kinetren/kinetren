# stage27-reds-c, second look (284df29f..9fd15790): 1019's reach, the follow-ups of the first review

spec-engine, 2026-12-08. Read against `stage27-reds-c` at `9fd15790` (mosh-sharp): `683ad01f` (found-defects 1019,
t3662), `1554b23e` (the follow-ups of `stage27-reds-c.md`: t3663, row 1171), `9fd15790` (the delta of
`disk-cache-during-play`). I read the code only; nothing was built or run.

## Verdict

**Merge-ok.** F1 below should be fixed before `disk-cache-during-play` is archived. It does not block the stage-27
finish.sh: the rest stays bounded with it.

## 1019: the reach is seeded by what the person saw

- The mechanism is named right. The prerender wrote its own measurement of every moment it composed into the cost table.
  The planner seeds the reach from every heavy entry in that table. So each composed neighbour, measured heavy, became a
  seed, and on a heavy project the reach walked the whole timeline.
- The fix:
  - The table keeps `seen` per sample.
  - `note_composed` keeps an earlier `seen`, so a moment the preview measured stays a seed after the prerender
    measures it again.
  - The planner reads `seen_at_size`, and a done moment inside the reach is passed over instead of ending it.
  - The reach around one seen heavy moment is therefore at most `RUN_REACH` on each side, whatever the prerender
    measures. That is what t3662 proves, with a control that shows the former recording still walks (> 1000).
- The walk of the table's readers is complete:
  - the bars and `over` read every cost;
  - the render window's prediction reads every cost through `over`;
  - the kept moments do not read the table.
  `MAX_MOMENTS` (216 000) can no longer be filled by the prerender's own records, so its samples do not evict the seeds.

**F1. A moment the prerender measured light no longer ends the run.**
- Before, a neighbour the prerender composed and found light went into the table and stopped the reach there. This is
  `RUN_REACH`'s own doc: "a light one is composed once and ends the run" (found-defects 826).
- Now the planner sees only seen costs. A light neighbour the prerender composed is not in them. In the same state it is
  `done`, so it is passed over, and the reach goes on to the full 8. This costs two things:
  1. **One state.** A seen heavy moment beside unseen light moments composes up to 8 of them on each side, where it
     composed one.
  2. **After every edit.** `done` is cleared when the build's state changes. The light neighbours are in no list that
     stops them, so each rest after each edit composes them all again (up to 16 per edge of a seen heavy run). Before,
     their light cost stayed in the table across edits, and they were never composed again.
- The bound holds, so this is not 1019 again, but it is work at rest on a light project that it did not do before.
- **The fix.** Keep a light measurement as a stop, whoever measured it. Only a heavy one must not become a seed.
  - In `candidates`: seed from the seen costs, and break the reach at any moment measured light, from the full table.
  - Equivalently, `seen_at_size` can keep the prerender's light entries and drop only its heavy ones.
- **Test.** Add a case to t3662: the prerender measures the neighbours light. Then:
  - one seen heavy moment brings one neighbour on each side;
  - after `done` is cleared (a new state), the same plan brings none.
- **Doc.** The `RUN_REACH` doc and the scenario "A run known by one moment is one segment" should then say "a moment
  measured light, or one the preview measured".

## The follow-ups of the first review

| # | Closed by | Read |
|---|---|---|
| M1 | `restored_as` doc: "past `RESTORED_KEYS` the memory starts again" | matches `note_restored` |
| T1 | t3663 through `Player::restore_as_for_tests` | one store read for two present keys of one disk key; the copy's key is the second one; another size gets nothing. The size case reads the store once more and is refused by the size filter after the read; the test checks only the `None`, which is the claim |
| M2 | row 1171, open, owner named (`media-index`, `cache_folder.rs` `clear`) | right; the fix it names is the usual one |
| M3 | durability design, "The person's choices in the start record are written soft" | names what is lost, when, and the step (`later::save`) if a person loses a choice that way |
| 1168 | the row names the walk of `LIMIT_IS_THE_CHECK`: none starts a process | closed |

- **t3663 has one fragile point.** It assumes the second player has not restored `moments[2]` by itself before the
  first `restore_as_for_tests`. If it had, `restore` would answer from `display.holds` with no read, and the first
  assertion would fail. The playhead stands at 0 and the prerender is held off by `set_heavy_for_tests(u64::MAX)`, so
  today nothing asks for that moment. A comment saying so would keep it that way.
- **The delta and the main spec.** The 1019 scenario is in both. The delta's copy will replace the main one at archive.
  The 1162 scenario is in the delta only. Both are fine.

## Summary

| # | Where | What | When |
|---|---|---|---|
| F1 | `render_cache.rs` `candidates`, `run_prerender`; t3662 | a moment measured light, by anyone, ends the reach; only the prerender's heavy measurements seed nothing | before `disk-cache-during-play` is archived |
| — | t3663 | a comment: nothing else asks for the moment before the first restore | any time |
