use std::path::{Path, PathBuf};

use clap::Parser;

use crate::object::{Id, Object, Shape};
use crate::output::{Mp4Writer, write_png};
use crate::{Color, Error, Frame, Renderer, Result};

/// Scene dimensions and frame settings.
#[derive(Clone, Debug, PartialEq)]
pub struct Config {
    /// Output width in pixels.
    pub width: u32,
    /// Output height in pixels.
    pub height: u32,
    /// Number of world units covered vertically by the camera.
    pub frame_height: f32,
    /// Video frame rate in frames per second.
    pub fps: u32,
    /// Background clear color.
    pub background: Color,
}

impl Config {
    /// Creates a 1080p configuration at 60 fps with a black background.
    pub fn hd() -> Self {
        Self {
            width: 1920,
            height: 1080,
            frame_height: 8.0,
            fps: 60,
            background: Color::BLACK,
        }
    }

    /// Creates a configuration with the given pixel dimensions and defaults.
    pub fn new(width: u32, height: u32) -> Self {
        Self {
            width,
            height,
            frame_height: 8.0,
            fps: 60,
            background: Color::BLACK,
        }
    }

    /// Returns the world-space width covered by the camera.
    pub fn frame_width(&self) -> f32 {
        self.frame_height * self.width as f32 / self.height as f32
    }
}

/// A scene holding a set of objects and the configuration to render them.
#[derive(Clone, Debug, Default)]
pub struct Scene {
    config: Config,
    objects: Vec<Object>,
}

impl Default for Config {
    fn default() -> Self {
        Self::hd()
    }
}

impl Scene {
    /// Creates an empty scene with the given configuration.
    pub fn new(config: Config) -> Self {
        Self {
            config,
            objects: Vec::new(),
        }
    }

    /// Returns the scene's configuration.
    pub fn config(&self) -> &Config {
        &self.config
    }

    /// Adds a shape to the scene and returns a typed handle to it.
    pub fn add<T>(&mut self, shape: Shape<T>) -> Id<T> {
        let index = self.objects.len();
        self.objects.push(shape.into());
        Id::new(index)
    }

    pub(crate) fn objects(&self) -> &[Object] {
        &self.objects
    }

    /// Renders the scene to a single RGBA frame.
    pub fn render_frame(&self) -> Result<Frame> {
        let renderer = Renderer::new(&self.config)?;
        renderer.render(self)
    }

    /// Renders the scene to a PNG file.
    pub fn render_to_png(&self, path: impl AsRef<Path>) -> Result<()> {
        let path = path.as_ref();
        ensure_parent_dir(path)?;
        let frame = self.render_frame()?;
        write_png(path, &frame)
    }

    /// Renders the scene to an MP4 file lasting `duration` seconds.
    pub fn render_to_mp4(&self, path: impl AsRef<Path>, duration: f32) -> Result<()> {
        if !(duration > 0.0 && duration.is_finite()) {
            return Err(Error::InvalidInput(
                "duration must be a positive finite number".into(),
            ));
        }
        if self.config.fps == 0 {
            return Err(Error::InvalidInput("fps must be greater than zero".into()));
        }
        let path = path.as_ref();
        ensure_parent_dir(path)?;
        let frame = self.render_frame()?;
        let frame_count = ((duration * self.config.fps as f32).round() as usize).max(1);
        let mut writer = Mp4Writer::new(path, frame.width, frame.height, self.config.fps)?;
        for _ in 0..frame_count {
            writer.write_frame(&frame.rgba)?;
        }
        writer.finish()
    }

    /// Parses command-line arguments and renders the scene.
    ///
    /// Use `--png <PATH>` and/or `--mp4 <PATH>` to choose outputs. Without
    /// either flag, an MP4 is written next to the executable's current name.
    pub fn run(&self) -> Result<()> {
        let cli = Cli::parse();
        let mut rendered = false;
        if let Some(path) = cli.png {
            self.render_to_png(&path)?;
            rendered = true;
        }
        if let Some(path) = cli.mp4 {
            self.render_to_mp4(&path, cli.duration)?;
            rendered = true;
        }
        if !rendered {
            let path = default_mp4_path();
            self.render_to_mp4(&path, cli.duration)?;
        }
        Ok(())
    }
}

#[derive(Parser)]
#[command(about = "Render a manimate scene to PNG and/or MP4")]
struct Cli {
    /// Write a PNG image to this path.
    #[arg(long)]
    png: Option<PathBuf>,
    /// Write an MP4 video to this path.
    #[arg(long)]
    mp4: Option<PathBuf>,
    /// MP4 duration in seconds.
    #[arg(long, default_value_t = 1.0)]
    duration: f32,
}

fn default_mp4_path() -> PathBuf {
    std::env::args_os()
        .next()
        .and_then(|argument| {
            PathBuf::from(argument)
                .file_stem()
                .map(|s| s.to_os_string())
        })
        .map(|stem| PathBuf::from(stem).with_extension("mp4"))
        .unwrap_or_else(|| PathBuf::from("manimate.mp4"))
}

fn ensure_parent_dir(path: &Path) -> Result<()> {
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        std::fs::create_dir_all(parent)?;
    }
    Ok(())
}
