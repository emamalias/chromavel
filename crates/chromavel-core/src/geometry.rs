//! Geometry primitives of the document model.
//!
//! These are `kurbo`'s types, re-exported so that the whole engine shares one
//! definition (SPEC-ENG-001 section 6). Units are document pixels in `f64`;
//! X points right and Y down. An [`Affine`]'s coefficients `[a, b, c, d, e, f]`
//! are the column-major order used by the project file format.

pub use kurbo::{Affine, BezPath, PathEl, Point, Rect, Size, Vec2};
