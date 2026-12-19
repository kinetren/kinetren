# Design: one-scrollbar

## D1. Class walk: every scroll bar of the program

| Place | How it scrolls | Its bar before | After |
|---|---|---|---|
| Media bin, Diagnostics, window bodies (`window_body`), welcome panes, the Guide, render dialog, notices, picker gallery, crash window | egui `ScrollArea` (17 places) | the style's | unchanged |
| Timeline rows (`tl_scroll`) | the program's own (rows of different heights, `TlGeom`) | hand-painted, its own colours | `widgets::paint_scrollbar` |
| Toolbar slid row (`tb_scroll`) | the wheel, with fades (`tb_fade`) | no bar, by design (U10) | unchanged |
| Node editor canvas | pan, no bar | none | unchanged |

The timeline keeps its own scroll: its rows are laid out by `TlGeom` (prefix sums of mixed heights, a gutter and a
ruler that do not scroll), which a `ScrollArea` does not model. Only the look is shared.
