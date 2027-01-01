//! Jalur GPU lewat `wgpu`. Satu kode untuk WebGPU dan WebGL2 (`TEK-11`, `TEK-12`).

use crate::camera::PITCH;
use crate::look::linear;
use crate::{Camera, Frame, Ground, INSTANCE_FLOATS, SHAPE_FLOATS, SPRITE_FLOATS};
use kala_data::{ArtPack, MeshArt, POSE_TEXELS, SPRITE_CENTER, SPRITE_SPAN, VERTEX_BYTES};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use thiserror::Error;
use web_sys::HtmlCanvasElement;

const DEPTH_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Depth24Plus;
/// Matriks 16 angka, lalu lima vektor.
const GLOBAL_FLOATS: usize = 36;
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
    pub attack: bool,
    /// Umur dalam detik.
    pub age: f32,
}

/// Daftar angka di GPU yang tumbuh kalau perlu.
struct List {
    buffer: wgpu::Buffer,
    stride: usize,
    count: u32,
}

/// Satu model dengan dua tingkat detailnya.
struct Batch {
    vertices: wgpu::Buffer,
    indices: wgpu::Buffer,
    /// Awal dan jumlah indeks tiap tingkat.
    levels: [(u32, u32); 2],
    instances: List,
}

/// Tekstur yang ukurannya mengikuti kanvas.
struct Targets {
    depth: wgpu::TextureView,
    /// Kosong kalau perangkat tidak mendukung penghalusan tepi.
    colour: Option<wgpu::TextureView>,
}

/// Isi satu pertandingan di GPU: model, medan, dan kabut.
struct World {
    batches: Vec<Batch>,
    bindings: wgpu::BindGroup,
    terrain: wgpu::Texture,
    fog: wgpu::Texture,
    map_size: u32,
    sprite_grid: [f32; 2],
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
    layout: wgpu::BindGroupLayout,
    pipelines: Pipelines,
    sprites: List,
    shapes: List,
    bars: List,
    world: Option<World>,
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
        let layout = binding_layout(&device);
        let pipelines = Pipelines::new(&device, &layout, format, samples);
        let targets = Targets::new(&device, &config, format, samples);
        let backend = match adapter.get_info().backend {
            wgpu::Backend::BrowserWebGpu => "WebGPU",
            _ => "WebGL2",
        };
        let list = |stride| List::new(&device, stride);
        Ok(Self {
            sprites: list(SPRITE_FLOATS),
            shapes: list(SHAPE_FLOATS),
            bars: list(SHAPE_FLOATS),
            surface,
            device,
            queue,
            config,
            format,
            samples,
            max_side,
            targets,
            globals,
            layout,
            pipelines,
            world: None,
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

    /// Mengirim model, pose, gambar, dan medan. Cukup sekali per pertandingan.
    pub fn load(&mut self, art: &ArtPack, ground: &Ground) {
        let (device, queue) = (&self.device, &self.queue);
        let map_size = u32::from(ground.size());
        let poses: &[u8] = bytemuck::cast_slice(&art.poses);
        let rows = (art.poses.len() / (POSE_TEXELS * 4)) as u32;
        let texture = |label, [width, height]: [u32; 2], format, bytes: &[u8]| {
            let texture = device.create_texture(&wgpu::TextureDescriptor {
                label: Some(label),
                size: wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
                texture_binding_view_dimension: None,
            });
            fill(queue, &texture, bytes);
            texture
        };
        let poses = texture("pose", [POSE_TEXELS as u32, rows], wgpu::TextureFormat::Rgba16Float, poses);
        let terrain = texture("medan", [map_size; 2], wgpu::TextureFormat::Rgba8UnormSrgb, &ground.texture());
        let fog = texture("kabut", [map_size; 2], wgpu::TextureFormat::R8Unorm, ground.fog());
        let sheet = &art.sprites;
        let sheet_size = [sheet.width() as u32, sheet.height() as u32];
        let sprites = texture("gambar unit", sheet_size, wgpu::TextureFormat::Rgba8UnormSrgb, &sheet.pixels);
        let sampler = |filter| {
            device.create_sampler(&wgpu::SamplerDescriptor {
                mag_filter: filter,
                min_filter: filter,
                ..Default::default()
            })
        };
        let (smooth, sharp) = (sampler(wgpu::FilterMode::Linear), sampler(wgpu::FilterMode::Nearest));
        let views = [&poses, &terrain, &fog, &sprites]
            .map(|texture| texture.create_view(&wgpu::TextureViewDescriptor::default()));
        let resources = [
            self.globals.as_entire_binding(),
            wgpu::BindingResource::TextureView(&views[0]),
            wgpu::BindingResource::TextureView(&views[1]),
            wgpu::BindingResource::TextureView(&views[2]),
            wgpu::BindingResource::Sampler(&smooth),
            wgpu::BindingResource::TextureView(&views[3]),
            wgpu::BindingResource::Sampler(&sharp),
        ];
        let entries: Vec<_> =
            (0..).zip(resources).map(|(binding, resource)| wgpu::BindGroupEntry { binding, resource }).collect();
        let bindings = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("dunia"),
            layout: &self.layout,
            entries: &entries,
        });
        self.world = Some(World {
            batches: art.models.iter().map(|model| Batch::new(device, queue, &model.meshes)).collect(),
            bindings,
            terrain,
            fog,
            map_size,
            sprite_grid: [f32::from(sheet.columns), f32::from(sheet.rows)],
        });
    }

    /// Menggambar satu frame. `statics` memaksa benda diam dikirim ulang, misalnya setelah `load`.
    pub fn draw(&mut self, camera: &Camera, marker: Option<Marker>, seconds: f32, ground: &Ground, frame: &Frame) {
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
        let (device, queue) = (&self.device, &self.queue);
        let Some(world) = &mut self.world else { return };
        write_globals(queue, &self.globals, camera, world, marker, seconds);
        if frame.fog_changed {
            fill(queue, &world.fog, ground.fog());
        }
        if frame.land_changed {
            fill(queue, &world.terrain, &ground.texture());
        }
        for (batch, list) in world.batches.iter_mut().zip(&frame.models) {
            batch.instances.fill(device, queue, list);
        }
        self.sprites.fill(device, queue, &frame.sprites);
        self.shapes.fill(device, queue, &frame.shapes);
        self.bars.fill(device, queue, &frame.bars);

        let screen = texture
            .texture
            .create_view(&wgpu::TextureViewDescriptor { format: Some(self.format), ..Default::default() });
        let (view, resolve_target, store) = match &self.targets.colour {
            Some(smooth) => (smooth, Some(&screen), wgpu::StoreOp::Discard),
            None => (&screen, None, wgpu::StoreOp::Store),
        };
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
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
            pass.set_bind_group(0, &world.bindings, &[]);
            pass.set_pipeline(&self.pipelines.ground);
            pass.draw(0..6, 0..1);
            let mut flat = |pass: &mut wgpu::RenderPass<'_>, pipeline, list: &List| {
                if list.count > 0 {
                    pass.set_pipeline(pipeline);
                    pass.set_vertex_buffer(0, list.buffer.slice(..));
                    pass.draw(0..6, 0..list.count);
                    calls += 1;
                }
            };
            flat(&mut pass, &self.pipelines.shapes, &self.shapes);
            pass.set_pipeline(&self.pipelines.models);
            for batch in world.batches.iter().filter(|batch| batch.instances.count > 0) {
                let (first, count) = batch.levels[frame.level.min(1)];
                pass.set_vertex_buffer(0, batch.vertices.slice(..));
                pass.set_vertex_buffer(1, batch.instances.buffer.slice(..));
                pass.set_index_buffer(batch.indices.slice(..), wgpu::IndexFormat::Uint16);
                pass.draw_indexed(first..first + count, 0, 0..batch.instances.count);
            }
            flat(&mut pass, &self.pipelines.sprites, &self.sprites);
            flat(&mut pass, &self.pipelines.bars, &self.bars);
            calls += world.batches.iter().filter(|batch| batch.instances.count > 0).count() as u32;
        }
        queue.submit([encoder.finish()]);
        queue.present(texture);
        self.draw_calls = calls;
    }
}

fn write_globals(
    queue: &wgpu::Queue,
    buffer: &wgpu::Buffer,
    camera: &Camera,
    world: &World,
    marker: Option<Marker>,
    seconds: f32,
) {
    let mut globals = [0.0_f32; GLOBAL_FLOATS];
    for (column, values) in camera.view_projection().iter().enumerate() {
        globals[column * 4..][..4].copy_from_slice(values);
    }
    globals[16..20].copy_from_slice(&SUN);
    globals[20..24].copy_from_slice(&[world.map_size as f32, seconds, SPRITE_SPAN, SPRITE_CENTER]);
    if let Some(marker) = marker.filter(|marker| marker.age < MARKER_SECONDS) {
        globals[24..28].copy_from_slice(&[marker.at[0], marker.at[1], marker.age, 1.0]);
        globals[28..31].copy_from_slice(&linear(if marker.attack { 0x00ff_4a2c } else { 0x00ff_dc78 }));
    }
    let [columns, rows] = world.sprite_grid;
    globals[32..].copy_from_slice(&[columns, PITCH.cos(), -PITCH.sin(), rows]);
    queue.write_buffer(buffer, 0, bytemuck::cast_slice(&globals));
}

/// Mengisi seluruh tekstur.
fn fill(queue: &wgpu::Queue, texture: &wgpu::Texture, bytes: &[u8]) {
    let size = texture.size();
    let layout = wgpu::TexelCopyBufferLayout {
        offset: 0,
        bytes_per_row: Some(bytes.len() as u32 / size.height),
        rows_per_image: Some(size.height),
    };
    queue.write_texture(texture.as_image_copy(), bytes, layout, size);
}

fn binding_layout(device: &wgpu::Device) -> wgpu::BindGroupLayout {
    let texture = |filterable| wgpu::BindingType::Texture {
        sample_type: wgpu::TextureSampleType::Float { filterable },
        view_dimension: wgpu::TextureViewDimension::D2,
        multisampled: false,
    };
    let kinds = [
        wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Uniform,
            has_dynamic_offset: false,
            min_binding_size: None,
        },
        texture(false),
        texture(true),
        texture(true),
        wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
        texture(true),
        wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
    ];
    let entries: Vec<_> = (0..)
        .zip(kinds)
        .map(|(binding, ty)| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
            ty,
            count: None,
        })
        .collect();
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some("dunia"), entries: &entries })
}

impl Batch {
    fn new(device: &wgpu::Device, queue: &wgpu::Queue, meshes: &[MeshArt; 2]) -> Self {
        let (vertices, mut indices, levels) = crate::look::join_levels(meshes);
        // Ukuran tulis buffer harus kelipatan 4 byte, sedangkan satu indeks hanya 2 byte.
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
            vertices: buffer("titik", &vertices, wgpu::BufferUsages::VERTEX),
            indices: buffer("indeks", bytemuck::cast_slice(&indices), wgpu::BufferUsages::INDEX),
            levels,
            instances: List::new(device, INSTANCE_FLOATS),
        }
    }
}

impl List {
    fn new(device: &wgpu::Device, stride: usize) -> Self {
        Self { buffer: Self::buffer(device, stride, 64), stride, count: 0 }
    }

    fn buffer(device: &wgpu::Device, stride: usize, count: usize) -> wgpu::Buffer {
        device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("benda"),
            size: (count * stride * 4) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        })
    }

    fn fill(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, values: &[f32]) {
        let bytes: &[u8] = bytemuck::cast_slice(values);
        let count = values.len() / self.stride;
        if bytes.len() as u64 > self.buffer.size() {
            self.buffer = Self::buffer(device, self.stride, count.next_power_of_two());
        }
        if !bytes.is_empty() {
            queue.write_buffer(&self.buffer, 0, bytes);
        }
        self.count = count as u32;
    }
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
    shapes: wgpu::RenderPipeline,
    models: wgpu::RenderPipeline,
    sprites: wgpu::RenderPipeline,
    bars: wgpu::RenderPipeline,
}

/// Cara satu jalur gambar memperlakukan kedalaman dan warna.
#[derive(Clone, Copy, PartialEq)]
enum Style {
    /// Menutupi yang di belakangnya.
    Solid,
    /// Sama, tetapi terlihat dari dua sisi.
    Sheet,
    /// Tembus pandang di atas tanah.
    Decal,
    /// Selalu di depan.
    Front,
}

impl Pipelines {
    fn new(device: &wgpu::Device, bindings: &wgpu::BindGroupLayout, format: wgpu::TextureFormat, samples: u32) -> Self {
        const VERTEX: [wgpu::VertexAttribute; 3] =
            wgpu::vertex_attr_array![0 => Snorm16x4, 1 => Snorm8x4, 2 => Unorm8x4];
        const INSTANCE: [wgpu::VertexAttribute; 4] =
            wgpu::vertex_attr_array![3 => Float32x4, 4 => Float32x4, 5 => Float32x4, 6 => Float32x4];
        const SPRITE: [wgpu::VertexAttribute; 3] =
            wgpu::vertex_attr_array![0 => Float32x4, 1 => Float32x4, 2 => Float32x2];
        const SHAPE: [wgpu::VertexAttribute; 3] =
            wgpu::vertex_attr_array![0 => Float32x4, 1 => Float32x4, 2 => Float32x4];
        let shader = device.create_shader_module(wgpu::include_wgsl!("shader.wgsl"));
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("dunia"),
            bind_group_layouts: &[Some(bindings)],
            immediate_size: 0,
        });
        let vertices = wgpu::VertexBufferLayout {
            array_stride: VERTEX_BYTES as u64,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &VERTEX,
        };
        fn per_instance(floats: usize, attributes: &[wgpu::VertexAttribute]) -> wgpu::VertexBufferLayout<'_> {
            wgpu::VertexBufferLayout {
                array_stride: (floats * 4) as u64,
                step_mode: wgpu::VertexStepMode::Instance,
                attributes,
            }
        }
        let shapes = per_instance(SHAPE_FLOATS, &SHAPE);

        let pipeline = |label, vertex, fragment, buffers: &[Option<wgpu::VertexBufferLayout<'_>>], style: Style| {
            let writes_depth = matches!(style, Style::Solid | Style::Sheet);
            let depth_compare =
                if style == Style::Front { wgpu::CompareFunction::Always } else { wgpu::CompareFunction::LessEqual };
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(label),
                layout: Some(&layout),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some(vertex),
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                    buffers,
                },
                primitive: wgpu::PrimitiveState {
                    cull_mode: (style == Style::Solid).then_some(wgpu::Face::Back),
                    ..Default::default()
                },
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: DEPTH_FORMAT,
                    depth_write_enabled: Some(writes_depth),
                    depth_compare: Some(depth_compare),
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
                        blend: (!writes_depth).then_some(wgpu::BlendState::ALPHA_BLENDING),
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                multiview_mask: None,
                cache: None,
            })
        };
        Self {
            ground: pipeline("tanah", "ground_vertex", "ground_fragment", &[], Style::Decal),
            shapes: pipeline("bentuk", "shape_vertex", "shape_fragment", &[Some(shapes.clone())], Style::Decal),
            models: pipeline(
                "model",
                "model_vertex",
                "model_fragment",
                &[Some(vertices), Some(per_instance(INSTANCE_FLOATS, &INSTANCE))],
                Style::Solid,
            ),
            sprites: pipeline(
                "gambar unit",
                "sprite_vertex",
                "sprite_fragment",
                &[Some(per_instance(SPRITE_FLOATS, &SPRITE))],
                Style::Sheet,
            ),
            bars: pipeline("bar", "shape_vertex", "shape_fragment", &[Some(shapes)], Style::Front),
        }
    }
}
