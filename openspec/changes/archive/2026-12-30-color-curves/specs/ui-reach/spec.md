# Spec Delta

## ADDED Requirements

### Requirement: Color Curves are reached, drawn, picked and reset in the effects window
The effect Color Curves SHALL be added from the picker's Color category and SHALL open with its nine curves
at rest and the frame unchanged. The editor SHALL stand in the slot's form in the language of the interface
(the tab names and the buttons are translated; the effect's name is the industry term), and the status
line's hint under a point, under a tab and under the eyedropper SHALL name the gesture; there MUST NOT be a
tooltip. On the Hue tabs with Hue→Hue at work the hint of the armed eyedropper SHALL say that the colour is
taken from the picture as shown.
Why: the card's UI rules 1, 8, 9, 13, 17; R.67 — how a state is seen, made and shown is checked by a live
scenario.

#### Scenario: The curves from the picker
- **PATH** open a clip's effects → add Color Curves from the Color category → the square with the diagonal and nine tabs, the frame as it was → open the Red tab and drag the diagonal's middle up → the frame goes red, the Red curve is the only bright line, the other three faint → click "reset this curve" → the frame is as it was
- **TEST** t4920 (`src/apps/kt-app/src/layout_tests.rs`), `scripts/live/color_curves.py`

#### Scenario: A colour from the picture
- **PATH** open the Luma tab → press the eyedropper and click a face in the preview → a point stands on each of the four tone curves at that colour's values, the frame unchanged → open the Luma point's Y field and type a larger code → the tones near that colour rise
- **TEST** t4921 (`src/apps/kt-app/src/layout_tests.rs`), `scripts/live/color_curves.py`
