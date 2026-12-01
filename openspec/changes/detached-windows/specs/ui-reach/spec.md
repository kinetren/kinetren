## ADDED Requirements

### Requirement: A tool window can live outside the main window in the program's own style
Every tool window of the registry, the project settings and the render's progress SHALL offer a detach button in its title row; detached, it SHALL be an OS
window without the system's decorations, drawn with the shell's own title row, theme, cross and Esc behaviour,
its body the same as inside; the same button, or dropping its title onto the main window, SHALL dock it back.
Whether a window kind is detached and its size (and its position where the platform gives one) SHALL be kept in
the machine's settings, not the project. A detached window SHALL repaint only when its own content or input
changes, never because the main window plays. The questions (save on close, the name prompts, the recovery
offer) SHALL stay over the main window (the owner's Q66 a). On Wayland a window SHALL detach too, its place the
system's (Q67 a).
Why: the owner, v26.10 W2 — "за пределы основного окна, без потери производительности, и с полностью тем же стилем".

#### Scenario: Detach the effects window and play
- **WHEN** the effects window is detached, moved, a parameter changed in it, the project played for five seconds, the program restarted, and the window docked back with its button
- **THEN** the window stands outside the main window with the program's title row; the parameter change shows in the preview; during play the detached surface presents no frame while its chain is static and the main V-fps equals the run without it; after the restart it opens detached at its size (and place on X11); docked, it opens inside
- **PATH** double-click an event → the effects window → click the detach button in its title → the window becomes a separate window → drag its title onto the second monitor → drag a slider → the preview changes → Space → plays at full rate → restart the program → open the effects window → it opens outside → click the dock button → it returns inside
- **TEST** t3901, t3901b (`src/apps/kt-app/src/reach_tests.rs`), t3902 (`src/apps/kt-app/src/window_fill_tests.rs`), t3903, t3903b (`src/apps/kt-app/src/idle_tests.rs`), live scenario `detached`
