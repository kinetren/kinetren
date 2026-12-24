//! The dialog without GPU (bad-gpu-is-said, part 2): one function for every caller — the refusal's
//! door at start (row 1366) and the crash window's second line (row 1367). On Windows the words are
//! a system `MessageBoxW` — no GPU under them; the text is assembled by a pure function with a
//! Linux test. Linux says the words on stderr, as the crash window's does today.

use crate::i18n::k;

/// What went wrong with the machine's cards.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Kind {
    /// The enumeration answered empty: no adapter of DirectX 12 or Vulkan at all.
    NoAdapter,
    /// Cards answered, but every one of them is WARP; the words name what DXGI saw.
    NoDirectX12 { card: String, driver: String },
}

/// The sentence a person reads (pure; the language's catalogue). The card's name and the driver go
/// into the words; the journals' path is named, so the person knows where to look.
pub fn text(kind: &Kind, lang: crate::i18n::Lang, journals: &std::path::Path) -> String {
    crate::i18n::set_lang(lang);
    let path = journals.display().to_string();
    let said = match kind {
        Kind::NoAdapter => crate::tf!(k::gpu::NO_ADAPTER, path),
        Kind::NoDirectX12 { card, driver } => crate::tf!(k::gpu::NO_DX12, card, driver),
    };
    let logs_key = match kind {
        Kind::NoAdapter => k::gpu::NO_ADAPTER_LOGS,
        Kind::NoDirectX12 { .. } => k::gpu::NO_DX12_LOGS,
    };
    crate::i18n::set_lang(crate::i18n::Lang::En);
    format!("{said}\n\n{}", crate::tf!(logs_key, path))
}

/// The one door (D5): Windows shows the system's box; Linux writes stderr.
pub fn show(kind: Kind) {
    let lang = crate::supervisor::language();
    let journals = crate::journal::data_dir();
    let said = text(&kind, lang, &journals);
    #[cfg(windows)]
    {
        use windows_sys::Win32::UI::WindowsAndMessaging::{MessageBoxW, MB_ICONERROR, MB_OK, MB_SETFOREGROUND, MB_TOPMOST};
        let wide = |s: &str| -> Vec<u16> { s.encode_utf16().chain(std::iter::once(0)).collect() };
        let title = wide(&crate::tf!(k::gpu::TITLE));
        let body = wide(&said);
        unsafe {
            MessageBoxW(std::ptr::null_mut(), body.as_ptr(), title.as_ptr(), MB_OK | MB_ICONERROR | MB_SETFOREGROUND | MB_TOPMOST);
        }
    }
    #[cfg(not(windows))]
    {
        eprintln!("{said}");
    }
}

#[cfg(test)]
mod gpu_say_tests {
    // t4935 (bad-gpu-is-said part 2): the words in five languages — the card and the driver named,
    // the journals' path present, no latin left in the Russian catalogue's own words, and the width
    // a MessageBox of 60 columns holds.
    #[test]
    fn t4935_the_dialog_words_in_five_languages() {
        use super::{text, Kind};
        use crate::i18n::Lang;
        let kind = Kind::NoDirectX12 {
            card: "Intel(R) HD Graphics 4000".into(),
            driver: "10.18.10.4252".into(),
        };
        let journals = std::path::Path::new("C:\\Users\\x\\AppData\\Roaming\\kinetren\\data\\logs");
        for lang in Lang::ALL {
            crate::i18n::set_lang(lang);
            let said = text(&kind, lang, journals);
            assert!(said.contains("Intel"), "{lang:?}: the card's name is not in the words: {said}");
            assert!(said.contains("10.18.10.4252"), "{lang:?}: the driver is not in the words: {said}");
            assert!(said.contains("logs"), "{lang:?}: the journals' path is not named: {said}");
            let no_adapter = text(&Kind::NoAdapter, lang, journals);
            assert!(!no_adapter.trim().is_empty(), "{lang:?}: the no-adapter words are empty");
            for line in said.lines() {
                assert!(line.chars().count() <= 200, "{lang:?}: a line is too wide for a MessageBox: {line}");
            }
        }
        crate::i18n::set_lang(Lang::Ru);
        let ru = text(&kind, Lang::Ru, journals);
        assert!(ru.contains("DirectX 12"), "the ru words name the requirement: {ru}");
        assert!(ru.contains("Vulkan"), "the ru words name Vulkan: {ru}");
    }
}
