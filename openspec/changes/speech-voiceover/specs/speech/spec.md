## Purpose

A narration spoken from a typed script: sentences at the project root, spoken locally by a downloaded
engine, stored as takes that are the truth of the sound, re-spoken one sentence at a time, and giving
their own words and times to captions and the Text panel without recognition.

## ADDED Requirements

### Requirement: A script is sentences with stable ids at the project root
A project SHALL hold scripts at its root, each an ordered list of sentences with stable ids, text,
paragraph starts, optional voice and pace overrides and, once spoken, a take with its word times; a
voice event SHALL name a script and a range of its sentences; a command that changes a sentence SHALL
update the digest and the length of every event naming it in the same undo step; scripts SHALL stay at
the root when a composition is entered and SHALL travel with copied voice events.
Why: two cuts of one project speak the same sentences (owner 2026-11-20); the digest makes every
fingerprint see a changed voice.

#### Scenario: A sentence edit reaches every event that names it
- **WHEN** a script of four sentences is placed as two voice events, the third sentence gets a new take one second longer, then Undo
- **THEN** the second event's digest and duration change in the same undo step and the first event is untouched; the model refuses an event whose digest is not its plan's; Undo restores text, take, digest and duration together
- **TEST** t4314 (`src/libs/kt-model/tests/speech.rs`)

#### Scenario: Scripts stay at the root and travel with a copy
- **WHEN** a voice event inside a composition is played from the root, and a voice event is copied and pasted into another project that already has a script with the same id
- **THEN** the event inside the composition names the root script; the paste brings the script under a new id and the pasted event names it
- **TEST** t4316 (`src/libs/kt-model/tests/speech.rs`)

### Requirement: Sentences are split, marked and pronounced without GPL code
The speech crate SHALL split text into sentences (abbreviations and decimal numbers do not end one),
read the inline marks `[word](/phonemes/)` and `[pause s]`, turn words into phonemes from dictionaries
only, flag a word no dictionary knows, and SHALL NOT load or link espeak-ng.
Why: espeak-ng is GPL-3; an unknown word must be visible, never silently mispronounced.

#### Scenario: Splitting, marks and pauses
- **WHEN** "Dr. Smith paid $3.50. Kinetren [Kinetren](/kˈɪnətɹɛn/) is fast… [pause 1.5] Really?" is parsed
- **THEN** three sentences result; the override is used for "Kinetren"; the explicit pause is 1.5 s; the ellipsis and question mark carry their pause kinds
- **TEST** t4310 (`src/libs/kt-speech/tests/text.rs`)

#### Scenario: Unknown words are flagged, no espeak
- **WHEN** a sentence with a made-up word is turned into phonemes, then the word gets a typed pronunciation
- **THEN** the word is flagged before and not after; the dependency tree of the workspace names no espeak crate or library
- **TEST** t4312 (`src/libs/kt-speech/tests/g2p.rs`)

### Requirement: Word times come from the synthesizer, exact in ticks
A take's words SHALL be computed from the synthesizer's per-token durations, one duration frame being
600 samples at 24 kHz, exactly 2250 ticks; the words SHALL tile the take without gaps or overlaps
except the silences the model put between words; a take whose length is not the sum of its durations
SHALL be refused.
Why: the synthesizer knows its own words (F-TXT-012 trick 1); no recognizer for a voice we made.

#### Scenario: Durations become ticks with no rounding
- **WHEN** the test synthesizer speaks a sentence of five words with known durations
- **THEN** every word time is a multiple of 2250 ticks, the last word ends at the take's length, the take's sample count equals the duration sum × 600
- **TEST** t4311 (`src/libs/kt-speech/tests/timing.rs`)

#### Scenario: The real engine, opt-in
- **WHEN** the downloaded Kokoro model is present (`KT_SPEECH_MODEL`) and speaks a fixture sentence
- **THEN** the take is 24 kHz mono, its word count equals the sentence's, word times are increasing and the length rule holds; without the model the test reports a skip by name
- **TEST** t4313 (`src/libs/kt-speech/tests/kokoro.rs`)

### Requirement: Voice words feed the transcript door
The words of a voice event SHALL be given by the same door as a media transcript's, in the event's
material time; a split, trim, move, reverse or speed change SHALL change no stored word; captions
from text SHALL be made from a voice event with no recognizer installed.
Why: one Text panel and one captions path for recorded and spoken sound (subtitles-and-text-editing D1).

#### Scenario: A trimmed and split voice shows its words
- **WHEN** a voice event is split, its right half trimmed by 0.4 s and reversed
- **THEN** each half shows exactly the words of its material window; stored take words are unchanged
- **TEST** t4315 (`src/libs/kt-model/tests/speech.rs`)

#### Scenario: Captions from a voice without recognition
- **WHEN** captions are created from a placed script with no recognizer downloaded
- **THEN** every spoken word appears in one caption in order, with its take time for the highlight
- **TEST** t4329 (`src/libs/kt-model/tests/speech.rs`)

### Requirement: Stored takes are the truth of the voice
A take SHALL be written once as a lossless file beside the project (in the data folder before the first
save, copied beside the project when it is saved); playback, peaks, export and bake SHALL read it and
SHALL NOT synthesize; the 24 kHz mono take SHALL become 48 kHz stereo inside the source by a fixed
upsampler of the engine (the same bytes on one machine, within the audio tolerance across machines); a missing take SHALL be spoken again on this computer at rest and marked so until the
person accepts it, playing silence of the plan's length until it lands; unused takes SHALL be removed only on the person's command.
Why: R.70 — no sound in the project file; the owner relaxed the byte-for-byte rule on 2026-11-30 (`kkt-26.11.30.txt` line 22), so a
missing take is re-made rather than left silent.

#### Scenario: Same bytes on another path, missing take
- **WHEN** a project with spoken sentences is saved, copied with its voice folder to another directory and its voice track rendered in both places; then one take file is removed
- **THEN** both renders are equal byte for byte; with the file removed the sentence is spoken again at rest and the event is marked "spoken again on this computer"
- **TEST** t4333 (`src/apps/kt-app/src/reach_tests.rs`)

### Requirement: Synthesis is local, a downloaded component, one sentence at a time
The engine and its runtime library SHALL be downloaded only on a click, pinned by version, size and
checksum through the download library (`download-library`: one catalogue, one folder, one resolver), and loaded at run time by absolute path; the
binary SHALL NOT link the runtime; synthesis SHALL run on a scheduler lane that pauses while playing
or exporting, SHALL speak only sentences whose take key changed, and SHALL commit the take, the text,
the event lengths by the free-room rule (nothing moves or overlaps by itself) in one undo step.
Why: the owner — the voice inside the program, heavy models on a click; invariant 10's spirit; one
sentence re-spoken (F-TXT-012 trick 2).

#### Scenario: Only the edited sentence is spoken
- **WHEN** one sentence of a ten-sentence script is edited and left, while playing and then on a pause
- **THEN** no synthesis runs while playing; on the pause exactly one sentence is synthesized; the others keep their take files untouched
- **TEST** t4323 (`src/apps/kt-app/src/reach_tests.rs`)

#### Scenario: The component card and its pins
- **WHEN** the voice is asked without the component, a download returns a file of another size, then one with a wrong checksum, then the right one
- **THEN** the card opens instead of a job; the wrong size and wrong checksum are refused before use and leave no partial file; the right one is unpacked atomically; every voice pin passes the distribution check
- **TEST** t4322 (`src/apps/kt-app/src/reach_tests.rs`)

#### Scenario: The runtime is not linked
- **WHEN** the release binaries are checked
- **THEN** no onnxruntime library is a link dependency on Linux nor a PE import on Windows
- **TEST** t4332 (`src/scripts/dist-check.py`)

### Requirement: Two cuts speak one script
Voice events of different cuts of one project SHALL be able to name the same sentences; re-speaking a
sentence SHALL change every cut that names it in one undo step, each cut's event taking its new length into its own free room.
Why: the owner 2026-11-20 — a narrated short and a narrated extended version.

#### Scenario: Short and extended hear the same fix
- **WHEN** the short names sentences 2–3 and the extended 1–6 of one script, and sentence 3 is re-spoken longer
- **THEN** both cuts play the new take; in each, the event grows into its free room and shows any overflow, nothing else moves; one Undo restores both
- **TEST** t4328 (`src/libs/kt-model/tests/speech.rs`)
