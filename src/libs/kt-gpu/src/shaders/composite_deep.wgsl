// The DEEP twin of composite.wgsl (hdr-sources-to-sdr D11): the same formulas in f32 WITHOUT
// rounding, over the working space's linear light (Rgba16Float, straight alpha, 1.0 = the SDR
// white; a highlight past it stays past it). The 8-bit text is integer and byte-frozen; one
// text with a form switch would move its bytes — hence a twin beside it. COMMON.wgsl is not
// prepended: its bindings are texture_2d<u32>; this text carries its own header.
// T0 = acc_in, T1 = layer A, T2 = layer B (dissolve), all texture_2d<f32> read by textureLoad.
// u0 = (mode, alpha_k, a_has_alpha, b_has_alpha);
// u1 = (first, k | blend mode number, mix_mode, clear).
// mode: 0 direct, 1 scaled, 2 dissolve (the crossfade in linear light), 4 blend (R.62).
// The solo fade with a view and the plugin transitions are NOT here: the host refuses those
// shapes in a deep plan (the encoded extended form of D12 is a later stage) — the deep form's
// `fs` carries only the arms its host can dispatch.

struct Params {
    u0: vec4<u32>,
    u1: vec4<u32>,
    f0: vec4<f32>,
    f1: vec4<f32>,
    // MVP matrix of the 3D passes (R.29); the composite does not read it. The same 128-byte
    // uniform shape as COMMON's, so the arena's slots and `UniformData::bytes` are shared.
    m: mat4x4<f32>,
};

@group(0) @binding(0) var<uniform> P: Params;
@group(0) @binding(1) var T0: texture_2d<f32>;
@group(0) @binding(2) var T1: texture_2d<f32>;
@group(0) @binding(3) var T2: texture_2d<f32>;

// Fullscreen triangle: the same three vertices as COMMON's.
@vertex
fn vs(@builtin(vertex_index) vi: u32) -> @builtin(position) vec4<f32> {
    let x = f32(i32(vi / 2u)) * 4.0 - 1.0;
    let y = f32(i32(vi & 1u)) * 4.0 - 1.0;
    return vec4<f32>(x, y, 0.0, 1.0);
}

fn over(dst: vec4<f32>, src: vec4<f32>) -> vec4<f32> {
    let sa = src.a;
    if (sa >= 1.0) { return src; }
    if (sa <= 0.0) { return dst; }
    let da = dst.a;
    let inv = 1.0 - sa;
    // the 8-bit over's shape, its 255-units gone (the u32 overflow guards with them):
    // the accumulator holds premultiplied contributions, as the 8-bit one does
    let rgb = src.rgb * sa + dst.rgb * inv * da;
    let a = sa + da * inv;
    return vec4<f32>(rgb, a);
}

// BLEND MODE of a track (R.62, F-CMP-003) in linear light: the same formula as
// `blend_ch` in kt-engine/src/video.rs and `blend_ch` in composite.wgsl; the inputs are
// clamped to 0..1 only where the formula is one of fractions (screen, overlay, difference) —
// multiply, add, subtract, darken and lighten pass the part above white over.
fn blend_ch(mode: u32, b: f32, a: f32) -> f32 {
    if (mode == 1u) { return b * a; }                       // multiply
    if (mode == 2u) {
        let bc = clamp(b, 0.0, 1.0);
        let ac = clamp(a, 0.0, 1.0);
        return bc + ac - bc * ac;                           // screen
    }
    if (mode == 3u) { return b + a; }                       // add
    if (mode == 4u) { return max(b - a, 0.0); }             // subtract
    if (mode == 5u) { return min(b, a); }                   // darken
    if (mode == 6u) { return max(b, a); }                   // lighten
    if (mode == 7u) {
        let bc = clamp(b, 0.0, 1.0);
        let ac = clamp(a, 0.0, 1.0);
        if (bc <= 0.5) { return 2.0 * bc * ac; }            // overlay
        return 1.0 - 2.0 * (1.0 - bc) * (1.0 - ac);
    }
    if (mode == 8u) { return abs(clamp(b, 0.0, 1.0) - clamp(a, 0.0, 1.0)); } // difference
    return a;                                               // normal
}

// out = lerp(below, blend(below, above), a_above × level). The level and the mode are
// DIFFERENT axes, both after the alpha; a hole (a = 0) leaves the bottom as it was.
fn blend_over(dst: vec4<f32>, src: vec4<f32>, blend_mode: u32, has_alpha: u32, level_k: u32) -> vec4<f32> {
    var sa = 1.0;
    if (has_alpha == 1u) { sa = clamp(src.a, 0.0, 1.0); }
    let k = sa * (f32(level_k) / 4096.0);
    if (k <= 0.0) { return dst; }
    let b = dst.rgb;
    let a = src.rgb;
    let m = vec3<f32>(
        blend_ch(blend_mode, b.r, a.r),
        blend_ch(blend_mode, b.g, a.g),
        blend_ch(blend_mode, b.b, a.b),
    );
    let rgb = b + (m - b) * k;
    let da = dst.a;
    let oa = k + da * (1.0 - k);
    return vec4<f32>(rgb, oa);
}

// scale_alpha_into: a copy of RGB, alpha ×k/4096 WITHOUT rounding; a frame without alpha is
// opaque (A = 1.0).
fn scale_into(c: vec4<f32>, k: u32, has_alpha: u32) -> vec4<f32> {
    var a = 1.0;
    if (has_alpha == 1u) { a = c.a; }
    return vec4<f32>(c.rgb, a * f32(k) / 4096.0);
}

// dissolve_into in linear light (the crossfade, D11): a·(1−k) + b·k, once, no rounding.
fn dis(a: vec4<f32>, b: vec4<f32>, k: u32, a_has: u32, b_has: u32) -> vec4<f32> {
    var av = a;
    var bv = b;
    if (a_has == 0u) { av.a = 1.0; }
    if (b_has == 0u) { bv.a = 1.0; }
    let kf = f32(k) / 4096.0;
    return av * (1.0 - kf) + bv * kf;
}

@fragment
fn fs(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let p = vec2<i32>(floor(pos.xy));
    let mode = P.u0.x;
    let alpha_k = P.u0.y;
    let a_has = P.u0.z;
    let b_has = P.u0.w;
    var dst = vec4<f32>(0.0); // first: the accumulator is transparent black
    if (P.u1.x == 0u) { dst = textureLoad(T0, p, 0); }
    let a = textureLoad(T1, p, 0);
    if (mode == 0u) {
        // alpha_over with the fast branch !has_alpha = a copy of the layer as a whole
        if (a_has == 0u) { return a; }
        return over(dst, a);
    }
    if (mode == 1u) {
        return over(dst, scale_into(a, alpha_k, a_has));
    }
    if (mode == 4u) {
        // BLEND MODE of a track (R.62): the mode number arrives in u1.y
        return blend_over(dst, a, P.u1.y, a_has, alpha_k);
    }
    // mode 2: the crossfade's dissolve of a pair, in linear light (D11); the level on top is
    // scale_alpha_inplace (WITHOUT rounding). The solo fade and the plugin transitions are
    // refused by the host in a deep plan (their encoded form is a later stage).
    let b = textureLoad(T2, p, 0);
    var m = dis(a, b, P.u1.y, a_has, b_has);
    var has = max(a_has, b_has);
    if (alpha_k < 4096u) {
        m.a = m.a * f32(alpha_k) / 4096.0;
        has = 1u;
    }
    if (has == 0u) { return m; }
    return over(dst, m);
}
