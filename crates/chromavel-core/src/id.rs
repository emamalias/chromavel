//! Identifiers of documents, pages and nodes, and the injected source of new ones.
//!
//! Every identifier is a 128-bit value generated without coordination and never
//! derived from position or creation order (SPEC-ENG-001 FR-5, SPEC-COL-001 FR-1).
//! Its text form is exactly 32 lowercase hexadecimal characters.

use std::fmt;
use std::str::FromStr;

/// Number of characters in the text form of an identifier.
const TEXT_LEN: usize = 32;

/// Source of new 128-bit identifiers.
///
/// `chromavel-core` has no randomness of its own (SPEC-ENG-001 TR-1): production
/// code passes a generator seeded from the host's random source, and tests pass
/// [`SequentialIds`].
pub trait IdGenerator {
    /// Returns a value that this generator has not returned before.
    fn next_id(&mut self) -> u128;
}

/// Deterministic [`IdGenerator`] for tests: returns 1, 2, 3 and so on.
///
/// Never use it for documents that leave the process: its values collide across
/// generators.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SequentialIds {
    last: u128,
}

impl SequentialIds {
    /// A generator whose first value is 1.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }
}

impl IdGenerator for SequentialIds {
    fn next_id(&mut self) -> u128 {
        self.last = self.last.wrapping_add(1);
        self.last
    }
}

/// The text form of an identifier was not 32 lowercase hexadecimal characters.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("identifier must be {TEXT_LEN} lowercase hexadecimal characters")]
pub struct ParseIdError;

/// Parses the text form shared by all identifier types.
fn parse_hex(text: &str) -> Result<u128, ParseIdError> {
    let valid = text.len() == TEXT_LEN
        && text
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b));
    if !valid {
        return Err(ParseIdError);
    }
    u128::from_str_radix(text, 16).map_err(|_| ParseIdError)
}

macro_rules! define_id {
    ($(#[$meta:meta])* $name:ident) => {
        $(#[$meta])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
        #[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(as = "String"))]
        pub struct $name(u128);

        impl $name {
            /// Draws a new identifier from `ids`.
            pub fn generate(ids: &mut dyn IdGenerator) -> Self {
                Self(ids.next_id())
            }

            /// The identifier with this raw value, for example one read from a file.
            #[must_use]
            pub const fn from_raw(raw: u128) -> Self {
                Self(raw)
            }

            /// The raw 128-bit value.
            #[must_use]
            pub const fn raw(self) -> u128 {
                self.0
            }
        }

        impl fmt::Display for $name {
            /// Writes 32 lowercase hexadecimal characters.
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                write!(f, "{:032x}", self.0)
            }
        }

        #[cfg(feature = "schema")]
        impl schemars::JsonSchema for $name {
            fn schema_name() -> std::borrow::Cow<'static, str> {
                stringify!($name).into()
            }

            fn json_schema(_: &mut schemars::SchemaGenerator) -> schemars::Schema {
                schemars::json_schema!({ "type": "string", "pattern": "^[0-9a-f]{32}$" })
            }
        }

        impl serde::Serialize for $name {
            /// As 32 lowercase hexadecimal characters.
            fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
                s.collect_str(self)
            }
        }

        impl<'de> serde::Deserialize<'de> for $name {
            fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
                let text = String::deserialize(d)?;
                text.parse().map_err(serde::de::Error::custom)
            }
        }

        impl FromStr for $name {
            type Err = ParseIdError;

            /// Accepts exactly 32 lowercase hexadecimal characters.
            fn from_str(text: &str) -> Result<Self, Self::Err> {
                parse_hex(text).map(Self)
            }
        }
    };
}

define_id!(
    /// Identifies a node. Unique within a document and never reused.
    NodeId
);
define_id!(
    /// Identifies a page. Unique within a document and never reused.
    PageId
);
define_id!(
    /// Identifies a document.
    DocumentId
);
define_id!(
    /// Identifies a transaction (SPEC-COL-001 section 6).
    TransactionId
);
define_id!(
    /// Identifies a user identity; in the MVP always the local user.
    ActorId
);
define_id!(
    /// Identifies an open editor instance.
    SessionId
);
define_id!(
    /// Identifies an AI task whose result a transaction applies.
    TaskId
);
define_id!(
    /// Identifies a guide. Unique within a document and never reused
    /// (SPEC-EDT-011 FR-16).
    GuideId
);

#[cfg(test)]
mod tests {
    use super::*;

    // SPEC-ENG-001 T-9 (SPEC-COL-001 T-1): text form and round trip.
    #[test]
    fn t9_display_is_32_lowercase_hex_and_round_trips() {
        let id = NodeId::from_raw(0x0f3c_9a1e_5b7d_4c2a_9e8f_7a6b_5c4d_3e2f);
        let text = id.to_string();
        assert_eq!(text, "0f3c9a1e5b7d4c2a9e8f7a6b5c4d3e2f");
        assert_eq!(text.parse::<NodeId>(), Ok(id));

        for raw in [0, 1, u128::MAX] {
            let page = PageId::from_raw(raw);
            assert_eq!(page.to_string().len(), 32);
            assert_eq!(page.to_string().parse::<PageId>(), Ok(page));
        }
        assert_eq!(DocumentId::from_raw(1).to_string(), format!("{:0>32}", "1"));
    }

    #[test]
    fn t9_malformed_ids_are_rejected() {
        for text in [
            "",
            "0f3c9a1e5b7d4c2a9e8f7a6b5c4d3e2",   // 31 characters
            "0f3c9a1e5b7d4c2a9e8f7a6b5c4d3e2f0", // 33 characters
            "0F3C9A1E5B7D4C2A9E8F7A6B5C4D3E2F",  // uppercase
            "0f3c9a1e5b7d4c2a9e8f7a6b5c4d3e2g",  // not hexadecimal
            "+f3c9a1e5b7d4c2a9e8f7a6b5c4d3e2f",  // sign accepted by from_str_radix
            "0f3c9a1e5b7d4c2a9e8f7a6b5c4d3eé",   // 32 bytes with a multi-byte character
        ] {
            assert_eq!(text.parse::<NodeId>(), Err(ParseIdError), "{text:?}");
        }
    }

    #[test]
    fn t9_sequential_generator_starts_at_one_and_never_repeats() {
        let mut ids = SequentialIds::new();
        let a = NodeId::generate(&mut ids);
        let b = PageId::generate(&mut ids);
        let c = NodeId::generate(&mut ids);
        assert_eq!((a.raw(), b.raw(), c.raw()), (1, 2, 3));
    }
}
