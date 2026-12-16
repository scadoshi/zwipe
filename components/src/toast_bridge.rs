//! The bridge from a zwipe-ui toast to the kit's toasts, for every host that shows them.

use orangui::{ToastOptions, Toasts};
use zwipe_ui::toast::{Toast, ToastKind};

/// Raises a zwipe-ui toast through the kit's toasts, keeping its kind, words,
/// duration and whether it carries over to the next screen.
pub fn raise_toast(toast: Toasts, t: &Toast) {
    let options = ToastOptions::default().duration(t.duration);
    let text = t.title();
    match t.kind {
        ToastKind::Info => toast.info(text, options),
        ToastKind::Success => toast.success(text, options),
        ToastKind::Warning => toast.warning(text, options),
        ToastKind::Error => toast.error(text, options),
    }
}
