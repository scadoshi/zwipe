//! Home's hand: real cards fanned in an arc across the page, one per area, each a link into it.
//!
//! Each card wears a small label chip naming its area, straddling the card's top edge at its left,
//! drawn over the neighboring cards so its words always show. Under a mouse or keyboard focus a
//! card lifts out of the hand and straightens, leans toward the pointer with the shared hover
//! tilt, and its chip moves to center above it, saying more where there is more to say (the
//! deck's name, the set's name, "Featured card"). A click or Enter goes there. On a
//! touch screen the first tap lifts a card and the second goes. A hand of more than
//! [`NARROW_HAND`] cards shows only its first [`NARROW_HAND`] on a phone. A user with no deck
//! finds a card back at the hand's end holding Create deck. The look is the `.home-hand*` rules
//! in `magic.css`.

use chrono::{DateTime, Utc};
use dioxus::prelude::*;
use orangui::{Button, ButtonVariant};
use zwipe_ui::screens::home::{
    self, Area, Destination, FanPose, Hand, HandCard, NARROW_HAND, countdown, fan_pose,
};

use crate::card_lift::standard_back_url;
use crate::sleep::sleep_ms;
use crate::use_hover_tilt;

/// How often the featured card's countdown ticks, in milliseconds.
const TICK_MS: u32 = 1000;

/// What pressed a card: a finger or a pen lifts the card before it goes, a mouse or a key goes
/// at once.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Press {
    /// A mouse.
    Mouse,
    /// A finger or a pen.
    Touch,
    /// A key, as Enter on a focused card.
    Key,
}

impl Press {
    /// The press for a pointer of `pointer_type`, as a `PointerEvent` names it.
    fn of(pointer_type: &str) -> Self {
        if pointer_type == "mouse" {
            Self::Mouse
        } else {
            Self::Touch
        }
    }
}

/// The custom properties that place a card at `index` in a hand of `count`, wide and on a phone.
fn pose_style(index: usize, count: usize) -> String {
    let wide = fan_pose(index, count);
    let narrow = fan_pose(index, count.min(NARROW_HAND));
    let FanPose { turn_deg, drop_rem } = wide;
    format!(
        "--turn: {turn_deg:.2}deg; --drop: {drop_rem:.2}rem; --turn-narrow: {:.2}deg; --drop-narrow: {:.2}rem;",
        narrow.turn_deg, narrow.drop_rem
    )
}

/// The class of the card at `index`: the hand's card, past the phone's hand when it is, and
/// lifted when tapped.
fn card_class(index: usize, lifted: bool) -> String {
    let mut class = String::from("home-hand-card");
    if index >= NARROW_HAND {
        class.push_str(" home-hand-extra");
    }
    if lifted {
        class.push_str(" lifted");
    }
    class
}

/// The hand for `hand`: its cards fanned, or card shapes while it loads. `href` gives each
/// destination's address for its link, and `on_go` goes there. `on_flavor_expired` fires once
/// when the featured card's countdown reaches zero.
#[component]
pub fn HomeHand(
    hand: Hand,
    href: Callback<Destination, String>,
    on_go: EventHandler<Destination>,
    on_flavor_expired: EventHandler,
) -> Element {
    use_hover_tilt();
    // The card a touch has lifted, which the next tap on it opens.
    let mut lifted: Signal<Option<usize>> = use_signal(|| None);
    // What last pressed a card, cleared by the click it leads to, so an Enter after a touch goes.
    let mut pressed: Signal<Option<Press>> = use_signal(|| None);
    let count = hand.places();
    let narrow = count.min(NARROW_HAND);
    let Hand::Dealt { cards, first_deck } = hand else {
        return rsx! {
            div {
                class: "home-hand home-hand-ghost",
                "aria-hidden": "true",
                style: "--hand-count: {count}; --hand-count-narrow: {narrow};",
                for index in 0..count {
                    div { key: "{index}", class: "home-hand-card", style: pose_style(index, count),
                        span { class: "home-hand-face skeleton-bar" }
                    }
                }
            }
        };
    };
    let back_index = cards.len();
    rsx! {
        ul {
            class: "home-hand",
            "aria-label": home::HAND,
            style: "--hand-count: {count}; --hand-count-narrow: {narrow};",
            onfocusout: move |_| lifted.set(None),
            for (index, card) in cards.into_iter().enumerate() {
                HandLink {
                    key: "{index}-{card.name}",
                    class: card_class(index, lifted() == Some(index)),
                    style: pose_style(index, count),
                    href: href.call(card.destination.clone()),
                    card,
                    onpress: move |press: Press| pressed.set(Some(press)),
                    ongo: move |destination: Destination| {
                        let press = pressed();
                        pressed.set(None);
                        if press == Some(Press::Touch) && lifted() != Some(index) {
                            lifted.set(Some(index));
                        } else {
                            lifted.set(None);
                            on_go.call(destination);
                        }
                    },
                    on_flavor_expired,
                }
            }
            if first_deck {
                li {
                    class: "{card_class(back_index, false)} home-hand-back",
                    style: pose_style(back_index, count),
                    span { class: "home-hand-face",
                        img {
                            class: "home-hand-img",
                            src: standard_back_url(),
                            alt: "",
                            draggable: false,
                        }
                        span { class: "home-hand-back-body",
                            span { class: "home-hand-back-line", {home::FIRST_DECK} }
                            Button {
                                variant: ButtonVariant::Action,
                                primary: true,
                                onclick: move |_| on_go.call(Destination::CreateDeck),
                                {home::NEW_DECK}
                            }
                        }
                    }
                }
            }
        }
    }
}

/// One card in the hand: a list item holding a link named for its area and card, with its image
/// (the card's name in the card's shape when the image fails) and the featured card's countdown
/// under it, and beside the link its label chip in both wordings (the short one while it rests,
/// the full one while lifted). The chips sit outside the link so they can stack over the next
/// card's face. `onpress` says what pressed it; `ongo` is a click or
/// Enter. `on_flavor_expired` fires once when the countdown reaches zero.
#[component]
fn HandLink(
    card: HandCard,
    class: String,
    style: String,
    href: String,
    onpress: EventHandler<Press>,
    ongo: EventHandler<Destination>,
    on_flavor_expired: EventHandler,
) -> Element {
    let mut failed = use_signal(|| false);
    let mut loaded = use_signal(|| false);
    let name = card.accessible_name();
    let destination = card.destination.clone();
    let expires_at = match card.area {
        Area::Featured(at) => Some(at),
        Area::LastDeck(_) | Area::Suggested | Area::Maybeboard | Area::NewestSet(_) => None,
    };
    rsx! {
        li { class, style,
            a {
                class: "home-hand-link",
                href,
                "aria-label": name,
                draggable: false,
                onpointerdown: move |e: PointerEvent| onpress.call(Press::of(&e.pointer_type())),
                onkeydown: move |_| onpress.call(Press::Key),
                onclick: move |e: MouseEvent| {
                    e.prevent_default();
                    ongo.call(destination.clone());
                },
                span { class: "home-hand-face",
                    match card.image.filter(|_| !failed()) {
                        Some(url) => rsx! {
                            img {
                                class: if loaded() { "home-hand-img shown" } else { "home-hand-img" },
                                src: url,
                                alt: "",
                                draggable: false,
                                onload: move |_| loaded.set(true),
                                onerror: move |_| failed.set(true),
                            }
                        },
                        None => rsx! {
                            span { class: "card-proxy home-hand-proxy", "data-proxy-name": "",
                                span { class: "card-proxy-fit",
                                    span { class: "card-proxy-name", "{card.name}" }
                                }
                            }
                        },
                    }
                }
                // Keyed by the expiry, so a new featured card counts down afresh.
                for expires_at in expires_at {
                    Countdown { key: "{expires_at}", expires_at, on_expired: on_flavor_expired }
                }
            }
            // Both wordings are drawn, so the lift crossfades them without a relayout.
            span { class: "home-hand-labels",
                span {
                    class: "stat-chip home-hand-chip home-hand-chip-short",
                    "aria-hidden": "true",
                    {card.area.short_label()}
                }
                span {
                    class: "stat-chip home-hand-chip home-hand-chip-full",
                    "aria-hidden": "true",
                    {card.area.label()}
                }
            }
        }
    }
}

/// The featured card's read-only `mm:ss` chip, counting down to `expires_at` once a second.
/// `on_expired` fires once, on the first tick at or past `expires_at`.
#[component]
fn Countdown(expires_at: DateTime<Utc>, on_expired: EventHandler) -> Element {
    let mut now = use_signal(Utc::now);
    use_future(move || async move {
        let mut expired = false;
        loop {
            sleep_ms(TICK_MS).await;
            let tick = Utc::now();
            now.set(tick);
            if !expired && tick >= expires_at {
                expired = true;
                on_expired.call(());
            }
        }
    });
    rsx! {
        span { class: "stat-chip home-hand-countdown", {countdown(expires_at, now())} }
    }
}

#[cfg(test)]
mod tests {
    use uuid::Uuid;

    use super::*;

    fn card(area: Area, destination: Destination) -> HandCard {
        HandCard {
            area,
            name: "Atraxa".to_owned(),
            image: Some("https://cards.scryfall.io/normal/front/a.jpg".to_owned()),
            destination,
        }
    }

    fn render(hand: Hand) -> String {
        dioxus_ssr::render_element(rsx! {
            HomeHand {
                hand,
                href: Callback::new(|d: Destination| format!("{d:?}")),
                on_go: move |_| {},
                on_flavor_expired: move |()| {},
            }
        })
    }

    #[test]
    fn each_card_is_a_named_link_with_its_area_chip() {
        let html = render(Hand::Dealt {
            cards: vec![
                card(Area::Suggested, Destination::Commanders),
                card(
                    Area::LastDeck("Elves".to_owned()),
                    Destination::Deck(Uuid::nil()),
                ),
            ],
            first_deck: false,
        });
        assert!(
            html.contains(r#"aria-label="Commanders: Atraxa""#),
            "{html}"
        );
        assert!(html.contains(r#"href="Commanders""#), "{html}");
        assert!(
            html.contains(r#"class="stat-chip home-hand-chip home-hand-chip-short" aria-hidden="true">Commanders<"#),
            "{html}"
        );
        assert!(
            html.contains(
                r#"class="stat-chip home-hand-chip home-hand-chip-short" aria-hidden="true">Deck<"#
            ),
            "{html}"
        );
        assert!(
            html.contains(
                r#"class="stat-chip home-hand-chip home-hand-chip-full" aria-hidden="true">Elves<"#
            ),
            "{html}"
        );
        assert_eq!(html.matches("<a ").count(), 2, "{html}");
        assert_eq!(html.matches("<li ").count(), 2, "{html}");
        let link_end = html.find("</a>").expect("a card's link closes");
        let labels = html.find("home-hand-labels").expect("a card has its chips");
        assert!(
            link_end < labels,
            "the chips sit beside the link, outside it: {html}"
        );
        assert!(!html.contains("home-hand-back"), "{html}");
    }

    #[test]
    fn a_new_users_hand_ends_with_the_first_deck_card_back() {
        let html = render(Hand::Dealt {
            cards: vec![card(Area::Suggested, Destination::Commanders)],
            first_deck: true,
        });
        assert!(html.contains("home-hand-back"), "{html}");
        assert!(html.contains(home::FIRST_DECK), "{html}");
        assert!(html.contains(home::NEW_DECK), "{html}");
        assert!(html.contains("backs.scryfall.io"), "{html}");
    }

    #[test]
    fn the_featured_card_carries_its_countdown() {
        let html = render(Hand::Dealt {
            cards: vec![card(Area::Featured(Utc::now()), Destination::Commanders)],
            first_deck: false,
        });
        assert!(html.contains("home-hand-countdown"), "{html}");
        assert!(html.contains("00:00"), "{html}");
    }

    #[test]
    fn the_loading_hand_is_card_shapes_with_no_words() {
        let html = render(Hand::Loading);
        assert!(html.contains(r#"aria-hidden="true""#), "{html}");
        assert_eq!(
            html.matches("home-hand-face skeleton-bar").count(),
            NARROW_HAND,
            "{html}"
        );
        assert!(!html.contains("<a "), "{html}");
        assert!(!html.contains("stat-chip"), "{html}");
    }

    #[test]
    fn only_a_finger_or_a_pen_lifts_before_it_goes() {
        assert_eq!(Press::of("mouse"), Press::Mouse);
        assert_eq!(Press::of("touch"), Press::Touch);
        assert_eq!(Press::of("pen"), Press::Touch);
    }

    #[test]
    fn a_hand_longer_than_five_marks_the_rest_to_hide_on_a_phone() {
        let cards = (0..6)
            .map(|_| card(Area::Suggested, Destination::Commanders))
            .collect();
        let html = render(Hand::Dealt {
            cards,
            first_deck: false,
        });
        assert_eq!(html.matches("home-hand-extra").count(), 1, "{html}");
        assert!(
            html.contains("--hand-count: 6; --hand-count-narrow: 5;"),
            "{html}"
        );
    }
}
