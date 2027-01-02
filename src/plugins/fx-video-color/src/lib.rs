//! Colour video effects as plugins (plugin-api-stage1): color_grade, duotone, posterize, vignette.
//! Posterize is the pilot (D9): the smallest kernel that crosses all four executor positions — the
//! barrier's GPU pass graph, the tap arm of the fused pass and its own GPU pass.


use kt_plugin_api::math::FrozenMath;
use std::sync::Arc;

use kt_plugin_api::barrier::{AlphaRel, BarrierKernel, GpuCtx, Node, Slot};
use kt_plugin_api::{UiVariant, 
    Cooked, Decl, Gpu, Manifest, TapCtx, Media, ParamKind, ParamSpec, ParamUnit, Plugin, RowDecl, Store,
    UiDecl, VideoClass, VideoKernel,
};

/// The plugins of this family, in the assembler's order.
pub fn plugins() -> Vec<Arc<dyn Plugin>> {
    vec![
        Arc::new(ColorGrade::new()),
        Arc::new(Duotone::new()),
        Arc::new(Posterize::new()),
        Arc::new(Vignette::new()),
        Arc::new(Greenscreen::new()),
        Arc::new(MatteView::new()),
        Arc::new(Channels::new()),
        Arc::new(ChannelsMerge::new()),
        Arc::new(Channels::ycc()),
        Arc::new(ChannelsMerge::ycc()),
        Arc::new(ColorCurves::new()),
    ]
}

/// Posterize by channels (R.47): point-wise (inside a geometry series the supersampling softens
/// the steps — accepted, THRESHOLD).
pub struct Posterize {
    m: Manifest,
}

impl Posterize {
    pub fn new() -> Posterize {
        Posterize {
            m: Manifest {
                id: "posterize".into(),
                media: Media::VideoFx,
                // the row the variant declared: levels u32 2..32, default 6
                passport: vec![ParamSpec::num("levels", 2.0, 32.0, 6.0, 1.0, ParamUnit::Count, ParamKind::Smooth)],
                rows: vec![RowDecl { store: Store::U32, omit_default: false }],
                decl: Decl {
                    video_class: Some(VideoClass::PointWise),
                    gpu: Gpu::Wgsl(include_str!("posterize.wgsl")),
                    ..Decl::default()
                },
                ui: UiDecl { name: "Posterize", category_key: "fxreg.cat.color", keywords_key: "fxreg.kw.posterize", variants: POSTERIZE_VARIANTS, ..UiDecl::default() },
            },
        }
    }

    fn levels(p: &[f64]) -> u32 {
        (p.first().copied().unwrap_or(6.0).round() as u32).clamp(2, 32)
    }
}

impl Default for Posterize {
    fn default() -> Posterize {
        Posterize::new()
    }
}

impl Plugin for Posterize {
    // a picture of its parameters only: no kernel reads the position (cached-final-render D2, t3335)
    fn reads_time(&self) -> bool {
        false
    }
    fn manifest(&self) -> &Manifest {
        &self.m
    }
    fn video(&self) -> Option<&dyn VideoKernel> {
        Some(self)
    }
}

impl VideoKernel for Posterize {
    /// `levels` clamped and cast once per frame (the variant held a `u32`).
    fn cook(&self, p: &[f64]) -> Cooked {
        [Posterize::levels(p) as f64, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0]
    }
    fn gpu_params(&self, p: &[f64]) -> [f32; 7] {
        [Posterize::levels(p) as f32, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0]
    }
}

// ---------------------------------------------------------------------------
// color_grade, duotone (stage 4: moved from kt-fx `geom.rs` / kt-gpu, verbatim)
// ---------------------------------------------------------------------------

/// Color grading (R.47): brightness, contrast, saturation, hue — point-wise.
pub struct ColorGrade {
    m: Manifest,
}

impl ColorGrade {
    pub fn new() -> ColorGrade {
        let p = |n, lo, hi, d, st, u| ParamSpec::num(n, lo, hi, d, st, u, ParamKind::Smooth);
        ColorGrade {
            m: Manifest {
                id: "color_grade".into(),
                media: Media::VideoFx,
                passport: vec![
                    p("brightness", -1.0, 1.0, 0.0, 0.01, ParamUnit::Norm),
                    p("contrast", -1.0, 1.0, 0.0, 0.01, ParamUnit::Norm),
                    p("saturation", 0.0, 2.0, 1.0, 0.01, ParamUnit::Ratio),
                    p("hue", -180.0, 180.0, 0.0, 1.0, ParamUnit::Deg),
                ],
                // every field was `skip_serializing_if` at its default
                rows: vec![f32_row(true), f32_row(true), f32_row(true), f32_row(true)],
                decl: Decl {
                    video_class: Some(VideoClass::PointWise),
                    gpu: Gpu::Wgsl(include_str!("color_grade.wgsl")),
                    // the grade's brightness/contrast/saturation/hue are per-pixel math that
                    // keeps its meaning past white (hdr-sources-to-sdr D12)
                    extended: true,
                    ..Decl::default()
                },
                ui: UiDecl { name: "Color Grade", category_key: "fxreg.cat.color", keywords_key: "fxreg.kw.color_grade", variants: COLOR_GRADE_VARIANTS, ..UiDecl::default() },
            },
        }
    }

    /// (brightness, contrast, saturation, hue_cos, hue_sin) as the planner gave them.
    fn numbers(p: &[f64]) -> [f64; 5] {
        let g = |i: usize| p.get(i).copied().unwrap_or(0.0);
        let h = g(3).to_radians();
        [g(0), g(1), p.get(2).copied().unwrap_or(1.0), h.fcos(), h.fsin()]
    }
}

impl Default for ColorGrade {
    fn default() -> ColorGrade {
        ColorGrade::new()
    }
}

impl Plugin for ColorGrade {
    // a picture of its parameters only: no kernel reads the position (cached-final-render D2, t3335)
    fn reads_time(&self) -> bool {
        false
    }
    fn manifest(&self) -> &Manifest {
        &self.m
    }
    fn video(&self) -> Option<&dyn VideoKernel> {
        Some(self)
    }
}

impl VideoKernel for ColorGrade {
    /// The hue's cos/sin once per plan (the variant's planner did the same).
    fn cook(&self, p: &[f64]) -> Cooked {
        let n = ColorGrade::numbers(p);
        [n[0], n[1], n[2], n[3], n[4], 0.0, 0.0, 0.0]
    }
    fn gpu_params(&self, p: &[f64]) -> [f32; 7] {
        let n = ColorGrade::numbers(p);
        [n[0] as f32, n[1] as f32, n[2] as f32, n[3] as f32, n[4] as f32, 0.0, 0.0]
    }
}

/// Duotone (R.47): luma mapped between two colors.
pub struct Duotone {
    m: Manifest,
}

impl Duotone {
    pub fn new() -> Duotone {
        let c = |n, d| ParamSpec::num(n, 0.0, 255.0, d, 1.0, ParamUnit::Rgb8, ParamKind::Smooth);
        let u8_row = RowDecl { store: Store::U8, omit_default: false };
        Duotone {
            m: Manifest {
                id: "duotone".into(),
                media: Media::VideoFx,
                passport: vec![
                    c("shadow_r", 24.0),
                    c("shadow_g", 18.0),
                    c("shadow_b", 64.0),
                    c("high_r", 255.0),
                    c("high_g", 236.0),
                    c("high_b", 190.0),
                    ParamSpec::num("amount", 0.0, 1.0, 1.0, 0.01, ParamUnit::Norm, ParamKind::Smooth),
                ],
                rows: vec![u8_row, u8_row, u8_row, u8_row, u8_row, u8_row, f32_row(false)],
                decl: Decl {
                    video_class: Some(VideoClass::PointWise),
                    gpu: Gpu::Wgsl(include_str!("duotone.wgsl")),
                    ..Decl::default()
                },
                ui: UiDecl { name: "Duotone", category_key: "fxreg.cat.color", keywords_key: "fxreg.kw.duotone", variants: DUOTONE_VARIANTS, ..UiDecl::default() },
            },
        }
    }
}

impl Default for Duotone {
    fn default() -> Duotone {
        Duotone::new()
    }
}

impl Plugin for Duotone {
    // a picture of its parameters only: no kernel reads the position (cached-final-render D2, t3335)
    fn reads_time(&self) -> bool {
        false
    }
    fn manifest(&self) -> &Manifest {
        &self.m
    }
    fn video(&self) -> Option<&dyn VideoKernel> {
        Some(self)
    }
}

impl VideoKernel for Duotone {
    fn cook(&self, p: &[f64]) -> Cooked {
        let g = |i: usize| p.get(i).copied().unwrap_or(0.0);
        [g(0), g(1), g(2), g(3), g(4), g(5), g(6).clamp(0.0, 1.0), 0.0]
    }
    fn gpu_params(&self, p: &[f64]) -> [f32; 7] {
        let g = |i: usize| p.get(i).copied().unwrap_or(0.0) as f32;
        [g(0), g(1), g(2), g(3), g(4), g(5), g(6).clamp(0.0, 1.0)]
    }
}

/// An `f32` row, written always or omitted at its default.
fn f32_row(omit_default: bool) -> RowDecl {
    RowDecl { store: Store::F32, omit_default }
}

// ---------------------------------------------------------------------------
// vignette — the first POSITIONED tap (stage 4, D11.1): it measures its own stage
// ---------------------------------------------------------------------------

/// Vignette (R.47): darkening toward the corners, the radius normalized to the half-diagonal of
/// ITS OWN stage; smoothstep written out by hand (one text in both executors).
pub struct Vignette {
    m: Manifest,
}

impl Vignette {
    pub fn new() -> Vignette {
        let p = |n, lo, hi, d| ParamSpec::num(n, lo, hi, d, 0.01, ParamUnit::Norm, ParamKind::Smooth);
        Vignette {
            m: Manifest {
                id: "vignette".into(),
                media: Media::VideoFx,
                passport: vec![p("strength", 0.0, 1.0, 0.5), p("radius", 0.0, 1.5, 0.7), p("softness", 0.05, 1.0, 0.45)],
                rows: vec![f32_row(false), f32_row(false), f32_row(false)],
                decl: Decl {
                    video_class: Some(VideoClass::PointWise),
                    gpu: Gpu::Wgsl(include_str!("vignette.wgsl")),
                    // the vignette's radius falloff is a per-pixel gain that keeps its meaning
                    // past white (hdr-sources-to-sdr D12)
                    extended: true,
                    positioned: true,
                    // the darkening's mask as a wire of its own (fx-graph-outputs D4), from a barrier that runs only
                    // while the wire is read: the line stays the fused tap (D12)
                    outputs: &[kt_plugin_api::OutputDecl { name_key: "fxout.mask", kind: kt_plugin_api::OutputKind::Matte }],
                    barrier_for_outputs: true,
                    ..Decl::default()
                },
                ui: UiDecl { name: "Vignette", category_key: "fxreg.cat.style", keywords_key: "fxreg.kw.vignette", variants: VIGNETTE_VARIANTS, handles: VIGNETTE_HANDLES, ..UiDecl::default() },
            },
        }
    }

    /// (strength, radius, softness) clamped as the variant's planner clamped them.
    fn numbers(p: &[f64]) -> [f64; 3] {
        let g = |i: usize, d: f64| p.get(i).copied().unwrap_or(d);
        [g(0, 0.5).clamp(0.0, 1.0), g(1, 0.7).clamp(0.0, 1.5), g(2, 0.45).clamp(0.05, 1.0)]
    }
}

impl Default for Vignette {
    fn default() -> Vignette {
        Vignette::new()
    }
}

impl Plugin for Vignette {
    // a picture of its parameters only: no kernel reads the position (cached-final-render D2, t3335)
    fn reads_time(&self) -> bool {
        false
    }
    fn manifest(&self) -> &Manifest {
        &self.m
    }
    fn video(&self) -> Option<&dyn VideoKernel> {
        Some(self)
    }
    fn barrier(&self) -> Option<&dyn BarrierKernel> {
        Some(self)
    }
}

impl BarrierKernel for Vignette {
    fn shaders(&self) -> &'static [&'static str] {
        &[concat!(include_str!("vignette.wgsl"), include_str!("vignette_out.wgsl"))]
    }

    fn pass_names(&self) -> &'static [&'static str] {
        &["vignette"]
    }

    /// The line as the tap's own pass makes it, and the mask when a wire reads it (D12: the host runs this graph only
    /// then). The stage is the frame the barrier runs at, as for the tap's own pass.
    fn gpu_values(&self, p: &[f64], g: &GpuCtx, out: &mut Vec<Node>) {
        let n = Vignette::numbers(p);
        let f = [0.0, n[0] as f32, n[1] as f32, n[2] as f32, 0.0, 0.0, g.w as f32, g.h as f32];
        let none = [Slot::Prev, Slot::None, Slot::None];
        out.push(Node::Pass { shader: 0, inputs: none, u: [0; 8], f });
        if g.outputs & 1 != 0 {
            out.push(Node::Out { out: 1, shader: 0, inputs: [Slot::Src, Slot::None, Slot::None], u: [1, 0, 0, 0, 0, 0, 0, 0], f });
        }
    }
}

impl VideoKernel for Vignette {
    fn cook_at(&self, p: &[f64], cx: &TapCtx) -> Cooked {
        let n = Vignette::numbers(p);
        [n[0], n[1], n[2], cx.stage_w.max(1) as f64, cx.stage_h.max(1) as f64, 0.0, 0.0, 0.0]
    }
    fn gpu_params(&self, p: &[f64]) -> [f32; 7] {
        let n = Vignette::numbers(p);
        // b.zw are the host's: the stage size
        [n[0] as f32, n[1] as f32, n[2] as f32, 0.0, 0.0, 0.0, 0.0]
    }
}

// ---------------------------------------------------------------------------
// picker variants (D7: the manifest names them, kt-app draws them)
// ---------------------------------------------------------------------------

/// The picker's variants of Color Grade (R.54), moved from kt-app's table (plugin-api-stage1, 4.2).
const COLOR_GRADE_VARIANTS: &[UiVariant] = &[
    UiVariant { name_key: "fxreg.var.warm", sets: &[("hue", 8.0), ("saturation", 1.15), ("brightness", 0.04)] , curves: &[] },
    UiVariant { name_key: "fxreg.var.cool", sets: &[("hue", -12.0), ("saturation", 0.9), ("contrast", 0.1)] , curves: &[] },
    UiVariant { name_key: "fxreg.var.bw", sets: &[("saturation", 0.0), ("contrast", 0.15)] , curves: &[] },
];

/// The picker's variants of Duotone (R.54), moved from kt-app's table (plugin-api-stage1, 4.2).
const DUOTONE_VARIANTS: &[UiVariant] = &[
    UiVariant { name_key: "fxreg.var.sepia", sets: &[("shadow_r", 48.0), ("shadow_g", 28.0), ("shadow_b", 12.0), ("high_r", 255.0), ("high_g", 226.0), ("high_b", 180.0)] , curves: &[] },
    UiVariant { name_key: "fxreg.var.blue", sets: &[("shadow_r", 8.0), ("shadow_g", 16.0), ("shadow_b", 64.0), ("high_r", 180.0), ("high_g", 220.0), ("high_b", 255.0)] , curves: &[] },
    UiVariant { name_key: "fxreg.var.neon", sets: &[("shadow_r", 32.0), ("shadow_g", 0.0), ("shadow_b", 64.0), ("high_r", 255.0), ("high_g", 64.0), ("high_b", 192.0)] , curves: &[] },
];

/// The picker's variants of Posterize (R.54), moved from kt-app's table (plugin-api-stage1, 4.2).
const POSTERIZE_VARIANTS: &[UiVariant] = &[
    UiVariant { name_key: "fxreg.var.hard", sets: &[("levels", 3.0)] , curves: &[] },
    UiVariant { name_key: "fxreg.var.comic", sets: &[("levels", 4.0)] , curves: &[] },
    UiVariant { name_key: "fxreg.var.soft", sets: &[("levels", 12.0)] , curves: &[] },
];

/// The picker's variants of Vignette (R.54), moved from kt-app's table (plugin-api-stage1, 4.2).
const VIGNETTE_VARIANTS: &[UiVariant] = &[
    UiVariant { name_key: "fxreg.var.soft", sets: &[("strength", 0.3), ("radius", 0.9), ("softness", 0.6)] , curves: &[] },
    UiVariant { name_key: "fxreg.var.strong", sets: &[("strength", 0.9), ("radius", 0.55), ("softness", 0.35)] , curves: &[] },
    UiVariant { name_key: "fxreg.var.tight", sets: &[("strength", 0.7), ("radius", 0.4), ("softness", 0.2)] , curves: &[] },
];

/// Chroma key by colour difference (chroma-key-upgrade; the owner's A22: "All keys onto the new model"): a
/// DUAL-POSITION kind (plugin-api-barriers D4). Inside a fused geometry series it is a TAP; at a series
/// edge, or with a choke or a soften (they need neighbours), it is the BARRIER graph, whose first pass is
/// the same formula (`key_px.wgsl`). It PRODUCES alpha (the alpha rule, R.53 item 417).
pub struct Greenscreen {
    m: Manifest,
}

const DESPILL: &[&str] = &["restore", "replace", "subtract"];
/// A key colour whose leading channel exceeds the mix of the other two by less has no axis to key along.
const NEUTRAL: f64 = 8.0;
/// The farthest a choke and a soften go, in pixels of the picture.
const MATTE_PX: f64 = 20.0;

/// The key's numbers (D2): what both positions read.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct KeyNumbers {
    pub code: f64,
    pub w: f64,
    /// The key colour's excess; 0 — the neutral branch.
    pub es: f64,
    pub cb: f64,
    pub cw: f64,
    pub bias: f64,
    pub rgb24: f64,
}

impl Greenscreen {
    pub fn new() -> Greenscreen {
        let key = |n: &'static str, d: f64| ParamSpec::num(n, 0.0, 255.0, d, 1.0, ParamUnit::Rgb8, ParamKind::Smooth);
        let int = |n: &'static str, lo: f64, hi: f64, d: f64| ParamSpec::num(n, lo, hi, d, 1.0, ParamUnit::None, ParamKind::Smooth);
        let px = |n: &'static str, lo: f64| ParamSpec::num(n, lo, MATTE_PX, 0.0, 1.0, ParamUnit::Px, ParamKind::Smooth);
        let kept = |store| RowDecl { store, omit_default: false };
        let new = |store| RowDecl { store, omit_default: true };
        Greenscreen {
            m: Manifest {
                id: "greenscreen".into(),
                media: Media::VideoFx,
                passport: vec![
                    key("key_r", 0.0),
                    key("key_g", 255.0),
                    key("key_b", 0.0),
                    int("tolerance", 1.0, 255.0, 70.0),
                    int("softness", 0.0, 255.0, 25.0),
                    ParamSpec::num("spill", 0.0, 1.0, 0.0, 0.01, ParamUnit::Norm, ParamKind::Smooth),
                    ParamSpec::flag_row("balance_auto", true),
                    ParamSpec::num("balance", 0.0, 1.0, 0.5, 0.01, ParamUnit::Norm, ParamKind::Smooth),
                    px("choke", -MATTE_PX),
                    px("soften", 0.0),
                    ParamSpec::choice_row("despill", DESPILL, 0),
                    key("repl_r", 128.0),
                    key("repl_g", 128.0),
                    key("repl_b", 128.0),
                ],
                rows: vec![
                    kept(Store::U8),
                    kept(Store::U8),
                    kept(Store::U8),
                    kept(Store::U32),
                    kept(Store::U32),
                    new(Store::F64),
                    new(Store::Bool),
                    new(Store::F64),
                    new(Store::F64),
                    new(Store::F64),
                    new(Store::Choice(DESPILL)),
                    new(Store::U8),
                    new(Store::U8),
                    new(Store::U8),
                ],
                decl: Decl {
                    video_class: Some(VideoClass::PointWise),
                    gpu: Gpu::Wgsl(concat!(include_str!("key_px.wgsl"), include_str!("tap_greenscreen.wgsl"))),
                    alpha: AlphaRel::Produces,
                    // the key's matte as a wire of its own (fx-graph-outputs D4)
                    outputs: &[
                        kt_plugin_api::OutputDecl { name_key: "fxout.matte", kind: kt_plugin_api::OutputKind::Matte },
                        kt_plugin_api::OutputDecl { name_key: "fxout.spill", kind: kt_plugin_api::OutputKind::Matte },
                    ],
                    ..Decl::default()
                },
                ui: UiDecl {
                    name: "Greenscreen",
                    category_key: "fxreg.cat.key",
                    keywords_key: "fxreg.kw.greenscreen",
                    variants: GREENSCREEN_VARIANTS,
                    ..UiDecl::default()
                },
            },
        }
    }

    /// The numbers of a slot's values in passport order.
    pub fn numbers(p: &[f64]) -> KeyNumbers {
        let key = [p[0] as u8 as f64, p[1] as u8 as f64, p[2] as u8 as f64];
        let tol = p[3].clamp(1.0, 255.0).floor();
        let hard = (tol - p[4].clamp(0.0, 255.0).floor()).max(0.0);
        // the leading channel (on a tie green, then blue: the screens), and the other two, the larger first
        // (on a tie green before red, red before blue: a blue screen's balance stands on green)
        let k = [1usize, 2, 0].into_iter().fold(1, |k, c| if key[c] > key[k] { c } else { k });
        let (c0, c1) = match k {
            0 => (1, 2),
            1 => (0, 2),
            _ => (1, 0),
        };
        let (a, b) = if key[c1] > key[c0] { (c1, c0) } else { (c0, c1) };
        let auto = p[6] >= 0.5;
        let w = if !auto {
            p[7].clamp(0.0, 1.0)
        } else if k == 2 {
            0.95
        } else {
            0.5
        };
        let excess = key[k] - (w * key[a] + (1.0 - w) * key[b]);
        let neutral = excess < NEUTRAL;
        let scale = if neutral { 255.0 } else { excess };
        let cb = (1.0 - tol / scale).clamp(0.0, 0.98);
        let cw = (1.0 - hard / scale).clamp(cb + 1.0 / 255.0, 1.0);
        let perm = match (k, a) {
            (0, 1) => 0,
            (0, _) => 1,
            (1, 0) => 2,
            (1, _) => 3,
            (_, 0) => 4,
            (_, _) => 5,
        };
        let of = if neutral { key } else { [p[11] as u8 as f64, p[12] as u8 as f64, p[13] as u8 as f64] };
        KeyNumbers {
            code: (perm + 6 * (p[10] as usize).min(2)) as f64,
            w,
            es: if neutral { 0.0 } else { excess },
            cb,
            cw,
            bias: if neutral { 0.0 } else { p[5].clamp(0.0, 1.0) },
            rgb24: of[0] * 65536.0 + of[1] * 256.0 + of[2],
        }
    }

    fn keyed(p: &[f64]) -> Cooked {
        let n = Greenscreen::numbers(p);
        [n.code, n.w, n.es, n.cb, n.cw, n.bias, n.rgb24, 0.0]
    }
}

const GREENSCREEN_VARIANTS: &[UiVariant] = &[
    UiVariant { name_key: "fxreg.var.tight", sets: &[("tolerance", 40.0), ("softness", 10.0)] , curves: &[] },
    UiVariant { name_key: "fxreg.var.wide", sets: &[("tolerance", 120.0), ("softness", 45.0)] , curves: &[] },
    UiVariant { name_key: "fxreg.var.blue", sets: &[("key_g", 0.0), ("key_b", 255.0)] , curves: &[] },
];

impl Default for Greenscreen {
    fn default() -> Greenscreen {
        Greenscreen::new()
    }
}

impl Plugin for Greenscreen {
    // a picture of its parameters only: no kernel reads the position (cached-final-render D2, t3335)
    fn reads_time(&self) -> bool {
        false
    }
    fn manifest(&self) -> &Manifest {
        &self.m
    }
    fn video(&self) -> Option<&dyn VideoKernel> {
        Some(self)
    }
    fn barrier(&self) -> Option<&dyn BarrierKernel> {
        Some(self)
    }
}

impl VideoKernel for Greenscreen {
    fn cook(&self, p: &[f64]) -> Cooked {
        Greenscreen::keyed(p)
    }
    /// a.yzw = (code, w, es), b = (cb, cw, bias, rgb24).
    fn gpu_cooked(&self, k: &Cooked, _p: &[f64]) -> [f32; 7] {
        std::array::from_fn(|i| k[i] as f32)
    }
    /// A choke and a soften read the pixels around (D3): the key then leaves the fused series.
    fn neighbours(&self, p: &[f64]) -> bool {
        p[8].round() != 0.0 || p[9].round() > 0.0
    }
}

impl BarrierKernel for Greenscreen {
    fn cook(&self, p: &[f64]) -> Cooked {
        Greenscreen::keyed(p)
    }

    fn shaders(&self) -> &'static [&'static str] {
        &[
            concat!(include_str!("key_px.wgsl"), include_str!("greenscreen.wgsl")),
            include_str!("key_matte.wgsl"),
            include_str!("matte_out.wgsl"),
            concat!(include_str!("key_px.wgsl"), include_str!("spill_out.wgsl")),
        ]
    }

    fn pass_names(&self) -> &'static [&'static str] {
        &["key", "matte", "matte_out", "spill_out"]
    }

    /// The key, then the matte's choke and soften (D4); a graph at the defaults is one pass.
    fn gpu_values(&self, p: &[f64], g: &GpuCtx, out: &mut Vec<Node>) {
        let pass = |shader, inputs, u: [u32; 8], f: [f32; 8]| Node::Pass { shader, inputs, u, f };
        let prev = [Slot::Prev, Slot::None, Slot::None];
        let k = Greenscreen::keyed(p);
        out.push(pass(0, prev, [0; 8], std::array::from_fn(|i| k[i] as f32)));
        let choke = p[8].clamp(-MATTE_PX, MATTE_PX).round();
        let reach = choke.abs() as u32 * g.res_scale;
        // an octagon, so a round edge moves alike to every side (a square takes a corner 1.4 times as far
        // and a disc's flank a pixel too much): a square of half-side `s` and a diamond of 2·`t`
        let t = ((reach as f64 * 0.293).round() as u32).min(reach.saturating_sub(1) / 2);
        let s = reach - 2 * t;
        for (dx, dy, len) in [(1i32, 0i32, s), (0, 1, s), (1, 1, t), (1, -1, t)] {
            let mut done = 0;
            while done < len {
                let d = (2 * done + 1).min(len - done) as i32;
                out.push(pass(1, prev, [(dx * d) as u32, (dy * d) as u32, u32::from(choke > 0.0), 0, 0, 0, 0, 0], [0.0; 8]));
                done += d as u32;
            }
        }
        let soften = p[9].clamp(0.0, MATTE_PX).round() as u32;
        if soften > 0 {
            // two deviations at the radius. The steps double from one, so the kernel has no holes, and every
            // pass has the same outer weight `w` (in 256ths): the variances, 2·(w/256)·d², add up to it
            let want = (soften as f64 * g.res_scale as f64 / 2.0).powi(2);
            let (mut n, mut squares) = (1, 1.0);
            while squares / 2.0 < want {
                squares += 4f64.powi(n);
                n += 1;
            }
            let w = (256.0 * want / (2.0 * squares)).round().clamp(1.0, 64.0) as u32;
            for i in 0..n {
                let d = 1u32 << i;
                for (dx, dy) in [(d, 0), (0, d)] {
                    out.push(pass(1, prev, [dx, dy, 2, w, 0, 0, 0, 0], [0.0; 8]));
                }
            }
        }
        // the matte as its own output, only when a wire reads it (fx-graph-outputs D2)
        if g.outputs & 1 != 0 {
            out.push(Node::Out { out: 1, shader: 2, inputs: prev, u: [0; 8], f: [0.0; 8] });
        }
        // the spill of the picture as it came, before the key took it out
        if g.outputs & 2 != 0 {
            out.push(Node::Out { out: 2, shader: 3, inputs: [Slot::Src, Slot::None, Slot::None], u: [0; 8], f: std::array::from_fn(|i| k[i] as f32) });
        }
    }
}

/// The Viewer's view of a matte (chroma-key-upgrade D6): an INTERNAL stage the host appends to the copy of
/// the project the player holds while a node's alpha is looked at. Never in a project, never rendered.
pub struct MatteView {
    m: Manifest,
}

/// What a matte view shows; the choice row's order.
pub const MATTE_MODES: &[&str] = &["matte", "status", "screen"];

impl MatteView {
    pub fn new() -> MatteView {
        MatteView {
            m: Manifest {
                id: "matte_view".into(),
                media: Media::VideoFx,
                passport: vec![ParamSpec::choice_row("mode", MATTE_MODES, 0)],
                rows: vec![RowDecl { store: Store::Choice(MATTE_MODES), omit_default: true }],
                decl: Decl {
                    video_class: Some(VideoClass::PointWise),
                    gpu: Gpu::Wgsl(include_str!("matte_view.wgsl")),
                    alpha: AlphaRel::Destroys,
                    ..Decl::default()
                },
                ui: UiDecl { name: "Matte view", internal: true, ..UiDecl::default() },
            },
        }
    }
}

impl Default for MatteView {
    fn default() -> MatteView {
        MatteView::new()
    }
}

impl Plugin for MatteView {
    // a picture of its parameters only: no kernel reads the position (cached-final-render D2, t3335)
    fn reads_time(&self) -> bool {
        false
    }
    fn manifest(&self) -> &Manifest {
        &self.m
    }
    fn video(&self) -> Option<&dyn VideoKernel> {
        Some(self)
    }
}

impl VideoKernel for MatteView {
    fn gpu_params(&self, p: &[f64]) -> [f32; 7] {
        [p.first().copied().unwrap_or(0.0) as f32, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0]
    }
}

/// The vignette's two rings (preview-canvas-and-gizmos D3): `r = |2·d| / √2` reaches the radius at `radius/√2`
/// of the frame's width and height, the softness is measured outward from the radius.
const VIGNETTE_HANDLES: &[kt_plugin_api::HandleDecl] = &[
    kt_plugin_api::HandleDecl::Radius { row: "radius", at: kt_plugin_api::At::FrameCentre, unit: kt_plugin_api::RadiusUnit::Frame { kx: std::f64::consts::FRAC_1_SQRT_2, ky: std::f64::consts::FRAC_1_SQRT_2 }, from: None },
    kt_plugin_api::HandleDecl::Radius {
        row: "softness",
        at: kt_plugin_api::At::FrameCentre,
        unit: kt_plugin_api::RadiusUnit::Frame { kx: std::f64::consts::FRAC_1_SQRT_2, ky: std::f64::consts::FRAC_1_SQRT_2 },
        from: Some("radius"),
    },
];

/// A channel split's outputs (fx-graph-outputs D4): red, green and blue as grey pictures, the alpha as a matte.
pub const CHANNEL_OUTPUTS: &[kt_plugin_api::OutputDecl] = &[
    kt_plugin_api::OutputDecl { name_key: "fxout.red", kind: kt_plugin_api::OutputKind::Picture },
    kt_plugin_api::OutputDecl { name_key: "fxout.green", kind: kt_plugin_api::OutputKind::Picture },
    kt_plugin_api::OutputDecl { name_key: "fxout.blue", kind: kt_plugin_api::OutputKind::Picture },
    kt_plugin_api::OutputDecl { name_key: "fxout.alpha", kind: kt_plugin_api::OutputKind::Matte },
];

/// A Y, Cb, Cr split's outputs (fx-graph-outputs D11): luma and the two colour differences as grey pictures (Cb and
/// Cr centred on 128), the alpha as a matte.
pub const YCC_OUTPUTS: &[kt_plugin_api::OutputDecl] = &[
    kt_plugin_api::OutputDecl { name_key: "fxout.luma", kind: kt_plugin_api::OutputKind::Picture },
    kt_plugin_api::OutputDecl { name_key: "fxout.cb", kind: kt_plugin_api::OutputKind::Picture },
    kt_plugin_api::OutputDecl { name_key: "fxout.cr", kind: kt_plugin_api::OutputKind::Picture },
    kt_plugin_api::OutputDecl { name_key: "fxout.alpha", kind: kt_plugin_api::OutputKind::Matte },
];

/// A channel split (fx-graph-outputs D4, D11): the picture passes on its line output; each channel is an output of
/// its own, computed only when a wire reads it. With a channel join they make "process one channel apart". The Y, Cb,
/// Cr split is the same kind of node in another space: a kind of its own, so its dots carry their own names.
pub struct Channels {
    m: Manifest,
    ycc: bool,
}

impl Channels {
    pub fn new() -> Channels {
        Channels {
            ycc: false,
            m: Manifest {
                id: "channels".into(),
                media: Media::VideoFx,
                passport: Vec::new(),
                rows: Vec::new(),
                decl: Decl {
                    video_class: Some(VideoClass::Barrier),
                    gpu: Gpu::Barrier,
                    outputs: CHANNEL_OUTPUTS,
                    ..Decl::default()
                },
                ui: UiDecl { name: "Channel split", category_key: "fxreg.cat.color", keywords_key: "fxreg.kw.channels", ..UiDecl::default() },
            },
        }
    }

    /// The Y, Cb, Cr split (BT.709, full range).
    pub fn ycc() -> Channels {
        let mut c = Channels::new();
        c.ycc = true;
        c.m.id = "channels_ycc".into();
        c.m.decl.outputs = YCC_OUTPUTS;
        c.m.ui = UiDecl { name: "Y/Cb/Cr split", category_key: "fxreg.cat.color", keywords_key: "fxreg.kw.channels_ycc", ..UiDecl::default() };
        c
    }
}

impl Default for Channels {
    fn default() -> Channels {
        Channels::new()
    }
}

impl Plugin for Channels {
    // a picture of its parameters only: no kernel reads the position (cached-final-render D2, t3335)
    fn reads_time(&self) -> bool {
        false
    }
    fn manifest(&self) -> &Manifest {
        &self.m
    }
    fn barrier(&self) -> Option<&dyn BarrierKernel> {
        Some(self)
    }
}

impl BarrierKernel for Channels {
    fn shaders(&self) -> &'static [&'static str] {
        &[include_str!("channels_out.wgsl")]
    }

    fn pass_names(&self) -> &'static [&'static str] {
        &["channel"]
    }

    /// One pass per channel a wire reads; the line output is the picture as it came (no pass).
    fn gpu(&self, _k: &Cooked, g: &GpuCtx, out: &mut Vec<Node>) {
        for k in 1..=CHANNEL_OUTPUTS.len() as u8 {
            if g.outputs & (1 << (k - 1)) != 0 {
                let u = [u32::from(k - 1), u32::from(self.ycc), 0, 0, 0, 0, 0, 0];
                out.push(Node::Out { out: k, shader: 0, inputs: [Slot::Prev, Slot::None, Slot::None], u, f: [0.0; 8] });
            }
        }
    }
}

/// A channel join (fx-graph-outputs D11): the main input gives the red channel, its further inputs the green, the
/// blue and the alpha — each read from its red, as a split's grey picture holds it; an unwired colour is 0, an
/// unwired alpha opaque. A split joined back is the picture byte for byte (t4307b). The Y, Cb, Cr join takes luma on
/// its main input; an unwired Cb or Cr is 128, no colour.
pub struct ChannelsMerge {
    m: Manifest,
    ycc: bool,
}

impl ChannelsMerge {
    pub fn new() -> ChannelsMerge {
        ChannelsMerge {
            ycc: false,
            m: Manifest {
                id: "channels_merge".into(),
                media: Media::VideoFx,
                passport: Vec::new(),
                rows: Vec::new(),
                decl: Decl {
                    video_class: Some(VideoClass::Barrier),
                    gpu: Gpu::Barrier,
                    alpha: AlphaRel::Produces,
                    inputs: &["fxout.green", "fxout.blue", "fxout.alpha"],
                    main_input: Some("fxout.red"),
                    ..Decl::default()
                },
                ui: UiDecl { name: "Channel join", category_key: "fxreg.cat.color", keywords_key: "fxreg.kw.channels_merge", ..UiDecl::default() },
            },
        }
    }

    /// The Y, Cb, Cr join (BT.709, full range).
    pub fn ycc() -> ChannelsMerge {
        let mut c = ChannelsMerge::new();
        c.ycc = true;
        c.m.id = "channels_ycc_merge".into();
        c.m.decl.inputs = &["fxout.cb", "fxout.cr", "fxout.alpha"];
        c.m.decl.main_input = Some("fxout.luma");
        c.m.ui = UiDecl { name: "Y/Cb/Cr join", category_key: "fxreg.cat.color", keywords_key: "fxreg.kw.channels_ycc_merge", ..UiDecl::default() };
        c
    }
}

impl Default for ChannelsMerge {
    fn default() -> ChannelsMerge {
        ChannelsMerge::new()
    }
}

impl Plugin for ChannelsMerge {
    // a picture of its parameters only: no kernel reads the position (cached-final-render D2, t3335)
    fn reads_time(&self) -> bool {
        false
    }
    fn manifest(&self) -> &Manifest {
        &self.m
    }
    fn barrier(&self) -> Option<&dyn BarrierKernel> {
        Some(self)
    }
}

impl BarrierKernel for ChannelsMerge {
    fn shaders(&self) -> &'static [&'static str] {
        &[include_str!("channels_join.wgsl"), include_str!("channels_alpha.wgsl")]
    }

    fn pass_names(&self) -> &'static [&'static str] {
        &["join", "alpha"]
    }

    /// The colours in one pass, the alpha in a second when it is wired.
    fn gpu(&self, _k: &Cooked, g: &GpuCtx, out: &mut Vec<Node>) {
        let wired = |k: u8| g.inputs & (1 << k) != 0;
        let pick = |k: u8| if wired(k) { Slot::In(k) } else { Slot::None };
        let u = [u32::from(wired(0)), u32::from(wired(1)), u32::from(self.ycc), 0, 0, 0, 0, 0];
        out.push(Node::Pass { shader: 0, inputs: [Slot::Prev, pick(0), pick(1)], u, f: [0.0; 8] });
        if wired(2) {
            out.push(Node::Pass { shader: 1, inputs: [Slot::Prev, Slot::In(2), Slot::None], u: [0; 8], f: [0.0; 8] });
        }
    }
}

// ---------------------------------------------------------------------------
// color_curves (F-CLR-002, wave W9): the nine curve rows, ONE pass over ONE table
// ---------------------------------------------------------------------------

/// The variants (R.54; design D4): named looks on the `luma` row — a curve is set like any value
/// (`UiVariant.curves`), a variant may set one.
const S_CURVE: &[[f64; 2]] = &[[0.0, 0.0], [0.25, 0.2], [0.75, 0.8], [1.0, 1.0]];
const BRIGHTER_MIDTONES: &[[f64; 2]] = &[[0.0, 0.0], [0.5, 0.58], [1.0, 1.0]];
const FADED_CURVE: &[[f64; 2]] = &[[0.0, 0.06], [1.0, 0.94]];
const COLOR_CURVES_VARIANTS: &[UiVariant] = &[
    UiVariant { name_key: "fxreg.var.s_curve", sets: &[], curves: &[("luma", S_CURVE)] },
    UiVariant { name_key: "fxreg.var.brighter_midtones", sets: &[], curves: &[("luma", BRIGHTER_MIDTONES)] },
    UiVariant { name_key: "fxreg.var.faded", sets: &[], curves: &[("luma", FADED_CURVE)] },
];

/// RGB/Luma curves and curves by attribute (color-curves D4). The tone curves are four lookups and
/// one integer scale (byte-exact by construction); the attribute stage runs in f32 behind a gate
/// and is skipped while the five rows are at rest. The 8-bit table's row layout is the design D4's:
/// 0..=255 the four tone maps by the input code, 256..=511 the hue functions by the hue (the A
/// channel the Luma→Sat factor, read at the integer luma), 512..=767 the Sat→Sat factor by the
/// saturation. The DEEP form (B.1): table 0 the four tone maps over the encoded extended range
/// (4096 rows, two-row interpolation), table 1 the attribute rows, the pass its own
/// (`color_curves_deep.wgsl`) — the highlight follows the curve past white.
pub struct ColorCurves {
    m: Manifest,
}

/// The curve rows and their end shapes (design D3/D4): the four tone rows slide along `x` with the
/// black and the white at `y` 0 and 1; `hue_hue` is on the ring; the four attribute rows stand at
/// `x` 0 and 1 with a free `y`, the neutral the line `y = 0.5` (a factor `2y`).
const TONE_ROWS: [&str; 4] = ["luma", "red", "green", "blue"];
const HUE_ROW: &str = "hue_hue";
const ATTR_ROWS: [&str; 4] = ["hue_sat", "hue_lum", "lum_sat", "sat_sat"];

impl ColorCurves {
    pub fn new() -> ColorCurves {
        let rows: &[(&str, bool)] = &[
            ("luma", false),
            ("red", false),
            ("green", false),
            ("blue", false),
            ("hue_hue", true),
            ("hue_sat", false),
            ("hue_lum", false),
            ("lum_sat", false),
            ("sat_sat", false),
        ];
        let passport: Vec<ParamSpec> = rows.iter().map(|(n, c)| ParamSpec::curve_row(n, *c)).collect();
        let decls = passport.iter().map(|_| RowDecl { store: Store::Ref(kt_plugin_api::RowRole::Curve), omit_default: true }).collect();
        ColorCurves {
            m: Manifest {
                id: "color_curves".into(),
                media: Media::VideoFx,
                passport,
                rows: decls,
                decl: Decl {
                    video_class: Some(VideoClass::Barrier),
                    gpu: Gpu::Barrier,
                    tables: 2,
                    // the tone maps run over the ENCODED EXTENDED range in a 16-bit chain — the
                    // deep form of section B (color-curves B.1, the numbers measured into the
                    // design's D4): the highlight a lifted luma pushes past white follows the
                    // curve instead of the island's clip
                    extended: true,
                    ..Decl::default()
                },
                ui: UiDecl { name: "Color Curves", category_key: "fxreg.cat.color", keywords_key: "fxreg.kw.color_curves", variants: COLOR_CURVES_VARIANTS, ..UiDecl::default() },
            },
        }
    }

    /// The row's points: the slot's stored ones, or the shape's neutral (only the kernel knows
    /// which of its rows are tone and which attribute).
    fn pts<'a>(curves: &'a dyn Fn(&str) -> Option<Vec<[f64; 2]>>, name: &str, shape: kt_plugin_api::curve::CurveShape) -> Vec<[f64; 2]> {
        curves(name).unwrap_or_else(|| shape.neutral())
    }

    /// A tone curve's code at `c`: the curve at `c/255`, rounded back to a code.
    fn tone_code(curves: CurveRowFn<'_>, name: &str, c: usize) -> f32 {
        let y = kt_plugin_api::curve::curve_at(
            kt_plugin_api::curve::CurveShape::Tone,
            &Self::pts(curves, name, kt_plugin_api::curve::CurveShape::Tone),
            c as f64 / 255.0,
        );
        (y * 255.0).round() as f32
    }

    /// An attribute curve's factor `2y` at `x`, clamped.
    fn factor(curves: CurveRowFn<'_>, name: &str, x: f64) -> f32 {
        (2.0 * kt_plugin_api::curve::curve_at(kt_plugin_api::curve::CurveShape::Attribute, &Self::pts(curves, name, kt_plugin_api::curve::CurveShape::Attribute), x))
            .clamp(0.0, 2.0) as f32
    }
}

impl Default for ColorCurves {
    fn default() -> ColorCurves {
        ColorCurves::new()
    }
}

/// The slot's curve rows, by name (the host packs them; color-curves D2).
type CurveRowFn<'a> = &'a dyn Fn(&str) -> Option<Vec<[f64; 2]>>;

impl Plugin for ColorCurves {
    // a picture of its parameters only: no kernel reads the position (cached-final-render D2, t3335)
    fn reads_time(&self) -> bool {
        false
    }
    fn manifest(&self) -> &Manifest {
        &self.m
    }
    fn barrier(&self) -> Option<&dyn BarrierKernel> {
        Some(self)
    }
}

impl BarrierKernel for ColorCurves {
    fn shaders(&self) -> &'static [&'static str] {
        &[include_str!("color_curves.wgsl")]
    }

    /// The DEEP pass (color-curves B.1): the same two stages on the encoded edges — the tone
    /// maps read by the two-row interpolation over the 4096-row table, the attribute stage on
    /// the linear light (the numbers measured into the design's D4).
    fn deep_shaders(&self) -> &'static [&'static str] {
        &[include_str!("color_curves_deep.wgsl")]
    }

    fn pass_names(&self) -> &'static [&'static str] {
        &["curves"]
    }

    /// One pass: the picture and the tables — table 0 the tone maps, table 1 the attribute rows
    /// (B.1's `Decl.tables` 2; both bind, the 8-bit pass reads only table 0 as before).
    /// `u0.z` — the attribute stage's gate: 1 while any of the five rows is set, so a project
    /// without them is byte-exact.
    fn gpu_values_curves(&self, _values: &[f64], curves: kt_plugin_api::barrier::CurveRead<'_>, g: &GpuCtx, out: &mut Vec<Node>) {
        let gate = u32::from(ATTR_ROWS.iter().chain(std::iter::once(&HUE_ROW)).any(|n| curves(n).is_some()));
        out.push(Node::Pass {
            shader: 0,
            inputs: [Slot::Src, Slot::Table(0), Slot::Table(1)],
            u: [g.w, g.h, gate, 0, 0, 0, 0, 0],
            f: [0.0; 8],
        });
    }

    /// The tables in f64 over the frozen math (design D4); a pure function of the rows and the
    /// plan's precision. Table 0 in the 8-bit form is today's 768 rows bit for bit; in the deep
    /// form the 4096 tone rows over the encoded extended range. Table 1 — the attribute rows of
    /// both forms.
    fn table(&self, i: u8, _values: &[f64], curves: kt_plugin_api::barrier::CurveRead<'_>, cx: &GpuCtx) -> Vec<[f32; 4]> {
        match (i, cx.deep) {
            (0, false) => {
                let mut rows = vec![[0.0f32; 4]; 768];
                // the tone maps, by the input code; the identity at the defaults by construction
                for c in 0..256usize {
                    rows[c] = [
                        Self::tone_code(curves, TONE_ROWS[1], c),
                        Self::tone_code(curves, TONE_ROWS[2], c),
                        Self::tone_code(curves, TONE_ROWS[3], c),
                        Self::tone_code(curves, TONE_ROWS[0], c),
                    ];
                }
                rows[256..].copy_from_slice(&Self::attr_rows(curves));
                rows
            }
            (0, true) => {
                // THE DEEP TONE MAPS (design D4): the rows' points and white-end slopes once,
                // then the 4096 rows at 1/4-code steps — to white the curve's own value
                // (unrounded), past it the slope continued in linear light; the identity's rows
                // are collinear, its reads EXACT and the neutral whole by construction
                let maps: Vec<(Vec<[f64; 2]>, f64)> = TONE_ROWS
                    .iter()
                    .map(|n| {
                        let pts = Self::pts(curves, n, kt_plugin_api::curve::CurveShape::Tone);
                        let s = Self::white_slope(&pts);
                        (pts, s)
                    })
                    .collect();
                let mut rows = vec![[0.0f32; 4]; kt_plugin_api::barrier::MAX_TABLE];
                for (r, row) in rows.iter_mut().enumerate() {
                    let e = r as f64 / 4.0;
                    let ch = |k: usize| -> f32 {
                        let (pts, s) = &maps[k];
                        if e <= 255.0 {
                            (kt_plugin_api::curve::curve_at(kt_plugin_api::curve::CurveShape::Tone, pts, e / 255.0) * 255.0) as f32
                        } else {
                            ((1.0 + s * ((e / 255.0).powf(2.4) - 1.0)).powf(1.0 / 2.4) * 255.0) as f32
                        }
                    };
                    // the channels are red, green, blue, luma — TONE_ROWS stands [luma, red, green, blue]
                    *row = [ch(1), ch(2), ch(3), ch(0)];
                }
                rows
            }
            (_, _) => Self::attr_rows(curves),
        }
    }
}

impl ColorCurves {
    /// The attribute rows of table 1 (and rows 256..768 of the 8-bit table): the hue rows
    /// `[hue_hue, hue_sat, hue_lum, lum_sat]` by the hue, the Sat→Sat factor by the saturation.
    fn attr_rows(curves: CurveRowFn<'_>) -> Vec<[f32; 4]> {
        use kt_plugin_api::curve::{curve_at, CurveShape};
        let mut rows = vec![[0.0f32; 4]; 512];
        // the hue functions, by the hue; the A channel the Luma→Sat factor (read at the luma)
        for hi in 0..256usize {
            let h = hi as f64 / 255.0;
            let shift = curve_at(CurveShape::Ring, &Self::pts(curves, HUE_ROW, CurveShape::Ring), h) - 0.5;
            rows[hi] = [
                (shift.clamp(-0.5, 0.5)) as f32,
                Self::factor(curves, ATTR_ROWS[0], h),
                Self::factor(curves, ATTR_ROWS[1], h),
                Self::factor(curves, ATTR_ROWS[2], h),
            ];
        }
        // the Sat→Sat factor, by the saturation
        for si in 0..256usize {
            rows[256 + si] = [Self::factor(curves, ATTR_ROWS[3], si as f64 / 255.0), 0.0, 0.0, 0.0];
        }
        rows
    }

    /// The white-end slope of a tone curve (design D4, B.1): the last segment's slope when the
    /// white point stands at `x = 1` — the Hermite's end tangent IS that secant — and `0` when
    /// it stands before, the curve holding `1.0` from the white point on. The identity gives 1:
    /// the highlights pass whole at the defaults.
    fn white_slope(pts: &[[f64; 2]]) -> f64 {
        let n = pts.len();
        if n >= 2 && pts[n - 1][0] >= 1.0 {
            (1.0 - pts[n - 2][1]) / (1.0 - pts[n - 2][0])
        } else {
            0.0
        }
    }
}
