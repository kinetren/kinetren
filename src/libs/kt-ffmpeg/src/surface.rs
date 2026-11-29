//! What a driver exports of an encoder's surface (export-into-surface D2): a DRM description of its
//! memory, read into the one shape the composing device draws into — luma and chroma, each a layer of one
//! plane. Anything else is a reason in words.

/// `DRM_FORMAT_R8`, `DRM_FORMAT_GR88`.
pub const R8: u32 = u32::from_le_bytes(*b"R8  ");
pub const GR88: u32 = u32::from_le_bytes(*b"GR88");
/// `DRM_FORMAT_MOD_INVALID`: the driver does not say how the memory is laid out.
pub const MOD_INVALID: u64 = 0x00ff_ffff_ffff_ffff;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DrmObject {
    pub fd: i32,
    pub modifier: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DrmPlane {
    pub object: i32,
    pub offset: i64,
    pub pitch: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DrmLayer {
    pub format: u32,
    pub planes: Vec<DrmPlane>,
}

/// `AVDRMFrameDescriptor`, whatever the major.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct DrmFrame {
    pub objects: Vec<DrmObject>,
    pub layers: Vec<DrmLayer>,
}

/// A plane of a surface in its memory.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Plane {
    pub object: usize,
    pub offset: u64,
    pub pitch: u64,
}

/// An NV12 surface as its driver exported it.
#[derive(Debug)]
pub struct DmaBuf {
    pub id: u64,
    pub w: u32,
    pub h: u32,
    #[cfg(unix)]
    pub objects: Vec<std::os::fd::OwnedFd>,
    pub modifier: u64,
    /// Luma, chroma.
    pub planes: [Plane; 2],
}

/// The modifier and the two planes of a `w`×`h` picture, or why it cannot be drawn into.
pub fn read(d: &DrmFrame, w: u32, h: u32) -> Result<(u64, [Plane; 2]), String> {
    let planes: usize = d.layers.iter().map(|l| l.planes.len()).sum();
    if d.layers.len() != 2 || d.layers.iter().any(|l| l.planes.len() != 1) {
        return Err(format!("the driver exports {} layers, {planes} planes", d.layers.len()));
    }
    let name = |f: u32| String::from_utf8_lossy(&f.to_le_bytes()).trim().to_string();
    if [d.layers[0].format, d.layers[1].format] != [R8, GR88] {
        return Err(format!("the driver exports {} and {}", name(d.layers[0].format), name(d.layers[1].format)));
    }
    let mut out = [Plane { object: 0, offset: 0, pitch: 0 }; 2];
    let mut modifier = None;
    for (i, l) in d.layers.iter().enumerate() {
        let p = l.planes[0];
        // a sample of luma a pixel, half as many pairs of chroma
        let row = if i == 0 { w } else { w.div_ceil(2) * 2 } as i64;
        let Some(o) = usize::try_from(p.object).ok().and_then(|k| d.objects.get(k)) else {
            return Err(format!("the driver exports a plane in memory object {} of {}", p.object, d.objects.len()));
        };
        if p.offset < 0 || p.pitch < row || h == 0 {
            return Err(format!("the driver exports a plane at {} with rows of {} bytes", p.offset, p.pitch));
        }
        if o.modifier == MOD_INVALID {
            return Err("the driver exports memory of an unknown layout".into());
        }
        if *modifier.get_or_insert(o.modifier) != o.modifier {
            return Err("the driver exports planes of two layouts".into());
        }
        out[i] = Plane { object: p.object as usize, offset: p.offset as u64, pitch: p.pitch as u64 };
    }
    Ok((modifier.unwrap_or(MOD_INVALID), out))
}
