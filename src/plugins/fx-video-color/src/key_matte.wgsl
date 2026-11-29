// One step of the matte's choke or soften: the alpha of three texels along a line, the colour as it is.
// u0.xy — the step in texels, signed. u0.z = 0 the largest, 1 the least, 2 the weighted mean: u0.w of 256 each side.
// A choke's steps grow (1, 3, 9, 27…), so a reach of 34 is four passes a line; a soften's double from one,
// so a wide blur is a few passes and has no holes.

@fragment
fn fs(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<u32> {
    let p = vec2<i32>(floor(pos.xy));
    let d = vec2<i32>(P.u0.xy);
    let last = vec2<i32>(textureDimensions(T0)) - vec2<i32>(1);
    let c = textureLoad(T0, p, 0);
    let l = textureLoad(T0, clamp(p - d, vec2<i32>(0), last), 0).a;
    let r = textureLoad(T0, clamp(p + d, vec2<i32>(0), last), 0).a;
    let w = P.u0.w;
    var a = (w * (l + r) + (256u - 2u * w) * c.a + 128u) / 256u;
    if (P.u0.z == 0u) { a = max(c.a, max(l, r)); }
    else if (P.u0.z == 1u) { a = min(c.a, min(l, r)); }
    return vec4<u32>(c.rgb, a);
}
