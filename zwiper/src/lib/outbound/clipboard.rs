//! The clipboard: Android's own service there, the web view's `navigator.clipboard` elsewhere.

#[cfg(target_os = "android")]
use std::future;

#[cfg(not(target_os = "android"))]
use dioxus::document;
#[cfg(target_os = "android")]
use jni::objects::{JObject, JValue};

#[cfg(target_os = "android")]
use super::android_keystore;

/// Puts `text` on the clipboard. The write starts at the call, inside the tap that asked for it,
/// and the future says whether it landed.
#[cfg(not(target_os = "android"))]
pub fn copy(text: &str) -> impl Future<Output = bool> + use<> {
    let quoted = serde_json::to_string(text).unwrap_or_default();
    let write = document::eval(&format!(
        "try {{ await navigator.clipboard.writeText({quoted}); return true; }} \
         catch (e) {{ return false; }}"
    ));
    async move { write.join::<bool>().await.unwrap_or(false) }
}

/// Puts `text` on the clipboard, and the future says whether it landed. Android's web view
/// refuses `navigator.clipboard` to an app that doesn't answer its permission request, so the
/// write goes to the system's clipboard service, which needs no permission and no tap.
#[cfg(target_os = "android")]
pub fn copy(text: &str) -> impl Future<Output = bool> + use<> {
    let written = write(text);
    if let Err(e) = &written {
        tracing::warn!("clipboard write failed: {e}");
    }
    future::ready(written.is_ok())
}

/// Makes `text` the phone's primary clip.
///
/// # Errors
///
/// Fails if the JVM can't be attached or a JNI call throws.
#[cfg(target_os = "android")]
fn write(text: &str) -> anyhow::Result<()> {
    android_keystore::with_env(|env| {
        // SAFETY: ndk-context guarantees a valid Context jobject, which stays
        // alive for the running app.
        let context = unsafe { JObject::from_raw(ndk_context::android_context().context().cast()) };
        // ClipboardManager clipboard = context.getSystemService(Context.CLIPBOARD_SERVICE);
        let name = env.new_string("clipboard")?;
        let clipboard = env
            .call_method(
                &context,
                "getSystemService",
                "(Ljava/lang/String;)Ljava/lang/Object;",
                &[JValue::Object(&name)],
            )?
            .l()?;
        // ClipData clip = ClipData.newPlainText("Zwipe", text);
        let label = env.new_string("Zwipe")?;
        let text = env.new_string(text)?;
        let clip = env
            .call_static_method(
                "android/content/ClipData",
                "newPlainText",
                "(Ljava/lang/CharSequence;Ljava/lang/CharSequence;)Landroid/content/ClipData;",
                &[JValue::Object(&label), JValue::Object(&text)],
            )?
            .l()?;
        // clipboard.setPrimaryClip(clip);
        env.call_method(
            &clipboard,
            "setPrimaryClip",
            "(Landroid/content/ClipData;)V",
            &[JValue::Object(&clip)],
        )?;
        Ok(())
    })
}
