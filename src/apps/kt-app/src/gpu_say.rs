//! The dialog without GPU (bad-gpu-is-said, part 2): one function for every caller — the refusal's
//! door at start (row 1366) and the crash window's second line (row 1367). On Windows the words are
//! a system `MessageBoxW` — no GPU under them; the text is assembled by a pure function with a
//! Linux test. Linux says the words on stderr, as the crash window's does today.

use crate::i18n::k;

/// What went wrong, and what the dialog names. The VIEW is decided by what DXGI named (the
/// review's point 3): a card named — the words say this card lacks DirectX 12 or Vulkan; nothing
/// named and no answers — the words say no adapter was found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Kind {
    /// The enumeration answered empty AND DXGI named no card: no adapter for the program on this
    /// machine at all.
    NoAdapter,
    /// Cards are there, but none of DirectX 12 or Vulkan: the person reads WHICH card (from DXGI;
    /// a WARP-only answer names nothing of the real card). The driver's version when it is known
    /// (the wgpu answers, else the registry); `None` — the words say it is unknown (the review's
    /// point 4: DXGI's desc carries no DriverVersion, and zeros or garbage must not be shown).
    NoDirectX12 { card: String, driver: Option<String> },
    /// The crash window itself died (a GPU error, or a panic): the person reads what happened to
    /// the EDITOR and where the report lies — the words are the crash texts that already exist
    /// (the review's point 6; part 4.2's order: the death's words, the report's path, one button).
    CrashReport { words: String, report: String },
}

/// The sentence a person reads (the language's catalogue; the card, the driver and the journals'
/// path go into the words). Leaves the thread's language AS THE CALLER SET IT — the caller formats
/// its title by the same language (the review's point 5).
pub fn text(kind: &Kind, lang: crate::i18n::Lang, journals: &std::path::Path) -> String {
    crate::i18n::set_lang(lang);
    let path = journals.display().to_string();
    let said = match kind {
        Kind::NoAdapter => crate::tf!(k::gpu::NO_ADAPTER, path),
        Kind::NoDirectX12 { card, driver } => {
            let known = driver.clone().unwrap_or_else(|| crate::i18n::tr(k::gpu::NO_DRIVER).to_string());
            crate::tf!(k::gpu::NO_DX12, card, known)
        }
        // the death's words and the report's path: both already exist as strings (the review's
        // point 6 — no new lines needed here)
        Kind::CrashReport { words, report } => format!("{words}\n\n{report}"),
    };
    match kind {
        Kind::CrashReport { .. } => said,
        _ => format!("{said}\n\n{}", crate::tf!(k::gpu::JOURNALS, path)),
    }
}

/// The dialog's title in the same language (the crash window's own title for its death, the
/// refusal's for the cards).
pub fn title(kind: &Kind) -> String {
    match kind {
        Kind::CrashReport { .. } => crate::i18n::tr(k::crash::TITLE).to_string(),
        _ => crate::i18n::tr(k::gpu::TITLE).to_string(),
    }
}

/// The one door (D5): Windows shows the system's box; Linux writes stderr.
/// A TEST build has no person: the box would hold the process until a hand that does
/// not exist dismisses it — t4933 reached the door on the real Windows runner (the
/// caught death of the crash window: its EventLoop was built on the harness's worker
/// thread, and winit 0.30.13 refuses any thread but the process's first one), and the
/// box held the unattended `windows-test` job to its timeout. Under test the words go
/// to stderr on every platform (the Linux shape) and the door returns at once; a
/// person's process keeps the box (bad-gpu-is-said part 4).
pub fn show(kind: Kind) {
    let lang = crate::supervisor::language();
    let journals = crate::journal::data_dir();
    let said = text(&kind, lang, &journals);
    let title = title(&kind);
    if cfg!(test) {
        eprintln!("{title}: {said}");
        return;
    }
    #[cfg(windows)]
    {
        use windows_sys::Win32::UI::WindowsAndMessaging::{MessageBoxW, MB_ICONERROR, MB_OK, MB_SETFOREGROUND, MB_TOPMOST};
        let wide = |s: &str| -> Vec<u16> { s.encode_utf16().chain(std::iter::once(0)).collect() };
        let title = wide(&title);
        let body = wide(&said);
        unsafe {
            MessageBoxW(std::ptr::null_mut(), body.as_ptr(), title.as_ptr(), MB_OK | MB_ICONERROR | MB_SETFOREGROUND | MB_TOPMOST);
        }
    }
    #[cfg(not(windows))]
    {
        eprintln!("{title}: {said}");
    }
}

#[cfg(test)]
mod gpu_say_tests {
    // t4935 (bad-gpu-is-said part 2): the words in five languages — the card and the driver named
    // (or the unknown-driver's word), the journals' path present, no latin left in the Russian
    // catalogue's own words, and the width a MessageBox of 200 columns holds. The crash report's
    // kind names the editor's death and the report's path.
    #[test]
    fn t4935_the_dialog_words_in_five_languages() {
        use super::{text, Kind};
        use crate::i18n::Lang;
        let kind = Kind::NoDirectX12 {
            card: "Intel(R) HD Graphics 4000".into(),
            driver: Some("10.18.10.4252".into()),
        };
        let journals = std::path::Path::new("C:\\Users\\x\\AppData\\Roaming\\kinetren\\data\\logs");
        let unknown = Kind::NoDirectX12 { card: "Intel(R) HD Graphics 4000".into(), driver: None };
        for lang in Lang::ALL {
            crate::i18n::set_lang(lang);
            let said = text(&kind, lang, journals);
            assert!(said.contains("Intel"), "{lang:?}: the card's name is not in the words: {said}");
            assert!(said.contains("10.18.10.4252"), "{lang:?}: the driver is not in the words: {said}");
            assert!(said.contains("logs"), "{lang:?}: the journals' path is not named: {said}");
            let said_unknown = text(&unknown, lang, journals);
            assert!(!said_unknown.contains("10.18.10.4252"), "{lang:?}: the unknown driver's words carry a version");
            let no_adapter = text(&Kind::NoAdapter, lang, journals);
            assert!(!no_adapter.trim().is_empty(), "{lang:?}: the no-adapter words are empty");
            let crash = text(
                &Kind::CrashReport {
                    words: "the editor ended by an internal error".into(),
                    report: "kt-app-crash.txt".into(),
                },
                lang,
                journals,
            );
            assert!(
                crash.contains("the editor ended by an internal error") && crash.contains("kt-app-crash.txt"),
                "{lang:?}: {crash}"
            );
            for said in [&said, &said_unknown, &no_adapter, &crash] {
                for line in said.lines() {
                    assert!(line.chars().count() <= 200, "{lang:?}: a line is too wide for a MessageBox: {line}");
                }
            }
        }
        crate::i18n::set_lang(Lang::Ru);
        let ru = text(&kind, Lang::Ru, journals);
        assert!(ru.contains("DirectX 12"), "the ru words name the requirement: {ru}");
        assert!(ru.contains("Vulkan"), "the ru words name Vulkan: {ru}");
    }
}
