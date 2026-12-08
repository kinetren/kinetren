---
id: F-TL-001
title: Ripple — an edit that shifts everything to the right
status: done
priority: A
cost: L
category: timeline/trimming
editors: [vegas-pro-2026, premiere-26, resolve-21, fcp-12, after-effects-26]
we_have: yes
crates: [kt-model, kt-app]
invariants: [3]
ui_rules: [4, 13, 16, 17, 19, 20]
round: null
point: change ripple-and-trim-modes
tests: [t3415, t3416, t3417, t3418, t3419, t3420, t3421, t3422, t3423, t3424, t3431, t4239, t4240, t4241]
depends_on: []
checked: 2026-12-08
---

# F-TL-001 — Ripple — an edit that shifts everything to the right

## Essence

The editor cuts a piece out of an interview, and the tail of the film slides left by itself, with no gap and no manual dragging of forty events. Ripple is not a separate "delete and shift" command but a PROPERTY OF AN EDIT: while it is in effect, ANY length change (trimming an edge, deleting, inserting, changing speed) moves everything to the right of the edit point. The form of this property differs: a global mode (Vegas), a lock on a track (Premiere), a pair "normal operation / ripple operation" (Resolve), or the only editing model (FCP), but the meaning is the same.
Hence three faces of one thing: ripple delete (cut, and the gap closes), ripple trim (pull an edge, and the tail moves), ripple insert (insert, and the tail makes room; this is also the difference between an "insert" edit and an "overwrite" edit). The price of the mode is that it changes the edit OUTSIDE the visible screen: you edit minute 03:00, and everything up to 40:00 moves.

## Who has it and how

| Editor | Version | What it is called | How it works |
|---|---|---|---|
| VEGAS Pro | 2026 | Post-Edit Ripple / Auto Ripple | TWO ways, and this is Vegas's main difference from all the others. (1) Retroactively: make a normal edit, then press `F`; "Press F after an edit to ripple the affected tracks, press Ctrl+F to also ripple markers, keyframes, and envelopes. To ripple everything after an edit, press Ctrl+Shift+F". The same menu is `Edit \| Post Edit Ripple`. (2) As a mode: the Auto Ripple button on the toolbar (`Ctrl+L`) with a drop-down arrow for choosing the type. There are exactly three types, a closed list: "Affected Tracks" (events, keyframes and envelopes on the tracks where you edited), "Affected Tracks, Bus Tracks, Markers, and Regions", "All Tracks, Markers, and Regions". The triggers are listed by name: "Adjusting an event's length by trimming, slip-trimming, sliding, or time stretching", "Moving events", "Cutting events", "Pasting events", "Deleting events". In Auto Ripple mode the outline of the selected event and the cursor turn RED, and this can be turned off with a checkbox in `Options \| Preferences \| Editing` |
| Adobe Premiere | 26 | Ripple Delete (`Shift+Delete`), Ripple Edit Tool (`B`), Sync Lock | The scope is set not by a global mode but by a **Sync Lock** switch in the header of EACH track (not to be confused with Track Lock: that forbids editing altogether, while this only controls participation in the shift). A track with sync lock on moves along with an edit on any other track; with it off, the track stays put. In addition, the `B` tool, separate from the mode, performs a ripple trim in one gesture with no mode at all. A known complaint: an edit on a track with sync lock OFF still moves the tracks with sync lock ON (see "What users say") |
| DaVinci Resolve | 21 | Ripple Delete, Trim Edit Mode (`T`), `Timeline > Ripple Timeline Markers` | Ripple is a property of the OPERATION, not of a mode: Ripple Delete has its own shortcut (`Shift+Delete`/`Shift+Backspace`) next to the regular Delete, and ripple trim is in Trim Edit Mode. Markers are moved out into their OWN toggle in the Timeline menu: "When checked, all markers to the right of a clip being ripple edited, trimmed, or ripple deleted will ripple to the left along with the rest of the Timeline". That is, by default markers do NOT move with a ripple, and this is a separate decision of the user, not part of choosing the scope. [NOT VERIFIED: the manual page for version 18.6 returned 404 when accessed directly; the text is taken from the index results] |
| Final Cut Pro | 12.3 | no mode, magnetic timeline | Ripple is not a switchable behavior but the model itself: "When you insert, trim, or move clips in the primary storyline, surrounding clips automatically move out of the way or snap together to avoid unwanted gaps and collisions". Sync is maintained not by a lock but by attachment: "When you move a clip in the primary storyline, all of its connected clips move with it, keeping your edit in sync". `Delete` is a ripple ("any clips to the right of the selection ripple to close the resulting gap"), and the non-ripple variant is on `Shift+Delete` (Replace with Gap). Insert: `W`, "all clips after the insertion point are moved later (or rippled) in the timeline to make room"; `D` (Overwrite): "No clip items are rippled forward, so the duration of your project remains the same" |
| After Effects | 26 | Ripple Insert Edit (button in the Footage panel) | Ripple exists by name and almost not at all in meaning: layers lie in parallel and have no neighbors on their track, so there is nothing to shift. The Overlay Edit / Ripple Insert Edit buttons live in the Footage panel and cut ONE layer at the CTI position, pushing its right half away. No scope, no sync lock, and no markers in the shift [NOT VERIFIED against the primary source: `helpx.adobe.com` does not open from this environment] |

## The trick behind it

**1. In Vegas, ripple is also a command AFTER THE FACT, not only a mode.**
The help describes two sections in a row: "Applying a post-edit ripple manually" and
"Applying a post-edit ripples automatically". In the first, the editor makes a normal
edit (the timeline behaves as usual, nothing moves), and then presses `F`,
`Ctrl+F` or `Ctrl+Shift+F`, and the shift happens as a separate deliberate action
with an EXPLICITLY chosen scope. This is not a convenience but a different model of
responsibility: the edit and its consequence are separated in time and in the key press.
The 2008 forum argument is exactly about this: "Because YOU can then control when the ripple occurs.
Suppose you do two edits. On one of them you want the events to all move…
Suppose on the other one you just cut out something and everything else didn't
need to move" (Edward Troxel). The marketing feature list has a single
word "ripple", and from it one cannot guess that there is a safe retroactive twin, which
half of the veterans use.

**2. The shift boundary is computed HORIZONTALLY, from the edge of the edited event, not
vertically along the line of the cut.** Hence the whole disaster "ripple broke my sync",
and it happens not when the mode is off but when the edit is not perfectly aligned.
A forum formulation (Bill Binder, about Vegas, but the mechanism is general): "I've found
this behavior to be caused by the clips that you THINK are all completely lined
up in sync exactly together ARE ACTUALLY NOT… If you had clips that weren't
aligned, and you slid the clip that started later, the clips that started
earlier would not ripple". A single frame of mismatch between video and audio, and on ripple
the video moves while the audio stays: not a "glitch" but a direct consequence of the fact that
"to the right" is computed separately on each track. This is exactly what Sync Lock in Avid/Premiere was designed for: it turns such an edit not into a silent
drift but into a REFUSAL ("When I try with sync locks on, it obviously gives me the system error
sound").

**3. The same key in the two most-used editors does opposite things.**
In Premiere `Delete` leaves a gap, `Shift+Delete` is a ripple. In Final Cut it is exactly the reverse: `Delete` is a ripple, and `Shift+Delete`
(Replace with Gap) is the way to KEEP the gap. Muscle memory when switching
between them breaks sync silently and in both directions, and there is no setting that
would align them. The third variant is Resolve, where both operations are split into
different menu items, and markers are moved into a third, independent toggle `Timeline >
Ripple Timeline Markers`.

## Pros

- **Retroactive ripple (Vegas `F`) does not need a mode at all.** The edit does
  exactly what the user reached for; the shift is a separate command with its own
  key and its own choice of scope. The class of defects "forgot that the mode
  was on" does not exist with this approach by construction, not by attentiveness.
- **Scope is a closed list of three values, not a set of checkboxes.**
  "Affected Tracks" / "...Bus Tracks, Markers, and Regions" / "All Tracks,
  Markers, and Regions" are three states of one button. The user cannot assemble
  a non-working combination, and their choice fits entirely in a tooltip.
- **Sync Lock is a property of the TRACK, not of the operation.** So "the music bed
  never moves" is configured once for the whole job, instead of being remembered
  before every deletion.
- **FCP's magnetic timeline removes a whole class of editing mistakes: the gap in the picture.**
  Since ripple is a model and not a mode, "an empty frame accidentally left between
  cuts" simply does not arise; to get a gap you have to ASK for it with an
  explicit Replace with Gap command.
- **Ripple insert is three-point editing in its pure form.** You set in/out on the
  source and an insertion point on the timeline; the length is taken from the
  source, and the tail makes room by itself (`W` in FCP). Without ripple the third
  point is meaningless: the length would have to be set as a fourth point.

## Cons

- **The mode changes what is not visible.** The edit is made zoomed in on the current second, while
  the consequence lands at the fortieth minute. This is not "inconvenient" but structural: the feedback is physically
  off-screen, and the mistake is noticed several edits later, when
  undo no longer helps.
- **"Scope" means three different definitions across four editors, and the habit cannot be carried over.**
  Vegas: the ripple type is global (three states).
  Premiere: a per-track lock. Resolve: a property of the specific operation plus a separate
  toggle for markers. FCP: not configurable at all. The same gesture gives
  four different results.
- **The per-track lock is asymmetric, and this is where people get caught.** In Premiere, an edit on a
  track with sync lock OFF still moves the tracks with it ON: to cut a piece
  of music, one has to switch off the lock on ALL the other tracks, that is, temporarily
  dismantle the protection of the whole project for the sake of a single edit.
- **Markers do not move by default, and this is only half right.** A marker "insert title here" is
  tied to a FRAME of the source and must move; a marker "end of act one" is
  tied to running time and must not move. None of the five editors can
  tell them apart, so the decision is placed in a
  global toggle that is the wrong one each time.
- **FCP's price for having no mode is the loss of explicit layout.** A gap
  left on purpose (a place for a plan not yet shot) in the magnetic model
  is expressed by a special placeholder object, and all the orchestration of "what is attached to what"
  moves into connected clip relations instead of a simple "where it lies".

## What users say

> I always leave "Auto Ripple" turned OFF and, if I want to ripple, use the
> Post Edit Ripple options. I've found things are safer that way.
> — Edward Troxel, 13.12.2008, https://www.dvinfo.net/forum/what-happens-vegas/139549-bugs-auto-ripple.html

> The biggest issue is, when you're working on along timeline and you're zoomed
> in to the current section, you can't see what's happening further down. If
> it's accidentally turned on, you can mess things up pretty bad.
> — Mike Kujbida, 14.12.2008, https://www.dvinfo.net/forum/what-happens-vegas/139549-bugs-auto-ripple.html

> i've made those mistakes in the past, moved something then carried on editing
> the 5 mins later it's like WTF has happened
> — Paul Kellett, 14.12.2008, https://www.dvinfo.net/forum/what-happens-vegas/139549-bugs-auto-ripple.html

> When I try with sync locks on, it obviously gives me the system error sound.
> When I turn sync locks off and perform this edit, my audio for the rest of
> the show loses sync.
> — Bryan Roberts (about Avid Media Composer), 25.04.2013, https://creativecow.net/forums/thread/is-it-possible-to-perform-this-ripple-edit-while-n/

> Try using Ripple Delete to cut out a middle section of music on a track where
> Sync Lock is disabled. You'll find it's impossible without disabling Sync
> Lock on all other tracks - which defeats the purpose of the feature.
> — TheEditWolf, 05.05.2025, https://community.adobe.com/t5/premiere-pro-discussions/sync-lock-not-respected-during-ripple-delete/m-p/15305272

> I've found this behavior to be caused by the clips that you THINK are all
> completely lined up in sync exactly together ARE ACTUALLY NOT.
> — Bill Binder, 18.12.2008, https://www.dvinfo.net/forum/what-happens-vegas/139549-bugs-auto-ripple.html

Separately, it is valuable that the vendor ITSELF considers the mode dangerous: in the Vegas 2026
help, the red cursor is explained with the words "These indicators will help you avoid
accidentally making ripple edits when you've forgotten that you are in Auto
Ripple mode" — that is, the indicator exists not for looks but against a
specific, known class of errors that the manufacturer is aware of.

## How it fits Kinotrain

CAPABILITY: openspec/specs/ui-timeline/

Done as `kt_model::ripple_plan` (one boundary tick on every track, one reel, identities kept) behind the post-edit ripple (Edit › Ripple after the edit, F, Ctrl+Shift+F) and the auto-ripple toolbar button (off → affected tracks → with markers and areas → all), red while armed; a move never ripples.

## Estimate

| What | Answer |
|---|---|
| Volume | **L** — a whole round. Stages: (1) the shift operation in the model with a scope of action and the order of phases relative to `restore_handles`; (2) ripple versions of delete/trim/insert on top of the existing `delete_region`/`punch_out_region`/`trim_group_*`/`paste_block`; (3) reference entities — markers, named areas, morphers, cameras — plus commands for `foreign` and `timeline_end`; (4) UI: a three-position button, the retroactive command, the red indicator, the hints |
| Where the main work is | `kt-model` (`ops.rs` — the operation and the scope; `model.rs` — commands for `foreign`/`timeline_end`), `kt-app` (`toolbar.rs` — the button after the loop example; `timeline.rs` — the indicator and gestures; `app.rs` — `delete_action`/`punch_out_action`). `kt-engine`/`kt-gpu`/`kt-fx` are not touched at all |
| Project format | not touched: the mode and the scope are in `UiState` under `skip_serializing_if`, old files stay byte-stable |
| Tests that will have to be written | the shift moves exactly what is to the right, and in one undo step; the A/V pair does not move twice (`MoveClip` moves the group); a transition at the junction of two moved neighbours SURVIVED, and `reconcile_transitions` did not fire; markers/areas/morphers/cameras moved by the same delta and `MorpherEvent::ref_windows` gives the same windows as before the edit; a shift of a batch of markers does not fail on `MarkerExists`; ripple along a track with `foreign` is a refusal with a clear error (rule 16), not a silent drift; ripple and `restore_handles` in one batch give the expected length; with `overlap_layers` the shift boundary does not create a crossfade by itself; a harness test in `layout_tests.rs` for the three-position button and the red indicator; an `i18n` test for the new menu strings |
| Depends on | nothing blocks it. F-SPD-001 (speed ↔ length) must use THIS mode and not create its own |
| Breaks compatibility | no |

## Verdict

We take it — priority A: without ripple, editing a dialogue or an interview turns into
manual dragging of the tail after every edit, and this is the only operation from "what we do not have" that the editor
works around dozens of times an hour.

We take the **Vegas form and both halves at once**: first the retroactive
command (`F`/`Ctrl+F`/`Ctrl+Shift+F` after a normal edit), then
the auto mode with a three-position button and a mandatory red indicator.
The retroactive half is cheaper, useful in itself, and does NOT ENTER
into conflict with rule 20 at all — which means it can go out as a separate stage
before the mode.

We make the scope a closed list of three values, as in Vegas, and not
per-track locks, as in Premiere: for us the sync of the A/V pair is held by the link group,
`MoveClip` moves it as a whole, and there is no point in repeating someone else's asymmetric protection
(the TheEditWolf complaint, 2025). A separate decision that the user will have to
make: for us the third state ("…markers and regions") is
not a matter of taste, but a condition of correctness of the morpher layer in the `Marks`/`Areas` modes,
because it addresses targets by name with a window taken from the reference.

We do NOT take the FCP magnetic model (ripple as the only behavior): it is
incompatible with the legal overlaps of `overlap_layers`, introduced at the user's
direct request, and with rule 20 in its literal wording.

Change `ripple-and-trim-modes`, implementation-ready 2026-11-24: Ctrl+F is Find in every style, so the post-edit ripple is F (track) and
Ctrl+Shift+F (all); slip is Shift- or Alt-drag (Alt alone is taken by window managers); a locked track stays and is named; a
ripple acts in one reel.

## Sources

- https://cdn.borisfx.com/borisfx/Documentation/vegas/2026/en/content/topics/7-edit/post_edit_ripple.htm — official help for VEGAS Pro 2026: the three ripple types by name, the list of triggers, `F`/`Ctrl+F`/`Ctrl+Shift+F`, `Ctrl+L`, the red indicator and the checkbox that turns it off (2026-09-07)
- https://help.magix-hub.com/video/vegas/22/en/content/topics/7-edit/post_edit_ripple.htm — the same page in the Vegas Pro 22 help; the wording matches (2026-09-07)
- https://www.dvinfo.net/forum/what-happens-vegas/139549-bugs-auto-ripple.html — the thread "Bugs? Auto Ripple", December 2008: why veterans keep Auto Ripple off, and the drift mechanism with imperfect alignment (2026-09-07)
- https://creativecow.net/forums/thread/is-it-possible-to-perform-this-ripple-edit-while-n/ — Avid Media Composer, April 2013: sync lock turns an edit that breaks sync into a REFUSAL with an error sound (2026-09-07)
- https://creativecow.net/forums/thread/auto-ripple-not-affecting-all-events-in-my-timelin/ — Vegas, June 2013: "some events did not move" turned out to be the selected type "affected tracks only" (2026-09-07)
- https://community.adobe.com/t5/premiere-pro-discussions/sync-lock-not-respected-during-ripple-delete/m-p/15305272 — Premiere, May 2025: sync lock is asymmetric, the workaround is to switch it off on all tracks (2026-09-07)
- https://support.apple.com/guide/final-cut-pro/intro-to-the-magnetic-timeline-verb8fcfc133/mac — FCP: clips part and close up by themselves, connected clips move with their anchor (2026-09-07)
- https://support.apple.com/guide/final-cut-pro/remove-clips-from-projects-verc5d34129/mac — FCP: `Delete` ripples, `Shift+Delete` (Replace with Gap) keeps the gap and the connections (2026-09-07)
- https://support.apple.com/guide/final-cut-pro/insert-clips-ver4e2eff6/mac — FCP: insert (`W`) ripples forward and cuts the clip under the cursor (2026-09-07)
- https://support.apple.com/guide/final-cut-pro/overwrite-clips-ver4e30026/mac — FCP: overwrite (`D`) does not ripple, the project length does not change (2026-09-07)
- https://community.adobe.com/t5/after-effects-discussions/these-two-button-options-ripple-insert-overlay-edit-are-not-showing-in-my-footage-window/m-p/13791419 — the Ripple Insert / Overlay Edit buttons in AE live ONLY in the Footage panel (2026-09-07)

**Honest about gaps.** `helpx.adobe.com` (the Premiere and AE help) does not open from this
environment — `proxy refused the connection` — so the Premiere and After Effects rows rely on the official Adobe community and
secondary sources. The Premiere shortcuts (`Shift+Delete` — Ripple Delete, `B` —
Ripple Edit Tool) and Resolve (`Shift+Delete`/`Shift+Backspace`, `T` — Trim
Edit Mode) are taken from
secondary sources (ledet.com, filmora, shortcutkings) that agree
with one another, but have NOT been checked against the official help. The wording `Timeline > Ripple
Timeline Markers` was found in the index results for a mirror of the official Resolve 18.6 manual
(`steakunderwater.com/VFXPedia/__man/Resolve18-6/`), but a direct request for the page returned 404 — the fact is marked `[NOT VERIFIED]`,
to be checked against the Resolve 21 manual in the next wave. `reddit.com`, `web.archive.org` and
`discussions.apple.com` are unavailable, the `WebSearch` budget is exhausted — searching went
through direct queries to Yahoo. None of the five editors was run live.

**Code checked by grep** over the working tree at commit `0732ea8` (branch
`threed`): `src/libs/kt-model/src/ops.rs`, `src/libs/kt-model/src/model.rs`,
`src/libs/kt-model/src/project.rs`,
`src/apps/kt-app/src/{app,timeline,toolbar}.rs`.
