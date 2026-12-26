//! Headless interface of the engine: project round-trip (M1), offline rendering to
//! wav/ppm (M2–M3), streaming export (M7). The basis of golden tests and CI.
//!
//! Media paths of the form `synth:<pattern>` (sine:HZ, ramp, dc:V, impulse, silence)
//! resolve to SyntheticSource — rendering without FFmpeg. Real files — from M3.
//!
//! The project file is its OWN `.kt` format (R.70); OpenTimelineIO is a door in
//! (`import`) and out (`export-otio`), and `roundtrip` checks the door itself.
//!
//! `probe <project.ktren> <from_s> <to_s>` (R.43) answers the question “what
//! sounds at this place”: the effective events AFTER the morpher layers, the prefetch
//! order and, on a separate line, the foreign media in it. It is computed purely
//! by the model — no decode, no FFmpeg, no audio hardware. For a complaint “here
//! the sound comes from another event” it is run FIRST: that is how item 298 was found.
//!
//! `ffmpeg` (windows-build) prints the FFmpeg search report — the folder (or SONAME) and
//! version that loaded, and every rejected candidate with its reason — and exits non-zero
//! when nothing loaded.
//!
//! A native crash (SIGSEGV, SIGBUS, SIGILL, SIGFPE, SIGABRT) prints its report on stderr — the
//! faulting thread, its stack with functions and lines, the other threads — and leaves it in the
//! temporary folder (segv-crashes): the handler writes a raw report and starts `kt-cli
//! crash-report <raw>`, a fresh process, to name the frames. `crash-probe` crashes on purpose, for
//! the test of that path.

/// The process's allocator: jemalloc by default (kkt-26.12.25 з4), `KINETREN_ALLOC=system`
/// the way back; Windows keeps the system allocator. See kt-alloc.
#[global_allocator]
static ALLOC: kt_alloc::KtAlloc = kt_alloc::KtAlloc;


mod editcost;
mod firstframe;
mod framecost;
mod fxcost;
mod fusecost;
mod passcost;
mod gpushare;
mod showcase;
mod streamcost;
mod trace_query;
mod wav;

use kt_engine::{AudioRenderer, DirectFetcher};
use kt_model::{Project, ProjectSettings};
use kt_otio::Retained;
use kt_time::{AUDIO_CHANNELS, AUDIO_SAMPLE_RATE, Tick};

fn main() {
    // frame-sized buffers go back to the system when freed (export-throughput D11)
    kt_media::frame_alloc::return_large_frames_to_os();
    // a throwaway process that meets a hardware driver for the export (hw-encode-context D10)
    kt_ffmpeg::hw_trial::serve_with(Some(kt_ffmpeg::hw_trial::Host { surface: kt_gpu::surface::hosted }));
    // the threads that keep a deadline ask the system, the background gives up (deadline-thread-priority): `preview`
    // plays through the same player as the editor
    kt_prio::install();
    let args: Vec<String> = std::env::args().skip(1).collect();
    // the symbolizer the crash handler starts: it must not install a handler of its own
    if args.first().map(String::as_str) == Some("crash-report") {
        std::process::exit(crash_report(&args));
    }
    install_crash_handler();
    // `--trace DIR` on any command: record the run's structured trace there (structured-telemetry)
    let mut args = args;
    if let Some(i) = args.iter().position(|a| a == "--trace")
        && args.first().map(String::as_str) != Some("trace")
        && let Some(dir) = args.get(i + 1).cloned()
    {
        kt_time::trace::install(kt_time::trace::Config::new(Some(dir.into()), &format!("kt-cli {}", kt_version::FULL)));
        kt_time::trace::machine("args", &args.join(" "));
        // every adapter, the monitors' cards, the power choice (load-report-into-trace)
        kt_gpu::trace_machine();
        args.drain(i..i + 2);
    }
    // `--cache-dir DIR` on any command: the project's caches lie there in this run
    if let Some(i) = args.iter().position(|a| a == "--cache-dir")
        && let Some(dir) = args.get(i + 1).cloned()
    {
        let _ = CACHE_DIR.set(dir.into());
        args.drain(i..i + 2);
    }
    kt_media::cache_folder::set_data_root(&kt_dirs::tool_dir());
    let code = run(&args);
    if !kt_time::trace::flush() {
        eprintln!("the trace lacks its last records: the disk did not take them in time");
    }
    std::process::exit(code);
}

/// The native-crash handler (segv-crashes): the raw report into the temporary folder, then this
/// binary's `crash-report` names the frames.
fn install_crash_handler() {
    let raw = std::env::temp_dir().join(format!("kt-cli-crash-{}.raw", std::process::id()));
    let symbolizer = std::env::current_exe().ok().map(|e| vec![e.into_os_string(), "crash-report".into()]);
    kt_crash::install(&kt_crash::Config { raw, header: format!("kt-cli {}", kt_version::FULL), symbolizer });
}

/// `crash-report <raw>`: the report a person reads, on stderr and beside the raw one (`.txt`).
fn crash_report(args: &[String]) -> i32 {
    let Some(raw) = args.get(1).map(std::path::Path::new) else {
        eprintln!("usage: kt-cli crash-report <crash.raw>");
        return 2;
    };
    let out = raw.with_extension("txt");
    match kt_crash::symbolize_file(raw, &out) {
        Ok(summary) => {
            eprint!("{}", std::fs::read_to_string(&out).unwrap_or_default());
            eprintln!("kt-cli: {}; the report is in {}", summary.unwrap_or_default(), out.display());
            0
        }
        Err(e) => {
            eprintln!("kt-cli: the crash report {} could not be read: {e}", raw.display());
            1
        }
    }
}

// Parsing of pseudo-paths (`synth:`, `gen:`) — the SINGLE factory of kt-media
// (R.52). A second, case-SENSITIVE copy of `synth_pattern` lived here, and
// the copies were already drifting apart (footnote of item 211).

/// The arms of an event's or a track's graph (fx-graph-dag): a line per slot with what its inputs read (a slot
/// that reaches no Output is marked), and a line per read the layer makes beyond its own.
fn graph_lines(fx: &[kt_model::FxInstance], fx_in: &[kt_model::fx_graph::SlotInputs]) -> Vec<String> {
    use kt_model::fx_graph::{self, Node, Socket};
    let name = |n: Node| match n {
        Node::Source => "source".to_string(),
        Node::Slot(j, 0) => format!("{j}:{}", fx[j].tag()),
        // an extra output (fx-graph-outputs): the slot and the output's number
        Node::Slot(j, k) => format!("{j}:{}.{k}", fx[j].tag()),
    };
    let live = fx_graph::reaches_output(fx_in, fx.len());
    let mut out: Vec<String> = (0..fx.len())
        .map(|i| {
            let ins: Vec<String> = fx_graph::reads_of(fx_in, i)
                .map(|(n, s)| match s {
                    Socket::Main => name(n),
                    Socket::Second => format!("foreground {}", name(n)),
                    Socket::Matte => format!("matte {}", name(n)),
                    Socket::More(k) => format!("input {} {}", usize::from(k) + 3, name(n)),
                })
                .collect();
            format!("graph {i}:{} <- {}{}", fx[i].tag(), ins.join(", "), if live[i] { "" } else { "  (dangles)" })
        })
        .collect();
    out.extend(fx_graph::reads(fx, fx_in).iter().map(|r| format!("second read opened by {}:{}", r.slot, fx[r.slot].tag())));
    out
}

/// What the engine reads in the range [from, to) seconds of the timeline.
///
/// It prints TWO things, and a mismatch between them is by itself a diagnosis:
/// the effective events (after the morpher layers) and the prefetch order — that very
/// list of `(media, bursts)` by which the cache warms and the source is read.
/// The range's pictures decoded on this machine's device and on its processor, and those that differ
/// (device-decode-sources D2: the proof of a file is its first keyframe, this is the rest).
fn decode_check(project: &Project, from: f64, to: f64) -> i32 {
    use kt_media::MediaSource;
    let video = kt_engine::VideoRenderer::new(project);
    let q = kt_media::Quality { width: project.settings.width.max(2), height: project.settings.height.max(2) };
    let at = |s: f64| Tick((s * kt_time::TICK_HZ as f64) as i64);
    let mut keys: std::collections::BTreeMap<u64, std::collections::BTreeSet<Tick>> = Default::default();
    for (m, pts, _) in video.wanted_frames(kt_time::TickRange::new(at(from), at(to)), q) {
        keys.entry(m.0).or_default().insert(pts);
    }
    let mut differing = 0;
    for m in &project.media {
        let Some(keys) = keys.get(&m.id.0) else { continue };
        if kt_model::is_pseudo_path(&m.path) {
            continue;
        }
        let open = |device: bool| match device {
            true => kt_media::ffmpeg::FfmpegSource::open_for_device(&m.path, None),
            false => kt_media::ffmpeg::FfmpegSource::open(&m.path),
        };
        let (mut dev, mut cpu) = match (open(true), open(false)) {
            (Ok(d), Ok(c)) => (d, c),
            (Err(e), _) | (_, Err(e)) => {
                println!("{}: {e}", m.path);
                continue;
            }
        };
        let (mut n, mut wrong) = (0, Vec::new());
        for k in keys {
            match (dev.read_video_frame(*k, None), cpu.read_video_frame(*k, None)) {
                (Ok(a), Ok(b)) => {
                    n += 1;
                    if a.rgba != b.rgba {
                        wrong.push(*k);
                    }
                }
                (Err(_), Err(_)) => {}
                _ => wrong.push(*k),
            }
        }
        let on = dev.decode_stats();
        let by = match on.by {
            Some(Ok(d)) => d,
            Some(Err(why)) => format!("the processor ({why})"),
            None => "nothing".into(),
        };
        let first = wrong.first().map_or(String::new(), |t| format!(", the first at {:.3} s", t.0 as f64 / kt_time::TICK_HZ as f64));
        println!("{}: {n} pictures, {} on {by}; differing: {}{first}", m.path, on.device, wrong.len());
        differing += wrong.len();
    }
    println!("decode check: {differing} differing pictures");
    (differing > 0) as i32
}

fn probe_range(
    project: &Project,
    project_path: Option<&str>,
    from: f64,
    to: f64,
    time_with: Option<&str>,
) -> i32 {
    let names: std::collections::HashMap<u64, &str> =
        project.media.iter().map(|m| (m.id.0, m.path.as_str())).collect();
    let short = |id: u64| -> String {
        names
            .get(&id)
            .map(|p| p.rsplit('/').next().unwrap_or(p).chars().take(46).collect())
            .unwrap_or_else(|| format!("<no media {id}>"))
    };
    let t0 = Tick((from * kt_time::TICK_HZ as f64) as i64);
    let t1 = Tick((to * kt_time::TICK_HZ as f64) as i64);
    println!(
        "project: {} clips, {} morphers, {} media",
        project.clips.len(),
        project.morphers.len(),
        project.media.len()
    );
    println!("range {from:.3}..{to:.3} s");

    // TRACKS (R.62): the first thing to ask about a complaint “the track can’t be
    // heard” and “the picture is lighter than in the preview”. ALL rows are printed,
    // not only the special ones: “the track is in place and untouched by anything” is
    // the same answer as “muted”.
    println!("\n-- tracks --");
    let sil = kt_model::silenced_tracks(project);
    for (kind, lane) in project.rows() {
        let Some(t) = project.track_at(kind, lane) else { continue };
        let mut flags: Vec<String> = Vec::new();
        if t.mute {
            flags.push("MUTE".into());
        }
        if t.solo {
            flags.push("SOLO".into());
        }
        if t.lock {
            flags.push("LOCK".into());
        }
        // “stage” — the cost and the place: for audio this is its own chain on the SUM of
        // events, for video an implicit reel in the plan (the composite of the track
        // as a whole). Its presence explains both the sound and the cost.
        let stage = match kind {
            kt_model::LaneKind::Audio if t.needs_audio_stage() => " stage:audio",
            kt_model::LaneKind::Video if t.needs_video_stage() => " stage:video",
            _ => "",
        };
        let level = match kind {
            // the track's heard gain (program-loudness-levels D10): the fader plus its computed part
            kt_model::LaneKind::Audio => format!("{:+.1} dB", project.track_gain(t.id)),
            kt_model::LaneKind::Video => format!("opacity {:.2}", t.opacity),
            _ => "—".into(),
        };
        let fx = if t.fx.is_empty() {
            String::new()
        } else {
            format!("  fx {}{}", t.fx.len(), if t.fx_off { " (off)" } else { "" })
        };
        println!(
            "  {:<8} {:?} {}  blend {:?}  [{}]{}{}",
            t.label(lane),
            kind,
            level,
            t.blend,
            flags.join(" "),
            fx,
            stage
        );
        if !t.fx_in.is_empty() {
            for line in graph_lines(&t.fx, &t.fx_in) {
                println!("      {line}");
            }
        }
    }
    // SOLO — on a separate line: “one track is audible” is worked out by it, and not
    // by listing the switches on every row.
    if !sil.solo.is_empty() {
        println!("  solo active: {} — other tracks of these kinds are silent", sil.solo.join(", "));
    }
    if !sil.muted.is_empty() {
        println!("  muted: {} — they will not be in the file either", sil.muted.join(", "));
    }

    // NESTING (R.50): “to understand where the frame comes from, enter N levels” —
    // that is our minus, not a feature. The tree is printed at once and in full.
    if !project.sequences.is_empty() {
        println!("\n-- nested reels --");
        fn print_reel(p: &kt_model::Project, id: kt_model::MediaId, depth: usize, path: &str) {
            let Some(s) = p.sequence(id) else { return };
            let here =
                if path.is_empty() { s.name.clone() } else { format!("{path} / {}", s.name) };
            println!(
                "  {:indent$}{} (media {}) — {} clips, {} places, ends {:.3} s",
                "",
                here,
                id.0,
                s.clips.len(),
                p.sequence_uses(id),
                s.end().as_secs_f64(),
                indent = depth * 2
            );
            // PUBLIC PARAMETERS (R.59, stage 3): the first thing to ask about a complaint
            // “two releases play the same title”.
            for pp in &s.published {
                println!(
                    "  {:indent$}  published {:?} '{}' -> clip {:?} {}",
                    "",
                    pp.id,
                    pp.name,
                    pp.target.clip,
                    pp.target.param,
                    indent = depth * 2
                );
            }
            for c in &s.clips {
                if p.sequence(c.media).is_some() {
                    print_reel(p, c.media, depth + 1, &here);
                }
            }
        }
        for s in &project.sequences {
            // root reels — those that stand directly in the edit
            if project.clips.iter().any(|c| c.media == s.id) {
                print_reel(project, s.id, 0, "");
            }
        }
        let orphan: Vec<&str> = project
            .sequences
            .iter()
            .filter(|s| project.sequence_uses(s.id) == 0)
            .map(|s| s.name.as_str())
            .collect();
        if !orphan.is_empty() {
            println!("  unused: {}", orphan.join(", "));
        }
    }

    println!("\n-- effective clips (after morph layers) --");
    let eff = project.effective_clips();
    let mut shown = 0;
    for c in &eff {
        let end = c.start + c.duration;
        if c.start >= t1 || end <= t0 {
            continue;
        }
        shown += 1;
        println!(
            "  {:?} {:?} lane {} {:.3}..{:.3} s  media {} ({})  in {:.3} s{}{}",
            c.id,
            c.kind,
            c.lane,
            c.start.as_secs_f64(),
            end.as_secs_f64(),
            c.media.0,
            short(c.media.0),
            c.source_in.as_secs_f64(),
            if c.reversed { "  REVERSED" } else { "" },
            if c.fx.is_empty() { String::new() } else { format!("  fx {}", c.fx.len()) }
        );
        // a chain that branches (fx-graph-dag): what every slot reads, and the reads beyond its own
        if !c.fx_in.is_empty() {
            for line in graph_lines(&c.fx, &c.fx_in) {
                println!("      {line}");
            }
        }
        // SIGNED SPEED (R.57): from a single “warped” one cannot see either the
        // direction, or which piece of material the event occupies —
        // and a complaint “it plays the wrong thing” is worked out precisely by these numbers.
        if let Some(w) = kt_model::clip_warp(c) {
            let (lo, hi) = w.span();
            let rates: Vec<f64> =
                (0..=10).map(|i| kt_model::eff_rate(w.base(), w.prof(), i as f64 / 10.0)).collect();
            let rmin = rates.iter().cloned().fold(f64::INFINITY, f64::min);
            let rmax = rates.iter().cloned().fold(f64::NEG_INFINITY, f64::max);
            println!(
                "      warped: rate {rmin:.2}..{rmax:.2}, material {:.3}..{:.3} s, {:.3} s consumed",
                kt_time::Tick(c.source_in.0 + lo).as_secs_f64(),
                kt_time::Tick(c.source_in.0 + hi).as_secs_f64(),
                kt_time::Tick(w.used()).as_secs_f64(),
            );
        }
        // TAIL BEYOND THE MATERIAL (R.63 item 2): the first thing to ask about a
        // complaint “silence at the end”. The length is not always known (a generator,
        // a reel, a file that is not open) — we stay silent only then.
        if let Some(at) =
            kt_model::material_end_on_timeline(c, project.media_duration(c.media))
        {
            println!(
                "      material ends at {:.3} s (event goes to {:.3} s): \
                 silence and a held frame past it, not starvation",
                kt_time::Tick(at).as_secs_f64(),
                (c.start + c.duration).as_secs_f64(),
            );
        }
    }
    if shown == 0 {
        println!("  (none)");
    }
    // PATH of each event of an attachment: without it, “sound from another event”
    // in a nested edit cannot be parsed (R.50, B6).
    for c in &project.clips {
        let end = c.start + c.duration;
        if c.start >= t1 || end <= t0 {
            continue;
        }
        let Some(s) = project.sequence(c.media) else { continue };
        // The ACTUAL window, not the length on the timeline (R.56, item 448): for a
        // stretched instance the reel is consumed not at the same speed, and
        // a “complaint about another place” is parsed precisely by these numbers.
        // The mirrored one plays the same window IN THE OPPOSITE direction — the bounds are the same.
        // The bounds are the material’s TRAVEL (R.57): with a signed speed
        // “consumed” is more than what has passed, and by it the window would be wider than the
        // real one.
        let warp = kt_model::clip_warp(c);
        let (lo, hi) = match &warp {
            Some(w) => w.span(),
            None => (0, c.duration.0),
        };
        println!(
            "  {:?} is a NESTED REEL '{}' — its content plays at {:.3}..{:.3} s of the reel{}{}",
            c.id,
            s.name,
            kt_time::Tick(c.source_in.0 + lo).as_secs_f64(),
            kt_time::Tick(c.source_in.0 + hi).as_secs_f64(),
            match &warp {
                Some(w) =>
                    format!("  (warped, {:.3} s consumed)", kt_time::Tick(w.used()).as_secs_f64()),
                None => String::new(),
            },
            if c.reversed { "  REVERSED" } else { "" }
        );
        // Overrides of THIS instance — in the same list: “why is there
        // a different text here” is answered by one line.
        for o in &c.overrides {
            let name = s
                .published
                .iter()
                .find(|x| x.id == o.pub_id)
                .map(|x| x.name.as_str())
                .unwrap_or("<dangling>");
            println!("    override {:?} '{}' = {:?}", o.pub_id, name, o.value);
        }
    }

    // What the morpher layers CHANGED against the file (R.43, item 298): a substituted
    // source and a foreign warp — exactly the two troubles that the user
    // heard as “sound from another event” and saw as “the curves don’t
    // work”. We compare the piece with its original by `slice_origin`.
    let orig: std::collections::HashMap<u64, &kt_model::ClipEvent> =
        project.clips.iter().map(|c| (c.id.0, c)).collect();
    let mut changed = Vec::new();
    for c in &eff {
        let end = c.start + c.duration;
        if c.start >= t1 || end <= t0 {
            continue;
        }
        let key = kt_model::slice_origin(c.id).unwrap_or(c.id);
        let Some(o) = orig.get(&key.0) else { continue };
        // we compare against the UNPATCHED piece of the same window, not against the whole
        // event: the cut itself moves `source_in`, and without this
        // every piece would look “changed”
        let plain = kt_model::slice_source_in(o, kt_time::TickRange::new(c.start, end));
        let mut what = Vec::new();
        if c.media != o.media {
            what.push(format!("media {} -> {}", o.media.0, c.media.0));
        }
        if c.source_in != plain {
            what.push(format!(
                "in {:.3} -> {:.3} s",
                plain.as_secs_f64(),
                c.source_in.as_secs_f64()
            ));
        }
        let w = |f: &[kt_model::FxInstance]| f.iter().filter(|f| f.warps_time()).count();
        if w(&c.fx) > w(&o.fx) {
            what.push("time warp added by a layer".into());
        }
        if c.fx.len() != o.fx.len() {
            what.push(format!("fx {} -> {}", o.fx.len(), c.fx.len()));
        }
        if !what.is_empty() {
            changed.push(format!("  {:?}: {}", c.id, what.join(", ")));
        }
    }
    println!("\n-- what morph layers changed here --");
    if changed.is_empty() {
        println!("  (nothing)");
    } else {
        for line in &changed {
            println!("{line}");
        }
    }

    // The cost of building the engine and the number of events with a WARP (R.43, item 298):
    // a slowed&reverb layer that reaches the whole project hands the warp to
    // every event below its line — and warp on audio is a resampler and
    // a pre-roll on EVERY event. That is exactly where the render thread used to stall.
    let t = std::time::Instant::now();
    let eff_all = project.effective_clips();
    let eff_ms = t.elapsed().as_secs_f64() * 1e3;
    let warped_file = project.clips.iter().filter(|c| c.fx.iter().any(|f| f.warps_time())).count();
    let warped_eff = eff_all.iter().filter(|c| c.fx.iter().any(|f| f.warps_time())).count();
    let t = std::time::Instant::now();
    let (built, audio_walks) = kt_time::cost::meter(|| AudioRenderer::new(project));
    let new_ms = t.elapsed().as_secs_f64() * 1e3;
    // `sync_fx` creates a processor for EVERY event with a chain, and a
    // warp inside has a sinc resampler: exactly there the render thread stalled.
    let mut store = kt_engine::FxStateStore::new();
    let t = std::time::Instant::now();
    built.sync_fx(&mut store);
    let sync_ms = t.elapsed().as_secs_f64() * 1e3;
    println!("\n-- build cost --");
    println!("  effective_clips: {} clips in {eff_ms:.0} ms", eff_all.len());
    println!("  AudioRenderer::new: {new_ms:.0} ms");
    // the video renderer an edit builds on the UI thread (`Player::set_project`, ui-never-waits)
    let t = std::time::Instant::now();
    let (_, video_walks) = kt_time::cost::meter(|| kt_engine::VideoRenderer::new(project));
    println!("  VideoRenderer::new: {:.0} ms", t.elapsed().as_secs_f64() * 1e3);
    // what the builds walked (builder-cost-guard): a count that grows with the square of the
    // project shows here before it shows on a clock
    let walks = |c: &kt_time::cost::Costs| {
        kt_time::cost::Cost::ALL
            .iter()
            .map(|r| format!("{} {}", r.name(), c[*r as usize]))
            .collect::<Vec<_>>()
            .join(", ")
    };
    println!("  audio build walked: {}", walks(&audio_walks));
    println!("  video build walked: {}", walks(&video_walks));
    // what the NEXT build of the same project costs — the next consumer of an edit (2 audio + 2–3
    // video builds), or an edit elsewhere: the compiled curves are kept by content
    // (compiled-curves); beside it the same rebuild with the profile memo bypassed. Best of three,
    // so a loaded machine shows the work rather than the queue.
    let rebuild = || {
        let mut best = [f64::INFINITY; 3];
        for _ in 0..3 {
            let t = std::time::Instant::now();
            drop(project.effective_clips());
            let a = t.elapsed().as_secs_f64() * 1e3;
            let t = std::time::Instant::now();
            drop(AudioRenderer::new(project));
            let b = t.elapsed().as_secs_f64() * 1e3;
            let t = std::time::Instant::now();
            drop(kt_engine::VideoRenderer::new(project));
            let c = t.elapsed().as_secs_f64() * 1e3;
            for (m, v) in best.iter_mut().zip([a, b, c]) {
                *m = m.min(v);
            }
        }
        best
    };
    let [ra, rb, rc] = rebuild();
    let [na, nb, nc] = kt_model::without_profile_memo(rebuild);
    println!(
        "  rebuild of the unchanged project: effective_clips {ra:.1}, audio {rb:.1}, video {rc:.1} ms \
         (recompiling every curve: {na:.1}, {nb:.1}, {nc:.1} ms)"
    );
    println!("  sync_fx (FX processors): {sync_ms:.0} ms");
    println!("  clips with a time warp: {warped_file} in the file, {warped_eff} after layers");

    println!("\n-- prefetch order (what is actually read) --");
    let r = AudioRenderer::new(project);
    let frames = t0.to_audio_frames()..t1.to_audio_frames();
    // this is counted on EVERY prefetch pass, that is, constantly during
    // playback — and not once when opening
    let t = std::time::Instant::now();
    let want = r.wanted_audio_bursts(frames.clone());
    let want_ms = t.elapsed().as_secs_f64() * 1e3;
    println!("  wanted_audio_bursts (every prefetch pass): {want_ms:.1} ms");
    if want.is_empty() {
        println!("  (empty)");
    }
    for (media, bursts) in &want {
        let s0 = bursts.start * kt_time::AUDIO_BURST_FRAMES as i64;
        let s1 = bursts.end * kt_time::AUDIO_BURST_FRAMES as i64;
        println!(
            "  media {} ({}): bursts {}..{} = source {:.3}..{:.3} s",
            media.0,
            short(media.0),
            bursts.start,
            bursts.end,
            s0 as f64 / AUDIO_SAMPLE_RATE as f64,
            s1 as f64 / AUDIO_SAMPLE_RATE as f64
        );
    }

    // WHAT AND AT WHAT SIZE will be decoded (R.46, item 322): the decode scale step
    // of a clip is a function of the chain, the native size of the file and Quality, and when
    // “zoom still smears” — look here first
    println!("\n-- video decode order --");
    let q = kt_media::Quality {
        width: project.settings.width.max(2) & !1,
        height: project.settings.height.max(2) & !1,
    };
    let facts = project_path.map(|p| media_facts(project, p)).unwrap_or_default();
    let vr = kt_engine::VideoRenderer::new_with_facts(project, &facts);
    println!("  quality (project): {}x{}", q.width, q.height);
    for (id, dq) in vr.video_decode_qualities(q) {
        let media = eff_all.iter().find(|c| c.id == id).map(|c| c.media.0);
        let nat = media
            .and_then(|m| facts.natives.get(&kt_model::MediaId(m)))
            .map(|(w, h)| format!("{w}x{h}"))
            .unwrap_or_else(|| "unknown".into());
        println!(
            "  clip {} ({}): native {}, stage x{} -> decode {}x{}",
            id.0,
            media.map(short).unwrap_or_else(|| "<none>".into()),
            nat,
            (dq.width / q.width.max(1)).max(1),
            dq.width,
            dq.height
        );
    }
    // CONFORM RULE (R.62): for a complaint “the picture is stretched/cropped/with
    // margins” look here — the event rule (allowed by the project), the kind of
    // source (native × SAR), the frame on the canvas and the decode size
    println!("\n-- conform (frame rule) --");
    println!("  project rule: {:?}", project.settings.conform);
    for c in eff_all.iter().filter(|c| c.kind == kt_model::ClipKind::Video) {
        if c.start >= t1 || c.start + c.duration <= t0 {
            continue;
        }
        let rule = c.geometry.rule.resolve(project.settings.conform);
        // the same function the renderer's lead calls (still-image-frame-rule, D2)
        let view = kt_engine::video::lead_view(project, &facts, c, c.media);
        let canvas = (q.width as f64, q.height as f64);
        let raster = (project.settings.width, project.settings.height);
        let frame = kt_fx::conform::LeadCtx::new(view, rule).in_raster(raster).dest(view, canvas);
        let g = kt_fx::conform::conform_geometry(
            view,
            (q.width, q.height),
            rule,
            [c.geometry.crop_l, c.geometry.crop_t, c.geometry.crop_r, c.geometry.crop_b],
        );
        println!(
            "  conform clip {}: rule={:?} ({:?} on the event) view={} frame={:.0}x{:.0} decode={}x{} node@{}{}",
            c.id.0,
            rule,
            c.geometry.rule,
            view.map(|(w, h)| format!("{w:.0}x{h:.0}")).unwrap_or_else(|| "unknown/stretch".into()),
            frame.0,
            frame.1,
            g.decode.0,
            g.decode.1,
            c.geometry_pos,
            if c.geometry.params_identity() { "" } else { " (node not identity)" }
        );
    }
    let mut per_q: std::collections::BTreeMap<(u64, u32, u32), usize> = Default::default();
    for (media, _, dq) in vr.wanted_frames(kt_time::TickRange::new(t0, t1), q) {
        *per_q.entry((media.0, dq.width, dq.height)).or_default() += 1;
    }
    if per_q.is_empty() {
        println!("  (no video frames in this range)");
    }
    for ((media, w, h), n) in per_q {
        println!("  media {} ({}): {n} frames at {w}x{h}", media, short(media));
    }

    // the main question of the complaint: is there not a media ordered here that
    // is absent at this place for every event
    let placed: std::collections::BTreeSet<u64> = eff
        .iter()
        .filter(|c| c.start < t1 && c.start + c.duration > t0)
        .map(|c| c.media.0)
        .collect();
    let foreign: Vec<u64> = want.iter().map(|(m, _)| m.0).filter(|m| !placed.contains(m)).collect();
    if foreign.is_empty() {
        println!("\nno foreign media in the order");
    } else {
        for m in foreign {
            println!("\nFOREIGN MEDIA IN THE ORDER: {} ({})", m, short(m));
        }
    }

    probe_prefetch(project, &facts, t0, t1);
    if let Some(g) = &project.program {
        println!(
        "\nprogram stage: {:+.1} dB at {:.1} dBTP, after the mix above (not in it)",
        g.trim_db + g.measured.map(|m| m.gain_db).unwrap_or(0.0),
        project.loudness.ceiling_dbtp
    );
    }

    // --time: DOES THE ENGINE KEEP UP rendering this place (R.43, item 301).
    // After item 294 the starvation of the ring (“right underrun”) no longer stalls
    // the clock — it is heard as silence, and without a number there is nothing to compare it with. Here
    // this is the number: the share of real time eaten by ONE audio render
    // of this place, on a warm cache and without the UI.
    if let Some(path) = time_with {
        // THROUGH THE CACHE, as in the program: without it the measurement would count
        // decoding anew for every burst, and for reverse the reading goes BACK along the file —
        // that is a completely different cost order and not what the user experiences
        // on repeat (R.43, item 302).
        let cache =
            std::sync::Arc::new(kt_cache::BurstCache::new(kt_cache::CacheConfig::default()));
        let mut fetcher = match open_sources(project, path, false, Some(cache)) {
            Ok(f) => f,
            Err(e) => {
                eprintln!("{e}");
                return 1;
            }
        };
        let (fa, fb) = (t0.to_audio_frames(), t1.to_audio_frames());
        let mut store = kt_engine::FxStateStore::new();
        r.sync_fx(&mut store);
        let mut out = vec![0f32; kt_time::AUDIO_BURST_FRAMES * AUDIO_CHANNELS];
        let step = kt_time::AUDIO_BURST_FRAMES as i64;
        // the first lap warms the cache and sets up the FX states
        let mut pos = fa;
        while pos < fb {
            r.render_frames_with(&mut fetcher, &mut store, pos, &mut out);
            pos += step;
        }
        let start = std::time::Instant::now();
        let mut under = 0u64;
        let mut warm = 0u64;
        let mut pos = fa;
        while pos < fb {
            let st = r.render_frames_with(&mut fetcher, &mut store, pos, &mut out);
            under += st.underruns;
            warm += st.nest_warmups;
            pos += step;
        }
        let ms = start.elapsed().as_secs_f64() * 1e3;
        let span_ms = (to - from) * 1000.0;
        println!("\n-- audio render cost (warm cache, no UI) --");
        println!(
            "  linear: {ms:.0} ms for {:.3} s = {:.0}% of real time, underruns {under}",
            to - from,
            ms / span_ms * 100.0
        );
        // THE COST OF THE SUB-MIX (R.55, C4): bursts computed for nothing during
        // the pre-roll of the nested reel producer’s move. They are not heard, but
        // by them one sees the cost of reverse and stretch on an attachment — and whether
        // the order window has diverged from what the producer reads (then they
        // grow systematically).
        if warm > 0 {
            println!(
                "  nest submix warmups: {warm} bursts ({:.0} ms of reel time)",
                warm as f64 * kt_time::AUDIO_BURST_FRAMES as f64 / 48.0
            );
        }

        // THE SAME PLACE ON REPEAT: a region is played through `render_looped_with`,
        // and the wrap-around has its own cost (R.43). A short region wraps more often,
        // so “how much a second costs” there may differ from
        // a linear run — it is exactly this that the user complained about
        // (“a region with more reverses — smooth as butter, a region inside an event —
        // the underruns grow”).
        let laps = 4i64;
        let mut store = kt_engine::FxStateStore::new();
        r.sync_fx(&mut store);
        let mut pos = fa;
        let total = (fb - fa) * laps;
        let mut done = 0i64;
        while done < total.min(fb - fa) {
            r.render_looped_with(&mut fetcher, &mut store, fa..fb, pos, &mut out);
            pos = fa + (pos - fa + step).rem_euclid(fb - fa);
            done += step;
        }
        let start = std::time::Instant::now();
        let mut under_l = 0u64;
        let mut done = 0i64;
        while done < total {
            under_l +=
                r.render_looped_with(&mut fetcher, &mut store, fa..fb, pos, &mut out).underruns;
            pos = fa + (pos - fa + step).rem_euclid(fb - fa);
            done += step;
        }
        let ms_l = start.elapsed().as_secs_f64() * 1e3;
        let span_l = span_ms * laps as f64;
        println!(
            "  looped ({laps} laps): {ms_l:.0} ms for {:.3} s = {:.0}% of real time, underruns {under_l}",
            (to - from) * laps as f64,
            ms_l / span_l * 100.0
        );
        if ms > span_ms || ms_l > span_l {
            println!("  OVER BUDGET: audio alone cannot keep up here");
        }
        if let Err(e) = probe_video_cost(project, path, t0, t1) {
            eprintln!("{e}");
            return 1;
        }
    }
    0
}

/// THE VIDEO PREFETCH WINDOW against the cache (video-prefetch-thrash): what one pass asks
/// for (frames × decode size, every layer) and what an infinitely fast decoder plus
/// playback do to a cache of the program's size. No file is decoded: a key is filled with
/// a frame of its decode size, the read is the plan's own `frame_plan`. "Dropped before
/// the first read" here is the performance panel's prefetch thrash, without the timing of
/// a live run — the first thing to look at when the panel reports it.
fn probe_prefetch(project: &Project, facts: &kt_engine::SourceFacts, t0: Tick, t1: Tick) {
    let video = kt_engine::VideoRenderer::new_with_facts(project, facts);
    let budget = kt_cache::CacheConfig::default().max_video_bytes;
    let step = video.grid.frame_step();
    let (pw, ph) = (project.settings.width.max(2), project.settings.height.max(2));
    println!("\n-- video prefetch window (cache {} MB, no decoding) --", budget >> 20);
    // the player's starting preview, then the preview menu's 1/2 and 1/1
    for q in [
        kt_media::Quality { width: 640, height: 360 },
        kt_media::Quality { width: (pw / 2) & !1, height: (ph / 2) & !1 },
        kt_media::Quality { width: pw & !1, height: ph & !1 },
    ] {
        let (mut worst_bytes, mut worst_frames, mut worst_t) = (0usize, 0, t0);
        let mut t = video.grid.align_floor(t0);
        while t < t1 {
            let wants = kt_engine::video_prefetch_wants(&video, t, q, None, budget);
            let bytes: usize =
                wants.iter().map(|(_, _, dq)| dq.width as usize * dq.height as usize * 4).sum();
            if bytes > worst_bytes {
                (worst_bytes, worst_frames, worst_t) = (bytes, wants.len(), t);
            }
            t = Tick(t.0 + step);
        }
        let cache = kt_cache::BurstCache::new(kt_cache::CacheConfig::default());
        kt_engine::simulate_video_playback(&video, &cache, t0, t1, q);
        let s = cache.stats();
        let lookups = (s.video_hits + s.video_misses).max(1);
        println!(
            "  preview {}x{}: worst pass at {:.2} s asks {} frames = {} MB (budget {} MB); \
             played: dropped before the first read {} (abandoned {}), video hit {:.0}%",
            q.width,
            q.height,
            worst_t.0 as f64 / kt_time::TICK_HZ as f64,
            worst_frames,
            worst_bytes >> 20,
            budget >> 20,
            s.unused_evictions,
            s.abandoned_evictions,
            s.video_hits as f64 / lookups as f64 * 100.0
        );
    }
}

/// `probe --time`, the VIDEO half (morpher-event-grid-cost, D1): what composing each frame of
/// the range costs at the project raster. The frames are decoded into a cache FIRST, so the times
/// are the compose alone; the counts (passes, sub-samples) come from the executor that ran
/// (`FrameCost`), the time from the wall clock — a diagnostic, it writes no bytes.
fn probe_video_cost(project: &Project, path: &str, t0: Tick, t1: Tick) -> Result<(), String> {
    let mut fetcher = open_sources(project, path, false, None)?;
    let addrs: Vec<kt_model::MediaId> = project
        .media
        .iter()
        .map(|m| m.id)
        .chain(kt_engine::gen_sources(project).into_iter().map(|(a, _)| a))
        .collect();
    let mut facts = kt_engine::SourceFacts::default();
    for a in &addrs {
        if let Some(s) = fetcher.source_mut(*a) {
            facts.observe(*a, s.info());
        }
    }
    let mut video = kt_engine::VideoRenderer::new_with_facts(project, &facts);
    let q = kt_media::Quality { width: project.settings.width, height: project.settings.height };
    let cache = std::sync::Arc::new(kt_cache::BurstCache::new(kt_cache::CacheConfig {
        max_audio_bytes: 1,
        max_video_bytes: 2 << 30,
    }));
    for a in &addrs {
        if let Some(s) = fetcher.source_mut(*a) {
            kt_engine::export::adopt_source(&cache, *a, s.as_ref());
        }
    }
    video.set_source_idents(cache.ident_reader());
    let start = video.grid.align_floor(t0);
    let mut per: std::collections::BTreeMap<(kt_model::MediaId, kt_media::Quality), Vec<Tick>> =
        Default::default();
    for (m, pts, dq) in video.wanted_frames(kt_time::TickRange::new(start, t1), q) {
        per.entry((m, dq)).or_default().push(pts);
    }
    for ((m, dq), keys) in per {
        if let Some(s) = fetcher.source_mut(m) {
            let sid = kt_engine::source_id(m);
            let _ = s.read_video_span(&keys, Some(dq), &mut |k, f| {
                cache.insert_video(sid, Some(dq), kt_engine::video_cache_idx(k), f.into());
            });
        }
    }
    let gpu = kt_gpu::GpuContext::new_headless().and_then(kt_gpu::GpuFxEngine::new).map_err(|e| format!("no video device: {e}"))?;
    let backend = {
        use kt_engine::VideoGpuExec as _;
        format!("GPU ({})", gpu.info().name)
    };
    let step = video.grid.frame_step();
    let mut ms = Vec::new();
    let (mut passes, mut subs, mut snaps, mut mixes, mut max_subs) = (0u64, 0u64, 0u64, 0u64, 0u64);
    let mut unknown = false;
    let mut incomplete = 0u64;
    let mut buf = Vec::new();
    let mut t = start;
    while t < t1 {
        let clock = std::time::Instant::now();
        let (complete, cost) = {
            use kt_engine::VideoGpuExec as _;
            let plan = video.frame_plan(&cache, t, q);
            let c = gpu.execute_into(&plan, &mut buf).map_err(|e| format!("gpu: {e:?}"))?;
            (c, gpu.last_cost())
        };
        ms.push(clock.elapsed().as_secs_f64() * 1e3);
        incomplete += u64::from(!complete);
        passes += cost.passes as u64;
        subs += cost.subsamples;
        max_subs = max_subs.max(cost.subsamples);
        snaps += cost.snapshots as u64;
        mixes += cost.mixes as u64;
        unknown |= cost.subsamples_unknown;
        t = Tick(t.0 + step);
    }
    let n = ms.len().max(1) as u64;
    let mut sorted = ms.clone();
    sorted.sort_by(f64::total_cmp);
    let pick = |f: f64| sorted.get(((sorted.len() as f64 - 1.0) * f).round() as usize).copied();
    println!("\n-- video compose cost (decoded cache, {}x{}, no UI) --", q.width, q.height);
    println!("  backend: {backend}");
    println!("  frames: {} (incomplete {incomplete})", ms.len());
    if let (Some(p50), Some(p95), Some(max)) = (pick(0.5), pick(0.95), pick(1.0)) {
        println!("  compose ms: p50 {p50:.2}, p95 {p95:.2}, max {max:.2}");
    }
    println!(
        "  per frame: passes {:.1}, sub-samples {} (max {max_subs}){}, snapshots {:.1}, mixes {:.1}",
        passes as f64 / n as f64,
        subs / n,
        if unknown { " + per-pixel programs not counted" } else { "" },
        snaps as f64 / n as f64,
        mixes as f64 / n as f64
    );
    Ok(())
}

/// Facts about the project’s sources: native (R.46, item 322) and proceduralness
/// (R.56, item 448). Only the CONTAINER is opened (probe), the frames are not
/// decoded. An unavailable file is not an error: its step is simply
/// unknown, and the report shows this.
fn media_facts(project: &Project, project_path: &str) -> kt_engine::SourceFacts {
    let mut out = kt_engine::SourceFacts::default();
    for m in &project.media {
        // synthetics are skipped: their info().width/height are fictitious;
        // generators (`gen:`) pass — their native is an honest “reserve of
        // detail” for the step (GEN_NATIVE, R.52)
        if kt_media::factory::synth_pattern(&m.path).is_some() {
            continue;
        }
        let mut idx_db = media_store(project_path);
        if let Ok(src) = kt_media::factory::open_indexed(&m.path, idx_db.as_mut()) {
            out.observe(m.id, kt_media::MediaSource::info(&*src));
        }
    }
    // generators stand at the addresses of EVENTS (R.59, stage 2), and their facts are
    // asked at the same addresses — otherwise the decode step of a title would be
    // counted as “native unknown”, and a slowed title would again become
    // stepped
    for (addr, state) in kt_engine::gen_sources(project) {
        let src = kt_media::factory::open_gen(&state);
        out.observe(addr, kt_media::MediaSource::info(&*src));
    }
    out
}

/// One export log fact as an English line (render-window-v1-parity, D1).
/// Every frame of a file's grid through our own decoder: (frames read, the last frame's time).
/// An error when the file has no video or a grid key is not covered.
fn decode_all(path: &str) -> Result<(usize, kt_time::Tick), String> {
    use kt_media::MediaSource;
    let mut src = kt_media::ffmpeg::FfmpegSource::open(path).map_err(|e| e.to_string())?;
    let info = src.info().clone();
    let (num, den) = info.fps.filter(|_| info.has_video).ok_or("no video stream")?;
    let step = kt_time::TICK_HZ as i64 * den as i64 / num.max(1) as i64;
    let count = (info.duration.0 / step.max(1)).max(1);
    let keys: Vec<kt_time::Tick> = (0..count).map(|i| kt_time::Tick(i * step)).collect();
    let mut seen = 0usize;
    src.read_video_span(&keys, Some(kt_media::Quality { width: 64, height: 36 }), &mut |_, _| {
        seen += 1
    })
    .map_err(|e| e.to_string())?;
    if seen != keys.len() {
        return Err(format!("{seen} of {} grid frames decoded", keys.len()));
    }
    Ok((seen, *keys.last().unwrap()))
}

/// The render settings of `kt-cli export` (render-settings D9): `--set key=value` and the short
/// flags, in order; a container not named follows the output's extension. Other flags are skipped.
fn export_settings_args(args: &[String], output: &str) -> Result<Vec<(String, String)>, String> {
    const SHORT: [&str; 8] = ["container", "video", "rate", "quality", "bitrate", "audio", "size", "fps"];
    let mut out = Vec::new();
    let mut i = 0;
    while i < args.len() {
        let a = args[i].as_str();
        if a == "--set" {
            let kv = args.get(i + 1).ok_or("--set needs key=value")?;
            let (k, v) = kv.split_once('=').ok_or_else(|| format!("--set {kv}: not key=value"))?;
            out.push((k.to_string(), v.to_string()));
            i += 2;
        } else if let Some(k) = a.strip_prefix("--").filter(|k| SHORT.contains(k)) {
            let v = args.get(i + 1).ok_or_else(|| format!("{a} needs a value"))?;
            out.push((k.to_string(), v.clone()));
            i += 2;
        } else {
            i += 1;
        }
    }
    if !out.iter().any(|(k, _)| k == "container") {
        let ext = std::path::Path::new(output).extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
        if ["mov", "mkv", "webm"].contains(&ext.as_str()) {
            out.insert(0, ("container".into(), ext));
        }
    }
    Ok(out)
}

/// `kt-cli ffmpeg --probe-encoders` (hw-encode-context D6): every hardware candidate of this OS
/// opened by the export's own code at 1280×720 into a throwaway file — "opens" or the failing part.
fn probe_encoders() -> String {
    let mut out = String::from("hardware encoders (opened at 1280x720):\n");
    let path = std::env::temp_dir().join(format!("kt-probe-encoders-{}.mp4", std::process::id()));
    for spec in kt_ffmpeg::encoders::video_encoder_candidates(kt_ffmpeg::search::Os::NATIVE) {
        if !spec.hardware {
            continue;
        }
        let cfg = kt_ffmpeg::MuxConfig {
            path: path.to_string_lossy().into_owned(),
            width: 1280,
            height: 720,
            frame_rate: kt_ffmpeg::Rate::whole(30),
            time_base: None,
            quality: 23,
            video_bitrate: None,
            audio_bitrate: 128_000,
            force_encoder: Some(spec.name.to_string()),
            threads: 0,
            format: Default::default(),
        };
        let line = match kt_ffmpeg::Muxer::open(&cfg) {
            Ok(m) => match &m.open_report().device {
                Some(d) => format!("  {}: opens on {d}\n", spec.name),
                None => format!("  {}: opens\n", spec.name),
            },
            // the failing part only: "no VAAPI device (…)", "code N", "not in this FFmpeg build"
            Err(e) => format!("  {}: fails: {}\n", spec.name, kt_ffmpeg::hw_trial::failing_part(&e.to_string(), spec.name)),
        };
        out.push_str(&line);
        let _ = std::fs::remove_file(&path);
    }
    out
}

fn export_log_line(l: &kt_engine::export::ExportLog) -> String {
    use kt_engine::export::{ExportLog, ExportPhase};
    match l {
        ExportLog::NotOpened { name, code } => format!("encoder {name} did not open (code {code})"),
        ExportLog::Skipped { name, reason } => format!("encoder {name} skipped: {reason}"),
        ExportLog::Surface { by_surface, by_upload, why } => {
            kt_engine::export::surface_line(*by_surface, *by_upload, why)
        }
        ExportLog::Placeholder { label } => format!("placeholder rendered for {label}"),
        ExportLog::IncompleteFrames { from, to, media } => format!(
            "no picture from {} at {:.2}–{:.2} s: written without that layer",
            media.join(", "),
            from.0 as f64 / 90_000.0,
            to.0 as f64 / 90_000.0
        ),
        ExportLog::Phase(ExportPhase::Video) => "phase: video".into(),
        ExportLog::Phase(ExportPhase::Follow) => "phase: magic wand tracking its region".into(),
        ExportLog::Phase(ExportPhase::Audio) => "phase: audio".into(),
        ExportLog::Phase(ExportPhase::Finalize) | ExportLog::Finalizing => {
            "finalizing the file".into()
        }
        ExportLog::Phase(ExportPhase::Done) => "done".into(),
        ExportLog::Error(e) => format!("error: {e}"),
    }
}

/// User + system CPU seconds of this process so far (Linux; 0 elsewhere): a loaded machine
/// stretches wall time and leaves this honest.
fn process_cpu_s() -> f64 {
    let Ok(stat) = std::fs::read_to_string("/proc/self/stat") else { return 0.0 };
    let after_name = stat.rsplit(')').next().unwrap_or("");
    let f: Vec<&str> = after_name.split_whitespace().collect();
    let tick = |i: usize| f.get(i).and_then(|v| v.parse::<f64>().ok()).unwrap_or(0.0);
    (tick(11) + tick(12)) / 100.0
}

/// The warm-up of a person who stands on the frame before pressing Play; `--cold` has none.
const BENCH_SETTLE: std::time::Duration = std::time::Duration::from_millis(1500);

/// `kt-cli preview` (preview-throughput): see the dispatch.
/// The preview's decoders take a render's threads (memory-ledger D11), as the editor opens them;
/// `KT_DECODE_THREADS=N` overrides it for an A/B (0 — libavcodec's auto). Every tool that plays or
/// composes as the preview does opens its sources after this (`preview`, `pause-scan`;
/// class-walk-revision).
fn preview_decode_threads(project: &Project) {
    let threads = std::env::var("KT_DECODE_THREADS").ok().and_then(|v| v.parse().ok()).unwrap_or_else(|| {
        kt_gpu::memory::decode_threads(kt_gpu::memory::available(), project.settings.width, project.settings.height)
    });
    kt_ffmpeg::set_decode_threads(threads);
}

/// A paused frame settles (idle-cpu): at every `step` seconds the program seeks and composes as a
/// paused preview does, once per 100 ms, until the frame comes out complete. A moment that never
/// does is a frame the UI would retry for as long as the person looks at it. Returns their number.
fn pause_scan(
    project: &Project,
    path: &str,
    step: f64,
    size: Option<kt_media::Quality>,
    wait_s: f64,
    from: f64,
    to: Option<f64>,
) -> Result<usize, String> {
    preview_decode_threads(project);
    let mut sources: Vec<(kt_model::MediaId, Box<dyn kt_media::MediaSource>)> = Vec::new();
    for m in &project.media {
        let mut db = media_store(path);
        match kt_media::factory::open_source(&m.path, db.as_mut(), kt_media::factory::Purpose::Preview) {
            Ok(s) => sources.push((m.id, s)),
            Err(e) => eprintln!("  skipped: {}: {e}", m.path),
        }
    }
    let end = to.unwrap_or(kt_engine::export::project_range(project).0 as f64 / kt_time::TICK_HZ as f64);
    let (player, _ring) = kt_engine::Player::new(project.clone(), sources);
    player.wand_follow().set_config(Some(wand_config(path)));
    let q = size.unwrap_or(kt_media::Quality {
        width: project.settings.width,
        height: project.settings.height,
    });
    player.set_preview_quality(q);
    let gpu = kt_gpu::GpuContext::new_headless()
        .and_then(kt_gpu::GpuFxEngine::new)
        .map_err(|e| format!("no video device: {e}"))?;
    player.set_video_gpu(Some(gpu));
    let mut buf = Vec::new();
    let (mut never, mut at) = (0, from);
    use kt_time::work::{count, Work};
    while at < end {
        let tick = Tick((at * kt_time::TICK_HZ as f64) as i64);
        player.seek(tick);
        let t0 = std::time::Instant::now();
        let (r0, d0) = (count(Work::DecodeRequest), count(Work::Decoded));
        let mut n = 0;
        let done = loop {
            n += 1;
            let c = player.compose_preview_into(tick, &mut buf).1;
            if c || t0.elapsed().as_secs_f64() > wait_s {
                break c;
            }
            std::thread::sleep(std::time::Duration::from_millis(100));
        };
        let cost = player.video_cost();
        if !done {
            never += 1;
        }
        println!(
            "{at:7.2} s  {}  composites {n}  settle {:.0} ms  last {:.1} ms  requests {} decoded {}  missing {:?}  catching up {}",
            if done { "ok   " } else { "NEVER" },
            t0.elapsed().as_secs_f64() * 1e3,
            cost.compose_ns as f64 / 1e6,
            count(Work::DecodeRequest) - r0,
            count(Work::Decoded) - d0,
            if done { Vec::new() } else { player.missing_layers(tick) },
            // a stream history behind misses no decode: without it a NEVER named no cause
            if done { 0 } else { cost.stages.stream_short },
        );
        at += step;
    }
    println!("never complete: {never}");
    Ok(never)
}

/// A 32-bit float stereo WAV at 48 kHz (what the bench's output device played).
fn write_wav_f32(path: &str, samples: &[f32]) -> std::io::Result<()> {
    use std::io::Write;
    let data = (samples.len() * 4) as u32;
    let mut f = std::io::BufWriter::new(std::fs::File::create(path)?);
    f.write_all(b"RIFF")?;
    f.write_all(&(36 + data).to_le_bytes())?;
    f.write_all(b"WAVEfmt ")?;
    f.write_all(&16u32.to_le_bytes())?;
    f.write_all(&3u16.to_le_bytes())?; // IEEE float
    f.write_all(&2u16.to_le_bytes())?;
    f.write_all(&kt_time::AUDIO_SAMPLE_RATE.to_le_bytes())?;
    f.write_all(&(kt_time::AUDIO_SAMPLE_RATE * 8).to_le_bytes())?;
    f.write_all(&8u16.to_le_bytes())?;
    f.write_all(&32u16.to_le_bytes())?;
    f.write_all(b"data")?;
    f.write_all(&data.to_le_bytes())?;
    for s in samples {
        f.write_all(&s.to_le_bytes())?;
    }
    f.flush()
}

/// The largest jump between two neighbouring samples of one channel, and the frame it is at: a
/// click a person hears is a step far above the material's own.
fn largest_step(s: &[f32]) -> (f32, usize) {
    let mut best = (0.0f32, 0);
    for i in 2..s.len() {
        let d = (s[i] - s[i - 2]).abs();
        if d > best.0 {
            best = (d, i / 2);
        }
    }
    best
}

/// What makes the pixels of the disk tier here (project-cache-folder D1b).
fn render_cache_made() -> kt_engine::render_cache::Made {
    kt_engine::render_cache::Made::of(kt_media::ffmpeg::backend_info().map_or(0, |b| b.avcodec_version.0))
}

#[allow(clippy::too_many_arguments)]
fn preview_run(
    project: &Project,
    path: &str,
    from: f64,
    to: f64,
    size: Option<kt_media::Quality>,
    ui_ms: f64,
    free_running: bool,
    cold: bool,
    looped: Option<f64>,
    wav: Option<String>,
    device_open_ms: f64,
    render_cache: Option<String>,
    copies: Option<String>,
    one_device: bool,
) -> Result<(), String> {
    use kt_ffmpeg::iostats as io;
    use std::sync::atomic::Ordering::Relaxed;
    preview_decode_threads(project);
    // before anything opens the compute host: the display's device becomes its device too
    let display = kt_gpu::GpuContext::new_headless().map_err(|e| format!("no video device: {e}"))?;
    let display = if one_device { kt_gpu::compute::share_display(&display.device, &display.queue, display.adapter_info.clone()) } else { display };
    if one_device {
        eprintln!("one device: compute on the display's device: {}", if kt_gpu::compute::shares_display() { "yes" } else { "no" });
    }
    let mut sources: Vec<(kt_model::MediaId, Box<dyn kt_media::MediaSource>)> = Vec::new();
    for m in &project.media {
        let mut db = media_store(path);
        match kt_media::factory::open_source(&m.path, db.as_mut(), kt_media::factory::Purpose::Preview) {
            Ok(s) => sources.push((m.id, s)),
            Err(e) => eprintln!("  skipped: {}: {e}", m.path),
        }
    }
    let (player, ring) = kt_engine::Player::new(project.clone(), sources);
    player.wand_follow().set_config(Some(wand_config(path)));
    let q = size.unwrap_or(kt_media::Quality {
        width: project.settings.width,
        height: project.settings.height,
    });
    player.set_preview_quality(q);
    let gpu = kt_gpu::GpuFxEngine::new(display).map_err(|e| format!("no video device: {e}"))?;
    let backend = {
        use kt_engine::VideoGpuExec as _;
        format!("GPU ({})", gpu.info().name)
    };
    // the program's display device is on its ring as a display: the ring bounds what stands in front of
    // its present (render-ahead D5), as the editor's window device does
    gpu.register_display();
    player.set_video_gpu(Some(gpu));
    // the app's arrangement (render-ahead D3): the producer composes on the display's own device, the
    // side engine only under `KT_RENDER_AHEAD_DEVICE=side`; `KT_RENDER_AHEAD=off` is the "before"
    player.set_ahead_gpu(kt_gpu::side_engine().map(|e| e as std::sync::Arc<dyn kt_engine::VideoGpuExec>));
    // the disk tier of composites as the editor sets it (render-cache-disk D7): two runs over one folder
    // measure a restart
    if let Some(dir) = &render_cache {
        player.set_render_cache(Some(kt_engine::render_cache::Config {
            codec: std::sync::Arc::new(kt_media::segment::ffmpeg::FfmpegSegments::from_env()),
            root: dir.into(),
            made: render_cache_made(),
            cap: kt_engine::render_cache::cap_from_env(),
        }));
    }
    // the copies of heavy sources as the editor makes them (persistent-cache): made at rest before the run
    if let Some(dir) = &copies {
        let c = player.copies();
        c.set_config(Some(kt_engine::copies::Config {
            maker: std::sync::Arc::new(kt_media::copy::ffmpeg::FfmpegCopies::from_env()),
            root: dir.into(),
            resolve: std::sync::Arc::new(|p| {
                let p = std::path::PathBuf::from(p);
                p.is_file().then_some(p)
            }),
        }));
        let t0 = std::time::Instant::now();
        while !c.settled() && t0.elapsed().as_secs() < 1800 {
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        println!("  copies: {} made in {:.1} s", c.made(), t0.elapsed().as_secs_f64());
        for m in &project.media {
            if let Some(card) = c.card(m.id) {
                println!("    {}: {card:?}", m.path);
            }
        }
    }
    let opts = kt_engine::preview_bench::BenchOptions {
        from: Tick((from * kt_time::TICK_HZ as f64) as i64),
        to: Tick((to * kt_time::TICK_HZ as f64) as i64),
        ui_ns: (ui_ms * 1e6) as u64,
        free_running,
        settle: if cold { std::time::Duration::ZERO } else { BENCH_SETTLE },
        loop_for: looped.map(std::time::Duration::from_secs_f64),
        capture: wav.is_some(),
        device_open: std::time::Duration::from_secs_f64(device_open_ms.max(0.0) / 1e3),
        ..Default::default()
    };
    let replays0 = (
        kt_time::work::count(kt_time::work::Work::Composite),
        kt_time::work::count(kt_time::work::Work::CompositeReplay),
        kt_time::work::count(kt_time::work::Work::MixReplay),
    );
    let snap = || {
        (
            io::VIDEO_REOPENS.load(Relaxed),
            io::VDEC_FRAMES.load(Relaxed),
            io::VDEC_NS.load(Relaxed),
            io::RGBA_FRAMES.load(Relaxed),
            io::RGBA_NS.load(Relaxed),
            io::RGBA_PIXELS.load(Relaxed),
        )
    };
    let io0 = snap();
    let cpu0 = process_cpu_s();
    let _ = kt_gpu::pass_time::take();
    let r = kt_engine::preview_bench::play_range(&player, ring, opts);
    // what the device did over the run, pass by pass, as the journal's GPU record says it (gpu-pass-cost)
    let gpu_second = kt_gpu::pass_time::take();
    let cpu_s = process_cpu_s() - cpu0;
    let io1 = snap();
    let (reopens, vdec, vdec_ns, rgba, rgba_ns, rgba_px) = (
        io1.0 - io0.0,
        io1.1 - io0.1,
        io1.2 - io0.2,
        io1.3 - io0.3,
        io1.4 - io0.4,
        io1.5 - io0.5,
    );
    let n = r.composites.max(1) as f64;
    let ms = |ns: u64| ns as f64 / 1e6 / n;
    println!("-- preview {}x{}, {backend}, {:.1}–{:.1} s --", q.width, q.height, from, to);
    println!(
        "  render ahead: {}, kept {} moments, up to {} in flight",
        if kt_engine::render_ahead::enabled() { "on" } else { "off (KT_RENDER_AHEAD=off)" },
        player.ahead_kept(),
        player.ahead_deepest()
    );
    println!(
        "  shown {} of {} grid frames in {:.1} s: V-fps {:.1}, V-skipped {}, incomplete {}, underruns {}",
        r.shown,
        r.grid_frames,
        r.wall_s,
        r.shown as f64 / r.wall_s.max(1e-3),
        r.skipped,
        r.incomplete,
        r.underruns
    );
    // what Play waited for before the first sound (play-start-and-prefetch D4): the device's open,
    // the start's pass, a build
    println!("  play → first sound {:.1} ms (the device opens in {device_open_ms:.0} ms)", r.first_sound_ms);
    println!(
        "  UI thread in the preview, ms per UI frame: p50 {:.1}, p95 {:.1}, max {:.1}",
        r.ui_stall_ms.p50, r.ui_stall_ms.p95, r.ui_stall_ms.max
    );
    println!(
        "  composite ms: p50 {:.1}, p95 {:.1}, max {:.1} at {:.2} s ({} composites, {} on the GPU)",
        r.compose_ms.p50,
        r.compose_ms.p95,
        r.compose_ms.max,
        r.worst_at.0 as f64 / kt_time::TICK_HZ as f64,
        r.composites,
        r.composed_on_gpu
    );
    println!(
        "  per composite, ms: plan {:.2}, upload {:.2} ({:.1} MB), encode {:.2}, wait {:.2}, copy {:.2}; device at the frame's end {:.2}",
        ms(r.plan_ns),
        ms(r.stages.upload_ns),
        r.stages.upload_bytes as f64 / 1e6 / n,
        ms(r.stages.encode_ns),
        ms(r.stages.wait_ns),
        ms(r.stages.copy_ns),
        ms(r.device_ns)
    );
    let per = |ns: u64, count: u64| ns as f64 / 1e6 / count.max(1) as f64;
    println!(
        "  decode: {} requested, {} pictures ({:.1} ms each), {} RGBA ({:.1} ms each, {:.2} Mpx), {} reopens",
        r.video_decodes,
        vdec,
        per(vdec_ns, vdec),
        rgba,
        per(rgba_ns, rgba),
        rgba_px as f64 / 1e6 / rgba.max(1) as f64,
        reopens
    );
    println!(
        "  audio: {} bursts rendered live, {} from the kept mix; render underruns {} frames, callback underruns {}",
        r.audio_renders,
        kt_time::work::count(kt_time::work::Work::MixReplay) - replays0.2,
        r.underruns,
        r.callback_underruns
    );
    let replayed = kt_time::work::count(kt_time::work::Work::CompositeReplay) - replays0.1;
    println!(
        "  video: {} composed, {} kept composites shown",
        kt_time::work::count(kt_time::work::Work::Composite) - replays0.0 - replayed,
        replayed
    );
    if let Some(g) = gpu_second {
        println!("  GPU over the run: {}", g.line());
    }
    if render_cache.is_some() {
        // the run ends at rest: the prerender fills what was measured slow, as the editor does after Play
        let rc = player.render_cache();
        let (_, restored) = rc.counts();
        player.pause();
        rc.kick();
        let t0 = std::time::Instant::now();
        let deadline = t0 + std::time::Duration::from_secs(600);
        while !rc.settled() && std::time::Instant::now() < deadline {
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        let (written, _) = rc.counts();
        println!(
            "  render cache: {restored} moments restored from disk while playing; at rest {written} written in {:.1} s{}",
            t0.elapsed().as_secs_f64(),
            if rc.settled() { "" } else { " (not done: the wait's bound)" }
        );
    }
    if let Some(path) = &wav {
        write_wav_f32(path, &r.played).map_err(|e| format!("{path}: {e}"))?;
        let (worst, at) = largest_step(&r.played);
        println!(
            "  played {:.2} s into {path}; the largest sample step {:.3} at {:.3} s",
            r.played.len() as f64 / 2.0 / kt_time::AUDIO_SAMPLE_RATE as f64,
            worst,
            at as f64 / kt_time::AUDIO_SAMPLE_RATE as f64
        );
    }
    if std::env::var_os("KT_BENCH_STARVED").is_some() {
        for (t, n) in &r.underrun_at {
            println!("  underrun {:.2}: {n}", t.0 as f64 / kt_time::TICK_HZ as f64);
        }
        for (t, m) in &r.starved {
            let ids: Vec<String> =
                m.iter().map(|(m, (w, h))| format!("{}@{w}x{h}", m.0)).collect();
            println!("  starved {:.2}: {}", t.0 as f64 / kt_time::TICK_HZ as f64, ids.join(" "));
        }
        for (t, n) in &r.catching_up {
            println!("  catching up {:.2}: {n} positions short", t.0 as f64 / kt_time::TICK_HZ as f64);
        }
    }
    if !r.catching_up.is_empty() {
        println!("  catching up: {} incomplete composites waited for a stream history", r.catching_up.len());
    }
    let lookups = (r.video_hits + r.video_misses).max(1);
    println!(
        "  cache: video hit {:.0}%, dropped unread {}, abandoned {}",
        r.video_hits as f64 / lookups as f64 * 100.0,
        r.unused_evictions,
        r.abandoned_evictions
    );
    println!(
        "  process CPU {:.1} s over {:.1} s ({:.1} cores)",
        cpu_s,
        r.wall_s,
        cpu_s / r.wall_s.max(1e-3)
    );
    Ok(())
}

/// Open all sources of the project. Common to the offline render and `probe --time`.
///
/// `strict` — an unavailable file is an error (render: silent silence in the
/// output file is worse than a refusal). The diagnostic goes here with `false`: the project’s
/// bin may hold media that are absent on this machine, and the measured
/// range does not touch them.
fn open_sources(
    project: &Project,
    project_path: &str,
    strict: bool,
    cache: Option<std::sync::Arc<kt_cache::BurstCache>>,
) -> Result<DirectFetcher, String> {
    let mut fetcher = DirectFetcher::new(cache);
    for m in &project.media {
        if let Some(pseudo) = kt_media::factory::open_pseudo(&m.path) {
            match pseudo {
                Ok(s) => fetcher.add_source(m.id, s),
                Err(e) if strict => return Err(e),
                Err(e) => eprintln!("  skipped (bad pseudo source): {e}"),
            }
            continue;
        }
        // the path is ALREADY resolved on load (kt_otio::load_project resolves relative
        // target_url from the project directory, item 316) — a second
        // join doubled the prefix and “lost” the file on a relative call
        let resolved = m.path.clone();
        let mut idx_db = media_store(project_path);
        match kt_media::factory::open_source(&resolved, idx_db.as_mut(), kt_media::factory::Purpose::Preview) {
            Ok(src) => fetcher.add_source(m.id, src),
            Err(e) if strict => return Err(format!("{resolved}: {e}")),
            Err(e) => eprintln!("  skipped (not on this machine): {resolved}: {e}"),
        }
    }
    // see `media_facts`: the sources of generators are addressed by events
    for (addr, state) in kt_engine::gen_sources(project) {
        fetcher.add_source(addr, kt_media::factory::open_gen(&state));
    }
    Ok(fetcher)
}

/// Say WHAT WILL NOT GET INTO THE FILE (R.62): muted tracks and an active
/// solo — before the render, with the same wording as the render window. There is no refusal:
/// mute and solo are the content of the project (the owner’s decision), but staying silent about them
/// is not allowed (rule 16).
fn report_silenced(project: &Project) {
    let s = kt_model::silenced_tracks(project);
    if !s.muted.is_empty() {
        println!(
            "notice: muted tracks ({}) will not be in the file: {}",
            s.muted.len(),
            s.muted.join(", ")
        );
    }
    if !s.solo.is_empty() {
        println!(
            "notice: solo is on ({}): only these tracks will be in the file: {}",
            s.solo.len(),
            s.solo.join(", ")
        );
    }
}

fn render_wav(project: &Project, project_path: &str, output: &str, allow_missing: bool) -> i32 {
    report_silenced(project);
    // Opening of sources — ONE for render and diagnostics (R.49, item 359):
    // a second copy of the same loop lived here, and it would have drifted apart silently.
    // `--allow-missing` renders silence instead of a refusal: sometimes that is exactly
    // what is needed (to check the edit without foreign media), but NOT by default.
    let mut fetcher = match open_sources(project, project_path, !allow_missing, None) {
        Ok(f) => f,
        Err(e) => {
            eprintln!("{e}");
            return 1;
        }
    };
    let end_frame =
        project.clips.iter().map(|c| (c.start + c.duration).to_audio_frames()).max().unwrap_or(0);
    if end_frame == 0 {
        eprintln!("empty project - nothing to render");
        return 1;
    }
    let renderer = AudioRenderer::new(project);
    let mut samples = vec![0f32; end_frame as usize * AUDIO_CHANNELS];
    let stats = renderer.render_frames(&mut fetcher, 0, &mut samples);
    let file = match std::fs::File::create(output) {
        Ok(f) => f,
        Err(e) => {
            eprintln!("create {output}: {e}");
            return 1;
        }
    };
    if let Err(e) = wav::write_wav_f32(
        std::io::BufWriter::new(file),
        AUDIO_SAMPLE_RATE,
        AUDIO_CHANNELS as u16,
        &samples,
    ) {
        eprintln!("write {output}: {e}");
        return 1;
    }
    eprintln!(
        "ok: {} frames ({:.3} s), underruns: {}",
        end_frame,
        end_frame as f64 / AUDIO_SAMPLE_RATE as f64,
        stats.underruns
    );
    0
}

/// Reading the PROJECT file (R.70): only its own format. An exchange file and a legacy one
/// are not a project — the error names the door (`kt-cli import`), just as “Open” in the
/// app names the menu item. It also returns a foreign passthrough — it is
/// needed by `export-otio`.
fn load_project_file(input: &str) -> Result<(Project, Retained), i32> {
    use kt_model::project_file::{FileKind, ProjectFileError, from_text};
    let text = match std::fs::read_to_string(input) {
        Ok(t) => t,
        Err(e) => {
            eprintln!("read {input}: {e}");
            return Err(1);
        }
    };
    match from_text(&text) {
        Ok(f) => {
            let retained = match f.otio {
                Some(v) => match Retained::from_json(&v) {
                    Ok(r) => r,
                    Err(e) => {
                        eprintln!("{input}: passthrough field unreadable: {e}");
                        return Err(1);
                    }
                },
                None => Retained::default(),
            };
            Ok((f.project, retained))
        }
        Err(ProjectFileError::NotOurs { looks_like: Some(kind) }) => {
            let what = match kind {
                FileKind::Otio => "an OpenTimelineIO file",
                FileKind::LegacyKtproj => "a legacy .ktproj",
                FileKind::FormerName => "a project of Kinotrain (the former name of Kinetren)",
            };
            eprintln!(
                "{input}: {what}, not a project — run `kt-cli import {input} <out.ktren>` first"
            );
            Err(1)
        }
        Err(e) => {
            eprintln!("{input}: {e}");
            Err(1)
        }
    }
}

/// `kt-cli cache <project> [size|prune|clear]` (project-cache-folder D8): what the project's cache folder
/// holds, per cache; `prune` drops down to the room it has, `clear` empties it.
fn cache_command(project: &str, what: &str) -> i32 {
    use kt_media::cache_folder::{Folder, Place, Tenant};
    let folder = match Folder::open(&cache_dir(project)) {
        Ok(f) => f,
        Err(e) => {
            eprintln!("{}: {e}", cache_dir(project).display());
            return 1;
        }
    };
    println!("{}", folder.root().display());
    match folder.place() {
        Place::Project => {}
        Place::Untitled => println!("the project's file lies in the user's data folder"),
        Place::NoFiles(why) => println!("the project's folder takes no files: {why}"),
    }
    match what {
        "size" => {}
        "prune" => println!("dropped {} bytes", folder.prune()),
        "clear" => println!("dropped {} bytes", folder.clear(None)),
        _ => {
            eprintln!("usage: kt-cli cache <in.ktren> [size|prune|clear]");
            return 2;
        }
    }
    let sizes = folder.sizes();
    for t in Tenant::ALL {
        let (bytes, n) = sizes.get(&t).copied().unwrap_or_default();
        println!("{:<7} {bytes} bytes in {n}", t.name());
    }
    println!("total   {} bytes, the cap {} bytes", sizes.values().map(|v| v.0).sum::<u64>(), folder.cap());
    folder.flush();
    0
}

/// The media index of a project: its cache folder's, or `--cache-dir`'s (project-cache-folder).
fn media_store(project: &str) -> Option<kt_media::index::MediaStore> {
    kt_media::index::MediaStore::open(&cache_dir(project)).ok()
}

/// `--cache-dir DIR` of this run.
static CACHE_DIR: std::sync::OnceLock<std::path::PathBuf> = std::sync::OnceLock::new();

/// The wand's follow as the editor sets it (wand-follow D4's walk): its own sources through the project's index, its
/// paths kept in the project's cache folder. A following seed is laid and read as in the editor, so a file the CLI
/// writes equals the app's (invariant 7). The paths of a loaded project are resolved already.
fn wand_config(project_path: &str) -> kt_engine::wand_follow::Config {
    let path = project_path.to_string();
    kt_engine::wand_follow::Config {
        open: std::sync::Arc::new(move |p| {
            let mut db = media_store(&path);
            kt_media::factory::open_source(p, db.as_mut(), kt_media::factory::Purpose::Facts).ok()
        }),
        root: Some(cache_dir(project_path)),
        // a composition's picture is composed for the pass as the app's is (wand-follow D9.1): one function of kt-gpu, asked when
        // a composition's span is first to be laid
        executor: Some(std::sync::Arc::new(kt_gpu::wand_engine)),
    }
}

/// A follow of its own for an export (no player): it lays what the range lacks before the first frame.
fn wand_follow(project_path: &str) -> std::sync::Arc<kt_engine::wand_follow::WandFollow> {
    let w = std::sync::Arc::new(kt_engine::wand_follow::WandFollow::default());
    w.set_config(Some(wand_config(project_path)));
    w
}

fn cache_dir(project: &str) -> std::path::PathBuf {
    CACHE_DIR.get().cloned().unwrap_or_else(|| kt_media::cache_folder::beside(std::path::Path::new(project)))
}

/// The project for render/probe: relative media paths are resolved from the
/// project directory ONCE, here (t307: otherwise `sub/p.kt` looked for `sub/sub/clip.mp4`
/// from the directory above it). In the file they stay
/// relative — the app does this on every access, and kt-cli
/// — on input.
fn load_project_resolved(input: &str) -> Result<Project, i32> {
    let (mut p, _) = load_project_file(input)?;
    kt_otio::resolve_project_media(&mut p, std::path::Path::new(input).parent());
    // what the audio-reactive generators hear, before any of them is raised (gen-audio-reactive): a
    // render never depends on a background job; the sidecar keeps the series between runs
    let mut db = media_store(input);
    // one project a run: what it hears is kept to the end
    std::mem::forget(kt_engine::listen::ensure(
        &p,
        &|path| path.to_string(),
        &|f| kt_media::factory::open_indexed(f, None).ok(),
        db.as_mut().map(|d| d as &mut dyn kt_media::listen::SeriesStore),
        &|| false,
    ));
    Ok(p)
}

/// The text of the project file: the model plus a foreign passthrough, if there is one — the
/// same body as Ctrl+S in the app (`kt_model::project_file`).
fn project_text(p: &Project, retained: &Retained) -> String {
    let otio = (!retained.is_empty()).then(|| retained.to_json());
    kt_model::project_file::to_text(p, otio.as_ref())
}

fn run(args: &[String]) -> i32 {
    // permission to overwrite an existing file — one for all subcommands
    let force = args.iter().any(|a| a == "--force");
    // the FFmpeg folder the person chose in the app (View → FFmpeg… → Locate folder…)
    // is the first step of the search here too (windows-build)
    // the download ROOT: every version folder in it is searched, newest first (ffmpeg-9)
    let download =
        cfg!(windows).then(|| kt_dirs::ffmpeg_download_root().to_string_lossy().into_owned());
    kt_ffmpeg::set_search_dirs(ffmpeg_user_choice(), download);
    // the built-in plugin set, before any project is read (plugin-api-stage1, D6)
    kt_plugins_builtin::install();
    // the GPU's compute host, counting the bytes each job moves (`stream-cost`); the gpu-share bench
    // puts it on its own shared device (gpu-arbiter)
    if args.first().map(String::as_str) != Some("gpu-share") {
        kt_plugin_api::compute::install(streamcost::open);
    }
    kt_engine::video::set_memory_probe(kt_gpu::memory::available);
    // the slots in front of a stream stage run on the compute device and feed the codec there
    // (stream-front-on-device)
    kt_engine::video::install_stream_front(kt_gpu::stream_front_engine);
    kt_time::mem::set_resident_probe(kt_gpu::memory::resident);
    // the disk tier of compiled pipelines, in the tool's data folder (pipeline-prewarm D7, own-data-dir)
    kt_gpu::set_cache_dir(kt_dirs::tool_dir().join("shader-cache"));
    match args.first().map(String::as_str) {
        Some("ffmpeg") => {
            // the search report (media-index): what was loaded, what was rejected and why
            let ok = kt_ffmpeg::rescan().is_ok();
            print!("{}", kt_ffmpeg::search_report());
            // the hardware encoding section (hw-encode-context D6): never changes the exit code
            if let Some(hw) = kt_ffmpeg::hw_report() {
                print!("{hw}");
            }
            if ok && args.iter().any(|a| a == "--probe-encoders") {
                print!("{}", probe_encoders());
            }
            if ok { 0 } else { 1 }
        }
        Some("crash-probe") => {
            // the crash report's own test (t2082): a fault on a named thread
            let t = std::thread::Builder::new().name("kt-cli-probe".into());
            let _ = t.spawn(kt_crash::testing::kt_crash_probe_segv).map(|h| h.join());
            1
        }
        Some("version") | None => {
            println!("kt-cli {} (tick rate {} Hz)", kt_version::FULL, kt_time::TICK_HZ);
            0
        }
        Some("new") => {
            let Some(path) = args.get(1) else {
                eprintln!("usage: kt-cli new <out.ktren> [--force]");
                return 2;
            };
            let p = Project::new(ProjectSettings {
                fps: 30,
                width: 1920,
                height: 1080,
                sample_rate: 48000,
                pitch_engine: Default::default(),

                default_shape: Default::default(),

                conform: Default::default(),

                settings_explicit: false,
            });
            let out = project_text(&p, &Retained::default());
            if let Err(c) = write_project(path, &out, force) {
                return c;
            }
            0
        }
        // THE IMPORT DOOR (R.70): a legacy .ktproj, our .otio of any version of the
        // envelope (fixes — `import_older`) and a foreign .otio — into a file
        // of the project in its own format. The source is not touched.
        Some("import") => {
            let (Some(input), Some(output)) = (args.get(1), args.get(2)) else {
                eprintln!("usage: kt-cli import <in.otio|in.ktproj> <out.ktren> [--force]");
                return 2;
            };
            let text = match std::fs::read_to_string(input) {
                Ok(t) => t,
                Err(e) => {
                    eprintln!("read {input}: {e}");
                    return 1;
                }
            };
            let in_base = std::path::Path::new(input).parent();
            let b = match kt_otio::import_interchange(&text, in_base) {
                Ok(b) => b,
                Err(kt_otio::Error::ProjectFile) => {
                    eprintln!("{input}: already a Kinetren project — nothing to import");
                    return 1;
                }
                Err(e) => {
                    eprintln!("{input}: {e}");
                    return 1;
                }
            };
            let (mut p, retained, notices) = (b.project, b.retained, b.notices);
            for n in &notices {
                eprintln!("note: {n}");
            }
            // media paths are resolved from the SOURCE (they are absolute); in the project file
            // they are relative to IT
            kt_otio::relativize_project_media(&mut p, std::path::Path::new(output).parent());
            let out = project_text(&p, &retained);
            if let Err(c) = write_project(output, &out, force) {
                return c;
            }
            eprintln!(
                "ok: {} media, {} clips, {} transitions, {} reels",
                p.media.len(),
                p.clips.len(),
                p.transitions.len(),
                p.sequences.len()
            );
            0
        }
        // EXPORT DOOR (R.70): a self-contained exchange file — the body of the reel
        // inline in each instance, the foreign passthrough is returned.
        Some("export-otio") => {
            let (Some(input), Some(output)) = (args.get(1), args.get(2)) else {
                eprintln!("usage: kt-cli export-otio <in.ktren> <out.otio> [--force]");
                return 2;
            };
            let (mut p, retained) = match load_project_file(input) {
                Ok(v) => v,
                Err(code) => return code,
            };
            // absolute in memory — relative to the exchange file on output
            // (the OTIO writer itself does this by `out_base`)
            kt_otio::resolve_project_media(&mut p, std::path::Path::new(input).parent());
            let out_base = std::path::Path::new(output).parent();
            let out = kt_otio::save_project(&p, &retained, out_base);
            if let Err(c) = write_project(output, &out, force) {
                return c;
            }
            0
        }
        // README showcase (readme-showcase): a dense project cut from real
        // footage in a directory; media by absolute path, never copied
        Some("showcase") => showcase::run(args, force),
        // what the first frame of each video effect costs against its warm frames (pipeline-prewarm)
        Some("first-frame") => firstframe::run(args),
        // a chain of point-wise effects fused against unfused (fused-pointwise-runs)
        Some("fuse-cost") => fusecost::run(args),
        Some("pass-cost") => passcost::run(args),
        Some("gpu-share") => gpushare::run(args),
        Some("trace") => trace_query::run(args),
        // what one instance of every audio effect costs against real time (audio-fx-cost)
        Some("fx-cost") => {
            let opt = |name: &str| args.iter().position(|a| a == name).and_then(|i| args.get(i + 1));
            match opt("--project").map(|p| load_project_file(p)) {
                Some(Err(code)) => code,
                Some(Ok((p, _))) => fxcost::run(args, Some(&p)),
                None => fxcost::run(args, None),
            }
        }
        Some("demo") => {
            let Some(path) = args.get(1) else {
                eprintln!("usage: kt-cli demo <out.ktren> [--files | --generators] [--force]");
                return 2;
            };
            // By default the demo refers to SYNTHETIC sources (R.49,
            // item 359). Eight paths `media/*` do not exist anywhere in the distribution —
            // `demo` and `render` in a row did not work for anyone who had not assembled
            // these files themselves. `synth:` is a full-fledged source across the whole
            // program; `--files` brings back the old names.
            // one body with the GUI's lesson project (welcome-window-and-tour D8, rule 17)
            let sources = if args.iter().any(|a| a == "--files") {
                kt_model::demo::DemoSources::Files
            } else if args.iter().any(|a| a == "--generators") {
                // the GUI tour's lesson project: every picture a generator
                kt_model::demo::DemoSources::Generators
            } else {
                kt_model::demo::DemoSources::Synth
            };
            let p = kt_model::demo::demo_project(sources);
            let out = project_text(&p, &Retained::default());
            if let Err(c) = write_project(path, &out, force) {
                return c;
            }
            0
        }
        Some("roundtrip") => {
            let Some(input) = args.get(1) else {
                // check of the exchange DOOR: exchange file → model → exchange file
                eprintln!("usage: kt-cli roundtrip <in.otio> [out.otio] [--force]");
                return 2;
            };
            let text = match std::fs::read_to_string(input) {
                Ok(t) => t,
                Err(e) => {
                    eprintln!("read {input}: {e}");
                    return 1;
                }
            };
            let base = std::path::Path::new(input).parent().map(|p| p.to_path_buf());
            let bundle = match kt_otio::load_project(&text, base.as_deref()) {
                Ok(b) => b,
                Err(e) => {
                    eprintln!("{input}: {e}");
                    return 1;
                }
            };
            let project = bundle.project;
            let out = kt_otio::save_project(&project, &bundle.retained, base.as_deref());
            match args.get(2) {
                Some(dst) => {
                    if let Err(c) = write_project(dst, &out, force) {
                        return c;
                    }
                }
                None => print!("{out}"),
            }
            eprintln!(
                "ok: {} media, {} clips, byte-stable: {}",
                project.media.len(),
                project.clips.len(),
                out == text
            );
            0
        }
        // the chapter list of the whole project as a YouTube description takes it (chapters-from-markers D6): the
        // list on stdout, each break of YouTube's rules on stderr; a finding is not the tool's error
        Some("chapters") => {
            let Some(input) = args.get(1) else {
                eprintln!("usage: kt-cli chapters <in.ktren>");
                return 2;
            };
            let project = match load_project_file(input) {
                Ok((p, _)) => p,
                Err(code) => return code,
            };
            let list = kt_model::chapters::list(&project, kt_time::Tick::ZERO, kt_engine::export::project_range(&project));
            print!("{}", kt_model::chapters::youtube_text(&list));
            let long = kt_model::chapters::long(&list);
            for f in &list.findings {
                eprintln!("{}", kt_model::chapters::describe(f, long));
            }
            if list.items.is_empty() {
                eprintln!("no chapter markers");
            }
            0
        }
        // Diagnostics of “what sounds at this place” (R.43): for a complaint of the kind
        // “here the sound comes from another event” the first thing is to find out which
        // MEDIA the engine is going to read at all in this range. The answer is
        // purely model-based — no decode, no FFmpeg, no audio hardware.
        Some("probe") => {
            let (Some(input), Some(from), Some(to)) = (args.get(1), args.get(2), args.get(3))
            else {
                eprintln!("usage: kt-cli probe <in.ktren> <from_s> <to_s> [--time] [--decode-check]");
                return 2;
            };
            let (Ok(from), Ok(to)) = (from.parse::<f64>(), to.parse::<f64>()) else {
                eprintln!("from/to are seconds");
                return 2;
            };
            let project = match load_project_resolved(input) {
                Ok(p) => p,
                Err(code) => return code,
            };
            if args.iter().any(|a| a == "--decode-check") {
                return decode_check(&project, from, to);
            }
            let timed = args.iter().any(|a| a == "--time");
            // We measure the MATERIAL LENGTHS ourselves (R.63 item 2): in projects prior to this
            // round they are not in the file, and it is precisely by them that probe answers the
            // complaint “silence at the end”. We open the same sources as for
            // the order; unavailable ones simply stay silent.
            let mut project = project;
            let mut colours: Vec<(kt_model::MediaId, String)> = Vec::new();
            if let Ok(mut f) = open_sources(&project, input.as_str(), false, None) {
                let ids: Vec<kt_model::MediaId> = project.media.iter().map(|m| m.id).collect();
                for id in ids {
                    if let Some(src) = f.source_mut(id) {
                        let d = src.info().duration;
                        if d.0 > 0 {
                            if let Some(m) = project.file_mut(id) {
                                m.duration = Some(d);
                            }
                        }
                        if let Some(c) = src.colour() {
                            colours.push((id, c.said()));
                        }
                    }
                }
            }
            if !colours.is_empty() {
                println!("-- colour --");
                for (id, said) in &colours {
                    let path = project.file(*id).map_or("", |m| m.path.as_str());
                    println!("  {}: {said}", path.rsplit('/').next().unwrap_or(path));
                }
            }
            probe_range(&project, Some(input.as_str()), from, to, timed.then_some(input.as_str()))
        }
        // Playing a range the way the program plays it (preview-throughput): the real player on
        // real footage, the wall clock as the output device; V-fps and V-skipped as the
        // performance panel counts them, and where a frame's time went, stage by stage.
        Some("preview") => {
            let (Some(input), Some(from), Some(to)) = (args.get(1), args.get(2), args.get(3))
            else {
                eprintln!(
                    "usage: kt-cli preview <in.ktren> <from_s> <to_s> [--size WxH] [--ui-ms N] [--free-running] [--cold] [--loop S] [--wav out.wav] [--device-open-ms N] [--render-cache DIR] [--copies DIR] [--one-device]"
                );
                return 2;
            };
            let (Ok(from), Ok(to)) = (from.parse::<f64>(), to.parse::<f64>()) else {
                eprintln!("from/to are seconds");
                return 2;
            };
            let project = match load_project_resolved(input) {
                Ok(p) => p,
                Err(code) => return code,
            };
            let opt = |name: &str| args.iter().position(|a| a == name).and_then(|i| args.get(i + 1));
            let size = opt("--size").and_then(|s| s.split_once('x')).and_then(|(w, h)| {
                Some(kt_media::Quality { width: w.parse().ok()?, height: h.parse().ok()? })
            });
            let ui_ms = opt("--ui-ms").and_then(|s| s.parse::<f64>().ok()).unwrap_or(0.0);
            let free = args.iter().any(|a| a == "--free-running");
            let cold = args.iter().any(|a| a == "--cold");
            let looped = opt("--loop").and_then(|s| s.parse::<f64>().ok());
            let wav = opt("--wav").cloned();
            let device_open_ms = opt("--device-open-ms").and_then(|s| s.parse::<f64>().ok()).unwrap_or(0.0);
            let render_cache = opt("--render-cache").cloned();
            let copies = opt("--copies").cloned();
            // the window's device shared with the compute host, as the editor does where it can
            // (stream-picture-stays D2): its stream pictures reach the composite as they lie
            let one_device = args.iter().any(|a| a == "--one-device");
            match preview_run(&project, input, from, to, size, ui_ms, free, cold, looped, wav, device_open_ms, render_cache, copies, one_device) {
                Ok(()) => 0,
                Err(e) => {
                    eprintln!("{e}");
                    1
                }
            }
        }
        // What a frame's questions cost, and whether events no frame shows move it (frame-work-by-edit)
        Some("frame-cost") => {
            let (Some(input), Some(from), Some(to)) = (args.get(1), args.get(2), args.get(3)) else {
                eprintln!("usage: kt-cli frame-cost <in.ktren> <from_s> <to_s> [--far N] [--size WxH]");
                return 2;
            };
            let (Ok(from), Ok(to)) = (from.parse::<f64>(), to.parse::<f64>()) else {
                eprintln!("from/to are seconds");
                return 2;
            };
            let project = match load_project_resolved(input) {
                Ok(p) => p,
                Err(code) => return code,
            };
            let opt = |name: &str| args.iter().position(|a| a == name).and_then(|i| args.get(i + 1));
            let far = opt("--far").and_then(|s| s.parse::<u64>().ok()).unwrap_or(0);
            let q = opt("--size")
                .and_then(|s| s.split_once('x'))
                .and_then(|(w, h)| Some(kt_media::Quality { width: w.parse().ok()?, height: h.parse().ok()? }))
                .unwrap_or(kt_media::Quality { width: 640, height: 360 });
            match framecost::run(&project, from, to, far, q) {
                Ok(()) => 0,
                Err(e) => {
                    eprintln!("{e}");
                    1
                }
            }
        }
        // What one edit and one slider step cost the player (edit-without-rebuild)
        Some("edit-cost") => {
            let Some(input) = args.get(1) else {
                eprintln!("usage: kt-cli edit-cost <in.ktren> [--steps N] [--far N]");
                return 2;
            };
            let mut project = match load_project_resolved(input) {
                Ok(p) => p,
                Err(code) => return code,
            };
            // `--far N`: the same edit on a project grown by N events after its end (frame-work-by-edit)
            if let Some(far) = args.iter().position(|a| a == "--far").and_then(|i| args.get(i + 1)).and_then(|s| s.parse::<u64>().ok()) {
                framecost::grow(&mut project, far);
            }
            let steps = args
                .iter()
                .position(|a| a == "--steps")
                .and_then(|i| args.get(i + 1))
                .and_then(|s| s.parse::<usize>().ok())
                .unwrap_or(20);
            match editcost::run(&project, steps.max(1)) {
                Ok(()) => 0,
                Err(e) => {
                    eprintln!("{e}");
                    1
                }
            }
        }
        // What a stream stage costs over a range, lap after lap (stream-layout-per-build)
        Some("stream-cost") => {
            let (Some(input), Some(from), Some(to)) = (args.get(1), args.get(2), args.get(3)) else {
                eprintln!("usage: kt-cli stream-cost <in.ktren> <from_s> <to_s> [--laps N] [--size WxH] [--loop] [--drop-lru]");
                return 2;
            };
            let (Ok(from), Ok(to)) = (from.parse::<f64>(), to.parse::<f64>()) else {
                eprintln!("from/to are seconds");
                return 2;
            };
            let project = match load_project_resolved(input) {
                Ok(p) => p,
                Err(code) => return code,
            };
            let opt = |name: &str| args.iter().position(|a| a == name).and_then(|i| args.get(i + 1));
            let size = opt("--size").and_then(|s| s.split_once('x')).and_then(|(w, h)| {
                Some(kt_media::Quality { width: w.parse().ok()?, height: h.parse().ok()? })
            });
            let laps = opt("--laps").and_then(|s| s.parse::<usize>().ok()).unwrap_or(2);
            let sized = args.iter().any(|a| a == "--loop");
            match streamcost::run(&project, input, from, to, laps, size, sized, args.iter().any(|a| a == "--drop-lru")) {
                Ok(()) => 0,
                Err(e) => {
                    eprintln!("{e}");
                    1
                }
            }
        }
        Some("cache") => {
            let (Some(input), what) = (args.get(1), args.get(2).map_or("size", String::as_str)) else {
                eprintln!("usage: kt-cli cache <in.ktren> [size|prune|clear]");
                return 2;
            };
            cache_command(input, what)
        }
        Some("pause-scan") => {
            let (Some(input), Some(step)) = (args.get(1), args.get(2).and_then(|s| s.parse::<f64>().ok())) else {
                eprintln!("usage: kt-cli pause-scan <in.ktren> <step_s> [--size WxH] [--wait-s N] [--from S] [--to S]");
                return 2;
            };
            let project = match load_project_resolved(input) {
                Ok(p) => p,
                Err(code) => return code,
            };
            let opt = |name: &str| args.iter().position(|a| a == name).and_then(|i| args.get(i + 1));
            let size = opt("--size").and_then(|s| s.split_once('x')).and_then(|(w, h)| {
                Some(kt_media::Quality { width: w.parse().ok()?, height: h.parse().ok()? })
            });
            let wait = opt("--wait-s").and_then(|s| s.parse::<f64>().ok()).unwrap_or(4.0);
            let from = opt("--from").and_then(|s| s.parse::<f64>().ok()).unwrap_or(0.0);
            let to = opt("--to").and_then(|s| s.parse::<f64>().ok());
            match pause_scan(&project, input, step, size, wait, from, to) {
                Ok(n) => i32::from(n > 0),
                Err(e) => {
                    eprintln!("{e}");
                    1
                }
            }
        }
        Some("render") => {
            let (Some(input), Some(output)) = (args.get(1), args.get(2)) else {
                eprintln!("usage: kt-cli render <in.ktren> <out.wav> [--allow-missing]");
                return 2;
            };
            let project = match load_project_resolved(input) {
                Ok(p) => p,
                Err(code) => return code,
            };
            render_wav(&project, input, output, args.iter().any(|a| a == "--allow-missing"))
        }
        // a saved frame (save-frame D9): the export's own frame of that moment as PNG or JPEG, by the output's
        // extension; the project's proportions only (another shape is a frame format); no overwrite without --force
        Some("frame") => {
            let usage = "usage: kt-cli frame <in.ktren> <time_s> <out.png|.jpg> [--size WxH] [--force] [--allow-missing]";
            let (Some(input), Some(at), Some(output)) = (args.get(1), args.get(2), args.get(3)) else {
                eprintln!("{usage}");
                return 2;
            };
            let Ok(at) = at.parse::<f64>() else {
                eprintln!("the time is in seconds\n{usage}");
                return 2;
            };
            let out = std::path::Path::new(output);
            let Some(kind) = kt_engine::still::StillKind::of_path(out) else {
                eprintln!("frame: the picture is .png or .jpg\n{usage}");
                return 2;
            };
            if out.exists() && !args.iter().any(|a| a == "--force") {
                eprintln!("frame: {} already exists; --force replaces it", out.display());
                return 2;
            }
            // the shown target of the design (D9): its frame formats and versions come with frame-format-variants and
            // edit-versions, not built yet — said, never ignored
            if let Some(f) = args.iter().find(|a| *a == "--format" || *a == "--version") {
                eprintln!("frame: {f} needs frame formats and edit versions, which this build has not; the project's own raster is saved");
                return 2;
            }
            let project = match load_project_resolved(input) {
                Ok(p) => p,
                Err(code) => return code,
            };
            let (pw, ph) = (project.settings.width, project.settings.height);
            let size = match args.iter().position(|a| a == "--size").and_then(|i| args.get(i + 1)) {
                None => (pw, ph),
                Some(s) => {
                    let Some((w, h)) = s.split_once('x').and_then(|(w, h)| Some((w.parse::<u32>().ok()?, h.parse::<u32>().ok()?))) else {
                        eprintln!("frame: --size is WxH\n{usage}");
                        return 2;
                    };
                    // the project's proportions within a pixel: another shape is a frame format of its own
                    if w == 0 || h == 0 || ((w as f64 * ph as f64 / pw as f64) - h as f64).abs() > 1.0 {
                        eprintln!("frame: {w}x{h} is not the project's {pw}x{ph} proportions; another shape is a frame format (--format)");
                        return 2;
                    }
                    (w, h)
                }
            };
            let allow_missing = args.iter().any(|a| a == "--allow-missing");
            let mut sources: Vec<(kt_model::MediaId, Box<dyn kt_media::MediaSource>)> = Vec::new();
            for m in &project.media {
                let mut idx_db = media_store(input);
                match kt_media::factory::open_source(&m.path, idx_db.as_mut(), kt_media::factory::Purpose::Export) {
                    Ok(src) => sources.push((m.id, src)),
                    // the render's rule (t389): a missing file is a refusal unless asked for its placeholder
                    Err(_) if allow_missing => {
                        let name = std::path::Path::new(&m.path).file_name().map_or(m.path.clone(), |n| n.to_string_lossy().into_owned());
                        sources.push((m.id, Box::new(kt_media::placeholder::PlaceholderSource::new(name))));
                    }
                    Err(e) => {
                        eprintln!("{}: {e}; --allow-missing draws its placeholder", m.path);
                        return 1;
                    }
                }
            }
            // one device: a still is one frame (the export's set opens one per core on a software adapter)
            let video_gpu = match kt_gpu::export_engine() {
                Ok(e) => Some(e as std::sync::Arc<dyn kt_engine::VideoGpuExec>),
                Err(err) => {
                    eprintln!("no video device: {err}");
                    return 1;
                }
            };
            let backends = kt_engine::ExportBackends { video_gpu, wand: Some(wand_follow(input)), ..Default::default() };
            let cancel = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
            let target = kt_media::Quality { width: size.0, height: size.1 };
            let still = match kt_engine::still::render_still(&project, sources, target, kt_time::Tick::from_secs_f64(at), &backends, &cancel) {
                Ok(s) => s,
                Err(e) => {
                    eprintln!("frame: {e}");
                    return 1;
                }
            };
            let bytes = match kt_engine::still::encode_still(&still, kind) {
                Ok(b) => b,
                Err(e) => {
                    eprintln!("frame: {e}");
                    return 1;
                }
            };
            if let Err(e) = kt_engine::still::write_atomic(out, &bytes) {
                eprintln!("frame: {}: {e}", out.display());
                return 1;
            }
            println!("{}x{} {} {}", still.w, still.h, bytes.len(), out.display());
            0
        }
        Some("export") => {
            let (Some(input), Some(output)) = (args.get(1), args.get(2)) else {
                eprintln!(
                    "usage: kt-cli export <in.ktren> <out.mp4|.mov|.mkv|.webm> [encoder] [--time] [--serial] [--cached] [--encoder-threads N] [--range FROM_S TO_S]\n\
                     \x20      [--container C] [--video V] [--rate R] [--quality Q] [--bitrate B] [--audio A] [--size WxH] [--fps N]\n\
                     \x20      [--set key=value]…   keys: {}",
                    kt_engine::export_settings::KEYS.join(", ")
                );
                return 2;
            };
            // --time: where the export's time went, stage by stage (export-throughput D6);
            // --serial: the former one-thread export, the "before" of every such measurement
            let time = args.iter().any(|a| a == "--time");
            let serial = args.iter().any(|a| a == "--serial");
            // --cached: a cached render (cached-final-render D4): GOPs where the edit's shape changes, the index in its SEIs
            let cached = args.iter().any(|a| a == "--cached");
            // the same encoder threads on both sides of a comparison (export-pipeline-determinism D5)
            let encoder_threads = args
                .iter()
                .position(|a| a == "--encoder-threads")
                .and_then(|i| args.get(i + 1))
                .and_then(|n| n.parse().ok());
            // a third argument can pin the video encoder (otherwise
            // auto-selection: nvenc → vaapi → qsv → libx264). It is needed where
            // the render MUST be reproducible — for example in the cross-render
            // conformance (test 158).
            let encoder = args.get(3).filter(|a| !a.starts_with("--")).cloned();
            // the render settings in the one text form the render window's presets use
            // (render-settings D9): `--set key=value` and the short flags of the common keys; a
            // container not named follows the output's extension
            let settings = match export_settings_args(&args[3..], output) {
                Ok(s) => s,
                Err(e) => {
                    eprintln!("export: {e}");
                    return 2;
                }
            };
            // --range: a piece of the timeline, as the render window's region (render-speed: the same
            // piece the preview plays, compared)
            let range = args.iter().position(|a| a == "--range").and_then(|i| {
                let from = args.get(i + 1)?.parse::<f64>().ok()?;
                let to = args.get(i + 2)?.parse::<f64>().ok()?;
                Some((kt_time::Tick::from_secs_f64(from), kt_time::Tick::from_secs_f64(to)))
            });
            let project = match load_project_resolved(input) {
                Ok(p) => p,
                Err(code) => return code,
            };
            type Sources = Vec<(kt_model::MediaId, Box<dyn kt_media::MediaSource>)>;
            let open_all = |purpose: kt_media::factory::Purpose| -> Result<Sources, String> {
                let mut out = Vec::new();
                for m in &project.media {
                    // the path is already resolved on load (item 316)
                    let mut idx_db = media_store(input);
                    let src = kt_media::factory::open_source(&m.path, idx_db.as_mut(), purpose)
                        .map_err(|e| format!("{}: {e}", m.path))?;
                    out.push((m.id, src));
                }
                Ok(out)
            };
            report_silenced(&project);
            let free = kt_gpu::memory::available();
            let (audio_sources, video_sources) = match open_render_sources(free, project.settings.width, project.settings.height, || {
                use kt_media::factory::Purpose;
                // the sound's sources read no picture
                (open_all(Purpose::Facts), open_all(Purpose::Export))
            }) {
                (Ok(a), Ok(v)) => (a, v),
                (Err(e), _) | (_, Err(e)) => {
                    eprintln!("{e}");
                    return 1;
                }
            };
            let profile = time.then(|| std::sync::Arc::new(kt_engine::export::ExportProfile::default()));
            let opts = kt_engine::ExportOptions {
                force_encoder: encoder,
                serial,
                cached,
                encoder_threads,
                profile: profile.clone(),
                tight: kt_gpu::memory::tight(free, project.settings.width, project.settings.height),
                ..Default::default()
            };
            let opts = match kt_engine::export_settings::from_pairs(
                opts,
                settings.iter().map(|(k, v)| (k.as_str(), v.as_str())),
            ) {
                Ok(o) => o,
                Err(e) => {
                    eprintln!("export: {e}");
                    return 2;
                }
            };
            // the render's own normalization (program-loudness-levels D8): measured over the range first
            let mut opts = opts;
            if let Some(to) = opts.normalize_to {
                let (target, ceiling) = to.numbers(&project);
                let off = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
                let mut open = |_: &kt_model::Project| open_all(kt_media::factory::Purpose::Facts).unwrap_or_default();
                match kt_engine::program::normalize_step(&project, range, target, ceiling, &mut open, &off, &mut |_, _| {}) {
                    Ok(step) => opts.normalize = step,
                    Err(e) => {
                        eprintln!("normalization: {e}");
                        return 1;
                    }
                }
            }
            // on a card the stream's pictures stay on the compute device and the export composes there
            // (stream-picture-stays D4); a software adapter keeps its several devices
            kt_gpu::compute::hold_pictures_for_export();
            // R.29: headless devices, the same composition code as the preview
            let mut engines: Vec<std::sync::Arc<dyn kt_engine::VideoGpuExec>> = match kt_gpu::export_engines(project.settings.width, project.settings.height) {
                Ok(e) => {
                    use kt_engine::VideoGpuExec as _;
                    eprintln!("video: GPU ({}, {} engines)", e[0].info().name, e.len());
                    e.into_iter().map(|e| e as std::sync::Arc<dyn kt_engine::VideoGpuExec>).collect()
                }
                Err(err) => {
                    eprintln!("no video device: {err}");
                    return 1;
                }
            };
            let video_gpu = (!engines.is_empty()).then(|| engines.remove(0));
            match kt_engine::export_mp4_with_backends(
                &project,
                audio_sources,
                video_sources,
                output,
                range,
                &opts,
                &kt_engine::ExportBackends { video_gpu, video_gpu_more: engines, wand: Some(wand_follow(input)), ..Default::default() },
                &std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false)),
                &std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false)),
                // the log facts, in English, on stderr (render-window-v1-parity, D1)
                |e| match e {
                    kt_engine::export::ExportEvent::Opened(r) => eprintln!(
                        "encoder: {} ({}, {}){}",
                        r.encoder,
                        if r.hardware { "hardware" } else { "software" },
                        r.pix_fmt,
                        r.options.iter().map(|(k, v)| format!(" {k}={v}")).collect::<String>()
                    ),
                    kt_engine::export::ExportEvent::Log(l) => eprintln!("{}", export_log_line(&l)),
                    kt_engine::export::ExportEvent::Progress(_) => {}
                },
            ) {
                Ok(stats) => {
                    eprintln!(
                        "ok: {} video frames, {} audio frames, {}, underruns {}, missing layers {}, encoder {}",
                        stats.video_frames,
                        stats.audio_frames,
                        stats.totals(),
                        stats.underruns,
                        stats.missing_video_layers,
                        stats.encoder
                    );
                    if let Some(l) = &stats.loudness {
                        eprintln!(
                            "loudness: {} LUFS, true peak {:.1} dBTP, range {:.1} LU",
                            l.lufs.map_or("silent".to_string(), |v| format!("{v:.1}")),
                            l.dbtp,
                            l.lra
                        );
                        for line in kt_engine::export::loudness_lines(l, &project.loudness, stats.program.as_ref()) {
                            eprintln!("  {line}");
                        }
                    }
                    if let Some(n) = &stats.normalized {
                        eprintln!("  {}", kt_engine::export::normalize_line(n));
                    }
                    eprintln!("{}", stats.stages);
                    if let Some(p) = &profile {
                        eprint!("stages:\n{}", p.report());
                        use std::sync::atomic::Ordering::Relaxed;
                        let (ns, n, px) = (
                            kt_ffmpeg::iostats::RGBA_NS.load(Relaxed),
                            kt_ffmpeg::iostats::RGBA_FRAMES.load(Relaxed),
                            kt_ffmpeg::iostats::RGBA_PIXELS.load(Relaxed),
                        );
                        eprintln!(
                            "  of decode: {} pictures decoded in {:.2} s, {} backward reopens; {n} to RGBA ({:.1} Mpx each) in {:.2} s",
                            kt_ffmpeg::iostats::VDEC_FRAMES.load(Relaxed),
                            kt_ffmpeg::iostats::VDEC_NS.load(Relaxed) as f64 / 1e9,
                            kt_ffmpeg::iostats::VIDEO_REOPENS.load(Relaxed),
                            px as f64 / n.max(1) as f64 / 1e6,
                            ns as f64 / 1e9
                        );
                    }
                    0
                }
                Err(e) => {
                    eprintln!("export: {e}");
                    1
                }
            }
        }
        Some("decode") => {
            // flatpak-flathub (flatpak-check.sh, t971): a file read by our own decoder over every
            // frame of its grid — "the export decodes to its last frame", inside the sandbox too
            let Some(input) = args.get(1) else {
                eprintln!("usage: kt-cli decode <file>");
                return 2;
            };
            match decode_all(input) {
                Ok((frames, last)) => {
                    println!(
                        "decoded {frames} video frames, the last at {:.3} s",
                        last.0 as f64 / kt_time::TICK_HZ as f64
                    );
                    0
                }
                Err(e) => {
                    eprintln!("decode {input}: {e}");
                    1
                }
            }
        }
        Some(cmd) => {
            eprintln!(
                "unknown command: {cmd} (available: version, new, import, export-otio, demo, showcase, roundtrip, probe, render, export, decode, ffmpeg)"
            );
            2
        }
    }
}

/// A demo edit for the site screenshots (port of gen_project from site/screenshots.py —
/// it removes a second writer of the format, R.24 stage 11): six named
/// tracks, markers, a region with loop, FX chains, a morpher.
/// Write the project atomically, with the same code as the GUI (R.49, item 359).
/// A bare `fs::write` left a stub right at the file’s place if the write
/// was interrupted. An existing file is not overwritten without `--force`: kt-cli
/// has neither an asterisk nor a dialog — there is nothing to stop a silent overwrite
/// of someone else’s project.
fn write_project(path: &str, text: &str, force: bool) -> Result<(), i32> {
    let p = std::path::Path::new(path);
    warn_if_locked(path);
    if p.exists() && !force {
        eprintln!("{path}: file exists (use --force to overwrite)");
        return Err(1);
    }
    match kt_otio::write_atomic(p, text) {
        Ok(w) => {
            if !w.dir_synced {
                eprintln!("note: {path} written, but the directory could not be synced");
            }
            Ok(())
        }
        Err(e) => {
            eprintln!("write {path}: {e}");
            Err(1)
        }
    }
}

/// The project is busy with another copy of the program — warn (R.49, item 359).
/// Nothing to forbid: kt-cli reads, and writes on an explicit request.
fn warn_if_locked(path: &str) {
    if !std::path::Path::new(path).exists() {
        return;
    }
    let lock = kt_lock_holder(path);
    if let Some(pid) = lock {
        eprintln!("note: {path} is open in Kinetren (process {pid}) — it may overwrite changes");
    }
}

/// The per-user data directory of the app — the same resolver as kt-app (`kt-dirs`). READ only: what
/// kt-cli writes goes into `kt_dirs::tool_dir()` (own-data-dir).
fn app_data_dir() -> Option<std::path::PathBuf> {
    Some(kt_dirs::data_dir())
}

/// The FFmpeg folder chosen in the app: one line in `<data_dir>/ffmpeg-dir`.
fn ffmpeg_user_choice() -> Option<String> {
    let text = std::fs::read_to_string(app_data_dir()?.join("ffmpeg-dir")).ok()?;
    let line = text.lines().next()?.trim();
    (!line.is_empty()).then(|| line.to_string())
}

/// The process number of the lock holder for the project, if there is one. The format of the
/// lock file is the same as kt-app writes (`project_lock.rs`): the first line is the pid.
fn kt_lock_holder(project: &str) -> Option<u32> {
    let data = app_data_dir()?;
    let lock = kt_dirs::locks::lock_file(&data, std::path::Path::new(project));
    if let Some(pid) = kt_dirs::locks::read_holder(&lock) {
        return Some(pid);
    }
    // an app of the former name (Linux only) that has not migrated yet keeps its locks
    // in the former directory next to `kinetren`
    if cfg!(target_os = "linux") && !kt_dirs::is_fallback() {
        let former = data.parent()?.join("kinotrain").join("locks").join(lock.file_name()?);
        return kt_dirs::locks::read_holder(&former);
    }
    None
}

/// The export opens its sources with a render's decoder settings, scoped to this opening as the render
/// window's (export: "A render's decoder settings are its own"; found-defects 1059): a process-wide
/// set outlived the export and reached every source opened after it.
fn open_render_sources<R>(free: Option<u64>, w: u32, h: u32, open: impl FnOnce() -> R) -> R {
    let settings = kt_ffmpeg::DecodeSettings {
        decode_threads: kt_gpu::memory::decode_threads(free, w, h),
        rgba_threads: kt_gpu::memory::rgba_threads(free, w, h),
        device: kt_ffmpeg::decode_device(),
        claim: true,
    };
    kt_ffmpeg::with_decode_settings(settings, open)
}

// a test that reads what the process has one of (the trace, the ledger) runs in a process of its own; at the test end, as
// every `#[cfg(test)]` item: the source guards read a file up to its first one (t3613)
#[cfg(test)]
#[path = "../../kt-app/src/alone.rs"]
mod alone;

#[cfg(test)]
mod export_tests {
    /// Test t3602 (export, found-defects 1059): `kt-cli export` opens its sources with a render's
    /// decoder settings, and nothing opened after them takes those settings.
    #[test]
    fn t3602_the_exports_decoder_settings_do_not_leak() {
        let before = kt_ffmpeg::opening_settings();
        // a machine short of memory: a render's settings differ from the defaults
        let free = Some(1u64 << 30);
        let want = kt_ffmpeg::DecodeSettings {
            decode_threads: kt_gpu::memory::decode_threads(free, 3840, 2160),
            rgba_threads: kt_gpu::memory::rgba_threads(free, 3840, 2160),
            device: kt_ffmpeg::decode_device(),
        claim: true,
        };
        assert_ne!(want, before, "the scene: a render's settings equal the defaults");
        let inside = super::open_render_sources(free, 3840, 2160, kt_ffmpeg::opening_settings);
        assert_eq!(inside, want, "the export's sources did not open with a render's settings");
        assert_eq!(kt_ffmpeg::opening_settings(), before, "the export's settings outlived its opening");
        assert_eq!((kt_ffmpeg::decode_threads_set(), kt_ffmpeg::rgba_threads_set()), (before.decode_threads, before.rgba_threads));
        // and the export goes through it: the one process-wide set left is the preview tools' own (the
        // editor's preview takes a render's threads process-wide too)
        let src = include_str!("main.rs");
        let src = &src[..src.find(concat!("mod export", "_tests")).unwrap()];
        let sets: Vec<&str> = src.lines().filter(|l| l.contains(concat!("kt_ffmpeg::set_", "decode_threads(")) || l.contains(concat!("kt_ffmpeg::set_", "rgba_threads("))).collect();
        assert_eq!(sets, ["    kt_ffmpeg::set_decode_threads(threads);"], "a process-wide decoder setting outside the preview tools");
        assert!(src.contains(concat!("match open_", "render_sources(free")), "the export opens its sources around the scope");
    }
}

#[cfg(test)]
mod graph_tests {
    use kt_model::fx_graph::{FxIn, SlotInputs};

    /// Test t3225 (fx-graph-dag, the probe): an event that branches prints what every slot reads, a
    /// slot that reaches no Output marked, and the reads it makes beyond its own.
    #[test]
    fn t3225_the_probe_prints_the_arms_and_the_reads() {
        kt_plugins_builtin::install();
        let fx = |id: &str| kt_model::FxInstance::plugin(id).unwrap();
        let mut p = kt_model::demo::demo_project(kt_model::demo::DemoSources::Synth);
        let c = p.clips.edit_where(|c| c.kind == kt_model::ClipKind::Video).expect("a video event");
        c.fx = vec![
            kt_model::FxInstance::slowed_reverb(0.5, 0.35, 100.0),
            fx("glow"),
            fx("blur"),
            kt_model::FxInstance::Merge { mode: kt_model::MergeMode::default(), mix: 1.0 },
        ];
        let src = SlotInputs { main: FxIn::Source, ..Default::default() };
        c.fx_in = vec![SlotInputs::default(), src, src, SlotInputs { main: FxIn::Prev, second: Some(FxIn::Slot(0)), matte: None, ..Default::default() }];
        assert_eq!(
            super::graph_lines(&c.fx, &c.fx_in),
            [
                "graph 0:slowed_reverb <- source",
                "graph 1:glow <- source  (dangles)",
                "graph 2:blur <- source",
                "graph 3:merge <- 2:blur, foreground 0:slowed_reverb",
                "second read opened by 0:slowed_reverb",
            ]
        );
    }
}
