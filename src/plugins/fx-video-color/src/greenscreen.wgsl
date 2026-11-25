// The key at a barrier position: `key_px` (key_px.wgsl, pasted before this) over the frame.
// f0 = (code, w, es, cb), f1 = (cw, bias, rgb24, 0). The despill runs on every pixel, whatever its
// alpha: an edge grown by a negative choke shows no screen.

@fragment
fn fs(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<u32> {
    let c = textureLoad(T0, vec2<i32>(floor(pos.xy)), 0);
    let v = key_px(vec4<f32>(c), P.f0.x, P.f0.y, P.f0.z, P.f0.w, P.f1.x, P.f1.y, P.f1.z);
    return vec4<u32>(round(v));
}
