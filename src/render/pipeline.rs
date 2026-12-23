use std::sync::mpsc;

use crate::render::frame::{PreparedFrame, prepare_frame};
#[cfg(feature = "three")]
use crate::render::gpu::create_vertex_buffer_3d;
use crate::render::gpu::{
    SAMPLE_COUNT, TEXTURE_FORMAT, align_to, create_bind_group, create_bind_group_layout,
    create_index_buffer, create_pipeline, create_uniform_buffer, create_vertex_buffer,
    request_adapter,
};
use crate::render::tess::Vertex;
use crate::{Config, Error, Frame, RenderStats, Result, Scene};

const MAP_ALIGNMENT: u32 = 256;
#[cfg(feature = "three")]
const LIGHT_DIRECTION: [f32; 4] = [0.5, -0.5, 0.8, 0.0];

/// Offscreen GPU renderer for 2D scenes and optional 3D layers.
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
    #[cfg(feature = "three")]
    three_pipeline: wgpu::RenderPipeline,
    #[cfg(feature = "three")]
    three_bind_group: wgpu::BindGroup,
    #[cfg(feature = "three")]
    three_uniform_buffer: wgpu::Buffer,
    #[cfg(feature = "three")]
    depth_view: wgpu::TextureView,
    #[cfg(feature = "three")]
    _depth_texture: wgpu::Texture,
}

impl Renderer {
    /// Creates a renderer for the given configuration.
    pub fn new(config: &Config) -> Result<Self> {
        validate_config(config)?;
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let adapter = request_adapter(&instance)?;
        let (device, queue) =
            pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
                label: Some("manimate device"),
                ..Default::default()
            }))?;
        Self::build(device, queue, config, TEXTURE_FORMAT)
    }

    #[cfg(feature = "preview")]
    /// Creates a renderer targeting a specific color format (used by preview).
    pub(crate) fn new_for_surface(
        config: &Config,
        instance: &wgpu::Instance,
        surface: &wgpu::Surface<'_>,
    ) -> Result<(Self, wgpu::SurfaceConfiguration)> {
        validate_config(config)?;
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            compatible_surface: Some(surface),
            force_fallback_adapter: false,
            apply_limit_buckets: false,
        }))
        .or_else(|_| {
            pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::HighPerformance,
                compatible_surface: Some(surface),
                force_fallback_adapter: true,
                apply_limit_buckets: false,
            }))
        })?;
        let (device, queue) =
            pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
                label: Some("manimate preview device"),
                ..Default::default()
            }))?;
        let capabilities = surface.get_capabilities(&adapter);
        let Some(format) = capabilities
            .formats
            .iter()
            .copied()
            .find(|format| {
                matches!(
                    format,
                    wgpu::TextureFormat::Bgra8UnormSrgb | wgpu::TextureFormat::Rgba8UnormSrgb
                )
            })
            .or_else(|| capabilities.formats.first().copied())
        else {
            return Err(Error::InvalidInput(
                "surface reported no supported formats".into(),
            ));
        };
        let surface_config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format,
            color_space: wgpu::SurfaceColorSpace::Auto,
            width: config.width,
            height: config.height,
            present_mode: wgpu::PresentMode::AutoVsync,
            alpha_mode: capabilities
                .alpha_modes
                .first()
                .copied()
                .unwrap_or(wgpu::CompositeAlphaMode::Opaque),
            view_formats: vec![],
            desired_maximum_frame_latency: 2,
        };
        let renderer = Self::build(device, queue, config, format)?;
        Ok((renderer, surface_config))
    }

    fn build(
        device: wgpu::Device,
        queue: wgpu::Queue,
        config: &Config,
        format: wgpu::TextureFormat,
    ) -> Result<Self> {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("manimate shader"),
            source: wgpu::ShaderSource::Wgsl(include_str!("shader.wgsl").into()),
        });
        let uniform_buffer = create_uniform_buffer(&device, "manimate camera uniform", 64);
        let bind_group_layout = create_bind_group_layout(&device, "manimate bind group layout");
        let bind_group = create_bind_group(
            &device,
            "manimate bind group",
            &bind_group_layout,
            &uniform_buffer,
        );
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("manimate pipeline layout"),
            bind_group_layouts: &[Some(&bind_group_layout)],
            immediate_size: 0,
        });

        #[cfg(feature = "three")]
        let two_d_depth = Some(wgpu::DepthStencilState {
            format: wgpu::TextureFormat::Depth32Float,
            depth_write_enabled: Some(false),
            depth_compare: Some(wgpu::CompareFunction::Always),
            stencil: wgpu::StencilState::default(),
            bias: wgpu::DepthBiasState::default(),
        });
        #[cfg(not(feature = "three"))]
        let two_d_depth = None;

        let pipeline = create_pipeline(
            &device,
            &shader,
            &pipeline_layout,
            Vertex::layout(),
            "manimate 2d pipeline",
            format,
            two_d_depth,
        );

        #[cfg(feature = "three")]
        let (three_pipeline, three_bind_group, three_uniform_buffer) = {
            let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some("manimate 3d shader"),
                source: wgpu::ShaderSource::Wgsl(include_str!("shader3d.wgsl").into()),
            });
            let buffer = create_uniform_buffer(&device, "manimate 3d uniform", 80);
            let bind_group = create_bind_group(
                &device,
                "manimate 3d bind group",
                &bind_group_layout,
                &buffer,
            );
            let depth = Some(wgpu::DepthStencilState {
                format: wgpu::TextureFormat::Depth32Float,
                depth_write_enabled: Some(true),
                depth_compare: Some(wgpu::CompareFunction::Less),
                stencil: wgpu::StencilState::default(),
                bias: wgpu::DepthBiasState::default(),
            });
            let pipeline = create_pipeline(
                &device,
                &shader,
                &pipeline_layout,
                crate::render::three::Vertex3D::layout(),
                "manimate 3d pipeline",
                format,
                depth,
            );
            (pipeline, bind_group, buffer)
        };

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
            format,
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
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let resolve_view = resolve_texture.create_view(&wgpu::TextureViewDescriptor::default());

        #[cfg(feature = "three")]
        let depth_texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("manimate depth"),
            size: extent,
            mip_level_count: 1,
            sample_count: SAMPLE_COUNT,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Depth32Float,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        #[cfg(feature = "three")]
        let depth_view = depth_texture.create_view(&wgpu::TextureViewDescriptor::default());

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
            #[cfg(feature = "three")]
            three_pipeline,
            #[cfg(feature = "three")]
            three_bind_group,
            #[cfg(feature = "three")]
            three_uniform_buffer,
            #[cfg(feature = "three")]
            depth_view,
            #[cfg(feature = "three")]
            _depth_texture: depth_texture,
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
        let prepared = prepare_frame(scene, &self.config, time)?;
        self.submit_prepared(&prepared).map(|(frame, _)| frame)
    }

    /// Renders a scene at `time` and returns both pixels and timing totals.
    pub fn render_at_with_stats(&self, scene: &Scene, time: f32) -> Result<(Frame, RenderStats)> {
        if scene.config().width != self.config.width || scene.config().height != self.config.height
        {
            return Err(Error::InvalidInput(
                "renderer and scene dimensions do not match".into(),
            ));
        }
        let wall_start = std::time::Instant::now();
        let prepared = prepare_frame(scene, &self.config, time)?;
        let (frame, gpu_time) = self.submit_prepared(&prepared)?;
        let mut stats = RenderStats {
            frames: 1,
            ..RenderStats::default()
        };
        stats.add_evaluate(prepared.evaluate_time);
        stats.add_tessellate(prepared.tessellate_time);
        stats.add_gpu(gpu_time);
        stats.wall_ms = wall_start.elapsed().as_secs_f64() * 1000.0;
        Ok((frame, stats))
    }

    /// Uploads a prepared frame to the GPU and reads the pixels back.
    pub(crate) fn submit_prepared(
        &self,
        prepared: &PreparedFrame,
    ) -> Result<(Frame, std::time::Duration)> {
        let command = self.build_command(prepared, &self.resolve_view, true);
        let gpu_start = std::time::Instant::now();
        self.queue.submit(Some(command));
        let frame = self.read_back()?;
        Ok((frame, gpu_start.elapsed()))
    }

    #[cfg(feature = "preview")]
    /// Configures a preview surface to match this renderer's device and format.
    pub(crate) fn configure_surface(
        &self,
        surface: &wgpu::Surface<'_>,
        config: &wgpu::SurfaceConfiguration,
    ) {
        surface.configure(&self.device, config);
    }

    #[cfg(feature = "preview")]
    /// Presents a rendered surface texture to the window.
    pub(crate) fn present(&self, frame: wgpu::SurfaceTexture) {
        self.queue.present(frame);
    }

    #[cfg(feature = "preview")]
    /// Draws a prepared frame directly into a window surface texture view.
    pub(crate) fn render_to_surface(&self, prepared: &PreparedFrame, target: &wgpu::TextureView) {
        let command = self.build_command(prepared, target, false);
        self.queue.submit(Some(command));
    }

    fn build_command(
        &self,
        prepared: &PreparedFrame,
        resolve_view: &wgpu::TextureView,
        copy_to_readback: bool,
    ) -> wgpu::CommandBuffer {
        let mesh = &prepared.mesh;
        self.queue.write_buffer(
            &self.uniform_buffer,
            0,
            bytemuck::cast_slice(&prepared.matrix_2d),
        );

        #[cfg(feature = "three")]
        {
            let mut data = [0.0_f32; 20];
            data[..16].copy_from_slice(&prepared.matrix_3d);
            data[16..20].copy_from_slice(&LIGHT_DIRECTION);
            self.queue
                .write_buffer(&self.three_uniform_buffer, 0, bytemuck::cast_slice(&data));
        }

        let vertex_buffer = create_vertex_buffer(&self.device, &mesh.vertices);
        let index_buffer = create_index_buffer(&self.device, &mesh.indices);
        #[cfg(feature = "three")]
        let three_mesh = &prepared.three_mesh;
        #[cfg(feature = "three")]
        let three_vertex_buffer = create_vertex_buffer_3d(&self.device, &three_mesh.vertices);
        #[cfg(feature = "three")]
        let three_index_buffer = create_index_buffer(&self.device, &three_mesh.indices);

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
                resolve_target: Some(resolve_view),
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(clear),
                    store: wgpu::StoreOp::Discard,
                },
            };
            #[cfg(feature = "three")]
            let depth_attachment = Some(wgpu::RenderPassDepthStencilAttachment {
                view: &self.depth_view,
                depth_ops: Some(wgpu::Operations {
                    load: wgpu::LoadOp::Clear(1.0),
                    store: wgpu::StoreOp::Discard,
                }),
                stencil_ops: None,
            });
            #[cfg(not(feature = "three"))]
            let depth_attachment = None;
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("manimate render pass"),
                color_attachments: &[Some(attachment)],
                depth_stencil_attachment: depth_attachment,
                ..Default::default()
            });

            #[cfg(feature = "three")]
            if let (Some(vertex_buffer), Some(index_buffer)) =
                (&three_vertex_buffer, &three_index_buffer)
            {
                pass.set_pipeline(&self.three_pipeline);
                pass.set_bind_group(0, &self.three_bind_group, &[]);
                pass.set_vertex_buffer(0, vertex_buffer.slice(..));
                pass.set_index_buffer(index_buffer.slice(..), wgpu::IndexFormat::Uint32);
                pass.draw_indexed(0..three_mesh.indices.len() as u32, 0, 0..1);
            }

            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, &self.bind_group, &[]);
            if let (Some(vertex_buffer), Some(index_buffer)) = (&vertex_buffer, &index_buffer) {
                pass.set_vertex_buffer(0, vertex_buffer.slice(..));
                pass.set_index_buffer(index_buffer.slice(..), wgpu::IndexFormat::Uint32);
                pass.draw_indexed(0..mesh.indices.len() as u32, 0, 0..1);
            }
        }

        if copy_to_readback {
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
        }

        encoder.finish()
    }

    fn read_back(&self) -> Result<Frame> {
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
        let rgba = if padded_row_bytes == row_bytes {
            mapped.to_vec()
        } else {
            let mut rgba = Vec::with_capacity(row_bytes * self.config.height as usize);
            for row in 0..self.config.height as usize {
                let source_start = row * padded_row_bytes;
                rgba.extend_from_slice(&mapped[source_start..source_start + row_bytes]);
            }
            rgba
        };
        drop(mapped);
        self.readback_buffer.unmap();

        Ok(Frame {
            width: self.config.width,
            height: self.config.height,
            rgba,
        })
    }
}

fn validate_config(config: &Config) -> Result<()> {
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
    Ok(())
}
