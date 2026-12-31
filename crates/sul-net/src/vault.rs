//! Where the owner's keys lie while SUL is closed.

/// A safe place for one key of the kind `K`. The real one is Windows' own; the tests make one up.
pub trait Vault<K>: Send + Sync {
    fn read(&self) -> Result<Option<K>, Locked>;
    /// In place of the one that was there.
    fn write(&self, key: &K) -> Result<(), Locked>;
    /// Nothing is wrong when there was none.
    fn remove(&self) -> Result<(), Locked>;
}

/// Why the safe place did not do it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum Locked {
    #[error("Windows did not let SUL at its safe place for keys (it says {0})")]
    Windows(u32),
    #[error("a key can be kept only on Windows")]
    NotHere,
}
