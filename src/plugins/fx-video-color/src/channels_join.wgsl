// A channel join (fx-graph-outputs D11): the red channel of T0 (the main input), the green of T1 and the blue of T2
// (each read from its red, as a split's grey picture holds it); u0.x/u0.y — whether green and blue are wired (an
// unwired one is 0). u0.z = 1 joins Y, Cb, Cr (BT.709, full range) in their place: an unwired Cb or Cr is 128, no
// colour. The alpha is opaque here; a wired alpha is the next pass.
@fragment
fn fs(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<u32> {
    let p = vec2<i32>(floor(pos.xy));
    let r = textureLoad(T0, p, 0).r;
    var neutral = 0u;
    if (P.u0.z == 1u) { neutral = 128u; }
    var g = neutral;
    var b = neutral;
    if (P.u0.x != 0u) { g = textureLoad(T1, p, 0).r; }
    if (P.u0.y != 0u) { b = textureLoad(T2, p, 0).r; }
    if (P.u0.z == 1u) {
        let y = f32(r);
        let rr = y + 1.5748 * (f32(b) - 128.0);
        let bb = y + 1.8556 * (f32(g) - 128.0);
        let gg = (y - 0.2126 * rr - 0.0722 * bb) / 0.7152;
        let c = vec3<u32>(clamp(round(vec3<f32>(rr, gg, bb)), vec3<f32>(0.0), vec3<f32>(255.0)));
        return vec4<u32>(c, 255u);
    }
    return vec4<u32>(r, g, b, 255u);
}
