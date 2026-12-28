//! The apply gestures (point-tracker 3.1, design D5): a tracked point or plane applied
//! to a consumer writes ORDINARY links whose expression only keeps the consumer where it
//! stands at the apply frame (`src + offset` for the additive channels, `src * factor`
//! for the multiplicative ones) — the links are listed and removable in the curve editor
//! like any other link. Each gesture answers a BATCH of commands: the caller applies it
//! as one undo step.
//!
//! The consumers of 3.1: another event's Geometry (`Attach event…`), an effect slot's
//! centred `_x`/`_y` pair (`Effect centre`), a Corner Pin slot's rows (`Corner pin`), and
//! the tracked event's own Geometry (`Stabilize`). The mask carry (`Mask.attached`) and
//! the wand's seed link land with 3.2.

use crate::project::{ ClipId, Project };
use crate::tracker::TrackerId;
use crate::{ Command, ParamCurve, CurveSource, FxInstance };
use kt_time::Tick;

/// Why a gesture refuses (rule 16: the error says what is in the way).
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum ApplyError {
    #[error("clip {0:?} holds no tracker {1}")]
    TrackerMissing(ClipId, TrackerId),
    #[error("clip {0:?} is not a picture: nothing to track on it")]
    NotVideo(ClipId),
    #[error("tracker {1} of clip {0:?} does not answer the channel {2}")]
    ChannelMissing(ClipId, TrackerId, String),
    #[error("the slot has no centred `_x`/`_y` pair to attach to — link the rows by hand in the curve editor")]
    PairMissing,
    #[error("the pair's space is not centred on the frame (its range is not symmetric) — link the rows by hand")]
    PairNotCentred,
    #[error("the slot number is past the end of the chain")]
    SlotPastChain,
    #[error("the corner pin needs exactly four tracked points, or a plane")]
    CornerCount,
}

/// The project's canvas (the channels' space), read once per gesture.
fn canvas_of(p: &Project) -> crate::links::Canvas {
    crate::links::Canvas {
        size: (p.settings.width as f64, p.settings.height as f64),
        rule: p.settings.conform,
    }
}

/// The tracked event's tracker, and its channel's value at the TIMELINE tick `at` (the
/// apply moment is the playhead's position; the channel lives in the tracked event's
/// material — the same mapping the link resolution reads).
fn tracker_channel(
    p: &Project,
    tracker_ev: ClipId,
    tracker_id: TrackerId,
    param: &str,
    at: Tick,
) -> Result<(crate::ClipEvent, f64), ApplyError> {
    let c = p.clips.iter().find(|c| c.id == tracker_ev).ok_or(ApplyError::TrackerMissing(tracker_ev, tracker_id))?;
    if c.kind != crate::ClipKind::Video {
        return Err(ApplyError::NotVideo(tracker_ev));
    }
    let t = c.trackers.iter().find(|t| t.id == tracker_id).ok_or(ApplyError::TrackerMissing(tracker_ev, tracker_id))?;
    if !t.channels().iter().any(|n| n == param) {
        return Err(ApplyError::ChannelMissing(tracker_ev, tracker_id, param.to_string()));
    }
    let step = 90_000 / p.settings.fps.max(1) as i64;
    let mat = crate::clip_material_at(c.source_in, c.start, c.duration, c.reversed, step, at);
    let v = t.channel_on(c, param, mat, canvas_of(p)).ok_or_else(|| {
        ApplyError::ChannelMissing(tracker_ev, tracker_id, param.to_string())
    })?;
    Ok((c.clone(), v))
}

/// The geometry row's link: the same curve if one exists (its keys stay under `k` for the
/// expression), a fresh keyed-empty row otherwise.
fn geometry_row(c: &crate::ClipEvent, param: &str, path: String, expr: String) -> ParamCurve {
    match c.geometry_auto.iter().find(|x| x.param == param).cloned() {
        Some(mut cur) => {
            cur.source = CurveSource::Link { path, expr: Some(expr), stops: Vec::new() };
            cur
        }
        None => ParamCurve {
            param: param.to_string(),
            keys: Vec::new(),
            source: CurveSource::Link { path, expr: Some(expr), stops: Vec::new() },
        },
    }
}

/// The slot row's link, the same rule.
fn slot_row(c: &crate::ClipEvent, slot: usize, param: &str, path: String, expr: String) -> ParamCurve {
    match c.fx_auto.get(slot).and_then(|rows| rows.iter().find(|x| x.param == param)).cloned() {
        Some(mut cur) => {
            cur.source = CurveSource::Link { path, expr: Some(expr), stops: Vec::new() };
            cur
        }
        None => ParamCurve {
            param: param.to_string(),
            keys: Vec::new(),
            source: CurveSource::Link { path, expr: Some(expr), stops: Vec::new() },
        },
    }
}

/// The number in a keep-where expression: nine decimals, no negative zero.
fn num(v: f64) -> String {
    let r = (v * 1e9).round() / 1e9;
    if r == 0.0 {
        "0".to_string()
    } else {
        format!("{r:.9}")
    }
}

/// `Attach event…`: the target's Geometry `pos_x`/`pos_y` (and `rot`/`zoom` with two
/// points) linked to the tracker's channels, the expressions keeping the target where it
/// stands at `at`.
pub fn attach_event(
    p: &Project,
    tracker_ev: ClipId,
    tracker_id: TrackerId,
    target: ClipId,
    at: Tick,
) -> Result<Vec<Command>, ApplyError> {
    let carrier = p.clips.iter().find(|c| c.id == tracker_ev).ok_or(ApplyError::TrackerMissing(tracker_ev, tracker_id))?;
    let tracker = carrier
        .trackers
        .iter()
        .find(|t| t.id == tracker_id)
        .ok_or(ApplyError::TrackerMissing(tracker_ev, tracker_id))?;
    // a plane (or four points) pins the target's picture with the quad — full
    // perspective (design D9); one or two points carry the position (and the turn and
    // the scale with two)
    match tracker.kind {
        crate::TrackerKind::Plane => return pin_body(p, tracker_ev, tracker_id, target, None, at),
        crate::TrackerKind::Points if tracker.points.len() >= 4 => {
            return pin_body(p, tracker_ev, tracker_id, target, None, at)
        }
        _ => {}
    }
    let (_, px) = tracker_channel(p, tracker_ev, tracker_id, "p1.x", at)?;
    let (_, py) = tracker_channel(p, tracker_ev, tracker_id, "p1.y", at)?;
    let target_c = p.clips.iter().find(|c| c.id == target).ok_or(ApplyError::SlotPastChain)?;
    let geo = target_c.geometry;
    // the additive rows: the offset keeps the base at the apply frame
    let mut rows = vec![
        geometry_row(target_c, "pos_x", format!("{}/tracker{}/p1.x", tracker_ev.0, tracker_id), format!("src + {}", num(geo.pos_x - px))),
        geometry_row(target_c, "pos_y", format!("{}/tracker{}/p1.y", tracker_ev.0, tracker_id), format!("src + {}", num(geo.pos_y - py))),
    ];
    // two points turn and scale: the rot additive, the zoom multiplicative
    if tracker.points.len() >= 2 {
        let (_, rot) = tracker_channel(p, tracker_ev, tracker_id, "rot", at)?;
        let (_, scale) = tracker_channel(p, tracker_ev, tracker_id, "scale", at)?;
        rows.push(geometry_row(target_c, "rot", format!("{}/tracker{}/rot", tracker_ev.0, tracker_id), format!("src + {}", num(geo.rot - rot))));
        let factor = if scale.abs() > 1e-9 { geo.zoom / scale } else { 1.0 };
        rows.push(geometry_row(target_c, "zoom", format!("{}/tracker{}/scale", tracker_ev.0, tracker_id), format!("src * {}", num(factor))));
    }
    Ok(vec![Command::SetGeometry { id: target, geometry: geo, pos: target_c.geometry_pos, auto: rows }])
}

/// `Effect centre`: the slot's centred `_x`/`_y` pair linked to the tracker's point,
/// mapped into the slot's coordinate space (the pair's range must be symmetric about
/// zero — the canvas-centred space; the tracker's channel spans the same ±1).
pub fn attach_effect_centre(
    p: &Project,
    tracker_ev: ClipId,
    tracker_id: TrackerId,
    target: ClipId,
    slot: usize,
    at: Tick,
) -> Result<Vec<Command>, ApplyError> {
    let (_, px) = tracker_channel(p, tracker_ev, tracker_id, "p1.x", at)?;
    let (_, py) = tracker_channel(p, tracker_ev, tracker_id, "p1.y", at)?;
    let target_c = p.clips.iter().find(|c| c.id == target).ok_or(ApplyError::SlotPastChain)?;
    let fx = target_c.fx.get(slot).ok_or(ApplyError::SlotPastChain)?;
    // the centred pair: the params sharing a prefix, one `_x` and one `_y`, both numeric
    // and symmetric about zero
    let specs = fx.param_specs();
    let xs: Vec<&crate::ParamSpec> = specs.iter().filter(|s| s.name.ends_with("_x")).collect();
    let mut pair: Option<(&crate::ParamSpec, &crate::ParamSpec)> = None;
    for sx in &xs {
        let prefix = &sx.name[..sx.name.len() - 2];
        if let Some(sy) = specs.iter().find(|s| s.name == format!("{prefix}_y")) {
            pair = Some((sx, sy));
            break;
        }
    }
    let (sx, sy) = pair.ok_or(ApplyError::PairMissing)?;
    let centred = |s: &crate::ParamSpec| (s.min + s.max).abs() < 1e-9;
    if !centred(sx) || !centred(sy) {
        return Err(ApplyError::PairNotCentred);
    }
    // the mapping into the slot's space: the channel spans ±1 over the frame, the pair's
    // space spans min..max — the factor is the pair's half-span, the offset keeps the
    // current value at the apply frame
    let c0x = fx.get_param(&sx.name).ok_or(ApplyError::PairMissing)?;
    let c0y = fx.get_param(&sy.name).ok_or(ApplyError::PairMissing)?;
    let fx_fac = (sx.max - sx.min) / 2.0;
    let fy_fac = (sy.max - sy.min) / 2.0;
    let row_x = slot_row(target_c, slot, &sx.name, format!("{}/tracker{}/p1.x", tracker_ev.0, tracker_id), format!("src + {}", num(c0x - fx_fac * px)));
    let row_y = slot_row(target_c, slot, &sy.name, format!("{}/tracker{}/p1.y", tracker_ev.0, tracker_id), format!("src + {}", num(c0y - fy_fac * py)));
    // the slot's curves: the other rows stay, the pair's rows are replaced
    let mut auto = target_c.fx_auto.clone();
    if auto.len() < target_c.fx.len() {
        auto.resize(target_c.fx.len(), Vec::new());
    }
    while auto.len() <= slot {
        auto.push(Vec::new());
    }
    let rows_slot = &mut auto[slot];
    rows_slot.retain(|cur| cur.param != sx.name && cur.param != sy.name);
    rows_slot.push(row_x);
    rows_slot.push(row_y);
    Ok(vec![Command::SetFxAuto { id: target, auto }])
}

/// `Corner pin`: the target's Corner Pin slot's rows linked to the tracker's corners
/// (`slot: None` — a fresh Corner Pin is added with its identity defaults). The rows'
/// order is the kernel's TL, TR, BL, BR; the plane's quad is TL, TR, BR, BL, so its third
/// and fourth corners swap on the way.
pub fn attach_corner_pin(
    p: &Project,
    tracker_ev: ClipId,
    tracker_id: TrackerId,
    target: ClipId,
    slot: Option<usize>,
    at: Tick,
) -> Result<Vec<Command>, ApplyError> {
    pin_body(p, tracker_ev, tracker_id, target, slot, at)
}

/// The pin's body, shared by `attach_corner_pin` and `attach_event`'s plane branch (D9:
/// a Corner Pin on the attached event's picture fitted to the quad — full perspective).
fn pin_body(
    p: &Project,
    tracker_ev: ClipId,
    tracker_id: TrackerId,
    target: ClipId,
    slot: Option<usize>,
    at: Tick,
) -> Result<Vec<Command>, ApplyError> {
    let carrier = p.clips.iter().find(|c| c.id == tracker_ev).ok_or(ApplyError::TrackerMissing(tracker_ev, tracker_id))?;
    let tracker = carrier.trackers.iter().find(|t| t.id == tracker_id).ok_or(ApplyError::TrackerMissing(tracker_ev, tracker_id))?;
    // the corners in the ROWS' order (the kernel's TL, TR, BL, BR): the points' numbering
    // is the person's click order and reads directly; the plane's quad is TL, TR, BR, BL,
    // so its last two swap on the way
    let corner_order: [&str; 4] = match tracker.kind {
        crate::TrackerKind::Plane => ["c1", "c2", "c4", "c3"],
        crate::TrackerKind::Points => {
            if tracker.points.len() != 4 {
                return Err(ApplyError::CornerCount);
            }
            ["c1", "c2", "c3", "c4"]
        }
    };
    let rows_wire = ["x0", "y0", "x1", "y1", "x2", "y2", "x3", "y3"];
    let mut out = Vec::new();
    let target_c = p.clips.iter().find(|c| c.id == target).ok_or(ApplyError::SlotPastChain)?;
    let slot = match slot {
        Some(s) => {
            if s >= target_c.fx.len() {
                return Err(ApplyError::SlotPastChain);
            }
            s
        }
        None => {
            let pin = FxInstance::plugin("corner_pin").ok_or(ApplyError::PairMissing)?;
            let mut fx = target_c.fx.clone();
            fx.push(pin);
            out.push(Command::SetFx { id: target, fx });
            target_c.fx.len()
        }
    };
    let mut auto = target_c.fx_auto.clone();
    if auto.len() < target_c.fx.len() + 1 {
        auto.resize(target_c.fx.len() + 1, Vec::new());
    }
    let rows_slot = &mut auto[slot];
    for (i, row) in rows_wire.iter().enumerate() {
        let chan = format!("{}.{}", corner_order[i / 2], if i % 2 == 0 { "x" } else { "y" });
        let v = tracker_channel(p, tracker_ev, tracker_id, &chan, at)?;
        let c0 = target_c.fx.get(slot).and_then(|f| f.get_param(row)).unwrap_or(0.0);
        let row_cur = slot_row(target_c, slot, row, format!("{}/tracker{}/{}", tracker_ev.0, tracker_id, chan), format!("src + {}", num(c0 - v.1)));
        rows_slot.retain(|cur| cur.param != *row);
        rows_slot.push(row_cur);
    }
    out.push(Command::SetFxAuto { id: target, auto });
    Ok(out)
}

/// `Attach a mask…`: the chosen mask RIDES the tracker (`Mask.attached`, design D5) — the
/// reference tick is the tracker's material at the apply moment. One command (SetMasks),
/// one undo step.
pub fn attach_mask(
    p: &Project,
    tracker_ev: ClipId,
    tracker_id: TrackerId,
    target: ClipId,
    mask: crate::MaskId,
    at: Tick,
) -> Result<Vec<Command>, ApplyError> {
    let carrier = p.clips.iter().find(|c| c.id == tracker_ev).ok_or(ApplyError::TrackerMissing(tracker_ev, tracker_id))?;
    if carrier.kind != crate::ClipKind::Video {
        return Err(ApplyError::NotVideo(tracker_ev));
    }
    carrier
        .trackers
        .iter()
        .find(|t| t.id == tracker_id)
        .ok_or(ApplyError::TrackerMissing(tracker_ev, tracker_id))?;
    let target_c = p.clips.iter().find(|c| c.id == target).ok_or(ApplyError::SlotPastChain)?;
    let step = 90_000 / p.settings.fps.max(1) as i64;
    let ref_tick = crate::clip_material_at(carrier.source_in, carrier.start, carrier.duration, carrier.reversed, step, at);
    let mut masks = target_c.masks.clone();
    let mut hit = false;
    for m in masks.picture.iter_mut().chain(masks.slots.iter_mut().flatten()) {
        if m.id == mask {
            m.attached = Some(crate::Attached { event: tracker_ev, tracker: tracker_id, ref_tick });
            hit = true;
        }
    }
    if !hit {
        return Err(ApplyError::PairMissing);
    }
    Ok(vec![Command::SetMasks { id: target, masks }])
}

/// The wand's seed rides by a LINK on its rows: `s<id>.x`/`s<id>.y` linked to the
/// tracker's `p1.x`/`p1.y`, mapped into the seed's 0..1 fraction space
/// (`src * 0.5 + offset`, the offset keeping the seed where it stands at the apply
/// frame). The seed's own `follow` switch is untouched — the link and the following do
/// what their own switches say. One command (SetMasks), one undo step.
pub fn attach_seed(
    p: &Project,
    tracker_ev: ClipId,
    tracker_id: TrackerId,
    target: ClipId,
    mask: crate::MaskId,
    seed: u32,
    at: Tick,
) -> Result<Vec<Command>, ApplyError> {
    let (_, px) = tracker_channel(p, tracker_ev, tracker_id, "p1.x", at)?;
    let (_, py) = tracker_channel(p, tracker_ev, tracker_id, "p1.y", at)?;
    let target_c = p.clips.iter().find(|c| c.id == target).ok_or(ApplyError::SlotPastChain)?;
    let m = target_c
        .masks
        .picture
        .iter()
        .chain(target_c.masks.slots.iter().flatten())
        .find(|m| m.id == mask)
        .ok_or(ApplyError::PairMissing)?;
    // the seed's current fraction values (the mapping's keep-where anchors)
    let (sx0, sy0) = match &m.shape {
        crate::MaskShape::Wand { seeds, .. } => {
            let s = seeds.iter().find(|s| s.id == seed).ok_or(ApplyError::PairMissing)?;
            (s.x, s.y)
        }
        _ => return Err(ApplyError::PairMissing),
    };
    // the rows' keep-where offsets: seed = src * 0.5 + off, off = seed0 - 0.5 * px
    let off_x = sx0 - 0.5 * px;
    let off_y = sy0 - 0.5 * py;
    let mut masks = target_c.masks.clone();
    let mut hit = false;
    let mut out_picture = Vec::new();
    for m in masks.picture.into_iter() {
        if m.id == mask && matches!(m.shape, crate::MaskShape::Wand { .. }) {
            let mut auto_x = m
                .auto
                .iter()
                .find(|x| x.param == format!("s{seed}.x"))
                .cloned()
                .unwrap_or(ParamCurve {
                    param: format!("s{seed}.x"),
                    keys: Vec::new(),
                    source: CurveSource::Keys,
                });
            auto_x.source = CurveSource::Link {
                path: format!("{}/tracker{}/p1.x", tracker_ev.0, tracker_id),
                expr: Some(format!("src * 0.5 + {}", num(off_x))),
                stops: Vec::new(),
            };
            let mut auto_y = m
                .auto
                .iter()
                .find(|x| x.param == format!("s{seed}.y"))
                .cloned()
                .unwrap_or(ParamCurve {
                    param: format!("s{seed}.y"),
                    keys: Vec::new(),
                    source: CurveSource::Keys,
                });
            auto_y.source = CurveSource::Link {
                path: format!("{}/tracker{}/p1.y", tracker_ev.0, tracker_id),
                expr: Some(format!("src * 0.5 + {}", num(off_y))),
                stops: Vec::new(),
            };
            let mut mm = m;
            mm.auto.retain(|x| x.param != format!("s{seed}.x") && x.param != format!("s{seed}.y"));
            mm.auto.push(auto_x);
            mm.auto.push(auto_y);
            out_picture.push(mm);
            hit = true;
        } else {
            out_picture.push(m);
        }
    }
    masks.picture = out_picture;
    if !hit {
        return Err(ApplyError::PairMissing);
    }
    Ok(vec![Command::SetMasks { id: target, masks }])
}

/// `Stabilize`: the tracked event's own Geometry rows linked to the inverse channels —
/// the offsets hold the frame where it stood at the apply frame (the inverse channels are
/// zero there).
pub fn stabilize(
    p: &Project,
    tracker_ev: ClipId,
    tracker_id: TrackerId,
    at: Tick,
) -> Result<Vec<Command>, ApplyError> {
    let (_, ix) = tracker_channel(p, tracker_ev, tracker_id, "inv.x", at)?;
    let (_, iy) = tracker_channel(p, tracker_ev, tracker_id, "inv.y", at)?;
    let c = p.clips.iter().find(|c| c.id == tracker_ev).ok_or(ApplyError::TrackerMissing(tracker_ev, tracker_id))?;
    let geo = c.geometry;
    let mut rows = vec![
        geometry_row(c, "pos_x", format!("{}/tracker{}/inv.x", tracker_ev.0, tracker_id), format!("src + {}", num(geo.pos_x - ix))),
        geometry_row(c, "pos_y", format!("{}/tracker{}/inv.y", tracker_ev.0, tracker_id), format!("src + {}", num(geo.pos_y - iy))),
    ];
    // two points turn and scale
    if c.trackers.iter().find(|t| t.id == tracker_id).map(|t| t.points.len()).unwrap_or(0) >= 2 {
        let (_, rot) = tracker_channel(p, tracker_ev, tracker_id, "inv.rot", at)?;
        let (_, zoom) = tracker_channel(p, tracker_ev, tracker_id, "inv.zoom", at)?;
        rows.push(geometry_row(c, "rot", format!("{}/tracker{}/inv.rot", tracker_ev.0, tracker_id), format!("src + {}", num(geo.rot - rot))));
        rows.push(geometry_row(c, "zoom", format!("{}/tracker{}/inv.zoom", tracker_ev.0, tracker_id), format!("src * {}", num(if zoom.abs() > 1e-9 { geo.zoom / zoom } else { 1.0 }))));
    }
    Ok(vec![Command::SetGeometry { id: tracker_ev, geometry: geo, pos: c.geometry_pos, auto: rows }])
}
