// The final stage of bloom: o + up·s·tint with
// a cap of 255 and TRUNCATION (not rounding).
// T0 = original, T1 = upscaled small mip.
// u0 = (threshold, mode, 0, 0); f0 = (s, tint_r, tint_g, tint_b).
// mode 1: the bloom as an output of its own (fx-graph-outputs D4): the light the glow adds, opaque, truncated as the
// sum is, so the picture plus the bloom (an Add merge) is the glow's line output where nothing clips.
// threshold = 0 and a white tint give the former formula, byte for byte.

@fragment
fn fs(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<u32> {
    let p = vec2<i32>(floor(pos.xy));
    let c = textureLoad(T0, p, 0);
    let u = textureLoad(T1, p, 0);
    let s = P.f0.x;
    let th = i32(P.u0.x);
    // a soft knee by the brightness of the blurred frame (0 means no threshold)
    var wgt = 1.0;
    if (th > 0) {
        let luma = (77 * i32(u.r) + 150 * i32(u.g) + 29 * i32(u.b)) >> 8u;
        wgt = clamp(f32(luma - th) / f32(th), 0.0, 1.0);
    }
    let k = vec3<f32>(s * wgt) * P.f0.yzw / 255.0;
    if (P.u0.y == 1u) {
        let l = vec3<u32>(min(vec3<f32>(f32(u.r) * k.x, f32(u.g) * k.y, f32(u.b) * k.z), vec3<f32>(255.0)));
        return vec4<u32>(l, 255u);
    }
    let rgb = vec3<u32>(vec3<f32>(
        min(f32(c.r) + f32(u.r) * k.x, 255.0),
        min(f32(c.g) + f32(u.g) * k.y, 255.0),
        min(f32(c.b) + f32(u.b) * k.z, 255.0),
    ));
    return vec4<u32>(rgb, c.a);
}
