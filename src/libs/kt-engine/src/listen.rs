//! What an audio-reactive generator hears (gen-audio-reactive, F-TXT-011).
//!
//! The series of files live in a process registry keyed by the FILE: a media path as the project stores it
//! becomes one by the host's resolver ([`set_files`]), so a relative path of one project is never the
//! other's file of the same name (found-defects 978). The host fills it (kt-app's background job, the render
//! job and kt-cli before an export) and clears it when another project opens; what a render prepared is
//! kept while it runs ([`Prepared`]). The engine only reads it. `gen_sources` turns what a listening
//! generator HEARS (its event's `gen_source`, second-source-input) into its FEED ([`feed_for`]): the pieces of
//! series of the file events of that source — an audio event, or the events on an audio track named by id
//! or number — in the generator's material time. A composition instance gives no feed yet. The feed is part of `GenState`, so a series that arrives
//! or a moved piece retunes the source, and `src_rev` carries the feed's key (the disk keys).
//!
//! What is heard is the FILE at the event's plain material time: a warp, a reverse or the event's
//! effects are not followed (the owner's question Q55; the mix after effects is option (b)).

use std::collections::HashMap;
use std::sync::{Arc, OnceLock, RwLock};

use kt_model::shared::Events;
use kt_model::{ClipEvent, ClipKind, FeedPiece, GenFeed, LaneKind, MediaId, Project, Track};
use kt_time::Tick;
use kt_plugin_api::audio_series::AudioSeries;

/// Series kept at most; the oldest put goes first. A series is about 9 MB per hour of sound.
pub const MAX_SERIES: usize = 64;

#[derive(Default)]
struct Reg {
    by_path: HashMap<String, Arc<AudioSeries>>,
    order: Vec<String>,
    /// Files a render under way hears, and how many renders.
    held: HashMap<String, usize>,
}

type Files = Box<dyn Fn(&str) -> String + Send + Sync>;

fn files() -> &'static RwLock<Option<Files>> {
    static F: OnceLock<RwLock<Option<Files>>> = OnceLock::new();
    F.get_or_init(|| RwLock::new(None))
}

/// How the open project's media paths become files: told when it opens and when its place changes. An
/// absolute path is its own file, whatever the project.
pub fn set_files(f: impl Fn(&str) -> String + Send + Sync + 'static) {
    *files().write().unwrap() = Some(Box::new(f));
}

/// The registry's key of a media path.
fn file_of(path: &str) -> String {
    match &*files().read().unwrap() {
        Some(f) => f(path),
        None => path.to_string(),
    }
}

fn reg() -> &'static RwLock<Reg> {
    static R: OnceLock<RwLock<Reg>> = OnceLock::new();
    R.get_or_init(|| RwLock::new(Reg::default()))
}

/// Keep `series` as what `path` (a media path, or its file) sounds like.
pub fn put(path: &str, series: Arc<AudioSeries>) {
    let key = file_of(path);
    let mut r = reg().write().unwrap();
    if r.by_path.insert(key.clone(), series).is_none() {
        r.order.push(key);
    }
    while r.order.len() > MAX_SERIES {
        // the oldest nobody holds
        let Some(i) = r.order.iter().position(|k| !r.held.contains_key(k)) else { break };
        let old = r.order.remove(i);
        r.by_path.remove(&old);
    }
}

/// The series of `path`, if it is known.
pub fn get(path: &str) -> Option<Arc<AudioSeries>> {
    reg().read().unwrap().by_path.get(&file_of(path)).cloned()
}

/// Forget what `path` sounded like: another file lies there now, or it came back (found-defects 976).
pub fn forget(path: &str) {
    let key = file_of(path);
    let mut r = reg().write().unwrap();
    r.by_path.remove(&key);
    r.order.retain(|p| *p != key);
}

/// Forget every series (another project opened) but what a render under way hears.
pub fn clear() {
    let mut r = reg().write().unwrap();
    let Reg { by_path, order, held } = &mut *r;
    by_path.retain(|k, _| held.contains_key(k));
    order.retain(|k| held.contains_key(k));
}

/// What a render prepared ([`ensure`]): kept in the registry until this is dropped.
#[must_use = "the series are kept while this lives"]
pub struct Prepared(Vec<String>);

impl Drop for Prepared {
    fn drop(&mut self) {
        let mut r = reg().write().unwrap();
        for k in &self.0 {
            if let Some(n) = r.held.get_mut(k) {
                *n -= 1;
                if *n == 0 {
                    r.held.remove(k);
                }
            }
        }
    }
}

/// Whether a media path names a file (not a generator or a synthetic source).
fn is_file(path: &str) -> bool {
    !kt_model::is_pseudo_path(path)
}

/// The tracks of the reel `seq` (`None` — the root).
pub fn reel_tracks(project: &Project, seq: Option<MediaId>) -> &[Track] {
    match seq.and_then(|id| project.sequence(id)) {
        Some(s) => &s.tracks,
        None => &project.tracks,
    }
}

/// Which of `clips` the source `g` hears may be: an audio event (and the pieces a layer cut it into), or the
/// events on an audio row. `None` — it hears nothing (no source, an instance, a row or event that is gone).
fn heard_by(g: &ClipEvent, tracks: &[Track]) -> Option<impl Fn(&ClipEvent) -> bool> {
    use kt_model::sources::{Place, SourceOf};
    if !g.r#gen.as_ref().is_some_and(kt_model::GeneratorKind::listens) {
        return None;
    }
    let lane_of = |id: kt_model::TrackId| -> Option<u32> {
        let audio = tracks.iter().filter(|t| t.kind == LaneKind::Audio);
        audio.clone().position(|t| t.id == id).map(|i| i as u32)
    };
    let (event, lane) = match g.gen_source?.of {
        SourceOf::Event(id) => (Some(id), None),
        SourceOf::Track(id) => (None, Some(lane_of(id)?)),
        SourceOf::Place(Place::Number(n)) => (None, Some(n)),
        // above/below a picture event names no audio row; an instance's sound is a later stage
        SourceOf::Place(_) | SourceOf::Instance(_) => return None,
    };
    Some(move |a: &ClipEvent| match (event, lane) {
        (Some(id), _) => kt_model::same_clip(a.id, id),
        (_, Some(l)) => a.lane == l,
        _ => false,
    })
}

/// The FILE events a listening generator `g` hears among `clips` (its reel's clips, `tracks` its tracks): the
/// plain audio events of its source, overlapping it in time.
fn heard<'a, 'p>(
    clips: &'a Events<ClipEvent>,
    tracks: &[Track],
    g: &ClipEvent,
    media_path: &dyn Fn(MediaId) -> Option<&'p str>,
) -> Vec<(&'a ClipEvent, &'p str)> {
    let Some(hears) = heard_by(g, tracks) else { return Vec::new() };
    let (g0, g1) = (g.start.0, g.start.0 + g.duration.0);
    let mut out: Vec<(&'a ClipEvent, &'p str)> = clips
        .iter()
        .filter(|a| a.kind == ClipKind::Audio && hears(a) && a.r#gen.is_none() && !a.reversed)
        .filter(|a| a.start.0 < g1 && g0 < a.start.0 + a.duration.0)
        .filter_map(|a| media_path(a.media).filter(|p| is_file(p)).map(|p| (a, p)))
        .collect();
    out.sort_by_key(|(a, _)| (a.start, a.id));
    out
}

/// The feed of generator `g` among `clips`, with the series the registry knows; pieces whose series
/// is not known yet are silence. Overlapping events: the earlier one is heard.
pub fn feed_for<'p>(
    clips: &Events<ClipEvent>,
    tracks: &[Track],
    g: &ClipEvent,
    media_path: &dyn Fn(MediaId) -> Option<&'p str>,
) -> GenFeed {
    let mut pieces: Vec<FeedPiece> = Vec::new();
    let mut taken = i64::MIN;
    let base = g.source_in.0 - g.start.0;
    for (a, path) in heard(clips, tracks, g, media_path) {
        let lo = a.start.0.max(g.start.0).max(taken);
        let hi = (a.start.0 + a.duration.0).min(g.start.0 + g.duration.0);
        if lo >= hi {
            continue;
        }
        taken = hi;
        let Some(series) = get(path) else { continue };
        pieces.push(FeedPiece { from: Tick(lo + base), to: Tick(hi + base), offset: (a.source_in.0 - a.start.0) - base, series });
    }
    GenFeed(pieces)
}

/// Every file path a listening generator of `project` hears (the root and every reel), once each:
/// what the host computes series for.
pub fn heard_paths(project: &Project) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let path = |id: MediaId| project.media.iter().find(|m| m.id == id).map(|m| m.path.as_str());
    let mut reels: Vec<(&Events<ClipEvent>, &[Track])> = vec![(&project.clips, &project.tracks)];
    reels.extend(project.sequences.iter().map(|s| (&s.clips, s.tracks.as_slice())));
    for (clips, tracks) in reels {
        for g in clips.iter().filter(|c| c.r#gen.as_ref().is_some_and(kt_model::GeneratorKind::listens)) {
            for (_, p) in heard(clips, tracks, g, &path) {
                if !out.iter().any(|o| o == p) {
                    out.push(p.to_string());
                }
            }
        }
    }
    out
}

/// Compute and keep every series `project`'s listening generators hear and the registry lacks — what
/// a render does before its first frame, so its bytes never depend on whether a background job had
/// finished (invariant 11). `file` resolves a media path to the file to open, `open` opens a short-lived
/// source of the caller's own (invariant 5's offline door), `store` keeps and gives back series.
/// A file that does not open is heard as silence. What is heard stays known while the answer lives, whatever
/// project opens meanwhile.
pub fn ensure(
    project: &Project,
    file: &dyn Fn(&str) -> String,
    open: &dyn Fn(&str) -> Option<Box<dyn kt_media::MediaSource>>,
    mut store: Option<&mut dyn kt_media::listen::SeriesStore>,
    stop: &dyn Fn() -> bool,
) -> Prepared {
    let heard = heard_paths(project);
    let prepared = Prepared(heard.iter().map(|p| file_of(p)).collect());
    for k in &prepared.0 {
        *reg().write().unwrap().held.entry(k.clone()).or_default() += 1;
    }
    for key in heard {
        if get(&key).is_some() {
            continue;
        }
        let f = file(&key);
        let st = store.as_mut().map(|s| &mut **s as &mut dyn kt_media::listen::SeriesStore);
        if let Some(s) = kt_media::listen::series_for(std::path::Path::new(&f), st, || open(&f), stop) {
            put(&key, Arc::new(s));
        }
    }
    prepared
}
