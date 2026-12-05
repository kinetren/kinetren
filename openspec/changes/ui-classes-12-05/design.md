# Design: ui-classes-12-05

## D1. Every window moves (H15, item 30)

egui's `Window::anchor` fixes a window: four windows (render settings, search and two others) could not be moved, the
render settings over the compliance markers it lists. The shell turns an anchor into a pivot and a default position:
the window first appears there and is the person's after. Class walk: every `.anchor(` site goes through the shell
(t921), so all four are fixed at once; t3754 drags every registry window by its title toward the screen's middle.
