//! The refusal of a card without DirectX 12 or Vulkan (bad-gpu-is-said, row 1366): the decision is
//! a pure function of the enumeration's answers, so it is unit-tested on Linux; the Windows
//! enumeration and DXGI's name feed it, and nothing of OpenGL loads before it. The owner's word of
//! 2026-12-24 05:06: the program says plainly that the machine cannot run it.

/// One adapter's answer to the question "can this machine run the engines at all".
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AdapterAnswer {
    /// "Vulkan" or "DirectX 12" (the enumeration asks for these two alone).
    pub backend: String,
    pub name: String,
    pub driver: String,
    /// The Microsoft Basic Render Driver (WARP): not an answer — the engines refuse it themselves.
    pub warp: bool,
}

/// Why the program refuses the machine.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refusal {
    /// The enumeration answered empty: the session has no adapter of DirectX 12 or Vulkan at all.
    NoAdapter,
    /// Adapters answered, but every one of them is WARP.
    WarpOnly,
}

/// The reason's words for the journal and the telemetry's `gpu_reason`.
pub fn reason(r: &Refusal) -> &'static str {
    match r {
        Refusal::NoAdapter => "no DirectX 12 or Vulkan adapter",
        Refusal::WarpOnly => "only the Microsoft Basic Render Driver",
    }
}

/// The pure decision (D3): Linux never refuses; the door (`KT_GPU_ALLOW_GL=1`) walks past the
/// refusal for a developer; Windows refuses when nothing of DirectX 12 or Vulkan answers — WARP
/// marked as such is not an answer.
pub fn decision(os_windows: bool, answers: &[AdapterAnswer], door: bool) -> Option<Refusal> {
    if !os_windows || door {
        return None;
    }
    let usable = answers.iter().any(|a| !a.warp);
    if usable {
        None
    } else if answers.is_empty() {
        Some(Refusal::NoAdapter)
    } else {
        Some(Refusal::WarpOnly)
    }
}

/// The attempts at the off-display preview device, one process-wide answer remembered (D7): the
/// tests read the counter, the app reads the refusal's reason.
pub static DEVICE_ATTEMPTS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
static PREVIEW_REFUSED: std::sync::OnceLock<String> = std::sync::OnceLock::new();

/// The off-display device's refusal's reason, when its one attempt failed.
pub fn preview_device_refused() -> Option<String> {
    PREVIEW_REFUSED.get().cloned()
}

/// Remember the refusal's reason (called where the one attempt fails).
pub fn remember_preview_refused(why: String) {
    let _ = PREVIEW_REFUSED.set(why);
}

#[cfg(test)]
mod refuse_tests {
    // t4930 (bad-gpu-is-said D3): the decision is a pure function of the answers — Windows without
    // DirectX 12 or Vulkan refuses; a DirectX 12 card opens the path; the door opens it on a bad
    // card; Linux never refuses; WARP is not an answer.
    #[test]
    fn t4930_the_refusal_decision_is_pure() {
        use super::{decision, AdapterAnswer, Refusal};
        let dx12 = AdapterAnswer {
            backend: "DirectX 12".into(),
            name: "NVIDIA GeForce RTX 4060".into(),
            driver: "566.36".into(),
            warp: false,
        };
        let warp = AdapterAnswer {
            backend: "Vulkan".into(),
            name: "Microsoft Basic Render Driver".into(),
            driver: "10.0.19041".into(),
            warp: true,
        };
        assert_eq!(decision(true, &[], false), Some(Refusal::NoAdapter), "Windows without answers refuses");
        assert_eq!(decision(true, std::slice::from_ref(&dx12), false), None, "a DirectX 12 card opens the path");
        assert_eq!(decision(true, std::slice::from_ref(&warp), false), Some(Refusal::WarpOnly), "WARP alone is not an answer");
        assert_eq!(decision(true, &[], true), None, "the door walks past the refusal");
        assert_eq!(decision(false, &[], false), None, "Linux never refuses");
        assert_eq!(decision(true, &[dx12, warp], false), None, "a WARP beside a card changes nothing");
        println!("t4930: the four cases and WARP hold");
    }

    // t4934 (bad-gpu-is-said D7): the off-display device is attempted ONCE per process — the second
    // caller reads the remembered answer, no second attempt, no thread started again. The red on
    // the old lines is a compile-red: the counter did not exist.
    #[test]
    fn t4934_the_off_display_device_is_attempted_once() {
        use super::{preview_device_refused, DEVICE_ATTEMPTS};
        use std::sync::atomic::Ordering::Relaxed;
        let first = crate::preview_engine_off_display();
        let second = crate::preview_engine_off_display();
        let attempts = DEVICE_ATTEMPTS.load(Relaxed);
        assert_eq!(attempts, 1, "the off-display device was attempted {attempts} times for two callers");
        let said = preview_device_refused();
        if first.is_none() {
            assert!(said.is_some(), "a failed device answered no reason: {said:?}");
        } else {
            assert!(said.is_none(), "a working device said refused: {said:?}");
        }
        let _ = second;
        println!("t4934: one attempt, the answer remembered (the device works: {})", first.is_some());
    }

    // t4940 (bad-gpu-is-said; the stand's r9, 0x20007d0 in no module): the vtable's slot is read
    // from the table the object's FIRST WORD points to — never from the object's own bytes. A fake
    // object in memory: its first word — the address of a table of 16 slots (all — the address of
    // one fn; slot 12 — another), the object's remaining 15 words — POISON whose address is in no
    // table entry. The wrong forms (reading the object's field at [obj + slot*8]; stepping in bytes
    // over a *const c_void) both read POISON here and redden on any Linux machine.
    #[test]
    fn t4940_com_slot_reads_the_vtable_not_the_object() {
        use crate::com_slot as com_slot_for_tests;
        let poison: *mut core::ffi::c_void = 0x2000_07d0usize as *mut core::ffi::c_void;
        // the object: 16 words, the first — the table's address, the rest — poison
        let mut object: [*mut core::ffi::c_void; 16] = [poison; 16];
        // the table: 16 slots, all — one fn's address; slot 12 — another
        let entry_a: unsafe extern "system" fn() -> i32 = poison_marker_a;
        let entry_b: unsafe extern "system" fn() -> i32 = poison_marker_b;
        let mut table: [*mut core::ffi::c_void; 16] = [entry_a as *mut _; 16];
        table[12] = entry_b as *mut _;
        object[0] = table.as_mut_ptr() as *mut core::ffi::c_void;
        let obj = object.as_mut_ptr() as *mut core::ffi::c_void;
        let table_ptr = table.as_ptr() as *mut core::ffi::c_void;
        for slot in [0usize, 2, 12] {
            let got = com_slot_for_tests(obj, slot);
            let want = table[slot];
            assert_eq!(got, want, "slot {slot}: the vtable's entry was not read (got the object's own bytes?)");
        }
        // the wrong form's answer: the object's own word at the slot's offset — POISON, not the table's entry
        // SAFETY: the fake object is ours, live, and the read is the demonstration of the wrong form
        let wrong = unsafe { *object.as_ptr().add(12) };
        assert_ne!(wrong, com_slot_for_tests(obj, 12), "the object's field and the slot agree — the guard proves nothing");
        assert_eq!(wrong, poison, "the poison word moved");
        let _ = table_ptr;
        println!("t4940: slots 0/2/12 read the table; the object's byte at slot 12 is poison");
    }

    // the markers: two distinct real functions whose addresses fill the fake table
    unsafe extern "system" fn poison_marker_a() -> i32 {
        0
    }
    unsafe extern "system" fn poison_marker_b() -> i32 {
        1
    }
}
