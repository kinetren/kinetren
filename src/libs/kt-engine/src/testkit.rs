//! Comparing sound with a stored reference (determinism-relaxed D2): the audio twin of kt-gpu's `FrameTol`. A test compares
//! a rendered stream only through [`assert_audio_close`] and a class; an ad-hoc epsilon MUST NOT appear.
//!
//! Three classes, by what the processing is:
//! - [`AudioTol::EXACT`]: bytes. The unprocessed mix, the crossfade, silence, the source through the warp at rate 1.
//! - [`AudioTol::CLOSE`]: linear processing (filters, EQ, the warp's resampler, delays, the reverb's linear part, sums in a new
//!   order): the largest difference and the RMS of the difference.
//! - [`AudioTol::SIGNAL`]: processing where a last bit flips a decision (dynamics with a threshold, quantisers, pitch shift,
//!   chaotic feedback): the integrated loudness and a third-octave spectrum.
//!
//! The ceilings are ×2 the largest difference measured (task 1.2, the numbers in the change's design, revision 2): `std`
//! against the former frozen math on glibc, mingw under wine, and the AVX2 against the baseline path.
//!
//! It also holds the video tests' one lost executor, [`LostGpu`] (video-device-recovery task 3.3).

use crate::{FramePlan, GpuBackendInfo, GpuExecError, VideoGpuExec};
use kt_plugin_api::math::FrozenMath;
use kt_time::AUDIO_CHANNELS;

/// How two streams are compared.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum AudioTol {
    /// Bit for bit.
    Exact,
    /// `max |Δ| ≤ max_abs` and `RMS(Δ) ≤ rms_dbfs`.
    Close { max_abs: f32, rms_dbfs: f64 },
    /// Integrated loudness within `lu`, and every third-octave band the reference has above `floor_dbfs` within `band_db`.
    Signal { lu: f64, band_db: f64, floor_dbfs: f64 },
}

impl AudioTol {
    pub const EXACT: AudioTol = AudioTol::Exact;
    /// Twice the EQ's 9.5e-7 with curved bands on the scalar path (`KT_SIMD=0`, t2680), the largest of a CLOSE kind
    /// against the frozen math on AVX; the RMS 6 dB above the worst, phaser's −148.0 dBFS.
    pub const CLOSE: AudioTol = AudioTol::Close { max_abs: 1.9e-6, rms_dbfs: -142.0 };
    /// Twice pitch shift's 5.1e-6 LU (WSOLA, t973c) and its vocoder's 2.71e-3 dB a band (t2680's laps on rustfft's SSE
    /// path, a CPU without AVX under qemu), the largest of a SIGNAL kind against the frozen math on AVX.
    pub const SIGNAL: AudioTol = AudioTol::Signal { lu: 1.1e-5, band_db: 5.5e-3, floor_dbfs: -60.0 };
}

/// The class of every audio kind by its tag (t4180: a kind without a row fails). A new audio kind adds its row with the
/// class its processing belongs to; a row moves to a looser class only with a measurement that says why.
pub fn audio_class(tag: &str) -> Option<AudioTol> {
    Some(match tag {
        // linear, or smooth where a last bit cannot flip anything
        "gain" | "slowed_reverb" | "slowed" | "filter" | "eq" | "distortion" | "stereo_width" | "band_split" | "tremolo" | "auto_pan" | "vibrato"
        | "chorus" | "flanger" | "phaser" | "delay" => AudioTol::CLOSE,
        // a threshold, a quantiser, a pitch tracker, a simulated device's noise and decisions
        "bitcrusher" | "compressor" | "gate" | "limiter" | "pitch_shift" | "vhs_tape_sound" | "datamosh_sound"
        | "camera_isp_sound" => AudioTol::SIGNAL,
        _ => return None,
    })
}

fn rms_dbfs(ms: f64) -> f64 {
    if ms <= 0.0 { f64::NEG_INFINITY } else { 10.0 * ms.flog10() }
}

/// The mean square of each third-octave band (ISO centres 25 Hz … 20 kHz) of the channels' mean, in dBFS of a sine's power
/// (a full-scale sine reads 0 dB): Hann-windowed 8192-sample segments, half overlapping, averaged.
pub fn third_octaves(stream: &[f32]) -> Vec<(f64, f64)> {
    use realfft::RealFftPlanner;
    const N: usize = 8192;
    const RATE: f64 = kt_time::AUDIO_SAMPLE_RATE as f64;
    let mono: Vec<f32> = stream.chunks_exact(AUDIO_CHANNELS).map(|f| f.iter().sum::<f32>() / AUDIO_CHANNELS as f32).collect();
    let window: Vec<f32> =
        (0..N).map(|i| (0.5 - 0.5 * (2.0 * std::f64::consts::PI * i as f64 / N as f64).fcos()) as f32).collect();
    let wsum: f64 = window.iter().map(|w| (*w as f64) * (*w as f64)).sum();
    let fft = RealFftPlanner::<f32>::new().plan_fft_forward(N);
    let mut power = vec![0f64; N / 2 + 1];
    let mut segments = 0usize;
    let mut buf = fft.make_input_vec();
    let mut spec = fft.make_output_vec();
    let mut at = 0usize;
    while at + N <= mono.len().max(N) {
        for i in 0..N {
            buf[i] = mono.get(at + i).copied().unwrap_or(0.0) * window[i];
        }
        fft.process(&mut buf, &mut spec).expect("a forward transform of its own size");
        for (p, c) in power.iter_mut().zip(&spec) {
            *p += (c.re as f64) * (c.re as f64) + (c.im as f64) * (c.im as f64);
        }
        segments += 1;
        at += N / 2;
    }
    // Parseval: the bins' power over the window's energy is the segment's mean square; a one-sided spectrum counts twice
    let norm = 2.0 / (segments.max(1) as f64 * N as f64 * wsum);
    (-16..=13)
        .map(|n| {
            let fc = 1000.0 * 2f64.fpowf(n as f64 / 3.0);
            let (lo, hi) = (fc * 2f64.fpowf(-1.0 / 6.0), fc * 2f64.fpowf(1.0 / 6.0));
            let bins = |f: f64| (f * N as f64 / RATE).round() as usize;
            let ms: f64 = power[bins(lo).min(N / 2)..bins(hi).min(N / 2 + 1)].iter().sum::<f64>() * norm;
            // a sine of amplitude 1 has a mean square of ½: it reads 0 dB
            (fc, rms_dbfs(2.0 * ms))
        })
        .collect()
}

fn integrated(stream: &[f32]) -> Option<f64> {
    let mut m = kt_fx::audio::loudness::LoudnessMeter::new();
    m.feed(stream);
    m.finish().lufs
}

/// What lies between two streams, in every class's measures (determinism-relaxed 1.2: the thresholds are set at twice
/// what a platform, a path or the math moved): max |Δ|, the RMS of Δ in dBFS, the loudness difference in LU and the
/// worst third-octave band above −60 dBFS. `KT_PRINT_DIFF=1` prints it from every `assert_audio_close`, `KT_PRINT_DIFF=only`
/// prints and judges nothing (a measuring run).
pub fn audio_diff(got: &[f32], reference: &[f32]) -> String {
    let (mut worst, mut sum) = (0f32, 0f64);
    for (a, b) in got.iter().zip(reference) {
        let d = (a - b).abs();
        worst = if d.is_nan() { f32::INFINITY } else { worst.max(d) };
        sum += (d as f64) * (d as f64);
    }
    let rms = rms_dbfs(sum / got.len().max(1) as f64);
    let lu = match (integrated(got), integrated(reference)) {
        (Some(a), Some(b)) => (a - b).abs(),
        _ => 0.0,
    };
    let band = third_octaves(got)
        .iter()
        .zip(&third_octaves(reference))
        .filter(|(_, (_, r))| *r >= -60.0)
        .map(|((_, g), (_, r))| (g - r).abs())
        .fold(0.0f64, f64::max);
    format!("max {worst:e}\trms {rms:.1} dBFS\tlu {lu:e}\tband {band:e} dB")
}

/// Compare `got` with `reference` by `tol`; a failure says where and by how much. Interleaved 48 kHz stereo f32.
pub fn assert_audio_close(got: &[f32], reference: &[f32], tol: AudioTol, label: &str) {
    assert_eq!(got.len(), reference.len(), "{label}: {} samples against the reference's {}", got.len(), reference.len());
    if std::env::var_os("KT_PRINT_DIFF").is_some() {
        eprintln!("KT_DIFF audio\t{label}\t{}", audio_diff(got, reference));
        // `only`: a measuring run reads every case and judges none
        if std::env::var_os("KT_PRINT_DIFF").is_some_and(|v| v == "only") {
            return;
        }
    }
    match tol {
        AudioTol::Exact => {
            if let Some(i) = got.iter().zip(reference).position(|(a, b)| a.to_bits() != b.to_bits()) {
                panic!(
                    "{label}: not the reference's bytes: sample {i} (frame {}, channel {}) is {} against {}",
                    i / AUDIO_CHANNELS,
                    i % AUDIO_CHANNELS,
                    got[i],
                    reference[i]
                );
            }
        }
        AudioTol::Close { max_abs, rms_dbfs: rms_ceiling } => {
            let (mut worst, mut at, mut sum) = (0f32, 0usize, 0f64);
            for (i, (a, b)) in got.iter().zip(reference).enumerate() {
                let d = (a - b).abs();
                if d.is_nan() || d > worst {
                    // a NaN on either side is the worst there is
                    worst = if d.is_nan() { f32::INFINITY } else { d };
                    at = i;
                }
                sum += (d as f64) * (d as f64);
            }
            let rms = rms_dbfs(sum / got.len().max(1) as f64);
            assert!(
                worst <= max_abs && rms <= rms_ceiling,
                "{label}: outside CLOSE: max |Δ| {worst:e} ({:.1} dBFS) at frame {} channel {} (allowed {max_abs:e}), RMS of Δ \
                 {rms:.1} dBFS (allowed {rms_ceiling})",
                20.0 * (worst as f64).flog10(),
                at / AUDIO_CHANNELS,
                at % AUDIO_CHANNELS
            );
        }
        AudioTol::Signal { lu, band_db, floor_dbfs } => {
            match (integrated(got), integrated(reference)) {
                (Some(a), Some(b)) => assert!((a - b).abs() <= lu, "{label}: loudness {a:.3} LUFS against {b:.3} (allowed ±{lu} LU)"),
                (None, None) => {}
                (a, b) => panic!("{label}: loudness {a:?} against {b:?}: one of them is silence"),
            }
            let (g, r) = (third_octaves(got), third_octaves(reference));
            let off: Vec<String> = g
                .iter()
                .zip(&r)
                .filter(|((_, gd), (_, rd))| *rd >= floor_dbfs && (gd - rd).abs() > band_db)
                .map(|((f, gd), (_, rd))| format!("{f:.0} Hz: {gd:.2} dB against {rd:.2}"))
                .collect();
            assert!(off.is_empty(), "{label}: third-octave bands outside ±{band_db} dB: {off:?}");
        }
    }
}

/// The answer a lost or refused executor gives every composing ask (video-device-recovery
/// D1/D8, task 3.3).
#[derive(Clone)]
pub enum LostAnswer {
    /// The device is declared lost (the callback's word).
    DeviceLost,
    /// The frame was refused while the device is alive: `what` names the site, `text` the words.
    Refused { what: &'static str, text: String },
    /// A rule of the API was broken by the frame.
    Validation(String),
}

/// One executor that answers what it is told (video-device-recovery D1/D8, task 3.3): the ONE
/// fake for every test that needs a lost or refused executor — kt-app's six copies of a dead
/// executor become this one (lost-device-words' review A3, owed by its task 7.3). With an
/// `inner`, the first `after` asks go to it whole and the rest take the answer — the shape of
/// the live stand-in (`KT_VIDEO_DEVICE=lost-after=N`, D12), whose wrapper is this type too.
pub struct LostGpu {
    info: GpuBackendInfo,
    answer: LostAnswer,
    /// `None` — every ask takes the answer; `Some(n)` — the first `n` asks go to `inner`.
    after: Option<u32>,
    composes: std::sync::atomic::AtomicU32,
    inner: Option<std::sync::Arc<dyn VideoGpuExec>>,
}

impl LostGpu {
    /// An executor whose every ask is answered `DeviceLost`.
    pub fn device_lost(info: GpuBackendInfo) -> std::sync::Arc<Self> {
        Self::answered(LostAnswer::DeviceLost, info)
    }

    /// An executor whose every ask is answered `Refused { what, text }` — the device is alive.
    pub fn refusing(
        what: &'static str,
        text: impl Into<String>,
        info: GpuBackendInfo,
    ) -> std::sync::Arc<Self> {
        Self::answered(LostAnswer::Refused { what, text: text.into() }, info)
    }

    /// An executor whose every ask is answered `Validation(text)`.
    pub fn invalid(text: impl Into<String>, info: GpuBackendInfo) -> std::sync::Arc<Self> {
        Self::answered(LostAnswer::Validation(text.into()), info)
    }

    /// The first `after` asks go to `inner` whole, the rest take `answer` (D12's `lost-after=N`).
    pub fn after(
        inner: std::sync::Arc<dyn VideoGpuExec>,
        after: u32,
        answer: LostAnswer,
        info: GpuBackendInfo,
    ) -> std::sync::Arc<Self> {
        std::sync::Arc::new(Self {
            info,
            answer,
            after: Some(after),
            composes: std::sync::atomic::AtomicU32::new(0),
            inner: Some(inner),
        })
    }

    /// The plain answerer: no inner, every ask takes `answer`.
    pub fn answered(answer: LostAnswer, info: GpuBackendInfo) -> std::sync::Arc<Self> {
        std::sync::Arc::new(Self {
            info,
            answer,
            after: None,
            composes: std::sync::atomic::AtomicU32::new(0),
            inner: None,
        })
    }

    fn err(&self) -> GpuExecError {
        match &self.answer {
            LostAnswer::DeviceLost => GpuExecError::DeviceLost,
            LostAnswer::Refused { what, text } => GpuExecError::Refused {
                what,
                text: text.clone(),
            },
            LostAnswer::Validation(text) => GpuExecError::Validation(text.clone()),
        }
    }
}

impl VideoGpuExec for LostGpu {
    fn execute_into(
        &self,
        p: &FramePlan<'_>,
        out: &mut Vec<u8>,
    ) -> Result<bool, GpuExecError> {
        let n = self.composes.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        if let (Some(a), Some(inner)) = (self.after, &self.inner)
            && n < a
        {
            return inner.execute_into(p, out);
        }
        Err(self.err())
    }

    fn info(&self) -> &GpuBackendInfo {
        &self.info
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sine(hz: f64, amp: f32, frames: usize) -> Vec<f32> {
        (0..frames)
            .flat_map(|i| {
                let v = amp * (2.0 * std::f64::consts::PI * hz * i as f64 / 48_000.0).fsin() as f32;
                [v, v]
            })
            .collect()
    }

    /// The classes themselves (t4180's first half): each passes what it admits and fails what it does not; a full-scale
    /// sine reads 0 dB in its band.
    #[test]
    fn the_classes_admit_their_differences_and_no_more() {
        let a = sine(1000.0, 0.5, 48_000);
        assert_audio_close(&a, &a, AudioTol::EXACT, "same");
        // a last bit: EXACT fails, CLOSE passes
        let mut b = a.clone();
        b[777] = f32::from_bits(b[777].to_bits() + 1);
        assert!(std::panic::catch_unwind(|| assert_audio_close(&b, &a, AudioTol::EXACT, "bit")).is_err());
        assert_audio_close(&b, &a, AudioTol::CLOSE, "bit");
        // −120 dB of DC everywhere: CLOSE fails, SIGNAL (which hears no DC) passes
        let c: Vec<f32> = a.iter().map(|v| v + 1e-6).collect();
        assert!(std::panic::catch_unwind(|| assert_audio_close(&c, &a, AudioTol::CLOSE, "dc")).is_err());
        assert_audio_close(&c, &a, AudioTol::SIGNAL, "dc");
        // 1 dB louder: SIGNAL fails
        let d: Vec<f32> = a.iter().map(|v| v * 1.122).collect();
        assert!(std::panic::catch_unwind(|| assert_audio_close(&d, &a, AudioTol::SIGNAL, "1 dB")).is_err());
        // the band of a full-scale sine reads 0 dB, its neighbours far below
        let full = sine(1000.0, 1.0, 48_000);
        let bands = third_octaves(&full);
        let (_, at1k) = bands.iter().find(|(f, _)| (*f - 1000.0).abs() < 1.0).unwrap();
        assert!(at1k.abs() < 0.5, "1 kHz band of a full-scale sine: {at1k} dB");
        let (_, at250) = bands.iter().find(|(f, _)| (*f - 250.0).abs() < 5.0).unwrap();
        assert!(*at250 < -60.0, "250 Hz band of a 1 kHz sine: {at250} dB");
    }
}
