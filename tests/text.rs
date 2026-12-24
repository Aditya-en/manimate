#![cfg(feature = "text")]

use std::fs::File;
use std::io::{BufReader, BufWriter};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};

use glam::{Affine2, Vec2};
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
        if a.iter()
            .zip(e)
            .any(|(a, e)| a.abs_diff(*e) > channel_tolerance)
        {
            differing_pixels += 1;
        }
    }
    let total_pixels = (actual.width * actual.height) as usize;
    if differing_pixels as f64 / total_pixels as f64 > 0.005 {
        return Err(Error::InvalidInput(format!(
            "{differing_pixels} of {total_pixels} pixels differ by more than {channel_tolerance}"
        )));
    }
    Ok(())
}

fn golden_path(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/golden")
        .join(name)
}

fn write_golden(path: &Path, frame: &Frame) -> Result<()> {
    let file = File::create(path)?;
    let mut encoder = png::Encoder::new(BufWriter::new(file), frame.width, frame.height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header()?;
    writer.write_image_data(&frame.rgba)?;
    Ok(())
}

fn assert_golden(name: &str, frame: &Frame) -> Result<()> {
    let path = golden_path(name);
    if std::env::var_os("MANIMATE_UPDATE_GOLDENS").is_some() {
        write_golden(&path, frame)?;
        return Ok(());
    }
    let expected = decode_png(&path)?;
    assert_frames_close(frame, &expected, 8)
}

#[test]
fn text_math_and_code_layout_to_centered_paths() -> Result<()> {
    let mut scene = Scene::new(Config::new(640, 360));
    let text_id = scene.add(text("hello world"));
    let math_id = scene.add(
        math("x = (-b plus.minus sqrt(b^2 - 4 a c)) / (2 a)").translate(glam::Vec2::new(0.0, 2.0)),
    );
    let code_id = scene.add(code("let x = 1;", "rust").translate(glam::Vec2::new(0.0, -2.5)));
    let state = scene.evaluate(0.0);

    for id in [
        AnyId::from(text_id),
        AnyId::from(math_id),
        AnyId::from(code_id),
    ] {
        let object = state.object(id).expect("object exists");
        assert!(object.geometry.iter().next().is_some());
        let bounds = state.bounds(id).expect("bounds exist");
        assert!(bounds.width() > 0.1);
        assert!(bounds.height() > 0.1);
        assert!(bounds.min.x.is_finite() && bounds.max.y.is_finite());
    }
    let math_bounds = state.bounds(math_id).expect("math bounds");
    assert!((math_bounds.center().x).abs() < 0.01);
    Ok(())
}

#[test]
fn write_reveals_math_progressively() -> Result<()> {
    let mut scene = Scene::new(Config::new(640, 360));
    let equation = scene.add(math("a^2 + b^2 = c^2"));
    scene.play(write(equation).secs(2.0));
    let start = scene.evaluate(0.0);
    let early = scene.evaluate(0.5);
    let late = scene.evaluate(1.5);
    let done = scene.evaluate(2.0);

    assert!(start.bounds(equation).is_none());
    let early_width = early.bounds(equation).expect("early bounds").width();
    let late_width = late.bounds(equation).expect("late bounds").width();
    let done_width = done.bounds(equation).expect("done bounds").width();
    assert!(early_width > 0.0);
    assert!(early_width < late_width);
    assert!(late_width < done_width);
    assert!(
        (done_width
            - scene
                .evaluate(10.0)
                .bounds(equation)
                .expect("final")
                .width())
        .abs()
            < 1e-5
    );
    Ok(())
}

#[test]
fn transform_matching_tex_morphs_equation_to_target() -> Result<()> {
    let mut scene = Scene::new(Config::new(640, 360));
    let equation = scene.add(math("e^(i pi) + 1 = 0"));
    scene.play(transform_matching_tex(equation, math("e^(i pi) = -1")).secs(2.0));
    let source_bounds = scene.evaluate(0.0).bounds(equation).expect("source");
    let mid = scene.evaluate(1.0);
    let mid_bounds = mid.bounds(equation).expect("mid");
    let final_state = scene.evaluate(2.0);
    let final_bounds = final_state.bounds(equation).expect("final");

    assert!(source_bounds.width() > final_bounds.width());
    assert!(mid_bounds.width() > 0.0);
    assert!(mid_bounds.min.x.is_finite());

    let mut target_scene = Scene::new(Config::new(640, 360));
    let target_id = target_scene.add(math("e^(i pi) = -1"));
    let target_state = target_scene.evaluate(0.0);
    let expected = target_state.object(target_id).expect("target");
    let actual = final_state.object(equation).expect("actual");
    assert_eq!(actual.geometry, expected.geometry);
    assert_eq!(actual.style, expected.style);
    Ok(())
}

#[test]
fn text_constructor_is_cached_deterministically() -> Result<()> {
    let mut first = Scene::new(Config::new(640, 360));
    let a = first.add(text("cache me"));
    let mut second = Scene::new(Config::new(640, 360));
    let b = second.add(text("cache me"));
    let first_state = first.evaluate(0.0);
    let second_state = second.evaluate(0.0);
    assert_eq!(
        first_state.object(a).expect("first").geometry,
        second_state.object(b).expect("second").geometry
    );
    Ok(())
}

#[test]
fn golden_text_glyphs_at_small_and_large_sizes() -> Result<()> {
    let _guard = gpu_lock();
    let mut scene = Scene::new(Config::new(1280, 720));
    let content = "e 0 8 ( ) @ &";
    scene.add(text(content).transform(
        Affine2::from_translation(Vec2::new(0.0, 1.8)) * Affine2::from_scale(Vec2::splat(0.4)),
    ));
    scene.add(text(content).transform(
        Affine2::from_translation(Vec2::new(0.0, -1.8)) * Affine2::from_scale(Vec2::splat(1.2)),
    ));
    let frame = scene.render_frame()?;
    assert_golden("text_glyphs_small_large.png", &frame)
}

#[test]
fn golden_text_glyphs_with_camera_zoom() -> Result<()> {
    let _guard = gpu_lock();
    let mut scene = MovingCameraScene::new(Config::new(960, 540));
    scene.add(text("e 0 8 ( ) @ &").transform(Affine2::from_scale(Vec2::splat(0.6))));
    scene.play(zoom_to(2.5).secs(1.0));
    let frame = scene.render_frame()?;
    assert_golden("text_zoom.png", &frame)
}

#[test]
fn golden_text_mid_write() -> Result<()> {
    let _guard = gpu_lock();
    let mut scene = Scene::new(Config::new(960, 540));
    let equation = scene.add(math("e^(i pi) + 1 = 0"));
    scene.play(write(equation).secs(1.0));
    let frame = scene.render_frame_at(0.45)?;
    assert_golden("text_mid_write.png", &frame)
}

#[test]
fn golden_text_mid_morph() -> Result<()> {
    let _guard = gpu_lock();
    let mut scene = Scene::new(Config::new(960, 540));
    let equation = scene.add(math("e^(i pi) + 1 = 0"));
    scene.play(transform_matching_tex(equation, math("e^(i pi) = -1")).secs(2.0));
    let frame = scene.render_frame_at(1.0)?;
    assert_golden("text_mid_morph.png", &frame)
}

#[test]
fn scale_resizes_text() {
    let mut scene = Scene::new(Config::new(100, 100));
    let unscaled = scene.add(text("scale me"));
    let scaled = scene.add(text("scale me").scale(0.5));
    let state = scene.evaluate(0.0);
    let a = state.bounds(unscaled).expect("unscaled bounds");
    let b = state.bounds(scaled).expect("scaled bounds");
    assert!((b.width() * 2.0 - a.width()).abs() < 1e-3);
    assert!((b.height() * 2.0 - a.height()).abs() < 1e-3);
}

#[test]
fn tick_labels_are_placed_inside_placed_axes() {
    let axes = Axes::new((-2.0, 2.0), (-2.0, 2.0)).place(Vec2::new(1.0, -1.0), Vec2::new(4.0, 4.0));
    let labels = axes.tick_labels();
    assert!(!labels.is_empty());
    let mut scene = Scene::new(Config::new(200, 200));
    for label in labels {
        let id = scene.add(label);
        let bounds = scene.evaluate(0.0).bounds(id).expect("label bounds");
        assert!(bounds.min.x.is_finite() && bounds.max.y.is_finite());
        assert!(bounds.min.x >= -1.8 && bounds.max.x <= 3.8);
        assert!(bounds.min.y >= -3.8 && bounds.max.y <= 1.8);
    }
}
