---
id: F-TXT-010
title: Text to speech — a narration spoken from a typed script
status: candidate
priority: B
cost: L
category: titles/subtitles
editors: [vegas-pro-2026, premiere-26, resolve-21, fcp-12, after-effects-26, capcut-2026]
we_have: no
crates: [kt-model, kt-media, kt-engine, kt-otio, kt-app]
invariants: [1, 2, 4, 5, 8, 10, 11, 12]
ui_rules: [16, 17, 20, 22, 24]
round: null
point: null
tests: []
depends_on: [F-TXT-004]
trackers: []
services: []
checked: 2026-11-20
---

# F-TXT-010 — Text to speech — a narration spoken from a typed script

## Essence

The editor types the narration, picks a voice, and the program speaks it onto the timeline as an
audio event. When he changes a sentence, the program speaks that sentence again and the event takes
the new sound. The voice is made on his machine: nothing is uploaded and no microphone is needed.
For Kinetren the owner asked for it twice, for the project's YouTube channel ("tts должен быть в
самой программе сделан", 2026-10-31).

## Who has it and how

| Editor | Version | What it is called | How it works |
|---|---|---|---|
| VEGAS Pro | 2026.0 | Tools → Text to Speech | a dialog: text up to a 5,000-character counter, a language variant and a voice, Advanced Settings with Pace, Pitch and Energy, Generate Speech, then "Add To Project Media" or "Add To Timeline" at the cursor. Offline since 2026 (the release notes: 9 languages, 54 voices); subscription only. The help page says nothing about editing or regenerating a placed result |
| Adobe Premiere | 26.x | no | no text-to-speech; the word-by-word captions of 26.3 come from transcribing recorded audio (F-TXT-004) |
| DaVinci Resolve | 21 (Studio) | AI Speech Generator (Timeline → AI Tools) | Studio only, the model is a separate download from the Extras Download Manager (1.63 GB measured by Digital Production); four stock English voices plus a custom voice from a short sample; pitch, speed, variation; a Generation ID reproduces a take when Randomise is off. About 350 characters per generation; each generation lands in the Media Pool, and a new chunk overwrites the last audio while the window stays open |
| Final Cut Pro | 12.3 | no | no built-in narration voice in the documentation read [NOT VERIFIED live] |
| After Effects | 26.x | no | not an editing tool for narration; no text-to-speech in the documentation read [NOT VERIFIED live] |
| CapCut (desktop) | 2026 | Text to speech on a text layer | the script is typed into a TEXT layer, the layer is selected, Text-to-Speech makes a separate audio clip below the video; whether editing the text later updates that clip is not documented [NOT VERIFIED] |

**Outside the core.** Clipchamp and Descript are the origin of the two details this note rests on
(punctuation as pauses; re-speaking only a selected span). Neither is in `_editors.md`.

| Program | Version | What it is called | How it works |
|---|---|---|---|
| Microsoft Clipchamp | 2026 (help pages read 2026-11-20) | Text to speech panel | full stops, commas and ellipses become pauses of three lengths, a question mark changes intonation; pitch in five steps (extra low … extra high), pace 0.5×–2×; the clip on the timeline is edited in place from the panel |
| Descript | 2026 (help pages read 2026-11-20) | Regenerate (formerly Overdub) | highlight words in the script, type new ones, press Regenerate: only that span is spoken again; the help advises selecting a few words on either side so tone and pace match. English only, needs an authorized custom AI speaker |

## The trick behind it

**1. A synthesized voice knows its own words and their times — and the editors throw that away.**
A non-autoregressive model (Kokoro, StyleTTS2-based) predicts the DURATION of every phoneme before
it makes a single sample: the time of each word is a by-product, exact to one duration frame (600
samples at 24 kHz = 25 ms = exactly 2250 of our ticks). VEGAS hands back a sound file to the media
pool, Resolve a clip per generation, CapCut a separate audio clip: none of them keeps the words, so
word captions for a generated voice need a SECOND pass of speech recognition over a voice the
program itself just wrote. Keeping the synthesizer's word list makes captions with per-word
highlight, the Text panel and search work on the narration with no recognizer at all.

**2. The unit of re-speaking must be smaller than the take, or every fix moves the whole edit.**
Resolve speaks ~350 characters at a time and a new chunk overwrites or stacks ("Generating a new
track every time" — Digital Production); VEGAS gives one file for up to 5,000 characters, so
changing one word means a new file whose every later word sits at a new time. Descript shows the way
out: re-speak only the changed span, with context words on each side. For a TTS voice the natural
span is the SENTENCE: a take keyed by (sentence text, voice, pace, engine version) leaves every other
sentence's bytes untouched, and only the changed sentence can change the length.

**3. Pauses are written as punctuation, and punctuation alone is not enough.** Clipchamp maps the full
stop, comma and ellipsis to three pause lengths; its users then ask for a longer pause and find
that extra periods change nothing (Microsoft Q&A, 2024-10-26). A pause between sentences is
therefore the editor's own silence (lengths per paragraph and sentence, plus an explicit pause mark),
not something the model is asked to produce.

Side finding: VEGAS 2026's offline voice offers 9 languages and 54 voices, the exact voice count of
the Apache-licensed Kokoro-82M v1.0 pack (54 voices, 8 languages with US and UK English) — the
same engine is very likely behind it [NOT VERIFIED].

## Pros

- No microphone, no booth, no retakes of a whole paragraph: a sentence typed again is spoken again
  in the same voice.
- The narration is text, so it is searchable, it feeds captions and it can be versioned in git
  together with the project file (the voice takes are files beside it).
- Word times come from the synthesizer, exact to 25 ms, so the per-word caption highlight is exact
  without recognition, and survives any trim (words are in the event's material time).
- A shared script lets two cuts (a 9:16 short and an extended version) speak the same sentences; fixing
  a sentence fixes both.

## Cons

- Model weights and a runtime have to come from somewhere: Resolve downloads 1.63 GB, a Kokoro pack
  is 114–326 MB plus the voice table (28 MB) and the runtime library.
- A take is not reproducible across machines by re-synthesis: the float math of the runtime depends
  on the CPU and its vector units, and the decoder of a HiFi-GAN/iSTFTNet vocoder injects noise
  [NOT VERIFIED for the ONNX export]. The bytes have to be STORED, not recomputed.
- Changing a sentence changes the event's length — whatever follows on the timeline must react, and
  the editors read leave it to the person (Resolve overwrites, VEGAS adds a new file).
- English is the strongest language; the other languages of the open models lean on espeak-ng
  (GPL-3) for pronunciation, which a non-GPL program cannot load into its process.
- Voice cloning (Resolve's custom voice, Pocket TTS) is a consent problem: the owner does not want
  his own voice, and cloning anyone else's needs their permission.

## What users say

> Generating a new track every time can make your timeline convoluted.
> — Uli Plank, Digital Production, 17.08.2026 (an image caption in a hands-on of Resolve 21's Speech Generator),
> https://digitalproduction.com/2026/08/17/hearing-voices-what-can-ai-in-davinci-resolve-21-do-for-you/

A Clipchamp user asked how to add pauses between sentences: in his words the voice ignores full stops
and rushes on, and a moderator's advice (more periods) did not lengthen the pause — Microsoft Q&A,
2024-10-26, https://learn.microsoft.com/en-us/answers/a/11905378 (paraphrased, one quote per note
kept for copyright).

Not found: a thread "switched editors because of text to speech". The VEGAS forum moved to
`forum.borisfx.com` and refused the fetch; older threads (2022–2024, the Azure cloud voice) complain
of flat inflection, but they describe the previous, cloud engine.

## How it fits Kinotrain

- CAPABILITY: openspec/specs/generators/
- The design is the OpenSpec change `speech-voiceover` (a script of sentences at the project root, a
  core audio-only generator kind `Speech`, takes stored as files beside the project, words from the
  synthesizer feeding the transcript of `subtitles-and-text-editing`).

### What already exists

- **Sound generators**: `src/libs/kt-media/src/generator.rs` (`GeneratorSource::info_for`,
  `read_audio_burst` — a sound kind fills a burst from the global sample number) and the kinds of
  `src/libs/kt-model/src/genmedia.rs` (`GeneratorKind::Text` core, `Plugin`, `Missing`). A plugin
  kind may not do I/O (`docs/features/plugins/hosts/plugin-abi-and-sandbox.md`), and a voice reads
  take files — so it is a CORE kind like the title, not a plugin.
- **Download on a click, pinned**: `src/apps/kt-app/src/ffmpeg_setup.rs` (`PINNED_SHA256`, two
  mirrors, the size checked before hashing, `.partial-<pid>` renamed atomically) and the pin guard
  `src/scripts/dist-check.py`. `subtitles-and-text-editing` plans the same card for its recognizer.
- **Offline work on the scheduler**: `kt_time::sched` lanes; `src/apps/kt-app/src/reel_preview.rs`
  is the pattern of a service with a queue, dedup and a disk tier keyed by content.
- **Words in material time**: the transcript design of `subtitles-and-text-editing` (D1) — a voice
  event's words follow the same rule.
- **The project file**: `src/libs/kt-model/src/project_file.rs` raises the version by content
  (`version_for`, now up to 7).

### What is missing

- A script model (sentences with ids, voice, pace, their takes and word times), a take store, an
  inference runtime and a pronunciation dictionary, a download card that is not FFmpeg-specific.

### What gets in the way

- **Every fingerprint of an event is its Debug form** (`src/libs/kt-engine/src/audio.rs:849`,
  `hash_debug(c)` for the kept final mix; `content_hash` in `src/libs/kt-engine/src/video.rs` for
  reels): an event that names a script by id would keep its fingerprint when the voice changes, and
  the kept mix would replay the old voice (invariant 2). The event must carry a digest of its takes.
- **Invariant 11** forbids re-synthesis as the source of truth; **invariant 10's spirit** forbids
  linking the runtime; **R.70** forbids blobs in the project file.
- **espeak-ng is GPL-3**: the program is not GPL, so pronunciation comes from dictionaries only, with
  a typed override for unknown words.

### Which invariants it touches

1 (the take is 24 kHz mono; the source converts inside, nobody else sees it), 2 (the kept mix must
see a changed take), 4 (the coverage of a voice event is its takes), 5 (the synthesizer opens no
media source; the take source lives under a MediaWorker), 8 (waveforms from the take store, no decode
on scroll), 10 (the runtime is loaded at run time by absolute path), 11 (stored takes are the truth),
12 (nothing runs at rest). UI rules 16, 17, 20, 22, 24.

## Estimate

| What | Answer |
|---|---|
| Volume | L — a whole round: model and format, the take source, the runtime and dictionaries, the panel |
| Where the main work is | kt-model (scripts, the Speech kind, commands), a new `kt-speech` crate (sentences, G2P, the runtime, timings), kt-media (the take source), kt-engine (fingerprints), kt-app (component download, synthesis lane, the panel) |
| Project format | the next free `.kt` version by content (`has_scripts()`) |
| Tests that will have to be written | t4100–t4125 of the change |
| Depends on | F-TXT-004 (the transcript and the Text panel); `ripple-and-trim-modes` for the length rule |
| Breaks compatibility | no: projects without scripts are byte-identical; an older build refuses a project with scripts |

## Verdict

We take it — the owner's direct decision (2026-10-31). The engine to recommend is Kokoro-82M v1.0
(Apache-2.0 code and weights, per-phoneme durations in the ONNX export, English with 28 voices),
downloaded on a click with an onnxruntime library (MIT) loaded by absolute path; pronunciation from
dictionaries, never espeak-ng (GPL-3). The take is stored, re-speaking is per sentence, and the words
of the voice feed captions without recognition. Engine, script place, length rule and languages are
the owner's questions in the change.

## Sources

- https://huggingface.co/hexgrad/Kokoro-82M (2026-11-20) — Apache-2.0, v1.0 of 2025-01-27, 82 M parameters, 8 languages, 54 voices, 24 kHz
- https://github.com/thewh1teagle/kokoro-onnx/releases (2026-11-20) — `model-files-v1.1`: 326 MB full, 164 MB fp16, 114 MB int8, `voices-v1.0.bin` 28 MB; every model of the release has a duration output
- https://docs.rs/crate/voice-g2p/latest/source/README.md (2026-11-20) — MIT, ~90k gold + ~93k silver English entries, espeak-ng optional; the dictionaries' own licence not stated [OPEN]
- https://docs.rs/crate/ort/latest/source/src/lib.rs (2026-11-20) — `ort` 2.0.0-rc.12, `load-dynamic`, `ort::init_from(path)`
- https://cdn.borisfx.com/borisfx/Documentation/vegas/2026/en/content/topics/8-design/texttospeech.htm (2026-11-20)
- https://digitalproduction.com/2026/08/17/hearing-voices-what-can-ai-in-davinci-resolve-21-do-for-you/ (2026-11-20)
- https://support.microsoft.com/en-us/clipchamp/how-to-use-the-text-to-speech-feature (2026-11-20, via search summary)
- https://learn.microsoft.com/en-us/answers/a/11905378 (2026-11-20)
- https://help.descript.com/hc/en-us/articles/13832955606413-Use-Regenerate-to-change-what-was-said (2026-11-20, via search summary)
- https://www.capcut.com/help/text-to-speech-feature (2026-11-20, via search summary)
- https://github.com/kyutai-labs/pocket-tts and https://huggingface.co/kyutai/pocket-tts (2026-11-20, via search summary) — MIT code, CC-BY-4.0 weights behind accepting access conditions, cloning from a short sample

Caveats. None of the editors was run live. The Resolve row rests on Digital Production's hands-on
and secondary guides (the Reference Manual was not opened); the FCP and After Effects "no" rows are
absence in the documentation read. `huggingface.co/hexgrad/Kokoro-82M/blob/main/VOICES.md` and
`github.com/hexgrad/misaki` refused the fetch: the English voice count (20 US + 8 UK = 28) is from the
2026-10-31 research, and the licence of misaki's gold/silver dictionaries is still open (likely
CMUdict-derived, BSD-style — to be confirmed before the pin). Clipchamp and Descript are not keys of
`_editors.md`.
