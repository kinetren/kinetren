// The greenscreen's formula (chroma-key-upgrade D2, D5): ONE text, pasted into the tap of the fused
// geometry pass and into the barrier's first pass. v — straight RGBA in code values.
// code = perm + 6·despill: perm names (k, a, b), the leading channel of the key colour and the other two
// (0 rgb, 1 rbg, 2 grb, 3 gbr, 4 brg, 5 bgr); despill 0 restore, 1 replace, 2 subtract.
// es — the key colour's own excess, 0: the key colour has no leading channel, and closeness in luma and
// chroma keys it. cb, cw — the subject's and the screen's ends of the ramp. rgb24 — the replacement
// colour, or the key colour itself in the neutral branch.

fn key_rgb24(x: f32) -> vec3<f32> {
    let u = u32(x);
    return vec3<f32>(f32(u >> 16u), f32((u >> 8u) & 255u), f32(u & 255u));
}

// Rec.709 by integer weights: luma, and the two chroma differences of the same scale.
fn key_ycc(c: vec3<f32>) -> vec3<f32> {
    let y = dot(c, vec3<f32>(54.0, 183.0, 19.0)) / 256.0;
    return vec3<f32>(y, (c.z - y) / 1.8556, (c.x - y) / 1.5748);
}

fn key_px(v: vec4<f32>, code: f32, w: f32, es: f32, cb: f32, cw: f32, bias: f32, rgb24: f32) -> vec4<f32> {
    let packed = u32(code);
    let perm = packed % 6u;
    let mode = packed / 6u;
    let k = perm / 2u;
    // (k, a, b) of the pixel, with no dynamic index (FXC)
    var kab = v.xyz;
    if (perm == 1u) { kab = v.xzy; }
    else if (perm == 2u) { kab = v.yxz; }
    else if (perm == 3u) { kab = v.yzx; }
    else if (perm == 4u) { kab = v.zxy; }
    else if (perm == 5u) { kab = v.zyx; }
    var e = 0.0;
    var m = 0.0;
    if (es > 0.0) {
        e = kab.x - (w * kab.y + (1.0 - w) * kab.z);
        m = clamp(e / es, 0.0, 1.0);
    } else {
        let d = abs(key_ycc(v.xyz) - key_ycc(key_rgb24(rgb24)));
        m = 1.0 - max(d.x, max(d.y, d.z)) / 255.0;
    }
    let t = clamp((cw - m) / (cw - cb), 0.0, 1.0);
    var rgb = v.xyz;
    let x = max(e, 0.0) * bias;
    if (x > 0.0) {
        let lead = vec3<f32>(f32(k == 0u), f32(k == 1u), f32(k == 2u));
        rgb = rgb - lead * x;
        if (mode == 0u) {
            rgb = rgb + vec3<f32>(dot(lead, vec3<f32>(0.2126, 0.7152, 0.0722)) * x);
        } else if (mode == 1u) {
            rgb = rgb + key_rgb24(rgb24) * (x / 255.0);
        }
        rgb = clamp(rgb, vec3<f32>(0.0), vec3<f32>(255.0));
    }
    return vec4<f32>(rgb, v.w * t);
}

// The spill (fx-graph-outputs D4): the key colour's excess in the pixel, the amount a despill at full strength takes
// from its leading channel, in code values; 0 in the neutral branch (no leading channel, nothing to despill).
fn key_spill(v: vec4<f32>, code: f32, w: f32, es: f32) -> f32 {
    if (es <= 0.0) { return 0.0; }
    let perm = u32(code) % 6u;
    var kab = v.xyz;
    if (perm == 1u) { kab = v.xzy; }
    else if (perm == 2u) { kab = v.yxz; }
    else if (perm == 3u) { kab = v.yzx; }
    else if (perm == 4u) { kab = v.zxy; }
    else if (perm == 5u) { kab = v.zyx; }
    return clamp(kab.x - (w * kab.y + (1.0 - w) * kab.z), 0.0, 255.0);
}
