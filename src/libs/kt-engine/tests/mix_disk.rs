//! durable-history-and-mix, the mix tier: the kept final mix of an earlier run comes back from the project's
//! cache folder, under a key nothing stale can meet. t4145, t3346–t3352.

use kt_media::MediaSource;
use kt_media::synthetic::{AudioPattern, CheckerSource, SyntheticSource};
use kt_time::Tick;

/// Test t4145 (D5's salt): `AUDIO_PATH_VERSION` is the hash of the files `audio-path.txt` names, the list
/// names what makes the final mix, and a source whose picture is read from a copy keeps its original's
/// sound identity — a kept mix stays when the copy comes or goes.
#[test]
fn t4145_the_mix_salt_follows_its_code_and_the_sound_is_the_originals() {
    let libs = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let list = std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("audio-path.txt")).unwrap();
    let named: Vec<&str> = list.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')).collect();
    let mut files: Vec<std::path::PathBuf> = Vec::new();
    fn all(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
        let mut v: Vec<_> = std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().path()).collect();
        v.sort();
        for p in v {
            if p.is_dir() {
                all(&p, out);
            } else if p.extension().is_some_and(|x| x == "rs" || x == "wgsl") {
                out.push(p);
            }
        }
    }
    for n in &named {
        let p = libs.join(n);
        assert!(p.exists(), "audio-path.txt names {n}, which is not there");
        if p.is_dir() { all(&p, &mut files) } else { files.push(p) }
    }
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    for f in &files {
        for line in std::fs::read_to_string(f).unwrap().lines() {
            let l = line.trim();
            if !l.is_empty() && !l.starts_with("//") {
                for b in l.bytes().chain(*b"\n") {
                    h = (h ^ b as u64).wrapping_mul(0x0000_0100_0000_01b3);
                }
            }
        }
    }
    assert_eq!(h, kt_engine::mix::AUDIO_PATH_VERSION, "the version is not the hash of the files: {named:?}");
    let has = |f: &str| named.iter().any(|n| f == *n || f.starts_with(&format!("{n}/")));
    for f in [
        "kt-engine/src/audio.rs",
        "kt-engine/src/fxstore.rs",
        "kt-engine/src/mix.rs",
        "kt-fx/src/audio/mod.rs",
        "kt-fx/src/audio/warp.rs",
        "kt-fx/src/audio/sinc.rs",
        "kt-ffmpeg/src/source_impl.rs",
        "kt-plugin-api/src/math.rs",
        "kt-plugin-api/src/dsp.rs",
    ] {
        assert!(has(f), "{f} makes the final mix and is not in audio-path.txt");
    }

    // the sound of a copy is the original's; its picture is not
    let original = || Box::new(SyntheticSource::new(Tick(90_000 * 10), AudioPattern::Sine { hz: 220.0 })) as Box<dyn MediaSource>;
    let copy = Box::new(CheckerSource::new(Tick(90_000 * 10), 320, 180)) as Box<dyn MediaSource>;
    let via = kt_media::copy::CopySource::new(original(), copy, None);
    let alone = original();
    assert_eq!(via.sound_identity(), alone.identity(), "a copy's sound is its original's");
    assert_ne!(via.identity(), alone.identity(), "scene guard: its picture is the copy's");
    assert_eq!(alone.sound_identity(), alone.identity(), "a plain source's sound is its identity");
}
