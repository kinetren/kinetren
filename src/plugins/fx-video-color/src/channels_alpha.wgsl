// The channel join's alpha (fx-graph-outputs D11): the joined colours of T0 with the alpha read from T1's red.
@fragment
fn fs(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<u32> {
    let p = vec2<i32>(floor(pos.xy));
    let c = textureLoad(T0, p, 0);
    return vec4<u32>(c.rgb, textureLoad(T1, p, 0).r);
}
