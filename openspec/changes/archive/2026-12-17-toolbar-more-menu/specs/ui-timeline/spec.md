## ADDED Requirements

### Requirement: The folded toolbar's menu opens over the row and fits the window
When the bottom row does not fit, its "⋯" button SHALL be frameless, and its menu SHALL open above the row with
square corners, inside the window at any width, wrapping its groups into rows. No hint of the status line SHALL be
painted over a popup opened after it.

Why: the owner, kkt-26.11.29 F11 — the hints lay over the unfolded part, the corners were round, a narrow window
cut it, and the dots were framed.

#### Scenario: The "⋯" menu in a narrow window
- **PATH** Make the window narrow (640 points) → the row ends with "⋯" → click it → the menu opens above the row, its buttons in two rows, inside the window; hover one → its hint in the status line stays under the menu
- **WHEN** the window is 560 or 640 points wide and the "⋯" menu is open
- **THEN** the menu lies inside the window, its bottom above the row, and the status line's layer is under the menu's
- **TEST** t3279 (`src/apps/kt-app/src/layout_tests.rs`), live `window_fill`
