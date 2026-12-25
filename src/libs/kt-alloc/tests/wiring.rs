//! The wiring of the allocator as the process's global allocator (not only the trait
//! methods called directly): a binary that declares `KtAlloc` must start, allocate,
//! grow, free and name itself. This is the file that would have caught the first
//! allocation crashing before `main` (std's `rt::init` clones the thread name through
//! the global allocator). t9004.

use kt_alloc::KtAlloc;

#[global_allocator]
static A: KtAlloc = KtAlloc;

#[test]
fn t9004_the_binary_starts_allocates_and_names_itself() {
    let name = kt_alloc::chosen();
    assert!(name == "jemalloc" || name == "system", "chosen: {name}");
    // the std machinery that runs before main (thread info, panic machinery) allocated
    // through the dispatcher already; here the ordinary paths go again
    let mut v: Vec<String> = Vec::new();
    for i in 0..100 {
        v.push(format!("thread name clone {i}"));
    }
    v.reserve(10_000);
    let joined = v.join(", ");
    assert!(joined.contains("thread name clone 99"));
    drop(v);
    drop(joined);
    // zeroed allocations go through the dispatcher too
    let z = vec![0u8; 4096];
    assert!(z.iter().all(|&b| b == 0));
    assert_eq!(kt_alloc::chosen(), name, "the choice never flips mid-run");
}
