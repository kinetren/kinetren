//! Roles on the interface (auto-ducking-by-role 3.1a): the display name of a role and its
//! colour. The role's IDENTITY is its name in the model (the rules list names); the display
//! name translates the BUILT-INS (the person reads his language) and shows a custom role by
//! its own name — the name the person gave it is part of his data, like a marker's.

use crate::i18n::{k, tr};
use eframe::egui;

/// The display name of a role: a built-in comes from the catalog, a person's own role is shown
/// as the name he gave it.
pub(crate) fn display(name: &str) -> String {
    match name {
        kt_model::ROLE_DIALOGUE => tr(k::roles::NAME_DIALOGUE).to_string(),
        kt_model::ROLE_MUSIC => tr(k::roles::NAME_MUSIC).to_string(),
        kt_model::ROLE_EFFECTS => tr(k::roles::NAME_EFFECTS).to_string(),
        kt_model::ROLE_AMBIENCE => tr(k::roles::NAME_AMBIENCE).to_string(),
        kt_model::ROLE_TITLE => tr(k::roles::NAME_TITLE).to_string(),
        other => other.to_string(),
    }
}

/// The colour the strip, the chips and the picker's dots draw (D9.5): a fixed palette for the
/// built-ins; a custom role draws its `RoleDef::color` ("RRGGBB"), an unknown name falls to the
/// neutral grey.
pub(crate) fn color<'a>(doc: impl Into<Option<&'a kt_model::Project>>, name: &str) -> egui::Color32 {
    match name {
        kt_model::ROLE_DIALOGUE => return egui::Color32::from_rgb(96, 156, 255),
        kt_model::ROLE_MUSIC => return egui::Color32::from_rgb(108, 226, 139),
        kt_model::ROLE_EFFECTS => return egui::Color32::from_rgb(170, 130, 255),
        kt_model::ROLE_AMBIENCE => return egui::Color32::from_rgb(255, 170, 80),
        kt_model::ROLE_TITLE => return egui::Color32::from_rgb(255, 220, 100),
        _ => {}
    }
    if let Some(doc) = doc.into()
        && let Some(hex) = doc.roles.iter().find(|r| r.name == name).map(|r| r.color.as_str())
    {
        let h = hex.trim_start_matches('#');
        if h.len() == 6
            && let Ok(r) = u8::from_str_radix(&h[0..2], 16)
            && let Ok(g) = u8::from_str_radix(&h[2..4], 16)
            && let Ok(b) = u8::from_str_radix(&h[4..6], 16)
        {
            return egui::Color32::from_rgb(r, g, b);
        }
    }
    egui::Color32::from_gray(150)
}

/// The roles a picker offers: the built-ins first, then the person's palette, in its order.
pub(crate) fn offered(doc: &kt_model::Project) -> Vec<String> {
    let mut out: Vec<String> = kt_model::BUILTIN_ROLES.iter().map(|s| s.to_string()).collect();
    for r in &doc.roles {
        if !out.contains(&r.name) {
            out.push(r.name.clone());
        }
    }
    out
}
