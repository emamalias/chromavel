//! The text producer (SPEC-TYP-001 FR-13, section 5): a text node's glyph outlines from
//! the typesetter, filled with the style's color by the vector rasterizer at the scale
//! bucket, through the content atlas like shapes.

use std::hash::{Hash, Hasher};

use chromavel_core::{Node, NodeKind, Paint, Rect, TextData};
use chromavel_text::Typesetter;
use kurbo::Shape;

use crate::content::{
    ContentKey, ContentProducer, NodeKindTag, ProduceContext, ProduceRequest, ProduceResult,
};
use crate::raster::{FillRule, FillStyle, PathDraw};
use crate::vector::{VectorProducer, plan};

/// Draws text nodes.
#[derive(Debug, Default)]
pub struct TextProducer {
    vector: VectorProducer,
}

impl TextProducer {
    /// A producer with the default rasterizer (ADR-024).
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }
}

/// The local rectangle the ink of `text` lies in, for culling before its outlines
/// exist: the laid-out box with a margin of the font size for overhanging glyphs.
pub(crate) fn text_bounds(typesetter: &Typesetter, node: &Node, text: &TextData) -> Rect {
    let size = typesetter.layout(node.id(), text).size;
    let margin = text.style().size().clamp(0.0, 4000.0);
    Rect::new(0.0, 0.0, size.width, size.height).inflate(margin, margin)
}

/// The visible fill of `text`, if any.
fn fill(text: &TextData) -> Option<FillStyle> {
    let Paint::Solid(color) = text.style().fill();
    (color.a() > 0.0).then_some(FillStyle {
        color: *color,
        rule: FillRule::NonZero,
    })
}

impl ContentProducer for TextProducer {
    fn kind(&self) -> NodeKindTag {
        NodeKindTag::Text
    }

    fn cache_key(&self, node: &Node, request: &ProduceRequest<'_>) -> ContentKey {
        let NodeKind::Text(text) = node.kind() else {
            return ContentKey(0);
        };
        let outline = request.text.outline(node.id(), text);
        let plan = plan(
            outline.bounding_box(),
            request.scale_bucket.scale(),
            request.visible,
        );
        let mut state = std::hash::DefaultHasher::new();
        state.write_u64(request.text.key(text));
        let Paint::Solid(color) = text.style().fill();
        for component in color.components() {
            state.write_u32(component.to_bits());
        }
        (request.scale_bucket, plan).hash(&mut state);
        ContentKey(state.finish())
    }

    fn produce(
        &self,
        ctx: &mut ProduceContext<'_>,
        node: &Node,
        request: &ProduceRequest<'_>,
    ) -> ProduceResult {
        let NodeKind::Text(text) = node.kind() else {
            return ProduceResult::Empty;
        };
        let Some(fill) = fill(text) else {
            return ProduceResult::Empty;
        };
        let outline = request.text.outline(node.id(), text);
        if outline.elements().is_empty() {
            return ProduceResult::Empty;
        }
        let scale = request.scale_bucket.scale();
        let Some(plan) = plan(outline.bounding_box(), scale, request.visible) else {
            return ProduceResult::Empty;
        };
        let draws = [PathDraw {
            path: &outline,
            fill: Some(fill),
            stroke: None,
        }];
        self.vector.rasterize(ctx, &draws, scale, plan)
    }
}
