//! Test t3636 (deadline-thread-priority D6; the review of 73b25c86, B1–B3): with the host's priorities installed, a player
//! that plays, composes and prerenders to disk ends with no shared thread lowered. On Linux a new thread inherits its
//! creator's nice: a lowered thread that started a media worker, the scheduler's pool or a device's driver threads left
//! them lowered for the session. Only the leaves are lowered (the trace writer, a drop, fonts, posters); the disk tier's reader decodes the preview's
//! restored moments and stays; every other
//! thread of the process is at most at the main thread's nice.
#![cfg(target_os = "linux")]

use kt_engine::Player;
use kt_engine::render_cache::{Config, Made, RawSegments};
use kt_media::{MediaSource, Quality};
use kt_model::demo::{DemoSources, demo_project};
use kt_model::*;
use kt_time::Tick;
use std::time::{Duration, Instant};

/// The leaves a host lowers (`Want::Background`), by thread name.
/// `mix-disk` and `render-cache-write` write the kept mix and the kept composites while playing, leaves lowered by
/// design (disk-cache-during-play D1, D3); `wand-follow` lays the wand's paths while playing (wand-follow D4).
/// `sched-low-`: the scheduler's lowered pool, the pausable classes' workers (background-during-play D2).
const LOWERED: &[&str] = &["trace-writer", "audio-drop", "fonts", "kt-poster-load", "mix-disk", "render-cache-write", "wand-follow", "sched-low-", "copy-make"];
/// A library's own threads that lower themselves: Mesa's shader disk cache queue runs at the lowest priority by its
/// design (`disk$N`).
const FOREIGN_LOW: &[&str] = &["disk$"];

/// The kernel keeps 15 bytes of a thread's name.
fn named(name: &str, prefix: &str) -> bool {
    let p = &prefix[..prefix.len().min(15)];
    name.starts_with(p) || name.contains(prefix)
}

/// Every thread of this process: (tid, name, nice), read from `/proc/self/task`.
fn threads() -> Vec<(i64, String, i64)> {
    let mut out = Vec::new();
    for e in std::fs::read_dir("/proc/self/task").unwrap().flatten() {
        let tid: i64 = e.file_name().to_string_lossy().parse().unwrap();
        let Ok(stat) = std::fs::read_to_string(e.path().join("stat")) else { continue };
        // the name is in parentheses and may hold spaces: the fields after its closing one
        let Some((head, rest)) = stat.rsplit_once(')') else { continue };
        let name = head.split_once('(').map_or("", |(_, n)| n).to_string();
        // after ")": state (3), ppid … field 19 is nice: the 17th field of the rest
        let nice: i64 = rest.split_whitespace().nth(16).and_then(|v| v.parse().ok()).unwrap_or(0);
        out.push((tid, name, nice));
    }
    out
}

#[test]
fn t3636_a_players_shared_threads_are_not_lowered() {
    kt_plugins_builtin::install();
    // the host's real priorities: lowering needs no permission; a raise the machine refuses changes nothing here
    kt_prio::install();
    let Some(gpu) = kt_gpu::test_engine() else { return };
    let base = threads().iter().find(|t| t.0 == std::process::id() as i64).map(|t| t.2).unwrap();
    let root = tempfile::tempdir().unwrap();
    let p = demo_project(DemoSources::Synth);
    let sources: Vec<(MediaId, Box<dyn MediaSource>)> =
        p.media.iter().map(|m| (m.id, kt_media::factory::open_pseudo(&m.path).unwrap().unwrap())).collect();
    let (player, _ring) = Player::new(p, sources);
    player.set_preview_quality(Quality { width: 160, height: 90 });
    player.set_video_gpu(Some(gpu));
    player.render_cache().set_heavy_for_tests(Some(1));
    player.set_render_cache(Some(Config {
        codec: std::sync::Arc::new(RawSegments),
        root: root.path().to_path_buf(),
        made: Made::of(60),
        cap: None,
    }));
    // the prerender writes and reads its moments; its lanes, decodes and segment readers start what they start
    let grid = player.video_grid();
    let t = grid.align_floor(Tick(4 * 90_000));
    player.note_preview_cost(t, 1_000_000_000, (160, 90));
    player.render_cache().kick();
    let deadline = kt_time::test_deadline();
    while player.disk_picture(t).is_none() {
        assert!(Instant::now() < deadline, "the prerender never wrote the moment");
        std::thread::sleep(Duration::from_millis(20));
    }
    // and the preview composes and plays a moment
    let mut buf = Vec::new();
    while !player.compose_preview_into(Tick(2 * 90_000), &mut buf).1 {
        assert!(Instant::now() < deadline, "the preview never composed");
        std::thread::sleep(Duration::from_millis(10));
    }
    player.play();
    std::thread::sleep(Duration::from_millis(300));
    player.pause();
    let all = threads();
    let lowered: Vec<String> = all
        .iter()
        .filter(|(_, name, nice)| {
            *nice > base && !LOWERED.iter().any(|l| named(name, l)) && !FOREIGN_LOW.iter().any(|l| name.contains(l))
        })
        .map(|(tid, name, nice)| format!("{name} ({tid}): nice {nice}, the process {base}"))
        .collect();
    assert!(lowered.is_empty(), "shared threads lowered: {lowered:#?}");
    // the scene ran the threads it is about
    for name in ["media-worker", "sched-", "prefetch", "audio-render", "render-cache", "render-cache-re"] {
        assert!(all.iter().any(|(_, n, _)| n.starts_with(name)), "scene guard: no {name} thread: {all:?}");
    }
}
