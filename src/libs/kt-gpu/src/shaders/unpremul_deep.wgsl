// The DEEP twin of unpremul.wgsl (hdr-sources-to-sdr D11): straight rgb from premultiplied in
// linear light, rgb/a without rounding — the 8-bit `(rgb * 255 + a/2) / a` with its 255-units
// and rounding gone. The embedding boundary's conversion, and the composite accumulator's.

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
    let p = vec2<i32>(pos.xy);
    let t = textureLoad(T0, p, 0);
    let a = t.w;
    if (a >= 1.0) {
        return t;
    }
    if (a <= 0.0) {
        return vec4<f32>(0.0);
    }
    return vec4<f32>(t.rgb / a, a);
}
