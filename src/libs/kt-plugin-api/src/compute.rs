//! The compute door (compute-kernels, F-EXT-004): a kernel names WGSL compute shaders and buffers
//! as one [`Job`]; the host runs it on its own device and hands the named buffers back. A plugin
//! sees nothing of wgpu. The bindings of a step's shader are fixed: 0 is the uniform, then `read`
//! as read-only storage, then `write` as read-write storage.

use std::sync::{Arc, Mutex, OnceLock};

/// A buffer of one job: an index into [`Job::buffers`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Buf(pub usize);

/// How a job's buffer starts.
#[derive(Debug, Clone, Copy)]
pub enum Init<'a> {
    Bytes(&'a [u8]),
    /// That many zero bytes.
    Zero(u64),
    /// A copy, on the device, of a buffer the host already holds there (stream-front-on-device): the
    /// output of the slots in front of a stream stage reaches the codec without a processor round
    /// trip. A host that does not own it refuses the job.
    Held(&'a Held),
}

impl Init<'_> {
    /// The buffer's length in bytes.
    pub fn len(&self) -> u64 {
        match self {
            Init::Bytes(b) => b.len() as u64,
            Init::Zero(n) => *n,
            Init::Held(h) => h.len,
        }
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

/// A buffer the host keeps on its compute device: `len` bytes, its contents ordered before any job
/// submitted after it was made (one queue). Opaque to a plugin; the host downcasts `inner` to its own
/// type. Dropping the last clone gives the buffer back to the host.
#[derive(Clone)]
pub struct Held {
    pub len: u64,
    pub inner: Arc<dyn std::any::Any + Send + Sync>,
}

impl std::fmt::Debug for Held {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Held({} bytes)", self.len)
    }
}

/// One dispatch.
#[derive(Debug, Clone, Copy)]
pub struct Step<'a> {
    /// What the telemetry journal's GPU record calls this dispatch (`datamosh:search`).
    pub name: &'a str,
    pub shader: &'a str,
    pub uniform: &'a [u8],
    pub read: &'a [Buf],
    pub write: &'a [Buf],
    pub groups: [u32; 3],
}

/// The steps run in order; `reads` come back in order.
#[derive(Debug, Clone, Copy)]
pub struct Job<'a> {
    pub buffers: &'a [Init<'a>],
    pub steps: &'a [Step<'a>],
    pub reads: &'a [Buf],
}

/// A compute shader a plugin runs (pipeline-prewarm D6): its text and how many buffers a step with
/// it reads and writes, which fix its bindings. A plugin names them in `Plugin::compute_shaders`.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Shader {
    pub text: std::borrow::Cow<'static, str>,
    pub reads: usize,
    pub writes: usize,
}

/// The host's compute device. `run` blocks until the buffers are back; an error names what the
/// device refused and never panics.
pub trait ComputeHost: Send + Sync {
    fn run(&self, job: &Job<'_>) -> Result<Vec<Vec<u8>>, String>;
    /// Whether `run_keeping` keeps buffers on the device (stream-round-trips D1).
    fn keeps(&self) -> bool {
        false
    }
    /// Whether a stream walk's pictures stay on the device for the composite (stream-picture-stays D3):
    /// the host's device is the one the window composes on, so a picture read back would only be
    /// uploaded there again. A kernel then keeps the pictures it shows held (`run_keeping`), and its
    /// `render_held` gives them. `false` — they come back to the processor, as before.
    fn holds_pictures(&self) -> bool {
        false
    }
    /// `run`, and the buffers `keep` names stay on the device as [`Held`] buffers, in `keep`'s order:
    /// a later job reads them as `Init::Held`, copied on the device, no readback and no upload
    /// (stream-round-trips D1: a history walk's state between its batches and its walks). Only called
    /// where `keeps()` says so.
    fn run_keeping(&self, job: &Job<'_>, _keep: &[Buf]) -> Result<(Vec<Vec<u8>>, Vec<Held>), String> {
        self.run(job).map(|r| (r, Vec::new()))
    }
    /// Compile `shader` and run it once off any frame, so a job using it compiles nothing
    /// (pipeline-prewarm D6). Blocks until done.
    fn prepare(&self, _shader: &Shader) -> Result<(), String> {
        Ok(())
    }
}

type Open = fn() -> Result<Arc<dyn ComputeHost>, String>;

static OPEN: OnceLock<Open> = OnceLock::new();
static HOST: OnceLock<Result<Arc<dyn ComputeHost>, String>> = OnceLock::new();
static FAILED: Mutex<Option<String>> = Mutex::new(None);

/// Name how the process opens its device, once; it is opened at the first use, so a project with no
/// compute kernel never creates one.
pub fn install(open: Open) {
    let _ = OPEN.set(open);
}

/// The device, or `None` — none was installed, none opened, or a job failed on it.
pub fn host() -> Option<&'static Arc<dyn ComputeHost>> {
    if FAILED.lock().unwrap_or_else(|e| e.into_inner()).is_some() {
        return None;
    }
    HOST.get_or_init(|| OPEN.get().map_or(Err("no compute host".into()), |open| open())).as_ref().ok()
}

/// Mark the device unusable for this run: a kernel calls it when a job fails, so the next frame
/// takes the kernel's no-device path and [`unavailable`] says why.
pub fn fail(reason: String) {
    *FAILED.lock().unwrap_or_else(|e| e.into_inner()) = Some(reason);
}

/// [`unavailable`] for a caller that must not wait (an interface drawing a frame): before the device
/// is opened it answers `None` and opens it on a thread of its own. Opening a device takes from a
/// fraction of a second to seconds, and a thread already opening it holds the rest at the
/// `OnceLock` (ui-never-waits).
pub fn unavailable_now() -> Option<String> {
    static OPENING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    if let Some(r) = FAILED.lock().unwrap_or_else(|e| e.into_inner()).clone() {
        return Some(r);
    }
    match HOST.get() {
        Some(h) => h.as_ref().err().cloned(),
        None => {
            if !OPENING.swap(true, std::sync::atomic::Ordering::AcqRel) {
                let _ = std::thread::Builder::new().name("compute-open".into()).spawn(|| {
            // rest-is-said D1: it works for its life
            let _me = kt_time::rest::Actor::new("compute-open");
            // deadline-thread-priority D6: no deadline, so it loses to the render under contention
            let _ = kt_time::prio::ask(kt_time::prio::Want::Background);
                    let _ = host();
                });
            }
            None
        }
    }
}

/// Why no kernel can compute, or `None` while the device works.
pub fn unavailable() -> Option<String> {
    if let Some(r) = FAILED.lock().unwrap_or_else(|e| e.into_inner()).clone() {
        return Some(r);
    }
    host().is_none().then(|| HOST.get().and_then(|h| h.as_ref().err().cloned()).unwrap_or_default())
}

/// Open the device and prepare `shaders` on a thread of its own (`compute-warm`), when a host is
/// installed (pipeline-prewarm D6). Returns at once; a shader asked before is skipped, so a project
/// whose shaders did not change asks nothing. A failure is left for the job that needs the shader
/// to report.
pub fn prewarm(shaders: Vec<Shader>) {
    static ASKED: Mutex<Vec<Shader>> = Mutex::new(Vec::new());
    if OPEN.get().is_none() || FAILED.lock().unwrap_or_else(|e| e.into_inner()).is_some() {
        return;
    }
    let new: Vec<Shader> = {
        let mut asked = ASKED.lock().unwrap_or_else(|e| e.into_inner());
        let new: Vec<Shader> = shaders.into_iter().filter(|s| !asked.contains(s)).collect();
        for s in &new {
            if !asked.contains(s) {
                asked.push(s.clone());
            }
        }
        new
    };
    if new.is_empty() {
        return;
    }
    let _ = std::thread::Builder::new().name("compute-warm".into()).spawn(move || {
            // rest-is-said D1: it works for its life
            let _me = kt_time::rest::Actor::new("compute-warm");
            // deadline-thread-priority D6: no deadline, so it loses to the render under contention
            let _ = kt_time::prio::ask(kt_time::prio::Want::Background);
        if let Some(h) = host() {
            for s in &new {
                let _ = h.prepare(s);
            }
        }
    });
}
