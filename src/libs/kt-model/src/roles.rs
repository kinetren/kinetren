//! Roles and auto-ducking (auto-ducking-by-role, D1–D3, D9): a role is a label a person puts on
//! a THING — an event of any kind, a track, a range marker, a named area — never a property of a
//! kind (the owner's E1: no rule keyed to an event kind; E2: "только помеченное" is the
//! minimum). The rules read the SPANS of what is marked (`role_spans`, merged where closer than
//! `2 × fade`); the content rule's key is a SET of tracks and roles (D2); a key cycle is refused
//! at write time, by name (D2, t3914).
//!
//! The ground this builds on: the R.65 compressor keeps its own key (a slot's source,
//! `project::sidechain_keys`) — `Ducking` is the track-level device that solves the same
//! compressor's rows in closed form (D1) and carries the sections; `MarkerKind::Section` already
//! carries a range marker's role (marker-kinds landed it ahead of this change).

use serde::{Deserialize, Serialize};

use crate::project::{ClipEvent, LaneKind, Project, Track, TrackId};
use kt_time::{Tick, TickRange};

/// The built-in roles (D3). A person adds roles of his own with a name and a colour
/// (`Project.roles`), and the rules list roles, so a "Chapter" or "Sponsor" role works as Title
/// does. A role's identity is its name.
pub const ROLE_DIALOGUE: &str = "Dialogue";
pub const ROLE_MUSIC: &str = "Music";
pub const ROLE_EFFECTS: &str = "Effects";
pub const ROLE_AMBIENCE: &str = "Ambience";
/// The default roles of a "during titles" rule (D3).
pub const ROLE_TITLE: &str = "Title";

pub const BUILTIN_ROLES: [&str; 5] = [ROLE_DIALOGUE, ROLE_MUSIC, ROLE_EFFECTS, ROLE_AMBIENCE, ROLE_TITLE];

/// The floor of the content rule's reduction in dB (D1: "0…−60, −∞"): at or below it the
/// background is exact silence, as an event's gain at `EVENT_GAIN_FLOOR_DB` is.
pub const REDUCE_FLOOR_DB: f64 = -60.0;
/// The ceiling of a "raise by" rule in dB (D1: 0…+12).
pub const RAISE_CEIL_DB: f64 = 12.0;

/// One of the person's own roles with its colour (D3, FCP's custom roles). The palette lives on
/// the document (`Project.roles`); a role on a thing is its NAME, so a palette entry may come
/// and go without moving what is marked.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RoleDef {
    pub name: String,
    /// The colour the strip and the chips draw — RGB hex, as a marker's `color`.
    pub color: String,
}

/// Auto-ducking of a background audio track (D1): two rules in the person's terms.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Ducking {
    /// During content: the track goes down by `reduce_db` under the key's sound and comes back
    /// in the pauses (D2). Realised by the R.65 compressor on the track's stage, its rows solved
    /// in closed form.
    pub content: ContentRule,
    /// During the spans of the marked roles: raise, mute, leave (D1); several rules may stand on
    /// one track (D3: Title +6 dB, Sponsor −∞). Empty — the track is left during titles.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub titles: Vec<TitleRule>,
}

impl Default for Ducking {
    /// The defaults of D1: −12 dB, a 250 ms fade, an empty key, no title rules — nothing is
    /// guessed (D9: the person picks the action; the UI offers Raise +6 over the Title spans as
    /// the first row's shape).
    fn default() -> Self {
        Ducking { content: ContentRule::default(), titles: Vec::new() }
    }
}

impl Ducking {
    /// Whether every value is inside its range (`check_on` refuses the command, the reader has
    /// already refused the file by the version).
    pub fn valid(&self) -> bool {
        self.content.valid() && self.titles.iter().all(TitleRule::valid)
    }
}

/// The "during content" rule (D1).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ContentRule {
    /// 0…`REDUCE_FLOOR_DB` (−60 = exact silence); the default −12.
    pub reduce_db: f64,
    /// The come-back fade in ms; the default 250 (the compressor's attack = fade/4, release =
    /// fade — the engine's closed form, D1).
    pub fade_ms: u32,
    /// The key: the events of the ticked tracks and of the ticked roles, the keyed track
    /// excluded (D2).
    pub key: KeySet,
}

impl Default for ContentRule {
    fn default() -> Self {
        ContentRule { reduce_db: -12.0, fade_ms: 250, key: KeySet::default() }
    }
}

impl ContentRule {
    pub fn valid(&self) -> bool {
        (REDUCE_FLOOR_DB..=0.0).contains(&self.reduce_db)
    }
}

/// The key of the content rule (D2): several tracks and/or roles. The design's
/// `SidechainKey::Set { tracks, roles }` — on today's tree the chain keys are a slot's SOURCE
/// (second-source-input), so the set is this struct of its own, not a `SidechainKey` enum.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct KeySet {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tracks: Vec<TrackId>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub roles: Vec<String>,
}

impl KeySet {
    /// Whether the set names anything at all (an empty key keys on nothing).
    pub fn is_empty(&self) -> bool {
        self.tracks.is_empty() && self.roles.is_empty()
    }
}

/// One "during the marked spans" rule (D1, D3).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TitleRule {
    /// The roles whose spans this rule acts over; the default list is `[Title]` (D3).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub roles: Vec<String>,
    /// What the background does inside the spans.
    pub rule: TitleAction,
    /// The fade in ms, centred on each span edge; the default 400.
    pub fade_ms: u32,
}

impl TitleRule {
    /// The shape the Auto-ducking section's "During titles" row starts from (D1/D3: the default
    /// roles Title, the amount +6, the fade 400; the ACTION is the person's pick — the model's
    /// default stays `Leave`, nothing is guessed).
    pub fn titled() -> TitleRule {
        TitleRule { roles: vec![ROLE_TITLE.to_string()], rule: TitleAction::Leave, fade_ms: 400 }
    }

    pub fn valid(&self) -> bool {
        match self.rule {
            TitleAction::Raise(db) => (0.0..=RAISE_CEIL_DB).contains(&db),
            _ => true,
        }
    }
}

/// What the background does inside the spans (D1). `OnlyIn` is the sting track's "only during":
/// unmuted inside the spans, muted outside — the same envelope inverted.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TitleAction {
    /// Raise by N dB (0…+12; the suggested default +6).
    Raise(f64),
    /// Silence the background inside the spans.
    Mute,
    /// Nothing.
    Leave,
    /// Play ONLY inside the spans (the owner's "размут заголовочного звука").
    OnlyIn,
}

/// The role an event plays under (D9.1): its own, else its track's — every event on a track now
/// and later carries the track's role unless it has its own.
pub fn effective_role(p: &Project, c: &ClipEvent) -> Option<String> {
    if c.role.is_some() {
        return c.role.clone();
    }
    let (kind, lane) = crate::project::lane_key(c);
    p.track_at(kind, lane).and_then(|t| t.role.clone())
}

/// The role an event plays under, of PARTS (the engine builds a reel's ducking from the
/// reel's own scope: the resolved clips, the reel's tracks, markers and areas — one rule,
/// two doors, with [`marked_spans`], never a second copy).
pub fn effective_role_of(tracks: &[Track], c: &ClipEvent) -> Option<String> {
    if c.role.is_some() {
        return c.role.clone();
    }
    let (kind, lane) = crate::project::lane_key(c);
    crate::project::track_index(tracks, kind, lane)
        .and_then(|i| tracks.get(i))
        .and_then(|t| t.role.clone())
}

/// The things the person marked with `role`, as (start, end) spans (D3): an event's span (its
/// picture or its sound, whichever it has — the event's own `start`+`duration`), a marked
/// track's events' spans, a range marker's or an area's own span. A point marker has no span.
/// Nothing is inferred from what a thing IS: an unmarked text on screen is not a section, a
/// marked audio sting is one. The one walk both doors use: the working view
/// ([`marked_spans`]) and the engine's reel scope (auto-ducking-by-role 2.2).
pub fn spans_of(
    clips: &crate::shared::Events<ClipEvent>,
    tracks: &[Track],
    markers: &[crate::Marker],
    areas: &[crate::MarkedArea],
    role: &str,
) -> Vec<TickRange> {
    let mut out: Vec<TickRange> = Vec::new();
    let mut push = |start: Tick, dur: Tick| {
        if dur.0 > 0 {
            out.push(TickRange::new(start, start + dur));
        }
    };
    // an event answers with its EFFECTIVE role (its own, else its track's) — a marked track's
    // events' spans come through the same door (D9.1)
    for c in clips.iter() {
        if effective_role_of(tracks, c).as_deref() == Some(role) {
            push(c.start, c.duration);
        }
    }
    for m in markers {
        if let crate::MarkerKind::Section { role: r } = &m.kind
            && r == role
        {
            push(m.t, m.duration);
        }
    }
    for a in areas {
        if a.role.as_deref() == Some(role) {
            push(a.start, a.duration);
        }
    }
    out.sort_by_key(|r| (r.start.0, r.end.0));
    out
}

/// The things the person marked with `role` in the working view — the [`spans_of`] walk over
/// `p`'s own parts.
pub fn marked_spans(p: &Project, role: &str) -> Vec<TickRange> {
    spans_of(&p.clips, &p.tracks, &p.markers, &p.areas, role)
}

/// How many things in the working view carry `role` as their own (D9.5: the section lists each
/// role with the count of marked things; the events of a marked track are not counted — the
/// track is the one thing the person marked).
pub fn marked_count(p: &Project, role: &str) -> usize {
    let clips = p.clips.iter().filter(|c| c.role.as_deref() == Some(role)).count();
    let tracks = p.tracks.iter().filter(|t| t.role.as_deref() == Some(role)).count();
    let markers = p
        .markers
        .iter()
        .filter(|m| matches!(&m.kind, crate::MarkerKind::Section { role: r } if r == role))
        .count();
    let areas = p.areas.iter().filter(|a| a.role.as_deref() == Some(role)).count();
    clips + tracks + markers + areas
}

/// Merged where closer than `gap` (D3: the caller passes `2 × fade`): two sections whose fades
/// would overlap are one section. Sorted in, kept sorted, ends exclusive.
pub fn merge_spans(mut spans: Vec<TickRange>, gap: Tick) -> Vec<TickRange> {
    spans.sort_by_key(|r| (r.start.0, r.end.0));
    let mut out: Vec<TickRange> = Vec::with_capacity(spans.len());
    for r in spans {
        match out.last_mut() {
            Some(last) if r.start.0 - last.end.0 < gap.0 => {
                if r.end.0 > last.end.0 {
                    last.end = r.end;
                }
            }
            _ => out.push(r),
        }
    }
    out
}

/// The union of the spans of everything marked `role` in the working view, merged where closer
/// than `2 × fade` (D3). One-off callers ask this; a pass that asks per role per window builds
/// the `RoleSpans` index once instead.
pub fn role_spans(p: &Project, role: &str, fade: Tick) -> Vec<TickRange> {
    merge_spans(marked_spans(p, role), Tick(fade.0.saturating_mul(2)))
}

/// The spans of every role of the working view, laid out once (D3: "indexed per revision"): the
/// consumers — the band, the envelope, the strips — build it when the revision moves and ask per
/// role after that. The cache at the consumer keys by the model's `(instance(), revision())`.
pub struct RoleSpans {
    by_role: std::collections::BTreeMap<String, Vec<TickRange>>,
}

impl RoleSpans {
    pub fn of(p: &Project) -> RoleSpans {
        let mut roles: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
        for c in p.clips.iter() {
            if let Some(r) = &c.role {
                roles.insert(r.clone());
            }
        }
        for t in &p.tracks {
            if let Some(r) = &t.role {
                roles.insert(r.clone());
            }
        }
        for m in &p.markers {
            if let crate::MarkerKind::Section { role } = &m.kind {
                roles.insert(role.clone());
            }
        }
        for a in &p.areas {
            if let Some(r) = &a.role {
                roles.insert(r.clone());
            }
        }
        let by_role = roles
            .into_iter()
            .map(|r| {
                let spans = marked_spans(p, &r);
                (r, spans)
            })
            .collect();
        RoleSpans { by_role }
    }

    /// The union of the spans of everything marked `role`, merged where closer than `2 × fade`.
    pub fn spans(&self, role: &str, fade: Tick) -> Vec<TickRange> {
        let gap = Tick(fade.0.saturating_mul(2));
        self.by_role
            .get(role)
            .map(|raw| merge_spans(raw.clone(), gap))
            .unwrap_or_default()
    }

    /// The roles that have at least one span.
    pub fn roles(&self) -> impl Iterator<Item = &str> {
        self.by_role.keys().map(|s| s.as_str())
    }
}

/// Whether the ducking key of `target` closes a cycle (D2: "Cycles refused by name"). An edge is
/// "this track's key hears that track's events": a listed key track, or a track whose events
/// effectively carry one of the key roles (their own, or the track's own role — all of its
/// events carry it). The answer names the target, as `CommandError::SidechainCycle` carries it.
pub fn ducking_cycle(p: &Project, target: TrackId, key: &KeySet) -> Option<TrackId> {
    let holders = |key: &KeySet| -> Vec<TrackId> {
        let mut out: Vec<TrackId> = Vec::new();
        let push = |id: TrackId, out: &mut Vec<TrackId>| {
            if !out.contains(&id) {
                out.push(id);
            }
        };
        for id in &key.tracks {
            push(*id, &mut out);
        }
        for role in &key.roles {
            // a marked track answers as a whole (all of its events carry the role, D9.1)
            for t in p.tracks.iter().filter(|t| t.role.as_deref() == Some(role.as_str())) {
                push(t.id, &mut out);
            }
            // and an event with its own role makes its TRACK a holder: the key hears its sound
            for c in p.clips.iter().filter(|c| c.role.as_deref() == Some(role.as_str())) {
                let (kind, lane) = crate::project::lane_key(c);
                if let Some(t) = p.track_at(kind, lane) {
                    push(t.id, &mut out);
                }
            }
        }
        // the target among the holders IS the cycle (t3914: keys on itself through a role its
        // own events carry) — the walk below answers it on the first pop
        out
    };
    let mut seen: Vec<TrackId> = Vec::new();
    let mut stack = holders(key);
    while let Some(id) = stack.pop() {
        if id == target {
            return Some(target);
        }
        if seen.contains(&id) {
            continue;
        }
        seen.push(id);
        if let Some(t) = p.track(id)
            && let Some(d) = &t.ducking
        {
            stack.extend(holders(&d.content.key));
        }
    }
    None
}

/// Whether a track may take `Ducking` at all (D1: on an audio track).
pub fn ducking_track_ok(t: &Track) -> bool {
    t.kind == LaneKind::Audio
}
