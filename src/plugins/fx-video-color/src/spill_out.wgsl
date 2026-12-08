// The greenscreen's spill as an extra output (fx-graph-outputs D4): `key_spill` (key_px.wgsl, pasted before this) of
// the barrier's INPUT, the picture before the key and its despill, in every channel as a matte, so a Merge's Matte or
// a grade limited by it reaches the spilled edges and nothing else. f0 = (code, w, es, ·).

@fragment
fn fs(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<u32> {
    let c = textureLoad(T0, vec2<i32>(floor(pos.xy)), 0);
    let s = u32(round(key_spill(vec4<f32>(c), P.f0.x, P.f0.y, P.f0.z)));
    return vec4<u32>(s, s, s, s);
}
