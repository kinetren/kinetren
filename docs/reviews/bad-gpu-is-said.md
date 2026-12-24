# Review: bad-gpu-is-said — f9fe7a7b0f3877d10f3eee5d795c18abc4b8652f on orch `4fee7153` (the refusal of a card without DirectX 12/Vulkan before anything loads; rows 1366–1368, 1371) — 2026-12-24, 09:20

Reviewer: spec. Scope: the order of 09:13; eight commits, twenty files, +1264/−54 — refuse.rs's pure decision, the run()'s door, the DXGI FFI by name, the registry's
driver, `gpu_say`'s system box, the supervisor's verdict, the old eframe folder's removal, live-coverage's exemptions. Nothing was built or run — the stand r10
(Intel HD 4000, Win10 19044; the build 09f50f17, and f9fe7a7b adds only the test) is the orchestrator's: the dialog at +0.34 s naming the card and the driver, the
journal's two lines, 15–16 MB peak (the old path 2–3.4 GB), the supervisor's exit 3, no crash window, no new AppData folder, no Windows events. The four document
guards rc 0 in my tree.

**Verdict: merge-ok f9fe7a7b.** The r8/r9 death is explained and cured (the vtable through the object's first word), the refusal's path never indexes the answers,
the driver's absence is said and not garbled, the rows are five-celled and honest about "the stand is the orchestrator's". The items (а)–(в) of the order are not
defects — they are the named next steps. Three small words.

## The refusal's path by reading

- **The decision is pure and unit-tested on Linux** (t4930): `decision(os_windows, answers, door)` — Linux never refuses, the door `KT_GPU_ALLOW_GL=1` walks past,
  WARP marked is not an answer, empty answers → `NoAdapter`, WARP-only → `WarpOnly`. `reason`'s two strings are the journal's and the telemetry's `gpu_reason`.
- **The door in `run()`** stands before eframe: enumerate → decide → journal "decision: refused" → the card and the driver **never indexed from `answers`** (the
  comment names the crash-over-index-out-of-bounds; the card comes from DXGI, the driver from DXGI/registry/answers) → the kind by what DXGI named → `gpu_say::show`
  → `exit(EXIT_GPU_REFUSED)`. The journal, `tele_journal`, and the dialog are told before the box blocks.
- **The DXGI FFI** — `LoadLibraryW("dxgi.dll")` + `CreateDXGIFactory1` with IID_IDXGIFactory1 laid byte-wise (the GUID's mixed fields); **the vtable through the
  object's first word** — `*(factory as *const *const *mut c_void)` — then slots as pointer-sized: EnumAdapters1 = 12 (IUnknown 3 + IDXGIObject 4 + IDXGIFactory 5
  → index 11… the file's comment walks the chains as dxgi.h declares them), GetDesc = 8 on the adapter. The r8/r9 death (`0x20007d0 in no module`) was the cast
  without the read — `add(12)` on the OBJECT walked its field at +0x60; the cure is in `09f50f17` and the stand's r10 proves the walk on real silicon. GetDesc
  (not GetDesc1) because DESC1's Flags would sit over the halves of a DriverVersion DESC does not have. The WARP filter (vendor 0x1414 or the name) returns None —
  the dialog never names the Basic Render Driver as the card it refuses.
- **The driver**: dxgi_name carries None by design (the review's point 4 — DESC has no DriverVersion; `Some((name, ""))` would silence the chain — the fix
  `0e9f0f62`); `driver_version_from_registry` walks the display class's `00NN` keys for DriverDesc == card → DriverVersion, `cchName` counting the null (point В),
  HKEY_LOCAL_MACHINE by the exact C cast. The stand read `10.18.10.4252` for the HD 4000.
- **`gpu_say`**: the words from the catalogues (five files, `[gpu]` title/no_dx12/no_adapter/no_driver/journals), the view by what DXGI named, one `show` door —
  the system's `MessageBoxW` on Windows, stderr on Linux; the crash window's death reuses the crash texts. The supervisor classifies exit 3 as `Verdict::Refused`
  and passes it through (`EXIT_GPU_REFUSED = 3`; no clash: Clean 0, signals 128+n, the rest are codes).
- **`journal::remove_old_eframe_folder`** removes the old eframe folder only when it is empty or holds an empty `data` — anything else is left and counted in the
  journal; the Linux test plants the folder and asserts both ways. live-coverage: `ron` joins the extensions (the crash window's storage name), and the literal app
  ids are exempted as folder names, not places — named with the row; `UNTOUCHED_LIMIT` stays 80, the moved ratchet comment stands.
- **t4939** is `#[test]` above `#[cfg(all(test, windows))]` — the orchestrator's patch; Windows-only ("does not die", None legal: the CI's first adapter is WARP;
  under wine None on both lines alike — the red is proven only by the real machine, r8/r9).

## Words

- **W-1 (the seam, for the merge order).** The call at the refusal point is a TODO marker (`app.rs:3707`) — when it lands (after telemetry-start-at-launch's
  merge), the same commit must add `"telemetry::send_refused("` to t887's allow-list, raise `DOORS` ("app.rs", 15 → 16) and `MAX_DOORS` 16 → 17: the list does not
  carry the entry yet (its comment says the door "joins with the change bad-gpu-is-said"), and the merge would red t887 otherwise. Named in both reviews.
- **W-2.** A `WarpOnly` machine's dialog: `dxgi_name` filters WARP → None → the kind falls to `answers.first()` — the WARP answer — and the dialog names
  "Microsoft Basic Render Driver" as the card. It is the truth of the enumeration, but the words "This card will not run the program: Microsoft Basic Render
  Driver" read as if the card were the fallback. A third wording for the WarpOnly case (`reason` already says it) — later, not this push.
- **W-3.** `remove_old_eframe_folder`'s `only_empty_data` treats a folder holding ONE entry named `data` as ours only when that `data` is empty — a person's file
  named `data` (not a folder) inside makes `read_dir` fail → `false` → left in place. Correct direction; no word.
- (а) the telemetry call's marker, (б) the temporary dictionary keys, (в) the unextracted `com_slot`/t4940 — the order's own named next steps, not defects; t4939's
  Windows-only red is the real machine's, as said.

## Not verified — what a run would tell

The runner (the CI's Windows job now exercises t4939 and the door on WARP-only runners — `windows-test` may pass where it was green before: WARP answers exist
there, so `decision` refuses and the job's earlier stages… the job runs the tests, not the editor: no effect on the job's result); the dialog on a machine WITH a
card — nothing to refuse; the owner's stand r10 is the proof this push stands on.
