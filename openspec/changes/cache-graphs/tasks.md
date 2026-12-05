# Tasks: cache-graphs

> DESIGN (spec-engine, 2026-12-05). Tests t4520–t4523 (t4524–t4525 spare). Areas: kt-engine (`render_cache.rs`,
> `mix_disk.rs` counters), kt-app (Diagnostics, the Persistent cache control, the rendered bar), the guide. Independent of
> cache-blob-store except the folder rename (D5), which lands with its migration. Read: design D1–D5, kt-engine and kt-app
> `CLAUDE.md`.

## 0. Notes first

- [x] 0.1 Proposal, design, deltas `telemetry`, `media-index`; `--strict`
- [x] 0.2 Owner question Q92 for D4, answered 2026-12-06 (kkt-26.12.06 I2): always encode, during play too → `disk-cache-during-play`

## 1. Counters and the graph

- [ ] 1.1 The encode timer, disk misses, byte counts (D2); t4520
- [ ] 1.2 The Disk cache graph and its text (D2); t4521

## 2. The state in the interface

- [ ] 2.1 The control's four states and the narrow form (D3); t4522
- [ ] 2.2 The darker band for disk-kept moments (D3); t4523
- [ ] 2.3 The guide's three sentences; What's new
