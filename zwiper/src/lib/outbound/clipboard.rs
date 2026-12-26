//! The clipboard, through the web view's `navigator.clipboard`.

use dioxus::document;

/// Puts `text` on the clipboard. The write starts at the call, inside the tap that asked for it,
/// and the future says whether it landed.
pub fn copy(text: &str) -> impl Future<Output = bool> + use<> {
    let quoted = serde_json::to_string(text).unwrap_or_default();
    let write = document::eval(&format!(
        "try {{ await navigator.clipboard.writeText({quoted}); return true; }} \
         catch (e) {{ return false; }}"
    ));
    async move { write.join::<bool>().await.unwrap_or(false) }
}
