//! Scene build and composite plan (SPEC-RND-001 steps 4 – 7): the visible part of a
//! page, back to front, with world transforms, culling, content resolution, artboard
//! backgrounds, clipping, screen decorations and group-opacity isolation.

use chromavel_core::{
    Affine, Color, Document, NoTextExtents, Node, NodeId, NodeKind, PageId, Paint, Point, Rect,
};
use std::collections::BTreeSet;

use chromavel_text::Typesetter;

use crate::adjust::AdjustmentRegistry;

use crate::content::{
    Content, NodeKindTag, ProduceContext, ProduceRequest, ProduceResult, ScaleBucket,
};
use crate::frame::{Item, unit_to};
use crate::icon::{ICON_MAX_PX, ICON_SIDE};
use crate::pipeline::Instance;
use crate::renderer::Renderer;
use crate::text::text_bounds;

/// The view of a page in screen mode, as in SPEC-EDT-001: `origin` is the page point at
/// the target's top-left, `zoom` CSS pixels per page unit.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Viewport {
    /// Page point at the target's top-left.
    pub origin: Point,
    /// CSS pixels per page unit.
    pub zoom: f64,
}

impl Viewport {
    /// A viewport at `origin` and `zoom`.
    #[must_use]
    pub const fn new(origin: Point, zoom: f64) -> Self {
        Self { origin, zoom }
    }

    /// Page to device pixels at `device_pixel_ratio`.
    #[must_use]
    pub fn page_to_pixels(&self, device_pixel_ratio: f64) -> Affine {
        Affine::scale(self.zoom * device_pixel_ratio) * Affine::translate(-self.origin.to_vec2())
    }
}

/// How a page is rendered (FR-7).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum RenderMode<'a> {
    /// The editor's view: viewport transform, pasteboard and decorations, at the size and
    /// device-pixel ratio of [`Renderer::resize`].
    Screen {
        /// The view.
        viewport: Viewport,
    },
    /// An artboard or a region at a scale into an image the size of the area, without
    /// pasteboard or decorations.
    Export {
        /// What to export.
        area: ExportArea<'a>,
        /// Pixels per page unit; positive.
        scale: f64,
        /// Color behind the content; `None` keeps transparent areas transparent.
        background: Option<Color>,
        /// Leave out the background paint of the exported artboard (SPEC-EXP-001
        /// FR-5); only for [`ExportArea::Artboard`].
        omit_artboard_background: bool,
        /// The part of the output that becomes the target, in output pixels
        /// (SPEC-EXP-001 FR-22); `None` renders the whole output.
        tile: Option<PixelRect>,
    },
}

/// A whole-pixel rectangle of an export's output.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PixelRect {
    /// Left edge.
    pub x: u32,
    /// Top edge.
    pub y: u32,
    /// Width; positive.
    pub width: u32,
    /// Height; positive.
    pub height: u32,
}

/// The output size of an export of `width` × `height` page units at `scale`
/// (SPEC-EXP-001 FR-2): each side rounded up to a whole pixel, except that a
/// product within 0.000001 of a whole number is that number; at least 1.
/// `None` for a side that is not a finite, non-negative number or does not fit
/// in `u32`.
#[must_use]
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "checked to be a whole number in 1..=u32::MAX"
)]
pub fn export_output_size(width: f64, height: f64, scale: f64) -> Option<[u32; 2]> {
    let side = |length: f64| {
        let product = length * scale;
        if !product.is_finite() || product < 0.0 {
            return None;
        }
        let nearest = product.round();
        let whole = if (product - nearest).abs() <= 1e-6 {
            nearest
        } else {
            product.ceil()
        }
        .max(1.0);
        (whole <= f64::from(u32::MAX)).then_some(whole as u32)
    };
    Some([side(width)?, side(height)?])
}

/// What an export renders.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ExportArea<'a> {
    /// That artboard and its descendants only, at its bounds.
    Artboard(NodeId),
    /// Everything on the page within a page-space rectangle.
    Region(Rect),
    /// These nodes of the page and their descendants only, in this order, as they
    /// appear on the page (with their ancestors' transforms, without their ancestors'
    /// opacity or clipping), at the union of their visual bounds (SPEC-EDT-008
    /// FR-24). Hidden nodes, and nodes in a hidden ancestor, are left out; when
    /// nothing is left the request is invalid.
    Nodes(&'a [NodeId]),
}

/// What to render.
#[derive(Clone, Copy, Debug)]
pub struct RenderRequest<'a> {
    /// The document; the renderer only reads it.
    pub document: &'a Document,
    /// The page.
    pub page: PageId,
    /// How.
    pub mode: RenderMode<'a>,
    /// The layouts of the document's text nodes (SPEC-TYP-001 section 5).
    pub text: &'a Typesetter,
    /// The adjustment definitions the session registered (SPEC-IMG-001, ADR-027).
    pub adjustments: &'a AdjustmentRegistry,
    /// Image nodes drawn without their adjustments: the compare preview of a screen
    /// frame (SPEC-IMG-001 FR-22); [`NO_NODES`] elsewhere.
    pub unadjusted: &'a BTreeSet<NodeId>,
}

/// An empty set of nodes, for [`RenderRequest::unadjusted`].
pub const NO_NODES: &BTreeSet<NodeId> = &BTreeSet::new();

/// How a frame ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FrameOutcome {
    /// Everything was drawn with final content.
    Complete,
    /// Some content is pending and a placeholder or nothing was drawn; render another
    /// frame.
    Refining,
    /// Nothing was rendered: nothing changed since the last complete frame, a zero-size
    /// target, or a surface that could not take a frame at the moment.
    Skipped,
}

/// The parent-to-page transform of `id`, unless one of its ancestors is hidden or it
/// is not on a page.
pub(crate) fn shown_parent_to_page(document: &Document, id: NodeId) -> Option<Affine> {
    let mut to_page = Affine::IDENTITY;
    for ancestor in document.ancestors(id) {
        let node = document.node(ancestor)?;
        if !node.visible() {
            return None;
        }
        to_page = node.transform() * to_page;
    }
    document.page_of(id).map(|_| to_page)
}

/// Width of an artboard's shadow in CSS pixels (`apps/web/DESIGN.md`).
const SHADOW_SPREAD_PX: f64 = 12.0;

/// Edge of one checkerboard cell in device pixels.
const CHECKER_CELL_PX: f64 = 8.0;

/// What a frame draws: layer 0 of `size` cleared to `clear`, the page (or only the nodes
/// `only`) drawn with `page_to_pixels`, with or without screen decorations.
#[derive(Clone, Copy, Debug)]
pub(crate) struct FrameSpec<'a> {
    pub(crate) page_to_pixels: Affine,
    pub(crate) size: [u32; 2],
    pub(crate) clear: Option<Color>,
    pub(crate) decorations: bool,
    pub(crate) only: Option<&'a [NodeId]>,
    /// The artboard whose background paint is left out (SPEC-EXP-001 FR-5).
    pub(crate) omit_background: Option<NodeId>,
    /// Texels the frame may rasterize for nodes that have older content to show instead
    /// (SPEC-VEC-001 TR-2): 0 while moving, unlimited in export mode.
    pub(crate) refine_texels: u64,
}

/// Per-frame parameters of the traversal.
pub(crate) struct Pass<'a> {
    /// The layouts of text nodes.
    pub(crate) text: &'a Typesetter,
    /// The adjustment definitions.
    pub(crate) adjustments: &'a AdjustmentRegistry,
    /// Image nodes drawn without their adjustments.
    pub(crate) unadjusted: &'a BTreeSet<NodeId>,
    /// Screen decorations: outlines and checkerboards.
    pub(crate) decorations: bool,
    /// The artboard whose background paint is left out.
    pub(crate) omit_background: Option<NodeId>,
    /// The root target's rectangle in pixels.
    pub(crate) target: Rect,
    /// Remaining nodes the traversal may visit, against cycles in corrupt trees.
    pub(crate) budget: usize,
    /// Whether some content is pending.
    pub(crate) refining: bool,
    /// Remaining refinement budget of the frame, in texels.
    pub(crate) refine_texels: u64,
}

impl Renderer {
    /// Builds the frame described by `spec` into `self.frame`; returns whether some
    /// content is pending.
    pub(crate) fn build_frame(
        &mut self,
        document: &Document,
        page: PageId,
        text: &Typesetter,
        adjustments: &AdjustmentRegistry,
        unadjusted: &BTreeSet<NodeId>,
        spec: &FrameSpec<'_>,
    ) -> bool {
        let FrameSpec {
            page_to_pixels,
            size,
            clear,
            decorations,
            only,
            omit_background,
            refine_texels,
        } = *spec;
        self.frame.reset();
        let root = self.frame.add_layer(size, Self::clear_color(clear));
        let mut pass = Pass {
            text,
            adjustments,
            unadjusted,
            decorations,
            omit_background,
            target: Rect::new(0.0, 0.0, f64::from(size[0]), f64::from(size[1])),
            budget: document.node_count(),
            refining: false,
            refine_texels,
        };
        if let Some(ids) = only {
            for &id in ids {
                if let Some(parent_to_page) = shown_parent_to_page(document, id) {
                    let to_pixels = page_to_pixels * parent_to_page;
                    self.visit(document, id, to_pixels, None, root, &mut pass);
                }
            }
        } else if let Some(page) = document.page(page) {
            for &child in page.children() {
                self.visit(document, child, page_to_pixels, None, root, &mut pass);
            }
        }
        pass.refining
    }

    /// Appends `id` and its visible descendants to `layer`. `parent_to_pixels` maps the
    /// parent's space to root pixels; `clip` is the current clip in root pixels.
    fn visit(
        &mut self,
        document: &Document,
        id: NodeId,
        parent_to_pixels: Affine,
        clip: Option<Rect>,
        layer: usize,
        pass: &mut Pass<'_>,
    ) {
        let Some(budget) = pass.budget.checked_sub(1) else {
            return;
        };
        pass.budget = budget;
        let Some(node) = document.node(id) else {
            return;
        };
        // FR-5 and the edge case "opacity 0": skipped, with their descendants.
        if !node.visible() || node.opacity().is_nan() || node.opacity() <= 0.0 {
            return;
        }
        let to_pixels = parent_to_pixels * node.transform();
        let visible = clip.map_or(pass.target, |clip| clip.intersect(pass.target));
        match node.kind() {
            NodeKind::Artboard(_) | NodeKind::Group(_) | NodeKind::Unknown(_) => {
                self.visit_container(document, node, to_pixels, clip, visible, layer, pass);
            }
            NodeKind::Shape(_) | NodeKind::Image(_) | NodeKind::Text(_) => {
                self.visit_leaf(document, node, to_pixels, visible, layer, pass);
            }
        }
    }

    #[expect(
        clippy::too_many_arguments,
        reason = "the traversal's state, passed down"
    )]
    fn visit_container(
        &mut self,
        document: &Document,
        node: &Node,
        to_pixels: Affine,
        clip: Option<Rect>,
        visible: Rect,
        layer: usize,
        pass: &mut Pass<'_>,
    ) {
        let opacity = node.opacity().min(1.0);
        // Children are built into a layer of their own, in root pixels; whether it stays
        // a layer (isolation) or dissolves into the parent is decided afterwards.
        let own = self.frame.add_layer([0, 0], [0.0; 4]);
        let mut child_clip = clip;
        let mut artboard_pixels = None;
        if let NodeKind::Artboard(artboard) = node.kind() {
            let bounds = to_pixels.transform_rect_bbox(artboard.size().to_rect());
            artboard_pixels = Some(bounds);
            if pass.decorations {
                // Beneath the artboard, which is built into its own layer after this.
                self.push_shadow(layer, bounds.round(), visible);
            }
            if bounds.overlaps(visible) && pass.omit_background != Some(node.id()) {
                match artboard.background() {
                    Some(Paint::Solid(color)) => {
                        let swatch = self.swatch(*color);
                        self.push_content(
                            own,
                            swatch,
                            unit_to(artboard.size().to_rect(), to_pixels),
                            1.0,
                        );
                    }
                    None if pass.decorations => self.push_checkerboard(own, bounds),
                    None => {}
                }
            }
            if artboard.clip_content() {
                let rounded = bounds.round();
                let clipped = clip.map_or(rounded, |clip| clip.intersect(rounded));
                child_clip = Some(clipped);
                self.frame
                    .layer_mut(own)
                    .items
                    .push(Item::Scissor(Some(clipped)));
            }
        }
        let child_visible = child_clip.map_or(pass.target, |clip| clip.intersect(pass.target));
        if child_visible.width() > 0.0 && child_visible.height() > 0.0 {
            for &child in node.kind().children() {
                self.visit(document, child, to_pixels, child_clip, own, pass);
            }
        }
        if child_clip != clip {
            self.frame.layer_mut(own).items.push(Item::Scissor(clip));
        }

        let mut items = self.frame.dissolve(own);
        let drawables = items.iter().filter(|item| item.is_drawable()).count();
        if opacity < 1.0 && drawables > 1 {
            // Isolation (section 5): the group as a whole at its opacity.
            let bounds = items
                .iter()
                .filter_map(Item::bounds)
                .reduce(|a, b| a.union(b))
                .map(|bounds| bounds.intersect(visible).expand());
            match bounds {
                Some(bounds) if bounds.width() > 0.0 && bounds.height() > 0.0 => {
                    let offset = -bounds.origin().to_vec2();
                    for item in &mut items {
                        item.translate(offset);
                    }
                    let layer_size = [pixels(bounds.width()), pixels(bounds.height())];
                    let own_layer = self.frame.layer_mut(own);
                    own_layer.size = layer_size;
                    own_layer.items = items;
                    self.frame.layer_mut(layer).items.push(Item::Layer {
                        index: own,
                        bounds,
                        opacity,
                    });
                }
                _ => self.frame.recycle(own, items),
            }
        } else {
            // Opacity 1, or a single drawable: the opacity multiplies into it.
            let parent = &mut self.frame.layer_mut(layer).items;
            parent.extend(items.drain(..).map(|mut item| {
                item.fade(opacity);
                item
            }));
            self.frame.recycle(own, items);
        }

        if let Some(bounds) = artboard_pixels
            && pass.decorations
            && bounds.overlaps(visible)
        {
            self.push_outline(layer, bounds.round());
        }
    }

    fn visit_leaf(
        &mut self,
        document: &Document,
        node: &Node,
        to_pixels: Affine,
        visible: Rect,
        layer: usize,
        pass: &mut Pass<'_>,
    ) {
        // Culling before production (edge case "node far outside the target"), with
        // strokes (SPEC-VEC-001 FR-11).
        let local = match node.kind() {
            NodeKind::Shape(shape) => Some(shape.visual_bounds()),
            NodeKind::Text(text) => Some(text_bounds(pass.text, node, text)),
            _ => document.geometry_bounds(node.id(), &NoTextExtents),
        };
        let Some(local) = local else {
            return;
        };
        if !to_pixels.transform_rect_bbox(local).overlaps(visible) {
            return;
        }
        let tag = NodeKindTag::of(node.kind());
        let Some(producer) = self
            .producers
            .iter()
            .position(|producer| producer.kind() == tag)
        else {
            return;
        };
        let request = ProduceRequest {
            scale_bucket: ScaleBucket::for_scale(to_pixels.determinant().abs().sqrt()),
            visible: if to_pixels.determinant().abs() > 0.0 {
                to_pixels.inverse().transform_rect_bbox(visible)
            } else {
                Rect::ZERO
            },
            text: pass.text,
            adjustments: pass.adjustments,
            unadjusted: pass.unadjusted.contains(&node.id()),
            image_texels: match node.kind() {
                NodeKind::Image(image) => self.assets.size_of(image.asset()),
                _ => None,
            },
        };
        let key = self.producers[producer].cache_key(node, &request);
        let frame = self.stats.frame;
        let content = if let Some(cached) = self.cache.get(node.id(), key, frame) {
            cached
        } else if let Some(previous) = (pass.refine_texels == 0)
            .then(|| self.cache.latest(node.id(), frame))
            .flatten()
        {
            // Settling (SPEC-VEC-001 section 5): while moving or out of budget, the
            // node's previous content, scaled; a later frame refines it.
            pass.refining = true;
            previous
        } else {
            let mut ctx = ProduceContext {
                device: &self.gpu.device,
                queue: &self.gpu.queue,
                binding: &self.binding,
                textures: &mut self.textures,
                swatches: &mut self.swatches,
                assets: &mut self.assets,
                frame,
                max_dimension: self.gpu.info.max_texture_dimension_2d,
                created: Vec::new(),
                atlas: &mut self.atlas,
                slots: Vec::new(),
                awaiting_asset: false,
                rasterized_texels: 0,
                adjust: &mut self.adjust,
            };
            let result = self.producers[producer].produce(&mut ctx, node, &request);
            let created = std::mem::take(&mut ctx.created);
            let slots = std::mem::take(&mut ctx.slots);
            let awaiting_asset = ctx.awaiting_asset;
            pass.refine_texels = pass.refine_texels.saturating_sub(ctx.rasterized_texels);
            self.stats.productions += 1;
            match result {
                ProduceResult::Ready(content) => {
                    self.cache.insert(
                        &mut self.textures,
                        node.id(),
                        key,
                        Some(content),
                        created,
                        slots,
                        frame,
                    );
                    self.enforce_budget();
                    Some(content)
                }
                ProduceResult::Empty => {
                    self.cache.insert(
                        &mut self.textures,
                        node.id(),
                        key,
                        None,
                        created,
                        slots,
                        frame,
                    );
                    None
                }
                ProduceResult::Pending { placeholder } => {
                    // Not cached: the producer is asked again next frame.
                    for handle in created {
                        if placeholder.is_none_or(|content| content.texture != handle) {
                            self.textures.free(handle);
                        }
                    }
                    // Placeholders come from the swatch atlas or own textures, never
                    // from the content atlas.
                    self.atlas.release(&mut self.textures, slots);
                    // Waiting for an asset's upload, which marks the renderer dirty,
                    // asks for no further frames meanwhile.
                    pass.refining |= !awaiting_asset;
                    placeholder
                }
            }
        };
        if let Some(content) = content {
            self.push_content(
                layer,
                content,
                unit_to(content.local_rect, to_pixels),
                node.opacity().min(1.0),
            );
        }
        self.push_missing_icon(node, to_pixels, layer, pass);
    }

    /// The missing-image icon at the center of the placeholder of an image whose asset
    /// is missing (SPEC-EDT-009 FR-74): at most 48 px on screen (CSS pixels; output
    /// pixels in export) and never larger than half the node's shorter side.
    fn push_missing_icon(&mut self, node: &Node, to_pixels: Affine, layer: usize, pass: &Pass<'_>) {
        let NodeKind::Image(image) = node.kind() else {
            return;
        };
        if !self.missing.contains(&image.asset()) || self.assets.contains(image.asset()) {
            return;
        }
        let size = image.size();
        let scale = to_pixels.determinant().abs().sqrt();
        if !(scale > 0.0 && size.width > 0.0 && size.height > 0.0) {
            return;
        }
        let pixel = if pass.decorations {
            self.size.device_pixel_ratio
        } else {
            1.0
        };
        let side_px = (ICON_MAX_PX * pixel).min(size.width.min(size.height) * scale / 2.0);
        let side = side_px / scale;
        let rect = Rect::new(
            (size.width - side) / 2.0,
            (size.height - side) / 2.0,
            (size.width + side) / 2.0,
            (size.height + side) / 2.0,
        );
        let content = Content {
            texture: self.missing_icon,
            local_rect: rect,
            uv: Rect::new(0.0, 0.0, 1.0, 1.0),
            scale: f64::from(ICON_SIDE) / side,
        };
        self.push_content(
            layer,
            content,
            unit_to(rect, to_pixels),
            node.opacity().min(1.0),
        );
    }

    fn push_content(&mut self, layer: usize, content: Content, to_pixels: Affine, opacity: f32) {
        self.frame.layer_mut(layer).items.push(Item::Quad {
            texture: content.texture,
            instance: Instance {
                to_pixels,
                uv: content.uv,
                opacity,
            },
        });
    }

    /// The transparent-background checkerboard of screen mode, anchored at the
    /// artboard's top-left, in device pixels.
    fn push_checkerboard(&mut self, layer: usize, bounds: Rect) {
        let cells = 2.0 * CHECKER_CELL_PX;
        let uv = Rect::new(0.0, 0.0, bounds.width() / cells, bounds.height() / cells);
        let texture = self.checkerboard;
        self.frame.layer_mut(layer).items.push(Item::Quad {
            texture,
            instance: Instance {
                to_pixels: unit_to(bounds, Affine::IDENTITY),
                uv,
                opacity: 1.0,
            },
        });
    }

    /// The soft shadow of an artboard in screen mode, on the pasteboard around `bounds`
    /// (FR-2): rings of one device pixel outside the outline, each fainter than the one
    /// inside it, so nothing is drawn under the artboard itself.
    fn push_shadow(&mut self, layer: usize, bounds: Rect, visible: Rect) {
        let spread = (SHADOW_SPREAD_PX * self.size.device_pixel_ratio)
            .round()
            .max(1.0);
        if !bounds.inflate(spread + 1.0, spread + 1.0).overlaps(visible) {
            return;
        }
        let swatch = self.swatch(self.config.artboard_shadow);
        let mut ring = 1.0;
        while ring <= spread {
            let fade = 1.0 - (ring - 0.5) / spread;
            #[expect(clippy::cast_possible_truncation, reason = "an opacity in 0..=1")]
            let opacity = (fade * fade) as f32;
            let Rect { x0, y0, x1, y1 } = bounds.inflate(ring, ring);
            for edge in [
                Rect::new(x0 - 1.0, y0 - 1.0, x1 + 1.0, y0),
                Rect::new(x0 - 1.0, y1, x1 + 1.0, y1 + 1.0),
                Rect::new(x0 - 1.0, y0, x0, y1),
                Rect::new(x1, y0, x1 + 1.0, y1),
            ] {
                if edge.overlaps(visible) {
                    self.push_content(layer, swatch, unit_to(edge, Affine::IDENTITY), opacity);
                }
            }
            ring += 1.0;
        }
    }

    /// The one-device-pixel outline of an artboard in screen mode, just outside `bounds`.
    fn push_outline(&mut self, layer: usize, bounds: Rect) {
        let swatch = self.swatch(self.config.artboard_outline);
        let Rect { x0, y0, x1, y1 } = bounds;
        for edge in [
            Rect::new(x0 - 1.0, y0 - 1.0, x1 + 1.0, y0),
            Rect::new(x0 - 1.0, y1, x1 + 1.0, y1 + 1.0),
            Rect::new(x0 - 1.0, y0, x0, y1),
            Rect::new(x1, y0, x1 + 1.0, y1),
        ] {
            self.push_content(layer, swatch, unit_to(edge, Affine::IDENTITY), 1.0);
        }
    }
}

/// Whole pixels of a rounded-out length.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "lengths are clamped to the target, far below u32::MAX"
)]
fn pixels(length: f64) -> u32 {
    length.round().max(0.0) as u32
}
