# Questions ready to put to the owner (Q66–Q81)

This file holds Russian text on purpose: each question goes to him as it stands. Read against the tree `a1225eac` on
2026-11-25 (spec-features). Each question quotes his whole item with its file and line, says what the program does today, and
gives options with what each changes; the recommended one is first. A question already settled stands at the end with its
reason. When he answers, the answer goes verbatim into `docs/ktprompts/`, the row of `docs/owner-checks.md` moves to Answered,
and the text here is removed.

**Waiting: Q92** (2026-12-06). Before it, no question was waiting (2026-11-30). He answered Q66, Q68, Q69, Q74 on 2026-11-29 (`docs/ktprompts/kkt-26.11.29.txt`) and every
other one on 2026-11-30 (`docs/ktprompts/kkt-26.11.30.txt`, rows G1–G21); the texts as asked are in this file's git history
(c858b0f3). Where each answer went: the "The owner's answers" sections of the changes named in `docs/owner-checks.md`.

---

## Q92 — диск-кэш кадров без аппаратного кодировщика (kkt-26.12.05 з3, H13; `cache-graphs` D4)

Ваши слова (`docs/ktprompts/kkt-26.12.05.txt`, з3): «Не очень понимаю как results cache работает, может в 26.12.01-e44361f1 он не
сделан еще - но в папке results cache есть v3/<hash>/frames и там пусто, я порендерил еще пару регионов и даже подпапок еще не
создалось и в ui я вообще нигде следов render cache не нашел.»

Что сейчас: папка `results/v3/<хэш>/frames` — дисковый кэш ПРЕВЬЮ, не рендеров. Он пишет только в покое (1,5 с без ввода), только
тяжёлые моменты и только через аппаратный кодировщик H.264 (VAAPI/NVENC/QSV/AMF). Если аппаратного кодировщика нет, проба не
проходит и папка остаётся пустой — ровно то, что вы увидели. Рендер (экспорт) эту папку не наполняет вовсе. По `cache-graphs`
переключатель «Постоянный кэш» будет говорить своё состояние, в том числе «недоступен — нет аппаратного кодировщика».

Вопрос: что делать на машине без аппаратного кодировщика?
- **а) (по умолчанию, пока нет ответа)** Оставить выключенным и честно говорить почему. Покой ничего не стоит; тяжёлые места после
  перезапуска считаются заново.
- **б)** Включить программный кодировщик (x264 ultrafast, только ключевые кадры) в покое, на потоке с пониженным приоритетом. Кадры
  переживут перезапуск, но в покое будет занят процессор — это отступление от правила «программа в покое ничего не стоит», только
  пока кэш включён и вы ничего не делаете.
- **в)** То же, что б), но только по явной галочке в настройках, выключенной по умолчанию.

## Closed without asking

- **Q76** (`claude/youtube-channel-specs`: merge it?). Not a question for him: he ordered the specs (2026-11-20, «всё остальное -
  делай спеки»), and merging documents is the orchestrator's. Done on 2026-11-29 on the new branch `claude/channel-specs-r2` (made
  from it; the original untouched): `loudness-target` withdrawn (his B6, built as `loudness-norms`), its Q60 and Q61 closed with it
  (the program stage plays the preview as the render will be); tests renumbered into t4310–t4389; `speech-voiceover` takes the
  download library; `edit-versions` re-read against `frame-format-variants` (A17). Its nine questions are Q83–Q91 above.
- **Q75, part 4** (runtime branch) carries no decision: the rule "newest stable on the day" is the only one the design allows; it stands in the question
  for his OK only.
- **Q80's and Q81's** items stand above unsettled; nothing in the tree or in a later answer settles any other of the sixteen.

## Checked while reading

- Whole items: Q66/Q67, Q68/Q69, Q70/Q71, Q72/Q73, Q74, Q75, Q77, Q78/Q79 quote the item whole and their design reads it whole. Two sharpenings
  were needed and are in the text: the answer of 2026-11-07 (`told-before-render`) stands beside Q72 since a list before the render now exists; the Flatpak item
  quotes his line and its two answered parts.
- The counts are of the tree: 28 windows, 5 factory chains, 41 357 events, the sizes from the fixtures. `shared-events` is still being built (6 of 19 tasks ticked), so "идёт" stands.
