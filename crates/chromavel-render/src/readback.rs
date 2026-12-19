//! Reading a rendered frame back to the CPU: golden images, export (SPEC-RND-001 FR-8)
//! and comparing backends.
//!
//! Mapping completes asynchronously. On WebGL2 the fence that signals it can only
//! change between browser tasks, so a future that polls in a loop would never finish;
//! instead the host calls [`PendingReadback::poll`] once per task until it returns a
//! result.

use std::sync::{Arc, Mutex, PoisonError};

use crate::RenderError;

/// `bytes_per_row` of a texture-to-buffer copy must be a multiple of this.
const COPY_ROW_ALIGNMENT_BYTES: u32 = wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
/// RGBA8 and BGRA8.
const BYTES_PER_PIXEL: u32 = 4;

/// A frame read back from the GPU.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Image {
    /// Width in pixels.
    pub width: u32,
    /// Height in pixels.
    pub height: u32,
    /// RGBA8, premultiplied, gamma-encoded, rows top to bottom without padding.
    pub rgba: Vec<u8>,
}

type MapResult = Option<Result<(), wgpu::BufferAsyncError>>;

/// A readback in flight.
pub struct PendingReadback {
    device: wgpu::Device,
    buffer: wgpu::Buffer,
    mapped: Arc<Mutex<MapResult>>,
    width: u32,
    height: u32,
    padded_bytes_per_row: u32,
    bgra: bool,
}

impl PendingReadback {
    /// Records the copy of `texture` into a new buffer. Call [`Self::map`] after the
    /// encoder is submitted.
    pub(crate) fn start(
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        texture: &wgpu::Texture,
        bgra: bool,
    ) -> Self {
        let size = texture.size();
        let padded_bytes_per_row = padded_bytes_per_row(size.width);
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("readback"),
            size: u64::from(padded_bytes_per_row) * u64::from(size.height),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        encoder.copy_texture_to_buffer(
            texture.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(padded_bytes_per_row),
                    rows_per_image: None,
                },
            },
            size,
        );
        Self {
            device: device.clone(),
            buffer,
            mapped: Arc::new(Mutex::new(None)),
            width: size.width,
            height: size.height,
            padded_bytes_per_row,
            bgra,
        }
    }

    /// Requests the mapping; the copy must have been submitted.
    pub(crate) fn map(&self) {
        let mapped = Arc::clone(&self.mapped);
        self.buffer
            .slice(..)
            .map_async(wgpu::MapMode::Read, move |result| {
                *mapped.lock().unwrap_or_else(PoisonError::into_inner) = Some(result);
            });
    }

    /// The image once the mapping has completed, `None` while it is pending.
    ///
    /// # Errors
    ///
    /// [`RenderError::Gpu`] if mapping failed, for example because the device was lost.
    pub fn poll(&self) -> Option<Result<Image, RenderError>> {
        // Drives callbacks on wgpu-core backends (WebGL2, native); no effect on WebGPU,
        // whose callbacks run from the browser's event loop. A poll error also shows
        // up as a failed mapping, so it is not reported separately.
        let _ = self.device.poll(wgpu::PollType::Poll);
        let result = self
            .mapped
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take()?;
        Some(
            result
                .map_err(|error| RenderError::Gpu(format!("readback: {error}")))
                .and_then(|()| self.copy_out()),
        )
    }

    /// Blocks until the mapping has completed, so that the next [`Self::poll`] has
    /// the image. Native only, as [`Self::wait`].
    #[cfg(not(target_arch = "wasm32"))]
    pub fn block(&self) {
        let _ = self.device.poll(wgpu::PollType::wait_indefinitely());
    }

    /// Blocks until the mapping has completed and returns the image. Native only: in a
    /// browser, mapping completes between tasks, so use [`Self::poll`].
    ///
    /// # Errors
    ///
    /// [`RenderError::Gpu`] if waiting or mapping failed, for example because the device
    /// was lost.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn wait(self) -> Result<Image, RenderError> {
        self.device
            .poll(wgpu::PollType::wait_indefinitely())
            .map_err(|error| RenderError::Gpu(format!("readback: {error}")))?;
        match self
            .mapped
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take()
        {
            Some(Ok(())) => self.copy_out(),
            Some(Err(error)) => Err(RenderError::Gpu(format!("readback: {error}"))),
            None => Err(RenderError::Gpu(
                "readback: mapping did not complete".to_owned(),
            )),
        }
    }

    fn copy_out(&self) -> Result<Image, RenderError> {
        let data = self
            .buffer
            .slice(..)
            .get_mapped_range()
            .map_err(|error| RenderError::Gpu(format!("readback: {error}")))?;
        let rgba = unpad_rows(
            &data,
            self.width,
            self.height,
            self.padded_bytes_per_row,
            self.bgra,
        );
        drop(data);
        self.buffer.unmap();
        Ok(Image {
            width: self.width,
            height: self.height,
            rgba,
        })
    }
}

/// Row stride of the copy: the row size rounded up to the copy alignment.
fn padded_bytes_per_row(width: u32) -> u32 {
    (width * BYTES_PER_PIXEL).div_ceil(COPY_ROW_ALIGNMENT_BYTES) * COPY_ROW_ALIGNMENT_BYTES
}

/// Removes row padding and, for BGRA data, swaps red and blue.
fn unpad_rows(
    data: &[u8],
    width: u32,
    height: u32,
    padded_bytes_per_row: u32,
    bgra: bool,
) -> Vec<u8> {
    let row_bytes = (width * BYTES_PER_PIXEL) as usize;
    let mut rgba = Vec::with_capacity(row_bytes * height as usize);
    for row in data
        .chunks(padded_bytes_per_row as usize)
        .take(height as usize)
    {
        rgba.extend_from_slice(&row[..row_bytes]);
    }
    if bgra {
        for pixel in rgba.as_chunks_mut::<4>().0 {
            pixel.swap(0, 2);
        }
    }
    rgba
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rows_are_padded_to_the_copy_alignment() {
        assert_eq!(padded_bytes_per_row(1), 256);
        assert_eq!(padded_bytes_per_row(64), 256);
        assert_eq!(padded_bytes_per_row(65), 512);
    }

    #[test]
    fn unpadding_drops_the_padding_and_swaps_bgra() {
        let mut data = vec![0_u8; 512];
        data[..4].copy_from_slice(&[1, 2, 3, 4]);
        data[256..260].copy_from_slice(&[5, 6, 7, 8]);
        assert_eq!(
            unpad_rows(&data, 1, 2, 256, false),
            [1, 2, 3, 4, 5, 6, 7, 8]
        );
        assert_eq!(unpad_rows(&data, 1, 2, 256, true), [3, 2, 1, 4, 7, 6, 5, 8]);
    }
}
