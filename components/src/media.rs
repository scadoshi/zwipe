//! Whether the window matches a media query: at least a width, or a computer's wide layout, for
//! the places where the window changes what a screen does and not only how it looks.

use dioxus::prelude::*;
use uuid::Uuid;

/// The width at which the layout leaves the phone's: the stylesheet's wide breakpoint.
pub const WIDE_PX: u32 = 900;

/// The narrowest window whose swipe screens show the card's stats in a column at the left of the
/// card, as the card page does: two docked panels (24rem each, an inset of 1rem) and the card at
/// its widest between them. Narrower, the stats end the card's details.
pub const STATS_COLUMN_PX: u32 = 1280;

/// The narrowest window, 75rem, whose deck page stands its side column (the profile's panels)
/// beside the cards: two columns of card rows, a 25rem side column and the gap between them.
/// Narrower, the page switches between its Cards and its Profile. The stylesheet's
/// `@media (min-width: 75rem)` rules for `.deck-columns` follow it.
pub const DECK_SIDE_PX: u32 = 1200;

/// The width, 60rem, from which the kit draws a sheet form as a modal.
pub const KIT_MODAL_PX: u32 = 960;

/// The query for a computer: a pointer that hovers and is precise, which a phone's touch is
/// not, with the window on the wide layout, from 900px.
pub const COMPUTER_QUERY: &str = "(hover: hover) and (pointer: fine) and (min-width: 900px)";

/// The query for a pointer that hovers and is precise (a mouse or a trackpad), at any width.
/// Without it the input is touch.
pub const POINTER_QUERY: &str = "(hover: hover) and (pointer: fine)";

/// True on a computer's wide layout ([`COMPUTER_QUERY`]), kept current as the window resizes.
/// Off the browser it stays false.
#[must_use]
pub fn use_computer() -> Signal<bool> {
    use_media(COMPUTER_QUERY.to_owned())
}

/// True while the main input is a pointer ([`POINTER_QUERY`]), kept current as it changes. Off
/// the browser, and until the browser answers, it stays false.
#[must_use]
pub fn use_pointer() -> Signal<bool> {
    use_media(POINTER_QUERY.to_owned())
}

/// True while the window is wide, as [`use_min_width`] with [`WIDE_PX`].
#[must_use]
pub fn use_wide() -> Signal<bool> {
    use_min_width(WIDE_PX)
}

/// True while the window is at least `px` wide, kept current as it resizes.
/// Off the browser it stays false.
#[must_use]
pub fn use_min_width(px: u32) -> Signal<bool> {
    use_media(format!("(min-width: {px}px)"))
}

/// Calls `on_cross(wide)` when the window crosses [`WIDE_PX`], never for its first report, so a
/// screen that comes back with a form drawn for its width keeps it, where [`use_wide`] starting
/// false would read a wide window's first report as a crossing.
pub fn use_wide_crossing(mut on_cross: impl FnMut(bool) + 'static) {
    let mut last: Option<bool> = None;
    watch_media(format!("(min-width: {WIDE_PX}px)"), move |now| {
        if crossed(last, now) {
            on_cross(now);
        }
        last = Some(now);
    });
}

/// Whether a report of `now` crosses from `last`, the report before it, none on the first.
fn crossed(last: Option<bool>, now: bool) -> bool {
    last.is_some_and(|was| was != now)
}

/// True while the window has not asked for reduced motion, kept current as it changes. Off the
/// browser, and until the browser answers, it stays false.
#[must_use]
pub(crate) fn use_full_motion() -> Signal<bool> {
    use_media("(prefers-reduced-motion: no-preference)".to_owned())
}

/// True while the window matches the media `query`, kept current as it changes. Off the browser
/// it stays false.
pub(crate) fn use_media(query: String) -> Signal<bool> {
    let mut matches = use_signal(|| false);
    watch_media(query, move |now| matches.set(now));
    matches
}

/// Calls `on_report` with whether the window matches the media `query`, then again on each
/// change, while the caller is up. Off the browser it never calls.
fn watch_media(query: String, mut on_report: impl FnMut(bool) + 'static) {
    let id = use_hook(Uuid::new_v4);
    use_hook(move || {
        let script = MEDIA_JS
            .replace("__QUERY__", &query)
            .replace("__ID__", &id.to_string());
        spawn(async move {
            let mut changes = document::eval(&script);
            while let Ok(now) = changes.recv::<bool>().await {
                on_report(now);
            }
        });
    });
    use_drop(move || {
        document::eval(&MEDIA_DROP_JS.replace("__ID__", &id.to_string()));
    });
}

/// Sends whether the window matches, then again on each change.
const MEDIA_JS: &str = r"
const query = window.matchMedia('__QUERY__');
const onChange = (e) => dioxus.send(e.matches);
window['__zwipeWidth__ID__'] = [query, onChange];
dioxus.send(query.matches);
query.addEventListener('change', onChange);
";

/// Stops one listener.
const MEDIA_DROP_JS: &str = r"
const held = window['__zwipeWidth__ID__'];
if (held) held[0].removeEventListener('change', held[1]);
delete window['__zwipeWidth__ID__'];
";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_listener_matches_the_query_it_is_given() {
        assert!(
            MEDIA_JS.contains("window.matchMedia('__QUERY__')"),
            "{MEDIA_JS}"
        );
        assert!(COMPUTER_QUERY.starts_with(POINTER_QUERY));
    }

    #[test]
    fn a_first_report_is_no_crossing_whatever_the_width() {
        assert!(!crossed(None, true), "a wide window's first report");
        assert!(!crossed(None, false), "a phone's first report");
        assert!(!crossed(Some(true), true), "a resize within wide");
        assert!(crossed(Some(false), true), "phone to wide");
        assert!(crossed(Some(true), false), "wide to phone");
    }
}
