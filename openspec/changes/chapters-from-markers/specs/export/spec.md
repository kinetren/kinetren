## ADDED Requirements

### Requirement: The chapter list of a render range comes from chapter markers
The chapter list of a range SHALL be built from the chapter markers of the root timeline only: the last chapter
marker at or before the range's start opens the list at zero, the chapter markers inside the range follow shifted
by the range's start, markers at or after the range's end are dropped, and each chapter ends where the next begins
or at the range's end. A chapter's title SHALL be its marker's name; an unnamed one SHALL be titled by its place
and reported. The render window, the clipboard, the muxer and kt-cli SHALL use this one list.
Why: F-EXP-012 trick 4 — a region render must still open at 00:00 with the chapter in effect there; one list for
every door (rule 17).

#### Scenario: The model carries the chapter flag through every edit
- **WHEN** a marker is made a chapter, undone and redone; moved; copied and pasted with a block; a foreign block without the flag is pasted; a marker is created by "Marker here"
- **THEN** the flag follows undo/redo, the move and the copy; the pasted foreign marker and the new marker are not chapters
- **TEST** t4360 (`src/libs/kt-model/tests/chapters.rs`)

#### Scenario: Whole project and a region
- **WHEN** chapter markers stand at 0, 40, 95 and 160 s of a 200 s project with a working marker at 70 s; the list is built for the whole project and for the region 60–150 s
- **THEN** the whole list is 0–40, 40–95, 95–160, 160–200 without the working marker; the region list is 0–35 (the chapter of 40 s, in effect at 60 s), 35–90 (the chapter of 95 s); the chapter of 160 s is dropped
- **TEST** t4361 (`src/libs/kt-model/tests/chapters.rs`)

### Requirement: The description list follows YouTube's rules and names every break
"Copy chapter list" SHALL produce one line per chapter, the start floored to whole seconds as `mm:ss` (or
`h:mm:ss` on every line when the range is an hour or longer) followed by the title. The list SHALL be checked
against the rules held in one table with their source — the first chapter at 00:00, at least three chapters, each
at least 10 s long on the written seconds — and each break SHALL be reported with its chapter and time; the list
SHALL NOT be changed to satisfy a rule.
Why: YouTube Help "Video chapters" (read 2026-11-20): a list breaking a rule gives no chapters and no message.

#### Scenario: A list that breaks every rule says so and stays as it is
- **WHEN** lists are made for chapters at 0/40/95 s of 200 s; at 5/40 s; at 0/8/30 s; for a 65-minute range; with an unnamed chapter
- **THEN** the first is `00:00 …`, `00:40 …`, `01:35 …` with no finding; the second reports "no chapter at 00:00" and "fewer than three"; the third reports the chapter at 00:00 as 8 s long; the 65-minute list writes `0:00:00` … on every line; the unnamed one is "Chapter 2" and reported; no list is changed by a finding
- **TEST** t4362 (`src/libs/kt-model/tests/chapters.rs`)

### Requirement: The render writes the chapters into the file
The export SHALL write the range's chapter list into the output through the loaded libavformat, as chapters set on
the output before its header (time base 1/90000, stable non-zero ids, the title as metadata), when the `chapters`
render setting is on (the default) and the list is not empty; MP4, MOV and MKV SHALL carry them; a container that
keeps none SHALL be named in the render window. An output without chapters SHALL be byte-identical to the former
export, and the same project SHALL give the same bytes on every run. kt-cli SHALL write the whole project's
chapters unless `--set chapters=off` and SHALL print the list with `kt-cli chapters <project>`.
Why: invariants 9, 10, 11; players read the file's chapters (F-EXP-012 trick 1).

#### Scenario: Every container carries the chapters, read back
- **WHEN** a three-chapter project is exported to MP4, MOV, MKV and WebM twice, and once with `chapters=off`
- **THEN** the probe reads three chapters with their titles and times (± one tick) from MP4, MOV and MKV; WebM either carries them or the test pins that it does not and the window names it; the two runs are byte-equal; `chapters=off` and a project without chapter markers give the former bytes
- **TEST** t4363 (`src/libs/kt-engine/tests/render_settings.rs`)

#### Scenario: A region render's chapters start at zero
- **WHEN** a project with chapter markers at 0, 2 and 4 s and a plain marker at 3 s is exported to MP4 for the region 1.5–3.5 s
- **THEN** the file's chapters are 0–0.5 s and 0.5–2 s with the titles of the 0 s and 2 s markers; the chapter at 4 s is dropped
- **TEST** t4364 (`src/libs/kt-engine/tests/render_settings.rs`)

#### Scenario: kt-cli prints and writes
- **WHEN** `kt-cli chapters demo.kt` on a project with a 7 s chapter; then `kt-cli export demo.kt out.mkv`; then with `--set chapters=off`
- **THEN** stdout holds the list, stderr names the 7 s chapter, exit 0; the first file carries the chapters, the second none
- **TEST** t4368 (`src/apps/kt-cli/tests/cli.rs`)
