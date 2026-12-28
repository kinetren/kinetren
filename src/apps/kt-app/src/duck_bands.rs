//! The bands of the auto-ducking (auto-ducking-by-role 3.1/3.2): the automatic gain of each
//! ducked track as a curve, computed ONCE per content key on the analysis lane, drawn as the
//! shaded band under the event's level line. At rest nothing runs: a job is asked only when a
//! drawn track's key moved (`kt_engine::ducking::band_key`), the cache answers the rest, and the
//! lane pauses while a player plays or an export runs (the scheduler's votes).
//!
//! One job at a time: the band renders the key mix (it opens the media), and several at once
//! would take the disk away from playback — the reel-preview service's own rule.

use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Mutex};

/// The curves' step: one value per audio burst (21.3 ms) from frame 0 of the covered range.
const STEP: i64 = kt_time::AUDIO_BURST_FRAMES as i64;
/// How many tracks' curves are held: the timeline shows a handful of ducked tracks; the rest
/// are recomputed when they come back (bounded, keyed by content — never a guess).
const KEEP: usize = 12;

/// What identifies a band beyond the content key: the covered length (an edit that grew past
/// the computed range needs the tail).
type BandId = (kt_model::TrackId, u64, i64);

type Done = Arc<Mutex<Vec<(BandId, Arc<[f32]>)>>>;

/// The curves of the ducked tracks, keyed by (track, band_key) — see `curve_of`.
pub(crate) struct Bands {
    cache: HashMap<BandId, Arc<[f32]>>,
    /// The order the entries landed, to evict past `KEEP` honestly (oldest first).
    order: Vec<BandId>,
    /// The project snapshots waiting with their ids (one job at a time).
    pending: VecDeque<(BandId, kt_model::Project, Option<std::path::PathBuf>)>,
    running: Option<BandId>,
    done: Done,
    /// The content key and the covered length per track, valid for one model revision.
    keys: HashMap<kt_model::TrackId, (u64, u64, i64)>,
}

impl Bands {
    pub(crate) fn new() -> Bands {
        Bands {
            cache: HashMap::new(),
            order: Vec::new(),
            pending: VecDeque::new(),
            running: None,
            done: Arc::new(Mutex::new(Vec::new())),
            keys: HashMap::new(),
        }
    }

    /// The band curve of the track's ducking: one value per burst from frame 0 over the covered
    /// length, when the analysis has landed.
    pub(crate) fn curve_of(&self, track: kt_model::TrackId) -> Option<Arc<[f32]>> {
        // the NEWEST curve of this track answers (between a key's move and the next landing the
        // previous curve still shows — never a gap)
        self.order
            .iter()
            .rev()
            .find(|(t, _, _)| *t == track)
            .and_then(|id| self.cache.get(id).cloned())
    }

    /// Whether an analysis job stands queued or running (the rest check reads it: at rest
    /// nothing runs, D8 — t3917).
    pub(crate) fn busy(&self) -> bool {
        self.running.is_some() || !self.pending.is_empty()
    }

    /// The content key and the covered length for the track, computed once per model
    /// revision (the walk is per track per edit, never per frame — builder-cost-guard).
    pub(crate) fn key_for(
        &mut self,
        doc: &kt_model::Project,
        track: kt_model::TrackId,
        rev: u64,
    ) -> (u64, i64) {
        if let Some((r, k, c)) = self.keys.get(&track)
            && *r == rev
        {
            return (*k, *c);
        }
        let k = kt_engine::ducking::band_key(doc, None, track);
        let c = kt_engine::export::project_range(doc).to_audio_frames();
        self.keys.insert(track, (rev, k, c));
        (k, c)
    }

    /// Ask the curve when it is missing: queues a job on the analysis lane. `covered` is the
    /// length the drawing needs (the project's edit length in frames). Answers whether a job
    /// was queued.
    pub(crate) fn ensure(
        &mut self,
        track: kt_model::TrackId,
        key: u64,
        covered: i64,
        p: &kt_model::Project,
        base: Option<&std::path::Path>,
    ) -> bool {
        if key == 0 {
            return false;
        }
        let id: BandId = (track, key, covered);
        if self.cache.contains_key(&id)
            || self.pending.iter().any(|(i, _, _)| *i == id)
            || self.running.as_ref() == Some(&id)
        {
            return false;
        }
        self.pending.push_back((id, p.clone(), base.map(|b| b.to_path_buf())));
        // THE HARNESS SEAM (set_media_grace's class): the kittest steps frames but asserts the
        // CONSEQUENCE — the curve — within its own bounded loop; a real background job under a
        // full-workspace load misses it (the row-1466 class). The product path stays the lane.
        #[cfg(test)]
        {
            // the seam does not queue: the push above is taken back, or the frame's pump
            // would spawn a REAL job on the lane in every harness test (t3917's red)
            let queued = self.pending.pop_back();
            debug_assert!(queued.as_ref().map(|(i, _, _)| i) == Some(&id));
            let (sources, _missing) = crate::program_ui::open_heard(p, base);
            let curve: Arc<[f32]> = kt_engine::ducking::band_curve_open(p, None, track, sources, 0..covered, STEP).into();
            if std::env::var("KT_BAND_DEBUG").is_ok() {
                let (mn, mx) = curve.iter().fold((f32::MAX, f32::MIN), |(a, b), v| (a.min(*v), b.max(*v)));
                eprintln!("band: len={} min={mn} max={mx} covered={covered} key_events={}", curve.len(), p.clips.len());
            }
            self.cache.insert(id, curve);
            self.order.push(id);
            return false;
        }
        #[allow(unreachable_code)]
        {
            true
        }
    }

    /// Start the next queued job (the lane pauses while a player plays or an export runs — its
    /// class — so the wait is the scheduler's, not ours), and land the finished curves into the
    /// cache. Answers whether anything changed (the caller asks for a frame when it did).
    pub(crate) fn pump(&mut self) -> bool {
        let mut any = false;
        {
            let mut done = self.done.lock().unwrap();
            for (id, curve) in done.drain(..) {
                self.cache.insert(id, curve);
                self.order.push(id);
                while self.order.len() > KEEP {
                    let old = self.order.remove(0);
                    self.cache.remove(&old);
                }
                if self.running.as_ref() == Some(&id) {
                    self.running = None;
                }
                any = true;
            }
        }
        if self.running.is_some()
            && let Some((id, p, base)) = self.pending.pop_front()
        {
            // the head of the queue waits: one job at a time (the media opens on the job's thread)
            self.pending.push_front((id, p, base));
            return any;
        }
        if let Some((id, p, base)) = self.pending.pop_front() {
            self.running = Some(id);
            let done = self.done.clone();
            let job = move |_ctl: crate::bg::BgCtl, _send: crate::bg::BgSend<f32>| {
                // the media opens here, on the job's thread, as the render dialog's does
                let (sources, _missing) = crate::program_ui::open_heard(&p, base.as_deref());
                let curve: Arc<[f32]> = kt_engine::ducking::band_curve_open(
                    &p, None, id.0, sources, 0..id.2, STEP,
                )
                .into();
                done.lock().unwrap().push((id, curve));
            };
            crate::bg::BgJob::on_lane(band_lane(), job);
            any = true;
        }
        any
    }
}

/// The bands' lane: background (the analysis class) — a band that waits for playback costs
/// nothing: the edit lands and the computation happens when the play stops, as the leveling does.
pub(crate) fn band_lane() -> &'static kt_time::sched::LaneRef {
    static L: std::sync::OnceLock<kt_time::sched::LaneRef> = std::sync::OnceLock::new();
    L.get_or_init(|| kt_time::sched::Lane::open("duck-bands", kt_time::sched::Class::Background))
}
