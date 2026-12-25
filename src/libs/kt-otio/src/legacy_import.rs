//! Import of projects of OLD versions of the envelope (R.67, owner’s decision).
//!
//! “Make an item in the File menu for importing old versions, and fix in the import itself
//! so that the reader can read it normally. And to the other agents, fix it so that
//! they themselves automatically make edits into the import of old versions; gradually
//! these edits will be removed as old versions are dropped.”
//!
//! Therefore the reader (`timeline_to_project`) does NOT learn the old forms. A file
//! that it rejects goes here: JSON preprocessing by the `FIXUPS` table,
//! then a normal read. Each fix carries the VERSION it was made for
//! (it applies to files of that version and older), and a notice — the person sees
//! exactly what was rewritten. Dropping support for a version deletes its fixes
//! together with the tests — the table is itself the list of “versions with fixes”.

use crate::Error;
use crate::convert::Notice;
use serde_json::Value;

/// One fix: the envelope version it was made for, its name (in the notice) and
/// a body — returns the number of corrected places.
pub struct Fixup {
    pub version: u32,
    pub name: &'static str,
    pub apply: fn(&mut Value) -> usize,
}

/// The table of fixes. Order — by version, oldest first, applied in that order: a v5 file gets
/// the fixes of v5 and everything filed for newer forms, which it too could not have known.
pub const FIXUPS: &[Fixup] = &[
    Fixup {
        version: crate::meta::KT_META_V5,
        name: "morpher targets: null → below (v5)",
        apply: v5_null_morph_targets,
    },
    Fixup {
        version: crate::meta::KT_META_V6,
        name: "morpher patch: pan → geometry node (v6)",
        apply: v6_pan_in_morph_patch,
    },
];

/// The document’s morpher lists: `morphers` and the `layers` before their merge —
/// in turn, with one closure each.
fn for_each_morph_list(doc: &mut Value, mut f: impl FnMut(&mut Vec<Value>)) {
    let Some(kt) = doc.get_mut("metadata").and_then(|m| m.get_mut("kt")) else { return };
    let Some(obj) = kt.as_object_mut() else { return };
    for key in ["morphers", "layers"] {
        if let Some(arr) = obj.get_mut(key).and_then(Value::as_array_mut) {
            f(arr);
        }
    }
}

/// v5 (R.38): morpher targets were `Option`, and “everything below the row” was written
/// as `null`. Since R.50 the targets are an enum without a “nothing” variant, and `null`
/// breaks the untagged reader on `MorphTargets`. The enum’s default is exactly
/// “below”, so the key is simply removed.
fn v5_null_morph_targets(doc: &mut Value) -> usize {
    let mut n = 0;
    for_each_morph_list(doc, |arr| {
        for m in arr.iter_mut() {
            if let Some(obj) = m.as_object_mut()
                && obj.get("targets").is_some_and(Value::is_null)
            {
                obj.remove("targets");
                n += 1;
            }
        }
    });
    n
}

/// The abolished effect `kt:pan` (R.62) inside a morpher PATCH. For a clip the reader
/// converts it (`migrate_pan_effect`, the effect is recognized by its name
/// `kt:pan`), but in a patch the effect lies bare as an `FxInstance` with `kind: pan` —
/// there is no such variant any more, and the untagged reader of the patch failed completely.
/// The conversion is the same as for a clip: a “Geometry” node on the same slot, the curves
/// `pan_*` → `pos_*`.
fn v6_pan_in_morph_patch(doc: &mut Value) -> usize {
    let mut n = 0;
    for_each_morph_list(doc, |arr| {
        for m in arr.iter_mut() {
            let Some(patch) = m.get_mut("patch").and_then(Value::as_object_mut) else { continue };
            let Some(fx) = patch.get("video_fx").and_then(Value::as_array).cloned() else { continue };
            let mut auto: Vec<Value> = patch
                .get("video_auto")
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default();
            auto.resize(fx.len(), Value::Array(Vec::new()));
            let mut new_fx = fx.clone();
            let mut touched = false;
            for (i, f) in fx.iter().enumerate() {
                if f.get("kind").and_then(Value::as_str) != Some("pan") {
                    continue;
                }
                let mut kt = f.clone();
                kt["auto"] = auto[i].clone();
                let mut meta = serde_json::Map::new();
                meta.insert(crate::meta::KT_NS.to_string(), kt);
                if let Some((inst, curves)) = crate::convert::migrate_pan_effect(&meta)
                    && let Ok(v) = serde_json::to_value(&inst)
                    && let Ok(c) = serde_json::to_value(&curves)
                {
                    new_fx[i] = v;
                    auto[i] = c;
                    touched = true;
                    n += 1;
                }
            }
            if touched {
                patch.insert("video_fx".into(), Value::Array(new_fx));
                patch.insert("video_auto".into(), Value::Array(auto));
            }
        }
    });
    n
}

/// The envelope version of the document (None — not our file).
fn doc_version(doc: &Value) -> Option<u32> {
    doc.get("metadata")?.get("kt")?.get("v")?.as_u64().map(|v| v as u32)
}

/// Import of a file of an old version: fixes → normal read. Returns the
/// project and the notices (first — what was fixed, then the usual read
/// notices). A file of the current version passes too (there are no fixes for it) —
/// the door does not refuse a person who chose the wrong item.
pub fn import_older(
    text: &str,
    base_dir: Option<&std::path::Path>,
) -> Result<crate::convert::ProjectBundle, Error> {
    let mut doc: Value = serde_json::from_str(text)?;
    let file_v = doc_version(&doc).ok_or(Error::NotOtio)?;
    let mut fixed: Vec<Notice> = Vec::new();
    for f in FIXUPS {
        if file_v <= f.version {
            let n = (f.apply)(&mut doc);
            if n > 0 {
                fixed.push(format!("import fixup: {} ×{n}", f.name));
            }
        }
    }
    let patched = serde_json::to_string(&doc)?;
    let tl = crate::io::parse_document(&patched)?;
    let mut b = crate::convert::timeline_to_project(&tl, base_dir)?;
    fixed.append(&mut b.notices);
    b.notices = fixed;
    Ok(b)
}

// ---- project files (.kt) of an older form ----------------------------------------------------------

/// One fix of a `.kt` project's JSON: its name (in the notice) and what it does; returns how many places it
/// rewrote. The plain reader refuses such a file (`ProjectFileError::OldForm`); this door turns it into the
/// current form and reads it.
pub struct KtFix {
    pub name: &'static str,
    pub apply: fn(&mut Value) -> usize,
}

/// The fixes of project files, oldest first.
pub const KT_FIXES: &[KtFix] = &[
    KtFix { name: "Datamosh `vectors_from` → the slot's source (second-source-input)", apply: kt_mosh_vectors_from },
    KtFix { name: "the compressor's `key` → the slot's source (second-source-input)", apply: kt_compressor_key },
    KtFix { name: "a reactive generator's `track` → what it hears (second-source-input)", apply: kt_generator_track },
    KtFix { name: "the loudness-match marks → the computed parts of the levels", apply: kt_match_marks },
    KtFix { name: "the program stage's total → the computed gain and the person's trim", apply: kt_stage_trim },
];

/// The loudness-match marks (formats 15–19): each mark becomes the target's computed part
/// (`gain_db − gain_before`) with the gain back at `gain_before` — the person's earlier level is his
/// part again and nothing heard changes — and a file with any mark is imported with auto-level on
/// (program-loudness-levels D16): its matched levels were asked for explicitly and must stay heard.
/// The import runs no job: the other events wait in the count until "Level again".
fn kt_match_marks(doc: &mut Value) -> usize {
    let Some(project) = doc.get_mut("project").and_then(Value::as_object_mut) else { return 0 };
    let Some(Value::Array(marks)) = project.remove("matched") else { return 0 };
    let mut levels: Vec<Value> = project
        .get_mut("levels")
        .and_then(Value::as_array_mut)
        .map(|a| std::mem::take(a))
        .unwrap_or_default();
    let mut n = 0usize;
    for m in marks.iter().filter_map(Value::as_object) {
        let Some(target) = m.get("target").cloned() else { continue };
        let Some(before) = m.get("gain_before").and_then(Value::as_f64) else { continue };
        let measured = m.get("measured_lufs").and_then(Value::as_f64).unwrap_or(0.0);
        let aim = m.get("target_lufs").and_then(Value::as_f64).unwrap_or(0.0);
        let sound = m.get("sound").and_then(Value::as_u64).unwrap_or(0);
        // the target's gain goes back to what the person had; the match's total becomes the computed part
        let (container, key) = match target.get("clip").and_then(Value::as_u64) {
            Some(id) => ("clips", Some(id)),
            None => ("tracks", target.get("track").and_then(Value::as_u64)),
        };
        let Some(key) = key else { continue };
        let Some(Value::Array(xs)) = project.get_mut(container) else { continue };
        let total = xs.iter().find_map(|x| {
            let o = x.as_object()?;
            (o.get("id").and_then(Value::as_u64) == Some(key))
                .then(|| o.get("gain_db").and_then(Value::as_f64))
                .flatten()
        });
        let Some(total) = total else { continue };
        for x in xs.iter_mut().filter_map(Value::as_object_mut) {
            if x.get("id").and_then(Value::as_u64) == Some(key)
                && let Some(slot) = x.get_mut("gain_db")
            {
                *slot = serde_json::json!(before);
            }
        }
        levels.push(serde_json::json!({
            "target": target,
            "computed": { "db": total - before, "measured_lufs": measured, "aim_lufs": aim, "sound": sound, "held": false },
        }));
        n += 1;
    }
    if n > 0 {
        project.insert("auto_level".into(), Value::Bool(true));
        project.insert("levels".into(), Value::Array(levels));
    }
    n
}

/// The program stage's total gain (formats 15–19): it becomes the computed part and the person's
/// trim (`gain_db − measured.gain_db`, or all of it when nothing was measured) — the stage plays the
/// same gain it played (program-loudness-levels D16).
fn kt_stage_trim(doc: &mut Value) -> usize {
    let Some(program) = doc
        .get_mut("project")
        .and_then(|p| p.get_mut("program"))
        .and_then(Value::as_object_mut)
    else {
        return 0;
    };
    let Some(total) = program.remove("gain_db").and_then(|v| v.as_f64()) else { return 0 };
    let trim = program
        .get("measured")
        .and_then(Value::as_object)
        .and_then(|m| m.get("gain_db"))
        .and_then(Value::as_f64)
        .map(|g| total - g)
        .unwrap_or(total);
    program.insert("trim_db".into(), serde_json::json!(trim));
    1
}

/// The reactive generator kinds, whose `track` row (1-based) became the event's `gen_source`.
pub const REACTIVE_KINDS: &[&str] = &["waveform", "spectrum", "levelrings"];

/// A reactive generator's `track` row: track n (1-based) → it hears the audio track number n − 1.
fn kt_generator_track(doc: &mut Value) -> usize {
    let mut n = 0;
    for_each_event(doc, |c| {
        let Some(g) = c.get_mut("gen").and_then(Value::as_object_mut) else { return };
        if !g.get("kind").and_then(Value::as_str).is_some_and(|k| REACTIVE_KINDS.contains(&k)) {
            return;
        }
        let Some(t) = g.remove("track") else { return };
        n += 1;
        let number = (t.as_f64().unwrap_or(1.0).round().max(1.0) as u64) - 1;
        c.as_object_mut()
            .expect("an event is an object")
            .insert("gen_source".into(), serde_json::json!({ "of": { "place": { "number": number } } }));
    });
    n
}

/// Who owns a chain: the fixes differ by it (a key sounds only on a track; a stream device is no track's).
#[derive(Clone, Copy, PartialEq, Eq)]
enum Owner {
    Event,
    Track,
    Patch,
}

/// Every effect chain of the document and of its reels, with its wiring's key: an event's and a track's
/// (`fx`, `fx_in`), a morpher patch's two (`video_fx`/`video_in`, `audio_fx`/`audio_in`).
fn for_each_chain(doc: &mut Value, mut f: impl FnMut(&mut serde_json::Map<String, Value>, &str, &str, Owner)) {
    let Some(project) = doc.get_mut("project") else { return };
    let reel = |r: &mut Value, f: &mut dyn FnMut(&mut serde_json::Map<String, Value>, &str, &str, Owner)| {
        for (list, owner) in [("clips", Owner::Event), ("tracks", Owner::Track)] {
            if let Some(Value::Array(xs)) = r.get_mut(list) {
                for x in xs.iter_mut().filter_map(Value::as_object_mut) {
                    f(x, "fx", "fx_in", owner);
                }
            }
        }
        if let Some(Value::Array(ms)) = r.get_mut("morphers") {
            for m in ms.iter_mut() {
                if let Some(patch) = m.get_mut("patch").and_then(Value::as_object_mut) {
                    f(patch, "video_fx", "video_in", Owner::Patch);
                    f(patch, "audio_fx", "audio_in", Owner::Patch);
                }
            }
        }
    };
    reel(project, &mut f);
    if let Some(Value::Array(seqs)) = project.get_mut("sequences") {
        for s in seqs.iter_mut() {
            reel(s, &mut f);
        }
    }
}

/// Every event of the document and of its reels.
fn for_each_event(doc: &mut Value, mut f: impl FnMut(&mut Value)) {
    let Some(project) = doc.get_mut("project") else { return };
    if let Some(Value::Array(cs)) = project.get_mut("clips") {
        for c in cs.iter_mut() {
            f(c);
        }
    }
    if let Some(Value::Array(seqs)) = project.get_mut("sequences") {
        for s in seqs.iter_mut() {
            if let Some(Value::Array(cs)) = s.get_mut("clips") {
                for c in cs.iter_mut() {
                    f(c);
                }
            }
        }
    }
}

/// Take `row` out of every slot of `kind` in a chain: (slot, the value it held).
fn take_row(chain: &mut serde_json::Map<String, Value>, fx: &str, kind: &str, row: &str) -> Vec<(usize, Value)> {
    let Some(Value::Array(slots)) = chain.get_mut(fx) else { return Vec::new() };
    slots
        .iter_mut()
        .enumerate()
        .filter_map(|(i, slot)| {
            let o = slot.as_object_mut()?;
            if o.get("kind").and_then(Value::as_str) != Some(kind) {
                return None;
            }
            o.remove(row).map(|v| (i, v))
        })
        .collect()
}

/// Put `source` on slot `i` of a chain's wiring (the plain reader canonicalizes it).
fn set_source(chain: &mut serde_json::Map<String, Value>, wiring: &str, i: usize, source: Value) {
    let Value::Array(w) = chain.entry(wiring).or_insert_with(|| Value::Array(Vec::new())) else { return };
    while w.len() <= i {
        w.push(Value::Object(Default::default()));
    }
    if let Some(slot) = w[i].as_object_mut() {
        slot.insert("source".into(), source);
    }
}

/// The compressor's `key` row (a track id, R.65): on a track it becomes the slot's source, that track; on an
/// event or a morpher patch — where a key never sounded (the sidechain lives only in a track's chain) — it is
/// dropped.
fn kt_compressor_key(doc: &mut Value) -> usize {
    let mut n = 0;
    for_each_chain(doc, |chain, fx, wiring, owner| {
        for (i, k) in take_row(chain, fx, "compressor", "key") {
            n += 1;
            if owner == Owner::Track {
                set_source(chain, wiring, i, serde_json::json!({ "of": { "track": k } }));
            }
        }
    });
    n
}

/// `vectors_from` of a Datamosh slot: `own` — no source; `track_above` / `track_below` — the row above or below
/// the event, as a place source on the slot's wiring (an event's or a morpher patch's: a patch's reads from its
/// target's row). The sound half (`datamosh_sound`) carried the same value, the pair writing one set into both
/// halves: its row is dropped, its device's source being the picture half's. A track holds no stream device.
fn kt_mosh_vectors_from(doc: &mut Value) -> usize {
    let mut n = 0;
    for_each_chain(doc, |chain, fx, wiring, owner| {
        n += take_row(chain, fx, "datamosh_sound", "vectors_from").len();
        for (i, v) in take_row(chain, fx, "datamosh", "vectors_from") {
            n += 1;
            let place = match v.as_str() {
                Some("track_above") => "above",
                Some("track_below") => "below",
                _ => continue,
            };
            if owner != Owner::Track {
                set_source(chain, wiring, i, serde_json::json!({ "of": { "place": { place: 1 } } }));
            }
        }
    });
    n
}

/// Import of a project file of an older form: the fixes, then the plain reader. Media paths absolute.
pub fn import_older_project(text: &str, base_dir: Option<&std::path::Path>) -> Result<crate::convert::ProjectBundle, Error> {
    let mut doc: Value = serde_json::from_str(text)?;
    let mut notices: Vec<Notice> = Vec::new();
    for f in KT_FIXES {
        let n = (f.apply)(&mut doc);
        if n > 0 {
            notices.push(format!("import fixup: {} ×{n}", f.name));
        }
    }
    let file = kt_model::project_file::from_text(&doc.to_string()).map_err(|e| Error::KtMetaBroken(e.to_string()))?;
    let retained = match file.otio {
        Some(v) => crate::Retained::from_json(&v)?,
        None => crate::Retained::default(),
    };
    let mut project = file.project;
    crate::resolve_project_media(&mut project, base_dir);
    Ok(crate::convert::ProjectBundle { project, retained, notices })
}
