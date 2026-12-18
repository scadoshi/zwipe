//! A shared deck at its public link, `/<owner>/deck/<slug>/<token>`, open to everyone: a signed-in
//! reader keeps their nav, a signed-out one gets the public nav. It is the deck page both sites
//! share, read only: List or Stacks, Group by, Show, Boards, the filter, the group and deck carts,
//! a card's image, printings (to look), details, flip and Meld, the Oracle tags' descriptions and
//! examples, the keys that read, then the stat panels. Only the share token names the deck; the
//! owner and slug move to the deck's current ones in place.

use std::collections::{HashMap, HashSet};

use components::hint::ContentHintDialog;
use components::keys::{ShortcutsList, use_offer_shortcuts};
use components::{
    DeckFacts, DeckHoverKeys, DeckRowHost, DockFilter, LoadFailed, MoreMenu, MoreMenuItem,
    use_deck_hover_keys, use_stack_details,
};
use dioxus::prelude::*;
use uuid::Uuid;
use zwipe_client::{ClientError, ZwipeClient};
use zwipe_core::domain::auth::models::session::Session;
use zwipe_core::domain::card::Card;
use zwipe_core::domain::card::scryfall_data::ScryfallData;
use zwipe_core::domain::card::search_card::card_filter::builder::CardQueryBuilder;
use zwipe_core::domain::card::search_card::card_filter::price_currency::PriceCurrency;
use zwipe_core::domain::card::search_card::group_cards::GroupByOption;
use zwipe_core::domain::deck::deck_metrics::{self, DeckMetrics};
use zwipe_core::domain::deck::{Board, DeckEntry, Format, deck_tag_label};
use zwipe_core::domain::share_link;
use zwipe_core::http::contracts::deck::HttpSharedDeck;
use zwipe_ui::deck::form::Slot;
use zwipe_ui::deck::profile::{DeckInfo, shared_warnings};
use zwipe_ui::deck::view::{DeckView, StatsProfile};
use zwipe_ui::deck::warning;
use zwipe_ui::deck_cards::keys::RowKind;
use zwipe_ui::deck_cards::listing::Listed;
use zwipe_ui::deck_cards::stacks::{CardsView, Reveal};
use zwipe_ui::deck_cards::{self, Boards, Zone, listing};
use zwipe_ui::filter::picker::Sources;
use zwipe_ui::hint::shared_deck as hint_copy;
use zwipe_ui::screens::deck_view::MoreItem;
use zwipe_ui::shortcuts::{self, CardKey, Editable};
use zwipe_ui::{buy, filter};

use crate::inbound::cards::card_keys::send_card;
use crate::inbound::cards::card_row::{CardOverlays, use_card_overlays};
use crate::inbound::cards::otag::{OtagDescribe, OtagExamplesOpen, use_otag_reveals};
use crate::inbound::cards::send_to::{SendToHost, use_send_to};
use crate::inbound::remembered;
use crate::inbound::router::Route;
use crate::inbound::screens::deck::export::SharedExportDrawer;
use crate::inbound::screens::deck::view::body::DeckPageBody;
use crate::inbound::screens::deck::view::cards_layer::use_view_route;
use crate::inbound::screens::deck::view::profile::DeckWarnings;
use crate::inbound::screens::deck::view::sections::{UnpricedEntry, warnings_count};
use crate::inbound::screens::not_found::DeadEnd;
use crate::inbound::session::return_to;
use crate::inbound::shell::{ScreenFrame, nav};

/// The tab's title while the deck loads or when it can't be shown.
const SHARED_DECK_TITLE: &str = "Shared deck";

/// The dead end's title for a share link that opens no deck.
pub(crate) const NOT_SHARED_TITLE: &str = "Deck not shared";

/// The dead end's line for a share link that opens no deck.
pub(crate) const NOT_SHARED_LINE: &str = "This deck is no longer shared. The owner may have stopped sharing it, or the link may be incomplete.";

/// How a shared deck's fetch can fail, from the reader's point of view.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum FetchError {
    /// 404: never shared, or sharing was stopped.
    NotShared,
    /// Anything else, worth a retry.
    Network,
}

impl FetchError {
    /// Whether the link ends on the dead end ([`NOT_SHARED_TITLE`]) rather than a retry.
    pub(crate) fn is_dead_end(&self) -> bool {
        matches!(self, Self::NotShared)
    }
}

/// The deck id a share link's `token` carries. A token that can't parse can't resolve, the same
/// as the server's 404.
fn token_id(token: &str) -> Result<Uuid, FetchError> {
    token.parse::<Uuid>().map_err(|_| FetchError::NotShared)
}

/// The shared deck `token` names. A malformed token ([`token_id`]) and the server's 404 are both
/// [`FetchError::NotShared`].
pub(crate) async fn fetch_shared(
    client: Signal<ZwipeClient>,
    token: &str,
) -> Result<HttpSharedDeck, FetchError> {
    let token = token_id(token)?;
    let http = client.peek().clone();
    http.fetch_shared_deck(token).await.map_err(|e| match e {
        ClientError::NotFound(_) => FetchError::NotShared,
        other @ (ClientError::BadRequest(_)
        | ClientError::Unauthorized(_)
        | ClientError::Forbidden(_)
        | ClientError::UnprocessableEntity(_)
        | ClientError::Conflict(_)
        | ClientError::PayloadTooLarge(_)
        | ClientError::TooManyRequests(_)
        | ClientError::InternalServerError(_)
        | ClientError::Network(_)
        | ClientError::Decode(_)) => {
            tracing::warn!("shared deck failed to load: {other}");
            FetchError::Network
        }
    })
}

/// The shared deck's command zone in its slots.
fn zone_of(deck: &HttpSharedDeck) -> Zone {
    Zone {
        commander: deck.commander.clone(),
        partner: deck.partner_commander.clone(),
        background: deck.background.clone(),
        signature: deck.signature_spell.clone(),
    }
}

/// Whether the shared deck has any card: an entry or a command-zone card.
fn has_cards(deck: &HttpSharedDeck) -> bool {
    !deck.entries.is_empty()
        || deck.commander.is_some()
        || deck.partner_commander.is_some()
        || deck.background.is_some()
        || deck.signature_spell.is_some()
}

/// The shared deck `token` names, at the link that carried `owner` and `slug`. Once it loads, the
/// link moves in place to the deck's current owner and slug when they differ; a server that sends
/// no owner leaves it as it is.
#[component]
pub fn SharedDeck(owner: String, slug: String, token: String, view: Option<DeckView>) -> Element {
    let navigator = use_navigator();
    let on_view = {
        let (owner, slug, token) = (owner.clone(), slug.clone(), token.clone());
        use_view_route(move |view| Route::SharedDeck {
            owner: owner.clone(),
            slug: slug.clone(),
            token: token.clone(),
            view,
        })
    };
    let shown = DeckView::of_route(view);
    let client: Signal<ZwipeClient> = use_context();
    // A signed-out reader who signs in from here comes back to this deck.
    let session: Signal<Option<Session>> = use_context();
    let route = use_route::<Route>();
    use_hook(move || {
        let signed_in = session.peek().as_ref().is_some_and(|s| !s.is_expired());
        if !signed_in {
            return_to::remember(&route);
        }
    });
    let link_token = token.clone();
    // Where this link's Budget pick is kept for the session; a token that can't parse keeps none.
    let budget_slot = token_id(&token).ok().map(remembered::shared_budget_slot);
    let mut result: Resource<Result<HttpSharedDeck, FetchError>> =
        use_resource(use_reactive!(|token| async move {
            fetch_shared(client, &token).await
        }));

    // A stale owner or slug moves to the canonical link, in place.
    let at = (owner, slug);
    use_effect(move || {
        let canonical = match &*result.read() {
            Some(Ok(deck)) => deck
                .owner
                .clone()
                .map(|owner| (owner, share_link::deck_slug(&deck.name))),
            _ => None,
        };
        if let Some((owner, slug)) = canonical
            && at != (owner.clone(), slug.clone())
        {
            navigator.replace(Route::SharedDeck {
                owner,
                slug,
                token: link_token.clone(),
                view,
            });
        }
    });

    // `?` opens the page's hint, whose keyboard button opens the shortcuts sheet on a computer.
    let mut hint_open = use_signal(|| false);
    let on_hint = use_callback(move |()| hint_open.set(true));
    let not_shared = matches!(&*result.read(), Some(Err(e)) if e.is_dead_end());
    let failed = matches!(&*result.read(), Some(Err(e)) if !e.is_dead_end());
    let title = match &*result.read() {
        Some(Ok(deck)) => deck.name.clone(),
        _ if not_shared => NOT_SHARED_TITLE.to_owned(),
        _ => SHARED_DECK_TITLE.to_owned(),
    };
    // The dead end's header is its siblings' (Page not found, the dead link's Export): its own
    // title, a back arrow to the screen before or Home, and no hint about a deck that isn't there.
    // The back arrow over the Cards layer leaves the deck the same way.
    let back_out = use_callback(move |()| nav::back_or(navigator, Route::Home {}));

    rsx! {
        // Reachable only by having the link; keep crawlers out of the page itself.
        document::Meta { name: "robots", content: "noindex" }
        ScreenFrame {
            title,
            on_hint: (!not_shared).then_some(on_hint),
            on_back: not_shared.then_some(back_out),
            // The deck's head names it in its own h1 on a wide window and atop the Cards, its ghost
            // holds that place while the deck loads. The dead end's title is the frame's, as Page
            // not found's is: in the page on a wide window, in the header on a phone. A failed load
            // shows the screen's title, over its retry.
            titled: !failed && !not_shared,
            named: !not_shared,
            div { class: "screen-content",
            match &*result.read() {
                None => rsx! { SharedDeckView { deck: None, shown, on_view, on_leave: back_out, on_hint, budget_slot } },
                Some(Err(e)) if e.is_dead_end() => rsx! {
                    DeadEnd { line: NOT_SHARED_LINE }
                },
                Some(Err(_)) => rsx! {
                    div { class: "content-enter web-page shared-deck-note",
                        LoadFailed {
                            message: "Couldn't load this deck",
                            on_retry: move |()| result.restart(),
                        }
                    }
                },
                Some(Ok(deck)) => rsx! {
                    SharedDeckView { deck: Some(deck.clone()), shown, on_view, on_leave: back_out, on_hint, budget_slot }
                },
            }
            }
        }
        ContentHintDialog {
            open: hint_open,
            content: hint_copy::content(),
        }
    }
}

/// The shared deck, read only: the owner's deck page body ([`DeckPageBody`]) with no edit action
/// or Quick add, Warnings read only, Export alone in the head's more options menu, and a dock of
/// the filter and the cart. Until the deck is in (`None`), the body draws its ghosts.
#[component]
fn SharedDeckView(
    deck: Option<HttpSharedDeck>,
    shown: DeckView,
    on_view: Callback<DeckView>,
    on_leave: Callback<()>,
    // What the title's `?` opens, over the page or its Cards.
    on_hint: Callback<()>,
    // Where a Budget pick on this link is kept for the session.
    budget_slot: Option<String>,
) -> Element {
    // The image preview and the printing sheet, to look at only.
    let overlays = use_card_overlays();
    let CardOverlays {
        mut preview,
        mut printing,
    } = overlays;
    // The Oracle tags' descriptions and their example cards.
    let examples = use_otag_reveals("shared-deck");
    let describe_tag = try_use_context::<OtagDescribe>().map(|d| d.0);
    let on_examples = try_use_context::<OtagExamplesOpen>().map(|e| e.0);

    // Export, a drawer over the page.
    let mut export_open = use_signal(|| false);
    // The controls' state, ephemeral per visit.
    let group_by = use_signal(|| GroupByOption::CardType);
    let mut card_filter: Signal<CardQueryBuilder> = use_signal(CardQueryBuilder::default);
    let mut filter_open = use_signal(|| false);
    // The read-only deck page's keys on the shortcuts sheet.
    use_offer_shortcuts(ShortcutsList {
        groups: shortcuts::deck_cards_groups(Editable::No),
        note: None,
        claims_steps: true,
    });
    let boards = use_signal(Boards::default);
    let show_zone = use_signal(|| true);
    let show_tokens = use_signal(|| false);
    let flagged_only = use_signal(|| false);
    let show_art = use_signal(|| true);
    let view = use_signal(|| CardsView::List);
    let collapsed: Signal<HashSet<String>> = use_signal(HashSet::new);
    let selected: Signal<Option<Uuid>> = use_signal(|| None);
    let face = use_signal(|| 0usize);
    let faces: Signal<HashMap<Uuid, usize>> = use_signal(HashMap::new);
    let mut currency = use_signal(PriceCurrency::default);
    // Once per deck, Budget opens on the pick kept for this link this session, else the deck's own
    // currency; a pick holds for the visit and is kept for the session, and the rows price in it.
    let mut opened: Signal<Option<PriceCurrency>> = use_signal(|| None);
    let kept_slot = budget_slot.clone();
    let mut seeded_for: Signal<Option<(Option<String>, String)>> = use_signal(|| None);
    let opening = deck.as_ref().map(|d| {
        (
            (d.owner.clone(), d.name.clone()),
            StatsProfile::from(d).currency(),
        )
    });
    use_effect(use_reactive!(|opening| {
        let Some((key, open_in)) = opening else {
            return;
        };
        if seeded_for.peek().as_ref() != Some(&key) {
            seeded_for.set(Some(key));
            let kept = kept_slot.as_deref().and_then(remembered::kept_budget_pick);
            let open = opening_currency(kept, open_in);
            opened.set(Some(open));
            currency.set(open);
        }
    }));
    use_effect(move || {
        let picked = currency();
        if let (Some(opened), Some(slot)) = (*opened.peek(), budget_slot.as_deref()) {
            remembered::keep_budget_pick(slot, opened, picked);
        }
    });
    // The stacks' reveal and whether the open card's drawer shows.
    let reveal = use_signal(Reveal::default);
    let details_open = use_signal(|| false);
    let stack_details = use_stack_details(reveal, details_open);
    let details = use_context_provider(|| stack_details);
    // An unpriced card's chip opens its details.
    let open_unpriced = use_callback(move |id: Uuid| details.feature(id));

    // The owner's flags, which the tiles mark; the shared page only reads them.
    let flagged = use_memo(use_reactive!(|deck| {
        deck.map_or_default(|d| deck_cards::flagged_ids(&d.entries))
    }));
    use_context_provider(|| components::Flagged(flagged.into()));
    // Each card's image shines as the owner's copy is.
    let finishes = use_memo(use_reactive!(|deck| {
        deck.map_or_default(|d| components::copy_finishes(&d.entries))
    }));
    use_context_provider(|| components::CopyFinishes(finishes));

    // The rows as the owner's deck page lists them, from the same pass, with each card's
    // quantity, board and star.
    let listing_memo = use_memo(use_reactive!(|deck| {
        let Some(deck) = deck else {
            return (Listed::default(), HashMap::new());
        };
        let zone = zone_of(&deck);
        let mut entries: Vec<DeckEntry> = deck.entries.clone();
        zone.strip(&mut entries);
        let applied = card_filter();
        let meta = listing::meta_of(&entries);
        // Narrowed to the owner's flagged cards, the list holds only those, with no command zone.
        let only = flagged_only();
        let shown = deck_cards::shown_flagged(&entries, only);
        let zone = if only { Zone::default() } else { zone };
        let display = deck_cards::pass(&shown, &zone, &applied, group_by());
        let tokens = if show_tokens() && !only {
            deck.tokens
        } else {
            Vec::new()
        };
        let listed = listing::list_rows(&display, &meta, tokens, &applied, boards(), show_zone());
        (listed, meta)
    }));
    // `p`, Shift+P, `i`, `v` and `d` act on the card under the cursor, else the open one, as on
    // every card; `f` opens the filter. Send to serves a reader signed out too, by way of Create
    // account.
    let send_to = use_send_to();
    let navigator = use_navigator();
    use_deck_hover_keys(DeckHoverKeys {
        row_of: Callback::new(move |id: Uuid| {
            let held = listing_memo.peek();
            let (listed, meta) = &*held;
            let row = listed
                .rows
                .iter()
                .find(|r| r.card.scryfall_data.id == id)
                .cloned()?;
            let board = match row.kind {
                RowKind::Board(board) => board,
                RowKind::Main { .. } | RowKind::Zone(_) | RowKind::Token => {
                    listing::board_of(meta, id)
                }
            };
            Some((row, board))
        }),
        faces,
        details: Some(details),
        actions: None,
        on_printing: Callback::new(move |(card, _): (Card, Option<Slot>)| {
            printing.set(Some(card));
        }),
        on_image: Callback::new(move |shown: (ScryfallData, usize)| preview.set(Some(shown))),
        other_keys: Some(Callback::new(
            move |key: String| match shortcuts::card_key(&key) {
                Some(CardKey::Filter) => filter_open.set(true),
                Some(CardKey::FilterByName) => components::open_at_name(filter_open),
                _ => {}
            },
        )),
        on_send: Some(Callback::new(move |card: Card| {
            send_card(send_to, navigator, card);
        })),
    });

    let host = DeckRowHost {
        on_image: Some(Callback::new(move |shown: (ScryfallData, usize)| {
            preview.set(Some(shown));
        })),
        on_printing: None,
        on_view_printing: Some(Callback::new(move |card: Card| printing.set(Some(card)))),
        describe_tag,
        on_examples,
    };
    let (listed, meta) = listing_memo();
    let on_reset_filter = use_callback(move |()| card_filter.set(CardQueryBuilder::default()));
    let Some(deck) = deck else {
        return rsx! {
            DeckPageBody {
                loaded: false,
                name: None,
                facts: None,
                featured: Vec::new(),
                format: None,
                listing: listed,
                meta,
                group_by,
                show_tokens: None,
                show_zone: None,
                show_art,
                boards,
                has_maybe: false,
                has_side: false,
                view,
                collapsed,
                selected,
                face,
                faces,
                details,
                filter: card_filter,
                filter_open,
                on_reset_filter,
                sources: Sources::default(),
                row_currency: PriceCurrency::Usd,
                currency,
                stats: None,
                metrics: None,
                land_target: None,
                deck_buy: None,
                actions: None,
                host,
                drawer_host: host,
                overlays,
                examples,
                shown,
                on_view,
                on_leave,
                cards_hint: on_hint,
            }
        };
    };

    // The command zone in its slots, and every board's entries without it.
    let zone = zone_of(&deck);
    let mut entries: Vec<DeckEntry> = deck.entries.clone();
    zone.strip(&mut entries);
    let mainboard: Vec<DeckEntry> = entries
        .iter()
        .filter(|e| e.deck_card.board == Board::Deck)
        .cloned()
        .collect();
    let has_maybe = entries.iter().any(|e| e.deck_card.board.is_maybeboard());
    let has_side = entries.iter().any(|e| e.deck_card.board.is_sideboard());
    let is_oathbreaker = deck
        .format
        .as_ref()
        .is_some_and(Format::has_signature_spell);
    let featured = deck_cards::featured(&zone, &mainboard, is_oathbreaker);
    let sources = Sources::deck(&mainboard.iter().map(|e| e.card.clone()).collect::<Vec<_>>());

    // The head's facts: the main board plus each present command zone slot.
    let zone_cards: Vec<Card> = zone.cards().into_iter().map(|(_, c)| c.clone()).collect();
    let card_count: i64 = mainboard
        .iter()
        .map(|e| i64::from(*e.deck_card.quantity))
        .sum();
    let zone_slots = [
        deck.format.as_ref().is_some_and(Format::has_commander) && deck.commander.is_some(),
        deck.partner_commander.is_some(),
        deck.background.is_some(),
        deck.signature_spell.is_some(),
    ]
    .into_iter()
    .filter(|present| *present)
    .count();
    let display_count =
        i64::try_from(zone_slots).map_or(card_count, |slots| card_count.saturating_add(slots));
    let warnings = shared_warnings(&deck);
    let shown_currency = currency();
    let unpriced = UnpricedEntry {
        cards: warning::unpriced(&deck.entries, &zone_cards, shown_currency),
        currency: shown_currency,
        open: open_unpriced,
    };
    let facts = DeckFacts {
        cards: display_count,
        off_size: false,
        format: deck.format,
        power_level: deck.power_level,
        zone_names: zone
            .cards()
            .into_iter()
            .map(|(_, c)| c.scryfall_data.name.clone())
            .collect(),
        tags: deck.tags.iter().map(|t| deck_tag_label(t)).collect(),
        other_tags: deck
            .other_tags
            .iter()
            .map(|t| t.display_name().to_owned())
            .collect(),
        price: head_price(&deck.entries, &zone_cards, shown_currency),
        // The head's warnings chip counts what the Warnings panel lists.
        warnings: warnings_count(&warnings, Some(&unpriced)),
    };
    let metrics = has_cards(&deck)
        .then(|| DeckMetrics::from_entries_and_command_zone(&deck.entries, &zone_cards));
    let deck_buy = has_cards(&deck).then(|| buy::shared_deck_links(&deck));
    // The Profile and its panels, as the owner's, with Warnings read only.
    let stats = StatsProfile::from(&deck);
    let info = DeckInfo::of_shared(
        &deck,
        metrics.as_ref().map_or_else(
            || usize::try_from(display_count).unwrap_or(0),
            |m| m.total_cards,
        ),
    );
    // A reader's one action on the deck, Export, in the menu the owner's actions take on their
    // own page.
    let head_menu = rsx! {
        MoreMenu {
            id: "deck-more",
            items: vec![
                MoreMenuItem::new(
                    MoreItem::ExportCards.label(),
                    Callback::new(move |()| export_open.set(true)),
                )
                .disabled(metrics.is_none()),
            ],
        }
    };

    rsx! {
        DeckPageBody {
            loaded: true,
            info: Some(info),
            name: Some(deck.name.clone()),
            byline: deck.owner.clone(),
            head_menu,
            facts: Some(facts),
            featured,
            format: deck.format,
            listing: listed,
            meta,
            group_by,
            show_tokens: (!deck.tokens.is_empty()).then_some(show_tokens),
            show_zone: zone.offers_chip(deck.format).then_some(show_zone),
            show_flagged: Some((flagged_only, flagged.read().len())),
            show_art,
            boards,
            has_maybe,
            has_side,
            view,
            collapsed,
            selected,
            face,
            faces,
            details,
            filter: card_filter,
            filter_open,
            on_reset_filter,
            sources,
            row_currency: currency(),
            currency,
            stats: Some(stats),
            metrics,
            land_target: deck.land_target,
            deck_buy,
            actions: None,
            host,
            drawer_host: host,
            overlays,
            examples,
            shown,
            on_view,
            on_leave,
            cards_hint: on_hint,
            warnings: rsx! {
                DeckWarnings { loaded: true, warnings, actions: None, unpriced }
            },
            extra: rsx! {
                SharedExportDrawer { deck, open: export_open }
                SendToHost { send_to }
            },
            // The Profile's filter, before the cart.
            profile_dock: rsx! {
                DockFilter {
                    label: "Filter",
                    dot: filter::shows_dot(&card_filter.read()),
                    onclick: move |()| filter_open.set(true),
                }
            },
        }
    }
}

/// The currency Budget, the rows and their group totals open in: the pick `kept` for this link
/// this session, else `own`, the deck's own currency. A later pick moves them all together.
fn opening_currency(kept: Option<PriceCurrency>, own: PriceCurrency) -> PriceCurrency {
    kept.unwrap_or(own)
}

/// The head's price chip: the main board plus the command zone at each card's chosen printing,
/// in `currency`, the one Budget shows. `None` when nothing is priced in it.
fn head_price(
    entries: &[DeckEntry],
    zone_cards: &[Card],
    currency: PriceCurrency,
) -> Option<String> {
    let price = deck_metrics::deck_price(entries, zone_cards, currency);
    (price > 0.0).then(|| currency.format_amount(price))
}

#[cfg(test)]
mod tests {
    use zwipe_core::domain::deck::{DeckCard, Quantity};

    use super::*;

    #[test]
    fn a_malformed_or_unknown_token_ends_on_the_dead_end_and_a_network_failure_retries() {
        let malformed = token_id("not-a-token").err();
        assert_eq!(
            malformed,
            Some(FetchError::NotShared),
            "a token that can't parse"
        );
        assert!(malformed.is_some_and(|e| e.is_dead_end()));
        assert!(FetchError::NotShared.is_dead_end(), "the server's 404");
        assert!(
            !FetchError::Network.is_dead_end(),
            "a network failure keeps Retry"
        );
        assert!(token_id(&Uuid::nil().to_string()).is_ok());
    }

    #[test]
    fn the_rows_open_on_the_kept_budget_pick_else_the_deck_s_currency() {
        let mut deck: HttpSharedDeck = serde_json::from_str(
            r#"{"name":"Krenko","format":"commander","commander":null,"partner_commander":null,"background":null,"signature_spell":null,"entries":[]}"#,
        )
        .expect("the fixture deck parses");
        deck.price_target_currency = Some(PriceCurrency::Eur);
        let own = StatsProfile::from(&deck).currency();
        assert_eq!(opening_currency(None, own), PriceCurrency::Eur, "no pick kept");
        assert_eq!(
            opening_currency(Some(PriceCurrency::Tix), own),
            PriceCurrency::Tix,
            "a pick kept for the link"
        );
    }

    #[test]
    fn the_head_price_reads_in_the_currency_budget_shows() {
        let mut card: Card = serde_json::from_str(include_str!(
            "../../../../../zwipe-ui/src/test_support/card.json"
        ))
        .expect("the fixture card parses");
        card.scryfall_data.prices.usd = Some("0.25".to_owned());
        card.scryfall_data.prices.eur = Some("0.40".to_owned());
        let deck_card = DeckCard {
            deck_id: Uuid::nil(),
            scryfall_data_id: card.scryfall_data.id,
            oracle_id: card.scryfall_data.oracle_id.unwrap_or_default(),
            quantity: Quantity::new(4).expect("a valid quantity"),
            board: Board::Deck,
            mvp_at: None,
            flagged: false,
            finish: zwipe_core::domain::card::card_finish::CardFinish::Nonfoil,
        };
        let entries = vec![DeckEntry { card, deck_card }];
        assert_eq!(
            head_price(&entries, &[], PriceCurrency::Eur).as_deref(),
            Some("€1.60")
        );
        assert_eq!(
            head_price(&entries, &[], PriceCurrency::Usd).as_deref(),
            Some("$1.00")
        );
        assert_eq!(
            head_price(&[], &[], PriceCurrency::Eur),
            None,
            "nothing priced"
        );
    }
}
