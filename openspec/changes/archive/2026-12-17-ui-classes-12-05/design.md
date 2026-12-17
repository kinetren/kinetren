# Design: ui-classes-12-05

## D1. Every window moves (H15, item 30)

egui's `Window::anchor` fixes a window: four windows (render settings, search and two others) could not be moved, the
render settings over the compliance markers it lists. The shell turns an anchor into a pivot and a default position:
the window first appears there and is the person's after. Class walk: every `.anchor(` site goes through the shell
(t921), so all four are fixed at once; t3754 drags every registry window by its title toward the screen's middle.

## D2. A control's width and its choices (H14, item 32)

"As in the preview" grew the switch beside the preview quality to 122 points (egui's combo is 100); its list stopped at
1/4 while the preview offers 1/16. The switch shows "Auto"; the list and the hint keep the full name; `CopyMode` gains
`Eighth` and `Sixteenth` (Auto's search goes down to 1/16 too). Class walk: the toolbar's combos (quality, rate, size,
pitch) stand at the combo width with their longest choices; the render window's are cards that fit their column
(t3593). t3755 holds the switch at every choice in five languages, and its list.

## D3. A long job says its progress and what holds it (H27, з10, item 35)

The analysis lane is `Background`: it pauses while the project plays or a render runs, and the window said nothing; its
bar had no number. `analysis_bar` writes the percentage and, when held, why (`analysis_held`) on the bar itself — a line
under it went into the fitted window's scroll. The program loudness window measures through the same lane and shows the
same bar while it measures. Class walk: the render window's progress names its phase and frames; the FFmpeg download
its bytes and speed; the copies' making its frame on the card; the follow of a wand (wand-follow, not built) will take
`analysis_bar`.

## D4. A result list belongs to its scope; a finding is never a dead end (H16, H17, items 39 and 28)

The render window's Compliance card listed the edit's lint (picture-check D6: the edit as it stands) over the whole
project, with no word that no render had run: "gap: 299 frames of black" outside the region read as a render's result.
It now lists the findings within the render's range (`render_span`: the region unless "whole") under a line that says
what the list is. A finding can be ignored (`Workspace::compliance_ignored` per project: its check and start; its
marker goes); Clear markers stands beside Mark all and in a compliance marker's menu, with Resolve (the marker goes and
the finding is ignored). Class walk: Diagnostics' list and the render's own findings take the same list widget, so
Ignore and Clear markers stand in all three.

## D5. Enter applies a one-purpose field; a note reads whole (H33, H18, item 37)

`widgets::one_purpose` sets the multi-line return key to Ctrl+Enter and `enter_applies` reads a plain Enter by the key
event's own modifiers (the frame's modifier state lags the event, t1672). The marker's note applies on Enter; the
title's text gives up its focus (its edits apply as typed). Class walk: single-line fields already apply on Enter
(names, timecode, values); the formula field applies on Enter; the two multi-line fields of the program are these two.
A hovered marker's note stands whole and wrapped under its flag (the status line keeps its one line, rule 10).

## D6. Esc undoes the newest state (H32, item 36)

`escape_action` weighs the frame the region or the selection last changed (`marks_since`) against the frame the
window on top first appeared (`window_shell::first_frame`): the newer goes first. Before, any window went before any
region.

## D7. A text says what is not seen; a button what it does (H29, item 33)

**The mechanism**: a line written for the author's sake — what the person sees anyway, or what the program plans to do
some day — standing where the person reads, while what he cannot see (an empty place, what a button does) goes unsaid.
**The walk** (2026-12-06): every always-shown text of the catalog, section by section — each section is a window or a
panel's own text (`[bin]`, `[guide]`, `[track]`, `[loudness]`, `[ffmpeg]`, `[fxsrc]`, `[win]`, `[welcome]`, `[prefs]`,
`[render]`, `[settings]`, `[masks]`, `[mrph]`, `[fx]`, `[trn]`, `[tl]`, `[search]`, `[diag]`, `[pcache]`, `[lessons]`) — read
for three things: the self-evident, a plan said as a state, an empty place with nothing in it.

| Text | Where | Verdict | Why |
|---|---|---|---|
| "The guide pages are in English" | Guide | **removed** | the pages show their language themselves |
| "Track properties are static: curves over timeline time are coming in a separate round" | track window | **removed** | a plan of the program's, not something the person can act on |
| "FFmpeg {0} is not supported yet" | FFmpeg window | **reworded**: "is not supported (6, 7, 8 and 9 are)" | "yet" promised work; the useful fact is which versions are |
| "{0} is a composition: its picture cannot be read as a source yet" | effect source pick | **reworded**: "…cannot be a source; pick an event or a track" | the same plan; the useful fact is what to pick instead |
| "empty — drop media files on the window" | media bin | **kept, laid out** as the place it names (a dashed frame, an icon, centred words) | the owner: useful, to be laid out properly |
| "Program" under the meters | meters column | **renamed** to "LUFS…", on: "LUFS" over the stage's gain in dB | it said nothing until pressed (the opposite problem); spec-features' B1: a gain is labelled in its own unit |
| "Nothing yet" (notices) | notices window | **kept** | an empty window with no line reads as one still loading |
| "No named areas yet: select a band and save it", "No named ranges yet: mark one with M…" | morpher's targets | **kept** | an empty list that says how to make its first item: the person cannot see that |
| "No masks yet: pick a tool and draw on the picture" | masks list | **kept** | the same: the way to the first mask |
| "Nothing is published yet: right-click a parameter label…", "This generator is not on the timeline yet…", "This composition is not placed anywhere yet…" | published parameters, generator form, bin | **kept** | each names the gesture that fills the place |
| "loudness not measured yet", "nothing recorded yet", "No recent projects yet", "No cache folders yet" | bin card, diagnostics, welcome, preferences | **kept** | a state of the data, not a plan; without it a blank reads as broken |
| "Put this window back inside the main window" | detached window's button hint | **kept** | a hover hint (rule 10), not an always-shown label |

The guard (t3759): a deny-list over the English catalog (the source of every translation) for the self-evident and plan
phrases found here; the empty bin's words inside their place, centred; the program button's off and on texts, whole in
its button at the column's narrowest, in all five languages. Grouped media move by the group's frame only; a card of a
group dragged in the bin says so in the error style (rule 16, spec-features' B4); the frame stops at the edge as one
(the delta clamped by the group's top-left).

## D8. The Guide's search (H1)

**The mechanism**: the search was a substring over every block in page order — one letter matched every section, nothing
was ranked, the words were not marked, and a page could not be searched. **Decided** (F-HLP-023 "Inside the program"):
words, not a substring (two characters, or one ideograph — a CJK sign is a word); a section holds every word; ranked
by weight (a word in the heading 8, a match at a word's start 2 and inside one 1, capped per word, the whole phrase 10,
the section a found "I want to…" entry opens 12; What's new at half: it mentions everything once); cut at a dozen; a
line of the section around the first word; the words marked in the list and on the opened page (a thread-local mark set
around the Guide's drawing — the welcome window and the lessons draw the same blocks unmarked); the page's own find field
(n of N, Enter, Shift+Enter, arrows) scrolls to the block of the current match. The answer is memoized by (query,
language): the entries are ranked on their translated text (spec-features' B3), so a hover frame lays the list out
without searching. **Rejected**: stemming and synonyms (a few dozen sections; the curated index carries the person's
words).
