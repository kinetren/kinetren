//! The timeline model: clips, tracks, editing commands, undo, the
//! project format `.ktproj` (see docs/file-format.md).
//!
//! This crate is the single description of a clip in the system: the engine (kt-engine)
//! consumes these types directly, without intermediate retellings
//! (in the old C++ a clip was re-described by 4 structures on the way into the engine).
//!
//! The implementation — stage M1.

pub mod autoplan;
pub mod chapters;
pub mod curve;
pub mod demo;
pub mod formula;
pub mod fx_graph;
pub mod fx_strip;
pub mod genmedia;
pub mod links;
pub mod lint;
pub mod loudness;
pub mod mask;
pub mod mask_carry;
pub mod model;
pub mod multicam;
pub mod plugin_slot;
pub mod ops;
pub mod placement;
pub mod project;
pub mod project_file;
pub mod published;
pub mod ripple;
pub mod roles;
pub mod stretch;
pub mod shared;
pub mod sources;
pub mod slot_addr;
pub mod tracker;
pub mod tracker_apply;
pub mod warp;

pub use autoplan::*;
pub use fx_graph::{FxIn, Matte, MatteFrom, MergeMode, More, SlotInputs};
pub use formula::{Formula, FormulaError, FormulaErrorKind};
pub use genmedia::*;
pub use loudness::*;
pub use mask::*;
pub use links::{
    Canvas, LinkCtx, LinkPath, LinkSource, NestedOf, derived_at, formula_preview, read_link,
    resolve_derived, stop_value,
};
pub use model::*;
pub use multicam::*;
pub use plugin_slot::{MissingSlot, PluginSlot};
pub use project::*;
pub use stretch::StretchEdge;
pub use ripple::{RipplePlan, RippleRefusal, RippleScope, RippleTracks, close_gaps, moves_row, ripple_plan, rippled_delete, rippled_spans, rippled_region_cut, roll_batch, slide_batch};
pub use published::*;
pub use roles::*;
pub use tracker::*;
pub use warp::*;
