use std::io::Write;
use std::path::Path;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::thread::JoinHandle;

use crate::{Error, Result};

/// A streaming H.264 MP4 encoder backed by an `ffmpeg` subprocess.
pub(crate) struct Mp4Writer {
    child: Child,
    stdin: Option<ChildStdin>,
    stderr_reader: Option<JoinHandle<std::io::Result<Vec<u8>>>>,
    finished: bool,
}

impl Mp4Writer {
    /// Starts an `ffmpeg` process writing raw RGBA frames to an MP4 file.
    pub(crate) fn new(path: &Path, width: u32, height: u32, fps: u32) -> Result<Self> {
        if width == 0 || height == 0 {
            return Err(Error::InvalidInput(
                "video dimensions must be greater than zero".into(),
            ));
        }
        if fps == 0 {
            return Err(Error::InvalidInput("fps must be greater than zero".into()));
        }

        let mut command = Command::new("ffmpeg");
        command
            .args([
                "-y",
                "-loglevel",
                "error",
                "-f",
                "rawvideo",
                "-pixel_format",
                "rgba",
                "-video_size",
                &format!("{width}x{height}"),
                "-framerate",
                &fps.to_string(),
                "-i",
                "-",
                "-an",
                "-c:v",
                "libx264",
                "-preset",
                "ultrafast",
                "-threads",
                "4",
                "-sws_flags",
                "fast_bilinear",
                "-pix_fmt",
                "yuv420p",
                "-movflags",
                "+faststart",
            ])
            .arg(path)
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::piped());
        let mut child = command.spawn().map_err(|error| {
            if error.kind() == std::io::ErrorKind::NotFound {
                Error::FfmpegNotFound
            } else {
                Error::Io(error)
            }
        })?;

        let stdin = child
            .stdin
            .take()
            .ok_or_else(|| Error::FfmpegFailed("failed to open ffmpeg stdin".into()))?;
        let stderr_reader = child.stderr.take().map(|mut stderr| {
            std::thread::spawn(move || {
                let mut buffer = Vec::new();
                std::io::Read::read_to_end(&mut stderr, &mut buffer)?;
                Ok(buffer)
            })
        });

        Ok(Self {
            child,
            stdin: Some(stdin),
            stderr_reader,
            finished: false,
        })
    }

    /// Writes one RGBA frame to the encoder.
    pub(crate) fn write_frame(&mut self, rgba: &[u8]) -> Result<()> {
        let stdin = self
            .stdin
            .as_mut()
            .ok_or_else(|| Error::FfmpegFailed("ffmpeg stdin is closed".into()))?;
        stdin.write_all(rgba)?;
        Ok(())
    }

    /// Closes the frame stream and waits for `ffmpeg` to finish encoding.
    pub(crate) fn finish(mut self) -> Result<()> {
        self.finish_inner()
    }

    fn finish_inner(&mut self) -> Result<()> {
        drop(self.stdin.take());
        let status = self.child.wait()?;
        self.finished = true;
        let stderr = match self.stderr_reader.take() {
            Some(handle) => handle
                .join()
                .map_err(|_| Error::FfmpegFailed("failed to read ffmpeg stderr".into()))??,
            None => Vec::new(),
        };
        if status.success() {
            Ok(())
        } else {
            let message = String::from_utf8_lossy(&stderr).trim().to_string();
            if message.is_empty() {
                Err(Error::FfmpegFailed(format!("exited with status {status}")))
            } else {
                Err(Error::FfmpegFailed(message))
            }
        }
    }
}

impl Drop for Mp4Writer {
    fn drop(&mut self) {
        if !self.finished {
            drop(self.stdin.take());
            let _ = self.child.kill();
            let _ = self.child.wait();
            if let Some(handle) = self.stderr_reader.take() {
                let _ = handle.join();
            }
        }
    }
}
