# Review: fx-outputs-dot-memo A1' (fx-graph-outputs 4.3) — 0a27e0d018c75f4d7f81a033454c65b5055df580 (fx-outputs-dot-memo, on 661196dc from orch 811d6bf3)

Reviewer: spec. Scope: `git diff 661196dc..0a27e0d0`, one file, `src/apps/kt-app/src/node_editor.rs` (+11/−10): the
memo's check on a frame with an output dot hovered. Read only; nothing built or run. The interface touched is the
dot's hover hint; the checklist (1–43) is walked by number below.

**Verdict: not merge-ok — one blocker (F1), which two lines close; merge-ok once F1 is fixed and its walk is
written.** Two advisories.

## What holds

- **The memo's key is still exactly what `reads_beside` reads.** Its inputs are the lane's effects, the lane's
  wiring, the place and the output. The effects are compared one by one, as before (`:1579`). The wiring was compared
  by value and is now reached through the strip: `Strip::wiring` is `wiring_of(&self.links, &self.lane, lane)`
  (`kt-model/src/fx_strip.rs:445-447`), a pure function of the strip and the lane, and the lane is in the strip
  itself (`chain_graph`: `of = lanes_now(&edit)`, `strip = Strip::new(edit.links, &of)`, `:768`, `:772`), so an equal
  strip gives an equal lane and an equal wiring. `Strip` derives `PartialEq, Eq` over `links`, `lane`, `from`,
  `out`, `next` (`fx_strip.rs:132-141`): no float, nothing that can fail to compare. The place is compared (`at`),
  and the output, the slot and the editor are in the memo's id (`:1576-1577`).
- **The check of a hovered frame collects nothing.** `mine` is a closure walked three times (`:1575-1579`:
  `position`, `count`, `zip`); no `Vec` of the lane's slots and no `Vec<SlotInputs>` is built; `get_temp` clones an
  `Arc`. The wiring and the strip's clone are made on a miss only (`:1587-1588`).
- **The callers of what the change moves:** `BesideMemo` has one site (`:407`, `:1578`, `:1588`); nothing reads the
  old `wiring` field elsewhere.
- **t4612** (`node_editor_tests.rs:2236`, its PATH `:2231-2234`; the scenario in
  `openspec/specs/plugins/spec.md:831-835`): twelve hovered frames with a moving pointer ask the plan once; a chain
  changed under the pointer asks once more and the words follow. Unchanged by this commit, as it should be.
- fx-graph's run (179 passed, `cargo check --workspace --all-targets`, clippy) is its report; not mine to repeat.

## F1 (blocks) — the frame still allocates, and the class is not walked

The subject says "a frame with an output dot hovered allocates nothing". By reading, the same block allocates on
every frame:

- `node_editor.rs:1593`: the dot's hint text. `tf!` is `i18n::interp`, which starts from
  `String::with_capacity` (`i18n/mod.rs:185-187`, `:224-228`). It runs for EVERY extra output dot on EVERY frame of
  the graph, hovered or not, because `text` is built before `hint_into` looks at `hovered()` (`:1594`). On a hovered
  frame `hint_into` copies it once more (`app.rs:11250-11251`).
- kt-app's rule is exact here: a hint is "built only while hovered: a `tf!` per frame on a toolbar is an allocation
  per frame" (`src/apps/kt-app/CLAUDE.md:643`), beside "No allocations/clones of structures in draw paths per
  frame" (`:45`).

So A1' as scoped (the two vectors) is closed, the subject's sentence is not true, and the class — a draw path that
formats what only a hover needs — stands in the same block, unwalked:

- the input sockets' hint, `:1620`: `tf!(IN_SOCKET_HINT, socket_name(..))` per socket per frame, hovered or not;
- `tail`, `:1603-1608`: a `String` per input socket per frame (`"in".to_string()`, `format!("more{k}")`);
- the probe notes, `:1547`, `:1565`, `:1609`: the `format!` runs in the product while `field_probe::note` returns
  at once unless `KT_GEOM_DUMP` or a test build (`widgets.rs:1250-1262`; `CLAUDE.md:650`);
- `sockets(&edit, i)`, `:1599` and `:1663`: per node per frame (its type I did not read).

What to do:

1. Build `text` only on a frame that shows it: `let resp = if resp.hovered() { let text = …;
   crate::app::hint_into(hover, resp, &text) } else { resp };`. The dot is never disabled, so nothing else changes;
   t4609 and t4612 stay as they are. The input sockets' hint is the same two lines.
2. Walk `chain_graph`'s draw path for the mechanism and write what was checked and found into a row of
   `docs/found-defects.md` (fx-graph's block, from 947; the change is archived and its scenario is in the main
   spec): fix what is two lines, leave the rest in the row with its cost.
3. The commit that closes this says what is true: the memo's check collects nothing; a hovered frame formats its
   hint, as any hint may.

## The checklist, by number

- **2** (during playback), **10** (one hint in one place: still through `hint_into` to the status line), **12**
  (nothing at rest: the memo is egui's temp data, asks no frame, and runs only in a frame where the dot is hovered)
  and **3** (no layout change) hold.
- **26**: no new scenario; t4612's PATH and the spec's TEST line stand.
- **7, 11, 33, 34**: no text changes; the words are 661196dc's.
- **1, 4–6, 8–9, 13–25, 27–43**: they do not apply — no new control, window, word, gesture, key, option, list or
  form, and no limit moved.
- kt-app's own rules: F1 is the one the change touches.

## Advisories

- A1. t4612 cannot tell the old check from the new: both reuse the memo. The gain is by reading, and no counter
  counts allocations (the `Work` rows count work). Say so in the row of F1's walk, so nobody reads a green t4612 as a
  measurement.
- A2. No live scenario and no load measurement were run for this change. It can only take work away, so none is
  asked; the load is measured when the row's rest is fixed.

## Not verified

- fx-graph's run and its build: read, not repeated.
- The dot's hover in a real window: t4612 is the harness; no live scenario covers the dot (none was asked for 4.3
  either).
