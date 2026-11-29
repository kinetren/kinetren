## ADDED Requirements

### Requirement: Every scroll bar has the one look
A scroll bar the program draws itself (the timeline's rows) SHALL be painted as egui paints a scroll area's, from
the same style: the width at rest and under the pointer, the colours, the opacities and the rounding.

Why: the owner, kkt-26.11.29 F12 — the timeline's bar did not look like the media bin's.

#### Scenario: The timeline's bar at rest and under the pointer
- **PATH** Make the rows taller than the timeline (Ctrl+Shift+wheel over them) → a thin bar at the right edge, as the bin's → move the pointer onto it → it widens as the bin's does, the status line says what it is
- **WHEN** the timeline's rows overflow and the pointer is away, then on the bar
- **THEN** the bar is the style's dormant width and colour, then its full width
- **TEST** t3280 (`src/apps/kt-app/src/layout_tests.rs`), live `scrollbar_look`
