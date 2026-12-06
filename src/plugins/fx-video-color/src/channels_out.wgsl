// A channel of the picture as an output of its own (fx-graph-outputs D4, D11): u0.x the channel (0 red, 1 green, 2 blue,
// 3 alpha). A colour channel is an opaque grey picture; the alpha is a matte (its value in every channel, as a key's
// matte), so a Merge's Matte reads it by luma or by alpha alike. The bytes are the picture's own: a join puts them back.
@fragment
fn fs(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<u32> {
    let c = textureLoad(T0, vec2<i32>(floor(pos.xy)), 0);
    let v = c[P.u0.x];
    if (P.u0.x == 3u) {
        return vec4<u32>(v, v, v, v);
    }
    return vec4<u32>(v, v, v, 255u);
}
