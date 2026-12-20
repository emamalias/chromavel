//! Chromavel GPU renderer (ADR-003): the compositor of SPEC-RND-001.
//!
//! The renderer draws a document's pages to a surface or an offscreen image. It reads
//! the document and never changes it. `wgpu` is re-exported so that hosts create surfaces
//! with the same version the renderer uses.

#![forbid(unsafe_code)]
#![warn(missing_docs)]

pub mod adjust;
mod assets;
mod atlas;
mod cache;
mod content;
mod error;
mod frame;
mod gpu;
#[cfg(all(test, not(target_arch = "wasm32")))]
mod gpu_tests;
mod icon;
#[cfg(all(test, not(target_arch = "wasm32")))]
mod image_tests;
mod invalidation;
pub mod overlay;
mod pipeline;
pub mod raster;
mod readback;
mod renderer;
mod scene;
#[cfg(test)]
mod shader_tests;
mod swatch;
mod targets;
mod text;
mod texture;
mod vector;
#[cfg(all(test, not(target_arch = "wasm32")))]
mod vector_tests;

pub use assets::{AssetImage, AssetTexture};
/// The text crate, whose [`Typesetter`](chromavel_text::Typesetter) a
/// [`RenderRequest`] carries.
pub use chromavel_text;
pub use content::{
    Content, ContentKey, ContentProducer, IMAGE_PLACEHOLDER, ImageProducer, NodeKindTag,
    ProduceContext, ProduceRequest, ProduceResult, ScaleBucket,
};
pub use error::RenderError;
pub use gpu::{AdapterPreference, BackendPreference, GpuInfo, create_instance};
pub use overlay::{OverlayItem, OverlayList};
pub use readback::{Image, PendingReadback};
pub use renderer::{MemoryStats, RenderStats, RenderTarget, Renderer, RendererConfig};
pub use scene::{
    ExportArea, FrameOutcome, NO_NODES, PixelRect, RenderMode, RenderRequest, Viewport,
    export_output_size,
};
pub use swatch::premultiplied_rgba8;
pub use text::TextProducer;
pub use texture::TextureHandle;
pub use vector::VectorProducer;
pub use wgpu;
