# Proposal: loudness-target

> DESIGN ONLY (spec session, 2026-11-20). Code starts on the owner's word after his answers to the
> questions at the end. Tests reserved: t4130–t4139. Note F-AUD-005 (revision 2026-11-20). Registry rows:
> `kkt-26.11.20-channel-index.md` C7, `v26.10-index.md` T14.

## Why

The owner is starting a YouTube channel whose videos are made entirely in Kinetren
(`docs/ktprompts/kkt-26.11.20-channel.txt`, 2026-10-31): "Суть в том что эти самые ролики сделаны в этом же
редакторе..."; every video is a short reel and an extended version, narrated, with music ("я бы хотел и голос и
музыку и титры"); on 2026-11-20: "всё остальное - делай спеки". A narrated video with music is delivered to a
loudness target; the program cannot do that today.

And `v26.10` T14 (line 56, registry `no: defect → export`): "в окне рендера нет акцента у loudless и второй
строки to если я например прорендерю отрывок с сильным неприятным gain на одном канале или например на тишине у
другого или всё вместе..., на цифры вообще внимание не обратишь такие. а еще не понятно что является нормой у
каждого параметра.. ну и оформить это получше надо".

Today (read on `17b2e017`):
- the export measures integrated loudness, true peak and LRA on its audio pass
  (`src/libs/kt-engine/src/export.rs` `render_raw_audio_range`, meter `src/libs/kt-fx/src/audio/loudness.rs`);
- the render window prints them as one plain line and a second line whose target is HARD-CODED
  (`src/apps/kt-app/src/render_dialog.rs:1668`: `-23.0 - lufs`; catalogue `render.loudness_to_target` "to −23
  LUFS: {0} dB (reference only — nothing is applied)");
- there is no choice of target, no normalization, no per-channel number, no colour, no norm;
- the meter panel's master fader is a preview monitor only (`Player::set_master_gain`, `player.rs:779`), and
  the export spec says it MUST NOT exist in the project (export spec "Loudness is measured in the export pass,
  without master gain");
- a Limiter effect exists (`src/plugins/fx-audio-dynamics`), but it limits SAMPLE peaks.

## What Changes

- **A loudness target in the render settings**: Off · −14 LUFS / −1 dBTP (online video) · −16 LUFS / −1 dBTP
  (podcast) · −23 LUFS / −1 dBTP (EBU R128, broadcast) · a number of one's own with its own ceiling. Two keys of
  the one text form (`loudness`, `truepeak`), so presets, the remembered last settings and kt-cli carry it. No
  target is named after a platform (the factory-preset rule). A new factory preset carries −14.
- **Normalization on export**: a SOUND-ONLY measuring pass of the range first, one constant gain to the target,
  a true-peak limiter at the ceiling (Q1), and the final measurement of what goes to the encoder. The picture is
  composed once; while the sound is measured, the frame workers fill their ring.
- **A report with norms and colour** (T14): integrated loudness against the target and its tolerance, true peak
  against the ceiling, LRA with what it means, each CHANNEL's loudness with a lop-sided or silent channel
  flagged; what normalization did (the gain, what the limiter took). With no target chosen the report still
  colours what is wrong (a true peak over 0 dBTP, a silent channel) and says where a target is chosen.
- **kt-cli** prints the same report after `export`; `--set loudness=-14 --set truepeak=-1`.
- **The master fader** stays a monitor (Q2); "Listen as delivered" lets the preview play the target's gain and
  limiter (Q2 a).

## Capabilities

### Modified Capabilities

- `export`: the loudness requirement — a target, normalization, the report; the text form gains two keys.
- `audio-render`: the export's master stage (one gain, a true-peak limiter) and per-channel loudness.
- `ui-reach`: the target in the render settings, the report, "Listen as delivered".

## Impact

- kt-fx: `LoudnessMeter` reports each channel too; `audio::master` — the true-peak limiter (the meter's ×4
  interpolator, one home of its coefficients), a core node, not a plugin a person picks.
- kt-engine: `ExportOptions.loudness: Option<LoudnessTarget>`; the measuring pass; the master stage after the mix
  in the audio pass; `ExportPhase::Measure`; `ExportStats.normalized`; a memo of the measurement keyed by the
  range's sound (D9); `export_settings` keys `loudness`, `truepeak`.
- kt-app: render settings Audio group, the report block, catalogue ×5, the factory preset, the meter panel switch.
- kt-cli: the report after `export`.
- Format: none (render settings live in the user store, not in the project); OTIO: none.
- Idle: nothing at rest; the measuring pass runs inside an export; the preview stage only while playing.

## Questions to the owner

**Q1. A mix too loud for the ceiling.** Your words (T14): "не понятно что является нормой у каждого
параметра". A target is two numbers: the loudness (−14 LUFS) and a ceiling for the peaks (−1 dBTP). Raising a
quiet narration to −14 raises its peaks too; when they would pass −1, something has to give. Today: nothing is
applied, the window prints "to −23 LUFS".
- (a) **The render raises the sound to the target and a true-peak limiter holds the peaks at the ceiling; the
  report says how much the limiter took** (*recommended*: the file is at the target; you hear the loudest peaks
  pressed down slightly, and when the limiter took a lot the report says so in the warning colour). This is what
  Premiere's "Loudness Normalization" with its "True Peak Limiter" does.
- (b) The render raises the sound only until the peaks touch the ceiling, no limiter; the file may come out
  quieter than the target and the report says by how much (the sound is untouched apart from one volume
  change; the target is a wish). Resolve's normalization stops this way.
- (c) A choice in the render settings between (a) and (b), default (a).

**Q2. The meter panel's fader and hearing the delivered sound.** Today the fader under the meters is your
listening volume only: it never reaches a file, and the export spec forbids it in the project.
- (a) **The fader stays your listening volume; a "Listen as delivered" switch on the meter panel plays the
  preview through the same gain and limiter the render would apply (measured once for the range, the same pass
  the render uses)** (*recommended*: what you hear with the switch on is the file's sound; with it off, the mix as
  edited; the fader still only sets how loud you listen). It costs a limiter while playing and one measuring pass
  when switched on after an edit.
- (b) The fader stays your listening volume; no switch: you hear the delivered sound only by playing the file.
- (c) The fader goes into the file when no target is chosen: what you hear is what you get, but a fader lowered
  for late-night listening makes a quiet file without a word; with a target chosen, the target overrides it.
