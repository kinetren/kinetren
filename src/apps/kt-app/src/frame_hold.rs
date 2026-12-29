//! The two kinds of frame hold and Copy frame (frame-hold-kinds D1–D4, the owner's H30).
//!
//! "Hold frame at playhead ▸ Synced" is the event's own pause (`Command::AddHold`); "▸ As a picture" renders the event's
//! frame alone into the frames folder and stands it between the event's halves; "Copy frame" renders the frame the
//! preview shows into a still card and puts a 2 s event of it on the clipboard. The ripple mode decides insert or
//! overwrite (D3). The renders are `save_frame`'s job: one at a time, said over the preview with its cancel.

use crate::app::{FRAME_HOLD, KtApp};
use crate::i18n::{k, tr};
use kt_model::{ClipEvent, ClipId, ClipKind, Command, GroupId, MediaId};
use kt_time::Tick;

/// A picture hold waiting for its frame (D2): what it holds and how, built into commands when the picture lands.
#[derive(Clone, Debug)]
pub struct PendingHold {
    /// The held events: the video event whose frame is rendered and its linked partners the moment crosses.
    pub ids: Vec<ClipId>,
    /// The video event the picture stands for.
    pub video: ClipId,
    pub at: Tick,
    pub len: Tick,
    /// Ripple on: the picture is inserted and what follows moves (D3).
    pub insert: bool,
}

/// An event the moment crosses: its id, kind, row, start, end and link group.
struct Crossed {
    id: ClipId,
    kind: ClipKind,
    lane: u32,
    start: Tick,
    end: Tick,
    group: Option<GroupId>,
}

impl Crossed {
    fn of(c: &ClipEvent) -> Crossed {
        Crossed { id: c.id, kind: c.kind, lane: c.lane, start: c.start, end: c.start + c.duration, group: c.link_group }
    }
}

impl KtApp {
    /// The events of `ids` and their linked partners the playhead's frame crosses, and that frame.
    fn held_at(&self, ids: &[ClipId]) -> (Tick, Vec<Crossed>) {
        let at = self.player.video_grid().align_floor(self.player.transport.playhead());
        let p = self.model.project();
        let groups: Vec<GroupId> = p.clips.iter().filter(|c| ids.contains(&c.id)).filter_map(|c| c.link_group).collect();
        let crossed = p
            .clips
            .iter()
            .filter(|c| ids.contains(&c.id) || c.link_group.is_some_and(|g| groups.contains(&g)))
            .filter(|c| at >= c.start && at < c.start + c.duration)
            .map(Crossed::of)
            .collect();
        (at, crossed)
    }

    /// "Hold frame at playhead ▸ Synced" (D1, D3): each of `ids` the playhead crosses, and its linked partners it crosses,
    /// stands on the frame at the playhead for 2 s with no copy, so every later edit of it reaches the held frame.
    /// Ripple off, each keeps its length (the hold takes its next 2 s, less where its end is nearer) and nothing else
    /// moves (rule 20); ripple on, the hold is inserted: each grows by 2 s and what follows moves by the ripple's rules.
    /// One undo takes it all back.
    pub fn hold_frame(&mut self, ids: &[ClipId]) {
        let (at, targets) = self.held_at(ids);
        if !targets.iter().any(|t| ids.contains(&t.id)) {
            self.note(tr(k::msg::CURSOR_OUTSIDE));
            return;
        }
        let held: Vec<ClipId> = targets.iter().map(|t| t.id).collect();
        let rows = self.rows_of(&held);
        let Some((scope, band)) = self.auto_ripple(&rows) else {
            let cmds = targets.iter().map(|t| Command::AddHold { id: t.id, at, len: FRAME_HOLD.min(t.end - at), insert: false });
            self.apply_batch(cmds.collect());
            return;
        };
        // what starts at the moment moves, the held events stand (an event held on its first frame starts there)
        let point = if targets.iter().any(|t| t.start == at) { at + Tick(1) } else { at };
        match kt_model::ripple_plan(self.model.project(), point, FRAME_HOLD, &scope, band.as_ref(), self.model.bands()) {
            Ok(plan) => {
                let holds = targets.iter().map(|t| Command::AddHold { id: t.id, at, len: FRAME_HOLD, insert: true });
                self.apply_batch(plan.cmds.into_iter().chain(holds).collect());
            }
            Err(r) => self.ripple_refused(&r),
        }
    }

    /// "Hold frame at playhead ▸ As a picture" (D2, D3): the video event's frame at the playhead, rendered ALONE (its own
    /// chain and placement, none of the other tracks, transparent where it does not cover the frame), into the frames
    /// folder beside the project file; when it lands, the event and its partners are split there and the picture stands
    /// 2 s between the halves, linked with them, in one undo step. It never changes. Until it lands it is said over the
    /// preview with its cancel (checklist 35).
    pub fn hold_picture(&mut self, ids: &[ClipId]) {
        if self.frame_save.job.as_ref().is_some_and(|j| j.is_running()) {
            self.refuse(tr(k::frame::BUSY));
            return;
        }
        let (at, targets) = self.held_at(ids);
        let videos: Vec<&Crossed> = targets.iter().filter(|t| t.kind == ClipKind::Video).collect();
        let video = match videos.as_slice() {
            [] => {
                self.note(tr(k::msg::NO_PICTURE_TO_HOLD));
                return;
            }
            [v] => v.id,
            _ => {
                self.refuse(tr(k::msg::ONE_PICTURE_HOLD));
                return;
            }
        };
        let Some(file) = self.project_path.clone() else {
            self.refuse(tr(k::frame::BIN_NEEDS_FILE));
            return;
        };
        let insert = self.start.ripple.on();
        // ripple off: the right halves are shortened by the hold, so it is no longer than what is left of the shortest
        let len = if insert { FRAME_HOLD } else { targets.iter().map(|t| t.end - at).min().unwrap_or(FRAME_HOLD).min(FRAME_HOLD) };
        let mut project = self.player_project();
        if !project.clips.iter().any(|c| c.id == video) {
            // an event of an expanded band: its address is not the played document's, so the render cannot find it;
            // inside the composition it is
            self.refuse(tr(k::msg::PICTURE_IN_BAND));
            return;
        }
        alone(&mut project, video);
        let size = self.shown_raster();
        let stem = file.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
        let dir = file.parent().map(|d| d.join(format!("{stem} frames"))).unwrap_or_default();
        let fps = project.settings.fps;
        let name = crate::save_frame::frame_file_name(Some(&stem), crate::save_frame::marker_at(&project, at, fps).as_deref(), at, fps, "png");
        let base = file.parent().map(|b| b.to_path_buf());
        let project = crate::render_dialog::resolved(project, base.as_deref());
        let ids: Vec<ClipId> = targets.iter().map(|t| t.id).collect();
        self.frame_save.hold = Some(PendingHold { ids, video, at, len, insert });
        self.note(tr(k::frame::SAVING));
        self.frame_save.running_at = Some(at);
        self.frame_save.job = Some(crate::save_frame::spawn_frame_job(
            project,
            self.cache_folder(),
            at,
            size,
            dir.join(name),
            kt_engine::still::StillKind::Png,
            true,
            true,
            self.player.wand_follow(),
        ));
    }

    /// The picture landed (D2): the card and the hold in one undo step. The events are asked again now — an edit while
    /// the frame rendered may have taken them from under the moment, and then nothing is held (said).
    pub(crate) fn land_picture_hold(&mut self, h: PendingHold, path: std::path::PathBuf) {
        let p = self.model.project();
        let now: Vec<Crossed> = p
            .clips
            .iter()
            .filter(|c| h.ids.contains(&c.id) && h.at >= c.start && h.at < c.start + c.duration)
            .map(Crossed::of)
            .collect();
        let Some(video) = p.clips.iter().find(|c| c.id == h.video && now.iter().any(|t| t.id == c.id)).cloned() else {
            self.refuse(tr(k::msg::HOLD_GONE));
            return;
        };
        if !h.insert && now.iter().any(|t| t.end - h.at < h.len) {
            self.refuse(tr(k::msg::HOLD_SHORTER));
            return;
        }
        let media = MediaId(self.next_media_id());
        let mut cmds = vec![Command::AddMedia { id: media, path: path.to_string_lossy().into_owned() }];
        let mut next_id = self.next_clip_id();
        let mut next_group = self.next_group_id();
        let mut group_map: std::collections::HashMap<GroupId, GroupId> = std::collections::HashMap::new();
        // the right halves: split at the moment, each linked group's halves in a new group of their own (as Split's key
        // does). An event held on its first frame is its own right half; where a partner of it is split (a J or L cut),
        // it joins the partner's new group, or moving it would take the partner's left half along
        let split_groups: Vec<GroupId> = now.iter().filter(|t| t.start < h.at).filter_map(|t| t.group).collect();
        for g in &split_groups {
            group_map.entry(*g).or_insert_with(|| {
                next_group += 1;
                GroupId(next_group - 1)
            });
        }
        let mut rights: Vec<(ClipId, u32, Tick, Option<GroupId>)> = Vec::new();
        let mut joining: Vec<(ClipId, GroupId)> = Vec::new();
        for t in &now {
            let new_group = t.group.and_then(|g| group_map.get(&g).copied());
            if t.start == h.at {
                match new_group {
                    Some(ng) => {
                        joining.push((t.id, ng));
                        rights.push((t.id, t.lane, t.end, Some(ng)));
                    }
                    None => rights.push((t.id, t.lane, t.end, t.group)),
                }
                continue;
            }
            let right = ClipId(next_id);
            next_id += 1;
            cmds.push(Command::Split { id: t.id, at: h.at, new_id: right, new_group });
            rights.push((right, t.lane, t.end, new_group));
        }
        for (id, ng) in joining {
            let mut ids: Vec<ClipId> = rights.iter().filter(|r| r.3 == Some(ng)).map(|r| r.0).collect();
            ids.retain(|r| *r != id);
            ids.push(id);
            cmds.push(Command::LinkClips { ids, group: ng });
        }
        let still_id = ClipId(next_id);
        if h.insert {
            // ripple on: the right halves and what follows move by the hold (the ripple's own rules over the rows touched)
            let rows = self.rows_of(&h.ids);
            let Some((scope, band)) = self.auto_ripple(&rows) else {
                self.refuse(tr(k::msg::HOLD_GONE));
                return;
            };
            let after = match self.model.preview(&cmds) {
                Ok(a) => a,
                Err(e) => {
                    self.refuse(e.to_string());
                    return;
                }
            };
            match kt_model::ripple_plan(&after, h.at, h.len, &scope, band.as_ref(), self.model.bands()) {
                Ok(plan) => cmds.extend(plan.cmds),
                Err(r) => {
                    self.ripple_refused(&r);
                    return;
                }
            }
        } else {
            // ripple off: each right half gives its last `len` and moves past the hold, so nothing after the event moves
            for (id, _, end, _) in &rights {
                cmds.push(Command::TrimEnd { id: *id, new_end: *end - h.len });
            }
            // a move takes the link group with it: one move per group
            let mut moved: Vec<GroupId> = Vec::new();
            for (id, lane, _, g) in &rights {
                if let Some(g) = g {
                    if moved.contains(g) {
                        continue;
                    }
                    moved.push(*g);
                }
                cmds.push(Command::MoveClip { id: *id, new_start: h.at + h.len, new_lane: *lane });
            }
        }
        // the picture in the gap, linked with the event's left half (its group as it was)
        cmds.push(Command::AddClip(still_event(still_id, media, video.lane, h.at, h.len, video.link_group)));
        let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        if self.apply_batch(cmds) {
            self.note(crate::tf!(k::msg::PICTURE_HELD, name));
        }
    }

    /// The hold's menu items: Synced and As a picture, each with the hint that says before the click what it does with
    /// the length and what follows (checklist 34; the ripple mode decides, D3). `id` is the clicked event, which joins
    /// the selection as Split's item does (rule 17).
    pub(crate) fn hold_menu(&mut self, ui: &mut eframe::egui::Ui, id: ClipId) {
        let ripple = self.start.ripple.on();
        let key = self.start.controls.label(crate::controls::Cmd::HoldFrame).to_string();
        let picture_hint = self.needs_file(tr(if ripple { k::tl::menu::HOLD_PICTURE_RIPPLE_HINT } else { k::tl::menu::HOLD_PICTURE_HINT }));
        let sub = ui.menu_button(tr(k::tl::menu::HOLD_FRAME), |ui| {
            let r = crate::widgets::menu_button(ui, tr(k::tl::menu::HOLD_SYNCED), &key);
            crate::widgets::field_probe::note("clip.hold_synced", r.rect);
            let r = self.hint(r, tr(if ripple { k::tl::menu::HOLD_SYNCED_RIPPLE_HINT } else { k::tl::menu::HOLD_FRAME_HINT }));
            if r.clicked() {
                if !self.is_selected(id) {
                    self.select_only(id);
                }
                self.hold_frame_action();
                ui.close();
            }
            let r = crate::widgets::menu_button(ui, tr(k::tl::menu::HOLD_PICTURE), "");
            crate::widgets::field_probe::note("clip.hold_picture", r.rect);
            let r = self.hint(r, &picture_hint);
            if r.clicked() {
                if !self.is_selected(id) {
                    self.select_only(id);
                }
                let ids: Vec<ClipId> = self.selected.iter().copied().collect();
                self.hold_picture(&ids);
                ui.close();
            }
        });
        crate::widgets::field_probe::note("clip.hold_frame", sub.response.rect);
    }

    /// A hint of a render into the frames folder, with what it needs said before the click when the project has no
    /// file yet (checklist 34).
    pub(crate) fn needs_file(&self, hint: &str) -> String {
        match self.project_path {
            Some(_) => hint.to_string(),
            None => format!("{hint} {}", tr(k::tl::menu::NEEDS_FILE_HINT)),
        }
    }

    /// "Copy frame" (D4): the frame the preview shows into a still card in the bin (sync Off, one undo step: the card),
    /// and a 2 s event of it on the clipboard, pasted by the ordinary paste. Said when it lands.
    pub fn copy_frame(&mut self) {
        self.save_frame_into_bin();
        // refused (a save running, no project file): nothing is armed
        self.frame_save.copy = self.frame_save.into_bin.is_some() && self.frame_save.job.as_ref().is_some_and(|j| j.is_running());
    }

    /// The copied frame's card landed: its 2 s event onto the clipboard, at the block's start on the first video row.
    pub(crate) fn land_copy_frame(&mut self, media: MediaId) {
        self.clipboard = kt_model::ops::ClipBlock {
            clips: vec![still_event(ClipId(1), media, 0, Tick::ZERO, FRAME_HOLD, None)],
            ..Default::default()
        };
        self.clipboard_media = self.media_of_clipboard();
        let key = self.start.controls.label(crate::controls::Cmd::Paste).to_string();
        self.note(crate::tf!(k::msg::FRAME_COPIED, key));
    }
}

/// The played document with only `video` left in it, as its own picture (D2): no other event, transition, layer or
/// camera, and its track plain (no effects, masks, level or blend), for those still act on the picture where it stands.
fn alone(p: &mut kt_model::Project, video: ClipId) {
    let lane = p.clips.iter().find(|c| c.id == video).map(|c| c.lane);
    p.clips.retain(|c| c.id == video);
    p.transitions.clear();
    p.morphers.clear();
    p.cameras.clear();
    if let Some(t) = lane.and_then(|l| p.track_at_mut(kt_model::LaneKind::Video, l)) {
        t.fx.clear();
        t.fx_bypass.clear();
        t.fx_auto.clear();
        t.fx_in.clear();
        t.masks.clear();
        t.opacity = 1.0;
        t.blend = kt_model::BlendMode::Normal;
    }
}

/// A video event of a still picture: `len` long at `start` on `lane`, with nothing on it.
fn still_event(id: ClipId, media: MediaId, lane: u32, start: Tick, len: Tick, link_group: Option<GroupId>) -> ClipEvent {
    ClipEvent {
        role: None,
        holds: Vec::new(),
        trackers: Vec::new(),
        r#gen: None,
        gen_auto: Vec::new(),
        gen_source: None,
        overrides: Vec::new(),
        geometry: Default::default(),
        geometry_pos: 0,
        geometry_auto: Vec::new(),
        masks: Default::default(),
        id,
        link_group,
        kind: ClipKind::Video,
        lane,
        start,
        duration: len,
        source_in: Tick::ZERO,
        media,
        gain_db: 0.0,
        reversed: false,
        fx: Vec::new(),
        fx_bypass: Vec::new(),
        fx_auto: Vec::new(),
        opacity: 1.0,
        fx_off: false,
        fx_in: Vec::new(),
    }
}
