# Kinetren — new feature-request prompts (draft, 2026-12-25)

Written on the owner's word of 25.12.2026 (з8): «По мимо того что я перечислил в фич-запросах — нужно составить
новые промпты фич-запросов из kt-prompts, из уже проиндексированных чужих фич docs/features, а также из
интернета — чем монтажеры живут.» The successor of [`kkt-26.11.01-candidates.md`](../ktprompts/kkt-26.11.01-candidates.md)
(same shape: the request in the person's words, the source, what covers it, why it is worth his word).

**Not repeated here.** The owner's claims з1–з8 of 25.12 — wand rework, masks, the property system, multicam,
the tracker, memory, and з8 itself (this document). The in-flight and designed changes of
[`docs/build-queue.md`](../build-queue.md). The cards that already exist — where a card covers a gap, the card is
named in the mapping below, not re-drafted. The FX catch-up is `F-FX-007`'s waves W1–W7 and is not re-listed.

**Where this came from.** (a) kt-prompts: the `*-index.md` registries (open rows of `v26.10`, `kkt-26.11.*`,
`kkt-26.12.*`) and [`docs/future-items.md`](../future-items.md) F1–F28. (b) The indexed foreign features:
the summary table of [`docs/features/README.md`](README.md) (257 cards) and `_editors.md`'s version lines.
(c) The web (searched 25–26.12.2026): Resolve 20 (2025) and 21 (06.2026) what's new, Adobe Premiere 26.x
(01.2026–), Final Cut Pro 11.2/11.3 (2025) and 12 (28.01.2026), VEGAS Pro 2026/2027 (Boris FX), CapCut desktop
2026, and the forums (digitalfaq, videohelp, Adobe Community, KVR) — links at the foot.

---

## The ranking

Value first (what a person gets), then the ground (how much of the engine already stands under it), then the
owner's tastes — flows and convenience, no feature-throwing, no AI where a physical or measured answer exists.

| № | Prompt (one line) | Draft card | Source | Ground | Cost | Wave |
|---|---|---|---|---|---|---|
| 1 | Чересстрочные сурсы: поля при декоде, не гребёнка | F-MED-012 | forums (VHS/DVD captures); no card | DECODE, sidecar | S–M | now; one decoder change |
| 2 | Запись войсовера прямо в таймлайн | F-AUD-015 | Resolve 20's voice-over tool; batch 26.11.01 №4 | NEW cpal input, bounded | M | after a free seat; own area |
| 3 | «Что здесь играет и рисуется» — инспектор точки | F-UI-013 | our own `kt-cli probe` (R.43) has no UI door | PROBE exists whole | S | any seat; kt-app only |
| 4 | Подгон цвета кадра по образцу | F-CLR-010 | FCP 12 Match Color (01.2026), Resolve | COLOR-FX (wheels/curves in flight) | M | after color-wheels/color-curves merge |
| 5 | Разделить музыку на голос/бас/драмы/остальное | F-AUD-016 | CapCut in-editor; Vegas users exit to UVR/MVSEP | offline-analysis pass; model by `download-library` | L | after `download-library` 2+4 |
| 6 | Выбор устройства вывода звука | F-AUD-017 | Windows device switching pain; no card | cpal enumeration exists | S | any seat; small |
| 7 | Экспорт без картинки: WAV/FLAC/MP3 (+ GIF-петля, PNG-серия) | F-EXP-013 | no card; containers verified absent | EXPORT whole (mix, muxer) | S | any seat; cheapest |
| 8 | Собрать ленту из выделенного в бине | F-TL-018 | quick-assembly flows; no card | MODEL ops + bin exist | S | any seat |
| 9 | Занятые куски сурса — полосы на карточке бина | F-MED-013 | FCP used-range marks; no card | model + sidecar (read-only) | S–M | beside F-MED-001 |
| 10 | Штатная библиотека звуков и фактур — по клику | F-PRJ-007 | CapCut's library is its moat | `download-library` (designed) | M + content | his decision on content first |

---

## The drafts

### 1. Чересстрочные сурсы — F-MED-012 (media/sources)

**The person's words.** «Оцифровки VHS и DVD в программе идут в гребёнку на каждом движении — поля никто не
раскладывает. Хочу: при декоде программа видит чересстрочность и порядок полей, показывает его у сурса, и по
умолчанию честно раскладывает поля (или блендит — переключатель на сурсе: поля / бленд / оставить как есть).
Превью и рендер всегда из целых кадров; порядок полей сурса помню в индексе, руками можно перебить.»

**Why.** Every digitized tape and DVD rips shows combing on a progressive monitor the whole session; the fix
today lives in external transcoders. The owner's own domain: he simulates the tape, he digitizes real ones.
**Covered.** No card; verified absent: `src/libs/kt-ffmpeg/src/` has no deinterlace filter, `export`'s design
line 419 names interlacing among what the export does NOT do, `F-EXP-006`'s note says the composite is
progressive. **Ground.** DECODE area: one decode-side filter after the decoder, the field flag into the sidecar
media table (invariant 5's offline path is not touched; invariant 11 holds — the filter is part of the key).
**Wave.** Now: one bounded decoder change, no format change, the tests in `media-index`. Cost S–M.

### 2. Запись войсовера прямо в таймлайн — F-AUD-015 (audio/, a recording subcategory at note time)

**The person's words.** «Хочу писать голос прямо в проект: выбрал вход, вижу уровень на тех же метрах, пишу в
плейхед или в петлю (punch-in по региону), каждый проход — свой дубль рядом с дорожкой, плохие снёс, лучший
оставил. Без внешнего рекордера и подгона файлов по волне.»

**Why.** Narration, tutorials and voice replacement are recorded INTO the edit; the round trip through another
program loses the moment. The batch of 26.11.01 proposed it (№4) and it is still unclaimed and uncarded; since
then Resolve 20 shipped a dedicated voice-over tool (record + monitor), the market now expects it.
**Covered.** No card; no input stream in the code — cpal today opens only the output.
**Ground.** New but bounded: one input stream (cpal input is the same crate the output uses), the takes as
ordinary audio events + files beside the project, the meters already exist. Invariants 6 and 12 keep: the input
runs in its own thread, never in the callback; at rest it costs nothing.
**Wave.** After a free seat; its own area (AUDIO + a small kt-app surface), nothing of the two current seats
touches it. Cost M.

### 3. Инспектор точки: что здесь играет и рисуется — F-UI-013 (ui/viewer)

**The person's words.** «Когда в точке звучит или видно "не то" — сейчас я иду в консоль за `kt-cli probe`.
Хочу это же в окне: под плейхедом список, что в этом кадре реально играет и рисуется — событие, сурс, эффект,
почему оно взято (перекрыто/заглушено/морф), кликом прыгаю к виновнику. Как статус-строка, но по точке.»

**Why.** The engine already answers the whole question — `kt-cli probe` (R.43: effective events after morpher
layers, the prefetch order, the build cost) — but a person in the GUI has no door to it. This is the owner's
own complaint class («звук тут из другого события») and his taste: no new engine, one surface over the truth.
**Covered.** No card; the status line says what IS under the cursor of a widget, not what plays at a tick.
**Ground.** Whole: the probe's logic lives in kt-engine/kt-cli; the UI lists its output for the playhead's
tick. Invariant 12: read-only, repaint only with the playhead moving.
**Wave.** Any free seat; kt-app only. Cost S.

### 4. Подгон цвета кадра по образцу — F-CLR-010 (color/grading)

**The person's words.** «Снял одним телефоном в двух комнатах — цвет между кадрами скачет. Выделил кадр-образец,
потом остальные события — "подогнать по образцу": программа сама снимает разницу в колёса/кривые и пишет её
обычной коррекцией, которую я дальше правлю руками.»

**Why.** Mixed cameras and mixed rooms are the everyday colour problem; every core editor answers it (FCP 12's
Match Color of January 2026, Resolve's Color Match on the Primaries, Premiere's auto-match). The assist must
land as ORDINARY editable correction, not a black box — the owner's rule on algorithms: they set, he corrects
(the loudness decisions of kkt-26.12.09 K4).
**Covered.** No card (the colour branch stops at F-CLR-009); wheels and curves are in flight
(`color-wheels`, `color-curves`) — this rides on them.
**Ground.** The measurement is a histogram/statistics pass per event (the offline-analysis pass of the first
wave's conclusion), the result written as the wheels'/curves' own parameters. Invariant 11 holds: the match is
deterministic arithmetic, no model.
**Wave.** After `color-wheels`/`color-curves` merge — their parameters are what the match writes. Cost M.

### 5. Разделить музыку на голос/бас/драмы/остальное — F-AUD-016 (audio/processing)

**The person's words.** «Для переработки нужен чужой трек без голоса — или голос без музыки. Сейчас ухожу на
сайты-разделители и тяну файлы обратно. Хочу в программе: правый клик по музыке — "разделить" — четыре события
(голос, бас, драмы, остальное), каждое правится и глушится отдельно. Модель качается по клику, как сам FFmpeg;
разделение считается в фоне, плейбек не ждёт.»

**Why.** CapCut keeps its crowd partly by doing this in-editor; Vegas has nothing native and its users exit to
UVR/MVSEP and reimport (the forums' standard advice). ACID Pro ships "Stem Maker"; iZotope RX sells "Music 4
Stems". The owner already accepted a downloaded model for whisper (`v26.10` N4) — the same door, one model more.
**Covered.** No card.
**Ground.** The offline-analysis pass writes four audio events linked to the source (the sidecar is where the
first wave said all background passes live); determinism: the model's inference on CPU is fixed for a stored
model version, the version rides the sidecar row (invariant 11's "stored reference" form); `download-library`
carries the model by click.
**Wave.** After `download-library` stages 2+4 (the door must exist). Cost L.

### 6. Выбор устройства вывода звука — F-AUD-017 (resilience/environment)

**The person's words.** «Windows сам перескакивает на HDMI или наушники — программа молча играет в другое
место, и я думаю, что звук пропал. Хочу выбор устройства вывода в настройках и метку в панели, куда сейчас
играет; если устройство пропало — сказать и перейти на то, что есть.»

**Why.** The most mundane Windows audio pain; every editor has a device picker (Vegas/Premiere/Resolve all do).
The program today opens cpal's default device silently (`transport` opens the output on the first Play).
**Covered.** No card; `F-RES-006` is about drivers' presence, not the choice.
**Ground.** cpal enumerates hosts and devices already; the choice is one setting read when the output thread
opens the device (invariant 6's own thread) plus one line in the performance panel. A missing device already
has the silence-not-stop path.
**Wave.** Any free seat; TRANSPORT's edge only. Cost S.

### 7. Экспорт без картинки: WAV/FLAC/MP3 — и петля GIF, серия PNG тем же окном — F-EXP-013 (export/presets)

**The person's words.** «Часто нужен только звук: черновик микса послушать в дороге, отдать звук переводчику
или монтажёру-звукачу. Хочу в рендере "без картинки": WAV/FLAC/MP3. И рядом — петля GIF для веба и серия PNG
кадрами, тем же окном и пресетами.»

**Why.** The mix exists as a first-class thing (invariant 2's final mix; the loudness report measures it), but
it cannot leave without a picture. GIF loops and frame sequences are the small forms people keep another
program open for. All three are the same door: one more branch of the muxer's format row.
**Covered.** No card; verified: `Container` is Mp4/Mov/Mkv/Webm only, `VideoCodec` has no "none", no GIF
encoder in `kt-ffmpeg` (`src/libs/kt-ffmpeg/src/format.rs`). `F-EXP-006` (done) froze the current forms — this
extends them by his word.
**Ground.** EXPORT whole: the audio path and the encoder cascade exist; audio-only drops the video stream; the
loudness report applies unchanged.
**Wave.** Any free seat; the cheapest row of this list. Cost S.

### 8. Собрать ленту из выделенного в бине — F-TL-018 (timeline/assembly)

**The person's words.** «Лента разбита на части — "часть 1", "часть 2"… — или отснятое лежит по порядку имён.
Выделяю в бине в нужном порядке — "собрать ленту": куски ложатся подряд на трек в этом порядке, дальше режу
обычно. По кнопке — и не таскать каждый файл руками.»

**Why.** The first minute of any assembly edit is exactly this gesture; CapCut and the slideshow flows of every
editor answer it, Vegas answers it with multi-select drag (which loses order on small screens). Kinetren has
the bin, the drag-from-moment, the order of a multi-drop — but no "lay the selection as a tape" command.
**Covered.** No card (`F-TL-004`/`F-TL-011` are about nests, not assembly).
**Ground.** MODEL ops only: one command builds `Move`-sized events in sequence; the bin's sort order and
multi-select exist (the bin cards are merged into groups and selected already). Undo is one step.
**Wave.** Any free seat; a small branch beside TIMELINE-UI work that does not write `ops.rs` the same day.
Cost S.

### 9. Занятые куски сурса — полосы на карточке бина — F-MED-013 (media/organization)

**The person's words.** «Не хочу взять один и тот же момент дважды и не помню, что уже взял. На карточке сурса
в бине пусть видны полосы занятых кусков: где сурс уже лежит на таймлайне. Навёл — видишь, в какие события;
клик — прыжок туда.»

**Why.** FCP marks used ranges on bin clips; for anyone cutting interviews or long tapes this is the map of
what is spent. Today the answer lives only in a person's memory or a `kt-cli probe`.
**Covered.** No card; `F-MED-008`/`F-MED-009` (done) connect a bin card to ONE moment — this shows ALL
moments.
**Ground.** Read-only over existing truth: the model already knows every event's source and `source_in`/len;
the sidecar caches the computed ranges per media id, invalidated by the project revision (the caches-allowed
rule: keyed by what determines the result). No engine work at all.
**Wave.** Beside `F-MED-001`'s bin work (same surface, different data). Cost S–M.

### 10. Штатная библиотека звуков и фактур — по клику — F-PRJ-007 (project/structure, next to F-PRJ-004)

**The person's words.** «В CapCut люди живут библиотекой: звуки, переходы, фактуры — взял и положил. Хочу свою:
бесплатные звуки и фактуры качаются по клику в общий склад (как сам FFmpeg качается), лежат в бине с поиском.
Что класть в склад — решаю сам; программа даёт только дверь и полку.»

**Why.** The library is CapCut's moat and FCP ships a large SFX set for the same reason. Kinetren's door is
already designed — `download-library` (his F24: «всё что качается — в виде библиотеки») — but the CONTENT
decision (what a free, licensable set holds) is not made anywhere, and it is his word to give.
**Covered.** The DOOR is carded (`download-library`, designed; `F-PRJ-004` user storage) — this prompt asks
only about the content and the bin surface.
**Ground.** `download-library` stages 1–4 stand under it; the bin renders any folder of media already.
**Wave.** His decision on content first; then it rides `download-library`'s stages. Cost M + the content work.

---

## The market's 2025–2026 currents, mapped to cards we already have

What the foreign editors shipped or what their users praise and miss — and the card (or the claimed work)
that answers it. Nothing here needs a new prompt.

| The current | Who shipped it | Our card / change |
|---|---|---|
| Beat detection and cutting video to music | Resolve 20 (AI Beat Detector, Music Editor), FCP 12 (⌥B beat marks) | `edit-analysis` (designed: beats, find moments); F-FX-007's W4 |
| Transcript search and captions from speech | FCP 12 (Transcript Search, Generate Captions), Resolve 20 (AI subtitles), Premiere | `subtitles-and-text-editing` (designed, ★14); whisper = `v26.10` N4 |
| Content search in the bins ("find the shot where…") | Resolve 21 IntelliSearch, FCP 12 Visual Search, Premiere Media Intelligence | `edit-analysis` stage B (faces) + F-MED-001 |
| Voice isolation / speech cleanup | FCP 11.2+ (Voice Isolation), Premiere Enhance Speech, Resolve AI Dialogue Manager | F-AUD-003 (candidate; the offline-analysis pilot) |
| Auto-reframe to vertical | Premiere (matured), CapCut, FCP auto-crop | `frame-format-variants` (designed, A17) |
| AI masking, rotoscoping, object masks | Premiere 26 Object Masks, FCP 12, VEGAS 2027 | **claimed** (з of 25.12: masks, tracker; `point-tracker`, `pro-keyer` designed) |
| Auto multicam by who speaks | Resolve 20 SmartSwitch | **claimed** (`multicam` designed, ★) |
| Colour management and HDR lines | VEGAS 2027's new system, Premiere, Resolve | F-CLR-008 (researched), `hdr-sources-to-sdr` (in flight) |
| Adjustment layers as an everyday tool | CapCut 2026 tutorials lead with them | the morpher cards F-MPH-001…008; F-MPH-007 is the deliberate divergence |
| Keyframe graph over the timeline | Resolve 20's curve view and drawer | F-AUT-003 (researched), F-AUT-001 (candidate) |
| Overview/dual timeline and ruler | CapCut 2026 (dual timelines), Resolve Cut page | F-TL-009 (candidate) |
| Scopes in a prosumer editor | CapCut 2026 added an "oscilloscope" | F-CLR-005 (candidate; `scopes` in flight) |
| Foreign effect packs as the funnel | VEGAS 2026 ships Continuum; Premiere 26.2 adds Film Impact sets | F-EXT-001/F-EXT-003 (hosts, accepted), `wasm-plugin-host` before `openfx-host` |
| Render reuse and faster renders | VEGAS 2027 "faster renders" | `cached-final-render` (in flight), F-EXP-008 done |
| Generative/AI footage (EditPilot, Dreamina, generative extend) | CapCut 2.0, Premiere | rejected domain: F-FX-007's AI row (invariant 11's CPU reference and byte-for-byte sound) |
| Photo stills as a first-class page | Resolve 21 Photo page | F-MED-003 (in progress: images, sequences, alpha) |
| VFR phone/screen recordings drifting | the forums' eternal advice: HandBrake to CFR | F-SPD-005 (researched: frame conform; VFR is its main special case) |
| Interlaced VHS/DVD captures in combing | digitalfaq/videohelp threads (the sources of draft 1) | **no card — draft 1 above** |
| Half-speed review, shuttle keys | FCP 11.3 (Play Half Speed Forward) | F-TL-003 (candidate: JKL, dynamic trim) |
| Silence and filler removal | CapCut, Premiere text-based editing | `pause-detection` (designed, N4) + subtitles' text cutting |
| Save-state backups on every save | Kdenlive 26.08 (the reference of `_editors.md`) | F-RES-001 done (autosave and versions) |
| Burn-in timecode for review copies | Premiere, Frame.io flows | F-COL-025 (candidate), batch 26.11.01 №20 |

## Still open from the batch of 26.11.01 — no card, no claim, unchanged

Two drafted requests of the previous batch never got a card and were not claimed; they stay open as written
there (the texts are not repeated):

- **№2 — Source monitor and three-point editing** (In/Out in a source view, insert/overwrite at the playhead,
  match frame, replace with a take of the same length). Still nothing in the model for a source view's edit.
- **№17 — Render in place** (bake a heavy part to a file beside the project and swap it, with a way back).
  `cached-final-render` (in flight) is adjacent but transparent — the explicit person's bake is still uncarded.

The batch's other rows are now covered: №1 ripple done (`ripple-and-trim-modes`), №3 scene cuts →
`edit-analysis`, №5 → F-AUD-003, №6 → `program-loudness-levels` (in flight), №7 → F-MED-006/F-AUD-006,
№8 → `scopes` (in flight), №9 → `color-wheels`/`color-curves` (in flight), №10 → `hdr-sources-to-sdr`,
№11 → F-MSK-006, №12 → F-SPD-003 + future F5, №13 → F-MSK-003, №14 → `subtitles-and-text-editing`,
№15 → `frame-format-variants`, №16 → F-EXP-002, №18 → F-MED-002, №19 → F-MED-005, №20 → F-COL-025/026.

## Sources (the web, read 25–26.12.2026)

- Blackmagic, Resolve what's new (20 and 21): https://www.blackmagicdesign.com/products/davinciresolve/whatsnew
  and the New Features Guide https://documents.blackmagicdesign.com/SupportNotes/DaVinci_Resolve_20_New_Features_Guide.pdf
- Premiere 26.x what's new and release notes: https://helpx.adobe.com/premiere/desktop/whats-new/whats-new.html ,
  https://helpx.adobe.com/premiere/desktop/whats-new/release-notes.html ; 26.0 overview:
  https://www.newsshooter.com/2026/01/20/whats-new-in-adobe-premiere-pro-26-0
- Final Cut Pro 12 (January 2026) — Match Color, Transcript Search, Visual Search, Beat Detection: Apple's
  release notes at https://support.apple.com/en-us/102825 (read by the search's summary; the anchor not opened
  directly), Larry Jordan/Ripple Training coverage by the same search
- VEGAS Pro 2026/2027 under Boris FX (color management, AI masking, auto-captions, Continuum pack):
  https://borisfx.com/news/vegas-pro-2027-more-creativity-less-effort-2
- CapCut desktop 2026 (2.0, EditPilot; August 2026: dual timelines, ruler, "oscilloscope"):
  https://www.capcut.com/tools/desktop-video-editor
- Interlaced captures' combing (the person's pain of draft 1):
  https://www.digitalfaq.com/forum/video-restore/6380-deinterlacing-combing-vhs.html ,
  https://forum.videohelp.com/threads/381452-Interlacing-issue-and-restoration-on-VHS-capture ,
  https://community.adobe.com/questions-729/interlace-artifacts-in-a-vhs-capture-1405323
- Stems: nothing native in Vegas — its users exit to UVR/MVSEP (r/mashups threads by the search); MAGIX put
  "Stem Maker 2" into ACID Pro 10, not Vegas: https://www.kvraudio.com/news/magix-releases-acid-pro-10---stem-maker-2-audio-source-separation-tool-acid-morph-pads-and-melodyne-essential-47854
- Reddit quote hunts of 25–26.12 returned rate-limit errors twice; where a live quote is therefore missing, the
  claim above rests on the search's summary and says so. NO QUOTES marks are owed in the notes themselves when
  a card opens.
