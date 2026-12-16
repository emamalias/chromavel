//! Pooled render targets for isolated groups (SPEC-RND-001 step 2 and section 5).
//!
//! Targets are kept by size class, each edge rounded up to a power of two of at least
//! [`MIN_CLASS`] pixels, and reused within a frame once released and across frames.
//! [`TargetPool::trim`] frees idle targets while the pool is over its share of the
//! budget.

use crate::texture::{Binding, Sampling, TextureHandle, TextureStore, Usage, texture_bytes};

/// Smallest pooled edge, so that small groups share targets.
const MIN_CLASS: u32 = 64;

struct Pooled {
    handle: TextureHandle,
    width: u32,
    height: u32,
    in_use: bool,
    /// Frame in which it was last acquired.
    last_used: u64,
}

/// The pool.
#[derive(Default)]
pub(crate) struct TargetPool {
    targets: Vec<Pooled>,
}

/// A target acquired for one layer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Acquired {
    pub(crate) handle: TextureHandle,
    /// Size of the whole texture, at least the requested size.
    pub(crate) width: u32,
    pub(crate) height: u32,
}

/// The size class of an edge, at most `max`.
fn class(edge: u32, max: u32) -> u32 {
    edge.max(MIN_CLASS)
        .checked_next_power_of_two()
        .unwrap_or(max)
        .min(max)
}

impl TargetPool {
    /// A free target of at least `width` × `height`, created if none is free. Sizes
    /// must not exceed `max_dimension`.
    #[expect(
        clippy::too_many_arguments,
        reason = "the device resources it allocates from"
    )]
    pub(crate) fn acquire(
        &mut self,
        device: &wgpu::Device,
        binding: &Binding,
        store: &mut TextureStore,
        width: u32,
        height: u32,
        max_dimension: u32,
        frame: u64,
    ) -> Acquired {
        let (class_width, class_height) =
            (class(width, max_dimension), class(height, max_dimension));
        let found = self.targets.iter_mut().find(|target| {
            !target.in_use && target.width == class_width && target.height == class_height
        });
        let target = if let Some(target) = found {
            target
        } else {
            let handle = store.create(
                device,
                binding,
                class_width,
                class_height,
                Usage::Target,
                Sampling::Linear,
            );
            self.targets.push(Pooled {
                handle,
                width: class_width,
                height: class_height,
                in_use: false,
                last_used: frame,
            });
            let last = self.targets.len() - 1;
            &mut self.targets[last]
        };
        target.in_use = true;
        target.last_used = frame;
        Acquired {
            handle: target.handle,
            width: target.width,
            height: target.height,
        }
    }

    /// Returns every target to the pool.
    pub(crate) fn release_all(&mut self) {
        for target in &mut self.targets {
            target.in_use = false;
        }
    }

    /// Bytes of all pooled targets.
    pub(crate) fn bytes(&self) -> u64 {
        self.targets
            .iter()
            .map(|target| texture_bytes(target.width, target.height))
            .sum()
    }

    /// Frees idle targets, least recently used first, until the pool holds at most
    /// `budget` bytes or only targets used in `frame` remain.
    pub(crate) fn trim(&mut self, store: &mut TextureStore, budget: u64, frame: u64) {
        let mut bytes = self.bytes();
        while bytes > budget {
            let oldest = self
                .targets
                .iter()
                .enumerate()
                .filter(|(_, target)| !target.in_use && target.last_used < frame)
                .min_by_key(|(_, target)| target.last_used)
                .map(|(index, _)| index);
            let Some(index) = oldest else {
                break;
            };
            let target = self.targets.swap_remove(index);
            bytes -= texture_bytes(target.width, target.height);
            store.free(target.handle);
        }
    }

    /// Number of pooled targets.
    pub(crate) fn len(&self) -> usize {
        self.targets.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn size_classes_are_powers_of_two_within_the_limit() {
        assert_eq!(class(1, 4096), 64);
        assert_eq!(class(64, 4096), 64);
        assert_eq!(class(65, 4096), 128);
        assert_eq!(class(3000, 4096), 4096);
        assert_eq!(class(3000, 2048), 2048);
        assert_eq!(class(u32::MAX, 8192), 8192);
    }
}
