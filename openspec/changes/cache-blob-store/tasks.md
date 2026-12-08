# Tasks: cache-blob-store

> DESIGN (spec-engine, 2026-12-05). Tests t4512–t4519. Areas: kt-media (`blobs.rs`, `cache_folder.rs`, `index.rs`,
> `mix_disk.rs` in kt-engine), kt-cli (`cache-bench`). After mosh-sharp's H8/H11 (the folder's place and the restore). Read:
> design D1–D11, project-cache-folder D1–D10 (archive), durable-history-and-mix D11, kt-media `CLAUDE.md`.

## 0. Notes first

- [x] 0.1 F-PRJ-007 (survey), proposal, design, delta `media-index`; `--strict`
- [ ] 0.2 Owner-check row: run `kt-cli cache-bench` on the disk his projects live on (after 1.2)

## 1. Measure

- [ ] 1.1 `blobs.rs`: the store (D1, D3, D5, D6) with no tenant on it; t4512, t4514
- [ ] 1.2 `kt-cli cache-bench` (D11); t4518

## 2. Stage 1: keep and ring (mix)

- [ ] 2.1 The index publish and the bounded tail (D4); t4513, t4519
- [ ] 2.2 `MediaStore`, `ReelStore` and the sidecar importer write into `keep`; `mix_disk` into `ring` (D2, D5)
  - also `Tenant::WandPaths` (wand-follow S3, 2026-12-08): its seed paths move into `keep` with the other tenants.
- [ ] 2.3 Several processes (D7); t4515
- [ ] 2.4 Migration (D8); t4516; the "sidecar" doc comments
- [ ] 2.5 btrfs/NTFS handling (D9); t4517; Preferences' Delete for a subvolume
- [ ] 2.6 The live idle and edit checks on the heavy showcase; What's new

## 3. Stage 2 (only on the bench's verdict or the owner's word)

- [ ] 3.1 Frame segments through FFmpeg I/O on a blob span (D6); the segment bound by the blob
