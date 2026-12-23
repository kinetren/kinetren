# Review: the catcher `fault-record-860` bbb6d7c4 and the cure `com-apartment-860` e915c83b (found-defects 860, 1216) — read before the merge into master — 2026-12-23, 19:06

Reviewer: spec. Scope: the order of 18:22, its first item — orch `c57a5a83` = the merge of `e915c83b`, which is `bbb6d7c4` + one commit. The catcher: nine files, +2518/−9
(`kt-time/src/fault.rs` 2463 lines; two hooks in `rest.rs`; `ci.yml`; `windows-test.sh`; `dist-check.py`; t4658). The cure: nine files, +216/−4 (`kt-time/src/apartment.rs`;
`audio_out.rs`; the trace's code 21). A review by reading: both files whole, every caller, the four FFI structures against `windows-0.62.2` (the crate generated from
Microsoft's metadata, `~/.cargo/registry`), the COFF arithmetic on the stand's own test executable, and the five pages of Microsoft Learn quoted in (в). Nothing was built
or run. On `c57a5a83`: the six guards rc 0, validate 79 of 79.

**Verdict 1: merge-ok bbb6d7c4** — the catcher. It takes both seams the orchestrator named: the dispatcher's list's first place, no allocation of the program's, one record
at a time, a watchdog. Five advisories, words and small moves (A1–A5); two of them are worth the one commit before the push, for the push's own run will need them (A1, A2).

**Verdict 2: merge-ok e915c83b** — the cure; proven by the CI alone, as its row says. The class has one member and the cure covers it at its root; the five `cfg` attributes
read the old code on Linux. The documentation promises nothing of an MTA whose last thread ended without `CoUninitialize` (в) — the run on the runner is the answer, and
with A2 the catcher's record will say which apartment a dying thread had if the death comes back. Two advisories (A6, A7). The anchor thread is the fallback, not a condition.

## (а) The FFI structures — by reading

- **`CONTEXT` (x64)**, `fault.rs:648-688` — against `windows-0.62.2/src/Windows/Win32/System/Diagnostics/Debug/mod.rs:2525`: `P1Home…P6Home`, `ContextFlags`,
  `MxCsr`, `SegCs…SegSs`, `EFlags`, `Dr0–Dr3`, `Dr6`, `Dr7`, `Rax…R15`, `Rip`, the union of `FltSave`, `VectorRegister[26]`, `VectorControl`, the debug fields. The same
  order, six debug registers and not eight; `rest` covers 256..1232. `#[repr(C, align(16))]`.
- **`EXCEPTION_RECORD` and `EXCEPTION_POINTERS`**, `:629-644` — against `Debug/mod.rs:3330` and `:3318`.
- **`MEMORY_BASIC_INFORMATION`**, `:700-711` — against `System/Memory/mod.rs:812`: `BaseAddress`, `AllocationBase`, `AllocationProtect`, `PartitionId`, `RegionSize`,
  `State`, `Protect`, `Type`.
- **`JOBOBJECT_EXTENDED_LIMIT_INFORMATION`**, `:730-747` — against `System/JobObjects/mod.rs:192` and `JOBOBJECT_BASIC_LIMIT_INFORMATION` in the same file: nine fields,
  then six counters, then four sizes.
- **`RUNTIME_FUNCTION`**, `:692-696`: three 32-bit fields. **`APTTYPE` and `APTTYPEQUALIFIER`** — against `System/Com/mod.rs:925-937` (A1, A2 below use them).
- **The sizes are asserted** by t4677: 1232, 152, 48, 144, 12. **The signatures** — `AddVectoredExceptionHandler`, `RtlLookupFunctionEntry`, `RtlVirtualUnwind` (eight
  parameters), `CoInitializeEx`, `CoGetApartmentType`, `IsProcessInJob`, `QueryInformationJobObject` (class 9 is the extended limits), `VirtualQuery` — are as the
  metadata has them.
- **The container's `winnt.h` I could not open** — no cross container stands on this machine (the one running is `valler`; `find` finds no `winnt.h`). The crate's note says
  the prototypes were taken from it; the metadata agrees with the code on every field I compared.
- **The COFF reading, on the stand's own executable** (`orch-26-11-01/src/target/win-container/…/deps/kt_gpu-eaacb7f604622904.exe`, 209 MB, read by a script of mine): 147,620
  symbol records — 2.66 MB, 41 reads of `FILE_CHUNK`; of the `.text` function symbols all **66,565 carry a section-relative value and none an RVA** — so
  `starts[section - 1] + value` (`fault.rs:1931`) is right for this toolchain, as t4677's name of `capture_here` says on the stand.

## (б) The handler, line by line

- **It allocates nothing of the program's.** Everything is written into the static `SCRATCH` (`fault.rs:1144`): a line of 4 KB, an arena of 32 KB, 64 names of 1 KB, 65,520 bytes
  of the file; `Lines` and `Bytes` are `fmt::Write` into fixed buffers, cut at a character's edge. No `Vec`, `String`, `Box` or `format!` on the handler's path — they are in
  `install`'s spawn (`:875`), in the tests, in `apartment.rs`'s test helper.
- **No lock of the program's.** The calls are: `WriteFile`, `GetStdHandle`, `GetTickCount64`, `GetCurrentProcessId`, `GetCurrentThreadId`, `GetModuleHandleExW` (three sites),
  `RtlLookupFunctionEntry`, `RtlVirtualUnwind` with `UNW_FLAG_NHANDLER`, `VirtualQuery`, `GetProcessTimes`, `GetSystemTimeAsFileTime`, `IsProcessInJob`,
  `QueryInformationJobObject`, `GetModuleHandleW` + `GetProcAddress` + `CoGetApartmentType`, `GetModuleFileNameW`, `CreateFileW` + `SetFilePointerEx` + `ReadFile` +
  `CloseHandle`. The first group is of the kind `DllMain` is allowed to call (module handles and names, the clock, a query of memory). Three may wait on a lock of the SYSTEM's — combase's question, the module's path, the executable's file —
  and a crashed thread may hold it; the walk and the frames are written before the names (`:1202-1257` before `:1260-1296`), and the watchdog ends the process at 20 s
  (`:991-1007`). The sentence of the module's head (`:26-27`) is true as it stands.
- **No panic is reachable** — every index is bounded: `frames[count]` under `MAX_FRAMES` (`:1214-1219`), `slots[used]` under `MODULE_CAP` (`:1559-1564`), `names[i]`,
  `targets[in_file]`, `starts[section - 1]` under 96 (`:1926-1931`); the file is read in whole records. It matters: a panic in an `extern "system"` function aborts.
- **The walk** (`:1211-1257`): the faulting frame as it is; a frame without a table is a leaf, its return address on top of the stack, asked of the system before it is read
  (`:1222-1233`); a return address is always inside the calling function, so `pc` is not moved back by one; the walk stops at an address in no module (`:1252-1256`).
- **One record at a time** (`BUSY`, `:975`); a second fault inside the handler finds `BUSY` set and goes on (`:975-977`) — the lines written before it stand. **Eight records a
  process**, then one line (`:979-984`).
- **A Rust panic writes no record.** Neither 0xE06A7473 nor 0xE06D7363 is in the kt_gpu test executable: in the GNU build a panic is not raised through the dispatcher. A red
  test's own panic will not carry a record; the CI's first run will show it.
- **The COFF table of the executable at death**: opened by an absolute path (`GetModuleFileNameW`'s), read by offset, under a budget of 8 s (`BUDGET_MS`, `:953`) checked at
  every chunk (`:1901`); the watchdog's 20 s stands over it. What is cut is named (`:1902-1904`).

## (в) The MTA's lifetime — what the documentation says (Microsoft Learn, read 2026-12-23)

- **The rule.** `CoInitializeEx`: "To uninitialize the COM library gracefully on a thread, each successful call to CoInitialize or CoInitializeEx, including any call that
  returns S_FALSE, must be balanced by a corresponding call to CoUninitialize." — of a thread that does not, the page says nothing. `CoUninitialize`: "A thread must call
  CoUninitialize once for each successful call…" and "Closes the COM library on the current thread, **unloads all DLLs loaded by the thread**, frees any other resources that
  the thread maintains, and forces all RPC connections on the thread to close." — that sentence is the death of row 1216 as the orchestrator's trace shows it: the first
  thread's `CoUninitialize` took the DLLs away under the enumerator. **The cure removes that call, and this the documentation does promise.**
- **One apartment for every free thread.** Multithreaded Apartments: "all the threads in the process that have been initialized as free-threaded reside in a single apartment…
  Interface pointers are passed directly from thread to thread within a multithreaded apartment, so interface pointers are not marshaled between its threads." Processes,
  Threads, and Apartments: "A process can have zero or more single-threaded apartments and zero or one multithreaded apartment." — the documented ground for cpal's static
  pointer inside the MTA.
- **The implicit MTA.** `APTTYPEQUALIFIER_IMPLICIT_MTA`: "A thread has an implicit MTA apartment type if it does not initialize the COM apartment itself, and if **another
  thread has already initialized the MTA in the process**." — the nearest to a promise: already, it says; it does not say "and that thread lives".
- **What is not promised.** No page says whether the MTA stands after its last initializing thread has ended without `CoUninitialize`; none says it falls. The anchor thread
  (one that joins the MTA and parks until the process ends) makes the third sentence true for every later thread without a question — a fallback, not a condition: the
  runner's own run answers it, and the runner is the case itself (no device → the first thread ends → the second asks). **If the runner is red again**, the anchor is the
  cure's second half; **with A2** the catcher's record of that run says whether the dying thread had an apartment of its own or an implicit one — the answer in one line.
- The wine stand says nothing of this, as the row says: `apartment.rs:105-106` — "wine names the implicit apartment of every thread with none".

## (г) The thread's name — the orchestrator's question

The name is taken at the first park (`rest.rs:114-120`). The thread that dies in row 1216 is the SECOND one, at its first call of cpal, before any park: its record would say
"(its name is not written yet)" — in the one case the catcher was built for. `Actor::new` runs on the thread that makes the actor — `me` is made before the spawn, on the
caller's thread (`audio_out.rs:431`, `:436`) — so a name taken there would name the wrong thread. The name belongs to the spawned closure's first statement, beside
`apartment_joined` (`:436-441`) — A5.

## (д) Where the catcher stands

- **Not Windows**: `fault::ensure()` is an empty function (`fault.rs:46-49`), `installed()` answers false (`:53-62`), `name_thread` is not compiled (`:67-71`), and `rest`'s
  three parks call `Slot::rest` as before (`rest.rs:117-121`). The portable half and t4676 are compiled and tested everywhere.
- **Windows, without the variable**: one `env::var_os` a process at the first `Actor::new` — the environment's lock, once, on the creator's thread, never in a handler (`:865`)
  — and one relaxed atomic load on every later `ensure` and `name_thread`. No handler, no thread, no name (`:866-867`, `:912-914`).
- **With it**: the handler is first in the dispatcher's list (`AddVectoredExceptionHandler(1, …)`, `:872`) and answers `EXCEPTION_CONTINUE_SEARCH` (`:987`), so every handler
  after it — the frame-based ones, Rust's own — sees the death as it would have. The watchdog is one thread that sleeps 250 ms at a time for the process's life (`:993`).
- **The guards**: `dist-check.py` reads the variable in the Tests step of `windows-test` (`:627-629`); t4658 has the two drifts (29 cases); `windows-test.sh` hands the variable
  to the container (two `-e KT_FAULT_RECORD`).

## The cure by reading

- **The class has one member.** cpal is called in one place — `audio_out.rs:238-280`, `CpalDevice` — on the thread `start_with` spawns (`:436-441`); `start` goes through
  `start_with` (`:398`); nothing of kt-cli or the libraries calls cpal; the wall-clock device's own thread (`:355`) never does. The join is that closure's first statement.
- **The `cfg` attributes** — five, and no `cfg!` in either commit. By reading on Linux: the closure is `{ output_loop(…) }` as before (`:437-441`); `apartment` is not compiled
  (`kt-time/src/lib.rs`); the trace's constant and `play_name` are. On Windows the thread joins, then the loop.
- **The trace**: `DEVICE_APARTMENT = 21` is the next of `play` (`trace.rs:589`); `play_name` names it (`trace_query.rs:1835`); t4104 holds the name. Emitted once per output
  thread, never at rest.
- **t4679** — three scenes on threads of their own: the cure's order (`First`, `Again`, cpal's `RPC_E_CHANGED_MODE`, the apartment unchanged); the next thread; cpal's order
  without the cure. **The second scene proves less than its comment says** (`apartment.rs:157-161`): `Joined::First` is a new thread's answer whether or not the MTA stood —
  A7.
- **Rows**: 1216 — five cells, "fixed by reading, proven by the CI alone", its class cell names the class; 860's state cell carries the catcher. fx-graph's blocks: row 1216
  is in 1200–1249, t4676–t4679 in t4640–t4799.

## Advisories — words and small moves

**Of the catcher (`bbb6d7c4`):**

- **A1. A wrong word where the record matters most.** `fault.rs:221-222` — "The main thread's single-threaded apartment, entered from another thread" → `Isolated`;
  `:381-383` — "an isolated apartment (the main STA, from another thread)". `APTTYPE` 3 is `APTTYPE_MAINSTA` — "The main single-threaded apartment" (`System/Com/mod.rs:934`;
  Learn: the same four words): the thread itself is in the first STA of the process — what cpal's first audio thread was before the cure. `MainSta` → "the main single-threaded
  apartment (the first STA of the process)"; t4676's case follows.
- **A2. The qualifier is read and dropped.** `fault.rs:1518-1536`: `qualifier` is written by the call and `kind` alone is named. `APTTYPEQUALIFIER_IMPLICIT_MTA = 1` says
  "this thread never initialized COM; the MTA is another thread's" — the signature of row 1216's second thread, and after the cure an MTA always exists for it to borrow. The
  record would say "a multithreaded apartment (MTA)" of a thread that has none of its own. `Apartment::Mta { implicit: bool }` → "the MTA, implicit — the thread never
  initialized COM; it stands in the apartment another thread made". **Before the push, with A1**: the push's own run is the one that needs the line.
- **A3. The head is the last thing written.** `fault.rs:1181-1202`: the first line goes out after `image` (`GetModuleHandleExW`, the PE read, `GetModuleFileNameW`), `place`,
  `GetProcessTimes`, `VirtualQuery`, combase's question, `IsProcessInJob` and `QueryInformationJobObject`. A fault or a held lock in any of them leaves nothing — the module's
  head (`:27`) promises "the tail and not the head". Write one line first, of the record and the thread id alone: the code and the address; then the questions.
- **A4. A stack overflow.** `fault.rs:1206-1208`, `:1262`: the handler holds about 4.5 KB of its own on the stack that just overflowed — a `CONTEXT` copy, `[FrameSlot; 64]`,
  `[SymbolTarget; 64]` — where the system leaves one page. Move the two tables into `SCRATCH`. Not verified: a test that overflows its stack under the variable on the stand.
- **A5. The name before the first park** — (г): a `pub` method of `Actor` — "the thread that will run it gives itself its name now" — as the spawned closure's first statement
  in `start_with`, before `apartment_joined`; one line; nothing where the catcher is off.

**Of the cure (`e915c83b`):**

- **A6. A developer's sentence in the person's channel.** `audio_out.rs:413-415`: `ctl.report("COM apartment: CoInitializeEx answered 0x…")` goes where "the sound device did
  not open: …" goes — to the person, in English, while the device opens as it would have: nothing is wrong for him (the kt-app checklist's 9). The trace carries the
  HRESULT; say nothing to the person, or a catalogue word if a failure follows.
- **A7.** `apartment.rs:157-161`: "The next thread after it has an apartment when it joins: the first one's end took nothing away" — the assertion checks the first half
  alone. The assertion that would check the second on Windows: a thread that never initialized reads `(MTA, IMPLICIT_MTA)` after the first thread's end — Windows answers
  `CO_E_NOTINITIALIZED` when no MTA stands, wine the implicit apartment always; so the scene says something on the runner alone. Add it and say so, or soften the comment.

## Not verified — what a run would tell

- **The runner**: the cure's proof — the job `windows-test` of the push of master; t4455 in it. If it is red again, the catcher's record is the first thing to read, and A1 +
  A2 make it say the apartment.
- A stack overflow under the variable (A4); a death while the loader's or combase's lock is held — the watchdog at 20 s, with the frames written; a red test's panic without a
  record (б).
