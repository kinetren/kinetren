# Registry of the owner's list `kkt-26.11.20-channel`

Source — [`kkt-26.11.20-channel.txt`](kkt-26.11.20-channel.txt) (verbatim, his messages about the
project's YouTube channel, 31.10.2026 and 20.11.2026). Columns and states — as in
[`v26.10-index.md`](v26.10-index.md). The idea he had to state twice: every video of the channel is
made entirely inside Kinetren, so a production tool that is missing is a feature of the program.

## Registry

| # | Line | Claim (brief) | State | Address | Stage |
|---|---|---|---|---|---|
| C1 | 2–3 | videos for the project's YouTube channel; none made yet; something has to interest people | partial: the content plan `docs/youtube/content-plan.md` — every video a pair, the order follows what the program can do | docs/youtube/content-plan.md | channel-specs |
| C2 | 6–9 | the channel is for editors and users, in English; voice, music and titles, but he does not narrate himself; the content plan first | partial: the plan is written for that audience; the narration is the built-in voice of `speech-voiceover` | docs/youtube/content-plan.md | channel-specs |
| C3 | 12 | the essence: the videos are made in this very editor — the first plan missed it | partial: the content plan's production gates (each gate a change); no outside tool in the production | docs/youtube/content-plan.md | channel-specs |
| C4 | 15–16 | text-to-speech must be made inside the program itself | no: feature, note F-TXT-010, change `speech-voiceover` (the voice gives the transcript of `subtitles-and-text-editing` its words and times) | openspec/changes/speech-voiceover | channel-specs |
| C5 | 19 | the program changed a lot since 31.10 and no video was made — the plan must be brought up to date | partial: the gaps re-checked against the code of 20.11 (export settings and presets, shapes and plates, real VHS/Datamosh/Camera ISP are done; captions, formats, ripple designed) | docs/youtube/content-plan.md | channel-specs |
| C6 | 22 | recording the program's own window is cancelled for now | future: cancelled by the owner on 20.11.2026; UI footage waits for his word | — | — |
| C7 | 22 | everything else becomes specs | partial: design-only changes `speech-voiceover`, `loudness-target`, `save-frame`, `chapters-from-markers`, `edit-versions`; his questions in `docs/owner-checks.md` | openspec/changes | channel-specs |
| C8 | 23 | each video as a short YouTube reel AND an extended version, both narrated, not only silent shorts | no: feature, note F-PRJ-001, change `edit-versions` (two cuts of one project); the pairs in the content plan | openspec/changes/edit-versions | channel-specs |
