//! The process's allocator, one crate for every binary of ours (jemalloc-by-default,
//! kkt-26.12.25 з4: the owner ordered the default try over the research recommendation —
//! the measurement `openspec/changes/memory-pools-research/proposal.md` Part 4 runs on
//! this same binary).
//!
//! - The default is **jemalloc** (tikv-jemallocator, static, background threads) on
//!   Linux/macOS. **Windows keeps the system allocator** (jemalloc-sys has no msvc build;
//!   the dependency is not compiled there).
//! - The kill-switch is an environment variable, read once at the first allocation:
//!   `KINETREN_ALLOC=system` serves the C allocator (glibc) for the whole run — the A/B
//!   between the two runs on ONE binary, no rebuild. Any other value is ignored (the
//!   default stands).
//! - The choice is made before the first HEAP pointer leaves this allocator: while the
//!   decision is being read (the env read itself allocates), allocations come from a
//!   small static bootstrap arena, never from the heap. Consequence, and the invariant
//!   the tests name: every pointer that reaches [`GlobalAlloc::dealloc`] was made by the
//!   allocator the (never-flipping) choice names, or was a bootstrap resident (freed by
//!   nothing). A bootstrap request that does not fit the arena **panics loudly** rather
//!   than switching allocators mid-run — switching would mismatch pointers to allocators;
//!   the arena is 64 KB for a handful of env-lookup strings, and exhausting it is a
//!   defect to see, not to paper over.
//!
//! A binary declares exactly one line:
//! `#[global_allocator] static A: kt_alloc::KtAlloc = kt_alloc::KtAlloc;`
//! and may print [`chosen`] (e.g. in a bench's header) so a run's record names its
//! allocator.

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::UnsafeCell;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU8, Ordering};

/// The chosen allocator: `"jemalloc"` or `"system"` (Windows or the kill-switch).
/// Set by the first allocation; stable for the rest of the run.
pub fn chosen() -> &'static str {
    if kind() == KIND_SYSTEM {
        "system"
    } else {
        "jemalloc"
    }
}

const KIND_UNKNOWN: u8 = 0;
const KIND_SYSTEM: u8 = 1;
const KIND_JEMALLOC: u8 = 2;

static KIND: AtomicU8 = AtomicU8::new(KIND_UNKNOWN);
static RESOLVING: AtomicBool = AtomicBool::new(false);

fn kind() -> u8 {
    let k = KIND.load(Ordering::Acquire);
    if k == KIND_UNKNOWN {
        resolve();
        KIND.load(Ordering::Acquire)
    } else {
        k
    }
}

/// The decision as a pure function (t9000): Windows keeps the system allocator;
/// `KINETREN_ALLOC=system` picks it anywhere else; every other value is ignored.
fn decide(windows: bool, env: Option<&str>) -> u8 {
    if windows {
        return KIND_SYSTEM;
    }
    match env {
        Some("system") => KIND_SYSTEM,
        _ => KIND_JEMALLOC,
    }
}

fn env_value() -> Option<String> {
    std::env::var_os("KINETREN_ALLOC").map(|v| v.to_string_lossy().into_owned())
}

#[cfg(not(target_os = "windows"))]
use tikv_jemallocator::Jemalloc as Jem;

#[inline]
fn routed() -> bool {
    kind() == KIND_SYSTEM
}

// ---- the bootstrap arena: the only memory handed out while the choice is unknown ----
// Bounded and tiny: the residents are the env lookup's own strings. A resident is never
// freed (its dealloc is a no-op) and never reaches a routed allocator, so no pointer can
// outlive the choice it was made under.

const BOOT_LEN: usize = 64 * 1024;
const BOOT_ALIGN: usize = 64;

/// The bootstrap arena. `UnsafeCell` on purpose: an immutable `static` lands in .rodata
/// (t9003 caught the first allocation writing the thread name into read-only memory);
/// the cell keeps the array in .bss, writable. `repr(align(64))` on purpose: the arena
/// serves layouts up to `BOOT_ALIGN` (the GlobalAlloc contract requires layout.align(),
/// and the base the offsets start from must carry that alignment itself — t9005 asserts
/// it). `unsafe impl Sync` is the arena's own discipline: the atomic bump hands out
/// disjoint ranges, and only the asker writes the range it took.
#[repr(align(64))]
struct Boot {
    cell: UnsafeCell<[u8; BOOT_LEN]>,
}
unsafe impl Sync for Boot {}
static BOOT: Boot = Boot { cell: UnsafeCell::new([0; BOOT_LEN]) };

fn boot_base() -> (*const u8, *mut u8) {
    let p = BOOT.cell.get();
    (p as *const u8, p as *mut u8)
}

/// Occupied bytes (a multiple of `BOOT_ALIGN`); `AtomicU32`: the exactly-full arena is
/// 65536 and a `u16` counter would wrap to 0 there (t9005's last take used to corrupt it).
static BOOT_USED: AtomicU32 = AtomicU32::new(0);

fn boot_ptr(p: *mut u8) -> bool {
    let addr = p as usize;
    let (base, _) = boot_base();
    addr >= base as usize && addr < base as usize + BOOT_LEN
}

/// Take from the bootstrap arena; `None` when the request does not fit.
fn boot_take(l: Layout) -> Option<*mut u8> {
    let align = l.align().max(BOOT_ALIGN);
    if align > BOOT_ALIGN {
        return None; // over-aligned during bootstrap: does not fit the arena's rule
    }
    let size = l.size().next_multiple_of(BOOT_ALIGN);
    let mut used = BOOT_USED.load(Ordering::Acquire) as usize;
    loop {
        let bumped = used + size;
        if bumped > BOOT_LEN {
            return None;
        }
        match BOOT_USED.compare_exchange(
            used as u32,
            bumped as u32,
            Ordering::AcqRel,
            Ordering::Acquire,
        ) {
            Ok(_) => {
                let (_, base_mut) = boot_base();
                return Some(unsafe { base_mut.add(used) });
            }
            Err(now) => used = now as usize,
        }
    }
}

/// The one-time decision. Called only while `KIND` is unknown; while it runs, nested and
/// concurrent callers take from the bootstrap arena instead of the heap.
fn resolve() {
    if RESOLVING.swap(true, Ordering::AcqRel) {
        return; // another thread is reading the env: its callers boot-allocate meanwhile
    }
    let picked = decide(cfg!(target_os = "windows"), env_value().as_deref());
    KIND.store(picked, Ordering::Release);
    RESOLVING.store(false, Ordering::Release);
}

pub struct KtAlloc;

impl KtAlloc {
    /// A routed heap allocation; called only after the choice is made.
    #[inline]
    fn heap_alloc(l: Layout) -> *mut u8 {
        if routed() {
            unsafe { System.alloc(l) }
        } else {
            #[cfg(not(target_os = "windows"))]
            unsafe { <Jem as GlobalAlloc>::alloc(&Jem, l) }
            #[cfg(target_os = "windows")]
            unsafe { System.alloc(l) }
        }
    }

    #[inline]
    fn heap_dealloc(p: *mut u8, l: Layout) {
        if routed() {
            unsafe { System.dealloc(p, l) }
        } else {
            #[cfg(not(target_os = "windows"))]
            unsafe { <Jem as GlobalAlloc>::dealloc(&Jem, p, l) }
            #[cfg(target_os = "windows")]
            unsafe { System.dealloc(p, l) }
        }
    }

    #[inline]
    fn heap_realloc(p: *mut u8, l: Layout, n: usize) -> *mut u8 {
        if routed() {
            unsafe { System.realloc(p, l, n) }
        } else {
            #[cfg(not(target_os = "windows"))]
            unsafe { <Jem as GlobalAlloc>::realloc(&Jem, p, l, n) }
            #[cfg(target_os = "windows")]
            unsafe { System.realloc(p, l, n) }
        }
    }

    #[inline]
    fn heap_alloc_zeroed(l: Layout) -> *mut u8 {
        if routed() {
            unsafe { System.alloc_zeroed(l) }
        } else {
            #[cfg(not(target_os = "windows"))]
            unsafe { <Jem as GlobalAlloc>::alloc_zeroed(&Jem, l) }
            #[cfg(target_os = "windows")]
            unsafe { System.alloc_zeroed(l) }
        }
    }
}

unsafe impl GlobalAlloc for KtAlloc {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        if KIND.load(Ordering::Acquire) != KIND_UNKNOWN {
            return Self::heap_alloc(l);
        }
        if let Some(p) = boot_take(l) {
            resolve();
            return p;
        }
        panic!(
            "kt-alloc: a bootstrap allocation of {} bytes (align {}) does not fit the 64 KiB \
             bootstrap arena; refusing to switch allocators mid-run",
            l.size(),
            l.align()
        );
    }

    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        if boot_ptr(p) {
            return; // a bootstrap resident: made outside the heap, freed by nothing
        }
        Self::heap_dealloc(p, l);
    }

    unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 {
        if boot_ptr(p) {
            // a bootstrap resident grown: if the choice is known, the copy moves onto the
            // heap; while it is not (a realloc inside the env read itself), the copy
            // stays in the arena; the old resident is never freed.
            if KIND.load(Ordering::Acquire) == KIND_UNKNOWN {
                // SAFETY: the caller contract of realloc guarantees `p` fits `l`.
                let new_l = unsafe { Layout::from_size_align_unchecked(n, l.align()) };
                let Some(new) = boot_take(new_l) else {
                    panic!(
                        "kt-alloc: a bootstrap realloc to {n} bytes does not fit the \
                         64 KiB bootstrap arena"
                    );
                };
                unsafe { std::ptr::copy_nonoverlapping(p, new, l.size().min(n)) };
                return new;
            }
            // SAFETY: the caller contract of realloc guarantees `p` fits `l`.
            let new_l = unsafe { Layout::from_size_align_unchecked(n, l.align()) };
            let new = Self::heap_alloc(new_l);
            if !new.is_null() {
                // SAFETY: both blocks hold at least `min(old, new)` valid bytes.
                unsafe { std::ptr::copy_nonoverlapping(p, new, l.size().min(n)) };
            }
            return new;
        }
        Self::heap_realloc(p, l, n)
    }

    unsafe fn alloc_zeroed(&self, l: Layout) -> *mut u8 {
        if KIND.load(Ordering::Acquire) != KIND_UNKNOWN {
            return Self::heap_alloc_zeroed(l);
        }
        let p = unsafe { self.alloc(l) };
        if !p.is_null() {
            // SAFETY: `p` holds `l.size()` writable bytes (the alloc above succeeded).
            unsafe { std::ptr::write_bytes(p, 0, l.size()) };
        }
        p
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// t9000 (kt-alloc): the decision table — Windows keeps the system allocator wherever
    /// it runs; the kill-switch value is exactly `system`; anything else (including its
    /// absence) leaves jemalloc the default. The order of the owner (kkt-26.12.25 з4)
    /// over the research recommendation is the default; the switch is the way back.
    #[test]
    fn t9000_the_decision_table_names_the_default_and_the_kill_switch() {
        assert_eq!(decide(false, None), KIND_JEMALLOC, "the default is jemalloc");
        assert_eq!(decide(false, Some("system")), KIND_SYSTEM, "the kill-switch");
        assert_eq!(decide(false, Some("jemalloc")), KIND_JEMALLOC, "an unknown value is ignored");
        assert_eq!(decide(false, Some("SYSTEM")), KIND_JEMALLOC, "the value is case-sensitive");
        assert_eq!(decide(true, None), KIND_SYSTEM, "Windows keeps the system allocator");
        assert_eq!(decide(true, Some("system")), KIND_SYSTEM);
    }

    /// t9003 (kt-alloc, tests/wiring.rs is its harness): the bootstrap arena must be
    /// WRITABLE. An immutable `static` lands in .rodata, and the first resident (std's
    /// thread name, written before `main`) took the process down with it.
    #[test]
    fn t9003_the_bootstrap_arena_is_writable_memory() {
        BOOT_USED.store(0, Ordering::Release); // tests share the process-global arena
        let (base, base_mut) = boot_base();
        assert_eq!(base, base_mut, "the arena is one block of memory");
        // a static array that is only ever read may be placed in .rodata; the write
        // through the mutable half is what the process's first allocations do
        let l = Layout::from_size_align(32, BOOT_ALIGN).unwrap();
        let taken = boot_take(l).expect("a small request fits");
        assert!(boot_ptr(taken), "the pointer lies in the arena");
        unsafe {
            std::ptr::write_bytes(taken, 0xAB, 32);
            assert_eq!(*taken, 0xAB, "the arena accepts writes");
        }
    }

    /// t9005 (kt-alloc, review of 26.12.26): the arena's BASE is aligned as the layouts
    /// it serves (`repr(align(64))` - a plain `static` has align 1), and the EXACTLY-FULL
    /// arena does not wrap the counter: the take that ends at BOOT_LEN succeeds, the
    /// next returns None, and the counter reads BOOT_LEN, not 0. The fill starts from
    /// whatever the other tests left, so it is robust to test order and parallelism.
    #[test]
    fn t9005_the_arena_base_is_aligned_and_the_exactly_full_arena_does_not_wrap() {
        assert_eq!(std::mem::align_of::<Boot>(), BOOT_ALIGN, "the base carries the arena's alignment");
        let l = Layout::from_size_align(64, 64).unwrap();
        let mut takes = 0u64;
        loop {
            let Some(p) = boot_take(l) else { break };
            assert_eq!(p as usize % BOOT_ALIGN, 0, "every served pointer is 64-aligned");
            takes += 1;
        }
        assert!(takes >= 1, "the arena served at least one block before the refusal");
        assert_eq!(
            BOOT_USED.load(Ordering::Acquire) as usize,
            BOOT_LEN,
            "the exactly-full arena reads full, not wrapped to 0"
        );
        assert!(boot_take(l).is_none(), "the full arena refuses");
    }

    /// t9001 (kt-alloc): the dispatcher serves a run — allocations land and are freed
    /// across the choice, `chosen` names the allocator the run has, and the name never
    /// flips mid-run.
    #[test]
    fn t9001_the_dispatcher_serves_allocations_and_names_itself() {
        let mut v: Vec<u64> = Vec::with_capacity(1000);
        v.extend(0..1000u64);
        assert_eq!(v[999], 999, "a routed allocation works");
        let name = chosen();
        assert!(name == "jemalloc" || name == "system", "chosen names a known allocator: {name}");
        if cfg!(target_os = "windows") {
            assert_eq!(name, "system", "Windows keeps the system allocator");
        }
        v.reserve(10_000);
        v.truncate(10);
        drop(v);
        assert_eq!(name, chosen(), "the choice never flips mid-run");
    }

    /// t9002 (kt-alloc): the bootstrap arena refuses over-large and over-aligned
    /// bootstrap requests (the loud rule) but serves normal env-string sizes.
    #[test]
    fn t9002_the_bootstrap_arena_bounds_its_requests() {
        BOOT_USED.store(0, Ordering::Release); // tests share the process-global arena
        let small = Layout::from_size_align(96, 1).unwrap();
        assert!(boot_take(small).is_some(), "an env-string size fits");
        let big = Layout::from_size_align(128 * 1024, 1).unwrap();
        assert!(boot_take(big).is_none(), "over the arena's size: refused");
        let odd = Layout::from_size_align(64, 256).unwrap();
        assert!(boot_take(odd).is_none(), "over-aligned: refused");
    }
}
