//! The foil sheen over a card image: a rainbow wash for foil, a softer colorless one for etched
//! foil, nothing for matte paper.
//!
//! Every card image draws one through [`CardSheen`], placed last inside the image's own box (a
//! positioned box the image fills), so the sheen lies exactly over the art. Which finish shows is
//! the host's call: the copy's own finish where its deck entry records one, else the printing's
//! ([`Finish::of`]). Small images hold it still; big ones let it drift slowly, as light moves over
//! a foil ([`SheenMotion`]). Reduced motion holds every sheen still, and the Foil effect setting
//! off (`foil-effect-off` on the root) hides them all, as it does the lift's. The rules are in
//! `assets/magic.css`.
//!
//! A deck's page provides its copies' finishes as [`CopyFinishes`]; an image whose host passes
//! no finish shows its printing's copy from there ([`use_shown_finish`]), so the lift, the details
//! drawer and a row agree on how one deck card shines.

use std::cell::Cell;
use std::collections::HashMap;
use std::rc::Rc;

use dioxus::prelude::*;
use uuid::Uuid;
use zwipe_core::domain::card::card_finish::CardFinish;
use zwipe_core::domain::card::scryfall_data::ScryfallData;
use zwipe_core::domain::deck::DeckEntry;
use zwipe_ui::card::finish::Finish;

/// The finish of each copy a deck holds, by its printing's Scryfall id, as each entry shows it
/// ([`zwipe_core::domain::deck::DeckCard::shown_finish`]). A deck's page provides it, a memo of
/// [`copy_finishes`] over its entries.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CopyFinishes(pub Memo<HashMap<Uuid, CardFinish>>);

/// Each entry's copy finish by its printing's Scryfall id, as [`CopyFinishes`] holds them.
#[must_use]
pub fn copy_finishes<'a>(
    entries: impl IntoIterator<Item = &'a DeckEntry>,
) -> HashMap<Uuid, CardFinish> {
    entries
        .into_iter()
        .map(|e| {
            (
                e.deck_card.scryfall_data_id,
                e.deck_card.shown_finish(&e.card.scryfall_data),
            )
        })
        .collect()
}

/// Provides [`CopyFinishes`] for a screen that swipes a deck's cards, from the [`copy_finishes`]
/// `held` reads off its model. A card swiped out of the deck keeps the finish it had there, so it
/// shines until it has flown off. Call it unconditionally, as a hook.
pub fn use_pile_finishes(mut held: impl FnMut() -> HashMap<Uuid, CardFinish> + 'static) {
    // Kept by a hook: the memo takes this call's closure again on each render.
    let mut seen = use_hook(|| CopyValue::new(HashMap::new()));
    let finishes = use_memo(move || {
        seen.write().extend(held());
        seen.cloned()
    });
    use_context_provider(|| CopyFinishes(finishes));
}

/// The finish an image of `card` shows: `finish` where the host gives one, else the copy's from
/// the page's [`CopyFinishes`] where the deck holds that printing, else the printing's own
/// ([`Finish::of`]). Call it unconditionally, as a hook.
pub fn use_shown_finish(card: &ScryfallData, finish: Option<Finish>) -> Finish {
    let copies = try_use_context::<CopyFinishes>();
    CopyFinishes::shown(copies, card, finish)
}

/// The finish of the copy of `card` the page's deck holds ([`CopyFinishes`]), else the printing's
/// default copy, whose prices a price chip shows. Call it unconditionally, as a hook.
pub fn use_copy_finish(card: &ScryfallData) -> CardFinish {
    CopyFinishes::finish_of(try_use_context::<CopyFinishes>(), card)
}

impl CopyFinishes {
    /// [`use_shown_finish`] for a host that read the context already, as a loop over many
    /// cards does: `finish`, else the copy's in `copies`, else the printing's own.
    #[must_use]
    pub fn shown(copies: Option<Self>, card: &ScryfallData, finish: Option<Finish>) -> Finish {
        finish.unwrap_or_else(|| Finish::shown(card, copies.and_then(|c| c.copy_of(card))))
    }

    /// [`use_copy_finish`] for a host that read the context already: the copy's finish in
    /// `copies`, else the printing's default copy.
    #[must_use]
    pub fn finish_of(copies: Option<Self>, card: &ScryfallData) -> CardFinish {
        copies
            .and_then(|c| c.copy_of(card))
            .unwrap_or_else(|| CardFinish::default_for(card))
    }

    /// The finish of the deck's copy of `card`, `None` where the deck doesn't hold that printing.
    fn copy_of(self, card: &ScryfallData) -> Option<CardFinish> {
        self.0.read().get(&card.id).copied()
    }
}

/// Whether a sheen holds still or drifts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum SheenMotion {
    /// Held still: rows, thumbnails, stacks and grids, where many show at once.
    #[default]
    Still,
    /// Drifting slowly across the card and back: one big card on its own (a swipe card, a card's
    /// page, the printing picker's middle card).
    Drift,
}

impl SheenMotion {
    /// The `data-motion` value the stylesheet keys the drift on.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Still => "still",
            Self::Drift => "drift",
        }
    }
}

/// The sheen for `finish` moving as `motion` says, or nothing for [`Finish::Matte`]. Put it last
/// inside the image's positioned box; it takes no pointer events and hides from screen readers.
///
/// A sheen that turns on or off while the image stays (a Foil toggle in the Printings sheet)
/// fades in or out rather than snapping where its host eases it (`assets/magic.css`): once it has shone, the layer stays with its last shine
/// and fades to nothing for matte, and one that first shines after the
/// image was drawn fades in from nothing. Under reduced motion it changes at once.
#[component]
pub fn CardSheen(finish: Finish, #[props(default)] motion: SheenMotion) -> Element {
    let first = use_hook(|| finish);
    let last = use_hook(|| Rc::new(Cell::new(SheenLayer::default())));
    let layer = last.get().next(finish);
    last.set(layer);
    let Some(shine) = layer.shine else {
        return rsx! {};
    };
    rsx! {
        span {
            class: "card-sheen",
            "data-finish": shine.name(),
            "data-motion": motion.name(),
            "data-lit": if layer.lit { "on" } else { "off" },
            "data-fades-in": (first == Finish::Matte).then_some("true"),
            "aria-hidden": "true",
        }
    }
}

/// What a [`CardSheen`] draws: the shine its layer shows, and whether that shine is lit. A layer
/// that has shone keeps its last shine unlit, so it can fade out over the image instead of
/// vanishing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
struct SheenLayer {
    /// The shine the layer draws, `None` until the card first shines.
    shine: Option<Finish>,
    /// Whether it shows; unlit, it has faded to nothing.
    lit: bool,
}

impl SheenLayer {
    /// The layer after the card's finish becomes `finish`: lit in it where it shines, else this
    /// layer's shine unlit.
    const fn next(self, finish: Finish) -> Self {
        match finish {
            Finish::Matte => Self {
                shine: self.shine,
                lit: false,
            },
            Finish::Foil | Finish::Etched => Self {
                shine: Some(finish),
                lit: true,
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CARD_JSON: &str = include_str!("../../zwipe-ui/src/test_support/card.json");

    /// The fixture card's finish as a foil copy, on the screen's own deck until it is swiped out.
    #[component]
    fn FoilPile() -> Element {
        let card: zwipe_core::domain::card::Card = serde_json::from_str(CARD_JSON).unwrap();
        let id = card.scryfall_data.id;
        let mut in_deck = use_signal(|| true);
        let mut drawn_again = use_signal(|| false);
        use_pile_finishes(move || {
            let held = in_deck().then_some((id, CardFinish::Foil));
            held.into_iter().collect()
        });
        // The screen draws again before the swipe, as one that has loaded has.
        use_effect(move || {
            if drawn_again() {
                in_deck.set(false);
            } else {
                drawn_again.set(true);
            }
        });
        rsx! {
            Shown { card: card.scryfall_data, in_deck: in_deck(), drawn_again: drawn_again() }
        }
    }

    #[component]
    fn Shown(card: ScryfallData, in_deck: bool, drawn_again: bool) -> Element {
        let finish = use_shown_finish(&card, None);
        rsx! { "{finish:?} in deck {in_deck}, drawn again {drawn_again}" }
    }

    #[test]
    fn a_pile_s_foil_copy_shines_and_still_does_once_swiped_out_of_the_deck() {
        let mut dom = VirtualDom::new(FoilPile);
        dom.rebuild_in_place();
        assert_eq!(
            dioxus_ssr::render(&dom),
            "Foil in deck true, drawn again false"
        );
        for _ in 0..4 {
            dom.process_events();
            dom.render_immediate(&mut dioxus::dioxus_core::NoOpMutations);
        }
        assert_eq!(
            dioxus_ssr::render(&dom),
            "Foil in deck false, drawn again true"
        );
    }

    #[test]
    fn a_card_that_never_shines_draws_no_layer() {
        let layer = SheenLayer::default().next(Finish::Matte);
        assert_eq!(layer.shine, None, "{layer:?}");
    }

    #[test]
    fn turning_foil_off_keeps_the_foil_layer_to_fade_out() {
        let lit = SheenLayer::default().next(Finish::Foil);
        assert_eq!(
            lit,
            SheenLayer {
                shine: Some(Finish::Foil),
                lit: true
            }
        );
        let off = lit.next(Finish::Matte);
        assert_eq!(
            off,
            SheenLayer {
                shine: Some(Finish::Foil),
                lit: false
            },
            "fades, not gone"
        );
        assert_eq!(off.next(Finish::Foil), lit, "back on, lit again");
    }

    /// A sheen drawn first as `from`, then as `to`.
    fn drawn_after(from: Finish, to: Finish) -> String {
        #[component]
        fn Picked(from: Finish, to: Finish) -> Element {
            let mut finish = use_signal(|| from);
            use_effect(move || finish.set(to));
            rsx! {
                CardSheen { finish: finish() }
            }
        }
        let mut dom = VirtualDom::new_with_props(Picked, PickedProps { from, to });
        dom.rebuild_in_place();
        for _ in 0..4 {
            dom.process_events();
            dom.render_immediate(&mut dioxus::dioxus_core::NoOpMutations);
        }
        dioxus_ssr::render(&dom)
    }

    #[test]
    fn only_a_shine_picked_from_matte_fades_in() {
        let from_matte = drawn_after(Finish::Matte, Finish::Foil);
        assert!(from_matte.contains("data-fades-in"), "{from_matte}");
        let from_foil = drawn_after(Finish::Foil, Finish::Etched);
        assert!(from_foil.contains(r#"data-finish="etched""#), "{from_foil}");
        assert!(!from_foil.contains("data-fades-in"), "{from_foil}");
    }

    /// A browser without `@starting-style` fades the first shine in with a keyframe, which
    /// reduced motion turns off.
    #[test]
    fn the_first_shine_fades_in_without_starting_style() {
        const HOSTS: [&str; 3] = [
            ".cover-flow-card > .card-sheen[data-fades-in]",
            ".carousel-card-image .card-sheen[data-fades-in]",
            ".foil-example-face > .card-sheen[data-fades-in]",
        ];
        let css = include_str!("../assets/magic.css");
        let (_, fallback) = css
            .split_once("@supports not (transition-behavior: allow-discrete) {")
            .expect("the fallback");
        let (fallback, after) = fallback.split_once("\n}\n").expect("its end");
        assert!(
            fallback.contains("animation: card-sheen-in 250ms var(--ease-enter);"),
            "{fallback}"
        );
        assert!(css.contains("@keyframes card-sheen-in {"));
        let still = after
            .split("@media (prefers-reduced-motion: reduce) {")
            .skip(1)
            .filter_map(|block| block.split_once("\n}\n"))
            .map(|(block, _)| block)
            .find(|block| block.contains(HOSTS[0]))
            .expect("reduced motion's rule, after the fallback it turns off");
        let (_, rule) = still.split_once(HOSTS[0]).expect("the rule");
        let (rule, _) = rule.split_once('}').expect("its end");
        assert!(rule.contains("animation: none;"), "{rule}");
        for host in HOSTS {
            assert!(fallback.contains(host), "{host} snaps on");
            assert!(still.contains(host), "{host} moves under reduced motion");
        }
    }

    #[test]
    fn switching_to_etched_shows_the_etched_shine() {
        let layer = SheenLayer::default()
            .next(Finish::Foil)
            .next(Finish::Etched);
        assert_eq!(
            layer,
            SheenLayer {
                shine: Some(Finish::Etched),
                lit: true
            }
        );
        let off = layer.next(Finish::Matte);
        assert_eq!(off.shine, Some(Finish::Etched), "fades out as etched");
    }
}
