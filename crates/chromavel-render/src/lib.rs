//! Chromavel GPU renderer (ADR-003).
//!
//! In M1.4 this crate holds only the rendering [`spike`]. The compositor, content
//! caches and overlay of M2.4 (SPEC-RND-001) follow. `wgpu` is re-exported so that
//! hosts create surfaces with the same version the renderer uses.

#![forbid(unsafe_code)]
#![warn(missing_docs)]

pub mod spike;

pub use wgpu;
