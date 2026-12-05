# Tasks: disk-cache-during-play

> DESIGN (spec-engine, 2026-12-06). Tests t4526–t4531. Executor: mosh-sharp, after the H25 crash (the render-cache muxer). Areas:
> kt-engine (`render_cache.rs`, `mix_disk.rs`), kt-media (`segment.rs`), kt-prio. Read: design D1–D5, video-plan's prerender
> requirement and its design, durable-history-and-mix D11, deadline-thread-priority D6, kt-engine `CLAUDE.md`.

## 0. Notes first

- [x] 0.1 Proposal, design (with the class walk), deltas `video-plan` (renamed + modified), `audio-render`; the durable-mix
  delta edited in place; `--strict`
- [x] 0.2 Q92 moved to Answered in `docs/owner-checks.md`

## 1. The encoder

- [ ] 1.1 The processor encoders in the cascade (D2); t4528, t2986 rewritten

## 2. The frames writer

- [ ] 2.1 The writer thread, the offers, the skip-when-full rule, the background device class (D1); t4526, t4530
- [ ] 2.2 The prerender only composes and offers (D4); t2984
- [ ] 2.3 The measurement of D2 (release, heavy showcase, writer on/off) written into the design
- [ ] 2.4 The trace's flag and `trace cache` (D5); the live `render_cache` rewritten (t2988)

## 3. The mix writer

- [ ] 3.1 `mix_disk` on its own lowered thread, writing while playing (D3); t4527

## 4. Rest

- [ ] 4.1 The writers end when drained; t4529, live `idle` on the heavy showcase; What's new; the guide's cache paragraph
