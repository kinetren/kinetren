//! An editable model: commands + undo.
//!
//! Undo — snapshots of the whole `Project` (simple and reliable; the depth is limited).
//! A command is VALIDATED BEFORE the snapshot: an impossible command returns Err
//! and does not leave no-op entries in the history (defect q of the old
//! TimelineEditor, where push went before the checks).

use crate::genmedia::GeneratorKind;
use crate::loudness::{LoudnessTarget, ProgramStage};
use crate::project::*;
use crate::published::*;
use crate::shared::Events;
use kt_time::{Tick, TickRange};

pub const MAX_UNDO: usize = 80;

/// Minimum clip duration. 1 ms, as in the old editor.
/// Align the warp SPEED of link partners (R.37 item 2, the user's decision:
/// “an effect for audio/video can be combined right away”).
///
/// The rule lives in the MODEL, not in the FX window, because `SetFx` also arrives
/// from pasting a chain from the buffer, from a morpher bake, from the format reader and
/// from kt-cli. “The A/V pair consumes the source at one speed” is an invariant of the
/// edit: if the speeds diverge, the picture and the sound diverge.
/// The precedent is `reconcile_transitions` after each geometric mutation. Inside
/// `mutate_on` the mirroring lands in the SAME undo step by construction, even under
/// `apply_coalesced`.
///
/// Synchronous: the presence of the slot, `rate` and its curve. Each one's own:
/// reverb parameters, frame mode, slot bypass (the checkbox on the video slot —
/// that is exactly “disable the picture slowdown”).
/// Generator values — shared by a link pair A/V ON ONE MEDIA (R.59,
/// stage 2).
///
/// The precedent and the rationale are the same as for `sync_warp_to_link_group`:
/// a sounding generator (SMPTE with tone, countdown with beep) puts on the
/// timeline a PAIR of events on one media, and they have one kind. If the
/// values diverged, the picture would show bars of one level while the tone sounded
/// from another, and there would be nothing to explain it with. The rule lives IN THE MODEL,
/// because commands come not only from the window: they are sent by chain pasting,
/// “apply to all” and the format reader.
///
/// Different media are not synchronized: they have different kinds and different source
/// addresses — this is no longer a pair, but two independent generators.
fn sync_gen_to_link_group(p: &mut Project, id: ClipId) {
    let Some(src) = p.clips.iter().find(|c| c.id == id) else { return };
    let Some(group) = src.link_group else { return };
    let (media, kind, auto) = (src.media, src.r#gen.clone(), src.gen_auto.clone());
    p.clips.edit_if(
        |c| c.id != id && c.link_group == Some(group) && c.media == media,
        |c| {
            c.r#gen = kind.clone();
            c.gen_auto = auto.clone();
        },
    );
}

/// The sound events paired with a generator's picture event: the same media and link group.
fn gen_sound_of(clips: &Events<ClipEvent>, v: &ClipEvent) -> Vec<ClipId> {
    if v.kind != ClipKind::Video || v.link_group.is_none() {
        return Vec::new();
    }
    clips
        .iter()
        .filter(|c| c.kind == ClipKind::Audio && c.media == v.media && c.link_group == v.link_group)
        .map(|c| c.id)
        .collect()
}

/// The audio row of a picture event's sound: track 1 of its reel.
fn gen_sound_lane(strips: &[(u32, u32, u32)], v: &ClipEvent) -> u32 {
    strips.iter().find(|(from, n, _)| (*from..*from + *n).contains(&v.lane)).map_or(0, |(_, _, audio)| *audio)
}

/// The next free ids of `Command::SetGenSound`.
struct GenSoundIds {
    clip: u64,
    group: u64,
}

/// `Command::SetGenSound` in one reel.
fn set_gen_sound(
    clips: &mut Events<ClipEvent>,
    morphers: &mut Events<MorpherEvent>,
    transitions: &mut Events<TransitionEvent>,
    (media, only, sounds, strips): (MediaId, Option<ClipId>, bool, &[(u32, u32, u32)]),
    ids: &mut GenSoundIds,
) {
    let pictures: Vec<ClipId> = clips
        .iter()
        .filter(|c| c.media == media && c.kind == ClipKind::Video && only.is_none_or(|id| id == c.id))
        .map(|c| c.id)
        .collect();
    let mut gone: Vec<ClipId> = Vec::new();
    for id in pictures {
        let Some(v) = clips.iter().find(|c| c.id == id).cloned() else { continue };
        let pair = gen_sound_of(clips, &v);
        if !sounds {
            gone.extend(pair);
            continue;
        }
        if !pair.is_empty() {
            continue;
        }
        let group = v.link_group.unwrap_or_else(|| {
            ids.group += 1;
            GroupId(ids.group - 1)
        });
        if let Some(c) = clips.edit_where(|c| c.id == id) {
            c.link_group = Some(group);
        }
        ids.clip += 1;
        clips.push(ClipEvent {
            role: None,
            id: ClipId(ids.clip - 1),
            kind: ClipKind::Audio,
            lane: gen_sound_lane(strips, &v),
            link_group: Some(group),
            fx: Vec::new(),
            fx_auto: Vec::new(),
            fx_bypass: Vec::new(),
            fx_in: Vec::new(),
            fx_off: false,
            opacity: 1.0,
            geometry: Default::default(),
            geometry_pos: 0,
            geometry_auto: Vec::new(),
            masks: Default::default(),
            overrides: Vec::new(),
            ..v
        });
    }
    if gone.is_empty() {
        return;
    }
    clips.retain(|c| !gone.contains(&c.id));
    transitions.retain(|t| ![t.a, t.b].into_iter().flatten().any(|id| gone.contains(&id)));
    morphers.edit_if(
        |m| m.targets.clip_ids().iter().any(|id| gone.contains(id)),
        |m| {
            if let Some(t) = m.targets.clip_ids_mut() {
                t.retain(|id| !gone.contains(id));
            }
        },
    );
}

/// Bring the generator's values into agreement with the event's MEDIA (R.59).
///
/// The only place where values appear or vanish on their own: a clip has landed on
/// a generator — take the kind from the media path (the values of older files live there too,
/// so migration is free).
/// A clip that has moved to a file cannot have values.
fn fit_gen_to_media(p: &Project, c: &mut ClipEvent) {
    match p.default_gen_for(c.media) {
        Some(k) => {
            let same = c.r#gen.as_ref().is_some_and(|g| g.tag() == k.tag());
            if !same {
                c.r#gen = Some(k);
                c.gen_auto.clear();
                c.gen_source = None;
            }
        }
        None => {
            c.r#gen = None;
            c.gen_auto.clear();
            c.gen_source = None;
        }
    }
    // a reactive kind hears something from the start: the first audio track, as the former `track` row's
    // default did (second-source-input; checklist rule 4 — the useful default)
    if c.gen_source.is_none() && c.r#gen.as_ref().is_some_and(GeneratorKind::listens) {
        c.gen_source = Some(crate::sources::SourceRef::new(crate::sources::SourceOf::Place(crate::sources::Place::Number(0))));
    }
}

/// A consistency check of the generator's values for a command — with THE SAME
/// code as the file validation.
fn kt_check(p: &Project, c: &ClipEvent) -> Result<(), CommandError> {
    check_clip_gen(c, p.gen_check_path(c)).map_err(CommandError::InvalidClip)
}

fn sync_warp_to_link_group(p: &mut Project, id: ClipId) {
    let Some(src) = p.clips.iter().find(|c| c.id == id) else { return };
    let Some(group) = src.link_group else { return };
    // the slot is looked up BY KIND, not by index: audio may have
    // [Gain, Slowed], video [Blur, Slowed, Mirror]
    let warp_slot = |c: &ClipEvent| c.fx.iter().position(|f| f.warps_time());
    // a warp inside an ARM is that arm's read (fx-graph-dag D2), not the speed at which the event
    // consumes its source: the pair's one speed is the event's own (`own_warp`), an arm's is its own
    let in_arm = |c: &ClipEvent, i: usize| !crate::fx_graph::is_whole(&c.fx_in, c.fx.len(), i);
    // …so an arm's warp counts as none: moving the warp into an arm takes the partner's off
    let mine = warp_slot(src).filter(|i| !in_arm(src, *i));
    let (tmpl, rate_curve) = match mine {
        Some(i) => (
            Some(src.fx[i].clone()),
            src.fx_auto.get(i).and_then(|cs| cs.iter().find(|c| c.param == "rate").cloned()),
        ),
        None => (None, None),
    };
    let partners: Vec<ClipId> = p
        .clips
        .iter()
        .filter(|c| c.id != id && c.link_group == Some(group))
        .map(|c| c.id)
        .collect();
    for pid in partners {
        let Some(i) = p.clips.iter().position(|c| c.id == pid) else { continue };
        // asked of the shared cell: a group's partner that already holds it is not copied (shared-events D2)
        let held = &p.clips[i];
        match (warp_slot(held), &tmpl) {
            (Some(j), _) if in_arm(held, j) => continue,
            (None, None) => continue,
            (Some(j), Some(t)) => {
                let rates = |cs: &[ParamCurve]| cs.iter().filter(|x| x.param == "rate").count();
                let cs = held.fx_auto.get(j).map_or(&[][..], |cs| cs);
                let same = match &rate_curve {
                    Some(rc) => rates(cs) == 1 && cs.last() == Some(rc),
                    None => rates(cs) == 0,
                };
                if same && t.warp_rate().is_none_or(|r0| held.fx[j].warp_rate() == Some(r0)) {
                    continue;
                }
            }
            _ => {}
        }
        let c = p.clips.edit(i);
        match (warp_slot(c), &tmpl) {
            // both have it — we carry over ONLY the speed and its curve
            (Some(j), Some(t)) => {
                if let Some(r0) = t.warp_rate() {
                    c.fx[j].set_warp_rate(r0);
                }
                if let Some(cs) = c.fx_auto.get_mut(j) {
                    cs.retain(|cu| cu.param != "rate");
                }
                if let Some(rc) = &rate_curve {
                    c.fx_auto.resize(c.fx_auto.len().max(j + 1), Vec::new());
                    c.fx_auto[j].push(rc.clone());
                }
            }
            // it appeared on one — we create it on the partner (one addition puts the
            // instance on BOTH events of the pair)
            (None, Some(t)) => {
                let n = c.fx.len();
                let at = c.add_time_slot(t.clone());
                c.fx_auto.resize(c.fx.len(), Vec::new());
                c.fx_auto[at].extend(rate_curve.clone());
                crate::slot_addr::remap(p, pid, &crate::slot_addr::with(n, at));
            }
            // it disappeared from one — we remove it from the partner along with its curves
            (Some(j), None) => {
                let n = c.fx.len();
                crate::fx_graph::remove_slot(&mut c.fx_in, n, j);
                c.fx.remove(j);
                if j < c.fx_auto.len() {
                    c.fx_auto.remove(j);
                }
                if j < c.fx_bypass.len() {
                    c.fx_bypass.remove(j);
                }
                c.slot_gone(j);
                crate::slot_addr::remap(p, pid, &crate::slot_addr::without(n, j));
            }
            (None, None) => {}
        }
    }
}

/// The halves of a simulated device — shared by a link pair A/V (sim-audio-pairs).
///
/// A video kind may declare the audio kind that records the same device's sound
/// (`Decl.pair`: VHS Tape's tape and deck, Datamosh's stream, Camera ISP's microphone). The two
/// halves have ONE passport, and here they become one device: the N-th slot of a paired kind on the
/// edited event and the N-th slot of its counterpart on every partner of the OTHER kind (video ↔
/// audio) carry the same values and the same curves. Synchronous, as for the warp: the PRESENCE (one
/// addition puts the device on both events, one removal takes it off both), all rows and all
/// curves. Each its own: the slot's bypass — the checkbox on the audio half is exactly "do not
/// let the device's sound through" — and the masks. The rule lives in the model for the same
/// reason as `sync_warp_to_link_group`: SetFx also comes from paste, presets, a morpher bake and
/// kt-cli.
fn sync_pairs_to_link_group(p: &mut Project, id: ClipId) {
    let Some(src) = p.clips.iter().find(|c| c.id == id) else { return };
    let Some(group) = src.link_group else { return };
    let mine = paired_halves(&src.fx, &src.fx_auto);
    // the kinds this event could pair: every paired kind of its own class (a kind removed from the
    // source must leave the partner too)
    let kind = src.kind;
    let partners: Vec<ClipId> = p
        .clips
        .iter()
        .filter(|c| c.id != id && c.link_group == Some(group) && c.kind != kind)
        .map(|c| c.id)
        .collect();
    for pid in partners {
        let Some(i) = p.clips.iter().position(|c| c.id == pid) else { continue };
        // on copies of its lists: a partner whose half already agrees stays the cell it is (shared-events D2)
        let held = &p.clips[i];
        let mut n = held.fx.len();
        let (mut fx, mut auto, mut bypass, mut fx_in) =
            (held.fx.clone(), held.fx_auto.clone(), held.fx_bypass.clone(), held.fx_in.clone());
        let (removed, came) = mirror_halves(&mine, &mut fx, &mut auto, &mut bypass, &mut fx_in);
        if (&fx, &auto, &bypass, &fx_in) == (&held.fx, &held.fx_auto, &held.fx_bypass, &held.fx_in) {
            continue;
        }
        let c = p.clips.edit(i);
        (c.fx, c.fx_auto, c.fx_bypass, c.fx_in) = (fx, auto, bypass, fx_in);
        for i in &removed {
            c.slot_gone(*i);
        }
        for i in &came {
            c.slot_came(*i);
        }
        for i in removed {
            crate::slot_addr::remap(p, pid, &crate::slot_addr::without(n, i));
            n -= 1;
        }
        for i in came {
            crate::slot_addr::remap(p, pid, &crate::slot_addr::with(n, i));
            n += 1;
        }
    }
}

/// A device on a whole video track (track-device-sound, kkt-26.11.18b line 29):
/// its sound half lives in the chain of the track's SOUND track, mirrored by the event rule
/// (`mirror_halves`) — presence and values both ways, each half's bypass its own. A track has no
/// curves, so only values travel. Called after the chain of track `id` changed; `had_pair` — the
/// chain held a paired slot before.
///
/// The default link: a video track that gets its FIRST paired slot and has no sound track takes the
/// audio track of the same number, if it is free — where linked media puts the file's sound. Only
/// then: a link the person cleared stays cleared while the device stays (kt-app rule 20).
fn sync_pairs_to_sound_track(p: &mut Project, id: TrackId, had_pair: bool) {
    let Some(t) = p.track(id) else { return };
    match t.kind {
        LaneKind::Video => {
            let mine = track_halves(&t.fx);
            if t.sound.is_none() && !had_pair && !mine.is_empty() {
                let rank = p.tracks.iter().filter(|o| o.kind == LaneKind::Video).position(|o| o.id == id);
                let same = rank.and_then(|r| p.tracks.iter().filter(|o| o.kind == LaneKind::Audio).nth(r)).map(|o| o.id);
                if let Some(a) = same
                    && crate::sound_link_ok(&p.tracks, id, Some(a))
                    && let Some(t) = p.track_mut(id)
                {
                    t.sound = Some(a);
                }
            }
            let Some(sound) = p.track(id).and_then(|t| t.sound) else { return };
            if let Some(a) = p.track_mut(sound) {
                let mut auto = Vec::new();
                mirror_halves_where(&mine, &mut a.fx, &mut auto, &mut a.fx_bypass, &mut a.fx_in, track_pairs);
            }
        }
        LaneKind::Audio => {
            // the sound half edited from its own track: the picture half follows (one deck)
            let Some(video) = p.tracks.iter().find(|v| v.sound == Some(id)).map(|v| v.id) else { return };
            let mine = track_halves(&t.fx);
            if let Some(v) = p.track_mut(video) {
                let mut auto = Vec::new();
                mirror_halves_where(&mine, &mut v.fx, &mut auto, &mut v.fx_bypass, &mut v.fx_in, track_pairs);
            }
        }
        _ => {}
    }
}

/// Whether a paired kind takes part on a track: a STREAM device (Datamosh) does not. A stream slot on
/// a track stage is skipped by the engine (`video-fx`: the stage needs an event's stream), so its
/// picture does nothing there, and a sound half would be the sound of a device that is not on the
/// picture.
fn track_pairs(id: &str) -> bool {
    let reg = crate::plugin_slot::registry();
    let Some(f) = FxInstance::plugin(id) else { return true };
    let video = if f.is_audio() { reg.counterpart(id).and_then(FxInstance::plugin) } else { Some(f) };
    !video.is_some_and(|v| v.is_stream())
}

/// A track chain's paired slots that take part on a track (`track_pairs`).
fn track_halves(fx: &[FxInstance]) -> Vec<Half> {
    let keep: Vec<FxInstance> = fx
        .iter()
        .filter(|f| !matches!(f, FxInstance::Plugin(s) if !track_pairs(&s.id)))
        .cloned()
        .collect();
    paired_halves(&keep, &[])
}

/// A video track's sound track changed from `was` (track-device-sound): the halves leave the former
/// sound track and come to the new one, in the same step.
fn relink_track_sound(p: &mut Project, id: TrackId, was: Option<TrackId>) {
    if let Some(old) = was
        && let Some(a) = p.track_mut(old)
    {
        let mut auto = Vec::new();
        mirror_halves_where(&[], &mut a.fx, &mut auto, &mut a.fx_bypass, &mut a.fx_in, track_pairs);
    }
    // the video track leads into its new sound track (`had_pair` true: no default link here)
    sync_pairs_to_sound_track(p, id, true);
}

/// A paired slot of a leading chain: its counterpart's id, the slot itself and its curves.
type Half = (String, crate::plugin_slot::PluginSlot, Vec<ParamCurve>);

/// The paired slots of a chain, in chain order.
fn paired_halves(fx: &[FxInstance], auto: &[Vec<ParamCurve>]) -> Vec<Half> {
    let reg = crate::plugin_slot::registry();
    fx.iter()
        .enumerate()
        .filter_map(|(i, f)| match f {
            FxInstance::Plugin(slot) => {
                let other = reg.counterpart(&slot.id)?;
                Some((other.to_string(), slot.clone(), auto.get(i).cloned().unwrap_or_default()))
            }
            _ => None,
        })
        .collect()
}

/// The one rule of a device's two halves (sim-audio-pairs, fx-graph D2): the n-th paired slot of
/// the leading chain (`mine`, from `paired_halves`) matches the n-th slot of its counterpart in the
/// other chain — values, what this build does not read of them and curves copied, a missing one appended at the end (a stream stage of a chain
/// that branches at its trunk's end: its front is a line), an extra one removed. The other chain's
/// bypass is left as it is: each half's switch is its own. Returns the removed indices, last first, and
/// the added ones in order, for an owner that keeps more lists parallel to the chain (masks).
fn mirror_halves(
    mine: &[Half],
    fx: &mut Vec<FxInstance>,
    auto: &mut Vec<Vec<ParamCurve>>,
    bypass: &mut Vec<bool>,
    fx_in: &mut Vec<crate::fx_graph::SlotInputs>,
) -> (Vec<usize>, Vec<usize>) {
    mirror_halves_where(mine, fx, auto, bypass, fx_in, |_| true)
}

/// `mirror_halves` over the paired kinds `takes` admits in the other chain (a track admits no
/// stream device: track-device-sound).
fn mirror_halves_where(
    mine: &[Half],
    fx: &mut Vec<FxInstance>,
    auto: &mut Vec<Vec<ParamCurve>>,
    bypass: &mut Vec<bool>,
    fx_in: &mut Vec<crate::fx_graph::SlotInputs>,
    takes: impl Fn(&str) -> bool,
) -> (Vec<usize>, Vec<usize>) {
    let reg = crate::plugin_slot::registry();
    // the other chain's slots of a paired kind
    let theirs: Vec<(usize, String)> = fx
        .iter()
        .enumerate()
        .filter_map(|(i, f)| match f {
            FxInstance::Plugin(slot) if reg.counterpart(&slot.id).is_some() && takes(&slot.id) => Some((i, slot.id.clone())),
            _ => None,
        })
        .collect();
    // match the n-th occurrence of each kind
    let mut used = vec![false; theirs.len()];
    let mut add: Vec<Half> = Vec::new();
    for (other, lead, curves) in mine {
        match theirs.iter().enumerate().find(|(k, (_, tid))| !used[*k] && tid == other) {
            Some((k, (i, _))) => {
                used[k] = true;
                if let FxInstance::Plugin(slot) = &mut fx[*i] {
                    slot.take_rows(lead);
                }
                if auto.len() <= *i {
                    auto.resize(*i + 1, Vec::new());
                }
                auto[*i] = curves.clone();
            }
            None => add.push((other.clone(), lead.clone(), curves.clone())),
        }
    }
    // a slot whose half left the leading chain goes too (from the back: indices stay)
    let mut removed = Vec::new();
    for (k, (i, _)) in theirs.iter().enumerate().rev() {
        if used[k] {
            continue;
        }
        // a slot that read the removed half reads its input (fx-graph-dag D6: one removal rule)
        crate::fx_graph::remove_slot(fx_in, fx.len(), *i);
        fx.remove(*i);
        if *i < auto.len() {
            auto.remove(*i);
        }
        if *i < bypass.len() {
            bypass.remove(*i);
        }
        removed.push(*i);
    }
    let mut came = Vec::new();
    for (other, lead, curves) in add {
        let Some(mut slot) = crate::plugin_slot::PluginSlot::new(kt_plugin_api::Family::Fx, &other) else { continue };
        slot.take_rows(&lead);
        let (f, n) = (FxInstance::Plugin(slot), fx.len());
        let at = if f.is_stream() { crate::fx_graph::trunk_len(fx_in, n) } else { n };
        if at < n {
            crate::fx_graph::insert_lead(fx_in, n, at);
        }
        fx.insert(at, f);
        auto.resize(auto.len().max(at), Vec::new());
        auto.insert(at, curves);
        if at < bypass.len() {
            bypass.insert(at, false);
        }
        came.push(at);
    }
    while auto.last().is_some_and(|v| v.is_empty()) {
        auto.pop();
    }
    (removed, came)
}

/// A device's halves held by a morpher patch (fx-graph D2): the patch's picture and sound chains
/// carry both halves as real slots by the rule of a link group (`mirror_halves`), each half with its
/// own bypass — the switch that lets a layer keep VHS Tape on the picture and leave the sound clean
/// (kkt-26.11.18b U3). The leading chain is the one whose paired slots (kind, values, curves)
/// differ from `before` — the side the person edited; with no difference, or no `before` (a new
/// layer), the picture leads, unless it holds no paired slot and the sound does.
pub(crate) fn sync_pairs_in_patch(patch: &mut MorphPatch, before: Option<&MorphPatch>) {
    let v = paired_halves(&patch.video_fx, &patch.video_auto);
    let a = paired_halves(&patch.audio_fx, &patch.audio_auto);
    let video_leads = match before {
        Some(b) if paired_halves(&b.video_fx, &b.video_auto) != v => true,
        Some(b) if paired_halves(&b.audio_fx, &b.audio_auto) != a => false,
        _ => !v.is_empty() || a.is_empty(),
    };
    if video_leads {
        mirror_halves(&v, &mut patch.audio_fx, &mut patch.audio_auto, &mut patch.audio_bypass, &mut patch.audio_in);
    } else {
        mirror_halves(&a, &mut patch.video_fx, &mut patch.video_auto, &mut patch.video_bypass, &mut patch.video_in);
    }
}

pub const MIN_CLIP_DURATION: Tick = Tick(90);

// a command lives for one gesture and is not stored in bulk; `AddClip` carries a whole event and
// is the large one by nature (the lint woke when the warps left `FxInstance`, plugin-api-stage1)
#[allow(clippy::large_enum_variant)]
#[derive(Debug, Clone, PartialEq)]
pub enum Command {
    AddMedia {
        id: MediaId,
        path: String,
    },
    /// A change of media path (R.52): editing the generator's parameters is a change of its
    /// `gen:`-path, and all clips of this media are updated (Vegas semantics: two clips of
    /// one generator share the kind). The path is opaque to the model, as in `AddMedia`,
    /// so the command also suits a future relink. Re-creating the source in the player
    /// is the concern of the call site
    /// (`KtApp::sync_media_sources`), as it is for `AddMedia`.
    SetMediaPath {
        id: MediaId,
        path: String,
    },
    /// A still's origin and its sync (save-frame D13): the moment and target it was rendered from, the moment's key it
    /// had, Off / By hand / Automatic. `None` takes it away (a picture like any other).
    SetStillOrigin {
        id: MediaId,
        origin: Option<crate::StillOrigin>,
    },
    AddClip(ClipEvent),
    RemoveClip {
        id: ClipId,
    },
    /// Moves the clip (and its whole link group — by the same offset).
    MoveClip {
        id: ClipId,
        new_start: Tick,
        new_lane: u32,
    },
    /// A slip (ripple-and-trim-modes D5): the material moves under a fixed event and its link group, `source_in += delta`
    /// for each, start and duration unchanged. Keys are glued to the material and move with the frames on screen.
    Slip {
        id: ClipId,
        delta: Tick,
    },
    /// A stretch (edge-rate-stretch D2): `edge` moves to `to` and the event keeps showing the same material, its own
    /// speed following the new length (the right edge keeps the start, the left keeps the end); the curves and holds stay
    /// over the same moments of its picture, the holds keep their length; the link group stretches with it. An event
    /// with no speed slot gets a Slowed slot.
    StretchClip {
        id: ClipId,
        edge: crate::StretchEdge,
        to: Tick,
    },
    /// Moves a foreign placeholder (ripple-and-trim-modes D1): a person never drags one, a ripple carries it.
    MoveForeign {
        key: u64,
        start: Tick,
    },
    /// The editing end past the material (ripple-and-trim-modes D1); `None` — the material's end.
    SetTimelineEnd {
        end: Option<Tick>,
    },
    /// Trims the start: start/duration/source_in move consistently.
    TrimStart {
        id: ClipId,
        new_start: Tick,
    },
    TrimEnd {
        id: ClipId,
        new_end: Tick,
    },
    /// A note on KINSHIP: `child` — an event born of `parent` in this same
    /// packet (R.49, item 357). It does not change the project state at all.
    ///
    /// Why as a command. Derived events — the right half of a cut, the leftovers of a crop and
    /// punch-out, an inserted copy, pieces of a bake — are born INSIDE `ops::*`, and from outside
    /// their parent can no longer be computed: after renumbering it would be a guess by matching
    /// material and window. Whoever cuts knows the parent exactly — let him name it.
    /// The kinship carrier must survive undo together with the edit itself,
    /// and therefore must live in the command packet.
    NoteBirth {
        child: ClipId,
        parent: ClipId,
    },
    /// A cut at point `at` (absolute tick). The right half gets a new id
    /// and a new link group (the right halves of an A/V pair remain linked).
    Split {
        id: ClipId,
        at: Tick,
        new_id: ClipId,
        new_group: Option<GroupId>,
    },
    /// “Hold frame at playhead ▸ Synced” (frame-hold-kinds D1, D3): the event stands on the frame it shows at the timeline
    /// moment `at` for `len`, with no copy (`ClipEvent.holds`). Ripple off (`insert: false`): it keeps its length, the hold
    /// takes the next `len` of the event, and its last `len` of material no longer plays. Ripple on (`insert: true`): the
    /// hold is inserted and the event grows by `len` (the ripple's own commands move what follows). A hold at the place
    /// of one already there lengthens it.
    AddHold {
        id: ClipId,
        at: Tick,
        len: Tick,
        insert: bool,
    },
    /// The option “trim stretches the animation together with the event” (R.40).
    /// Off by default: the key stays on its frame of the material,
    /// wherever the event's edge goes.
    SetTrimStretchesAuto {
        on: bool,
    },
    SetGain {
        id: ClipId,
        gain_db: f32,
    },
    /// The computed levels of the whole document, written by the leveling job (program-loudness-levels
    /// D12): the switch and the levels of the root and every reel. The person's parts — the events'
    /// and tracks' own `gain_db` — are NOT part of it (t4540: `SetLevels` never writes his field),
    /// so his corrections survive any number of re-runs.
    SetLevels {
        auto_level: bool,
        levels: Vec<crate::loudness::Level>,
        reels: Vec<(MediaId, Vec<crate::loudness::Level>)>,
    },
    /// Level (opacity) of a video event 0..1 — R.28, item 12.
    SetOpacity {
        id: ClipId,
        opacity: f32,
    },
    /// The leading “Geometry” node of the event and its position in the chain (R.62).
    SetGeometry {
        id: ClipId,
        geometry: crate::EventGeometry,
        pos: usize,
        auto: Vec<ParamCurve>,
    },
    /// The master switch of the event's FX chain (R.33). It does not touch the slot
    /// state: switch it back on and the chain is the same.
    SetFxOff {
        id: ClipId,
        off: bool,
    },
    /// Reverse of the event (item 16). Undo-able.
    SetReversed {
        id: ClipId,
        reversed: bool,
    },
    /// Bypass flags of the FX slots (item 2, v1.3). Undo-able.
    SetFxBypass {
        id: ClipId,
        bypass: Vec<bool>,
    },
    SetFx {
        id: ClipId,
        fx: Vec<FxInstance>,
    },
    /// Automation of video-FX parameters (R.30): a full replacement of the clip's curves
    /// (in parallel with fx, like fx_bypass). The UI sends it as a coalesced gesture.
    SetFxAuto {
        id: ClipId,
        auto: Vec<Vec<ParamCurve>>,
    },
    /// The event's masks — of its picture and of each effect slot (shape-masks): a full
    /// replacement; a gesture on the preview sends it coalesced (one history step per drag).
    SetMasks {
        id: ClipId,
        masks: crate::mask::EventMasks,
    },
    /// The event's trackers (point-tracker D1): a full replacement. A tracking run keeps
    /// its samples in the job and sends them ONCE — at the end or at the stop (design D4) —
    /// so a run is one undo step; a manual correction is one command of its own.
    SetTrackers {
        id: ClipId,
        trackers: Vec<crate::tracker::Tracker>,
    },
    /// The event's effect slots moved (found-defects 906): `to[old]` — the new number of each slot of the
    /// chain as it stands, `None` — gone. Moves every ADDRESS of them (published parameters, links) and
    /// nothing else. It stands LAST in its batch when the lists sent with it were taken before the move (they
    /// carry links in the old numbers too), and first when they are an earlier state's own.
    MapFxSlots {
        id: ClipId,
        to: crate::slot_addr::SlotMap,
    },
    /// The event chain's wiring (fx-graph-dag D1): a full replacement, canonical on apply. A gesture
    /// that moves slots sends it with `SetFx` in one batch; the batch's validation sees both.
    SetFxIn {
        id: ClipId,
        fx_in: Vec<crate::fx_graph::SlotInputs>,
    },
    /// Generator values ON THE EVENT (R.59, stage 2).
    ///
    /// Does not touch the frame plan (`touches_render_plan() == false`): the source's address
    /// is computed from the event, not from the values, and the values reach the LIVE source
    /// through the `retune` strip — exactly the purpose for which that strip
    /// was introduced in R.53.
    /// Otherwise every keystroke in a title would stop the audio render stream.
    SetClipGen {
        id: ClipId,
        kind: Option<GeneratorKind>,
    },
    /// Curves of the generator's parameters (domain — the material tick, like fx_auto).
    SetClipGenAuto {
        id: ClipId,
        auto: Vec<ParamCurve>,
    },
    /// What an audio-reactive generator hears (second-source-input): its event's sound source. It moves the
    /// plan: the feed is the builder's (`gen_sources`).
    SetClipGenSource {
        id: ClipId,
        source: Option<crate::sources::SourceRef>,
    },
    /// “Edit in all places at once” is a SEPARATE command (the owner's decision in R.59):
    /// editing one event no longer touches its neighbors, while “places: N” remains available
    /// and fits into one history step.
    ApplyGenToAll {
        media: MediaId,
        kind: GeneratorKind,
        auto: Vec<ParamCurve>,
    },
    /// The sound events of a generator's picture events in EVERY reel kept in step with whether it
    /// sounds (found-defects 1000, 1001): a sounding one gets its linked sound event on audio track 1 of
    /// its reel, with the picture's values; a silent one loses it. `only` — one picture event, else all
    /// of the media. New ids go up from `first_id`, new link groups from `first_group`. `strips` — the
    /// reels expanded in place (video rows from, how many, their first audio row): the command runs in
    /// the working view, where such a reel's track 1 is a row of the root.
    SetGenSound {
        media: MediaId,
        only: Option<ClipId>,
        sounds: bool,
        first_id: u64,
        first_group: u64,
        strips: Vec<(u32, u32, u32)>,
    },
    LinkClips {
        ids: Vec<ClipId>,
        group: GroupId,
    },
    UnlinkClip {
        id: ClipId,
    },
    /// A transition at the junction of two adjacent clips on one track (R.24). Undo-able.
    AddTransition(TransitionEvent),
    RemoveTransition {
        id: TransitionId,
    },
    /// A full replacement of a transition (dragging edges/body — batches and apply_coalesced).
    SetTransition(TransitionEvent),
    /// A marker; duration > 0 = a range marker (R.24, marked_range).
    AddMarker {
        at: Tick,
        duration: Tick,
    },
    RemoveMarker {
        at: Tick,
    },
    /// Set/change the marker's name (item 1, round 10). A separate command: creation
    /// with a name = batch [AddMarker, SetMarkerName] (one undo step), live
    /// typing — apply_coalesced by the gesture token.
    SetMarkerName {
        at: Tick,
        name: String,
    },
    /// The marker's note (marker-notes, `v26.10` U8): any multi-line text, no namespace; typing
    /// goes through apply_coalesced by the gesture token, as the name does.
    SetMarkerNote {
        at: Tick,
        note: String,
    },
    MoveMarker {
        from: Tick,
        to: Tick,
    },
    /// The marker's duration (0 = collapse to a point marker). The reel edges — by gestures.
    SetMarkerDuration {
        at: Tick,
        duration: Tick,
    },
    /// The marker's kind (marker-kinds): the person turns Mine into Chapter or Section and back, and keeps a program
    /// marker as Mine. Check and Speech are never set by it: they are made by a run (`ReplaceMarkersOfKind`).
    SetMarkerKind {
        at: Tick,
        kind: MarkerKind,
    },
    /// A run of the program (marker-kinds D2): every marker from the same source as `kind` (that check, the
    /// transcript, that role) goes and `markers` come, each of that source, in one undo step. A marker that would
    /// land on another marker's tick stands a frame after it: a marker's address is its tick, and the person's
    /// marker there is never moved or replaced.
    ReplaceMarkersOfKind {
        kind: MarkerKind,
        markers: Vec<Marker>,
    },
    /// Insert an empty track of the kind `kind` with rank `at` (R.62: one
    /// command for all four kinds); the content numbers of the kind ≥ at shift
    /// by +1, the row is placed right above the former `at` (at the end, if there is none).
    /// `copy_props_of` — a track ANYWHERE in the document whose whole row (the
    /// props, the chain, the masks) the new track receives (multicam-convenience
    /// 1.5: the expansion carries the angle's graded track over). The link to a
    /// sound track does NOT travel: it is the source document's row pairing.
    InsertTrack {
        kind: LaneKind,
        at: u32,
        copy_props_of: Option<TrackId>,
    },
    /// Delete a track together with its content; the numbers above shift by −1.
    /// The last video or audio track is not deleted (`LastTrack`).
    RemoveTrack {
        kind: LaneKind,
        at: u32,
    },
    /// Track properties in one piece: name, height, switches, level,
    /// overlay mode (R.62). The chain — `SetTrackFx`.
    SetTrackProps {
        id: TrackId,
        props: TrackProps,
    },
    /// The track's FX chain: slots and bypass. A track has no curves — its
    /// key is the timeline tick, and that is a second automation domain (the next
    /// change), and the command rejects them rather than accepting them silently.
    SetTrackFx {
        id: TrackId,
        fx: Vec<FxInstance>,
        bypass: Vec<bool>,
    },
    /// The track stage's wiring (fx-graph-dag D1), as `SetFxIn`.
    SetTrackFxIn {
        id: TrackId,
        fx_in: Vec<crate::fx_graph::SlotInputs>,
    },
    SetTrackFxOff {
        id: TrackId,
        off: bool,
    },
    /// The track's masks (shape-masks): static, canvas space, a full replacement.
    SetTrackMasks {
        id: TrackId,
        masks: Vec<crate::mask::Mask>,
    },
    /// A role on things (auto-ducking-by-role D9.2): events of any kind, tracks, range markers
    /// and named areas TOGETHER — one gesture is one command is one undo step. `None` takes the
    /// role away; on a marker it is the kind `Section` (marker-kinds), on its removal the
    /// person's own `Mine`.
    SetRole {
        clips: Vec<ClipId>,
        tracks: Vec<TrackId>,
        markers: Vec<Tick>,
        areas: Vec<String>,
        role: Option<String>,
    },
    /// The auto-ducking of a background track (auto-ducking-by-role D1). An audio track only;
    /// `None` — off. A key that closes a cycle — refused by name (D2, t3914).
    SetDucking {
        track: TrackId,
        ducking: Option<crate::roles::Ducking>,
    },
    /// The person's own roles with their colours (auto-ducking-by-role D3): a full replacement
    /// of the palette, as `SetLaneOrder` is of the rows. The built-ins need no entry.
    SetRoles {
        roles: Vec<crate::roles::RoleDef>,
    },
    RemoveMedia {
        id: MediaId,
    },
    SetSettings {
        settings: ProjectSettings,
    },
    /// The document's loudness target (loudness-norms).
    SetLoudness {
        target: LoudnessTarget,
    },
    /// The document's program stage; `None` — none.
    SetProgram {
        stage: Option<ProgramStage>,
    },
    /// Morpher (v1 port). Unlike v1, ALL operations are undo-able (defect D6).
    AddMorpher(MorpherEvent),
    RemoveMorpher {
        id: MorphId,
    },
    /// A full replacement of the event (editor window; in the UI — a coalesced gesture).
    SetMorpher(MorpherEvent),
    /// Bake: destructively write the patch into the target clips and delete the event.
    /// The render result does not change: effective_clips already applied the same.
    BakeMorpher {
        id: MorphId,
    },
    /// The order of track rows from top to bottom (R.35). With the morpher's move into the
    /// layer it affects the PICTURE, so it lives in the model and goes through
    /// undo: drag a track — you changed the edit. A full replacement; the vector is
    /// normalized by the mutation, there is no need to check it.
    SetLaneOrder {
        order: Vec<(LaneKind, u32)>,
    },
    /// Named regions (R.35 item 2). Addressing BY NAME: indices
    /// shift under undo/redo, while the name is the address.
    AddArea(MarkedArea),
    RemoveArea {
        name: String,
    },
    /// Renaming also fixes the morpher REFERENCES — in one history step.
    RenameArea {
        from: String,
        to: String,
    },
    SetAreaRange {
        name: String,
        start: Tick,
        duration: Tick,
    },
    SetAreaLanes {
        name: String,
        lanes: Vec<(LaneKind, u32)>,
    },
    /// Cameras (R.29, 3D compositing) — modeled on the morpher commands.
    AddCamera(CameraEvent),
    /// A full replacement of the event (parameters window; in the UI — a coalesced gesture).
    SetCamera(CameraEvent),
    RemoveCamera {
        id: CameraId,
    },
    // --- nested sequences (R.50) ---
    /// Create an empty reel. The content arrives in a separate command:
    /// folding is the package “create, fill, remove the originals,
    /// place an instance”, and it must be ONE history step.
    AddSequence {
        id: MediaId,
        name: String,
    },
    /// Remove a reel. Refused while any event of the tree still points at it:
    /// silently orphaning clips costs more than saying “busy”.
    RemoveSequence {
        id: MediaId,
    },
    RenameSequence {
        id: MediaId,
        name: String,
    },
    /// The reel’s own raster and fps (R.62) and picture precision (hdr-sources-to-sdr D8);
    /// `None` means the same as the project.
    SetSequenceSettings {
        id: MediaId,
        raster: Option<(u32, u32)>,
        fps: Option<u32>,
        precision: Option<crate::project::Precision>,
    },
    /// Full replacement of the reel’s CONTENT (Box, so that `Command` does not
    /// grow by size for the sake of one variant).
    SetSequenceContent {
        id: MediaId,
        content: Box<Sequence>,
    },
    /// Change the source of an event: a file or a reel. The carrying command of
    /// both folding and “make independent”.
    SetClipMedia {
        id: ClipId,
        media: MediaId,
    },
    // --- public parameters of a composition (R.59, stage 3) ---
    /// Declare a property of a NAMED reel outward.
    ///
    /// **The reel is named EXPLICITLY (R.63 item 11), and this is not decoration.** Before
    /// this round the command followed the rule “the reel you are standing in”, and
    /// publishing from an expanded band required entering the reel FIRST:
    /// “if we publish a parameter without entering the composition fully, then why
    /// do we automatically enter the composition fully” (the owner). The address in the
    /// command itself removes both the entry and the dependence on context: the handle
    /// lands in the named reel wherever the person stands, and a nonexistent reel is an
    /// honest refusal.
    PublishParam {
        seq: MediaId,
        param: Box<PublishedParam>,
    },
    /// Remove the handle. Overrides pointing at it disappear in the same history step
    /// (`reconcile_published`), so no dead handle is left outside.
    UnpublishParam {
        seq: MediaId,
        id: PubId,
    },
    /// Renaming and narrowing the limits is a full replacement of the declaration.
    SetPublished {
        seq: MediaId,
        param: Box<PublishedParam>,
    },
    /// The order of handles in the consumer’s window is part of the author’s interface
    /// (Resolve 21 had it as a separate feature, reconnaissance F-TL-012).
    ReorderPublished {
        seq: MediaId,
        order: Vec<PubId>,
    },
    /// Override on an INSTANCE. A full replacement of one handle.
    SetOverride {
        id: ClipId,
        ov: Box<Override>,
    },
    /// The reserved handle of a multicam composition (multicam-convenience
    /// D2/D3): the angle the piece shows (`Picture`) or the sound it plays
    /// (`Sound`). `value` is the handle's Choice value
    /// (`multicam::picture_value`/`sound_value`). The picture half ALSO keeps
    /// the linked sound piece's FOLLOW copy equal in the same step (D2: a
    /// resolve needs no partner) — one command, one history step.
    SetAngle {
        id: ClipId,
        what: crate::multicam::AngleWhat,
        value: ParamValue,
    },
    ClearOverride {
        id: ClipId,
        pub_id: PubId,
    },
}

impl Command {
    /// Does the command change what the renderers COUNT (R.53, item 412).
    ///
    /// Law P: the media path is a property of the SOURCE, not of the plan. The renderers
    /// know only `MediaId`, so `SetMediaPath` has no right to clone the project
    /// and rebuild the graphs: its addressee is the worker of this media
    /// (`Player::retune_media`). Before this item, every keystroke in a title’s text
    /// field stopped the audio render thread.
    ///
    /// The match is EXHAUSTIVE and without `_ =>`: a new command will not compile until
    /// it is answered whether it touches the plan. A precedent of the same kind is
    /// `on_region_changed` without `set_project` (R.43 item 296, guard t286).
    /// The event that the command edits, if it has one and it EXISTS.
    ///
    /// Introduced for the sake of one question: “in which REEL is this edit” (R.55, C5).
    /// Enumerating the variants in the caller is not allowed: that would be a second place
    /// that knows how commands are built, and it would drift apart from the first.
    pub fn target_clip(&self) -> Option<ClipId> {
        match self {
            Command::AddClip(c) => Some(c.id),
            Command::RemoveClip { id }
            | Command::MoveClip { id, .. }
            | Command::Slip { id, .. }
            | Command::StretchClip { id, .. }
            | Command::TrimStart { id, .. }
            | Command::TrimEnd { id, .. }
            | Command::Split { id, .. }
            | Command::AddHold { id, .. }
            | Command::SetGain { id, .. }
            | Command::SetOpacity { id, .. }
            | Command::SetGeometry { id, .. }
            | Command::SetFxOff { id, .. }
            | Command::SetReversed { id, .. }
            | Command::SetFxBypass { id, .. }
            | Command::SetFx { id, .. }
            | Command::SetFxAuto { id, .. }
            | Command::SetMasks { id, .. }
            | Command::SetTrackers { id, .. }
            | Command::SetFxIn { id, .. }
            | Command::MapFxSlots { id, .. }
            | Command::SetClipGen { id, .. }
            | Command::SetClipGenAuto { id, .. }
            | Command::SetClipGenSource { id, .. }
            | Command::UnlinkClip { id }
            | Command::SetOverride { id, .. }
            | Command::SetAngle { id, .. }
            | Command::ClearOverride { id, .. }
            | Command::SetClipMedia { id, .. } => Some(*id),
            _ => None,
        }
    }

    /// ROWS whose content the command edits (R.62, change B) is the ONLY function
    /// by which the track lock is checked.
    ///
    /// The match is EXHAUSTIVE and without `_ =>`: a new command will not compile until
    /// it is assigned to one of the two halves, “touches events” (then name the rows) or
    /// “does not touch” (an empty list). This is the same technique as `Band::after_batch`,
    /// and for the same reason: a missing row here means a gesture that passed through the
    /// lock silently.
    ///
    /// The properties of the track ITSELF (`SetTrackProps`) do not fall under the lock,
    /// otherwise a locked track could not be unlocked.
    pub fn target_rows(&self, p: &Project) -> Vec<(LaneKind, u32)> {
        let of_clip =
            |id: ClipId| p.clips.iter().find(|c| c.id == id).map(|c| (lane_key_of(c.kind), c.lane));
        let mut out: Vec<(LaneKind, u32)> = Vec::new();
        let mut add = |row: Option<(LaneKind, u32)>| {
            if let Some(r) = row
                && !out.contains(&r)
            {
                out.push(r);
            }
        };
        match self {
            // clip events: both where they are taken from and where they are put
            Command::AddClip(c) => add(Some((lane_key_of(c.kind), c.lane))),
            // the computed levels change no row (D12: the job's list, not a gesture at the bench)
            Command::SetLevels { .. } => {}
            Command::MoveClip { id, new_lane, .. } => {
                add(of_clip(*id));
                add(of_clip(*id).map(|(k, _)| (k, *new_lane)));
            }
            // a slip changes the material of the whole link group, a stretch its length and speed
            Command::Slip { id, .. } | Command::StretchClip { id, .. } => {
                let group = p.clips.iter().find(|c| c.id == *id).and_then(|c| c.link_group);
                for c in p.clips.iter().filter(|c| c.id == *id || (group.is_some() && c.link_group == group)) {
                    add(Some((lane_key_of(c.kind), c.lane)));
                }
            }
            Command::MoveForeign { key, .. } => {
                add(p.foreign.iter().find(|f| f.key == *key).map(|f| (lane_key_of(f.kind), f.lane)));
            }
            Command::RemoveClip { id }
            | Command::TrimStart { id, .. }
            | Command::TrimEnd { id, .. }
            | Command::Split { id, .. }
            | Command::AddHold { id, .. }
            | Command::SetGain { id, .. }
            | Command::SetOpacity { id, .. }
            | Command::SetGeometry { id, .. }
            | Command::SetFxOff { id, .. }
            | Command::SetReversed { id, .. }
            | Command::SetFxBypass { id, .. }
            | Command::SetFx { id, .. }
            | Command::SetFxAuto { id, .. }
            | Command::SetMasks { id, .. }
            | Command::SetTrackers { id, .. }
            | Command::SetFxIn { id, .. }
            | Command::MapFxSlots { id, .. }
            | Command::SetClipGen { id, .. }
            | Command::SetClipGenAuto { id, .. }
            | Command::SetClipGenSource { id, .. }
            | Command::UnlinkClip { id }
            | Command::SetOverride { id, .. }
            | Command::SetAngle { id, .. }
            | Command::ClearOverride { id, .. }
            | Command::SetClipMedia { id, .. } => add(of_clip(*id)),
            // a role on the selected events: their rows fall under the lock; the TRACKS of the
            // same command do not (a track's own marking is a property of the row, as
            // `SetTrackProps` is — a locked track stays markable)
            Command::SetRole { clips, .. } => {
                for id in clips {
                    add(of_clip(*id));
                }
            }
            Command::LinkClips { ids, .. } => {
                for id in ids {
                    add(of_clip(*id));
                }
            }
            // “in all places at once”: the rows of ALL events of this media
            Command::ApplyGenToAll { media, .. } => {
                for c in p.clips.iter().filter(|c| c.media == *media) {
                    add(Some((lane_key_of(c.kind), c.lane)));
                }
            }
            Command::SetGenSound { media, only, sounds, strips, .. } => {
                for c in p.clips.iter().filter(|c| c.media == *media && only.is_none_or(|id| id == c.id)) {
                    add(Some((lane_key_of(c.kind), c.lane)));
                    if *sounds && gen_sound_of(&p.clips, c).is_empty() {
                        add(Some((LaneKind::Audio, gen_sound_lane(strips, c))));
                    }
                    for s in gen_sound_of(&p.clips, c) {
                        add(of_clip(s));
                    }
                }
            }
            // transitions live AT the joint of two events; locking either of the rows locks it
            Command::AddTransition(t) | Command::SetTransition(t) => {
                add(t.a.and_then(of_clip));
                add(t.b.and_then(of_clip));
            }
            Command::RemoveTransition { id } => {
                if let Some(t) = p.transitions.iter().find(|t| t.id == *id) {
                    add(t.a.and_then(of_clip));
                    add(t.b.and_then(of_clip));
                }
            }
            // morphers and cameras are events of their own service rows
            Command::AddMorpher(m) | Command::SetMorpher(m) => add(Some((LaneKind::Morph, m.lane))),
            Command::RemoveMorpher { id } | Command::BakeMorpher { id } => {
                add(p.morphers.iter().find(|m| m.id == *id).map(|m| (LaneKind::Morph, m.lane)));
            }
            Command::AddCamera(c) | Command::SetCamera(c) => add(Some((LaneKind::Camera, c.lane))),
            Command::RemoveCamera { id } => {
                add(p.cameras.iter().find(|c| c.id == *id).map(|c| (LaneKind::Camera, c.lane)));
            }
            // deleting a track takes its events with it; this is also an edit of the content
            Command::RemoveTrack { kind, at } => add(Some((*kind, *at))),
            // the CONTENT OF ROWS IS NOT TOUCHED — listed by name
            Command::NoteBirth { .. }
            | Command::SetTimelineEnd { .. }
            | Command::AddMedia { .. }
            | Command::SetMediaPath { .. }
            | Command::SetStillOrigin { .. }
            | Command::RemoveMedia { .. }
            | Command::SetSettings { .. }
            | Command::SetLoudness { .. }
            | Command::SetProgram { .. }
            | Command::SetTrimStretchesAuto { .. }
            | Command::AddMarker { .. }
            | Command::RemoveMarker { .. }
            | Command::SetMarkerName { .. }
            | Command::SetMarkerNote { .. }
            | Command::MoveMarker { .. }
            | Command::SetMarkerDuration { .. }
            | Command::SetMarkerKind { .. }
            | Command::ReplaceMarkersOfKind { .. }
            | Command::InsertTrack { .. }
            | Command::SetTrackProps { .. }
            | Command::SetTrackFx { .. }
            | Command::SetTrackMasks { .. }
            | Command::SetTrackFxIn { .. }
            | Command::SetTrackFxOff { .. }
            // a track's own marking and its ducking rule are properties of the row, not of its
            // content (auto-ducking-by-role D9.2) — as `SetTrackProps` is
            | Command::SetDucking { .. }
            | Command::SetRoles { .. }
            | Command::SetLaneOrder { .. }
            | Command::AddArea(_)
            | Command::RemoveArea { .. }
            | Command::RenameArea { .. }
            | Command::SetAreaRange { .. }
            | Command::SetAreaLanes { .. }
            | Command::AddSequence { .. }
            | Command::RemoveSequence { .. }
            | Command::RenameSequence { .. }
            | Command::SetSequenceSettings { .. }
            | Command::SetSequenceContent { .. }
            | Command::PublishParam { .. }
            | Command::UnpublishParam { .. }
            | Command::SetPublished { .. }
            | Command::ReorderPublished { .. } => {}
        }
        out
    }

    pub fn touches_render_plan(&self) -> bool {
        match self {
            // Generator values are a property of the SOURCE, not of the plan (the same
            // law P as the media path). Their addressee is the worker of this event,
            // `Player::update_gen`.
            Command::SetMediaPath { .. }
            | Command::SetStillOrigin { .. }
            | Command::SetClipGen { .. }
            | Command::SetClipGenAuto { .. } => false,
            // the levels change the heard mix: the render plan is rebuilt
            | Command::SetLevels { .. }
            | Command::NoteBirth { .. }
            | Command::SetClipGenSource { .. }
            | Command::AddMedia { .. }
            | Command::AddClip(_)
            | Command::RemoveClip { .. }
            | Command::MoveClip { .. }
            | Command::Slip { .. }
            | Command::StretchClip { .. }
            | Command::MoveForeign { .. }
            | Command::SetTimelineEnd { .. }
            | Command::TrimStart { .. }
            | Command::TrimEnd { .. }
            | Command::Split { .. }
            | Command::AddHold { .. }
            | Command::SetTrimStretchesAuto { .. }
            | Command::SetGain { .. }
            | Command::SetOpacity { .. }
            | Command::SetGeometry { .. }
            | Command::SetFxOff { .. }
            | Command::SetReversed { .. }
            | Command::SetFxBypass { .. }
            | Command::SetFx { .. }
            | Command::SetFxAuto { .. }
            | Command::SetMasks { .. }
            | Command::SetTrackers { .. }
            | Command::SetFxIn { .. }
            | Command::MapFxSlots { .. }
            | Command::ApplyGenToAll { .. }
            | Command::SetGenSound { .. }
            | Command::LinkClips { .. }
            | Command::UnlinkClip { .. }
            | Command::AddTransition(_)
            | Command::RemoveTransition { .. }
            | Command::SetTransition(_)
            | Command::AddMarker { .. }
            | Command::RemoveMarker { .. }
            | Command::SetMarkerName { .. }
            | Command::SetMarkerNote { .. }
            | Command::MoveMarker { .. }
            | Command::SetMarkerDuration { .. }
            | Command::SetMarkerKind { .. }
            | Command::ReplaceMarkersOfKind { .. }
            | Command::InsertTrack { .. }
            | Command::RemoveTrack { .. }
            | Command::SetTrackProps { .. }
            | Command::SetTrackFx { .. }
            | Command::SetTrackMasks { .. }
            | Command::SetTrackFxIn { .. }
            | Command::SetTrackFxOff { .. }
            | Command::RemoveMedia { .. }
            | Command::SetSettings { .. }
            | Command::SetLoudness { .. }
            | Command::SetProgram { .. }
            | Command::AddMorpher(_)
            | Command::RemoveMorpher { .. }
            | Command::SetMorpher(_)
            | Command::BakeMorpher { .. }
            | Command::SetLaneOrder { .. }
            | Command::AddArea(_)
            | Command::RemoveArea { .. }
            | Command::RenameArea { .. }
            | Command::SetAreaRange { .. }
            | Command::SetAreaLanes { .. }
            | Command::AddCamera(_)
            | Command::SetCamera(_)
            | Command::RemoveCamera { .. }
            | Command::AddSequence { .. }
            | Command::RemoveSequence { .. }
            | Command::RenameSequence { .. }
            | Command::SetSequenceSettings { .. }
            | Command::SetSequenceContent { .. }
            // Override and publication change the CONTENT of the reel as the engine sees it:
            // the edit becomes a different one, and the plan must be rebuilt.
            // Law P does not extend here:
            // a `retune` band cannot carry such a change.
            | Command::PublishParam { .. }
            | Command::UnpublishParam { .. }
            | Command::SetPublished { .. }
            | Command::ReorderPublished { .. }
            | Command::SetOverride { .. }
            | Command::SetAngle { .. }
            | Command::ClearOverride { .. }
            | Command::SetClipMedia { .. }
            // roles and ducking change what the mix HEARS (auto-ducking-by-role D1/D2): the
            // sections are spans of the edit, the key is a set of tracks and roles — the plan
            // and the audio graph must be rebuilt
            | Command::SetRole { .. }
            | Command::SetDucking { .. }
            | Command::SetRoles { .. } => true,
        }
    }
}

#[derive(Debug, thiserror::Error, PartialEq)]
pub enum CommandError {
    #[error("clip {0:?} not found")]
    ClipNotFound(ClipId),
    #[error("media {0:?} not found")]
    MediaNotFound(MediaId),
    #[error("id {0:?} already in use")]
    IdInUse(u64),
    #[error("result would violate minimal duration")]
    TooShort,
    #[error("marked area {0:?} not found")]
    AreaNotFound(String),
    #[error("marked area: name must not be empty")]
    AreaUnnamed,
    #[error("name {0:?} is already taken (areas and named ranges share one namespace)")]
    NameTaken(String),
    #[error("split point outside clip")]
    SplitOutside,
    #[error("published parameter {0:?} not found")]
    PublishedNotFound(PubId),
    #[error("the new order is not a permutation of the published set")]
    PublishedOrderBroken,
    #[error("invalid clip: {0}")]
    InvalidClip(#[from] ProjectError),
    #[error("transition {0:?} not found")]
    TransitionNotFound(TransitionId),
    #[error("layout invariant violated: {0}")]
    InvalidLayout(ProjectError),
    #[error("invalid transition: {0}")]
    InvalidTransition(ProjectError),
    #[error("marker at {0:?} not found")]
    MarkerNotFound(Tick),
    #[error("marker at {0:?} already exists")]
    MarkerExists(Tick),
    /// marker-kinds: the person's own kind is never made by a run, and a run's kind is never chosen by hand.
    #[error("marker kind refused: {0}")]
    MarkerKindRefused(&'static str),
    #[error("media {0:?} is used by clips")]
    MediaInUse(MediaId),
    #[error("sidechain key {0:?} is not an audio track of this reel (or is the track itself)")]
    SidechainKeyInvalid(TrackId),
    #[error("sidechain key would make a cycle through track {0:?}")]
    SidechainCycle(TrackId),
    #[error("sidechain key belongs on a track chain, not on a clip")]
    SidechainOnClip,
    /// auto-ducking-by-role D1: the rules live on an audio track of the reel.
    #[error("track {0:?} is not an audio track: auto-ducking belongs on a background track")]
    DuckingTrack(TrackId),
    /// auto-ducking-by-role D1: the reduce is 0…−60 dB, a raise 0…+12 dB.
    #[error("track {0:?}: auto-ducking value out of range (reduce 0…−60 dB, raise 0…+12 dB)")]
    DuckingRange(TrackId),
    /// auto-ducking-by-role D3: a role is addressed by its name.
    #[error("a role's name must not be empty")]
    RoleUnnamed,
    #[error("role {0:?} is already in the palette")]
    RoleTaken(String),
    /// The second field names the slot that already sets the speed (its effect's id), so the refusal can say it
    /// (edge-rate-stretch D4: one speed per event).
    #[error("event {0:?} already has its speed set by {1}: one speed per event")]
    TwoTimeWarps(ClipId, String),
    /// A stretch would set a speed past 32× or under 0.01× (on the base or on a key of the speed curve).
    #[error("event {0:?}: the stretch would set a speed past the limits 0.01× to 32×")]
    RateOutOfRange(ClipId),
    /// A frozen frame consumes no material: there is no speed to change (the gesture trims it instead).
    #[error("event {0:?} is a frozen frame: it has no speed to change")]
    NothingToStretch(ClipId),
    #[error("lane count would orphan clips")]
    LanesTooFew,
    #[error("{0:?} track {1} does not exist")]
    TrackMissing(LaneKind, u32),
    #[error("the last {0:?} track cannot be removed")]
    LastTrack(LaneKind),
    #[error("track {0:?} not found")]
    TrackNotFound(TrackId),
    #[error("track {0:?}: property out of range")]
    TrackPropOutOfRange(TrackId),
    #[error("track {0:?}: curves on a track are not supported yet")]
    TrackCurvesUnsupported(TrackId),
    #[error("track {0:?} is locked")]
    TrackLocked(TrackId),
    #[error("foreign placeholder {0} not found")]
    ForeignNotFound(u64),
    #[error("morpher {0:?} not found")]
    MorpherNotFound(MorphId),
    #[error("morpher needs at least one target clip")]
    MorpherNoTargets,
    #[error("morph lane {0} not found")]
    MorphLaneNotFound(u32),
    #[error("camera {0:?} not found")]
    CameraNotFound(CameraId),
    #[error("invalid camera: {0}")]
    InvalidCamera(ProjectError),
    #[error("camera lane {0} not found")]
    CameraLaneNotFound(u32),
    #[error("sequence {0:?} not found")]
    SequenceNotFound(MediaId),
    #[error("sequence {0:?} is still used by {1} clip(s)")]
    SequenceInUse(MediaId, usize),
    /// multicam-convenience D1: the reserved ANGLE/SOUND handles of a multicam
    /// composition are never published, redeclared or unpublished by a person —
    /// the composition carries them by construction.
    #[error("{0:?} is a reserved multicam handle: a composition carries it by construction")]
    ReservedPub(PubId),
    #[error("row order and lane count cannot change while a reel is expanded in place")]
    BandsOpen,
    #[error("nothing to undo")]
    NothingToUndo,
    #[error("nothing to redo")]
    NothingToRedo,
}

/// A model with history. The engine reads `project()` (a snapshot clone on rebuild).
#[derive(Debug, Clone)]
pub struct TimelineModel {
    /// CANON: the real layout without expanded bands. It goes into the file,
    /// the player and the export, and only it exists in actual fact.
    project: Project,
    /// DERIVED: the canon plus the reels expanded in place (R.55, C5).
    ///
    /// It is returned by `project()`, that is, the whole interface works with it —
    /// drawing, hit testing, snapping, selection, windows. None of these hands
    /// knows that part of the events on screen lives in another reel: they physically
    /// lie in the root vectors, only with an offset.
    /// With empty `bands` this is a byte-for-byte copy of the canon, that is, the former
    /// behavior without a single extra branch. With a band open its cells are its own (every event of the band
    /// and below it is shifted anew): nobody asks `fp()` or `same` of it.
    bench: Project,
    /// Expanded bands. A working place, not work: it is not written to the file
    /// (rule t390-t391), but EVERY undo snapshot remembers its own — otherwise Ctrl+Z
    /// inside an expansion would look like “pressed, and everything vanished”.
    bands: Vec<Band>,
    undo: Vec<Snapshot>,
    redo: Vec<Snapshot>,
    /// The token of the last coalesced gesture (see apply_coalesced).
    last_gesture: Option<u64>,
    /// The reel that is being edited now (R.50, B1). `None` is the root.
    ///
    /// It lives IN THE MODEL, not in the project: this is not editing but the place where the
    /// person stands. It is not written to the file (the view inside a reel is a working place,
    /// not work) and is not part of the undo snapshot — but EVERY snapshot remembers
    /// in what context the edit was made.
    editing: Option<MediaId>,
    /// How many REAL edits the canon took (input-without-work): a command or a batch whose
    /// result equals the canon is no edit, so it moves nothing here, pushes no undo step and
    /// ends no gesture. The application hangs its revision, the player's project and the dirty
    /// mark on this number, not on "a command was sent".
    revision: u64,
    /// The document inside a reel, built once per state (ui-frame-cost): [`TimelineModel::doc`].
    /// Emptied wherever the canon or the place changes — `rebuild_bench` and the four setters
    /// outside history — so it cannot outlive the state it was cut from.
    doc: std::sync::OnceLock<std::sync::Arc<Project>>,
    /// Which model INSTANCE this is: a process counter (`new`), never serialized, never
    /// compared across processes. `revision` alone cannot key a per-state cache: a harness
    /// test or a project open REPLACES the model wholesale and the fresh one starts at
    /// revision 0 — the same number the replaced one stood at. A cache keyed by the pair
    /// (instance, revision) cannot hand out a replaced model's lists as fresh (t1914's
    /// Bindings section; the same lesson `warp_maps`' (revision, clip count) key carries,
    /// with the instance token instead of the count so a same-length replacement is
    /// caught too).
    instance: u64,
}

/// History snapshot: the project and the context in which the edit was made (R.50, B1).
///
/// Without the context, Ctrl+Z inside a reel would look like “pressed — nothing
/// happened”: the edit in some other place, which is not visible, would be undone.
#[derive(Debug, Clone)]
struct Snapshot {
    project: Project,
    scope: Option<MediaId>,
    /// Which bands were expanded at the moment of the edit (R.55, C5).
    bands: Vec<Band>,
}

impl Band {
    /// Recalculate the band after a batch of commands (R.55, C5).
    ///
    /// **The single place of the construction where correctness rests on the person,
    /// not on the build.** That is why the `match` is EXHAUSTIVE, without `_ =>`: a new
    /// command will not compile until its row is filled in — the same technique as
    /// `Command::touches_render_plain` and the table of t253.
    ///
    /// Exactly six commands change the track numbering. The band lies at the TAIL
    /// of the numeric space, so the rule is simple: a track inserted or removed
    /// BELOW the start of the band — the whole band moves (`base`); inside the band
    /// — its size changes (`len`).
    ///
    /// The error here does not fire any assert by itself: the band “drifts”, and
    /// `unmerge_reel` starts rejecting batches — or, with a symmetric error, silently puts
    /// an event into the wrong reel. Guard — t568.
    pub fn after_batch(&mut self, cmds: &[Command]) {
        for cmd in cmds {
            match cmd {
                Command::InsertTrack { kind, at, .. } => self.lane_inserted(*kind, *at),
                Command::SetLevels { .. } => {}
                // `SetLanes` does NOT MOVE THE BAND.
                // This is a decision, not an oversight.
                // The command sets the number of tracks as a whole, and the clips are not
                // renumbered at the same time — so the band boundary (`base`) must remain
                // where the events lie.
                //
                // The only sender of it is track deletion, and it is accompanied by `MoveClip`
                // for everyone above. That is why the application does not allow deleting a track
                // while a band is expanded: first it folds the expansion and says so.
                //
                // `SetLaneOrder` from R.56 renumbers the content (track number = rank of the row,
                // item 449) — on the bench this would move the events of the band
                // out of the TAIL of the numeric space, and `unmerge_reel` would sort them
                // into the wrong reels. Both commands are rejected by `simulate` while a band
                // is open (`CommandError::BandsOpen`),
                // so they do not reach here.
                Command::RemoveTrack { .. } | Command::SetLaneOrder { .. } => {
                    debug_assert!(
                        false,
                        "RemoveTrack/SetLaneOrder are refused while a band is open"
                    )
                }
                // Everything else does not move track numbers. They are listed
                // by name ON PURPOSE: `_ =>` would hide the next command
                // that starts moving them.
                Command::NoteBirth { .. }
                | Command::AddMedia { .. }
                | Command::SetMediaPath { .. }
                | Command::SetStillOrigin { .. }
                | Command::AddClip(_)
                | Command::RemoveClip { .. }
                | Command::MoveClip { .. }
                | Command::Slip { .. }
                | Command::StretchClip { .. }
                | Command::MoveForeign { .. }
                | Command::SetTimelineEnd { .. }
                | Command::TrimStart { .. }
                | Command::TrimEnd { .. }
                | Command::Split { .. }
                | Command::AddHold { .. }
                | Command::SetTrimStretchesAuto { .. }
                | Command::SetGain { .. }
                | Command::SetOpacity { .. }
                | Command::SetGeometry { .. }
                | Command::SetFxOff { .. }
                | Command::SetReversed { .. }
                | Command::SetFxBypass { .. }
                | Command::SetFx { .. }
                | Command::SetFxAuto { .. }
                | Command::SetMasks { .. }
                | Command::SetTrackers { .. }
                | Command::SetFxIn { .. }
                | Command::MapFxSlots { .. }
                | Command::SetClipGen { .. }
                | Command::SetClipGenAuto { .. }
                | Command::SetClipGenSource { .. }
                | Command::ApplyGenToAll { .. }
                | Command::SetGenSound { .. }
                | Command::LinkClips { .. }
                | Command::UnlinkClip { .. }
                | Command::AddTransition(_)
                | Command::RemoveTransition { .. }
                | Command::SetTransition(_)
                | Command::AddMarker { .. }
                | Command::RemoveMarker { .. }
                | Command::SetMarkerName { .. }
                | Command::SetMarkerNote { .. }
                | Command::MoveMarker { .. }
                | Command::SetMarkerDuration { .. }
                | Command::SetMarkerKind { .. }
                | Command::ReplaceMarkersOfKind { .. }
                | Command::RemoveMedia { .. }
                | Command::SetSettings { .. }
                | Command::SetLoudness { .. }
                | Command::SetProgram { .. }
                | Command::AddMorpher(_)
                | Command::RemoveMorpher { .. }
                | Command::SetMorpher(_)
                | Command::BakeMorpher { .. }
                | Command::AddArea(_)
                | Command::RemoveArea { .. }
                | Command::RenameArea { .. }
                | Command::SetAreaRange { .. }
                | Command::SetAreaLanes { .. }
                | Command::SetTrackProps { .. }
                | Command::SetTrackFx { .. }
                | Command::SetTrackMasks { .. }
                | Command::SetTrackFxIn { .. }
                | Command::SetTrackFxOff { .. }
                | Command::AddCamera(_)
                | Command::SetCamera(_)
                | Command::RemoveCamera { .. }
                | Command::AddSequence { .. }
                | Command::RemoveSequence { .. }
                | Command::RenameSequence { .. }
                | Command::SetSequenceSettings { .. }
                | Command::SetSequenceContent { .. }
                | Command::PublishParam { .. }
                | Command::UnpublishParam { .. }
                | Command::SetPublished { .. }
                | Command::ReorderPublished { .. }
                | Command::SetOverride { .. }
                | Command::SetAngle { .. }
                | Command::ClearOverride { .. }
                | Command::SetClipMedia { .. }
                // roles and ducking move no track number (auto-ducking-by-role D9.2)
                | Command::SetRole { .. }
                | Command::SetDucking { .. }
                | Command::SetRoles { .. } => {}
            }
        }
    }

    fn lane_inserted(&mut self, kind: LaneKind, at: u32) {
        let base = self.base.get(kind);
        if at <= base {
            *self.base.get_mut(kind) += 1;
        } else if at <= base + self.len.get(kind) {
            // The TAIL of the band belongs to the BAND (R.56): by construction nothing
            // lies behind it, and an insertion exactly at `base + len` is
            // “the reel needs one more track” (an insertion in the expansion).
            // Before R.56 such a track belonged to nobody,
            // and an event on it silently drifted into the root.
            *self.len.get_mut(kind) += 1;
        }
    }
}

/// Who was born from whom within a batch of commands (R.49, item 357). The kinship is
/// reported by the MODEL, it is not guessed by the caller: for `Split` it is directly in
/// the arguments, for the other derived ones it is in the note `NoteBirth` that the one who
/// cut leaves behind. A guess by matching material and window would be exactly a guess:
/// after renumbering there is no way to tell “the half of a cut” from “a neighboring event of
/// the same file”.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Births {
    /// Pairs “new event ← parent”, in the order of birth.
    pub pairs: Vec<(ClipId, ClipId)>,
}

impl Births {
    fn of(cmds: &[Command]) -> Births {
        let mut pairs = Vec::new();
        for c in cmds {
            match c {
                Command::Split { id, new_id, .. } => pairs.push((*new_id, *id)),
                Command::NoteBirth { child, parent } => pairs.push((*child, *parent)),
                _ => {}
            }
        }
        Births { pairs }
    }

    pub fn parent_of(&self, child: ClipId) -> Option<ClipId> {
        self.pairs.iter().find(|(c, _)| *c == child).map(|(_, p)| *p)
    }

    pub fn is_empty(&self) -> bool {
        self.pairs.is_empty()
    }
}

impl TimelineModel {
    pub fn new(project: Project) -> TimelineModel {
        use std::sync::atomic::{AtomicU64, Ordering};
        static INSTANCE: AtomicU64 = AtomicU64::new(1);
        TimelineModel {
            bench: project.clone(),
            project,
            bands: Vec::new(),
            undo: Vec::new(),
            redo: Vec::new(),
            last_gesture: None,
            editing: None,
            revision: 0,
            doc: std::sync::OnceLock::new(),
            instance: INSTANCE.fetch_add(1, Ordering::Relaxed),
        }
    }

    /// The number of real edits so far (undo and redo count too).
    pub fn revision(&self) -> u64 {
        self.revision
    }

    /// Which model instance this is (the `instance` field): the half of a per-state
    /// cache's key that survives a wholesale replacement of the model.
    pub fn instance(&self) -> u64 {
        self.instance
    }

    /// Rebuild the working view from the canon. Called AFTER every edit of the canon —
    /// including edits of fields outside history (region, loop, ui).
    /// A band shows its reel where its instance now stands (ripple-and-trim-modes: a ripple at the root moves an
    /// expanded instance, and its content stood at the former place). A trim keeps `dt` (`clip_slice` moves `start` and
    /// `source_in` together); a move changes it. The batch itself was laid out with the former `dt`, so the reel's own
    /// times came back unchanged.
    fn follow_instances(&mut self) {
        for b in &mut self.bands {
            if let Some(c) = self.project.clips.iter().find(|c| c.id == b.inst) {
                b.dt = c.start - c.source_in;
            }
        }
    }

    fn rebuild_bench(&mut self) {
        self.doc = std::sync::OnceLock::new();
        self.bench = self.project.clone();
        for b in &self.bands {
            self.bench.merge_reel(b);
        }
    }

    /// Expanded bands.
    pub fn bands(&self) -> &[Band] {
        &self.bands
    }

    /// Expand an instance’s reel IN PLACE (R.55, C5). `false` means it is not
    /// an attachment, or it is already expanded.
    pub fn expand_band(&mut self, inst: ClipId) -> bool {
        if self.bands.iter().any(|b| b.inst == inst) {
            return false;
        }
        // the band is counted from the CANON: `base` must be the number of root
        // tracks, not “how many there are now on screen together with someone else’s band”.
        // INSIDE a full entry (R.58, item 460) the canon is the current reel as the root
        // (`swap_reel`), and `Band::of` counts the bases from it too; no
        // special branch is needed. Expanding the very reel in which we stand is impossible by
        // cycles (`validate`); the guard is for the case of a manual build of the project
        // bypassing validation.
        let Some(b) = Band::of(&self.project, inst) else { return false };
        debug_assert!(
            Some(b.seq) != self.editing,
            "expanding the reel being edited inside itself: a cycle escaped validation"
        );
        self.bands.push(b);
        self.rebuild_bench();
        true
    }

    /// Fold the expansion back.
    pub fn collapse_band(&mut self, inst: ClipId) -> bool {
        let Some(i) = self.bands.iter().position(|b| b.inst == inst) else { return false };
        self.bands.remove(i);
        self.rebuild_bench();
        true
    }

    pub fn collapse_all_bands(&mut self) {
        if self.bands.is_empty() {
            return;
        }
        self.bands.clear();
        self.rebuild_bench();
    }

    /// Whose row this is: the root’s or the expanded band’s.
    pub fn band_of_row(&self, kind: LaneKind, lane: u32) -> Option<&Band> {
        self.bands.iter().find(|b| b.owns(kind, lane))
    }

    /// The reel that is being edited now. `None` is the root.
    pub fn editing(&self) -> Option<MediaId> {
        self.editing
    }

    /// Enter the reel (or exit to the root). A nonexistent address is a
    /// silent exit to the root: the reel could have disappeared under undo.
    pub fn set_editing(&mut self, seq: Option<MediaId>) {
        let want = seq.filter(|id| {
            // the address is looked up in the DOCUMENT: standing inside X, X itself in
            // `project.sequences` holds the content of the root, but its id is the former one —
            // and that is enough
            self.project.sequence(*id).is_some()
        });
        if want == self.editing {
            return;
        }
        // A full entry and an in-place expansion are TWO ways of looking inside, and together
        // they are meaningless: the band was counted from the root, and the root
        // would become a different reel.
        self.bands.clear();
        if let Some(cur) = self.editing {
            self.project.swap_reel(cur);
        }
        if let Some(next) = want {
            self.project.swap_reel(next);
        }
        self.editing = want;
        self.last_gesture = None;
        self.rebuild_bench();
    }

    /// The document in which the CURRENT reel stands as the ROOT (R.50, B1).
    ///
    /// It is needed by offline paths that count by the time of what is at hand:
    /// loudness, ducking, material preview. The working view must not be given to them —
    /// in it the reel inside which we stand holds the content of the root and looks
    /// nested inside itself.
    pub fn reel_document(&self) -> Project {
        let mut p = self.project.clone();
        if let Some(cur) = self.editing {
            p.sequences.retain(|s| s.id != cur);
            // a reel opened for editing is not the program (loudness-norms D3)
            p.program = None;
        }
        p
    }

    /// The project AS THE PERSON SEES IT: the content of the reel in which he now
    /// stands lies in place of the root (R.50, B1), and the reels expanded in place are laid out
    /// on tracks with an offset (R.55, C5).
    ///
    /// The whole interface — drawing, hit testing, gesture planning, snapping,
    /// selection, the FX and morpher windows — works with this view and knows nothing
    /// about attachments. Whoever needs the DOCUMENT (engine, saving, export)
    /// needs `document()`; the guard is the scanning test t456b.
    ///
    /// The name is NOT renamed to `bench` on purpose: `project()` is called
    /// 182 times, and all these calls are correct — they need precisely the working view.
    /// A renaming would clarify nothing, and the difference “canon versus view” lives in the
    /// doc of the fields and in t456b.
    #[allow(clippy::misnamed_getters)]
    pub fn project(&self) -> &Project {
        &self.bench
    }

    /// The DOCUMENT in its real layout: the root as the root, reels as reels.
    ///
    /// It is exactly this that goes into the player, into the file and into the export. Handing
    /// the working view there would mean writing to disk a project whose root and reel
    /// contents have swapped places — a loss of work that the person would notice
    /// only at the next opening.
    pub fn document(&self) -> Project {
        let mut p = self.project.clone();
        if let Some(seq) = self.editing {
            p.swap_reel(seq);
        }
        p
    }

    /// The same document, BORROWED: what a drawing path reads (ui-frame-cost).
    ///
    /// At the root the canon is the document itself, so nothing is copied. Inside a reel the
    /// swapped copy is built once and kept until the canon or the place changes. `document()`
    /// cloned the whole project for each question, and the media bin asked it four times a
    /// frame plus twice per reel card: on the owner's 1974 events that was half of every frame
    /// of a pointer over the preview.
    pub fn doc(&self) -> &Project {
        match self.editing {
            None => &self.project,
            Some(_) => self.doc_arc_ref(),
        }
    }

    /// The document as a shared snapshot of this state: one clone per state, not per frame. For
    /// a window that keeps it across its own `&mut` drawing (the effects, camera and composition
    /// windows publish from it while they edit).
    pub fn doc_arc(&self) -> std::sync::Arc<Project> {
        self.doc_arc_ref().clone()
    }

    fn doc_arc_ref(&self) -> &std::sync::Arc<Project> {
        self.doc.get_or_init(|| std::sync::Arc::new(self.document()))
    }

    /// The event BY WHAT THE PERSON SEES (R.55, C5).
    ///
    /// It searches in the working view, not in the canon: the interface asks about what
    /// was clicked, and an event of an expanded band lies inside the reel in the canon.
    /// If it searched the canon here, every gesture on the band would answer
    /// “there is no such event”, and silently so.
    pub fn clip(&self, id: ClipId) -> Option<&ClipEvent> {
        self.bench.clips.iter().find(|c| c.id == id)
    }

    /// Half-open interval of a clip on the timeline.
    pub fn clip_range(c: &ClipEvent) -> TickRange {
        TickRange::new(c.start, c.start + c.duration)
    }

    pub fn apply(&mut self, cmd: Command) -> Result<(), CommandError> {
        self.apply_batch(vec![cmd]).map(|_| ())
    }

    /// A batch of commands = ONE undo snapshot per gesture (split of an A/V
    /// pair, deletion of a group, paste, punch-out). Atomic: validation of the whole series on a clone,
    /// a failure of any command = zero changes and zero entries in history.
    pub fn apply_batch(&mut self, cmds: Vec<Command>) -> Result<Births, CommandError> {
        if cmds.is_empty() {
            return Ok(Births::default());
        }
        let scratch = self.simulate(&cmds)?;
        // a batch that changes nothing is no edit: no undo step, no revision (input-without-work)
        if scratch == self.project {
            return Ok(Births::default());
        }
        let births = Births::of(&cmds);
        self.revision += 1;
        self.push_undo();
        self.project = scratch;
        // BANDS could have survived an edit with other track numbers
        // (`InsertLane` at the root moves the whole band down): the recalculation is in
        // the same place where the result is applied, and only once.
        for b in &mut self.bands {
            b.after_batch(&cmds);
        }
        self.bands.retain(|b| self.project.clips.iter().any(|c| c.id == b.inst));
        self.follow_instances();
        self.rebuild_bench();
        self.last_gesture = None;
        Ok(births)
    }

    /// A batch that joins the undo step of the batch made at `revision` (ripple-and-trim-modes D2: a ripple after the
    /// fact belongs to the edit it follows — one Undo gives both back). When anything else happened since (another
    /// command, an undo, a redo: `revision` moved), it is an ordinary step.
    ///
    /// The join is by revision equality, so the caller records an edit's revision only when that edit MOVED the
    /// revision: a batch equal to the canon moves none, and a footprint taken after it would amend the step before.
    pub fn amend_batch(&mut self, cmds: Vec<Command>, revision: u64) -> Result<Births, CommandError> {
        if self.revision != revision || self.undo.is_empty() {
            return self.apply_batch(cmds);
        }
        if cmds.is_empty() {
            return Ok(Births::default());
        }
        let scratch = self.simulate(&cmds)?;
        if scratch == self.project {
            return Ok(Births::default());
        }
        let births = Births::of(&cmds);
        self.revision += 1;
        self.project = scratch;
        for b in &mut self.bands {
            b.after_batch(&cmds);
        }
        self.bands.retain(|b| self.project.clips.iter().any(|c| c.id == b.inst));
        self.follow_instances();
        self.rebuild_bench();
        self.last_gesture = None;
        Ok(births)
    }

    /// The project as it WILL BE after the batch — without writing to undo (R.26).
    /// It is needed by call sites that must count something by the future
    /// state: the return of the crossfade “handles” counts the free space already
    /// after the clip has moved (ops::restore_handles).
    pub fn preview(&self, cmds: &[Command]) -> Result<Project, CommandError> {
        // The WORKING VIEW of the future, not the canon: the caller compares it with
        // `project()` (the return of the crossfade “handles”, R.26). Were it to compare the canon
        // with the bench, material would be quietly and undoably trimmed off other people’s events,
        // and with undo.
        let canon = self.simulate(cmds)?;
        let mut bench = canon;
        for b in &self.bands {
            bench.merge_reel(b);
        }
        Ok(bench)
    }

    fn simulate(&self, cmds: &[Command]) -> Result<Project, CommandError> {
        // THE ORDER AND THE NUMBER OF ROWS do not change while a band is open (R.56,
        // item 449). Since R.56 `SetLaneOrder` renumbers the content, and the expansion band
        // deliberately lives at the TAIL of the numeric space:
        // if we renumbered the bench, `unmerge_reel` would sort the events
        // into the wrong reels, and SILENTLY so.
        // The application folds the expansion itself and says so.
        if !self.bands.is_empty()
            && cmds
                .iter()
                .any(|c| matches!(c, Command::SetLaneOrder { .. } | Command::RemoveTrack { .. }))
        {
            return Err(CommandError::BandsOpen);
        }
        // A scratch is already in the WORKING view: the content of the current reel stands in
        // place of the root (R.50, B1), and the command edits it without knowing
        // about attachments at all.
        let mut scratch = self.bench.clone();
        // WHERE WE STAND: needed only by the address-based publication commands — the set
        // of the reel in which we stand lies in the root of the working view, and the
        // others lie in `sequences` (R.63 item 11)
        let scope = self.editing;
        let run = |scratch: &mut Project| -> Result<(), CommandError> {
            for cmd in cmds {
                Self::check_on(scratch, scope, cmd)?;
                Self::mutate_on(scratch, scope, cmd.clone());
            }
            Ok(())
        };
        let res = run(&mut scratch);
        // reconcile — ONCE for the whole batch: the gesture is atomic, and a transition
        // must not die in a transitional state between commands (the roll of a joint =
        // TrimEnd+TrimStart: between them the joint is formally broken)
        Self::reconcile_transitions(&mut scratch);
        res?;
        // EXPANDED BANDS are collected back into their reels (R.55, C5) —
        // in reverse order, because each next one was expanded
        // over the already expanded ones. An error here means
        // that the gesture carried an event across the boundary of reels: the batch is rejected
        // ENTIRELY, rather than “patched up”.
        let mut bands = self.bands.clone();
        for b in &mut bands {
            b.after_batch(cmds);
        }
        for b in bands.iter().rev() {
            scratch.unmerge_reel(b).map_err(CommandError::InvalidLayout)?;
        }
        // the bands' events, and the root's on the rows below them, went out and came back (a shift and its
        // reverse): the ones nobody wrote are the canon's cells again (shared-events D2)
        if !bands.is_empty() {
            let was = &self.project;
            scratch.clips.adopt(&was.clips, |c| c.id);
            scratch.transitions.adopt(&was.transitions, |t| t.id);
            scratch.morphers.adopt(&was.morphers, |m| m.id);
            scratch.cameras.adopt(&was.cameras, |c| c.id);
            scratch.foreign.adopt(&was.foreign, |f| f.key);
            for s in &mut scratch.sequences {
                let Some(was) = was.sequence(s.id).filter(|_| bands.iter().any(|b| b.seq == s.id)) else { continue };
                s.clips.adopt(&was.clips, |c| c.id);
                s.transitions.adopt(&was.transitions, |t| t.id);
                s.morphers.adopt(&was.morphers, |m| m.id);
                s.cameras.adopt(&was.cameras, |c| c.id);
            }
        }
        // The fate of publications — by the SAME history step and on the same pattern
        // as for transitions: the target has disappeared — the handle disappears too,
        // and all its overrides in all instances of the tree. Otherwise a handle remains
        // outside that does nothing, and the consumer finds out about it
        // (minus reconnaissance F-TL-012).
        //
        // AFTER the assembly of bands, and this is not order for the sake of order:
        // while a band is expanded, the content of the reel physically lies in the root,
        // and its publications remain in `sequences` — each target would look missing,
        // and expanding would quietly wipe out the entire public set.
        Self::reconcile_published(&mut scratch, self.editing);
        // a level whose event or track is gone goes with it — every container's list against the
        // events and tracks the view at hand holds (the ids are one address space, so the union
        // is the canon's answer and the working views' alike)
        crate::loudness::reconcile_levels(&mut scratch);
        // Validation — BY DOCUMENT: in the working view the instance of the reel in which we stand
        // lies inside itself and looks like a cycle.
        if let Some(seq) = self.editing {
            scratch.swap_reel(seq);
        }
        // Hard validation of the result (R.24, stage 6): overlaps after group moves/trims/inserts
        // are cheaper to catch with one check than to duplicate their logic
        // in check_on. A failure = zero changes.
        let ok = scratch.validate().map_err(CommandError::InvalidLayout);
        if let Some(seq) = self.editing {
            scratch.swap_reel(seq);
        }
        ok?;
        Ok(scratch)
    }

    /// Like apply, but a series of calls with one `gesture` token is merged into
    /// one undo entry (live editing of FX parameters from the window). `Ok(false)`: the command
    /// changed nothing and was not taken as an edit.
    pub fn apply_coalesced(&mut self, cmd: Command, gesture: u64) -> Result<bool, CommandError> {
        self.apply_batch_coalesced(vec![cmd], gesture)
    }

    /// `apply_coalesced` of several commands that only make sense together (a chain edit that moves slots
    /// and their addresses): all or none, one gesture token.
    pub fn apply_batch_coalesced(&mut self, cmds: Vec<Command>, gesture: u64) -> Result<bool, CommandError> {
        let scratch = self.simulate(&cmds)?;
        // an equal value written again is no edit (input-without-work): a frame of a window
        // that re-sends what the model holds must not end in an undo step or a rebuild
        if scratch == self.project {
            return Ok(false);
        }
        self.revision += 1;
        if self.last_gesture != Some(gesture) {
            self.push_undo();
        }
        self.project = scratch;
        for b in &mut self.bands {
            b.after_batch(&cmds);
        }
        self.bands.retain(|b| self.project.clips.iter().any(|c| c.id == b.inst));
        self.follow_instances();
        self.rebuild_bench();
        self.last_gesture = Some(gesture);
        Ok(true)
    }

    /// The person's gesture ended (a button released, a field left): the next coalesced edit is a new
    /// undo step even under the same token. A window's session is many gestures, each its own step
    /// (owner, kkt-26.11.29 F6: "I press ctrl+z in curve automations - and it fucking undoes everything").
    pub fn end_gesture(&mut self) {
        self.last_gesture = None;
    }

    fn push_undo(&mut self) {
        self.undo.push(Snapshot {
            project: self.project.clone(),
            scope: self.editing,
            bands: self.bands.clone(),
        });
        if self.undo.len() > MAX_UNDO {
            self.undo.remove(0);
        }
        self.redo.clear();
    }

    /// The region is OUTSIDE the undo history (the semantics of the old editor).
    pub fn set_region(&mut self, r: Option<Region>) {
        self.project.region = r;
        self.bench.region = r;
        self.doc = std::sync::OnceLock::new();
    }

    pub fn set_loop_enabled(&mut self, on: bool) {
        self.project.loop_enabled = on;
        self.bench.loop_enabled = on;
        self.doc = std::sync::OnceLock::new();
    }

    /// The MEASURED length of the material — outside undo (R.63 item 2).
    ///
    /// This is not an edit but a FACT about the file: whoever opened the source brings it,
    /// and brings it asynchronously (background media sync, return of a vanished
    /// file). It cannot be a command, for two reasons: there is nothing to roll back in
    /// “we learned that the file lasts 226 s”, and the asterisk “project changed” from
    /// opening a source is a direct violation of the rule that “conveniences do not pretend
    /// the user changed something” (item 5 of round 11).
    /// The neighbors on this shelf are the region, loop and viewport.
    ///
    /// Returns `true` if the value has REALLY changed: the sync is called on every
    /// frame, and a silent “the same” must not move
    /// either the revision or the autosave.
    pub fn note_media_length(&mut self, id: crate::MediaId, duration: kt_time::Tick) -> bool {
        let set = |p: &mut crate::Project| -> bool {
            match p.file_mut(id) {
                Some(m) if m.duration != Some(duration) && duration.0 > 0 => {
                    m.duration = Some(duration);
                    true
                }
                _ => false,
            }
        };
        // the length lives with the media of the PROJECT (the media list is one per document), and the
        // working view and the canon are different projects: we edit both, the same as the region
        let a = set(&mut self.project);
        let b = set(&mut self.bench);
        self.doc = std::sync::OnceLock::new();
        a || b
    }

    /// A still rendered again BY ITSELF (save-frame D13, Automatic) — outside undo: a fact the program found out at rest,
    /// not the person's edit, so it never stands in front of their own step (spec-features' C1 on 3ca60b6f). The picture
    /// is a NEW file named by its key, the media takes its path and the key together; an undo of the person's edit brings
    /// back the snapshot that names the old file, which still lies there, so the card and its picture never part. The
    /// revision moves: the file must remember the new path.
    pub fn note_still_rendered(&mut self, id: crate::MediaId, path: String, key: u64) -> bool {
        let set = |p: &mut crate::Project| -> bool {
            match p.file_mut(id) {
                Some(m) if m.still_of.is_some_and(|o| o.key != key) || m.path != path => {
                    m.path = path.clone();
                    if let Some(o) = m.still_of.as_mut() {
                        o.key = key;
                    }
                    true
                }
                _ => false,
            }
        };
        let a = set(&mut self.project);
        let b = set(&mut self.bench);
        self.doc = std::sync::OnceLock::new();
        if a || b {
            self.revision += 1;
        }
        a || b
    }

    /// The viewport (outside undo, like the region) — saved to the project file.
    pub fn set_ui_state(&mut self, ui: Option<crate::UiState>) {
        self.project.ui = ui.clone();
        self.bench.ui = ui;
        self.doc = std::sync::OnceLock::new();
    }

    pub fn undo(&mut self) -> Result<(), CommandError> {
        let mut prev = self.undo.pop().ok_or(CommandError::NothingToUndo)?;
        // region/loop are not rolled back — we carry over the current values
        prev.project.region = self.project.region;
        prev.project.loop_enabled = self.project.loop_enabled;
        // The CONTEXT travels together with the EDIT, not with the place where the person
        // stood at the moment of undo (R.50, B1): what he did THERE is undone,
        // so that place must be shown too. And the redo entry remembers the SAME context,
        // otherwise the reverse step would lead to the wrong place.
        let here = Snapshot {
            project: self.project.clone(),
            scope: prev.scope,
            bands: self.bands.clone(),
        };
        self.project = prev.project;
        self.revision += 1;
        // The snapshot already carries the layout of ITS OWN context — an exchange here would be a
        // second one, and the content would move to the wrong place.
        self.editing = prev.scope.filter(|id| self.project.sequence(*id).is_some());
        // BANDS travel together with the context for the same reason: an edit made IN THE EXPANSION
        // is undone, so the expansion must be shown too,
        // otherwise Ctrl+Z looks like “pressed, and everything vanished”.
        self.bands = prev.bands;
        self.bands.retain(|b| self.project.clips.iter().any(|c| c.id == b.inst));
        self.rebuild_bench();
        self.redo.push(here);
        self.last_gesture = None;
        Ok(())
    }

    pub fn redo(&mut self) -> Result<(), CommandError> {
        let mut next = self.redo.pop().ok_or(CommandError::NothingToRedo)?;
        next.project.region = self.project.region;
        next.project.loop_enabled = self.project.loop_enabled;
        let here = Snapshot {
            project: self.project.clone(),
            scope: next.scope,
            bands: self.bands.clone(),
        };
        self.project = next.project;
        self.revision += 1;
        self.editing = next.scope.filter(|id| self.project.sequence(*id).is_some());
        self.bands = next.bands;
        self.bands.retain(|b| self.project.clips.iter().any(|c| c.id == b.inst));
        self.rebuild_bench();
        self.undo.push(here);
        self.last_gesture = None;
        Ok(())
    }

    /// The media paths every undo and redo state names (save-frame A6): a file one of them names is still one a
    /// person can step back to, so it is not collected.
    pub fn history_media_paths(&self) -> impl Iterator<Item = &str> {
        self.undo.iter().chain(&self.redo).flat_map(|s| s.project.media.iter().map(|m| m.path.as_str()))
    }

    pub fn undo_depth(&self) -> usize {
        self.undo.len()
    }

    /// The set of publications of a NAMED reel in the WORKING view (R.63 item 11).
    ///
    /// Entering a reel is done by EXCHANGING the content, so the set of the reel
    /// in which you stand lies in the root, and the set of all the others lies
    /// in `sequences`. An expanded band moves the content into the root
    /// and leaves the reel’s set in place (t672) — and this is exactly the case
    /// for which the address was introduced.
    fn published_slot(
        p: &Project,
        scope: Option<MediaId>,
        seq: MediaId,
    ) -> Option<&Vec<PublishedParam>> {
        if scope == Some(seq) {
            Some(&p.published)
        } else {
            p.sequence(seq).map(|s| &s.published)
        }
    }

    fn published_slot_mut(
        p: &mut Project,
        scope: Option<MediaId>,
        seq: MediaId,
    ) -> Option<&mut Vec<PublishedParam>> {
        if scope == Some(seq) {
            Some(&mut p.published)
        } else {
            p.sequence_mut(seq).map(|s| &mut s.published)
        }
    }

    fn check_on(p: &Project, scope: Option<MediaId>, cmd: &Command) -> Result<(), CommandError> {
        // TRACK LOCK (R.62): one check for the whole registry of commands.
        // The properties of the track itself do not fall here — a locked track
        // must be unlockable by something.
        for (k, l) in cmd.target_rows(p) {
            if p.track_at(k, l).is_some_and(|t| t.lock) {
                return Err(CommandError::TrackLocked(
                    p.track_at(k, l).map(|t| t.id).unwrap_or_default(),
                ));
            }
        }
        let find =
            |id: ClipId| p.clips.iter().find(|c| c.id == id).ok_or(CommandError::ClipNotFound(id));
        match cmd {
            // the note about kinship requires nothing of the project: it is about the batch
            Command::NoteBirth { .. } => {}
            // the computed levels name no clip: the gone targets are dropped by reconcile_levels
            Command::SetLevels { .. } => {}
            Command::AddMedia { id, .. } => {
                // a reel's id is in use too: the two share one address space (t426b)
                if p.source(*id).is_some() {
                    return Err(CommandError::IdInUse(id.0));
                }
            }
            Command::SetMediaPath { id, .. } | Command::SetStillOrigin { id, .. } => {
                if p.file(*id).is_none() {
                    return Err(CommandError::MediaNotFound(*id));
                }
            }
            Command::AddClip(c) => {
                if p.clips.iter().any(|x| x.id == c.id) {
                    return Err(CommandError::IdInUse(c.id.0));
                }
                // from a CLIP to the source — only through `Project::source()`:
                // it looks both into the files and into the nested reels (R.50)
                if p.source(c.media).is_none() {
                    return Err(CommandError::MediaNotFound(c.media));
                }
                if c.duration < MIN_CLIP_DURATION {
                    return Err(CommandError::TooShort);
                }
                if c.source_in.0 < 0 {
                    return Err(CommandError::InvalidClip(ProjectError::NegativeSourceIn(c.id)));
                }
            }
            Command::RemoveClip { id }
            | Command::SetGain { id, .. }
            | Command::SetOpacity { id, .. }
            | Command::SetFxOff { id, .. }
            | Command::SetReversed { id, .. }
            | Command::SetFxBypass { id, .. }
            | Command::UnlinkClip { id }
            | Command::MoveClip { id, .. } => {
                find(*id)?;
            }
            Command::SetFx { id, fx } => {
                find(*id)?;
                // the sidechain lives ONLY in the track’s chain (the owner’s decision,
                // R.65): an event has neither its own key window nor
                // a place in the order of stages
                let c = find(*id)?;
                if !crate::key_sources(fx, &c.fx_in).is_empty() {
                    return Err(CommandError::SidechainOnClip);
                }
                // ONE warp slot per chain (D11.5): the source is consumed at one rate, and the
                // machinery reads the first warp slot — a second would be a dead control. The
                // refusal is the command's: a file that already holds two still reads (the first
                // one warps, as it always did)
                if fx.iter().filter(|f| f.warps_time()).count() > 1 {
                    // the one the event held before the command sets its speed; name it
                    let holder = c.fx.iter().find(|f| f.warps_time()).or_else(|| fx.iter().find(|f| f.warps_time()));
                    let name = match holder {
                        Some(FxInstance::Plugin(p)) => p.manifest().id.to_string(),
                        _ => String::new(),
                    };
                    return Err(CommandError::TwoTimeWarps(*id, name));
                }
            }
            Command::SetGeometry { id, pos, .. } => {
                let c = find(*id)?;
                if *pos > c.fx.len() {
                    return Err(CommandError::InvalidClip(ProjectError::BadGeometryPos(*id)));
                }
            }
            Command::SetMasks { id, masks } => {
                let c = find(*id)?;
                crate::check_event_masks(*id, c.kind, c.fx.len(), masks)
                    .map_err(CommandError::InvalidClip)?;
            }
            Command::SetTrackers { id, trackers } => {
                let c = find(*id)?;
                crate::tracker::validate_on(c.kind, *id, trackers).map_err(|e| CommandError::InvalidClip(ProjectError::Trackers(e)))?;
            }
            Command::MapFxSlots { id, .. } => {
                find(*id)?;
            }
            Command::SetFxIn { id, fx_in } => {
                let c = find(*id)?;
                if !crate::key_sources(&c.fx, fx_in).is_empty() {
                    return Err(CommandError::SidechainOnClip);
                }
                // a composition's picture is no source yet (second-source-input): refused here, where it is SET
                if let Some(slot) = crate::sources::instance_picture(p, &c.fx, fx_in, &|m| p.sequence(m).is_some()) {
                    return Err(CommandError::InvalidClip(ProjectError::BadSource(*id, slot, crate::sources::SourceWhy::InstancePicture)));
                }
                crate::fx_graph::check_lane(&c.fx, fx_in, c.geometry_pos, c.kind == crate::ClipKind::Audio)
                    .map_err(|e| CommandError::InvalidClip(ProjectError::BadGraph(*id, e.slot, e.why)))?;
            }
            Command::SetTrackFxIn { id, fx_in } => {
                let Some(t) = p.track(*id) else {
                    return Err(CommandError::TrackNotFound(*id));
                };
                crate::fx_graph::check_lane(&t.fx, fx_in, 0, t.kind == crate::LaneKind::Audio)
                    .map_err(|e| CommandError::InvalidClip(ProjectError::BadTrackGraph(*id, e.slot, e.why)))?;
                check_track_keys(p, *id, &t.fx, fx_in)?;
            }
            Command::SetTrackMasks { id, masks } => {
                let Some(t) = p.track(*id) else {
                    return Err(CommandError::TrackNotFound(*id));
                };
                crate::check_track_mask_list(*id, t.kind, masks).map_err(CommandError::InvalidClip)?;
            }
            Command::SetFxAuto { id, auto } => {
                let c = find(*id)?;
                crate::check_fx_auto_on(*id, auto, crate::keys_may_precede_material(&c.fx))
                    .map_err(CommandError::InvalidClip)?;
            }
            // a slip never takes a member of the group before its material's start
            Command::Slip { id, delta } => {
                let c = find(*id)?;
                let group = c.link_group;
                // ... nor past its known end (D5, R5): the trim's own limit, `trim_max_end_in`, at the new entry
                let member = |m: &&ClipEvent| m.id == *id || (group.is_some() && m.link_group == group);
                for m in p.clips.iter().filter(member) {
                    if (m.source_in + *delta).0 < 0 {
                        return Err(CommandError::TooShort);
                    }
                    let mut moved = m.clone();
                    crate::slip_entry(&mut moved, *delta);
                    if crate::trim_max_end_in(&moved, p.media_duration(m.media)) < m.start + m.duration {
                        return Err(CommandError::TooShort);
                    }
                }
            }
            Command::StretchClip { id, edge, to } => {
                let c = find(*id)?;
                let refused = |e: crate::stretch::Refused| match e {
                    crate::stretch::Refused::TooShort => CommandError::TooShort,
                    crate::stretch::Refused::Rate => CommandError::RateOutOfRange(*id),
                    crate::stretch::Refused::Frozen => CommandError::NothingToStretch(*id),
                };
                // one k, the named event's; every member checked at it (S1)
                let (num, den) = crate::stretch::ratio(c, *edge, *to).map_err(refused)?;
                let fixed = crate::stretch::fixed_edge(c, *edge);
                let group = c.link_group;
                for m in p.clips.iter().filter(|m| m.id == *id || (group.is_some() && m.link_group == group)) {
                    let place = if m.id == *id {
                        crate::stretch::span_after(m, *edge, *to)
                    } else {
                        crate::stretch::member_span(m, fixed, num, den)
                    };
                    crate::stretch::check_member(m, num, den, place.1).map_err(refused)?;
                }
            }
            Command::MoveForeign { key, .. } => {
                if !p.foreign.iter().any(|f| f.key == *key) {
                    return Err(CommandError::ForeignNotFound(*key));
                }
            }
            Command::SetTimelineEnd { end } => {
                if end.is_some_and(|e| e.0 < 0) {
                    return Err(CommandError::TooShort);
                }
            }
            Command::TrimStart { id, new_start } => {
                let c = find(*id)?;
                let end = c.start + c.duration;
                if end - *new_start < MIN_CLIP_DURATION {
                    return Err(CommandError::TooShort);
                }
                // source_in cannot go negative (for reversed, the left trim
                // does not touch source_in — item 16). The SAME function computes it as the mutation:
                // otherwise validation and the edit would diverge on a stretched
                // clip (R.39).
                if !slice_fits_source(c, TickRange::new(*new_start, end)) {
                    return Err(CommandError::TooShort);
                }
            }
            Command::TrimEnd { id, new_end } => {
                let c = find(*id)?;
                if *new_end - c.start < MIN_CLIP_DURATION {
                    return Err(CommandError::TooShort);
                }
                // for reversed, extending to the right pulls source_in down (item 16)
                if c.reversed && (c.source_in + (c.start + c.duration - *new_end)).0 < 0 {
                    return Err(CommandError::TooShort);
                }
            }
            Command::Split { id, at, new_id, .. } => {
                let c = find(*id)?;
                if p.clips.iter().any(|x| x.id == *new_id) {
                    return Err(CommandError::IdInUse(new_id.0));
                }
                let r = Self::clip_range(c);
                if !(r.contains(*at)
                    && (*at - r.start) >= MIN_CLIP_DURATION
                    && (r.end - *at) >= MIN_CLIP_DURATION)
                {
                    return Err(CommandError::SplitOutside);
                }
            }
            Command::AddHold { id, at, len, insert } => {
                let c = find(*id)?;
                let r = Self::clip_range(c);
                // the hold takes the event's next `len` (unless inserted): the moment stays inside what is left of it
                if len.0 <= 0 || !r.contains(*at) || (!*insert && *at > r.end - *len) {
                    return Err(CommandError::SplitOutside);
                }
                // a moment inside a hold already there is that hold's frame: the edit lengthens it
            }
            Command::LinkClips { ids, .. } => {
                for id in ids {
                    find(*id)?;
                }
            }
            Command::AddTransition(t) => {
                if p.transitions.iter().any(|x| x.id == t.id) {
                    return Err(CommandError::IdInUse(t.id.0));
                }
                check_transition_full(p, t, None).map_err(CommandError::InvalidTransition)?;
            }
            Command::RemoveTransition { id } => {
                if !p.transitions.iter().any(|t| t.id == *id) {
                    return Err(CommandError::TransitionNotFound(*id));
                }
            }
            Command::SetTransition(t) => {
                if !p.transitions.iter().any(|x| x.id == t.id) {
                    return Err(CommandError::TransitionNotFound(t.id));
                }
                check_transition_full(p, t, Some(t.id)).map_err(CommandError::InvalidTransition)?;
            }
            Command::AddMarker { at, duration } => {
                if p.markers.iter().any(|m| m.t == *at) {
                    return Err(CommandError::MarkerExists(*at));
                }
                if duration.0 < 0 {
                    return Err(CommandError::TooShort);
                }
            }
            Command::RemoveMarker { at } => {
                if !p.markers.iter().any(|m| m.t == *at) {
                    return Err(CommandError::MarkerNotFound(*at));
                }
            }
            Command::SetMarkerKind { at, kind } => {
                if !p.markers.iter().any(|m| m.t == *at) {
                    return Err(CommandError::MarkerNotFound(*at));
                }
                if kind.is_programs() {
                    return Err(CommandError::MarkerKindRefused("a check's or a transcript's marker is made by its run"));
                }
            }
            Command::ReplaceMarkersOfKind { kind, markers } => {
                // a run replaces its own: a check's, a transcript's, a role's sections; the person's and his chapters never
                if kind.is_mine() || *kind == MarkerKind::Chapter {
                    return Err(CommandError::MarkerKindRefused("a run never makes or removes the person's markers or chapters"));
                }
                if markers.iter().any(|m| !m.kind.same_source(kind) || m.duration.0 < 0) {
                    return Err(CommandError::MarkerKindRefused("a run's marker of another source"));
                }
            }
            Command::SetMarkerDuration { at, duration } => {
                if !p.markers.iter().any(|m| m.t == *at) {
                    return Err(CommandError::MarkerNotFound(*at));
                }
                if duration.0 < 0 {
                    return Err(CommandError::TooShort);
                }
            }
            Command::SetMarkerName { at, name } => {
                // one namespace with the areas (R.35 item 2)
                if !name.is_empty()
                    && p.markers.iter().any(|m| m.t == *at && m.duration.0 > 0)
                    && p.taken_names().iter().any(|t| t == name)
                    && !p.markers.iter().any(|m| m.t == *at && m.name == *name)
                {
                    return Err(CommandError::NameTaken(name.clone()));
                }
                if !p.markers.iter().any(|m| m.t == *at) {
                    return Err(CommandError::MarkerNotFound(*at));
                }
            }
            Command::SetMarkerNote { at, .. } => {
                if !p.markers.iter().any(|m| m.t == *at) {
                    return Err(CommandError::MarkerNotFound(*at));
                }
            }
            Command::MoveMarker { from, to } => {
                if !p.markers.iter().any(|m| m.t == *from) {
                    return Err(CommandError::MarkerNotFound(*from));
                }
                if p.markers.iter().any(|m| m.t == *to) && from != to {
                    return Err(CommandError::MarkerExists(*to));
                }
            }
            Command::InsertTrack { .. } => {}
            Command::RemoveTrack { kind, at } => {
                let n = p.lanes(*kind);
                if *at >= n {
                    return Err(CommandError::TrackMissing(*kind, *at));
                }
                if matches!(kind, LaneKind::Video | LaneKind::Audio) && n <= 1 {
                    return Err(CommandError::LastTrack(*kind));
                }
            }
            Command::SetTrackFx { id, fx, bypass } => {
                if p.track(*id).is_none() {
                    return Err(CommandError::TrackNotFound(*id));
                }
                if bypass.len() > fx.len() {
                    return Err(CommandError::TrackPropOutOfRange(*id));
                }
                // the track’s chain is ONLY audio or only video, by its kind: a video effect on an
                // audio track would be a dead slot
                let kind = p.track(*id).map(|t| t.kind);
                let wrong = fx.iter().any(|f| match kind {
                    Some(LaneKind::Audio) => f.class() != FxClass::Audio,
                    Some(LaneKind::Video) => f.class() == FxClass::Audio,
                    _ => true,
                });
                if wrong {
                    return Err(CommandError::TrackPropOutOfRange(*id));
                }
                // SIDECHAIN KEY (R.65): only to ITS OWN reel, only an audio track,
                // not to itself and without a cycle. The refusal is named:
                // a silent “the key did not work” would be worse than an error.
                let fx_in = p.track(*id).map(|t| t.fx_in.clone()).unwrap_or_default();
                check_track_keys(p, *id, fx, &fx_in)?;
            }
            Command::SetTrackFxOff { id, .. } => {
                if p.track(*id).is_none() {
                    return Err(CommandError::TrackNotFound(*id));
                }
            }
            Command::SetTrackProps { id, props } => {
                if p.track(*id).is_none() {
                    return Err(CommandError::TrackNotFound(*id));
                }
                if !props.opacity.is_finite()
                    || !(0.0..=1.0).contains(&props.opacity)
                    || !props.gain_db.is_finite()
                    || !(TRACK_GAIN_MIN_DB..=TRACK_GAIN_MAX_DB).contains(&props.gain_db)
                    || !props.height.is_finite()
                    || props.height < 0.0
                    || !crate::sound_link_ok(&p.tracks, *id, props.sound)
                {
                    return Err(CommandError::TrackPropOutOfRange(*id));
                }
            }
            // A ROLE on things (auto-ducking-by-role D9.2): every name must be a real address,
            // and a role names itself.
            Command::SetRole { clips, tracks, markers, areas, role } => {
                if role.as_deref().is_some_and(|r| r.trim().is_empty()) {
                    return Err(CommandError::RoleUnnamed);
                }
                for id in clips {
                    if p.clips.iter().all(|c| c.id != *id) {
                        return Err(CommandError::ClipNotFound(*id));
                    }
                }
                for id in tracks {
                    if p.track(*id).is_none() {
                        return Err(CommandError::TrackNotFound(*id));
                    }
                }
                for at in markers {
                    let m = p.markers.iter().find(|m| m.t == *at).ok_or(CommandError::MarkerNotFound(*at))?;
                    // the program's run kinds are never the person's to mark (marker-kinds D1)
                    if matches!(m.kind, crate::MarkerKind::Check { .. } | crate::MarkerKind::Speech { .. }) {
                        return Err(CommandError::MarkerKindRefused("a run's marker takes no role"));
                    }
                }
                for name in areas {
                    if p.areas.iter().all(|a| a.name != *name) {
                        return Err(CommandError::AreaNotFound(name.clone()));
                    }
                }
            }
            // AUTO-DUCKING (auto-ducking-by-role D1/D2): an audio track, values in range, the
            // key's tracks real audio tracks of this reel and not itself; a cycle — refused by
            // name (t3914).
            Command::SetDucking { track, ducking } => {
                let t = p.track(*track).ok_or(CommandError::TrackNotFound(*track))?;
                if let Some(d) = ducking {
                    if !crate::roles::ducking_track_ok(t) {
                        return Err(CommandError::DuckingTrack(*track));
                    }
                    if !d.valid() {
                        return Err(CommandError::DuckingRange(*track));
                    }
                    for k in &d.content.key.tracks {
                        let ok = *k != *track && p.track(*k).is_some_and(|t| t.kind == LaneKind::Audio);
                        if !ok {
                            return Err(CommandError::SidechainKeyInvalid(*k));
                        }
                    }
                    // the key graph must stay open (D2, t3914): a listed track, or a track whose
                    // events effectively carry a key role, is an edge; a way back to this track
                    // is a circle the render could never resolve — refused by name
                    if let Some(c) = crate::roles::ducking_cycle(p, *track, &d.content.key) {
                        return Err(CommandError::SidechainCycle(c));
                    }
                }
            }
            // The person's palette (auto-ducking-by-role D3): names are the addresses.
            Command::SetRoles { roles } => {
                for r in roles {
                    if r.name.trim().is_empty() {
                        return Err(CommandError::RoleUnnamed);
                    }
                    if roles.iter().filter(|x| x.name == r.name).count() > 1 {
                        return Err(CommandError::RoleTaken(r.name.clone()));
                    }
                }
            }

            Command::RemoveMedia { id } => {
                if p.file(*id).is_none() {
                    return Err(CommandError::MediaNotFound(*id));
                }
                // ACROSS THE WHOLE TREE, not only the root (R.50): a file that stands
                // only inside a reel would be deleted silently, and the events would hang
                // on a nonexistent address — it would surface a week later
                if p.sequence_uses(*id) > 0 {
                    return Err(CommandError::MediaInUse(*id));
                }
                // a morpher with a substitution on this media also holds it
                if p.morphers
                    .iter()
                    .chain(p.sequences.iter().flat_map(|s| s.morphers.iter()))
                    .any(|m| m.media_refs().any(|x| x == *id))
                {
                    return Err(CommandError::MediaInUse(*id));
                }
            }
            Command::AddSequence { id, name } => {
                if p.source(*id).is_some() {
                    return Err(CommandError::IdInUse(id.0));
                }
                if name.trim().is_empty() {
                    return Err(CommandError::InvalidClip(ProjectError::SequenceUnnamed(*id)));
                }
            }
            Command::RemoveSequence { id } => {
                if p.sequence(*id).is_none() {
                    return Err(CommandError::SequenceNotFound(*id));
                }
                let used = p.sequence_uses(*id);
                if used > 0 {
                    return Err(CommandError::SequenceInUse(*id, used));
                }
            }
            Command::RenameSequence { id, name } => {
                if p.sequence(*id).is_none() {
                    return Err(CommandError::SequenceNotFound(*id));
                }
                if name.trim().is_empty() {
                    return Err(CommandError::InvalidClip(ProjectError::SequenceUnnamed(*id)));
                }
            }
            Command::SetSequenceSettings { id, raster, fps, .. } => {
                let Some(s) = p.sequence(*id) else {
                    return Err(CommandError::SequenceNotFound(*id));
                };
                let mut probe = s.clone();
                probe.raster = *raster;
                probe.fps = *fps;
                if !probe.settings_ok() {
                    return Err(CommandError::InvalidClip(ProjectError::BadSequenceSettings(*id)));
                }
            }
            Command::SetSequenceContent { id, content } => {
                if p.sequence(*id).is_none() {
                    return Err(CommandError::SequenceNotFound(*id));
                }
                if content.id != *id {
                    return Err(CommandError::SequenceNotFound(content.id));
                }
                // the number of tracks in a reel is not less than what its events occupy:
                // “SetLanes will not orphan clips” must hold here too
                let need = |k: ClipKind| {
                    content.clips.iter().filter(|c| c.kind == k).map(|c| c.lane + 1).max()
                };
                if content.lanes(LaneKind::Video) < need(ClipKind::Video).unwrap_or(1).max(1)
                    || content.lanes(LaneKind::Audio) < need(ClipKind::Audio).unwrap_or(1).max(1)
                {
                    return Err(CommandError::LanesTooFew);
                }
            }
            Command::SetClipMedia { id, media } => {
                if !p.clips.iter().any(|c| c.id == *id) {
                    return Err(CommandError::ClipNotFound(*id));
                }
                if p.source(*media).is_none() {
                    return Err(CommandError::MediaNotFound(*media));
                }
            }
            // Publication is checked by the SAME code as the validation of the file:
            // there cannot be a second rule for “what counts as a live target”.
            Command::PublishParam { seq, param } => {
                // The reserved handles of a multicam composition are carried BY
                // CONSTRUCTION (multicam-convenience D1): no publication over
                // them, by the ID, before any other check names them.
                if crate::multicam::is_reserved(param.id) {
                    return Err(CommandError::ReservedPub(param.id));
                }
                let set = Self::published_slot(p, scope, *seq)
                    .ok_or(CommandError::SequenceNotFound(*seq))?;
                if set.iter().any(|x| x.id == param.id) {
                    return Err(CommandError::IdInUse(param.id.0));
                }
                Self::check_published_on(p, scope, *seq, param)?;
            }
            Command::SetPublished { seq, param } => {
                if crate::multicam::is_reserved(param.id) {
                    return Err(CommandError::ReservedPub(param.id));
                }
                let set = Self::published_slot(p, scope, *seq)
                    .ok_or(CommandError::SequenceNotFound(*seq))?;
                if !set.iter().any(|x| x.id == param.id) {
                    return Err(CommandError::PublishedNotFound(param.id));
                }
                Self::check_published_on(p, scope, *seq, param)?;
            }
            Command::UnpublishParam { seq, id } => {
                if crate::multicam::is_reserved(*id) {
                    return Err(CommandError::ReservedPub(*id));
                }
                let set = Self::published_slot(p, scope, *seq)
                    .ok_or(CommandError::SequenceNotFound(*seq))?;
                if !set.iter().any(|x| x.id == *id) {
                    return Err(CommandError::PublishedNotFound(*id));
                }
            }
            Command::ReorderPublished { seq, order } => {
                // A PERMUTATION, not an edit of the set: the order must be a permutation of exactly
                // what is declared, otherwise the command would silently lose or duplicate
                // handles.
                let set = Self::published_slot(p, scope, *seq)
                    .ok_or(CommandError::SequenceNotFound(*seq))?;
                let mut a: Vec<u64> = order.iter().map(|x| x.0).collect();
                let mut b: Vec<u64> = set.iter().map(|x| x.id.0).collect();
                a.sort_unstable();
                b.sort_unstable();
                if a != b {
                    return Err(CommandError::PublishedOrderBroken);
                }
            }
            Command::SetOverride { id, ov } => {
                let c = find(*id)?;
                let mut probe = c.clone();
                probe.overrides.retain(|x| x.pub_id != ov.pub_id);
                probe.overrides.push((**ov).clone());
                p.validate_overrides_for(&probe).map_err(CommandError::InvalidClip)?;
            }
            Command::SetAngle { id, what, value } => {
                // the SAME code the file validates with: the reserved handle's
                // value must name a real angle/track of the composition
                let pub_id = match what {
                    crate::multicam::AngleWhat::Picture => crate::multicam::PUB_ANGLE,
                    crate::multicam::AngleWhat::Sound => crate::multicam::PUB_SOUND,
                };
                let c = find(*id)?;
                let mut probe = c.clone();
                probe.overrides.retain(|x| x.pub_id != pub_id);
                probe.overrides.push(Override::value(pub_id, value.clone()));
                p.validate_overrides_for(&probe).map_err(CommandError::InvalidClip)?;
                // the picture half keeps the LINKED sound piece's follow copy
                // equal in the same step (D2): its landing is validated too
                if let (crate::multicam::AngleWhat::Picture, Some(copy)) =
                    (what, crate::multicam::angle_of(value))
                    && let Some(partner) = Self::follow_copy_partner(p, c)
                {
                    let mut probe = partner.clone();
                    probe
                        .overrides
                        .retain(|x| x.pub_id != crate::multicam::PUB_SOUND);
                    probe.overrides.push(Override::value(
                        crate::multicam::PUB_SOUND,
                        crate::multicam::sound_value(crate::multicam::SoundSel::Follow(copy)),
                    ));
                    p.validate_overrides_for(&probe).map_err(CommandError::InvalidClip)?;
                }
            }
            Command::ClearOverride { id, .. } => {
                find(*id)?;
            }
            // The generator values are checked by the SAME code as the validation
            // of the file (`check_clip_gen`): there cannot be a second rule for “what
            // counts as consistent”; were they to diverge, the window
            // would set a state that the project
            // would then refuse to save.
            Command::SetClipGen { id, kind } => {
                let c = find(*id)?;
                let mut probe = c.clone();
                probe.r#gen = kind.clone();
                if kind.is_none() {
                    probe.gen_auto.clear();
                }
                kt_check(p, &probe)?;
            }
            Command::SetClipGenAuto { id, auto } => {
                let c = find(*id)?;
                let mut probe = c.clone();
                probe.gen_auto = auto.clone();
                kt_check(p, &probe)?;
            }
            Command::SetClipGenSource { id, .. } => {
                // the source itself is checked with the reel (`sources::check_reel`, the batch's validation)
                find(*id)?;
            }
            Command::ApplyGenToAll { media, kind, auto } => {
                if p.gen_media_path(*media).is_none() {
                    return Err(CommandError::MediaNotFound(*media));
                }
                let mut probe = ClipEvent {
                    role: None,
                    r#gen: Some(kind.clone()),
                    gen_auto: auto.clone(),
                    media: *media,
                    ..p.clips
                        .iter()
                        .find(|c| c.media == *media)
                        .cloned()
                        .ok_or(CommandError::MediaNotFound(*media))?
                };
                probe.media = *media;
                kt_check(p, &probe)?;
            }
            Command::SetGenSound { media, first_id, first_group, .. } => {
                if p.gen_media_path(*media).is_none() {
                    return Err(CommandError::MediaNotFound(*media));
                }
                if *first_id <= p.max_clip_id() || *first_group <= p.max_group_id() {
                    return Err(CommandError::IdInUse(*first_id));
                }
            }
            Command::SetLoudness { target } => {
                if !target.valid() {
                    return Err(CommandError::InvalidClip(ProjectError::BadLoudness));
                }
            }
            Command::SetProgram { stage } => {
                if stage.is_some_and(|g| !g.valid()) {
                    return Err(CommandError::InvalidClip(ProjectError::BadLoudness));
                }
            }
            Command::SetSettings { settings } => {
                if settings.fps == 0 || kt_time::TICK_HZ % settings.fps as i64 != 0 {
                    return Err(CommandError::InvalidClip(ProjectError::BadFps));
                }
            }
            Command::AddMorpher(m) => {
                if p.morphers.iter().any(|x| x.id == m.id) {
                    return Err(CommandError::IdInUse(m.id.0));
                }
                Self::check_morpher_on(p, m)?;
            }
            Command::SetMorpher(m) => {
                if !p.morphers.iter().any(|x| x.id == m.id) {
                    return Err(CommandError::MorpherNotFound(m.id));
                }
                Self::check_morpher_on(p, m)?;
            }
            Command::RemoveMorpher { id } | Command::BakeMorpher { id } => {
                if !p.morphers.iter().any(|x| x.id == *id) {
                    return Err(CommandError::MorpherNotFound(*id));
                }
            }
            Command::SetLaneOrder { .. } | Command::SetTrimStretchesAuto { .. } => {}
            Command::AddArea(a) => {
                if a.name.trim().is_empty() {
                    return Err(CommandError::AreaUnnamed);
                }
                if p.taken_names().contains(&a.name) {
                    return Err(CommandError::NameTaken(a.name.clone()));
                }
                if a.duration.0 <= 0 {
                    return Err(CommandError::TooShort);
                }
            }
            Command::RemoveArea { name } | Command::SetAreaLanes { name, .. } => {
                if p.area(name).is_none() {
                    return Err(CommandError::AreaNotFound(name.clone()));
                }
            }
            Command::SetAreaRange { name, duration, .. } => {
                if p.area(name).is_none() {
                    return Err(CommandError::AreaNotFound(name.clone()));
                }
                if duration.0 <= 0 {
                    return Err(CommandError::TooShort);
                }
            }
            Command::RenameArea { from, to } => {
                if p.area(from).is_none() {
                    return Err(CommandError::AreaNotFound(from.clone()));
                }
                if to.trim().is_empty() {
                    return Err(CommandError::AreaUnnamed);
                }
                if to != from && p.taken_names().contains(to) {
                    return Err(CommandError::NameTaken(to.clone()));
                }
            }
            Command::AddCamera(c) => {
                if p.cameras.iter().any(|x| x.id == c.id) {
                    return Err(CommandError::IdInUse(c.id.0));
                }
                Self::check_camera_on(c)?;
            }
            Command::SetCamera(c) => {
                if !p.cameras.iter().any(|x| x.id == c.id) {
                    return Err(CommandError::CameraNotFound(c.id));
                }
                Self::check_camera_on(c)?;
            }
            Command::RemoveCamera { id } => {
                if !p.cameras.iter().any(|x| x.id == *id) {
                    return Err(CommandError::CameraNotFound(*id));
                }
            }
        }
        Ok(())
    }

    fn check_morpher_on(p: &Project, m: &MorpherEvent) -> Result<(), CommandError> {
        // an empty list is forbidden ONLY in the mode of frozen targets: for a
        // layer (“everything below”) and for references an empty set is legal —
        // it is simply that right now there is nothing under the morpher
        if let MorphTargets::Clips { ids } = &m.targets {
            if ids.is_empty() {
                return Err(CommandError::MorpherNoTargets);
            }
            for t in ids {
                if !p.clips.iter().any(|c| c.id == *t) {
                    return Err(CommandError::ClipNotFound(*t));
                }
            }
        }
        for mid in m.media_refs() {
            if p.file(mid).is_none() {
                return Err(CommandError::MediaNotFound(mid));
            }
        }
        Ok(())
    }

    /// The check of the DECLARATION of a public parameter by the same code as
    /// the validation of the file (R.59, stage 3).
    ///
    /// The reel is NAMED (R.63 item 11), and the target is searched for in it. The content of
    /// the reel in which you stand lies in the root of the working view — as does the content of the reel
    /// EXPANDED as a BAND, although its set of publications remained in `sequences`. Therefore the search
    /// for the target falls back to the root:
    /// one cannot get this wrong — the resulting document still passes
    /// `validate`, and a foreign target is rejected there.
    fn check_published_on(
        p: &Project,
        scope: Option<MediaId>,
        seq: MediaId,
        param: &PublishedParam,
    ) -> Result<(), CommandError> {
        if param.name.trim().is_empty() {
            return Err(CommandError::InvalidClip(ProjectError::PublishedUnnamed(None, param.id)));
        }
        let in_reel = (scope != Some(seq)).then_some(seq);
        let found = p.addr_type(in_reel, &param.target).or_else(|| p.addr_type(None, &param.target));
        let Some(ty) = found else {
            return Err(CommandError::InvalidClip(ProjectError::PublishedTargetMissing(
                None, param.id,
            )));
        };
        if !ty.same_family(&param.ty) {
            return Err(CommandError::InvalidClip(ProjectError::PublishedTypeMismatch(
                None, param.id,
            )));
        }
        Ok(())
    }

    /// The check of a camera event by the same rules as validate() (R.29):
    /// the command has no right to put into the project what the project would then reject.
    fn check_camera_on(c: &CameraEvent) -> Result<(), CommandError> {
        if c.duration.0 <= 0 {
            return Err(CommandError::InvalidCamera(ProjectError::CameraBadDuration(c.id)));
        }
        let fovs = std::iter::once(c.cam.fov_deg).chain(c.keyframes.iter().map(|k| k.cam.fov_deg));
        for fov in fovs {
            if !(fov > 0.0 && fov < 180.0) {
                return Err(CommandError::InvalidCamera(ProjectError::CameraBadFov(c.id)));
            }
        }
        let sorted = c.keyframes.windows(2).all(|w| w[0].t <= w[1].t);
        if !sorted || c.keyframes.iter().any(|k| !(0.0..=1.0).contains(&k.t)) {
            return Err(CommandError::InvalidCamera(ProjectError::CameraBadKeyframes(c.id)));
        }
        Ok(())
    }

    fn mutate_on(p: &mut Project, scope: Option<MediaId>, cmd: Command) {
        match cmd {
            Command::NoteBirth { .. } => {}
            Command::AddMedia { id, path } => {
                // The generator path carries ONLY the KIND (R.59, stage 2) — and
                // is brought to the canon in the same two places as in
                // `SetMediaPath`. The values arrive separately, on the EVENT:
                // otherwise the very first check would stumble on “the kind of values
                // is not the one in the path”.
                let path = match crate::genmedia::parse_gen_path(&path) {
                    Some(k) => crate::genmedia::gen_kind_path(&k),
                    None => path,
                };
                p.media.push(MediaRef::new(id, path));
            }
            Command::SetStillOrigin { id, origin } => {
                if let Some(m) = p.file_mut(id) {
                    m.still_of = origin;
                }
            }
            Command::SetMediaPath { id, path } => {
                // The generator path carries ONLY the KIND (R.59, stage 2), and this place brings it
                // to the canon: the command remained the door of relink,
                // and for it the path is still opaque,
                // therefore the window may send the full old path as well.
                // The events on this media must remain consistent —
                // otherwise the very first edit would run into `GenKindMismatch`.
                let canon = match crate::genmedia::parse_gen_path(&path) {
                    Some(k) => crate::genmedia::gen_kind_path(&k),
                    None => path,
                };
                if let Some(m) = p.file_mut(id) {
                    m.path = canon;
                }
                let mut touched = std::mem::take(&mut p.clips);
                touched.edit_if(|c| c.media == id, |c| fit_gen_to_media(p, c));
                p.clips = touched;
                for i in 0..p.sequences.len() {
                    let mut cs = std::mem::take(&mut p.sequences[i].clips);
                    cs.edit_if(|c| c.media == id, |c| fit_gen_to_media(p, c));
                    p.sequences[i].clips = cs;
                }
            }
            Command::AddClip(mut c) => {
                p.ensure_tracks(lane_key_of(c.kind), c.lane + 1);
                fit_gen_to_media(p, &mut c);
                p.clips.push(c)
            }
            Command::RemoveClip { id } => {
                p.clips.retain(|c| c.id != id);
                // D5 (v1): we clean the ids out of the frozen targets of the morphers
                p.morphers.edit_if(
                    |m| m.targets.clip_ids().contains(&id),
                    |m| {
                        if let Some(ids) = m.targets.clip_ids_mut() {
                            ids.retain(|t| *t != id);
                        }
                    },
                );
            }
            Command::Slip { id, delta } => {
                let group = p.clips.iter().find(|c| c.id == id).and_then(|c| c.link_group);
                p.clips.edit_if(|c| c.id == id || (group.is_some() && c.link_group == group), |c| slip_entry(c, delta));
            }
            Command::MoveForeign { key, start } => {
                p.foreign.edit_if(|f| f.key == key, |f| f.start = start);
            }
            Command::StretchClip { id, edge, to } => {
                let Some(c) = p.clips.iter().find(|c| c.id == id).cloned() else { return };
                let Ok((num, den)) = crate::stretch::ratio(&c, edge, to) else { return };
                let fixed = crate::stretch::fixed_edge(&c, edge);
                let frame_step = 90_000 / p.settings.fps.max(1) as i64;
                let group = c.link_group;
                let members: Vec<ClipEvent> =
                    p.clips.iter().filter(|m| m.id == id || (group.is_some() && m.link_group == group)).cloned().collect();
                for m in members {
                    let place = if m.id == id {
                        crate::stretch::span_after(&m, edge, to)
                    } else {
                        crate::stretch::member_span(&m, fixed, num, den)
                    };
                    // a slot the stretch adds moves the slots after it: published parameters and links follow (906)
                    let before = m.fx.len();
                    let mut added = None;
                    p.clips.edit_if(|x| x.id == m.id, |x| added = crate::stretch::apply_member(x, num, den, place, frame_step));
                    if let Some(at) = added {
                        crate::slot_addr::remap(p, m.id, &crate::slot_addr::with(before, at));
                    }
                }
            }
            // stored only while it is past the material's end (the file stays byte stable, kt-model AGENTS.md)
            Command::SetTimelineEnd { end } => {
                let material = p.clips.iter().map(|c| c.start + c.duration).max().unwrap_or(Tick(0));
                p.timeline_end = end.filter(|e| *e > material);
            }
            Command::MoveClip { id, new_start, new_lane } => {
                let (group, delta, kind) = {
                    let c = p.clips.iter().find(|c| c.id == id).unwrap();
                    (c.link_group, new_start - c.start, c.kind)
                };
                p.ensure_tracks(lane_key_of(kind), new_lane + 1);
                p.clips.edit_if(
                    |c| c.id == id || (group.is_some() && c.link_group == group),
                    |c| {
                        if c.id == id {
                            c.start = new_start;
                            c.lane = new_lane;
                        } else {
                            // A/V link partners move by the same offset
                            c.start = c.start + delta;
                        }
                    },
                );
            }
            // Trims are applied to the WHOLE link group (v1; item 6 “the magnet falls apart”: a trim of a video edge
            // left the audio partner at its former length).
            // The partners are clamped to their own limits.
            // Reverse (item 16): for a reversed clip source_in lives “from the other end” — TrimStart does
            // NOT touch it, TrimEnd shifts it.
            Command::TrimStart { id, new_start } => {
                // the option “stretch the animation together with the event” (R.40):
                // OFF by default — the key stays on its frame
                let stretch = p.trim_stretches_auto;
                let group = p.clips.iter().find(|c| c.id == id).and_then(|c| c.link_group);
                p.clips.edit_if(|c| c.id == id || (group.is_some() && c.link_group == group), |c| {
                    let max_start = c.start + c.duration - MIN_CLIP_DURATION;
                    let ns = Tick(new_start.0.clamp(trim_min_start(c).0, max_start.0));
                    // geometry and material — by ONE rule (R.39):
                    // for a stretched clip, `source_in` moves along the integral
                    // of the speed, not by the length of the piece
                    let (span_old, anchor_old) = (crate::clip_material_span(c), c.source_in);
                    *c = clip_slice(c, TickRange::new(ns, c.start + c.duration), c.id);
                    if stretch {
                        let span_new = crate::clip_material_span(c);
                        crate::stretch_auto_span(c, anchor_old, span_old, span_new);
                    }
                });
            }
            Command::TrimEnd { id, new_end } => {
                let stretch = p.trim_stretches_auto;
                let group = p.clips.iter().find(|c| c.id == id).and_then(|c| c.link_group);
                // we take media lengths BEFORE the loop: inside `p.clips` is borrowed
                // mutably, and `media_duration` looks into the same project
                let lens: Vec<(ClipId, Option<Tick>)> = p
                    .clips
                    .iter()
                    .filter(|c| c.id == id || (group.is_some() && c.link_group == group))
                    .map(|c| (c.id, p.media_duration(c.media)))
                    .collect();
                p.clips.edit_if(|c| c.id == id || (group.is_some() && c.link_group == group), |c| {
                    let media_len =
                        lens.iter().find(|(cid, _)| *cid == c.id).and_then(|(_, l)| *l);
                    let min_end = c.start + MIN_CLIP_DURATION;
                    // The edge of the material is the same stop as its start (R.63).
                    // The limit is NOT LESS than the current end:
                    // an event that is already longer than the material
                    // (files before R.63) is moved within what has been
                    // made and is trimmed freely — the event itself is not shortened (rule 20); only
                    // it is no longer allowed to grow further.
                    let was_end = (c.start + c.duration).0;
                    let limit = trim_max_end_in(c, media_len).0.max(was_end);
                    let ne = Tick(new_end.0.max(min_end.0).min(limit));
                    let (span_old, anchor_old) = (crate::clip_material_span(c), c.source_in);
                    *c = clip_slice(c, TickRange::new(c.start, ne), c.id);
                    if stretch {
                        let span_new = crate::clip_material_span(c);
                        crate::stretch_auto_span(c, anchor_old, span_old, span_new);
                    }
                });
            }
            Command::Split { id, at, new_id, new_group } => {
                // the pieces rule is ONE for the whole project — `clip_slice`
                // (reverse, item 16: the left half plays the TAIL of the source)
                let c = Self::clip_mut_on(p, id).clone();
                let body = TickRange::new(c.start, c.start + c.duration);
                *Self::clip_mut_on(p, id) = clip_slice(&c, TickRange::new(body.start, at), id);
                let mut right = clip_slice(&c, TickRange::new(at, body.end), new_id);
                right.link_group = new_group;
                p.clips.push(right);
                Self::after_cut(p, id, &[new_id], new_id);
            }
            Command::AddHold { id, at, len, insert } => {
                let c = Self::clip_mut_on(p, id).clone();
                let body = TickRange::new(c.start, c.start + c.duration);
                // ripple off: the event's last `len` goes (its holds and material as a trim takes them), then the hold
                // stands at `at` and the event is as long as before; inserted, the event grows by the hold
                let kept = if insert { body.end } else { body.end - len };
                let mut held = clip_slice(&c, TickRange::new(body.start, kept), id);
                crate::add_hold(&mut held, at, len);
                *Self::clip_mut_on(p, id) = held;
            }
            Command::SetTrimStretchesAuto { on } => p.trim_stretches_auto = on,
            Command::SetGain { id, gain_db } => {
                // the person's part, and his alone: the computed list is not read and not touched
                // (program-loudness-levels D10, t4540)
                Self::clip_mut_on(p, id).gain_db = gain_db;
            }
            Command::SetLevels { auto_level, levels, reels } => {
                p.auto_level = auto_level;
                // The job addresses the CONTAINERS — the root and every reel by id — not the
                // working view. Standing inside a reel, the entry's exchange holds the reel's
                // list in the root's slot and the root's in the reel's (`swap_reel`): the two
                // trade back here, so each container carries what the job named for it,
                // wherever the person stands (program-loudness-levels D10/D12).
                let mut root = levels;
                let mut reels = reels;
                let edited = if scope.is_some() {
                    reels.iter().position(|(id, _)| Some(*id) == scope)
                } else {
                    None
                };
                let reel_ls = edited.map(|i| reels.remove(i).1);
                match scope {
                    None => p.levels = root,
                    Some(band) => {
                        // the root's list into the reel's slot, the reel's own (named) into the
                        // root's slot; a reel the job named no list for keeps its own
                        if let Some(s) = p.sequence_mut(band) {
                            s.levels = std::mem::take(&mut root);
                        } else {
                            p.levels = root;
                        }
                        if let Some(ls) = reel_ls {
                            p.levels = ls;
                        }
                    }
                }
                for (id, ls) in reels {
                    if let Some(s) = p.sequence_mut(id) {
                        s.levels = ls;
                    }
                }
            }
            Command::SetOpacity { id, opacity } => {
                Self::clip_mut_on(p, id).opacity = opacity.clamp(0.0, 1.0)
            }
            Command::SetGeometry { id, geometry, pos, auto } => {
                let c = Self::clip_mut_on(p, id);
                c.geometry = geometry;
                c.geometry_pos = pos.min(c.fx.len());
                c.geometry_auto = auto;
            }
            Command::SetFxOff { id, off } => Self::clip_mut_on(p, id).fx_off = off,
            Command::SetReversed { id, reversed } => Self::clip_mut_on(p, id).reversed = reversed,
            Command::SetFxBypass { id, bypass } => {
                Self::clip_mut_on(p, id).fx_bypass = bypass;
                sync_warp_to_link_group(p, id);
                sync_pairs_to_link_group(p, id);
            }
            Command::SetFx { id, fx } => {
                let c = Self::clip_mut_on(p, id);
                // the chain has changed — the curves of the extra slots drop out (R.30);
                // the editor itself handles the reordering of slots and sends SetFxAuto
                // within the same gesture
                c.fx_auto.truncate(fx.len());
                // …and so do the masks of the extra slots (shape-masks)
                c.masks.slots.truncate(fx.len());
                c.masks.canonicalize();
                // …and so does the wiring (fx-graph-dag): a gesture that moves slots of a graph
                // sends `SetFxIn` in the same batch, whose validation sees the two together
                crate::fx_graph::canonical(&mut c.fx_in, fx.len());
                // the leading “Geometry” node (R.62) stood behind the end of
                // the shortened chain — it is pressed against its end
                c.geometry_pos = c.geometry_pos.min(fx.len());
                c.fx = fx;
                sync_warp_to_link_group(p, id);
                sync_pairs_to_link_group(p, id);
            }
            Command::SetMasks { id, mut masks } => {
                masks.canonicalize();
                Self::clip_mut_on(p, id).masks = masks;
            }
            Command::SetTrackers { id, trackers } => {
                Self::clip_mut_on(p, id).trackers = trackers;
            }
            Command::SetTrackMasks { id, masks } => {
                if let Some(t) = p.track_mut(id) {
                    t.masks = masks;
                }
            }
            Command::MapFxSlots { id, to } => crate::slot_addr::remap(p, id, &to),
            Command::SetFxIn { id, mut fx_in } => {
                let c = Self::clip_mut_on(p, id);
                crate::fx_graph::canonical(&mut fx_in, c.fx.len());
                c.fx_in = fx_in;
                // a rewire can move the warp between the trunk and an arm: the pair's speed is the
                // trunk's (fx-graph-dag D2)
                sync_warp_to_link_group(p, id);
            }
            Command::SetTrackFxIn { id, mut fx_in } => {
                if let Some(t) = p.track_mut(id) {
                    crate::fx_graph::canonical(&mut fx_in, t.fx.len());
                    t.fx_in = fx_in;
                }
            }
            Command::SetFxAuto { id, auto } => {
                Self::clip_mut_on(p, id).fx_auto = auto;
                sync_warp_to_link_group(p, id);
                sync_pairs_to_link_group(p, id);
            }
            Command::SetClipGen { id, kind } => {
                let c = Self::clip_mut_on(p, id);
                if kind.is_none() {
                    c.gen_auto.clear();
                }
                c.r#gen = kind;
                sync_gen_to_link_group(p, id);
            }
            Command::SetClipGenAuto { id, auto } => {
                Self::clip_mut_on(p, id).gen_auto = auto;
                sync_gen_to_link_group(p, id);
            }
            Command::SetClipGenSource { id, source } => {
                Self::clip_mut_on(p, id).gen_source = source;
            }
            Command::ApplyGenToAll { media, kind, auto } => {
                let apply = |clips: &mut Events<ClipEvent>| {
                    clips.edit_if(
                        |c| c.media == media,
                        |c| {
                            c.r#gen = Some(kind.clone());
                            c.gen_auto = auto.clone();
                        },
                    );
                };
                apply(&mut p.clips);
                for s in &mut p.sequences {
                    apply(&mut s.clips);
                }
            }
            Command::SetGenSound { media, only, sounds, first_id, first_group, strips } => {
                let mut ids = GenSoundIds { clip: first_id, group: first_group };
                set_gen_sound(&mut p.clips, &mut p.morphers, &mut p.transitions, (media, only, sounds, &strips), &mut ids);
                let lanes = u32::from(p.clips.iter().any(|c| c.kind == ClipKind::Audio));
                p.ensure_tracks(LaneKind::Audio, lanes);
                for s in &mut p.sequences {
                    set_gen_sound(&mut s.clips, &mut s.morphers, &mut s.transitions, (media, only, sounds, &[]), &mut ids);
                    s.ensure_tracks(LaneKind::Audio, u32::from(s.clips.iter().any(|c| c.kind == ClipKind::Audio)));
                }
                p.assign_track_ids();
            }
            Command::LinkClips { ids, group } => {
                p.clips.edit_if(|c| ids.contains(&c.id), |c| c.link_group = Some(group));
            }
            Command::UnlinkClip { id } => Self::clip_mut_on(p, id).link_group = None,
            Command::AddTransition(t) => p.transitions.push(t),
            Command::RemoveTransition { id } => p.transitions.retain(|t| t.id != id),
            Command::SetTransition(t) => {
                if let Some(slot) = p.transitions.edit_where(|x| x.id == t.id) {
                    *slot = t;
                }
            }
            Command::AddMarker { at, duration } => {
                let i = p.markers.partition_point(|m| m.t < at);
                p.markers.insert(i, Marker { duration, ..Marker::at(at) });
            }
            Command::RemoveMarker { at } => p.markers.retain(|m| m.t != at),
            Command::SetMarkerName { at, name } => {
                if let Some(m) = p.markers.iter_mut().find(|m| m.t == at) {
                    m.name = name;
                }
            }
            Command::SetMarkerNote { at, note } => {
                if let Some(m) = p.markers.iter_mut().find(|m| m.t == at) {
                    m.note = note;
                }
            }
            Command::MoveMarker { from, to } => {
                // name, duration, color and note move TOGETHER with the marker
                let moved =
                    p.markers.iter().find(|m| m.t == from).cloned().unwrap_or(Marker::at(from));
                p.markers.retain(|m| m.t != from);
                let i = p.markers.partition_point(|m| m.t < to);
                p.markers.insert(i, Marker { t: to, ..moved });
            }
            Command::SetMarkerDuration { at, duration } => {
                if let Some(m) = p.markers.iter_mut().find(|m| m.t == at) {
                    m.duration = duration;
                }
            }
            Command::SetMarkerKind { at, kind } => {
                if let Some(m) = p.markers.iter_mut().find(|m| m.t == at) {
                    m.kind = kind;
                }
            }
            Command::ReplaceMarkersOfKind { kind, markers } => {
                p.markers.retain(|m| !m.kind.same_source(&kind));
                let step = Tick(90_000 / p.settings.fps.max(1) as i64);
                for mut m in markers {
                    while p.markers.iter().any(|o| o.t == m.t) {
                        m.t = m.t + step;
                    }
                    let i = p.markers.partition_point(|o| o.t < m.t);
                    p.markers.insert(i, m);
                }
            }
            Command::InsertTrack { kind, at, copy_props_of } => {
                p.insert_track(kind, at);
                if let Some(tpl) = copy_props_of
                    && let Some(src) = p.find_track(tpl)
                {
                    let src = src.clone();
                    // the new track stands at rank `at` right after the insert
                    if let Some(dst) = p.track_at_mut(kind, at) {
                        let id = dst.id;
                        *dst = src;
                        dst.id = id;
                        dst.kind = kind;
                        dst.sound = None; // the row pairing is the source document's
                    }
                }
            }
            Command::RemoveTrack { kind, at } => p.remove_track(kind, at),
            Command::SetTrackProps { id, props } => {
                // the fader is the person's part: the computed list is not touched (D10, t4540)
                let was = p.track(id).and_then(|t| t.sound);
                if let Some(t) = p.track_mut(id) {
                    t.set_props(&props);
                }
                if was != props.sound {
                    relink_track_sound(p, id, was);
                }
            }
            Command::SetTrackFx { id, fx, bypass } => {
                let had_pair = p.track(id).is_some_and(|t| !track_halves(&t.fx).is_empty());
                if let Some(t) = p.track_mut(id) {
                    crate::fx_graph::canonical(&mut t.fx_in, fx.len());
                    t.fx = fx;
                    t.fx_bypass = bypass;
                }
                sync_pairs_to_sound_track(p, id, had_pair);
            }
            // A role on things (auto-ducking-by-role D9.2): one command, one step. The events go
            // through their shared cells (`edit_if` — only a hit copies).
            Command::SetRole { clips, tracks, markers, areas, role } => {
                let r = role.clone();
                p.clips.edit_if(|c| clips.contains(&c.id), |c| c.role = r.clone());
                for id in tracks {
                    if let Some(t) = p.track_mut(id) {
                        t.role = role.clone();
                    }
                }
                for at in markers {
                    if let Some(m) = p.markers.iter_mut().find(|m| m.t == at) {
                        m.kind = match &role {
                            Some(r) => crate::MarkerKind::Section { role: r.clone() },
                            None => crate::MarkerKind::Mine,
                        };
                    }
                }
                for name in areas {
                    if let Some(a) = p.areas.iter_mut().find(|a| a.name == name) {
                        a.role = role.clone();
                    }
                }
            }
            Command::SetDucking { track, ducking } => {
                if let Some(t) = p.track_mut(track) {
                    t.ducking = ducking.clone();
                }
            }
            Command::SetRoles { roles } => {
                p.roles = roles.clone();
            }
            Command::SetTrackFxOff { id, off } => {
                if let Some(t) = p.track_mut(id) {
                    t.fx_off = off;
                }
            }
            Command::SetLaneOrder { order } => {
                p.set_lane_order(&order);
            }
            Command::RemoveMedia { id } => p.media.retain(|m| m.id != id),
            Command::AddSequence { id, name } => {
                p.sequences.push(Sequence::new(id, name));
                p.assign_track_ids();
            }
            Command::RemoveSequence { id } => p.sequences.retain(|s| s.id != id),
            Command::SetSequenceSettings { id, raster, fps, precision } => {
                if let Some(s) = p.sequence_mut(id) {
                    s.raster = raster;
                    s.fps = fps;
                    s.precision = precision;
                }
            }
            Command::RenameSequence { id, name } => {
                if let Some(s) = p.sequence_mut(id) {
                    s.name = name;
                }
            }
            Command::SetSequenceContent { id, content } => {
                if let Some(slot) = p.sequences.iter_mut().find(|s| s.id == id) {
                    *slot = *content;
                }
            }
            Command::SetClipMedia { id, media } => {
                let mut c = Self::clip_mut_on(p, id).clone();
                c.media = media;
                fit_gen_to_media(p, &mut c);
                // The instance moved to ANOTHER reel — someone else’s
                // overrides on it mean nothing.
                c.overrides.clear();
                *Self::clip_mut_on(p, id) = c;
            }
            Command::PublishParam { seq, param } => {
                if let Some(set) = Self::published_slot_mut(p, scope, seq) {
                    set.push(*param);
                }
            }
            Command::SetPublished { seq, param } => {
                if let Some(slot) = Self::published_slot_mut(p, scope, seq)
                    .and_then(|set| set.iter_mut().find(|x| x.id == param.id))
                {
                    *slot = *param;
                }
            }
            Command::UnpublishParam { seq, id } => {
                // The overrides of a removed handle are deleted by `reconcile_published`
                // in the SAME history step — across the whole document at once,
                // not only where this command reached.
                if let Some(set) = Self::published_slot_mut(p, scope, seq) {
                    set.retain(|x| x.id != id);
                }
            }
            Command::ReorderPublished { seq, order } => {
                if let Some(set) = Self::published_slot_mut(p, scope, seq) {
                    let mut out = Vec::with_capacity(set.len());
                    for id in &order {
                        if let Some(x) = set.iter().find(|x| x.id == *id) {
                            out.push(x.clone());
                        }
                    }
                    *set = out;
                }
            }
            Command::SetOverride { id, ov } => {
                let c = Self::clip_mut_on(p, id);
                c.overrides.retain(|x| x.pub_id != ov.pub_id);
                c.overrides.push(*ov);
            }
            Command::SetAngle { id, what, value } => {
                let pub_id = match what {
                    crate::multicam::AngleWhat::Picture => crate::multicam::PUB_ANGLE,
                    crate::multicam::AngleWhat::Sound => crate::multicam::PUB_SOUND,
                };
                let (group, media, copy) = {
                    let c = Self::clip_mut_on(p, id);
                    c.overrides.retain(|x| x.pub_id != pub_id);
                    c.overrides.push(Override::value(pub_id, value.clone()));
                    (c.link_group, c.media, crate::multicam::angle_of(&value))
                };
                // the picture half moves the LINKED sound piece's follow copy
                // with it, in the SAME command (D2: a resolve needs no
                // partner); a fixed sound keeps its number
                if what == crate::multicam::AngleWhat::Picture
                    && let (Some(group), Some(copy)) = (group, copy)
                {
                    let partner = p.clips.iter().find(|x| {
                        x.id != id
                            && x.link_group == Some(group)
                            && x.kind == ClipKind::Audio
                            && x.media == media
                            && x
                                .overrides
                                .iter()
                                .any(|o| o.pub_id == crate::multicam::PUB_SOUND)
                    });
                    let follows = partner.and_then(|x| {
                        x.overrides
                            .iter()
                            .find(|o| o.pub_id == crate::multicam::PUB_SOUND)
                            .and_then(|o| crate::multicam::sound_of(&o.value))
                    });
                    if matches!(follows, Some(crate::multicam::SoundSel::Follow(_))) {
                        let pid = partner.unwrap().id;
                        let c = Self::clip_mut_on(p, pid);
                        c.overrides
                            .retain(|x| x.pub_id != crate::multicam::PUB_SOUND);
                        c.overrides.push(Override::value(
                            crate::multicam::PUB_SOUND,
                            crate::multicam::sound_value(crate::multicam::SoundSel::Follow(copy)),
                        ));
                    }
                }
            }
            Command::ClearOverride { id, pub_id } => {
                Self::clip_mut_on(p, id).overrides.retain(|x| x.pub_id != pub_id);
            }
            Command::SetSettings { settings } => p.settings = settings,
            Command::SetLoudness { target } => p.loudness = target,
            Command::SetProgram { stage } => p.program = stage,
            Command::AddMorpher(mut m) => {
                p.ensure_tracks(LaneKind::Morph, m.lane + 1);
                sync_pairs_in_patch(&mut m.patch, None);
                p.morphers.push(m);
            }
            Command::SetMorpher(mut m) => {
                p.ensure_tracks(LaneKind::Morph, m.lane + 1);
                if let Some(slot) = p.morphers.edit_where(|x| x.id == m.id) {
                    sync_pairs_in_patch(&mut m.patch, Some(&slot.patch));
                    *slot = m;
                }
            }
            Command::RemoveMorpher { id } => p.morphers.retain(|m| m.id != id),
            Command::BakeMorpher { id } => {
                let Some(pos) = p.morphers.iter().position(|m| m.id == id) else { return };
                // “bake == what was drawn” — so the CUT is materialized too. We count exactly
                // this morpher: the others
                // remain alive and keep cutting as before.
                let mut baked = {
                    let mut q = p.clone();
                    // Attachments are NOT expanded on bake (R.50): the morpher
                    // materializes its cut over the clips of THIS reel, and
                    // the attachment instance is the same kind of clip. Expanding
                    // would replace it with its content and lose the
                    // event itself.
                    q.sequences.clear();
                    q.morphers.retain(|m| m.id == id);
                    q.effective_clips()
                };
                p.morphers.remove(pos);
                // synthetic ids of the pieces → real ones; piece No. 0 keeps the id
                // of the original (the `Split` rule), the rest get max+1…
                let mut next = p.clips.iter().map(|c| c.id.0).max().unwrap_or(0) + 1;
                // (original, new id, end of the piece) — for re-hanging
                let mut born: Vec<(ClipId, ClipId, Tick)> = Vec::new();
                baked.edit_if(
                    |c| slice_origin(c.id).is_some(),
                    |c| {
                        let Some(origin) = slice_origin(c.id) else { return };
                        c.id = ClipId(next);
                        next += 1;
                        born.push((origin, c.id, c.start + c.duration));
                    },
                );
                let ends: Vec<(ClipId, Tick)> =
                    p.clips.iter().map(|c| (c.id, c.start + c.duration)).collect();
                p.clips = baked;
                if born.is_empty() {
                    return;
                }
                // a transition where the cut clip was OUTGOING moves to the
                // piece that got the joint (the former END of the body)
                let moved = |t: &TransitionEvent| {
                    let a = t.a?;
                    let &(_, end) = ends.iter().find(|(i, _)| *i == a)?;
                    born.iter().find(|(o, _, e)| *o == a && *e == end).map(|(_, new, _)| *new)
                };
                p.transitions.edit_if(|t| moved(t).is_some(), |t| t.a = moved(t));
                // the pieces inherit the targeting of the OTHER morphers (D5 v1)
                p.morphers.edit_if(
                    |m| born.iter().any(|(origin, ..)| m.targets.clip_ids().contains(origin)),
                    |m| {
                        if let Some(ids) = m.targets.clip_ids_mut() {
                            for (origin, new, _) in &born {
                                if ids.contains(origin) {
                                    ids.push(*new);
                                }
                            }
                        }
                    },
                );
            }
            Command::AddArea(a) => p.areas.push(a),
            Command::RemoveArea { name } => {
                p.areas.retain(|a| a.name != name);
                // a reference to a deleted region stays in the file and
                // resolves to nothing: it cannot be silently dropped —
                // the user will restore the region under the same name (rule 20)
            }
            Command::RenameArea { from, to } => {
                if let Some(a) = p.areas.iter_mut().find(|a| a.name == from) {
                    a.name = to.clone();
                }
                p.morphers.edit_if(
                    |m| matches!(&m.targets, MorphTargets::Areas { names } if names.contains(&from)),
                    |m| {
                        if let MorphTargets::Areas { names } = &mut m.targets {
                            for n in names.iter_mut().filter(|n| **n == from) {
                                *n = to.clone();
                            }
                        }
                    },
                );
            }
            Command::SetAreaRange { name, start, duration } => {
                if let Some(a) = p.areas.iter_mut().find(|a| a.name == name) {
                    a.start = Tick(start.0.max(0));
                    a.duration = duration;
                }
            }
            Command::SetAreaLanes { name, lanes } => {
                if let Some(a) = p.areas.iter_mut().find(|a| a.name == name) {
                    a.lanes = lanes;
                }
            }
            Command::AddCamera(c) => {
                // the row MUST exist, otherwise the camera would land on
                // an invisible track: it can be created, it cannot be controlled.
                // The same rule as for `MoveClip` of video and audio.
                p.ensure_tracks(LaneKind::Camera, c.lane + 1);
                p.cameras.push(c);
            }
            Command::SetCamera(c) => {
                if let Some(x) = p.cameras.edit_where(|x| x.id == c.id) {
                    *x = c;
                }
            }
            Command::RemoveCamera { id } => p.cameras.retain(|c| c.id != id),
        }
    }

    /// The fate of transitions after edits of clip geometry (R.24, item 135):
    /// the clip has vanished or the joint is broken (end of `a` != start of `b`, track/view
    /// diverged) — the transition dies; a trim shortened the neighbor — the offsets are clamped
    /// by the bodies, and a window that collapsed below the minimum dies. A group move
    /// of both neighbors keeps the joint — the transition lives (identity by ClipId,
    /// the position is not stored).
    /// Transitions are checked against the content of EACH reel (R.50): a transition lives
    /// on the reel where its ends lie, and checking it against foreign clips
    /// would mean killing it on the very first command.
    fn reconcile_transitions(p: &mut Project) {
        let Project { clips, transitions, sequences, .. } = p;
        reconcile_reel(clips, transitions);
        for s in sequences {
            reconcile_reel(&s.clips, &mut s.transitions);
        }
    }

    /// The fate of publications and overrides after a batch of commands (R.59,
    /// stage 3) — the pattern of `reconcile_transitions`.
    ///
    /// `root_is` is whose reel stands NOW in the place of the root (the entry inside
    /// is done by exchanging the content). Without this address it is impossible to tell whose
    /// overrides became orphaned when the handle was removed from inside the reel.
    ///
    /// A target that changed its TYPE counts as vanished: a slot whose effect kind
    /// was substituted is a different slot, and a handle on it does
    /// nothing anymore.
    /// The linked sound piece of a multicam pair whose SOUND override FOLLOWS
    /// the picture (D2): the piece whose copy `SetAngle` keeps equal. `None` —
    /// no partner, or its sound does not follow.
    fn follow_copy_partner(p: &Project, c: &ClipEvent) -> Option<ClipEvent> {
        let partner = p.clips.iter().find(|x| {
            x.id != c.id
                && c.link_group.is_some()
                && x.link_group == c.link_group
                && x.kind == ClipKind::Audio
                && x.media == c.media
        })?;
        let follows = partner
            .overrides
            .iter()
            .find(|o| o.pub_id == crate::multicam::PUB_SOUND)
            .and_then(|o| crate::multicam::sound_of(&o.value))?;
        matches!(follows, crate::multicam::SoundSel::Follow(_)).then(|| partner.clone())
    }

    fn reconcile_published(p: &mut Project, root_is: Option<MediaId>) {
        // Fast path, first line: a project without publications and without
        // overrides — the vast majority — pays one walk
        // and not a single allocation.
        let none = p.published.is_empty()
            && p.sequences.iter().all(|s| s.published.is_empty())
            && p.clips
                .iter()
                .chain(p.sequences.iter().flat_map(|s| s.clips.iter()))
                .all(|c| c.overrides.is_empty());
        if none {
            return;
        }
        // UP TO A FIXED POINT. Removing a handle of an inner reel kills
        // the handle of the outer one that referred to it (`Nested`) — and that one
        // could be the target of yet another one a floor higher. A single pass would leave
        // a dead reference until the end of the batch, and `validate` would reject the WHOLE
        // gesture: the edit would be legal, but would not go through.
        for _ in 0..=max_publish_cascade() {
            if !Self::reconcile_published_once(p, root_is) {
                break;
            }
        }
    }

    /// One pass of reconciliation. Returns `true` if something was removed —
    /// which means it must be run once more.
    fn reconcile_published_once(p: &mut Project, root_is: Option<MediaId>) -> bool {
        let root_keep: Vec<bool> = {
            let alive = |seq: Option<MediaId>, prm: &PublishedParam| {
                p.addr_type(seq, &prm.target).is_some_and(|t| t.same_family(&prm.ty))
            };
            p.published.iter().map(|x| alive(None, x)).collect()
        };
        let seq_keep: Vec<Vec<bool>> = p
            .sequences
            .iter()
            .map(|s| {
                s.published
                    .iter()
                    .map(|x| {
                        p.addr_type(Some(s.id), &x.target).is_some_and(|t| t.same_family(&x.ty))
                    })
                    .collect()
            })
            .collect();
        let removed = root_keep.iter().any(|k| !k) || seq_keep.iter().flatten().any(|k| !k);
        let mut it = root_keep.into_iter();
        p.published.retain(|_| it.next().unwrap_or(true));
        for (s, keeps) in p.sequences.iter_mut().zip(seq_keep) {
            let mut it = keeps.into_iter();
            s.published.retain(|_| it.next().unwrap_or(true));
        }
        // Live handles by the reel address. The order matters: the reel that stands
        // in place of the root holds its own set in `p.published`, while its record in
        // `sequences` is someone else’s content.
        // A multicam composition's two RESERVED handles are alive wherever the
        // composition is (multicam-convenience D1: they are carried by
        // construction, never written in `published`) — the overrides pointing
        // at them are never stale.
        let mut sets: std::collections::HashMap<MediaId, std::collections::HashSet<PubId>> =
            std::collections::HashMap::new();
        if let Some(rid) = root_is {
            let mut ids: std::collections::HashSet<PubId> =
                p.published.iter().map(|x| x.id).collect();
            if p.sequences.iter().any(|s| s.id == rid && s.multicam.is_some()) {
                ids.insert(crate::multicam::PUB_ANGLE);
                ids.insert(crate::multicam::PUB_SOUND);
            }
            sets.insert(rid, ids);
        }
        for s in &p.sequences {
            sets.entry(s.id).or_insert_with(|| {
                let mut ids: std::collections::HashSet<PubId> =
                    s.published.iter().map(|x| x.id).collect();
                if s.multicam.is_some() {
                    ids.insert(crate::multicam::PUB_ANGLE);
                    ids.insert(crate::multicam::PUB_SOUND);
                }
                ids
            });
        }
        let stale = |c: &ClipEvent| match sets.get(&c.media) {
            Some(ids) => c.overrides.iter().any(|o| !ids.contains(&o.pub_id)),
            None => !c.overrides.is_empty(),
        };
        let prune = |c: &mut ClipEvent| {
            match sets.get(&c.media) {
                Some(ids) => c.overrides.retain(|o| ids.contains(&o.pub_id)),
                // the event moved to a file — there is nothing left to override
                None => c.overrides.clear(),
            }
        };
        p.clips.edit_if(stale, prune);
        for s in &mut p.sequences {
            s.clips.edit_if(stale, prune);
        }
        removed
    }

    /// What a cut changes around the event: the new pieces inherit the targeting of the
    /// morphers (D5, v1), and the transition where the clip was OUTGOING (the joint at the
    /// former END) moves to the last piece; the incoming joint (the start) stays with the left
    /// one — it kept the id.
    fn after_cut(p: &mut Project, id: ClipId, born: &[ClipId], last: ClipId) {
        p.morphers.edit_if(
            |m| m.targets.clip_ids().contains(&id),
            |m| {
                if let Some(ids) = m.targets.clip_ids_mut() {
                    ids.extend_from_slice(born);
                }
            },
        );
        p.transitions.edit_if(|t| t.a == Some(id), |t| t.a = Some(last));
    }

    fn clip_mut_on(p: &mut Project, id: ClipId) -> &mut ClipEvent {
        p.clips.edit_where(|c| c.id == id).unwrap()
    }
}

/// The maximum number of cascading removals of a publication: a chain
/// of `Nested` references is no longer than the tree of reels.
fn max_publish_cascade() -> usize {
    crate::MAX_NEST_DEPTH
}

fn reconcile_reel(clips: &Events<ClipEvent>, transitions: &mut Events<TransitionEvent>) {
    // the ends by id (the first, as the scan found it): a scan per transition made every batch
    // quadratic in the reel's events (builder-cost-guard)
    let mut by_id: std::collections::HashMap<ClipId, &ClipEvent> = std::collections::HashMap::new();
    if !transitions.is_empty() {
        for c in clips {
            by_id.entry(c.id).or_insert(c);
        }
    }
    let lanes: std::cell::OnceCell<crate::LaneSpans> = std::cell::OnceCell::new();
    let written = |t: &TransitionEvent, swap: bool, in_offset: Tick, out_offset: Tick| {
        (swap || (in_offset, out_offset) != (t.in_offset, t.out_offset)).then(|| {
            let (a, b) = if swap { (t.b, t.a) } else { (t.a, t.b) };
            TransitionEvent { a, b, in_offset, out_offset, ..t.clone() }
        })
    };
    transitions.retain_as(|t| {
        let (mut swap, mut in_offset, mut out_offset) = (false, t.in_offset, t.out_offset);
        let side = |id: Option<ClipId>| match id {
            // the empty side of a fade (R.25) is legal and stays empty
            None => Some(None),
            // the clip of a side has vanished: the transition dies entirely (fades
            // are set explicitly, not left over from a deletion)
            Some(id) => by_id.get(&id).copied().map(Some),
        };
        let (Some(mut a), Some(mut b)) = (side(t.a), side(t.b)) else { return None };
        if let (Some(ca), Some(cb)) = (a, b) {
            // canonicalization of roles (R.51, item 399): Split and moves could have changed
            // the order of the pair — “a” is always the earlier one. The directed view is
            // mirrored together with the roles; the death of the transition would be worse
            // (rule 20)
            if cb.start < ca.start {
                swap = true;
                std::mem::swap(&mut a, &mut b);
            }
            let (ca, cb) = (a.unwrap(), b.unwrap());
            let (a_end, b_end) = (ca.start + ca.duration, cb.start + cb.duration);
            if ca.kind != cb.kind || ca.lane != cb.lane {
                return None;
            }
            if a_end != cb.start {
                // not joined: it lives only as an OVERLAPPED transition (R.51) —
                // a plain “staircase” with a window not shorter than the minimum and without
                // a third clip in it (a third one crept in by a move →
                // the transition dies, the batch does not fall — the precedent of a broken joint)
                let stag = ca.start < cb.start && cb.start < a_end && a_end < b_end;
                if !stag || a_end - cb.start < MIN_TRANSITION_DURATION {
                    return None;
                }
                // the lanes laid out once per batch, on the first overlapped pair (row 156)
                let busy = lanes
                    .get_or_init(|| crate::LaneSpans::of(clips))
                    .busy(ca.kind, ca.lane, TickRange::new(cb.start, a_end), ca.id, cb.id)
                    .is_some();
                // the offsets of an overlapped one are not clamped — they are dead weight and
                // come back to life when the pair is joined again
                return (!busy).then(|| written(t, swap, in_offset, out_offset));
            }
        }
        if let Some(a) = a {
            in_offset = in_offset.min(a.duration);
        }
        if let Some(b) = b {
            out_offset = out_offset.min(b.duration);
        }
        (in_offset + out_offset >= MIN_TRANSITION_DURATION).then(|| written(t, swap, in_offset, out_offset))
    });
}

/// SIDECHAIN KEY (R.65; second-source-input: the key is the slot's source): only a track of ITS OWN reel,
/// only an audio track, not itself and without a cycle. The refusal is named: a silent "the key did not work"
/// would be worse than an error. A place source is resolved by the engine against the track's row.
fn check_track_keys(
    p: &Project,
    id: TrackId,
    fx: &[FxInstance],
    fx_in: &[crate::fx_graph::SlotInputs],
) -> Result<(), CommandError> {
    for k in crate::sidechain_keys(fx, fx_in) {
        let ok = k != id && p.tracks.iter().any(|t| t.id == k && t.kind == LaneKind::Audio);
        if !ok {
            return Err(CommandError::SidechainKeyInvalid(k));
        }
    }
    // an event key: an audio event of this reel, when it is set (deleted later, it reads nothing)
    for (slot, src) in crate::key_sources(fx, fx_in) {
        if let crate::sources::SourceOf::Event(e) = src.of {
            let why = match p.clips.iter().find(|c| c.id == e) {
                None => Some(crate::sources::SourceWhy::OutsideReel),
                Some(c) if c.kind != ClipKind::Audio => Some(crate::sources::SourceWhy::WrongKind),
                Some(_) => None,
            };
            if let Some(why) = why {
                return Err(CommandError::InvalidClip(ProjectError::BadSource(e, slot, why)));
            }
        }
    }
    if crate::sidechain_cycle(&p.tracks, id, fx, fx_in) {
        return Err(CommandError::SidechainCycle(id));
    }
    Ok(())
}
