# Proposal: speech-voiceover

> DESIGN ONLY (spec session, 2026-11-20). Code starts on the owner's word after his answers to the
> questions at the end. Tests reserved: t4310–t4339.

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

## Questions to the owner

(Q83–Q87 of `docs/owner-checks.md`: Q1–Q5 below; re-read 2026-11-29 against `d51c7e21`.)

**Q1. Which voice engine is downloaded?** Your words (2026-10-31): "tts должен быть в самой программе
сделан"; your rule: heavy models are downloaded on a click and pinned, never shipped. Today there is
no voice. Both engines below run on the processor of your machine, with nothing sent anywhere.
- (a) **Kokoro, English voices** (*recommended*): 28 English voices (American and British, men and
  women); the program knows the exact time of every spoken word, so captions highlight each word
  exactly and the Text panel works on the narration with no speech recognition at all; the same take
  is spoken the same way every time it is re-spoken with the same text. The download is the model —
  326 MB at full precision (or 164 MB / 114 MB in reduced precision, quality not yet compared by
  us) — plus 28 MB of voices and the runtime library. Its licence allows commercial use with no
  credit line. Lost: no voice cloning.
- (b) **Kyutai Pocket TTS**: can imitate a voice from a few seconds of a recording (only with that
  person's consent, by its terms); each take is drawn at random, so the program must store a number to
  repeat it; it gives no word times, so captions of the narration need the speech recognizer of the
  subtitles work (a second download). Its weights sit behind an access form on Hugging Face, so a
  one-click download needs either your Hugging Face account in the program or our own mirror, and its
  licence requires a credit line for the weights.
- (c) Both, chosen per script — twice the download and two sets of rules; only worth it if (a)'s voices
  disappoint you.

**Q2. Where do you type the script?** Your words: the videos are made "в этом же редакторе"; earlier
(B5) "мне не нужно топорное окно … мне нужна возможность "ходить" по этому тексту". UI rule 22: chain
strip head → a section of an existing window → a panel → a window.
- (a) **In the Text panel of the subtitles work, its "Script" view** (*recommended*): one place for the
  text of the whole video — you type, the sentence you leave is spoken, the word being heard lights up
  while playing, clicking a word moves the playhead, search finds a phrase in the narration. The voice
  event's head in the chain strip shows only its voice and pace. Cost: the Text panel must exist first
  — if the voice comes before the subtitles work, this change builds that panel's frame itself.
- (b) In the voice event's own form at the head of the chain strip, as a title's text is typed today:
  available without the Text panel, but a ten-minute script is edited in a narrow strip, one event's
  paragraph at a time, with no search across the whole narration.
- (c) Both, the same text in two places (rule 17: both behave the same) — more to build and test.

**Q3. A re-spoken sentence came out longer or shorter. What happens to the edit?** Your rule 20:
"nothing grows back or is cut off by itself". Today no event changes length unless you drag it.
- (a) **The voice event takes the new length; the later voice events on the same voice track move with
  it, keeping their pauses; the picture, the music and the captions of other tracks stay** (*recommended*:
  the narration never overlaps itself or opens a hole; you see where the voice now runs past a cut and
  move the picture yourself, or use the ripple command of the ripple work to move everything). When
  auto-ripple is on, its scope decides instead. Undo returns the old sentence and every moved event in
  one step.
- (b) The voice event takes the new length and nothing else moves: a longer sentence runs into the next
  voice event (both voices heard at once, marked red), a shorter one leaves a silent gap.
- (c) The event keeps its length and the sentence is spoken faster or slower to fit; past the pace
  limit its end is cut and marked red. The voice's pace then changes where you did not ask for it.

**Q4. Voices in other languages from the start?** The channel is English. Kokoro also speaks Spanish,
French, Italian, Brazilian Portuguese, Hindi, Japanese and Mandarin, but their pronunciation in the
original project comes from espeak-ng, whose licence (GPL-3) cannot be loaded into Kinetren.
- (a) **English only at first** (*recommended*): American and British English with their dictionaries;
  other languages are added one by one when each has a non-GPL pronunciation source.
- (b) All languages now: each needs its own pronunciation rules written or found under a usable
  licence; Japanese and Mandarin need extra dictionaries to download. Much more work before the first
  English video.

**Q5. Where are the spoken takes kept?** Today every sound of a project is a file you chose or a sound
the program computes from numbers; a voice is neither — it is made once and must stay the same (a
re-made voice on another machine can differ slightly, and your rule is that audio is byte for byte).
The project file holds no sound (your format rule: readable text, good for git).
- (a) **A folder beside the project, "<project name> voice", one small lossless file per sentence take**
  (*recommended*): copy the project with its folder to another machine and the narration is the same,
  with no download there. Before the first save the takes wait in the program's data folder and are
  moved beside the project when you save it. Old takes of sentences you rewrote stay until "Remove
  unused voice takes" (nothing disappears by itself).
- (b) In the program's data folder on this machine only: nothing appears beside the project, but on
  another machine every sentence must be spoken again there (the engine downloaded there too), and the
  voice may differ slightly from what you approved.
