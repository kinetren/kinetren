//! The SOURCE of a slot or of a generator (second-source-input, design D4): the dot that arms the pick on the
//! timeline, and the box that shows what is read, with "Raw", "This place" and a cross. One body for the
//! graph's nodes and the generator's form; the pick itself is completed by `KtApp::source_pick_frame`.

use crate::i18n::{k, tr};
use eframe::egui;
use kt_model::sources::{Place, SourceAs, SourceOf, SourceRef};
use kt_model::{ClipId, LaneKind, Project, TrackId};

/// Whose source a pick sets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PickOwner {
    /// A slot of an event's chain.
    Clip(ClipId),
    /// A slot of a track's chain.
    Track(TrackId),
    /// What an event's reactive generator hears.
    Gen(ClipId),
    /// Where a video track's devices sound: its sound track (`Track.sound`, the owner's kkt-26.11.18b line 29;
    /// second-source-input D11 (a) — the same gesture, the same field).
    Home(TrackId),
}

/// A pick armed by dragging a source dot: released over an event or a track header, it sets the source.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SourcePick {
    pub owner: PickOwner,
    /// The slot (`usize::MAX` for a generator, as `sources::GEN_SLOT`).
    pub slot: usize,
    /// The input takes a sound.
    pub sound: bool,
}

/// The name of a declared input ("Vectors", "Key", "Hears").
pub fn input_name(key: &str) -> &'static str {
    // the manifest names its catalog key; the key is written by its constant here (t804 reads a dotted
    // literal as a published place)
    [k::fxsrc::VECTORS, k::fxsrc::KEY, k::fxsrc::HEARS]
        .into_iter()
        .find(|c| crate::i18n::key_name(*c) == key)
        .map_or_else(|| tr(k::fxsrc::NONE), tr)
}

/// The input a plugin kind declares (its first source), with whether it takes a sound.
pub fn declared_of(p: &kt_model::PluginSlot) -> Option<(&'static str, bool)> {
    let reg = kt_model::plugin_slot::registry();
    let d = *reg.get(p.family, &p.id)?.manifest().decl.sources.first()?;
    Some((d.name_key, d.kind == kt_plugin_api::SourceKind::Sound))
}

/// The input of an effect slot.
pub fn declared(f: &kt_model::FxInstance) -> Option<(&'static str, bool)> {
    match f {
        kt_model::FxInstance::Plugin(p) => declared_of(p),
        _ => None,
    }
}

/// What a window knows of the sources of its reel: a name for the box and the turn between a thing and the
/// place where it stands.
pub struct ReelSources<'a> {
    pub project: &'a Project,
    /// The owner event's row, for "above" and "below" (`None` — a track or a generator: places by number).
    pub row: Option<(LaneKind, u32)>,
}

fn kind_of(sound: bool) -> LaneKind {
    if sound { LaneKind::Audio } else { LaneKind::Video }
}

impl ReelSources<'_> {
    fn track_at(&self, kind: LaneKind, lane: u32) -> Option<&kt_model::Track> {
        self.project.track_at(kind, lane)
    }

    fn lane_of(&self, id: TrackId) -> Option<(LaneKind, u32)> {
        let t = self.project.tracks.iter().position(|t| t.id == id)?;
        let kind = self.project.tracks[t].kind;
        Some((kind, self.project.tracks[..t].iter().filter(|x| x.kind == kind).count() as u32))
    }

    /// The row a place names.
    fn place_row(&self, p: Place, sound: bool) -> Option<(LaneKind, u32)> {
        let kind = kind_of(sound);
        match p {
            Place::Number(n) => Some((kind, n)),
            Place::Above(n) => self.row.filter(|r| r.0 == kind).and_then(|r| r.1.checked_sub(n as u32)).map(|l| (kind, l)),
            Place::Below(n) => self.row.filter(|r| r.0 == kind).map(|r| (kind, r.1 + n as u32)),
        }
    }

    /// The box's text for a source.
    pub fn name(&self, s: &SourceRef, sound: bool) -> String {
        let gone = || tr(k::fxsrc::GONE).to_string();
        match s.of {
            SourceOf::Event(id) | SourceOf::Instance(id) => self.project.clips.iter().find(|c| c.id == id).map_or_else(gone, |c| {
                // a file's name, a composition's (the one home of "what is at this address")
                let file = match self.project.source(c.media) {
                    Some(kt_model::Source::File(m)) => {
                        std::path::Path::new(&m.path).file_name().and_then(|f| f.to_str()).unwrap_or(&m.path).to_string()
                    }
                    Some(kt_model::Source::Seq(s)) => s.name.clone(),
                    None => String::new(),
                };
                crate::tf!(k::fxsrc::EVENT, file, id.0)
            }),
            SourceOf::Track(id) => self.lane_of(id).and_then(|(kd, l)| self.track_at(kd, l).map(|t| t.label(l))).unwrap_or_else(gone),
            SourceOf::Place(p) => self.place_row(p, sound).and_then(|(kd, l)| self.track_at(kd, l).map(|t| t.label(l))).unwrap_or_else(gone),
        }
    }

    /// This thing ↔ this place: an event or a track becomes the place where it stands now (above/below the
    /// owner's row when it is of the owner's kind, else by number); a place becomes the track standing there.
    pub fn flip(&self, s: &SourceRef, sound: bool) -> Option<SourceRef> {
        let place = |kind: LaneKind, lane: u32| match self.row {
            Some((rk, rl)) if rk == kind && lane < rl => Place::Above((rl - lane).min(u8::MAX as u32) as u8),
            Some((rk, rl)) if rk == kind && lane > rl => Place::Below((lane - rl).min(u8::MAX as u32) as u8),
            _ => Place::Number(lane),
        };
        let of = match s.of {
            SourceOf::Event(id) | SourceOf::Instance(id) => {
                let c = self.project.clips.iter().find(|c| c.id == id)?;
                SourceOf::Place(place(kt_model::lane_key_of(c.kind), c.lane))
            }
            SourceOf::Track(id) => {
                let (kind, lane) = self.lane_of(id)?;
                SourceOf::Place(place(kind, lane))
            }
            SourceOf::Place(p) => {
                let (kind, lane) = self.place_row(p, sound)?;
                SourceOf::Track(self.track_at(kind, lane)?.id)
            }
        };
        Some(SourceRef { of, as_: s.as_ })
    }
}

/// The source dot at `at`, named on hover; `true` when a drag started from it or it was clicked (the pick is armed:
/// a drag completes on its release, a click waits for a click on a target — canvas-view-and-pick D5).
pub fn dot(ui: &mut egui::Ui, at: egui::Pos2, id: egui::Id, name: &str, set: bool, probe: &str, hover: &mut Option<String>) -> bool {
    let r = egui::Rect::from_center_size(at, egui::vec2(12.0, 12.0));
    let resp = ui.interact(r, id, egui::Sense::click_and_drag());
    let color = ui.visuals().strong_text_color();
    let radius = if resp.hovered() || resp.dragged() { 5.0 } else { 3.5 };
    if set {
        ui.painter().circle_filled(at, radius, color);
    } else {
        ui.painter().circle_stroke(at, radius, egui::Stroke::new(1.2, color));
    }
    crate::widgets::field_probe::note(probe, r);
    // the words are made on the frame that shows them (found-defects 947)
    let resp = crate::app::hint_when(hover, resp, || crate::tf!(k::fxsrc::DOT_HINT, name));
    resp.drag_started_by(egui::PointerButton::Primary) || resp.clicked()
}

/// What the person did in a source box.
#[derive(Default)]
pub struct BoxOut {
    /// The source they made of it (`Some(None)` — taken off).
    pub set: Option<Option<SourceRef>>,
    /// A double click on its name: select the source on the timeline.
    pub show: bool,
}

/// The source box: what is read, "Raw", "This place" and a cross; a double click on the name selects the source.
pub fn source_box(
    ui: &mut egui::Ui,
    s: &SourceRef,
    view: &ReelSources<'_>,
    sound: bool,
    probe: &str,
    hover: &mut Option<String>,
) -> BoxOut {
    let mut out = None;
    let mut show = false;
    let frame = egui::Frame::group(ui.style()).inner_margin(egui::Margin::same(3));
    let r = frame
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                let name = ui.add(egui::Label::new(egui::RichText::new(crate::tf!(k::fxsrc::SOURCE, view.name(s, sound))).small()).sense(egui::Sense::click()));
                crate::widgets::field_probe::note(&format!("{probe}.name"), name.rect);
                show = crate::app::hint_into(hover, name, tr(k::fxsrc::SHOW_HINT)).double_clicked();
                // Raw only where it is read: a picture's source (the stream's second input). A sound source is read
                // as made — the key branch and the generators' series have no raw read (D10) — so a switch there
                // would be a dead control (rule 9)
                if !sound {
                    let mut raw = s.as_ == SourceAs::Raw;
                    let rb = crate::app::hint_into(hover, ui.toggle_value(&mut raw, egui::RichText::new(tr(k::fxsrc::RAW)).small()), tr(k::fxsrc::RAW_HINT));
                    crate::widgets::field_probe::note(&format!("{probe}.raw"), rb.rect);
                    if rb.changed() {
                        out = Some(Some(SourceRef { of: s.of, as_: if raw { SourceAs::Raw } else { SourceAs::Made } }));
                    }
                }
                let mut here = matches!(s.of, SourceOf::Place(_));
                let flip = view.flip(s, sound);
                let pb = ui.add_enabled_ui(flip.is_some(), |ui| ui.toggle_value(&mut here, egui::RichText::new(tr(k::fxsrc::PLACE)).small())).inner;
                let pb = crate::app::hint_into(hover, pb, tr(k::fxsrc::PLACE_HINT));
                crate::widgets::field_probe::note(&format!("{probe}.place"), pb.rect);
                if pb.changed() && flip.is_some() {
                    out = Some(flip);
                }
                let cb = crate::app::hint_into(hover, ui.small_button(crate::icons::CLEAR), tr(k::fxsrc::CLEAR_HINT));
                crate::widgets::field_probe::note(&format!("{probe}.clear"), cb.rect);
                if cb.clicked() {
                    out = Some(None);
                }
            });
        })
        .response;
    crate::widgets::field_probe::note(probe, r.rect);
    BoxOut { set: out, show }
}

/// A slot's wiring with `source` at `slot` (a line stays the empty list: the model canonicalizes it).
pub fn with_source(fx_in: &[kt_model::SlotInputs], slot: usize, source: Option<SourceRef>) -> Vec<kt_model::SlotInputs> {
    let mut w = fx_in.to_vec();
    if w.len() <= slot {
        w.resize(slot + 1, Default::default());
    }
    w[slot].source = source;
    w
}

/// What stands under the pointer for a pick: the source address (or why there is none), its rectangle, its name.
fn pick_target(app: &crate::app::KtApp, pos: egui::Pos2, pick: SourcePick) -> Option<(Result<SourceOf, String>, egui::Rect, String)> {
    let sound = pick.sound;
    let p = app.model.project();
    let view = ReelSources { project: p, row: None };
    // a composition's card in the bin: its ONE instance on this timeline; none or several is a refusal that says
    // why — the program never guesses which one (the orchestrator, 2026-12-01)
    for s in &p.sequences {
        let Some(r) = app.bin_card_rect(s.id).filter(|r| r.contains(pos)) else { continue };
        let on: Vec<ClipId> = p.clips.iter().filter(|c| c.media == s.id).map(|c| c.id).collect();
        if !sound {
            return Some((Err(crate::tf!(k::fxsrc::NO_INSTANCE_PICTURE, s.name)), r, s.name.clone()));
        }
        return Some(match on.as_slice() {
            [one] => {
                let of = SourceOf::Instance(*one);
                (Ok(of), r, view.name(&SourceRef::new(of), sound))
            }
            [] => (Err(crate::tf!(k::fxsrc::NO_INSTANCE, s.name)), r, s.name.clone()),
            many => (Err(crate::tf!(k::fxsrc::MANY_INSTANCES, s.name, many.len())), r, s.name.clone()),
        });
    }
    let geom = app.tl_geom.as_ref()?;
    if !(pos.y > geom.lanes_top() && pos.y < geom.rect.bottom()) {
        return None;
    }
    if pos.x >= geom.rect.left() {
        // an event: the same hit as the selection frame's
        let hits = crate::timeline::rubber_hits(geom, p, egui::Rect::from_center_size(pos, egui::vec2(1.0, 1.0)));
        let id = *hits.clips.first()?;
        let c = p.clips.iter().find(|c| c.id == id)?;
        // an instance's picture is not read yet: refused before the release, as the model refuses it
        let reel = (!sound).then(|| p.sequence(c.media)).flatten();
        let r = egui::Rect::from_min_max(
            egui::pos2(geom.tick_to_x(c.start.0), geom.lane_top(c.kind, c.lane)),
            egui::pos2(geom.tick_to_x((c.start + c.duration).0), geom.lane_top(c.kind, c.lane) + geom.lane_h_of(c.kind, c.lane)),
        );
        if let Some(s) = reel {
            return Some((Err(crate::tf!(k::fxsrc::NO_INSTANCE_PICTURE, s.name)), r, s.name.clone()));
        }
        let of = SourceOf::Event(id);
        let name = view.name(&SourceRef::new(of), sound);
        // what the model would refuse on the release is refused before it (rule 16): the other kind, the owner itself
        if let Some(why) = refusal(pick, Some(c.kind == kt_model::ClipKind::Audio), matches!(pick.owner, PickOwner::Clip(o) | PickOwner::Gen(o) if o == id), &name) {
            return Some((Err(why), r, name));
        }
        return Some((Ok(of), r, name));
    }
    // a track header: the row under the pointer, left of the lanes
    let row = geom.row_at_y(pos.y)?;
    let (kind, lane) = *geom.rows.get(row)?;
    let t = p.track_at(kind, lane)?;
    let top = geom.row_top(row);
    let r = egui::Rect::from_min_max(egui::pos2(0.0, top), egui::pos2(geom.rect.left(), top + geom.row_h(row)));
    let of = SourceOf::Track(t.id);
    let name = view.name(&SourceRef::new(of), sound);
    let audio = match kind {
        LaneKind::Audio => Some(true),
        LaneKind::Video => Some(false),
        _ => None,
    };
    if let Some(why) = refusal(pick, audio, matches!(pick.owner, PickOwner::Track(o) | PickOwner::Home(o) if o == t.id), &name) {
        return Some((Err(why), r, name));
    }
    Some((Ok(of), r, name))
}

/// Why a pick cannot take a thing it is over: of the other kind (`audio`: the thing is a sound; `None`: it has
/// neither picture nor sound, a morph or camera row), or the owner itself.
fn refusal(pick: SourcePick, audio: Option<bool>, own: bool, name: &str) -> Option<String> {
    if own {
        return Some(crate::tf!(k::fxsrc::OWN, name));
    }
    match (pick.sound, audio) {
        (true, Some(true)) | (false, Some(false)) => None,
        (true, _) => Some(crate::tf!(k::fxsrc::NOT_SOUND, name)),
        (false, _) => Some(crate::tf!(k::fxsrc::NOT_PICTURE, name)),
    }
}

/// The name of the input an armed pick chooses for ("Vectors", "Key", "Hears", "Sounds on").
fn input_name_of(app: &crate::app::KtApp, pick: SourcePick) -> String {
    let p = app.model.project();
    let slot_input = |fx: &[kt_model::FxInstance]| fx.get(pick.slot).and_then(declared).map(|(key, _)| input_name(key).to_string());
    match pick.owner {
        PickOwner::Home(_) => tr(k::fxsrc::SOUND_HOME).to_string(),
        PickOwner::Gen(_) => tr(k::fxsrc::HEARS).to_string(),
        PickOwner::Clip(id) => p.clips.iter().find(|c| c.id == id).and_then(|c| slot_input(&c.fx)).unwrap_or_default(),
        PickOwner::Track(id) => p.track(id).and_then(|t| slot_input(&t.fx)).unwrap_or_default(),
    }
}

/// The armed pick's strong highlight of what it is over (canvas-view-and-pick D5; the owner's з5: "the highlight barely
/// stands out, it is hard to notice"): a filled tint and a thick outline, the accent or the error colour.
fn highlight(ctx: &egui::Context, r: egui::Rect, ok: bool) {
    let c = if ok { crate::theme::ACCENT } else { crate::app::HINT_ERROR };
    let p = ctx.layer_painter(crate::app::under_windows());
    p.rect_filled(r.expand(1.0), 3.0, c.gamma_multiply(0.22));
    p.rect_stroke(r.expand(1.0), 3.0, egui::Stroke::new(3.0, c), egui::StrokeKind::Outside);
}

impl crate::app::KtApp {
    /// A double click on a source box: the source selected on the timeline and brought into view — an event (or
    /// an instance) alone, a track's events (a place: the track standing there now).
    pub(crate) fn show_source(&mut self, s: SourceRef, sound: bool) {
        let (picked, at) = {
            let p = self.model.project();
            let view = ReelSources { project: p, row: None };
            let s = match s.of {
                SourceOf::Place(_) => view.flip(&s, sound).unwrap_or(s),
                _ => s,
            };
            match s.of {
                SourceOf::Event(id) | SourceOf::Instance(id) => {
                    let Some(c) = p.clips.iter().find(|c| c.id == id) else { return };
                    (vec![id], c.start)
                }
                SourceOf::Track(id) => {
                    let Some((kind, lane)) = view.lane_of(id) else { return };
                    let on: Vec<&kt_model::ClipEvent> =
                        p.clips.iter().filter(|c| kt_model::lane_key_of(c.kind) == kind && c.lane == lane).collect();
                    let Some(first) = on.iter().map(|c| c.start).min() else { return };
                    (on.iter().map(|c| c.id).collect(), first)
                }
                SourceOf::Place(_) => return,
            }
        };
        self.selected = picked.into_iter().collect();
        self.center_view_on(at);
    }

    /// The armed pick, once a frame after the windows (canvas-view-and-pick D5; the owner's з5): a drag out of the dot
    /// completes on its release over a target; a click on the dot leaves the pick waiting for a click on one. The
    /// target under the pointer is tinted and outlined, a refused one in the error colour with its reason, and the
    /// pointer is the pick's crosshair. A release or a click on empty space, a right click and Esc (the cascade's
    /// first step) cancel it. Waiting for a click, a layer under the windows takes the clicks the timeline and the
    /// bin would take: a click that picks does not also move the playhead or select.
    pub(crate) fn source_pick_frame(&mut self, ctx: &egui::Context) {
        self.pick_refusal = None;
        let Some(pick) = self.source_pick else {
            self.pick_arm = None;
            return;
        };
        let (press, released, right, pos) = ctx.input(|i| {
            (i.pointer.press_origin(), i.pointer.primary_released(), i.pointer.secondary_clicked(), i.pointer.latest_pos())
        });
        let (origin, click) = *self.pick_arm.get_or_insert((press.or(pos).unwrap_or_default(), false));
        if right {
            self.cancel_source_pick();
            return;
        }
        ctx.set_cursor_icon(egui::CursorIcon::Crosshair);
        // a thing a window covers is not a target: the release over a window lands in it
        // (windows are egui's Middle order; a tooltip or the status line's layer over the pointer is no window)
        let under_window = |p: egui::Pos2| ctx.layer_id_at(p).is_some_and(|l| l.order == egui::Order::Middle);
        let target = pos.filter(|p| !under_window(*p)).and_then(|p| pick_target(self, p, pick));
        let taken = if click {
            let screen = ctx.content_rect();
            let area = egui::Area::new(egui::Id::new("kt_source_pick_layer"))
                .order(egui::Order::Background)
                .fixed_pos(screen.min)
                .interactable(true)
                .show(ctx, |ui| ui.allocate_response(screen.size(), egui::Sense::click()));
            area.inner.clicked()
        } else {
            released
        };
        let name = input_name_of(self, pick);
        match &target {
            Some((Ok(_), r, what)) => {
                highlight(ctx, *r, true);
                self.hover_hint = Some(crate::tf!(k::fxsrc::SOURCE, what));
            }
            // a refusal is shown as one before the release (rule 16): the obstacle in the error colour
            Some((Err(why), r, _)) => {
                highlight(ctx, *r, false);
                self.pick_refusal = Some(why.clone());
            }
            None if click => self.hover_hint = Some(crate::tf!(k::fxsrc::PICK_ARMED, name)),
            None => self.hover_hint = Some(tr(k::fxsrc::PICK_NONE).to_string()),
        }
        if !taken {
            return;
        }
        // a click on the dot (released where it was pressed): the pick waits for a click on a target
        if !click && pos.is_some_and(|p| (p - origin).length() <= 6.0) {
            self.pick_arm = Some((origin, true));
            return;
        }
        match target {
            Some((Ok(of), _, _)) => {
                self.cancel_source_pick();
                self.set_source(pick, Some(SourceRef::new(of)));
            }
            Some((Err(why), _, _)) => {
                self.warn(why);
                // waiting for a click, a refused target leaves the pick armed for another one
                if !click {
                    self.cancel_source_pick();
                }
            }
            None => self.cancel_source_pick(),
        }
    }

    /// Put the armed pick down (Esc, a right click, a release or a click on nothing).
    pub(crate) fn cancel_source_pick(&mut self) {
        self.source_pick = None;
        self.pick_arm = None;
    }

    /// Set the source of `pick`'s owner: the slot's wiring, or what a generator hears. One undo step; a
    /// refusal is named by the command's error (rule 16).
    pub(crate) fn set_source(&mut self, pick: SourcePick, source: Option<SourceRef>) {
        use kt_model::Command;
        let cmd = match pick.owner {
            PickOwner::Home(id) => {
                // the sound track: an audio track's header, or the track of an audio event
                let p = self.model.project();
                let view = ReelSources { project: p, row: None };
                let to = match source.map(|s| s.of) {
                    Some(SourceOf::Track(t)) => Some(t),
                    Some(SourceOf::Event(e)) => p
                        .clips
                        .iter()
                        .find(|c| c.id == e)
                        .and_then(|c| p.track_at(kt_model::lane_key_of(c.kind), c.lane))
                        .map(|t| t.id),
                    _ => None,
                };
                let to = to.filter(|t| view.lane_of(*t).is_some_and(|(k, _)| k == LaneKind::Audio));
                let Some(mut props) = p.track(id).map(|t| t.props()) else { return };
                if to.is_none() || props.sound == to {
                    return;
                }
                props.sound = to;
                Command::SetTrackProps { id, props }
            }
            PickOwner::Gen(id) => Command::SetClipGenSource { id, source },
            PickOwner::Clip(id) => {
                let Some(c) = self.model.clip(id) else { return };
                Command::SetFxIn { id, fx_in: with_source(&c.fx_in, pick.slot, source) }
            }
            PickOwner::Track(id) => {
                let Some(t) = self.model.project().track(id) else { return };
                Command::SetTrackFxIn { id, fx_in: with_source(&t.fx_in, pick.slot, source) }
            }
        };
        crate::tele_journal::record(crate::tele_journal::Kind::Act, "source picked");
        self.apply_batch(vec![cmd]);
    }
}
