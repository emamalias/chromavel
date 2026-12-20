//! The session's renderer (SPEC-RND-001 section 7): the session feeds each
//! change of the document to an attached renderer and asks the host for a
//! frame; the host calls [`Session::render_frame`] on its frame callback.
//!
//! The session's viewport (SPEC-EDT-001, [`super::viewport`]) decides what
//! is drawn of the document's first page; a canvas size set with
//! `SetCanvasSize` resizes the renderer before the next frame.

use std::fmt;

use chromavel_core::{ChangeSet, Color};
use chromavel_render::{
    AssetImage, FrameOutcome, RenderError, RenderMode, RenderRequest, Renderer,
};

use crate::protocol::{CommandOutcome, DrawnFrame, EngineError, EngineEvent, Severity, codes};

use super::Session;

/// The attached renderer.
#[derive(Default)]
pub(super) struct Attached {
    pub(super) renderer: Option<Renderer>,
    /// The theme's pasteboard from `SetPasteboard`, for renderers attached
    /// later; `None`: the renderer's own.
    pasteboard: Option<Color>,
    /// The oldest `input` time not drawn yet, on the host clock.
    input_since: Option<f64>,
}

impl Attached {
    /// An input at `time` waits for the next drawn frame.
    pub(super) fn input_at(&mut self, time: f64) {
        self.input_since = Some(self.input_since.map_or(time, |since| since.min(time)));
    }
}

impl fmt::Debug for Attached {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Attached")
            .field("renderer", &self.renderer.as_ref().map(Renderer::info))
            .field("pasteboard", &self.pasteboard)
            .field("input_since", &self.input_since)
            .finish()
    }
}

impl Session {
    /// Attaches `renderer`, replacing any attached before, at the canvas size
    /// and with the pasteboard set before, and asks for a frame.
    pub fn attach_renderer(&mut self, mut renderer: Renderer) {
        renderer.invalidate();
        renderer.set_overlay(self.overlay().clone());
        if let Some(color) = self.renderer.pasteboard {
            renderer.set_pasteboard(color);
        }
        // A renderer attached after `SetCanvasSize` draws at the canvas's size.
        let view = self.navigation.view();
        if view.pixel_size.0 > 0 && view.pixel_size.1 > 0 {
            renderer.resize(
                view.pixel_size.0,
                view.pixel_size.1,
                view.device_pixel_ratio,
            );
        }
        self.renderer.renderer = Some(renderer);
        self.reset_decodes();
        self.publish(false);
        self.ids.0.request_frame();
    }

    /// Takes the attached renderer away, for a host that recovers it from a
    /// device loss without borrowing the session (the browser's worker) and
    /// attaches it again. `None` without a renderer.
    pub fn detach_renderer(&mut self) -> Option<Renderer> {
        self.renderer.renderer.take()
    }

    /// `SetPasteboard`: the theme's pasteboard, now and for renderers
    /// attached later.
    pub(super) fn set_pasteboard(&mut self, color: Color) -> CommandOutcome {
        self.renderer.pasteboard = Some(color);
        if let Some(renderer) = &mut self.renderer.renderer {
            renderer.set_pasteboard(color);
            if renderer.needs_frame() {
                self.ids.0.request_frame();
            }
        }
        CommandOutcome::default()
    }

    /// The tool's overlay changed: the attached renderer draws it on the next
    /// frame, without new content (SPEC-EDT-003 TR-4). A frame already asked
    /// for, by the same command's content changes, is not asked for again.
    pub(super) fn overlay_changed(&mut self) {
        let overlay = self.overlay().clone();
        if let Some(renderer) = &mut self.renderer.renderer {
            let pending = renderer.needs_frame();
            renderer.set_overlay(overlay);
            if !pending && renderer.needs_frame() {
                self.ids.0.request_frame();
            }
        }
    }

    /// Asks the host for a frame if a renderer is attached.
    pub(super) fn request_frame_if_attached(&mut self) {
        if self.renderer.renderer.is_some() {
            self.ids.0.request_frame();
        }
    }

    /// Draws the document's first page with the attached renderer, on the
    /// host's frame callback. Asks for another frame while content is
    /// pending, and for a decode job of each image asset without a texture
    /// (SPEC-AST-001 section 5). `None` without a renderer or a document, and
    /// while the canvas has no area (SPEC-EDT-001 section 9): the next
    /// `SetCanvasSize` with one asks for a frame.
    ///
    /// After [`RenderError::DeviceLost`], call [`Self::recover_renderer`].
    pub fn render_frame(&mut self) -> Option<Result<FrameOutcome, RenderError>> {
        let renderer = self.renderer.renderer.as_mut()?;
        let view = *self.navigation.view();
        if view.pixel_size.0 == 0 || view.pixel_size.1 == 0 {
            if self.navigation.resized() {
                return None;
            }
        } else if self.navigation.take_resized() {
            renderer.resize(
                view.pixel_size.0,
                view.pixel_size.1,
                view.device_pixel_ratio,
            );
        }
        let document = self.document.as_ref()?;
        let page = *document.pages().first()?;
        let result = renderer.render(&RenderRequest {
            document,
            page,
            mode: RenderMode::Screen {
                viewport: view.render_view(),
            },
            text: &self.typesetter,
            adjustments: &self.adjustments,
            unadjusted: &self.compare,
        });
        let wanted = renderer.take_wanted_assets();
        // SPEC-IMG-001 FR-18: a chain that failed is drawn unadjusted; told once.
        if renderer.take_adjustment_failures() > 0 && !self.shader_failed_sent {
            self.shader_failed_sent = true;
            self.events.push(EngineEvent::Notice {
                notice: EngineError::new(codes::ADJUST_SHADER_FAILED, Severity::Error),
            });
        }
        if matches!(result, Ok(FrameOutcome::Refining)) {
            self.ids.0.request_frame();
        }
        if let Ok(outcome) = &result {
            let stats = renderer.stats();
            let since = self.renderer.input_since.take();
            let drawn = match outcome {
                FrameOutcome::Complete => Some(DrawnFrame::Complete),
                FrameOutcome::Refining => Some(DrawnFrame::Refining),
                FrameOutcome::Skipped => None,
            };
            if let Some(outcome) = drawn
                && self.config.debug
            {
                let latency_ms = since
                    .zip(self.ids.0.now_ms())
                    .map(|(since, now)| (now - since).max(0.0));
                self.events.push(EngineEvent::FrameStats {
                    frame: stats.frame,
                    outcome,
                    latency_ms,
                    draw_calls: stats.draw_calls,
                });
            }
        }
        self.request_decodes(wanted);
        Some(result)
    }

    /// Rebuilds the attached renderer's GPU state after a device loss
    /// (FR-11) and asks for a frame. `None` without a renderer.
    pub async fn recover_renderer(&mut self) -> Option<Result<(), RenderError>> {
        let result = self.renderer.renderer.as_mut()?.recover().await;
        if result.is_ok() {
            self.ids.0.request_frame();
        }
        Some(result)
    }

    /// Pixels of an asset decoded by a job: uploaded to the attached renderer
    /// and released (TR-4); a frame is requested to show them.
    pub(super) fn image_decoded(
        &mut self,
        hash: chromavel_core::AssetHash,
        image: crate::protocol::DecodedPixels,
    ) {
        if self.imports.missing.remove(&hash) {
            self.publish(false);
        }
        let Some(renderer) = &mut self.renderer.renderer else {
            return;
        };
        let uploaded = renderer.upload_image(
            hash,
            &AssetImage {
                width: image.width,
                height: image.height,
                levels: image.levels,
                pixels: &image.pixels,
            },
        );
        drop(image);
        match uploaded {
            Ok(()) => self.ids.0.request_frame(),
            Err(error) => self.events.push(EngineEvent::Notice {
                notice: EngineError::new(codes::ASSET_DECODE_FAILED, Severity::Warning)
                    .with_debug(error.to_string()),
            }),
        }
    }

    /// Fonts were registered: text content keys changed, so the attached
    /// renderer draws a new frame.
    pub(super) fn fonts_changed(&mut self) {
        if let Some(renderer) = &mut self.renderer.renderer {
            renderer.redraw();
            self.ids.0.request_frame();
        }
    }

    /// The attached renderer, for tests that read its pixels back.
    #[cfg(test)]
    pub(super) fn renderer_mut(&mut self) -> Option<&mut Renderer> {
        self.renderer.renderer.as_mut()
    }

    /// What the attached renderer runs on.
    pub(super) fn renderer_info(&self) -> Option<&chromavel_render::GpuInfo> {
        self.renderer.renderer.as_ref().map(Renderer::info)
    }

    /// Follows a change of the document: the renderer drops what it
    /// invalidates, and a frame is requested when one is needed.
    pub(super) fn render_changes(&mut self, changes: &ChangeSet) {
        // A deleted node leaves the compare preview (SPEC-IMG-001 FR-22).
        if let Some(document) = &self.document {
            self.compare.retain(|&id| document.node(id).is_some());
        }
        if let Some(renderer) = &mut self.renderer.renderer
            && !changes.is_empty()
        {
            renderer.apply_changes(changes);
            if renderer.needs_frame() {
                self.ids.0.request_frame();
            }
        }
    }

    /// Follows another document; an export of the old one ends (SPEC-EXP-001
    /// FR-24).
    pub(super) fn render_document(&mut self) {
        self.compare.clear();
        self.cancel_export();
        self.reset_decodes();
        if let Some(renderer) = &mut self.renderer.renderer {
            renderer.invalidate();
            self.ids.0.request_frame();
        }
    }
}
