//! The composite plan of one frame: a tree of layers (SPEC-RND-001 section 6, the
//! `DrawItem` list in executable form).
//!
//! A layer is one render target and one render pass: the root layer is the surface or
//! export target, every other layer an isolated group in a pooled target. Layer 0 is the
//! root, and a layer is always added after the layer that composites it, so executing
//! them from last to first renders each isolated group before the pass that uses it. The vectors are kept between frames and only
//! cleared, so that a frame allocates nothing in proportion to the node count once warm
//! (TR-5).

use chromavel_core::{Affine, Rect};

use crate::pipeline::Instance;
use crate::texture::TextureHandle;

/// One step of a layer's pass.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Item {
    /// A textured quad.
    Quad {
        texture: TextureHandle,
        instance: Instance,
    },
    /// Clips the following items to a whole-pixel rectangle of the layer, or stops
    /// clipping with `None`.
    Scissor(Option<Rect>),
    /// Composites the layer at `index`: its pixels `0..size` land on `bounds`, a
    /// whole-pixel rectangle of this layer.
    Layer {
        index: usize,
        bounds: Rect,
        opacity: f32,
    },
}

impl Item {
    /// Whether the item paints pixels (for the isolation rule).
    pub(crate) fn is_drawable(&self) -> bool {
        !matches!(self, Self::Scissor(_))
    }

    /// Multiplies the item's opacity by `factor`.
    pub(crate) fn fade(&mut self, factor: f32) {
        match self {
            Self::Quad { instance, .. } => instance.opacity *= factor,
            Self::Layer { opacity, .. } => *opacity *= factor,
            Self::Scissor(_) => {}
        }
    }

    /// Moves the item by `offset` pixels, for a layer whose origin moved by `-offset`.
    pub(crate) fn translate(&mut self, offset: chromavel_core::Vec2) {
        match self {
            Self::Quad { instance, .. } => {
                instance.to_pixels = Affine::translate(offset) * instance.to_pixels;
            }
            Self::Layer { bounds, .. } => *bounds = *bounds + offset,
            Self::Scissor(Some(rect)) => *rect = *rect + offset,
            Self::Scissor(None) => {}
        }
    }

    /// The pixels the item may paint, `None` for a scissor.
    pub(crate) fn bounds(&self) -> Option<Rect> {
        match self {
            Self::Quad { instance, .. } => Some(
                instance
                    .to_pixels
                    .transform_rect_bbox(Rect::new(0.0, 0.0, 1.0, 1.0)),
            ),
            Self::Layer { bounds, .. } => Some(*bounds),
            Self::Scissor(_) => None,
        }
    }
}

/// One render target's content.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Layer {
    /// Size in pixels.
    pub(crate) size: [u32; 2],
    /// Premultiplied color the target is cleared to.
    pub(crate) clear: [f64; 4],
    pub(crate) items: Vec<Item>,
}

/// The layers of a frame; the last one is the root.
#[derive(Default)]
pub(crate) struct Frame {
    layers: Vec<Layer>,
    used: usize,
}

impl Frame {
    /// Forgets the previous frame's layers, keeping their memory.
    pub(crate) fn reset(&mut self) {
        self.used = 0;
    }

    /// Starts a new layer and returns its index; push it with [`Self::layer_mut`].
    pub(crate) fn add_layer(&mut self, size: [u32; 2], clear: [f64; 4]) -> usize {
        if self.used == self.layers.len() {
            self.layers.push(Layer::default());
        }
        let layer = &mut self.layers[self.used];
        layer.size = size;
        layer.clear = clear;
        layer.items.clear();
        self.used += 1;
        self.used - 1
    }

    pub(crate) fn layer_mut(&mut self, index: usize) -> &mut Layer {
        &mut self.layers[index]
    }

    /// The layers in execution order.
    pub(crate) fn layers(&self) -> &[Layer] {
        &self.layers[..self.used]
    }

    /// Takes the items of the layer at `index` and leaves it empty and zero-sized, so
    /// that execution skips it.
    pub(crate) fn dissolve(&mut self, index: usize) -> Vec<Item> {
        let layer = &mut self.layers[index];
        layer.size = [0, 0];
        std::mem::take(&mut layer.items)
    }

    /// Gives a dissolved layer's item vector back for reuse.
    pub(crate) fn recycle(&mut self, index: usize, mut items: Vec<Item>) {
        items.clear();
        self.layers[index].items = items;
    }
}

/// The unit square mapped onto `rect` by `transform`.
pub(crate) fn unit_to(rect: Rect, transform: Affine) -> Affine {
    transform
        * Affine::translate((rect.x0, rect.y0))
        * Affine::scale_non_uniform(rect.width(), rect.height())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn layer_item(index: usize) -> Item {
        Item::Layer {
            index,
            bounds: Rect::new(0.0, 0.0, 1.0, 1.0),
            opacity: 1.0,
        }
    }

    #[test]
    fn reset_keeps_layers_for_reuse() {
        let mut frame = Frame::default();
        let index = frame.add_layer([4, 4], [0.0; 4]);
        frame.layer_mut(index).items.push(Item::Scissor(None));
        frame.reset();
        assert!(frame.layers().is_empty());
        let again = frame.add_layer([2, 2], [1.0; 4]);
        assert_eq!(again, 0);
        assert!(frame.layers()[0].items.is_empty());
        assert_eq!(frame.layers()[0].size, [2, 2]);
    }

    #[test]
    fn a_dissolved_layer_is_empty_and_zero_sized() {
        let mut frame = Frame::default();
        frame.add_layer([8, 8], [0.0; 4]);
        let child = frame.add_layer([4, 4], [0.0; 4]);
        frame.layer_mut(child).items.push(layer_item(0));
        let items = frame.dissolve(child);
        assert_eq!(items, [layer_item(0)]);
        assert_eq!(frame.layers()[child].size, [0, 0]);
        frame.recycle(child, items);
        assert!(frame.layers()[child].items.is_empty());
    }

    #[test]
    fn fading_scales_drawable_items_only() {
        let mut item = layer_item(0);
        item.fade(0.5);
        assert_eq!(
            item,
            Item::Layer {
                index: 0,
                bounds: Rect::new(0.0, 0.0, 1.0, 1.0),
                opacity: 0.5
            }
        );
        assert!(!Item::Scissor(None).is_drawable());
    }

    #[test]
    fn the_unit_square_maps_onto_the_rectangle() {
        let map = unit_to(Rect::new(10.0, 20.0, 30.0, 60.0), Affine::scale(2.0));
        assert_eq!(
            map * chromavel_core::Point::new(0.0, 0.0),
            chromavel_core::Point::new(20.0, 40.0)
        );
        assert_eq!(
            map * chromavel_core::Point::new(1.0, 1.0),
            chromavel_core::Point::new(60.0, 120.0)
        );
    }
}
