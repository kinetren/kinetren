---
id: F-UI-012
title: Tool windows outside the main window, in the program's own style
status: done
priority: B
cost: M
category: ui/input
editors: [vegas-pro-2026, premiere-26, resolve-21, fcp-12, after-effects-26]
we_have: yes
crates: [kt-app]
invariants: [12]
ui_rules: [13, 22]
round: null
point: change detached-windows
tests: [t3901, t3901b, t3902, t3903, t3903b]
depends_on: []
checked: 2026-11-20
---

# F-UI-012 — Tool windows outside the main window, in the program's own style

## Essence

An effects window, the morpher window or the track window is pulled off the main window onto the second
monitor or beside it, keeps working at the same speed, looks like the program (its own title bar, the same
theme), and comes back with one gesture. Next launch it opens where it was left.

## Who has it and how

| Editor | Version | What it is called | How it works |
|---|---|---|---|
| VEGAS Pro | 2026 | floating/docked windows | every window (Video FX, Trimmer, Preview) can float as its own OS window or dock; layouts remember positions [NOT VERIFIED live] |
| Adobe Premiere | 26 | Undock Panel / Floating panels | any panel undocks into a floating window with the app's chrome; workspaces remember them [NOT VERIFIED live] |
| DaVinci Resolve | 21 | dual-screen layout | a second monitor layout; few panels float freely [NOT VERIFIED live] |
| Final Cut Pro | 12 | second display for viewer/browser | panels move to a second display as a whole area, not freely [NOT VERIFIED live] |
| After Effects | 26 | Undock Panel | every panel undocks into a floating window [NOT VERIFIED live] |

## The trick behind it

**1. A floating window is a second OS surface, and its cost is its repaint, not its existence.** An undocked
panel is free only if it repaints when ITS content changes; a toolkit that repaints every child window with the
main one doubles the cost of every playing frame on a software rasterizer.

**2. "The same style" means the program draws the title bar.** With the OS's decorations a floating panel looks
foreign; the editors draw their own chrome and ask the window manager only for the move and resize.

## Pros

- A second monitor holds the effects and the morpher while the main window keeps the timeline and preview.

## Cons

- Wayland gives no global positions: a floating window cannot be put back exactly where it was.
- Each extra surface is a presentation per frame when it repaints.

## What users say

The owner, `docs/ktprompts/v26.10.txt` line 65: "the fx windows and the other windows must not be limited to the application's main
window, one wants to push them out beyond the main window, without losing performance, and with fully the same
style of the window itself."

NO QUOTES: no web access in this spec session (2026-11-20). The search would be the editors' forums and r/premiere, r/davinciresolve, r/VEGASPro for the feature by its name in the table; the editor rows are [NOT VERIFIED] for the same reason, and the next wave verifies them live.

## How it fits Kinotrain

Built as a property of the window shell (`window_shell.rs`): a deferred viewport per detached window, drawn by the
window's own site through the app's lock, repainted only when its stamp moves. The design, the walk and the class
table are in `openspec/changes/detached-windows/design.md`. Invariant 12, UI rules 13 and 22.
CAPABILITY: openspec/specs/ui-reach/

## Estimate

| What | Answer |
|---|---|
| Scope | M |
| Where | kt-app `window_shell.rs` (detach as a shell property), the app settings store |
| Project format | none (placement is the machine's) |
| Tests | detach/dock round trip; Esc and cross; repaint counts per surface while playing |
| Depends on | nothing |
| Breaks compatibility | no |

## Verdict

Take it as a property of the window shell: any tool window of the registry can be detached into an OS window
drawn with the program's own title bar and theme, docked back by a button or Esc, its placement remembered in
the machine's settings, and a detached window repaints only when its content changes.

**Done** (change `detached-windows`, 2026-12-01): the 16 windows the owner named (Q66 a) detach into DEFERRED viewports
(an immediate one is painted with every frame of the main window — design rev 2), drawn by the same site code; the
questions stay over the main window; on Wayland the system places them (Q67 a). A detached effects window over a
still chain paints nothing while the project plays (t3903, live `detached`); one showing an automation graph follows
the playhead (t3903b).

## Sources

- `docs/ktprompts/v26.10.txt` line 65 (W2); registry `v26.10-index.md` W2.
