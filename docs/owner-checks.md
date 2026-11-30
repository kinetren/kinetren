# What the owner is asked to check

The orchestrator's requests to the owner, in one place (owner, 2026-11-20: "свои просьбы запиши в
отдельный список того что мне надо проверять и для себя там же пиши связи чтобы помнить куда пойти
и что чинить по моим замечаниям").

Each row has two parts:
- **Check** — what to do and on which release. It is written for him.
- **Where to go** — the orchestrator's own links: the claim, the found-defects row, the change, and
  the executor. When his answer arrives, the work starts from there.

When his answer or trace arrives:
1. Register it (`docs/ktprompts/`, `docs/user-feedback.md`).
2. Move the row to "Answered" with a pointer to where it went.

Rows nobody has answered stay open across releases. A newer release replaces the release named in
a row; it does not close the row.

## Open

| # | Since | Check (for him) | Where to go (for the orchestrator) |
|---|---|---|---|
| C1 | 2026-11-19, kt26.11.30-30d5a54c | **problem_region loop.** On the new release: set the region, press Loop and Play on `problem_region` for about 20 laps, then Вид › Диагностика… › «Открыть папку трассы» and send that folder. Is it complete earlier than lap ~15? Do the processor and the card work? | kkt-26.11.18 T2 → ahead-kept (t2930–t2932); `kt-cli trace loop`; found-defects 741, 776; executor mosh-sharp (prerender/hw) |
| C2 | 2026-11-19, kt26.11.30-30d5a54c | **Simple region render speed.** Файл › Рендер… with a region set; render it and send the trace folder (Диагностика › «Открыть папку трассы»). Is it still ~1× real time? | kkt-26.11.18 T3 → export-readback (t2960–t2962); found-defects 740, 741 (VAAPI surface handoff unmeasured on his card); `kt-cli trace … export` |
| C3 | 2026-11-19, kt26.11.30-30d5a54c | **Close while catching up.** Close the program while the bars are still filling. If it ever hangs again, send the trace folder of that run (Вид › Диагностика… › «Открыть папку трассы» on the next start); the orchestrator's `kt-cli trace … shutdown` names the wait. | kkt-26.11.18 T1 → close-while-busy (t2950–t2953, live `close_busy`); found-defects 751, 791 |
| C4 | 2026-11-19, kt26.11.30-30d5a54c | **Datamosh Sharp.** Add Datamosh, «Высота кодирования» 144, «Резко: картинка в разрешении проекта» on (it is on for a new one): is the break kept and the picture sharp at the project's size? | kkt-26.11.18b U1, U2 → mosh-sharp (t2970–t2975, live `datamosh_sharp`); F-FX-015; found-defects 761, 767, 768 |
| C5 | 2026-11-19, kt26.11.30-30d5a54c | **Disk prerender.** The disk beside the preview quality must not stand at «Выкл». Play a heavy range, wait until its bars are bright, close and start the program, play it again: does it come back without recomputing? Is the hardware encoder found? Point at the «Кадры на диске» line of Вид › Диагностика…: the hint names the encoder; what reads the segments (the device's decoder) is in the trace folder. | kkt-26.11.18b U4 → render-cache-disk; found-defects 770, 773–776; executor mosh-sharp (hw decode, branch `hw-segment-decode`) |
| C6 | 2026-11-19, kt26.11.30-30d5a54c | **Effects graph.** In an event's effects window and a morpher's window (double-click it): does the graph look and work the way he wanted, with branches too? Are the sliders in the nodes and Camera ISP compact? Does it fit without scrolling? | kkt-26.11.18b U3, U7, U8 → change `fx-graph` (design F-UI-008); executor fx-graph |
| C7 | 2026-11-19, kt26.11.30-30d5a54c | **Small features.** Check these: scrubbing a bin card under the mouse and dragging it to the timeline; with a region set, «Вырезать интерьер региона» (C) and Ctrl+C; a marker's note (right-click the marker, «Заметка…»); the galleries of effects and transitions; curve keys (Shift+click adds to the selection); the eyedropper beside every colour; the centre of an effect dragged on the preview (the effect's window open). | kkt-26.11.18b U6, U9; v26.10 A1, MW1 → executor features-slow |
| C8 | 2026-11-20, kt26.11.30-30d5a54c | **Shapes generators.** In the generator gallery, group «Фигуры»: Многоугольник, Звезда, Стрелка, Рамка, Плашка нижней трети, Полоса прогресса: does each look right over footage (outside the shape it is transparent)? | F-TXT-009 → gen-shapes (t3709–t3710, live `gen_shapes`); executor features-slow |
| C9 | 2026-11-20 | **Ripple across an edit point** (his answer: "запиши на будущее чтобы я проверил"). When ripple editing ships: delete a piece on track 1 while a music bed on track 3 spans the cut — the program refuses, highlights the bed and says "split it or ripple affected tracks only". Does it read right? | kkt-26.11.20 A9 → change `ripple-and-trim-modes` Q1 a |
| C10 | 2026-11-20 | **D3D11VA on a real Windows card.** Under wine the Windows path compiles and refuses with its reason; a real card is needed to prove the hardware decode. If he runs the Windows zip on a real card: send the trace folder (Вид › Диагностика… › «Открыть папку трассы»); it names the decoder of the disk cache's segments, D3D11VA expected. | found-defects 775 → branch `d3d11va-segment-decode` (merged); executor fx-graph |
| C11 | 2026-11-22 | **Render through dma-buf on his card** (when A13 lands). In Файл › Рендер… choose «h264_vaapi» in the video codec list (not Auto), render a region and send the trace folder (no environment variable is needed, that one is for the tests). The render window's log («Открыть журнал») and the trace say how many frames were handed to the encoder on the card, or why not. Look at the result: torn blocks or old frames inside new ones would be the one defect the program cannot see itself. There is no VAAPI device on the build machine, only a fake driver. | kkt-26.11.20 A13 → change `export-into-surface` D12; executor mosh-sharp |
| C12 | 2026-11-24, kt26.11.30-30d5a54c | **What the sound-reactive generators hear.** Waveform, Spectrum and Level rings read the FILE on the chosen audio track, not the track after its volume, effects and fades: a fade-out leaves the spectrum moving. Is that what he wants, or should the picture follow the sound as it is heard? (Following it makes a render compute its sound first.) | F-TXT-011 → archive `2026-11-21-gen-audio-reactive` design D1 (the orchestrator chose the file; its "Q55" was never put to him, Q55 in chat was the persistent cache) |
| C13 | 2026-11-25, when `hdr-sources-to-sdr` 1–4 lands | **HDR clip from a phone beside an ordinary one.** Put an HDR phone clip next to an SDR one of the same scene: on the preview and in a render: is white as bright as it should be, are the highlights kept, does skin keep its colour? | change `hdr-sources-to-sdr` (spec-engine, 365afcf0) |
| C14 | 2026-11-25, kt26.11.30-30d5a54c | **The persistent cache on his card.** The disk icon beside the preview quality, «Как в превью» (its sizes and folders are in Настройки программы… › Постоянный кэш): do heavy 4K files get a copy by themselves at rest (the card of the bin shows the mark), does play get smoother after it, does the processor load bother him? Measured only on a software renderer with libx264 copies. Send the trace folder. | kkt-26.11.22 D1, A10, B1 → archived `persistent-cache`; executor mosh-sharp |
| C15 | 2026-11-25, when `openfx-host` lands | **Your own commercial OpenFX plugins, and the frame without a copy on your card.** Which OFX plugins do you have or use (Sapphire, Boris FX, Neat Video, RE:Vision, Magic Bullet, a free one)? Install them where their installer puts them and start the program: is each one in the gallery under its own name, does its panel show its parameters, does its licence window open, does Undo and an export with it work? The machine we build on has the free test plugins only. For each, the log's line says how its frames travel: "on the card" (the plugin and the program share one memory) or "through system memory" with the reason. Play a 4K event with one of them and send the trace folder: whether the shared memory works on your driver can be seen nowhere else. | change `openfx-host` (D4, D10), kkt-26.11.20b D4; spec-engine |
| C16 | 2026-11-25, when `hdr-sources-to-sdr` 5 lands | **An HDR display.** Do you have one, and what drives it: Windows with HDR on, or Wayland, and which compositor (KDE Plasma 6, GNOME 48 or later, another)? X11 offers no HDR surface. If there is one: a 16-bit project with an HDR clip, the machine's facts say "HDR" with the peak, and a lamp or a sky in the clip is brighter on the preview than the white of the interface around it; on the same project with HDR off in the system the line says SDR and why. If there is none, say so and the display half stays unproved, the HDR10 and HLG renders do not need it: play one on a phone or a television. | change `hdr-sources-to-sdr` section 5 (B4); spec-engine |
| C17 | 2026-11-25, kt26.11.30-30d5a54c, on wine or Windows | **The frozen loop on Windows.** Start the Windows zip (under wine, as before), set a region over an event, press Loop and Play: does the picture move at once, with no click to wake it? If it freezes, send the trace folder. | kkt-26.10.27 K1 → change `loop-play-latency-hold` (tasks 1.3, 3.5, 4.2); found-defects 16 |
| C18 | 2026-11-30, kt26.11.30-30d5a54c | **Your remarks of 29.11.** Check them on the new release: drag several selected events onto other tracks; set a region over events and press Ctrl+C / Ctrl+V and Ctrl+X (the region with its events is taken; if you click an event after setting the region, that event decides); extend an event that has a fade; pull a fade to zero at any zoom; Ctrl+Z in an automation curve undoes one step; leave a composition and Play — the loop loops; markers stay in the timeline where you set them; the "⋯" of the folded toolbar opens upward without rounded corners; the timeline's scrollbar looks like the bin's. | kkt-26.11.29 F1–F12; found-defects 1006–1011, 986, 987, 929–932; branches timeline-gestures-f1-f5, composition-timeline, undo-per-gesture, toolbar-more, one-scrollbar (merged, stage 25) |
| C19 | 2026-11-30, kt26.11.30-30d5a54c | **Decoding on the card and HDR footage.** Open a project with phone footage (HLG/PQ): it is no longer grey; hover the file in the bin to see what it is. Preferences › FFmpeg › "Decode video on the card" is on; Diagnostics shows how many files decode on the card. If anything looks different with the box on and off, send the trace folder. | A12, C13; device-decode-sources, hdr-sources-to-sdr (stage 25), mosh-sharp |

## Questions waiting for his decision

The ready text of every question, in Russian with computed options, is in [`owner-questions.md`](owner-questions.md) (2026-11-25). Asked in chat together, his items quoted whole. Numbers start at Q66: the branch `claude/youtube-channel-specs`
(not merged, another session's) holds its own Q55–Q65.

| # | Since | Question (the options and what each changes are in the proposal) | Change |
|---|---|---|---|

## Answered

| # | Asked | Answer | Went to |
|---|---|---|---|
| Q67 | 2026-11-24 | `detached-windows` Q2: Wayland places windows itself | the same — answered 2026-11-30 → kkt-26.11.30 G2 |
| Q70 | 2026-11-24 | `project-scale` Q1: the budget at a million events (sizes computed) | `openspec/changes/project-scale/proposal.md` — answered 2026-11-30 → kkt-26.11.30 G4 |
| Q71 | 2026-11-24 | `project-scale` Q2: references for chains, or for whole events too | the same — answered 2026-11-30 → kkt-26.11.30 G3 |
| Q72 | 2026-11-24 | `picture-check` Q1: findings as markers | `openspec/changes/picture-check/proposal.md` — answered 2026-11-30 → kkt-26.11.30 G5 |
| Q73 | 2026-11-24 | `picture-check` Q2: the flashing check | the same — answered 2026-11-30 → kkt-26.11.30 G6 |
| Q75 | 2026-11-24 | `flatpak-flathub` Open Questions 1–6 | `openspec/changes/flatpak-flathub/` — answered 2026-11-30 → kkt-26.11.30 G9 |
| Q77 | 2026-11-25 | `download-library` Q4: where the signed list of downloads lives and who keeps its key (holds stage 5 only) | `openspec/changes/download-library/proposal.md` — answered 2026-11-30 → kkt-26.11.30 G12 |
| Q78 | 2026-11-25 | `ripple-and-trim-modes` Q2: do markers and named areas move with the "track" mode (A9 answered Q1 only) | `openspec/changes/ripple-and-trim-modes/proposal.md` — answered 2026-11-30 → kkt-26.11.30 G7 |
| Q79 | 2026-11-25 | `ripple-and-trim-modes` Q3: does dragging an event ripple while the mode is on | the same — answered 2026-11-30 → kkt-26.11.30 G8 |
| Q80 | 2026-11-25 | `project-extension-ktren`: which release takes the breaking change he decided on 2026-11-07 ("в.8. .ktren breaking change") — a `.kt` then opens only through the import | `openspec/changes/project-extension-ktren/proposal.md` — answered 2026-11-30 → kkt-26.11.30 G10 |
| Q81 | 2026-11-25 | The project's own frame rate (23.976, 29.97, 59.94): four options with what each does to the tick invariant, to his `.kt` files and to the picture; the text to put to him is verbatim there | `docs/features/time/retiming/frame-rate-conform.md`, "The project's own rate"; found-defects 823 — answered 2026-11-30 → kkt-26.11.30 G11 |
| Q82 | 2026-11-29 | Where an effect takes its second source from (Datamosh's vectors and the seven other places): three options, all for any source | `docs/owner-questions.md`; note F-CMP-006; kkt-26.11.29 F9 — answered 2026-11-30 → kkt-26.11.30 G1 |
| Q83 | 2026-11-29 | which voice engine is downloaded (Kokoro / Kyutai / both) | `docs/owner-questions.md`; `speech-voiceover` on `claude/channel-specs-r2` — answered 2026-11-30 → kkt-26.11.30 G13 |
| Q84 | 2026-11-29 | where the narration script is typed | `docs/owner-questions.md`; `speech-voiceover` on `claude/channel-specs-r2` — answered 2026-11-30 → kkt-26.11.30 G15 |
| Q85 | 2026-11-29 | a re-spoken sentence changes length: what moves | `docs/owner-questions.md`; `speech-voiceover` on `claude/channel-specs-r2` — answered 2026-11-30 → kkt-26.11.30 G16 |
| Q86 | 2026-11-29 | other languages of the voice now or later | `docs/owner-questions.md`; `speech-voiceover` on `claude/channel-specs-r2` — answered 2026-11-30 → kkt-26.11.30 G19 |
| Q87 | 2026-11-29 | where the spoken takes are kept | `docs/owner-questions.md`; `speech-voiceover` on `claude/channel-specs-r2` — answered 2026-11-30 → kkt-26.11.30 G17 |
| Q88 | 2026-11-29 | Short and extended version: what a fix in one does to the other | `docs/owner-questions.md`; `edit-versions` on `claude/channel-specs-r2` — answered 2026-11-30 → kkt-26.11.30 G14 |
| Q89 | 2026-11-29 | which markers become chapters | `docs/owner-questions.md`; `chapters-from-markers` on `claude/channel-specs-r2` — answered 2026-11-30 → kkt-26.11.30 G18 |
| Q90 | 2026-11-29 | a saved frame into the bin too? | `docs/owner-questions.md`; `save-frame` on `claude/channel-specs-r2` — answered 2026-11-30 → kkt-26.11.30 G20 |
| Q91 | 2026-11-29 | what a saved frame holds where nothing covers it | `docs/owner-questions.md`; `save-frame` on `claude/channel-specs-r2` — answered 2026-11-30 → kkt-26.11.30 G21 |
| Q66 | 2026-11-24 | `detached-windows` Q1: which windows stand outside (three options, counted) | `openspec/changes/detached-windows/proposal.md` — answered 2026-11-29: "Инструменты и ход (рек.)" → kkt-26.11.29 E5, `detached-windows` Q1 a |
| Q68 | 2026-11-24 | `presets-everywhere` Q1: "взять кривую/пресет … из другого события(ссылка)": a copy or a live link | `openspec/changes/presets-everywhere/proposal.md` — answered 2026-11-29: "Спрашивать каждый раз" → kkt-26.11.29 E3, `presets-everywhere` Q1 c |
| Q69 | 2026-11-24 | `presets-everywhere` Q2: which built-in presets first | the same — answered 2026-11-29: "Наборы для всего" → kkt-26.11.29 E4, `presets-everywhere` Q2 b |
| Q74 | 2026-11-24 | `auto-ducking-by-role` Q1: what counts as a title section (four options, an example counted; the recommended one changed on 2026-11-25) | `openspec/changes/auto-ducking-by-role/proposal.md` — answered 2026-11-29: no event kind, "только помеченное" is the minimum, design for the person → kkt-26.11.29 E1, E2, `auto-ducking-by-role` redesign |
| — | 2026-11-18 | fx-graph questions (layout, sliders, boxes, sound) | kkt-26.11.18b lines 26–29, U8 |
| — | 2026-11-19 | A1 (curve keys) and MW1 (bin drag) | kkt-26.11.18b lines 31–32, U9 |
| Q1–Q54 | 2026-11-20 | answered in chat; verbatim `docs/ktprompts/kkt-26.11.20.txt`, rows A1–A26 | `docs/ktprompts/kkt-26.11.20-index.md`; the questions themselves in git history of this file (c5b9eb30) |
| 2nd round | 2026-11-20..22 | answered in chat; verbatim `docs/ktprompts/kkt-26.11.20b.txt`, rows B1–B12 | `docs/ktprompts/kkt-26.11.20b-index.md` |
| Q76 | 2026-11-24 | closed without asking on 2026-11-25: he ordered these specs (2026-11-20); a merge of documents is the orchestrator's, four things to do first | `owner-questions.md`, "Closed without asking" |
| Q55–Q58 | 2026-11-22..23 | answered in chat; verbatim `docs/ktprompts/kkt-26.11.22.txt`, rows D1–D5 | `docs/ktprompts/kkt-26.11.22-index.md` |
