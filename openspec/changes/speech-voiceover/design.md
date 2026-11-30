# Design: speech-voiceover

> DESIGN ONLY, revision 1 (2026-11-20), base `fb813933`. Q1–Q5 in `proposal.md`; the defaults follow
> the recommended options. Note: F-TXT-012.

## Context

Read on `fb813933` (file:line pointers verified that day unless marked):

- **Generator kinds** — `src/libs/kt-model/src/genmedia.rs:37`: `GeneratorKind` = `Text` (core) |
  `Plugin(PluginSlot)` (untagged, `de_generator`) | `Missing(MissingSlot)` (untagged, last). An
  unknown `kind` tag reads as `Missing`: kept, written back unchanged, played as a named placeholder
  (`factory::open_gen`, t1050). Values live on the event (`ClipEvent.gen`), the kind on the media
  (`gen:<tag>` path).
- **Sound generators** — `src/libs/kt-media/src/generator.rs:80` `info_for`: duration `Tick(0)`
  ("no duration"), `has_video = !synth`; `read_audio_burst` (line 319) fills a burst from the GLOBAL
  sample number through the plugin's `Synth` (`kt_plugin_api::generator::Synth`, `fn(&[f64], i64,
  &mut [f32])`). A plugin may do no I/O (`docs/features/plugins/hosts/plugin-abi-and-sandbox.md`):
  a voice reads take files, so it is a CORE kind, as the title stayed core.
- **Retune** — `src/libs/kt-media/src/factory.rs:79` `open_gen`, `:94` `can_retune_gen` (must match
  `retune_gen` exactly, t660); kt-app `sync_gen_sources` and `Player::update_gen` carry value edits
  without a plan rebuild (law P).
- **Fingerprints by Debug** — `src/libs/kt-engine/src/audio.rs:849` `hash_debug(c)` is an audio
  event's fingerprint; `scene_hash` (`:1012`) keys the kept final mix by the fingerprints heard in a
  range (invariant 2, kept-mix-settle); `content_hash` (`src/libs/kt-engine/src/video.rs:489`) keys
  reel previews and their disk tier. All of them see only what the `ClipEvent` holds.
- **Project file** — `src/libs/kt-model/src/project_file.rs:99` `version_for` by content, highest
  `PROJECT_FILE_VERSION_TEXT_SOURCE = 7`; other designs (subtitles, frame formats) also claim "the next
  free version" — the number is taken at merge time.
- **Download on a click** — `src/apps/kt-app/src/ffmpeg_setup.rs`: `PINNED_VERSION`, `PINNED_ARCHIVE`,
  `PINNED_SHA256`, two `PINNED_URLS`, `PINNED_SIZE` checked before hashing, `.partial-<pid>` renamed
  atomically, stale partials of dead processes swept; `src/scripts/dist-check.py` guards pins;
  `src/libs/kt-ffmpeg/src/search.rs` is the pure search plan.
- **Background work** — `kt_time::sched` lanes (kt-app CLAUDE.md "Background work is a job"):
  `Visible`/`Background` pause while playing or exporting; no sleeps, no timers.
- **Transcript** — `subtitles-and-text-editing` D1: `Word { t0, t1, text, conf, para }` in MATERIAL
  ticks, one word per file line; the Text panel D3; captions D5 (not applied yet).
- **Ripple** — `ripple-and-trim-modes`: `ops::ripple_plan`, scopes, the auto-ripple mode (not applied).
- **Edit versions** — `edit-versions` (designed in the same round): two cuts of one project.

## Goals / Non-Goals

**Goals:** type a narration, hear it in a chosen English voice, re-speak one sentence, keep the edit in
order, get exact word captions without recognition, the same voice on every machine, nothing at rest.

**Non-Goals:** voice cloning (Q1 b); singing or emotion controls; languages other than English in the
first stage (Q4); speaking a subtitle file of foreign footage (later: a script can be made from a
transcript, not in this change); a cloud engine (the owner: inside the program).

## D1. Scripts at the project root

```text
Project.scripts: Vec<Script>                         // empty = not written (byte-identical files)
Script   { id: ScriptId, name: String, lang: Lang, voice: VoiceId, pace: f64,
           gaps: Gaps, sentences: Vec<Sentence> }     // order = speaking order
Sentence { id: SentenceId, text: String, para: bool,  // para: starts a paragraph
           voice: Option<VoiceId>, pace: Option<f64>, take: Option<Take> }
Take     { key: TakeKey, samples: u32,               // 24 kHz frames of the stored file
           words: Vec<TakeWord> }
TakeWord { t0: Tick, t1: Tick, text: String }         // ticks from the take's first sample
Gaps     { sentence: Tick, paragraph: Tick }          // the editor's own silences (Clipchamp detail)
TakeKey  = hash(engine id+version, model sha256, voice, pace, normalized text with marks)
```

- Ids are stable; a sentence never changes id when its text changes (the events naming it keep
  naming it). A split sentence keeps its id on the left part.
- Scripts are ROOT data like `media`: `swap_reel` does NOT swap them (an event inside a composition
  names a root script), `ClipBlock` carries every script its voice events name, remapped on paste
  into another project (`block_extras`, the one rule of what travels).
- In the `.kt` file: one sentence per line; one take word per line inside it (the R.70 git rule).

## D2. The `Speech` kind — core, audio only, digest on the event

```text
GeneratorKind::Speech { script: ScriptId, first: SentenceId, last: SentenceId, digest: u64 }
```

- The event's material is the concatenation, in script order, of the takes of `first..=last` with
  `Gaps` between them (`paragraph` before a `para` sentence, `sentence` otherwise) and the explicit
  `[pause s]` marks. `Project::speech_plan(script, first, last)` is the ONE function that lays it out;
  the source, the waveform, the words and the length all read it.
- **`digest` is the hash of the plan** (take keys, gaps, marks). It is DERIVED and kept by
  construction: `sync_speech_events` runs inside `mutate_on` after any command that touches a script
  (as `sync_gen_to_link_group` does for values) and rewrites `digest` AND `duration` of every event
  naming a changed sentence — in the same undo step. `check_clip_gen` refuses an event whose digest
  is not the plan's (strict, like `GenKindMismatch`). Why on the event: every fingerprint in the
  engine is the event's Debug form (Context), so a changed voice changes the kept mix key, the reel
  `content_hash`, the render cache key and the peaks key with no code in any of them.
- `info_for(Speech)`: `has_video: false`, `has_audio: true`, `duration` = the plan's length (a REAL
  end: trims stop at it, rule 16 error stop). The kind's passport rows (`voice`, `pace`) are the
  SCRIPT's values shown on the event's head; `ApplyGenToAll` does not apply (one script already is
  "all places"). The kind is not a morpher substitute source in this change (refused with a reason).
- An older build reads `speech` as `Missing` — but the file version (D10) makes it refuse first.

## D3. Synthesis (Q1 c: both engines, per script; revision 2026-11-30)

A script names its engine: **Kokoro** (the default; word times from its durations) or **Kyutai Pocket TTS** (voice
imitation from a short sample, with the consent line of its terms in the picker; no word times of its own: the subtitles'
recognizer aligns its words, a second library item). Both are library items (D5); Kyutai's weights sit behind Hugging Face's
access form, so its row is fetched with the person's token or from our mirror on kinetren.com if its licence allows (checked
before the pin), and its credit line goes into the render's metadata. A Kyutai take stores its seed with it. **Languages**: English
now; Spanish, French, Italian, Brazilian Portuguese, Hindi, Japanese and Mandarin are written down as future, each when it has a
pronunciation source without GPL (the owner's G19).


- **Engine**: Kokoro-82M v1.0, the ONNX export with a per-token duration output (thewh1teagle
  `model-files-v1.1`, or our own re-export from the Apache upstream — the pin names whichever), the
  `voices-v1.0.bin` table, 24 kHz mono float output. Precision chosen in the card (full by default).
- **Runtime**: `ort` 2.0 (rc at the pin) with `load-dynamic`, initialized by `ort::init_from(<absolute
  path of the downloaded library>)` — never by name (Windows ships an older `onnxruntime.dll` in
  System32), never `ORT_DYLIB_PATH` from the environment. Threads: half the cores, as the recognizer.
- **Crate `kt-speech`** (no FFmpeg, no GPU, no audio device): sentence splitting (abbreviations,
  numbers, decimal points), the marks `[word](/phonemes/)` and `[pause s]`, number and symbol
  normalization, G2P from the misaki gold/silver dictionaries (`voice-g2p`, MIT, or `misaki-rs` with
  default features off — NO espeak-ng, GPL-3), the token limit (510 phoneme tokens per call: a long
  sentence is split at commas into calls whose outputs are joined), and the `Synthesizer` trait. A
  `TestSynth` (fixed duration per phoneme, a deterministic tone per phoneme) runs the whole test suite;
  the real engine runs in opt-in tests (`KT_SPEECH_MODEL=<dir>`, an honest skip otherwise).
- **Unknown words**: a word in no dictionary is spoken by letter-to-sound fallback rules of the crate
  and flagged; the panel underlines it (rule 16 error style) until the person types a pronunciation.
- **Words**: the durations of the tokens of each word are summed; one duration frame = 600 samples at
  24 kHz = 25 ms = exactly 2250 ticks, so `t0`/`t1` are integers with no rounding. The take's
  `samples` must equal Σ durations × 600 (checked; a mismatch refuses the take).
- **Pitch** is not a speech parameter: the existing Pitch effect on the event does it (rule 24, one
  widget). Pace is Kokoro's speed input, per script with a per-sentence override.

## D4. The take store and determinism (Q5 a)

- A take is written once as FLAC, 24-bit, 24 kHz mono (`round(x·2²³)` clamped — the quantization is
  ours), named `<TakeKey>.flac`, in `<project dir>/<project name> voice/`. Before the first save:
  `<data>/voice/`; `write_project_guarded` copies the referenced takes beside the project before the
  project file is renamed into place (a project never names a take its folder lacks). Recovery files
  name takes by key; lookup order: beside the project, then the data store.
- **The stored samples are the truth** (invariant 11): playback, peaks, export and bake read the file;
  nothing re-synthesizes to play. FLAC is lossless, so any FFmpeg 6–9 decodes the same samples.
- **24 kHz mono → 48 kHz stereo inside the source** (invariant 1) by the engine's own resampler (rubato, as
  `determinism-relaxed` sets it): the same bytes on one machine, within `AudioTol` across machines (the owner relaxed the byte-for-byte rule on 2026-11-30, `determinism-relaxed`).
- A missing take file (the project moved without its folder): the sentence is spoken again here at rest (the owner relaxed
  the byte-for-byte rule, G17), the event is marked "spoken again on this computer" until the person accepts it; before the new
  take lands it plays silence of the plan's length. A changed engine version re-speaks only on "Re-speak".
- "Remove unused voice takes" (File menu) deletes takes no script of the saved project names, after a
  confirmation listing the count; nothing is removed by itself (rule 20).

## D5. The voice is three items of the download library (revision 2026-11-29)

The component mechanism this design once proposed (`ffmpeg_setup.rs` generalized into `components.rs`) is now the
change `download-library` (the owner's A11, "все что у нас качается … библиотеки"; B3: the list from our signed server,
Q77 for where it lives): one catalogue, one folder `<local>/library/<kind>/<id>/<version>/`, one resolver
`library::resolve(id)`, one Library window. The voice adds three rows of kinds `speech-runtime` (onnxruntime per
platform) and `speech-model` (the Kokoro model and its voices), each pinned by version and sha256 and depending on the
runtime; the speech loader asks `library::resolve`, and a version the loader does not accept is a row state ("needs
vY"). The missing-item line of a feature opens the Library on that row. Nothing here builds a second download path;
if this change is applied before `download-library`, it waits for that change's stage 1–2.

## D6. Words of a voice feed the transcript

`event_words(project, clip) -> Cow<[Word]>` is the ONE door the Text panel, captions, search and
region selection ask: a file event → its media's transcript (subtitles D1); a `Speech` event → the take
words laid out by `speech_plan`, in the event's material ticks. A split, trim, move, reverse or speed
change needs no word edit (the representation keeps them in sync, as for keys). `conf` is 255 (the
synthesizer is certain); `para` follows the sentence. "Create captions from text" therefore works on a
narration with no recognizer download.

## D7. Re-speaking one sentence, the length (revision 2026-11-30, the owner's G16)

- **Draft → commit** as before: leaving a sentence queues its synthesis on the `speech` lane (class `Visible`), the old voice plays
  meanwhile, the event shows a "speaking…" hatch.
- **The new length goes into the free room only.** When the take lands: shorter → the event takes the take's length (the gap after
  it grows); longer → the event takes the length up to the next event on its track (or its own former end if something stands right
  after), never over it. What does not fit is drawn as a hatched tail past the event's end with two buttons on it: **Make room**
  (moves the later events of that voice track by the overflow, one step; auto-ripple's scope when it is on) and **Faster** (re-speaks
  the sentence at the pace that fits, within the pace limits; past them it says so). Nothing moves or overlaps by itself.
- Undo restores the old text and take in one step ("Speak: <first words>").

## D16. Voice on the timeline — the controls (the owner's G15)

The Script view (D8) is the overview; the work of syncing is done where the picture is:
1. **Words on the voice event**: the event draws its words over the waveform at their times (D6's words), like a karaoke strip;
   a double click on a word edits the sentence IN PLACE on the timeline (the same draft → commit), Enter splits it into two events.
2. **Drag a word to the moment it belongs to**: the sentence moves so that word lands there (the event moves; a pause mark is put
   before the word when the sentence is pinned at its start). The status line names the word and the time.
3. **Pin to the picture**: right-click a sentence › "Starts with…" and click an event or a marker: the sentence follows it when the
   edit moves (a link of the event's start to the target's, R.61's link on the start).
4. **Speak along**: play, and press the place key (Enter in the Script view) at each moment the next sentence must begin: the
   sentences are laid out at those moments, each into its free room (D7). The fastest way to set the rhythm of a narration to a cut.
5. **The gaps are handles**: dragging the gap between two sentences of one track moves the later one (its pause), never into the
   earlier.
6. **Pace by the edge**: Alt+drag of the event's end asks a re-speak at the pace that fits that length (within the limits).
The same in-place text editing and drag-to-moment serve titles and subtitles: a title's text is edited on the preview and its words
on its event (`subtitles-and-text-editing` takes the text editing; this change gives the voice its part). No new window.

## D8. Where it is done (Q2 a, with D16's timeline controls; UI rule 22)

- **Text panel, "Script" view** (a tab of the subtitles panel beside the bin): the script as
  paragraphs; the sentence under the playhead lit while playing; unknown words underlined; per-sentence
  voice/pace overrides by right click; "New script", "Place script at playhead" (one voice event per
  paragraph on the selected audio track, or a new track named "Voice"); a sentence's right-click
  "Re-speak" (same text, a new take — only if the key changed: engine or voice pack updated).
- **The voice event's head** in the chain strip (the generator head slot): voice (a picker with a
  play-sample button), pace, the script's name, "Edit in Text panel". No new window (t757 registry
  unchanged).
- Menus: the bin card menu "New script", the timeline's track header "Place script…", File "Remove
  unused voice takes", the event's "Bake voice to file".

## D9. Export, bake, OTIO

- An export NEVER synthesizes. A sentence of a voice event in the range still a draft (or with no
  take) stops the export before it starts, naming the sentences (rule 16); a missing take file renders
  as a missing source renders today.
- "Bake voice to file": the event's sound (48 kHz stereo, post-source, pre-FX) written as FLAC beside
  the project and added to the bin; the event is not replaced (rule 20).
- OTIO: the `Speech` event as `GeneratorReference.1` `kt.speech` with its fields; scripts in
  `metadata["kt"]`. Row for "What OTIO export loses":

  | planned: speech-voiceover (design 2026-11-20) | Scripts (sentences, voices, pace, takes and their word times) and voice events (`Speech` generator) whose sound is stored take files beside the project | Carried only in `metadata["kt"]` (scripts) and as a `GeneratorReference` `kt.speech`; a foreign editor sees an empty generator and plays no voice — "Bake voice to file" makes an ordinary audio file to hand over |

## D10. Format

`.kt`: `Project.scripts` and the `speech` kind raise the file to the next free version by content
(`has_scripts()`); a project without scripts is byte-identical. An older build refuses it naming the
version (better than opening voice events as silent placeholders and dropping the scripts on save).
kt-otio envelope: the next `KT_META_VERSION` by content.

## D11. Two edit versions, one script

`edit-versions` makes the short and the extended cut of one project. Both place voice events naming
sentences of the same root script; the short may name a sub-range (`first..=last`) or single sentences.
A re-spoken sentence changes every event naming it, in both cuts, in one step; each cut's ripple
(D7) runs on its own voice track. A cut that wants different wording for one sentence uses "Make this
sentence its own" (copies the sentence under a new id into the script, the event re-points) — a later
stage, listed in tasks.

## D12. Class walk — "an event's sound is computed from text and changes when the text changes"

The mechanism: content that is derived asynchronously, stored apart from the model, and changes an
event's length. Every place it can act:

| Subsystem / place | Risk | Rule here |
|---|---|---|
| kept final mix (`scene_hash`, audio.rs) | old voice replayed after a re-speak | `digest` on the event moves the fingerprint (t4319) |
| burst cache / prefetch (invariant 4) | stale pre-FX bursts of the old take | the source address salt includes `digest`; a changed digest is a new source (`can_retune_gen` false when the length changes) |
| reel previews + disk tier (`content_hash`) | a composition's strip shows the old waveform | the digest is in the event's Debug form |
| render cache on disk (`cached-final-render`) | a cached final render with the old voice | keyed by `content_hash` — covered by the same digest |
| waveform peaks (invariant 8) | decode on scroll, stale peaks | peaks per take key in the sidecar (`take_peaks`), the event's peaks laid out by the plan; no decode on draw |
| loudness / sync analysis (sidecar `loudness`, `sync_offset`) | analysed by media id → a voice kind's media is shared | keyed by `digest` for speech events |
| export (invariant 9, 11) | synthesizing during export → machine-dependent bytes | never synthesizes; refuses on drafts (t4320) |
| undo/redo | text and take drift apart | one command, one step (D7) |
| autosave / recovery | a recovery names takes only in the data store | lookup order beside → data store (D4) |
| copy/paste between projects (`block_extras`) | a pasted voice event names a script the target lacks | `ClipBlock` carries scripts, ids remapped (t4316) |
| compositions (`swap_reel`) | scripts swapped into a reel, the root loses them | scripts stay at the root (t4316) |
| morpher substitution | a layer substitutes a `Speech` media with no sentence range | refused with a reason in this change |
| split / trim / reverse / speed | words desync | material-time words through `event_words` (t4315) |
| missing files (kt-app "Missing sources") | a lost take plays wrong audio | silence + missing-source look + "Speak again" (t4333) |
| the scheduler (one-scheduler) | synthesis steals CPU from playback (invariant 6) | `Visible` lane, paused by the player's and the export's votes |
| telemetry trace | synthesis invisible in a "why Loading" question | a `speech` slice kind per job |
| kt-cli `probe` | a voice event printed as an unknown generator | prints script, sentences, take keys |
| release checks (invariant 10) | onnxruntime linked by accident | `ldd` and PE import checks name onnxruntime (t4332) |
| Flatpak (`flatpak-flathub`) | the download lands outside the sandbox data dir | the component root is `kt_dirs` data, as FFmpeg's |

## D13. Callers walk (grep on `fb813933`)

- `GeneratorKind` exhaustive matches: `genmedia.rs` (tag, specs, get/set, flags, path codec),
  `src/libs/kt-model/src/project.rs`, `src/libs/kt-media/src/factory.rs`, `generator.rs`,
  `src/apps/kt-app/src/gen_ui.rs` — a new core variant fails to compile in each; each gets its arm.
- `info_for` (generator.rs, factory.rs): callers assume duration 0 = "no duration" — the drop default
  (5 s) and the unlimited trim in `place_media_at` (kt-app `timeline.rs`, `bin_panel.rs`, `app.rs`) must
  use the real duration for `Speech`.
- `can_retune_gen` (factory.rs, kt-engine `player.rs`, `tests/player_dynamic.rs`): a digest change with
  a length change refuses retune (recreate); same length → retune with the new plan.
- `open_gen` callers (kt-engine tests `gen_event.rs`, `gen_sound_render.rs`, `golden_export.rs`,
  `render_cache.rs`, `no_partial.rs`, `nest_param.rs`): the speech source needs the take store root —
  `GenState` gains `speech: Option<Arc<SpeechPlan>>`, resolved by the one door, `None` elsewhere.
- `gen_source_addr` (kt-engine `lib.rs`, `video.rs`), `sync_gen_sources` / `update_gen` (kt-app
  `app.rs`, kt-engine `player.rs`, kt-model `model.rs`): the plan travels with the value strip.
- `fit_gen_to_media`, `check_clip_gen`, `gen_kind_path` (kt-model `model.rs`, `project.rs`,
  `published.rs`; kt-app `fx_thumbs.rs`, `bin_panel.rs`, `gen_ui.rs`): `Speech` fitted to its media,
  digest checked; `fx_thumbs` skips an audio-only kind.
- `ApplyGenToAll`, `sync_gen_to_link_group` (model.rs, fx_editor.rs, gen_ui.rs): not offered for
  `Speech`; a voice event has no link group.
- `generator_kind_menu` (gen_ui.rs, bin_panel.rs): `Speech` is not created from the kind menu (a voice
  needs a script) — it comes from "Place script".
- `swap_reel` (project.rs), `block_extras` (ops.rs), `version_for` (project_file.rs): D1, D10.
- `hash_debug` (audio.rs:849), `scene_hash`, `content_hash` (video.rs:489), `reel_row`
  (`reel_preview.rs:412`): no change needed BECAUSE of the digest; t4319 guards it.

## D14. Idle

At rest nothing runs: synthesis starts only when a sentence is left after an edit; the panel's lit word
moves only with the playhead; the underline of unknown words is computed once per sentence revision;
the download card's progress repaints only while a download runs. The live `idle` scene adds the Script
view open on a long script, a pause, and the mouse moving over it: no work counter but hover frames
(t4330). Measured on the heavy showcase project with voice events placed.

## D15. Planned live scenario and What's new

- Planned live scenario `voiceover` (t4331): New script → type two paragraphs → the card (the test
  synthesizer stands in for the download in the bench) → Place script → two voice events → play: the
  lit word walks → edit the second sentence, leave it → "speaking…" → the event grows, the next voice
  event moves → Ctrl+Z → back. Screenshots per step.
- What's new (planned line): "Narration without a microphone: type the script, pick a voice, and
  Kinetren speaks it onto the timeline; change a sentence and only that sentence is spoken again, and
  captions highlight every spoken word."

## Rejected

- **espeak-ng for pronunciation** — GPL-3; loading it into the process makes a combined work.
- **piper (piper1-gpl)** — GPL; its best English voices are research-only.
- **sherpa-onnx TTS** — pulls espeak-ng.
- **XTTS** — non-commercial weights; **Supertonic** — OpenRAIL-M use restrictions; **KittenTTS 2** — a
  custom licence.
- **Re-synthesis as the source of the sound** — machine-dependent bytes (invariant 11).
- **Takes in the project file** — R.70 (no blobs; git-readable text).
- **The sidecar as the take store** — the sidecar is a cache deleted when broken (t872); a take is
  content.
- **A plugin kind** — plugins may not read files.
- **Whole-script takes** (VEGAS/Resolve) — one word changes every later word's time.
- **Speech words through the recognizer** — the synthesizer already knows them.

## Not verified

- That the Kokoro ONNX vocoder injects noise (why re-synthesis may differ); the design does not depend
  on it — takes are stored either way.
- The licence of misaki's gold/silver dictionaries (likely CMUdict-derived, BSD-style): must be
  confirmed before the pin; without it the dictionaries cannot be downloaded or embedded.
- The English voice count 28 (20 US + 8 UK): VOICES.md refused the fetch on 2026-11-20.
- The onnxruntime version and library sizes: taken at pin time from the release, not measured here.
- The duration frame of 600 samples: from the 2026-10-31 reading of the Kokoro source.
