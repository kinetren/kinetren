//! Common widgets for input fields (R.33 C2).
//!
//! Until this round each window drew its parameters itself: the same
//! values lived under a slider in one place and under a drag field in another, and
//! their ranges diverged between the FX window, the morpher window and the model spec
//! (where they are the real ones). The user’s requirement: “the ui of the fields
//! limps everywhere”, “a revision across all input fields”.
//!
//! Hence the rule: a numeric effect parameter is drawn ONLY by these
//! functions, and the range, step and unit are taken from `ParamSpec` — one
//! source of truth in kt-model. There is now no room for them to diverge.

use crate::i18n::{k, tr};
use eframe::egui;
use kt_model::{FxInstance, HasParams, ParamKind, ParamSpec, ParamType, ParamUnit};

/// Unit suffix: a value with a unit explains itself, so the
/// caption stays short (the rule “do not make obvious captions”).
fn unit_suffix(u: ParamUnit) -> &'static str {
    match u {
        ParamUnit::Db => " dB",
        ParamUnit::Ms => " ms",
        ParamUnit::Hz => " Hz",
        ParamUnit::Deg => "°",
        ParamUnit::Px => " px",
        ParamUnit::St => " st",
        ParamUnit::Sec => " s",
        ParamUnit::Percent => " %",
        ParamUnit::Um => " µm",
        ParamUnit::Us => " µs",
        ParamUnit::None
        | ParamUnit::Norm
        | ParamUnit::Ratio
        | ParamUnit::Rgb8
        | ParamUnit::Count => "",
    }
}

/// The localised caption of a parameter of ITS OWN area (R.53, item 414).
///
/// One name means different things on different carriers: `size` is the grain in the
/// Noise effect and the FONT SIZE of a title. The global map lied about this, so
/// the area is asked first, and only then the common table.
pub fn param_label_scoped(scope: kt_model::ParamScope, name: &str) -> String {
    if scope == kt_model::ParamScope::Mask {
        return crate::masks::row_label(name);
    }
    if scope == kt_model::ParamScope::Generator
        && let Some(s) = generator_param_label(name)
    {
        return s.to_string();
    }
    param_label(name)
}

/// Captions of GENERATOR parameters. `None` — the name is shared with effects and
/// is taken from the common table.
fn generator_param_label(name: &str) -> Option<&'static str> {
    Some(match name {
        "size" => tr(k::genp::SIZE),
        "line_spacing" => tr(k::genp::LINE_SPACING),
        "tracking" => tr(k::genp::TRACKING),
        "stroke_w" => tr(k::genp::STROKE_W),
        "shadow_dx" => tr(k::genp::SHADOW_DX),
        "shadow_dy" => tr(k::genp::SHADOW_DY),
        "shadow_blur" => tr(k::genp::SHADOW_BLUR),
        "plate_pad_x" => tr(k::genp::PLATE_PAD_X),
        "plate_pad_y" => tr(k::genp::PLATE_PAD_Y),
        "angle_deg" => tr(k::genp::ANGLE_DEG),
        "cols" => tr(k::genp::COLS),
        "tone_db" => tr(k::genp::TONE_DB),
        "fps" => tr(k::genp::FPS),
        // R.53 (items 419-422): shapes, countdown, level window
        "cx" => tr(k::genp::CX),
        "cy" => tr(k::genp::CY),
        "w" => tr(k::genp::W),
        "h" => tr(k::genp::H),
        "radius" => tr(k::genp::RADIUS),
        "feather" => tr(k::genp::FEATHER),
        "x1" => tr(k::genp::X1),
        "y1" => tr(k::genp::Y1),
        "x2" => tr(k::genp::X2),
        "y2" => tr(k::genp::Y2),
        "thickness" => tr(k::genp::THICKNESS),
        "seconds" => tr(k::genp::SECONDS),
        "beep_db" => tr(k::genp::BEEP_DB),
        "area" => tr(k::genp::AREA),
        "level" => tr(k::genp::LEVEL),
        // R.59: the title text is the same kind of property as the others
        "text" => tr(k::genp::TEXT),
        // R.59, stage 2: title animation — ordinary numbers of the kind
        "reveal" => tr(k::genp::REVEAL),
        "reveal_soft" => tr(k::genp::REVEAL_SOFT),
        "offset_x" => tr(k::genp::OFFSET_X),
        "offset_y" => tr(k::genp::OFFSET_Y),
        // generators-placement-and-audio: the sound kinds
        "freq" => tr(k::genp::FREQ),
        "freq_start" => tr(k::genp::FREQ_START),
        "freq_end" => tr(k::genp::FREQ_END),
        "duration" => tr(k::genp::DURATION),
        "period" => tr(k::genp::PERIOD),
        "length" => tr(k::genp::LENGTH),
        "seed" => tr(k::genp::SEED),
        "channels" => tr(k::genp::CHANNELS),
        "color" => tr(k::genp::COLOR),
        "curve" => tr(k::genp::CURVE),
        // gen-technical (`v26.10` G5): the sync flash and the safe areas
        "interval" => tr(k::genp::INTERVAL),
        "flash" => tr(k::genp::FLASH),
        "action_safe" => tr(k::genp::ACTION_SAFE),
        "title_safe" => tr(k::genp::TITLE_SAFE),
        // text-counter-source: the running value's start and a timecode's frame rate
        "count_from" => tr(k::genp::COUNT_FROM),
        "count_fps" => tr(k::genp::COUNT_FPS),
        // gen-backgrounds: the moving backgrounds
        "speed" => tr(k::genp::SPEED),
        "cells" => tr(k::genp::CELLS),
        "pattern" => tr(k::genp::PATTERN),
        // gen-shapes: shapes and plates
        "sides" => tr(k::genp::SIDES),
        "points" => tr(k::genp::POINTS),
        "inner" => tr(k::genp::INNER),
        "head" => tr(k::genp::HEAD),
        "inset" => tr(k::genp::INSET),
        "left" => tr(k::genp::LEFT),
        "top" => tr(k::genp::TOP),
        "accent" => tr(k::genp::ACCENT),
        "fill_time" => tr(k::genp::FILL_TIME),
        "height" => tr(k::genp::HEIGHT),
        "gain" => tr(k::genp::GAIN),
        "style" => tr(k::genp::STYLE),
        "bottom" => tr(k::genp::BOTTOM),
        "gap" => tr(k::genp::GAP),
        "react" => tr(k::genp::REACT),
        "rings" => tr(k::genp::RINGS),
        "spacing" => tr(k::genp::SPACING),
        _ => return None,
    })
}

/// A colour button with the screen eyedropper beside it (chroma-key-eyedropper, kkt-26.11.01b B2):
/// every colour a person sets can be taken from the preview's frame or anywhere in the program.
/// `salt` tells apart the rows of one `Ui`; `probe` names the pipette for a live scenario.
pub fn rgb_button(ui: &mut egui::Ui, col: &mut [f32; 3], salt: &str, probe: Option<&str>) -> bool {
    let mut changed = ui.color_edit_button_rgb(col).changed();
    if let Some(rgb) = crate::eyedropper::button(ui, ui.id().with(("eyedrop", salt)), probe) {
        *col = rgb.map(|v| v as f32 / 255.0);
        changed = true;
    }
    changed
}

/// Colour eyedropper + HEX field for the DIRECT fields of the carrier (R.53, item 415).
///
/// For a title, colours are not a `ParamSpec` and never were (“the first lawful exception”,
/// F-TXT-001), so the path through `get_param` silently returns zero for them: this is how in R.53
/// the title fill became transparent black, and the title stopped being drawn at all.
/// A live scenario saw this,
/// the harness did not.
pub fn color_row_rgba(
    ui: &mut egui::Ui,
    label: &str,
    rgba: (&mut u8, &mut u8, &mut u8, &mut u8),
    probe: Option<&str>,
) -> bool {
    let (r, g, b, a) = rgba;
    let mut changed = false;
    let mut col = egui::Color32::from_rgba_unmultiplied(*r, *g, *b, *a);
    ui.horizontal(|ui| {
        ui.label(label);
        let resp = ui.color_edit_button_srgba(&mut col);
        if let Some(name) = probe {
            field_probe::note(name, resp.rect);
        }
        if resp.changed() {
            changed = true;
        }
        // the screen eyedropper keeps the alpha it had (chroma-key-eyedropper)
        if let Some([pr, pg, pb]) = crate::eyedropper::button(ui, ui.id().with(("eyedrop", label)), None) {
            col = egui::Color32::from_rgba_unmultiplied(pr, pg, pb, col.to_srgba_unmultiplied()[3]);
            changed = true;
        }
        // HEX field: the canonical path form (rrggbbaa) and the same technique.
        // DIRECT components: `Color32` is premultiplied inside, and
        // `col.r()` on a semi-transparent colour would return a darkened byte —
        // the colour would darken on every opening of the window.
        let s = col.to_srgba_unmultiplied();
        let shown = format!("{:02x}{:02x}{:02x}{:02x}", s[0], s[1], s[2], s[3]);
        let id = ui.id().with(("hexedit", label.len(), probe.unwrap_or("")));
        let mut text = ui
            .memory_mut(|m| m.data.get_temp::<String>(id))
            .filter(|_| ui.memory(|m| m.has_focus(id)))
            .unwrap_or_else(|| shown.clone());
        let te =
            ui.add(egui::TextEdit::singleline(&mut text).id(id).desired_width(72.0).char_limit(8));
        if let Some(name) = probe {
            field_probe::note(&format!("{name}.hex"), te.rect);
        }
        if te.changed() {
            let hex = text.trim().trim_start_matches('#');
            if hex.len() == 8
                && hex.bytes().all(|c| c.is_ascii_hexdigit())
                && let Ok(v) = u32::from_str_radix(hex, 16)
            {
                col = egui::Color32::from_rgba_unmultiplied(
                    (v >> 24) as u8,
                    (v >> 16) as u8,
                    (v >> 8) as u8,
                    v as u8,
                );
                changed = true;
            }
            ui.memory_mut(|m| m.data.insert_temp(id, text.clone()));
        }
        if changed {
            let s = col.to_srgba_unmultiplied();
            *r = s[0];
            *g = s[1];
            *b = s[2];
            *a = s[3];
        }
    });
    changed
}

/// Colour eyedropper + HEX field (R.53, item 415). The canonical path form is hex
/// (`c=rrggbb`), and until this item the person saw it in the model but
/// could not enter it: the egui picker does not contain a hex field.
///
/// `alpha` — the name of the fourth component, if the colour has transparency.
pub fn color_row<P: HasParams + ?Sized>(
    ui: &mut egui::Ui,
    label: &str,
    f: &mut P,
    names: [&str; 3],
    alpha: Option<&str>,
    probe: Option<&str>,
    pubc: Option<&PublishCtx>,
) -> bool {
    let mut changed = false;
    // The base of a colour’s name — ITS ADDRESS as a property (R.59): the channels
    // `<stem>_r/_g/_b/_a` are ordinary numeric series, and the colour is derived from
    // them (`derive_color_groups`), which is why it is published by its stem.
    let stem = names[0].strip_suffix("_r").unwrap_or(names[0]).to_string();
    // NO DOOR WHERE ONE MUST NOT ENTER (rule 9). For a title, colours are not
    // properties at all (“the first lawful exception” F-TXT-001): they lie
    // right in the variant, bypassing the spec, and publishing on them would die in
    // validation. We ask the carrier itself, not the list of exceptions.
    let pubc = pubc.filter(|_| f.value_type(&stem).is_some());
    ui.horizontal(|ui| {
        pub_label(ui, label, pubc, &stem, kt_model::ParamType::Color);
        let get = |n: &str| f.get_param(n).unwrap_or(0.0).round().clamp(0.0, 255.0) as u8;
        let (r, g, b) = (get(names[0]), get(names[1]), get(names[2]));
        let a = alpha.map(&get).unwrap_or(255);
        let mut col = egui::Color32::from_rgba_unmultiplied(r, g, b, a);
        let resp = match alpha {
            Some(_) => ui.color_edit_button_srgba(&mut col),
            None => {
                let mut rgb = [r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0];
                let resp = ui.color_edit_button_rgb(&mut rgb);
                col = egui::Color32::from_rgb(
                    (rgb[0] * 255.0).round() as u8,
                    (rgb[1] * 255.0).round() as u8,
                    (rgb[2] * 255.0).round() as u8,
                );
                resp
            }
        };
        if let Some(name) = probe {
            field_probe::note(name, resp.rect);
        }
        // DIRECT components: `Color32` is premultiplied inside (see
        // `color_row_rgba`), and on a semi-transparent colour `col.r()` would return
        // a darkened byte
        let straight = col.to_srgba_unmultiplied();
        if resp.changed() {
            for (n, v) in names.iter().zip(straight) {
                f.set_param(n, v as f64);
            }
            if let Some(n) = alpha {
                f.set_param(n, straight[3] as f64);
            }
            changed = true;
        }
        // the screen eyedropper (chroma-key-eyedropper): the three channels, the alpha stays
        if let Some(rgb) = crate::eyedropper::button(ui, ui.id().with(("eyedrop", names[0])), None) {
            for (n, v) in names.iter().zip(rgb) {
                f.set_param(n, v as f64);
            }
            changed = true;
        }
        // HEX field: shows the canonical path form and accepts the same
        let shown = match alpha {
            Some(_) => format!(
                "{:02x}{:02x}{:02x}{:02x}",
                straight[0], straight[1], straight[2], straight[3]
            ),
            None => format!("{:02x}{:02x}{:02x}", straight[0], straight[1], straight[2]),
        };
        let mut text = ui
            .memory_mut(|m| m.data.get_temp::<String>(ui.id().with(("hex", names[0]))))
            .unwrap_or_else(|| shown.clone());
        if !ui.memory(|m| m.has_focus(ui.id().with(("hexedit", names[0])))) {
            text = shown.clone();
        }
        let te = ui.add(
            egui::TextEdit::singleline(&mut text)
                .id(ui.id().with(("hexedit", names[0])))
                .desired_width(72.0)
                .char_limit(8),
        );
        if let Some(name) = probe {
            // a hex field is a separate probe — the live scenario has to TYPE
            // a colour, not poke at the system picker
            field_probe::note(&format!("{name}.hex"), te.rect);
        }
        if te.changed() {
            let hex = text.trim().trim_start_matches('#');
            let ok = hex.len() == names.len() * 2 || (alpha.is_some() && hex.len() == 8);
            if ok
                && hex.bytes().all(|b| b.is_ascii_hexdigit())
                && let Ok(v) = u32::from_str_radix(hex, 16)
            {
                let (r, g, b, a) = if hex.len() == 8 {
                    ((v >> 24) as u8, (v >> 16) as u8, (v >> 8) as u8, v as u8)
                } else {
                    ((v >> 16) as u8, (v >> 8) as u8, v as u8, 255)
                };
                for (n, x) in names.iter().zip([r, g, b]) {
                    f.set_param(n, x as f64);
                }
                if let Some(n) = alpha {
                    f.set_param(n, a as f64);
                }
                changed = true;
            }
            ui.memory_mut(|m| m.data.insert_temp(ui.id().with(("hex", names[0])), text.clone()));
        }
    });
    changed
}

/// Flag caption (R.53, item 414).
pub fn flag_label(name: &str) -> String {
    let s: &str = match name {
        "mono" => tr(k::genp::MONO),
        "tone" => tr(k::genp::TONE),
        "beep" => tr(k::genp::BEEP),
        "stereo" => tr(k::genp::STEREO),
        "center" => tr(k::genp::CENTER),
        "thirds" => tr(k::genp::THIRDS),
        "cut43" => tr(k::genp::CUT43),
        "hold" => tr(k::genp::HOLD),
        "bold" => tr(k::titlew::BOLD),
        "reverse" => tr(k::trn::REVERSE),
        "vertical" => tr(k::trn::VERTICAL),
        "invert" => tr(k::trn::INVERT),
        other => return other.to_string(),
    };
    s.to_string()
}

/// The carrier’s flag row — ONE widget for all windows (R.53, item 414). Until it,
/// “yes/no” were drawn by hand in each window and so were forgotten:
/// there was no way to switch on the 1 kHz tone or the coloured noise.
pub fn flags_row<P: HasParams + ?Sized>(
    ui: &mut egui::Ui,
    _id: impl std::hash::Hash + std::fmt::Debug,
    f: &mut P,
) -> bool {
    let specs = f.flag_specs();
    if specs.is_empty() {
        return false;
    }
    let mut changed = false;
    ui.horizontal(|ui| {
        for spec in specs {
            let mut v = f.get_flag(spec.name).unwrap_or(spec.default);
            let r = ui.checkbox(&mut v, flag_label(spec.name));
            field_probe::note(&format!("flag.{}", spec.name), r.rect);
            if r.changed() {
                f.set_flag(spec.name, v);
                changed = true;
            }
        }
    });
    changed
}

/// The localised parameter caption. The field name is the key, the translation lives in
/// the catalogues: kt-model knows nothing about the interface language.
pub fn param_label(name: &str) -> String {
    let s: &str = match name {
        "db" => tr(k::fxp::DB),
        "rate" => tr(k::fxp::RATE),
        "mix" => tr(k::fxp::MIX),
        "reverb_delay_ms" => tr(k::fxp::DELAY),
        "damp" => tr(k::fxp::DAMP),
        "decay" => tr(k::fxp::DECAY),
        "wet_gain" => tr(k::fxp::WET_GAIN),
        // R.47 audio effects (Ka2)
        "cutoff_hz" => tr(k::fxp::CUTOFF_HZ),
        // the crossover (fx-graph-outputs)
        "bands" => tr(k::fxp::BANDS),
        "low_hz" => tr(k::fxp::LOW_HZ),
        "mid_hz" => tr(k::fxp::MID_HZ),
        "high_hz" => tr(k::fxp::HIGH_HZ),
        "resonance" => tr(k::fxp::RESONANCE),
        "low_gain_db" => tr(k::fxp::LOW_GAIN_DB),
        "low_freq_hz" => tr(k::fxp::LOW_FREQ_HZ),
        "mid_gain_db" => tr(k::fxp::MID_GAIN_DB),
        "mid_freq_hz" => tr(k::fxp::MID_FREQ_HZ),
        "mid_q" => tr(k::fxp::MID_Q),
        "high_gain_db" => tr(k::fxp::HIGH_GAIN_DB),
        "high_freq_hz" => tr(k::fxp::HIGH_FREQ_HZ),
        "drive_db" => tr(k::fxp::DRIVE_DB),
        "tone" => tr(k::fxp::TONE),
        "bits" => tr(k::fxp::BITS),
        "rate_hz" => tr(k::fxp::RATE_HZ),
        "depth" => tr(k::fxp::DEPTH),
        "depth_ms" => tr(k::fxp::DEPTH_MS),
        "feedback" => tr(k::fxp::FEEDBACK),
        "voices" => tr(k::fxp::VOICES),
        "stages" => tr(k::fxp::STAGES),
        "time_ms" => tr(k::fxp::TIME_MS),
        "threshold_db" => tr(k::fxp::THRESHOLD_DB),
        "ratio" => tr(k::fxp::RATIO),
        "attack_ms" => tr(k::fxp::ATTACK_MS),
        "release_ms" => tr(k::fxp::RELEASE_MS),
        "hold_ms" => tr(k::fxp::HOLD_MS),
        "makeup_db" => tr(k::fxp::MAKEUP_DB),
        // R.48 limiter
        "ceiling_db" => tr(k::fxp::CEILING_DB),
        "lookahead_ms" => tr(k::fxp::LOOKAHEAD_MS),
        // R.48 pitch
        "semitones" => tr(k::fxp::SEMITONES),
        "cents" => tr(k::fxp::CENTS),
        "pan_x" => tr(k::fxp::PAN_X),
        "pan_y" => tr(k::fxp::PAN_Y),
        "zoom" => tr(k::fxp::ZOOM),
        "time_scale" => tr(k::fxp::TIME_SCALE),
        "radius" => tr(k::fx::RADIUS),
        // new parameters of R.33 C5
        "radius_y" => tr(k::fxp::RADIUS_Y),
        "thickness" => tr(k::fxp::THICKNESS),
        "size" => tr(k::fxp::SIZE),
        "scan_step" => tr(k::fxp::SCAN_STEP),
        "jitter" => tr(k::fxp::JITTER),
        "spill" => tr(k::fxp::SPILL),
        "pan" => tr(k::fxp::PAN),
        "predelay_ms" => tr(k::fxp::PREDELAY_MS),
        "width" => tr(k::fxp::WIDTH),
        "key_r" => tr(k::fxp::KEY_R),
        "key_g" => tr(k::fxp::KEY_G),
        "key_b" => tr(k::fxp::KEY_B),
        "balance" => tr(k::fxp::BALANCE),
        "choke" => tr(k::fxp::CHOKE),
        "soften" => tr(k::fxp::SOFTEN),
        "tolerance" => tr(k::fx::TOLERANCE),
        "softness" => tr(k::fx::SOFTNESS),
        "threshold" => tr(k::fx::THRESHOLD),
        "amount" => tr(k::fxp::AMOUNT),
        // parameters of the transition kinds (R.33 C4)
        "angle" => tr(k::fxp::ANGLE),
        "turns" => tr(k::fxp::TURNS),
        "blur" => tr(k::fxp::BLUR),
        "rgb_shift" => tr(k::fx::RGB_SHIFT),
        // the datamosh codec's rows (datamosh-codec-path): codec quantities, named as such
        "gop" => tr(k::fxp::GOP),
        "qp" => tr(k::fxp::QP),
        "search" => tr(k::fxp::SEARCH),
        "before" => tr(k::fxp::BEFORE),
        "mosh" => tr(k::fxp::MOSH),
        "reset" => tr(k::fxp::RESET),
        "bloom" => tr(k::fxp::BLOOM),
        "freeze" => tr(k::fxp::FREEZE),
        "mv_scale" => tr(k::fxp::MV_SCALE),
        "mv_rotate" => tr(k::fxp::MV_ROTATE),
        "residual" => tr(k::fxp::RESIDUAL),
        "loss" => tr(k::fxp::LOSS),
        "seed" => tr(k::fxp::SEED),
        "bleed" => tr(k::fxp::BLEED),
        "strength" => tr(k::fx::STRENGTH),
        "cols" => tr(k::fx::COLUMNS),
        "rows" => tr(k::fx::ROWS),
        "pos_x" => tr(k::fxp::POS_X),
        "pos_y" => tr(k::fxp::POS_Y),
        "pos_z" => tr(k::fxp::POS_Z),
        "rot_x" => tr(k::fxp::ROT_X),
        "rot_y" => tr(k::fxp::ROT_Y),
        "rot_z" => tr(k::fxp::ROT_Z),
        "anchor_x" => tr(k::fxp::ANCHOR_X),
        "anchor_y" => tr(k::fxp::ANCHOR_Y),
        // the “Geometry” node (R.62)
        "crop_l" => tr(k::fxp::CROP_L),
        "crop_t" => tr(k::fxp::CROP_T),
        "crop_r" => tr(k::fxp::CROP_R),
        "crop_b" => tr(k::fxp::CROP_B),
        "rot" => tr(k::fxp::ROT),
        "scale" => tr(k::fxp::SCALE),
        "fov_deg" => tr(k::fxp::FOV_DEG),
        // R.47 video effects (Kv2)
        "brightness" => tr(k::fxp::BRIGHTNESS),
        "contrast" => tr(k::fxp::CONTRAST),
        "saturation" => tr(k::fxp::SATURATION),
        "hue" => tr(k::fxp::HUE),
        "levels" => tr(k::fxp::LEVELS),
        "x0" => tr(k::fxp::X0),
        "y0" => tr(k::fxp::Y0),
        "x1" => tr(k::fxp::X1),
        "y1" => tr(k::fxp::Y1),
        "x2" => tr(k::fxp::X2),
        "y2" => tr(k::fxp::Y2),
        "x3" => tr(k::fxp::X3),
        "y3" => tr(k::fxp::Y3),
        // R.47 barriers (Kv3)
        "offset_x" => tr(k::fxp::OFFSET_X),
        "offset_y" => tr(k::fxp::OFFSET_Y),
        "opacity" => tr(k::fxp::OPACITY),
        "center_x" => tr(k::fxp::CENTER_X),
        "center_y" => tr(k::fxp::CENTER_Y),
        // R.47 geo (Kv4)
        "k1" => tr(k::fxp::K1),
        "k2" => tr(k::fxp::K2),
        "freq" => tr(k::fxp::FREQ),
        "phase" => tr(k::fxp::PHASE),
        "segments" => tr(k::fxp::SEGMENTS),
        "curvature" => tr(k::fxp::CURVATURE),
        // parameters of the R.51 transition kinds: the gesture centre, volumetric panels
        // (caught by t508 — they were shown as raw English names)
        "cx" => tr(k::fxp::CX),
        "cy" => tr(k::fxp::CY),
        "count" => tr(k::fxp::COUNT),
        "persp" => tr(k::fxp::PERSP),
        "shade" => tr(k::fxp::SHADE),
        "curl" => tr(k::fxp::CURL),
        "shadow" => tr(k::fxp::SHADOW),
        "steps" => tr(k::fxp::STEPS),
        // the VHS tape simulation's physical quantities (vhs-tape-simulation); a head's three
        // rows share one caption each — the deck face names the head
        "tracking_um" => tr(k::fxp::TRACKING_UM),
        "skew_um" => tr(k::fxp::SKEW_UM),
        "cn_db" => tr(k::fxp::CN_DB),
        "dropouts_per_s" => tr(k::fxp::DROPOUTS_PER_S),
        "dropout_us" => tr(k::fxp::DROPOUT_US),
        "jitter_us" => tr(k::fxp::JITTER_US),
        "switch_lines" => tr(k::fxp::SWITCH_LINES),
        "switch_skew_us" => tr(k::fxp::SWITCH_SKEW_US),
        "white_clip" => tr(k::fxp::WHITE_CLIP),
        "dark_clip" => tr(k::fxp::DARK_CLIP),
        "chroma_db" => tr(k::fxp::CHROMA_DB),
        "tape_saturation" => tr(k::fxp::TAPE_SATURATION),
        // the deck's sound (sim-audio-pairs)
        "ac_gap" => tr(k::fxp::AC_GAP),
        "ac_spacing" => tr(k::fxp::AC_SPACING),
        "bias" => tr(k::fxp::BIAS),
        "rec_level_db" => tr(k::fxp::REC_LEVEL_DB),
        "rec_a_spacing" | "rec_b_spacing" | "play_a_spacing" | "play_b_spacing" => tr(k::fxp::SPACING),
        "rec_a_gap" | "rec_b_gap" | "play_a_gap" | "play_b_gap" => tr(k::fxp::GAP),
        "rec_a_output" | "rec_b_output" | "play_a_output" | "play_b_output" => tr(k::fxp::OUTPUT),
        // camera_isp's rows (camera-isp-simulation): its own catalog section
        other => match crate::isp_panel::row_label(other) {
            Some(s) => s,
            // a parameter without a caption in the catalogue — visible at once, not silently
            None => return other.to_string(),
        },
    };
    s.to_string()
}

/// THE WINDOW BODY IN A SCROLL, the buttons — below it (R.66, form contract), and the body FILLS
/// the window (windows-fill-their-area).
///
/// A window that has outgrown the screen has no right to hide its actions: in R.65
/// this is exactly how the track window’s “Close” and “Cancel” went past the edge, and
/// a test caught it, not the eye. Every window is resizable and has a size bounded by the screen
/// (`window_shell`), so the scroll takes the window’s height minus the action row and its whole
/// width. The former cap — 0.62 of the SCREEN, with the scroll shrunk to its content — left an
/// enlarged window an empty frame around a fixed body: “you look through a needle’s eye on a big
/// window” (kkt-26.11.01 item 12).
pub fn window_body<R>(ui: &mut egui::Ui, body: impl FnOnce(&mut egui::Ui) -> R) -> R {
    fill_scroll(ui, ACTIONS_H, false, body)
}

/// The same filling body for a window WITHOUT an action row (the message log, the search, the
/// Guide's lists): the scroll reaches the window's bottom edge.
pub fn window_fill<R>(ui: &mut egui::Ui, body: impl FnOnce(&mut egui::Ui) -> R) -> R {
    fill_scroll(ui, 0.0, false, body)
}

/// A filling log at the window's bottom: it follows its newest line (the diagnostics log).
pub fn window_log<R>(ui: &mut egui::Ui, body: impl FnOnce(&mut egui::Ui) -> R) -> R {
    fill_scroll(ui, 0.0, true, body)
}

fn fill_scroll<R>(
    ui: &mut egui::Ui,
    below: f32,
    stick: bool,
    body: impl FnOnce(&mut egui::Ui) -> R,
) -> R {
    if crate::window_shell::in_modal() {
        // a modal cannot be resized: a filling body would take the whole screen. It keeps the
        // content-sized body capped by the screen, so its buttons stay visible (R.66)
        let screen = (ui.ctx().content_rect().height() * 0.62).max(240.0);
        return egui::ScrollArea::vertical()
            .max_height(screen)
            .auto_shrink([true, true])
            .show(ui, body)
            .inner;
    }
    // what the window draws below the body (the action row), as measured last frame by the
    // shell: the body is then EXACTLY the window minus it, so fitting and filling agree to the
    // point and nothing grows by itself (t918). The constant is only the first frame's guess.
    let tail = fill_probe::tail(ui).unwrap_or(below);
    let avail = (ui.available_height() - tail).max(MIN_BODY_H);
    let top = ui.cursor().top();
    let out = if crate::window_shell::fitting() {
        // a fresh window opens at its content's height, down to the screen's bottom edge. Not
        // padded up to the window's minimum: a fitted window's minimum is set under its content
        // (`Shell::width`), so fitting and filling agree and the window never moves by itself
        // once shown (t918)
        // a window placed by its bottom edge grows up: its room reaches the screen's top
        let screen = ui.ctx().content_rect();
        let from = if crate::window_shell::grows_up() { screen.top() + 48.0 } else { top };
        let room = (screen.bottom() - from - tail - 48.0).max(avail);
        // `min_scrolled_height`: egui bounds a scroll by the window's CURRENT room, and a fresh
        // window starts at its minimum — the content could not raise it
        egui::ScrollArea::vertical()
            .max_height(room)
            .min_scrolled_height(room)
            .auto_shrink([false, true])
            .stick_to_bottom(stick)
            .show(ui, body)
    } else {
        egui::ScrollArea::vertical()
            .max_height(avail)
            .min_scrolled_height(avail)
            .auto_shrink([false, false])
            .stick_to_bottom(stick)
            .show(ui, body)
    };
    // the body is what the scroll TOOK (its `inner_rect` can be taller than the space it
    // allocated: then the "tail" read zero and the action row was left out of the fit)
    let r = egui::Rect::from_min_max(
        egui::pos2(out.inner_rect.left(), top),
        egui::pos2(out.inner_rect.right(), ui.min_rect().bottom()),
    );
    fill_probe::note(ui, r);
    #[cfg(test)]
    fill_probe::note_content(ui, out.content_size.y);
    out.inner
}

/// The lowest a window body gets: none of its own — the window's minimum size is the floor, and
/// an empty body (a search with no finds yet) must not raise a fitted window by a floor (t918).
const MIN_BODY_H: f32 = 0.0;

/// The rectangle each window's filling body took, by the window's layer — what t1125 reads (the
/// accessibility tree cannot see a scroll area) — and the height the window drew below it, which
/// the shell measures after the window's content and the body reads the next frame. `Copy`
/// values in egui's temp memory per window: no allocation per frame after the first.
pub(crate) mod fill_probe {
    use eframe::egui;

    fn key(layer: egui::LayerId) -> egui::Id {
        egui::Id::new(("kt_fill_probe", layer))
    }

    fn tail_key(layer: egui::LayerId) -> egui::Id {
        egui::Id::new(("kt_fill_tail", layer))
    }

    /// Several bodies in one window (the Guide's two sides) make one: the union of this pass's.
    pub fn note(ui: &egui::Ui, rect: egui::Rect) {
        let id = key(ui.layer_id());
        let pass = ui.ctx().cumulative_pass_nr();
        ui.ctx().data_mut(|d| {
            let v = d.get_temp_mut_or_insert_with::<(u64, egui::Rect)>(id, || (pass, rect));
            *v = if v.0 == pass { (pass, v.1.union(rect)) } else { (pass, rect) };
        });
    }

    /// The height of what a window's bodies hold (the form guard: a scrolling form that is no
    /// shorter in a wider window leaves the width unused).
    #[cfg(test)]
    pub fn note_content(ui: &egui::Ui, h: f32) {
        let id = egui::Id::new(("kt_fill_content", ui.layer_id()));
        let pass = ui.ctx().cumulative_pass_nr();
        ui.ctx().data_mut(|d| {
            let v = d.get_temp_mut_or_insert_with::<(u64, f32)>(id, || (pass, h));
            *v = if v.0 == pass { (pass, v.1.max(h)) } else { (pass, h) };
        });
    }

    #[cfg(test)]
    pub fn content(ctx: &egui::Context, layer: egui::LayerId) -> Option<f32> {
        ctx.data(|d| d.get_temp::<(u64, f32)>(egui::Id::new(("kt_fill_content", layer)))).map(|(_, h)| h)
    }

    #[cfg(test)]
    pub fn get(ctx: &egui::Context, layer: egui::LayerId) -> Option<egui::Rect> {
        ctx.data(|d| d.get_temp::<(u64, egui::Rect)>(key(layer))).map(|(_, r)| r)
    }

    /// The shell, after the window's content: how much it drew below the body.
    pub fn measure_tail(ui: &egui::Ui) {
        let layer = ui.layer_id();
        let pass = ui.ctx().cumulative_pass_nr();
        let Some((p, body)) = ui.ctx().data(|d| d.get_temp::<(u64, egui::Rect)>(key(layer))) else { return };
        if p != pass {
            return;
        }
        let tail = (ui.min_rect().bottom() - body.bottom()).max(0.0);
        ui.ctx().data_mut(|d| *d.get_temp_mut_or_insert_with::<f32>(tail_key(layer), || tail) = tail);
    }

    pub fn tail(ui: &egui::Ui) -> Option<f32> {
        ui.ctx().data(|d| d.get_temp::<f32>(tail_key(ui.layer_id())))
    }
}

/// How tall a popup list may be: the room the screen has below the current position, minus a
/// margin — never a fixed number (the picker was 160 + 450 points on any screen, item 12).
pub fn popup_list_height(ui: &egui::Ui) -> f32 {
    (ui.ctx().content_rect().bottom() - ui.cursor().top() - 24.0).max(160.0)
}

/// How much of the window height the action button row keeps for itself: a
/// separator plus the row of buttons. One number per programme — `window_body` subtracts it,
/// and `window_actions` draws within it.
const ACTIONS_H: f32 = 34.0;

/// A COLLAPSIBLE form group — the sample is “Transform” (R.64/R.66).
///
/// The collapse state lives in egui memory by `id`, so it is the state of the WINDOW,
/// not of the project: it does not go into the file and does not go through undo.
pub fn group<R>(
    ui: &mut egui::Ui,
    id: &str,
    title: &str,
    body: impl FnOnce(&mut egui::Ui) -> R,
) -> Option<R> {
    let r = egui::CollapsingHeader::new(title)
        .id_salt(("form_group", id))
        .default_open(true)
        .show(ui, body);
    // the group header is the GESTURE target: the live scenario cannot find a `CollapsingHeader`
    // in the accessibility tree, and it must not guess offsets (R.27)
    field_probe::note(&format!("grp.{id}"), r.header_response.rect);
    r.body_returned
}

/// The tour step's STATIC accent outline around its target (welcome-window-and-tour, the owner
/// 2026-10-28: "yes, it may draw"). Drawn by the target in its own layer; nothing animates.
pub fn lesson_outline(ui: &egui::Ui, rect: egui::Rect) {
    ui.painter().rect_stroke(
        rect.expand(1.0),
        2.0,
        egui::Stroke::new(2.0, crate::theme::ACCENT),
        egui::StrokeKind::Outside,
    );
}

/// The tour step's targets mark THEMSELVES (tour-lessons-fixes D3). A menu item or a window's
/// control is drawn deep inside a closure that has no `&mut KtApp` (the generator menu, the
/// effect picker, the curve menu), so the panel publishes the current step's targets here once a
/// frame, and the widget asks "am I one of them?". The outlined rects are recorded for "Show" (is
/// the control on screen?) and for the tests; the buffers are reused, nothing allocates per frame
/// after the first (invariant 12).
pub(crate) mod lesson_mark {
    use crate::i18n::Key;
    use crate::lessons::Target;
    use eframe::egui;
    use std::cell::{Cell, RefCell};

    thread_local! {
        static CUR: Cell<&'static [Target]> = const { Cell::new(&[]) };
        static SEEN: RefCell<Vec<(&'static str, egui::Rect)>> = const { RefCell::new(Vec::new()) };
        static LAST: RefCell<Vec<(&'static str, egui::Rect)>> = const { RefCell::new(Vec::new()) };
        static SCROLL: Cell<Option<&'static str>> = const { Cell::new(None) };
    }

    /// A new frame of the panel: what was outlined since the last call becomes "last frame".
    pub(crate) fn begin(targets: &'static [Target]) {
        SEEN.with(|s| {
            LAST.with(|l| {
                let (mut s, mut l) = (s.borrow_mut(), l.borrow_mut());
                l.clear();
                std::mem::swap(&mut *s, &mut *l);
            })
        });
        CUR.set(targets);
    }

    /// The targets changed inside the frame (a step closed): no new frame of records.
    pub(crate) fn set(targets: &'static [Target]) {
        CUR.set(targets);
    }

    /// Record an outline drawn elsewhere (the timeline targets, drawn by `lessons.rs`).
    pub(crate) fn note(tag: &'static str, r: egui::Rect) {
        SEEN.with(|s| s.borrow_mut().push((tag, r)));
        // the live scenario reads the outline from the program's own record (R.27)
        if super::field_probe::on() {
            super::field_probe::note(&format!("lesson.mark.{tag}"), r);
        }
    }

    /// The rect a target's outline had in this or the previous frame.
    pub(crate) fn seen(tag: &str) -> Option<egui::Rect> {
        let find = |v: &RefCell<Vec<(&'static str, egui::Rect)>>| v.borrow().iter().rev().find(|(t, _)| *t == tag).map(|(_, r)| *r);
        SEEN.with(find).or_else(|| LAST.with(find))
    }

    /// "Show" on a control: it scrolls itself into view when it is drawn next.
    pub(crate) fn request_scroll(name: &'static str) {
        SCROLL.set(Some(name));
    }

    fn outline(ui: &egui::Ui, rect: egui::Rect) {
        super::lesson_outline(ui, rect);
    }

    /// A named control (`lessons::CONTROLS`): outlined while its step is current.
    pub(crate) fn control(ui: &egui::Ui, name: &'static str, r: &egui::Response) {
        if !CUR.get().iter().any(|t| matches!(t, Target::Control(n) if *n == name)) {
            return;
        }
        outline(ui, r.rect);
        note(name, r.rect);
        // and under its own name: the live scenario clicks the control the step names
        super::field_probe::note(name, r.rect);
        if SCROLL.get() == Some(name) {
            SCROLL.set(None);
            r.scroll_to_me(None);
        }
    }

    /// A menu item of catalog key `key`: outlined when a current target's menu path holds it past
    /// its root, or when it is the item of an event's right-click target.
    pub(crate) fn item(ui: &egui::Ui, key: Key, rect: egui::Rect) {
        let hit = CUR.get().iter().any(|t| match t {
            Target::Menu(path) => path.iter().skip(1).any(|k| *k == key),
            Target::ClipMenu { item, .. } => *item == key,
            _ => false,
        });
        if hit {
            outline(ui, rect);
            note("menu", rect);
        }
    }
}

/// ACTIONS row of the window — BELOW the scrolling body. A separate call, not
/// a second closure: both closures would hold the same borrow
/// (the hint accumulator), and the borrow checker is right.
pub fn window_actions(ui: &mut egui::Ui, actions: impl FnOnce(&mut egui::Ui)) {
    ui.separator();
    actions(ui);
}

/// An action drawn as an icon (`v26.10` T7): the status bar says its name and hint, the accessible
/// name is its name.
pub fn icon_action(
    ui: &mut egui::Ui,
    hover: &mut Option<String>,
    icon: &str,
    name: &str,
    hint: Option<&str>,
    enabled: bool,
) -> egui::Response {
    let r = ui.add_enabled(enabled, egui::Button::new(icon));
    r.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, enabled, name));
    let text = match hint {
        Some(h) => format!("{name}. {h}"),
        None => name.to_string(),
    };
    // a dead icon says what it is too: `hovered` is false on a disabled widget
    if r.contains_pointer() {
        *hover = Some(text);
    }
    r
}

/// The number of what a window edits (`v26.10` W3): small and weak, at the row's free end.
pub fn entity_number(ui: &mut egui::Ui, id: u64) {
    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
        ui.label(egui::RichText::new(format!("#{id}")).small().weak());
    });
}

/// Row of a NUMBER WITHOUT A SPEC (R.66).
///
/// Not every window quantity has a `ParamSpec`: morpher shift in ms,
/// camera duration in seconds, timeline fields — these are model and
/// UI properties, not effect parameters, and inventing a spec for them would
/// misstate their nature. Yet they MUST be drawn in the SAME row, while the limits,
/// step and unit MUST come from ONE place next to the quantity’s definition,
/// not from the drawing code (otherwise one and the same number in two
/// windows would get different bounds — the R.33 defect with Gain −24…24 versus −48…24).
pub struct NumRow<'a> {
    /// Label on the left. Empty — a row without a label (for example the second in a pair).
    pub label: &'a str,
    /// Rectangle name for live scenarios (`field_probe`).
    pub probe: &'a str,
    pub unit: ParamUnit,
    pub min: f64,
    pub max: f64,
    pub step: f64,
    /// Width of the slider next to the number; `None` — number only.
    pub slider: Option<f32>,
}

impl NumRow<'_> {
    fn spec(&self) -> ParamSpec {
        ParamSpec {
            name: std::borrow::Cow::Borrowed(""),
            ty: ParamType::Num,
            min: self.min,
            max: self.max,
            default: self.min,
            step: self.step,
            unit: self.unit,
            kind: ParamKind::Smooth,
            label: std::borrow::Cow::Borrowed(""),
        }
    }
}

/// Draw a row of a number without a spec. Returns a RESPONSE, not “touched”:
/// the caller sometimes needs “released” too (sorting keys on release,
/// R.33), and “focus left”.
pub fn plain_row(ui: &mut egui::Ui, row: &NumRow<'_>, v: &mut f64) -> egui::Response {
    if !row.label.is_empty() {
        ui.label(row.label);
    }
    let spec = row.spec();
    let r = param_edit(ui, &spec, v, row.slider);
    field_probe::note(row.probe, r.rect);
    r
}

/// An event's gain as a number (R.72): the floor reads `mute` and takes the word back, so the
/// field says what the event does there, not "−60 dB".
pub fn event_gain_field(
    ui: &mut egui::Ui,
    probe: &str,
    min: f64,
    max: f64,
    mute: &str,
    v: &mut f64,
) -> egui::Response {
    let r = ui.add(
        egui::DragValue::new(v)
            .range(min..=max)
            .clamp_existing_to_range(false)
            .speed(0.1)
            .custom_formatter(|n, _| {
                if n <= min { mute.to_string() } else { format!("{n:.1} dB") }
            })
            .custom_parser(|t| {
                let t = t.trim();
                if t.eq_ignore_ascii_case(mute) {
                    return Some(min);
                }
                t.trim_end_matches("dB").trim().replace('−', "-").parse().ok()
            }),
    );
    field_probe::note(probe, r.rect);
    r
}

/// A PAIR of values on one line (X/Y, width/height) — the model for
/// “Transform” (R.64): two numbers of one quantity are read together, and
/// splitting them across lines wastes space (rule 13).
pub fn pair_row(
    ui: &mut egui::Ui,
    label: &str,
    a: (&NumRow<'_>, &mut f64),
    b: (&NumRow<'_>, &mut f64),
) -> bool {
    let mut changed = false;
    ui.horizontal(|ui| {
        if !label.is_empty() {
            ui.label(label);
        }
        changed |= plain_row(ui, a.0, a.1).changed();
        changed |= plain_row(ui, b.0, b.1).changed();
    });
    changed
}

/// Unified numeric control of a parameter. Range, step and unit — from the spec.
/// A passport row's value as `param_value` shows it, as text (a graph node's text level, canvas-view D2.4).
pub fn param_text(spec: &ParamSpec, v: f64) -> String {
    if spec.unit == ParamUnit::Percent {
        let d = if spec.step * 100.0 >= 1.0 { 0 } else { 1 };
        return format!("{:.*} %", d, v * 100.0);
    }
    let d = if spec.step >= 1.0 { 0 } else if spec.step >= 0.1 { 1 } else { 2 };
    format!("{:.*}{}", d, v, unit_suffix(spec.unit))
}

pub fn param_value(ui: &mut egui::Ui, spec: &ParamSpec, v: &mut f64) -> egui::Response {
    // Fraction shown as a percentage (R.53, item 415): the conversion lives HERE and
    // only here — in the model, in the file and in the curves the value stays a fraction.
    if spec.unit == ParamUnit::Percent {
        let mut pct = *v * 100.0;
        let step = spec.step * 100.0;
        let mut dv = egui::DragValue::new(&mut pct)
            .range(spec.min * 100.0..=spec.max * 100.0)
            .clamp_existing_to_range(false)
            .speed(step)
            .suffix(" %");
        if step >= 1.0 {
            dv = dv.max_decimals(0);
        } else {
            dv = dv.max_decimals(1);
        }
        let r = ui.add(dv);
        if r.changed() {
            *v = pct / 100.0;
        }
        return r;
    }
    // `clamp_existing_to_range(false)`: a field never writes from a frame of drawing
    // (input-without-work). A plugin row stored as f32 holds -0.8 as -0.800000012, below the
    // passport's floor: clamped on display it read "changed" on EVERY frame, the window wrote it
    // back, the cast put it below the floor again — each mouse move was an edit and a rebuild of
    // the whole engine (the owner's VHS Tape, kkt-26.11.07b G5/G7).
    let mut dv = egui::DragValue::new(v)
        .range(spec.min..=spec.max)
        .clamp_existing_to_range(false)
        .speed(spec.step);
    let suffix = unit_suffix(spec.unit);
    if !suffix.is_empty() {
        dv = dv.suffix(suffix);
    }
    // integer parameters do not show the fractional part
    if spec.step >= 1.0 {
        dv = dv.max_decimals(0);
    }
    ui.add(dv)
}

/// A number plus an optional slider — ONE value and one answer
/// “touched”. The order (number first, then slider) is fixed: the field stays
/// where it is for parameters without a slider, and the form does not “jump”
/// (rule 3 of the checklist).
fn param_edit(
    ui: &mut egui::Ui,
    spec: &ParamSpec,
    v: &mut f64,
    slider: Option<f32>,
) -> egui::Response {
    let r = param_value(ui, spec, v);
    match slider {
        None => r,
        Some(w) => {
            let h = r.rect.height();
            let s = ui.add_sized(
                [w, h],
                egui::Slider::new(v, spec.min..=spec.max)
                    .clamping(egui::SliderClamping::Edits)
                    .show_value(false),
            );
            r | s
        }
    }
}

/// Link between parameter fields and curves (R.38 items 15-16).
///
/// The claims, verbatim: “when pressing a keyframe — so that the values written in the fields
/// have a link with the keyframe” and “a feeling that effects have some separate
/// “default” state of values.”
///
/// The second is a consequence of the first: with a live curve the field was
/// the base rule, while the engine took the curve value. The base stayed invisible,
/// surfacing when the curve was removed and looking like a “separate state”.
pub struct CurveBind<'a> {
    pub curves: &'a mut Vec<kt_model::ParamCurve>,
    /// Selected key of the automation widget: (curve, index).
    pub sel: Option<(usize, usize)>,
    /// Cursor position IN THE CURVE DOMAIN — the key lands here when none
    /// is selected.
    pub at: kt_time::Tick,
    /// The row's binding door (property-system, the owner's з6): "Driven by…" ON THE ROW,
    /// the driven mark at the row. `None` — a carrier without the door (its curves are
    /// somebody else's: a wand-followed mask, a deck's tracking numbers).
    pub link: Option<LinkDoor<'a>>,
}

/// The door of ONE carrier's rows: the model's source enumeration, the document snapshot
/// for the mark's words, and the "Curve…" request. The write goes through `CurveBind::curves`
/// itself — the window's existing command carries it in the same undo step as any other
/// edit of the frame (the block's behaviour, now at the row).
pub struct LinkDoor<'a> {
    /// EVERY resolvable source (`Project::link_sources`), built ON PRESS, never per frame.
    pub sources: Box<dyn Fn() -> Vec<kt_model::LinkSource> + 'a>,
    /// The document snapshot: the driver in words for the mark and the hint (C33).
    pub doc: &'a kt_model::Project,
    /// The event this row's carrier belongs to (`self/…` addresses).
    pub me: kt_model::ClipId,
    /// The project's frame step: a freshly bound curve has no keys yet, and the field
    /// shows the RESOLVED value at the cursor (C33), not a zero.
    pub frame_step: i64,
    /// The row asks to open its curve block: the index into `CurveBind::curves`; the
    /// window's `AutoView` takes it at the frame's end.
    pub open: &'a mut Option<usize>,
    /// Why this row cannot be driven — the menu stands greyed and the hint says why
    /// (rule 16: an impossibility is an error, not a silence).
    pub refused: Option<&'a str>,
}

impl CurveBind<'_> {
    fn index_of(&self, param: &str) -> Option<usize> {
        self.curves.iter().position(|c| c.param == param)
    }

    /// Whether the parameter has a LIVE curve — this decides where both the
    /// field and its paired frequency-response graph (R.48) write.
    pub fn has_curve<P: HasParams + ?Sized>(&self, _f: &P, param: &str) -> bool {
        self.index_of(param).is_some()
    }

    /// What the field SHOWS for this parameter: the value of the selected key,
    /// the value of the curve under the cursor, or the base (R.38 item 15).
    pub fn shown<P: HasParams + ?Sized>(&self, f: &P, param: &str) -> f64 {
        let base = f.get_param(param).unwrap_or(0.0);
        match self.index_of(param) {
            Some(ci) => {
                let key = match self.sel {
                    Some((c, k)) if c == ci && k < self.curves[ci].keys.len() => Some(k),
                    _ => None,
                };
                bound_value(&self.curves[ci], key, self.at)
            }
            None => base,
        }
    }

    /// What the field EDITS — exactly what it shows.
    pub fn apply<P: HasParams + ?Sized>(&mut self, _f: &mut P, param: &str, v: f64) {
        let Some(ci) = self.index_of(param) else { return };
        let key = match self.sel {
            Some((c, k)) if c == ci && k < self.curves[ci].keys.len() => Some(k),
            _ => None,
        };
        let at = self.at;
        bound_apply(&mut self.curves[ci], key, at, v);
    }
}

/// What exactly touched the parameter field (R.43, item 291).
///
/// Previously both edits returned ONE `bool`, and the caller could not know
/// where to write the result: to `SetFx` or `SetFxAuto`.
/// `fx_editor` wrote only to `SetFx`, so a key edit by NUMBER died with the
/// frame and the field “reset to the previous value” — the user’s claim of
/// R.43 item 1. The morpher had one flag for both edit sources, so it worked
/// there.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct ParamsChanged {
    /// Base of the effect touched (parameter without a live curve) → `SetFx`.
    pub base: bool,
    /// Curve touched (key of a parameter with a live curve) → `SetFxAuto`.
    pub curve: bool,
    /// The key's "Analyze" was pressed (chroma-key-upgrade D7): no edit yet, the caller starts the job.
    pub analyze: bool,
}

impl ParamsChanged {
    pub fn any(self) -> bool {
        self.base || self.curve
    }
    fn base() -> ParamsChanged {
        ParamsChanged { base: true, ..Default::default() }
    }
    fn curve() -> ParamsChanged {
        ParamsChanged { curve: true, ..Default::default() }
    }
}

impl std::ops::BitOrAssign for ParamsChanged {
    fn bitor_assign(&mut self, o: ParamsChanged) {
        self.base |= o.base;
        self.curve |= o.curve;
        self.analyze |= o.analyze;
    }
}

/// Menu item with a CHORD (R.49, item 362).
///
/// The chord is an argument, not part of the translatable phrase.
/// While it lived in the catalog value (“Delete (Del)”), one string served different
/// contexts, and in half of them the promise was false: in a NAMED REGION the Del key
/// deletes nothing (it deletes the selected events), yet the label promised it.
/// The translator also had it worse: the chord is not translated, yet it had to be
/// edited in five catalogs.
///
/// The separator is `\t`: egui places the label and the chord at the edges of the item,
/// as system menus do.
pub fn menu_item(ui: &mut egui::Ui, label: &str, accel: Option<&str>) -> bool {
    menu_item_probed(ui, label, accel).0
}

/// The same PLUS the item’s RECTANGLE: live scenarios have no way to find an
/// egui menu item (it is absent from the accessibility tree), and they must not guess offsets.
pub fn menu_item_probed(ui: &mut egui::Ui, label: &str, accel: Option<&str>) -> (bool, egui::Rect) {
    let r = menu_button(ui, label, accel.unwrap_or(""));
    (r.clicked(), r.rect)
}

/// A menu item's button; an empty accelerator (the command has no key in this style) prints none.
pub fn menu_button(ui: &mut egui::Ui, label: &str, accel: &str) -> egui::Response {
    if accel.is_empty() { ui.button(label) } else { ui.button(format!("{label}\t{accel}")) }
}

/// Rectangles of the parameter fields of the last frame — ONLY for live scenarios
/// (`KT_GEOM_DUMP`, rule R.27 “coordinates are taken from the program ITSELF”).
/// `egui::DragValue` has no node in the accessibility tree, and its label cannot be
/// used to find it, neither by the harness nor by a script: without this list a scenario
/// on a parameter field would have to be written with guessed offsets inside the window.
/// In a normal run the branch costs one `OnceLock` check.
pub(crate) mod field_probe {
    use eframe::egui;
    use std::cell::RefCell;
    use std::sync::OnceLock;

    thread_local! {
        static RECTS: RefCell<Vec<(String, egui::Rect)>> = const { RefCell::new(Vec::new()) };
        /// Where a detached window's pass stands from the main window (detached-windows): its places are noted in
        /// the main window's points, so a live scenario presses them on the screen as it presses the rest.
        static SHIFT: std::cell::Cell<egui::Vec2> = const { std::cell::Cell::new(egui::Vec2::ZERO) };
        /// What a detached window's pass noted (`shifted` hands it back).
        static CAUGHT: RefCell<Option<Vec<(String, egui::Rect)>>> = const { RefCell::new(None) };
    }

    /// Note the places of `f` moved by `by` (a detached window's pass); returns them too, so the main window's dump
    /// keeps them between the window's own passes (a pass runs only on its news).
    pub(crate) fn shifted<R>(by: egui::Vec2, f: impl FnOnce() -> R) -> (R, Vec<(String, egui::Rect)>) {
        let was = SHIFT.replace(by);
        CAUGHT.with(|c| *c.borrow_mut() = on().then(Vec::new));
        let r = f();
        SHIFT.set(was);
        let noted = CAUGHT.with(|c| c.borrow_mut().take()).unwrap_or_default();
        (r, noted)
    }

    /// Note places kept from a detached window's last pass (they are already moved).
    pub(crate) fn note_kept(kept: &[(String, egui::Rect)]) {
        if !on() {
            return;
        }
        RECTS.with(|v| {
            let mut v = v.borrow_mut();
            for (n, r) in kept {
                v.retain(|(m, _)| m != n);
                v.push((n.clone(), *r));
            }
        });
    }

    #[cfg(test)]
    thread_local! {
        static SEEN: RefCell<std::collections::HashMap<String, egui::Rect>> = RefCell::new(Default::default());
    }

    pub(crate) fn on() -> bool {
        static ON: OnceLock<bool> = OnceLock::new();
        *ON.get_or_init(|| std::env::var("KT_GEOM_DUMP").is_ok())
    }

    pub(crate) fn note(name: &str, r: egui::Rect) {
        let r = r.translate(SHIFT.get());
        // a harness test presses what a live scenario presses, by the same name
        #[cfg(test)]
        SEEN.with(|v| {
            v.borrow_mut().insert(name.to_string(), r);
        });
        if !on() {
            return;
        }
        CAUGHT.with(|c| {
            if let Some(c) = c.borrow_mut().as_mut() {
                c.push((name.to_string(), r));
            }
        });
        RECTS.with(|v| {
            let mut v = v.borrow_mut();
            v.retain(|(n, _)| n != name);
            v.push((name.to_string(), r));
        });
    }

    /// The same, for a name assembled at run time (`duck.key.{id}`, the strips): the name is
    /// taken whole. In a test build the harness reads it; in the product only the dump does —
    /// a `format!.leak()` per frame per row would be a leak in the program.
    pub(crate) fn note_owned(name: String, r: egui::Rect) {
        let r = r.translate(SHIFT.get());
        let dump = on();
        if dump {
            CAUGHT.with(|c| {
                if let Some(c) = c.borrow_mut().as_mut() {
                    c.push((name.clone(), r));
                }
            });
            // the LIVE dump's store too: the names built at run time are the live scenarios'
            // clicks as much as the literal ones are (the duck.* section's own finding — the
            // continuation's leak fix had dropped this store, and the live clicks went dark)
            RECTS.with(|v| {
                let mut v = v.borrow_mut();
                v.retain(|(n, _)| n.as_str() != name);
                v.push((name.clone(), r));
            });
        }
        #[cfg(test)]
        SEEN.with(|v| {
            v.borrow_mut().insert(name, r);
        });
        #[allow(unused_variables)]
        let _ = dump;
    }

    /// The rectangle of a place, last noted (the harness has no dump).
    #[cfg(test)]
    pub(crate) fn rect_of(name: &str) -> Option<egui::Rect> {
        SEEN.with(|v| v.borrow().get(name).copied())
    }

    /// Forget every place (a form guard lays one form out at a time).
    #[cfg(test)]
    pub(crate) fn clear_seen() {
        SEEN.with(|v| v.borrow_mut().clear());
    }

    /// Every place noted since `clear_seen`, by name.
    #[cfg(test)]
    pub(crate) fn seen() -> Vec<(String, egui::Rect)> {
        SEEN.with(|v| v.borrow().iter().map(|(n, r)| (n.clone(), *r)).collect())
    }

    /// The union of every place noted since `clear_seen`.
    #[cfg(test)]
    pub(crate) fn seen_union() -> egui::Rect {
        SEEN.with(|v| v.borrow().values().fold(egui::Rect::NOTHING, |a, r| a.union(*r)))
    }

    /// Forget a place, so a test can ask whether a later frame published it again.
    #[cfg(test)]
    pub(crate) fn forget(name: &str) {
        SEEN.with(|v| {
            v.borrow_mut().remove(name);
        });
    }

    /// Take the accumulated data (the geometry dump is written every 100 ms).
    pub(crate) fn take() -> Vec<(String, egui::Rect)> {
        RECTS.with(|v| std::mem::take(&mut *v.borrow_mut()))
    }
}

/// Hints from CLOSURES (R.53, item 415). Rule 10 requires exactly one place for a hint —
/// the bottom right of the status line — but the shared widgets (`param_row_bound`,
/// `color_row`) are drawn inside `Window::show`, where `&mut KtApp` is not available, and
/// threading the accumulator through seven signatures would mean changing every call just
/// for a line of text. The mechanism is the same as for `field_probe`:
/// the widget puts it in, and `KtApp` takes it out at the end of
/// the frame.
pub(crate) mod hint_sink {
    use std::cell::RefCell;

    thread_local! {
        static TEXT: RefCell<Option<String>> = const { RefCell::new(None) };
    }

    pub(crate) fn put(text: &str) {
        TEXT.with(|t| *t.borrow_mut() = Some(text.to_string()));
    }

    /// Take the accumulated data (called by `draw_status_hint` at the end of the frame).
    pub(crate) fn take() -> Option<String> {
        TEXT.with(|t| t.borrow_mut().take())
    }
}

/// Human-readable name of the segment shape.
pub fn shape_label(s: kt_model::SegShape) -> &'static str {
    use kt_model::SegShape as S;
    match s {
        S::Linear => tr(k::fx::SHAPE_LINEAR),
        S::Smooth { .. } => tr(k::fx::SHAPE_SMOOTH),
        S::Hold => tr(k::fx::SHAPE_HOLD),
        S::EaseIn { .. } => tr(k::fx::SHAPE_EASE_IN),
        S::EaseOut { .. } => tr(k::fx::SHAPE_EASE_OUT),
        S::Zigzag { .. } => tr(k::fx::SHAPE_ZIGZAG),
        S::Formula { .. } => tr(k::fx::SHAPE_FORMULA),
    }
}

/// A closed set of shapes in display order. ONE list for the whole program:
/// two lists would diverge, and a shape forgotten in one would become unreachable.
pub fn all_shapes() -> [kt_model::SegShape; 6] {
    use kt_model::SegShape as S;
    [
        S::Linear,
        S::DEFAULT,
        S::Hold,
        S::EaseIn { tension: 1.0 },
        S::EaseOut { tension: 1.0 },
        S::Zigzag { periods: 4.0, amplitude: 0.1, profile: Default::default() },
    ]
}

/// Bounds of the shape parameters — ONE table for the fields and the R.67 handle
/// (`automation::shape_dragged`): the same numbers typed twice would drift apart.
pub const TENSION_BOUNDS: (f64, f64) = (0.0, 4.0);
pub const PERIODS_BOUNDS: (f64, f64) = (0.25, 256.0);
/// The amplitude is in units of the parameter and is clamped by the target's passport at
/// evaluation; the field only refuses a negative one (it would be a phase flip).
pub const AMP_BOUNDS: (f64, f64) = (0.0, f64::INFINITY);

/// The mark of a field whose values differ across the edited segments
/// (segment-shape-fields): the person sees “these are not equal”, not the first one's value.
pub const MIXED: &str = "—";

/// What a shape row is called and where its probes live.
pub struct ShapeRow<'a> {
    /// The id salt of the row's lists: two rows of one curve must not share an id.
    pub salt: &'static str,
    /// Prefix of the probe names: `<probe>.kind`, `.item.<i>`, `.tension`, `.periods`, `.amp`,
    /// `.profile`. Without a dot: it is a prefix, not a place a scenario aims at.
    pub probe: &'static str,
    pub label: &'a str,
    pub hint: &'a str,
}

/// Put the shape `s` on the keys `targets` of the curve: a key of ANOTHER kind takes `s`
/// whole, a key of the SAME kind keeps its parameters — picking “Zigzag” on a selection
/// must not reset the zigzags already tuned in it (segment-shape-fields, D2). One body
/// for the row's list and the segment menu.
pub fn pick_shape(curve: &mut kt_model::ParamCurve, targets: &[usize], s: kt_model::SegShape) -> bool {
    let mut changed = false;
    for &i in targets {
        if let Some(k) = curve.keys.get_mut(i)
            && std::mem::discriminant(&k.shape) != std::mem::discriminant(&s)
        {
            k.shape = s;
            changed = true;
        }
    }
    changed
}

/// An edit of one shape parameter over several segments.
#[derive(Debug, Clone, Copy, PartialEq)]
enum FieldEdit {
    /// A typed number — the same value on every segment.
    Set(f64),
    /// A drag — the same AMOUNT on every segment, their differences survive.
    Shift(f64),
}

impl FieldEdit {
    fn on(self, v: f64, (lo, hi): (f64, f64)) -> f64 {
        match self {
            FieldEdit::Set(x) => x.clamp(lo, hi),
            FieldEdit::Shift(d) => (v + d).clamp(lo, hi),
        }
    }
}

/// One number of a shape row over the values `vals`. Writes ONLY from a gesture (R.67, rule
/// 25): `clamp_existing_to_range(false)` — a value from the file beyond the bounds is shown
/// as it is, and a frame of drawing does not write it back clamped. Returns the edit and the
/// field's rectangle (the caller publishes it under its own probe name).
fn shape_num(
    ui: &mut egui::Ui,
    label: &str,
    vals: &[f64],
    bounds: (f64, f64),
    speed: f64,
) -> (Option<FieldEdit>, egui::Rect) {
    ui.label(label);
    let first = vals.first().copied().unwrap_or(0.0);
    let mixed = vals.iter().any(|v| *v != first);
    let mut v = first;
    let mut dv = egui::DragValue::new(&mut v)
        .range(bounds.0..=bounds.1)
        .clamp_existing_to_range(false)
        .speed(speed);
    if mixed {
        dv = dv.custom_formatter(|_, _| MIXED.to_string());
    }
    let r = ui.add(dv);
    let edit = if v == first || !r.changed() {
        None
    } else if r.dragged() {
        Some(FieldEdit::Shift(v - first))
    } else if r.has_focus() || r.lost_focus() {
        Some(FieldEdit::Set(v))
    } else {
        None
    };
    (edit, r.rect)
}

/// THE shape row (segment-shape-fields): the shape of the segments `shown` and its
/// parameters, an edit lands on the keys `targets`. One control for “all segments” and
/// for the selection — the paired ways of one action have one body. Values that differ
/// show [`MIXED`]; with different KINDS there are no parameter fields (a tension and a
/// number of periods have no common meaning). Returns “the curve changed” — one edit, one
/// command for every segment it touched.
pub fn shape_fields(
    ui: &mut egui::Ui,
    row: &ShapeRow<'_>,
    curve: &mut kt_model::ParamCurve,
    targets: &[usize],
    shown: &[usize],
    hover: &mut Option<String>,
) -> bool {
    use kt_model::SegShape as S;
    let mut changed = false;
    let shapes: Vec<S> = shown.iter().filter_map(|i| curve.keys.get(*i).map(|k| k.shape)).collect();
    let cur = shapes.first().copied().unwrap_or_default();
    let same_kind = shapes.iter().all(|s| std::mem::discriminant(s) == std::mem::discriminant(&cur));
    ui.label(row.label);
    // width — measured by the LONGEST shape name (rule 3): the field
    // does not grow past the window and does not jump when the shape changes.
    let widest = all_shapes()
        .iter()
        .map(|s| {
            ui.painter()
                .layout_no_wrap(
                    shape_label(*s).to_string(),
                    egui::TextStyle::Button.resolve(ui.style()),
                    egui::Color32::WHITE,
                )
                .size()
                .x
        })
        .fold(0.0_f32, f32::max);
    let mut pick: Option<S> = None;
    let r = egui::ComboBox::from_id_salt((row.salt, curve.param.clone()))
        .width(widest + 28.0)
        .selected_text(if same_kind { shape_label(cur) } else { MIXED })
        .show_ui(ui, |ui| {
            for (i, s) in all_shapes().into_iter().enumerate() {
                let on = same_kind && std::mem::discriminant(&s) == std::mem::discriminant(&cur);
                let item = ui.selectable_label(on, shape_label(s));
                if field_probe::on() {
                    field_probe::note(&format!("{}.item.{i}", row.probe), item.rect);
                }
                if item.clicked() {
                    pick = Some(s);
                }
            }
        });
    field_probe::note(&format!("{}.kind", row.probe), r.response.rect);
    crate::app::hint_into(hover, r.response, row.hint);
    if let Some(s) = pick {
        changed |= pick_shape(curve, targets, s);
    }
    if !same_kind || shapes.is_empty() {
        return changed;
    }
    // PARAMETERS of the shape — next to it: each kind has its own, and there is no common
    // “stiffness” number here (R.61, D2). The edit lands on every target of this kind.
    match cur {
        S::Smooth { .. } | S::EaseIn { .. } | S::EaseOut { .. } => {
            let vals: Vec<f64> = shapes
                .iter()
                .filter_map(|s| match s {
                    S::Smooth { tension } | S::EaseIn { tension } | S::EaseOut { tension } => Some(*tension),
                    _ => None,
                })
                .collect();
            let (te, rect) = shape_num(ui, tr(k::fx::SHAPE_TENSION), &vals, TENSION_BOUNDS, 0.02);
            field_probe::note(&format!("{}.tension", row.probe), rect);
            if let Some(e) = te {
                for &i in targets {
                    let Some(key) = curve.keys.get_mut(i) else { continue };
                    if let S::Smooth { tension } | S::EaseIn { tension } | S::EaseOut { tension } = &mut key.shape {
                        *tension = e.on(*tension, TENSION_BOUNDS);
                        changed = true;
                    }
                }
            }
        }
        S::Zigzag { profile, .. } => {
            let zig = |f: fn(f64, f64) -> f64| -> Vec<f64> {
                shapes
                    .iter()
                    .filter_map(|s| match s {
                        S::Zigzag { periods, amplitude, .. } => Some(f(*periods, *amplitude)),
                        _ => None,
                    })
                    .collect()
            };
            let (pe, rect) = shape_num(ui, tr(k::fx::SHAPE_PERIODS), &zig(|p, _| p), PERIODS_BOUNDS, 0.1);
            field_probe::note(&format!("{}.periods", row.probe), rect);
            // amplitude in UNITS OF THE PARAMETER: a zigzag around a constant
            // value is the most frequent — and a fraction of the swing would collapse it.
            let (ae, rect) = shape_num(ui, tr(k::fx::SHAPE_AMP), &zig(|_, a| a), AMP_BOUNDS, 0.01);
            field_probe::note(&format!("{}.amp", row.probe), rect);
            ui.label(tr(k::fx::SHAPE_PROFILE));
            let name = |p: kt_model::ZigProfile| match p {
                kt_model::ZigProfile::Triangle => tr(k::fx::ZIG_TRIANGLE),
                kt_model::ZigProfile::Square => tr(k::fx::ZIG_SQUARE),
                kt_model::ZigProfile::Sine => tr(k::fx::ZIG_SINE),
            };
            let same_profile = shapes.iter().all(|s| matches!(s, S::Zigzag { profile: p, .. } if *p == profile));
            let mut new_profile = None;
            let pr = egui::ComboBox::from_id_salt((row.salt, "zig_profile", curve.param.clone()))
                .selected_text(if same_profile { name(profile) } else { MIXED })
                .show_ui(ui, |ui| {
                    for p in
                        [kt_model::ZigProfile::Triangle, kt_model::ZigProfile::Square, kt_model::ZigProfile::Sine]
                    {
                        if ui.selectable_label(same_profile && profile == p, name(p)).clicked() {
                            new_profile = Some(p);
                        }
                    }
                });
            field_probe::note(&format!("{}.profile", row.probe), pr.response.rect);
            for &i in targets {
                let Some(key) = curve.keys.get_mut(i) else { continue };
                if let S::Zigzag { periods, amplitude, profile } = &mut key.shape {
                    if let Some(e) = pe {
                        *periods = e.on(*periods, PERIODS_BOUNDS);
                        changed = true;
                    }
                    if let Some(e) = ae {
                        *amplitude = e.on(*amplitude, AMP_BOUNDS);
                        changed = true;
                    }
                    if let Some(p) = new_profile
                        && *profile != p
                    {
                        *profile = p;
                        changed = true;
                    }
                }
            }
        }
        // text of the segment formula is edited in the curve block (R.67), not here
        S::Linear | S::Hold | S::Formula { .. } => {}
    }
    changed
}

/// “Shape of all segments of the curve” is a command over the curve, not a machine setting
/// (R.61): a machine setting would give “one file, two behaviors”. Speed takes every shape too:
/// the warp map samples it into its profile (slowed-reverb-is-an-event). It is the shape row over
/// every segment; the edit lands on every key (the last one too — the curve stays uniform).
pub fn shape_all_control(
    ui: &mut egui::Ui,
    curve: &mut kt_model::ParamCurve,
    hover: &mut Option<String>,
) -> bool {
    let n = curve.keys.len();
    let targets: Vec<usize> = (0..n).collect();
    // the shape of the last key does not apply: it is not a segment
    let shown = &targets[..if n > 1 { n - 1 } else { n }];
    let row = ShapeRow {
        salt: "shape_all",
        probe: "shape_all",
        label: tr(k::fx::SHAPE_ALL),
        hint: tr(k::fx::SHAPE_ALL_HINT),
    };
    shape_fields(ui, &row, curve, &targets, shown, hover)
}

/// Hint for a widget drawn inside a closure.
pub fn hint(r: &egui::Response, text: &str) {
    if r.hovered() {
        hint_sink::put(text);
    }
}

// ---- publication of a property outward (R.59, stage 3) -------------------------

/// Context of PUBLICATION at the field’s label.
///
/// There is one door: a property can be published outward only by right-clicking
/// the LABEL of its field. A second entry is deliberately not added — otherwise “where is
/// this published” becomes a question, and the public set of a reel must be assembled
/// where the author looks at the property (reconnaissance F-TL-012:
/// the Essential Graphics panel is assembled BY HAND,
/// not derived from the content).
///
/// Whether a window offers a context at all is decided by its host: a morpher patch has no
/// address (`ParamOwner` does not know it), so it passes
/// `None`.
pub struct PublishCtx {
    /// The track that holds the carrier. `None` — we are at the ROOT: the root
    /// is not anyone’s instance, there is nothing to publish from it, and the menu item
    /// is ABSENT ENTIRELY (rule 9, “there are no dead controls”). The reason is given by
    /// the label’s hint (rule 16).
    pub seq: Option<kt_model::MediaId>,
    pub clip: kt_model::ClipId,
    pub owner: kt_model::ParamOwner,
    /// Handles of THIS carrier that are already declared: property name → handle number.
    /// By it the row recognizes itself, draws a pin and offers removal.
    pub published: std::collections::HashMap<String, kt_model::PubId>,
    /// Whether the hint should explain WHY there is no item (rule 16).
    ///
    /// Only when the composition document has one: in a project without a single
    /// reel, the phrase “publication lives inside a composition” would hang over
    /// EVERY label and talk about a mechanism the person has not set up yet —
    /// that is noise (rule 9 and rule 10).
    pub explain_outside: bool,
}

/// What the field label asked for. `KtApp` executes it at the end of the frame — inside
/// `Window::show` the model is out of reach.
#[derive(Debug, Clone)]
pub enum PublishReq {
    /// Open the name dialog for this target. The default name is the LABEL
    /// of the field in the interface language; from then on it is the AUTHOR’s text.
    Publish {
        seq: kt_model::MediaId,
        addr: kt_model::ParamAddr,
        ty: kt_model::ParamType,
        label: String,
    },
    Unpublish {
        seq: kt_model::MediaId,
        id: kt_model::PubId,
    },
}

/// The label request sink — the same mechanism as `hint_sink`: the widget puts it,
/// `KtApp` takes it at the end of the frame.
pub(crate) mod publish_sink {
    use std::cell::RefCell;

    thread_local! {
        static REQ: RefCell<Option<super::PublishReq>> = const { RefCell::new(None) };
    }

    pub(crate) fn put(r: super::PublishReq) {
        REQ.with(|t| *t.borrow_mut() = Some(r));
    }

    pub(crate) fn take() -> Option<super::PublishReq> {
        REQ.with(|t| t.borrow_mut().take())
    }
}

/// The pin before the label of a declared property.
fn pin_prefix(pubc: Option<&PublishCtx>, param: &str) -> &'static str {
    match pubc {
        Some(c) if c.published.contains_key(param) => crate::icons::PIN,
        _ => "",
    }
}

/// Right-click on the label: “Publish…” or “Remove publication”.
///
/// There is NO item outside a reel (rule 9), and this is not silence: the hint of
/// the label itself explains where publication lives at all (rule 16).
fn publish_menu(
    r: &egui::Response,
    pubc: Option<&PublishCtx>,
    param: &str,
    label: &str,
    ty: kt_model::ParamType,
) {
    let Some(c) = pubc else { return };
    let Some(seq) = c.seq else { return };
    let existing = c.published.get(param).copied();
    let (clip, owner, param) = (c.clip, c.owner.clone(), param.to_string());
    // DEFAULT NAME — the label WITHOUT a colon: for fields the colon is part of the layout
    // (“Size:”), while for a composition handle it is its name, and “Size:” in the list
    // looks like a typo (noticed by a live scenario, R.63)
    let label = label.trim().trim_end_matches(':').trim().to_string();
    r.clone().context_menu(|ui| {
        match existing {
            Some(id) => {
                let resp = ui.button(tr(k::pubp::UNPUBLISH));
                field_probe::note(&format!("pub.unpublish.{param}"), resp.rect);
                if resp.clicked() {
                    publish_sink::put(PublishReq::Unpublish { seq, id });
                    ui.close();
                }
            }
            None => {
                let resp = ui.button(tr(k::pubp::PUBLISH));
                field_probe::note(&format!("pub.publish.{param}"), resp.rect);
                if resp.clicked() {
                    publish_sink::put(PublishReq::Publish {
                        seq,
                        addr: kt_model::ParamAddr::new(clip, owner.clone(), param.clone()),
                        ty: ty.clone(),
                        label: label.clone(),
                    });
                    ui.close();
                }
            }
        };
    });
}

/// The publication door on the FIELD ITSELF — where there is no label and adding one
/// for a single caption is not allowed (rule 13). The only such case is
/// the multi-line title text: it takes the full width of the form.
pub fn publish_on_field(
    r: &egui::Response,
    pubc: Option<&PublishCtx>,
    param: &str,
    label: &str,
    ty: kt_model::ParamType,
) {
    publish_menu(r, pubc, param, label, ty);
}

/// The label of a NON-NUMERIC property (text, color, choice, media) — the same publication
/// door as for a number. Returns a `Response`, so the carrier can
/// attach its own hint.
pub fn pub_label(
    ui: &mut egui::Ui,
    text: &str,
    pubc: Option<&PublishCtx>,
    param: &str,
    ty: kt_model::ParamType,
) -> egui::Response {
    let shown = format!("{}{text}", pin_prefix(pubc, param));
    let r = ui.add(egui::Label::new(shown).sense(egui::Sense::click()));
    field_probe::note(&format!("lbl.{param}"), r.rect);
    publish_menu(&r, pubc, param, text, ty);
    if r.hovered()
        && let Some(c) = pubc
        && c.seq.is_none()
        && c.explain_outside
    {
        hint_sink::put(tr(k::pubp::OUTSIDE_REEL));
    }
    r
}

/// The parameter label is CLICKABLE: a double click resets the parameter to the
/// spec default (R.53, item 415). “Restore as it was” must not require
/// the user to remember a number; the hint about it hangs on the label
/// itself, so it is found in the same place as the gesture.
fn param_label_widget(
    ui: &mut egui::Ui,
    text: impl Into<egui::WidgetText>,
    pubc: Option<&PublishCtx>,
    param: &str,
    plain: &str,
    driven: Option<&str>,
    pinned: Option<(f32, f32)>,
) -> bool {
    let r = match pinned {
        // the driven mark never widens the column (rule 3): the label is drawn at the
        // plain caption's size and the mark is truncated at its edge
        Some((w, h)) => ui.add_sized(
            [w, h],
            egui::Label::new(text.into()).sense(egui::Sense::click()).truncate(),
        ),
        None => ui.add(egui::Label::new(text.into()).sense(egui::Sense::click())),
    };
    // The LABEL is also a gesture target (double click, right click), so its
    // rectangle MUST be exported outward: a live scenario has no way to find the
    // `Label` in the accessibility tree, and it must not guess offsets.
    field_probe::note(&format!("lbl.{param}"), r.rect);
    // R.59, stage 3: the same label is the publication door. One hint for
    // both roles (rule 10), and outside a reel it honestly says why there is no
    // item (rule 16).
    publish_menu(&r, pubc, param, plain, kt_model::ParamType::Num);
    // the driven mark's words stand FIRST in the hint (C33: what the person cannot
    // see at the row — the driver in words), then the roles the label carries
    let base = match pubc {
        Some(c) if c.seq.is_none() && c.explain_outside => {
            format!("{}\n{}", tr(k::fx::HINT_RESET), tr(k::pubp::OUTSIDE_REEL))
        }
        Some(c) if c.seq.is_some() => format!("{}\n{}", tr(k::fx::HINT_RESET), tr(k::pubp::HINT_LABEL)),
        _ => tr(k::fx::HINT_RESET).to_string(),
    };
    match driven {
        Some(words) => hint(&r, &format!("{words}\n{base}")),
        None => hint(&r, &base),
    }
    crate::clicks::double(&r)
}

/// The same row, but aware of curves.
///
/// The rule is one: **the field edits exactly what it shows.**
/// - no curve → the effect’s base, as before;
/// - a curve exists and ITS key is selected → that key;
/// - a curve exists, no key selected → the curve value under the cursor, and an edit
///   places a key there (the “+” in the automation panel does the same).
pub fn param_row_bound<P: HasParams + ?Sized>(
    ui: &mut egui::Ui,
    f: &mut P,
    spec: &ParamSpec,
    bind: Option<&mut CurveBind<'_>>,
    pubc: Option<&PublishCtx>,
) -> ParamsChanged {
    param_row_bound_ex(ui, f, spec, bind, pubc, None)
}

/// A parameter field WITH A SLIDER next to it (R.64): the slider is the SAME row, and
/// not a second widget with its own bounds (rule 24). The number and the slider
/// edit one value and write by one rule, `CurveBind`; the slider
/// width is an argument, because the space in the form differs.
pub fn param_row_bound_ex<P: HasParams + ?Sized>(
    ui: &mut egui::Ui,
    f: &mut P,
    spec: &ParamSpec,
    bind: Option<&mut CurveBind<'_>>,
    pubc: Option<&PublishCtx>,
    slider: Option<f32>,
) -> ParamsChanged {
    let none = ParamsChanged::default();
    let Some(base) = f.get_param(&spec.name) else { return none };
    // the label — in the carrier’s OWN area (R.53, item 414): “size” of a title is
    // the font size, not the grain of the Noise effect
    let label = param_label_scoped(f.params_scope(), &spec.name);
    // the driven mark BEFORE anything is drawn (C33: a state is shown where the person
    // looks, for as long as it stands): the row that a source drives says so at itself
    let driven = bind.as_deref().and_then(|b| {
        b.curves.iter().find(|c| c.param == spec.name).and_then(|c| match &c.source {
            kt_model::CurveSource::Link { path, .. } => Some(path.clone()),
            kt_model::CurveSource::Formula { .. } => Some(String::new()),
            kt_model::CurveSource::Keys => None,
        })
    });
    let driven_words: Option<(String, String)> = driven.as_ref().map(|p| {
        if p.is_empty() {
            return (String::new(), String::new());
        }
        match bind.as_deref().and_then(|b| b.link.as_ref()).map(|d| (d.doc, d.me)) {
            Some((doc, me)) => {
                kt_model::LinkPath::parse(p).map(|path| crate::automation::link_words(doc, me, &path)).unwrap_or_else(|| (p.clone(), p.clone()))
            }
            None => (p.clone(), p.clone()),
        }
    });
    let pin = format!("{}{label}", pin_prefix(pubc, &spec.name));
    // the driven mark is ELIDED to the strip's budget (rule 3: the row's column does not
    // move; rule 7: a long name is truncated, and the words live in the hint)
    let mark = driven.as_ref().map(|p| {
        if p.is_empty() {
            " = f".to_string()
        } else {
            format!(" <- {}", driven_words.as_ref().map(|(sh, _)| sh.clone()).unwrap_or_default())
        }
    });
    let pin = match &mark {
        Some(m) => format!("{pin}{m}"),
        None => pin,
    };
    let driven_hint: Option<String> = driven_words.as_ref().map(|(full, _)| full.clone()).filter(|w| !w.is_empty());
    // the label's own size: a driven mark is clipped at it, the column does not move
    let label_size = {
        let font = egui::TextStyle::Body.resolve(ui.style());
        let g = ui.painter().layout_no_wrap(label.clone(), font, egui::Color32::WHITE);
        (g.size().x, g.size().y)
    };
    let Some(bind) = bind else {
        let reset = param_label_widget(ui, pin, pubc, &spec.name, &label, driven_hint.as_deref(), None);
        let mut v = if reset { spec.default } else { base };
        let r = param_edit(ui, spec, &mut v, slider);
        field_probe::note(&spec.name, r.rect);
        return write_base(f, spec, base, v, (r.changed() && edit_gesture(&r)) || reset);
    };
    let Some(ci) = bind.index_of(&spec.name) else {
        // no curve YET — the door creates one with its link in the same gesture
        let reset = param_label_widget(ui, pin, pubc, &spec.name, &label, driven_hint.as_deref(), None);
        let mut v = if reset { spec.default } else { base };
        let r = param_edit(ui, spec, &mut v, slider);
        field_probe::note(&spec.name, r.rect);
        let mut ch = write_base(f, spec, base, v, (r.changed() && edit_gesture(&r)) || reset);
        if row_link_menu(ui, bind, &spec.name, r.rect) {
            ch = ParamsChanged::curve();
        }
        return ch;
    };
    // the label in the COLOR of the curve — it is visible which line the field edits
    // (and which line on the graph to look for with the eyes)
    let key = match bind.sel {
        Some((c, k)) if c == ci && k < bind.curves[ci].keys.len() => Some(k),
        _ => None,
    };
    let label_text: egui::WidgetText = match &mark {
        Some(_) => egui::RichText::new(pin).color(crate::automation::curve_color(ci)).into(),
        None => egui::RichText::new(pin).color(crate::automation::curve_color(ci)).into(),
    };
    let reset = param_label_widget(
        ui,
        label_text,
        pubc,
        &spec.name,
        &label,
        driven_hint.as_deref(),
        mark.as_ref().map(|_| label_size),
    );
    // a DERIVED curve's field shows the RESOLVED value at the cursor (C33; the
    // geomctl pattern): a freshly bound curve has no keys yet — the raw `curve_value`
    // would show a zero that the render does not hold. The resolver rides the door's
    // own document snapshot; a leader not yet resolvable falls back to the keys.
    let derived_shown = bind.link.as_ref().and_then(|door| {
        let src = &bind.curves[ci].source;
        if src.is_keys() {
            return None;
        }
        let me_clip = door.doc.clips.iter().find(|c| c.id == door.me)?;
        let resolver = |inst: &kt_model::ClipEvent, id: kt_model::PubId, at: kt_time::Tick| {
            door.doc.instance_value_at(inst, id, at)
        };
        {
            let canvas = kt_model::links::Canvas {
                size: (door.doc.settings.width as f64, door.doc.settings.height as f64),
                rule: door.doc.settings.conform,
            };
            kt_model::derived_at(&door.doc.clips, me_clip, &bind.curves[ci], door.frame_step, bind.at, canvas, Some(&resolver))
        }
    });
    let c = &mut bind.curves[ci];
    // DISPLAY — already within the spec bounds (R.67): `DragValue`/`Slider` with
    // bounds clamp the incoming value and mark the answer “changed” —
    // a zigzag that left the spec under the cursor placed a key on every
    // frame of playback (“recorder keys” in the owner’s project)
    let shown = if reset {
        spec.default
    } else {
        derived_shown.unwrap_or_else(|| bound_value(c, key, bind.at))
    };
    let mut v = shown.clamp(spec.min.min(spec.max), spec.max.max(spec.min));
    let r = param_edit(ui, spec, &mut v, slider);
    field_probe::note(&spec.name, r.rect);
    // A key — ONLY from a human gesture: drag, keyboard input (focus /
    // confirmation), a click on the slider or a reset; “changed” without a gesture
    // is not an edit
    let edited = (r.changed() && edit_gesture(&r)) || reset;
    if edited {
        bound_apply(c, key, bind.at, v);
    }
    // the row's binding door (the mark, "Driven by…", "Unlink", "Curve…") — beside the
    // field, one door for the action (ui-reach)
    let menu = row_link_menu(ui, bind, &spec.name, r.rect);
    if edited {
        // the edit went to the CURVE — so the command MUST also be SetFxAuto
        return ParamsChanged::curve();
    }
    if menu {
        return ParamsChanged::curve();
    }
    none
}

/// The row's binding door: a small LINK button beside the value. Visible where the person
/// edits (C33), for the binding was invisible — the owner's з6 verdict. The menu carries
/// the row's actions first ("Unlink", "Curve…"), then the model's enumeration; it closes
/// on a click outside, as the effects picker's does (R.54). `true` — the curves changed:
/// the window's command carries them.
fn row_link_menu(ui: &mut egui::Ui, bind: &mut CurveBind<'_>, param: &str, field: egui::Rect) -> bool {
    let Some(door) = bind.link.as_mut() else { return false };
    // the field's rectangle: the live scenarios' and the harness's target (R.27)
    field_probe::note(&format!("row.{param}"), field);
    let driven = bind.curves.iter().find(|c| c.param == param).map(|c| !c.source.is_keys()).unwrap_or(false);
    let mut pick: Option<String> = None;
    let mut unset = false;
    let mut open = false;
    // THE DOOR TAKES NO ROOM OF ITS OWN (rule 3; t3598's lesson: a button on the row
    // widened the column and moved the preview's handles; t786's lesson: the field's right
    // edge is a person's click target): the icon sits in the GAP between the caption and
    // the number, overlapping the field's first pixels only
    let zone = egui::Rect::from_min_max(
        egui::pos2(field.left() - 10.0, field.top()),
        egui::pos2(field.left() + 4.0, field.bottom()),
    );
    let cfg = egui::containers::menu::MenuConfig::new()
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside);
    let mb = egui::containers::menu::MenuButton::new(crate::icons::LINK).config(cfg);
    let (btn, popup) = ui
        .scope_builder(egui::UiBuilder::new().max_rect(zone).layout(egui::Layout::top_down_justified(egui::Align::Min)), |ui| {
            let (btn, popup) = mb.ui(ui, |ui| {
                if let Some(why) = door.refused {
                    let b = ui.add_enabled(false, egui::Button::new(egui::RichText::new(tr(k::fx::DRIVE_BY)).weak()));
                    field_probe::note(&format!("row.drive_by.{param}"), b.rect);
                    ui.label(egui::RichText::new(why.to_string()).weak().small());
                    return;
                }
                if driven {
                    let b = ui.button(tr(k::fx::UNLINK));
                    field_probe::note("row.unlink", b.rect);
                    if b.clicked() {
                        unset = true;
                        ui.close();
                        return;
                    }
                }
                let b = ui.button(tr(k::fx::CURVE_OPEN));
                field_probe::note("row.curve", b.rect);
                if b.clicked() {
                    open = true;
                    ui.close();
                    return;
                }
                ui.separator();
                ui.label(egui::RichText::new(tr(k::fx::DRIVE_BY)).weak().small());
                let sources = (door.sources)();
                crate::automation::sources_menu(ui, door.doc, door.me, &sources, &mut pick);
            });
            // THE DOOR TAKES NO ROOM OF ITS OWN (the delta's own words; t786: the field is a
            // person's click target): the scope's rect sits BEHIND the row's cursor, and egui
            // advances the row's cursor to the child's min_rect — the cursor came back to the
            // door's own edge and every widget drawn after it overlapped the field (the masks'
            // narrow numbers: a click meant for the field pressed the next row's label — t5111).
            // The child's rect reaches the field's right edge, so the cursor lands exactly
            // where the door never stood.
            ui.advance_cursor_after_rect(egui::Rect::from_min_size(
                egui::pos2(field.max.x, field.min.y),
                egui::Vec2::ZERO,
            ));
            (btn, popup)
        })
        .inner;
    field_probe::note(&format!("row.drive_by.{param}"), btn.rect);
    let CurveBind { curves, link, .. } = bind;
    if let Some(path) = pick {
        return set_link(curves, param, path);
    }
    if unset {
        return unset_link(curves, param);
    }
    if open {
        let door = link.as_mut().expect("the menu worked only with a door");
        *door.open = Some(curves.iter().position(|c| c.param == param).unwrap_or(curves.len()));
    }
    if popup.is_none() {
        return false;
    }
    false
}

/// The link is set (or replaced): the curve keeps its keys under the source and its stops,
/// exactly as the curve block's door behaves (one behaviour for paired ways, rule 17).
/// Creating the curve here — the same gesture, one undo step (the window's command).
fn set_link(curves: &mut Vec<kt_model::ParamCurve>, param: &str, path: String) -> bool {
    if let Some(c) = curves.iter_mut().find(|c| c.param == param) {
        if c.source.link_path() == Some(path.as_str()) {
            return false;
        }
        let (expr, stops) = match &c.source {
            kt_model::CurveSource::Link { expr, stops, .. } => (expr.clone(), stops.clone()),
            _ => (None, Vec::new()),
        };
        c.source = kt_model::CurveSource::Link { path, expr, stops };
        true
    } else {
        curves.push(kt_model::ParamCurve {
            param: param.to_string(),
            keys: Vec::new(),
            source: kt_model::CurveSource::Link { path, expr: None, stops: Vec::new() },
        });
        true
    }
}

/// "Unlink": the source returns to plain keys at the resolved values (the block's wording).
fn unset_link(curves: &mut [kt_model::ParamCurve], param: &str) -> bool {
    let Some(c) = curves.iter_mut().find(|c| c.param == param) else { return false };
    if c.source.is_keys() {
        return false;
    }
    c.source = kt_model::CurveSource::Keys;
    true
}

/// A human gesture on a field: a drag, keyboard input (focus / confirmation) or a click on the
/// slider. "Changed" without one is not an edit (R.67 for curves, input-without-work for bases).
fn edit_gesture(r: &egui::Response) -> bool {
    r.dragged() || r.drag_stopped() || r.has_focus() || r.lost_focus() || r.clicked()
}

/// The base of a parameter without a curve: written only on `edit`, and a value the carrier
/// already holds (after its own clamp and cast) is no edit (input-without-work).
fn write_base<P: HasParams + ?Sized>(f: &mut P, spec: &ParamSpec, base: f64, v: f64, edit: bool) -> ParamsChanged {
    if !edit {
        return ParamsChanged::default();
    }
    f.set_param(&spec.name, v);
    if f.get_param(&spec.name) == Some(base) {
        return ParamsChanged::default();
    }
    ParamsChanged::base()
}

/// What the field of a parameter with a live curve SHOWS: the value of the selected
/// key, and if none is selected — the curve value under the cursor. There is no
/// effect base here at all: its invisibility was precisely the “separate default
/// state” (R.38 item 16).
pub fn bound_value(c: &kt_model::ParamCurve, key: Option<usize>, at: kt_time::Tick) -> f64 {
    match key.filter(|k| *k < c.keys.len()) {
        Some(k) => c.keys[k].v,
        None => kt_model::curve_value(&c.keys, at),
    }
}

/// What the field EDITS. Exactly what it shows (R.38 item 15): the selected
/// key or a new key under the cursor.
pub fn bound_apply(c: &mut kt_model::ParamCurve, key: Option<usize>, at: kt_time::Tick, v: f64) {
    match key.filter(|k| *k < c.keys.len()) {
        Some(k) => c.keys[k].v = v,
        // the segment shape is INHERITED: an edit of the field may not change the view of the
        // curve, and for warp speed a smoothed key would be a refusal
        None => kt_model::insert_key(&mut c.keys, at, v, kt_model::SegShape::Linear),
    }
}

/// The grid of ALL numeric parameters of the effect in two pairs “label/value”.
/// `skip` — parameters that have their own control (the key color is drawn with
/// an eyedropper, not with three numbers).
pub fn params_grid<P: HasParams + ?Sized>(
    ui: &mut egui::Ui,
    id: impl std::hash::Hash + std::fmt::Debug,
    f: &mut P,
    skip: &[&str],
    pubc: Option<&PublishCtx>,
) -> bool {
    params_grid_bound(ui, id, f, skip, None, pubc).base
}

/// The same grid, but linked with curves (R.38 items 15-16).
pub fn params_grid_bound<P: HasParams + ?Sized>(
    ui: &mut egui::Ui,
    id: impl std::hash::Hash + std::fmt::Debug,
    f: &mut P,
    skip: &[&str],
    mut bind: Option<&mut CurveBind<'_>>,
    pubc: Option<&PublishCtx>,
) -> ParamsChanged {
    // The spec is COPIED, not borrowed from the owner (R.59): it is borrowed from `self`, and a live
    // borrow would not allow writing into it in the same
    // cycle. The clone is cheap — for built-in rows the name and the label are
    // `Cow::Borrowed`, no allocations arise at all, and the Vec itself is one per
    // window drawing (not per timeline frame — rule 12 is not touched).
    // numbers only: a plugin's choice and flag rows (plugin-api-stage1, stage 3) are drawn by the
    // kind's own combo and checkbox, as the enum fields were
    let specs: Vec<ParamSpec> = f
        .param_specs()
        .iter()
        .filter(|s| !skip.contains(&&*s.name) && s.ty == kt_model::ParamType::Num)
        .cloned()
        .collect();
    if specs.is_empty() {
        return ParamsChanged::default();
    }
    // the form flows into columns by its width (fx-form-width D1): rows are read top to bottom,
    // column after column, and a column never gets narrower than its readable minimum
    let rows = grid_rows(&specs);
    let min_col = form_min_col(ui, f.params_scope(), &specs, &rows);
    let cols = form_cols(ui.available_width(), min_col).min(rows.len());
    if cols <= 1 {
        // one column, but two fields fit side by side: consecutive fields share a row, as the form
        // stood before columns (an X/Y pair stays its own row). One field a row only where two do
        // not fit — the narrow window fx-form-width was about; a taller form there pushed the
        // automation graph out of the window (found-defects 904)
        let packed = pack_rows(&rows);
        let rows = if form_min_col(ui, f.params_scope(), &specs, &packed) <= ui.available_width() { packed } else { rows };
        return grid_part(ui, egui::Id::new(&id), f, &specs, &rows, bind, pubc);
    }
    let mut changed = ParamsChanged::default();
    let col_w = (ui.available_width() - FORM_COL_GAP * (cols - 1) as f32) / cols as f32;
    let n = rows.len();
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = FORM_COL_GAP;
        for c in 0..cols {
            let part = &rows[c * n / cols..(c + 1) * n / cols];
            ui.allocate_ui_with_layout(egui::vec2(col_w, 0.0), egui::Layout::top_down(egui::Align::Min), |ui| {
                ui.set_min_width(col_w);
                changed |= grid_part(ui, egui::Id::new(&id).with(c), f, &specs, part, bind.as_deref_mut(), pubc);
            });
        }
    });
    changed
}

/// Cards in columns (fx-form-width D1): a form of groups lays each group into the column that is
/// shortest so far, measured as drawn, so a wide window shows several groups side by side and a
/// group is never split. `card` draws one; `end` gives the parent the room the columns took.
pub struct CardFlow {
    cols: Vec<egui::Ui>,
    /// The flow's whole width: its columns take it all, the last one's margin included.
    span: egui::Rangef,
    top: f32,
}

impl CardFlow {
    /// A flow over the parent's width; `min_col` is a card's readable minimum.
    pub fn new(ui: &mut egui::Ui, id: impl std::hash::Hash + std::fmt::Debug, min_col: f32) -> Self {
        let avail = ui.available_width();
        let n = form_cols(avail, min_col);
        let col_w = (avail - FORM_COL_GAP * (n - 1) as f32) / n as f32;
        let at = ui.cursor().min;
        let cols = (0..n)
            .map(|c| {
                let x = at.x + c as f32 * (col_w + FORM_COL_GAP);
                let rect = egui::Rect::from_min_size(egui::pos2(x, at.y), egui::vec2(col_w, f32::INFINITY));
                let mut child = ui.new_child(
                    egui::UiBuilder::new()
                        .id_salt((&id, c))
                        .max_rect(rect)
                        .layout(egui::Layout::top_down(egui::Align::Min)),
                );
                child.set_width(col_w);
                child
            })
            .collect();
        Self { cols, span: egui::Rangef::new(at.x, at.x + avail), top: at.y }
    }

    /// Draw one card into the shortest column.
    pub fn card<R>(&mut self, body: impl FnOnce(&mut egui::Ui) -> R) -> R {
        let c = (0..self.cols.len())
            .min_by(|a, b| self.cols[*a].min_rect().bottom().total_cmp(&self.cols[*b].min_rect().bottom()))
            .unwrap_or(0);
        body(&mut self.cols[c])
    }

    /// A collapsible group (`group`) as a card.
    pub fn group<R>(&mut self, id: &str, title: &str, body: impl FnOnce(&mut egui::Ui) -> R) -> Option<R> {
        self.card(|ui| group(ui, id, title, body))
    }

    /// Give the parent the room the columns took.
    pub fn end(self, ui: &mut egui::Ui) {
        let bottom = self.cols.iter().map(|c| c.min_rect().bottom()).fold(self.top, f32::max);
        ui.advance_cursor_after_rect(egui::Rect::from_min_max(
            egui::pos2(self.span.min, self.top),
            egui::pos2(self.span.max, bottom),
        ));
    }
}

/// The most columns a form takes, and the gap between them (fx-form-width D1): past four a row
/// is read across a whole screen.
pub const FORM_MAX_COLS: usize = 4;
pub const FORM_COL_GAP: f32 = 16.0;

/// How many columns of `min_col` fit into `avail` (at least one, at most `FORM_MAX_COLS`).
pub fn form_cols(avail: f32, min_col: f32) -> usize {
    (((avail + FORM_COL_GAP) / (min_col + FORM_COL_GAP)).floor() as usize).clamp(1, FORM_MAX_COLS)
}

/// The width a number field of the shared row is given (`param_value`'s `desired_width`).
const FORM_FIELD_W: f32 = 72.0;

/// The readable minimum of a column of the shared grid: a row holds one field — its label (the
/// longest of the rows shown, measured in the current language) and its number — and an X/Y pair
/// holds two.
fn form_min_col(ui: &egui::Ui, scope: kt_model::ParamScope, specs: &[ParamSpec], rows: &[std::ops::Range<usize>]) -> f32 {
    let font = egui::TextStyle::Body.resolve(ui.style());
    let label = specs
        .iter()
        .map(|s| {
            ui.painter()
                .layout_no_wrap(param_label_scoped(scope, &s.name), font.clone(), egui::Color32::WHITE)
                .size()
                .x
        })
        .fold(0.0f32, f32::max);
    let gap = 8.0;
    let per_row = rows.iter().map(|r| r.len()).max().unwrap_or(1) as f32;
    per_row * (label + gap + FORM_FIELD_W) + (per_row - 1.0) * gap
}

/// Two consecutive single-field rows as one row (an X/Y pair keeps its own row).
fn pack_rows(rows: &[std::ops::Range<usize>]) -> Vec<std::ops::Range<usize>> {
    let mut out: Vec<std::ops::Range<usize>> = Vec::with_capacity(rows.len());
    let mut i = 0;
    while i < rows.len() {
        let r = rows[i].clone();
        match rows.get(i + 1) {
            Some(n) if r.len() == 1 && n.len() == 1 => {
                out.push(r.start..n.end);
                i += 2;
            }
            _ => {
                out.push(r);
                i += 1;
            }
        }
    }
    out
}

/// The shared grid's rows: one field a row (the columns of the flow give the density), but an
/// `<stem>_x`/`<stem>_y` pair is ONE row (`v26.10` T10: "параметры центра X Y … находятся на разных
/// строках"): a point reads as one value.
fn grid_rows(specs: &[ParamSpec]) -> Vec<std::ops::Range<usize>> {
    let mut rows = Vec::new();
    let mut i = 0;
    while i < specs.len() {
        let stem = specs[i].name.strip_suffix("_x");
        let paired = stem.is_some_and(|st| specs.get(i + 1).is_some_and(|n| n.name.strip_suffix("_y") == Some(st)));
        let n = if paired { 2 } else { 1 };
        rows.push(i..i + n);
        i += n;
    }
    rows
}

/// One column of the shared grid: the rows given, each on its grid row.
fn grid_part<P: HasParams + ?Sized>(
    ui: &mut egui::Ui,
    id: egui::Id,
    f: &mut P,
    specs: &[ParamSpec],
    rows: &[std::ops::Range<usize>],
    mut bind: Option<&mut CurveBind<'_>>,
    pubc: Option<&PublishCtx>,
) -> ParamsChanged {
    let mut changed = ParamsChanged::default();
    egui::Grid::new(id).num_columns(4).spacing([8.0, 4.0]).show(ui, |ui| {
        for r in rows {
            for spec in &specs[r.clone()] {
                changed |= param_row_bound(ui, f, spec, bind.as_deref_mut(), pubc);
            }
            ui.end_row();
        }
    });
    changed
}

// ---- single strip of the FX chain (R.33 S2) ---------------------------------
// “the same meaning in two places, and done only halfway in both”:
// events had checkboxes and up/down arrows, morphers had crosses, and
// neither had a mouse, a master checkbox or copy-paste. Now there is one strip
// and it does everything; the event window and both morpher sections call it.

/// What the chain hands over for editing. `bypass` and `auto` are parallel to
/// `fx`.
///
/// Curves exist ON BOTH carriers (R.38 item 13 gave them to the morpher), and `auto`
/// here is NOT an `Option` on purpose: while it was optional, inserting a
/// chain with `None` silently dropped the curves on the floor — a defect that lived
/// unnoticed, because the “quiet branch” looked like care for
/// a carrier without automation. The domains differ, and that is normal: for an
/// event the key lives in the ticks of the MATERIAL (`src_in` = `source_in`),
/// for a morpher — in the time of the BLOCK (`src_in` = 0). Insertion converts keys
/// “input to input” in both directions (`ops::rebase_curves`).
pub struct ChainEdit<'a> {
    pub fx: &'a mut Vec<FxInstance>,
    pub bypass: &'a mut Vec<bool>,
    pub auto: &'a mut Vec<Vec<kt_model::ParamCurve>>,
    pub selected: &'a mut ChainSel,
    /// Preset library (R.48): rows for the picker and the “mailbox” of the
    /// save request — the record itself is written by the window’s owner.
    pub presets: ChainPresets<'a>,
    /// Master switch of the chain (for a morpher — the switch of the event).
    pub master_on: &'a mut bool,
    /// The pinned FIRST slot, which is not an effect (R.35): for a morpher
    /// it is a source substitution. Its own checkbox, a purple label, it is not
    /// rearranged with the mouse and has no cross.
    pub head: Option<HeadSlot<'a>>,
    /// What applies to the chain's output AFTER it (fx-graph v1c, the owner's Q3 "Да, коробками"):
    /// the morpher layers over the event bottom up, then its track's stage. Shown as read-only
    /// boxes; a double click asks their own window (`ChainChanged::open`).
    pub context: Vec<ContextBox>,
    /// Sidechain keys feeding slots of this chain: (slot, the key track's name) — a dashed wire
    /// into the compressor (the track window).
    pub keys: Vec<(usize, String)>,
    /// The lane of each slot (0 picture, 1 sound) for a pair's virtual chain (fx-graph D10): the
    /// lane is the slot's EVENT, not its kind — a video event's slowed is an audio kind on the
    /// picture lane. `None` — lanes by kind (the morpher) or one lane.
    pub lane_of: Option<&'a mut Vec<u8>>,
    /// The second lane's master switch (the pair's audio event); `Some` puts a switch at each lane's
    /// In node instead of the toolbar's one.
    pub master2: Option<&'a mut bool>,
    /// Where every slot takes its inputs (fx-graph-dag): parallel to `fx`, by the slot's address; the
    /// lane's Output is its last slot. A chain that does not branch is `fx_strip::line_links`.
    pub links: &'a mut Vec<kt_model::fx_strip::Links>,
    /// The chain belongs to an event: its nodes offer the Viewer (fx-graph D11). A layer's or a
    /// track's chain has no one event to cut, so no dead item is offered there (rule 9).
    pub viewer: bool,
    /// The chain's precision (hdr-sources-to-sdr D12): the islands' slots carry the "8-bit"
    /// mark in a deep chain (a person who asked for nothing sees nothing — an 8-bit chain's
    /// nodes stay unmarked).
    pub deep: bool,
}

/// One read-only box after a chain (fx-graph v1c).
#[derive(Debug, Clone, PartialEq)]
pub struct ContextBox {
    pub target: ContextTarget,
    /// The layer's or the track's name as the timeline shows it.
    pub label: String,
    /// How many effects it holds.
    pub count: usize,
    /// The sidechain key of a track stage, by the key track's name.
    pub key: Option<String>,
    /// The lane it follows (0 picture, 1 sound; a pair's audio event's boxes are on 1).
    pub lane: u8,
}

/// Whose window a context box opens.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ContextTarget {
    Layer(kt_model::MorphId),
    Track(kt_model::TrackId),
}

/// Pseudo-slot at the start of the strip.
pub struct HeadSlot<'a> {
    pub label: String,
    /// Whether it is enabled (for a morpher — `!patch.src_off`).
    ///
    /// `None` — the head has NO switch and cannot have one: for an event with a
    /// generator the head is its SOURCE (R.59, stage 2), and a source is not switched off —
    /// a disabled one would leave the event with no picture at all. A dead checkbox here
    /// would be a violation of rule 9.
    pub on: Option<&'a mut bool>,
    pub hint: &'a str,
    /// Color of the label: for a morpher purple (the layer color), for a generator
    /// source — the program accent.
    pub color: egui::Color32,
}

/// What is selected in the strip. A separate type, not “head = 0” — otherwise
/// shifting effect indices by one is guaranteed to give an off-by-one error.
/// The link of the strip with the preset library (R.48).
pub struct ChainPresets<'a> {
    /// What to show in the picker (already filtered by the event kind).
    pub rows: &'a [crate::user_store::PresetRow],
    /// The request “save this chain”: the strip puts a block in, and the owner of the window
    /// opens the name dialog and writes the file.
    pub save: &'a mut Option<kt_model::ops::FxChainBlock>,
    /// Request to manage a preset (rename/delete).
    pub action: &'a mut Option<PresetAction>,
}

/// What to do with a user preset.
#[derive(Debug, Clone, PartialEq)]
pub enum PresetAction {
    Rename(String),
    Delete(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ChainSel {
    #[default]
    Head,
    Fx(usize),
    /// The leading “Geometry” node of the event (R.62): in the strip it is a slot, in the
    /// model it is a field of the event, so it has no index among `fx`.
    Lead,
}

impl ChainSel {
    /// Index of the effect slot, if exactly that one is selected.
    pub fn fx(self) -> Option<usize> {
        match self {
            ChainSel::Fx(i) => Some(i),
            ChainSel::Head | ChainSel::Lead => None,
        }
    }
}

#[derive(Default, Debug, Clone, PartialEq)]
pub struct ChainChanged {
    pub fx: bool,
    pub bypass: bool,
    pub auto: bool,
    pub master: bool,
    /// The pinned slot was touched (the checkbox of the morph slot).
    pub head: bool,
    /// Slots were moved, added or removed: which slot each one of the strip was (`None` — new) —
    /// for an owner keeping its own list parallel to the chain (the slot masks, shape-masks).
    pub from: Option<Vec<Option<usize>>>,
    /// The chain branches (or did): its wiring goes with the slots, as one step of its own.
    pub wires: bool,
    /// A gesture the graph refused, in words (rule 16): nothing changed.
    pub refused: Option<String>,
    /// A context box asked for its own window (a double click on it).
    pub open: Option<ContextTarget>,
    /// The second lane's master switch changed (a pair, fx-graph D10).
    pub master2: bool,
    /// The Viewer asked: `Some(Some(i))` — show the picture after strip slot `i`; `Some(None)` —
    /// back to the whole picture (fx-graph D11).
    pub viewer: Option<Option<usize>>,
    /// A source dot of this strip slot was dragged out: the owner arms its pick (second-source-input D4).
    pub pick_source: Option<usize>,
    /// A source box's name was double clicked: select that source on the timeline (and whether it is a sound).
    pub show_source: Option<(kt_model::sources::SourceRef, bool)>,
    /// A sound half's dot was dragged out: the window arms the pick of its sound track.
    pub pick_home: bool,
}

impl ChainChanged {
    pub fn any(&self) -> bool {
        self.fx || self.bypass || self.auto || self.master || self.head || self.wires
    }
}

/// Ceiling of the slot label in characters (R.38 items 7-8, verbatim: “if in the Source
/// crumb you pick a source with a long name, the whole chain flies apart by
/// the length” and “if you toss in many crumbs, the last label runs
/// into the edge”).
///
/// The cause was not the length as such: the strip lives in
/// `horizontal_wrapped`, and it sets `TextWrapMode::Wrap`, so the label wraps
/// INSIDE ITSELF — a file name has no spaces, so it wrapped by letters. The crumb
/// did not move to a new line as a whole: it was shrunk in advance
/// to the remaining width.
pub const SLOT_NAME_CHARS: usize = 22;
/// The grab area of the slot label above and below the drawing (rule 1 of the checklist).
pub const SLOT_GRAB_PAD: f32 = 2.0;

/// The width of the status strip, set by `draw_statusbar` every frame (app.rs): a hint line with
/// words of its own is measured against it (dot-memo-popups D2). The same mechanism as
/// `field_probe` — the frame's owner puts it there, the widgets read it; a widget must not know
/// `KtApp`.
pub(crate) mod status_strip {
    use std::cell::Cell;
    thread_local! {
        static W: Cell<f32> = const { Cell::new(0.0) };
    }
    pub(crate) fn set(width: f32) {
        W.with(|w| w.set(width));
    }
    /// 0 before the first frame of the app: a line measured then is beyond every room, and the
    /// name alone is shown.
    pub(crate) fn width() -> f32 {
        W.with(|w| w.get())
    }
}

/// The room the status line keeps for a hint: the plate of `draw_status_hint` holds 6 points to
/// the strip's right edge and 8 to the text's left (app.rs, where the galley is laid out).
pub(crate) const HINT_PLATE_PAD: f32 = 14.0;

/// True when the widget text was cut with the overflow character. The check is the LAYOUT'S OWN —
/// `Galley::elided` is set where epaint dropped a row — never a count of letters (dot-memo-popups
/// D2): a chip cuts at about ten letters, a head at about twenty, `elided_name` at the width of
/// twenty-two 'M's, and "Chromatic aberration", nineteen, is cut on every chip.
pub fn text_elided(t: &egui::WidgetText) -> bool {
    matches!(t, egui::WidgetText::Galley(g) if g.elided)
}

/// `"<name>: <hint>"` on one line, in the status line's own font, measured against the strip
/// (dot-memo-popups D2): the name comes first, and where the two do not fit the strip's room the
/// control's own hint is left out — the name is never the one left out. Made on the hovered frame
/// only: the caller passes this through `app::hint_when`.
pub fn name_hint_line(ui: &egui::Ui, name: &str, hint: &str) -> String {
    let strip = status_strip::width();
    let room = if strip > 0.0 {
        strip - HINT_PLATE_PAD
    } else {
        ui.ctx().input(|i| i.content_rect().width())
    };
    let line = format!("{name}: {hint}");
    let galley = ui
        .ctx()
        .fonts_mut(|f| f.layout_no_wrap(line.clone(), egui::FontId::proportional(12.0), egui::Color32::WHITE));
    if galley.size().x <= room { line } else { name.to_string() }
}

/// THE one-row rule of every cut text (checklist 7, spec-features' A1 on bin-card-names): at most `width`, one row,
/// the cut marked with "…". `anywhere` cuts mid-word: right for file names and ids, which often have no spaces, where a
/// word-boundary cut would leave a long name as "…" alone or keep a whole word past the card's edge (A2); wrong for
/// words a person reads, an effect slot's "Slowed+Reverb" among them, which are cut at a word.
pub fn one_row(width: f32, anywhere: bool) -> egui::text::TextWrapping {
    egui::text::TextWrapping { max_width: width.max(8.0), max_rows: 1, break_anywhere: anywhere, overflow_character: Some('…') }
}

/// A progress bar's text laid out to the bar's width, one row, cut with an ellipsis: egui lays a bar's text out
/// unwrapped and the bar's clip cut it mid-word (checklist 7, spec-features' advisory on the analysis bar). The
/// colour is the bar's own (egui fills a placeholder colour with its selection text colour).
pub fn bar_text(ui: &egui::Ui, text: &str, width: f32) -> egui::WidgetText {
    let mut job = egui::text::LayoutJob::single_section(
        text.to_string(),
        egui::TextFormat {
            font_id: egui::TextStyle::Button.resolve(ui.style()),
            color: egui::Color32::PLACEHOLDER,
            ..Default::default()
        },
    );
    job.wrap = one_row(width - 2.0 * ui.spacing().item_spacing.x, true);
    egui::WidgetText::Galley(ui.ctx().fonts_mut(|f| f.layout_job(job)))
}

/// A text laid out in ONE row of at most `width`, cut with an ellipsis (found-defects 848): a card's or a tile's caption in
/// a grid never runs into its neighbour's, and never breaks mid-word at the card's clip.
pub fn elide_galley(p: &egui::Painter, text: String, font: egui::FontId, color: egui::Color32, width: f32) -> std::sync::Arc<egui::Galley> {
    let mut job = egui::text::LayoutJob::single_section(text, egui::TextFormat { font_id: font, color, ..Default::default() });
    job.wrap = one_row(width, true);
    p.layout_job(job)
}

/// A name truncated to one line with an ellipsis, not wrapped.
///
/// ONE function for all places where a user name is shown: the slot label,
/// the strip head, the morpher source field. If they diverged, half of the
/// places would start drifting apart again, and that was the claim of items 7-8.
pub fn elided_name(ui: &egui::Ui, name: &str, color: egui::Color32, off: bool) -> egui::WidgetText {
    let mut job = egui::text::LayoutJob::single_section(
        name.to_string(),
        egui::TextFormat {
            font_id: egui::TextStyle::Button.resolve(ui.style()),
            color,
            strikethrough: if off { egui::Stroke::new(1.0, color) } else { egui::Stroke::NONE },
            ..Default::default()
        },
    );
    // the limit is by WIDTH, not “however much fits in the rest of the line”: otherwise
    // the last crumb is again shrunk to the edge instead of moving whole to the next line
    job.wrap = one_row(
        ui.fonts_mut(|f| {
            let fid = egui::TextStyle::Button.resolve(ui.style());
            f.glyph_width(&fid, 'M') * SLOT_NAME_CHARS as f32
        }),
        false,
    );
    // A FINISHED galley, not a job: the widget would lay the job out to the available
    // line width and return a wrap — the very “flying apart”
    egui::WidgetText::Galley(ui.ctx().fonts_mut(|f| f.layout_job(job)))
}

/// Who owns the strip and where to report a right click (R.49, item 363).
/// The strip does not know `KtApp` and must not know it — it is a widget; it accepts
/// the target address from outside and gives the result back outside as well.
pub struct ChainCtx<'a> {
    pub chain: kt_model::ClipId,
    pub picked: &'a mut Option<crate::ctx_menu::PanelTarget>,
    /// The reel the chain's sources are named in (second-source-input); `None` — a chain with no source boxes.
    pub sources: Option<&'a crate::source_ui::ReelSources<'a>>,
    /// A video track's pair graph: its devices' sound halves carry a dot that picks the sound track (their
    /// name the sound track's), second-source-input D11 (a).
    pub sound_home: Option<&'a str>,
}

/// The media picker of the project with search — the same gesture as the effect picker.
/// `media` — (id, path). Returns the choice: `Some(None)` — “keep
/// the source”, `Some(Some(id))` — a concrete media.
pub fn media_picker(
    ui: &mut egui::Ui,
    id: impl std::hash::Hash + std::fmt::Debug,
    media: &[(kt_model::MediaId, String)],
    query: &mut String,
) -> Option<Option<kt_model::MediaId>> {
    let mut picked = None;
    ui.menu_button(tr(k::mrph::CHOOSE), |ui| {
        let resp = ui.add(
            egui::TextEdit::singleline(query)
                .hint_text(tr(k::mrph::SEARCH_MEDIA))
                .desired_width(220.0),
        );
        if ui.memory(|m| m.focused().is_none()) {
            resp.request_focus();
        }
        ui.separator();
        if ui.button(tr(k::mrph::KEEP_SOURCE)).clicked() {
            picked = Some(None);
            ui.close();
        }
        let q = query.to_lowercase();
        let list_h = popup_list_height(ui);
        egui::ScrollArea::vertical().max_height(list_h).min_scrolled_height(list_h).show(ui, |ui| {
            for (mid, path) in media {
                if !q.is_empty() && !path.to_lowercase().contains(&q) {
                    continue;
                }
                let name = std::path::Path::new(path)
                    .file_name()
                    .map(|n| n.to_string_lossy().to_string())
                    .unwrap_or_else(|| path.clone());
                if ui.button(name).clicked() {
                    picked = Some(Some(*mid));
                    ui.close();
                }
            }
        });
    });
    let _ = id;
    picked
}

/// The same popup with search, but over an arbitrary list of “id → label”
/// (R.35 item 2: morpher references to areas and range markers). The labels are
/// ready names, there are no file paths here.
pub fn media_picker_raw(
    ui: &mut egui::Ui,
    id: impl std::hash::Hash + std::fmt::Debug,
    items: &[(u64, String)],
    query: &mut String,
    label: &str,
) -> Option<u64> {
    let mut picked = None;
    ui.menu_button(label, |ui| {
        let resp = ui.add(
            egui::TextEdit::singleline(query)
                .hint_text(tr(k::mrph::SEARCH_MEDIA))
                .desired_width(220.0),
        );
        if ui.memory(|m| m.focused().is_none()) {
            resp.request_focus();
        }
        ui.separator();
        let q = query.to_lowercase();
        let list_h = popup_list_height(ui);
        egui::ScrollArea::vertical().max_height(list_h).min_scrolled_height(list_h).show(ui, |ui| {
            for (i, name) in items {
                if !q.is_empty() && !name.to_lowercase().contains(&q) {
                    continue;
                }
                if ui.button(name).clicked() {
                    picked = Some(*i);
                    query.clear();
                    ui.close();
                }
            }
        });
    });
    let _ = id;
    picked
}

/// A scrollbar the program draws itself (the timeline's rows), painted as egui paints a `ScrollArea`'s, from the
/// same style: the width (thin at rest and full under the pointer when the style floats), the colours and the
/// opacities, the rounding. `bar` is the full-width bar's rectangle (its right edge is the bar's), `handle` the
/// handle's span along it; `near` is the pointer over what scrolls (kkt-26.11.29 F12: "у таймлайна
/// вертикальный скролл не выглядит так же как скролл у медиа бина... это что-то кастомное??").
/// Returns the handle's painted rectangle.
pub fn paint_scrollbar(ui: &egui::Ui, id: egui::Id, bar: egui::Rect, handle: egui::Rangef, resp: &egui::Response, near: bool) -> egui::Rect {
    let style = ui.spacing().scroll;
    let on_bar = resp.hovered() || resp.dragged();
    let width = if style.floating {
        let t = ui.ctx().animate_bool_responsive(id.with("bar_hover"), on_bar);
        egui::lerp(style.floating_width..=style.bar_width, t)
    } else {
        style.bar_width
    };
    let bar = egui::Rect::from_min_max(egui::pos2(bar.right() - width, bar.top()), bar.max);
    let handle = egui::Rect::from_x_y_ranges(bar.x_range(), handle);
    let over_handle = resp.hovered() && ui.input(|i| i.pointer.latest_pos().is_some_and(|p| handle.contains(p)));
    let visuals = ui.visuals();
    let w = if resp.is_pointer_button_down_on() {
        &visuals.widgets.active
    } else if over_handle {
        &visuals.widgets.hovered
    } else {
        &visuals.widgets.inactive
    };
    let (handle_opacity, background_opacity) = if style.floating {
        let near_t = ui.ctx().animate_bool_responsive(id.with("near"), near);
        if on_bar {
            (style.interact_handle_opacity, style.interact_background_opacity)
        } else {
            (
                egui::lerp(style.dormant_handle_opacity..=style.active_handle_opacity, near_t),
                if near { style.active_background_opacity } else { style.dormant_background_opacity },
            )
        }
    } else {
        (1.0, 1.0)
    };
    let color = if style.foreground_color { w.fg_stroke.color } else { w.bg_fill };
    let painter = ui.painter();
    painter.rect_filled(bar, w.corner_radius, visuals.extreme_bg_color.gamma_multiply(background_opacity));
    painter.rect_filled(handle, w.corner_radius, color.gamma_multiply(handle_opacity));
    handle
}

/// A multi-line field of one purpose (a marker's note, a title's text): Ctrl+Enter makes a new line and Enter applies
/// (UI checklist item 37; the owner, kkt-26.12.05 line 42: "нажатие enter приводило к применению заметки. ну да а
/// ctrl+enter новая строка"). Build the field through this, then ask `enter_applies` after adding it.
pub fn one_purpose(te: egui::TextEdit<'_>) -> egui::TextEdit<'_> {
    te.return_key(egui::KeyboardShortcut::new(egui::Modifiers::COMMAND, egui::Key::Enter))
}

/// Enter (no modifier) pressed in a `one_purpose` field this frame: the field's text is to be applied.
pub fn enter_applies(ui: &egui::Ui, r: &egui::Response) -> bool {
    // the modifiers the key went down with (a chord is what was held then, t1672), not the frame's end state
    (r.has_focus() || r.lost_focus())
        && ui.input(|i| {
            i.events.iter().any(|e| matches!(e, egui::Event::Key { key: egui::Key::Enter, pressed: true, modifiers, .. } if modifiers.is_none()))
        })
}
