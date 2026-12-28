//! A request that outlives the page that starts it.

use js_sys::Reflect;
use wasm_bindgen::JsValue;
use wasm_bindgen_futures::{JsFuture, spawn_local};
use web_sys::{Headers, RequestInit};

/// The largest body sent as keepalive, in bytes. The browser refuses one over 64 KiB, counting
/// every keepalive request still out; a larger body goes as a plain request.
const KEEPALIVE_MOST: usize = 60_000;

/// Hands `request` to the browser's fetch with `keepalive`, which reqwest has no setting for, and
/// drops the reply. The address and options go to `fetch` themselves: Firefox drops a `Request`
/// object's keepalive when its tab closes.
///
/// # Errors
///
/// The browser's error when it won't take the request.
pub fn fetch(request: &reqwest::Request) -> Result<(), JsValue> {
    let init = RequestInit::new();
    init.set_method(request.method().as_str());
    let headers = Headers::new()?;
    for (name, value) in request.headers() {
        if let Ok(value) = value.to_str() {
            headers.append(name.as_str(), value)?;
        }
    }
    init.set_headers(&headers);
    let body = request
        .body()
        .and_then(reqwest::Body::as_bytes)
        .and_then(|bytes| std::str::from_utf8(bytes).ok());
    if let Some(body) = body {
        init.set_body(&JsValue::from_str(body));
    }
    if body.is_none_or(|body| body.len() <= KEEPALIVE_MOST) {
        Reflect::set(&init, &"keepalive".into(), &JsValue::TRUE)?;
    }
    let window = web_sys::window().ok_or(JsValue::NULL)?;
    let reply = JsFuture::from(window.fetch_with_str_and_init(request.url().as_str(), &init));
    spawn_local(async move {
        if let Err(e) = reply.await {
            tracing::debug!("request sent on leaving failed: {e:?}");
        }
    });
    Ok(())
}
