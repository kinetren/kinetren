// THE 8-BIT ISLAND's close (hdr-sources-to-sdr D12): the island's 8-bit output expanded back to
// the working space's linear light — and where NO channel moved by more than one code from the
// island's own input at that pixel, the input's LINEAR value comes back whole: the highlights
// survive an effect that did nothing to them.
// T0 = the island's deep input (the linear snapshot, Rgba16Float);
// T1 = the island's 8-bit input (the SDR rendition the kernel read);
// T2 = the island's 8-bit output. All 1:1. The layout binds T0 f32, T1/T2 uint
// (`DeepPipes::layout_island`); the target is `DEEP_FORMAT`.

struct Params {
    u0: vec4<u32>,
    u1: vec4<u32>,
    f0: vec4<f32>,
    f1: vec4<f32>,
    m: mat4x4<f32>,
};

@group(0) @binding(0) var<uniform> P: Params;
@group(0) @binding(1) var T0: texture_2d<f32>;
@group(0) @binding(2) var T1: texture_2d<u32>;
@group(0) @binding(3) var T2: texture_2d<u32>;

// Fullscreen triangle: the same three vertices as COMMON's.
@vertex
fn vs(@builtin(vertex_index) vi: u32) -> @builtin(position) vec4<f32> {
    let x = f32(i32(vi / 2u)) * 4.0 - 1.0;
    let y = f32(i32(vi & 1u)) * 4.0 - 1.0;
    return vec4<f32>(x, y, 0.0, 1.0);
}

// TO_2020_FROM_709, in 16384ths (the D3/D10 frozen matrix), rows as f32.
const T0_ROW = vec3<f32>(10279.0, 5395.0, 710.0) / 16384.0;
const T1_ROW = vec3<f32>(1132.0, 15066.0, 186.0) / 16384.0;
const T2_ROW = vec3<f32>(269.0, 1442.0, 14673.0) / 16384.0;

@fragment
fn fs(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let p = vec2<i32>(floor(pos.xy));
    let inp = textureLoad(T1, p, 0);
    let out = textureLoad(T2, p, 0);
    // the kernel's own footprint at this pixel: no channel moved by more than one code — the
    // effect did nothing here, the input's linear value comes back whole
    let moved = max(max(abs(out.r - inp.r), abs(out.g - inp.g)), abs(out.b - inp.b));
    if (moved <= 1u) {
        return textureLoad(T0, p, 0);
    }
    // the expansion: the working space's own 2.4 decode, the gamut to BT.2020, the alpha over
    // as the coverage it already is
    let lin = vec3<f32>(
        pow(f32(out.r) / 255.0, 2.4),
        pow(f32(out.g) / 255.0, 2.4),
        pow(f32(out.b) / 255.0, 2.4),
    );
    let rgb = vec3<f32>(
        dot(T0_ROW, lin),
        dot(T1_ROW, lin),
        dot(T2_ROW, lin),
    );
    return vec4<f32>(rgb, f32(out.a) / 255.0);
}
