//! gen-audio-reactive: what an audio-reactive generator hears — its feed, built by `gen_sources`.

use std::sync::Arc;

use kt_model::*;
use kt_plugin_api::audio_series::AudioSeries;
use kt_time::Tick;

const SEC: i64 = 90_000;

fn settings() -> ProjectSettings {
    ProjectSettings {
        fps: 30,
        width: 64,
        height: 36,
        sample_rate: 48000,
        pitch_engine: Default::default(),
        default_shape: Default::default(),
        conform: Default::default(),
        settings_explicit: false, precision: Default::default(),
    }
}

fn clip(id: u64, kind: ClipKind, lane: u32, media: u64, start: i64, dur: i64, source_in: i64) -> ClipEvent {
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
        kind,
        lane,
        start: Tick(start),
        duration: Tick(dur),
        source_in: Tick(source_in),
        media: MediaId(media),
        gain_db: 0.0,
        reversed: false,
        fx: vec![],
        fx_bypass: vec![],
        fx_in: vec![],
        fx_auto: vec![],
        opacity: 1.0,
        fx_off: false,
    }
}

/// A waveform on V1 over 0..8 s hearing track `track`; a music file on A1 at 2..6 s from its 1 s.
fn project(track: f64) -> Project {
    project_with(track, "t3715-music.wav")
}

fn project_with(track: f64, music: &str) -> Project {
    kt_plugins_builtin::install();
    let mut p = Project::new(settings());
    let wave = GeneratorKind::plugin_with("waveform", &[]).expect("the waveform kind");
    p.media.push(MediaRef::new(MediaId(1), gen_kind_path(&wave)));
    p.media.push(MediaRef::new(MediaId(2), music));
    let mut g = clip(1, ClipKind::Video, 0, 1, 0, 8 * SEC, 0);
    g.r#gen = Some(wave);
    // what it hears is the event's source (second-source-input): audio track `track`, 1-based here
    g.gen_source = Some(kt_model::sources::SourceRef::new(kt_model::sources::SourceOf::Place(
        kt_model::sources::Place::Number(track as u32 - 1),
    )));
    p.clips.push(g);
    p.clips.push(clip(2, ClipKind::Audio, 0, 2, 2 * SEC, 4 * SEC, SEC));
    p
}

fn feed(p: &Project) -> GenFeed {
    kt_engine::gen_sources(p)
        .into_iter()
        .find(|(a, _)| *a == kt_engine::gen_source_addr(ClipId(1)))
        .map(|(_, s)| s.feed)
        .expect("the waveform's source")
}

/// The registry and its resolver are the process's: one test at a time.
fn alone() -> std::sync::MutexGuard<'static, ()> {
    static ONE: std::sync::Mutex<()> = std::sync::Mutex::new(());
    ONE.lock().unwrap_or_else(|e| e.into_inner())
}

/// Test 3715 (gen-audio-reactive): a waveform hearing audio track 1 gets the music event's piece of
/// series, in its own material time (2..6 s, heard at the file's 1..5 s); no series known — nothing;
/// moving the event moves the piece; another track hears nothing; the feed's key moves with it.
#[test]
fn t3715_the_feed_follows_the_track_it_hears() {
    let _alone = alone();
    let p = project(1.0);
    assert!(feed(&p).0.is_empty(), "no series known yet: silence");
    let bytes = vec![7u8; kt_plugin_api::audio_series::REC * 400];
    kt_engine::listen::put("t3715-music.wav", Arc::new(AudioSeries::from_bytes(bytes).unwrap()));
    let f = feed(&p);
    assert_eq!(f.0.len(), 1, "{f:?}");
    assert_eq!((f.0[0].from, f.0[0].to, f.0[0].offset), (Tick(2 * SEC), Tick(6 * SEC), -SEC));
    let (_, t) = f.at(Tick(3 * SEC)).expect("heard at 3 s");
    assert_eq!(t, 2 * SEC, "at 3 s the file plays its 2 s");
    assert!(f.at(Tick(SEC)).is_none() && f.at(Tick(7 * SEC)).is_none(), "outside the event: silence");

    let mut moved = p.clone();
    moved.clips[1].start = Tick(3 * SEC);
    let m = feed(&moved);
    assert_eq!((m.0[0].from, m.0[0].offset), (Tick(3 * SEC), -2 * SEC), "the piece follows the event");
    assert_ne!(m.key(), f.key(), "the key moves with it");
    assert!(feed(&project(2.0)).0.is_empty(), "track 2 hears nothing");
}

/// Test 3719 (gen-audio-reactive): a render prepares what its generators hear before any is raised —
/// `listen::ensure` computes the missing series from a source of its own and keeps it in the store; a
/// second preparation opens nothing; a stopped one keeps nothing; a file that does not open is silence.
#[test]
fn t3719_a_render_computes_what_its_generators_hear_first() {
    let _alone = alone();
    use std::cell::Cell;
    struct Mem(Option<AudioSeries>);
    impl kt_media::listen::SeriesStore for Mem {
        fn get(&mut self, _: &std::path::Path) -> Option<AudioSeries> {
            self.0.clone()
        }
        fn put(&mut self, _: &std::path::Path, s: &AudioSeries) {
            self.0 = Some(s.clone());
        }
    }
    let sine = || -> Option<Box<dyn kt_media::MediaSource>> {
        Some(Box::new(kt_media::synthetic::SyntheticSource::new(Tick(6 * SEC), kt_media::synthetic::AudioPattern::Sine { hz: 1000.0 })))
    };
    let opened = Cell::new(0);
    let p = project_with(1.0, "t3719-music.wav");
    // stopped: nothing kept
    let _ = kt_engine::listen::ensure(&p, &|k| k.to_string(), &|_| sine(), None, &|| true);
    assert!(kt_engine::listen::get("t3719-music.wav").is_none() && feed(&p).0.is_empty(), "a stopped preparation keeps nothing");
    let mut store = Mem(None);
    let _ = kt_engine::listen::ensure(&p, &|k| format!("/abs/{k}"), &|f| { assert_eq!(f, "/abs/t3719-music.wav"); opened.set(opened.get() + 1); sine() }, Some(&mut store), &|| false);
    assert_eq!(opened.get(), 1, "the file is read once");
    assert!(store.0.is_some(), "the store keeps it");
    assert_eq!(feed(&p).0.len(), 1, "the generator hears it");
    let _ = kt_engine::listen::ensure(&p, &|k| k.to_string(), &|_| { opened.set(opened.get() + 1); sine() }, Some(&mut store), &|| false);
    assert_eq!(opened.get(), 1, "known: nothing is opened again");
    let lost = project_with(1.0, "t3719-missing.wav");
    let _ = kt_engine::listen::ensure(&lost, &|k| k.to_string(), &|_| None, None, &|| false);
    assert!(feed(&lost).0.is_empty(), "a file that does not open is silence");
}

/// Test t3619 (gen-audio-reactive, found-defects 978): two projects name `t3619.wav` by the same relative path in two
/// folders. A series that comes late, for the first project's file, is not heard by the second; what a render
/// of the first prepared stays known while it runs, whatever opens meanwhile, and goes after it.
#[test]
fn t3619_a_relative_path_is_its_own_projects_file() {
    let _alone = alone();
    use kt_engine::listen;
    let series = |n: u8| Arc::new(AudioSeries::from_bytes(vec![n; kt_plugin_api::audio_series::REC * 400]).unwrap());
    let sine = || -> Option<Box<dyn kt_media::MediaSource>> {
        Some(Box::new(kt_media::synthetic::SyntheticSource::new(Tick(6 * SEC), kt_media::synthetic::AudioPattern::Sine { hz: 500.0 })))
    };
    let at = |base: &'static str| move |p: &str| if p.starts_with('/') { p.to_string() } else { format!("{base}/{p}") };
    let p = project_with(1.0, "t3619.wav");
    listen::set_files(at("/one"));
    listen::put("t3619.wav", series(1));
    assert_eq!(feed(&p).0.len(), 1);
    // the first project's render, by its files
    let mut render = p.clone();
    render.media[1].path = "/one/t3619-render.wav".into();
    let prepared = listen::ensure(&render, &|k| k.to_string(), &|_| sine(), None, &|| false);
    // another project opens
    listen::set_files(at("/two"));
    listen::clear();
    assert!(feed(&p).0.is_empty(), "the second project hears the first one's file");
    listen::put("/one/t3619.wav", series(1));
    assert!(feed(&p).0.is_empty(), "a late series of the first project's file");
    assert_eq!(feed(&render).0.len(), 1, "the render lost what it prepared");
    listen::put("t3619.wav", series(2));
    assert_eq!(feed(&p).0.len(), 1);
    drop(prepared);
    listen::clear();
    assert!(feed(&render).0.is_empty(), "kept after the render");
    listen::set_files(|p| p.to_string());
}
