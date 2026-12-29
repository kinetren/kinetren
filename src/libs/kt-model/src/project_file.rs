//! FILE OF THE PROJECT — its own format (R.70).
//!
//! Decision of the owner (02.10.2026): “we are moving away from the otio format, keeping
//! otio only for export, and making breaking changes so that our format becomes a
//! hundred times better” and “I am against binary blobs — our file must be
//! indexable in git”.
//!
//! Reason. JSON of OpenTimelineIO has no OBJECT IDENTITY: there is no way to say “this is the
//! same reel as above”; only nested content is expressed, so the body of a reel was written
//! again into each of its instances. The owner's three reels gave 15 220 clips and 115 MB, which
//! autosave wrote regularly.
//! Measured against the serialization of the model: 17× on a flat project,
//! 501× and 929× on nested scenes.
//!
//! What is here:
//!
//! * the file is a serialization of the MODEL. “Each entity once” is a property of the model
//!   itself (`Project.sequences` holds the body of a reel, an instance refers by address),
//!   and the format simply does not spoil it;
//! * text, LINE-BASED and deterministic: editing one event changes a few lines,
//!   and one model gives the same bytes. Compact JSON was rejected —
//!   a single line for the whole file has no useful diff; binary and compressed formats are forbidden
//!   by the owner;
//! * the root carries its own marker (`kinetren`; before 2026-10-21 — `kinotrain`, which the import
//!   repairs) and a VERSION; the kind of file is determined by its content, not by its extension.
//!   A version newer than the current one is an honest refusal with its number; a partial read is
//!   forbidden (“it opened, and part of the edit is missing” is the worst of the three outcomes,
//!   F-RES-003). Breaking changes are allowed; there is no compatibility cascade with a foreign schema here;
//! * the foreign passthrough of an imported exchange file travels as a separate field
//!   (`otio`) as an opaque JSON. Its ORDER IS NOT TOUCHED: the order of foreign
//!   keys is part of the promise to the exchange file (export returns them byte for byte,
//!   t154), and determinism is provided by the insertion-ordered `Map` itself
//!   (`kt-otio` enables `serde_json/preserve_order`; cargo features are unified across the
//!   workspace). The only source of non-determinism is the `HashMap` fields of
//!   `Retained`, and they are sorted by key by whoever builds this JSON
//!   (`Retained::to_json`), not by this module.
//!
//! What is NOT here: writing to disk. The only home of atomic writing is `kt-otio`
//! (`write_atomic`, R.49: “there is no second writer of the project file in the tree”),
//! and the revision guard of the application (`write_project_guarded`) calls it with the text
//! from here. This module is responsible for the TEXT.

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::project::{FxInstance, Project, ProjectError};

/// Marker key at the root of the file. By it the file is recognised as ours;
/// its value is the format version.
pub const MARKER: &str = "kinetren";

/// The marker of files written before the program was renamed to Kinetren
/// (2026-10-21). The reader does NOT accept it (owner's rule, R.67: old forms
/// are repaired in the import, never taught to the reader); the import door
/// renames the key — `from_former_text`.
pub const FORMER_MARKER: &str = "kinotrain";

/// Version of ITS OWN format. Not to be confused with `project::FORMAT_VERSION` — that is the
/// version of the legacy C++ format (`.ktproj`, key `format_version`), which is read
/// only by the import.
pub const PROJECT_FILE_VERSION: u32 = 1;

/// The version a file is written with WHEN it has masks (shape-masks). The version is set BY
/// CONTENT: a project without masks stays format 1 byte for byte, and a build that reads only
/// format 1 refuses a file with masks ("written by a newer Kinetren") instead of opening it with
/// the masks silently gone.
pub const PROJECT_FILE_VERSION_MASKS: u32 = 2;

/// The version a file is written with WHEN an effect slot lets the echo before a pitch ring on
/// (pitch-tail-choice D6). An older build ignores a slot row its passport does not name: it would
/// open the project and silently cut the echo the person chose to ring — so it refuses instead.
pub const PROJECT_FILE_VERSION_ECHO: u32 = 3;

/// The version a file is written with WHEN a simulated device's sound rows are set (sim-audio-pairs:
/// the VHS deck's audio output, the stream's audio bitrate, the camera's microphone). An older build
/// knows the video kind but not these rows: it would open the project and drop the device's sound
/// settings on its next save — so it refuses instead.
pub const PROJECT_FILE_VERSION_SOUND: u32 = 4;

/// The version a file is written with WHEN a marker carries a note (marker-notes, `v26.10` U8). An
/// older build reads a marker without the field and would drop the note on its next save — so it
/// refuses instead.
pub const PROJECT_FILE_VERSION_NOTES: u32 = 5;

/// The version a file is written with WHEN a video track names its sound track (track-device-sound).
/// An older build reads the track without the field and would drop the link on its next save,
/// leaving its devices' sound halves unmirrored — so it refuses instead.
pub const PROJECT_FILE_VERSION_TRACK_SOUND: u32 = 6;

/// The version a file is written with WHEN a title runs a value — a timecode, a stopwatch, a countdown
/// (text-counter-source). An older build reads the title without its source and would show and save
/// the typed text instead — so it is told the version and refuses.
pub const PROJECT_FILE_VERSION_TEXT_SOURCE: u32 = 7;

/// The version a file is written with WHEN a chain branches or holds a Merge (fx-graph-dag D7). An
/// older build would read the slots as a line and run the arms one after another, then save them so
/// — so it is told the version and refuses.
pub const PROJECT_FILE_VERSION_FX_GRAPH: u32 = 8;

/// The version a file is written with WHEN the project names a loudness target or has a program stage
/// (loudness-norms). An older build would drop the stage on its next save and change the mix — so it
/// is told the version and refuses.
pub const PROJECT_FILE_VERSION_LOUDNESS: u32 = 9;

/// The version a file is written with WHEN a greenscreen uses the rows of the new key model
/// (chroma-key-upgrade). An older build would drop them on its next save and key another matte — so it is
/// told the version and refuses.
pub const PROJECT_FILE_VERSION_KEY: u32 = 10;

/// The version a file is written with WHEN a composition has markers or named areas of its own (found-defects 986). An
/// older build would drop them, or before them read them as the project's — so it is told the version and refuses.
pub const PROJECT_FILE_VERSION_REEL_MARKS: u32 = 11;

/// The version a file is written with WHEN a marker is of a kind other than the person's own (marker-kinds). An older
/// build would read the program's markers as his and mix them, the very thing the kinds are for — so it refuses.
pub const PROJECT_FILE_VERSION_MARKER_KINDS: u32 = 12;

/// A slot reads a source (second-source-input): another event, a track, an instance or a place.
pub const PROJECT_FILE_VERSION_SOURCES: u32 = 13;

/// The version a file is written with WHEN a mask is a magic wand (magic-wand-mask D6): an older build does not know
/// the shape and would refuse the whole file at its first mask list, so it refuses it by the version, naming it.
pub const PROJECT_FILE_VERSION_WAND: u32 = 14;

/// Loudness-match marks on events and tracks (program-loudness-levels D7).
pub const PROJECT_FILE_VERSION_MATCH_MARKS: u32 = 15;

/// A multicam composition or a reserved angle/sound choice (multicam-convenience D6).
/// An older build reads the reel without the composition and would drop the angles
/// on its next save — so it is told the version and refuses.
pub const PROJECT_FILE_VERSION_MULTICAM: u32 = 21;

/// Roles on things, the person's own role palette and auto-ducking rules (auto-ducking-by-role
/// D6). An older build reads an event, a track and an area without the role and a track without
/// the rules — it would drop them all on its next save and the sections would fall silent — so
/// it refuses the file, naming the version.
pub const PROJECT_FILE_VERSION_DUCKING: u32 = 22;

/// A wire starts from an effect's extra output (fx-graph-outputs D6: `FxIn::Out`, a band, a matte) or a node's further
/// input (D9). An older build would not know the address — it is told the version and refuses.
pub const PROJECT_FILE_VERSION_OUTPUTS: u32 = 16;
/// Synced frame holds on events (frame-hold-kinds D5). 16 is fx-graph-outputs' (the orchestrator, 2026-12-06).
pub const PROJECT_FILE_VERSION_HOLDS: u32 = 17;
/// A saved frame's origin and sync on a media (save-frame D13; the orchestrator, 2026-12-06).
pub const PROJECT_FILE_VERSION_STILLS: u32 = 18;
/// A wand seed that does not follow the picture (wand-follow D6): an older build would read it as following, so it refuses.
pub const PROJECT_FILE_VERSION_WAND_FOLLOW: u32 = 19;
/// program-loudness-levels 5.1 (D16): computed levels or the auto-level switch in the file.
pub const PROJECT_FILE_VERSION_LEVELS: u32 = 20;
/// The version a file is written with WHEN the project or a composition names its picture
/// precision (hdr-sources-to-sdr D8). An older build reads the project without the field and
/// would draw and export a 16-bit project in 8 bits, and drop a composition's 8-bit pin on
/// its next save — so it is told the version and refuses.
pub const PROJECT_FILE_VERSION_DEEP: u32 = 22;
/// A tracker on an event (point-tracker D6): the samples are the event's own content, and
/// an older build would drop them on its next save — it is told the version and refuses.
/// The design's "20 today" moved twice (LEVELS took 20, multicam took 21); the design's
/// own rule stands — the apply reads `PROJECT_FILE_READS` and adds one. The branch took 22
/// on its ground (READS was the multicam's 21); the re-grounding merge found the ducking
/// and the deep versions both landed at 22 beside it, so the same rule was applied once
/// more on the merged ground: the trackers take the next free, 23.
pub const PROJECT_FILE_VERSION_TRACKERS: u32 = 23;
/// The highest version this build reads.
pub const PROJECT_FILE_READS: u32 = PROJECT_FILE_VERSION_TRACKERS;

/// The version this project needs — by its content.
pub fn version_for(project: &Project) -> u32 {
    if project.has_trackers() {
        PROJECT_FILE_VERSION_TRACKERS
    } else if project.has_deep() {
        PROJECT_FILE_VERSION_DEEP
    } else if project.has_ducking() {
        PROJECT_FILE_VERSION_DUCKING
    } else if project.has_multicam() {
        PROJECT_FILE_VERSION_MULTICAM
    } else if project.has_levels() {
        PROJECT_FILE_VERSION_LEVELS
    } else if project.has_unfollowed_seeds() {
        PROJECT_FILE_VERSION_WAND_FOLLOW
    } else if project.has_still_origins() {
        PROJECT_FILE_VERSION_STILLS
    } else if project.has_holds() {
        PROJECT_FILE_VERSION_HOLDS
    } else if project.has_outputs() {
        PROJECT_FILE_VERSION_OUTPUTS
    } else if project.has_wand_masks() {
        PROJECT_FILE_VERSION_WAND
    } else if project.has_sources() {
        PROJECT_FILE_VERSION_SOURCES
    } else if project.has_marker_kinds() {
        PROJECT_FILE_VERSION_MARKER_KINDS
    } else if project.has_reel_marks() {
        PROJECT_FILE_VERSION_REEL_MARKS
    } else if project.has_key_model() {
        PROJECT_FILE_VERSION_KEY
    } else if project.has_program_loudness() {
        PROJECT_FILE_VERSION_LOUDNESS
    } else if project.has_fx_graph() {
        PROJECT_FILE_VERSION_FX_GRAPH
    } else if project.has_text_sources() {
        PROJECT_FILE_VERSION_TEXT_SOURCE
    } else if project.has_track_sound() {
        PROJECT_FILE_VERSION_TRACK_SOUND
    } else if project.has_marker_notes() {
        PROJECT_FILE_VERSION_NOTES
    } else if project.has_device_sound() {
        PROJECT_FILE_VERSION_SOUND
    } else if project.has_ringing_echo() {
        PROJECT_FILE_VERSION_ECHO
    } else if project.has_masks() {
        PROJECT_FILE_VERSION_MASKS
    } else {
        PROJECT_FILE_VERSION
    }
}

/// Extension of the project file (project-extension-ktren, the owner's 2026-11-07 ".ktren breaking change"):
/// `*.kt` is also Kotlin's glob, and a name-only guess opened a project in a code editor. `.ktproj` is NOT reused:
/// two different formats under one suffix is a trap for people and scripts, and the legacy `.ktproj` lives on in the
/// import.
pub const EXTENSION: &str = "ktren";

/// The former extension: the same format by content, opened through the import door (R.67), never by Open.
pub const FORMER_EXTENSION: &str = "kt";

/// Whether a path names a project of the former extension.
pub fn is_former_name(path: &std::path::Path) -> bool {
    path.extension().is_some_and(|e| e.eq_ignore_ascii_case(FORMER_EXTENSION))
}

/// Contents of the project file: the model and the opaque remnants of a foreign
/// exchange file, if the project was imported from one.
#[derive(Debug, Clone, PartialEq)]
pub struct ProjectFile {
    pub project: Project,
    /// Passthrough of an imported `.otio` (foreign namespaces, markers,
    /// effects) — so that export puts them back in place. `None` for a project that
    /// has never been an exchange file. The contents are opaque to the model.
    pub otio: Option<Value>,
}

/// Why the file did not read. Every outcome is named: the reader must tell
/// the person what this file is and which door to open it through (rule 19).
#[derive(Debug, thiserror::Error, PartialEq)]
pub enum ProjectFileError {
    /// This is not a project file. `looks_like` — what it resembles by its contents
    /// (an exchange file, legacy), so that the error names the import door.
    #[error("not a Kinetren project file{}", looks_like_suffix(.looks_like))]
    NotOurs { looks_like: Option<FileKind> },
    /// The file was written by a newer program. A partial read is forbidden.
    #[error(
        "project written by a newer Kinetren (format {version}, this build reads up to {PROJECT_FILE_READS})"
    )]
    TooNew { version: u32 },
    #[error("invalid json: {0}")]
    Json(String),
    /// The file holds a form a breaking change removed (`Decl::gone_rows`): only the import door turns it
    /// into the current one. `what` — the plugin and the row.
    #[error("the file holds an older form ({what}); open it through File / Import older Kinetren project…")]
    OldForm { what: String },
    #[error("project invalid: {0}")]
    Model(#[from] ProjectError),
}

/// What the file resembles if it is not ours. It is distinguished by CONTENTS: the extension
/// cannot be trusted, recovery and tmp files carry foreign suffixes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileKind {
    /// OpenTimelineIO exchange file (`OTIO_SCHEMA` at the root).
    Otio,
    /// Legacy C++ project (`format_version` at the root).
    LegacyKtproj,
    /// A project of the former name (`kinotrain` at the root): the same
    /// format, refused by the reader, repaired by the import door.
    FormerName,
}

fn looks_like_suffix(kind: &Option<FileKind>) -> String {
    match kind {
        Some(FileKind::Otio) => {
            " — it is an OpenTimelineIO file; use File → Import older Kinetren project…".into()
        }
        Some(FileKind::LegacyKtproj) => {
            " — it is a legacy .ktproj; use File → Import older Kinetren project…".into()
        }
        Some(FileKind::FormerName) => {
            " — it is a project of Kinotrain (the former name of Kinetren); use File → Import older Kinetren project…".into()
        }
        None => String::new(),
    }
}

/// Root envelope of the file. The field order is the line order in the file: the version
/// first, so that an unknown one is rejected without reading the rest.
#[derive(Serialize, Deserialize)]
struct Envelope {
    #[serde(rename = "kinetren")]
    version: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    otio: Option<Value>,
    project: Project,
}

/// Text of the project file: line-based, deterministic, with a trailing
/// newline (so the file plays well with `git diff` and `cat`).
pub fn to_text(project: &Project, otio: Option<&Value>) -> String {
    let env = Envelope {
        version: version_for(project),
        // as is: the order of foreign keys is a promise to the exchange file (t154)
        otio: otio.cloned(),
        project: project.clone(),
    };
    let mut s = serde_json::to_string_pretty(&env)
        .expect("the model always serializes: no non-string map keys, no NaN");
    s.push('\n');
    s
}

/// Read the project file. A foreign file and a file of a future version — a named
/// refusal; the model read is normalized and checked, as with any
/// read from disk.
pub fn from_text(text: &str) -> Result<ProjectFile, ProjectFileError> {
    let peek: Value = serde_json::from_str(text).map_err(|e| ProjectFileError::Json(e.to_string()))?;
    let Some(root) = peek.as_object() else {
        return Err(ProjectFileError::Json("root is not an object".into()));
    };
    let Some(version) = root.get(MARKER) else {
        return Err(ProjectFileError::NotOurs { looks_like: looks_like(root) });
    };
    let version = version
        .as_u64()
        .ok_or_else(|| ProjectFileError::Json(format!("`{MARKER}` is not a version number")))?;
    if version > u64::from(PROJECT_FILE_READS) {
        return Err(ProjectFileError::TooNew { version: version as u32 });
    }
    if let Some(what) = old_loudness_in(&peek) {
        return Err(ProjectFileError::OldForm { what });
    }
    // versions BELOW the current one are read by migration on read, one-way; formats 2-7 only
    // ADD what an older one lacks (masks, the echo, device sound, marker notes, a track's sound
    // track, a title's source), so there is nothing to migrate — the place for future repairs is here
    let env: Envelope =
        serde_json::from_value(peek).map_err(|e| ProjectFileError::Json(e.to_string()))?;
    let mut project = env.project;
    if let Some(what) = gone_row_in(&project) {
        return Err(ProjectFileError::OldForm { what });
    }
    project.normalize();
    project.validate()?;
    Ok(ProjectFile { project, otio: env.otio })
}

/// A loudness form the computed levels replaced (program-loudness-levels D16): the match marks
/// (`matched`) and the program stage's total `gain_db` — the person's level would read as the
/// match's and the stage's total as a trim. The plain reader refuses rather than keep it silently
/// unread; the import door splits it into the computed part and the person's part.
fn old_loudness_in(env: &Value) -> Option<String> {
    let project = env.get("project")?;
    if project.get("matched").is_some_and(Value::is_array) {
        return Some("loudness-match marks".into());
    }
    if project.get("program").and_then(|p| p.get("gain_db")).is_some() {
        return Some("the program stage's total gain".into());
    }
    None
}

/// A row a breaking change removed, still in a slot (it reads as an unknown row, kept in `extra`): the
/// plugin's id and the row. The reader refuses such a file by name rather than keep it silently unread.
pub fn gone_row_in(project: &Project) -> Option<String> {
    let reg = crate::plugin_slot::registry();
    let slot = |f: &FxInstance| -> Option<String> {
        let FxInstance::Plugin(p) = f else { return None };
        let gone = reg.get(p.family, &p.id)?.manifest().decl.gone_rows;
        gone.iter().find(|r| p.extra.contains_key(**r)).map(|r| format!("{} {r}", p.id))
    };
    // a generator's slot is read the same way (a reactive kind's former `track`)
    let gens = project.clips.iter().chain(project.sequences.iter().flat_map(|s| s.clips.iter()));
    for c in gens {
        if let Some(crate::GeneratorKind::Plugin(p)) = &c.r#gen
            && let Some(w) = reg
                .get(p.family, &p.id)
                .and_then(|pl| pl.manifest().decl.gone_rows.iter().find(|r| p.extra.contains_key(**r)).map(|r| format!("{} {r}", p.id)))
        {
            return Some(w);
        }
    }
    let chains = project
        .clips
        .iter()
        .flat_map(|c| c.fx.iter())
        .chain(project.sequences.iter().flat_map(|s| s.clips.iter().flat_map(|c| c.fx.iter())))
        .chain(project.tracks.iter().flat_map(|t| t.fx.iter()))
        .chain(project.sequences.iter().flat_map(|s| s.tracks.iter().flat_map(|t| t.fx.iter())))
        // a morpher patch's two chains, in the root and every reel (spec-features' review of 9158f575)
        .chain(
            project
                .morphers
                .iter()
                .chain(project.sequences.iter().flat_map(|s| s.morphers.iter()))
                .flat_map(|m| m.patch.video_fx.iter().chain(m.patch.audio_fx.iter())),
        );
    for f in chains {
        if let Some(w) = slot(f) {
            return Some(w);
        }
    }
    None
}

/// What a JSON object without our marker resembles.
pub fn looks_like(root: &serde_json::Map<String, Value>) -> Option<FileKind> {
    if root.contains_key(FORMER_MARKER) {
        Some(FileKind::FormerName)
    } else if root.contains_key("OTIO_SCHEMA") {
        Some(FileKind::Otio)
    } else if root.contains_key("format_version") {
        Some(FileKind::LegacyKtproj)
    } else {
        None
    }
}

/// The import door for a project of the former name: the root key
/// the former `kinotrain` is renamed to `kinetren` and the text is read by the normal
/// reader — so the result equals reading the same project written today. A
/// file without the former key is read as is (the door does not refuse a
/// person who picked the wrong menu item).
pub fn from_former_text(text: &str) -> Result<ProjectFile, ProjectFileError> {
    let mut v: Value = serde_json::from_str(text).map_err(|e| ProjectFileError::Json(e.to_string()))?;
    let Some(root) = v.as_object_mut() else {
        return Err(ProjectFileError::Json("root is not an object".into()));
    };
    if !root.contains_key(MARKER)
        && let Some(version) = root.remove(FORMER_MARKER)
    {
        root.insert(MARKER.to_string(), version);
    }
    from_text(&v.to_string())
}

/// Is this our file? Only by the marker at the root — for detecting the file kind
/// before a full read.
pub fn is_project_file(text: &str) -> bool {
    serde_json::from_str::<Value>(text)
        .ok()
        .and_then(|v| v.as_object().map(|o| o.contains_key(MARKER)))
        .unwrap_or(false)
}
