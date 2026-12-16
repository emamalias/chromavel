//! Chromavel text (SPEC-TYP-001): fonts, shaping and layout.
//!
//! For now the crate holds the OQ-03 text-stack spike (T-0050), behind the
//! `text-spike` feature; the font registry and layout follow in T-0051.

#[cfg(feature = "text-spike")]
pub mod spike;
