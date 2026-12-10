//! The last theme, kept in browser storage so the login screen opens in it,
//! and the server's theme as this browser last saw it, which decides
//! whether a fetched copy is newer (see `domain::theme::reconcile`).
//!
//! Unlike the session, it stays after logout. The stored JSON keeps the
//! theme's own fields at its top level, where the page shell's first-paint
//! script reads them.

use components::ThemeConfig;
use serde::{Deserialize, Serialize};

use crate::outbound::storage::{BrowserStorage, Storage};

/// The storage key the theme lives under.
pub const THEME_KEY: &str = "zwiper-web.theme";

/// The storage key the Font pick lives under, beside the theme: the kit's
/// `use_persisted_font` writes it and the page shell's first-paint script
/// reads it.
pub const FONT_KEY: &str = "zwiper-web.font";

/// Where the page serves the Iosevka Aile files (`sheets::FONTS`), as the
/// first-paint script names them.
pub const FONT_BASE: &str = "/assets";

/// What the store holds: the theme last shown, and the server's as last seen.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct Stored {
    #[serde(flatten)]
    theme: ThemeConfig,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    server: Option<ThemeConfig>,
}

/// Saves and loads the last theme in `S`.
#[derive(Debug, Clone, Default)]
pub struct ThemeStore<S> {
    storage: S,
}

impl ThemeStore<BrowserStorage> {
    /// The store over the browser's `localStorage`.
    pub fn browser() -> Self {
        Self::new(BrowserStorage)
    }
}

impl<S: Storage> ThemeStore<S> {
    /// A store over `storage`.
    pub fn new(storage: S) -> Self {
        Self { storage }
    }

    /// The stored theme. `None` when there is none or it does not parse; a
    /// retired theme loads as its replacement, one this build does not
    /// have as the default theme in the same mode, and a light pick of a
    /// theme with no light mode as that theme in dark.
    pub fn load(&self) -> Option<ThemeConfig> {
        self.read().map(|stored| stored.theme.resolve())
    }

    /// The server's theme as this browser last saw it, resolved as
    /// [`Self::load`] resolves the theme. `None` when none was recorded.
    pub fn load_server(&self) -> Option<ThemeConfig> {
        self.read()
            .and_then(|stored| stored.server)
            .map(ThemeConfig::resolve)
    }

    /// Stores `theme` as the one shown, keeping the server's record, and
    /// logs a failure. The theme is a convenience, so a lost write costs
    /// only the next visit's first look.
    pub fn save(&self, theme: &ThemeConfig) {
        let server = self.read().and_then(|stored| stored.server);
        self.write(&Stored {
            theme: theme.clone(),
            server,
        });
    }

    /// Records `theme` as the server's copy, which is also the one shown.
    pub fn save_synced(&self, theme: &ThemeConfig) {
        self.write(&Stored {
            theme: theme.clone(),
            server: Some(theme.clone()),
        });
    }

    fn read(&self) -> Option<Stored> {
        let json = self.storage.read(THEME_KEY)?;
        serde_json::from_str::<Stored>(&json).ok()
    }

    fn write(&self, stored: &Stored) {
        let result = serde_json::to_string(stored)
            .map_err(|e| e.to_string())
            .and_then(|json| {
                self.storage
                    .write(THEME_KEY, &json)
                    .map_err(|e| e.to_string())
            });
        if let Err(e) = result {
            tracing::debug!("theme not saved: {e}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::outbound::storage::MemoryStorage;

    #[test]
    fn a_saved_theme_loads_back() {
        let store = ThemeStore::new(MemoryStorage::default());
        let theme = ThemeConfig {
            name: "github".to_string(),
            is_dark: false,
        };
        store.save(&theme);
        assert_eq!(store.load(), Some(theme));
    }

    #[test]
    fn showing_a_theme_keeps_the_servers_record() {
        let store = ThemeStore::new(MemoryStorage::default());
        let dark = ThemeConfig {
            name: "github".to_string(),
            is_dark: true,
        };
        let light = ThemeConfig {
            name: "github".to_string(),
            is_dark: false,
        };
        store.save_synced(&dark);
        store.save(&light);
        assert_eq!(store.load(), Some(light));
        assert_eq!(store.load_server(), Some(dark));
    }

    #[test]
    fn a_store_from_an_older_build_loads_with_no_server_record() {
        let storage = MemoryStorage::default();
        storage
            .write(THEME_KEY, r#"{"name":"github","is_dark":false}"#)
            .unwrap();
        let store = ThemeStore::new(storage);
        assert_eq!(
            store.load(),
            Some(ThemeConfig {
                name: "github".to_string(),
                is_dark: false
            })
        );
        assert_eq!(store.load_server(), None);
    }

    #[test]
    fn an_unknown_theme_loads_as_the_default_in_its_own_mode() {
        let store = ThemeStore::new(MemoryStorage::default());
        store.save(&ThemeConfig {
            name: "a-theme-from-a-newer-build".to_string(),
            is_dark: false,
        });
        assert_eq!(
            store.load(),
            Some(ThemeConfig {
                name: "gruvbox".to_string(),
                is_dark: false
            })
        );
    }

    #[test]
    fn a_stored_light_pick_of_a_dark_only_theme_loads_as_that_theme_in_dark() {
        for slug in components::DARK_ONLY_THEMES {
            let storage = MemoryStorage::default();
            let json = format!(
                r#"{{"name":"{slug}","is_dark":false,"server":{{"name":"{slug}","is_dark":false}}}}"#
            );
            storage.write(THEME_KEY, &json).unwrap();
            let store = ThemeStore::new(storage);
            let dark = ThemeConfig {
                name: (*slug).to_string(),
                is_dark: true,
            };
            assert_eq!(store.load(), Some(dark.clone()), "{slug}");
            assert_eq!(store.load_server(), Some(dark), "{slug}");
        }
    }

    #[test]
    fn garbage_loads_none() {
        let storage = MemoryStorage::default();
        storage.write(THEME_KEY, "nope").unwrap();
        assert_eq!(ThemeStore::new(storage).load(), None);
    }

    /// The page shell, whose first-paint script reads this store's key.
    const INDEX_HTML: &str = include_str!("../../../index.html");

    /// The response headers, whose CSP names that script's hash.
    const HEADERS: &str = include_str!("../../../deploy/_headers");

    /// `text` between the first `start` and the next `end` after it.
    fn between<'a>(text: &'a str, start: &str, end: &str) -> &'a str {
        let (_, after) = text.split_once(start).expect("start marker");
        let (inside, _) = after.split_once(end).expect("end marker");
        inside
    }

    /// Standard base64 with padding, as a CSP hash is written.
    #[expect(
        clippy::arithmetic_side_effects,
        clippy::as_conversions,
        reason = "bit arithmetic on bytes and 6-bit indexes that cannot overflow"
    )]
    fn base64(bytes: &[u8]) -> String {
        const ALPHABET: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
        let mut out = String::new();
        for chunk in bytes.chunks(3) {
            let byte = |i: usize| u32::from(chunk.get(i).copied().unwrap_or(0));
            let n = (byte(0) << 16) | (byte(1) << 8) | byte(2);
            for i in 0..4 {
                if i <= chunk.len() {
                    let index = ((n >> (18 - 6 * i)) & 63) as usize;
                    out.push(char::from(*ALPHABET.get(index).expect("a 6-bit index")));
                } else {
                    out.push('=');
                }
            }
        }
        out
    }

    #[test]
    fn first_paint_matches_the_themes() {
        use sha2::{Digest, Sha256};

        assert!(
            INDEX_HTML.contains(&format!("localStorage.getItem(\"{THEME_KEY}\")")),
            "index.html reads another key than {THEME_KEY}"
        );

        // Every theme's page color, in step with orangui's themes.css.
        let colors: std::collections::HashMap<String, String> =
            serde_json::from_str(between(INDEX_HTML, "var colors = ", ";\n"))
                .expect("the color map");
        let classes = components::theme_classes();
        assert_eq!(colors.len(), classes.len());
        for class in &classes {
            let block = between(components::THEMES_CSS, &format!(".{class} {{"), "}");
            let color = between(block, "--bg-primary:", ";").trim().to_lowercase();
            let key = class.strip_prefix("theme-").expect("a theme class");
            assert_eq!(
                colors.get(key),
                Some(&color),
                "{key}'s first paint differs from themes.css"
            );
        }

        // A light pick of a theme with no light color paints in its dark one.
        assert!(
            INDEX_HTML.contains(r#"colors[name + "-dark"] ? name + "-dark""#),
            "index.html has no dark fallback for a theme with no light color"
        );

        // html and body in the page color.
        let style = between(INDEX_HTML, "<style>", "</style>");
        assert_eq!(
            between(style, ":where(html, body) {", "}").trim(),
            "background-color: var(--first-paint-bg, #282828);"
        );

        // The retired slugs, as the store reads them.
        for (from, to) in components::RETIRED_THEMES {
            assert!(
                INDEX_HTML.contains(&format!("\"{from}\": \"{to}\"")),
                "{from} -> {to}"
            );
        }

        // The CSP lets this exact script run.
        let script = between(INDEX_HTML, "<script>", "</script>");
        let hash = base64(&Sha256::digest(script.as_bytes()));
        assert!(
            HEADERS.contains(&format!("'sha256-{hash}'")),
            "deploy/_headers' script-src lacks 'sha256-{hash}'"
        );
    }

    #[test]
    fn the_font_first_paint_is_the_kits() {
        use sha2::{Digest, Sha256};

        let script = components::font_first_paint_js(FONT_KEY, FONT_BASE);
        assert!(
            INDEX_HTML.contains(&format!("<script>{script}</script>")),
            "index.html's Font script differs from the kit's: {script}"
        );
        assert!(
            INDEX_HTML.find(&script) < INDEX_HTML.find("</head>"),
            "the Font script runs in the head"
        );
        let hash = base64(&Sha256::digest(script.as_bytes()));
        assert!(
            HEADERS.contains(&format!("'sha256-{hash}'")),
            "deploy/_headers' script-src lacks 'sha256-{hash}'"
        );
    }
}
