//! An encoder's own surface as the target of the export's conversion (export-into-surface D2, D3).
//!
//! An NV12 surface is two textures: luma `R8Uint` and chroma `Rg8Uint`, drawn by `yuv.wgsl`'s `fs_y` and
//! `fs_uv`. Integer targets because the pass is exact: a normalized target's rounding is the driver's.

/// A surface imported for the encoder's life; dropped after the device is done with it.
pub struct Surface {
    pub(crate) y: wgpu::TextureView,
    pub(crate) uv: wgpu::TextureView,
    pub(crate) tex: [wgpu::Texture; 2],
    pub(crate) w: u32,
    pub(crate) h: u32,
}

pub(crate) const PLANES: [wgpu::TextureFormat; 2] = [wgpu::TextureFormat::R8Uint, wgpu::TextureFormat::Rg8Uint];

/// The planes' sizes of a `w`×`h` picture.
pub(crate) fn plane_sizes(w: u32, h: u32) -> [(u32, u32); 2] {
    [(w, h), (w.div_ceil(2), h.div_ceil(2))]
}

impl Surface {
    pub(crate) fn of(tex: [wgpu::Texture; 2], w: u32, h: u32) -> Surface {
        let view = |t: &wgpu::Texture| t.create_view(&Default::default());
        Surface { y: view(&tex[0]), uv: view(&tex[1]), tex, w, h }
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
