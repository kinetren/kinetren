// Greenscreen as a TAP of the fused geometry pass: `key_px` (key_px.wgsl, pasted before this) in the f32
// continuum, rounded once at the end. a.yzw = (code, w, es), b = (cb, cw, bias, rgb24).

fn tap_greenscreen(v: vec4<f32>, a: vec4<f32>, b: vec4<f32>, c: vec2<f32>) -> vec4<f32> {
    return key_px(v, a.y, a.z, a.w, b.x, b.y, b.z, b.w);
}
