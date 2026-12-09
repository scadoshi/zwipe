//! The Font pick, kept across launches.
//!
//! Same backends as [`cards_view_store`]: the keyring on Apple and desktop, a
//! file in Android private storage. Never deleted on logout; it is a display
//! choice of this device, not account data.
//!
//! [`cards_view_store`]: crate::outbound::cards_view_store

use components::Font;

use crate::outbound::device_store;

/// Saves `font`, logging errors instead of returning them.
pub fn infallible_save(font: Font) {
    let result = serde_json::to_vec(&font)
        .map_err(anyhow::Error::from)
        .and_then(|bytes| device_store::save(KEY, &bytes));
    if let Err(e) = result {
        tracing::error!("failed to save the font: {e}");
    }
}

/// The saved font, or the default when none is saved or it cannot be read.
pub fn restored() -> Font {
    match device_store::load(KEY) {
        Ok(bytes) => bytes.map_or_else(Font::default, |b| from_stored(&b)),
        Err(e) => {
            tracing::error!("failed to load the font: {e}");
            Font::default()
        }
    }
}

/// Reads the stored form; anything unreadable is the default.
fn from_stored(bytes: &[u8]) -> Font {
    std::str::from_utf8(bytes).map_or_else(|_| Font::default(), Font::from_stored)
}

/// Where the font is kept.
const KEY: device_store::Key = device_store::Key {
    keyring: concat!(env!("CARGO_PKG_NAME"), "-font"),
    file: "font.json",
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_font_reads_back_as_it_was_stored() {
        for font in Font::ALL {
            assert_eq!(from_stored(&serde_json::to_vec(&font).unwrap()), font);
        }
    }

    #[test]
    fn an_unreadable_stored_font_is_the_default() {
        assert_eq!(from_stored(b"???"), Font::JetBrainsMono);
        assert_eq!(from_stored(&[0xff, 0xfe]), Font::JetBrainsMono);
    }
}
