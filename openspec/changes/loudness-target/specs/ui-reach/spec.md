## ADDED Requirements

### Requirement: The loudness target is chosen in the render settings and judged in the report
The render settings window's Audio group SHALL offer the loudness target (Off, the named −14 / −16 / −23 LUFS
choices, Own… with LUFS and ceiling fields), remembered with the last settings. The finished render SHALL show a
Loudness block: integrated loudness against the target and its tolerance, true peak against the ceiling, LRA with
what it means, each channel, and what normalization did, each row coloured by its norm (green within, amber near,
red beyond); with no target the block SHALL say where one is chosen and still colour a true peak over 0 dBTP and a
silent or lop-sided channel. A red row SHALL also be written to the render log. The meter panel SHALL carry a
"Listen as delivered" toggle beside the fader, remembered. With the finished window open and nothing moving the
program SHALL request no repaint.
Why: T14 — "на цифры вообще внимание не обратишь такие … оформить это получше надо"; rules 16, 19, 23, 27.

#### Scenario: From choosing a target to a coloured report by mouse
- **WHEN** the harness opens Render settings, chooses "−14 LUFS · −1 dBTP · online video", renders a project whose right channel is silent, and reads the finished window; then reopens the window
- **THEN** the job's options carry −14/−1; the report shows the integrated row green against "target −14 ± 0.5", the true peak row against "ceiling −1.0", the Channels row red "the right channel is silent", the gain and the limiter line; the render log holds the red row; the reopened window still shows the chosen target
- **PATH** File → Render… → the Render settings window: Audio → Loudness target "−14 LUFS · −1 dBTP · online video" → Render… → the save dialog → Save → the progress window shows "Measuring sound", then Video and Audio → Done → the Loudness block: "−14.0 LUFS · target −14 ± 0.5" in green, "−1.0 dBTP · ceiling −1.0" in green, "Channels: right channel silent" in red, "gain +5.2 dB · limiter took 0.1 LU" → the log row in red → close → File → Render… → Audio shows "−14 LUFS · −1 dBTP · online video"
- **TEST** t4136 (`src/apps/kt-app/src/layout_tests.rs`)

#### Scenario: Listen as delivered from the meter panel
- **WHEN** the harness turns on "Listen as delivered" on the meter panel and plays, then turns it off
- **THEN** the switch reads "measuring…" until the measurement lands, then the player applies the stage; off, the player is as before; the switch state survives a restart
- **PATH** the meter panel under the preview → click the "Listen as delivered" toggle beside the fader → it reads "measuring…" → it lights → Space → the meters move at the target's level → click the toggle → it goes dark → the meters show the mix as edited
- **TEST** t4136 (`src/apps/kt-app/src/layout_tests.rs`), the engine half t4139
