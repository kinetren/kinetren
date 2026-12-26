//! The point gestures shared by every editor of points (color-curves D6, item 221): the keyframe
//! graph (`automation::draw`) and the curve editor (`curve_editor.rs`) take their grab radius, hit
//! test and press classification from here, so two editors cannot drift apart the way slowed
//! (graph) and pan3d (a table row per parameter) did. Nothing here draws and nothing here knows a
//! curve from a key: the caller owns the points, the mapping to the screen and what a press does.

use eframe::egui;

/// The grab radius of a point, wider than its drawing (rule 1: hit the first time, not the
/// third): one definition for every editor of points. The keyframe graph's `KEY_GRAB_PX` moved
/// here with its value unchanged.
pub const GRAB_PX: f32 = 9.0;

/// The nearest point within the grab zone, by the PRESS point: egui declares a drag past its
/// threshold, and by then the pointer may have left the point's 9 px — the grab must not become
/// a gesture on empty space. Nearest, so a point under another is the one a person aims at.
pub fn hit(
    points: &[[f32; 2]],
    at: egui::Pos2,
    to_screen: impl Fn([f32; 2]) -> egui::Pos2,
) -> Option<usize> {
    let mut best: Option<(usize, f32)> = None;
    for (i, p) in points.iter().enumerate() {
        let d = (to_screen(*p) - at).length();
        if d < GRAB_PX && best.map_or(true, |(_, bd)| d < bd) {
            best = Some((i, d));
        }
    }
    best.map(|(i, _)| i)
}

/// What a press on an editor of points did: it took a point, or it landed on empty space (with
/// the press point in the editor's own coordinates — where a new point goes).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Press {
    Point(usize),
    Empty { at: [f32; 2] },
}

/// Classify a press: the nearest point within the grab zone (`Press::Point`), else `Press::Empty`
/// with the press point as it was given.
pub fn press(
    points: &[[f32; 2]],
    at: egui::Pos2,
    to_screen: impl Fn([f32; 2]) -> egui::Pos2 + Copy,
) -> Press {
    match hit(points, at, to_screen) {
        Some(i) => Press::Point(i),
        None => Press::Empty { at: [at.x, at.y] },
    }
}
