//! The model's value-axis curve (color-curves D3): the ONE text of the monotone cubic lives in
//! `kt_plugin_api::curve` — a kernel builds its table from these points and the plugin families
//! see nothing of the model — and the model re-exports it under this name, its home by the design.

pub use kt_plugin_api::curve::{curve_at, normalize, thin_to, CurveShape};
