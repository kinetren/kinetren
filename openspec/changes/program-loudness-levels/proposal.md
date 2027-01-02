# Proposal: program-loudness-levels

> DESIGN (spec-engine, 2026-12-05, orch `bca9f4ce`). The owner's z10 (kkt-26.12.05 H26; H27 and H28 are its defects, taken by
> executors). Survey: F-AUD-015. Tests reserved: t4500–t4511.

## Why

The owner (kkt-26.12.05 z10, H26):

> "program loudness is arranged very strangely and cheaply.. it is unclear how to use it, did you really make it as in professional
> programs? is it really so crudely arranged there that you run its analysis once and then cannot anywhere
> correct/switch off/re-analyze it? And do I understand right that the correction is one fucking number for the WHOLE project??? well and
> the button in the sound monitoring - well it looks a bit strange.. and above it the mute button.. as if a lost place or some
> awkwardness.. cheapness.."

What is built (loudness-norms, archived 2026-11-25):
- Correcting, switching off and re-measuring all exist, but behind a 22-px row under the meters that reads only "Program". So he
  could not find them. That is H29's "the button says nothing until pressed".
- The clip match ("Match loudness…") exists only in context menus, and it leaves nothing on the event to show it was done.
- No live loudness meter exists. The meters draw peaks; the BS.1770 meter runs only in passes.
- The only scope of a measurement is the whole project.
- No render can be normalized on its own. Delivering −14 and −23 from one project means changing the project between the two
  renders.
- The measuring job stops silently while anything plays (H28), and its window has no bar (H27).

The survey (F-AUD-015) shows what professional programs do:
- a live meter on the master;
- a measurement over a chosen scope;
- corrections that are visible values at the level they act: a clip's gain, a track's fader, the master step;
- a normalization step of one render.

The programme's integrated loudness IS one number. That part of our design was right, but it was the only level shown.

## What Changes

- **A live loudness readout** under the meters: momentary, short-term and integrated loudness, LRA and true peak of the program
  output. It is coloured against the target and computed while playing only.
- **A Loudness panel** (dockable, the readout opens it) holds four levels, each with on/off, its value, what it measured and over
  what, and "Measure again":
  - the program stage;
  - the tracks (a new track-level match that sets the track's gain);
  - the selected events (the existing match);
  - the target.
- **The scope of a measurement is chosen**: the whole project, the region or loop, or the selection.
- **A clean play is a measurement.** A straight 1× play through the scope, with no starve, seek or edit, gives its integrated value
  for free and offers it in place of an analysis pass.
- **A matched event or track carries a mark**: the target, what it measured, and its sound fingerprint. So it shows "changed since
  measured" and can be re-matched or cleared from its menu.
- **A render may normalize itself** (render preset: off, the project target, or a custom target and ceiling). The step is measured
  over the rendered range, applied after the program stage, and reported. The project is not changed.
- **The listening controls** (mute, fader) are drawn as the monitor's own row, apart from the loudness readout. The two no longer
  look like one control.
- H27 and H28 are defects. The design fixes what they must do (D5): the bar, and "waiting: playback runs", with the play
  measurement as the way out.

## Revision of 2026-12-09 (kkt-26.12.09 K4)

The owner's answer to C23: variant A, with no leveler. But "the algorithms stamped levelling everywhere", and his corrections
must survive any number of re-analyses, "and not be "baked in"". What is built writes each match into the person's own gain,
so the next match overwrites his edit. The revision (design D10–D17):
- keeps every computed level (an event's, a track stage's compensation, the program stage's gain) apart from the person's
  part, and hears their sum;
- levels everything once the person turns "Auto-level loudness" on (line 14: "an explicit action … to switch on
  the auto-levelling"; off by default; turning it off stops the computed parts being heard and keeps his corrections): every audio event to its track's aim (Dialogue, Music, Effects, a number,
  Off), at the root and in every reel, then the staged tracks, then the program stage. "Level again" re-analyses on
  request, and only what is new or changed since;
- never re-levels by itself;
- moves the marks into the computed layer through the import door, the heard sound unchanged.

## Capabilities

- `audio-render`: the live meter, scoped measurement, the play measurement, the track match, the matched marks.
- `export`: the per-render normalization step and its report.
- `ui-reach`: the readout, the panel, the paths.
- `project-format` (revision): the computed levels apart, the import of the older marks.

## Impact

- kt-fx: the meter gains momentary and short-term readouts. Same code, f64.
- kt-engine: a probe-side live meter, `match_tracks`, the scope argument of `match_program`, and the play measurement's record.
- kt-model: `Matched` on events and tracks; the render preset's normalization. The file is raised by content.
- kt-app: the meters column, the Loudness panel, the menus, the render dialog.
- Invariant 2: the live meter reads the program output, never effect state. Invariant 6: no work on the callback. Invariant 11: a
  render without the step is byte-equal to today. Invariant 12: the readout repaints only while it moves.
