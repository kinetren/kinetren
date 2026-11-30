# Proposal: speech-voiceover

> DESIGN ONLY (spec session, 2026-11-20; revised 2026-11-30 from the owner's answers, the section near the end).
> Code starts on the orchestrator's go. Tests reserved: t4310–t4339, t4407–t4409.

## Why

The owner's channel claims (`docs/ktprompts/kkt-26.11.20-channel.txt`, registry
`kkt-26.11.20-channel-index.md` C2, C4, C8):

- 2026-10-31: "я бы хотел и голос и музыку и титры, но сам озвучивать я не хочу"; the channel is in
  English.
- 2026-10-31: "Суть в том что эти самые ролики сделаны в этом же редакторе..." — every video is made
  entirely inside Kinetren.
- 2026-10-31: "ну очевидно что tts должен быть в самой программе сделан... вот буквально второй раз на
  ту же проблему тебе указываю" — DECISION: text-to-speech lives in the program.
- 2026-11-20: "ну я если что хотел бы их же но еще и с озвучкой. типо короткие рилсы ютуба и
  расширенная версия ролика" — every video is a narrated short AND a narrated extended version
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

- Q83, line 18, whole: "Оба, по выбору" — option (c), row G13: Kokoro and Kyutai Pocket TTS, chosen per script (design D3).
- Q84, line 20, whole: "п.1. но мне кажется как бы тут для пользователя много неудобной работы бы не было.. у нас текущий механизм
  титров очень топорный по управлению и не удобный, мне кажется что озвучку очень тяжело будет синхронизировать в текущем виде, нету
  ли вариантов улучшить управление? может другой подход?" — row G15: the Script view stays the overview, and the voice is edited and
  synced ON THE TIMELINE (design D8, revision 2026-11-30).
- Q85, line 21, whole: "п.1. не может само оно отрастать. пусть будет длинна новая но само оно там не отрастает и не наползает ни на
  кого" — row G16: design D7 rewritten (a new length into the free room only; the overflow is shown and resolved by a click).
- Q86, line 24, whole: "п.1. английский но запиши другие на будущее" — row G19: English; the other languages listed as future (D3).
- Q87, line 22, whole: "п.1. отменяем строгость правила "байт в байт" мне надоели тяжести строгой интепретации этого правила, его
  надо ослабить." — takes beside the project (Q5 a); a missing take is spoken again here instead of silence (D4); the rule itself
  is the engine spec session's change (row G17).

No question is left.
