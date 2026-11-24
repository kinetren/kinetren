//! An encoder's own surface as the composite's target (export-into-surface): what kt-engine says of one
//! between the muxer that owns it and the executor that draws into it.

use std::sync::Arc;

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
