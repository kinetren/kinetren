# Tasks: disk-cache-during-play

> DESIGN (spec-engine, 2026-12-06). Tests t4526–t4531. Executor: mosh-sharp, after the H25 crash (the render-cache muxer). Areas:
> kt-engine (`render_cache.rs`, `mix_disk.rs`), kt-media (`segment.rs`), kt-prio. Read: design D1–D5, video-plan's prerender
> requirement and its design, durable-history-and-mix D11, deadline-thread-priority D6, kt-engine `CLAUDE.md`.

## 0. Notes first

- [x] 0.1 Proposal, design (with the class walk), deltas `video-plan` (renamed + modified), `audio-render`; the durable-mix
  delta edited in place; `--strict`
- [x] 0.2 Q92 moved to Answered in `docs/owner-checks.md`

## 1. The encoder

- [x] 1.1 The processor encoders in the cascade (D2); t4528, t2986 rewritten

## 2. The frames writer

- [x] 2.1 The writer thread, the offers, the skip-when-full rule, the background device class (D1); t4526, t4530
- [x] 2.2 The prerender only composes and offers (D4); t2984
- [ ] 2.3 The measurement of D2 (release, heavy showcase, writer on/off) written into the design
- [x] 2.4 The trace's flag and `trace cache` (D5); the live `render_cache` rewritten (t2988)

## 3. The mix writer

- [x] 3.1 `mix_disk` on its own lowered thread, writing while playing (D3); t4527

## 4. Rest

- [ ] 4.1 The writers end when drained; t4529, live `idle` on the heavy showcase; What's new; the guide's cache paragraph

## Built (mosh-sharp, stage26-first-tries, 2026-12-06)

- 1.1: the segment codec takes the export cascade's whole length: hardware H.264, libx264 at `Speed::Fastest`
  (`ultrafast`), then `mpeg4` with a fixed quantiser (`flags +qscale`, `global_quality` 2×118). MJPEG of D2 is replaced
  by mpeg4: it is the cascade's existing tail and, like MJPEG, built into every libavcodec. t2986 rewritten, t4528.
- 2.1: one writer, the disk tier's own `render-cache` thread, with two modes: while playing or touched it takes only
  the moments the display keeps that pay (`pays`: the measured device cost ≥ the store's median read of a frame, the
  heavy rule until a read is measured; decodes are not measured per moment yet) and reads each back from the display's
  executor (`read_kept`, class `background`), composing nothing; at rest it is the prerender as before. A kept moment
  gone before it is read is skipped; the next lap keeps it again (the skip-when-full of D1 falls out of the reading
  pace: nothing is queued, nothing waits). A new kept moment wakes it; an open segment closes after 1 s with no new
  moment while playing. NOT lowered: this thread opens the store's segment readers, which serve the display, and a
  lowered creator would lower them (deadline-thread-priority D6) — the encoder runs one thread at its fastest step.
  t4526, t4530, t3647 rewritten.
- 2.2: composing stays gated by the quiet, Play, an export, the close; reading kept moments is gated only by an export.
- 3.1: `mix-disk` is a lowered leaf thread of its own (no lane, no pause vote): a block goes to disk as soon as its 64
  bursts are handed, a part-filled one 3 s after its first burst or at once when the play stops. t4527, t4529.
- D5: the trace's `render_cache` kind 13 (`DURING_PLAY`) per segment, `MIX_WRITE` with `a` = playing; `trace cache`
  says "written while playing" and the mix bursts written while playing.
- 2.4: live `render_cache` presses Play at once (the former scenario rested 106 s first and the rest's prerender wrote
  the whole loop before Play, so nothing was left to write while playing): 25 of the loop's 25 moments on disk while it
  plays, closed while playing, 25 restored after the restart; the trace names libx264 and the moments written while playing.
- Open: 2.3 (the release measurement on the heavy showcase), 4.1's live `idle`
  on the heavy showcase, the Persistent cache control's "writing".
