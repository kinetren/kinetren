//! The first contact with a libva driver happens in a throwaway process (hw-encode-context D10).
//!
//! `h264_vaapi` and Linux `h264_qsv` load the machine's VA driver into whoever opens them, and a
//! driver that faults takes that process with it: no return code reaches the cascade, so the render
//! and the unsaved project end there (ktprompts v26.10 T16). So our own binary is started once more
//! to open the device, open the encoder and encode a few frames into `/dev/null`; only when it
//! says so does the driver enter this process. A signal, a hang or a refusal in it is a skip with
//! a reason. Nothing is remembered: every export asks again (the export spec's "no cached verdict").
//!
//! A binary that hosts the trial calls [`serve`] at the top of `main`, before it does any work. A process that did not (a
//! test harness) has no way to run it, and opens in-process as before: [`Verdict::NotHosted`].

use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

const TRIAL_ARG: &str = "--kt-hw-trial";
/// What the throwaway process prints its verdict after; a driver may print to stdout too.
const ANSWER: &str = "kt-hw-trial: ";
/// Frames of the trial: enough to get past the first picture, where a driver that opens and cannot
/// encode refuses. Three, for the P frames after the IDR.
const TRIAL_FRAMES: usize = 3;
/// The output of the trial: nothing is left behind, whatever happens to the process.
pub(crate) const TRIAL_SINK: &str = "/dev/null";
const ENCODER_TIMEOUT: Duration = Duration::from_secs(20);
/// A device's trial opens the device only (`available_encoders`, `hw_report`, a decode node's verdict).
const DEVICE_TIMEOUT: Duration = Duration::from_secs(5);
/// The bounds above are the DRIVER's: they count from the trial's `started` word, printed once FFmpeg is loaded and
/// before the driver is touched. Starting the process itself — a debug binary of hundreds of megabytes on a loaded machine — has this bound of
/// its own; counted together, the driver "did not answer in 20 s" while the process was still loading (stage 26's live
/// `hwencode`, found-defects 999).
const START_TIMEOUT: Duration = Duration::from_secs(120);
/// What the trial says first, before any work. A start past its bound is a verdict of time too (it begins with
/// [`NO_ANSWER`]), so a verdict kept for the process asks again after a minute rather than refusing until a restart.
const STARTED: &str = "started";

/// How a verdict of time begins: it says as much of the machine's load as of the driver.
pub const NO_ANSWER: &str = "the driver did not answer";

static HOSTED: AtomicBool = AtomicBool::new(false);
static IN_TRIAL: AtomicBool = AtomicBool::new(false);

/// What the throwaway process found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Verdict {
    /// This process cannot run the trial: open in-process.
    NotHosted,
    /// It worked there; the text is the driver's vendor for a device, empty for an encoder.
    Passed(String),
    /// It did not, and why: the failing part, or how the process died.
    Refused(String),
}

/// What a binary adds to the trial of its own: kt-ffmpeg knows no composing device.
#[derive(Clone, Copy)]
pub struct Host {
    /// Draw into a surface of an opened encoder on `card` and prove it (export-into-surface D6).
    pub surface: fn(crate::SurfacePool, crate::Muxer, &str) -> Result<(), String>,
}

/// [`serve_with`] of a binary that draws into no surface.
pub fn serve() {
    serve_with(None);
}

/// Call at the top of `main` of a binary that exports: marks it as hosting the trial, and when this
/// process IS a trial, runs it and exits.
pub fn serve_with(host: Option<Host>) {
    HOSTED.store(true, Ordering::Relaxed);
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().map(String::as_str) != Some(TRIAL_ARG) {
        return;
    }
    IN_TRIAL.store(true, Ordering::Relaxed);
    // a test stands for a slow start of the process (t3640): the delay comes before the word
    if let Some(ms) = std::env::var("KT_HW_TRIAL_START_DELAY_MS").ok().and_then(|v| v.parse().ok()) {
        std::thread::sleep(Duration::from_millis(ms));
    }
    // loading FFmpeg is the process's start too, not the driver's answer: on a loaded machine the libraries alone took
    // longer than a test's bound (found-defects 1168: t3640 read "the driver did not answer in 1 s"). A test stands for a
    // slow load (t3660)
    if let Some(ms) = std::env::var("KT_HW_TRIAL_LOAD_DELAY_MS").ok().and_then(|v| v.parse().ok()) {
        std::thread::sleep(Duration::from_millis(ms));
    }
    let _ = crate::init();
    // the parent's driver bound counts from here, not from the spawn
    println!("{ANSWER}{STARTED}");
    let _ = std::io::Write::flush(&mut std::io::stdout());
    let answer = match args.get(1).map(String::as_str) {
        Some("device") => args.get(2).ok_or("no device".to_string()).and_then(|p| trial_device(p)),
        Some("encoder") => trial_encoder(&args[2..]),
        Some("decode") => trial_decode(&args[2..]),
        Some("surface") => host.ok_or("no surface trial".to_string()).and_then(|h| trial_surface(&args[2..], h)),
        _ => Err("unknown trial".to_string()),
    };
    match answer {
        Ok(text) => println!("{ANSWER}ok {text}"),
        Err(why) => println!("{ANSWER}fail {why}"),
    }
    std::process::exit(0);
}

fn trial_device(path: &str) -> Result<String, String> {
    match crate::hw_open_device(path) {
        Some(r) => r,
        None => Err("FFmpeg is not loaded".into()),
    }
}

/// `<path> <stream>`, on the device the environment names: what the proof says is the asker's to find again.
fn trial_decode(args: &[String]) -> Result<String, String> {
    let [path, stream] = args else { return Err("bad trial arguments".into()) };
    crate::prove_file(path, stream.parse().map_err(|_| "bad stream")?).or_else(|_| Ok(String::new()))
}

/// `<card> <name> <width> <height> <fps as num/den> <quality> <bitrate, 0 = none>`
fn trial_surface(args: &[String], host: Host) -> Result<String, String> {
    let Some((card, args)) = args.split_first() else {
        return Err("bad trial arguments".into());
    };
    let (cfg, name) = trial_config(args)?;
    crate::with_surfaces(|| {
        let muxer = crate::Muxer::open(&cfg).map_err(|e| failing_part(&e.to_string(), &name))?;
        (host.surface)(muxer.surfaces()?, muxer, card).map(|()| String::new())
    })
}

/// `<name> <width> <height> <fps as num/den> <quality> <bitrate, 0 = none>`
fn trial_config(args: &[String]) -> Result<(crate::MuxConfig, String), String> {
    let [name, width, height, fps, quality, bitrate] = args else {
        return Err("bad trial arguments".into());
    };
    let number = |s: &String| s.parse::<u32>().map_err(|_| format!("bad number {s}"));
    let (width, height) = (number(width)?.max(2) & !1, number(height)?.max(2) & !1);
    let cfg = crate::MuxConfig {
        path: TRIAL_SINK.into(),
        width,
        height,
        // `num/den` (found-defects 823), or a whole rate
        frame_rate: match fps.split_once('/') {
            Some((n, d)) => crate::Rate { num: number(&n.to_string())?, den: number(&d.to_string())?.max(1) },
            None => crate::Rate::whole(number(fps)?),
        },
        time_base: None,
        quality: number(quality)?,
        video_bitrate: Some(number(bitrate)?).filter(|b| *b > 0),
        audio_bitrate: 128_000,
        force_encoder: Some(name.clone()),
        threads: 0,
        // the codec family the name belongs to: the cascade it is forced within (render-settings D3)
        format: crate::format::OutputFormat {
            video: crate::encoders::codec_of(crate::search::Os::NATIVE, name).unwrap_or_default(),
            ..Default::default()
        },
    };
    Ok((cfg, name.clone()))
}

fn trial_encoder(args: &[String]) -> Result<String, String> {
    let (cfg, name) = &trial_config(args)?;
    let mut muxer = crate::Muxer::open(cfg).map_err(|e| failing_part(&e.to_string(), name))?;
    let grey = vec![128u8; cfg.width as usize * cfg.height as usize * 4];
    for _ in 0..TRIAL_FRAMES {
        muxer.write_video(&grey).map_err(|e| format!("first frames: {e}"))?;
    }
    // `finish` flushes what the encoder still holds, so the count is taken after it
    let bytes = muxer.finish_counted().map_err(|e| format!("first frames: {e}"))?;
    if bytes == 0 {
        return Err("first frames: the encoder produced no data".into());
    }
    Ok(String::new())
}

/// The failing part of a cascade error: "no VAAPI device (…)", "code N", "not in this FFmpeg build".
pub fn failing_part(error: &str, encoder: &str) -> String {
    error
        .split_once(&format!("{encoder}: "))
        .map(|(_, rest)| rest.strip_suffix(')').unwrap_or(rest).to_string())
        .unwrap_or_else(|| error.to_string())
}

/// Ask whether `name` opens and encodes at the export's settings, in a throwaway process.
pub fn ask_encoder(name: &str, cfg: &crate::MuxConfig) -> Verdict {
    ask(&[vec!["encoder".to_string()], encoder_args(name, cfg)].concat(), ENCODER_TIMEOUT)
}

/// Ask whether `card` draws into the encoder's surfaces, in a throwaway process that hosts the drawing.
pub(crate) fn ask_surface(card: &str, encoder: &[String]) -> Verdict {
    ask(&[&["surface".to_string(), card.to_string()], encoder].concat(), ENCODER_TIMEOUT)
}

pub(crate) fn encoder_args(name: &str, cfg: &crate::MuxConfig) -> Vec<String> {
    vec![
        name.to_string(),
        cfg.width.to_string(),
        cfg.height.to_string(),
        format!("{}/{}", cfg.frame_rate.num, cfg.frame_rate.den),
        cfg.quality.to_string(),
        cfg.video_bitrate.unwrap_or(0).to_string(),
    ]
}

/// Ask whether `path` opens as a VAAPI device, in a throwaway process.
pub fn ask_device(path: &str) -> Verdict {
    ask(&["device".to_string(), path.to_string()], DEVICE_TIMEOUT)
}

/// Ask whether a file's video stream decodes on `node` without ending the process that does it.
pub(crate) fn ask_decode(node: &str, path: &str, stream: i32) -> Verdict {
    let args = ["decode".to_string(), path.to_string(), stream.to_string()];
    ask_with(&args, DEVICE_TIMEOUT, &[("KINETREN_VAAPI_DEVICE", node)])
}

fn ask(args: &[String], timeout: Duration) -> Verdict {
    ask_with(args, timeout, &[])
}

fn ask_with(args: &[String], timeout: Duration, env: &[(&str, &str)]) -> Verdict {
    if !HOSTED.load(Ordering::Relaxed)
        || IN_TRIAL.load(Ordering::Relaxed)
        || crate::search::Os::NATIVE != crate::search::Os::Linux
    {
        return Verdict::NotHosted;
    }
    // a test shortens the wait for a driver that hangs
    let timeout = std::env::var("KT_HW_TRIAL_TIMEOUT_MS")
        .ok()
        .and_then(|v| v.parse().ok())
        .map_or(timeout, Duration::from_millis);
    let exe = match std::env::current_exe() {
        Ok(e) => e,
        Err(e) => return Verdict::Refused(format!("no test process: {e}")),
    };
    let mut command = Command::new(exe);
    command.arg(TRIAL_ARG).args(args).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null());
    command.envs(env.iter().copied());
    // the same FFmpeg: the folder chosen in the app is not in the environment
    if let Some(dir) = crate::user_ffmpeg_dir() {
        command.env("KINETREN_FFMPEG_DIR", dir);
    }
    let mut child = match command.spawn() {
        Ok(c) => c,
        Err(e) => return Verdict::Refused(format!("no test process: {e}")),
    };
    // the output is read as it comes: the `started` word starts the driver's bound
    let (tx, rx) = std::sync::mpsc::channel::<String>();
    let reader = child.stdout.take().map(|pipe| {
        std::thread::spawn(move || {
            for line in std::io::BufRead::lines(std::io::BufReader::new(pipe)).map_while(Result::ok) {
                if tx.send(line).is_err() {
                    break;
                }
            }
        })
    });
    let spawned = Instant::now();
    let mut alive: Option<Instant> = None;
    let mut lines = Vec::new();
    let status = loop {
        while let Ok(l) = rx.try_recv() {
            if alive.is_none() && l.strip_prefix(ANSWER) == Some(STARTED) {
                alive = Some(Instant::now());
            }
            lines.push(l);
        }
        match child.try_wait() {
            Ok(Some(s)) => break s,
            Ok(None) => {
                let late = match alive {
                    Some(at) if at.elapsed() >= timeout => Some(format!("{NO_ANSWER} in {} s", timeout.as_secs_f32())),
                    None if spawned.elapsed() >= START_TIMEOUT => {
                        Some(format!("{NO_ANSWER}: the test process did not start in {} s", START_TIMEOUT.as_secs()))
                    }
                    _ => None,
                };
                if let Some(why) = late {
                    let _ = child.kill();
                    let _ = child.wait();
                    return Verdict::Refused(why);
                }
                std::thread::sleep(Duration::from_millis(5));
            }
            Err(e) => return Verdict::Refused(format!("no test process: {e}")),
        }
    };
    if let Some(r) = reader {
        let _ = r.join();
    }
    lines.extend(rx.try_iter());
    let answer = lines.iter().rev().filter_map(|l| l.strip_prefix(ANSWER)).find(|a| *a != STARTED);
    match answer {
        Some(a) if a == "ok" || a.starts_with("ok ") => Verdict::Passed(a[2..].trim().to_string()),
        Some(a) => Verdict::Refused(a.strip_prefix("fail ").unwrap_or(a).to_string()),
        None => Verdict::Refused(death(&status)),
    }
}

#[cfg(unix)]
fn death(status: &std::process::ExitStatus) -> String {
    use std::os::unix::process::ExitStatusExt;
    match status.signal() {
        Some(s) => format!("the driver crashed in a test process (signal {s})"),
        None => format!("the test process ended without an answer ({status})"),
    }
}

#[cfg(not(unix))]
fn death(status: &std::process::ExitStatus) -> String {
    format!("the test process ended without an answer ({status})")
}
