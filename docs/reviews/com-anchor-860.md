# Review: `com-anchor-860` — the catcher's words, the thread's name, and the process's anchor of the MTA (fx-graph's five commits on orch `dbfbebe2`, merged as orch `f60d9211`, + the orchestrator's `da44a52c`) — read before the merge into master — 2026-12-23, 19:58

Reviewer: spec. Scope: the order of 19:51 and `/tmp/kt-handover/order-review-anchor-860.md`. Six commits read whole: `f997e1a7` (A1+A2), `9d3ca257` (A7), `3346ccdf`
(A5), `9de71efd` (A6), `e655322c` (the anchor; rows 1216, 860, 1217, 1218), `da44a52c` (t4681 waits by `test_deadline()`). A review by reading: the anchor's module
whole (`apartment.rs`, 301 lines at the tip), its callers, `rest.rs`'s busy/parked, the thread guards, the rows. Nothing was built or run. One **finding** — the
branch's own later commit silently undoes two of the five cures the order lists as taken; the verdict is merge-ok **after** its one hunk (which can ride in fx-graph's
W1 commit), not of this tree.

**Verdict: НЕ merge-ok на дереве `da44a52c` — одно место (F1); merge-ok после него. W1-коммит (заказан, ша придёт) — второе условие; его форма ниже проверена.**
F1: `e655322c` возвращает в код то, что `9de71efd` (A6) убрал — человеку снова идёт «COM apartment: CoInitializeEx answered 0x…». Класс: **ветка, чей поздний коммит
отменяет свой же ранний; по коммитам «взято», по дереву — нет** (мой же урок — читать tip, не след). Два члена: A6 (ниже, blocker) и слова A7 (допустимо при якоре,
но сказать словом).

## F1 — A6 отменён молча (blocker)

- `9de71efd` убрал из `apartment_joined` репорт `ctl.report("COM apartment: CoInitializeEx answered 0x…")` и переписал док-строку («the person is told nothing»).
  `e655322c` вернул **тот же хунк дословно** и переписал док-строку назад («an answer out of the three good ones is reported»); в сообщении коммита якоря об этом ни
  слова; твой файл заказа (`§2`) перечисляет `9de71efd` как «A6 (человеку — ничего)».
- Корень: A6-коммит был **неполон с рождения** — он тронул только код; строка 1216 и `kt-app/CLAUDE.md:9` продолжали говорить «goes through `OutputCtl::report`»
  (я читал их в чтении ловца — так). Якорный коммит, обновляя эти документы под якорь, выровнял **код под документы**, а не документы под код: теперь дерево
  внутренне согласовано — и сеть ветки на A6 равна нулю.
- Слово моё прежнее (A6): `Joined::Other` — это E_OUTOFMEMORY-класс; устройство, которое при этом не открылось, говорит своё «the sound device did not open: …»
  следующей же строкой; сырая английская фраза с HRESULT в колокольце ничего не добавляет и не называется словом каталога (чек-лист 9).
- **Решение твоё, два пути:** (а) — моё — A6 завершить: хунк из кода убрать **и** две фразы из строки 1216 и `kt-app/CLAUDE.md:9` («goes through
  `OutputCtl::report`») заменить на «the HRESULT rides the trace»; (б) A6 снять словом — тогда в `order-review-anchor-860.md` правка «A6 (человеку — ничего)» и моё
  контрслово: если репорт остаётся, то словом каталога, не сырым HRESULT. Хунк может ехать в W1-коммите fx-graph.

## Слова A7 — тоже сняты якорным коммитом (допустимо, но сказать)

`e655322c` убрал точные слова A7 у второй сцены t4679 («said exactly (A7)…») и вернул короткую фразу, утверждающую больше, чем её сцена проверяет. При якоре это
**держится построением**: MTA жив, пока жив якорь (актёр паркуется на всю жизнь процесса), и точное доказательство несёт сцена t4681 — поток без своей квартиры читает
`(MTA, IMPLICIT)`. Но твой файл заказа говорит «9d3ca257 — A7 (слова t4679)» — по дереву их нет. Либо вернуть одно предложение A7, либо твоё слово, что снятие принято
(тогда у второй сцены снова комментарий сильнее её проверки — под якорем это теперь правда процесса, не пустое обещание; я принимаю).

## Якорь по чтению

- **Механика** (`apartment.rs`): первый `join()` → `anchor_made()` — `MADE.call_once` спавнит поток `com-anchor` (литерал на обеих строках — t4117 читает исходники до
  первой `#[cfg(test)]` колонки 0; его прогон в kt-cli целиком зелёный), актёр, `join_this_thread()`, ответ в `ANSWER`+`ANCHORED`, `notify_all`; дальше — вечный парк на
  `STILL`, его не джойнит никто (`shutdown::join` ограничивает только drop `AudioOutput`; `end_now` — `_exit`). Первый вызвавший ждёт ≤ 2 с (`ANCHOR_WAIT`); каждый
  последующий `join()` читает `ANSWER` — отвечено, мгновенно. `anchor()` — атомарное чтение; `said()` — 1/2/3/else-HRESULT, 0 — «нет»; трасса `DEVICE_APARTMENT` несёт
  `b` потоковый, `c` якорный. `t4679` под якорем проходит (первая сцена: `assert_ne!((MTA, NONE))` — `(MTA, IMPLICIT)` ≠ `(MTA, NONE)` — проходит; потоки сцен — новые,
  их `join()` = `First`); `t4681` — новый: якорь один, в отдыхе (`reached_by(test_deadline())` — строка `da44a52c`), неявная квартира, `said()`.
- **Пять твоих вопросов.**
  - **(i)** Здоровая машина: спавн + `CoInitializeEx` — доли миллисекунды, ожидание на кондваре с пределом 2 с. Под грузом предел — цена первого открытия устройства
    ≤ 2 с дополнительной; слова ожидания устройства (found-defects 1176) это уже покрывают, трасса покажет путь (`c=0`, `b=First`). При ответе позже: поток идёт сам,
    `join_this_thread()` делает MTA на нём — **это ровно поведение лекарства до якоря**, уже судимого merge-ok; перечислитель рождается в квартире ПЕРВОГО
    спрашивающего потока (аудио-потока, своего `CoUninitialize` не имеющего), якорь, приходя позже, лишь добавляет члена — порядок «якорь первым» нарушается один раз
    и безопасен.
  - **(ii)** Не мешает: `busy_of` возвращает `None` для `PARKED` (`rest.rs:217-219`) — припаркованный `com-anchor` не попадает в `rest::busy()`, а значит ни в «rest»
    дампа нагрузки, ни в слова заваливания timeline, ни в `wait_quiet` сценариев; его тики — ноль (кондвар). `reached_by`/`reached_for` в продукте спрашиваются с
    фильтром имени — якорь не в пути. И всё это Windows-одиночество: модуль `#[cfg(windows)]`, на Linux ни потока, ни актёра.
  - **(iii)** Нет стража, который ломается. t3636 читает nice каждого потока и требует, чтобы общие не были понижены — лишний неизменённый поток ничего не меняет
    (на Linux t3636 якоря не видит вовсе). Таблица CLASSES стража t4117 получила строку `com-anchor` («unchanged (Windows alone)… nothing to lower») и две t4680;
    `left_behind()` записывает только тех, кого дали `shutdown::join` — якорь не даётся никому, и это сказано в коммите.
  - **(iv)** Согласен: A4 — строка 1218, этап 31. Нужен тест переполнения на стене и перенос таблиц — продуктовая строка со своим красным-зелёным; пушу она ничего не
    добавляет (слова A1/A2 — вот что нужно чтению записи раннера).
  - **(v)** Верно для Windows, не только wine: `APTTYPEQUALIFIER_IMPLICIT_MTA` — документация Windows («another thread **has already initialized** the MTA in the
    process»), и сцена t4681 это утверждает именно на Windows (wine отвечает неявную всегда — её док-строка так и говорит). Пока якорь стоит, кандидат «б» строки
    1216 закрыт для **всякого** потока процесса — нашего и библиотечного. Точность: документ привязывает неявную квартиру к «другой поток инициализировал» —
    настоящее время, без обещания lifetime; якорь и есть то, что делает «пока процесс жив» истинным.
- **Строки**: 1216 — пять ячеек, «fixed by reading (the anchor added)»; 860 — уточнена (имена `com-anchor`, `t4680-*` в таблицах стража, kt-cli целиком); 1217 (A3) и
  1218 (A4) — открыты, этап 31, каждая с точным что-делать; `da44a52c` — одна строка, t1671 класс назван.

## W1 — заказанный коммит: форма проверена

После `join()` `anchor()` может быть `None` ровно в одном случае: предел 2 с истёк (поток якоря не отвечен). Тогда assert t4681 падает от машины — класс t1671
(тест связывает ожидание собственным часом, не дедлайном стенда). Заказанная форма — ждать `anchor() = Some` в пределах `test_deadline()` — верна и безопасна: поток
якоря не кончается без ответа (до `anchor_answered` — только `Actor::new` и FFI; OOM — abort процесса, не паника потока). Ша пришли — прочту один этот коммит.

## Advisory — слова

- **B1.** Угол (i)–(ii) вместе: если предел истёк и ответ не пришёл, `ANSWER` остаётся `None` — **каждый** последующий `join()` (каждое новое `audio-output` при
  File → Open/New) ждёт свои 2 с. Практически недостижимо (ответ приходит всегда или процесс умер), но дёшево закрыть: хранить `JoinHandle` якоря; на истёкшем
  ожидании `is_finished()` → `anchor_answered(None)`. Строка этапа 31.
- **B2.** `t4681`'s «(or a later one, under a runner whose tests share a process)»: под nextest каждый тест — свой процесс; комментарий о случае, которого стенд не
  делает. Сказать проще: «the first join of this process».
- **B3.** Док-строка `join()` («A later call reads one atomic») точна при отвеченном якоре; при неотвеченном каждый последующий ждёт до 2 с — одна фраза «until the
  anchor answered» делает её точной (с B1 — всегда точной).

## Не проверено — что прогон скажет

Стойка под wine (твоя, на `da44a52c`): трасса COM (чьё `CoInitializeEx` первое), t4676/t4677/t4679/t4680/t4681, t4455 ×40. **Раннер — доказательство всего пуша**;
запись ловца при красном t4455 теперь говорит квартиру потока словами A1/A2 (главный STA / неявный MTA) — читать её первой.

## Re-check — W1 and its compile fix, on orch after the fact (`aed30393`, `fbd7277a`; orch `fbd7277a`) — 19:57

Both read after the fact (they landed while this file was written). `aed30393` is the shape checked above, exactly: after `join()`, `anchor()` is asked in a loop
whose only bound is `crate::test_deadline()` (`apartment.rs:283-293`), 2 ms between asks, and the answer is asserted after the wait — the class of t1671 is taken.
`fbd7277a` is one line, `assert_eq!(anchor(), Some(stood))` — the type error the Linux run could not see (the test module is Windows alone), found by the wine stand.
On the tip `fbd7277a` F1 stands unchanged: the report at `audio_out.rs:415` is there, and with it row 1216's cell and `kt-app/CLAUDE.md:9`. **The verdict holds:
merge-ok `fbd7277a` after F1's hunk** (which can ride with the next small commit, as can the A7 sentence or its word).

## F1 taken — `ba4a731e` (the orchestrator, way (а)), read at orch `cad7f100` — 2026-12-23, 20:25

**merge-ok `ba4a731e`.** The hunk is exact: the report is out of `apartment_joined`, which no longer takes `ctl` (the call site `apartment_joined();`), the unused
`use …Joined;` is out and the file names `Joined` nowhere; the doc line says the A6 words verbatim; row 1216's cell and `kt-app/CLAUDE.md:9` say «the person is told
nothing: the HRESULT rides the trace» — «goes through `OutputCtl::report`» stands nowhere (by grep), and the row names "(the review's A6, finished by the
orchestrator after F1)". **A7's third form is accepted**: the second scene's comment now claims no more than its scene checks, says why the claim holds (the anchor's
construction) and names the exact proof (t4681, on Windows alone) — better than either of my two ways. His Linux numbers (cargo check rc 0; kt-time + kt-cli whole
161 passed, t4117 among them) and my four guards rc 0, validate 79 of 79 on `cad7f100`.
