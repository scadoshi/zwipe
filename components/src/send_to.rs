//! Send to: a card added to another of the user's decks from wherever it shows. The Send to
//! button sits in a card's details, the deck page's opened rows and the card page's dock; the
//! dock (or the button, outside a dock) turns into a small popup that leads with the boards as
//! chips and wraps the decks under them as chips, most recently changed first. A tap on a deck sends
//! the card and closes the popup. The client provides [`SendTo`] above its signed-in screens and
//! does the fetching and the write; where it isn't provided, as on zwipe.net, the button draws
//! nothing.

use dioxus::prelude::*;
use uuid::Uuid;
use zwipe_core::domain::card::Card;
use zwipe_core::domain::deck::Board;
use zwipe_ui::send_to::{
    self, BOARDS, LOADING, NO_DECKS, NO_MATCH, SEARCH_PLACEHOLDER, TITLE, Target,
};

use crate::keys::focus_by_id;
use crate::{
    CardIconButton, Chip, PickerChoice, PickerSearch, use_overlay_back_action, use_picker_search,
    use_pointer,
};

/// The open Send to: whether the popup is open, and the card it sends. Provided by the client
/// above its signed-in screens.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SendTo {
    /// Whether the popup is open.
    pub open: Signal<bool>,
    /// The card the popup sends.
    pub card: Signal<Option<Card>>,
    /// Whether the card is a printing picked over its default, which the sent toast names by
    /// its set.
    pub picked: Signal<bool>,
}

impl SendTo {
    /// Opens the popup to send `card`, as its Send to button does.
    pub fn open_for(self, card: Card) {
        self.open_with(card, /* picked */ false);
    }

    /// Opens the popup to send `card`, a printing picked over its default when `picked`.
    pub fn open_with(self, card: Card, picked: bool) {
        let Self {
            mut open,
            card: mut sending,
            picked: mut naming,
        } = self;
        sending.set(Some(card));
        naming.set(picked);
        open.set(true);
    }
}

/// The board the next send goes to: the one last picked, kept for the session.
static BOARD: GlobalSignal<Board> = Signal::global(|| Board::Deck);

/// The search field's id.
const SEARCH_ID: &str = "send-to-search";

/// The button's `data-action`. Every button that opens Send to carries it, which is how the
/// popup finds the button (and the dock around it) to open out of.
pub const SEND_TO_ACTION: &str = "send-to";

/// The Send to button for `card`, in a row of the card's actions: the kit's paper plane, named
/// [`TITLE`] for a screen reader and a tooltip. Draws nothing where the client has not provided
/// [`SendTo`].
#[component]
pub fn SendToButton(card: Card) -> Element {
    let Some(send_to) = try_use_context::<SendTo>() else {
        return rsx! {};
    };
    rsx! {
        CardIconButton {
            label: TITLE,
            path: orangui::icons::SEND,
            action: SEND_TO_ACTION,
            on_click: move |()| send_to.open_for(card.clone()),
        }
    }
}

/// How many decks the popup listed the last time it loaded them, kept for the session: its ghost
/// rows draw that many, so its size holds as the decks arrive.
static LISTED: GlobalSignal<Option<usize>> = Signal::global(|| None);

/// The popup's id, which [`OPEN_JS`] finds it by.
const POPUP_ID: &str = "send-to-popup";

/// Notes the Send to button last pressed, in the capture phase ahead of every handler, so the
/// popup can open by it. Installed once per page.
const ANCHOR_JS: &str = r#"if (!window.__zwipeSendToAnchor) { window.__zwipeSendToAnchor = { el: null, at: 0 }; const mark = (e) => { const button = e.target instanceof Element ? e.target.closest('[data-action="send-to"]') : null; if (button) window.__zwipeSendToAnchor = { el: button, at: performance.now() }; }; document.addEventListener('pointerdown', mark, true); document.addEventListener('click', mark, true); }"#;

/// Opens the popup out of what opened it: the action dock when its button sits in one, else the
/// button itself, else (a key opened it and no Send to button is on screen) the middle of the
/// window a fifth of the way down. The popup takes that source's place: its right edge on the
/// source's right edge, and its bottom on the source's bottom when it opens upward (its list
/// wouldn't fit below and there is more room above, as from a dock) or its top on the source's top
/// when it opens downward. The source hides, and the popup grows out of its box while a copy of
/// the source's face fades into the picker. `--send-to-room` caps its height to the room it has.
/// It follows the source through scrolls and resizes, and [`CLOSE_JS`] runs it back. Run again
/// while open, as when the filter shows up, it only places the popup. Reduced motion skips the
/// growth.
const OPEN_JS: &str = r#"(() => {
  const pop = document.getElementById('send-to-popup');
  if (!pop) return;
  const wrap = pop.parentElement, body = pop.querySelector('.send-to-body');
  const S = window.__zwipeSendTo || (window.__zwipeSendTo = {});
  const onScreen = (el) => { if (!el || !el.isConnected) return false; const r = el.getBoundingClientRect(); return r.width > 0 && r.height > 0 && r.bottom > 0 && r.top < innerHeight && r.right > 0 && r.left < innerWidth; };
  const EDGE = 8;
  const ghosts = pop.querySelector('.send-to-ghosts');
  if (ghosts && S.listHeight) ghosts.style.height = S.listHeight + 'px';
  const place = () => {
    if (!wrap.classList.contains('nav-dropdown-open')) return null;
    const vw = document.documentElement.clientWidth, vh = innerHeight;
    const list = pop.querySelector('.send-to-list');
    const natural = pop.offsetHeight + (list ? list.scrollHeight - list.clientHeight : 0);
    const w = pop.offsetWidth, src = S.source;
    let right, top = null, bottom = null, room, up = false, r = null;
    if (src && onScreen(src)) {
      r = src.getBoundingClientRect();
      right = vw - r.right;
      const below = vh - r.top - EDGE, above = r.bottom - EDGE;
      up = natural > below && above > below;
      room = up ? above : below;
      if (up) bottom = vh - r.bottom; else top = r.top;
    } else {
      right = (vw - w) / 2; top = Math.round(vh / 5); room = vh - top - EDGE;
    }
    right = Math.max(EDGE, Math.min(right, vw - w - EDGE));
    pop.style.left = 'auto';
    pop.style.right = right + 'px';
    pop.style.top = top === null ? 'auto' : top + 'px';
    pop.style.bottom = bottom === null ? 'auto' : bottom + 'px';
    pop.style.setProperty('--send-to-room', Math.max(120, Math.floor(room)) + 'px');
    pop.classList.toggle('send-to-up', up);
    return { r, right: vw - right, up };
  };
  const follow = () => { if (!place()) { removeEventListener('resize', follow); removeEventListener('scroll', follow, true); if (S.follow === follow) S.follow = null; } };
  if (pop.classList.contains('send-to-placed') && !pop.classList.contains('send-to-closing')) { place(); return; }
  if (S.end) S.end();
  const pressed = window.__zwipeSendToAnchor;
  let button = pressed && pressed.el && performance.now() - pressed.at < 2000 && onScreen(pressed.el) ? pressed.el : null;
  if (!button) { const all = [...document.querySelectorAll('[data-action="send-to"]')].filter(onScreen); button = all[all.length - 1] || null; }
  S.source = button ? (button.closest('.action-dock') || button) : null;
  if (S.follow) { removeEventListener('resize', S.follow); removeEventListener('scroll', S.follow, true); }
  S.follow = follow;
  addEventListener('resize', follow);
  addEventListener('scroll', follow, true);
  const at = place();
  pop.classList.add('send-to-placed');
  if (!at || !at.r || matchMedia('(prefers-reduced-motion: reduce)').matches) { if (S.source) S.source.classList.add('send-to-source'); return; }
  const face = S.face(pop, S.source, at.up);
  S.source.classList.add('send-to-source');
  S.morph(pop, body, face, at, 'open');
})();"#;

/// The morph both ways, installed once per page: `face` copies the source's buttons into the popup,
/// and `morph` grows the popup out of the source's box (`open`) or shrinks it back in (`close`),
/// holding the picker at its full size underneath so nothing reflows as it goes.
const MORPH_JS: &str = r"if (!window.__zwipeSendTo || !window.__zwipeSendTo.morph) {
  const S = window.__zwipeSendTo || (window.__zwipeSendTo = {});
  const MS = 240, EASE = 'cubic-bezier(0.23, 1, 0.32, 1)';
  S.face = (pop, src, up) => {
    const face = document.createElement('div');
    face.className = 'send-to-face' + (up ? ' send-to-face-up' : '') + (src.classList.contains('action-dock') ? ' send-to-face-dock' : '');
    face.setAttribute('aria-hidden', 'true');
    face.innerHTML = src.classList.contains('action-dock') ? src.innerHTML : src.outerHTML;
    face.querySelectorAll('[data-action], [id]').forEach((e) => { e.removeAttribute('data-action'); e.removeAttribute('id'); });
    face.querySelectorAll('.send-to-source').forEach((e) => e.classList.remove('send-to-source'));
    const r = src.getBoundingClientRect();
    face.style.width = r.width + 'px'; face.style.height = r.height + 'px';
    pop.appendChild(face);
    return face;
  };
  S.morph = (pop, body, face, at, way) => {
    const r = at.r, shift = r.right - at.right;
    const full = { width: pop.offsetWidth + 'px', height: pop.offsetHeight + 'px', transform: 'none' };
    const small = { width: r.width + 'px', height: r.height + 'px', transform: 'translateX(' + shift + 'px)' };
    body.style.width = pop.clientWidth + 'px'; body.style.height = pop.clientHeight + 'px';
    pop.classList.add('send-to-morphing');
    const opening = way === 'open';
    const box = pop.animate(opening ? [small, full] : [full, small], { duration: MS, easing: EASE });
    const show = body.animate(opening ? [{ opacity: 0 }, { opacity: 0, offset: 0.1 }, { opacity: 1, offset: 0.6 }, { opacity: 1 }] : [{ opacity: 1 }, { opacity: 0, offset: 0.4 }, { opacity: 0 }], { duration: MS, fill: 'forwards' });
    const hide = face.animate(opening ? [{ opacity: 1 }, { opacity: 0, offset: 0.35 }, { opacity: 0 }] : [{ opacity: 0 }, { opacity: 0, offset: 0.15 }, { opacity: 1, offset: 0.55 }, { opacity: 1 }], { duration: MS, fill: 'forwards' });
    let done = false;
    const end = () => {
      if (done) return; done = true;
      [box, show, hide].forEach((a) => a.cancel());
      face.remove();
      body.style.width = ''; body.style.height = '';
      pop.classList.remove('send-to-morphing');
      if (!opening) { pop.classList.remove('send-to-closing', 'send-to-placed'); if (S.source) S.source.classList.remove('send-to-source'); }
      if (S.end === end) S.end = null;
    };
    S.end = end;
    box.finished.then(end, () => {});
  };
}";

/// Runs the popup back into its source as it closes: the picker shrinks into the source's box and
/// fades to the source's face. Nothing happens unless the popup is
/// out; a source that has left the screen, or reduced motion, closes it at once.
const CLOSE_JS: &str = r"(() => {
  const pop = document.getElementById('send-to-popup');
  const S = window.__zwipeSendTo;
  if (!pop || !S || !pop.classList.contains('send-to-placed') || pop.classList.contains('send-to-closing')) return;
  if (S.end) S.end();
  const src = S.source;
  const shown = src && src.isConnected && (() => { const r = src.getBoundingClientRect(); return r.width > 0 && r.height > 0 && r.bottom > 0 && r.top < innerHeight; })();
  if (!shown || matchMedia('(prefers-reduced-motion: reduce)').matches) {
    pop.classList.remove('send-to-placed');
    if (src) src.classList.remove('send-to-source');
    return;
  }
  pop.classList.add('send-to-closing');
  // The source shows again under the shrinking popup, which covers its box throughout, so a
  // tap on it mid-close reopens.
  src.classList.remove('send-to-source');
  const vw = document.documentElement.clientWidth;
  const up = pop.classList.contains('send-to-up');
  const at = { r: src.getBoundingClientRect(), right: vw - parseFloat(pop.style.right || '0'), up };
  const face = S.face(pop, src, up);
  S.morph(pop, pop.querySelector('.send-to-body'), face, at, 'close');
})();";

/// Notes the deck list's height once the decks have loaded, so the next opening's ghost chips
/// hold that height and the popup keeps its size as the decks arrive.
const RECORD_JS: &str = r"requestAnimationFrame(() => {
  const list = document.querySelector('#send-to-popup .send-to-list');
  if (!list || list.querySelector('.send-to-ghosts')) return;
  const s = getComputedStyle(list);
  const S = window.__zwipeSendTo || (window.__zwipeSendTo = {});
  S.listHeight = Math.round(list.scrollHeight - parseFloat(s.paddingTop) - parseFloat(s.paddingBottom));
});";

/// The Send to popup, open while `open`: a small panel on the action dock's surface that grows out
/// of what opened it (the dock, or the button) and runs back into it as it closes, with a
/// click-away layer under it. One block, right-aligned to what opened it: its title as a label chip
/// and the board chips (Main by default, then the last one picked), past [`send_to::FILTER_PAST`]
/// decks a filter field, then `decks` (`None` while they load) less `current`, the deck the user is
/// on, as chips that wrap centered, in the order given. While the decks load it draws ghost chips
/// that hold the height the decks took last time, so its size doesn't jump as they arrive. Its
/// decks scroll once it reaches the room it has. A tap on a deck calls `on_send` with it and the
/// board; Enter in the filter sends to its first match, and Escape there closes the popup. It stays
/// mounted while closed so it can run back in.
#[component]
pub fn SendToPopup(
    open: Signal<bool>,
    decks: Option<Vec<Target>>,
    current: Option<Uuid>,
    on_send: EventHandler<(Target, Board)>,
) -> Element {
    let query = use_picker_search(open.into());
    let mut board = BOARD.signal();
    let pointer = use_pointer();
    let close = Callback::new(move |()| {
        let mut open = open;
        open.set(false);
    });
    let layer = use_overlay_back_action(open.into(), close);
    use_hook(|| {
        document::eval(ANCHOR_JS);
        document::eval(MORPH_JS);
    });
    let listed = decks
        .as_deref()
        .map(|decks| send_to::listed(decks, current));
    use_effect(use_reactive!(|listed| {
        if let Some(listed) = listed {
            document::eval(RECORD_JS);
            if *LISTED.peek() != Some(listed) {
                *LISTED.write() = Some(listed);
            }
        }
    }));
    let filter = send_to::shows_filter(listed.unwrap_or_else(|| LISTED().unwrap_or_default()));
    use_effect(use_reactive!(|filter| {
        if open() {
            document::eval(OPEN_JS);
            if filter && *pointer.peek() {
                focus_by_id(SEARCH_ID);
            }
        } else {
            document::eval(CLOSE_JS);
        }
    }));
    let shown = decks
        .as_deref()
        .map(|decks| send_to::targets(decks, current, &query()));
    // The list, its highlight and Enter all read the filter through the same rules.
    let target_id = decks
        .as_deref()
        .and_then(|decks| send_to::target_on_enter(decks, current, &query()))
        .map(|target| target.id);
    // Enter sends to the first deck for the filter as typed, which can be ahead of the list.
    let all_decks = decks.unwrap_or_default();
    let send_target = move |typed: String| {
        if let Some(target) = send_to::target_on_enter(&all_decks, current, &typed) {
            on_send.call((target, board()));
        }
    };
    let empty_line = if query().trim().is_empty() {
        NO_DECKS
    } else {
        NO_MATCH
    };
    let ghosts = send_to::ghost_rows(LISTED());
    let z = layer().map(|z| format!("--overlay-z: {z};"));
    rsx! {
        div { class: if open() { "send-to nav-dropdown-open" } else { "send-to" }, style: z,
            if open() {
                div { class: "nav-dropdown-backdrop send-to-backdrop", onclick: move |_| close.call(()) }
            }
            div {
                id: POPUP_ID,
                class: "nav-dropdown-content send-to-popup",
                role: "dialog",
                "aria-label": TITLE,
                "aria-hidden": if open() { "false" } else { "true" },
                div { class: "send-to-body",
                    div { class: "send-to-head",
                        span { class: "stat-chip stat-chip-p1 chip-row-label", {TITLE} }
                        div { class: "chip-row send-to-boards",
                            for choice in BOARDS {
                                Chip {
                                    key: "{send_to::chip_label(choice)}",
                                    selected: board() == choice,
                                    onclick: move |_| board.set(choice),
                                    {send_to::chip_label(choice)}
                                }
                            }
                        }
                    }
                    if filter {
                        div {
                            class: "send-to-filter",
                            // The page's own Escape only lets go of a field, so Escape here closes the
                            // popup in one press.
                            onkeydown: move |event: KeyboardEvent| {
                                if event.key() == Key::Escape {
                                    close.call(());
                                }
                            },
                            PickerSearch {
                                id: SEARCH_ID,
                                placeholder: SEARCH_PLACEHOLDER,
                                query,
                                on_enter: send_target,
                            }
                        }
                    }
                    div { class: "send-to-list",
                        match shown {
                            None => rsx! {
                                div { class: "send-to-ghosts", "aria-busy": "true", "aria-label": LOADING,
                                    for row in 0..ghosts {
                                        span { key: "{row}", class: "chip send-to-ghost",
                                            span { class: "skeleton-bar send-to-ghost-bar" }
                                        }
                                    }
                                }
                            },
                            Some(shown) if shown.is_empty() => rsx! {
                                span { class: "chip-unselected send-to-empty", {empty_line} }
                            },
                            Some(shown) => rsx! {
                                {shown.into_iter().map(|target| {
                                    let id = target.id;
                                    let name = target.name.clone();
                                    rsx! {
                                        PickerChoice { key: "{id}", target: target_id == Some(id),
                                            Chip {
                                                selected: false,
                                                onclick: move |_| on_send.call((target.clone(), board())),
                                                "{name}"
                                            }
                                        }
                                    }
                                })}
                            },
                        }
                    }
                }
            }
        }
    }
}
