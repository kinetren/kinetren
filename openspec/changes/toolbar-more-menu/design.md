# Design: toolbar-more-menu

## D1. The class: a popup under the hints or past the window's edge

The mechanism has two halves. (1) The live hint is painted on `LayerId(Foreground, "status-hint")`, a layer egui
knew as no area: it is painted in no promised order, in practice last, over every popup. (2) A menu anchored at the
bottom row opened DOWN onto the status line. Walked:

| Popup | Under the hints before | Past the edge | After |
|---|---|---|---|
| The toolbar's "⋯" menu | yes (opened down) | yes in a narrow window (one row of every group) | opens up, wraps, inside the window |
| Context menus at the timeline's bottom rows (`context_menu` at the pointer) | yes, near the status line | no (egui constrains an area to the screen) | over the hint (D2) |
| Combo boxes under the preview (rate, size, quality, conform) | no (open down into the timeline) | no | unchanged |
| The effects picker gallery | no (a window's popup, above the bottom) | no (`min_scrolled_height`) | unchanged |
| The status line's own bell menu | opens up already | no | over the hint (D2) |

## D2. The hint as an area

`draw_status_hint` shows an empty `Area("status-hint")` at Foreground every frame and paints the live hint on its
layer. An area shown every frame never comes back to the top; a popup is moved to the top when it opens, so it
stands over the hint. The resting line stays under the windows (`under_windows`).
