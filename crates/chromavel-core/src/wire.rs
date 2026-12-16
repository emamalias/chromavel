//! The op format: how ops and transactions serialize (SPEC-ENG-002 FR-13,
//! section 6 "Op format"; SPEC-COL-001 FR-3).
//!
//! The model types derive `serde` traits with the attributes of the encoding
//! rules of SPEC-ENG-004; this module holds the helpers they share and the
//! transaction envelope, which carries [`OP_FORMAT_VERSION`].

use serde::de::Error as _;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::document::Revision;
use crate::extension::Value;
use crate::geometry::{Affine, Size};
use crate::id::TransactionId;
use crate::op::Op;
use crate::patch::ExtensionsPatch;
use crate::transaction::{Label, Origin, Transaction};

/// Version of the op format that [`Transaction`] writes and reads. A
/// transaction with another version does not deserialize.
pub const OP_FORMAT_VERSION: u32 = 1;

/// Sizes as `[width, height]`.
pub(crate) mod size {
    use super::{Deserialize, Deserializer, Serialize, Serializer, Size};

    pub(crate) fn serialize<S: Serializer>(size: &Size, s: S) -> Result<S::Ok, S::Error> {
        [size.width, size.height].serialize(s)
    }

    pub(crate) fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Size, D::Error> {
        let [width, height] = <[f64; 2]>::deserialize(d)?;
        Ok(Size::new(width, height))
    }
}

/// Optional sizes as `[width, height]`; absent when `None`.
pub(crate) mod opt_size {
    use super::{Deserialize, Deserializer, Serialize, Serializer, Size};

    #[expect(clippy::ref_option, reason = "the signature serde's `with` expects")]
    pub(crate) fn serialize<S: Serializer>(size: &Option<Size>, s: S) -> Result<S::Ok, S::Error> {
        size.map(|size| [size.width, size.height]).serialize(s)
    }

    pub(crate) fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Option<Size>, D::Error> {
        Ok(Option::<[f64; 2]>::deserialize(d)?.map(|[width, height]| Size::new(width, height)))
    }
}

/// Transforms as `[a, b, c, d, e, f]`.
pub(crate) mod affine {
    use super::{Affine, Deserialize, Deserializer, Serialize, Serializer};

    pub(crate) fn serialize<S: Serializer>(affine: &Affine, s: S) -> Result<S::Ok, S::Error> {
        affine.as_coeffs().serialize(s)
    }

    pub(crate) fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Affine, D::Error> {
        Ok(Affine::new(<[f64; 6]>::deserialize(d)?))
    }
}

/// Optional transforms as `[a, b, c, d, e, f]`; absent when `None`.
pub(crate) mod opt_affine {
    use super::{Affine, Deserialize, Deserializer, Serialize, Serializer};

    #[expect(clippy::ref_option, reason = "the signature serde's `with` expects")]
    pub(crate) fn serialize<S: Serializer>(
        affine: &Option<Affine>,
        s: S,
    ) -> Result<S::Ok, S::Error> {
        affine.map(Affine::as_coeffs).serialize(s)
    }

    pub(crate) fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Option<Affine>, D::Error> {
        Ok(Option::<[f64; 6]>::deserialize(d)?.map(Affine::new))
    }
}

/// Text ranges as `[start, end]`.
pub(crate) mod range {
    use std::ops::Range;

    use super::{Deserialize, Deserializer, Serialize, Serializer};

    pub(crate) fn serialize<S: Serializer>(range: &Range<usize>, s: S) -> Result<S::Ok, S::Error> {
        [range.start, range.end].serialize(s)
    }

    pub(crate) fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Range<usize>, D::Error> {
        let [start, end] = <[usize; 2]>::deserialize(d)?;
        Ok(start..end)
    }
}

/// Extension edits as `[{ "namespace": …, "value": … }]`; an edit without
/// `value` removes the namespace, so that setting JSON `null` stays distinct.
pub(crate) mod extension_edits {
    use super::{
        Deserialize, Deserializer, ExtensionsPatch, Serialize, Serializer, Value, present,
    };

    #[derive(Serialize, Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Edit {
        namespace: String,
        #[serde(
            default,
            deserialize_with = "present",
            skip_serializing_if = "Option::is_none"
        )]
        value: Option<Value>,
    }

    pub(crate) fn serialize<S: Serializer>(
        edits: &ExtensionsPatch,
        s: S,
    ) -> Result<S::Ok, S::Error> {
        s.collect_seq(edits.iter().map(|(namespace, value)| Edit {
            namespace: namespace.clone(),
            value: value.clone(),
        }))
    }

    pub(crate) fn deserialize<'de, D: Deserializer<'de>>(
        d: D,
    ) -> Result<ExtensionsPatch, D::Error> {
        Ok(Vec::<Edit>::deserialize(d)?
            .into_iter()
            .map(|edit| (edit.namespace, edit.value))
            .collect())
    }
}

/// A member that is present, even as `null`, is `Some`; with
/// `#[serde(default)]`, an absent one is `None`.
pub(crate) fn present<'de, D, T>(d: D) -> Result<Option<T>, D::Error>
where
    D: Deserializer<'de>,
    T: Deserialize<'de>,
{
    T::deserialize(d).map(Some)
}

/// `Some(None)` for a member that is `null`, `Some(Some(_))` for a value and,
/// with `#[serde(default)]`, `None` when absent: "clear", "set" and
/// "unchanged" for an optional property in a patch.
pub(crate) fn double<'de, D, T>(d: D) -> Result<Option<Option<T>>, D::Error>
where
    D: Deserializer<'de>,
    T: Deserialize<'de>,
{
    Option::<T>::deserialize(d).map(Some)
}

pub(crate) const fn identity() -> Affine {
    Affine::IDENTITY
}

pub(crate) fn is_identity(affine: &Affine) -> bool {
    *affine == Affine::IDENTITY
}

/// An `f32` as the `f64` with the same shortest decimal form, so that it is
/// written with the digits of the `f32` (SPEC-ENG-004 TR-6) also through a
/// `serde_json::Value`, which widens `f32` exactly and would print the
/// widened value's longer digits. Reading the digits back as `f32` gives the
/// same value.
pub(crate) fn shortest(value: f32) -> f64 {
    if !value.is_finite() {
        return f64::from(value);
    }
    value.to_string().parse().unwrap_or(f64::from(value))
}

/// Writes an `f32` with its shortest digits; see [`shortest`].
#[expect(
    clippy::trivially_copy_pass_by_ref,
    reason = "serde passes a reference"
)]
pub(crate) fn shortest_f32<S: Serializer>(value: &f32, s: S) -> Result<S::Ok, S::Error> {
    s.serialize_f64(shortest(*value))
}

pub(crate) const fn one() -> f32 {
    1.0
}

#[expect(
    clippy::trivially_copy_pass_by_ref,
    reason = "serde passes a reference"
)]
pub(crate) fn is_one(value: &f32) -> bool {
    value.to_bits() == 1.0_f32.to_bits()
}

pub(crate) const fn yes() -> bool {
    true
}

#[expect(
    clippy::trivially_copy_pass_by_ref,
    reason = "serde passes a reference"
)]
pub(crate) const fn is_true(value: &bool) -> bool {
    *value
}

#[expect(
    clippy::trivially_copy_pass_by_ref,
    reason = "serde passes a reference"
)]
pub(crate) const fn is_false(value: &bool) -> bool {
    !*value
}

pub(crate) fn is_default<T: Default + PartialEq>(value: &T) -> bool {
    *value == T::default()
}

/// A transaction as written: the format version first.
#[derive(Serialize)]
struct TransactionOut<'a> {
    format: u32,
    id: TransactionId,
    origin: &'a Origin,
    base_revision: Revision,
    label: &'a Label,
    undoable: bool,
    ops: &'a [Op],
}

/// A transaction as read.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct TransactionIn {
    format: u32,
    id: TransactionId,
    origin: Origin,
    base_revision: Revision,
    label: Label,
    undoable: bool,
    ops: Vec<Op>,
}

impl Serialize for Transaction {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        TransactionOut {
            format: OP_FORMAT_VERSION,
            id: self.id,
            origin: &self.origin,
            base_revision: self.base_revision,
            label: &self.label,
            undoable: self.undoable,
            ops: &self.ops,
        }
        .serialize(s)
    }
}

impl<'de> Deserialize<'de> for Transaction {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let tx = TransactionIn::deserialize(d)?;
        if tx.format != OP_FORMAT_VERSION {
            return Err(D::Error::custom(format_args!(
                "unsupported op format version {}",
                tx.format
            )));
        }
        Ok(Self {
            id: tx.id,
            origin: tx.origin,
            base_revision: tx.base_revision,
            ops: tx.ops,
            label: tx.label,
            undoable: tx.undoable,
        })
    }
}
