// Color Curves DEEP (color-curves B.1, hdr-sources-to-sdr D12): the plugin's own deep pass —
// self-contained (its header carries the bindings of the f32 form, like the deep taps'). The
// encoded extended values at the read (`enc`, an SDR pixel lands on the number the 8-bit kernel
// reads, a highlight past 255), stage 1 on them — the four tone maps of table 0 read by the
// TWO-ROW interpolation at the index `code*4` (4096 rows over the codes 0..1024, the row at
// `r/4`; above the range the last row), the same integer-luma formula in f32, the scale `ly/y`
// with no round — then ONE decode to linear light and stage 2 there: the HSV of the linear
// stage-1 colour, the factors of table 1 (rows 0..=255 the hue rows `[hue_hue, hue_sat,
// hue_lum, lum_sat]`, rows 256..=511 the saturation rows), the saturation clamped, the value
// factor UNCLAMPED past 1.0 (a lifted highlight scales), written linear with the alpha through.
struct Params {
    u0: vec4<u32>,
    u1: vec4<u32>,
    f0: vec4<f32>,
    f1: vec4<f32>,
    m: mat4x4<f32>,
};
@group(0) @binding(0) var<uniform> P: Params;
@group(0) @binding(1) var T0: texture_2d<f32>;
@group(0) @binding(4) var TT: texture_2d<f32>;
@group(0) @binding(5) var TA: texture_2d<f32>;

@vertex
fn vs(@builtin(vertex_index) vi: u32) -> @builtin(position) vec4<f32> {
    let x = f32(i32(vi / 2u)) * 4.0 - 1.0;
    let y = f32(i32(vi & 1u)) * 4.0 - 1.0;
    return vec4<f32>(x, y, 0.0, 1.0);
}

fn enc_ch(x: f32) -> f32 {
    let s = select(-1.0, 1.0, x >= 0.0);
    return s * pow(abs(x), 1.0 / 2.4) * 255.0;
}
fn dec_rgb(v: vec3<f32>) -> vec3<f32> {
    let s = select(vec3<f32>(-1.0), vec3<f32>(1.0), v >= vec3<f32>(0.0));
    return s * pow(abs(v) / 255.0, vec3<f32>(2.4));
}

/// The tone row at the encoded code `e`: the two rows at the index `e*4` mixed in f32 (the
/// identity's rows are collinear, its read exact for every code — the design D4's measure).
fn tone_row(e: f32) -> vec4<f32> {
    let ef = clamp(e, 0.0, 1024.0) * 4.0;
    let f = floor(ef);
    let i = min(f, 4095.0);
    let a = textureLoad(TT, vec2<i32>(i32(i), 0), 0);
    let b = textureLoad(TT, vec2<i32>(i32(min(i + 1.0, 4095.0)), 0), 0);
    return mix(a, b, vec4<f32>(ef - f));
}

@fragment
fn fs(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let t = textureLoad(T0, vec2<i32>(pos.xy), 0);
    let e = vec3<f32>(enc_ch(t.r), enc_ch(t.g), enc_ch(t.b));
    // stage 1: the tone curves, on the encoded values (two-row interpolation)
    let r0 = tone_row(e.x).x;
    let g0 = tone_row(e.y).y;
    let b0 = tone_row(e.z).z;
    let y = (77.0 * r0 + 150.0 * g0 + 29.0 * b0) / 256.0;
    let ly = tone_row(y).w;
    let k = select(0.0, ly / y, y > 0.0);
    // ONE decode: the attribute stage works on the linear light
    let lin = dec_rgb(vec3<f32>(r0, g0, b0) * k);
    var out = lin;
    if (P.u0.z != 0u) {
        // stage 2: the attribute curves on linear light
        let mx = max(lin.x, max(lin.y, lin.z));
        let mn = min(lin.x, min(lin.y, lin.z));
        let v = mx;
        let d = mx - mn;
        let s = select(0.0, d / mx, mx > 0.0 && d > 0.0);
        var h = 0.0;
        if (d > 0.0) {
            let sixth = 1.0 / 6.0;
            h = select(select(select(0.0, (lin.z - lin.x) / d * sixth + 2.0 / 6.0, mx == lin.y), (lin.y - lin.z) / d * sixth, mx == lin.x), (lin.x - lin.y) / d * sixth + 4.0 / 6.0, mx == lin.z);
            h = h - floor(h);
        }
        let hi = i32(round(h * 255.0));
        let yl = 0.2126 * lin.x + 0.7152 * lin.y + 0.0722 * lin.z;
        let li = clamp(i32(round(yl * 255.0)), 0, 255);
        let si = clamp(i32(round(s * 255.0)), 0, 255);
        let rowh = textureLoad(TA, vec2<i32>(hi, 0), 0);
        let ls = textureLoad(TA, vec2<i32>(li, 0), 0).w;
        let ss = textureLoad(TA, vec2<i32>(256 + si, 0), 0).x;
        let s2 = clamp(s * rowh.y * ls * ss, 0.0, 1.0);
        let v2 = v * rowh.z;
        let h2 = fract(h + rowh.x);
        // HSV back to RGB in linear light; the value factor left unclamped past 1.0
        let c = v2 * s2;
        let hp = h2 * 6.0;
        let x = c * (1.0 - abs(fract(hp * 0.5) * 2.0 - 1.0));
        let m = v2 - c;
        var rgb = vec3<f32>(0.0);
        if (hp < 1.0) {
            rgb = vec3<f32>(c, x, 0.0);
        } else if (hp < 2.0) {
            rgb = vec3<f32>(x, c, 0.0);
        } else if (hp < 3.0) {
            rgb = vec3<f32>(0.0, c, x);
        } else if (hp < 4.0) {
            rgb = vec3<f32>(0.0, x, c);
        } else if (hp < 5.0) {
            rgb = vec3<f32>(x, 0.0, c);
        } else {
            rgb = vec3<f32>(c, 0.0, x);
        }
        out = rgb + vec3<f32>(m);
    }
    return vec4<f32>(out, t.a);
}
