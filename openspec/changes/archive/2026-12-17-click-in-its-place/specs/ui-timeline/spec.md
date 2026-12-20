## ADDED Requirements

### Requirement: A click is judged where it happened
A press or a release of a pointer button SHALL be judged at the place where it happened, even when the frame
that reads it also reads the pointer moving on: the moves after a button's event SHALL wait for the next frame.

Why: found-defects 924 — a slow frame gave a ruler click to the media bin the pointer went to next.

#### Scenario: A click and a move in one slow frame
- **PATH** While the program is busy, click the ruler at 2 s and move the mouse straight on to the media bin → the cursor stands at 2 s
- **WHEN** one frame reads a move to the ruler, a click and a move to the bin
- **THEN** the cursor stands where the ruler was clicked, and the move is read by the next frame
- **TEST** t3277 (`src/apps/kt-app/src/layout_tests.rs`), live `click_slow_frame`
