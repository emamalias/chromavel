//! Test hook (feature `test-hooks`): the frame of the attached renderer, read
//! back, for the compositor's golden scenes in browsers (SPEC-RND-001 T-13). The
//! browser test builds each scene through the live session of the editor, then
//! asks for a capture until the session has settled.

use chromavel_core::{NodeKind, ParentRef, Point};
use chromavel_render::{
    ExportArea, FrameOutcome, PendingReadback, RenderError, RenderMode, RenderRequest,
};

use super::Session;

/// What [`Session::debug_capture`] reads back.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Capture {
    /// The canvas at this size and exact view: `screen = (page − origin) × zoom`.
    Screen {
        /// Canvas size in CSS pixels.
        size: [f64; 2],
        /// Device pixels per CSS pixel.
        device_pixel_ratio: f64,
        /// The page point at the canvas's top left.
        origin: [f64; 2],
        /// CSS pixels per page unit.
        zoom: f64,
    },
    /// The first artboard of the first page at `scale`, on a transparent
    /// background.
    Export {
        /// Device pixels per page unit; positive.
        scale: f64,
    },
}

/// The largest canvas side a capture takes, in device pixels.
const MAX_SIDE: f64 = 16_384.0;

/// `css` CSS pixels in device pixels, rounded; `None` outside `0..=MAX_SIDE`.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "checked to lie in 0..=MAX_SIDE, which fits u32"
)]
fn device_pixels(css: f64, ratio: f64) -> Option<u32> {
    let device = (css * ratio).round();
    (0.0..=MAX_SIDE).contains(&device).then_some(device as u32)
}

impl Session {
    /// Draws a frame on the attached renderer and, once nothing is pending (no
    /// font load or decode in flight, no content still refining), renders
    /// `capture` with it and starts reading it back. `Ok(None)`: not settled
    /// yet; call again after the host has answered its requests.
    ///
    /// A screen capture first sets the canvas size and the view, so the canvas
    /// shows the frame that is read back.
    ///
    /// # Errors
    ///
    /// [`RenderError::InvalidRequest`] without a renderer, a document or, for
    /// an export, an artboard, and for a malformed size or view; the
    /// renderer's errors otherwise.
    pub fn debug_capture(
        &mut self,
        capture: Capture,
    ) -> Result<Option<PendingReadback>, RenderError> {
        let invalid = |what: &str| RenderError::InvalidRequest(what.to_owned());
        // The screen shows the compare preview; an export never does (TR-15).
        let screen = matches!(capture, Capture::Screen { .. });
        if let Capture::Screen {
            size,
            device_pixel_ratio,
            origin,
            zoom,
        } = capture
        {
            let (Some(width), Some(height)) = (
                device_pixels(size[0], device_pixel_ratio),
                device_pixels(size[1], device_pixel_ratio),
            ) else {
                return Err(invalid("canvas size"));
            };
            if !(zoom.is_finite() && zoom > 0.0 && origin.iter().all(|v| v.is_finite())) {
                return Err(invalid("view"));
            }
            self.set_canvas_size(size, device_pixel_ratio, [width, height])
                .map_err(|_| invalid("canvas size"))?;
            let view = &mut self.navigation.view;
            view.origin = Point::new(origin[0], origin[1]);
            view.zoom = zoom;
            // The overlay is in canvas pixels: rebuilt for the view it is drawn
            // at (SPEC-EDT-011 T-15).
            self.refresh_overlay();
            self.request_frame_if_attached();
        }
        let outcome = self
            .render_frame()
            .ok_or_else(|| invalid("no renderer or document"))??;
        if outcome == FrameOutcome::Refining || !self.imports.pending.is_empty() {
            return Ok(None);
        }
        let document = self
            .document
            .as_ref()
            .ok_or_else(|| invalid("no document"))?;
        let page = *document.pages().first().ok_or_else(|| invalid("no page"))?;
        let mode = match capture {
            Capture::Screen { .. } => RenderMode::Screen {
                viewport: self.navigation.view.render_view(),
            },
            Capture::Export { scale } => {
                let artboard = document
                    .children(ParentRef::Page(page))
                    .iter()
                    .copied()
                    .find(|&id| {
                        document
                            .node(id)
                            .is_some_and(|node| matches!(node.kind(), NodeKind::Artboard(_)))
                    })
                    .ok_or_else(|| invalid("no artboard"))?;
                RenderMode::Export {
                    area: ExportArea::Artboard(artboard),
                    scale,
                    background: None,
                    omit_artboard_background: false,
                    tile: None,
                }
            }
        };
        let renderer = self
            .renderer
            .renderer
            .as_mut()
            .ok_or_else(|| invalid("no renderer"))?;
        renderer
            .render_to_image(&RenderRequest {
                document,
                page,
                mode,
                text: &self.typesetter,
                adjustments: &self.adjustments,
                unadjusted: if screen {
                    &self.compare
                } else {
                    chromavel_render::NO_NODES
                },
            })
            .map(Some)
    }
}
