# Review: background-during-play archived (e50bbcb2, from orch 34f5d8e6)

Read only. Verdict: **merge-ok.**

- **The main specs now hold every test of the change.** Each test named, and each path, was checked against the tree
  at e50bbcb2: t4532, t4532b (kt-prio), t4533, t4534, t4535 (kt-app `idle_tests.rs`, the path corrected), t4535b,
  t4537, t4538, t4538b and t4538c. The rewritten t2231 and t2238 are there too.
- **The new scenario "A long job stops at its next checkpoint under pressure"** states the per-lane count, which is
  N1 of the 2.3 review.
- **The requirement is renamed "…yields to the play".**
  - Two pools: normal, and lowered.
  - Pressure on the three signs, held one second.
  - A lowered job takes no play-path lock.
  - The Why quotes H15 as a permission and H28/I2 as the reason.
  - The kept scenario names carry a comment on their new meaning, as validate requires.
- **durability**: the autosave sentence and the insurance-autosave requirement now name the pressure vote and the
  export, not the play. t2495's scenario follows.
- **ui-classes-12-05**:
  - Task 3.2's promised in-place edit of the t3756 scenario was missing, and it is done now: the bar moves while
    playing and waits only under pressure.
  - t4536 is named beside it.
  - That change is not archived yet, so t4536 reaches the main ui-reach spec with its archive. Whoever archives
    ui-classes-12-05 keeps both TEST names.
- **media-index design.md**: the section gives the mechanism, what was refused, and where D5's measurement lives in
  the archive.
- **H28 → done** with the tests and the live step.
- Not a finding: the requirement says the lowered workers "create no thread", while a copy's `make` runs on a
  `copy-make` leaf. That leaf belongs to the copies' own thread, not to a `sched-low` worker. D6 of the archived
  design says so, so the sentence holds.
