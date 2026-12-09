mod app_icon;
mod epi_integration;
mod event_loop_context;
pub mod run;

#[cfg(target_os = "macos")]
pub(crate) mod macos;

/// File storage which can be used by native backends.
#[cfg(feature = "persistence")]
pub mod file_storage;

pub(crate) mod winit_integration;

#[cfg(feature = "glow")]
mod glow_integration;

#[cfg(feature = "wgpu_no_default_features")]
pub(crate) mod wgpu_integration;

/// kinetren patch (partial-repaint): the kept target and the partial paint.
#[cfg(feature = "wgpu_no_default_features")]
pub mod partial;
/// kinetren patch (`KINETREN.md`): a floor between asked frames.
pub mod pace;

/// kinetren patch (`KINETREN.md`): the paste key with an empty system clipboard.
pub mod paste_key;
