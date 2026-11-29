// The Viewer's view of a matte (chroma-key-upgrade D6): the alpha as a picture, opaque. a.y = the mode:
// 0 the matte as grey, 1 the status (under 2 black, over 253 white, what is between tinted: a low half
// dark red, a high half dark green), 2 the screen (the matte of a key asked for its screen-ness).
fn tap_matte_view(v: vec4<f32>, a: vec4<f32>, b: vec4<f32>, c: vec2<f32>) -> vec4<f32> {
    let m = v.w;
    var rgb = vec3<f32>(m);
    if (a.y > 1.5) {
        rgb = vec3<f32>(255.0 - m);
    } else if (a.y > 0.5) {
        if (m < 2.0) { rgb = vec3<f32>(0.0); }
        else if (m > 253.0) { rgb = vec3<f32>(255.0); }
        else if (m < 128.0) { rgb = vec3<f32>(60.0 + m, m * 0.35, m * 0.35); }
        else { rgb = vec3<f32>(m * 0.45, 40.0 + m * 0.6, m * 0.45); }
    }
    return vec4<f32>(rgb, 255.0);
}
