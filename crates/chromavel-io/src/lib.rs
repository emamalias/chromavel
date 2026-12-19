//! Chromavel project files (SPEC-ENG-004): the `.chromavel` container, the
//! bytes of `document.json`, migrations and the limits on untrusted input.
//!
//! The JSON encoding itself lives with the model, in `chromavel_core::format`;
//! this crate adds what concerns bytes and archives. Nothing here touches the
//! file system: readers and writers are passed in, and entry names are never
//! used as paths.

#![forbid(unsafe_code)]
#![warn(missing_docs)]

mod clipboard;
mod container;
mod error;
mod json;
mod limits;
mod migrate;
mod report;

pub use clipboard::{
    CLIPBOARD_MAX_BYTES, CLIPBOARD_VERSION, Fragment, FragmentError, FragmentSource,
    fragment_from_json, fragment_from_json_with, fragment_to_json,
};
pub use container::{
    AssetSource, LoadedProject, MANIFEST_FORMAT, Manifest, ProjectWriter, WriteSummary,
    asset_entry_name, read_project, read_project_with, write_project,
};
pub use error::{FormatError, InvalidDocument};
pub use json::{document_from_json, document_from_json_with, document_to_json};
pub use limits::Limits;
pub use migrate::{Migration, MigrationError, Migrations};
pub use report::LoadReport;

/// The format version this build writes, and the newest it reads.
pub const FORMAT_VERSION: u32 = 1;
