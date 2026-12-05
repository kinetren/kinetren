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
