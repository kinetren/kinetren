# Review: found-defects 1033, t3252 under load (ac0041e1, from orch 291dcf44)

Read only. Verdict: **merge-ok.**

- **The cause is the test's, and it is shown.** Under load, frame 0's only read reached the restore after the frame
  had composed and been kept in the display's memo (the 1 ms bound). It then rightly asked no disk, and t3252 calls
  no other read. A 200 ms delay at the start of the read reproduces it, red in 7 s. That is a cause found, not a red
  rerun, as the test-stability rule asks.
- **The seam keeps what t3252 claims.** With `set_read_from_start_for_tests`, `read_within` waits, without a bound
  of its own (`test_deadline` only), until the read reaches the disk (`note_disk_read`, just before `store.get`) or
  ends. Only then does the 1 ms bound start. So the read meets the disk before the frame can be kept, and the bound
  still measures what the test is about: a preview does not stand on a disk call. The seam is on only for the
  standing read, and off again before the unbounded phase. `seen` is taken before the post, so no event is lost.
- **The class walk is in row 1033: render-ahead and the kept mix.**
- One word on "product unchanged". Behaviour is unchanged, but every read in the product now takes the
  `read_events` mutex and notifies its condvar twice. That is negligible next to a disk read, but it is not nothing.
  If it ever shows up in a trace, count only while the flag is on. Not a finding.
