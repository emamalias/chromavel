//! The session's renderer (SPEC-RND-001 section 7): the session feeds each
//! change of the document to an attached renderer and asks the host for a
//! frame; the host calls [`Session::render_frame`] on its frame callback.
//!
//! Until the viewport commands of SPEC-EDT-001 (M3.1), the host sets the
//! viewport with [`Session::set_viewport`], and the document's first page is
//! drawn.

use std::fmt;

use chromavel_core::{ChangeSet, Point};
use chromavel_render::{FrameOutcome, RenderError, RenderMode, RenderRequest, Renderer, Viewport};

use super::Session;

/// The attached renderer and the view it draws.
pub(super) struct Attached {
    renderer: Option<Renderer>,
    viewport: Viewport,
}

impl Default for Attached {
    fn default() -> Self {
        Self {
            renderer: None,
            viewport: Viewport::new(Point::ORIGIN, 1.0),
        }
    }
}

impl fmt::Debug for Attached {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Attached")
            .field("renderer", &self.renderer.as_ref().map(Renderer::info))
            .field("viewport", &self.viewport)
            .finish()
    }
}

impl Session {
    /// Attaches `renderer`, replacing any attached before, and asks for a
    /// frame.
    pub fn attach_renderer(&mut self, mut renderer: Renderer) {
        renderer.invalidate();
        self.renderer.renderer = Some(renderer);
        self.ids.0.request_frame();
    }

    /// Sets the view of the page: `origin` at the target's top-left, `zoom`
    /// CSS pixels per page unit. Asks for a frame if a renderer is attached.
    pub fn set_viewport(&mut self, viewport: Viewport) {
        self.renderer.viewport = viewport;
        if self.renderer.renderer.is_some() {
            self.ids.0.request_frame();
        }
    }

    /// Draws the document's first page with the attached renderer, on the
    /// host's frame callback. Asks for another frame while content is
    /// pending. `None` without a renderer or a document.
    ///
    /// After [`RenderError::DeviceLost`], call [`Self::recover_renderer`].
    pub fn render_frame(&mut self) -> Option<Result<FrameOutcome, RenderError>> {
        let renderer = self.renderer.renderer.as_mut()?;
        let document = self.document.as_ref()?;
        let page = *document.pages().first()?;
        let result = renderer.render(&RenderRequest {
            document,
            page,
            mode: RenderMode::Screen {
                viewport: self.renderer.viewport,
            },
        });
        if matches!(result, Ok(FrameOutcome::Refining)) {
            self.ids.0.request_frame();
        }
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

    /// Pixels of an asset decoded by a job. Until the image producer
    /// (SPEC-AST-001 step 7, T-0153) they are released at once (TR-4).
    #[expect(clippy::unused_self, reason = "the renderer takes them with T-0153")]
    pub(super) fn image_decoded(
        &mut self,
        _hash: chromavel_core::AssetHash,
        _image: crate::protocol::DecodedPixels,
    ) {
    }

    /// What the attached renderer runs on.
    pub(super) fn renderer_info(&self) -> Option<&chromavel_render::GpuInfo> {
        self.renderer.renderer.as_ref().map(Renderer::info)
    }

    /// Follows a change of the document: the renderer drops what it
    /// invalidates, and a frame is requested when one is needed.
    pub(super) fn render_changes(&mut self, changes: &ChangeSet) {
        if let Some(renderer) = &mut self.renderer.renderer
            && !changes.is_empty()
        {
            renderer.apply_changes(changes);
            if renderer.needs_frame() {
                self.ids.0.request_frame();
            }
        }
    }

    /// Follows another document.
    pub(super) fn render_document(&mut self) {
        if let Some(renderer) = &mut self.renderer.renderer {
            renderer.invalidate();
            self.ids.0.request_frame();
        }
    }
}
