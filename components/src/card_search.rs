//! The card search bar over zwipe-ui's [`model`], the same in every host: the box, the ✕ once
//! it holds text, and the matches as chips under it: ghost chips while a lookup is out, a line
//! in their place when it matches nothing or fails.
//!
//! The glass is the box's label, one of the nav's icon buttons, just left of it. On a wide screen
//! the bar is the nav's box: the glass and 120px of box at rest, the glass alone where the nav
//! leaves less room, the box growing over the nav's links while it has focus, with the chips in
//! a dropdown under it. Where the host's header folds (`header_media`), the glass sits alone in
//! the header, and a tap on it fades the header's other items out and opens the box across the
//! header, the chips dropping under it over the page; the ✕ or Escape gives the header back. `/`
//! focuses the box, unless a text field has focus or the screen answers its own keys.
//!
//! A host runs the model's effects through [`use_card_search`] with its own [`SearchHost`]: its
//! clock, its lookup and its routes.

use std::future::Future;
use std::time::Duration;

use dioxus::prelude::*;
use orangui::use_typed_text;
use uuid::Uuid;
use zwipe_core::domain::card::Card;
use zwipe_core::http::contracts::card::HttpCardLookup;
use zwipe_ui::screens::card_search::{
    self as model, Action, Destination, Effect, Failure, State, Status, Step,
};
use zwipe_ui::shortcuts;

use crate::deck_cursor::HAND_BACK_JS;
use crate::keys::use_fallback_page_keys;
use crate::{ClearWrap, MatchButton, MatchNote, ResultChipsGhost, results_place};

/// The search icon: a lens and its handle as one filled shape, after Lucide's `search` (ISC,
/// `components/LICENSE-LUCIDE`) with a smaller lens and a shorter handle, heavy enough to read at
/// the nav's icon size.
pub const SEARCH_ICON: &str = "M19.01 20.99 15.02 17Q13.05 18.4 10.5 18.4Q7.23 18.4 4.91 16.09Q2.6 13.77 2.6 10.5Q2.6 7.23 4.91 4.91Q7.23 2.6 10.5 2.6L10.5 2.6Q13.77 2.6 16.09 4.91Q18.4 7.23 18.4 10.5Q18.4 13.05 17 15.02L20.99 19.01Q21.98 20 20.99 20.99Q20 21.98 19.01 20.99ZM10.5 5.4 10.5 5.4Q8.39 5.4 6.89 6.89Q5.4 8.39 5.4 10.5Q5.4 12.61 6.89 14.11Q8.39 15.6 10.5 15.6Q12.61 15.6 14.11 14.11Q15.6 12.61 15.6 10.5Q15.6 8.39 14.11 6.89Q12.61 5.4 10.5 5.4Z";

/// The nav box's width while it has focus, when the nav has that much room before its links.
pub const NAV_GROWN_PX: u32 = 320;

/// The room kept between the grown box and the first link it leaves showing.
const NAV_GAP_PX: u32 = 16;

/// The least room before the first link the box grows into without covering the links.
const NAV_ROOM_MIN_PX: u32 = 240;

/// Focuses the first card search box on the page that shows.
const FOCUS_SHOWN_JS: &str = "[...document.querySelectorAll('.card-search-input')].find((el) => el.offsetParent !== null)?.focus();";

/// Answers whether any card search box shows on the page for `/` to focus, the test
/// [`FOCUS_SHOWN_JS`] focuses by.
pub(crate) const ANY_SHOWN_JS: &str = "return [...document.querySelectorAll('.card-search-input')].some((el) => el.offsetParent !== null);";

/// What a host does for the bar: waits, looks up and opens.
pub trait SearchHost: Copy + 'static {
    /// Resolves after `wait`.
    fn sleep(self, wait: Duration) -> impl Future<Output = ()>;

    /// Sends `lookup`, with the session's token when one is held.
    ///
    /// # Errors
    ///
    /// The model's [`Failure`]: rate limited with the server's wait, or any other failure.
    fn lookup(self, lookup: HttpCardLookup) -> impl Future<Output = Result<Vec<Card>, Failure>>;

    /// Opens `to`: a card page or the results page, as the host's route or link.
    fn open(self, to: Destination);

    /// Counts one submitted search toward the user's searches, as each [`Destination`] the bar
    /// opens is one. A host with no one signed in counts nothing.
    fn record_search(self);
}

/// The bar's model and the host that performs its effects. Copy, so every handler and task
/// holds its own.
#[derive(Clone, Copy)]
pub struct CardSearch<H> {
    model: Signal<State>,
    host: H,
}

impl<H> std::fmt::Debug for CardSearch<H> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CardSearch").finish_non_exhaustive()
    }
}

impl<H: SearchHost> CardSearch<H> {
    /// The model, for the bar to draw.
    #[must_use]
    pub fn model(self) -> Signal<State> {
        self.model
    }

    /// Applies `action` to the model and performs what it returns.
    pub fn dispatch(self, action: Action) {
        let mut model = self.model;
        let effects = model.write().update(action);
        for effect in effects {
            self.perform(effect);
        }
    }

    fn perform(self, effect: Effect) {
        match effect {
            Effect::Debounce { ticket, wait } => {
                spawn(async move {
                    self.host.sleep(wait).await;
                    self.dispatch(Action::Debounced(ticket));
                });
            }
            Effect::Lookup { ticket, lookup } => {
                spawn(async move {
                    let reply = match self.host.lookup(lookup).await {
                        Ok(cards) => Action::Loaded { ticket, cards },
                        Err(failure) => Action::Failed { ticket, failure },
                    };
                    self.dispatch(reply);
                });
            }
            Effect::Cooldown { ticket, wait } => {
                spawn(async move {
                    self.host.sleep(wait).await;
                    self.dispatch(Action::CooledDown(ticket));
                });
            }
            Effect::Navigate(to) => {
                self.host.record_search();
                self.host.open(to);
            }
        }
    }
}

/// Puts the cursor in the card search box that shows, for `/` on a screen whose own keys answer
/// before the bar's.
pub fn focus_card_search() {
    document::eval(FOCUS_SHOWN_JS);
}

/// A fresh bar driven by `host`, for one mount of the bar.
pub fn use_card_search<H: SearchHost>(host: H) -> CardSearch<H> {
    CardSearch {
        model: use_signal(State::new),
        host,
    }
}

/// Keeps the results page's text in the box while that page shows. `page_query` is the text
/// when the route is the results page, else `None`. The box takes the text on arriving, by a
/// search, a reload or a link, and again after each submit, which empties it; leaving the page
/// empties the box unless it has been typed in since.
#[expect(
    clippy::needless_pass_by_value,
    reason = "use_reactive! tracks the value by clone, so the hook takes it owned as a prop would be"
)]
pub fn use_page_query<H: SearchHost>(search: CardSearch<H>, page_query: Option<String>) {
    let mut shown = use_signal(|| None::<String>);
    use_effect(use_reactive!(|page_query| {
        if let Some(text) = page_query {
            search.dispatch(Action::Show(text.clone()));
            shown.set(Some(text));
        } else if let Some(old) = shown.take()
            && search.model().peek().query() == old
        {
            search.dispatch(Action::Clear);
        }
    }));
    results_place::use_submits(Callback::new(move |text: String| {
        search.dispatch(Action::Show(text.clone()));
        shown.set(Some(text));
    }));
}

/// The bar: the box with the glass inside its left edge, and what shows under it. `input_id`
/// names the box, unique on the page. `on_action` takes everything the bar does, for
/// [`CardSearch::dispatch`]. `header_media` is the media query under which the bar is the
/// header's search ([`HEADER_ALWAYS`] in the app, empty where it never is): the glass alone in
/// the header until a tap opens the box across it. Where the glass shows alone (the header at
/// rest, a nav too narrow for the box) it is a button wearing the classes of the buttons beside
/// it: a nav icon's in a wide nav, the back arrow's in a header, or `glass_class`, a host's own
/// icon buttons', in both.
#[component]
pub fn CardSearchBar(
    model: Signal<State>,
    on_action: Callback<Action>,
    input_id: String,
    #[props(default)] header_media: String,
    #[props(default)] glass_class: Option<&'static str>,
) -> Element {
    // `/` puts the cursor in the card search, while no field has focus and the screen answers no
    // keys of its own: the bar's keys sit under every screen's.
    use_fallback_page_keys(Callback::new(move |key: String| {
        if key == shortcuts::CARD_SEARCH_KEY {
            focus_card_search();
        }
    }));
    let header = use_header_media(&header_media);
    let typed = use_typed_text(move || model.read().query().to_owned());

    let state = model.read();
    let filled = !state.query().is_empty();
    let status = state.status();
    let lit = state.highlight();
    let results: Vec<(Uuid, String)> = state
        .results()
        .iter()
        .map(|c| (c.scryfall_data.id, c.scryfall_data.name.clone()))
        .collect();
    drop(state);
    let searching = status == Status::Loading;
    let line = match status {
        Status::Idle | Status::Results | Status::Loading => None,
        Status::NoMatch => Some(model::NO_MATCH),
        Status::RateLimited => Some(model::RATE_LIMITED),
        Status::Failed => Some(model::FAILED),
    };
    let blur_id = input_id.clone();
    // Letting the box go shrinks it back over the links, or gives the header back.
    let let_go = use_callback(move |()| {
        document::eval(&blur_js(&blur_id));
    });
    let label_for = input_id.clone();
    let grow_id = format!("{input_id}-box");
    let box_id = grow_id.clone();
    let esc_box_id = grow_id.clone();
    let drop_id = format!("{input_id}-drop");
    let ease_id = drop_id.clone();

    let field = rsx! {
        ClearWrap {
            filled,
            // The header's ✕ also gives the header back.
            on_clear: move |()| {
                on_action.call(Action::Clear);
                if header() {
                    let_go.call(());
                }
            },
            label: "Clear the search".to_string(),
            input {
                class: "input card-search-input match-field",
                id: "{input_id}",
                r#type: "text",
                placeholder: model::PLACEHOLDER,
                maxlength: "{model::MAX_QUERY_CHARS}",
                "aria-label": model::NAME,
                "value": "{typed.opening}",
                "data-typed": "{typed.mark}",
                autocapitalize: "none",
                autocorrect: "off",
                autocomplete: "off",
                spellcheck: "false",
                enterkeyhint: "search",
                oninput: move |event| typed.typed(&event.value(), |text| on_action.call(Action::Type(text))),
                onkeydown: move |event: Event<KeyboardData>| {
                    // Read before the match: a guard in its scrutinee lives through the arms,
                    // and Escape's Clear writes the model.
                    let no_results = model.peek().results().is_empty();
                    let action = match box_key(&event.key(), no_results) {
                        BoxKey::HandBack => {
                            event.prevent_default();
                            event.stop_propagation();
                            document::eval(HAND_BACK_JS);
                            return;
                        }
                        BoxKey::Act(action) => action,
                        BoxKey::Escape => {
                            event.prevent_default();
                            event.stop_propagation();
                            // Open matches close first, keeping the text and the cursor.
                            let (query, open) = {
                                let state = model.peek();
                                (state.query().to_owned(), state.status() != Status::Idle)
                            };
                            if open && !query.is_empty() {
                                on_action.call(Action::Show(query));
                                return;
                            }
                            // With the matches shut, Escape leaves the box and keeps its text,
                            // as in every name field.
                            let_go.call(());
                            document::eval(&label_focus_js(&esc_box_id));
                            document::eval(HAND_BACK_JS);
                            return;
                        }
                        BoxKey::Pass => return,
                    };
                    event.prevent_default();
                    let enter = action == Action::Enter;
                    on_action.call(action);
                    // An Enter that opened something emptied the box.
                    if enter && model.peek().query().is_empty() {
                        let_go.call(());
                    }
                },
            }
        }
    };
    let shows_under = searching || line.is_some() || !results.is_empty();
    let under = rsx! {
        if searching {
            ResultChipsGhost { class: "btn-action match-btn", status: model::SEARCHING }
        } else if let Some(line) = line {
            MatchNote { {line} }
            if status == Status::Failed {
                button {
                    r#type: "button",
                    class: "btn-action card-search-retry",
                    onmousedown: move |event| event.prevent_default(),
                    onclick: move |_| on_action.call(Action::Retry),
                    "Retry"
                }
            }
        } else {
            for (i, (id, name)) in results.into_iter().enumerate() {
                MatchButton {
                    key: "{id}",
                    label: name,
                    lit: lit == Some(i),
                    index: i,
                    on_pick: move |()| {
                        on_action.call(Action::Pick(id));
                        let_go.call(());
                    },
                }
            }
        }
    };

    let (glass, glyph) = match (glass_class, header()) {
        (Some(own), _) => (own, "action-dock-icon"),
        (None, false) => ("btn-action nav-icon", "action-dock-icon"),
        (None, true) => ("app-nav-back", "app-nav-back-icon"),
    };
    let mut class = String::from("card-search card-search-nav");
    if filled {
        class.push_str(" has-text");
    }
    if header() {
        class.push_str(" card-search-header");
    }
    rsx! {
        div { class: "{class}",
            // The lone glass is the box's label: a tap on it puts the cursor in the box, which
            // opens the box in the same tap, so a phone raises its keyboard. It shows only where
            // the box doesn't; the box draws its own glass inside.
            label {
                class: "{glass} card-search-label",
                r#for: "{label_for}",
                "aria-label": model::NAME,
                Glass { class: glyph }
            }
            div {
                class: "card-search-slot",
                id: "{box_id}",
                onfocusin: move |_| {
                    document::eval(&grow_js(&grow_id));
                },
                div { class: "card-search-field",
                    Glass { class: "card-search-glass" }
                    {field}
                }
                if filled && shows_under {
                    div {
                        class: "card-search-results card-search-drop",
                        id: "{drop_id}",
                        onmounted: move |_| {
                            document::eval(&ease_height_js(&ease_id));
                        },
                        {under}
                    }
                }
            }
        }
    }
}

/// Eases the pane `drop_id` from its old height to its new one whenever its content changes it,
/// as when the Searching ghost gives way to the matches, instead of jumping. Installed once per
/// pane; reduced motion keeps the jump.
fn ease_height_js(drop_id: &str) -> String {
    format!(
        r"(() => {{
  const d = document.getElementById('{drop_id}');
  if (!d || d.__ease) return;
  d.__ease = true;
  let was = d.offsetHeight;
  let run = null;
  new ResizeObserver(() => {{
    if (run) return;
    const now = d.offsetHeight;
    const from = was;
    was = now;
    if (from === now || matchMedia('(prefers-reduced-motion: reduce)').matches) return;
    const flow = d.style.overflow;
    d.style.overflow = 'hidden';
    run = d.animate([{{ height: from + 'px' }}, {{ height: now + 'px' }}], {{ duration: 180, easing: 'cubic-bezier(.2,.8,.3,1)' }});
    run.onfinish = run.oncancel = () => {{ run = null; d.style.overflow = flow; was = d.offsetHeight; }};
  }}).observe(d);
}})();"
    )
}

/// The `header_media` that makes the bar the header's search at every width, as in the app.
pub const HEADER_ALWAYS: &str = "all";

/// Whether the window matches `media`, kept up to date as it changes: always for
/// The magnifying glass, in `class`'s size and color.
#[component]
fn Glass(class: &'static str) -> Element {
    rsx! {
        svg {
            class,
            view_box: "0 0 24 24",
            xmlns: "http://www.w3.org/2000/svg",
            "aria-hidden": "true",
            path { d: SEARCH_ICON }
        }
    }
}

/// [`HEADER_ALWAYS`], never for an empty query.
fn use_header_media(media: &str) -> Signal<bool> {
    let media = media.to_owned();
    let mut matches = use_signal(|| media == HEADER_ALWAYS);
    let id = use_hook(Uuid::new_v4);
    use_hook(move || {
        if media.is_empty() || media == HEADER_ALWAYS {
            return;
        }
        let script = media_js(&media, id);
        spawn(async move {
            let mut changes = document::eval(&script);
            while let Ok(now) = changes.recv::<bool>().await {
                matches.set(now);
            }
        });
    });
    use_drop(move || {
        document::eval(&media_drop_js(id));
    });
    matches
}

/// Sends whether `media` matches, now and on every change, under listener `id`.
fn media_js(media: &str, id: Uuid) -> String {
    // A host's own constant; its debug form escapes quotes and backslashes as a JS string does.
    let literal = format!("{media:?}");
    format!(
        r"
const q = window.matchMedia({literal});
const on = (e) => dioxus.send(e.matches);
window['__zwipeSearchMedia{id}'] = [q, on];
q.addEventListener('change', on);
dioxus.send(q.matches);
"
    )
}

/// Stops listener `id` of [`media_js`].
fn media_drop_js(id: Uuid) -> String {
    format!(
        "const held = window['__zwipeSearchMedia{id}']; if (held) {{ held[0].removeEventListener('change', held[1]); delete window['__zwipeSearchMedia{id}']; }}"
    )
}

/// What a key pressed in the card search box does.
#[derive(Debug, Clone, PartialEq)]
enum BoxKey {
    /// `↓` with no chips to step through: the keys go back to the page's cards where the page
    /// has a cursor over them, landing on its card rather than moving from it.
    HandBack,
    /// A step through the chips or an Enter, for the model.
    Act(Action),
    /// Escape: closes open matches, or else lets the box go with its text kept.
    Escape,
    /// Any other key, left to the box.
    Pass,
}

/// What `key` does in the box, which shows no chips while `no_chips`.
#[expect(
    clippy::wildcard_enum_match_arm,
    reason = "a foreign key enum: every other key passes"
)]
fn box_key(key: &Key, no_chips: bool) -> BoxKey {
    match key {
        Key::ArrowDown if no_chips => BoxKey::HandBack,
        Key::ArrowDown => BoxKey::Act(Action::Step(Step::Down)),
        Key::ArrowUp => BoxKey::Act(Action::Step(Step::Up)),
        Key::Enter => BoxKey::Act(Action::Enter),
        Key::Escape => BoxKey::Escape,
        _ => BoxKey::Pass,
    }
}

/// Sizes the nav box with id `box_id` for focus: [`NAV_GROWN_PX`] when the nav has that much
/// room before its first link on the box's row, all of that room when it is at least
/// [`NAV_ROOM_MIN_PX`], else out to the last link's end, over the links, marking the nav so the
/// links it covers fade. While the box keeps focus it is sized again each time the nav or the
/// box's place in it changes width, as when the window crosses the width the header folds at. In
/// the header, where the stylesheet sizes the box, nothing is measured.
fn grow_js(box_id: &str) -> String {
    format!(
        r"(() => {{
const box = document.getElementById('{box_id}');
if (!box) return;
const nav = box.closest('nav');
const size = () => {{
if (box.closest('.card-search-header')) return;
const items = nav ? [...nav.querySelectorAll('.nav-links > li')] : [];
const first = items[0];
const last = items[items.length - 1];
const b = box.getBoundingClientRect();
let grown = {NAV_GROWN_PX};
let covers = false;
if (first && last) {{
    const f = first.getBoundingClientRect();
    const l = last.getBoundingClientRect();
    const room = Math.round(f.left - {NAV_GAP_PX} - b.left);
    const sameRow = f.top < b.bottom && f.bottom > b.top;
    if (sameRow && room < {NAV_GROWN_PX}) {{
        if (room >= {NAV_ROOM_MIN_PX}) {{
            grown = room;
        }} else {{
            grown = Math.max(Math.round(l.right - b.left), b.width);
            covers = true;
        }}
    }}
}}
box.style.setProperty('--card-search-grown', grown + 'px');
if (nav) nav.classList.toggle('card-search-covers', covers);
}};
size();
if (box.__sized) return;
box.__sized = new ResizeObserver(() => {{ if (box.matches(':focus-within')) size(); }});
box.__sized.observe(box);
if (nav) box.__sized.observe(nav);
}})()"
    )
}

/// Puts the focus on the glass beside the box with id `box_id` when the glass shows, so a box that
/// Escape closes back to its icon leaves the keyboard's place on that icon. The glass is focusable
/// only while it holds that focus: a label that is focusable takes a tap's focus itself in
/// `WebKit`, where the tap must reach the box to raise the keyboard.
fn label_focus_js(box_id: &str) -> String {
    format!(
        "(() => {{ const glass = document.getElementById('{box_id}')?.closest('.card-search')?.querySelector(':scope > .card-search-label'); if (!glass || glass.offsetParent === null) return; glass.setAttribute('tabindex', '-1'); glass.addEventListener('blur', () => glass.removeAttribute('tabindex'), {{ once: true }}); glass.focus({{ preventScroll: true }}); }})()"
    )
}

/// Takes focus off the box with id `input_id`, and off the bar's ✕ when a tap left it there.
fn blur_js(input_id: &str) -> String {
    format!(
        "document.getElementById('{input_id}')?.blur(); const held = document.activeElement; if (held && held.closest('.card-search')) held.blur();"
    )
}

#[cfg(test)]
mod tests {
    use std::cell::{Cell, RefCell};

    use super::*;

    thread_local! {
        static SEARCH: RefCell<Option<CardSearch<Counting>>> = const { RefCell::new(None) };
        static RECORDED: Cell<usize> = const { Cell::new(0) };
        static OPENED: RefCell<Vec<Destination>> = const { RefCell::new(Vec::new()) };
    }

    /// A host that never answers a wait or a lookup, and counts what it records and opens.
    #[derive(Clone, Copy)]
    struct Counting;

    impl SearchHost for Counting {
        async fn sleep(self, _wait: Duration) {
            std::future::pending::<()>().await;
        }

        async fn lookup(self, _lookup: HttpCardLookup) -> Result<Vec<Card>, Failure> {
            std::future::pending().await
        }

        fn open(self, to: Destination) {
            OPENED.with(|opened| opened.borrow_mut().push(to));
        }

        fn record_search(self) {
            RECORDED.with(|recorded| recorded.set(recorded.get().saturating_add(1)));
        }
    }

    #[component]
    fn Bar() -> Element {
        let search = use_card_search(Counting);
        SEARCH.with(|s| *s.borrow_mut() = Some(search));
        rsx! {}
    }

    #[test]
    fn a_submit_records_one_search_and_typing_records_none() {
        let mut dom = VirtualDom::new(Bar);
        dom.rebuild_in_place();
        let search = SEARCH.with(|s| s.borrow().unwrap());
        let dispatch = |action: Action| dom.in_scope(ScopeId::APP, || search.dispatch(action));
        for text in ["l", "li", "lig", "lightning"] {
            dispatch(Action::Type(text.to_owned()));
        }
        assert_eq!(
            RECORDED.with(Cell::get),
            0,
            "suggestions as you type count nothing"
        );
        dispatch(Action::Enter);
        assert_eq!(RECORDED.with(Cell::get), 1, "Enter counts one search");
        assert_eq!(
            OPENED.with(|opened| opened.borrow().clone()),
            [Destination::Results {
                query: "lightning".to_owned()
            }]
        );
        dispatch(Action::Enter);
        assert_eq!(
            RECORDED.with(Cell::get),
            1,
            "Enter on the emptied box opens nothing and counts nothing"
        );
    }

    #[test]
    fn the_grow_script_names_the_box_and_the_grown_width() {
        let js = grow_js("nav-card-search-box");
        assert!(js.contains("getElementById('nav-card-search-box')"), "{js}");
        assert!(js.contains("let grown = 320;"), "{js}");
        assert!(js.contains("f.left - 16 - b.left"), "{js}");
        assert!(js.contains("room < 320"), "{js}");
        assert!(js.contains("room >= 240"), "{js}");
        assert!(js.contains("card-search-covers"), "{js}");
    }

    #[test]
    fn a_focused_box_is_sized_again_as_the_nav_changes_width() {
        let js = grow_js("nav-card-search-box");
        assert!(
            js.contains("if (box.closest('.card-search-header')) return;"),
            "the header's box takes its size from the stylesheet: {js}"
        );
        assert!(
            js.contains("new ResizeObserver(() => { if (box.matches(':focus-within')) size(); })"),
            "{js}"
        );
        assert!(js.contains("__sized.observe(box)"), "{js}");
        assert!(js.contains("__sized.observe(nav)"), "{js}");
    }

    #[test]
    fn the_media_script_reports_the_query_now_and_on_change() {
        let id = Uuid::from_u128(7);
        let js = media_js("(max-width: 1239px)", id);
        assert!(
            js.contains(r#"window.matchMedia("(max-width: 1239px)")"#),
            "{js}"
        );
        assert!(js.contains("dioxus.send(q.matches)"), "{js}");
        assert!(js.contains("addEventListener('change', on)"), "{js}");
        assert!(media_drop_js(id).contains("removeEventListener('change'"));
    }

    #[test]
    fn down_out_of_the_box_hands_the_keys_back_only_with_no_chips() {
        assert_eq!(box_key(&Key::ArrowDown, true), BoxKey::HandBack);
        assert_eq!(
            box_key(&Key::ArrowDown, false),
            BoxKey::Act(Action::Step(Step::Down)),
            "with chips, down steps through them"
        );
        assert_eq!(
            box_key(&Key::ArrowUp, true),
            BoxKey::Act(Action::Step(Step::Up))
        );
        assert_eq!(box_key(&Key::Enter, false), BoxKey::Act(Action::Enter));
        assert_eq!(box_key(&Key::Escape, true), BoxKey::Escape);
        assert_eq!(box_key(&Key::Tab, true), BoxKey::Pass);
    }

    #[test]
    fn the_blur_script_lets_go_of_the_box_and_of_its_clear() {
        let js = blur_js("nav-card-search");
        assert!(
            js.starts_with("document.getElementById('nav-card-search')?.blur();"),
            "{js}"
        );
        assert!(
            js.contains("held.closest('.card-search')"),
            "the ✕ a tap focused lets go too: {js}"
        );
    }
}
