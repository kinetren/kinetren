//! t3637 (determinism-relaxed D5, found-defects 995): the reference tool's provenance survives stores at once. nextest runs
//! every test as a process of its own, and a storing run stores from many at once: each rewrote `PROVENANCE` from what it
//! had read, and the last writer dropped the rows the others had added (24 rows stored, the file kept 22).

#[test]
fn t3637_stores_at_once_keep_every_provenance_row() {
    let dir = std::env::temp_dir().join(format!("kt-t3637-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let names: Vec<String> = (0..24).map(|i| format!("r{i:02}")).collect();
    // threads hold their own handles of the lock file: the same exclusion separate processes get
    std::thread::scope(|s| {
        for n in &names {
            let dir = &dir;
            s.spawn(move || kt_time::testing::store(dir, n, n.as_bytes()));
        }
    });
    for n in &names {
        assert!(kt_time::testing::provenance(&dir, n).is_some(), "{n}: its provenance row was lost");
        assert_eq!(std::fs::read(dir.join(format!("{n}.bin"))).unwrap(), n.as_bytes());
    }
    let rows = std::fs::read_to_string(dir.join("PROVENANCE")).unwrap();
    assert_eq!(rows.lines().count(), names.len(), "one row per name: {rows}");
    std::fs::remove_dir_all(&dir).unwrap();
}
