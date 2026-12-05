## ADDED Requirements

### Requirement: Every window moves by its title
Every window of the registry SHALL move when its title is dragged; a place the program gives a window SHALL be where it
first appears, never a pin.
Why: the owner, kkt-26.12.05 line 19 (H15): "rendersettings окно несдвигаемо.. я не могу смотреть маркеры комплаенса".

#### Scenario: The render settings window moves off the markers
- **WHEN** each registry window is opened and dragged by its title toward the screen's middle
- **THEN** each moved at least half the way (egui keeps a window inside the screen); none stayed in place
- **PATH** File › Render… → drag the settings window by its title to the side → it moves, the compliance markers on the timeline show beside it
- **TEST** t3754 (`src/apps/kt-app/src/window_fill_tests.rs`)

### Requirement: A control stays as narrow as its column and lists every step
The persistent cache switch SHALL stay at the width of its neighbouring combos at every choice in every catalog, and its
list SHALL offer every step the preview offers (Auto, 1/2, 1/4, 1/8, 1/16, Off).
Why: the owner, kkt-26.12.05 line 18 (H14): "As in the preview - СЛИШКОМ длинный … почему там так мало пунктов? ну типо 1/16
по какой причине нет?".

#### Scenario: The cache switch at every choice
- **WHEN** each choice is set in each of the five catalogs; the list is opened and 1/16 picked
- **THEN** the switch is never wider than egui's combo width; the list has the six choices; 1/16 is taken
- **PATH** the switch beside the preview quality → it reads Auto → its list: Auto, 1/2, 1/4, 1/8, 1/16, Off → 1/16 → it reads 1/16
- **TEST** t3755 (`src/apps/kt-app/src/reach_tests.rs`), live scenario `persistent_cache`

### Requirement: A background analysis says its progress and what holds it
The analysis window and the program loudness window SHALL show the running analysis's percentage on its bar and, while the
analysis lane is paused (the project plays, a render runs), say on the bar what holds it and that it goes on after.
Why: the owner, kkt-26.12.05 lines 36–37 (H27): "в окне анализа материала - нет прогресс бара никакого… анализ не завершится
пока я не остановлю проигрывание... и мне об этом даже не говорится".

#### Scenario: Playing holds the analysis, and the window says so
- **WHEN** an analysis reports 40 %, then the project plays, then stops
- **THEN** the bar reads 40 %; playing, it adds that the analysis waits while the project plays; stopped, that goes
- **PATH** Program loudness › Measure → the analysis window: a bar with its percentage → Space → the bar says it waits while the project plays → Space → the words go
- **TEST** t3756 (`src/apps/kt-app/src/reach_tests.rs`)
