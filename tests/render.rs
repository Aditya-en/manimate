use std::fs::File;
use std::io::BufReader;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};

use glam::Vec2;
use glam::Vec3;
use manimate::prelude::*;

static GPU_LOCK: Mutex<()> = Mutex::new(());

fn gpu_lock() -> MutexGuard<'static, ()> {
    GPU_LOCK.lock().unwrap_or_else(|error| error.into_inner())
}

fn decode_png(path: &Path) -> Result<Frame> {
    let decoder = png::Decoder::new(BufReader::new(File::open(path)?));
    let mut reader = decoder.read_info()?;
    let size = reader
        .output_buffer_size()
        .ok_or_else(|| Error::InvalidInput("PNG has no output size".into()))?;
    let mut buffer = vec![0u8; size];
    let info = reader.next_frame(&mut buffer)?;
    if info.color_type != png::ColorType::Rgba || info.bit_depth != png::BitDepth::Eight {
        return Err(Error::InvalidInput("golden PNG must be 8-bit RGBA".into()));
    }
    buffer.truncate((info.width * info.height * 4) as usize);
    Ok(Frame {
        width: info.width,
        height: info.height,
        rgba: buffer,
    })
}

fn assert_frames_close(actual: &Frame, expected: &Frame, channel_tolerance: u8) -> Result<()> {
    if actual.width != expected.width || actual.height != expected.height {
        return Err(Error::InvalidInput(format!(
            "frame dimensions differ: {}x{} vs {}x{}",
            actual.width, actual.height, expected.width, expected.height
        )));
    }
    let mut differing_pixels = 0usize;
    for (a, e) in actual
        .rgba
        .as_chunks::<4>()
        .0
        .iter()
        .zip(expected.rgba.as_chunks::<4>().0.iter())
    {
        let differs = a
            .iter()
            .zip(e)
            .any(|(a, e)| a.abs_diff(*e) > channel_tolerance);
        if differs {
            differing_pixels += 1;
        }
    }
    let total_pixels = (actual.width * actual.height) as usize;
    let fraction = differing_pixels as f64 / total_pixels as f64;
    if fraction > 0.005 {
        return Err(Error::InvalidInput(format!(
            "{differing_pixels} of {total_pixels} pixels differ by more than {channel_tolerance}"
        )));
    }
    Ok(())
}

fn golden_scene_shapes() -> Scene {
    let mut scene = Scene::new(Config::new(320, 180));
    scene.add(
        circle(1.8)
            .fill(BLUE)
            .stroke(WHITE)
            .stroke_width(0.1)
            .translate(Vec2::new(-3.0, 0.0)),
    );
    scene.add(
        square(3.0)
            .fill(RED)
            .stroke(YELLOW)
            .stroke_width(0.1)
            .translate(Vec2::new(3.0, 0.0)),
    );
    scene
}

fn golden_scene_primitives() -> Scene {
    let mut scene = Scene::new(Config::new(320, 180));
    scene.add(
        line(Vec2::new(-6.0, 2.5), Vec2::new(-2.0, 2.5))
            .stroke(WHITE)
            .stroke_width(0.12),
    );
    scene.add(
        arrow(Vec2::new(-6.0, 0.5), Vec2::new(-2.0, 0.5))
            .fill(GREEN)
            .stroke(WHITE)
            .stroke_width(0.06),
    );
    scene.add(
        polygon(&[
            Vec2::new(-0.5, -1.0),
            Vec2::new(1.0, 1.5),
            Vec2::new(2.5, -1.0),
        ])
        .fill(PURPLE)
        .stroke(WHITE)
        .stroke_width(0.08),
    );
    scene.add(
        arc(Vec2::new(4.5, 0.0), 1.8, 0.4, 4.2)
            .stroke(ORANGE)
            .stroke_width(0.18),
    );
    scene
}

#[test]
fn golden_shapes() -> Result<()> {
    let _guard = gpu_lock();
    let scene = golden_scene_shapes();
    let frame = scene.render_frame()?;
    let expected =
        decode_png(&Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/golden/shapes.png"))?;
    assert_frames_close(&frame, &expected, 8)
}

#[test]
fn golden_primitives() -> Result<()> {
    let _guard = gpu_lock();
    let scene = golden_scene_primitives();
    let frame = scene.render_frame()?;
    let expected =
        decode_png(&Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/golden/primitives.png"))?;
    assert_frames_close(&frame, &expected, 8)
}

#[test]
fn circle_and_square_pixels() -> Result<()> {
    let _guard = gpu_lock();
    let mut scene = Scene::new(Config::new(200, 200));
    scene.add(circle(2.0).fill(BLUE).stroke(WHITE).stroke_width(0.4));
    let frame = scene.render_frame()?;
    assert_eq!(frame.pixel(100, 100), Some([88, 196, 221, 255]));
    assert_eq!(frame.pixel(130, 100), Some([88, 196, 221, 255]));
    assert_eq!(frame.pixel(150, 100), Some([255, 255, 255, 255]));
    assert_eq!(frame.pixel(5, 5), Some([0, 0, 0, 255]));

    let mut scene = Scene::new(Config::new(200, 200));
    scene.add(square(4.0).fill(RED).stroke(YELLOW).stroke_width(0.4));
    let frame = scene.render_frame()?;
    assert_eq!(frame.pixel(100, 100), Some([252, 98, 85, 255]));
    assert_eq!(frame.pixel(130, 100), Some([252, 98, 85, 255]));
    assert_eq!(frame.pixel(150, 100), Some([255, 255, 0, 255]));
    assert_eq!(frame.pixel(5, 5), Some([0, 0, 0, 255]));
    Ok(())
}

#[test]
fn painter_order_uses_z_index_then_insertion() -> Result<()> {
    let _guard = gpu_lock();
    let mut scene = Scene::new(Config::new(100, 100));
    scene.add(square(8.0).fill(RED).no_stroke());
    scene.add(square(8.0).fill(BLUE).no_stroke());
    assert_eq!(
        scene.render_frame()?.pixel(50, 50),
        Some([88, 196, 221, 255])
    );

    let mut scene = Scene::new(Config::new(100, 100));
    scene.add(square(8.0).fill(RED).no_stroke().z_index(1));
    scene.add(square(8.0).fill(BLUE).no_stroke().z_index(0));
    assert_eq!(
        scene.render_frame()?.pixel(50, 50),
        Some([252, 98, 85, 255])
    );

    let mut scene = Scene::new(Config::new(100, 100));
    scene.add(square(8.0).fill(RED).no_stroke());
    scene.add(square(8.0).fill(BLUE).no_stroke().opacity(0.5));
    let pixel = scene
        .render_frame()?
        .pixel(50, 50)
        .ok_or_else(|| Error::InvalidInput("missing center pixel".into()))?;
    assert!((i32::from(pixel[0]) - 170).abs() < 8);
    assert!((i32::from(pixel[1]) - 147).abs() < 8);
    assert!((i32::from(pixel[2]) - 153).abs() < 8);
    Ok(())
}

#[test]
fn all_shape_functions_produce_visible_geometry() -> Result<()> {
    let _guard = gpu_lock();
    let frame = golden_scene_primitives().render_frame()?;
    let non_background = frame
        .rgba
        .as_chunks::<4>()
        .0
        .iter()
        .filter(|pixel| pixel[..3] != [0, 0, 0])
        .count();
    assert!(non_background > 200, "only {non_background} visible pixels");
    Ok(())
}

fn temp_path(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("manimate-tests-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("create temp dir");
    dir.join(name)
}

#[test]
fn png_and_mp4_outputs() -> Result<()> {
    let _guard = gpu_lock();
    let scene = golden_scene_shapes();
    let png_path = temp_path("shapes.png");
    scene.render_to_png(&png_path)?;
    let decoded = decode_png(&png_path)?;
    assert_frames_close(&scene.render_frame()?, &decoded, 0)?;

    if std::process::Command::new("ffmpeg")
        .arg("-version")
        .output()
        .is_err()
    {
        return Err(Error::FfmpegNotFound);
    }
    let mp4_path = temp_path("shapes.mp4");
    scene.render_to_mp4(&mp4_path, 0.2)?;
    let bytes = std::fs::read(&mp4_path)?;
    assert!(bytes.len() > 1000);
    assert_eq!(&bytes[4..8], b"ftyp");
    Ok(())
}

#[test]
fn animated_frames_evaluate_at_time() -> Result<()> {
    let _guard = gpu_lock();
    let mut scene = Scene::new(Config::new(120, 120));
    let id = scene.add(circle(2.0).fill(BLUE).no_stroke());
    scene.play(fade_in(id));

    let start = scene.render_frame_at(0.0)?;
    assert_eq!(start.pixel(60, 60), Some([0, 0, 0, 255]));
    let middle = scene.render_frame_at(0.5)?;
    let pixel = middle
        .pixel(60, 60)
        .ok_or_else(|| Error::InvalidInput("missing center pixel".into()))?;
    assert!((i32::from(pixel[0]) - 44).abs() <= 8);
    assert!((i32::from(pixel[1]) - 98).abs() <= 8);
    assert!((i32::from(pixel[2]) - 111).abs() <= 8);
    let end = scene.render_frame()?;
    assert_eq!(end.pixel(60, 60), Some([88, 196, 221, 255]));

    let start_again = scene.render_frame_at(0.0)?;
    assert_eq!(start_again.rgba, start.rgba);
    Ok(())
}

#[cfg(feature = "text")]
#[test]
fn code_highlighting_renders_multiple_colors() -> Result<()> {
    let _guard = gpu_lock();
    let mut scene = Scene::new(Config::new(640, 360));
    scene.add(code("let answer = 42;", "rust"));
    let frame = scene.render_frame()?;
    let mut colors = std::collections::HashSet::new();
    for pixel in frame.rgba.as_chunks::<4>().0 {
        if u16::from(pixel[0]) + u16::from(pixel[1]) + u16::from(pixel[2]) > 120 {
            colors.insert((pixel[0] / 32, pixel[1] / 32, pixel[2] / 32));
        }
    }
    assert!(
        colors.len() >= 3,
        "expected multiple syntax colors, got {colors:?}"
    );
    Ok(())
}

fn blue_stats(frame: &Frame) -> (usize, f64) {
    let mut count = 0usize;
    let mut sum_x = 0.0;
    for (index, pixel) in frame.rgba.as_chunks::<4>().0.iter().enumerate() {
        if pixel[2] > 150 && pixel[0] < 150 {
            count += 1;
            sum_x += (index % frame.width as usize) as f64;
        }
    }
    (count, sum_x / count.max(1) as f64)
}

#[test]
fn camera_pan_and_zoom_affect_rendered_frame() -> Result<()> {
    let _guard = gpu_lock();
    let mut base = Scene::new(Config::new(320, 180));
    base.add(circle(0.7).fill(BLUE));
    let base_frame = base.render_frame()?;
    let (base_count, base_x) = blue_stats(&base_frame);

    let mut pan = Scene::new(Config::new(320, 180));
    pan.add(circle(0.7).fill(BLUE));
    pan.play(camera_to(Vec2::new(2.0, 0.0), 8.0).secs(1.0));
    let pan_frame = pan.render_frame_at(1.5)?;
    let (_, pan_x) = blue_stats(&pan_frame);
    assert!(
        pan_x < base_x - 10.0,
        "pan should move circle left: {base_x} vs {pan_x}"
    );

    let mut zoom = Scene::new(Config::new(320, 180));
    zoom.add(circle(0.7).fill(BLUE));
    zoom.play(zoom_to(4.0).secs(1.0));
    let zoom_frame = zoom.render_frame_at(1.5)?;
    let (zoom_count, _) = blue_stats(&zoom_frame);
    assert!(
        zoom_count > base_count * 2,
        "zoom should enlarge circle: {base_count} vs {zoom_count}"
    );
    Ok(())
}

#[cfg(feature = "three")]
#[test]
fn three_d_overlay_is_drawn_on_top_of_shaded_surface() -> Result<()> {
    let _guard = gpu_lock();
    let mut scene = ThreeDScene::new(Config::new(320, 180));
    scene.add_surface(Surface::new(
        |u, v| Vec3::new(u, v, 0.0),
        (-2.5, 2.5),
        (-2.5, 2.5),
        (12, 12),
    ));
    scene.add(square(1.2).fill(RED));
    let frame = scene.render_frame()?;
    let center = frame.pixel(160, 90).expect("center pixel");
    assert!(
        center[0] > center[1] + 100 && center[0] > center[2] + 100,
        "2D overlay should cover the 3D surface: {center:?}"
    );
    let mut blue_pixels = 0usize;
    for pixel in frame.rgba.as_chunks::<4>().0 {
        if u16::from(pixel[2]) > u16::from(pixel[0]) + 10 {
            blue_pixels += 1;
        }
    }
    assert!(
        blue_pixels > 500,
        "surface should be visible around overlay: {blue_pixels}"
    );
    Ok(())
}
