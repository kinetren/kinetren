//! "Analyze" of a chroma key (chroma-key-upgrade D7; the owner's B3: "кнопку автоанализа … чтобы не подбирать
//! всё руками"): the project is cut to what the key receives, five moments of its owner are composed in the
//! background, and what `kt_fx::key_analyze` finds is set in one undo step.

use crate::analysis::{AnalysisKind, AnalysisOut};
use crate::app::KtApp;
use crate::i18n::{k, tr};
use kt_fx::key_analyze::KeyFound;
use kt_model::fx_graph::{Node, SlotInputs, ancestors, derive, inputs, resolve};
use kt_model::{ClipEvent, ClipId, Command, FxInstance, LaneKind, MorphId, Project, TrackId};
use kt_time::Tick;
use std::sync::Arc;

/// Whose slot the key is: an event's chain, a morpher's picture patch, a track's chain.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum KeyOwner {
    Clip(ClipId, usize),
    Morph(MorphId, usize),
    Track(TrackId, usize),
}

/// Where the picture is looked at, in percent of the owner's span.
const MOMENTS: [i64; 5] = [10, 30, 50, 70, 90];
/// The width it is composed at; the height is the project's aspect.
const WIDTH: u32 = 640;

/// The rows the analysis sets.
const ROWS: [&str; 6] = ["key_r", "key_g", "key_b", "tolerance", "softness", "spill"];

/// The slots the key at `slot` reads, ascending: none when it reads the source itself.
fn before(fx_in: &[SlotInputs], slot: usize) -> Vec<usize> {
    match resolve(slot, inputs(fx_in, slot).main) {
        Node::Source => Vec::new(),
        Node::Slot(j, _) => ancestors(fx_in, j),
    }
}

/// The project whose picture is what the key receives: the owner's chain cut before the slot, and what
/// comes after it taken off — behind an event's the layers' patches, its track's stage and the transitions
/// at its edges; behind a layer's the layers above it and the tracks' stages, and the
/// rows its patch does not reach. A track's stage runs after
/// the layers (they are spliced into the events' chains), so its key keeps them; a camera moves the 3D
/// nodes of a chain, so it stays. `None` — the owner or the slot is not in it.
pub(crate) fn key_input(project: &Project, owner: KeyOwner) -> Option<Project> {
    let mut p = project.clone();
    match owner {
        KeyOwner::Clip(id, slot) => {
            let cut = |c: &mut ClipEvent| {
                (slot < c.fx.len()).then(|| {
                    let lead_on = c.geometry_pos <= slot;
                    let keep = before(&c.fx_in, slot);
                    let v = crate::node_editor::Viewer { clip: id, keep, lead_on, name: String::new(), view: Default::default(), views: &[] };
                    v.cut_event(c);
                    c.opacity = 1.0;
                    c.fx_off = false;
                    c.lane
                })
            };
            let alone = |ts: &mut kt_model::shared::Events<kt_model::TransitionEvent>| ts.retain(|t| t.a != Some(id) && t.b != Some(id));
            let plain = |ms: &mut kt_model::shared::Events<kt_model::MorpherEvent>| ms.edit_all().for_each(no_patch);
            if let Some(c) = p.clips.edit_where(|c| c.id == id) {
                let lane = cut(c)?;
                alone(&mut p.transitions);
                plain(&mut p.morphers);
                let i = kt_model::track_index(&p.tracks, LaneKind::Video, lane)?;
                bare(&mut p.tracks[i]);
                p.tracks[i].mute = false;
                crate::fx_thumbs::solo_video(&mut p, lane);
            } else {
                // an event of a reel (an expanded band): alone in its reel; what the root lays over the
                // reel's instance stays, for its picture is asked through it
                let s = p.sequences.iter_mut().find(|s| s.clips.iter().any(|c| c.id == id))?;
                let lane = cut(s.clips.edit_where(|c| c.id == id)?)?;
                alone(&mut s.transitions);
                plain(&mut s.morphers);
                if let Some(i) = kt_model::track_index(&s.tracks, LaneKind::Video, lane) {
                    bare(&mut s.tracks[i]);
                    for (j, t) in s.tracks.iter_mut().enumerate().filter(|(_, t)| t.kind == LaneKind::Video) {
                        t.solo = j == i;
                    }
                }
            }
        }
        KeyOwner::Morph(id, slot) => {
            let root = p.morphers.iter().any(|m| m.id == id);
            let rows = p.rows();
            let (morphers, tracks, clips, rows) = if root {
                (&mut p.morphers, &mut p.tracks, &p.clips, rows)
            } else {
                let s = p.sequences.iter_mut().find(|s| s.morphers.iter().any(|m| m.id == id))?;
                let rows = s.rows();
                (&mut s.morphers, &mut s.tracks, &s.clips, rows)
            };
            // the order the layers are spliced in, as `morph_pass` sorts them
            let order = |m: &kt_model::MorpherEvent| (std::cmp::Reverse(m.row_in(&rows)), m.id);
            let own = morphers.iter().find(|m| m.id == id).map(order)?;
            for m in morphers.edit_all().filter(|m| order(m) > own) {
                no_patch(m);
            }
            // the rows its patch reaches, alone: an event above the layer is no part of what its key receives
            let m = morphers.iter().find(|m| m.id == id)?;
            let reached: Vec<u32> =
                clips.iter().filter(|c| c.kind == kt_model::ClipKind::Video && m.covers(c, &rows)).map(|c| c.lane).collect();
            for (lane, t) in tracks.iter_mut().filter(|t| t.kind == LaneKind::Video).enumerate() {
                bare(t);
                t.solo = reached.contains(&(lane as u32));
            }
            let pt = &mut morphers.edit_where(|m| m.id == id)?.patch;
            if slot >= pt.video_fx.len() {
                return None;
            }
            let keep = before(&pt.video_in, slot);
            pt.video_in = derive(&pt.video_in, &keep);
            pt.video_fx = keep.iter().map(|i| pt.video_fx[*i].clone()).collect();
            pt.video_bypass = keep.iter().map(|i| pt.video_bypass.get(*i).copied().unwrap_or(false)).collect();
            pt.video_auto = keep.iter().map(|i| pt.video_auto.get(*i).cloned().unwrap_or_default()).collect();
        }
        KeyOwner::Track(id, slot) => {
            let root = p.tracks.iter().position(|t| t.id == id);
            let t = match root {
                Some(i) => &mut p.tracks[i],
                None => p.sequences.iter_mut().flat_map(|s| s.tracks.iter_mut()).find(|t| t.id == id)?,
            };
            if slot >= t.fx.len() {
                return None;
            }
            let keep = before(&t.fx_in, slot);
            t.fx_in = derive(&t.fx_in, &keep);
            t.fx = keep.iter().map(|i| t.fx[*i].clone()).collect();
            t.fx_bypass = keep.iter().map(|i| t.fx_bypass.get(*i).copied().unwrap_or(false)).collect();
            t.fx_off = false;
            t.masks.clear();
            t.opacity = 1.0;
            t.blend = Default::default();
            if let Some(i) = root {
                let lane = p.tracks[..i].iter().filter(|t| t.kind == LaneKind::Video).count() as u32;
                crate::fx_thumbs::solo_video(&mut p, lane);
            }
        }
    }
    Some(p)
}

/// A layer that adds no effects; a source it replaces it still does.
fn no_patch(m: &mut kt_model::MorpherEvent) {
    m.patch.video_fx.clear();
    m.patch.video_bypass.clear();
    m.patch.video_auto.clear();
    m.patch.video_in.clear();
}

/// A track with its own stage off.
fn bare(t: &mut kt_model::Track) {
    t.fx.clear();
    t.fx_bypass.clear();
    t.fx_in.clear();
    t.masks.clear();
    t.opacity = 1.0;
    t.blend = Default::default();
}

/// The rows of what was found, for a slot: those in `stay` keep their curve.
fn set_rows(f: &mut FxInstance, found: &KeyFound, stay: &[String]) {
    let [r, g, b] = found.key;
    let values = [r as f64, g as f64, b as f64, found.tolerance as f64, found.softness as f64, 1.0];
    for (row, v) in ROWS.iter().zip(values) {
        if !stay.iter().any(|s| s == row) {
            f.set_param(row, v);
        }
    }
    if let FxInstance::Plugin(p) = f {
        p.set("balance_auto", 1.0);
        p.set("despill", 0.0);
    }
}

impl KtApp {
    /// The key's "Analyze": five moments are composed in the background; the rows land when it answers.
    pub(crate) fn analyze_key(&mut self, owner: KeyOwner) {
        let span = match owner {
            KeyOwner::Clip(id, _) => self.model.clip(id).map(|c| (c.start, c.duration)),
            KeyOwner::Morph(id, _) => self.model.project().morphers.iter().find(|m| m.id == id).map(|m| (m.start, m.duration)),
            KeyOwner::Track(id, _) => {
                let (p, at) = (self.model.project(), self.player.transport.playhead());
                let lane = p.tracks.iter().take_while(|t| t.id != id).filter(|t| t.kind == LaneKind::Video).count() as u32;
                p.clips
                    .iter()
                    .find(|c| c.kind == kt_model::ClipKind::Video && c.lane == lane && c.start <= at && at.0 < c.start.0 + c.duration.0)
                    .map(|c| (c.start, c.duration))
            }
        };
        let Some((start, duration)) = span else {
            self.refuse(tr(k::fx::key::NO_EVENT));
            return;
        };
        let whole = match self.model.editing() {
            Some(_) => Arc::new(self.model.reel_document()),
            None => self.model.doc_arc(),
        };
        let Some(p) = key_input(&whole, owner) else { return };
        let (w, h) = (p.settings.width.max(1), p.settings.height.max(1));
        let q = kt_media::Quality { width: WIDTH, height: ((WIDTH * h).div_ceil(w) & !1).max(2) };
        let scene = crate::fx_thumbs::Scene {
            project: Arc::new(p),
            rev: 0,
            place: crate::fx_thumbs::Place::Clip(ClipId(0)),
            t: start,
            base: self.project_path.as_ref().and_then(|p| p.parent()).map(|p| p.to_path_buf()),
            index_db: self.cache_folder(),
            wand: Some(self.player.wand_follow().paths.clone()),
        };
        let rev = self.model_rev;
        self.analysis.request_with(AnalysisKind::Key(owner), rev, true, move |ctl, send| {
            let cancel = ctl.cancel_flag().clone();
            let stop = move || cancel.load(std::sync::atomic::Ordering::Acquire);
            let mut sc = crate::fx_thumbs::SceneCtx::new(&scene);
            let mut frames = Vec::new();
            for (i, pct) in MOMENTS.into_iter().enumerate() {
                // the play's pressure or a render holds the job here, moment by moment (background-during-play D3)
                if ctl.should_stop() {
                    return Err("cancelled".into());
                }
                let at = crate::fx_thumbs::Scene { t: Tick(start.0 + duration.0 * pct / 100), ..scene.clone() };
                match crate::fx_thumbs::compose_scene(&mut sc, &at, &at.project, q, stop.clone()) {
                    Ok(f) => frames.push(f),
                    Err(crate::fx_thumbs::SceneOut::Stopped) => return Err("cancelled".into()),
                    Err(_) => return Err(tr(k::fx::key::NO_PICTURE).into()),
                }
                send.send((i + 1) as f32 / MOMENTS.len() as f32);
            }
            Ok(AnalysisOut::Key { owner, found: kt_fx::key_analyze::key_analyze(&frames), rev })
        });
    }

    /// What the analysis found, applied as one step; another revision, or no screen — nothing but the reason.
    pub(crate) fn on_key_found(&mut self, owner: KeyOwner, found: Option<KeyFound>, rev: u64) {
        if rev != self.model_rev {
            self.refuse(tr(k::fx::key::CHANGED));
            return;
        }
        let Some(found) = found else {
            self.refuse(tr(k::fx::key::NO_SCREEN));
            return;
        };
        // an animated row keeps its curve, and is named
        let animated = |auto: &[Vec<kt_model::ParamCurve>], slot: usize| -> Vec<String> {
            let of = auto.get(slot).map(|v| v.as_slice()).unwrap_or_default();
            of.iter().filter(|c| ROWS.contains(&c.param.as_str())).map(|c| c.param.to_string()).collect()
        };
        let (cmd, stay) = match owner {
            KeyOwner::Clip(id, slot) => {
                let Some(c) = self.model.clip(id).filter(|c| slot < c.fx.len()) else { return };
                let (mut fx, stay) = (c.fx.clone(), animated(&c.fx_auto, slot));
                set_rows(&mut fx[slot], &found, &stay);
                (Command::SetFx { id, fx }, stay)
            }
            KeyOwner::Morph(id, slot) => {
                let m = self.model.project().morphers.iter().find(|m| m.id == id).filter(|m| slot < m.patch.video_fx.len()).cloned();
                let Some(mut m) = m else { return };
                let stay = animated(&m.patch.video_auto, slot);
                set_rows(&mut m.patch.video_fx[slot], &found, &stay);
                (Command::SetMorpher(m), stay)
            }
            KeyOwner::Track(id, slot) => {
                let Some(t) = self.model.project().track(id).filter(|t| slot < t.fx.len()) else { return };
                let (mut fx, bypass) = (t.fx.clone(), t.fx_bypass.clone());
                set_rows(&mut fx[slot], &found, &[]);
                (Command::SetTrackFx { id, fx, bypass }, Vec::new())
            }
        };
        if !self.apply(cmd) {
            return;
        }
        let [r, g, b] = found.key;
        let name = if found.blue { tr(k::fx::key::BLUE) } else { tr(k::fx::key::GREEN) };
        let mut line = crate::tf!(k::fx::key::FOUND, name, r, g, b, found.tolerance, found.softness);
        if !stay.is_empty() {
            let rows: Vec<String> =
                stay.iter().map(|s| crate::widgets::param_label(s).trim_end_matches([':', '：']).to_string()).collect();
            line = format!("{line}. {}", crate::tf!(k::fx::key::STAYS, rows.join(", ")));
        }
        // the event of an expanded reel is seen through its instance, under what the root lays over it
        if let KeyOwner::Clip(id, _) = owner
            && self.model.editing().is_none()
            && !self.model.doc().clips.iter().any(|c| c.id == id)
        {
            line = format!("{line}. {}", tr(k::fx::key::THROUGH_REEL));
        }
        self.note(line);
    }
}
