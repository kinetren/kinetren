# Review: bad-gpu-is-said — f9fe7a7b0f3877d10f3eee5d795c18abc4b8652f on orch `4fee7153` (the refusal of a card without DirectX 12/Vulkan before anything loads; rows 1366–1368, 1371) — 2026-12-24, 09:20

Reviewer: spec. Scope: the order of 09:13; eight commits, twenty files, +1264/−54 — refuse.rs's pure decision, the run()'s door, the DXGI FFI by name, the registry's
driver, `gpu_say`'s system box, the supervisor's verdict, the old eframe folder's removal, live-coverage's exemptions. Nothing was built or run — the stand r10
(Intel HD 4000, Win10 19044; the build 09f50f17, and f9fe7a7b adds only the test) is the orchestrator's: the dialog at +0.34 s naming the card and the driver, the
journal's two lines, 15–16 MB peak (the old path 2–3.4 GB), the supervisor's exit 3, no crash window, no new AppData folder, no Windows events. The four document
guards rc 0 in my tree.

**Verdict: merge-ok f9fe7a7b.** The r8/r9 death is explained and cured (the vtable through the object's first word), the refusal's path never indexes the answers,
the driver's absence is said and not garbled, the rows are five-celled and honest about "the stand is the orchestrator's". The items (a)–(c) of the order are not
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
  `0e9f0f62`); `driver_version_from_registry` walks the display class's `00NN` keys for DriverDesc == card → DriverVersion, `cchName` counting the null (point C),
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
- (a) the telemetry call's marker, (b) the temporary dictionary keys, (c) the unextracted `com_slot`/t4940 — the order's own named next steps, not defects; t4939's
  Windows-only red is the real machine's, as said.

## Not verified — what a run would tell

The runner (the CI's Windows job now exercises t4939 and the door on WARP-only runners — `windows-test` may pass where it was green before: WARP answers exist
there, so `decision` refuses and the job's earlier stages… the job runs the tests, not the editor: no effect on the job's result); the dialog on a machine WITH a
card — nothing to refuse; the owner's stand r10 is the proof this push stands on.

## Re-check — the branch after the telemetry merge, tip `55baf1bf` (six commits on `f9fe7a7b`) — 2026-12-24, 11:28

**merge-ok `55baf1bf`.** The five asks of the order of 11:25, checked at the tip:

- **(1) The seam's schema.** `app_refused {gpu_reason, gpu_adapter, gpu_driver}` stands in SCHEMA (`telemetry.rs:312`) beside `app_first_frame`; the delta was
  refreshed against the MERGED main spec (`e6d40e90`) — the spec carries the allow-list entry (`…app_crashed, app_refused: the keys of their requirements`) and the
  whole requirement "The GPU refusal is its own event" (`specs/telemetry/spec.md:1235-1249`): once per process, from `send_refused(reason, adapter, driver) -> bool`,
  at the refusal point BEFORE the dialog, nothing of the refusal riding `app_started` (b70070de's intermediate keys superseded, said), the same bounded `send_now` by
  key, mirror, thread and budget, `$session_id` this launch's.
- **(2) W-1 — taken exactly.** ONE call, `app.rs:13702`, before the `kind`'s construction (`:13706`) and `gpu_say::show` (`:13718`); the kind takes CLONES now
  (`card.clone()`, `driver.clone()`) — the Windows target's E0382 cured in `a057a529`; the return is not checked, and the comment says so ("fire-and-forget — gone
  is gone"). The old second call is removed (`55baf1bf`: "the code lied twice where the REFUSED_SLOT silences the second send").
- **(3) The doors.** `DOORS [("app.rs", 15), ("render_dialog.rs", 1)]`, `MAX_DOORS = 17`, the allow-list carries `"telemetry::send_refused("` (`telemetry.rs:2595`);
  the tally counts only `telemetry::signal(` matches (`12878902`'s word: send_refused is a door by the allow-list, not by the signal tally) — the total 16 ≤ 17,
  every `telemetry::` touch outside the module starts with an allowed prefix. My W-1's numbers were by the signal tally — the author's correction is the right one.
- **(4) `com_slot`** extracted (`kt-gpu/src/lib.rs:317-330`, `#[cfg(any(windows, test))]` — compiled everywhere the tests run, so Linux holds the proof);
  `dxgi_name` calls `kt_gpu::com_slot(factory, 12)` and `com_slot(adapter, 8)`; **t4940** (`refuse.rs`) plants a 16-word object of POISON with a 16-slot table whose
  slot 12 differs, asserts slots 0/2/12 read the TABLE's entries, and demonstrates the wrong form reading the object's own word — the r9 death as a red-on-Linux
  test. My (c) taken in full.
- **(5) Row 1369** = orch letter for letter (`5b767aa3`, md5-checked by the orchestrator).

Her wine numbers on `a057a529` (2880: 2878 passed, 2 failed) name HER tests: t4936 (requires `adapter:` lines — wine's DXGI answers none: machine-dependent) and
t4938 (substitutes `XDG_DATA_HOME` while on Windows `eframe::storage_dir` goes through the known-folder API — red on any Windows, in `windows-test` too). The
return is ordered (`remove_old_eframe_folder_in(&Path)` over a given base, the explicit "adapters: none answered" line t4936 allows) — its commit I read by one
line after her wine. The merge order stands: she merges first, the stand r13 on her final tip, then fx-graph merges orch and lifts the absorb above her block.

## Re-check — the five commits to the final tip `358db5c3` — 2026-12-24, 12:20

**merge-ok `358db5c3`.** Each read at the tip:

- **`bf98a672`** — t4936 accepts the explicit line "adapters: none answered" beside the per-adapter lines (both honest: `journal.rs:897-899`); t4938 runs the removal
  over a GIVEN data home — the 10:22 word taken.
- **`29ea2acd`** — the product never rebuilds the old folder's path: `remove_old_eframe_folder` takes eframe's own answer, `old_eframe_folder_of` picks the FOLDER
  (Windows: the storage dir's parent; Linux: the storage dir itself), `remove_old_eframe_folder_in` removes over a given base — t4938's form.
- **`82f3e00e`** — the 11:44 patch verbatim: the layout is an argument (`old_eframe_folder_of(storage_dir, windows_layout)`); t4938 hands the app-id FOLDER the
  product hands over (an empty `data` inside → removed; a quite empty folder → removed; a file inside `data` or beside it → left); **t4941** without `cfg!` — four
  assertions over the two layouts on synthetic paths (Windows drops `data`, Linux keeps the app-id folder, both cross cases) plus the seam with the REAL eframe
  read where it answers. The old test's `cfg!(windows)` form was wine-red at `journal.rs:869` — proven.
- **`67e8bead`** — `notes.txt` joins the collector's exemption with the comment (a file the test writes into the temp folder and removes — a file name, not a
  place); `UNTOUCHED_LIMIT` = 80 untouched. The lesson's shape respected.
- **`358db5c3`** — the 12:12 patch verbatim + row 1371's half-line: `journal_gpu_facts` is called AFTER `start_run` (under this run's header, the call site's
  comment names the probe: a line said before it rides with the previous run's file into `.1`), one call `journal_gpu_facts(if cfg!(windows) {…} else {…})` at the
  place of `let _ = kt_gpu::adapter_facts()` — `journal_gpu_facts` now says "adapters: none answered" when the enumeration answers empty (the worst hour's word
  said, not skipped); the refusal path's lines stay ABOVE the header — a refused start never reaches the header, its lines are the file's tail, said in the
  comment. The docs stacked over `journal_gpu_facts` returned to their functions (D4 → `dxgi_name`, the dialog's view → the comment at its own `match`); the
  doubled `#[test]` pairs (journal.rs ×3, supervisor.rs ×1) are gone — checked by script at the tip, zero. Row 1371: five cells, the half-line named.

The refusal block keeps its order at the tip: `send_refused` → `kind` by clones → `show` → `exit(EXIT_GPU_REFUSED)`. Her numbers stand (Linux 6 of 6 with the
patch; wine 5 of 5, no `never used` warning); the chain r13 on this tip is running — the verdict enters the merge after their green.

## Re-check — the allowance `93099d8c` — 2026-12-24, 12:36

**merge-ok `93099d8c`.** The t1311 allowance is exactly the order: ALLOWED `("journal.rs", "eframe::storage_dir(", 3)` with the reason named at the line — the third
use is t4941's seam with the REAL eframe, a path that is read and compared, no file touched; the old pair's comment kept, `UNTOUCHED_LIMIT` and everything else
untouched (`app.rs`, `supervisor.rs`, `found-defects.md` byte-equal to `358db5c3` — checked). Her whole kt-app under Linux on this tip: 979 passed, 3 skipped,
`--no-fail-fast`; the six of the filter green on both sides (Linux and wine). The stand r13 runs on this tip — the verdict enters the merge after their green.

## Addendum — the r13 question answered by reading (the orchestrator's 18:06; the frames in r13v decide) — 2026-12-24, 18:12

- **The place is named by the probe itself.** PROBE 1 (after `tele_journal::record(Run)`, before `send_refused`) was not written, and the log holds `decision:` and
  `card:` — the main thread died between `journal::log(card:)` and the probe, i.e. **inside/at the `format!("gpu: refused: {why}; adapter: {card}")` that feeds
  `tele_journal::record(Run, …)`** — the AV's `<&str as Display>::fmt` is that format!'s own work. Both values are alive there (`why` is &'static, `card` a live
  String, built by `from_utf16_lossy` inside `dxgi_name`).
- **The two threads' shared mutable state on this path does not give the race.** `journal::log` from the main thread and the send thread serializes on the
  journal's queue Mutex (`Lines::st`), and `line_of` formats locals (the stamp is pure arithmetic, `text.replace`); the send thread's one line ("telemetry: not sent
  (401)") is formatted by `format!` in its own frame and queued the same way. `tele_journal::record` on this path is a NO-OP — `current()` is None (install never
  ran on a refused start) — so the tele_journal's Mutex state is not even touched by either thread here. The telemetry global is installed (`main.rs:177`) and
  read-only in this window (`global().session_id()` → owned String). The i18n global is touched by the main thread alone (`set_lang`/`tf!` happen after the death's
  place); the send thread never reads the catalogue.
- **So: «I do not see» on the race of two threads.** The AV inside `Display::fmt` of live strings points at heap corruption EARLIER, and the only writers of non-Rust memory
  before the death are the two WinAPI reads — `driver_version_from_registry` (buffers bounded: `RegEnumKeyW` with cch−1 of a 64-u16 array, `RegQueryValueExW` into
  512 bytes by the returned len) and `dxgi_name`'s desc (bounded by the 128-u16 field) — both careful by reading; the Windows-vs-wine difference is the CONTENT of
  exactly these. The r13v frames (which thread, which line of `app.rs`) decide; a re-read of the two WinAPI reads with sizes in hand is the follow-up if the frames
  land inside them.
- Note: the refusal's `tele_journal::record` being a no-op also means the refusal is invisible in the TELE journal (word W-2 of
  `telemetry-launch-consent-gate.md`).

## Correction — the journal tail is lost (the orchestrator's 18:27 wine proof) — 2026-12-24, 19:00

My 18:14 addendum said "the place is named by the probe itself" — **too strong, corrected.** The journal writes on a separate thread (`Lines`, the queue Mutex), and
everything queued in the last milliseconds before an exit or a death is lost — his wine proof: the no-key stand build kept ONE line ("decision: refused") although
the process passed `card:`, PROBE 1, 2, 6 and 7. So the unwritten PROBE 1 does NOT pin the place: "between `card:` and PROBE 1" stays the most likely, but the main
thread may have passed it and died later — in `send_refused`'s interior (`consent_allows` → `install_id_in` → `event_json` → the bounded send) or in
`gpu_say::show`'s text assembly. **The only step marker is the catcher's frames** (a synchronous write, no queue) — r13v decides.
- The re-read he asked: `send_refused` → `send_now` → `event_json` and `gpu_say::show`, for a `&str` format over a dangling pointer — **not seen**: on that path
  every formatted string is owned or 'static (`session` an owned String via `to_string`; `driver.as_deref()…` a temporary alive across the whole bounded call; the
  body an owned String MOVED into the send thread, which formats nothing further; the catalogue strings static; MessageBoxW takes an owned wide buffer). An AV in
  fmt of a live String still points at corruption earlier — the frames decide.
- The product finding is registered: the refusal path does not flush the journal before `exit(3)`. The cure exists as the journal's own bounded call —
  `journal::flush(Duration)` (`journal.rs:537` → `lines().flush(bound)`) before the exit — mosh-sharp's next return, together with my W-2.

## THE FINDING (22:24, urgent — redirects the r15n probe) — `DxgiDesc` is 8 bytes short of `DXGI_ADAPTER_DESC`

The local struct in `dxgi_name` (`app.rs`) has no `AdapterLuid` field: `description [u16;128] (256) + VendorId/DeviceId/SubSysId/Revision (16) + three SIZE_T (24)`
= **296 bytes**, while `DXGI_ADAPTER_DESC` on x64 is **304** — `LUID AdapterLuid` closes the type. `IDXGIAdapter::GetDesc` takes NO size and writes the full DESC
unconditionally — **every call writes 8 bytes (the AdapterLuid) past the local**: stack corruption of `dxgi_name`'s frame, on every Windows machine, at every refusal.
**This explains the r13 crash's `self = rcx = 0x315ff2` exactly**: the overflowed 8 bytes ARE the AdapterLuid — LUIDs are allocated sequentially, LowPart a small
number (0x315ff2 = 3,237,874, HighPart 0), read as a 64-bit pointer → unmapped → `mov (%rcx),%rax` → AV. The garbage fmt self IS the AdapterLuid. The mechanism
across builds: the WRITE happens at every GetDesc; the VICTIM (which stack slot neighbours `desc`) is the compiler's frame layout — r10c was lucky (padding/inert),
r13/r14 hit a live slot the later dialog assembly reads as its fmt self. Wine clean — another codegen/layout (or wine's GetDesc writes less). A RELEASE-build
defect too, and it CAME WITH THIS BRANCH (dxgi_name is this branch's code).

**The cure (one line + one test):** the last field `adapter_luid: [u32; 2]` (unused — the buffer becomes the real 304 bytes) + a const assertion
`size_of::<DxgiDesc>() == 304` (a plain Linux test holds it). The r15n confirmation: the AV should sit in `Display::fmt` whose self = 0x315ff2, and the WRITE of the
LUID should be inside `dxgi_name`'s frame, before its return. Row 1366/1373's story gains the line: "GetDesc wrote 8 bytes (AdapterLuid) past the local struct".
The bad-gpu-is-said merge WAITS for this cure; the stand r13→r16 re-runs on the cured build (the refusal with the dialog and NO death).

## The finding CONFIRMED by the stack (the orchestrator's 22:40, r15n ×2) — 2026-12-24, 22:42

The stack of the saved exe names the whole chain: `app::run` **app.rs:13697** — the `format!("gpu: refused: {why}; adapter: {card}")` of `tele_journal::record` →
`alloc::fmt::format` → `format_inner` → `core::fmt::write` → the shim. The order as read: the corruption is in `dxgi_name`'s frame BEFORE its return. The
disassembly: `push rsi; push rdi; push rbx; sub rsp,0x1a0`; `lea 0x78(%rsp),%rdi; mov $0x128,%r8d; memset` (the 296-byte local zeroed); `call *%rbx` — **0x78 +
0x130 = 0x1a0: the DESC's last 8 bytes (AdapterLuid) land on the SAVED RBX**, and the epilogue returns rbx = `0x0000000000315ff2`; in `app::run`,
`lea 0x88(%rsp),%rbx` had taken the address of `why` right after `refuse::reason`, and `mov %rbx,0xb0(%rsp)` before the third `format!` handed it as the value of
the first argument. `why` itself is whole in the stack (.rdata, 0x26 long). r14k (with the key) survived NOT by padding: in her codegen `&why` lives in r15, the
formatter in r12, and rbx is re-set (`lea 0x40(%rsp),%rbx`) before the next use — the corruption was there too, read by nobody.
- The state's own words, updated: bad-gpu-is-said was ALREADY MERGED — orch `e13d3cb4` (22:13, before my letter; kt-app whole on the merged tree 980 passed,
  3 skipped; the shutter-spec seam taken in the merge: strict validate refused the MODIFIED block without the consent scenario — it was added). **The hold moved to
  MASTER and waits for this cure.** The order went to mosh-sharp (22:40): a new branch from orch's tip inside the change `bad-gpu-is-said`; the field + size 304 and
  the offsets (256/272/296) from the header; **the struct and the asserts carried so EVERY target compiles them** — my "one line + a Linux test" holds exactly by
  that (inside a cfg(windows) function Linux does not see it); the list of every FFI struct of the cure; `journal::flush` before `exit(3)`; my W-2; the lesson of
  the 1366 stub (cells as bare lines without pipes from `6eff4fcc` — rows-check silent). Then his stand r16n (her exe without the key): the refusal, the dialog,
  exit 3 — and only then the question of master.
- `3239dca0` is being read as merged by my merge-ok (`9c418f8d`): kt-cli 124, i18n 18, kt-app whole 980 green on the merged tree; kt-engine whole was interrupted at
  22:30 — NOT its red: the orchestrator's own container window (KT_SESSION_MAX=6G in the same worktree) dropped the slice's ceiling under the running tests, the
  cgroup OOM killed export_options. Re-run in the background, the commit on green.

## Re-check — the DxgiDesc cure `4b98b9c3` (merged as orch `33ab9317`), read after the fact — 2026-12-25, 01:20

**Verdict: merge-ok `4b98b9c3`.** The commit's five files read whole (+124/−24: app.rs 92, journal.rs 30, the design, the tasks, the rows). Nothing was built or run —
his numbers on the merged tree: kt-app whole 982/982 (t4942 inside), kt-engine whole 739/739, kt-cli 124, i18n 18/18, guards, validate 82/82. The four document
guards rc 0 in my tree.

- **The struct is the whole DXGI_ADAPTER_DESC, pinned where every target sees it.** `DxgiDesc` moved out of `dxgi_name`'s cfg(windows) body to the MODULE level with
  `#[repr(C)]` (app.rs:15150+); `adapter_luid: [u32; 2]` is the LAST field, its comment naming `LUID { LowPart: u32, HighPart: i32 }`. The layout arithmetic matches
  dxgi.h's x64 image exactly: description 0..256, vendor_id 256, device_id 260, subsys_id 264, revision 268, dedicated_video_mem 272 (usize, 8-aligned),
  dedicated/shared_system_mem 280/288, adapter_luid 296, size 304 — and the four const asserts (`size_of == 304`; offsets 256/272/296) stand beside the struct,
  NOT behind cfg(windows) ("a wrong size must break the Linux build too"). The old 296-byte struct (shared_system_mem last) is gone; `let mut desc: DxgiDesc =
  std::mem::zeroed()` is now the module type and `get_desc(adapter, &mut desc)` receives the full 304 bytes. The `#[allow(dead_code)]` names its lift ("the layout
  is DXGI's … only dxgi_name reads the fields") — the fresh allowance shape of telemetry-warnings. One note, not a defect: the asserts pin the x64 ABI — an i686
  build (usize 4) would be RED by design; every target the project builds is x64 (linux x86_64, x86_64-pc-windows-gnu).
- **The LUID is read, not just tolerated.** `DxgiFacts { name, driver: None, luid: Some(desc.adapter_luid) }` (`app.rs:15265`); the refusal's journal line becomes
  `card: …; driver: …; luid: lo:hi` via `luid_said` (`:13706-13713`, `{lo:08x}:{hi:08x}`) — the field GetDesc writes whole is a field the product reads. `None`
  (no DXGI, or WARP filtered) just drops the suffix. `{hi:08x}` on the i32 HighPart prints two's-complement hex without a sign — the usual LUID rendering;
  HighPart is 0 in practice. The driver stays None from the DESC (DXGI_ADAPTER_DESC has no DriverVersion — the doc says it); the wgpu-answers → registry chain is
  untouched. The callers are exactly two — run()'s refusal block (:13696) and t4939 (:15141), both re-read through DxgiFacts; t4939 adds `facts.luid.is_some()` on
  the real path (the Windows machines).
- **Row 1401's cure (my W-2).** `tele_journal::install()` is the first statement of `run()` (`:13671-13680` on the merged tree: absorb first, install second, both
  ABOVE the refusal block), its comment naming the no-op and the moment change — "install reads nothing start_run makes" holds by reading: install makes the tele
  journal's file in the data dir, start_run shifts kt-app.log; no shared state. The refusal's RUN record reaches the tele journal now.
- **Row 1402's cure.** Before `exit(EXIT_GPU_REFUSED)`: `journal::flush(300 ms)` (`journal.rs:549`), `tele_journal::flush(300 ms)` (`tele_journal.rs:437`; the
  `&self` variant at :225 is the installed journal's), `kt_time::trace::flush()` (`trace.rs:1435`) — the comment names the wine 18:42 evidence ("a run that reached
  exit 3 left ONE line") and "the panic path's same three flushes, bounded the same way". The signatures check out; `let _ =` on the trace's bool is fine.
- **t4942** (`journal.rs:939`): a source-reading test — finds `struct DxgiDesc {`, REQUIRES the closing brace at column 0 (a struct nested in a cfg(windows) fn is
  invisible to Linux — the exact old fault), the last field line must be `adapter_luid`, and the `304` and `296` assert strings must stand. Red on the old lines as
  said. Its field filter is trap-clean: the LUID comment line has ": " but does not end with ','.
- **The docs.** Rows 1400/1401/1402 — five cells, the mechanism and the stands' words inside (1400 the r15n ×2 + the saved-rbx read, 1401 my 18:14 W-2, 1402 the
  18:42 probe); design.md's layout paragraph + the new section 7; tasks.md +8. The chain r8–r15 closes as fixed-by-reading with the stand's confirmation.

## Not verified — what a run would tell

The stand r16n (the clean refusal with the luid in the card: line, then the absorption of the r16c death record without a new report) — his, building at the order's
time; the ABI under the real GetDesc is the stand's half of the proof, the asserts are the reading's half.
