//! Small values kept on the device across launches: a keyring entry on Apple and desktop, a file
//! in Android private storage. Each store names its value with a `Key` and keeps only its own
//! encoding.

/// Where one value lives. Both names are what existing installs hold, so changing either forgets
/// the stored value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Key {
    /// The keyring entry's user name on Apple and desktop, under the session's service.
    pub(crate) keyring: &'static str,
    /// The file's name in Android private storage. No two stores share a name up to its
    /// extension: a save writes its second file there.
    pub(crate) file: &'static str,
}

// Apple / desktop: OS store via keyring (same service as the session).
#[cfg(not(target_os = "android"))]
mod platform {
    use super::Key;
    use crate::outbound::keyring_entry::{self, Entry};

    const SERVICE: &str = concat!(env!("CARGO_PKG_NAME"), "-service");

    fn entry(key: Key) -> Result<Entry, keyring_core::Error> {
        keyring_entry::entry(SERVICE, key.keyring)
    }

    pub(super) fn save(key: Key, bytes: &[u8]) -> anyhow::Result<()> {
        entry(key)?.set_secret(bytes)?;
        Ok(())
    }

    pub(super) fn load(key: Key) -> anyhow::Result<Option<Vec<u8>>> {
        match entry(key)?.get_secret() {
            Err(keyring_core::Error::NoEntry) => Ok(None),
            Err(e) => Err(e.into()),
            Ok(bytes) => Ok(Some(bytes)),
        }
    }

    pub(super) fn delete(key: Key) -> anyhow::Result<()> {
        match entry(key)?.delete_credential() {
            Ok(()) | Err(keyring_core::Error::NoEntry) => Ok(()),
            Err(e) => Err(e.into()),
        }
    }
}

// Android: a file in the app's private internal storage.
#[cfg(target_os = "android")]
mod platform {
    use std::io::ErrorKind;
    use std::path::PathBuf;

    use super::Key;
    use crate::outbound::{android_fs, replace_file};

    fn path(key: Key) -> anyhow::Result<PathBuf> {
        Ok(android_fs::files_dir()?.join(key.file))
    }

    pub(super) fn save(key: Key, bytes: &[u8]) -> anyhow::Result<()> {
        replace_file::replace(&path(key)?, bytes)?;
        Ok(())
    }

    pub(super) fn load(key: Key) -> anyhow::Result<Option<Vec<u8>>> {
        match std::fs::read(path(key)?) {
            Err(e) if e.kind() == ErrorKind::NotFound => Ok(None),
            Err(e) => Err(e.into()),
            Ok(bytes) => Ok(Some(bytes)),
        }
    }

    pub(super) fn delete(key: Key) -> anyhow::Result<()> {
        match std::fs::remove_file(path(key)?) {
            Err(e) if e.kind() != ErrorKind::NotFound => Err(e.into()),
            Ok(()) | Err(_) => Ok(()),
        }
    }
}

/// Stores `bytes` under `key`, replacing what was there.
///
/// # Errors
///
/// Fails when the keyring or the file can't be written.
pub(crate) fn save(key: Key, bytes: &[u8]) -> anyhow::Result<()> {
    platform::save(key, bytes)
}

/// The bytes under `key`, or `None` when nothing is stored there.
///
/// # Errors
///
/// Fails when the keyring or the file can't be read.
pub(crate) fn load(key: Key) -> anyhow::Result<Option<Vec<u8>>> {
    platform::load(key)
}

/// Forgets what `key` holds; nothing stored is not an error.
///
/// # Errors
///
/// Fails when the keyring entry or the file can't be removed.
pub(crate) fn delete(key: Key) -> anyhow::Result<()> {
    platform::delete(key)
}
