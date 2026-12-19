//! The bytes of `document.json`.

use chromavel_core::{DecodeError, Document, document_from_value, document_to_value};
use serde::Deserialize;
use serde_json::Value;

use crate::FORMAT_VERSION;
use crate::error::{FormatError, InvalidDocument};
use crate::limits::Limits;
use crate::migrate::Migrations;
use crate::report::LoadReport;

/// Writes `doc` as `document.json`: keys sorted, defaults omitted, indented
/// with two spaces (SPEC-ENG-004 section 6).
///
/// # Errors
///
/// When a value cannot be represented in JSON; a document that satisfies its
/// invariants always can.
pub fn document_to_json(doc: &Document) -> Result<Vec<u8>, serde_json::Error> {
    let mut value = document_to_value(doc)?;
    // Sorted already, unless a dependency turns on `preserve_order`.
    value.sort_all_objects();
    serde_json::to_vec_pretty(&value)
}

/// Reads `document.json` of format `version` with the built-in migrations.
///
/// # Errors
///
/// See [`document_from_json_with`].
pub fn document_from_json(
    bytes: &[u8],
    version: u32,
    limits: &Limits,
) -> Result<(Document, LoadReport), FormatError> {
    document_from_json_with(bytes, version, limits, &Migrations::builtin())
}

/// Reads `document.json` of format `version`: checks its size and nesting,
/// parses it, migrates it to the current version, then reads and validates
/// the document.
///
/// # Errors
///
/// `format.too_new`, `format.limit_exceeded`, `format.corrupt` (not JSON),
/// `format.migration_failed` or `format.invalid_document`.
pub fn document_from_json_with(
    bytes: &[u8],
    version: u32,
    limits: &Limits,
    migrations: &Migrations,
) -> Result<(Document, LoadReport), FormatError> {
    if version > FORMAT_VERSION {
        return Err(FormatError::TooNew {
            file: version,
            supported: FORMAT_VERSION,
        });
    }
    if bytes.len() as u64 > limits.max_document_bytes {
        return Err(FormatError::LimitExceeded {
            limit: "max_document_bytes",
            max: limits.max_document_bytes,
        });
    }
    let value = parse(bytes, limits.max_json_depth)?;
    decode(value, version, limits, migrations)
}

/// Migrates the parsed value of `document.json` of format `version` to the
/// current version, then reads and validates the document; shared with the
/// clipboard fragment, whose `document` member is such a value.
pub(crate) fn decode(
    mut value: Value,
    version: u32,
    limits: &Limits,
    migrations: &Migrations,
) -> Result<(Document, LoadReport), FormatError> {
    let applied = migrations.run(&mut value, version)?;
    let decoded = document_from_value(value, &limits.document).map_err(|error| {
        FormatError::InvalidDocument(match error {
            DecodeError::Schema(error) => InvalidDocument::Schema(error),
            DecodeError::Invalid(error) => InvalidDocument::Violations(error.violations().to_vec()),
        })
    })?;
    let report = LoadReport::new(version, applied, decoded.report);
    Ok((decoded.document, report))
}

/// Parses JSON whose nesting is at most `max_depth`, checked before parsing
/// so that the parser's recursion stays bounded.
pub(crate) fn parse(bytes: &[u8], max_depth: usize) -> Result<Value, FormatError> {
    if depth(bytes) > max_depth {
        return Err(FormatError::LimitExceeded {
            limit: "max_json_depth",
            max: max_depth as u64,
        });
    }
    let mut deserializer = serde_json::Deserializer::from_slice(bytes);
    // Bounded by the check above instead of `serde_json`'s fixed 128.
    deserializer.disable_recursion_limit();
    let value = Value::deserialize(&mut deserializer)
        .and_then(|value| deserializer.end().map(|()| value))
        .map_err(|error| FormatError::Corrupt(format!("document.json: {error}")))?;
    Ok(value)
}

/// The deepest nesting of arrays and objects in `bytes`, skipping strings;
/// not a validation of the JSON.
pub(crate) fn depth(bytes: &[u8]) -> usize {
    let (mut depth, mut deepest) = (0usize, 0usize);
    let (mut in_string, mut escaped) = (false, false);
    for &byte in bytes {
        if in_string {
            match byte {
                _ if escaped => escaped = false,
                b'\\' => escaped = true,
                b'"' => in_string = false,
                _ => {}
            }
            continue;
        }
        match byte {
            b'"' => in_string = true,
            b'[' | b'{' => {
                depth += 1;
                deepest = deepest.max(depth);
            }
            b']' | b'}' => depth = depth.saturating_sub(1),
            _ => {}
        }
    }
    deepest
}

#[cfg(test)]
mod tests;
