//! picture-check D1 (the owner's T15, `v26.10` line 57: is there no such assessment for the video, something that
//! helps against frequent mistakes): the edit check, from the model alone.

use kt_model::lint::{LintCtx, LintKind, check};
use kt_model::plugin_slot::MissingSlot;
use kt_model::*;
use kt_time::Tick;

fn settings() -> ProjectSettings {
    ProjectSettings {
        fps: 30,
        width: 1280,
        height: 720,
        sample_rate: 48000,
        pitch_engine: Default::default(),
        default_shape: Default::default(),
        conform: Default::default(),
        settings_explicit: false, precision: Default::default(),
    }
}

const F: i64 = 3_000; // a frame at 30 fps

fn clip(id: u64, media: u64, lane: u32, start: i64, dur: i64) -> ClipEvent {
    ClipEvent {
        role: None, holds: Vec::new(),
        trackers: Vec::new(),
        r#gen: None,
        gen_auto: Vec::new(),
        gen_source: None,
        overrides: Vec::new(),
        geometry: Default::default(),
        geometry_pos: 0,
        geometry_auto: Vec::new(),
        masks: Default::default(),
        id: ClipId(id),
        link_group: None,
        kind: ClipKind::Video,
        lane,
        start: Tick(start),
        duration: Tick(dur),
        source_in: Tick(0),
        media: MediaId(media),
        gain_db: 0.0,
        reversed: false,
        fx: Vec::new(),
        fx_bypass: Vec::new(),
        fx_auto: vec![],
        opacity: 1.0,
        fx_off: false,
        fx_in: Vec::new(),
    }
}

/// The scene: a cut leaves a one-frame piece (id 2) between two events; a 10-frame gap; an event on a missing file;
/// one with a plugin this build lacks; a 4:3 file under the fit rule; a deliberately short title on a track of its
/// own (no neighbour: not a leftover); a muted track's event over the gap (it does not fill it); a sound event past
/// the last picture (the project goes on, black).
fn scene() -> Project {
    let mut p = Project::new(settings());
    for m in 1..=5 {
        p.media.push(MediaRef::new(MediaId(m), format!("media/{m}.mp4")));
    }
    p.ensure_tracks(LaneKind::Video, 3);
    p.ensure_tracks(LaneKind::Audio, 1);
    p.clips.push(clip(1, 1, 0, 0, 30 * F));
    p.clips.push(clip(2, 1, 0, 30 * F, F));
    p.clips.push(clip(3, 1, 0, 31 * F, 30 * F));
    // 61 F .. 71 F: the gap
    p.clips.push(clip(4, 2, 0, 71 * F, 30 * F)); // a missing file
    let mut plug = clip(5, 1, 0, 101 * F, 30 * F);
    plug.fx = vec![FxInstance::Missing(MissingSlot::named("future_glow"))];
    plug.fx_bypass = vec![false];
    plug.fx_auto = vec![vec![]];
    p.clips.push(plug);
    let mut fit = clip(6, 3, 0, 131 * F, 30 * F); // 4:3 under Fit
    fit.geometry.rule = Conform::Fit;
    p.clips.push(fit);
    p.clips.push(clip(7, 4, 1, 10 * F, F)); // a one-frame title alone on its track
    p.clips.push(clip(8, 5, 2, 63 * F, 4 * F)); // on the muted track
    let mut sound = clip(9, 1, 0, 0, 170 * F);
    sound.kind = ClipKind::Audio;
    p.clips.push(sound);
    p.track_at_mut(LaneKind::Video, 2).unwrap().mute = true;
    p
}

fn run(p: &Project, on: &dyn Fn(LintKind) -> bool) -> Vec<kt_model::lint::Finding> {
    let missing = |m: MediaId| m == MediaId(2);
    let size = |m: MediaId| match m.0 {
        3 => Some((640.0, 480.0)),
        1 | 2 | 4 | 5 => Some((1920.0, 1080.0)),
        _ => None,
    };
    check(p, &LintCtx { flash_frames: 2, missing_media: &missing, source_size: &size, on })
}

/// t3909: each mistake is found at its time with its event; an intended short piece with no neighbour, a muted
/// track's event and a matching aspect are not; a check that is off is not computed; the same project gives the same
/// list.
#[test]
fn t3909_the_edit_check_finds_each_mistake_at_its_time() {
    let p = scene();
    let all = run(&p, &|_| true);
    let got: Vec<(LintKind, i64, i64, Option<u64>)> = all.iter().map(|f| (f.kind, f.start.0, f.end.0, f.clip.map(|c| c.0))).collect();
    assert_eq!(
        got,
        vec![
            (LintKind::Flash, 30 * F, 31 * F, Some(2)),
            (LintKind::Gap, 61 * F, 71 * F, None),
            (LintKind::MissingMedia, 71 * F, 101 * F, Some(4)),
            (LintKind::MissingPlugin, 101 * F, 131 * F, Some(5)),
            (LintKind::Bars, 131 * F, 161 * F, Some(6)),
            (LintKind::Gap, 161 * F, 170 * F, None),
        ],
        "the findings"
    );
    let flash = &all[0];
    assert_eq!(flash.value, 1.0, "a flash counts its frames");
    assert_eq!(all[1].value, 10.0, "a gap counts its frames");
    let bars = all.iter().find(|f| f.kind == LintKind::Bars).unwrap();
    assert!((bars.value - 0.25).abs() < 1e-9, "a 4:3 picture in 16:9 leaves a quarter of the width as bars: {}", bars.value);
    assert_eq!(run(&p, &|_| true), all, "the same project gave another list");

    // a check that is off is not computed
    let some = run(&p, &|k| !matches!(k, LintKind::Gap | LintKind::Bars));
    assert!(some.iter().all(|f| !matches!(f.kind, LintKind::Gap | LintKind::Bars)), "an off check reported");
    assert_eq!(some.len(), 3);

    // a muted track unmuted fills part of the gap; a solo track alone shows
    let mut q = p.clone();
    q.track_at_mut(LaneKind::Video, 2).unwrap().mute = false;
    let gaps: Vec<(i64, i64)> = run(&q, &|k| k == LintKind::Gap).iter().map(|f| (f.start.0, f.end.0)).collect();
    assert_eq!(gaps, vec![(61 * F, 63 * F), (67 * F, 71 * F), (161 * F, 170 * F)], "an unmuted event did not fill the gap");
    q.track_at_mut(LaneKind::Video, 1).unwrap().solo = true;
    let gaps = run(&q, &|k| k == LintKind::Gap);
    assert_eq!(gaps.len(), 2, "under solo only the solo track's title shows: {gaps:?}");
    assert_eq!((gaps[0].start.0, gaps[0].end.0), (0, 10 * F));

    // the ids are the Check markers' and the switches' names
    let ids: Vec<&str> = LintKind::ALL.iter().map(|k| k.id()).collect();
    assert_eq!(ids, ["flash_frames", "gaps", "missing_media", "missing_plugins", "bars"]);
}
