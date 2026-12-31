//! A file replaced whole, so a write that fails leaves the old one.

use std::fs;
use std::io::{self, Write};
use std::path::Path;

/// Writes `bytes` to a second file beside `path`, its name ending in `.next`, then moves that
/// into place. Two paths that differ only by extension would share the second file.
///
/// # Errors
///
/// Fails when the second file can't be written or moved; the old one is left as it was.
pub(crate) fn replace(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let next = path.with_extension("next");
    let written = fs::File::create(&next).and_then(|mut file| {
        file.write_all(bytes)?;
        file.sync_all()
    });
    let placed = written.and_then(|()| fs::rename(&next, path));
    if placed.is_err() {
        // A full disk gets the room back; the write's own error is the one to report.
        let _ = fs::remove_file(&next);
    }
    placed
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_failed_write_keeps_the_old_file() {
        let dir = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
        let path = dir.join("theme.json");
        // A folder where the second file goes makes its write fail.
        fs::create_dir_all(dir.join("theme.next")).unwrap();
        fs::write(&path, b"old").unwrap();
        assert!(replace(&path, b"new").is_err());
        assert_eq!(fs::read(&path).unwrap(), b"old");
        fs::remove_dir(dir.join("theme.next")).unwrap();
        replace(&path, b"new").unwrap();
        assert_eq!(fs::read(&path).unwrap(), b"new");
        assert!(!dir.join("theme.next").exists());
        fs::remove_file(&path).unwrap();
        fs::remove_dir(&dir).unwrap();
    }
}
