# Registry of the owner's list `kkt-26.11.29`

Source — [`kkt-26.11.29.txt`](kkt-26.11.29.txt) (verbatim: his answers of 29.11.2026 to Q74, Q68, Q69, Q66, then twelve
remarks and a TODO). Columns and states — as in [`v26.10-index.md`](v26.10-index.md).

## Registry

| # | Line | Claim (brief) | State | Address | Stage |
|---|---|---|---|---|---|
| E1 | 4 | Q74: tying the title-ducking to one event kind (Text) is a narrowing of the program, unacceptable; no agent offers such options again | no: rule recorded (`docs/user-feedback.md` 2026-11-29, `docs/orchestrator.md`); change `auto-ducking-by-role` redesigned without any event kind | spec-features | 25 |
| E2 | 5 | Q74: "only what is marked" is the minimum; design it as the person would want it: as simple as possible, nothing narrow | no: feature, change `auto-ducking-by-role` (revision: marks on anything, plus what makes marking trivial) | spec-features | 25 |
| E3 | 6 | Q68: taking a curve/preset/chain from another event asks every time: a copy or a link | no: feature, change `presets-everywhere` (Q1 c) | spec-features | later |
| E4 | 7 | Q69: built-in preset sets for everything | no: feature, change `presets-everywhere` (Q2 b) | spec-features | later |
| E5 | 8 | Q66: the tools, the project's settings and the render's progress stand outside the main window; questions stay over it | no: feature, change `detached-windows` (Q1 a) | spec-features | later |
| F1 | 11 | several selected events cannot be dragged onto other tracks with the mouse | done `timeline-gestures-f1-f5` (found-defects 1008), t3750, live `timeline_gestures` | executor (small-change lane) | 25 |
| F2 | 12 | ⚠ repeat of kkt-26.11.01b B10: a region with Ctrl+C/Ctrl+V copies the whole event instead of the region with its events | done `timeline-gestures-f1-f5` (found-defects 1009), t3105, live `timeline_gestures` | executor (small-change lane) | 25 |
| F3 | 13 | Ctrl+X (and the cut he names) does not cut a region to paste it elsewhere | done `timeline-gestures-f1-f5` (found-defects 1010), t3751, live `timeline_gestures` | executor (small-change lane) | 25 |
| F4 | 14 | an event with a fade cannot be extended: the edge does not drag | done `timeline-gestures-f1-f5` (found-defects 1006), t3748, live `timeline_gestures` | executor (small-change lane) | 25 |
| F5 | 15 | a fade cannot be brought to zero (on a text generator); it depends on the zoom: only the last zoom step allowed it | done `timeline-gestures-f1-f5` (found-defects 1007), t3749, live `timeline_gestures` | executor (small-change lane) | 25 |
| F6 | 16 | Ctrl+Z in an automation curve undoes all his steps there at once | no: defect → `automation`, `ui-controls` | executor fx-graph | 25 |
| F7 | 17 | after leaving a composition, Play runs through the loop region: it does not loop | done composition-timeline (found-defects 987, t3631, live `nest_timeline`) | executor mosh-sharp | 25 |
| F8 | 18 | markers of the main project show inside compositions, and markers set in a composition show in the project (at its start) | done composition-timeline (found-defects 986, t3632, live `nest_timeline`) | executor (small-change lane) | 25 |
| F9 | 19 | the motion-source choice in Datamosh (own / track above / below) and the like elsewhere is cheap and crude; propose a proper one | no: design, no note yet: a reconnaissance note and options for him | spec session | 25 |
| F10 | 20 | effects in the graph with several outputs (an audio band split whose components chain on); the example of how filters should be built in general | partial: `fx-graph-outputs` (F-CMP-007): declared outputs, the band split and the sound parts, the greenscreen's matte, dots wired by mouse; t4304–t4309, live `node_graph_outputs`; linear phase, Merge of N, channels and the band view to come | executor (graph lane) | later |
| F11 | 21 | the "⋯" of the folded toolbar: the hints of the lower right corner lie over the unfolded part; lift it, no rounded corners, it still does not fit a narrow window; why is "⋯" framed | no: defect → `ui-reach`, `ui-timeline` | executor fx-graph | 25 |
| F12 | 22 | the timeline's vertical scrollbar does not look like the media bin's: is it custom? | no: defect → `ui-controls` | executor (small-change lane) | 25 |
| F13 | 24 | TODO: time displacement at least (vertical gradient, slit-scan, footage as gradient), his video and the flong slit-scan list; maybe start the study of other effects from flong | future: note F-FX-020 (study only; flong read) | spec-features | studied 2026-11-29 |
