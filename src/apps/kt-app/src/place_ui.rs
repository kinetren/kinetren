//! controls-preset-look D2: the place commands of a style — a file of the bin onto the timeline at the playhead, on the
//! selected track: as it lands, ending at the playhead, inserted (the tail ripples), overwriting, or on top.
//!
//! One implementation for every tile (rule 17): a key, the card's menu and a card's click all end in
//! `KtApp::place_card`.

use crate::app::KtApp;
use crate::i18n::{k, tr};
use crate::controls::Cmd;
use kt_model::{ClipEvent, ClipId, Command, GroupId, LaneKind, MediaId, Region, RippleScope, RippleTracks};
use kt_time::Tick;

/// How a placed file meets what stands at the playhead.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlaceHow {
    /// Its start at the playhead, over what is there (VEGAS's A, a card's click).
    At,
    /// Its end at the playhead (VEGAS's Shift+A).
    Ending,
    /// Its start at the playhead; an event across the playhead is cut and everything after moves right by its length
    /// (Premiere's `,`, Resolve's F9).
    Insert,
    /// Its start at the playhead; what lies under its span on its tracks is cut away (Premiere's `.`, Resolve's F10).
    Overwrite,
    /// On the top track if its span is free there, else on a new track above it (Resolve's F12).
    OnTop,
}

impl PlaceHow {
    /// The card menu item's published place (live scenarios and tests press it by this name).
    pub fn probe(self) -> &'static str {
        match self {
            PlaceHow::At => "bin.place",
            PlaceHow::Ending => "bin.place.ending",
            PlaceHow::Insert => "bin.place.insert",
            PlaceHow::Overwrite => "bin.place.overwrite",
            PlaceHow::OnTop => "bin.place.on_top",
        }
    }

    /// The ways as the card's menu lists them: the command each is and its name.
    pub const MENU: [(PlaceHow, Cmd, crate::i18n::Key); 5] = [
        (PlaceHow::At, Cmd::PlaceAt, k::controls::cmd::PLACE_AT),
        (PlaceHow::Ending, Cmd::PlaceEnding, k::controls::cmd::PLACE_ENDING),
        (PlaceHow::Insert, Cmd::PlaceInsert, k::controls::cmd::PLACE_INSERT),
        (PlaceHow::Overwrite, Cmd::PlaceOverwrite, k::controls::cmd::PLACE_OVERWRITE),
        (PlaceHow::OnTop, Cmd::PlaceOnTop, k::controls::cmd::PLACE_ON_TOP),
    ];
}

impl KtApp {
    /// A place command: the one selected card of the bin at the playhead, on the selected track (D2).
    pub fn place_selected_card(&mut self, how: PlaceHow) {
        let card = match self.bin_sel.len() {
            1 => self.bin_sel.iter().next().copied(),
            _ => None,
        };
        let Some(id) = card else {
            self.refuse(tr(k::msg::PLACE_ONE_CARD));
            return;
        };
        self.place_card(id, how);
    }

    /// A card's file at the playhead on the selected track, met by `how` (a click, a key or the card's menu).
    pub fn place_card(&mut self, id: MediaId, how: PlaceHow) {
        let at = self.player.transport.playhead();
        let hint = self.place_track();
        self.place_media_how(id, at, hint, how);
    }

    /// The batch of a placement: `added` are the new events' commands (`AddClip`s and what they need), made for a start
    /// at `at`; this lays them out by `how` and applies them as one step.
    pub(crate) fn finish_place(&mut self, mut added: Vec<Command>, at: Tick, how: PlaceHow) -> bool {
        let events: Vec<ClipEvent> =
            added.iter().filter_map(|c| if let Command::AddClip(e) = c { Some(e.clone()) } else { None }).collect();
        let Some(len) = events.first().map(|e| e.duration) else { return self.apply_batch(added) };
        let rows: Vec<(LaneKind, u32)> = events.iter().map(|e| (kt_model::lane_key_of(e.kind), e.lane)).collect();
        // fresh ids past the ones the new events took
        let mut next_clip = events.iter().map(|e| e.id.0 + 1).max().unwrap_or(1).max(self.next_clip_id());
        let mut next_group = events.iter().filter_map(|e| e.link_group).map(|g| g.0 + 1).max().unwrap_or(0).max(self.next_group_id());
        let span = (at, at + len);
        let p = self.model.project();
        let on_rows = |c: &ClipEvent| rows.contains(&(kt_model::lane_key_of(c.kind), c.lane));
        match how {
            PlaceHow::At => {}
            PlaceHow::Ending => {
                let start = Tick((at.0 - len.0).max(self.time_floor()));
                if start.0 > at.0 - len.0 {
                    // longer than the time before the playhead: it starts at the start and ends past the playhead
                    self.note(tr(k::msg::PLACE_ENDS_PAST));
                }
                for c in added.iter_mut() {
                    if let Command::AddClip(e) = c {
                        e.start = start;
                    }
                }
            }
            PlaceHow::Overwrite => {
                let under: Vec<ClipId> =
                    p.clips.iter().filter(|c| on_rows(c) && c.start < span.1 && c.start + c.duration > span.0).map(|c| c.id).collect();
                let mut cmds = match Region::normalized(span.0, span.1) {
                    Some(r) => kt_model::ops::punch_out_of(p, r, &under, &mut next_clip),
                    None => Vec::new(),
                };
                cmds.append(&mut added);
                return self.apply_batch(cmds);
            }
            PlaceHow::OnTop => {
                let mut tracks = Vec::new();
                for e in &events {
                    let lk = kt_model::lane_key_of(e.kind);
                    let busy = p.clips.iter().any(|c| c.kind == e.kind && c.lane == 0 && c.start < span.1 && c.start + c.duration > span.0);
                    if busy && !tracks.contains(&lk) {
                        tracks.push(lk);
                    }
                }
                let mut cmds: Vec<Command> = tracks.iter().map(|kind| Command::InsertTrack { kind: *kind, at: 0 , copy_props_of: None }).collect();
                for c in added.iter_mut() {
                    if let Command::AddClip(e) = c {
                        e.lane = 0;
                    }
                }
                cmds.append(&mut added);
                return self.apply_batch(cmds);
            }
            PlaceHow::Insert => {
                // the events across the playhead on the rows the file lands on are cut there, with their link partners
                // (one new group per old one, as a cut of a selection does)
                let across = |c: &ClipEvent| c.start < at && at < c.start + c.duration;
                let groups: Vec<GroupId> = p.clips.iter().filter(|c| on_rows(c) && across(c)).filter_map(|c| c.link_group).collect();
                let cut: Vec<ClipId> = p
                    .clips
                    .iter()
                    .filter(|c| across(c) && (on_rows(c) || c.link_group.is_some_and(|g| groups.contains(&g))))
                    .map(|c| c.id)
                    .collect();
                let mut group_map = std::collections::HashMap::new();
                let mut cmds = Vec::new();
                for id in cut {
                    let new_group = p.clips.iter().find(|c| c.id == id).and_then(|c| c.link_group).map(|g| {
                        *group_map.entry(g).or_insert_with(|| {
                            next_group += 1;
                            GroupId(next_group - 1)
                        })
                    });
                    cmds.push(Command::Split { id, at, new_id: ClipId(next_clip), new_group });
                    next_clip += 1;
                }
                // the tail moves by the ripple mode's scope, or over the file's own tracks while it is off
                let (scope, band) = self.auto_ripple(&rows).unwrap_or_else(|| {
                    (RippleScope { tracks: RippleTracks::Affected(rows.clone()), refs: false }, self.ripple_band(&rows))
                });
                let after = match self.model.preview(&cmds) {
                    Ok(after) => after,
                    Err(e) => {
                        self.refuse_command(&e);
                        return false;
                    }
                };
                match kt_model::ripple_plan(&after, at, len, &scope, band.as_ref(), self.model.bands()) {
                    Ok(mut plan) => {
                        cmds.append(&mut plan.cmds);
                        cmds.append(&mut added);
                        return self.apply_batch(cmds);
                    }
                    Err(r) => {
                        self.ripple_refused(&r);
                        return false;
                    }
                }
            }
        }
        self.apply_batch(added)
    }
}

