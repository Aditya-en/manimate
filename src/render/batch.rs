use std::sync::mpsc;
use std::time::{Duration, Instant};

use rayon::prelude::*;

use crate::render::frame::prepare_frame;
use crate::render::pipeline::Renderer;
use crate::{Config, Error, Frame, RenderStats, Result, Scene};

const CHANNEL_BOUND: usize = 4;

/// Evaluates/tessellates frames on rayon and feeds the GPU and encoder in order.
pub(crate) fn render_parallel<F>(
    renderer: &Renderer,
    scene: &Scene,
    config: &Config,
    frame_count: usize,
    sink: F,
) -> Result<RenderStats>
where
    F: FnMut(&Frame) -> Result<()> + Send,
{
    let (sender, receiver) =
        mpsc::sync_channel::<(usize, crate::render::frame::PreparedFrame)>(CHANNEL_BOUND);
    let (encoder_sender, encoder_receiver) = mpsc::sync_channel::<Frame>(CHANNEL_BOUND);
    let fps = config.fps.max(1) as f32;
    let wall_start = Instant::now();

    std::thread::scope(|scope| -> Result<RenderStats> {
        let producer = scope.spawn(move || -> Result<()> {
            let batch_size = rayon::current_num_threads().max(1) * 2;
            let mut start = 0;
            while start < frame_count {
                let end = (start + batch_size).min(frame_count);
                let prepared: Vec<Result<_>> = (start..end)
                    .into_par_iter()
                    .map(|index| {
                        let frame = prepare_frame(scene, config, index as f32 / fps)?;
                        Ok((index, frame))
                    })
                    .collect();
                for item in prepared {
                    let (index, frame) = item?;
                    if sender.send((index, frame)).is_err() {
                        return Ok(());
                    }
                }
                start = end;
            }
            Ok(())
        });

        let encoder = scope.spawn(move || -> Result<Duration> {
            let mut sink = sink;
            let mut encode_time = Duration::ZERO;
            while let Ok(frame) = encoder_receiver.recv() {
                let encode_start = Instant::now();
                sink(&frame)?;
                encode_time += encode_start.elapsed();
            }
            Ok(encode_time)
        });

        let mut stats = RenderStats {
            frames: frame_count,
            ..RenderStats::default()
        };
        let mut expected = 0usize;
        let mut consumer_result: Result<()> = Ok(());
        while let Ok((index, prepared)) = receiver.recv() {
            if index != expected {
                consumer_result = Err(Error::InvalidInput(
                    "prepared frames arrived out of order".into(),
                ));
                break;
            }
            expected += 1;
            stats.add_evaluate(prepared.evaluate_time);
            stats.add_tessellate(prepared.tessellate_time);
            match renderer.submit_prepared(&prepared) {
                Ok((frame, gpu_time)) => {
                    stats.add_gpu(gpu_time);
                    if encoder_sender.send(frame).is_err() {
                        break;
                    }
                }
                Err(error) => {
                    consumer_result = Err(error);
                    break;
                }
            }
        }
        drop(encoder_sender);
        drop(receiver);
        let producer_result = producer
            .join()
            .map_err(|_| Error::InvalidInput("frame preparation thread panicked".into()))?;
        let encoder_result = encoder
            .join()
            .map_err(|_| Error::InvalidInput("frame encoder thread panicked".into()))?;
        consumer_result?;
        producer_result?;
        stats.add_encode(encoder_result?);
        stats.wall_ms = wall_start.elapsed().as_secs_f64() * 1000.0;
        Ok(stats)
    })
}
