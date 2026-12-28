// The DEEP twin of mirror.wgsl (hdr-sources-to-sdr D11): a pure permutation of indices —
// the same load at the flipped coordinates, f32 linear light, no arithmetic at all.
// u0 = (w, h, horizontal, vertical).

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
    let w = i32(P.u0.x);
    let h = i32(P.u0.y);
    var sx = p.x;
    var sy = p.y;
    if (P.u0.z == 1u) { sx = w - 1 - p.x; }
    if (P.u0.w == 1u) { sy = h - 1 - p.y; }
    return textureLoad(T0, vec2<i32>(sx, sy), 0);
}
