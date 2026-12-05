//! Send to: a card added to another of the user's decks from wherever it shows. The Send to
//! button sits in a card's details, the deck page's opened rows and the card page's dock; the
//! dock (or the button, outside a dock) turns into a small popup that leads with the boards as
//! chips and wraps the decks under them as chips, most recently changed first. A tap on a deck sends
//! the card and closes the popup. The client provides [`SendTo`] above its signed-in screens and
//! does the fetching and the write; where it isn't provided, as on zwipe.net, the button draws
//! nothing.
//!
//! The copy sent has a finish. A deck's page registers its copies' finishes with
//! [`use_send_to_copies`], so a card sent from it goes in the finish its copy has; elsewhere it
//! goes in the printing's default. Where the printing comes in more than one finish, the popup's
//! head shows them as chips under the boards ([`crate::FinishChips`]).

use dioxus::prelude::*;
use uuid::Uuid;
use zwipe_core::domain::card::Card;
use zwipe_core::domain::card::card_finish::CardFinish;
use zwipe_core::domain::deck::Board;
use zwipe_core::http::contracts::deck_card::HttpCreateDeckCard;
use zwipe_ui::send_to::{self, BOARDS, LOADING, NO_DECKS, TITLE, Target};

use crate::{CardIconButton, Chip, CopyFinishes, FinishChips, Panel, use_overlay_back_action};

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
    /// The finish the copy goes in, as the popup's finish chips last set it; `None` for the
    /// printing's default.
    pub finish: Signal<Option<CardFinish>>,
    /// The copies' finishes of the deck page showing, which [`use_send_to_copies`] registers.
    pub copies: Signal<Option<CopyFinishes>>,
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
            mut finish,
            copies,
        } = self;
        // A card on the deck page showing goes in its copy's finish.
        let copy = (*copies.peek())
            .and_then(|CopyFinishes(map)| map.peek().get(&card.scryfall_data.id).copied());
        finish.set(copy);
        sending.set(Some(card));
        naming.set(picked);
        open.set(true);
    }

    /// The add that sends one copy of `card` to `board`, in the finish chosen where the printing
    /// is sold in it, else the printing's default.
    #[must_use]
    pub fn request(self, card: &Card, board: Board) -> HttpCreateDeckCard {
        let finish = CardFinish::or_default_for(*self.finish.peek(), &card.scryfall_data);
        HttpCreateDeckCard::new(
            &card.scryfall_data,
            1,
            Some(board.display_name().to_owned()),
        )
        .with_finish(Some(finish))
    }
}

/// Registers `finishes`, a deck page's copies, with the [`SendTo`] above it while the page is
/// mounted, so a card sent from the page goes in its copy's finish. Does nothing where the client
/// provides no [`SendTo`].
pub fn use_send_to_copies(finishes: CopyFinishes) {
    let send_to = try_use_context::<SendTo>();
    use_hook(move || {
        if let Some(SendTo { mut copies, .. }) = send_to {
            copies.set(Some(finishes));
        }
    });
    use_drop(move || {
        // A page mounted after this one keeps what it registered.
        if let Some(SendTo { mut copies, .. }) = send_to
            && *copies.peek() == Some(finishes)
        {
            copies.set(None);
        }
    });
}

/// The board the next send goes to: the one last picked, kept for the session.
static BOARD: GlobalSignal<Board> = Signal::global(|| Board::Deck);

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

/// Starts a new deck with a card as its commander, through the client's create gate. A client provides it beside [`SendTo`] so every card's details carry Create deck next to Send to.
#[derive(Clone, Copy)]
#[expect(
    missing_debug_implementations,
    reason = "a context holding a callback, which has no Debug"
)]
pub struct CreateDeckFrom(pub Callback<Card>);

/// The label of the button that starts a deck with the card as commander.
pub const CREATE_DECK: &str = "Create deck";

/// Create deck for `card`, when [`CreateDeckFrom`] is provided and the card can lead a Commander deck; nothing otherwise.
#[component]
pub fn CreateDeckButton(card: Card) -> Element {
    let Some(create) = try_use_context::<CreateDeckFrom>() else {
        return rsx! {};
    };
    if !zwipe_ui::deck::can_lead(&card) {
        return rsx! {};
    }
    rsx! {
        CardIconButton {
            label: CREATE_DECK,
            path: crate::USER_PLUS,
            action: "create-deck",
            on_click: move |()| create.0.call(card.clone()),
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
/// while open, it only places the popup. Reduced motion skips the growth.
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
    const list = pop.querySelector('.send-to-body > .panel-body');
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

/// The morph both ways, installed once per page. `face` copies the source's buttons into the
/// popup. `morph` grows the popup out of the source's box (`open`) or shrinks it back in
/// (`close`), holding the picker at its full size underneath so nothing reflows, with the box's
/// background, border and corner radius going from the source's to the panel's and back, so the
/// close ends on the source's own box and corner. `close` runs the popup back into its source and
/// starts straight from the input (the close button, the click-away layer, a deck, or Escape),
/// ahead of the app's state, so it moves on the next frame. A source off screen, or reduced
/// motion, closes it at once.
const MORPH_JS: &str = r"if (!window.__zwipeSendTo || !window.__zwipeSendTo.morph) {
  const S = window.__zwipeSendTo || (window.__zwipeSendTo = {});
  const MS = 240, FRAME = 17, EASE = 'cubic-bezier(0.23, 1, 0.32, 1)', CLOSE_EASE = 'cubic-bezier(0.25, 0.46, 0.45, 0.94)';
  S.face = (pop, src, up) => {
    const face = document.createElement('div');
    const dock = src.classList.contains('action-dock');
    face.className = 'send-to-face' + (up ? ' send-to-face-up' : '') + (dock ? ' send-to-face-dock' : ' send-to-face-fill');
    face.setAttribute('aria-hidden', 'true');
    face.innerHTML = dock ? src.innerHTML : src.outerHTML;
    face.querySelectorAll('[data-action], [id]').forEach((e) => { e.removeAttribute('data-action'); e.removeAttribute('id'); });
    face.querySelectorAll('.send-to-source, .send-to-landing').forEach((e) => e.classList.remove('send-to-source', 'send-to-landing'));
    // A dock's buttons have no frame of their own, so the copy sits in the corner at the dock's
    // size. A lone button's frame is the popup's own border by the end, so its copy is only
    // what's inside it, filling the box with its icon centered.
    if (dock) { const r = src.getBoundingClientRect(); face.style.width = r.width + 'px'; face.style.height = r.height + 'px'; }
    pop.appendChild(face);
    return face;
  };
  // Shows the source again in the same frame its face goes, with its own transitions held so
  // it doesn't fade in a second time.
  S.land = (src) => {
    src.style.transition = 'none';
    src.classList.remove('send-to-source', 'send-to-landing');
    void src.offsetWidth;
    src.style.transition = '';
  };
  S.close = () => {
    const pop = document.getElementById('send-to-popup');
    if (!pop || !pop.classList.contains('send-to-placed') || pop.classList.contains('send-to-closing')) return;
    if (S.end) S.end();
    const src = S.source;
    const shown = src && src.isConnected && (() => { const r = src.getBoundingClientRect(); return r.width > 0 && r.height > 0 && r.bottom > 0 && r.top < innerHeight; })();
    if (!shown || matchMedia('(prefers-reduced-motion: reduce)').matches) {
      pop.classList.remove('send-to-placed');
      if (src) S.land(src);
      return;
    }
    pop.classList.add('send-to-closing');
    const vw = document.documentElement.clientWidth;
    const up = pop.classList.contains('send-to-up');
    const at = { r: src.getBoundingClientRect(), right: vw - parseFloat(pop.style.right || '0'), up };
    const face = S.face(pop, src, up);
    // Until its face has landed the source stays unseen but takes taps, so a tap on it mid-close
    // reopens.
    src.style.transition = 'none';
    src.classList.add('send-to-landing');
    src.classList.remove('send-to-source');
    S.morph(pop, pop.querySelector('.send-to-body'), face, at, 'close');
  };
  // The close starts in the input's own event, ahead of the app's state catching up, so it moves
  // on the next frame: the close button, the click-away layer, a deck (a send) and Escape.
  const out = () => { const pop = document.getElementById('send-to-popup'); return pop && pop.classList.contains('send-to-placed') && !pop.classList.contains('send-to-closing'); };
  document.addEventListener('click', (e) => { if (out() && e.target instanceof Element && e.target.closest('.send-to-close, .send-to-backdrop, .send-to-list .chip:not(.send-to-ghost)')) S.close(); }, true);
  document.addEventListener('keydown', (e) => { if (e.key === 'Escape' && out()) S.close(); }, true);
  S.morph = (pop, body, face, at, way) => {
    const r = at.r, shift = r.right - at.right;
    const own = getComputedStyle(pop), theirs = S.source ? getComputedStyle(S.source) : own;
    const clear = (c) => c === 'transparent' || /rgba\(.*,\s*0\)$/.test(c);
    const tint = (prop) => clear(theirs[prop]) ? own[prop] : theirs[prop];
    const full = { width: pop.offsetWidth + 'px', height: pop.offsetHeight + 'px', transform: 'none', backgroundColor: own.backgroundColor, borderColor: own.borderTopColor, borderRadius: own.borderTopLeftRadius };
    const small = { width: r.width + 'px', height: r.height + 'px', transform: 'translateX(' + shift + 'px)', backgroundColor: tint('backgroundColor'), borderColor: tint('borderTopColor'), borderRadius: theirs.borderTopLeftRadius };
    body.style.width = pop.clientWidth + 'px'; body.style.height = pop.clientHeight + 'px';
    pop.classList.add('send-to-morphing');
    const opening = way === 'open';
    // The open bursts out of the source. The close moves from its first frame and slows into the
    // source, and its fades follow the box's progress (the easing is the effect's, so keyframe
    // offsets are distances, not times): the panel's contents fade over the first 55% of the way
    // back, leaving its outline to shrink onto the source's frame, and the source's face fills in
    // over the last 10%, landing with the box.
    const timing = { duration: MS, easing: opening ? EASE : CLOSE_EASE, fill: 'forwards' };
    const box = pop.animate(opening ? [small, full] : [full, small], { ...timing, fill: 'none' });
    const show = body.animate(opening ? [{ opacity: 0 }, { opacity: 0, offset: 0.1 }, { opacity: 1, offset: 0.6 }, { opacity: 1 }] : [{ opacity: 1 }, { opacity: 0, offset: 0.55 }, { opacity: 0 }], timing);
    const hide = face.animate(opening ? [{ opacity: 1 }, { opacity: 0, offset: 0.35 }, { opacity: 0 }] : [{ opacity: 0 }, { opacity: 0, offset: 0.9 }, { opacity: 1 }], timing);
    let done = false;
    // The close counts from the input's frame, not the next one, so the first frame drawn after
    // the input already shows it moving. A frame that comes late moves it on by one frame's worth,
    // not by the time it took, so a page slow to draw plays the whole close rather than skip ahead.
    if (!opening) {
      const all = [box, show, hide];
      let last = document.timeline.currentTime;
      all.forEach((a) => { a.startTime = last; });
      const step = (t) => {
        if (done) return;
        if (t - last > 2 * FRAME) { const start = box.startTime + (t - last - FRAME); all.forEach((a) => { a.startTime = start; }); }
        last = t;
        requestAnimationFrame(step);
      };
      requestAnimationFrame(step);
    }
    const end = () => {
      if (done) return; done = true;
      [box, show, hide].forEach((a) => a.cancel());
      face.remove();
      body.style.width = ''; body.style.height = '';
      pop.classList.remove('send-to-morphing');
      if (!opening) { pop.classList.remove('send-to-closing', 'send-to-placed'); if (S.source) S.land(S.source); }
      if (S.end === end) S.end = null;
    };
    S.end = end;
    box.finished.then(end, () => {});
  };
}";

/// Runs the popup back into its source as the app closes it, unless the input already started
/// that (see [`MORPH_JS`]). Nothing happens unless the popup is out.
const CLOSE_JS: &str =
    r"window.__zwipeSendTo && window.__zwipeSendTo.close && window.__zwipeSendTo.close();";

/// Notes the deck list's height once the decks have loaded, so the next opening's ghost chips
/// hold that height and the popup keeps its size as the decks arrive.
const RECORD_JS: &str = r"requestAnimationFrame(() => {
  const list = document.querySelector('#send-to-popup .send-to-list');
  if (!list || list.querySelector('.send-to-ghosts')) return;
  const s = getComputedStyle(list);
  const S = window.__zwipeSendTo || (window.__zwipeSendTo = {});
  S.listHeight = list.getBoundingClientRect().height - parseFloat(s.paddingTop) - parseFloat(s.paddingBottom);
});";

/// The Send to popup, open while `open`: a small [`Panel`] on the panel background that grows out
/// of what opened it (the dock, or the button) and runs back into it as it closes, with a
/// click-away layer under it. Its head is a panel head: the close button (as Escape does), the
/// [`TITLE`] and the board chips (Main by default, then the last one picked). Under the panel's
/// rule come `decks` (`None` while they load) less `current`, the deck the user is on, as chips
/// that wrap centered, in the order given. While the decks load it draws ghost chips that hold
/// the height the decks took last time, so its size doesn't jump as they arrive. Its decks scroll
/// once it reaches the room it has. A tap on a deck calls `on_send` with it and the board. It
/// stays mounted while closed so it can run back in.
#[component]
pub fn SendToPopup(
    open: Signal<bool>,
    decks: Option<Vec<Target>>,
    current: Option<Uuid>,
    on_send: EventHandler<(Target, Board)>,
    /// The card it sends and the finish chosen for its copy, for the finish chips; left out, the
    /// popup offers no finish.
    #[props(default)]
    card: Option<Card>,
    #[props(default)] finish: Option<Signal<Option<CardFinish>>>,
) -> Element {
    let shown_finish = card
        .as_ref()
        .zip(finish)
        .map(|(c, f)| CardFinish::or_default_for(f(), &c.scryfall_data));
    let choose = use_callback(move |picked: CardFinish| {
        if let Some(mut finish) = finish {
            finish.set(Some(picked));
        }
    });
    let mut board = BOARD.signal();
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
    use_effect(move || {
        if open() {
            document::eval(OPEN_JS);
        } else {
            document::eval(CLOSE_JS);
        }
    });
    let shown = decks
        .as_deref()
        .map(|decks| send_to::targets(decks, current, ""));
    let ghosts = send_to::ghost_rows(LISTED());
    let z = layer().map(|z| format!("--overlay-z: {z};"));
    rsx! {
        div { class: if open() { "send-to nav-dropdown-open" } else { "send-to" }, style: z,
            if open() {
                div { class: "nav-dropdown-backdrop send-to-backdrop", onclick: move |_| close.call(()) }
            }
            div {
                id: POPUP_ID,
                class: "send-to-popup",
                role: "dialog",
                "aria-label": TITLE,
                "aria-hidden": if open() { "false" } else { "true" },
                Panel {
                    class: "send-to-body",
                    title_bar: rsx! {
                        div { class: "send-to-head",
                            button {
                                r#type: "button",
                                class: "sheet-close send-to-close",
                                "aria-label": "Close",
                                onclick: move |_| close.call(()),
                                "\u{00d7}"
                            }
                            h2 { class: "panel-title", {TITLE} }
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
                            if let (Some(card), Some(finish)) = (card, shown_finish) {
                                FinishChips { card, finish, on_choose: choose }
                            }
                        }
                    },
                    div { class: "send-to-list",
                        match shown {
                            None => rsx! {
                                div { class: "send-to-ghosts", "aria-busy": "true", "aria-label": LOADING,
                                    for row in 0..ghosts {
                                        span { key: "{row}", class: "chip skeleton-bar skeleton-chip send-to-ghost" }
                                    }
                                }
                            },
                            Some(shown) if shown.is_empty() => rsx! {
                                span { class: "chip-unselected send-to-empty", {NO_DECKS} }
                            },
                            Some(shown) => rsx! {
                                {shown.into_iter().map(|target| {
                                    let id = target.id;
                                    let name = target.name.clone();
                                    rsx! {
                                        Chip {
                                            key: "{id}",
                                            selected: false,
                                            onclick: move |_| on_send.call((target.clone(), board())),
                                            "{name}"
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

#[cfg(test)]
mod tests {
    use super::MORPH_JS;

    /// The close's start: its three animations, the frame step and its first call.
    fn close_start() -> Vec<&'static str> {
        MORPH_JS
            .lines()
            .skip_while(|line| !line.contains("const all = [box, show, hide]"))
            .take(12)
            .collect()
    }

    fn has(start: &[&str], text: &str) -> bool {
        start.iter().any(|line| line.contains(text))
    }

    #[test]
    fn the_close_counts_from_the_input_frame() {
        let start = close_start();
        assert!(
            has(&start, "let last = document.timeline.currentTime"),
            "{start:?}"
        );
        assert!(has(&start, "a.startTime = last"), "{start:?}");
    }

    #[test]
    fn a_late_frame_moves_the_close_by_one_frame() {
        let start = close_start();
        assert!(has(&start, "if (t - last > 2 * FRAME)"), "{start:?}");
        assert!(
            has(&start, "box.startTime + (t - last - FRAME)"),
            "{start:?}"
        );
        assert!(has(&start, "if (done) return;"), "{start:?}");
        assert!(MORPH_JS.contains("FRAME = 17"), "a frame at 60 Hz");
    }
}
