// The DEEP twin of mask.wgsl (hdr-sources-to-sdr D11): the frame's alpha times the coverage,
// WITHOUT the round to a byte — the alpha stays the f32 of the linear frame. The coverage is
// NOT deep: it stays the CPU rasterizer's 8-bit uint texture (D15), so this pass binds its own
// layout (`DeepPipes::layout_cov_a`: T1 is the uint) — the deep layout binds f32 everywhere.
// T0 = the frame (texture_2d<f32>), T1 = the coverage (texture_2d<u32>, the byte in .r).
// u0 = (frame_has_alpha, 0, 0, 0).

@group(0) @binding(0) var<uniform> P: Params;
@group(0) @binding(1) var T0: texture_2d<f32>;
@group(0) @binding(2) var T1: texture_2d<u32>;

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
    if (P.u0.x == 0u) { a.a = 1.0; }
    let m = f32(textureLoad(T1, p, 0).r);
    a.a = a.a * m / 255.0;
    return a;
}
