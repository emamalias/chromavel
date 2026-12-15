//! Chromavel document model, ops, transactions and history.
//!
//! This crate has no I/O, GPU, clock, randomness or platform dependencies;
//! see `docs/architecture/system-overview.md#crate-dependency-rules`.

#![forbid(unsafe_code)]
#![warn(missing_docs)]

/// Links to [`Missing`].
pub fn documented() {}

#[cfg(test)]
mod tests {
    #[test]
    fn crate_is_built_as_chromavel_core() {
        assert_eq!(env!("CARGO_PKG_NAME"), "chromavel-core");
    }
}
