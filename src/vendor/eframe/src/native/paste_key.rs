//! The paste key with an empty system clipboard (Kinetren, found-defects 942; see `KINETREN.md`).

use std::sync::atomic::{AtomicBool, Ordering};
use winit::event::{ElementState, WindowEvent};
use winit::keyboard::{Key, KeyCode, NamedKey, PhysicalKey};

/// The command modifier and Shift as the last `ModifiersChanged` set them (Ctrl, Cmd on a Mac), as egui-winit keeps its
/// own.
static COMMAND: AtomicBool = AtomicBool::new(false);
static SHIFT: AtomicBool = AtomicBool::new(false);

/// Whether `event` is the paste command's key going down as egui-winit reads it (`is_paste_command`). Every event passes
/// through here, so the modifiers are followed too.
pub(crate) fn is_paste(event: &WindowEvent) -> bool {
    match event {
        WindowEvent::ModifiersChanged(m) => {
            let s = m.state();
            COMMAND.store(if cfg!(target_os = "macos") { s.super_key() } else { s.control_key() }, Ordering::Relaxed);
            SHIFT.store(s.shift_key(), Ordering::Relaxed);
            false
        }
        WindowEvent::KeyboardInput { event, is_synthetic, .. } => {
            let logical = match &event.logical_key {
                Key::Character(c) => Logical::Char(c.as_str()),
                Key::Named(NamedKey::Paste) => Logical::Paste,
                Key::Named(NamedKey::Insert) => Logical::Insert,
                Key::Named(_) => Logical::OtherNamed,
                Key::Unidentified(_) | Key::Dead(_) => Logical::None,
            };
            let place = match event.physical_key {
                PhysicalKey::Code(KeyCode::KeyV) => Place::V,
                PhysicalKey::Code(KeyCode::Insert) => Place::Insert,
                _ => Place::Other,
            };
            reads_as_paste(
                logical,
                place,
                event.state == ElementState::Pressed,
                *is_synthetic,
                COMMAND.load(Ordering::Relaxed),
                SHIFT.load(Ordering::Relaxed),
            )
        }
        _ => false,
    }
}

/// The logical key as egui-winit reads it.
#[derive(Clone, Copy, Debug)]
pub enum Logical<'a> {
    /// A character key, as egui names it.
    Char(&'a str),
    /// The Paste key.
    Paste,
    /// The Insert key.
    Insert,
    /// A named key that is neither (egui maps most of them: no paste key).
    OtherNamed,
    /// No logical key (unidentified, dead).
    None,
}

/// The physical place of the key, where it matters to the paste command.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    /// V's place on a Latin keyboard.
    V,
    /// Insert's place.
    Insert,
    /// Any other place.
    Other,
}

/// egui-winit's reading of a key: a synthetic press (winit sends one per held key when the window gets the focus) is no
/// press; the key is the LOGICAL one, and the physical place only when the logical key gives no egui key (a layout with
/// no Latin letters); then the paste command is the command modifier with V, Shift+Insert on Windows, or Paste.
pub fn reads_as_paste(logical: Logical<'_>, place: Place, pressed: bool, synthetic: bool, command: bool, shift: bool) -> bool {
    if !pressed || synthetic {
        return false;
    }
    let from_logical = match logical {
        Logical::Char(c) => egui::Key::from_name(c),
        Logical::Paste => Some(egui::Key::Paste),
        Logical::Insert => Some(egui::Key::Insert),
        Logical::OtherNamed => Some(egui::Key::Escape),
        Logical::None => None,
    };
    let key = from_logical.or(match place {
        Place::V => Some(egui::Key::V),
        Place::Insert => Some(egui::Key::Insert),
        Place::Other => None,
    });
    key == Some(egui::Key::Paste)
        || (command && key == Some(egui::Key::V))
        || (cfg!(target_os = "windows") && shift && key == Some(egui::Key::Insert))
}
