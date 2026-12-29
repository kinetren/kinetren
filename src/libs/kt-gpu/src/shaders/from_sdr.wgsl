// THE PRECISION BOUNDARY's from_sdr half (hdr-sources-to-sdr D15): an 8-BIT reel composed
// inside a deep parent hands its sub-composite over decoded — the working space's own curve
// (the pure 2.4, the D3 kernel's SDR path), the gamut to BT.2020 by TO_2020_FROM_709, the SDR
// white 1.0, no tone map (an SDR frame holds nothing past it). The generator leaves' upload
// decode (D15) runs this pass too.
// T0 = the sub-composite (Rgba8Uint, straight alpha, the working space's encoding), 1:1.
// The target is `DEEP_FORMAT` (Rgba16Float, linear BT.2020, straight alpha). The layout binds
// the input as uint (`DeepPipes::layout_sdr_in`) — the deep main layout binds f32.
// The alpha goes over as the coverage it already is (the kernel's rule: no decode on alpha).

struct Params {
    u0: vec4<u32>,
    u1: vec4<u32>,
    f0: vec4<f32>,
    f1: vec4<f32>,
    m: mat4x4<f32>,
};

@group(0) @binding(0) var<uniform> P: Params;
@group(0) @binding(1) var T0: texture_2d<u32>;

@vertex
fn vs(@builtin(vertex_index) vi: u32) -> @builtin(position) vec4<f32> {
    let x = f32(i32(vi / 2u)) * 4.0 - 1.0;
    let y = f32(i32(vi & 1u)) * 4.0 - 1.0;
    return vec4<f32>(x, y, 0.0, 1.0);
}

// TO_2020_FROM_709, in 16384ths (D3/D10's frozen matrix), rows as f32.
const T0_ROW = vec3<f32>(10279.0, 5395.0, 710.0) / 16384.0;
const T1_ROW = vec3<f32>(1132.0, 15066.0, 186.0) / 16384.0;
const T2_ROW = vec3<f32>(269.0, 1442.0, 14673.0) / 16384.0;

@fragment
fn fs(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let p = vec2<i32>(floor(pos.xy));
    let c = textureLoad(T0, p, 0);
    // the working space's own decode (the D3 kernel's SDR path): the pure 2.4
    let lin = vec3<f32>(
        pow(f32(c.r) / 255.0, 2.4),
        pow(f32(c.g) / 255.0, 2.4),
        pow(f32(c.b) / 255.0, 2.4),
    );
    // the gamut to BT.2020
    let rgb = vec3<f32>(
        dot(T0_ROW, lin),
        dot(T1_ROW, lin),
        dot(T2_ROW, lin),
    );
    // the alpha over as the coverage it already is
    return vec4<f32>(rgb, f32(c.a) / 255.0);
}
