// The DEEP twin of grid_tile.wgsl (hdr-sources-to-sdr D11): the replicate half of the tile
// path, a pure PERMUTATION of the deep f32 texels (a mirror of `kt_fx::geom::exec_geom_cpu`
// when `GeomProgram::tile` is set). T0 is the cell at the grid's origin, computed by the deep
// fused pass (`GeomProgram::tile_program`, cw×ch). Integer `textureLoad`, no filtering — every
// pixel inside the grid IS a texel of the tile. Outside the grid: opaque black in the deep
// form, what the Fold gives there (`Mapped::Black`).
// u0 = (offx, offy, cw, ch), u1 = (cols, rows, 0, 0).

@group(0) @binding(0) var<uniform> P: Params;
@group(0) @binding(1) var T0: texture_2d<f32>;

struct Params {
    u0: vec4<u32>,
    u1: vec4<u32>,
    f0: vec4<f32>,
    f1: vec4<f32>,
    m: mat4x4<f32>,
};

// Fullscreen triangle: the same three vertices as COMMON's.
@vertex
fn vs(@builtin(vertex_index) vi: u32) -> @builtin(position) vec4<f32> {
    let x = f32(i32(vi / 2u)) * 4.0 - 1.0;
    let y = f32(i32(vi & 1u)) * 4.0 - 1.0;
    return vec4<f32>(x, y, 0.0, 1.0);
}

@fragment
fn fs(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let p = vec2<i32>(floor(pos.xy));
    let off = vec2<i32>(i32(P.u0.x), i32(P.u0.y));
    let cell = vec2<i32>(i32(P.u0.z), i32(P.u0.w));
    let grid = cell * vec2<i32>(i32(P.u1.x), i32(P.u1.y));
    let d = p - off;
    if (d.x < 0 || d.y < 0 || d.x >= grid.x || d.y >= grid.y) {
        return vec4<f32>(0.0, 0.0, 0.0, 1.0);
    }
    return textureLoad(T0, d % cell, 0);
}
