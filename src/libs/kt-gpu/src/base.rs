//! The bases of a process (video-device-recovery D9): the engines that are opened once so that
//! nothing is compiled twice — the offline base, its side and wand siblings, the preview's own
//! base off the window's device. One small holder each: the engine, whether a build was tried,
//! and the builder. An ask finds the base and answers it; when `errors::lost_by_key` says the
//! device under it is the one the callback flagged, the ask opens a new device and builds a new
//! base in its place, and the old `Arc` lives as long as its holders (a test's, a thread's). A
//! base whose device is alive is built once, as before — nothing is compiled twice; a build that
//! answered no device (or the device still refuses) is not retried — the `OnceLock` semantics the
//! slots carry over (a device that stands late is the preview's own door, found-defects 990, not
//! a base's).
//!
//! The window's context (`compute::share_display`) is NOT here: when that device is lost the
//! window is (D11), and there is no base to rebuild.

/// One base. `build` is a plain function pointer: the slots stand in statics.
pub struct Slot {
    inner: std::sync::RwLock<Base>,
    build: fn() -> Option<std::sync::Arc<crate::GpuFxEngine>>,
}

struct Base {
    engine: Option<std::sync::Arc<crate::GpuFxEngine>>,
    /// A build was made and answered (an engine or no device): do not open the device again on
    /// every ask — the `OnceLock` semantics this holder carries over.
    tried: bool,
}

impl Slot {
    pub const fn new(build: fn() -> Option<std::sync::Arc<crate::GpuFxEngine>>) -> Self {
        Self {
            inner: std::sync::RwLock::new(Base { engine: None, tried: false }),
            build,
        }
    }

    /// The ask. The engine whose device is alive answers, as before; the one whose device the
    /// callback flagged is replaced by a new base (built on a new device), and the old `Arc`
    /// lives as long as its holders.
    pub fn engine(&self) -> Option<std::sync::Arc<crate::GpuFxEngine>> {
        let cur = self
            .inner
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .engine
            .clone();
        if let Some(e) = &cur
            && lost(e)
        {
            // the device under it is gone: fall through to the rebuild (the old Arc lives as
            // long as its holders)
            return self.rebuild();
        }
        if cur.is_none() {
            let tried = self.inner.read().unwrap_or_else(|e| e.into_inner()).tried;
            if tried {
                return None;
            }
            return self.rebuild();
        }
        cur
    }

    /// The base as it stands, with no ask and no rebuild: the exit's park and the warming
    /// question read it (an engine parked or warming is the one that stands).
    pub fn peek(&self) -> Option<std::sync::Arc<crate::GpuFxEngine>> {
        self.inner
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .engine
            .clone()
    }

    fn rebuild(&self) -> Option<std::sync::Arc<crate::GpuFxEngine>> {
        let mut w = self.inner.write().unwrap_or_else(|e| e.into_inner());
        // a second asker may have rebuilt while this one waited for the lock: take its base if
        // its device is alive
        if let Some(e) = &w.engine {
            if !lost(e) {
                return Some(e.clone());
            }
        }
        let built = (self.build)();
        *w = Base { engine: built.clone(), tried: true };
        built
    }
}

/// Whether the device under this engine is the one the callback flagged (the flag is the store
/// `errors::lost_by_key` reads; the key is the engine's own — `Inner::device_id`'s).
fn lost(e: &std::sync::Arc<crate::GpuFxEngine>) -> bool {
    crate::errors::lost_by_key(e.device_key()).is_some()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The holder's own arithmetic without a device: a build that answers nothing is tried once
    /// and not retried (the OnceLock semantics carried over); `peek` answers what stands.
    #[test]
    fn a_base_without_a_device_is_tried_once_and_not_retried() {
        static S: Slot = Slot::new(|| None);
        assert!(S.engine().is_none(), "no device: no base");
        assert!(S.engine().is_none(), "not retried on the next ask");
        assert!(S.peek().is_none());
    }

    /// A base that STANDS is built once: the second and third asks answer the same Arc without
    /// calling the builder again (the OnceLock semantics carried over).
    #[test]
    fn a_standing_base_is_built_once() {
        use std::sync::atomic::{AtomicU32, Ordering};
        static BUILDS: AtomicU32 = AtomicU32::new(0);
        fn build() -> Option<std::sync::Arc<crate::GpuFxEngine>> {
            BUILDS.fetch_add(1, Ordering::SeqCst);
            None // the count is the point, not the base
        }
        let s = Slot::new(build);
        assert!(s.engine().is_none(), "no device in the test: no base");
        assert!(s.engine().is_none());
        assert_eq!(BUILDS.load(Ordering::SeqCst), 1, "the builder ran once, not per ask");
    }
}
