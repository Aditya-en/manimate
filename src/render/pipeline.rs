use std::sync::mpsc;

use crate::render::camera::Camera2d;
#[cfg(feature = "three")]
use crate::render::gpu::create_vertex_buffer_3d;
use crate::render::gpu::{
    SAMPLE_COUNT, TEXTURE_FORMAT, align_to, create_bind_group, create_bind_group_layout,
    create_index_buffer, create_pipeline, create_uniform_buffer, create_vertex_buffer,
    request_adapter,
};
use crate::render::tess::{Vertex, tessellate_state};
use crate::{Config, Error, Frame, Result, Scene};

const MAP_ALIGNMENT: u32 = 256;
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

        let state = scene.evaluate(time);
        let mesh = tessellate_state(&state)?;
        let camera_state = state.camera();
        let frame_height = camera_state.frame_height;
        let frame_width = frame_height * self.config.width as f32 / self.config.height as f32;
        let camera = Camera2d::centered(camera_state.center, frame_width, frame_height);
        let matrix = camera.view_proj().to_cols_array();
        self.queue
            .write_buffer(&self.uniform_buffer, 0, bytemuck::cast_slice(&matrix));

        #[cfg(feature = "three")]
        let three_mesh = crate::render::three::tessellate_three(&state);
        #[cfg(feature = "three")]
        {
            let aspect = self.config.width as f32 / self.config.height as f32;
            let matrix = state.camera3d().view_proj(aspect).to_cols_array();
            let mut data = [0.0_f32; 20];
            data[..16].copy_from_slice(&matrix);
            data[16..20].copy_from_slice(&LIGHT_DIRECTION);
            self.queue
                .write_buffer(&self.three_uniform_buffer, 0, bytemuck::cast_slice(&data));
        }

        let vertex_buffer = create_vertex_buffer(&self.device, &mesh.vertices);
        let index_buffer = create_index_buffer(&self.device, &mesh.indices);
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
                resolve_target: Some(&self.resolve_view),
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
        self.read_back()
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
