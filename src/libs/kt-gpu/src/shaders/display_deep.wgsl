// The DEEP twin of display.wgsl (hdr-sources-to-sdr D13.1): the working space's linear light
// into the monitor's SDR — D12's `to_sdr` (the D3 pipeline's steps 3–6: the BT.2390 tone map
// from the project's peak 1000 cd/m², the gamut to BT.709, into range toward the luminance,
// the encode) beside the display's own nearest scale and the premultiplied gamma write egui's
// `Color32` compositing reads. ONE pass: the display, the boundaries' to_sdr half and the
// islands' open reuse it (D12, D15).
// T0 = the deep composite (Rgba16Float, linear BT.2020), read by textureLoad.
// u0 = (source w, source h, target w, target h); the target is Rgba8Unorm.
// COMMON.wgsl is not prepended (its bindings are u32); the header is this text's own.

struct Params {
    u0: vec4<u32>,
    u1: vec4<u32>,
    f0: vec4<f32>,
    f1: vec4<f32>,
    m: mat4x4<f32>,
};

@group(0) @binding(0) var<uniform> P: Params;
@group(0) @binding(1) var T0: texture_2d<f32>;
@group(0) @binding(2) var T1: texture_2d<f32>;
@group(0) @binding(3) var T2: texture_2d<f32>;

@vertex
fn vs(@builtin(vertex_index) vi: u32) -> @builtin(position) vec4<f32> {
    let x = f32(i32(vi / 2u)) * 4.0 - 1.0;
    let y = f32(i32(vi & 1u)) * 4.0 - 1.0;
    return vec4<f32>(x, y, 0.0, 1.0);
}

// ---- ST 2084, in f32 (hdr-sources-to-sdr D3's constants; the frozen math's coefficients) ----
const M1: f32 = 0.1593170266;
const M2: f32 = 78.84375;
const C1: f32 = 0.8359375;
const C2: f32 = 18.8515625;
const C3: f32 = 18.6875;

fn nits_to_pq(l: f32) -> f32 {
    let y = pow(max(l / 10000.0, 0.0), M1);
    return pow((C1 + C2 * y) / (1.0 + C3 * y), M2);
}

fn pq_to_nits(e: f32) -> f32 {
    let p = pow(max(e, 0.0), 1.0 / M2);
    return 10000.0 * pow(max((p - C1) / (C2 - C3 * p), 0.0), 1.0 / M1);
}

/// BT.2390's EETF from a peak to 203 cd/m², as cd/m² out for cd/m² in (D3 step 3).
fn eetf(nits: f32, peak: f32) -> f32 {
    let top = nits_to_pq(peak);
    let e = nits_to_pq(nits) / top;
    let mx = nits_to_pq(203.0) / top;
    if (e >= 1.0) { return 203.0; }
    let ks = 1.5 * mx - 0.5;
    if (e < ks) { return nits; }
    let t = (e - ks) / (1.0 - ks);
    let t2 = t * t;
    let t3 = t2 * t;
    let p = (2.0 * t3 - 3.0 * t2 + 1.0) * ks + (t3 - 2.0 * t2 + t) * (1.0 - ks) + (-2.0 * t3 + 3.0 * t2) * mx;
    return pq_to_nits(p * top);
}

fn min(a: f32, b: f32) -> f32 {
    if (a < b) { return a; }
    return b;
}

fn max(a: f32, b: f32) -> f32 {
    if (a > b) { return a; }
    return b;
}

/// Linear BT.2020 into BT.709's, in 16384ths, rows summing to one (D3 step 4): the rows of
/// FROM_2020 (i32) as f32.
const G0 = vec3<f32>(1.6605224609375, -0.587646484375, -0.0728759765625);
const G1 = vec3<f32>(-0.12457275390625, 1.1329345703125, -0.00836181640625);
const G2 = vec3<f32>(-0.01812744140625, -0.1005859375, 1.11871337890625);

/// BT.709's luminance, in 16384ths (D3 step 5).
const LUMA = vec3<f32>(0.21258544921875, 0.7152099609375, 0.07220458984375);

@fragment
fn fs(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let x = u32(pos.x) * P.u0.x / P.u0.z;
    let y = u32(pos.y) * P.u0.y / P.u0.w;
    let c = textureLoad(T0, vec2<i32>(i32(x), i32(y)), 0);
    let a = clamp(c.a, 0.0, 1.0);

    // the tone map on the largest channel (D3 step 3): the knee (about 88 nits at the peak
    // 1000) keeps the SDR range below it, the highlights roll off above; hue and saturation
    // kept. The kernel's own knee logic decides — the shortcut "above 203" would lose the
    // map's whole shoulder (203 itself maps to 158 nits, the D3 table's 230)
    var rgb = c.rgb;
    let m = max(max(rgb.r, rgb.g), rgb.b);
    let m_nits = m * 203.0;
    if (m_nits > 0.0) {
        let ratio = eetf(m_nits, 1000.0) / m_nits;
        rgb = rgb * ratio;
    }
    // the gamut to BT.709, by the differences: a neutral's are nothing (D3 step 4)
    let cr = rgb.r;
    let cg = rgb.g;
    let cb = rgb.b;
    rgb = vec3<f32>(
        cr + G0.y * (cg - cr) + G0.z * (cb - cr),
        cg + G1.x * (cr - cg) + G1.z * (cb - cg),
        cb + G2.x * (cr - cb) + G2.y * (cg - cb),
    );
    // into range without a hue turn (D3 step 5)
    let lum = min(max(dot(LUMA, rgb), 0.0), 1.0);
    let low = min(min(rgb.r, rgb.g), rgb.b);
    let high = max(max(rgb.r, rgb.g), rgb.b);
    let down = max(-low, 0.0) / max(lum - low, 1e-9);
    let up = max(high - 1.0, 0.0) / max(high - lum, 1e-9);
    let t = min(max(down, up), 1.0);
    rgb = clamp(rgb + (vec3<f32>(lum) - rgb) * t, vec3<f32>(0.0), vec3<f32>(1.0));
    // the encode (D3 step 6): 1/2.4, the working space's own curve
    let encoded = pow(rgb, vec3<f32>(1.0 / 2.4));
    // the display's own write, the shape of the 8-bit pass (premultiplied in gamma space)
    return vec4<f32>(encoded * a, a);
}
