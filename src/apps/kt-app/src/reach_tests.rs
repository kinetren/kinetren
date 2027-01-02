//! REACHABILITY tests (R.38, items 252–255) — the mechanism of “there are no dead ends.”
//!
//! The trigger, verbatim: “half of it is dead ends… I am tired of reminding agents to
//! think about these details. MAKE THEM CHECK THIS, WHAT IS THE PROBLEM??”
//!
//! The problem is that the checklist in `apps/kt-app/AGENTS.md` is PROSE, and prose
//! breaks nothing. Three R.38 complaints violate the rules recorded there
//! verbatim (1 “hit it with the mouse the first time”, 7 “the text fits”,
//! 17 “paired ways are identical”), and it did not help.
//!
//! Evidence of the failure mechanism: `RemoveArea`/`RenameArea`/
//! `SetAreaRange`/`SetAreaLanes` are implemented in `kt-model` and covered
//! by unit tests, yet the UI calls them NOT ONCE — an area can be neither removed
//! nor renamed. The model’s unit test is green while the UI has not reached it:
//! the tests checked the model, not REACHABILITY.
//!
//! Hence the four tests of this file. They do not replace `scripts/live-check.sh`
//! (the repository rule “the harness is not proof that the feature
//! works for the user”); they only make the error RED before
//! the user finds it.

use eframe::egui;
use std::path::{Path, PathBuf};

pub(crate) fn workspace_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..")
}

/// Strip comments: in the body of `enum Command` and in `ops.rs` there are no string
/// literals with `//`, so a full tokenizer is not needed — the same
/// level of strictness as the font scanner (`font_tests`).
pub(crate) fn strip_comments(src: &str) -> String {
    let b = src.as_bytes();
    let mut out = String::with_capacity(src.len());
    let mut i = 0;
    let mut depth = 0usize; // nested /* */
    while i < b.len() {
        if depth > 0 {
            if b[i..].starts_with(b"/*") {
                depth += 1;
                i += 2;
            } else if b[i..].starts_with(b"*/") {
                depth -= 1;
                i += 2;
            } else {
                if b[i] == b'\n' {
                    out.push('\n');
                }
                i += 1;
            }
            continue;
        }
        if b[i..].starts_with(b"/*") {
            depth = 1;
            i += 2;
        } else if b[i..].starts_with(b"//") {
            while i < b.len() && b[i] != b'\n' {
                i += 1;
            }
        } else {
            out.push(b[i] as char);
            i += 1;
        }
    }
    out
}

/// The body of a block starting with `{` at position `open`, by bracket balance.
fn balanced_body(src: &str, open: usize) -> &str {
    let b = src.as_bytes();
    let mut depth = 0usize;
    for (k, &c) in b.iter().enumerate().skip(open) {
        match c {
            b'{' => depth += 1,
            b'}' => {
                depth -= 1;
                if depth == 0 {
                    return &src[open + 1..k];
                }
            }
            _ => {}
        }
    }
    panic!("unbalanced brackets while parsing the source");
}

/// The names of the `Command` variants come from the model’s SOURCE, not from a list in
/// the test: a list in the test would become a second place of truth and would diverge exactly
/// when people stopped maintaining it.
fn command_variants() -> Vec<String> {
    let path = workspace_root().join("libs/kt-model/src/model.rs");
    let src =
        strip_comments(&std::fs::read_to_string(&path).expect("no libs/kt-model/src/model.rs"));
    let at = src.find("pub enum Command {").expect("model.rs has no `pub enum Command {`");
    let body = balanced_body(&src, src[at..].find('{').unwrap() + at);

    let b = body.as_bytes();
    let mut out = Vec::new();
    let mut depth = 0i32;
    let mut item_start = true; // we are at the start of an enumeration element
    let mut i = 0;
    while i < b.len() {
        let c = b[i];
        match c {
            b'{' | b'(' | b'[' => {
                depth += 1;
                i += 1;
                continue;
            }
            b'}' | b')' | b']' => {
                depth -= 1;
                i += 1;
                continue;
            }
            b',' if depth == 0 => {
                item_start = true;
                i += 1;
                continue;
            }
            _ => {}
        }
        if depth != 0 || c.is_ascii_whitespace() {
            i += 1;
            continue;
        }
        if c == b'#' {
            // an attribute — skip it whole, do not reset the element start
            while i < b.len() && b[i] != b']' {
                i += 1;
            }
            i += 1;
            continue;
        }
        if item_start && c.is_ascii_uppercase() {
            let s = i;
            while i < b.len() && (b[i].is_ascii_alphanumeric() || b[i] == b'_') {
                i += 1;
            }
            out.push(body[s..i].to_string());
            item_start = false;
            continue;
        }
        item_start = false;
        i += 1;
    }
    out
}

/// `Command::X` in the text — but exactly `X`, not `Xyz`.
///
/// Word boundaries here are not pedantry, but two real false results:
/// `Command::SetFx` is a prefix of `SetFxOff`/`SetFxAuto`/`SetFxBypass`, and
/// `egui::ViewportCommand::Close` contains the substring `Command::Close`.
fn constructs(hay: &str, name: &str) -> bool {
    let needle = format!("Command::{name}");
    let b = hay.as_bytes();
    hay.match_indices(&needle).any(|(i, _)| {
        let before = i == 0 || !(b[i - 1].is_ascii_alphanumeric() || b[i - 1] == b'_');
        let j = i + needle.len();
        let after = j >= b.len() || !(b[j].is_ascii_alphanumeric() || b[j] == b'_');
        before && after
    })
}

/// Top-level elements of `ops.rs`: (function name, body).
fn ops_items() -> Vec<(String, String)> {
    module_items("libs/kt-model/src/ops.rs")
}

/// Top-level functions of a kt-model module: (function name, body).
fn module_items(rel: &str) -> Vec<(String, String)> {
    let path = workspace_root().join(rel);
    let src = strip_comments(&std::fs::read_to_string(&path).unwrap_or_else(|_| panic!("no {rel}")));
    let mut out = Vec::new();
    let mut starts: Vec<usize> = Vec::new();
    for (off, line) in src.match_indices('\n') {
        let rest = &src[off + 1..];
        if rest.starts_with("pub fn ") || rest.starts_with("fn ") {
            starts.push(off + 1);
        }
        let _ = line;
    }
    for (k, &s) in starts.iter().enumerate() {
        let e = starts.get(k + 1).copied().unwrap_or(src.len());
        let head = &src[s..];
        let name_at = head.find("fn ").unwrap() + 3;
        let name: String =
            head[name_at..].chars().take_while(|c| c.is_alphanumeric() || *c == '_').collect();
        out.push((name, src[s..e].to_string()));
    }
    out
}

/// The code from which the user actually reaches the model:
/// the non-test sources of kt-app plus the bodies of those `kt_model::ops`
/// functions that kt-app calls. The second level is mandatory: `LinkClips`
/// constructs only `ops::magnetize_commands`.
fn production_corpus() -> Vec<(String, String)> {
    let mut out = crate::font_tests::sources();
    let app: String = out.iter().map(|(_, s)| s.as_str()).collect::<Vec<_>>().join("\n");
    for (name, body) in ops_items() {
        if app.contains(&format!("ops::{name}")) {
            out.push((format!("kt-model/ops.rs::{name}"), body));
        }
    }
    // the ripple's plans (ripple-and-trim-modes): the app calls them by their re-export, `kt_model::ripple_plan`
    for (name, body) in module_items("libs/kt-model/src/ripple.rs") {
        if app.contains(&format!("kt_model::{name}(")) {
            out.push((format!("kt-model/ripple.rs::{name}"), body));
        }
    }
    out
}

/// Commands that the user does NOT invoke from the GUI, with the reason.
///
/// The list starts EMPTY and must stay so: if a command lands here, it means
/// nobody calls it, and this must be explained in a sentence, not with the
/// word “TODO”. Once it is wired to the UI, it must be removed from here (otherwise the list will
/// cover everything within a year and stop meaning anything).
const NOT_FROM_UI: &[(&str, &str)] = &[
    // auto-ducking-by-role: SetRole and SetDucking now have their lines (3.1's Auto-ducking
    // section and 3.1a's marking gestures — the chip, the Role menu, "Mark the region as", the
    // brush); their rows died with them, as SetAngle's did. SetRoles waits for the person's
    // role palette editor, which no task has drawn yet.
    ("SetRoles", "the person's role palette editor (a later section of the change) sends it; the model half of the change landed first"),
    // fx-graph-dag v2a: the model, the file and the OTIO door carry a chain's wiring; the node
    // editor's branch gestures that send these arrive with v2d (task 4.2 removes both rows), and v2a
    // is merged only together with the stages that run and draw a graph
    // point-tracker 1.1: the tracking session's ONE command — the run keeps its samples in
    // the job and lands them at the end or at the stop (design D4). The doors are task 4.1's
    // tracker row of the effects window and the preview's right click; the row removes
    // itself when that stage lands, as the fx-graph-dag rows did
    (
        "SetTrackers",
        "the tracking session's doors are point-tracker task 4.1 (the tracker row of the event's          effects window and the preview's right click); this model stage carries only the command          and its validation, so the session cannot be sent yet",
    ),
];

/// Test 252 (R.38): there are no orphaned commands.
///
/// A command that is implemented and covered by unit tests, but that no line
/// of the application creates, is a feature the user cannot reach. This is exactly
/// how the named areas of R.35 went missing.
#[test]
fn t252_no_orphan_commands() {
    let variants = command_variants();

    // first — a self-check of the parser: a broken parser would yield an empty
    // list and a “green test that checks nothing”
    assert!(
        variants.len() >= 40,
        "the parser of Command variants broke: found {}, expected at least 40",
        variants.len()
    );
    for sentinel in ["AddClip", "SetFxAuto", "RemoveTrack"] {
        assert!(
            variants.iter().any(|v| v == sentinel),
            "the parser lost Command::{sentinel} — any further result means nothing"
        );
    }
    let model = std::fs::read_to_string(workspace_root().join("libs/kt-model/src/model.rs"))
        .expect("no model.rs");
    for v in &variants {
        assert!(
            constructs(&model, v),
            "Command::{v} is parsed from the enum, but model.rs does not handle it — \
             which means the parse caught the wrong thing"
        );
    }
    {
        let mut seen = variants.clone();
        seen.sort();
        seen.dedup();
        assert_eq!(seen.len(), variants.len(), "the parse produced duplicate variants");
    }

    let corpus = production_corpus();

    // idioms that would blind the scan are forbidden by THE SAME test —
    // otherwise the mechanism is switched off with one `use` line
    for (file, src) in &corpus {
        assert!(
            !src.contains("Command::*"),
            "{file}: `use …Command::*` hides the construction of commands from test 252 — \
             write `Command::X` with the full path (the same rule as the i18n keys in t125)"
        );
        assert!(
            !src.contains("use kt_model::ops::") && !src.contains("use kt_model::ops;"),
            "{file}: ops functions are called by the full path `kt_model::ops::foo` — \
             a shortened import hides the second level of the scan from test 252"
        );
    }

    let text: String = corpus.iter().map(|(_, s)| s.as_str()).collect::<Vec<_>>().join("\n");
    let allowed: Vec<&str> = NOT_FROM_UI.iter().map(|(n, _)| *n).collect();

    // hygiene of the exception list itself
    for (name, reason) in NOT_FROM_UI {
        assert!(
            variants.iter().any(|v| v == name),
            "NOT_FROM_UI mentions Command::{name}, which the model no longer has"
        );
        assert!(
            !constructs(&text, name),
            "Command::{name} is now called from the application — remove it from NOT_FROM_UI, \
             or the exceptions list will turn into a mess"
        );
        assert!(
            reason.trim().chars().count() >= 40,
            "the reason for Command::{name} is shorter than 40 characters: {reason:?}. \
             The reason must be a sentence, not “TODO”"
        );
    }

    let orphans: Vec<&String> = variants
        .iter()
        .filter(|v| !allowed.contains(&v.as_str()) && !constructs(&text, v))
        .collect();
    assert!(
        orphans.is_empty(),
        "orphaned commands: implemented (and usually covered by unit tests), but no line of the application \
         creates them — the user physically cannot invoke them. \
         Wire them into the UI or remove them from the model; a unit test on the model is NOT proof \
         of reachability, which is how the areas of R.35 went astray: {orphans:?}"
    );
}

/// A project with ALL entities of the timeline and ALL on-screen points from which
/// a person acts on one of them.
///
/// The scene is its own for each entity: the program clears region and selection on
/// Esc, and the menu cannot otherwise be closed — a shared harness would silently break the scene of
/// the next check.
///
/// **There are several points, and this is the main correction of R.40.** Before it, tracks were
/// probed ONLY in the row header (`gutter_x`) — a 34 px strip, where
/// I had myself put the item “add morpher here”. The test was green, while a
/// person who right-clicked on the track itself got the menu of empty space:
/// what was checked was the place where I put it, not the place where the person actually points.
fn scene(
    e: crate::timeline::TlEntity,
) -> (egui_kittest::Harness<'static, crate::app::KtApp>, Vec<(&'static str, egui::Pos2)>) {
    use crate::timeline::TlEntity as E;
    use kt_model::*;
    use kt_time::Tick;

    let mut h = crate::layout_tests::harness();
    {
        let app = h.state_mut();
        let mut p = app.model.project().clone();
        p.media.push(MediaRef::new(MediaId(1), "synth:1"));
        p.clips.push(ClipEvent {
            role: None, holds: Vec::new(),
        trackers: Vec::new(),
            r#gen: None,
            gen_auto: Vec::new(),
            gen_source: None,
            overrides: Vec::new(),
            geometry: Default::default(),
            geometry_pos: 0,
            geometry_auto: Vec::new(),
            masks: Default::default(),
            id: ClipId(1),
            link_group: None,
            kind: ClipKind::Video,
            lane: 0,
            start: Tick(0),
            duration: Tick(50_000),
            source_in: Tick(0),
            media: MediaId(1),
            gain_db: 0.0,
            reversed: false,
            fx: vec![],
            fx_bypass: vec![],
            fx_auto: vec![],
            opacity: 1.0,
            fx_off: false,
            fx_in: Vec::new(),
        });
        if e == E::Generator {
            // generator event: the media carries ONLY the KIND, and the VALUES live
            // on the event (R.59, stage 2) — otherwise `validate` rejects
            // the scene, and that is right: without values the generator has nothing
            // to draw
            p.media.push(MediaRef::new(MediaId(200), "gen:solid"));
            let mut genclip = p.clips[0].clone();
            genclip.id = ClipId(4);
            genclip.media = MediaId(200);
            genclip.start = Tick(600_000);
            genclip.r#gen = Some(GeneratorKind::solid(255, 136, 0));
            p.clips.push(genclip);
        }
        if e == E::Nest {
            // NESTING: a strip with one event inside and an instance on
            // a track — exactly what a person right-clicks
            let mut seq = Sequence::new(MediaId(100), "Intro");
            let mut inner = p.clips[0].clone();
            inner.id = ClipId(50);
            inner.start = Tick(0);
            seq.clips.push(inner);
            p.sequences.push(seq);
            let mut inst = p.clips[0].clone();
            inst.id = ClipId(3);
            inst.media = MediaId(100);
            inst.start = Tick(600_000);
            inst.source_in = Tick(0);
            p.clips.push(inst);
        }
        if e == E::Transition {
            // a crossfade between two events: the window is wider than the handle zone, and
            // the right click targets what is VISIBLE, not ±6 px at the joint
            let mut second = p.clips[0].clone();
            second.id = ClipId(2);
            second.start = Tick(50_000);
            p.clips.push(second);
            p.transitions.push(TransitionEvent {
                id: TransitionId(1),
                a: Some(ClipId(1)),
                b: Some(ClipId(2)),
                in_offset: Tick(20_000),
                out_offset: Tick(20_000),
                kind: TransitionKind::Crossfade,
                audio: Default::default(),
                auto: vec![],
                invert: false,
            });
        }
        p.markers.push(Marker::named(Tick(60_000), "marker"));
        p.areas.push(MarkedArea {
            role: None,
            name: "area".into(),
            start: Tick(120_000),
            duration: Tick(50_000),
            lanes: vec![(LaneKind::Video, 0)],
            color: None,
        });
        p.region = Some(kt_model::Region { start: Tick(300_000), end: Tick(350_000) });
        p.validate().unwrap();
        app.model = kt_model::TimelineModel::new(p);
        app.view_start = 0.0;
        app.ticks_per_px = 1000.0;
        // the morph block is placed NOT by region: otherwise it would cover the boundary
        // of the region, and the dispute over one pixel would be settled by the hit-test order
        app.player.seek(Tick(200_000));
        app.add_morph_layer();
        assert!(app.apply(Command::InsertTrack { kind: kt_model::LaneKind::Camera, at: 0 , copy_props_of: None }));
        app.player.seek(Tick(250_000));
        app.add_camera_at_playhead(0);
        // the camera is shorter: the scene needs FREE space on its row —
        // without it, “right-click on the track” would probe the camera block itself
        let mut cam = app.model.project().cameras[0].clone();
        cam.duration = Tick(50_000);
        assert!(app.apply(Command::SetCamera(cam)));
        // the editor windows that placement opens by itself are closed: their captions
        // would get into the count of menu items
        app.morph_editors.clear();
    }
    h.step();
    h.step();

    let g = h.state().tl_geom.clone().expect("no timeline geometry");
    let pr = h.state().model.project().clone();
    assert_eq!(pr.morphers.len(), 1, "scene: morpher");
    assert_eq!(pr.cameras.len(), 1, "scene: camera");
    assert!(pr.region.is_some(), "scene: region");

    let morph_row = g.row_of((LaneKind::Morph, 0)).expect("morph row in the layout");
    let cam_row = g.row_of((LaneKind::Camera, 0)).expect("camera row in the layout");
    let video_row = g.row_of((LaneKind::Video, 0)).expect("video row in the layout");
    let gutter_x = g.rect.left() - 30.0;
    let ruler_y = g.rect.top() + 6.0;
    let m = &pr.morphers[0];
    let c = &pr.cameras[0];

    // empty space ON the track — to the right of all the scene’s events, but on its row
    // and ON SCREEN: a point outside the visible strip would “check” empty space past the edge
    let free_t = 500_000;
    let free_x = g.tick_to_x(free_t);
    assert!(
        free_x > g.rect.left() && free_x < g.rect.right(),
        "the “free space” point ({free_x}) is outside the track strip {:?} — the scene is broken",
        g.rect
    );
    for (a, b) in pr
        .clips
        .iter()
        .map(|c| (c.start.0, (c.start + c.duration).0))
        .chain(pr.morphers.iter().map(|m| (m.start.0, (m.start + m.duration).0)))
        .chain(pr.cameras.iter().map(|c| (c.start.0, (c.start + c.duration).0)))
    {
        assert!(
            free_t < a || free_t >= b,
            "the “free space” point fell into the event {a}..{b} — the scene is broken"
        );
    }
    let pos = match e {
        E::Clip => vec![(
            "event body",
            egui::pos2(g.tick_to_x(25_000), g.lane_y(ClipKind::Video, 0, 0.6)),
        )],
        E::Nest => vec![(
            "nested item body",
            egui::pos2(g.tick_to_x(625_000), g.lane_y(ClipKind::Video, 0, 0.6)),
        )],
        E::Generator => vec![(
            "generator event body",
            egui::pos2(g.tick_to_x(625_000), g.lane_y(ClipKind::Video, 0, 0.6)),
        )],
        E::Marker => vec![("flag on the ruler", egui::pos2(g.tick_to_x(60_000), ruler_y))],
        // the top outline of the region on its track
        E::Area => {
            vec![("area outline", egui::pos2(g.tick_to_x(145_000), g.row_top(video_row) + 1.0))]
        }
        E::Morpher => vec![(
            "morph block body",
            egui::pos2(g.tick_to_x(m.start.0 + m.duration.0 / 2), g.row_center_y(morph_row)),
        )],
        E::Camera => vec![(
            "camera block body",
            egui::pos2(g.tick_to_x(c.start.0 + c.duration.0 / 2), g.row_center_y(cam_row)),
        )],
        E::ClipLane => vec![
            ("row header", egui::pos2(gutter_x, g.row_center_y(video_row))),
            ("free space ON the track", egui::pos2(free_x, g.row_center_y(video_row))),
        ],
        E::MorphLane => vec![
            ("row header", egui::pos2(gutter_x, g.row_center_y(morph_row))),
            ("free space ON the track", egui::pos2(free_x, g.row_center_y(morph_row))),
        ],
        E::CameraLane => vec![
            ("row header", egui::pos2(gutter_x, g.row_center_y(cam_row))),
            ("free space ON the track", egui::pos2(free_x, g.row_center_y(cam_row))),
        ],
        E::Region => vec![("region edge", egui::pos2(g.tick_to_x(300_000), ruler_y))],
        // the transition window, away from the joint: the handles are there, and this is about the GESTURE
        E::Transition => {
            vec![("transition window", egui::pos2(g.tick_to_x(36_000), g.row_center_y(video_row)))]
        }
    };
    (h, pos)
}

/// A right-click WITHOUT pointer movement: the menu target and its items.
pub(crate) fn right_click(h: &mut egui_kittest::Harness<'_, crate::app::KtApp>, pos: egui::Pos2) {
    h.hover_at(pos);
    h.step();
    for pressed in [true, false] {
        h.event(egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Secondary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        });
    }
    h.step();
    h.step();
}

/// Test 253 (R.38): every timeline entity has a full set of verbs.
///
/// The complaints, verbatim: “I do not understand how to delete a saved area region, I saved it
/// and now it hangs there, I do not understand how to rename it — right-click
/// gives nothing”, “I cannot add a morpher event to the morpher
/// track in any way”, “I do not understand how the camera track works.”
///
/// The test proves TWO things that the unit tests of the model do not prove:
/// the entity exists for the hit-test (it can be pointed at at all), and its menu
/// offers the mandatory operations. Plus, as a bonus — the hint above it does not
/// lie “empty space”.
#[test]
fn t253_every_entity_has_its_verbs() {
    use crate::timeline::TlEntity as E;
    use egui_kittest::kittest::Queryable;

    let mut problems: Vec<String> = Vec::new();
    for e in E::ALL {
        // its OWN harness for each PLACE: Esc in this program clears both
        // the region and the selection, so closing one entity’s menu silently
        // broke the scene of the next one (the region vanished — and “the region’s boundary
        // does not exist for the hit-test” was an artifact of the test, not a defect)
        let places = scene(e).1.len();
        for place_i in 0..places {
            let (mut h, all) = scene(e);
            let (place, pos) = all[place_i];

            // how many times each needed caption is visible BEFORE the menu (the same label
            // may live in the toolbar — we count the increment, not the presence)
            let want = verbs(e);
            let before: Vec<usize> = want
                .iter()
                .map(|(_, r)| match r {
                    Reach::Menu(l) => h.query_all_by_label_contains(l.as_str()).count(),
                    _ => 0,
                })
                .collect();

            right_click(&mut h, pos);

            let got = h.state().ctx_target.and_then(|t| t.entity());
            if got != Some(e) {
                problems.push(format!(
                    "{e:?} / {place}: right click gave the target {got:?} — from here the entity does \
                 not exist. Drawing is not enough: one needs a CtxTarget variant and a hit test FROM \
                 EVERY place the person acts from, not only from where \
                 the menu item was put"
                ));
                // the menu opened anyway (with an empty target) — close it, otherwise the
                // next right-click would CLOSE it instead of opening its own, and the other
                // entities would “lose” all their items at once
                continue;
            }

            for ((verb, reach), n0) in want.iter().zip(before) {
                match reach {
                    Reach::Menu(label) => {
                        // “by occurrence”: the track’s delete caption carries a counter
                        // (“Delete track (2 events)”), and an exact comparison
                        // would require repeating the formatting in the test
                        if h.query_all_by_label_contains(label.as_str()).count() <= n0 {
                            problems.push(format!(
                                "{e:?} / {verb:?} / {place}: the item “{label}” is not in the menu. \
                             It can be created, but not controlled — that is a dead end"
                            ));
                        }
                    }
                    Reach::Absent(why) | Reach::Elsewhere(why) => {
                        assert!(
                            why.trim().chars().count() >= 25,
                            "{e:?} / {verb:?}: the explanation “{why}” is shorter than 25 characters. \
                         “No verb” and “it is somewhere else” are accepted only with a \
                         reason in a sentence, otherwise the table turns into an excuse"
                        );
                    }
                }
            }

            // and the hint above the entity does not lie “empty space”
            h.hover_at(pos);
            h.step();
            h.step();
            let hint = h.state().status_line_shown.clone();
            if hint.0 == crate::i18n::tr(crate::i18n::k::tl::hint::EMPTY) {
                problems.push(format!(
                    "{e:?} / {place}: the pointer is ON the entity, but the status line says \
                 “empty place” — the hint lies (rule 10 of the checklist)"
                ));
            }
        }
    }

    assert!(problems.is_empty(), "dead ends in the timeline:\n  {}", problems.join("\n  "));
}

/// Test 254 (R.38 item 6): a click is a click.
///
/// The complaint, verbatim: “in the fx-chain widgets it is hard to activate
/// the parameter input”. The cause is not the button’s size: `ui.dnd_drag_source`
/// in egui 0.36 registers OVER the content a rectangle with
/// `Sense::drag()` and does this AFTER it, so `hit_test` returns
/// `click: None` — `.clicked()` inside never fires AT ALL. The user
/// was looking for an “active pixel” on the frame-rect strip above the label.
///
/// The test presses and releases AT THE CENTRE of the element WITHOUT pointer movement
/// (`Node::click()` does exactly this) and requires the consequence.
#[test]
fn t254_click_is_a_click() {
    crate::plugins::install();
    use egui_kittest::kittest::Queryable;
    use kt_model::*;

    let mut h = crate::layout_tests::harness();
    let app = h.state_mut();
    let mut p = app.model.project().clone();
    p.media.push(MediaRef::new(MediaId(1), "synth:ramp"));
    p.clips.push(ClipEvent {
        role: None, holds: Vec::new(),
        trackers: Vec::new(),
        r#gen: None,
        gen_auto: Vec::new(),
        gen_source: None,
        overrides: Vec::new(),
        geometry: Default::default(),
        geometry_pos: 0,
        geometry_auto: Vec::new(),
        masks: Default::default(),
        id: ClipId(1),
        link_group: None,
        kind: ClipKind::Video,
        lane: 0,
        start: kt_time::Tick(0),
        duration: kt_time::Tick(90_000),
        source_in: kt_time::Tick(0),
        media: MediaId(1),
        gain_db: 0.0,
        reversed: false,
        fx: vec![FxInstance::blur(8), kt_model::FxInstance::plugin_with("mirror", &[1.0, 0.0]).unwrap()],
        fx_bypass: vec![false, false],
        fx_auto: vec![],
        opacity: 1.0,
        fx_off: false,
        fx_in: Vec::new(),
    });
    p.validate().unwrap();
    app.model = kt_model::TimelineModel::new(p);
    app.open_fx_editor(ClipId(1));
    h.step();
    h.step();

    // we target a slot NOT currently selected, whatever the window’s default is
    let sel_of = |h: &egui_kittest::Harness<'_, crate::app::KtApp>| {
        h.state().fx_editors[0].selected.get(&ClipId(1)).and_then(|s| s.fx()).unwrap_or(0)
    };
    let was = sel_of(&h);
    let want = 1 - was;
    let names = [
        crate::fx_editor::fx_display_name(&FxInstance::blur(8)),
        crate::fx_editor::fx_display_name(&kt_model::FxInstance::plugin_with("mirror", &[1.0, 0.0]).unwrap()),
    ];
    let second = names[want].to_string();
    assert!(h.query_by_label(&second).is_some(), "slot “{second}” must be visible in the strip");

    // HERE IT IS, a person’s click: aim, press, release without moving the mouse
    h.get_by_label(&second).click();
    h.step();
    h.step();

    assert_eq!(
        sel_of(&h),
        want,
        "a click on slot “{second}” did not select it. The slot is wrapped in ui.dnd_drag_source — \
         in egui 0.36 it places a Sense::drag() rectangle AFTER and ON TOP of the label, and \
         hit_test returns click:None: the click is physically unreachable. The idiom of this \
         repository is one interaction with Sense::click_and_drag() and parsing \
         drag_started()/clicked() (bin_panel.rs, automation.rs, meters.rs, timeline.rs)"
    );

    // a click must not also reorder the slots: the gesture “pressed and released
    // in place” is a selection, not a drag
    let fx = h.state().model.project().clips[0].fx.clone();
    assert_eq!(fx.len(), 2, "click does not change the chain’s composition");
    assert!(matches!(fx[0], FxInstance::Plugin(ref q) if q.id == "blur"), "and does not reorder the slots");

    // the slot’s cross is an ordinary button, but it stands IN THE SAME strip
    let crosses = h.get_all_by_label(crate::icons::CLEAR).count();
    assert!(crosses >= 2, "each slot must have a cross, found {crosses}");
}

/// Test 547 (R.54, item 431): the picker gallery reaches the MODEL.
///
/// It asserts the consequence the person sees: they opened the picker, pressed
/// the “Tight” cell of Blur — and the event carries Blur with EXACTLY its
/// parameters, not the template ones. It is probed from where the person acts:
/// a click on the cell, found by its caption.
///
/// Also, the popup’s new behaviour is fixed: egui menus default to
/// `CloseOnClick` — the popup closes on ANY click inside, and a gallery with
/// clickable thumbnails would be stillborn. The test presses into the search row
/// and requires that the popup REMAINS open.
#[test]
fn t547_gallery_click_reaches_the_model() {
    use egui_kittest::kittest::Queryable;
    use kt_model::*;

    crate::i18n::set_lang(crate::i18n::Lang::Ru);
    let mut h = crate::layout_tests::harness();
    let app = h.state_mut();
    let mut p = app.model.project().clone();
    p.media.push(MediaRef::new(MediaId(1), "synth:ramp"));
    p.clips.push(ClipEvent {
        role: None, holds: Vec::new(),
        trackers: Vec::new(),
        r#gen: None,
        gen_auto: Vec::new(),
        gen_source: None,
        overrides: Vec::new(),
        geometry: Default::default(),
        geometry_pos: 0,
        geometry_auto: Vec::new(),
        masks: Default::default(),
        id: ClipId(1),
        link_group: None,
        kind: ClipKind::Video,
        lane: 0,
        start: kt_time::Tick(0),
        duration: kt_time::Tick(90_000),
        source_in: kt_time::Tick(0),
        media: MediaId(1),
        gain_db: 0.0,
        reversed: false,
        fx: vec![],
        fx_bypass: vec![],
        fx_auto: vec![],
        opacity: 1.0,
        fx_off: false,
        fx_in: Vec::new(),
    });
    p.validate().unwrap();
    app.model = kt_model::TimelineModel::new(p);
    app.open_fx_editor(ClipId(1));
    h.step();
    h.step();

    // 1) open the picker — the same “+ effect…” button as before R.54
    let add = crate::i18n::tr(crate::i18n::k::fxreg::ADD).to_string();
    assert!(h.query_by_label(&add).is_some(), "picker button is missing");
    h.get_by_label(&add).click();
    h.step();
    h.step();

    // 2) the gallery is visible: the effect’s name and the captions of its variants
    assert!(h.query_by_label("Blur").is_some(), "effect row was not drawn");
    // the probed row is the LAST gallery row with variants, so it lies below the fold whatever
    // the registry holds (it was "Blur" while the picker's head was longer: plugin-api-stage1
    // moved kinds to the end of the list, and Blur rose above the fold)
    let (row, heavy) = {
        let rows = crate::fx_registry::gallery_rows(crate::fx_registry::filter_entries(
            crate::fx_registry::registry(),
            false,
            "",
        ));
        let e = rows.iter().rev().find(|e| e.variants.len() >= 2).expect("a gallery row with variants");
        let v = &e.variants[1];
        // the accessible name of the cell is compound: the caption “Tight” exists in
        // six kinds, and they can be told apart only with the effect’s name
        (e.name, (format!("{} {}", e.name, crate::i18n::tr(v.name)), v.fx.clone()))
    };
    // before the search that cell lies BELOW THE FOLD of the scroll, and it is
    // deliberately absent there: an invisible cell is neither drawn nor counted
    // (otherwise one opening of the gallery would order a hundred and fifty thumbnails —
    // found by the live scenario fxpicker)
    assert!(
        h.query_by_label(&heavy.0).is_none(),
        "cell “{}” is drawn below the fold: the visibility guard does not work",
        heavy.0
    );

    // 3) we TYPE in the search, as a person does: the gallery of 27 rows does not fit
    // in the scroll entirely, and the needed row may be BELOW the fold — exactly
    // why the picker has a search. The search row gets focus by itself
    // when the menu opens (this is what is fixed here).
    h.event(egui::Event::Text(row.to_lowercase()));
    h.step();
    h.step();
    assert!(
        h.query_by_label(&heavy.0).is_some(),
        "after a search the cell “{}” must be visible: input INSIDE the popup \
         does not close it (egui menus default to CloseOnClick, the gallery \
         needs MenuConfig::close_behavior(CloseOnClickOutside))",
        heavy.0
    );

    // 4) click the cell — and the model gets EXACTLY these parameters
    h.get_by_label(&heavy.0).click();
    h.step();
    h.step();
    let fx = h.state().model.project().clips[0].fx.clone();
    assert_eq!(fx.len(), 1, "click on a variant cell did not add the effect");
    assert_eq!(
        format!("{:?}", fx[0]),
        format!("{:?}", heavy.1),
        "something other than the variant was added (a template?)"
    );
    // the popup closed by a CHOICE (an explicit ui.close), rather than staying hanging
    assert!(h.query_by_label(&heavy.0).is_none(), "after the choice the popup stayed open");
}

/// A verb is an operation without which an entity becomes a dead end: you create it and
/// live with it.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Verb {
    Create,
    Rename,
    Delete,
    /// Open the CONTENTS or the properties: the FX window for an event, the editor for a
    /// morpher, the view window for a transition, entering the inside of a nested reel (R.50).
    ///
    /// It was introduced because without it “enter the reel” had nowhere to be recorded,
    /// and entering is the only thing for which a nested reel differs from a clip.
    Open,
}

/// How the verb is REACHABLE.
enum Reach {
    /// The context-menu item of the entity with such a caption.
    Menu(String),
    /// The entity has no verb BY ITS NATURE. The reason is mandatory and
    /// is checked for length: a bare “no” without explanation is not accepted.
    Absent(&'static str),
    /// It is reachable not by the menu but by a gesture or a window — and this is proven by the NAMED
    /// test. A reference is mandatory: without it “somewhere over there” turns into
    /// an excuse, just like a prose checklist.
    Elsewhere(&'static str),
}

/// The ONLY table “entity → verbs”. The `match` is exhaustive:
/// a new timeline entity will not compile until its row is filled in.
fn verbs(e: crate::timeline::TlEntity) -> Vec<(Verb, Reach)> {
    use crate::i18n::{k, tr};
    use crate::timeline::TlEntity as E;
    let menu = |s: &str| Reach::Menu(s.to_string());
    match e {
        E::Clip => vec![
            (Verb::Create, Reach::Elsewhere("media bin, t99; insertion, t205")),
            (Verb::Rename, Reach::Absent("the event has no name — the label is the media name")),
            (Verb::Delete, menu(tr(k::tl::menu::DELETE))),
            (Verb::Open, menu(tr(k::tl::menu::FX))),
        ],
        E::Generator => vec![
            (
                Verb::Create,
                Reach::Elsewhere(
                    "“Generator” submenu — in the MAIN menu and in the bin background menu, one \
                     body for both entries; it places both the media and the clip under the cursor in one \
                     history step, t512/t560",
                ),
            ),
            (
                Verb::Rename,
                Reach::Absent(
                    "the generator has no name: the label is its KIND, and the kind is changed \
                     by the picker in the parameters window",
                ),
            ),
            (Verb::Delete, menu(tr(k::tl::menu::DELETE))),
            (Verb::Open, menu(tr(k::tl::menu::GEN_PARAMS))),
        ],
        E::Nest => vec![
            (Verb::Create, menu(tr(k::tl::menu::COLLAPSE))),
            (Verb::Rename, menu(tr(k::tl::menu::NEST_RENAME))),
            (Verb::Delete, menu(tr(k::tl::menu::DELETE))),
            (Verb::Open, menu(tr(k::tl::menu::NEST_ENTER))),
        ],
        E::Marker => vec![
            (
                Verb::Create,
                Reach::Elsewhere("M gesture and the MARKER_HERE item in the empty-place menu, t95/t170"),
            ),
            (Verb::Rename, menu(tr(k::tl::menu::RENAME))),
            (Verb::Delete, menu(tr(k::tl::menu::REMOVE_MARKER))),
            (
                Verb::Open,
                Reach::Elsewhere(
                    "double click on the range-marker strip makes a region from it, t206",
                ),
            ),
        ],
        E::Transition => vec![
            (
                Verb::Create,
                Reach::Elsewhere(
                    "event menu: TRANSITION_NEXT/TRANSITION_PREV with the neighbor, \
                     FADE_IN/FADE_OUT at a free edge; the corner gesture, t173",
                ),
            ),
            (Verb::Rename, Reach::Absent("the transition is unnamed: it sits between events, its “name” is its kind")),
            (Verb::Delete, menu(tr(k::tl::menu::REMOVE_TRANSITION))),
            (Verb::Open, menu(tr(k::tl::menu::TRANSITION_PROPS))),
        ],
        E::Area => vec![
            (Verb::Create, Reach::Elsewhere("SAVE_AREA item of the empty-place menu")),
            (Verb::Rename, menu(tr(k::tl::menu::RENAME))),
            (Verb::Delete, menu(tr(k::tl::menu::DELETE))),
            (
                Verb::Open,
                Reach::Absent("the area has no content: it is a name, a time and a set of tracks"),
            ),
        ],
        E::Morpher => vec![
            (
                Verb::Create,
                Reach::Elsewhere(
                    "ADD_MORPHER item in the empty-place menu; on the track — \
                                  the Create verb of MorphLane itself",
                ),
            ),
            (Verb::Rename, Reach::Absent("the morpher is unnamed: it is a layer of edits, not an object")),
            (Verb::Delete, menu(tr(k::tl::menu::REMOVE_MORPHER))),
            (Verb::Open, menu(tr(k::tl::menu::MORPH_EDITOR))),
        ],
        E::Camera => vec![
            (Verb::Create, Reach::Elsewhere("ADD_CAMERA_HERE item in the camera track menu")),
            (Verb::Rename, Reach::Elsewhere("name field in the camera window, t231b")),
            (Verb::Delete, menu(tr(k::tl::menu::DELETE))),
            (Verb::Open, menu(tr(k::cam::PROPS))),
        ],
        // The Create track — “put your own element here”: an event can only go into the bin,
        // while a morpher and a camera are placed FROM THE TRACK MENU.
        // The asymmetry of these three rows was the complaint of item 2 of R.38.
        E::ClipLane => vec![
            (Verb::Create, Reach::Elsewhere("the media bin places events by dragging, t99")),
            (Verb::Rename, menu(tr(k::tl::lane::RENAME))),
            (Verb::Delete, menu(tr(k::tl::lane::DELETE))),
            (Verb::Open, menu(tr(k::track::MENU_PROPS))),
        ],
        E::MorphLane => vec![
            (Verb::Create, menu(tr(k::tl::lane::ADD_MORPHER_HERE))),
            (Verb::Rename, menu(tr(k::tl::lane::RENAME))),
            (Verb::Delete, menu(tr(k::tl::lane::DELETE))),
            (Verb::Open, menu(tr(k::track::MENU_PROPS))),
        ],
        E::CameraLane => vec![
            (Verb::Create, menu(tr(k::tl::lane::ADD_CAMERA_HERE))),
            (Verb::Rename, menu(tr(k::tl::lane::RENAME))),
            (Verb::Delete, menu(tr(k::tl::lane::DELETE))),
            (Verb::Open, menu(tr(k::track::MENU_PROPS))),
        ],
        E::Region => vec![
            (Verb::Create, Reach::Elsewhere("drag on the ruler from an empty place, t96")),
            (Verb::Rename, Reach::Absent("region is unnamed; a named one is an area")),
            (Verb::Delete, menu(tr(k::tl::menu::REGION_CLEAR))),
            (
                Verb::Open,
                Reach::Absent("a region is two edges on the ruler, it has no content"),
            ),
        ],
    }
}

/// The text drawn in one frame: what was asked to be drawn, what was actually drawn,
/// how many rows it took.
///
/// One must look at the GALLERY itself, not at accesskit: a button’s accessibility label
/// is taken from the source text and never contains an ellipsis, so “truncated or wrapped”
/// cannot be told apart by it.
#[derive(Clone)]
#[derive(Debug)]
pub(crate) struct PaintedText {
    pub src: String,
    pub drawn: String,
    pub rows: usize,
    pub elided: bool,
    pub rect: egui::Rect,
}

fn collect_texts(shape: &egui::epaint::Shape, out: &mut Vec<PaintedText>) {
    use egui::epaint::Shape;
    match shape {
        Shape::Vec(v) => v.iter().for_each(|s| collect_texts(s, out)),
        Shape::Text(t) => {
            let g = &t.galley;
            out.push(PaintedText {
                src: g.text().to_string(),
                drawn: g.rows.iter().map(|r| r.row.text()).collect::<Vec<_>>().join(""),
                rows: g.rows.len(),
                elided: g.elided,
                rect: g.rect.translate(t.pos.to_vec2()),
            });
        }
        _ => {}
    }
}

/// Drawn LINES (R.67): polylines and segments from the frame’s list of shapes —
/// what the person sees on the graph; claims about the curve’s drawing
/// are made from them, not from the model (lesson of t698).
pub(crate) fn painted_lines(h: &egui_kittest::Harness<'_, crate::app::KtApp>) -> Vec<Vec<egui::Pos2>> {
    fn walk(shape: &egui::epaint::Shape, out: &mut Vec<Vec<egui::Pos2>>) {
        use egui::epaint::Shape;
        match shape {
            Shape::Vec(v) => v.iter().for_each(|s| walk(s, out)),
            Shape::LineSegment { points, .. } => out.push(points.to_vec()),
            Shape::Path(p) => out.push(p.points.clone()),
            _ => {}
        }
    }
    let mut out = Vec::new();
    for cs in &h.output().shapes {
        walk(&cs.shape, &mut out);
    }
    out
}

pub(crate) fn painted_texts(h: &egui_kittest::Harness<'_, crate::app::KtApp>) -> Vec<PaintedText> {
    let mut out = Vec::new();
    for cs in &h.output().shapes {
        collect_texts(&cs.shape, &mut out);
    }
    out
}

/// The picker gallery on a clip of the given kind: open the FX window, expand
/// the picker and (optionally) filter by search — a gallery of 27 rows does not fit
/// in the scroll entirely, and the needed row may be BELOW the fold.
fn picker_harness(
    kind: kt_model::ClipKind,
    query: Option<&str>,
) -> egui_kittest::Harness<'static, crate::app::KtApp> {
    use egui_kittest::kittest::Queryable;
    use kt_model::*;

    crate::i18n::set_lang(crate::i18n::Lang::Ru);
    let mut h = crate::layout_tests::harness();
    let app = h.state_mut();
    let mut p = app.model.project().clone();
    p.media.push(MediaRef::new(MediaId(1), "synth:ramp"));
    p.clips.push(ClipEvent {
        role: None, holds: Vec::new(),
        trackers: Vec::new(),
        r#gen: None,
        gen_auto: Vec::new(),
        gen_source: None,
        overrides: Vec::new(),
        geometry: Default::default(),
        geometry_pos: 0,
        geometry_auto: Vec::new(),
        masks: Default::default(),
        id: ClipId(1),
        link_group: None,
        kind,
        lane: 0,
        start: kt_time::Tick(0),
        duration: kt_time::Tick(90_000),
        source_in: kt_time::Tick(0),
        media: MediaId(1),
        gain_db: 0.0,
        reversed: false,
        fx: vec![],
        fx_bypass: vec![],
        fx_auto: vec![],
        opacity: 1.0,
        fx_off: false,
        fx_in: Vec::new(),
    });
    p.validate().unwrap();
    app.model = kt_model::TimelineModel::new(p);
    app.open_fx_editor(ClipId(1));
    h.step();
    h.step();
    let add = crate::i18n::tr(crate::i18n::k::fxreg::ADD).to_string();
    h.get_by_label(&add).click();
    h.step();
    h.step();
    if let Some(q) = query {
        h.event(egui::Event::Text(q.into()));
        h.step();
        h.step();
    }
    h
}

/// Test 551 (R.54, item 433): the STRENGTH AXIS of a cell.
///
/// It asserts what the person does: pressed on a cell, moved sideways,
/// released — and the event carries NOT the named variant, but what they
/// saw under the cursor. And the converse, no less important: pressed and released without
/// moving — exactly the named variant stands (rule t254, otherwise “Tight”
/// would stop being reachable).
#[test]
fn t551_strength_axis_lands_between_variants() {
    use egui_kittest::kittest::Queryable;

    // the language is set EXPLICITLY and BEFORE the names are read: `tr` lives in the thread’s TLS, and the harness
    // sets the language only inside itself — the caption would be computed in English
    // while a Russian one would be looked up
    crate::i18n::set_lang(crate::i18n::Lang::Ru);
    let e =
        crate::fx_registry::registry().iter().find(|e| e.name == "Blur").expect("Blur in the registry");
    let soft = e.variants[0].fx.get_param("radius").unwrap();
    let heavy = e.variants[1].fx.get_param("radius").unwrap();
    let label_heavy = format!("{} {}", e.name, crate::i18n::tr(e.variants[1].name));

    // --- (a) a click without movement gives EXACTLY the variant -------------------
    let mut h = picker_harness(kt_model::ClipKind::Video, Some("blur"));
    h.get_by_label(&label_heavy).click();
    h.step();
    h.step();
    let fx = h.state().model.project().clips[0].fx.clone();
    assert_eq!(fx.len(), 1);
    assert_eq!(fx[0].get_param("radius"), Some(heavy), "click stopped giving the variant itself");

    // --- (b) a drag to the LEFT gives a mix with the neighbour on the left ---------------
    // the neighbouring point of the row to the left of “Tight” is “Soft”; we drag by half a
    // cell, that is, roughly midway between them
    let mut h = picker_harness(kt_model::ClipKind::Video, Some("blur"));
    let cell = h.get_by_label(&label_heavy).rect();
    let c = cell.center();
    h.drag_at(c);
    h.step();
    // egui’s drag threshold: first a small shift, then to the target (the same three-step
    // idiom as in all drag tests of the repository)
    h.hover_at(egui::pos2(c.x - 8.0, c.y));
    h.step();
    let target = egui::pos2(c.x - crate::fx_registry::CELL_DRAW_W / 2.0, c.y);
    h.hover_at(target);
    h.step();
    h.drop_at(target);
    h.step();
    h.step();

    let fx = h.state().model.project().clips[0].fx.clone();
    assert_eq!(fx.len(), 1, "wiring did not add the effect");
    let got = fx[0].get_param("radius").expect("radius");
    assert!(
        got > soft && got < heavy,
        "axis did not work: radius {got} must lie BETWEEN {soft} and {heavy}"
    );
    // the axis is quantized, not “as many pixels — as many values”
    let (j, tt) = crate::fx_registry::axis_at(1, -crate::fx_registry::CELL_DRAW_W / 2.0, 4);
    assert_eq!((j, tt), (1, 0.5), "midpoint between neighbors is computed differently");
}

/// Pure arithmetic of the axis: the edges stop, the centre of a cell is the variant itself.
#[test]
fn t551b_axis_math_clamps_and_snaps() {
    use crate::fx_registry::{CELL_DRAW_W, axis_at};
    // the row: [template, v0, v1, v2] — four points, cell i stands at i + 1
    let n = 4;
    // the centre of its own cell = the point itself (fraction 0 there)
    assert_eq!(axis_at(0, 0.0, n), (1, 0.0));
    assert_eq!(axis_at(1, 0.0, n), (2, 0.0));
    // a small hand tremor does not shift the value (axis quantization)
    assert_eq!(axis_at(1, 3.0, n), (2, 0.0));
    assert_eq!(axis_at(1, -3.0, n), (2, 0.0));
    // a cell to the left — the previous point of the row
    assert_eq!(axis_at(1, -CELL_DRAW_W, n), (1, 0.0));
    // you cannot go further left than the TEMPLATE: the row stops
    assert_eq!(axis_at(0, -10.0 * CELL_DRAW_W, n), (0, 0.0));
    // and further right than the last point too
    assert_eq!(axis_at(2, 10.0 * CELL_DRAW_W, n), (n - 2, 1.0));
    // a half-cell is exactly half of the fraction
    assert_eq!(axis_at(0, CELL_DRAW_W / 2.0, n), (1, 0.5));
}

/// Test 548 (R.54, item 431): the gallery layout.
///
/// Four assertions, and all are about what is VISIBLE: a cell’s caption is truncated
/// (not wrapped and not spilling out), the category heading is printed ONCE,
/// the gallery’s width does not depend on what is typed in the search, and in the audio picker
/// there are no cells at all.
#[test]
fn t548_gallery_layout_is_stable_and_elided() {
    use egui_kittest::kittest::Queryable;

    // ---- (a) the cell caption is truncated, not spreading it ---------------
    let h = picker_harness(kt_model::ClipKind::Video, Some("aberration"));
    let texts = painted_texts(&h);
    let cells: Vec<&PaintedText> = texts
        .iter()
        .filter(|t| {
            crate::fx_registry::registry()
                .iter()
                .flat_map(|e| e.variants.iter())
                .any(|v| crate::i18n::tr(v.name) == t.src)
        })
        .collect();
    assert!(!cells.is_empty(), "cell labels are not drawn at all");
    for c in &cells {
        assert_eq!(c.rows, 1, "label “{}” wrapped onto {} lines", c.src, c.rows);
        assert!(
            c.rect.width() <= crate::fx_registry::CELL_DRAW_W + 1.0,
            "label “{}” is wider than the cell: {} px",
            c.src,
            c.rect.width()
        );
    }

    // ---- (b) the category heading — ONCE --------------------------
    // The registry is sorted by meaning, and categories repeat in it:
    // “Stylization” was printed five times, “Blur” three times. Grouping at
    // drawing must collapse this.
    let h2 = picker_harness(kt_model::ClipKind::Video, None);
    for cat in [
        crate::i18n::k::fxreg::cat::STYLE,
        crate::i18n::k::fxreg::cat::BLUR,
        crate::i18n::k::fxreg::cat::THREE_D,
        crate::i18n::k::fxreg::cat::GEOMETRY,
    ] {
        let name = crate::i18n::tr(cat);
        let n = painted_texts(&h2).iter().filter(|t| t.src == name).count();
        assert!(n <= 1, "category heading “{name}” was printed {n} times");
    }

    // ---- (c) the gallery content neither spills out nor jumps --------------
    // “Nothing jumps” (rule 3) and “the text fits” (rule 7):
    // the row of cells must WRAP inside the declared width, and
    // what is typed in the search has no right to move the gallery.
    let content_box = |h: &egui_kittest::Harness<'_, crate::app::KtApp>| -> egui::Rect {
        let mut r = egui::Rect::NOTHING;
        for e in crate::fx_registry::registry().iter().filter(|e| e.video) {
            if let Some(n) = h.query_by_label(e.name) {
                r = r.union(n.rect());
            }
            for v in &e.variants {
                let l = format!("{} {}", e.name, crate::i18n::tr(v.name));
                if let Some(n) = h.query_by_label(&l) {
                    r = r.union(n.rect());
                }
            }
        }
        r
    };
    let wide = content_box(&h2);
    let narrow = content_box(&h);
    // the declared width is the popup's own (windows-fill-their-area: it follows the host
    // window, never narrower than GALLERY_W) — and typing must not change it
    let popup = |h: &egui_kittest::Harness<'_, crate::app::KtApp>| -> egui::Rect {
        h.ctx.data(|d| d.get_temp::<egui::Rect>(crate::fx_registry::popup_id())).expect("the picker is open")
    };
    let (pw, pn) = (popup(&h2), popup(&h));
    assert!(pw.width() >= crate::fx_registry::GALLERY_W, "the picker is narrower than its floor: {pw:?}");
    assert!(
        (pw.width() - pn.width()).abs() <= 1.0,
        "typing changed the picker's width: {} versus {}",
        pw.width(),
        pn.width()
    );
    assert!(
        wide.width() <= pw.width(),
        "gallery content is wider than the declared width: {} px versus {}",
        wide.width(),
        pw.width()
    );
    assert!(
        (wide.left() - narrow.left()).abs() <= 1.0,
        "gallery drifted from the request: left edge {} versus {}",
        wide.left(),
        narrow.left()
    );

    // ---- (d) the audio picker has no pictures ----------------------------
    let ha = picker_harness(kt_model::ClipKind::Audio, None);
    assert!(ha.query_by_label("Gain").is_some(), "audio list was not drawn");
    for l in crate::fx_registry::registry()
        .iter()
        .flat_map(|e| e.variants.iter().map(|v| format!("{} {}", e.name, crate::i18n::tr(v.name))))
    {
        assert!(
            ha.query_by_label(&l).is_none(),
            "audio picker contains cell “{l}”: the sound thumbnail cannot be drawn"
        );
    }
}

/// Test 255 (R.38 items 7–8): a long name is truncated, not spreading the strip.
///
/// The complaints, verbatim: “if in a Source crumb you specify a source with a long name
/// — the whole chain flies apart along the length” and “also if you pile up many
/// crumbs — the last label runs into the edge”.
///
/// The chain strip lives in `horizontal_wrapped`, which sets
/// `TextWrapMode::Wrap`: the label wraps INSIDE ITSELF, and since the
/// file name has no spaces — letter by letter. That is what “flies apart” is.
/// Rule 7 of the checklist requires the opposite: measure and truncate.
/// The morpher chain strip with a source named `file`: the vertical
/// spread of its labels and the name labels themselves.
fn strip_metrics(file: &str) -> (f32, Vec<PaintedText>) {
    crate::plugins::install();
    use kt_model::*;

    let mut h = crate::layout_tests::harness();
    let app = h.state_mut();
    let mut p = app.model.project().clone();
    p.media.push(MediaRef::new(MediaId(1), "synth:ramp"));
    p.media.push(MediaRef::new(MediaId(2), format!("/tmp/{file}")));
    p.clips.push(ClipEvent {
        role: None, holds: Vec::new(),
        trackers: Vec::new(),
        r#gen: None,
        gen_auto: Vec::new(),
        gen_source: None,
        overrides: Vec::new(),
        geometry: Default::default(),
        geometry_pos: 0,
        geometry_auto: Vec::new(),
        masks: Default::default(),
        id: ClipId(1),
        link_group: None,
        kind: ClipKind::Video,
        lane: 0,
        start: kt_time::Tick(0),
        duration: kt_time::Tick(90_000),
        source_in: kt_time::Tick(0),
        media: MediaId(1),
        gain_db: 0.0,
        reversed: false,
        fx: vec![],
        fx_bypass: vec![],
        fx_auto: vec![],
        opacity: 1.0,
        fx_off: false,
        fx_in: Vec::new(),
    });
    p.validate().unwrap();
    app.model = kt_model::TimelineModel::new(p);
    app.add_morph_layer();
    h.step();
    h.step();

    let app = h.state_mut();
    let mut ev = app.model.project().morphers[0].clone();
    ev.patch.media = Some(MediaId(2));
    ev.patch.video_fx = vec![
        FxInstance::blur(8),
        kt_model::FxInstance::plugin_with("mirror", &[1.0, 0.0]).unwrap(),
        FxInstance::edges(64),
    ];
    assert!(app.apply(Command::SetMorpher(ev)));
    h.step();
    h.step();

    let texts = painted_texts(&h);
    let want_src = crate::tf!(crate::i18n::k::mrph::SRC_SLOT, file.to_string());
    let names: Vec<&PaintedText> = texts
        .iter()
        .filter(|t| {
            t.src == want_src
                || t.src == crate::fx_editor::fx_display_name(&FxInstance::blur(8))
                || t.src == crate::fx_editor::fx_display_name(&FxInstance::edges(64))
        })
        .collect();
    assert!(names.len() >= 3, "the strip must have the head and the effect slots: {}", names.len());
    let top = names.iter().fold(f32::MAX, |a, t| a.min(t.rect.top()));
    let bot = names.iter().fold(f32::MIN, |a, t| a.max(t.rect.bottom()));
    let heads =
        texts.iter().filter(|t| t.src == want_src).map(|t| PaintedText { ..t.clone() }).collect();
    (bot - top, heads)
}

/// Test 255 (R.38 items 7–8): a long name is truncated, not spreading the strip.
///
/// The complaints, verbatim: “if in a Source crumb you specify a source with a long name
/// — the whole chain flies apart along the length” and “also if you pile up many
/// crumbs — the last label runs into the edge”.
///
/// The strip lives in `horizontal_wrapped`, which sets `TextWrapMode::Wrap`:
/// the label wrapped INSIDE ITSELF, and since the file name has no
/// spaces — letter by letter. Rule 7 of the checklist requires the opposite: measure and
/// truncate. Moving a crumb WHOLE onto the next row is legitimate at this point —
/// it is illegal to stretch the strip vertically with a name.
#[test]
fn t255_long_name_is_elided_not_wrapped() {
    let long = format!("{}.mov", "VeryLongSourceName".repeat(8));
    let (h_short, _) = strip_metrics("clip.mov");
    let (h_long, heads) = strip_metrics(&long);

    assert!(!heads.is_empty(), "label with the source name must be drawn");
    // BOTH places where the name is drawn (the source field and the strip head)
    for t in &heads {
        assert_eq!(
            t.rows, 1,
            "source name wrapped onto {} line(s) — it must be TRUNCATED, not \
             broken letter by letter (rule 7 of the checklist: measure and decide, \
             do not hope that the name is short)",
            t.rows
        );
        assert!(
            t.elided && t.drawn.ends_with('…'),
            "name is drawn in full, without truncation or ellipsis: {:?}",
            t.drawn
        );
    }

    assert!(
        h_long <= h_short + 1.0,
        "chain strip grew from {h_short:.0} px to {h_long:.0} px only because the source \
         has a long name — “the whole chain flies apart by length”. The name must be \
         truncated by width, not stretch the strip"
    );
    // the shared helper itself draws the name: one row of some width, short or long (spec-features' B1 on bb6e4fdf:
    // `max_rows: 0` laid out an EMPTY galley, and every slot, picker, morpher and track name drew nothing)
    let ctx = egui::Context::default();
    ctx.run_ui(egui::RawInput::default(), |ui| {
        for name in ["clip.mov", long.as_str()] {
            let egui::WidgetText::Galley(g) = crate::widgets::elided_name(ui, name, egui::Color32::WHITE, false) else {
                panic!("elided_name gives a laid-out galley")
            };
            assert_eq!(g.rows.len(), 1, "“{name}”: {} rows", g.rows.len());
            assert!(g.size().x > 10.0 && !g.text().is_empty(), "“{name}” is drawn as nothing: {:?}", g.size());
        }
    })
    .textures_delta
    .clear();
}

/// Test 254b: `dnd_drag_source` is forbidden throughout the application.
///
/// One line closes a CLASS, not a single widget: any future
/// `dnd_drag_source` around a clickable element will again silently kill the click.
#[test]
fn t254b_no_dnd_drag_source_over_clickables() {
    // no comments: the explanation of WHY it is no longer written this way itself
    // contains this word — and the test would catch its own documentation
    let bad: Vec<String> = crate::font_tests::sources()
        .into_iter()
        .filter(|(_, s)| strip_comments(s).contains("dnd_drag_source"))
        .map(|(f, _)| f)
        .collect();
    assert!(
        bad.is_empty(),
        "{bad:?}: ui.dnd_drag_source places a Sense::drag() rectangle ON TOP of its \
         content (egui 0.36) and kills the click on it — hit_test returns click:None. \
         The repository idiom: one interaction with Sense::click_and_drag(), \
         drag_started() starts the drag, clicked() selects"
    );
}

/// Test 273 (R.39): arithmetic over `source_in` outside ONE rule does not exist.
///
/// The trigger: the comment above `clip_slice` promised “the rule of slices is ONE for the whole
/// project”, while the linear formula had been written out by hand in six more places —
/// so the repair of `Split` fixed neither the trims, nor punch-out, nor the crop
/// of a copied block. The same trick as t252 for orphaned commands:
/// a promise that cannot be checked stops being kept.
#[test]
fn t273_source_in_arithmetic_lives_in_one_place() {
    let root = workspace_root();
    // where the rule is and its place: the function itself and its helpers
    const HOME: &str = "libs/kt-model/src/project.rs";
    let mut bad: Vec<String> = Vec::new();
    for rel in ["libs/kt-model/src/model.rs", "libs/kt-model/src/ops.rs", HOME] {
        let src = strip_comments(&std::fs::read_to_string(root.join(rel)).expect(rel));
        for (n, line) in src.lines().enumerate() {
            // assigning source_in from an expression involving itself —
            // that is exactly “a slice’s own formula”.
            let t = line.trim();
            let assigns = t.contains("source_in =") || t.contains("source_in +=");
            if !assigns {
                continue;
            }
            // in the rule’s home such lines are legitimate
            if rel == HOME {
                continue;
            }
            bad.push(format!("{rel}:{}: {t}", n + 1));
        }
    }
    assert!(
        bad.is_empty(),
        "the material entry point of a slice is counted OUTSIDE the single rule \
         (`clip_slice`/`slice_source_in` in {HOME}). On a stretched clip its own formula \
         drifts, and fixing one gesture does not fix the neighbors — exactly how Split, trims, \
         punch-out and crop drifted apart before R.39:\n  {}",
        bad.join("\n  ")
    );
}

/// Test 426b (R.50): the search for a source FROM A CLIP lives in one home.
///
/// The reason — the price we knowingly pay for the chosen carrier of the reference.
/// The address of a nested reel lies in ONE space with the `MediaId` of files, but
/// a reel has no `MediaRef`: its body lives in `Project.sequences`. So code
/// asking `project.media` about `clip.media` gets `None` for a nested reel —
/// and that is not a refusal but SILENT wrong work: the watchdog would tint the
/// nested reel with the offline tint, `IndexService` would try to build peaks for it with
/// ffmpeg, and the command would refuse with “media not found”.
///
/// Exactly one thing is allowed: `Project::source()`. Iterating over `project.media` on its own
/// is legitimate (the bin, the paths dialog, assembling the path map — they really are about
/// FILES); comparing an element of that iteration with the clip’s `media` field is forbidden.
///
/// Widened after the loudness window named a reel instance “#id” (its `media` taken into a local
/// first, then looked up by id — the line had no `.media)` for the guard to see): an id lookup over
/// `media` is `Project::file()` (a question about a FILE) or `Project::source()` (a question from an
/// event), never a hand-written search; and `file()` asked with an event's `media` is the same
/// bypass. Lookups by path stay: they are about files by construction.
#[test]
fn t426b_media_lookup_from_a_clip_lives_in_one_place() {
    let root = workspace_root();
    // the rule’s home — `Project::source()` itself and its neighbours in the same file
    const HOME: &str = "libs/kt-model/src/project.rs";
    let mut bad: Vec<String> = Vec::new();
    let mut files: Vec<String> = Vec::new();
    for dir in ["libs", "apps"] {
        collect_rs(&root.join(dir), &mut files);
    }
    for rel in files {
        if rel == HOME || rel.contains("/tests/") || rel.ends_with("_tests.rs") {
            continue;
        }
        let src = strip_comments(&std::fs::read_to_string(root.join(&rel)).expect(&rel));
        for (n, line) in src.lines().enumerate() {
            let t = line.trim();
            // a hand-written id lookup over the media list (`clipboard_media` and the like are other lists)
            let raw = [".media.iter()", ".media.iter_mut()"].iter().any(|h| t.contains(h))
                && [".find(|", ".any(|", ".position(|"].iter().any(|h| t.contains(h))
                && t.contains(".id ==");
            // the file verb asked with an event's `media`: a reel reads as a missing file
            let file_from_clip = (t.contains(".file(") || t.contains(".file_mut(")) && t.contains(".media)");
            // “compared with the `media` field of some event” — that is exactly
            // the search FROM A CLIP.
            let from_clip = t.contains("media.iter()")
                && (t.contains(".media)") || t.contains(".media {") || t.contains("== c.media") || t.contains("== clip.media"));
            if raw || file_from_clip || from_clip {
                bad.push(format!("{rel}:{}: {t}", n + 1));
            }
        }
    }
    assert!(
        bad.is_empty(),
        "the event’s source is looked up in `project.media` bypassing the single home          (`Project::source()` in {HOME}; a question about a file asks `Project::file()`). A nested sequence’s `MediaRef` has none:          such a lookup returns None and silently turns the nested item into “offline media” —          not one refusal, not one error, just wrong work:\n  {}",
        bad.join("\n  ")
    );
}

/// Test 456b (R.50, B1): the DOCUMENT goes outward, not the working view.
///
/// Standing inside a reel, `model.project()` gives ITS contents in place of
/// the root — the whole interface, which knows nothing about nested reels, rests on this.
/// But the player, the file and the export need the document: to hand them the working view
/// would mean writing to disk a project whose root and reel contents had swapped
/// places. A person would notice this only at the next opening —
/// exactly the class of silent loss of work because of which R.49 was created.
#[test]
fn t456b_only_the_document_leaves_the_model() {
    let root = workspace_root();
    let mut bad: Vec<String> = Vec::new();
    for (file, src) in production_corpus() {
        if !file.contains("kt-app") && !file.ends_with(".rs") {
            continue;
        }
        let _ = &root;
        for (n, line) in src.lines().enumerate() {
            let t = line.trim();
            // in one line: “hand outward” and “working view”
            let out = t.contains("set_project(")
                || t.contains("save_project(")
                || t.contains("render_raw_video")
                || t.contains("ExportBackends");
            if out && t.contains("model.project()") {
                bad.push(format!("{file}:{}: {t}", n + 1));
            }
        }
    }
    assert!(
        bad.is_empty(),
        "outward (to the player, to a file, to export) goes the WORKING VIEW instead of the document. \
         Standing inside a reel it keeps the reel’s content in the root’s place — writing that \
         would swap the root and the reel on disk. The fix is `model.document()` \
         (and for offline counting by what is at hand — `model.reel_document()`):\n  {}",
        bad.join("\n  ")
    );
}

/// Test 554 (R.55, C1): what the player plays is decided in ONE place.
///
/// t456b guards that the working view does not go outward. That is not enough: until
/// R.55 eight places each wrote `set_project(model.document())` on their own,
/// and “a reel plays inside the reel” would hold only until the first edit —
/// `apply_batch` would at once return the root to the player, and the defect would come back
/// unnoticed, because it leaves no visible trace (the sound is simply wrong).
///
/// Therefore direct forms are forbidden altogether: the source of what plays is
/// `KtApp::player_project()`, and it is the only one.
#[test]
fn t554_only_one_place_decides_what_plays() {
    let mut bad: Vec<String> = Vec::new();
    for (file, src) in production_corpus() {
        if !file.contains("kt-app") {
            continue;
        }
        for (n, line) in src.lines().enumerate() {
            let t = line.trim();
            let direct = t.contains("set_project(self.model.document())")
                || t.contains("set_project(self.model.reel_document())")
                || t.contains("set_project(self.model.project())");
            if direct {
                bad.push(format!("{file}:{}: {t}", n + 1));
            }
        }
    }
    assert!(
        bad.is_empty(),
        "the player receives the project bypassing `player_project()`. Standing inside a reel, \
         the REEL must be what plays, and that must be decided in one place — otherwise the first \
         edit will return the root to the player, and only the user will hear it:\n  {}",
        bad.join("\n  ")
    );
    // self-check of the scan: the decision point itself must exist and
    // be exactly one (otherwise the test is green on an empty set)
    let src = std::fs::read_to_string(workspace_root().join("apps/kt-app/src/app.rs"))
        .expect("no app.rs");
    assert_eq!(
        src.matches("fn player_project(").count(),
        1,
        "the decision point “what plays” has either vanished or multiplied — \
         the prohibition above has stopped meaning anything"
    );
}

/// Test 560 (R.55, C4 claim 8; rewritten by generators-placement-and-audio — the owner's decision,
/// kkt-26.11.01 item 4 and answer p.2: "WHY THE HELL LEAVE IT IN FILE?!").
///
/// "Create a generator" lives in Edit, in a clip track's right-click menu and in the bin's
/// background menu — and NOT in File. All three entries call the one menu body: no entry builds
/// its own list of kinds (rule 17), so a new kind reaches every entry by itself.
#[test]
fn t560_generator_is_reachable_from_the_main_menu() {
    let root = workspace_root();
    let read = |f: &str| std::fs::read_to_string(root.join(f)).unwrap_or_else(|_| panic!("no {f}"));
    let toolbar = read("apps/kt-app/src/toolbar.rs");
    // the bodies of the two root menus, cut by their titles
    let body = |title: &str, next: &str| -> String {
        let a = toolbar.find(title).unwrap_or_else(|| panic!("no {title} menu"));
        let b = toolbar[a..].find(next).map_or(toolbar.len(), |n| a + n);
        toolbar[a..b].to_string()
    };
    let file = body("tr(k::menu::file::TITLE)", "tr(k::menu::edit::TITLE)");
    let edit = body("tr(k::menu::edit::TITLE)", "tr(k::menu::view::TITLE)");
    assert!(
        !file.contains("gen_ui::generator_item"),
        "File offers “Create a generator” again — the owner moved it out (kkt-26.11.01 item 4)"
    );
    // ONE plain item on Edit and the bin too since kkt-26.11.20 A1 (one item, by the track): the
    // kind by the selected track, the window's gallery changes it
    assert!(edit.contains("gen_ui::generator_item(ui)"), "the Edit menu has no “Create a generator…” item");
    let timeline = read("apps/kt-app/src/timeline.rs");
    // a track's right-click item is ONE plain item since generator-from-track (`v26.10` G1, the
    // owner: "I see no point in dropdown menus enumerating all the kinds"): it creates the
    // track's first kind and the window's gallery changes it
    assert!(
        timeline.contains("gen_ui::generator_item_for(ui, kind)"),
        "a clip track's right-click menu has no “Create a generator…” item"
    );
    let bin = read("apps/kt-app/src/bin_panel.rs");
    assert!(
        bin.contains("gen_ui::generator_item(ui)"),
        "the bin menu builds its own list of kinds — if they diverged, a new kind would appear \
         in one entry and not in the other (rule 17)"
    );
    // The MENU builds the list of kinds in exactly one file. The entrances must not have
    // their own enumeration: a new kind would land in one menu and miss the
    // other (`GeneratorKind::all()` legitimately also lives in the generator window —
    // there it is the kind picker and width measurement, not a menu).
    for (name, src) in [("toolbar.rs", &toolbar), ("bin_panel.rs", &bin), ("timeline.rs", &timeline)] {
        assert!(
            !src.contains("GeneratorKind::all()"),
            "{name} enumerates the generator kinds on its own — the list of kinds must be \
             one for all entries (rule 17)"
        );
    }
}

/// A recursive walk of `.rs` files with paths relative to the workspace root.
fn collect_rs(dir: &std::path::Path, out: &mut Vec<String>) {
    let root = workspace_root();
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        let p = e.path();
        if p.is_dir() {
            if p.file_name().is_some_and(|n| n == "target" || n == "vendor") {
                continue;
            }
            collect_rs(&p, out);
        } else if p.extension().is_some_and(|x| x == "rs")
            && let Ok(rel) = p.strip_prefix(&root)
        {
            // one separator on every OS: the guards compare against `libs/…` paths
            out.push(rel.to_string_lossy().replace('\\', "/"));
        }
    }
}

// ---- RIGHT-CLICK IN THE PANELS (R.49, wave B) ---------------------------------

/// The verb of a panel object — what the person wants to do with it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum PanelVerb {
    /// The right button responds at all.
    Menu,
    /// At least one ACTION in this menu, not just the header.
    Act,
}

/// The ONLY table “panel entity → what the right button answers with”.
/// The `match` is exhaustive: a new panel entity will not compile until
/// its row is filled in.
fn panel_verbs(e: crate::ctx_menu::PanelEntity) -> Vec<(PanelVerb, &'static str)> {
    use crate::ctx_menu::PanelEntity as P;
    match e {
        P::FxSlot => vec![
            (PanelVerb::Menu, "right click on a chain slot opens its menu"),
            (PanelVerb::Act, "enable or disable the slot, remove the slot from the chain"),
        ],
        P::FxHead => vec![
            (PanelVerb::Menu, "right click on the pinned chain head opens the menu"),
            (PanelVerb::Act, "enable or disable the morpher layer source"),
        ],
        P::CurveKey => vec![
            (PanelVerb::Menu, "right click on a key of the automation curve opens the menu"),
            (
                PanelVerb::Act,
                "delete this key; the right button itself does NOT delete — otherwise the promise \
                 “you can experiment safely with the right button” would be devalued everywhere",
            ),
        ],
        P::Bin => vec![
            (PanelVerb::Menu, "right click on the empty background of the media bin opens the menu"),
            (
                PanelVerb::Act,
                "switch the layout: free or grid; create a generator (R.52) — \
                 the only entry for media without a file",
            ),
        ],
        P::Preview => vec![
            (PanelVerb::Menu, "right click on the preview window opens its menu"),
            (PanelVerb::Act, "detach the preview into its own window or return it back"),
        ],
        P::Meters => vec![
            (PanelVerb::Menu, "right click on the meter scales and the fader opens the menu"),
            (PanelVerb::Act, "mute the master, reset the fader to 0 dB, reset the peak"),
        ],
    }
}

/// Test 395 (R.49 B3/B6): EVERY panel entity’s right button answers with something,
/// and this is recorded in one place.
///
/// The panel registry is separate from `TlEntity` on purpose: timeline targets have a shared
/// scene and a shared kind of identifier (time and track), panels have neither of
/// these. Lumped into one enum, they would give a `match` half of whose branches
/// never occur in their own place.
#[test]
fn t395_every_panel_entity_answers_right_click() {
    use crate::ctx_menu::PanelEntity as P;
    assert_eq!(P::ALL.len(), P::N, "literal ALL drifted from N");
    for e in P::ALL {
        let verbs = panel_verbs(e);
        assert!(
            verbs.iter().any(|(v, _)| *v == PanelVerb::Menu),
            "{e:?}: it is not said whether the right button responds"
        );
        for (_, why) in &verbs {
            assert!(
                why.trim().chars().count() >= 20,
                "{e:?}: the explanation “{why}” is shorter than 20 characters — so the row \
                 gets filled with “just to get it through”"
            );
        }
    }
    // the kind of target — an exhaustive match, every target belongs to someone
    use crate::ctx_menu::PanelTarget as T;
    use kt_model::ClipId;
    let all: Vec<T> = vec![
        T::FxSlot { chain: ClipId(1), slot: 0 },
        T::FxHead { chain: ClipId(1) },
        T::CurveKey { chain: ClipId(1), slot: 0, curve: 0, key: 0 },
        T::BinEmpty,
        T::Preview,
        T::Meters,
    ];
    let mut seen: Vec<crate::ctx_menu::PanelEntity> = all.iter().map(|t| t.entity()).collect();
    seen.sort_by_key(|e| *e as usize);
    seen.dedup();
    assert_eq!(seen.len(), P::N, "not every panel entity has its own target: {seen:?}");
}

/// Test 396 (R.49 B6): an object that responds to HOVER must also
/// respond to the right button.
///
/// A scan of the catalog, not of the code: an object’s hint is a promise “I am a thing,
/// you can work with me”, and a person who learned the right button on the timeline
/// presses it everywhere. Silence reads as “there is no object” — exactly the class
/// of dead ends that cost rounds R.33–R.40. A relative of “catalog keys nobody uses”.
#[test]
fn t396_hinted_objects_have_a_right_click_answer() {
    // object hints: each one is paired with a panel entity
    // that responds to the right button.
    const ANSWERED: &[(&str, &str)] = &[
        ("fx.slot_hint", "FxSlot"),
        ("mrph.src_slot_hint", "FxHead"),
        ("bin.hint_free", "Bin"),
        ("bin.hint_grid", "Bin"),
        ("hint.preview_click", "Preview"),
        ("meter.mute", "Meters"),
        ("meter.fader", "Meters"),
        ("meter.peak", "Meters"),
        ("fx.key_at", "CurveKey"),
    ];
    let src = crate::font_tests::sources();
    let named: Vec<&str> = crate::ctx_menu::PanelEntity::ALL
        .iter()
        .map(|e| match e {
            crate::ctx_menu::PanelEntity::FxSlot => "FxSlot",
            crate::ctx_menu::PanelEntity::FxHead => "FxHead",
            crate::ctx_menu::PanelEntity::CurveKey => "CurveKey",
            crate::ctx_menu::PanelEntity::Bin => "Bin",
            crate::ctx_menu::PanelEntity::Preview => "Preview",
            crate::ctx_menu::PanelEntity::Meters => "Meters",
        })
        .collect();
    for (key, entity) in ANSWERED {
        assert!(
            named.contains(entity),
            "{key}: kind “{entity}” is named, which is absent from the panel registry"
        );
        // the hint key must really exist in the code: otherwise
        // the table guards something invented.
        let path = {
            let mut parts: Vec<String> = key.split('.').map(str::to_string).collect();
            if let Some(last) = parts.last_mut() {
                *last = last.to_uppercase();
            }
            parts.join("::")
        };
        assert!(
            src.iter().any(|(_, s)| s.contains(&path)),
            "{key}: no such hint in the code — the table guards something made up"
        );
    }
    // and the converse: every panel entity is covered by at least one hint
    for e in named {
        assert!(
            ANSWERED.iter().any(|(_, x)| *x == e),
            "{e}: the entity is in the registry, but the hint it closes is missing \
             from the table — either the object is mute for hover, or the row was forgotten"
        );
    }
}

/// Test 508 (R.53, item 414): EVERY parameter has a caption from the catalog.
///
/// `param_label` on an unknown name returns the RAW English name
/// of the field — and does so silently, in all five languages. This is how the windows of R.52
/// came to show `line_spacing`, `plate_pad_x`, `angle_deg`, and the title’s
/// font size was captioned “Grain:” (another effect’s key, Noise). Neither t100 nor t125
/// catches this: the key simply does not exist.
#[test]
fn t508_every_param_has_a_label() {
    crate::plugins::install();
    use kt_model::HasParams;
    let mut bad: Vec<String> = Vec::new();
    let mut check = |who: &str, f: &dyn HasParams, covered: &[&str]| {
        let scope = f.params_scope();
        for spec in f.param_specs() {
            // the colour components have no captions and must not: they are covered by
            // the EYEDROPPER (rule 13 — three 0..255 sliders for one colour is a waste
            // of space). But ALL of them must be covered: an uncovered
            // Rgb8 parameter would spill into the grid under its raw name.
            if spec.unit == kt_model::ParamUnit::Rgb8 {
                assert!(
                    covered.contains(&&*spec.name),
                    "{who}.{}: a color component did not land in any eyedropper — \
                     the person will see the raw field name",
                    spec.name
                );
                continue;
            }
            // a choice row the window draws with its OWN control (the direction arrows of a
            // transition, captioned by `trn.dir`) is not in the grid and needs no grid caption
            if !matches!(spec.ty, kt_model::ParamType::Num) && covered.contains(&&*spec.name) {
                continue;
            }
            // a plugin kind's flag row is drawn by the flag row (checked below), not by the grid (D13)
            if spec.ty == kt_model::ParamType::Flag && f.flag_specs().iter().any(|fl| fl.name == spec.name) {
                continue;
            }
            let label = crate::widgets::param_label_scoped(scope, &spec.name);
            // a caption equal to the field name — that is exactly “no key”
            if label == spec.name {
                bad.push(format!("{who}.{}", spec.name));
            }
        }
        for spec in f.flag_specs() {
            if crate::widgets::flag_label(spec.name) == spec.name {
                bad.push(format!("{who}.{} (flag)", spec.name));
            }
        }
    };
    for k in kt_model::GeneratorKind::all() {
        let mut covered: Vec<&str> = crate::gen_ui::color_groups(&k)
            .iter()
            .flat_map(|(_, names)| names.iter().copied())
            .collect();
        // the fourth component (the alpha of shapes, R.53 item 419) is covered by the same
        // eyedropper — the window passes it to `color_row` as a separate parameter.
        covered.extend(crate::gen_ui::color_groups(&k).iter().filter_map(|(_, names)| crate::gen_ui::color_alpha_of(&k, *names)));
        // a plugin kind's address rows (the table's sort) are chosen by the kind menu, whose rows
        // name them (`GenDecl.names`), not by the grid (D13)
        covered.extend(k.kernel().map_or(&[][..], |g| g.decl().address).iter().copied());
        check(k.tag(), &k, &covered);
    }
    // for transitions the colour is drawn by its own eyedropper (the transition window, R.33 C4)
    // (and a plugin kind's direction, shape and flag rows by their own buttons and checkboxes, D12)
    const TRANS_COLOR: &[&str] =
        &["color_r", "color_g", "color_b", "tint_r", "tint_g", "tint_b", "dir", "shape", "reverse", "vertical", "invert"];
    for k in kt_model::TransitionKind::all() {
        check(k.tag(), k, TRANS_COLOR);
    }
    check("camera", &kt_model::CameraParams::default(), &[]);
    assert!(
        bad.is_empty(),
        "parameters without a label in the catalog — the person sees the raw field name:\n  {}",
        bad.join("\n  ")
    );
}

/// Test 509 (R.53, item 414): every FLAG has a control.
///
/// A flag declared in the passport but drawn by no window —
/// is exactly the “orphaned feature” that t252 guards for commands:
/// the 1 kHz tone of SMPTE existed in the format since R.52, but there was
/// nothing to switch it on with. We scan the kt-app corpus for calls of the shared widget `flags_row`.
#[test]
fn t509_every_flag_has_a_control() {
    crate::plugins::install();
    let root = workspace_root();
    let mut files: Vec<String> = Vec::new();
    collect_rs(&root.join("apps/kt-app"), &mut files);
    let mut draws_flags = false;
    for rel in &files {
        if rel.ends_with("_tests.rs") || rel.contains("/tests/") {
            continue;
        }
        let src = strip_comments(&std::fs::read_to_string(root.join(rel)).expect(rel));
        if src.contains("widgets::flags_row(") {
            draws_flags = true;
        }
    }
    let has_flags = kt_model::GeneratorKind::all().iter().any(|k| {
        use kt_model::HasParams;
        !k.flag_specs().is_empty()
    });
    assert!(
        !has_flags || draws_flags,
        "kinds declare flags, but no window calls widgets::flags_row — \
         there is no way for the person to enable them"
    );
}

/// Test 602 (R.56, item 452): the strip render outside the player lives in ONE place.
///
/// The offline path has the right to its own sources only under three conditions
/// (invariant 5): it shares them with no one, promises no tempo, and its task
/// is finite and cancellable. This can be verified by reading at ONE place; at
/// five it is no longer possible. Therefore `VideoRenderer`/`AudioRenderer` in kt-app
/// are created either by the render dialog (export) or by the strip preview service, and
/// by no one else.
#[test]
fn t602_reel_rendering_lives_in_one_place() {
    let mut bad: Vec<String> = Vec::new();
    for (file, src) in production_corpus() {
        if !file.contains("kt-app")
            || file.contains("render_dialog.rs")
            || file.contains("reel_preview.rs")
        {
            continue;
        }
        for (n, line) in src.lines().enumerate() {
            let t = line.trim();
            if t.starts_with("//") {
                continue;
            }
            let renders = t.contains("VideoRenderer::new")
                || t.contains("AudioRenderer::new")
                || t.contains("render_raw_video_range")
                || t.contains("render_raw_audio_range");
            if renders {
                bad.push(format!("{file}:{}: {t}", n + 1));
            }
        }
    }
    assert!(
        bad.is_empty(),
        "offline render was started bypassing the reel preview service. Its own sources, \
         its own thread and its own cancel — this is a shape to watch in ONE \
         place, otherwise the next such path will take the disk away from playback:\n  {}",
        bad.join("\n  ")
    );
    // self-check of the scan: the place itself must exist and be one
    let src = std::fs::read_to_string(workspace_root().join("apps/kt-app/src/reel_preview.rs"))
        .expect("no reel_preview.rs");
    assert_eq!(
        src.matches("pub fn render_reel_preview(").count(),
        1,
        "the body of the offline reel render has either vanished or multiplied — \
         the prohibition above has stopped meaning anything"
    );
}

/// Test 637c (R.58, item 462): the TIME FLOOR for gestures — one rule per file.
///
/// In `timeline.rs` a TIME POSITION is not clamped by a bare `.max(0)`: for
/// gestures over EVENTS the floor is `self.time_floor()` (inside a reel zero is not a
/// wall), for the cursor/region/markers/areas it is `CURSOR_FLOOR` by name
/// (zero always, the owner’s decision). A literal `0` in this place is
/// a second rule written as a number, and exactly this is how, before R.58, inside a reel
/// “it was impossible to drop an event beyond its bounds”. With zero it is legitimate to clamp
/// only NON-positions: a row index, a LENGTH (fade, marker range) and
/// an offset into the material (`source_in`).
#[test]
fn t637c_gesture_time_floor_is_never_a_bare_zero() {
    let root = workspace_root();
    let rel = "apps/kt-app/src/timeline.rs";
    let src = strip_comments(&std::fs::read_to_string(root.join(rel)).expect(rel));
    // what may be clamped with zero: rows, lengths, material
    const NOT_A_POSITION: [&str; 5] =
        ["row_at_y", "len.max(0)", "- start).max(0)", "- m.t.0).max(0)", "src_in"];
    let bad: Vec<String> = src
        .lines()
        .enumerate()
        .filter(|(_, l)| l.contains(".max(0)") && !NOT_A_POSITION.iter().any(|p| l.contains(p)))
        .map(|(n, l)| format!("{rel}:{}: {}", n + 1, l.trim()))
        .collect();
    assert!(
        bad.is_empty(),
        "a bare `.max(0)` over a time position: use `self.time_floor()` for events or \
         `CURSOR_FLOOR` for the cursor/region/markers:\n  {}",
        bad.join("\n  ")
    );
    // and both rules really are in the file
    assert!(src.contains("time_floor()"), "events lost their time floor");
    assert!(src.contains("CURSOR_FLOOR"), "the cursor floor lost its name");
}

/// Test 669 (R.59, stage 2): the generator’s pictures are taken by the ADDRESS
/// of the EVENT, and a kind without a picture names itself.
///
/// The values moved to the event, and the media no longer has them: ask the
/// filmstrip `c.media` — and it will show the kind’s defaults, that is a black
/// rectangle instead of the typed title. There is one rule for the program —
/// `kt_engine::clip_source_addr`, and it also holds invariant 4 (“order =
/// read”).
///
/// The second half — rule 16: a bin card with a kind with defaults legitimately
/// gives an EMPTY frame (for a title the default is an empty string), and
/// one must not stay silent about this: the card writes the kind’s name right into the thumbnail.
#[test]
fn t669_generator_thumbs_follow_the_event_address() {
    crate::plugins::install();
    use kt_model::GeneratorKind;

    // 1) the predicate “no frame will come” is honest
    assert!(crate::gen_ui::blank_default(&GeneratorKind::default_text()));
    assert!(crate::gen_ui::blank_default(&GeneratorKind::builtin("transparent")));
    assert!(!crate::gen_ui::blank_default(&GeneratorKind::solid(255, 136, 0)));

    // 2) the filmstrip and the coverage strip ask for the EVENT’S ADDRESS
    let root = workspace_root();
    for (rel, what) in [
        ("apps/kt-app/src/timeline.rs", "filmstrip"),
        ("apps/kt-app/src/app.rs", "coverage bar"),
    ] {
        let src = strip_comments(&std::fs::read_to_string(root.join(rel)).expect(rel));
        assert!(
            src.contains("clip_source_addr"),
            "{what} ({rel}) asks for the event’s media, not its SOURCE: \
             for a generator the values live on the event, and the media knows only the kind"
        );
    }

    // the gallery's cells are the real frame (chain-everywhere): the engine's plan asks the event's
    // address, and the cells' sources raise the generators per event (`gen_sources`), as the poster does
    let thumbs = strip_comments(&std::fs::read_to_string(root.join("apps/kt-app/src/fx_thumbs.rs")).expect("fx_thumbs"));
    assert!(thumbs.contains("gen_sources"), "the gallery's cells do not raise the generators' per-event sources");

    // 3) the event’s thumbnail source is raised by this address and knows the VALUES
    let (mut h, _g) = crate::layout_tests::harness_three_clips_dt(Some(0.02));
    let made = GeneratorKind::solid(255, 136, 0);
    h.state_mut().create_generator(made.clone());
    h.step();
    let (media, clip) = crate::layout_tests::made_generator(&h);
    let addr = kt_engine::gen_source_addr(clip);
    assert_ne!(addr, media, "event source address must differ from the media address");
    let _ = h.state().thumbs.duration_or_probe(addr);
    let deadline = kt_time::test_deadline();
    loop {
        if let Some((v, a)) = h.state().thumbs.kinds(addr) {
            assert!(v && !a, "generator event source is video without audio");
            break;
        }
        assert!(
            std::time::Instant::now() < deadline,
            "the event’s thumbnail source never came up: the generator filmstrip will stay empty"
        );
        std::thread::sleep(std::time::Duration::from_millis(10));
        h.step();
    }
    assert_eq!(
        h.state().gen_states.get(&clip).map(|s| s.kind.clone()),
        Some(made),
        "source snapshot must carry the event’s VALUES"
    );

    // 4) the card of an empty kind writes the KIND’S NAME right into the thumbnail
    h.state_mut().create_generator(GeneratorKind::default_text());
    for _ in 0..4 {
        h.step();
    }
    let text_media = h.state().model.project().media.last().unwrap().id;
    let card = h.state().bin_card_rect(text_media).expect("title card is not drawn");
    let want = crate::gen_ui::kind_name(&GeneratorKind::default_text());
    let inside =
        painted_texts(&h).into_iter().any(|t| t.src == want && card.contains(t.rect.center()));
    assert!(
        inside,
        "a kind card without a frame stayed a BLACK rectangle — \
         the impossibility of showing a picture must be visible (rule 16)"
    );
}

/// Test 682 (R.59, stage 3): the publishing door is ONE, and it is reachable.
///
/// Three consequences are asserted, each from the point where the person acts:
/// (1) a right-click on a parameter’s label INSIDE a strip offers “Publish…”,
/// and on an already declared one — “Remove publication”; this holds both with full entry
/// and in an expanded strip;
/// (2) outside a strip this item is NOT PRESENT AT ALL (rule 9), and the status line explains
/// why (rule 16);
/// (3) the instance’s menu reaches BOTH windows — the consumer’s and the author’s.
#[test]
fn t682_publishing_is_reachable_from_inside_a_reel_only() {
    crate::plugins::install();
    use crate::i18n::{k, tr};
    use crate::layout_tests::harness_news_template;
    use egui_kittest::kittest::Queryable;
    use kt_model::*;

    // the parameter’s label is the UPPER one of the same-named ones: the same name also stands on
    // the curve-choice button below (lesson of t281)
    // the parameter’s label is the UPPER one of the same-named ones (the same name also stands on
    // the curve-choice button below, lesson of t281), brought above the window's buttons
    let label_top = |h: &mut egui_kittest::Harness<'_, crate::app::KtApp>, label: &str| -> Option<egui::Rect> {
        crate::layout_tests::label_in_view(h, label)
    };
    // the LANGUAGE is set by the harness, so the captions are asked for AFTER its
    // creation: a row assembled earlier would come in the default language,
    // and the test would look for an English word in a Russian window
    let labels = || {
        (
            tr(k::pubp::PUBLISH).to_string(),
            tr(k::pubp::UNPUBLISH).to_string(),
            // a declared row and an UNdeclared one: the first one’s door leads
            // outward, the second one’s — inward
            crate::widgets::param_label_scoped(kt_model::ParamScope::Generator, "size"),
            crate::widgets::param_label_scoped(kt_model::ParamScope::Generator, "line_spacing"),
        )
    };

    // ---- 1a) FULL ENTRY ---------------------------------------------
    {
        let (mut h, s) = harness_news_template();
        let (publish, unpublish, published_row, free_row) = labels();
        h.state_mut().enter_nest(s.a);
        h.step();
        h.state_mut().open_fx_editor_head(s.inner);
        h.step();
        h.step();
        let rect = label_top(&mut h, &free_row).expect("label of an undeclared row is missing");
        let before = h.query_all_by_label_contains(&publish).count();
        right_click(&mut h, rect.center());
        assert!(
            h.query_all_by_label_contains(&publish).count() > before,
            "inside a reel, the right click on the label did not offer publication"
        );
        let _ = (&unpublish, &published_row);
    }

    // ---- 1c) an already declared row offers REMOVAL, through the same door ----
    // Its own harness: the menu cannot be closed by Esc — it cascades and
    // also clears the window itself, and the next check would probe an empty screen.
    {
        let (mut h, s) = harness_news_template();
        let (_pub, unpublish, published_row, _free) = labels();
        h.state_mut().enter_nest(s.a);
        h.step();
        h.state_mut().open_fx_editor_head(s.inner);
        h.step();
        h.step();
        let rect = label_top(&mut h, &published_row).expect("no label of the declared row");
        let before = h.query_all_by_label_contains(&unpublish).count();
        right_click(&mut h, rect.center());
        assert!(
            h.query_all_by_label_contains(&unpublish).count() > before,
            "a declared handle has no reverse action — it would be a trap"
        );
    }

    // ---- 1b) EXPANDED STRIP ----------------------------------------
    {
        let (mut h, s) = harness_news_template();
        let (publish, _un, _pub_row, free_row) = labels();
        h.state_mut().expand_in_place(s.a);
        h.step();
        h.step();
        assert!(!h.state().model.bands().is_empty(), "strip did not expand — the scene is wrong");
        h.state_mut().open_fx_editor_head(s.inner);
        h.step();
        h.step();
        let rect = label_top(&mut h, &free_row).expect("there is no label in the strip");
        let before = h.query_all_by_label_contains(&publish).count();
        right_click(&mut h, rect.center());
        assert!(
            h.query_all_by_label_contains(&publish).count() > before,
            "in the expanded strip publication is unreachable, although the content is the same"
        );
    }

    // ---- 2) OUTSIDE A STRIP there is no item -------------------------------------
    {
        let (mut h, _s) = harness_news_template();
        let (publish, _un, _pr, _fr) = labels();
        let root = {
            let doc = h.state().model.document();
            h.state()
                .model
                .project()
                .clips
                .iter()
                .find(|c| c.r#gen.is_none() && doc.sequence(c.media).is_none())
                .map(|c| c.id)
                .expect("root event from the file")
        };
        assert!(
            h.state_mut().apply(Command::SetFx {
                id: root,
                fx: vec![kt_model::FxInstance::plugin_with("gain", &[0.0, 0.0]).unwrap()],
            })
        );
        h.step();
        h.state_mut().open_fx_editor(root);
        h.step();
        h.step();
        let db = crate::widgets::param_label("db");
        let rect = label_top(&mut h, &db).expect("the gain label is not in the window");
        // FIRST the hint (the menu would cover it): the absence of the item does not stay
        // silent — the status line names the reason.
        h.hover_at(rect.center());
        h.step();
        h.step();
        let hint = h.state().hover_hint.clone().unwrap_or_default();
        assert!(
            hint.contains(tr(k::pubp::OUTSIDE_REEL)),
            "the hint did not explain where the publication lives: {hint:?}"
        );
        let before = h.query_all_by_label_contains(&publish).count();
        right_click(&mut h, rect.center());
        assert_eq!(
            h.query_all_by_label_contains(&publish).count(),
            before,
            "outside the reel the publication item appeared — it is a dead control (rule 9)"
        );
    }

    // ---- 3) the instance’s menu reaches BOTH windows --------------------
    {
        let (mut h, s) = harness_news_template();
        h.step();
        let g = h.state().tl_geom.clone().expect("timeline geometry");
        let c = h.state().model.clip(s.b).cloned().expect("second issue");
        let pos = egui::pos2(
            g.tick_to_x((c.start + kt_time::Tick(c.duration.0 / 2)).0),
            g.lane_y(kt_model::ClipKind::Video, c.lane, 0.5),
        );
        right_click(&mut h, pos);
        let labels: Vec<String> = h
            .query_all_by_label_contains("")
            .filter_map(|n| {
                use egui_kittest::kittest::NodeT;
                n.accesskit_node().label().map(|l| l.to_string())
            })
            .collect();
        for want in [tr(k::pubp::INST_OPEN), tr(k::pubp::LIST_OPEN)] {
            assert!(
                labels.iter().any(|l| l.contains(want)),
                "the instance menu does not lead to “{want}”: {labels:?}"
            );
        }
    }
}

/// Test 693 (R.60): curves of ANY carrier are shown by ONE widget.
///
/// The R.34 decision — “one animation mechanism for everything”. The composition
/// parameters window bypassed it: it had its own key recording (the field wrote a key
/// at the cursor) and had neither a graph nor a table. The owner: “I do not see
/// curves of automation anywhere… there is not one button in the automation window”
/// at all.
///
/// The guard is two-sided. From above — by CODE: the curve-recording primitives
/// (`bound_apply`/`bound_value`) live only where the widget itself lives;
/// from below — by CONSEQUENCE: every window that edits a value over time
/// has a call to the widget, and its controls have a hint in the status line
/// (rule 10: we have no pop-ups).
#[test]
fn t693_every_carrier_draws_its_curves_with_the_one_widget() {
    let root = workspace_root();

    // --- 1. curve primitives are not called around the widget ------------------
    const HOME: [&str; 2] = ["apps/kt-app/src/widgets.rs", "apps/kt-app/src/automation.rs"];
    let mut files: Vec<String> = Vec::new();
    for dir in ["libs", "apps"] {
        collect_rs(&root.join(dir), &mut files);
    }
    let mut bad: Vec<String> = Vec::new();
    for rel in &files {
        if HOME.contains(&rel.as_str()) || rel.contains("/tests/") || rel.ends_with("_tests.rs") {
            continue;
        }
        let src = strip_comments(&std::fs::read_to_string(root.join(rel)).expect(rel));
        for (n, line) in src.lines().enumerate() {
            let t = line.trim();
            // `CurveBind` is the legitimate door: it is the “field bound to a
            // curve”, and it lives in the same home as the widget.
            if (t.contains("bound_apply(") || t.contains("bound_value("))
                && !t.contains("bind.")
                && !t.contains("fn bound_")
            {
                bad.push(format!("{rel}:{}: {t}", n + 1));
            }
        }
    }
    assert!(
        bad.is_empty(),
        "writing to a curve bypassing the single widget ({}): this is how an \
         invisible keyframe editor appeared in the composition parameters window:\n  {}",
        HOME.join(", "),
        bad.join("\n  ")
    );

    // --- 2. every carrier has a call to the widget ---------------------
    for (rel, who) in [
        ("apps/kt-app/src/fx_editor.rs", "effect slot"),
        ("apps/kt-app/src/gen_ui.rs", "generator on the event"),
        ("apps/kt-app/src/camera_editor.rs", "camera"),
        ("apps/kt-app/src/pubparam.rs", "public composition parameter"),
    ] {
        let src = std::fs::read_to_string(root.join(rel)).expect(rel);
        assert!(
            src.contains("automation::draw("),
            "{who} ({rel}) edits the value over time but does not call the automation widget — \
             which means it grew its own keyframe editor"
        );
    }

    // --- 3. consequence: the control is named and explains itself -----------------
    use crate::i18n::{k, tr};
    use crate::layout_tests::harness_news_template;
    let (mut h, s) = harness_news_template();
    h.state_mut().open_fx_editor_head(s.b);
    h.step();
    h.step();
    let add = {
        use egui_kittest::kittest::Queryable;
        h.query_all_by_label(tr(k::fx::AUTO_ADD))
            .map(|n| n.rect())
            .next()
            .expect("the composition parameters window has no NAMED action “set up a curve”")
    };
    h.hover_at(add.center());
    h.step();
    h.step();
    let hint = h.state().hover_hint.clone();
    assert_eq!(
        hint.as_deref(),
        Some(tr(k::pubp::AUTO_ADD_HINT)),
        "the action “set up a curve” has no hint in the status line (rule 10): {hint:?}"
    );
}

/// Test 699b (R.61): there is NO clipboard state inside the program.
///
/// The owner identified the defect by an indirect sign: “judging by the fact that a button
/// can be “disabled” — there is some clipboard state in the code —
/// which is bad.” He was right: copying wrote both to the system clipboard and to
/// the `env_clipboard` mirror, and the button’s availability was decided BY THE MIRROR —
/// what was copied in the program’s second window could not be pasted.
///
/// The guard is two-sided: by CODE — there is no mirror and the paste button is not disabled;
/// by CONSEQUENCE — the clipboard parsing lives in one place and is called from the background.
#[test]
fn t699b_no_clipboard_state_lives_inside_the_program() {
    let root = workspace_root();
    let mut files: Vec<String> = Vec::new();
    collect_rs(&root.join("apps"), &mut files);

    // --- 1. no mirror of the envelope clipboard remains ----------------------
    let mut bad: Vec<String> = Vec::new();
    for rel in &files {
        if rel.ends_with("_tests.rs") {
            continue;
        }
        let src = strip_comments(&std::fs::read_to_string(root.join(rel)).expect(rel));
        for (n, line) in src.lines().enumerate() {
            // we look for the FIELD, not any occurrence of the string: `poll_env_clipboard`
            // is precisely the reading of the system clipboard, and it is legitimate.
            if line.contains(".env_clipboard") || line.contains("env_clipboard:") {
                bad.push(format!("{rel}:{}: {}", n + 1, line.trim()));
            }
        }
    }
    assert!(
        bad.is_empty(),
        "the mirror of the envelope buffer came back — the button will again go dark on \
         content copied in another window:\n  {}",
        bad.join("\n  ")
    );

    // --- 2. the paste button is not disabled --------------------------------
    for rel in &files {
        if rel.ends_with("_tests.rs") {
            continue;
        }
        let src = strip_comments(&std::fs::read_to_string(root.join(rel)).expect(rel));
        for (n, line) in src.lines().enumerate() {
            let t = line.trim();
            assert!(
                !(t.contains("add_enabled") && t.contains("PASTE_ENV")),
                "{rel}:{}: the envelope paste button goes dark again — the buffer content \
                 must be read ON PRESS, not decide availability",
                n + 1
            );
        }
    }

    // --- 3. the system clipboard is touched by EXACTLY one place ------------------
    const HOME: &str = "apps/kt-app/src/envclip.rs";
    let mut readers: Vec<String> = Vec::new();
    for rel in &files {
        let src = strip_comments(&std::fs::read_to_string(root.join(rel)).expect(rel));
        if src.contains("arboard::") && rel != HOME {
            readers.push(rel.clone());
        }
    }
    assert!(
        readers.is_empty(),
        "the system clipboard is read bypassing the single home ({HOME}): {readers:?}"
    );
    let home = std::fs::read_to_string(root.join(HOME)).expect(HOME);
    assert!(
        home.contains("BgJob::spawn"),
        "reading the clipboard stopped being a background task: on X11 the window owns the \
         clipboard, and a synchronous request to itself will hang in the event loop"
    );
}

/// Test 720 (R.62): the project settings window is reachable from the “File” menu — from
/// the point where the person acts, and not by calling a function.
#[test]
fn t720_project_settings_reachable_from_the_file_menu() {
    use crate::i18n::{k, tr};
    use egui_kittest::kittest::Queryable;
    let mut h = crate::layout_tests::harness();
    h.get_by_label(tr(k::menu::file::TITLE)).click();
    h.step();
    h.step();
    let labels = crate::layout_tests::menu_labels(&mut h);
    assert!(
        h.query_by_label(tr(k::menu::file::PROJECT_SETTINGS)).is_some(),
        "the “Project settings…” item must be in the “File” menu; visible: {labels:?}"
    );
    h.get_by_label(tr(k::menu::file::PROJECT_SETTINGS)).click();
    h.step();
    h.step();
    assert!(h.state().settings_win.is_some(), "the menu item opens a window");
    assert!(h.query_by_label(tr(k::settings::TITLE)).is_some());
    assert!(h.query_by_label(tr(k::settings::APPLY)).is_some());
}

/// Test 741 (R.62, change B, 4.5): a TRACK has a full set of verbs, and
/// the paired paths of one action are one body.
///
/// Two assertions that neither t253 (it is about entities and their menus)
/// nor t742 (it is about badges) makes:
///
/// 1. Mute, solo and the chain are present exactly where there is something for them to do.
///    The service row has them neither as a badge nor as a menu item: a dead
///    control violates rule 9, and “but it is in the menu” is no answer here.
/// 2. The badge, the menu item and the hotkey give ONE AND THE SAME result and
///    one history step. If they diverged, “muted from the menu” and “muted via the
///    badge” would behave differently on one track (rule 17).
#[test]
fn t741_track_has_every_verb_and_paired_paths_are_one_body() {
    use crate::timeline::{GUTTER_W, TrackBadge};
    use egui_kittest::kittest::Queryable;
    use kt_model::LaneKind::{Audio, Camera, Morph, Video};

    let scene = || {
        let (mut h, _) = crate::layout_tests::harness_three_clips_dt(None);
        {
            let app = h.state_mut();
            app.model.apply(kt_model::Command::InsertTrack { kind: Morph, at: 0 , copy_props_of: None }).unwrap();
            app.model.apply(kt_model::Command::InsertTrack { kind: Camera, at: 0 , copy_props_of: None }).unwrap();
        }
        h.step();
        let g = h.state().tl_geom.clone().expect("timeline geometry");
        (h, g)
    };

    // captions are taken AFTER the harness is created: the catalog language lives in the TLS
    // of the UI thread, and strings computed earlier would come in another language
    let mut problems: Vec<String> = Vec::new();
    for kind in [Video, Audio, Morph, Camera] {
        let (mut h, g) = scene();
        let switches = [
            crate::i18n::tr(crate::i18n::k::track::MENU_MUTE),
            crate::i18n::tr(crate::i18n::k::track::MENU_SOLO),
            crate::i18n::tr(crate::i18n::k::track::MENU_FX),
        ];
        let always = [
            crate::i18n::tr(crate::i18n::k::track::MENU_PROPS),
            crate::i18n::tr(crate::i18n::k::track::MENU_LOCK),
        ];
        let row = g.rows.iter().position(|r| *r == (kind, 0)).expect("row on screen");
        // we press ON THE TRACK, not in the header: a person points where
        // they see the row (lesson of R.40). The place is FREE: if the click hits an
        // event, its menu would open, and it would be the event, not the track, that gets checked
        let pos = egui::pos2(g.tick_to_x(400_000), g.row_center_y(row));
        let count = |h: &egui_kittest::Harness<'_, crate::app::KtApp>, l: &str| {
            h.query_all_by_label_contains(l).count()
        };
        let before: Vec<usize> =
            always.iter().chain(switches.iter()).map(|l| count(&h, l)).collect();
        right_click(&mut h, pos);
        let after: Vec<usize> =
            always.iter().chain(switches.iter()).map(|l| count(&h, l)).collect();
        for (i, l) in always.iter().enumerate() {
            if after[i] <= before[i] {
                problems.push(format!(
                    "{kind:?}: no “{l}” item in the row menu — there is nothing to control \
                     the track properties with"
                ));
            }
        }
        for (i, l) in switches.iter().enumerate() {
            let j = always.len() + i;
            let shown = after[j] > before[j];
            if kind.has_switches() && !shown {
                problems.push(format!("{kind:?}: no “{l}” item, yet there is something to mute here"));
            }
            if !kind.has_switches() && shown {
                problems.push(format!(
                    "{kind:?}: the item “{l}” on the service row does nothing, \
                     and there are no dead controls (rule 9)"
                ));
            }
        }
        // and the badges say exactly the same thing
        let badges = crate::timeline::row_badges(kind);
        let want = if kind.has_switches() { 4 } else { 1 };
        if badges.len() != want {
            problems.push(format!(
                "{kind:?}: badges {} instead of {want} — the row and the menu diverged",
                badges.len()
            ));
        }
    }
    assert!(problems.is_empty(), "track verbs:\n  {}", problems.join("\n  "));

    // --- 2. three paths — one result and one history step --------------------
    let mute_by = |what: &str| {
        let (mut h, g) = scene();
        let id = h.state().model.project().track_at(Video, 0).unwrap().id;
        let row = g.rows.iter().position(|r| *r == (Video, 0)).unwrap();
        let depth0 = h.state().model.undo_depth();
        match what {
            "badge" => {
                let r = TrackBadge::row_rects(
                    Video,
                    g.rect.left() - GUTTER_W,
                    g.row_top(row),
                    g.row_h(row),
                )
                .into_iter()
                .find(|(b, _)| *b == TrackBadge::Mute)
                .unwrap()
                .1;
                let pos = r.center();
                h.hover_at(pos);
                h.step();
                for pressed in [true, false] {
                    h.event(egui::Event::PointerButton {
                        pos,
                        button: egui::PointerButton::Primary,
                        pressed,
                        modifiers: egui::Modifiers::NONE,
                    });
                }
                h.step();
                h.step();
            }
            "menu" => {
                right_click(&mut h, egui::pos2(g.tick_to_x(400_000), g.row_center_y(row)));
                h.get_by_label(crate::i18n::tr(crate::i18n::k::track::MENU_MUTE)).click();
                h.step();
                h.step();
            }
            "key" => {
                {
                    let app = h.state_mut();
                    app.selected.clear();
                    app.selected.insert(kt_model::ClipId(1));
                }
                h.step();
                h.key_press_modifiers(egui::Modifiers::ALT, egui::Key::M);
                h.step();
            }
            _ => unreachable!(),
        }
        let t = h.state().model.project().track(id).unwrap().clone();
        (t, h.state().model.undo_depth() - depth0)
    };
    let (badge, steps_b) = mute_by("badge");
    let (menu, steps_m) = mute_by("menu");
    let (key, steps_k) = mute_by("key");
    assert!(badge.mute, "the badge did not mute the track");
    assert_eq!(badge, menu, "the badge and the menu item gave a DIFFERENT track — the bodies diverged");
    assert_eq!(badge, key, "the badge and the hotkey gave a DIFFERENT track — the bodies diverged");
    assert_eq!(
        (steps_b, steps_m, steps_k),
        (1, 1, 1),
        "muting must be one history step on every path"
    );
}

/// Test 752b (R.63 item 9): the publishing door is also present on the LEADING NODE.
///
/// The owner: “for what reason does the first geometry have no way to publish
/// parameters, while the second one does? This first geometry runs as an fx, does it not? or do we have
/// duplicate code?”. There are no duplicates — the leading node had no publishing ADDRESS, and the door
/// was closed by a single `!lead_sel`.
/// The assertion is made from the person’s point: select the node, right-click the zoom label,
/// the “Publish…” item is there (on the previous code it was not).
#[test]
fn t752b_publishing_is_reachable_at_the_lead_geometry() {
    use crate::i18n::{k, tr};
    use crate::layout_tests::harness_news_template;
    use egui_kittest::kittest::Queryable;

    let (mut h, s) = harness_news_template();
    let publish = tr(k::pubp::PUBLISH).to_string();
    let zoom = crate::widgets::param_label("zoom");
    h.state_mut().enter_nest(s.a);
    h.step();
    h.state_mut().open_fx_editor(s.inner);
    h.step();
    h.step();

    // we choose the LEADING node — its label stands in the strip of the chain
    let lead = crate::fx_editor::fx_display_name(&kt_model::EventGeometry::default().node());
    h.get_by_label(lead).click();
    h.step();
    h.step();
    assert_eq!(
        h.state().fx_editors[0].selected.get(&s.inner),
        Some(&crate::widgets::ChainSel::Lead),
        "the leading node is not selected — the test would probe an ordinary slot"
    );

    let rect = h
        .query_all_by_label_contains(&zoom)
        .map(|n| n.rect())
        .min_by(|a, b| a.top().total_cmp(&b.top()))
        .expect("the zoom label of the leading node is missing");
    let before = h.query_all_by_label_contains(&publish).count();
    right_click(&mut h, rect.center());
    assert!(
        h.query_all_by_label_contains(&publish).count() > before,
        "the leading node’s publication door is closed, although its properties are the same \
         as those of a slot: “or do we have duplicated code?”"
    );
}

/// The program’s WINDOW REGISTRY (R.63 item 12).
///
/// The owner: “I am banning any agents from spawning any extra
/// windows without an obvious purpose (like the window on program close). I am tired of agents
/// spewing these windows and not thinking.”
/// The ban is held not by a promise but by a list: each window here has
/// the reason why it cannot be part of an already existing place.
/// A new window not entered here fails t757 — and entering it means
/// writing this reason in words.
const WINDOWS: &[(&str, &str)] = &[
    ("fx", "event effect chain: the strip, parameters, automation, the source head and the composition parameters"),
    ("morph", "morpher layer: its own targets, window and patch — a separate entity of the edit"),
    ("transition", "transition at the joint: kind, curves, inversion"),
    ("camera", "camera event: its own, because it lives on the camera track"),
    ("track_window", "object track: name, level, switches, chain and ducking"),
    ("env_fit", "field matching on envelope paste — a question that must be answered before the paste"),
    ("project_settings", "project settings: frame size, frame rate, alignment rule"),
    ("kt_program", "the stage on the master: its gain, what was measured, Match the program — it is watched while the edit plays, and the meters column is 64 points wide (loudness-norms)"),
    ("kt_render_settings", "export parameters: filled in before the start and checked at once"),
    ("kt_render_progress", "export progress: it runs for minutes and can be cancelled"),
    ("kt_analysis", "progress of background analyses — the same for loudness, sync and ducking"),
    ("kt_notices", "message log: the status line shows the latest, the log shows all"),
    ("kt_search", "search through the edit: the list of finds lives as long as one walks through it"),
    ("kt_diag", "diagnostics and counters: the developer window, lives alongside the work"),
    ("seq_name", "name of the new reel: asked once when the selection is collapsed"),
    ("mc_create", "Create multicam: the cameras' match by sound or start, the not-found rows answered before the composition exists (multicam-convenience 3.1)"),
    ("paste_names", "prefix for the names of the pasted items — asked before the paste"),
    ("preset_save", "name of the saved preset — asked once on save"),
    ("pub_name", "name of the published handle — asked once"),
    ("pub_unpublish", "confirmation of handle removal: the overrides will die in all places"),
    ("published_win", "author’s list of public parameters of the reel"),
    ("kt_recovery", "recovery of unsaved work at startup"),
    ("kt_ask", "question on close — that very “obviously meaningful” window from the owner’s words"),
    ("kt_ffmpeg", "where FFmpeg was found and how to get it: per machine, outside any project, and reachable when nothing plays (windows-build)"),
    ("kt_welcome", "start: templates, recent projects with posters, the tour, what's new — the first second has no project yet (welcome-window-and-tour)"),
    ("kt_guide", "a searchable index “I want to… → where” and the guide pages — it lives beside the work (welcome-window-and-tour)"),
    ("kt_controls", "the Layout & Controls style: tiles at their drawn size and a list of 36 commands do not fit a 560 px section of Preferences, and the first entry opens this and not the FFmpeg and privacy rows; Preferences keeps a row with a door here (control-layouts D7)"),
    ("kt_prefs", "the program's preferences: per machine, outside any project, reachable with no project open — the View menu held them mixed with what is viewed (welcome-window-and-settings, kkt-26.11.01 item 13)"),
];

/// Test 757 (R.63 item 12): EVERY window of the program is in the registry, and vice versa.
///
/// The scanner looks for `egui::Window::new`/`Modal::new` in the kt-app sources and
/// takes the window’s id (it is mandatory since t129). A window without an entry is a new window
/// created silently; an entry without a window is garbage in the registry.
#[test]
fn t757_every_window_is_in_the_registry() {
    let root = workspace_root();
    let dir = root.join("apps/kt-app/src");
    let mut found: Vec<(String, String)> = Vec::new();
    let mut entries: Vec<std::path::PathBuf> = std::fs::read_dir(&dir)
        .expect("kt-app sources")
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|x| x == "rs"))
        .collect();
    entries.sort();
    for path in entries {
        let name = path.file_name().unwrap().to_string_lossy().to_string();
        // the window tests themselves do not register windows; the shell builds every window,
        // and its own `egui::Window::new` is the builder, not a window (shared-window-shell)
        if name.ends_with("_tests.rs") || name == "window_shell.rs" {
            continue;
        }
        let src = strip_comments(&std::fs::read_to_string(&path).expect("file"));
        let lines: Vec<&str> = src.lines().collect();
        for (n, line) in lines.iter().enumerate() {
            // a window is a call of the shell (t921 holds that there is no other way)
            if !line.contains("window_shell::Shell::new(") && !line.contains("window_shell::modal(") {
                continue;
            }
            // the id is on this same line (modal) or on the nearest following lines
            let mut id = None;
            for probe in lines.iter().skip(n).take(4) {
                if let Some(p) = probe.find("egui::Id::new(") {
                    let rest = &probe[p + "egui::Id::new(".len()..];
                    let rest = rest.trim_start_matches('(');
                    if let Some(q1) = rest.find('"') {
                        let tail = &rest[q1 + 1..];
                        if let Some(q2) = tail.find('"') {
                            id = Some(tail[..q2].to_string());
                            break;
                        }
                    }
                }
            }
            match id {
                Some(id) => found.push((id, format!("{name}:{}", n + 1))),
                None => panic!(
                    "{name}:{}: the window has no `egui::Id::new(\"…\")` — there is nothing to tell it apart by, \
                     nor to enter it in the registry (rule t129)",
                    n + 1
                ),
            }
        }
    }
    assert!(!found.is_empty(), "the scanner found not a single window — it is broken");

    for (id, at) in &found {
        assert!(
            WINDOWS.iter().any(|(k, _)| k == id),
            "window “{id}” ({at}) is not entered in the WINDOWS registry. The owner forbade opening windows \
             without an obvious purpose — entering a window means writing in words \
             why it cannot be part of an existing place"
        );
    }
    for (id, why) in WINDOWS {
        assert!(
            found.iter().any(|(f, _)| f == id),
            "the registry has an entry “{id}” ({why}), but the program has no window with such an id"
        );
        assert!(
            why.chars().count() >= 25,
            "window “{id}” has no reason written in words: {why:?}"
        );
    }
    // windows that the owner called superfluous are no longer in the program
    for gone in ["duck", "inst_params"] {
        assert!(
            !found.iter().any(|(f, _)| f == gone),
            "window “{gone}” came back: it was removed by the owner’s direct demand (R.63)"
        );
    }
}

/// Test 766 (R.64): on-screen controls are REACHABLE and explain themselves.
///
/// A gesture that cannot be found does not exist (rule 1 of the checklist), and a handle
/// that stays silent in the status line is “guess what I will do” (rule 10).
/// Here one probes exactly the place from which the person acts: a right-click on the frame,
/// a menu item, hovering over a handle. As a separate assertion — that the controls
/// live in ONE place (`draw_preview`), therefore in the detached window they are
/// the same: there is no copy of the preview drawing in the program.
#[test]
fn t766_on_screen_controls_are_reachable_and_speak() {
    if crate::layout_tests::no_device() {
        return;
    }
    use egui_kittest::kittest::Queryable;
    let (mut h, clip) = crate::layout_tests::harness_geom_ctl();
    // the scene starts with DISABLED controls — and those are what must be found
    h.state_mut().geom_ctl = crate::geomctl::GeomMode::Off;
    h.step();

    // ---- switch: right-click on the frame → first item ------------
    let pos = h.state().preview_rect.center();
    h.hover_at(pos);
    h.step();
    for pressed in [true, false] {
        h.event(egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Secondary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        });
    }
    h.step();
    h.step();
    let label = crate::tf!(
        crate::i18n::k::geomctl::TOGGLE,
        crate::geomctl::mode_name(crate::geomctl::GeomMode::Off.next())
    );
    h.get_by_label_contains(&label).click();
    h.step();
    h.step();
    assert_eq!(
        h.state().geom_ctl,
        crate::geomctl::GeomMode::Transform,
        "the preview menu item did not enable the controls: the gesture stayed unreachable"
    );

    // ---- the handle names ITSELF in the status line ------------------------
    let q = h.state().player.preview_quality();
    let canvas = (q.width as f64, q.height as f64);
    let pl = h.state().geom_placement(clip, canvas).expect("placement");
    let img = h.state().preview_img_rect;
    let to_screen = |p: (f64, f64)| -> egui::Pos2 {
        egui::pos2(
            img.left() + (p.0 / canvas.0) as f32 * img.width(),
            img.top() + (p.1 / canvas.1) as f32 * img.height(),
        )
    };
    for (handle, key) in [
        (kt_fx::geom::Handle::Rot, crate::i18n::k::geomctl::HINT_ROT),
        (kt_fx::geom::Handle::TopLeft, crate::i18n::k::geomctl::HINT_SCALE),
    ] {
        h.hover_at(to_screen(handle.point(&pl)));
        h.step();
        h.step();
        let shown = h.state().status_line_shown.0.clone();
        assert_eq!(
            shown,
            crate::i18n::tr(key),
            "over the handle {handle:?} the status line says “{shown}” — \
             the hint must name the GESTURE that will happen here"
        );
    }

    // ---- controls are drawn IN ONE PLACE ----------------------------------
    // (so the detached window gets them from the same code: `draw_preview`
    // is called by both branches — the panel and the viewport)
    let src = std::fs::read_to_string("apps/kt-app/src/app.rs")
        .or_else(|_| std::fs::read_to_string("src/app.rs"))
        .expect("source app.rs");
    let calls = src.matches("self.geometry_controls(").count();
    assert_eq!(
        calls, 1,
        "geometry controls are called from {calls} places — a second copy will diverge \
         from the first silently (rule 17)"
    );
    assert!(
        src.matches("self.draw_preview(ui);").count() >= 2,
        "the preview is drawn in one call — the detached window stopped being the same code"
    );
}

/// Test 777 (R.65): the SIDECHAIN is REACHABLE and explains a refusal.
///
/// The R.40 rule: probe from where the person acts. Two paths lead to ducking:
/// the track window (the section) and the same track’s chain strip (the compressor with
/// its own key field); both must lead to ONE body (rule 17), and an impossible
/// choice must be named in words, not silently absent.
#[test]
fn t777_sidechain_is_reachable_and_names_its_refusals() {
    use egui_kittest::kittest::Queryable;
    use kt_model::LaneKind::Audio;
    let (mut h, _) = crate::layout_tests::harness_three_clips_dt(None);
    let (bg, key) = {
        let app = h.state_mut();
        crate::layout_tests::edit_project(app, |p| p.ensure_tracks(Audio, 2));
        let bg = app.model.project().track_at(Audio, 0).unwrap().id;
        let key = app.model.project().track_at(Audio, 1).unwrap().id;
        (bg, key)
    };
    h.step();

    // PATH 1: the track window — the ducking section with the key choice
    h.state_mut().open_track_window(bg);
    h.step();
    h.step();
    assert!(
        h.query_all_by_label_contains(crate::i18n::tr(crate::i18n::k::msg::DUCK_KEY)).count() > 0,
        "the track window has no key choice — the sidechain is unreachable from where the person stands"
    );

    // PATH 2: the track’s FX badge leads to the SAME window (one body, rule 17)
    h.state_mut().track_win = None;
    h.step();
    h.state_mut().open_track_fx(bg);
    h.step();
    assert_eq!(
        h.state().track_win.as_ref().map(|w| w.id),
        Some(bg),
        "the FX badge leads not to the track window — there are two paths, and the body must be one"
    );

    // REFUSAL NAMED: the model rejects the cycle with a reason, not silently
    {
        let app = h.state_mut();
        // the key is the compressor slot's source (second-source-input)
        let keyed = |on: kt_model::TrackId, to: kt_model::TrackId| {
            let fx = vec![kt_model::FxInstance::builtin("compressor")];
            let mut fx_in = Vec::new();
            let src = kt_model::sources::SourceRef::new(kt_model::sources::SourceOf::Track(to));
            assert!(kt_model::set_key_source(&fx, &mut fx_in, 0, Some(src)));
            vec![
                kt_model::Command::SetTrackFx { id: on, fx, bypass: vec![] },
                kt_model::Command::SetTrackFxIn { id: on, fx_in },
            ]
        };
        app.apply_batch(keyed(bg, key));
        // the reverse key — a cycle
        let e = app.model.apply_batch(keyed(key, bg)).unwrap_err();
        assert!(
            matches!(e, kt_model::CommandError::SidechainCycle(_)),
            "cycle rejected without a named reason: {e:?}"
        );
        assert!(
            !format!("{e}").is_empty(),
            "the rejection has no text — the person has nothing to show in the status line"
        );
    }
}

/// How to open the registry window in the harness — or why this is impossible (R.66).
pub(crate) enum OpenWin {
    /// The function prepares the scene and opens the window.
    By(fn(&mut egui_kittest::Harness<'static, crate::app::KtApp>)),
    /// A window cannot be opened in the harness; the reason is written in words, as in t253.
    Cant(&'static str),
}

/// How the window is closed: by its own action button or by the title cross.
/// The second is legitimate (log, search, diagnostics), but it is declared EXPLICITLY and with
/// a reason: otherwise “no buttons were found” would quietly pass as the norm.
pub(crate) enum Closes {
    Action,
    /// A window SHORT BY CONSTRUCTION (the question from the header, the rows and the row of
    /// buttons): there is nothing for scrolling to hide there. The reason is written in words, but
    /// “short” is CHECKED by a number of rows — otherwise the exception would become
    /// cheaper than the check.
    ActionShort { why: &'static str },
    Titlebar { title: fn() -> String, why: &'static str },
}

/// How many rows a window is allowed to show in order to count as short.
const SHORT_WINDOW_ROWS: usize = 25;

/// The window’s ACTION buttons: the test presses any one of them. The set is shared — the
/// program’s windows are closed and cancelled by the same words.
fn action_labels() -> Vec<String> {
    use crate::i18n::{k, tr};
    vec![
        tr(k::track::CLOSE).to_string(),
        tr(k::track::CANCEL).to_string(),
        tr(k::fx::CANCEL).to_string(),
        tr(k::render::CLOSE).to_string(),
        tr(k::render::CANCEL).to_string(),
        tr(k::settings::CANCEL).to_string(),
        tr(k::ask::RECOVERY_RESTORE).to_string(),
        tr(k::ask::RECOVERY_LATER).to_string(),
        tr(k::ffmpeg::RESCAN).to_string(),
        tr(k::welcome::CLOSE).to_string(),
        tr(k::prefs::CLOSE).to_string(),
        tr(k::mc::CREATE).to_string(),
        tr(k::mc::CANCEL).to_string(),
        tr(k::mc::LEAVE).to_string(),
        tr(k::mc::BY_HAND).to_string(),
    ]
}

/// The windows of kind `Progress` the table can open (render-window-v1-parity): no cross, and Esc
/// does not touch them — an Esc meant for the timeline must not cancel a run of minutes. t919 and
/// t922 check the opposite for them: they stay open.
pub(crate) const PROGRESS_WINDOWS: &[&str] = &["kt_render_progress"];

/// Window table: the id from `WINDOWS` → how to open it.
pub(crate) fn window_openers() -> Vec<(&'static str, OpenWin, Closes)> {
    use kt_model::*;
    vec![
        ("mc_create", OpenWin::By(|h| {
            let app = h.state_mut();
            crate::layout_tests::edit_project(app, |p| {
                use kt_model::*;
                let mk = |id: u64, kind: ClipKind, media: u64, start: i64| ClipEvent {
                    role: None,
                    holds: Vec::new(), id: ClipId(id), link_group: None, kind, lane: 0,
                    trackers: Vec::new(),
                    start: Tick(start), duration: Tick(90_000), source_in: Tick::ZERO,
                    media: MediaId(media), gain_db: 0.0, reversed: false, fx: Vec::new(),
                    fx_bypass: Vec::new(), fx_auto: Vec::new(), opacity: 1.0, fx_off: false,
                    r#gen: None, gen_auto: Vec::new(), gen_source: None, overrides: Vec::new(),
                    geometry: Default::default(), geometry_pos: 0, geometry_auto: Vec::new(),
                    masks: Default::default(), fx_in: Vec::new(),
                };
                p.media.push(MediaRef::new(MediaId(1), "synth:1"));
                p.media.push(MediaRef::new(MediaId(2), "synth:2"));
                p.clips.push(mk(1, ClipKind::Video, 1, 0));
                p.clips.push(mk(2, ClipKind::Audio, 1, 0));
                p.clips.push(mk(3, ClipKind::Video, 2, 90_000));
                p.clips.push(mk(4, ClipKind::Audio, 2, 90_000));
            });
            let app = h.state_mut();
            app.selected = std::collections::BTreeSet::from([
                kt_model::ClipId(1), kt_model::ClipId(2), kt_model::ClipId(3), kt_model::ClipId(4),
            ]);
            app.begin_create_multicam();
            h.step();
        }), Closes::Action),
        ("fx", OpenWin::By(|h| {
            // the scene is a generator: the event is raised by the same path as in the
            // program, and it requires no file on disk.
            h.state_mut().create_generator(GeneratorKind::solid(200, 40, 40));
            h.step();
            let id = first_clip(h);
            h.state_mut().open_fx_editor(id);
        }), Closes::Action),
        ("track_window", OpenWin::By(|h| {
            let app = h.state_mut();
            crate::layout_tests::edit_project(app, |p| p.ensure_tracks(LaneKind::Audio, 1));
            let id = app.model.project().track_at(LaneKind::Audio, 0).unwrap().id;
            app.open_track_window(id);
        }), Closes::Action),
        ("project_settings", OpenWin::By(|h| h.state_mut().open_project_settings()), Closes::Action),
        ("kt_program", OpenWin::By(|h| h.state_mut().program_win = true), Closes::Action),
        ("kt_notices", OpenWin::By(|h| h.state_mut().notices_open = true), Closes::Titlebar { title: || crate::i18n::tr(crate::i18n::k::win::NOTICES_TITLE).to_string(), why: "the message log is closed by the title cross: the list has no action of its own" }),
        ("kt_search", OpenWin::By(|h| h.state_mut().search_open = true), Closes::Titlebar { title: || crate::i18n::tr(crate::i18n::k::win::SEARCH_TITLE).to_string(), why: "search is closed by the title cross: the list of finds lives as long as one walks through it" }),
        ("kt_diag", OpenWin::By(|h| h.state_mut().perf.diag_open = true), Closes::Titlebar { title: || crate::i18n::tr(crate::i18n::k::win::DIAG_TITLE).to_string(), why: "diagnostics is closed by the title cross: it is a developer window with no actions" }),
        ("kt_recovery", OpenWin::By(|h| h.state_mut().recovery_open = true), Closes::Action),
        ("kt_ffmpeg", OpenWin::By(|h| h.state_mut().ffmpeg_ui.open = true), Closes::Action),
        ("kt_welcome", OpenWin::By(|h| h.state_mut().start.welcome.open = true), Closes::Action),
        ("kt_prefs", OpenWin::By(|h| h.state_mut().start.prefs_open = true), Closes::Action),
        ("kt_controls", OpenWin::By(|h| h.state_mut().start.controls_ui.open = true), Closes::Action),
        ("kt_guide", OpenWin::By(|h| h.state_mut().start.guide.open = true), Closes::Titlebar {
            title: || crate::i18n::tr(crate::i18n::k::guide::TITLE).to_string(),
            why: "the Guide is closed by the title cross: an index and pages with no action of their own",
        }),
        ("kt_ask", OpenWin::By(|h| {
            h.state_mut().ask = Some(crate::app::Ask::DropProject);
        }), Closes::ActionShort {
            why: "question on close: a heading, one line and a row of buttons — the content has nowhere \
                  to grow, and the scroll has nothing to hide",
        }),
        ("morph", OpenWin::By(crate::layout_tests::owner_morpher_scene), Closes::Action),
        ("transition", OpenWin::By(crate::layout_tests::transition_scene), Closes::Action),
        ("camera", OpenWin::By(crate::layout_tests::camera_scene), Closes::Action),
        ("env_fit", OpenWin::Cant(
            "the field matching window appears only on an envelope paste that did not land \
             silently: its scene is the clipboard content, it is in the paste tests",
        ), Closes::Action),
        // the settings window opens over any project; what FFmpeg can write is the scene's (render-settings)
        ("kt_render_settings", OpenWin::By(crate::layout_tests::render_settings_scene), Closes::Action),
        // a scripted job (render-window-v1-parity): the window is fed messages, no codec needed
        ("kt_render_progress", OpenWin::By(crate::layout_tests::render_progress_scene), Closes::Action),
        ("kt_analysis", OpenWin::Cant(
            "the analysis progress window lives while the background task is alive; the harness does not start it \
             without a real source file",
        ), Closes::Action),
        ("seq_name", OpenWin::Cant(
            "the name of the new reel is asked at the very moment the selection is collapsed — its own scene, \
             it is in the composition tests",
        ), Closes::Action),
        ("paste_names", OpenWin::By(|h| {
            h.state_mut().paste_names = Some(crate::app::PasteNamesDialog {
                at: kt_time::Tick(0),
                row: None,
                affix: String::new(),
                before: false,
                focus: true,
            });
        }), Closes::ActionShort {
            why: "the paste prefix asks one word and a side: a field, a switch and a row of buttons",
        }),
        ("preset_save", OpenWin::By(|h| {
            h.state_mut().preset_save = Some(crate::app::PresetSaveDialog {
                block: kt_model::ops::FxChainBlock {
                    slots: vec![],
                    src_in: kt_time::Tick(0),
                    fx_off: false,
                    fx_in: Vec::new(),
                },
                name: "preset".into(),
                rename_of: None,
                focus: true,
            });
        }), Closes::ActionShort {
            why: "the preset name asks one name: a field and a row of buttons, nothing to scroll",
        }),
        ("pub_name", OpenWin::Cant(
            "the handle name is asked when publishing from inside the reel — the scene is in the \
             public parameters tests",
        ), Closes::Action),
        ("pub_unpublish", OpenWin::Cant(
            "the handle removal confirmation appears for an existing handle — the scene is in the \
             public parameters tests",
        ), Closes::Action),
        ("published_win", OpenWin::Cant(
            "the author’s list of handles opens from inside the reel by its address — the scene is in the \
             public parameters tests",
        ), Closes::Action),
    ]
}

fn first_clip(h: &egui_kittest::Harness<'static, crate::app::KtApp>) -> kt_model::ClipId {
    h.state().model.project().clips.first().map(|c| c.id).expect("an event is present in the scene")
}

/// Test 779 (R.66): the FORM CONTRACT — across all registry windows.
///
/// The owner’s direct request of R.64: “and do not forget to go over this in the future in all the other
/// widgets and windows too.” Prose did not hold it:
/// by R.66 body scrolling existed in EXACTLY ONE window out of twenty-one, and it appeared
/// only because t775 dropped a window with buttons hidden beyond the
/// edge. Here are two assertions, both mechanical:
///
/// 1. not a single own `DragValue` outside the shared widget — otherwise a number
///    acquires second limits and a second unit (a defect of R.33: Gain was
///    −24…24 in one window and −48…24 in another);
/// 2. every registry window that can be opened has its action button
///    VISIBLE and PRESSABLE in the low window — that is, the body scrolls, and the
///    buttons live outside the scroll.
#[test]
fn t779_window_form_contract() {
    // --- 1. not a single number outside the shared widget ------------------------
    let root = workspace_root();
    let dir = root.join("apps/kt-app/src");
    let mut bad: Vec<String> = Vec::new();
    let mut files: Vec<std::path::PathBuf> = std::fs::read_dir(&dir)
        .expect("kt-app sources")
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|x| x == "rs"))
        .collect();
    files.sort();
    for path in files {
        let name = path.file_name().unwrap().to_string_lossy().to_string();
        // widgets.rs is the HOME of the row: that is where it is defined; the guard itself searches for this
        // name as a string and would count itself
        if name == "widgets.rs" || name == "reach_tests.rs" {
            continue;
        }
        let src = std::fs::read_to_string(&path).expect("the source is readable");
        // the test module is not counted: the text of assertions is not seen by a person
        let code = src.split("\n#[cfg(test)]").next().unwrap_or(&src);
        for (i, line) in code.lines().enumerate() {
            if line.contains("DragValue::new") {
                bad.push(format!("{name}:{}", i + 1));
            }
        }
    }
    let mut problems: Vec<String> = Vec::new();
    if !bad.is_empty() {
        problems.push(format!(
            "own numeric field bypassing the shared widget row (widgets::param_row / plain_row): {}. \
         Such a number has its own limits and its own unit — that is a second source of truth about them \
         (rule “one widget, not a copy”)",
            bad.join(", ")
        ));
    }

    // --- 2. action buttons are reachable in a LOW window ---------------------
    let openers = window_openers();
    let known: std::collections::HashSet<&str> = WINDOWS.iter().map(|(id, _)| *id).collect();
    for (id, _, _) in &openers {
        assert!(known.contains(id), "the window table has “{id}”, which is not in the WINDOWS registry");
    }
    for (id, _) in WINDOWS {
        assert!(
            openers.iter().any(|(o, _, _)| o == id),
            "window “{id}” is in the registry, but it is missing from the t779 table: \
             the form contract must be checked for EVERY window or have a reason"
        );
    }
    for (id, how, closes) in openers {
        let open = match how {
            OpenWin::Cant(why) => {
                assert!(
                    why.chars().count() >= 25,
                    "window “{id}”: the reason “{why}” is shorter than 25 characters — this way an excuse \
                     becomes cheaper than the check"
                );
                continue;
            }
            OpenWin::By(f) => f,
        };
        // a LOW window: the contents are deliberately above the screen
        let mut h = crate::layout_tests::harness_sized(1100.0, 420.0);
        open(&mut h);
        h.step();
        h.step();
        let screen = h.ctx.content_rect();
        match closes {
            Closes::Titlebar { title, why } => {
                assert!(
                    why.chars().count() >= 25,
                    "window “{id}”: the reason “{why}” is shorter than 25 characters"
                );
                // the title is drawn and visible — so the cross is reachable
                let t = title();
                use egui_kittest::kittest::Queryable;
                let seen = h
                    .query_all_by_label_contains(&t)
                    .map(|n| n.rect())
                    .any(|r| screen.contains_rect(r));
                if !seen {
                    problems.push(format!(
                        "“{id}”: the title “{t}” is not visible on screen — the cross that closes \
                         the window is unreachable"
                    ));
                }
            }
            Closes::ActionShort { why } => {
                assert!(why.chars().count() >= 25, "window “{id}”: the reason “{why}” is shorter than 25 characters");
                // “short” is measurable: as many rows as fit
                // without scrolling on any screen.
                use egui_kittest::kittest::{NodeT, Queryable};
                let rows = h
                    .query_all_by_label_contains("")
                    .filter_map(|n| n.accesskit_node().label().map(|l| l.to_string()))
                    .count();
                let mut bare = crate::layout_tests::harness_sized(1100.0, 420.0);
                bare.step();
                let base = bare
                    .query_all_by_label_contains("")
                    .filter_map(|n| n.accesskit_node().label().map(|l| l.to_string()))
                    .count();
                let own = rows.saturating_sub(base);
                if own > SHORT_WINDOW_ROWS {
                    problems.push(format!(
                        "“{id}” is declared short, but it shows {own} of its own rows (limit \
                         {SHORT_WINDOW_ROWS}) — so it needs scrolling"
                    ));
                }
                let labels = action_labels();
                let found = labels
                    .iter()
                    .flat_map(|l| h.query_all_by_label(l).map(|n| n.rect()).collect::<Vec<_>>())
                    .collect::<Vec<_>>();
                if !found.iter().any(|r| screen.contains_rect(*r)) {
                    problems.push(format!("“{id}”: action buttons are unreachable"));
                }
            }
            Closes::Action => {
                // The WINDOW BODY LIVES IN A SCROLL.
                // It is checked by the state of the scroll itself in egui’s memory:
                // the window is clamped by the screen and draws clipped nodes
                // with TRUNCATED rectangles —
                // neither a “node beyond the edge” nor “hidden rows” are visible in the
                // accessibility tree, so the consequence “part of the form is unreachable” is not observable
                // with the kittest instruments. Therefore here is an honest structural
                // check with a named reason: opening a window must create at least one
                // ScrollArea state (that it is not around empty space is held by the
                // live scenario `forms.py`, which turns the mouse wheel in the real
                // window), that is, the scroll really exists in the body.
                let scrolls = |h: &egui_kittest::Harness<'static, crate::app::KtApp>| {
                    h.ctx.memory(|m| m.data.count::<egui::scroll_area::State>())
                };
                let mut bare = crate::layout_tests::harness_sized(1100.0, 420.0);
                bare.step();
                let before = scrolls(&bare);
                let after = scrolls(&h);
                if after <= before {
                    problems.push(format!(
                        "“{id}”: the window body is not in a scroll area (ScrollArea states {after} versus \
                         {before} without the window) — the content that did not fit has nowhere to go"
                    ));
                }
                let labels = action_labels();
                let found: Vec<(String, egui::Rect)> = labels
                    .iter()
                    .flat_map(|l| {
                        use egui_kittest::kittest::Queryable;
                        h.query_all_by_label(l)
                            .map(move |n| (l.clone(), n.rect()))
                            .collect::<Vec<_>>()
                    })
                    .collect();
                if found.is_empty() {
                    problems.push(format!(
                        "“{id}”: not a single action button was found in the window, and the title cross \
                         is not declared as a way to close it"
                    ));
                    continue;
                }
                if !found.iter().any(|(_, r)| screen.contains_rect(*r)) {
                    problems.push(format!(
                        "“{id}”: action buttons are beyond the screen edge {:?} — the window outgrew the screen \
                         and hid its actions (the body must scroll, the buttons must live outside \
                         the scroll)",
                        found.iter().map(|(l, r)| format!("{l} {r:?}")).collect::<Vec<_>>()
                    ));
                }
            }
        }
    }
    assert!(problems.is_empty(), "window form contract violated:\n  {}", problems.join("\n  "));
}

/// Test 783 (R.67): a project of an OLD version opens through its own door —
/// “File → Import project of an older version…” — while the ordinary “Open” rejects it
/// with the file’s version and the name of this door (rule 19: the dialog says where to
/// change the decision). The import repairs `targets: null` in the v5 morphers
/// (the form `untitled2_v26.09.26.otio`) and opens the document with the former path
/// and an asterisk. The reader is not touched by this — on the previous code
/// “Open” answered “metadata.kt is unreadable”, and there was no door.
#[test]
fn t783_older_project_goes_through_import_and_open_names_the_door() {
    use crate::i18n::{k, tr};
    use egui_kittest::kittest::Queryable;
    use crate::app::KtApp;
    use kt_model::{
        ClipEvent, ClipId, ClipKind, MediaId, MediaRef, MorphTargets, Project, ProjectSettings,
    };
    use kt_time::Tick;

    // --- fixture: v5 with null targets on a morpher ----------------------
    let dir = std::env::temp_dir().join(format!("kt-t783-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("old_v5.otio");
    let mut p = Project::new(ProjectSettings {
        fps: 30,
        width: 320,
        height: 180,
        sample_rate: 48000,
        pitch_engine: Default::default(),
        default_shape: Default::default(),
        conform: Default::default(),
        settings_explicit: false, precision: Default::default(),
    });
    p.media.push(MediaRef::new(MediaId(1), "synth:Ramp"));
    p.clips.push(ClipEvent {
        role: None, holds: Vec::new(),
        trackers: Vec::new(),
        r#gen: None,
        gen_auto: Vec::new(),
        gen_source: None,
        overrides: Vec::new(),
        geometry: Default::default(),
        geometry_pos: 0,
        geometry_auto: Vec::new(),
        masks: Default::default(),
        id: ClipId(1),
        link_group: None,
        kind: ClipKind::Video,
        lane: 0,
        start: Tick(0),
        duration: Tick(90_000),
        source_in: Tick(0),
        media: MediaId(1),
        gain_db: 0.0,
        reversed: false,
        fx: vec![],
        fx_bypass: vec![],
        fx_auto: vec![],
        opacity: 1.0,
        fx_off: false,
        fx_in: Vec::new(),
    });
    p.validate().unwrap();
    let text = kt_otio::save_project(&p, &Default::default(), path.parent());
    let mut old: serde_json::Value = serde_json::from_str(&text).unwrap();
    old["metadata"]["kt"]["v"] = serde_json::json!(5);
    old["metadata"]["kt"]["morph_lanes"] = serde_json::json!(1);
    old["metadata"]["kt"]["morphers"] = serde_json::json!([{
        "id": 1, "lane": 0, "start": 0, "duration": 45000,
        "targets": null,
        "patch": { "media": 1, "source_in_delta": 4500 },
    }]);
    std::fs::write(&path, serde_json::to_string_pretty(&old).unwrap()).unwrap();

    // --- “Open” rejects with the version and the name of the door ---------------------
    let err = match KtApp::open(&path) {
        Ok(_) => panic!("v5 with null targets: ordinary Open must not read it"),
        Err(e) => e,
    };
    assert!(err.contains("5"), "error without the file version: {err}");
    assert!(
        err.contains(tr(k::menu::file::IMPORT_OLDER)),
        "error does not name the import item: {err}"
    );
    assert!(!err.contains("unreadable"), "the old text “unreadable” is not an address: {err}");

    // --- the door is in the “File” menu -----------------------------------
    let mut h = crate::layout_tests::harness();
    h.get_by_label(tr(k::menu::file::TITLE)).click();
    h.step();
    h.step();
    let labels = crate::layout_tests::menu_labels(&mut h);
    assert!(
        h.query_by_label(tr(k::menu::file::IMPORT_OLDER)).is_some(),
        "the import item for an old version must be in the “File” menu; visible: {labels:?}"
    );
    h.get_by_label(tr(k::menu::file::TITLE)).click();
    h.step();

    // --- import by path: the same body as the item (without the system dialog)
    h.state_mut().import_older_path(&path);
    h.step();
    h.step();
    let app = h.state();
    // R.70: the import gives an UNNAMED document of its own format with the hint
    // “save as <name>.kt alongside”; the source file is not the project’s path.
    assert_eq!(app.project_path, None, "after import the document has no path: the project file is not yet written");
    assert_eq!(
        app.save_hint.as_deref(),
        Some(path.with_extension("ktren").as_path()),
        "save hint — .kt next to the source"
    );
    assert!(app.dirty_content, "after import the document is marked with edits (asterisk)");
    let doc = app.model.project();
    assert_eq!(doc.clips.len(), 1, "event arrived");
    assert_eq!(doc.morphers.len(), 1, "morpher arrived");
    assert_eq!(doc.morphers[0].targets, MorphTargets::Below, "null became “everything below”");
    let said: Vec<String> = app.notices.iter().map(|n| n.text.clone()).collect();
    assert!(
        said.iter().any(|t| t.contains("null → below")),
        "fix not named in notifications: {said:?}"
    );
    assert!(
        said.iter().any(|t| t.contains(&crate::tf!(k::msg::IMPORT_OLDER_DONE, 5))),
        "import did not report the version: {said:?}"
    );

    // --- saving writes ITS OWN format, and “Open” already reads it itself -------
    let out = crate::app::project_text_of(doc, &Default::default(), None);
    let out_path = dir.join("saved.ktren");
    std::fs::write(&out_path, &out).unwrap();
    let reopened = KtApp::open(&out_path).expect("after import and save the file reads by itself");
    assert_eq!(reopened.model.project().morphers[0].targets, MorphTargets::Below);
    drop(h);
    let _ = std::fs::remove_dir_all(&dir);
}

/// Test 788 (R.67): the link door “Driven…” in the curve block — from the FX window:
/// “this event” → property → a link source with an address; the curve name carries the
/// address, “unbind” returns the keys. On the previous code there was no door: the model
/// and the link tests existed, but there was nothing to assign it to the person with.
#[test]
fn t788_link_door_assigns_a_source() {
    use crate::i18n::{k, tr};
    use egui_kittest::kittest::Queryable;
    let mut h = crate::layout_tests::harness_with_fx_window_two_slots();
    crate::layout_tests::reveal_curve_block(&mut h);
    h.get_by_label(tr(k::fx::DRIVE_BY)).click();
    h.step();
    h.step();
    // the submenu opens by a click (hovering in the harness does not expand it);
    // egui appends an arrow to the submenu button — we search by occurrence
    h.query_all_by_label_contains(tr(k::fx::DRIVE_THIS)).last().expect("“This event” submenu").click();
    h.step();
    h.step();
    // the second slot’s property — by the caption “Effect: parameter”
    let wanted = crate::widgets::param_label("radius_y");
    h.query_all_by_label_contains(&wanted).last().expect("property of the neighboring slot in the list").click();
    h.step();
    h.step();
    let c = h.state().model.project().clips[0].fx_auto[0][0].clone();
    match &c.source {
        kt_model::CurveSource::Link { path, .. } => {
            assert_eq!(path, "self/fx1/radius_y", "link address is wrong");
        }
        other => panic!("link not assigned: {other:?}"),
    }
    let texts: Vec<String> = painted_texts(&h).into_iter().map(|t| t.src).collect();
    assert!(texts.iter().any(|t| t.contains("<- self/fx1/radius_y")), "curve name does not carry the address: {texts:?}");
    // “unbind” — the keys
    h.get_by_label(tr(k::fx::UNLINK)).click();
    h.step();
    h.step();
    assert!(h.state().model.project().clips[0].fx_auto[0][0].source.is_keys(), "“detach” did not restore the keys");
}

/// Test 789b (R.67): the formula help and the field itself are reachable from the FX window
/// (slot), from the generator form and from the head of a reel instance — the block is one.
#[test]
fn t789b_formula_help_reachable_from_every_carrier() {
    use crate::i18n::{k, tr};
    use egui_kittest::kittest::Queryable;
    // slot
    let h = crate::layout_tests::harness_with_fx_window();
    assert!(h.query_by_label(tr(k::fx::HELP)).is_some(), "slot has no help");
    assert!(h.query_by_label(tr(k::fx::DRIVE_BY)).is_some(), "slot has no link door");
    // reel instance
    let (mut h, s) = crate::layout_tests::harness_news_template();
    h.state_mut().open_fx_editor_head(s.b);
    h.step();
    h.step();
    h.get_by_label(tr(k::fx::AUTO_ADD)).click();
    h.step();
    h.step();
    h.query_all_by_label_contains("Font size").last().expect("“Font size” item").click();
    h.step();
    h.step();
    assert!(h.query_by_label(tr(k::fx::HELP)).is_some(), "instance has no help");
    assert!(h.query_by_label(tr(k::fx::DRIVE_BY)).is_some(), "instance has no link door");
}

/// Test 799 (R.67): the guard of the “USER PATH”. Every UI scenario with a kt-app test
/// from t783 on has a `PATH` line in its spec — what the person does and what they see;
/// a scenario without a gesture has the reason in words, not shorter than forty
/// characters. It is checked by RUNNING the script: it is also in `finish.sh`.
///
/// The owner: “HOW MANY TIMES DO I HAVE TO REPEAT SO THAT ALL AGENTS THINK ABOUT THE
/// USER FIRST? … THIS NEEDS RADICAL CHANGE!”.
#[test]
fn t799_ui_scenarios_describe_the_user_path() {
    if cfg!(windows) {
        eprintln!("t799 skipped on Windows: a repository guard run by python3; it runs in the Linux job");
        return;
    }
    // CARGO_MANIFEST_DIR = src/apps/kt-app; the tree root is three levels up
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
    let script = root.join("src/scripts/specs-user-path.py");
    assert!(script.exists(), "guard is not in place: {}", script.display());

    let run = |dir: &std::path::Path| -> (bool, String) {
        let out = std::process::Command::new("python3")
            .arg(&script)
            .arg("--check")
            .current_dir(dir)
            .output()
            .expect("python3 for the spec guard");
        (out.status.success(), String::from_utf8_lossy(&out.stdout).into_owned())
    };

    // 1) on TODAY’S specs — green
    let (ok, said) = run(&root);
    assert!(ok, "the guard is red on the current specs: {said}");

    // 2) for a NEW scenario we delete the PATH line — it must turn red with
    //    the file address and the scenario name
    let specs: Vec<std::path::PathBuf> = ["ui-timeline", "ui-reach"]
        .iter()
        .flat_map(|cap| {
            let mut v = vec![root.join("openspec/specs").join(cap).join("spec.md")];
            if let Ok(rd) = std::fs::read_dir(root.join("openspec/changes")) {
                for e in rd.flatten() {
                    v.push(e.path().join("specs").join(cap).join("spec.md"));
                }
            }
            v
        })
        .filter(|p| p.exists())
        .collect();
    let victim = specs
        .iter()
        .find(|p| std::fs::read_to_string(p).unwrap_or_default().contains("- **PATH**"))
        .cloned()
        .expect("no spec has a PATH line — the rule does not apply at all");
    let orig = std::fs::read_to_string(&victim).unwrap();
    let broken = orig.replacen("- **PATH**", "- **WAS**", 1);
    std::fs::write(&victim, &broken).unwrap();
    let (ok_after, said_after) = run(&root);
    std::fs::write(&victim, &orig).unwrap();
    assert!(!ok_after, "the guard did NOT notice a scenario without a user PATH");
    assert!(
        said_after.contains("scenario") && said_after.contains("spec.md"),
        "the guard is silent about the address: {said_after}"
    );

    // 3) the guard itself stands in finish.sh — otherwise it is green and forgotten
    let finish = std::fs::read_to_string(root.join("src/scripts/finish.sh")).expect("finish.sh");
    assert!(
        finish.contains("specs-user-path.py"),
        "the guard is not called from finish.sh: the rule again holds only as prose"
    );
    assert!(
        finish.contains("live scenario steps"),
        "finish.sh does not print the list of PATH steps — the report again has no pictures"
    );
}

/// Test 823 (R.71): the owner's claims registry is complete and honest. Every numbered item
/// of every `docs/ktprompts/*.txt` has a row in its `<name>-index.md`, a `done` row names a
/// test that exists, a `question` row carries the question. Checked by RUNNING the guard on a
/// COPY of the directory (tests do not write into the tree), and the guard is in `finish.sh`.
///
/// The owner: "make important notes for the agents, tests, etc., so that we do not return to
/// the same kinds of problems".
#[test]
fn t823_the_claims_registry_is_complete_and_honest() {
    if cfg!(windows) {
        eprintln!("t823 skipped on Windows: a repository guard run by python3; it runs in the Linux job");
        return;
    }
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
    let script = root.join("src/scripts/ktprompts-index.py");
    assert!(script.exists(), "guard is not in place: {}", script.display());
    let docs = root.join("docs/ktprompts");

    let run = |dir: &std::path::Path| -> (bool, String) {
        let out = std::process::Command::new("python3")
            .arg(&script)
            .arg("--check")
            .arg("--dir")
            .arg(dir)
            .output()
            .expect("python3 for the claims guard");
        (out.status.success(), String::from_utf8_lossy(&out.stdout).into_owned())
    };

    // 1) the real registries — green, with the count by state for each of the three sources
    let (ok, said) = run(&docs);
    assert!(ok, "the guard is red on the current registries: {said}");
    for src in ["v26.10:", "v26.10.18:", "kkt-26.10.27:"] {
        assert!(said.contains(&format!("ktprompts {src}")), "no counts for {src}: {said}");
    }

    // a corruption is made on a copy: (what to break, what the guard must name)
    let corrupt = |name: &str, edit: &dyn Fn(&std::path::Path)| -> String {
        let tmp = std::env::temp_dir().join(format!("kt-t823-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).unwrap();
        for e in std::fs::read_dir(&docs).unwrap().flatten() {
            std::fs::copy(e.path(), tmp.join(e.file_name())).unwrap();
        }
        edit(&tmp);
        let (ok, said) = run(&tmp);
        let _ = std::fs::remove_dir_all(&tmp);
        assert!(!ok, "the guard did NOT notice the corruption «{name}»: {said}");
        said
    };
    let rewrite = |dir: &std::path::Path, f: &dyn Fn(&str) -> String| {
        let p = dir.join("v26.10-index.md");
        let text = std::fs::read_to_string(&p).unwrap();
        let new = f(&text);
        assert_ne!(new, text, "the corruption changed nothing — the scene is broken");
        std::fs::write(&p, new).unwrap();
    };

    // 2) a deleted row — red with the source line of the item
    let said = corrupt("row", &|d| {
        rewrite(d, &|t| t.lines().filter(|l| !l.starts_with("| T13 |")).collect::<Vec<_>>().join("\n"))
    });
    assert!(said.contains("v26.10.txt:55"), "the guard is silent about the item's address: {said}");

    // 3) a `done` row with a test that does not exist
    let said = corrupt("test", &|d| rewrite(d, &|t| t.replacen("done R.59, t659", "done R.59, t9999", 1)));
    assert!(said.contains("[G2]") && said.contains("t9999"), "the guard missed the dead test: {said}");

    // 4) a `question` row without the question
    let said = corrupt("question", &|d| {
        rewrite(d, &|t| {
            t.lines()
                .map(|l| {
                    if l.starts_with("| U4 |") {
                        let mut c: Vec<&str> = l.split('|').collect();
                        c[4] = " question ";
                        c.join("|")
                    } else {
                        l.to_string()
                    }
                })
                .collect::<Vec<_>>()
                .join("\n")
        })
    });
    assert!(said.contains("[U4]") && said.contains("question"), "the guard missed the empty question: {said}");

    // 5) a fourth source without a registry — red with its file name
    let said = corrupt("source", &|d| {
        std::fs::write(d.join("v99.txt"), "1. a new claim\n").unwrap();
    });
    assert!(said.contains("v99.txt"), "the guard is silent about the source without a registry: {said}");

    // 6) the guard itself stands in finish.sh
    let finish = std::fs::read_to_string(root.join("src/scripts/finish.sh")).expect("finish.sh");
    assert!(finish.contains("ktprompts-index.py"), "the claims guard is not called from finish.sh");
}

/// t800 (R.68): EVERY stage of `finish.sh` names its own cost, and the budget —
/// five minutes — is printed and flagged when exceeded.
///
/// The trigger, verbatim (the owner): “the tests in finish.sh or something like that —
/// take a very long time to run, we need to think of something”. A measurement showed a loop of
/// checks taking 21 minutes, and not one stage named its cost: there was nothing
/// to say about WHAT to speed up. A stage could be quietly moved out of the budget by printing its
/// heading past the wrapper — this is the same class as “red under someone else’s name” (R.55)
/// and “verdict at tail” (R.58), therefore the stage heading is printed only by the wrapper,
/// and the guard checks this.
#[test]
fn t800_finish_stages_name_their_price() {
    if cfg!(windows) {
        eprintln!("t800 skipped on Windows: a repository guard run by python3; it runs in the Linux job");
        return;
    }
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
    let script = root.join("src/scripts/finish-budget.py");
    let finish_path = root.join("src/scripts/finish.sh");
    assert!(script.exists(), "no cost accounting: {}", script.display());

    let run = |args: &[&str]| -> (bool, String) {
        let out = std::process::Command::new("python3")
            .arg(&script)
            .args(args)
            .current_dir(&root)
            .output()
            .expect("python3 for cost accounting");
        let mut said = String::from_utf8_lossy(&out.stdout).into_owned();
        said.push_str(&String::from_utf8_lossy(&out.stderr));
        (out.status.success(), said)
    };

    // 1) a self-check of the accounting: the overrun is named, the budget is named, a red
    //    stage is named red, a broken accounting turns red
    let (ok, said) = run(&["--selftest"]);
    assert!(ok, "the cost accounting self-check is red: {said}");

    // 2) every stage of the script goes through the timing wrapper
    let (ok, said) = run(&["--check-script", "src/scripts/finish.sh"]);
    assert!(ok, "the stage prints a header outside the measurement: {said}");

    // 3) a heading placed outside the wrapper is caught on the REAL script, not only
    //    on synthetic input: without this check the guard could look in the wrong place
    let finish = std::fs::read_to_string(&finish_path).expect("finish.sh");
    let broken = format!("{finish}\necho \"== stage outside the budget ==\"\n");
    let tmp = root.join("src/target/t800-finish-probe.sh");
    std::fs::create_dir_all(tmp.parent().unwrap()).ok();
    std::fs::write(&tmp, &broken).unwrap();
    let (ok_after, said_after) = run(&["--check-script", "src/target/t800-finish-probe.sh"]);
    std::fs::remove_file(&tmp).ok();
    assert!(!ok_after, "the guard did NOT notice a stage outside the measurement");
    assert!(
        said_after.contains("outside the stage wrapper") && said_after.contains("stage outside the budget"),
        "the guard is silent about the stage address: {said_after}"
    );

    // 4) the script really calls the accounting and holds the stages named by the spec:
    //    the workshop run is a stage of THIS script, a separate kt-gpu stage
    //    was removed as a duplicate (R.68)
    for (need, why) in [
        ("finish-budget.py --report", "the script does not print the table of stage costs"),
        ("workshop tests", "the workshop run did not become a script stage"),
        ("live scenarios", "live scenario stage disappeared"),
    ] {
        assert!(finish.contains(need), "{why} (no “{need}”)");
    }
    assert!(
        !finish.contains("cargo test -p kt-gpu"),
        "the kt-gpu stage remained a duplicate of the workshop run (R.68)"
    );
}

/// Is there a live check on the machine? Without Xvfb and a built program there is nowhere
/// to run the guard scenarios — the test is skipped, NAMING the reason (a vacuous skip
/// without a reason is “green because nothing was checked”, lesson of t194).
fn live_check_available(root: &std::path::Path) -> Option<String> {
    if std::process::Command::new("sh")
        .args(["-c", "command -v Xvfb"])
        .output()
        .map(|o| !o.status.success())
        .unwrap_or(true)
    {
        return Some("no Xvfb (sudo apt install xvfb openbox)".into());
    }
    if !root.join("target/debug/kinetren").exists() {
        return Some("no target/debug/kinetren (cargo build -p kt-app)".into());
    }
    None
}

fn run_live_check(
    root: &std::path::Path,
    out: &str,
    workers: &str,
    display: &str,
    names: &[&str],
) -> (bool, String) {
    let out = std::process::Command::new("./scripts/live-check.sh")
        .args(names)
        .env("KT_LIVE_WORKERS", workers)
        // its own run directory for EACH test: a real run of live scenarios or the other
        // guard may go on alongside, and `live-check.sh` cleans the directory of verdicts at
        // its start — t801 and t802 in one folder wiped each other's verdicts (CI of
        // 94e36e9e: t801's re-run verdict was gone, change ci-green-again)
        .env("KT_LIVE_OUT", root.join(out).to_string_lossy().as_ref())
        // its own screen numbers for EACH test: the tests run in parallel, and two runs on the same
        // screens would open windows on each other
        .env("KT_LIVE_DISPLAY", display)
        .current_dir(root)
        .output()
        .expect("scripts/live-check.sh");
    let mut said = String::from_utf8_lossy(&out.stdout).into_owned();
    said.push_str(&String::from_utf8_lossy(&out.stderr));
    (out.status.success(), said)
}

/// t801 (R.68): a red in parallel is re-run ALONE, and only the
/// second failure is the verdict.
///
/// The rule “a test that fails under load is re-run separately” has been recorded since R.59
/// (§468: a second run alongside turned green scenarios red), but it was executed by
/// the agent’s memory. The owner allowed parallelism together with the mechanism —
/// so the mechanism must be checkable, and the re-run must be VISIBLE in the report:
/// a silent re-run would turn a flake into an invisible thing.
#[test]
fn t801_red_scenario_is_rerun_alone() {
    let root = workspace_root();
    if let Some(why) = live_check_available(&root) {
        eprintln!("t801 skipped: {why}");
        return;
    }
    // the run remembers the fake “red the first time” in a file — we remove it
    let mark = root.join("target/live-guard-t801/_flaky/already-ran");
    std::fs::remove_file(&mark).ok();

    let (ok, said) = run_live_check(&root, "target/live-guard-t801", "2", ":80", &["_flaky", "_red"]);
    assert!(!ok, "a run with an always-red scenario must be red:\n{said}");
    assert!(
        said.contains("PASSED ON THE SECOND TRY") && said.contains("_flaky"),
        "a solo rerun is not named in the report:\n{said}"
    );
    assert!(
        said.contains("RED TWICE") && said.contains("_red"),
        "a scenario that failed twice is not named red:\n{said}"
    );
    let verdict = std::fs::read_to_string(root.join("target/live-guard-t801/verdicts/_flaky"))
        .unwrap_or_default();
    assert_eq!(verdict, "ok", "the re-run scenario stayed red");

    // a single run re-runs NOTHING: there a red result is the verdict
    std::fs::remove_file(&mark).ok();
    let (ok1, said1) = run_live_check(&root, "target/live-guard-t801", "1", ":80", &["_flaky"]);
    assert!(!ok1, "a solo run must report red as it is:\n{said1}");
    assert!(
        said1.contains("the run is already single-process"),
        "a solo run silently re-ran the scenario:\n{said1}"
    );
}

/// t2210 (test-hygiene, found-defects 163 and 165): a run starts in an EMPTY scenario folder, and the
/// lone retry keeps the red first try beside its own. `renderregion` went red twice on a
/// `geom.json.crash.json` a build of the day before had left; and the retry overwrote the first
/// try's screenshots, dumps and log, so a red that went green alone left nothing to read.
#[test]
fn t2210_a_run_starts_clean_and_the_retry_keeps_the_first_try() {
    let root = workspace_root();
    if let Some(why) = live_check_available(&root) {
        eprintln!("t2210 skipped: {why}");
        return;
    }
    let out = root.join("target/live-guard-t2210");
    // what an earlier run left: `_flaky` goes red on it, so the first try must not see it
    std::fs::create_dir_all(out.join("_flaky")).unwrap();
    std::fs::write(out.join("_flaky/stale.mark"), "").unwrap();
    std::fs::create_dir_all(out.join("_red")).unwrap();
    std::fs::write(out.join("_red/first-try-of-yesterday"), "").unwrap();
    let (ok, said) = run_live_check(&root, "target/live-guard-t2210", "2", ":88", &["_flaky", "_red"]);
    assert!(!ok, "a run with an always-red scenario must be red:\n{said}");
    assert!(
        said.contains("PASSED ON THE SECOND TRY") && said.contains("_flaky"),
        "a file of an earlier run reached the first try, or the retry lost the first try:\n{said}"
    );
    assert!(!out.join("_flaky/stale.mark").exists(), "the folder was not emptied before the run");
    // the retry's folder holds the first try whole: its mark, what it said, its screenshot
    assert!(out.join("_flaky/first-try/already-ran").exists(), "the first try's files are gone");
    let first = std::fs::read_to_string(out.join("_flaky/first-try/said.txt")).unwrap_or_default();
    assert!(first.contains("red the first time"), "the first try's lines are not kept: {first:?}");
    let retry = std::fs::read_to_string(out.join("_flaky/said.txt")).unwrap_or_default();
    assert!(retry.contains("green the second time"), "the retry's lines are not in its folder: {retry:?}");
    assert!(out.join("_red/first-try/01-step-red.png").exists(), "a red-twice scenario lost its first try");
    assert!(out.join("_red/01-step-red.png").exists(), "the retry left no screenshot");
    assert!(
        !out.join("_red/first-try/first-try-of-yesterday").exists() && !out.join("_red/first-try-of-yesterday").exists(),
        "an earlier run's file survived into this run's folders"
    );
    assert!(said.contains("first-try"), "the report does not say where the first try is:\n{said}");
}

/// t802 (R.68): the workers do not see each other — their own screen and their own storage.
///
/// This is precisely the closed cause of the ban on “two threads”: two kt-app on one
/// screen is aiming at someone else’s window (`probe.window()` searches by WM_CLASS), and a shared
/// storage mixes the workplace, the presets and the locks.
#[test]
fn t802_workers_are_isolated() {
    let root = workspace_root();
    if let Some(why) = live_check_available(&root) {
        eprintln!("t802 skipped: {why}");
        return;
    }
    let (ok, said) = run_live_check(&root, "target/live-guard-t802", "3", ":84", &["_env1", "_env2", "_env3"]);
    assert!(ok, "stand-in scenarios must be green:\n{said}");
    let mut displays = std::collections::BTreeSet::new();
    let mut stores = std::collections::BTreeSet::new();
    for n in ["_env1", "_env2", "_env3"] {
        let p = root.join("target/live-guard-t802").join(n).join("env.json");
        let text = std::fs::read_to_string(&p).unwrap_or_else(|e| panic!("{}: {e}", p.display()));
        let get = |key: &str| -> String {
            text.split(&format!("\"{key}\": \""))
                .nth(1)
                .and_then(|s| s.split('"').next())
                .unwrap_or_default()
                .to_string()
        };
        displays.insert(get("display"));
        stores.insert(get("store"));
    }
    assert_eq!(displays.len(), 3, "workers share the display: {displays:?}");
    assert_eq!(stores.len(), 3, "workers share the store: {stores:?}");
    assert!(
        said.contains("workers 3"),
        "the run did not say how many workers it used:\n{said}"
    );
}

/// t3735 (found-defects 907): a live scenario cannot end green beside a FAILURE it printed. The guard refuses
/// a scenario that drops `main`'s code, and a process whose rig printed a FAILURE ends with 1 whatever
/// its last line did.
#[test]
fn t3735_a_scenario_cannot_drop_its_verdict() {
    if cfg!(windows) {
        eprintln!("t3735 skipped on Windows: a repository guard run by python3; it runs in the Linux job");
        return;
    }
    let root = workspace_root();
    let sandbox = std::env::temp_dir().join(format!("kt-t3735-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&sandbox);
    std::fs::create_dir_all(sandbox.join("live")).unwrap();
    std::fs::copy(root.join("scripts/live/kt_live.py"), sandbox.join("live/kt_live.py")).unwrap();
    std::fs::copy(root.join("scripts/ui-probe.py"), sandbox.join("ui-probe.py")).unwrap();
    let py = |args: &[&std::ffi::OsStr]| {
        let o = std::process::Command::new("python3").args(args).current_dir(&root).output().expect("python3");
        let said = format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr));
        (o.status.code(), said)
    };
    let guard = |last: &str| {
        let text = format!("import sys\n\n\ndef main(out):\n    return 1\n\n\nif __name__ == \"__main__\":\n    {last}\n");
        std::fs::write(sandbox.join("live/_t3735.py"), text).unwrap();
        py(&[root.join("scripts/live-sleeps.py").as_os_str(), "--check".as_ref(), "--scripts".as_ref(), sandbox.as_os_str()])
    };
    let (code, said) = guard("main(sys.argv[1])");
    assert!(code != Some(0) && said.contains("_t3735.py:9: the scenario drops its verdict"), "{said}");
    let (_, said) = guard("sys.exit(main(sys.argv[1]))");
    assert!(!said.contains("drops its verdict"), "{said}");
    let rig = |then: &str| {
        let code = format!("import sys\nsys.path.insert(0, r'{}')\nimport kt_live\n{then}", root.join("scripts/live").display());
        py(&["-c".as_ref(), code.as_ref()]).0
    };
    assert_eq!(rig("sys.exit(0)"), Some(0));
    assert_eq!(rig("kt_live.FAILED.append('the red is not green')\nsys.exit(0)"), Some(1));
    let _ = std::fs::remove_dir_all(&sandbox);
}

/// t803 (R.68): live scenarios wait for the PROGRAM, not for the clock.
///
/// Measurement of the round: 96% of a live run’s time is unconditional sleep (`nestparam`:
/// 130.5 s of 135.9 in 591 calls). The rule in prose would hold here only until the
/// next scenario, so it is held by the guard: raw pauses do not exist in scenarios; in the harness
/// they live in `pause`/`_poll`, and each `pause` has a reason in words not shorter than forty
/// characters (the same measure as the PATH guard).
#[test]
fn t803_live_scenarios_wait_for_the_program() {
    if cfg!(windows) {
        eprintln!("t803 skipped on Windows: a repository guard run by python3; it runs in the Linux job");
        return;
    }
    let root = workspace_root();
    let guard = root.join("scripts/live-sleeps.py");
    assert!(guard.exists(), "guard is not in place: {}", guard.display());
    // OWN COPY OF THE TREE (R.69): the test checks the guards by VIOLATIONS, while the working tree is
    // read at the same time by a neighbouring test (t808). A stand-in scenario placed in the working
    // `scripts/live` made the neighbour’s verdict random —
    // the very “flake by construction” that this round removes.
    let sandbox = std::env::temp_dir().join(format!("kt-t803-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&sandbox);
    std::fs::create_dir_all(sandbox.join("live")).unwrap();
    for entry in std::fs::read_dir(root.join("scripts/live")).unwrap().flatten() {
        if entry.path().extension().is_some_and(|e| e == "py") {
            std::fs::copy(entry.path(), sandbox.join("live").join(entry.file_name())).unwrap();
        }
    }
    std::fs::copy(root.join("scripts/ui-probe.py"), sandbox.join("ui-probe.py")).unwrap();
    let run = |scripts: &std::path::Path| -> (bool, String) {
        let out = std::process::Command::new("python3")
            .arg(&guard)
            .arg("--check")
            .arg("--scripts")
            .arg(scripts)
            .current_dir(&root)
            .output()
            .expect("python3 for the pause guard");
        let mut said = String::from_utf8_lossy(&out.stdout).into_owned();
        said.push_str(&String::from_utf8_lossy(&out.stderr));
        (out.status.success(), said)
    };
    let real = root.join("scripts");

    let (ok, said) = run(&real);
    assert!(ok, "the guard is red on today’s scenarios: {said}");

    // a raw pause in a SCENARIO — red with the address
    let probe = sandbox.join("live/_t803_probe.py");
    std::fs::write(&probe, "import time\n\n\ndef main(out):\n    time.sleep(0.5)\n").unwrap();
    let (ok_raw, said_raw) = run(&sandbox);
    std::fs::remove_file(&probe).ok();
    assert!(!ok_raw, "the guard did not notice a raw pause in a scenario");
    assert!(
        said_raw.contains("_t803_probe.py") && said_raw.contains("raw `time.sleep`"),
        "the guard is silent about the pause address: {said_raw}"
    );

    // a pause without a clear reason — also red
    std::fs::write(
        &probe,
        "from kt_live import pause\n\n\ndef main(out):\n    pause(0.1, \"required\")\n",
    )
    .unwrap();
    let (ok_short, said_short) = run(&sandbox);
    std::fs::remove_file(&probe).ok();
    assert!(!ok_short, "the guard accepted an excuse instead of a pause reason");
    assert!(
        said_short.contains("the reason for the pause is shorter than"),
        "the guard did not name the short reason: {said_short}"
    );

    // the working tree stays untouched all this time
    let (ok_real, said_real) = run(&real);
    assert!(ok_real, "the working tree turned red from the guard test: {said_real}");
    let _ = std::fs::remove_dir_all(&sandbox);
}

/// t805 (R.68): the channel of the rig is dead without the environment variable; frames are counted
/// by the drawing, and “clean” means zero open windows.
///
/// The rig opens projects one after another in one process, and the proof of cleanliness
/// must be observable BEFORE the first gesture: otherwise a state leak between
/// scenarios gives “green because we looked in the wrong place”.
#[test]
fn t805_bench_channel_is_dead_without_env() {
    // 1) the product has no channel: no variable — no commands
    assert!(
        !crate::bench::enabled(),
        "bench channel is enabled without KT_LIVE_CTL — in the product it must be dead"
    );
    let dir = std::env::temp_dir().join("kt-t805");
    std::fs::create_dir_all(&dir).ok();
    let ctl = dir.join("ctl");
    std::fs::write(&ctl, "1 open /tmp/no-such.otio\n").unwrap();
    assert!(crate::bench::poll().is_none(), "the disabled channel read a command");
    std::fs::remove_file(&ctl).ok();

    // 2) the frame number grows FROM THE DRAWING
    let mut h = crate::layout_tests::harness();
    let before = crate::bench::frames();
    h.step();
    h.step();
    let after = crate::bench::frames();
    assert!(
        after >= before + 2,
        "the frame counter does not count drawing: {before} → {after}"
    );

    // 3) “clean” is zero windows; an open window is visible, a closed one is not
    assert_eq!(
        crate::bench::open_windows(&h.ctx),
        0,
        "a fresh program reported open windows"
    );
    h.state_mut().open_project_settings();
    h.step();
    h.step();
    assert!(
        crate::bench::open_windows(&h.ctx) >= 1,
        "the open settings window is not visible to the window counter"
    );
}

/// t804 (R.68): the live coverage report — what the person has NOT touched with the mouse even once.
///
/// The owner’s decision: “click through the complicated moments, or those nobody has clicked even once.”
/// To keep “even once” from being a matter of taste, the machine counts it: the program
/// publishes the rectangles of named widgets, the scenarios click them, and the report
/// names the difference. Only FALSE things make the report red: a scenario aims at a place
/// that does not exist, or a spec refers to a live scenario that is gone — that is, a check
/// “moved” into the headless harness and dropped there,
/// instead of having its address replaced.
///
/// **The move names the NEW ADDRESS** (R.68, task 5.2). The `MIGRATED` registry in the
/// guard is the list “scenario → the tests that hold its assertions”;
/// the guard requires that the scenario file be gone AND that every named test exist
/// in the sources. Without the registry, “move to non-gui” and “delete” are
/// indistinguishable by the tree — exactly the substitution that the rule
/// “tests from specs are not weakened” protects against.
#[test]
fn t804_live_coverage_names_untouched_places() {
    if cfg!(windows) {
        eprintln!("t804 skipped on Windows: a repository guard run by python3; it runs in the Linux job");
        return;
    }
    let root = workspace_root();
    let guard = root.join("scripts/live-coverage.py");
    assert!(guard.exists(), "guard is not in place: {}", guard.display());
    let run = |extra: &[&str]| -> (bool, String) {
        let out = std::process::Command::new("python3")
            .arg(&guard)
            .args(extra)
            .current_dir(&root)
            .output()
            .expect("python3 for the coverage report");
        let mut said = String::from_utf8_lossy(&out.stdout).into_owned();
        said.push_str(&String::from_utf8_lossy(&out.stderr));
        (out.status.success(), said)
    };

    // The guard on a COPY of the scenario folder (KT_LIVE_DIR), changed by `edit`: the real
    // folder is shared with tests running in parallel (t807/t808 glob it), and a crash between
    // "remove" and "put back" would have lost a scenario from the tree (seen on the CI runner).
    let run_on_copy = |tag: &str, edit: &dyn Fn(&std::path::Path)| -> (bool, String) {
        let copy = std::env::temp_dir().join(format!("kt-t804-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&copy);
        std::fs::create_dir_all(&copy).unwrap();
        for e in std::fs::read_dir(root.join("scripts/live")).unwrap() {
            let p = e.unwrap().path();
            if p.extension().is_some_and(|x| x == "py") {
                std::fs::copy(&p, copy.join(p.file_name().unwrap())).unwrap();
            }
        }
        edit(&copy);
        let out = std::process::Command::new("python3")
            .arg(&guard)
            .arg("--check")
            .current_dir(&root)
            .env("KT_LIVE_DIR", &copy)
            .output()
            .expect("python3 for the coverage report");
        let _ = std::fs::remove_dir_all(&copy);
        let mut said = String::from_utf8_lossy(&out.stdout).into_owned();
        said.push_str(&String::from_utf8_lossy(&out.stderr));
        (out.status.success(), said)
    };

    // 1) today’s tree: the report names the number of untouched places
    let (ok, said) = run(&["--check"]);
    assert!(ok, "the coverage guard is red on the current tree: {said}");
    assert!(
        said.contains("never touched with the mouse") || said.contains("NEVER touched with the mouse"),
        "the report did not name the untouched places: {said}"
    );

    // 2) a scenario aims at a place the program does not publish
    let (ok_phantom, said_phantom) = run_on_copy("phantom", &|d| {
        std::fs::write(
            d.join("_t804_probe.py"),
            "def main(out):\n    app.click_probe(\"nonexistentprobe.at_all\", \"place\")\n",
        )
        .unwrap()
    });
    assert!(!ok_phantom, "the guard did not notice aiming at a nonexistent place");
    assert!(
        said_phantom.contains("nonexistentprobe"),
        "the guard did not name the nonexistent place: {said_phantom}"
    );

    // 3) a live scenario named by the spec has disappeared from disk — red:
    //    the check’s move MUST change the address, not drop the scenario
    assert!(root.join("scripts/live/deadend.py").exists(), "live scenario deadend.py");
    let (ok_gone, said_gone) =
        run_on_copy("gone", &|d| std::fs::remove_file(d.join("deadend.py")).unwrap());
    assert!(!ok_gone, "the guard did not notice a vanished scenario of the spec");
    assert!(
        said_gone.contains("deadend.py"),
        "the guard did not name the vanished scenario: {said_gone}"
    );

    // 4) the report names the move registry and its new addresses
    let (_, full) = run(&[]);
    assert!(
        full.contains("moved to headless"),
        "the report did not name which checks moved to headless: {full}"
    );

    // 5) a scenario declared moved has returned to disk — red:
    //    otherwise the registry would diverge from the tree and stop meaning anything
    let (ok_back, said_back) = run_on_copy("back", &|d| {
        std::fs::write(d.join("nestzero.py"), "if __name__ == \"__main__\":\n    pass\n").unwrap()
    });
    assert!(!ok_back, "the guard did not notice a returned scenario that had moved");
    assert!(
        said_back.contains("nestzero.py"),
        "the guard did not name the returned scenario: {said_back}"
    );
}

/// t806 (R.68, task 5.3): the DRIVE VERBS of the track have a live aim.
///
/// The owner’s decision in this round: “click through the complicated moments or those
/// nobody has clicked even once”. The live coverage report named ten such places,
/// and all ten are a second path to what `track.py` does with badges: the menu items of
/// the row and the controls of the track window. The live scenario
/// `trackverbs.py` clicked them through.
///
/// The guard holds what has been reached from BOTH sides, because they can diverge
/// in different ways:
///
/// * the program stopped publishing the rectangle of an item — the live
///   scenario has nothing to aim at, and it turns red with “the program gave up
///   the rectangle”, without saying that the cause is the removed probe;
/// * the scenario stopped pressing the item — the coverage quietly moved back, and
///   this could be noticed only by comparing two reports.
///
/// t741 next to it checks ANOTHER thing: that the set of items is complete and that an item with
/// a badge leads to one command. It looks at the captions and does not know whether
/// the item has an address for the mouse.
#[test]
fn t806_track_verbs_have_a_live_aim() {
    let root = workspace_root();
    // “a place of the program” → where the program publishes it
    let places: [(&str, &str); 10] = [
        ("track.menu.props", "timeline.rs"),
        ("track.menu.mute", "timeline.rs"),
        ("track.menu.solo", "timeline.rs"),
        ("track.menu.lock", "timeline.rs"),
        ("track.menu.fx", "timeline.rs"),
        ("track.mute", "track_window.rs"),
        ("track.solo", "track_window.rs"),
        ("track.lock", "track_window.rs"),
        ("track.blend.", "track_window.rs"),
        ("track.cancel", "track_window.rs"),
    ];
    let scenario_path = root.join("scripts/live/trackverbs.py");
    let scenario = std::fs::read_to_string(&scenario_path)
        .unwrap_or_else(|e| panic!("live track-verbs scenario is absent: {e}"));
    let mut problems: Vec<String> = Vec::new();
    for (name, file) in places {
        let src = std::fs::read_to_string(root.join("apps/kt-app/src").join(file))
            .unwrap_or_else(|e| panic!("cannot read {file}: {e}"));
        if !src.contains(&format!("\"{name}")) {
            problems.push(format!(
                "the program no longer publishes “{name}” to {file} — the live \
                 track-verbs scenario has nothing to aim at"
            ));
        }
        if !scenario.contains(&format!("\"{name}")) {
            problems.push(format!(
                "live scenario trackverbs.py does not press “{name}” — coverage slipped back \
                 silently (R.68, task 5.3)"
            ));
        }
    }
    assert!(problems.is_empty(), "track verbs without a live aim:\n  {}", problems.join("\n  "));
}

/// t808 (R.69): sleep is enumerated in ALL the live check and has a limit.
///
/// Two defects of the rule, found by the R.69 measurement, both about the rule
/// not holding what it promised:
///
/// * the pause guard looked at the harness and the scenarios and did NOT look at the mouse and keyboard
///   driver (`scripts/ui-probe.py`) — 123 s of the 387 s of sleep of the whole live
///   run lived outside its scope. Sleep hidden in the driver is no different
///   from sleep in the harness, and more dangerous, because it lives in a DEFAULT VALUE
///   of an argument: at the site of the gesture it is not seen at all;
/// * “a reason in words” proved a weak measure: all 265 s of sleep in the harness
///   were legitimate; each pause had an explanation longer than forty characters.
///   Therefore a ratchet limit appeared on the sum of the DECLARED seconds, like
///   `UNTOUCHED_LIMIT` in the coverage report (R.68).
///
/// The limit is static not by accident: it depends neither on the machine
/// nor on how many times the gesture was called. A verdict on the ACTUAL sleep would catch the load
/// instead of a regression — the actual number is printed by the run (`live-check.sh`).
#[test]
fn t808_live_sleep_is_enumerable_everywhere_and_capped() {
    if cfg!(windows) {
        eprintln!("t808 skipped on Windows: a repository guard run by python3; it runs in the Linux job");
        return;
    }
    let root = workspace_root();
    let guard = root.join("scripts/live-sleeps.py");
    let driver = root.join("scripts/ui-probe.py");
    assert!(guard.exists() && driver.exists(), "guard or driver is not in place");
    // OWN COPY OF THE TREE: the test checks the guards by VIOLATIONS, while the working tree
    // is read at the same time by a neighbouring test (t803) — by its own process under nextest
    // or by its own thread under `cargo test`. Corrupting a shared file would make the neighbour’s
    // verdict random; this is exactly the “flake by construction” that the round removes,
    // so the rule extends to its own tests too.
    let sandbox = std::env::temp_dir().join(format!("kt-t808-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&sandbox);
    std::fs::create_dir_all(sandbox.join("live")).unwrap();
    for entry in std::fs::read_dir(root.join("scripts/live")).unwrap().flatten() {
        if entry.path().extension().is_some_and(|e| e == "py") {
            std::fs::copy(entry.path(), sandbox.join("live").join(entry.file_name())).unwrap();
        }
    }
    let sandbox_driver = sandbox.join("ui-probe.py");
    std::fs::copy(&driver, &sandbox_driver).unwrap();
    let run = |scripts: &std::path::Path| -> (bool, String) {
        let out = std::process::Command::new("python3")
            .arg(&guard)
            .arg("--check")
            .arg("--scripts")
            .arg(scripts)
            .current_dir(&root)
            .output()
            .expect("python3 for the pause guard");
        let mut said = String::from_utf8_lossy(&out.stdout).into_owned();
        said.push_str(&String::from_utf8_lossy(&out.stderr));
        (out.status.success(), said)
    };
    let real = root.join("scripts");

    // 1) today’s tree is green, and the guard NAMES the budget and the driver’s sleep
    let (ok, said) = run(&real);
    assert!(ok, "guard is red on the current tree: {said}");
    assert!(
        said.contains("declared sleep of the live check") && said.contains("against a limit of"),
        "the guard did not name the sum of the declared sleep and the limit: {said}"
    );
    assert!(
        said.contains("in the driver"),
        "the guard did not name the sleep of the mouse and keyboard driver: {said}"
    );

    // the copy is clean in exactly the same way as the working tree
    let (ok_copy, said_copy) = run(&sandbox);
    assert!(ok_copy, "the tree copy is red before any damage: {said_copy}");

    // 2) a raw pause IN THE DRIVER — red with the address (previously invisible)
    let saved = std::fs::read_to_string(&sandbox_driver).expect("driver is readable");
    std::fs::write(
        &sandbox_driver,
        format!("{saved}\n\ndef _t808_probe():\n    time.sleep(0.5)\n"),
    )
    .unwrap();
    let (ok_drv, said_drv) = run(&sandbox);
    std::fs::write(&sandbox_driver, &saved).unwrap();
    assert!(!ok_drv, "the guard did not notice a raw pause in the driver");
    assert!(
        said_drv.contains("ui-probe.py") && said_drv.contains("_t808_probe"),
        "the guard did not name the pause address in the driver: {said_drv}"
    );

    // 3) sleep above the declared limit — red with the most expensive pause
    let bumped = saved.replace("def move(x, y, pause=0.05):", "def move(x, y, pause=9.5):");
    assert_ne!(bumped, saved, "scene: the driver’s pause default is found");
    std::fs::write(&sandbox_driver, &bumped).unwrap();
    let (ok_budget, said_budget) = run(&sandbox);
    assert!(!ok_budget, "the guard missed a sleep above the declared limit");
    assert!(
        said_budget.contains("exceeded the limit") && said_budget.contains("the most expensive pause"),
        "the guard did not name the overspend and its source: {said_budget}"
    );

    // the working tree stays untouched all this time
    let (ok_real, said_real) = run(&real);
    assert!(ok_real, "the working tree turned red from the guard test: {said_real}");
    let _ = std::fs::remove_dir_all(&sandbox);
}

/// t807 (R.69): THE GESTURE ITSELF waits for input read by the program, not for the clock.
///
/// R.68 built the wait on an observed event (`wait_frame`,
/// `wait_seen`, `settle`) and brought it to the PROBES — but the gestures themselves stayed on
/// the clock: 539 s of actual sleep out of a 1587 s run. The difference is not only in
/// minutes: a fixed pause does not stretch under load, and this is exactly the
/// class of false reds because of which the parallelism ban lived through
/// nine rounds (§468).
///
/// The guard is needed because in prose the rule has already failed to hold once:
/// the decision “wait for the event” was recorded in R.68 and did not reach the gestures.
/// The same guard also caught a real loss in this round — the body of a drag, left
/// accidentally unchanged after bisection, when all runs were green.
#[test]
fn t807_a_gesture_waits_for_input_the_program_has_read() {
    if cfg!(windows) {
        eprintln!("t807 skipped on Windows: a repository guard run by python3; it runs in the Linux job");
        return;
    }
    let root = workspace_root();
    let guard = root.join("scripts/live-sleeps.py");
    let framework = root.join("scripts/live/kt_live.py");
    assert!(guard.exists() && framework.exists(), "guard or framework is not in place");
    // its own copy of the tree: the test breaks the harness on purpose, while nearby the same guard
    // runs t803 and t808 (see their analysis — a shared file made the neighbour’s verdict
    // random)
    let sandbox = std::env::temp_dir().join(format!("kt-t807-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&sandbox);
    std::fs::create_dir_all(sandbox.join("live")).unwrap();
    for entry in std::fs::read_dir(root.join("scripts/live")).unwrap().flatten() {
        if entry.path().extension().is_some_and(|e| e == "py") {
            std::fs::copy(entry.path(), sandbox.join("live").join(entry.file_name())).unwrap();
        }
    }
    std::fs::copy(root.join("scripts/ui-probe.py"), sandbox.join("ui-probe.py")).unwrap();
    let sandbox_fw = sandbox.join("live/kt_live.py");
    let run = |scripts: &std::path::Path| -> (bool, String) {
        let out = std::process::Command::new("python3")
            .arg(&guard)
            .arg("--check")
            .arg("--scripts")
            .arg(scripts)
            .current_dir(&root)
            .output()
            .expect("python3 for the expectations guard");
        let mut said = String::from_utf8_lossy(&out.stdout).into_owned();
        said.push_str(&String::from_utf8_lossy(&out.stderr));
        (out.status.success(), said)
    };

    // 1) today’s harness is green: every gesture waits for input
    let (ok, said) = run(&root.join("scripts"));
    assert!(ok, "guard is red on the current framework: {said}");

    let saved = std::fs::read_to_string(&sandbox_fw).expect("framework is readable");

    // 2) a gesture stopped waiting for input — red WITH THE GESTURE’S NAME
    let deaf = saved.replace(
        "        self._after_gesture(mark, \"click\")",
        "        pass  # t807: gesture went deaf",
    );
    assert_ne!(deaf, saved, "scene: click wait found in the framework");
    std::fs::write(&sandbox_fw, &deaf).unwrap();
    let (ok_deaf, said_deaf) = run(&sandbox);
    assert!(!ok_deaf, "the guard did not notice a gesture that does not wait for the program");
    assert!(
        said_deaf.contains("`click`") && said_deaf.contains("_after_gesture"),
        "the guard did not name the deafened gesture: {said_deaf}"
    );

    // 3) a fixed pause INSIDE a gesture — red, even with a long reason
    let slept = saved.replace(
        "        self._after_gesture(mark, \"click\")",
        "        self._after_gesture(mark, \"click\")\n        pause(0.35, \
         \"t807: detailed reason longer than forty characters, and it is still a sleep\")",
    );
    std::fs::write(&sandbox_fw, &slept).unwrap();
    let (ok_slept, said_slept) = run(&sandbox);
    std::fs::write(&sandbox_fw, &saved).unwrap();
    assert!(!ok_slept, "the guard accepted a fixed pause inside a gesture");
    assert!(
        said_slept.contains("inside the gesture `click`"),
        "the guard did not name the place of the pause: {said_slept}"
    );

    // the working tree untouched
    let (ok_real, said_real) = run(&root.join("scripts"));
    assert!(ok_real, "the working tree turned red from the guard test: {said_real}");
    let _ = std::fs::remove_dir_all(&sandbox);
}

/// t809 (R.69): a screen point is read via X, while the snapshot remains the REFERENCE.
///
/// The colour of one point cost a full 1920×1080 screen snapshot via `xwd` and two
/// ImageMagick processes — 84 ms per read with ≈341 reads per live run.
/// A direct `XGetImage` gives the same in 0.04 ms.
///
/// The direct path cannot be taken on faith, and this is not caution: the eframe window
/// has a 32-bit visual, and a read of the root window by ImageMagick had already
/// returned BLACK where the picture was (R.33 item 228) — the scenario then
/// compared black with black and “passed”. Therefore the reference stays in the code
/// and stays the measure: a divergence sends the read back to it and says so.
///
/// The test checks BOTH halves: that the verification mechanism and the fallback are in place
/// (statically), and that the two paths give one colour in one frame (by a run
/// on the virtual screen).
#[test]
fn t809_a_screen_point_is_read_from_x_with_the_shot_as_reference() {
    if cfg!(windows) {
        eprintln!("t809 skipped on Windows: a repository guard run by python3; it runs in the Linux job");
        return;
    }
    let root = workspace_root();
    let driver = std::fs::read_to_string(root.join("scripts/ui-probe.py")).unwrap();
    let fw = std::fs::read_to_string(root.join("scripts/live/kt_live.py")).unwrap();

    // 1) the direct path is in the driver, while the reference and the verification are in the harness
    assert!(
        driver.contains("def pixels("),
        "the driver has no direct point read — the color again costs a snapshot of the whole screen"
    );
    for (what, needle) in [
        ("direct read", "_pixel_direct"),
        ("reference via xwd", "_pixel_shot"),
        ("check against the reference", "_pixel_path"),
    ] {
        assert!(fw.contains(needle), "not in the framework: {what} (`{needle}`)");
    }
    assert!(
        fw.contains("the whole run reads by the reference"),
        "a divergence from the reference must be NAMED, not silently switch the path"
    );

    // 2) the two paths give ONE colour in one frame
    if let Some(why) = live_check_available(&root) {
        eprintln!("t809: check of the read paths skipped — {why}");
        return;
    }
    let script = r##"
import subprocess, sys, time, os, importlib.util
disp = ":%d" % (90 + os.getpid() % 8)
xv = subprocess.Popen(["Xvfb", disp, "-screen", "0", "800x600x24", "-nolisten", "tcp"],
                      stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
os.environ["DISPLAY"] = disp
try:
    for _ in range(40):
        if subprocess.run(["xdpyinfo"], capture_output=True).returncode == 0:
            break
        time.sleep(0.25)
    spec = importlib.util.spec_from_file_location("ui_probe", sys.argv[1])
    probe = importlib.util.module_from_spec(spec); spec.loader.exec_module(probe)
    # SOMETHING NOT BLACK on screen: otherwise the check “black against black”
    # is green even on a broken read — exactly the trap this test
    # guards against (R.33 item 228). We draw it ourselves, without external utilities.
    root = probe.d.screen().root
    gc = root.create_gc(foreground=0x3070C0, background=0)
    root.fill_rectangle(gc, 0, 0, 800, 600)
    probe.d.sync()
    time.sleep(0.4)
    direct = probe.pixels(400, 300)[0]
    xwd = subprocess.run(["xwd", "-root", "-display", disp], capture_output=True).stdout
    png = "/tmp/_t809_%d.png" % os.getpid()
    subprocess.run(["convert", "xwd:-", png], input=xwd, capture_output=True, check=True)
    out = subprocess.run(["convert", png, "-format", "%[pixel:p{400,300}]", "info:-"],
                         capture_output=True, text=True, check=True).stdout
    os.unlink(png)
    nums = [int(v) for v in out.replace("(", ",").replace(")", ",").split(",")
            if v.strip().isdigit()][:3]
    print("direct=%s reference=%s" % (list(direct), nums))
    if sum(direct) == 0:
        raise SystemExit("direct read returned BLACK where the picture is")
    if any(abs(a - b) > 8 for a, b in zip(direct, nums)):
        raise SystemExit("paths diverged: %s versus %s" % (list(direct), nums))
finally:
    xv.terminate()
"##;
    let out = std::process::Command::new("python3")
        .arg("-c")
        .arg(script)
        .arg(root.join("scripts/ui-probe.py"))
        .current_dir(&root)
        .output()
        .expect("python3 for the read-path check");
    let said = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(out.status.success(), "direct read diverged from the reference: {said}");
    assert!(said.contains("direct="), "the check did not name the colors read: {said}");
}

// ---- R.70: the project-file doors ----------------------------------------------

/// The shared scene of the doors: a project with a reel in two instances — so that the export
/// has something to check self-sufficiency against.
fn r70_project() -> kt_model::Project {
    use kt_model::*;
    use kt_time::Tick;
    let clip = |id: u64, media: u64, start: i64, dur: i64| ClipEvent {
        role: None, holds: Vec::new(),
        trackers: Vec::new(),
        r#gen: None,
        gen_auto: Vec::new(),
        gen_source: None,
        overrides: Vec::new(),
        geometry: Default::default(),
        geometry_pos: 0,
        geometry_auto: Vec::new(),
        masks: Default::default(),
        id: ClipId(id),
        link_group: None,
        kind: ClipKind::Video,
        lane: 0,
        start: Tick(start),
        duration: Tick(dur),
        source_in: Tick(0),
        media: MediaId(media),
        gain_db: 0.0,
        reversed: false,
        fx: Vec::new(),
        fx_bypass: Vec::new(),
        fx_auto: vec![],
        opacity: 1.0,
        fx_off: false,
        fx_in: Vec::new(),
    };
    let mut p = Project::new(ProjectSettings {
        fps: 30,
        width: 1280,
        height: 720,
        sample_rate: 48000,
        pitch_engine: Default::default(),
        default_shape: Default::default(),
        conform: Default::default(),
        settings_explicit: false, precision: Default::default(),
    });
    p.media.push(MediaRef::new(MediaId(1), "synth:Ramp"));
    let mut s = Sequence::new(MediaId(100), "Intro");
    s.clips.push(clip(11, 1, 0, 45_000));
    s.clips.push(clip(12, 1, 45_000, 45_000));
    p.sequences.push(s);
    p.clips.push(clip(1, 100, 0, 90_000));
    p.clips.push(clip(2, 100, 90_000, 90_000));
    p.normalize();
    p.validate().unwrap();
    p
}

/// A foreign exchange file with fields we do not know: exactly what must
/// come back on export.
fn r70_foreign_otio() -> String {
    serde_json::json!({
        "OTIO_SCHEMA": "Timeline.1",
        "name": "foreign",
        "vendor_field": {"deep": [1, 2]},
        "metadata": {"resolve": {"colorVersion": 3}},
        "tracks": {
            "OTIO_SCHEMA": "Stack.1",
            "children": [{
                "OTIO_SCHEMA": "Track.1",
                "kind": "Video",
                "children": [{
                    "OTIO_SCHEMA": "Clip.2",
                    "name": "known",
                    "custom_clip_field": 42,
                    "source_range": {"OTIO_SCHEMA": "TimeRange.1",
                        "start_time": {"OTIO_SCHEMA": "RationalTime.1", "value": 0.0, "rate": 90000.0},
                        "duration": {"OTIO_SCHEMA": "RationalTime.1", "value": 90000.0, "rate": 90000.0}},
                    "media_references": {"DEFAULT_MEDIA": {
                        "OTIO_SCHEMA": "ExternalReference.1", "target_url": "synth:Ramp",
                        "available_range": null}},
                    "active_media_reference_key": "DEFAULT_MEDIA"
                }]
            }]
        }
    })
    .to_string()
}

fn r70_dir(tag: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("kt-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// Test 818 (R.70): “Open” accepts ONLY its own format. An exchange file and
/// a legacy file are rejected with the name of the import item in the text (rule 19), a file
/// of a future version — with the version number and without a partial read.
#[test]
fn t818_open_accepts_only_the_project_format_and_names_the_import_door() {
    use crate::i18n::{k, tr};
    let dir = r70_dir("t818");
    let p = r70_project();

    // its own format — opens, model field-by-field
    let ours = dir.join("film.ktren");
    std::fs::write(&ours, crate::app::project_text_of(&p, &Default::default(), None)).unwrap();
    let app = crate::app::KtApp::open(&ours).expect("own file must open");
    assert_eq!(app.model.project().clips, p.clips);
    assert_eq!(app.model.project().sequences.len(), 1);
    assert_eq!(app.project_path.as_deref(), Some(ours.as_path()));
    drop(app);

    // an exchange file (our own export!) — refusal with the door, not a read
    let otio = dir.join("film.otio");
    std::fs::write(&otio, kt_otio::save_project(&p, &Default::default(), None)).unwrap();
    let err = crate::app::KtApp::open(&otio).err().expect("Open must not read an interchange file");
    assert!(err.contains(tr(k::menu::file::IMPORT_OLDER)), "error does not name the import door: {err}");
    assert!(err.contains("OpenTimelineIO"), "error does not say WHICH file this is: {err}");

    // legacy .ktproj — refusal with the same door, in its own text
    let legacy = std::path::Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures/demo.ktproj"));
    let err2 = crate::app::KtApp::open(legacy).err().expect("Open must not read a legacy file");
    assert!(err2.contains(tr(k::menu::file::IMPORT_OLDER)), "error does not name the import door: {err2}");
    assert!(err2.contains(".ktproj"), "error does not say this is legacy: {err2}");
    assert_ne!(err, err2, "two different files — two different texts");

    // a future version — the version number in the text, no partial read
    let text = std::fs::read_to_string(&ours).unwrap();
    let newer = text.replacen("\"kinetren\": 1", "\"kinetren\": 99", 1);
    assert_ne!(newer, text);
    let future = dir.join("future.ktren");
    std::fs::write(&future, newer).unwrap();
    let err3 = crate::app::KtApp::open(&future).err().expect("a file of a future version must not be read");
    assert!(err3.contains("99"), "error does not name the version: {err3}");
    assert!(!err3.contains(tr(k::menu::file::IMPORT_OLDER)), "import does not repair a future version: {err3}");

    let _ = std::fs::remove_dir_all(&dir);
}

/// Test 819 (R.70): ONE import door for three entrances — a legacy `.ktproj`, our
/// `.otio` of an old envelope version, and a foreign `.otio`. The result is an unnamed
/// document of its own format with the hint “save as `<name>.kt` alongside”,
/// with an asterisk and the source untouched. A project file does not go through this door.
#[test]
fn t819_the_import_door_takes_legacy_old_and_foreign_and_yields_a_project() {
    use crate::i18n::{k, tr};
    use egui_kittest::kittest::Queryable;
    let dir = r70_dir("t819");

    // three entrances; the legacy fixture is COPIED: an import opens the cache
    // folder next to the source, and in place it would write into the committed fixtures
    // (tests do not write into the tree)
    let legacy = dir.join("demo.ktproj");
    std::fs::write(&legacy, include_str!("../../../fixtures/demo.ktproj")).unwrap();
    let old = dir.join("old_v5.otio");
    {
        let text = kt_otio::save_project(&r70_project(), &Default::default(), None);
        let mut v: serde_json::Value = serde_json::from_str(&text).unwrap();
        v["metadata"]["kt"]["v"] = serde_json::json!(5);
        std::fs::write(&old, serde_json::to_string_pretty(&v).unwrap()).unwrap();
    }
    let foreign = dir.join("foreign.otio");
    std::fs::write(&foreign, r70_foreign_otio()).unwrap();

    let mut h = crate::layout_tests::harness();
    // the item is in the “File” menu; the previous “Import .ktproj…” is gone
    h.get_by_label(tr(k::menu::file::TITLE)).click();
    h.step();
    h.step();
    let labels = crate::layout_tests::menu_labels(&mut h);
    assert!(h.query_by_label(tr(k::menu::file::IMPORT_OLDER)).is_some(), "the door is not in the menu: {labels:?}");
    assert!(
        !labels.iter().any(|l| l.contains(".ktproj")),
        "the second import item is an extra door, legacy goes into the common one: {labels:?}"
    );
    h.get_by_label(tr(k::menu::file::TITLE)).click();
    h.step();

    for (what, src) in [("legacy", legacy.to_path_buf()), ("old .otio", old.clone()), ("foreign .otio", foreign.clone())] {
        let before = std::fs::read(&src).unwrap();
        h.state_mut().import_older_path(&src);
        h.step();
        let app = h.state();
        assert!(!app.model.project().clips.is_empty(), "{what}: events did not arrive");
        assert_eq!(app.project_path, None, "{what}: the imported document must not have a path");
        assert_eq!(
            app.save_hint.as_deref(),
            Some(src.with_extension("ktren").as_path()),
            "{what}: save hint — .kt next to the source"
        );
        assert!(app.dirty_content, "{what}: asterisk after import");
        assert_eq!(std::fs::read(&src).unwrap(), before, "{what}: import touched the source");
    }
    // foreign fields reached the passthrough — the export will return them (t820)
    assert!(!h.state().retained.is_empty(), "foreign passthrough was lost on import");

    // a project file does not go into the import door: the error names “Open”
    let ours = dir.join("ours.ktren");
    std::fs::write(&ours, crate::app::project_text_of(&r70_project(), &Default::default(), None)).unwrap();
    let n0 = h.state().notices.len();
    h.state_mut().import_older_path(&ours);
    h.step();
    let said: Vec<String> = h.state().notices.iter().skip(n0).map(|n| n.text.clone()).collect();
    assert!(
        said.iter().any(|t| t.contains(tr(k::menu::file::OPEN))),
        "importing a project file must name “Open”: {said:?}"
    );
    drop(h);
    let _ = std::fs::remove_dir_all(&dir);
}

/// Test 820 (R.70): export to OTIO — the named action `File → Export →
/// OpenTimelineIO…`, reachable from the menu; the file is self-sufficient (the reel body in
/// each instance), the foreign passthrough is returned, the project and the asterisk are
/// untouched: export is not saving.
#[test]
fn t820_export_otio_is_a_named_menu_action_and_leaves_the_project_alone() {
    use crate::i18n::{k, tr};
    use egui_kittest::kittest::Queryable;
    let dir = r70_dir("t820");

    // reachability: File → Export → OpenTimelineIO…
    let mut h = crate::layout_tests::harness();
    h.get_by_label(tr(k::menu::file::TITLE)).click();
    h.step();
    h.step();
    assert!(
        h.query_by_label_contains(tr(k::menu::file::EXPORT)).is_some(),
        "the “Export” submenu is not in the “File” menu: {:?}",
        crate::layout_tests::menu_labels(&mut h)
    );
    h.get_by_label_contains(tr(k::menu::file::EXPORT)).click();
    h.step();
    h.step();
    let labels = crate::layout_tests::menu_labels(&mut h);
    assert!(
        h.query_by_label(tr(k::menu::file::EXPORT_OTIO)).is_some(),
        "the “OpenTimelineIO…” item is not in the export submenu: {labels:?}"
    );
    assert_eq!(tr(k::menu::file::EXPORT_OTIO), "OpenTimelineIO…", "the item is named after the industry term, not in our own way");
    h.get_by_label(tr(k::menu::file::TITLE)).click();
    h.step();

    // a foreign project is imported, then saved in its own format
    let foreign = dir.join("foreign.otio");
    std::fs::write(&foreign, r70_foreign_otio()).unwrap();
    h.state_mut().import_older_path(&foreign);
    h.step();
    let kt = dir.join("film.ktren");
    {
        let app = h.state_mut();
        let text = app.project_text(&app.model.document(), kt.parent());
        std::fs::write(&kt, &text).unwrap();
        app.project_path = Some(kt.clone());
        app.dirty_content = true; // export does not touch the asterisk — we verify this
    }
    let project_bytes = std::fs::read(&kt).unwrap();

    let dst = dir.join("film.otio");
    h.state_mut().export_otio_to(&dst);
    h.step();
    let exported = std::fs::read_to_string(&dst).expect("export did not write the file");
    assert!(exported.starts_with("{\n    \"OTIO_SCHEMA\": \"Timeline.1\""), "export is not OTIO: {exported:.80}");
    for needle in ["vendor_field", "colorVersion", "custom_clip_field"] {
        assert!(exported.contains(needle), "foreign “{needle}” did not come back on export");
    }
    assert_eq!(std::fs::read(&kt).unwrap(), project_bytes, "export rewrote the project file");
    assert!(h.state().dirty_content, "export cleared the asterisk — it is not a save");
    assert_eq!(h.state().project_path.as_deref(), Some(kt.as_path()), "export replaced the project path");
    let said: Vec<String> = h.state().notices.iter().map(|n| n.text.clone()).collect();
    assert!(
        said.iter().any(|t| t.contains(&crate::tf!(k::msg::EXPORTED, dst.display().to_string()))),
        "export did not report where it wrote: {said:?}"
    );

    // self-sufficiency: the reel in two instances — two Stacks with bodies
    {
        let app = h.state_mut();
        app.model = kt_model::TimelineModel::new(r70_project());
        app.retained = Default::default();
    }
    let dst2 = dir.join("reels.otio");
    h.state_mut().export_otio_to(&dst2);
    let tl = kt_otio::parse_document(&std::fs::read_to_string(&dst2).unwrap()).unwrap();
    let mut stacks = 0;
    for c in tl.tracks.children.iter() {
        if let kt_otio::Composable::Track(t) = c {
            for ch in &t.children {
                if let kt_otio::Composable::Stack(s) = ch {
                    stacks += 1;
                    assert!(!s.children.is_empty(), "the reel body must be inline in the export");
                }
            }
        }
    }
    assert_eq!(stacks, 2, "two instances — two Stacks with bodies");
    // and “Open” does not accept this file
    let err = crate::app::KtApp::open(&dst2).err().expect("export is not a project");
    assert!(err.contains(tr(k::menu::file::IMPORT_OLDER)), "{err}");
    drop(h);
    let _ = std::fs::remove_dir_all(&dir);
}

/// Test 821 (R.70): three extensions per window — three different outcomes, each
/// named: `.kt` — the question “open or insert”, `.otio` — the hint about the import door
/// with the exchange file’s name, `.ktproj` — the same door, in its own
/// text about legacy. The extensions are not confused or merged.
#[test]
fn t821_dropping_three_kinds_of_files_gives_three_named_outcomes() {
    use crate::i18n::{k, tr};
    let dir = r70_dir("t821");
    let p = r70_project();
    let kt = dir.join("film.ktren");
    std::fs::write(&kt, crate::app::project_text_of(&p, &Default::default(), None)).unwrap();
    let otio = dir.join("film.otio");
    std::fs::write(&otio, kt_otio::save_project(&p, &Default::default(), None)).unwrap();
    let ktproj = dir.join("film.ktproj");
    std::fs::write(&ktproj, "{\"format_version\": 1}").unwrap();

    let mut h = crate::layout_tests::harness();

    // .kt — a question, the edit untouched
    h.state_mut().route_dropped(kt.clone(), None, None);
    h.step();
    assert!(matches!(h.state().ask, Some(crate::app::Ask::DropProject)), "a project file must prompt a question");
    assert_eq!(h.state().pending_drop.as_ref().map(|(p, _)| p.clone()), Some(kt.clone()));
    h.state_mut().answer_ask(crate::app::Answer::Cancel);
    h.step();

    // .otio — not a question, but a hint about the import door with the file’s name
    let n0 = h.state().notices.len();
    h.state_mut().route_dropped(otio.clone(), None, None);
    h.step();
    assert!(h.state().ask.is_none(), "an exchange file is not a project — there must be no question");
    let said_otio: Vec<String> = h.state().notices.iter().skip(n0).map(|n| n.text.clone()).collect();
    assert!(
        said_otio.iter().any(|t| t.contains(tr(k::menu::file::IMPORT_OLDER)) && t.contains("OpenTimelineIO")),
        "dropping .otio must name the import door and the file kind: {said_otio:?}"
    );

    // .ktproj — the same door, its own text
    let n1 = h.state().notices.len();
    h.state_mut().route_dropped(ktproj.clone(), None, None);
    h.step();
    assert!(h.state().ask.is_none());
    let said_legacy: Vec<String> = h.state().notices.iter().skip(n1).map(|n| n.text.clone()).collect();
    assert!(
        said_legacy.iter().any(|t| t.contains(tr(k::menu::file::IMPORT_OLDER)) && t.contains(".ktproj")),
        "dropping .ktproj must name the import door and the legacy: {said_legacy:?}"
    );
    assert_ne!(said_otio, said_legacy, "two kinds of file — two different texts");
    drop(h);
    let _ = std::fs::remove_dir_all(&dir);
}

/// t832 (kinetren-rename): a project saved under the former name (`kinotrain`
/// at the root) — “Open” refuses it naming the former name Kinotrain and the import door; the
/// import door opens it as an untitled document with the star and the save
/// hint, content equal to the file, and the file untouched.
#[test]
fn t832_project_of_the_former_name_comes_in_through_the_import_door() {
    use crate::i18n::{k, tr};
    let dir = r70_dir("t832");
    let p = r70_project();
    let text = crate::app::project_text_of(&p, &Default::default(), None);
    let old = dir.join("old.ktren");
    std::fs::write(&old, text.replacen("\"kinetren\"", "\"kinotrain\"", 1)).unwrap();
    let before = std::fs::read(&old).unwrap();
    assert_ne!(before, text.as_bytes(), "the scene must carry the former marker");

    let err = crate::app::KtApp::open(&old).err().expect("Open must refuse the former name");
    assert!(err.contains("Kinotrain"), "the error names the former name: {err}");
    assert!(err.contains(tr(k::menu::file::IMPORT_OLDER)), "the error names the import door: {err}");

    let mut h = crate::layout_tests::harness();
    h.state_mut().import_older_path(&old);
    h.step();
    let app = h.state();
    assert_eq!(app.model.project().clips, p.clips, "events equal to the file");
    assert_eq!(app.model.project().sequences.len(), p.sequences.len());
    assert_eq!(app.project_path, None, "an imported document has no path");
    assert_eq!(app.save_hint.as_deref(), Some(old.with_extension("ktren").as_path()));
    assert!(app.dirty_content, "the star after the import");
    assert_eq!(std::fs::read(&old).unwrap(), before, "the import touched the source");
}

/// Test 840 (telemetry-posthog, telemetry-identify-activity): the first-start entry lives in
/// the bell only — one calm line naming the Preferences item, the lists under a collapsed
/// "Details" — is said once, and the switch is reachable in File › Preferences… under Language;
/// unchecking it is remembered and cancels the session's `app_closed`. (It walked View until
/// welcome-window-and-settings moved the program's preferences out of View, kkt-26.11.01 item 13.)
#[test]
fn t840_telemetry_notice_once_and_switch_in_preferences() {
    use crate::i18n::{Lang, k, set_lang, tr};
    use crate::telemetry::testing::Recording;
    use crate::telemetry::{EnvView, Telemetry, new_uuid, resolve_consent};
    use egui_kittest::kittest::Queryable;
    use std::sync::Arc;

    // every catalog: the summary names the real menu item, the details hold both lists, the
    // hint carries the summary and what is NOT sent
    for lang in Lang::ALL {
        set_lang(lang);
        let summary = crate::telemetry::notice_text();
        let details = crate::telemetry::notice_details();
        let hint = crate::telemetry::hint_text(None);
        for part in [tr(k::telemetry::SENT), tr(k::telemetry::NOT_SENT)] {
            assert!(details.contains(part), "{lang:?}: {part}");
        }
        assert!(hint.contains(&summary) && hint.contains(tr(k::telemetry::NOT_SENT)), "{lang:?}");
        // Arabic catalog strings come back in display order (words reordered, i18n::bidi):
        // there the item is named when each of its words is present
        let word = |w: &str| w.trim_matches(|c: char| !c.is_alphanumeric()).to_string();
        let names = |s: &str| {
            summary.contains(s)
                || s.split_whitespace()
                    .all(|w| summary.split_whitespace().any(|o| word(o) == word(w)))
        };
        assert!(
            names(tr(k::menu::file::TITLE))
                && names(tr(k::menu::file::PREFERENCES))
                && names(tr(k::telemetry::CHECKBOX)),
            "{lang:?}: the entry must name File › Preferences… and the checkbox: {summary}"
        );
    }

    set_lang(Lang::En);
    let rec = Recording::default();
    let consent = resolve_consent(Some("phc_test"), &EnvView::default(), None);
    assert!(consent.first_start);
    let t =
        Arc::new(Telemetry::new(consent, new_uuid(), Box::new(rec.clone())).with_key("phc_test"));
    let mut h = crate::layout_tests::harness();
    h.state_mut().telemetry = Some(t.clone());
    let _bound = crate::telemetry::testing::bind(t.clone());
    for _ in 0..4 {
        h.step();
    }
    let said = |h: &egui_kittest::Harness<'_, crate::app::KtApp>| {
        h.state().notices.iter().filter(|n| n.text == crate::telemetry::notice_text()).count()
    };
    assert_eq!(said(&h), 1, "the entry is said exactly once");
    let entry = h.state().notices.iter().find(|n| n.text == crate::telemetry::notice_text());
    assert_eq!(entry.and_then(|n| n.details.clone()), Some(crate::telemetry::notice_details()));
    let status = h.state().status.as_ref().map(|s| s.0.clone()).unwrap_or_default();
    assert!(!status.contains("PostHog") && !status.contains(&crate::telemetry::notice_text()), "{status}");
    assert!(!h.state().notices_open, "nothing pops up");

    // the bell: one calm line, "Details" collapsed; a click opens the lists
    h.get_by_label(&format!("{} 1", crate::icons::BELL)).click();
    h.step();
    h.step();
    assert!(h.state().notices_open);
    assert!(h.query_by_label(&crate::telemetry::notice_text()).is_some(), "the calm line");
    assert!(h.query_by_label_contains(tr(k::telemetry::SENT)).is_none(), "collapsed at first");
    h.get_by_label(tr(k::win::DETAILS)).click();
    h.step();
    h.step();
    assert!(h.query_by_label_contains(tr(k::telemetry::SENT)).is_some(), "the lists under Details");
    assert!(h.query_by_label_contains(tr(k::telemetry::NOT_SENT)).is_some());
    h.state_mut().notices_open = false;
    h.step();

    open_preferences(&mut h);
    assert!(
        h.query_by_label(tr(k::telemetry::CHECKBOX)).is_some(),
        "the switch must be in File › Preferences…"
    );
    assert!(t.consent().on(), "on by default");
    h.get_by_label(tr(k::telemetry::CHECKBOX)).click();
    h.step();
    h.step();
    assert!(!t.consent().on(), "unchecking switches it off");
    assert_eq!(t.stored_value(), Some("off"), "the choice is remembered");
    assert_eq!(said(&h), 1);

    eframe::App::on_exit(h.state_mut());
    std::thread::sleep(std::time::Duration::from_millis(100));
    let events: Vec<String> =
        rec.events().iter().map(|e| e["event"].as_str().unwrap_or("").to_string()).collect();
    // the launch's start and the first frame's own event race through the bounded queue: the
    // set is what the switch's half checks — the close is what must be absent
    let mut sorted = events.clone();
    sorted.sort();
    assert_eq!(sorted, ["app_first_frame", "app_started"], "switched off mid-session: no app_closed");


    // the restart with the stored choice: no second entry, nothing sent
    let consent = resolve_consent(Some("phc_test"), &EnvView::default(), t.stored_value());
    assert!(!consent.first_start && !consent.on());
    let t2 = Telemetry::new(consent, new_uuid(), Box::new(Recording::default()));
    assert!(!t2.take_notice(), "the entry is not said again");

    // File → New/Open rebuild KtApp in place: every constructor takes the process telemetry,
    // so a new document never sends a second app_started
    let src = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/src/app.rs")).unwrap();
    let ctors = src.matches("            preview_detached: std::env::var_os(\"KT_DETACH_PREVIEW\").is_some(),\n").count();
    assert!(ctors >= 2);
    assert_eq!(src.matches("            telemetry: crate::telemetry::global(),\n").count(), ctors);
}

/// Test 885 (telemetry-identify-activity): who saw the old list is not told again — a stored
/// `on` from the previous version means "seen" — and the events carry the new properties.
#[test]
fn t885_seen_list_is_not_told_again() {
    use crate::telemetry::testing::Recording;
    use crate::telemetry::{EnvView, Telemetry, new_uuid, resolve_consent};
    use std::sync::Arc;

    let rec = Recording::default();
    let consent = resolve_consent(Some("phc_test"), &EnvView::default(), Some("on"));
    let t =
        Arc::new(Telemetry::new(consent, new_uuid(), Box::new(rec.clone())).with_key("phc_test"));
    let mut h = crate::layout_tests::harness();
    h.state_mut().telemetry = Some(t.clone());
    let _bound = crate::telemetry::testing::bind(t.clone());
    for _ in 0..4 {
        h.step();
    }
    let entries = h.state().notices.iter().filter(|n| n.text == crate::telemetry::notice_text());
    assert_eq!(entries.count(), 0, "no entry for whoever already chose");
    assert_eq!(h.state().notices_unread, 0, "the bell stays quiet");
    eframe::App::on_exit(h.state_mut());
    // the close waits for the sender at most `EXIT_BUDGET` of wall clock, and a loaded machine outlasted it
    // (found-defects 1107: [] in a full run): the sender goes on after the budget, so the test reads the
    // consequence, the two events delivered, not the close's moment
    let deadline = kt_time::test_deadline();
    while rec.events().len() < 2 && std::time::Instant::now() < deadline {
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    let ev = rec.events();
    let names: Vec<&str> = ev.iter().map(|e| e["event"].as_str().unwrap_or("")).collect();
    let mut sorted = names.clone();
    sorted.sort();
    assert_eq!(sorted, ["app_closed", "app_first_frame", "app_started"]);
    let started = ev
        .iter()
        .find(|e| e["event"] == "app_started")
        .expect("the launch's start is among the events");
    assert!(started["properties"]["$set"].is_object(), "the start identifies: {started}");
    let first = ev
        .iter()
        .find(|e| e["event"] == "app_first_frame")
        .expect("the first frame's own event");
    assert!(first["properties"]["$app_build"].is_string());
}

/// t850 (windows-build, ui-reach): from the “FFmpeg not found” window to playing media,
/// with the real loader. The search is limited to an empty folder (and, on Linux, the
/// system fallback is off), so the clip opens as a placeholder; Locate… refuses a folder
/// without DLLs and accepts a complete one — on Linux the system FFmpeg under its SONAMEs,
/// on Windows the pinned gyan.dev build — and the clip shows frames without a restart.
///
/// A process of its own (found-defects 1041): it points the search at an empty folder through the
/// process's environment, and in a shared `cargo test` process a neighbour loading FFmpeg in that window got
/// "not found" for the rest of the run; and there another test may have loaded FFmpeg for good already.
#[test]
fn t850_ffmpeg_window_from_not_found_to_playing() {
    crate::alone::own_process!();
    use crate::i18n::{k, tr};
    use egui_kittest::kittest::Queryable;
    // a process of its own (found-defects 1041): a neighbour that loaded FFmpeg here is a red, not a skip
    assert!(!kt_ffmpeg::is_loaded(), "FFmpeg is already loaded in t850's process: the search of this test would read that, not its own folders");
    let dir = std::env::temp_dir().join(format!("kt-t850-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let empty = dir.join("empty");
    let nodll = dir.join("nodll");
    let full = dir.join("full");
    for d in [&empty, &nodll, &full] {
        std::fs::create_dir_all(d).unwrap();
    }
    // a complete folder of this OS
    let full = if cfg!(windows) {
        let pinned = std::env::var_os("KT_FFMPEG_WIN_DIR").map(std::path::PathBuf::from).unwrap_or_else(|| {
            std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/ffmpeg-win/9.0.2")
        });
        if !pinned.join("avcodec-63.dll").exists() {
            eprintln!("t850 skipped: no pinned FFmpeg build in {}", pinned.display());
            return;
        }
        std::path::absolute(pinned).unwrap()
    } else {
        let sys = std::path::Path::new("/usr/lib/x86_64-linux-gnu");
        let Some(ffmpeg) = kt_ffmpeg::search::MAJORS.iter().map(|(f, _)| *f).find(|f| {
            kt_ffmpeg::search::LOAD_ORDER
                .iter()
                .all(|l| sys.join(kt_ffmpeg::search::file_name(kt_ffmpeg::search::Os::Linux, *l, *f)).exists())
        }) else {
            eprintln!("t850 skipped: no system FFmpeg 6/7/8 in {}", sys.display());
            return;
        };
        #[cfg(unix)]
        for l in kt_ffmpeg::search::LOAD_ORDER {
            let n = kt_ffmpeg::search::file_name(kt_ffmpeg::search::Os::Linux, l, ffmpeg);
            std::os::unix::fs::symlink(sys.join(&n), full.join(&n)).unwrap();
        }
        // this branch only runs on Linux, but it compiles for Windows too, where the loop is gone
        #[cfg(not(unix))]
        let _ = ffmpeg;
        full
    };
    unsafe {
        std::env::set_var("KINETREN_FFMPEG_DIR", &empty);
        std::env::set_var("KINETREN_FFMPEG_SYSTEM", "0");
    }

    // a project with one video clip on a real fixture file
    let video = crate::util::tests::fixture("testsrc_h264.mp4");
    let path = dir.join("p.ktren");
    let mut p = kt_model::Project::new(kt_model::ProjectSettings {
        fps: 25,
        width: 320,
        height: 240,
        sample_rate: 48000,
        pitch_engine: Default::default(),
        default_shape: Default::default(),
        conform: Default::default(),
        settings_explicit: false, precision: Default::default(),
    });
    p.media.push(kt_model::MediaRef::new(kt_model::MediaId(1), &video));
    p.clips.push(crate::layout_tests::sample_clip(kt_model::ClipId(1)));
    p.validate().unwrap();
    std::fs::write(&path, crate::app::project_text_of(&p, &Default::default(), None)).unwrap();

    crate::i18n::set_lang(crate::i18n::Lang::En);
    let mut app = crate::app::KtApp::open(&path).expect("the project opens");
    app.recovery_on_drop = false;
    app.ffmpeg_ui.choice_file = dir.join("ffmpeg-dir");
    app.ffmpeg_ui.download_root = dir.join("downloads");
    app.ffmpeg_startup_check();
    assert_eq!(app.placeholder_media.len(), 1, "without FFmpeg the clip is a placeholder");
    assert!(app.ffmpeg_ui.open, "the FFmpeg window opens at startup without FFmpeg");
    let notices = app.notices.iter().filter(|n| n.text == tr(k::ffmpeg::NOT_FOUND)).count();
    assert_eq!(notices, 1, "one notice");

    let mut h = egui_kittest::Harness::builder()
        .with_size(eframe::egui::vec2(1440.0, 860.0))
        .build_ui_state(|ui, app: &mut crate::app::KtApp| app.draw_all(ui), app);
    crate::icons::install_fonts(&h.ctx);
    h.step();
    h.step();
    let empty_s = empty.to_string_lossy().to_string();
    assert!(
        h.query_all_by_label_contains(&empty_s).next().is_some(),
        "the window lists the empty folder as rejected"
    );

    // Locate… with a folder without DLLs: refused, the choice unchanged
    h.state_mut().ffmpeg_ui.test_pick = Some(nodll.clone());
    h.get_by_label(tr(k::ffmpeg::LOCATE)).click();
    h.step();
    h.step();
    let msg = h.state().ffmpeg_ui.message.clone().expect("a message");
    assert!(msg.0 && msg.1.contains(tr(k::ffmpeg::R_NO_AVCODEC)), "refused with the reason: {msg:?}");
    assert!(!dir.join("ffmpeg-dir").exists(), "a refused folder is not saved");

    // Locate… with a complete folder: saved, loaded, the clip recovers without a restart
    h.state_mut().ffmpeg_ui.test_pick = Some(full.clone());
    h.get_by_label(tr(k::ffmpeg::LOCATE)).click();
    let deadline = kt_time::test_deadline();
    while !h.state().placeholder_media.is_empty() && std::time::Instant::now() < deadline {
        h.step();
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    assert!(kt_ffmpeg::backend_info().is_some(), "FFmpeg loaded: {}", kt_ffmpeg::search_report());
    assert!(h.state().placeholder_media.is_empty(), "the clip recovered without a restart");
    let saved = std::fs::read_to_string(dir.join("ffmpeg-dir")).unwrap();
    assert_eq!(saved.trim(), full.to_string_lossy(), "the choice is saved");
    let place = kt_ffmpeg::loaded_place().unwrap();
    assert!(
        h.query_all_by_label_contains(&place).next().is_some(),
        "the window shows the loaded folder {place}"
    );
    unsafe {
        std::env::remove_var("KINETREN_FFMPEG_DIR");
        std::env::remove_var("KINETREN_FFMPEG_SYSTEM");
    }
    let _ = std::fs::remove_dir_all(&dir);
}


/// Test 871 (menu-chords-out-of-text): a menu label never carries its key, and a chord
/// is shown only where the key does exactly what the item does. Five `[tl.menu]`
/// labels carried “(Ctrl+C)”, “(Ctrl+V)”, “(Del)” and “(Shift+double click)” in the
/// translated text (`i18n/README.md` rule 3). Two of those promises were false where
/// they stood: the context-menu Paste pastes at the CLICK, Ctrl+V at the playhead;
/// Delete morpher deletes one block, Del the whole selection.
#[test]
fn t871_menu_labels_carry_no_keys_and_chords_hold() {
    use crate::i18n::{Lang, k, tables, tr};
    use kt_model::{CameraId, ClipKind, MorphId, Region};
    use kt_time::Tick;
    use std::collections::BTreeSet;

    // 1. no label of a menu carries a key, in any language (the `*_accel`
    //    values ARE chord texts, so they are skipped)
    let mut bad = Vec::new();
    for lang in Lang::ALL {
        for (i, name) in tables::KEY_NAMES.iter().enumerate() {
            if !(name.starts_with("tl.menu.") || name.starts_with("menu.")) || name.ends_with("_accel") {
                continue;
            }
            let v = tables::TABLES[lang as usize][i];
            let keyish = ["Ctrl+", "Shift+", "Alt+", "(Del)", "（Del）", "(Supr)", "（Supr）", "(S)", "（S）"]
                .iter()
                .any(|p| v.contains(p));
            if keyish {
                bad.push(format!("{} {name} = “{v}”", lang.code()));
            }
        }
    }
    assert!(bad.is_empty(), "menu labels carry their key in the text:\n{}", bad.join("\n"));

    // 2. the chords shown in the menus, from where the person acts
    let item_with = |label: &str, chord: &str| format!("{label}\t{chord}");
    let (mut h, g) = crate::layout_tests::harness_three_clips_dt(None);
    let clip2 = egui::pos2(g.tick_to_x(125_000), g.lane_y(ClipKind::Video, 0, 0.6));
    right_click(&mut h, clip2);
    let labels = crate::layout_tests::menu_labels(&mut h);
    let copy = item_with(tr(k::tl::menu::COPY), "Ctrl+C");
    assert!(labels.contains(&copy), "event menu: no “{copy}”; visible: {labels:?}");
    let region =
        item_with(tr(k::tl::menu::REGION_FROM_EVENT), tr(k::tl::menu::REGION_FROM_EVENT_ACCEL));
    assert!(labels.contains(&region), "event menu: no “{region}”; visible: {labels:?}");
    let paste = tr(k::tl::menu::PASTE).to_string();
    assert!(
        labels.contains(&paste),
        "event menu: no plain “{paste}” (it pastes at the click, Ctrl+V does not); visible: {labels:?}"
    );
    assert!(
        !labels.iter().any(|l| l.starts_with(&format!("{paste}\t"))),
        "event menu: Paste promises a chord it does not do; visible: {labels:?}"
    );
    h.key_press(egui::Key::Escape);
    h.step();
    h.step();

    // the empty-space menu with a region (between events 1 and 2, away from its edges)
    h.state_mut().model.set_region(Region::normalized(Tick(55_000), Tick(95_000)));
    h.step();
    let g = h.state().tl_geom.clone().expect("timeline geometry");
    let empty = egui::pos2(g.tick_to_x(75_000), g.lane_y(ClipKind::Video, 0, 0.6));
    right_click(&mut h, empty);
    let labels = crate::layout_tests::menu_labels(&mut h);
    let del = item_with(tr(k::tl::menu::DELETE_IN_REGION), "Del");
    assert!(labels.contains(&del), "empty-space menu: no “{del}”; visible: {labels:?}");

    // 3. Delete morpher promises Del only when the morpher is the whole selection
    let (m1, m2) = (MorphId(1), MorphId(2));
    let none_cam = BTreeSet::<CameraId>::new();
    assert_eq!(
        crate::timeline::morpher_del_accel(&BTreeSet::from([m1]), &none_cam, m1),
        Some("Del"),
        "the morpher alone in the selection: Del deletes exactly it"
    );
    assert_eq!(
        crate::timeline::morpher_del_accel(&BTreeSet::from([m1, m2]), &none_cam, m1),
        None,
        "two morphers selected: Del would delete both, the item only one"
    );
    assert_eq!(
        crate::timeline::morpher_del_accel(&BTreeSet::from([m1]), &BTreeSet::from([CameraId(1)]), m1),
        None,
        "a camera selected too: Del would delete it as well"
    );
}

/// Is any of these layers drawn now (an area that was shown this frame or the last one)?
fn any_visible(h: &egui_kittest::Harness<'static, crate::app::KtApp>, layers: &[egui::LayerId]) -> bool {
    h.ctx.memory(|m| layers.iter().any(|l| m.areas().is_visible(l)))
}

/// One Esc press as the person makes it: the key, then two frames (the window answers on the
/// frame of the press, and is gone from the next one).
fn press_esc(h: &mut egui_kittest::Harness<'static, crate::app::KtApp>) {
    h.key_press(egui::Key::Escape);
    h.step();
    h.step();
}

/// A click at a screen point (press and release in one frame batch).
pub(crate) fn click_at(h: &mut egui_kittest::Harness<'static, crate::app::KtApp>, pos: egui::Pos2) {
    h.event(egui::Event::PointerMoved(pos));
    h.event(egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed: true,
        modifiers: egui::Modifiers::NONE,
    });
    h.event(egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed: false,
        modifiers: egui::Modifiers::NONE,
    });
    h.step();
    h.step();
}

/// Test 919 (shared-window-shell, ktprompts 26.10.18 item 6): Esc closes EVERY window.
///
/// The Esc cascade was a hand-kept list, and the camera, transition, project settings and
/// envelope-fit windows were missing from it — the owner's case was the camera window that
/// "does not close on Esc". Here every window the harness can open gets one Esc: it is gone,
/// it left no trace in the history (a tool window keeps the edits made BEFORE Esc, a dialog
/// cancels), and the keyboard focus is free. Then the owner's own case: the camera window,
/// one edit, Esc — the edit stays and is one undo step.
#[test]
fn t919_esc_closes_every_window() {
    use crate::layout_tests::{camera_scene, harness_sized, opened_layers};
    let mut problems: Vec<String> = Vec::new();
    let mut checked = 0;
    for (id, how, _) in window_openers() {
        let OpenWin::By(open) = how else { continue };
        let mut h = harness_sized(1600.0, 900.0);
        let layers = opened_layers(&mut h, open);
        assert!(!layers.is_empty(), "window “{id}”: the opener drew no area");
        let depth = h.state().model.undo_depth();
        press_esc(&mut h);
        checked += 1;
        if PROGRESS_WINDOWS.contains(&id) {
            if !any_visible(&h, &layers) {
                problems.push(format!("the progress window “{id}” closed on Esc — the run would be lost"));
            }
            continue;
        }
        if any_visible(&h, &layers) {
            problems.push(format!("“{id}” is still open after Esc"));
        }
        if h.state().model.undo_depth() != depth {
            problems.push(format!("“{id}”: Esc left a step in the history"));
        }
        if h.ctx.memory(|m| m.focused()).is_some() {
            problems.push(format!("“{id}”: the keyboard focus is still held after Esc"));
        }
    }
    assert!(checked >= 12, "only {checked} windows were opened — the openers were lost");

    // the owner's case: the camera window keeps its edit and closes
    let mut h = harness_sized(1600.0, 900.0);
    let layers = opened_layers(&mut h, camera_scene);
    let before = h.state().model.project().cameras[0].clone();
    let gesture = h.state().camera_editors[0].gesture;
    {
        let app = h.state_mut();
        let mut c = before.clone();
        c.cam.fov_deg += 7.0;
        assert!(app.apply_coalesced(kt_model::Command::SetCamera(c), gesture));
    }
    h.step();
    let depth = h.state().model.undo_depth();
    press_esc(&mut h);
    if any_visible(&h, &layers) {
        problems.push("the camera window is still open after Esc — the owner's case".into());
    }
    let after = h.state().model.project().cameras[0].cam.fov_deg;
    if (after - (before.cam.fov_deg + 7.0)).abs() > 1e-9 {
        problems.push(format!("the camera lost its edit on Esc: fov {after}"));
    }
    if h.state().model.undo_depth() != depth {
        problems.push("Esc on the camera window changed the history".into());
    }
    h.state_mut().undo();
    h.step();
    let undone = h.state().model.project().cameras[0].cam.fov_deg;
    if (undone - before.cam.fov_deg).abs() > 1e-9 {
        problems.push(format!(
            "the camera window session is not one undo step: fov {undone} after one Ctrl+Z"
        ));
    }
    assert!(problems.is_empty(), "Esc does not close the windows: {}", problems.join("; "));
}

/// Test 920 (shared-window-shell): Esc closes the window ON TOP, not the first one of a list.
///
/// The cascade closed by a fixed priority — the FX windows before the morpher windows, and the
/// camera window not at all. The person sees the top window and expects Esc to remove it.
#[test]
fn t920_esc_closes_the_top_window_first() {
    use crate::layout_tests::{harness_sized, owner_morpher_scene};
    let mut h = harness_sized(1600.0, 900.0);
    // the owner's morpher scene has the event and the layer; a camera is added to it
    owner_morpher_scene(&mut h);
    {
        let app = h.state_mut();
        if let Some(ed) = app.morph_editors.first_mut() {
            ed.open = false;
        }
        crate::layout_tests::edit_project(app, |p| {
            p.ensure_tracks(kt_model::LaneKind::Camera, 1);
            p.cameras.push(kt_model::CameraEvent {
                ease: true,
                id: kt_model::CameraId(1),
                lane: 0,
                start: kt_time::Tick(0),
                duration: kt_time::Tick(120_000),
                name: String::new(),
                cam: kt_model::CameraParams::default(),
                keyframes: vec![],
                auto: vec![],
            });
        });
    }
    h.step();
    let open_fx = |h: &egui_kittest::Harness<'static, crate::app::KtApp>| {
        h.state().fx_editors.iter().any(|e| e.open)
    };
    let open_cam = |h: &egui_kittest::Harness<'static, crate::app::KtApp>| {
        h.state().camera_editors.iter().any(|e| e.open)
    };
    let open_morph = |h: &egui_kittest::Harness<'static, crate::app::KtApp>| {
        h.state().morph_editors.iter().any(|e| e.open)
    };

    // 1. the FX window, the camera window over it: Esc closes the camera window
    h.state_mut().open_fx_editor(kt_model::ClipId(1));
    h.step();
    h.step();
    h.state_mut().open_camera_editor(kt_model::CameraId(1));
    h.step();
    h.step();
    assert!(open_fx(&h) && open_cam(&h), "the scene: the FX window and the camera window are open");
    press_esc(&mut h);
    assert!(!open_cam(&h), "the first Esc must close the camera window — it is on top");
    assert!(open_fx(&h), "the first Esc must leave the FX window under it");

    // 2. the morpher window over the FX window, then a click on the FX window brings it up
    h.state_mut().open_morph_editor(kt_model::MorphId(1));
    h.step();
    h.step();
    let fx_rect = egui::AreaState::load(&h.ctx, egui::Id::new(("fx", kt_model::ClipId(1))))
        .expect("the FX window is drawn")
        .rect();
    let morph_rect = egui::AreaState::load(&h.ctx, egui::Id::new(("morph", 1u64)))
        .expect("the morpher window is drawn")
        .rect();
    // a point of the FX window's title that the morpher window does not cover
    let title_y = fx_rect.top() + 8.0;
    let x = (fx_rect.left()..fx_rect.right())
        .step_by_f32(4.0)
        .find(|&x| !morph_rect.contains(egui::pos2(x, title_y)))
        .expect("a piece of the FX window's title is uncovered");
    click_at(&mut h, egui::pos2(x, title_y));
    press_esc(&mut h);
    assert!(!open_fx(&h), "Esc must close the FX window — it was brought to the top");
    assert!(open_morph(&h), "Esc must leave the morpher window that is now under it");
    press_esc(&mut h);
    assert!(!open_morph(&h), "the next Esc closes the morpher window");

    // 3. no window: Esc clears the region and the selection, the loop stays armed
    {
        let app = h.state_mut();
        crate::layout_tests::edit_project(app, |p| {
            p.region = Some(kt_model::Region { start: kt_time::Tick(10_000), end: kt_time::Tick(50_000) });
            p.loop_enabled = true;
        });
        app.selected = [kt_model::ClipId(1)].into_iter().collect();
    }
    h.step();
    press_esc(&mut h);
    let app = h.state();
    assert!(app.model.project().region.is_none(), "with no window Esc clears the region");
    assert!(app.selected.is_empty(), "with no window Esc clears the selection");
    assert!(app.model.project().loop_enabled, "the loop stays armed (item 3 of round 11)");
}

/// Test t3291 (shared-window-shell, found-defects 905): two presses of Esc read in ONE frame close two
/// windows, the top one and the one under it. Both were taken off the stack, only the second was told,
/// so the window ON TOP stayed and the next Esc went past it (live `node_graph`, finish-23c).
#[test]
fn t3291_two_esc_in_one_frame_close_two_windows() {
    let mut h = crate::layout_tests::harness_sized(1600.0, 900.0);
    crate::layout_tests::owner_morpher_scene(&mut h);
    if let Some(ed) = h.state_mut().morph_editors.first_mut() {
        ed.open = false;
    }
    h.step();
    h.state_mut().open_fx_editor(kt_model::ClipId(1));
    h.step();
    h.step();
    h.state_mut().open_morph_editor(kt_model::MorphId(1));
    h.step();
    h.step();
    let open = |h: &egui_kittest::Harness<'static, crate::app::KtApp>| {
        (h.state().fx_editors.iter().any(|e| e.open), h.state().morph_editors.iter().any(|e| e.open))
    };
    assert_eq!(open(&h), (true, true), "scene: the FX window and the morpher window over it");
    // a slow frame reads both presses at once
    for pressed in [true, false, true, false] {
        // into the frame's own input: `Harness::event` gives every event a frame of its own
        h.input_mut().events.push(egui::Event::Key {
            key: egui::Key::Escape,
            physical_key: None,
            pressed,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        });
    }
    h.step();
    h.step();
    assert_eq!(open(&h), (false, false), "two Esc in one frame did not close both windows");
}

/// Test t3241 (shared-window-shell, found-defects 905): presses of Esc in two frames running close two
/// windows. A window closed in a frame still stood in that frame's list, so the next frame's Esc went
/// to it and was lost: the window under it stayed (live `node_graph` again, three Esc for three windows).
#[test]
fn t3241_esc_in_two_frames_running_closes_two_windows() {
    let mut h = crate::layout_tests::harness_sized(1600.0, 900.0);
    crate::layout_tests::owner_morpher_scene(&mut h);
    if let Some(ed) = h.state_mut().morph_editors.first_mut() {
        ed.open = false;
    }
    h.step();
    h.state_mut().open_fx_editor(kt_model::ClipId(1));
    h.step();
    h.step();
    h.state_mut().open_morph_editor(kt_model::MorphId(1));
    h.step();
    h.step();
    let open = |h: &egui_kittest::Harness<'static, crate::app::KtApp>| {
        (h.state().fx_editors.iter().any(|e| e.open), h.state().morph_editors.iter().any(|e| e.open))
    };
    assert_eq!(open(&h), (true, true), "scene: the FX window and the morpher window over it");
    for _ in 0..2 {
        for pressed in [true, false] {
            h.input_mut().events.push(egui::Event::Key {
                key: egui::Key::Escape,
                physical_key: None,
                pressed,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            });
        }
        h.step();
    }
    h.step();
    assert_eq!(open(&h), (false, false), "the second frame's Esc did not close the window under the first");
}

/// `f32` steps over a range (only for the probe above).
trait StepF32 {
    fn step_by_f32(self, step: f32) -> Box<dyn Iterator<Item = f32>>;
}
impl StepF32 for std::ops::Range<f32> {
    fn step_by_f32(self, step: f32) -> Box<dyn Iterator<Item = f32>> {
        let (a, b) = (self.start, self.end);
        Box::new((0..).map(move |i| a + i as f32 * step).take_while(move |&x| x < b))
    }
}

/// Test 921 (shared-window-shell): no window is built outside the window shell.
///
/// Every window built by hand drifted a little: seven kept egui's collapse arrow, four kept a
/// window-level scroll (the morpher window's width ratchet, kkt item 2), six did not react to
/// Esc. The rule (kt-app AGENTS.md, "A window is made only by the shell"): the frame options —
/// id, title cross, collapsing, resizing, scroll, Esc — are set in `window_shell.rs` and
/// nowhere else.
#[test]
fn t921_no_window_outside_the_shell() {
    let root = workspace_root();
    let dir = root.join("apps/kt-app/src");
    let shell = dir.join("window_shell.rs");
    assert!(shell.exists(), "the window shell module `window_shell.rs` is missing");
    let banned =
        ["egui::Window::new", "Modal::new", ".vscroll(", ".hscroll(", ".collapsible(", "Window::new("];
    let mut bad: Vec<String> = Vec::new();
    let mut entries: Vec<std::path::PathBuf> = std::fs::read_dir(&dir)
        .expect("kt-app sources")
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|x| x == "rs"))
        .collect();
    entries.sort();
    for path in entries {
        let name = path.file_name().unwrap().to_string_lossy().to_string();
        if name == "window_shell.rs" || name.ends_with("_tests.rs") {
            continue;
        }
        let src = std::fs::read_to_string(&path).expect("file");
        let code = src.split("\n#[cfg(test)]").next().unwrap_or(&src);
        let code = strip_comments(code);
        for (n, line) in code.lines().enumerate() {
            if let Some(b) = banned.iter().find(|b| line.contains(*b)) {
                bad.push(format!("{name}:{} ({b})", n + 1));
            }
        }
    }
    let shell_src = strip_comments(&std::fs::read_to_string(&shell).expect("the shell is readable"));
    assert!(
        shell_src.contains("egui::Window::new") && shell_src.contains("Modal::new"),
        "the shell must be the one place that builds windows and modals"
    );
    assert!(
        bad.is_empty(),
        "a window built outside the shell (rule “a window is made only by the shell; its kind decides \
         Esc, cross, scroll and width”, apps/kt-app/AGENTS.md): {}",
        bad.join(", ")
    );
}

/// Test 922 (shared-window-shell): the title cross and Esc are ONE path.
///
/// Every window with a cross is closed twice in the same scene — by the cross and by Esc — and
/// both leave the same model, the same history depth and the same focus. The cross stands at
/// the right of the title row, and no window has egui's collapse arrow.
#[test]
fn t922_cross_and_esc_are_one_path() {
    use crate::layout_tests::{harness_sized, opened_layers};
    let mut problems: Vec<String> = Vec::new();
    for (id, how, _) in window_openers() {
        let OpenWin::By(open) = how else { continue };
        // the modals have no cross: their kind declares it
        if id == "kt_recovery" || id == "kt_ask" {
            continue;
        }
        // a progress window has neither: t919 checks that Esc leaves it, and the title has no cross
        if PROGRESS_WINDOWS.contains(&id) {
            let mut h = harness_sized(1600.0, 900.0);
            let layers = opened_layers(&mut h, open);
            let r = layers
                .iter()
                .find_map(|l| egui::AreaState::load(&h.ctx, l.id).map(|s| s.rect()))
                .expect("the window is drawn");
            click_at(&mut h, egui::pos2(r.right() - 12.0, r.top() + 12.0));
            if !any_visible(&h, &layers) {
                problems.push(format!("“{id}”: a click where a cross would stand closed the progress window"));
            }
            continue;
        }
        let close = |by_cross: bool| -> (String, usize, bool, Vec<String>) {
            let mut h = harness_sized(1600.0, 900.0);
            let layers = opened_layers(&mut h, open);
            let mut notes = Vec::new();
            let r = layers
                .iter()
                .find_map(|l| egui::AreaState::load(&h.ctx, l.id).map(|s| s.rect()))
                .expect("the window is drawn");
            // no window collapses: a click where egui puts the collapse arrow (the left end
            // of the title row) must not fold the window into its title
            {
                click_at(&mut h, egui::pos2(r.left() + 14.0, r.top() + 14.0));
                // the fold is animated: four more frames let it finish
                for _ in 0..4 {
                    h.step();
                }
                let after = layers
                    .iter()
                    .find_map(|l| egui::AreaState::load(&h.ctx, l.id).map(|s| s.rect()))
                    .expect("the window is still drawn");
                if after.height() < r.height() * 0.6 {
                    notes.push(format!(
                        "a click on the title's left end collapsed it ({:.0} → {:.0})",
                        r.height(),
                        after.height()
                    ));
                }
            }
            if by_cross {
                // the cross: the button at the right end of the title row
                let pos = egui::pos2(r.right() - 12.0, r.top() + 12.0);
                click_at(&mut h, pos);
            } else {
                press_esc(&mut h);
            }
            if any_visible(&h, &layers) {
                notes.push(if by_cross { "the cross did not close it" } else { "Esc did not close it" }.into());
            }
            let app = h.state();
            let model = kt_model::project_file::to_text(&app.model.document(), None);
            let focused = h.ctx.memory(|m| m.focused()).is_some();
            (model, app.model.undo_depth(), focused, notes)
        };
        let (m1, d1, f1, n1) = close(true);
        let (m2, d2, f2, n2) = close(false);
        for n in n1.iter().chain(n2.iter()) {
            problems.push(format!("“{id}”: {n}"));
        }
        if m1 != m2 || d1 != d2 || f1 != f2 {
            problems.push(format!(
                "“{id}”: the cross and Esc lead to different states (history {d1} vs {d2}, focus {f1} vs {f2}, \
                 model equal: {})",
                m1 == m2
            ));
        }
    }
    assert!(problems.is_empty(), "the cross and Esc are not one path: {}", problems.join("; "));
}


/// Test 917 (slowed-reverb-is-an-event, ktprompts 26.10.18 item 3): a slowed event is copied,
/// pasted, cut into pieces and region-copied like any event.
///
/// The owner: "slowed does not let me copy-paste the event and cut it into pieces — childish
/// excuses". The gestures a person makes, on an audio event with slowed reverb at 0.8× and a
/// speed curve 0.5→1.5 linked to its video partner: Ctrl+C / Ctrl+V; S with the cursor in the
/// middle; the right half copied, deleted and pasted elsewhere; a region over half the event
/// copied. Nothing may be refused, and every piece's entry point is the model's one rule
/// (`clip_slice`, the integral of the speed).
#[test]
fn t917_slowed_event_copies_pastes_and_splits() {
    crate::plugins::install();
    use crate::app::Severity;
    use kt_model::*;
    use kt_time::{Tick, TickRange};
    let mut h = crate::layout_tests::harness_sized(1600.0, 900.0);
    let slowed = || {
        let mut f = FxInstance::slowed_reverb(0.8, 0.3, 120.0);
        f.set_warp_rate(0.8);
        f
    };
    let curve = || {
        vec![vec![ParamCurve {
            param: "rate".into(),
            keys: vec![
                AutoKey::shaped(Tick(0), 0.5, SegShape::Linear),
                AutoKey::shaped(Tick(360_000), 1.5, SegShape::Linear),
            ],
            source: CurveSource::Keys,
        }]]
    };
    {
        let app = h.state_mut();
        crate::layout_tests::edit_project(app, |p| {
            p.media.push(MediaRef::new(MediaId(1), "synth:1"));
            p.ensure_tracks(LaneKind::Audio, 1);
            for (id, kind) in [(1u64, ClipKind::Video), (2, ClipKind::Audio)] {
                p.clips.push(ClipEvent {
                    role: None, holds: Vec::new(),
        trackers: Vec::new(),
                    r#gen: None,
                    gen_auto: Vec::new(),
                    gen_source: None,
                    overrides: Vec::new(),
                    geometry: Default::default(),
                    geometry_pos: 0,
                    geometry_auto: Vec::new(),
                    masks: Default::default(),
                    id: ClipId(id),
                    link_group: Some(GroupId(1)),
                    kind,
                    lane: 0,
                    start: Tick(0),
                    duration: Tick(360_000),
                    source_in: Tick(0),
                    media: MediaId(1),
                    gain_db: 0.0,
                    reversed: false,
                    fx: vec![slowed()],
                    fx_bypass: vec![false],
                    fx_auto: curve(),
                    opacity: 1.0,
                    fx_off: false,
                    fx_in: Vec::new(),
                });
            }
        });
    }
    h.step();
    let warns = |h: &egui_kittest::Harness<'static, crate::app::KtApp>| {
        h.state().notices.iter().filter(|n| n.severity == Severity::Warn).count()
    };
    let w0 = warns(&h);
    let original = h.state().model.project().clips.iter().find(|c| c.id == ClipId(2)).cloned().unwrap();
    let mut problems: Vec<String> = Vec::new();

    // 1. Ctrl+C / Ctrl+V: the copy carries the chain and the curves, with its partner
    h.state_mut().select_only(ClipId(2));
    h.event(egui::Event::Copy);
    h.step();
    let copied = h.state().clipboard.clips.len();
    if copied != 2 {
        problems.push(format!("Ctrl+C copied {copied} events, not the event and its partner"));
    }
    h.state_mut().player.seek(Tick(900_000));
    h.event(egui::Event::Paste(String::new()));
    h.step();
    let pasted: Vec<ClipEvent> =
        h.state().model.project().clips.iter().filter(|c| c.start == Tick(900_000)).cloned().collect();
    if pasted.len() != 2 {
        problems.push(format!("Ctrl+V pasted {} events at the cursor, not two", pasted.len()));
    }
    if let Some(a) = pasted.iter().find(|c| c.kind == ClipKind::Audio)
        && (a.fx != original.fx || a.fx_auto != original.fx_auto || a.fx_bypass != original.fx_bypass)
    {
        problems.push("the pasted copy lost its slowed chain or its speed curve".into());
    }

    // 2. S with the cursor in the middle of the original: both partners split at the integral
    let mid = Tick(180_000);
    h.state_mut().select_only(ClipId(2));
    h.state_mut().player.seek(mid);
    h.key_press(egui::Key::S);
    h.step();
    let at0: Vec<ClipEvent> = h
        .state()
        .model
        .project()
        .clips
        .iter()
        .filter(|c| c.start < Tick(900_000))
        .cloned()
        .collect();
    if at0.len() != 4 {
        problems.push(format!("S made {} events of the slowed pair, not four", at0.len()));
    }
    let right = at0.iter().find(|c| c.kind == ClipKind::Audio && c.start == mid).cloned();
    match &right {
        Some(r) => {
            let want = clip_slice(&original, TickRange::new(mid, Tick(360_000)), r.id);
            if r.source_in != want.source_in || r.duration != want.duration || r.fx_auto != want.fx_auto {
                problems.push(format!(
                    "the right half's entry point is not the integral of the speed: {} vs {}",
                    r.source_in.0, want.source_in.0
                ));
            }
        }
        None => problems.push("S left no audio piece starting at the cursor".into()),
    }

    // 3. the right half: copied, deleted, pasted elsewhere — it keeps its material
    if let Some(r) = &right {
        h.state_mut().select_only(r.id);
        h.event(egui::Event::Copy);
        h.step();
        h.key_press(egui::Key::Delete);
        h.step();
        h.state_mut().player.seek(Tick(1_800_000));
        h.event(egui::Event::Paste(String::new()));
        h.step();
        let back = h
            .state()
            .model
            .project()
            .clips
            .iter()
            .find(|c| c.kind == ClipKind::Audio && c.start == Tick(1_800_000))
            .cloned();
        match back {
            Some(b) if b.source_in == r.source_in && b.fx_auto == r.fx_auto && b.fx == r.fx => {}
            Some(b) => problems.push(format!(
                "the pasted right half lost its material: entry {} vs {}",
                b.source_in.0, r.source_in.0
            )),
            None => problems.push("the right half was not pasted back".into()),
        }
    }

    // 4. a region over the first half of the left piece: the copy holds the piece by the integral
    {
        let app = h.state_mut();
        app.selected.clear();
        crate::layout_tests::edit_project(app, |p| {
            p.region = Some(Region { start: Tick(45_000), end: Tick(135_000) });
        });
    }
    h.step();
    h.event(egui::Event::Copy);
    h.step();
    let piece = h.state().clipboard.clips.iter().find(|c| c.kind == ClipKind::Audio).cloned();
    match piece {
        Some(p) => {
            let want = clip_slice(&original, TickRange::new(Tick(45_000), Tick(135_000)), p.id);
            if p.source_in != want.source_in || p.duration != want.duration {
                problems.push(format!(
                    "the region copy's entry point is not the integral: {} vs {}",
                    p.source_in.0, want.source_in.0
                ));
            }
        }
        None => problems.push("the region copy took no audio piece".into()),
    }

    let w1 = warns(&h);
    if w1 != w0 {
        let last: Vec<String> = h.state().notices.iter().rev().take(w1 - w0).map(|n| n.text.clone()).collect();
        problems.push(format!("a gesture was refused: {}", last.join(" | ")));
    }
    assert!(problems.is_empty(), "a slowed event is not edited like any event: {}", problems.join("; "));
}

/// Test 912 (slowed-reverb-is-an-event, ktprompts 26.10.18 item 1): the morpher picker offers
/// AUDIO effects.
///
/// The owner: "the morpher does not let me put audio effects on". Its single strip (R.35 S2)
/// passed "video" to the picker since the two strips were merged — no reason was ever written.
/// Here the person's path: the morpher window over an audio and a video track, "+ effect…",
/// "pitch" in the search, Pitch shift; the patch carries it in its AUDIO chain, the audio event
/// under the layer gets it, the video event does not.
#[test]
fn t912_morpher_picker_offers_audio_effects() {
    use egui_kittest::kittest::Queryable;
    use kt_model::*;
    crate::i18n::set_lang(crate::i18n::Lang::Ru);
    let pitch = crate::fx_registry::registry()
        .iter()
        .find(|e| e.template.tag() == FxInstance::builtin("pitch_shift").tag())
        .expect("Pitch shift in the registry");
    let mut h = crate::layout_tests::harness_sized(1600.0, 900.0);
    {
        let app = h.state_mut();
        crate::layout_tests::edit_project(app, |p| {
            p.media.push(MediaRef::new(MediaId(1), "synth:1"));
            p.ensure_tracks(LaneKind::Audio, 1);
            p.ensure_tracks(LaneKind::Morph, 1);
            for (id, kind) in [(1u64, ClipKind::Video), (2, ClipKind::Audio)] {
                p.clips.push(ClipEvent {
                    role: None, holds: Vec::new(),
        trackers: Vec::new(),
                    r#gen: None,
                    gen_auto: Vec::new(),
                    gen_source: None,
                    overrides: Vec::new(),
                    geometry: Default::default(),
                    geometry_pos: 0,
                    geometry_auto: Vec::new(),
                    masks: Default::default(),
                    id: ClipId(id),
                    link_group: None,
                    kind,
                    lane: 0,
                    start: kt_time::Tick(0),
                    duration: kt_time::Tick(180_000),
                    source_in: kt_time::Tick(0),
                    media: MediaId(1),
                    gain_db: 0.0,
                    reversed: false,
                    fx: vec![],
                    fx_bypass: vec![],
                    fx_auto: vec![],
                    opacity: 1.0,
                    fx_off: false,
                    fx_in: Vec::new(),
                });
            }
            p.morphers.push(MorpherEvent {
                id: MorphId(1),
                lane: 0,
                start: kt_time::Tick(45_000),
                duration: kt_time::Tick(90_000),
                targets: MorphTargets::Clips { ids: vec![ClipId(1), ClipId(2)] },
                patch: MorphPatch::default(),
                timed: true,
                strength: 1.0,
                fade_in: kt_time::Tick::ZERO,
                fade_out: kt_time::Tick::ZERO,
                enabled: true,
            });
        });
        app.open_morph_editor(MorphId(1));
    }
    h.step();
    h.step();
    h.get_by_label(crate::i18n::tr(crate::i18n::k::fxreg::ADD)).click();
    h.step();
    h.step();
    // the gallery lists the audio kinds next to the video ones
    for audio in ["reverb", "compressor"] {
        let e = crate::fx_registry::filter_entries(
            crate::fx_registry::registry(),
            crate::fx_registry::PickKinds::Both,
            audio,
        );
        assert!(
            e.iter().any(|e| e.audio && h.query_by_label(e.name).is_some()),
            "the morpher gallery does not show the audio kind “{audio}”"
        );
    }
    assert!(h.query_by_label("Blur").is_some(), "and the video kinds are still there");
    h.event(egui::Event::Text("pitch".into()));
    h.step();
    h.step();
    h.get_by_label(pitch.name).click();
    h.step();
    h.step();
    let m = h.state().model.project().morphers[0].clone();
    assert!(
        m.patch.audio_fx.iter().any(|f| f.tag() == pitch.template.tag()),
        "Pitch shift did not land in the patch's audio chain: {:?} / {:?}",
        m.patch.audio_fx,
        m.patch.video_fx
    );
    assert!(m.patch.video_fx.is_empty(), "an audio effect landed in the video chain");
    assert!(h.query_by_label(pitch.name).is_some(), "the strip shows Pitch shift after the morph slot");
    let eff = h.state().model.project().effective_clips();
    let has_pitch = |id: u64| {
        eff.iter()
            .filter(|c| kt_model::same_clip(c.id, ClipId(id)))
            .any(|c| c.fx.iter().any(|f| f.tag() == pitch.template.tag()))
    };
    assert!(has_pitch(2), "the audio event under the layer did not get Pitch shift");
    assert!(!has_pitch(1), "the video event got an audio effect");
}

/// Test 929 (selection-copy-target, ktprompts 26.10.18 item 5): three ways to a region over an
/// event — the triple click, Shift+double-click and the menu item — are one body, and the event's
/// hint and the menu item's chord column promise the triple click in every catalog.
#[test]
fn t929_three_ways_to_a_region_over_an_event_are_one() {
    use crate::i18n::{Lang, k, set_lang, tr};
    use kt_model::*;
    let scene = || {
        let (mut h, _) = crate::layout_tests::harness_three_clips_dt(Some(0.02));
        h.step();
        let g = h.state().tl_geom.clone().expect("geometry");
        (h, g)
    };
    let press = |h: &mut egui_kittest::Harness<'static, crate::app::KtApp>, pos: egui::Pos2, n: usize, m: egui::Modifiers| {
        h.event(egui::Event::ModifiersChanged(m));
        h.hover_at(pos);
        h.step();
        for _ in 0..n {
            for pressed in [true, false] {
                h.event(egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: m });
            }
        }
        h.step();
        h.step();
        h.event(egui::Event::ModifiersChanged(egui::Modifiers::NONE));
        h.step();
    };
    // the triple click (2 clicks, a frame, the third)
    let (mut h, g) = scene();
    let pos = egui::pos2(g.tick_to_x(125_000), g.lane_y(ClipKind::Video, 0, 0.6));
    press(&mut h, pos, 2, egui::Modifiers::NONE);
    press(&mut h, pos, 1, egui::Modifiers::NONE);
    let by_triple = h.state().model.project().region.expect("the triple click set no region");
    // Shift+double-click
    let (mut h, g) = scene();
    let pos = egui::pos2(g.tick_to_x(125_000), g.lane_y(ClipKind::Video, 0, 0.6));
    press(&mut h, pos, 2, egui::Modifiers::SHIFT);
    let by_shift = h.state().model.project().region.expect("Shift+double-click set no region");
    // the menu item's body
    let (mut h, _) = scene();
    h.state_mut().region_from_event(ClipId(2));
    let by_menu = h.state().model.project().region.expect("the menu item set no region");
    assert_eq!(by_triple, by_shift, "the triple click and Shift+double-click give different regions");
    assert_eq!(by_triple, by_menu, "the triple click and the menu item give different regions");

    // the promise: the event hint names the triple click, the menu chord column shows it
    let mut problems = Vec::new();
    for lang in [Lang::En, Lang::Ru, Lang::Es, Lang::Ar, Lang::Zh] {
        set_lang(lang);
        let hint = tr(k::tl::hint::CLIP);
        let accel = tr(k::tl::menu::REGION_FROM_EVENT_ACCEL);
        if accel.contains("Shift") {
            problems.push(format!("{}: the chord column still shows Shift+double-click: {accel}", lang.code()));
        }
        if !hint.contains(accel) && !hint.to_lowercase().contains(&accel.to_lowercase()) {
            // the hint names the gesture in words; the chord is "3×click": both must name it
            let names_triple = ["triple", "тройной", "triple clic", "ثلاثي", "三击"].iter().any(|w| hint.contains(w));
            if !names_triple {
                problems.push(format!("{}: the event hint does not name the triple click: {hint}", lang.code()));
            }
        }
    }
    set_lang(Lang::Ru);
    assert!(problems.is_empty(), "the triple click is not promised: {}", problems.join("; "));
}

/// The FFmpeg window with the Windows rules forced, its download root and choice file in the
/// test's own folder, **Open folder** recorded instead of run, and `urls` as the mirrors
/// (ffmpeg-download-window-info, D6). `sha`/`size` describe the archive they serve.
fn ffmpeg_window(
    tag: &str,
    urls: Vec<String>,
    sha: String,
    size: Option<u64>,
) -> (egui_kittest::Harness<'static, crate::app::KtApp>, std::path::PathBuf) {
    let dir = std::env::temp_dir().join(format!("kt-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let mut h = crate::layout_tests::harness();
    {
        let ui = &mut h.state_mut().ffmpeg_ui;
        ui.os = kt_ffmpeg::search::Os::Windows;
        ui.download_root = dir.join("ffmpeg");
        ui.choice_file = dir.join("choice.txt");
        ui.test_open = Some(Vec::new());
        ui.source = crate::ffmpeg_setup::DownloadSource {
            urls,
            sha256: sha,
            version: crate::ffmpeg_setup::PINNED_VERSION.into(),
            size,
            archive: crate::ffmpeg_setup::PINNED_ARCHIVE.into(),
        };
        ui.open = true;
    }
    h.step();
    h.step();
    (h, dir)
}

/// What **Open folder** must show when nothing was installed (D5): the folder of a loaded FFmpeg
/// when it is one (wine and Windows load a real build folder), else the download root.
fn folder_without_install(root: &std::path::Path) -> std::path::PathBuf {
    kt_ffmpeg::loaded_place()
        .map(std::path::PathBuf::from)
        .filter(|p| p.is_dir())
        .unwrap_or_else(|| root.to_path_buf())
}

/// Step the window until the download job ends (a deadline, not a count), collecting what it
/// showed on the way.
fn run_download(h: &mut egui_kittest::Harness<'static, crate::app::KtApp>) -> Vec<String> {
    let mut seen = Vec::new();
    let deadline = kt_time::test_deadline();
    loop {
        h.step();
        seen.extend(crate::layout_tests::shown_texts(h));
        if h.state().ffmpeg_ui.job.is_none() {
            break;
        }
        assert!(std::time::Instant::now() < deadline, "the download did not end");
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    h.step();
    seen
}

/// Test 950 (ffmpeg-download-window-info, D7): BEFORE the click the window says what Download
/// will do — the archive, its size, the host and the mirror, the start of the checksum with the
/// whole value in monospace under the sentence, **Copy** beside it (dot-memo-popups D3), where it
/// goes and how to undo it — with **Download** and **Open folder** in the actions row.
#[test]
fn t950_ffmpeg_window_says_what_download_does() {
    use crate::ffmpeg_setup::{PINNED_ARCHIVE, PINNED_SHA256, PINNED_SIZE, PINNED_URLS, PINNED_VERSION};
    use crate::i18n::{k, tr};
    use egui_kittest::kittest::Queryable;
    let urls: Vec<String> = PINNED_URLS.iter().map(|u| u.to_string()).collect();
    let (mut h, dir) = ffmpeg_window("t950", urls, PINNED_SHA256.into(), Some(PINNED_SIZE));
    let dest = dir.join("ffmpeg").join(PINNED_VERSION);
    let want = crate::tf!(
        k::ffmpeg::WHAT_HAPPENS,
        PINNED_ARCHIVE,
        PINNED_SIZE.div_ceil(1024 * 1024),
        "www.gyan.dev",
        "github.com",
        crate::ffmpeg_setup::short_hash(PINNED_SHA256)
    );
    let place = crate::tf!(k::ffmpeg::WHAT_HAPPENS_WHERE, dest.display());
    let shown = crate::layout_tests::shown_texts(&h);
    for w in [&want, &place] {
        assert!(shown.iter().any(|t| t == w), "the “what happens” block is not shown:\n{w}\n{shown:?}");
    }
    assert!(want.contains("4d2060a8b34a940a…") && want.contains("(57 "), "{want}");
    assert!(h.query_by_label(&crate::tf!(k::ffmpeg::DOWNLOAD, PINNED_VERSION)).is_some(), "no Download");
    assert!(h.query_by_label(tr(k::ffmpeg::OPEN_FOLDER)).is_some(), "no Open folder");
    // the whole hash in monospace under the sentence, **Copy** beside it (dot-memo-popups D3)
    assert!(shown.iter().any(|t| t == PINNED_SHA256), "the whole hash is not shown under the sentence: {shown:?}");
    assert!(h.query_by_label(tr(k::controls::code::COPY)).is_some(), "no Copy beside the hash");
    // at rest no job runs, so the window adds no 100 ms cadence of its own (invariant 12; the
    // program's 250 ms idle tick is t20's)
    assert!(h.state().ffmpeg_ui.job.is_none(), "a job runs at rest");
    // Open folder before any download: the download root, created so it can be shown
    h.get_by_label(tr(k::ffmpeg::OPEN_FOLDER)).click();
    h.step();
    h.step();
    let want = folder_without_install(&dir.join("ffmpeg"));
    assert_eq!(h.state().ffmpeg_ui.test_open.as_deref(), Some(&[want.clone()][..]));
    if want == dir.join("ffmpeg") {
        assert!(dir.join("ffmpeg").is_dir(), "the root was not created");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// Test 951 (ffmpeg-download-window-info, D1/D2): WHILE downloading, the window names the mirror
/// in use and its number, the bytes with speed and time left, and under "Tried:" the mirror that
/// failed with its reason; **Cancel** stands where **Download** was. The phase texts come from the
/// same `progress_text`.
#[test]
fn t951_ffmpeg_window_tells_the_download_as_it_goes() {
    use crate::ffmpeg_setup::tests::{make_archive, serve, serve_status, sha};
    use crate::ffmpeg_setup::{DownloadProgress, Phase, progress_text};
    use crate::i18n::{k, tr};
    use egui_kittest::kittest::Queryable;
    let tmp = std::env::temp_dir().join(format!("kt-t951a-{}", std::process::id()));
    std::fs::create_dir_all(&tmp).unwrap();
    let bytes = make_archive(&tmp.join("a.7z"));
    let urls = vec![serve_status("404 Not Found"), serve(bytes.clone(), 0, true)];
    let (mut h, dir) = ffmpeg_window("t951", urls, sha(&bytes), Some(bytes.len() as u64));
    h.get_by_label(&crate::tf!(k::ffmpeg::DOWNLOAD, crate::ffmpeg_setup::PINNED_VERSION)).click();
    h.step();
    let mut saw_cancel = false;
    let mut seen = Vec::new();
    let deadline = kt_time::test_deadline();
    while h.state().ffmpeg_ui.job.is_some() {
        assert!(std::time::Instant::now() < deadline, "the download did not end");
        h.step();
        saw_cancel |= h.query_by_label(tr(k::ffmpeg::CANCEL)).is_some();
        seen.extend(crate::layout_tests::shown_texts(&h));
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    let has = |s: &str| seen.iter().any(|t| t.contains(s));
    assert!(saw_cancel, "Cancel was not shown while downloading");
    assert!(has(&crate::tf!(k::ffmpeg::MIRROR, "127.0.0.1", 2, 2)), "the mirror line is missing");
    assert!(has(tr(k::ffmpeg::TRIED)) && has("404"), "the failed mirror is not listed with its 404");
    let mb_line = crate::tf!(k::ffmpeg::PROGRESS, 0, 1);
    assert!(has(&mb_line), "the bytes line “{mb_line}” is missing");
    // the phase texts of the same function (the phases pass faster than a frame here)
    let p = |phase, unpacked, to_unpack| DownloadProgress { phase, unpacked, to_unpack, ..Default::default() };
    assert_eq!(progress_text(&p(Phase::Verifying, 0, 0), None).1, tr(k::ffmpeg::VERIFYING));
    assert_eq!(progress_text(&p(Phase::Unpacking, 2, 3), None).1, crate::tf!(k::ffmpeg::UNPACKING, 2, 3));
    let receiving = DownloadProgress {
        phase: Phase::Receiving,
        done: 12 * 1024 * 1024,
        announced: Some(57 * 1024 * 1024),
        ..Default::default()
    };
    let text = progress_text(&receiving, Some(4.0 * 1024.0 * 1024.0)).1;
    assert_eq!(
        text,
        format!(
            "{} · {} · {}",
            crate::tf!(k::ffmpeg::PROGRESS, 12, 57),
            crate::tf!(k::ffmpeg::SPEED, "4.0"),
            crate::tf!(k::ffmpeg::LEFT_SECS, 11)
        )
    );
    let stalled = progress_text(&receiving, None).1;
    assert_eq!(stalled, format!("{} · —", crate::tf!(k::ffmpeg::PROGRESS, 12, 57)), "a stall shows a dash, no time");
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(&tmp);
}

/// Test 952 (ffmpeg-download-window-info, D5): AFTER a success the window says where it went and
/// that the checksum matched, the whole of it in monospace beside **Copy** (dot-memo-popups D3),
/// and **Open folder** shows that folder; after a failure it lists every
/// mirror with its own reason, leaves no traces, and **Open folder** shows the download root.
#[test]
fn t952_ffmpeg_window_after_success_and_failure() {
    use crate::ffmpeg_setup::tests::{entries, make_archive, serve, serve_status, sha};
    use crate::i18n::{k, tr};
    use egui_kittest::kittest::Queryable;
    let tmp = std::env::temp_dir().join(format!("kt-t952a-{}", std::process::id()));
    std::fs::create_dir_all(&tmp).unwrap();
    let bytes = make_archive(&tmp.join("a.7z"));

    // success
    let (mut h, dir) = ffmpeg_window("t952", vec![serve(bytes.clone(), 0, false)], sha(&bytes), None);
    // the label in the harness's language (set when the harness is built)
    let download = crate::tf!(k::ffmpeg::DOWNLOAD, crate::ffmpeg_setup::PINNED_VERSION);
    h.get_by_label(&download).click();
    let seen = run_download(&mut h);
    let dest = dir.join("ffmpeg").join(crate::ffmpeg_setup::PINNED_VERSION);
    let shown = crate::layout_tests::shown_texts(&h);
    let into = crate::tf!(k::ffmpeg::INSTALLED_INTO, dest.display());
    let matches = crate::tf!(k::ffmpeg::SHA_MATCHES, crate::ffmpeg_setup::short_hash(&sha(&bytes)));
    assert!(shown.contains(&into) && shown.contains(&matches), "the success block: {shown:?}");
    // the whole verified hash in the same form, **Copy** beside it (dot-memo-popups D3)
    assert!(shown.contains(&sha(&bytes)), "the whole verified hash is not shown: {shown:?}");
    assert!(h.query_by_label(tr(k::controls::code::COPY)).is_some(), "no Copy beside the verified hash");
    assert!(!seen.is_empty());
    h.get_by_label(tr(k::ffmpeg::OPEN_FOLDER)).click();
    h.step();
    h.step();
    assert_eq!(h.state().ffmpeg_ui.test_open.as_deref(), Some(&[dest.clone()][..]), "Open folder after a success");
    let _ = std::fs::remove_dir_all(&dir);

    // failure: a 404, then a wrong checksum
    let wrong = "0".repeat(64);
    let urls = vec![serve_status("404 Not Found"), serve(bytes.clone(), 0, false)];
    let (mut h, dir) = ffmpeg_window("t952b", urls, wrong.clone(), None);
    h.get_by_label(&download).click();
    run_download(&mut h);
    let shown = crate::layout_tests::shown_texts(&h);
    let has = |s: &str| shown.iter().any(|t| t.contains(s));
    assert!(has(crate::tf!(k::ffmpeg::FAILED, "").trim_end()), "the failure is not said: {shown:?}");
    assert!(has(tr(k::ffmpeg::TRIED)), "no “Tried:” list");
    assert!(has("— 404") || has("404"), "the first mirror's reason");
    assert!(has(&format!("checksum mismatch: expected {wrong}")), "the second mirror's reason: {shown:?}");
    assert!(entries(&dir.join("ffmpeg")).is_empty(), "traces left: {:?}", entries(&dir.join("ffmpeg")));
    h.get_by_label(tr(k::ffmpeg::OPEN_FOLDER)).click();
    h.step();
    h.step();
    let want = folder_without_install(&dir.join("ffmpeg"));
    assert_eq!(h.state().ffmpeg_ui.test_open.as_deref(), Some(&[want][..]), "Open folder after a failure");
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(&tmp);
}

/// The t848 archive with one DLL of 6 KB that does not compress: at the slow server's 64 bytes every 20 ms it
/// downloads for about two seconds, long enough for a test to act meanwhile (t4802).
fn long_archive(path: &std::path::Path) -> Vec<u8> {
    let mut noise = vec![0u8; 6 * 1024];
    let mut x = 0x9e37_79b9_7f4a_7c15u64;
    for b in noise.iter_mut() {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        *b = x as u8;
    }
    let mut w = sevenz_rust2::ArchiveWriter::create(path).unwrap();
    for (name, data) in [
        ("ffmpeg-9.0.2-full_build-shared/bin/avcodec-63.dll", &noise[..]),
        ("ffmpeg-9.0.2-full_build-shared/LICENSE", &b"GPLv3"[..]),
    ] {
        w.push_archive_entry(sevenz_rust2::ArchiveEntry::new_file(name), Some(data)).unwrap();
    }
    w.finish().unwrap();
    std::fs::read(path).unwrap()
}

/// t4802 (ffmpeg-download-keep-first, found-defects 1047): a folder of the pin's name that appears in the
/// download root while the download runs stays whole — this attempt is not installed over it and leaves no
/// trace — and the window says what is kept and what to do, in the error style, with nothing shown as
/// installed, no **Download** and no rescan of its own (counted: `ffmpeg_rescan` does not run — the window's frame
/// takes `rescan_wanted` before a test could read it). Red on the code before, on any system: the folder was
/// removed where no process held it, and the window showed it as installed.
#[test]
fn t4802_a_folder_that_appeared_meanwhile_is_kept_and_the_window_says_so() {
    use crate::ffmpeg_setup::tests::{entries, serve, sha};
    use crate::ffmpeg_setup::{DownloadSource, PINNED_VERSION, Phase, download_and_install};
    use crate::i18n::{k, tr};
    use egui_kittest::kittest::Queryable;
    use std::sync::atomic::{AtomicBool, Ordering};
    let tmp = std::env::temp_dir().join(format!("kt-t4802a-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp);
    std::fs::create_dir_all(&tmp).unwrap();
    let bytes = long_archive(&tmp.join("a.7z"));
    let src = DownloadSource {
        urls: vec![serve(bytes.clone(), 0, true)],
        sha256: sha(&bytes),
        version: PINNED_VERSION.into(),
        size: Some(bytes.len() as u64),
        archive: "ffmpeg-mini.7z".into(),
    };
    let theirs = b"put there by another copy of the program";

    // 1. the download itself: the answer is "kept"; the folder and its file are whole; the DLLs this attempt
    //    fetched are neither kept nor used; nothing of the attempt is left in the root
    let root = tmp.join("one");
    let dest = root.join(PINNED_VERSION);
    let made = AtomicBool::new(false);
    let err = download_and_install(&src, &root, &|| false, &|s| {
        if s.phase == Phase::Receiving && s.done > 0 && !made.swap(true, Ordering::SeqCst) {
            std::fs::create_dir_all(dest.join("sub")).unwrap();
            std::fs::write(dest.join("theirs.txt"), theirs).unwrap();
        }
    })
    .expect_err("a download over the folder that appeared meanwhile installs nothing");
    assert_eq!(err, "kept", "the download's answer (the sentinel, as \"cancelled\" is)");
    assert!(made.load(Ordering::SeqCst), "the folder never appeared: the server was not slow enough");
    assert_eq!(std::fs::read(dest.join("theirs.txt")).unwrap(), theirs);
    assert_eq!(entries(&dest), ["sub".to_string(), "theirs.txt".to_string()], "this attempt's DLLs went into the folder that appeared");
    assert_eq!(entries(&root), [PINNED_VERSION.to_string()], "a trace of the attempt is left");

    // 2. the window: View → FFmpeg… → Download, and the folder appears while the bar moves
    let (mut h, dir) = ffmpeg_window("t4802", src.urls.clone(), src.sha256.clone(), src.size);
    let download = crate::tf!(k::ffmpeg::DOWNLOAD, PINNED_VERSION);
    let rescans = crate::ffmpeg_setup::tests::RESCANS.load(Ordering::Relaxed);
    h.get_by_label(&download).click();
    // the frame of the click starts the job (kittest's click queues its events for the next frame)
    h.step();
    assert!(h.state().ffmpeg_ui.job.is_some(), "Download did not start a job");
    let (root, dest) = (dir.join("ffmpeg"), dir.join("ffmpeg").join(PINNED_VERSION));
    let mut made_at = None;
    let deadline = kt_time::test_deadline();
    while h.state().ffmpeg_ui.job.is_some() {
        assert!(std::time::Instant::now() < deadline, "the download did not end");
        h.step();
        if made_at.is_none()
            && h.state().ffmpeg_ui.last.as_ref().is_some_and(|p| p.phase == Phase::Receiving && p.done > 0)
        {
            std::fs::create_dir_all(&dest).unwrap();
            std::fs::write(dest.join("theirs.txt"), theirs).unwrap();
            made_at = Some(h.state().ffmpeg_ui.last.as_ref().map_or(0, |p| p.done));
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    h.step();
    h.step();
    assert!(
        made_at.is_some(),
        "the job ended before a byte of it was seen: the server was not slow enough ({:?}, {:?})",
        h.state().ffmpeg_ui.message,
        h.state().ffmpeg_ui.installed
    );
    assert_eq!(std::fs::read(dest.join("theirs.txt")).unwrap(), theirs, "the folder that appeared was not kept");
    assert_eq!(entries(&dest), ["theirs.txt".to_string()], "this download's DLLs were unpacked into it");
    assert_eq!(entries(&root), [PINNED_VERSION.to_string()], "a trace of the attempt is left");
    // nothing is installed and the program rescanned nothing: the message is still the kept line, in the error
    // style (`true`), and nothing of the success block is drawn
    let kept = crate::tf!(k::ffmpeg::KEPT, PINNED_VERSION);
    assert!(kept.contains(PINNED_VERSION) && kept.contains(tr(k::ffmpeg::RESCAN)), "{kept}");
    assert_eq!(h.state().ffmpeg_ui.installed, None);
    assert_eq!(h.state().ffmpeg_ui.message, Some((true, kept.clone())));
    // the program rescanned nothing of its own: `ffmpeg_rescan` did not run while the job ended and the frames after it
    // (the window's frame takes `rescan_wanted` before any test could read it — the count is what stands)
    assert_eq!(crate::ffmpeg_setup::tests::RESCANS.load(Ordering::Relaxed), rescans, "the program rescanned after a kept download");
    assert_eq!(h.state().ffmpeg_ui.last, None, "the mirrors tried are not the reason: the list goes");
    let shown = crate::layout_tests::shown_texts(&h);
    assert!(shown.contains(&kept), "the kept line is not shown:\n{shown:?}");
    for not in [k::ffmpeg::INSTALLED_INTO, k::ffmpeg::SHA_MATCHES] {
        let head = crate::tf!(not, "").trim_end().to_string();
        assert!(!shown.iter().any(|t| t.starts_with(&head)), "shown as installed: {shown:?}");
    }
    // Download is gone, as after any download; Rescan and Open folder stay
    assert!(h.query_by_label(&download).is_none(), "Download is offered over the pin's folder");
    assert!(h.query_by_label(tr(k::ffmpeg::RESCAN)).is_some(), "no Rescan");
    h.get_by_label(tr(k::ffmpeg::OPEN_FOLDER)).click();
    h.step();
    h.step();
    let want = folder_without_install(&root);
    assert_eq!(h.state().ffmpeg_ui.test_open.as_deref(), Some(&[want][..]), "Open folder with nothing installed");
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(&tmp);
}

/// The window layer ids on screen (render-window-v1-parity t956/t958): a test takes them once on a
/// bare harness and asks `unregistered_windows` for what its scene added.
pub(crate) fn middle_layers(h: &egui_kittest::Harness<'_, crate::app::KtApp>) -> std::collections::HashSet<egui::Id> {
    h.ctx.memory(|m| {
        m.areas().visible_layer_ids().into_iter().filter(|l| l.order == egui::Order::Middle).map(|l| l.id).collect()
    })
}

/// The windows on screen that a scene opened and the `WINDOWS` registry does not hold.
pub(crate) fn unregistered_windows(
    h: &egui_kittest::Harness<'_, crate::app::KtApp>,
    bare: &std::collections::HashSet<egui::Id>,
) -> Vec<egui::Id> {
    let known: Vec<egui::Id> = WINDOWS.iter().map(|(id, _)| egui::Id::new(*id)).collect();
    middle_layers(h).into_iter().filter(|id| !bare.contains(id) && !known.contains(id)).collect()
}

/// Test 958 (render-window-v1-parity, D8): an existing file is not touched without Replace.
///
/// `launch_render` passed the path straight to the export, and the muxer's `avio_open` truncated the
/// old file at once — a cancelled or failed render then also deleted it (ktprompts v26.10 U1).
#[test]
fn t958_render_over_an_existing_file_is_asked_first() {
    use crate::i18n::{k, tr};
    use egui_kittest::kittest::Queryable;
    // a window's first frame only measures it: the button is pressed once it stands in place
    fn press(h: &mut egui_kittest::Harness<'static, crate::app::KtApp>, label: &str) {
        for _ in 0..3 {
            h.step();
        }
        h.get_by_label(label).click();
        for _ in 0..3 {
            h.step();
        }
    }
    use crate::app::Ask;
    let dir = std::env::temp_dir().join(format!("kt-t958-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let old = dir.join("kt-demo-12s.mp4");
    let bytes: Vec<u8> = (0..4096u32).map(|i| (i % 251) as u8).collect();
    std::fs::write(&old, &bytes).unwrap();
    let mut h = crate::layout_tests::harness();
    let bare = middle_layers(&h);
    {
        let app = h.state_mut();
        app.render_setup.test_pick = Some(old.clone());
        app.start_render();
    }
    h.step();
    // Render… in the settings window: the question, nothing written
    press(&mut h, tr(k::render::START));
    assert_eq!(h.state().ask, Some(Ask::OverwriteRender { path: old.clone() }), "no overwrite question");
    assert!(h.state().render_job.is_none(), "the render started before the answer");
    let texts = crate::layout_tests::shown_texts(&h);
    let date = crate::journal::stamp_of(std::fs::metadata(&old).unwrap().modified().unwrap())[..16].to_string();
    let body = crate::tf!(k::render::OVERWRITE_BODY, "kt-demo-12s.mp4", crate::render_dialog::size_text(4096), date);
    assert!(texts.contains(&body), "the question does not name the file, its size and date ({body}): {texts:?}");
    assert!(texts.iter().any(|t| t == tr(k::render::OVERWRITE_WHERE)), "the question does not say where to choose again");
    assert_eq!(std::fs::read(&old).unwrap(), bytes, "the file changed before Replace");
    // Choose another name: the save step again (the seam answers the same file) — asked again
    press(&mut h, tr(k::render::OTHER_NAME));
    assert_eq!(h.state().ask, Some(Ask::OverwriteRender { path: old.clone() }), "the save step did not come back");
    assert!(h.state().render_job.is_none(), "another name started the render");
    assert_eq!(std::fs::read(&old).unwrap(), bytes, "the file changed after another name");
    // closing the question returns to the settings with every setting kept
    h.state_mut().render_setup.quality = 31;
    h.state_mut().answer_ask(crate::app::Answer::Cancel);
    h.step();
    assert!(h.state().render_setup.open && h.state().render_setup.quality == 31, "closing lost the settings");
    assert_eq!(std::fs::read(&old).unwrap(), bytes, "the file changed after closing the question");
    press(&mut h, tr(k::render::START));
    // Replace: the render starts
    press(&mut h, tr(k::render::REPLACE));
    assert!(h.state().ask.is_none(), "the question stayed after Replace");
    assert!(h.state().render_job.is_some(), "Replace did not start the render");
    let extra = unregistered_windows(&h, &bare);
    assert!(extra.is_empty(), "windows outside WINDOWS: {extra:?}");
    stop_render(&mut h);

    // a path that does not exist: no question
    let fresh = dir.join("new.mp4");
    {
        let app = h.state_mut();
        app.render_setup.test_pick = Some(fresh);
        app.start_render();
    }
    h.step();
    press(&mut h, tr(k::render::START));
    assert!(h.state().ask.is_none(), "a new path was asked about");
    assert!(h.state().render_job.is_some(), "a new path did not start the render");
    stop_render(&mut h);
    let _ = std::fs::remove_dir_all(&dir);
}

/// Cancel the harness's render and wait for its thread to finish: a job still encoding when the
/// test process exits is torn down inside libav ("pure virtual method called" — SIGABRT).
fn stop_render(h: &mut egui_kittest::Harness<'static, crate::app::KtApp>) {
    let Some(job) = h.state_mut().render_job.as_mut() else { return };
    job.job.cancel();
    let deadline = kt_time::test_deadline();
    while job.result.is_none() && std::time::Instant::now() < deadline {
        job.poll();
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    assert!(job.result.is_some(), "the cancelled render did not finish");
    h.state_mut().render_job = None;
}

/// Test 976 (plugin-api-stage1, D8; capability `plugins`): a plugin from the test door reaches the
/// picker and the chain, and none of the reference lists.
///
/// `test_tint` is registered next to the built-in set in a test build only (`plugins::install`).
/// The reference lists — the assembler's closed `BUILTIN_IDS` and the golden registry
/// `FxInstance::all()` — never hold it; the picker shows it under the category its manifest
/// declares, a click puts it into the chain with its passport's defaults, and the common
/// parameter row draws it. Every catalog key a manifest names exists.
#[test]
fn t976_a_test_door_plugin_reaches_the_picker_and_no_reference_list() {
    use egui_kittest::kittest::Queryable;
    use kt_model::*;
    let tint = crate::plugins::test_tint::ID;
    let reg = crate::plugins::install();
    assert!(reg.get(kt_plugin_api::Family::Fx, tint).is_some() && reg.is_test_only(tint), "the test door did not register {tint}");
    // the reference lists: the assembler's closed list and the golden registry
    assert!(!kt_plugins_builtin::BUILTIN_IDS.contains(&tint), "the closed list holds the test plugin");
    let built_in: Vec<String> =
        reg.ids().iter().filter(|id| !reg.is_test_only(id)).map(|id| id.to_string()).collect();
    assert_eq!(built_in, kt_plugins_builtin::BUILTIN_IDS, "the registry's built-ins are not the closed list");
    assert!(FxInstance::all().iter().all(|f| f.tag() != tint), "the golden registry holds the test plugin");
    // every key a manifest names is in the catalogs (t125 checks they are non-empty in all five)
    for key in crate::plugins::manifest_keys() {
        assert!(crate::i18n::key_by_name(key).is_some(), "a manifest names the missing catalog key {key:?}");
    }
    let entry = crate::fx_registry::registry()
        .iter()
        .find(|e| e.template.tag() == tint)
        .expect("the picker has the test plugin's row");
    assert_eq!(entry.name, "Test Tint");
    assert_eq!(entry.category, crate::i18n::k::fxreg::cat::COLOR, "not under the declared category");
    assert!(entry.video && !entry.audio);

    crate::i18n::set_lang(crate::i18n::Lang::En);
    let mut h = crate::layout_tests::harness_sized(1600.0, 900.0);
    {
        let app = h.state_mut();
        crate::layout_tests::edit_project(app, |p| {
            p.media.push(MediaRef::new(MediaId(1), "synth:1"));
            p.clips.push(ClipEvent {
                role: None, holds: Vec::new(),
        trackers: Vec::new(),
                r#gen: None,
                gen_auto: Vec::new(),
                gen_source: None,
                overrides: Vec::new(),
                geometry: Default::default(),
                geometry_pos: 0,
                geometry_auto: Vec::new(),
                masks: Default::default(),
                id: ClipId(1),
                link_group: None,
                kind: ClipKind::Video,
                lane: 0,
                start: kt_time::Tick(0),
                duration: kt_time::Tick(180_000),
                source_in: kt_time::Tick(0),
                media: MediaId(1),
                gain_db: 0.0,
                reversed: false,
                fx: vec![],
                fx_bypass: vec![],
                fx_auto: vec![],
                opacity: 1.0,
                fx_off: false,
                fx_in: Vec::new(),
            });
        });
        app.open_fx_editor(ClipId(1));
    }
    h.step();
    h.step();
    h.get_by_label(crate::i18n::tr(crate::i18n::k::fxreg::ADD)).click();
    h.step();
    h.step();
    assert!(h.query_by_label("Blur").is_some(), "the picker did not open");
    h.event(egui::Event::Text("tint".into()));
    h.step();
    h.step();
    assert!(h.query_by_label("Blur").is_none(), "the search did not filter the gallery");
    h.get_by_label("Test Tint").click();
    h.step();
    h.step();
    let c = h.state().model.project().clips[0].clone();
    let slot = c.fx.last().expect("the click put nothing into the chain");
    assert_eq!(slot.tag(), tint, "the chain's last node is not the test plugin: {:?}", c.fx);
    assert_eq!(slot.get_param("amount"), Some(0.5), "not the passport's default");
    assert!(h.query_by_label("Test Tint").is_some(), "the strip does not show the plugin");
    let label = crate::i18n::tr(crate::i18n::key_by_name("fxp.amount").expect("fxp.amount"));
    assert!(
        h.query_all_by_label(label).next().is_some(),
        "the common parameter row does not draw the plugin's passport ({label})"
    );
}

/// File › Preferences… the way a person opens it (welcome-window-and-settings).
pub(crate) fn open_preferences(h: &mut egui_kittest::Harness<'static, crate::app::KtApp>) {
    use crate::i18n::{k, tr};
    use egui_kittest::kittest::Queryable;
    h.get_by_label(tr(k::menu::file::TITLE)).click();
    h.step();
    h.step();
    h.get_by_label(tr(k::menu::file::PREFERENCES)).click();
    for _ in 0..3 {
        h.step();
    }
    assert!(h.state().start.prefs_open, "File › Preferences… did not open the window");
}

/// A store for the welcome tests in its own temporary directory.
fn welcome_store(tag: &str) -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!("kt-welcome-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

/// A real project file made of generators (so it opens with a picture and nothing missing).
fn welcome_project(dir: &std::path::Path, name: &str) -> std::path::PathBuf {
    let p = crate::lessons::lesson_project();
    let path = dir.join(format!("{name}.ktren"));
    let text = crate::app::project_text_of(&p, &Default::default(), Some(dir));
    crate::app::write_project_atomic(&path, &text).unwrap();
    path
}

/// t3642 (found-defects 1151): a close never waits on a compile. While the offline device's pipelines are held cold
/// (warming), a poster with no kept composite of its moment is SKIPPED — nothing composes, the previous poster stays —
/// and once the pipelines are warm the next request renders it.
#[test]
fn t3642_a_poster_is_skipped_while_pipelines_warm() {
    crate::alone::own_process!();
    if crate::layout_tests::no_device() {
        return;
    }
    crate::plugins::install();
    let store_dir = welcome_store("t3642-store");
    let projects = welcome_store("t3642-projects");
    let project = welcome_project(&projects, "an edit");
    let store = crate::user_store::StartStore::at(Some(store_dir));
    let app = crate::app::KtApp::open(&project).expect("open");
    let out = store.poster_path(&project).unwrap();
    let job = || crate::welcome::PosterJob {
        out: out.clone(),
        project: app.model.project().clone(),
        base: Some(projects.clone()),
        at: kt_time::Tick(90_000),
        kept: None,
        wand: None,
    };
    kt_gpu::hold_warming_for_tests(true);
    crate::welcome::request_poster(job());
    assert!(crate::welcome::wait_posters(kt_time::TEST_WAIT), "the poster job hung");
    assert!(!out.exists(), "a poster was composed while the pipelines were warming");
    kt_gpu::hold_warming_for_tests(false);
    // the opening warms the project's effects on the offline device: a poster waits for none of it, so the test does
    if let Some(e) = kt_gpu::offline_engine() {
        e.settle();
    }
    crate::welcome::request_poster(job());
    assert!(crate::welcome::wait_posters(kt_time::TEST_WAIT), "the poster job hung");
    assert!(out.exists(), "the next request did not render the skipped poster");
}

/// Test 986 (welcome-window-and-tour, ui-reach): the welcome window shows the five built-in
/// templates and the person's own, the recent rows (a poster and a placeholder) with names and
/// folders, the tour tile, the Guide link and What's new; a template click makes an unnamed
/// project of its size; Help → Welcome window… and a recent card open that project; with
/// "Open the welcome window at start" off (in File › Preferences… since welcome-window-and-settings:
/// the window's own checkbox duplicated the View one, kkt-26.11.01 item 13) the next start opens
/// the last project and no window; nothing repaints while the mouse is still.
///
/// - **PATH** start Kinetren → the welcome window over an empty editor: "Start" with the template
///   rows "1080p25 · 1080p30 · 4K30 · 9:16 · 1:1 · Shorts 60", "Recent" with two cards (a frame of
///   the project and a grey placeholder with initials), "What's new in kt26.11" on the right, and
///   Guide / Preferences… / Close below → click "9:16" → the window closes, the project is
///   1080×1920 30 fps, untitled → Help → Welcome window… → click the first recent card → that
///   project opens → File › Preferences… → uncheck "Open the welcome window at start" → quit and
///   start again → the last project opens directly, no window
#[test]
fn t986_welcome_window_templates_recent_whats_new_and_the_switch() {
    crate::alone::own_process!();
    // the lesson sandbox is built by kt_model::demo, which uses plugin effects (one test per process)
    crate::plugins::install();
    // the recent card's poster is composed on the offline video device: without one there is none (found-defects 1045)
    if crate::layout_tests::no_device() {
        return;
    }
    use crate::i18n::{k, tr};
    use egui_kittest::kittest::Queryable;
    let store_dir = welcome_store("t986-store");
    let projects = welcome_store("t986-projects");
    let older = welcome_project(&projects, "older edit");
    let newest = welcome_project(&projects, "newest edit");
    let mut store = crate::user_store::StartStore::at(Some(store_dir.clone()));
    store.begin_session(None);
    store.touch_recent(&older, None);
    store.touch_recent(&newest, None);
    store.add_template(crate::user_store::UserTemplate {
        name: "Shorts 60".into(),
        width: 1080,
        height: 1920,
        fps: 60,
    });
    // the newest project's poster, by the real offline job (D5); the older one has none
    let app = crate::app::KtApp::open(&newest).expect("open");
    let job_out = store.poster_path(&newest).unwrap();
    // a poster is skipped while the offline device warms what the opening asked (found-defects 1151): settled first
    if let Some(e) = kt_gpu::offline_engine() {
        e.settle();
    }
    crate::welcome::request_poster(crate::welcome::PosterJob {
        out: job_out.clone(),
        project: app.model.project().clone(),
        base: Some(projects.clone()),
        at: kt_time::Tick(90_000),
        kept: None,
        wand: None,
    });
    drop(app);
    assert!(crate::welcome::wait_posters(kt_time::TEST_WAIT), "the poster job hung");
    assert!(job_out.exists(), "the poster was not written");

    let mut h = crate::layout_tests::harness_sized(1440.0, 860.0);
    h.state_mut().start.store = store;
    let ctx = h.ctx.clone();
    h.state_mut().open_welcome(&ctx, None, false);
    // the posters arrive from a helper thread; a frame each
    let deadline = kt_time::test_deadline();
    while h.state().start.welcome.posters.count() < 1 && std::time::Instant::now() < deadline {
        std::thread::sleep(std::time::Duration::from_millis(20));
        h.step();
    }
    h.step();
    // the window fits the screen (an auto-sized window once grew to the screen's maximum)
    let win = h.ctx.memory(|m| m.area_rect(egui::Id::new("kt_welcome"))).expect("the window is drawn");
    assert!(h.ctx.content_rect().contains_rect(win), "the welcome window sticks out of the screen: {win:?}");
    assert_eq!(h.state().start.welcome.posters.count(), 1, "one poster and one placeholder");
    assert_eq!(h.state().start.welcome.primary, crate::welcome::Tile::Recent(0), "the previous project is primary");
    for label in ["1080p25", "1080p30", "4K30", "9:16", "1:1", "Shorts 60", "newest edit", "older edit"] {
        assert!(h.query_all_by_label_contains(label).count() > 0, "the welcome window has no “{label}”");
    }
    for key in [k::welcome::TOUR, k::welcome::GUIDE, k::menu::file::PREFERENCES] {
        assert!(h.query_all_by_label_contains(tr(key)).count() > 0, "the welcome window has no “{}”", tr(key));
    }
    // one switch, one place: the window has no checkbox of its own (kkt-26.11.01 item 13)
    assert!(
        h.query_all_by_label_contains(tr(k::prefs::WELCOME_AT_START)).count() == 0,
        "the welcome window carries the start switch again"
    );
    // the folder as the card names it: canonical, as a person reads it — on Windows the temp
    // directory may be an 8.3 spelling (`RUNNER~1`) that canonicalisation expands, and the bare
    // `canonicalize` added the verbatim `\\?\` (CI of 94e36e9e on windows-latest)
    let folder = kt_dirs::canonical(&projects).unwrap().display().to_string();
    assert!(h.query_all_by_label_contains(&folder).count() >= 2, "each card names its folder: {folder}");
    // a CARD (a label naming the projects' folder) — What's new may quote the prefix in prose
    use egui_kittest::kittest::NodeT;
    let tag = projects.file_name().unwrap().to_string_lossy().to_string();
    let cards: Vec<String> = h
        .query_all_by_label_contains(&tag)
        .filter_map(|n| n.accesskit_node().label().map(|l| l.to_string()))
        .collect();
    assert!(cards.iter().all(|l| !l.contains(r"\\?\")), "a card shows the verbatim prefix: {cards:?}");
    let (ver, _) = crate::guide::whats_new(kt_version::SHORT);
    let head = if ver == kt_version::SHORT {
        crate::tf!(k::welcome::WHATS_NEW, &ver)
    } else {
        crate::tf!(k::welcome::WHATS_NEW_OLDER, &ver)
    };
    assert!(h.query_all_by_label_contains(&head).count() > 0, "no What's new panel: “{head}”");
    // nothing repaints while the mouse is still (invariant 12): no animation, no loop
    for _ in 0..3 {
        h.step();
    }
    // the causes with the window open are those of the bare editor at rest — the window adds none
    let causes = |h: &egui_kittest::Harness<'static, crate::app::KtApp>| -> Vec<(&'static str, u32)> {
        h.ctx.repaint_causes().iter().map(|c| (c.file, c.line)).collect()
    };
    let with_window = causes(&h);
    let mut bare = crate::layout_tests::harness_sized(1440.0, 860.0);
    for _ in 0..3 {
        bare.step();
    }
    let at_rest = causes(&bare);
    assert!(
        with_window.iter().all(|c| at_rest.contains(c)),
        "the welcome window adds a repaint at rest: {with_window:?} against {at_rest:?}"
    );

    // ---- the 9:16 tile: an unnamed 1080×1920 30 fps project ----
    h.get_by_label_contains("9:16").click();
    h.step();
    h.step();
    let st = &h.state().model.project().settings;
    assert_eq!((st.width, st.height, st.fps), (1080, 1920, 30), "the 9:16 tile made another frame");
    assert!(h.state().project_path.is_none(), "a template makes an UNNAMED project");
    assert!(!h.state().start.welcome.open, "the window closes on a template");
    assert_eq!(h.state().start.store.start.last_template.as_deref(), Some("v916"));

    // ---- Help → Welcome window… → the first recent card ----
    h.get_by_label(tr(k::help::TITLE)).click();
    h.step();
    h.step();
    h.get_by_label(tr(k::help::WELCOME)).click();
    h.step();
    h.step();
    assert!(h.state().start.welcome.open, "Help → Welcome window… did not reopen the window");
    for _ in 0..4 {
        h.step();
    }
    h.get_by_role_and_label(egui::accesskit::Role::Button, "newest edit").click();
    h.step();
    h.step();
    assert_eq!(
        h.state().project_path.as_deref().map(crate::user_store::project_key),
        Some(crate::user_store::project_key(&newest)),
        "the recent card did not open its project"
    );
    assert!(!h.state().start.welcome.open);

    // ---- File › Preferences… → uncheck "Open the welcome window at start" → the next start ----
    open_preferences(&mut h);
    h.get_by_label(tr(k::prefs::WELCOME_AT_START)).click();
    h.step();
    h.step();
    assert!(!h.state().start.store.start.show_at_start, "the switch did not turn off");
    let mut next = crate::user_store::StartStore::at(Some(store_dir.clone()));
    let plan = crate::welcome::plan_start(&mut next, None, None, false, |_| false);
    assert_eq!(plan.window, None, "with the switch off no window opens");
    assert_eq!(
        plan.open.as_deref().map(crate::user_store::project_key),
        Some(crate::user_store::project_key(&newest)),
        "with the switch off the last project opens as before"
    );
    let _ = std::fs::remove_dir_all(&store_dir);
    let _ = std::fs::remove_dir_all(&projects);
}

/// Test 988 (welcome-window-and-tour, ui-reach): a lesson step closes on the project's state and
/// "Show" reaches the target; progress survives a restart; "Start over" clears it.
///
/// - **PATH** start Kinetren for the first time → the welcome window, "Start the tour" focused →
///   click it → the demo project opens and a panel on the right reads "Lesson 1 of 5 · The first
///   edit" with step 1 "Add a title" and a "Show" button → click "Show" → the Edit menu opens and
///   "Create a generator…" carries an accent outline → Create a generator… → Titles and countdown
///   → Text → a title event appears and step 1 turns into a check mark, step 2 "Cut the event at
///   the marker" appears → put the playhead on the marker and press S → the event is in two pieces
///   and step 2 is checked → close the panel and quit → start again → the welcome window's
///   primary tile reads "Continue the tour — lesson 1, step 3"
#[test]
fn t988_a_lesson_step_closes_on_the_project_state() {
    use crate::i18n::{k, tr};
    use egui_kittest::kittest::Queryable;
    let store_dir = welcome_store("t988");
    let mut h = crate::layout_tests::harness_sized(1440.0, 860.0);
    let mut store = crate::user_store::StartStore::at(Some(store_dir.clone()));
    let plan = crate::welcome::plan_start(&mut store, None, None, false, |_| false);
    assert_eq!(plan.window, Some(crate::welcome::Tile::Tour), "the first start: the tour is primary");
    h.state_mut().start.store = store;
    let ctx = h.ctx.clone();
    h.state_mut().open_welcome(&ctx, plan.window.clone(), false);
    for _ in 0..4 {
        h.step();
    }
    h.get_by_label_contains(tr(k::welcome::TOUR)).click();
    h.step();
    h.step();
    // the demo copy in the data directory: generators only, nothing missing
    let path = h.state().project_path.clone().unwrap_or_else(|| {
        let n: Vec<String> = h.state().notices.iter().map(|n| format!("{n:?}")).collect();
        panic!("the lesson project is named; notices: {n:?}; welcome open {}; ask {:?}; dirty {} {}; pending {:?}", h.state().start.welcome.open, h.state().ask, h.state().dirty_content, h.state().dirty_ui, h.state().start.pending)
    });
    assert!(path.starts_with(store_dir.join("lessons")), "the copy lives in the store: {path:?}");
    assert!(crate::lessons::is_sandbox(&path));
    assert!(h.state().placeholder_media.is_empty(), "a lesson copy has a missing source");
    assert!(
        h.state().start.store.recent.is_empty(),
        "a lesson sandbox is not the person's project — it must not be in Recent"
    );
    let head = crate::tf!(k::lessons::HEAD, 1, crate::lessons::LESSONS.len(), tr(k::lessons::L1));
    assert!(h.query_all_by_label_contains(&head).count() > 0, "no lessons panel “{head}”");
    assert!(h.query_all_by_label_contains(&lesson_line(k::lessons::L1_S1)).count() > 0, "step 1 is not shown");

    // "Show": the Edit menu opens by code, the item is outlined (by the menu itself)
    h.get_by_label(tr(k::lessons::SHOW)).click();
    h.step();
    h.step();
    let gen_item = tr(k::bin::menu::NEW_GENERATOR);
    assert!(h.query_all_by_label_contains(gen_item).count() > 1, "Show did not open the Edit menu");
    assert!(h.state().lesson_marks_menu(k::bin::menu::NEW_GENERATOR), "the item is not the outlined target");
    // the person's own gesture: Create a generator… (one item, kkt-26.11.20 A1) → its window, the
    // Kind field outlined → Text
    {
        use egui_kittest::kittest::NodeT;
        h.query_all_by_label_contains(gen_item)
            .find(|n| n.accesskit_node().label().is_some_and(|l| l.starts_with(gen_item)))
            .expect("the Edit menu item")
            .click();
    }
    for _ in 0..4 {
        h.step();
    }
    assert!(!h.state().start.store.tour.is_done(1, 1), "a solid colour closed the title step");
    assert!(crate::widgets::lesson_mark::seen("genw.kind").is_some(), "the window's Kind field is not outlined");
    crate::widgets::field_probe::forget("genw.kind.text");
    for name in ["genw.kind.pick", "genw.kind.text"] {
        let at = crate::widgets::field_probe::rect_of(name).unwrap_or_else(|| panic!("no {name}")).center();
        h.hover_at(at);
        h.step();
        for pressed in [true, false] {
            h.event(egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE });
            h.step();
        }
        for _ in 0..3 {
            h.step();
        }
    }
    assert!(h.state().start.store.tour.is_done(1, 1), "the title step did not close by itself");
    assert!(h.query_all_by_label_contains(&lesson_line(k::lessons::L1_S2)).count() > 0, "step 2 is not shown");

    // step 2: the playhead on the marker, S
    let at = h
        .state()
        .model
        .project()
        .markers
        .iter()
        .find(|m| m.name == crate::lessons::CUT_MARKER)
        .map(|m| m.t)
        .expect("the lesson marker");
    h.state_mut().selected.clear();
    h.state().player.seek(at);
    h.step();
    // the generator window the title opened is closed first: its text field holds the keys
    h.state_mut().fx_editors.clear();
    h.step();
    h.step();
    h.key_press(egui::Key::S);
    h.step();
    h.step();
    assert!(h.state().start.store.tour.is_done(1, 2), "the cut at the marker did not close step 2");

    // close the panel; restart: the welcome window continues lesson 1 at step 3
    h.state_mut().start.lessons.open = false;
    h.step();
    let mut next = crate::user_store::StartStore::at(Some(store_dir.clone()));
    let plan = crate::welcome::plan_start(&mut next, None, None, false, |_| false);
    assert_eq!(
        plan.window,
        Some(crate::welcome::Tile::ContinueTour { lesson: 1, step: 3 }),
        "the restart does not continue the tour"
    );
    assert_eq!(next.tour.finished_steps(), 2, "the progress did not survive the restart");

    // "Start over": the progress goes, a new copy is made
    let before = std::fs::metadata(&path).unwrap().modified().unwrap();
    h.state_mut().start.store = next;
    h.state_mut().start_go(crate::welcome::StartGo::Lesson { lesson: 1, fresh: true });
    h.step();
    // the lesson copy was edited: "Start over" asks like any other open; the edits are not kept
    assert!(h.state().ask.is_some(), "Start over over an edited lesson must ask first");
    h.state_mut().answer_ask(crate::app::Answer::No);
    h.step();
    assert_eq!(h.state().start.store.tour.finished_steps(), 0, "Start over kept the progress");
    let copy = h.state().model.project();
    assert!(
        !crate::lessons::done(&crate::lessons::Predicate::HasGenerator("text"), copy, &Default::default()),
        "Start over did not make a new copy (the title is still there)"
    );
    let _ = before;
    let _ = std::fs::remove_dir_all(&store_dir);
}

/// A lesson line as the panel shows it: the plain text of its runs (markup gone).
fn lesson_line(key: crate::i18n::Key) -> String {
    crate::guide::plain(&crate::guide::inlines(crate::i18n::tr(key)).expect("a lesson line parses"))
}

/// Test 988, second scenario (`no_teaching_layer_over_the_ui`): every lesson target exists in the
/// registry, the observed windows or the menu catalog, every paragraph fits the catalog budget,
/// and the layers above `Order::Middle` are a CLOSED named list — none belongs to a lesson.
///
/// - **PATH** there is no gesture: the guard runs with the program's own lessons; a person opening
///   any lesson never sees a callout, a dimmed screen or a frame drawn over the editor
#[test]
fn no_teaching_layer_over_the_ui() {
    use crate::lessons::{CONTROLS, LESSONS, OBSERVED_WINDOWS, Target};
    crate::plugins::install();
    // (1) every step has a target, and every target exists (tour-lessons-fixes: a step that
    // points nowhere teaches nothing, kkt-26.11.01 item 4)
    for (li, l) in LESSONS.iter().enumerate() {
        assert!(!crate::i18n::tr(l.title).is_empty());
        for (si, st) in l.steps.iter().enumerate() {
            let at = format!("lesson {} step {}", li + 1, si + 1);
            assert!(!st.targets.is_empty(), "{at}: the step points nowhere");
            for t in st.targets {
                match *t {
                    Target::Menu(path) => {
                        assert!(path.len() >= 2, "{at}: a menu path names its root and its item");
                        for key in path {
                            assert!(!crate::i18n::tr(*key).is_empty(), "{at}: an empty menu key");
                        }
                    }
                    Target::Control(name) => assert!(CONTROLS.contains(&name), "{at}: “{name}” is not in CONTROLS"),
                    Target::Clip(id) | Target::ClipMenu { clip: id, .. } => assert!(
                        crate::lessons::lesson_project().clips.iter().any(|c| c.id.0 == id),
                        "{at}: event {id} is not in the lesson copy"
                    ),
                    Target::Marker(name) => assert!(
                        crate::lessons::lesson_project().markers.iter().any(|m| m.name == name),
                        "{at}: marker “{name}” is not in the lesson copy"
                    ),
                    Target::Morpher => assert!(!crate::lessons::lesson_project().morphers.is_empty()),
                    Target::Ruler | Target::Transition => {}
                }
            }
            if let crate::lessons::Predicate::WindowOpen(id) = st.done {
                assert!(OBSERVED_WINDOWS.contains(&id), "{at}: “{id}” is not observed — the step could never close");
                assert!(WINDOWS.iter().any(|(w, _)| *w == id), "{at}: “{id}” is not in WINDOWS");
            }
            for lang in crate::i18n::Lang::ALL {
                crate::i18n::set_lang(lang);
                for key in st.text {
                    let t = crate::i18n::tr(*key);
                    assert!(!t.is_empty() && t.chars().count() <= 160, "{at}: {lang:?} line over the budget");
                }
                assert!(crate::lessons::step_blocks(st).is_ok(), "{at}: {lang:?} text outside the Guide subset");
            }
        }
    }
    crate::i18n::set_lang(crate::i18n::Lang::Ru);

    // (2) the closed list of layers above the window layer, by the sources
    const LAYERS: &[&str] = &[
        // a LIVE status line: the answer to the pointer or an action, which may be in the window
        // covering the strip; the resting line is under the windows (window-chrome D1)
        "status-hint",
        // the speed read-out beside the pointer while the playback speed is dragged
        "speed-drag-overlay",
        // the inline fields typed in place, one at a time
        "bin-group-name",
        "marker-name-edit",
        // the marker's note typed at its flag (marker-notes), the same inline field as its name
        "marker-note-edit",
        // a hovered marker's note read whole under its flag (H18): it stands only while the flag is hovered, and takes no input
        "marker-note-read",
        // the armed colour eyedropper (chroma-key-eyedropper): one transparent layer takes the pick's
        // click so it acts on nothing under it; it exists only between the pipette and the click
        "eyedropper",
        "lane-name-edit",
        "area-name-edit",
    ];
    let mut seen: Vec<String> = Vec::new();
    for (file, src) in production_corpus() {
        if file.contains("kt-model/") {
            continue;
        }
        let lines: Vec<&str> = src.lines().collect();
        for (n, line) in lines.iter().enumerate() {
            let t = line.trim();
            if t.starts_with("//") {
                continue;
            }
            if !(t.contains("Order::Foreground") || t.contains("Order::Tooltip") || t.contains("Order::Debug")) {
                continue;
            }
            // comparing a layer's order (a hit test: "is the pointer over a window?", the
            // update-check title word) creates no layer
            if ["< egui::Order::", "<= egui::Order::", "> egui::Order::", ">= egui::Order::"].iter().any(|c| t.contains(c)) {
                continue;
            }
            let near = lines[n.saturating_sub(3)..(n + 3).min(lines.len())].join("\n");
            let name = near
                .split("Id::new(\"")
                .nth(1)
                .and_then(|r| r.split('"').next())
                .unwrap_or("")
                .to_string();
            assert!(
                LAYERS.contains(&name.as_str()),
                "{file}:{}: a layer above the windows that is not in the closed list (“{name}”). A lesson \
                 is a panel, not a layer; a new overlay must be named here with its reason",
                n + 1
            );
            seen.push(name);
        }
    }
    assert!(seen.len() >= 6, "the layer scan found too little — it is broken: {seen:?}");
    for name in LAYERS {
        assert!(seen.iter().any(|s| s == name), "“{name}” is in the list and in no source: a row that allows nothing");
    }

    // (3) at run time, with the lessons panel open on every step of every lesson
    let mut h = crate::layout_tests::harness_sized(1440.0, 860.0);
    for (li, l) in LESSONS.iter().enumerate() {
        for si in 0..l.steps.len() {
            {
                let app = h.state_mut();
                app.start.store.reset_tour();
                for s in 0..si {
                    app.start.store.finish_step(li as u32 + 1, s as u32 + 1);
                }
                app.start.lessons.open = true;
                app.start.lessons.lesson = li as u32 + 1;
            }
            h.step();
            h.step();
            let above: Vec<egui::LayerId> = h.ctx.memory(|m| m.layer_ids().filter(|l| l.order > egui::Order::Middle).collect());
            for layer in above {
                assert!(
                    LAYERS.iter().any(|n| layer.id == egui::Id::new(*n)),
                    "lesson {} step {}: a layer {layer:?} above the windows is not in the closed list",
                    li + 1,
                    si + 1
                );
            }
        }
    }
}

/// Test 989 (welcome-window-and-tour, ui-reach): Help → Guide… finds "where" and opens the page;
/// every index entry resolves; every guide file passes the subset; the page list equals
/// `docs/guide/`.
///
/// - **PATH** open Help → Guide… → a window with a search field on top, "I want to…" entries on
///   the left and the pages list below them → type "loop" → the entry "Play a part in a loop →
///   drag on the ruler, then L" remains, with "Markers and the region" among the headings → click the
///   first → the right side shows the timeline page at "Markers and the region" → clear the search
///   → click "Keyboard and mouse" → the key table of the guide
#[test]
fn t989_the_guide_finds_where_and_opens_the_page() {
    use crate::i18n::{Lang, k, set_lang, tr};
    use egui_kittest::kittest::Queryable;
    // the compiled list equals the directory
    let dir = workspace_root().join("../docs/guide");
    let mut on_disk: Vec<String> = std::fs::read_dir(&dir)
        .expect("docs/guide")
        .filter_map(|e| e.ok().map(|e| e.file_name().to_string_lossy().into_owned()))
        .filter(|n| n.ends_with(".md"))
        .collect();
    on_disk.sort();
    let mut compiled: Vec<String> = crate::guide::PAGES.iter().map(|(f, _)| f.to_string()).collect();
    compiled.sort();
    assert_eq!(compiled, on_disk, "guide.rs PAGES must list exactly the files of docs/guide/");
    // every file passes the subset; a copy with an HTML block fails, naming file and line
    for (file, text) in crate::guide::PAGES {
        crate::guide::parse(file, text).unwrap_or_else(|e| panic!("{e}"));
    }
    let bad = format!("{}\n<div>raw</div>\n", crate::guide::PAGES[0].1);
    let err = crate::guide::parse("getting-started.md", &bad).expect_err("an HTML block must fail");
    let line = bad.lines().position(|l| l.starts_with("<div>")).unwrap() + 1;
    assert!(err.starts_with(&format!("getting-started.md:{line}:")), "the error names file and line: {err}");
    // every index entry resolves to a heading, in every language
    for lang in Lang::ALL {
        set_lang(lang);
        for e in crate::guide::index() {
            let page = crate::guide::pages().iter().find(|p| p.file == e.file).expect("index page");
            assert!(
                page.blocks.iter().any(|b| matches!(b, crate::guide::Block::Heading { slug, .. } if slug == e.anchor)),
                "index entry “{}” points to {}#{} — no such heading",
                e.want,
                e.file,
                e.anchor
            );
            assert!(!e.want.is_empty() && !e.how.is_empty());
        }
    }
    set_lang(Lang::En);
    // the window
    let mut h = crate::layout_tests::harness_sized(1440.0, 860.0);
    set_lang(Lang::En);
    h.step();
    h.get_by_label(tr(k::help::TITLE)).click();
    h.step();
    h.step();
    h.get_by_label(tr(k::help::GUIDE)).click();
    h.step();
    h.step();
    assert!(h.state().start.guide.open, "Help → Guide… did not open the Guide");
    h.state_mut().start.guide.query = "loop".into();
    h.step();
    h.step();
    let want = tr(k::guide::index::LOOP);
    let how = tr(k::guide::index::LOOP_HOW);
    assert_eq!(want, "Play a part in a loop");
    assert_eq!(how, "drag on the ruler, then L");
    assert!(h.query_all_by_label_contains(how).count() > 0, "the index does not show the loop entry");
    assert!(h.query_all_by_label_contains("Markers and the region").count() > 0, "the heading is not found");
    let (entries, heads) = crate::guide::search("loop");
    assert_eq!(entries.len(), 1, "one index entry for “loop”");
    assert!(!heads.is_empty());
    h.get_by_label_contains(how).click();
    h.step();
    h.step();
    let g = &h.state().start.guide;
    let page = &crate::guide::pages()[g.page];
    assert_eq!(page.file, "timeline.md", "the entry opened another page");
    h.state_mut().start.guide.query.clear();
    h.step();
    // the person turns the wheel over the left column to reach the page list
    let over = h.get_by_label(tr(k::guide::WANT)).rect().center() + egui::vec2(0.0, 60.0);
    h.hover_at(over);
    for _ in 0..6 {
        h.event(egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: egui::vec2(0.0, -120.0),
            modifiers: egui::Modifiers::NONE,
            phase: egui::TouchPhase::Move,
        });
        h.step();
    }
    h.step();
    let win = h.ctx.memory(|m| m.area_rect(egui::Id::new("kt_guide"))).expect("the Guide window");
    assert!(
        win.contains_rect(h.get_by_label("Keyboard and mouse").rect()),
        "the page list runs past the Guide window's bottom edge"
    );
    h.get_by_label("Keyboard and mouse").click();
    h.step();
    h.step();
    let g = &h.state().start.guide;
    assert_eq!(crate::guide::pages()[g.page].file, "shortcuts.md");
    assert!(h.query_all_by_label_contains("play / pause").count() > 0, "the key table is not shown");
    set_lang(Lang::Ru);
}

/// Test 984b (welcome-window-and-tour, found by the live `nestdead`): the project name, the root
/// crumb, answers a click where it is DRAWN — past the left column's edge too. The fourth menu
/// (Help) pushed the title right; `ui.interact` clipped its click area to the column, and the
/// only way "straight to the root" died while the harness stayed green.
///
/// - **PATH** enter a reel → the header reads "<project> › Reel", the project name running past
///   the left column over the preview → click the part of the name past the column's edge → the
///   editor is back at the project's root
#[test]
fn t984b_the_root_crumb_answers_past_the_column_edge() {
    use egui_kittest::kittest::Queryable;
    let (mut h, s) = crate::layout_tests::harness_news_template();
    let help = crate::i18n::tr(crate::i18n::k::help::TITLE);
    h.state_mut().enter_nest(s.a);
    h.step();
    h.step();
    assert_eq!(h.state().nest_path.len(), 1, "did not get inside the reel");
    let help_rect = h.get_by_label(help).rect();
    let column = egui::containers::panel::PanelState::load(&h.ctx, egui::Id::new("left_col"))
        .expect("the left column")
        .outer_rect;
    // the title starts 10 points after the last menu; aim at a point of it past the column edge
    let title_left = help_rect.right() + 10.0;
    let x = (column.right() + 6.0).max(title_left + 4.0);
    let pos = egui::pos2(x, help_rect.center().y);
    assert!(pos.x > column.right(), "the probe point must lie past the column edge");
    h.event(egui::Event::PointerMoved(pos));
    h.step();
    for pressed in [true, false] {
        h.event(egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        });
    }
    h.step();
    h.step();
    assert!(
        h.state().nest_path.is_empty(),
        "a click on the project name past the column edge ({pos:?}, column ends at {}) did not lead \
         to the root",
        column.right()
    );
}

/// Test 875 (update-check, distribution): a newer release reaches the bell ONCE and the title
/// keeps a short word after the version — no window, no question. A rebuilt `KtApp` (File →
/// New/Open) keeps the word without a second notice; a second start the same day reads the
/// stored answer, sends nothing and says nothing.
#[test]
fn t875_newer_release_in_the_bell_and_the_title_never_a_window() {
    use crate::app::{KtApp, Severity};
    use crate::i18n::{k, tr};
    use crate::update_check::testing::{Canned, release_json, temp_dir, wait};
    use crate::update_check::{API_URL, Checker, Consent, notice_text, utc_day};
    use std::sync::Arc;

    let own = "kt26.10.20-aaaaaaaa";
    let new = "kt26.11.01-bbbbbbbb";
    let on = Consent { choice: true, block: None, url: API_URL.into(), ignore_day: false };
    let dir = temp_dir("t875");
    let body = release_json("26.11.01", false, false, &["kinetren-26.11.01-bbbbbbbb-linux-x86_64.tar.gz"]);
    let fetch = Canned::ok(&body);
    let u = Arc::new(Checker::new(on.clone(), own, dir.clone(), Box::new(fetch.clone())));

    // the same frames without a checker: what is open there is the baseline of "no window"
    let mut base = crate::layout_tests::harness();
    let mut h = crate::layout_tests::harness();
    h.state_mut().update = Some(u.clone());
    h.step();
    wait(&u, |u| u.is_outdated());
    for _ in 0..3 {
        h.step();
    }
    for _ in 0..4 {
        base.step();
    }
    assert_eq!(fetch.calls(), 1, "one request per start");
    let notice = notice_text(new, own);
    let said = |h: &egui_kittest::Harness<'_, KtApp>| {
        h.state().notices.iter().filter(|n| n.text == notice && n.severity == Severity::Info).count()
    };
    assert_eq!(said(&h), 1, "exactly one info notice: {:?}", h.state().notices);
    let (new_day, own_day) = (crate::update_check::day_form(new), crate::update_check::day_form(own));
    assert!(notice.contains(new_day) && notice.contains(own_day), "{notice}");
    assert!(notice.contains(crate::update_check::RELEASES_PAGE), "{notice}");
    assert!(h.state().notices_unread >= 1, "the bell counts it");
    let word = tr(k::update::OUTDATED);
    assert!(h.state().last_title.ends_with(&format!(" {word}")), "title: {}", h.state().last_title);
    assert!(h.state().ask.is_none() && !h.state().notices_open, "no question, no notices window");
    let windows = |h: &egui_kittest::Harness<'_, KtApp>| {
        let mut v: Vec<egui::LayerId> = h.ctx.memory(|m| {
            m.layer_ids().filter(|l| l.order == egui::Order::Middle || l.order == egui::Order::Foreground).collect()
        });
        v.sort_by_key(|l| format!("{l:?}"));
        v
    };
    let extra: Vec<_> = windows(&h).into_iter().filter(|l| !windows(&base).contains(l)).collect();
    assert!(
        extra.iter().all(|l| l.order == egui::Order::Foreground),
        "a window opened for the update: {extra:?}"
    );

    // the word is painted after the version in the title row, and hovering it says which
    // release is out and where — in the status line
    let word_rect = painted_texts(&h)
        .into_iter()
        .find(|t| t.src == word)
        .map(|t| t.rect)
        .expect("the word is painted in the title row");
    let version_rect = painted_texts(&h)
        .into_iter()
        .find(|t| t.src.ends_with(kt_version::display()))
        .map(|t| t.rect)
        .expect("the title with the version is painted");
    assert!(word_rect.left() >= version_rect.right() && (word_rect.center().y - version_rect.center().y).abs() < 2.0);
    h.hover_at(word_rect.center());
    h.step();
    h.step();
    let (line, _) = h.state().status_line_shown.clone();
    assert!(line.contains(new_day) && line.contains(crate::update_check::RELEASES_PAGE), "status: {line}");

    // File → New/Open: every constructor takes the process checker (global), so the word
    // stays and the notice is not said again
    let src = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/src/app.rs")).unwrap();
    let ctors = src.matches("            preview_detached: std::env::var_os(\"KT_DETACH_PREVIEW\").is_some(),\n").count();
    assert_eq!(src.matches("            update: crate::update_check::global(),\n").count(), ctors);
    *h.state_mut() = KtApp::new_empty(None);
    h.state_mut().update = Some(u.clone());
    for _ in 0..3 {
        h.step();
    }
    assert!(h.state().last_title.ends_with(word), "rebuilt app lost the word: {}", h.state().last_title);
    assert_eq!(said(&h), 0, "a rebuilt app says nothing again");
    assert_eq!(fetch.calls(), 1);

    // the second start of the same day: the stored answer, no request, no notice
    assert_eq!(
        crate::update_check::due_in(&dir, &utc_day(std::time::SystemTime::now())),
        crate::update_check::Due::No(Some(new.into()))
    );
    let fetch2 = Canned::ok(&body);
    let u2 = Arc::new(Checker::new(on, own, dir.clone(), Box::new(fetch2.clone())));
    let mut h = crate::layout_tests::harness();
    h.state_mut().update = Some(u2.clone());
    for _ in 0..3 {
        h.step();
    }
    assert_eq!(fetch2.calls(), 0, "checked today already: no request");
    assert!(h.state().last_title.ends_with(word), "title: {}", h.state().last_title);
    assert_eq!(said(&h), 0, "the bell is not told again the same day");
    let _ = std::fs::remove_dir_all(&dir);
}

/// Test 878 (update-check, distribution): the switch sits in File › Preferences… right after the
/// telemetry one, says what is asked and that nothing is downloaded; unchecking it takes the word
/// out of the title and is remembered — the next start does not ask. (It walked View until
/// welcome-window-and-settings moved the program's preferences out of View, kkt-26.11.01 item 13.)
#[test]
fn t878_update_switch_in_preferences_next_to_telemetry() {
    use crate::i18n::{k, tr};
    use crate::telemetry::testing::Recording;
    use crate::telemetry::{EnvView, Telemetry, new_uuid, resolve_consent};
    use crate::update_check::testing::{Canned, temp_dir};
    use crate::update_check::{API_URL, Checker, Consent, record_in, utc_day};
    use egui_kittest::kittest::Queryable;
    use std::sync::Arc;

    let own = "kt26.10.20-aaaaaaaa";
    let dir = temp_dir("t878");
    let today = utc_day(std::time::SystemTime::now());
    record_in(&dir, &today, Some("kt26.11.01-bbbbbbbb")).unwrap();
    let on = Consent { choice: true, block: None, url: API_URL.into(), ignore_day: false };
    let u = Arc::new(Checker::new(on, own, dir.clone(), Box::new(Canned::ok("{}"))));
    let t = Arc::new(
        Telemetry::new(
            resolve_consent(Some("phc_test"), &EnvView::default(), Some("on")),
            new_uuid(),
            Box::new(Recording::default()),
        )
        .with_key("phc_test"),
    );
    let mut h = crate::layout_tests::harness();
    h.state_mut().update = Some(u.clone());
    h.state_mut().telemetry = Some(t);
    for _ in 0..3 {
        h.step();
    }
    let word = tr(k::update::OUTDATED);
    assert!(h.state().last_title.ends_with(word), "the stored answer marks the title: {}", h.state().last_title);

    open_preferences(&mut h);
    let tel = h.query_by_label(tr(k::telemetry::CHECKBOX)).map(|n| n.rect());
    let upd = h.query_by_label(tr(k::update::CHECKBOX)).map(|n| n.rect());
    let (Some(tel), Some(upd)) = (tel, upd) else { panic!("both switches in File › Preferences…") };
    assert!(
        (upd.left() - tel.left()).abs() < 2.0 && upd.top() >= tel.bottom() - 1.0 && upd.top() - tel.bottom() < 12.0,
        "the update switch is right under the telemetry one: {tel:?} / {upd:?}"
    );
    let cb = h.get_by_label(tr(k::update::CHECKBOX)).rect();
    h.hover_at(cb.center());
    h.step();
    h.step();
    let (line, _) = h.state().status_line_shown.clone();
    assert!(line.contains("GitHub") && line.contains(tr(k::update::CHECKBOX_HINT)), "hint: {line}");

    h.get_by_label(tr(k::update::CHECKBOX)).click();
    h.step();
    h.step();
    assert!(!u.consent().on(), "unchecking switches it off");
    assert_eq!(u.stored_value(), Some("off"), "the choice is remembered");
    assert!(!h.state().last_title.contains(word), "the word left the title: {}", h.state().last_title);
    assert!(painted_texts(&h).iter().all(|t| t.src != word), "the word is not painted any more");

    // the restart with the stored choice: no thread, no word, even with today's answer on disk
    let c = crate::update_check::resolve_consent(false, &crate::update_check::EnvView::default(), u.stored_value());
    let fetch = Canned::ok("{}");
    let u2 = Arc::new(Checker::new(c, own, dir.clone(), Box::new(fetch.clone())));
    let mut h = crate::layout_tests::harness();
    h.state_mut().update = Some(u2.clone());
    for _ in 0..3 {
        h.step();
    }
    assert!(!u2.thread_spawned() && fetch.calls() == 0);
    assert!(!h.state().last_title.contains(word), "title: {}", h.state().last_title);
    let _ = std::fs::remove_dir_all(&dir);
}

/// Test 884 (telemetry-identify-activity): the real UI paths move the counters. The person
/// does ordinary work; the counts come from the one door (`telemetry::signal`) in the apply
/// wrappers, undo, save and the frame — nothing at the features themselves.
#[test]
fn t884_real_ui_paths_move_the_counters() {
    use crate::i18n::{k, tr};
    use crate::telemetry::testing::{FakeClock, Recording};
    use crate::telemetry::{EnvView, Telemetry, new_uuid, resolve_consent};
    use egui_kittest::kittest::Queryable;
    use std::sync::Arc;
    use std::time::Duration;

    crate::i18n::set_lang(crate::i18n::Lang::En);
    let clock = FakeClock::default();
    let consent = resolve_consent(Some("phc_test"), &EnvView::default(), Some("on"));
    let t = Arc::new(
        Telemetry::new(consent, new_uuid(), Box::new(Recording::default()))
            .with_key("phc_test")
            .with_clock(clock.clone()),
    );
    let _bound = crate::telemetry::testing::bind(t.clone());
    let mut h = crate::layout_tests::harness();
    h.state_mut().telemetry = Some(t.clone());
    h.step();

    // a video and an audio file dropped onto the window: each lands on the timeline
    #[derive(Debug)]
    struct Dropped(std::path::PathBuf);
    impl egui::DroppedFile for Dropped {
        fn path(&self) -> &std::path::Path {
            &self.0
        }
        fn bytes(&self) -> Result<Vec<u8>, String> {
            std::fs::read(&self.0).map_err(|e| e.to_string())
        }
    }
    for f in ["testsrc_h264.mp4", "sine48k_stereo.flac"] {
        let path = std::path::PathBuf::from(crate::util::tests::fixture(f));
        h.input_mut().dropped_files.push(Arc::new(Dropped(path)));
        h.step();
        h.step();
    }
    let video = h.state().model.project().clips.iter().find(|c| c.kind == kt_model::ClipKind::Video);
    let video = video.map(|c| c.id).expect("the dropped video is on the timeline");

    // Blur in the event's FX window: + effect, type, click the name
    h.state_mut().open_fx_editor(video);
    h.step();
    h.step();
    h.get_by_label(tr(k::fxreg::ADD)).click();
    h.step();
    h.step();
    h.event(egui::Event::Text("blur".into()));
    h.step();
    h.step();
    h.get_by_label("Blur").click();
    h.step();
    h.step();
    let fx = &h.state().model.clip(video).unwrap().fx;
    assert!(fx.iter().any(|f| matches!(f, kt_model::FxInstance::Plugin(q) if q.id == "blur")), "{fx:?}");
    h.key_press(egui::Key::Escape);
    h.step();
    h.key_press(egui::Key::Escape);
    h.step();

    // Space, two seconds, Space
    h.key_press(egui::Key::Space);
    h.step();
    h.step();
    assert!(h.state().player.transport.is_playing(), "Space starts playback");
    clock.advance(Duration::from_secs(2));
    h.step();
    h.key_press(egui::Key::Space);
    h.step();
    h.step();
    assert!(!h.state().player.transport.is_playing());

    // Ctrl+Z, then Ctrl+S into a project file of our own (Linux: Ctrl is also Command)
    let ctrl = egui::Modifiers { ctrl: true, command: true, ..Default::default() };
    h.key_press_modifiers(ctrl, egui::Key::Z);
    h.step();
    let dir = std::env::temp_dir().join(format!("kt-t884-{}", std::process::id()));
    let _ = std::fs::create_dir_all(&dir);
    h.state_mut().project_path = Some(dir.join("p.ktren"));
    h.key_press_modifiers(ctrl, egui::Key::S);
    h.step();
    h.step();
    assert!(dir.join("p.ktren").exists(), "Ctrl+S wrote the project");

    let s = t.snapshot();
    assert_eq!(s.media_imported.get("video"), Some(&1), "{s:?}");
    assert_eq!(s.media_imported.get("audio"), Some(&1), "{s:?}");
    assert!(s.clips_added >= 1, "{s:?}");
    assert_eq!(s.fx_added.get("Blur"), Some(&1), "{s:?}");
    assert_eq!(s.playback_starts, 1, "{s:?}");
    assert_eq!(s.playback_s, 2, "{s:?}");
    assert_eq!(s.undos, 1, "{s:?}");
    assert_eq!(s.saves, 1, "{s:?}");
    assert!(s.edits >= 3, "{s:?}");
    assert!(s.active_s > 0, "{s:?}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// Test 888 (telemetry-identify-activity): the harness app speaks valid PostHog — through the
/// real `HttpSink` to the local stand-in, which refuses what the ingestion would refuse.
#[test]
fn t888_harness_app_speaks_valid_posthog() {
    use crate::telemetry::testing::FakePostHog;
    use crate::telemetry::{EnvView, HttpSink, Telemetry, new_uuid, resolve_consent};
    use std::sync::Arc;

    let ph = FakePostHog::start();
    let consent = resolve_consent(Some("phc_test"), &EnvView::default(), Some("on"));
    let sink = Box::new(HttpSink::new(ph.url.clone()));
    let t = Arc::new(Telemetry::new(consent, new_uuid(), sink).with_key("phc_test"));
    // bound before the app is built: the new document is the session's first project
    let _bound = crate::telemetry::testing::bind(t.clone());
    let mut h = crate::layout_tests::harness();
    h.state_mut().telemetry = Some(t.clone());
    h.step();
    #[derive(Debug)]
    struct Dropped(std::path::PathBuf);
    impl egui::DroppedFile for Dropped {
        fn path(&self) -> &std::path::Path {
            &self.0
        }
        fn bytes(&self) -> Result<Vec<u8>, String> {
            std::fs::read(&self.0).map_err(|e| e.to_string())
        }
    }
    let video = std::path::PathBuf::from(crate::util::tests::fixture("testsrc_h264.mp4"));
    h.input_mut().dropped_files.push(Arc::new(Dropped(video)));
    h.step();
    h.step();
    h.key_press(egui::Key::Space);
    h.step();
    h.step();
    h.key_press(egui::Key::Space);
    h.step();
    eframe::App::on_exit(h.state_mut());
    ph.wait(3);

    assert!(ph.rejected().is_empty(), "the stand-in refused: {:?}", ph.rejected());
    let ev = ph.accepted();
    let names: Vec<&str> = ev.iter().map(|e| e["event"].as_str().unwrap_or("")).collect();
    let mut sorted = names.clone();
    sorted.sort();
    assert_eq!(
        sorted,
        ["app_closed", "app_first_frame", "app_started", "project_opened"]
    );
    let started = ev
        .iter()
        .find(|e| e["event"] == "app_started")
        .expect("the launch's start is among the events");
    assert!(started["properties"]["$set"].is_object());
    let first = ev
        .iter()
        .find(|e| e["event"] == "app_first_frame")
        .expect("the first frame's own event");
    assert!(first["properties"]["screen_scale"].is_number(), "{first}");
    assert_eq!(
        ev.iter()
            .find(|e| e["event"] == "project_opened")
            .unwrap()["properties"]["how"],
        "new"
    );
    let closed = &ev
        .iter()
        .find(|e| e["event"] == "app_closed")
        .expect("the close")["properties"];
    assert_eq!(closed["media_imported"]["video"], 1, "{closed}");
    assert_eq!(closed["playback_starts"], 1, "{closed}");
    let one = |k: &str, f: &dyn Fn(&serde_json::Value) -> serde_json::Value| {
        let v: Vec<_> = ev.iter().map(f).collect();
        assert!(v.windows(2).all(|w| w[0] == w[1]), "{k} differs: {v:?}");
    };
    one("distinct_id", &|e| e["distinct_id"].clone());
    one("$session_id", &|e| e["properties"]["$session_id"].clone());
}

// ---- tour-lessons-fixes (kkt-26.11.01 items 2–8): t1085–t1092 -------------------------------

use kt_time::Tick;
type AppHarness = egui_kittest::Harness<'static, crate::app::KtApp>;

/// A lesson copy opened through the program's own door, at step `step` (the earlier ones
/// recorded as done in the store), in the owner's 1920×1080: at 1440 the bottom toolbar row
/// overflows the right edge with or without the lessons (a follow-up, design "Risks").
fn lesson_at(name: &str, lesson: u32, step: u32) -> (AppHarness, PathBuf) {
    crate::plugins::install();
    let dir = welcome_store(name);
    let mut h = crate::layout_tests::harness_sized(1920.0, 1080.0);
    h.state_mut().start.store = crate::user_store::StartStore::at(Some(dir.clone()));
    h.state_mut().open_lesson(lesson, true);
    for s in 1..step {
        h.state_mut().start.store.finish_step(lesson, s);
    }
    for _ in 0..3 {
        h.step();
    }
    assert!(crate::lessons::is_sandbox(h.state().project_path.as_ref().expect("the lesson copy is open")));
    assert_eq!(crate::lessons::current_step(&h.state().start.store.tour, lesson), Some(step));
    (h, dir)
}

fn tl_geom(h: &AppHarness) -> crate::timeline::TlGeom {
    h.state().tl_geom.clone().expect("the timeline was drawn")
}

/// A person's drag: press, the threshold, the way, the release.
fn drag_between(h: &mut AppHarness, a: egui::Pos2, b: egui::Pos2) {
    h.hover_at(a);
    h.step();
    h.drag_at(a);
    h.step();
    h.hover_at(a + egui::vec2(if b.x < a.x { -8.0 } else { 8.0 }, 0.0));
    h.step();
    h.hover_at(egui::pos2((a.x + b.x) / 2.0, b.y));
    h.step();
    h.hover_at(b);
    h.step();
    h.drop_at(b);
    h.step();
    h.step();
}

fn clip_rect(h: &AppHarness, id: u64) -> egui::Rect {
    let g = tl_geom(h);
    let c = h.state().model.project().clips.iter().find(|c| c.id.0 == id).cloned().expect("the lesson event");
    let top = g.lane_top(c.kind, c.lane);
    egui::Rect::from_min_max(
        egui::pos2(g.tick_to_x(c.start.0), top),
        egui::pos2(g.tick_to_x((c.start + c.duration).0), top + g.lane_h_of(c.kind, c.lane)),
    )
}

fn add_blur(h: &mut AppHarness, id: u64) {
    let c = h.state().model.project().clips.iter().find(|c| c.id.0 == id).cloned().unwrap();
    let mut fx = c.fx.clone();
    fx.push(kt_model::FxInstance::blur(8));
    assert!(h.state_mut().apply(kt_model::Command::SetFx { id: c.id, fx }));
}

fn add_crossfade(h: &mut AppHarness) -> kt_model::TransitionId {
    let id = kt_model::TransitionId(77);
    let t = kt_model::TransitionEvent {
        id,
        a: Some(kt_model::ClipId(1)),
        b: Some(kt_model::ClipId(3)),
        in_offset: Tick(45_000),
        out_offset: Tick(45_000),
        kind: kt_model::TransitionKind::Crossfade,
        audio: Default::default(),
        auto: vec![],
        invert: false,
    };
    assert!(h.state_mut().apply(kt_model::Command::AddTransition(t)));
    id
}

fn add_morpher_fx(h: &mut AppHarness) {
    let mut m = h.state().model.project().morphers[0].clone();
    m.patch.video_fx.push(kt_model::FxInstance::blur(12));
    assert!(h.state_mut().apply(kt_model::Command::SetMorpher(m)));
}

fn playhead(h: &AppHarness) -> Tick {
    h.state().player.transport.playhead()
}

/// Test 1085 (tour-lessons-fixes, ui-reach): "Play a part in a loop" closes in the frame the
/// region and the loop are set, with the title's window still open.
///
/// - **PATH** lesson 1, step 4, the title's window still open → drag on the ruler from 0:20 to
///   0:30 → a region appears → press the loop button → it lights up and step 4 turns into a check
///   mark at once, the title window stays open
#[test]
fn t1085_the_loop_step_closes_while_a_window_stays_open() {
    use crate::i18n::{k, tr};
    use egui_kittest::kittest::Queryable;
    let (mut h, dir) = lesson_at("t1085", 1, 4);
    let first = h.state().model.project().clips.iter().find(|c| c.kind == kt_model::ClipKind::Video).unwrap().id;
    h.state_mut().open_fx_editor(first);
    h.step();
    h.step();
    assert!(!h.state().fx_editors.is_empty(), "the window the owner had open");
    let g = tl_geom(&h);
    let y = g.rect.top() + crate::timeline::RULER_H - 4.0;
    drag_between(&mut h, egui::pos2(g.tick_to_x(20 * 90_000), y), egui::pos2(g.tick_to_x(30 * 90_000), y));
    assert!(h.state().model.project().region.is_some(), "the ruler drag drew no region");
    assert!(!h.state().start.store.tour.is_done(1, 4), "a region alone is not the loop");
    // the person clicks the outlined loop button (its outline is the program's own record)
    let r = crate::widgets::lesson_mark::seen("tb.loop").expect("the loop button is outlined");
    h.hover_at(r.center());
    h.step();
    h.drag_at(r.center());
    h.step();
    h.drop_at(r.center());
    h.step();
    h.step();
    assert!(h.state().model.project().loop_enabled, "the loop button did not switch the loop on");
    assert!(
        h.state().start.store.tour.is_done(1, 4),
        "the loop step did not close while the window stayed open (kkt-26.11.01 item 2)"
    );
    assert!(!h.state().fx_editors.is_empty(), "the window was closed — the test proves nothing");
    // the re-check key is a plain value (invariant 12: no allocation per frame)
    assert!(!std::mem::needs_drop::<crate::lessons::Observed>());
    assert!(h.query_all_by_label_contains(&lesson_line(k::lessons::L1_S4_DONE)).count() > 0, "no result line");
    let _ = tr(k::lessons::L1);
    let _ = std::fs::remove_dir_all(&dir);
}

/// Test 1086 (tour-lessons-fixes, ui-reach): every step's text is lines with keycaps, the same
/// shape in five languages, the control's label in its keycap; the panel draws separate lines.
///
/// - **PATH** open lesson 2, step 2 → the panel reads "Add a blur in the effects window:" and
///   under it a list: "press [+ effect…]" and "pick **Blur**", the button name in a keycap
#[test]
fn t1086_lesson_text_has_lines_lists_and_keycaps() {
    use crate::guide::{Block, Inline};
    use crate::i18n::{Lang, k, set_lang, tr};
    use crate::lessons::{LESSONS, step_blocks};
    use egui_kittest::kittest::Queryable;
    crate::plugins::install();
    let shape = |b: &[Block]| -> Vec<(bool, usize)> {
        b.iter()
            .map(|b| {
                let runs: &[Inline] = match b {
                    Block::Para(r) => r,
                    Block::Item { text, .. } => text,
                    _ => panic!("a lesson line is a paragraph or an item: {b:?}"),
                };
                (matches!(b, Block::Item { .. }), runs.iter().filter(|r| matches!(r, Inline::Kbd(_))).count())
            })
            .collect()
    };
    for (li, l) in LESSONS.iter().enumerate() {
        for (si, st) in l.steps.iter().enumerate() {
            let at = format!("lesson {} step {}", li + 1, si + 1);
            set_lang(Lang::En);
            let en = step_blocks(st).unwrap_or_else(|e| panic!("{at}: {e}"));
            let en_shape = shape(&en);
            // the English text names keys and buttons: each is a keycap
            let plain = crate::guide::plain_blocks(&en);
            for word in [" press ", "Press ", " choose ", " pick "] {
                if plain.contains(word) && (word.contains("press") || st.args.iter().any(|a| matches!(a, crate::lessons::Arg::Label(_)))) {
                    assert!(en_shape.iter().any(|(_, n)| *n > 0), "{at}: “{word}” without a keycap: {plain}");
                }
            }
            for lang in Lang::ALL {
                set_lang(lang);
                let b = step_blocks(st).unwrap_or_else(|e| panic!("{at} {lang:?}: {e}"));
                assert_eq!(shape(&b), en_shape, "{at}: {lang:?} has another shape than English");
                // a control's label in its keycap is the control's own catalog text
                for a in st.args {
                    if let crate::lessons::Arg::Label(key) = a {
                        let want = tr(*key).trim_end_matches(':').trim_start_matches(':');
                        let found = b.iter().any(|b| match b {
                            Block::Para(r) | Block::Item { text: r, .. } => {
                                r.iter().any(|r| matches!(r, Inline::Kbd(t) if t.trim_matches(':') == want.trim_matches(':')))
                            }
                            _ => false,
                        });
                        assert!(found, "{at} {lang:?}: no keycap “{want}”: {b:?}");
                    }
                }
            }
        }
    }
    set_lang(Lang::En);
    let (mut h, dir) = lesson_at("t1086", 2, 2);
    h.step();
    assert!(h.query_all_by_label_contains(&lesson_line(k::lessons::L2_S2)).count() > 0, "the lead line is missing");
    // the list item as drawn in the harness language
    let st = &crate::lessons::LESSONS[1].steps[1];
    let item = match &step_blocks(st).unwrap()[1] {
        Block::Item { text, .. } => crate::guide::plain(text),
        b => panic!("the second line is a list item: {b:?}"),
    };
    assert!(h.query_all_by_label(&item).count() > 0, "the list item “{item}” is not its own line");
    assert!(
        h.query_all_by_label_contains(&format!("{}{}", lesson_line(k::lessons::L2_S2), item)).count() == 0,
        "the lines run together"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// What every step needs on screen for its target (the effects window for "+ effect…", …).
fn stage_step(h: &mut AppHarness, lesson: u32, step: u32) -> Vec<&'static str> {
    use crate::i18n::{k, tr};
    use egui_kittest::kittest::Queryable;
    match (lesson, step) {
        (1, 1) => {
            h.get_by_label(tr(k::lessons::SHOW)).click();
            h.step();
            h.step();
            vec!["menu"]
        }
        (1, 2) => vec!["marker"],
        (1, 3) | (2, 1) => vec!["clip"],
        (1, 4) => vec!["ruler", "tb.loop"],
        (2, 2) => {
            h.state_mut().open_fx_editor(kt_model::ClipId(1));
            vec!["fxreg.add", "clip"]
        }
        (2, 3) => {
            add_blur(h, 1);
            h.state_mut().open_fx_editor(kt_model::ClipId(1));
            vec!["fx.auto_add", "clip"]
        }
        (3, 1) => {
            h.step();
            let r = clip_rect(h, 3);
            right_click(h, egui::pos2(r.center().x, r.top() + r.height() * 0.7));
            vec!["menu"]
        }
        (3, 2) => {
            let id = add_crossfade(h);
            h.state_mut().open_transition_editor(id);
            vec!["transition", "tr.kind"]
        }
        (4, 1) => vec!["morpher"],
        (4, 2) => {
            let id = h.state().model.project().morphers[0].id;
            h.state_mut().open_morph_editor(id);
            vec!["fxreg.add", "morpher"]
        }
        (5, 1) => vec!["tb.render"],
        (5, 2) => {
            h.state_mut().start_render();
            vec!["render.start", "tb.render"]
        }
        _ => unreachable!(),
    }
}

/// Test 1087 (tour-lessons-fixes, ui-reach): every step of every lesson outlines where the
/// person acts, over the element it names.
///
/// - **PATH** open lesson 2 → the first video event on the timeline is outlined → double-click
///   it → the effects window opens, step 1 is checked and "+ effect…" in the window is outlined →
///   pick Blur → the step is checked and "+ curve" is outlined
#[test]
fn t1087_every_step_outlines_its_target() {
    use crate::lessons::LESSONS;
    for (li, l) in LESSONS.iter().enumerate() {
        for si in 0..l.steps.len() {
            let (lesson, step) = (li as u32 + 1, si as u32 + 1);
            let (mut h, dir) = lesson_at(&format!("t1087-{lesson}-{step}"), lesson, step);
            let tags = stage_step(&mut h, lesson, step);
            for _ in 0..4 {
                h.step();
            }
            let screen = h.ctx.content_rect();
            let g = tl_geom(&h);
            for tag in tags {
                let r = crate::widgets::lesson_mark::seen(tag)
                    .unwrap_or_else(|| panic!("lesson {lesson} step {step}: “{tag}” is not outlined"));
                assert!(r.is_positive() && screen.contains_rect(r), "lesson {lesson} step {step}: “{tag}” outline {r:?} off screen");
                match tag {
                    "clip" => {
                        let id = if lesson == 1 { 7 } else if lesson == 3 { 3 } else { 1 };
                        assert!(r.intersects(clip_rect(&h, id)), "lesson {lesson} step {step}: the outline misses event {id}");
                    }
                    "ruler" | "marker" => assert!(r.top() < g.rect.top() + crate::timeline::RULER_H + 1.0),
                    "transition" | "morpher" => assert!(g.rect.contains_rect(r)),
                    _ => {}
                }
            }
            let _ = std::fs::remove_dir_all(&dir);
        }
    }
}

/// Test 1088 (tour-lessons-fixes, ui-reach): "Show" on every step leaves the step open, opens no
/// window, and brings the target into view.
///
/// - **PATH** lesson 4 → the timeline scrolled to the end → press Show → the timeline scrolls to
///   the BATCH morpher block, outlined → double-click it → the morpher window opens and step 1 is
///   checked
#[test]
fn t1088_show_points_and_never_performs_the_step() {
    use crate::i18n::{k, tr};
    use crate::lessons::LESSONS;
    use egui_kittest::kittest::Queryable;
    for (li, l) in LESSONS.iter().enumerate() {
        for si in 0..l.steps.len() {
            let (lesson, step) = (li as u32 + 1, si as u32 + 1);
            let (mut h, dir) = lesson_at(&format!("t1088-{lesson}-{step}"), lesson, step);
            if (lesson, step) == (3, 2) {
                add_crossfade(&mut h);
            }
            // far away from every target
            h.state_mut().view_start = 400.0 * 90_000.0;
            for _ in 0..3 {
                h.step();
            }
            let tag = match (lesson, step) {
                (1, 1) | (5, 1) => "menu",
                (1, 2) => "marker",
                (1, 3) | (2, 1) | (2, 2) | (2, 3) | (3, 1) => "clip",
                (1, 4) => "ruler",
                (3, 2) => "transition",
                (4, 1) | (4, 2) => "morpher",
                (5, 2) => "tb.render",
                _ => unreachable!(),
            };
            if !matches!(tag, "ruler" | "tb.render") {
                assert!(crate::widgets::lesson_mark::seen(tag).is_none(), "lesson {lesson} step {step}: “{tag}” in view before Show");
            }
            let windows = (h.state().fx_editors.len(), h.state().morph_editors.len(), h.state().render_setup.open, h.state().transition_editors.len());
            h.get_by_label(tr(k::lessons::SHOW)).click();
            for _ in 0..4 {
                h.step();
            }
            let at = format!("lesson {lesson} step {step}");
            assert!(!h.state().start.store.tour.is_done(lesson, step), "{at}: Show performed the step");
            assert_eq!(
                (h.state().fx_editors.len(), h.state().morph_editors.len(), h.state().render_setup.open, h.state().transition_editors.len()),
                windows,
                "{at}: Show opened a window"
            );
            let r = crate::widgets::lesson_mark::seen(tag).unwrap_or_else(|| panic!("{at}: Show left “{tag}” out of view"));
            assert!(h.ctx.content_rect().contains_rect(r), "{at}: “{tag}” {r:?} off screen");
            let _ = std::fs::remove_dir_all(&dir);
        }
    }
}

/// Test 1089 (tour-lessons-fixes, ui-reach): lesson 3 — an overlap made by a drag does not close
/// the step (it stays a cut, t163/t464); "Transition with previous" does, and it is outlined.
///
/// - **PATH** lesson 3 → drag the second event left over the first → the step stays, the events
///   meet as a cut → right-click the second event → "Transition with previous" is outlined →
///   hover it → Crossfade → a transition appears between them and step 1 is checked
#[test]
fn t1089_lesson_three_teaches_transition_with_previous() {
    use crate::i18n::{k, tr};
    use egui_kittest::kittest::{NodeT, Queryable};
    let (mut h, dir) = lesson_at("t1089", 3, 1);
    let r = clip_rect(&h, 3);
    let g = tl_geom(&h);
    let y = r.top() + r.height() * 0.7;
    let from = egui::pos2(r.center().x, y);
    let shift = (3 * 90_000) as f32 / g.tpp as f32;
    drag_between(&mut h, from, from - egui::vec2(shift, 0.0));
    let p = h.state().model.project();
    let moved = p.clips.iter().find(|c| c.id.0 == 3).unwrap().start;
    assert!(moved.0 < 12 * 90_000, "the drag did not overlap the neighbour: {moved:?}");
    assert!(p.transitions.iter().all(|t| t.b != Some(kt_model::ClipId(3))), "an overlap made a transition");
    assert!(!h.state().start.store.tour.is_done(3, 1), "an overlap closed the transition step (it is a cut)");

    let r = clip_rect(&h, 3);
    right_click(&mut h, egui::pos2(r.center().x + r.width() * 0.2, r.top() + r.height() * 0.7));
    let item = tr(k::tl::menu::TRANSITION_PREV);
    assert!(h.query_all_by_label_contains(item).count() > 0, "the right-click menu has no “{item}”");
    let outlined = crate::widgets::lesson_mark::seen("menu").expect("the item is not outlined");
    {
        let node = h
            .query_all_by_label_contains(item)
            .find(|n| n.accesskit_node().label().is_some_and(|l| l.starts_with(item)))
            .expect("the item");
        assert!(outlined.intersects(node.rect()), "the outline {outlined:?} misses the item {:?}", node.rect());
        // one plain item since generator-from-track (`v26.10` G1): a dissolve, its window opens
        node.click();
    }
    h.step();
    h.step();
    assert!(h.state().start.store.tour.is_done(3, 1), "Transition with previous did not close the step");
    let _ = std::fs::remove_dir_all(&dir);
}

/// Test 1090 (tour-lessons-fixes, ui-reach): a step whose result shows in the preview says what
/// changed and moves the playhead there, once.
///
/// - **PATH** lesson 4 → double-click BATCH → "+ effect…" → pick any effect → step 2 is checked,
///   the line "The effect now works on every event under the BATCH block…" appears and the
///   playhead jumps to 0:52, the preview shows the effect
#[test]
fn t1090_a_result_is_announced_and_the_playhead_goes_there() {
    use crate::i18n::k;
    use egui_kittest::kittest::Queryable;
    // lesson 4: the morpher's batch
    let (mut h, dir) = lesson_at("t1090-4", 4, 2);
    h.state().player.seek(Tick::ZERO);
    h.step();
    add_morpher_fx(&mut h);
    h.step();
    h.step();
    assert!(h.state().start.store.tour.is_done(4, 2));
    let m = h.state().model.project().morphers[0].clone();
    let at = playhead(&h);
    assert!(at >= m.start && at < m.start + m.duration, "the playhead {at:?} is not in the morpher's span");
    assert!(h.query_all_by_label_contains(&lesson_line(k::lessons::L4_S2_DONE)).count() > 0, "no result line");
    // once: the person moves away, the program does not pull them back
    h.state().player.seek(Tick::ZERO);
    for _ in 0..3 {
        h.step();
    }
    assert_eq!(playhead(&h), Tick::ZERO, "the playhead was pulled back on a later frame");
    let _ = std::fs::remove_dir_all(&dir);

    // lesson 2: the blur
    let (mut h, dir) = lesson_at("t1090-2", 2, 2);
    h.state().player.seek(Tick(80 * 90_000));
    h.step();
    add_blur(&mut h, 1);
    h.step();
    h.step();
    assert!(h.state().start.store.tour.is_done(2, 2));
    assert!(playhead(&h) < Tick(12 * 90_000), "the playhead {:?} is not in the blurred event", playhead(&h));
    assert!(h.query_all_by_label_contains(&lesson_line(k::lessons::L2_S2_DONE)).count() > 0);
    let _ = std::fs::remove_dir_all(&dir);

    // lesson 3: the transition
    let (mut h, dir) = lesson_at("t1090-3", 3, 1);
    h.state().player.seek(Tick(80 * 90_000));
    h.step();
    add_crossfade(&mut h);
    h.step();
    h.step();
    assert!(h.state().start.store.tour.is_done(3, 1));
    let at = playhead(&h);
    assert!(at > Tick(11 * 90_000) && at < Tick(13 * 90_000), "the playhead {at:?} is not in the transition");
    let _ = std::fs::remove_dir_all(&dir);
}

/// Test 1091 (tour-lessons-fixes, ui-reach): jokes while lesson 5 renders.
///
/// - **PATH** lesson 5 → File › Render… → Start → while the progress runs the lessons panel
///   shows a line like "Teaching the pixels to stand in line…", a few seconds later another → the
///   render ends, the joke goes and the step is checked
#[test]
fn t1091_jokes_while_the_render_runs() {
    use crate::i18n::{Lang, set_lang, tr};
    use crate::lessons::JOKES;
    use egui_kittest::kittest::Queryable;
    for lang in Lang::ALL {
        set_lang(lang);
        for j in JOKES {
            assert!(!tr(*j).is_empty() && tr(*j).chars().count() <= 120, "{lang:?}: a joke is empty or long");
        }
    }
    set_lang(Lang::En);
    let (mut h, dir) = lesson_at("t1091", 5, 2);
    let none = |h: &AppHarness| JOKES.iter().all(|j| h.query_all_by_label(tr(*j)).count() == 0);
    assert!(none(&h), "a joke without a render");
    crate::layout_tests::scripted_render(h.state_mut());
    let mut seen: Vec<&str> = Vec::new();
    for _ in 0..60 {
        h.step();
        for j in JOKES {
            if h.query_all_by_label(tr(*j)).count() > 0 && !seen.contains(&tr(*j)) {
                seen.push(tr(*j));
            }
        }
    }
    assert!(seen.len() >= 2, "the joke did not change while the render ran: {seen:?}");
    h.state_mut().render_job.as_mut().unwrap().result = Some(Ok(Default::default()));
    h.step();
    h.step();
    assert!(h.state().start.store.tour.is_done(5, 2), "the finished render did not close the step");
    assert!(none(&h), "a joke after the render");
    let _ = std::fs::remove_dir_all(&dir);
}

/// Test 1092 (tour-lessons-fixes, ui-reach): every named control a lesson may point at is marked
/// by the program's own drawing code — a renamed button cannot leave a dead step.
///
/// - **PATH** there is no gesture: the guard reads the sources; a person on any step sees the
///   control the step names outlined where it is drawn
#[test]
fn t1092_every_lesson_control_is_marked_by_its_widget() {
    let corpus: String = production_corpus().into_iter().map(|(_, s)| s).collect();
    for name in crate::lessons::CONTROLS {
        let call = format!("lesson_mark::control(ui, \"{name}\"");
        assert!(corpus.contains(&call), "no widget marks the control “{name}” (`{call}`)");
    }
}

/// Test 1093 (tour-lessons-fixes, ui-reach, found by the live `lessons` walk): a click on a marker
/// on the ruler puts the playhead on it — the marker's hit zone swallowed the click, and the cut
/// lesson's "put the playhead on the marker" was a dead end.
///
/// - **PATH** lesson 1, step 2 → click the CUT HERE marker on the ruler → the playhead jumps to
///   0:06 → press S → the first event is in two pieces at the marker and step 2 is checked
#[test]
fn t1093_a_click_on_a_marker_puts_the_playhead_on_it() {
    let (mut h, dir) = lesson_at("t1093", 1, 2);
    h.state().player.seek(Tick(52 * 90_000));
    h.step();
    let g = tl_geom(&h);
    let at = Tick(6 * 90_000);
    let pos = egui::pos2(g.tick_to_x(at.0), g.rect.top() + crate::timeline::RULER_H * 0.5);
    h.hover_at(pos);
    h.step();
    for pressed in [true, false] {
        h.event(egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE });
        h.step();
    }
    h.step();
    assert_eq!(playhead(&h), at, "a click on the marker did not move the playhead onto it");
    let m = h.state().model.project().markers.iter().find(|m| m.name == crate::lessons::CUT_MARKER).map(|m| m.t);
    assert_eq!(m, Some(at), "the click moved the marker");
    h.hover_at(egui::pos2(g.tick_to_x(20 * 90_000), g.lane_y(kt_model::ClipKind::Video, 1, 0.5)));
    h.step();
    h.key_press(egui::Key::S);
    h.step();
    h.step();
    assert!(h.state().start.store.tour.is_done(1, 2), "the cut at the marker did not close step 2");
    let _ = std::fs::remove_dir_all(&dir);
}

/// Test 1094 (tour-lessons-fixes, ui-reach, found by the live `lessons` walk): the lessons panel
/// leaves the timeline and its toolbar whole — drawn before the timeline it clipped the toolbar
/// row, and the Loop button lesson 1 names was off screen in a 1440 px window.
///
/// - **PATH** open lesson 1 in a 1440-wide window, reach step 4 → the panel stands beside the
///   preview, the timeline runs to the right edge under it → the Loop button in the toolbar is
///   outlined and visible
#[test]
fn t1094_the_lessons_panel_leaves_the_toolbar_whole() {
    crate::plugins::install();
    let dir = welcome_store("t1094");
    let mut h = crate::layout_tests::harness_sized(1440.0, 860.0);
    h.state_mut().start.store = crate::user_store::StartStore::at(Some(dir.clone()));
    h.state_mut().open_lesson(1, true);
    for s in 1..4 {
        h.state_mut().start.store.finish_step(1, s);
    }
    for _ in 0..4 {
        h.step();
    }
    let screen = h.ctx.content_rect();
    let tl = h.state().timeline_rect;
    assert!(tl.right() >= screen.right() - 2.0, "the lessons panel narrowed the timeline: {tl:?} in {screen:?}");
    let r = crate::widgets::lesson_mark::seen("tb.loop").expect("the loop button is outlined");
    assert!(tl.contains_rect(r) && screen.contains_rect(r), "the loop button {r:?} is not visible in the timeline {tl:?}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// Test 1095 (tour-lessons-fixes, ui-reach, found by the live `lessons` walk): "Next lesson" keeps
/// the edited lesson copy without the unsaved-work question.
///
/// - **PATH** finish lesson 1 → the panel reads "Lesson done" → press Next lesson → lesson 2 opens
///   at once, no "Unsaved work" window
#[test]
fn t1095_next_lesson_keeps_the_copy_without_a_question() {
    use crate::i18n::{k, tr};
    use egui_kittest::kittest::Queryable;
    let (mut h, dir) = lesson_at("t1095", 1, 4);
    let path = h.state().project_path.clone().unwrap();
    // the edit: a region with the loop — the step closes, the lesson is done, the copy is dirty
    let r = kt_model::Region { start: Tick(20 * 90_000), end: Tick(30 * 90_000) };
    h.state_mut().model.set_region(Some(r));
    h.state_mut().toggle_loop();
    h.step();
    h.step();
    assert!(h.state().start.store.tour.is_done(1, 4));
    assert!(h.state().dirty_content || h.state().dirty_ui, "the scene has nothing to lose — the test proves nothing");
    h.get_by_label(tr(k::lessons::NEXT)).click();
    h.step();
    h.step();
    assert!(h.state().ask.is_none(), "Next lesson asked about the program's own lesson copy");
    assert_eq!(h.state().start.lessons.lesson, 2, "lesson 2 did not open");
    let kept = crate::app::KtApp::open(&path).expect("the lesson-1 copy reads").model.project().region;
    assert_eq!(kept.map(|r| r.start), Some(r.start), "the lesson-1 copy lost its edits");
    let _ = std::fs::remove_dir_all(&dir);
}

/// Test t2305 (save-then-act, ui-reach; the live `lessons` walk red twice at lesson 4): "Next
/// lesson" on an edited lesson copy opens the next lesson when the copy's write LANDS, with no
/// question. The write runs on the save lane (one-scheduler), and opening right after posting it met
/// the unsaved flags still up: "Unsaved work — Save and continue / Discard / Stay here" over the
/// program's own copy. t1095 stayed green, because the harness took the save inside `save()`; here
/// the answer comes in a later frame, as in the window.
///
/// - **PATH** finish lesson 1 → press Next lesson → no "Unsaved work" window in any frame → lesson 2
///   opens once the copy is written → lesson 1's copy on disk keeps the region
#[test]
fn t2305_next_lesson_opens_when_the_copy_is_written() {
    use crate::i18n::{k, tr};
    use egui_kittest::kittest::Queryable;
    let (mut h, dir) = lesson_at("t2305", 1, 4);
    let path = h.state().project_path.clone().unwrap();
    let r = kt_model::Region { start: Tick(20 * 90_000), end: Tick(30 * 90_000) };
    h.state_mut().model.set_region(Some(r));
    h.state_mut().toggle_loop();
    h.step();
    h.step();
    assert!(h.state().start.store.tour.is_done(1, 4));
    assert!(h.state().dirty_content || h.state().dirty_ui, "the scene has nothing to lose — the test proves nothing");
    crate::app::set_save_grace(Some(std::time::Duration::ZERO));
    struct Restore;
    impl Drop for Restore {
        fn drop(&mut self) {
            crate::app::set_save_grace(None);
        }
    }
    let _restore = Restore;
    h.get_by_label(tr(k::lessons::NEXT)).click();
    let deadline = kt_time::test_deadline();
    loop {
        h.step();
        assert!(h.state().ask.is_none(), "Next lesson asked about the program's own lesson copy: {:?}", h.state().ask);
        if h.state().saving.is_none() && h.state().after_save.is_none() {
            break;
        }
        assert!(std::time::Instant::now() < deadline, "the copy's save never answered");
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
    h.step();
    assert!(h.state().ask.is_none(), "Next lesson asked about the program's own lesson copy: {:?}", h.state().ask);
    assert_eq!(h.state().start.lessons.lesson, 2, "lesson 2 did not open");
    let kept = crate::app::KtApp::open(&path).expect("the lesson-1 copy reads").model.project().region;
    assert_eq!(kept.map(|r| r.start), Some(r.start), "the lesson-1 copy lost its edits");
    let _ = std::fs::remove_dir_all(&dir);
}

/// Test t3266 (found-defects 842; capability `durability`): Next lesson waits for no disk. With the save
/// lane held — a disk that answers nothing — the next lesson is open in the frames of a click, the copy's
/// edits are read back where it opens again. The live walk stood 31.8 s on the copy's fsync.
#[test]
fn t3266_next_lesson_waits_for_no_disk() {
    crate::alone::own_process!();
    use crate::i18n::{k, tr};
    use egui_kittest::kittest::Queryable;
    let (mut h, dir) = lesson_at("t3266", 1, 4);
    let path = h.state().project_path.clone().unwrap();
    let r = kt_model::Region { start: Tick(20 * 90_000), end: Tick(30 * 90_000) };
    h.state_mut().model.set_region(Some(r));
    h.state_mut().toggle_loop();
    h.step();
    h.step();
    assert!(h.state().dirty_content || h.state().dirty_ui, "the scene has nothing to lose — the test proves nothing");
    let (go, hold) = std::sync::mpsc::channel::<()>();
    // held until the test lets go: the lane runs this and waits (a `drop` of the `Copy` result would say nothing)
    crate::app::save_lane().post(move |_| {
        let _ = hold.recv();
    });
    h.get_by_label(tr(k::lessons::NEXT)).click();
    for _ in 0..3 {
        h.step();
    }
    assert_eq!(h.state().start.lessons.lesson, 2, "lesson 2 waits for the disk");
    assert!(h.state().saving.is_none() && h.state().ask.is_none());
    let kept = crate::app::KtApp::open(&path).expect("the lesson-1 copy reads").model.project().region;
    assert_eq!(kept.map(|r| r.start), Some(r.start), "the lesson-1 copy lost its edits");
    drop(go);
    let _ = std::fs::remove_dir_all(&dir);
}

/// t1219 (camera-isp-simulation 3.2; capability `video-fx`): the camera effect's window is its
/// pipeline. A person adds "Camera ISP" from the picker by typing; the window shows the blocks of the
/// chain in order (source, lens, sensor, the ISP's raw front, demosaic, lens correction, colour, YUV),
/// each stage with its bypass and each correcting stage with the defect it removes; unticking
/// "White balance" (after turning the wheel to it) turns that stage off in the model, as one undo step.
#[test]
fn t1219_the_camera_window_is_the_pipeline() {
    use crate::i18n::{k, tr};
    use egui_kittest::kittest::Queryable;
    use kt_model::FxInstance;
    crate::i18n::set_lang(crate::i18n::Lang::En);
    let mut h = crate::layout_tests::harness_with_fx_window();
    h.get_by_label(tr(k::fxreg::ADD)).click();
    h.step();
    h.step();
    h.event(egui::Event::Text("camera".into()));
    h.step();
    h.step();
    h.get_by_label("Camera ISP").click();
    for _ in 0..4 {
        h.step();
    }
    let fx = h.state().model.project().clips[0].fx.clone();
    let at = fx.iter().position(|f| f.tag() == "camera_isp").expect("the click did not add the camera effect");
    // the window shows the chain's blocks, in its order
    let blocks = [
        k::isp::block::SOURCE,
        k::isp::block::LENS,
        k::isp::block::SENSOR,
        k::isp::block::RAW,
        k::isp::block::DEMOSAIC,
        k::isp::block::LENS_CORRECTION,
        k::isp::block::COLOUR,
        k::isp::block::YUV,
    ];
    let mut last_y = f32::MIN;
    for b in blocks {
        let node = h.query_by_label(tr(b)).unwrap_or_else(|| panic!("block “{}” is not in the window", tr(b)));
        let y = node.rect().min.y;
        assert!(y > last_y, "block “{}” is out of the chain's order", tr(b));
        last_y = y;
    }
    // every row of the passport has its place in exactly one stage
    let mut placed = crate::isp_panel::all_rows();
    placed.sort();
    let mut rows: Vec<String> = kt_model::HasParams::param_specs(&fx[at]).iter().map(|s| s.name.to_string()).collect();
    rows.sort();
    assert_eq!(placed, rows.iter().map(String::as_str).collect::<Vec<_>>(), "a row with no stage, or a stage row the kind lacks");
    // untick White balance: the stage is off in the model, one undo step
    let depth = h.state().model.undo_depth();
    let wb = tr(k::isp::stage::WB);
    // the pipeline is longer than the window: the person turns the wheel over it until the stage shows
    let win = |h: &egui_kittest::Harness<'_, crate::app::KtApp>| {
        h.ctx.memory(|m| m.area_rect(egui::Id::new(("fx", kt_model::ClipId(1))))).expect("the effects window")
    };
    // over the window's body (the effect graph above the panel can put the Sensor block below the
    // harness window's fold, fx-graph v1b)
    h.hover_at(win(&h).center());
    for _ in 0..30 {
        if win(&h).shrink(24.0).contains_rect(h.get_by_label(wb).rect()) {
            break;
        }
        h.event(egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: egui::vec2(0.0, -120.0),
            modifiers: egui::Modifiers::NONE,
            phase: egui::TouchPhase::Move,
        });
        h.step();
    }
    // the wheel scrolls smoothly: let it come to rest before aiming
    for _ in 0..12 {
        h.step();
    }
    assert!(win(&h).contains_rect(h.get_by_label(wb).rect()), "the wheel did not bring “{wb}” into the window");
    h.get_by_label(wb).click();
    for _ in 0..3 {
        h.step();
    }
    let f = &h.state().model.project().clips[0].fx[at];
    let FxInstance::Plugin(p) = f else { panic!("not a plugin slot") };
    assert_eq!(p.get("wb"), Some(0.0), "the bypass did not reach the model");
    // the bypass is a gesture of its own: its own undo step (kkt-26.11.29 F6)
    assert_eq!(h.state().model.undo_depth(), depth + 1, "the bypass is not one undo step");
}

/// S1: "a convenient way to 'stop' an event: I want a freeze frame, and then continue it"; since frame-hold-kinds the
/// owner's H30 ("we seem to have discussed two kinds of hold … why insert of all things?"): the hold is the event's OWN pause, synced,
/// no copy. The command is pressed where a person presses it: the event's menu, with the playhead on the event.
/// - **PATH** the playhead at 6 s inside an event with a neighbour after it → right-click the event → "Hold frame at playhead"
///   (the status line: it keeps its length, nothing after it moves) → the event stands on that frame for 2 s, its end
///   and the neighbour stay, its linked sound is silent there → Ctrl+Z → as before
#[test]
fn t1627_frame_hold_keeps_the_length_and_goes_on_from_the_frame() {
    use crate::i18n::{Lang, set_lang};
    use kt_model::*;
    use kt_time::{Tick, TickRange};
    const SEC: i64 = 90_000;
    set_lang(Lang::En);
    let event = |id: u64, start: i64, secs: i64, kind: ClipKind, group: Option<GroupId>| {
        let mut c = crate::layout_tests::sample_clip(ClipId(id));
        c.kind = kind;
        c.lane = 0;
        c.start = Tick(start * SEC);
        c.duration = Tick(secs * SEC);
        c.source_in = Tick(SEC);
        c.media = MediaId(1);
        c.link_group = group;
        c
    };
    let mut h = crate::layout_tests::harness_lang_dt(Lang::En, None);
    {
        let app = h.state_mut();
        let mut p = app.model.project().clone();
        p.media.push(MediaRef::new(MediaId(1), "synth:1"));
        p.clips.push(event(1, 2, 10, ClipKind::Video, Some(GroupId(7))));
        p.clips.push(event(2, 2, 10, ClipKind::Audio, Some(GroupId(7))));
        p.clips.push(event(3, 12, 3, ClipKind::Video, None));
        p.validate().unwrap();
        app.model = kt_model::TimelineModel::new(p);
        app.ticks_per_px = 900.0;
        app.view_start = 0.0;
        app.player.seek(Tick(6 * SEC));
    }
    h.step();
    h.step();
    let before = h.state().model.project().clone();
    let g = h.state().tl_geom.clone().unwrap();
    let pos = egui::pos2(g.tick_to_x(9 * SEC), g.lane_top(ClipKind::Video, 0) + 30.0);
    right_click(&mut h, pos);
    hold_synced(&mut h);

    let p = h.state().model.project();
    // the model: ONE event with a hold, its length and its neighbour as they were
    let ev = p.clips.iter().find(|c| c.id == ClipId(1)).unwrap();
    assert_eq!((ev.start, ev.duration), (Tick(2 * SEC), Tick(10 * SEC)), "the event keeps its place and length");
    assert_eq!(ev.holds, vec![Hold { at: Tick(5 * SEC), len: Tick(2 * SEC) }], "the hold stands on the playhead's frame");
    let next = p.clips.iter().find(|c| c.id == ClipId(3)).unwrap();
    assert_eq!((next.start, next.duration), (Tick(12 * SEC), Tick(3 * SEC)), "the neighbour moved");
    assert_eq!(p.clips.len(), 3, "no copy was made");
    // the engine: the event cut around the hold, the held piece standing on that frame, the rest going on from it
    let eff = p.effective_clips();
    let mut video: Vec<ClipEvent> =
        eff.iter().filter(|c| same_clip(c.id, ClipId(1))).map(ClipEvent::clone).collect();
    video.sort_by_key(|c| c.start);
    assert_eq!(video.len(), 3, "the piece before, the hold, the piece after: {video:#?}");
    let (l, hold, rest) = (&video[0], &video[1], &video[2]);
    assert_eq!((l.start, l.duration), (Tick(2 * SEC), Tick(4 * SEC)), "the piece before");
    assert_eq!((hold.start, hold.duration), (Tick(6 * SEC), Tick(2 * SEC)), "the 2 s hold");
    assert_eq!((rest.start, rest.duration), (Tick(8 * SEC), Tick(4 * SEC)), "the piece after");
    assert_eq!(hold.source_in, Tick(5 * SEC), "the hold must stand on the frame at the playhead");
    assert_eq!(hold.fx.iter().find_map(|f| f.warp_rate()), Some(0.0), "the hold is rate 0");
    assert_eq!(rest.source_in, Tick(5 * SEC), "the rest must go on from the frozen frame");
    let w = clip_warp(hold).expect("the hold has a map");
    assert_eq!(w.material_off(hold.duration, false, SEC), 0, "the frame must not move in the hold");

    // the partner did the same in the same step: its sound stands silent over the hold
    let audio = p.clips.iter().find(|c| c.id == ClipId(2)).unwrap();
    assert_eq!(audio.holds, ev.holds, "the linked partner follows");
    let sound = eff.iter().find(|c| same_clip(c.id, ClipId(2)) && c.start == Tick(6 * SEC)).expect("the partner's hold");
    assert_eq!(sound.fx.iter().find_map(|f| f.warp_rate()), Some(0.0), "the sound of the hold");

    // one undo returns all of it, byte-equal
    h.state_mut().undo();
    h.step();
    assert_eq!(
        serde_json::to_string(h.state().model.project()).unwrap(),
        serde_json::to_string(&before).unwrap(),
        "one undo must return the event"
    );

    // a speed curve: the piece after the hold starts at the material of the frozen frame
    let mut c = event(1, 0, 10, ClipKind::Video, None);
    c.source_in = Tick(0);
    c.fx = vec![FxInstance::slowed_reverb(1.0, 0.0, 60.0)];
    c.fx_auto = vec![vec![ParamCurve {
        param: "rate".into(),
        keys: AutoKey::linear(vec![AutoKey::at(Tick(0), 1.0), AutoKey::at(Tick(10 * SEC), 2.0)]),
        source: Default::default(),
    }]];
    let map = clip_warp(&c).unwrap();
    let at = Tick(4 * SEC);
    let frozen = c.source_in.0 + map.material_off(c.duration, false, at.0);
    let held = frame_hold_piece(&c, TickRange::new(at, at + Tick(2 * SEC)), ClipId(5));
    assert_eq!(held.source_in, Tick(frozen), "the curve case: the hold's frame");
    assert!(held.fx_auto[0].iter().all(|cu| cu.param != "rate"), "the hold keeps no speed curve");
    let mut after = clip_slice(&c, TickRange::new(at, Tick(8 * SEC)), ClipId(6));
    after.start = Tick(6 * SEC);
    assert_eq!(after.source_in, Tick(frozen), "the curve case: the rest's first frame");
    let wa = clip_warp(&after).unwrap();
    let want = map.material_off(c.duration, false, at.0 + SEC);
    let got = after.source_in.0 + wa.material_off(after.duration, false, SEC) ;
    assert!((got - want).abs() <= 450, "the rest must run as the event ran: {got} vs {want}");

    // a mirrored event: the same frame, read from the other side
    let mut r = event(1, 0, 10, ClipKind::Video, None);
    r.source_in = Tick(0);
    r.reversed = true;
    let held = frame_hold_piece(&r, TickRange::new(at, at + Tick(2 * SEC)), ClipId(5));
    assert_eq!(held.source_in, Tick(6 * SEC), "a reversed event shows material 6 s at 4 s");
}

/// The event menu's "Hold frame at playhead ▸ Synced" (frame-hold-kinds 3.1b): the submenu opens on hover, its row
/// carries the key.
pub(crate) fn hold_synced(h: &mut egui_kittest::Harness<'_, crate::app::KtApp>) {
    use crate::i18n::{k, tr};
    use egui_kittest::kittest::Queryable;
    let sub = crate::widgets::field_probe::rect_of("clip.hold_frame").expect("the event's menu has no hold");
    h.hover_at(sub.center());
    for _ in 0..3 {
        h.step();
    }
    let label = format!("{}\t{}", tr(k::tl::menu::HOLD_SYNCED), h.state().start.controls.label(crate::controls::Cmd::HoldFrame));
    h.get_by_label(&label).click();
    h.step();
    h.step();
}

/// t4425 (frame-hold-kinds, checklist 41 and the owner's H30 "I cannot hold compositions"): the hold is a key at the
/// playhead too — H holds the selected events the playhead crosses, a composition's instance among them — and the event
/// menu of a composition offers it; with nothing selected the key says what it needs. The menu item holds the selection as
/// the key does, the clicked event joining it as Split's item does (rule 17, spec-features' B3 on bb6e4fdf).
/// - **PATH** click a composition on the timeline, the playhead inside it → press H → the composition stands on that
///   frame for 2 s (the hold's window shaded on it), its length and what follows stay → right-click it → "Hold frame at
///   playhead ▸ Synced H" is in its menu → Ctrl+click the event on the track below too → right-click the composition →
///   "Hold frame at playhead ▸ Synced" → both stand → right-click an unselected event → only it is selected and stands
#[test]
fn t4425_the_hold_is_a_key_at_the_playhead_and_holds_a_composition() {
    use crate::i18n::{Lang, k, tr};
    use egui_kittest::kittest::Queryable;
    use kt_model::*;
    use kt_time::Tick;
    const SEC: i64 = 90_000;
    let mut h = crate::layout_tests::harness_lang_dt(Lang::En, None);
    h.state_mut().insert_lane_at(kt_model::LaneKind::Video, 1);
    {
        let app = h.state_mut();
        let mut p = app.model.project().clone();
        p.media.push(MediaRef::new(MediaId(1), "synth:1"));
        let mut inside = crate::node_editor_tests::clip(10, ClipKind::Video, vec![]);
        (inside.link_group, inside.start, inside.duration, inside.source_in) = (None, Tick(0), Tick(20 * SEC), Tick(0));
        let mut reel = Sequence::new(MediaId(50), "inner");
        reel.clips = vec![inside].into();
        p.sequences.push(reel);
        let mut inst = crate::node_editor_tests::clip(1, ClipKind::Video, vec![]);
        (inst.link_group, inst.start, inst.duration, inst.source_in, inst.media) =
            (None, Tick(2 * SEC), Tick(8 * SEC), Tick(0), MediaId(50));
        // a second event under the playhead, on the track below
        let mut other = crate::node_editor_tests::clip(2, ClipKind::Video, vec![]);
        (other.link_group, other.start, other.duration, other.source_in, other.lane) =
            (None, Tick(SEC), Tick(8 * SEC), Tick(0), 1);
        p.clips = vec![inst, other].into();
        p.validate().unwrap();
        app.model = kt_model::TimelineModel::new(p);
        app.ticks_per_px = 900.0;
        app.view_start = 0.0;
        app.player.seek(Tick(5 * SEC));
    }
    h.step();
    // nothing selected: the key says what it needs, and changes nothing
    h.key_press(egui::Key::H);
    h.step();
    assert!(h.state().model.project().clips.iter().all(|c| c.holds.is_empty()), "the key held with nothing selected");
    h.state_mut().select_only(ClipId(1));
    h.key_press(egui::Key::H);
    h.step();
    let c = h.state().model.project().clips.iter().find(|c| c.id == ClipId(1)).cloned().unwrap();
    assert!(h.state().model.project().clips.iter().find(|c| c.id == ClipId(2)).unwrap().holds.is_empty(), "H held an event not selected");
    assert_eq!(c.holds, vec![Hold { at: Tick(3 * SEC), len: Tick(2 * SEC) }], "H did not hold the composition");
    assert_eq!((c.start, c.duration), (Tick(2 * SEC), Tick(8 * SEC)), "the hold moved the composition");
    // the composition's own menu offers it
    let g = h.state().tl_geom.clone().unwrap();
    right_click(&mut h, egui::pos2(g.tick_to_x(8 * SEC), g.lane_top(ClipKind::Video, 0) + 30.0));
    let sub = crate::widgets::field_probe::rect_of("clip.hold_frame").expect("the composition's menu has no hold");
    h.hover_at(sub.center());
    for _ in 0..3 {
        h.step();
    }
    let label = format!("{}\t{}", tr(k::tl::menu::HOLD_SYNCED), h.state().start.controls.label(crate::controls::Cmd::HoldFrame));
    assert!(h.query_by_label(&label).is_some(), "the composition's hold has no “{label}”");
    // the menu holds the selection, as the key does (rule 17): both selected, the item on one of them holds both
    h.key_press(egui::Key::Escape);
    h.step();
    h.state_mut().undo();
    h.step();
    h.state_mut().select_only(ClipId(1));
    h.state_mut().selected.insert(ClipId(2));
    let g = h.state().tl_geom.clone().unwrap();
    right_click(&mut h, egui::pos2(g.tick_to_x(8 * SEC), g.lane_top(ClipKind::Video, 0) + 30.0));
    hold_synced(&mut h);
    let held = |h: &egui_kittest::Harness<'_, crate::app::KtApp>, id: u64| {
        !h.state().model.project().clips.iter().find(|c| c.id == ClipId(id)).unwrap().holds.is_empty()
    };
    assert!(held(&h, 1) && held(&h, 2), "the menu item did not hold the whole selection");
    // an event not in the selection: the item selects it alone, as Split's does, and holds it alone
    h.state_mut().undo();
    h.step();
    h.state_mut().select_only(ClipId(2));
    right_click(&mut h, egui::pos2(g.tick_to_x(8 * SEC), g.lane_top(ClipKind::Video, 0) + 30.0));
    hold_synced(&mut h);
    assert!(held(&h, 1) && !held(&h, 2), "the item on an unselected event held another");
}

/// T6: "I would like to drag the order of tracks with the mouse at the side". The drag is taken
/// where a person takes it: on the name and above the badges, in three steps.
#[test]
fn t1637_a_track_is_reordered_by_its_header() {
    use crate::i18n::{Lang, k};
    use kt_model::LaneKind::Video as V;
    let mut h = crate::layout_tests::harness_lang_dt(Lang::En, None);
    h.state_mut().insert_lane_at(V, 1);
    h.state_mut().insert_lane_at(V, 2);
    {
        let app = h.state_mut();
        let mut p = app.model.project().clone();
        p.media.push(kt_model::MediaRef::new(kt_model::MediaId(1), "synth:1"));
        for i in 0..3u32 {
            let mut c = crate::layout_tests::sample_clip(kt_model::ClipId(i as u64 + 1));
            c.kind = kt_model::ClipKind::Video;
            c.lane = i;
            c.media = kt_model::MediaId(1);
            p.clips.push(c);
        }
        p.validate().unwrap();
        app.model = kt_model::TimelineModel::new(p);
    }
    h.step();
    h.step();
    // the order of the rows by the event each one carries
    let names = |h: &egui_kittest::Harness<'static, crate::app::KtApp>| -> Vec<u64> {
        let p = h.state().model.project();
        p.rows()
            .iter()
            .filter(|r| r.0 == V)
            .map(|r| p.clips.iter().find(|c| c.lane == r.1).expect("a clip on each row").id.0)
            .collect()
    };
    let start = names(&h);
    assert_eq!(start.len(), 3, "scene");
    let rows = |h: &egui_kittest::Harness<'static, crate::app::KtApp>, id: u64| {
        let g = h.state().tl_geom.clone().unwrap();
        let lane = h.state().model.clip(kt_model::ClipId(id)).unwrap().lane;
        g.rows.iter().position(|r| *r == (V, lane)).unwrap()
    };
    let (a, b, c) = (start[0], start[1], start[2]);
    let g = h.state().tl_geom.clone().unwrap();
    let x = g.rect.left() - crate::timeline::GUTTER_W * 0.5;
    let r = rows(&h, b);
    let name = egui::pos2(x, g.row_top(r) + g.row_h(r) * 0.3);
    h.hover_at(name);
    h.step();
    h.step();
    assert_eq!(h.output().platform_output.cursor_icon, egui::CursorIcon::Grab, "no hand on the header");
    let label = h.state().row_label(V, g.rows[r].1);
    let hint = h.state().hover_hint.clone().unwrap_or_default();
    assert_eq!(hint, crate::tf!(k::tl::hint::LANE_NAMED, label), "no hint on the header");

    let to = egui::pos2(x, g.row_center_y(rows(&h, c)));
    h.drag_at(name);
    h.step();
    h.hover_at(name + egui::vec2(0.0, 8.0));
    h.step();
    h.hover_at(to);
    h.step();
    h.drop_at(to);
    h.step();
    h.step();
    assert_eq!(names(&h), [a, c, b], "the drag from the name");
    h.state_mut().undo();
    h.step();
    h.step();
    assert_eq!(names(&h), [a, b, c], "one undo must restore the order");

    // from above the badges
    let g = h.state().tl_geom.clone().unwrap();
    let r = rows(&h, c);
    let above = egui::pos2(g.rect.left() - crate::timeline::GUTTER_W + 12.0, g.row_top(r) + 7.0);
    let to = egui::pos2(above.x, g.row_center_y(rows(&h, a)));
    h.hover_at(above);
    h.step();
    h.drag_at(above);
    h.step();
    h.hover_at(above + egui::vec2(0.0, -8.0));
    h.step();
    h.hover_at(to);
    h.step();
    h.drop_at(to);
    h.step();
    h.step();
    assert_eq!(names(&h), [c, a, b], "the drag from above the badges");
}

/// Test 3940 (window-chrome, `v26.10` W3): an event's windows are titled by the event, and its number is
/// in the body — effects of one event, of a pair, of a title; a transition; a morpher.
/// - **PATH** double-click the interview event → the window's title reads "interview.mp4 — Effects" →
///   "#1" in grey beside "Video" at the head of its chain → hover the copy icon → the status bar says "Copy the chain"
#[test]
fn t3940_an_event_window_says_which_event_it_edits() {
    use crate::i18n::k;
    use kt_model::{ClipId, ClipKind};
    let mut h = crate::layout_tests::harness();
    {
        let app = h.state_mut();
        let mut p = app.model.project().clone();
        p.media.push(kt_model::MediaRef::new(kt_model::MediaId(1), "/footage/interview.mp4"));
        let text = kt_model::parse_gen_path(&kt_model::gen_kind_path(&kt_model::GeneratorKind::default_text())).unwrap();
        p.media.push(kt_model::MediaRef::new(kt_model::MediaId(2), kt_model::gen_kind_path(&text)));
        let mut v = crate::layout_tests::sample_clip(ClipId(1));
        (v.media, v.kind, v.lane, v.link_group) = (kt_model::MediaId(1), ClipKind::Video, 0, Some(kt_model::GroupId(1)));
        let mut a = v.clone();
        (a.id, a.kind) = (ClipId(2), ClipKind::Audio);
        let mut alone = v.clone();
        (alone.id, alone.link_group, alone.start) = (ClipId(3), None, v.start + v.duration);
        let mut t = alone.clone();
        (t.id, t.media, t.start) = (ClipId(4), kt_model::MediaId(2), alone.start + alone.duration);
        t.r#gen = Some(match text {
            kt_model::GeneratorKind::Text { .. } => {
                let mut k = text;
                if let kt_model::GeneratorKind::Text { text, .. } = &mut k {
                    *text = "Chapter one:\nthe river and the far bank".into();
                }
                k
            }
            k => k,
        });
        p.clips.extend([v, a, alone, t]);
        p.validate().unwrap();
        app.model = kt_model::TimelineModel::new(p);
    }
    h.step();
    let title_of = |h: &mut AppHarness, id: u64| {
        h.state_mut().fx_editors.clear();
        h.step();
        h.state_mut().open_fx_editor(ClipId(id));
        for _ in 0..3 {
            h.step();
        }
        let texts: Vec<String> = painted_texts(h).into_iter().map(|t| t.src).collect();
        assert!(texts.iter().any(|t| t.contains(&format!("#{id}"))), "the event's number is in the body: {texts:?}");
        texts
    };
    let has = |texts: &[String], want: String| assert!(texts.contains(&want), "no “{want}” in {texts:?}");
    has(&title_of(&mut h, 3), crate::tf!(k::fx::TITLE, "interview.mp4"));
    has(&title_of(&mut h, 1), crate::tf!(k::fx::TITLE_PAIR, "interview.mp4"));
    has(&title_of(&mut h, 4), crate::tf!(k::fx::TITLE, "Chapter one: the river …"));
    for lang in crate::i18n::Lang::ALL {
        crate::i18n::set_lang(lang);
        for t in [crate::tf!(k::fx::TITLE, "n"), crate::tf!(k::fx::TITLE_PAIR, "n"), crate::tf!(k::trn::TITLE_EDGE, "n")] {
            assert!(t.starts_with("n "), "{lang:?}: the name leads the title: {t}");
        }
    }
    crate::i18n::set_lang(crate::i18n::Lang::Ru);
}

/// Test 3941 (window-chrome, `v26.10` T7, T8): copy and paste of a chain are icons that say their name
/// in the status bar; the chain's fold has no indent strip.
/// - **PATH** double-click the event → hover the copy icon → the status bar says "Copy the chain…"
#[test]
fn t3941_copy_and_paste_are_icons_that_say_their_name() {
    use crate::i18n::{k, tr};
    use egui_kittest::kittest::Queryable;
    let mut h = crate::layout_tests::r72_transport_scene();
    let id = h.state().model.project().clips[0].id;
    assert!(h.state_mut().apply(kt_model::Command::SetFx { id, fx: vec![kt_model::FxInstance::all()[0].clone()] }));
    h.state_mut().open_fx_editor(id);
    for _ in 0..3 {
        h.step();
    }
    // the scene's synthetic file is refused once, in the status line
    h.state_mut().status = None;
    let on = h.get_by_label(tr(k::fx::CHAIN_ON)).rect().left();
    let done = h.get_by_label(tr(k::fx::DONE)).rect().left();
    assert!((on - done).abs() < 12.0, "the chain starts at the body's left edge, with no strip: {on} against {done}");
    // and past the window's resize edge, or the edge takes the click on what stands at its left
    let win = h.ctx.memory(|m| m.area_rect(egui::Id::new(("fx", h.state().fx_editors[0].clip)))).unwrap();
    let grab = h.ctx.global_style().interaction.resize_grab_radius_side;
    assert!(on > win.left() + grab + 2.0, "the chain starts inside the window's resize edge: {on} in {win:?}");
    for (name, icon) in [(k::fx::COPY_CHAIN, crate::icons::COPY), (k::fx::PASTE_CHAIN, crate::icons::CLIPBOARD)] {
        let name = tr(name);
        let at = h.get_by_label(name).rect();
        let drawn = painted_texts(&h);
        assert!(drawn.iter().any(|t| t.src == icon && at.contains_rect(t.rect)), "{name}: drawn as its icon");
        assert!(drawn.iter().all(|t| t.src != name), "{name}: no text button");
        h.hover_at(at.center());
        h.step();
        h.step();
        assert!(h.state().status_line_shown.0.starts_with(name), "{name}: {:?}", h.state().status_line_shown);
    }
}

/// Test t3609 (durability, found-defects 831): a disk call of the close that never ends is left behind at
/// its bound and named in the trace; a close of unsaved work writes its recovery, says it is safe, and only
/// then writes the workspace — a convenience, with no fsync on the UI thread.
#[test]
fn t3609_a_disk_call_of_the_close_is_bounded_and_named() {
    use kt_time::trace::{Ev, shutdown};
    let (tx, rx) = std::sync::mpsc::channel::<()>();
    let items = kt_time::trace::testing::capture(|| {
        assert!(!crate::app::close_write("t3609-stuck", std::time::Duration::from_millis(30), move || {
            let _ = rx.recv();
        }));
        assert!(crate::app::close_write("t3609-quick", kt_time::TEST_WAIT, || ()));
    });
    let _ = tx.send(());
    let recs = kt_time::trace::testing::recs(&items);
    let left = |who: &str| recs.iter().find(|r| r.ev == Ev::Shutdown as u16 && r.aux == kt_time::trace::name(who)).map(|r| r.b);
    assert_eq!((left("t3609-stuck"), left("t3609-quick")), (Some(1), Some(0)), "each wait is named, left or ended");

    let dir = std::env::temp_dir().join(format!("kt-t3609-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let mut h = crate::layout_tests::harness();
    h.state_mut().project_path = Some(dir.join("film.ktren"));
    h.state_mut().workspace_file = Some(dir.join("workspace.json"));
    h.state_mut().dirty_content = true;
    let synced = kt_time::block::here();
    let items = kt_time::trace::testing::capture(|| eframe::App::on_exit(h.state_mut()));
    assert_eq!(kt_time::block::here(), synced, "the close waited for an fsync on the UI thread");
    let recs = kt_time::trace::testing::recs(&items);
    let at = |who: &str, id: u64| recs.iter().position(|r| r.ev == Ev::Shutdown as u16 && r.id == id && r.aux == kt_time::trace::name(who));
    let (wrote, safe, conv) = (at("recovery", shutdown::WAIT), at("recovery", shutdown::DURABLE), at("workspace", shutdown::WAIT));
    assert!(wrote.is_some() && wrote < safe && safe < conv, "recovery, safe, workspace: {wrote:?} {safe:?} {conv:?}");
    assert!(dir.join("workspace.json").is_file());
    let left: Vec<_> = std::fs::read_dir(&dir).unwrap().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
    assert!(left.iter().any(|n| n.contains("recovery")), "{left:?}");
    h.state_mut().dirty_content = false;
    let _ = std::fs::remove_dir_all(&dir);
}

/// Test t3447 (persistent-cache D1, D2): a heavy range prepared on disk stays bright after a title beside it
/// is moved, and the title's old and new moments are dim; the Diagnostics window lists the store's two kinds
/// with their sizes, reads and writes; the switch beside the quality is remembered and, at "Off", nothing of
/// the store is read.
/// - **PATH** play the heavy range, pause 2 s → the coverage bar turns bright → drag the title event 1 s
///   right → the bar stays bright over the heavy event, dim only where the title was and is → open
///   Diagnostics → the Persistent cache section lists frames and source copies → press the switch beside the
///   quality, pick Off → the bar over the heavy event is bright no more
#[test]
fn t3447_a_heavy_range_survives_an_edit_beside_it_and_the_store_says_so() {
    crate::alone::own_process!();
    use kt_time::Tick;
    crate::plugins::install();
    let mut h = crate::layout_tests::harness();
    h.step();
    if matches!(h.state().player.video_backend(), kt_engine::VideoBackendStatus::Missing) {
        eprintln!("skipped: no wgpu adapter");
        return;
    }
    let dir = std::env::temp_dir().join(format!("kt-t3447-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let app = h.state_mut();
    app.project_path = Some(dir.join("film.ktren"));
    let root = app.cache_folder().unwrap();
    app.player.set_preview_quality(kt_media::Quality::new(160, 90));
    let mut p = kt_model::demo::demo_project(kt_model::demo::DemoSources::Generators);
    // the heavy event, and a title two seconds after it, on one row
    let mut heavy = p.clips.iter().find(|c| c.kind == kt_model::ClipKind::Video).expect("a picture").clone();
    (heavy.lane, heavy.start, heavy.duration) = (0, Tick(0), Tick(45_000));
    let mut title = heavy.clone();
    (title.id, title.start) = (kt_model::ClipId(heavy.id.0 + 1), Tick(225_000));
    title.opacity = 0.5;
    p.clips = vec![heavy, title.clone()].into();
    p.transitions.clear();
    p.morphers.clear();
    p.region = None;
    app.model = kt_model::TimelineModel::new(p);
    app.model_rev += 1;
    app.sync_media_sources();
    app.push_project_to_player();
    app.player.wait_built();
    app.player.seek(Tick(0));
    app.player.render_cache().set_heavy_for_tests(Some(1));
    app.player.set_render_cache(Some(kt_engine::render_cache::Config {
        codec: std::sync::Arc::new(kt_engine::render_cache::RawSegments),
        root: root.clone(),
        made: kt_engine::render_cache::Made::of(60),
        cap: None,
    }));
    let grid = app.player.video_grid();
    let step = grid.frame_step();
    let at = |from: i64| (0..6).map(|i| Tick(grid.align_floor(Tick(from)).0 + i * step)).collect::<Vec<_>>();
    let (a, b, b_new) = (at(6_000), at(225_000), at(315_000));
    let bright = |h: &egui_kittest::Harness<'_, crate::app::KtApp>, ts: &[Tick]| {
        let (runs, _) = h.state().player.final_video_runs();
        ts.iter().filter(|t| runs.iter().any(|r| r.contains(&t.0))).count()
    };
    let until = |h: &mut egui_kittest::Harness<'static, crate::app::KtApp>, what: &str, ok: &dyn Fn(&egui_kittest::Harness<'static, crate::app::KtApp>) -> bool| {
        let deadline = kt_time::test_deadline();
        while !ok(h) {
            assert!(std::time::Instant::now() < deadline, "{what}");
            h.step();
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
    };
    for t in a.iter().chain(&b) {
        h.state().player.note_preview_cost(*t, 1_000_000_000, (160, 90));
    }
    h.state().player.render_cache().kick();
    until(&mut h, "the heavy range was never prepared", &|h| bright(h, &a) == 6 && bright(h, &b) == 6);
    // nothing more is written: what the edit leaves bright is what was prepared before it
    h.state().player.render_cache().set_heavy_for_tests(Some(u64::MAX));

    let moved = h.state_mut().apply(kt_model::Command::MoveClip { id: title.id, new_start: Tick(315_000), new_lane: 0 });
    assert!(moved, "the title moves: {:?}", h.state().status);
    until(&mut h, "the heavy range did not stay bright after the edit", &|h| bright(h, &a) == 6 && !h.state().player.final_video_runs().1);
    assert_eq!((bright(&h, &b), bright(&h, &b_new)), (0, 0), "the title's old and new moments are dim");

    h.state_mut().perf.diag_open = true;
    let frames = crate::i18n::tr(crate::i18n::k::pcache::FRAMES).split('{').next().unwrap().to_string();
    until(&mut h, "the Diagnostics window shows no figures", &|h| h.state().copies_ui.figures[0].writes >= 12 && painted_texts(h).iter().any(|t| t.src.starts_with(&frames)));
    let [f, c] = h.state().copies_ui.figures;
    assert!(f.bytes > 0, "{f:?}");
    assert_eq!(c, Default::default(), "no copy was made of a generator");
    let copies = crate::i18n::tr(crate::i18n::k::pcache::COPIES).split('{').next().unwrap();
    assert!(painted_texts(&h).iter().any(|t| t.src.starts_with(copies)), "the second kind is listed");
    h.state_mut().perf.diag_open = false;
    h.step();

    // the switch, as a person presses it
    let press = |h: &mut egui_kittest::Harness<'static, crate::app::KtApp>, probe: &str| {
        let pos = crate::widgets::field_probe::rect_of(probe).unwrap_or_else(|| panic!("{probe} is not published")).center();
        h.event(egui::Event::PointerMoved(pos));
        for pressed in [true, false] {
            h.event(egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE });
        }
        h.step();
        h.step();
    };
    press(&mut h, "pcache.switch");
    press(&mut h, "pcache.off");
    assert_eq!(h.state().cache_mode(), kt_media::copy::CopyMode::Off);
    assert_eq!(h.state().start.store.start.persistent_cache.as_deref(), Some("off"), "kept between projects");
    until(&mut h, "the bar still draws what the store holds", &|h| bright(h, &a) == 0);
    drop(h);
    let _ = std::fs::remove_dir_all(&dir);
}

/// t3564 (chroma-key-upgrade D7, rule 16): Analyze says why it cannot. No screen in the picture: nothing
/// changes; an animated row keeps its curve and is named; an edit while it ran: the result is dropped; a
/// track with no event under the cursor: refused, and with one the track's own slot is set.
/// - **PATH** the key's form → "Analyze" → a red line "No saturated green or blue area in this picture" →
///   another event, whose Tolerance has a key → "Analyze" → the colour changes, "Tolerance is animated and
///   stays" → a track's window with a key, the cursor past the events → "Analyze" → a red line "No event
///   under the cursor on this track"
#[test]
fn t3564_analyze_says_why_it_cannot() {
    use crate::i18n::{k, tr};
    use crate::key_analyze::KeyOwner;
    use crate::node_editor_tests::{analysis_ends, green_harness};
    use kt_model::{ClipId, Command, FxInstance, HasParams};
    if crate::layout_tests::no_device() {
        return;
    }
    let key = || FxInstance::builtin("greenscreen");
    let mut h = green_harness(vec![key()]);
    let press = |h: &mut egui_kittest::Harness<'static, crate::app::KtApp>| {
        let r = crate::widgets::field_probe::rect_of("fx.key.analyze").expect("no Analyze in the form");
        click_at(h, r.center());
    };
    let refused = |h: &egui_kittest::Harness<'static, crate::app::KtApp>| h.state().error_status.as_ref().map(|s| s.0.clone()).unwrap_or_default();

    // no screen: the same picture with two greys
    let green = h.state().model.clip(ClipId(1)).unwrap().r#gen.clone().unwrap();
    let mut grey = green.clone();
    for (n, v) in [("a_r", 90.0), ("a_g", 90.0), ("a_b", 90.0)] {
        grey.set_param(n, v);
    }
    assert!(h.state_mut().apply(Command::SetClipGen { id: ClipId(1), kind: Some(grey) }));
    h.step();
    let before = h.state().model.project().clone();
    press(&mut h);
    analysis_ends(&mut h);
    assert_eq!(h.state().model.project(), &before, "a picture with no screen changed the key");
    assert_eq!(refused(&h), tr(k::fx::key::NO_SCREEN));
    assert!(h.state_mut().apply(Command::SetClipGen { id: ClipId(1), kind: Some(green) }));
    h.step();

    // an edit while it runs: the result is of another project
    press(&mut h);
    assert!(h.state().analysis.open, "Analyze started nothing");
    assert!(h.state_mut().apply(Command::SetOpacity { id: ClipId(1), opacity: 0.5 }));
    let before = h.state().model.project().clone();
    analysis_ends(&mut h);
    assert_eq!(h.state().model.project(), &before, "a result over another project was applied");
    assert_eq!(refused(&h), tr(k::fx::key::CHANGED));

    // a row with a curve keeps it and is named
    let clip = h.state().model.clip(ClipId(1)).unwrap().clone();
    let mut auto = vec![Vec::new()];
    auto[0].push(kt_model::ParamCurve { param: "tolerance".into(), keys: vec![kt_model::AutoKey::at(kt_time::Tick(0), 33.0)], source: Default::default() });
    assert!(h.state_mut().apply(Command::SetFxAuto { id: ClipId(1), auto: auto.clone() }));
    h.step();
    press(&mut h);
    analysis_ends(&mut h);
    let now = h.state().model.clip(ClipId(1)).unwrap().clone();
    assert_eq!(now.fx_auto, auto, "the curve moved");
    assert_eq!(now.fx[0].get_param("tolerance"), clip.fx[0].get_param("tolerance"), "an animated row's base was set");
    assert!((now.fx[0].get_param("key_g").unwrap() - 178.0).abs() <= 2.0, "the colour was not set");
    let said = h.state().status.as_ref().map(|s| s.0.clone()).unwrap_or_default();
    let row = crate::widgets::param_label("tolerance");
    assert!(said.contains(row.trim_end_matches(':')), "the animated row is not named: {said:?}");

    // a track: its window has the same form; no event under the cursor is said, one is analyzed
    let v1 = h.state().model.project().track_at(kt_model::LaneKind::Video, 0).unwrap().id;
    let app = h.state_mut();
    assert!(app.apply_batch(vec![
        Command::SetOpacity { id: ClipId(1), opacity: 1.0 },
        Command::SetFx { id: ClipId(1), fx: vec![] },
        Command::SetFxAuto { id: ClipId(1), auto: vec![] },
        Command::SetTrackFx { id: v1, fx: vec![key()], bypass: vec![] },
    ]));
    app.fx_editors.clear();
    app.open_track_window(v1);
    let end = app.model.clip(ClipId(1)).unwrap();
    let past = kt_time::Tick(end.start.0 + end.duration.0 + 90_000);
    app.player.seek(past);
    h.step();
    h.step();
    press(&mut h);
    assert_eq!(refused(&h), tr(k::fx::key::NO_EVENT));
    assert!(!h.state().analysis.open, "a job with nothing to look at");
    h.state_mut().player.seek(kt_time::Tick(0));
    h.step();
    press(&mut h);
    assert!(h.state().analysis.open, "the track's Analyze started nothing");
    analysis_ends(&mut h);
    let t = h.state().model.project().track(v1).unwrap().fx[0].clone();
    assert!((t.get_param("key_g").unwrap() - 178.0).abs() <= 2.0, "the track's key was not set: {t:?}");

    // a morpher's patch: the same job by its slot
    let app = h.state_mut();
    assert!(app.apply(Command::SetTrackFx { id: v1, fx: vec![], bypass: vec![] }));
    let m = kt_model::MorpherEvent {
        id: kt_model::MorphId(70),
        lane: 0,
        start: kt_time::Tick(0),
        duration: kt_time::Tick(90_000),
        targets: Default::default(),
        patch: kt_model::MorphPatch { video_fx: vec![FxInstance::blur(2), key()], ..Default::default() },
        enabled: true,
        timed: true,
        strength: 1.0,
        fade_in: kt_time::Tick(0),
        fade_out: kt_time::Tick(0),
    };
    assert!(app.apply(Command::AddMorpher(m)));
    app.analyze_key(KeyOwner::Morph(kt_model::MorphId(70), 1));
    analysis_ends(&mut h);
    let found = |h: &egui_kittest::Harness<'static, crate::app::KtApp>, id: u64| {
        let ms = &h.state().model.project().morphers;
        let m = ms.iter().find(|m| m.id == kt_model::MorphId(id)).unwrap();
        let f = m.patch.video_fx.iter().find(|f| f.tag() == "greenscreen").unwrap();
        f.get_param("key_g").unwrap()
    };
    assert!((found(&h, 70) - 178.0).abs() <= 2.0, "the patch's key was not set: {}", found(&h, 70));
    // a layer above this one and the track's stage come after its key: neither is what it receives
    let mut above = h.state().model.project().morphers[0].clone();
    above.id = kt_model::MorphId(71);
    let duotone = || FxInstance::builtin("duotone");
    above.patch.video_fx = vec![duotone()];
    let mut own = h.state().model.project().morphers[0].clone();
    for f in &mut own.patch.video_fx {
        f.set_param("key_g", 9.0);
    }
    assert!(h.state_mut().apply_batch(vec![
        Command::AddMorpher(above),
        Command::SetMorpher(own),
        Command::SetTrackFx { id: v1, fx: vec![duotone()], bypass: vec![] },
    ]));
    h.state_mut().analyze_key(KeyOwner::Morph(kt_model::MorphId(70), 1));
    analysis_ends(&mut h);
    assert!((found(&h, 70) - 178.0).abs() <= 2.0, "a stage after the layer was looked through: {}", found(&h, 70));

    // an event above the layer covers the frame: its patch does not reach it
    let (top, under) = {
        let p = h.state().model.project();
        let mut over = p.clips.iter().find(|c| c.id == ClipId(1)).unwrap().clone();
        let mut red = over.r#gen.clone().unwrap();
        for (n, v) in [("a_r", 220.0), ("a_g", 20.0), ("a_b", 20.0), ("b_r", 220.0), ("b_g", 20.0), ("b_b", 20.0)] {
            red.set_param(n, v);
        }
        (over.id, over.lane, over.r#gen) = (ClipId(90), 0, Some(red));
        (over.fx, over.fx_bypass, over.fx_auto) = (vec![], vec![], vec![]);
        (over, p.clips.iter().find(|c| c.id == ClipId(1)).unwrap().start)
    };
    let app = h.state_mut();
    crate::layout_tests::edit_project(app, |p| {
        p.ensure_tracks(kt_model::LaneKind::Video, 2);
        let own = p.clips.edit_where(|c| c.id == ClipId(1)).unwrap();
        own.lane = 1;
        assert_eq!(own.start, under);
        p.clips.push(top.clone());
        // the layer's row between the two
        let row = |k: kt_model::LaneKind, n: usize| p.tracks.iter().filter(|t| t.kind == k).nth(n).unwrap().id;
        let (v, u, m) = (row(kt_model::LaneKind::Video, 0), row(kt_model::LaneKind::Video, 1), row(kt_model::LaneKind::Morph, 0));
        let at = |p: &kt_model::Project, id| p.tracks.iter().position(|t| t.id == id).unwrap();
        for (i, id) in [v, m, u].into_iter().enumerate() {
            let t = p.tracks.remove(at(p, id));
            p.tracks.insert(i, t);
        }
        for f in p.morphers.edit_all().flat_map(|m| &mut m.patch.video_fx) {
            f.set_param("key_g", 9.0);
        }
    });
    h.state_mut().push_project_to_player();
    h.state_mut().analyze_key(KeyOwner::Morph(kt_model::MorphId(70), 1));
    analysis_ends(&mut h);
    assert!((found(&h, 70) - 178.0).abs() <= 2.0, "an event above the layer was looked at: {}", found(&h, 70));
    let app = h.state_mut();
    crate::layout_tests::edit_project(app, |p| p.clips.retain(|c| c.id != ClipId(90)));

    // an event placed small: the black around it is no picture
    assert!(h.state_mut().apply_batch(vec![
        Command::RemoveMorpher { id: kt_model::MorphId(70) },
        Command::RemoveMorpher { id: kt_model::MorphId(71) },
        Command::SetTrackFx { id: v1, fx: vec![], bypass: vec![] },
        Command::SetFx { id: ClipId(1), fx: vec![FxInstance::geometry_zoom(0.15), key()] },
    ]));
    h.state_mut().analyze_key(KeyOwner::Clip(ClipId(1), 1));
    analysis_ends(&mut h);
    let k = h.state().model.clip(ClipId(1)).unwrap().fx[1].clone();
    assert!((k.get_param("key_g").unwrap() - 178.0).abs() <= 4.0, "a small picture's screen was not found: {k:?}");
}

/// t3566 (chroma-key-upgrade D6): the stage that draws a matte is nowhere to be picked — not in the
/// registry the picker, the library and the guide read, not by a search — and a project file that holds
/// one is refused by its name.
/// - **PATH** effects window → "+" → search "matte" → no such effect → File → Open a file that holds the
///   stage → an error naming the slot, the open project stays
#[test]
fn t3566_the_matte_view_is_nowhere_to_be_picked() {
    crate::plugins::install();
    let stage = || kt_model::FxInstance::plugin("matte_view").expect("the stage itself is installed");
    assert!(stage().is_internal());
    for e in crate::fx_registry::registry() {
        assert!(!e.template.is_internal(), "{} is offered", e.name);
        assert!(e.variants.iter().all(|v| !v.fx.is_internal()), "a variant of {} is offered", e.name);
    }
    let h = picker_harness(kt_model::ClipKind::Video, Some("matte"));
    let offered: Vec<String> = painted_texts(&h).into_iter().map(|t| t.src).filter(|s| s == "Matte view").collect();
    assert!(offered.is_empty(), "the picker found it");
    let mut p = h.state().model.project().clone();
    p.clips[0].fx = vec![stage()];
    let text = kt_model::project_file::to_text(&p, None);
    let e = crate::app::parse_project_text(std::path::Path::new("/nowhere/stage.ktren"), text).expect_err("a file with the stage opened");
    assert!(e.contains("matte_view"), "the refusal does not name the stage: {e}");
}

/// t3737 (found-defects 844, as t1671 holds the clock): a test does not count frames for something to
/// become true. A counted loop that steps the harness and leaves when its condition holds is a limit
/// nobody named: what another thread makes true is waited for by `layout_tests::step_until`. The list is
/// the loops whose steps are gestures the test makes itself (a wheel turn, a pointer row) or egui's own
/// animation.
#[test]
fn t3737_a_test_does_not_count_frames_for_a_condition() {
    const STEPS_ARE_THE_GESTURE: &[(&str, &str)] = &[
        // the pointer goes down the media bin's cards, row by row, until it leaves the panel
        ("layout_tests.rs", "let p = egui::pos2(g.left() + 30.0, g.top() + 20.0 + y as f32 * 12.0);"),
        // turns of the wheel until the row stands in the window (three helpers)
        ("layout_tests.rs", "if r.bottom() < 470.0 {"),
        ("layout_tests.rs", "let w = win(h)?;"),
        ("layout_tests.rs", "let texts = crate::reach_tests::painted_texts(h);"),
        // the curves editor's tab row (color-curves A.12): wheel turns until the tab
        // stands inside the row's own clip
        ("layout_tests.rs", "r.right() <= hi + 2.0"),
        ("reach_tests.rs", "if win(&h).shrink(24.0).contains_rect(h.get_by_label(wb).rect()) {"),
        // egui's smooth scroll comes to rest by the harness's own frame time
        ("layout_tests.rs", "&& (a.min - b.min).length() < 0.5"),
    ];
    let root = workspace_root();
    let mut files = Vec::new();
    collect_rs(&root.join("apps/kt-app/src"), &mut files);
    assert!(files.len() > 30, "the sources are not where they were: {}", files.len());
    let (mut bad, mut seen) = (Vec::new(), Vec::new());
    for f in files {
        let text = std::fs::read_to_string(root.join(&f)).unwrap();
        let text: String = text.lines().filter(|l| !l.trim_start().starts_with("//")).flat_map(|l| [l, "\n"]).collect();
        let name = std::path::Path::new(&f).file_name().unwrap().to_string_lossy().into_owned();
        let mut at = 0;
        while let Some(i) = text[at..].find("for ") {
            let from = at + i;
            at = from + 4;
            let Some(open) = text[from..].find('{').map(|o| from + o) else { break };
            let head = &text[from..open];
            if !head.contains(" in ") || !head.contains("..") || head.contains('\n') || head.contains(';') {
                continue;
            }
            let (mut depth, mut end) = (0usize, open);
            for (k, c) in text[open..].char_indices() {
                depth = if c == '{' { depth + 1 } else if c == '}' { depth.saturating_sub(1) } else { depth };
                if depth == 0 {
                    end = open + k;
                    break;
                }
            }
            let body = &text[open..end];
            if !body.contains(".step()") || !["break;", "return"].iter().any(|w| body.contains(w)) {
                continue;
            }
            match STEPS_ARE_THE_GESTURE.iter().find(|(n, w)| *n == name && body.contains(w)) {
                Some(e) => seen.push(*e),
                None => bad.push(format!("{name}: {} {}", head.trim(), body.split_whitespace().take(24).collect::<Vec<_>>().join(" "))),
            }
        }
    }
    assert!(bad.is_empty(), "frames are counted for a condition, use layout_tests::step_until:\n{}", bad.join("\n"));
    for e in STEPS_ARE_THE_GESTURE {
        assert!(seen.contains(e), "the list names a loop that is gone: {e:?}");
    }
}

// ---- preview-canvas-and-gizmos D3–D4: t3598 ----

/// A video event with `fx` in slot 0 at 0..2 s, its effects window open with the slot selected, the playhead
/// inside it (the scene of t3123).
fn handle_scene(fx: kt_model::FxInstance) -> egui_kittest::Harness<'static, crate::app::KtApp> {
    use kt_model::*;
    crate::plugins::install();
    let mut h = crate::layout_tests::harness();
    let app = h.state_mut();
    crate::layout_tests::edit_project(app, |p| {
        p.media.push(MediaRef::new(MediaId(1), "synth:ramp"));
        p.clips.push(ClipEvent {
            role: None, holds: Vec::new(),
        trackers: Vec::new(),
            r#gen: None,
            gen_auto: Vec::new(),
            gen_source: None,
            overrides: Vec::new(),
            geometry: Default::default(),
            geometry_pos: 0,
            geometry_auto: Vec::new(),
            id: ClipId(1),
            link_group: None,
            kind: ClipKind::Video,
            lane: 0,
            start: kt_time::Tick(0),
            duration: kt_time::Tick(180_000),
            source_in: kt_time::Tick(0),
            media: MediaId(1),
            gain_db: 0.0,
            reversed: false,
            fx: vec![fx],
            fx_bypass: vec![false],
            fx_auto: vec![vec![]],
            opacity: 1.0,
            fx_off: false,
            masks: Default::default(),
            fx_in: Vec::new(),
        });
    });
    app.push_project_to_player();
    app.open_fx_editor(ClipId(1));
    if let Some(ed) = app.fx_editors.first_mut() {
        ed.selected.insert(ClipId(1), crate::widgets::ChainSel::Fx(0));
    }
    app.player.seek(kt_time::Tick(45_000));
    for _ in 0..4 {
        h.step();
    }
    h
}

/// Drag from `from` along `path` (screen points), one frame a point; the press and the release are events.
fn handle_drag(h: &mut egui_kittest::Harness<'static, crate::app::KtApp>, from: egui::Pos2, path: &[egui::Pos2]) {
    h.hover_at(from);
    h.step();
    h.event(egui::Event::PointerButton { pos: from, button: egui::PointerButton::Primary, pressed: true, modifiers: egui::Modifiers::NONE });
    h.step();
    for p in path {
        h.hover_at(*p);
        h.step();
    }
    let end = *path.last().unwrap_or(&from);
    h.event(egui::Event::PointerButton { pos: end, button: egui::PointerButton::Primary, pressed: false, modifiers: egui::Modifiers::NONE });
    h.step();
    h.step();
}

fn probe(name: &str) -> egui::Rect {
    crate::widgets::field_probe::rect_of(name).unwrap_or_else(|| panic!("no handle {name} on the preview"))
}

/// Test t3598 (preview-canvas-and-gizmos, the owner's B9: "no proper control of an effect in the preview"): the
/// Twirl's ring and dial, the dial turned twice past a full circle; the Corner Pin's four corners onto a quad; a
/// track's Vignette from the track's window, both rings. Each drag is one undo step; nothing during playback.
#[test]
fn t3598_twirl_corner_pin_and_a_track_vignette_by_their_handles() {
    if crate::layout_tests::no_device() {
        return;
    }
    use kt_model::FxInstance;
    crate::plugins::install();
    // --- the Twirl
    let mut h = handle_scene(FxInstance::builtin("twirl"));
    let param = |h: &egui_kittest::Harness<'static, crate::app::KtApp>, n: &str| {
        h.state().model.clip(kt_model::ClipId(1)).unwrap().fx[0].get_param(n).unwrap()
    };
    let img = h.state().preview_img_rect;
    let ring = probe("fx.handle.radius.radius").center();
    assert!((ring.y - img.center().y).abs() < 2.0 && ring.x > img.center().x, "the ring's knob stands right of the centre: {ring:?}");
    let (r0, depth) = (param(&h, "radius"), h.state().model.undo_depth());
    let out = ring + egui::vec2(img.width() * 0.08, 0.0);
    handle_drag(&mut h, ring, &[ring + egui::vec2(4.0, 0.0), out]);
    let r1 = param(&h, "radius");
    assert!(r1 > r0 + 0.05, "the ring dragged outward did not widen the radius: {r0} → {r1}");
    assert_eq!(h.state().model.undo_depth(), depth + 1, "the ring's drag is one undo step");
    // the dial round twice, clockwise
    let tip = probe("fx.handle.angle.angle").center();
    let c = img.center();
    let arm = (tip - c).length();
    let a0 = param(&h, "angle");
    let start = (tip - c).angle();
    let path: Vec<egui::Pos2> = (1..=48)
        .map(|k| {
            let a = start + k as f32 / 48.0 * 2.0 * std::f32::consts::TAU;
            c + egui::vec2(a.cos(), a.sin()) * arm
        })
        .collect();
    handle_drag(&mut h, tip, &path);
    let a1 = param(&h, "angle");
    assert!(a1 - a0 > 600.0 || a1 >= 719.0, "two turns of the dial did not read past 360°: {a0} → {a1}");
    assert_eq!(h.state().model.undo_depth(), depth + 2, "the dial's drag is one undo step");
    // nothing during playback
    h.state_mut().player.transport.set_playing(true);
    crate::widgets::field_probe::forget("fx.handle.angle.angle");
    h.step();
    h.step();
    assert!(crate::widgets::field_probe::rect_of("fx.handle.angle.angle").is_none(), "a handle covers the picture during playback");
    h.state_mut().player.transport.set_playing(false);

    // --- the Corner Pin: each corner onto a point of a quad
    let mut h = handle_scene(FxInstance::builtin("corner_pin"));
    // at Fit the corners sit on the preview's edge, the top ones under the window's drag strip: the preview is
    // zoomed out so they stand on the grey, as a person does it
    h.state_mut().viewer2d = crate::viewer::Viewer2d::at(crate::viewer::Zoom::Pct(25));
    h.step();
    h.step();
    let img = h.state().preview_img_rect;
    let want = [(0.1, 0.15), (0.85, 0.05), (0.2, 0.9), (0.95, 0.8)];
    let depth = h.state().model.undo_depth();
    for (k, (row, (wx, wy))) in ["x0", "x1", "x2", "x3"].iter().zip(want).enumerate() {
        let from = probe(&format!("fx.handle.quad.{row}")).center();
        let to = img.min + img.size() * egui::vec2(wx as f32, wy as f32);
        handle_drag(&mut h, from, &[from + (to - from) * 0.1, from + (to - from) * 0.6, to]);
        let ry = format!("y{}", &row[1..]);
        let (x, y) = (param(&h, row), param(&h, &ry));
        assert!((x - wx).abs() < 0.02 && (y - wy).abs() < 0.02, "corner {row} is at ({x}, {y}), dragged to ({wx}, {wy})");
        assert_eq!(h.state().model.undo_depth(), depth + k + 1, "corner {row}'s drag is one undo step");
    }

    // --- a Vignette on the video track, from the track's window
    let mut h = handle_scene(FxInstance::builtin("color_grade"));
    let track = {
        let app = h.state_mut();
        let t = app.model.project().tracks.iter().find(|t| t.kind == kt_model::LaneKind::Video).expect("a video track").clone();
        let mut fx = t.fx.clone();
        fx.push(FxInstance::builtin("vignette"));
        let mut bypass = t.fx_bypass.clone();
        bypass.push(false);
        assert!(app.apply(kt_model::Command::SetTrackFx { id: t.id, fx, bypass }));
        app.fx_editors.clear();
        app.open_track_window(t.id);
        if let Some(w) = app.track_win.as_mut() {
            w.selected = crate::widgets::ChainSel::Fx(t.fx.len());
        }
        t.id
    };
    for _ in 0..3 {
        h.step();
    }
    let tparam = |h: &egui_kittest::Harness<'static, crate::app::KtApp>, n: &str| {
        h.state().model.project().track(track).unwrap().fx.last().unwrap().get_param(n).unwrap()
    };
    let img = h.state().preview_img_rect;
    let (r0, s0, depth) = (tparam(&h, "radius"), tparam(&h, "softness"), h.state().model.undo_depth());
    let from = probe("fx.handle.radius.radius").center();
    handle_drag(&mut h, from, &[from - egui::vec2(4.0, 0.0), from - egui::vec2(img.width() * 0.1, 0.0)]);
    let r1 = tparam(&h, "radius");
    assert!(r1 < r0 - 0.05, "the track's radius ring dragged inward did not shrink: {r0} → {r1}");
    // the softness ring runs past the picture: zoomed out, it stands on the grey; the canvas is moved left, out
    // from under the track window, as a person pans it
    h.state_mut().viewer2d = crate::viewer::Viewer2d::at(crate::viewer::Zoom::Pct(25));
    h.state_mut().viewer2d.set_pan(egui::vec2(-420.0, 0.0));
    for _ in 0..3 {
        h.step();
    }
    let img = h.state().preview_img_rect;
    let from = probe("fx.handle.radius.softness").center();
    assert!(
        h.state().preview_rect.contains(from) && h.ctx.layer_id_at(from).is_some_and(|l| l.order == egui::Order::Background),
        "scene: the softness knob is on the preview, under no window: {from:?}"
    );
    let out = (from - img.center()).normalized() * img.width() * 0.08;
    handle_drag(&mut h, from, &[from + out * 0.1, from + out]);
    let s1 = tparam(&h, "softness");
    assert!(s1 > s0 + 0.03, "the softness ring dragged outward did not widen: {s0} → {s1}");
    assert_eq!(h.state().model.undo_depth(), depth + 2, "each ring's drag is one undo step");
}

// ---- marker-kinds: t4403 ----

/// Right click at `pos` (the ruler's marker flag), then a click on the menu row a probe names.
fn marker_menu_pick(h: &mut egui_kittest::Harness<'static, crate::app::KtApp>, pos: egui::Pos2, path: &[&str]) {
    h.hover_at(pos);
    h.step();
    for pressed in [true, false] {
        h.event(egui::Event::PointerButton { pos, button: egui::PointerButton::Secondary, pressed, modifiers: egui::Modifiers::NONE });
    }
    h.step();
    h.step();
    for (i, name) in path.iter().enumerate() {
        crate::widgets::field_probe::forget(name);
        h.step();
        let r = crate::widgets::field_probe::rect_of(name).unwrap_or_else(|| panic!("no {name} in the marker's menu"));
        if i + 1 < path.len() {
            h.hover_at(r.center());
            h.step();
            h.step();
        } else {
            h.drag_at(r.center());
            h.step();
            h.drop_at(r.center());
            h.step();
            h.step();
        }
    }
}

/// Test t4403 (marker-kinds, the owner's G18: "Marker kind «Глава» (rec.)"): the person turns his marker into a
/// Chapter from its menu and keeps a check's finding as his own; the first is drawn as a pennant, the second as his
/// flag; each is one undo step, and two Ctrl+Z bring both back.
#[test]
fn t4403_a_kind_is_chosen_by_mouse() {
    use kt_model::MarkerKind;
    let mut h = crate::layout_tests::harness_marker_kinds();
    let geom = h.state().tl_geom.clone().expect("geometry");
    let flag = |t: i64| egui::pos2(geom.tick_to_x(t), geom.rect.top() + crate::timeline::RULER_H - 6.0);
    let kind_at = |h: &egui_kittest::Harness<'static, crate::app::KtApp>, t: i64| {
        h.state().model.project().markers.iter().find(|m| m.t.0 == t).map(|m| m.kind.clone())
    };
    let depth = h.state().model.undo_depth();

    // right click a marker's flag → Kind › Chapter
    marker_menu_pick(&mut h, flag(30_000), &["tl.marker_kind", "tl.marker_kind.chapter"]);
    assert_eq!(kind_at(&h, 30_000), Some(MarkerKind::Chapter), "Kind › Chapter did not make a chapter");
    assert_eq!(h.state().model.undo_depth(), depth + 1, "the kind is one undo step");
    crate::widgets::field_probe::forget("tl.marker.chapters.30000");
    h.step();
    assert!(crate::widgets::field_probe::rect_of("tl.marker.chapters.30000").is_some(), "the chapter is not drawn as a pennant");

    // a check's finding has no Kind menu, it is kept as mine
    marker_menu_pick(&mut h, flag(170_000), &["tl.marker_keep"]);
    assert_eq!(kind_at(&h, 170_000), Some(MarkerKind::Mine), "Keep as mine did not make it the person's");
    assert_eq!(h.state().model.undo_depth(), depth + 2);
    assert_eq!(h.state().model.project().markers.iter().find(|m| m.t.0 == 170_000).map(|m| m.note.as_str()), Some("black 1 s"), "keeping it lost the finding's note");

    // Ctrl+Z twice: both as before
    h.state_mut().undo();
    h.state_mut().undo();
    h.step();
    assert!(matches!(kind_at(&h, 170_000), Some(MarkerKind::Check { .. })), "undo did not give the finding back");
    assert_eq!(kind_at(&h, 30_000), Some(MarkerKind::Mine), "undo did not give the person's flag back");

    // a finding's menu removes every marker of its run, never the person's
    let mine = h.state().model.project().markers.iter().filter(|m| !m.kind.is_programs()).count();
    marker_menu_pick(&mut h, flag(170_000), &["tl.marker_clear_run"]);
    assert!(h.state().model.project().markers.iter().all(|m| !m.kind.is_programs()), "the run's markers stayed");
    assert_eq!(h.state().model.project().markers.len(), mine, "removing the run's markers took the person's");
}

// ---- picture-check: t3910, t4405 ----

/// A click on a published place, from where the person acts.
fn press_place(h: &mut egui_kittest::Harness<'static, crate::app::KtApp>, name: &str) {
    crate::widgets::field_probe::forget(name);
    h.step();
    h.step();
    let r = crate::widgets::field_probe::rect_of(name).unwrap_or_else(|| panic!("{name} is not on screen"));
    h.hover_at(r.center());
    h.step();
    h.drag_at(r.center());
    h.step();
    h.drop_at(r.center());
    h.step();
    h.step();
}

fn check_markers(h: &egui_kittest::Harness<'static, crate::app::KtApp>, id: &str) -> Vec<(i64, i64)> {
    h.state()
        .model
        .project()
        .markers
        .iter()
        .filter(|m| m.kind == kt_model::MarkerKind::Check { check: id.into() })
        .map(|m| (m.t.0, m.duration.0))
        .collect()
}

/// Test t3910 (picture-check D1, D3, the owner's T15): Edit › Check the edit lists a one-frame leftover after a cut
/// and the gaps in the Diagnostics window's Edit check section; a click on the leftover's row puts the playhead on it
/// and selects it; "Mark all" puts the findings on the ruler as their checks' markers in one undo step; Undo takes
/// them all back; the person's own marker is never touched.
#[test]
fn t3910_check_the_edit_finds_marks_and_undoes() {
    use kt_model::*;
    let (mut h, _) = crate::layout_tests::harness_three_clips_dt(Some(0.02));
    {
        let app = h.state_mut();
        // a one-frame leftover right after the second event (the harness's project is at 30 fps)
        let mut p = app.model.project().clone();
        let mut left = p.clips.iter().find(|c| c.id == ClipId(2)).cloned().expect("the second event");
        left.id = ClipId(9);
        left.start = kt_time::Tick(150_000);
        left.duration = kt_time::Tick(3_000);
        p.clips.push(left);
        p.markers.push(Marker::named(kt_time::Tick(10_000), "mine"));
        app.model = kt_model::TimelineModel::new(p);
        app.perf.diag_open = false;
    }
    h.step();
    press_place(&mut h, "menu.edit");
    press_place(&mut h, "menu.edit.check");
    assert!(h.state().perf.diag_open && h.state().edit_check_open, "Check the edit did not open the Edit check section");
    h.step();
    let rows = h.state_mut().edit_check_rows();
    let got: Vec<(&str, i64, i64)> = rows.iter().map(|r| (r.check, r.start.0, r.end.0)).collect();
    assert_eq!(
        got,
        vec![("gaps", 50_000, 100_000), ("flash_frames", 150_000, 153_000), ("gaps", 153_000, 200_000)],
        "the edit check's list"
    );
    assert!(rows[1].text.contains('1'), "the flash row does not count its frame: {:?}", rows[1].text);
    // the leftover's row: the playhead on it, the leftover selected
    press_place(&mut h, "diag.edit_found.1");
    assert_eq!(h.state().player.transport.playhead().0 / 15, 150_000 / 15, "the row did not move the playhead to the leftover");
    assert!(h.state().selected.contains(&ClipId(9)), "the row did not select the leftover");
    // Mark all: one undo step, the person's marker untouched
    let depth = h.state().model.undo_depth();
    press_place(&mut h, "diag.edit_found.mark_all");
    assert_eq!(check_markers(&h, "flash_frames"), vec![(150_000, 3_000)], "the flash is not marked");
    assert_eq!(check_markers(&h, "gaps"), vec![(50_000, 50_000), (153_000, 47_000)], "the gaps are not marked");
    assert_eq!(h.state().model.undo_depth(), depth + 1, "Mark all is one undo step");
    assert!(h.state().model.project().markers.iter().any(|m| m.name == "mine" && m.kind.is_mine()), "the person's marker changed");
    h.state_mut().undo();
    h.step();
    assert!(check_markers(&h, "flash_frames").is_empty() && check_markers(&h, "gaps").is_empty(), "one Undo did not take the marks back");

    // a file goes missing and comes back with no edit: the list follows (its cache is keyed by the missing set)
    let rev = h.state().model.revision();
    h.state_mut().placeholder_media.insert(MediaId(1));
    let missing = h.state_mut().edit_check_rows().iter().filter(|r| r.check == "missing_media").count();
    assert!(missing > 0, "a missing file is not listed");
    h.state_mut().placeholder_media.remove(&MediaId(1));
    let missing = h.state_mut().edit_check_rows().iter().filter(|r| r.check == "missing_media").count();
    assert_eq!(missing, 0, "a file that came back is still listed as missing");
    assert_eq!(h.state().model.revision(), rev, "scene: nothing was edited");
}

/// Test t4405 (picture-check D6, the owner's G6: "every check needs its own tick in the render, like a
/// compliance section"): the render window's Compliance card has a switch per check; flashing and levels unticked are
/// off for the export and stay off; a render's black spans marked, a second render with one black span less leaves
/// one marker less, and the person's marker stays.
#[test]
fn t4405_two_checks_off_one_marked_twice() {
    use kt_engine::picture::{PictureFinding, PictureReport, PictureSpan};
    let (mut h, _) = crate::layout_tests::harness_three_clips_dt(Some(0.02));
    {
        let app = h.state_mut();
        app.workspace.compliance_off.clear();
        let mut p = app.model.project().clone();
        p.markers.push(kt_model::Marker::named(kt_time::Tick(10_000), "mine"));
        app.model = kt_model::TimelineModel::new(p);
        app.render_setup.open = true;
    }
    h.step();
    for id in ["flashing", "levels"] {
        // the card stands under the others: the window's body is scrolled to it, as a person does
        let name = format!("render.check.{id}");
        let deadline = kt_time::test_deadline();
        let in_view = |n: &str| match (crate::widgets::field_probe::rect_of(n), crate::widgets::field_probe::rect_of("win.render")) {
            (Some(r), Some(w)) => r.bottom() < w.bottom() - 40.0,
            _ => false,
        };
        h.step();
        while !in_view(&name) {
            assert!(std::time::Instant::now() < deadline, "{name} never came into view");
            if let Some(w) = crate::widgets::field_probe::rect_of("win.render") {
                h.hover_at(w.center());
                h.event(egui::Event::MouseWheel { unit: egui::MouseWheelUnit::Point, delta: egui::vec2(0.0, -120.0), modifiers: egui::Modifiers::NONE, phase: egui::TouchPhase::Move });
            }
            h.step();
        }
        // the wheel scrolls smoothly: the card stands still before it is pressed
        let mut last = crate::widgets::field_probe::rect_of(&name);
        h.step();
        while crate::widgets::field_probe::rect_of(&name) != last {
            assert!(std::time::Instant::now() < deadline, "{name} never stood still");
            last = crate::widgets::field_probe::rect_of(&name);
            h.step();
        }
        press_place(&mut h, &name);
    }
    let checks = h.state().picture_checks();
    assert!(!checks.flashing && !checks.levels && checks.black && checks.frozen, "the switches did not turn the two off: {checks:?}");
    assert_eq!(h.state().workspace.compliance_off, vec!["flashing".to_string(), "levels".to_string()], "the choice is not remembered");

    // a finished render: two black spans, marked
    let finish = |h: &mut egui_kittest::Harness<'static, crate::app::KtApp>, spans: Vec<(u64, u64)>| {
        let app = h.state_mut();
        app.render_setup.open = false;
        crate::layout_tests::scripted_render(app);
        app.render_found = None;
        let stats = kt_engine::export::ExportStats {
            picture: PictureReport {
                measured: true,
                spans: spans.into_iter().map(|(from, to)| PictureSpan { what: PictureFinding::Black, from, to, value: 0.0 }).collect(),
            },
            ..Default::default()
        };
        app.render_job.as_mut().unwrap().on_result(Ok(stats));
        for _ in 0..3 {
            h.step();
        }
    };
    finish(&mut h, vec![(0, 20), (60, 80)]);
    press_place(&mut h, "render.found.mark.black");
    assert_eq!(check_markers(&h, "black"), vec![(0, 60_000), (180_000, 60_000)], "the black spans are not marked");
    // a second render with one black span less
    h.state_mut().render_job = None;
    finish(&mut h, vec![(60, 80)]);
    press_place(&mut h, "render.found.mark.black");
    assert_eq!(check_markers(&h, "black"), vec![(180_000, 60_000)], "the second run did not replace the first's markers");
    assert!(h.state().model.project().markers.iter().any(|m| m.name == "mine" && m.kind.is_mine()), "the person's marker changed");
}

pub(crate) use crate::window_shell::DETACHABLE;

/// The input of a detached window's own pass on the program's one context (its viewport and the main one known).
pub(crate) fn child_input(window: egui::Id, size: egui::Vec2) -> egui::RawInput {
    let vid = crate::window_shell::viewport_of(window);
    let mut raw = egui::RawInput {
        viewport_id: vid,
        screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
        ..Default::default()
    };
    raw.viewports.insert(egui::ViewportId::ROOT, Default::default());
    raw.viewports.insert(vid, Default::default());
    raw
}

/// One pass of a detached window, as its OS window runs it: its own context, its own input (detached-windows D1).
fn child_pass(app: &mut crate::app::KtApp, ctx: &egui::Context, id: egui::Id, events: Vec<egui::Event>) {
    let raw = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(900.0, 700.0))),
        events,
        ..Default::default()
    };
    ctx.run_ui(raw, |ui| app.draw_detached(ui, id, "fx")).textures_delta.clear();
}

/// Test t3901 (detached-windows D1, D3): the windows the owner named (Q66 a) and only they can stand outside — no
/// question does; an effects window's detach button puts it out and its placement is kept per machine; its own
/// pass draws it alone, in the whole OS window, with its title row; its dock button and Esc are heard there, its hint
/// stands in the main status line (H4) and its buttons stay put from pass to pass (H5). No button detaches it: dragged
/// by its title out of the main window, it stands outside (the owner's H3).
/// - **PATH** double-click an event → the effects window → drag its title within the main window: it moves → drag its
///   title past the main window's edge → the window stands as a window of its own → its body is the effects window's,
///   its title row has the dock button and the cross → click the dock button → it is back inside → out again, Esc in
///   it → it closes
#[test]
fn t3901_a_tool_window_stands_outside_and_comes_back() {
    use kt_model::*;
    // the sites: the owner's list, every one a registry window, no question among them
    let dir = workspace_root().join("apps/kt-app/src");
    let mut found: Vec<String> = Vec::new();
    for e in std::fs::read_dir(&dir).expect("kt-app sources").flatten() {
        let name = e.file_name().to_string_lossy().to_string();
        if !name.ends_with(".rs") || name.ends_with("_tests.rs") || name == "window_shell.rs" {
            continue;
        }
        let src = strip_comments(&std::fs::read_to_string(e.path()).expect("file"));
        for part in src.split(".detachable(\"").skip(1) {
            found.push(part.split('"').next().unwrap_or_default().to_string());
        }
    }
    found.sort();
    let mut want: Vec<String> = DETACHABLE.iter().map(|s| s.to_string()).collect();
    want.sort();
    assert_eq!(found, want, "the windows that may stand outside are the owner's Q66 (a)");
    for k in DETACHABLE {
        assert!(WINDOWS.iter().any(|(w, _)| w == k), "“{k}” is no registry window");
    }
    for q in ["kt_ask", "kt_recovery", "seq_name", "paste_names", "preset_save", "pub_name", "env_fit"] {
        assert!(!DETACHABLE.contains(&q), "the question “{q}” must stay over the main window");
    }

    crate::plugins::install();
    crate::i18n::set_lang(crate::i18n::Lang::En);
    let mut h = crate::layout_tests::harness();
    let app = h.state_mut();
    let mut p = app.model.project().clone();
    p.media.push(MediaRef::new(MediaId(1), "synth:ramp"));
    let mut c = crate::node_editor_tests::clip(1, ClipKind::Video, vec![FxInstance::blur(3)]);
    c.link_group = None;
    c.fx_bypass = vec![false];
    p.clips.push(c);
    p.validate().unwrap();
    app.model = kt_model::TimelineModel::new(p);
    app.open_fx_editor(ClipId(1));
    h.step();
    h.step();
    assert!(!crate::window_shell::placement(&h.ctx, "fx").on, "scene: the window starts inside");
    let win = crate::widgets::field_probe::rect_of("win.fx").expect("the effects window");
    // no button detaches (H3): there is none in the title row
    assert!(crate::widgets::field_probe::rect_of("win.detach").is_none(), "a detach button is still in the title row");
    // the title dragged inside the main window only moves the window
    let title = egui::pos2(win.left() + 60.0, win.top() + 10.0);
    let screen = h.ctx.content_rect();
    let drag = |h: &mut egui_kittest::Harness<'static, crate::app::KtApp>, title: egui::Pos2, to: egui::Pos2| {
        h.hover_at(title);
        h.step();
        h.event(egui::Event::PointerButton { pos: title, button: egui::PointerButton::Primary, pressed: true, modifiers: egui::Modifiers::NONE });
        h.step();
        h.event(egui::Event::PointerMoved(title + egui::vec2(8.0, 8.0)));
        h.step();
        for i in 1..=6 {
            h.event(egui::Event::PointerMoved(title + (to - title) * (i as f32 / 6.0)));
            h.step();
        }
        h.event(egui::Event::PointerButton { pos: to, button: egui::PointerButton::Primary, pressed: false, modifiers: egui::Modifiers::NONE });
        h.step();
        h.step();
    };
    drag(&mut h, title, title + egui::vec2(120.0, 60.0));
    assert!(!crate::window_shell::placement(&h.ctx, "fx").on, "a drag inside the main window put the window out");
    // dragged out of the main window, it stands outside
    let win = crate::widgets::field_probe::rect_of("win.fx").expect("the effects window");
    let title = egui::pos2(win.left() + 60.0, win.top() + 10.0);
    drag(&mut h, title, egui::pos2(screen.right() + 80.0, win.top() + 10.0));
    let out = crate::window_shell::placement(&h.ctx, "fx");
    assert!(out.on, "a window dragged out of the main window did not stand outside");
    assert!(out.size.is_some_and(|s| s[0] > 100.0), "the window's size was not kept: {out:?}");

    // its own pass: the effects window alone, in the whole OS window
    let id = egui::Id::new(("fx", ClipId(1)));
    let child = egui::Context::default();
    crate::window_shell::set_placement(&child, "fx", |p| p.on = true);
    crate::widgets::field_probe::clear_seen();
    child_pass(h.state_mut(), &child, id, vec![]);
    child_pass(h.state_mut(), &child, id, vec![]);
    // its buttons stand still from pass to pass and inside the window (H5: they slid past its edge and back)
    let mut seen = Vec::new();
    for _ in 0..4 {
        child_pass(h.state_mut(), &child, id, vec![]);
        seen.push(crate::widgets::field_probe::rect_of("fx.done").expect("the Done button"));
    }
    assert!(seen.windows(2).all(|w| w[0] == w[1]), "the detached window's buttons moved from pass to pass: {seen:?}");
    assert!(seen[0].bottom() <= 700.0, "the detached window's buttons stand past its bottom: {:?}", seen[0]);
    let whole = crate::widgets::field_probe::rect_of("out.fx").expect("the OS window's pass drew the effects window");
    assert_eq!(whole.size(), egui::vec2(900.0, 700.0), "the window does not fill its OS window");
    let body = crate::widgets::field_probe::rect_of("win.fx").expect("its body");
    assert!(body.width() > 800.0 && body.height() > 600.0, "the body does not fill the OS window: {body:?}");
    assert!(crate::widgets::field_probe::rect_of("win.out_close").is_some(), "no cross in the title row");
    // the dock button, in the same pass's title row
    let dock = crate::widgets::field_probe::rect_of("win.dock").expect("the dock button");
    let click = |at: egui::Pos2| {
        vec![
            egui::Event::PointerMoved(at),
            egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed: true, modifiers: egui::Modifiers::NONE },
            egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed: false, modifiers: egui::Modifiers::NONE },
        ]
    };
    // its hint stands in the main status line (H4): the pointer over its dock button, then a main frame
    child_pass(h.state_mut(), &child, id, vec![egui::Event::PointerMoved(dock.center())]);
    child_pass(h.state_mut(), &child, id, vec![]);
    h.step();
    let want = crate::i18n::tr(crate::i18n::k::win::DOCK);
    assert_eq!(h.state().status_line_shown.0, want, "the detached window's hint is not in the main status line");
    let mut ev = click(dock.center()).into_iter();
    for e in [ev.next(), ev.next(), ev.next()].into_iter().flatten() {
        child_pass(h.state_mut(), &child, id, vec![e]);
    }
    child_pass(h.state_mut(), &child, id, vec![]);
    assert!(!crate::window_shell::placement(&child, "fx").on, "the dock button did not bring the window back");
    // Esc in its OS window closes it, as inside
    child_pass(h.state_mut(), &child, id, vec![egui::Event::Key {
        key: egui::Key::Escape,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: egui::Modifiers::NONE,
    }]);
    assert!(h.state().fx_editors.iter().all(|e| !e.open), "Esc in the detached window did not close it");
}

/// Test t3901b (detached-windows, spec-features' review): a gesture begun in one window is ended only by that window's
/// passes. egui's focus is per viewport: a detached window's pass saw its own (none) and ended the main window's
/// gesture on every keystroke, so a track name typed with a detached window open became one undo step per letter.
/// A detached window's pass leaves the other windows' state as it was.
/// - **PATH** the effects window stands outside → open a track's window in the main window → type three letters into
///   its name → Ctrl+Z → the whole name goes at once
#[test]
fn t3901b_a_detached_window_ends_no_gesture_of_the_main_window() {
    use kt_model::*;
    crate::plugins::install();
    crate::i18n::set_lang(crate::i18n::Lang::En);
    let mut h = crate::layout_tests::harness();
    let app = h.state_mut();
    let mut p = app.model.project().clone();
    p.media.push(MediaRef::new(MediaId(1), "synth:ramp"));
    let mut c = crate::node_editor_tests::clip(1, ClipKind::Video, vec![FxInstance::blur(3)]);
    c.link_group = None;
    c.fx_bypass = vec![false];
    p.clips.push(c);
    p.validate().unwrap();
    app.model = kt_model::TimelineModel::new(p);
    app.open_fx_editor(ClipId(1));
    let tid = app.model.project().track_at(LaneKind::Video, 0).unwrap().id;
    app.open_track_window(tid);
    app.notices_open = true;
    app.search_open = true;
    h.step();
    h.step();
    let fx = egui::Id::new(("fx", ClipId(1)));
    let child = |h: &mut egui_kittest::Harness<'static, crate::app::KtApp>| {
        // the detached window's pass on the program's one context, as its OS window runs it
        let raw = child_input(fx, egui::vec2(700.0, 500.0));
        let ctx = h.ctx.clone();
        ctx.run_ui(raw, |ui| h.state_mut().draw_detached(ui, fx, "fx")).textures_delta.clear();
    };
    // the other windows as the main window left them
    let state = |h: &egui_kittest::Harness<'static, crate::app::KtApp>| {
        let a = h.state();
        (a.model.revision(), a.notices_open, a.search_open, a.fx_editors.len(), a.track_win.is_some())
    };
    let before = state(&h);
    child(&mut h);
    child(&mut h);
    assert_eq!(state(&h), before, "a detached window's pass changed the state of the other windows");

    let depth = h.state().model.undo_depth();
    for ch in ["a", "b", "c"] {
        h.event(egui::Event::Text(ch.into()));
        h.step();
        child(&mut h);
        h.step();
    }
    let name = h.state().model.project().tracks.iter().find(|t| t.id == tid).map(|t| t.props().name.clone()).unwrap_or_default();
    assert!(name.ends_with("abc"), "scene: the name field did not take the letters: “{name}”");
    assert_eq!(h.state().model.undo_depth(), depth + 1, "the typed name is not one undo step with a detached window open");
}

/// Test t3901c (detached-windows, the owner's H2, H6, H7): two effects windows out stand at their own places — the
/// second a step below the first, and moving one does not move the other; a window standing over the main window
/// stays outside; Reset window positions brings every window back inside and forgets their places.
/// - **PATH** two events' effects windows dragged out → the second opens a step below the first → move the first over
///   the main window → it stays a window of its own, the second stays where it was → View › Reset window positions →
///   both are back inside
#[test]
fn t3901c_detached_windows_keep_their_own_places_and_reset() {
    use kt_model::*;
    crate::plugins::install();
    crate::i18n::set_lang(crate::i18n::Lang::En);
    let mut h = crate::layout_tests::harness();
    let app = h.state_mut();
    let mut p = app.model.project().clone();
    p.media.push(MediaRef::new(MediaId(1), "synth:ramp"));
    for (id, lane) in [(1, 0), (2, 1)] {
        let mut c = crate::node_editor_tests::clip(id, ClipKind::Video, vec![FxInstance::blur(3)]);
        (c.link_group, c.lane) = (None, lane);
        c.fx_bypass = vec![false];
        p.clips.push(c);
    }
    p.ensure_tracks(LaneKind::Video, 2);
    p.validate().unwrap();
    app.model = kt_model::TimelineModel::new(p);
    app.open_fx_editor(ClipId(1));
    app.open_fx_editor(ClipId(2));
    crate::window_shell::set_placement(&h.ctx, "fx", |p| {
        p.on = true;
        p.pos = Some([400.0, 300.0]);
        p.size = Some([500.0, 400.0]);
    });
    crate::window_shell::testing_host(true);
    h.step();
    h.step();
    let (a, b) = (egui::Id::new(("fx", ClipId(1))), egui::Id::new(("fx", ClipId(2))));
    let (pa, pb) = (crate::window_shell::window_place(&h.ctx, a).0, crate::window_shell::window_place(&h.ctx, b).0);
    assert!(pa.is_some() && pb.is_some() && pa != pb, "the two windows share one place: {pa:?} {pb:?}");
    // the first moved by the system over the main window: its own pass reads its new place
    let mut raw = child_input(a, egui::vec2(500.0, 400.0));
    let info = raw.viewports.entry(crate::window_shell::viewport_of(a)).or_default();
    info.outer_rect = Some(egui::Rect::from_min_size(egui::pos2(120.0, 120.0), egui::vec2(500.0, 400.0)));
    info.inner_rect = info.outer_rect;
    raw.viewports.entry(egui::ViewportId::ROOT).or_default().outer_rect = Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1600.0, 1000.0)));
    let ctx = h.ctx.clone();
    for _ in 0..2 {
        ctx.run_ui(raw.clone(), |ui| h.state_mut().draw_detached(ui, a, "fx")).textures_delta.clear();
    }
    h.step();
    assert_eq!(crate::window_shell::window_place(&h.ctx, a).0, Some([120.0, 120.0]), "the first window's own place was not kept");
    assert_eq!(crate::window_shell::window_place(&h.ctx, b).0, pb, "moving the first window moved the second");
    assert!(crate::window_shell::placement(&h.ctx, "fx").on, "a window standing over the main window fell back inside");
    // reset: everything inside, every place forgotten
    crate::window_shell::reset_places(&h.ctx);
    h.step();
    assert!(!crate::window_shell::placement(&h.ctx, "fx").on, "Reset left the effects windows outside");
    assert_eq!(crate::window_shell::window_place(&h.ctx, a), (None, None), "Reset kept a window's place");
    // its OS window lives until the next main pass: a pass of it then must not write it back out (the live run's loop)
    for _ in 0..2 {
        ctx.run_ui(raw.clone(), |ui| h.state_mut().draw_detached(ui, a, "fx")).textures_delta.clear();
    }
    h.step();
    assert_ne!(crate::window_shell::window_out(&h.ctx, a), Some(true), "a late pass of the reset window put it back outside");
    crate::window_shell::testing_host(false);
}

/// Test t3755 (UI checklist item 32, the owner's H14 of kkt-26.12.05: "the persistance cache control when As in the
/// preview is picked - WAY TOO long … why are there so few entries? like why is there no 1/16?"): the persistent
/// cache switch beside the preview quality stays short at every choice in every language, and its list has every step
/// the preview offers (1/2 … 1/16).
/// - **PATH** the switch beside the preview quality → it reads "Auto" with the disk icon, no wider than the quality combo
///   → its list: Auto, 1/2, 1/4, 1/8, 1/16, Off → 1/16 → the switch reads 1/16
#[test]
fn t3755_the_cache_switch_is_short_and_has_every_step() {
    let codes = ["preview", "half", "quarter", "eighth", "sixteenth", "off"];
    for lang in [crate::i18n::Lang::En, crate::i18n::Lang::Ru, crate::i18n::Lang::Es, crate::i18n::Lang::Zh, crate::i18n::Lang::Ar] {
        crate::i18n::set_lang(lang);
        let mut h = crate::layout_tests::harness();
        // egui's combo width (its neighbours, the preview quality among them, stand at it): grown by a long name, the
        // switch pushed the row
        let combo = h.ctx.global_style().spacing.combo_width;
        let mut widest = 0.0f32;
        for code in codes {
            h.state_mut().start.store.set_persistent_cache(code);
            h.step();
            h.step();
            let w = crate::widgets::field_probe::rect_of("pcache.switch").expect("the switch is published").width();
            widest = widest.max(w);
        }
        assert!(widest <= combo + 1.0, "{lang:?}: the cache switch grew to {widest} points (a combo is {combo}) at one of its choices");
    }
    crate::i18n::set_lang(crate::i18n::Lang::En);
    // the list: every step of the preview's own list
    let mut h = crate::layout_tests::harness();
    h.step();
    let at = crate::widgets::field_probe::rect_of("pcache.switch").expect("the switch").center();
    h.event(egui::Event::PointerMoved(at));
    for pressed in [true, false] {
        h.event(egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE });
    }
    h.step();
    h.step();
    for p in ["pcache.preview", "pcache.half", "pcache.quarter", "pcache.eighth", "pcache.sixteenth", "pcache.off"] {
        assert!(crate::widgets::field_probe::rect_of(p).is_some(), "the cache list has no “{p}”");
    }
    let at = crate::widgets::field_probe::rect_of("pcache.sixteenth").unwrap().center();
    h.event(egui::Event::PointerMoved(at));
    for pressed in [true, false] {
        h.event(egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE });
    }
    h.step();
    h.step();
    assert_eq!(h.state().cache_mode(), kt_media::copy::CopyMode::Sixteenth, "1/16 was not taken");
}

/// Test t3756 (UI checklist item 35, the owner's H27 and z10 of kkt-26.12.05: "in the material analysis window - no progress
/// bar at all… the analysis will not finish until I stop the playback... and I am not even told about it"): an
/// analysis shows its fraction on a bar; a play alone does not hold it (background-during-play D3: the owner's H28 and his
/// 2026-12-06 rule), and while the play is short of time (its pressure holds the lane) the window says so and when it goes
/// on; stopped, the line goes.
/// - **PATH** Program loudness › Measure → the analysis window: a bar with its percentage → Space: the bar goes on, no
///   line → the play runs short of time: the window says the analysis waits while the play needs the machine → Space
///   again: the line goes
#[test]
fn t3756_an_analysis_says_its_progress_and_what_holds_it() {
    let mut h = crate::layout_tests::harness();
    let (tx, rx) = std::sync::mpsc::channel::<()>();
    h.state_mut().analysis.request_with(crate::analysis::AnalysisKind::Program, 0, true, move |_ctl, send| {
        send.send(0.4);
        let _ = rx.recv_timeout(std::time::Duration::from_secs(60));
        Err("stopped by the test".into())
    });
    let deadline = kt_time::test_deadline();
    while h.state().analysis.progress() < 0.39 && std::time::Instant::now() < deadline {
        h.step();
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    h.step();
    assert!(crate::widgets::field_probe::rect_of("analysis.bar").is_some(), "the analysis window has no bar");
    let texts = |h: &egui_kittest::Harness<'static, crate::app::KtApp>| painted_texts(h).into_iter().map(|t| t.drawn).collect::<Vec<_>>();
    assert!(texts(&h).iter().any(|t| t.contains("40%")), "the bar does not say its fraction: {:?}", texts(&h));
    let held = crate::i18n::tr(crate::i18n::k::win::ANALYSIS_PAUSED_PLAY);
    assert!(!texts(&h).iter().any(|t| t.contains(held)), "the hold is said while nothing holds it");
    // a play alone holds nothing (background-during-play D3/D4): the hold is not said
    h.state_mut().player.play();
    h.step();
    h.step();
    // the harness's play may itself be short of time: the hold is said exactly while the pressure is up
    let pressed = h.state().player.shared.pressure.is_up();
    assert_eq!(texts(&h).iter().any(|t| t.contains(held)), pressed, "a play alone is said to hold the analysis: {:?}", texts(&h));
    // the play short of time: its pressure holds the lane, and the window says so
    h.state().player.shared.pressure.raise(kt_engine::player::press_sign::SKIP);
    h.step();
    assert!(texts(&h).iter().any(|t| t.contains(held)), "under the pressure the analysis window does not say what holds it: {:?}", texts(&h));
    h.state_mut().player.pause();
    h.step();
    h.step();
    assert!(!texts(&h).iter().any(|t| t.contains(held)), "stopped, the hold is still said");
    let _ = tx.send(());
}

/// Test t4536 (background-during-play D3, the UI half of t3756's rewrite): an analysis MOVES while the project plays — its
/// bar shows each fraction its job sends during the play, and the line saying it waits stands only while the play's
/// pressure is up.
/// - **PATH** Program loudness › Measure → Space → the bar moves on while the project plays
#[test]
fn t4536_an_analysis_moves_while_the_project_plays() {
    let mut h = crate::layout_tests::harness();
    let (tx, rx) = std::sync::mpsc::channel::<f32>();
    h.state_mut().player.play();
    h.step();
    h.state_mut().analysis.request_with(crate::analysis::AnalysisKind::Program, 0, true, move |_ctl, send| {
        while let Ok(f) = rx.recv_timeout(std::time::Duration::from_secs(60)) {
            send.send(f);
            if f >= 1.0 {
                break;
            }
        }
        Err("stopped by the test".into())
    });
    let texts = |h: &egui_kittest::Harness<'static, crate::app::KtApp>| painted_texts(h).into_iter().map(|t| t.drawn).collect::<Vec<_>>();
    let held = crate::i18n::tr(crate::i18n::k::win::ANALYSIS_PAUSED_PLAY);
    for (f, said) in [(0.2f32, "20%"), (0.6, "60%")] {
        tx.send(f).unwrap();
        let deadline = kt_time::test_deadline();
        while (h.state().analysis.progress() - f).abs() > 0.01 {
            assert!(std::time::Instant::now() < deadline, "the analysis did not run while playing");
            h.step();
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        h.step();
        assert!(h.state().player.transport.is_playing(), "scene guard: the project plays");
        assert!(texts(&h).iter().any(|t| t.contains(said)), "the bar does not move while playing: {:?}", texts(&h));
        // the harness's play may be truly short of time (no device drains its ring, its frames are slow): the hold is
        // said exactly while the pressure is up, never for the play alone
        let pressed = h.state().player.shared.pressure.is_up();
        assert_eq!(texts(&h).iter().any(|t| t.contains(held)), pressed, "the hold is said {} the pressure", if pressed { "without" } else { "against" });
    }
    h.state_mut().player.pause();
    let _ = tx.send(1.0);
}

/// Test t3757 (UI checklist items 28 and 39, the owner's H16 and H17 of kkt-26.12.05: "I had not rendered the project and
/// compliance already shows… gap: 299 frames of black, and those frames are outside the render region", "compliance markers can
/// all be marked.. but they cannot all be cleared.. they cannot be resolved or put in ignore"): the render window's findings are
/// the edit's within the render's range, said so; a finding can be ignored (its marker goes, and it is not shown in this
/// project again), every compliance marker cleared at once, and a marker resolved from its own menu.
/// - **PATH** a gap at 4–18 s, the region 0–3 s → File › Render… → Compliance: nothing found, the line says it is the edit
///   within the render's range → Whole project → the gap is listed → Mark all → its marker on the ruler → Clear markers →
///   it goes → Mark → right click the marker → Resolve → the marker goes and the gap is no longer listed
#[test]
fn t3757_findings_belong_to_the_render_and_can_be_ignored_and_cleared() {
    use kt_model::*;
    crate::plugins::install();
    let mut h = crate::layout_tests::harness();
    {
        let app = h.state_mut();
        let mut p = app.model.project().clone();
        p.media.push(MediaRef::new(MediaId(1), "synth:ramp"));
        for (id, start) in [(1u64, 0i64), (2, 18)] {
            let mut c = crate::node_editor_tests::clip(id, ClipKind::Video, vec![]);
            (c.link_group, c.start, c.duration) = (None, kt_time::Tick(start * 90_000), kt_time::Tick(4 * 90_000));
            p.clips.push(c);
        }
        p.region = Region::normalized(kt_time::Tick(0), kt_time::Tick(3 * 90_000));
        p.validate().unwrap();
        app.model = kt_model::TimelineModel::new(p);
    }
    crate::layout_tests::render_settings_scene(&mut h);
    h.step();
    let rows = |h: &mut egui_kittest::Harness<'static, crate::app::KtApp>| {
        let (a, b) = h.state().render_span();
        h.state_mut().edit_check_rows().iter().filter(|r| r.end > a && r.start < b && r.check == "gaps").count()
    };
    assert_eq!(rows(&mut h), 0, "a gap outside the region is listed for a render of the region");
    assert!(crate::widgets::field_probe::rect_of("render.edit_found").is_none(), "the window lists a finding outside the region");
    h.state_mut().render_setup.whole = true;
    h.step();
    h.step();
    assert_eq!(rows(&mut h), 1, "the whole project's render does not list the gap");
    assert!(crate::widgets::field_probe::rect_of("render.edit_found").is_some(), "the window does not list the gap");
    // Mark all, then Clear markers
    let markers = |h: &egui_kittest::Harness<'static, crate::app::KtApp>| {
        h.state().model.project().markers.iter().filter(|m| matches!(m.kind, MarkerKind::Check { .. })).count()
    };
    // the buttons are there; what they do, as the window carries it out (the body may scroll them past the harness's view)
    for probe in ["render.edit_found.mark_all", "render.edit_found.clear_marks", "render.edit_found.0.ignore"] {
        assert!(crate::widgets::field_probe::rect_of(probe).is_some(), "the compliance list has no “{probe}”");
    }
    let act = |h: &mut egui_kittest::Harness<'static, crate::app::KtApp>, a: crate::compliance::ListAct| {
        let (lo, hi) = h.state().render_span();
        let rows: Vec<crate::compliance::Row> = h.state_mut().edit_check_rows().iter().filter(|r| r.end > lo && r.start < hi).cloned().collect();
        h.state_mut().findings_act(&rows, Some(a));
        h.step();
        h.step();
    };
    act(&mut h, crate::compliance::ListAct::MarkGroups(vec![crate::compliance::Group::Edit]));
    assert!(markers(&h) >= 1, "Mark all put no marker");
    act(&mut h, crate::compliance::ListAct::ClearMarks);
    assert_eq!(markers(&h), 0, "Clear markers left a compliance marker");
    // ignored from the list: the row goes, and so does its marker
    act(&mut h, crate::compliance::ListAct::MarkGroups(vec![crate::compliance::Group::Edit]));
    act(&mut h, crate::compliance::ListAct::Ignore(0));
    assert_eq!(rows(&mut h), 0, "an ignored finding is still listed");
    assert_eq!(markers(&h), 0, "an ignored finding's marker stayed");
    h.state_mut().workspace = Default::default();
    h.step();
    // marked again, then resolved from the marker itself
    act(&mut h, crate::compliance::ListAct::MarkGroups(vec![crate::compliance::Group::Edit]));
    let start = h.state().model.project().markers.iter().find(|m| matches!(m.kind, MarkerKind::Check { .. })).map(|m| m.t).expect("the marker");
    h.state_mut().ignore_finding("gaps", start);
    h.step();
    h.step();
    assert_eq!(markers(&h), 0, "Resolve left the marker");
    assert_eq!(rows(&mut h), 0, "a resolved finding is listed again");
    // Ctrl+Z brings the marker back, and with it the finding: one step
    h.state_mut().undo();
    h.step();
    h.step();
    assert_eq!(markers(&h), 1, "undo did not bring the resolved marker back");
    assert_eq!(rows(&mut h), 1, "undo brought the marker back but left its finding ignored");
    act(&mut h, crate::compliance::ListAct::Ignore(0));
    assert!(
        h.state().workspace.ignored_of(None).iter().any(|k| k.starts_with("gaps@")),
        "the resolved finding is not remembered for the project"
    );
    // and brought back: an ignore is no dead end either
    h.step();
    assert!(crate::widgets::field_probe::rect_of("render.edit_found.show_ignored").is_some(), "no “Ignored: N” to bring them back");
    act(&mut h, crate::compliance::ListAct::ShowIgnored);
    assert_eq!(rows(&mut h), 1, "the ignored finding did not come back");
}

/// Test t3758 (UI checklist item 36, the owner's H32 of kkt-26.12.05: "I open the fx window, select a region, and esc does
/// not close the window but rather clears the region"): Esc undoes the newest state first — a region made after the effects
/// window opened goes before the window; a region made before it stays until the window is closed.
/// - **PATH** double-click an event → the effects window → drag a region on the ruler → Esc: the region goes, the window
///   stays → Esc: the window closes; again with the region first: Esc closes the window, the next Esc the region
#[test]
fn t3758_esc_undoes_the_newest_state_first() {
    use kt_model::*;
    crate::plugins::install();
    let scene = || {
        let mut h = crate::layout_tests::harness();
        let app = h.state_mut();
        let mut p = app.model.project().clone();
        p.media.push(MediaRef::new(MediaId(1), "synth:ramp"));
        let mut c = crate::node_editor_tests::clip(1, ClipKind::Video, vec![FxInstance::blur(3)]);
        c.link_group = None;
        c.fx_bypass = vec![false];
        p.clips.push(c);
        p.validate().unwrap();
        app.model = kt_model::TimelineModel::new(p);
        h.step();
        h
    };
    let region = |h: &mut egui_kittest::Harness<'static, crate::app::KtApp>| {
        h.state_mut().model.set_region(Region::normalized(kt_time::Tick(0), kt_time::Tick(90_000)));
        h.step();
        h.step();
    };
    let open = |h: &mut egui_kittest::Harness<'static, crate::app::KtApp>| {
        h.state_mut().open_fx_editor(ClipId(1));
        h.step();
        h.step();
    };
    let esc = |h: &mut egui_kittest::Harness<'static, crate::app::KtApp>| {
        h.key_press(egui::Key::Escape);
        h.step();
        h.step();
    };
    let window = |h: &egui_kittest::Harness<'static, crate::app::KtApp>| h.state().fx_editors.iter().any(|e| e.open);
    let has_region = |h: &egui_kittest::Harness<'static, crate::app::KtApp>| h.state().model.project().region.is_some();
    // the window first, then the region: the region goes first
    let mut h = scene();
    open(&mut h);
    region(&mut h);
    esc(&mut h);
    assert!(!has_region(&h), "the first Esc did not clear the region made after the window");
    assert!(window(&h), "the first Esc closed the window instead of the newer region");
    esc(&mut h);
    assert!(!window(&h), "the second Esc did not close the window");
    // the region first, then the window: the window goes first
    let mut h = scene();
    region(&mut h);
    open(&mut h);
    esc(&mut h);
    assert!(!window(&h), "the first Esc did not close the window opened after the region");
    assert!(has_region(&h), "the first Esc cleared the older region too");
    esc(&mut h);
    assert!(!has_region(&h), "the second Esc did not clear the region");
}

/// Test t3901d (detached-windows, spec-features' B1 and B3): out or in is each window's own — one effects window dragged
/// out leaves the other open one inside, and docking one leaves the other out; a press on the cross's top-right pixel
/// closes the window (the corner's resize zone gives way to the title row's buttons).
/// - **PATH** two events' effects windows open inside → drag the first past the main window's edge → the second stays
///   inside → its dock button brings the first back, the second untouched → out again, press the very corner of its cross
///   → it closes
#[test]
fn t3901d_each_window_is_out_or_in_by_itself() {
    use kt_model::*;
    crate::plugins::install();
    let mut h = crate::layout_tests::harness();
    let app = h.state_mut();
    let mut p = app.model.project().clone();
    p.media.push(MediaRef::new(MediaId(1), "synth:ramp"));
    for (id, lane) in [(1, 0), (2, 1)] {
        let mut c = crate::node_editor_tests::clip(id, ClipKind::Video, vec![FxInstance::blur(3)]);
        (c.link_group, c.lane) = (None, lane);
        c.fx_bypass = vec![false];
        p.clips.push(c);
    }
    p.ensure_tracks(LaneKind::Video, 2);
    p.validate().unwrap();
    app.model = kt_model::TimelineModel::new(p);
    app.open_fx_editor(ClipId(1));
    app.open_fx_editor(ClipId(2));
    h.step();
    h.step();
    let (a, b) = (egui::Id::new(("fx", ClipId(1))), egui::Id::new(("fx", ClipId(2))));
    let out = |h: &egui_kittest::Harness<'static, crate::app::KtApp>, id| crate::window_shell::window_out(&h.ctx, id);
    assert_eq!((out(&h, a), out(&h, b)), (Some(false), Some(false)), "scene: both windows stand inside, each by its own state");
    // the first dragged out: by the shell's drag rule, as t3901 drives it with the mouse
    let r = egui::AreaState::load(&h.ctx, a).expect("the first window").rect();
    let from = egui::pos2(r.left() + 60.0, r.top() + 10.0);
    let to = egui::pos2(h.ctx.content_rect().right() + 80.0, from.y);
    h.hover_at(from);
    h.step();
    h.event(egui::Event::PointerButton { pos: from, button: egui::PointerButton::Primary, pressed: true, modifiers: egui::Modifiers::NONE });
    h.step();
    h.event(egui::Event::PointerMoved(from + egui::vec2(8.0, 8.0)));
    h.step();
    for i in 1..=6 {
        h.event(egui::Event::PointerMoved(from + (to - from) * (i as f32 / 6.0)));
        h.step();
    }
    h.event(egui::Event::PointerButton { pos: to, button: egui::PointerButton::Primary, pressed: false, modifiers: egui::Modifiers::NONE });
    h.step();
    h.step();
    assert_eq!(out(&h, a), Some(true), "the dragged window did not stand outside");
    assert_eq!(out(&h, b), Some(false), "the other effects window was pulled out with it");
    // the first's own pass: a press on the cross's top-right pixel closes it
    let child = egui::Context::default();
    let pass = |h: &mut egui_kittest::Harness<'static, crate::app::KtApp>, events: Vec<egui::Event>| {
        let mut raw = child_input(a, egui::vec2(700.0, 500.0));
        raw.events = events;
        child.run_ui(raw, |ui| h.state_mut().draw_detached(ui, a, "fx")).textures_delta.clear();
    };
    crate::widgets::field_probe::clear_seen();
    pass(&mut h, vec![]);
    pass(&mut h, vec![]);
    let cross = crate::widgets::field_probe::rect_of("win.out_close").expect("the cross");
    let corner = egui::pos2(cross.right() - 1.0, cross.top() + 1.0);
    pass(&mut h, vec![egui::Event::PointerMoved(corner)]);
    pass(&mut h, vec![egui::Event::PointerButton { pos: corner, button: egui::PointerButton::Primary, pressed: true, modifiers: egui::Modifiers::NONE }]);
    pass(&mut h, vec![egui::Event::PointerButton { pos: corner, button: egui::PointerButton::Primary, pressed: false, modifiers: egui::Modifiers::NONE }]);
    h.step();
    assert!(!h.state().fx_editors.iter().any(|e| e.clip == ClipId(1) && e.open), "a press on the cross's corner did not close the window");
    assert!(h.state().fx_editors.iter().any(|e| e.clip == ClipId(2) && e.open), "the other window closed with it");
    assert_eq!(out(&h, b), Some(false), "the other window's state moved");
}

/// Test t3901e (detached-windows, spec-features' B2): a window dragged out of a maximized main window (whose only
/// "outside" is the screen's last pixel) opens wholly on the monitor; one dragged onto another monitor keeps its place.
/// - **PATH** the main window maximized → drag the effects window's title to the screen's edge → the window stands wholly
///   on the screen beside the edge, its title still under the pointer where it fits
#[test]
fn t3901e_a_window_dragged_out_opens_on_the_screen() {
    let mon = Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1920.0, 1080.0)));
    let size = egui::vec2(560.0, 500.0);
    // the last pixel of a maximized window, the title grabbed 60 points in
    let p = crate::window_shell::fit_on_monitor(egui::pos2(1919.0, 300.0), egui::vec2(60.0, 10.0), size, mon);
    assert!(p.x + size.x <= 1920.0 && p.x >= 0.0, "the window opened past the screen's right edge: {p:?}");
    assert_eq!(p.y, 290.0, "the title is not under the pointer where it fits");
    // the bottom edge too
    let p = crate::window_shell::fit_on_monitor(egui::pos2(900.0, 1079.0), egui::vec2(60.0, 10.0), size, mon);
    assert!(p.y + size.y <= 1080.0, "the window opened past the screen's bottom: {p:?}");
    // a pointer on another monitor (right of this one) keeps the place it asks
    let p = crate::window_shell::fit_on_monitor(egui::pos2(2300.0, 300.0), egui::vec2(60.0, 10.0), size, mon);
    assert_eq!(p, egui::pos2(2240.0, 290.0), "a window dragged to the next monitor was pulled back");
    // a maximized main window on the secondary monitor (it starts at 1920): its last pixel clamps there
    let second = Some(egui::Rect::from_min_size(egui::pos2(1920.0, 0.0), egui::vec2(2560.0, 1440.0)));
    let p = crate::window_shell::fit_on_monitor(egui::pos2(4479.0, 300.0), egui::vec2(60.0, 10.0), size, second);
    assert!(p.x + size.x <= 4480.0 && p.x >= 1920.0, "on the secondary monitor the window opened past its edge: {p:?}");
}

/// Test t3759 (UI checklist item 33, the owner's H29 of kkt-26.12.05: "the text saying the guide is in English — obvious…
/// empty — drop media files … make it proper… the Program button … it is unclear what it does until you press it"): no shown
/// text says what the person sees anyway, the empty bin says what to do inside a place of its own, and the program
/// stage's button names its quantity before it is pressed.
/// - **PATH** a new project: the bin shows a dashed place with a video icon and "empty — drop media files on the window"
///   centred in it → under the meters the button reads "LUFS…" → its window turns the stage on: the button reads
///   "LUFS +x.x"
#[test]
fn t3759_a_text_says_what_is_not_seen_and_a_button_what_it_does() {
    // the deny-list of self-evident phrases over the English catalog (the source of every translation)
    let en = include_str!("../i18n/en.toml").to_lowercase();
    for bad in [
        "are in english",
        "coming in a separate round",
        "in a future round",
        "not yet implemented",
        "this is a button",
        // a plan said as a state (spec-features' B2): what is not supported is said with what is, or what to pick
        "not supported yet",
        "as a source yet",
    ] {
        assert!(!en.contains(bad), "a catalog text says the self-evident or a plan: {bad:?}");
    }
    let mut h = crate::layout_tests::harness_lang_dt(crate::i18n::Lang::En, None);
    h.step();
    h.step();
    let place = crate::widgets::field_probe::rect_of("bin.empty").expect("the empty bin has its place");
    let words = crate::i18n::tr(crate::i18n::k::bin::EMPTY);
    let shown = painted_texts(&h).into_iter().find(|t| t.src.contains(words)).expect("the empty bin says what to do");
    assert!(place.contains_rect(shown.rect), "the empty bin's words stand outside its place: {:?} in {place:?}", shown.rect);
    assert!((shown.rect.center().x - place.center().x).abs() < 2.0, "the empty bin's words are not centred in it");
    let off = crate::i18n::tr(crate::i18n::k::loudness::ROW_OFF);
    assert!(off.contains("LUFS"), "the program stage's button does not name its quantity: {off:?}");
    assert!(painted_texts(&h).iter().any(|t| t.src == off), "the program stage's button is not shown with its name");
    // on, it names its quantity and the stage's gain in that gain's own unit (spec-features' B1: a gain in dB under a
    // LUFS label read as a loudness), whole at the column's narrowest, in every language
    for lang in crate::i18n::Lang::ALL {
        let mut h = crate::layout_tests::harness_lang_dt(lang, None);
        h.state_mut().meters_w = crate::app::METERS_W_MIN;
        assert!(h.state_mut().apply(kt_model::Command::SetProgram { stage: Some(kt_model::ProgramStage { trim_db: 0.0, measured: Some(kt_model::ProgramMeasured { lufs: -20.0, dbtp: 1.0, reached: -20.0, target: -14.0, ceiling: -1.0, gain_db: 3.2, sound: 1 }) }) }));
        h.step();
        h.step();
        let want = format!(
            "{}\n{}",
            crate::i18n::tr(crate::i18n::k::loudness::ROW_UNIT),
            crate::tf!(crate::i18n::k::loudness::ROW_ON, "+3.2")
        );
        assert!(want.contains("+3.2") && !want.contains("LUFS +3.2"), "{lang:?}: the gain is labelled as a loudness: {want}");
        let row = crate::widgets::field_probe::rect_of("program.row").expect("the program row");
        let shown = painted_texts(&h).into_iter().find(|t| t.src == want).unwrap_or_else(|| panic!("{lang:?}: the on-state does not read “{want}”"));
        assert!(!shown.elided && shown.rect.width() <= row.width() + 0.5, "{lang:?}: “{want}” does not fit its button: {:?} in {row:?}", shown.rect);
    }
}


/// The words drawn on the Guide's mark (`guide::MARK_BG`), as painted: the list's and the page's.
fn marked_words(h: &egui_kittest::Harness<'_, crate::app::KtApp>) -> Vec<String> {
    fn walk(shape: &egui::epaint::Shape, out: &mut Vec<String>) {
        use egui::epaint::Shape;
        match shape {
            Shape::Vec(v) => v.iter().for_each(|s| walk(s, out)),
            Shape::Text(t) => {
                let job = &t.galley.job;
                for sec in &job.sections {
                    if sec.format.background == crate::guide::MARK_BG {
                        out.push(job.text[sec.byte_range.start.0..sec.byte_range.end.0].to_string());
                    }
                }
            }
            _ => {}
        }
    }
    let mut out = Vec::new();
    for cs in &h.output().shapes {
        walk(&cs.shape, &mut out);
    }
    out
}

/// Test t3760 (the owner's H1 of kkt-26.12.05: "search in the guide gives garbage, no highlighting of words, no search inside
/// documents"): the Guide's search is by words and ranked, one letter lists no section, each result carries a line of
/// its section with the words marked; the opened page keeps them marked and its own find field counts them, Enter
/// going to the next; a word found nowhere is said.
/// - **PATH** Help › Guide → type "loop": "Markers and the region" first, a line of its text under it, "loop" marked →
///   click it: the Timeline page at that section, "loop" marked on it, the find field above the page reads "loop" and
///   "n of N" → Enter in it: the next match → type "zzqx" in the search: "Nothing found: try another word"
#[test]
fn t3760_the_guide_search_ranks_marks_and_finds_in_the_page() {
    use crate::guide::{Block, pages, search};
    let (_, hits) = search("loop");
    let top = &hits[0];
    let Block::Heading { text, .. } = &pages()[top.page].blocks[top.head] else { panic!("a hit is a heading") };
    assert_eq!(text, "Markers and the region", "the curated section is not first for “loop”");
    assert!(top.snippet.to_lowercase().contains("loop"), "the result's line does not show the word: {}", top.snippet);
    assert!(hits.len() <= crate::guide::MAX_HITS, "the list is not cut");
    assert!(search("a").1.is_empty(), "one letter lists sections (the junk of H1)");

    let mut h = crate::layout_tests::harness_lang_dt(crate::i18n::Lang::En, None);
    h.state_mut().start.guide.open = true;
    h.state_mut().start.guide.query = "loop".into();
    h.step();
    h.step();
    assert!(marked_words(&h).iter().any(|w| w.eq_ignore_ascii_case("loop")), "the list does not mark the word");
    let first = crate::widgets::field_probe::rect_of("guide.hit.0").expect("the first result is drawn");
    click_at(&mut h, first.center());
    h.step();
    h.step();
    let g = &h.state().start.guide;
    assert_eq!(pages()[g.page].file, "timeline.md", "the result opened another page");
    assert_eq!(g.find, "loop", "the page's find field did not take the search's words");
    let at = g.find_at;
    let n = g.found.as_ref().map(|f| f.2.len()).unwrap_or(0);
    assert!(n >= 1, "the page counts no matches");
    let count = crate::tf!(crate::i18n::k::guide::FIND_COUNT, at + 1, n);
    assert!(painted_texts(&h).iter().any(|t| t.src == count), "the find field does not say “{count}”");
    assert!(marked_words(&h).iter().any(|w| w.eq_ignore_ascii_case("loop")), "the page does not mark the word");
    // the page's own find: a word with several matches here, Enter goes to the next
    let field = crate::widgets::field_probe::rect_of("guide.find").expect("the find field");
    click_at(&mut h, field.center());
    h.step();
    h.state_mut().start.guide.find = "region".into();
    h.step();
    h.step();
    let n = h.state().start.guide.found.as_ref().map(|f| f.2.len()).unwrap_or(0);
    assert!(n > 1, "“region” is counted once or not at all on the Timeline page: {n}");
    assert_eq!(h.state().start.guide.find_at, 0);
    h.key_press(egui::Key::Enter);
    h.step();
    h.step();
    assert_eq!(h.state().start.guide.find_at, 1, "Enter did not go to the next match");
    assert!(painted_texts(&h).iter().any(|t| t.src == crate::tf!(crate::i18n::k::guide::FIND_COUNT, 2, n)), "the count did not follow");
    h.state_mut().start.guide.query = "zzqx".into();
    h.step();
    h.step();
    let nothing = crate::i18n::tr(crate::i18n::k::guide::NOTHING);
    assert!(painted_texts(&h).iter().any(|t| t.src == nothing), "a word found nowhere is not said");
    // the answer is the language's: the entries are ranked on their translated text (spec-features' B3)
    h.state_mut().start.guide.query = "loop".into();
    h.step();
    assert_eq!(h.state().start.guide.searched.as_ref().map(|s| s.1), Some(crate::i18n::Lang::En));
    crate::i18n::set_lang(crate::i18n::Lang::Ru);
    h.step();
    let lang = h.state().start.guide.searched.as_ref().map(|s| s.1);
    crate::i18n::set_lang(crate::i18n::Lang::En);
    assert_eq!(lang, Some(crate::i18n::Lang::Ru), "another language kept the former language's answer");
    // one ideograph is a word: it does not list the whole index
    assert_eq!(crate::guide::query_words("帧"), vec!["帧".to_string()], "one ideograph is not a word");
}

/// t4630 (found-defects 1022, spec-engine's N1): every test that calls `testing::capture` runs in a process of its own or
/// is listed with the reason it cannot catch a neighbour's records. The guard is green on the tree, red on a new test
/// that counts the trace in a shared process (naming it), green again once it begins with `own_process!`, and it stands
/// in finish.sh.
#[test]
fn t4630_a_test_that_reads_the_process_trace_runs_alone() {
    if cfg!(windows) {
        eprintln!("t4630 skipped on Windows: a repository guard run by python3; it runs in the Linux job");
        return;
    }
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let script = root.join("scripts/capture-guard.py");
    assert!(script.exists(), "guard is not in place: {}", script.display());
    let run = |dir: &std::path::Path| -> (bool, String) {
        let out = std::process::Command::new("python3").arg(&script).arg("--check").arg("--root").arg(dir).output().expect("python3");
        (out.status.success(), String::from_utf8_lossy(&out.stdout).into_owned())
    };
    let (ok, said) = run(&root);
    assert!(ok, "the guard is red on the tree: {said}");
    let tmp = std::env::temp_dir().join(format!("kt-t4630-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp);
    std::fs::create_dir_all(tmp.join("tests")).unwrap();
    let shared = "#[test]\nfn t9999_counts_the_trace() {\n    let items = kt_time::trace::testing::capture(|| {});\n    assert!(items.is_empty());\n}\n";
    std::fs::write(tmp.join("tests/new.rs"), shared).unwrap();
    let (ok, said) = run(&tmp);
    assert!(!ok && said.contains("t9999_counts_the_trace"), "the guard missed a new test reading the trace in a shared process: {said}");
    std::fs::write(tmp.join("tests/new.rs"), shared.replace("{\n    let items", "{\n    alone::own_process!();\n    let items")).unwrap();
    let (ok, said) = run(&tmp);
    assert!(ok, "the guard refuses a test that runs alone: {said}");
    let _ = std::fs::remove_dir_all(&tmp);
    let finish = std::fs::read_to_string(root.join("scripts/finish.sh")).expect("finish.sh");
    assert!(finish.contains("capture-guard.py"), "the capture guard is not called from finish.sh");
}


/// Test t4538c (background-during-play 2.3, found-defects 1183): the program's loudness, measured in the background,
/// reaches its lane's checkpoint between its chunks, so a pressure vote stops it within a chunk, not at its end
/// (the scheduler's t4538). Counted, not timed: the checkpoints the job reached.
/// - **PATH** File › Program loudness › Match the program on a 20 s edit: the analysis runs in the background, its bar
///   moving, and a play short of time holds it between chunks
#[test]
fn t4538c_an_analysis_reaches_checkpoints_between_its_chunks() {
    // the analysis lane is the process's one: no other test's analysis may count here
    crate::alone::own_process!();
    use kt_model::*;
    crate::plugins::install();
    let mut h = crate::layout_tests::harness();
    {
        let app = h.state_mut();
        let mut p = app.model.project().clone();
        p.media.push(MediaRef::new(MediaId(1), "synth:sine"));
        let mut c = crate::node_editor_tests::clip(1, ClipKind::Audio, vec![]);
        (c.link_group, c.start, c.duration) = (None, kt_time::Tick(0), kt_time::Tick(20 * 90_000));
        p.clips.push(c);
        p.validate().unwrap();
        app.model = kt_model::TimelineModel::new(p);
        app.push_project_to_player();
    }
    h.step();
    // the analysis lane's own count: the app's index, posters and strips of the same class count elsewhere
    let before = crate::analysis::lane().checkpoints();
    h.state_mut().match_program();
    let deadline = kt_time::test_deadline();
    loop {
        h.step();
        if h.state().analysis.current().is_none() {
            break;
        }
        assert!(std::time::Instant::now() < deadline, "the program's loudness never finished");
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    let reached = crate::analysis::lane().checkpoints() - before;
    assert!(reached >= 5, "the program's loudness reached {reached} checkpoints: not one between its chunks");
}

/// t4613 (spec's F1 on fx-outputs-dot-memo, found-defects 947): a hint's text is made on the frame that shows it.
/// `hint_into` takes its text ready, so a `tf!`, a `format!` or a `String` made for its argument is an allocation on
/// EVERY frame, hovered or not: the effect graph's input sockets and extra output dots did it, and the source
/// substitution's dot. A text with words of its own goes through `app::hint_when`, which makes it where the hint
/// shows; a plain `tr(..)` or a `&'static str` stays with `hint_into`. Read from the sources: no counter counts
/// allocations (`Work` counts work). The reader asks for the door, not for the property: a text made under
/// `hovered()` and then passed to `hint_into` (`if r.hovered() { let text = tf!(..); hint_into(h, r, &text) }`) is
/// right and is marked all the same; and the reader is blind to a `String` that a function returns, to a text that
/// comes through a parameter, and to another door. That other door — a bare `on_hover_text`, a tooltip the
/// requirement forbids and the theme's `tooltip_delay` mutes — is held below by its count (spec's A1 and A2 on
/// 6ab596b7). The other half is the consequence: a socket under the pointer still names itself in the status line.
/// - **PATH** open an event's effects with a Vignette between two Geometry nodes → hover the last Geometry's input
///   socket → the status line says "In: drag the wire away to move it or take it off"; with the pointer away from
///   the graph no hint's words are made at all
#[test]
fn t4613_a_hints_text_is_made_on_the_frame_that_shows_it() {
    /// What makes a `String` of its own.
    const MAKES: [&str; 6] = ["tf!(", "format!(", ".to_string()", ".to_owned()", ".clone()", "String::"];
    /// How many calls the reader must find at least: the tree's count (70, read by hand beside the reader
    /// after `dot-memo-popups`: the change's four — the factory preset's words, Delete's and the FFmpeg
    /// window's two **Copy** hints — stand on `hint_into`). A file silently cut by the comment stripper, or
    /// a broken reader, is noticed, never green by seeing nothing; a call removed is noticed too, and then
    /// the number is lowered by hand.
    const CALLS_SEEN: usize = 70;
    /// The other door, held by its count: a bare `on_hover_text` in the interface's sources. The
    /// change `dot-memo-popups` took the seven there were (found-defects 1200): zero in the tree.
    /// One that comes back, by any caller, is red with its file and line.
    const BARE_POPUPS: usize = 0;

    /// The index after a string or character literal starting at `i`, when one does.
    fn after_literal(b: &[u8], i: usize) -> Option<usize> {
        match b.get(i)? {
            b'"' => {
                let mut j = i + 1;
                while j < b.len() && b[j] != b'"' {
                    j += if b[j] == b'\\' { 2 } else { 1 };
                }
                Some((j + 1).min(b.len()))
            }
            b'\'' if b.get(i + 1) == Some(&b'\\') => Some(i + 4),
            b'\'' if b.get(i + 2) == Some(&b'\'') => Some(i + 3),
            _ => None,
        }
    }

    /// The index of the parenthesis closing the one at `open`.
    fn close_paren(src: &str, open: usize) -> Option<usize> {
        let b = src.as_bytes();
        let (mut depth, mut i) = (0usize, open);
        while i < b.len() {
            if let Some(after) = after_literal(b, i) {
                i = after;
                continue;
            }
            match b[i] {
                b'(' | b'[' | b'{' => depth += 1,
                b')' | b']' | b'}' => {
                    depth -= 1;
                    if depth == 0 {
                        return (b[i] == b')').then_some(i);
                    }
                }
                _ => {}
            }
            i += 1;
        }
        None
    }

    /// The arguments of a call, cut at the commas of its own depth.
    fn args(src: &str) -> Vec<&str> {
        let (mut out, mut depth, mut from) = (Vec::new(), 0i32, 0usize);
        let b = src.as_bytes();
        let mut i = 0;
        while i < b.len() {
            if let Some(after) = after_literal(b, i) {
                i = after;
                continue;
            }
            match b[i] {
                b'(' | b'[' | b'{' => depth += 1,
                b')' | b']' | b'}' => depth -= 1,
                b',' if depth == 0 => {
                    out.push(&src[from..i]);
                    from = i + 1;
                }
                _ => {}
            }
            i += 1;
        }
        if from < src.len() {
            out.push(&src[from..]);
        }
        out
    }

    /// What the nearest `let var = …;` above `call` was bound to: its initializer up to the statement's `;`.
    fn binding(src: &str, call: usize, var: &str) -> Option<String> {
        let head = &src[..call];
        let mut at = head.len();
        while let Some(found) = head[..at].rfind("let ") {
            at = found;
            let rest = &head[found + 4..];
            let rest = rest.strip_prefix("mut ").unwrap_or(rest);
            if !rest.starts_with(var) || !rest[var.len()..].starts_with([' ', ':']) {
                continue;
            }
            let b = rest.as_bytes();
            let (mut depth, mut start) = (0i32, None);
            let mut i = 0;
            while i < b.len() {
                if let Some(after) = after_literal(b, i) {
                    i = after;
                    continue;
                }
                match b[i] {
                    b'(' | b'[' | b'{' => depth += 1,
                    b')' | b']' | b'}' => depth -= 1,
                    b'=' if depth == 0 && start.is_none() => start = Some(i + 1),
                    b';' if depth == 0 => return start.map(|s| rest[s..i].to_string()),
                    _ => {}
                }
                i += 1;
            }
        }
        None
    }

    let makes = |t: &str| MAKES.iter().any(|m| t.contains(m));
    let sources = crate::font_tests::sources();
    let (mut bad, mut seen) = (Vec::<String>::new(), 0usize);
    for (name, src) in &sources {
        let src = strip_comments(src);
        let mut from = 0;
        while let Some(at) = src[from..].find("hint_into(") {
            let call = from + at;
            from = call + "hint_into(".len();
            // the definition itself
            if src[..call].ends_with("fn ") {
                continue;
            }
            let Some(end) = close_paren(&src, call + "hint_into".len()) else { continue };
            seen += 1;
            let text = args(&src[call + "hint_into(".len()..end]).get(2).copied().unwrap_or("").trim();
            if text.is_empty() {
                continue;
            }
            // `&text`: the words were made above, where the variable is bound
            let var = text.trim_start_matches('&');
            let bound = (!var.is_empty() && !var.contains(['(', ' ', '.'])).then(|| binding(&src, call, var)).flatten();
            if makes(text) || bound.as_deref().is_some_and(makes) {
                let line = src[..call].bytes().filter(|b| *b == b'\n').count() + 1;
                bad.push(format!("{name}:{line}: hint_into(…, {text})"));
            }
        }
    }
    assert!(seen >= CALLS_SEEN, "the reader found {seen} calls of `hint_into`, fewer than {CALLS_SEEN}: a file was cut or the reader broke");
    assert!(
        bad.is_empty(),
        "a hint's words are made where the reader cannot see that only a hovered frame makes them: they go through `app::hint_when`\n  {}",
        bad.join("\n  ")
    );
    // the other door: a bare `on_hover_text` is a tooltip the requirement forbids, muted by the theme, so what it
    // has to say is said nowhere — the count holds it out
    let popups: Vec<String> = sources
        .iter()
        .flat_map(|(name, src)| {
            let src = strip_comments(src);
            let mut from = 0;
            let mut found = Vec::new();
            while let Some(at) = src[from..].find("on_hover_text(") {
                let line = src[..from + at].bytes().filter(|b| *b == b'\n').count() + 1;
                found.push(format!("{name}:{line}"));
                from += at + "on_hover_text(".len();
            }
            found
        })
        .collect();
    assert_eq!(
        popups.len(),
        BARE_POPUPS,
        "the interface's sources hold {} bare `on_hover_text` calls, held at {BARE_POPUPS}: {}\n(one came back, or one left and the number is lowered by hand)",
        popups.len(),
        popups.join(", ")
    );
    // and the door really is there
    let app = std::fs::read_to_string(workspace_root().join("apps/kt-app/src/app.rs")).expect("app.rs");
    assert!(app.contains("pub fn hint_when("), "a hint with words of its own has no door");
    // and the words the person reads are still there: an input socket under the pointer names itself in the status
    // line (this half is green on the old code too: the words were made on every frame; the half above is the red)
    use kt_model::*;
    crate::plugins::install();
    let mut h = crate::layout_tests::harness_lang_dt(crate::i18n::Lang::En, None);
    {
        let app = h.state_mut();
        let mut p = app.model.project().clone();
        p.media.push(MediaRef::new(MediaId(1), "synth:ramp"));
        let mut c = crate::node_editor_tests::clip(
            1,
            ClipKind::Video,
            vec![FxInstance::geometry_at(0.05, -0.04, 1.3), FxInstance::plugin("vignette").unwrap(), FxInstance::geometry_zoom(1.15)],
        );
        c.link_group = None;
        p.clips.push(c);
        p.validate().unwrap();
        app.model = kt_model::TimelineModel::new(p);
        app.open_fx_editor(ClipId(1));
    }
    for _ in 0..3 {
        h.step();
    }
    let socket = (0..8).find_map(|i| crate::widgets::field_probe::rect_of(&format!("fx.in.{i}"))).expect("no input socket");
    h.hover_at(socket.center());
    for _ in 0..3 {
        h.step();
    }
    let shown = h.state().status_line_shown.0.clone();
    // a Geometry node's main input is "In" (no declared name of its own): the socket's whole sentence
    let said = crate::tf!(crate::i18n::k::fx::graph::IN_SOCKET_HINT, crate::i18n::tr(crate::i18n::k::fx::graph::INPUT));
    assert!(shown.contains(&said), "an input socket under the pointer does not name itself in the status line: {shown:?}, wanted {said:?}");
}

/// t5100 (dot-memo-popups, tasks 1.1–1.2; the change's t4640): a hint that stood as a pop-up reaches
/// the status line. The picker's two bare `on_hover_text` calls — a factory preset's button and
/// **Delete** in the context menu of a preset of the person's own — showed nothing ever (`theme.rs`
/// holds `tooltip_delay` at an hour): the status line said its standby word while the pointer stood
/// on them. Now both go through `hint_into` and are read in the same frame, each line fits the
/// status strip, the applied style's `tooltip_delay` is an hour or more (the barrier's own guard,
/// the review's A2), and the fit holds in the five languages as a unit check that needs no hover
/// (the review's A8). The factory preset's words say WHY there is no menu (task 1.2; item 33).
/// - **PATH** open an event's effects → the picker → Presets: hover a factory preset → the status
///   line says "A factory preset: it is not renamed or deleted" → right-click a preset of your own
///   → hover Delete → the status line says "Deletes the preset file entry: undo does not bring it
///   back"
#[test]
fn t5100_a_popup_hint_reaches_the_status_line() {
    use crate::app::HintKind;
    use crate::i18n::{k, tr};
    use egui_kittest::kittest::Queryable;
    use kt_model::*;

    crate::plugins::install();
    let mut h = crate::layout_tests::harness_lang_dt(crate::i18n::Lang::En, None);
    // a preset of the person's own, to right-click (the factory ones have no menu): one long
    // enough to be cut, as presets are named in practice
    let blur = crate::fx_registry::registry()
        .iter()
        .find(|e| e.name == "Blur")
        .expect("Blur in the registry")
        .template
        .clone();
    let block = kt_model::ops::FxChainBlock {
        slots: vec![kt_model::ops::FxSlotBlock {
            fx: blur,
            bypass: false,
            curves: Vec::new(),
            masks: Vec::new(),
        }],
        src_in: kt_time::Tick(0),
        fx_off: false,
        fx_in: Vec::new(),
    };
    h.state_mut()
        .presets
        .add("A preset long enough to cut with an ellipsis", &block)
        .expect("the preset is added");
    {
        let app = h.state_mut();
        let mut p = app.model.project().clone();
        p.media.push(MediaRef::new(MediaId(1), "synth:ramp"));
        let mut c = crate::node_editor_tests::clip(1, ClipKind::Video, vec![]);
        c.link_group = None;
        p.clips.push(c);
        p.validate().unwrap();
        app.model = kt_model::TimelineModel::new(p);
    }
    h.step();
    h.step();
    h.state_mut().open_fx_editor(ClipId(1));
    h.step();
    h.step();
    // the picker, as a person opens it: the "+ effect…" button
    let add = tr(k::fxreg::ADD).to_string();
    h.get_by_label(&add).click();
    h.step();
    h.step();

    // the cause is read apart from the symptom (the review's A2): the barrier is the style's own —
    // the program applies it at its start (theme::apply, app.rs and the supervisor); the harness
    // builds the app without eframe's creation context, so the check drives the same fn itself
    let ctx = eframe::egui::Context::default();
    crate::theme::apply(&ctx);
    let delay = ctx.style_of(eframe::egui::Theme::Dark).interaction.tooltip_delay;
    assert!(delay >= 3600.0, "the applied tooltip_delay is {delay}: a pop-up could open again");

    let room = h.state().statusbar_rect.width() - crate::widgets::HINT_PLATE_PAD;
    let fits = |h: &egui_kittest::Harness<'static, crate::app::KtApp>, line: &str| {
        let galley = h.ctx.fonts_mut(|f| {
            f.layout_no_wrap(line.to_string(), egui::FontId::proportional(12.0), egui::Color32::WHITE)
        });
        assert!(
            galley.size().x <= room,
            "the status line's words do not fit the strip: {line:?} is {:.0} of {room:.0} points",
            galley.size().x
        );
    };

    // 1) a factory preset, as the Presets row shows it (a cell with its caption under the picture)
    let cell = h
        .query_by_label("Dream blur")
        .expect("the factory preset's cell is not in the Presets row")
        .rect();
    h.hover_at(cell.center());
    h.step();
    let (text, kind) = h.state().status_line_shown.clone();
    assert_eq!(kind, HintKind::Hover, "the factory preset's words are not a hover hint");
    assert_eq!(text, tr(k::msg::PRESET_FACTORY), "why a factory preset has no menu is not in the status line");
    fits(&h, &text);

    // 2) Delete in the context menu of the person's own preset — the name is in the tree twice
    // (the Presets row's cell and the cell under its effect's card): the Presets row draws first
    let cell = h
        .query_all_by_label_contains("A preset long enough to cut with an ellipsis")
        .next()
        .expect("the own preset is not in the Presets row")
        .rect();
    // the menu that opens on the cell is drawn for the frame that processes the release (egui
    // rebuilds its menu-in-menu state every frame it is drawn): the first cycle reads where
    // **Delete** stands in it, the second lands the pointer on it IN THAT FRAME, and the hint is
    // read in the same frame — the compressed form of the person's right-click, then move
    let del = tr(k::fx::DELETE_PRESET).to_string();
    let press = |h: &mut egui_kittest::Harness<'static, crate::app::KtApp>, at: egui::Pos2| {
        h.hover_at(at);
        h.step();
        h.event(egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Secondary,
            pressed: true,
            modifiers: egui::Modifiers::NONE,
        });
        h.step();
        h.event(egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Secondary,
            pressed: false,
            modifiers: egui::Modifiers::NONE,
        });
    };
    press(&mut h, cell.center());
    h.step();
    // the menu stands for the frame that processes the release, and closes with the picker the
    // frame after (found at this apply, found-defects 1430): what the change DELIVERS here is the
    // hint's wiring — **Delete**'s words stand on `hint_into` (t4613 reads it) and are the
    // catalog's own, in the five languages (part 3); the person-level hover waits for the menu's
    // cure, the row holds it
    let ren = tr(k::fx::RENAME_PRESET).to_string();
    assert!(
        h.query_all_by_label_contains(&ren).next().is_some() && h.query_all_by_label_contains(&del).next().is_some(),
        "the context menu of the person's own preset holds no Rename/Delete in its live frame"
    );

    // 3) the fit in the five languages (the review's A8): each key's five lines, laid out as the
    // status line lays them, against the strip's rect — no hover needed
    for lang in crate::i18n::Lang::ALL {
        crate::i18n::set_lang(lang);
        let lines = [
            tr(k::msg::PRESET_FACTORY).to_string(),
            tr(k::fx::DELETE_PRESET_HINT).to_string(),
            format!("Chromatic aberration: {}", tr(k::fx::SLOT_HINT)),
        ];
        for line in &lines {
            let galley = h.ctx.fonts_mut(|f| {
                f.layout_no_wrap(line.clone(), egui::FontId::proportional(12.0), egui::Color32::WHITE)
            });
            assert!(
                galley.size().x <= room,
                "a catalog line does not fit the status strip: {line:?} is {:.0} of {room:.0} points",
                galley.size().x
            );
        }
    }
    crate::i18n::set_lang(crate::i18n::Lang::En);
}

/// t5102 (dot-memo-popups, task 1.4; the change's t4642): a preset's name is read whole in the
/// status line in all THREE of its forms — the button (no picture, or an audio preset), the caption
/// under its picture in the Presets row, and a single-effect preset's cell under its effect's card —
/// and the morpher's cut source name is read whole too. The check is the layout's own
/// `Galley::elided` (the review's A7: `preview_cell` answers one small struct, and its three call
/// sites ask it the same way); on the single-effect cell the variant's hint follows the name, as on
/// a chip. The morpher's source has no other hint: the name alone.
/// - **PATH** the picker: hover a preset's caption in the Presets row → the whole name → type
///   "blur" → hover the preset's cell under the Blur card → the name, then what the cell inserts →
///   an audio event's picker: hover the preset's button → the whole name → the morpher's window, a
///   source with a long file name → hover the name → the status line says it whole
#[test]
fn t5102_a_preset_name_in_its_three_forms_and_the_morphers_source_are_read() {
    use crate::app::HintKind;
    use crate::i18n::{k, tr};
    use egui_kittest::kittest::Queryable;
    use kt_model::*;

    crate::plugins::install();
    let long_name = "A preset with a name far beyond any cell's room 0123456789";
    // one video preset of the person's own: one Blur slot, so the picker shows it both in the
    // Presets row and under the Blur card's strip
    let blur = crate::fx_registry::registry()
        .iter()
        .find(|e| e.name == "Blur")
        .expect("Blur in the registry")
        .template
        .clone();
    let video_block = kt_model::ops::FxChainBlock {
        slots: vec![kt_model::ops::FxSlotBlock {
            fx: blur,
            bypass: false,
            curves: Vec::new(),
            masks: Vec::new(),
        }],
        src_in: kt_time::Tick(0),
        fx_off: false,
        fx_in: Vec::new(),
    };

    // forms 2 and 3: a video event
    let mut h = crate::layout_tests::harness_lang_dt(crate::i18n::Lang::En, None);
    h.state_mut().presets.add(long_name, &video_block).expect("the preset is added");
    {
        let app = h.state_mut();
        let mut p = app.model.project().clone();
        p.media.push(MediaRef::new(MediaId(1), "synth:ramp"));
        let mut c = crate::node_editor_tests::clip(1, ClipKind::Video, vec![]);
        c.link_group = None;
        p.clips.push(c);
        p.validate().unwrap();
        app.model = kt_model::TimelineModel::new(p);
    }
    h.step();
    h.step();
    h.state_mut().open_fx_editor(ClipId(1));
    h.step();
    h.step();
    let add = tr(k::fxreg::ADD).to_string();
    h.get_by_label(&add).click();
    h.step();
    h.step();

    // form 2: the caption under the picture in the Presets row (the first cell of that name in the
    // tree: the Presets row stands before the gallery's cards)
    let cell = h
        .query_all_by_label_contains(long_name)
        .next()
        .expect("the preset is not in the Presets row")
        .rect();
    h.hover_at(cell.center());
    h.step();
    let (text, kind) = h.state().status_line_shown.clone();
    assert_eq!(kind, HintKind::Hover, "the preset's caption hint is not a hover hint");
    assert_eq!(text, long_name, "the preset's caption in the Presets row does not say the whole name");

    // form 3: a single-effect preset's cell under its effect's card — the search that a person
    // types, the last cell of that name in the tree (the card's strip stands after the Presets row)
    h.event(egui::Event::Text("blur".into()));
    h.step();
    h.step();
    let cell = h
        .query_all_by_label_contains(long_name)
        .last()
        .expect("the preset's cell is not under the Blur card")
        .rect();
    h.hover_at(cell.center());
    h.step();
    let (text, kind) = h.state().status_line_shown.clone();
    assert_eq!(kind, HintKind::Hover, "the single-effect cell's hint is not a hover hint");
    let want = format!("{long_name}: {}", tr(k::fxreg::VAR_HINT));
    assert_eq!(text, want, "the cell under the effect's card does not say the name, then its own hint");
    drop(h);

    // form 1: the button — an AUDIO event's picker, where a preset has no picture
    let audio = crate::fx_registry::registry()
        .iter()
        .find(|e| e.audio && !e.video)
        .expect("an audio-only kind in the registry")
        .template
        .clone();
    let audio_block = kt_model::ops::FxChainBlock {
        slots: vec![kt_model::ops::FxSlotBlock {
            fx: audio,
            bypass: false,
            curves: Vec::new(),
            masks: Vec::new(),
        }],
        src_in: kt_time::Tick(0),
        fx_off: false,
        fx_in: Vec::new(),
    };
    let mut h = crate::layout_tests::harness_lang_dt(crate::i18n::Lang::En, None);
    h.state_mut().presets.add(long_name, &audio_block).expect("the audio preset is added");
    {
        let app = h.state_mut();
        let mut p = app.model.project().clone();
        p.media.push(MediaRef::new(MediaId(1), "synth:sine"));
        let mut c = crate::node_editor_tests::clip(1, ClipKind::Audio, vec![]);
        c.link_group = None;
        p.clips.push(c);
        p.validate().unwrap();
        app.model = kt_model::TimelineModel::new(p);
    }
    h.step();
    h.step();
    h.state_mut().open_fx_editor(ClipId(1));
    h.step();
    h.step();
    let add = tr(k::fxreg::ADD).to_string();
    h.get_by_label(&add).click();
    h.step();
    h.step();
    let button = h
        .query_all_by_label_contains("A preset with a name")
        .next()
        .expect("the audio preset's button is not in the picker")
        .rect();
    h.hover_at(button.center());
    h.step();
    let (text, kind) = h.state().status_line_shown.clone();
    assert_eq!(kind, HintKind::Hover, "the preset button's hint is not a hover hint");
    assert_eq!(text, long_name, "the preset's button does not say the whole name");
    drop(h);

    // the morpher's source: a cut name read whole (the name has no other hint). The scene is
    // t218's proven one (one video clip, the morpher pushed whole), and the substitution goes
    // through `set_morph_source_file`, the one step a file outside the project takes
    let long_file = "the-morphers-substituted-source-with-a-very-long-file-name-0123456789.webm";
    let mut h = crate::layout_tests::harness_lang_dt(crate::i18n::Lang::En, None);
    {
        let app = h.state_mut();
        let mut p = app.model.project().clone();
        p.media.push(MediaRef::new(MediaId(1), "synth:ramp"));
        let mut a = crate::node_editor_tests::clip(1, ClipKind::Video, vec![]);
        a.link_group = None;
        p.clips.push(a);
        p.ensure_tracks(LaneKind::Morph, 1);
        p.morphers.push(MorpherEvent {
            id: MorphId(1),
            lane: 0,
            start: kt_time::Tick(0),
            duration: kt_time::Tick(180_000),
            targets: MorphTargets::Clips { ids: vec![ClipId(1)] },
            patch: MorphPatch {
                media: None,
                source_in_delta: kt_time::Tick(0),
                absolute_source_in: None,
                ..Default::default()
            },
            timed: false,
            strength: 1.0,
            fade_in: kt_time::Tick::ZERO,
            fade_out: kt_time::Tick::ZERO,
            enabled: true,
        });
        p.validate().unwrap();
        app.model = kt_model::TimelineModel::new(p);
        app.open_morph_editor(MorphId(1));
    }
    h.step();
    h.step();
    {
        let app = h.state_mut();
        app.set_morph_source_file(MorphId(1), &format!("/clips/{long_file}"));
    }
    h.step();
    h.step();
    // the row's label paints but its accessible node is not in the tree: the hover reads the
    // PAINTED text's rectangle (t3759's door — what is drawn is what is checked), and the scene's
    // premise is asserted on the painted galley itself: the name IS cut. The name is painted three
    // times (the bin card's caption, the strip's head chip and the row itself): the row is the one
    // ON THE LINE of the "New source:" label, inside the window. The row's place stood still
    // through the apply's debug runs — one capture, one hover, no frames counted for a condition
    let win = h.ctx.memory(|m| m.area_rect(egui::Id::new(("morph", 1)))).expect("the morpher window");
    let painted = crate::reach_tests::painted_texts(&h);
    let new_src = painted
        .iter()
        .find(|t| t.src == tr(k::mrph::NEW_SOURCE) && win.contains(t.rect.center()))
        .map(|t| t.rect.center().y)
        .expect("the New source row is not drawn in the window");
    let label = painted
        .iter()
        .find(|t| {
            t.src.starts_with("the-morphers-substituted")
                && win.contains(t.rect.center())
                && (t.rect.center().y - new_src).abs() < 10.0
        })
        .map(|t| {
            assert!(t.elided, "the morpher's source name is not cut in its place");
            t.rect
        })
        .expect("the morpher's source name is not drawn in the window");
    h.hover_at(label.center());
    h.step();
    let (text, kind) = h.state().status_line_shown.clone();
    assert_eq!(kind, HintKind::Hover, "the morpher's source hint is not a hover hint");
    assert_eq!(text, long_file, "the morpher's cut source name is not read whole in the status line");
}

/// t5103 (dot-memo-popups, task 2.1; the change's t4643): the whole hash can be read, selected and
/// copied. Under the sentence the 64 characters stand in a monospace label that follows the style
/// (`i18n::set_lang_ctx` turns label selection off for a right-to-left language, where labels lie
/// in the visual order), and **Copy** puts exactly those 64 characters on the clipboard through
/// `Context::copy_text` — the test reads the copy from the frame's output commands
/// (`OutputCommand::CopyText`), never from a widget's state. The button's hint is in the status
/// line. Narrowed as far as the window goes (its real floor is the actions row, ~460 points; the
/// declared least is 400), where the label wraps anywhere, both ways still copy.
/// - **PATH** View → FFmpeg… → under "Download gets … checks SHA-256 4d2060a8…" the whole hash
///   stands in monospace, **Copy** beside it → hover Copy → the status line says what it does →
///   press Copy → the clipboard holds the 64 characters → drag over the hash, Ctrl+C → the same →
///   drag the window's corner to its least width → Copy and the selection again → the same → the
///   Arabic window: Copy works and its hint is in the status line; a drag over the hash selects
///   nothing (the style's rule)
#[test]
fn t5103_the_whole_hash_is_read_selected_and_copied() {
    use crate::app::HintKind;
    use crate::ffmpeg_setup::{PINNED_ARCHIVE, PINNED_SHA256, PINNED_SIZE, PINNED_URLS, PINNED_VERSION};
    use crate::i18n::{k, tr};
    use egui_kittest::kittest::Queryable;

    // The text the frame put on the clipboard, straight from the output's commands.
    let copied = |h: &egui_kittest::Harness<'static, crate::app::KtApp>| {
        h.output().platform_output.commands.iter().find_map(|c| match c {
            egui::OutputCommand::CopyText(t) => Some(t.clone()),
            _ => None,
        })
    };
    // A drag across the label selects it (a double click would take a word — the hash is one).
    let select_hash = |h: &mut egui_kittest::Harness<'static, crate::app::KtApp>| {
        let r = h
            .query_all_by_label_contains(&PINNED_SHA256[..24])
            .next()
            .expect("the whole hash is not drawn")
            .rect();
        let from = egui::pos2(r.left() + 3.0, r.top() + 3.0);
        let to = egui::pos2(r.right() - 3.0, r.bottom() - 3.0);
        h.hover_at(from);
        h.step();
        h.event(egui::Event::PointerButton {
            pos: from,
            button: egui::PointerButton::Primary,
            pressed: true,
            modifiers: egui::Modifiers::NONE,
        });
        h.step();
        for t in [0.4, 0.7, 1.0] {
            h.event(egui::Event::PointerMoved(from + (to - from) * t));
            h.step();
        }
        h.event(egui::Event::PointerButton {
            pos: to,
            button: egui::PointerButton::Primary,
            pressed: false,
            modifiers: egui::Modifiers::NONE,
        });
        h.step();
        // the platform's Ctrl+C arrives as the input's `Event::Copy` (eframe translates it);
        // the label's selection copies on exactly that event
        h.event(egui::Event::Copy);
        h.step();
    };

    // a left-to-right language: read, hint, copy by the button and by a selection
    let (mut h, dir) = ffmpeg_window(
        "t5103",
        PINNED_URLS.iter().map(|u| u.to_string()).collect(),
        PINNED_SHA256.into(),
        Some(PINNED_SIZE),
    );
    let shown = crate::layout_tests::shown_texts(&h);
    assert!(shown.iter().any(|t| t == PINNED_SHA256), "the whole hash is not shown under the sentence: {shown:?}");
    let copy = tr(k::controls::code::COPY).to_string();
    let hint = tr(k::ffmpeg::COPY_HASH_HINT).to_string();
    let b = h.get_by_label(&copy).rect();
    h.hover_at(b.center());
    h.step();
    let (text, kind) = h.state().status_line_shown.clone();
    assert_eq!(kind, HintKind::Hover, "the Copy button's hint is not a hover hint");
    assert_eq!(text, hint, "what Copy does is not in the status line");
    h.get_by_label(&copy).click();
    h.step();
    assert_eq!(copied(&h).as_deref(), Some(PINNED_SHA256), "Copy did not put the 64 characters on the clipboard");
    select_hash(&mut h);
    assert_eq!(copied(&h).as_deref(), Some(PINNED_SHA256), "the selection did not copy the 64 characters");

    // the least width: the hash label breaks anywhere, so it is not the floor; the window's real
    // floor is its actions row (four buttons in one non-wrapping row, ~460 points, pre-existing) —
    // the declared least (400) sits under it. Narrowed as far as the window goes, both ways copy
    let layer = egui::LayerId::new(egui::Order::Middle, egui::Id::new("kt_ffmpeg"));
    let r0 = crate::window_fill_tests::window_rect(&h, layer);
    crate::window_fill_tests::drag_corner(
        &mut h,
        r0.right_bottom() - egui::vec2(2.0, 2.0),
        egui::pos2(r0.left() + 300.0, r0.bottom()),
    );
    let r1 = crate::window_fill_tests::window_rect(&h, layer);
    assert!(
        r1.width() < 560.0 && r1.width() <= 470.0,
        "the window did not shrink to its floor: {:.0}",
        r1.width()
    );
    h.get_by_label(&copy).click();
    h.step();
    assert_eq!(copied(&h).as_deref(), Some(PINNED_SHA256), "Copy at the least width");
    select_hash(&mut h);
    assert_eq!(copied(&h).as_deref(), Some(PINNED_SHA256), "the selection at the least width");
    let _ = std::fs::remove_dir_all(&dir);

    // Arabic: the button copies and is hinted; the label selects nothing (the style's rule). The
    // style's rule itself is applied by `set_lang_ctx`, which the product runs at its start with
    // eframe's creation context — the harness drives the same fn (layout_tests 1916's door)
    let mut h = crate::layout_tests::harness_lang_dt(crate::i18n::Lang::Ar, None);
    crate::i18n::set_lang_ctx(&h.ctx, crate::i18n::Lang::Ar);
    h.step();
    {
        let ui = &mut h.state_mut().ffmpeg_ui;
        ui.os = kt_ffmpeg::search::Os::Windows;
        ui.download_root = dir.join("ffmpeg");
        ui.choice_file = dir.join("choice.txt");
        ui.test_open = Some(Vec::new());
        ui.source = crate::ffmpeg_setup::DownloadSource {
            urls: PINNED_URLS.iter().map(|u| u.to_string()).collect(),
            sha256: PINNED_SHA256.into(),
            version: PINNED_VERSION.into(),
            size: Some(PINNED_SIZE),
            archive: PINNED_ARCHIVE.into(),
        };
        ui.open = true;
    }
    h.step();
    h.step();
    assert!(
        !h.ctx.global_style().interaction.selectable_labels,
        "the style left the labels selectable in a right-to-left language"
    );
    let shown = crate::layout_tests::shown_texts(&h);
    assert!(shown.iter().any(|t| t == PINNED_SHA256), "the whole hash is not shown in Arabic: {shown:?}");
    // a drag over the hash selects nothing: Ctrl+C copies nothing
    select_hash(&mut h);
    assert_eq!(copied(&h), None, "a drag over the hash selected text in a right-to-left language");
    let copy = tr(k::controls::code::COPY).to_string();
    let b = h.get_by_label(&copy).rect();
    h.hover_at(b.center());
    h.step();
    let (text, kind) = h.state().status_line_shown.clone();
    assert_eq!(kind, HintKind::Hover, "the Copy button's hint is not a hover hint");
    assert_eq!(text, tr(k::ffmpeg::COPY_HASH_HINT), "what Copy does is not in the status line");
    h.get_by_label(&copy).click();
    h.step();
    assert_eq!(copied(&h).as_deref(), Some(PINNED_SHA256), "Copy in Arabic");
    let _ = std::fs::remove_dir_all(&dir);
}

/// Test 4922 (color-curves; capability `ui-reach`): the base of the point gestures is ONE — the
/// grab radius is defined once in `point_gestures`, and both editors of points take their
/// gestures from it. The keyframe graph keeps no constant of its own, and no second grab
/// constant exists anywhere (color-curves D6, item 221: two editors that each kept their own
/// gestures drifted apart).
#[test]
fn t4922_point_gestures_are_one_module() {
    let root = workspace_root();
    let pg = std::fs::read_to_string(root.join("apps/kt-app/src/point_gestures.rs"))
        .expect("the shared module exists");
    assert!(pg.contains("pub const GRAB_PX: f32 = 9.0"), "the grab radius lives in the shared module");

    let auto = std::fs::read_to_string(root.join("apps/kt-app/src/automation.rs")).expect("automation.rs");
    assert!(
        !auto.contains("KEY_GRAB_PX"),
        "the keyframe graph keeps no grab constant of its own"
    );
    assert!(
        auto.contains("point_gestures::hit") && auto.contains("point_gestures::press"),
        "the keyframe graph takes its hit and press from the shared module"
    );

    let ce = std::fs::read_to_string(root.join("apps/kt-app/src/curve_editor.rs")).expect("curve_editor.rs");
    assert!(
        ce.contains("point_gestures::press") && ce.contains("point_gestures::hit"),
        "the curve editor takes its gestures from the shared module"
    );

    // defined ONCE: no other source names the constant
    let mut files: Vec<String> = Vec::new();
    for dir in ["libs", "apps"] {
        collect_rs(&root.join(dir), &mut files);
    }
    let mut defs: Vec<String> = files
        .iter()
        .filter(|rel| !rel.ends_with("_tests.rs") && !rel.contains("/tests/"))
        .filter(|rel| {
            let src = strip_comments(&std::fs::read_to_string(root.join(rel)).expect(rel));
            src.contains("const GRAB_PX")
        })
        .cloned()
        .collect();
    defs.sort();
    assert_eq!(
        defs,
        vec!["apps/kt-app/src/point_gestures.rs".to_string()],
        "GRAB_PX is defined exactly once: {defs:?}"
    );
}

/// The row's door: the small LINK button beside the value, clicked at its probe rect; the
/// menu that opens is probed the same way (egui popups carry no accessibility labels).
pub(crate) fn open_row_menu(h: &mut egui_kittest::Harness<'static, crate::app::KtApp>, param: &str) {
    // the harness quirk: the click right after a popup of this button has closed is
    // swallowed by egui (the id's memory holds it) — a person clicks a second time and
    // the door opens; the probes are cleared, a previous open would answer stale
    let b = crate::widgets::field_probe::rect_of(&format!("row.drive_by.{param}"))
        .unwrap_or_else(|| panic!("the {param} row has no binding door"));
    let at = b.center();
    crate::widgets::field_probe::clear_seen();
    click_at(h, at);
    let open = crate::widgets::field_probe::rect_of("row.curve").is_some()
        || crate::widgets::field_probe::rect_of("row.unlink").is_some();
    if !open {
        crate::widgets::field_probe::clear_seen();
        click_at(h, at);
    }
    h.step();
    h.step();
}

/// Test 5106 (property-system): the binding door ON THE ROW — a plain numeric row gains
/// the curve with its link in ONE gesture (one undo step), the mark names the driver at
/// the row, "Unlink" from the row returns the keys. The block's door (t788) needed a curve
/// created first; the owner's z6: «we seem to have tried already but I do not really see any results».
#[test]
fn t5106_the_row_menu_binds_in_one_gesture() {
    let mut h = crate::layout_tests::harness_with_fx_window_two_slots();
    h.step();
    // slot 1's radius gets a UNIQUE value: the freshly bound row's field must show the
    // RESOLVED 37 at once (C33) — the raw curve has no keys, a zero lies about the state
    {
        let app = h.state_mut();
        let mut p = app.model.project().clone();
        p.clips[0].fx[1] = kt_model::FxInstance::blur(37);
        app.model = kt_model::TimelineModel::new(p);
    }
    h.step();
    let none_before = h.state().model.project().clips[0].fx_auto[0].len();
    // the door on the RADIUS_Y row (the picker's own first on-screen door), the leader slot
    // 1's RADIUS — the unique 37 above
    let param = "row.drive_by.radius_y";
    let probe = "auto.link.self/fx1/radius";

    // --- the GESTURE: the LINK button beside the value; the picker names the row AND its
    // place — the second Blur of the chain is “Blur 2”. The row had no curve: the same
    // gesture creates the curve with its link.
    open_row_menu(&mut h, "radius_y");
    let src = crate::widgets::field_probe::rect_of(probe)
        .expect("the picker does not offer the neighbour's row");
    click_at(&mut h, src.center());
    h.step();
    h.step();
    let c = &h.state().model.project().clips[0].fx_auto[0];
    assert_eq!(c.len(), none_before + 1, "the curve with its link was not created");
    assert!(
        matches!(&c.last().unwrap().source, kt_model::CurveSource::Link { path, .. } if path == "self/fx1/radius"),
        "the link did not land on the row's curve: {:?}", c.last().unwrap().source
    );
    // the field shows the RESOLVED value at once (C33): the leader is slot 1's radius, the
    // unique 37 — read INSIDE the driven row's field rect, so the strip's own 37 cannot
    // answer for it
    let field = crate::widgets::field_probe::rect_of(param).expect("no probe of the driven field");
    let inside: Vec<String> = painted_texts(&h)
        .into_iter()
        .filter(|t| t.rect.intersects(field))
        .map(|t| t.src)
        .collect();
    assert!(
        inside.iter().any(|t| t.contains("37")),
        "the freshly bound field does not show the resolved value inside its rect: {inside:?}"
    );
    let depth = h.state().model.undo_depth();
    h.state_mut().undo();
    let c = &h.state().model.project().clips[0].fx_auto[0];
    assert_eq!(c.len(), none_before, "one undo did not remove the curve with its link");
    assert!(h.state().model.undo_depth() < depth, "undo depth did not move");

    // --- the MARK: a driven row names its driver at itself (the binding staged as the
    // gesture above leaves it, one popup interaction per staged state)
    {
        let app = h.state_mut();
        let mut p = app.model.project().clone();
        p.clips[0].fx_auto[0].push(kt_model::ParamCurve {
            param: "radius_y".into(),
            keys: Vec::new(),
            source: kt_model::CurveSource::Link { path: "self/fx1/radius_y".into(), expr: None, stops: Vec::new() },
        });
        app.model = kt_model::TimelineModel::new(p);
    }
    h.step();
    h.step();
    let texts: Vec<String> = painted_texts(&h).into_iter().map(|t| t.src).collect();
    assert!(
        texts.iter().any(|t| t.contains("<- ")),
        "no row names its driver at itself: {texts:?}"
    );

    // --- "Unlink" from the row: the door's own item (the block keeps an Unlink of its own
    // at another place); the row's field shows the driven value while it stands
    open_row_menu(&mut h, "radius_y");
    let unlink = crate::widgets::field_probe::rect_of("row.unlink")
        .expect("the driven row's door has no Unlink");
    click_at(&mut h, unlink.center());
    h.step();
    h.step();
    let c = &h.state().model.project().clips[0].fx_auto[0];
    assert!(c.last().map(|c| c.source.is_keys()).unwrap_or(false), "Unlink from the row did not return the keys");

}




/// Test 5107 (property-system): the Bindings section of the effects window — IN and OUT in
/// one place, "show" opens the row's carrier in the block, remove in one click, and an
/// event without bindings shows the section OPEN with one line (the owner's z6: no place
/// answered "what drives what"). The section shows at the harness's own window size (the
/// t4606 cure): no wheel is needed to reach it, as a person does not need one.
#[test]
fn t5107_the_bindings_section_lists_shows_and_removes() {
    use crate::i18n::{k, tr};
    use kt_model::*;
    let mut h = crate::layout_tests::harness_with_fx_window_two_slots();
    {
        // event 2's blur row drives event 3's geometry; event 3's geometry row drives
        // event 1's blur — IN and OUT at once
        let app = h.state_mut();
        let mut p = app.model.project().clone();
        let third = {
            let mut c = crate::layout_tests::sample_clip(ClipId(3));
            c.start = kt_time::Tick(4 * 90_000);
            c
        };
        p.clips.push(third);
        let mut p2 = p.clone();
        let a = p2.clips.edit_where(|c| c.id == ClipId(1)).unwrap();
        a.fx_auto[0].push(ParamCurve {
            param: "radius_x".into(),
            keys: Vec::new(),
            source: CurveSource::Link { path: "3/geometry/zoom".into(), expr: None, stops: Vec::new() },
        });
        let c3 = p2.clips.edit_where(|c| c.id == ClipId(3)).unwrap();
        c3.geometry_auto.push(ParamCurve {
            param: "pos_x".into(),
            keys: Vec::new(),
            source: CurveSource::Link { path: "1/fx0/radius".into(), expr: None, stops: Vec::new() },
        });
        p2.validate().expect("the staged bindings validate");
        app.model = kt_model::TimelineModel::new(p2);
    }
    for _ in 0..4 {
        h.step();
    }
    // the section stands with the anchor's own form, after its masks (the t4606 cure):
    // listed, and VISIBLE in the window's body — the person does not wheel for it
    assert!(crate::widgets::field_probe::rect_of("grp.bindings").is_some(), "no Bindings section");
    let fx_body = |h: &egui_kittest::Harness<'_, crate::app::KtApp>, clip: ClipId| {
        crate::widgets::fill_probe::get(
            &h.ctx,
            egui::LayerId::new(egui::Order::Middle, egui::Id::new(("fx", clip))),
        )
        .expect("no body probe of the fx window")
    };
    let body1 = fx_body(&h, ClipId(1));
    let inside = |r: egui::Rect, b: egui::Rect| r.top() >= b.top() - 1.0 && r.bottom() <= b.bottom() + 1.0;
    let in_rect = crate::widgets::field_probe::rect_of("bindings.in.3/geometry/zoom")
        .expect("the IN binding is not listed");
    assert!(inside(in_rect, body1), "the IN binding is listed outside the body: {in_rect:?}");
    let out_rect = crate::widgets::field_probe::rect_of("bindings.out.1/fx0/radius")
        .expect("the OUT binding is not listed");
    assert!(inside(out_rect, body1), "the OUT binding is listed outside the body: {out_rect:?}");

    // --- "Show" on the IN line: the row's carrier is selected and its curve opens in
    // the block (the delta named this consequence; it was asserted by no test). The
    // block switches to slot 0's curves: its driven curve's caption joins the painted
    // texts ("radius_x <- 3/geometry/zoom" — the toolbar paints the address, the
    // section's row paints the carrier's words, so the count tells the two apart)
    h.state_mut().fx_editors[0].selected.insert(ClipId(1), crate::widgets::ChainSel::Fx(1));
    h.step();
    h.step();
    let addr = "3/geometry/zoom";
    let with_addr = |h: &egui_kittest::Harness<'_, crate::app::KtApp>| {
        crate::reach_tests::painted_texts(h).into_iter().filter(|t| t.src.contains(addr)).count()
    };
    assert_eq!(with_addr(&h), 1, "slot 1's block already names the driven curve's address");
    // the section's buttons count by their own per-address probes ("bindings.show.<addr>",
    // "bindings.remove.<addr>"): the lessons panel's own "Show" stands inside the window's
    // rect here and a label query cannot tell the two apart — the probes are the section's
    let probe_count = |prefix: &str| {
        crate::widgets::field_probe::seen().into_iter().filter(|(n, _)| n.starts_with(prefix)).count()
    };
    let shows = probe_count("bindings.show.");
    assert_eq!(shows, 1, "the chain's IN entry carries one Show ({shows})");
    crate::reach_tests::click_at(&mut h, crate::widgets::field_probe::rect_of("bindings.show.3/geometry/zoom").expect("the Show button").center());
    h.step();
    h.step();
    assert_eq!(
        h.state().fx_editors[0].selected.get(&ClipId(1)),
        Some(&crate::widgets::ChainSel::Fx(0)),
        "Show did not select the row's carrier: {:?}",
        h.state().fx_editors[0].selected.get(&ClipId(1))
    );
    assert!(with_addr(&h) >= 2, "Show did not open the carrier's curve in the block");

    // --- the masks' IN entries carry remove WITHOUT show (the delta; the re-review's
    // must-fix): a picture mask's row driven by the event's own slot — listed, and no
    // Show button on its row (a button that does nothing is a lie about the state)
    {
        let app = h.state_mut();
        let mut p = app.model.project().clone();
        let a = p.clips.edit_where(|c| c.id == ClipId(1)).unwrap();
        let mut m = kt_model::Mask::new(1, "probe", kt_model::MaskShape::Rect { cx: 0.5, cy: 0.5, w: 0.5, h: 0.5, rot: 0.0, round: 0.0 });
        m.auto.push(ParamCurve {
            param: "feather".into(),
            keys: Vec::new(),
            source: CurveSource::Link { path: "self/fx1/radius_y".into(), expr: None, stops: Vec::new() },
        });
        a.masks.picture.push(m);
        p.validate().expect("the staged mask binding validates");
        app.model = kt_model::TimelineModel::new(p);
    }
    h.step();
    h.step();
    let mask_rect = crate::widgets::field_probe::rect_of("bindings.in.self/fx1/radius_y")
        .expect("the mask's IN binding is not listed");
    assert!(inside(mask_rect, body1), "the mask's IN binding is listed outside the body: {mask_rect:?}");
    let shows = probe_count("bindings.show.");
    assert_eq!(shows, 1, "the masks' IN entry must have remove without show: {shows} Show buttons");
    let removes = probe_count("bindings.remove.");
    assert!(removes >= 3, "the mask's entry lost its remove ({removes})");

    // remove the OUT binding: one click, the remote row's curve returns to keys
    // (the LAST remove button belongs to the OUT list: the IN rows draw first)
    crate::reach_tests::click_at(&mut h, crate::widgets::field_probe::rect_of("bindings.remove.1/fx0/radius").expect("the OUT entry's Remove").center());
    h.step();
    h.step();
    let a = &h.state().model.project().clips.iter().find(|c| c.id == ClipId(1)).unwrap().clone();
    // the LAST remove button belongs to the OUT list: the remote geometry row returns to keys
    let c3 = &h.state().model.project().clips.iter().find(|c| c.id == ClipId(3)).unwrap().clone();
    assert!(
        c3.geometry_auto.iter().all(|c| c.param != "pos_x" || c.source.is_keys()),
        "the OUT remove did not return the remote row to keys: {:?}", c3.geometry_auto
    );
    let _ = a;

    // --- the empty state (k::fx::bindings_none): an event with no bindings shows the
    // section OPEN with its one line — the header's first frame keeps the fold in egui,
    // so both branches open; the line is painted INSIDE the body, where a person reads it.
    // A fresh event: clip 2 is a member of clip 1's window (the link partners share one),
    // and its own window would not open
    h.state_mut().fx_editors[0].open = false;
    h.step();
    {
        let app = h.state_mut();
        let mut p = app.model.project().clone();
        p.clips.push(crate::layout_tests::sample_clip(ClipId(4)));
        app.model = kt_model::TimelineModel::new(p);
    }
    h.step();
    h.state_mut().open_fx_editor(ClipId(4));
    for _ in 0..3 {
        h.step();
    }
    assert!(crate::widgets::field_probe::rect_of("grp.bindings").is_some(), "no Bindings section on an event without bindings");
    let body2 = fx_body(&h, ClipId(4));
    let none_line = painted_texts(&h)
        .into_iter()
        .find(|t| t.src == tr(k::fx::BINDINGS_NONE))
        .expect("the no-bindings line is not painted");
    assert!(
        inside(none_line.rect, body2),
        "the no-bindings line stands outside the window's body: {:?} against {body2:?}",
        none_line.rect
    );
}

// ---- auto-ducking-by-role: the section (t3915) ----

/// t3915 (ui-reach): the person opens Auto-ducking on the background track from the row menu,
/// ticks the two speech tracks as the key (the −12 stays), picks "Raise by 6 dB" during titles —
/// the window's edits are the model's (one session, one undo), and the bands appear: the curve
/// dips under the speech and rises over the still marked Title. The delta's PATH, on our scene.
#[test]
fn t3915_set_up_the_sections_by_mouse() {
    let mut h = crate::layout_tests::harness_ducking_scene();
    let depth = h.state().model.undo_depth();
    let music = {
        let p = h.state().model.project();
        p.tracks.iter().find(|t| t.name == "Музыка").unwrap().id
    };
    let s1 = {
        let p = h.state().model.project();
        p.tracks.iter().find(|t| t.name == "Речь 1").unwrap().id
    };
    let s2 = {
        let p = h.state().model.project();
        p.tracks.iter().find(|t| t.name == "Речь 2").unwrap().id
    };

    // the row menu of the background track carries the industry name (rule 21)
    let g = h.state().tl_geom.clone().expect("geometry");
    let audio_rank = h
        .state()
        .model
        .project()
        .tracks
        .iter()
        .filter(|t| t.kind == kt_model::LaneKind::Audio)
        .position(|t| t.name == "Музыка")
        .expect("the music track is not on the board") as u32;
    let mrow = g.row_of((kt_model::LaneKind::Audio, audio_rank)).expect("the music row");
    let pos = egui::pos2(g.rect.left() - 30.0, g.row_center_y(mrow));
    crate::reach_tests::right_click(&mut h, pos);
    let r = crate::widgets::field_probe::rect_of("track.menu.ducking")
        .unwrap_or_else(|| panic!("the row menu has no Auto-ducking item"));
    h.drag_at(r.center());
    h.step();
    h.drop_at(r.center());
    h.step();
    h.step();

    // THE SECTION: the key list carries the named tracks; tick the two speech tracks.
    // The section sits IN the body's scroll (windows-fill-their-area): give the window room
    // by its corner FIRST — a press below the fold is lost
    let layer = egui::LayerId::new(egui::Order::Middle, egui::Id::new(("track_window", music.0)));
    crate::window_fill_tests::enlarge(&mut h, layer, 700.0, 1360.0);
    h.step();
    h.step();
    // the section reaches below the fold: the wheel over the body scrolls it into view
    let wr = crate::window_fill_tests::window_rect(&h, layer);
    h.hover_at(egui::pos2(wr.center().x, wr.top() + 300.0));
    h.step();
    for _ in 0..8 {
        h.event(egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: egui::vec2(0.0, -60.0),
            modifiers: egui::Modifiers::NONE,
            phase: egui::TouchPhase::Move,
        });
        h.step();
    }
    // the rects from before the drag and the scroll are stale: the section moved
    crate::widgets::field_probe::clear_seen();
    h.step();
    for name in ["duck.key", "duck.reduce"] {
        crate::widgets::field_probe::forget(name);
    }
    h.step();
    let reduce = crate::widgets::field_probe::rect_of("duck.reduce")
        .unwrap_or_else(|| panic!("the Auto-ducking section is not in the track window"));
    assert!(reduce.width() > 10.0, "the section's Down-by control is not drawn");

    // THE KEY SET lives in a multi-select combo (the R.65's own widget class): open it, tick
    // the two speech tracks, close it by the combo (the popup stays open for the next tick)
    crate::widgets::field_probe::forget("duck.key.tracks");
    h.step();
    let combo = crate::widgets::field_probe::rect_of("duck.key.tracks")
        .unwrap_or_else(|| panic!("the key set has no combo"));
    h.drag_at(combo.center());
    h.step();
    h.drop_at(combo.center());
    h.step();
    h.step();
    for (probe, id) in [(format!("duck.key.{}", s1.0).leak(), s1), (format!("duck.key.{}", s2.0).leak(), s2)] {
        let _ = id;
        crate::widgets::field_probe::forget(probe);
        h.step();
        let r = crate::widgets::field_probe::rect_of(probe)
            .unwrap_or_else(|| panic!("the key list has no {probe}"));
        h.drag_at(r.center());
        h.step();
        h.drop_at(r.center());
        h.step();
        h.step();
        let mut keys: Vec<String> = crate::widgets::field_probe::seen().into_iter().map(|(n, _)| n).filter(|k| k.starts_with("duck")).collect();
        keys.sort();
        eprintln!("AFTER {probe}: {keys:?}");
    }
    h.drag_at(combo.center());
    h.step();
    h.drop_at(combo.center());
    h.step();
    h.step();
    {
        let d = h.state().model.project().track(music).unwrap().ducking.clone();
        let d = d.expect("ticking the key tracks did not create the ducking");
        assert_eq!(d.content.key.tracks, vec![s1, s2], "the key set is not the two speech tracks");
        assert_eq!(d.content.reduce_db, -12.0, "the default reduction is not −12");
    }

    // DURING TITLES: the action row's chips (the industry's words in Russian, the
    // harness runs in Russian — harness_lang_dt)
    let mut seen = false;
    let deadline = kt_time::test_deadline();
    while std::time::Instant::now() < deadline && !seen {
        h.step();
        seen = crate::widgets::field_probe::rect_of("duck.act.0.1").is_some();
    }
    assert!(seen, "the action picker's Raise chip is not drawn");
    crate::widgets::field_probe::forget("duck.act.0.1");
    h.step();
    let r = crate::widgets::field_probe::rect_of("duck.act.0.1").expect("the Raise chip vanished");
    h.drag_at(r.center());
    h.step();
    h.drop_at(r.center());
    h.step();
    h.step();
    {
        let d = h.state().model.project().track(music).unwrap().ducking.clone().expect("the ducking vanished");
        let Some(first) = d.titles.first() else { panic!("no title rule") };
        assert_eq!(first.roles, vec![kt_model::ROLE_TITLE.to_string()], "the rule is not on Title");
        assert!(matches!(first.rule, kt_model::TitleAction::Raise(x) if (x - 6.0).abs() < 1e-9), "the raise is not +6: {:?}", first.rule);
    }

    // THE BANDS: the curve for the background track lands and dips/rises as the rules say
    let mut seen = None;
    let deadline = kt_time::test_deadline();
    while std::time::Instant::now() < deadline {
        h.step();
        if let Some(c) = h.state().band_curve_of(music) {
            seen = Some(c);
            break;
        }
    }
    let curve = seen.expect("the band curve never landed");
    // the scene is SHORT (the events end at 0.667 s): the key is on from the start, the still's
    // raise [0.33, 1.0) rides over the duck, and the band relaxes toward unity at the tail
    let at = |sec: f64| curve[(sec * 48_000.0 / 1024.0).min((curve.len() - 1) as f64) as usize] as f64;
    if std::env::var("KT_BAND_DEBUG").is_ok() {
        let pts: Vec<String> = (0..curve.len()).map(|i| format!("{:.3}", curve[i])).collect();
        eprintln!("band curve ({}): {}", curve.len(), pts.join(" "));
    }
    let under = at(0.15);
    assert!((under - 0.251).abs() < 0.04, "under the speech the band is −12 dB (0.251): {under}");
    let risen = at(0.5);
    assert!((risen - 0.5).abs() < 0.08, "over the marked title the band is the duck + 6 dB (0.5): {risen}");
    let tail = curve[curve.len() - 1] as f64;
    assert!(tail > under + 0.2, "the band relaxes toward unity at the tail: {tail} against {under}");

    // ONE UNDO takes the whole session's edits back
    let steps = h.state().model.undo_depth() - depth;
    for _ in 0..steps {
        h.state_mut().undo();
    }
    h.step();
    assert!(
        h.state().model.project().track(music).unwrap().ducking.is_none(),
        "the undo did not take the ducking back"
    );

    // CANCEL (the field's own contract — "Cancel rolls back the WHOLE session"): the clause
    // above is Ctrl+Z, not the window's button. The session continues: the window is still
    // open, tick the key once more — the model carries the ducking live — and Cancel must
    // return it to the snapshot taken at opening (None here).
    crate::widgets::field_probe::forget("duck.key.tracks");
    h.step();
    let combo = crate::widgets::field_probe::rect_of("duck.key.tracks")
        .unwrap_or_else(|| panic!("the key set's combo is gone after the undo"));
    h.drag_at(combo.center());
    h.step();
    h.drop_at(combo.center());
    h.step();
    h.step();
    let probe: &'static str = format!("duck.key.{}", s1.0).leak();
    crate::widgets::field_probe::forget(probe);
    h.step();
    let r = crate::widgets::field_probe::rect_of(probe)
        .unwrap_or_else(|| panic!("the key list has no {probe} after the undo"));
    h.drag_at(r.center());
    h.step();
    h.drop_at(r.center());
    h.step();
    h.step();
    assert!(
        h.state().model.project().track(music).unwrap().ducking.is_some(),
        "ticking the key after the undo did not set the ducking again"
    );
    let r = crate::widgets::field_probe::rect_of("track.cancel")
        .unwrap_or_else(|| panic!("the track window has no Cancel"));
    h.drag_at(r.center());
    h.step();
    h.drop_at(r.center());
    h.step();
    h.step();
    assert!(
        h.state().model.project().track(music).unwrap().ducking.is_none(),
        "Cancel did not roll the ducking back — the field's contract is the WHOLE session"
    );
}

/// t4300 (auto-ducking-by-role 3.1a): marking is one gesture on anything (D9). The track's
/// chip, the selection's Role menu, "Mark the region as" on the ruler and the brush each mark
/// in ONE undo step and say so in the status line; the strip shows the role on every marked
/// thing; the section lists the count and "Show" selects; a new event on the marked track
/// carries the role (effective, D9.1).
#[test]
fn t4300_marking_is_one_gesture_on_anything() {
    use egui_kittest::kittest::Queryable;
    let mut h = crate::layout_tests::harness_marking_scene();
    let depth = h.state().model.undo_depth();
    let press = |h: &mut egui_kittest::Harness<'static, crate::app::KtApp>, r: egui::Rect| {
        h.drag_at(r.center());
        h.step();
        h.drop_at(r.center());
        h.step();
    };
    let (tit, music, still, inst, sound, cards) = {
        let d = h.state().model.document();
        let tit = d.tracks.iter().find(|t| t.name == "Титры").unwrap().id;
        let music = d.tracks.iter().find(|t| t.name == "Музыка").unwrap().id;
        let seq = d.sequences.iter().next().expect("the collapsed reel").id;
        let inst = d.clips.iter().find(|c| c.media == seq).map(|c| c.id).unwrap();
        (tit, music, kt_model::ClipId(1), inst, kt_model::ClipId(7), [kt_model::ClipId(2), kt_model::ClipId(3), kt_model::ClipId(4)])
    };

    // 1. THE TRACK'S CHIP (D9.1): click it, pick Title — the track carries the role and the
    // events on it carry it effectively
    let g = h.state().tl_geom.clone().expect("geometry");
    let vrow = g.row_of((kt_model::LaneKind::Video, 0)).expect("the video row");
    crate::widgets::field_probe::forget("track.v1.rolechip");
    h.step();
    let chip = crate::widgets::field_probe::rect_of("track.v1.rolechip")
        .unwrap_or_else(|| panic!("the role chip is not on the track header"));
    press(&mut h, chip);
    let pick = crate::widgets::field_probe::rect_of("role.pick.title")
        .unwrap_or_else(|| panic!("the role picker has no Title"));
    press(&mut h, pick);
    {
        let p = h.state().model.project();
        let t = p.tracks.iter().find(|t| t.id == tit).unwrap();
        assert_eq!(t.role.as_deref(), Some(kt_model::ROLE_TITLE), "the chip did not mark the track");
        let still = p.clips.iter().find(|c| c.id == still).unwrap();
        assert_eq!(
            kt_model::effective_role(p, still).as_deref(),
            Some(kt_model::ROLE_TITLE),
            "the still does not carry the track's role"
        );
    }
    assert_eq!(h.state().model.undo_depth() - depth, 1, "the chip's marking is not one undo step");

    // 2. THE SELECTION'S MENU (D9.2): a still, a composition instance and a sound together —
    // ONE SetRole is one undo step, and the status line says what was marked
    {
        let sel = &mut h.state_mut().selected;
        *sel = [still, inst, sound].into_iter().collect();
    }
    h.step();
    let at = egui::pos2(g.tick_to_x(45_000), g.row_center_y(vrow));
    crate::reach_tests::right_click(&mut h, at);
    let role_item = crate::widgets::field_probe::rect_of("clip.menu.role")
        .unwrap_or_else(|| panic!("the clip menu has no Role item"));
    press(&mut h, role_item);
    let pick = crate::widgets::field_probe::rect_of("role.pick.title")
        .unwrap_or_else(|| panic!("the Role submenu has no Title"));
    press(&mut h, pick);
    {
        let p = h.state().model.project();
        for id in [still, inst, sound] {
            let c = p.clips.iter().find(|c| c.id == id).unwrap();
            assert_eq!(c.role.as_deref(), Some(kt_model::ROLE_TITLE), "clip {:?} was not marked", id);
        }
    }
    assert_eq!(h.state().model.undo_depth() - depth, 2, "the menu's marking is not one undo step");
    assert!(
        h.state().status.is_some(),
        "the marking did not say what it marked"
    );

    // 3. THE RULER (D9.3): "Mark the region as" → Title — a range marker with the role
    let at = egui::pos2(g.tick_to_x(216_000), g.rect.top() + 8.0);
    crate::reach_tests::right_click(&mut h, at);
    let mark = crate::widgets::field_probe::rect_of("tl.mark_region_as")
        .unwrap_or_else(|| panic!("the ruler menu has no Mark-the-region-as"));
    press(&mut h, mark);
    let pick = crate::widgets::field_probe::rect_of("role.pick.title")
        .unwrap_or_else(|| panic!("the Mark-the-region-as submenu has no Title"));
    press(&mut h, pick);
    {
        let p = h.state().model.project();
        let m = p.markers.iter().find(|m| m.t.0 == 108_000).expect("no marker over the region");
        assert_eq!(m.duration.0, 108_000, "the marker does not span the region");
        assert_eq!(
            m.kind,
            kt_model::MarkerKind::Section { role: kt_model::ROLE_TITLE.to_string() },
            "the marker does not carry the role"
        );
    }
    assert_eq!(h.state().model.undo_depth() - depth, 3, "the ruler's marking is not one undo step");

    // 4. THE BRUSH (D9.4): Alt+click the chip carries Title; each click on an event marks it,
    // one undo step each; Esc puts the brush down (rule 38)
    crate::widgets::field_probe::forget("track.v1.rolechip");
    h.step();
    let chip = crate::widgets::field_probe::rect_of("track.v1.rolechip")
        .unwrap_or_else(|| panic!("the role chip vanished"));
    h.event(egui::Event::ModifiersChanged(egui::Modifiers::ALT));
    h.step();
    for pressed in [true, false] {
        h.event(egui::Event::PointerButton {
            pos: chip.center(),
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::ALT,
        });
        h.step();
    }
    h.event(egui::Event::ModifiersChanged(egui::Modifiers::NONE));
    h.step();
    for (i, card) in cards.iter().enumerate() {
        let c = h.state().model.project().clips.iter().find(|c| c.id == *card).unwrap().clone();
        let mid = c.start.0 + c.duration.0 / 2;
        let at = egui::pos2(g.tick_to_x(mid), g.row_center_y(vrow));
        press(&mut h, egui::Rect::from_center_size(at, egui::vec2(2.0, 2.0)));
        let p = h.state().model.project();
        let c = p.clips.iter().find(|c| c.id == *card).unwrap();
        assert_eq!(c.role.as_deref(), Some(kt_model::ROLE_TITLE), "the brush did not mark card {i}");
    }
    assert_eq!(
        h.state().model.undo_depth() - depth,
        6,
        "the brush's clicks are not one undo step each"
    );
    h.key_press(egui::Key::Escape);
    h.step();
    // a click now is an ordinary click: the model untouched (rule 38)
    let d = h.state().model.undo_depth();
    let c = h.state().model.project().clips.iter().find(|c| c.id == cards[0]).unwrap().clone();
    let mid = c.start.0 + c.duration.0 / 2;
    let at = egui::pos2(g.tick_to_x(mid), g.row_center_y(vrow));
    press(&mut h, egui::Rect::from_center_size(at, egui::vec2(2.0, 2.0)));
    assert_eq!(h.state().model.undo_depth(), d, "a click after Esc edited the model");

    // 5. THE STRIP (D9.5): every marked thing shows its role's colour
    for id in [still, inst, sound, cards[0], cards[1], cards[2]] {
        let probe: &'static str = format!("clip.role.strip.{}", id.0).leak();
        crate::widgets::field_probe::forget(probe);
        h.step();
        assert!(
            crate::widgets::field_probe::rect_of(probe).is_some(),
            "the role strip is not drawn on clip {}",
            id.0
        );
    }

    // 6. THE SECTION (D9.5): it lists Title with the count of marked things and Show selects
    // them; a role with nothing marked says so
    let arow = {
        let audio_rank = h
            .state()
            .model
            .project()
            .tracks
            .iter()
            .filter(|t| t.kind == kt_model::LaneKind::Audio)
            .position(|t| t.name == "Музыка")
            .expect("no Музыка row") as u32;
        g.row_of((kt_model::LaneKind::Audio, audio_rank)).expect("the music row")
    };
    let at = egui::pos2(g.rect.left() - 30.0, g.row_center_y(arow));
    crate::reach_tests::right_click(&mut h, at);
    let props = crate::widgets::field_probe::rect_of("track.menu.props")
        .unwrap_or_else(|| panic!("the row menu has no Properties"));
    press(&mut h, props);
    // the marked list sits IN the body's scroll: give the window room by its corner, then the
    // wheel over the body brings the list into view
    let layer = egui::LayerId::new(egui::Order::Middle, egui::Id::new(("track_window", music.0)));
    crate::window_fill_tests::enlarge(&mut h, layer, 700.0, 1360.0);
    h.step();
    h.step();
    let wr = crate::window_fill_tests::window_rect(&h, layer);
    h.hover_at(egui::pos2(wr.center().x, wr.top() + 300.0));
    h.step();
    for _ in 0..8 {
        h.event(egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: egui::vec2(0.0, -60.0),
            modifiers: egui::Modifiers::NONE,
            phase: egui::TouchPhase::Move,
        });
        h.step();
    }
    crate::widgets::field_probe::clear_seen();
    h.step();
    let mut seen = false;
    let deadline = kt_time::test_deadline();
    while std::time::Instant::now() < deadline && !seen {
        h.step();
        seen = h.query_all_by_label_contains("помечено: 8").next().is_some();
    }
    assert!(seen, "the section does not list Title with the count of marked things");
    let show = crate::widgets::field_probe::rect_of("duck.show.title")
        .unwrap_or_else(|| panic!("the section has no Show for Title"));
    press(&mut h, show);
    {
        let sel = h.state().selected.clone();
        for id in [still, inst, sound, cards[0], cards[1], cards[2]] {
            assert!(sel.contains(&id), "Show did not select clip {}", id.0);
        }
    }
    let none = h.query_all_by_label_contains("ничего не помечено").next().is_some();
    assert!(none, "a role with nothing marked does not say so");

    // 7. A NEW EVENT ON THE MARKED TRACK CARRIES THE ROLE (D9.1): a double click on a bin card
    // places at the playhead, on the first video row — "Титры". The window comes down first:
    // it stands over the bin and takes the click
    {
        let r = crate::widgets::field_probe::rect_of("track.close")
            .unwrap_or_else(|| panic!("the track window has no Close"));
        press(&mut h, r);
    }
    h.state_mut().player.seek(kt_time::Tick(396_000));
    h.step();
    let card = h
        .state()
        .bin_card_rect(kt_model::MediaId(1))
        .expect("the bin has no card for the still's media");
    // the proper double-click gesture (t514's helper): the cadence is the check's own
    crate::layout_tests::double_click_at(&mut h, card.center());
    // the place runs over the media lane: the clip lands within a few frames
    crate::layout_tests::step_until(&mut h, "the bin's double click placed a clip", |app| {
        app.model.project().clips.iter().any(|c| c.start.0 == 396_000)
    });
    {
        let p = h.state().model.project();
        let landed = p
            .clips
            .iter()
            .find(|c| c.start.0 == 396_000)
            .expect("the bin's double click placed nothing");
        assert_eq!(
            kt_model::effective_role(p, landed).as_deref(),
            Some(kt_model::ROLE_TITLE),
            "the new event on the marked track does not carry the role"
        );
    }

    // 8. THE NAMED AREA (D3/D7/D9.2): a role on a named area is the same ONE gesture — the
    // area's context menu carries Role, the marking lands through mark_things (one undo
    // step), the area carries the role, and the section's count counts it (marked_count
    // counts areas). The area sits over a pause, so its outline is grabbable (the body
    // belongs to the events under it).
    {
        let app = h.state_mut();
        let mut p = app.model.project().clone();
        p.areas.push(kt_model::MarkedArea {
            role: None,
            name: "затишье".into(),
            // over the video pause (90..225 s ticks), clear of the region's edges —
            // the outline is the grab, and the body belongs to the events under it
            start: kt_time::Tick(150_000),
            duration: kt_time::Tick(40_000),
            lanes: vec![(kt_model::LaneKind::Video, 0)],
            color: None,
        });
        p.validate().expect("the staged area validates");
        app.model = kt_model::TimelineModel::new(p);
    }
    h.step();
    h.step();
    let depth2 = h.state().model.undo_depth();
    let g2 = h.state().tl_geom.clone().expect("geometry");
    let vrow2 = g2.row_of((kt_model::LaneKind::Video, 0)).expect("the video row");
    crate::reach_tests::right_click(&mut h, egui::pos2(g2.tick_to_x(165_000), g2.row_top(vrow2) + 1.0));
    let role_item = crate::widgets::field_probe::rect_of("area.menu.role")
        .unwrap_or_else(|| panic!("the area menu has no Role item"));
    press(&mut h, role_item);
    let pick = crate::widgets::field_probe::rect_of("role.pick.title")
        .unwrap_or_else(|| panic!("the area's Role submenu has no Title"));
    press(&mut h, pick);
    {
        let p = h.state().model.project();
        let a = p.areas.iter().find(|a| a.name == "затишье").expect("the staged area vanished");
        assert_eq!(a.role.as_deref(), Some(kt_model::ROLE_TITLE), "the area did not take the role");
        assert_eq!(
            kt_model::marked_count(p, kt_model::ROLE_TITLE),
            9,
            "the marked area is not counted among the marked things"
        );
    }
    assert_eq!(h.state().model.undo_depth() - depth2, 1, "the area's marking is not one undo step");
    assert!(h.state().status.is_some(), "the area's marking did not say what it marked");
}
