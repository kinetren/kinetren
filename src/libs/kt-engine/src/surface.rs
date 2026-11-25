//! An encoder's own surface as the composite's target (export-into-surface): what kt-engine says of one
//! between the muxer that owns it and the executor that draws into it.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use crate::video_plan::VideoGpuExec;
use crate::yuv::YuvLayout;

/// A surface as an executor took it (its own type behind it).
pub type Imported = Arc<dyn std::any::Any + Send + Sync>;

/// A plane of a surface in its memory.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DmaPlane {
    /// The index of the memory object it lies in.
    pub object: usize,
    pub offset: u64,
    pub pitch: u64,
}

/// An NV12 surface exported by its driver: luma and chroma, each a layer of one plane.
#[derive(Debug)]
pub struct DmaBuf {
    /// The encoder's number of the surface: the pool hands the same ones out again.
    pub id: u64,
    pub w: u32,
    pub h: u32,
    /// The memory objects; the holder's own file descriptors.
    #[cfg(unix)]
    pub objects: Vec<std::os::fd::OwnedFd>,
    pub modifier: u64,
    pub planes: [DmaPlane; 2],
}

/// A surface of the pool: held by whoever draws into it until the encoder takes it.
pub struct Held {
    pub id: u64,
    pub inner: Box<dyn std::any::Any + Send>,
}

/// The surfaces of a muxer's device encoder.
pub trait Surfaces: Send + Sync {
    /// The picture's size.
    fn size(&self) -> (u32, u32);
    /// The surfaces' number and the bytes of all of them.
    fn bytes(&self) -> (usize, u64);
    /// The render node the encoder's device opened.
    fn node(&self) -> String;
    /// A free one; `None` — the encoder holds all it may.
    fn acquire(&self) -> Result<Option<Held>, String>;
    /// What the driver exports of it.
    fn describe(&self, s: &Held) -> Result<DmaBuf, String>;
    /// What it holds, read by the driver: packed NV12 of the picture.
    fn read_back(&self, s: &Held) -> Result<Vec<u8>, String>;
    /// The same import, drawing and proof in a throwaway process, composing on `card`
    /// (export-into-surface D6); `Ok` where this process hosts none.
    fn trial(&self, _card: &str) -> Result<(), String> {
        Ok(())
    }
}

impl Surfaces for kt_media::muxer::SurfacePool {
    fn size(&self) -> (u32, u32) {
        kt_media::muxer::SurfacePool::size(self)
    }
    fn bytes(&self) -> (usize, u64) {
        kt_media::muxer::SurfacePool::bytes(self)
    }
    fn node(&self) -> String {
        kt_media::muxer::SurfacePool::node(self).to_string()
    }
    fn acquire(&self) -> Result<Option<Held>, String> {
        let s = kt_media::muxer::SurfacePool::acquire(self).map_err(|e| e.to_string())?;
        Ok(s.map(|s| Held { id: s.id(), inner: Box::new(s) }))
    }
    fn describe(&self, s: &Held) -> Result<DmaBuf, String> {
        let d = kt_media::muxer::SurfacePool::describe(self, of(s)?)?;
        let plane = |p: kt_media::muxer::Plane| DmaPlane { object: p.object, offset: p.offset, pitch: p.pitch };
        Ok(DmaBuf {
            id: d.id,
            w: d.w,
            h: d.h,
            #[cfg(unix)]
            objects: d.objects,
            modifier: d.modifier,
            planes: d.planes.map(plane),
        })
    }
    fn read_back(&self, s: &Held) -> Result<Vec<u8>, String> {
        kt_media::muxer::SurfacePool::read_back(self, of(s)?).map_err(|e| e.to_string())
    }
    fn trial(&self, card: &str) -> Result<(), String> {
        match kt_media::muxer::SurfacePool::trial(self, card) {
            kt_media::muxer::hw_trial::Verdict::Refused(why) => Err(why),
            _ => Ok(()),
        }
    }
}

fn of(s: &Held) -> Result<&kt_media::muxer::Surface, String> {
    s.inner.downcast_ref().ok_or_else(|| "another pool's surface".into())
}

/// The two pictures of the proof: a ramp, then its complement — what is left in a surface of the first
/// cannot pass for the second.
fn picture(w: u32, h: u32, second: bool) -> Vec<u8> {
    let mut out = Vec::with_capacity((w * h * 4) as usize);
    for y in 0..h {
        for x in 0..w {
            let p = [x + y, 2 * x + 3 * y, 5 * x + 7 * y].map(|v| (v & 255) as u8);
            out.extend(p.map(|v| if second { 255 - v } else { v }));
            out.push(255);
        }
    }
    out
}

/// Does what this device draws into the pool's surface reach the memory its driver reads
/// (export-into-surface D6)? The surface is imported, drawn twice and read back by the driver; the
/// import is kept for the frames to come. `Err` — in words.
pub fn prove(exec: &dyn VideoGpuExec, pool: &dyn Surfaces, layout: &YuvLayout) -> Result<(u64, Imported), String> {
    let (w, h) = pool.size();
    let held = pool.acquire()?.ok_or("the encoder gives no surface")?;
    let surface = exec.import_surface(&pool.describe(&held)?)?;
    for second in [false, true] {
        let rgba = picture(w, h, second);
        exec.draw_surface(&rgba, layout, &surface).map_err(|e| format!("the surface is not drawn into: {e:?}"))?;
        let mut want = Vec::new();
        crate::yuv::convert(layout, &rgba, w, h, &mut want);
        let got = pool.read_back(&held)?;
        let wrong = want.iter().zip(&got).filter(|(a, b)| a != b).count() + want.len().abs_diff(got.len());
        if wrong > 0 {
            return Err(format!("the surface read back differs ({wrong} samples)"));
        }
    }
    Ok((held.id, surface))
}

/// An encoder's surfaces as the composing device draws into them, for the muxer's life.
pub struct Way {
    /// The imports go before the pool: the memory belongs to its frames.
    imported: Mutex<HashMap<u64, Imported>>,
    pool: Box<dyn Surfaces>,
    _account: kt_time::mem::Account,
}

impl Way {
    /// The conditions of export-into-surface D5 past the silent ones, in their order; the trial stands
    /// before the first look of this process at what the driver exports.
    pub fn open(exec: &dyn VideoGpuExec, pool: Box<dyn Surfaces>, layout: &YuvLayout, trial: bool) -> Result<Way, String> {
        let card = exec.surface_card(&pool.node())?;
        if trial {
            pool.trial(&card)?;
        }
        let first = prove(exec, &*pool, layout)?;
        let account = kt_time::mem::open(kt_time::mem::Tenant::Surfaces, 0);
        account.set(pool.bytes().1);
        Ok(Way { imported: Mutex::new(HashMap::from([first])), pool, _account: account })
    }

    /// A free surface; `None` — the encoder holds all it may.
    pub fn acquire(&self) -> Result<Option<Held>, String> {
        self.pool.acquire()
    }

    /// The held surface as the device's target, imported the first time it is seen.
    pub fn target(&self, exec: &dyn VideoGpuExec, held: &Held) -> Result<Imported, String> {
        let mut map = self.imported.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(i) = map.get(&held.id) {
            return Ok(i.clone());
        }
        let i = exec.import_surface(&self.pool.describe(held)?)?;
        map.insert(held.id, i.clone());
        Ok(i)
    }
}

/// Open a muxer, with its encoder's surfaces as a target of the composing devices where the conditions of
/// export-into-surface D5 hold. `Err` of the second — why not, empty where there is nothing to say (no
/// device encoder); `trial` — meet the driver in a throwaway process first.
pub(crate) fn open_muxer<E>(
    engines: &[&Arc<dyn VideoGpuExec>],
    trial: impl FnOnce(&str) -> bool,
    open: impl FnOnce() -> Result<kt_media::muxer::Muxer, E>,
) -> (Result<kt_media::muxer::Muxer, E>, Result<Way, String>) {
    let refused = match engines {
        [one] => one.takes_surfaces().err(),
        _ => Some("composed on the processor".to_string()),
    };
    let opened = |refused: Option<String>| {
        let muxer = open();
        let way = match &muxer {
            Ok(m) => match (m.surfaces(), refused) {
                (Err(why), _) if why.is_empty() => Err(why),
                (_, Some(why)) | (Err(why), None) => Err(why),
                (Ok(pool), None) => {
                    let trial = trial(pool.node());
                    Way::open(&**engines[0], Box::new(pool), &crate::export_pipeline::mux_layout(m), trial)
                }
            },
            Err(_) => Err(String::new()),
        };
        (muxer, way)
    };
    match refused {
        Some(why) => opened(Some(why)),
        None => kt_media::muxer::with_surfaces(|| opened(None)),
    }
}

/// An export's frames by its encoder's surfaces (export-into-surface D4, D7): the way until it fails, and
/// what went which way.
pub(crate) struct Run {
    way: Way,
    stopped: Mutex<Option<String>>,
    by_surface: AtomicU64,
    waits: AtomicU64,
}

impl Run {
    pub fn new(way: Way) -> Run {
        Run { way, stopped: Mutex::new(None), by_surface: AtomicU64::new(0), waits: AtomicU64::new(0) }
    }

    /// The way; `None` once it failed.
    pub fn way(&self) -> Option<&Way> {
        self.stopped.lock().unwrap().is_none().then_some(&self.way)
    }

    /// From frame `i` on the frames go by upload.
    pub fn stop(&self, i: u64, why: String) {
        self.stopped.lock().unwrap().get_or_insert(format!("from frame {}: {why}", i + 1));
    }

    /// A frame the encoder had no surface for (it holds them all until it is given one more).
    pub fn missed(&self) {
        self.waits.fetch_add(1, Ordering::Relaxed);
    }

    pub fn drew(&self) {
        self.by_surface.fetch_add(1, Ordering::Relaxed);
    }

    /// Frames by surface, and why the rest went by upload.
    pub fn summary(&self) -> (u64, String) {
        let stopped = self.stopped.lock().unwrap().clone();
        let missed = self.waits.load(Ordering::Relaxed);
        let kept = (missed > 0).then(|| format!("the encoder kept every surface ({missed})"));
        (self.by_surface.load(Ordering::Relaxed), stopped.or(kept).unwrap_or_default())
    }
}

/// Compose a frame again into the surface it was drawn into: its whole picture, or the last one the
/// executor could give.
pub(crate) fn draw_again(
    exec: &dyn VideoGpuExec,
    plan: &crate::video_plan::FramePlan<'_>,
    layout: &YuvLayout,
    target: &Imported,
) -> Result<bool, crate::video_plan::GpuExecError> {
    let mut rgba = Vec::new();
    let complete = exec.execute_once(plan, &mut rgba)?;
    rgba.resize(plan.out_w as usize * plan.out_h as usize * 4, 0);
    exec.draw_surface(&rgba, layout, target)?;
    Ok(complete)
}
