# Proposal: native-report-windows

fx-graph, 2026-12-24. The owner's word (02:32): "if the logs do not help … then we have a sixth problem" and
(05:06) "make it so that it at least falls and signals to the user in a comprehensible way that he has crap".

## Why

On the owner's stand (Windows 10, Intel HD 4000, OpenGL only) the editor died natively —
`0xC0000005` in `ig7icd64.dll` (the Intel driver's OpenGL ICD) — and the supervisor's report
(`kt-app-crash.txt`) carried three lines: the version, the time, and "the editor was ended by Windows:
access violation (0xC0000005)". No module, no address, no frames. The catcher (found-defects 860,
kt-time's `fault`) had the answer in its records — the stand's run with `KT_FAULT_RECORD=1` named the
module, the offset and the frames — but the product does not install it: a person runs without the
variable, and a GUI program's stderr goes nowhere.

Two more facts from the stand (found-defects 1372): the record budget (`MAX_RECORDS = 8`) is spent by
benign C++ exceptions (`0xE06D7363` from `D3D12GetInterface` — the debug layer's probe) — eight of them
in 0.46 s, and the real crash was left without a record; and the supervisor already reads the raw store
(`journal::NATIVE_RAW`) into the report.

## What Changes

- **The trap stands in the product, always.** The editor's binary installs it at the start — not behind
  `KT_FAULT_RECORD` (which stays for the CI's test jobs). The editor's and the supervisor's starts call
  kt-time's installer with the sink named below; the CI's test jobs keep the variable as they have it.
- **The records go to a file, not only to stderr.** The sink opens
  `<data>/kt-app-crash.raw` (`journal::NATIVE_RAW`) lazily in the handler (`CreateFileW` + `WriteFile`,
  no allocation beyond the record's own buffers) and appends; the supervisor's `gather` already takes
  the file, so `kt-app-crash.txt` carries the records whole — module, offset, named frames.
- **The record budget is for hardware exceptions.** `0xE06D7363` (a C++ exception) does not spend a
  record: one counter line in its place ("N C++ exceptions were caught and are not recorded"), and the
  budget stays for access violations and the rest.

## Capability

- `durability` — one ADDED requirement: "A native death on Windows is recorded in the data folder".

## What does not change

- The tests' jobs keep `KT_FAULT_RECORD=1` (their records keep going to stderr, which nextest prints).
- mosh-sharp's `bad-gpu-is-said` owns the OpenGL refusal, the no-GPU dialog and the crash window (row
  1371); this change is only the death report's file.
