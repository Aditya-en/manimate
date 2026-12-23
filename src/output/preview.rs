use std::sync::Arc;
use std::time::Instant;

use winit::application::ApplicationHandler;
use winit::dpi::PhysicalSize;
use winit::event::{ElementState, KeyEvent, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{KeyCode, PhysicalKey};
use winit::window::{Window, WindowId};

use crate::render::{RenderStats, Renderer, prepare_frame};
use crate::{Config, Error, Result, Scene};

/// Playback state for the preview window.
pub(crate) struct PreviewController {
    pub(crate) time: f32,
    pub(crate) duration: f32,
    pub(crate) fps: u32,
    pub(crate) playing: bool,
}

impl PreviewController {
    fn new(duration: f32, fps: u32) -> Self {
        Self {
            time: 0.0,
            duration: if duration.is_finite() && duration > 0.0 {
                duration
            } else {
                0.0
            },
            fps: fps.max(1),
            playing: false,
        }
    }

    fn toggle_play(&mut self) {
        if !self.playing && self.time >= self.duration {
            self.time = 0.0;
        }
        self.playing = !self.playing;
    }

    fn step(&mut self, frames: i32) {
        self.playing = false;
        let delta = frames as f32 / self.fps as f32;
        self.time = (self.time + delta).clamp(0.0, self.duration);
    }

    fn scrub(&mut self, seconds: f32) {
        self.playing = false;
        if seconds.is_finite() {
            self.time = (self.time + seconds).clamp(0.0, self.duration);
        }
    }

    fn advance(&mut self, delta: f32) {
        if self.playing && delta.is_finite() && delta > 0.0 {
            self.time = (self.time + delta).min(self.duration);
            if self.time >= self.duration {
                self.playing = false;
            }
        }
    }

    fn handle_key(&mut self, code: KeyCode) -> bool {
        match code {
            KeyCode::Space => self.toggle_play(),
            KeyCode::ArrowRight => self.step(1),
            KeyCode::ArrowLeft => self.step(-1),
            KeyCode::Period => self.scrub(0.25),
            KeyCode::Comma => self.scrub(-0.25),
            KeyCode::Home => {
                self.playing = false;
                self.time = 0.0;
            }
            KeyCode::End => {
                self.playing = false;
                self.time = self.duration;
            }
            KeyCode::KeyR => {
                self.playing = false;
                self.time = 0.0;
            }
            KeyCode::Escape => return true,
            _ => {}
        }
        false
    }
}

struct PreviewState {
    window: Arc<Window>,
    surface: wgpu::Surface<'static>,
    surface_config: wgpu::SurfaceConfiguration,
    renderer: Renderer,
    controller: PreviewController,
    config: Config,
    last_tick: Instant,
    playing_frames: usize,
    playing_time: f32,
}

struct PreviewApp<'a> {
    scene: &'a Scene,
    state: Option<PreviewState>,
    stats: RenderStats,
    started: Instant,
    first_frame_ms: Option<f64>,
    error: Option<String>,
}

impl<'a> PreviewApp<'a> {
    fn new(scene: &'a Scene) -> Self {
        Self {
            scene,
            state: None,
            stats: RenderStats::default(),
            started: Instant::now(),
            first_frame_ms: None,
            error: None,
        }
    }
}

impl ApplicationHandler for PreviewApp<'_> {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.state.is_some() {
            return;
        }
        let config = self.scene.config().clone();
        let attributes = Window::default_attributes()
            .with_title("manimate preview | Space play/pause | Left/Right step | ,/. scrub | Home/End | Esc close")
            .with_inner_size(PhysicalSize::new(config.width, config.height));
        let window = match event_loop.create_window(attributes) {
            Ok(window) => Arc::new(window),
            Err(error) => {
                self.error = Some(format!("failed to create preview window: {error}"));
                event_loop.exit();
                return;
            }
        };
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let surface = match instance.create_surface(Arc::clone(&window)) {
            Ok(surface) => surface,
            Err(error) => {
                self.error = Some(format!("failed to create preview surface: {error}"));
                event_loop.exit();
                return;
            }
        };
        let (renderer, surface_config) =
            match Renderer::new_for_surface(&config, &instance, &surface) {
                Ok(result) => result,
                Err(error) => {
                    self.error = Some(format!("failed to initialize preview renderer: {error}"));
                    event_loop.exit();
                    return;
                }
            };
        renderer.configure_surface(&surface, &surface_config);
        let controller = PreviewController::new(self.scene.duration(), config.fps);
        self.state = Some(PreviewState {
            window,
            surface,
            surface_config,
            renderer,
            controller,
            config,
            last_tick: Instant::now(),
            playing_frames: 0,
            playing_time: 0.0,
        });
        if let Some(state) = &self.state {
            state.window.request_redraw();
        }
    }

    fn window_event(
        &mut self,
        event_loop: &ActiveEventLoop,
        _window_id: WindowId,
        event: WindowEvent,
    ) {
        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::KeyboardInput {
                event:
                    KeyEvent {
                        physical_key: PhysicalKey::Code(code),
                        state: ElementState::Pressed,
                        ..
                    },
                ..
            } => {
                let Some(state) = &mut self.state else {
                    return;
                };
                if state.controller.handle_key(code) {
                    event_loop.exit();
                } else {
                    state.last_tick = Instant::now();
                    state.window.request_redraw();
                }
            }
            WindowEvent::RedrawRequested => {
                let Some(state) = &mut self.state else {
                    return;
                };
                let prepared = match prepare_frame(self.scene, &state.config, state.controller.time)
                {
                    Ok(prepared) => prepared,
                    Err(error) => {
                        self.error = Some(format!("preview frame preparation failed: {error}"));
                        event_loop.exit();
                        return;
                    }
                };
                let frame = match state.surface.get_current_texture() {
                    wgpu::CurrentSurfaceTexture::Success(frame) => frame,
                    wgpu::CurrentSurfaceTexture::Suboptimal(frame) => {
                        state
                            .renderer
                            .configure_surface(&state.surface, &state.surface_config);
                        frame
                    }
                    wgpu::CurrentSurfaceTexture::Outdated | wgpu::CurrentSurfaceTexture::Lost => {
                        state
                            .renderer
                            .configure_surface(&state.surface, &state.surface_config);
                        state.window.request_redraw();
                        return;
                    }
                    wgpu::CurrentSurfaceTexture::Timeout
                    | wgpu::CurrentSurfaceTexture::Occluded => return,
                    wgpu::CurrentSurfaceTexture::Validation => {
                        self.error = Some("preview surface validation error".into());
                        event_loop.exit();
                        return;
                    }
                };
                let view = frame
                    .texture
                    .create_view(&wgpu::TextureViewDescriptor::default());
                let gpu_start = Instant::now();
                state.renderer.render_to_surface(&prepared, &view);
                state.renderer.present(frame);
                if self.first_frame_ms.is_none() {
                    self.first_frame_ms = Some(self.started.elapsed().as_secs_f64() * 1000.0);
                }
                self.stats.frames += 1;
                if state.controller.playing {
                    state.playing_frames += 1;
                }
                self.stats.add_evaluate(prepared.evaluate_time);
                self.stats.add_tessellate(prepared.tessellate_time);
                self.stats.add_gpu(gpu_start.elapsed());
            }
            _ => {}
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        if self.error.is_some() {
            event_loop.exit();
            return;
        }
        let Some(state) = &mut self.state else {
            return;
        };
        let now = Instant::now();
        let delta = now.duration_since(state.last_tick).as_secs_f32();
        state.last_tick = now;
        if state.controller.playing {
            state.controller.advance(delta);
            state.playing_time += delta;
            state.window.request_redraw();
            event_loop.set_control_flow(ControlFlow::Poll);
        } else {
            event_loop.set_control_flow(ControlFlow::Wait);
        }
    }
}

/// Opens the interactive preview window for a scene.
pub(crate) fn run_preview(scene: &Scene, print_stats: bool) -> Result<()> {
    let event_loop = EventLoop::new().map_err(|error| {
        Error::InvalidInput(format!("failed to create preview event loop: {error}"))
    })?;
    event_loop.set_control_flow(ControlFlow::Wait);
    let mut app = PreviewApp::new(scene);
    let result = event_loop.run_app(&mut app);
    if let Some(error) = app.error {
        return Err(Error::InvalidInput(error));
    }
    result.map_err(|error| Error::InvalidInput(format!("preview loop failed: {error}")))?;
    if print_stats {
        app.stats.wall_ms = app.started.elapsed().as_secs_f64() * 1000.0;
        if let Some(first) = app.first_frame_ms {
            println!("first frame: {first:.3} ms");
        }
        if let Some(state) = &app.state
            && state.playing_time > 0.0
        {
            println!(
                "playback: {} frames in {:.3} s ({:.1} fps)",
                state.playing_frames,
                state.playing_time,
                state.playing_frames as f32 / state.playing_time
            );
        }
        println!("preview:\n{}", app.stats.summary());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn controller_playback_and_keys() {
        let mut controller = PreviewController::new(2.0, 60);
        controller.advance(0.5);
        assert_eq!(controller.time, 0.0);
        assert!(!controller.handle_key(KeyCode::Space));
        assert!(controller.playing);
        controller.advance(0.5);
        assert!((controller.time - 0.5).abs() < 1e-5);
        controller.handle_key(KeyCode::ArrowRight);
        assert!(!controller.playing);
        assert!((controller.time - (0.5 + 1.0 / 60.0)).abs() < 1e-4);
        controller.handle_key(KeyCode::ArrowLeft);
        assert!((controller.time - 0.5).abs() < 1e-4);
        controller.handle_key(KeyCode::Period);
        assert!((controller.time - 0.75).abs() < 1e-4);
        controller.handle_key(KeyCode::Comma);
        assert!((controller.time - 0.5).abs() < 1e-4);
        controller.handle_key(KeyCode::End);
        assert!((controller.time - 2.0).abs() < 1e-6);
        controller.handle_key(KeyCode::Space);
        assert!(controller.playing);
        assert_eq!(controller.time, 0.0);
        controller.advance(5.0);
        assert!(!controller.playing);
        assert!((controller.time - 2.0).abs() < 1e-6);
        controller.handle_key(KeyCode::Home);
        assert_eq!(controller.time, 0.0);
        controller.handle_key(KeyCode::KeyR);
        assert!(!controller.playing);
        assert!(controller.handle_key(KeyCode::Escape));
        assert!(!controller.handle_key(KeyCode::KeyA));
    }
}
