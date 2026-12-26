//! An effect slot backed by a plugin, and a slot whose plugin this build lacks (plugin-api-stage1,
//! D3). The id IS the tag the kind had as an enum variant, and a plugin slot writes the same text a
//! variant wrote: `kind`, then the passport rows in passport order, each in its field's type, with
//! the rows declared `omit_default` left out at their default — t973 compares it with a frozen copy
//! of the derive. A slot nobody registered keeps its raw content and writes it back unchanged.

use kt_plugin_api::{Family, Manifest, ParamSpec, Registry};
use serde::ser::SerializeMap;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// The installed registry; before an install, an empty one. Reading then keeps every plugin kind
/// as `Missing` (written back unchanged) instead of panicking: a deserializer runs in background
/// workers (presets, the sidecar, recovery), and a panic there stopped their work silently — the
/// first workspace run after 2.3 showed six such timeouts. kt-app installs the built-in set in
/// `run` and in every `KtApp` constructor, kt-cli in `main`, tests through the same function.
pub fn registry() -> &'static Registry {
    static EMPTY: std::sync::LazyLock<Registry> = std::sync::LazyLock::new(Registry::new);
    kt_plugin_api::installed().map(|r| &**r).unwrap_or(&EMPTY)
}

/// A plugin-backed effect: its id and its numeric values in passport order.
#[derive(Clone, PartialEq)]
pub struct PluginSlot {
    /// The family the id is looked up in (an id is unique within its family only, D13).
    pub family: Family,
    pub id: String,
    pub values: Vec<f64>,
    /// What this build does not read of the slot, as the file had it, written back (found-defects 49): a row a
    /// newer build added, and a value of a known row it cannot read (a choice added later), which stands
    /// for its default here until the row is set. Also the legacy fields the plugin declares
    /// (`Decl.legacy_fields`): one a door still migrates (Slowed+Reverb's `automation`,
    /// `migrate_legacy_slowed`) reaches the migration and is taken out by it. The envelope keys a door
    /// puts next to the rows (kt-otio's `auto`, `in`) are the door's: it takes them off before the read.
    pub extra: serde_json::Map<String, serde_json::Value>,
}

impl std::fmt::Debug for PluginSlot {
    /// The derive's form while `extra` is empty: the Debug text is part of `content_hash`, so a slot
    /// without foreign fields must print as it did before the field existed.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let mut d = f.debug_struct("PluginSlot");
        d.field("id", &self.id).field("values", &self.values);
        if !self.extra.is_empty() {
            d.field("extra", &self.extra);
        }
        d.finish()
    }
}

impl PluginSlot {
    /// A NEW slot of `id` of `family`: its passport's defaults, then what the plugin gives a new
    /// instance (`Decl::fresh`, mosh-sharp-default); a file's missing row reads the passport's default
    /// (`from_value`), never the fresh value. `None` — no such plugin is registered.
    pub fn new(family: Family, id: &str) -> Option<PluginSlot> {
        let m = registry().get(family, id)?.manifest();
        let fresh = |name: &str, d: f64| m.decl.fresh.iter().find(|(r, _)| *r == name).map_or(d, |(_, v)| *v);
        let values = m.passport.iter().enumerate().map(|(i, s)| m.row(i).store.cast(fresh(&s.name, s.default))).collect();
        Some(PluginSlot { family, id: id.to_string(), values, extra: Default::default() })
    }

    /// The installed plugin of this slot.
    pub fn plugin(&self) -> Option<&'static std::sync::Arc<dyn kt_plugin_api::Plugin>> {
        registry().get(self.family, &self.id)
    }

    pub fn manifest(&self) -> &'static Manifest {
        self.plugin()
            .unwrap_or_else(|| panic!("plugin `{}` is not registered", self.id))
            .manifest()
    }

    pub fn specs(&self) -> &'static [ParamSpec] {
        &self.manifest().passport
    }

    /// The id as `&'static str` (it lives in the installed registry).
    pub fn tag(&self) -> &'static str {
        &self.manifest().id
    }

    pub fn get_idx(&self, idx: usize) -> Option<f64> {
        self.values.get(idx).copied()
    }

    /// Write by row index: clamped to the passport and cast to the row's field type (`fx_cast!`).
    /// A CURVE row is never written here (color-curves D2): its place in `values` is unused and its
    /// points live in `extra` under the row's name — the answer is false, the field untouched.
    pub fn set_idx(&mut self, idx: usize, v: f64) -> bool {
        let m = self.manifest();
        let Some(spec) = m.passport.get(idx) else { return false };
        if matches!(spec.ty, kt_plugin_api::ParamType::Curve { .. }) {
            return false;
        }
        let Some(slot) = self.values.get_mut(idx) else { return false };
        *slot = m.row(idx).store.cast(v.clamp(spec.min, spec.max));
        // the row has a value of this build's now
        if !self.extra.is_empty() {
            self.extra.shift_remove(&*spec.name);
        }
        true
    }

    /// The points of the curve row `name` (color-curves D2): sorted, deduplicated by `x`, clamped
    /// to the square. `None` — the row has no field in this slot (the curve is at its default) or
    /// the field is not a flat array of numbers (a value of a newer build is kept, not read).
    pub fn get_curve(&self, name: &str) -> Option<Vec<[f64; 2]>> {
        let a = self.extra.get(name)?.as_array()?;
        let mut pts = Vec::with_capacity(a.len() / 2);
        for p in a.chunks(2) {
            let [x, y] = p else { return None };
            let (Some(x), Some(y)) = (x.as_f64(), y.as_f64()) else { return None };
            pts.push([x, y]);
        }
        (pts.len() >= 2).then(|| crate::curve::normalize(&pts))
    }

    /// Set the points of the curve row `name` (color-curves D2): sorted, deduplicated by `x`,
    /// clamped to the square, at most `MAX_CURVE_POINTS` with the ends kept. An EMPTY list clears
    /// the field — the curve is at its default, and the file writes nothing. False: nothing
    /// changed (one point cannot define a curve, a non-finite point is refused, the same points
    /// again are no edit).
    pub fn set_curve(&mut self, name: &str, points: &[[f64; 2]]) -> bool {
        if points.is_empty() {
            return self.extra.shift_remove(name).is_some();
        }
        if points.len() == 1 || points.iter().any(|p| !p[0].is_finite() || !p[1].is_finite()) {
            return false;
        }
        let pts = crate::curve::thin_to(&crate::curve::normalize(points), kt_plugin_api::MAX_CURVE_POINTS);
        if pts.len() < 2 {
            return false;
        }
        let mut v = serde_json::Value::Array(Vec::with_capacity(pts.len() * 2));
        for p in &pts {
            for c in p {
                let n = serde_json::Number::from_f64(*c).expect("clamped to the square, finite");
                v.as_array_mut().unwrap().push(serde_json::Value::Number(n));
            }
        }
        if self.extra.get(name) == Some(&v) {
            return false;
        }
        self.extra.insert(name.to_string(), v);
        true
    }

    pub fn get(&self, name: &str) -> Option<f64> {
        let idx = self.specs().iter().position(|s| s.name == name)?;
        self.get_idx(idx)
    }

    /// Take the rows of the device's other half, `lead`: its values, and what this build does not read of it
    /// (one passport, so the rows are the same). The legacy fields stay each half's own.
    pub fn take_rows(&mut self, lead: &PluginSlot) {
        let own = self.manifest().decl.legacy_fields;
        self.values = lead.values.clone();
        self.extra.retain(|k, _| own.contains(&k.as_str()));
        let theirs = lead.manifest().decl.legacy_fields;
        for (k, v) in lead.extra.iter().filter(|(k, _)| !theirs.contains(&k.as_str())) {
            self.extra.insert(k.clone(), v.clone());
        }
    }

    /// A setting of the file that this build does not read, kept and not played.
    pub fn keeps_newer(&self) -> bool {
        let legacy = self.plugin().map_or(&[][..], |p| p.manifest().decl.legacy_fields);
        self.extra.keys().any(|k| !legacy.contains(&k.as_str()))
    }

    /// The non-empty host-reference rows of `role` (D11.4): (row index, the referenced id).
    pub fn refs(&self, role: kt_plugin_api::RowRole) -> impl Iterator<Item = (usize, u64)> + '_ {
        let m = self.manifest();
        (0..m.passport.len()).filter_map(move |i| match m.row(i).store {
            kt_plugin_api::Store::Ref(r) if r == role => {
                let v = self.values.get(i).copied().unwrap_or(0.0);
                (v > 0.0).then_some((i, v as u64))
            }
            _ => None,
        })
    }

    /// Set the FIRST row of `role` (`None` — clear it); false when the plugin has no such row.
    pub fn set_ref(&mut self, role: kt_plugin_api::RowRole, id: Option<u64>) -> bool {
        let m = self.manifest();
        let Some(i) = (0..m.passport.len())
            .find(|&i| matches!(m.row(i).store, kt_plugin_api::Store::Ref(r) if r == role))
        else {
            return false;
        };
        self.set_idx(i, id.map_or(0.0, |n| n as f64))
    }

    pub fn set(&mut self, name: &str, v: f64) -> bool {
        match self.specs().iter().position(|s| s.name == name) {
            Some(idx) => self.set_idx(idx, v),
            None => false,
        }
    }
}

impl Serialize for PluginSlot {
    fn serialize<S: Serializer>(&self, ser: S) -> Result<S::Ok, S::Error> {
        let m = self.manifest();
        let mut map = ser.serialize_map(None)?;
        map.serialize_entry("kind", &*m.id)?;
        for (i, spec) in m.passport.iter().enumerate() {
            let row = m.row(i);
            // a curve row's points live in `extra` (color-curves D2); a curve at its default
            // writes nothing at all — the value place is unused
            if matches!(spec.ty, kt_plugin_api::ParamType::Curve { .. }) {
                continue;
            }
            // a value of this row that this build cannot read stands among the kept ones
            if self.extra.contains_key(&*spec.name) {
                continue;
            }
            let v = self.values.get(i).copied().unwrap_or(spec.default);
            if row.omit_default && v == row.store.cast(spec.default) {
                continue;
            }
            let key: &str = &spec.name;
            match row.store {
                kt_plugin_api::Store::F64 => map.serialize_entry(key, &v)?,
                kt_plugin_api::Store::F32 => map.serialize_entry(key, &(v as f32))?,
                kt_plugin_api::Store::U32 => map.serialize_entry(key, &(v as u32))?,
                kt_plugin_api::Store::U8 => map.serialize_entry(key, &(v as u8))?,
                kt_plugin_api::Store::I32 => map.serialize_entry(key, &(v as i32))?,
                kt_plugin_api::Store::Bool => map.serialize_entry(key, &(v != 0.0))?,
                kt_plugin_api::Store::Choice(keys) => map.serialize_entry(key, keys[v as usize])?,
                kt_plugin_api::Store::Ref(_) => map.serialize_entry(key, &(v as u64))?,
            }
        }
        for (k, v) in &self.extra {
            map.serialize_entry(k, v)?;
        }
        map.end()
    }
}

impl PluginSlot {
    /// Read a slot of `family` from its raw content; an id this family does not register is not an
    /// error of the file: the slot is kept as `Missing` (the next untagged variant).
    pub fn from_value(raw: &serde_json::Value, family: Family) -> Result<PluginSlot, String> {
        let kind = raw.get("kind").and_then(|k| k.as_str()).ok_or("no kind")?;
        let Some(p) = registry().get(family, kind) else {
            return Err(format!("plugin `{kind}` is not registered"));
        };
        let m = p.manifest();
        let mut extra = serde_json::Map::new();
        let values = m
            .passport
            .iter()
            .enumerate()
            .map(|(i, s)| {
                let store = m.row(i).store;
                let field = raw.get(&*s.name).filter(|v| !v.is_null());
                let v = match store {
                    kt_plugin_api::Store::Bool => field.and_then(|v| v.as_bool()).map(|b| if b { 1.0 } else { 0.0 }),
                    kt_plugin_api::Store::Choice(keys) => {
                        field.and_then(|v| v.as_str()).and_then(|k| keys.iter().position(|x| *x == k)).map(|i| i as f64)
                    }
                    kt_plugin_api::Store::Ref(_) => field.and_then(|v| v.as_u64()).map(|n| n as f64),
                    _ => field.and_then(|v| v.as_f64()),
                };
                if let (None, Some(f)) = (v, field) {
                    extra.insert(s.name.to_string(), f.clone());
                }
                store.cast(v.unwrap_or(s.default))
            })
            .collect();
        // the rows this build does not know, after its own
        for (k, v) in raw.as_object().into_iter().flatten() {
            if k != "kind" && !m.passport.iter().any(|s| s.name == k.as_str()) {
                extra.insert(k.clone(), v.clone());
            }
        }
        Ok(PluginSlot { family, id: kind.to_string(), values, extra })
    }
}

fn de_family<'de, D: Deserializer<'de>>(de: D, family: Family) -> Result<PluginSlot, D::Error> {
    let raw = serde_json::Value::deserialize(de)?;
    PluginSlot::from_value(&raw, family).map_err(serde::de::Error::custom)
}

/// The reader of an effect slot (`FxInstance::Plugin`).
pub fn de_fx<'de, D: Deserializer<'de>>(de: D) -> Result<PluginSlot, D::Error> {
    de_family(de, Family::Fx)
}

/// The reader of a transition kind (`TransitionKind::Plugin`).
pub fn de_transition<'de, D: Deserializer<'de>>(de: D) -> Result<PluginSlot, D::Error> {
    de_family(de, Family::Transition)
}

/// The reader of a generator kind (`GeneratorKind::Plugin`).
pub fn de_generator<'de, D: Deserializer<'de>>(de: D) -> Result<PluginSlot, D::Error> {
    de_family(de, Family::Generator)
}

/// An effect whose plugin this build lacks: kept, passed through, written back unchanged.
#[derive(Debug, Clone, PartialEq)]
pub struct MissingSlot {
    pub raw: serde_json::Value,
}

impl MissingSlot {
    /// A slot that names `id` and nothing else: the placeholder of a slot a sound processor does not
    /// run itself (fx-graph-dag D4, `kt_fx::sound_split`), inert like a missing plugin.
    pub fn named(id: &str) -> MissingSlot {
        MissingSlot { raw: serde_json::json!({ "kind": id }) }
    }

    /// The id the file names.
    pub fn id(&self) -> &str {
        self.raw.get("kind").and_then(|k| k.as_str()).unwrap_or("")
    }
}

impl Serialize for MissingSlot {
    fn serialize<S: Serializer>(&self, ser: S) -> Result<S::Ok, S::Error> {
        self.raw.serialize(ser)
    }
}

impl<'de> Deserialize<'de> for MissingSlot {
    fn deserialize<D: Deserializer<'de>>(de: D) -> Result<MissingSlot, D::Error> {
        let raw = serde_json::Value::deserialize(de)?;
        if raw.get("kind").and_then(|k| k.as_str()).is_none() {
            return Err(serde::de::Error::custom("an effect without a kind"));
        }
        Ok(MissingSlot { raw })
    }
}

/// A plugin's flag rows as the `HasParams` flag list (D13): the window draws `flag_specs` as one
/// row of checkboxes, and a flag of a plugin kind is a passport row. The list is built once per
/// installed manifest (the registry is install-once, so the manifest's address is its identity).
pub fn flag_specs(m: &'static Manifest) -> &'static [kt_plugin_api::FlagSpec] {
    type Cache = Vec<(usize, &'static [kt_plugin_api::FlagSpec])>;
    static CACHE: std::sync::Mutex<Cache> = std::sync::Mutex::new(Vec::new());
    let key = m as *const Manifest as usize;
    let mut cache = CACHE.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((_, f)) = cache.iter().find(|(k, _)| *k == key) {
        return f;
    }
    let flags: Vec<kt_plugin_api::FlagSpec> = m
        .passport
        .iter()
        .filter(|s| s.ty == kt_plugin_api::ParamType::Flag)
        .map(|s| kt_plugin_api::FlagSpec { name: Box::leak(s.name.to_string().into_boxed_str()), default: s.default >= 0.5 })
        .collect();
    let flags: &'static [kt_plugin_api::FlagSpec] = Box::leak(flags.into_boxed_slice());
    cache.push((key, flags));
    flags
}
