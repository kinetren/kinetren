# Proposal: composition-timeline

## Why

The owner, kkt-26.11.29 F7 and F8: after leaving a composition Play runs through the project's loop region; the
project's markers show inside a composition, and a marker set inside shows in the project, at its start. Found-defects
986, 987.

## What Changes

- What belongs to a timeline is each timeline's: a composition holds its own markers and named areas (`Sequence`, swapped
  with the root's when it is entered, as its events are), and its own region and loop (kept by the app per composition).
- Entering and leaving a composition tell the player the loop of the timeline it now plays.
- The file is format 10 when a composition has markers or areas of its own; the `.otio` export drops them (a row in
  "What OTIO export loses").

## Capabilities

### Modified Capabilities
- `compositions`: two scenarios (t3631, t3632); `project-format`: the format-10 requirement.
