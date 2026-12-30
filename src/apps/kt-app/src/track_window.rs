//! TRACK WINDOW (R.62, change B): properties and the chain in one place.
//!
//! Why one window and not two: a track has exactly six things to edit —
//! name, level, blend mode, three switches — and the chain. To split
//! them over two windows would mean making the person open a second one for a neighbouring
//! field (rule 13 — space is dear, and so is attention).
//!
//! The chain is THE SAME `node_editor::chain_graph` as for an event and
//! for the morpher (rule 17): if they diverged, an effect on a track would behave
//! differently from one on an event. There is deliberately no automation widget here:
//! a track has no curves (its key is the timeline tick — that is the next change),
//! and an attempt to set a key is rejected with a reason, not silently.

use crate::app::KtApp;
use crate::i18n::{k, tr};
use eframe::egui;
use kt_model::{BlendMode, Command, HasParams, LaneKind, TrackId, TrackProps};

pub struct TrackWindow {
    pub id: TrackId,
    /// a snapshot at opening: “Cancel” rolls back the WHOLE session.
    pub backup: TrackProps,
    pub fx_backup: (Vec<kt_model::FxInstance>, Vec<bool>, bool),
    /// gesture token: the whole session of the window is ONE history step (as for the FX window).
    pub gesture: u64,
    pub picker_query: String,
    /// a snapshot of the KEY track’s chain at the moment of opening: its compressor
    /// is edited from this same window, so “Cancel” must restore it too.
    pub key_backup: Option<(TrackId, Vec<kt_model::FxInstance>, Vec<bool>)>,
    /// The track's masks at opening (shape-masks) — "Cancel" returns them too.
    pub mask_backup: Vec<kt_model::Mask>,
    /// The Auto-ducking section's state at opening (auto-ducking-by-role MF-1): the
    /// section's edits land live under the window's gesture, so "Cancel" returns
    /// them too — `None` restores a track that had no ducking.
    pub duck_backup: Option<kt_model::Ducking>,
    /// The audio tracks' chains at opening (track-device-sound): a video track's device halves land
    /// on its sound track — the default one the model links, or any the row picks — so "Cancel"
    /// restores every audio track this session changed.
    pub audio_backup: Vec<(TrackId, Vec<kt_model::FxInstance>, Vec<bool>, bool)>,
    /// The tracks' wiring at opening (fx-graph-dag).
    pub wire_backup: Vec<(TrackId, Vec<kt_model::SlotInputs>)>,
    pub selected: crate::widgets::ChainSel,
    pub focus: bool,
    pub open: bool,
}

/// A track's name as the timeline's header shows it (its label by its rank among its kind).
pub(crate) fn track_name(p: &kt_model::Project, id: TrackId) -> Option<String> {
    let i = p.tracks.iter().position(|t| t.id == id)?;
    let t = &p.tracks[i];
    let lane = p.tracks.iter().take(i).filter(|o| o.kind == t.kind).count() as u32;
    Some(t.label(lane))
}

/// whether it is a compressor is a question asked three times in the ducking form.
fn is_comp(f: &kt_model::FxInstance) -> bool {
    f.tag() == "compressor"
}

/// The key is the compressor slot's SOUND source (second-source-input): a track by id.
fn key_of(track: TrackId) -> kt_model::sources::SourceRef {
    kt_model::sources::SourceRef::new(kt_model::sources::SourceOf::Track(track))
}

/// Assign the key to the FIRST compressor of the chain; if there is none — create one (the person
/// chose a key, so the device is needed for it, and it is not
/// obliged to search for it in the catalogue). Removing the key does NOT delete the device: rule 20 —
/// nothing is switched off by itself. The key is the slot's source, so the wiring changes with it.
fn set_key(
    fx: &mut Vec<kt_model::FxInstance>,
    bypass: &mut Vec<bool>,
    fx_in: &mut Vec<kt_model::SlotInputs>,
    key: Option<TrackId>,
) {
    let slot = match fx.iter().position(is_comp) {
        Some(i) => i,
        None if key.is_some() => {
            fx.push(kt_model::FxInstance::builtin("compressor"));
            bypass.push(false);
            fx.len() - 1
        }
        None => return,
    };
    kt_model::set_key_source(fx, fx_in, slot, key.map(key_of));
}

impl KtApp {
    /// A track's chain: its slots, and its wires with them as one step when the chain branches (or
    /// did, fx-graph-dag D6); a chain that does not is the window session's step.
    fn set_track_chain(&mut self, id: TrackId, fx: Vec<kt_model::FxInstance>, bypass: Vec<bool>, fx_in: Option<Vec<kt_model::SlotInputs>>, gesture: u64) {
        let now = self.model.project().track(id).map(|t| t.fx_in.clone()).unwrap_or_default();
        let set = Command::SetTrackFx { id, fx, bypass };
        match fx_in.filter(|w| !w.is_empty() || !now.is_empty()) {
            Some(fx_in) => {
                self.apply_batch(vec![set, Command::SetTrackFxIn { id, fx_in }]);
            }
            None => {
                self.apply_coalesced(set, gesture);
            }
        }
    }

    /// Open the track window. We do not make a second window for the same track —
    /// as with the FX window (it drives the whole link group in one session).
    pub fn open_track_window(&mut self, id: TrackId) {
        if self.track_win.as_ref().is_some_and(|w| w.id == id) {
            return;
        }
        let Some(t) = self.model.project().track(id) else { return };
        self.track_win = Some(TrackWindow {
            key_backup: None,
            audio_backup: if t.kind == LaneKind::Video {
                self.model
                    .project()
                    .tracks
                    .iter()
                    .filter(|a| a.kind == LaneKind::Audio)
                    .map(|a| (a.id, a.fx.clone(), a.fx_bypass.clone(), a.fx_off))
                    .collect()
            } else {
                Vec::new()
            },
            id,
            wire_backup: self.model.project().tracks.iter().map(|t| (t.id, t.fx_in.clone())).collect(),
            backup: t.props(),
            fx_backup: (t.fx.clone(), t.fx_bypass.clone(), t.fx_off),
            mask_backup: t.masks.clone(),
            duck_backup: t.ducking.clone(),
            gesture: self.gesture_counter,
            picker_query: String::new(),
            selected: crate::widgets::ChainSel::Fx(0),
            focus: true,
            open: true,
        });
    }

    /// The FX badge opens the same window — rule 17 (paired paths lead to
    /// one body).
    pub fn open_track_fx(&mut self, id: TrackId) {
        self.open_track_window(id);
    }

    pub(crate) fn draw_track_window(&mut self, ctx: &egui::Context) {
        let Some(mut w) = self.track_win.take() else { return };
        let Some(track) = self.model.project().track(w.id).cloned() else { return };
        let lane = self
            .model
            .project()
            .rows()
            .into_iter()
            .filter(|(k, _)| *k == track.kind)
            .map(|(_, l)| l)
            .find(|l| {
                self.model.project().track_at(track.kind, *l).map(|t| t.id) == Some(w.id)
            })
            .unwrap_or(0);
        let name_id = egui::Id::new(("track_name", w.id.0));
        let mut open = w.open;
        let mut cancel = false;
        // the key whose "Analyze" was pressed (chroma-key-upgrade D7)
        let mut analyze: Option<usize> = None;
        let mut props = track.props();
        let (mut fx, mut bypass) = (track.fx.clone(), track.fx_bypass.clone());
        let mut fx_off = track.fx_off;
        let mut changed_props = false;
        // pasting a chain may bring envelopes; a track has nowhere to put them —
        // we say so ALOUD (rule 16)
        let mut curves_dropped = false;
        // a stream device put on a track — refused aloud (found-defects 820)
        let mut stream_refused = false;
        let mut mask_out: Option<(crate::maskctl::MaskOwner, Option<Vec<kt_model::Mask>>, crate::masks::ListOut)> = None;
        let mut changed_fx = false;
        let mut hover: Option<String> = None;
        // edits of the KEY track’s compressor are collected here and sent
        // after drawing — in the same window session and the same history step
        let mut key_edit: Option<(TrackId, Vec<kt_model::FxInstance>, Vec<bool>)> = None;
        // the AUTO-DUCKING rule set edited in the section (auto-ducking-by-role 3.1): sent as
        // ONE SetDucking under the session's gesture; `None` inside — the rules removed
        let mut duck_edit: Option<Option<kt_model::Ducking>> = None;
        // the workspace's remembered defaults (rule 23) touched by this frame's edits
        let mut defaults_edit: Option<crate::user_store::DuckDefaults> = None;
        // the sound track's chain edited from the pair's graph (track-device-sound)
        // a gesture the graph refused, in words; a chain that branches sends its wires with its slots
        // (fx-graph-dag D8)
        let mut graph_refused: Option<String> = None;
        let mut wiring: Option<Vec<kt_model::SlotInputs>> = None;
        let mut sound_wiring: Option<Vec<kt_model::SlotInputs>> = None;
        let mut sound_edit: Option<(TrackId, Vec<kt_model::FxInstance>, Vec<bool>, bool)> = None;
        // a video track's sound track and its chain (the pair's second lane)
        let sound_track = track.sound.and_then(|sid| self.model.project().track(sid).cloned());
        // a source dot dragged out of the graph: the pick of this track's (or its sound track's) slot
        let mut src_pick: Option<crate::source_ui::SourcePick> = None;
        let mut src_show: Option<(kt_model::sources::SourceRef, bool)> = None;
        let src_doc = self.model.doc_arc();
        // the sound track's name beside the sound halves' dot (a video track's pair graph)
        let sound_name = sound_track
            .as_ref()
            .and_then(|t| {
                let p = self.model.project();
                let lane = p.tracks.iter().filter(|x| x.kind == LaneKind::Audio).position(|x| x.id == t.id)?;
                Some(t.label(lane as u32))
            })
            .unwrap_or_default();
        let title = crate::tf!(k::track::TITLE, track.label(lane));
        let win = crate::window_shell::Shell::new(
            egui::Id::new(("track_window", w.id.0)),
            title,
            crate::window_shell::Kind::Tool,
        )
            .detachable("track_window")
            .width(520.0, [380.0, 220.0])
            .remember("track_window")
            .probe("win.track")
            .show(ctx, |ui| {
                // THE BODY — IN A SCROLL, the buttons BELOW it (rule 1: to hit
                // with a mouse on the first try). With two ducking compressors the window
                // outgrew the screen, and “Close” with “Cancel” went past the edge —
                // caught by t775. The scroll is the common one (`window_body`): the
                // window's own copy grew 30 points a frame for six frames after opening
                // (t918, shared-window-shell).
                crate::widgets::window_body(ui, |ui| {
                egui::Grid::new("track_props").num_columns(2).show(ui, |ui| {
                    ui.label(tr(k::track::NAME));
                    let r = ui.add(
                        egui::TextEdit::singleline(&mut props.name)
                            .id(egui::Id::new(("track_name", w.id.0)))
                            .desired_width(160.0),
                    );
                    crate::widgets::field_probe::note("track.name", r.rect);
                    if w.focus {
                        r.request_focus();
                        w.focus = false;
                    }
                    changed_props |= r.changed();
                    ui.end_row();

                    // LEVEL — by kind and with limits FROM THE PASSPORT (R.62):
                    // the window has no literals of its own, otherwise they would diverge from the
                    // model (the Gain precedent in R.33)
                    if let Some(spec) = track.param_spec("gain_db") {
                        ui.label(tr(k::track::LEVEL));
                        changed_props |= crate::widgets::plain_row(
                            ui,
                            &crate::widgets::NumRow {
                                label: "",
                                probe: "track.level",
                                unit: spec.unit,
                                min: spec.min,
                                max: spec.max,
                                step: spec.step,
                                slider: None,
                            },
                            &mut props.gain_db,
                        )
                        .changed();
                        ui.end_row();
                    }
                    if let Some(spec) = track.param_spec("opacity") {
                        ui.label(tr(k::track::OPACITY));
                        changed_props |= crate::widgets::plain_row(
                            ui,
                            &crate::widgets::NumRow {
                                label: "",
                                probe: "track.opacity",
                                unit: spec.unit,
                                min: spec.min,
                                max: spec.max,
                                step: spec.step,
                                slider: None,
                            },
                            &mut props.opacity,
                        )
                        .changed();
                        ui.end_row();
                    }
                });
                // BLEND MODE AND SWITCHES — with THEIR OWN rows, not
                // grid cells. The nine blend-mode buttons wrap onto a
                // second row, and `Grid` does not measure the height of the WRAP: in the
                // live window the second row of buttons ran into
                // “Switches” (rule 7, caught by the track.py scenario).
                if track.kind == LaneKind::Video {
                    ui.label(tr(k::track::BLEND));
                    ui.horizontal_wrapped(|ui| {
                        for m in BlendMode::ALL {
                            let r = ui.selectable_value(&mut props.blend, m, blend_label(m));
                            crate::widgets::field_probe::note(
                                &format!("track.blend.{}", m.tag()),
                                r.rect,
                            );
                            changed_props |= r.changed();
                        }
                    });
                }
                ui.label(tr(k::track::SWITCHES));
                ui.horizontal(|ui| {
                    if track.kind.has_switches() {
                        let r = ui.checkbox(&mut props.mute, tr(k::track::MUTE));
                        crate::widgets::field_probe::note("track.mute", r.rect);
                        changed_props |= r.changed();
                        let r = ui.checkbox(&mut props.solo, tr(k::track::SOLO));
                        crate::widgets::field_probe::note("track.solo", r.rect);
                        changed_props |= r.changed();
                    }
                    let r = ui.checkbox(&mut props.lock, tr(k::track::LOCK));
                    crate::widgets::field_probe::note("track.lock", r.rect);
                    changed_props |= r.changed();
                });
                // DEVICE SOUND (track-device-sound, kkt-26.11.18b line 29): which audio track plays a
                // simulated device's sound — shown while the chain holds a device or a link exists
                // (rule 9: no dead control)
                if track.kind == LaneKind::Video && (props.sound.is_some() || has_device(&fx)) {
                    let p = self.model.project();
                    let offers: Vec<(TrackId, String)> = p
                        .tracks
                        .iter()
                        .filter(|t| t.kind == LaneKind::Audio)
                        .enumerate()
                        .filter(|(_, t)| kt_model::sound_link_ok(&p.tracks, w.id, Some(t.id)))
                        .map(|(i, t)| (t.id, t.label(i as u32)))
                        .collect();
                    let name_of = |id: Option<TrackId>| match id {
                        Some(id) => offers
                            .iter()
                            .find(|(i, _)| *i == id)
                            .map(|(_, n)| n.clone())
                            .or_else(|| track_name(p, id))
                            .unwrap_or_default(),
                        None => tr(k::track::SOUND_NONE).to_string(),
                    };
                    ui.horizontal(|ui| {
                        ui.label(tr(k::track::SOUND));
                        let cb = egui::ComboBox::from_id_salt(("track_sound", w.id.0))
                            .selected_text(name_of(props.sound))
                            .show_ui(ui, |ui| {
                                let mut pick = props.sound;
                                let r = ui.selectable_value(&mut pick, None, tr(k::track::SOUND_NONE));
                                crate::widgets::field_probe::note("track.sound.none", r.rect);
                                for (id, name) in &offers {
                                    let r = ui.selectable_value(&mut pick, Some(*id), name);
                                    crate::widgets::field_probe::note(&format!("track.sound.{}", id.0), r.rect);
                                }
                                if pick != props.sound {
                                    props.sound = pick;
                                    changed_props = true;
                                }
                            });
                        crate::widgets::field_probe::note("track.sound", cb.response.rect);
                        crate::app::hint_into(&mut hover, cb.response, tr(k::track::SOUND_HINT));
                    });
                }
                // THE CHAIN — the same strip as for an event (rule 17).
                // Service rows are not given it: they have no effects.
                if track.kind.has_switches() {
                    ui.separator();
                    let mut auto: Vec<Vec<kt_model::ParamCurve>> = Vec::new();
                    let mut preset_save = None;
                    let mut preset_action = None;
                    let mut picked = None;
                    let audio = track.kind == LaneKind::Audio;
                    let mut chain_on = !fx_off;
                    // presets — only those legitimate for this kind of chain
                    let rows: Vec<crate::user_store::PresetRow> = self
                        .presets
                        .rows()
                        .iter()
                        .filter(|r| if audio { r.audio_ok } else { r.video_ok })
                        .cloned()
                        .collect();
                    let track_keys: Vec<(usize, String)> = {
                        let p = self.model.project();
                        kt_model::key_sources(&fx, &track.fx_in)
                            .into_iter()
                            .filter_map(|(i, src)| {
                                let kt_model::sources::SourceOf::Track(id) = src.of else { return None };
                                track_name(p, id).map(|n| (i, n))
                            })
                            .collect()
                    };
                    // A VIDEO TRACK AND ITS SOUND TRACK — one graph (track-device-sound, fx-graph
                    // D10's pair editor): the sound track's chain on the sound lane, a switch per lane
                    let n_v = fx.len();
                    let mut lanes: Vec<u8> = Vec::new();
                    let mut links = kt_model::fx_strip::links_of(&track.fx_in, n_v, 0);
                    let mut a_on = true;
                    let pair = sound_track.as_ref().filter(|_| track.kind == LaneKind::Video);
                    if let Some(st) = pair {
                        let mut sb = st.fx_bypass.clone();
                        sb.resize(st.fx.len(), false);
                        bypass.resize(n_v, false);
                        fx.extend(st.fx.iter().cloned());
                        bypass.extend(sb);
                        links.extend(kt_model::fx_strip::links_of(&st.fx_in, st.fx.len(), n_v));
                        lanes = std::iter::repeat_n(0, n_v).chain(std::iter::repeat_n(1, st.fx.len())).collect();
                        a_on = !st.fx_off;
                    }
                    let ch = crate::node_editor::chain_graph(
                        ui,
                        ("track", w.id.0),
                        crate::widgets::ChainEdit {
                            fx: &mut fx,
                            bypass: &mut bypass,
                            auto: &mut auto,
                            selected: &mut w.selected,
                            master_on: &mut chain_on,
                            head: None,
                            presets: crate::widgets::ChainPresets {
                                rows: &rows,
                                save: &mut preset_save,
                                action: &mut preset_action,
                            },
                            context: Vec::new(),
                            // the ducking key: a dashed wire from the key track into its compressor
                            keys: track_keys,
                            lane_of: pair.map(|_| &mut lanes),
                            master2: pair.map(|_| &mut a_on),
                            links: &mut links,
                            viewer: false,
                                                deep: self.model.project().settings.precision.is_deep(),
},
                        if pair.is_some() { crate::fx_registry::PickKinds::Both } else { audio.into() },
                        &mut w.picker_query,
                        &mut self.fx_clipboard,
                        kt_time::Tick::ZERO,
                        &mut hover,
                        &mut crate::widgets::ChainCtx {
                            // the strip addresses the chain by its id; a track has no event,
                            // and “zero” here means “not a clip”
                            chain: kt_model::ClipId(0),
                            picked: &mut picked,
                            sources: Some(&crate::source_ui::ReelSources { project: &src_doc, row: None }),
                            sound_home: pair.map(|_| sound_name.as_str()),
                        },
                        None,
                    );
                    src_show = src_show.or(ch.show_source);
                    if ch.pick_home {
                        src_pick = Some(crate::source_ui::SourcePick {
                            owner: crate::source_ui::PickOwner::Home(w.id),
                            slot: 0,
                            sound: true,
                        });
                    }
                    // the pair's virtual index: this track's slots, then its sound track's
                    if let Some(i) = ch.pick_source {
                        let (owner, slot) = match &sound_track {
                            Some(st) if pair.is_some() && i >= n_v => (st.id, i - n_v),
                            _ => (w.id, i),
                        };
                        let sound = pair.is_some_and(|_| lanes.get(i).copied().unwrap_or(0) == 1) || audio;
                        src_pick = Some(crate::source_ui::SourcePick { owner: crate::source_ui::PickOwner::Track(owner), slot, sound });
                    }
                    changed_fx |= ch.any();
                    fx_off = !chain_on;
                    // THE SELECTED SLOT'S FORM, as in the event's window (found-defects 1004): the node shows
                    // three main rows, and a key has fourteen. The ducking compressor has its own below
                    if let crate::widgets::ChainSel::Fx(i) = w.selected
                        && let Some(f) = fx.get_mut(i)
                        && !(audio && is_comp(f))
                        && let Some(p) = crate::widgets::group(ui, "track.params", tr(k::grp::PARAMS), |ui| {
                            crate::fx_editor::draw_video_fx_params(ui, f, None, &[], track.kind == LaneKind::Video, &mut hover, None)
                        })
                    {
                        changed_fx |= p.any();
                        if p.analyze {
                            analyze = Some(i);
                        }
                    }
                    if let Some(why) = ch.refused.clone() {
                        graph_refused = Some(why);
                    }
                    if ch.wires {
                        let of = if pair.is_some() { lanes.clone() } else { vec![0; links.len()] };
                        wiring = Some(kt_model::fx_strip::wiring_of(&links, &of, 0));
                        sound_wiring = pair.map(|_| kt_model::fx_strip::wiring_of(&links, &of, 1));
                    }
                    // split the pair back by lane; a side that did not change sends nothing (D10:
                    // a stale side re-pairs a removed device)
                    if let Some(st) = pair {
                        let (mut vf, mut vb, mut af, mut ab) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
                        for (i, f) in fx.drain(..).enumerate() {
                            let b = bypass.get(i).copied().unwrap_or(false);
                            if lanes.get(i).copied().unwrap_or(0) == 1 {
                                af.push(f);
                                ab.push(b);
                            } else {
                                vf.push(f);
                                vb.push(b);
                            }
                        }
                        trim_bypass(&mut vb);
                        trim_bypass(&mut ab);
                        fx = vf;
                        bypass = vb;
                        if af != st.fx || !same_bypass(&ab, &st.fx_bypass) || a_on == st.fx_off || sound_wiring.as_ref().is_some_and(|w| *w != st.fx_in) {
                            sound_edit = Some((st.id, af, ab, !a_on));
                        }
                    }
                    // DATAMOSH ON A TRACK — A REFUSAL WITH A REASON (found-defects 820). A stream
                    // stage decodes an EVENT's own stream (the event before it on the lane, its
                    // history); a track has no stream of its own, the engine skips the slot there,
                    // and a dead slot is rule 9. One door after the graph: the picker, a paste and a
                    // preset all land here. Slots an older project already holds stay as they are.
                    if track.kind == LaneKind::Video {
                        let had = track.fx.iter().filter(|f| f.is_stream()).count();
                        if fx.iter().filter(|f| f.is_stream()).count() > had && wiring.is_some() {
                            // in a chain that branches the whole gesture is refused
                            (fx, bypass, wiring) = (track.fx.clone(), track.fx_bypass.clone(), None);
                            stream_refused = true;
                        } else if fx.iter().filter(|f| f.is_stream()).count() > had {
                            let mut kept = 0;
                            let mut i = 0;
                            while i < fx.len() {
                                if fx[i].is_stream() && kept >= had {
                                    fx.remove(i);
                                    if i < bypass.len() {
                                        bypass.remove(i);
                                    }
                                    continue;
                                }
                                kept += usize::from(fx[i].is_stream());
                                i += 1;
                            }
                            stream_refused = true;
                        }
                    }
                    // A CURVE ON A TRACK — A REFUSAL WITH A REASON, not silence.
                    // The strip is shared with the event (rule 17), and the person can at any moment
                    // insert into it a chain with automation. If we dropped it silently, he would see
                    // “the effect is the same but sounds different” and would look for a defect in the engine.
                    // @@@ C006734 lines=6
                    if auto.iter().any(|c| !c.is_empty()) {
                        curves_dropped = true;
                        auto.clear();
                    }
                }
                // MASKS of the track's composite (shape-masks): the same list as an event's
                // and a slot's; static — a track has no curves yet
                if track.kind == LaneKind::Video {
                    let owner = crate::maskctl::MaskOwner::Track(w.id);
                    let mut list = track.masks.clone();
                    let editing = self.mask_ctl.as_ref().filter(|e| e.owner == owner).and_then(|e| e.mask);
                    let armed = self.mask_ctl.as_ref().filter(|e| e.owner == owner).map(|e| e.tool);
                    let lcx = crate::masks::ListCtx {
                        owner,
                        at: self.player.transport.playhead(),
                        default_shape: self.model.project().settings.default_shape,
                        editing,
                        auto: None,
                        playhead: self.player.transport.playhead(),
                        follow: None,
                        fps: self.model.project().settings.fps,
                        armed,
                        owner_live: true,
                    };
                    let mut view = crate::automation::AutoView::default();
                    let out = crate::masks::section(ui, !list.is_empty(), |ui| {
                        crate::masks::mask_list(ui, ("trackmasks", w.id.0), &mut list, &lcx, &mut view, &mut hover)
                    });
                    if let Some(out) = out {
                        mask_out = Some((owner, out.changed.then_some(list), out));
                    }
                }
                // DUCKING IS TWO COMPRESSORS (R.65). The owner: “as ducking one can show the same
                // duplicated audio compressor widget… i.e. a compressor on the background
                // object and a compressor on the foreground object”. On the left —
                // the device of THIS track (background) with the key choice;
                // on the right — the real compressor of the KEY track,
                // muted.
                if track.kind == LaneKind::Audio {
                    ui.separator();
                    ui.label(egui::RichText::new(tr(k::msg::DUCK_TITLE)).strong());
                    // KEY: the audio tracks of its own reel, except itself and those
                    // that would make a cycle (the model would reject them anyway —
                    // rule 16: do not silently show the impossible)
                    let p = self.model.project();
                    let mut key_in = wiring.clone().unwrap_or_else(|| track.fx_in.clone());
                    let mut cur_key = kt_model::sidechain_keys(&fx, &key_in).first().copied();
                    let offers: Vec<(TrackId, String)> = p
                        .tracks
                        .iter()
                        .enumerate()
                        .filter(|(_, t)| t.kind == LaneKind::Audio && t.id != w.id)
                        .filter(|(_, t)| {
                            let probe = vec![kt_model::FxInstance::builtin("compressor")];
                            let probe_in = vec![kt_model::SlotInputs { source: Some(key_of(t.id)), ..Default::default() }];
                            !kt_model::sidechain_cycle(&p.tracks, w.id, &probe, &probe_in)
                        })
                        .map(|(i, t)| {
                            let lane = p
                                .tracks
                                .iter()
                                .take(i)
                                .filter(|o| o.kind == LaneKind::Audio)
                                .count() as u32;
                            (t.id, t.label(lane))
                        })
                        .collect();
                    let name_of = |id: TrackId| {
                        offers
                            .iter()
                            .find(|(i, _)| *i == id)
                            .map(|(_, n)| n.clone())
                            .unwrap_or_else(|| tr(k::msg::DUCK_KEY_NONE).to_string())
                    };
                    ui.horizontal(|ui| {
                        ui.label(tr(k::msg::DUCK_KEY));
                        let cb = egui::ComboBox::from_id_salt(("duck_key", w.id.0))
                            .selected_text(match cur_key {
                                Some(id) => name_of(id),
                                None => tr(k::msg::DUCK_KEY_NONE).to_string(),
                            })
                            .show_ui(ui, |ui| {
                                let mut pick = cur_key;
                                if ui
                                    .selectable_value(&mut pick, None, tr(k::msg::DUCK_KEY_NONE))
                                    .clicked()
                                {
                                    cur_key = None;
                                    changed_fx = true;
                                }
                                for (id, name) in &offers {
                                    if ui.selectable_value(&mut pick, Some(*id), name).clicked() {
                                        cur_key = Some(*id);
                                        changed_fx = true;
                                    }
                                }
                            });
                        crate::widgets::field_probe::note("duck.key", cb.response.rect);
                        crate::app::hint_into(
                            &mut hover,
                            cb.response,
                            tr(k::msg::DUCK_KEY_HINT),
                        );
                    });
                    // a key is chosen — the device must exist: it is created with ONE
                    // action, rather than asking the person to find
                    // a compressor in the catalogue
                    if changed_fx {
                        set_key(&mut fx, &mut bypass, &mut key_in, cur_key);
                        wiring = Some(key_in);
                    }
                    // TWO COMPRESSORS SIDE BY SIDE, one widget edits both
                    // each half its share of the width: a `vertical` in a row takes all the room
                    // left, and the shared grid flows into it (fx-form-width), leaving the speech
                    // compressor a sliver
                    let half = ((ui.available_width() - 3.0 * ui.spacing().item_spacing.x) / 2.0).max(1.0);
                    let col = egui::Layout::top_down(egui::Align::Min);
                    ui.horizontal_top(|ui| {
                        ui.allocate_ui_with_layout(egui::vec2(half, 0.0), col, |ui| {
                            ui.label(egui::RichText::new(tr(k::msg::DUCK_BG)).small());
                            match fx.iter_mut().position(|f| is_comp(f)) {
                                Some(i) => {
                                    if crate::widgets::params_grid(
                                        ui,
                                        ("duck_bg", w.id.0),
                                        &mut fx[i],
                                        &[],
                                        None,
                                    ) {
                                        changed_fx = true;
                                    }
                                }
                                None => {
                                    ui.label(
                                        egui::RichText::new(tr(k::msg::DUCK_PICK_KEY))
                                            .weak()
                                            .small(),
                                    );
                                }
                            }
                        });
                        ui.separator();
                        // SPEECH COMPRESSOR — the real one, from the key's chain
                        ui.allocate_ui_with_layout(egui::vec2(half, 0.0), col, |ui| {
                            ui.label(egui::RichText::new(tr(k::msg::DUCK_KEY_SIDE)).small());
                            let Some(key_id) = cur_key else {
                                ui.label(
                                    egui::RichText::new(tr(k::msg::DUCK_PICK_KEY))
                                        .weak()
                                        .small(),
                                );
                                return;
                            };
                            let Some(kt) = self.model.project().track(key_id).cloned() else {
                                return;
                            };
                            let (mut kfx, mut kby) = (kt.fx.clone(), kt.fx_bypass.clone());
                            // muted — but LIVE: the owner chose
                            // “the real speech compressor”, not a demonstration
                            ui.scope(|ui| {
                                let v = &mut ui.style_mut().visuals;
                                v.override_text_color = Some(v.weak_text_color());
                                match kfx.iter_mut().position(|f| is_comp(f)) {
                                    Some(i) => {
                                        if crate::widgets::params_grid(
                                            ui,
                                            ("duck_key_fx", key_id.0),
                                            &mut kfx[i],
                                            &[],
                                            None,
                                        ) {
                                            key_edit =
                                                Some((key_id, kfx.clone(), kby.clone()));
                                        }
                                    }
                                    None => {
                                        let r = ui.button(tr(k::msg::DUCK_ADD_COMP));
                                        crate::widgets::field_probe::note("duck.add", r.rect);
                                        if r.clicked() {
                                            kfx.push(kt_model::FxInstance::builtin("compressor"));
                                            kby.push(false);
                                            key_edit =
                                                Some((key_id, kfx.clone(), kby.clone()));
                                        }
                                    }
                                }
                            });
                        });
                    });
                }
                // AUTO-DUCKING (auto-ducking-by-role 3.1): the industry name stays in the
                // interface (rule 21); the section is the one body both doors open (rule 17).
                // INSIDE the body's scroll (windows-fill-their-area): drawn beside it, the shell
                // measured it as a 318 px "tail" and the body starved (t1125/t3902).
                // The controls render against a DRAFT built from the workspace's remembered
                // values (rule 23: a tool remembers what was entered) — the first change is
                // the creation, and the edits land as ONE SetDucking under the window's
                // gesture (a whole session is one history step).
                if track.kind == LaneKind::Audio {
                    ui.separator();
                    ui.label(egui::RichText::new(tr(k::duck::AUTO_TITLE)).strong());
                    let mut defaults = self.workspace.ducking.clone();
                    let fresh = || kt_model::Ducking {
                        content: kt_model::ContentRule {
                            reduce_db: defaults.reduce_db,
                            fade_ms: defaults.fade_ms,
                            key: kt_model::KeySet::default(),
                        },
                        titles: vec![kt_model::roles::TitleRule::titled()],
                    };
                    let mut dd = track.ducking.clone().or_else(|| Some(fresh()));
                    let doc = self.model.doc_arc();
                    let mut roles: Vec<String> =
                        kt_model::BUILTIN_ROLES.iter().map(|s| s.to_string()).collect();
                    roles.extend(doc.roles.iter().map(|r| r.name.clone()));
                    {
                        let d = dd.as_mut().expect("the draft stands");
                        let mut touched = false;
                        // THE FORM AS CARDS (fx-form-width D1): the during-content rule, the
                        // during-titles rules and the marked roles are cards in one flow — a
                        // wider window packs them side by side and the form gives its height
                        // back (t3593b).
                        let mut form = crate::widgets::CardFlow::new(ui, ("duck_form", w.id.0), 210.0);
                        form.card(|ui| {
                            // DURING CONTENT: the depth and the fade, then the key set. A number
                            // writes only on `changed()` (rule 25) and lands in the workspace's
                            // remembered defaults (rule 23).
                            ui.horizontal(|ui| {
                                // the numbers go through the ONE shared row (rule 24's ground:
                                // one widget, one source of the bounds — t779's contract)
                                ui.label(tr(k::duck::DOWN_BY));
                                let resp = crate::widgets::plain_row(
                                    ui,
                                    &crate::widgets::NumRow {
                                        label: "",
                                        probe: "duck.reduce",
                                        unit: kt_plugin_api::ParamUnit::Db,
                                        min: kt_model::REDUCE_FLOOR_DB,
                                        max: 0.0,
                                        step: 0.1,
                                        slider: None,
                                    },
                                    &mut d.content.reduce_db,
                                );
                                if resp.changed() {
                                    defaults.reduce_db = d.content.reduce_db;
                                    touched = true;
                                }
                                ui.label(tr(k::duck::FADE));
                                let mut fade = d.content.fade_ms as f64;
                                let resp = crate::widgets::plain_row(
                                    ui,
                                    &crate::widgets::NumRow {
                                        label: "",
                                        probe: "duck.fade",
                                        unit: kt_plugin_api::ParamUnit::Ms,
                                        min: 10.0,
                                        max: 2000.0,
                                        step: 10.0,
                                        slider: None,
                                    },
                                    &mut fade,
                                );
                                if resp.changed() {
                                    d.content.fade_ms = fade.round() as u32;
                                    defaults.fade_ms = d.content.fade_ms;
                                    touched = true;
                                }
                            });
                            // THE KEY SET (D2) — the widget class the R.65 compressor already names
                            // its key by (rule 24: ducking is two compressors, not new fields): a
                            // multi-select combo per list. A click on an option toggles it and the
                            // popup STAYS for the next tick (the FX picker's rule); the combo's text
                            // shows the ticked names, or the R.65's own word for "no key". No bare
                            // track label stands in the window while nothing is ticked — the R.65
                            // key combo of the same window is searched by that label (t775).
                            ui.label(tr(k::duck::KEY_TRACKS));
                            let audio: Vec<(String, kt_model::TrackId)> = doc
                                .tracks
                                .iter()
                                .enumerate()
                                .filter(|(_, t)| t.kind == LaneKind::Audio && t.id != w.id)
                                .map(|(i, t)| (t.label(i as u32), t.id))
                                .collect();
                            let ticked: Vec<String> = audio
                                .iter()
                                .filter(|(_, id)| d.content.key.tracks.contains(id))
                                .map(|(l, _)| l.clone())
                                .collect();
                            let key_cfg = egui::containers::menu::MenuConfig::new()
                                .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside);
                            let (key_btn, key_popup) =
                                egui::containers::menu::MenuButton::new(if d.content.key.tracks.is_empty() {
                                    // the R.65 key combo of the same window is searched by ITS
                                    // empty word (t775): ours reads differently
                                    tr(k::duck::NONE_TICKED).to_string()
                                } else {
                                    ticked.join(", ")
                                })
                                .config(key_cfg)
                                .ui(ui, |ui| {
                                    for (label, id) in &audio {
                                        let mut on = d.content.key.tracks.contains(id);
                                        let resp = ui.checkbox(&mut on, label.clone());
                                        crate::widgets::field_probe::note_owned(
                                            format!("duck.key.{}", id.0),
                                            resp.rect,
                                        );
                                        if resp.changed() {
                                            if on {
                                                d.content.key.tracks.push(*id);
                                            } else {
                                                d.content.key.tracks.retain(|x| x != id);
                                            }
                                            touched = true;
                                        }
                                    }
                                });
                            crate::widgets::field_probe::note("duck.key.tracks", key_btn.rect);
                            let _ = key_popup;
                            ui.label(tr(k::duck::KEY_ROLES));
                            let role_names: Vec<(String, String)> =
                                roles.iter().map(|r| (crate::roles_ui::display(r), r.clone())).collect();
                            let ticked_roles: Vec<String> = role_names
                                .iter()
                                .filter(|(_, n)| d.content.key.roles.contains(n))
                                .map(|(l, _)| l.clone())
                                .collect();
                            let roles_cfg = egui::containers::menu::MenuConfig::new()
                                .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside);
                            let (_roles_btn, _roles_popup) = egui::containers::menu::MenuButton::new(
                                if d.content.key.roles.is_empty() {
                                    tr(k::duck::NONE_TICKED).to_string()
                                } else {
                                    ticked_roles.join(", ")
                                },
                            )
                            .config(roles_cfg)
                            .ui(ui, |ui| {
                                for (label, name) in &role_names {
                                    let mut on = d.content.key.roles.contains(name);
                                    if ui.checkbox(&mut on, label.clone()).changed() {
                                        if on {
                                            d.content.key.roles.push(name.clone());
                                        } else {
                                            d.content.key.roles.retain(|x| x != name);
                                        }
                                        touched = true;
                                    }
                                }
                            });
                            // DURING TITLES: one row per rule — the roles, the action, its amount,
                            // the fade (D3: several rules may stand; the model holds them all)
                            ui.label(tr(k::duck::TITLES));
                            let mut kill: Option<usize> = None;
                            for (ri, rule) in d.titles.iter_mut().enumerate() {
                                ui.horizontal(|ui| {
                                    // the rule's roles: the same multi-select combo (one widget class
                                    // per idea; a bare role label would collide with the picker's)
                                    let rnames: Vec<(String, String)> =
                                        roles.iter().map(|r| (crate::roles_ui::display(r), r.clone())).collect();
                                    let ticked: Vec<String> = rnames
                                        .iter()
                                        .filter(|(_, n)| rule.roles.contains(n))
                                        .map(|(l, _)| l.clone())
                                        .collect();
                                    let rule_cfg = egui::containers::menu::MenuConfig::new()
                                        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside);
                                    let (_rr_btn, _rr_popup) = egui::containers::menu::MenuButton::new(
                                        if rule.roles.is_empty() {
                                            tr(k::duck::NONE_TICKED).to_string()
                                        } else {
                                            ticked.join(", ")
                                        },
                                    )
                                    .config(rule_cfg)
                                    .ui(ui, |ui| {
                                        for (label, name) in &rnames {
                                            let mut on = rule.roles.contains(name);
                                            if ui.checkbox(&mut on, label.clone()).changed() {
                                                if on {
                                                    rule.roles.push(name.clone());
                                                } else {
                                                    rule.roles.retain(|x| x != name);
                                                }
                                                touched = true;
                                            }
                                        }
                                    });
                                    // the action is a four-way picker on the row: every choice is
                                    // one click by its name (the industry's words, rule 21)
                                    let idx = match &rule.rule {
                                        kt_model::TitleAction::Leave => 0usize,
                                        kt_model::TitleAction::Raise(_) => 1,
                                        kt_model::TitleAction::Mute => 2,
                                        kt_model::TitleAction::OnlyIn => 3,
                                    };
                                    let labels = [
                                        (0usize, tr(k::duck::ACTION_LEAVE).to_string()),
                                        (1, tr(k::duck::ACTION_RAISE).to_string()),
                                        (2, tr(k::duck::ACTION_MUTE).to_string()),
                                        (3, tr(k::duck::ACTION_ONLY).to_string()),
                                    ];
                                    for (i, label) in &labels {
                                        // t918's class: a bare selectable_label grows by the frame's
                                        // stroke on hover, and the window keeps the widest content it
                                        // ever had — the frame stands ALWAYS (the checklist's remedy)
                                        let resp = ui.add(
                                            egui::Button::selectable(idx == *i, label.as_str())
                                                .frame_when_inactive(true),
                                        );
                                        crate::widgets::field_probe::note_owned(
                                            format!("duck.act.{ri}.{i}"),
                                            resp.rect,
                                        );
                                        if resp.clicked() && idx != *i {
                                            rule.rule = match i {
                                                1 => kt_model::TitleAction::Raise(defaults.raise_db),
                                                2 => kt_model::TitleAction::Mute,
                                                3 => kt_model::TitleAction::OnlyIn,
                                                _ => kt_model::TitleAction::Leave,
                                            };
                                            touched = true;
                                        }
                                    }
                                    if let kt_model::TitleAction::Raise(db) = &mut rule.rule {
                                        let mut raise = *db;
                                        let resp = crate::widgets::plain_row(
                                            ui,
                                            &crate::widgets::NumRow {
                                                label: "",
                                                probe: "duck.raise",
                                                unit: kt_plugin_api::ParamUnit::Db,
                                                min: 0.0,
                                                max: kt_model::RAISE_CEIL_DB,
                                                step: 0.1,
                                                slider: None,
                                            },
                                            &mut raise,
                                        );
                                        if resp.changed() {
                                            *db = raise;
                                            defaults.raise_db = *db;
                                            touched = true;
                                        }
                                    }
                                    let mut tfade = rule.fade_ms as f64;
                                    let resp = crate::widgets::plain_row(
                                        ui,
                                        &crate::widgets::NumRow {
                                            label: tr(k::duck::FADE),
                                            probe: "duck.title_fade",
                                            unit: kt_plugin_api::ParamUnit::Ms,
                                            min: 10.0,
                                            max: 2000.0,
                                            step: 10.0,
                                            slider: None,
                                        },
                                        &mut tfade,
                                    );
                                    if resp.changed() {
                                        rule.fade_ms = tfade.round() as u32;
                                        defaults.title_fade_ms = rule.fade_ms;
                                        touched = true;
                                    }
                                    if ui.small_button(tr(k::duck::REMOVE_RULE)).clicked() {
                                        kill = Some(ri);
                                        touched = true;
                                    }
                                });
                            }
                            if let Some(ri) = kill {
                                d.titles.remove(ri);
                            }
                            if ui.small_button(tr(k::duck::ADD_RULE)).clicked() {
                                d.titles.push(kt_model::roles::TitleRule::titled());
                                touched = true;
                            }
                        });
                        // THE MARKED LIST (auto-ducking-by-role D9.5): every role with the count
                        // of marked things and "Show" that selects them; a role with nothing
                        // marked says so. The colour chip arms the brush (D9.4) — a UI state,
                        // not an edit: `touched` stays down. The roles are CARDS OF THE SAME
                        // FLOW (fx-form-width D1): a wider window packs them side by side and
                        // the form gives its height back (t3593b).
                        // THE COUNTS are per-revision content (auto-ducking-by-role 3.3):
                        // computed once per (instance, revision) on the app, lent out — the
                        // walk over the whole track content per role never follows the frame
                        let counts = self.duck_counts();
                        let roles_list = crate::roles_ui::offered(&doc);
                        for role in &roles_list {
                            form.card(|ui| {
                                    let count = counts.get(role.as_str()).copied().unwrap_or(0);
                                    ui.horizontal(|ui| {
                                        let (chip_r, chip) = ui.allocate_exact_size(
                                            egui::vec2(14.0, 14.0),
                                            egui::Sense::click(),
                                        );
                                        ui.painter().rect_filled(
                                            chip_r,
                                            2.0,
                                            crate::roles_ui::color(Some(doc.as_ref()), role),
                                        );
                                        crate::widgets::field_probe::note_owned(
                                            format!("duck.rolechip.{}", role.to_lowercase()),
                                            chip_r,
                                        );
                                        if chip.clicked() {
                                            self.role_brush = Some(role.clone());
                                            self.hover_hint = Some(crate::tf!(
                                                k::roles::BRUSH_ARMED,
                                                crate::roles_ui::display(role)
                                            ));
                                        }
                                        ui.label(crate::roles_ui::display(role));
                                    });
                                    if count > 0 {
                                        let label = crate::tf!(
                                            k::roles::MARKED_N,
                                            crate::roles_ui::display(role),
                                            count.to_string()
                                        );
                                        let lr = ui.label(label);
                                        crate::widgets::field_probe::note_owned(
                                            format!("duck.marked.{}", role.to_lowercase()),
                                            lr.rect,
                                        );
                                        let b = ui.small_button(tr(k::roles::SHOW));
                                        crate::widgets::field_probe::note_owned(
                                            format!("duck.show.{}", role.to_lowercase()),
                                            b.rect,
                                        );
                                        if b.clicked() {
                                            // "Show" selects them: every event whose EFFECTIVE role
                                            // is this one (a marked track's events show with it)
                                            let p = self.model.project();
                                            self.selected = p
                                                .clips
                                                .iter()
                                                .filter(|c| {
                                                    kt_model::effective_role(p, c).as_deref()
                                                        == Some(role.as_str())
                                                })
                                                .map(|c| c.id)
                                                .collect();
                                        }
                                    } else {
                                        ui.label(
                                            egui::RichText::new(crate::tf!(
                                                k::roles::MARKED_NONE,
                                                crate::roles_ui::display(role)
                                            ))
                                            .weak(),
                                        );
                                    }
                                });
                            }
                        form.end(ui);
                        // DETAILS (rule 24: the same compressor's rows, dimmed — solved for the
                        // set depth and fade, not the person's to edit)
                        ui.collapsing(tr(k::duck::DETAILS), |ui| {
                            ui.disable();
                            // the industry's words (rule 21) — the same labels the R.65
                            // compressor's passport names the rows by
                            let (thr, ratio, att, rel, _s) =
                                kt_engine::ducking::rows(d.content.reduce_db, d.content.fade_ms);
                            ui.label(format!("{} {thr:.1} dB", tr(k::fxp::THRESHOLD_DB)));
                            ui.label(format!("{} {ratio:.2}", tr(k::fxp::RATIO)));
                            ui.label(format!(
                                "{} {att:.1} ms — {} {rel:.1} ms",
                                tr(k::fxp::ATTACK_MS),
                                tr(k::fxp::RELEASE_MS)
                            ));
                        });
                        if ui.button(tr(k::duck::REMOVE)).clicked() {
                            duck_edit = Some(None);
                        } else if touched {
                            duck_edit = Some(dd.clone());
                        }
                        if touched {
                            defaults_edit = Some(defaults);
                        }
                    }
                }
                    });
                ui.separator();
                ui.horizontal(|ui| {
                    let r = ui.button(tr(k::track::CLOSE));
                    crate::widgets::field_probe::note("track.close", r.rect);
                    if r.clicked() {
                        w.open = false;
                    }
                    let r = ui.button(tr(k::track::CANCEL));
                    crate::widgets::field_probe::note("track.cancel", r.rect);
                    if r.clicked() {
                        cancel = true;
                    }
                });
            });
        if win.closed() {
            open = false;
        }
        // Esc closes the window by CASCADE (`escape_action`), keeping the edits —
        // as with the FX window: they apply on the fly, and “Cancel” can roll them back as a whole.
        // The window needs no handler of its own: with focus in the
        // name field, egui itself releases Esc at the start of the frame, so before the cascade
        // the key reaches it with the same press.
        if curves_dropped {
            self.refuse(tr(k::track::CURVES_DROPPED));
        }
        if stream_refused {
            self.refuse(tr(k::track::NO_STREAM));
        }
        if let Some(why) = graph_refused {
            self.refuse(why);
        }
        if let Some((owner, list, out)) = mask_out.take() {
            if let Some(list) = list
                && !cancel
            {
                self.commit_masks(owner, list, w.gesture);
            }
            if let Some(tool) = out.tool {
                self.arm_mask_tool(owner, tool);
            }
            if let Some(m) = out.edit {
                self.edit_mask(owner, Some(m));
            }
        }
        if let Some(h) = hover {
            self.hover_hint = Some(h);
        }
        if cancel {
            let b = w.backup.clone();
            let (bfx, bby, boff) = w.fx_backup.clone();
            self.apply_coalesced(Command::SetTrackProps { id: w.id, props: b }, w.gesture);
            let wire = |id: TrackId| w.wire_backup.iter().find(|(t, _)| *t == id).map(|(_, x)| x.clone());
            self.set_track_chain(w.id, bfx, bby, wire(w.id), w.gesture);
            self.apply_coalesced(Command::SetTrackFxOff { id: w.id, off: boff }, w.gesture);
            if self.model.project().track(w.id).is_some_and(|t| t.masks != w.mask_backup) {
                self.apply_coalesced(
                    Command::SetTrackMasks { id: w.id, masks: w.mask_backup.clone() },
                    w.gesture,
                );
            }
            // THE AUTO-DUCKING rolls back too (MF-1): the section's edits landed live under
            // the window's gesture — the field's contract is the WHOLE session
            if self.model.project().track(w.id).is_some_and(|t| t.ducking != w.duck_backup) {
                self.apply_coalesced(
                    Command::SetDucking { track: w.id, ducking: w.duck_backup.clone() },
                    w.gesture,
                );
            }
            if let Some((kid, kfx, kby)) = w.key_backup.clone() {
                self.apply_coalesced(
                    Command::SetTrackFx { id: kid, fx: kfx, bypass: kby },
                    w.gesture,
                );
            }
            for (aid, afx, aby, aoff) in w.audio_backup.clone() {
                let Some(now) = self.model.project().track(aid).cloned() else { continue };
                if now.fx != afx || now.fx_bypass != aby || wire(aid).is_some_and(|x| x != now.fx_in) {
                    self.set_track_chain(aid, afx, aby, wire(aid), w.gesture);
                }
                if now.fx_off != aoff {
                    self.apply_coalesced(Command::SetTrackFxOff { id: aid, off: aoff }, w.gesture);
                }
            }
            open = false;
        } else {
            // the WHOLE SESSION OF THE WINDOW — ONE history step (a shared gesture token)
            if changed_props && props != track.props() {
                self.apply_coalesced(Command::SetTrackProps { id: w.id, props }, w.gesture);
            }
            if changed_fx {
                if fx != track.fx || !same_bypass(&bypass, &track.fx_bypass) || wiring.as_ref().is_some_and(|x| *x != track.fx_in) {
                    self.set_track_chain(w.id, fx, bypass, wiring, w.gesture);
                }
                if fx_off != track.fx_off {
                    self.apply_coalesced(
                        Command::SetTrackFxOff { id: w.id, off: fx_off },
                        w.gesture,
                    );
                }
            }
            // THE AUTO-DUCKING (auto-ducking-by-role 3.1): the section's edits land as ONE
            // SetDucking under the window's gesture; the remembered defaults follow the person.
            if let Some(ed) = duck_edit
                && ed != track.ducking
            {
                self.apply_coalesced(Command::SetDucking { track: w.id, ducking: ed }, w.gesture);
            }
            if let Some(dd) = defaults_edit {
                self.workspace.ducking = dd;
            }
        }
        if src_pick.is_some() {
            self.source_pick = src_pick;
        }
        if let Some((s, sound)) = src_show {
            self.show_source(s, sound);
        }
        if let Some((kid, kfx, kby)) = key_edit.clone() {
            // the speech compressor — the SAME window session and the SAME history step
            if w.key_backup.is_none()
                && let Some(kt) = self.model.project().track(kid)
            {
                w.key_backup = Some((kid, kt.fx.clone(), kt.fx_bypass.clone()));
            }
            self.apply_coalesced(
                Command::SetTrackFx { id: kid, fx: kfx, bypass: kby },
                w.gesture,
            );
        }
        if let Some((sid, sfx, sby, soff)) = sound_edit.filter(|_| !cancel)
            && let Some(st) = self.model.project().track(sid).cloned()
        {
            // the sound track's chain — the SAME window session and the SAME history step
            if sfx != st.fx || !same_bypass(&sby, &st.fx_bypass) || sound_wiring.as_ref().is_some_and(|x| *x != st.fx_in) {
                self.set_track_chain(sid, sfx, sby, sound_wiring, w.gesture);
            }
            if soff != st.fx_off {
                self.apply_coalesced(Command::SetTrackFxOff { id: sid, off: soff }, w.gesture);
            }
        }
        if let Some(i) = analyze.filter(|_| !cancel) {
            self.analyze_key(crate::key_analyze::KeyOwner::Track(w.id, i));
        }
        if open && w.open {
            self.track_win = Some(w);
        } else {
            // anything that takes focus must RELEASE it (rule 14)
            ctx.memory_mut(|m| m.surrender_focus(name_id));
        }
    }
}

/// A chain holds a simulated device with a sound half (the "Device sound" row's gate).
fn has_device(fx: &[kt_model::FxInstance]) -> bool {
    let reg = kt_model::plugin_slot::registry();
    fx.iter().any(|f| matches!(f, kt_model::FxInstance::Plugin(s) if reg.counterpart(&s.id).is_some() && !f.is_stream()))
}

/// Two bypass vectors say the same (a missing tail is "on").
fn same_bypass(a: &[bool], b: &[bool]) -> bool {
    (0..a.len().max(b.len())).all(|i| a.get(i).copied().unwrap_or(false) == b.get(i).copied().unwrap_or(false))
}

/// "Nothing switched off" is an empty vector: the trailing `false`s go (the model's one form).
fn trim_bypass(b: &mut Vec<bool>) {
    while b.last() == Some(&false) {
        b.pop();
    }
}

pub fn blend_label(m: BlendMode) -> &'static str {
    match m {
        BlendMode::Normal => tr(k::track::BLEND_NORMAL),
        BlendMode::Multiply => tr(k::track::BLEND_MULTIPLY),
        BlendMode::Screen => tr(k::track::BLEND_SCREEN),
        BlendMode::Add => tr(k::track::BLEND_ADD),
        BlendMode::Subtract => tr(k::track::BLEND_SUBTRACT),
        BlendMode::Darken => tr(k::track::BLEND_DARKEN),
        BlendMode::Lighten => tr(k::track::BLEND_LIGHTEN),
        BlendMode::Overlay => tr(k::track::BLEND_OVERLAY),
        BlendMode::Difference => tr(k::track::BLEND_DIFFERENCE),
    }
}
