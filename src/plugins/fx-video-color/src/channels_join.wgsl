// A channel join (fx-graph-outputs D11): the red channel of T0 (the main input), the green of T1 and the blue of T2
// (each read from its red, as a split's grey picture holds it); u0.x/u0.y — whether green and blue are wired (an
// unwired one is 0). The alpha is opaque here; a wired alpha is the next pass.
@fragment
fn fs(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<u32> {
    let p = vec2<i32>(floor(pos.xy));
    let r = textureLoad(T0, p, 0).r;
    var g = 0u;
    var b = 0u;
    if (P.u0.x != 0u) { g = textureLoad(T1, p, 0).r; }
    if (P.u0.y != 0u) { b = textureLoad(T2, p, 0).r; }
    return vec4<u32>(r, g, b, 255u);
}
