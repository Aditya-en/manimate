use std::fs::File;
use std::io::BufWriter;
use std::path::Path;

use crate::{Frame, Result};

/// Writes a rendered frame to a PNG file.
pub(crate) fn write_png(path: &Path, frame: &Frame) -> Result<()> {
    let file = File::create(path)?;
    let writer = BufWriter::new(file);
    let mut encoder = png::Encoder::new(writer, frame.width, frame.height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut png_writer = encoder.write_header()?;
    png_writer.write_image_data(&frame.rgba)?;
    png_writer.finish()?;
    Ok(())
}
