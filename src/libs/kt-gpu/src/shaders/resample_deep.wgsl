// The DEEP twin of resample.wgsl (hdr-sources-to-sdr D11): the same bilinear sampling — the
// same weights and edge clamping — over the linear-light f32 texels, WITHOUT the round and the
// 0..255 clamp (linear light is unbounded above; a bilinear of samples ≥ 0 stays ≥ 0).
// A mirror of bilinear_into (kt-fx/src/video.rs), f32 as the 8-bit one is.
// u0 = (ow, oh, sw, sh); f0 = (x0, y0, cw, ch).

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
    let o = floor(pos.xy);
    let ow = f32(P.u0.x);
    let oh = f32(P.u0.y);
    let sw = i32(P.u0.z);
    let sh = i32(P.u0.w);
    let sx = P.f0.x + (o.x + 0.5) / ow * P.f0.z - 0.5;
    let sy = P.f0.y + (o.y + 0.5) / oh * P.f0.w - 0.5;
    let xf = floor(sx);
    let yf = floor(sy);
    let fx = sx - xf;
    let fy = sy - yf;
    let x = i32(xf);
    let y = i32(yf);
    var acc = vec4<f32>(0.0);
    for (var dy = 0; dy < 2; dy = dy + 1) {
        let wy = select(fy, 1.0 - fy, dy == 0);
        let yi = clamp(y + dy, 0, sh - 1);
        for (var dx = 0; dx < 2; dx = dx + 1) {
            let wx = select(fx, 1.0 - fx, dx == 0);
            let xi = clamp(x + dx, 0, sw - 1);
            acc = acc + textureLoad(T0, vec2<i32>(xi, yi), 0) * (wy * wx);
        }
    }
    return acc;
}
