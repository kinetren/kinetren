//! The edit check (picture-check D1, the owner's T15: "is there no such score for video? … something that guards against common
//! mistakes"): mistakes a person ships because nothing said, found in the model alone — no decode, instant, pure.
//!
//! Flash frames left by a cut, gaps where no picture plays, events on missing media, slots of a plugin this build
//! lacks, and events barred by the fit rule. The root's own events are read (an instance of a composition is one
//! event): a morpher's pieces of one event are not leftovers. The findings are data; their words are the UI's.

use crate::project::{ClipEvent, ClipKind, FxInstance, LaneKind, Project};
use crate::{ClipId, ConformRule, MediaId};
use kt_time::Tick;

/// What a finding is (the check it comes from: its id names the Check markers of `marker-kinds`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LintKind {
    /// A picture piece shorter than the threshold, abutting a neighbour on its track: a cut's leftover.
    Flash,
    /// Time inside the project where no picture event plays: it renders black.
    Gap,
    /// An event whose media is missing (a placeholder plays).
    MissingMedia,
    /// An event with a slot of a plugin this build does not have.
    MissingPlugin,
    /// A picture event the fit rule bars on the sides or at the top.
    Bars,
}

impl LintKind {
    pub const ALL: [LintKind; 5] = [LintKind::Flash, LintKind::Gap, LintKind::MissingMedia, LintKind::MissingPlugin, LintKind::Bars];

    /// The check's id: its Check markers carry it, the person's switch is stored by it.
    pub fn id(self) -> &'static str {
        match self {
            LintKind::Flash => "flash_frames",
            LintKind::Gap => "gaps",
            LintKind::MissingMedia => "missing_media",
            LintKind::MissingPlugin => "missing_plugins",
            LintKind::Bars => "bars",
        }
    }
}

/// One finding: the span it covers, the event it is about, and a number of its kind — frames for a flash and a gap,
/// the bars' share of the raster's width (or height, negative) for bars, the count of missing slots for a plugin.
#[derive(Debug, Clone, PartialEq)]
pub struct Finding {
    pub kind: LintKind,
    pub start: Tick,
    pub end: Tick,
    pub clip: Option<ClipId>,
    pub value: f64,
}

/// What the check is told about the world outside the model.
pub struct LintCtx<'a> {
    /// The flash threshold, frames (a piece SHORTER than it is a flash). The default is 2.
    pub flash_frames: u32,
    /// The media that play as a placeholder (their file is missing).
    pub missing_media: &'a dyn Fn(MediaId) -> bool,
    /// A file's picture size, when known (bars need it; a generator and a composition fill the raster).
    pub source_size: &'a dyn Fn(MediaId) -> Option<(f64, f64)>,
    /// Which checks run: one that is off is not computed (picture-check D6).
    pub on: &'a dyn Fn(LintKind) -> bool,
}

/// Every finding of the checks that are on, in time order (the kind breaks ties in `ALL`'s order).
pub fn check(p: &Project, cx: &LintCtx) -> Vec<Finding> {
    let mut out = Vec::new();
    let step = 90_000 / p.settings.fps.max(1) as i64;
    let video_solo = p.tracks.iter().any(|t| t.kind == LaneKind::Video && t.solo);
    let shows = |c: &ClipEvent| -> bool {
        if c.kind != ClipKind::Video {
            return false;
        }
        match p.track_at(LaneKind::Video, c.lane) {
            Some(t) if video_solo => t.solo,
            Some(t) => !t.mute,
            None => true,
        }
    };
    let pictures: Vec<&ClipEvent> = p.clips.iter().filter(|c| shows(c)).collect();

    if (cx.on)(LintKind::Flash) {
        let limit = step * cx.flash_frames.max(1) as i64;
        for c in &pictures {
            if c.duration.0 >= limit {
                continue;
            }
            let (a, b) = (c.start, c.start + c.duration);
            let abuts = pictures.iter().any(|o| o.id != c.id && o.lane == c.lane && (o.start + o.duration == a || o.start == b));
            if abuts {
                out.push(Finding { kind: LintKind::Flash, start: a, end: b, clip: Some(c.id), value: (c.duration.0 as f64 / step as f64).ceil() });
            }
        }
    }

    if (cx.on)(LintKind::Gap) {
        let end = p.clips.iter().map(|c| c.start + c.duration).max().unwrap_or(Tick::ZERO);
        let end = p.timeline_end.map_or(end, |e| e.max(end));
        let mut spans: Vec<(i64, i64)> = pictures.iter().map(|c| (c.start.0, (c.start + c.duration).0)).collect();
        spans.sort_unstable();
        let mut at = 0i64;
        let gap = |from: i64, to: i64, out: &mut Vec<Finding>| {
            if to > from {
                out.push(Finding { kind: LintKind::Gap, start: Tick(from), end: Tick(to), clip: None, value: ((to - from) as f64 / step as f64).ceil() });
            }
        };
        for (s, e) in spans {
            gap(at, s.min(end.0), &mut out);
            at = at.max(e);
        }
        gap(at, end.0, &mut out);
    }

    if (cx.on)(LintKind::MissingMedia) {
        for c in p.clips.iter().filter(|c| (cx.missing_media)(c.media)) {
            out.push(Finding { kind: LintKind::MissingMedia, start: c.start, end: c.start + c.duration, clip: Some(c.id), value: 0.0 });
        }
    }

    if (cx.on)(LintKind::MissingPlugin) {
        for c in p.clips.iter() {
            let n = c.fx.iter().filter(|f| matches!(f, FxInstance::Missing(_))).count();
            if n > 0 {
                out.push(Finding { kind: LintKind::MissingPlugin, start: c.start, end: c.start + c.duration, clip: Some(c.id), value: n as f64 });
            }
        }
    }

    if (cx.on)(LintKind::Bars) {
        let (w, h) = (p.settings.width.max(1) as f64, p.settings.height.max(1) as f64);
        for c in &pictures {
            if c.geometry.rule.resolve(p.settings.conform) != ConformRule::Fit {
                continue;
            }
            let Some((sw, sh)) = (cx.source_size)(c.media) else { continue };
            if sw <= 0.0 || sh <= 0.0 {
                continue;
            }
            let (ra, sa) = (w / h, sw / sh);
            if (sa / ra - 1.0).abs() <= 0.01 {
                continue;
            }
            // narrower than the raster: bars at the sides, their share of the width; wider: at the top and bottom,
            // their share of the height, negative
            let value = if sa < ra { 1.0 - sa / ra } else { -(1.0 - ra / sa) };
            out.push(Finding { kind: LintKind::Bars, start: c.start, end: c.start + c.duration, clip: Some(c.id), value });
        }
    }

    let order = |k: LintKind| LintKind::ALL.iter().position(|x| *x == k).unwrap_or(0);
    out.sort_by(|a, b| a.start.cmp(&b.start).then(order(a.kind).cmp(&order(b.kind))).then(a.clip.cmp(&b.clip)));
    out
}
