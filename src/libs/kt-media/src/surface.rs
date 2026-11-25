//! A device encoder's own surfaces (export-into-surface): what a writer hands out to be drawn into and takes
//! back drawn. The engine knows only the trait; the muxer's pool implements it.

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
    /// Nothing more is handed out: what the encoder holds returns to the pool by itself.
    fn forget(&self) {}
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

#[cfg(feature = "ffmpeg")]
impl Surfaces for kt_ffmpeg::SurfacePool {
    fn size(&self) -> (u32, u32) {
        kt_ffmpeg::SurfacePool::size(self)
    }
    fn bytes(&self) -> (usize, u64) {
        kt_ffmpeg::SurfacePool::bytes(self)
    }
    fn node(&self) -> String {
        kt_ffmpeg::SurfacePool::node(self).to_string()
    }
    fn acquire(&self) -> Result<Option<Held>, String> {
        let s = kt_ffmpeg::SurfacePool::acquire(self).map_err(|e| e.to_string())?;
        Ok(s.map(|s| Held { id: s.id(), inner: Box::new(s) }))
    }
    fn forget(&self) {
        kt_ffmpeg::SurfacePool::forget(self);
    }
    fn describe(&self, s: &Held) -> Result<DmaBuf, String> {
        let d = kt_ffmpeg::SurfacePool::describe(self, of(s)?)?;
        let plane = |p: kt_ffmpeg::surface::Plane| DmaPlane { object: p.object, offset: p.offset, pitch: p.pitch };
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
        kt_ffmpeg::SurfacePool::read_back(self, of(s)?).map_err(|e| e.to_string())
    }
    fn trial(&self, card: &str) -> Result<(), String> {
        match kt_ffmpeg::SurfacePool::trial(self, card) {
            kt_ffmpeg::hw_trial::Verdict::Refused(why) => Err(why),
            _ => Ok(()),
        }
    }
}

#[cfg(feature = "ffmpeg")]
fn of(s: &Held) -> Result<&kt_ffmpeg::Surface, String> {
    s.inner.downcast_ref().ok_or_else(|| "another pool's surface".into())
}

/// What a writer takes back: its own pool's surface.
#[cfg(feature = "ffmpeg")]
pub fn drawn(s: Held) -> Result<kt_ffmpeg::Surface, String> {
    s.inner.downcast().map(|s| *s).map_err(|_| "another pool's surface".into())
}
