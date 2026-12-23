mod camera;
mod gpu;
mod pipeline;
mod tess;
#[cfg(feature = "three")]
mod three;

pub use pipeline::Renderer;

/// A rendered image in row-major RGBA8 order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Frame {
    /// Image width in pixels.
    pub width: u32,
    /// Image height in pixels.
    pub height: u32,
    /// RGBA8 pixel data, four bytes per pixel.
    pub rgba: Vec<u8>,
}

impl Frame {
    /// Returns the RGBA color of a pixel, or `None` if out of bounds.
    pub fn pixel(&self, x: u32, y: u32) -> Option<[u8; 4]> {
        if x >= self.width || y >= self.height {
            return None;
        }
        let index = ((y * self.width + x) * 4) as usize;
        self.rgba
            .get(index..index + 4)
            .map(|pixel| [pixel[0], pixel[1], pixel[2], pixel[3]])
    }
}
