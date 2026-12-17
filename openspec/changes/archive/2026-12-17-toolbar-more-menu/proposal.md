# Proposal: toolbar-more-menu

> The owner's remark kkt-26.11.29 F11 (line 21), the orchestrator's order. found-defects 930. Test t3279, live `window_fill`.

## Why

"три точки которые раскрывают свернутый тулбар - на разворачиваемой части тулбара накладывается подсказки из
правого нижнего угла - нужно поднять тулбар.. скругления убрать.. и если окно прям узенькое - то эта свернутая
часть тулбара по прежнему не вмещается в окно. И кстати - нафига эти точки обнесены рамочкой..".

## What Changes

- The "⋯" is a frameless button; its menu opens UP over the row (top-end, then top-start or top), with square
  corners, as wide as the window allows, the groups wrapping into rows.
- The status line's live hint is drawn on an AREA egui orders and shows every frame, so every popup opened later
  (this menu, a context menu at the bottom, a combo box) stands over it; before, a layer egui did not know was
  painted over everything.

## Capabilities

- `ui-timeline`.
