# Tasks: determinism-relaxed

> The owner's G17. Tests: t4180–t4183. ORDER: section 1 before section 2 (the references must exist before the math moves
> the bits); section 3 any time after 1. `arm-build` takes D7's simplification when it starts.

## 0. Notes

- [x] 0.1 proposal, design (D1–D7), deltas `video-plan`, `export`, `audio-render`, `audio-fx`, `plugins`; `openspec validate determinism-relaxed --strict`

## 1. The references and the classes

- [x] 1.1 (built: `kt_engine::testkit` — `AudioTol`, `assert_audio_close`, `third_octaves`, `audio_class` by tag; the classes' own test; t4180's reference half waits for 1.3) `AudioTol` and `assert_audio_close` in kt-engine's testkit; the class table by kind; t4180
- [x] 1.2 (measured with `KT_PRINT_DIFF=only`: glibc frozen 0, glibc `std` 28 of 413 audio cases up to 4.17e-7 / 5.1e-6 LU and no frame, wine 7.1e-15, AVX2/baseline 0; CLOSE 8.4e-7 and −142 dBFS, SIGNAL 1.1e-5 LU and 1.3e-5 dB (moved in 2.1–2.3 to 1.9e-6 and 5.5e-3 dB by the tests the workspace run found and rustfft's SSE path), t2174 2.5e-8, t1019 two ulps; ucrt and aarch64 open — design D2 revision 2; t2174 was a frozen digest outside 1.3's list and holds `t2174_meter` now) measure the differences (glibc, mingw under wine, the AVX2 and baseline paths) and set the thresholds at ×2; the numbers into this design (revision 2)
- [x] 1.3 (built: `kt_time::testing::{reference, store, provenance}` — `<crate>/references/<name>.bin` and a `PROVENANCE` row per name (machine, day), `KT_STORE_REFERENCES=1|name,…` is the tool; t11/t859/t485/t662/t973c/t1019/t1048/t544/t1269 and t946 (its range hash, the last `hash_holds` user) converted; t328 was already gone; t1105 and t1155 hold no hash, only level-2 equalities, and stay) stored references replace the hashes: t11, t859, t485, t662, t973c, t1019, t1048, t1105, t1155, t328, t544, t1269; the regeneration tool and t4182; `hash_holds` and the per-platform table removed
- [x] 1.4 (built: t1981 against `t1981_<kind>` and `t1981_vhs_switches`, half a second each; t2173 against `t2173_plain`/`t2173_with_effects`; t2171 the general and baseline paths within the class of the specialized one, and the specialized one against `t2171_<kind>` (every scenario, half a second each; spec-engine M1: moving knobs and gaps are seen across builds only there); the provenance race found on the way, found-defects 995, t3637) t1981, t2171, t2173 rewritten to "each path repeatable, the paths within the class"
- [x] 1.5 (added by the review of `win-gpu-export`, 2026-12-17, found-defects 1191; done at the archive, 2026-12-17) the "two ulps" of this change say t4181's classes instead: two ulps of the result; the periodic `sin`, `cos`, `sincos` in the lesser of the result's ulps and the ulps of 1.0; `pow` of the wine stand's CRT at 700 — in four places, not three: `specs/audio-fx/spec.md` (the scenario of `exp10f`), `specs/export/spec.md` (the migration note of the removed requirement), `design.md` D5's line of t4181, and `specs/audio-render/spec.md` (the scenario "The math forwards are accurate"), which said it too

## 2. What goes

- [x] 2.1 (built: the forwards, libm a dev-dependency for t4181 only; the workspace run found three more digest tests the math moves — t2315, t2680, t2317 (moved to kt-engine) — now stored references (from the frozen math) through their classes; Pitch's vocoder moved SIGNAL's band to 1.8e-3 dB and on rustfft's SSE path (qemu, no AVX) to 5.5e-3 dB, t2171's 2 s phaser CLOSE to 1.05e-6) `kt_plugin_api::math` becomes forwards to `std` (with `mul_add`); t4181; t1065, t1066 and its scanner deleted
- [x] 2.2 `powf_neg_half`, `exp10f`: the fallback branches and t1982, t2682 deleted (the cheaper forms stay, held by their kinds' references)
- [x] 2.3 (revised, design D3 revision 2: the copy stays as `WarpSinc` for its shared table — rubato's own rebuilds it at every warp construction; its bit rule, the portable `fmaf` and t1067 deleted; the portable product measured against the references with `KT_SIMD=0`) `kt-fx/src/audio/sinc.rs` and t1067 deleted; rubato's interpolator in the warp; the warp's reference holds within `CLOSE`
- [x] 2.4 (30 references moved and were re-stored once from the std math, each PROVENANCE row naming why (`KT_STORE_WHY`); the rest stayed the same bytes) the references re-stored ONCE after 2.1–2.3, with the measured differences written beside them

## 3. Rules and salts

- [x] 3.1 CLAUDE.md invariant 11 and the caches rule; the crate CLAUDE.md files (kt-plugin-api, kt-fx, kt-engine, kt-gpu, kt-text, kt-ffmpeg)
- [x] 3.2 (rebuilt after spec-engine's reading of 43d8d74a: the salts keep the source and WGSL hashes, and a kind's version adds its stored references (`kt_time::refver`), so a re-store moves it too; `crate:harfrust`/`crate:ab_glyph` in `composite-path.txt`; the first build, references INSTEAD of the source, is recorded as rejected in D4) the durable stores' salts carry the kinds' reference versions (D4); t4183
- [x] 3.3 (harfrust `~0.12.0`, ab_glyph `~0.2.32`; t480's hash anchor became the stored raster `t480_title` within GEOM in kt-media's `title_raster.rs`) the shaper pins loosened to patch releases (D3)

## 4. Close

- [x] 4.1 What's new: no line (a person notices nothing; the speedups that follow write their own)
- [x] 4.2 registry `kkt-26.11.30-index.md` G17 moved
- [x] 4.3 `finish.sh` (orchestrator), version in the report — **kt26.12.01-c74a16e6** (stage 26, where the change stood; ticked at the archive, 2026-12-17)
