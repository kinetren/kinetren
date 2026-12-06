// The keyed picture's matte as an extra output (fx-graph-outputs D4): its alpha in every channel, so a Merge's
// Matte reads it by luma or by alpha alike and the Viewer's matte view draws it as the key's own alpha.

@fragment
fn fs(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<u32> {
    let a = textureLoad(T0, vec2<i32>(floor(pos.xy)), 0).a;
    return vec4<u32>(a, a, a, a);
}
