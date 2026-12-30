# Spec Delta

## ADDED Requirements

### Requirement: The picture's corner line says a state that stands on the frame on screen
Over the picture, at its lower left, the preview SHALL have one corner line — the place and the style of a running
frame save's — for a state that stands ON THE FRAME ON SCREEN and has a cause the picture itself cannot show. It SHALL
stand exactly while that state stands on that frame, in the state's colour (the error colour for an impossibility,
rule 16), elided to the picture's width with its whole text on hover, and a click SHALL go where the state has a place
to go. With a running frame save both SHALL stand, the corner line above the save's. Several lines SHALL stack, three
at most. It SHALL cover no more of the picture than its own strip, SHALL ask no wake and no frame of its own, and
nothing SHALL be written there for a moment only: nothing that names a cause may flash. The detached preview has it
as it has the frame save's chip. Its probe is `preview.wand_state`; its first tenant is a wand's loss, stop and refusal
(wand-follow D10).
Why: the owner, kkt-26.12.20 C33 — "твое вот это СТРОКА - она блядь где появится? на один микрокадр который монтажер не
увидет никогда?"; a state is shown where the person looks, for as long as it stands (`docs/user-feedback.md`,
2026-12-20). `lost-device-words` put the causes of NO picture where Loading is written; a state over a picture that IS
shown needs a place of its own, and the frame save's chip is that place (checklist 13: an already occupied spot; 35: a
state that stands over the picture while its job runs).

#### Scenario: A lost wand's line over the picture
- **WHEN** a following wand is lost at frame F and the playhead stands at or past F; then before F; then a frame save runs while the line stands; the line is wider than the picture; the line is clicked
- **THEN** the corner line stands at the picture's lower left in red with the loss's time and what to do; before F no line stands; with a running frame save both stand, the wand's above; a wide line is cut with an ellipsis and whole on hover; a click moves the playhead to F
- **PATH** play the event past the frame where the object leaves → over the picture's lower corner a red line stands: "Lost at … — put a key where the light changed, or widen the tolerance" → hover it → the status line repeats the whole sentence → click the line → the playhead is at the frame of the loss → step back before the loss → the line is gone
- **TEST** t4819, t5440–t5443 (`src/apps/kt-app/src/mask_tests.rs`), planned live scenario `wand_states`
