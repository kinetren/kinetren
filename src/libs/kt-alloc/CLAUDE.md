# kt-alloc

> The process's allocator for every binary of ours. Landed by the owner's order
> (kkt-26.12.25 з4: «все же я хотел бы попробовать по умолчанию jemalloc») over the
> research recommendation; the measurement — `openspec/changes/memory-pools-research/
> proposal.md` (Part 4 and the addendum). Tests t9000–t9005 here, t9004 in
> `tests/wiring.rs` (the global-allocator wiring: a binary that declares `KtAlloc`).

One dispatcher, one decision, never a switch mid-run:

- **jemalloc is the default** on Linux/macOS (tikv-jemallocator, static, background
  threads). **Windows keeps the system allocator**: jemalloc-sys has no msvc build, the
  dependency is target-gated out (`cfg(not(target_os = "windows"))`), and the decision
  function returns `system` there (t9000). `scripts/windows-test.sh --check` proves the
  gate compiles.
- **The kill-switch is `KINETREN_ALLOC=system`** (exactly that value, case-sensitive),
  read once at the first allocation. No cargo feature: the env switch covers it, and the
  A/B between the two allocators runs on ONE binary.
- **The pointer–allocator match is the invariant that shapes everything here.** A
  pointer freed by a different allocator than the one that made it is UB, so the choice
  is made BEFORE the first heap pointer leaves: while it is being read (the env read
  itself allocates), allocations come from the static bootstrap arena, never from the
  heap. Hence: no heap pointer can predate the decision, and the decision never flips
  (a flip would strand pointers).
- **The bootstrap arena is 64 KiB, `#[repr(align(64))]`, `UnsafeCell`** — three things
  each with a reason: `UnsafeCell` because an immutable `static` lands in .rodata and
  the first resident (std's thread name, written before `main`) wrote into it and killed
  the process (t9003, `tests/wiring.rs`); `repr(align(64))` because the arena serves
  layouts of align up to 64 and the BASE must carry that alignment (t9005); the size is
  a bound, and a request that does not fit PANICS loudly instead of switching allocators
  mid-run (t9002). The counter is `AtomicU32`: the exactly-full arena is 65536 and a
  `u16` counter wrapped to 0 there (t9005).
- **A binary never declares a second allocator**, and a lib never declares one at all:
  the intermediate commit 2e77dd400 had `main.rs`'s `KtAlloc` beside `audio_out.rs`'s
  test-only `Counting` in the same crate and `cargo test -p kt-app` could not compile
  ("cannot define multiple global allocators"); the lib restructure (app-lib-bench,
  0ce229558) cured it structurally — the test-only counter moved with the module into
  the lib target, the bin carries the one real line.
- The bench binary wraps `KtAlloc` with its own counting allocator (kt-bench), so the
  allocation numbers are true under both the default and the kill-switch.
