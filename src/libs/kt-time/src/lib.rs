//! Time model: integer ticks of 1/90000 s.
//!
//! 90 kHz divides evenly by all supported fps (24/25/30/60) and by the step of an
//! audio burst (1024 frames @ 48 kHz = 1920 ticks). All times in the engine and in the
//! project format are expressed in ticks; milliseconds — only at the UI boundary.


// mingw's round/roundf get the half boundary wrong (windows-build, t198)
#[cfg(all(windows, target_env = "gnu"))]
mod libm_fix;
/// The COM apartment of a thread that calls a library's COM code (found-defects 1216).
#[cfg(windows)]
pub mod apartment;
pub mod block;
pub mod cost;
/// The process's own record of a native death, behind `KT_FAULT_RECORD` (found-defects 860).
pub mod fault;
pub mod mem;
pub mod prio;
/// A kind's version in the durable stores' salts: its source and its stored references (determinism-relaxed D4).
pub mod refver;
pub mod rest;
pub mod sched;
pub mod shutdown;
pub mod trace;
pub mod work;

/// What a test that gives up says of the machine (rest-is-said D5).
pub mod testing {
    /// The load average, the memory available and who of the program was not at rest.
    pub fn context() -> String {
        let load = std::fs::read_to_string("/proc/loadavg").ok();
        let load = load.as_deref().and_then(|l| l.split_whitespace().next()).unwrap_or("?");
        let mem = crate::mem::available().map_or("?".into(), |b| format!("{} MB", b >> 20));
        format!("load {load}, memory available {mem}, not at rest: {}", crate::rest::said(&crate::rest::busy()))
    }

    /// Running under wine? wine's `ntdll` exports `wine_get_version`, Windows' does not — the standard check; no
    /// process, no registry. A test whose measurement under wine is wine's and not the platform's asks it: the wine
    /// stand's math is its own C (found-defects 1191). Its libm calls cost more than glibc's (1192) — and Windows' own
    /// UCRT costs as much (found-defects 1351: the CI runner measured 3–15 % under the stand): that cost is the
    /// platform's, and a test judges it on Windows by bounds of its own, under wine and on the runner alike
    /// (kt-engine's t1980).
    #[cfg(windows)]
    pub fn under_wine() -> bool {
        #[link(name = "kernel32")]
        unsafe extern "system" {
            fn GetModuleHandleW(name: *const u16) -> *mut core::ffi::c_void;
            fn GetProcAddress(module: *mut core::ffi::c_void, name: *const u8) -> *mut core::ffi::c_void;
        }
        let name: Vec<u16> = "ntdll.dll\0".encode_utf16().collect();
        // SAFETY: both read only the strings they are given, and the handle is the one just returned
        unsafe {
            let ntdll = GetModuleHandleW(name.as_ptr());
            !ntdll.is_null() && !GetProcAddress(ntdll, c"wine_get_version".as_ptr().cast()).is_null()
        }
    }

    #[cfg(not(windows))]
    pub fn under_wine() -> bool {
        false
    }

    /// Whether this run stores references rather than reads them: `KT_STORE_REFERENCES=1` (all), or a list of names
    /// separated by commas (determinism-relaxed D5).
    pub fn storing(name: &str) -> bool {
        match std::env::var("KT_STORE_REFERENCES") {
            Ok(v) if v == "1" || v == "all" => true,
            Ok(v) => v.split(',').any(|n| n.trim() == name),
            Err(_) => false,
        }
    }

    /// A test's stored reference (determinism-relaxed D5): the result a test compares through its class, kept in
    /// `<dir>/<name>.bin` (`dir` is the crate's `references`). Storing (`KT_STORE_REFERENCES`), `made` is written and
    /// returned; else the file is read. A reference is re-stored only by a change that moved its result outside its class,
    /// with the measured difference written beside it in the change; regenerating with nothing changed gives the same bytes
    /// (t4182: the producers are repeatable, level 2).
    pub fn reference(dir: &std::path::Path, name: &str, made: impl FnOnce() -> Vec<u8>) -> Vec<u8> {
        let path = dir.join(format!("{name}.bin"));
        if storing(name) {
            let bytes = made();
            store(dir, name, &bytes);
            return bytes;
        }
        std::fs::read(&path).unwrap_or_else(|e| {
            panic!("no stored reference {} ({e}): store it with KT_STORE_REFERENCES={name}", path.display())
        })
    }

    /// The tool's write (determinism-relaxed D5): `<dir>/<name>.bin` and its row in `<dir>/PROVENANCE` — the name, the
    /// machine (processor, system, architecture), the day it was stored and, from `KT_STORE_WHY`, why it was stored again. The measured differences that made a change
    /// re-store it are written in that change's design, which the row's day finds.
    pub fn store(dir: &std::path::Path, name: &str, bytes: &[u8]) {
        std::fs::create_dir_all(dir).expect("the references folder");
        std::fs::write(dir.join(format!("{name}.bin")), bytes).expect("a reference written");
        let list = dir.join("PROVENANCE");
        // test processes store at once (nextest runs each test as a process): the list is read and written under a lock,
        // or one process's rewrite drops the rows another just added
        let lock = std::fs::File::create(dir.join(".PROVENANCE.lock")).expect("the provenance lock");
        lock.lock().expect("the provenance lock taken");
        let old = std::fs::read_to_string(&list).unwrap_or_default();
        let mut rows: Vec<String> =
            old.lines().filter(|l| l.split('\t').next() != Some(name)).map(str::to_string).collect();
        // why it was stored again, and what moved (`KT_STORE_WHY`): the change and where its measured difference is written
        let why = std::env::var("KT_STORE_WHY").unwrap_or_default();
        rows.push(format!("{name}\t{}\t{}{}", machine(), today(), if why.is_empty() { String::new() } else { format!("\t{why}") }));
        rows.sort();
        std::fs::write(&list, rows.join("\n") + "\n").expect("the provenance written");
    }

    /// A stored reference's provenance row, if it has one.
    pub fn provenance(dir: &std::path::Path, name: &str) -> Option<String> {
        let list = std::fs::read_to_string(dir.join("PROVENANCE")).ok()?;
        list.lines().find(|l| l.split('\t').next() == Some(name)).map(str::to_string)
    }

    fn machine() -> String {
        let cpu = std::fs::read_to_string("/proc/cpuinfo")
            .ok()
            .and_then(|c| c.lines().find(|l| l.starts_with("model name")).map(|l| l.split(':').nth(1).unwrap_or("").trim().to_string()))
            .unwrap_or_else(|| "?".into());
        format!("{cpu}, {}/{}", std::env::consts::OS, std::env::consts::ARCH)
    }

    /// The UTC day, `YYYY-MM-DD` (the civil calendar from days since 1970).
    fn today() -> String {
        let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs()) as i64;
        let z = secs.div_euclid(86_400) + 719_468;
        let era = z.div_euclid(146_097);
        let doe = z - era * 146_097;
        let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
        let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
        let mp = (5 * doy + 2) / 153;
        let d = doy - (153 * mp + 2) / 5 + 1;
        let m = if mp < 10 { mp + 3 } else { mp - 9 };
        let y = yoe + era * 400 + i64::from(m <= 2);
        format!("{y:04}-{m:02}-{d:02}")
    }

    /// Interleaved samples as a reference's bytes (little-endian f32), and back.
    pub fn f32_bytes(v: &[f32]) -> Vec<u8> {
        v.iter().flat_map(|x| x.to_le_bytes()).collect()
    }

    pub fn bytes_f32(b: &[u8]) -> Vec<f32> {
        b.chunks_exact(4).map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]])).collect()
    }
}

use serde::{Deserialize, Serialize};

/// How long a TEST waits for what must happen: the hang guard of every such wait in the workspace
/// (test-stability). It says nothing about speed. A loaded disk took 137 s over one fsync, so a bound
/// meant to catch a slow program only caught the machine; only a program that never gets there
/// reaches this one. A wait whose limit IS the check (a budget the program promises) keeps its limit.
pub const TEST_WAIT: std::time::Duration = std::time::Duration::from_secs(600);

/// The deadline of a test's wait that starts now: [`TEST_WAIT`] from this moment.
pub fn test_deadline() -> std::time::Instant {
    std::time::Instant::now() + TEST_WAIT
}

/// Tick frequency, Hz.
pub const TICK_HZ: i64 = 90_000;

/// Audio sampling rate inside the engine. All audio after decoding is 48 kHz.
pub const AUDIO_SAMPLE_RATE: u32 = 48_000;

/// Audio channels inside the engine (interleaved stereo).
pub const AUDIO_CHANNELS: usize = 2;

/// Frames (sample pairs) in one audio burst.
pub const AUDIO_BURST_FRAMES: usize = 1024;

/// Step of an audio burst in ticks: 90000 * 1024 / 48000 = 1920 (exact).
pub const AUDIO_BURST_TICKS: i64 = TICK_HZ * AUDIO_BURST_FRAMES as i64 / AUDIO_SAMPLE_RATE as i64;

/// A moment in time / a duration in ticks of 1/90000 s.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize,
)]
#[serde(transparent)]
pub struct Tick(pub i64);

const fn gcd(a: i64, b: i64) -> i64 {
    if b == 0 { a } else { gcd(b, a % b) }
}

impl Tick {
    pub const ZERO: Tick = Tick(0);

    pub fn from_ms(ms: i64) -> Tick {
        Tick(ms * TICK_HZ / 1000)
    }

    /// To milliseconds rounded toward zero (for display in the UI).
    pub fn as_ms(self) -> i64 {
        self.0 * 1000 / TICK_HZ
    }

    pub fn from_secs_f64(s: f64) -> Tick {
        Tick((s * TICK_HZ as f64).round() as i64)
    }

    pub fn as_secs_f64(self) -> f64 {
        self.0 as f64 / TICK_HZ as f64
    }

    /// Ticks → audio sample (frame) number. Exact: 48000/90000 = 8/15.
    /// Careful: exact only on ticks that are multiples of 15/8 (burst boundaries are multiples).
    pub fn to_audio_frames(self) -> i64 {
        self.0 * AUDIO_SAMPLE_RATE as i64 / TICK_HZ
    }

    /// Audio sample (frame) number → ticks. Exact: 90000/48000 = 15/8 requires a multiple of 8,
    /// so we compute by multiplying before dividing.
    /// Align a tick UP to the audio grid (a multiple of 15 ticks): the round trip
    /// “tick → audio frame → tick” truncates downward and is exact only on multiples of 15.
    /// Because of this, navigation “strictly to the right” got stuck on one point —
    /// the cursor after a seek landed on the tick to the LEFT of the target (item 7 of round 10).
    pub fn align_audio_up(self) -> Tick {
        const STEP: i64 = TICK_HZ / gcd(TICK_HZ, AUDIO_SAMPLE_RATE as i64); // 15
        Tick(self.0.div_euclid(STEP) * STEP + if self.0.rem_euclid(STEP) > 0 { STEP } else { 0 })
    }

    pub fn from_audio_frames(frames: i64) -> Tick {
        Tick(frames * TICK_HZ / AUDIO_SAMPLE_RATE as i64)
    }

    pub fn saturating_sub(self, rhs: Tick) -> Tick {
        Tick(self.0.saturating_sub(rhs.0))
    }
}

impl std::ops::Add for Tick {
    type Output = Tick;
    fn add(self, rhs: Tick) -> Tick {
        Tick(self.0 + rhs.0)
    }
}

impl std::ops::Sub for Tick {
    type Output = Tick;
    fn sub(self, rhs: Tick) -> Tick {
        Tick(self.0 - rhs.0)
    }
}

impl std::ops::Mul<i64> for Tick {
    type Output = Tick;
    fn mul(self, rhs: i64) -> Tick {
        Tick(self.0 * rhs)
    }
}

/// A half-open range of ticks `[start, end)`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct TickRange {
    pub start: Tick,
    pub end: Tick,
}

impl TickRange {
    pub fn new(start: Tick, end: Tick) -> TickRange {
        TickRange { start, end }
    }

    pub fn len(&self) -> Tick {
        Tick((self.end.0 - self.start.0).max(0))
    }

    pub fn is_empty(&self) -> bool {
        self.end.0 <= self.start.0
    }

    pub fn contains(&self, t: Tick) -> bool {
        self.start <= t && t < self.end
    }

    pub fn intersect(&self, other: &TickRange) -> TickRange {
        TickRange {
            start: Tick(self.start.0.max(other.start.0)),
            end: Tick(self.end.0.min(other.end.0)),
        }
    }

    pub fn overlaps(&self, other: &TickRange) -> bool {
        !self.intersect(other).is_empty()
    }
}

/// The project's video frame grid.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct FpsGrid {
    pub fps: u32,
}

impl FpsGrid {
    pub fn new(fps: u32) -> FpsGrid {
        assert!(fps > 0 && TICK_HZ % fps as i64 == 0, "fps must divide 90000");
        FpsGrid { fps }
    }

    /// Frame step in ticks.
    pub fn frame_step(&self) -> i64 {
        TICK_HZ / self.fps as i64
    }

    /// Number of the frame containing tick `t` (floor).
    pub fn frame_index(&self, t: Tick) -> i64 {
        t.0.div_euclid(self.frame_step())
    }

    /// Tick of the start of frame number `idx`.
    pub fn frame_start(&self, idx: i64) -> Tick {
        Tick(idx * self.frame_step())
    }

    /// Alignment of a tick DOWN to a frame boundary.
    pub fn align_floor(&self, t: Tick) -> Tick {
        self.frame_start(self.frame_index(t))
    }
}

/// Number of the audio burst containing tick `t` (floor; a burst covers [n*1920, (n+1)*1920)).
pub fn audio_burst_index(t: Tick) -> i64 {
    t.0.div_euclid(AUDIO_BURST_TICKS)
}

/// Tick of the start of the audio burst with number `idx`.
pub fn audio_burst_start(idx: i64) -> Tick {
    Tick(idx * AUDIO_BURST_TICKS)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn audio_burst_step_is_exact() {
        assert_eq!(AUDIO_BURST_TICKS, 1920);
        // A burst boundary always falls on a whole sample, and back.
        for idx in [0i64, 1, 7, 1000, 123_456] {
            let t = audio_burst_start(idx);
            let frames = t.to_audio_frames();
            assert_eq!(frames, idx * AUDIO_BURST_FRAMES as i64);
            assert_eq!(Tick::from_audio_frames(frames), t);
        }
    }

    #[test]
    fn fps_grids_divide_tick_hz() {
        for fps in [24u32, 25, 30, 60] {
            let g = FpsGrid::new(fps);
            assert_eq!(g.frame_step() * fps as i64, TICK_HZ);
            // floor alignment within a frame is stable
            let t = Tick(g.frame_step() * 5 + g.frame_step() / 2);
            assert_eq!(g.frame_index(t), 5);
            assert_eq!(g.align_floor(t), Tick(g.frame_step() * 5));
        }
    }

    #[test]
    fn range_semantics_half_open() {
        let r = TickRange::new(Tick(100), Tick(200));
        assert!(r.contains(Tick(100)));
        assert!(!r.contains(Tick(200)));
        assert!(r.overlaps(&TickRange::new(Tick(199), Tick(300))));
        assert!(!r.overlaps(&TickRange::new(Tick(200), Tick(300))));
        assert!(TickRange::new(Tick(5), Tick(5)).is_empty());
    }

    #[test]
    fn negative_ticks_floor_correctly() {
        assert_eq!(audio_burst_index(Tick(-1)), -1);
        assert_eq!(audio_burst_index(Tick(0)), 0);
        let g = FpsGrid::new(30);
        assert_eq!(g.frame_index(Tick(-1)), -1);
    }
}
