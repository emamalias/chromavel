//! The native asset store (SPEC-AST-001 section 5): one file per asset in a
//! directory, named by its hash.

use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use chromavel_engine::assets::{AssetStore, StoreError};
use chromavel_engine::core::AssetHash;

/// Assets as files `<root>/<hash>`.
#[derive(Debug, Clone)]
pub struct DirectoryStore {
    root: PathBuf,
}

fn error(error: &std::io::Error) -> StoreError {
    StoreError(error.to_string())
}

impl DirectoryStore {
    /// A store in `root`, created if missing.
    ///
    /// # Errors
    ///
    /// When the directory cannot be created.
    pub fn open(root: impl Into<PathBuf>) -> Result<Self, StoreError> {
        let root = root.into();
        fs::create_dir_all(&root).map_err(|e| error(&e))?;
        Ok(Self { root })
    }

    /// The directory.
    #[must_use]
    pub fn root(&self) -> &Path {
        &self.root
    }

    fn path(&self, hash: AssetHash) -> PathBuf {
        self.root.join(hash.to_string())
    }
}

impl AssetStore for DirectoryStore {
    fn put(&mut self, hash: AssetHash, bytes: &[u8]) -> Result<(), StoreError> {
        let path = self.path(hash);
        if path.exists() {
            return Ok(());
        }
        // Written beside, then renamed, so a reader never sees a partial file.
        let partial = self.root.join(format!("{hash}.partial"));
        fs::write(&partial, bytes).map_err(|e| error(&e))?;
        fs::rename(&partial, &path).map_err(|e| error(&e))
    }

    fn get(&self, hash: AssetHash) -> Result<Option<Vec<u8>>, StoreError> {
        match fs::read(self.path(hash)) {
            Ok(bytes) => Ok(Some(bytes)),
            Err(e) if e.kind() == ErrorKind::NotFound => Ok(None),
            Err(e) => Err(error(&e)),
        }
    }

    fn contains(&self, hash: AssetHash) -> Result<bool, StoreError> {
        self.path(hash).try_exists().map_err(|e| error(&e))
    }

    fn delete(&mut self, hash: AssetHash) -> Result<(), StoreError> {
        match fs::remove_file(self.path(hash)) {
            Err(e) if e.kind() != ErrorKind::NotFound => Err(error(&e)),
            _ => Ok(()),
        }
    }

    fn list(&self) -> Result<Vec<AssetHash>, StoreError> {
        let mut hashes = Vec::new();
        for entry in fs::read_dir(&self.root).map_err(|e| error(&e))? {
            let entry = entry.map_err(|e| error(&e))?;
            // Other files, such as partial writes, are not assets.
            if let Some(hash) = entry
                .file_name()
                .to_str()
                .and_then(|name| name.parse().ok())
            {
                hashes.push(hash);
            }
        }
        hashes.sort_unstable();
        Ok(hashes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chromavel_engine::assets::conformance;

    #[test]
    fn t12_the_directory_store_conforms() {
        let root = std::env::temp_dir().join(format!("chromavel-store-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let mut store = DirectoryStore::open(&root).unwrap();
        fs::write(root.join("notes.txt"), b"not an asset").unwrap();
        assert_eq!(conformance::run(&mut store), Ok(()));
        let _ = fs::remove_dir_all(&root);
    }
}
