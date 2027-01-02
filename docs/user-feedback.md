# History of the user's requirements

The primary source on WHAT the project owner asked for and HOW he phrased it.
`openspec/specs/<cap>/` answers the question "which defect and which test closed it",
the crates' `AGENTS.md` — "how to write code now"; this file answers the question
**"what the user wanted and why the decision is exactly this"**.

## Rules of keeping it (mandatory for agents)

1. **Read BEFORE working.** Before changing UI/behaviour, check whether this place was discussed earlier. If a limit, mode or view was set by a direct request — it must not be changed without a new request.
2. **Write IMMEDIATELY.** A new round of remarks → first record the list here, then fix. Answers to clarifying questions are recorded here too — they are the decisions. **In English** (owner, 2027-01-02: everything in the repository is written in English; the verbatim-wording rule is retired — the formulation is recorded as a faithful English translation, the pointer — the claims file and its item id — kept exact, so the original wording stays reachable through it).
3. **Mark repeats.** If an item repeats — put ⚠ and the number of repeats: a repeat means the rule was not written down or was written weakly.
4. **Reference the closure**: the test number and/or the spec scenario.

## Cross-cutting requirements (must not be violated)

| Requirement | The user's formulation | Where it is enshrined |
|---|---|---|
| System FFmpeg | "no own build of FFmpeg and no plugins" — only runtime dlopen of the system one | invariant No. 10 of the root AGENTS.md |
| In-process export | without an external `ffmpeg` binary, without temporary files | invariant No. 9 |
| Tests are mandatory | every engine change — with a regression autotest; do not weaken tests 1–111 | root AGENTS.md, openspec specs |
| UI no worse than C++ v1 | "the UI must be professional" | apps/kt-app/AGENTS.md |
| UI is made FOR THE USER | "UI/UX is made FOR THE USER, and you are making it for who-knows-whom, and I have to label everything" (R.8 item 17) | checklist in apps/kt-app/AGENTS.md |
| A remark = a CLASS of problems | "I often write 1–2 examples, and in the program there are many similar places" (R.8 item 17); 2026-11-07 "THEY MUST BE CONSIDERED AGAINST THE OTHER SUBSYSTEMS/CASES/PLACES" | checklist, section "How to read remarks" |
| Do not waste space | "DO NOT WASTE SPACE… instead of spawning an empty line across the whole screen — you can neatly write text in the space already allotted on the screen" (R.12 item 4) | checklist item 13 |
| Check what the user runs | "so you are not checking a damn thing you do. DOUBLE-CHECK" (R.12, after "I took the build from debug") | rule of the finish: `scripts/finish.sh` + version in the report |
| Check in a maximized window | "you have to check in a maximized window, not the way you do — in a small one" (R.13) | `scripts/ui-probe.py`, test t85 with `maximized` |
| Do not squeeze what was not asked about | "the media widget IS SQUEEZED BY WIDTH FOR THE THIRD TIME ALREADY" (R.13 item 4) | the rule "a class of problems ≠ squeeze everything", a comment at the limit in the code |
| Ask right away | "if something is unclear — better ask me right away" (R.8 item 17) | checklist |

## Rounds

No rounds are kept. Until 2027-01-02 this file held 31 rounds (R.4–R.72, from September 2026) and the dated
entries after them; they left by the owner's order ("no history — to the trash; what is worth keeping is in the
specs"). A rule won in them stands in the checklist of `src/apps/kt-app/AGENTS.md` or in a spec; his claims and
their states are in `docs/ktprompts/`. A round tag in a comment or a checklist item ("R.12 item 4") names the
round a rule came from, nothing more. A new round of remarks is written here, under this heading, by the rules above.
