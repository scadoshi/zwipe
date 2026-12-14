//! Turns off iOS's top scroll edge effect on the app's web view.
//!
//! From iOS 26 a scroll view softens the content under the status bar with a dimmed blur. Zwipe's
//! header paints the strip in the page's own color, so on a light theme the effect only shows as
//! a gray smudge behind the clock.

/// Hides the web view's top scroll edge effect where the system has one (iOS 26 and later).
///
/// Call from the root component's first render, once the window exists. Fails soft: without a
/// web view, or on a system with no edge effect, it does nothing.
#[cfg(all(target_os = "ios", feature = "mobile"))]
pub fn hide_top() {
    use objc2::rc::Retained;
    use objc2::runtime::{Bool, NSObject};
    use objc2::{MainThreadMarker, msg_send, sel};

    let Some(_mtm) = MainThreadMarker::new() else {
        return;
    };
    let Some(webview) = crate::inbound::components::navigation::back_handler::webview() else {
        return;
    };
    // SAFETY: the pointer is the live WKWebView the window owns, an NSObject.
    let webview: &NSObject = unsafe { webview.cast::<NSObject>().as_ref() };
    // SAFETY: WKWebView's scrollView takes no arguments and returns a UIScrollView.
    let scroll: Option<Retained<NSObject>> = unsafe { msg_send![webview, scrollView] };
    let Some(scroll) = scroll else {
        return;
    };
    // SAFETY: respondsToSelector: takes a selector and returns a BOOL.
    let has_effect: Bool = unsafe { msg_send![&*scroll, respondsToSelector: sel!(topEdgeEffect)] };
    if !has_effect.as_bool() {
        return;
    }
    // SAFETY: on iOS 26 topEdgeEffect takes no arguments and returns a UIScrollEdgeEffect.
    let effect: Option<Retained<NSObject>> = unsafe { msg_send![&*scroll, topEdgeEffect] };
    let Some(effect) = effect else {
        return;
    };
    // SAFETY: UIScrollEdgeEffect's setHidden: takes a single BOOL and returns nothing.
    let _: () = unsafe { msg_send![&*effect, setHidden: true] };
}

/// No-op off iOS: no other platform draws a scroll edge effect.
#[cfg(not(all(target_os = "ios", feature = "mobile")))]
pub fn hide_top() {}
