//! Jalur GPU lewat `wgpu`. Satu kode untuk WebGPU dan WebGL2 (`TEK-11`, `TEK-12`).

use crate::mesh::VERTEX_FLOATS;
use crate::scene::INSTANCE_FLOATS;
use crate::{Camera, Frame, Instances, Mesh, Model};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use thiserror::Error;
use web_sys::HtmlCanvasElement;

const DEPTH_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Depth24Plus;
/// Matriks 16 angka, lalu tiga vektor.
const GLOBAL_FLOATS: usize = 28;
/// Arah menuju matahari, sudah bernilai panjang satu.
const SUN: [f32; 4] = [-0.48, 0.744, 0.464, 0.0];
/// Lama penanda perintah tampil, dalam detik.
const MARKER_SECONDS: f32 = 0.8;

#[derive(Debug, Error)]
pub enum GpuError {
    #[error("kanvas tidak bisa dipakai: {0}")]
    Surface(#[from] wgpu::CreateSurfaceError),
    #[error("tidak ada GPU yang cocok: {0}")]
    Adapter(#[from] wgpu::RequestAdapterError),
    #[error("GPU menolak dipakai: {0}")]
    Device(#[from] wgpu::RequestDeviceError),
    #[error("kanvas tidak didukung GPU ini")]
    Unsupported,
}

/// Titik perintah terakhir di tanah.
#[derive(Debug, Clone, Copy)]
pub struct Marker {
    pub at: [f32; 2],
    /// Umur dalam detik.
    pub age: f32,
}

/// Satu model beserta daftar benda yang memakainya.
struct Batch {
    vertices: wgpu::Buffer,
    indices: wgpu::Buffer,
    index_count: u32,
    instances: wgpu::Buffer,
    instance_count: u32,
}

/// Tekstur yang ukurannya mengikuti kanvas.
struct Targets {
    depth: wgpu::TextureView,
    /// Kosong kalau perangkat tidak mendukung penghalusan tepi.
    colour: Option<wgpu::TextureView>,
}

pub struct Gpu {
    surface: wgpu::Surface<'static>,
    device: wgpu::Device,
    queue: wgpu::Queue,
    config: wgpu::SurfaceConfiguration,
    /// Selalu sRGB, supaya WebGPU dan WebGL2 menghasilkan warna yang sama (`TEK-13`).
    format: wgpu::TextureFormat,
    samples: u32,
    max_side: u32,
    targets: Targets,
    globals: wgpu::Buffer,
    bindings: wgpu::BindGroup,
    ground: wgpu::RenderPipeline,
    shadow: wgpu::RenderPipeline,
    models: wgpu::RenderPipeline,
    batches: [Batch; 4],
    backend: &'static str,
    lost: Arc<AtomicBool>,
    draw_calls: u32,
}

impl Gpu {
    /// Memilih WebGPU kalau ada, selain itu WebGL2. `force_gl` memaksa WebGL2 untuk pengujian.
    pub async fn new(canvas: HtmlCanvasElement, force_gl: bool) -> Result<Self, GpuError> {
        let (width, height) = (canvas.width(), canvas.height());
        let mut options = wgpu::InstanceDescriptor::new_without_display_handle();
        options.backends =
            if force_gl { wgpu::Backends::GL } else { wgpu::Backends::BROWSER_WEBGPU | wgpu::Backends::GL };
        let instance = wgpu::util::new_instance_with_webgpu_detection(options).await;
        let surface = instance.create_surface(wgpu::SurfaceTarget::Canvas(canvas))?;
        let adapter = instance
            .request_adapter(&wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::HighPerformance,
                compatible_surface: Some(&surface),
                ..Default::default()
            })
            .await?;
        let limits = wgpu::Limits::downlevel_webgl2_defaults().using_resolution(adapter.limits());
        let max_side = limits.max_texture_dimension_2d;
        let (device, queue) = adapter
            .request_device(&wgpu::DeviceDescriptor {
                label: Some("kala"),
                required_limits: limits,
                ..Default::default()
            })
            .await?;
        let lost = Arc::new(AtomicBool::new(false));
        let flag = Arc::clone(&lost);
        device.set_device_lost_callback(move |_, _| flag.store(true, Ordering::Relaxed));

        let capabilities = surface.get_capabilities(&adapter);
        let mut config = surface
            .get_default_config(&adapter, width.clamp(1, max_side), height.clamp(1, max_side))
            .ok_or(GpuError::Unsupported)?;
        if let Some(format) = capabilities.formats.iter().find(|format| format.remove_srgb_suffix() != **format) {
            config.format = *format;
        }
        let format = config.format.add_srgb_suffix();
        if format != config.format {
            config.view_formats.push(format);
        }
        if capabilities.alpha_modes.contains(&wgpu::CompositeAlphaMode::Opaque) {
            config.alpha_mode = wgpu::CompositeAlphaMode::Opaque;
        }
        surface.configure(&device, &config);

        let can_smooth = |format| {
            let flags = adapter.get_texture_format_features(format).flags;
            flags.contains(wgpu::TextureFormatFeatureFlags::MULTISAMPLE_X4)
        };
        let samples = if can_smooth(format) && can_smooth(DEPTH_FORMAT) { 4 } else { 1 };

        let globals = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("globals"),
            size: (GLOBAL_FLOATS * 4) as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("globals"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
        });
        let bindings = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("globals"),
            layout: &layout,
            entries: &[wgpu::BindGroupEntry { binding: 0, resource: globals.as_entire_binding() }],
        });
        let pipelines = Pipelines::new(&device, &layout, format, samples);
        let targets = Targets::new(&device, &config, format, samples);
        let batches = Model::ALL.map(|model| Batch::new(&device, &queue, &model.mesh()));
        let backend = match adapter.get_info().backend {
            wgpu::Backend::BrowserWebGpu => "WebGPU",
            _ => "WebGL2",
        };
        Ok(Self {
            surface,
            device,
            queue,
            config,
            format,
            samples,
            max_side,
            targets,
            globals,
            bindings,
            ground: pipelines.ground,
            shadow: pipelines.shadow,
            models: pipelines.models,
            batches,
            backend,
            lost,
            draw_calls: 0,
        })
    }

    #[must_use]
    pub const fn backend(&self) -> &'static str {
        self.backend
    }

    /// GPU hilang dan semua isinya harus dibuat ulang (`TEK-16`).
    #[must_use]
    pub fn is_lost(&self) -> bool {
        self.lost.load(Ordering::Relaxed)
    }

    /// Melepas GPU dengan sengaja, untuk menguji pemulihannya.
    pub fn destroy(&self) {
        self.device.destroy();
        self.lost.store(true, Ordering::Relaxed);
    }

    /// Jumlah perintah gambar di frame terakhir (`TEK-14`).
    #[must_use]
    pub const fn draw_calls(&self) -> u32 {
        self.draw_calls
    }

    pub fn resize(&mut self, width: u32, height: u32) {
        let (width, height) = (width.clamp(1, self.max_side), height.clamp(1, self.max_side));
        if (width, height) != (self.config.width, self.config.height) {
            (self.config.width, self.config.height) = (width, height);
            self.surface.configure(&self.device, &self.config);
            self.targets = Targets::new(&self.device, &self.config, self.format, self.samples);
        }
    }

    /// Mengirim benda yang tidak bergerak. Cukup sekali per peta.
    pub fn set_obstacles(&mut self, obstacles: &[(Model, Instances)]) {
        for (model, instances) in obstacles {
            self.batches[*model as usize].fill(&self.device, &self.queue, instances);
        }
    }

    pub fn draw(&mut self, camera: &Camera, map_size: u16, marker: Option<Marker>, frame: &Frame) {
        let texture = match self.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(texture) => texture,
            wgpu::CurrentSurfaceTexture::Suboptimal(texture) => {
                drop(texture);
                self.surface.configure(&self.device, &self.config);
                return;
            }
            wgpu::CurrentSurfaceTexture::Outdated => {
                self.surface.configure(&self.device, &self.config);
                return;
            }
            wgpu::CurrentSurfaceTexture::Lost => {
                self.lost.store(true, Ordering::Relaxed);
                return;
            }
            wgpu::CurrentSurfaceTexture::Timeout
            | wgpu::CurrentSurfaceTexture::Occluded
            | wgpu::CurrentSurfaceTexture::Validation => return,
        };
        self.write_globals(camera, map_size, marker);
        self.batches[Model::Infantry as usize].fill(&self.device, &self.queue, &frame.infantry);
        self.batches[Model::Cavalry as usize].fill(&self.device, &self.queue, &frame.cavalry);

        let screen = texture
            .texture
            .create_view(&wgpu::TextureViewDescriptor { format: Some(self.format), ..Default::default() });
        let (view, resolve_target, store) = match &self.targets.colour {
            Some(smooth) => (smooth, Some(&screen), wgpu::StoreOp::Discard),
            None => (&screen, None, wgpu::StoreOp::Store),
        };
        let mut encoder = self.device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
        let mut calls = 1;
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("dunia"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view,
                    depth_slice: None,
                    resolve_target,
                    ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &self.targets.depth,
                    depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(1.0), store: wgpu::StoreOp::Discard }),
                    stencil_ops: None,
                }),
                ..Default::default()
            });
            pass.set_bind_group(0, &self.bindings, &[]);
            pass.set_pipeline(&self.ground);
            pass.draw(0..6, 0..1);
            let visible = || self.batches.iter().filter(|batch| batch.instance_count > 0);
            pass.set_pipeline(&self.shadow);
            for batch in visible() {
                pass.set_vertex_buffer(0, batch.instances.slice(..));
                pass.draw(0..6, 0..batch.instance_count);
                calls += 1;
            }
            pass.set_pipeline(&self.models);
            for batch in visible() {
                pass.set_vertex_buffer(0, batch.vertices.slice(..));
                pass.set_vertex_buffer(1, batch.instances.slice(..));
                pass.set_index_buffer(batch.indices.slice(..), wgpu::IndexFormat::Uint16);
                pass.draw_indexed(0..batch.index_count, 0, 0..batch.instance_count);
                calls += 1;
            }
        }
        self.queue.submit([encoder.finish()]);
        self.queue.present(texture);
        self.draw_calls = calls;
    }

    fn write_globals(&self, camera: &Camera, map_size: u16, marker: Option<Marker>) {
        let mut globals = [0.0_f32; GLOBAL_FLOATS];
        for (column, values) in camera.view_projection().iter().enumerate() {
            globals[column * 4..][..4].copy_from_slice(values);
        }
        globals[16..20].copy_from_slice(&SUN);
        globals[20] = f32::from(map_size);
        if let Some(marker) = marker.filter(|marker| marker.age < MARKER_SECONDS) {
            globals[24..].copy_from_slice(&[marker.at[0], marker.at[1], marker.age, 1.0]);
        }
        self.queue.write_buffer(&self.globals, 0, bytemuck::cast_slice(&globals));
    }
}

impl Batch {
    fn new(device: &wgpu::Device, queue: &wgpu::Queue, mesh: &Mesh) -> Self {
        // Ukuran tulis buffer harus kelipatan 4 byte, sedangkan satu indeks hanya 2 byte.
        let mut indices = mesh.indices.clone();
        indices.resize(indices.len().next_multiple_of(2), 0);
        let buffer = |label, bytes: &[u8], usage| {
            let buffer = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size: bytes.len() as u64,
                usage: usage | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            queue.write_buffer(&buffer, 0, bytes);
            buffer
        };
        Self {
            vertices: buffer("titik", bytemuck::cast_slice(&mesh.vertices), wgpu::BufferUsages::VERTEX),
            indices: buffer("indeks", bytemuck::cast_slice(&indices), wgpu::BufferUsages::INDEX),
            index_count: mesh.indices.len() as u32,
            instances: instance_buffer(device, 256),
            instance_count: 0,
        }
    }

    fn fill(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, instances: &Instances) {
        let bytes: &[u8] = bytemuck::cast_slice(&instances.0);
        if bytes.len() as u64 > self.instances.size() {
            self.instances = instance_buffer(device, instances.count().next_power_of_two());
        }
        if !bytes.is_empty() {
            queue.write_buffer(&self.instances, 0, bytes);
        }
        self.instance_count = instances.count() as u32;
    }
}

fn instance_buffer(device: &wgpu::Device, count: usize) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("benda"),
        size: (count * INSTANCE_FLOATS * 4) as u64,
        usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

impl Targets {
    fn new(
        device: &wgpu::Device,
        config: &wgpu::SurfaceConfiguration,
        format: wgpu::TextureFormat,
        samples: u32,
    ) -> Self {
        let texture = |label, format| {
            let texture = device.create_texture(&wgpu::TextureDescriptor {
                label: Some(label),
                size: wgpu::Extent3d { width: config.width, height: config.height, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: samples,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
                view_formats: &[],
                texture_binding_view_dimension: None,
            });
            texture.create_view(&wgpu::TextureViewDescriptor::default())
        };
        Self { depth: texture("kedalaman", DEPTH_FORMAT), colour: (samples > 1).then(|| texture("warna", format)) }
    }
}

struct Pipelines {
    ground: wgpu::RenderPipeline,
    shadow: wgpu::RenderPipeline,
    models: wgpu::RenderPipeline,
}

impl Pipelines {
    fn new(device: &wgpu::Device, globals: &wgpu::BindGroupLayout, format: wgpu::TextureFormat, samples: u32) -> Self {
        let shader = device.create_shader_module(wgpu::include_wgsl!("shader.wgsl"));
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("dunia"),
            bind_group_layouts: &[Some(globals)],
            immediate_size: 0,
        });
        const VERTEX: [wgpu::VertexAttribute; 3] =
            wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x4, 2 => Float32x4];
        const INSTANCE: [wgpu::VertexAttribute; 3] =
            wgpu::vertex_attr_array![3 => Float32x4, 4 => Float32x4, 5 => Float32x4];
        let vertices = wgpu::VertexBufferLayout {
            array_stride: (VERTEX_FLOATS * 4) as u64,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &VERTEX,
        };
        let instances = wgpu::VertexBufferLayout {
            array_stride: (INSTANCE_FLOATS * 4) as u64,
            step_mode: wgpu::VertexStepMode::Instance,
            attributes: &INSTANCE,
        };
        // Bayangan hanya butuh posisi benda.
        let places = wgpu::VertexBufferLayout { attributes: &INSTANCE[..1], ..instances.clone() };

        let pipeline = |label, vertex, fragment, buffers: &[Option<wgpu::VertexBufferLayout<'_>>], solid: bool| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(label),
                layout: Some(&layout),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some(vertex),
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                    buffers,
                },
                primitive: wgpu::PrimitiveState { cull_mode: solid.then_some(wgpu::Face::Back), ..Default::default() },
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: DEPTH_FORMAT,
                    depth_write_enabled: Some(solid),
                    depth_compare: Some(wgpu::CompareFunction::LessEqual),
                    stencil: wgpu::StencilState::default(),
                    bias: wgpu::DepthBiasState::default(),
                }),
                multisample: wgpu::MultisampleState { count: samples, ..Default::default() },
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some(fragment),
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format,
                        blend: (!solid).then_some(wgpu::BlendState::ALPHA_BLENDING),
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                multiview_mask: None,
                cache: None,
            })
        };
        Self {
            ground: pipeline("tanah", "ground_vertex", "ground_fragment", &[], false),
            shadow: pipeline("bayangan", "shadow_vertex", "shadow_fragment", &[Some(places)], false),
            models: pipeline("model", "model_vertex", "model_fragment", &[Some(vertices), Some(instances)], true),
        }
    }
}
