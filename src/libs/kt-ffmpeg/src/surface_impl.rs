// An encoder's own surfaces handed out to be drawn into (export-into-surface D2). INCLUDED into each
// version module after muxer_impl.rs.

const AVERROR_ENOMEM: c_int = -12;

/// Surfaces made above an uploading encoder's: what may be drawn ahead of it.
pub const DRAWN_AHEAD: usize = 8;
/// Surfaces never handed out: a frame that finds none goes by upload, and an upload needs one too.
const FOR_UPLOAD: usize = 2;

fn map_api() -> Result<&'static MapApi, String> {
    match MAP.get() {
        Some(Ok(m)) => Ok(m),
        Some(Err(m)) => Err(format!("{m} is missing")),
        None => Err("the map table is not loaded".into()),
    }
}

/// The surfaces of a muxer's frames context, with a reference of their own to it.
pub struct SurfacePool {
    api: &'static Api,
    hw: &'static HwApi,
    map: &'static MapApi,
    frames: *mut ffi::AVBufferRef,
    /// A reference of each surface handed out until the encoder gave its own back.
    out: std::sync::Mutex<Vec<*mut ffi::AVBufferRef>>,
    made: usize,
    width: u32,
    height: u32,
    pub node: String,
    /// The encoder and its settings, as the trial of another process opens them.
    encoder: Vec<String>,
    /// The acquire that fails (the seam's), and how many there were.
    fails: Option<usize>,
    asked: std::sync::atomic::AtomicUsize,
}

// SAFETY: FFmpeg's buffers and their pool are reference counted and thread-safe; the references of `out`
// are touched under its lock
unsafe impl Send for SurfacePool {}
unsafe impl Sync for SurfacePool {}

/// A surface of the pool.
pub struct Surface {
    api: &'static Api,
    frame: *mut ffi::AVFrame,
}

// SAFETY: a frame of its own, used by one thread at a time
unsafe impl Send for Surface {}

impl Surface {
    pub fn id(&self) -> u64 {
        unsafe { (*self.frame).data[3] as usize as u64 }
    }
}

impl Drop for Surface {
    fn drop(&mut self) {
        unsafe { (self.api.av_frame_free)(&mut self.frame) };
    }
}

impl SurfacePool {
    pub fn acquire(&self) -> Result<Option<Surface>, FfError> {
        let mut out = self.out.lock().unwrap_or_else(|e| e.into_inner());
        // what the encoder let go of goes back to the pool: ours is the last reference
        out.retain_mut(|b| unsafe {
            let held = (self.map.av_buffer_get_ref_count)(*b) > 1;
            if !held {
                (self.hw.av_buffer_unref)(b);
            }
            held
        });
        if out.len() + FOR_UPLOAD >= self.made {
            return Ok(None);
        }
        let asked = self.asked.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1;
        if self.fails == Some(asked) {
            return Err(FfError::Av("a surface refused by the seam".into()));
        }
        unsafe {
            let mut f = (self.api.av_frame_alloc)();
            if f.is_null() {
                return Err(FfError::Av("no memory for a surface's frame".into()));
            }
            let r = (self.hw.av_hwframe_get_buffer)(self.frames, f, 0);
            if r == AVERROR_ENOMEM {
                (self.api.av_frame_free)(&mut f);
                return Ok(None);
            }
            if r < 0 {
                (self.api.av_frame_free)(&mut f);
                return Err(averr(self.api, "getting a VAAPI surface", r));
            }
            let ours = (self.hw.av_buffer_ref)((*f).buf[0]);
            if ours.is_null() {
                (self.api.av_frame_free)(&mut f);
                return Err(FfError::Av("no memory for a surface's reference".into()));
            }
            out.push(ours);
            Ok(Some(Surface { api: self.api, frame: f }))
        }
    }

    /// Nothing more is handed out: what the encoder lets go of returns to the pool by itself, where an upload
    /// takes its surface from too.
    pub fn forget(&self) {
        for mut b in std::mem::take(&mut *self.out.lock().unwrap_or_else(|e| e.into_inner())) {
            unsafe { (self.hw.av_buffer_unref)(&mut b) };
        }
    }

    pub fn describe(&self, s: &Surface) -> Result<crate::surface::DmaBuf, String> {
        unsafe {
            let mut m = (self.api.av_frame_alloc)();
            if m.is_null() {
                return Err("no memory for the surface's description".into());
            }
            (*m).format = ffi::AV_PIX_FMT_DRM_PRIME;
            let r = (self.map.av_hwframe_map)(m, s.frame, (ffi::AV_HWFRAME_MAP_WRITE | ffi::AV_HWFRAME_MAP_DIRECT) as c_int);
            if r < 0 {
                (self.api.av_frame_free)(&mut m);
                return Err(format!("the driver exports no surface (code {r})"));
            }
            let d = &*((*m).data[0] as *const ffi::AVDRMFrameDescriptor);
            let n = |v: c_int| v.clamp(0, 4) as usize;
            let drm = crate::surface::DrmFrame {
                objects: d.objects[..n(d.nb_objects)]
                    .iter()
                    .map(|o| crate::surface::DrmObject { fd: o.fd, modifier: o.format_modifier })
                    .collect(),
                layers: d.layers[..n(d.nb_layers)]
                    .iter()
                    .map(|l| crate::surface::DrmLayer {
                        format: l.format,
                        planes: l.planes[..n(l.nb_planes)]
                            .iter()
                            .map(|p| crate::surface::DrmPlane { object: p.object_index, offset: p.offset as i64, pitch: p.pitch as i64 })
                            .collect(),
                    })
                    .collect(),
            };
            let got = self.own(&drm, s.id());
            // mapped, it would stay out of the pool for ever
            (self.api.av_frame_free)(&mut m);
            got
        }
    }

    #[cfg(unix)]
    fn own(&self, d: &crate::surface::DrmFrame, id: u64) -> Result<crate::surface::DmaBuf, String> {
        use std::os::fd::BorrowedFd;
        let (modifier, planes) = crate::surface::read(d, self.width, self.height)?;
        let objects = d
            .objects
            .iter()
            // SAFETY: the mapped frame holds the descriptor open while it is copied
            .map(|o| unsafe { BorrowedFd::borrow_raw(o.fd) }.try_clone_to_owned().map_err(|e| format!("the surface's memory: {e}")))
            .collect::<Result<Vec<_>, _>>()?;
        Ok(crate::surface::DmaBuf { id, w: self.width, h: self.height, objects, modifier, planes })
    }

    #[cfg(not(unix))]
    fn own(&self, d: &crate::surface::DrmFrame, id: u64) -> Result<crate::surface::DmaBuf, String> {
        let (modifier, planes) = crate::surface::read(d, self.width, self.height)?;
        Ok(crate::surface::DmaBuf { id, w: self.width, h: self.height, modifier, planes })
    }

    pub fn read_back(&self, s: &Surface) -> Result<Vec<u8>, FfError> {
        unsafe {
            let mut f = (self.api.av_frame_alloc)();
            (*f).format = ffi::AV_PIX_FMT_NV12;
            let r = (self.hw.av_hwframe_transfer_data)(f, s.frame, 0);
            if r < 0 {
                (self.api.av_frame_free)(&mut f);
                return Err(averr(self.api, "reading the surface back", r));
            }
            let (w, h) = (self.width as usize, self.height as usize);
            let mut out = Vec::with_capacity(w * h * 3 / 2);
            for (plane, rows, row) in [(0, h, w), (1, h.div_ceil(2), w.div_ceil(2) * 2)] {
                for y in 0..rows {
                    let at = (*f).data[plane].offset(y as isize * (*f).linesize[plane] as isize);
                    out.extend_from_slice(core::slice::from_raw_parts(at, row));
                }
            }
            (self.api.av_frame_free)(&mut f);
            Ok(out)
        }
    }

    pub fn trial(&self, card: &str) -> crate::hw_trial::Verdict {
        crate::hw_trial::ask_surface(card, &self.encoder)
    }

    pub fn size(&self) -> (u32, u32) {
        (self.width, self.height)
    }

    pub fn bytes(&self) -> (usize, u64) {
        unsafe {
            let fc = (*self.frames).data as *const ffi::AVHWFramesContext;
            let one = (*fc).width as u64 * (*fc).height as u64 * 3 / 2;
            (self.made, one * self.made as u64)
        }
    }
}

impl Drop for SurfacePool {
    fn drop(&mut self) {
        for b in self.out.get_mut().unwrap_or_else(|e| e.into_inner()) {
            unsafe { (self.hw.av_buffer_unref)(b) };
        }
        unsafe { (self.hw.av_buffer_unref)(&mut self.frames) };
    }
}

impl Muxer {
    pub fn surfaces(&self) -> Result<SurfacePool, String> {
        let Some(hw) = self.hw else { return Err(String::new()) };
        if !crate::surfaces_wanted() {
            return Err("switched off".into());
        }
        if self.input_pix != crate::encoders::PixFmt::Nv12 {
            return Err(format!("the encoder takes {}", self.input_pix.name()));
        }
        let map = map_api()?;
        unsafe {
            let fc = (*self.hw_frames).data as *const ffi::AVHWFramesContext;
            Ok(SurfacePool {
                api: self.api,
                hw,
                map,
                frames: (hw.av_buffer_ref)(self.hw_frames),
                out: Default::default(),
                made: (*fc).initial_pool_size.max(0) as usize,
                width: self.width as u32,
                height: self.height as u32,
                node: self.report.device.clone().unwrap_or_default(),
                encoder: self.trial_args.clone(),
                fails: crate::hw_seam::get().surface_fails,
                asked: Default::default(),
            })
        }
    }

    pub fn write_surface(&mut self, s: Surface) -> Result<(), FfError> {
        unsafe { (*s.frame).pts = self.video_pts };
        self.video_pts += self.frame_ticks;
        self.encode(s.frame, true)
    }
}
