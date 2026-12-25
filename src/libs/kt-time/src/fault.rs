//! The process records its own death (found-defects 860).
//!
//! A test that dies natively (`0xc0000005`, an access violation inside a DLL of the platform) leaves the job's log a
//! code and nothing else, and WER kept no dump of it. Behind `KT_FAULT_RECORD` — the CI job `windows-test` sets it —
//! a vectored handler, first in the dispatcher's list, writes what it sees of the exception to **stderr** and lets
//! the death go on as it would have (`EXCEPTION_CONTINUE_SEARCH`: nothing is swallowed). nextest prints a dead
//! test's stderr, so the next run names the place without a dump. The record holds:
//!
//! * who: the process (its executable, base, PE stamp), the thread and the name it gave itself — with the first
//!   actor it parks with, or at its start (`rest::Actor::name_here`, for a thread that may end before a park);
//! * what: the exception's code; the faulting address with its module, the offset in the module (the RVA) and the
//!   start of the function it is in (the module's own table, `.pdata`); for an access violation — reading, writing
//!   or executing, the address, and whether that memory is committed, reserved or free; the COM apartment of the
//!   thread; whether the process is in a job and the limits of that job (`IsProcessInJob`,
//!   `QueryInformationJobObject`);
//! * the frames of the crashed thread from the faulting one, walked from the exception's context
//!   (`RtlLookupFunctionEntry` + `RtlVirtualUnwind`: what `CaptureStackBackTrace` walks with, but from the fault
//!   instead of from the handler): each with its module and RVA and function start;
//! * the names, as far as they are found without a debugger: a DLL's exports; the executable's own functions from
//!   the symbol table of its file (the linker keeps it; the CI job builds without DWARF, so it is the only table
//!   there). A Rust symbol is written as it is encoded, then its identifiers in order ([`identifiers`]).
//!
//! Without the variable (a person's launch, a developer's run) nothing runs on a system that is not Windows, and on
//! Windows one read of the variable per process and one atomic load per actor ([`ensure`], called by
//! `rest::Actor::new`): no handler is added, no thread is started, no name is kept.
//!
//! The handler allocates nothing and takes no lock of the program — a crashed thread may hold either. It writes
//! line by line, so a second fault inside it loses the tail and not the head: the walk comes before the names. A
//! watchdog thread ends the process if the handler itself stands for 20 s (the test must still end). At most
//! [`MAX_RECORDS`] records are written in a process: an exception that someone catches and goes on is recorded too.
//!
//! The text of the record is this file's portable half, compiled and tested everywhere (t4676); the FFI, the walk
//! and the names are its Windows half (t4677, t4678).

use core::fmt;
#[cfg(all(windows, target_pointer_width = "64"))]
use std::thread;

/// The variable the CI job `windows-test` sets. On when it is set to anything but empty and `0`.
pub const VARIABLE: &str = "KT_FAULT_RECORD";
/// Records a process writes at most.
pub const MAX_RECORDS: u32 = 8;
/// A C++ exception (`throw`): raised by the debug layer's probes by dozens and benign — counted, not
/// recorded (native-report-windows).
pub const CPP_EXCEPTION: u32 = 0xE06D_7363;
/// `FILE_APPEND_DATA` (the `CreateFileW` disposition), `FILE_END` (the `SetFilePointerEx` origin) —
/// the records' file's named arguments; the share (`FILE_SHARE_READ`) and the attributes
/// (`FILE_ATTRIBUTE_NORMAL`) are written in place, so a reader sees the call whole (native-report-windows).
const FILE_APPEND_DATA: u32 = 0x0000_0004;
const FILE_END: u32 = 2;
const OPEN_ALWAYS: u32 = 4;
/// Frames of the crashed thread at most.
pub const MAX_FRAMES: usize = 64;

/// Names the file the records are appended to (`<data>/kt-app-crash.raw`, `journal::NATIVE_RAW`): the
/// editor's and the supervisor's starts call it before any work (native-report-windows). The handler
/// asks for its sink only where a line will be written — an exception the policy does not record
/// touches nothing; the first such ask opens the file with `CreateFileW`+`WriteFile`, no allocation.
/// Without the call the records go to stderr alone, as the CI's test jobs read them.
#[cfg(all(windows, target_pointer_width = "64"))]
pub fn set_raw_path(path: &std::path::Path) {
    win::set_raw_path(path);
}

/// No records' file on a system without the catcher: nothing to name.
#[cfg(not(all(windows, target_pointer_width = "64")))]
pub fn set_raw_path(_path: &std::path::Path) {}

/// Reads the variable once and installs the catcher; one atomic load on every later call. Nothing on a
/// system that is not Windows. In the product the catcher stands ALWAYS (native-report-windows: a
/// person's launch has no stderr anywhere, the record goes to the data folder) — the variable no longer
/// gates it, and `KT_FAULT_RECORD=0` turns it OFF for a run that must not record.
#[inline]
pub fn ensure() {
    #[cfg(all(windows, target_pointer_width = "64"))]
    win::ensure();
}

/// Whether the catcher stands in this process: the variable was set and the handler was added.
#[inline]
pub fn installed() -> bool {
    #[cfg(all(windows, target_pointer_width = "64"))]
    {
        win::installed()
    }
    #[cfg(not(all(windows, target_pointer_width = "64")))]
    {
        false
    }
}

/// A thread gives itself the name of an actor of its own, for the record: called by `rest` from the thread
/// itself, at a park or by `Actor::name_here` at its start — never by a hand-over or a making, which is another
/// thread's word. Windows, and only with the catcher on: one atomic load otherwise.
#[cfg(all(windows, target_pointer_width = "64"))]
#[inline]
pub(crate) fn name_thread(name: &str) {
    win::name_thread(name);
}

/// Whether the catcher records `code`: an error (the severity's high bit), but not a debugger's breakpoint or
/// single step.
pub fn is_recorded(code: u32) -> bool {
    code & 0x8000_0000 != 0 && code != 0x8000_0003 && code != 0x8000_0004
}

/// What an exception code is called, when this module knows it.
pub fn code_name(code: u32) -> Option<&'static str> {
    Some(match code {
        0xC000_0005 => "access violation",
        0xC000_0006 => "in-page error",
        0xC000_0008 => "invalid handle",
        0xC000_000D => "invalid parameter",
        0xC000_001D => "illegal instruction",
        0xC000_0025 => "non-continuable exception",
        0xC000_0040 => "a stack buffer was overrun",
        0xC000_008C => "array bounds exceeded",
        0xC000_008D => "float denormal operand",
        0xC000_008E => "float divide by zero",
        0xC000_008F => "float inexact result",
        0xC000_0090 => "float overflow",
        0xC000_0091 => "float invalid operation",
        0xC000_0092 => "float stack check",
        0xC000_00FD => "stack overflow",
        0xC000_0409 => "stack buffer overrun (fast fail)",
        0xC000_041D => "an exception inside a user callback",
        0x8000_0003 => "breakpoint",
        0x8000_0004 => "single step",
        0xE06D_7363 => "a C++ exception",
        _ => return None,
    })
}

/// The kind of an access violation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Access {
    Read,
    Write,
    Execute,
}

impl Access {
    /// `ExceptionInformation[0]` of an access violation: 0 a read, 1 a write, 8 an instruction the data-execution
    /// prevention refused.
    pub fn of(kind: u64) -> Option<Access> {
        match kind {
            0 => Some(Access::Read),
            1 => Some(Access::Write),
            8 => Some(Access::Execute),
            _ => None,
        }
    }

    fn said(self) -> &'static str {
        match self {
            Access::Read => "reading",
            Access::Write => "writing",
            Access::Execute => "executing",
        }
    }
}

/// What the memory at an address is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Memory {
    /// In use; its protection as the system says it.
    Committed(u32),
    Reserved,
    Free,
    Unknown,
}

/// What a protection says, when this module knows it.
pub fn protect_name(protect: u32) -> Option<&'static str> {
    Some(match protect & 0xFF {
        0x01 => "no access",
        0x02 => "read only",
        0x04 => "read and write",
        0x08 => "read and write (copy on write)",
        0x10 => "execute",
        0x20 => "read and execute",
        0x40 => "read, write and execute",
        0x80 => "execute (copy on write)",
        _ => return None,
    })
}

/// The limits of a job object this module names (`LimitFlags`).
const LIMITS: [(u32, &str); 15] = [
    (0x0001, "WORKINGSET"),
    (0x0002, "PROCESS_TIME"),
    (0x0004, "JOB_TIME"),
    (0x0008, "ACTIVE_PROCESS"),
    (0x0010, "AFFINITY"),
    (0x0020, "PRIORITY_CLASS"),
    (0x0040, "PRESERVE_JOB_TIME"),
    (0x0080, "SCHEDULING_CLASS"),
    (0x0100, "PROCESS_MEMORY"),
    (0x0200, "JOB_MEMORY"),
    (0x0400, "DIE_ON_UNHANDLED_EXCEPTION"),
    (0x0800, "BREAKAWAY_OK"),
    (0x1000, "BREAKAWAY_SILENT"),
    (0x2000, "KILL_ON_JOB_CLOSE"),
    (0x4000, "SUBSET_AFFINITY"),
];

/// A loaded module as the record names it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Module<'a> {
    /// Its full path.
    pub path: &'a str,
    pub base: u64,
}

impl Module<'_> {
    /// The file's name: after the last separator.
    pub fn file(&self) -> &str {
        file_of(self.path)
    }
}

/// The file's name of a path: after the last separator.
pub(crate) fn file_of(path: &str) -> &str {
    path.rfind(['\\', '/']).map_or(path, |at| &path[at + 1..])
}

/// An address and where it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Place<'a> {
    pub address: u64,
    /// `None` — the address is in no module the loader knows.
    pub module: Option<Module<'a>>,
    /// The start of the function the address is in, as the module's own table says; `None` — not known.
    pub function: Option<u64>,
}

/// The COM apartment of the crashed thread: whether a COM object it called was called from a thread COM knows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Apartment {
    /// COM was never loaded into this process.
    NotLoaded,
    /// The question could not be asked.
    Unknown,
    /// The thread never initialized COM.
    None,
    Sta,
    /// The multithreaded apartment; `implicit` — the thread initialized no apartment of its own and stands in the
    /// one another thread of the process made (`APTTYPEQUALIFIER_IMPLICIT_MTA`).
    Mta {
        implicit: bool,
    },
    Neutral,
    /// The main single-threaded apartment (the first STA of the process) — `APTTYPE_MAINSTA`.
    MainSta,
    Other(i32),
    /// The question was refused: the HRESULT.
    Failed(u32),
}

/// Whether the process is in a job, and that job's limits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Job {
    /// The system did not answer.
    Unknown,
    None,
    /// In one; its `LimitFlags` when they were read.
    In(Option<u32>),
}

/// What is known of one exception, as far as it was read without dying.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Head<'a> {
    /// The record's number in the process.
    pub number: u32,
    pub pid: u32,
    pub tid: u32,
    /// The name the thread gave itself at its first park; `None` — it parked never (yet).
    pub thread: Option<&'a str>,
    /// Milliseconds after the process started; `None` — the system did not say.
    pub at_ms: Option<u64>,
    /// The executable, its PE timestamp and the size of its image.
    pub image: Option<Module<'a>>,
    pub stamp: Option<u32>,
    pub size: Option<u32>,
    pub code: u32,
    pub place: Place<'a>,
    /// An access violation: what was done and to which address; what that memory is.
    pub access: Option<(Access, u64, Memory)>,
    /// The exception record's own parameters, raw (as wide as a pointer).
    pub parameters: &'a [usize],
    pub apartment: Apartment,
    pub job: Job,
}

/// One frame of the crashed thread.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Frame<'a> {
    pub place: Place<'a>,
}

/// How the walk ended and what it cost.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Foot<'a> {
    pub number: u32,
    pub frames: usize,
    /// Why the walk ended before the thread's first frame.
    pub cut: Option<&'a str>,
    /// The frames a name was found for.
    pub named: usize,
    pub ms: u64,
}

/// `0x` and `digits` lower-case hex digits of `v` — no allocation.
pub fn hex<W: fmt::Write>(w: &mut W, digits: usize, v: u64) -> fmt::Result {
    const NIBBLES: &[u8; 16] = b"0123456789abcdef";
    let mut out = [b'0'; 16];
    for (i, slot) in out.iter_mut().enumerate() {
        *slot = NIBBLES[((v >> (4 * (15 - i))) & 0xf) as usize];
    }
    w.write_str("0x")?;
    let from = 16 - digits.min(16);
    w.write_str(core::str::from_utf8(&out[from..]).unwrap_or(""))
}

fn prefix<W: fmt::Write>(w: &mut W, number: u32) -> fmt::Result {
    write!(w, "fault-record[{number}]: ")
}

/// An address, its module and the offset in it; the function's start when it is known.
fn frame_text<W: fmt::Write>(w: &mut W, p: &Place<'_>) -> fmt::Result {
    hex(w, 16, p.address)?;
    match p.module {
        Some(m) => {
            write!(w, " {}+", m.file())?;
            hex(w, 8, p.address.wrapping_sub(m.base))?;
            if let Some(f) = p.function {
                write!(w, " (fn +")?;
                hex(w, 8, f.wrapping_sub(m.base))?;
                write!(w, ")")?;
            }
            Ok(())
        }
        None => write!(w, " in no module"),
    }
}

fn place_text<W: fmt::Write>(w: &mut W, p: &Place<'_>) -> fmt::Result {
    hex(w, 16, p.address)?;
    match p.module {
        Some(m) => {
            write!(w, " = {}+", m.file())?;
            hex(w, 8, p.address.wrapping_sub(m.base))?;
            write!(w, " (base ")?;
            hex(w, 16, m.base)?;
            write!(w, "; the function starts at +")?;
            match p.function {
                Some(f) => hex(w, 8, f.wrapping_sub(m.base))?,
                None => write!(w, "?")?,
            }
            write!(w, ")")
        }
        None => write!(w, " in no module"),
    }
}

fn memory_text<W: fmt::Write>(w: &mut W, m: Memory) -> fmt::Result {
    match m {
        Memory::Committed(protect) => {
            write!(w, "committed (protection ")?;
            hex(w, 2, protect as u64)?;
            if let Some(name) = protect_name(protect) {
                write!(w, ", {name}")?;
            }
            write!(w, ")")
        }
        Memory::Reserved => write!(w, "reserved"),
        Memory::Free => write!(w, "free"),
        Memory::Unknown => write!(w, "not known"),
    }
}

fn job_text<W: fmt::Write>(w: &mut W, j: Job) -> fmt::Result {
    match j {
        Job::Unknown => write!(w, "the system did not answer (IsProcessInJob failed)"),
        Job::None => write!(w, "no"),
        Job::In(None) => write!(w, "yes; its limits were not read"),
        Job::In(Some(flags)) => {
            write!(w, "yes, limits ")?;
            hex(w, 8, flags as u64)?;
            let mut any = false;
            for (bit, name) in LIMITS {
                if flags & bit != 0 {
                    write!(w, "{}{name}", if any { ", " } else { " = " })?;
                    any = true;
                }
            }
            if !any {
                write!(w, ", none of them named here")?;
            }
            Ok(())
        }
    }
}

fn apartment_text<W: fmt::Write>(w: &mut W, a: Apartment) -> fmt::Result {
    match a {
        Apartment::NotLoaded => write!(w, "COM is not loaded into this process"),
        Apartment::Unknown => write!(w, "not known: combase's CoGetApartmentType was not found"),
        Apartment::None => write!(w, "none — the thread never initialized COM"),
        Apartment::Sta => write!(w, "a single-threaded apartment (STA)"),
        Apartment::Mta { implicit } => {
            if implicit {
                write!(
                    w,
                    "the MTA, implicit — the thread never initialized COM; it stands in the apartment another thread made"
                )
            } else {
                write!(w, "a multithreaded apartment (MTA)")
            }
        }
        Apartment::Neutral => write!(w, "a neutral apartment"),
        Apartment::MainSta => {
            write!(w, "the main single-threaded apartment (the first STA of the process)")
        }
        Apartment::Other(n) => write!(w, "of a kind this module does not name ({n})"),
        Apartment::Failed(hr) => {
            write!(w, "not known: CoGetApartmentType answered ")?;
            hex(w, 8, hr as u64)
        }
    }
}

/// The first lines of a record: who, of what, where, and the two answers of the system.
pub fn head<W: fmt::Write>(w: &mut W, h: &Head<'_>) -> fmt::Result {
    prefix(w, h.number)?;
    write!(w, "process {}, thread {}", h.pid, h.tid)?;
    if let Some(name) = h.thread {
        write!(w, " ({name:?})")?;
    }
    match h.at_ms {
        Some(ms) => write!(w, ", {ms} ms after its start")?,
        None => write!(w, ", an unknown time after its start")?,
    }
    write!(w, "; the executable ")?;
    match h.image {
        Some(m) => {
            write!(w, "{} (base ", m.path)?;
            hex(w, 16, m.base)?;
            write!(w, ", PE stamp ")?;
            match h.stamp {
                Some(stamp) => hex(w, 8, stamp as u64)?,
                None => write!(w, "not known")?,
            }
            write!(w, ", image ")?;
            match h.size {
                Some(size) => write!(w, "{size}")?,
                None => write!(w, "not known")?,
            }
            write!(w, " bytes)")?;
        }
        None => write!(w, "not known")?,
    }
    w.write_char('\n')?;

    prefix(w, h.number)?;
    hex(w, 8, h.code as u64)?;
    if let Some(name) = code_name(h.code) {
        write!(w, " ({name})")?;
    }
    write!(w, " at ")?;
    place_text(w, &h.place)?;
    if let Some((access, target, memory)) = h.access {
        write!(w, "; {} ", access.said())?;
        hex(w, 16, target)?;
        write!(w, ", and that memory is ")?;
        memory_text(w, memory)?;
    }
    if !h.parameters.is_empty() {
        write!(w, "; {} parameters:", h.parameters.len())?;
        for p in h.parameters.iter().take(4) {
            write!(w, " ")?;
            hex(w, 16, *p as u64)?;
        }
    }
    w.write_char('\n')?;

    prefix(w, h.number)?;
    write!(w, "the thread's COM apartment: ")?;
    apartment_text(w, h.apartment)?;
    w.write_char('\n')?;

    prefix(w, h.number)?;
    write!(w, "in a job: ")?;
    job_text(w, h.job)?;
    w.write_char('\n')
}

/// The line before the frames.
pub fn frames_begin<W: fmt::Write>(w: &mut W, number: u32) -> fmt::Result {
    prefix(w, number)?;
    w.write_str("the frames of the thread, from the faulting one:\n")
}

/// One frame.
pub fn frame<W: fmt::Write>(w: &mut W, number: u32, i: usize, f: &Frame<'_>) -> fmt::Result {
    prefix(w, number)?;
    write!(w, "  #{i} ")?;
    frame_text(w, &f.place)?;
    w.write_char('\n')
}

/// The walk ended at an address that is in no module.
pub fn nowhere<W: fmt::Write>(w: &mut W, number: u32, address: u64) -> fmt::Result {
    prefix(w, number)?;
    write!(w, "  the next address ")?;
    hex(w, 16, address)?;
    writeln!(w, " is in no module: the walk ends here")
}

/// The line before the names.
pub fn names_begin<W: fmt::Write>(w: &mut W, number: u32) -> fmt::Result {
    prefix(w, number)?;
    w.write_str("the names that were found:\n")
}

/// A frame's name: a DLL's export (`file!name`), or a Rust symbol as it is encoded — then its identifiers.
/// `offset` is the distance from the name's own address.
pub fn name<W: fmt::Write>(
    w: &mut W,
    number: u32,
    i: usize,
    text: &str,
    offset: u64,
) -> fmt::Result {
    prefix(w, number)?;
    write!(w, "  #{i} {text}")?;
    if offset != 0 {
        write!(w, "+")?;
        hex(w, 8, offset)?;
    }
    if text.starts_with("_ZN") || text.starts_with("_R") {
        identifiers(text, |ident, first| {
            let _ = w.write_str(if first { " = " } else { "::" });
            let _ = w.write_str(ident);
        });
    }
    w.write_char('\n')
}

/// One module with its full path.
pub fn module<W: fmt::Write>(w: &mut W, number: u32, m: &Module<'_>) -> fmt::Result {
    prefix(w, number)?;
    write!(w, "module at ")?;
    hex(w, 16, m.base)?;
    writeln!(w, ": {}", m.path)
}

/// The last line.
pub fn foot<W: fmt::Write>(w: &mut W, f: &Foot<'_>) -> fmt::Result {
    prefix(w, f.number)?;
    write!(w, "end: {} frames", f.frames)?;
    if let Some(cut) = f.cut {
        write!(w, " (cut: {cut})")?;
    }
    writeln!(w, "; {} named; {} ms", f.named, f.ms)
}

/// A note of the catcher itself (why a part of the record is short).
pub fn note<W: fmt::Write>(w: &mut W, number: u32, text: &str) -> fmt::Result {
    prefix(w, number)?;
    writeln!(w, "{text}")
}

/// The identifiers of a Rust symbol's name, in their order — the `<length><identifier>` pieces that the legacy
/// and the v0 encodings share — each handed to `each` (the first one flagged). Not a demangling: what stands
/// between the identifiers (types, markers) is left out, and a number inside a hash can be read as a length, so a
/// stray word is possible. The legacy encoding's hash and names of one character are left out.
pub fn identifiers(symbol: &str, mut each: impl FnMut(&str, bool)) -> usize {
    let b = symbol.as_bytes();
    // v0 puts one more `_` in front of an identifier that starts with one, and keeps its hashes apart
    let v0 = symbol.starts_with("_R");
    let mut i = 0;
    let mut n = 0;
    // where the identifier read last ends: a length follows an identifier, a marker or `_` — never a word's middle
    let mut after_ident = 0usize;
    while i < b.len() {
        if v0 {
            // what carries no name: a disambiguator — `s`, base 62 and `_`, after a marker or an identifier's
            // length — and a back-reference or a number of the grammar (`B`, `S`, `T`, digits and `_`)
            let before = i.checked_sub(1).map(|at| b[at]);
            let after_marker = before.is_some_and(|c| c.is_ascii_uppercase());
            let hash = b[i] == b's' && ((i > 0 && i == after_ident) || after_marker);
            let number = matches!(b[i], b'B' | b'S' | b'T')
                && b.get(i + 1).is_some_and(|c| c.is_ascii_digit());
            if hash || number {
                let end = b[i + 1..].iter().position(|&c| c == b'_');
                i = end.map_or(b.len(), |at| i + 1 + at + 1);
                continue;
            }
        }
        let before = i.checked_sub(1).map(|at| b[at]);
        let at_length = b[i].is_ascii_digit()
            && (i == after_ident || before.is_none_or(|c| c == b'_' || c.is_ascii_uppercase()));
        if !at_length {
            i += 1;
            continue;
        }
        let mut len = 0usize;
        while i < b.len() && b[i].is_ascii_digit() && len < 4096 {
            len = len * 10 + (b[i] - b'0') as usize;
            i += 1;
        }
        let from =
            if v0 && b.get(i) == Some(&b'_') && b.get(i + 1) == Some(&b'_') { i + 1 } else { i };
        if len == 0 || from + len > b.len() {
            continue;
        }
        let ident = &b[from..from + len];
        let after = b.get(from + len).copied();
        // in the legacy encoding an identifier ends where the next piece begins: a digit, an upper-case marker,
        // `_`, or the end — a lower-case letter right after would be its own next character (in v0 a type
        // follows an identifier, lower-case letters among them)
        let ends =
            v0 || after.is_none_or(|c| c.is_ascii_digit() || c.is_ascii_uppercase() || c == b'_');
        let plain = ident.iter().all(|c| c.is_ascii_alphanumeric() || *c == b'_');
        // a legacy hash: `h` and 16 hex digits
        let hash =
            len == 17 && ident[0] == b'h' && ident[1..].iter().all(|c| c.is_ascii_hexdigit());
        // a piece of a hash that was read as a length (base 62, mixed case): the code's names never start
        // lower-case and turn upper-case inside
        let mixed =
            ident[0].is_ascii_lowercase() && ident[1..].iter().any(|c| c.is_ascii_uppercase());
        if plain && ends && !hash && !mixed && len >= 2 {
            each(core::str::from_utf8(ident).unwrap_or(""), n == 0);
            n += 1;
            after_ident = from + len;
        }
        // a piece read wrong is not stepped over: the next length may stand right behind its digits
    }
    n
}

/// How many of the first `n` bytes of `text` are whole UTF-8 characters.
#[cfg(any(test, all(windows, target_pointer_width = "64")))]
pub(crate) fn cut_at_char(text: &[u8], n: usize) -> usize {
    let mut n = n.min(text.len());
    while n > 0 && text[n..].first().is_some_and(|c| c & 0xC0 == 0x80) {
        n -= 1;
    }
    n
}

#[cfg(all(windows, target_pointer_width = "64"))]
mod win {
    //! The catcher: the dispatcher's call, the walk, the names. x64 Windows alone (the layouts are its).

    use super::*;
    use core::ffi::c_void;
    use core::fmt::Write as _;
    #[cfg(test)]
    use std::cell::RefCell;
    use std::cell::UnsafeCell;
    use std::ptr::{self, null, null_mut};
    #[cfg(test)]
    use std::rc::Rc;
    use std::sync::atomic::{AtomicU8, AtomicU32, AtomicU64, AtomicUsize, Ordering};

    type Handle = *mut c_void;

    // ---------- what Windows hands ----------

    /// `EXCEPTION_RECORD` (x64).
    #[repr(C)]
    pub(super) struct ExceptionRecord {
        pub code: u32,
        pub flags: u32,
        pub next: *mut ExceptionRecord,
        pub address: *mut c_void,
        pub parameters: u32,
        pub _pad: u32,
        pub information: [usize; 15],
    }

    /// `EXCEPTION_POINTERS` (x64).
    #[repr(C)]
    pub(super) struct ExceptionPointers {
        pub record: *mut ExceptionRecord,
        pub context: *mut Context,
    }

    /// `CONTEXT` (x64): 1232 bytes; the fields up to `rip`, then the rest as bytes.
    #[repr(C, align(16))]
    pub(super) struct Context {
        pub p1home: u64,
        pub p2home: u64,
        pub p3home: u64,
        pub p4home: u64,
        pub p5home: u64,
        pub p6home: u64,
        pub flags: u32,
        pub mxcsr: u32,
        pub segcs: u16,
        pub segds: u16,
        pub seges: u16,
        pub segfs: u16,
        pub seggs: u16,
        pub segss: u16,
        pub eflags: u32,
        pub dr0: u64,
        pub dr1: u64,
        pub dr2: u64,
        pub dr3: u64,
        pub dr6: u64,
        pub dr7: u64,
        pub rax: u64,
        pub rcx: u64,
        pub rdx: u64,
        pub rbx: u64,
        pub rsp: u64,
        pub rbp: u64,
        pub rsi: u64,
        pub rdi: u64,
        pub r8: u64,
        pub r9: u64,
        pub r10: u64,
        pub r11: u64,
        pub r12: u64,
        pub r13: u64,
        pub r14: u64,
        pub r15: u64,
        pub rip: u64,
        pub rest: [u8; 1232 - 0x100],
    }

    /// `RUNTIME_FUNCTION` (x64): a function's range in its module and its unwind data.
    #[repr(C)]
    pub(super) struct RuntimeFunction {
        pub begin: u32,
        pub end: u32,
        pub unwind: u32,
    }

    /// `MEMORY_BASIC_INFORMATION` (x64): 48 bytes.
    #[repr(C)]
    pub(super) struct MemoryBasicInformation {
        pub base: *mut c_void,
        pub allocation_base: *mut c_void,
        pub allocation_protect: u32,
        pub partition_id: u16,
        pub _pad0: u16,
        pub region_size: usize,
        pub state: u32,
        pub protect: u32,
        pub kind: u32,
        pub _pad1: u32,
    }

    /// `FILETIME`: 100 ns since 1601, low word first.
    #[repr(C)]
    struct FileTime {
        low: u32,
        high: u32,
    }

    impl FileTime {
        const ZERO: FileTime = FileTime { low: 0, high: 0 };

        fn ticks(self) -> u64 {
            u64::from(self.high) << 32 | u64::from(self.low)
        }
    }

    /// `JOBOBJECT_EXTENDED_LIMIT_INFORMATION` (x64): 144 bytes; the limits at 16.
    #[repr(C)]
    pub(super) struct ExtendedLimitInformation {
        pub per_process_time: i64,
        pub per_job_time: i64,
        pub limit_flags: u32,
        pub _pad0: u32,
        pub minimum_working_set: usize,
        pub maximum_working_set: usize,
        pub active_processes: u32,
        pub _pad1: u32,
        pub affinity: usize,
        pub priority_class: u32,
        pub scheduling_class: u32,
        pub io: [u64; 6],
        pub process_memory: usize,
        pub job_memory: usize,
        pub peak_process_memory: usize,
        pub peak_job_memory: usize,
    }

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn AddVectoredExceptionHandler(
            first: u32,
            handler: unsafe extern "system" fn(*mut ExceptionPointers) -> i32,
        ) -> *mut c_void;
        fn GetCurrentProcess() -> Handle;
        fn GetCurrentProcessId() -> u32;
        fn GetCurrentThreadId() -> u32;
        fn GetStdHandle(which: u32) -> Handle;
        fn WriteFile(
            file: Handle,
            bytes: *const u8,
            len: u32,
            written: *mut u32,
            overlapped: *mut c_void,
        ) -> i32;
        fn GetModuleHandleExW(flags: u32, name: *const u16, module: *mut Handle) -> i32;
        fn GetModuleHandleW(name: *const u16) -> Handle;
        fn GetModuleFileNameW(module: Handle, name: *mut u16, size: u32) -> u32;
        fn GetProcAddress(module: Handle, name: *const u8) -> *mut c_void;
        fn VirtualQuery(
            address: *const c_void,
            info: *mut MemoryBasicInformation,
            len: usize,
        ) -> usize;
        fn IsProcessInJob(process: Handle, job: Handle, result: *mut i32) -> i32;
        fn QueryInformationJobObject(
            job: Handle,
            which: i32,
            info: *mut c_void,
            len: u32,
            returned: *mut u32,
        ) -> i32;
        fn GetTickCount64() -> u64;
        fn GetSystemTimeAsFileTime(now: *mut FileTime);
        fn GetProcessTimes(
            process: Handle,
            created: *mut FileTime,
            exited: *mut FileTime,
            kernel: *mut FileTime,
            user: *mut FileTime,
        ) -> i32;
        fn TerminateProcess(process: Handle, code: u32) -> i32;
        fn CreateFileW(
            name: *const u16,
            access: u32,
            share: u32,
            security: *const c_void,
            disposition: u32,
            flags: u32,
            template: Handle,
        ) -> Handle;
        fn ReadFile(
            file: Handle,
            bytes: *mut u8,
            len: u32,
            read: *mut u32,
            overlapped: *mut c_void,
        ) -> i32;
        fn SetFilePointerEx(file: Handle, distance: i64, position: *mut i64, method: u32) -> i32;
        fn CloseHandle(handle: Handle) -> i32;
    }

    #[link(name = "ntdll")]
    unsafe extern "system" {
        #[cfg(test)]
        fn RtlCaptureContext(context: *mut Context);
        fn RtlLookupFunctionEntry(
            pc: u64,
            base: *mut u64,
            history: *mut c_void,
        ) -> *const RuntimeFunction;
        fn RtlVirtualUnwind(
            handler_type: u32,
            image_base: u64,
            control_pc: u64,
            function: *const RuntimeFunction,
            context: *mut Context,
            handler_data: *mut *mut c_void,
            establisher_frame: *mut u64,
            context_pointers: *mut c_void,
        ) -> *mut c_void;
    }

    // ---------- the variable, the installation, the thread names ----------

    const NEW: u8 = 0;
    const OFF: u8 = 1;
    const INSTALLING: u8 = 2;
    const ON: u8 = 3;

    static STATE: AtomicU8 = AtomicU8::new(NEW);

    /// One record at a time: 0 — none stands, 1 — one stands.
    static BUSY: AtomicU32 = AtomicU32::new(0);
    static SEEN: AtomicU32 = AtomicU32::new(0);
    /// C++ exceptions caught and not recorded (the budget is for hardware exceptions).
    static CPP_SEEN: AtomicU32 = AtomicU32::new(0);
    /// When the watchdog ends the process if the handler still stands (`GetTickCount64`); 0 — none stands.
    static DEADLINE: AtomicU64 = AtomicU64::new(0);

    /// Names the records' file (native-report-windows): the editor's and the supervisor's starts call
    /// it. Called before `ensure()`, so the buffer is whole before the handler could ever run — no
    /// `Once`, no lock taken in the handler: written once before the handler exists, read-only after.
    pub(super) fn set_raw_path(path: &std::path::Path) {
        let mut wide: [u16; 260] = [0; 260];
        let text = path.to_string_lossy();
        let mut i = 0;
        for c in text.encode_utf16() {
            if i + 1 >= wide.len() {
                break;
            }
            wide[i] = c;
            i += 1;
        }
        // SAFETY: the one write of the path, before `ensure()` could stand the catcher — no reader exists yet
        unsafe { *RAW_PATH.0.get() = wide };
    }

    /// Reads the variable once per process and installs the catcher: in the product it stands ALWAYS
    /// (native-report-windows — a person's launch has no stderr anywhere), and `KT_FAULT_RECORD=0` is
    /// the only OFF (a run that must not record). One atomic load on every call after the first.
    pub(super) fn ensure() {
        if STATE.load(Ordering::Acquire) != NEW {
            return;
        }
        if STATE.compare_exchange(NEW, INSTALLING, Ordering::AcqRel, Ordering::Acquire).is_err() {
            // another thread installs it: its answer is this process's
            for _ in 0..1_000 {
                if STATE.load(Ordering::Acquire) != INSTALLING {
                    return;
                }
                std::thread::yield_now();
            }
            return;
        }
        let off = std::env::var_os(super::VARIABLE).is_some_and(|v| v == "0");
        let on = !off && install();
        STATE.store(if on { ON } else { OFF }, Ordering::Release);
    }

    fn install() -> bool {
        // SAFETY: the call puts `handler` first in the dispatcher's list and does nothing else
        let added = !unsafe { AddVectoredExceptionHandler(1, handler) }.is_null();
        if added {
            // a spawn that fails leaves the handler without its watchdog: its record stands all the same
            let _ = std::thread::Builder::new().name("fault-watchdog".into()).spawn(watchdog);
        }
        added
    }

    /// Whether the handler was added in this process.
    pub(super) fn installed() -> bool {
        STATE.load(Ordering::Acquire) == ON
    }

    const THREADS: usize = 96;
    const THREAD_NAME: usize = 48;

    /// A thread's name: written once (the first actor it parks with), read without a lock.
    struct ThreadName {
        tid: AtomicU32,
        /// The name's bytes plus one; 0 — not written yet.
        len: AtomicU32,
        bytes: UnsafeCell<[u8; THREAD_NAME]>,
    }

    unsafe impl Sync for ThreadName {}

    static THREAD_NAMES: [ThreadName; THREADS] = [const { ThreadName::new() }; THREADS];

    impl ThreadName {
        const fn new() -> ThreadName {
            ThreadName {
                tid: AtomicU32::new(0),
                len: AtomicU32::new(0),
                bytes: UnsafeCell::new([0; THREAD_NAME]),
            }
        }
    }

    /// A thread gives itself `name`, once: at its start (`Actor::name_here`) or at its first park with an actor
    /// (`rest`). Nothing when the catcher is off.
    pub(super) fn name_thread(name: &str) {
        if STATE.load(Ordering::Relaxed) != ON {
            return;
        }
        // SAFETY: this thread's own id
        let tid = unsafe { GetCurrentThreadId() };
        if THREAD_NAMES.iter().any(|slot| slot.tid.load(Ordering::Acquire) == tid) {
            return;
        }
        let bytes = name.as_bytes();
        let n = bytes.len().min(THREAD_NAME);
        for slot in &THREAD_NAMES {
            if slot.tid.load(Ordering::Relaxed) != 0 {
                continue;
            }
            if slot.tid.compare_exchange(0, tid, Ordering::AcqRel, Ordering::Relaxed).is_err() {
                continue;
            }
            // SAFETY: the slot was claimed by this thread alone; a reader looks at the bytes only once `len` stands
            unsafe { ptr::copy_nonoverlapping(bytes.as_ptr(), slot.bytes.get().cast(), n) };
            slot.len.store(n as u32 + 1, Ordering::Release);
            return;
        }
    }

    /// The name the thread gave itself; a thread that named itself never (yet) has none.
    fn thread_name(tid: u32) -> Option<&'static str> {
        let slot = THREAD_NAMES.iter().find(|slot| slot.tid.load(Ordering::Acquire) == tid)?;
        let len = slot.len.load(Ordering::Acquire) as usize;
        if len == 0 {
            return Some("(its name is not written yet)");
        }
        // SAFETY: written once, before `len` was published; read only
        let bytes = unsafe { core::slice::from_raw_parts(slot.bytes.get().cast(), len - 1) };
        Some(core::str::from_utf8(bytes).unwrap_or("(its name is not text)"))
    }

    // ---------- the handler ----------

    /// `EXCEPTION_CONTINUE_SEARCH`: the death goes on as it would have.
    const CONTINUE_SEARCH: i32 = 0;
    /// The handler's own bound: what is not read by then is named as cut.
    const BUDGET_MS: u64 = 8_000;
    /// The watchdog ends the process when the handler stands this long.
    const WATCHDOG_MS: u64 = 20_000;
    /// `GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS`: the name is the address itself.
    const FROM_ADDRESS: u32 = 0x4;
    /// `GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT`.
    const UNCHANGED_REFCOUNT: u32 = 0x2;
    /// `UNW_FLAG_NHANDLER`: unwind, call no handler.
    const UNW_FLAG_NHANDLER: u32 = 1;
    const INVALID_HANDLE_VALUE: Handle = usize::MAX as Handle;

    unsafe extern "system" fn handler(ep: *mut ExceptionPointers) -> i32 {
        // SAFETY: the dispatcher hands the record and the context of the exception it is dispatching; a null
        // pointer or a null record is refused before anything is read. The body counts its own dispatch
        // (`n == 0`): a number read here would stand still — every record but the first would repeat it.
        // The body is given what the sink is BUILT FROM: `sink_of` is asked only at the write sites —
        // an exception the policy does not record touches nothing of the store.
        unsafe { handler_body(ep, 0, &mut sink_of) }
    }

    /// Zeroes the policy's counters for a test: libtest runs one binary's tests in ONE process, and the
    /// numbers must not depend on the order (t4683, t4684, t4685). nextest runs a process per test and
    /// starts at zero anyway; a local `cargo test` runs libtest's tests IN PARALLEL in one process —
    /// there the three can race on the counters, so run them serially (`-- --test-threads=1`) or one by
    /// one. (The word of d1b640d4's message, the diff of which never carried it.)
    #[cfg(test)]
    fn reset_for_tests() {
        SEEN.store(0, Ordering::SeqCst);
        CPP_SEEN.store(0, Ordering::SeqCst);
        BUSY.store(0, Ordering::SeqCst);
    }

    /// The test's door to the handler's own counting path (t4683, t4684, t4685): `n == 0` as the real
    /// handler passes — the same numbers the dispatcher's dispatch would carry. The body is given what
    /// the sink is BUILT FROM, as in the process: fresh `Collect`s over the ONE buffer the test holds.
    #[cfg(test)]
    unsafe fn handler_for_test(ep: *const ExceptionPointers, sink: &mut Collect) -> i32 {
        let buffer = sink.0.clone();
        // SAFETY: the record and the context are of a live exception, as the dispatcher's own
        unsafe { handler_body(ep, 0, &mut || Collect(buffer.clone())) }
    }

    /// The handler's policy (the real dispatch and the tests): the C++ exceptions' budget line, the
    /// records to the sink, the giving-up line past the budget. `n == 0` — the body counts its own
    /// dispatch; a number given stands (a test that drives a named dispatch). The body receives what
    /// the sink is BUILT FROM (`F: Fn() -> S`) and asks it only at the write sites — after the code's
    /// filter and `BUSY`: an exception the policy does not record builds no sink and touches nothing
    /// of the store (native-report-windows).
    unsafe fn handler_body<S: Sink, F: Fn() -> S>(
        ep: *const ExceptionPointers,
        n: u32,
        build: &mut F,
    ) -> i32 {
        // SAFETY: the record and the context are of a live exception, as the dispatcher's own
        unsafe {
            let Some(rec) = (*ep).record.as_ref() else {
                return CONTINUE_SEARCH;
            };
            if !is_recorded(rec.code) {
                return CONTINUE_SEARCH;
            }
            // another thread dying at once, or a fault of the handler itself: the first record stands, nothing waits
            if BUSY.swap(1, Ordering::SeqCst) != 0 {
                return CONTINUE_SEARCH;
            }
            DEADLINE.store(GetTickCount64().saturating_add(WATCHDOG_MS), Ordering::SeqCst);
            // the budget is for hardware exceptions (native-report-windows): the debug layer's C++
            // probes (0xE06D7363) raised eight of them in 0.46 s on the owner's stand and left the real
            // crash without a record — they are counted in one line and spend nothing
            if rec.code == CPP_EXCEPTION {
                let seen = CPP_SEEN.fetch_add(1, Ordering::SeqCst) + 1;
                if seen == 1 {
                    // the counter line is written — the sink is built HERE, after the filters
                    build().line(b"fault-record: C++ exceptions are caught and are not recorded\n");
                }
                DEADLINE.store(0, Ordering::SeqCst);
                BUSY.store(0, Ordering::SeqCst);
                return CONTINUE_SEARCH;
            }
            let n = if n == 0 { SEEN.fetch_add(1, Ordering::SeqCst) + 1 } else { n };
            if n <= MAX_RECORDS {
                // the record's lines — the sink is built HERE, after the filters, once for the record
                let mut sink = build();
                record(ep, n, &mut sink);
            } else if n == MAX_RECORDS + 1 {
                // the giving-up line — the sink is built HERE, after the filters
                build().line(b"fault-record: more exceptions followed; they are not recorded\n");
            }
            DEADLINE.store(0, Ordering::SeqCst);
            BUSY.store(0, Ordering::SeqCst);
            CONTINUE_SEARCH
        }
    }

    fn watchdog() {
        loop {
            std::thread::sleep(core::time::Duration::from_millis(250));
            // SAFETY: a clock
            let now = unsafe { GetTickCount64() };
            let until = DEADLINE.load(Ordering::SeqCst);
            if until == 0 || now <= until {
                continue;
            }
            // the handler stands — a lock of the system that the crashed thread still holds, or a fault of its
            // own; the process is dying anyway, and a test must still end
            write_stderr(b"fault-record: the catcher itself stands; the process is ended here\n");
            // SAFETY: ends this process and nothing else
            unsafe { TerminateProcess(GetCurrentProcess(), 0xE000_0860) };
            return;
        }
    }

    /// Where the record's lines go.
    trait Sink {
        fn line(&mut self, bytes: &[u8]);
    }

    /// The test's: everything the record wrote. The buffer sits behind a shared cell, so the test's
    /// door can hand the body what the sink is BUILT FROM — fresh `Collect`s over the one buffer —
    /// exactly as the process hands it `sink_of` (native-report-windows).
    #[cfg(test)]
    pub(super) struct Collect(Rc<RefCell<Vec<u8>>>);

    #[cfg(test)]
    impl Collect {
        pub(super) fn new() -> Collect {
            Collect(Rc::new(RefCell::new(Vec::new())))
        }

        /// A copy of the bytes written so far.
        pub(super) fn bytes(&self) -> Vec<u8> {
            self.0.borrow().clone()
        }
    }

    #[cfg(test)]
    impl Sink for Collect {
        fn line(&mut self, bytes: &[u8]) {
            self.0.borrow_mut().extend_from_slice(bytes);
        }
    }

    /// The sink of a dispatch, built after the policy decided a line will be written: the records' file
    /// where `set_raw_path` named one, stderr where not. Sized, no allocation — the handler's rule
    /// (native-report-windows: an exception raised with the heap's lock held must not hang on `Box`).
    enum SinkOf {
        File(Handle),
        Stderr,
    }

    impl Sink for SinkOf {
        fn line(&mut self, bytes: &[u8]) {
            match self {
                SinkOf::File(h) => {
                    write_file(*h, bytes);
                    write_stderr(bytes);
                }
                SinkOf::Stderr => write_stderr(bytes),
            }
        }
    }

    /// The file's handle, `0` — not opened yet. Written once — at the first line a dispatch writes
    /// (`sink_of`'s `compare_exchange` elects the one opener, the loser's handle is closed); read
    /// without a lock: an `AtomicUsize` (the handler takes no lock of ours, native-report-windows).
    static RAW_FILE: AtomicUsize = AtomicUsize::new(0);

    /// The records' file, as wide chars with a NUL — written once by `set_raw_path` before any work
    /// (`set_raw_path` goes before `ensure()`, so the buffer is whole before the handler could ever
    /// run) and read-only after. No `Mutex`: the handler takes no lock of ours (native-report-windows).
    ///
    /// SAFETY: the one write is `set_raw_path`'s, before `ensure()` could stand the catcher — no thread
    /// can be in the handler while it runs; every thread that could fault was spawned after it, and a
    /// spawn carries the parent's writes over. The array is plain words: no pointer, no drop.
    struct RawPath(UnsafeCell<[u16; 260]>);

    unsafe impl Sync for RawPath {}

    static RAW_PATH: RawPath = RawPath(UnsafeCell::new([0; 260]));

    /// The sink of a dispatch, asked by the policy only after the code's filter and `BUSY` — where a
    /// line will be written; never for an exception it does not record. The value itself is handed
    /// out — no `Box`: the handler allocates nothing. The first ask with a path named opens the file,
    /// once per process (`RAW_FILE`).
    fn sink_of() -> SinkOf {
        let key = RAW_FILE.load(Ordering::Acquire);
        if key != 0 {
            return SinkOf::File(key as Handle);
        }
        // SAFETY: a bare read of the path, written before the catcher stood (see `RAW_PATH`)
        let wide = unsafe { *RAW_PATH.0.get() };
        if wide[0] == 0 {
            // no file was named (the CI's test jobs): the records keep going to stderr
            return SinkOf::Stderr;
        }
        // SAFETY: the wide path is NUL-ended; the file is created or appended, no sharing but
        // the supervisor's read, written without a mapping
        let file = unsafe {
            CreateFileW(
                wide.as_ptr(),
                FILE_APPEND_DATA,
                0x1, // FILE_SHARE_READ: the supervisor reads while the process lives
                null_mut(),
                OPEN_ALWAYS,
                0x80, // FILE_ATTRIBUTE_NORMAL
                null_mut(),
            )
        };
        if file.is_null() || file == INVALID_HANDLE_VALUE {
            return SinkOf::Stderr;
        }
        match RAW_FILE.compare_exchange(0, file as usize, Ordering::Release, Ordering::Acquire) {
            // ours is the handle the process keeps
            Ok(_) => SinkOf::File(file),
            // another dispatch opened it first: its handle is the one from now on — ours is closed
            Err(winner) => {
                // SAFETY: a handle we opened ourselves and nobody else could have taken
                unsafe { CloseHandle(file) };
                SinkOf::File(winner as Handle)
            }
        }
    }

    /// Append the bytes to the records' file.
    fn write_file(file: Handle, bytes: &[u8]) {
        if file.is_null() || file == INVALID_HANDLE_VALUE {
            return;
        }
        // to the end, whatever the supervisor's read left the pointer at
        let mut at: i64 = 0;
        // SAFETY: moves the file's pointer to the end before the write
        unsafe {
            SetFilePointerEx(file, 0, &mut at, FILE_END);
        }
        let mut at = 0usize;
        while at < bytes.len() {
            let mut written = 0u32;
            let rest = (bytes.len() - at).min(u32::MAX as usize) as u32;
            // SAFETY: writes to the opened file
            let ok =
                unsafe { WriteFile(file, bytes[at..].as_ptr(), rest, &mut written, null_mut()) };
            if ok == 0 || written == 0 {
                return;
            }
            at += written as usize;
        }
    }

    fn write_stderr(bytes: &[u8]) {
        // SAFETY: writes to the standard error handle; a handle that is not there writes nothing
        unsafe {
            const STD_ERROR_HANDLE: u32 = -12i32 as u32;
            let file = GetStdHandle(STD_ERROR_HANDLE);
            if file.is_null() || file == INVALID_HANDLE_VALUE {
                return;
            }
            let mut at = 0usize;
            while at < bytes.len() {
                let mut written = 0u32;
                let rest = (bytes.len() - at).min(u32::MAX as usize) as u32;
                let ok = WriteFile(file, bytes[at..].as_ptr(), rest, &mut written, null_mut());
                if ok == 0 || written == 0 {
                    return;
                }
                at += written as usize;
            }
        }
    }

    /// The record's writer: a line is held until its newline and then handed to the sink whole, so a fault inside
    /// the handler leaves every line before it written. A line longer than the buffer is cut at a character's
    /// edge: never is a write refused, never does a formatter panic.
    struct Lines<'a, S: Sink + ?Sized> {
        buf: &'a mut [u8],
        len: usize,
        sink: &'a mut S,
    }

    impl<S: Sink + ?Sized> fmt::Write for Lines<'_, S> {
        fn write_str(&mut self, s: &str) -> fmt::Result {
            let mut rest = s;
            while let Some(at) = rest.find('\n') {
                self.push(&rest[..at]);
                self.push("\n");
                rest = &rest[at + 1..];
                self.sink.line(&self.buf[..self.len]);
                self.len = 0;
            }
            self.push(rest);
            Ok(())
        }
    }

    impl<S: Sink + ?Sized> Lines<'_, S> {
        fn push(&mut self, s: &str) {
            let n = cut_at_char(s.as_bytes(), self.buf.len() - self.len);
            self.buf[self.len..self.len + n].copy_from_slice(&s.as_bytes()[..n]);
            self.len += n;
        }
    }

    // ---------- one record ----------

    const LINE_CAP: usize = 4096;
    /// A path as the system gives it.
    const WIDE_CAP: usize = 1040;
    /// The modules' paths as UTF-8, appended.
    const ARENA_CAP: usize = 32 * 1024;
    const MODULE_CAP: usize = 32;
    /// A function's name, as it was read.
    const NAME_CAP: usize = 1024;
    /// A piece of a symbol table: whole records, the largest under 64 KiB.
    const FILE_CHUNK: usize = 3640 * 18;
    const UNREAD: &str = "(the path was not read)";
    const UNREAD_FILE: &str = "the executable's file is not read: its functions are not named";

    /// Everything a record writes into. One record at a time (`BUSY`): the buffers are its while it stands.
    struct Scratch {
        line: UnsafeCell<[u8; LINE_CAP]>,
        wide: UnsafeCell<[u16; WIDE_CAP]>,
        arena: UnsafeCell<[u8; ARENA_CAP]>,
        arena_used: UnsafeCell<usize>,
        modules: UnsafeCell<[ModuleSlot; MODULE_CAP]>,
        modules_used: UnsafeCell<usize>,
        symbol_names: UnsafeCell<[[u8; NAME_CAP]; MAX_FRAMES]>,
        file: UnsafeCell<[u8; FILE_CHUNK]>,
    }

    unsafe impl Sync for Scratch {}

    #[derive(Clone, Copy)]
    struct ModuleSlot {
        base: u64,
        at: u32,
        len: u32,
    }

    impl ModuleSlot {
        const fn new() -> ModuleSlot {
            ModuleSlot { base: 0, at: 0, len: 0 }
        }
    }

    impl Scratch {
        const fn new() -> Scratch {
            Scratch {
                line: UnsafeCell::new([0; LINE_CAP]),
                wide: UnsafeCell::new([0; WIDE_CAP]),
                arena: UnsafeCell::new([0; ARENA_CAP]),
                arena_used: UnsafeCell::new(0),
                modules: UnsafeCell::new([ModuleSlot::new(); MODULE_CAP]),
                modules_used: UnsafeCell::new(0),
                symbol_names: UnsafeCell::new([[0; NAME_CAP]; MAX_FRAMES]),
                file: UnsafeCell::new([0; FILE_CHUNK]),
            }
        }
    }

    static SCRATCH: Scratch = Scratch::new();

    /// A frame's address and the module it is in, for the names.
    #[derive(Clone, Copy)]
    struct FrameSlot {
        address: u64,
        base: Option<u64>,
    }

    impl FrameSlot {
        const NONE: FrameSlot = FrameSlot { address: 0, base: None };
    }

    /// The executable as the record names it.
    struct Image {
        module: Module<'static>,
        handle: Handle,
        stamp: Option<u32>,
        size: Option<u32>,
    }

    /// The record of the exception `ep` describes, line by line into `sink`: who, what, where, the frames of the
    /// crashed thread, the names, the modules.
    ///
    /// # Safety
    /// `ep` must point at an exception record and a context of a live thread of this process; one record at a
    /// time — the static buffers are the record's while it is written.
    unsafe fn record(ep: *const ExceptionPointers, n: u32, sink: &mut dyn Sink) {
        let s = &SCRATCH;
        // SAFETY: the caller's `ep` names an exception of a live thread; every read below is of what this process
        // maps, of what the loader knows, or of the executable's own file
        unsafe {
            *s.arena_used.get() = 0;
            *s.modules_used.get() = 0;
            let started = GetTickCount64();
            let rec = &*(*ep).record;
            let context = (*ep).context;
            let exe = image(s);
            let pid = GetCurrentProcessId();
            let tid = GetCurrentThreadId();
            let head = Head {
                number: n,
                pid,
                tid,
                thread: thread_name(tid),
                at_ms: ms_after_start(),
                image: exe.as_ref().map(|e| e.module),
                stamp: exe.as_ref().and_then(|e| e.stamp),
                size: exe.as_ref().and_then(|e| e.size),
                code: rec.code,
                place: place(rec.address as usize as u64, s),
                access: access_of(rec),
                parameters: &rec.information
                    [..(rec.parameters as usize).min(rec.information.len())],
                apartment: apartment(),
                job: job(),
            };
            let mut w = Lines { buf: &mut *s.line.get(), len: 0, sink };
            let _ = super::head(&mut w, &head);
            let _ = super::frames_begin(&mut w, n);

            // the walk: from the faulting instruction, every function's return address as its unwind data says
            let mut ctx: Context = ptr::read(context);
            let mut pc = ctx.rip;
            let mut frames = [FrameSlot::NONE; MAX_FRAMES];
            let mut count = 0usize;
            let mut cut: Option<&'static str> = None;
            loop {
                let p = place(pc, s);
                let _ = super::frame(&mut w, n, count, &Frame { place: p });
                frames[count] = FrameSlot { address: pc, base: p.module.map(|m| m.base) };
                count += 1;
                if count == MAX_FRAMES {
                    cut = Some("64 frames are the record's limit");
                    break;
                }
                let mut base = 0u64;
                let entry = RtlLookupFunctionEntry(pc, &mut base, null_mut());
                if entry.is_null() {
                    // a leaf the module keeps no table for: its return address lies on top of the stack
                    if !readable(ctx.rsp as *const c_void, 8) {
                        cut = Some("the stack cannot be read further");
                        break;
                    }
                    let ret = ptr::read_unaligned(ctx.rsp as *const u64);
                    ctx.rsp = ctx.rsp.wrapping_add(8);
                    if ret == 0 {
                        break;
                    }
                    pc = ret;
                } else {
                    let mut handler_data: *mut c_void = null_mut();
                    let mut establisher = 0u64;
                    RtlVirtualUnwind(
                        UNW_FLAG_NHANDLER,
                        base,
                        pc,
                        entry,
                        &mut ctx,
                        &mut handler_data,
                        &mut establisher,
                        null_mut(),
                    );
                    pc = ctx.rip;
                    if pc == 0 {
                        break;
                    }
                }
                if !in_module(pc) {
                    let _ = super::nowhere(&mut w, n, pc);
                    cut = Some("a return address in no module");
                    break;
                }
            }

            // the names: a DLL's exports at once; the executable's own file in one pass for all its frames
            let _ = super::names_begin(&mut w, n);
            let exe_base = exe.as_ref().map(|e| e.module.base);
            let mut targets: [SymbolTarget; MAX_FRAMES] = [SymbolTarget::NONE; MAX_FRAMES];
            let mut in_file = 0usize;
            let mut named = 0usize;
            for i in 0..count {
                let Some(base) = frames[i].base else { continue };
                let rva = frames[i].address.wrapping_sub(base);
                if Some(base) == exe_base {
                    targets[in_file] = SymbolTarget { frame: i, rva, ..SymbolTarget::NONE };
                    in_file += 1;
                    continue;
                }
                let names = &mut *s.symbol_names.get();
                let mut text = Bytes { buf: &mut names[i], len: 0 };
                if let Some(offset) = export(base, rva, &mut text, s) {
                    let _ = super::name(&mut w, n, i, text.text(), offset);
                    named += 1;
                }
            }
            if let Some(exe) = exe.as_ref().filter(|_| in_file > 0) {
                let wide = &mut *s.wide.get();
                GetModuleFileNameW(exe.handle, wide.as_mut_ptr(), wide.len() as u32);
                let why = file_symbols(
                    wide.as_ptr(),
                    &mut targets[..in_file],
                    s,
                    started.saturating_add(BUDGET_MS),
                    &mut |frame, text, offset| {
                        let _ = super::name(&mut w, n, frame, text, offset);
                        named += 1;
                    },
                );
                if let Some(why) = why {
                    let _ = super::note(&mut w, n, why);
                }
            }
            let used = *s.modules_used.get();
            let slots: &[ModuleSlot] = &*s.modules.get();
            for slot in &slots[..used] {
                let module = Module { path: arena_text(s, slot), base: slot.base };
                let _ = super::module(&mut w, n, &module);
            }
            let _ = super::foot(
                &mut w,
                &Foot {
                    number: n,
                    frames: count,
                    cut,
                    named,
                    ms: GetTickCount64().saturating_sub(started),
                },
            );
            // the thread's own name from std, LAST: a std-spawned thread carries its `Builder` name in the thread's
            // storage, and `current()` reads it with no lock and no allocation — but on a thread that is not std's
            // (a driver's, a system one) the first read initializes the storage's key, one small allocation; a fault
            // with the heap's lock held could stand here, so the head's name keeps its table (`thread_name`) and this
            // line only ever loses itself (the tail, not the head or the frames)
            let _ =
                super::note(&mut w, n, thread::current().name().unwrap_or("(std names no thread)"));
        }
    }

    // ---------- what the system says of an address ----------

    /// The executable: the module this handler's own code is linked into.
    unsafe fn image(s: &'static Scratch) -> Option<Image> {
        let mut module: Handle = null_mut();
        // SAFETY: asks the loader which module holds an address of this code; the module's count is not changed
        unsafe {
            if GetModuleHandleExW(
                FROM_ADDRESS | UNCHANGED_REFCOUNT,
                handler as *const () as usize as *const u16,
                &mut module,
            ) == 0
            {
                return None;
            }
            let base = module as u64;
            let facts = pe_facts(base);
            Some(Image {
                module: Module { path: module_path(module, base, s), base },
                handle: module,
                stamp: facts.as_ref().and_then(|f| f.stamp),
                size: facts.as_ref().and_then(|f| f.size),
            })
        }
    }

    /// Where an address is: its module, and the start of the function it is in as the module's own table says.
    unsafe fn place(address: u64, s: &'static Scratch) -> Place<'static> {
        let mut module: Handle = null_mut();
        // SAFETY: the loader's answer about an address (the module's count is not changed), then a read of the
        // module's table of functions
        unsafe {
            if GetModuleHandleExW(
                FROM_ADDRESS | UNCHANGED_REFCOUNT,
                address as usize as *const u16,
                &mut module,
            ) == 0
            {
                return Place { address, module: None, function: None };
            }
            let base = module as u64;
            let path = module_path(module, base, s);
            let mut table_base = base;
            let entry = RtlLookupFunctionEntry(address, &mut table_base, null_mut());
            Place {
                address,
                module: Some(Module { path, base }),
                // the table's addresses are from the module's base
                function: (!entry.is_null()).then(|| table_base + (*entry).begin as u64),
            }
        }
    }

    /// Whether the address is in a module the loader knows.
    unsafe fn in_module(address: u64) -> bool {
        let mut module: Handle = null_mut();
        // SAFETY: the loader's answer about an address
        unsafe {
            GetModuleHandleExW(
                FROM_ADDRESS | UNCHANGED_REFCOUNT,
                address as usize as *const u16,
                &mut module,
            ) != 0
        }
    }

    /// How many bytes from `at` on are committed and readable inside the one region the system names; 0 — none.
    unsafe fn region(at: u64) -> usize {
        // SAFETY: a record of plain integers; every field is written by the call or read after it
        let mut m: MemoryBasicInformation = unsafe { core::mem::zeroed() };
        // SAFETY: the system writes what it knows of the address into `m`
        unsafe {
            if VirtualQuery(
                at as usize as *const c_void,
                &mut m,
                size_of::<MemoryBasicInformation>(),
            ) == 0
            {
                return 0;
            }
            const COMMITTED: u32 = 0x1000;
            const NO_ACCESS: u32 = 0x01;
            const GUARD: u32 = 0x100;
            if m.state != COMMITTED || m.protect & (NO_ACCESS | GUARD) != 0 {
                return 0;
            }
            let end = (m.base as usize).saturating_add(m.region_size);
            end.saturating_sub(at as usize)
        }
    }

    unsafe fn readable(at: *const c_void, len: usize) -> bool {
        // SAFETY: a question about an address; nothing is read there
        len > 0 && unsafe { region(at as usize as u64) } >= len
    }

    /// What the memory at an address is.
    unsafe fn memory(at: *const c_void) -> Memory {
        // SAFETY: a record of plain integers; every field is written by the call or read after it
        let mut m: MemoryBasicInformation = unsafe { core::mem::zeroed() };
        // SAFETY: the system writes what it knows of the address into `m`
        unsafe {
            if VirtualQuery(at, &mut m, size_of::<MemoryBasicInformation>()) == 0 {
                return Memory::Unknown;
            }
            match m.state {
                0x1000 => Memory::Committed(m.protect),
                0x2000 => Memory::Reserved,
                0x10000 => Memory::Free,
                _ => Memory::Unknown,
            }
        }
    }

    /// An access violation: what was done and to which address; what that memory is.
    unsafe fn access_of(rec: &ExceptionRecord) -> Option<(Access, u64, Memory)> {
        if rec.code != 0xC000_0005 || rec.parameters < 2 {
            return None;
        }
        let kind = Access::of(rec.information[0] as u64)?;
        let target = rec.information[1] as u64;
        // SAFETY: a question about the address; nothing is read there
        Some((kind, target, unsafe { memory(target as usize as *const c_void) }))
    }

    /// Milliseconds between the process's start and now, by the system's clock; `None` when it does not say.
    unsafe fn ms_after_start() -> Option<u64> {
        let (mut created, mut exited, mut kernel, mut user) =
            (FileTime::ZERO, FileTime::ZERO, FileTime::ZERO, FileTime::ZERO);
        let mut now = FileTime::ZERO;
        // SAFETY: the system writes four times of this process and the moment into our records
        unsafe {
            if GetProcessTimes(
                GetCurrentProcess(),
                &mut created,
                &mut exited,
                &mut kernel,
                &mut user,
            ) == 0
            {
                return None;
            }
            GetSystemTimeAsFileTime(&mut now);
        }
        Some(now.ticks().saturating_sub(created.ticks()) / 10_000)
    }

    /// Whether the process is in a job, and that job's limits.
    unsafe fn job() -> Job {
        let mut in_job: i32 = 0;
        const JOBOBJECT_EXTENDED_LIMIT_INFORMATION: i32 = 9;
        // SAFETY: a record of plain integers; every field is written by the call or read after it
        let mut info: ExtendedLimitInformation = unsafe { core::mem::zeroed() };
        let mut returned = 0u32;
        // SAFETY: the system's answers about this process, written into the two records; a null job handle asks
        // for the job of the calling process
        unsafe {
            if IsProcessInJob(GetCurrentProcess(), null_mut(), &mut in_job) == 0 {
                return Job::Unknown;
            }
            if in_job == 0 {
                return Job::None;
            }
            let ok = QueryInformationJobObject(
                null_mut(),
                JOBOBJECT_EXTENDED_LIMIT_INFORMATION,
                (&mut info as *mut ExtendedLimitInformation).cast(),
                size_of::<ExtendedLimitInformation>() as u32,
                &mut returned,
            );
            if ok == 0 {
                return Job::In(None);
            }
            Job::In(Some(info.limit_flags))
        }
    }

    /// An ASCII string as the system's UTF-16, NUL ended.
    const fn wide(text: &str) -> [u16; 16] {
        let bytes = text.as_bytes();
        let mut out = [0u16; 16];
        let mut i = 0;
        while i < bytes.len() && i < out.len() - 1 {
            out[i] = bytes[i] as u16;
            i += 1;
        }
        out
    }

    /// The COM apartment of the calling thread: asked of combase when it is loaded (never loaded for it).
    unsafe fn apartment() -> Apartment {
        const COMBASE: [u16; 16] = wide("combase.dll");
        // SAFETY: combase is looked up, not loaded; its one function is called with two words of ours
        unsafe {
            let combase = GetModuleHandleW(COMBASE.as_ptr());
            if combase.is_null() {
                return Apartment::NotLoaded;
            }
            let ask = GetProcAddress(combase, c"CoGetApartmentType".as_ptr().cast());
            if ask.is_null() {
                return Apartment::Unknown;
            }
            let ask: unsafe extern "system" fn(*mut i32, *mut i32) -> i32 =
                core::mem::transmute(ask);
            let (mut kind, mut qualifier) = (0i32, 0i32);
            let answered = ask(&mut kind, &mut qualifier);
            if answered < 0 {
                // CO_E_NOTINITIALIZED: the thread has no apartment
                return if answered as u32 == 0x8004_01F0 {
                    Apartment::None
                } else {
                    Apartment::Failed(answered as u32)
                };
            }
            match kind {
                0 => Apartment::Sta,
                // APTTYPEQUALIFIER_IMPLICIT_MTA: this thread initialized no apartment; the process's MTA is another thread's
                1 => Apartment::Mta { implicit: qualifier == 1 },
                2 => Apartment::Neutral,
                3 => Apartment::MainSta,
                other => Apartment::Other(other),
            }
        }
    }

    /// The path of the module at `base`: read once per record, then from the arena.
    unsafe fn module_path(module: Handle, base: u64, s: &'static Scratch) -> &'static str {
        // SAFETY: the record's buffers — the table of modules, the wide path, the arena — are this record's while
        // it is written; the loader writes the module's path into our buffer
        unsafe {
            let slots = &mut *s.modules.get();
            let used = *s.modules_used.get();
            if let Some(slot) = slots[..used].iter().find(|slot| slot.base == base) {
                return arena_text(s, slot);
            }
            let wide = &mut *s.wide.get();
            let arena = &mut *s.arena.get();
            let from = *s.arena_used.get();
            let n = GetModuleFileNameW(module, wide.as_mut_ptr(), wide.len() as u32) as usize;
            let n = n.min(wide.len());
            let Some(room) = arena.get_mut(from..) else {
                return UNREAD;
            };
            let len = utf16_to_utf8(&wide[..n], room);
            if used == MODULE_CAP || (len == 0 && n > 0) {
                return UNREAD;
            }
            *s.arena_used.get() = from + len;
            *s.modules_used.get() = used + 1;
            slots[used] = ModuleSlot { base, at: from as u32, len: len as u32 };
            arena_text(s, &slots[used])
        }
    }

    /// A module's path from the arena. Valid while the record stands.
    fn arena_text(s: &Scratch, slot: &ModuleSlot) -> &'static str {
        // SAFETY: the arena is written before the slot that names it, and read while the record stands
        let arena = unsafe { &*s.arena.get() };
        let from = slot.at as usize;
        core::str::from_utf8(&arena[from..from + slot.len as usize]).unwrap_or(UNREAD)
    }

    /// The file's name of the module at `base`, when its path was read in this record.
    fn module_file(base: u64, s: &Scratch) -> Option<&'static str> {
        // SAFETY: the table of this record's modules; read only
        let slots = unsafe { &*s.modules.get() };
        let used = unsafe { *s.modules_used.get() };
        let slot = slots[..used].iter().find(|slot| slot.base == base)?;
        Some(file_of(arena_text(s, slot)))
    }

    /// UTF-16 to UTF-8; cut where `out` ends, never inside a character. The bytes written come back.
    fn utf16_to_utf8(src: &[u16], out: &mut [u8]) -> usize {
        let mut n = 0;
        let mut i = 0;
        while i < src.len() {
            let unit = src[i];
            let scalar = match unit {
                0xD800..=0xDBFF if i + 1 < src.len() && (0xDC00..=0xDFFF).contains(&src[i + 1]) => {
                    i += 1;
                    0x10000 + ((u32::from(unit) - 0xD800) << 10) + (u32::from(src[i]) - 0xDC00)
                }
                0xD800..=0xDFFF => u32::from(char::REPLACEMENT_CHARACTER),
                plain => u32::from(plain),
            };
            i += 1;
            let Some(c) = char::from_u32(scalar) else { continue };
            let mut buffer = [0u8; 4];
            let text = c.encode_utf8(&mut buffer);
            if n + text.len() > out.len() {
                break;
            }
            out[n..n + text.len()].copy_from_slice(text.as_bytes());
            n += text.len();
        }
        n
    }

    // ---------- the names ----------

    /// A name being written into a fixed buffer; one longer than the buffer is cut at a character's edge.
    struct Bytes<'a> {
        buf: &'a mut [u8],
        len: usize,
    }

    impl Bytes<'_> {
        fn text(&self) -> &str {
            core::str::from_utf8(&self.buf[..self.len]).unwrap_or("")
        }
    }

    impl fmt::Write for Bytes<'_> {
        fn write_str(&mut self, s: &str) -> fmt::Result {
            let n = cut_at_char(s.as_bytes(), self.buf.len() - self.len);
            self.buf[self.len..self.len + n].copy_from_slice(&s.as_bytes()[..n]);
            self.len += n;
            Ok(())
        }
    }

    /// A frame of the executable, waiting for its function's name.
    #[derive(Clone, Copy)]
    struct SymbolTarget {
        frame: usize,
        rva: u64,
        /// The address of the best function so far.
        best: Option<u32>,
        name: NameRef,
        found: bool,
    }

    impl SymbolTarget {
        const NONE: SymbolTarget =
            SymbolTarget { frame: 0, rva: 0, best: None, name: NameRef::None, found: false };
    }

    /// Where a symbol's name stands: in the symbol's own 8 bytes, or in the file's string table.
    #[derive(Clone, Copy, PartialEq, Eq)]
    enum NameRef {
        None,
        Inline([u8; 8]),
        Str(u32),
    }

    /// What the PE headers of a module say.
    struct PeFacts {
        stamp: Option<u32>,
        size: Option<u32>,
        /// The export directory: where in the module, and how large; `None` — there is none.
        exports: Option<(u32, u32)>,
    }

    unsafe fn u16at(at: u64) -> Option<u16> {
        // SAFETY: two bytes the system says are readable
        unsafe {
            if !readable(at as usize as *const c_void, 2) {
                return None;
            }
            Some(ptr::read_unaligned(at as *const u16))
        }
    }

    unsafe fn u32at(at: u64) -> Option<u32> {
        // SAFETY: four bytes the system says are readable
        unsafe {
            if !readable(at as usize as *const c_void, 4) {
                return None;
            }
            Some(ptr::read_unaligned(at as *const u32))
        }
    }

    /// A NUL-ended string in a module's memory, at most 256 bytes.
    unsafe fn c_str(at: u64) -> &'static str {
        // SAFETY: `room` bytes the system says are readable, read only
        unsafe {
            let room = region(at).min(256);
            if room == 0 {
                return "";
            }
            let bytes = core::slice::from_raw_parts(at as usize as *const u8, room);
            let end = bytes.iter().position(|&b| b == 0).unwrap_or(room);
            core::str::from_utf8(&bytes[..end]).unwrap_or("")
        }
    }

    /// What the PE headers of the module at `base` say, from memory; `None` when they are not read.
    unsafe fn pe_facts(base: u64) -> Option<PeFacts> {
        // SAFETY: the module's headers: every read is of a range the system says is readable
        unsafe {
            if u16at(base)? != 0x5A4D {
                return None;
            }
            let headers = base + u64::from(u32at(base + 0x3c)?);
            if u32at(headers)? != 0x0000_4550 {
                return None;
            }
            let optional = headers + 24;
            if u16at(optional)? != 0x20b {
                return None;
            }
            let exports = match (u32at(optional + 112)?, u32at(optional + 116)?) {
                (0, _) => None,
                (rva, size) => Some((rva, size)),
            };
            Some(PeFacts {
                stamp: Some(u32at(headers + 8)?),
                size: Some(u32at(optional + 56)?),
                exports,
            })
        }
    }

    /// The export of the module at `base` whose address is the highest not above `rva`, written into `out` as
    /// `file!name`; the distance from the export's own address comes back. `None` — no exports, none below, or
    /// the tables are not readable.
    unsafe fn export(base: u64, rva: u64, out: &mut Bytes<'_>, s: &Scratch) -> Option<u64> {
        // SAFETY: reads of what the module maps, each range asked of the system first
        unsafe {
            let (table, size) = pe_facts(base)?.exports?;
            let file = module_file(base, s)?;
            let table = base + u64::from(table);
            let functions_count = u32at(table + 20)?;
            let names_count = u32at(table + 24)?;
            let functions = base + u64::from(u32at(table + 28)?);
            let names = base + u64::from(u32at(table + 32)?);
            let ordinals = base + u64::from(u32at(table + 36)?);
            if functions_count > 100_000 || names_count > 100_000 {
                return None;
            }
            if !readable(functions as *const c_void, functions_count as usize * 4) {
                return None;
            }
            let exports_from = table - base;
            let exports_to = exports_from + u64::from(size);
            let mut best: Option<u32> = None;
            for i in 0..functions_count {
                let f = u32at(functions + u64::from(i) * 4)?;
                // a forwarder points into the export directory itself
                if f == 0 || (u64::from(f) >= exports_from && u64::from(f) < exports_to) {
                    continue;
                }
                if u64::from(f) <= rva && best.is_none_or(|b| f > b) {
                    best = Some(f);
                }
            }
            let best = best?;
            let mut name = "";
            let tables = readable(names as *const c_void, names_count as usize * 4)
                && readable(ordinals as *const c_void, names_count as usize * 2);
            if tables {
                for i in 0..names_count {
                    let ordinal = usize::from(u16at(ordinals + u64::from(i) * 2)?);
                    if ordinal < functions_count as usize
                        && u32at(functions + ordinal as u64 * 4)? == best
                    {
                        name = c_str(base + u64::from(u32at(names + u64::from(i) * 4)?));
                        break;
                    }
                }
            }
            let _ = write!(out, "{file}!");
            if name.is_empty() {
                let _ = write!(out, "{best:#x}");
            } else {
                let _ = out.write_str(name);
            }
            Some(rva - u64::from(best))
        }
    }

    /// The executable's own functions for the frames in it: the symbol of its file's COFF table whose address is
    /// the highest not above each, handed to `found` with its distance from that address. `Some(why)` — the names
    /// are short for that reason.
    unsafe fn file_symbols(
        path: *const u16,
        targets: &mut [SymbolTarget],
        s: &Scratch,
        deadline: u64,
        found: &mut impl FnMut(usize, &str, u64),
    ) -> Option<&'static str> {
        const GENERIC_READ: u32 = 0x8000_0000;
        const OPEN_EXISTING: u32 = 3;
        // SAFETY: opens the executable's own file for reading, reads it by offset, closes it
        unsafe {
            let file = CreateFileW(path, GENERIC_READ, 7, null(), OPEN_EXISTING, 0x80, null_mut());
            if file == INVALID_HANDLE_VALUE {
                return Some(UNREAD_FILE);
            }
            let why = file_symbols_of(file, targets, s, deadline, found);
            CloseHandle(file);
            why
        }
    }

    unsafe fn file_symbols_of(
        file: Handle,
        targets: &mut [SymbolTarget],
        s: &Scratch,
        deadline: u64,
        found: &mut impl FnMut(usize, &str, u64),
    ) -> Option<&'static str> {
        // SAFETY: reads of the file by offset into our buffers
        unsafe {
            let buf = &mut *s.file.get();
            let mut four = [0u8; 4];
            if read_at(file, 0x3c, &mut four) != Some(4) {
                return Some(UNREAD_FILE);
            }
            let headers = u64::from(u32::from_le_bytes(four));
            if headers > 0x100_0000 {
                return Some("the executable's file's headers are not where they should be");
            }
            let mut coff = [0u8; 20];
            if read_at(file, headers + 4, &mut coff) != Some(20) {
                return Some(UNREAD_FILE);
            }
            let sections = usize::from(u16::from_le_bytes([coff[2], coff[3]]));
            let symbol_table = u32::from_le_bytes([coff[8], coff[9], coff[10], coff[11]]);
            let symbols = u32::from_le_bytes([coff[12], coff[13], coff[14], coff[15]]);
            let optional = u64::from(u16::from_le_bytes([coff[16], coff[17]]));
            if symbol_table == 0 || symbols == 0 {
                return Some(
                    "the executable's file keeps no symbol table: its functions are not named",
                );
            }
            if sections == 0 || sections > 96 {
                return Some(UNREAD_FILE);
            }
            let mut reading = Symbols {
                file,
                starts: [0; 96],
                strings: u64::from(symbol_table) + u64::from(symbols) * 18,
                deadline,
                targets,
            };
            {
                let table = &mut buf[..sections * 40];
                if read_at(file, headers + 24 + optional, table) != Some(table.len()) {
                    return Some(UNREAD_FILE);
                }
                for (i, start) in reading.starts[..sections].iter_mut().enumerate() {
                    *start = u32::from_le_bytes([
                        table[i * 40 + 12],
                        table[i * 40 + 13],
                        table[i * 40 + 14],
                        table[i * 40 + 15],
                    ]);
                }
            }
            let why = reading.scan(buf, u64::from(symbol_table), symbols);
            reading.names(s, found);
            why
        }
    }

    /// The symbol table of the executable's file: where it is read and for whom.
    struct Symbols<'a> {
        file: Handle,
        /// Where each section of the image lies: a symbol of an image is counted from its section's start.
        starts: [u32; 96],
        /// The file's string table, where the long names stand.
        strings: u64,
        deadline: u64,
        targets: &'a mut [SymbolTarget],
    }

    impl Symbols<'_> {
        /// One pass over the table (`at`, `count` records) for every target: the function whose address is the
        /// highest not above it. `Some(why)` — the pass ended early.
        unsafe fn scan(
            &mut self,
            buf: &mut [u8],
            at_table: u64,
            count: u32,
        ) -> Option<&'static str> {
            const RECORD: usize = 18;
            // SAFETY: reads of the file by offset into our buffer, and the clock
            unsafe {
                let mut why = None;
                let per_chunk = buf.len() / RECORD;
                let mut at = at_table;
                let mut left = count;
                let mut skip = 0u32;
                while left > 0 {
                    if GetTickCount64() > self.deadline {
                        why = Some(
                            "the symbol table's reading ran out of time: names may be missing",
                        );
                        break;
                    }
                    let chunk = &mut buf[..left.min(per_chunk as u32) as usize * RECORD];
                    let Some(got) = read_at(self.file, at, chunk) else { break };
                    let got = got - got % RECORD;
                    for r in chunk[..got].chunks_exact(RECORD) {
                        if skip > 0 {
                            skip -= 1;
                            continue;
                        }
                        if r[17] != 0 {
                            // its auxiliary records are not symbols
                            skip = u32::from(r[17]);
                        }
                        let class = r[16];
                        let kind = u16::from_le_bytes([r[14], r[15]]);
                        // class 2 or 3: a symbol the linker saw; 0x20: a function
                        if (class != 2 && class != 3) || kind & 0x20 == 0 {
                            continue;
                        }
                        let section = usize::try_from(i16::from_le_bytes([r[12], r[13]])).ok();
                        let Some(section) = section.filter(|s| *s >= 1 && *s <= self.starts.len())
                        else {
                            continue;
                        };
                        let in_section = u32::from_le_bytes([r[8], r[9], r[10], r[11]]);
                        let value = u64::from(self.starts[section - 1]) + u64::from(in_section);
                        let name = if r[0..4] == [0; 4] {
                            NameRef::Str(u32::from_le_bytes([r[4], r[5], r[6], r[7]]))
                        } else {
                            NameRef::Inline([r[0], r[1], r[2], r[3], r[4], r[5], r[6], r[7]])
                        };
                        for t in self.targets.iter_mut() {
                            if t.rva >= value && t.best.is_none_or(|b| value > u64::from(b)) {
                                t.best = Some(value as u32);
                                t.name = name;
                            }
                        }
                    }
                    if got == 0 {
                        break;
                    }
                    at += got as u64;
                    left -= (got / RECORD) as u32;
                }
                why
            }
        }
    }

    impl Symbols<'_> {
        /// The names of the targets' best symbols, from the symbol's own bytes or the file's string table.
        unsafe fn names(&mut self, s: &Scratch, found: &mut impl FnMut(usize, &str, u64)) {
            // SAFETY: the file read goes into our buffer; the names' buffer is this record's
            unsafe {
                let piece = &mut *s.file.get();
                let names = &mut *s.symbol_names.get();
                for (i, t) in self.targets.iter_mut().enumerate() {
                    let Some(best) = t.best else { continue };
                    let mut len = 0usize;
                    match t.name {
                        NameRef::None => continue,
                        NameRef::Inline(bytes) => {
                            len = bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len());
                            names[i][..len].copy_from_slice(&bytes[..len]);
                        }
                        NameRef::Str(offset) => {
                            let piece = &mut piece[..NAME_CAP];
                            if let Some(got) =
                                read_at(self.file, self.strings + u64::from(offset), piece)
                            {
                                len = piece[..got].iter().position(|&b| b == 0).unwrap_or(got);
                                names[i][..len].copy_from_slice(&piece[..len]);
                            }
                        }
                    }
                    if len > 0 {
                        t.found = true;
                        let text = core::str::from_utf8(&names[i][..len]).unwrap_or("");
                        found(t.frame, text, t.rva - u64::from(best));
                    }
                }
            }
        }
    }

    /// Reads from `at` of the file into `into`. `None` — not read; fewer bytes than asked — the file's end.
    unsafe fn read_at(file: Handle, at: u64, into: &mut [u8]) -> Option<usize> {
        let mut got = 0u32;
        // SAFETY: a read of the file at an offset into our buffer
        unsafe {
            if SetFilePointerEx(file, at as i64, null_mut(), 0) == 0 {
                return None;
            }
            if ReadFile(file, into.as_mut_ptr(), into.len() as u32, &mut got, null_mut()) == 0 {
                return None;
            }
        }
        Some(got as usize)
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        /// A hand-built access violation's address: an export of this process's own module, as the
        /// record's exception address (t4683, t4684).
        fn hand_built_av() -> u64 {
            // SAFETY: the module's own name and one of its exports
            let probe = unsafe {
                GetProcAddress(
                    GetModuleHandleW(wide("kernel32.dll").as_ptr()),
                    c"GetProcAddress".as_ptr().cast(),
                )
            };
            assert!(!probe.is_null());
            probe as u64
        }

        /// The context of the thread that calls it: the walk of a record built by hand starts in this function.
        #[inline(never)]
        fn capture_here() -> Context {
            let mut ctx: Context = unsafe { core::mem::zeroed() };
            // SAFETY: this thread's own registers, into a zeroed, 16-byte aligned record
            unsafe { RtlCaptureContext(&mut ctx) };
            ctx
        }

        /// t4677: a record of an exception record built by hand — written by the function the handler runs. The
        /// module of the address is found with its offset and its function; the frames are walked from a context
        /// of this thread; the executable's own function is named from its file (found-defects 860).
        #[test]
        fn t4677_fault_record_of_a_hand_built_exception_names_module_frames_and_functions() {
            assert_eq!(core::mem::size_of::<Context>(), 1232);
            assert_eq!(core::mem::size_of::<ExceptionRecord>(), 152);
            assert_eq!(core::mem::size_of::<MemoryBasicInformation>(), 48);
            assert_eq!(core::mem::size_of::<ExtendedLimitInformation>(), 144);
            assert_eq!(core::mem::size_of::<RuntimeFunction>(), 12);

            // SAFETY: kernel32 by name; one of its exported functions by name; both of this process
            let (kernel32, probe) = unsafe {
                let kernel32 = GetModuleHandleW(wide("kernel32.dll").as_ptr());
                (kernel32, GetProcAddress(kernel32, c"GetProcAddress".as_ptr().cast()))
            };
            assert!(!kernel32.is_null() && !probe.is_null());

            let mut context = capture_here();
            let mut rec: ExceptionRecord = unsafe { core::mem::zeroed() };
            rec.code = 0xC000_0005;
            rec.address = probe;
            rec.parameters = 2;
            rec.information[0] = 1;
            rec.information[1] = 0x0000_dead_beef_0000;
            let ep = ExceptionPointers { record: &mut rec, context: &mut context };
            let mut got = Collect::new();
            // SAFETY: the record points at code of kernel32 and at a context taken on this thread
            unsafe { record(&ep, 1, &mut got) };
            let text = String::from_utf8(got.bytes()).expect("the record is UTF-8");
            eprintln!("t4677: the record of an exception record built by hand:\n{text}");
            // the gate (native-report-windows): the catcher stands ALWAYS — the variable no longer gates
            // it, `KT_FAULT_RECORD=0` is the only OFF (a run that must not record)
            ensure();
            assert!(installed(), "the catcher stands in this process");
            let off = std::env::var_os(VARIABLE).is_some_and(|v| v == "0");
            assert!(!off, "KT_FAULT_RECORD=0 would keep it off; unset it for this test");
            check(&text, kernel32 as u64, probe as u64, capture_here as *const () as usize as u64);
        }

        /// The base of the module an address of this code is in.
        fn module_of(address: usize) -> u64 {
            let mut module: Handle = null_mut();
            // SAFETY: the loader's answer about an address of this code
            let found = unsafe {
                GetModuleHandleExW(
                    FROM_ADDRESS | UNCHANGED_REFCOUNT,
                    address as *const u16,
                    &mut module,
                )
            };
            assert_ne!(found, 0);
            module as u64
        }

        /// The start of the function `probe` is in, as the module's own table says — the same question the
        /// record asked it (found-defects 1360: an export of kernel32 on the runner's Server 2025 is a stub
        /// outside the table; wine's is code with unwind data). `None` — no entry. `base == 0` with an entry
        /// is answered as "no entry" too — the documented "not found" is a null return, and a zero base under
        /// a non-null entry of a loaded image does not happen; do not "fix" the two arms apart.
        fn function_entry(probe: u64, _module: Handle) -> Option<u64> {
            let mut base = 0u64;
            // SAFETY: the table's answer about an address of a live module; the history deep pointer is not given
            let entry = unsafe { RtlLookupFunctionEntry(probe, &mut base, null_mut()) };
            if entry.is_null() || base == 0 {
                return None;
            }
            let table = unsafe { &*entry };
            Some(base + table.begin as u64)
        }

        /// What the record of the hand-built exception must say. `kernel32` is the module's base as its own handle
        /// says, `probe` an address inside it, `here` the start of the function the context was taken in.
        fn check(text: &str, kernel32: u64, probe: u64, here: u64) {
            let mut path = [0u16; WIDE_CAP];
            // SAFETY: the module's path into our buffer
            let n = unsafe {
                GetModuleFileNameW(kernel32 as Handle, path.as_mut_ptr(), path.len() as u32)
            } as usize;
            let path = String::from_utf16_lossy(&path[..n.min(path.len())]);
            let file = file_of(&path).to_ascii_lowercase();
            let lower = text.to_ascii_lowercase();
            let line = |from: &str| {
                lower
                    .lines()
                    .find(|l| l.starts_with(from))
                    .unwrap_or_else(|| panic!("no line from {from:?} in:\n{text}"))
            };

            // the exception: its code; the address in kernel32, at the offset its own base gives, and the start of
            // its function — asked of Windows, as the record asked: an entry in the module's table means the record
            // says `+0x…` of the entry's start; none (the runner's Server 2025 answers `GetProcAddress` with a stub
            // outside the table, found-defects 1360) means the record honestly says `+?`; the write and its address
            let offset = probe - kernel32;
            let what = line("fault-record[1]: 0xc0000005");
            let has_entry = function_entry(probe, kernel32 as Handle);
            let starts = match has_entry {
                Some(begin) => format!("the function starts at +{:#010x}", begin - kernel32),
                None => "the function starts at +?".to_string(),
            };
            assert!(
                what.contains(&format!(
                    "= {file}+{offset:#010x} (base {kernel32:#018x}; {starts})"
                )),
                "{what}\n{text}"
            );
            assert!(what.contains("0xc0000005 (access violation) at "), "{what}\n{text}");
            assert!(
                what.contains("writing 0x0000deadbeef0000, and that memory is"),
                "{what}\n{text}"
            );
            line("fault-record[1]: process ");
            line("fault-record[1]: the thread's com apartment: ");
            line("fault-record[1]: in a job: ");
            let (frames, names) = text
                .split_once("fault-record[1]: the names that were found:\n")
                .unwrap_or_else(|| panic!("no section of names in:\n{text}"));

            // the frames: three at least; the first is inside the function the context was taken in, and that
            // function's start is the function's own address
            let first = frames
                .lines()
                .find(|l| l.starts_with("fault-record[1]:   #0 "))
                .unwrap_or_else(|| panic!("no first frame in:\n{frames}"));
            assert!(
                first.ends_with(&format!("(fn +{:#010x})", here - module_of(here as usize))),
                "{first}\n{frames}"
            );
            let count = frames.lines().filter(|l| l.contains("   #")).count();
            assert!(count >= 3, "{count} frames in:\n{frames}");
            assert!(text.contains("fault-record[1]: end: "), "{text}");

            // the names: the executable's function by its identifier; a frame in a DLL by one of its exports
            let named = names
                .lines()
                .filter(|l| l.starts_with("fault-record[1]:   #0 ") && l.contains("capture_here"))
                .count();
            assert_eq!(named, 1, "no name of capture_here among the names:\n{names}");
            let in_a_dll = frames.lines().any(|l| l.to_ascii_lowercase().contains(".dll+"));
            assert!(
                !in_a_dll || names.contains('!'),
                "a frame is in a DLL and no export is named:\n{names}"
            );
        }

        /// t4680 (found-defects 860): a thread's name for the record does not wait for a park. A thread that names
        /// itself with `Actor::name_here` and ends before any park keeps its name — the first audio thread under
        /// wine lived 27 ms; an actor made on a thread names nobody there. With the catcher off no name is kept:
        /// the test says so and stands down.
        #[test]
        fn t4680_a_thread_is_named_for_the_record_before_its_first_park() {
            ensure();
            if !installed() {
                eprintln!(
                    "skipped: the catcher does not stand in this process, so no name is kept (KT_FAULT_RECORD=1 runs it)"
                );
                return;
            }
            // a thread of its own: names itself and ends before any park
            let (tx, rx) = std::sync::mpsc::channel();
            std::thread::spawn(move || {
                let me = crate::rest::Actor::new("t4680-early");
                me.name_here();
                // SAFETY: this thread's own id
                let tid = unsafe { GetCurrentThreadId() };
                drop(me);
                let _ = tx.send(tid);
            })
            .join()
            .unwrap();
            let early = rx.recv().unwrap();
            assert_eq!(thread_name(early), Some("t4680-early"));
            // here: an actor made on this thread names nobody until it is asked; then the first name stands
            let later = crate::rest::Actor::new("t4680-later");
            // SAFETY: this thread's own id
            let here = unsafe { GetCurrentThreadId() };
            assert_ne!(thread_name(here), Some("t4680-later"), "a making names nobody");
            later.name_here();
            assert_eq!(thread_name(here), Some("t4680-later"));
        }

        /// t4682 (found-defects 1219): the record's LAST line is the thread's own name from std — a thread that
        /// never parks (`engine-build` of the program is one) is named still, its `Builder` name riding in the
        /// thread's storage. Not in the set — ignored, run by hand with `KT_FAULT_RECORD=1`: it kills the process
        /// (as t4678) and its stderr carries the name.
        #[test]
        #[ignore = "it kills the process on purpose: the catcher's own check, by hand, with KT_FAULT_RECORD=1"]
        fn t4682_a_never_parking_thread_s_record_carries_its_std_name() {
            ensure();
            assert!(installed(), "KT_FAULT_RECORD is not set: the catcher does not stand");
            // the hand is parked once, so the thread's name is in the catcher's table as "(not written yet)" — the
            // std name on the LAST line is then the only name of the thread in the record
            let me = crate::rest::Actor::new("t4682-hand");
            let (lock, wake) = (std::sync::Mutex::new(()), std::sync::Condvar::new());
            std::thread::scope(|scope| {
                scope.spawn(|| {
                    std::thread::sleep(core::time::Duration::from_millis(50));
                    wake.notify_one();
                });
                drop(me.park_wait(&wake, lock.lock().unwrap()));
            });
            // a thread that parks never again: std names it, the catcher's table does not
            std::thread::Builder::new()
                .name("t4682-never-parks".into())
                .spawn(|| {
                    // SAFETY: a read through a null pointer — the death the record is built for
                    let null: *const u8 = core::ptr::null();
                    unsafe { std::hint::black_box(core::ptr::read_volatile(null)) };
                })
                .unwrap()
                .join()
                .expect_err("the thread dies by the null read; its stderr carries the record");
        }

        /// t4683 (native-report-windows): the record budget is spent by hardware exceptions only. A C++
        /// exception (`0xE06D7363`) is counted in one line and spends nothing — the debug layer's probes
        /// raised eight of them in 0.46 s on the owner's stand and left the real crash without a record —
        /// so an access violation AFTER them is still recorded with the number the budget gives it.
        #[test]
        fn t4683_cpp_exceptions_spend_no_budget_the_hardware_ones_do() {
            reset_for_tests();
            let hand = hand_built_av();
            // eight C++ exceptions — the stand's exact number — then the real crash:
            let mut out = Collect::new();
            for _ in 1..=8 {
                let mut rec: ExceptionRecord = unsafe { core::mem::zeroed() };
                rec.code = CPP_EXCEPTION;
                let ep = ExceptionPointers { record: &mut rec, context: &mut capture_here() };
                // SAFETY: the record points at a C++ exception code and a context of this thread
                unsafe { handler_for_test(&ep, &mut out) };
            }
            // the sink holds exactly ONE line — the counter the policy promises — and no record:
            let text = String::from_utf8_lossy(&out.bytes()).to_string();
            let lines: Vec<&str> = text.lines().collect();
            assert_eq!(lines.len(), 1, "one line for the C++ exceptions: {text}");
            assert!(lines[0].contains("C++ exceptions are caught and are not recorded"), "{text}");
            assert!(!text.contains("fault-record["), "{text}");
            // the real crash after them takes the FIRST record of the budget:
            let mut rec: ExceptionRecord = unsafe { core::mem::zeroed() };
            rec.code = 0xC000_0005;
            rec.address = hand as *mut c_void;
            rec.parameters = 2;
            rec.information[0] = 1;
            rec.information[1] = 0x0000_dead_beef_0000;
            let ep = ExceptionPointers { record: &mut rec, context: &mut capture_here() };
            // SAFETY: the record points at an access violation and a context of this thread
            unsafe { handler_for_test(&ep, &mut out) };
            let text = String::from_utf8_lossy(&out.bytes()).to_string();
            assert!(text.contains("fault-record[1]"), "the budget untouched by C++: {text}");
            assert!(text.contains("access violation"), "{text}");
        }

        /// t4684 (native-report-windows, the reviewer's read of c6f3147d): through the handler's own
        /// counting path — `n == 0` on every dispatch, as the real handler passes — `MAX_RECORDS + 2`
        /// hardware exceptions are numbered `[1]`..`[8]`, and exactly one line says the rest are not
        /// recorded. The first cut stood still: every record after the first repeated `fault-record[1]`,
        /// the budget never ended, a storm of exceptions (the stand's driver thread catching its own
        /// access violations and going on) wrote records without a limit, each with seconds of name
        /// search.
        #[test]
        fn t4684_the_budget_ends_and_says_so_once() {
            reset_for_tests();
            let hand = hand_built_av();
            let mut rec: ExceptionRecord = unsafe { core::mem::zeroed() };
            rec.code = 0xC000_0005;
            rec.address = hand as *mut c_void;
            rec.parameters = 2;
            rec.information[0] = 1;
            rec.information[1] = 0x0000_dead_beef_0000;
            let mut out = Collect::new();
            for _ in 0..MAX_RECORDS + 2 {
                let ep = ExceptionPointers { record: &mut rec, context: &mut capture_here() };
                // SAFETY: the record points at an access violation and a context of this thread
                unsafe { handler_for_test(&ep, &mut out) };
            }
            let text = String::from_utf8_lossy(&out.bytes()).to_string();
            for n in 1..=MAX_RECORDS {
                assert!(text.contains(&format!("fault-record[{n}]:")), "no record [{n}]: {text}");
            }
            assert!(
                !text.contains(&format!("fault-record[{}]:", MAX_RECORDS + 1)),
                "past the budget: {text}"
            );
            assert_eq!(
                text.matches("more exceptions followed").count(),
                1,
                "the giving-up line once: {text}"
            );
            assert_eq!(text.matches("access violation").count(), MAX_RECORDS as usize, "{text}");
        }

        /// t4685 (native-report-windows, the reviewer's ask): what the sink is built from is asked only
        /// where a line will be written — an exception the policy does not record builds no sink, a
        /// recorded one builds exactly one; and the sink of the process is a sized VALUE, no `Box`:
        /// `sink_of` types as `fn() -> SinkOf` (a boxed sink would not type as this pointer).
        #[test]
        fn t4685_an_unrecordable_code_builds_no_sink_and_the_sink_is_a_value() {
            reset_for_tests();
            let mut rec: ExceptionRecord = unsafe { core::mem::zeroed() };
            // a code without the severity's high bit: outside `is_recorded` — no line, so no sink
            rec.code = 0x0000_8000;
            let ep = ExceptionPointers { record: &mut rec, context: &mut capture_here() };
            let built = core::cell::Cell::new(0usize);
            let mut build = || {
                built.set(built.get() + 1);
                Collect::new()
            };
            // SAFETY: the record points at a code the policy does not record and a context of this thread
            let answer = unsafe { handler_body(&ep, 0, &mut build) };
            assert_eq!(answer, CONTINUE_SEARCH, "an unrecordable code is passed on");
            assert_eq!(built.get(), 0, "an unrecordable exception built no sink");

            // a code the policy records builds exactly one sink — the one the record's lines are
            // written through; the giving-up and counter sites are other dispatches:
            let hand = hand_built_av();
            rec.code = 0xC000_0005;
            rec.address = hand as *mut c_void;
            rec.parameters = 2;
            rec.information[0] = 1;
            rec.information[1] = 0x0000_dead_beef_0000;
            let ep = ExceptionPointers { record: &mut rec, context: &mut capture_here() };
            // SAFETY: the record points at an access violation and a context of this thread
            unsafe { handler_body(&ep, 0, &mut build) };
            assert_eq!(built.get(), 1, "the recorded exception built exactly one sink");

            // the sink is a value of the store, not a box: `sink_of` types as `fn() -> SinkOf`
            let builds: fn() -> SinkOf = sink_of;
            std::hint::black_box(builds);
        }

        /// t4678: a test that kills its process by a read through a null pointer with the catcher on: its stderr
        /// carries the record before the death. Not in the set — ignored, run by hand with `KT_FAULT_RECORD=1`
        /// (found-defects 860): `cargo nextest run --run-ignored ignored-only -E 'test(/::t4678_/)'`.
        #[test]
        #[ignore = "it kills the process on purpose: the catcher's own check, by hand, with KT_FAULT_RECORD=1"]
        fn t4678_a_null_read_is_recorded_on_stderr_before_the_death() {
            // the thread parks once before: the record can name it
            let me = crate::rest::Actor::new("t4678");
            let (lock, wake) = (std::sync::Mutex::new(()), std::sync::Condvar::new());
            std::thread::scope(|scope| {
                scope.spawn(|| {
                    std::thread::sleep(core::time::Duration::from_millis(50));
                    wake.notify_one();
                });
                drop(me.park_wait(&wake, lock.lock().unwrap()));
            });
            drop(me);
            ensure();
            assert!(
                installed(),
                "KT_FAULT_RECORD is not set: the catcher does not stand in this process"
            );
            // SAFETY: there is nothing at address 0 — that is the point; the pointer is not the compiler's to know
            let nowhere: *const u8 = std::hint::black_box(core::ptr::null());
            eprintln!("t4678: reading through a null pointer now, with the catcher standing");
            unsafe { core::ptr::read_volatile(nowhere) };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn record_of(
        facts: &Head<'_>,
        frames: &[Frame<'_>],
        names: &[(usize, &str, u64)],
        end: &Foot<'_>,
    ) -> String {
        let mut out = String::new();
        head(&mut out, facts).unwrap();
        frames_begin(&mut out, facts.number).unwrap();
        for (i, f) in frames.iter().enumerate() {
            frame(&mut out, facts.number, i, f).unwrap();
        }
        names_begin(&mut out, facts.number).unwrap();
        for (i, text, offset) in names {
            name(&mut out, facts.number, *i, text, *offset).unwrap();
        }
        foot(&mut out, end).unwrap();
        out
    }

    fn line(text: &str, i: usize) -> &str {
        text.lines().nth(i).unwrap_or_else(|| panic!("no line {i} in:\n{text}"))
    }

    /// t4676: the record's text of facts built by hand — the same lines on every platform, and the Windows half
    /// writes through these functions alone (found-defects 860).
    #[test]
    fn t4676_fault_record_text_of_facts_built_by_hand() {
        const BASE: u64 = 0x0000_7ffb_1229_0000;
        const START: u64 = 0x0000_7ffb_1229_b5c0;
        const FAULT: u64 = 0x0000_7ffb_1234_5678;
        let mmdevapi = Module { path: r"C:\Windows\System32\MMDEVAPI.dll", base: BASE };
        let place = Place { address: FAULT, module: Some(mmdevapi), function: Some(START) };
        let facts = Head {
            number: 1,
            pid: 4242,
            tid: 777,
            thread: Some("audio-output"),
            at_ms: Some(1834),
            image: Some(Module { path: r"C:\kt\kinetren-1b2c.exe", base: 0x0000_7ff6_0000_0000 }),
            stamp: Some(0x67a1_b2c3),
            size: Some(0x0123_4567),
            code: 0xC000_0005,
            place,
            access: Some((Access::Read, 0x10, Memory::Free)),
            parameters: &[0usize, 0x10],
            apartment: Apartment::Sta,
            job: Job::In(Some(0x2400)),
        };
        let frames = [
            Frame { place },
            Frame { place: Place { address: START, module: Some(mmdevapi), function: None } },
            Frame { place: Place { address: 0x5, module: None, function: None } },
        ];
        let names = [
            (0, "MMDEVAPI.dll!CMMDeviceEnumerator_GetDefaultAudioEndpoint", 0xeeu64),
            (1, "_RNvNtCsh4fU3WDof1m_8coff_exp19marker_function_xyz", 0),
        ];
        let end = Foot {
            number: 1,
            frames: 3,
            cut: Some("64 frames are the record's limit"),
            named: 2,
            ms: 85,
        };
        let text = record_of(&facts, &frames, &names, &end);

        assert_eq!(
            line(&text, 0),
            "fault-record[1]: process 4242, thread 777 (\"audio-output\"), 1834 ms after its start; the executable \
             C:\\kt\\kinetren-1b2c.exe (base 0x00007ff600000000, PE stamp 0x67a1b2c3, image 19088743 bytes)"
        );
        assert_eq!(
            line(&text, 1),
            "fault-record[1]: 0xc0000005 (access violation) at 0x00007ffb12345678 = MMDEVAPI.dll+0x000b5678 \
             (base 0x00007ffb12290000; the function starts at +0x0000b5c0); reading 0x0000000000000010, and that \
             memory is free; 2 parameters: 0x0000000000000000 0x0000000000000010"
        );
        assert_eq!(
            line(&text, 2),
            "fault-record[1]: the thread's COM apartment: a single-threaded apartment (STA)"
        );
        // the words of the two apartments the reading of 2026-12-23 named: the main one (A1) and the implicit one (A2);
        // `bare` is made below — its fields stand in for the ones this block does not name
        let bare = Head {
            number: 8,
            pid: 1,
            tid: 2,
            thread: None,
            at_ms: None,
            image: None,
            stamp: None,
            size: None,
            code: 0xC000_0005,
            place: Place { address: 0x7, module: None, function: None },
            access: None,
            parameters: &[],
            apartment: Apartment::None,
            job: Job::None,
        };
        let mut said = String::new();
        let mut h = bare;
        h.apartment = Apartment::MainSta;
        head(&mut said, &h).unwrap();
        assert_eq!(
            line(&said, 2),
            "fault-record[8]: the thread's COM apartment: the main single-threaded apartment (the first STA of the process)"
        );
        let mut said = String::new();
        h.apartment = Apartment::Mta { implicit: true };
        head(&mut said, &h).unwrap();
        assert_eq!(
            line(&said, 2),
            "fault-record[8]: the thread's COM apartment: the MTA, implicit — the thread never initialized COM; it stands in the apartment another thread made"
        );
        let mut said = String::new();
        h.apartment = Apartment::Mta { implicit: false };
        head(&mut said, &h).unwrap();
        assert_eq!(
            line(&said, 2),
            "fault-record[8]: the thread's COM apartment: a multithreaded apartment (MTA)"
        );
        assert_eq!(
            line(&text, 3),
            "fault-record[1]: in a job: yes, limits 0x00002400 = DIE_ON_UNHANDLED_EXCEPTION, KILL_ON_JOB_CLOSE"
        );
        assert_eq!(
            line(&text, 4),
            "fault-record[1]: the frames of the thread, from the faulting one:"
        );
        assert_eq!(
            line(&text, 5),
            "fault-record[1]:   #0 0x00007ffb12345678 MMDEVAPI.dll+0x000b5678 (fn +0x0000b5c0)"
        );
        assert_eq!(
            line(&text, 6),
            "fault-record[1]:   #1 0x00007ffb1229b5c0 MMDEVAPI.dll+0x0000b5c0"
        );
        assert_eq!(line(&text, 7), "fault-record[1]:   #2 0x0000000000000005 in no module");
        assert_eq!(line(&text, 8), "fault-record[1]: the names that were found:");
        assert_eq!(
            line(&text, 9),
            "fault-record[1]:   #0 MMDEVAPI.dll!CMMDeviceEnumerator_GetDefaultAudioEndpoint+0x000000ee"
        );
        assert_eq!(
            line(&text, 10),
            "fault-record[1]:   #1 _RNvNtCsh4fU3WDof1m_8coff_exp19marker_function_xyz = coff_exp::marker_function_xyz"
        );
        assert_eq!(
            line(&text, 11),
            "fault-record[1]: end: 3 frames (cut: 64 frames are the record's limit); 2 named; 85 ms"
        );

        // what is not known is said so
        let bare = Head {
            number: 8,
            pid: 1,
            tid: 2,
            thread: None,
            at_ms: None,
            image: None,
            stamp: None,
            size: None,
            code: 0xC000_00FD,
            place: Place { address: 0x7, module: None, function: None },
            access: None,
            parameters: &[],
            apartment: Apartment::None,
            job: Job::In(None),
        };
        let mut text = String::new();
        head(&mut text, &bare).unwrap();
        nowhere(&mut text, 8, 0x1234).unwrap();
        note(&mut text, 8, "the symbol table's reading ran out of time: names may be missing")
            .unwrap();
        module(&mut text, 8, &Module { path: "C:\\kt\\kt.exe", base: 0x1_4000_0000 }).unwrap();
        foot(&mut text, &Foot { number: 8, frames: 1, cut: None, named: 0, ms: 0 }).unwrap();
        assert_eq!(
            line(&text, 0),
            "fault-record[8]: process 1, thread 2, an unknown time after its start; the executable not known"
        );
        assert_eq!(
            line(&text, 1),
            "fault-record[8]: 0xc00000fd (stack overflow) at 0x0000000000000007 in no module"
        );
        assert_eq!(
            line(&text, 2),
            "fault-record[8]: the thread's COM apartment: none — the thread never initialized COM"
        );
        assert_eq!(line(&text, 3), "fault-record[8]: in a job: yes; its limits were not read");
        assert_eq!(
            line(&text, 4),
            "fault-record[8]:   the next address 0x0000000000001234 is in no module: the walk ends here"
        );
        assert_eq!(
            line(&text, 5),
            "fault-record[8]: the symbol table's reading ran out of time: names may be missing"
        );
        assert_eq!(line(&text, 6), "fault-record[8]: module at 0x0000000140000000: C:\\kt\\kt.exe");
        assert_eq!(line(&text, 7), "fault-record[8]: end: 1 frames; 0 named; 0 ms");

        // the words of the memory, the job and the apartment
        let said = |access: Option<(Access, u64, Memory)>, apartment: Apartment, job: Job| {
            let mut h = bare;
            h.code = 0xC000_0005;
            h.access = access;
            h.apartment = apartment;
            h.job = job;
            let mut out = String::new();
            head(&mut out, &h).unwrap();
            let what = line(&out, 1);
            what.split_once(" in no module").expect("the place of the fault").1.to_string()
        };
        assert_eq!(
            said(
                Some((Access::Execute, 0x22, Memory::Committed(0x04))),
                Apartment::Mta { implicit: false },
                Job::None
            ),
            "; executing 0x0000000000000022, and that memory is committed (protection 0x04, read and write)"
        );
        assert_eq!(
            said(
                Some((Access::Write, 0x1000, Memory::Committed(0x77))),
                Apartment::Failed(0x8000_4005),
                Job::Unknown
            ),
            "; writing 0x0000000000001000, and that memory is committed (protection 0x77)"
        );
        assert_eq!(
            said(
                Some((Access::Read, 0x2000, Memory::Reserved)),
                Apartment::NotLoaded,
                Job::In(Some(0x8000))
            ),
            "; reading 0x0000000000002000, and that memory is reserved"
        );
        let h =
            Head { job: Job::In(Some(0x8000)), apartment: Apartment::Failed(0x8000_4005), ..bare };
        let mut out = String::new();
        head(&mut out, &h).unwrap();
        assert_eq!(
            line(&out, 2),
            "fault-record[8]: the thread's COM apartment: not known: CoGetApartmentType answered 0x80004005"
        );
        assert_eq!(
            line(&out, 3),
            "fault-record[8]: in a job: yes, limits 0x00008000, none of them named here"
        );

        // the identifiers of a Rust symbol: the hash of the legacy encoding and the pieces of a v0 disambiguator
        // are left out; a name without a number in it is not a Rust path
        fn path(symbol: &str) -> Vec<String> {
            let mut out = Vec::new();
            identifiers(symbol, &mut |ident: &str, _| out.push(ident.to_string()));
            out
        }
        assert_eq!(
            path("_ZN4cpal4host6wasapi6device14default_device17h0123456789abcdefE"),
            ["cpal", "host", "wasapi", "device", "default_device"]
        );
        assert_eq!(
            path(
                "_RNvNtNtCs8e5tR6g6cEc_3std6thread9lifecycle15spawn_uncheckedNCNvCsh4fU3WDof1m_8coff_exp19marker_function_xyz"
            ),
            ["std", "thread", "lifecycle", "spawn_unchecked", "coff_exp", "marker_function_xyz"]
        );
        assert_eq!(path("_RNCNvCs5Mn06MW9nB5_4test8run_test0B3_"), ["test", "run_test"]);
        assert_eq!(
            path(
                "_RINvCs5Mn06MW9nB5_4test28___rust_begin_short_backtraceINtNtNtCs5HRjMEpx6hz_4core6result6ResultuNtNtCsgpkF6qJvpxB_5alloc6string6StringEFEBQ_EB2_"
            ),
            [
                "test",
                "__rust_begin_short_backtrace",
                "core",
                "result",
                "Result",
                "alloc",
                "string",
                "String"
            ]
        );
        assert_eq!(
            path(
                "_RNSNvYNCINvNtNtCs8e5tR6g6cEc_3std6thread9lifecycle15spawn_uncheckedNCNvCs5Mn06MW9nB5_4test8run_tests_0uEs_0INtNtNtCs5HRjMEpx6hz_4core3ops8function6FnOnceuE9call_once6vtableB17_"
            ),
            [
                "std",
                "thread",
                "lifecycle",
                "spawn_unchecked",
                "test",
                "run_test",
                "core",
                "ops",
                "function",
                "FnOnce",
                "call_once",
                "vtable"
            ]
        );
        assert_eq!(path("main"), Vec::<String>::new());
        assert_eq!(path("kernel32.dll!GetProcAddress"), Vec::<String>::new());

        // what is recorded, and how it is called
        assert!(is_recorded(0xC000_0005) && is_recorded(0xC000_0409) && is_recorded(0xE06D_7363));
        assert!(
            !is_recorded(0x8000_0003)
                && !is_recorded(0x8000_0004)
                && !is_recorded(0x4001_0006)
                && !is_recorded(0)
        );
        assert_eq!(code_name(0xC000_0005), Some("access violation"));
        assert_eq!(code_name(0x1234_5678), None);
        assert_eq!(
            (Access::of(0), Access::of(1), Access::of(8), Access::of(5)),
            (Some(Access::Read), Some(Access::Write), Some(Access::Execute), None)
        );
        assert_eq!(protect_name(0x04), Some("read and write"));
        assert_eq!(protect_name(0x77), None);

        // the digits, and a cut never inside a character
        let mut digits = String::new();
        for (width, v) in [(8, 0xC000_0005u64), (16, 0x10), (2, 0x104), (16, u64::MAX)] {
            hex(&mut digits, width, v).unwrap();
            digits.push(' ');
        }
        assert_eq!(digits, "0xc0000005 0x0000000000000010 0x04 0xffffffffffffffff ");
        assert_eq!(cut_at_char("é".as_bytes(), 1), 0);
        assert_eq!(cut_at_char("aé".as_bytes(), 2), 1);
        assert_eq!(cut_at_char("ab".as_bytes(), 5), 2);
        assert_eq!(cut_at_char("日本".as_bytes(), 4), 3);
    }
}
