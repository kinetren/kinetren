// The vignette as a barrier for its OUTPUT (fx-graph-outputs D12): `tap_vignette` (vignette.wgsl, pasted before this)
// called as the tap's own generated pass calls it, the same uniforms and the same rounding, so the line is the tap's
// byte for byte. u0.x = 1: the mask, the factor the vignette multiplies by, in every channel as a matte.
// f0 = (0, strength, radius, softness), f1 = (0, 0, stage w, stage h).

@fragment
fn fs(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<u32> {
    if (P.u0.x == 1u) {
        let m = tap_vignette(vec4<f32>(255.0), P.f0, P.f1, floor(pos.xy));
        let s = u32(clamp(round(m.x), 0.0, 255.0));
        return vec4<u32>(s, s, s, s);
    }
    let t = textureLoad(T0, vec2<i32>(pos.xy), 0);
    let v = tap_vignette(vec4<f32>(f32(t.x), f32(t.y), f32(t.z), f32(t.w)), P.f0, P.f1, floor(pos.xy));
    return vec4<u32>(clamp(round(v), vec4<f32>(0.0), vec4<f32>(255.0)));
}
