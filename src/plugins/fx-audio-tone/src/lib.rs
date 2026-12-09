//! Tone audio effects as plugins (plugin-api-stage1, stage 3): filter, eq, distortion, bitcrusher,
//! stereo_width. Each node is the R.47 node of kt-fx moved verbatim onto `kt_plugin_api::dsp`; its
//! passport repeats the enum variant's fields in their order, types and defaults (t973 holds the
//! bytes of the file, GOLDEN_AUDIO the bytes of the sound).

use kt_plugin_api::math::FrozenMath;
use std::sync::Arc;

use kt_plugin_api::dsp::{AUDIO_SAMPLE_RATE, Biquad, BiquadKind, CH, Memo, SmoothedParam, TUNE_STEP, Tick, apply_width, softclip};
use kt_plugin_api::{
    AudioKernel, AudioState, Decl, HostOpts, Manifest, Media, ParamKind, ParamSpec, ParamUnit,
    ParamValues, Plugin, RowDecl, SlotCurves, Store, UiDecl,
};

/// The plugins of this family, in the assembler's order.
pub fn plugins() -> Vec<Arc<dyn Plugin>> {
    vec![
        Arc::new(Filter::new()),
        Arc::new(Eq::new()), Arc::new(Distortion::new()), Arc::new(Bitcrusher::new()), Arc::new(StereoWidth::new()),
        Arc::new(BandSplit::new())]
}

/// Stereo width m/s (R.47): 0 — mono, 1 — as recorded, 2 — wider.
pub struct StereoWidth {
    m: Manifest,
}

impl StereoWidth {
    pub fn new() -> StereoWidth {
        StereoWidth {
            m: Manifest {
                id: "stereo_width".into(),
                media: Media::AudioFx,
                // the variant's field: `width: f32`, default 1.0, always written
                passport: vec![ParamSpec::num("width", 0.0, 2.0, 1.0, 0.01, ParamUnit::Ratio, ParamKind::Smooth)],
                rows: vec![RowDecl { store: Store::F32, omit_default: false }],
                decl: Decl { state: true, outputs: WIDTH_OUTPUTS, ..Decl::default() },
                ui: UiDecl {
                    name: "Stereo Width",
                    category_key: "fxreg.cat.stereo",
                    keywords_key: "fxreg.kw.stereowidth",
                    ..UiDecl::default()
                },
            },
        }
    }
}

impl Default for StereoWidth {
    fn default() -> StereoWidth {
        StereoWidth::new()
    }
}

impl Plugin for StereoWidth {
    fn manifest(&self) -> &Manifest {
        &self.m
    }
    fn audio(&self) -> Option<&dyn AudioKernel> {
        Some(self)
    }
}

/// Stereo width's extra outputs (fx-graph-outputs D4): the mid of what it gives in both channels and its side as
/// (S, −S), so a Sum of the two is the line output again.
pub const WIDTH_OUTPUTS: &[kt_plugin_api::OutputDecl] = &[
    kt_plugin_api::OutputDecl { name_key: "fxout.ms_mid", kind: kt_plugin_api::OutputKind::Sound },
    kt_plugin_api::OutputDecl { name_key: "fxout.ms_side", kind: kt_plugin_api::OutputKind::Sound },
];

impl AudioKernel for StereoWidth {
    fn build(&self, _opts: &HostOpts) -> Box<dyn AudioState> {
        Box::new(WidthNode { width: SmoothedParam::with_ms(1.0, 20.0) })
    }
}

/// Stereo m/s width. width == 1.0 — an EXPLICIT pass-through (m/s repacking is
/// not byte-identical).
#[derive(Clone)]
struct WidthNode {
    width: SmoothedParam,
}

impl AudioState for WidthNode {
    fn fork(&self) -> Option<Box<dyn AudioState>> {
        Some(Box::new(self.clone()))
    }
    fn apply(&mut self, k: &[f64], _structural: bool) {
        let width = k[0] as f32;
        self.width.set_target(width.clamp(0.0, 2.0));
    }

    fn set_targets(&mut self, c: &dyn SlotCurves, s: f64) {
        self.width.set_target(c.value("width", self.width.target as f64, s) as f32);
    }

    fn process(&mut self, buf: &mut [f32], _pos: i64, _key: Option<&[f32]>) {
        // at the CPU's level, the same bytes (audio-fx-cost, `kt_plugin_api::cpu`)
        kt_plugin_api::fast!({
            if self.width.value() == 1.0 && self.width.target == 1.0 {
                return;
            }
            // standing still: the same width every frame, ticked once (kernel-specialization)
            if kt_plugin_api::cpu::specialized() && self.width.still() {
                let w = self.width.value().clamp(0.0, 2.0);
                for fr in buf.chunks_exact_mut(CH) {
                    apply_width(fr, w);
                }
                return;
            }
            for fr in buf.chunks_exact_mut(CH) {
                let w = self.width.tick().clamp(0.0, 2.0);
                apply_width(fr, w);
            }
        })
    }

    fn process_split(&mut self, buf: &mut [f32], pos: i64, key: Option<&[f32]>, outs: &mut [Option<&mut [f32]>]) {
        self.process(buf, pos, key);
        for (i, fr) in buf.chunks_exact(CH).enumerate() {
            let (m, s) = ((fr[0] + fr[1]) * 0.5, (fr[0] - fr[1]) * 0.5);
            for (k, o) in outs.iter_mut().enumerate().take(2) {
                if let Some(o) = o {
                    let v = if k == 0 { [m, m] } else { [s, -s] };
                    o[i * CH..i * CH + CH].copy_from_slice(&v);
                }
            }
        }
    }

    fn reset(&mut self) {
        self.width.reset_to_target();
    }
}

// ---------------------------------------------------------------------------
// eq, distortion, bitcrusher (moved from kt-fx `audio/nodes.rs`, stage 3)
// ---------------------------------------------------------------------------

/// A numeric row of a moved kind: an `f32` field, written always or omitted at its default.
fn row(omit_default: bool) -> RowDecl {
    RowDecl { store: Store::F32, omit_default }
}

fn audio_manifest(id: &'static str, passport: Vec<ParamSpec>, rows: Vec<RowDecl>, ui: UiDecl, decl: Decl) -> Manifest {
    Manifest { id: id.into(), media: Media::AudioFx, passport, rows, decl, ui }
}

/// The Q of the EQ shelves and the mid-band Q floor — the SAME numbers for the
/// sound and for the frequency response graph (R.48, item 347).
pub const EQ_SHELF_Q: f32 = 0.707;
pub const EQ_MID_Q_FLOOR: f32 = 0.3;

/// Frequency response of the whole equalizer at frequency `at_hz`, dB. Values — in the order
/// of the passport: low_gain, low_freq, mid_gain, mid_freq, mid_q,
/// high_gain, high_freq. The cascade = the sum of dB; the filters are tuned by the same
/// `tune` that sounds, so the curve in the UI equals what is heard.
pub fn eq_mag_db(v: &[f32; 7], at_hz: f32) -> f64 {
    let mut b = Biquad::default();
    let mut db = 0.0;
    b.tune(&BiquadKind::LowShelf, v[1], EQ_SHELF_Q, v[0]);
    db += b.mag_db(at_hz);
    b.tune(&BiquadKind::Peak, v[3], v[4].max(EQ_MID_Q_FLOOR), v[2]);
    db += b.mag_db(at_hz);
    b.tune(&BiquadKind::HighShelf, v[6], EQ_SHELF_Q, v[5]);
    db += b.mag_db(at_hz);
    db
}

/// Three-band equaliser (R.47): shelf + peak + shelf.
pub struct Eq {
    m: Manifest,
}

impl Eq {
    pub fn new() -> Eq {
        let p = |n, lo, hi, d, st, u| ParamSpec::num(n, lo, hi, d, st, u, ParamKind::Smooth);
        Eq {
            m: audio_manifest(
                "eq",
                vec![
                    p("low_gain_db", -24.0, 24.0, 0.0, 0.1, ParamUnit::Db),
                    p("low_freq_hz", 20.0, 2000.0, 200.0, 10.0, ParamUnit::Hz),
                    p("mid_gain_db", -24.0, 24.0, 0.0, 0.1, ParamUnit::Db),
                    p("mid_freq_hz", 100.0, 10000.0, 1000.0, 10.0, ParamUnit::Hz),
                    p("mid_q", 0.3, 8.0, 1.0, 0.01, ParamUnit::None),
                    p("high_gain_db", -24.0, 24.0, 0.0, 0.1, ParamUnit::Db),
                    p("high_freq_hz", 1000.0, 20000.0, 4000.0, 10.0, ParamUnit::Hz),
                ],
                // the gains and mid_q were `skip_serializing_if` at their default, the freqs always written
                vec![row(true), row(false), row(true), row(false), row(true), row(true), row(false)],
                UiDecl { name: "EQ", category_key: "fxreg.cat.filter", keywords_key: "fxreg.kw.eq", ..UiDecl::default() },
                Decl { state: true, ..Decl::default() },
            ),
        }
    }
}

impl Default for Eq {
    fn default() -> Eq {
        Eq::new()
    }
}

impl Plugin for Eq {
    fn manifest(&self) -> &Manifest {
        &self.m
    }
    fn audio(&self) -> Option<&dyn AudioKernel> {
        Some(self)
    }
}

impl AudioKernel for Eq {
    fn build(&self, _opts: &HostOpts) -> Box<dyn AudioState> {
        Box::new(EqNode {
            params: std::array::from_fn(|i| SmoothedParam::with_ms(EqNode::DEFAULTS[i], 20.0)),
            bands: Default::default(),
            tuned: None,
        })
    }
}

#[derive(Clone)]
struct EqNode {
    /// The seven smoothed EQ parameters (low_g, low_f, mid_g, mid_f, mid_q, high_g, high_f).
    params: [SmoothedParam; 7],
    bands: [[Biquad; 3]; CH],
    /// The values the bands were last tuned for: a re-tune with the same bits is skipped
    /// (kernel-specialization), six `sin_cos`+`pow` per 128 frames while the knobs rest.
    tuned: Option<[u32; 7]>,
}

impl EqNode {
    const DEFAULTS: [f32; 7] = [0.0, 200.0, 0.0, 1000.0, 1.0, 0.0, 4000.0];
    const NAMES: [&'static str; 7] =
        ["low_gain_db", "low_freq_hz", "mid_gain_db", "mid_freq_hz", "mid_q", "high_gain_db", "high_freq_hz"];
}

impl AudioState for EqNode {
    fn fork(&self) -> Option<Box<dyn AudioState>> {
        Some(Box::new(self.clone()))
    }
    fn apply(&mut self, k: &[f64], _structural: bool) {
        for (p, v) in self.params.iter_mut().zip(k) {
            p.set_target(*v as f32);
        }
    }

    fn set_targets(&mut self, c: &dyn SlotCurves, s: f64) {
        for (i, p) in self.params.iter_mut().enumerate() {
            let v = c.value(Self::NAMES[i], p.target as f64, s) as f32;
            p.set_target(v);
        }
    }

    fn process(&mut self, buf: &mut [f32], _pos: i64, _key: Option<&[f32]>) {
        // at the CPU's level, the same bytes (audio-fx-cost, `kt_plugin_api::cpu`)
        kt_plugin_api::fast!({
            let spec = kt_plugin_api::cpu::specialized();
            for block in buf.chunks_mut(TUNE_STEP * CH) {
                let mut v = [0f32; 7];
                let n = block.len() / CH;
                for (dst, p) in v.iter_mut().zip(self.params.iter_mut()) {
                    *dst = p.advance(n);
                }
                // all gains at zero — plain pass-through: the EQ is transparent byte-for-byte
                if v[0] == 0.0 && v[2] == 0.0 && v[5] == 0.0 {
                    continue;
                }
                let key = v.map(f32::to_bits);
                if spec && self.tuned == Some(key) {
                    // the bands hold exactly the coefficients these values tune
                } else {
                    self.tuned = Some(key);
                    self.tune_bands(&v);
                }
                for fr in block.chunks_exact_mut(CH) {
                    for (ch, s) in fr.iter_mut().enumerate() {
                        let mut x = *s;
                        for b in &mut self.bands[ch] {
                            x = b.process(x);
                        }
                        *s = x;
                    }
                }
            }
        })
    }

    fn reset(&mut self) {
        for chb in &mut self.bands {
            for b in chb {
                b.reset();
            }
        }
        for p in &mut self.params {
            p.reset_to_target();
        }
    }
}

impl EqNode {
    fn tune_bands(&mut self, v: &[f32; 7]) {
        // the same numbers as the frequency response graph (R.48): the same constants; tuned once,
        // the other channels take the coefficients (per-sample-costs: the same inputs, the same bits)
        let [first, rest @ ..] = &mut self.bands;
        first[0].tune(&BiquadKind::LowShelf, v[1], EQ_SHELF_Q, v[0]);
        first[1].tune(&BiquadKind::Peak, v[3], v[4].max(EQ_MID_Q_FLOOR), v[2]);
        first[2].tune(&BiquadKind::HighShelf, v[6], EQ_SHELF_Q, v[5]);
        for chb in rest {
            for (b, t) in chb.iter_mut().zip(first.iter()) {
                b.tune_like(t);
            }
        }
    }
}

/// Soft saturation (R.47): softclip with level compensation.
pub struct Distortion {
    m: Manifest,
}

impl Distortion {
    pub fn new() -> Distortion {
        let p = |n, lo, hi, d, st, u| ParamSpec::num(n, lo, hi, d, st, u, ParamKind::Smooth);
        Distortion {
            m: audio_manifest(
                "distortion",
                vec![
                    p("drive_db", 0.0, 36.0, 12.0, 0.1, ParamUnit::Db),
                    p("tone", 0.0, 1.0, 0.5, 0.01, ParamUnit::Norm),
                    p("mix", 0.0, 1.0, 1.0, 0.01, ParamUnit::Norm),
                ],
                vec![row(false), row(false), row(true)],
                UiDecl { name: "Distortion", category_key: "fxreg.cat.distort", keywords_key: "fxreg.kw.distortion", ..UiDecl::default() },
                Decl { state: true, ..Decl::default() },
            ),
        }
    }
}

impl Default for Distortion {
    fn default() -> Distortion {
        Distortion::new()
    }
}

impl Plugin for Distortion {
    fn manifest(&self) -> &Manifest {
        &self.m
    }
    fn audio(&self) -> Option<&dyn AudioKernel> {
        Some(self)
    }
}

impl AudioKernel for Distortion {
    fn build(&self, _opts: &HostOpts) -> Box<dyn AudioState> {
        Box::new(DistNode {
            drive_db: SmoothedParam::with_ms(12.0, 20.0),
            tone: SmoothedParam::with_ms(0.5, 20.0),
            mix: SmoothedParam::with_ms(1.0, 20.0),
            lp: [0.0; CH],
            drive_lin: Memo::default(),
            tone_alpha: Memo::default(),
        })
    }
}

/// Soft saturation with level compensation and tone.
#[derive(Clone)]
struct DistNode {
    drive_db: SmoothedParam,
    tone: SmoothedParam,
    mix: SmoothedParam,
    lp: [f32; CH],
    /// The drive as a level with its level compensation `1/√g`, and the tone's one-pole coefficient
    /// (`Memo`: not three transcendental functions, a root and a division per sample while the knobs
    /// rest).
    drive_lin: Memo<(f32, f32)>,
    tone_alpha: Memo<f32>,
}

impl AudioState for DistNode {
    fn fork(&self) -> Option<Box<dyn AudioState>> {
        Some(Box::new(self.clone()))
    }
    fn apply(&mut self, k: &[f64], _structural: bool) {
        let (drive_db, tone, mix) = (k[0] as f32, k[1] as f32, k[2] as f32);
        self.drive_db.set_target(drive_db);
        self.tone.set_target(tone.clamp(0.0, 1.0));
        self.mix.set_target(mix.clamp(0.0, 1.0));
    }

    fn set_targets(&mut self, c: &dyn SlotCurves, s: f64) {
        self.drive_db.set_target(c.value("drive_db", self.drive_db.target as f64, s) as f32);
        self.tone.set_target(c.value("tone", self.tone.target as f64, s) as f32);
        self.mix.set_target(c.value("mix", self.mix.target as f64, s) as f32);
    }

    fn process(&mut self, buf: &mut [f32], _pos: i64, _key: Option<&[f32]>) {
        // at the CPU's level, the same bytes (audio-fx-cost, `kt_plugin_api::cpu`)
        kt_plugin_api::fast!({
            let drive = |d: f32| {
                let g = kt_plugin_api::math::exp10f(d / 20.0);
                (g, 1.0 / g.sqrt())
            };
            // tone: one-pole LP 500..12000 Hz (exp-map)
            let tone_alpha = |tone: f32| {
                let f = 500.0 * (12_000.0f32 / 500.0).fpowf(tone);
                1.0 - (-2.0 * std::f32::consts::PI * f / AUDIO_SAMPLE_RATE as f32).fexp()
            };
            // standing still: one set of values for the block (kernel-specialization)
            let rest = kt_plugin_api::cpu::specialized() && self.drive_db.still() && self.tone.still() && self.mix.still();
            if rest {
                let (g, comp) = self.drive_lin.get(self.drive_db.value(), drive);
                let alpha = self.tone_alpha.get(self.tone.value().clamp(0.0, 1.0), tone_alpha);
                let k = self.mix.value().clamp(0.0, 1.0);
                for fr in buf.chunks_exact_mut(CH) {
                    for (ch, s) in fr.iter_mut().enumerate() {
                        let dry = *s;
                        let mut y = softclip(dry * g) * comp;
                        self.lp[ch] += (y - self.lp[ch]) * alpha;
                        y = self.lp[ch];
                        *s = dry * (1.0 - k) + y * k;
                    }
                }
                return;
            }
            for fr in buf.chunks_exact_mut(CH) {
                let (g, comp) = self.drive_lin.get(self.drive_db.tick(), drive);
                let tone = self.tone.tick().clamp(0.0, 1.0);
                let alpha = self.tone_alpha.get(tone, tone_alpha);
                let k = self.mix.tick().clamp(0.0, 1.0);
                for (ch, s) in fr.iter_mut().enumerate() {
                    let dry = *s;
                    let mut y = softclip(dry * g) * comp;
                    self.lp[ch] += (y - self.lp[ch]) * alpha;
                    y = self.lp[ch];
                    *s = dry * (1.0 - k) + y * k;
                }
            }
        })
    }

    fn reset(&mut self) {
        self.lp = [0.0; CH];
        self.drive_db.reset_to_target();
        self.tone.reset_to_target();
        self.mix.reset_to_target();
    }
}

/// Lo-fi degradation (R.47): bit depth + sample hold.
pub struct Bitcrusher {
    m: Manifest,
}

impl Bitcrusher {
    pub fn new() -> Bitcrusher {
        let p = |n, lo, hi, d, st, u| ParamSpec::num(n, lo, hi, d, st, u, ParamKind::Smooth);
        Bitcrusher {
            m: audio_manifest(
                "bitcrusher",
                vec![
                    p("bits", 1.0, 16.0, 8.0, 0.1, ParamUnit::None),
                    p("rate_hz", 500.0, 48000.0, 12000.0, 100.0, ParamUnit::Hz),
                    p("mix", 0.0, 1.0, 1.0, 0.01, ParamUnit::Norm),
                ],
                vec![row(false), row(false), row(true)],
                UiDecl { name: "Bitcrusher", category_key: "fxreg.cat.distort", keywords_key: "fxreg.kw.bitcrusher", ..UiDecl::default() },
                Decl { state: true, ..Decl::default() },
            ),
        }
    }
}

impl Default for Bitcrusher {
    fn default() -> Bitcrusher {
        Bitcrusher::new()
    }
}

impl Plugin for Bitcrusher {
    fn manifest(&self) -> &Manifest {
        &self.m
    }
    fn audio(&self) -> Option<&dyn AudioKernel> {
        Some(self)
    }
}

impl AudioKernel for Bitcrusher {
    fn build(&self, _opts: &HostOpts) -> Box<dyn AudioState> {
        Box::new(CrushNode {
            bits: SmoothedParam::with_ms(8.0, 20.0),
            rate_hz: SmoothedParam::with_ms(12_000.0, 20.0),
            mix: SmoothedParam::with_ms(1.0, 20.0),
            held: [0.0; CH],
            held_cell: i64::MIN,
            steps: Memo::default(),
        })
    }
}

/// Lo-fi: bit-depth quantization + sample hold on the POSITION GRID
/// (floor(pos·rate/sr) — determinism: two renders of one clip give the same
/// artifacts, precedent — the seed of video noise).
#[derive(Clone)]
struct CrushNode {
    bits: SmoothedParam,
    rate_hz: SmoothedParam,
    mix: SmoothedParam,
    held: [f32; CH],
    held_cell: i64,
    /// The quantiser's steps of the bit depth (`Memo`: not a `pow` per sample).
    steps: Memo<f32>,
}

impl AudioState for CrushNode {
    fn fork(&self) -> Option<Box<dyn AudioState>> {
        Some(Box::new(self.clone()))
    }
    fn apply(&mut self, k: &[f64], _structural: bool) {
        let (bits, rate_hz, mix) = (k[0] as f32, k[1] as f32, k[2] as f32);
        self.bits.set_target(bits.clamp(1.0, 16.0));
        self.rate_hz.set_target(rate_hz.clamp(500.0, 48_000.0));
        self.mix.set_target(mix.clamp(0.0, 1.0));
    }

    fn set_targets(&mut self, c: &dyn SlotCurves, s: f64) {
        self.bits.set_target(c.value("bits", self.bits.target as f64, s) as f32);
        self.rate_hz.set_target(c.value("rate_hz", self.rate_hz.target as f64, s) as f32);
        self.mix.set_target(c.value("mix", self.mix.target as f64, s) as f32);
    }

    fn process(&mut self, buf: &mut [f32], pos: i64, _key: Option<&[f32]>) {
        // at the CPU's level, the same bytes (audio-fx-cost, `kt_plugin_api::cpu`)
        kt_plugin_api::fast!({
            // standing still: the values ticked once for the block (kernel-specialization)
            let rest = kt_plugin_api::cpu::specialized() && self.bits.still() && self.rate_hz.still() && self.mix.still();
            for (i, fr) in buf.chunks_exact_mut(CH).enumerate() {
                let (bits, rate, k) = if rest {
                    (self.bits.value(), self.rate_hz.value(), self.mix.value())
                } else {
                    (self.bits.tick(), self.rate_hz.tick(), self.mix.tick())
                };
                let bits = bits.clamp(1.0, 16.0);
                let rate = rate.clamp(500.0, 48_000.0) as f64;
                let k = k.clamp(0.0, 1.0);
                let q = self.steps.get(bits, |b| (2f32).fpowf(b - 1.0));
                let p = pos + i as i64;
                // the hold grid is tied to the clip’s POSITION, not to a counter
                let cell = ((p as f64) * rate / AUDIO_SAMPLE_RATE as f64).floor() as i64;
                if cell != self.held_cell {
                    self.held_cell = cell;
                    for (ch, s) in fr.iter().enumerate() {
                        self.held[ch] = (s * q).round() / q;
                    }
                }
                for (ch, s) in fr.iter_mut().enumerate() {
                    *s = *s * (1.0 - k) + self.held[ch] * k;
                }
            }
        })
    }

    fn reset(&mut self) {
        self.held = [0.0; CH];
        self.held_cell = i64::MIN;
        self.bits.reset_to_target();
        self.rate_hz.reset_to_target();
        self.mix.reset_to_target();
    }
}

// ---------------------------------------------------------------------------
// filter (R.47): a choice row `mode` and two numbers
// ---------------------------------------------------------------------------

/// The filter modes in the file's spelling (the variant's `FilterMode`, snake_case).
pub const FILTER_MODES: &[&str] = &["lowpass", "highpass", "bandpass"];

/// The ringing of a resonant cut: t60 = 6.9·Q/(π·f0) — the same formula as the node's `tail`.
fn filter_tail(p: &ParamValues, _c: &dyn SlotCurves) -> i64 {
    let (cutoff_hz, resonance) = (p.get(1) as f32, p.get(2) as f32);
    let secs = 6.9 * resonance.clamp(0.5, 10.0) / (std::f32::consts::PI * cutoff_hz.clamp(20.0, 20_000.0));
    (secs * 48_000.0) as i64
}

/// Resonant cut (R.47): low-pass / high-pass / band.
pub struct Filter {
    m: Manifest,
}

impl Filter {
    pub fn new() -> Filter {
        let p = |n, lo, hi, d, st, u| ParamSpec::num(n, lo, hi, d, st, u, ParamKind::Smooth);
        Filter {
            m: audio_manifest(
                "filter",
                vec![
                    // the variant's first field, always written as its key
                    ParamSpec::choice_row("mode", FILTER_MODES, 0),
                    p("cutoff_hz", 20.0, 20000.0, 800.0, 10.0, ParamUnit::Hz),
                    p("resonance", 0.5, 10.0, 0.707, 0.01, ParamUnit::None),
                ],
                vec![RowDecl { store: Store::Choice(FILTER_MODES), omit_default: false }, row(false), row(false)],
                UiDecl { name: "Filter", category_key: "fxreg.cat.filter", keywords_key: "fxreg.kw.filter", ..UiDecl::default() },
                Decl { state: true, tail: Some(filter_tail), outputs: FILTER_OUTPUTS, ..Decl::default() },
            ),
        }
    }
}

impl Default for Filter {
    fn default() -> Filter {
        Filter::new()
    }
}

impl Plugin for Filter {
    fn manifest(&self) -> &Manifest {
        &self.m
    }
    fn audio(&self) -> Option<&dyn AudioKernel> {
        Some(self)
    }
}

/// The filter's extra output (fx-graph-outputs D4): what it takes away — the input less what it passes (the line
/// output), so a Sum of the two is the input exactly.
pub const FILTER_OUTPUTS: &[kt_plugin_api::OutputDecl] =
    &[kt_plugin_api::OutputDecl { name_key: "fxout.reject", kind: kt_plugin_api::OutputKind::Sound }];

impl AudioKernel for Filter {
    fn build(&self, _opts: &HostOpts) -> Box<dyn AudioState> {
        Box::new(FilterNode {
            mode: 0,
            cutoff: SmoothedParam::with_ms(800.0, 20.0),
            q: SmoothedParam::with_ms(0.707, 20.0),
            bq: Default::default(),
            tuned: None,
        })
    }
}

/// Resonant cut LP/HP/BP: RBJ biquad per channel.
#[derive(Clone)]
struct FilterNode {
    /// The index into `FILTER_MODES`.
    mode: usize,
    cutoff: SmoothedParam,
    q: SmoothedParam,
    bq: [Biquad; CH],
    /// What the biquads were last tuned for (`Biquad::tune_key`): a re-tune with the same bits is
    /// skipped (kernel-specialization).
    tuned: Option<[u32; 4]>,
}

impl FilterNode {
    fn kind(&self) -> BiquadKind {
        match self.mode {
            1 => BiquadKind::Highpass,
            2 => BiquadKind::Bandpass,
            _ => BiquadKind::Lowpass,
        }
    }
}

impl AudioState for FilterNode {
    fn fork(&self) -> Option<Box<dyn AudioState>> {
        Some(Box::new(self.clone()))
    }
    fn apply(&mut self, k: &[f64], _structural: bool) {
        let (mode, cutoff_hz, resonance) = (k[0] as usize, k[1] as f32, k[2] as f32);
        // changing the kind does NOT re-create the state (2 f32 per channel): the transient
        // from changing the shape is allowed and shorter than any re-creation click
        self.mode = mode;
        self.cutoff.set_target(cutoff_hz.clamp(20.0, 20_000.0));
        self.q.set_target(resonance.clamp(0.5, 10.0));
    }

    fn set_targets(&mut self, c: &dyn SlotCurves, s: f64) {
        let f = c.value("cutoff_hz", self.cutoff.target as f64, s) as f32;
        let q = c.value("resonance", self.q.target as f64, s) as f32;
        self.cutoff.set_target(f.clamp(20.0, 20_000.0));
        self.q.set_target(q.clamp(0.5, 10.0));
    }

    fn process(&mut self, buf: &mut [f32], _pos: i64, _key: Option<&[f32]>) {
        // at the CPU's level, the same bytes (audio-fx-cost, `kt_plugin_api::cpu`)
        kt_plugin_api::fast!({
            let kind = self.kind();
            let spec = kt_plugin_api::cpu::specialized();
            for block in buf.chunks_mut(TUNE_STEP * CH) {
                let n = block.len() / CH;
                let f = self.cutoff.advance(n);
                let q = self.q.advance(n);
                let key = Biquad::tune_key(&kind, f, q, 0.0);
                if !(spec && self.tuned == Some(key)) {
                    self.tuned = Some(key);
                    let [first, rest @ ..] = &mut self.bq;
                    first.tune(&kind, f, q, 0.0);
                    for b in rest {
                        b.tune_like(first);
                    }
                }
                for fr in block.chunks_exact_mut(CH) {
                    for (ch, s) in fr.iter_mut().enumerate() {
                        *s = self.bq[ch].process(*s);
                    }
                }
            }
        })
    }

    fn process_split(&mut self, buf: &mut [f32], pos: i64, key: Option<&[f32]>, outs: &mut [Option<&mut [f32]>]) {
        if let Some(Some(o)) = outs.first_mut() {
            o.copy_from_slice(buf);
        }
        self.process(buf, pos, key);
        if let Some(Some(o)) = outs.first_mut() {
            for (r, p) in o.iter_mut().zip(buf.iter()) {
                *r -= *p;
            }
        }
    }

    fn tail(&self) -> Tick {
        // resonance ringing: t60 = 6.9·Q/(π·f0)
        let f0 = self.cutoff.value().max(20.0);
        let q = self.q.value().max(0.5);
        let secs = 6.9 * q / (std::f32::consts::PI * f0);
        Tick::from_audio_frames((secs * AUDIO_SAMPLE_RATE as f32) as i64)
    }

    fn reset(&mut self) {
        for b in &mut self.bq {
            b.reset();
        }
        self.cutoff.reset_to_target();
        self.q.reset_to_target();
    }
}


/// The crossover's extra outputs (fx-graph-outputs): the bands above the low one, which is the line output.
pub const BAND_OUTPUTS: &[kt_plugin_api::OutputDecl] = &[
    kt_plugin_api::OutputDecl { name_key: "fxout.mid", kind: kt_plugin_api::OutputKind::Sound },
    kt_plugin_api::OutputDecl { name_key: "fxout.high", kind: kt_plugin_api::OutputKind::Sound },
    kt_plugin_api::OutputDecl { name_key: "fxout.top", kind: kt_plugin_api::OutputKind::Sound },
];

/// The crossover's phase (fx-graph-outputs D10): Linkwitz–Riley (no delay, the bands sum flat in magnitude) or
/// linear phase (FIR bands that sum to the input exactly, `LIN_LATENCY` frames late).
pub const PHASES: &[&str] = &["minimum", "linear"];

/// The linear-phase crossover's lowpass length (odd, so its delay is a whole frame), its block and its FFT: a block
/// of `LIN_BLOCK` frames is convolved at once, so the delay is the filter's half length plus one block — under the
/// host's pre-roll (`MIN_PREROLL_FRAMES`, 100 ms).
const LIN_TAPS: usize = 4095;
const LIN_BLOCK: usize = 2048;
const LIN_FFT: usize = 8192;
pub const LIN_LATENCY: i64 = ((LIN_TAPS - 1) / 2 + LIN_BLOCK) as i64;
const _: () = assert!(LIN_TAPS + LIN_BLOCK - 1 <= LIN_FFT);
const _: () = assert!(LIN_LATENCY < kt_plugin_api::MIN_PREROLL_FRAMES);

fn band_lookahead(p: &ParamValues, _c: &dyn SlotCurves) -> i64 {
    if p.get(4).round() as usize == 1 { LIN_LATENCY } else { 0 }
}

/// The extra outputs a crossover of `bands` bands gives: one fewer than its bands (the low one is the line output).
fn bands_used(p: &ParamValues) -> usize {
    (p.get(0).round() as usize).clamp(2, 4) - 1
}

/// The crossover frequencies a Band split plays (fx-graph-outputs 4.1): the rows' ranges overlap and each field
/// writes alone, so the stored values may stand within 5 % of each other or out of order; each crossover is held at
/// least 5 % above the one below it. One function for the kernel (`set_freqs`) and the band view that draws them.
pub fn band_freqs([f1, f2, f3]: [f32; 3]) -> [f32; 3] {
    let f2 = f2.max(f1 * BAND_GAP);
    let f3 = f3.max(f2 * BAND_GAP);
    [f1, f2, f3]
}

/// The least ratio between two neighbouring crossovers.
pub const BAND_GAP: f32 = 1.05;

/// The crossover (fx-graph-outputs, the owner's band-split example, `kkt-26.11.29` line 20): two to four bands
/// split at movable frequencies. The low band is the line output, the others the extra outputs. Minimum phase:
/// Linkwitz–Riley 4th-order filters, merged by Sum they give back the input in magnitude (each lower band passes
/// the higher crossovers' all-pass, so every band carries the same phase). Linear phase (D10): windowed-sinc
/// lowpasses `h1 < h2 < h3`, the bands `h1`, `h2 − h1`, `h3 − h2`, `δ − h3` — they sum to the input delayed by
/// `LIN_LATENCY`, exactly up to rounding, and no band shifts the phase of another.
pub struct BandSplit {
    m: Manifest,
}

impl BandSplit {
    pub fn new() -> BandSplit {
        let f = |n, lo, hi, d| ParamSpec::num(n, lo, hi, d, 1.0, ParamUnit::Hz, ParamKind::Smooth);
        BandSplit {
            m: audio_manifest(
                "band_split",
                vec![
                    ParamSpec::num("bands", 2.0, 4.0, 3.0, 1.0, ParamUnit::None, ParamKind::Structural),
                    f("low_hz", 40.0, 2_000.0, 200.0),
                    f("mid_hz", 200.0, 8_000.0, 2_000.0),
                    f("high_hz", 1_000.0, 16_000.0, 8_000.0),
                    ParamSpec::choice_row("phase", PHASES, 0),
                ],
                vec![row(false), row(false), row(false), row(false), RowDecl { store: Store::Choice(PHASES), omit_default: true }],
                UiDecl {
                    name: "Band split",
                    category_key: "fxreg.cat.filter",
                    keywords_key: "fxreg.kw.filter",
                    ..UiDecl::default()
                },
                Decl {
                    state: true,
                    lookahead: Some(band_lookahead),
                    outputs: BAND_OUTPUTS,
                    outputs_used: Some(bands_used),
                    joins_back: true,
                    ..Decl::default()
                },
            ),
        }
    }
}

impl Default for BandSplit {
    fn default() -> BandSplit {
        BandSplit::new()
    }
}

impl Plugin for BandSplit {
    fn manifest(&self) -> &Manifest {
        &self.m
    }
    fn audio(&self) -> Option<&dyn AudioKernel> {
        Some(self)
    }
}

impl AudioKernel for BandSplit {
    fn build(&self, _opts: &HostOpts) -> Box<dyn AudioState> {
        let freqs = [200.0, 2_000.0, 8_000.0];
        Box::new(BandSplitNode { bands: 3, base: freqs, freqs, tuned: None, ch: Default::default(), lin: None })
    }
}

/// A Linkwitz–Riley 4th-order low- and high-pass at one frequency: two Butterworth sections each.
#[derive(Clone, Copy, Default)]
struct Lr4 {
    lp: [Biquad; 2],
    hp: [Biquad; 2],
}

impl Lr4 {
    fn tune(&mut self, f: f32) {
        let q = std::f32::consts::FRAC_1_SQRT_2;
        for b in &mut self.lp {
            b.tune(&BiquadKind::Lowpass, f, q, 0.0);
        }
        for b in &mut self.hp {
            b.tune(&BiquadKind::Highpass, f, q, 0.0);
        }
    }

    /// (low, high) of `x`.
    #[inline]
    fn split(&mut self, x: f32) -> (f32, f32) {
        let lo = self.lp[0].process(x);
        let lo = self.lp[1].process(lo);
        let hi = self.hp[0].process(x);
        let hi = self.hp[1].process(hi);
        (lo, hi)
    }

    /// The crossover's all-pass at its frequency: the sum of its two halves (what a band below it must
    /// pass so its phase is that of the bands above, which went through this split).
    #[inline]
    fn allpass(&mut self, x: f32) -> f32 {
        let (lo, hi) = self.split(x);
        lo + hi
    }
}

/// One channel of the crossover: the split at each frequency and the compensating all-passes.
#[derive(Clone, Copy, Default)]
struct BandChannel {
    split: [Lr4; 3],
    /// The low band through the 2nd and 3rd crossovers' all-pass; the 2nd band through the 3rd's.
    ap_low: [Lr4; 2],
    ap_mid: Lr4,
}

#[derive(Clone)]
struct BandSplitNode {
    bands: usize,
    /// The rows' values: what a curve-less frequency stays at.
    base: [f32; 3],
    freqs: [f32; 3],
    tuned: Option<[u32; 3]>,
    ch: [BandChannel; CH],
    /// The linear-phase convolver, when that phase is chosen (D10).
    lin: Option<Box<LinSplit>>,
}

impl BandSplitNode {
    /// The frequencies in order (each at least a little above the one below), the filters tuned for them.
    fn set_freqs(&mut self, f: [f32; 3]) {
        self.freqs = band_freqs(f);
        self.retune();
    }

    fn retune(&mut self) {
        let key = self.freqs.map(f32::to_bits);
        if self.tuned == Some(key) {
            return;
        }
        self.tuned = Some(key);
        if let Some(l) = self.lin.as_mut() {
            l.design(self.bands, self.freqs);
            return;
        }
        let [f1, f2, f3] = self.freqs;
        for c in &mut self.ch {
            c.split[0].tune(f1);
            c.split[1].tune(f2);
            c.split[2].tune(f3);
            c.ap_low[0].tune(f2);
            c.ap_low[1].tune(f3);
            c.ap_mid.tune(f3);
        }
    }

    /// The bands of one sample of channel `c`: [low, b2, b3, b4] (the bands past `bands` are silent).
    #[inline]
    fn bands_of(&mut self, c: usize, x: f32) -> [f32; 4] {
        let n = self.bands;
        let ch = &mut self.ch[c];
        let (mut low, rest) = ch.split[0].split(x);
        if n == 2 {
            return [low, rest, 0.0, 0.0];
        }
        let (mut b2, rest) = ch.split[1].split(rest);
        low = ch.ap_low[0].allpass(low);
        if n == 3 {
            return [low, b2, rest, 0.0];
        }
        let (b3, b4) = ch.split[2].split(rest);
        low = ch.ap_low[1].allpass(low);
        b2 = ch.ap_mid.allpass(b2);
        [low, b2, b3, b4]
    }
}

impl AudioState for BandSplitNode {
    fn apply(&mut self, k: &[f64], _structural: bool) {
        let bands = (k[0].round() as usize).clamp(2, 4);
        let linear = k.get(4).is_some_and(|p| p.round() as usize == 1);
        if linear != self.lin.is_some() || bands != self.bands {
            // the phase or the band count is structural: the convolver is built (or dropped) here, and designed again
            self.lin = linear.then(|| Box::new(LinSplit::new()));
            self.tuned = None;
        }
        self.bands = bands;
        // the frequencies stand in order: each at least a little above the one below
        self.base = [k[1] as f32, k[2] as f32, k[3] as f32];
        self.set_freqs(self.base);
    }

    fn set_targets(&mut self, c: &dyn SlotCurves, s: f64) {
        // a frequency's curve moves the split once a chunk; the filters re-tune only when a bit moved
        let at = |name, base: f32| c.value(name, base as f64, s) as f32;
        let [b1, b2, b3] = self.base;
        self.set_freqs([at("low_hz", b1), at("mid_hz", b2), at("high_hz", b3)]);
    }

    fn process(&mut self, buf: &mut [f32], _pos: i64, _key: Option<&[f32]>) {
        if let Some(l) = self.lin.as_mut() {
            l.run(buf, &mut []);
            return;
        }
        kt_plugin_api::fast!({
            for (i, v) in buf.iter_mut().enumerate() {
                *v = self.bands_of(i % CH, *v)[0];
            }
        });
    }

    fn process_split(&mut self, buf: &mut [f32], _pos: i64, _key: Option<&[f32]>, outs: &mut [Option<&mut [f32]>]) {
        if let Some(l) = self.lin.as_mut() {
            l.run(buf, outs);
            return;
        }
        for i in 0..buf.len() {
            let b = self.bands_of(i % CH, buf[i]);
            buf[i] = b[0];
            for (k, o) in outs.iter_mut().enumerate().take(3) {
                if let Some(o) = o {
                    o[i] = b[k + 1];
                }
            }
        }
    }

    fn lookahead(&self) -> i64 {
        if self.lin.is_some() { LIN_LATENCY } else { 0 }
    }

    fn reset(&mut self) {
        let tuned = self.tuned.take();
        for c in &mut self.ch {
            *c = BandChannel::default();
        }
        if let Some(l) = self.lin.as_mut() {
            l.clear();
        }
        // the coefficients again, the state zeroed
        let _ = tuned;
        self.retune();
    }

    fn fork(&self) -> Option<Box<dyn AudioState>> {
        Some(Box::new(self.clone()))
    }
}

/// The linear-phase crossover (fx-graph-outputs D10): each band is an FIR of `LIN_TAPS` taps, convolved block by
/// block by FFT (overlap-add). The input of a block is gathered while the previous block's bands are handed out, so
/// a frame leaves `LIN_LATENCY` frames after it came in. All buffers are made at build; a chunk allocates nothing.
struct LinSplit {
    fwd: Arc<dyn realfft::RealToComplex<f32>>,
    inv: Arc<dyn realfft::ComplexToReal<f32>>,
    /// The bands' spectra (`bands` of them, the unused ones silent).
    kernels: [Vec<realfft::num_complex::Complex<f32>>; 4],
    bands: usize,
    /// Per channel: the block being gathered, the bands of the block before (handed out now) and their tails.
    gather: [Vec<f32>; CH],
    ready: [[Vec<f32>; 4]; CH],
    tail: [[Vec<f32>; 4]; CH],
    /// The frame within the block.
    at: usize,
    time: Vec<f32>,
    spec: Vec<realfft::num_complex::Complex<f32>>,
    prod: Vec<realfft::num_complex::Complex<f32>>,
    scratch_f: Vec<realfft::num_complex::Complex<f32>>,
    scratch_i: Vec<realfft::num_complex::Complex<f32>>,
}

impl Clone for LinSplit {
    fn clone(&self) -> LinSplit {
        LinSplit {
            fwd: self.fwd.clone(),
            inv: self.inv.clone(),
            kernels: self.kernels.clone(),
            bands: self.bands,
            gather: self.gather.clone(),
            ready: self.ready.clone(),
            tail: self.tail.clone(),
            at: self.at,
            time: self.time.clone(),
            spec: self.spec.clone(),
            prod: self.prod.clone(),
            scratch_f: self.scratch_f.clone(),
            scratch_i: self.scratch_i.clone(),
        }
    }
}

impl LinSplit {
    fn new() -> LinSplit {
        let mut planner = realfft::RealFftPlanner::<f32>::new();
        let fwd = planner.plan_fft_forward(LIN_FFT);
        let inv = planner.plan_fft_inverse(LIN_FFT);
        let bins = LIN_FFT / 2 + 1;
        let zero = realfft::num_complex::Complex::new(0.0, 0.0);
        LinSplit {
            scratch_f: fwd.make_scratch_vec(),
            scratch_i: inv.make_scratch_vec(),
            fwd,
            inv,
            kernels: std::array::from_fn(|_| vec![zero; bins]),
            bands: 0,
            gather: std::array::from_fn(|_| vec![0.0; LIN_BLOCK]),
            ready: std::array::from_fn(|_| std::array::from_fn(|_| vec![0.0; LIN_BLOCK])),
            tail: std::array::from_fn(|_| std::array::from_fn(|_| vec![0.0; LIN_TAPS - 1])),
            at: 0,
            time: vec![0.0; LIN_FFT],
            spec: vec![zero; bins],
            prod: vec![zero; bins],
        }
    }

    /// The bands' kernels for `bands` bands at `freqs` (the lowest `bands − 1` of them).
    fn design(&mut self, bands: usize, freqs: [f32; 3]) {
        self.bands = bands;
        let lows: Vec<Vec<f64>> = freqs[..bands - 1].iter().map(|f| lowpass(*f as f64)).collect();
        let mid = (LIN_TAPS - 1) / 2;
        for b in 0..4 {
            let mut taps = vec![0.0f64; LIN_TAPS];
            if b < bands {
                for (n, t) in taps.iter_mut().enumerate() {
                    let below = if b == 0 { 0.0 } else { lows[b - 1][n] };
                    let at = if b + 1 == bands { if n == mid { 1.0 } else { 0.0 } } else { lows[b][n] };
                    *t = at - below;
                }
            }
            self.time.fill(0.0);
            for (d, t) in self.time.iter_mut().zip(&taps) {
                // the inverse FFT is not scaled: the kernel carries 1/N
                *d = (*t / LIN_FFT as f64) as f32;
            }
            let _ = self.fwd.process_with_scratch(&mut self.time, &mut self.kernels[b], &mut self.scratch_f);
        }
    }

    fn clear(&mut self) {
        for c in 0..CH {
            self.gather[c].fill(0.0);
            for b in 0..4 {
                self.ready[c][b].fill(0.0);
                self.tail[c][b].fill(0.0);
            }
        }
        self.at = 0;
    }

    /// One chunk in place: the low band into `buf`, band k into `outs[k − 1]` where asked.
    fn run(&mut self, buf: &mut [f32], outs: &mut [Option<&mut [f32]>]) {
        let frames = buf.len() / CH;
        for f in 0..frames {
            for c in 0..CH {
                let i = f * CH + c;
                self.gather[c][self.at] = buf[i];
                buf[i] = self.ready[c][0][self.at];
                for (k, o) in outs.iter_mut().enumerate().take(3) {
                    if let Some(o) = o {
                        o[i] = self.ready[c][k + 1][self.at];
                    }
                }
            }
            self.at += 1;
            if self.at == LIN_BLOCK {
                self.at = 0;
                for c in 0..CH {
                    self.block(c);
                }
            }
        }
    }

    /// Convolve the gathered block of channel `c` with every band: its first `LIN_BLOCK` frames plus the tail
    /// carried from the block before are what is handed out next; the rest is the new tail.
    fn block(&mut self, c: usize) {
        self.time[..LIN_BLOCK].copy_from_slice(&self.gather[c]);
        self.time[LIN_BLOCK..].fill(0.0);
        let _ = self.fwd.process_with_scratch(&mut self.time, &mut self.spec, &mut self.scratch_f);
        for b in 0..4 {
            if b >= self.bands {
                self.ready[c][b].fill(0.0);
                continue;
            }
            for ((p, s), k) in self.prod.iter_mut().zip(&self.spec).zip(&self.kernels[b]) {
                *p = s * k;
            }
            // a real signal's spectrum has no imaginary part at DC and Nyquist; rounding left one
            let last = self.prod.len() - 1;
            self.prod[0].im = 0.0;
            self.prod[last].im = 0.0;
            let _ = self.inv.process_with_scratch(&mut self.prod, &mut self.time, &mut self.scratch_i);
            let (ready, tail) = (&mut self.ready[c][b], &mut self.tail[c][b]);
            for n in 0..LIN_BLOCK {
                ready[n] = self.time[n] + if n < tail.len() { tail[n] } else { 0.0 };
            }
            // the new tail: what spills past this block, plus the old tail's part past it
            let spill = LIN_TAPS - 1;
            for n in 0..spill {
                let old = if n + LIN_BLOCK < spill { tail[n + LIN_BLOCK] } else { 0.0 };
                tail[n] = self.time[LIN_BLOCK + n] + old;
            }
        }
    }
}

/// A linear-phase lowpass at `fc` Hz: a Kaiser-windowed sinc of `LIN_TAPS` taps, its DC gain exactly 1.
fn lowpass(fc: f64) -> Vec<f64> {
    let mid = ((LIN_TAPS - 1) / 2) as f64;
    let w = 2.0 * fc / AUDIO_SAMPLE_RATE as f64;
    let beta = 6.5;
    let i0b = bessel_i0(beta);
    let mut h: Vec<f64> = (0..LIN_TAPS)
        .map(|n| {
            let x = n as f64 - mid;
            let sinc = if x == 0.0 { w } else { (std::f64::consts::PI * w * x).sin() / (std::f64::consts::PI * x) };
            let r = x / mid;
            sinc * bessel_i0(beta * (1.0 - r * r).max(0.0).sqrt()) / i0b
        })
        .collect();
    let dc: f64 = h.iter().sum();
    for v in &mut h {
        *v /= dc;
    }
    h
}

/// The modified Bessel function of order 0 (its series; the Kaiser window's).
fn bessel_i0(x: f64) -> f64 {
    let (mut sum, mut term, mut k) = (1.0, 1.0, 1.0);
    while term > 1e-12 * sum {
        term *= (x / (2.0 * k)) * (x / (2.0 * k));
        sum += term;
        k += 1.0;
    }
    sum
}
