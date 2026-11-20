# Design: loudness-target

> DESIGN ONLY, revision 1 (2026-11-20), base `17b2e017`. Q1–Q2 in `proposal.md`; the defaults follow the
> recommended options.

## Context

Read on `17b2e017`:

- **The meter** (`src/libs/kt-fx/src/audio/loudness.rs`, capability `audio-render` "Loudness — BS.1770 / EBU R
  128 in f64"): K-filter, 400 ms blocks with 75 % overlap, gates −70 LUFS / −10 LU, ×4 true peak, f64 sums;
  `LoudnessMeter::feed(&[f32])`, `finish() -> Loudness { lufs: Option<f64>, lra, dbtp }`; the channels are summed
  inside, nothing per channel comes out.
- **The export's audio pass** (`src/libs/kt-engine/src/export.rs` `render_raw_audio_range`): one
  `AudioRenderer` + `FxStateStore` + `DirectFetcher`, bursts of 1024 frames, `meter.feed(sub)` then `emit(sub)`.
  Serial export: video pass, then audio pass. Pipelined export (`export_pipeline.rs`, the default): the audio
  runs on its own thread; the writer takes frames in order and, after video frame `i`, the audio up to that
  frame's end — a fixed interleave (t955). The frame workers fill a ring bounded by the export budget.
- **The kept final mix** (`audio-render` "A covered range keeps its final mix"): kept by the player's render
  thread, before the master gain; "Offline paths (export, render, probe) MUST NOT read it".
- **The master gain** lives only in `Player` (`player.rs` `set_master_gain`, ceiling, mute = 0), applied on the
  output after the mix; the export does not apply it (export spec, t407: "there is no master-gain field in the
  project").
- **The Limiter effect** (`src/plugins/fx-audio-dynamics/src/lib.rs` `LimiterNode`): sliding-maximum look-ahead
  on `|sample|`, the ceiling guaranteed for SAMPLES; inter-sample peaks pass.
- **The render settings** (`src/libs/kt-engine/src/export_settings.rs`): one text form of 19 keys shared by
  kt-cli `--set` and kt-app presets (`user_store.rs` `RenderPresetStore`, `RENDER_FACTORY`; factory presets
  "named by codec, size and rate, never by a platform", guarded in the user_store test).
- **The report** (`src/apps/kt-app/src/render_dialog.rs` ~1655–1669): one `ui.label` line and one `ui.weak` line
  with `-23.0 - lufs`.

## Goals / Non-Goals

**Goals:** deliver to a chosen loudness and ceiling in one render; the picture composed once; audio byte for byte
(invariant 11); a report that shows each number against its norm, in colour, channel by channel (T14).

**Non-Goals:** a live EBU meter (M/S/I) in the meter panel (F-AUD-005, a separate stage); loudness of the ENCODED
file (D7); per-event or per-track normalization (a "Normalize" command on events is the class's other door,
named in D11, not taken here); dialogue gating (BS.1770 "dialogue intelligence").

## D1. The target is a render setting

```text
LoudnessTarget { lufs: f64 /* −36.0 ..= −5.0 */, ceiling_dbtp: f64 /* −9.0 ..= 0.0 */ }
ExportOptions.loudness: Option<LoudnessTarget>        // None = off (the former export)
text form: loudness=off | loudness=-14   truepeak=-1   (two new KEYS, 19 → 21)
```

The window offers named choices that set both numbers — "−14 LUFS · −1 dBTP · online video", "−16 LUFS · −1 dBTP
· podcast", "−23 LUFS · −1 dBTP · EBU R128 broadcast" — and "Own…" with two number fields; Off. Named by what they
are, never by a platform (YouTube's −14 is a third-party measurement, F-AUD-005). The setting lives in presets and
the remembered last settings (rule 23); NOT in the project: one channel delivers every project to the same
target, and a project file stays what it was (no format version, no OTIO row). Default Off: a render keeps the
sound it has today until the person chooses (rule 20 — nothing changes by itself); once chosen it is remembered.
A new factory preset "H.264 · MP4 · quality 23 · −14 LUFS · −1 dBTP" (the first factory preset stays the former
file — the user_store guard).

## D2. The shape of normalization: measure, one gain, limit, measure

1. **Measuring pass** — the export's own `render_raw_audio_range` over the range with no emit: the same renderer,
   sources and mute/solo as the real pass, a fresh `FxStateStore` (the effects start as the real pass starts
   them). Out: `Loudness` of the mix. Silence (`lufs == None`) → gain 0 dB, the report says "silence: nothing to
   normalize".
2. **Gain** `g_db = target − measured`, f64, applied as one f32 factor computed once (`kt_plugin_api::math`, no
   platform libm on a frozen path — invariant 11, t1066).
3. **Limiter** (Q1 a): the true-peak limiter of D4 at the ceiling. (Q1 b: `g_db = min(target − measured,
   ceiling − measured_dbtp)`, no limiter.)
4. **Final meter** fed what goes to the encoder (after gain and limiter); `ExportStats.loudness` is THIS number,
   `ExportStats.normalized = Some { measured: Loudness, gain_db, limited: LimiterStats }`.

The mix itself is untouched: one constant gain shifts it as a whole (1 LU = 1 dB, F-AUD-005 Pros); only the limiter
changes dynamics, and the report says by how much.

## D3. The picture is composed once

- **Pipelined** (default): the measuring pass runs on the export's AUDIO thread before its first real chunk. The
  frame workers start at once and fill the ring up to its bound; the writer waits for the audio of frame 0 (it
  already waits on the audio by the fixed rule, t955). No frame is composed twice; the encoded bytes equal the
  serial path's (t1451 holds with a target on — t4134).
- **Serial**: the measuring pass runs before the video pass.
- **Cost**: one more audio render of the range, no picture. Measured today only for its order: on item 301's
  dense edit the release build rendered sound at 10 % of real time (root `CLAUDE.md`), so a sound-only pass of a
  long video takes about a tenth of its length on such an edit; the progress window shows it as its own phase
  ("Measuring sound", `ExportPhase::Measure`, counted in audio frames like the audio phase).
- **Rejected sources for the measurement**: the player's kept final mix (offline paths MUST NOT read it, it is
  partial, live-only and before the master gain); buffering the whole range's sound in memory and normalizing at
  the end (an hour of 48 kHz stereo f32 is ~1.4 GB); a temporary file (invariant 9).

## D4. The true-peak limiter (kt-fx, core)

`kt_fx::audio::master::TruePeakLimiter { ceiling_lin, la = 1.5 ms·48 k, release 100 ms }` — a core node like the
crossfade (root `CLAUDE.md`: the core keeps what is not an effect a person picks).
- Detection on the ×4 oversampled signal with the METER's interpolator (BS.1770 Annex 2 FIR, moved to one home
  `loudness::TruePeakInterp` so meter and limiter cannot diverge); per frame the detector value is the max of the
  four phases over both channels.
- Gain law = the Limiter effect's sliding-maximum look-ahead (instant attack, exponential release), on the detector
  value; the output is delayed by `la`. Because the meter's ×4 reconstruction under-reads by up to ~0.55 dB
  (BS.1770-5 table, F-AUD-005 trick 2), the stage holds the ceiling against ITS OWN detector, and the final meter,
  which reconstructs with the same interpolator, reads ≤ ceiling by construction; the report says "measured before
  the codec" (D7).
- **Delay compensation**: the export renders `la` frames past `r1` (what the timeline holds there; silence past
  the project end) and drops the stage's first `la` output frames, so the output is sample-aligned with the mix
  (t4132). Reset only at the pass start.
- `LimiterStats { max_reduction_db, reduced_ms, lu_taken }` — `lu_taken` = the final integrated loudness short of
  `measured + g_db`.
- f32 at the CPU's level through `kt_plugin_api::fast!` (audio-fx-cost), the same bytes on every run.

## D5. Per-channel loudness (kt-fx meter)

`Loudness.channels: [ChannelLoudness { lufs: Option<f64>, dbtp: f64 }; 2]`: the same K-filtered mean squares the
meter already computes per channel before summing, gated per channel with the same gates; one more block list per
channel (f64). The summed result is unchanged byte for byte (t403–t405 hold). Faults read from it (D6): a channel
below the absolute gate while the other is not ("the right channel is silent"); channels more than 3 LU apart
("the left channel is 6.2 LU louder").

## D6. The report (render window, kt-cli)

The finished render's "Loudness" block (rule 13: it replaces the two plain lines, no new strip):

| Row | Value | Norm shown | Colour |
|---|---|---|---|
| Integrated | `−14.1 LUFS` | "target −14 ± 0.5" | within ±0.5 LU green, ±1 LU amber, beyond red |
| True peak | `−1.0 dBTP` | "ceiling −1.0" | ≤ ceiling green, ≤ 0 amber, > 0 red |
| Range (LRA) | `6.3 LU` | "spread between quiet and loud parts; no platform norm" | none |
| Channels | `L −14.0 · R −14.3` | "within 3 LU of each other" | apart > 3 LU amber, a silent channel red |
| Normalization | `gain +5.4 dB · limiter took 0.3 LU (max −2.1 dB)` | — | limiter took > 1 LU amber |

With no target: Integrated shows its value without a norm and the line "No loudness target — choose one in Render
settings → Audio" (rule 19); true peak > 0 dBTP and channel faults are still coloured — those are wrong for any
target. Colours from the theme's existing warn/error tokens; a red row is also a line in the render log (rule 16:
the error style, not grey text). The hard-coded `-23.0` and `render.loudness_to_target` are removed. kt-cli prints
the same rows as text after `export` (it prints no loudness today).

## D7. Before the codec

The numbers are of the samples handed to the encoder. AAC/Opus can move the true peak after decoding by fractions
of a dB (F-AUD-005 trick 3: Vegas logs at the same boundary). The report says "measured before the codec". A
decode of the written audio stream to measure the file itself is a later stage (cheap — audio only — but a second
reader of the output; not needed for the target, which is set by the integrated number).

## D8. The master fader and "Listen as delivered" (Q2 a)

- The fader stays the player's monitor (export spec unchanged on this point: no master gain in the project).
- "Listen as delivered" — a toggle on the meter panel beside the fader, remembered (rule 27). On: the player's
  render thread applies the target's gain and the same `TruePeakLimiter` AFTER the mix it keeps (the kept final mix
  stays the mix — the stage is applied on replay too) and BEFORE the master gain; the limiter's state belongs to
  the render thread (invariant 2), reset on seek with the other states (invariant 3 is untouched: it is not a
  chain). The gain comes from a measurement of the play range (the region, else the whole project) by the same
  measuring pass as an offline analysis job (`src/apps/kt-app/src/analysis.rs`, one at a time, cancellable),
  started when the switch is turned on or the sound changes while it is on; until it lands the switch shows
  "measuring…" and the preview plays the mix. The limiter's look-ahead is reported as the stage's latency like a
  chain's PDC so the picture stays in sync.
- The measurement shared with the render (D9): a render right after listening measures nothing.

## D9. A memo of the measurement

Measuring is a pure function of the range's sound. `MeasureMemo` (kt-engine, memory, 16 entries, LRU) keyed by
(range, the folded `AudioRenderer::scene_hash` of every burst in the range, mute/solo, the build): a second render
of the same sound — a picture-only fix, "render all formats" of change `frame-format-variants`, the render after
"Listen as delivered" — skips the pass. Invisible to determinism (the caches rule: the same bytes with and
without it, t4138). If folding the scene hashes of a long range is not cheap (to measure in stage B), the memo
covers the session's last export only, keyed the same way.

## D10. kt-cli

`kt-cli export … --set loudness=-14 --set truepeak=-1` normalizes; after any export kt-cli prints the D6 rows.
The region stays GUI-only (export spec).

## D11. Class walk — "a number shown without the norm it is judged by; a target fixed in code"

The mechanism: a measured quantity printed bare (or against a constant the person never chose), so a wrong value
draws no attention. Every place where it can act:

| Place | Today | Here |
|---|---|---|
| render window, finished report | bare LUFS/dBTP/LRA, `-23.0` hard-coded | D6: norms, colour, channels, the chosen target |
| render log (`job.log`) | no loudness line | the D6 rows as one line; red rows as errors |
| render progress window | no measuring phase | `ExportPhase::Measure` with its own progress |
| telemetry journal (`stages` line) | stages only | the result and target appended (numbers only) |
| kt-cli export | prints no loudness | D6 rows as text |
| bin card "Measure loudness" (`bin_panel.rs:1203`) | source LUFS/dBTP, bare | unchanged on purpose: a SOURCE has no delivery target; its true peak > 0 dBTP is coloured red (a clipped source is wrong for any target) |
| meter panel (live peak meter, `meters.rs`, `theme.rs` dB colours) | dBFS with 0 dB marked | unchanged: a peak meter has its norm (0 dBFS) drawn; the live EBU meter is F-AUD-005's later stage |
| render presets (`RENDER_FACTORY`) | no audio target | D1 factory preset; the platform-name guard kept |
| picture check (change `picture-check`) | plans its report "beside the loudness" | the same colour language and row shape (one widget, rule 24) |
| event/track gain fields | dB without loudness | not taken: a per-event "Normalize" is the class's other door (F-AUD-005: "a command, not an automatic action"); noted for a later change |
| export `ExportStats.loudness` consumers (t1451 compare) | equal across serial/pipelined | still equal with a target on (t4134) |
| reel previews (`reel_preview.rs` `render_raw_audio`) | no master stage | must get none: the stage is an export option, the reel preview passes `None` |
| `cached-final-render` (future) | — | the stage's target is part of the audio fingerprint that change keys by |

## D12. Callers walk

- `-23.0 - lufs`: `src/apps/kt-app/src/render_dialog.rs:1668` (the only one); catalogue key `render.loudness_to_target`
  in `src/apps/kt-app/i18n/{en,ru,es,zh-Hans,ar}.toml` — removed, the D6 keys added (i18n_tests).
- `ExportStats.loudness` readers: `render_dialog.rs:1659`; `src/libs/kt-engine/tests/export_pipeline.rs:141`
  (serial = pipelined); `export_loudness.rs` t406/t407; `export.rs:949, 1023` (carried through).
- `render_raw_audio_range` callers: `export.rs:141` (`render_raw_audio`), `export.rs:841` (serial),
  `export_pipeline.rs:788` (pipelined); tests `export_pipeline.rs:123`. `render_raw_audio`: `golden_export.rs`
  (GOLDEN_AUDIO — unchanged, target off), `export_loudness.rs`, `src/apps/kt-app/src/reel_preview.rs` (no stage).
  The stage enters as an argument with `None` everywhere but the export.
- `LoudnessMeter` users: `export.rs`, `src/apps/kt-app/src/util.rs` (pyramid pass), `app.rs:5690` (Measure
  loudness): per-channel fields are additive; `util.rs`'s `LoudnessMap` keeps its three numbers.
- `export_settings::KEYS` (19 → 21): `kt-cli` help text `main.rs:1932`, `from_pairs` at `main.rs:2022`,
  `user_store.rs` `known_key`/`from_pairs`/`pairs`, `render_dialog.rs:557, 563, 762`; t2800 round trip extended.
- `ExportPhase` consumers: `render_dialog.rs` progress, kt-cli progress printing — `Measure` added to every match.
- `Player::set_master_gain`/`master_gain` (`player.rs:779–785`, the meter panel's fader): unchanged; "Listen as
  delivered" adds a separate atomic target, never touches the fader value.
- Limiter: `fx-audio-dynamics` `LimiterNode` unchanged; `limiter_la_frames` not reused (different detector).

## D13. Idle

The target is a setting: at rest nothing runs. The measuring pass exists only inside an export or as one analysis
job when "Listen as delivered" is switched on after an edit (never repeated while the sound is unchanged — the
memo). The report is static text (no repaint after the settle, the render window's idle test t2813 extended to
the finished state). The preview stage runs per burst only while playing; on pause the render thread is idle as
before. The live `idle` scene adds the meter panel with "Listen as delivered" on, paused, the mouse moving over it.

## D14. What's new (planned line)

"Render settings → Audio: choose a loudness target — −14 LUFS for online video, −16 for podcasts, −23 for broadcast
or your own — and the render brings the sound to it with a true-peak limiter; the render window shows loudness, peak
and each channel against their norms in colour, and "Listen as delivered" plays the preview at the target."

## Format and OTIO

None: the target lives in the render settings (user store), not in `.kt`; `version_for` is untouched; nothing for
"What OTIO export loses".

## Rejected

- **Normalizing the written file afterwards** — a re-encode of the sound and a second muxing (export spec "Why").
- **Measuring from the player's kept mix** — offline paths must not read it; it is partial.
- **The Limiter effect as the master limiter** — it limits samples, the target's ceiling is a TRUE peak.
- **A target stored in the project** — the channel delivers every project alike; a format version for a render
  preference costs older builds their files.
- **Naming targets after platforms** — the factory-preset rule; the platforms publish no number.
