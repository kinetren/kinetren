//! An encoder's own surface as the composite's target (export-into-surface): what kt-engine says of one
//! between the muxer that owns it and the executor that draws into it.

use std::collections::{BTreeMap, HashMap};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use crate::video_plan::VideoGpuExec;
use crate::yuv::YuvLayout;

pub use kt_media::surface::{DmaBuf, DmaPlane, Held, Surfaces};

/// A surface as an executor took it (its own type behind it).
pub type Imported = Arc<dyn std::any::Any + Send + Sync>;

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
fn prove(exec: &dyn VideoGpuExec, pool: &dyn Surfaces, layout: &YuvLayout) -> Result<(u64, Known), String> {
    let held = pool.acquire()?.ok_or("the encoder gives no surface")?;
    let d = pool.describe(&held)?;
    let target = exec.import_surface(&d)?;
    for second in [false, true] {
        drawn_and_read(exec, pool, layout, &held, &target, second)?;
    }
    // the encoder has not had it
    Ok((held.id, Known { target, at: place(&d), given: 0 }))
}

/// A test picture drawn into a surface, and what the driver reads of it compared with the conversion's reference.
fn drawn_and_read(
    exec: &dyn VideoGpuExec,
    pool: &dyn Surfaces,
    layout: &YuvLayout,
    held: &Held,
    target: &Imported,
    second: bool,
) -> Result<(), String> {
    let (w, h) = pool.size();
    let rgba = picture(w, h, second);
    exec.draw_surface(&rgba, layout, target).map_err(|e| format!("the surface is not drawn into: {e:?}"))?;
    reads(pool, layout, held, &rgba)
}

fn reads(pool: &dyn Surfaces, layout: &YuvLayout, held: &Held, rgba: &[u8]) -> Result<(), String> {
    let (w, h) = pool.size();
    let mut want = Vec::new();
    crate::yuv::convert(layout, rgba, w, h, &mut want);
    let got = pool.read_back(held)?;
    let wrong = want.iter().zip(&got).filter(|(a, b)| a != b).count() + want.len().abs_diff(got.len());
    match wrong {
        0 => Ok(()),
        n => Err(format!("the surface read back differs ({n} samples)")),
    }
}

/// Frames the trial encodes: past what an encoder holds before its first output (its asynchronous depth, its
/// B-frames), so the first surface is back with us.
const TRIAL_FRAMES: usize = 6;

/// The trial of a throwaway process (D6): what the export does, whole. Surfaces are imported, drawn into, read
/// back and ENCODED, one after another; then each is looked at again: the same memory, still what was
/// drawn. The encode of an exported surface is the driver's call like the export itself, and a driver may
/// move a surface when it first encodes it.
pub fn trial(
    exec: &dyn VideoGpuExec,
    pool: &dyn Surfaces,
    layout: &YuvLayout,
    encode: &mut dyn FnMut(Held) -> Result<(), String>,
    finish: &mut dyn FnMut() -> Result<(), String>,
) -> Result<(), String> {
    let mut known: HashMap<u64, (Imported, Place, bool)> = HashMap::new();
    for i in 0..TRIAL_FRAMES {
        let Some(held) = pool.acquire()? else { break };
        let d = pool.describe(&held)?;
        let second = i % 2 == 1;
        let target = match known.get(&held.id) {
            Some((_, at, _)) if *at != place(&d) => return Err(MOVED.into()),
            Some((t, ..)) => t.clone(),
            None => exec.import_surface(&d)?,
        };
        drawn_and_read(exec, pool, layout, &held, &target, second)?;
        known.insert(held.id, (target, place(&d), second));
        encode(held)?;
    }
    finish()?;
    // what the encoder had is ours again: every surface it was given
    let (w, h) = pool.size();
    let mut left = known.len();
    let mut back = Vec::new();
    while left > 0 {
        let Some(held) = pool.acquire()? else { return Err("the encoder gives no surface back".into()) };
        if let Some((_, at, second)) = known.get(&held.id) {
            if place(&pool.describe(&held)?) != *at {
                return Err(MOVED.into());
            }
            reads(pool, layout, &held, &picture(w, h, *second))?;
            left -= 1;
        }
        back.push(held);
    }
    Ok(())
}

/// An imported surface and where its memory was said to lie.
struct Known {
    target: Imported,
    at: Place,
    /// How often it was drawn into for the encoder, up to 2: looked at again before its second time.
    given: u8,
}

/// Where a surface's memory lies: the objects (by what they are, not by a descriptor's number), the planes, the
/// layout.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Place(Vec<(u64, u64)>, [DmaPlane; 2], u64);

fn place(d: &DmaBuf) -> Place {
    #[cfg(unix)]
    let objects = {
        use std::os::unix::fs::MetadataExt;
        let of = |o: &std::os::fd::OwnedFd| std::fs::File::from(o.try_clone()?).metadata();
        d.objects.iter().map(|o| of(o).map_or((0, 0), |m| (m.dev(), m.ino()))).collect()
    };
    #[cfg(not(unix))]
    let objects = Vec::new();
    Place(objects, d.planes, d.modifier)
}

/// A driver may give a surface another memory when it first encodes it (its encoder wants another layout): what
/// is drawn into the former is never seen.
const MOVED: &str = "the driver moves a surface when it encodes";

/// An encoder's surfaces as the composing device draws into them, for the muxer's life.
pub struct Way {
    /// The imports go before the pool: the memory belongs to its frames.
    imported: Mutex<HashMap<u64, Known>>,
    pool: Box<dyn Surfaces>,
    _account: kt_time::mem::Account,
}

/// Whether this process may use the surfaces of an encoder on a node (by its node) with a card.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Ask {
    /// A render asks again every time: no cached verdict.
    Again,
    /// The disk prerender opens an encoder every ten seconds of film: it takes the verdict that stands in
    /// this process (export-into-surface D8).
    Once,
}

/// The verdicts of this process.
static VERDICTS: Mutex<BTreeMap<VerdictKey, Result<(), String>>> = Mutex::new(BTreeMap::new());
/// The card, the encoder's node, the picture's size (another size is another pitch, maybe another layout).
type VerdictKey = (String, String, (u32, u32));
/// Throwaway processes asked for, and proofs run (tests).
pub static TRIALS: AtomicU64 = AtomicU64::new(0);
pub static PROOFS: AtomicU64 = AtomicU64::new(0);

impl Way {
    /// The conditions of export-into-surface D5 past the silent ones, in their order; the trial stands
    /// before the first look of this process at what the driver exports.
    pub(crate) fn open(exec: &dyn VideoGpuExec, pool: Box<dyn Surfaces>, layout: &YuvLayout, ask: Ask) -> Result<Way, String> {
        let node = pool.node();
        let card = exec.surface_card(&node)?;
        let key = (card, node, pool.size());
        let stands = VERDICTS.lock().unwrap().get(&key).cloned().filter(|_| ask == Ask::Once);
        let first = match stands {
            Some(v) => v.map(|()| None),
            None => {
                TRIALS.fetch_add(1, Ordering::Relaxed);
                let v = pool.trial(&key.0).and_then(|()| {
                    PROOFS.fetch_add(1, Ordering::Relaxed);
                    prove(exec, &*pool, layout)
                });
                // a driver that did not answer in time on a busy machine is asked again the next time
                if !matches!(&v, Err(why) if why.starts_with(kt_media::muxer::hw_trial::NO_ANSWER)) {
                    VERDICTS.lock().unwrap().insert(key, v.as_ref().map(|_| ()).map_err(String::clone));
                }
                v.map(Some)
            }
        }?;
        let account = kt_time::mem::open(kt_time::mem::Tenant::Surfaces, 0);
        account.set(pool.bytes().1);
        Ok(Way { imported: Mutex::new(first.into_iter().collect()), pool, _account: account })
    }

    /// The picture's size.
    pub(crate) fn size(&self) -> (u32, u32) {
        self.pool.size()
    }

    /// A free surface; `None` — the encoder holds all it may.
    pub fn acquire(&self) -> Result<Option<Held>, String> {
        self.pool.acquire()
    }

    /// The held surface as the device's target, imported the first time it is seen.
    pub fn target(&self, exec: &dyn VideoGpuExec, held: &Held) -> Result<Imported, String> {
        let mut map = self.imported.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(k) = map.get_mut(&held.id) {
            // the encoder had it once
            if k.given == 1 && place(&self.pool.describe(held)?) != k.at {
                return Err(MOVED.into());
            }
            k.given = (k.given + 1).min(2);
            return Ok(k.target.clone());
        }
        let d = self.pool.describe(held)?;
        let target = exec.import_surface(&d)?;
        map.insert(held.id, Known { target: target.clone(), at: place(&d), given: 1 });
        Ok(target)
    }
}

/// What takes an encoder's surfaces back drawn.
pub(crate) trait Opened {
    fn surfaces(&self) -> Result<Box<dyn Surfaces>, String>;
    fn layout(&self) -> Option<YuvLayout>;
}

impl Opened for kt_media::muxer::Muxer {
    fn surfaces(&self) -> Result<Box<dyn Surfaces>, String> {
        Ok(Box::new(kt_media::muxer::Muxer::surfaces(self)?))
    }
    fn layout(&self) -> Option<YuvLayout> {
        Some(crate::export_pipeline::mux_layout(self))
    }
}

/// Open a writer, with its encoder's surfaces as a target of the composing devices where the conditions of
/// export-into-surface D5 hold. `Err` of the second — why not, empty where there is nothing to say (no
/// device encoder).
pub(crate) fn open<O: Opened, E>(
    engines: &[&Arc<dyn VideoGpuExec>],
    ask: Ask,
    open: impl FnOnce() -> Result<O, E>,
) -> (Result<O, E>, Result<Way, String>) {
    let refused = match engines {
        [] => Some("no composing device".to_string()),
        [one] => one.takes_surfaces().err(),
        many if many.iter().all(|e| e.info().software) => Some("composed on the processor".to_string()),
        many => Some(format!("composed on {} devices", many.len())),
    };
    let opened = |refused: Option<String>| {
        let writer = open();
        let way = match &writer {
            Ok(w) => match (w.surfaces(), refused) {
                (Err(why), _) if why.is_empty() => Err(why),
                (_, Some(why)) | (Err(why), None) => Err(why),
                (Ok(pool), None) => match w.layout().filter(|l| l.pix == crate::yuv::YuvPix::Nv12) {
                    Some(l) => Way::open(&**engines[0], pool, &l, ask),
                    None => Err("the encoder does not take NV12".into()),
                },
            },
            Err(_) => Err(String::new()),
        };
        (writer, way)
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

    /// From frame `i` on the frames go by upload. The pool hands nothing out any more: an upload takes its
    /// surface from the same one, and what the encoder lets go of must return to it.
    pub fn stop(&self, i: u64, why: String) {
        self.stopped.lock().unwrap().get_or_insert(format!("from frame {}: {why}", i + 1));
        self.way.pool.forget();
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

/// A frame was not drawn into a surface: `Ok` — why the way is left for upload. A device refusing one foreign
/// image is told apart from a device that is broken by the same frame's readback, which comes next.
pub(crate) fn refused(e: crate::video_plan::GpuExecError) -> Result<String, crate::video_plan::GpuExecError> {
    use crate::video_plan::GpuExecError::*;
    match e {
        Unsupported(why) => Ok(why.to_string()),
        Validation(why) => Ok(format!("a surface is not drawn into: {why}")),
        e => Err(e),
    }
}

/// Compose a frame again into the surface it was drawn into: its whole picture, or the last one the
/// executor could give; `rgba` keeps that picture (the picture checks read it, picture-check D6).
pub(crate) fn draw_again(
    exec: &dyn VideoGpuExec,
    plan: &crate::video_plan::FramePlan<'_>,
    layout: &YuvLayout,
    target: &Imported,
    rgba: &mut Vec<u8>,
) -> Result<bool, crate::video_plan::GpuExecError> {
    let complete = exec.execute_once(plan, rgba)?;
    rgba.resize(plan.out_w as usize * plan.out_h as usize * 4, 0);
    exec.draw_surface(rgba, layout, target)?;
    Ok(complete)
}
