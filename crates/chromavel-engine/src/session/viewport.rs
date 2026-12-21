//! The viewport (SPEC-EDT-001): which part of the page the canvas shows, the
//! viewport commands and the interpretation of normalized input. The viewport
//! is editor state: not in the document, not undoable (FR-12).
//!
//! Screen coordinates are CSS pixels from the canvas's top-left corner;
//! `screen = (page − origin) × zoom` (FR-1).

use chromavel_core::{NodeKind, ParentRef, Point, Rect, Size, Vec2};

use super::Session;
use super::errors::node_error;
use super::pages::{PageView, current_artboard, first_artboard};
use crate::protocol::{
    CommandOutcome, EngineError, FitTarget, InputEvent, Severity, ViewRect, ViewportState,
    WheelUnit, ZoomDirection, codes,
};

/// Smallest zoom, 2% (FR-2).
pub const MIN_ZOOM: f64 = 0.02;
/// Largest zoom, 25,600% (FR-2).
pub const MAX_ZOOM: f64 = 256.0;
/// The zoom stops of `ZoomStep` (FR-6).
pub const ZOOM_STOPS: [f64; 19] = [
    0.02,
    0.05,
    0.1,
    0.25,
    1.0 / 3.0,
    0.5,
    2.0 / 3.0,
    0.75,
    1.0,
    1.5,
    2.0,
    3.0,
    4.0,
    8.0,
    16.0,
    32.0,
    64.0,
    128.0,
    256.0,
];
/// Padding around a fit target, CSS px (FR-7).
pub const FIT_PADDING: f64 = 48.0;
/// Content that must stay visible along each axis while panning, CSS px (FR-8).
pub const PAN_KEEP: f64 = 64.0;
/// CSS px of panning per wheel line.
pub const LINE_PX: f64 = 40.0;
/// Zoom factor per wheel line: a notch of 3 lines is about 12.5%.
pub const LINE_ZOOM: f64 = 1.04;
/// Zoom rate per pixel of wheel delta: `exp(−delta × PIXEL_ZOOM)`.
pub const PIXEL_ZOOM: f64 = 0.01;

/// Relative tolerance for comparing a zoom with a stop.
const STOP_EPSILON: f64 = 1e-9;

/// The view of a page on the canvas.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Viewport {
    /// Page point at the canvas's top-left corner.
    pub origin: Point,
    /// CSS pixels per page unit, within [`MIN_ZOOM`] – [`MAX_ZOOM`].
    pub zoom: f64,
    /// CSS pixels.
    pub canvas_size: Size,
    /// Device pixels per CSS pixel.
    pub device_pixel_ratio: f64,
    /// The backing size in device pixels (TR-4).
    pub pixel_size: (u32, u32),
}

impl Default for Viewport {
    fn default() -> Self {
        Self {
            origin: Point::ORIGIN,
            zoom: 1.0,
            canvas_size: Size::ZERO,
            device_pixel_ratio: 1.0,
            pixel_size: (0, 0),
        }
    }
}

impl Viewport {
    /// A page point on screen.
    #[must_use]
    pub fn page_to_screen(&self, p: Point) -> Point {
        ((p - self.origin) * self.zoom).to_point()
    }

    /// The page point at a screen point.
    #[must_use]
    pub fn screen_to_page(&self, p: Point) -> Point {
        self.origin + p.to_vec2() / self.zoom
    }

    /// The page rectangle the canvas shows.
    #[must_use]
    pub fn visible_page_rect(&self) -> Rect {
        Rect::from_origin_size(
            self.origin,
            Size::new(
                self.canvas_size.width / self.zoom,
                self.canvas_size.height / self.zoom,
            ),
        )
    }

    /// The canvas center on screen.
    #[must_use]
    pub fn center(&self) -> Point {
        Point::new(self.canvas_size.width / 2.0, self.canvas_size.height / 2.0)
    }

    /// Sets the zoom to `new_zoom`, clamped (FR-2), keeping the page point
    /// under `anchor_screen` in place (FR-3). A zoom that the clamp leaves
    /// unchanged changes nothing.
    pub fn zoom_about(&mut self, anchor_screen: Point, new_zoom: f64) {
        let zoom = clamp_zoom(new_zoom);
        #[allow(clippy::float_cmp, reason = "only an unchanged zoom keeps the origin")]
        if zoom == self.zoom {
            return;
        }
        let page = self.screen_to_page(anchor_screen);
        self.zoom = zoom;
        self.origin = page - anchor_screen.to_vec2() / zoom;
    }

    /// Moves the page by `delta_screen`, keeping at least [`PAN_KEEP`] CSS px
    /// of `content` (or all of it, when smaller on screen) inside the canvas
    /// along each axis (FR-8). A view that already shows less may move only
    /// toward the content.
    pub fn pan_by(&mut self, delta_screen: Vec2, content: Option<Rect>) {
        let wanted = self.origin - delta_screen / self.zoom;
        let Some(content) = content else {
            self.origin = wanted;
            return;
        };
        let x = limit_axis(
            self.origin.x,
            wanted.x,
            content.x0,
            content.x1,
            self.canvas_size.width,
            self.zoom,
        );
        let y = limit_axis(
            self.origin.y,
            wanted.y,
            content.y0,
            content.y1,
            self.canvas_size.height,
            self.zoom,
        );
        self.origin = Point::new(x, y);
    }

    /// Frames `target` with `padding` CSS px on each side and centers it
    /// (FR-7); the zoom is at most `max_zoom` and within the range. A target
    /// with zero area keeps the current zoom along that axis: a point is only
    /// centered. Nothing happens on a canvas without size.
    pub fn fit(&mut self, target: Rect, padding: f64, max_zoom: Option<f64>) {
        if self.canvas_size.width <= 0.0 || self.canvas_size.height <= 0.0 {
            return;
        }
        let available = |extent: f64| (extent - 2.0 * padding).max(1.0);
        let by_width =
            (target.width() > 0.0).then(|| available(self.canvas_size.width) / target.width());
        let by_height =
            (target.height() > 0.0).then(|| available(self.canvas_size.height) / target.height());
        let mut zoom = match (by_width, by_height) {
            (Some(w), Some(h)) => w.min(h),
            (Some(z), None) | (None, Some(z)) => z,
            (None, None) => self.zoom,
        };
        if let Some(max) = max_zoom {
            zoom = zoom.min(max);
        }
        self.zoom = clamp_zoom(zoom);
        self.origin = target.center() - self.center().to_vec2() / self.zoom;
    }

    /// Takes a new canvas size and ratio, keeping the page point at the canvas
    /// center fixed (FR-10). The first size keeps the origin.
    pub fn resize(&mut self, canvas_size: Size, device_pixel_ratio: f64, pixel_size: (u32, u32)) {
        let had_size = self.canvas_size.width > 0.0 && self.canvas_size.height > 0.0;
        let center = self.screen_to_page(self.center());
        self.canvas_size = canvas_size;
        self.device_pixel_ratio = device_pixel_ratio;
        self.pixel_size = pixel_size;
        if had_size {
            self.origin = center - self.center().to_vec2() / self.zoom;
        }
    }

    /// The view model.
    #[must_use]
    pub fn state(&self) -> ViewportState {
        let visible = self.visible_page_rect();
        ViewportState {
            zoom: self.zoom,
            origin: [self.origin.x, self.origin.y],
            visible: ViewRect {
                x: visible.x0,
                y: visible.y0,
                width: visible.width(),
                height: visible.height(),
            },
            canvas_size: [self.canvas_size.width, self.canvas_size.height],
        }
    }

    /// The renderer's view.
    #[must_use]
    pub fn render_view(&self) -> chromavel_render::Viewport {
        chromavel_render::Viewport::new(self.origin, self.zoom)
    }
}

/// `zoom` within [`MIN_ZOOM`] – [`MAX_ZOOM`].
#[must_use]
pub fn clamp_zoom(zoom: f64) -> f64 {
    zoom.clamp(MIN_ZOOM, MAX_ZOOM)
}

/// The next stop after `zoom` in `direction` (FR-6); from between two stops,
/// the next one in that direction.
#[must_use]
pub fn zoom_step(zoom: f64, direction: ZoomDirection) -> f64 {
    match direction {
        ZoomDirection::In => ZOOM_STOPS
            .iter()
            .copied()
            .find(|&stop| stop > zoom * (1.0 + STOP_EPSILON))
            .unwrap_or(MAX_ZOOM),
        ZoomDirection::Out => ZOOM_STOPS
            .iter()
            .rev()
            .copied()
            .find(|&stop| stop < zoom * (1.0 - STOP_EPSILON))
            .unwrap_or(MIN_ZOOM),
    }
}

/// The origin along one axis after a pan from `old` toward `wanted`, for
/// content spanning `c0`..`c1` on a canvas `extent` CSS px long.
fn limit_axis(old: f64, wanted: f64, c0: f64, c1: f64, extent: f64, zoom: f64) -> f64 {
    let keep = PAN_KEEP.min((c1 - c0) * zoom).min(extent).max(0.0);
    // The content's far edge at least `keep` from the canvas's near edge, and
    // its near edge at least `keep` from the far edge.
    let low = c0 - (extent - keep) / zoom;
    let high = c1 - keep / zoom;
    wanted.clamp(low.min(old), high.max(old))
}

/// The view a page gets once the canvas has a size.
#[derive(Clone, Copy, Debug)]
enum Arrival {
    /// The page was not shown before: fit it (FR-9).
    Fit,
    /// The page as it was left (SPEC-EDT-012 FR-8).
    Restore(PageView),
}

/// The session's viewport and what it remembers between commands.
#[derive(Debug, Default)]
pub(super) struct Navigation {
    pub(super) view: Viewport,
    /// A page became active: its view, until the canvas has a size to set it.
    arrival: Option<Arrival>,
    /// The view the last capped "fit selection" produced (FR-7).
    capped_fit: Option<(Point, f64)>,
    /// The canvas size changed since the last frame: resize the renderer.
    resized: bool,
    /// The page's content bounds, computed once per document change (TR-6):
    /// `None` until computed, `Some(None)` for a page without content.
    content: Option<Option<Rect>>,
}

impl Navigation {
    /// The view.
    pub(super) fn view(&self) -> &Viewport {
        &self.view
    }

    /// Whether the canvas size changed since the last [`Self::take_resized`].
    pub(super) fn resized(&self) -> bool {
        self.resized
    }

    /// The canvas size changed since the last call.
    pub(super) fn take_resized(&mut self) -> bool {
        std::mem::take(&mut self.resized)
    }

    /// The view to remember of a page that stops being active (SPEC-EDT-012
    /// FR-8); `None` when it was never set.
    pub(super) fn leave(&self) -> Option<PageView> {
        match self.arrival {
            Some(Arrival::Fit) => None,
            Some(Arrival::Restore(view)) => Some(view),
            None => Some(PageView {
                zoom: self.view.zoom,
                center: self.view.screen_to_page(self.view.center()),
            }),
        }
    }

    /// The document changed: content bounds are computed again when needed.
    pub(super) fn document_changed(&mut self) {
        self.content = None;
    }
}

fn malformed(detail: &str) -> EngineError {
    EngineError::new(codes::MALFORMED_MESSAGE, Severity::Error).with_debug(detail.to_owned())
}

pub(super) fn finite_point(value: [f64; 2], what: &str) -> Result<Point, EngineError> {
    if value.iter().all(|v| v.is_finite()) {
        Ok(Point::new(value[0], value[1]))
    } else {
        Err(malformed(what))
    }
}

fn positive(value: f64, what: &str) -> Result<f64, EngineError> {
    if value.is_finite() && value > 0.0 {
        Ok(value)
    } else {
        Err(malformed(what))
    }
}

impl Session {
    /// The current view (SPEC-EDT-001).
    #[must_use]
    pub fn viewport(&self) -> &Viewport {
        self.navigation.view()
    }

    /// `SetCanvasSize` (FR-10), then the pending view of the page (FR-9).
    pub(super) fn set_canvas_size(
        &mut self,
        size: [f64; 2],
        device_pixel_ratio: f64,
        pixel_size: [u32; 2],
    ) -> Result<CommandOutcome, EngineError> {
        if !size.iter().all(|v| v.is_finite() && *v >= 0.0) {
            return Err(malformed("size"));
        }
        let ratio = positive(device_pixel_ratio, "devicePixelRatio")?;
        self.navigation.view.resize(
            Size::new(size[0], size[1]),
            ratio,
            (pixel_size[0], pixel_size[1]),
        );
        self.navigation.resized = true;
        self.arrive();
        self.viewport_changed();
        Ok(CommandOutcome::default())
    }

    /// A document was opened: its first page is active, fitted now or once
    /// the canvas has a size (FR-9).
    pub(super) fn document_opened(&mut self) {
        self.reset_pages();
        self.enter_page(None);
    }

    /// Another page is active: shows it with `view`, or fitted when it was
    /// not shown before (SPEC-EDT-012 FR-8), now or once the canvas has a
    /// size.
    pub(super) fn enter_page(&mut self, view: Option<PageView>) {
        self.navigation.document_changed();
        self.navigation.arrival = Some(view.map_or(Arrival::Fit, Arrival::Restore));
        self.navigation.capped_fit = None;
        self.arrive();
    }

    fn arrive(&mut self) {
        let size = self.navigation.view.canvas_size;
        if size.width <= 0.0 || size.height <= 0.0 {
            return;
        }
        match self.navigation.arrival.take() {
            None => {}
            Some(Arrival::Fit) => self.fit_page(),
            Some(Arrival::Restore(PageView { zoom, center })) => {
                let view = &mut self.navigation.view;
                view.zoom = zoom;
                view.origin = center - view.center().to_vec2() / zoom;
            }
        }
    }

    /// Fits the active page's first artboard, or all its content without one.
    fn fit_page(&mut self) {
        let shown = self.document.as_ref().zip(self.active_page());
        let target = shown.and_then(|(doc, page)| {
            first_artboard(doc, page)
                .map(|artboard| doc.visual_bounds(artboard, &self.typesetter.extents(doc)))
        });
        let target = match target {
            Some(bounds) => bounds,
            None => self.content_bounds(),
        };
        if let Some(target) = target {
            self.navigation.view.fit(target, FIT_PADDING, None);
        }
    }

    /// Sets origin and zoom directly, for hosts without a canvas host (the
    /// CLI, golden tests); cancels a pending view. Asks for a frame if
    /// a renderer is attached.
    pub fn set_viewport(&mut self, viewport: chromavel_render::Viewport) {
        self.navigation.view.origin = viewport.origin;
        self.navigation.view.zoom = viewport.zoom;
        self.navigation.arrival = None;
        self.viewport_changed();
        // The overlay is in canvas pixels: it follows the view.
        self.refresh_overlay();
    }

    /// `ZoomBy`, `ZoomTo` and `ZoomStep`: the new zoom from the current one.
    fn zoom_command(
        &mut self,
        zoom: impl FnOnce(f64) -> f64,
        anchor: Option<[f64; 2]>,
    ) -> Result<CommandOutcome, EngineError> {
        let anchor = anchor
            .map(|anchor| finite_point(anchor, "anchor"))
            .transpose()?;
        if self.document.is_some() {
            let zoom = zoom(self.navigation.view.zoom);
            let anchor = anchor.unwrap_or_else(|| self.navigation.view.center());
            self.navigation.view.zoom_about(anchor, zoom);
            self.viewport_changed();
        }
        Ok(CommandOutcome::default())
    }

    /// `ZoomBy`.
    pub(super) fn zoom_by(
        &mut self,
        factor: f64,
        anchor: Option<[f64; 2]>,
    ) -> Result<CommandOutcome, EngineError> {
        let factor = positive(factor, "factor")?;
        self.zoom_command(|zoom| zoom * factor, anchor)
    }

    /// `ZoomTo`.
    pub(super) fn zoom_to(
        &mut self,
        zoom: f64,
        anchor: Option<[f64; 2]>,
    ) -> Result<CommandOutcome, EngineError> {
        let zoom = positive(zoom, "zoom")?;
        self.zoom_command(|_| zoom, anchor)
    }

    /// `ZoomStep`.
    pub(super) fn zoom_step(
        &mut self,
        direction: ZoomDirection,
        anchor: Option<[f64; 2]>,
    ) -> Result<CommandOutcome, EngineError> {
        self.zoom_command(|zoom| zoom_step(zoom, direction), anchor)
    }

    /// `PanBy`.
    pub(super) fn pan_command(&mut self, delta: [f64; 2]) -> Result<CommandOutcome, EngineError> {
        let delta = finite_point(delta, "delta")?.to_vec2();
        self.pan(delta);
        Ok(CommandOutcome::default())
    }

    pub(super) fn pan(&mut self, delta: Vec2) {
        if self.document.is_none() || delta == Vec2::ZERO {
            return;
        }
        let content = self.content_bounds();
        self.navigation.view.pan_by(delta, content);
        self.viewport_changed();
    }

    /// `ZoomToFit` (FR-7).
    pub(super) fn zoom_to_fit(&mut self, target: FitTarget) -> Result<CommandOutcome, EngineError> {
        let Some((doc, page)) = self.document.as_ref().zip(self.active_page()) else {
            return Ok(CommandOutcome::default());
        };
        let extents = self.typesetter.extents(doc);
        let (bounds, cap) = match target {
            FitTarget::Artboard { id } => {
                let artboard = match id {
                    Some(id) => {
                        let is_artboard = doc.node(id).is_some_and(|node| {
                            matches!(node.kind(), NodeKind::Artboard(_))
                                && node.parent() == ParentRef::Page(page)
                        });
                        if !is_artboard {
                            return Err(node_error(chromavel_core::OpErrorCode::NodeNotFound, id));
                        }
                        Some(id)
                    }
                    None => current_artboard(doc, page, &self.selection),
                };
                (artboard.map(|id| doc.visual_bounds(id, &extents)), false)
            }
            FitTarget::Selection => (
                Some(
                    self.selection
                        .iter()
                        .filter_map(|&id| doc.visual_bounds(id, &extents))
                        .reduce(|a, b| a.union(b)),
                ),
                true,
            ),
            FitTarget::All => (None, false),
        };
        // `None`: everything on the page.
        let bounds = match bounds {
            Some(bounds) => bounds,
            None => self.content_bounds(),
        };
        let Some(bounds) = bounds else {
            return Ok(CommandOutcome::default());
        };
        let view = &mut self.navigation.view;
        if cap {
            let current = (view.origin, view.zoom);
            if self.navigation.capped_fit == Some(current) {
                self.navigation.capped_fit = None;
                view.fit(bounds, FIT_PADDING, None);
            } else {
                let mut uncapped = *view;
                uncapped.fit(bounds, FIT_PADDING, None);
                view.fit(bounds, FIT_PADDING, Some(1.0));
                self.navigation.capped_fit =
                    (uncapped.zoom > view.zoom).then_some((view.origin, view.zoom));
            }
        } else {
            view.fit(bounds, FIT_PADDING, None);
        }
        self.viewport_changed();
        Ok(CommandOutcome::default())
    }

    /// An `input` message (SPEC-EDT-001 FR-4, FR-5). Ignored without a
    /// document; a malformed event is reported as a notice.
    pub fn handle_input(&mut self, event: InputEvent) {
        self.handle_input_at(event, None);
    }

    /// [`Self::handle_input`] for an event at `time` on the host clock: the
    /// next drawn frame reports its latency in debug sessions (section 6).
    pub fn handle_input_at(&mut self, event: InputEvent, time: Option<f64>) {
        if let Some(time) = time.filter(|time| time.is_finite()) {
            self.renderer.input_at(time);
        }
        if let Err(error) = self.interpret(event, time.filter(|time| time.is_finite())) {
            self.events
                .push(crate::protocol::EngineEvent::Notice { notice: error });
        }
        self.publish(false);
    }

    fn interpret(&mut self, event: InputEvent, time: Option<f64>) -> Result<(), EngineError> {
        match event {
            InputEvent::Wheel {
                delta,
                unit,
                position,
                zoom_modifier,
                shift,
            } => {
                let delta = finite_point(delta, "delta")?.to_vec2();
                let position = finite_point(position, "position")?;
                if zoom_modifier {
                    let factor = match unit {
                        WheelUnit::Lines => LINE_ZOOM.powf(-delta.y),
                        WheelUnit::Pixels => (-delta.y * PIXEL_ZOOM).exp(),
                    };
                    self.zoom_at(position, factor);
                } else {
                    let scale = match unit {
                        WheelUnit::Lines => LINE_PX,
                        WheelUnit::Pixels => 1.0,
                    };
                    let mut scroll = delta * scale;
                    if shift && scroll.x == 0.0 {
                        scroll = Vec2::new(scroll.y, 0.0);
                    }
                    // Scrolling down shows what is below: the page moves up.
                    self.pan(-scroll);
                }
            }
            InputEvent::Pinch { scale, center } => {
                let scale = positive(scale, "scale")?;
                let center = finite_point(center, "center")?;
                self.zoom_at(center, scale);
            }
            InputEvent::Pan { delta } => {
                let delta = finite_point(delta, "delta")?.to_vec2();
                self.pan(delta);
            }
            other => self.tool_event(other, time)?,
        }
        Ok(())
    }

    /// Multiplies the zoom by `factor` about `anchor`, with a document.
    pub(super) fn zoom_at(&mut self, anchor: Point, factor: f64) {
        if self.document.is_some() {
            let zoom = self.navigation.view.zoom * factor;
            self.navigation.view.zoom_about(anchor, zoom);
            self.viewport_changed();
        }
    }

    /// The union of the visual bounds of the active page's top-level nodes,
    /// computed once per document change (TR-6).
    fn content_bounds(&mut self) -> Option<Rect> {
        if let Some(content) = self.navigation.content {
            return content;
        }
        let shown = self.document.as_ref().zip(self.active_page());
        let content = shown.and_then(|(doc, page)| {
            let extents = self.typesetter.extents(doc);
            doc.children(ParentRef::Page(page))
                .iter()
                .filter_map(|&id| doc.visual_bounds(id, &extents))
                .reduce(|a, b| a.union(b))
        });
        self.navigation.content = Some(content);
        content
    }

    /// The view changed: a frame is needed if a renderer is attached.
    fn viewport_changed(&mut self) {
        self.request_frame_if_attached();
    }
}

#[cfg(test)]
mod tests;
