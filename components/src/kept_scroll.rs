//! Scroll offsets kept with a screen's other values ([`use_kept`]), so Back to the screen finds each of its scrolling boxes where it was left.
//!
//! A box is named by an anchor, a selector for something inside it: the box is the anchor's nearest scrolling ancestor, so it is found again however the screen's frame is drawn. A screen with a layer that scrolls on its own (a deck's Cards over its Profile) names one anchor for each.

use dioxus::prelude::*;
use uuid::Uuid;

use crate::use_kept;

/// Watches the box that scrolls each of `__ANCHORS__` as boxes come and go, and sends `[index, offset]` as one scrolls, at most every 150ms and once more as it stops.
const WATCH_JS: &str = r"
const anchors = __ANCHORS__;
const scroller = (el) => {
    for (let box = el.parentElement; box; box = box.parentElement) {
        const overflow = getComputedStyle(box).overflowY;
        if (overflow === 'auto' || overflow === 'scroll') return box;
    }
    return null;
};
const boxes = anchors.map(() => null);
const handlers = anchors.map((_, i) => {
    let last = 0;
    let trailing = null;
    const send = () => {
        last = Date.now();
        if (boxes[i]) dioxus.send([i, boxes[i].scrollTop]);
    };
    return () => {
        clearTimeout(trailing);
        const wait = 150 - (Date.now() - last);
        if (wait <= 0) send();
        else trailing = setTimeout(send, wait);
    };
});
const watch = () => anchors.forEach((anchor, i) => {
    const el = document.querySelector(anchor);
    const box = el ? scroller(el) : null;
    if (box === boxes[i]) return;
    if (boxes[i]) boxes[i].removeEventListener('scroll', handlers[i]);
    boxes[i] = box;
    if (box) box.addEventListener('scroll', handlers[i], { passive: true });
});
watch();
const timer = setInterval(watch, 300);
window['__zwipeKeptScroll__KEY__'] = () => {
    clearInterval(timer);
    boxes.forEach((box, i) => { if (box) box.removeEventListener('scroll', handlers[i]); });
};
";

/// Stops [`WATCH_JS`].
const STOP_JS: &str = "const stop = window['__zwipeKeptScroll__KEY__']; if (stop) stop(); delete window['__zwipeKeptScroll__KEY__'];";

/// Scrolls each anchor's box back to its offset once the box is tall enough to reach it, for up to two seconds while rows and images lay out.
const RESTORE_JS: &str = r"
const anchors = __ANCHORS__;
const ys = __YS__;
const scroller = (el) => {
    for (let box = el.parentElement; box; box = box.parentElement) {
        const overflow = getComputedStyle(box).overflowY;
        if (overflow === 'auto' || overflow === 'scroll') return box;
    }
    return null;
};
const done = ys.map((y) => y <= 0);
const started = Date.now();
const settle = () => {
    anchors.forEach((anchor, i) => {
        if (done[i]) return;
        const el = document.querySelector(anchor);
        const box = el ? scroller(el) : null;
        if (!box) return;
        const reach = Math.max(box.scrollHeight - box.clientHeight, 0);
        box.scrollTop = Math.min(ys[i], reach);
        if (reach >= ys[i]) done[i] = true;
    });
    if (done.includes(false) && Date.now() - started <= 2000) requestAnimationFrame(settle);
};
requestAnimationFrame(settle);
";

/// Keeps the scroll offset of the box around each of `anchors` under `slot` while the caller is up, and scrolls each back once `ready` (the screen's content has loaded) on a return to the screen. A fresh visit starts at the top.
pub fn use_kept_scroll(slot: &str, anchors: &'static [&'static str], ready: ReadSignal<bool>) {
    let mut offsets = use_kept(slot, || vec![0.0_f64; anchors.len()]);
    let from = use_hook(|| offsets.peek().clone());
    let key = use_hook(Uuid::new_v4).simple().to_string();
    let watch_key = key.clone();
    use_hook(move || {
        let script = WATCH_JS
            .replace("__ANCHORS__", &js_list(anchors))
            .replace("__KEY__", &watch_key);
        spawn(async move {
            let mut scrolls = document::eval(&script);
            while let Ok((at, y)) = scrolls.recv::<(usize, f64)>().await {
                if let Some(offset) = offsets.write().get_mut(at) {
                    *offset = y;
                }
            }
        });
    });
    use_drop(move || {
        document::eval(&STOP_JS.replace("__KEY__", &key));
    });
    let mut restored = use_signal(|| false);
    use_effect(move || {
        if ready() && !*restored.peek() {
            restored.set(true);
            if from.iter().any(|y| *y > 0.0) {
                document::eval(&restore_js(anchors, &from));
            }
        }
    });
}

/// `items` as a JavaScript array of strings.
fn js_list(items: &[&str]) -> String {
    let quoted: Vec<String> = items
        .iter()
        .map(|item| format!("\"{}\"", item.replace('\\', "\\\\").replace('"', "\\\"")))
        .collect();
    format!("[{}]", quoted.join(","))
}

/// [`RESTORE_JS`] for `anchors` at `offsets`, a missing or broken offset reading as the top.
fn restore_js(anchors: &[&str], offsets: &[f64]) -> String {
    let ys: Vec<String> = anchors
        .iter()
        .enumerate()
        .map(|(i, _)| {
            let y = offsets.get(i).copied().unwrap_or(0.0);
            let y = if y.is_finite() { y.max(0.0) } else { 0.0 };
            format!("{y:.0}")
        })
        .collect();
    RESTORE_JS
        .replace("__ANCHORS__", &js_list(anchors))
        .replace("__YS__", &format!("[{}]", ys.join(", ")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_restore_scrolls_each_box_to_its_own_offset() {
        let js = restore_js(&[".page", ".layer"], &[640.4, 0.0]);
        assert!(
            js.contains("const anchors = [\".page\",\".layer\"];"),
            "{js}"
        );
        assert!(js.contains("const ys = [640, 0];"), "{js}");
    }

    #[test]
    fn a_broken_or_missing_offset_restores_to_the_top() {
        let js = restore_js(&[".a", ".b", ".c"], &[f64::NAN, -5.0]);
        assert!(js.contains("const ys = [0, 0, 0];"), "{js}");
    }
}
