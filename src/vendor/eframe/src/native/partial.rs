//! kinetren patch (partial-repaint, D2): the window's picture is kept in a texture of the surface's size, a frame draws
//! only its damage into it, and every painted frame presents the whole kept texture through one quad. wgpu gives no
//! buffer age and an acquired surface texture holds undefined contents, so the window's picture has to live here.
//!
//! The pieces are plain functions over a device, a queue and egui-wgpu's `Renderer`, so a headless test (t4482) drives
//! the same code the window does.

use egui::epaint::{ClippedPrimitive, ClippedShape, Shape};
use egui::{Rect, TextureId};
use egui_wgpu::wgpu;

/// The kept target of one viewport: the window's picture between frames.
pub struct Kept {
    texture: wgpu::Texture,
    view: wgpu::TextureView,
    /// The id the present's quad draws it by.
    pub id: TextureId,
    /// Its size in pixels: the surface's.
    pub size: [u32; 2],
    /// Its format: the surface's.
    pub format: wgpu::TextureFormat,
}

impl Kept {
    /// A kept target of the surface's size and format, registered with the renderer with `Nearest` sampling: the
    /// present reads each stored texel at its own pixel centre.
    pub fn new(device: &wgpu::Device, renderer: &mut egui_wgpu::Renderer, size: [u32; 2], format: wgpu::TextureFormat) -> Kept {
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("kinetren_kept"),
            size: wgpu::Extent3d { width: size[0].max(1), height: size[1].max(1), depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        let id = renderer.register_native_texture_with_sampler_options(
            device,
            &view,
            wgpu::SamplerDescriptor {
                label: Some("kinetren_kept"),
                mag_filter: wgpu::FilterMode::Nearest,
                min_filter: wgpu::FilterMode::Nearest,
                ..Default::default()
            },
        );
        Kept { texture, view, id, size, format }
    }

    /// Unregister and destroy: on a re-create and when the viewport closes, so a resize leaks nothing.
    pub fn free(self, renderer: &mut egui_wgpu::Renderer) {
        renderer.free_texture(&self.id);
        self.texture.destroy();
    }

    /// The texture (a test reads it back).
    pub fn texture(&self) -> &wgpu::Texture {
        &self.texture
    }
}

/// A damage rectangle in physical pixels, whole numbers.
pub type PxRect = Rect;

/// Draw `prims` into the kept target and SUBMIT the encoder (the present's `update_buffers` writes the same shared
/// buffers from offset 0: an unsubmitted pass would draw the quad's vertices).
///
/// `damage == None` is a full frame: the pass clears, as the painter's does. `Some(rects)` keeps what is there
/// (`LoadOp::Load`) and, per rectangle, draws a clear-colour rectangle and then every primitive clipped to it; the
/// rectangles are disjoint, so no pixel is drawn twice. `prims` are then only the primitives of the shapes whose grown
/// rectangle meets the damage, tessellated with their own clips ([`subset`]).
#[allow(clippy::too_many_arguments)]
pub fn draw(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    renderer: &mut egui_wgpu::Renderer,
    kept: &Kept,
    prims: &[ClippedPrimitive],
    damage: Option<&[PxRect]>,
    clear: [f32; 4],
    pixels_per_point: f32,
) {
    let screen = egui_wgpu::ScreenDescriptor { size_in_pixels: kept.size, pixels_per_point };
    let clipped;
    let jobs: &[ClippedPrimitive] = match damage {
        None => prims,
        Some(rects) => {
            clipped = clip_to(prims, rects, clear, pixels_per_point, kept.size);
            &clipped
        }
    };
    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("kinetren_kept") });
    let user = renderer.update_buffers(device, queue, &mut encoder, jobs, &screen);
    {
        let load = match damage {
            None => wgpu::LoadOp::Clear(wgpu::Color { r: clear[0] as f64, g: clear[1] as f64, b: clear[2] as f64, a: clear[3] as f64 }),
            Some(_) => wgpu::LoadOp::Load,
        };
        let pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("kinetren_kept"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &kept.view,
                resolve_target: None,
                ops: wgpu::Operations { load, store: wgpu::StoreOp::Store },
                depth_slice: None,
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        renderer.render(&mut pass.forget_lifetime(), jobs, &screen);
    }
    queue.submit(user.into_iter().chain([encoder.finish()]));
}

/// Per damage rectangle (pixels): a clear-colour rectangle, then every primitive clipped to it, in the primitives'
/// order. With an opaque clear the rectangle equals the pass's `LoadOp::Clear` (egui's blend is `One,
/// OneMinusSrcAlpha`). A clip in points round-trips to the same scissor: rounding is monotonic, so the scissor of
/// `clip ∩ rect/ppp` is the full frame's scissor met with the whole-pixel rectangle.
fn clip_to(prims: &[ClippedPrimitive], rects: &[PxRect], clear: [f32; 4], ppp: f32, size: [u32; 2]) -> Vec<ClippedPrimitive> {
    let to_pt = |r: &PxRect| Rect::from_min_max((r.min.to_vec2() / ppp).to_pos2(), (r.max.to_vec2() / ppp).to_pos2());
    let screen = Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(size[0] as f32, size[1] as f32) / ppp);
    let colour = egui::Color32::from_rgba_premultiplied(
        (clear[0] * 255.0).round() as u8,
        (clear[1] * 255.0).round() as u8,
        (clear[2] * 255.0).round() as u8,
        (clear[3] * 255.0).round() as u8,
    );
    let mut out = Vec::with_capacity(rects.len() * (prims.len() + 1));
    for r in rects {
        let mut mesh = egui::epaint::Mesh::default();
        mesh.add_colored_rect(screen, colour);
        out.push(ClippedPrimitive { clip_rect: to_pt(r), primitive: egui::epaint::Primitive::Mesh(mesh) });
    }
    for p in prims {
        for r in rects {
            let c = p.clip_rect.intersect(to_pt(r));
            if c.is_positive() {
                out.push(ClippedPrimitive { clip_rect: c, primitive: p.primitive.clone() });
            }
        }
    }
    // the clear rectangles first, then the primitives in order: a pixel lies in one rectangle, so its primitives
    // come in the full frame's order
    out
}

/// The present: one full-window mesh of the kept target, its UVs spanning the texture, white.
pub fn quad(kept: &Kept, pixels_per_point: f32) -> ClippedPrimitive {
    let rect = Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(kept.size[0] as f32, kept.size[1] as f32) / pixels_per_point);
    let mut mesh = egui::epaint::Mesh::with_texture(kept.id);
    mesh.add_rect_with_uv(rect, Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), egui::Color32::WHITE);
    ClippedPrimitive { clip_rect: rect, primitive: egui::epaint::Primitive::Mesh(mesh) }
}

/// A shape's area in whole pixels, as a damage sees it: its visual bounds met with its clip, a path or a line grown by
/// its FULL stroke width (a sharp miter reaches past epaint's half), then by the feathering, rounded outward. `None`:
/// it draws nothing.
pub fn grown(s: &ClippedShape, feathering_px: f32, ppp: f32) -> Option<PxRect> {
    let extra = stroke_extra(&s.shape);
    let r = s.shape.visual_bounding_rect().expand(extra).intersect(s.clip_rect);
    if !r.is_positive() {
        return None;
    }
    let f = feathering_px.max(0.0) + 1.0;
    Some(Rect::from_min_max(
        egui::pos2((r.min.x * ppp - f).floor(), (r.min.y * ppp - f).floor()),
        egui::pos2((r.max.x * ppp + f).ceil(), (r.max.y * ppp + f).ceil()),
    ))
}

/// The other half of a stroke a path, a line or a curve may reach with a sharp join.
fn stroke_extra(s: &Shape) -> f32 {
    match s {
        Shape::Path(p) => p.stroke.width * 0.5,
        Shape::LineSegment { stroke, .. } => stroke.width * 0.5,
        Shape::QuadraticBezier(b) => b.stroke.width * 0.5,
        Shape::CubicBezier(b) => b.stroke.width * 0.5,
        Shape::Vec(v) => v.iter().map(stroke_extra).fold(0.0, f32::max),
        _ => 0.0,
    }
}

/// The shapes whose grown rectangle meets the damage, each with its ORIGINAL clip (never narrow a clip before
/// tessellating: `coarse_tessellation_culling` would drop a shape the full frame draws).
pub fn subset(shapes: &[ClippedShape], damage: &[PxRect], feathering_px: f32, ppp: f32) -> Vec<ClippedShape> {
    shapes
        .iter()
        .filter(|s| grown(s, feathering_px, ppp).is_some_and(|g| damage.iter().any(|d| d.intersects(g))))
        .cloned()
        .collect()
}

/// Merge the rectangles that overlap or touch until none do (D1.4): a translucent primitive drawn once per rectangle is
/// then blended once per pixel, as in a full paint.
pub fn disjoint(rects: &mut Vec<PxRect>) {
    let meet = |a: &PxRect, b: &PxRect| a.min.x <= b.max.x && b.min.x <= a.max.x && a.min.y <= b.max.y && b.min.y <= a.max.y;
    let mut merged = true;
    while merged {
        merged = false;
        'outer: for i in 0..rects.len() {
            for j in i + 1..rects.len() {
                if meet(&rects[i], &rects[j]) {
                    let u = rects[i].union(rects[j]);
                    rects[i] = u;
                    rects.swap_remove(j);
                    merged = true;
                    break 'outer;
                }
            }
        }
    }
}
