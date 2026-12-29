//! An encoder's own surface as the target of the export's conversion (export-into-surface D2, D3).
//!
//! An NV12 surface is two textures: luma `R8Uint` and chroma `Rg8Uint`, drawn by `yuv.wgsl`'s `fs_y` and
//! `fs_uv`. Integer targets because the pass is exact: a normalized target's rounding is the driver's.

//!
//! This file and `holds.rs` are the only ones that reach below wgpu: the import is wgpu-hal's, and the
//! barriers that hand the memory between the encoder and us are Vulkan's.

use kt_engine::surface::DmaBuf;

/// A surface imported for the encoder's life.
pub struct Surface {
    pub(crate) y: wgpu::TextureView,
    pub(crate) uv: wgpu::TextureView,
    pub(crate) tex: [wgpu::Texture; 2],
    pub(crate) w: u32,
    pub(crate) h: u32,
    /// Its memory is the encoder's.
    foreign: bool,
    /// The encoder's memory written by the processor instead (a test's import).
    copy: Option<DmaBuf>,
}

/// Surfaces that live (tests: an export leaves none behind).
pub(crate) static ALIVE: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

impl Drop for Surface {
    fn drop(&mut self) {
        // no wait: whoever submitted a frame into it waited for that submission before it went on, wgpu
        // destroys a texture after its last one, and the memory is the kernel's to count. A wait here stood for
        // everything on the window's own device (the prerender draws there), under the lock a present wants
        ALIVE.fetch_sub(1, std::sync::atomic::Ordering::Relaxed);
    }
}

/// The import replaced by a copy into the exported memory (`KT_SURFACE_COPY=1`): this is how the whole
/// protocol is tested where no card exports a dma-buf. Never set by the program.
pub(crate) fn copies() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var("KT_SURFACE_COPY").as_deref() == Ok("1"))
}

/// Does this device draw into any encoder's surface: a card of Vulkan that imports dma-bufs (condition 2 of
/// export-into-surface D5)?
pub fn takes(info: &wgpu::AdapterInfo, features: wgpu::Features) -> Result<(), String> {
    let card = info.backend == wgpu::Backend::Vulkan && info.device_type != wgpu::DeviceType::Cpu;
    if !card || !features.contains(wgpu::Features::VULKAN_EXTERNAL_MEMORY_DMA_BUF) {
        return Err(format!("the device {} takes no dma-buf", info.name));
    }
    Ok(())
}

/// Is it the card of the encoder's render node (condition 4)? `node` is the node's PCI address, `None`
/// where the system gives none.
pub fn same_card(info: &wgpu::AdapterInfo, node: Option<&str>) -> Result<String, String> {
    let ours = info.device_pci_bus_id.as_str();
    match node {
        Some(n) if n == ours => Ok(n.to_string()),
        n => {
            let name = |s: &str| if s.is_empty() { "an unnamed card".to_string() } else { s.to_string() };
            Err(format!("composes on {}, encodes on {}", name(ours), name(n.unwrap_or_default())))
        }
    }
}

/// The PCI address of a render node.
pub(crate) fn pci_of(node: &str) -> Option<String> {
    let name = std::path::Path::new(node).file_name()?;
    let dev = std::fs::canonicalize(std::path::Path::new("/sys/class/drm").join(name).join("device")).ok()?;
    Some(dev.file_name()?.to_str()?.to_string())
}

/// A headless device of the card `pci` (the throwaway process composes where the export does).
fn device_on(pci: &str) -> Result<crate::GpuContext, String> {
    if copies() {
        return crate::GpuContext::new_headless().map_err(|e| e.to_string());
    }
    crate::GpuContext::new_headless_on(pci).map_err(|e| e.to_string())
}

/// The surface half of an engine: a throwaway process compiles the two pipelines it draws with, not an
/// engine's whole set.
struct Bare {
    ctx: crate::GpuContext,
    layout: wgpu::BindGroupLayout,
    pipes: [wgpu::RenderPipeline; 2],
    info: kt_engine::GpuBackendInfo,
}

impl Bare {
    fn on(ctx: crate::GpuContext) -> Bare {
        let layout = crate::compiled::main_layout(&ctx.device);
        let pipes = pipes(&ctx.device, &layout);
        let info = kt_engine::GpuBackendInfo {
            name: ctx.adapter_info.name.clone(),
            backend: format!("{:?}", ctx.adapter_info.backend),
            software: ctx.adapter_info.device_type == wgpu::DeviceType::Cpu,
            driver: ctx.adapter_info.driver.clone(),
        };
        Bare { ctx, layout, pipes, info }
    }
}

impl kt_engine::VideoGpuExec for Bare {
    fn execute_into(&self, _: &kt_engine::FramePlan<'_>, _: &mut Vec<u8>) -> Result<bool, kt_engine::GpuExecError> {
        Err(kt_engine::GpuExecError::Unsupported("the trial composes nothing".into()))
    }
    fn info(&self) -> &kt_engine::GpuBackendInfo {
        &self.info
    }
    fn import_surface(&self, d: &DmaBuf) -> Result<kt_engine::surface::Imported, String> {
        let scope = self.ctx.device.push_error_scope(wgpu::ErrorFilter::Validation);
        let s = import(&self.ctx.device, d)?;
        match pollster::block_on(scope.pop()) {
            Some(e) => Err(format!("the surface is not imported: {e}")),
            None => Ok(std::sync::Arc::new(s)),
        }
    }
    fn draw_surface(&self, rgba: &[u8], l: &kt_engine::yuv::YuvLayout, s: &kt_engine::surface::Imported) -> Result<(), kt_engine::GpuExecError> {
        use kt_engine::GpuExecError::{DeviceLost, Validation};
        let s = crate::engine::surface_of(l, s)?;
        let (device, queue) = (&self.ctx.device, &self.ctx.queue);
        let scope = device.push_error_scope(wgpu::ErrorFilter::Validation);
        let src = crate::pool::create_tex(device, s.w, s.h, "kt-gpu proof");
        queue.write_texture(
            src.texture.as_image_copy(),
            rgba,
            wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(s.w * 4), rows_per_image: Some(s.h) },
            wgpu::Extent3d { width: s.w, height: s.h, depth_or_array_layers: 1 },
        );
        let uniform = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("kt-gpu proof"),
            size: 128,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        queue.write_buffer(&uniform, 0, &crate::engine::yuv_bytes(l, s.w, s.h));
        let tex = |binding| wgpu::BindGroupEntry { binding, resource: wgpu::BindingResource::TextureView(&src.view) };
        let bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &self.layout,
            entries: &[wgpu::BindGroupEntry { binding: 0, resource: uniform.as_entire_binding() }, tex(1), tex(2), tex(3)],
        });
        let mut enc = device.create_command_encoder(&Default::default());
        for (pipe, target) in self.pipes.iter().zip([&s.y, &s.uv]) {
            draw(&mut enc, pipe, &bg, 0, target, None);
        }
        let frame = enc.finish();
        match barriers(device, &s).map_err(Validation)? {
            Some([acquire, release]) => queue.submit([acquire, frame, release]),
            None => queue.submit([frame]),
        };
        device.poll(wgpu::PollType::wait_indefinitely()).map_err(|_| DeviceLost)?;
        if let Some(e) = pollster::block_on(scope.pop()) {
            return Err(Validation(e.to_string()));
        }
        s.copy_out(device, queue).map_err(|e| Validation(format!("the surface's copy: {e}")))
    }
}

/// One plane of the picture `bg` binds, drawn whole.
pub(crate) fn draw(
    enc: &mut wgpu::CommandEncoder,
    pipe: &wgpu::RenderPipeline,
    bg: &wgpu::BindGroup,
    offset: u32,
    target: &wgpu::TextureView,
    timed: Option<wgpu::RenderPassTimestampWrites<'_>>,
) {
    let mut rp = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: None,
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view: target,
            depth_slice: None,
            resolve_target: None,
            ops: wgpu::Operations {
                // SAFETY: the fullscreen triangle of `vs` writes every pixel of the target
                load: wgpu::LoadOp::DontCare(unsafe { wgpu::LoadOpDontCare::enabled() }),
                store: wgpu::StoreOp::Store,
            },
        })],
        depth_stencil_attachment: None,
        timestamp_writes: timed,
        occlusion_query_set: None,
        multiview_mask: None,
    });
    rp.set_pipeline(pipe);
    rp.set_bind_group(0, bg, &[offset]);
    rp.draw(0..3, 0..1);
}

/// The trial as a binary hosts it (`hw_trial::serve_with`): what the export does with surfaces, whole, on the
/// same card.
pub fn hosted(pool: kt_media::muxer::SurfacePool, muxer: kt_media::muxer::Muxer, card: &str) -> Result<(), String> {
    use kt_engine::export::ExportSink;
    let layout = kt_engine::export::mux_layout(&muxer);
    let bare = Bare::on(device_on(card)?);
    let mux = std::cell::RefCell::new(Some(muxer));
    let first = |e: String| format!("first frames: {e}");
    kt_engine::surface::trial(
        &bare,
        &pool,
        &layout,
        &mut |held| {
            let mut m = mux.borrow_mut();
            ExportSink::write_surface(m.as_mut().expect("open until it is finished"), held).map_err(|e| first(e.to_string()))
        },
        &mut || {
            let m = mux.borrow_mut().take().expect("finished once");
            match m.finish_counted().map_err(|e| first(e.to_string()))? {
                0 => Err(first("the encoder produced no data".into())),
                _ => Ok(()),
            }
        },
    )
}

/// The surface `d` as a target of `device`.
pub(crate) fn import(device: &wgpu::Device, d: &DmaBuf) -> Result<Surface, String> {
    if copies() {
        let mut s = Surface::plain(device, d.w, d.h);
        s.copy = Some(clone(d)?);
        return Ok(s);
    }
    #[cfg(target_os = "linux")]
    return linux::import(device, d);
    #[cfg(not(target_os = "linux"))]
    Err(format!("no import of a {}×{} surface on this system", d.w, d.h))
}

fn clone(d: &DmaBuf) -> Result<DmaBuf, String> {
    Ok(DmaBuf {
        id: d.id,
        w: d.w,
        h: d.h,
        #[cfg(unix)]
        objects: d.objects.iter().map(|o| o.try_clone().map_err(|e| e.to_string())).collect::<Result<_, _>>()?,
        modifier: d.modifier,
        planes: d.planes,
    })
}

#[cfg(target_os = "linux")]
mod linux {
    use super::{DmaBuf, PLANES, Surface, plane_sizes};
    use ash::vk;
    use wgpu::hal::api::Vulkan;

    const VK_FORMATS: [vk::Format; 2] = [vk::Format::R8_UINT, vk::Format::R8G8_UINT];

    pub fn import(device: &wgpu::Device, d: &DmaBuf) -> Result<Surface, String> {
        let no = |why: String| format!("the surface is not imported: {why}");
        if !device.features().contains(wgpu::Features::VULKAN_EXTERNAL_MEMORY_DMA_BUF) {
            return Err(no("the device takes no dma-buf".into()));
        }
        let sizes = plane_sizes(d.w, d.h);
        // SAFETY: the guard is only read from; nothing of wgpu's is destroyed through it
        let hal = unsafe { device.as_hal::<Vulkan>() }.ok_or_else(|| no("not a Vulkan device".into()))?;
        for (format, size) in VK_FORMATS.into_iter().zip(sizes) {
            renders(&hal, format, size, d.modifier)?;
        }
        let mut tex = Vec::with_capacity(2);
        for (i, (plane, (w, h))) in d.planes.iter().zip(sizes).enumerate() {
            let size = wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 };
            let object = d.objects.get(plane.object).ok_or_else(|| no("no such memory".into()))?;
            let fd = object.try_clone().map_err(|e| no(e.to_string()))?;
            let desc = wgpu::hal::TextureDescriptor {
                label: Some("kt-gpu surface"),
                size,
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: PLANES[i],
                usage: wgpu::TextureUses::COLOR_TARGET,
                memory_flags: wgpu::hal::MemoryFlags::empty(),
                view_formats: Vec::new(),
            };
            // SAFETY: the descriptor is the driver's own export of this surface, and `renders` asked the
            // device for exactly this image
            let raw = unsafe { hal.texture_from_dmabuf_fd(fd, &desc, d.modifier, plane.pitch, plane.offset) }.map_err(|e| no(e.to_string()))?;
            // SAFETY: `raw` is of this device; every use of it is between `barriers`, which bring it to
            // the layout named here
            tex.push(unsafe {
                device.create_texture_from_hal::<Vulkan>(
                    raw,
                    &wgpu::TextureDescriptor {
                        label: Some("kt-gpu surface"),
                        size,
                        mip_level_count: 1,
                        sample_count: 1,
                        dimension: wgpu::TextureDimension::D2,
                        format: PLANES[i],
                        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
                        view_formats: &[],
                    },
                    wgpu::TextureUses::COLOR_TARGET,
                )
            });
        }
        drop(hal);
        let tex: [wgpu::Texture; 2] = tex.try_into().expect("two planes");
        let mut s = Surface::of(tex, d.w, d.h);
        s.foreign = true;
        Ok(s)
    }

    /// Can the device draw into an imported image of `format` and `modifier` (condition 6)? An image
    /// made unasked is undefined behaviour, not an error.
    fn renders(hal: &wgpu::hal::vulkan::Device, format: vk::Format, (w, h): (u32, u32), modifier: u64) -> Result<(), String> {
        let no = || format!("no render to modifier 0x{modifier:x}");
        let instance = hal.shared_instance();
        if instance.instance_api_version() < vk::API_VERSION_1_1 {
            return Err(no());
        }
        let (vk, card) = (instance.raw_instance(), hal.raw_physical_device());
        let mut list = vk::DrmFormatModifierPropertiesListEXT::default();
        let mut props = vk::FormatProperties2::default().push_next(&mut list);
        // SAFETY: plain queries of the physical device of a live instance
        unsafe { vk.get_physical_device_format_properties2(card, format, &mut props) };
        let mut known = vec![vk::DrmFormatModifierPropertiesEXT::default(); list.drm_format_modifier_count as usize];
        let mut list = vk::DrmFormatModifierPropertiesListEXT::default().drm_format_modifier_properties(&mut known);
        let mut props = vk::FormatProperties2::default().push_next(&mut list);
        unsafe { vk.get_physical_device_format_properties2(card, format, &mut props) };
        let one_plane = known.iter().any(|m| {
            m.drm_format_modifier == modifier
                && m.drm_format_modifier_plane_count == 1
                && m.drm_format_modifier_tiling_features.contains(vk::FormatFeatureFlags::COLOR_ATTACHMENT)
        });
        if !one_plane {
            return Err(no());
        }
        let mut by_modifier = vk::PhysicalDeviceImageDrmFormatModifierInfoEXT::default()
            .drm_format_modifier(modifier)
            .sharing_mode(vk::SharingMode::EXCLUSIVE);
        let mut external = vk::PhysicalDeviceExternalImageFormatInfo::default().handle_type(vk::ExternalMemoryHandleTypeFlags::DMA_BUF_EXT);
        let info = vk::PhysicalDeviceImageFormatInfo2::default()
            .format(format)
            .ty(vk::ImageType::TYPE_2D)
            .tiling(vk::ImageTiling::DRM_FORMAT_MODIFIER_EXT)
            .usage(vk::ImageUsageFlags::COLOR_ATTACHMENT)
            .push_next(&mut by_modifier)
            .push_next(&mut external);
        let mut memory = vk::ExternalImageFormatProperties::default();
        let mut image = vk::ImageFormatProperties2::default().push_next(&mut memory);
        unsafe { vk.get_physical_device_image_format_properties2(card, &info, &mut image) }.map_err(|_| no())?;
        let max = image.image_format_properties.max_extent;
        let imports = memory.external_memory_properties.external_memory_features.contains(vk::ExternalMemoryFeatureFlags::IMPORTABLE);
        if !imports || max.width < w || max.height < h {
            return Err(no());
        }
        Ok(())
    }

    /// The command buffers around a frame drawn into `s` (D3): the memory comes from the encoder and goes
    /// back to it, what was drawn made available. wgpu knows nothing of the encoder.
    pub fn barriers(device: &wgpu::Device, s: &Surface) -> Option<[wgpu::CommandBuffer; 2]> {
        // SAFETY: handles read while the textures live
        let images = s.tex.each_ref().map(|t| unsafe { t.as_hal::<Vulkan>().map(|t| t.raw_handle()) });
        let [Some(y), Some(uv)] = images else { return None };
        let around = |acquire: bool| {
            let mut enc = device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("kt-gpu surface") });
            // SAFETY: `device` is the device the encoder records for
            let hal = unsafe { device.as_hal::<Vulkan>() }?;
            let ours = hal.queue_family_index();
            let barrier = |image: vk::Image| {
                let b = vk::ImageMemoryBarrier::default().image(image).subresource_range(vk::ImageSubresourceRange {
                    aspect_mask: vk::ImageAspectFlags::COLOR,
                    base_mip_level: 0,
                    level_count: 1,
                    base_array_layer: 0,
                    layer_count: 1,
                });
                // the encoder's driver is another's: FOREIGN by the text, an extension wgpu does not enable; the
                // Mesa drivers VAAPI encodes through treat the two alike (design D3)
                let draws = vk::AccessFlags::COLOR_ATTACHMENT_READ | vk::AccessFlags::COLOR_ATTACHMENT_WRITE;
                if acquire {
                    // the whole picture is drawn: what it held is nobody's
                    b.old_layout(vk::ImageLayout::UNDEFINED)
                        .new_layout(vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL)
                        .src_queue_family_index(vk::QUEUE_FAMILY_EXTERNAL)
                        .dst_queue_family_index(ours)
                        .dst_access_mask(draws)
                } else {
                    b.old_layout(vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL)
                        .new_layout(vk::ImageLayout::GENERAL)
                        .src_queue_family_index(ours)
                        .dst_queue_family_index(vk::QUEUE_FAMILY_EXTERNAL)
                        .src_access_mask(vk::AccessFlags::COLOR_ATTACHMENT_WRITE)
                }
            };
            let both = [barrier(y), barrier(uv)];
            let (draw, rest) = (vk::PipelineStageFlags::COLOR_ATTACHMENT_OUTPUT, vk::PipelineStageFlags::BOTTOM_OF_PIPE);
            let (from, to) = if acquire { (draw, draw) } else { (draw, rest) };
            // SAFETY: this encoder records nothing but the barriers, and its command buffer is open
            unsafe {
                enc.as_hal_mut::<Vulkan, _, _>(|e| {
                    let buffer = e?.raw_handle();
                    hal.raw_device().cmd_pipeline_barrier(buffer, from, to, vk::DependencyFlags::empty(), &[], &[], &both);
                    Some(())
                })
            }?;
            Some(enc.finish())
        };
        Some([around(true)?, around(false)?])
    }
}

/// What stands before and after a frame drawn into `s`; none for memory of our own.
pub(crate) fn barriers(device: &wgpu::Device, s: &Surface) -> Result<Option<[wgpu::CommandBuffer; 2]>, String> {
    if !s.foreign {
        return Ok(None);
    }
    #[cfg(target_os = "linux")]
    return linux::barriers(device, s).map(Some).ok_or_else(|| "the surface's barriers are not recorded".into());
    #[cfg(not(target_os = "linux"))]
    {
        let _ = device;
        Ok(None)
    }
}

pub(crate) const PLANES: [wgpu::TextureFormat; 2] = [wgpu::TextureFormat::R8Uint, wgpu::TextureFormat::Rg8Uint];

/// The planes' sizes of a `w`×`h` picture.
pub(crate) fn plane_sizes(w: u32, h: u32) -> [(u32, u32); 2] {
    [(w, h), (w.div_ceil(2), h.div_ceil(2))]
}

impl Surface {
    pub(crate) fn of(tex: [wgpu::Texture; 2], w: u32, h: u32) -> Surface {
        ALIVE.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let view = |t: &wgpu::Texture| t.create_view(&Default::default());
        Surface { y: view(&tex[0]), uv: view(&tex[1]), tex, w, h, foreign: false, copy: None }
    }

    /// Two ordinary textures that can be read back: a test's surface, with nobody else on it.
    pub(crate) fn plain(device: &wgpu::Device, w: u32, h: u32) -> Surface {
        let sizes = plane_sizes(w, h);
        let make = |i: usize| {
            device.create_texture(&wgpu::TextureDescriptor {
                label: Some("kt-gpu plane"),
                size: wgpu::Extent3d { width: sizes[i].0, height: sizes[i].1, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: PLANES[i],
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
                view_formats: &[],
            })
        };
        Surface::of([make(0), make(1)], w, h)
    }

    /// A test's import: what was drawn goes into the exported memory.
    pub(crate) fn copy_out(&self, device: &wgpu::Device, queue: &wgpu::Queue) -> std::io::Result<()> {
        let Some(d) = &self.copy else { return Ok(()) };
        let packed = self.read(device, queue);
        #[cfg(unix)]
        {
            use std::os::unix::fs::FileExt;
            let mut at = 0;
            for (p, (w, h, bytes)) in d.planes.iter().zip([(self.w, self.h, 1), (self.w.div_ceil(2), self.h.div_ceil(2), 2)]) {
                let f = std::fs::File::from(d.objects[p.object].try_clone()?);
                let row = (w * bytes) as usize;
                for y in 0..h as u64 {
                    f.write_all_at(&packed[at..at + row], p.offset + y * p.pitch)?;
                    at += row;
                }
            }
        }
        #[cfg(not(unix))]
        let _ = (d, packed);
        Ok(())
    }

    /// The planes as packed NV12, waiting for the device (a test's surface).
    pub(crate) fn read(&self, device: &wgpu::Device, queue: &wgpu::Queue) -> Vec<u8> {
        let mut out = Vec::new();
        for (t, (w, h), b) in self.tex.iter().zip(plane_sizes(self.w, self.h)).zip([1u32, 2]).map(|((t, s), b)| (t, s, b)) {
            let bpr = (w * b).next_multiple_of(256);
            let buf = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("kt-gpu plane readback"),
                size: bpr as u64 * h as u64,
                usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
                mapped_at_creation: false,
            });
            let mut enc = device.create_command_encoder(&Default::default());
            enc.copy_texture_to_buffer(
                t.as_image_copy(),
                wgpu::TexelCopyBufferInfo {
                    buffer: &buf,
                    layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(bpr), rows_per_image: Some(h) },
                },
                wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
            );
            queue.submit([enc.finish()]);
            buf.slice(..).map_async(wgpu::MapMode::Read, |r| r.expect("a plane's readback maps"));
            let _ = device.poll(wgpu::PollType::wait_indefinitely());
            let data = buf.slice(..).get_mapped_range().expect("a plane's readback maps");
            for row in 0..h as usize {
                let s = row * bpr as usize;
                out.extend_from_slice(&data[s..s + (w * b) as usize]);
            }
        }
        out
    }
}

/// The two pipelines, compiled when an export first asks (no export but a card's does).
pub(crate) fn pipes(device: &wgpu::Device, layout: &wgpu::BindGroupLayout) -> [wgpu::RenderPipeline; 2] {
    let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: Some("kt-gpu planes"), bind_group_layouts: &[Some(layout)], immediate_size: 0 });
    let text = format!("{}\n{}", crate::engine::COMMON, include_str!("shaders/yuv.wgsl"));
    let module = device.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("yuv planes"), source: wgpu::ShaderSource::Wgsl(text.into()) });
    let make = |entry: &str, format: wgpu::TextureFormat| {
        device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some(entry),
            layout: Some(&pl),
            vertex: wgpu::VertexState { module: &module, entry_point: Some("vs"), buffers: &[], compilation_options: Default::default() },
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some(entry),
                targets: &[Some(wgpu::ColorTargetState { format, blend: None, write_mask: wgpu::ColorWrites::ALL })],
                compilation_options: Default::default(),
            }),
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview_mask: None,
            cache: None,
        })
    };
    [make("fs_y", PLANES[0]), make("fs_uv", PLANES[1])]
}
