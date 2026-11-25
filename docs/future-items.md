# What the owner set aside for later

Every item he marked "на будущее", "потом", "future", "когда-нибудь" or left as a draft, with its line, so that he can say "go" to
any of them by its number (F1…). His words are whole, or cut with "…" where the item runs on (the line has the rest). Written 2026-11-25 by spec-features on `3f1f9e6b`; nothing here is a claim to build.

States: **designed** — the change is ready, "go" starts it. **needs a design** — "go" starts a note and a design first.
**answered** — he already said go elsewhere; the row is here so that it is not asked twice. **his** — something only he does.
Size: S under a day, M a few days, L a week, XL weeks.

| # | Where | His words | State | What "go" starts | Size |
|---|---|---|---|---|---|
| F1 | `kkt-26.11.10b.txt` line 14 (K9) | "Запрос на будущее - надо в datamosh уметь раставлять кейфреймы руками, а не только как сейчас с определенной скважностью, в других эффектах тоже надо такое правило ввести будет." | designed | `datamosh-hand-keyframes` (the "other effects" half is the gate rule of its D4: the dropouts of VHS Tape and the hash of `glitch_blocks` get it when their own work is done) | S |
| F2 | `v26.10.txt` line 147 (K1) | "На будущее - коррелятор, т.е. поиск в сурсах определенных последовательностей из другого сурса/события, чтобы подгенерить те же ключи автоматизации. Может еще из FL подсинькать чет хз" | needs a design | a note and a change `av-correlator`: find a pattern's places in other media by sound and by picture, write keys or markers there; FL Studio's part is a file exchange he has not named | L |
| F3 | `v26.10.txt` line 148 (K2) | "поиск курящих и прочего - для автозамазывания чтобы на тот же ютуб заливать видос" | partly designed | following a patch is `point-tracker` (designed) with a blur; FINDING people who smoke needs a trained model: his rule "a neural matte may come later as an extra assist" stands; the download library carries models | L |
| F4 | `v26.10.txt` line 170 | "midi-клавиатура, чтобы накидывать разных моментов с сурса(раскидываем метки на самом сурсе(не событии), и далее наигрываем на клавиатурке секвенс)" | needs a design | two designs: marks on a SOURCE (none today: markers are the project's) and MIDI input (a new dependency, its own thread) | L |
| F5 | `v26.10.txt` line 173 | "отдельно fruc_vulkan - framegeneration для 30->60fps" | note F-SPD-003 | optical-flow frames; he said "fruc_vulkan not yet" in R.49 too; its determinism across drivers (invariant 11) is the question | XL |
| F6 | `v26.10.txt` line 174 | "objectdetection/scene-description" | needs a design | with F3: one model runtime; today scene cuts are `edit-analysis` (designed) | XL |
| F7 | `v26.10.txt` line 175 | "mcp-сервер" | note F-EXT-002 (a script API, not this) | a server over the model's commands for an agent; security questions (it edits the project) first | L |
| F8 | `v26.10.txt` line 178 | "https://www.youtube.com/watch?v=nE5h_U-3LvE 67 нишевых плагинов" | needs a look | each is to be compared with the catalogue (F-FX-007); needs the network | M |
| F9 | `v26.10.txt` line 179 | "https://www.youtube.com/watch?v=SqzbWQkb9mE джаг эдит, вроде делают через тайм ремап, а есть еще и викстер и как-то в комбо их делают" | partly designed | `speed-ramp-presets` (Jump Cut, Bullet) covers the remap; the rest needs the network | S |
| F10 | `v26.10.txt` line 180 | "параллаксинг - базовая херь из ае первых версий.." | partly built | Pan3d, cameras and `demo-concat` exist; custom shapes and real depth are `real-3d-groups` (designed, his B10) | — |
| F11 | `v26.10.txt` line 183 | "https://youtu.be/FYWBjUtYGc0?…&t=137 блендинг текста, там еще дальше три кружка с шейпами в которых внутри сурсы" | partly designed | blend modes of a track exist (R.62 B); a shape holding a source is a mask (R.63): a worked example, no design | S |
| F12 | `v26.10.txt` line 185 | "эффект гомотетии (backrums literally)" | designed | `droste` in `fx-buffer-and-relief` | S of it |
| F13 | `v26.10.txt` line 186 | "как должен выглядеть управлние ключами автоматизации https://www.youtube.com/watch?v=oIiF85hKfVw" | needs a look | the video first; the lane's own work is `presets-everywhere` (questions open) | — |
| F14 | `v26.10.txt` line 187 | "пример SaaS анимаций https://www.youtube.com/watch?v=VM6V-T1k3Js" | partly designed | `title-motion-slots` and `gen-*`; the video first | — |
| F15 | `v26.10.txt` line 189 | "бампмапинг https://www.youtube.com/watch?v=57fY0LeESQY" | designed | `relief` in `fx-buffer-and-relief` | S of it |
| F16 | `v26.10.txt` line 191 | "эффект буфера + уровни наложения: https://www.youtube.com/watch?v=DPm9RVpwOLQ" | designed | `trails` in `fx-buffer-and-relief` (stage B, after `shared-events`) | M |
| F17 | `v26.10.txt` line 192 | "blender imposter card для ебейшего рендера (это как grid только для 3d и не привязанный к сетке). кстати 2d grid надо отвязать от жеской сетки" | half designed | cards in 3D are `real-3d-groups`' mesh; a grid that is not tied to its cells needs a design | M |
| F18 | `v26.10.txt` line 195 | "HDR10, и т.д. и т.п." | answered | `hdr-sources-to-sdr` (stages 1–4 ready, HDR out of scope until his word) | — |
| F19 | `v26.10.txt` line 197 | "прикольно под аудио зум https://youtu.be/rQEneWyi4nA?…&t=77" | designed | `edit-analysis` (a link from a sound envelope to the zoom) | — |
| F20 | `v26.10.txt` line 159 (TD1) | "в пример сложной системе объектов - хотелось бы НАПРИМЕР написать в генераторе текста некоторую бегущую строчку и на одно слово натравить эффекты, ну например, блюр." | designed | `title-word-effects` | — |
| F21 | `v26.10.txt` lines 160–164 (TD2) | "туда же в капилку падающих букв при ускорении-замедлении, можно было бы прикрутить эффект fisheye …" | designed | `motion-driven-params` | — |
| F22 | `kkt-26.11.18b.txt` line 15 (U5) | "ну и еще по поводу финального рендера - где-то был запрос на кэшированный финальный рендер - там бы в будущем ту же логику кэша использовать, только надо среди уже отрендеренных файлов искать … но это на будущее" | answered | `cached-final-render` (A16): its render window shows which files it reuses | — |
| F23 | `kkt-26.11.20.txt` line 14 (A9) | "п.1. но я не очень понимаю о чем речь вообще - запиши на будущее чтобы я проверил" | his check | C9 of `docs/owner-checks.md`, when `ripple-and-trim-modes` ships | — |
| F24 | `kkt-26.11.20.txt` line 19 (A11) | "и на будущее - все что у нас качается - надо переносить и делать архитектурно в виде некоторой библиотеки, типо как плагины чтоли их же тоже можно будет качать. вот и сделат библиотеку плагинов." | designed | `download-library` stages 1–4; stage 5 waits for Q77 | — |
| F25 | `kkt-26.11.20.txt` line 35 (A24) | "Старые отражают как раньше, остальное потом (Recommended)" | partly designed | `geometry-fx-flex` is the Mirror; "остальное" — the audit of the other geometry effects is ranked rows in F-FX-007, built one by one | L |
| F26 | `kkt-26.11.20b.txt` line 24 (B11, `v26.10` P6) | "Отдельным проектом после (Recommended)" | needs a design | exchange of layered scenes, after `wasm-plugin-host` is built | XL |
| F27 | `kkt-26.11.17.txt` line 8 (S7) | "Эталонная машина с AMD iGPU? — Купить мини-ПК" | his | the nightly bench (review R1, R10) is ready to run on it | — |
| F28 | `v26.10.txt` line 152 (E1) | "… настоящие 3d-меши с перекрытием … эффект параллакса - хотелось бы и кастомными шейпами делать" | designed, answered B10 | `real-3d-groups` | — |

"Needs a look" needs the network; no item has been started. Open by his words alone: F1–F8, F11, F13, F17, F25, F26.
