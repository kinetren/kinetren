//! The codec family (datamosh-codec-path): `datamosh` — a SIMULATION of a broken inter-frame
//! stream. The effect runs its own block codec (motion estimation, a closed prediction loop over a
//! reference buffer, a quantised DCT residual, a GOP) and breaks the stream the decoder receives by
//! its rows: dropped I-frames, a repeated P-frame (bloom), a frozen reference, edited or
//! transplanted vectors, lost residual and lost macroblocks (F-FX-011).
//!
//! It is a `VideoClass::Stream` source stage: the host runs it in the plan's common code and hands
//! both executors the decoded picture (design D2, D4). The encoder's math is compute shaders
//! (compute-kernels); with no compute device the stage passes the source frame through and the
//! effect's panel says why.

pub mod codec;
pub mod mosh;
pub mod sound;
pub mod walk;

use std::sync::Arc;

use kt_plugin_api::stream::{Side, StreamInput, StreamKernel, StreamLayout, StreamMemo, StreamOut};
use kt_plugin_api::{
    Decl, Manifest, Media, OutputDecl, OutputKind, ParamKind, ParamSpec, ParamUnit, Plugin, RowDecl, SourceDecl, SourceKind,
    Store, UiDecl, UiVariant, VideoClass,
};

/// The plugins of this family, in the assembler's order.
pub fn plugins() -> Vec<Arc<dyn Plugin>> {
    vec![Arc::new(Datamosh::new()), Arc::new(DatamoshSound::new())]
}

/// Row indices (passport order).
pub mod rows {
    pub const GOP: usize = 0;
    pub const QP: usize = 1;
    pub const LINES_ROW: usize = 2;
    pub const BLOCK: usize = 3;
    pub const SEARCH: usize = 4;
    pub const BEFORE: usize = 5;
    pub const MOSH: usize = 6;
    pub const RESET: usize = 7;
    pub const BLOOM: usize = 8;
    pub const FREEZE: usize = 9;
    pub const MV_SCALE: usize = 10;
    pub const MV_ROTATE: usize = 11;
    pub const MV_SWAP: usize = 12;
    // 13 was `vectors_from`: where the vectors come from is the slot's SOURCE (second-source-input)
    pub const RESIDUAL: usize = 13;
    pub const LOSS: usize = 14;
    pub const SEED: usize = 15;
    /// The stream's sound (sim-audio-pairs): the audio bitrate and the codec's prediction.
    pub const AUDIO_KBPS: usize = 16;
    pub const AUDIO_PREDICT: usize = 17;
    /// The picture carried at the layer's size (mosh-sharp, F-FX-015).
    pub const SHARP: usize = 18;
}

/// The datamosh: an own codec broken by its rows.
pub struct Datamosh {
    m: Manifest,
}

impl Default for Datamosh {
    fn default() -> Datamosh {
        Datamosh::new()
    }
}

/// A codec quantity that may change from frame to frame — it takes curves (the owner, 2026-11-01:
/// "this effect has no curves"). The kernel reads it per position (`StreamLayout::rows_at`).
fn live(name: &'static str, min: f64, max: f64, def: f64, step: f64, unit: ParamUnit) -> ParamSpec {
    ParamSpec::num(name, min, max, def, step, unit, ParamKind::Smooth)
}

/// A row that shapes the stream's STRUCTURE (its size, its block grid, where it starts): no curve.
fn structural(name: &'static str, min: f64, max: f64, def: f64, step: f64, unit: ParamUnit) -> ParamSpec {
    ParamSpec::num(name, min, max, def, step, unit, ParamKind::Structural)
}

impl Datamosh {
    /// The passport — ONE for the picture's stream and its sound.
    pub fn passport() -> Vec<ParamSpec> {
        vec![
            // 0 — keyframes only at the stream start, the cut and the resets
            structural("gop", 0.0, 600.0, 24.0, 1.0, ParamUnit::Count),
            live("qp", 0.0, 51.0, 24.0, 1.0, ParamUnit::Count),
            ParamSpec::choice_row("lines", mosh::LINES, 2),
            ParamSpec::choice_row("block", mosh::BLOCKS, 0),
            structural("search", 1.0, 64.0, 16.0, 1.0, ParamUnit::Px),
            structural("before", 0.0, 300.0, 0.0, 1.0, ParamUnit::Count),
            // the gates: on at 1, off at 0; drawn by curves (a Hold key on the beat)
            live("mosh", 0.0, 1.0, 0.0, 1.0, ParamUnit::None),
            live("reset", 0.0, 1.0, 0.0, 1.0, ParamUnit::None),
            live("bloom", 0.0, 1.0, 0.0, 1.0, ParamUnit::None),
            live("freeze", 0.0, 1.0, 0.0, 1.0, ParamUnit::None),
            live("mv_scale", -16.0, 16.0, 1.0, 0.05, ParamUnit::Ratio),
            live("mv_rotate", -180.0, 180.0, 0.0, 1.0, ParamUnit::Deg),
            ParamSpec::flag_row("mv_swap", false),
            live("residual", 0.0, 1.0, 1.0, 0.01, ParamUnit::Percent),
            live("loss", 0.0, 1.0, 0.0, 0.01, ParamUnit::Percent),
            structural("seed", 0.0, 9999.0, 0.0, 1.0, ParamUnit::Count),
            // the stream's sound (sim-audio-pairs): read by the audio half only
            ParamSpec::choice_row("audio_kbps", sound::KBPS, 3),
            ParamSpec::flag_row("audio_predict", true),
            // 18 — the codec decides at `lines`, a carrier executes its decisions at the layer's size
            ParamSpec::flag_row("sharp", false),
        ]
    }

    /// The rows' file forms, in passport order.
    pub fn rows() -> Vec<RowDecl> {
        let u32_row = RowDecl { store: Store::U32, omit_default: true };
        let f64_row = RowDecl { store: Store::F64, omit_default: true };
        vec![
            u32_row,
            f64_row,
            RowDecl { store: Store::Choice(mosh::LINES), omit_default: true },
            RowDecl { store: Store::Choice(mosh::BLOCKS), omit_default: true },
            u32_row,
            u32_row,
            f64_row,
            f64_row,
            f64_row,
            f64_row,
            f64_row,
            f64_row,
            RowDecl { store: Store::Bool, omit_default: true },
            f64_row,
            f64_row,
            u32_row,
            RowDecl { store: Store::Choice(sound::KBPS), omit_default: true },
            RowDecl { store: Store::Bool, omit_default: true },
            RowDecl { store: Store::Bool, omit_default: true },
        ]
    }

    pub fn new() -> Datamosh {
        Datamosh {
            m: Manifest {
                id: "datamosh".into(),
                media: Media::VideoFx,
                passport: Datamosh::passport(),
                rows: Datamosh::rows(),
                decl: Decl {
                    // the old file form is the import door's (second-source-input)
                    gone_rows: &["vectors_from"],
                    video_class: Some(VideoClass::Stream),
                    // where the vectors come from (second-source-input): any event, track, instance or place
                    sources: &[SourceDecl { name_key: "fxsrc.vectors", kind: SourceKind::Picture }],
                    // the motion the broken decoder applies, as a block picture (fx-graph-outputs D14)
                    outputs: &[OutputDecl { name_key: "fxout.vectors", kind: OutputKind::Picture }],
                    // the stream's audio packets ride beside the picture's (sim-audio-pairs)
                    pair: Some("datamosh_sound"),
                    // the stream's sound rows: the picture never reads them
                    foreign_rows: &["audio_kbps", "audio_predict"],
                    // a Datamosh added from now on is sharp; a saved one keeps its value (the owner,
                    // kkt-26.11.18b U7: "Enable for new ones")
                    fresh: FRESH,
                    ..Decl::default()
                },
                ui: UiDecl {
                    name: "Datamosh",
                    category_key: "fxreg.cat.style",
                    keywords_key: "fxreg.kw.datamosh",
                    // the node's sliders (fx-graph D4a): the rest is the panel beside the graph
                    main: &["lines", "mosh", "loss"],
                    // the template is the intact codec (its look: the encoded height and the
                    // quantiser); every breakage is a named variant, the classic cut first
                    variants: VARIANTS,
                    ..UiDecl::default()
                },
            },
        }
    }
}

/// The source frame untouched, under its own key: what the stage shows with no compute device.
fn pass_through(input: &dyn StreamInput, n: i64, out: &mut Vec<u8>) -> Option<StreamOut> {
    let mut size = None;
    input.with_frame(Side::Main, n, &mut |f| {
        out.clear();
        out.extend_from_slice(f.rgba);
        size = Some((f.w, f.h));
    });
    let (w, h) = size?;
    Some(StreamOut { w, h, key: input.ident(Side::Main, n) })
}

/// The presets (task 2.3): the classic cut mosh (every I-frame after the stream start dropped —
/// the avidemux method; a `reset` curve key ends it on the beat), bloom, a melt. (The vector transplant went with
/// `vectors_from`: a variant cannot name a source.)
pub const VARIANTS: &[UiVariant] = &[
    UiVariant { name_key: "fxreg.var.mosh_cut", sets: &[("before", 12.0), ("mosh", 1.0)] , curves: &[] },
    UiVariant { name_key: "fxreg.var.mosh_bloom", sets: &[("bloom", 1.0)] , curves: &[] },
    UiVariant {
        name_key: "fxreg.var.mosh_melt",
        sets: &[("before", 12.0), ("mosh", 1.0), ("residual", 0.25), ("qp", 30.0)],
        curves: &[],
    },
];

/// What a new Datamosh takes over the passport's defaults (mosh-sharp-default): `sharp` on. The
/// passport's default stays off, so a file without the row reads as it was saved.
pub const FRESH: &[(&str, f64)] = &[("sharp", 1.0)];

/// The passport's defaults (what a file's missing row reads as; a new instance adds `FRESH`).
pub fn defaults() -> Vec<f64> {
    Datamosh::passport().iter().map(|s| s.default).collect()
}

/// The sound of the broken stream (sim-audio-pairs, F-FX-013): the audio half of `datamosh`.
pub struct DatamoshSound {
    m: Manifest,
}

impl Default for DatamoshSound {
    fn default() -> DatamoshSound {
        DatamoshSound::new()
    }
}

impl DatamoshSound {
    pub fn new() -> DatamoshSound {
        DatamoshSound {
            m: Manifest {
                id: "datamosh_sound".into(),
                media: Media::AudioFx,
                passport: Datamosh::passport(),
                rows: Datamosh::rows(),
                decl: Decl {
                    // the old file form is the import door's (second-source-input)
                    gone_rows: &["vectors_from"],
                    state: true,
                    lookahead: Some(|_, _| sound::LA),
                    // motion vectors and the picture's carrier have no audio meaning (mosh-sharp D5)
                    foreign_rows: &["mv_scale", "mv_rotate", "sharp"],
                    // the pair's halves are created together with one set of values
                    fresh: FRESH,
                    ..Decl::default()
                },
                ui: UiDecl {
                    name: "Datamosh",
                    category_key: "fxreg.cat.style",
                    keywords_key: "fxreg.kw.datamosh_sound",
                    // the node's sliders (fx-graph D4a): the rest is the panel beside the graph
                    main: &["audio_kbps", "loss", "gop"],
                    // an audio entry has no variants: a sound has no thumbnail (R.54)
                    ..UiDecl::default()
                },
            },
        }
    }
}

impl Plugin for DatamoshSound {
    fn manifest(&self) -> &Manifest {
        &self.m
    }
    fn audio(&self) -> Option<&dyn kt_plugin_api::AudioKernel> {
        Some(self)
    }
}

impl kt_plugin_api::AudioKernel for DatamoshSound {
    fn build(&self, _opts: &kt_plugin_api::HostOpts) -> Box<dyn kt_plugin_api::AudioState> {
        Box::new(sound::MoshSound::new())
    }
}

impl Plugin for Datamosh {
    fn manifest(&self) -> &Manifest {
        &self.m
    }
    fn stream(&self) -> Option<&dyn StreamKernel> {
        Some(self)
    }
    fn compute_shaders(&self) -> Vec<kt_plugin_api::compute::Shader> {
        codec::shaders().into_iter().map(|(t, reads, writes)| kt_plugin_api::compute::Shader { text: t.into(), reads, writes }).collect()
    }
}

/// The applied vectors as a block picture (fx-graph-outputs D14): one fragment per layer pixel, its block by the
/// carrier's map `x·codec/(vis·bs)`, its vector by `carry_scale` (half away from zero), RGBA8 rows of `u.y` words.
/// u = (w, h, stride words, grid w, grid h, bs, codec w, codec h, vis w, vis h, kind: 0 vectors / 1 intra / 2 still).
const VECTORS_PICTURE: &str = "struct U { w: u32, h: u32, stride: u32, gw: u32, gh: u32, bs: u32, cw: u32, ch: u32, vw: u32, vh: u32, kind: u32, pad: u32 };\n\
    @group(0) @binding(0) var<uniform> u: U;\n\
    @group(0) @binding(1) var<storage, read> mv: array<i32>;\n\
    @group(0) @binding(2) var<storage, read_write> o: array<u32>;\n\
    fn carry(v: i32, num: u32, den: u32) -> i32 { let a = v * i32(num); let d = i32(den); if (a >= 0) { return (2 * a + d) / (2 * d); } return -((-2 * a + d) / (2 * d)); }\n\
    @compute @workgroup_size(8, 8) fn main(@builtin(global_invocation_id) id: vec3<u32>) {\n\
    if (id.x >= u.w || id.y >= u.h) { return; }\n\
    var r = 128u; var g = 128u; var b = 0u;\n\
    if (u.kind == 1u) { b = 255u; } else if (u.kind == 0u) {\n\
    let bx = min(id.x * u.cw / (u.vw * u.bs), u.gw - 1u); let by = min(id.y * u.ch / (u.vh * u.bs), u.gh - 1u);\n\
    let i = (by * u.gw + bx) * 2u;\n\
    let vx = carry(mv[i], u.vw, u.cw); let vy = carry(mv[i + 1u], u.vh, u.ch);\n\
    if (abs(vx) > 127 || abs(vy) > 127) { b = 128u; }\n\
    r = u32(128 + clamp(vx, -127, 127)); g = u32(128 + clamp(vy, -127, 127)); }\n\
    o[id.y * u.stride + id.x] = r | (g << 8u) | (b << 16u) | (255u << 24u);\n}\n";

impl StreamKernel for Datamosh {
    fn lines(&self, p: &[f64]) -> u32 {
        mosh::Rows::from(p).lines
    }
    fn carried(&self, p: &[f64]) -> bool {
        mosh::Rows::from(p).sharp
    }
    fn before(&self, p: &[f64]) -> u32 {
        mosh::Rows::from(p).before
    }
    fn needs(&self, p: &[f64], lay: &dyn StreamLayout, n: i64, memo: &StreamMemo) -> Vec<(Side, i64)> {
        mosh::needs(mosh::Rows::from(p), lay, n, memo)
    }
    fn checkpoints(&self, p: &[f64], lay: &dyn StreamLayout, n: i64) -> usize {
        let anchor = mosh::plan(mosh::Rows::from(p), lay, n).chain(n).first().map_or(n, |c| c.0);
        walk::checkpoints(anchor, n)
    }
    fn key(&self, p: &[f64], lay: &dyn StreamLayout, n: i64) -> Option<u64> {
        // with no device `render` passes the source through under its own key
        kt_plugin_api::compute::host()?;
        Some(mosh::key(mosh::Rows::from(p), lay, n))
    }
    fn advance(&self, p: &[f64], input: &dyn StreamInput, n: i64, memo: &StreamMemo) -> bool {
        if kt_plugin_api::compute::host().is_none() {
            return self.render(p, input, n, memo, &mut Vec::new()).is_some();
        }
        // the history into the memo; no picture nobody shows
        mosh::render(mosh::Rows::from(p), input, n, memo).is_some()
    }
    fn render(&self, p: &[f64], input: &dyn StreamInput, n: i64, memo: &StreamMemo, out: &mut Vec<u8>) -> Option<StreamOut> {
        if kt_plugin_api::compute::host().is_none() {
            return pass_through(input, n, out);
        }
        let Some((pic, key)) = mosh::render(mosh::Rows::from(p), input, n, memo) else {
            // the device failed on this very frame: the frame is not a missing one
            return if kt_plugin_api::compute::host().is_none() { pass_through(input, n, out) } else { None };
        };
        // the carrier's picture at the input's size, or the codec's at its own (mosh-sharp D4)
        let (w, h) = mosh::out_size(&mosh::Rows::from(p), input);
        // the conversion back stays here: a job of its own would wait behind the frame's other passes
        // on the device (stream-layout-per-build D4: 1.6 → 9.8 ms a stage run on llvmpipe)
        // the picture crosses to the composite here (stream-picture-stays D1)
        let _cross = kt_plugin_api::stream::cross(pic.bytes() as u64, w.min(pic.w as u32) as u64 * h.min(pic.h as u32) as u64 * 4, kt_plugin_api::stream::cross_where::KERNEL);
        pic.to_rgba(w, h, out);
        Some(StreamOut { w: w.min(pic.w as u32), h: h.min(pic.h as u32), key })
    }

    /// The vectors the broken decoder applied at frame `n` as a block picture at the layer's size (fx-graph-outputs
    /// D14): R = 128 + dx, G = 128 + dy in layer pels (the carrier's `carry_scale` and block map), B 0 exact, 128
    /// clamped to ±127, 255 an intra block. Drawn on the device from the vectors the walk kept beside the frame, left
    /// there when the frame was held; with no compute host nothing moved, and the picture says so.
    fn render_outputs(
        &self,
        p: &[f64],
        input: &dyn StreamInput,
        n: i64,
        memo: &StreamMemo,
        wanted: u8,
        held: bool,
    ) -> Vec<kt_plugin_api::stream::StreamExtra> {
        use kt_plugin_api::stream::{ExtraPic, StreamExtra};
        if wanted & 1 == 0 {
            return Vec::new();
        }
        let r = mosh::Rows::from(p);
        let (vw, vh) = input.size();
        let Some(host) = kt_plugin_api::compute::host() else {
            // `render` passed the source through: every block stands still
            let still: Vec<u8> = (0..vw * vh).flat_map(|_| [128, 128, 0, 255]).collect();
            return vec![StreamExtra { out: 1, w: vw, h: vh, key: 0x5717_0000, pic: ExtraPic::Bytes(std::sync::Arc::new(still)) }];
        };
        let key = mosh::vectors_key(mosh::key(r, input, n));
        let Some(v) = memo.get::<walk::Vectors>(key) else { return Vec::new() };
        let (pw, ph) = mosh::padded(input);
        let (cw, ch) = input.coded();
        let (kind, bs, mv): (u32, usize, kt_plugin_api::compute::Init<'_>) = match &*v {
            walk::Vectors::Intra => (1, r.cfg.bs, kt_plugin_api::compute::Init::Zero(8)),
            walk::Vectors::Still => (2, r.cfg.bs, kt_plugin_api::compute::Init::Zero(8)),
            walk::Vectors::Held(h, bs) => (0, *bs, kt_plugin_api::compute::Init::Held(h)),
            walk::Vectors::Bytes(b, bs) => (0, *bs, kt_plugin_api::compute::Init::Bytes(b)),
        };
        let stride = kt_plugin_api::stream::extra_row_bytes(vw);
        let u: Vec<u8> = [vw, vh, stride / 4, (pw / bs) as u32, (ph / bs) as u32, bs as u32, cw, ch, vw, vh, kind, 0]
            .iter()
            .flat_map(|x| x.to_le_bytes())
            .collect();
        use kt_plugin_api::compute::{Buf, Init, Job, Step};
        let len = stride as u64 * vh as u64;
        let buffers = [mv, Init::Zero(len)];
        let steps = [Step { name: "datamosh:vectors-picture", shader: VECTORS_PICTURE, uniform: &u, read: &[Buf(0)], write: &[Buf(1)], groups: [vw.div_ceil(8), vh.div_ceil(8), 1] }];
        let pic = if held && host.keeps() {
            let Ok((_, mut kept)) = host.run_keeping(&Job { buffers: &buffers, steps: &steps, reads: &[] }, &[Buf(1)]) else { return Vec::new() };
            let Some(h) = kept.pop() else { return Vec::new() };
            ExtraPic::Held(h)
        } else {
            let Ok(mut got) = host.run(&Job { buffers: &buffers, steps: &steps, reads: &[Buf(1)] }) else { return Vec::new() };
            let Some(rows) = got.pop() else { return Vec::new() };
            let (row, stride) = ((vw * 4) as usize, stride as usize);
            let packed: Vec<u8> = (0..vh as usize).flat_map(|y| rows[y * stride..y * stride + row].iter().copied()).collect();
            ExtraPic::Bytes(std::sync::Arc::new(packed))
        };
        vec![StreamExtra { out: 1, w: vw, h: vh, key, pic }]
    }

    fn render_held(&self, p: &[f64], input: &dyn StreamInput, n: i64, memo: &StreamMemo) -> Option<kt_plugin_api::stream::HeldStreamOut> {
        if !kt_plugin_api::compute::host()?.holds_pictures() {
            return None;
        }
        let (pic, key, (pw, ph)) = mosh::render_held(mosh::Rows::from(p), input, n, memo)?;
        let (w, h) = mosh::out_size(&mosh::Rows::from(p), input);
        Some(kt_plugin_api::stream::HeldStreamOut { planes: pic.0.clone(), pw: pw as u32, ph: ph as u32, w: w.min(pw as u32), h: h.min(ph as u32), key })
    }
}
