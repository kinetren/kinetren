## ADDED Requirements

### Requirement: Slowed is the event's speed without a reverb
The built-in effect Slowed (id `slowed`, category Time stretch) SHALL be the time warp alone: a signed `rate` (−32…32,
zero a freeze frame) and the video `frames` mode, consumed by the same host warp as Slowed+Reverb, so at equal rate the
two SHALL consume the same material and give the same sound when Slowed+Reverb's mix is 0. Its kernel SHALL be a
pass-through with no state and no tail. An event SHALL have at most one own speed slot: adding Slowed where Slowed+Reverb
already sets the speed (or the reverse) SHALL be refused, naming the slot that sets it. The pitch SHALL follow the speed.
Why: the owner, kkt-26.12.07 line 6 (J4): "one could brute-force it by just throwing slowedreverb with different rates and reverb
off, but better to just make a separate slowed effect".

#### Scenario: Slowed sounds as Slowed+Reverb with the reverb off
- **WHEN** a 440 Hz sine event is rendered once with Slowed at rate 0.5 and once with Slowed+Reverb at rate 0.5, mix 0
- **THEN** both are 220 Hz and equal within `AudioTol`; both consumed exactly rate·duration; the Slowed slot reports no tail
- **TEST** t4464 (`src/libs/kt-engine/tests/fx.rs`)

#### Scenario: One speed per event
- **WHEN** Slowed is added to an event whose own chain holds Slowed+Reverb
- **THEN** the command is refused with no change, and the error names the Slowed+Reverb slot
- **PATH** double-click an event with Slowed+Reverb → the effects window → add Slowed from the picker → the status line in red: the speed is already set by Slowed+Reverb
- **TEST** t4465 (`src/libs/kt-model/tests/stretch.rs`)
