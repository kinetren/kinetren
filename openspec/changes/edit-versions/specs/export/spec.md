## ADDED Requirements

### Requirement: The render renders the chosen versions in one press
The render window SHALL list the project's versions (each with its frame formats when formats exist),
the current one checked; one press SHALL render the checked rows one after another with the shared
settings, each at its own frame size and its whole length, the region applying only to the current
version's row and the window saying so; the overwrite question SHALL be asked for every existing file
before the first row starts. The default file name SHALL carry the version's name for a version other
than the main one, and stay as before for the main one. Chapters written into a file SHALL come from the
markers of the version rendered.
Why: the owner's pair "короткие рилсы ютуба и расширенная версия ролика" is one action, not two
sessions; t201's name stays for projects with one version.

#### Scenario: Both versions in one press
- **WHEN** the project `demo` with Main (16:9, 90 s, three chapter markers) and Short (9:16, 40 s, no markers) has the region 10–20 s set in Main; both rows are checked and Render is pressed
- **THEN** two files are written in order: `kt-demo-10s.mp4` at 1920×1080 with three chapters (the region row) and `kt-demo-Short-40s.mp4` at 1080×1920, whole length, no chapters; the window named the region rule before the start
- **PATH** File → Render… → the section "What to render" shows Main ✓ (region 10–20 s) and Short → tick Short → the note "the region applies to Main only" → Render… → two progress rows in turn → both files listed in the finished window
- **TEST** t4169 (`src/apps/kt-app/src/layout_tests.rs`), t4174 (`src/libs/kt-engine/tests/versions_render.rs`)

### Requirement: kt-cli names the version
`kt-cli` `export`, `frame`, `probe`, `preview`, `pause-scan` and `export-otio` SHALL take
`--version NAME`; without it the main version SHALL be used; `--version all` on `export` and
`export-otio` SHALL write one file per version named `<stem>-<version>.<ext>`; an unknown name SHALL exit
with code 2 listing the versions.
Why: invariant 11 — a headless run must say WHAT it renders; a script of the channel renders both.

#### Scenario: The headless pair
- **WHEN** `kt-cli export p.kt out.mp4 --version all` and `kt-cli probe p.kt 0 1 --version Nope` run on a project with Main and Short
- **THEN** `out-Main.mp4` and `out-Short.mp4` exist at their rasters; the probe exits 2 naming "Main, Short"
- **TEST** t4170 (`src/apps/kt-cli/tests/cli.rs`)
