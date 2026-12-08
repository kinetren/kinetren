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
    /// The device it lives on: a lost device's replacement re-creates it.
    device: wgpu::Device,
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
        Kept { texture, view, id, size, format, device: device.clone() }
    }

    /// Unregister and destroy: on a re-create and when the viewport closes, so a resize leaks nothing. Unregistered
    /// only from the renderer of its own device: after a lost device the new renderer counts its user ids from 0
    /// again, and this id may already name another texture there (the preview's; spec-engine's F1).
    pub fn free(self, renderer: &mut egui_wgpu::Renderer, device: &wgpu::Device) {
        if self.device == *device {
            renderer.free_texture(&self.id);
        }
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

/// Make the rectangles disjoint by cutting from each its overlap with those before it (D1.4): a translucent primitive
/// drawn once per rectangle is then blended once per pixel, as in a full paint. Cutting, not merging: a thin column
/// over a full-width strip stays a column and a strip, not their bounding box.
pub fn disjoint(rects: &mut Vec<PxRect>) {
    let mut out: Vec<PxRect> = Vec::with_capacity(rects.len());
    for &r in rects.iter() {
        let mut pieces = vec![r];
        for o in &out {
            pieces = pieces.into_iter().flat_map(|p| minus(p, *o)).collect();
        }
        out.extend(pieces);
    }
    *rects = out;
}

/// `a` without `b`: up to four rectangles (above, below, left, right of the overlap).
fn minus(a: PxRect, b: PxRect) -> Vec<PxRect> {
    let o = a.intersect(b);
    if !o.is_positive() {
        return vec![a];
    }
    let mut v = Vec::with_capacity(4);
    let mut push = |r: PxRect| {
        if r.is_positive() {
            v.push(r);
        }
    };
    push(Rect::from_min_max(a.min, egui::pos2(a.max.x, o.min.y)));
    push(Rect::from_min_max(egui::pos2(a.min.x, o.max.y), a.max));
    push(Rect::from_min_max(egui::pos2(a.min.x, o.min.y), egui::pos2(o.min.x, o.max.y)));
    push(Rect::from_min_max(egui::pos2(o.max.x, o.min.y), egui::pos2(a.max.x, o.max.y)));
    v
}

// ---- the window's side: one kept target per viewport, the preconditions, the owed present ----

use std::cell::{Cell, RefCell};
use std::collections::HashMap;

thread_local! {
    static KEPT: RefCell<HashMap<egui::ViewportId, Kept>> = RefCell::new(HashMap::new());
    /// The viewport whose present is being made: the surface-status hook reads it.
    static CURRENT: Cell<Option<egui::ViewportId>> = const { Cell::new(None) };
}

/// The viewports whose last present failed (a timeout, an occluded, outdated or lost surface): the next frame presents
/// even when it would be skipped (D3, P6; also hover-rest-2's H3).
static OWED: std::sync::Mutex<Vec<egui::ViewportId>> = std::sync::Mutex::new(Vec::new());

/// What the partial path painted, in the process: [full frames, partial frames, frames that presented the kept target
/// alone, damaged pixels of the partial frames, the rectangles they drew]. A live check reads them beside the frames
/// left unpainted. Up to four rectangles are cut disjoint, so a frame may draw more pieces than four (spec-engine's N2).
static COUNTS: [std::sync::atomic::AtomicU64; 5] = [const { std::sync::atomic::AtomicU64::new(0) }; 5];

/// [full frames, partial frames, quad-only frames, damaged pixels of the partial frames, their rectangles].
pub fn counts() -> [u64; 5] {
    COUNTS.each_ref().map(|a| a.load(std::sync::atomic::Ordering::Relaxed))
}

fn count(k: usize, n: u64) {
    COUNTS[k].fetch_add(n, std::sync::atomic::Ordering::Relaxed);
}

/// The renderer's options allow the path: one sample, no depth or stencil, an opaque window (read once at start).
static ALLOWED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Set once, where the painter is made: the path runs only with one sample, no depth or stencil buffer and a window
/// that is not transparent (D2, P3, P8).
pub fn allow(msaa_samples: u32, depth_or_stencil: bool, transparent: bool) {
    ALLOWED.store(msaa_samples <= 1 && !depth_or_stencil && !transparent, std::sync::atomic::Ordering::Relaxed);
}

/// `KT_FULL_PAINT=1`: every painted frame is `Full`, for diagnosis (a "before" measurement).
pub fn forced_full() -> bool {
    static F: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *F.get_or_init(|| std::env::var("KT_FULL_PAINT").is_ok_and(|v| v == "1"))
}

/// Whether a frame takes the partial path: the options allowed it, the surface is a gamma (non-sRGB) format, the clear
/// colour is opaque. Otherwise the frame paints as upstream.
pub fn on(format: wgpu::TextureFormat, clear: [f32; 4]) -> bool {
    let allowed = ALLOWED.load(std::sync::atomic::Ordering::Relaxed);
    let gamma = matches!(format, wgpu::TextureFormat::Rgba8Unorm | wgpu::TextureFormat::Bgra8Unorm);
    let opaque = clear[3] >= 1.0;
    // said once per answer, so a report shows whether the window paints partially and why not
    static SAID: std::sync::Mutex<Option<(bool, bool, bool)>> = std::sync::Mutex::new(None);
    let mut said = SAID.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    if *said != Some((allowed, gamma, opaque)) {
        *said = Some((allowed, gamma, opaque));
        eprintln!("partial paint: {} (options allow it: {allowed}, surface {format:?} gamma: {gamma}, clear opaque: {opaque})", if allowed && gamma && opaque { "on" } else { "off" });
    }
    allowed && gamma && opaque
}

/// Wrap the configuration's surface-status hook: a failed acquire owes the viewport being painted a present.
pub fn watch_status(cfg: &mut egui_wgpu::WgpuConfiguration) {
    let inner = cfg.on_surface_status.clone();
    cfg.on_surface_status = std::sync::Arc::new(move |status| {
        if let Some(v) = CURRENT.with(Cell::get) {
            let mut o = OWED.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
            if !o.contains(&v) {
                o.push(v);
            }
        }
        inner(status)
    });
}

/// Whether `viewport` owes a present; a present made pays it.
pub fn owed(viewport: egui::ViewportId) -> bool {
    OWED.lock().unwrap_or_else(std::sync::PoisonError::into_inner).contains(&viewport)
}

/// Run a painter call for `viewport`, so the status hook knows whose present failed; a present that did not fail
/// pays the debt.
pub fn presenting<R>(viewport: egui::ViewportId, f: impl FnOnce() -> R) -> R {
    OWED.lock().unwrap_or_else(std::sync::PoisonError::into_inner).retain(|v| *v != viewport);
    CURRENT.with(|c| c.set(Some(viewport)));
    let r = f();
    CURRENT.with(|c| c.set(None));
    r
}

/// Free the kept targets of viewports that closed.
pub fn gc(renderer: &mut egui_wgpu::Renderer, device: &wgpu::Device, active: &egui::ViewportIdSet) {
    KEPT.with(|m| {
        let mut m = m.borrow_mut();
        let gone: Vec<_> = m.keys().copied().filter(|v| !active.contains(v)).collect();
        for v in gone {
            if let Some(k) = m.remove(&v) {
                k.free(renderer, device);
            }
        }
    });
    OWED.lock().unwrap_or_else(std::sync::PoisonError::into_inner).retain(|v| active.contains(v));
}

/// A painted frame on the partial path: this frame's texture `set` deltas first, then the damage drawn into the
/// viewport's kept target (re-created, and the frame `Full`, on a new size or format), then the present through
/// `paint_and_update_textures` with one quad and the deltas' `free` list.
#[allow(clippy::too_many_arguments)]
pub fn paint(
    painter: &mut egui_wgpu::winit::Painter,
    viewport: egui::ViewportId,
    ctx: &egui::Context,
    shapes: Vec<ClippedShape>,
    damage: crate::native::wgpu_integration::still_frame::Damage,
    pixels_per_point: f32,
    clear: [f32; 4],
    deltas: &mut egui::TexturesDelta,
    screenshots: Vec<egui::UserData>,
    window: &std::sync::Arc<winit::window::Window>,
    size: [u32; 2],
) -> f32 {
    use crate::native::wgpu_integration::still_frame::Damage;
    let Some(rs) = painter.render_state() else { return 0.0 };
    let quad = {
        let mut r = rs.renderer.write();
        for (id, ds) in deltas.set.drain() {
            for d in ds {
                r.update_texture(&rs.device, &rs.queue, id, &d);
            }
        }
        KEPT.with(|m| {
            let mut m = m.borrow_mut();
            let stale = m.get(&viewport).is_none_or(|k| k.size != size || k.format != rs.target_format || k.device != rs.device);
            let damage = if stale {
                if let Some(k) = m.remove(&viewport) {
                    k.free(&mut r, &rs.device);
                }
                m.insert(viewport, Kept::new(&rs.device, &mut r, size, rs.target_format));
                Damage::Full
            } else if forced_full() && damage != Damage::None {
                Damage::Full
            } else {
                damage
            };
            let k = &m[&viewport];
            match &damage {
                Damage::Full => count(0, 1),
                Damage::Rects(rects) => {
                    count(1, 1);
                    count(3, rects.iter().map(|r| r.area() as u64).sum());
                    count(4, rects.len() as u64);
                }
                Damage::None => count(2, 1),
            }
            match damage {
                Damage::Full => {
                    let prims = ctx.tessellate(shapes, pixels_per_point);
                    draw(&rs.device, &rs.queue, &mut r, k, &prims, None, clear, pixels_per_point);
                }
                Damage::Rects(rects) => {
                    let feather = ctx.tessellation_options(|o| o.feathering_size_in_pixels);
                    let sub = subset(&shapes, &rects, feather, pixels_per_point);
                    let prims = ctx.tessellate(sub, pixels_per_point);
                    draw(&rs.device, &rs.queue, &mut r, k, &prims, Some(&rects), clear, pixels_per_point);
                }
                Damage::None => {}
            }
            quad(k, pixels_per_point)
        })
    };
    presenting(viewport, || painter.paint_and_update_textures(viewport, pixels_per_point, clear, &[quad], deltas, screenshots, window))
}
