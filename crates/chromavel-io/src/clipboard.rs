//! The clipboard fragment (SPEC-EDT-008 FR-2, FR-9, section 6): copied nodes
//! as a one-page `document.json` in a small envelope. The document inside is
//! written and read by the same code as a project's `document.json`, so its
//! migrations, limits, validation and preserved unknown data apply unchanged.

use chromavel_core::{Document, DocumentId, NodeId, PageId, ParentRef, document_to_value};
use serde_json::{Map, Value, json};

use crate::FORMAT_VERSION;
use crate::error::FormatError;
use crate::json::{decode, parse};
use crate::limits::Limits;
use crate::migrate::Migrations;

/// The envelope version this build writes, and the newest it reads.
pub const CLIPBOARD_VERSION: u32 = 1;

/// FR-6, FR-9: the largest fragment written or read, in bytes.
pub const CLIPBOARD_MAX_BYTES: usize = 16 * 1024 * 1024;

/// Where a fragment's nodes were copied from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FragmentSource {
    /// The source document.
    pub document: DocumentId,
    /// The page the roots were on.
    pub page: PageId,
    /// For each root, in order, its parent node; `None` when it was the page.
    pub parents: Vec<Option<NodeId>>,
}

/// Copied nodes (SPEC-EDT-008 section 6).
#[derive(Debug, Clone, PartialEq)]
pub struct Fragment {
    /// The fragment ID, new for every copy; counts repeated pastes.
    pub id: u128,
    /// Where the nodes come from.
    pub source: FragmentSource,
    /// One page whose children are the roots, each with its page transform,
    /// and the asset entries the nodes reference.
    pub document: Document,
}

impl Fragment {
    /// The roots, in order: the children of the document's one page.
    #[must_use]
    pub fn roots(&self) -> &[NodeId] {
        self.document
            .pages()
            .first()
            .map_or(&[], |&page| self.document.children(ParentRef::Page(page)))
    }
}

/// Why a fragment could not be written or read.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum FragmentError {
    /// Over [`CLIPBOARD_MAX_BYTES`].
    #[error("clipboard.too_large: {bytes} bytes, at most {CLIPBOARD_MAX_BYTES}")]
    TooLarge {
        /// The size found.
        bytes: usize,
    },
    /// The envelope or the format version is newer than this build reads.
    #[error(
        "clipboard.too_new: envelope {envelope}, format {format}; this build reads envelope \
         {CLIPBOARD_VERSION}, format {FORMAT_VERSION}"
    )]
    TooNew {
        /// The fragment's envelope version.
        envelope: u32,
        /// The fragment's format version.
        format: u32,
    },
    /// Not a fragment, or its document is rejected; the detail is not localized.
    #[error("clipboard.unreadable: {0}")]
    Unreadable(String),
}

impl FragmentError {
    /// The stable error code, such as `clipboard.too_new`.
    #[must_use]
    pub fn code(&self) -> &'static str {
        match self {
            Self::TooLarge { .. } => "clipboard.too_large",
            Self::TooNew { .. } => "clipboard.too_new",
            Self::Unreadable(_) => "clipboard.unreadable",
        }
    }
}

/// Writes `fragment` as compact JSON with its keys in a stable order.
///
/// # Errors
///
/// [`FragmentError::TooLarge`] over [`CLIPBOARD_MAX_BYTES`];
/// [`FragmentError::Unreadable`] when a value cannot be represented in JSON,
/// which a valid document always can.
pub fn fragment_to_json(fragment: &Fragment) -> Result<Vec<u8>, FragmentError> {
    let unreadable = |error: serde_json::Error| FragmentError::Unreadable(error.to_string());
    let document = document_to_value(&fragment.document).map_err(unreadable)?;
    let parents: Vec<Value> = fragment
        .source
        .parents
        .iter()
        .map(|parent| parent.map_or(Value::Null, |id| Value::String(id.to_string())))
        .collect();
    let mut value = json!({
        "chromavel_clipboard": CLIPBOARD_VERSION,
        "id": format!("{:032x}", fragment.id),
        "format_version": FORMAT_VERSION,
        "source": {
            "document": fragment.source.document.to_string(),
            "page": fragment.source.page.to_string(),
            "parents": parents,
        },
        "document": document,
    });
    value.sort_all_objects();
    let bytes = serde_json::to_vec(&value).map_err(unreadable)?;
    if bytes.len() > CLIPBOARD_MAX_BYTES {
        return Err(FragmentError::TooLarge { bytes: bytes.len() });
    }
    Ok(bytes)
}

/// Reads a fragment with the built-in migrations.
///
/// # Errors
///
/// See [`fragment_from_json_with`].
pub fn fragment_from_json(bytes: &[u8], limits: &Limits) -> Result<Fragment, FragmentError> {
    fragment_from_json_with(bytes, limits, &Migrations::builtin())
}

/// Reads a fragment: its size is checked before parsing, its envelope and
/// versions, then its `document` is migrated and read as SPEC-ENG-004 reads
/// `document.json`. Unknown members of the envelope are ignored (TR-5).
///
/// # Errors
///
/// [`FragmentError::TooLarge`], [`FragmentError::TooNew`], or
/// [`FragmentError::Unreadable`] for anything else.
pub fn fragment_from_json_with(
    bytes: &[u8],
    limits: &Limits,
    migrations: &Migrations,
) -> Result<Fragment, FragmentError> {
    if bytes.len() > CLIPBOARD_MAX_BYTES {
        return Err(FragmentError::TooLarge { bytes: bytes.len() });
    }
    // The envelope adds one level of nesting around the document.
    let value = parse(bytes, limits.max_json_depth.saturating_add(1)).map_err(unreadable)?;
    let Value::Object(mut envelope) = value else {
        return Err(bad("not an object"));
    };
    let version = |envelope: &Map<String, Value>, key: &str| {
        envelope
            .get(key)
            .and_then(Value::as_u64)
            .and_then(|value| u32::try_from(value).ok())
            .ok_or_else(|| bad(&format!("`{key}` is not a version")))
    };
    let envelope_version = version(&envelope, "chromavel_clipboard")?;
    let format = version(&envelope, "format_version")?;
    if envelope_version > CLIPBOARD_VERSION || format > FORMAT_VERSION {
        return Err(FragmentError::TooNew {
            envelope: envelope_version,
            format,
        });
    }
    let id = envelope
        .get("id")
        .and_then(Value::as_str)
        .and_then(|text| text.parse::<NodeId>().ok())
        .ok_or_else(|| bad("`id` is not an ID"))?
        .raw();
    let source = source(envelope.get("source"))?;
    let document = envelope
        .remove("document")
        .ok_or_else(|| bad("`document` is missing"))?;
    let (document, _) = decode(document, format, limits, migrations).map_err(unreadable)?;
    let fragment = Fragment {
        id,
        source,
        document,
    };
    if fragment.document.pages().len() != 1 {
        return Err(bad("the document does not have exactly one page"));
    }
    if fragment.roots().len() != fragment.source.parents.len() {
        return Err(bad("`source.parents` does not name one parent per root"));
    }
    Ok(fragment)
}

fn source(value: Option<&Value>) -> Result<FragmentSource, FragmentError> {
    let source = value
        .and_then(Value::as_object)
        .ok_or_else(|| bad("`source` is not an object"))?;
    let id = |key: &str| {
        source
            .get(key)
            .and_then(Value::as_str)
            .and_then(|text| text.parse::<NodeId>().ok())
            .map(NodeId::raw)
            .ok_or_else(|| bad(&format!("`source.{key}` is not an ID")))
    };
    let document = DocumentId::from_raw(id("document")?);
    let page = PageId::from_raw(id("page")?);
    let parents = source
        .get("parents")
        .and_then(Value::as_array)
        .ok_or_else(|| bad("`source.parents` is not an array"))?
        .iter()
        .map(|parent| match parent {
            Value::Null => Ok(None),
            Value::String(text) => text
                .parse::<NodeId>()
                .map(Some)
                .map_err(|_| bad("a parent is not an ID")),
            _ => Err(bad("a parent is not an ID")),
        })
        .collect::<Result<Vec<_>, _>>()?;
    Ok(FragmentSource {
        document,
        page,
        parents,
    })
}

fn bad(detail: &str) -> FragmentError {
    FragmentError::Unreadable(detail.to_owned())
}

#[expect(
    clippy::needless_pass_by_value,
    reason = "used as a `map_err` function, which passes the error by value"
)]
fn unreadable(error: FormatError) -> FragmentError {
    FragmentError::Unreadable(error.to_string())
}

#[cfg(test)]
mod tests;
