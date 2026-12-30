// The DEEP twin of layer_mix.wgsl's COVERAGE branch (hdr-sources-to-sdr D11+D15): a slot mask's
// or a matte's per-pixel weight, the wet/dry mix by the 8-bit uint coverage — the plain
// `layer_mix_deep.wgsl` keeps the k mix and its f32 T2 (the coverage cannot bind there). The
// same formula as the 8-bit text, its rounding gone. The whole text is the twin of
// layer_mix.wgsl; the k arm never runs in this pipe (the host dispatches by_coverage=1 here
// only) and is kept for the texts to stay twins.
// T0 = dry side, T1 = wet (texture_2d<f32>), T2 = the coverage (texture_2d<u32>, the byte in .r).
// u0 = (k, dry_has_alpha, wet_has_alpha, by_coverage).

@group(0) @binding(0) var<uniform> P: Params;
@group(0) @binding(1) var T0: texture_2d<f32>;
@group(0) @binding(2) var T1: texture_2d<f32>;
@group(0) @binding(3) var T2: texture_2d<u32>;

struct Params {
    u0: vec4<u32>,
    u1: vec4<u32>,
    f0: vec4<f32>,
    f1: vec4<f32>,
    m: mat4x4<f32>,
};

// Fullscreen triangle: the same three vertices as COMMON's.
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
    if (P.u0.w == 1u) {
        let m = f32(textureLoad(T2, p, 0).r) / 255.0;
        return a * (1.0 - m) + b * m;
    }
    let k = f32(P.u0.x) / 4096.0;
    return a * (1.0 - k) + b * k;
}
