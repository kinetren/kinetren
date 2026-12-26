//! The mask list (shape-masks) — ONE widget for the three places a person looks for masks
//! (rule 24): the Geometry node's form (the event's picture), the effects window under a slot's
//! parameters (limit an effect), the track window (the track's composite). No new window
//! (rule 22, kkt-26.11.01 line 55 "do not throw features anywhere").
//!
//! A row: the edit button (selects the mask on the preview), the name, the mode, Invert, the
//! path's stopwatch, ↑ ↓ ×; under it Opacity, Feather (+ falloff), Expansion — passport fields
//! through the shared `param_row_bound_ex` (limits from the passport, keys only by gesture,
//! R.67). The selected mask's curves are drawn by the one automation widget.

use crate::i18n::{k, tr};
use crate::maskctl::{MaskOwner, MaskTool};
use eframe::egui;
use kt_model::{Falloff, Mask, MaskId, MaskMode, ParamSpec};
use kt_time::Tick;

/// The row's reserved-place width, measured once per (font size, family, scale, language) and kept (rule 3; D10's
/// 4.1): the measure lays the state words out with egui's fonts, so it runs under OUR lock, never under egui's.
static STATE_LINE_WIDTH: std::sync::Mutex<Option<((u32, egui::FontFamily, u32, &'static str), f32)>> =
    std::sync::Mutex::new(None);

/// The label of a mask row (the passport rows have no catalogue entries of the effects').

pub fn row_label(name: &str) -> String {
    match name {
        "opacity" => tr(k::masks::OPACITY).to_string(),
        "feather" => tr(k::masks::FEATHER).to_string(),
        "expansion" => tr(k::masks::EXPANSION).to_string(),
        "cx" => tr(k::masks::LABEL_CX).to_string(),
        "cy" => tr(k::masks::LABEL_CY).to_string(),
        "w" => tr(k::masks::LABEL_W).to_string(),
        "h" => tr(k::masks::LABEL_H).to_string(),
        "rot" => tr(k::masks::LABEL_ROT).to_string(),
        "round" => tr(k::masks::LABEL_ROUND).to_string(),
        "tol" => tr(k::masks::TOLERANCE).to_string(),
        n => match (kt_model::parse_vertex_row(n), kt_model::parse_seed_row(n)) {
            (Some((id, r)), _) => crate::tf!(k::masks::LABEL_POINT, id, r),
            (_, Some((id, r))) => crate::tf!(k::masks::LABEL_SEED, id, r),
            _ => n.to_string(),
        },
    }
}

/// A wand's place for the follow pass: its event and list; `None` — a track's (static, nothing follows).
fn wand_at(owner: MaskOwner, id: MaskId) -> Option<kt_engine::wand_follow::MaskAt> {
    match owner {
        MaskOwner::Picture(c) => Some((c, None, id)),
        MaskOwner::Slot(c, i) => Some((c, Some(i), id)),
        MaskOwner::Track(_) => None,
    }
}

fn mode_name(m: MaskMode) -> &'static str {
    match m {
        MaskMode::Add => tr(k::masks::MODE_ADD),
        MaskMode::Subtract => tr(k::masks::MODE_SUBTRACT),
        MaskMode::Intersect => tr(k::masks::MODE_INTERSECT),
        MaskMode::Difference => tr(k::masks::MODE_DIFFERENCE),
    }
}

/// The "Masks" group of a form: collapsed while there are no masks (one header line — the
/// automation below stays where it was), open as soon as there are. The header is the live
/// scenarios' target (`grp.masks`, as `widgets::group`'s).
pub fn section<R>(ui: &mut egui::Ui, has_masks: bool, body: impl FnOnce(&mut egui::Ui) -> R) -> Option<R> {
    let r = egui::CollapsingHeader::new(tr(k::masks::GROUP))
        .id_salt(("form_group", "masks", has_masks))
        .default_open(has_masks)
        .show(ui, body);
    crate::widgets::field_probe::note("grp.masks", r.header_response.rect);
    r.body_returned
}

/// What the list is drawn for.
pub struct ListCtx<'a> {
    pub owner: MaskOwner,
    /// The cursor in the owner's curve domain (the event's material tick).
    pub at: Tick,
    pub default_shape: kt_model::SegShape,
    /// The mask selected on the preview (its row is highlighted, its curves are shown).
    pub editing: Option<MaskId>,
    /// The curve widget's context (`None` — a track: its masks are static).
    pub auto: Option<&'a crate::automation::AutoCtx<'a>>,
    pub playhead: Tick,
    /// The player's follow pass (wand-follow D5): a wand's row reads its progress and where a seed is lost.
    pub follow: Option<&'a kt_engine::wand_follow::WandFollow>,
    /// The project's frame rate: the row writes a time as the timecode.
    pub fps: u32,
    /// The tool armed on the preview for this owner (`mask_ctl`): the buttons render it.
    pub armed: Option<MaskTool>,
    /// Is the owner on screen (its event under the playhead)? Off it the tools grey with a reason.
    pub owner_live: bool,
}

/// What happened in the list.
#[derive(Default)]
pub struct ListOut {
    pub changed: bool,
    pub tool: Option<MaskTool>,
    /// Select this mask on the preview.
    pub edit: Option<MaskId>,
    pub refused: Option<String>,
    pub seek: Option<Tick>,
}

/// The mask list of one owner. `list` is edited in place; `changed` says it must be written.
pub fn mask_list(
    ui: &mut egui::Ui,
    salt: impl std::hash::Hash + Copy + std::fmt::Debug,
    list: &mut Vec<Mask>,
    cx: &ListCtx<'_>,
    view: &mut crate::automation::AutoView,
    hover: &mut Option<String>,
) -> ListOut {
    let mut out = ListOut::default();
    let tracked = matches!(cx.owner, MaskOwner::Track(_));
    // the tools: they arm the preview for this owner
    ui.horizontal_wrapped(|ui| {
        for (tool, label, hint) in [
            (MaskTool::Rect, tr(k::masks::RECT), tr(k::masks::RECT_HINT)),
            (MaskTool::Ellipse, tr(k::masks::ELLIPSE), tr(k::masks::ELLIPSE_HINT)),
            (MaskTool::Pen, tr(k::masks::PEN), tr(k::masks::PEN_HINT)),
            (MaskTool::Wand, tr(k::masks::WAND), tr(k::masks::WAND_HINT)),
        ] {
            // the armed state on the button, from the one mask_ctl.tool (D1); the words and the
            // place of the Wand's entry stay the sibling wand-rework's — only the state rendering
            // is this change's. Off the playhead the tools grey, and the greyed hint says why
            // (D6, the t4625 mechanism)
            let armed = cx.armed == Some(tool);
            let r = ui.add_enabled(cx.owner_live, egui::Button::selectable(armed, label));
            // the live scenario draws an effect's mask with the ellipse, the README shot with the pen
            match tool {
                MaskTool::Rect => crate::widgets::field_probe::note("masks.tool.rect", r.rect),
                MaskTool::Ellipse => crate::widgets::field_probe::note("masks.tool.ellipse", r.rect),
                MaskTool::Pen => crate::widgets::field_probe::note("masks.tool.pen", r.rect),
                MaskTool::Wand => crate::widgets::field_probe::note("masks.tool.wand", r.rect),
                MaskTool::Edit => {}
            }
            let hint = if cx.owner_live { hint } else { tr(k::masks::OFF_TARGET_HINT) };
            if crate::app::hint_into(hover, r, hint).clicked() {
                out.tool = Some(tool);
            }
        }
    });
    if tracked {
        ui.label(egui::RichText::new(tr(k::masks::TRACK_STATIC)).weak().small());
    }
    if list.is_empty() {
        ui.label(egui::RichText::new(tr(k::masks::NONE)).weak());
        return out;
    }
    let mut remove: Option<usize> = None;
    let mut swap: Option<(usize, usize)> = None;
    let n = list.len();
    // the names of the OTHER masks (the rename's uniqueness check; the loop holds the list's
    // mutable borrow, so the check reads this copy)
    let other_names: Vec<(MaskId, String)> = list.iter().map(|o| (o.id, o.name.clone())).collect();
    for (i, m) in list.iter_mut().enumerate() {
        let on = cx.editing == Some(m.id);
        ui.push_id((salt, "mask", m.id), |ui| {
            ui.horizontal_wrapped(|ui| {
                // the name: elided by the shared helper (rule 7), click — edit on the picture,
                // double-click — rename (D5); the field's words are the row's own
                let rename_open_id = egui::Id::new((salt, "maskrename", m.id));
                let renaming = ui.ctx().data(|d| d.get_temp::<bool>(rename_open_id)).unwrap_or(false);
                let r = if renaming {
                    let field_id = egui::Id::new((salt, "maskrename", m.id, "field"));
                    // the field opens EMPTY with the old name as its hint: typing replaces the
                    // name (the rename semantics), an empty apply just closes
                    let mut buf = ui
                        .ctx()
                        .data(|d| d.get_temp::<String>(field_id))
                        .unwrap_or_default();
                    let just_opened = ui
                        .ctx()
                        .data(|d| d.get_temp::<bool>(field_id.with("focus")))
                        .unwrap_or(false);
                    let mut te = egui::TextEdit::singleline(&mut buf)
                        .id(field_id)
                        .hint_text(m.name.clone());
                    te = crate::widgets::one_purpose(te);
                    let fr = ui.add(te);
                    if just_opened {
                        fr.request_focus();
                        ui.ctx().data_mut(|d| d.insert_temp(field_id.with("focus"), false));
                    }
                    ui.ctx().data_mut(|d| d.insert_temp(field_id, buf.clone()));
                    crate::widgets::field_probe::note(&format!("masks.row.{i}.rename"), fr.rect);
                    // Esc cancels (the field holds the keyboard: the app's cascade is gated);
                    // Enter applies — a name another mask holds is refused, the field stays;
                    // a click away cancels
                    if ui.input(|inp| inp.key_pressed(egui::Key::Escape)) {
                        ui.ctx().data_mut(|d| d.remove::<bool>(rename_open_id));
                    } else if crate::widgets::enter_applies(ui, &fr) {
                        let name = buf.trim().to_string();
                        if !name.is_empty() && name != m.name {
                            if other_names.iter().any(|(id, nm)| *id != m.id && nm == &name) {
                                *hover = None;
                                out.refused = Some(tr(k::masks::RENAME_TAKEN).to_string());
                            } else {
                                m.name = name;
                                out.changed = true;
                                ui.ctx().data_mut(|d| d.remove::<bool>(rename_open_id));
                            }
                        } else {
                            ui.ctx().data_mut(|d| d.remove::<bool>(rename_open_id));
                        }
                    } else if fr.lost_focus() && !fr.has_focus() {
                        ui.ctx().data_mut(|d| d.remove::<bool>(rename_open_id));
                    }
                    fr
                } else {
                    let text = crate::widgets::elided_name(
                        ui,
                        &format!("{} {}", crate::icons::SELECTION, m.name),
                        ui.style().visuals.text_color(),
                        false,
                    );
                    let r = ui.selectable_label(on, text);
                    crate::widgets::field_probe::note(&format!("masks.row.{i}.name"), r.rect);
                    if crate::clicks::double(&r) {
                        ui.ctx().data_mut(|d| {
                            d.insert_temp(rename_open_id, true);
                            d.insert_temp(egui::Id::new((salt, "maskrename", m.id, "field")).with("focus"), true);
                            // the buffer starts fresh each opening: what an earlier opening typed
                            // is not this one's text (the hint holds the old name)
                            d.remove::<String>(egui::Id::new((salt, "maskrename", m.id, "field")));
                        });
                    }
                    // the click edits on the picture; the double-click renames — the hover says
                    // both facts in one line of the status hint (rule 10's one place)
                    let hr = crate::app::hint_when(hover, r.clone(), || {
                        format!("{}\n{}", tr(k::masks::EDIT_HINT), tr(k::masks::RENAME_HINT))
                    });
                    if hr.clicked() {
                        out.edit = Some(m.id);
                    }
                    r
                };
                let _ = &r;
                // the mode — a row of four words, not a drop-down: one click, all visible (as
                // the conform rule of the Geometry node)
                let mut mode = m.mode;
                for md in MaskMode::ALL {
                    let r = ui.selectable_value(&mut mode, md, mode_name(md));
                    crate::app::hint_into(hover, r, tr(k::masks::MODE_HINT));
                }
                if mode != m.mode {
                    m.mode = mode;
                    out.changed = true;
                }
                let r = ui.checkbox(&mut m.invert, tr(k::masks::INVERT));
                crate::widgets::field_probe::note(&format!("masks.row.{i}.invert"), r.rect);
                if crate::app::hint_into(hover, r, tr(k::masks::INVERT_HINT)).changed() {
                    out.changed = true;
                }
                // the path's stopwatch: keys every shape row at the cursor (AE's "Mask Path")
                if !tracked {
                    let animated = m.path_animated();
                    let r = ui.selectable_label(animated, crate::icons::TIMER);
                    crate::widgets::field_probe::note(&format!("masks.row.{i}.key"), r.rect);
                    if crate::app::hint_into(hover, r, tr(k::masks::PATH_KEY_HINT)).clicked() {
                        if animated {
                            // a wand seed's keys are its reference frames, not the path's animation: they stay
                            let probe = kt_model::Mask { auto: Vec::new(), ..m.clone() };
                            m.auto.retain(|c| !kt_model::is_shape_row(&c.param) || kt_model::is_reference_row(&probe, &c.param));
                        } else {
                            let now = m.at(cx.at);
                            m.key_path(cx.at, &now, cx.default_shape);
                        }
                        out.changed = true;
                    }
                }
                let r = ui.add_enabled(i > 0, egui::Button::new(crate::icons::LANE_UP));
                if crate::app::hint_into(hover, r, tr(k::masks::UP_HINT)).clicked() {
                    swap = Some((i, i - 1));
                }
                let r = ui.add_enabled(i + 1 < n, egui::Button::new(crate::icons::LANE_DOWN));
                if crate::app::hint_into(hover, r, tr(k::masks::DOWN_HINT)).clicked() {
                    swap = Some((i, i + 1));
                }
                let r = ui.button(crate::icons::CLEAR);
                crate::widgets::field_probe::note(&format!("masks.row.{i}.delete"), r.rect);
                if crate::app::hint_into(hover, r, tr(k::masks::DELETE_HINT)).clicked() {
                    remove = Some(i);
                }
            });
            // the numbers: passport fields; a row with a live curve edits its key at the cursor.
            // The primitive's shape rows stand here too (D4) — Centre X/Y and Width/Height as
            // pairs, then Rotation and Roundness; a path and a wand have no such rows and the
            // loop skips them. The labels come from the same table the curves use
            ui.horizontal_wrapped(|ui| {
                let specs = m.specs();
                let mut auto = std::mem::take(&mut m.auto);
                for name in ["opacity", "feather", "expansion", "tol", "cx", "cy", "w", "h", "rot", "round"] {
                    let Some(spec) = specs.iter().find(|s| s.name == name) else { continue };
                    // the row's binding door (property-system): the enumeration of the
                    // document, the mark's words; a wand-followed mask carries no door —
                    // its rows are carried by the wand's keys
                    let mut open_req: Option<usize> = None;
                    let mut bind = if !tracked { cx.auto.and_then(|a| a.doc.map(|doc| (doc, a.me))) } else { None }
                        .map(|(doc, me)| crate::widgets::CurveBind {
                            curves: &mut auto,
                            sel: None,
                            at: cx.at,
                            link: Some(crate::widgets::LinkDoor {
                                sources: Box::new(move || doc.link_sources(None, Some(me))),
                                doc,
                                me,
                                frame_step: 90_000 / cx.fps.max(1) as i64,
                                open: &mut open_req,
                                refused: None,
                            }),
                        });
                    let ch = crate::widgets::param_row_bound_ex(ui, &mut m.params(), spec, bind.as_mut(), None, None);
                    let open_ci = bind.as_ref().and_then(|b| b.link.as_ref()).and_then(|d| *d.open);
                    drop(bind);
                    if let Some(ci) = open_ci {
                        view.active = ci;
                        view.sel = None;
                        view.seg_sel.clear();
                        out.changed = true;
                    }
                    if ch.any() {
                        out.changed = true;
                    }
                }
                m.auto = auto;
                let mut fall = m.falloff;
                let fres = egui::ComboBox::from_id_salt((salt, "falloff", m.id))
                    .selected_text(if fall == Falloff::Smooth { tr(k::masks::FALLOFF_SMOOTH) } else { tr(k::masks::FALLOFF_LINEAR) })
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut fall, Falloff::Smooth, tr(k::masks::FALLOFF_SMOOTH));
                        ui.selectable_value(&mut fall, Falloff::Linear, tr(k::masks::FALLOFF_LINEAR));
                    })
                    .response;
                // the two words differ invisibly until rendered — the hover says the difference (P2)
                crate::app::hint_into(hover, fres, tr(k::masks::FALLOFF_HINT));
                if fall != m.falloff {
                    m.falloff = fall;
                    out.changed = true;
                }
            });
            // a wand's own switches (magic-wand-mask D5): what counts as its colour and how far the region goes
            if let kt_model::MaskShape::Wand { range, space, fill, .. } = &mut m.shape {
                let row = ui.horizontal_wrapped(|ui| {
                    let r = ui.checkbox(range, tr(k::masks::EVERY_MATCH));
                    crate::widgets::field_probe::note(&format!("masks.row.{i}.range"), r.rect);
                    if crate::app::hint_into(hover, r, tr(k::masks::EVERY_MATCH_HINT)).changed() {
                        out.changed = true;
                    }
                    let mut sp = *space;
                    for (s, label) in [
                        (kt_model::WandSpace::Rgb, tr(k::masks::SPACE_RGB)),
                        (kt_model::WandSpace::Luma, tr(k::masks::SPACE_LUMA)),
                        (kt_model::WandSpace::Chroma, tr(k::masks::SPACE_CHROMA)),
                    ] {
                        let r = ui.selectable_value(&mut sp, s, label);
                        crate::app::hint_into(hover, r, tr(k::masks::SPACE_HINT));
                    }
                    if sp != *space {
                        *space = sp;
                        out.changed = true;
                    }
                    let r = ui.checkbox(fill, tr(k::masks::FILL_HOLES));
                    crate::widgets::field_probe::note(&format!("masks.row.{i}.fill"), r.rect);
                    if crate::app::hint_into(hover, r, tr(k::masks::FILL_HINT)).changed() {
                        out.changed = true;
                    }
                });
                // a track's wand's masks stand still (no time domain): the switch is greyed, and the row's reserved
                // place carries the standing line "Stands still"; the hover keeps the long sentence (wand-follow
                // D8.2, D10's 4.1). A picture's wand row never enters here: its live switch is the following
                // branch's
                if tracked {
                    // the hover is the row's whole — both horizontals to the right edge — as it was (W-3: the person
                    // hovers the state's words, not the small grey box), and the standing line stands inside it
                    let whole = row.response.rect.with_max_x(ui.max_rect().right());
                    let line_row = ui.horizontal_wrapped(|ui| {
                        let r = ui.add_enabled(false, egui::Checkbox::new(&mut false, tr(k::masks::FOLLOW)));
                        crate::widgets::field_probe::note(&format!("masks.row.{i}.follow"), r.rect);
                        let line = ui.label(tr(k::masks::FOLLOW_TRACK_LINE));
                        crate::widgets::field_probe::note(&format!("masks.row.{i}.track_line"), line.rect);
                    });
                    // the standing line's own horizontal, not the block's whole min_rect: the title's and the
                    // numbers' widgets keep their own hints (the review of `b7e9c83f`, cosmetic 2)
                    let whole = whole.union(line_row.response.rect.with_max_x(ui.max_rect().right()));
                    if ui.rect_contains_pointer(whole) {
                        *hover = Some(tr(k::masks::FOLLOW_TRACK_STILL).to_string());
                    }
                }
            }
            // following (wand-follow D5): one switch for every seed, the pass's progress, where a seed is lost; a
            // track's masks are static, nothing follows there
            if let (kt_model::MaskShape::Wand { seeds, .. }, Some(at)) = (&m.shape, wand_at(cx.owner, m.id)) {
                let mut on = seeds.iter().all(|s| s.follow);
                let was = on;
                let st = cx.follow.and_then(|f| f.mask_state(at));
                // a wand the pass skips: the switch is not shown on, and says why (D8.4, rule 33)
                let unfollowed = st.and_then(|s| s.unfollowed);
                ui.horizontal_wrapped(|ui| {
                    let r = if let Some(why) = unfollowed {
                        let r = ui.add_enabled(false, egui::Checkbox::new(&mut false, tr(k::masks::FOLLOW)));
                        let why = match why {
                            kt_engine::wand_follow::Unfollowed::Composition => tr(k::masks::FOLLOW_OFF_COMPOSITION),
                            kt_engine::wand_follow::Unfollowed::Executor => tr(k::masks::FOLLOW_OFF_EXECUTOR),
                        };
                        crate::widgets::field_probe::note(&format!("masks.row.{i}.follow"), r.rect);
                        // the row's reserved place names the state standing: the hover is never its only place (D10)
                        ui.label(
                            egui::RichText::new(tr(k::masks::FOLLOW_NOT_FOLLOWED))
                                .color(crate::app::HINT_ERROR),
                        );
                        crate::app::hint_into(hover, r, why);
                        return;
                    } else {
                        ui.checkbox(&mut on, tr(k::masks::FOLLOW))
                    };
                    crate::widgets::field_probe::note(&format!("masks.row.{i}.follow"), r.rect);
                    crate::app::hint_into(hover, r, tr(k::masks::FOLLOW_HINT));
                    let Some(f) = cx.follow.filter(|_| was) else { return };
                    let p = f.progress();
                    // the row keeps its width while the pass lays and when a loss is said (rule 3; spec-features' A2 on
                    // 3.1): the place of the longest words is taken for as long as the wand follows, so in a narrow
                    // panel the row neither wraps nor unwraps
                    let font = egui::TextStyle::Body.resolve(ui.style());
                    // the reserved width is measured ONCE per (font size, family, scale) and kept in a process-wide memo
                    // (rule 3): the row is as high with a line as without, and the measure is not work a frame pays again
                    // (found-defects 1268's class). The memo is OURS: egui's own data lock is not held while the measure
                    // lays the words out
                    let key = (
                        font.size.to_bits(),
                        font.family.clone(),
                        ui.ctx().pixels_per_point().to_bits(),
                        crate::i18n::current().code(),
                    );
                    let mut held = STATE_LINE_WIDTH.lock().unwrap_or_else(|p| p.into_inner());
                    let wide = match held.as_ref().and_then(|(k, w)| (*k == key).then(|| *w)) {
                        Some(w) => w,
                        None => {
                            let measure = |text: String| {
                                ui.painter()
                                    .layout_no_wrap(text, font.clone(), egui::Color32::PLACEHOLDER)
                                    .size()
                                    .x
                            };
                            let w = measure(crate::tf!(k::masks::FOLLOW_PCT, 100))
                                .max(measure(crate::tf!(
                                    k::masks::FOLLOW_LOST,
                                    crate::util::format_timecode(kt_time::Tick(0), cx.fps)
                                )))
                                .max(measure(crate::tf!(
                                    k::masks::FOLLOW_STOPPED,
                                    crate::util::format_timecode(kt_time::Tick(0), cx.fps)
                                )));
                            *held = Some((key, w));
                            w
                        }
                    };
                    drop(held);
                    let before = ui.cursor().min.x;
                    // a wand the pass gave a span up is not laying any more: no percentage under a count that never
                    // moves, no repaint at rest (found-defects 1255)
                    if st.is_none_or(|s| !s.laid && !s.given_up) && p.of > 0 && p.done < p.of {
                        let r = ui.label(crate::tf!(k::masks::FOLLOW_PCT, p.done * 100 / p.of));
                        crate::widgets::field_probe::note(&format!("masks.row.{i}.follow_pct"), r.rect);
                        // the count moves while the pass lays: drawn again a few times a second, only then
                        crate::wake::after(ui.ctx(), std::time::Duration::from_millis(250));
                    }
                    // W-1 (the review of `29b4d02d`, variant (б)): after 4.3 a span the source cuts short sets
                    // `given_up` AND `lost_at` = the cut, so the "Lost at" line stands only while the wand has NO
                    // given-up span — the "Stopped at" line below says the cut. THE MIXED CASE, named in words (the
                    // orchestrator, 23:09; the review of `b7e9c83f` must-fix 1): a seed lost by tracking on T1 and
                    // ANOTHER span stopped on T2 — `lost_at` is the EARLIEST of the two moments (wand_follow.rs's
                    // `a.min(t)`), so the one line names the earlier: with T1 < T2 it reads "Stopped at T1" (the
                    // tracking loss's time under the Stopped word), the cut's own time only when the cut is the
                    // earlier. The moments' split — `stopped_at` beside `lost_at`, the review's variant (а) — is the
                    // later feature, with a test written first, if the mid-span loss wants its own row word
                    if !st.is_some_and(|s| s.given_up)
                        && let Some(t) = st.and_then(|s| s.lost_at)
                    {
                        let text = crate::tf!(k::masks::FOLLOW_LOST, crate::util::format_timecode(t, cx.fps));
                        let r = ui.add(egui::Label::new(egui::RichText::new(text).color(crate::app::HINT_ERROR)).sense(egui::Sense::click()));
                        if crate::app::hint_into(hover, r, tr(k::masks::FOLLOW_LOST_HINT)).clicked() {
                            out.seek = Some(t);
                        }
                    }
                    // a stopped span (the source cut it short): "Stopped at …" in the error style, the click goes
                    // to the cut's frame (found-defects 1265, the change wand-follow's 4.1)
                    if st.is_some_and(|s| s.given_up)
                        && let Some(t) = st.and_then(|s| s.lost_at)
                    {
                        let text = crate::tf!(
                            k::masks::FOLLOW_STOPPED,
                            crate::util::format_timecode(t, cx.fps)
                        );
                        let r = ui.add(
                            egui::Label::new(
                                egui::RichText::new(text).color(crate::app::HINT_ERROR),
                            )
                            .sense(egui::Sense::click()),
                        );
                        if crate::app::hint_into(hover, r, tr(k::masks::FOLLOW_STOPPED_HINT))
                            .clicked()
                        {
                            out.seek = Some(t);
                        }
                    }
                    let rest = wide - (ui.cursor().min.x - before);
                    if rest > 0.0 {
                        let (_, pad) = ui.allocate_exact_size(
                            egui::vec2(rest, ui.spacing().interact_size.y),
                            egui::Sense::empty(),
                        );
                        crate::widgets::field_probe::note(&format!("masks.row.{i}.state_pad"), pad.rect);
                    }
                });
                if on != was {
                    let ids: Vec<u32> = seeds.iter().map(|s| s.id).collect();
                    if let kt_model::MaskShape::Wand { seeds, .. } = &mut m.shape {
                        seeds.iter_mut().for_each(|s| s.follow = on);
                    }
                    // switched on, a seed with no key follows from the cursor (the switch is the person's gesture)
                    if on {
                        ids.into_iter().for_each(|id| m.key_new_seed(id, cx.at, cx.default_shape));
                    }
                    out.changed = true;
                }
            }
        });
    }
    if let Some((a, b)) = swap {
        list.swap(a, b);
        out.changed = true;
    }
    if let Some(i) = remove {
        list.remove(i);
        out.changed = true;
    }
    // the curves of the selected mask (or the only one) — the one widget (rule: no own editor)
    if let Some(actx) = cx.auto
        && let Some(m) = list.iter_mut().find(|m| Some(m.id) == cx.editing)
    {
        let specs: Vec<ParamSpec> = m
            .specs()
            .into_iter()
            .map(|mut s| {
                s.label = std::borrow::Cow::Owned(row_label(&s.name));
                s
            })
            .collect();
        let ctx = crate::automation::AutoCtx {
            specs: &specs,
            range: actx.range,
            view: actx.view,
            linked: actx.linked,
            default_shape: actx.default_shape,
            to_timeline: actx.to_timeline,
            to_curve: actx.to_curve,
            frame_step: actx.frame_step,
            links: actx.links,
            doc: actx.doc,
            me: actx.me,
        };
        ui.label(egui::RichText::new(tr(k::masks::LABEL_CURVES)).strong());
        let r = crate::automation::draw(ui, (salt, "maskauto", m.id), &ctx, &mut m.auto, view, cx.playhead, hover);
        if r.changed {
            out.changed = true;
        }
        // a row's lost mark may have asked a seek already
        out.seek = r.seek.or(out.seek);
        if let Some(e) = r.error {
            out.refused = Some(e);
        }
    }
    out
}

#[cfg(test)]
pub(crate) mod tests_helpers {
    /// The row's reserved-place width and its key's language, for the tests of 4.1 (t4843): the scan
    /// cuts a file at its first `#[cfg(test)]`, so this helper lives at the file's end.
    pub(crate) fn state_line_width_for_tests() -> Option<(&'static str, f32)> {
        let held = super::STATE_LINE_WIDTH.lock().unwrap_or_else(|p| p.into_inner());
        held.as_ref().map(|(k, w)| (k.3, *w))
    }
}
