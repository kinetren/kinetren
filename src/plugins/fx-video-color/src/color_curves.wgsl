// Color Curves (F-CLR-002): the nine curve rows of the passport through ONE table of 768 rows the
// kernel builds in f64 — the four tone maps at rows 0–255 (read by the input code), the hue
// functions at rows 256–511 (R the Hue→Hue shift in turns, G the Hue→Sat factor, B the Hue→Luma
// factor, A the Luma→Sat factor, read at the integer luma), and the Sat→Sat factor at rows
// 512–767 (R, read by the saturation). Stage 1 — the tone curves: lookups and integers only, the
// program's integer luma (color_grade.wgsl), the scale by the luma curve with round half up —
// byte-exact by construction. Stage 2 — the attribute curves in f32, skipped while the five rows
// are at rest (u0.z = 0): a project without them is byte-exact.
@group(0) @binding(4) var T3: texture_2d<f32>;

@fragment
fn fs(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<u32> {
    let p = vec2<i32>(pos.xy);
    let src = textureLoad(T0, p, 0);
    // stage 1: the tone curves
    let r0 = u32(textureLoad(T3, vec2<i32>(i32(src.x), 0), 0).x);
    let g0 = u32(textureLoad(T3, vec2<i32>(i32(src.y), 0), 0).y);
    let b0 = u32(textureLoad(T3, vec2<i32>(i32(src.z), 0), 0).z);
    let y = (77u * r0 + 150u * g0 + 29u * b0) / 256u;
    let ly = u32(textureLoad(T3, vec2<i32>(i32(y), 0), 0).w);
    let sc = vec3<u32>(r0, g0, b0) * 2u * ly + vec3<u32>(y, y, y);
    let den = select(2u * y, 1u, y == 0u);
    let tone = select(sc / den, vec3<u32>(0u), y == 0u);
    var out = vec4<u32>(tone.x, tone.y, tone.z, src.w);
    if (P.u0.z != 0u) {
        // stage 2: the attribute curves (f32, within the point-wise taps' tolerance class)
        let rf = f32(out.x) / 255.0;
        let gf = f32(out.y) / 255.0;
        let bf = f32(out.z) / 255.0;
        let mx = max(rf, max(gf, bf));
        let mn = min(rf, min(gf, bf));
        let v = mx;
        let d = mx - mn;
        let s = select(0.0, d / mx, mx > 0.0 && d > 0.0);
        var h = 0.0;
        if (d > 0.0) {
            let sixth = 1.0 / 6.0;
            h = select(select(select(0.0, (bf - rf) / d * sixth + 2.0 / 6.0, mx == gf), (gf - bf) / d * sixth, mx == rf), (rf - gf) / d * sixth + 4.0 / 6.0, mx == bf);
            h = h - floor(h);
        }
        let hi = i32(round(h * 255.0));
        let li = i32(y);
        let si = i32(round(s * 255.0));
        let rowh = textureLoad(T3, vec2<i32>(256 + hi, 0), 0);
        let ls = textureLoad(T3, vec2<i32>(256 + li, 0), 0).w;
        let ss = textureLoad(T3, vec2<i32>(512 + si, 0), 0).x;
        let s2 = clamp(s * rowh.y * ls * ss, 0.0, 1.0);
        let v2 = clamp(v * rowh.z, 0.0, 1.0);
        let h2 = fract(h + rowh.x);
        // HSV back to RGB, rounded once
        let c = v2 * s2;
        let hp = h2 * 6.0;
        let x = c * (1.0 - abs(fract(hp * 0.5) * 2.0 - 1.0));
        let m = v2 - c;
        var rgb = vec3<f32>(0.0);
        if (hp < 1.0) {
            rgb = vec3<f32>(c, x, 0.0);
        } else if (hp < 2.0) {
            rgb = vec3<f32>(x, c, 0.0);
        } else if (hp < 3.0) {
            rgb = vec3<f32>(0.0, c, x);
        } else if (hp < 4.0) {
            rgb = vec3<f32>(0.0, x, c);
        } else if (hp < 5.0) {
            rgb = vec3<f32>(x, 0.0, c);
        } else {
            rgb = vec3<f32>(c, 0.0, x);
        }
        let r2 = vec3<u32>(round((rgb + vec3<f32>(m)) * 255.0));
        out = vec4<u32>(r2.x, r2.y, r2.z, src.w);
    }
    return out;
}
