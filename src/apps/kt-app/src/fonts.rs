//! The system's fonts, asked off the UI thread (ui-disk-calls, found-defects 911): the first answer about a
//! family reads its file, the first list reads every font folder. Until it answers a window says
//! nothing of it and draws what does not need it; the answer brings a frame.

use std::collections::HashSet;
use std::sync::Mutex;

/// Asked and on their way: a family and its weight; the empty family is the list.
static ASKED: Mutex<Option<HashSet<(String, bool)>>> = Mutex::new(None);

fn ask(family: &str, bold: bool) {
    let key = (family.to_string(), bold);
    if !ASKED.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_default().insert(key.clone()) {
        return;
    }
    let asked = key.clone();
    let started = std::thread::Builder::new().name("fonts".into()).spawn(move || {
            // rest-is-said D1: it works for its life
            let _me = kt_time::rest::Actor::new("fonts");
            // deadline-thread-priority D6: no deadline, so it loses to the render under contention
            let _ = kt_time::prio::ask(kt_time::prio::Want::Background);
        if key.0.is_empty() {
            let _ = kt_text::system_families();
        } else {
            let _ = kt_text::resolve_family(&key.0, key.1);
        }
        crate::wake::now();
    });
    // no thread to be had now: asked again by the next frame that needs it
    if started.is_err()
        && let Some(a) = ASKED.lock().unwrap_or_else(|e| e.into_inner()).as_mut()
    {
        a.remove(&asked);
    }
}

/// What is drawn with the family on this machine; `None` — the disk has not answered yet.
pub fn resolved(family: &str, bold: bool) -> Option<kt_text::FontResolve> {
    if cfg!(test) {
        return Some(kt_text::resolve_family(family, bold));
    }
    let known = kt_text::peek_family(family, bold);
    if known.is_none() {
        ask(family, bold);
    }
    known
}

/// The system's families; `None` — the disk has not answered yet.
pub fn families() -> Option<&'static [String]> {
    if cfg!(test) || kt_text::families_ready() {
        return Some(kt_text::system_families());
    }
    ask("", false);
    None
}

/// Whether a title of this kind can be laid out without the disk.
pub fn ready(kind: &kt_model::GeneratorKind) -> bool {
    match kind {
        kt_model::GeneratorKind::Text { family, bold, .. } => resolved(family, *bold).is_some(),
        _ => true,
    }
}
