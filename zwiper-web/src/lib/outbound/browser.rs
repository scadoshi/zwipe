//! The browser window itself: leaving for another page, and the clipboard.

/// Loads `url` in this tab, in place of the app. A refusal is only logged.
pub fn open_here(url: &str) {
    #[cfg(target_arch = "wasm32")]
    {
        let opened = web_sys::window().map(|window| window.location().assign(url));
        if !matches!(opened, Some(Ok(()))) {
            tracing::warn!("could not open {url}");
        }
    }
    #[cfg(not(target_arch = "wasm32"))]
    tracing::debug!("no browser to open {url}");
}

/// Puts `text` on the clipboard, as the app does, through the page's
/// `navigator.clipboard`. The write starts at the call, inside the tap that
/// asked for it, and the future says whether it landed. A refusal, such as
/// from a page without focus, is logged to the console.
pub fn copy_to_clipboard(text: &str) -> impl Future<Output = bool> + use<> {
    let quoted = serde_json::to_string(text).unwrap_or_default();
    let write = dioxus::document::eval(&format!(
        "try {{ await navigator.clipboard.writeText({quoted}); return true; }} \
         catch (e) {{ console.warn('clipboard write refused: ' + e); return false; }}"
    ));
    async move { write.join::<bool>().await.unwrap_or(false) }
}
