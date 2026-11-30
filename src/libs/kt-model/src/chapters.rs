//! The chapters of a range (chapters-from-markers, the owner's Q89 a "Chapter" kind of marker): the Chapter markers of the
//! root timeline as the list the file carries and the text a YouTube description takes. One list for the render
//! window, the clipboard, the muxer and kt-cli (rule 17); the list is never changed to satisfy a rule (rule 20).

use crate::project::{MarkerKind, Project};
use kt_time::Tick;

/// One chapter, its times from the range's start.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Chapter {
    pub start: Tick,
    pub end: Tick,
    pub title: String,
    /// The tick of its marker on the timeline (a click goes there).
    pub marker: Tick,
}

/// A break of YouTube's rules, named with its chapter and the time the description writes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Finding {
    /// No chapter marker at or before the range's start: the list starts at `first` seconds.
    NoChapterAtStart { first: u64 },
    /// Fewer than three chapters.
    TooFew(usize),
    /// A chapter shorter than ten seconds as written.
    TooShort { title: String, at: u64, secs: u64 },
    /// A chapter whose marker has no name: titled "Chapter n".
    Untitled { n: usize, at: u64 },
}

/// A range's chapters and the breaks of the rules.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ChapterList {
    pub items: Vec<Chapter>,
    pub findings: Vec<Finding>,
    /// The range's length: an hour or more writes `h:mm:ss`.
    pub len: Tick,
}

/// YouTube's rules for description chapters, one table with their source: when the site changes them, this changes.
pub struct Rules {
    pub source: &'static str,
    pub read: &'static str,
    /// The first chapter starts at 00:00.
    pub first_at_zero: bool,
    pub min_chapters: usize,
    pub min_secs: u64,
}

pub const YOUTUBE_RULES: Rules = Rules {
    source: "https://support.google.com/youtube/answer/9884579",
    read: "2026-11-20",
    first_at_zero: true,
    min_chapters: 3,
    min_secs: 10,
};

const SEC: i64 = 90_000;

/// The title of an unnamed chapter: its place, 1-based.
pub fn untitled(n: usize) -> String {
    format!("Chapter {n}")
}

/// The chapters of `[r0, r1)` from the root timeline's Chapter markers: the last one at or before `r0` opens the list
/// at zero, those inside follow shifted by `r0`, those at or after `r1` are dropped; each ends where the next begins.
pub fn list(project: &Project, r0: Tick, r1: Tick) -> ChapterList {
    let r1 = r1.max(r0);
    let mut marks: Vec<(Tick, &str)> =
        project.markers.iter().filter(|m| m.kind == MarkerKind::Chapter).map(|m| (m.t, m.name.as_str())).collect();
    marks.sort_by_key(|m| m.0);
    let opening = marks.iter().rposition(|m| m.0 <= r0);
    let mut items = Vec::new();
    if let Some(i) = opening {
        items.push((Tick::ZERO, marks[i]));
    }
    for m in marks.iter().filter(|m| m.0 > r0 && m.0 < r1) {
        items.push((Tick(m.0.0 - r0.0), *m));
    }
    let len = Tick(r1.0 - r0.0);
    let mut out = ChapterList { len, ..Default::default() };
    for (k, (start, (marker, name))) in items.iter().enumerate() {
        let end = items.get(k + 1).map_or(len, |n| n.0);
        let title = if name.trim().is_empty() {
            out.findings.push(Finding::Untitled { n: k + 1, at: secs(*start) });
            untitled(k + 1)
        } else {
            name.to_string()
        };
        out.items.push(Chapter { start: *start, end, title, marker: *marker });
    }
    out.findings.extend(rule_findings(&out));
    out
}

/// Whole seconds as the description writes them (floored).
fn secs(t: Tick) -> u64 {
    (t.0.max(0) / SEC) as u64
}

/// The rules checked on the written seconds (what the site sees).
fn rule_findings(l: &ChapterList) -> Vec<Finding> {
    let r = &YOUTUBE_RULES;
    let mut out = Vec::new();
    if l.items.is_empty() {
        return out;
    }
    if r.first_at_zero && l.items[0].start > Tick::ZERO {
        out.push(Finding::NoChapterAtStart { first: secs(l.items[0].start) });
    }
    if l.items.len() < r.min_chapters {
        out.push(Finding::TooFew(l.items.len()));
    }
    for (k, c) in l.items.iter().enumerate() {
        let from = secs(c.start);
        let to = l.items.get(k + 1).map_or(secs(l.len), |n| secs(n.start));
        let n = to.saturating_sub(from);
        if n < r.min_secs {
            out.push(Finding::TooShort { title: c.title.clone(), at: from, secs: n });
        }
    }
    out
}

/// A time as the description writes it: `mm:ss`, or `h:mm:ss` on every line of a range an hour or longer.
pub fn stamp(secs: u64, long: bool) -> String {
    if long {
        format!("{}:{:02}:{:02}", secs / 3600, secs / 60 % 60, secs % 60)
    } else {
        format!("{:02}:{:02}", secs / 60, secs % 60)
    }
}

/// Whether the list writes hours.
pub fn long(l: &ChapterList) -> bool {
    l.len.0 >= 3600 * SEC
}

/// The YouTube description form: one line per chapter, `"<time> <title>"`, LF ends.
pub fn youtube_text(l: &ChapterList) -> String {
    let long = long(l);
    let mut s = String::new();
    for c in &l.items {
        s.push_str(&stamp(secs(c.start), long));
        s.push(' ');
        s.push_str(&c.title);
        s.push('\n');
    }
    s
}

/// A finding as one English line (kt-cli; the interface words its own): the chapter and the time named.
pub fn describe(f: &Finding, long: bool) -> String {
    match f {
        Finding::NoChapterAtStart { first } => format!("no chapter at {}: the first starts at {}", stamp(0, long), stamp(*first, long)),
        Finding::TooFew(n) => format!("{n} chapter(s): YouTube needs at least {}", YOUTUBE_RULES.min_chapters),
        Finding::TooShort { title, at, secs } => {
            format!("{} {title} — {secs} s, YouTube needs {} s", stamp(*at, long), YOUTUBE_RULES.min_secs)
        }
        Finding::Untitled { n, at } => format!("{} the chapter has no name: written as \"{}\"", stamp(*at, long), untitled(*n)),
    }
}
