// A channel of the picture as an output of its own (fx-graph-outputs D4, D11): u0.x the channel (0 red, 1 green, 2 blue,
// 3 alpha); u0.y = 1 the Y, Cb, Cr split (BT.709, full range, Cb and Cr centred on 128) in place of red, green, blue.
// A colour channel is an opaque grey picture; the alpha is a matte (its value in every channel, as a key's matte), so a
// Merge's Matte reads it by luma or by alpha alike. In RGB the bytes are the picture's own: a join puts them back.
@fragment
fn fs(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<u32> {
    let c = textureLoad(T0, vec2<i32>(floor(pos.xy)), 0);
    var v = c[P.u0.x];
    if (P.u0.x == 3u) {
        return vec4<u32>(v, v, v, v);
    }
    if (P.u0.y == 1u) {
        let f = vec3<f32>(c.rgb);
        let y = dot(f, vec3<f32>(0.2126, 0.7152, 0.0722));
        var e = y;
        if (P.u0.x == 1u) { e = (f.z - y) / 1.8556 + 128.0; }
        else if (P.u0.x == 2u) { e = (f.x - y) / 1.5748 + 128.0; }
        v = u32(clamp(round(e), 0.0, 255.0));
    }
    return vec4<u32>(v, v, v, 255u);
}
