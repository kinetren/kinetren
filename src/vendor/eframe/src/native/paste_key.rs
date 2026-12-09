//! The paste key with an empty system clipboard (Kinetren, found-defects 942; see `KINETREN.md`).

use std::sync::atomic::{AtomicBool, Ordering};
use winit::event::{ElementState, WindowEvent};
use winit::keyboard::{Key, KeyCode, NamedKey, PhysicalKey};

/// The command modifier and Shift as the last `ModifiersChanged` set them (Ctrl, Cmd on a Mac), as egui-winit keeps its
/// own.
static COMMAND: AtomicBool = AtomicBool::new(false);
static SHIFT: AtomicBool = AtomicBool::new(false);

/// Whether `event` is the paste command's key going down, as egui-winit reads it: the command modifier with V by its
/// letter or by its place on the keyboard (a layout with no Latin letters), Shift+Insert on Windows, or the Paste key
/// (egui-winit's `is_paste_command`). Every event passes
/// through here, so the modifier is followed too.
pub(crate) fn is_paste(event: &WindowEvent) -> bool {
    match event {
        WindowEvent::ModifiersChanged(m) => {
            let s = m.state();
            COMMAND.store(if cfg!(target_os = "macos") { s.super_key() } else { s.control_key() }, Ordering::Relaxed);
            SHIFT.store(s.shift_key(), Ordering::Relaxed);
            false
        }
        WindowEvent::KeyboardInput { event, .. } if event.state == ElementState::Pressed => {
            let v = matches!(&event.logical_key, Key::Character(c) if c.eq_ignore_ascii_case("v"))
                || event.physical_key == PhysicalKey::Code(KeyCode::KeyV);
            let insert = matches!(event.logical_key, Key::Named(NamedKey::Insert));
            matches!(event.logical_key, Key::Named(NamedKey::Paste))
                || (COMMAND.load(Ordering::Relaxed) && v)
                || (cfg!(target_os = "windows") && SHIFT.load(Ordering::Relaxed) && insert)
        }
        _ => false,
    }
}
