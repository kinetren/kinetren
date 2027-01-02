//! The FX chain window of a clip (a port of ClipFxChainWindow + FxChainEditorWidget):
//! a strip of cards “Media → fx → fx”, a parameter form, an automation
//! strip (diamonds: click = select, drag = move t, double-click = delete),
//! live application via apply_coalesced (one gesture = one undo step, kkt-26.11.29 F6; the token is the session's, `KtApp::end_gestures` cuts it),
//! Cancel = rollback to the state at the moment of opening.

use crate::app::KtApp;
use crate::i18n::{k, tr};
use eframe::egui;
use kt_model::*;

/// Snapshot of one chain at the moment the window was opened: the chain itself, the curves,
/// the slot switches and the master switch.
pub type ChainSnapshot = (ClipId, Vec<FxInstance>, Vec<Vec<kt_model::ParamCurve>>, Vec<bool>, bool);

/// Each member's context boxes (fx-graph v1c).
pub type MemberBoxes = Vec<(ClipId, Vec<crate::widgets::ContextBox>)>;

/// A generator event's source at the window's opening: (event, kind with values, curves, what it hears).
pub type GenBackup = (ClipId, Option<GeneratorKind>, Vec<kt_model::ParamCurve>, Option<kt_model::sources::SourceRef>);

pub struct FxEditor {
    /// Anchor of the window: the event by which it was opened (its id is the window id).
    pub clip: ClipId,
    /// All chains the window shows: the anchor and its link partners
    /// (R.33 item 2 — “for one and the same event with magnetized
    /// tracks you can give all chains at once in one window”).
    pub members: Vec<ClipId>,
    pub picker_query: String,
    /// The MEDIA picker row in the head of “Composition parameters” (R.63 item 12):
    /// the media-type handle has its own search, and it must not be mixed with the effects search —
    /// these are different lists.
    pub inst_query: String,
    /// The state of EACH chain at the moment of opening — “Cancel” rolls back
    /// the whole window, not just the anchor.
    pub backup: Vec<ChainSnapshot>,
    /// Generator values at the moment of opening (R.59, stage 2): for
    /// an event-generator the head of the strip is its SOURCE, and “Cancel”
    /// must return it too, otherwise the window would roll back half of its own
    /// session.
    pub gen_backup: Vec<GenBackup>,
    /// The leading “Geometry” node at the moment of opening (R.62): “Cancel”
    /// returns it too — it is part of the same strip.
    pub geo_backup: Vec<(ClipId, kt_model::EventGeometry, usize, Vec<kt_model::ParamCurve>)>,
    /// The chains' wiring at the moment of opening (fx-graph-dag).
    pub wire_backup: Vec<(ClipId, Vec<kt_model::SlotInputs>)>,
    /// Overrides of the reel instance at the moment of opening (R.63 item 12):
    /// “Composition parameters” moved as the HEAD into this window, so
    /// “Cancel” must return them too — otherwise the window would roll back half
    /// of its own session (the same argument as for the generator and the geometry).
    pub ov_backup: Vec<(ClipId, Vec<kt_model::Override>)>,
    /// The event's masks at the moment of opening (shape-masks): the picture's live in the
    /// Geometry node, a slot's under its parameters — "Cancel" returns them too.
    pub mask_backup: Vec<(ClipId, kt_model::EventMasks)>,
    /// The curve views of the mask lists, per (chain, owner slot; `usize::MAX` — the picture).
    pub mask_views: std::collections::HashMap<(ClipId, usize), crate::automation::AutoView>,
    pub gesture: u64,
    /// What is selected in each chain: an effect slot or the pinned head.
    pub selected: std::collections::HashMap<ClipId, crate::widgets::ChainSel>,
    /// The state of the automation widget for each (chain, slot):
    /// the view, the selected key, the uncommitted time input.
    pub auto_views: std::collections::HashMap<(ClipId, usize), crate::automation::AutoView>,
    /// The Bindings section's lists, cached while the section stands open (t1914,
    /// ui-frame-cost): the key is the model's (instance, revision) — rebuilt when the
    /// model edits or is replaced wholesale, never per frame at rest, and never built
    /// at all while the header stands closed.
    pub(crate) bindings_cache: Option<((u64, u64), Vec<BindRow>, Vec<(ClipId, BindRow)>)>,
    /// The same for the curves of the GENERATOR: the head has no slot index of its own.
    pub gen_views: std::collections::HashMap<ClipId, crate::automation::AutoView>,
    /// Cache of title warnings per frame (item 413).
    pub gen_warn: std::collections::HashMap<ClipId, crate::gen_ui::GenWarn>,
    /// The moment at which the thumbnails of the picker are computed (R.54).
    /// While NOT playing it follows the cursor (it is motionless,
    /// so the picture is stable); during playback it stays
    /// at the last value: recomputing dozens of cells on every clock tick is pointless, and a flickering strip is
    /// worse than a slightly stale one.
    pub preview_t: Option<kt_time::Tick>,
    /// When the window was opened — the misclick guard for decode ORDERS (item 430).
    pub opened_at: std::time::Instant,
    /// What applies after each member's chain (fx-graph v1c): the morpher layers over it and its
    /// track's stage, kept per model revision — finding the layers walks the project.
    pub context: Option<(u64, MemberBoxes)>,
    /// Which event of an A/V pair holds the pair editor's selection (fx-graph D10).
    pub pair_active: Option<ClipId>,
    pub open: bool,
}

/// The left margin of a chain's body in the effects window: past the window's resize edge (8 points).
const BODY_MARGIN: f32 = 10.0;

impl KtApp {
    /// Open the FX window. A window that already shows this chain (through its anchor
    /// or as a partner) is not opened a second time: an A/V pair
    /// has one window for both tracks.
    /// Open the event’s effects window ON THE HEAD, that is, on the form of its
    /// source (R.59, stage 2).
    ///
    /// The former generator and title windows have disappeared: the owner asked to see
    /// the generator as a crumb BEFORE the effects, in the same window. All entry points
    /// (“Generator parameters…” of the event, of the bin card, creation from the
    /// menu) lead here — this action has no second body (rule 17).
    pub fn open_fx_editor_head(&mut self, clip: ClipId) {
        self.open_fx_editor(clip);
        if let Some(ed) = self.fx_editors.iter_mut().find(|e| e.members.contains(&clip)) {
            ed.open = true;
            ed.selected.insert(clip, crate::widgets::ChainSel::Head);
        }
    }

    /// Effects window of a MEDIA generator: the first event on this
    /// media edits it. Values live on the EVENT, so “media parameters” without an
    /// event no longer exist — and one must not stay silent about it (rule
    /// 16): the kind is changed from the bin card, and there is nothing to edit until
    /// the generator is placed on the timeline.
    pub fn open_generator_editor(&mut self, media: MediaId) {
        let Some(kt_model::Source::File(m)) = self.model.project().source(media) else {
            return;
        };
        let path = m.path.clone();
        // not a generator (or a kind newer than this build — a stub): we must NOT stay silent
        if kt_model::parse_gen_path(&path).is_none() {
            self.note(crate::tf!(k::genw::UNKNOWN_KIND, path));
            return;
        }
        // we search in the WORKING VIEW: the window edits what the person sees on
        // the timeline, and events of a foreign (unexpanded) reel are unavailable from here —
        // he reaches them through the reel itself
        let first = self
            .model
            .project()
            .clips
            .iter()
            .find(|c| c.media == media && c.r#gen.is_some())
            .map(|c| c.id);
        match first {
            Some(id) => self.open_fx_editor_head(id),
            None => self.note(tr(k::genw::NO_EVENTS)),
        }
    }

    pub fn open_fx_editor(&mut self, clip: ClipId) {
        if self.fx_editors.iter().any(|e| e.members.contains(&clip)) {
            return;
        }
        let Some(c) = self.model.clip(clip).cloned() else { return };
        let members: Vec<ClipId> = self
            .model
            .project()
            .clips
            .iter()
            .filter(|m| m.id == clip || (c.link_group.is_some() && m.link_group == c.link_group))
            // the anchor first, then by view and id — the order is stable
            .map(|m| (m.id != clip, m.kind == ClipKind::Audio, m.id.0, m.id))
            .collect::<std::collections::BTreeSet<_>>()
            .into_iter()
            .map(|(_, _, _, id)| id)
            .collect();
        self.gesture_counter += 1;
        let backup = members
            .iter()
            .filter_map(|id| self.model.clip(*id))
            .map(|m| (m.id, m.fx.clone(), m.fx_auto.clone(), m.fx_bypass.clone(), m.fx_off))
            .collect();
        let wire_backup = members
            .iter()
            .filter_map(|id| self.model.clip(*id))
            .map(|m| (m.id, m.fx_in.clone()))
            .collect();
        let gen_backup = members
            .iter()
            .filter_map(|id| self.model.clip(*id))
            .map(|m| (m.id, m.r#gen.clone(), m.gen_auto.clone(), m.gen_source))
            .collect();
        let geo_backup = members
            .iter()
            .filter_map(|id| self.model.clip(*id))
            .map(|m| (m.id, m.geometry, m.geometry_pos, m.geometry_auto.clone()))
            .collect();
        let ov_backup = members
            .iter()
            .filter_map(|id| self.model.clip(*id))
            .map(|m| (m.id, m.overrides.clone()))
            .collect();
        let mask_backup = members
            .iter()
            .filter_map(|id| self.model.clip(*id))
            .map(|m| (m.id, m.masks.clone()))
            .collect();
        // an event-generator with an empty chain has nothing to choose but
        // the head: `Fx(0)` on an empty chain would show emptiness. For a reel
        // INSTANCE the head is “Composition parameters” (R.63 item 12), and
        // the rule is the same.
        let doc = self.model.doc_arc();
        let selected = members
            .iter()
            .filter_map(|id| self.model.clip(*id))
            .map(|m| {
                let has_head = m.r#gen.is_some() || doc.sequence(m.media).is_some();
                let sel = if m.fx.is_empty() && has_head {
                    crate::widgets::ChainSel::Head
                } else {
                    crate::widgets::ChainSel::Fx(m.fx.len().saturating_sub(1))
                };
                (m.id, sel)
            })
            .collect();
        self.fx_editors.push(FxEditor {
            clip,
            members,
            picker_query: String::new(),
            inst_query: String::new(),
            backup,
            wire_backup,
            gen_backup,
            geo_backup,
            ov_backup,
            mask_backup,
            mask_views: std::collections::HashMap::new(),
            gesture: self.gesture_counter,
            selected,
            auto_views: std::collections::HashMap::new(),
            bindings_cache: None,
            gen_views: std::collections::HashMap::new(),
            gen_warn: std::collections::HashMap::new(),
            preview_t: None,
            opened_at: std::time::Instant::now(),
            context: None,
            pair_active: None,
            open: true,
        });
    }

    pub(crate) fn set_fx_coalesced(&mut self, clip: ClipId, fx: Vec<FxInstance>, gesture: u64) {
        self.apply_coalesced(Command::SetFx { id: clip, fx }, gesture);
    }

    /// Automation curves: the same gesture as SetFx — one undo step
    /// per window session.
    pub(crate) fn set_fx_auto_coalesced(
        &mut self,
        clip: ClipId,
        mut auto: Vec<Vec<kt_model::ParamCurve>>,
        gesture: u64,
    ) {
        while auto.last().is_some_and(|v| v.is_empty()) {
            auto.pop(); // the tail without curves is not serialized needlessly
        }
        self.apply_coalesced(Command::SetFxAuto { id: clip, auto }, gesture);
    }

    pub fn draw_fx_editors(&mut self, ctx: &egui::Context) {
        let mut editors = std::mem::take(&mut self.fx_editors);
        for ed in &mut editors {
            self.draw_one_fx_editor(ctx, ed);
        }
        // the window is closed — counting its cells is no longer needed (R.54): everything
        // still in the thumbnail queue is dropped by a generation change
        if editors.iter().any(|e| !e.open) {
            self.fx_thumbs.bump_generation();
            // the last window that renders scene cells closed: its sources close (chain-everywhere)
            if editors.iter().all(|e| !e.open) && self.morph_editors.is_empty() && self.transition_editors.is_empty() {
                self.fx_thumbs.forget_scene();
            }
        }
        editors.retain(|e| e.open);
        self.fx_editors = editors;
    }

    #[allow(clippy::too_many_lines)]
    fn draw_one_fx_editor(&mut self, ctx: &egui::Context, ed: &mut FxEditor) {
        // hints from the ui closures (there `self` is busy) go to the frame accumulator,
        // then into hover_hint: there are no popups (item 14 of round 8)
        let mut hover_out: Option<String> = None;
        // the right-click target in the chain strip (item 363): the strip is a widget,
        // it knows nothing about KtApp, and it hands the target outward
        let mut panel_pick: Option<crate::ctx_menu::PanelTarget> = None;
        // a source dot dragged out of a graph: the pick of its event's slot (second-source-input D4)
        let mut src_pick: Option<crate::source_ui::SourcePick> = None;
        // a source box's name double clicked: that source is selected after the window
        let mut src_show: Option<(kt_model::sources::SourceRef, bool)> = None;
        // the window lives as long as at least one of its chains is alive
        ed.members.retain(|id| self.model.clip(*id).is_some());
        // Publication (R.59, stage 3): the document is cloned ONCE per
        // drawing of the window — `publish_ctx` is called for each carrier, and
        // cloning the project per row would be an allocation in the drawing path.
        let pub_doc = self.model.doc_arc();
        // edits to the composition handles are applied AFTER the drawing, by the window’s
        // token — inside the ui closure `self` is busy with a borrow
        let mut inst_ops: Vec<kt_model::Command> = Vec::new();
        // formula rejection — an error in the status line (R.67, rule 16)
        let mut auto_error: Option<String> = None;
        let Some(anchor) = self.model.clip(ed.clip).cloned() else {
            ed.open = false;
            return;
        };
        // presets: we show only those that are legal for THIS kind
        // of event (compatibility is computed from the effects registry)
        let is_audio_anchor = anchor.kind == ClipKind::Audio;
        let preset_rows: Vec<crate::user_store::PresetRow> = self
            .presets
            .rows()
            .iter()
            .filter(|r| if is_audio_anchor { r.audio_ok } else { r.video_ok })
            .cloned()
            .collect();
        // the state of the library is reported ONCE per window session: the file
        // is broken, the file is newer than us, some entries did not parse
        if !self.presets_reported {
            self.presets_reported = true;
            if self.presets.is_broken() {
                self.note(tr(k::msg::PRESETS_BROKEN));
            }
            if self.presets.is_readonly() {
                self.note(tr(k::msg::PRESETS_READONLY));
            }
            let skipped = self.presets.skipped();
            if skipped > 0 {
                self.note(format!("{} {skipped}", tr(k::msg::PRESETS_SKIPPED)));
            }
            let gone = self.presets.gone().join(", ");
            if !gone.is_empty() {
                self.note(crate::tf!(k::msg::PRESETS_GONE_ROWS, gone));
            }
        }
        let mut preset_save: Option<kt_model::ops::FxChainBlock> = None;
        let mut preset_action: Option<crate::widgets::PresetAction> = None;
        // cameras for the Pan3d combo (R.29): id + caption
        let cameras: Vec<(u64, String)> = self
            .model
            .project()
            .cameras
            .iter()
            .map(|c| {
                (c.id.0, if c.name.is_empty() { format!("C{}", c.id.0) } else { c.name.clone() })
            })
            .collect();
        // the event by name; its number is in the body (`v26.10` W3)
        let name = self.event_name(ed.clip);
        let title = match ed.members.len() {
            0 | 1 => crate::tf!(k::fx::TITLE, name),
            2 => crate::tf!(k::fx::TITLE_PAIR, name),
            _ => crate::tf!(k::fx::TITLE_GROUP, name),
        };
        let playhead = self.player.transport.playhead();
        let wand_follow = self.player.wand_follow();
        let project_fps = self.model.project().settings.fps;
        // the buffers live in the application; we hand them to the window for the duration of the frame,
        // so as not to hold &mut self inside the ui closure
        // a press of “paste envelope”: the target address is put here
        let mut paste_req = false;
        let mut paste_target: Option<(ClipId, usize)> = None;
        let mut fx_clip = self.fx_clipboard.clone();
        // what the window edited during the frame: applied AFTER the drawing
        struct Edited {
            clip: ClipId,
            fx: Option<Vec<FxInstance>>,
            auto: Option<Vec<Vec<kt_model::ParamCurve>>>,
            bypass: Option<Vec<bool>>,
            /// The chain's wiring (fx-graph-dag): its slots go with it as one step of their own.
            fx_in: Option<Vec<kt_model::SlotInputs>>,
            /// The slots moved: where each of the model's slots went (found-defects 906).
            to: Option<kt_model::slot_addr::SlotMap>,
            off: Option<bool>,
            /// Generator values of the event (R.59, stage 2) — `SetClipGen`.
            r#gen: Option<GeneratorKind>,
            /// Its curves — `SetClipGenAuto`.
            gen_auto: Option<Vec<kt_model::ParamCurve>>,
            /// A title preset sets EVERYTHING at once — and this is its OWN history step.
            own_step: bool,
            /// “Apply to all”: `ApplyGenToAll`, one history step.
            apply_all: bool,
            /// Change of the generator KIND: a property of the media, its own history step.
            switch_kind: Option<GeneratorKind>,
            /// What a reactive generator hears — `SetClipGenSource`.
            gen_source: Option<Option<kt_model::sources::SourceRef>>,
            /// The leading “Geometry” node, its position and curves (R.62) —
            /// `SetGeometry`, the same history step as the chain.
            geometry: Option<(kt_model::EventGeometry, usize, Vec<kt_model::ParamCurve>)>,
        }
        let mut edits: Vec<Edited> = Vec::new();
        let mut revert = false;
        let mut lead_refused = false;
        // a gesture the graph refused, in words (fx-graph-dag D8)
        let mut graph_refused: Option<String> = None;
        // the key whose "Analyze" was pressed (chroma-key-upgrade D7)
        let mut analyze: Option<crate::key_analyze::KeyOwner> = None;
        // the mask lists' requests (shape-masks): applied after the window, under its gesture
        let mut mask_ops: Vec<(crate::maskctl::MaskOwner, Option<Vec<kt_model::Mask>>, crate::masks::ListOut)> =
            Vec::new();
        // the slot masks after a reorder / removal in the strip: they move with their slots
        let mut slot_masks: Vec<(ClipId, Vec<Vec<kt_model::Mask>>)> = Vec::new();
        let mask_editing = self.mask_ctl.as_ref().map(|e| (e.owner, e.mask));
        let mask_armed = self.mask_ctl.as_ref().map(|e| (e.owner, e.tool));
        // the mini-timeline of the automation widget moves the MAIN cursor
        let mut seek: Option<kt_time::Tick> = None;
        let frame_step = 90_000 / self.model.project().settings.fps.max(1) as i64;
        // the window of the main timeline: the automation graph shows the same
        // thing until the lock is released (R.38 item 14)
        let tl_view = self.tl_view();
        // the axis lock is one for the whole program (R.40 item 15)
        let axis_linked = self.auto_axis_linked;
        let dflt_shape = self.model.doc().settings.default_shape;
        let mut axis_req = crate::automation::AxisReq::default();
        // “places: N” of the generator and the path of the scrolling text are computed BEFORE
        // drawing: inside the ui closure `&mut self` is already busy, and the places counter
        // walks the tree linearly, so there is no point computing it per frame
        let uses_of = self.media_uses();
        let frame_size = {
            let st = &self.model.project().settings;
            (st.width, st.height)
        };
        let mut open = ed.open;
        let members = ed.members.clone();
        let rev = self.model.revision();
        if ed.context.as_ref().is_none_or(|(r, _)| *r != rev) {
            let p = self.model.project();
            let boxes = members
                .iter()
                .filter_map(|id| p.clips.iter().find(|c| c.id == *id))
                .map(|c| (c.id, context_of(p, c)))
                .collect();
            ed.context = Some((rev, boxes));
        }
        let ctx_boxes: Vec<(ClipId, Vec<crate::widgets::ContextBox>)> =
            ed.context.as_ref().map(|c| c.1.clone()).unwrap_or_default();
        let mut open_ctx: Option<crate::widgets::ContextTarget> = None;
        let mut viewer_req: Option<Option<crate::node_editor::Viewer>> = None;
        // ---- context of picker thumbnails (R.54, item 432) -------------------
        // WYSIWYG: the cell shows exactly what will result after the click, at the cursor's
        // moment inside the event (frozen while playing).
        let pv_t = {
            let want = anchor
                .start
                .0
                .max(playhead.0 - playhead.0.rem_euclid(frame_step))
                .min((anchor.start.0 + anchor.duration.0 - 1).max(anchor.start.0));
            if self.player.transport.is_playing() {
                *ed.preview_t.get_or_insert(kt_time::Tick(want))
            } else {
                let t = kt_time::Tick(want);
                ed.preview_t = Some(t);
                t
            }
        };
        // The cell is the REAL frame (chain-everywhere, the owner 2026-11-14: "NOWHERE IS IT ACCEPTABLE
        // for effects to be applied past the chain"): the project the player plays at this moment,
        // the candidate at the tail of the anchor's chain, its track soloed — the event's placement,
        // the slots in front, a stream history, the track's and a reel's stages run as after the
        // click. Before the misclick guard nothing is opened and the cells are Loading (item 430).
        let decode_ok = crate::fx_thumbs::decode_orders_allowed(ed.opened_at.elapsed());
        let scene = crate::fx_thumbs::Scene {
            project: self.player.project(),
            rev: self.scene_rev(),
            place: crate::fx_thumbs::Place::Clip(anchor.id),
            t: pv_t,
            base: self.project_path.as_ref().and_then(|p| p.parent()).map(|p| p.to_path_buf()),
            index_db: self.cache_folder(),
            wand: Some(self.player.wand_follow().paths.clone()),
        };
        let mut pv = crate::fx_thumbs::PickerCtx::for_scene(&self.fx_thumbs, scene, decode_ok);
        // the Bindings section's removals, applied after the body (property-system)
        let mut binding_ops: Vec<BindOp> = Vec::new();
        // There is one scroll — of the BODY (`window_body`): the outer `vscroll` of the window
        // would scroll the action buttons too, and “Done” went past the bottom
        // edge (R.67, found by the live scenario `curves`). The window height
        // is the same as before — the body itself leaves room for the buttons.
        let shown = crate::window_shell::Shell::new(
            egui::Id::new(("fx", ed.clip)),
            title,
            crate::window_shell::Kind::Tool,
        )
            .detachable("fx")
            // 520 high, as before the node graph (fx-graph v1b-live, found-defects 810): 600 put the
            // window's buttons over the timeline's first rows, and a click on a track closed it. The
            // Bindings section shows at the stand size at this height BY ITS PLACE: with the anchor's
            // own form, after its masks and before its curve block (the re-review's must-fix 2 — the
            // first shape stood at the body's end, below the fold; a 560 default tried here first and
            // was withdrawn: the pair editor's fit-to-room canvas grew over the wire-drop picker's
            // anchor and the node editor tests' branch picker lost its cells)
            .size([580.0, 520.0], [460.0, 320.0])
            .remember("fx")
            .probe("win.fx")
            .show(ctx, |ui| {
                crate::widgets::window_body(ui, |ui| {
                // ---- THE PAIR'S ONE EDITOR (fx-graph D10): an event and its linked audio as one
                // graph, the picture's lane over the sound's, a device's halves one node; the
                // members' sections below keep their forms
                let mut pair_out: std::collections::HashMap<ClipId, PairOut> = std::collections::HashMap::new();
                if let Some((vid, aid)) = pair_of(&self.model, &members, &pub_doc)
                    && let (Some(v), Some(a)) = (self.model.clip(vid).cloned(), self.model.clip(aid).cloned())
                {
                    let (mut vf, mut vb, mut va, v_lp) = spliced(&v);
                    let (af, ab, aa, _) = spliced(&a);
                    let mut links = strip_links(&v);
                    links.extend(kt_model::fx_strip::links_of(&a.fx_in, af.len(), vf.len()));
                    // what each event held: a side whose vectors did not change sends nothing (the
                    // other side's edit would come back through it — the model mirrors a device)
                    let before = [(vf.clone(), vb.clone(), va.clone()), (af.clone(), ab.clone(), aa.clone())];
                    let n_v = vf.len();
                    let n_a = af.len();
                    let v_sel = splice_sel(*ed.selected.get(&vid).unwrap_or(&crate::widgets::ChainSel::Fx(0)), v_lp);
                    let a_sel = *ed.selected.get(&aid).unwrap_or(&crate::widgets::ChainSel::Fx(0));
                    let mut sel = match (ed.pair_active == Some(aid), a_sel, v_sel) {
                        (true, crate::widgets::ChainSel::Fx(i), _) => crate::widgets::ChainSel::Fx(n_v + i),
                        (_, _, crate::widgets::ChainSel::Fx(i)) => crate::widgets::ChainSel::Fx(i),
                        _ => crate::widgets::ChainSel::Fx(0),
                    };
                    vf.extend(af);
                    vb.extend(ab);
                    va.extend(aa);
                    let mut lanes: Vec<u8> = std::iter::repeat_n(0, n_v).chain(std::iter::repeat_n(1, n_a)).collect();
                    let (mut v_on, mut a_on) = (!v.fx_off, !a.fx_off);
                    let boxes = |id: ClipId, lane: u8| -> Vec<crate::widgets::ContextBox> {
                        ctx_boxes
                            .iter()
                            .find(|(c, _)| *c == id)
                            .map(|(_, b)| b.iter().cloned().map(|mut b| { b.lane = lane; b }).collect())
                            .unwrap_or_default()
                    };
                    let mut context = boxes(vid, 0);
                    context.extend(boxes(aid, 1));
                    let mut query = std::mem::take(&mut ed.picker_query);
                    let ch = crate::node_editor::chain_graph(
                        ui,
                        ("fxpair", vid.0),
                        crate::widgets::ChainEdit {
                            fx: &mut vf,
                            bypass: &mut vb,
                            auto: &mut va,
                            selected: &mut sel,
                            master_on: &mut v_on,
                            head: None,
                            presets: crate::widgets::ChainPresets {
                                rows: &preset_rows,
                                save: &mut preset_save,
                                action: &mut preset_action,
                            },
                            context,
                            keys: Vec::new(),
                            lane_of: Some(&mut lanes),
                            master2: Some(&mut a_on),
                            links: &mut links,
                            viewer: true,
                                                deep: pub_doc.settings.precision.is_deep(),
},
                        crate::fx_registry::PickKinds::Both,
                        &mut query,
                        &mut fx_clip,
                        v.source_in,
                        &mut hover_out,
                        &mut crate::widgets::ChainCtx {
                            chain: vid,
                            picked: &mut panel_pick,
                            sources: Some(&crate::source_ui::ReelSources {
                                project: &pub_doc,
                                row: Some((kt_model::lane_key_of(v.kind), v.lane)),
                            }),
                            sound_home: None,
                        },
                        Some(&mut pv),
                    );
                    src_show = src_show.or(ch.show_source);
                    // the pair's virtual index: the video's spliced part (the lead no slot), then the audio's
                    if let Some(i) = ch.pick_source {
                        let sound = lanes.get(i).copied().unwrap_or(0) == 1;
                        let (owner, slot) = if i < n_v {
                            (vid, match v_lp {
                                Some(lp) if i > lp => Some(i - 1),
                                Some(lp) if i == lp => None,
                                _ => Some(i),
                            })
                        } else {
                            (aid, Some(i - n_v))
                        };
                        if let Some(slot) = slot {
                            src_pick = Some(crate::source_ui::SourcePick { owner: crate::source_ui::PickOwner::Clip(owner), slot, sound });
                        }
                    }
                    ed.picker_query = query;
                    if let Some(t) = ch.open {
                        open_ctx = Some(t);
                    }
                    match ch.viewer {
                        // the pair's virtual index: the video's spliced part, then the audio's
                        Some(Some(i)) if i < n_v => viewer_req = Some(Some(viewer_of(&v, i, v_lp))),
                        Some(Some(i)) => viewer_req = Some(Some(viewer_of(&a, i - n_v, None))),
                        Some(None) => viewer_req = Some(None),
                        None => {}
                    }
                    // a right click on a sound node addresses the audio event's slot
                    if let Some(crate::ctx_menu::PanelTarget::FxSlot { chain, slot }) = panel_pick
                        && chain == vid
                        && slot >= n_v
                    {
                        panel_pick = Some(crate::ctx_menu::PanelTarget::FxSlot { chain: aid, slot: slot - n_v });
                    }
                    // split back by lane; the selection to its event
                    let mut out_v = PairOut::new(v_on);
                    let mut out_a = PairOut::new(a_on);
                    let mut active = vid;
                    for (i, ((f, b), c)) in vf.into_iter().zip(vb).zip(va).enumerate() {
                        let sound = lanes.get(i).copied().unwrap_or(0) == 1;
                        if sel == crate::widgets::ChainSel::Fx(i) {
                            active = if sound { aid } else { vid };
                        }
                        let out = if sound { &mut out_a } else { &mut out_v };
                        if sel == crate::widgets::ChainSel::Fx(i) {
                            out.sel = crate::widgets::ChainSel::Fx(out.fx.len());
                        }
                        out.fx.push(f);
                        out.bypass.push(b);
                        out.auto.push(c);
                    }
                    if active == aid {
                        out_v.sel = v_sel;
                    } else {
                        out_a.sel = a_sel;
                    }
                    ed.pair_active = Some(active);
                    out_v.w = kt_model::fx_strip::wiring_of(&links, &lanes, 0);
                    out_a.w = kt_model::fx_strip::wiring_of(&links, &lanes, 1);
                    if let Some(why) = ch.refused.clone() {
                        graph_refused = Some(why);
                    }
                    // what changed, per event (an equal command is no edit: both may send)
                    for (out, base, on0, n0, is_v) in [(&mut out_v, 0usize, !v.fx_off, n_v, true), (&mut out_a, n_v, !a.fx_off, n_a, false)] {
                        let was = &before[usize::from(!is_v)];
                        out.ch.fx = ch.fx && out.fx != was.0;
                        out.ch.bypass = ch.bypass && out.bypass != was.1;
                        out.ch.auto = ch.auto && out.auto != was.2;
                        out.ch.master = out.master != on0;
                        out.ch.wires = ch.wires;
                        out.ch.from = ch.from.as_ref().map(|f| {
                            let mine = |id: &usize| (base..base + n0).contains(id);
                            (0..f.len())
                                .filter(|k| (lanes[*k] == 1) != is_v)
                                .map(|k| f[k].filter(|id| mine(id)).map(|id| id - base))
                                .collect()
                        });
                    }
                    pair_out.insert(vid, out_v);
                    pair_out.insert(aid, out_a);
                    ui.separator();
                }
                // no strip beside a chain's body (`v26.10` T8), and a margin past the window's resize edge: a
                // curve's first key stands at the graph's left edge, and the edge took its click
                let (indent, vline) = (ui.spacing().indent, ui.visuals().indent_has_left_vline);
                ui.spacing_mut().indent = BODY_MARGIN;
                ui.visuals_mut().indent_has_left_vline = false;
                for (n, id) in members.iter().enumerate() {
                    let Some(clip) = self.model.clip(*id).cloned() else { continue };
                    let mut fx = clip.fx.clone();
                    let mut bypass = clip.fx_bypass.clone();
                    bypass.resize(fx.len(), false);
                    let mut auto = clip.fx_auto.clone();
                    auto.resize(fx.len(), Vec::new());
                    // The LEADING “Geometry” node (R.62) is
                    // spliced into the strip at its own position,
                    // like Pan/Crop in Vegas: it is dragged, not deleted, and the same node
                    // is added from the catalog. In the model it is a field of the event,
                    // not a slot: slot indices and curve addresses do not move because of it.
                    // The splice lives ONLY inside the strip call: outward,
                    // slot indices stay raw (curve addresses, publication and the context
                    // menu are addressed by them), and choosing the node is its own variant
                    // `ChainSel::Lead`.
                    let lead_pos0 =
                        (clip.kind == ClipKind::Video).then(|| clip.geometry_pos.min(fx.len()));
                    let mut lead_pos = lead_pos0.unwrap_or(0);
                    let mut lead_node = clip.geometry.node();
                    let mut lead_auto = clip.geometry_auto.clone();
                    let mut lead_rule = clip.geometry.rule;
                    let mut chain_on = !clip.fx_off;
                    let mut wiring = clip.fx_in.clone();
                    let mut slots_to: Option<kt_model::slot_addr::SlotMap> = None;
                    // HEAD of the strip (R.59, stage 2): for an event-generator
                    // it is its SOURCE, the first crumb before the effects —
                    // exactly as the owner asked. The values are edited right here,
                    // in this same window; the generator has no window of its own any more.
                    let mut gen_kind = clip.r#gen.clone();
                    let mut gen_auto = clip.gen_auto.clone();
                    let mut gen_edit = crate::gen_ui::GenEdit::default();
                    let mut ch = crate::widgets::ChainChanged::default();
                    let mut params_changed = crate::widgets::ParamsChanged::default();
                    // the event's number, unobtrusive, after the kind (`v26.10` W3)
                    let mut head = egui::text::LayoutJob::default();
                    let font = egui::TextStyle::Button.resolve(ui.style());
                    let kind = if clip.kind == ClipKind::Audio { tr(k::fx::KIND_AUDIO) } else { tr(k::fx::KIND_VIDEO) };
                    head.append(kind, 0.0, egui::TextFormat::simple(font, ui.visuals().text_color()));
                    let small = egui::TextStyle::Small.resolve(ui.style());
                    head.append(&format!("#{}", id.0), 8.0, egui::TextFormat::simple(small, ui.visuals().weak_text_color()));
                    // collapsing per chain: a pair shows both, and the extra one can be
                    // collapsed (“one can give the option of hide/toggle”)
                    egui::CollapsingHeader::new(head)
                        .id_salt(("fxgrp", id.0))
                        .default_open(n == 0 || members.len() <= 2)
                        .show(ui, |ui| {
                            ui.spacing_mut().indent = indent;
                            ui.visuals_mut().indent_has_left_vline = vline;
                            // the selected slot and the search row are taken into
                            // local variables: otherwise two fields of the same
                            // `ed` would be borrowed at the same time
                            let mut sel_slot =
                                *ed.selected.get(id).unwrap_or(&crate::widgets::ChainSel::Fx(0));
                            // there is no head — nothing to choose it with: for an event without
                            // a generator it is not drawn at all
                            if gen_kind.is_none()
                                && !pub_doc.sequence(clip.media).is_some()
                                && sel_slot == crate::widgets::ChainSel::Head
                            {
                                sel_slot = crate::widgets::ChainSel::Fx(0);
                            }
                            if lead_pos0.is_none() && sel_slot == crate::widgets::ChainSel::Lead {
                                sel_slot = crate::widgets::ChainSel::Fx(0);
                            }
                            // COMPOSITION PARAMETERS — the HEAD of the strip (R.63
                            // item 12), not a button of its own and not a window of its own:
                            // “they can be placed in the same fx-chain for
                            // convenience” (the owner). There is one door, and it is there,
                            // where the generator’s head is.
                            let is_nest = pub_doc.sequence(clip.media).is_some();
                            let mut query = std::mem::take(&mut ed.picker_query);
                            let head_slot = match (gen_kind.as_ref(), is_nest) {
                                (Some(g), _) => Some(crate::widgets::HeadSlot {
                                    label: crate::tf!(
                                        k::genw::HEAD,
                                        crate::gen_ui::kind_name(g)
                                    ),
                                    // the source has no switch: switched off, it
                                    // would leave the event with no picture at all
                                    on: None,
                                    hint: tr(k::genw::HEAD_HINT),
                                    color: crate::theme::ACCENT,
                                }),
                                // a reel INSTANCE of a generator source has none,
                                // but the handles declared by the reel are there —
                                // and they live exactly here (R.63 item 12).
                                //
                                // The caption is the NAME OF THE REEL, not
                                // “Composition parameters”: a long string covered
                                // the strip, and the accent color on
                                // selection gave a “long blue rectangle”
                                // (the owner, R.67 item 8). The color is as for a slot;
                                // the full name is in the status-line hint.
                                (None, true) => Some(crate::widgets::HeadSlot {
                                    label: format!(
                                        "{} {}",
                                        crate::icons::PIN,
                                        pub_doc
                                            .sequence(clip.media)
                                            .map(|s| crate::i18n::reel_display_name(&s.name)
                                                .into_owned())
                                            .unwrap_or_else(|| tr(k::pubp::INST_TITLE).to_string())
                                    ),
                                    on: None,
                                    hint: tr(k::pubp::INST_OPEN),
                                    color: ui.visuals().text_color(),
                                }),
                                (None, false) => None,
                            };
                            // splice of the leading node at its position + conversion of the choice
                            // into strip indices
                            let (mut fx_s, mut bypass_s, mut auto_s) =
                                (fx.clone(), bypass.clone(), auto.clone());
                            let mut sel_s = sel_slot;
                            let mut links_s = strip_links(&clip);
                            let mut w_s;
                            if let Some(lp) = lead_pos0 {
                                let lp = lp.min(fx_s.len());
                                fx_s.insert(lp, lead_node.clone());
                                bypass_s.insert(lp, false);
                                auto_s.insert(lp, lead_auto.clone());
                                sel_s = match sel_slot {
                                    crate::widgets::ChainSel::Fx(i) => {
                                        crate::widgets::ChainSel::Fx(if i >= lp {
                                            i + 1
                                        } else {
                                            i
                                        })
                                    }
                                    crate::widgets::ChainSel::Lead => {
                                        crate::widgets::ChainSel::Fx(lp)
                                    }
                                    other => other,
                                };
                            }
                            ch = if let Some(o) = pair_out.remove(id) {
                                // drawn above by the pair's editor (fx-graph D10)
                                fx_s = o.fx;
                                bypass_s = o.bypass;
                                auto_s = o.auto;
                                sel_s = o.sel;
                                chain_on = o.master;
                                w_s = o.w;
                                o.ch
                            } else {
                                let ch = crate::node_editor::chain_graph(
                                ui,
                                ("fxchain", id.0),
                                crate::widgets::ChainEdit {
                                    fx: &mut fx_s,
                                    bypass: &mut bypass_s,
                                    auto: &mut auto_s,
                                    selected: &mut sel_s,
                                    master_on: &mut chain_on,
                                    head: head_slot,
                                    presets: crate::widgets::ChainPresets {
                                        rows: &preset_rows,
                                        save: &mut preset_save,
                                        action: &mut preset_action,
                                    },
                                    context: ctx_boxes
                                        .iter()
                                        .find(|(c, _)| c == id)
                                        .map(|(_, b)| b.clone())
                                        .unwrap_or_default(),
                                    keys: Vec::new(),
                        lane_of: None,
                        master2: None,
                                    links: &mut links_s,
                        viewer: true,
                                                                deep: pub_doc.settings.precision.is_deep(),
},
                                clip.kind == ClipKind::Audio,
                                &mut query,
                                &mut fx_clip,
                                clip.source_in,
                                &mut hover_out,
                                &mut crate::widgets::ChainCtx {
                                    chain: *id,
                                    picked: &mut panel_pick,
                                    sources: Some(&crate::source_ui::ReelSources {
                                        project: &pub_doc,
                                        row: Some((kt_model::lane_key_of(clip.kind), clip.lane)),
                                    }),
                                    sound_home: None,
                                },
                                // an audio chain has no pictures: an audio thumbnail cannot be drawn
                                // (the owner’s decision)
                                if clip.kind == ClipKind::Audio { None } else { Some(&mut pv) },
                            );
                                w_s = kt_model::fx_strip::wiring_of(&links_s, &vec![0; links_s.len()], 0);
                                src_show = src_show.or(ch.show_source);
                                // the strip's slot in the model's numbers: the spliced lead is no slot
                                if let Some(i) = ch.pick_source {
                                    let slot = match lead_pos0 {
                                        Some(lp) if i == lp => None,
                                        Some(lp) if i > lp => Some(i - 1),
                                        _ => Some(i),
                                    };
                                    if let (Some(slot), Some((_, sound))) = (slot, fx_s.get(i).and_then(crate::source_ui::declared)) {
                                        src_pick = Some(crate::source_ui::SourcePick {
                                            owner: crate::source_ui::PickOwner::Clip(*id),
                                            slot,
                                            sound,
                                        });
                                    }
                                }
                                ch
                            };
                            if let Some(why) = ch.refused.clone() {
                                graph_refused = Some(why);
                            }
                            ed.picker_query = query;
                            if let Some(t) = ch.open {
                                open_ctx = Some(t);
                            }
                            match ch.viewer {
                                Some(Some(i)) => viewer_req = Some(Some(viewer_of(&clip, i, lead_pos0))),
                                Some(None) => viewer_req = Some(None),
                                None => {}
                            }
                            // the slots' ADDRESSES follow them (found-defects 906): the strip's move in the
                            // model's numbers (the lead is no slot there), and the views kept per slot
                            slots_to = ch.from.as_ref().map(|from| {
                                let li = fx_s.iter().position(|f| f.is_lead_geometry());
                                let raw = |o: usize| match lead_pos0 {
                                    Some(lp) if o == lp => None,
                                    Some(lp) if o > lp => Some(o - 1),
                                    _ => Some(o),
                                };
                                let was: Vec<Option<usize>> =
                                    from.iter().enumerate().filter(|(k, _)| Some(*k) != li).map(|(_, f)| f.and_then(raw)).collect();
                                kt_model::slot_addr::map_of(&was, fx.len())
                            });
                            if let Some(to) = &slots_to {
                                move_views(&mut ed.auto_views, *id, to);
                                move_views(&mut ed.mask_views, *id, to);
                            }
                            // the SLOT MASKS follow their slots (shape-masks): the same move /
                            // removal in the strip's own indices (the lead spliced in, empty)
                            if let Some(from) = ch.from.as_ref()
                                && !clip.masks.slots.is_empty()
                            {
                                let mut was: Vec<Vec<kt_model::Mask>> =
                                    (0..fx.len()).map(|i| clip.masks.slot(i).to_vec()).collect();
                                if let Some(lp) = lead_pos0 {
                                    was.insert(lp.min(was.len()), Vec::new());
                                }
                                let mut ms: Vec<Vec<kt_model::Mask>> =
                                    from.iter().map(|f| f.and_then(|i| was.get(i).cloned()).unwrap_or_default()).collect();
                                if let Some(li) = fx_s.iter().position(|f| f.is_lead_geometry())
                                    && li < ms.len()
                                {
                                    ms.remove(li);
                                }
                                slot_masks.push((*id, ms));
                            }
                            // the leading node is UNSTUCK back: the
                            // model gets the raw chain and, separately,
                            // the node with its position and curves. The cross on it is a refusal (rule 16):
                            // the node stays in the model, the person gets an error.
                            if lead_pos0.is_some() {
                                let n_s = fx_s.len();
                                match fx_s.iter().position(|f| f.is_lead_geometry()) {
                                    Some(li) => {
                                        w_s = unsplice(w_s, n_s, Some(li));
                                        lead_node = fx_s.remove(li);
                                        if li < bypass_s.len() {
                                            bypass_s.remove(li);
                                        }
                                        if li < auto_s.len() {
                                            lead_auto = auto_s.remove(li);
                                        }
                                        lead_pos = li;
                                        sel_s = match sel_s {
                                            crate::widgets::ChainSel::Fx(j) if j == li => {
                                                crate::widgets::ChainSel::Lead
                                            }
                                            crate::widgets::ChainSel::Fx(j) if j > li => {
                                                crate::widgets::ChainSel::Fx(j - 1)
                                            }
                                            other => other,
                                        };
                                    }
                                    None => lead_refused = true,
                                }
                            }
                            wiring = w_s;
                            fx = fx_s;
                            bypass = bypass_s;
                            auto = auto_s;
                            sel_slot = sel_s;
                            ed.selected.insert(*id, sel_slot);
                            // ---- HEAD OF THE INSTANCE: composition
                            // parameters (R.63 item 12) — the same form
                            // that lived in its own window, now in the same FX window
                            if sel_slot == crate::widgets::ChainSel::Head && is_nest {
                                let hc = crate::pubparam::InstHeadCtx {
                                    doc: &pub_doc,
                                    inst: &clip,
                                    seq: clip.media,
                                    playhead,
                                    tl_view,
                                    axis_linked,
                                };
                                // the automation view of the head is its own;
                                // a generator reel instance does not have one,
                                // so the map `gen_views` is free
                                let view = ed.gen_views.entry(*id).or_default();
                                let out = crate::app::KtApp::draw_inst_head(
                                    &hc,
                                    ui,
                                    view,
                                    &mut ed.inst_query,
                                );
                                if let Some(t) = out.seek {
                                    seek = Some(t);
                                }
                                axis_req = axis_req.merge_req(&out.axis);
                                inst_ops.extend(out.ops);
                            }
                            // ---- HEAD: source form (R.59) --------
                            if let (crate::widgets::ChainSel::Head, Some(g)) =
                                (sel_slot, gen_kind.as_mut())
                            {
                                let gen_pubc = self.publish_ctx(
                                    &pub_doc,
                                    *id,
                                    kt_model::ParamOwner::Generator,
                                );
                                let gen_link_doc = &pub_doc;
                                let gen_me = *id;
                                // the model's enumeration feeds the block's door and the
                                // gen rows' door alike (property-system)
                                let gen_links =
                                    move || gen_link_doc.link_sources(None, Some(gen_me));
                                let gctx = crate::gen_ui::GenCtx {
                                    links: Some(&gen_links),
                                    doc: Some(&pub_doc),
                                    me: *id,
                                    default_shape: dflt_shape,
                                    clip: &clip,
                                    pubc: Some(&gen_pubc),
                                    uses: uses_of.get(&clip.media).copied().unwrap_or(1),
                                    frame: frame_size,
                                    frame_step,
                                    playhead,
                                    tl_view,
                                    axis_linked,
                                    sources: &crate::source_ui::ReelSources {
                                        project: &pub_doc,
                                        row: Some((kt_model::lane_key_of(clip.kind), clip.lane)),
                                    },
                                };
                                let view = ed.gen_views.entry(*id).or_default();
                                let warn = ed.gen_warn.entry(*id).or_default();
                                gen_edit = crate::gen_ui::draw_gen_section(
                                    ui,
                                    &gctx,
                                    g,
                                    &mut gen_auto,
                                    view,
                                    warn,
                                    &mut hover_out,
                                    // a sound event has no picture: its kinds are names (as its effects)
                                    if clip.kind == ClipKind::Audio { None } else { Some(&mut pv) },
                                );
                                if let Some(t) = gen_edit.seek {
                                    seek = Some(t);
                                }
                                if gen_edit.show
                                    && let Some(s) = clip.gen_source
                                {
                                    src_show = Some((s, true));
                                }
                                if gen_edit.pick {
                                    src_pick = Some(crate::source_ui::SourcePick {
                                        owner: crate::source_ui::PickOwner::Gen(*id),
                                        slot: kt_model::sources::GEN_SLOT,
                                        sound: true,
                                    });
                                }
                                // requests about the AXIS are collected from ALL
                                // graphs of the window and applied once (R.40 item 15)
                                axis_req.set_linked =
                                    gen_edit.axis.set_linked.or(axis_req.set_linked);
                                axis_req.set_view = gen_edit.axis.set_view.or(axis_req.set_view);
                            }
                            // the LEADING node is edited by the same code as a slot: for the duration of the section
                            // it is put into the tail of a local chain and
                            // taken back out (its curves’ address is its own —
                            // `usize::MAX`)
                            let lead_sel =
                                sel_slot == crate::widgets::ChainSel::Lead && lead_pos0.is_some();
                            if lead_sel {
                                fx.push(lead_node.clone());
                                auto.push(lead_auto.clone());
                            }
                            let sel = if lead_sel {
                                fx.len() - 1
                            } else {
                                sel_slot.fx().unwrap_or(usize::MAX)
                            };
                            let view_key = if lead_sel { usize::MAX } else { sel };
                            // the anchor's Bindings section draws ONCE: before its curve
                            // block when the chain has one (the window's sections show at
                            // the stand size — t4606), at the member's end when the chain
                            // has no slot's form. The lists are cached by the model's (instance,
                            // revision) and built only while the header stands open
                            // (t1914, ui-frame-cost): a frame costs what is visible.
                            if let Some(f) = fx.get_mut(sel) {
                                // parameters — by ONE code, by the model specs;
                                // the cursor position in the domain of the
                                // slot curve is the event’s material
                                // (R.37: speed does not squeeze the axis)
                                let at = kt_model::clip_material_at(
                                    clip.source_in,
                                    clip.start,
                                    clip.duration,
                                    clip.reversed,
                                    frame_step,
                                    playhead,
                                );
                                let view_sel =
                                    ed.auto_views.get(&(*id, view_key)).and_then(|v| v.sel);
                                // the row's binding door (property-system): the mark, the
                                // menu, "Curve…"; the request lands on the view at the
                                // frame's end
                                let mut row_open: Option<usize> = None;
                                let pd: &kt_model::Project = &pub_doc;
                                let door = (sel_slot.fx().is_some() || lead_sel).then(|| crate::widgets::LinkDoor {
                                    sources: Box::new(move || pd.link_sources(None, Some(*id))),
                                    doc: pd,
                                    me: *id,
                                    frame_step,
                                    open: &mut row_open,
                                    refused: None,
                                });
                                let mut bind =
                                    auto.get_mut(sel).map(|curves| {
                                        crate::widgets::CurveBind { curves, sel: view_sel, at, link: door }
                                    });
                                // R.43 item 291: a key edit by NUMBER goes into
                                // `auto`, not into `fx` — and it must be committed
                                // by the SetFxAuto command. While there was one flag,
                                // the local clone of `auto` died together with the
                                // frame, and the field “snapped
                                // back to the previous value”.
                                // THE PUBLICATION DOOR ALSO EXISTS FOR THE
                                // LEADING NODE (R.63 item 9): “why does the first
                                // geometry have no way to publish its parameters
                                // while the second one does?” — the difference
                                // was only that the node had no address.
                                // Now it does, and the field captions lead to
                                // the same door by the same code.
                                let pubc = Some(self.publish_ctx(
                                    &pub_doc,
                                    *id,
                                    if lead_sel {
                                        kt_model::ParamOwner::Geometry
                                    } else {
                                        kt_model::ParamOwner::FxSlot { slot: sel }
                                    },
                                ));
                                // the conform rule — only on the LEADING
                                // node: “follow the project” or its own
                                if f.is_lead_geometry() {
                                    let label = |c: kt_model::Conform| match c {
                                        kt_model::Conform::Project => tr(k::fx::CONFORM_PROJECT),
                                        kt_model::Conform::Fit => tr(k::fx::CONFORM_FIT),
                                        kt_model::Conform::Fill => tr(k::fx::CONFORM_FILL),
                                        kt_model::Conform::Stretch => tr(k::fx::CONFORM_STRETCH),
                                        kt_model::Conform::AsIs => tr(k::fx::CONFORM_AS_IS),
                                    };
                                    // a row of five words, not a drop-down
                                    // list: one click, everything is visible
                                    // (rule 9 — the mode is visible, not hidden)
                                    let r = ui.horizontal(|ui| {
                                        ui.label(tr(k::fx::CONFORM));
                                        for c in [
                                            kt_model::Conform::Project,
                                            kt_model::Conform::Fit,
                                            kt_model::Conform::Fill,
                                            kt_model::Conform::Stretch,
                                            kt_model::Conform::AsIs,
                                        ] {
                                            let w = ui.selectable_value(&mut lead_rule, c, label(c));
                                            params_changed.base |= w.changed();
                                            // each word is a live-scenario target (stills.py)
                                            if crate::widgets::field_probe::on() {
                                                crate::widgets::field_probe::note(
                                                    &format!("geo.conform.{}", c.tag()),
                                                    w.rect,
                                                );
                                            }
                                        }
                                    });
                                    crate::widgets::field_probe::note(
                                        "geo.conform",
                                        r.response.rect,
                                    );
                                    crate::app::hint_into(
                                        &mut hover_out,
                                        r.response,
                                        tr(k::fx::LEAD_HINT),
                                    );
                                }
                                // the “Parameters” GROUP is the model of “Transform”
                                // (R.66); the leading node has its own form
                                // with its own groups, which we do not duplicate
                                if f.is_lead_geometry() {
                                    params_changed |= draw_video_fx_params(
                                        ui,
                                        f,
                                        bind.as_mut(),
                                        &cameras,
                                        clip.kind == ClipKind::Video,
                                        &mut hover_out,
                                        pubc.as_ref(),
                                    );
                                } else if let Some(ch) = crate::widgets::group(
                                    ui,
                                    "fx.params",
                                    tr(k::grp::PARAMS),
                                    |ui| {
                                        draw_video_fx_params(
                                            ui,
                                            f,
                                            bind.as_mut(),
                                            &cameras,
                                            clip.kind == ClipKind::Video,
                                            &mut hover_out,
                                            pubc.as_ref(),
                                        )
                                    },
                                ) {
                                    params_changed |= ch;
                                }
                                if params_changed.analyze
                                    && let Some(i) = sel_slot.fx()
                                {
                                    analyze = Some(crate::key_analyze::KeyOwner::Clip(*id, i));
                                }
                                // MASKS (shape-masks): the picture's in the Geometry node (crop →
                                // mask → placement), a VIDEO slot's under its parameters
                                let mask_owner = if clip.kind != ClipKind::Video {
                                    None
                                } else if lead_sel {
                                    Some(crate::maskctl::MaskOwner::Picture(*id))
                                } else {
                                    sel_slot
                                        .fx()
                                        .filter(|i| clip.fx.get(*i).is_some_and(|f| !f.is_audio() && !f.is_layer_mix()))
                                        .map(|i| crate::maskctl::MaskOwner::Slot(*id, i))
                                };
                                if let Some(owner) = mask_owner {
                                    let mut list = match owner {
                                        crate::maskctl::MaskOwner::Slot(_, i) => clip.masks.slot(i).to_vec(),
                                        _ => clip.masks.picture.clone(),
                                    };
                                    let at = kt_model::clip_material_at(
                                        clip.source_in,
                                        clip.start,
                                        clip.duration,
                                        clip.reversed,
                                        frame_step,
                                        playhead,
                                    );
                                    let to_tl = |t: kt_time::Tick| {
                                        kt_model::clip_timeline_at(clip.source_in, clip.start, clip.duration, clip.reversed, frame_step, t)
                                    };
                                    let to_mat = |t: kt_time::Tick| {
                                        kt_model::clip_material_at(clip.source_in, clip.start, clip.duration, clip.reversed, frame_step, t)
                                    };
                                    let actx = crate::automation::AutoCtx {
                                        specs: &[],
                                        range: (clip.source_in, kt_time::Tick(clip.source_in.0 + clip.duration.0.max(1))),
                                        view: crate::automation::view_in_curve(&to_mat, tl_view),
                                        linked: axis_linked,
                                        default_shape: dflt_shape,
                                        to_timeline: &to_tl,
                                        to_curve: &to_mat,
                                        frame_step,
                                        links: None,
                                        // the mask rows' bind (the curve bind AND the row's
                                        // binding door, property-system D6) reads the document
                                        // from here: the first shape of this section carried
                                        // None, and the whole bind — the key at the cursor with
                                        // it — silently vanished from these rows (t5111, the
                                        // classic masks' typing caught it on the merged tree)
                                        doc: Some(&pub_doc),
                                        me: *id,
                                    };
                                    let editing = mask_editing.filter(|(o, _)| *o == owner).and_then(|(_, m)| m);
                                    let armed = mask_armed.filter(|(o, _)| *o == owner).map(|(_, t)| t);
                                    let owner_live = self.mask_owner_live(owner);
                                    let lcx = crate::masks::ListCtx {
                                        owner,
                                        at,
                                        default_shape: dflt_shape,
                                        editing,
                                        auto: Some(&actx),
                                        playhead,
                                        follow: Some(&wand_follow),
                                        fps: project_fps,
                                        armed,
                                        owner_live,
                                    };
                                    let vkey = match owner {
                                        crate::maskctl::MaskOwner::Slot(_, i) => i,
                                        _ => usize::MAX,
                                    };
                                    let view = ed.mask_views.entry((*id, vkey)).or_default();
                                    let out = crate::masks::section(ui, !list.is_empty(), |ui| {
                                        crate::masks::mask_list(ui, ("fxmasks", id.0, vkey), &mut list, &lcx, view, &mut hover_out)
                                    });
                                    if let Some(out) = out {
                                        if let Some(t) = out.seek {
                                            seek = Some(t);
                                        }
                                        let changed = out.changed;
                                        mask_ops.push((owner, changed.then_some(list), out));
                                    }
                                }
                                // what drives this event and what it drives: one place, one
                                // click each — the anchor's own section, after its masks
                                if *id == ed.clip {
                                    let key = (self.model.instance(), self.model.revision());
                                    bindings_section(ui, &pub_doc, ed.clip, &mut binding_ops, ed, key);
                                }
                                // a row's "Curve…" asks for its block: the request
                                // landed on the door during the form's drawing; the bind
                                // (and its borrows of `auto` and the request) end here
                                let row_open_ci = bind.as_ref().and_then(|b| b.link.as_ref()).and_then(|d| *d.open);
                                drop(bind);
                                let mut auto_ch = false;
                                if let Some(curves) = auto.get_mut(sel) {
                                    if let Some(ci) = row_open_ci
                                        && let Some(v) = ed.auto_views.get_mut(&(*id, view_key))
                                    {
                                        v.active = ci;
                                        v.sel = None;
                                        v.seg_sel.clear();
                                    }
                                    let view = ed.auto_views.entry((*id, view_key)).or_default();
                                    // the domain of the event’s slot is the
                                    // material; the conversion accounts for REVERSE
                                    // and nothing else (R.37: speed
                                    // does not squeeze the axis)
                                    let to_tl = |t: kt_time::Tick| {
                                        kt_model::clip_timeline_at(
                                            clip.source_in,
                                            clip.start,
                                            clip.duration,
                                            clip.reversed,
                                            frame_step,
                                            t,
                                        )
                                    };
                                    let to_mat = |t: kt_time::Tick| {
                                        kt_model::clip_material_at(
                                            clip.source_in,
                                            clip.start,
                                            clip.duration,
                                            clip.reversed,
                                            frame_step,
                                            t,
                                        )
                                    };
                                    let link_doc = &pub_doc;
                                    let me = *id;
                                    let links = move || link_doc.link_sources(None, Some(me));
                                    let actx = crate::automation::clip_ctx(
                                        &clip,
                                        f,
                                        frame_step,
                                        &to_tl,
                                        &to_mat,
                                        tl_view,
                                        axis_linked,
                                        dflt_shape,
                                        Some(&links),
                                        Some(&pub_doc),
                                        *id,
                                    );
                                    if paste_req && paste_target.is_none() && !lead_sel {
                                        paste_target = Some((*id, sel));
                                    }
                                    let r = draw_auto_for(
                                        ui,
                                        f,
                                        curves,
                                        view,
                                        actx,
                                        playhead,
                                        &mut paste_req,
                                        (id.0, view_key),
                                        &mut hover_out,
                                    );
                                    auto_ch = r.changed;
                                    if let Some(e) = &r.error {
                                        auto_error = Some(e.clone());
                                    }
                                    // a right click on a key is also a target (item
                                    // 364); the leading node has no slot address
                                    if let (Some((ci, ki)), false) = (r.key_menu, lead_sel) {
                                        panel_pick = Some(crate::ctx_menu::PanelTarget::CurveKey {
                                            chain: *id,
                                            slot: sel,
                                            curve: ci,
                                            key: ki,
                                        });
                                    }
                                    // The parameter field reads the selected key
                                    // BEFORE the graph is drawn, so a change of
                                    // selection is visible to it only on the next
                                    // frame. In idle there may be no next frame
                                    // (repaint = motion, item 38), and the field
                                    // got stuck on the value of the previous key —
                                    // we request the frame
                                    // explicitly (R.43 item 291).
                                    if view.sel != view_sel {
                                        ui.ctx().request_repaint();
                                    }
                                    if let Some(t) = r.seek {
                                        seek = Some(t);
                                    }
                                    axis_req = axis_req.merge(&r);
                                }
                                ch.auto |= auto_ch;
                            } else if *id == ed.clip {
                                // the anchor's chain has no slot's form (an empty chain):
                                // its Bindings section stands at the member's end
                                let key = (self.model.instance(), self.model.revision());
                                bindings_section(ui, &pub_doc, ed.clip, &mut binding_ops, ed, key);
                            }
                            if lead_sel {
                                lead_auto = auto.pop().unwrap_or_default();
                                lead_node = fx.pop().unwrap_or_else(FxInstance::geometry);
                            }
                            // the strip itself says that the chain
                            // is empty — there is no need to repeat it
                        });
                    // the leading node is UNSTUCK back: the model
                    // gets the raw chain and, separately, the node
                    // with its position and curves. The cross on it is a refusal (rule 16): the node stays in
                    // the model, the person gets an error in the status line.
                    let geometry_edit = lead_pos0.map(|_| {
                        let g = kt_model::EventGeometry { rule: lead_rule, ..Default::default() }
                            .with_node(&lead_node);
                        (g, lead_pos.min(fx.len()), lead_auto.clone())
                    });
                    let geo_changed = geometry_edit.as_ref().is_some_and(|(g, p, a)| {
                        *g != clip.geometry || *p != clip.geometry_pos || *a != clip.geometry_auto
                    });
                    if ch.any()
                        || params_changed.any()
                        || gen_edit.changed.any()
                        || gen_edit.apply_all
                        || gen_edit.switch_kind.is_some()
                        || gen_edit.source.is_some()
                        || geo_changed
                    {
                        edits.push(Edited {
                            clip: *id,
                            // a side of a pair whose chain did not move sends nothing (D10)
                            fx_in: (ch.wires && (ch.fx || wiring != clip.fx_in)).then_some(wiring),
                            to: slots_to,
                            fx: (ch.fx || params_changed.base).then_some(fx),
                            auto: (ch.auto || params_changed.curve).then_some(auto),
                            bypass: ch.bypass.then_some(bypass),
                            off: ch.master.then_some(!chain_on),
                            r#gen: gen_edit.changed.base.then_some(gen_kind).flatten(),
                            gen_auto: gen_edit.changed.curve.then_some(gen_auto),
                            own_step: gen_edit.preset,
                            apply_all: gen_edit.apply_all,
                            switch_kind: gen_edit.switch_kind,
                            gen_source: gen_edit.source,
                            geometry: geo_changed.then_some(geometry_edit).flatten(),
                        });
                    }
                }
                // what drives this event and what it drives: one place, one click each —
                // the section stands with the anchor's own form (inside the loop below,
                // after its masks)
                });
                crate::widgets::window_actions(ui, |ui| {
                ui.horizontal(|ui| {
                    // button rectangles are exposed to live scenarios (R.27)
                    let r = ui.button(tr(k::fx::DONE));
                    crate::widgets::field_probe::note("fx.done", r.rect);
                    if r.clicked() {
                        ed.open = false;
                    }
                    let r = ui.button(tr(k::fx::CANCEL));
                    crate::widgets::field_probe::note("fx.cancel", r.rect);
                    if r.clicked() {
                        revert = true;
                        ed.open = false;
                    }
                });
                });
            });
        // the section's removals: one command per click, one undo step (the window's
        // shell is drawn; the thumbnail context no longer holds the fields' borrow)
        apply_binding_ops(self, binding_ops);
        if shown.closed() {
            open = false;
        }
        // the whole window frame — the landing-page screenshots are cropped by it (site/screenshots.py)
        if let Some(r) = &shown.response {
            crate::widgets::field_probe::note("win.fx", r.rect);
        }

        // the strip’s requests about presets (R.48): the strip only puts them — the window writes
        // the file, because the name dialog lives in the application
        if let Some(mut block) = preset_save.take() {
            // the leading node is a property of the event and does not go into a chain preset
            let n = block.slots.len();
            block.fx_in = kt_model::fx_graph::without(&block.fx_in, n, |i| block.slots[i].fx.is_lead_geometry());
            block.slots.retain(|s| !s.fx.is_lead_geometry());
            self.preset_save = Some(crate::app::PresetSaveDialog {
                block,
                name: String::new(),
                rename_of: None,
                focus: true,
            });
        }
        match preset_action.take() {
            Some(crate::widgets::PresetAction::Rename(old)) => {
                self.preset_save = Some(crate::app::PresetSaveDialog {
                    // rename does not use the block
                    block: kt_model::ops::FxChainBlock {
                        slots: vec![],
                        src_in: kt_time::Tick(0),
                        fx_off: false,
                        fx_in: Vec::new(),
                    },
                    name: old.clone(),
                    rename_of: Some(old),
                    focus: true,
                });
            }
            Some(crate::widgets::PresetAction::Delete(name)) => match self.presets.remove(&name) {
                Ok(()) => self.note(format!("{} {name}", tr(k::msg::PRESET_DELETED))),
                Err(e) => self.note(format!("{}: {e}", tr(k::msg::PRESET_SAVE_FAILED))),
            },
            None => {}
        }
        if let Some(t) = panel_pick {
            self.set_panel_target(t); // targets cancel each other out (item 363)
        }
        if src_pick.is_some() {
            self.source_pick = src_pick;
        }
        if let Some((s, sound)) = src_show {
            self.show_source(s, sound);
        }
        for c in inst_ops {
            self.apply_coalesced(c, ed.gesture);
        }
        if let Some(h) = hover_out {
            self.hover_hint = Some(h); // the hint goes to the status line
        }
        if let Some(e) = auto_error {
            self.refuse(e);
        }
        if lead_refused {
            self.refuse(tr(k::fx::LEAD_LOCKED));
        }
        if let Some(why) = graph_refused {
            self.refuse(why);
        }
        // the requests of the graph about the AXIS are applied in one place (R.40 item 15)
        self.apply_axis_req(axis_req);
        if let Some(t) = seek {
            // “the cursor inside the mini-timeline moves the cursor on the main timeline, so that one
            // immediately sees what it refers to” (R.33 item 5)
            self.player.seek(kt_time::Tick(t.0.max(0)));
        }
        if !open {
            ed.open = false;
        }
        // the Viewer (fx-graph D11): the picture after a node, or the whole picture again; a window
        // closed takes its Viewer with it
        if let Some(v) = viewer_req {
            self.set_viewer(v);
        }
        if !open && self.viewer.as_ref().is_some_and(|v| members.contains(&v.clip)) {
            self.set_viewer(None);
        }
        // a context box asked its own window: the layer's or the track's (fx-graph v1c)
        match open_ctx {
            Some(crate::widgets::ContextTarget::Layer(m)) => self.open_morph_editor(m),
            Some(crate::widgets::ContextTarget::Track(t)) => self.open_track_window(t),
            None => {}
        }
        self.fx_clipboard = fx_clip;
        // The clipboard read order — AFTER the drawing and in the BACKGROUND (R.61): one cannot read
        // synchronously; the clipboard owner on X11 is our own window.
        if paste_req && self.env_read.is_none() {
            let t = paste_target.unwrap_or((ed.clip, 0));
            self.env_read = Some(crate::envclip::spawn_read(t));
        }
        if revert {
            // “Cancel” rolls back the WHOLE window: for a pair, both chains
            for (id, fx, auto, bypass, off) in ed.backup.clone() {
                // a sound event the window's own edit took (a tone unticked) has nothing to roll back
                if self.model.clip(id).is_none() {
                    continue;
                }
                // a chain that branches comes back with its wires, as one step (fx-graph-dag)
                let was = ed.wire_backup.iter().find(|(c, _)| *c == id).map(|(_, w)| w.clone()).unwrap_or_default();
                let geo = ed.geo_backup.iter().find(|(c, ..)| *c == id).cloned();
                // the addresses come back with the slots (found-defects 906): first, for the lists restored
                // after it are in the numbers of that moment already
                let now = self.model.clip(id).map(|c| c.fx.clone()).unwrap_or_default();
                let to = kt_model::slot_addr::map_of(&kt_model::slot_addr::matching(&fx, &now), now.len());
                let moved = !kt_model::slot_addr::is_identity(&to);
                if moved && self.model.clip(id).is_some_and(|c| c.fx_in == was) && was.is_empty() {
                    self.apply_batch_coalesced(
                        vec![
                            Command::MapFxSlots { id, to: to.clone() },
                            Command::SetFx { id, fx: fx.clone() },
                            Command::SetFxBypass { id, bypass: bypass.clone() },
                            Command::SetFxAuto { id, auto: auto.clone() },
                        ],
                        ed.gesture,
                    );
                }
                if self.model.clip(id).is_some_and(|c| c.fx_in != was) || !was.is_empty() {
                    let mut cmds = vec![
                        Command::MapFxSlots { id, to },
                        Command::SetFx { id, fx: fx.clone() },
                        Command::SetFxBypass { id, bypass: bypass.clone() },
                        Command::SetFxAuto { id, auto: auto.clone() },
                    ];
                    if let Some((id, geometry, pos, auto)) = geo {
                        cmds.push(Command::SetGeometry { id, geometry, pos, auto });
                    }
                    cmds.push(Command::SetFxIn { id, fx_in: was });
                    self.apply_batch(cmds);
                }
                self.set_fx_coalesced(id, fx, ed.gesture);
                self.set_fx_auto_coalesced(id, auto, ed.gesture);
                self.apply_coalesced(Command::SetFxBypass { id, bypass }, ed.gesture);
                self.apply_coalesced(Command::SetFxOff { id, off }, ed.gesture);
            }
            // ...and the SOURCE VALUES too: the head of the strip is part of the same
            // window session, and rolling back half of it would be a lie
            for (id, kind, auto, source) in ed.gen_backup.clone() {
                if self.model.clip(id).is_some_and(|c| c.gen_source != source) {
                    self.apply_coalesced(Command::SetClipGenSource { id, source }, ed.gesture);
                }
                if self.model.clip(id).is_none_or(|c| c.r#gen == kind && c.gen_auto == auto) {
                    continue;
                }
                match kind.as_ref().and_then(|k| self.gen_value_cmds(id, k)) {
                    Some(cmds) => {
                        self.apply_batch(cmds);
                    }
                    None => {
                        self.apply_coalesced(Command::SetClipGen { id, kind: kind.clone() }, ed.gesture);
                    }
                }
                self.apply_coalesced(Command::SetClipGenAuto { id, auto }, ed.gesture);
            }
            // ...and the leading “Geometry” node (R.62) — the same strip
            for (id, geometry, pos, auto) in ed.geo_backup.clone() {
                if self.model.clip(id).is_none_or(|c| {
                    c.geometry == geometry && c.geometry_pos == pos && c.geometry_auto == auto
                }) {
                    continue;
                }
                self.apply_coalesced(Command::SetGeometry { id, geometry, pos, auto }, ed.gesture);
            }
            // ...and the MASKS of the picture and the slots (shape-masks)
            for (id, was) in ed.mask_backup.clone() {
                if self.model.clip(id).is_none_or(|c| c.masks == was) {
                    continue;
                }
                self.apply_coalesced(Command::SetMasks { id, masks: was }, ed.gesture);
            }
            // ...and the COMPOSITION HANDLES from the head of the strip (R.63 item 12)
            for (id, was) in ed.ov_backup.clone() {
                let now = self.model.clip(id).map(|c| c.overrides.clone()).unwrap_or_default();
                if now == was {
                    continue;
                }
                for o in &now {
                    if !was.iter().any(|b| b.pub_id == o.pub_id) {
                        self.apply_coalesced(
                            Command::ClearOverride { id, pub_id: o.pub_id },
                            ed.gesture,
                        );
                    }
                }
                for b in was {
                    self.apply_coalesced(
                        Command::SetOverride { id, ov: Box::new(b) },
                        ed.gesture,
                    );
                }
            }
            return;
        }
        for e in edits {
            // Changing the KIND is a property of the MEDIA and its OWN history step (rule 20): one Ctrl+Z
            // must undo “accidentally clicked another kind”,
            // and not all the work in the window. The model
            // itself re-dresses the event values (`fit_gen_to_media`), so the command is one.
            if let Some(kind) = e.switch_kind {
                let Some(media) = self.model.clip(e.clip).map(|c| c.media) else { continue };
                let cmds = self.gen_kind_switch_cmds(media, &kind);
                self.apply_batch(cmds);
                continue;
            }
            // what it hears: a step of the window's session, as a value edit
            if let Some(source) = e.gen_source {
                self.apply_coalesced(Command::SetClipGenSource { id: e.clip, source }, ed.gesture);
            }
            // A preset sets EVERYTHING (values and curves) — also its own history step: pressed it,
            // did not like it, one Ctrl+Z restored the set.
            let gesture = if e.own_step {
                self.gesture_counter += 1;
                self.gesture_counter
            } else {
                ed.gesture
            };
            // slots that moved, or a chain that branches: the slots, their lists, masks, wires and addresses
            // are one batch (fx-graph-dag D6, found-defects 906). A branching chain's is a step of its own
            if e.fx_in.is_some() || e.to.is_some() {
                let Some(c) = self.model.clip(e.clip).cloned() else { continue };
                let mut cmds = Vec::new();
                if let Some(fx) = e.fx {
                    cmds.push(Command::SetFx { id: e.clip, fx });
                }
                if let Some(mut bypass) = e.bypass {
                    while bypass.last() == Some(&false) {
                        bypass.pop();
                    }
                    cmds.push(Command::SetFxBypass { id: e.clip, bypass });
                }
                if let Some(mut auto) = e.auto {
                    while auto.last().is_some_and(|v| v.is_empty()) {
                        auto.pop();
                    }
                    cmds.push(Command::SetFxAuto { id: e.clip, auto });
                }
                if let Some((geometry, pos, auto)) = e.geometry {
                    cmds.push(Command::SetGeometry { id: e.clip, geometry, pos, auto });
                }
                let branches = e.fx_in.is_some();
                if let Some(fx_in) = e.fx_in {
                    cmds.push(Command::SetFxIn { id: e.clip, fx_in });
                }
                if let Some(at) = slot_masks.iter().position(|(id, _)| *id == e.clip) {
                    let mut m = c.masks.clone();
                    m.slots = slot_masks.remove(at).1;
                    m.canonicalize();
                    cmds.push(Command::SetMasks { id: e.clip, masks: m });
                }
                if let Some(off) = e.off {
                    cmds.push(Command::SetFxOff { id: e.clip, off });
                }
                if let Some(to) = e.to {
                    // the masks being edited over the preview are addressed by the slot too
                    if let Some(m) = self.mask_ctl.as_mut()
                        && let crate::maskctl::MaskOwner::Slot(c, s) = m.owner
                        && c == e.clip
                    {
                        match to.get(s).copied().flatten() {
                            Some(n) => m.owner = crate::maskctl::MaskOwner::Slot(c, n),
                            None => self.mask_ctl = None,
                        }
                    }
                    // last: the lists above carry their links in the old numbers as well
                    cmds.push(Command::MapFxSlots { id: e.clip, to });
                }
                if branches {
                    self.apply_batch(cmds);
                } else {
                    self.apply_batch_coalesced(cmds, gesture);
                }
                continue;
            }
            if let Some(fx) = e.fx {
                self.set_fx_coalesced(e.clip, fx, gesture);
            }
            if let Some(mut auto) = e.auto {
                // keys are kept sorted (the model validates this)
                for curves in &mut auto {
                    for c in curves.iter_mut() {
                        c.keys.sort_by_key(|k| k.t.0);
                    }
                }
                self.set_fx_auto_coalesced(e.clip, auto, gesture);
            }
            if let Some(mut b) = e.bypass {
                while b.last() == Some(&false) {
                    b.pop(); // trailing false values are not serialized needlessly
                }
                self.apply_coalesced(Command::SetFxBypass { id: e.clip, bypass: b }, gesture);
            }
            if let Some(off) = e.off {
                self.apply_coalesced(Command::SetFxOff { id: e.clip, off }, gesture);
            }
            if let Some((geometry, pos, mut auto)) = e.geometry {
                for c in auto.iter_mut() {
                    c.keys.sort_by_key(|k| k.t.0);
                }
                self.apply_coalesced(
                    Command::SetGeometry { id: e.clip, geometry, pos, auto },
                    gesture,
                );
            }
            // Generator values: the command ONLY on a really changed value (item 200) — otherwise the
            // revision would grow on every frame of the gesture.
            if let Some(kind) = e.r#gen
                && self.model.clip(e.clip).is_some_and(|c| c.r#gen.as_ref() != Some(&kind))
            {
                // a value that switches the generator's sound on or off (SMPTE's tone, Sync flash's
                // beep) brings or takes its sound event in the same step (found-defects 1000)
                match self.gen_value_cmds(e.clip, &kind) {
                    Some(cmds) => {
                        self.apply_batch(cmds);
                    }
                    None => {
                        self.apply_coalesced(Command::SetClipGen { id: e.clip, kind: Some(kind) }, gesture);
                    }
                }
            }
            if let Some(mut auto) = e.gen_auto {
                for c in auto.iter_mut() {
                    c.keys.sort_by_key(|k| k.t.0);
                }
                if self.model.clip(e.clip).is_some_and(|c| c.gen_auto != auto) {
                    self.apply_coalesced(Command::SetClipGenAuto { id: e.clip, auto }, gesture);
                }
            }
            // “Apply to all” is a SEPARATE command and a separate history step: editing one event
            // does not touch its neighbours, while this gesture
            // touches all of them and says so in its caption.
            if e.apply_all
                && let Some(c) = self.model.clip(e.clip).cloned()
                && let Some(kind) = c.r#gen.clone()
            {
                // every event of the generator takes the values, and the sound that goes with them
                let set = Command::ApplyGenToAll { media: c.media, kind: kind.clone(), auto: c.gen_auto.clone() };
                let cmds = self.with_gen_sound(c.media, None, &kind, set);
                self.apply_batch(cmds);
            }
        }
        // after the frame's edits: the analysis reads the project they left
        if let Some(o) = analyze {
            self.analyze_key(o);
        }
        // the slot masks moved with their slots (after `SetFx`, which trimmed them)
        for (id, ms) in slot_masks {
            let Some(c) = self.model.clip(id) else { continue };
            let mut m = c.masks.clone();
            m.slots = ms;
            m.canonicalize();
            if m != c.masks {
                self.apply_coalesced(Command::SetMasks { id, masks: m }, ed.gesture);
            }
        }
        // the mask lists' requests: one gesture — one history step
        for (owner, list, out) in mask_ops {
            if let Some(list) = list {
                self.commit_masks(owner, list, ed.gesture);
            }
            if let Some(e) = out.refused {
                self.refuse(e);
            }
            if let Some(tool) = out.tool {
                self.arm_mask_tool(owner, tool);
            }
            if let Some(m) = out.edit {
                self.edit_mask(owner, Some(m));
            }
        }
    }
}

/// Automation section of the slot: choice of curves, copy-paste of envelopes, key at the cursor —
/// and the widget itself (`automation::draw`: graph ↔ table). A slot without automatable
/// parameters (Mirror) is not drawn at all.
///
/// Returns the whole `AutoResult` (R.40 item 15): besides “changed” and “where to move the cursor”
/// it carries requests about the axis — to toggle the lock and move the window of the MAIN timeline.
/// The pair `(bool, Option<Tick>)` would silently lose
/// them, while the lock is now one for the whole program.
#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_auto_for(
    ui: &mut egui::Ui,
    f: &FxInstance,
    curves: &mut Vec<kt_model::ParamCurve>,
    view: &mut crate::automation::AutoView,
    ctx: crate::automation::AutoCtx<'_>,
    playhead: kt_time::Tick,
    // Whether “paste envelope” is pressed: the buffer itself is read LATER and in the BACKGROUND
    // — see `crate::envclip` (R.61).
    paste_req: &mut bool,
    id: impl std::hash::Hash + std::fmt::Debug + Copy,
    hover_out: &mut Option<String>,
) -> crate::automation::AutoResult {
    let (src_in, mat_end) = (ctx.range.0, ctx.range.1.0);
    // only Smooth parameters: structural ones (the reverb line length) are not subject to a
    // curve — changing them rebuilds the DSP (R.33)
    let specs: Vec<&kt_model::ParamSpec> = f.auto_params().collect();
    if specs.is_empty() {
        return crate::automation::AutoResult::default();
    }
    let mut changed = false;
    ui.separator();
    ui.horizontal(|ui| {
        // parameters without a curve are candidates for adding
        let free: Vec<&kt_model::ParamSpec> =
            specs.iter().copied().filter(|s| !curves.iter().any(|c| c.param == s.name)).collect();
        if !free.is_empty() {
            // a MENU, not a ComboBox: its selected text never
            // changed (it is a list of actions, not a selector),
            // and at the same time the button gets a name for accessibility — the ComboBox gave empty,
            // and the item could not be reached other than with the mouse
            let add = ui.menu_button(tr(k::fx::AUTO_ADD), |ui| {
                {
                    for spec in &free {
                        let n: &str = &spec.name;
                        let item = ui.button(crate::widgets::param_label(n));
                        // a probe on each item: otherwise a live
                        // scenario has nothing to aim at (the R.27 rule —
                        // coordinates come from the program itself)
                        crate::widgets::field_probe::note(&format!("auto.add.{n}"), item.rect);
                        if item.clicked() {
                            // the starting curve is a constant of the current value
                            let v0 = f.get_param(n).unwrap_or(spec.default);
                            curves.push(kt_model::ParamCurve::constant(
                                n,
                                src_in,
                                kt_time::Tick(mat_end),
                                v0,
                                ctx.default_shape,
                            ));
                            // a new parameter becomes ACTIVE (R.38 item 17:
                            // “added a second parameter — but only the first
                            // one is edited”): previously a click on the
                            // graph kept putting keys into the first curve,
                            // and the second looked dead
                            view.active = curves.len() - 1;
                            view.sel = None;
                            changed = true;
                        }
                    }
                }
            });
            crate::widgets::field_probe::note("auto.add", add.response.rect);
            crate::widgets::lesson_mark::control(ui, "fx.auto_add", &add.response);
        }
        // copy-paste of envelopes on the SAME row (rule 13 — the strip the window gives is
        // the sections' room; the re-review's must-fix for t4606): the icons belong with
        // the "+ curve" they act on (model — kt_model::ops, R.33)
        let cp = crate::widgets::icon_action(ui, hover_out, crate::icons::COPY, tr(k::fx::COPY_ENV), None, !curves.is_empty());
        crate::widgets::field_probe::note("env.copy", cp.rect);
        if cp.clicked() {
            let block = kt_model::ops::EnvelopeBlock {
                fx_tag: kt_model::ops::fx_tag(f),
                curves: curves.clone(),
                src_in,
            };
            if let Ok(json) = serde_json::to_string_pretty(&block) {
                ui.ctx().copy_text(json);
            }
        }
        // The button NEVER goes dark: the buffer contents are read ON PRESS, not kept as a mirror
        // inside the program (R.61). The read is a finite
        // background task: on X11 the window owns the
        // buffer, and a synchronous request to ITSELF would hang
        // in the event loop, which is drawing at that moment.
        let hint = Some(tr(k::fx::PASTE_ENV_HINT));
        let pb = crate::widgets::icon_action(ui, hover_out, crate::icons::CLIPBOARD, tr(k::fx::PASTE_ENV), hint, true);
        crate::widgets::field_probe::note("env.paste", pb.rect);
        if pb.clicked() {
            *paste_req = true;
        }
        // The “+ keyframe at playhead” button has been REMOVED here (R.40 item 18, verbatim:
        // “and also “+keyframe at playhead” is a superfluous button, because there
        // is a “+” in the automation timeline”). Its only difference from “+” was that
        // it wrote to ALL curves of the slot, which the caption never
        // said. This behaviour moved to “+” with the Ctrl modifier,
        // and the hint says so (rule 18).
        // the choice of the active curve, the key buttons and the CURVE BLOCK (the form of all segments,
        // formula, link, delete) — IN THE WIDGET ITSELF
        // (R.67): all carriers of curves receive them at once
    });
    // a single widget: graph ↔ table (R.33 S3)
    let mut res =
        crate::automation::draw(ui, ("auto", id), &ctx, curves, view, playhead, hover_out);
    res.changed |= changed;
    res
}
pub(crate) fn fx_display_name(f: &FxInstance) -> &'static str {
    match f {
        // layer strength is not a user effect: it is absent from the picker, while in the morpher strip
        // it is captioned “Strength” (R.38 item 12)
        FxInstance::LayerMix { .. } => "Layer mix",
        // the leading node is marked with a dot: it is single, cannot be deleted and is not from the catalog
        FxInstance::Geometry { lead: true, .. } => "• Geometry",
        FxInstance::Geometry { .. } => "Geometry",
        FxInstance::CamMotion { .. } => "CamMotion",
        // routing of the graph (fx-graph-dag D1); its caption joins the catalogues with the editor (v2d)
        FxInstance::Merge { .. } => "Merge",
        // a plugin names itself in its manifest (plugin-api-stage1, D7)
        FxInstance::Plugin(p) => p.manifest().ui.name,
        // a plugin this build lacks: the id from the file, said as such
        FxInstance::Missing(_) => crate::i18n::tr(crate::i18n::k::fx::MISSING_PLUGIN),
    }
}

/// The pitch's echo line (pitch-tail-choice D1): "Echo of the effects before the pitch: cut at the
/// event's end / rings on after the event", in the owner's words; the hint says what each does.
/// Returns whether the slot's row changed (one base edit).
pub(crate) fn pitch_echo_row(ui: &mut egui::Ui, p: &mut kt_model::PluginSlot) -> bool {
    use crate::i18n::{k, tr};
    let labels = [tr(k::fx::ECHO_CUT), tr(k::fx::ECHO_RING)];
    let hint = format!("{} {}", tr(k::fx::ECHO_HINT_CUT), tr(k::fx::ECHO_HINT_RING));
    let mut v = (p.get("echo_before").unwrap_or(0.0) as usize).min(1);
    let before = v;
    ui.horizontal(|ui| {
        let l = ui.label(tr(k::fx::ECHO_BEFORE));
        crate::widgets::hint(&l, &hint);
        let r = egui::ComboBox::from_id_salt("pitchecho").selected_text(labels[v]).show_ui(ui, |ui| {
            for (i, l) in labels.iter().enumerate() {
                let item = ui.selectable_value(&mut v, i, *l);
                crate::widgets::field_probe::note(&format!("fx.echo_before.{i}"), item.rect);
            }
        });
        crate::widgets::hint(&r.response, &hint);
        crate::widgets::field_probe::note("fx.echo_before", r.response.rect);
    });
    if v != before {
        p.set("echo_before", v as f64);
    }
    v != before
}

/// The crossover's phase row (fx-graph-outputs D10), as the pitch's echo row: a combo, its hint in the status line.
pub(crate) fn band_phase_row(ui: &mut egui::Ui, p: &mut kt_model::PluginSlot) -> bool {
    use crate::i18n::{k, tr};
    let labels = [tr(k::fx::PHASE_MIN), tr(k::fx::PHASE_LIN)];
    let hint = tr(k::fx::PHASE_HINT);
    let mut v = (p.get("phase").unwrap_or(0.0) as usize).min(1);
    let before = v;
    ui.horizontal(|ui| {
        let l = ui.label(tr(k::fx::PHASE));
        crate::widgets::hint(&l, hint);
        let r = egui::ComboBox::from_id_salt("bandphase").selected_text(labels[v]).show_ui(ui, |ui| {
            for (i, l) in labels.iter().enumerate() {
                let item = ui.selectable_value(&mut v, i, *l);
                crate::widgets::field_probe::note(&format!("fx.phase.{i}"), item.rect);
            }
        });
        crate::widgets::hint(&r.response, hint);
        crate::widgets::field_probe::note("fx.phase", r.response.rect);
    });
    if v != before {
        p.set("phase", v as f64);
    }
    v != before
}

/// Video FX templates with the v1 defaults (the “+ video FX…” button).
pub(crate) fn video_fx_templates() -> Vec<(&'static str, FxInstance)> {
    vec![
        // CamMotion is removed from the list (R.34 K2): its keyframes are Pan with curves, and old projects
        // are converted on reading. R.62: the “Geometry” node from the catalog is an additional
        // one (the leading one is always present on an event and does not live in the catalog);
        // the former Pan is abolished
        ("Geometry", FxInstance::geometry_node()),
        // R.47: per-point color/style + the first honest perspective
        // R.47 Q3: barriers
    ]
}

/// Effect parameters: numeric ones — in ONE grid by the model specs (`widgets::params_grid`),
/// and next to it — what cannot be expressed by a number: the crop-frame mode, mirror flags,
/// the key color eyedropper, the camera choice, CamMotion
/// keyframes. `cameras` — (id, caption) for the Pan3d combo.
///
/// Before R.33 each variant had its own manual form: the same values were drawn as a slider in one window
/// and as a drag field in another, and the ranges diverged between
/// windows and the spec. Now the range, step and unit come from one place.
/// Rows of the Pan-camera key (R.66). Limits and units are
/// declared HERE, next to each other: a key has no `ParamSpec`
/// (it is a trajectory point, not an effect parameter), yet
/// numbers cannot be written into the drawing code — otherwise
/// the same key would have different bounds in two places.
fn pan_key_rows() -> (
    crate::widgets::NumRow<'static>,
    crate::widgets::NumRow<'static>,
    crate::widgets::NumRow<'static>,
    crate::widgets::NumRow<'static>,
) {
    use kt_model::ParamUnit;
    (
        crate::widgets::NumRow {
            label: "",
            probe: "pan.key.t",
            unit: ParamUnit::Norm,
            min: 0.0,
            max: 1.0,
            step: 0.005,
            slider: None,
        },
        crate::widgets::NumRow {
            label: tr(k::fxp::PAN_X),
            probe: "pan.key.x",
            unit: ParamUnit::Norm,
            min: -4.0,
            max: 4.0,
            step: 0.01,
            slider: None,
        },
        crate::widgets::NumRow {
            label: tr(k::fxp::PAN_Y),
            probe: "pan.key.y",
            unit: ParamUnit::Norm,
            min: -4.0,
            max: 4.0,
            step: 0.01,
            slider: None,
        },
        crate::widgets::NumRow {
            label: tr(k::fxp::ZOOM),
            probe: "pan.key.zoom",
            unit: ParamUnit::Ratio,
            min: 0.05,
            max: 32.0,
            step: 0.01,
            slider: None,
        },
    )
}


/// Three u8 colour rows from a colour button: ROUNDED, and written only when they differ (input-without-work).
/// The popup gives the colour back through a float round trip; `as u8` truncated 199.99998 to 199,
/// so an open popup drifted the colour down and wrote it on every frame.
pub(crate) fn write_rgb8(p: &mut kt_model::PluginSlot, names: [&str; 3], col: [f32; 3]) -> bool {
    let mut changed = false;
    for (n, v) in names.iter().zip(col) {
        let v = (v.clamp(0.0, 1.0) * 255.0).round() as f64;
        if p.get(n) != Some(v) {
            p.set(n, v);
            changed = true;
        }
    }
    changed
}

pub(crate) fn draw_video_fx_params(
    ui: &mut egui::Ui,
    f: &mut FxInstance,
    mut bind: Option<&mut crate::widgets::CurveBind<'_>>,
    cameras: &[(u64, String)],
    on_video: bool,
    // frame hint accumulator (R.48: the frequency response graph has its own hint)
    hover: &mut Option<String>,
    // the PUBLICATION context of the caption (R.59, stage 3). `None` for a carrier whose address
    // does not exist — the morpher patch.
    pubc: Option<&crate::widgets::PublishCtx>,
) -> crate::widgets::ParamsChanged {
    use kt_model::PanMode;
    // R.43 item 291: editing the BASE and editing the CURVE are different commands. Everything
    // non-numeric (checkboxes, modes, eyedroppers, camera choice) is always the base.
    let mut ch = crate::widgets::ParamsChanged::default();
    // a key color is more convenient with an eyedropper than with three numbers
    let skip: &[&str] = match f {
        // the automatic balance has no number to set; the replacement colour has its button
        FxInstance::Plugin(p) if p.id == "greenscreen" && p.get("balance_auto") == Some(0.0) => {
            &["key_r", "key_g", "key_b", "repl_r", "repl_g", "repl_b"]
        }
        FxInstance::Plugin(p) if p.id == "greenscreen" => {
            &["key_r", "key_g", "key_b", "repl_r", "repl_g", "repl_b", "balance"]
        }
        // the outline line color and the glow tint — also with an eyedropper (R.33 S5)
        FxInstance::Plugin(p) if p.id == "edges" => &["color_r", "color_g", "color_b"],
        // the glow and shadow tints (plugin slots since plugin-api-barriers)
        FxInstance::Plugin(p) if p.id == "glow" || p.id == "drop_shadow" => &["tint_r", "tint_g", "tint_b"],
        // both duotone colors — with eyedroppers (R.47 Q2)
        FxInstance::Plugin(p) if p.id == "duotone" => {
            &["shadow_r", "shadow_g", "shadow_b", "high_r", "high_g", "high_b"]
        }
        // on a VIDEO instance the warp means only speed: the reverb does not sound there,
        // and showing its handles would lie to the user (R.37)
        FxInstance::Plugin(p) if p.id == "slowed_reverb" && on_video => {
            &["mix", "reverb_delay_ms", "damp", "decay", "wet_gain", "predelay_ms", "width"]
        }
        // the VHS tape's heads and tracking are on its deck face (vhs-tape-simulation, D11)
        FxInstance::Plugin(p) if p.id == "vhs_tape" || p.id == "vhs_tape_sound" => crate::deck_face::ROWS,
        _ => &[],
    };

    // --- non-numeric controls of the variant ------------------------------------
    let mode_row =
        |ui: &mut egui::Ui, mode: &mut PanMode, ch: &mut crate::widgets::ParamsChanged| {
            ui.horizontal(|ui| {
                ui.label(tr(k::fx::MODE));
                egui::ComboBox::from_id_salt("panmode").selected_text(format!("{mode:?}")).show_ui(
                    ui,
                    |ui| {
                        for m in [PanMode::Fit, PanMode::Fill, PanMode::Stretch] {
                            ch.base |= ui.selectable_value(mode, m, format!("{m:?}")).changed();
                        }
                    },
                );
            });
        };
    match f {
        // a Merge's mode (fx-graph-dag D8): the list of its lane; the mix is the grid's row
        FxInstance::Merge { mode, .. } => {
            ui.horizontal(|ui| {
                ui.label(tr(k::fx::graph::MODE));
                ch.base |= crate::node_editor::merge_mode_combo(ui, "merge_mode", mode, 140.0);
            });
        }
        // the echo's flag row (a plugin slot since plugin-api-stage1, stage 3)
        FxInstance::Plugin(p) if p.id == "delay" => {
            let mut pingpong = p.get("pingpong") == Some(1.0);
            ui.horizontal(|ui| {
                if ui.checkbox(&mut pingpong, tr(k::fx::PINGPONG)).changed() {
                    p.set("pingpong", if pingpong { 1.0 } else { 0.0 });
                    ch.base = true;
                }
            });
        }
        // the echo of the effects before the pitch (pitch-tail-choice): the owner's two answers, the
        // slot's choice row holds the index of the file key (`fx_audio_modulation::ECHO_BEFORE`)
        FxInstance::Plugin(p) if p.id == "pitch_shift" => {
            if pitch_echo_row(ui, p) {
                ch.base = true;
            }
        }
        // the crossover's phase (fx-graph-outputs D10): the slot's choice row holds the index of the file key
        // (`fx_audio_tone::PHASES`: minimum, linear); the delay is named in the caption, the trade in the hint
        FxInstance::Plugin(p) if p.id == "band_split" => {
            if band_phase_row(ui, p) {
                ch.base = true;
            }
        }
        // the cut kind (R.47): captions from the catalog; the slot's choice row holds the index of
        // the file key (`fx_audio_tone::FILTER_MODES`: lowpass, highpass, bandpass)
        FxInstance::Plugin(p) if p.id == "filter" => {
            let labels = [tr(k::fx::FILTER_LP), tr(k::fx::FILTER_HP), tr(k::fx::FILTER_BP)];
            let mut mode = p.get("mode").unwrap_or(0.0) as usize;
            ui.horizontal(|ui| {
                ui.label(tr(k::fx::MODE));
                egui::ComboBox::from_id_salt("filtermode").selected_text(labels[mode.min(2)]).show_ui(
                    ui,
                    |ui| {
                        for (i, l) in labels.iter().enumerate() {
                            if ui.selectable_value(&mut mode, i, *l).changed() {
                                p.set("mode", i as f64);
                                ch.base = true;
                            }
                        }
                    },
                );
            });
        }
        FxInstance::CamMotion { mode, ease, .. } => {
            let mut e = *ease;
            mode_row(ui, mode, &mut ch);
            ui.horizontal(|ui| {
                if ui.checkbox(&mut e, tr(k::fx::EASE)).changed() {
                    ch.base = true;
                }
            });
            if let FxInstance::CamMotion { ease, .. } = f {
                *ease = e;
            }
        }
        // the frame row of the warp slot (a plugin since plugin-api-stage1, D11.5): 0 nearest, 1 blend
        FxInstance::Plugin(p) if p.id == "slowed_reverb" && on_video => {
            let mut frames =
                if p.get("frames") == Some(1.0) { kt_model::FrameMode::Blend } else { kt_model::FrameMode::Nearest };
            let before = frames;
            ui.horizontal(|ui| {
                ui.label(tr(k::fx::FRAMES));
                egui::ComboBox::from_id_salt("slowedframes")
                    .selected_text(tr(match frames {
                        kt_model::FrameMode::Nearest => k::fx::FRAMES_NEAREST,
                        kt_model::FrameMode::Blend => k::fx::FRAMES_BLEND,
                    }))
                    .show_ui(ui, |ui| {
                        // R.56 (item 448): “blend” is legal also on a
                        // NESTED reel — the mode is inherited by the content,
                        // and the pair is blended by its leaves. There is nothing left to disable here.
                        for (m, key) in [
                            (kt_model::FrameMode::Nearest, k::fx::FRAMES_NEAREST),
                            (kt_model::FrameMode::Blend, k::fx::FRAMES_BLEND),
                        ] {
                            ui.selectable_value(&mut frames, m, tr(key));
                        }
                    });
            });
            if frames != before {
                p.set("frames", if frames == kt_model::FrameMode::Blend { 1.0 } else { 0.0 });
                ch.base = true;
            }
            ui.label(egui::RichText::new(tr(k::fx::RATE_LINKED)).weak().small());
        }
        // the mirror's two flag rows (a plugin slot since plugin-api-stage1, D11.3)
        FxInstance::Plugin(p) if p.id == "mirror" => {
            ui.horizontal(|ui| {
                for (row, key) in [("horizontal", k::fx::HORIZONTAL), ("vertical", k::fx::VERTICAL)] {
                    let mut on = p.get(row) == Some(1.0);
                    if ui.checkbox(&mut on, tr(key)).changed() {
                        p.set(row, if on { 1.0 } else { 0.0 });
                        ch.base = true;
                    }
                }
            });
        }
        // the key colour: three u8 rows of the plugin slot (plugin-api-barriers 4.2)
        FxInstance::Plugin(p) if p.id == "greenscreen" => {
            let key = ["key_r", "key_g", "key_b"];
            ui.horizontal(|ui| {
                let mut col = key.map(|n| p.get(n).unwrap_or(0.0) as f32 / 255.0);
                ui.label(tr(k::fx::KEY_COLOR));
                if crate::widgets::rgb_button(ui, &mut col, "key", Some("fx.key.pick")) {
                    ch.base |= write_rgb8(p, key, col);
                }
                let r = ui.button(tr(k::fx::key::ANALYZE));
                crate::widgets::field_probe::note("fx.key.analyze", r.rect);
                ch.analyze |= r.clicked();
                crate::app::hint_into(hover, r, tr(k::fx::key::ANALYZE_HINT));
            });
            ui.horizontal(|ui| {
                let mut on = p.get("balance_auto") != Some(0.0);
                let r = ui.checkbox(&mut on, tr(k::fx::key::BALANCE_AUTO));
                crate::widgets::field_probe::note("fx.key.balance_auto", r.rect);
                if r.changed() {
                    p.set("balance_auto", if on { 1.0 } else { 0.0 });
                    ch.base = true;
                }
            });
            ui.horizontal(|ui| {
                let labels = [tr(k::fx::key::RESTORE), tr(k::fx::key::REPLACE), tr(k::fx::key::SUBTRACT)];
                let mut mode = (p.get("despill").unwrap_or(0.0) as usize).min(2);
                ui.label(tr(k::fx::key::DESPILL));
                let r = egui::ComboBox::from_id_salt("despill").selected_text(labels[mode]).show_ui(ui, |ui| {
                    for (i, l) in labels.iter().enumerate() {
                        if ui.selectable_value(&mut mode, i, *l).changed() {
                            p.set("despill", i as f64);
                            ch.base = true;
                        }
                    }
                });
                crate::widgets::field_probe::note("fx.key.despill", r.response.rect);
                if mode == 1 {
                    let repl = ["repl_r", "repl_g", "repl_b"];
                    let mut col = repl.map(|n| p.get(n).unwrap_or(0.0) as f32 / 255.0);
                    if crate::widgets::rgb_button(ui, &mut col, "repl", None) {
                        ch.base |= write_rgb8(p, repl, col);
                    }
                }
            });
        }
        FxInstance::Plugin(p) if p.id == "event_grid" => {
            let mut center = p.get("center") == Some(1.0);
            ui.horizontal(|ui| {
                if ui.checkbox(&mut center, tr(k::fx::CENTER)).changed() {
                    p.set("center", if center { 1.0 } else { 0.0 });
                    ch.base = true;
                }
            });
        }
        // the outline's line colour: three u8 rows of the plugin slot (plugin-api-barriers 4.1)
        FxInstance::Plugin(p) if p.id == "edges" => {
            let line = ["color_r", "color_g", "color_b"];
            ui.horizontal(|ui| {
                let mut col = line.map(|n| p.get(n).unwrap_or(0.0) as f32 / 255.0);
                ui.label(tr(k::fx::LINE_COLOR));
                if crate::widgets::rgb_button(ui, &mut col, "line", None) {
                    ch.base |= write_rgb8(p, line, col);
                }
            });
        }
        // the two duotone colors (a plugin slot since plugin-api-stage1, stage 4): its u8 rows
        FxInstance::Plugin(p) if p.id == "duotone" => {
            let rgb = |p: &kt_model::PluginSlot, n: [&str; 3]| -> [f32; 3] {
                n.map(|n| p.get(n).unwrap_or(0.0) as f32 / 255.0)
            };
            ui.horizontal(|ui| {
                let shadow = ["shadow_r", "shadow_g", "shadow_b"];
                let mut sh = rgb(p, shadow);
                ui.label(tr(k::fx::SHADOW_COLOR));
                if crate::widgets::rgb_button(ui, &mut sh, "shadow", None) {
                    ch.base |= write_rgb8(p, shadow, sh);
                }
                let high = ["high_r", "high_g", "high_b"];
                let mut hi = rgb(p, high);
                ui.label(tr(k::fx::HIGH_COLOR));
                if crate::widgets::rgb_button(ui, &mut hi, "high", None) {
                    ch.base |= write_rgb8(p, high, hi);
                }
            });
        }
        // the glow and shadow tints: three u8 rows of the plugin slot (plugin-api-barriers)
        FxInstance::Plugin(p) if p.id == "glow" || p.id == "drop_shadow" => {
            let tint = ["tint_r", "tint_g", "tint_b"];
            ui.horizontal(|ui| {
                let mut col = tint.map(|n| p.get(n).unwrap_or(0.0) as f32 / 255.0);
                ui.label(tr(k::fx::TINT));
                if crate::widgets::rgb_button(ui, &mut col, "tint", None) {
                    ch.base |= write_rgb8(p, tint, col);
                }
            });
        }
        // the radial blur's spin flag row (a plugin slot since plugin-api-barriers)
        FxInstance::Plugin(p) if p.id == "radial_blur" => {
            ui.horizontal(|ui| {
                let mut on = p.get("spin") == Some(1.0);
                if ui.checkbox(&mut on, tr(k::fx::SPIN)).changed() {
                    p.set("spin", if on { 1.0 } else { 0.0 });
                    ch.base = true;
                }
            });
        }
        FxInstance::Plugin(p) if p.id == "pitch_shift" => {
            // rule 19: the dialog must say WHERE to change what is not
            // in it — the pitch engine lives in the project settings
            ui.label(tr(k::fx::PITCH_ENGINE_NOTE));
        }
        // the datamosh codec's choice and flag rows (datamosh-codec-path): the encoded height, the
        // block size and the second input are combos, the vector swap a checkbox; the numeric rows
        // stay in the shared grid
        FxInstance::Plugin(p) if p.id == "datamosh" || p.id == "datamosh_sound" => {
            if let (true, Some(why)) = (p.id == "datamosh", kt_plugin_api::compute::unavailable_now()) {
                ui.colored_label(ui.visuals().warn_fg_color, crate::tf!(k::fx::COMPUTE_MISSING, why));
            }
            let combo = |ui: &mut egui::Ui, p: &mut kt_model::PluginSlot, row: &str, label: &str, items: &[&str], ch: &mut crate::widgets::ParamsChanged| {
                let mut v = p.get(row).unwrap_or(0.0) as usize;
                ui.horizontal(|ui| {
                    ui.label(label);
                    let r = egui::ComboBox::from_id_salt(("mosh", row)).selected_text(items[v.min(items.len() - 1)]).show_ui(ui, |ui| {
                        for (i, l) in items.iter().enumerate() {
                            let r = ui.selectable_value(&mut v, i, *l);
                            // the probe's name is built only for a dump (no allocation per frame)
                            if cfg!(test) || crate::widgets::field_probe::on() {
                                crate::widgets::field_probe::note(&format!("mosh.{row}.{i}"), r.rect);
                            }
                            if r.changed() {
                                p.set(row, i as f64);
                                ch.base = true;
                            }
                        }
                    });
                    if cfg!(test) || crate::widgets::field_probe::on() {
                        crate::widgets::field_probe::note(&format!("mosh.{row}"), r.response.rect);
                    }
                });
            };
            combo(ui, p, "lines", tr(k::fx::MOSH_LINES), &["144", "240", "360", "480", "720", "1080"], &mut ch);
            // the carrier (mosh-sharp): the codec decides at its height, the picture is the layer's size;
            // the picture's row only — the sound has no picture to carry
            if p.id == "datamosh" {
                ui.horizontal(|ui| {
                    let mut on = p.get("sharp") == Some(1.0);
                    let r = ui.checkbox(&mut on, tr(k::fx::MOSH_SHARP));
                    crate::widgets::field_probe::note("mosh.sharp", r.rect);
                    if r.changed() {
                        p.set("sharp", if on { 1.0 } else { 0.0 });
                        ch.base = true;
                    }
                });
            }
            combo(ui, p, "block", tr(k::fx::MOSH_BLOCK), &["16×16", "8×8"], &mut ch);
            // where the vectors come from is the slot's source (second-source-input): the node's source dot
            ui.horizontal(|ui| {
                let mut on = p.get("mv_swap") == Some(1.0);
                if ui.checkbox(&mut on, tr(k::fx::MOSH_SWAP)).changed() {
                    p.set("mv_swap", if on { 1.0 } else { 0.0 });
                    ch.base = true;
                }
            });
            // the stream's sound (sim-audio-pairs): one stream, one panel on both halves
            ui.separator();
            ui.label(egui::RichText::new(tr(k::fx::MOSH_SOUND)).strong());
            combo(ui, p, "audio_kbps", tr(k::fx::MOSH_AUDIO_KBPS), &["32", "64", "96", "128", "192"], &mut ch);
            let mut predict = p.get("audio_predict") == Some(1.0);
            if ui.checkbox(&mut predict, tr(k::fx::MOSH_AUDIO_PREDICT)).changed() {
                p.set("audio_predict", if predict { 1.0 } else { 0.0 });
                ch.base = true;
            }
        }
        // noise's colour flag row (a plugin slot since plugin-api-barriers 4.2)
        FxInstance::Plugin(p) if p.id == "noise" => {
            ui.horizontal(|ui| {
                let mut on = p.get("color") == Some(1.0);
                if ui.checkbox(&mut on, tr(k::fx::COLOR_NOISE)).changed() {
                    p.set("color", if on { 1.0 } else { 0.0 });
                    ch.base = true;
                }
            });
        }
        _ => {}
    }

    // --- frequency response graph of the equalizer (R.48, item 347) ------------------------------
    // Drawn BEFORE the grid: the drag edits the values
    // before the fields show them, and in one frame they are
    // already in sync. The fields remain: the graph complements them, it does not replace them.
    if f.tag() == "eq" {
        ch |= crate::eq_graph::draw(ui, f, bind.as_deref_mut(), hover);
    }
    // the crossover's band view: its frequencies dragged on the spectrum, through the same write (fx-graph-outputs D5)
    if crate::band_graph::is_band_split(f) {
        ch |= crate::band_graph::draw(ui, f, bind.as_deref_mut(), hover);
    }
    // the deck face of the VHS tape simulation: its switches, drums and heads (D11)
    if crate::deck_face::is_deck(f) {
        ch |= crate::deck_face::draw(ui, f, bind.as_deref_mut(), pubc);
    }
    // the curve editor of a slot with curve rows (color-curves D5): the form's content — such a
    // slot carries no numeric rows, and the grid below skips curve rows by type
    if crate::curve_editor::is_curves(f) {
        ch |= crate::curve_editor::draw(ui, f, hover);
    }

    // --- numeric parameters: one grid for all variants -------------------
    // linked to curves (R.38 items 15–16): for a parameter with a live curve the field edits the SELECTED KEY,
    // not the invisible base
    // LEADING NODE — its own form (R.64, section 5): groups,
    // X/Y pairs in one row, units, sliders and the frame scheme.
    // The bricks are the same, the value-writing rule is the same — only the layout changes.
    if f.is_lead_geometry() {
        ch |= crate::geomctl::transform_form(ui, f, bind, hover, pubc);
        return ch;
    }
    // camera_isp is drawn as its pipeline (camera-isp-simulation 3.1): stage blocks with bypasses
    if matches!(f.tag(), "camera_isp" | "camera_isp_sound") {
        ch |= crate::isp_panel::draw(ui, f, bind, pubc);
        return ch;
    }
    ch |= crate::widgets::params_grid_bound(ui, ("fxp", fx_display_name(f)), f, skip, bind, pubc);

    // --- tail: Pan3d camera and CamMotion keyframes ------------------------
    match f {
        // the pinned camera is the slot's camera row (R.29, D11.4), drawn here by its role
        f if f.uses_camera() => {
            let mut camera = f.pinned_camera();
            let before = camera;
            ui.horizontal(|ui| {
                ui.label(tr(k::fx::CAMERA));
                let sel = match camera {
                    None => tr(k::fx::CAMERA_ACTIVE).to_string(),
                    Some(id) => cameras
                        .iter()
                        .find(|(cid, _)| *cid == id.0)
                        .map(|(_, n)| n.clone())
                        .unwrap_or_else(|| format!("C{}", id.0)),
                };
                egui::ComboBox::from_id_salt("pan3dcam").selected_text(sel).show_ui(ui, |ui| {
                    ui.selectable_value(&mut camera, None, tr(k::fx::CAMERA_ACTIVE));
                    for (cid, name) in cameras {
                        ui.selectable_value(&mut camera, Some(kt_model::CameraId(*cid)), name.clone());
                    }
                });
            });
            if camera != before {
                f.set_pinned_camera(camera);
                ch.base = true;
            }
        }
        FxInstance::CamMotion { ease: true, keyframes, .. } => {
            ui.weak(crate::tf!(k::fx::KEYFRAMES_N, keyframes.len()));
            ui.horizontal(|ui| {
                if ui.button(tr(k::fx::ADD_KF)).clicked() {
                    let t = keyframes.last().map(|k| (k.t + 0.25).min(1.0)).unwrap_or(0.0);
                    keyframes.push(kt_model::CamKeyframe { t, pan_x: 0.0, pan_y: 0.0, zoom: 1.0 });
                    ch.base = true;
                }
                if !keyframes.is_empty() && ui.button(tr(k::fx::DROP_LAST)).clicked() {
                    keyframes.pop();
                    ch.base = true;
                }
            });
            // Pan-camera keys: the limits are DECLARED in
            // ONE place next to each other, and they are drawn
            // by the common row (R.66) — there are no `DragValue`s of their own in the windows
            let (t_row, x_row, y_row, z_row) = pan_key_rows();
            for (i, kf) in keyframes.iter_mut().enumerate() {
                ui.horizontal(|ui| {
                    ui.label(format!("#{i}"));
                    ch.base |= crate::widgets::plain_row(ui, &t_row, &mut kf.t).changed();
                    ch.base |= crate::widgets::pair_row(
                        ui,
                        "",
                        (&x_row, &mut kf.pan_x),
                        (&y_row, &mut kf.pan_y),
                    );
                    ch.base |= crate::widgets::plain_row(ui, &z_row, &mut kf.zoom).changed();
                });
            }
        }
        _ => {}
    }
    ch
}

/// The read-only boxes after an event's chain (fx-graph v1c, the owner's Q3): the morpher layers
/// that change it, bottom up (`Project::layers_over`, the render's rule), then its track's stage
/// when the track carries effects, with its sidechain key.
fn context_of(p: &kt_model::Project, c: &kt_model::ClipEvent) -> Vec<crate::widgets::ContextBox> {
    use crate::widgets::{ContextBox, ContextTarget};
    let mut out: Vec<ContextBox> = p
        .layers_over(c)
        .into_iter()
        .filter_map(|id| p.morphers.iter().find(|m| m.id == id))
        .map(|m| ContextBox {
            target: ContextTarget::Layer(m.id),
            label: crate::tf!(k::fx::graph::LAYER, m.id.0),
            count: m.patch.chain_for(c.kind).len(),
            key: None,
            lane: 0,
        })
        .collect();
    let lane = match c.kind {
        ClipKind::Video => LaneKind::Video,
        ClipKind::Audio => LaneKind::Audio,
    };
    if let Some(t) = p.track_at(lane, c.lane)
        && !t.fx.is_empty()
    {
        out.push(ContextBox {
            target: ContextTarget::Track(t.id),
            label: crate::track_window::track_name(p, t.id).unwrap_or_default(),
            count: t.fx.len(),
            key: kt_model::sidechain_keys(&t.fx, &t.fx_in).first().and_then(|k| crate::track_window::track_name(p, *k)),
            lane: 0,
        });
    }
    out
}

/// One event of the pair after the pair's editor (fx-graph D10): its spliced chain (the lead in it),
/// selection, master switch and what changed in its own indices.
struct PairOut {
    fx: Vec<kt_model::FxInstance>,
    bypass: Vec<bool>,
    auto: Vec<Vec<kt_model::ParamCurve>>,
    sel: crate::widgets::ChainSel,
    master: bool,
    /// The lane's wiring, the lead in it.
    w: Vec<kt_model::SlotInputs>,
    ch: crate::widgets::ChainChanged,
}

impl PairOut {
    fn new(master: bool) -> PairOut {
        PairOut {
            fx: Vec::new(),
            bypass: Vec::new(),
            auto: Vec::new(),
            sel: crate::widgets::ChainSel::Fx(0),
            master,
            w: Vec::new(),
            ch: crate::widgets::ChainChanged::default(),
        }
    }
}

/// The window's members as an A/V pair the pair editor shows (fx-graph D10): exactly one video and
/// one audio event of one link group, neither a generator nor a reel instance (their head is a
/// member's own and stays in the member's editor).
fn pair_of(m: &kt_model::TimelineModel, members: &[ClipId], doc: &kt_model::Project) -> Option<(ClipId, ClipId)> {
    let [x, y] = members else { return None };
    let (cx, cy) = (m.clip(*x)?, m.clip(*y)?);
    let plain = |c: &kt_model::ClipEvent| c.r#gen.is_none() && doc.sequence(c.media).is_none();
    if cx.link_group.is_none() || cx.link_group != cy.link_group || !plain(cx) || !plain(cy) {
        return None;
    }
    match (cx.kind, cy.kind) {
        (ClipKind::Video, ClipKind::Audio) => Some((*x, *y)),
        (ClipKind::Audio, ClipKind::Video) => Some((*y, *x)),
        _ => None,
    }
}

/// An event's chain as the editor shows it: bypass and curves to its length, a video event's
/// leading Geometry node spliced in at its place (the same splice as the member's own editor).
fn spliced(c: &kt_model::ClipEvent) -> (Vec<kt_model::FxInstance>, Vec<bool>, Vec<Vec<kt_model::ParamCurve>>, Option<usize>) {
    let mut fx = c.fx.clone();
    let mut bypass = c.fx_bypass.clone();
    bypass.resize(fx.len(), false);
    let mut auto = c.fx_auto.clone();
    auto.resize(fx.len(), Vec::new());
    let lp = (c.kind == ClipKind::Video).then(|| c.geometry_pos.min(fx.len()));
    if let Some(lp) = lp {
        fx.insert(lp, c.geometry.node());
        bypass.insert(lp, false);
        auto.insert(lp, c.geometry_auto.clone());
    }
    (fx, bypass, auto, lp)
}

/// The wires of the chain as the editor shows it: the leading Geometry node spliced in at its place
/// on the wiring (fx-graph-dag), `spliced`'s indices.
fn strip_links(c: &kt_model::ClipEvent) -> Vec<kt_model::fx_strip::Links> {
    let mut w = c.fx_in.clone();
    let n = c.fx.len();
    if c.kind == ClipKind::Video {
        kt_model::fx_graph::insert_lead(&mut w, n, c.geometry_pos.min(n));
        return kt_model::fx_strip::links_of(&w, n + 1, 0);
    }
    kt_model::fx_strip::links_of(&w, n, 0)
}

/// The wiring the model keeps, of the strip's: the leading Geometry node (slot `lead`) is the
/// event's field, not a slot.
fn unsplice(w: Vec<kt_model::SlotInputs>, n: usize, lead: Option<usize>) -> Vec<kt_model::SlotInputs> {
    match lead {
        Some(l) => kt_model::fx_strip::without_lead(&w, n, l).unwrap_or_default(),
        None => w,
    }
}

/// `extra` put after the strip slot `at` of an event whose chain branches (the picker's cells; the
/// click does the same through the node editor). A chain that refuses it stays as it is.
pub(crate) fn insert_after(c: &mut kt_model::ClipEvent, at: usize, extra: &[FxInstance]) {
    let (fx, bypass, auto, lead) = spliced(c);
    let n = fx.len();
    let mut s = kt_model::fx_strip::Strip::new(&strip_links(c), &vec![0; n]);
    s.block(0, Some(at), &[], extra.len());
    if at >= n || s.settle().is_err() {
        return;
    }
    let lead = lead.and_then(|l| s.from.iter().position(|id| *id == l));
    let fx_in = unsplice(s.wiring(0), s.from.len(), lead);
    let masks: Vec<Vec<kt_model::Mask>> = (0..n).map(|i| match lead_of(c) {
        Some(l) if i == l => Vec::new(),
        Some(l) if i > l => c.masks.slot(i - 1).to_vec(),
        _ => c.masks.slot(i).to_vec(),
    }).collect();
    let keep = || s.from.iter().enumerate().filter(|(k, _)| Some(*k) != lead).map(|(_, id)| *id);
    let new = c.fx.len() + extra.len();
    c.masks.slots = keep().map(|id| masks.get(id).cloned().unwrap_or_default()).collect();
    c.masks.canonicalize();
    c.fx_bypass = keep().map(|id| bypass.get(id).copied().unwrap_or(false)).collect();
    c.fx_auto = keep().map(|id| auto.get(id).cloned().unwrap_or_default()).collect();
    c.fx = keep().filter_map(|id| fx.get(id).or_else(|| extra.get(id.wrapping_sub(n))).cloned()).collect();
    debug_assert_eq!(c.fx.len(), new);
    c.fx_in = fx_in;
    if let Some(l) = lead {
        c.geometry_pos = l;
    }
}

fn lead_of(c: &kt_model::ClipEvent) -> Option<usize> {
    (c.kind == ClipKind::Video).then(|| c.geometry_pos.min(c.fx.len()))
}

/// The event's chain cut to a node of its strip (the Viewer's cut), or to its Source.
pub(crate) fn cut_to(c: &mut kt_model::ClipEvent, from: kt_model::fx_graph::Node) {
    let v = match from {
        kt_model::fx_graph::Node::Slot(i, _) => viewer_of(c, i, lead_of(c)),
        kt_model::fx_graph::Node::Source => crate::node_editor::Viewer { clip: c.id, keep: Vec::new(), lead_on: true, name: String::new(), view: Default::default(), views: &[] },
    };
    v.cut_event(c);
}

/// What a window keeps per slot of a chain goes with the slot.
fn move_views<V>(views: &mut std::collections::HashMap<(ClipId, usize), V>, id: ClipId, to: &kt_model::slot_addr::SlotMap) {
    let mine: Vec<usize> = views.keys().filter(|(c, s)| *c == id && *s < to.len()).map(|(_, s)| *s).collect();
    let taken: Vec<(usize, V)> = mine.into_iter().filter_map(|s| views.remove(&(id, s)).map(|v| (s, v))).collect();
    for (s, v) in taken {
        if let Some(n) = to[s] {
            views.insert((id, n), v);
        }
    }
}

/// A member's selection in the spliced chain's indices (the lead counted).
fn splice_sel(sel: crate::widgets::ChainSel, lp: Option<usize>) -> crate::widgets::ChainSel {
    use crate::widgets::ChainSel;
    match (sel, lp) {
        (ChainSel::Fx(i), Some(lp)) => ChainSel::Fx(if i >= lp { i + 1 } else { i }),
        (ChainSel::Lead, Some(lp)) => ChainSel::Fx(lp),
        (other, _) => other,
    }
}

/// The Viewer of strip slot `i` of an event's chain (fx-graph D11): the MODEL's slots that stay —
/// the node and its ancestors (the leading Geometry node is a field of the event, not a slot) — and
/// its name for the badge.
fn viewer_of(c: &kt_model::ClipEvent, i: usize, lead: Option<usize>) -> crate::node_editor::Viewer {
    let (slot, name) = match lead {
        Some(lp) if i == lp => (lp.checked_sub(1), crate::fx_editor::fx_display_name(&c.geometry.node()).to_string()),
        Some(lp) if i > lp => (Some(i - 1), c.fx.get(i - 1).map(|f| fx_display_name(f).to_string()).unwrap_or_default()),
        _ => (Some(i), c.fx.get(i).map(|f| fx_display_name(f).to_string()).unwrap_or_default()),
    };
    let keep = slot.map(|t| kt_model::fx_graph::ancestors(&c.fx_in, t)).unwrap_or_default();
    let views = crate::node_editor::ViewMode::of(c.kind, slot.filter(|_| lead != Some(i)).and_then(|t| c.fx.get(t)));
    crate::node_editor::Viewer { clip: c.id, keep, lead_on: lead.is_none_or(|lp| i >= lp), name, view: Default::default(), views }
}

// ---- the Bindings section (property-system, t5107) --------------------------------

/// One row of the Bindings section: the driven row and its driver in words.
pub(crate) struct BindRow {
    /// The driver's address text (`self/...`, `12/...`).
    pub(crate) addr: String,
    /// The driven row's caption ("Blur 2: radius").
    pub(crate) words: String,
    /// Where the curve lives.
    pub(crate) owner: kt_model::ParamOwner,
    pub(crate) param: String,
}

/// What to unlink when the section's remove is pressed; applied by the window after the
/// body (the same deferred path as the other ops).
enum BindOp {
    Fx { id: kt_model::ClipId, slot: usize, param: String },
    Generator { id: kt_model::ClipId, param: String },
    Geometry { id: kt_model::ClipId, param: String },
    Mask { id: kt_model::ClipId, slot: Option<usize>, mask: u32, param: String },
}

/// The event's bindings read from the DOCUMENT (built when the section stands open, never
/// per frame at rest): IN — this event's rows a source drives; OUT — this event's rows
/// that drive rows of other events. The generator's rows keep their own door on the head
/// (the section lists the chain, the Geometry node and the masks).
fn bindings_of(doc: &kt_model::Project, me: kt_model::ClipId) -> (Vec<BindRow>, Vec<(kt_model::ClipId, BindRow)>) {
    let mut ins = Vec::new();
    let mut outs = Vec::new();
    let Some(c) = doc.clips.iter().find(|c| c.id == me) else { return (ins, outs) };
    // a link's address names its DRIVER: a curve of mine with a link is IN wherever the
    // driver stands (self or another event); OUT is the other side — another event's curve
    // whose address names ME
    let mine = |owner: &kt_model::ParamOwner, curves: &[kt_model::ParamCurve], name: &str, ins: &mut Vec<BindRow>| {
        for cur in curves {
            let Some(text) = cur.source.link_path() else { continue };
            let Some(path) = kt_model::LinkPath::parse(text) else { continue };
            ins.push(BindRow {
                addr: path.to_text(),
                words: name.to_string(),
                owner: owner.clone(),
                param: cur.param.clone(),
            });
        }
    };
    for (slot, f) in c.fx.iter().enumerate() {
        let mut name = crate::fx_editor::fx_display_name(f).to_string();
        if c.fx.iter().filter(|x| x.tag() == f.tag()).count() > 1 {
            let n = c.fx.iter().take(slot + 1).filter(|x| x.tag() == f.tag()).count();
            name = format!("{name} {n}");
        }
        if let Some(v) = c.fx_auto.get(slot) {
            mine(&kt_model::ParamOwner::FxSlot { slot }, v, &name, &mut ins);
        }
    }
    if c.kind == kt_model::ClipKind::Video {
        mine(&kt_model::ParamOwner::Geometry, &c.geometry_auto, &tr(k::fx::LEAD_GEOMETRY), &mut ins);
    }
    for (slot, m) in c.masks.iter() {
        let owner = kt_model::ParamOwner::Mask { slot, mask: m.id };
        mine(&owner, &m.auto, &m.name, &mut ins);
    }
    for other in &doc.clips {
        if other.id == me {
            continue;
        }
        let mut theirs = |owner: &kt_model::ParamOwner, curves: &[kt_model::ParamCurve], name: &str| {
            for cur in curves {
                let Some(text) = cur.source.link_path() else { continue };
                let Some(path) = kt_model::LinkPath::parse(text) else { continue };
                if path.clip == Some(me) {
                    outs.push((
                        other.id,
                        BindRow { addr: path.to_text(), words: name.to_string(), owner: owner.clone(), param: cur.param.clone() },
                    ));
                }
            }
        };
        for (slot, f) in other.fx.iter().enumerate() {
            let mut name = crate::fx_editor::fx_display_name(f).to_string();
            if other.fx.iter().filter(|x| x.tag() == f.tag()).count() > 1 {
                let n = other.fx.iter().take(slot + 1).filter(|x| x.tag() == f.tag()).count();
                name = format!("{name} {n}");
            }
            if let Some(v) = other.fx_auto.get(slot) {
                theirs(&kt_model::ParamOwner::FxSlot { slot }, v, &name);
            }
        }
        if other.kind == kt_model::ClipKind::Video {
            theirs(&kt_model::ParamOwner::Geometry, &other.geometry_auto, &tr(k::fx::LEAD_GEOMETRY));
        }
        // the generator's rows and the masks are legal targets as anywhere (the delta says
        // "the rows of OTHER events" without restriction)
        if let Some(g) = &other.r#gen {
            theirs(&kt_model::ParamOwner::Generator, &other.gen_auto, &crate::gen_ui::kind_name(g));
        }
        for (slot, m) in other.masks.iter() {
            let owner = kt_model::ParamOwner::Mask { slot, mask: m.id };
            theirs(&owner, &m.auto, &m.name);
        }
    }
    (ins, outs)
}

/// The Bindings section of the effects window (the owner's з6: no place answered "what
/// drives what"): two lists with show and remove, one click each; no new window (rule 22).
/// It stands with the anchor's own form, after its masks section and before its curve
/// block — the window's sections show at the stand size (t4606; the re-review's
/// must-fix). The lists are cached by the model's (instance, revision) and are built
/// ONLY while the header stands open: at rest, and with the header closed, the section
/// costs nothing (t1914, ui-frame-cost).
fn bindings_section(
    ui: &mut egui::Ui,
    doc: &kt_model::Project,
    me: kt_model::ClipId,
    ops: &mut Vec<BindOp>,
    ed: &mut FxEditor,
    key: (u64, u64),
) {
    let hid = egui::Id::new(("bindings", me.0));
    // the header's fold BEFORE anything is built: no memory yet means the first frame,
    // and `default_open(true)` opens both branches there (t5107's own lesson)
    let open = egui::collapsing_header::CollapsingState::load(ui.ctx(), hid)
        .is_none_or(|s| s.is_open());
    if !open {
        let r = egui::CollapsingHeader::new(tr(k::fx::BINDINGS)).id_salt(("bindings", me.0)).default_open(true).show(ui, |_ui| {});
        crate::widgets::field_probe::note("grp.bindings", r.header_response.rect);
        return;
    }
    let FxEditor { selected, auto_views, bindings_cache, .. } = ed;
    if bindings_cache.as_ref().is_none_or(|(k, _, _)| *k != key) {
        let (ins, outs) = bindings_of(doc, me);
        *bindings_cache = Some((key, ins, outs));
    }
    let Some((_, ins, outs)) = bindings_cache.as_ref() else { return };
    if ins.is_empty() && outs.is_empty() {
        // the SAME open state as the non-empty branch: the header remembers its first
        // frame's fold, and a closed first frame would keep the entries hidden for ever
        let r = egui::CollapsingHeader::new(tr(k::fx::BINDINGS)).id_salt(("bindings", me.0)).default_open(true).show(ui, |ui| {
            ui.label(egui::RichText::new(tr(k::fx::BINDINGS_NONE)).weak());
        });
        crate::widgets::field_probe::note("grp.bindings", r.header_response.rect);
        return;
    }
    let r = egui::CollapsingHeader::new(tr(k::fx::BINDINGS)).id_salt(("bindings", me.0)).default_open(true).show(ui, |ui| {
        if !ins.is_empty() {
            ui.label(egui::RichText::new(tr(k::fx::DRIVE_THIS)).strong());
            for b in ins.iter() {
                ui.horizontal(|ui| {
                    let r = ui.label(egui::RichText::new(format!("{} <- {}", b.words, b.addr)));
                    crate::widgets::field_probe::note(&format!("bindings.in.{}", b.addr), r.rect);
                    // "show" only where it acts: the chain's and the Geometry node's IN
                    // entries carry it (the delta); the masks' entries have remove without
                    // show — a button that does nothing is a lie about the state (rule 33;
                    // the re-review's must-fix). IN never holds generator rows: they keep
                    // their own door on the window's head.
                    let show = matches!(
                        b.owner,
                        kt_model::ParamOwner::FxSlot { .. } | kt_model::ParamOwner::Geometry
                    );
                    let show_r = show.then(|| {
                        let r = ui.small_button(tr(k::fx::BINDINGS_SHOW));
                        crate::widgets::field_probe::note(&format!("bindings.show.{}", b.addr), r.rect);
                        r
                    });
                    if show_r.is_some_and(|r| r.clicked()) {
                        // open the row's own block: the slot (or the lead) is selected,
                        // the curve becomes active in its view
                        match &b.owner {
                            kt_model::ParamOwner::FxSlot { slot } => {
                                selected.insert(me, crate::widgets::ChainSel::Fx(*slot));
                                if let Some(v) = auto_views.get_mut(&(me, *slot)) {
                                    v.active = 0;
                                }
                            }
                            kt_model::ParamOwner::Geometry => {
                                selected.insert(me, crate::widgets::ChainSel::Lead);
                            }
                            // the gate above admits no other owner here
                            _ => {}
                        }
                    }
                    let rem = ui.small_button(tr(k::fx::BINDINGS_REMOVE));
                    crate::widgets::field_probe::note(&format!("bindings.remove.{}", b.addr), rem.rect);
                    if rem.clicked() {
                        match &b.owner {
                            kt_model::ParamOwner::FxSlot { slot } => ops.push(BindOp::Fx { id: me, slot: *slot, param: b.param.clone() }),
                            kt_model::ParamOwner::Geometry => ops.push(BindOp::Geometry { id: me, param: b.param.clone() }),
                            kt_model::ParamOwner::Mask { slot, mask } => ops.push(BindOp::Mask { id: me, slot: *slot, mask: *mask, param: b.param.clone() }),
                            _ => {}
                        }
                    }
                });
            }
        }
        if !outs.is_empty() {
            ui.label(egui::RichText::new(tr(k::fx::DRIVE_OTHERS)).strong());
            for (to, b) in outs.iter() {
                ui.horizontal(|ui| {
                    let r = ui.label(egui::RichText::new(format!("#{}: {} <- {}", to.0, b.words, b.addr)));
                    crate::widgets::field_probe::note(&format!("bindings.out.{}", b.addr), r.rect);
                    let rem = ui.small_button(tr(k::fx::BINDINGS_REMOVE));
                    crate::widgets::field_probe::note(&format!("bindings.remove.{}", b.addr), rem.rect);
                    if rem.clicked() {
                        match &b.owner {
                            kt_model::ParamOwner::FxSlot { slot } => ops.push(BindOp::Fx { id: *to, slot: *slot, param: b.param.clone() }),
                            kt_model::ParamOwner::Generator => ops.push(BindOp::Generator { id: *to, param: b.param.clone() }),
                            kt_model::ParamOwner::Geometry => ops.push(BindOp::Geometry { id: *to, param: b.param.clone() }),
                            kt_model::ParamOwner::Mask { slot, mask } => ops.push(BindOp::Mask { id: *to, slot: *slot, mask: *mask, param: b.param.clone() }),
                            _ => {}
                        }
                    }
                });
            }
        }
    });
    crate::widgets::field_probe::note("grp.bindings", r.header_response.rect);
}

/// The section's removals, applied by the window after the body: one command per click,
/// one undo step.
fn apply_binding_ops(app: &mut KtApp, ops: Vec<BindOp>) {
    for op in ops {
        let cmd = match op {
            BindOp::Fx { id, slot, param } => {
                let mut p = app.model.project().clone();
                let Some(c) = p.clips.edit_where(|c| c.id == id) else { continue };
                let Some(v) = c.fx_auto.get_mut(slot) else { continue };
                for cur in v.iter_mut() {
                    if cur.param == param && !cur.source.is_keys() {
                        cur.source = kt_model::CurveSource::Keys;
                    }
                }
                Command::SetFxAuto { id, auto: c.fx_auto.clone() }
            }
            BindOp::Generator { id, param } => {
                let mut p = app.model.project().clone();
                let Some(c) = p.clips.edit_where(|c| c.id == id) else { continue };
                for cur in c.gen_auto.iter_mut() {
                    if cur.param == param && !cur.source.is_keys() {
                        cur.source = kt_model::CurveSource::Keys;
                    }
                }
                Command::SetClipGenAuto { id, auto: c.gen_auto.clone() }
            }
            BindOp::Geometry { id, param } => {
                let mut p = app.model.project().clone();
                let Some(c) = p.clips.edit_where(|c| c.id == id) else { continue };
                for cur in c.geometry_auto.iter_mut() {
                    if cur.param == param && !cur.source.is_keys() {
                        cur.source = kt_model::CurveSource::Keys;
                    }
                }
                Command::SetGeometry { id, geometry: c.geometry, pos: c.geometry_pos, auto: c.geometry_auto.clone() }
            }
            BindOp::Mask { id, slot, mask, param } => {
                let mut p = app.model.project().clone();
                let Some(c) = p.clips.edit_where(|c| c.id == id) else { continue };
                for m in c.masks.list_mut(slot).iter_mut() {
                    if m.id == mask {
                        for cur in m.auto.iter_mut() {
                            if cur.param == param && !cur.source.is_keys() {
                                cur.source = kt_model::CurveSource::Keys;
                            }
                        }
                    }
                }
                c.masks.canonicalize();
                Command::SetMasks { id, masks: c.masks.clone() }
            }
        };
        app.apply(cmd);
    }
}
