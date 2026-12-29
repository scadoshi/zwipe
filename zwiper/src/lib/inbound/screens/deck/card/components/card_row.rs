use std::collections::HashMap;

use components::{CardRow as SharedCardRow, PrintingsFace, share_face, use_shared_face};
pub(crate) use components::{OtagDescribe, OtagExamplesOpen};
use dioxus::prelude::*;
use uuid::Uuid;
use zwipe_core::domain::card::Card;
use zwipe_core::domain::card::scryfall_data::ScryfallData;
use zwipe_core::domain::card::search_card::card_filter::price_currency::PriceCurrency;
use zwipe_core::domain::deck::Board;
use zwipe_ui::deck_cards::spot::Spot;

/// Context: whether compact rows show their art-crop thumbnail. Provided by
/// the deck-cards view (its "Art" toggle chip); absent elsewhere, so other
/// hosts keep art-free rows.
#[derive(Clone, Copy)]
pub(crate) struct ShowRowArt(pub(crate) Signal<bool>);

/// Context: every card's shown face on the deck page, so a row, its stack card, its details
/// drawer and its featured card turn together. Provided by the deck cards view; absent
/// elsewhere, so other hosts' rows keep their own face.
#[derive(Clone, Copy)]
pub(crate) struct DeckFaces(pub(crate) Signal<HashMap<Uuid, usize>>);

/// Flags or unflags a deck card, given whether it is flagged now. The owner's deck page
/// provides it, so its rows offer the Flag toggle.
#[derive(Clone, Copy)]
pub(crate) struct DeckFlagToggle(pub(crate) Callback<(Uuid, bool)>);

/// Thin wrapper over the shared [`SharedCardRow`]: wires the app's fullscreen
/// [`ImagePreview`] signals into the shared row's `on_image` action so call
/// sites keep passing `preview_card` unchanged.
///
/// [`ImagePreview`]: super::image_preview::ImagePreview
#[component]
pub(crate) fn CardRow(
    card: Card,
    qty: i32,
    expanded_card: Signal<Option<Uuid>>,
    mut preview_card: Signal<Option<(ScryfallData, usize)>>,
    on_qty_change: Option<EventHandler<i32>>,
    on_move_to: Option<EventHandler<Board>>,
    current_board: Option<Board>,
    on_printing: Option<EventHandler<Card>>,
    /// MVP star state: `Some(true)` filled, `Some(false)` outline, `None` = no
    /// star rendered (non-mainboard rows, tokens, command zone).
    mvp: Option<bool>,
    on_toggle_mvp: Option<EventHandler<()>>,
    /// Host-specific buttons appended to the shared row's expanded action bar.
    #[props(default)]
    extra_actions: Option<Element>,
    /// Host content under the expanded detail's chips, before its action bar.
    #[props(default)]
    footer: Option<Element>,
    /// Tags in place of the leading qty, forwarded to the shared row.
    #[props(default)]
    qty_tags: Vec<String>,
    /// The key of the deck page group the row shows in, where a grouping can list one card in
    /// several: its open state and face are then this showing's ([`Spot`]), not the card's.
    #[props(default)]
    group: Option<String>,
) -> Element {
    let scryfall_data_for_preview = card.scryfall_data.clone();
    // The id the row's open state and face are kept by: its showing's in a group, else its card's.
    let row_key = group.as_deref().map_or(card.scryfall_data.id, |g| {
        Spot::new(g, card.scryfall_data.id).key()
    });
    // Which face the expanded detail is flipped to (0 = front), so the fullscreen
    // preview opens on the side the user was viewing. Kept in sync via the shared
    // detail's `on_face_change`.
    let mut current_face = use_signal(|| 0usize);
    // The deck page's shared face for the card, where it keeps them.
    let deck_faces = try_use_context::<DeckFaces>().map(|DeckFaces(faces)| faces);
    let shared_face = use_shared_face(deck_faces, row_key);
    let share = share_face(deck_faces, row_key);
    // Deck's price-target currency, shared by the parent view via context so
    // every row prices in the same currency without threading a prop through
    // each call site. Falls back to USD outside that provider.
    let price_currency = try_use_context::<Signal<PriceCurrency>>().map_or_default(|c| c());
    // Otag reveal plumbing (deck-cards view provides it): a description lookup and
    // an examples opener. Absent elsewhere, so those rows keep plain otag chips.
    let describe_tag = try_use_context::<OtagDescribe>().map(|d| d.0);
    let on_examples = try_use_context::<OtagExamplesOpen>().map(|e| e.0);
    // `None` where the view doesn't provide the toggle (rows outside the
    // deck-cards screen render art-free); `Some(visible)` keeps the thumb
    // mounted so the toggle eases it in and out.
    let show_art = try_use_context::<ShowRowArt>().map(|s| (s.0)());
    // A deck card's row (one that moves between boards) offers Flag where the page toggles it.
    let card_id = card.scryfall_data.id;
    let flag_toggle = try_use_context::<DeckFlagToggle>()
        .filter(|_| on_move_to.is_some())
        .map(|DeckFlagToggle(toggle)| toggle);
    let flagged = flag_toggle.map(|_| components::is_flagged(card_id));
    let on_toggle_flag = flag_toggle
        .zip(flagged)
        .map(|(toggle, on)| EventHandler::new(move |()| toggle.call((card_id, on))));
    // The sheet the row opens starts on the face the row shows.
    let printings_face = try_use_context::<PrintingsFace>();
    let on_printing = on_printing.map(|open| {
        EventHandler::new(move |picked: Card| {
            if let Some(PrintingsFace(mut face)) = printings_face {
                face.set(*current_face.peek());
            }
            open.call(picked);
        })
    });
    // Names the row for the deck page's settling, so it slides when a card above it goes.
    let settle_key = group.is_some().then(|| row_key.to_string());
    rsx! {
        div { style: "display: contents;", "data-settle-key": settle_key,
            SharedCardRow {
                card,
                qty,
                expanded_card,
                open_key: Some(row_key),
                show_art,
                on_image: move |()| {
                    let face = shared_face.unwrap_or(current_face)();
                    preview_card.set(Some((scryfall_data_for_preview.clone(), face)));
                },
                on_face_change: move |face: usize| {
                    current_face.set(face);
                    if let Some(share) = share {
                        share.call(face);
                    }
                },
                face: shared_face.map(|face| face()),
                on_qty_change,
                on_move_to,
                current_board,
                on_printing,
                mvp,
                on_toggle_mvp,
                extra_actions,
                footer,
                qty_tags,
                price_currency,
                show_classification: true,
                describe_tag,
                on_examples,
                // Every opened row offers Send to, as the web's rows and its key do.
                send_to: true,
                flagged,
                on_toggle_flag,
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::*;

    /// A transform card: the fixture with Delver of Secrets' two faces.
    fn delver() -> Card {
        let json = include_str!("../../../../../../../../zwipe-ui/src/test_support/card.json");
        let mut card: Value = serde_json::from_str(json).expect("the fixture parses");
        let sd = card.get_mut("scryfall_data").expect("its data");
        sd["oracle_text"] = Value::Null;
        sd["card_faces"] = json!([
            { "object": "card_face", "name": "Delver of Secrets", "mana_cost": "{U}",
              "type_line": "Creature — Human Wizard", "oracle_text": "Upkeep." },
            { "object": "card_face", "name": "Insectile Aberration", "mana_cost": "",
              "type_line": "Creature — Human Insect", "oracle_text": "Flying" }
        ]);
        serde_json::from_value(card).expect("the two-faced card parses")
    }

    #[test]
    fn a_deck_page_row_names_its_showing_for_the_settle() {
        #[component]
        fn Row(group: Option<String>) -> Element {
            rsx! {
                CardRow {
                    card: delver(),
                    qty: 1,
                    group,
                    expanded_card: use_signal(|| None),
                    preview_card: use_signal(|| None),
                    on_qty_change: None,
                    on_move_to: None,
                    current_board: None,
                    on_printing: None,
                    mvp: None,
                    on_toggle_mvp: None,
                }
            }
        }
        let html = |group: Option<&str>| {
            let group = group.map(str::to_owned);
            let mut dom = VirtualDom::new_with_props(Row, RowProps { group });
            dom.rebuild_in_place();
            dioxus_ssr::render(&dom)
        };
        let key = Spot::new("lands", delver().scryfall_data.id).key();
        let named = format!(r#"data-settle-key="{key}""#);
        assert!(html(Some("lands")).contains(&named));
        assert!(!html(None).contains("data-settle-key"));
    }

    #[test]
    fn an_open_row_shows_the_face_its_deck_page_shares() {
        fn app() -> Element {
            let card = delver();
            let id = card.scryfall_data.id;
            let faces = use_signal(|| HashMap::from([(id, 1_usize)]));
            use_context_provider(|| DeckFaces(faces));
            let expanded_card = use_signal(|| Some(id));
            rsx! {
                CardRow {
                    card,
                    qty: 1,
                    expanded_card,
                    preview_card: use_signal(|| None),
                    on_qty_change: None,
                    on_move_to: None,
                    current_board: None,
                    on_printing: None,
                    mvp: None,
                    on_toggle_mvp: None,
                }
            }
        }
        let mut dom = VirtualDom::new(app);
        dom.rebuild_in_place();
        let html = dioxus_ssr::render(&dom);
        assert!(
            html.contains("Creature — Human Insect"),
            "the shared back: {html}"
        );
    }
}
