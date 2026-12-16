//! Asset stores (SPEC-AST-001 FR-2, FR-3): bytes by their hash, on the host's
//! side. Native hosts use [`AssetStore`] from their jobs; the browser's store
//! in the Origin Private File System is its TypeScript twin and passes the
//! same cases ([`conformance`]).

use std::collections::BTreeMap;
use std::fmt;

use chromavel_core::AssetHash;

/// Why a store operation failed; reported as `asset.storage_failed`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StoreError(pub String);

impl StoreError {
    /// The error code of SPEC-AST-001.
    pub const CODE: &'static str = "asset.storage_failed";
}

impl fmt::Display for StoreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", Self::CODE, self.0)
    }
}

impl std::error::Error for StoreError {}

/// Asset bytes by hash. The caller computes the hash; putting bytes under a
/// hash that is already stored keeps the stored copy (FR-3).
pub trait AssetStore: fmt::Debug {
    /// Stores `bytes` under `hash`, unless it is already stored.
    ///
    /// # Errors
    ///
    /// When the bytes cannot be written, for example over a quota.
    fn put(&mut self, hash: AssetHash, bytes: &[u8]) -> Result<(), StoreError>;
    /// The bytes stored under `hash`.
    ///
    /// # Errors
    ///
    /// When the store cannot be read.
    fn get(&self, hash: AssetHash) -> Result<Option<Vec<u8>>, StoreError>;
    /// Whether `hash` is stored.
    ///
    /// # Errors
    ///
    /// When the store cannot be read.
    fn contains(&self, hash: AssetHash) -> Result<bool, StoreError>;
    /// Removes `hash`; removing what is not stored succeeds.
    ///
    /// # Errors
    ///
    /// When the store cannot be written.
    fn delete(&mut self, hash: AssetHash) -> Result<(), StoreError>;
    /// Every stored hash, in ascending order.
    ///
    /// # Errors
    ///
    /// When the store cannot be read.
    fn list(&self) -> Result<Vec<AssetHash>, StoreError>;
}

/// A store in memory: tests and command scripts.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MemoryStore {
    assets: BTreeMap<AssetHash, Vec<u8>>,
    /// Puts fail beyond this many stored bytes: tests of `asset.storage_failed`.
    quota: Option<u64>,
}

impl MemoryStore {
    /// An empty store without a quota.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// An empty store whose puts fail once it would hold more than `bytes`.
    #[must_use]
    pub fn with_quota(bytes: u64) -> Self {
        Self {
            quota: Some(bytes),
            ..Self::default()
        }
    }

    /// Bytes stored.
    #[must_use]
    pub fn bytes(&self) -> u64 {
        self.assets.values().map(|bytes| bytes.len() as u64).sum()
    }
}

impl AssetStore for MemoryStore {
    fn put(&mut self, hash: AssetHash, bytes: &[u8]) -> Result<(), StoreError> {
        if self.assets.contains_key(&hash) {
            return Ok(());
        }
        if let Some(quota) = self.quota
            && self.bytes() + bytes.len() as u64 > quota
        {
            return Err(StoreError(format!("quota of {quota} bytes exceeded")));
        }
        self.assets.insert(hash, bytes.to_vec());
        Ok(())
    }

    fn get(&self, hash: AssetHash) -> Result<Option<Vec<u8>>, StoreError> {
        Ok(self.assets.get(&hash).cloned())
    }

    fn contains(&self, hash: AssetHash) -> Result<bool, StoreError> {
        Ok(self.assets.contains_key(&hash))
    }

    fn delete(&mut self, hash: AssetHash) -> Result<(), StoreError> {
        self.assets.remove(&hash);
        Ok(())
    }

    fn list(&self) -> Result<Vec<AssetHash>, StoreError> {
        Ok(self.assets.keys().copied().collect())
    }
}

/// The store conformance cases of SPEC-AST-001 T-12, for every native store;
/// `packages/engine-client` runs the same cases against the browser's store.
pub mod conformance {
    use super::{AssetHash, AssetStore, StoreError};

    fn hash(byte: u8) -> AssetHash {
        AssetHash::from_bytes([byte; 32])
    }

    /// Runs every case on `store`, which must start empty.
    ///
    /// # Errors
    ///
    /// The first case that fails, by name; or a store error.
    pub fn run(store: &mut dyn AssetStore) -> Result<(), String> {
        let check = |ok: bool, case: &str| if ok { Ok(()) } else { Err(case.to_owned()) };
        let error = |e: StoreError| e.to_string();
        check(store.list().map_err(error)?.is_empty(), "starts empty")?;
        check(
            store.get(hash(1)).map_err(error)?.is_none(),
            "get of a missing hash",
        )?;
        check(
            !store.contains(hash(1)).map_err(error)?,
            "contains of a missing hash",
        )?;
        store.put(hash(1), b"first").map_err(error)?;
        check(
            store.get(hash(1)).map_err(error)?.as_deref() == Some(&b"first"[..]),
            "get returns what was put",
        )?;
        check(
            store.contains(hash(1)).map_err(error)?,
            "contains after put",
        )?;
        // Idempotent: the second put of a stored hash keeps one copy (FR-3).
        store.put(hash(1), b"first").map_err(error)?;
        check(
            store.list().map_err(error)? == [hash(1)],
            "put twice stores one copy",
        )?;
        store.put(hash(3), b"").map_err(error)?;
        store.put(hash(2), &[0, 255, 7]).map_err(error)?;
        check(
            store.list().map_err(error)? == [hash(1), hash(2), hash(3)],
            "list is in ascending order",
        )?;
        check(
            store.get(hash(3)).map_err(error)?.as_deref() == Some(&b""[..]),
            "empty bytes round-trip",
        )?;
        check(
            store.get(hash(2)).map_err(error)?.as_deref() == Some(&[0, 255, 7][..]),
            "binary bytes round-trip",
        )?;
        store.delete(hash(1)).map_err(error)?;
        check(
            store.get(hash(1)).map_err(error)?.is_none(),
            "get after delete",
        )?;
        check(
            !store.contains(hash(1)).map_err(error)?,
            "contains after delete",
        )?;
        store.delete(hash(1)).map_err(error)?;
        check(
            store.list().map_err(error)? == [hash(2), hash(3)],
            "delete of a missing hash",
        )?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn t12_the_memory_store_conforms() {
        assert_eq!(conformance::run(&mut MemoryStore::new()), Ok(()));
    }

    #[test]
    fn puts_over_the_quota_fail_and_store_nothing() {
        let mut store = MemoryStore::with_quota(4);
        let hash = AssetHash::from_bytes([1; 32]);
        let error = store.put(hash, b"too long");
        assert!(error.is_err_and(|e| e.to_string().starts_with("asset.storage_failed")));
        assert_eq!(store.list(), Ok(vec![]));
        assert_eq!(store.put(hash, b"ok"), Ok(()));
    }
}
