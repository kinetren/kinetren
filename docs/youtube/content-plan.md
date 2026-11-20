# The Kinetren YouTube channel — content plan

Owner's requests: [`kkt-26.11.20-channel`](../ktprompts/kkt-26.11.20-channel-index.md). The round
of 2026-11-20 is in [`docs/user-feedback.md`](../user-feedback.md).

## The idea

**Every video on the channel is made entirely inside Kinetren**, from the written script to the
uploaded file. That covers the voice, the captions, the music bed, the titles, the cut, the
loudness and the thumbnail. The channel is the proof that the program works. If a tool the
production needs is missing, it becomes a feature of the program, never an outside service (owner,
twice: "эти самые ролики сделаны в этом же редакторе", "tts должен быть в самой программе сделан").

So every video:
- says so on screen: *Made entirely in Kinetren — voice, captions, edit*;
- ends with a 5-second reveal, "and here is the timeline of this very video": the project open in
  Kinetren, its tracks scrolling past;
- publishes its `.kt` project next to the release. The footage is the free showcase set
  (`src/scripts/fetch-showcase-media.py`, CC BY / public domain, credits in `CREDITS.txt`), so a
  viewer can download it and open exactly what they watched.

## Every video is a pair

The owner: "короткие рилсы ютуба и расширенная версия ролика", both narrated.

| | Short | Extended |
|---|---|---|
| Frame | 9:16, 1080×1920 | 16:9, 1920×1080 or 4K |
| Length | 30–60 s | 3–10 min |
| Narration | built-in voice, one idea | built-in voice, the full walk-through |
| Captions | burned in, word by word | burned in or as a subtitle file |
| Chapters | none | from the markers |
| Purpose | the hook: one "wow" in the first 3 s | the "how": viewers who stayed want to do it |

Both come out of **one project** (`edit-versions`): the Short is cut from the long one's pieces and
framed 9:16 (`frame-format-variants`); the voice sentences are shared. Until the voice exists, a
Short can go out with music and titles only. Its narrated version follows with the same picture.

## Production gates

What a video needs from the program, and where each piece stands on 2026-11-20.

| Need | Change | State |
|---|---|---|
| Cut, titles, plates, shapes, moving backgrounds, transitions, effects, music, ducking under a voice | — | **done** |
| Render settings and presets (H.264/H.265/AV1, VBR, BT.709, AAC 48 kHz, MP4) | — | **done** (presets are named by what they are, not after a platform) |
| Voice from a typed script | `speech-voiceover` | designed, waits for his answers |
| Captions with the current word lit | `subtitles-and-text-editing` | designed, waits for his answers |
| Cutting narration without leaving holes | `ripple-and-trim-modes` | designed, waits for his answers |
| 9:16 from the same edit, Shorts safe areas | `frame-format-variants` | designed, waits for his answers |
| Short and extended version in one project | `edit-versions` | designed, waits for his answers |
| −14 LUFS / −1 dBTP on export | `loudness-target` | designed, waits for his answers |
| Thumbnail: a frame saved as a picture | `save-frame` | designed, waits for his answers |
| Chapters for the extended version | `chapters-from-markers` | designed, waits for his answers |
| Intro, outro and lower third reused across videos | `presets-everywhere` + reels with published parameters | reels done; presets designed |
| Footage of Kinetren's own interface | — | cancelled for now (owner, 20.11) |

Without UI footage, the videos show **results** (the preview's picture, the sound) and the
timeline reveal, not recorded mouse work. Where a step must be seen, the extended version uses a
still screenshot of the program made by `src/scripts/readme-shots.py`, animated with Geometry zoom
and position curves.

## Channel setup

- **Name:** Kinetren.
- **Banner line:** *A free video editor for Linux and Windows. Every video here was made in it.*
- **Description:** what Kinetren is (free to download and use; you own what you make, and the
  licence lets you monetize it); links to kinetren.com, Discord and the releases; "every video on
  this channel, voice and captions included, was made entirely in Kinetren — the project files are
  linked under each video".
- **Playlists:** *Shorts — one feature in a minute*; *Deep dives*; *Start here* (the trailer and
  video 2).
- **Upload settings:** render preset H.264 1080p30 (or 2160p30) with AAC 48 kHz; loudness −14 LUFS
  / −1 dBTP once `loudness-target` exists, until then measured on the render's report; chapters
  from markers; the thumbnail from `save-frame`, with a 9:16 cover for the Short.

## The rules the scripts follow

- **Original scripts and real editing.** YouTube's "inauthentic content" policy (since 2025-07-15)
  refuses to monetize mass-produced, templated, slideshow-like videos. A pair made from one project
  is not that: the Short is its own cut with its own hook.
- **A stock synthetic voice needs no "altered or synthetic content" label.** The label is for
  realistic content that makes a real person say what they did not. Never clone a real person's
  voice.
- **Credit the footage** in every description (from `CREDITS.txt`).
- **The first 3 seconds** show the result, never a logo.
- **The narrator** speaks plainly and short: one idea per sentence. Sentences are the voice's
  units: one edited sentence re-synthesizes alone.

## The first ten pairs

Order: what the program can already do comes first. The voice is added as soon as
`speech-voiceover` lands; until then the Shorts of pairs 1–6 can go out with music and titles.

### 1. "Not a filter — a tape deck" (VHS Tape)

- **Hook (0–3 s):** a clean drone shot of Lake Bled; a head on the drawn drum is clicked to
  "clogged"; the picture tears and the sound crackles in the same field.
- **Short script:** "Most VHS effects paint lines on your video. This one records it to tape. FM
  luma, colour-under chroma, heads on a spinning drum. Clog a head, and the picture drops out — and
  the Hi-Fi sound crackles in the very same fields. Made entirely in Kinetren. Free."
- **Extended:**
  - SP vs LP vs EP: why LP smears colour;
  - tracking and the TBC;
  - one deck or two (a dub);
  - dirty, clogged and chipped heads, heard and seen together;
  - the linear audio track with hiss and flutter;
  - VHS on a whole track (a track's sound half);
  - the timeline reveal.
- **Footage:** 04 Lake Bled, 05 Charlotte By Night; music 81 Far Away.
- **Thumbnail:** a split frame, clean on the left and the torn tape on the right; the words "REAL
  TAPE".

### 2. "Type a script — get a voice-over" (built-in voice, after `speech-voiceover`)

- **Hook:** a sentence is typed; the voice speaks it over the picture at once, captions lighting
  word by word.
- **Short script:** "This narration was never recorded. I typed it — inside my video editor. Change
  a word, and only that sentence is spoken again. The captions come from the same voice, so they
  never drift. Offline, free, and the voice is yours to monetize. Kinetren."
- **Extended:**
  - the voice download card (once, pinned);
  - choosing a voice, speed and pitch;
  - pauses from punctuation;
  - fixing a pronunciation inline;
  - editing one sentence;
  - captions from the voice;
  - ducking the music under it;
  - "Bake voice to file";
  - the timeline reveal: this whole video's narration is that one event.
- **Footage:** 02 Spring, 03 Coffee Run; music 80 Driving to the Night.
- **Thumbnail:** a text cursor and a waveform growing out of it.

### 3. "A real datamosh" (Datamosh)

- **Hook:** a cut from a night city to a hillside; the hillside melts into the city's motion, and
  the sound smears with it.
- **Short script:** "That smear is not painted. Kinetren runs a real video codec over the clip and
  drops the keyframe. The motion of the next shot drags the old picture — and because the sound
  rides in the same stream, it breaks at the same moment. Reset it on the beat with one key."
- **Extended:**
  - keyframes, P-frames and motion vectors explained by showing them;
  - dropped keyframes;
  - borrowed motion;
  - Reset keys on the beat;
  - "Sharp" at a small codec size;
  - Datamosh on a whole track;
  - the sound half;
  - the timeline reveal.
- **Footage:** 05 Charlotte By Night → 04 Lake Bled; 01 Charge.

### 4. "Film it again with a phone at night" (Camera ISP)

- **Hook:** a clean shot turns into a noisy phone-at-night frame, with the phone's AGC breathing in
  the sound.
- **Short script:** "Want footage that looks like a phone shot it at night? Kinetren turns your
  frame back into a scene and films it again: lens, sensor mosaic, real noise, the phone's
  processor. And the sound goes through the phone's microphone too. Every stage can be switched off
  or set wrong."
- **Extended:**
  - the chain from lens to YUV;
  - View after any stage;
  - the device looks (phone, webcam, security camera);
  - the microphone half (AGC, noise suppressor, AAC, G.711);
  - setting a block wrong on purpose;
  - the timeline reveal.

### 5. "Masks in one minute" (Masks)

- **Hook:** a Pen mask drawn on the preview; a Duotone colours only the skyline inside it.
- **Short script:** "Draw on the preview — rectangle, ellipse or pen. Feather it, invert it,
  combine masks. A mask can cut the picture, limit one effect, or cut a whole track. And its shape
  can move over time."
- **Extended:**
  - the mask kinds;
  - feather and expansion;
  - add / subtract / intersect / difference;
  - a mask limiting one effect (a blur on a face);
  - a track mask;
  - keying the shape;
  - the timeline reveal.

### 6. "A whole intro with no footage" (moving backgrounds, plates, shapes, countdown)

- **Hook:** a plasma background, an arrow sliding in, a lower-third plate with an accent stripe, a
  progress bar filling, a countdown "Starts in 0:05".
- **Short script:** "No footage, no plugins. Moving backgrounds that animate by themselves. Plates,
  arrows and a progress bar. A countdown that is a real title. Save it as a reel and reuse it in
  every video — change the text per video."
- **Extended:**
  - the four moving backgrounds;
  - shapes and plates with the eyedropper;
  - the Reveal curve;
  - timecode, stopwatch and countdown titles with `{}`;
  - collapsing everything into a reel;
  - publishing its text as a parameter;
  - the second copy with other words;
  - the timeline reveal (this channel's own intro reel).

### 7. "One edit — a YouTube video and a Short" (after `frame-format-variants` + `edit-versions`)

- **Hook:** the same project switches between 16:9 and 9:16; the Short plays beside the long one.
- **Short script:** "This Short and its full video are one project. The Short is its own cut, but
  it shares the voice, the titles and the footage. Render both with one press. Made in Kinetren."
- **Extended:**
  - the two versions;
  - framing per format;
  - Shorts safe areas;
  - what an edit in the long version does to the Short;
  - render all;
  - chapters only on the long one;
  - the timeline reveal of both.

### 8. "Captions that follow the voice" (after `subtitles-and-text-editing`)

- **Hook:** the word under the playhead lights; a search jumps through the hits; deleting words
  cuts the video.
- **Short script:** "Captions here are not typed by hand. The words come with their times, the
  current word lights up, and deleting a word in the text cuts it out of the video. Export SRT, or
  burn them in."
- **Extended:**
  - the Text panel;
  - captions from the built-in voice vs from a recorded one (the downloaded recognizer);
  - styling and per-word highlight;
  - SRT/VTT;
  - pauses and fillers as markers;
  - the timeline reveal.

### 9. "Slowed + Reverb, picture included" (Slowed+Reverb, transitions)

- **Hook:** a track glides from 1.0 to 0.66 speed, the picture slowing with it, drowned in reverb.
- **Short script:** "Slowed and reverb — for the picture too. Draw the speed curve and the music
  and the video slow together. Every parameter has a curve."
- **Extended:**
  - the rate and mix curves;
  - the picture following;
  - pitch choices;
  - 33 transitions on the beat;
  - the timeline reveal.

### 10. "Ready for upload" (after `loudness-target`, `save-frame`, `chapters-from-markers`)

- **Hook:** the render report reads "−14.0 LUFS · −1.0 dBTP — on target".
- **Short script:** "Loudness on target, chapters from your markers, a thumbnail from any frame.
  Everything this video needed to be uploaded came from the same editor."
- **Extended:**
  - choosing the loudness target and what normalization does;
  - markers to chapters and copying the chapter list into the description;
  - saving a frame for the thumbnail and the 9:16 cover;
  - render presets;
  - the timeline reveal.

### The trailer (after pairs 1–2): "Made in one free program"

A 60–90 s cut from the pairs above, narrated by the built-in voice: "Everything you are watching —
this voice, these captions, every cut and effect — was made in one free video editor." The end
card links the project file.

## Cadence

- One pair a week: the Short on Tuesday, the extended version on Friday.
- The same Shorts go to Instagram Reels and TikTok.
- After each video, every friction met while making it becomes a row of the next round in
  `docs/user-feedback.md`. The channel is also the program's field test.

## What is measured

- Retention at 0:03 (Shorts) and at 0:30 (extended).
- The click-through rate of the thumbnail.
- Joins to Discord.
- Downloads of the published project files.
