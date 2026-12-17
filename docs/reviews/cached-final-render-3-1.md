# Review: cached-final-render D6 and 3.1 (718a150f, 4d556b09, 5cb94107)

Read only, against `kt-ffmpeg/src/{gop.rs,lib.rs,muxer_impl.rs}`, `kt-engine/src/cached_render.rs`, the tests, and D6
and D7 as revised. No build or run.

Verdict: **merge-ok for 3.1. R1 must be decided in D7 before 3.2 wires the copies in.**

## What holds

- **D6, `read_gops`, is right to drop the container's index.** Matroska's cues name clusters, not every key frame,
  and they found 1 GOP of 3. Reading the first GOP's key packet, taking its length from our index, seeking the next
  key by time and reading forward costs a few packets per GOP. MP4 lands exactly, and Matroska reads from the
  cluster before. The test (MKV and MP4, three GOPs) checks the indexes, the fingerprint and `packets_read` below the
  frame count.
- **`reuse` is pure and follows D7.**
  - A GOP is copied when one candidate GOP has an equal fingerprint and the same ids in order. `NONE` never matches.
  - Candidates are ordered by the fingerprint text, then the table's hash, never by time.
  - Neighbouring copies of one file merge, including the check that their frames run on in the source.
  - The refusals name the first differing line, or a partial GOP. t3329 holds this.
- **`copy_gop`:**
  - The encoder is drained and the SAME candidate reopened. `reopen_video` repeats the context fields, the device's
    frames and the options from the `OpenReport`. Flushing is rejected for a reason: libx264 after EOF reports
    "lookahead thread is already stopped".
  - Our SEI is restamped with the new first frame. The fingerprint goes only when the copy is the file's first GOP,
    and `fingerprint_written` stops the writer from adding it again.
  - The copy's dts come from its own pts order less `has_b_frames`. Matroska stores no dts, and with B-frames the
    demuxer gave pts and broke the order: a real find, and D7 now says it.
  - `gop_mux` checks a copy between two encoded spans, in MP4 and MKV, with and without two B-frames:
    - every frame is in the file;
    - dts ascend;
    - each GOP's index is there;
    - the copy verifies in the new file;
    - its bytes beyond the first access unit equal the source's.
- **The `cached_plan` span now covers the whole of `plan_for`**, as asked on 2.2.

## Findings

**R1 (decide before 3.2) — splicing under a rate model.** The fingerprint holds the rate mode and its maximum, so a
copy only ever joins a file encoded with the same model. But a GOP encoded under a VBV, which is what CBR or a
maximum bitrate means, was encoded against the buffer's fullness at that point of ITS file. The reopened encoder
starts its buffer afresh (x264 `vbv-init`) after each copy. Neither matches the state the copied GOP assumed. The
joined stream can therefore break the HRD model at a splice: a player with a strict buffer, broadcast or some
hardware decoders, can stall there. Quality mode (CRF/CQ) has no VBV and is not touched.

D7 says nothing about it. Choose one and write it into D7:
- (a) in a mode with a VBV, refuse copies with a refusal of their own ("a maximum bitrate: copies would break its
  buffer"), shown in the window's verdict; or
- (b) accept the risk, say so in D7 and in the window, and keep the maximum as an average target only.

(a) is the safe default, and is cheap now that `Refusal` exists.

**R2 (small) — `read_gops` and a file without our index.** A foreign or stripped file has no SEI in its first key
packet. D6 says the SEI is the truth for "any other file". Say what `read_gops` returns then, an empty `FileGops`
with no error, and that "Look in folder…" lists such a file as "not a cached render" rather than as a failure.
One line in D6, one case in the test.

## Not findings

- Seeking by time uses the frame computed from `r_frame_rate`/`time_base`. Our cached renders are constant-rate, and
  a file whose time does not land is read forward from wherever the seek put it, so the cost is only more packets.
- t3328 waits for 3.2's spans, as tasks say.

## Re-review: 975a064a (R1, R2)

Verdict: **merge-ok.** One small tightening is suggested; it does not block.

- R1, way (a): `Refusal::RateBuffer`. With `rate_mode=cbr` or a maximum set, `reuse` renders everything and refuses
  every candidate with the reason, and quality mode copies. D7 has the paragraph with the cause. t3329 covers both
  cases.
- R2: a file with no index of ours reads as an empty `FileGops` after its first key packet, with no error, and D6
  says "Look in folder…" lists it as "not a cached render". gop_mux has a plain MKV that reads empty with at most
  2 packets.

Suggested tightening: key the rule to the quality mode, not to the two VBV signs. `RateMode::Vbr` is "an average with
a maximum", and its maximum is optional. With no maximum, x264 has no VBV, but nvenc, qsv, amf and VAAPI keep an HRD
buffer by default in any bitrate mode. So "copy only when `rate_mode=quality`" is one line, says the same for every
encoder, and needs no list of which encoders buffer.
