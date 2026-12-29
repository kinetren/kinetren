// The DEEP twin of matte.wgsl (hdr-sources-to-sdr D11): a Merge's coverage made from a picture
// in linear light. The same integer coefficients of the 8-bit luma (54/183/19 over 256 — the
// twin's rule) as f32; the intermediate byte quantization is gone, the ONE round lands where
// the coverage itself is stored — the byte the mix reads (D15: the coverage stays 8-bit uint,
// this pass writes `Rgba8Uint` like its 8-bit twin; only its input is the deep f32 frame, so it
// binds `DeepPipes::layout_cov_a` like the mask does).
// T0 = the matte frame (texture_2d<f32>). u0 = (by, has_alpha, k, 0): by 0 alpha, 1 luma,
// 2 inverted alpha, 3 inverted luma; k the Merge's mix (0..4096).

@group(0) @binding(0) var<uniform> P: Params;
@group(0) @binding(1) var T0: texture_2d<f32>;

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
fn fs(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<u32> {
    let p = vec2<i32>(floor(pos.xy));
    let c = textureLoad(T0, p, 0);
    var a = c.a;
    if (P.u0.y == 0u) { a = 1.0; }
    var m = a;
    if (P.u0.x == 1u || P.u0.x == 3u) {
        m = (54.0 * c.r + 183.0 * c.g + 19.0 * c.b) / 256.0;
    }
    if (P.u0.x >= 2u) { m = 1.0 - m; }
    // a coverage is a mix weight: the linear luma can stand past white, the weight cannot
    m = clamp(m, 0.0, 1.0);
    let cov = u32(round(m * f32(P.u0.z) / 4096.0 * 255.0));
    return vec4<u32>(cov, 0u, 0u, 255u);
}
