# Design: composition-timeline

## The mechanisms

- **F8 (986).** A marker is a field of the PROJECT. Entering a composition is a SWAP of content (`swap_reel`): events,
  transitions, layers, cameras, tracks, the overlap rule and the published handles. The markers, the named areas and the
  root's editing length were not swapped, so inside the composition the ruler read the root's, and a command added a
  marker to the root's list in the composition's time — near the project's start.
- **F7 (987).** `enter_nest` and `leave_nest` set the model's region (`set_region`) and never told the player
  (`on_region_changed`); the loop flag stayed the root's. Inside, the player looped the project's region in the
  composition's time; Esc inside clears the (empty) region and tells the player there is no loop; back outside the model
  drew the project's region while the player held none.

## Decisions

- `Sequence.markers`, `Sequence.areas` (written only when not empty), `Sequence.timeline_end` (never written: it holds the
  root's while the composition is entered); `swap_reel` swaps them. Commands need nothing: they edit the reel one stands in.
- The region and the loop are conveniences outside undo: the app keeps the root's in `NestStep` (with `loop_on`) and
  each composition's in `KtApp::reel_regions`; both doors give them back and tell the player.
- Format 10 by content (`has_reel_marks`); a project without them is written byte for byte as before. OTIO: dropped,
  recorded in "What OTIO export loses".

## The class walk: what belongs to one timeline and is read or written as the project's

| Place | Before | After |
|---|---|---|
| events, transitions, layers, cameras, tracks, overlap rule, published handles | swapped | unchanged |
| markers, range markers | the root's everywhere | the timeline's (986) |
| named areas (the morpher's references by name) | the root's everywhere; a layer inside cannot refer to them (`MorphRefInsideSequence`) | the timeline's |
| the editing length (`timeline_end`) | the root's inside | the root's swapped out |
| region, loop | the model's set, the player's not; the loop flag the root's | each timeline's, the player told (987) |
| playhead | translated by the instance | unchanged |
| selection, view (start, zoom, scroll), the band | kept per context (`NestStep`, `reel_bands`) | unchanged |
| punch-out | acts on the region of where one stands | follows the region |
| the ruler's origin | the reel's zero, not a wall (R.58) | unchanged |
| lane heights (`UiState.lane_heights`, by row) | the root's inside | **found, not fixed**: a row's height inside is the root's row's of that number |
| marker notes (format 5) | the root's | count the compositions' too |
