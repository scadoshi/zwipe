//! Platform credential entry, shared by `session` + `theme_store`.
//!
//! `keyring-core` holds one store per process, and this installs the platform's: the login
//! Keychain on macOS, the protected data store on iOS (the one secure store iOS has) and the
//! Credential Manager on Windows. Anywhere else has no store, so every entry fails with
//! [`Error::NoDefaultStore`] and callers go on as if nothing was saved.
//!
//! Each Apple store keys items as generic passwords by (service, account) through the same
//! Security-framework calls existing installs wrote with, so their stored sessions stay readable.

use std::sync::Once;

pub use keyring_core::{Entry, Error};

/// Opens the entry for `(service, user)`, installing the platform's store first if this is the
/// process's first use.
///
/// # Errors
///
/// Fails when the platform has no store or its store cannot open the entry.
pub fn entry(service: &str, user: &str) -> Result<Entry, Error> {
    static INSTALL: Once = Once::new();
    INSTALL.call_once(|| {
        // `Entry::new` below then fails with `NoDefaultStore`; callers already treat entry
        // errors as "no persisted value".
        if let Err(e) = install_store() {
            tracing::error!("failed to install the credential store: {e}");
        }
    });
    Entry::new(service, user)
}

/// Hands `keyring-core` the platform's store.
#[cfg_attr(
    not(any(target_os = "macos", target_os = "ios", windows)),
    expect(
        clippy::unnecessary_wraps,
        reason = "only a platform with a store can fail to open it"
    )
)]
fn install_store() -> Result<(), Error> {
    #[cfg(target_os = "macos")]
    keyring_core::set_default_store(apple_native_keyring_store::keychain::Store::new()?);
    #[cfg(target_os = "ios")]
    keyring_core::set_default_store(apple_native_keyring_store::protected::Store::new()?);
    #[cfg(windows)]
    keyring_core::set_default_store(windows_native_keyring_store::Store::new()?);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Opening an entry reads and writes nothing, so this leaves the Keychain alone.
    #[cfg(target_os = "macos")]
    #[test]
    fn a_mac_entry_is_the_login_keychain_s_item_under_its_service_and_user() {
        let entry = entry("zwiper-service", "zwiper-user").expect("the Keychain store opens");
        assert_eq!(
            entry.get_specifiers(),
            Some(("zwiper-service".to_owned(), "zwiper-user".to_owned()))
        );
        assert!(
            entry
                .as_any()
                .is::<apple_native_keyring_store::keychain::Cred>(),
            "{entry:?}"
        );
    }

    #[cfg(not(any(target_os = "macos", target_os = "ios", windows)))]
    #[test]
    fn a_platform_with_no_store_opens_no_entry() {
        assert!(matches!(
            entry("zwiper-service", "zwiper-user"),
            Err(Error::NoDefaultStore)
        ));
    }
}
