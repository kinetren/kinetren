//! Layout & Controls styles (control-layouts, capability `ui-controls`): the closed list of keyboard
//! commands, what each style binds them to, where each style puts the panels, what the wheel does,
//! and the settings code that carries all of it.
//!
//! The owner (`docs/ktprompts/v26.10.txt`, L1, L2): "предлагать выбрать "Layout & Controls style" -
//! как в самых известных коммерческих программах. Первой плиточкой идет наша и подпись "like
//! Vegas"" and "кастомизировать всё, и в итоге получить "код сохранения" настроек, чтобы можно было
//! при переустановке его ввести (как в старых играх сохранения)".
//!
//! This file is pure: no window, no store. `handle_keys` asks [`Controls::pressed`], the menus and
//! the hints ask [`Controls::label`], the panels ask `choice.layout`, the timeline asks
//! `choice.wheel`: one table, so a key and its label cannot disagree (rule 17).

use crate::i18n::{Key as Text, k};
use eframe::egui;
use egui::Key;
use std::collections::HashMap;

/// A keyboard command. The number is what the settings code stores: **frozen, append only**, a
/// code given today must open tomorrow (t1702).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash, PartialOrd, Ord)]
#[repr(u8)]
pub enum Cmd {
    PlayPause = 0,
    NavPrev = 1,
    NavNext = 2,
    ProjectStart = 3,
    ProjectEnd = 4,
    FramePrev = 5,
    FrameNext = 6,
    GotoTimecode = 7,
    ShuttleBack = 8,
    ShuttleStop = 9,
    ShuttleForward = 10,
    Split = 11,
    Delete = 12,
    Copy = 13,
    Paste = 14,
    Undo = 15,
    Redo = 16,
    Save = 17,
    SaveAs = 18,
    NewProject = 19,
    OpenProject = 20,
    Render = 21,
    Find = 22,
    TrackMute = 23,
    TrackSolo = 24,
    RegionIn = 25,
    RegionOut = 26,
    RegionPrev = 27,
    RegionNext = 28,
    RegionClear = 29,
    Loop = 30,
    Marker = 31,
    ZoomIn = 32,
    ZoomOut = 33,
    ZoomFit = 34,
    SelectTool = 35,
    /// telemetry-journal: the person's mark in the telemetry journal.
    MarkMoment = 36,
    /// features-slow (F-TL-015, `v26.10` U9): cut out the region's interior, no ripple.
    PunchOut = 37,
    /// kkt-26.11.29 F3: Copy, then take away what it took — the region's interior or the selected events.
    Cut = 38,
    /// controls-vegas-tile D4: the interface scale, egui's own keys where the style leaves them free.
    ScaleUp = 39,
    ScaleDown = 40,
    ScaleReset = 41,
    /// preview-canvas-and-gizmos D1: the preview back to Fit.
    PreviewFit = 42,
    /// frame-hold-kinds (checklist 41): hold the frame at the playhead on the selected events.
    HoldFrame = 43,
    /// save-frame D5: the frame shown as a picture, at the last size used.
    SaveFrame = 44,
    /// kkt-26.12.07 J3 (F-TL-018): one frame back or forward, dragging the region's edge at the playhead.
    FrameRegionPrev = 45,
    FrameRegionNext = 46,
    /// ripple-and-trim-modes D2: ripple by what the last edit freed or took — on the tracks it touched, with the
    /// markers and areas too, or on every track.
    RippleTracks = 47,
    RippleTracksRefs = 48,
    RippleAll = 49,
    /// D3: the auto-ripple mode's next position (off → tracks → tracks and markers → all).
    AutoRipple = 50,
    /// D6 (F-TL-008): the selected events close the gaps before them.
    CloseGaps = 51,
    /// mass-edge-edits D4: the nearer edge of every selected event to the playhead, by trim or by extend (unbound).
    ExtendToPlayhead = 52,
    /// controls-preset-look D2: the bin's selected file at the playhead on the selected track, over what is there.
    PlaceAt = 53,
    /// Its end at the playhead.
    PlaceEnding = 54,
    /// Inserted at the playhead: the tail ripples by its length.
    PlaceInsert = 55,
    /// Overwriting what lies under its span.
    PlaceOverwrite = 56,
    /// On the top track, or a new one above it.
    PlaceOnTop = 57,
    /// frame-hold-kinds D4: the frame shown as a still card, and a 2 s event of it on the clipboard.
    CopyFrame = 58,
    /// auto-ducking-by-role D9.2: the marking commands — `Role 1…5` name the built-ins
    /// (Dialogue, Music, Effects, Ambience, Title) and mark the selection with one. UNBOUND in
    /// every style: no key of the person's moves until he binds it here (D9's own words).
    Role1 = 59,
    Role2 = 60,
    Role3 = 61,
    Role4 = 62,
    Role5 = 63,
}

/// The groups of the key list, in the order a person reads them.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Group {
    Transport,
    Edit,
    Region,
    View,
    File,
}

impl Group {
    pub const ALL: [Group; 5] = [Group::Transport, Group::Edit, Group::Region, Group::View, Group::File];

    pub fn title(self) -> Text {
        match self {
            Group::Transport => k::controls::group::TRANSPORT,
            Group::Edit => k::controls::group::EDIT,
            Group::Region => k::controls::group::REGION,
            Group::View => k::controls::group::VIEW,
            Group::File => k::controls::group::FILE,
        }
    }
}

/// `(command, group, name)`: every command, in list order. Full catalog paths: t125 looks a key up
/// by its path.
pub const COMMANDS: &[(Cmd, Group, Text)] = &[
    (Cmd::Role1, Group::Edit, k::controls::ROLE_DIALOGUE),
    (Cmd::Role2, Group::Edit, k::controls::ROLE_MUSIC),
    (Cmd::Role3, Group::Edit, k::controls::ROLE_EFFECTS),
    (Cmd::Role4, Group::Edit, k::controls::ROLE_AMBIENCE),
    (Cmd::Role5, Group::Edit, k::controls::ROLE_TITLE),
    (Cmd::PlayPause, Group::Transport, k::controls::cmd::PLAY_PAUSE),
    (Cmd::NavPrev, Group::Transport, k::controls::cmd::NAV_PREV),
    (Cmd::NavNext, Group::Transport, k::controls::cmd::NAV_NEXT),
    (Cmd::ProjectStart, Group::Transport, k::controls::cmd::PROJECT_START),
    (Cmd::ProjectEnd, Group::Transport, k::controls::cmd::PROJECT_END),
    (Cmd::FramePrev, Group::Transport, k::controls::cmd::FRAME_PREV),
    (Cmd::FrameNext, Group::Transport, k::controls::cmd::FRAME_NEXT),
    (Cmd::FrameRegionPrev, Group::Region, k::controls::cmd::FRAME_REGION_PREV),
    (Cmd::FrameRegionNext, Group::Region, k::controls::cmd::FRAME_REGION_NEXT),
    (Cmd::ShuttleBack, Group::Transport, k::controls::cmd::SHUTTLE_BACK),
    (Cmd::ShuttleStop, Group::Transport, k::controls::cmd::SHUTTLE_STOP),
    (Cmd::ShuttleForward, Group::Transport, k::controls::cmd::SHUTTLE_FORWARD),
    (Cmd::GotoTimecode, Group::Transport, k::controls::cmd::GOTO_TIMECODE),
    (Cmd::Split, Group::Edit, k::controls::cmd::SPLIT),
    (Cmd::HoldFrame, Group::Edit, k::controls::cmd::HOLD_FRAME),
    (Cmd::Delete, Group::Edit, k::controls::cmd::DELETE),
    (Cmd::Cut, Group::Edit, k::controls::cmd::CUT),
    (Cmd::RippleTracks, Group::Edit, k::controls::cmd::RIPPLE_TRACKS),
    (Cmd::RippleTracksRefs, Group::Edit, k::controls::cmd::RIPPLE_TRACKS_REFS),
    (Cmd::RippleAll, Group::Edit, k::controls::cmd::RIPPLE_ALL),
    (Cmd::AutoRipple, Group::Edit, k::controls::cmd::AUTO_RIPPLE),
    (Cmd::CloseGaps, Group::Edit, k::controls::cmd::CLOSE_GAPS),
    (Cmd::ExtendToPlayhead, Group::Edit, k::controls::cmd::EXTEND_TO_PLAYHEAD),
    (Cmd::PlaceAt, Group::Edit, k::controls::cmd::PLACE_AT),
    (Cmd::PlaceEnding, Group::Edit, k::controls::cmd::PLACE_ENDING),
    (Cmd::PlaceInsert, Group::Edit, k::controls::cmd::PLACE_INSERT),
    (Cmd::PlaceOverwrite, Group::Edit, k::controls::cmd::PLACE_OVERWRITE),
    (Cmd::PlaceOnTop, Group::Edit, k::controls::cmd::PLACE_ON_TOP),
    (Cmd::Copy, Group::Edit, k::controls::cmd::COPY),
    (Cmd::CopyFrame, Group::Edit, k::controls::cmd::COPY_FRAME),
    (Cmd::Paste, Group::Edit, k::controls::cmd::PASTE),
    (Cmd::Undo, Group::Edit, k::controls::cmd::UNDO),
    (Cmd::Redo, Group::Edit, k::controls::cmd::REDO),
    (Cmd::TrackMute, Group::Edit, k::controls::cmd::TRACK_MUTE),
    (Cmd::TrackSolo, Group::Edit, k::controls::cmd::TRACK_SOLO),
    (Cmd::SelectTool, Group::Edit, k::controls::cmd::SELECT_TOOL),
    (Cmd::Find, Group::Edit, k::controls::cmd::FIND),
    (Cmd::RegionIn, Group::Region, k::controls::cmd::REGION_IN),
    (Cmd::RegionOut, Group::Region, k::controls::cmd::REGION_OUT),
    (Cmd::RegionPrev, Group::Region, k::controls::cmd::REGION_PREV),
    (Cmd::RegionNext, Group::Region, k::controls::cmd::REGION_NEXT),
    (Cmd::RegionClear, Group::Region, k::controls::cmd::REGION_CLEAR),
    (Cmd::PunchOut, Group::Region, k::controls::cmd::PUNCH_OUT),
    (Cmd::Loop, Group::Region, k::controls::cmd::LOOP),
    (Cmd::Marker, Group::Region, k::controls::cmd::MARKER),
    (Cmd::ZoomIn, Group::View, k::controls::cmd::ZOOM_IN),
    (Cmd::ZoomOut, Group::View, k::controls::cmd::ZOOM_OUT),
    (Cmd::ZoomFit, Group::View, k::controls::cmd::ZOOM_FIT),
    (Cmd::MarkMoment, Group::View, k::controls::cmd::MARK_MOMENT),
    (Cmd::ScaleUp, Group::View, k::controls::cmd::SCALE_UP),
    (Cmd::ScaleDown, Group::View, k::controls::cmd::SCALE_DOWN),
    (Cmd::ScaleReset, Group::View, k::controls::cmd::SCALE_RESET),
    (Cmd::PreviewFit, Group::View, k::controls::cmd::PREVIEW_FIT),
    (Cmd::Save, Group::File, k::controls::cmd::SAVE),
    (Cmd::SaveAs, Group::File, k::controls::cmd::SAVE_AS),
    (Cmd::SaveFrame, Group::File, k::controls::cmd::SAVE_FRAME),
    (Cmd::NewProject, Group::File, k::controls::cmd::NEW_PROJECT),
    (Cmd::OpenProject, Group::File, k::controls::cmd::OPEN_PROJECT),
    (Cmd::Render, Group::File, k::controls::cmd::RENDER),
];

/// The number of commands: one past the highest frozen number.
pub(crate) const CMD_COUNT: usize = 64;

fn cmd_from(code: u8) -> Option<Cmd> {
    COMMANDS.iter().map(|c| c.0).find(|c| *c as u8 == code)
}

/// The name of a command in the current language.
pub fn cmd_name(cmd: Cmd) -> &'static str {
    COMMANDS.iter().find(|c| c.0 == cmd).map_or("", |c| crate::i18n::tr(c.2))
}

/// A key with its modifiers.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Chord {
    pub key: Key,
    pub ctrl: bool,
    pub shift: bool,
    pub alt: bool,
}

const fn p(key: Key) -> Chord {
    Chord { key, ctrl: false, shift: false, alt: false }
}
const fn c(key: Key) -> Chord {
    Chord { key, ctrl: true, shift: false, alt: false }
}
const fn s(key: Key) -> Chord {
    Chord { key, ctrl: false, shift: true, alt: false }
}
const fn a(key: Key) -> Chord {
    Chord { key, ctrl: false, shift: false, alt: true }
}
const fn cs(key: Key) -> Chord {
    Chord { key, ctrl: true, shift: true, alt: false }
}
const fn ca(key: Key) -> Chord {
    Chord { key, ctrl: true, shift: false, alt: true }
}
const fn sa(key: Key) -> Chord {
    Chord { key, ctrl: false, shift: true, alt: true }
}

impl Chord {
    pub fn of(key: Key, m: egui::Modifiers) -> Chord {
        Chord { key, ctrl: m.ctrl, shift: m.shift, alt: m.alt }
    }

    /// What is printed: the modifiers in one fixed order, then the key. `Del` as the menus always
    /// printed it; everything else by egui's name.
    pub fn label(self) -> String {
        let key = match self.key {
            Key::Delete => "Del",
            // egui's arrow symbols are not in our fonts (rule 11), and neither are ← and →
            Key::ArrowLeft | Key::ArrowRight | Key::ArrowUp | Key::ArrowDown => self.key.name(),
            other => other.symbol_or_name(),
        };
        let mut out = String::new();
        for (on, name) in [(self.ctrl, "Ctrl+"), (self.shift, "Shift+"), (self.alt, "Alt+")] {
            if on {
                out.push_str(name);
            }
        }
        out.push_str(key);
        out
    }

    fn bare(self) -> bool {
        !self.ctrl && !self.shift && !self.alt
    }
}

/// Esc and Enter answer in every window and every field, so they are never a command's key.
pub fn reserved(key: Key) -> bool {
    matches!(key, Key::Escape | Key::Enter)
}

/// Where the panels stand. The number is what the code stores: frozen, append only.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
pub enum Arrangement {
    /// The program's own: the bin on the left, the timeline across the bottom, the meters beside
    /// the preview.
    Classic = 0,
    /// The timeline on top, the bin, the preview and the meters under it.
    TimelineOnTop = 1,
    /// The preview over the whole width; the bin, the timeline and the meters in a row under it.
    BinBesideTimeline = 2,
    /// The bin and the preview on top, the timeline with the meters at its right end under them.
    MetersBesideTimeline = 3,
}

impl Arrangement {
    pub const ALL: [Arrangement; 4] = [
        Arrangement::Classic,
        Arrangement::TimelineOnTop,
        Arrangement::BinBesideTimeline,
        Arrangement::MetersBesideTimeline,
    ];

    fn from_code(code: u8) -> Option<Arrangement> {
        Self::ALL.into_iter().find(|a| *a as u8 == code)
    }

    pub fn name(self) -> Text {
        match self {
            Arrangement::Classic => k::controls::layout::CLASSIC,
            Arrangement::TimelineOnTop => k::controls::layout::TIMELINE_ON_TOP,
            Arrangement::BinBesideTimeline => k::controls::layout::BIN_BESIDE_TIMELINE,
            Arrangement::MetersBesideTimeline => k::controls::layout::METERS_BESIDE_TIMELINE,
        }
    }
}

/// What a wheel turn over the tracks does. The number is stored: frozen, append only.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
pub enum WheelAct {
    Time = 0,
    Tracks = 1,
    Zoom = 2,
}

impl WheelAct {
    pub const ALL: [WheelAct; 3] = [WheelAct::Time, WheelAct::Tracks, WheelAct::Zoom];

    fn from_code(code: u8) -> Option<WheelAct> {
        Self::ALL.into_iter().find(|a| *a as u8 == code)
    }

    pub fn name(self) -> Text {
        match self {
            WheelAct::Time => k::controls::wheel::TIME,
            WheelAct::Tracks => k::controls::wheel::TRACKS,
            WheelAct::Zoom => k::controls::wheel::ZOOM,
        }
    }
}

/// The wheel with each modifier. Ctrl+Shift+wheel stays the track height in every style, a pinch
/// stays the zoom: neither has a word in the styles the person comes from.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Wheel {
    pub plain: WheelAct,
    pub ctrl: WheelAct,
    pub shift: WheelAct,
    pub alt: WheelAct,
}

impl Wheel {
    /// The owner's: wheel along time, Ctrl zooms, Shift walks the tracks (the port of v1).
    pub const OWN: Wheel = Wheel { plain: WheelAct::Time, ctrl: WheelAct::Zoom, shift: WheelAct::Tracks, alt: WheelAct::Time };

    pub fn act(self, ctrl: bool, shift: bool, alt: bool) -> WheelAct {
        if ctrl {
            self.ctrl
        } else if shift {
            self.shift
        } else if alt {
            self.alt
        } else {
            self.plain
        }
    }

    /// The modifier that zooms, as a prefix ("Ctrl+", or nothing for the bare wheel); `None` when
    /// no wheel row zooms.
    pub fn zoom_prefix(self) -> Option<&'static str> {
        [(self.plain, ""), (self.ctrl, "Ctrl+"), (self.alt, "Alt+"), (self.shift, "Shift+")]
            .into_iter()
            .find(|(a, _)| *a == WheelAct::Zoom)
            .map(|(_, p)| p)
    }

    /// The clause of the timeline's hint: the bare wheel, then each modifier that differs from it.
    pub fn hint(self) -> String {
        use crate::i18n::tr;
        let word = |a: WheelAct| {
            tr(match a {
                WheelAct::Time => k::controls::wheel::SHORT_TIME,
                WheelAct::Tracks => k::controls::wheel::SHORT_TRACKS,
                WheelAct::Zoom => k::controls::wheel::SHORT_ZOOM,
            })
        };
        let mut out = format!("{} — {}", tr(k::controls::wheel::WORD), word(self.plain));
        for (act, name) in [(self.ctrl, "Ctrl"), (self.shift, "Shift"), (self.alt, "Alt")] {
            if act != self.plain {
                out.push_str(&format!(", {name} — {}", word(act)));
            }
        }
        out
    }

    fn pack(self) -> u8 {
        self.plain as u8 | (self.ctrl as u8) << 2 | (self.shift as u8) << 4 | (self.alt as u8) << 6
    }

    fn unpack(b: u8) -> Option<Wheel> {
        Some(Wheel {
            plain: WheelAct::from_code(b & 3)?,
            ctrl: WheelAct::from_code(b >> 2 & 3)?,
            shift: WheelAct::from_code(b >> 4 & 3)?,
            alt: WheelAct::from_code(b >> 6 & 3)?,
        })
    }
}

/// A tile. The number is stored: frozen, append only.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
pub enum Style {
    /// Ours, under the program's own name: the owner's own default, untouched.
    Own = 0,
    Premiere = 1,
    Resolve = 2,
    FinalCut = 3,
    AfterEffects = 4,
    /// controls-vegas-tile D1: VEGAS as VEGAS behaves, a tile of its own beside ours (the owner,
    /// 2026-11-07: "делаем для нас отдельную плитку, а для vegas - тоже отдельную под них").
    Vegas = 5,
}

impl Style {
    /// The tile order: ours first (L1), then VEGAS (D1). The order is this list, not the number.
    pub const ALL: [Style; 6] = [Style::Own, Style::Vegas, Style::Premiere, Style::Resolve, Style::FinalCut, Style::AfterEffects];

    fn from_code(code: u8) -> Option<Style> {
        Self::ALL.into_iter().find(|a| *a as u8 == code)
    }

    /// The product's name. Not translated; [`Style::caption`] says "like …" around it, except ours.
    pub fn product(self) -> &'static str {
        match self {
            Style::Own => "Kinetren",
            Style::Vegas => "VEGAS Pro",
            Style::Premiere => "Premiere Pro",
            Style::Resolve => "DaVinci Resolve",
            Style::FinalCut => "Final Cut Pro",
            Style::AfterEffects => "After Effects",
        }
    }

    /// What the tile and Preferences print: ours by its own name, the others "like …" (D1).
    pub fn caption(self) -> String {
        match self {
            Style::Own => crate::i18n::tr(k::controls::OWN).to_string(),
            other => crate::tf!(k::controls::LIKE, other.product()),
        }
    }

    /// What that program's hands reach for and we cannot give: said on the tile, not discovered.
    pub fn missing(self) -> Text {
        match self {
            Style::Own => k::controls::missing::OWN,
            Style::Vegas => k::controls::missing::VEGAS,
            Style::Premiere => k::controls::missing::PREMIERE,
            Style::Resolve => k::controls::missing::RESOLVE,
            Style::FinalCut => k::controls::missing::FINAL_CUT,
            Style::AfterEffects => k::controls::missing::AFTER_EFFECTS,
        }
    }

    pub fn layout(self) -> Arrangement {
        match self {
            Style::Own | Style::Vegas | Style::FinalCut | Style::AfterEffects => Arrangement::Classic,
            Style::Premiere => Arrangement::BinBesideTimeline,
            Style::Resolve => Arrangement::MetersBesideTimeline,
        }
    }

    /// The style's look (D1): ours, Final Cut and After Effects as today.
    pub fn look(self) -> Look {
        match self {
            Style::Vegas => Look { strip: Strip::HeadCenterTail, names: RowNames::Numbers, ..Look::OWN },
            Style::Premiere => Look { rectified: true, strip: Strip::HeadTail, names: RowNames::Prefixed, ..Look::OWN },
            Style::Resolve => Look { rectified: true, names: RowNames::Prefixed, ..Look::OWN },
            Style::Own | Style::FinalCut | Style::AfterEffects => Look::OWN,
        }
    }

    /// The style's habits (D2).
    pub fn habits(self) -> Habits {
        match self {
            Style::Vegas => Habits { bin_double_click: true, place_on_selected: true, ..Habits::OWN },
            Style::Premiere | Style::Resolve => Habits { empty_clears_only: true, bin_double_click: true, place_on_selected: true },
            Style::Own | Style::FinalCut | Style::AfterEffects => Habits::OWN,
        }
    }

    pub fn wheel(self) -> Wheel {
        use WheelAct::*;
        match self {
            Style::Own => Wheel::OWN,
            // VEGAS alone zooms on the bare wheel (F-UI-007 finding 1); Alt zooms as in all (D5)
            Style::Vegas => Wheel { plain: Zoom, ctrl: Tracks, shift: Time, alt: Zoom },
            // Alt zooms in all four (design D5); the rest is from the note's table
            Style::Premiere => Wheel { plain: Time, ctrl: Tracks, shift: Tracks, alt: Zoom },
            Style::Resolve | Style::FinalCut | Style::AfterEffects => Wheel { plain: Tracks, ctrl: Time, shift: Time, alt: Zoom },
        }
    }

    pub fn bindings(self) -> &'static [(Cmd, &'static [Chord])] {
        match self {
            Style::Own => OWN,
            Style::Vegas => VEGAS,
            Style::Premiere => PREMIERE,
            Style::Resolve => RESOLVE,
            Style::FinalCut => FINAL_CUT,
            Style::AfterEffects => AFTER_EFFECTS,
        }
    }

    fn keys_of(self, cmd: Cmd) -> &'static [Chord] {
        self.bindings().iter().find(|b| b.0 == cmd).map_or(&[], |b| b.1)
    }
}

/// The owner's keys, each set at his direct request over the rounds: not a choice of this file.
/// Space is the transport machine of `handle_keys` (rounds 6, 16, R.72), in every style.
const OWN: &[(Cmd, &[Chord])] = &[
    // the same chord in every style: no style binds it, and no modifier falls off onto it
    (Cmd::MarkMoment, &[ca(Key::M)]),
    (Cmd::PlayPause, &[p(Key::Space)]),
    (Cmd::NavPrev, &[p(Key::A), p(Key::Home)]),
    (Cmd::NavNext, &[p(Key::D), p(Key::End)]),
    (Cmd::ProjectStart, &[s(Key::Home)]),
    (Cmd::ProjectEnd, &[s(Key::End)]),
    // Ctrl+A / Ctrl+D: a frame, as the Back/Forward buttons' Ctrl+click (kkt-26.12.07 J3: "не работает ctrl+a ctrl+d
    // когда хочешь покадрово пройтись - работает только ctrl+мышкой_по_кнопке")
    (Cmd::FramePrev, &[p(Key::ArrowLeft), c(Key::A)]),
    (Cmd::FrameNext, &[p(Key::ArrowRight), c(Key::D)]),
    // the same steps with Shift drag the region (F-TL-018), as Shift+A / Shift+D do by stop points
    (Cmd::FrameRegionPrev, &[s(Key::ArrowLeft), cs(Key::A)]),
    (Cmd::FrameRegionNext, &[s(Key::ArrowRight), cs(Key::D)]),
    (Cmd::GotoTimecode, &[c(Key::L)]),
    (Cmd::Split, &[p(Key::S)]),
    (Cmd::Delete, &[p(Key::Delete), p(Key::Backspace)]),
    (Cmd::Copy, &[c(Key::C)]),
    (Cmd::Cut, &[c(Key::X)]),
    (Cmd::Paste, &[c(Key::V)]),
    (Cmd::Undo, &[c(Key::Z)]),
    (Cmd::Redo, &[cs(Key::Z), c(Key::Y)]),
    (Cmd::Save, &[c(Key::S)]),
    (Cmd::Find, &[c(Key::F)]),
    (Cmd::TrackMute, &[a(Key::M)]),
    (Cmd::TrackSolo, &[a(Key::S)]),
    (Cmd::RegionIn, &[p(Key::I)]),
    (Cmd::RegionOut, &[p(Key::O)]),
    // the owner's key (`v26.10` line 35: "cut(ножницы) региона … кнопка "C" свободна?"); the other
    // styles bind C to a razor/blade tool we do not have, so it stays unbound there
    (Cmd::PunchOut, &[p(Key::C)]),
    // H for Hold, free in our style (frame-hold-kinds, checklist 41: a simple action is a key at the playhead); the
    // other styles bind no hold by default, so it stays unbound there
    (Cmd::HoldFrame, &[p(Key::H)]),
    // Premiere's Export Frame chord, free in ours (save-frame D5)
    (Cmd::SaveFrame, &[cs(Key::E)]),
    // Copy frame (frame-hold-kinds D4), free in ours; the other programs give no key to a copy of the frame into a
    // clipboard of events (VEGAS's Copy Snapshot to Clipboard has none by default, Premiere's Export Frame is
    // SaveFrame's Ctrl+Shift+E, Resolve's Grab Still goes to its Gallery), so it stays unbound in their styles
    // (controls-preset-look: a borrowed key does the program's matching action). AltGr+C types only in a text field,
    // where `handle_keys` is not asked; MarkMoment's Ctrl+Alt+M is the precedent
    (Cmd::CopyFrame, &[ca(Key::C)]),
    (Cmd::RegionPrev, &[s(Key::A)]),
    (Cmd::RegionNext, &[s(Key::D)]),
    (Cmd::Loop, &[p(Key::L)]),
    (Cmd::Marker, &[p(Key::M)]),
    (Cmd::ScaleUp, &[c(Key::Equals)]),
    (Cmd::ScaleDown, &[c(Key::Minus)]),
    (Cmd::ScaleReset, &[c(Key::Num0)]),
    (Cmd::PreviewFit, &[s(Key::Num0)]),
    // VEGAS's post-edit ripple keys (ripple-and-trim-modes 2.1), free in ours: F the affected tracks, Ctrl+Shift+F all
    (Cmd::RippleTracks, &[p(Key::F)]),
    (Cmd::RippleAll, &[cs(Key::F)]),
];

/// VEGAS Pro's keys over ours (D2): what VEGAS's own list gives a key we have a command for. Its J,
/// K, L shuttle takes L from the loop, which goes to Q as in VEGAS.
const VEGAS: &[(Cmd, &[Chord])] = &[
    // the same chord in every style: no style binds it, and no modifier falls off onto it
    (Cmd::MarkMoment, &[ca(Key::M)]),
    (Cmd::PlayPause, &[p(Key::Space)]),
    (Cmd::NavPrev, &[c(Key::ArrowLeft)]),
    (Cmd::NavNext, &[c(Key::ArrowRight)]),
    (Cmd::ProjectStart, &[p(Key::Home), c(Key::Home)]),
    (Cmd::ProjectEnd, &[p(Key::End), c(Key::End)]),
    (Cmd::FramePrev, &[p(Key::ArrowLeft), a(Key::ArrowLeft)]),
    (Cmd::FrameNext, &[p(Key::ArrowRight), a(Key::ArrowRight)]),
    (Cmd::ShuttleBack, &[p(Key::J)]),
    (Cmd::ShuttleStop, &[p(Key::K)]),
    (Cmd::ShuttleForward, &[p(Key::L)]),
    (Cmd::GotoTimecode, &[c(Key::G)]),
    (Cmd::Split, &[p(Key::S)]),
    (Cmd::Delete, &[p(Key::Delete), p(Key::Backspace)]),
    (Cmd::Copy, &[c(Key::C)]),
    (Cmd::Cut, &[c(Key::X)]),
    (Cmd::Paste, &[c(Key::V)]),
    (Cmd::Undo, &[c(Key::Z)]),
    (Cmd::Redo, &[cs(Key::Z), c(Key::Y)]),
    (Cmd::Save, &[c(Key::S)]),
    (Cmd::SaveAs, &[cs(Key::S)]),
    (Cmd::NewProject, &[c(Key::N)]),
    (Cmd::OpenProject, &[c(Key::O)]),
    (Cmd::Render, &[c(Key::M)]),
    (Cmd::Find, &[c(Key::F)]),
    (Cmd::TrackMute, &[a(Key::M)]),
    (Cmd::TrackSolo, &[a(Key::S)]),
    (Cmd::RegionIn, &[p(Key::I)]),
    (Cmd::RegionOut, &[p(Key::O)]),
    (Cmd::Loop, &[p(Key::Q)]),
    (Cmd::Marker, &[p(Key::M)]),
    // VEGAS's post-edit ripple and its auto-ripple toggle; its Ctrl+F (affected tracks and markers) stays our Find
    (Cmd::RippleTracks, &[p(Key::F)]),
    (Cmd::RippleAll, &[cs(Key::F)]),
    (Cmd::AutoRipple, &[c(Key::L)]),
    // VEGAS's "add media from the cursor" / "… up to the cursor" (controls-preset-look D2)
    (Cmd::PlaceAt, &[p(Key::A)]),
    (Cmd::PlaceEnding, &[s(Key::A)]),
    (Cmd::ZoomIn, &[p(Key::ArrowUp)]),
    (Cmd::ZoomOut, &[p(Key::ArrowDown)]),
    (Cmd::ZoomFit, &[p(Key::Backtick)]),
    (Cmd::ScaleUp, &[c(Key::Equals)]),
    (Cmd::ScaleDown, &[c(Key::Minus)]),
    (Cmd::ScaleReset, &[c(Key::Num0)]),
    (Cmd::PreviewFit, &[s(Key::Num0)]),
];

const PREMIERE: &[(Cmd, &[Chord])] = &[
    // the same chord in every style: no style binds it, and no modifier falls off onto it
    (Cmd::MarkMoment, &[ca(Key::M)]),
    (Cmd::PlayPause, &[p(Key::Space)]),
    (Cmd::NavPrev, &[p(Key::ArrowUp)]),
    (Cmd::NavNext, &[p(Key::ArrowDown)]),
    (Cmd::ProjectStart, &[p(Key::Home)]),
    (Cmd::ProjectEnd, &[p(Key::End)]),
    (Cmd::FramePrev, &[p(Key::ArrowLeft)]),
    (Cmd::FrameNext, &[p(Key::ArrowRight)]),
    (Cmd::ShuttleBack, &[p(Key::J)]),
    (Cmd::ShuttleStop, &[p(Key::K)]),
    (Cmd::ShuttleForward, &[p(Key::L)]),
    (Cmd::Split, &[c(Key::K)]),
    (Cmd::Delete, &[p(Key::Delete), p(Key::Backspace)]),
    (Cmd::Copy, &[c(Key::C)]),
    (Cmd::Cut, &[c(Key::X)]),
    (Cmd::Paste, &[c(Key::V)]),
    (Cmd::Undo, &[c(Key::Z)]),
    (Cmd::Redo, &[cs(Key::Z)]),
    (Cmd::Save, &[c(Key::S)]),
    (Cmd::SaveAs, &[cs(Key::S)]),
    (Cmd::NewProject, &[ca(Key::N)]),
    (Cmd::OpenProject, &[c(Key::O)]),
    (Cmd::Render, &[c(Key::M)]),
    (Cmd::Find, &[c(Key::F)]),
    (Cmd::RegionIn, &[p(Key::I)]),
    (Cmd::RegionOut, &[p(Key::O)]),
    (Cmd::RegionClear, &[cs(Key::X)]),
    (Cmd::Loop, &[c(Key::L)]),
    (Cmd::Marker, &[p(Key::M)]),
    (Cmd::ZoomIn, &[p(Key::Equals)]),
    (Cmd::ZoomOut, &[p(Key::Minus)]),
    (Cmd::ZoomFit, &[p(Key::Backslash)]),
    (Cmd::ScaleUp, &[c(Key::Equals)]),
    (Cmd::ScaleDown, &[c(Key::Minus)]),
    (Cmd::ScaleReset, &[c(Key::Num0)]),
    (Cmd::PreviewFit, &[s(Key::Num0)]),
    // Export Frame (save-frame D5)
    (Cmd::SaveFrame, &[cs(Key::E)]),
    // Insert and Overwrite at the playhead (controls-preset-look D2)
    (Cmd::PlaceInsert, &[p(Key::Comma)]),
    (Cmd::PlaceOverwrite, &[p(Key::Period)]),
];

const RESOLVE: &[(Cmd, &[Chord])] = &[
    // the same chord in every style: no style binds it, and no modifier falls off onto it
    (Cmd::MarkMoment, &[ca(Key::M)]),
    (Cmd::PlayPause, &[p(Key::Space)]),
    (Cmd::NavPrev, &[p(Key::ArrowUp)]),
    (Cmd::NavNext, &[p(Key::ArrowDown)]),
    (Cmd::ProjectStart, &[p(Key::Home)]),
    (Cmd::ProjectEnd, &[p(Key::End)]),
    (Cmd::FramePrev, &[p(Key::ArrowLeft)]),
    (Cmd::FrameNext, &[p(Key::ArrowRight)]),
    (Cmd::ShuttleBack, &[p(Key::J)]),
    (Cmd::ShuttleStop, &[p(Key::K)]),
    (Cmd::ShuttleForward, &[p(Key::L)]),
    (Cmd::Split, &[c(Key::Backslash), c(Key::B)]),
    (Cmd::Delete, &[p(Key::Delete), p(Key::Backspace)]),
    (Cmd::Copy, &[c(Key::C)]),
    (Cmd::Cut, &[c(Key::X)]),
    (Cmd::Paste, &[c(Key::V)]),
    (Cmd::Undo, &[c(Key::Z)]),
    (Cmd::Redo, &[cs(Key::Z)]),
    (Cmd::Save, &[c(Key::S)]),
    (Cmd::SaveAs, &[cs(Key::S)]),
    (Cmd::RegionIn, &[p(Key::I)]),
    (Cmd::RegionOut, &[p(Key::O)]),
    (Cmd::RegionClear, &[a(Key::X)]),
    (Cmd::Loop, &[c(Key::Slash)]),
    (Cmd::Marker, &[p(Key::M)]),
    (Cmd::ZoomIn, &[c(Key::Equals)]),
    (Cmd::ZoomOut, &[c(Key::Minus)]),
    (Cmd::ZoomFit, &[s(Key::Z)]),
    // Ctrl+= is this style's timeline zoom: the interface scale moves to Ctrl+Alt (D4)
    (Cmd::ScaleUp, &[ca(Key::Equals)]),
    (Cmd::ScaleDown, &[ca(Key::Minus)]),
    (Cmd::ScaleReset, &[ca(Key::Num0)]),
    (Cmd::PreviewFit, &[s(Key::Num0)]),
    // Insert, Overwrite and Place on Top (controls-preset-look D2)
    (Cmd::PlaceInsert, &[p(Key::F9)]),
    (Cmd::PlaceOverwrite, &[p(Key::F10)]),
    (Cmd::PlaceOnTop, &[p(Key::F12)]),
];

const FINAL_CUT: &[(Cmd, &[Chord])] = &[
    // the same chord in every style: no style binds it, and no modifier falls off onto it
    (Cmd::MarkMoment, &[ca(Key::M)]),
    (Cmd::PlayPause, &[p(Key::Space)]),
    (Cmd::NavPrev, &[p(Key::ArrowUp), p(Key::Semicolon)]),
    (Cmd::NavNext, &[p(Key::ArrowDown), p(Key::Quote)]),
    (Cmd::ProjectStart, &[p(Key::Home)]),
    (Cmd::ProjectEnd, &[p(Key::End)]),
    (Cmd::FramePrev, &[p(Key::ArrowLeft)]),
    (Cmd::FrameNext, &[p(Key::ArrowRight)]),
    (Cmd::ShuttleBack, &[p(Key::J)]),
    (Cmd::ShuttleStop, &[p(Key::K)]),
    (Cmd::ShuttleForward, &[p(Key::L)]),
    (Cmd::Split, &[c(Key::B)]),
    (Cmd::Delete, &[p(Key::Delete), p(Key::Backspace)]),
    (Cmd::Copy, &[c(Key::C)]),
    (Cmd::Cut, &[c(Key::X)]),
    (Cmd::Paste, &[c(Key::V)]),
    (Cmd::Undo, &[c(Key::Z)]),
    (Cmd::Redo, &[cs(Key::Z)]),
    (Cmd::Save, &[c(Key::S)]),
    (Cmd::SaveAs, &[cs(Key::S)]),
    (Cmd::NewProject, &[c(Key::N)]),
    (Cmd::OpenProject, &[c(Key::O)]),
    (Cmd::Render, &[c(Key::E)]),
    (Cmd::Find, &[c(Key::F)]),
    (Cmd::RegionIn, &[p(Key::I)]),
    (Cmd::RegionOut, &[p(Key::O)]),
    (Cmd::RegionClear, &[a(Key::X)]),
    (Cmd::Loop, &[c(Key::L)]),
    (Cmd::Marker, &[p(Key::M)]),
    (Cmd::ZoomIn, &[c(Key::Equals)]),
    (Cmd::ZoomOut, &[c(Key::Minus)]),
    (Cmd::ZoomFit, &[s(Key::Z)]),
    (Cmd::GotoTimecode, &[c(Key::P)]),
    // Ctrl+= is this style's timeline zoom: the interface scale moves to Ctrl+Alt (D4)
    (Cmd::ScaleUp, &[ca(Key::Equals)]),
    (Cmd::ScaleDown, &[ca(Key::Minus)]),
    (Cmd::ScaleReset, &[ca(Key::Num0)]),
    (Cmd::PreviewFit, &[s(Key::Num0)]),
];

const AFTER_EFFECTS: &[(Cmd, &[Chord])] = &[
    // the same chord in every style: no style binds it, and no modifier falls off onto it
    (Cmd::MarkMoment, &[ca(Key::M)]),
    (Cmd::PlayPause, &[p(Key::Space)]),
    (Cmd::NavPrev, &[p(Key::J)]),
    (Cmd::NavNext, &[p(Key::K)]),
    (Cmd::ProjectStart, &[p(Key::Home)]),
    (Cmd::ProjectEnd, &[p(Key::End)]),
    (Cmd::FramePrev, &[p(Key::PageUp)]),
    (Cmd::FrameNext, &[p(Key::PageDown)]),
    (Cmd::GotoTimecode, &[sa(Key::J)]),
    (Cmd::Split, &[cs(Key::D)]),
    (Cmd::Delete, &[p(Key::Delete), p(Key::Backspace)]),
    (Cmd::Copy, &[c(Key::C)]),
    (Cmd::Cut, &[c(Key::X)]),
    (Cmd::Paste, &[c(Key::V)]),
    (Cmd::Undo, &[c(Key::Z)]),
    (Cmd::Redo, &[cs(Key::Z)]),
    (Cmd::Save, &[c(Key::S)]),
    (Cmd::SaveAs, &[cs(Key::S)]),
    (Cmd::NewProject, &[ca(Key::N)]),
    (Cmd::OpenProject, &[c(Key::O)]),
    (Cmd::Render, &[c(Key::M)]),
    (Cmd::RegionIn, &[p(Key::B)]),
    (Cmd::RegionOut, &[p(Key::N)]),
    // the numpad's * has no key of its own in egui: Shift+8 is the same star
    (Cmd::Marker, &[s(Key::Num8)]),
    (Cmd::Find, &[c(Key::F)]),
    (Cmd::ZoomIn, &[p(Key::Equals)]),
    (Cmd::ZoomOut, &[p(Key::Minus)]),
    (Cmd::ZoomFit, &[s(Key::Semicolon)]),
    (Cmd::ScaleUp, &[c(Key::Equals)]),
    (Cmd::ScaleDown, &[c(Key::Minus)]),
    (Cmd::ScaleReset, &[c(Key::Num0)]),
    (Cmd::PreviewFit, &[s(Key::Num0)]),
];

/// The keys a code can carry, by number: **frozen, append only** (the position is the number).
/// Our own table, because `egui::Key`'s numbering changes with egui.
const KEYS: &[Key] = &[
    Key::A, Key::B, Key::C, Key::D, Key::E, Key::F, Key::G, Key::H, Key::I, Key::J, Key::K, Key::L, Key::M,
    Key::N, Key::O, Key::P, Key::Q, Key::R, Key::S, Key::T, Key::U, Key::V, Key::W, Key::X, Key::Y, Key::Z,
    Key::Num0, Key::Num1, Key::Num2, Key::Num3, Key::Num4, Key::Num5, Key::Num6, Key::Num7, Key::Num8, Key::Num9,
    Key::F1, Key::F2, Key::F3, Key::F4, Key::F5, Key::F6, Key::F7, Key::F8, Key::F9, Key::F10, Key::F11, Key::F12,
    Key::ArrowLeft, Key::ArrowRight, Key::ArrowUp, Key::ArrowDown,
    Key::Space, Key::Tab, Key::Backspace, Key::Delete, Key::Insert, Key::Home, Key::End, Key::PageUp, Key::PageDown,
    Key::Minus, Key::Equals, Key::Comma, Key::Period, Key::Semicolon, Key::Slash, Key::Backslash,
    Key::OpenBracket, Key::CloseBracket, Key::Quote, Key::Backtick,
];

/// Whether a key can be given to a command at all (what the code can carry, and not Esc, Enter).
pub fn assignable(key: Key) -> bool {
    KEYS.contains(&key)
}

/// How the timeline looks under a style (controls-preset-look D1): the waveform, the filmstrip, the track names. Each
/// field's numbers are what the settings code stores: **frozen, append only**.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Look {
    /// Rectified from each lane's bottom (Premiere, Resolve) or centred and mirrored (ours, VEGAS).
    pub rectified: bool,
    /// The stereo channels summed into one lane, or split (L above, R below).
    pub summed: bool,
    /// The drawing follows the event's level (its gain and volume line): off in every tile, offered.
    pub wave_gain: bool,
    pub strip: Strip,
    pub names: RowNames,
}

/// The filmstrip of a video event.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum Strip {
    /// Thumbnails along the whole event (ours, Resolve).
    Continuous = 0,
    /// At its head, centre and tail (VEGAS).
    HeadCenterTail = 1,
    /// At its head and tail (Premiere).
    HeadTail = 2,
}

/// How the track rows are named.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum RowNames {
    /// Ours: the row's name, or its number by kind.
    Own = 0,
    /// One sequence over the rows: 1, 2, 3 (VEGAS).
    Numbers = 1,
    /// By kind and rank: V1, V2 / A1, A2 (Premiere, Resolve).
    Prefixed = 2,
}

/// What a click and the bin do under a style (D2). Numbers frozen as the look's.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Habits {
    /// A click on empty timeline space only clears the selection (Premiere, Resolve); ours moves the playhead too.
    pub empty_clears_only: bool,
    /// A bin card places its file by a double click (VEGAS, Premiere, Resolve); ours by a click.
    pub bin_double_click: bool,
    /// The file goes to the selected track (VEGAS, Premiere, Resolve); ours to the first of its kind.
    pub place_on_selected: bool,
}

impl Look {
    const OWN: Look = Look { rectified: false, summed: false, wave_gain: false, strip: Strip::Continuous, names: RowNames::Own };

    fn pack(self) -> u8 {
        self.rectified as u8 | (self.summed as u8) << 1 | (self.wave_gain as u8) << 2 | (self.strip as u8) << 3 | (self.names as u8) << 5
    }

    fn unpack(b: u8) -> Option<Look> {
        let strip = [Strip::Continuous, Strip::HeadCenterTail, Strip::HeadTail].get((b >> 3 & 3) as usize).copied()?;
        let names = [RowNames::Own, RowNames::Numbers, RowNames::Prefixed].get((b >> 5 & 3) as usize).copied()?;
        Some(Look { rectified: b & 1 != 0, summed: b & 2 != 0, wave_gain: b & 4 != 0, strip, names })
    }
}

impl Habits {
    const OWN: Habits = Habits { empty_clears_only: false, bin_double_click: false, place_on_selected: false };

    fn pack(self) -> u8 {
        self.empty_clears_only as u8 | (self.bin_double_click as u8) << 1 | (self.place_on_selected as u8) << 2
    }

    fn unpack(b: u8) -> Habits {
        Habits { empty_clears_only: b & 1 != 0, bin_double_click: b & 2 != 0, place_on_selected: b & 4 != 0 }
    }
}

/// A style plus what the person changed on top of it. This is exactly what the code carries, and
/// what `start.json` keeps: what is not here does not survive a reinstall.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Choice {
    pub style: Style,
    pub layout: Arrangement,
    pub wheel: Wheel,
    /// The commands whose keys differ from the style's, sorted by number; an empty list means
    /// "this command has no key". What equals the style is never stored.
    pub keys: Vec<(Cmd, Vec<Chord>)>,
    /// The timeline's look and the click habits (controls-preset-look): the tile's unless changed in Preferences.
    pub look: Look,
    pub habits: Habits,
    /// The preferences a code of version 2 carries (D3): set only on the code the window gives
    /// and on one read from such a code; `start.json` keeps them in their own rows, never here.
    pub prefs: Option<CodePrefs>,
}

impl Default for Choice {
    fn default() -> Choice {
        Choice::of(Style::Own)
    }
}

/// The three preferences of the owner's answer 2 (2026-11-07: "в.2. а"); `None` — the code does
/// not say, entering it leaves that one as it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct CodePrefs {
    /// `Some(None)` — the language follows the system.
    pub lang: Option<Option<crate::i18n::Lang>>,
    pub economy: Option<bool>,
    pub update_check: Option<bool>,
}

/// The languages by number in a code: **frozen, append only**; 0 is "follow the system".
const CODE_LANGS: [Option<crate::i18n::Lang>; 6] = {
    use crate::i18n::Lang;
    [None, Some(Lang::Ru), Some(Lang::En), Some(Lang::Es), Some(Lang::Zh), Some(Lang::Ar)]
};
/// The language byte of a code that does not say.
const LANG_UNSAID: u8 = 255;

impl CodePrefs {
    /// The preference bytes; a version-3 code with no preferences says "unsaid" for all of them.
    fn pack_or_unsaid(self, said: bool) -> [u8; 3] {
        if said { self.pack() } else { [LANG_UNSAID, 0, 0] }
    }

    fn pack(self) -> [u8; 3] {
        let lang = match self.lang {
            Some(l) => CODE_LANGS.iter().position(|c| *c == l).unwrap_or(0) as u8,
            None => LANG_UNSAID,
        };
        let mut flags = 0u8;
        for (i, v) in [self.economy, self.update_check].into_iter().enumerate() {
            if let Some(on) = v {
                flags |= (on as u8) << i | 1 << (i + 2);
            }
        }
        [lang, flags, 0]
    }

    fn unpack(b: [u8; 3]) -> Result<CodePrefs, CodeError> {
        let lang = match b[0] {
            LANG_UNSAID => None,
            n => Some(*CODE_LANGS.get(n as usize).ok_or(CodeError::Newer)?),
        };
        let flag = |i: u8| (b[1] & 1 << (i + 2) != 0).then_some(b[1] & 1 << i != 0);
        Ok(CodePrefs { lang, economy: flag(0), update_check: flag(1) })
    }
}

/// Why a code was refused: each with its own words, nothing is applied (rule 16).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum CodeError {
    /// Letters that are not in the code's alphabet, or too short to be a code.
    Unreadable,
    /// The check digits disagree: a typo.
    Typo,
    /// Made by a newer Kinetren.
    Newer,
}

impl CodeError {
    pub fn text(self) -> Text {
        match self {
            CodeError::Unreadable => k::controls::code::UNREADABLE,
            CodeError::Typo => k::controls::code::TYPO,
            CodeError::Newer => k::controls::code::NEWER,
        }
    }
}

/// The newest version this build writes: 2 carries [`CodePrefs`], 3 the look and the habits (controls-preset-look D3); a
/// code that needs neither is still written as version 1, one without a changed look as 2, so a code given before reads
/// the same (t1702).
const CODE_VERSION: u8 = 3;
/// Crockford's base 32: no I, L, O, U, so what a person misreads cannot be a different letter.
const ALPHABET: &[u8; 32] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ";
const CODE_GROUP: usize = 5;
/// Keys per command a code can carry (two bits of the header byte): the list offers no more.
pub const MAX_CHORDS: usize = 3;

fn crc16(bytes: &[u8]) -> u16 {
    let mut crc: u16 = 0xFFFF;
    for b in bytes {
        crc ^= (*b as u16) << 8;
        for _ in 0..8 {
            crc = if crc & 0x8000 != 0 { crc << 1 ^ 0x1021 } else { crc << 1 };
        }
    }
    crc
}

fn to_base32(bytes: &[u8]) -> String {
    let mut out = String::new();
    let (mut acc, mut bits) = (0u32, 0u32);
    for b in bytes {
        acc = acc << 8 | *b as u32;
        bits += 8;
        while bits >= 5 {
            bits -= 5;
            out.push(ALPHABET[(acc >> bits & 31) as usize] as char);
        }
        acc &= (1 << bits) - 1;
    }
    if bits > 0 {
        out.push(ALPHABET[(acc << (5 - bits) & 31) as usize] as char);
    }
    out
}

fn from_base32(text: &str) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    let (mut acc, mut bits) = (0u32, 0u32);
    for ch in text.chars() {
        if ch == '-' || ch.is_whitespace() {
            continue;
        }
        // what a person reads from paper: lower case, O for zero, I and L for one
        let ch = match ch.to_ascii_uppercase() {
            'O' => '0',
            'I' | 'L' => '1',
            other => other,
        };
        let v = ALPHABET.iter().position(|a| *a as char == ch)? as u32;
        acc = acc << 5 | v;
        bits += 5;
        if bits >= 8 {
            bits -= 8;
            out.push((acc >> bits & 255) as u8);
            acc &= (1 << bits) - 1;
        }
    }
    Some(out)
}

impl Choice {
    pub fn of(style: Style) -> Choice {
        Choice {
            style,
            layout: style.layout(),
            wheel: style.wheel(),
            keys: Vec::new(),
            look: style.look(),
            habits: style.habits(),
            prefs: None,
        }
    }

    /// Nothing changed on top of the tile (the preferences a code carries are not the tile's).
    pub fn is_factory(&self) -> bool {
        self.layout == self.style.layout()
            && self.wheel == self.style.wheel()
            && self.keys.is_empty()
            && self.look == self.style.look()
            && self.habits == self.style.habits()
    }

    /// The look or the habits differ from the tile's: the code must carry them (version 3).
    fn carries_look(&self) -> bool {
        self.look != self.style.look() || self.habits != self.style.habits()
    }

    /// The keys of a command as they stand.
    pub fn keys_of(&self, cmd: Cmd) -> &[Chord] {
        match self.keys.iter().find(|o| o.0 == cmd) {
            Some(o) => &o.1,
            None => self.style.keys_of(cmd),
        }
    }

    pub fn is_changed(&self, cmd: Cmd) -> bool {
        self.keys.iter().any(|o| o.0 == cmd)
    }

    /// Replace the keys of a command; what equals the style is dropped, so a code never carries
    /// a change that changes nothing.
    pub fn set_keys(&mut self, cmd: Cmd, keys: Vec<Chord>) {
        self.keys.retain(|o| o.0 != cmd);
        if keys != self.style.keys_of(cmd) {
            self.keys.push((cmd, keys));
            self.keys.sort_by_key(|o| o.0);
        }
    }

    /// The key at `slot` becomes `chord` (`None` — one more key).
    pub fn bind(&mut self, cmd: Cmd, slot: Option<usize>, chord: Chord) {
        let mut keys = self.keys_of(cmd).to_vec();
        match slot.filter(|s| *s < keys.len()) {
            Some(s) => keys[s] = chord,
            None => keys.push(chord),
        }
        self.set_keys(cmd, keys);
    }

    /// The key at `slot` goes away.
    pub fn unbind(&mut self, cmd: Cmd, slot: usize) {
        let mut keys = self.keys_of(cmd).to_vec();
        if slot < keys.len() {
            keys.remove(slot);
            self.set_keys(cmd, keys);
        }
    }

    /// A command gives one key up: the person agreed to take it from there.
    pub fn release(&mut self, cmd: Cmd, chord: Chord) {
        let keys = self.keys_of(cmd).iter().copied().filter(|c| *c != chord).collect();
        self.set_keys(cmd, keys);
    }

    /// The command back to the style's keys.
    pub fn reset_keys(&mut self, cmd: Cmd) {
        self.keys.retain(|o| o.0 != cmd);
    }

    /// The code: version, style, layout, wheel, (version 2: the preferences,) the changed commands,
    /// a CRC-16 of all of it, in groups of five letters. Everything is a number from a frozen table.
    pub fn to_code(&self) -> String {
        // the oldest version that says it all: a code given before reads the same (t1702)
        let version = if self.carries_look() { CODE_VERSION } else if self.prefs.is_some() { 2 } else { 1 };
        let mut b = vec![version, self.style as u8, self.layout as u8, self.wheel.pack()];
        if version >= 2 {
            b.extend(self.prefs.unwrap_or_default().pack_or_unsaid(self.prefs.is_some()));
        }
        if version >= 3 {
            b.push(self.look.pack());
            b.push(self.habits.pack());
        }
        for (cmd, keys) in &self.keys {
            b.push(*cmd as u8 | (keys.len().min(MAX_CHORDS) as u8) << 6);
            for chord in keys.iter().take(MAX_CHORDS) {
                let n = KEYS.iter().position(|k| *k == chord.key).unwrap_or(0) as u8;
                b.push(n);
                b.push(chord.ctrl as u8 | (chord.shift as u8) << 1 | (chord.alt as u8) << 2);
            }
        }
        let crc = crc16(&b);
        b.extend(crc.to_be_bytes());
        let text = to_base32(&b);
        let groups: Vec<&str> = text.as_bytes().chunks(CODE_GROUP).map(|g| std::str::from_utf8(g).unwrap_or("")).collect();
        groups.join("-")
    }

    pub fn from_code(text: &str) -> Result<Choice, CodeError> {
        let mut b = from_base32(text).ok_or(CodeError::Unreadable)?;
        // a to_base32 tail of under one byte decodes to nothing: there is nothing to strip
        if b.len() < 6 {
            return Err(CodeError::Unreadable);
        }
        let crc = u16::from_be_bytes([b[b.len() - 2], b[b.len() - 1]]);
        b.truncate(b.len() - 2);
        if crc16(&b) != crc {
            return Err(CodeError::Typo);
        }
        if b[0] > CODE_VERSION {
            return Err(CodeError::Newer);
        }
        let style = Style::from_code(b[1]).ok_or(CodeError::Newer)?;
        let layout = Arrangement::from_code(b[2]).ok_or(CodeError::Newer)?;
        let wheel = Wheel::unpack(b[3]).ok_or(CodeError::Newer)?;
        let mut at = 4;
        let prefs = if b[0] >= 2 {
            let Some(p) = b.get(4..7) else { return Err(CodeError::Unreadable) };
            at = 7;
            let prefs = CodePrefs::unpack([p[0], p[1], p[2]])?;
            // a version-3 code with nothing said carries no preferences; a version-2 code always does
            (b[0] < 3 || prefs != CodePrefs::default()).then_some(prefs)
        } else {
            None
        };
        // version 3 carries the look and the habits; an older code takes its tile's
        let (mut look, mut habits) = (style.look(), style.habits());
        if b[0] >= 3 {
            let (Some(l), Some(h)) = (b.get(at), b.get(at + 1)) else { return Err(CodeError::Unreadable) };
            look = Look::unpack(*l).ok_or(CodeError::Newer)?;
            habits = Habits::unpack(*h);
            at += 2;
        }
        let mut keys: Vec<(Cmd, Vec<Chord>)> = Vec::new();
        while at < b.len() {
            let head = b[at];
            at += 1;
            let cmd = cmd_from(head & 63).ok_or(CodeError::Newer)?;
            let mut list = Vec::new();
            for _ in 0..head >> 6 {
                let (Some(n), Some(m)) = (b.get(at), b.get(at + 1)) else {
                    return Err(CodeError::Unreadable);
                };
                at += 2;
                let key = *KEYS.get(*n as usize).ok_or(CodeError::Newer)?;
                list.push(Chord { key, ctrl: m & 1 != 0, shift: m & 2 != 0, alt: m & 4 != 0 });
            }
            keys.push((cmd, list));
        }
        Ok(Choice { style, layout, wheel, keys, look, habits, prefs })
    }
}

/// The commands pressed this frame, IN THE ORDER PRESSED (test-hygiene, found-defects 99/166).
/// A set kept one of each: a slow frame read → → → ← together, and the frame step moved by
/// 0 instead of 2; three Ctrl+Z were one undo. A fixed array: the frame path allocates nothing
/// (invariant 12), and a frame that reads more presses than it holds keeps the first ones.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Pressed {
    cmds: [Option<Cmd>; Pressed::CAP],
    len: usize,
}

impl Default for Pressed {
    fn default() -> Pressed {
        Pressed { cmds: [None; Pressed::CAP], len: 0 }
    }
}

impl Pressed {
    const CAP: usize = 32;

    pub fn add(&mut self, cmd: Cmd) {
        if self.len < Self::CAP {
            self.cmds[self.len] = Some(cmd);
            self.len += 1;
        }
    }

    /// Drops every press of `cmd`.
    pub fn remove(&mut self, cmd: Cmd) {
        for c in &mut self.cmds[..self.len] {
            if *c == Some(cmd) {
                *c = None;
            }
        }
    }

    /// The presses in order.
    pub fn iter(&self) -> impl Iterator<Item = Cmd> + '_ {
        self.cmds[..self.len].iter().flatten().copied()
    }
}

/// A [`Choice`] compiled once for the frames: the lookup and the printed labels, so a draw path
/// neither searches nor allocates (invariant 12).
pub struct Controls {
    pub choice: Choice,
    map: HashMap<Chord, Cmd>,
    labels: [String; CMD_COUNT],
    labels_all: [String; CMD_COUNT],
    play_key: Option<Key>,
}

impl Default for Controls {
    fn default() -> Controls {
        Controls::new(Choice::default())
    }
}

/// A command with no key prints this in a hint.
const NO_KEY: &str = "—";

impl Controls {
    pub fn new(choice: Choice) -> Controls {
        let mut map = HashMap::new();
        let mut labels: [String; CMD_COUNT] = std::array::from_fn(|_| String::new());
        let mut labels_all: [String; CMD_COUNT] = std::array::from_fn(|_| NO_KEY.to_string());
        for (cmd, _, _) in COMMANDS {
            let keys = choice.keys_of(*cmd);
            for chord in keys {
                map.entry(*chord).or_insert(*cmd);
            }
            if let Some(first) = keys.first() {
                labels[*cmd as usize] = first.label();
                labels_all[*cmd as usize] = keys.iter().map(|c| c.label()).collect::<Vec<_>>().join(" / ");
            }
        }
        let play_key = choice.keys_of(Cmd::PlayPause).first().map(|c| c.key);
        Controls { choice, map, labels, labels_all, play_key }
    }

    /// The first key of a command, for a menu item's right side; empty — it has none.
    pub fn label(&self, cmd: Cmd) -> &str {
        &self.labels[cmd as usize]
    }

    /// All its keys, for a hint: `—` when it has none.
    pub fn label_all(&self, cmd: Cmd) -> &str {
        &self.labels_all[cmd as usize]
    }

    /// The key of the transport machine: tap, double tap, hold, Ctrl+hold.
    pub fn play_key(&self) -> Option<Key> {
        self.play_key
    }

    /// egui's own interface zoom holds Ctrl+=, Ctrl+- and Ctrl+0 (and Ctrl+Plus) and consumes
    /// them at the frame's end. It keeps them while the scale's commands stand on exactly those
    /// keys; a style or a person that moves them takes all three, and `handle_keys` scales by the
    /// table instead (D4).
    pub fn ui_zoom_keys_free(&self) -> bool {
        [(Cmd::ScaleUp, Key::Equals), (Cmd::ScaleDown, Key::Minus), (Cmd::ScaleReset, Key::Num0)]
            .into_iter()
            .all(|(cmd, key)| self.choice.keys_of(cmd) == [c(key)])
            && !self.map.contains_key(&c(Key::Plus))
    }

    /// Who owns exactly this chord. The transport machine owns Ctrl+its key (the reverse hold) and Shift+its key (the
    /// steady hold) too.
    pub fn holder(&self, chord: Chord) -> Option<Cmd> {
        // the transport machine owns the play key with Ctrl (the reverse hold) and with Shift (the steady hold,
        // space-hold-steady D3) in every style: the key dialog shows them as taken
        if self.play_key == Some(chord.key) && !chord.alt {
            return Some(Cmd::PlayPause);
        }
        self.map.get(&chord).copied()
    }

    /// What a press means. An exact chord first; the old handler was lax about modifiers nobody
    /// bound (Shift+S split, Ctrl+Home jumped), and a default that does not change keeps that: an
    /// unbound Shift falls off every key but the arrows, and any unbound modifier falls off the
    /// keys that have no letter to protect.
    pub fn lookup(&self, chord: Chord) -> Option<Cmd> {
        if let Some(cmd) = self.map.get(&chord) {
            return Some(*cmd);
        }
        let arrow = matches!(chord.key, Key::ArrowLeft | Key::ArrowRight | Key::ArrowUp | Key::ArrowDown);
        if chord.shift && !arrow {
            let less = Chord { shift: false, ..chord };
            if let Some(cmd) = self.map.get(&less) {
                return Some(*cmd);
            }
        }
        if matches!(chord.key, Key::Delete | Key::Backspace | Key::Home | Key::End) && !chord.bare() {
            return self.map.get(&p(chord.key)).copied();
        }
        None
    }

    /// The commands of this frame, from the same events the old `key_pressed` read: an autorepeat
    /// IS a press here (a held arrow keeps stepping). egui-winit turns Ctrl+C, Ctrl+V and Ctrl+X
    /// into their own events (item 21), so those come back to the chord a person pressed.
    pub fn pressed(&self, i: &egui::InputState) -> Pressed {
        let mut set = Pressed::default();
        for e in &i.events {
            let chord = match e {
                // what was held when THIS key went down: `i.modifiers` is the state at the end of
                // the frame's input, and on a stalled frame that read Ctrl down, S down and Ctrl
                // up together it made Ctrl+S a bare S, a split (test-stability, t1672)
                egui::Event::Key { key, physical_key, pressed: true, modifiers, .. } => {
                    Chord::of(numpad_digit(*key, *physical_key), *modifiers)
                }
                egui::Event::Copy => c(Key::C),
                egui::Event::Cut => c(Key::X),
                egui::Event::Paste(_) => c(Key::V),
                _ => continue,
            };
            if let Some(cmd) = self.lookup(chord) {
                set.add(cmd);
            }
        }
        set
    }
}

/// The key a person pressed when Shift turned a numpad digit into a navigation key (canvas-view-and-pick D4; the
/// owner's з6: "shift+0 на нумпаде не работает"). With NumLock on, Shift inverts it: Shift+KP0 arrives as KP_Insert, so
/// the logical key is Insert and the table's Shift+0 never matched; the physical key is still the digit.
pub fn numpad_digit(key: Key, physical: Option<Key>) -> Key {
    let nav = matches!(
        key,
        Key::Insert | Key::End | Key::ArrowDown | Key::PageDown | Key::ArrowLeft | Key::ArrowRight | Key::Home | Key::ArrowUp | Key::PageUp | Key::Delete
    );
    match physical {
        Some(d @ (Key::Num0 | Key::Num1 | Key::Num2 | Key::Num3 | Key::Num4 | Key::Num5 | Key::Num6 | Key::Num7 | Key::Num8 | Key::Num9))
            if nav =>
        {
            d
        }
        _ => key,
    }
}

/// Every key's printed name, for the font guard (t1718).
#[cfg(test)]
pub fn key_labels() -> Vec<String> {
    KEYS.iter().map(|k| p(*k).label()).collect()
}
