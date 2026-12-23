use std::sync::mpsc;

use wgpu::util::DeviceExt;

use crate::render::camera::Camera2d;
use crate::render::tess::{Vertex, tessellate_state};
use crate::{Config, Error, Frame, Result, Scene};

const SAMPLE_COUNT: u32 = 4;
const TEXTURE_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
const MAP_ALIGNMENT: u32 = 256;

/// Offscreen GPU renderer for 2D scenes.
pub struct Renderer {
    device: wgpu::Device,
    queue: wgpu::Queue,
    pipeline: wgpu::RenderPipeline,
    bind_group: wgpu::BindGroup,
    uniform_buffer: wgpu::Buffer,
    msaa_view: wgpu::TextureView,
    resolve_texture: wgpu::Texture,
    resolve_view: wgpu::TextureView,
    readback_buffer: wgpu::Buffer,
    _msaa_texture: wgpu::Texture,
    config: Config,
    padded_bytes_per_row: u32,
}

impl Renderer {
    /// Creates a renderer for the given configuration.
    pub fn new(config: &Config) -> Result<Self> {
        if config.width == 0 || config.height == 0 {
            return Err(Error::InvalidInput(
                "width and height must be greater than zero".into(),
            ));
        }
        if !(config.frame_height > 0.0 && config.frame_height.is_finite()) {
            return Err(Error::InvalidInput(
                "frame_height must be a positive finite number".into(),
            ));
        }

        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let adapter = request_adapter(&instance)?;
        let (device, queue) =
            pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
                label: Some("manimate device"),
                ..Default::default()
            }))?;

        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("manimate shader"),
            source: wgpu::ShaderSource::Wgsl(include_str!("shader.wgsl").into()),
        });

        let uniform_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("manimate camera uniform"),
            size: 64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        let bind_group_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("manimate bind group layout"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
        });

        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("manimate bind group"),
            layout: &bind_group_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: uniform_buffer.as_entire_binding(),
            }],
        });

        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("manimate pipeline layout"),
            bind_group_layouts: &[Some(&bind_group_layout)],
            immediate_size: 0,
        });

        let vertex_layout = Vertex::layout();
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("manimate 2d pipeline"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_main"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                buffers: &[Some(vertex_layout)],
            },
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState {
                count: SAMPLE_COUNT,
                mask: !0,
                alpha_to_coverage_enabled: false,
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_main"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: TEXTURE_FORMAT,
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });

        let extent = wgpu::Extent3d {
            width: config.width,
            height: config.height,
            depth_or_array_layers: 1,
        };

        let msaa_texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("manimate msaa color"),
            size: extent,
            mip_level_count: 1,
            sample_count: SAMPLE_COUNT,
            dimension: wgpu::TextureDimension::D2,
            format: TEXTURE_FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let msaa_view = msaa_texture.create_view(&wgpu::TextureViewDescriptor::default());

        let resolve_texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("manimate render target"),
            size: extent,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: TEXTURE_FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let resolve_view = resolve_texture.create_view(&wgpu::TextureViewDescriptor::default());

        let unpadded_bytes_per_row = config.width * 4;
        let padded_bytes_per_row = align_to(unpadded_bytes_per_row, MAP_ALIGNMENT);
        let readback_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("manimate readback"),
            size: u64::from(padded_bytes_per_row) * u64::from(config.height),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });

        Ok(Self {
            device,
            queue,
            pipeline,
            bind_group,
            uniform_buffer,
            msaa_view,
            resolve_texture,
            resolve_view,
            readback_buffer,
            _msaa_texture: msaa_texture,
            config: config.clone(),
            padded_bytes_per_row,
        })
    }

    /// Renders a scene's final frame and returns its RGBA pixels.
    pub fn render(&self, scene: &Scene) -> Result<Frame> {
        self.render_at(scene, scene.duration())
    }

    /// Renders a scene at `time` seconds and returns its RGBA pixels.
    pub fn render_at(&self, scene: &Scene, time: f32) -> Result<Frame> {
        if scene.config().width != self.config.width || scene.config().height != self.config.height
        {
            return Err(Error::InvalidInput(
                "renderer and scene dimensions do not match".into(),
            ));
        }

        let state = scene.evaluate(time);
        let mesh = tessellate_state(&state)?;
        let camera_state = state.camera();
        let frame_height = camera_state.frame_height;
        let frame_width = frame_height * self.config.width as f32 / self.config.height as f32;
        let camera = Camera2d::centered(camera_state.center, frame_width, frame_height);
        let matrix = camera.view_proj().to_cols_array();
        self.queue
            .write_buffer(&self.uniform_buffer, 0, bytemuck::cast_slice(&matrix));

        let vertex_buffer = if mesh.vertices.is_empty() {
            None
        } else {
            Some(
                self.device
                    .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                        label: Some("manimate vertices"),
                        contents: bytemuck::cast_slice(&mesh.vertices),
                        usage: wgpu::BufferUsages::VERTEX,
                    }),
            )
        };
        let index_buffer = if mesh.indices.is_empty() {
            None
        } else {
            Some(
                self.device
                    .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                        label: Some("manimate indices"),
                        contents: bytemuck::cast_slice(&mesh.indices),
                        usage: wgpu::BufferUsages::INDEX,
                    }),
            )
        };

        let background = self.config.background;
        let clear = wgpu::Color {
            r: f64::from(background.r),
            g: f64::from(background.g),
            b: f64::from(background.b),
            a: f64::from(background.a),
        };

        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("manimate frame encoder"),
            });
        {
            let attachment = wgpu::RenderPassColorAttachment {
                view: &self.msaa_view,
                depth_slice: None,
                resolve_target: Some(&self.resolve_view),
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(clear),
                    store: wgpu::StoreOp::Discard,
                },
            };
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("manimate render pass"),
                color_attachments: &[Some(attachment)],
                ..Default::default()
            });
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, &self.bind_group, &[]);
            if let (Some(vertex_buffer), Some(index_buffer)) = (&vertex_buffer, &index_buffer) {
                pass.set_vertex_buffer(0, vertex_buffer.slice(..));
                pass.set_index_buffer(index_buffer.slice(..), wgpu::IndexFormat::Uint32);
                pass.draw_indexed(0..mesh.indices.len() as u32, 0, 0..1);
            }
        }

        encoder.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo {
                texture: &self.resolve_texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyBufferInfo {
                buffer: &self.readback_buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(self.padded_bytes_per_row),
                    rows_per_image: Some(self.config.height),
                },
            },
            wgpu::Extent3d {
                width: self.config.width,
                height: self.config.height,
                depth_or_array_layers: 1,
            },
        );

        self.queue.submit(Some(encoder.finish()));

        let (sender, receiver) = mpsc::channel();
        self.readback_buffer
            .slice(..)
            .map_async(wgpu::MapMode::Read, move |result| {
                let _ = sender.send(result);
            });
        self.device
            .poll(wgpu::PollType::wait_indefinitely())
            .map_err(|_| Error::Readback)?;
        receiver
            .recv()
            .map_err(|_| Error::Readback)?
            .map_err(|_| Error::Readback)?;

        let mapped = self
            .readback_buffer
            .slice(..)
            .get_mapped_range()
            .map_err(|_| Error::Readback)?;
        let row_bytes = self.config.width as usize * 4;
        let padded_row_bytes = self.padded_bytes_per_row as usize;
        let mut rgba = vec![0u8; row_bytes * self.config.height as usize];
        for row in 0..self.config.height as usize {
            let source_start = row * padded_row_bytes;
            let destination_start = row * row_bytes;
            rgba[destination_start..destination_start + row_bytes]
                .copy_from_slice(&mapped[source_start..source_start + row_bytes]);
        }
        drop(mapped);
        self.readback_buffer.unmap();

        Ok(Frame {
            width: self.config.width,
            height: self.config.height,
            rgba,
        })
    }
}

fn request_adapter(instance: &wgpu::Instance) -> Result<wgpu::Adapter> {
    let first_error =
        match pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            compatible_surface: None,
            force_fallback_adapter: false,
            apply_limit_buckets: false,
        })) {
            Ok(adapter) => return Ok(adapter),
            Err(error) => error,
        };

    pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
        power_preference: wgpu::PowerPreference::HighPerformance,
        compatible_surface: None,
        force_fallback_adapter: true,
        apply_limit_buckets: false,
    }))
    .map_err(|_| Error::Adapter(first_error))
}

fn align_to(value: u32, alignment: u32) -> u32 {
    value.div_ceil(alignment) * alignment
}
