# Review: cached-final-render 2.1 (dba86ffd, 412b1c66)

Read only, against `kt-ffmpeg/src/{nal.rs,gop.rs,muxer_impl.rs}` and `tests/gop_mux.rs`. No build or run.

Verdict: **merge-ok after G1. G2 and G3 are for the next steps. F1 of the 1.2 review is still open on this branch.**

## What holds

- **`nal.rs` is pure and complete for this use.**
  - Annex B and length-prefixed in both directions.
  - Escape and unescape with the rule of two zeros.
  - Unit types: parameter sets, SEI (HEVC prefix only), IDR (H.264 5, HEVC 19/20), delimiter.
- **`gop.rs`.**
  - The SEI: our UUID, version, first, count, ids, hash and, in the first GOP, the fingerprint.
  - The hash is over units with their length, our SEI left out. The framing does not enter it, and t4140 checks that.
  - The writer adds the encoder's parameter sets to an IDR that has none, and puts the SEI after the parameter sets
    and the delimiter.
  - A placeholder SEI is hashed out, so the hash covers the GOP as written.
  - `strip` gives the encoder's units back. x264's own SEI stays.
  - t4140 has its scene guards: the emulation prevention is needed, and a changed byte does not verify.
- **`open_gops` instead of `set_gops`** is right: `gop_size` = the longest planned GOP must be known at the open. Each
  planned start is asked as an I picture with forced IDR. GOPs are closed and scene cuts are off. MP4/MOV get
  `avc3`/`hev1`. A GOP that cannot be indexed is written as given and named in `gops_off`: the mode ends, the render
  does not.
- **`tests/gop_mux.rs`** puts keyframes at exactly 0, 10 and 17 in MKV and MP4, with the `avc3` tag.

## Findings

**G1 (blocks) — on `Count` or `NoParamSets` the packet that opened the new GOP is lost.** In `through_gops`, a planned
start calls `w.begin(…)`, which closes the GOP held. If that close fails with `Count` (the held GOP had a different
number of packets) or `NoParamSets`, the old GOP's packets are written raw. But `begin` returns `Err`, so
`w.push(packet)` never runs, and the `Err` arm re-pushes `packet` only for `NotIdr`.

The IDR of the next GOP then never reaches the file. Every packet after it goes straight on, since `gops` stays
`None`, and they refer to an IDR that is not there: a broken stream with no error, from exactly the path that
promises "the render does not end".

Fix: in the `Err` arm, push `packet` for every kind of error, unless `push` itself took it, which it never does on
an error. Test: a writer whose first GOP is planned with one frame more than it gets (a `Count` at the next start).
Every packet the encoder gave is in the output, with the same order and the same bytes.

**G2 — the hash must verify in the file, not only in the writer's packets: that is t3325/t3326's job.** The muxers
rewrite units on the way in. Both MKV and MP4 convert Annex B to length-prefixed (t4140 covers this). The HEVC
conversion takes a `filter_ps` argument that drops parameter sets for `hvc1`, and the call differs per muxer.
`gop_mux.rs` checks only where the keyframes are. When 2.2/2.3 write t3325/t3326, they demux the file and recompute
each GOP's hash for both codecs and both containers, MKV and MP4 alike. A muxer that drops or reorders a unit is then
caught where it happens, and not by a copy that never matches.

**G3 — one frame index, not two.** `write_video` decides the I picture from `self.sent[0]`, and `through_gops`
decides the GOP start from `packet.pts / frame_ticks`. They agree only while `video_pts` starts at 0 and steps by
exactly `frame_ticks`. Use one of the two in both places, preferably the pts: it is the one the packet carries back.
Or assert at the open that `video_pts` starts at 0.

Not findings:
- `x265-params` is set only here today. If the cascade ever sets its own, the second `av_dict_set` replaces the
  first. Merge the two strings then. A comment at `gop_options` costs one line.
- Moving `open_encoder` out to 3.1, its first user, is recorded in tasks and is fine.

## Still open from 1.2 (a0c69508)

`Plugin::reads_progress` is still on this branch (`kt-plugin-api` lib.rs:1662). F1 to F3 of the 1.2 review are not
done yet. They belong before 2.2: the GOP plan's ids are those picture keys.

## Re-review: 9bfbce8b (F1–F3 of 1.2) and 3fc24ffa (G1–G3)

Verdict: **merge-ok.** One small point, H1, can go with 2.2.

- F1: `reads_progress` is gone from `Plugin`. The trait's documentation says it comes back, with `true`, together
  with the first kernel context that carries the progress. `u` is hashed only under `CamMotion` or a `Missing` slot.
  t4139's blurred event, trimmed the same way, keeps its keys.
- F2: `put_mix_time` hashes the tick when the transition's plugin reads time, and a plugin that is not found counts as
  reading it. A core mix with no plugin id reads none. `trans::Kind` answers `false`, and t3335 holds that every
  transition does.
- F3: D2 names the matte as not yet a field, to be hashed when `LayerSrc.matte` arrives. That is honest. "Layer" and
  "mix" are written for the tick.
- G1: the packet is pushed on every error. `a_failed_gop_loses_no_packet` checks the count, the IDR at its start and
  the dts order; on the old code it would have found 29 packets.
- G2: `the_index_verifies_in_the_file` reads the index and recomputes every GOP's hash from the demuxed bytes, for
  libx264 and libx265, in MKV and MP4. That is the check that was missing.
- G3: the I picture's frame number now comes from the pts, as `drain` reads it.

**H1 — the fingerprint has to stay the same across a build that changed no pixel.** D3 says "not the program's build:
an update that changed no pixel keeps its renders". `codec`, `rate_mode`, `max_bitrate`, `speed`, `depth`, `matrix`
and `range` are written with `{:?}`, so a renamed enum variant changes every fingerprint and drops every earlier
render, with no pixel changed. Write them as stable names instead: the format's own strings or `av_name`, or a
`fingerprint_name()` per enum that a test pins, for example the text of one known configuration compared with a
stored line. It costs nothing at run time.
