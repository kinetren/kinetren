# What the owner set aside for later

Every item he marked "for the future", "later", "future", "someday" or left as a draft, with its line, so that he can say "go" to
any of them by its number (F1…). His words are whole, or cut with "…" where the item runs on (the line has the rest). Written 2026-11-25 by spec-features on `3f1f9e6b`; nothing here is a claim to build.

States: **designed** — the change is ready, "go" starts it. **needs a design** — "go" starts a note and a design first.
**answered** — he already said go elsewhere; the row is here so that it is not asked twice. **his** — something only he does.
Size: S under a day, M a few days, L a week, XL weeks.

| # | Where | His words | State | What "go" starts | Size |
|---|---|---|---|---|---|
| F1 | `kkt-26.11.10b.txt` line 14 (K9) | "A request for the future - datamosh must be able to place keyframes by hand, not only as now with a set cadence; in other effects such a rule will have to be introduced too." | designed | `datamosh-hand-keyframes` (the "other effects" half is the gate rule of its D4: the dropouts of VHS Tape and the hash of `glitch_blocks` get it when their own work is done) | S |
| F2 | `v26.10.txt` line 147 (K1) | "For the future - a correlator, i.e. searching the sources for certain sequences from another source/event, so as to generate the same automation keys there. Maybe also sync something from FL, dunno" | needs a design | a note and a change `av-correlator`: find a pattern's places in other media by sound and by picture, write keys or markers there; FL Studio's part is a file exchange he has not named | L |
| F3 | `v26.10.txt` line 148 (K2) | "searching smokers and such - for auto-blurring, so as to upload the video to the same youtube" | partly designed | following a patch is `point-tracker` (designed) with a blur; FINDING people who smoke needs a trained model: his rule "a neural matte may come later as an extra assist" stands; the download library carries models | L |
| F4 | `v26.10.txt` line 170 | "a midi keyboard, to throw in various moments from a source (we scatter marks on the source itself (not the event), and then play the sequence on the keyboard)" | needs a design | two designs: marks on a SOURCE (none today: markers are the project's) and MIDI input (a new dependency, its own thread) | L |
| F5 | `v26.10.txt` line 173 | "separately fruc_vulkan - framegeneration for 30->60fps" | note F-SPD-003 | optical-flow frames; he said "fruc_vulkan not yet" in R.49 too; its determinism across drivers (invariant 11) is the question | XL |
| F6 | `v26.10.txt` line 174 | "objectdetection/scene-description" | needs a design | with F3: one model runtime; today scene cuts are `edit-analysis` (designed) | XL |
| F7 | `v26.10.txt` line 175 | "an mcp server" | note F-EXT-002 (a script API, not this) | a server over the model's commands for an agent; security questions (it edits the project) first | L |
| F8 | `v26.10.txt` line 178 | "https://www.youtube.com/watch?v=nE5h_U-3LvE 67 niche plugins" | needs a look | each is to be compared with the catalogue (F-FX-007); needs the network | M |
| F9 | `v26.10.txt` line 179 | "https://www.youtube.com/watch?v=SqzbWQkb9mE jump edit, it seems it is done through time remap, and there is also the whipster, and somehow they are done in combo" | partly designed | `speed-ramp-presets` (Jump Cut, Bullet) covers the remap; the rest needs the network | S |
| F10 | `v26.10.txt` line 180 | "parallaxing - the basic crap from AE's first versions.." | partly built | Pan3d, cameras and `demo-concat` exist; custom shapes and real depth are `real-3d-groups` (designed, his B10) | — |
| F11 | `v26.10.txt` line 183 | "https://youtu.be/FYWBjUtYGc0?…&t=137 text blending, further on there are also three circles with shapes holding sources inside" | partly designed | blend modes of a track exist (R.62 B); a shape holding a source is a mask (R.63): a worked example, no design | S |
| F12 | `v26.10.txt` line 185 | "the homothety effect (background literally)" | designed | `droste` in `fx-buffer-and-relief` | S of it |
| F13 | `v26.10.txt` line 186 | "how the control of automation keys should look https://www.youtube.com/watch?v=oIiF85hKfVw" | needs a look | the video first; the lane's own work is `presets-everywhere` (questions open) | — |
| F14 | `v26.10.txt` line 187 | "an example of SaaS animations https://www.youtube.com/watch?v=VM6V-T1k3Js" | partly designed | `title-motion-slots` and `gen-*`; the video first | — |
| F15 | `v26.10.txt` line 189 | "bumpmapping https://www.youtube.com/watch?v=57fY0LeESQY" | designed | `relief` in `fx-buffer-and-relief` | S of it |
| F16 | `v26.10.txt` line 191 | "the buffer effect + blend levels: https://www.youtube.com/watch?v=DPm9RVpwOLQ" | designed | `trails` in `fx-buffer-and-relief` (stage B, after `shared-events`) | M |
| F17 | `v26.10.txt` line 192 | "blender imposter card for a kick-ass render (it is like a grid, only for 3d and not tied to the grid). by the way, the 2d grid must be untied from the hard grid" | half designed | cards in 3D are `real-3d-groups`' mesh; a grid that is not tied to its cells needs a design | M |
| F18 | `v26.10.txt` line 195 | "HDR10, and so on and so forth" | answered | `hdr-sources-to-sdr` (stages 1–4 ready, HDR out of scope until his word) | — |
| F19 | `v26.10.txt` line 197 | "a cool one for audio zoom https://youtu.be/rQEneWyi4nA?…&t=77" | designed | `edit-analysis` (a link from a sound envelope to the zoom) | — |
| F20 | `v26.10.txt` line 159 (TD1) | "as an example of a complex object system - I would LIKE, for instance, to write in the text generator some running line and set effects on one word, say, blur." | designed | `title-word-effects` | — |
| F21 | `v26.10.txt` lines 160–164 (TD2) | "also into the caption of falling letters on speed-up-slow-down, one could attach a fisheye effect …" | designed | `motion-driven-params` | — |
| F22 | `kkt-26.11.18b.txt` line 15 (U5) | "well, and also about the final render - somewhere there was a request for a cached final render - in the future the same cache logic would be used there, only one must search among the already rendered files … but that is for the future" | answered | `cached-final-render` (A16): its render window shows which files it reuses | — |
| F23 | `kkt-26.11.20.txt` line 14 (A9) | "point 1. but I do not really understand what it is about at all - write it down for the future so that I check it" | his check | C9 of `docs/owner-checks.md`, when `ripple-and-trim-modes` ships | — |
| F24 | `kkt-26.11.20.txt` line 19 (A11) | "and for the future - everything we download - must be moved and made architecturally as a kind of library, like plugins maybe, they too could then be downloaded. so make a plugin library." | designed | `download-library` stages 1–4; stage 5 waits for Q77 | — |
| F25 | `kkt-26.11.20.txt` line 35 (A24) | "The old ones reflect as before, the rest later (Recommended)" | partly designed | `geometry-fx-flex` is the Mirror; "the rest" — the audit of the other geometry effects is ranked rows in F-FX-007, built one by one | L |
| F26 | `kkt-26.11.20b.txt` line 24 (B11, `v26.10` P6) | "A separate project afterwards (Recommended)" | needs a design | exchange of layered scenes, after `wasm-plugin-host` is built | XL |
| F27 | `kkt-26.11.17.txt` line 8 (S7) | "A reference machine with an AMD iGPU? — Buy a mini-PC" | his | the nightly bench (review R1, R10) is ready to run on it | — |
| F28 | `v26.10.txt` line 152 (E1) | "… real 3d meshes with overlap … the parallax effect - I would like to do it with custom shapes too" | designed, answered B10 | `real-3d-groups` | — |

"Needs a look" needs the network; no item has been started. Open by his words alone: F1–F8, F11, F13, F17, F25, F26.
