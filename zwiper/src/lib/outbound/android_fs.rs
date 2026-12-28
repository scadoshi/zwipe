//! Android private internal storage path, shared by `session` and `theme_store`.
//!
//! Resolves the app's private files dir (`/data/data/<pkg>/files`) via JNI from
//! the Android `Context` that `ndk-context` exposes. It's sandboxed per-app and
//! survives restarts; both stores drop their JSON here.

use std::path::PathBuf;

use jni::objects::{JObject, JString};

use super::android_keystore;

/// The app's private internal files dir (e.g. `/data/data/<pkg>/files`).
///
/// The JNI calls run in their own local reference frame, so the references
/// they create are freed on return even on an already attached thread, and a
/// Java exception is cleared, so the next JNI call on the thread still works.
///
/// # Errors
///
/// Fails if the JVM can't be attached or a JNI call throws.
pub fn files_dir() -> anyhow::Result<PathBuf> {
    android_keystore::with_env(|env| {
        // SAFETY: ndk-context guarantees a valid Context jobject, which stays
        // alive for the running app.
        let context = unsafe { JObject::from_raw(ndk_context::android_context().context().cast()) };
        // File dir = context.getFilesDir();
        let dir = env
            .call_method(&context, "getFilesDir", "()Ljava/io/File;", &[])?
            .l()?;
        // String path = dir.getAbsolutePath();
        let path = env
            .call_method(&dir, "getAbsolutePath", "()Ljava/lang/String;", &[])?
            .l()?;
        let path: String = env.get_string(&JString::from(path))?.into();
        Ok(PathBuf::from(path))
    })
}
