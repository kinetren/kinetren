# Proposal: speech-voiceover

> DESIGN ONLY (spec session, 2026-11-20; revised 2026-11-30 from the owner's answers, the section near the end).
> Code starts on the orchestrator's go. Tests reserved: t4310–t4339, t4407–t4409.

## Why

The owner's channel claims (`docs/ktprompts/kkt-26.11.20-channel.txt`, registry
`kkt-26.11.20-channel-index.md` C2, C4, C8):

- 2026-10-31: "I would like the voice and the music and the titles too, but I do not want to do the voicing myself"; the channel is in
  English.
- 2026-10-31: "The point is that these very videos are made in this same editor..." — every video is made
  entirely inside Kinetren.
- 2026-10-31: "well obviously the tts should be made in the program itself... literally for the second time I am
  pointing the same problem out to you" — DECISION: text-to-speech lives in the program.
- 2026-11-20: "well if anything I would like them too but also with a voiceover. like short youtube reels and
  an extended version of the video" — every video is a narrated short AND a narrated extended version
  (change `edit-versions` makes the two cuts; this change lets both speak the same sentences).
- His earlier rule for heavy models (`subtitles-and-text-editing`, Q1 context): downloaded on a click,
  pinned by version and sha256, like FFmpeg on Windows — never linked, never shipped in the release.

Today: no voice. Sound generators exist (tone, noise, sweep, beeps, silence — `src/libs/kt-media/
src/generator.rs`), titles exist (kt-text), the transcript and the Text panel are designed in
`subtitles-and-text-editing` (not applied). Note F-TXT-012 did the reconnaissance.

## What Changes

- **A script in the project**: sentences with stable ids, grouped into paragraphs, each with its text,
  voice, pace, and — once spoken — its TAKE (a reference to a stored sound file) and the words of the
  take with their times. Scripts live at the project root, so every cut of the project (both edit
  versions, every composition) can speak the same sentence.
- **A voice event**: a core, audio-only generator kind `Speech` that plays a range of sentences of a
  script — their takes joined with the pauses the punctuation and paragraphs ask for. "Place script"
  puts one voice event per paragraph on a voice track.
- **Re-speaking one sentence**: editing a sentence's text (or its voice or pace) speaks only that
  sentence again, in the background; the new take, the new words and the event's new length land
  together in ONE undo step. Until then the old voice plays.
- **Words for free**: the synthesizer's per-phoneme durations become the words of the voice in the
  event's material time, so captions with per-word highlight, the Text panel, search and region
  selection of `subtitles-and-text-editing` work on a narration without any recognizer.
- **Pronunciation and pauses**: English pronunciation from dictionaries; a word the dictionary does
  not know is underlined, and the person types how it sounds (`[Kinetren](/kˈɪnətɹɛn/)`, the misaki
  form); an explicit pause mark `[pause 1.5]` beside the punctuation pauses.
- **The engine as a downloaded component**: Kokoro-82M v1.0 (Q1) and the onnxruntime library, pinned
  by version and sha256, downloaded on a click as items of the download library (change `download-library`, the owner's A11 and B3),
  shared with the recognizer of `subtitles-and-text-editing`, loaded at run time by absolute path.
- **Stored takes are the truth**: a take is a lossless file written once (Q5); playback, the
  waveform and the export read it; nothing ever re-synthesizes to play or export. "Bake voice to file"
  makes one ordinary audio file of a voice event, for handing the narration to someone else.

## Capabilities

### New Capabilities

- `speech`: scripts, sentences and takes; local synthesis as a downloaded component; the take store;
  words from the synthesizer; re-speaking per sentence; pronunciation and pauses; length on re-speak.

### Modified Capabilities

- `generators`: the `Speech` kind — a core audio-only kind with a real duration, whose fingerprint
  carries the digest of its takes.
- `audio-render`: a changed take is heard at once (the kept final mix and the caches key on the digest).
- `export`: an export never synthesizes; a sentence not yet spoken stops it with the reason.
- `project-format`: scripts raise the file version by content; the OTIO door.
- `ui-reach`: placing a script, editing a sentence, voice and pace, pronunciation, the download card.

(The transcript and Text panel capability of `subtitles-and-text-editing` is not archived yet, so the
requirement that voice words feed it lives under `speech`; the archive of whichever change lands
second moves it.)

## Impact

- kt-model: `Project.scripts: Vec<Script>`, `Script`, `Sentence`, `Take`, `TakeWord`; the core kind
  `GeneratorKind::Speech { script, first, last, digest }`; commands `AddScript`, `SetSentences`,
  `CommitTakes`, `SetScriptVoice`; `sync_speech_events` inside `mutate_on`; `event_words`; validation
  (`check_clip_gen` checks the digest); `ClipBlock` carries the scripts its voice events name;
  `version_for` by content.
- kt-speech (new crate, no FFmpeg, no GPU): sentence split, pause marks, inline pronunciation, G2P
  from dictionaries, the runtime session behind a `Synthesizer` trait (a deterministic test
  synthesizer for the test suite), durations → word times in ticks.
- kt-media: the take source (FLAC 24-bit 24 kHz mono → 48 kHz stereo by a fixed in-crate upsampler),
  `open_gen` for `Speech`, the take store lookup, peaks from takes.
- kt-engine: nothing new in the graph; fingerprints see the digest by construction.
- kt-app: the voice's rows in the Library window (`download-library`), the `speech` lane, the
  Script view of the Text panel (Q2), the voice event's head form, menus, i18n ×5.
- kt-otio: scripts and the `kt.speech` generator in `metadata["kt"]`; a row in "What OTIO export loses".
- kt-cli: `kt-cli speak <project.kt>` speaks pending sentences headless (tests, CI with the opt-in
  model).
- Release: the binary does not link onnxruntime (`ldd`, Windows PE imports) — the release checks gain
  the name; no model or runtime in the tarball or zip.
- Idle: synthesis runs only after a sentence is finished (leaving it, Enter, focus out — no typing
  timer); paused while playing or exporting; at rest nothing runs.
- Feature note: F-TXT-012.

## The owner's answers (2026-11-30, `docs/ktprompts/kkt-26.11.30.txt`)

- Q83, line 18, whole: "Both, by choice" — option (c), row G13: Kokoro and Kyutai Pocket TTS, chosen per script (design D3).
- Q84, line 20, whole: "item 1. but it seems to me the user would not have much inconvenient work here.. our current mechanism
  of titles is very crude in its controls and inconvenient, it seems to me the voiceover will be very hard to synchronize in its current form, are there
  options to improve the control? maybe another approach?" — row G15: the Script view stays the overview, and the voice is edited and
  synced ON THE TIMELINE (design D8, revision 2026-11-30).
- Q85, line 21, whole: "item 1. it cannot grow back by itself. let the new length stand but it itself does not grow back there and does not crawl over any-
  one" — row G16: design D7 rewritten (a new length into the free room only; the overflow is shown and resolved by a click).
- Q86, line 24, whole: "item 1. english but write the others down for the future" — row G19: English; the other languages listed as future (D3).
- Q87, line 22, whole: "item 1. we cancel the strictness of the "byte for byte" rule, I am tired of the burden of the strict interpretation of this rule, it
  has to be relaxed." — takes beside the project (Q5 a); a missing take is spoken again here instead of silence (D4); the rule itself
  is the engine spec session's change (row G17).

No question is left.
