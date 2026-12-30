//! What SUL writes down about the owner's play, each kind in a file of its own beside the library.

use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::service::quarantine;
use crate::steam::lock;
use sul_core::fsops::{ProtectedRoots, atomic_write};
use sul_core::{Error, Result};

/// Something that is kept in a file.
#[derive(Debug)]
pub(crate) struct Kept<T> {
    path: PathBuf,
    value: Mutex<T>,
}

impl<T: Clone + Default + PartialEq + Serialize + DeserializeOwned> Kept<T> {
    /// A file that cannot be read as such is kept aside, as the library does it.
    pub fn open(path: impl Into<PathBuf>) -> Result<Self> {
        let path = path.into();
        let value = match std::fs::read(&path) {
            Ok(bytes) => serde_json::from_slice(&bytes).or_else(|error| {
                let aside = quarantine(&path)?;
                tracing::warn!(moved_to = %aside.display(), %error, "a file of SUL could not be read; kept a copy and began anew");
                Ok::<_, Error>(T::default())
            })?,
            Err(e) if e.kind() == ErrorKind::NotFound => T::default(),
            Err(e) => return Err(Error::io(&path, e)),
        };
        Ok(Self {
            path,
            value: Mutex::new(value),
        })
    }

    pub fn read<R>(&self, look: impl FnOnce(&T) -> R) -> R {
        look(&lock(&self.value))
    }

    /// Lets `work` change it, and writes it down if it did. What could not be written down is not kept either, so the next change
    /// tries again.
    pub fn change<R>(&self, work: impl FnOnce(&mut T) -> R) -> (R, Result<()>) {
        let mut kept = lock(&self.value);
        let mut new = kept.clone();
        let said = work(&mut new);
        let saved = if new == *kept {
            Ok(())
        } else {
            save(&self.path, &new)
        };
        if saved.is_ok() {
            *kept = new;
        }
        (said, saved)
    }

    /// Empty every file in which it was written down. The files stay: nothing of SUL deletes files outside the quarantine.
    pub fn forget(&self) -> Result<()> {
        let mut kept = lock(&self.value);
        let (Some(folder), Some(file)) = (self.path.parent(), self.path.file_name()) else {
            return Ok(());
        };
        let file = file.to_string_lossy();
        let inside = match std::fs::read_dir(folder) {
            Ok(inside) => inside,
            Err(e) if e.kind() == ErrorKind::NotFound => return Ok(()),
            Err(e) => return Err(Error::io(folder, e)),
        };
        for entry in inside {
            let path = entry.map_err(|e| Error::io(folder, e))?.path();
            let name = path.file_name().unwrap_or_default().to_string_lossy();
            // The one in use, and any that was kept aside because it could not be read.
            if name == file || name.starts_with(&format!("{file}.corrupt-")) {
                save(&path, &T::default())?;
            }
        }
        *kept = T::default();
        Ok(())
    }
}

fn save(path: &Path, value: &impl Serialize) -> Result<()> {
    atomic_write(&ProtectedRoots::new(), path, &serde_json::to_vec(value)?)
}
