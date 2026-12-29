// The DEEP twin of layer_mix.wgsl (hdr-sources-to-sdr D11): the wet/dry mix in linear light —
// a mirror of `dissolve_into`'s f32 twin (the same formula, a separate pass: the mix happens
// INSIDE the layer's chain, not at the composite). No rounding.
//
// T0 = dry side (the state BEFORE the layer's contribution), T1 = wet (after).
// u0 = (k, dry_has_alpha, wet_has_alpha, by_coverage).
//
// The by_coverage arm (a slot mask's per-pixel weight from T2) is NOT in the deep text: the
// coverage texture is 8-bit `Rgba8Uint` (D15) and the deep layout binds f32 — it lives in
// `layer_mix_cov_deep.wgsl` on the coverage's own layout, and the host dispatches a MaskMix
// and a matte's mix there.

@group(0) @binding(0) var<uniform> P: Params;
@group(0) @binding(1) var T0: texture_2d<f32>;
@group(0) @binding(2) var T1: texture_2d<f32>;
@group(0) @binding(3) var T2: texture_2d<f32>;

struct Params {
    u0: vec4<u32>,
    u1: vec4<u32>,
    f0: vec4<f32>,
    f1: vec4<f32>,
    m: mat4x4<f32>,
};

@vertex
fn vs(@builtin(vertex_index) vi: u32) -> @builtin(position) vec4<f32> {
    let x = f32(i32(vi / 2u)) * 4.0 - 1.0;
    let y = f32(i32(vi & 1u)) * 4.0 - 1.0;
    return vec4<f32>(x, y, 0.0, 1.0);
}

@fragment
fn fs(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let p = vec2<i32>(floor(pos.xy));
    var a = textureLoad(T0, p, 0);
    var b = textureLoad(T1, p, 0);
    if (P.u0.y == 0u) { a.a = 1.0; }
    if (P.u0.z == 0u) { b.a = 1.0; }
    let k = f32(P.u0.x) / 4096.0;
    return a * (1.0 - k) + b * k;
}
