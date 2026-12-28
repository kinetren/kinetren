//! Test 10: conformance of FfmpegSource on real
//! fixtures (src/fixtures/gen.sh, generated on the first run).
#![cfg(feature = "ffmpeg")]

use kt_media::ffmpeg::FfmpegSource;
use kt_media::{MediaSource, Quality};
use kt_time::{AUDIO_BURST_FRAMES, AUDIO_CHANNELS, AUDIO_SAMPLE_RATE, Tick};

const CH: usize = AUDIO_CHANNELS;

/// gen.sh runs once per process (tests run in parallel).
static GEN: std::sync::OnceLock<()> = std::sync::OnceLock::new();

fn fixture(name: &str) -> String {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures");
    // on Windows the fixtures come generated with the test archive (no bash to run gen.sh)
    let pregenerated = cfg!(windows) && dir.join("out").is_dir();
    GEN.get_or_init(|| {
        if pregenerated {
            return;
        }
        let st = std::process::Command::new("bash")
            .arg(dir.join("gen.sh"))
            .status()
            .expect("run fixtures/gen.sh (needs ffmpeg in PATH)");
        assert!(st.success(), "gen.sh failed");
    });
    dir.join("out").join(name).to_string_lossy().to_string()
}

// ---- Audio ------------------------------------------------------------------

#[test]
fn t10_flac_sequential_matches_seeked_reads_exactly() {
    // Lossless 48k: burst n after seek == burst n when decoded from scratch, exact.
    let path = fixture("sine48k_stereo.flac");
    let mut seq = FfmpegSource::open(&path).unwrap();
    let mut reference = Vec::new();
    for idx in 0..40 {
        reference.push(seq.read_audio_burst(idx).unwrap());
    }
    // a fresh source, scattered reads (each one — via the seek path)
    let mut rnd = FfmpegSource::open(&path).unwrap();
    for &idx in &[25i64, 3, 39, 0, 17, 8, 30, 1] {
        let b = rnd.read_audio_burst(idx).unwrap();
        assert_eq!(
            b.data[..],
            reference[idx as usize].data[..],
            "burst {idx}: the seek path must be sample-accurate (lossless)"
        );
    }
}

#[test]
fn t10_aac_441_resampled_alignment_and_length() {
    let path = fixture("sine44k_mono.m4a");
    let mut src = FfmpegSource::open(&path).unwrap();
    assert!(src.info().has_audio);

    // length: 2 s @ 44.1k → ~96000 frames at 48k (the encoder's priming/padding
    // is allowed within a pair of bursts)
    let mut total = 0i64;
    let mut idx = 0i64;
    while let Ok(b) = src.read_audio_burst(idx) {
        // end: a fully zero burst after the signal
        let silent = b.data.iter().all(|&s| s == 0.0);
        idx += 1;
        if silent && total > 0 {
            break;
        }
        total = idx * AUDIO_BURST_FRAMES as i64;
        if idx > 120 {
            break;
        }
    }
    assert!(
        (total - 2 * AUDIO_SAMPLE_RATE as i64).abs() <= 3 * AUDIO_BURST_FRAMES as i64,
        "2 s 44.1k → ~96000 frames 48k, got {total}"
    );

    // sample-accurate alignment: seek-read against sequential, we allow a lossy
    // difference in value, but NOT in phase: we search for the shift of maximum
    // correlation — it must be 0.
    let mut seq = FfmpegSource::open(&path).unwrap();
    let mut reference = Vec::new();
    for i in 0..30 {
        reference.push(seq.read_audio_burst(i).unwrap());
    }
    let mut rnd = FfmpegSource::open(&path).unwrap();
    let probe = rnd.read_audio_burst(20).unwrap();
    let r = &reference[20].data;
    let best_shift = (-8i64..=8)
        .max_by_key(|&shift| {
            let mut acc = 0f64;
            for f in 8..(AUDIO_BURST_FRAMES as i64 - 8) {
                let a = probe.data[(f * CH as i64) as usize] as f64;
                let b = r[((f + shift) * CH as i64) as usize] as f64;
                acc += a * b;
            }
            (acc * 1e6) as i64
        })
        .unwrap();
    assert_eq!(best_shift, 0, "the AAC seek path shifted by {best_shift} samples");
}

// ---- Video ------------------------------------------------------------------

#[test]
fn t10_h264_backward_seek_is_deterministic() {
    let path = fixture("testsrc_h264.mp4");
    let mut a = FfmpegSource::open(&path).unwrap();
    assert!(a.info().has_video);
    assert_eq!(a.info().fps, Some((30, 1)));

    let frame_tick = |n: i64| Tick(n * 3000); // 30 fps → 3000 ticks/frame
    let q = Some(Quality::new(320, 180));

    // direct access to frame 5 from a fresh source
    let direct = a.read_video_frame(frame_tick(5), q).unwrap();
    // the same source: go forward to frame 40, return to 5 (backward seek
    // + decoder recreation — MT H.264 path)
    let _far = a.read_video_frame(frame_tick(40), q).unwrap();
    let back = a.read_video_frame(frame_tick(5), q).unwrap();
    assert_eq!(direct.rgba, back.rgba, "backward seek H.264 must be deterministic");
    assert_eq!(direct.width, 320);
    assert_eq!(direct.height, 180);
}

#[test]
fn t10_vp9_decodes_and_seeks() {
    let path = fixture("testsrc_vp9.webm");
    let mut src = FfmpegSource::open(&path).unwrap();
    let q = Some(Quality::new(160, 90));
    let f10 = src.read_video_frame(Tick(10 * 3000), q).unwrap();
    let f2 = src.read_video_frame(Tick(2 * 3000), q).unwrap();
    let f10b = src.read_video_frame(Tick(10 * 3000), q).unwrap();
    assert_eq!(f10.rgba, f10b.rgba, "VP9 (threads=1) seek there-and-back is deterministic");
    assert_ne!(f2.rgba, f10.rgba, "testsrc frames 2 and 10 differ");
}

#[test]
fn t10_keyframe_index_and_quality_ladder() {
    let path = fixture("muxed_av.mp4");
    let mut src = FfmpegSource::open(&path).unwrap();
    assert!(src.info().has_video && src.info().has_audio);

    // keyframe_before from the packet index (g=15 → a keyframe every 0.5 s)
    let kf = src.keyframe_before(Tick(90_000)).expect("keyframe before 1.0 s");
    assert!(kf.0 <= 90_000 && kf.0 >= 90_000 - 16 * 3000, "kf={kf:?}");

    // quality ladder: one pts, different sizes
    let big =
        src.read_video_frame(Tick(30 * 3000), Some(Quality::new(320, 180))).unwrap();
    let small =
        src.read_video_frame(Tick(30 * 3000), Some(Quality::new(160, 90))).unwrap();
    assert_eq!((big.width, big.height), (320, 180));
    assert_eq!((small.width, small.height), (160, 90));

    // and audio is read from a muxed file
    let b = src.read_audio_burst(10).unwrap();
    assert!(b.data.iter().any(|&s| s.abs() > 0.05), "audio of the muxed file is audible");
}

// ---- ogg with cover art (regression item 26) ----------------------------------------

#[test]
fn t10_ogg_cover_art_no_abort_and_decodes() {
    // Previously: the mjpeg cover was counted as a video stream, and its stream_index from
    // the scan context went into av_seek_frame of a new ogg context →
    // av_assert0(stream_index < ogg->nstreams) → abort of the WHOLE process.
    let mut src = FfmpegSource::open(&fixture("cover_art.ogg")).expect("opening ogg");
    let info = src.info().clone();
    assert!(info.has_audio, "the vorbis stream must be visible");
    assert!(!info.has_video, "cover art (attached_pic) is not video");

    // The audio decodes and is not silence.
    let b = src.read_audio_burst(0).expect("burst 0");
    let energy: f32 = b.data.iter().map(|s| s * s).sum();
    assert!(energy > 1e-3, "vorbis burst 0 must not be silence, energy={energy}");

    // Seek forward and back does not crash (that very av_seek_frame path).
    let far = (AUDIO_SAMPLE_RATE as i64) / (AUDIO_BURST_FRAMES as i64); // ~1 c
    let b1 = src.read_audio_burst(far).expect("burst after seek forward");
    let b0 = src.read_audio_burst(0).expect("burst after seek backward");
    let e1: f32 = b1.data.iter().map(|s| s * s).sum();
    let e0: f32 = b0.data.iter().map(|s| s * s).sum();
    assert!(e1 > 1e-3 && e0 > 1e-3);

    // A video frame request on an audio file is an error, not a crash.
    assert!(
        src.read_video_frame(Tick(0), Some(Quality::new(64, 64))).is_err(),
        "read_video_frame on a file without video must return an error"
    );
    let _ = CH;
}

// ---- Span decode (test 21, items 14/15) ------------------------------------------

#[test]
fn t21_ffmpeg_span_equals_per_frame_and_no_reopen() {
    use kt_time::TICK_HZ;
    let path = fixture("testsrc_h264.mp4");
    let step = TICK_HZ / 30;
    let keys: Vec<kt_time::Tick> = (0..60).map(|i| kt_time::Tick(i * step)).collect();
    let q = Some(Quality::new(160, 90));

    // reference: per-frame calls
    let mut per_frame = FfmpegSource::open(&path).unwrap();
    let mut expected = Vec::new();
    for &k in &keys {
        expected.push(per_frame.read_video_frame(k, q).expect("per-frame decode"));
    }

    // span: one forward pass
    let mut span_src = FfmpegSource::open(&path).unwrap();
    let mut got: Vec<(kt_time::Tick, kt_media::VideoFrame)> = Vec::new();
    span_src.read_video_span(&keys, q, &mut |k, f| got.push((k, f))).expect("span decode");

    assert_eq!(got.len(), keys.len(), "the span must cover every keyframe");
    for (i, (k, f)) in got.iter().enumerate() {
        assert_eq!(*k, keys[i]);
        assert_eq!(f.rgba, expected[i].rgba, "frame of keyframe {i} diverged from the per-frame reference");
    }
    // the GOP was decoded once: after the initial seek — zero recreations,
    // frames decoded not much more than the number of keys
    let (reopens, decoded) = span_src.decode_debug_stats();
    assert!(reopens <= 1, "the span must not recreate the decoder: reopens={reopens}");
    assert!(decoded <= 62, "the span decodes each frame once: decoded={decoded}");
}

/// t1453 (export-throughput D8): a span far AHEAD of the decoder seeks. After a span the decoder
/// holds the answer and a deferred frame; the early exit "the answer is already held" did not
/// check the target was before that frame, so a jump of minutes decoded every picture in between
/// (3,733 4K pictures for one event of the showcase export). The pictures equal a fresh source's.
#[test]
fn t1453_a_far_forward_span_seeks() {
    use kt_time::{TICK_HZ, Tick};
    let path = fixture("testsrc_12s.mp4");
    let step = TICK_HZ / 30;
    let q = Some(Quality::new(160, 90));
    let near: Vec<Tick> = (0..10).map(|i| Tick(i * step)).collect();
    let far: Vec<Tick> = (0..10).map(|i| Tick(10 * TICK_HZ + i * step)).collect();
    let mut src = FfmpegSource::open(&path).unwrap();
    src.read_video_span(&near, q, &mut |_, _| {}).unwrap();
    let (_, before) = src.decode_debug_stats();
    let mut got = Vec::new();
    src.read_video_span(&far, q, &mut |k, f| got.push((k, f))).unwrap();
    let (_, after) = src.decode_debug_stats();
    // the jump is 10 s: decoding through it is ~290 pictures, a seek is at most a GOP (30) + 10
    assert!(after - before <= 45, "the jump decoded {} pictures instead of seeking", after - before);
    let mut fresh = FfmpegSource::open(&path).unwrap();
    for (k, f) in &got {
        assert_eq!(f.rgba, fresh.read_video_frame(*k, q).unwrap().rgba, "the frame at {k:?} after the seek");
    }
}

/// t1765 (render-speed-no-card D2): a span converted on threads gives the frames of one converted
/// on the decoder's thread, in the same order, at both sizes, across a cut of the keys.
#[test]
fn t1765_threaded_conversion_changes_no_frame() {
    use kt_time::{TICK_HZ, Tick};
    let path = fixture("testsrc_12s.mp4");
    let (a, b) = (Quality::new(320, 180), Quality::new(138, 78));
    let step = TICK_HZ / 30;
    let mut keys = Vec::new();
    for i in (0..40).chain(240..270) {
        keys.push((Tick(i * step), a));
        if i % 3 == 0 {
            keys.push((Tick(i * step), b));
        }
    }
    let read = |threads: u32| {
        kt_ffmpeg::set_rgba_threads(threads);
        let mut src = FfmpegSource::open(&path).unwrap();
        kt_ffmpeg::set_rgba_threads(1);
        let mut got = Vec::new();
        src.read_video_span_qualities(&keys, &mut |k, q, f| got.push((k, q, f.width, f.rgba))).unwrap();
        got
    };
    let one = read(1);
    let four = read(4);
    assert_eq!(one.len(), keys.len());
    assert!(one == four, "the frames moved or came out of order");
}

/// A copy of a fixture cut to half its bytes: the header still promises the whole length.
fn cut_in_half(name: &str, dir: &std::path::Path) -> String {
    let bytes = std::fs::read(fixture(name)).unwrap();
    let out = dir.join(name);
    std::fs::write(&out, &bytes[..bytes.len() / 2]).unwrap();
    out.to_string_lossy().to_string()
}

/// t1760 (render-speed-no-card D1): the end of a file cut short is met once. Keys past it were
/// sought and reopened one by one, a GOP each: a 40 s event did not finish in 280 s. Every key is
/// answered, past the end with the last picture the file holds.
#[test]
fn t1760_the_end_of_a_cut_file_is_met_once() {
    use kt_time::{TICK_HZ, Tick};
    let dir = tempfile::tempdir().unwrap();
    let path = cut_in_half("testsrc_12s.webm", dir.path());
    let q = Quality::new(160, 90);
    let step = TICK_HZ / 30;
    let mut src = FfmpegSource::open(&path).unwrap();
    assert_eq!(src.info().duration.0 / TICK_HZ, 12, "the header must keep its promise for the test to mean anything");
    let keys: Vec<Tick> = (0..600).map(|i| Tick(i * step)).collect();
    let mut got = Vec::new();
    for span in keys.chunks(40) {
        src.read_video_span_qualities(
            &span.iter().map(|k| (*k, q)).collect::<Vec<_>>(),
            &mut |k, _, f| got.push((k, f)),
        )
        .unwrap();
    }
    assert_eq!(got.len(), keys.len(), "every key is answered");
    let (reopens, decoded) = src.decode_debug_stats();
    assert!(reopens <= 1, "reopens={reopens}");
    assert!(decoded < 300, "the file holds under 300 pictures, decoded={decoded}");
    assert_eq!(got[599].1.rgba, got[500].1.rgba, "past the end: the last picture");
}

/// t1761 (D1): an MP4's index names samples past the cut. A seek to one finds no packet, and the
/// read refused; a read far past the end lands on the last keyframe the scan found.
#[test]
fn t1761_a_seek_past_the_cut_lands_on_what_the_file_holds() {
    use kt_time::{TICK_HZ, Tick};
    let dir = tempfile::tempdir().unwrap();
    let path = cut_in_half("testsrc_12s_head.mp4", dir.path());
    let q = Some(Quality::new(160, 90));
    let mut src = FfmpegSource::open(&path).unwrap();
    assert_eq!(src.info().duration.0 / TICK_HZ, 12, "the header must keep its promise for the test to mean anything");
    let first = src.read_video_frame(Tick(11 * TICK_HZ), q).expect("far past the cut");
    for i in 0..20 {
        let f = src.read_video_frame(Tick(11 * TICK_HZ + i * TICK_HZ / 30), q).expect("past the cut");
        assert_eq!(f.rgba, first.rgba, "past the end: the last picture");
    }
    let (reopens, decoded) = src.decode_debug_stats();
    assert!(reopens <= 1, "reopens={reopens}");
    assert!(decoded <= 31, "a GOP at most, decoded={decoded}");
}

/// t1762 (D1): the audio past the end of a cut file answers without a seek. Each one walked the
/// file, once per burst, whether or not the picture had stopped asking.
#[test]
fn t1762_the_audio_meets_the_end_once() {
    let dir = tempfile::tempdir().unwrap();
    let path = cut_in_half("testsrc_12s.webm", dir.path());
    let mut src = FfmpegSource::open(&path).unwrap();
    let per_s = AUDIO_SAMPLE_RATE as i64 / AUDIO_BURST_FRAMES as i64;
    let (mut read, mut past) = (0, 0);
    for idx in 0..12 * per_s {
        match src.read_audio_burst(idx) {
            Ok(_) => read += 1,
            Err(_) => past += 1,
        }
    }
    assert!(read > per_s && past > per_s, "the stream ends inside the range: read {read}, past {past}");
    assert!(src.audio_debug_seeks() <= 2, "seeks={}", src.audio_debug_seeks());
}

/// t1454 (export-throughput D7): a span at two decode qualities decodes each picture once and
/// gives at each quality the frames a span at that quality alone gives.
#[test]
fn t1454_a_span_at_two_qualities_decodes_once() {
    use kt_time::{TICK_HZ, Tick};
    let path = fixture("testsrc_12s.mp4");
    let step = TICK_HZ / 25; // the project's grid ≠ the source's: frames repeat
    let (qa, qb) = (Quality::new(160, 90), Quality::new(96, 54));
    let keys: Vec<Tick> = (0..40).map(|i| Tick(2 * TICK_HZ + i * step)).collect();
    let mut both: Vec<(Tick, Quality)> = keys.iter().flat_map(|k| [(*k, qa), (*k, qb)]).collect();
    both.sort();
    let mut src = FfmpegSource::open(&path).unwrap();
    let mut got = std::collections::BTreeMap::new();
    src.read_video_span_qualities(&both, &mut |k, q, f| {
        got.insert((k, q), f);
    })
    .unwrap();
    let (reopens, decoded) = src.decode_debug_stats();
    assert_eq!(got.len(), both.len());
    assert!(reopens <= 1, "one forward pass: reopens={reopens}");
    assert!(decoded <= 30 + 40, "each picture decoded once: decoded={decoded}");
    for q in [qa, qb] {
        let mut alone = FfmpegSource::open(&path).unwrap();
        alone
            .read_video_span(&keys, Some(q), &mut |k, f| assert_eq!(f.rgba, got[&(k, q)].rgba, "{k:?} at {q:?}"))
            .unwrap();
    }
}

/// t1455 (export-throughput D9): one file read at two places at once (a picture-in-picture of
/// the same footage 7 s earlier) gets a decoder per place. With one decoder every chunk of the
/// showcase export seeked back and decoded a GOP of 4K — twice per frame. The frames are the ones
/// a fresh source gives.
#[test]
fn t1455_two_places_of_one_file_get_two_decoders() {
    use kt_time::{TICK_HZ, Tick};
    let path = fixture("testsrc_12s.mp4");
    let step = TICK_HZ / 30;
    let q = Quality::new(160, 90);
    let mut src = FfmpegSource::open(&path).unwrap();
    let mut got = Vec::new();
    // 30 chunks of one frame, each asking 1.0 s + n and 8.0 s + n
    for n in 0..30 {
        let keys = [(Tick(TICK_HZ + n * step), q), (Tick(8 * TICK_HZ + n * step), q)];
        src.read_video_span_qualities(&keys, &mut |k, _, f| got.push((k, f))).unwrap();
    }
    let (reopens, decoded) = src.decode_debug_stats();
    assert_eq!(got.len(), 60);
    // two decoders, each opened once and decoding forward: two GOPs of lead-in + 60 frames
    assert!(reopens <= 2, "each place keeps its decoder: reopens={reopens}");
    assert!(decoded <= 2 * 30 + 60 + 4, "no GOP per chunk: decoded={decoded}");
    let mut fresh = FfmpegSource::open(&path).unwrap();
    for (k, f) in &got {
        assert_eq!(f.rgba, fresh.read_video_frame(*k, Some(q)).unwrap().rgba, "the frame at {k:?}");
    }
}

/// Reads `places` (seconds) of `path` in `chunks` one-frame chunks, place `p` at `p + n` frames,
/// plus `extra(n)` keys; returns (reopens, decoded) and checks every frame against a fresh source.
fn read_places(path: &str, places: &[f64], chunks: i64, extra: impl Fn(i64) -> Vec<f64>) -> (u64, u64) {
    use kt_time::{TICK_HZ, Tick};
    let step = TICK_HZ / 30;
    let q = Quality::new(160, 90);
    let mut src = FfmpegSource::open(path).unwrap();
    let mut got = Vec::new();
    for n in 0..chunks {
        let mut keys: Vec<(Tick, Quality)> = places
            .iter()
            .map(|p| Tick((p * TICK_HZ as f64) as i64 + n * step))
            .chain(extra(n).into_iter().map(|p| Tick((p * TICK_HZ as f64) as i64)))
            .map(|k| (k, q))
            .collect();
        keys.sort();
        let want = keys.len();
        let before = got.len();
        src.read_video_span_qualities(&keys, &mut |k, _, f| got.push((k, f))).unwrap();
        assert_eq!(got.len() - before, want, "every key of chunk {n} arrives");
    }
    let stats = src.decode_debug_stats();
    let mut fresh = FfmpegSource::open(path).unwrap();
    for (k, f) in &got {
        assert_eq!(f.rgba, fresh.read_video_frame(*k, Some(q)).unwrap().rgba, "the frame at {k:?}");
    }
    stats
}

/// t2880 (decode-waste D2): two places of one file 1.5 s apart in every chunk keep a decoder each.
/// Keys closer than 2 s were one run on one decoder: it walked from the first place to the second
/// and the next chunk sought back to the first and decoded its GOP again — every chunk.
#[test]
fn t2880_two_near_places_keep_a_decoder_each() {
    let (reopens, decoded) = read_places(&fixture("testsrc_12s.mp4"), &[1.0, 2.5], 30, |_| vec![]);
    // the first chunk walks 1.0 → 2.5 s (45 pictures), the second opens a decoder for 1.0 s again
    assert!(reopens <= 3, "each place keeps its decoder: reopens={reopens}");
    assert!(decoded <= 45 + 2 * 30 + 60 + 4, "no GOP per chunk: decoded={decoded}");
}

/// t2881 (decode-waste D3): a file of a quarter of 4K's pixels keeps four decoders, so three
/// places read together (a montage, its picture-in-picture and a backdrop of one file) stop
/// sending one decoder back to a keyframe every chunk; a 4K file keeps two.
#[test]
fn t2881_decoders_per_file_by_its_picture() {
    let (reopens, decoded) = read_places(&fixture("testsrc_12s.mp4"), &[1.0, 5.0, 9.0], 30, |_| vec![]);
    assert!(reopens <= 3, "three places, three decoders: reopens={reopens}");
    assert!(decoded <= 3 * 30 + 90 + 6, "no GOP per chunk: decoded={decoded}");
    assert_eq!(kt_media::ffmpeg::cursors_for_size((3840, 2160)), 2);
    assert_eq!(kt_media::ffmpeg::cursors_for_size((7680, 4320)), 2);
    assert_eq!(kt_media::ffmpeg::cursors_for_size((3840, 1608)), 2);
    assert_eq!(kt_media::ffmpeg::cursors_for_size((2048, 858)), 4);
    assert_eq!(kt_media::ffmpeg::cursors_for_size((1920, 1080)), 4);
    assert_eq!(kt_media::ffmpeg::cursors_for_size((320, 180)), 4);
}

/// t2882 (decode-waste D3): when every decoder is taken, the one a LATER key of the same request
/// reaches is not the one sent away. Four places read in every chunk and, every fifth chunk, a key
/// no decoder reaches between the second and the third place: the least recently used decoder was
/// the third place's (read last in the chunk before), whose reopen then sent the fourth's away.
#[test]
fn t2882_a_decoder_wanted_later_in_the_request_stays() {
    let stray = |n: i64| if n % 5 == 2 { vec![6.0] } else { vec![] };
    let (reopens, decoded) = read_places(&fixture("testsrc_12s.mp4"), &[0.3, 0.6, 8.0, 10.0], 30, stray);
    // four first opens; each of the six stray keys sends one decoder away and its place takes one back
    assert!(reopens <= 4 + 2 * 6, "no cascade: reopens={reopens}");
    assert!(decoded <= 4 * 30 + 120 + 2 * 6 * 30 + 8, "decoded={decoded}");
}

/// t2883 (decode-waste D4): a span at one size (the reel strip, an effect thumbnail, a stream
/// stage's history, the export's retry) chooses its decoder and seeks per key like a span at
/// several sizes. It sought only before its first key and decoded every picture up to a far one.
#[test]
fn t2883_a_one_size_span_seeks_per_key() {
    use kt_time::{TICK_HZ, Tick};
    let path = fixture("testsrc_12s.mp4");
    let q = Quality::new(160, 90);
    let mut src = FfmpegSource::open(&path).unwrap();
    let keys = [Tick(TICK_HZ), Tick(10 * TICK_HZ)];
    let mut got = Vec::new();
    src.read_video_span(&keys, Some(q), &mut |k, f| got.push((k, f))).unwrap();
    let (_, decoded) = src.decode_debug_stats();
    assert_eq!(got.len(), 2);
    // two GOPs of lead-in at most, not the 270 pictures between the keys
    assert!(decoded <= 2 * 31 + 2, "decoded={decoded}");
    let mut fresh = FfmpegSource::open(&path).unwrap();
    for (k, f) in &got {
        assert_eq!(f.rgba, fresh.read_video_frame(*k, Some(q)).unwrap().rgba, "the frame at {k:?}");
    }
}

/// t2884 (decode-waste D3): a sweep forward (the filmstrip's thumbnails, one frame per request)
/// keeps one decoder: a key ahead of the only decoder is a seek forward, never a second decoder;
/// a key behind it, while the file still has room, is.
#[test]
fn t2884_a_forward_sweep_keeps_one_decoder() {
    use kt_time::{TICK_HZ, Tick};
    let q = Quality::new(160, 90);
    let mut src = FfmpegSource::open(&fixture("testsrc_12s.mp4")).unwrap();
    for s in [0.2, 4.5, 9.0, 11.5] {
        src.read_video_frame(Tick((s * TICK_HZ as f64) as i64), Some(q)).unwrap();
    }
    assert_eq!(src.decoders(), 1, "a forward sweep seeks one decoder");
    src.read_video_frame(Tick(TICK_HZ), Some(q)).unwrap();
    assert_eq!(src.decoders(), 2, "a key behind the only decoder opens a second");
}

// ---- Packet index in the cache folder -------------------------------------------

/// Test 34: persistence of the packet index.
/// A second opening of the same file does NOT scan it again (the index comes
/// from the cache folder), the index is byte-for-byte equal to a fresh scan and functionally working
/// (keyframe_before, sample-accurate audio). A change of the file invalidates the
/// index — a full scan again.
#[test]
fn t34_packet_index_persisted_and_reused() {
    use kt_media::index::MediaStore;

    // a copy of the fixture — the test changes the file at the invalidation step
    let dir = std::env::temp_dir().join(format!("kt_t34_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let media = dir.join("muxed_av.mp4");
    std::fs::copy(fixture("muxed_av.mp4"), &media).unwrap();
    let media_s = media.to_string_lossy().to_string();
    let db_path = dir.join("kinetren-cache");
    let _ = std::fs::remove_dir_all(&db_path);
    let mut db = MediaStore::open(&db_path).unwrap();

    // 1st opening: scan + persist
    let s1 = FfmpegSource::open_indexed(&media_s, Some(&mut db)).unwrap();
    assert!(!s1.index_was_prebuilt(), "the first open must scan");
    let (a1, v1) = s1.packet_index();
    assert!(!a1.is_empty() && !v1.is_empty(), "muxed_av has both streams");

    // 2nd opening: index from the DB, no scan
    let mut s2 = FfmpegSource::open_indexed(&media_s, Some(&mut db)).unwrap();
    assert!(s2.index_was_prebuilt(), "a repeated open must not scan the file");
    assert_eq!(s1.packet_index(), s2.packet_index(), "index from the DB != fresh scan");

    // the index from the DB is functionally equivalent: keyframe_before and audio
    let mut fresh = FfmpegSource::open(&media_s).unwrap();
    for t in [0i64, 30_000, 90_000, 150_000] {
        assert_eq!(
            s2.keyframe_before(Tick(t)),
            fresh.keyframe_before(Tick(t)),
            "keyframe_before({t}) diverged"
        );
    }
    let want = fresh.read_audio_burst(7).unwrap();
    let got = s2.read_audio_burst(7).unwrap();
    assert_eq!(&got.data[..], &want.data[..], "decode with the index from the DB diverged");

    // file edit → identity does not match → scan again
    {
        use std::io::Write;
        let mut f = std::fs::OpenOptions::new().append(true).open(&media).unwrap();
        f.write_all(&[0u8]).unwrap();
    }
    let s3 = FfmpegSource::open_indexed(&media_s, Some(&mut db)).unwrap();
    assert!(!s3.index_was_prebuilt(), "a changed file must be rescanned");

    let _ = std::fs::remove_dir_all(&dir);
}

/// Test 37 (I/O part, performance panel): the kt-ffmpeg counters are live — opening
/// and reading the file move opens/packet_reads (port of v1's avcpp metrics; in v1
/// a third of the panel's metrics were dead zeros — this test keeps the panel
/// from showing dead series again).
#[test]
fn t37_io_counters_alive() {
    let (o0, r0) = kt_media::ffmpeg::io_stats();
    let mut s = FfmpegSource::open(&fixture("muxed_av.mp4")).unwrap();
    let _ = s.read_audio_burst(0);
    let (o1, r1) = kt_media::ffmpeg::io_stats();
    assert!(o1 > o0, "open must increment opens (was {o0}, now {o1})");
    assert!(r1 > r0, "scan/decode must increment packet_reads (was {r0}, now {r1})");
}

/// Test 112 (item 14, round 14): frame sampling — ONE semantics, floor.
///
/// The source is 25 fps, keys on the project's 60 fps grid: the grids do not match,
/// so previously `read_video_frame` went sometimes by floor (after a seek), sometimes by
/// ceil (the forward path, the previous frame already handed out and freed) — frames in
/// export went `f0, f1, f0, f2, f1, f3…`, the user saw step-backs.
/// The span was always floor, so it serves as the reference.
#[test]
fn t112_video_frame_selection_is_floor_on_mismatched_fps() {
    use kt_time::TICK_HZ;
    let path = fixture("testsrc_25fps.mp4");
    let step = TICK_HZ / 60; // the PROJECT grid is finer than the source's grid
    let keys: Vec<kt_time::Tick> = (0..90).map(|i| kt_time::Tick(i * step)).collect();
    let q = Some(Quality::new(160, 90));

    let mut span_src = FfmpegSource::open(&path).unwrap();
    let mut expected: Vec<kt_media::VideoFrame> = Vec::new();
    span_src.read_video_span(&keys, q, &mut |_, f| expected.push(f)).expect("span decode");
    assert_eq!(expected.len(), keys.len());

    let mut per_frame = FfmpegSource::open(&path).unwrap();
    let mut got = Vec::new();
    for &k in &keys {
        got.push(per_frame.read_video_frame(k, q).expect("per-frame decode"));
    }

    // 1) the per-frame path matches the span FRAME FOR FRAME
    for i in 0..keys.len() {
        assert_eq!(
            got[i].rgba, expected[i].rgba,
            "keyframe {i}: per-frame decode returned a different frame than the span (floor)"
        );
    }

    // 2) frames do not step back: each next one is either the same or a new one,
    //    once a frame has changed it does not return
    let mut seen: Vec<&[u8]> = Vec::new();
    for f in &got {
        let cur: &[u8] = &f.rgba;
        if seen.last().map(|p| *p == cur).unwrap_or(false) {
            continue;
        }
        assert!(!seen.contains(&cur), "a frame repeated AFTER the switch — this is a backward step");
        seen.push(cur);
    }
    // a 25 fps source over 1.5 s of a 60 fps grid gives ~38 different frames
    assert!(seen.len() >= 30, "too few distinct frames: {}", seen.len());

    // 3) the forward pass does not suit the seek storm
    let (reopens, _) = per_frame.decode_debug_stats();
    assert!(reopens <= 1, "the per-frame path recreated the decoder {reopens} times");

    // 4) TAIL: keys at the very end of the source, and beyond it,
    // must return the last frame, not an error — otherwise the export
    // draws BLACK frames at the end
    // (checked live: the old code gave “missing layers 2” and a black last frame).
    let dur = kt_media::MediaSource::info(&per_frame).duration;
    let mut tail = FfmpegSource::open(&path).unwrap();
    for i in 0..4 {
        let k = kt_time::Tick(dur.0 - step + i * step);
        assert!(
            tail.read_video_frame(k, q).is_ok(),
            "keyframe at the end of the source ({}) returned no frame — the export would be black",
            k.0
        );
    }
}

// ---- Pixel aspect ratio (R.62, t711) ----------------------------------------

/// Test 711: SAR travels from the stream to the frame's form. Two files with the SAME
/// 640×480 pixels and SAR 1:1 / 2:1: `info()` gives different forms (4:3 and
/// 8:3), while decoding at equal Quality is byte-for-byte one. Before R.62
/// anamorphic was inexpressible: both files gave the same stretched frame.
#[test]
fn t711_sar_reaches_the_view_and_only_the_view() {
    let mut a = FfmpegSource::open(&fixture("testsrc_sar11.mp4")).unwrap();
    let mut b = FfmpegSource::open(&fixture("testsrc_sar21.mp4")).unwrap();
    assert_eq!((a.info().width, a.info().height), (640, 480));
    assert_eq!((b.info().width, b.info().height), (640, 480));
    assert_eq!(a.info().sar, (1, 1), "square pixel — 1:1");
    assert_eq!(b.info().sar, (2, 1), "stream sample_aspect_ratio read");
    assert_eq!(a.info().view_size(), (640.0, 480.0), "4:3 view");
    assert_eq!(b.info().view_size(), (1280.0, 480.0), "8:3 view: width × SAR");
    // the pixels are the same: SAR does not touch the decode, it touches only the FORM
    let q = Some(Quality::new(320, 240));
    let fa = a.read_video_frame(Tick(3600 * 5), q).unwrap();
    let fb = b.read_video_frame(Tick(3600 * 5), q).unwrap();
    assert_eq!((fa.width, fa.height), (320, 240));
    assert_eq!(fa.rgba, fb.rgba, "frame of exactly the requested quality; SAR does not stretch the decode");
}

// ---- R.67: single picture ------------------------------------------------

/// Test 796: a SINGLE PICTURE is a full-fledged source. One frame at ANY tick
/// (it has no frame grid of its own), a “practically infinite” duration (an event of any
/// length shows it whole), audio is silence, and a PNG with alpha
/// comes through with its transparency.
///
/// The owner: “static pictures do not display at all, ever.. there is an eternal
/// Loading...”. There was not a single fixture with stills — the path
/// had never been under test.
#[test]
fn t796_a_single_image_is_a_source_with_one_frame_at_any_tick() {
    for name in ["still.jpg", "still_alpha.png"] {
        let path = fixture(name);
        let mut src = FfmpegSource::open(&path).unwrap_or_else(|e| panic!("{name}: {e}"));
        let info = src.info().clone();
        assert!(info.has_video, "{name}: still image without video");
        assert!(!info.has_audio, "{name}: the still image got audio");
        assert!(info.still, "{name}: source not recognized as a single still image");
        assert_eq!(info.fps, None, "{name}: a still image has no frame grid of its own");
        assert!(
            info.duration.0 >= 90_000 * 3600 * 100,
            "{name}: duration {} — an event longer than it would show empty space",
            info.duration.0
        );
        assert_eq!((info.width, info.height), (320, 180), "{name}: wrong size");

        // the frame arrives at ANY tick and it is ONE AND THE SAME
        let q = Quality::new(320, 180);
        let a = src.read_video_frame(Tick(0), Some(q)).unwrap_or_else(|e| panic!("{name} @0: {e}"));
        for t in [1_i64, 3 * 90_000, 9 * 90_000 + 7, 600 * 90_000] {
            let f = src
                .read_video_frame(Tick(t), Some(q))
                .unwrap_or_else(|e| panic!("{name} @{t}: {e}"));
            assert_eq!(f.rgba, a.rgba, "{name}: at tick {t} a different frame arrived");
        }
        assert!(a.rgba.iter().any(|&b| b != 0), "{name}: frame is empty");

        // audio — silence, not an error
        let burst = src.read_audio_burst(0).expect("a still image must have a silent burst");
        assert!(burst.data.iter().all(|&s| s == 0.0), "{name}: sound in the silence of a still image");
    }

    // PNG WITH ALPHA: the transparency reaches the frame
    let mut png = FfmpegSource::open(&fixture("still_alpha.png")).unwrap();
    let f = png.read_video_frame(Tick(0), Some(Quality::new(320, 180))).unwrap();
    let alphas: Vec<u8> = f.rgba.chunks_exact(4).map(|p| p[3]).collect();
    assert!(
        alphas.iter().any(|&a| a < 250),
        "PNG alpha dropped: frame is fully opaque (first: {:?})",
        &alphas[..8.min(alphas.len())]
    );
}

// ---- Source colour (source-colour-matrix) -------------------------------------

/// The centre pixel of an RGBA frame.
fn centre(rgba: &[u8], w: u32, h: u32) -> [u8; 3] {
    let i = ((h / 2 * w + w / 2) * 4) as usize;
    [rgba[i], rgba[i + 1], rgba[i + 2]]
}

/// t2892: a patch #C03020 written as BT.709 limited decodes to that colour — tagged at HD, tagged
/// at SD (the tag beats the size) and untagged at HD (the rule) — through the frame read, a
/// smaller size and a span at two sizes; read as BT.601 it would come back (180, 33, 33).
#[test]
fn t2892_bt709_source_decodes_to_its_colour() {
    const PATCH: [i32; 3] = [0xC0, 0x30, 0x20];
    const TOL: i32 = 3;
    let near = |c: [u8; 3], what: &str| {
        for k in 0..3 {
            assert!(
                (c[k] as i32 - PATCH[k]).abs() <= TOL,
                "{what}: decoded {c:?}, the patch is {PATCH:?} (± {TOL}); (180, 33, 33) is BT.601"
            );
        }
    };
    for (name, w, h, tagged) in [
        ("colour709_tagged_hd.mp4", 1280u32, 720u32, true),
        ("colour709_tagged_sd.mp4", 320, 180, true),
        ("colour709_untagged_hd.mp4", 1280, 720, false),
    ] {
        let path = fixture(name);
        let raw = kt_ffmpeg::Source::open(&path).unwrap();
        let p = raw.probe();
        assert_eq!(p.colour.matrix, kt_ffmpeg::colour::SourceMatrix::Bt709, "{name}");
        assert!(!p.colour.full_range, "{name}");
        assert_eq!(p.colour.matrix_tagged, tagged, "{name}");
        if tagged {
            assert_eq!((p.colour_tags.matrix, p.colour_tags.range, p.colour_tags.primaries), (1, 1, 1), "{name}");
        }
        let mut src = FfmpegSource::open(&path).unwrap();
        let f = src.read_video_frame(Tick(3000), Some(Quality::new(w, h))).unwrap();
        near(centre(&f.rgba, f.width, f.height), name);
        let small = src.read_video_frame(Tick(3000), Some(Quality::new(w / 2, h / 2))).unwrap();
        near(centre(&small.rgba, small.width, small.height), &format!("{name} at half size"));
        let mut raw = kt_ffmpeg::Source::open(&path).unwrap();
        let mut seen = 0;
        raw.read_video_span_sizes(&[(Tick(0), w, h, false), (Tick(0), w / 4, h / 4, false), (Tick(9000), w, h, false)], &mut |_, _, fr| {
            near(centre(&fr.rgba, fr.width, fr.height), &format!("{name} span {}×{}", fr.width, fr.height));
            seen += 1;
        })
        .unwrap();
        assert_eq!(seen, 3, "{name}");
    }
}

/// t2893: an untagged SD source and a JPEG still keep swscale's own conversion (BT.601, the
/// still full range): the context is not touched, and a decode is the same bytes twice
/// (invariant 11).
#[test]
fn t2893_untagged_sd_keeps_the_former_conversion() {
    for name in ["testsrc_h264.mp4", "still.jpg"] {
        let path = fixture(name);
        let raw = kt_ffmpeg::Source::open(&path).unwrap();
        let p = raw.probe();
        assert_eq!(p.colour.matrix, kt_ffmpeg::colour::SourceMatrix::Bt601, "{name}");
        let q = Some(Quality::new(320, 180));
        let a = FfmpegSource::open(&path).unwrap().read_video_frame(Tick(3000), q).unwrap();
        let b = FfmpegSource::open(&path).unwrap().read_video_frame(Tick(3000), q).unwrap();
        assert_eq!(a.rgba, b.rgba, "{name}: the same bytes on every decode");
    }
    let p = kt_ffmpeg::Source::open(&fixture("still.jpg")).unwrap().probe().clone();
    assert!(p.colour.full_range, "a JPEG is full range: {p:?}");
}

// ---- HDR and wide-gamut sources (hdr-sources-to-sdr) --------------------------------------------

/// The colours of the middles of `n` patches side by side.
fn patches(f: &kt_media::VideoFrame, n: u32) -> Vec<[u8; 3]> {
    let (w, h) = (f.width, f.height);
    (0..n)
        .map(|i| {
            let at = (((h / 2) * w + w * (2 * i + 1) / (2 * n)) * 4) as usize;
            [f.rgba[at], f.rgba[at + 1], f.rgba[at + 2]]
        })
        .collect()
}

fn opened(name: &str) -> FfmpegSource {
    FfmpegSource::open(&fixture(name)).unwrap()
}

fn native(name: &str) -> kt_media::VideoFrame {
    opened(name).read_video_frame(Tick(0), None).unwrap()
}

/// t3800: the transfer, the primaries and the peak, the latter from the stream's first picture whichever
/// frame is asked first.
#[test]
fn t3800_the_transfer_and_the_peak_are_read() {
    use kt_ffmpeg::colour::{ColourTags, PeakFrom};
    for (name, transfer, primaries, peak) in [
        ("hdr_pq_cll.mp4", 16, 9, Some((4000, PeakFrom::MaxCll))),
        ("hdr_pq_disp.mp4", 16, 9, Some((4000, PeakFrom::Mastering))),
        ("hdr_pq.mp4", 16, 9, Some((1000, PeakFrom::Default))),
        ("hdr_pq_late.mp4", 16, 9, Some((1000, PeakFrom::Default))),
        ("hdr_pq_box.mp4", 16, 9, Some((4000, PeakFrom::MaxCll))),
        ("hdr_hlg.mp4", 18, 9, None),
        ("hdr_bt2020.mp4", 14, 9, None),
        ("hdr_p3.mp4", 1, 12, None),
        ("hdr_hlg_tagless.mp4", 2, 2, None),
    ] {
        let path = fixture(name);
        let raw = kt_ffmpeg::Source::open(&path).unwrap();
        let p = raw.probe();
        let ColourTags { transfer: t, primaries: pr, .. } = p.colour_tags;
        assert_eq!((t, pr, p.peak), (transfer, primaries, peak), "{name}");
        let last = match name {
            "hdr_pq_late.mp4" => 7,
            _ => 3,
        };
        let frame = |s: &mut FfmpegSource, i: i64| s.read_video_frame(Tick(i * 9000 + 4500), None).unwrap().rgba;
        let (mut on, mut back) = (opened(name), opened(name));
        let forward: Vec<_> = (0..=last).map(|i| frame(&mut on, i)).collect();
        for i in (0..=last).rev() {
            assert!(frame(&mut back, i) == forward[i as usize], "{name}: frame {i} read backwards");
        }
    }
    // a peak another decoder read is not asked again, and is the one that holds
    let path = fixture("hdr_pq_late.mp4");
    let s = kt_ffmpeg::Source::open(&path).unwrap();
    let (a, v) = s.packet_index();
    let prebuilt = kt_ffmpeg::PrebuiltIndex { audio_pts: a.to_vec(), video_keyframes: v.to_vec(), hdr_peak: Some((777, PeakFrom::MaxCll)) };
    let second = kt_ffmpeg::Source::open_with_index(&path, Some(prebuilt)).unwrap();
    assert_eq!(second.probe().peak, Some((777, PeakFrom::MaxCll)));
}

/// t3802: an SDR picture goes the way it always went: the stored colours are the former build's.
#[test]
fn t3802_an_sdr_source_does_not_move() {
    for (name, want) in [("hdr_sdr709.mp4", SDR709), ("hdr_sdr601.mp4", SDR601)] {
        let mut s = opened(name);
        assert_eq!(s.colour().unwrap().said(), "SDR", "{name}");
        let f = s.read_video_frame(Tick(0), None).unwrap();
        assert_eq!(patches(&f, 8), want, "{name}");
    }
    for name in ["testsrc_h264.mp4", "colour709_tagged_hd.mp4", "still.jpg", "still_alpha.png", "testsrc_vp9.webm"] {
        assert!(!opened(name).colour().unwrap().mapped(), "{name}");
    }
    assert!(!opened("hdr_hlg_tagless.mp4").colour().unwrap().mapped());
}

const SDR709: [[u8; 3]; 8] =
    [[62; 3], [126; 3], [189; 3], [253; 3], [253, 0, 0], [0, 254, 0], [0, 0, 253], [229, 152, 24]];
const SDR601: [[u8; 3]; 8] =
    [[62; 3], [126; 3], [189; 3], [253; 3], [253, 0, 0], [0, 254, 0], [0, 0, 253], [229, 152, 25]];

/// t3803: PQ and HLG patches at two sizes, by one and by four converter threads: their stored frames.
#[test]
fn t3803_pq_and_hlg_map_to_their_stored_frames() {
    let codes = |name: &str, n| patches(&native(name), n);
    for (name, want) in [
        ("hdr_pq.mp4", &[28i32, 73, 108, 142, 189, 230, 250, 255][..]),
        ("hdr_pq_cll.mp4", &[28, 73, 108, 142, 178, 210, 233, 250]),
        ("hdr_hlg.mp4", &[109, 143, 230, 255]),
    ] {
        let got = codes(name, want.len() as u32);
        for (c, w) in got.iter().zip(want) {
            assert!(c.iter().all(|v| (*v as i32 - w).abs() <= 2), "{name}: {got:?}, wanted {want:?}");
        }
    }
    let mut other = std::collections::BTreeSet::new();
    for (name, w, stored) in [("hdr_pq.mp4", 256, STORED_PQ), ("hdr_pq_cll.mp4", 256, STORED_PQ_4000), ("hdr_hlg.mp4", 128, STORED_HLG)] {
        let keys: Vec<_> = (0..4)
            .flat_map(|i| [(w, 64), (w / 2, 32)].map(|(width, height)| (Tick(i * 9000), Quality::new(width, height))))
            .collect();
        for threads in [1, 4] {
            let settings = kt_ffmpeg::DecodeSettings { decode_threads: 1, rgba_threads: threads, device: false, claim: false };
            let mut s = kt_ffmpeg::with_decode_settings(settings, || opened(name));
            let mut n = 0;
            s.read_video_span_qualities(&keys, &mut |k, q, f| {
                let hash = xxhash_rust::xxh3::xxh3_64(&f.rgba);
                let want = stored[(q.width != w) as usize];
                if hash != want {
                    other.insert(format!("{name} {}×{}: {hash:#018x} ({k:?}, {threads} threads)", q.width, q.height));
                }
                n += 1;
            })
            .unwrap();
            assert_eq!(n, 8, "{name}");
        }
    }
    assert!(other.is_empty(), "not the stored frames: {other:#?}");
}

// full size, half size
const STORED_PQ: [u64; 2] = [0x9411_100e_5306_8651, 0x6dba_1a19_8cae_5c72];
const STORED_PQ_4000: [u64; 2] = [0x1b9b_9d00_777f_4993, 0x0f0b_446c_077d_dc4e];
const STORED_HLG: [u64; 2] = [0xb638_5d8c_593f_d9bf, 0xf7e1_5ba8_f64d_8b1d];

/// t3881 (hdr-sources-to-sdr D10, kkt-26.11.20 A25): a deep decode keeps the highlights and
/// the steps — the 203 cd/m² patch reads 1.0, the 1000 cd/m² one about 4.93 (no tone map,
/// nothing clipped — the 8-bit map reads it 255), and the 10-bit ramp holds its steps in order.
#[test]
fn t3881_a_deep_decode_keeps_the_highlights_and_the_steps() {
    let mut s = opened("hdr_pq.mp4");
    let deep = Quality::new(256, 64).with_deep(true);
    let f = s.read_video_frame(Tick(0), Some(deep)).unwrap();
    assert_eq!(f.form, kt_media::Form::Rgba16F, "the deep request is answered in the deep form");
    let at = |i: u32| ((32 * 256 + 256 * (2 * i + 1) / 16) * 8) as usize;
    let patch =
        |i: u32| kt_plugin_api::f16::f32_of(u16::from_le_bytes([f.rgba[at(i)], f.rgba[at(i) + 1]]));
    let nits = [1.0f64, 10.0, 26.0, 50.0, 100.0, 203.0, 400.0, 1000.0];
    for (i, n) in nits.iter().enumerate() {
        let want = (*n / 203.0) as f32;
        let got = patch(i as u32);
        // the source's own 10-bit quantization of the PQ signal moves every patch a step
        // of a code (the 203 patch decodes its code 512 of 1023 to 1.004); the deep decode
        // itself is exact — t4142b holds the kernel's landmarks bit for bit
        let tol = if i < 4 { 0.02 } else { 0.005 };
        assert!((got - want).abs() <= want.abs() * tol, "patch {n} nits in linear: {got}, want {want}");
    }
    assert!(patch(5) > 0.995 && patch(5) < 1.005, "the reference white is 1.0");
    assert!(patch(7) > 4.9, "a 1000 cd/m² highlight stays past white");

    // the ramp: the 10-bit source's steps in order, none lost and none clipped
    let mut s = opened("hdr_ramp.mp4");
    let deep = Quality::new(1312, 16).with_deep(true);
    let f = s.read_video_frame(Tick(0), Some(deep)).unwrap();
    assert_eq!(f.form, kt_media::Form::Rgba16F);
    let row = &f.rgba[(8 * f.width * 8) as usize..][..(f.width * 8) as usize];
    // the GREEN channel of each pixel, as t3804 reads it (the alpha is not the ramp's)
    let line: Vec<f32> = row
        .chunks_exact(8)
        .map(|px| kt_plugin_api::f16::f32_of(u16::from_le_bytes([px[2], px[3]])))
        .collect();
    assert!(line.windows(2).all(|p| p[0] <= p[1]), "a step down in the deep ramp");
    // the SOURCE's own steps: its columns are 10-bit codes (64..) drawn two at a time and
    // cut to 1312 — 656 of them. The deep decode holds every one (t3804's 8-bit form, the
    // same fixture, keeps a fifth of its steps).
    let mut distinct = line.clone();
    distinct.sort_by(|a, b| a.total_cmp(b));
    distinct.dedup();
    let distinct = distinct.len();
    assert!(distinct >= 656, "the source's steps lost: {distinct}");
}

/// t3804: a 10-bit PQ ramp keeps its steps.
#[test]
fn t3804_a_ten_bit_gradient_keeps_its_steps() {
    let f = native("hdr_ramp.mp4");
    let row = &f.rgba[(8 * f.width * 4) as usize..][..(f.width * 4) as usize];
    let g: Vec<u8> = row.chunks_exact(4).map(|p| p[1]).collect();
    assert!(g.windows(2).all(|p| p[0] <= p[1]), "a step down: {g:?}");
    let mut levels = g.clone();
    levels.dedup();
    assert!(levels.len() > 200, "{} levels", levels.len());
}

/// t3806: BT.2020 and P3 SDR files: neutrals keep their codes, the pure colours come in.
#[test]
fn t3806_wide_sdr_files_are_mapped() {
    for (name, said) in [("hdr_bt2020.mp4", "wide BT.2020 → 709"), ("hdr_p3.mp4", "wide P3 → 709")] {
        assert_eq!(opened(name).colour().unwrap().said(), said);
        let got = patches(&native(name), 8);
        for (c, v) in got.iter().zip([0.25, 0.5, 0.75, 1.0]) {
            let want = (v * 255.0f64).round() as i32;
            assert!(c.iter().all(|x| (*x as i32 - want).abs() <= 1), "{name}: {got:?}");
        }
        let [r, g, b] = [got[4], got[5], got[6]];
        assert!(r[0] > 250 && r[1] > 20 && r[2] > 20, "{name}: the red moved whole: {r:?}");
        assert!(g[1] > 200 && g[1] < 255 && g[2] > 20, "{name}: the green: {g:?}");
        assert!(b[2] > 180 && b[0] < 60 && b[1] < 60, "{name}: the blue: {b:?}");
        // in the gamut already: a colour of its own, not the source's numbers
        assert_ne!(got[7], [230, 153, 26], "{name}");
    }
}

/// t3811: the trace's record of a source's open names its path and its peak.
#[test]
fn t3811_the_trace_names_the_path() {
    use kt_time::trace::{self, Ev, decode_open, testing};
    let files = ["hdr_hlg.mp4", "hdr_pq_cll.mp4", "testsrc_h264.mp4"].map(|n| (n, fixture(n)));
    let items = testing::capture(|| {
        for (_, path) in &files {
            FfmpegSource::open(path).unwrap();
        }
    });
    for (name, said, peak) in [
        ("hdr_hlg.mp4", "HDR HLG → SDR", 0),
        ("hdr_pq_cll.mp4", "HDR PQ → SDR, peak 4000 (MaxCLL)", 4000),
        ("testsrc_h264.mp4", "SDR", 0),
    ] {
        let r = testing::recs(&items)
            .into_iter()
            .find(|r| r.kind() == Some(Ev::DecodeOpen) && r.aux == decode_open::COLOUR && r.id == trace::name(name) as u64)
            .unwrap_or_else(|| panic!("no record of {name}"));
        assert_eq!((r.b, r.a), (trace::name(said) as u64, peak), "{name}");
    }
}

// ---- t5117: the source timecode (multicam-convenience 2.1) ------------------

/// t5117 — the cameras stand by their own timecodes: the muxer's tmcd track is
/// read (the muxer's tag, the video stream's tag, then the tmcd stream),
/// DROP-FRAME understood (the skipped frames are added back — the answer is
/// the continuous frame index of the file's grid, in ticks), and a file
/// without a timecode says None rather than zero.
#[test]
fn t5117_the_source_timecode_is_read() {
    let st = std::process::Command::new("ffmpeg").arg("-version").status();
    if st.is_err() {
        return; // the fixtures need ffmpeg in PATH (the same gate gen.sh has)
    }

    // NDF at 25: 01:20:30:12 = (4830 s × 25) + 12 = 120762 frames; a tick is
    // 90000/25 = 3600
    let ndf = FfmpegSource::open(&fixture("testsrc_tc_25.mp4")).expect("the fixture opens");
    assert_eq!(
        ndf.info().start_tc,
        Some(Tick(120762 * 3600)),
        "the NDF timecode: the continuous frame index of the file's grid"
    );

    // DF at 30000/1001: 01:20:30;12 — the displayed minute total is 80, so 2
    // frames per minute are skipped except every tenth: +2×(80−8) = +144 on
    // top of (4830 × 30) + 12; a tick is 90000×1001/30000 = 3003
    let df = FfmpegSource::open(&fixture("testsrc_tc_df.mov")).expect("the fixture opens");
    assert_eq!(
        df.info().start_tc,
        Some(Tick(145056 * 3003)),
        "the DF timecode: the skipped frames are added back"
    );

    // no timecode: None, never zero (a zero would silently pretend a match)
    let plain = FfmpegSource::open(&fixture("testsrc_h264.mp4")).expect("the fixture opens");
    assert_eq!(plain.info().start_tc, None, "no tag, no tmcd — None");
}
