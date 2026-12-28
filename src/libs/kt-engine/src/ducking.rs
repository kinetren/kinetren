//! Auto-ducking (auto-ducking-by-role, D1/D2/D5): the closed-form mapping of the content rule
//! onto the R.65 compressor's rows, the title envelopes G(t) as a pure function of the spans,
//! the key-set resolution over a reel's own scope, and the offline band (2.4) — the automatic
//! gain as a curve that matches what is heard within 0.5 dB. The render side rides the track
//! stage (`audio.rs`); both read THIS mapping, so the band and the mix agree.
//!
//! The ground: the compressor's law is `gr = over × (1 − 1/ratio)` with `over = env_db − thr`
//! (the R.47 node, keyed by the slot's source since R.65); its passport clamps the threshold to
//! [−60, 0] dB and the ratio to [1, 20].

use kt_model::roles::{effective_role_of, spans_of};
use kt_model::{ClipEvent, Ducking, MarkedArea, Marker, MediaId, Project, TitleAction, Track, TrackId};
use kt_time::{Tick, TickRange};
use std::ops::Range;

/// The sensitivity: the key level (dBFS) at which the duck is exactly the DEPTH (D1). Fixed at
/// −20 while the passport can express the mapping; the deepest ducks (past −40 dB) raise it,
/// since even ratio 20 at a −60 dB threshold cannot reach them from −20 dBFS.
pub fn sensitivity(depth: f64) -> f64 {
    if depth <= 40.0 {
        -20.0
    } else {
        depth * 20.0 / 19.0 - 60.0
    }
}

/// The closed form (D1): the R.65 compressor's rows so that a key whose envelope stands at the
/// [`sensitivity`] level gives exactly `reduce_db` of reduction (the model holds it NEGATIVE,
/// 0…−60 — the depth is its absolute value); attack = fade/4, release = fade. Returns
/// (threshold_db, ratio, attack_ms, release_ms, sensitivity_db). The passport clamps are
/// respected, so the node applies them without a second correction.
pub fn rows(reduce_db: f64, fade_ms: u32) -> (f64, f64, f32, f32, f64) {
    let depth = -reduce_db; // −12 dB set → a depth of 12
    let s0 = sensitivity(depth);
    // a third of the depth again above the sensitivity: with ratio 4 the law gives exactly the
    // depth; the threshold sinks with it until the passport floor eats the drive — from there
    // the ratio solves the rest, and past ratio 20 the sensitivity rises
    let thr = (s0 - depth * 4.0 / 3.0).clamp(-60.0, 0.0);
    let over = s0 - thr;
    let (thr, ratio, s) = if over > depth {
        (thr, 1.0 / (1.0 - depth / over), s0)
    } else {
        let s = depth * 20.0 / 19.0 - 60.0;
        (-60.0, 20.0, s)
    };
    let attack = (fade_ms as f64 / 4.0).clamp(0.1, 250.0) as f32;
    let release = (fade_ms as f64).clamp(5.0, 2000.0) as f32;
    (thr, ratio, attack, release, s)
}

/// The solved compressor as a slot (the stage's synthetic device, `audio.rs`): the person's
/// chain stays theirs — the duck rides LAST on the stage, its rows not theirs to edit. `None`
/// when the built-in kernel is not installed (a host that shipped no plugins): the stage then
/// runs un-ducked, and the trace says so once.
pub fn duck_slot(reduce_db: f64, fade_ms: u32) -> Option<kt_model::FxInstance> {
    let (thr, ratio, attack, release, _) = rows(reduce_db, fade_ms);
    kt_model::FxInstance::plugin_with("compressor", &[thr, ratio, attack as f64, release as f64, 0.0])
}

/// The frames the duck's envelope needs to sit at its f32 fixed point before a compared span:
/// the attack regime's convergence count (the steady-key seek of t3911). A decay into silence
/// settles in the release's own long tail — the byte-for-byte seek contract is proven where the
/// key has been steady for this window.
pub fn settle_frames(fade_ms: u32) -> i64 {
    let attack = (fade_ms as f64 / 4.0).clamp(0.1, 250.0);
    let frames = (attack / 1000.0 * 48_000.0).max(1.0);
    ((17.0 + frames.ln()) * frames).ceil() as i64
}

/// The key mix's SOURCES over a reel's scope (D2): the lane of every listed key track and the
/// single audio events whose effective role is in the list — the keyed track's own lane
/// excluded (a track keying on itself through a role is refused at write; a build trusts the
/// model and skips what is left). Canonical order: the tracks in the rule's order, then the
/// role events by clip id — the sum order is the build's, and determinism rests on it.
pub fn key_sources(
    clips: &kt_model::shared::Events<ClipEvent>,
    tracks: &[Track],
    duck: &Ducking,
    target: TrackId,
) -> Vec<(TrackId, u32, Option<kt_model::ClipId>)> {
    let mut out: Vec<(TrackId, u32, Option<kt_model::ClipId>)> = Vec::new();
    let push = |id: TrackId, lane: u32, only: Option<kt_model::ClipId>, out: &mut Vec<_>| {
        if id != target && !out.iter().any(|(i, _, o)| *i == id && *o == only) {
            out.push((id, lane, only));
        }
    };
    for id in &duck.content.key.tracks {
        if let Some(i) = tracks.iter().position(|t| t.id == *id) {
            let lane = tracks.iter().filter(|t| t.kind == kt_model::LaneKind::Audio).position(|t| t.id == *id).unwrap_or(i) as u32;
            push(*id, lane, None, &mut out);
        }
    }
    for role in &duck.content.key.roles {
        let mut events: Vec<kt_model::ClipId> = clips
            .iter()
            .filter(|c| c.kind == kt_model::ClipKind::Audio && effective_role_of(tracks, c).as_deref() == Some(role.as_str()))
            .map(|c| c.id)
            .collect();
        events.sort();
        events.dedup();
        for id in events {
            if let Some(c) = clips.iter().find(|c| c.id == id) {
                push(target_of(tracks, c), c.lane, Some(id), &mut out);
            }
        }
    }
    out
}

/// The lane's track (the rank among the audio rows), for the exclusion of the keyed track.
fn target_of(tracks: &[Track], c: &ClipEvent) -> TrackId {
    let (kind, lane) = kt_model::project::lane_key(c);
    kt_model::project::track_index(tracks, kind, lane).and_then(|i| tracks.get(i)).map(|t| t.id).unwrap_or(TrackId(0))
}

/// The title rules with their spans over the reel's scope: the union of the spans of every role
/// of the rule, merged where closer than `2 × fade` (D3 — the fades would overlap into one
/// section).
pub fn title_spans(
    p: &Project,
    seq: Option<MediaId>,
    clips: &kt_model::shared::Events<ClipEvent>,
    tracks: &[Track],
    duck: &Ducking,
) -> Vec<(Vec<TickRange>, TitleAction, i64)> {
    let (markers, areas): (&[Marker], &[MarkedArea]) = match seq.and_then(|id| p.sequence(id)) {
        Some(s) => (&s.markers, &s.areas),
        None => (&p.markers, &p.areas),
    };
    let mut out = Vec::new();
    for rule in &duck.titles {
        let fade = tick_fade(rule.fade_ms);
        let mut raw: Vec<TickRange> = Vec::new();
        for role in &rule.roles {
            raw.extend(spans_of(clips, tracks, markers, areas, role));
        }
        out.push((kt_model::roles::merge_spans(raw, Tick(fade.0 * 2)), rule.rule.clone(), fade.0));
    }
    out
}

/// The fade in ticks (the model holds ticks; a rule's fade is ms — one conversion, here).
pub fn tick_fade(fade_ms: u32) -> Tick {
    Tick(((fade_ms as i64) * 90_000 / 1000).max(0))
}

/// The frames of a ms count.
pub fn frames_of_ms(ms: u32) -> i64 {
    ((ms as i64) * 48).max(0)
}

/// One rule's gain at the frame `f` (frames from the timeline zero): the effect inside the
/// spans, the fades of `fade` ticks centred on each span edge, linear in GAIN (a fade is a
/// ramp of the level, as the level line's drags are). `Leave` is not here: no rule, no gain.
pub fn rule_gain(spans: &[TickRange], action: &TitleAction, fade: i64, f: i64) -> f32 {
    let t = f * 15 / 8; // ticks (48000 Hz → 90 kHz, exact 15/8)
    let (inside, outside) = match action {
        TitleAction::Raise(db) => (10f64.powf(*db / 20.0), 1.0),
        TitleAction::Mute => (0.0, 1.0),
        TitleAction::Leave => return 1.0,
        TitleAction::OnlyIn => (1.0, 0.0),
    };
    for span in spans {
        let (a, b) = (span.start.0, span.end.0);
        if t < a - fade / 2 || t >= b + fade / 2 {
            continue;
        }
        if t >= a + fade / 2 && t < b - fade / 2 {
            return inside as f32;
        }
        // a fade zone: the half-fade before `a` rises outside→inside, the one before `b` falls
        let g = if t < a + fade / 2 {
            let k = (t - (a - fade / 2)) as f64 / fade.max(1) as f64;
            outside + (inside - outside) * k
        } else {
            let k = (t - (b - fade / 2)) as f64 / fade.max(1) as f64;
            inside + (outside - inside) * k
        };
        return g as f32;
    }
    outside as f32
}

/// The product of the title rules per frame of the window: one rule may raise and another mute
/// a different role's spans (D3) — the gains multiply.
pub fn titles_gain(titles: &[(Vec<TickRange>, TitleAction, i64)], frame0: i64, frames: i64, out: &mut [f32]) {
    for (i, slot) in out.iter_mut().enumerate().take(frames as usize) {
        let mut g = 1.0f32;
        for (spans, action, fade) in titles {
            g *= rule_gain(spans, action, *fade, frame0 + i as i64);
            if g == 0.0 {
                break;
            }
        }
        *slot = g;
    }
}

/// The band from OPENED sources (the analysis lane's): the fetcher is raised the same way the
/// export raises its own — the media plus the generators — so the band hears exactly what a
/// render of the project hears.
pub fn band_curve_open(
    p: &Project,
    seq: Option<MediaId>,
    track: TrackId,
    sources: Vec<(MediaId, Box<dyn kt_media::MediaSource>)>,
    range: Range<i64>,
    step: i64,
) -> Vec<f32> {
    let mut fetcher = crate::fetch::DirectFetcher::new(None);
    for (id, s) in sources {
        fetcher.add_source(id, s);
    }
    for (addr, state) in crate::gen_sources(p) {
        fetcher.add_source(addr, kt_media::factory::open_gen(&state));
    }
    band_curve(p, seq, track, &mut fetcher, range, step)
}

/// The content key of the band's cache (D5): the rule, the solved rows, the key sources' event
/// fingerprints, the title spans. The person's own parts on the KEYED track (its fader, its
/// level keys) are not part of it — the band shows the automatic gain, t4540's two layers.
pub fn band_key(p: &Project, seq: Option<MediaId>, track: TrackId) -> u64 {
    let Some((_, duck, clips, tracks)) = duck_of(p, seq, track) else { return 0 };
    let sources = key_sources(&clips, &tracks, &duck, track);
    let mut h = xxhash_rust::xxh3::Xxh3::new();
    h.update(format!("{:?}|{:?}", duck.content, duck.titles).as_bytes());
    let (thr, ratio, att, rel, s) = rows(duck.content.reduce_db, duck.content.fade_ms);
    h.update(format!("{thr}|{ratio}|{att}|{rel}|{s}").as_bytes());
    for (id, lane, only) in &sources {
        // the key events' content, as the shared cells key it: the value's Debug
        let fps = clips
            .iter()
            .filter(|c| c.lane == *lane && (only.is_none_or(|o| kt_model::same_clip(c.id, o))))
            .map(|c| format!("{:?}", c))
            .collect::<Vec<_>>();
        h.update(format!("{id:?}|{lane}|{only:?}|{fps:?}").as_bytes());
    }
    for (spans, action, fade) in title_spans(p, seq, &clips, &tracks, &duck) {
        h.update(format!("{spans:?}|{action:?}|{fade}").as_bytes());
    }
    h.digest()
}

/// The ducking of `track` in the reel's scope, with the resolved clips and the reel's tracks.
pub fn duck_of(
    p: &Project,
    seq: Option<MediaId>,
    track: TrackId,
) -> Option<(u32, Ducking, kt_model::shared::Events<ClipEvent>, Vec<Track>)> {
    let resolved = crate::incremental::resolve(p, seq, &[]);
    let tracks: Vec<Track> = match seq.and_then(|id| p.sequence(id)) {
        Some(s) => s.tracks.clone(),
        None => p.tracks.clone(),
    };
    let rank = tracks.iter().filter(|t| t.kind == kt_model::LaneKind::Audio).position(|t| t.id == track)?;
    let duck = tracks.iter().find(|t| t.id == track)?.ducking.clone()?;
    Some((rank as u32, duck, resolved.clips.clone(), tracks))
}

/// The band (D5, task 2.4): the automatic gain of the ducked track, one value per `step` frames
/// of [range). The key mix is rendered the same way the stage's branch renders it (the key
/// events, their chains, their folded gains), the closed-form compressor's detector and gain
/// code run over it, and G(t) multiplies in. The envelope walks the same signal in the same
/// order the render does, so the band matches what is heard well within the half a dB the
/// capability promises. The person's own parts are NOT here: the band shows the automatic
/// part, the level line shows theirs (D4).
pub fn band_curve(
    p: &Project,
    seq: Option<MediaId>,
    track: TrackId,
    fetcher: &mut dyn crate::fetch::AudioFetcher,
    range: Range<i64>,
    step: i64,
) -> Vec<f32> {
    let Some((lane, duck, clips, tracks)) = duck_of(p, seq, track) else {
        return vec![1.0; ((range.end.saturating_sub(range.start)) / step.max(1)).max(0) as usize];
    };
    let sources = key_sources(&clips, &tracks, &duck, track);
    let titles = title_spans(p, seq, &clips, &tracks, &duck);
    let step = step.max(1);

    // THE KEY MIX ALONE: a project whose audible events are exactly the key events (their own
    // chains and folded gains ride along, as the branch renders them). The keyed track's own
    // events are out — its stage is silent; so is every stage nobody's key names. The reel, if
    // one is analysed, stands in the root's place (`swap_reel`), the tracks keep their ranks.
    let mut mix = p.clone();
    if let Some(s) = seq {
        mix.swap_reel(s);
    }
    let key_lanes: Vec<u32> = sources.iter().map(|(_, l, _)| *l).collect();
    let mut kept: Vec<ClipEvent> = Vec::new();
    for c in clips.iter() {
        if c.kind != kt_model::ClipKind::Audio || !key_lanes.contains(&c.lane) {
            continue;
        }
        let is_key = sources.iter().any(|(_, l, o)| match o {
            Some(id) => kt_model::same_clip(c.id, *id),
            None => *l == c.lane,
        });
        if is_key {
            kept.push(c.clone());
        }
    }
    mix.clips = kept.into();
    for t in mix.tracks.iter_mut() {
        t.ducking = None; // the mix project's own stages must not duck anything
    }
    mix.normalize();
    mix.validate().expect("the band's key-mix project is legal");
    let _ = lane;

    // warm-up, then the asked range: the envelope must stand where the render's stands
    let settle = settle_frames(duck.content.fade_ms);
    let renderer = crate::audio::AudioRenderer::new(&mix);
    let mut store = crate::fxstore::FxStateStore::default();
    renderer.sync_fx(&mut store);
    let mut buf = vec![0f32; step as usize * kt_time::AUDIO_CHANNELS];
    let mut g = vec![0f32; step as usize];
    let mut out = Vec::with_capacity(((range.end - range.start) / step).max(0) as usize);
    // the envelope over the key mix: the R.47 law through the same closed-form rows — the
    // node's kernel itself is pub(crate) in kt-fx, and t3911b holds this restatement to the
    // render within the half a dB the capability promises
    let (thr, ratio, att, rel, _) = rows(duck.content.reduce_db, duck.content.fade_ms);
    let mut env = kt_plugin_api::dsp::EnvFollower::new(att, rel);
    let mut pos = if range.start > settle { range.start - settle } else { 0 };
    // (debug kept one line below)
    while pos < range.end {
        let n = step.min(range.end - pos) as usize;
        renderer.render_frames_with(fetcher, &mut store, pos, &mut buf[..n * kt_time::AUDIO_CHANNELS]);
        for (i, fr) in buf[..n * kt_time::AUDIO_CHANNELS].chunks_exact(kt_time::AUDIO_CHANNELS).enumerate() {
            let peak = fr.iter().fold(0f32, |m, s| m.max(s.abs()));
            let e = env.tick(peak).max(1e-6);
            let over = (20.0 * (e as f64).log10() - thr).max(0.0);
            let mut gain = 10f64.powf(-over * (1.0 - 1.0 / ratio) / 20.0) as f32;
            for (spans, action, fade) in &titles {
                gain *= rule_gain(spans, action, *fade, pos + i as i64);
            }
            g[i] = gain;
        }
        // ONE value per step: the step's middle frame (a steady region's value; the band's
        // consumer draws the curve at this granularity)
        if pos + n as i64 > range.start {
            out.push(g[(n / 2).min(n.saturating_sub(1))]);
        }
        pos += n as i64;
    }
    out
}
