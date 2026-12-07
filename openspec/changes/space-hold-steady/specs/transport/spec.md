## ADDED Requirements

### Requirement: Shift holds Space without the speed-up
Shift held at the PRESS of Space SHALL make a hold play at the base speed for as long as it is held, with no boost; with
Ctrl+Shift it SHALL play backward at the base speed. Its release SHALL do what a ramping hold's release does: from
pause it pauses where the picture got to, out of reverse it returns to forward base speed, during forward playback it
leaves the base speed. A Shift+Space tap SHALL be a tap (play/pause, the double tap stops at the region start). Shift
pressed DURING a ramping hold SHALL stop the ramp at the speed reached, until Shift or Space is released; the release
of Space then decays from that speed. The speed strip SHALL show the held speed while the hold lasts. The transport
SHALL own Shift+Space and Ctrl+Shift+Space in every style, so the key dialog lists them as taken.
Why: the owner, kkt-26.12.07 line 7 (J5): "к пробел/ctrl+пробел не хватает какой-то возможности отключить ускорение,
может с shift например". A held Space ramps to 4× over five seconds in both directions, so "look at this spot while I
hold" ran past the spot.

#### Scenario: Shift+Space held from pause plays at the set speed and stops on release
- **WHEN** paused at 10 s with the base speed 1×, Shift+Space is held 3 s and released; separately Ctrl+Shift+Space the same
- **THEN** while held the player's rate stays 1× (−1× with Ctrl) at every frame; the playhead stands about 3 s later (earlier with Ctrl) and the transport is paused; the speed strip showed 1× (−1×) while held
- **PATH** paused at 00:00:10 → hold Shift+Space → after a moment the picture plays at normal speed and does not speed up → release → it stops where it was
- **TEST** t4455 (`src/apps/kt-app/src/layout_tests.rs`); live `space_hold`

#### Scenario: Shift during a ramping hold keeps the reached speed
- **WHEN** playing at 1×, Space is held; after 2 s Shift is pressed and held 2 s more; then Space is released
- **THEN** the speed rose for 2 s, then stayed at the value it reached (within one frame's step) while Shift was held; after the release it decays to 1× as from any boost
- **PATH** playing → hold Space → the speed strip rises → press Shift → the strip stops rising → release Space → it comes down to 1×
- **TEST** t4456 (`src/apps/kt-app/src/layout_tests.rs`)

#### Scenario: The transport owns Shift+Space in every style
- **WHEN** each of the six control styles is chosen and its holder is asked for Shift+Space and Ctrl+Shift+Space; a Shift+Space tap is pressed while paused
- **THEN** every style answers the play command for both chords; the tap plays, a second quick tap stops at the region start
- **PATH** Preferences › Layout & Controls style › Choose… → the key list shows Shift+Space under Play/Pause as the transport's own
- **TEST** t4457 (`src/apps/kt-app/src/layout_tests.rs`)
