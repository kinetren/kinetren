# Proposal: space-hold-steady

## Why

The owner, kkt-26.12.07 line 7 (J5, verbatim in `docs/ktprompts/kkt-26.12.07.txt`): "к пробел/ctrl+пробел не хватает
какой-то возможности отключить ускорение, может с shift например".

What the build does today, read from the code (`app.rs` `tick_space_boost`, `on_space_released`,
`space_boost_eased`; `docs/guide/shortcuts.md` lines 14–18):
- a tap of Space plays or pauses;
- Space HELD past 0.3 s plays and RAMPS the speed up to 4× over five seconds (eased in); from pause it plays only while
  held and stops where the picture got to; during playback the release decays back to the base speed;
- Ctrl+Space held plays BACKWARD, ramping the same way.

So "the speed-up" is the hold's ramp, the same in both directions, and there is no way to hold without it. The
person's use is "show me this spot while I hold the key" at the speed they set. The ramp then runs past what they wanted
to see. The play rate itself (the speed strip, J/K/L) is not involved: a tap never ramps.

## What Changes

- **Shift turns the ramp off.** Shift+Space held plays at the base speed for as long as it is held, and Ctrl+Shift+Space
  plays backward at the base speed. From pause the release stops where the picture got to. During playback the release
  leaves the base speed, with nothing to decay.
- **Shift pressed during a ramping hold stops the ramp where it is.** The speed stays at what it reached until the
  release, which then decays as now. That makes "speed up to about 2× and look" possible.
- A tap with Shift is a tap: play or pause, the double tap stops at the region start.
- The transport machine owns Shift+Space and Ctrl+Shift+Space in every style, as it owns Ctrl+Space. The key dialog
  shows them as taken, so no style can give them to another command.
- The speed strip shows the held speed (1× or the frozen value) while the hold lasts, as it shows the ramp now.
- `docs/guide/shortcuts.md`: two rows. F-TL-014's verdict records the extension.

## Capabilities

### Modified Capabilities

- `transport`: the space bar hold gets a steady form with Shift.

## Impact

kt-app only (`app.rs` `SpaceEdge`, `SpacePress`, `tick_space_boost`; `controls.rs` `holder`), the guide, the catalogs
(the status line's hold hint), F-TL-014. No model, file or engine change. Tests t4455–t4457 (spec-features' fifth block).
