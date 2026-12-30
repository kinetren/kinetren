//! The plugin interface of Kinetren (change plugin-api-stage1): the parameter PASSPORT every
//! effect, transition and generator describes itself with, and — from stage 2 on — the manifest,
//! the kernel traits and the registry.
//!
//! This crate is LOW on purpose (design D1): it depends on kt-time and serde only, so a plugin
//! crate does not depend on kt-model and an edit of one effect does not cascade through the core.
//! kt-model re-exports everything here under its former names.

pub mod audio_codec;
pub mod audio_series;
pub mod barrier;
pub mod compute;
pub mod curve;
pub mod cpu;
pub mod curves;
pub mod dsp;
pub mod f16;
pub mod generator;
pub mod geo;
pub mod math;
pub mod pixfont;
pub mod stream;
pub mod trans;

use serde::{Deserialize, Serialize};

/// The address of a media item in the project (moved here with `ParamValue::Media`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct MediaId(pub u64);

/// The common interface “numeric parameters with specs”. Both effects and
/// kinds of transitions implement it — therefore their field UI is ONE (requirement
/// R.33 item 1: “their control should be unified like the fx-chain”), and any
/// new carrier of parameters gets a ready grid of fields for free.
/// The passport of a FLAG — a parameter that has no range (R.53, item 414).
///
/// Numbers are described by `ParamSpec`, and “yes/no” is not a number: it cannot be dragged
/// by a slider and cannot be automated by a curve. Before this item such
/// fields were drawn as hand-written rows in each window — and for exactly that reason
/// they were forgotten: the 1 kHz tone of SMPTE and the color mode of the noise existed in
/// the format, but there was NOTHING with which to turn them on (class t252 “orphaned feature”).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FlagSpec {
    /// The name of the field, snake_case — it is also the key in the file.
    pub name: &'static str,
    pub default: bool,
}

/// Who owns the parameter (R.53, item 414). One and the same NAME means something different for
/// different carriers: `size` — grain in the Noise effect and the FONT SIZE of a title,
/// `amount` — strength for half a dozen effects. A global map “name → label” lied about this:
/// the title’s font size was labeled “Grain:”.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParamScope {
    Fx,
    Generator,
    /// A shape mask's rows (shape-masks): `feather`, `v3.x` — labels of their own.
    Mask,
}

pub trait HasParams {
    /// The passport of properties. Borrowed from `self` (rather than `&'static`), because
    /// for dynamic owners — the public parameter of a composition and
    /// a plugin — it is built at runtime (R.59, item 466).
    fn param_specs(&self) -> &[ParamSpec];
    fn get_param(&self, name: &str) -> Option<f64>;
    fn set_param(&mut self, name: &str, v: f64) -> bool;

    /// Reading by the INDEX of the passport row. The default is through the name (slow,
    /// but correct for any owner); the built-in kinds generate direct
    /// access by a macro.
    fn get_param_idx(&self, idx: usize) -> Option<f64> {
        let name = self.param_specs().get(idx)?.name.clone();
        self.get_param(&name)
    }
    fn set_param_idx(&mut self, idx: usize, v: f64) -> bool {
        let Some(name) = self.param_specs().get(idx).map(|s| s.name.clone()) else {
            return false;
        };
        self.set_param(&name, v)
    }

    /// Whose parameters these are — the label is looked up first in its own area
    /// (R.53, item 414).
    fn params_scope(&self) -> ParamScope {
        ParamScope::Fx
    }

    /// The flags of the kind (R.53, item 414). Empty — there are none; then the window draws
    /// not a single checkbox, and this is legitimate.
    fn flag_specs(&self) -> &'static [FlagSpec] {
        &[]
    }
    fn get_flag(&self, _name: &str) -> Option<bool> {
        None
    }
    fn set_flag(&mut self, _name: &str, _v: bool) -> bool {
        false
    }

    /// The spec of a parameter by name (an orphaned curve is visible at once).
    fn param_spec(&self, name: &str) -> Option<&ParamSpec> {
        self.param_specs().iter().find(|s| s.name == name)
    }

    /// Index of a row by name — a door from the named world (file, UI) into the
    /// index one (the compiled automation plan).
    fn param_idx(&self, name: &str) -> Option<usize> {
        self.param_specs().iter().position(|s| s.name == name)
    }

    /// Properties that are NOT among the numeric rows and flags: text, choice,
    /// a reference to media. Empty for the vast majority of owners —
    /// only the one who has them declares them (a title — its own text and
    /// the font family).
    fn extra_specs(&self) -> Vec<ParamSpec> {
        Vec::new()
    }

    /// Color groups are DERIVED from the passport (R.59, stage 3), rather than
    /// declared: a manual list would be a second source of the same fact.
    fn color_groups(&self) -> Vec<ColorGroup> {
        derive_color_groups(self.param_specs())
    }

    /// The type of a property by name. `None` — the owner has no such property,
    /// and this is exactly what validation uses to catch a publication pointing at a vanished target.
    fn value_type(&self, name: &str) -> Option<ParamType> {
        if self.color_groups().iter().any(|g| g.stem == name) {
            return Some(ParamType::Color);
        }
        if let Some(s) = self.param_spec(name) {
            return Some(s.ty.clone());
        }
        if self.flag_specs().iter().any(|f| f.name == name) {
            return Some(ParamType::Flag);
        }
        self.extra_specs().into_iter().find(|s| s.name == name).map(|s| s.ty)
    }

    /// The PASSPORT of a property by name — a mirror of `value_type` (R.60).
    ///
    /// The single source of limits, step and default for the publication and
    /// for the consumer’s window. There will be no copy of the passport in the publication, for the same
    /// reason that the value of the template is not stored: it would
    /// diverge from the target at the first edit inside the reel. The order
    /// of the branches must coincide with `value_type` — they would diverge, and for color
    /// the passport would come from the component while the type would come from the group.
    fn value_spec(&self, name: &str) -> Option<ParamSpec> {
        if self.color_groups().iter().any(|g| g.stem == name) {
            // the limits of color are taken from the component `_r`: it is the storage scale
            // (Rgb8), not an invention of the interface
            let comp = self.param_spec(&format!("{name}_r")).cloned();
            return Some(ParamSpec {
                name: std::borrow::Cow::Owned(name.to_string()),
                ty: ParamType::Color,
                min: comp.as_ref().map_or(0.0, |s| s.min),
                max: comp.as_ref().map_or(255.0, |s| s.max),
                default: comp.as_ref().map_or(0.0, |s| s.default),
                step: comp.as_ref().map_or(1.0, |s| s.step),
                unit: ParamUnit::Rgb8,
                kind: comp.as_ref().map_or(ParamKind::Smooth, |s| s.kind),
                label: std::borrow::Cow::Borrowed(""),
            });
        }
        if let Some(s) = self.param_spec(name) {
            return Some(s.clone());
        }
        if let Some(f) = self.flag_specs().iter().find(|f| f.name == name) {
            return Some(ParamSpec {
                name: std::borrow::Cow::Borrowed(f.name),
                ty: ParamType::Flag,
                min: 0.0,
                max: 1.0,
                default: f.default as u8 as f64,
                step: 1.0,
                unit: ParamUnit::None,
                kind: ParamKind::Structural,
                label: std::borrow::Cow::Borrowed(""),
            });
        }
        self.extra_specs().into_iter().find(|s| s.name == name)
    }

    /// TYPED reading. The default splits the name over three existing paths
    /// (number, flag, color components); owners with text and
    /// choice override it.
    fn get_value(&self, name: &str) -> Option<ParamValue> {
        default_get_value(self, name)
    }

    /// TYPED writing. Returns false if there is no such property or the type is wrong:
    /// a silent substitution of the type would be corruption.
    fn set_value(&mut self, name: &str, v: &ParamValue) -> bool {
        default_set_value(self, name, v)
    }
}

/// The body of the default `HasParams::get_value` as a FREE function: overriding
/// the method, the owner must be able to call the default, and from an overridden
/// trait method it is unavailable.
pub fn default_get_value<T: HasParams + ?Sized>(o: &T, name: &str) -> Option<ParamValue> {
    if let Some(g) = o.color_groups().into_iter().find(|g| g.stem == name) {
        let ch = |sfx: &str| {
            o.get_param(&format!("{name}_{sfx}")).unwrap_or(0.0).round().clamp(0.0, 255.0) as u8
        };
        let a = if g.alpha { ch("a") } else { 255 };
        return Some(ParamValue::Color([ch("r"), ch("g"), ch("b"), a]));
    }
    if o.param_spec(name).is_some() {
        return o.get_param(name).map(ParamValue::Num);
    }
    if o.flag_specs().iter().any(|f| f.name == name) {
        return o.get_flag(name).map(ParamValue::Flag);
    }
    None
}

/// The body of the default `HasParams::set_value`.
pub fn default_set_value<T: HasParams + ?Sized>(o: &mut T, name: &str, v: &ParamValue) -> bool {
    match v {
        ParamValue::Color(rgba) => {
            let Some(g) = o.color_groups().into_iter().find(|g| g.stem == name) else {
                return false;
            };
            let mut ok = true;
            for (i, sfx) in ["r", "g", "b"].iter().enumerate() {
                ok &= o.set_param(&format!("{name}_{sfx}"), rgba[i] as f64);
            }
            if g.alpha {
                ok &= o.set_param(&format!("{name}_a"), rgba[3] as f64);
            }
            ok
        }
        ParamValue::Num(x) => o.param_spec(name).is_some() && o.set_param(name, *x),
        ParamValue::Flag(b) => o.set_flag(name, *b),
        _ => false,
    }
}

/// The spec of a text property (the passport is built at runtime — R.59).
pub fn text_spec(name: &'static str, multiline: bool) -> ParamSpec {
    ParamSpec {
        name: std::borrow::Cow::Borrowed(name),
        ty: ParamType::Text { multiline },
        min: 0.0,
        max: 0.0,
        default: 0.0,
        step: 0.0,
        unit: ParamUnit::None,
        kind: ParamKind::Smooth,
        label: std::borrow::Cow::Borrowed(""),
    }
}

/// The spec of a choice property; the variants are KEYS, not numbers.
pub fn choice_spec(name: &'static str, variants: &'static [&'static str]) -> ParamSpec {
    ParamSpec {
        name: std::borrow::Cow::Borrowed(name),
        ty: ParamType::Choice { variants: std::borrow::Cow::Borrowed(variants) },
        min: 0.0,
        max: 0.0,
        default: 0.0,
        step: 0.0,
        unit: ParamUnit::None,
        kind: ParamKind::Smooth,
        label: std::borrow::Cow::Borrowed(""),
    }
}

/// How the parameter behaves under automation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParamKind {
    /// Changes smoothly on the fly — automatable.
    Smooth,
    /// A change rebuilds the DSP state (the delay line geometry) — it is not
    /// automatable, can be changed by hand.
    Structural,
}

/// Unit of measure — for the label and the UI step (the label translation lives
/// in the kt-app catalogs: kt-model knows nothing about the interface language).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParamUnit {
    None,
    Db,
    /// Fraction 0..1.
    Norm,
    /// Multiplier (speed, zoom).
    Ratio,
    Px,
    Deg,
    Ms,
    /// Frequency, hertz (R.47: filters/EQ/LFO).
    Hz,
    /// Semitone (R.48: pitch).
    St,
    /// Second (R.66): key time, camera duration — window values that have a unit
    /// but no effect passport.
    Sec,
    /// Colour component 0..255.
    Rgb8,
    /// Countable number (columns, rows).
    Count,
    /// Fraction 0..1, DISPLAYED as a percentage (R.53, item 415). It is still stored and
    /// serialized as a fraction — only the display changes: “font size 0.070” says nothing
    /// to the user, “7.0 %” says everything.
    /// The conversion lives in ONE place (`widgets::param_value`).
    Percent,
    /// Micrometre (vhs-tape-simulation): head-to-tape spacing, gap length, tracking offset.
    Um,
    /// Microsecond (vhs-tape-simulation): dropout length, switching skew, time-base jitter.
    Us,
}

/// TYPE of a property (R.59, item 466). Until this round the only property was a
/// NUMBER, while everything else — flags, lists, colour (stored as a triple of numbers),
/// text, a media reference — was drawn by hand in its own window and took no part in
/// automation, copy-paste or presets.
///
/// Curves animate `Num` and `Color` (per channel); the rest changes in a
/// STEP — choices and text have no intermediate values.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(from = "ParamTypeRepr", into = "ParamTypeRepr")]
pub enum ParamType {
    #[default]
    Num,
    Flag,
    /// Colour rgba8. The channels are the owner's ordinary numeric rows
    /// (`<stem>_r/_g/_b/_a`), so a colour curve is four ordinary
    /// curves, not a new kind of key (see `color_groups`).
    Color,
    /// Choice from variants. Stored by the variant KEY, not by number:
    /// a number would shift when a variant is inserted in the middle, while our keys
    /// already carry the enumerations in the file.
    Choice {
        variants: std::borrow::Cow<'static, [&'static str]>,
    },
    Text {
        multiline: bool,
    },
    Media,
    /// A reference to a model object (D11.4) — a row of `Store::Ref`: drawn and edited by
    /// its ROLE in the host's own place (the track window's ducking section for the sidechain
    /// key), never in the numeric grid, never automated.
    Ref,
    /// A value-axis curve (color-curves D2): points of the unit square (`x` and `y` 0..=1),
    /// 2..=`MAX_CURVE_POINTS`, sorted by `x`, interpolated by the model (a monotone cubic; on the
    /// ring when `cyclic`). Not a number: never in the numeric grid, never automated (as `Ref`);
    /// a kernel reads it whole. The slot keeps the points under the row's name; the row's place
    /// in `values` is unused (`Store::Ref`, 0.0).
    Curve { cyclic: bool },
}

/// The most points a curve row carries (color-curves, the `plugins` delta: 2..=32).
pub const MAX_CURVE_POINTS: usize = 32;

impl ParamType {
    /// Whether a curve can be attached. Step types cannot have one: there is no half
    /// between “Left” and “Right”.
    pub fn curvable(&self) -> bool {
        matches!(self, ParamType::Num | ParamType::Color)
    }

    /// The list of `Choice` variants DOES NOT GO TO THE FILE (R.59, stage 3): it
    /// belongs to the TARGET and is read from it live — for the same reason
    /// a template value is not stored. A saved copy would silently drift from the target
    /// as soon as a menu item is added.
    ///
    /// Likewise, this is the same TYPE regardless of the set of variants of `Choice`.
    ///
    /// Publication remembers the target's type, and the variant list of the target may grow
    /// with a new build — if we compared with `==`, publication would die
    /// from adding an item to the menu.
    pub fn same_family(&self, other: &ParamType) -> bool {
        std::mem::discriminant(self) == std::mem::discriminant(other)
    }
}

/// Representation of `ParamType` in the file: only the FAMILY.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "k", rename_all = "snake_case")]
enum ParamTypeRepr {
    Num,
    Flag,
    Color,
    Choice,
    Text {
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        multiline: bool,
    },
    Media,
    Ref,
    /// Only the FAMILY goes to the file (the same rule as `Choice`'s list above): `cyclic` is the
    /// installed passport's, and a publication remembers the type by family alone.
    Curve,
}

impl From<ParamTypeRepr> for ParamType {
    fn from(r: ParamTypeRepr) -> ParamType {
        match r {
            ParamTypeRepr::Num => ParamType::Num,
            ParamTypeRepr::Flag => ParamType::Flag,
            ParamTypeRepr::Color => ParamType::Color,
            ParamTypeRepr::Choice => {
                ParamType::Choice { variants: std::borrow::Cow::Borrowed(&[]) }
            }
            ParamTypeRepr::Text { multiline } => ParamType::Text { multiline },
            ParamTypeRepr::Media => ParamType::Media,
            ParamTypeRepr::Ref => ParamType::Ref,
            ParamTypeRepr::Curve => ParamType::Curve { cyclic: false },
        }
    }
}

impl From<ParamType> for ParamTypeRepr {
    fn from(t: ParamType) -> ParamTypeRepr {
        match t {
            ParamType::Num => ParamTypeRepr::Num,
            ParamType::Flag => ParamTypeRepr::Flag,
            ParamType::Color => ParamTypeRepr::Color,
            ParamType::Choice { .. } => ParamTypeRepr::Choice,
            ParamType::Text { multiline } => ParamTypeRepr::Text { multiline },
            ParamType::Media => ParamTypeRepr::Media,
            ParamType::Ref => ParamTypeRepr::Ref,
            ParamType::Curve { .. } => ParamTypeRepr::Curve,
        }
    }
}

/// VALUE of a property (R.59, stage 3).
///
/// Until this round the only value was a number: a flag, a choice, a colour (stored
/// as a triple of numbers), text and a media reference were drawn by hand in their own
/// windows and were not properties. A public parameter of a composition must be able
/// to carry any of the six kinds — otherwise a “release title” or a “logo” could not be
/// expressed at all.
///
/// The serde tags are STABLE: the value goes into the file (an override on the instance),
/// and renaming a variant would break other people's projects.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "t", content = "v", rename_all = "snake_case")]
pub enum ParamValue {
    Num(f64),
    Text(String),
    /// rgba8. The channels in the target are ordinary numeric rows `<stem>_r/_g/_b/_a`.
    Color([u8; 4]),
    Flag(bool),
    /// KEY of a variant, not a number: a number would shift when a variant is inserted
    /// in the middle.
    Choice(String),
    Media(MediaId),
    /// A curve row's value (color-curves D2): the points of the unit square in order. A publication's
    /// override of a curve row carries it; a slot keeps its points in `extra`, not in a `ParamValue`.
    Curve(Vec<[f64; 2]>),
}

impl ParamValue {
    pub fn ty(&self) -> ParamType {
        match self {
            ParamValue::Num(_) => ParamType::Num,
            ParamValue::Text(_) => ParamType::Text { multiline: false },
            ParamValue::Color(_) => ParamType::Color,
            ParamValue::Flag(_) => ParamType::Flag,
            ParamValue::Choice(_) => {
                ParamType::Choice { variants: std::borrow::Cow::Borrowed(&[]) }
            }
            ParamValue::Media(_) => ParamType::Media,
            ParamValue::Curve(_) => ParamType::Curve { cyclic: false },
        }
    }

    pub fn as_num(&self) -> Option<f64> {
        match self {
            ParamValue::Num(v) => Some(*v),
            _ => None,
        }
    }

    pub fn as_media(&self) -> Option<MediaId> {
        match self {
            ParamValue::Media(m) => Some(*m),
            _ => None,
        }
    }
}

/// A colour property DERIVED from the owner's numeric rows (R.59).
///
/// A colour is not declared as a separate row and does not go into the format: all 69
/// components are already named `<stem>_{r,g,b}` with unit `Rgb8`, and the group
/// is derived from them. So hand-written colour lists in the interface are a second
/// source of the same fact, and they are removed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ColorGroup {
    /// Name base: `color`, `a`, `tl`, `tint`, …
    pub stem: String,
    /// Whether the group has a fourth component `<stem>_a`.
    pub alpha: bool,
}

/// Derive colour groups from the passport. A row `<stem>_r` with unit `Rgb8`
/// and a `_g`/`_b` pair next to it is a colour; `_a` adds alpha.
pub fn derive_color_groups(specs: &[ParamSpec]) -> Vec<ColorGroup> {
    let has = |n: &str| specs.iter().any(|s| s.name == n && s.unit == ParamUnit::Rgb8);
    let mut out = Vec::new();
    for s in specs {
        if s.unit != ParamUnit::Rgb8 {
            continue;
        }
        let Some(stem) = s.name.strip_suffix("_r") else { continue };
        if !has(&format!("{stem}_g")) || !has(&format!("{stem}_b")) {
            continue;
        }
        out.push(ColorGroup { stem: stem.to_string(), alpha: has(&format!("{stem}_a")) });
    }
    out
}

/// Property name: for built-in kinds — a static string from the declaration;
/// for public composition parameters and for plugins — text invented by the
/// AUTHOR at runtime (R.59).
pub type ParamName = std::borrow::Cow<'static, str>;

/// Description of one effect parameter.
///
/// `Copy` was removed in R.59: the name became `Cow` — the passport must be built at
/// RUNTIME, otherwise neither a public composition parameter (the author invents its name
/// and renames it) nor a plugin (its passport is known only when loaded) could be expressed.
/// All places read the spec by reference.
#[derive(Debug, Clone, PartialEq)]
pub struct ParamSpec {
    /// Field name in snake_case — also the key in the file and in `ParamCurve.param`.
    pub name: ParamName,
    /// Value type. For built-in rows — `Num` (declared by the macro).
    pub ty: ParamType,
    pub min: f64,
    pub max: f64,
    pub default: f64,
    /// Step for the wheel/drag in the UI.
    pub step: f64,
    pub unit: ParamUnit,
    pub kind: ParamKind,
    /// Ready-made label. EMPTY for built-ins — their label comes from the translation
    /// catalog by name; NON-EMPTY for dynamic owners, whose name a person invented and
    /// which cannot be in the catalog.
    pub label: ParamName,
}

impl ParamSpec {
    /// A plugin passport's CHOICE row (stage 3): the value is the variant's index (0..len), the
    /// file holds its key (`Store::Choice`); structural, so no curve and no slider — the window
    /// draws the kind's own combo.
    pub fn choice_row(name: &'static str, keys: &'static [&'static str], default: usize) -> ParamSpec {
        ParamSpec {
            min: 0.0,
            max: keys.len().saturating_sub(1) as f64,
            default: default as f64,
            step: 1.0,
            kind: ParamKind::Structural,
            ..choice_spec(name, keys)
        }
    }

    /// A plugin passport's REFERENCE row (D11.4, `Store::Ref`): the referenced object's
    /// id number, 0 — none. The kernel never reads it as an address; the host routes it by role.
    pub fn ref_row(name: &'static str) -> ParamSpec {
        ParamSpec {
            name: std::borrow::Cow::Borrowed(name),
            ty: ParamType::Ref,
            min: 0.0,
            // model ids are u64 counters from 1; an f64 holds them exactly up to 2^53
            max: 9_007_199_254_740_992.0,
            default: 0.0,
            step: 1.0,
            unit: ParamUnit::None,
            kind: ParamKind::Structural,
            label: std::borrow::Cow::Borrowed(""),
        }
    }

    /// A plugin passport's CURVE row (color-curves D2): the points live in the slot's `extra`
    /// under the row's name, the row's place in `values` is unused — the file form must say
    /// `Store::Ref` (the registry refuses otherwise, `RowRole::Curve` routes nothing).
    pub fn curve_row(name: &'static str, cyclic: bool) -> ParamSpec {
        ParamSpec {
            name: std::borrow::Cow::Borrowed(name),
            ty: ParamType::Curve { cyclic },
            min: 0.0,
            max: 1.0,
            default: 0.0,
            step: 1.0,
            unit: ParamUnit::None,
            kind: ParamKind::Structural,
            label: std::borrow::Cow::Borrowed(""),
        }
    }

    /// A plugin passport's FLAG row (stage 3): 0/1, the file holds a `bool` (`Store::Bool`).
    pub fn flag_row(name: &'static str, default: bool) -> ParamSpec {
        ParamSpec {
            name: std::borrow::Cow::Borrowed(name),
            ty: ParamType::Flag,
            min: 0.0,
            max: 1.0,
            default: if default { 1.0 } else { 0.0 },
            step: 1.0,
            unit: ParamUnit::None,
            kind: ParamKind::Structural,
            label: std::borrow::Cow::Borrowed(""),
        }
    }

    /// Numeric spec — the shape that the macro generates and that describes all
    /// built-in rows.
    pub const fn num(
        name: &'static str,
        min: f64,
        max: f64,
        default: f64,
        step: f64,
        unit: ParamUnit,
        kind: ParamKind,
    ) -> ParamSpec {
        ParamSpec {
            name: std::borrow::Cow::Borrowed(name),
            ty: ParamType::Num,
            min,
            max,
            default,
            step,
            unit,
            kind,
            label: std::borrow::Cow::Borrowed(""),
        }
    }
}

/// Conversion of f64 to the field type of the variant.
#[macro_export]
macro_rules! fx_cast {
    (f64, $v:expr) => {
        $v
    };
    (f32, $v:expr) => {
        $v as f32
    };
    (u32, $v:expr) => {
        $v.round() as u32
    };
    (u8, $v:expr) => {
        $v.round().clamp(0.0, 255.0) as u8
    };
    (i32, $v:expr) => {
        $v.round() as i32
    };
}

/// The ONLY declaration of effect parameters: specs, reading and writing are generated from it,
/// so the three tables cannot drift apart.
/// The same parameter passport, but for a STRUCTURE (R.34 K3: the camera needs
/// specs to get into the shared field grid and the shared curve widget).
/// One declaration — specs, reading and writing with clamping.
#[macro_export]
macro_rules! params_for_struct {
    ($ty:ident { $( $field:ident : $t:ident, $lo:expr, $hi:expr, $def:expr, $step:expr, $unit:ident, $kind:ident );+ $(;)? }
     $( choice $cname:ident : $ckeys:expr, $cty:ty );* $(;)?) => {
        impl $crate::HasParams for $ty {
            fn param_specs(&self) -> &[$crate::ParamSpec] {
                const S: &[$crate::ParamSpec] = &[ $( $crate::ParamSpec::num(
                    stringify!($field), $lo, $hi, $def, $step,
                    $crate::ParamUnit::$unit, $crate::ParamKind::$kind,
                ) ),+ ];
                S
            }
            fn get_param(&self, name: &str) -> Option<f64> {
                $( if name == stringify!($field) { return Some(self.$field as f64); } )+
                None
            }
            fn set_param(&mut self, name: &str, v: f64) -> bool {
                $( if name == stringify!($field) {
                    self.$field = $crate::fx_cast!($t, v.clamp($lo, $hi));
                    return true;
                } )+
                false
            }
            fn get_param_idx(&self, idx: usize) -> Option<f64> {
                let mut i = 0usize;
                $( if idx == i { return Some(self.$field as f64); } i += 1; )+
                let _ = i;
                None
            }
            fn set_param_idx(&mut self, idx: usize, v: f64) -> bool {
                let mut i = 0usize;
                $( if idx == i {
                    self.$field = $crate::fx_cast!($t, v.clamp($lo, $hi));
                    return true;
                } i += 1; )+
                let _ = i;
                false
            }
            // Choice properties of a structure (R.63). Without them the branches are empty, and
            // behaviour is byte-for-byte the same as before: `extra_specs` returns an
            // empty vector, and the value takes the trait defaults.
            fn extra_specs(&self) -> Vec<$crate::ParamSpec> {
                vec![ $( $crate::choice_spec(stringify!($cname), $ckeys) ),* ]
            }
            fn get_value(&self, name: &str) -> Option<$crate::ParamValue> {
                $( if name == stringify!($cname) {
                    return Some($crate::ParamValue::Choice(self.$cname.tag().into()));
                } )*
                $crate::default_get_value(self, name)
            }
            fn set_value(&mut self, name: &str, v: &ParamValue) -> bool {
                $( if name == stringify!($cname) {
                    let $crate::ParamValue::Choice(key) = v else { return false };
                    let Some(x) = <$cty>::from_tag(key) else { return false };
                    self.$cname = x;
                    return true;
                } )*
                $crate::default_set_value(self, name, v)
            }
        }
    };
}

#[macro_export]
macro_rules! params_for {
    ($enum:ident, $specs:ident, $set:ident, $get:ident, $set_idx:ident, $get_idx:ident, {$(
        $variant:ident { $( $field:ident : $ty:ident, $lo:expr, $hi:expr, $def:expr, $step:expr, $unit:ident, $kind:ident );+ $(;)? }
    ),* $(,)?}) => {
        fn $specs(fx: &$enum) -> &'static [$crate::ParamSpec] {
            match fx {
                $( $enum::$variant { .. } => {
                    const S: &[$crate::ParamSpec] = &[
                        $( $crate::ParamSpec::num(
                            stringify!($field), $lo, $hi, $def, $step,
                            $crate::ParamUnit::$unit, $crate::ParamKind::$kind,
                        ) ),+
                    ];
                    S
                }, )*
                #[allow(unreachable_patterns)]
                _ => &[],
            }
        }

        /// Write by ROW INDEX (R.59): the order of rows is the declaration order, which is also
        /// the order of `param_specs()`, so the index is stable by construction.
        /// It is needed by the compiled automation plan: it does not look up a parameter
        /// by comparing strings on every
        /// frame.
        fn $set_idx(fx: &mut $enum, idx: usize, v: f64) -> bool {
            match fx {
                $( $enum::$variant { $($field,)+ .. } => {
                    let mut i = 0usize;
                    $( if idx == i {
                        *$field = $crate::fx_cast!($ty, v.clamp($lo, $hi));
                        return true;
                    } i += 1; )+
                    let _ = i;
                    false
                } )*
                #[allow(unreachable_patterns)]
                _ => false,
            }
        }

        fn $get_idx(fx: &$enum, idx: usize) -> Option<f64> {
            match fx {
                $( $enum::$variant { $($field,)+ .. } => {
                    let mut i = 0usize;
                    $( if idx == i { return Some(*$field as f64); } i += 1; )+
                    let _ = i;
                    None
                } )*
                #[allow(unreachable_patterns)]
                _ => None,
            }
        }

        /// Write by NAME. THE CLAMP LIVES HERE (R.59): until this round it sat in the
        /// wrappers `FxInstance::set_param` and `TransitionKind::set_param`, and generators had no
        /// wrapper at all — a title’s font size accepted any number from the file or from a
        /// command. Now one limit applies to all owners and to both addressing paths,
        /// named and indexed,
        /// (t642).
        fn $set(fx: &mut $enum, name: &str, v: f64) -> bool {
            match fx {
                $( $enum::$variant { $($field,)+ .. } => {
                    $( if name == stringify!($field) {
                        *$field = $crate::fx_cast!($ty, v.clamp($lo, $hi));
                        return true;
                    } )+
                    false
                } )*
                #[allow(unreachable_patterns)]
                _ => false,
            }
        }

        fn $get(fx: &$enum, name: &str) -> Option<f64> {
            match fx {
                $( $enum::$variant { $($field,)+ .. } => {
                    $( if name == stringify!($field) {
                        return Some(*$field as f64);
                    } )+
                    None
                } )*
                #[allow(unreachable_patterns)]
                _ => None,
            }
        }
    };
}

/// The passport of the kind's FLAGS — from ONE declaration, next to `params_for!`
/// (R.53, item 414). It generates specs, reading and writing: the three tables cannot drift
/// apart, and completeness (whether a bool field was forgotten) is guarded by a test that
/// checks the flags against the kind’s serde representation.
#[macro_export]
macro_rules! flags_for {
    ($enum:ident, $specs:ident, $set:ident, $get:ident, {$(
        $variant:ident { $( $field:ident : $def:expr );+ $(;)? }
    ),* $(,)?}) => {
        fn $specs(fx: &$enum) -> &'static [$crate::FlagSpec] {
            match fx {
                $( $enum::$variant { .. } => &[
                    $( $crate::FlagSpec { name: stringify!($field), default: $def } ),+
                ], )*
                #[allow(unreachable_patterns)]
                _ => &[],
            }
        }

        fn $set(fx: &mut $enum, name: &str, v: bool) -> bool {
            match fx {
                $( $enum::$variant { $($field,)+ .. } => {
                    $( if name == stringify!($field) {
                        *$field = v;
                        return true;
                    } )+
                    false
                } )*
                #[allow(unreachable_patterns)]
                _ => false,
            }
        }

        fn $get(fx: &$enum, name: &str) -> Option<bool> {
            match fx {
                $( $enum::$variant { $($field,)+ .. } => {
                    $( if name == stringify!($field) {
                        return Some(*$field);
                    } )+
                    None
                } )*
                #[allow(unreachable_patterns)]
                _ => None,
            }
        }
    };
}

// ---- the manifest, the kernels and the registry (plugin-api-stage1, D2/D4) ----------------------

/// Pre-roll at a continuity break: max(tail, 100 ms) is rendered into garbage, so the state
/// (reverb, resampler) is warmed up deterministically. ONE home (kt-fx re-exports it): the
/// registry refuses an audio look-ahead that can reach it (D4), the processor pre-rolls by it.
pub const MIN_PREROLL_FRAMES: i64 = (kt_time::AUDIO_SAMPLE_RATE as i64) / 10;

/// A plugin's id: for a built-in it is the tag the kind had in the file (D3), lower snake_case.
pub type PluginId = std::borrow::Cow<'static, str>;

/// What a plugin is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Media {
    VideoFx,
    AudioFx,
    Transition,
    Generator,
}

/// Which kind of slot a plugin fills (plugin-api-stage1, D13). An id is unique WITHIN a family, not
/// across: the generator `checker` and the transition `checker` are both the file's tag of their
/// kind, and the video effect `pixelate` will meet the transition `pixelate`. A slot knows its
/// family, so the format reader and every lookup ask for the right one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Family {
    /// An effect slot of a chain (`FxInstance`): video and audio effects share it.
    Fx,
    Transition,
    Generator,
}

impl Media {
    pub fn family(self) -> Family {
        match self {
            Media::VideoFx | Media::AudioFx => Family::Fx,
            Media::Transition => Family::Transition,
            Media::Generator => Family::Generator,
        }
    }
}

/// The planner class of a video effect (kt-fx `plan_chain`): it decides where the code runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VideoClass {
    /// A coordinate map expressed in the host's closed primitive set — fused into one pass.
    Geometry,
    /// A function of one pixel — a tap of the fused pass, or its own pass.
    PointWise,
    /// Needs the neighbourhood — a pass of its own between the series.
    Barrier,
    /// A SOURCE STAGE over a stream of frames (datamosh-codec-path, D2): the host runs its
    /// `StreamKernel` in the plan's common code on the CPU and hands both executors the result as
    /// the layer's pre-FX frame; the chain planner never sees the slot.
    Stream,
}

/// Whether the kernel may be called from several threads at once (the preview, the export and
/// the thumbnail service call video kernels concurrently).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Threads {
    Concurrent,
    Single,
}

/// The GPU side a plugin offers (D5).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Gpu {
    /// No GPU kernel (audio, and every plugin before the GPU side is assembled).
    None,
    /// A WGSL text: a point-wise plugin's `tap_<id>` function, or a barrier's fragment pass.
    Wgsl(&'static str),
    /// A geometry plugin's map, expressed in the host's closed primitive set (no WGSL).
    Primitives,
    /// A geometry plugin with a WARP step (D11.2): the host's primitives plus ONE WGSL function
    /// `warp_<id>(pt: vec2<f32>, a: vec4<f32>, b: vec4<f32>) -> vec2<f32>` — the inverse map of the
    /// normalized centered space, `a.yzw`/`b.xyzw` the step's seven cooked numbers — which the
    /// host pastes into BOTH primitive loops of the fused pass.
    Warp(&'static str),
    /// A barrier's GPU graph (plugin-api-barriers, D2): the plugin's `BarrierKernel::shaders` and the
    /// graph its `gpu` builds per frame from the host's nodes and those passes.
    Barrier,
}

/// A count of frames as a function of the parameter values (a tail, a look-ahead).
/// A tail or look-ahead formula: of the values and of the slot's own curves (pitch is neutral only
/// while no curve moves it; an echo rings while its mix or its mix curve is above zero).
pub type FramesFn = fn(&ParamValues, &dyn SlotCurves) -> i64;

/// What the host's invariants depend on — DATA, checked once at registration (D2, D4).
#[derive(Debug, Clone)]
pub struct Decl {
    /// State kept between frames / blocks.
    pub state: bool,
    pub tail: Option<FramesFn>,
    pub lookahead: Option<FramesFn>,
    /// The look-ahead window READS ACROSS THE EVENT'S EDGES (pitch-event-edges D2): the node's output
    /// at a moment is built from the input around it (a grain, an FFT frame), so at an event edge it
    /// must see the material the event was cut from, not silence. The host then feeds the chain the
    /// event's own source around its edges and cuts the result back to the event right after the
    /// last such node. `false` for a node that shapes what the event OUTPUTS (the limiter): it must
    /// not react to material that is never heard.
    pub reads_across_edges: bool,
    /// The row of an edge-reading kind that chooses what happens to the ECHO of the nodes standing
    /// before it at the event's end (pitch-tail-choice D1): its value 0 — cut with the event (the
    /// context, as `reads_across_edges` describes), non-zero — the nodes before it hear only the
    /// event's own sound and ring on past its end. `None` — always cut.
    pub echo_row: Option<&'static str>,
    pub threads: Threads,
    /// The planner class; required for a video effect.
    pub video_class: Option<VideoClass>,
    pub gpu: Gpu,
    /// A built-in (the assembler's closed list): it must keep the GPU default.
    pub builtin: bool,
    /// A POSITIONED point-wise kernel (D11.1): it reads its stage's size and the sample's
    /// coordinate; on the GPU the host puts the stage size into `b.zw` (the last two of the seven
    /// numbers are the host's then) and passes the coordinate as the tap's fourth argument.
    pub positioned: bool,
    /// The slot CONSUMES THE SOURCE at its rate (D11.5): the host's warp machinery — the R.39/R.57
    /// maps, the source windows and the mirror axis, the A/V pair's sync, `clip_slice`'s anchor,
    /// the video frame map — finds the warp slot by this, not by a kind. One per chain.
    pub time_warp: Option<TimeWarp>,
    /// Fields of the kind's former variant that a door still migrates (Slowed+Reverb's
    /// `automation`, `migrate_legacy_slowed`): the slot keeps them on read instead of dropping
    /// them, and writes them back only while nothing consumed them — as the variant did.
    pub legacy_fields: &'static [&'static str],
    /// How the step relates to alpha (R.53, item 417; plugin-api-barriers D1): the chain's alpha
    /// fold reads it instead of matching a kind.
    pub alpha: barrier::AlphaRel,
    /// How many 1D tables the plugin brings (color-wheels D2; the curves' one 768-row table rides
    /// it too): 0 — none (every plugin today but the tables' owners). The kernel answers
    /// [`BarrierKernel::table`] for each; the registry refuses a table no pass reads.
    pub tables: u8,
    /// The point-wise tap goes BEYOND WHITE (hdr-sources-to-sdr D12): its per-pixel math is
    /// meaningful on the working space's linear light past 1.0, so in a 16-bit chain it runs its
    /// own text on the encoded values (`enc(x) = sign(x)·|x|^(1/2.4)·255`) with no round and no
    /// clamp, decoded once at its run's end — no second text. `false` (the default) — the effect
    /// is an island in a 16-bit chain: the SDR rendition in, its 8-bit kernel, expanded back.
    /// Declared per kind after its math was read one by one: color_grade and vignette (the
    /// per-pixel monotone math survives past white); the tables, the thresholds, the channel
    /// routing and the look-defining noise stay islands.
    pub extended: bool,
    /// The AUDIO half of a simulated device (sim-audio-pairs): declared by a VIDEO kind, the id of
    /// the audio-effect kind that records the same device's sound. The two share ONE passport (one
    /// device, one set of physical rows), the model mirrors the pair across an A/V link group, and
    /// each half derives the device state from the rows and the timeline position itself — no state
    /// crosses threads (invariant 2). The registry refuses a pair whose passports differ.
    pub pair: Option<&'static str>,
    /// Rows of a pair's shared passport this half does NOT read (sim-audio-pairs): the picture's
    /// record circuits on the sound's slot, a motion vector on the stream's sound. The contracts
    /// that ask every automatable row to act (t322) skip them; the registry refuses a name the
    /// passport lacks.
    pub foreign_rows: &'static [&'static str],
    /// What a NEW instance takes over its passport's defaults (mosh-sharp-default, kkt-26.11.18b U7):
    /// the owner's choice for what is added from now on. A row missing from a file still reads the
    /// passport's default, so a project saved before keeps its look (`project-format`); the registry
    /// refuses a name the passport lacks.
    pub fresh: &'static [(&'static str, f64)],
    /// The kind's SOURCE inputs (second-source-input, the owner's G1): what it reads from another event,
    /// track or composition — Datamosh's vectors, a compressor's key, what a reactive generator hears. The
    /// host keeps the address on the slot and hands the source in as a read; the kind names only what it
    /// takes. Index 0 is the one the model stores today.
    pub sources: &'static [SourceDecl],
    /// Rows a breaking change removed (second-source-input: Datamosh's `vectors_from` became its source). A
    /// file that still holds one is opened only by the import door, which turns it into the new form; the
    /// plain reader refuses it by name instead of keeping it as an unread row.
    pub gone_rows: &'static [&'static str],
    /// The kind's outputs BEYOND its line output (fx-graph-outputs D1): the parts it computes — a band of a
    /// crossover, a key's matte, a reverb's wet. A wire may start from any of them (`FxIn::Out(slot, k)`, k ≥ 1:
    /// `outputs[k − 1]`); an output nobody reads is not computed (D2). Output 0 is the node's own and always exists.
    pub outputs: &'static [OutputDecl],
    /// How many of `outputs` the slot's values use (a three-band crossover gives two of its three): the graph
    /// offers only those. `None` — all of them.
    pub outputs_used: Option<fn(&ParamValues) -> usize>,
    /// The line output and the outputs in use are PARTS of the input: summed, they give it back (a crossover's
    /// bands). A fresh pick in the graph comes with them joined by a Sum (fx-graph-outputs D5). A reverb's dry and
    /// wet sum to its line output, a filter's reject to the input without the pass, a dynamics' gain is no sound
    /// at all: joined to the line, each would double or undo the effect, so they are not parts in this sense.
    pub joins_back: bool,
    /// A point-wise kind whose barrier graph exists for its OUTPUTS only (fx-graph-outputs D12, found-defects 938's
    /// class): its line is its tap's, fused as every tap; the host runs the barrier only while a wire reads an output,
    /// and the stored-frame cycles (t1052, t329) see the tap they always did. Every future output on a tap kind takes
    /// this form. Its own test holds the barrier's line to the tap byte for byte.
    pub barrier_for_outputs: bool,
    /// The picture inputs the kind takes past its main one (fx-graph-outputs D11), each named: the first is the
    /// slot's second socket, the rest its further ones; a barrier graph reads them as `Slot::In(k)`. A channel
    /// join takes three (green, blue, alpha). At most `1 + MAX_MORE_INPUTS`.
    pub inputs: &'static [&'static str],
    /// The main input's name when the kind names its inputs (a channel join's "red"); `None` — the host's "Input".
    pub main_input: Option<&'static str>,
}

/// The most further inputs a node takes past its second (the model's `fx_graph::MAX_MORE`).
pub const MAX_MORE_INPUTS: usize = 3;

/// What a source input takes (second-source-input D1).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SourceKind {
    /// A picture: an event's frame, a track's or a composition's composite.
    Picture,
    /// A picture read as a coverage.
    Matte,
    /// A sound: an event's, a track's or a composition's.
    Sound,
}

/// One source input of a kind: its name (a catalog key path) and what it takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SourceDecl {
    pub name_key: &'static str,
    pub kind: SourceKind,
}

/// What an output carries (fx-graph-outputs D1).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OutputKind {
    /// A picture, as the node's own output.
    Picture,
    /// A coverage (a key's matte, a mask), to be read by a Merge's Matte or drawn grey.
    Matte,
    /// A sound: a band, a wet, a gain curve.
    Sound,
}

/// One output beyond the node's line output: its name (a catalog key path) and what it carries.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OutputDecl {
    pub name_key: &'static str,
    pub kind: OutputKind,
}

/// The most outputs a kind declares beyond its line output (fx-graph-outputs D1).
pub const MAX_OUTPUTS: usize = 8;

/// A time-warp declaration (D11.5): which rows the host's warp machinery reads.
///
/// The rule a kind stands on when it declares one (wand-follow D9.3): it hands its video to the host's
/// map and alters no pixel — its output frame is its source's frame at the mapped time, or a mix of two
/// adjacent ones by the frame row. So the host may answer every per-frame question of the event in the
/// source's own frames (the magic wand's follow does). A kind that warps time AND pixels does not
/// declare a time warp: its event goes by its composed picture, as a composition's instance does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimeWarp {
    /// The signed rate row (−32…32, R.57): a Smooth number, its curve is the speed profile.
    pub rate_row: usize,
    /// The frame row (R.37 C5: how a video instance obtains an intermediate frame) — a choice of
    /// `["nearest", "blend"]`; `None` — always the nearest frame.
    pub frames_row: Option<usize>,
}

impl Default for Decl {
    fn default() -> Decl {
        Decl {
            state: false,
            tail: None,
            lookahead: None,
            reads_across_edges: false,
            echo_row: None,
            threads: Threads::Concurrent,
            video_class: None,
            gpu: Gpu::None,
            builtin: true,
            positioned: false,
            time_warp: None,
            legacy_fields: &[],
            alpha: barrier::AlphaRel::Preserves,
            tables: 0,
            extended: false,
            pair: None,
            foreign_rows: &[],
            fresh: &[],
            sources: &[],
            outputs: &[],
            outputs_used: None,
            joins_back: false,
            barrier_for_outputs: false,
            inputs: &[],
            main_input: None,
            gone_rows: &[],
        }
    }
}

/// How the plugin shows in the interface: the display name (an industry term, not translated —
/// t48) and catalog key PATHS kt-app resolves (D7).
#[derive(Debug, Clone, Default)]
pub struct UiDecl {
    pub name: &'static str,
    pub category_key: &'static str,
    pub keywords_key: &'static str,
    /// The picker's curated variants (R.54): a catalog key PATH for the cell's caption and the
    /// values it sets over the template. An empty list is a forgotten entry for a built-in (t543).
    pub variants: &'static [UiVariant],
    /// Values the picker's TEMPLATE sets over the passport's defaults, when the useful first click
    /// differs from what a file without the row reads (event_grid: the file's 1×1, the picker's 2×2).
    pub template: &'static [(&'static str, f64)],
    /// The catalog key of a TRANSLATED name (transitions, D12); empty — `name` is shown as is (an
    /// effect's industry term).
    pub name_key: &'static str,
    /// The picker shows this kind on the sample with TRANSPARENT margins (R.54): an effect that
    /// draws only under alpha (drop_shadow) is identical by construction on an opaque frame.
    pub alpha_sample: bool,
    /// The rows a node of the effect graph shows as sliders (fx-graph D4a, the owner's "2-3
    /// ползунка"): at most `MAX_MAIN_ROWS`, each a number or a choice of the passport. Empty — the
    /// first numeric smooth rows (`main_rows`); a simulated device names its own (`register`
    /// refuses a paired video kind without them, t2998 holds both halves).
    pub main: &'static [&'static str],
    /// A stage the host uses for itself (chroma-key-upgrade D6: the Viewer's matte view): no picker, library
    /// or guide names it, and a project that holds one is refused.
    pub internal: bool,
    /// The rows that are a place on the frame, drawn and dragged over the preview (preview-canvas-and-gizmos D3,
    /// F-UI-011 trick 2: handles from types, not a widget per effect). `register` refuses one naming a row
    /// that is not a smooth number of the passport.
    pub handles: &'static [HandleDecl],
}

/// A handle over the preview made of rows of the passport (preview-canvas-and-gizmos D3).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum HandleDecl {
    /// A point, each row −1..1 across the slot's frame.
    Centre { x: &'static str, y: &'static str },
    /// A ring around `at`; `from` names the row it is measured from (a softness outside a radius).
    Radius { row: &'static str, at: At, unit: RadiusUnit, from: Option<&'static str> },
    /// A dial around `at`, in degrees; `zero` is where 0 points, screen degrees clockwise from the right.
    Angle { row: &'static str, at: At, zero: f64 },
    /// Four corners, each a pair of rows 0..1 of the canvas, in the order the plugin reads them.
    Quad { rows: [[&'static str; 2]; 4] },
}

/// Where a ring or a dial stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum At {
    FrameCentre,
    /// The slot's own `Centre` declaration.
    Centre,
}

/// How a radius row turns into screen distance.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum RadiusUnit {
    /// `v · min(w, h) / 2`: a circle.
    ShortSemiAxis,
    /// An ellipse `v · k · (w, h)`.
    Frame { kx: f64, ky: f64 },
}

impl HandleDecl {
    /// Every row the handle names.
    pub fn rows(&self) -> Vec<&'static str> {
        match self {
            HandleDecl::Centre { x, y } => vec![x, y],
            HandleDecl::Radius { row, from, .. } => std::iter::once(*row).chain(*from).collect(),
            HandleDecl::Angle { row, .. } => vec![row],
            HandleDecl::Quad { rows } => rows.iter().flatten().copied().collect(),
        }
    }

    fn at(&self) -> Option<At> {
        match self {
            HandleDecl::Radius { at, .. } | HandleDecl::Angle { at, .. } => Some(*at),
            _ => None,
        }
    }
}

/// The most rows a node of the effect graph shows: a device with eighty rows stays a small node,
/// its whole panel is the form beside the graph (fx-graph D4a).
pub const MAX_MAIN_ROWS: usize = 3;

/// The rows a node shows (fx-graph D4a): the declared `UiDecl.main`, or the first numeric smooth
/// rows of the passport, at most `MAX_MAIN_ROWS`.
pub fn main_rows(m: &Manifest) -> Vec<&str> {
    if !m.ui.main.is_empty() {
        return m.ui.main.iter().take(MAX_MAIN_ROWS).copied().collect();
    }
    m.passport
        .iter()
        .filter(|r| r.ty == ParamType::Num && r.kind == ParamKind::Smooth)
        .take(MAX_MAIN_ROWS)
        .map(|r| &*r.name)
        .collect()
}

/// One picker variant of a plugin (D7): its caption key and the values it sets.
#[derive(Debug, Clone, Copy)]
pub struct UiVariant {
    pub name_key: &'static str,
    pub sets: &'static [(&'static str, f64)],
    /// The curve rows the variant sets (R.53: presets set everything; color-curves D2): the row's
    /// name and its points. Empty — the variant sets no curve.
    pub curves: &'static [(&'static str, &'static [[f64; 2]])],
}

/// How a passport row is STORED in the project file (D3): the field type the kind had as an enum
/// variant, so a moved kind writes the same text (`6`, not `6.0`; an f32's shortest form, not the
/// f64 of it). Values are clamped and cast exactly as `fx_cast!` does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Store {
    F64,
    F32,
    U32,
    U8,
    I32,
    /// A `bool` field: the value 0/1, written `true`/`false` (Delay's `pingpong`).
    Bool,
    /// An enum field: the value is the variant's INDEX, the file holds its KEY (Filter's `mode`
    /// as `"lowpass"`); an unknown key reads as the row's default.
    Choice(&'static [&'static str]),
    /// A model address (D11.4): an `Option<Id>` field (`TrackId`, `CameraId`) — the value is the id's number, 0 is
    /// none; the file holds the integer (omitted at none when the row omits its default). The
    /// ROLE says what the host does with it.
    Ref(RowRole),
}

/// What a host-reference row is to the host (D11.4). The engine routes the row by its role, the
/// track window edits it by its role and the exchange format carries it by its role — a second
/// plugin with a key input gets the routing without host code.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RowRole {
    /// The sidechain key (R.65): the detector listens to that track's signal.
    SidechainKey,
    /// The pinned 3D camera (R.29): none — the camera active at the frame's time. The engine
    /// resolves it per frame and hands it to the geometry step in `GeoCtx::camera`.
    Camera,
    /// A curve row's unused value place (color-curves D2): the points live in the slot's `extra`
    /// under the row's name; the host routes nothing for the row.
    Curve,
}

impl Store {
    /// The value as the field type would hold it (`fx_cast!`'s rule), back in f64.
    pub fn cast(self, v: f64) -> f64 {
        match self {
            Store::F64 => v,
            Store::F32 => v as f32 as f64,
            Store::U32 => v.round().max(0.0) as u32 as f64,
            Store::U8 => v.round().clamp(0.0, 255.0) as u8 as f64,
            Store::I32 => v.round() as i32 as f64,
            Store::Bool => {
                if v >= 0.5 {
                    1.0
                } else {
                    0.0
                }
            }
            Store::Choice(keys) => v.round().clamp(0.0, keys.len().saturating_sub(1) as f64),
            Store::Ref(_) => v.round().max(0.0),
        }
    }
}

/// A passport row's file form.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RowDecl {
    pub store: Store,
    /// Not written at its default (today's `skip_serializing_if`, e.g. `Gain.pan`).
    pub omit_default: bool,
}

/// A plugin's description of itself.
#[derive(Debug, Clone)]
pub struct Manifest {
    pub id: PluginId,
    pub media: Media,
    pub passport: Vec<ParamSpec>,
    /// The file form of each passport row, in passport order (D3); empty — every row is f64.
    pub rows: Vec<RowDecl>,
    pub decl: Decl,
    pub ui: UiDecl,
}

impl Manifest {
    /// The file form of row `i` (f64, always written, when not declared).
    pub fn row(&self, i: usize) -> RowDecl {
        self.rows.get(i).copied().unwrap_or(RowDecl { store: Store::F64, omit_default: false })
    }
}

/// Numeric parameter values in passport order.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ParamValues(pub Vec<f64>);

impl ParamValues {
    /// The passport's defaults.
    pub fn defaults(passport: &[ParamSpec]) -> ParamValues {
        ParamValues(passport.iter().map(|s| s.default).collect())
    }
    /// Every row at the top of its range (the registry's worst case for a look-ahead).
    pub fn top(passport: &[ParamSpec]) -> ParamValues {
        ParamValues(passport.iter().map(|s| s.max).collect())
    }
    pub fn get(&self, idx: usize) -> f64 {
        self.0.get(idx).copied().unwrap_or(0.0)
    }
}

/// A video effect's kernel: the numbers its WGSL reads.
///
/// A POINT-WISE kernel (D5) gives one function of one pixel, `tap`, used by the CPU in both of its
/// positions (inside the fused geometry pass and as its own barrier), and its GPU twin as the WGSL
/// of `Gpu::Wgsl`: a function `tap_<id>(v: vec4<f32>, a: vec4<f32>, b: vec4<f32>, c: vec2<f32>) -> vec4<f32>`
/// (`c` — the sample's coordinate in its stage, D11.1)
/// over straight RGBA in 0..255, reading its parameters from `a.yzw` and `b` — the seven numbers
/// `gpu_params` packs (a.x is the host's). kt-gpu pastes that one text into the fused pass's tap
/// dispatch AND into a generated pass of its own, so the "two WGSL mirrors" are one text.
pub trait VideoKernel: Send + Sync {
    /// The parameters prepared ONCE per frame for `tap` (clamped, cast, derived numbers), from the
    /// values in passport order; the default — the values themselves (up to eight). The host calls
    /// it when it builds the chain plan, never per pixel (plugin-api-stage1 2.6: re-deriving a
    /// rounded parameter per pixel made Posterize 60 % slower than the variant it replaced).
    fn cook(&self, p: &[f64]) -> Cooked {
        let mut k = [0.0; 8];
        let n = p.len().min(8);
        k[..n].copy_from_slice(&p[..n]);
        k
    }
    /// `cook` with the tap's STAGE (D11.1): a positioned kernel (`Decl.positioned`) reads its
    /// stage's size here — the size of the frame the tap's coordinate lives in; the default is
    /// `cook`.
    fn cook_at(&self, p: &[f64], _cx: &TapCtx) -> Cooked {
        self.cook(p)
    }
    /// The parameters as the GPU reads them: `a.yzw`, then `b.xyzw` (rounded to f32 ONCE here).
    fn gpu_params(&self, _p: &[f64]) -> [f32; 7] {
        [0.0; 7]
    }
    /// `gpu_params` from the cooked form (plugin-api-barriers 4.2): a tap whose GPU numbers depend
    /// on its context (noise's seed from the burst index) packs them from `cook_at`'s result; the
    /// default is `gpu_params` of the values.
    fn gpu_cooked(&self, _k: &Cooked, p: &[f64]) -> [f32; 7] {
        self.gpu_params(p)
    }
    /// Whether the kernel needs the pixels around at these values (chroma-key-upgrade D3): a point-wise plugin
    /// with a barrier kernel that does ends a geometry series and runs as that barrier; it is no tap then.
    fn neighbours(&self, _p: &[f64]) -> bool {
        false
    }
    /// Whether the cooked tap does anything (plugin-api-barriers 4.2): an inactive tap is not put
    /// into the fused program at all (noise with k = 0, as the core kind's builder skipped it).
    fn active(&self, _k: &Cooked) -> bool {
        true
    }
}

/// What a geometry plugin's step sees (D11.2): its stage — the size of the frame that enters it — and
/// the series' output size (the canvas), both in LOGICAL pixels (the host conjugates K×), and the
/// layer's resolved 3D camera when the chain has a camera row (`RowRole::Camera`): the pinned one,
/// or the active one at the frame's time. `None` — no camera, no 3D.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct GeoCtx {
    pub stage_w: u32,
    pub stage_h: u32,
    pub out_w: u32,
    pub out_h: u32,
    pub camera: Option<geo::Camera3d>,
}

/// One step of a geometry program (D11.2), in the host's vocabulary. `Warp` is the open one: the
/// plugin's own inverse map of the normalized centered space of its stage (input and output; the
/// pre/post-affines are the host's), with seven numbers cooked once — the precomputable part (radians,
/// 2π·freq, sin a, 1/a) in f64, so the GPU gets f32 values rounded once.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum GeoStep {
    Warp { k: [f64; 7], norm: WarpNorm },
    /// An INVERSE homography: the pixel centre-space of the series' output (`out_w×out_h`) → the
    /// uv `0..1` of the stage it enters. The stage after it is the output canvas, and outside the
    /// quad (uv out of `0..1`) or behind the camera (`t.z <= 0`) the frame is TRANSPARENT — the step
    /// declares alpha. A degenerate map is `[[0,0,0],[0,0,0],[0,0,-1]]` (all transparent).
    Proj { m: [[f64; 3]; 3] },
    /// A flip of the stage about its centre, horizontal and/or vertical: a pixel permutation that
    /// does not change the raster. Both false — no step.
    Mirror { h: bool, v: bool },
    /// The event grid: the output canvas tiled by `cols×rows` integer cells of the stage (the grid
    /// centred when `center` and it fits), black outside it. The stage after it is the canvas; the
    /// host keeps the integer cell arithmetic and the exact tile program (`grid_tile`, t943/t944).
    Grid { cols: u32, rows: u32, center: bool },
}

/// An exact path a geometry plugin offers for the case the HOST decides (D11.3): the plugin is the
/// whole series and the scale does not change. The host executes it with its own exact kernel, so
/// the bytes are those of the kind's old lone path (t297).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lone {
    /// A pixel permutation (CPU `mirror`, the GPU's mirror pass).
    Mirror { h: bool, v: bool },
}

/// The unit of a warp's normalized centered space (D11.2): what `1.0` is from the stage's centre.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WarpNorm {
    /// The shorter semi-axis, `min(w, h)/2` — a round map stays round on any aspect.
    ShortSemiAxis,
    /// Half the width, `w/2` — a map along X whose edges stay edges (the cylinder).
    HalfWidth,
}

/// A geometry plugin's kernel (D11.2).
pub trait GeoKernel: Send + Sync {
    /// The steps of this slot at these values; EMPTY when the values are neutral (the step is
    /// skipped, as the identity steps of the core kinds are, so the identity stays byte for byte).
    fn steps(&self, p: &[f64], cx: &GeoCtx) -> Vec<GeoStep>;
    /// The inverse map of a `Warp` step: output → input, in the normalized centered space. The
    /// planner measures a program's zoom through it (kt-fx `probe_program_lens`); `warp_<id>` is the
    /// same map in WGSL.
    fn warp(&self, _k: &[f64; 7], x: f64, y: f64) -> (f64, f64) {
        (x, y)
    }
    /// The exact lone path at these values (D11.3), or `None` — the plugin always runs fused.
    fn lone(&self, _p: &[f64]) -> Option<Lone> {
        None
    }
}

/// A transition kind's kernel (D12): the eight numbers its WGSL `trans_<id>(uv, k)` (in `Gpu::Wgsl`)
/// reads, and the volumetric panels.
pub trait TransKernel: Send + Sync {
    /// The passport's values → the eight numbers (f32, rounded once).
    fn pack(&self, p: &[f64]) -> [f32; 8];
    /// The volumetric kinds' panels at progress `k` (0..4096): the f64 homographies rounded once.
    fn ext(&self, _p: &[f32; 8], _k: u32) -> [f32; 16] {
        [0.0; 16]
    }
    /// The kind is its own inversion (the window hides the checkbox).
    fn symmetric(&self) -> bool {
        false
    }
}

/// A video kernel's parameters prepared once per frame (`VideoKernel::cook`).
pub type Cooked = [f64; 8];

/// The stage a tap belongs to (D11.1): the size of the frame its coordinate lives in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct TapCtx {
    pub stage_w: u32,
    pub stage_h: u32,
    /// The absolute timeline position in ticks (plugin-api-barriers 4.2): a positioned tap whose
    /// pattern moves with time (noise's grain) seeds itself from it, as the barrier kernel does.
    pub burst_index: i64,
}

/// The curves of ONE chain slot as the host gives them to an audio kernel (D2a). The domain is the
/// clip's output progress `s` in 0..1 (R.37); the host owns the maths of shapes and links.
pub trait SlotCurves {
    /// The parameter's value at `s`: its curve with segment shapes, or `base` without one.
    fn value(&self, param: &str, base: f64, s: f64) -> f64;
    /// The parameter's profile points (empty — no curve); an LFO copies them at `bind`.
    fn points(&self, param: &str) -> &curves::ParamPoints;
    /// A reader of the parameter by position that the state may keep (pitch reads per grain).
    fn owned(&self, param: &str) -> Box<dyn CurveRead>;
}

/// A slot's curve kept by an audio state: the value at progress `s`, `base` without a curve.
pub trait CurveRead: Send {
    fn value(&self, base: f64, s: f64) -> f64;
    /// A copy that reads the same curve (an audio state's `fork` copies its readers).
    fn clone_box(&self) -> Box<dyn CurveRead>;
}

impl Clone for Box<dyn CurveRead> {
    fn clone(&self) -> Box<dyn CurveRead> {
        self.clone_box()
    }
}

/// No curves: the registry's checks and every caller without a clip.
pub struct NoCurves;

struct NoCurve;

impl CurveRead for NoCurve {
    fn value(&self, base: f64, _s: f64) -> f64 {
        base
    }
    fn clone_box(&self) -> Box<dyn CurveRead> {
        Box::new(NoCurve)
    }
}

impl SlotCurves for NoCurves {
    fn value(&self, _param: &str, base: f64, _s: f64) -> f64 {
        base
    }
    fn points(&self, _param: &str) -> &curves::ParamPoints {
        &[]
    }
    fn owned(&self, _param: &str) -> Box<dyn CurveRead> {
        Box::new(NoCurve)
    }
}

/// Project settings an audio kernel reads, by name (D2a; today only `pitch_engine`, 0 — the
/// granular engine, 1 — the vocoder). A change of one rebuilds the processor.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct HostOpts {
    pub opts: Vec<(&'static str, f64)>,
}

impl HostOpts {
    pub fn get(&self, name: &str) -> Option<f64> {
        self.opts.iter().find(|(n, _)| *n == name).map(|(_, v)| *v)
    }
}

/// Where an audio clip sits (`AudioState::place`): `start` — the timeline frame (48 kHz) of the
/// clip's frame 0; the project's frame rate `fps_num / fps_den`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Placement {
    pub start: i64,
    pub fps_num: u32,
    pub fps_den: u32,
}

impl Default for Placement {
    fn default() -> Placement {
        Placement { start: 0, fps_num: 25, fps_den: 1 }
    }
}

impl Placement {
    /// The timeline time (s) of the clip-local frame `pos`.
    pub fn seconds(&self, pos: i64) -> f64 {
        (self.start + pos) as f64 / kt_time::AUDIO_SAMPLE_RATE as f64
    }
    /// The project frame rate (frames/s).
    pub fn fps(&self) -> f64 {
        self.fps_num.max(1) as f64 / self.fps_den.max(1) as f64
    }
}

/// The state of one audio slot (D2a), owned by the host's processor and touched only by the audio
/// render thread (invariant 2): the host calls it once per chunk, the per-frame loop is inside.
pub trait AudioState: Send {
    /// The slot's values in passport order, already cast through their rows (an `f32` field is the
    /// same `f32`); `structural` — the chain was rebuilt or seeked, buffers may be re-created.
    fn apply(&mut self, k: &[f64], structural: bool);
    /// Copy what `process` needs from the slot's curves (no model access later).
    fn bind(&mut self, _c: &dyn SlotCurves, _clip_len: i64) {}
    /// Smoothing targets at the chunk's progress `s`; the host calls it ONLY when the clip has
    /// automation (the bytes of chains without curves rest on that gate).
    fn set_targets(&mut self, _c: &dyn SlotCurves, _s: f64) {}
    /// One chunk in place (f32 48 kHz/2ch interleaved); `pos` — the clip-local frame of its first
    /// frame; `key` — the sidechain signal of the same window, when the host has one.
    fn process(&mut self, buf: &mut [f32], pos: i64, key: Option<&[f32]>);
    /// `process`, and the extra outputs a wire reads (fx-graph-outputs D3): `outs[k − 1]` is `Some` for each output
    /// `k` the graph reads this chunk — the same window, the same frames as `buf`, ONE state for all (a band's filter
    /// memory is the node's). A kind with outputs implements it; the default runs `process` and gives silence.
    fn process_split(&mut self, buf: &mut [f32], pos: i64, key: Option<&[f32]>, outs: &mut [Option<&mut [f32]>]) {
        self.process(buf, pos, key);
        for o in outs.iter_mut().flatten() {
            o.fill(0.0);
        }
    }
    /// The look-ahead the built state uses, in frames (agrees with the manifest's formula, t322g).
    fn lookahead(&self) -> i64 {
        0
    }
    /// How long the state rings after its input stops (agrees with the manifest's, t322f).
    fn tail(&self) -> kt_time::Tick {
        kt_time::Tick::ZERO
    }
    /// A real seek: zero the buffers, jump the smoothers to their targets.
    fn reset(&mut self);
    /// Where the clip sits (sim-audio-pairs): the timeline frame of its frame 0 and the project's
    /// frame grid. The audio half of a simulated device reads the device state at the TIMELINE
    /// position its picture reads (a tape's field, a stream's frame); the host calls it whenever the
    /// clip is synced, so a move re-seats the state without a reset (invariant 3).
    fn place(&mut self, _at: Placement) {}
    /// A copy that continues EXACTLY as this state would on the same input (pitch-tail-choice D4):
    /// the host splits a chain off at an event's out-point to let its echo ring on. `None` — this
    /// state cannot be copied, and the host then keeps the echo of its chain cut at the event's end.
    fn fork(&self) -> Option<Box<dyn AudioState>> {
        None
    }
}

/// An audio effect's kernel: builds the state of one slot.
pub trait AudioKernel: Send + Sync {
    fn build(&self, opts: &HostOpts) -> Box<dyn AudioState>;
}

/// Whether the stage fuses into a point-wise RUN (fused-pointwise-runs): a video effect of class
/// `PointWise` whose GPU side is its `tap_<id>` WGSL and that has no barrier kernel. Its barrier
/// position is then its tap and nothing else, so the host may paste the tap into one generated pass
/// with its neighbours. A point-wise plugin with a barrier kernel (noise, greenscreen) runs that
/// kernel at a barrier position and ends a run. The ONE answer the planner and the executor ask.
pub fn fuses_in_runs(p: &dyn Plugin) -> bool {
    let m = p.manifest();
    m.media == Media::VideoFx
        && m.decl.video_class == Some(VideoClass::PointWise)
        && matches!(m.decl.gpu, Gpu::Wgsl(_))
        && (p.barrier().is_none() || m.decl.barrier_for_outputs)
}

/// Why a point-wise tap's WGSL cannot be pasted into another pass (fused-pointwise-runs), or `None`:
/// it must define `fn tap_<id>(` and read only its arguments — no texture, no host uniform `P`.
pub fn impure_tap(id: &str, wgsl: &str) -> Option<&'static str> {
    if !wgsl.contains(&format!("fn tap_{id}(")) {
        return Some("a point-wise WGSL does not define its tap_<id> function");
    }
    let reads_texture = ["textureLoad", "textureSample", "textureDimensions"].iter().any(|t| wgsl.contains(t));
    if reads_texture {
        return Some("a point-wise tap reads a texture (a neighbourhood is not point-wise)");
    }
    // a word `P` followed by a field access: the host's uniform of its own passes
    let b = wgsl.as_bytes();
    let reads_p = b.windows(2).enumerate().any(|(i, w)| {
        w == b"P." && (i == 0 || !(b[i - 1].is_ascii_alphanumeric() || b[i - 1] == b'_'))
    });
    if reads_p {
        return Some("a point-wise tap reads the host's uniform P (a tap reads only its arguments)");
    }
    None
}

/// A plugin: its manifest and its kernels.
pub trait Plugin: Send + Sync {
    fn manifest(&self) -> &Manifest;
    fn video(&self) -> Option<&dyn VideoKernel> {
        None
    }
    fn audio(&self) -> Option<&dyn AudioKernel> {
        None
    }
    /// A geometry plugin's kernel (D11.2).
    fn geo(&self) -> Option<&dyn GeoKernel> {
        None
    }
    /// A transition's kernel (D12).
    fn trans(&self) -> Option<&dyn TransKernel> {
        None
    }
    /// A generator's kernel (D13).
    fn generator(&self) -> Option<&dyn generator::GenKernel> {
        None
    }
    /// A barrier's kernel (plugin-api-barriers, D1): the whole frame on the CPU and its GPU graph. A
    /// barrier plugin has one; a point-wise plugin may have one too — its barrier position is then
    /// this kernel, not its tap (noise, greenscreen: D4).
    fn barrier(&self) -> Option<&dyn barrier::BarrierKernel> {
        None
    }
    /// The stream kernel of a `VideoClass::Stream` plugin (datamosh-codec-path, D2).
    fn stream(&self) -> Option<&dyn stream::StreamKernel> {
        None
    }
    /// The compute shaders the plugin's kernels run on the host's compute device: the host
    /// prepares them when a project reaches the plugin, so its first frame compiles nothing
    /// (pipeline-prewarm D6). A shader a kernel runs and does not name here compiles inside the
    /// job that first needs it (t2122 counts it).
    fn compute_shaders(&self) -> Vec<compute::Shader> {
        Vec::new()
    }
    /// Whether a kernel of this plugin reads the timeline position (`TapCtx::burst_index`, `GpuCtx::burst_index`, a
    /// barrier's or a stream's): a frame's picture then depends on WHERE it stands, and a cached render's picture key
    /// holds the tick (cached-final-render D2). `true` unless the plugin says no: a wrong `false` brings back a stale
    /// frame, a wrong `true` only re-renders one (t3335 holds every `false`).
    fn reads_time(&self) -> bool {
        true
    }
    // No `reads_progress`: no kernel's context carries the event's progress, so a plugin has nothing to answer
    // (cached-final-render 1.2 review F1). It comes back, defaulting to `true`, with the first context that does.
}

/// The tail of an audio plugin in frames — ONE home of the formula: the registry, the static
/// `chain_tail` and the processor read it through this function (D2).
pub fn tail_frames(m: &Manifest, p: &ParamValues) -> i64 {
    tail_frames_with(m, p, &NoCurves)
}

/// `tail_frames` with the slot's curves (the host's static `chain_tail`).
pub fn tail_frames_with(m: &Manifest, p: &ParamValues, c: &dyn SlotCurves) -> i64 {
    m.decl.tail.map_or(0, |f| f(p, c))
}

/// The look-ahead of an audio plugin in frames — the same rule as `tail_frames`.
pub fn lookahead_frames(m: &Manifest, p: &ParamValues) -> i64 {
    lookahead_frames_with(m, p, &NoCurves)
}

/// `lookahead_frames` with the slot's curves (the host's static `chain_lookahead`).
pub fn lookahead_frames_with(m: &Manifest, p: &ParamValues, c: &dyn SlotCurves) -> i64 {
    m.decl.lookahead.map_or(0, |f| f(p, c))
}

/// Why a plugin was refused (D4). Each names the plugin and the declaration that failed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Refusal {
    pub id: String,
    pub reason: String,
}

impl std::fmt::Display for Refusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "plugin `{}` refused: {}", self.id, self.reason)
    }
}

impl std::error::Error for Refusal {}

/// The registered plugins, in registration order (the assembler's closed order for built-ins).
#[derive(Default)]
pub struct Registry {
    plugins: Vec<std::sync::Arc<dyn Plugin>>,
    /// Ids that came through the test door (D8): never part of a reference list.
    test_only: Vec<PluginId>,
    /// What each plugin's source is, as its assembler says (project-cache-folder D1b).
    sources: Vec<(Family, PluginId, u64)>,
}

impl Registry {
    pub fn new() -> Registry {
        Registry::default()
    }

    /// The source the plugin was built from, a hash its assembler makes of its crate: what names the
    /// plugin's version in a key that outlives the build.
    pub fn set_source(&mut self, family: Family, id: &str, source: u64) {
        self.sources.retain(|(f, i, _)| (*f, &**i) != (family, id));
        self.sources.push((family, id.to_string().into(), source));
    }

    /// The plugin's source as [`Registry::set_source`] noted it; 0 — it was not.
    pub fn source(&self, family: Family, id: &str) -> u64 {
        self.sources.iter().find(|(f, i, _)| (*f, &**i) == (family, id)).map_or(0, |s| s.2)
    }

    /// Register, or refuse BEFORE any frame or sample is produced (D4).
    pub fn register(&mut self, p: std::sync::Arc<dyn Plugin>) -> Result<(), Refusal> {
        let m = p.manifest();
        let refuse = |reason: &str| Err(Refusal { id: m.id.to_string(), reason: reason.into() });
        let id_ok = !m.id.is_empty()
            && m.id.starts_with(|c: char| c.is_ascii_lowercase())
            && m.id.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_');
        if !id_ok {
            return refuse("the id is not lower snake_case");
        }
        // the node's main rows (fx-graph D4a): at most three, each a number or a choice it has; a
        // simulated device names its own — "the first three" of Camera ISP would be three quantum
        // efficiencies
        if m.ui.main.len() > MAX_MAIN_ROWS {
            return refuse("more main rows than a node shows");
        }
        for name in m.ui.main {
            match m.passport.iter().find(|r| r.name == *name) {
                Some(r) if matches!(r.ty, ParamType::Num | ParamType::Choice { .. }) => {}
                Some(_) => return refuse("a main row that is neither a number nor a choice"),
                None => return refuse("a main row the passport lacks"),
            }
        }
        if m.media == Media::VideoFx && m.decl.pair.is_some() && m.ui.main.is_empty() {
            return refuse("a simulated device without its main rows");
        }
        // the tables (color-wheels D2): they ride a barrier's graph — a kind without one cannot
        // read a table (a tap's WGSL that reads a texture is refused already)
        if m.decl.tables > 0 && p.barrier().is_none() {
            return refuse("tables on a kind with no barrier kernel");
        }
        // the curve rows (color-curves D2): the points live in the slot's `extra`, the row's place
        // in `values` is unused — the store must be the reference one; and a cyclic curve has no
        // black and no white, so it is never a colour channel of the tone stage
        for (i, r) in m.passport.iter().enumerate() {
            if !matches!(r.ty, ParamType::Curve { .. }) {
                continue;
            }
            if !matches!(m.row(i).store, Store::Ref(_)) {
                return refuse(&format!("a curve row on a store that is not Ref: {}", r.name));
            }
            if matches!(r.ty, ParamType::Curve { cyclic: true })
                && crate::curve::TONE_ROWS.contains(&&*r.name)
            {
                return refuse(&format!("a cyclic curve row named as a colour channel: {}", r.name));
            }
        }
        // the handles (preview-canvas-and-gizmos D3): rows that are smooth numbers, a ring or a dial at a centre the
        // slot declares
        for h in m.ui.handles {
            for row in h.rows() {
                match m.passport.iter().find(|r| r.name == row) {
                    Some(r) if r.ty == ParamType::Num && r.kind == ParamKind::Smooth => {}
                    Some(_) => return refuse(&format!("a handle over the row {row}, which is not a smooth number")),
                    None => return refuse(&format!("a handle over the row {row}, which the passport lacks")),
                }
            }
            if h.at() == Some(At::Centre) && !m.ui.handles.iter().any(|c| matches!(c, HandleDecl::Centre { .. })) {
                return refuse(&format!("a handle over the row {} at a centre the effect does not declare", h.rows()[0]));
            }
        }
        // the outputs (fx-graph-outputs D1): a sound kind gives sounds, a picture kind pictures and mattes
        if m.decl.outputs.len() > MAX_OUTPUTS {
            return refuse("more outputs than a node gives");
        }
        let sound = m.media == Media::AudioFx;
        for o in m.decl.outputs {
            match (sound, o.kind) {
                (true, OutputKind::Picture) => return refuse("a picture output on a sound kind"),
                (true, OutputKind::Matte) => return refuse("a matte output on a sound kind"),
                (false, OutputKind::Sound) => return refuse("a sound output on a picture kind"),
                _ => {}
            }
        }
        // the further inputs (fx-graph-outputs D11): a picture barrier's, read by its graph as `Slot::In`
        if m.decl.inputs.len() > 1 + MAX_MORE_INPUTS {
            return refuse("more inputs than a node takes");
        }
        if !m.decl.inputs.is_empty() && (sound || p.barrier().is_none() || m.decl.gpu == Gpu::None) {
            return refuse("further inputs on a kind with no picture barrier graph");
        }
        // a picture's extra output is a pass of the node's barrier graph (fx-graph-outputs D2), or, for a stream stage,
        // a picture its kernel hands beside its own (`StreamKernel::render_outputs`, D14)
        let stream = m.decl.video_class == Some(VideoClass::Stream) && p.stream().is_some();
        if !sound && !m.decl.outputs.is_empty() && !stream && (p.barrier().is_none() || m.decl.gpu == Gpu::None) {
            return refuse("a picture output on a kind with no barrier graph");
        }
        // a barrier for outputs only stands beside a tap, for outputs (fx-graph-outputs D12)
        if m.decl.barrier_for_outputs
            && (m.decl.video_class != Some(VideoClass::PointWise) || p.barrier().is_none() || p.video().is_none() || m.decl.outputs.is_empty())
        {
            return refuse("a barrier for outputs on a kind that is no tap with a barrier and outputs");
        }
        if self.get(m.media.family(), &m.id).is_some() {
            return refuse("an id registered twice in its family");
        }
        if m.decl.threads == Threads::Single {
            return refuse("a kernel that must not be called concurrently");
        }
        match m.media {
            Media::VideoFx => {
                // post-FX memoization is built on frames without history (invariants 4, 11)
                if m.decl.state {
                    return refuse("a video kernel declares state between frames");
                }
                if m.decl.tail.is_some() {
                    return refuse("a video kernel declares a tail");
                }
                if m.decl.lookahead.is_some() {
                    return refuse("a video kernel declares a look-ahead");
                }
                // a stream stage (datamosh-codec-path, D2/D4): a CPU source stage — its output
                // reaches both executors as a pre-FX frame, so it has no GPU side of its own
                if (m.decl.video_class == Some(VideoClass::Stream)) != p.stream().is_some() {
                    return refuse(if p.stream().is_some() {
                        "a stream kernel on a plugin that is not of the stream class"
                    } else {
                        "a stream plugin without a stream kernel"
                    });
                }
                if m.decl.video_class == Some(VideoClass::Stream) && m.decl.gpu != Gpu::None {
                    return refuse("a stream plugin offers a GPU side");
                }
                match (m.decl.video_class, m.decl.gpu) {
                    (None, _) => return refuse("a video effect without a planner class"),
                    (Some(VideoClass::Geometry), Gpu::Wgsl(_)) => {
                        return refuse("a geometry plugin offers WGSL instead of the host's primitives");
                    }
                    (Some(VideoClass::PointWise | VideoClass::Barrier), Gpu::Warp(_)) => {
                        return refuse("a warp map from a plugin that is not a geometry plugin");
                    }
                    // whoever offers it: the device is the one executor of a frame, and a stage with no
                    // text there ended the preview's thread at its first frame (one-process-tests)
                    (Some(VideoClass::PointWise | VideoClass::Barrier), Gpu::None) => {
                        return refuse("a point-wise or barrier plugin without a GPU kernel");
                    }
                    (Some(VideoClass::Geometry | VideoClass::PointWise), Gpu::Barrier) => {
                        return refuse("a barrier GPU graph on a plugin that is not a barrier");
                    }
                    (Some(VideoClass::Barrier), Gpu::Wgsl(_)) => {
                        return refuse("a barrier offers a tap's WGSL instead of its pass graph");
                    }
                    _ => {}
                }
                if m.decl.video_class == Some(VideoClass::Barrier) && p.barrier().is_none() {
                    return refuse("a barrier without a kernel");
                }
                // a tap is pasted into the fused pass and into a generated run (fused-pointwise-runs):
                // a pure function of its value, numbers and coordinate
                if let (Some(VideoClass::PointWise), Gpu::Wgsl(w)) = (m.decl.video_class, m.decl.gpu)
                    && let Some(why) = impure_tap(&m.id, w)
                {
                    return refuse(why);
                }
                // a barrier, or a point-wise plugin whose barrier position is a kernel of its own
                // (noise, greenscreen): the graph is checked whenever a GPU side is declared
                if let Some(b) = p.barrier()
                    && m.decl.gpu != Gpu::None
                {
                    // the graph's shape is checked on the passport's defaults and its top, at K=1
                    // and the largest K, with alpha in the frame (drop_shadow draws only then)
                    // and with none of its extra outputs read, then all of them (fx-graph-outputs D2)
                    let all = ((1u32 << m.decl.outputs.len()) - 1) as u8;
                    // and with none of its further inputs wired, then all of them (D11)
                    let wired = ((1u32 << m.decl.inputs.len()) - 1) as u8;
                    for vals in [ParamValues::defaults(&m.passport), ParamValues::top(&m.passport)] {
                        for (rs, outputs, inputs) in [
                            (1, 0, 0),
                            (barrier::MAX_RES_SCALE, 0, 0),
                            (1, all, wired),
                            (barrier::MAX_RES_SCALE, all, wired),
                        ] {
                            let g = barrier::GpuCtx {
                                w: 64 * rs,
                                h: 36 * rs,
                                res_scale: rs,
                                alpha: Some(true),
                                src_has_alpha: true,
                                burst_index: 0,
                                outputs,
                                inputs,
                                deep: false,
                            };
                            let mut nodes = Vec::new();
                            let curves: barrier::CurveRead = &|_| None;
                            b.gpu_values_curves(&vals.0, &curves, &g, &mut nodes);
                            // a splitter whose line output is its input (a channel split, D11) has nothing to do while no
                            // wire reads its parts; with them read its graph is checked as any
                            let splitter = outputs == 0 && !m.decl.outputs.is_empty() && m.decl.alpha == barrier::AlphaRel::Preserves;
                            if nodes.is_empty() && !splitter {
                                return refuse("a barrier's GPU graph is empty on a frame with alpha");
                            }
                            if let Err(e) = barrier::check_graph(&nodes, b.shaders().len(), &g, barrier::MAX_INTER_DIM, m.decl.tables) {
                                return refuse(&format!("a barrier's GPU graph: {e}"));
                            }
                        }
                    }
                    // the tables (color-wheels D2): the kernel answers each declared one, 1..=MAX_TABLE
                    // rows, the same count for one values-and-plan (asked at the defaults and the top)
                    if m.decl.tables > 0 {
                        let curves: barrier::CurveRead = &|_| None;
                        let g = barrier::GpuCtx { w: 64, h: 36, res_scale: 1, alpha: Some(true), src_has_alpha: true, burst_index: 0, outputs: 0, inputs: 0, deep: false };
                        let counts = |vals: &ParamValues| -> Vec<usize> {
                            (0..m.decl.tables).map(|i| b.table(i, &vals.0, &curves, &g).len()).collect()
                        };
                        let at_defaults = counts(&ParamValues::defaults(&m.passport));
                        let at_top = counts(&ParamValues::top(&m.passport));
                        for (label, cs) in [("defaults", &at_defaults), ("top", &at_top)] {
                            for (i, n) in cs.iter().enumerate() {
                                if *n == 0 {
                                    return refuse(&format!("a kernel whose Table({i}) is empty at the {label}"));
                                }
                                if *n > barrier::MAX_TABLE {
                                    return refuse(&format!("a kernel whose Table({i}) has {n} rows (the ceiling is {})", barrier::MAX_TABLE));
                                }
                            }
                        }
                        if at_defaults != at_top {
                            return refuse("a kernel whose tables change their row count with the values");
                        }
                    }
                }
            }
            Media::AudioFx => {
                if let Some(tw) = m.decl.time_warp {
                    let rate = m.passport.get(tw.rate_row);
                    if !rate.is_some_and(|r| r.ty == ParamType::Num && r.kind == ParamKind::Smooth) {
                        return refuse("a time warp whose rate row is not a smooth number");
                    }
                    if let Some(f) = tw.frames_row
                        && !matches!(m.row(f).store, Store::Choice(keys) if keys == ["nearest", "blend"])
                    {
                        return refuse("a time warp whose frame row is not the choice of nearest and blend");
                    }
                }
                let top = lookahead_frames(m, &ParamValues::top(&m.passport));
                let dflt = lookahead_frames(m, &ParamValues::defaults(&m.passport));
                if top.max(dflt) >= MIN_PREROLL_FRAMES {
                    return refuse(&format!(
                        "an audio look-ahead of {} frames reaches the pre-roll ({MIN_PREROLL_FRAMES})",
                        top.max(dflt)
                    ));
                }
            }
            Media::Transition => {
                if p.trans().is_none() {
                    return refuse("a transition without a kernel");
                }
                if m.decl.builtin && !matches!(m.decl.gpu, Gpu::Wgsl(_)) {
                    return refuse("a built-in transition without its WGSL trans_<id>");
                }
            }
            Media::Generator => {
                let Some(g) = p.generator() else { return refuse("a generator without a kernel") };
                if g.synth().is_some() && g.has_tone() {
                    return refuse("a generator with both a synthesizer and a tone");
                }
                let row = |n: &str| m.passport.iter().any(|s| s.name == n);
                let named = |n: &str, what: &str| -> Result<(), Refusal> {
                    if row(n) { Ok(()) } else { refuse(&format!("{what} names a row it lacks: {n}")) }
                };
                for t in g.decl().path {
                    match t.val {
                        generator::PathVal::Hex3(st) => {
                            for c in ["r", "g", "b"] {
                                named(&format!("{st}_{c}"), "a path token")?;
                            }
                        }
                        generator::PathVal::Hex4(st) => {
                            for c in ["r", "g", "b", "a"] {
                                named(&format!("{st}_{c}"), "a path token")?;
                            }
                        }
                        generator::PathVal::Num(n)
                        | generator::PathVal::Unit(n)
                        | generator::PathVal::Span(n)
                        | generator::PathVal::Int(n, ..)
                        | generator::PathVal::Flag1(n)
                        | generator::PathVal::Flag0(n)
                        | generator::PathVal::Choice(n, _) => named(n, "a path token")?,
                    }
                }
                for n in g.decl().address {
                    named(n, "the media address")?;
                }
                for (st, _) in g.decl().colors {
                    named(&format!("{st}_r"), "an eyedropper group")?;
                }
                if let Some((n, keys)) = g.decl().names {
                    named(n, "the value-named row")?;
                    if keys.is_empty() {
                        return refuse("a value-named row without names");
                    }
                }
                for item in g.decl().menu {
                    for (n, _) in *item {
                        named(n, "a creation-menu row")?;
                    }
                }
            }
        }
        if m.decl.time_warp.is_some() && m.media != Media::AudioFx {
            return refuse("a time warp on a plugin that is not an audio effect");
        }
        if let Some(r) = m.decl.foreign_rows.iter().find(|r| !m.passport.iter().any(|s| s.name == **r)) {
            return Err(Refusal { id: m.id.to_string(), reason: format!("a foreign row `{r}` the passport lacks") });
        }
        if let Some((r, _)) = m.decl.fresh.iter().find(|(r, _)| !m.passport.iter().any(|s| s.name == *r)) {
            return Err(Refusal { id: m.id.to_string(), reason: format!("a fresh value for `{r}` the passport lacks") });
        }
        // a simulated device's pair (sim-audio-pairs): one passport, declared by the video half
        if let Some(a) = m.decl.pair {
            if m.media != Media::VideoFx {
                return refuse("a pair declared by a kind that is not a video effect");
            }
            if self.plugins.iter().any(|o| o.manifest().decl.pair == Some(a)) {
                return refuse("two video kinds name the same audio pair");
            }
            if let Some(o) = self.get(Family::Fx, a)
                && let Err(why) = pair_fits(m, o.manifest())
            {
                return refuse(why);
            }
        }
        if m.media == Media::AudioFx
            && let Some(v) = self.plugins.iter().find(|o| o.manifest().decl.pair == Some(&*m.id))
            && let Err(why) = pair_fits(v.manifest(), m)
        {
            return refuse(why);
        }
        self.plugins.push(p);
        Ok(())
    }

    /// The test door (D8): the same checks as `register`, and the id is marked as not built-in, so
    /// the reference lists (the goldens, the harness lists) — the assembler's closed list — never
    /// hold it, while every consumer of the registry (the picker, the format, the planner) does.
    pub fn register_for_test(&mut self, p: std::sync::Arc<dyn Plugin>) -> Result<(), Refusal> {
        let id = p.manifest().id.clone();
        self.register(p)?;
        self.test_only.push(id);
        Ok(())
    }

    /// Whether `id` came through the test door.
    pub fn is_test_only(&self, id: &str) -> bool {
        self.test_only.iter().any(|t| t == id)
    }

    /// The plugin of `family` with `id` (an id is unique within its family only).
    pub fn get(&self, family: Family, id: &str) -> Option<&std::sync::Arc<dyn Plugin>> {
        self.plugins.iter().find(|p| p.manifest().id == id && p.manifest().media.family() == family)
    }

    /// The other half of a simulated device (sim-audio-pairs): for a video kind its declared audio
    /// pair, for an audio kind the video kind that declares it; `None` — the kind is not paired (or
    /// its other half is not registered).
    pub fn counterpart(&self, id: &str) -> Option<&str> {
        let p = self.get(Family::Fx, id)?;
        match p.manifest().decl.pair {
            Some(a) => self.get(Family::Fx, a).map(|o| &*o.manifest().id),
            None => self.plugins.iter().find(|o| o.manifest().decl.pair == Some(id)).map(|o| &*o.manifest().id),
        }
    }

    /// Every declared pair whose audio half is not registered — the assembler's completeness check
    /// (the registration order cannot refuse a half that never comes).
    pub fn unpaired(&self) -> Vec<(String, &'static str)> {
        self.plugins
            .iter()
            .filter_map(|p| {
                let a = p.manifest().decl.pair?;
                self.get(Family::Fx, a).is_none().then(|| (p.manifest().id.to_string(), a))
            })
            .collect()
    }

    /// The ids in registration order.
    /// The transition plugins in registration order (D12): a plugin kind's mode is
    /// `MODE_PLUGIN + its index here`, for the GPU arm.
    pub fn transitions(&self) -> Vec<&std::sync::Arc<dyn Plugin>> {
        self.plugins.iter().filter(|p| p.manifest().media == Media::Transition).collect()
    }

    pub fn ids(&self) -> Vec<PluginId> {
        self.plugins.iter().map(|p| p.manifest().id.clone()).collect()
    }

    /// The registered plugins in registration order.
    pub fn plugins(&self) -> impl Iterator<Item = &std::sync::Arc<dyn Plugin>> {
        self.plugins.iter()
    }

    pub fn len(&self) -> usize {
        self.plugins.len()
    }

    pub fn is_empty(&self) -> bool {
        self.plugins.is_empty()
    }
}

/// Whether audio kind `a` can be the pair of video kind `v`: an audio effect that declares no pair
/// itself and has the SAME passport — names, ranges, defaults, units, kinds and file forms (one
/// device, one state; a row of one half missing on the other would be a parameter only one half of
/// the device obeys).
fn pair_fits(v: &Manifest, a: &Manifest) -> Result<(), &'static str> {
    if a.media != Media::AudioFx {
        return Err("a pair that is not an audio effect");
    }
    if a.decl.pair.is_some() {
        return Err("an audio pair that declares a pair itself");
    }
    if v.passport != a.passport || v.rows != a.rows {
        return Err("a pair whose passport differs from its video half's");
    }
    Ok(())
}

static INSTALLED: std::sync::OnceLock<std::sync::Arc<Registry>> = std::sync::OnceLock::new();

/// Install the process's registry ONCE (D6): the format reader cannot take an argument through
/// serde, so kt-app and kt-cli install the assembled built-in set here at start, and tests through
/// the same function. A second install with a different id list panics in debug; the same list is
/// accepted (several tests install it).
pub fn install(reg: std::sync::Arc<Registry>) {
    let ids = reg.ids();
    let set = INSTALLED.get_or_init(|| reg);
    debug_assert_eq!(set.ids(), ids, "a second registry with a different plugin list was installed");
}

/// The installed registry, if any.
pub fn installed() -> Option<&'static std::sync::Arc<Registry>> {
    INSTALLED.get()
}
