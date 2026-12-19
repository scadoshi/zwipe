//! The printing sheet draws the printings its host's [`PrintingsSource`] fetched, and offers Save
//! only to a host that saves.

#![expect(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    clippy::panic,
    reason = "test helpers: a failed read or render fails the test"
)]

use std::collections::{HashMap, HashSet};

use components::{
    MeldFetch, MeldSource, PickedCopy, PrintingSheet, PrintingsFetch, PrintingsSource,
};
use dioxus::dioxus_core::NoOpMutations;
use dioxus::prelude::*;
use uuid::Uuid;
use zwipe_core::domain::card::Card;
use zwipe_core::domain::card::card_finish::CardFinish;
use zwipe_core::domain::card::scryfall_data::ScryfallData;

/// A real card as the API serves it, shared with zwipe-ui's tests.
const CARD_JSON: &str = include_str!("../../zwipe-ui/src/test_support/card.json");

fn card() -> Card {
    serde_json::from_str(CARD_JSON).unwrap()
}

/// Renders `app` once its effects have run, inside the runtime the kit's sheets time their
/// entrance on.
fn render(app: fn() -> Element) -> String {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_time()
        .build()
        .unwrap();
    let _runtime = runtime.enter();
    let mut dom = VirtualDom::new(app);
    dom.rebuild_in_place();
    for _ in 0..8 {
        dom.process_events();
        dom.render_immediate(&mut NoOpMutations);
    }
    dioxus_ssr::render(&dom)
}

/// The card's printings as `fetch`, under a source that records each request in `asked`.
fn source(fetch: PrintingsFetch, asked: Signal<Vec<Uuid>>) -> PrintingsSource {
    let oracle = card().scryfall_data.oracle_id.unwrap();
    let mut asked = asked;
    PrintingsSource {
        results: Signal::new(HashMap::from([(oracle, fetch)])),
        request: Callback::new(move |id| asked.write().push(id)),
    }
}

/// The card's open sheet with its printings fetched, saving when `saves`.
fn open_sheet(saves: bool) -> Element {
    let asked = use_signal(Vec::new);
    use_context_provider(|| source(PrintingsFetch::Ready(vec![card()]), asked));
    let open = use_signal(|| true);
    let on_save = saves.then(|| EventHandler::new(|_: Card| {}));
    rsx! {
        PrintingSheet { card: card(), open, on_save }
        p { class: "asked", "{asked.read().len()}" }
    }
}

#[test]
fn an_open_sheet_asks_its_host_for_the_printings_and_draws_them() {
    let html = render(|| open_sheet(true));
    assert!(
        html.contains(r#"<p class="asked">1</p>"#),
        "one request: {html}"
    );
    assert!(
        html.contains("card-row-price card-price-chip"),
        "the printing's prices: {html}"
    );
}

#[test]
fn a_sheet_that_saves_offers_save() {
    let html = render(|| open_sheet(true));
    assert!(html.contains(r#"aria-label="Save""#), "{html}");
}

#[test]
fn a_sheet_that_only_looks_offers_no_save() {
    let html = render(|| open_sheet(false));
    assert!(!html.contains(r#"aria-label="Save""#), "{html}");
    assert!(
        html.contains("printing-info"),
        "it still shows the printing: {html}"
    );
}

#[test]
fn a_failed_fetch_offers_retry() {
    fn app() -> Element {
        let asked = use_signal(Vec::new);
        use_context_provider(|| source(PrintingsFetch::Failed, asked));
        let open = use_signal(|| true);
        rsx! {
            PrintingSheet { card: card(), open }
        }
    }
    let html = render(app);
    assert!(html.contains("Retry"), "{html}");
}

#[test]
fn the_header_says_printings() {
    let html = render(|| open_sheet(true));
    assert!(
        html.contains(r#"<span class="sheet-title">Printings</span>"#),
        "the title bar says Printings: {html}"
    );
    assert!(
        !html.contains(r#"<span class="sheet-title">Research Assistant</span>"#),
        "the card's name is not the title: {html}"
    );
}

#[test]
fn the_details_credit_the_printing_s_artist_beside_the_image_icon() {
    let html = render(|| open_sheet(true));
    let (_, credit) = html.split_once(r#"class="printing-artist""#).unwrap();
    let (credit, _) = credit.split_once("</span>").unwrap();
    assert!(
        credit.contains(components::IMAGE_ICON),
        "the Image icon: {credit}"
    );
    assert!(credit.contains("Svetlin Velinov"), "the artist: {credit}");
}

#[test]
fn a_printing_with_no_artist_credits_none() {
    fn app() -> Element {
        let mut nameless = card();
        nameless.scryfall_data.artist = None;
        let asked = use_signal(Vec::new);
        let fetched = nameless.clone();
        use_context_provider(move || source(PrintingsFetch::Ready(vec![fetched.clone()]), asked));
        let open = use_signal(|| true);
        rsx! {
            PrintingSheet { card: nameless, open }
        }
    }
    let html = render(app);
    assert!(html.contains("printing-info"), "{html}");
    assert!(!html.contains("printing-artist"), "{html}");
}

#[test]
fn the_details_read_set_then_number_and_artist_then_prices_with_nothing_to_press() {
    let html = render(|| open_sheet(true));
    let (_, info) = html.split_once(r#"class="printing-info""#).unwrap();
    let (info, _) = info.split_once(r#"class="web-printing-foot-row""#).unwrap();
    let data = card().scryfall_data;
    let at = |needle: &str| {
        info.find(needle)
            .unwrap_or_else(|| panic!("{needle:?} in the details: {info}"))
    };
    let set = at(r#"<span class="set-chip-code">M15</span>"#);
    let number = at(&format!(
        r#"class="printing-number">#{}"#,
        data.collector_number
    ));
    let artist = at(r#"class="printing-artist""#);
    let price = at("card-row-price card-price-chip");
    assert!(
        set < number && number < artist && artist < price,
        "set, number, artist, then prices: {info}"
    );
    assert!(!info.contains('\u{b7}'), "no middle dot: {info}");
    assert!(!info.contains("stat-chip"), "no other chips: {info}");
    assert!(
        !info.contains("<button"),
        "nothing in the details presses: {info}"
    );
}

/// The card's open sheet picking a deck entry's copy of `printing`, the copy `finish`, with Image.
fn copy_sheet(printing: Card, finish: CardFinish) -> Element {
    let asked = use_signal(Vec::new);
    let fetched = printing.clone();
    use_context_provider(move || source(PrintingsFetch::Ready(vec![fetched.clone()]), asked));
    let open = use_signal(|| true);
    rsx! {
        PrintingSheet {
            card: printing,
            open,
            on_save_copy: |_: PickedCopy| {},
            finish,
            on_image: |_| {},
        }
    }
}

/// Where `needle` sits in `dock`.
fn find_in(dock: &str, needle: &str) -> usize {
    dock.find(needle)
        .unwrap_or_else(|| panic!("{needle:?} in the dock: {dock}"))
}

#[test]
fn a_copy_picker_docks_the_finishes_then_save_each_in_its_own_dock() {
    let html = render(|| copy_sheet(card(), CardFinish::Foil));
    let row = dock(&html);
    let docks: Vec<&str> = row.split(r#"<div class="action-dock"#).skip(1).collect();
    let [finishes, save] = docks[..] else {
        panic!("two docks, one printing taking no steps: {row}");
    };
    assert!(
        !row.contains("set-chip"),
        "the set is in the details: {row}"
    );
    assert!(
        finishes.contains(r#"data-action="foil" aria-label="Foil" aria-pressed=true"#),
        "Foil chosen, its toggle on: {finishes}"
    );
    assert!(
        !finishes.contains("Nonfoil"),
        "nonfoil is the toggle off, with no button of its own: {finishes}"
    );
    assert!(
        save.contains(r#"aria-label="Save""#) && !save.contains("printing-finish"),
        "Save alone last: {save}"
    );
}

/// [`card`] sold in `finishes`.
fn sold_in(finishes: &[&str]) -> Card {
    let mut printing = card();
    printing.scryfall_data.finishes = finishes.iter().map(|f| (*f).to_owned()).collect();
    printing
}

#[test]
fn a_printing_in_three_finishes_docks_foil_then_etched_as_one_choice_before_image() {
    fn app() -> Element {
        copy_sheet(sold_in(&["nonfoil", "foil", "etched"]), CardFinish::Etched)
    }
    let html = render(app);
    let dock = dock(&html);
    let foil = find_in(
        dock,
        r#"data-action="foil" aria-label="Foil" aria-pressed=false"#,
    );
    let etched = find_in(
        dock,
        r#"data-action="etched" aria-label="Etched" aria-pressed=true"#,
    );
    let rule = find_in(dock, "action-dock-divider");
    assert!(
        foil < etched && etched < rule,
        "Foil then Etched, Etched on, side by side before the rule: {dock}"
    );
    assert_eq!(
        dock.matches("action-dock-divider").count(),
        1,
        "no rule between the two: {dock}"
    );
}

#[test]
fn a_printing_sold_in_one_finish_docks_no_toggle() {
    fn foil() -> Element {
        copy_sheet(sold_in(&["foil"]), CardFinish::Foil)
    }
    fn etched() -> Element {
        copy_sheet(sold_in(&["etched"]), CardFinish::Etched)
    }
    fn nonfoil() -> Element {
        copy_sheet(sold_in(&["nonfoil"]), CardFinish::Nonfoil)
    }
    let renders = [
        ("foil", render(foil)),
        ("etched", render(etched)),
        ("nonfoil", render(nonfoil)),
    ];
    for (sold, html) in renders {
        let dock = dock(&html);
        assert!(
            !dock.contains("printing-finish"),
            "sold only {sold}: {dock}"
        );
        assert!(html.contains("set-chip-code"), "the set stays: {html}");
    }
}

#[test]
fn a_sheet_that_saves_a_printing_docks_no_finishes() {
    let html = render(|| open_sheet(true));
    let dock = dock(&html);
    assert!(!dock.contains("printing-finish"), "{dock}");
}

/// Each face's large image in [`two_faced`].
const FRONT_LARGE: &str = "https://cards.example/front-large.jpg";
const BACK_LARGE: &str = "https://cards.example/back-large.jpg";

/// The shared card made a transform card, each face with its own images.
fn two_faced() -> Card {
    let mut card: serde_json::Value = serde_json::from_str(CARD_JSON).unwrap();
    let sd = &mut card["scryfall_data"];
    sd["layout"] = "transform".into();
    sd["image_uris"] = serde_json::Value::Null;
    sd["oracle_text"] = serde_json::Value::Null;
    let face = |side: &str, name: &str| {
        let uris: serde_json::Map<String, serde_json::Value> =
            ["small", "normal", "large", "png", "art_crop", "border_crop"]
                .iter()
                .map(|size| {
                    (
                        (*size).to_owned(),
                        format!("https://cards.example/{side}-{size}.jpg").into(),
                    )
                })
                .collect();
        serde_json::json!({
            "object": "card_face", "name": name, "mana_cost": "", "type_line": "Creature",
            "oracle_text": format!("{name} rules."), "image_uris": uris,
        })
    };
    sd["card_faces"] = serde_json::json!([face("front", "Front Face"), face("back", "Back Face")]);
    serde_json::from_value(card).unwrap()
}

/// The melded card's Scryfall id, for [`meld_half`]'s first printing.
const RESULT_ID: &str = "00000000-0000-0000-0000-00000000beef";
/// The melded card's Scryfall id for the other printing.
const OTHER_RESULT_ID: &str = "00000000-0000-0000-0000-00000000cafe";
/// The other printing's Scryfall id.
const OTHER_PRINTING_ID: &str = "00000000-0000-0000-0000-0000000000a2";

/// The shared card made a meld half under `id` whose result is `result`.
fn meld_half_as(id: &str, result: &str) -> Card {
    let mut card: serde_json::Value = serde_json::from_str(CARD_JSON).unwrap();
    card["card_profile"]["scryfall_data_id"] = id.into();
    let sd = &mut card["scryfall_data"];
    sd["id"] = id.into();
    sd["layout"] = "meld".into();
    sd["all_parts"] = serde_json::json!([
        { "object": "related_card", "id": id, "component": "meld_part",
          "name": "This Half", "type_line": "Creature", "uri": "https://api.scryfall.com/cards/x" },
        { "object": "related_card", "id": result, "component": "meld_result",
          "name": "The Melded", "type_line": "Creature", "uri": "https://api.scryfall.com/cards/y" },
    ]);
    serde_json::from_value(card).unwrap()
}

/// The shared card made a meld half whose result is [`RESULT_ID`].
fn meld_half() -> Card {
    meld_half_as(&card().scryfall_data.id.to_string(), RESULT_ID)
}

/// The melded card under [`RESULT_ID`], with its own images.
fn melded() -> ScryfallData {
    let mut card: serde_json::Value = serde_json::from_str(CARD_JSON).unwrap();
    let sd = &mut card["scryfall_data"];
    sd["id"] = RESULT_ID.into();
    sd["name"] = "The Melded".into();
    for size in ["small", "normal", "large", "png", "art_crop", "border_crop"] {
        sd["image_uris"][size] = format!("https://cards.example/melded-{size}.jpg").into();
    }
    serde_json::from_value(sd.clone()).unwrap()
}

/// The sheet's foot row, where Select (Save) sits.
fn foot_row(html: &str) -> &str {
    let (_, row) = html
        .split_once(r#"class="web-printing-foot-row""#)
        .unwrap_or_else(|| panic!("a foot row: {html}"));
    row
}

/// The actions in the sheet's foot row, where Select (Save) sits.
fn dock(html: &str) -> &str {
    let row = foot_row(html);
    let (_, dock) = row
        .split_once(r#"class="printing-actions web-printing-actions""#)
        .unwrap_or_else(|| panic!("the actions in the foot row: {row}"));
    dock
}

#[test]
fn a_two_faced_card_s_flip_sits_in_save_s_dock() {
    fn app() -> Element {
        let asked = use_signal(Vec::new);
        use_context_provider(|| source(PrintingsFetch::Ready(vec![two_faced()]), asked));
        let open = use_signal(|| true);
        rsx! {
            PrintingSheet { card: two_faced(), open, on_save: |_: Card| {} }
        }
    }
    let html = render(app);
    let dock = dock(&html);
    let flip = dock
        .find(r#"data-action="flip""#)
        .unwrap_or_else(|| panic!("Flip in the dock: {dock}"));
    let save = dock
        .find(r#"aria-label="Save""#)
        .unwrap_or_else(|| panic!("Save in the dock: {dock}"));
    assert!(flip < save, "Flip, then Save: {dock}");
    assert!(
        !dock[flip..save].contains("action-dock-divider"),
        "no rule between them: {dock}"
    );
    assert_eq!(
        dock.matches(r#"class="action-dock-btn""#).count(),
        2,
        "Flip is a dock button the size of Save: {dock}"
    );
    assert!(
        dock.contains(components::icons::FLIP),
        "the Flip icon: {dock}"
    );
}

#[test]
fn a_sheet_that_only_looks_docks_flip_alone() {
    fn app() -> Element {
        let asked = use_signal(Vec::new);
        use_context_provider(|| source(PrintingsFetch::Ready(vec![two_faced()]), asked));
        let open = use_signal(|| true);
        rsx! {
            PrintingSheet { card: two_faced(), open }
        }
    }
    let html = render(app);
    let dock = dock(&html);
    assert!(dock.contains(r#"data-action="flip""#), "{dock}");
    assert!(!dock.contains(r#"aria-label="Save""#), "{dock}");
}

#[test]
fn a_two_faced_card_s_sheet_opens_on_the_face_its_row_shows() {
    fn app() -> Element {
        let asked = use_signal(Vec::new);
        use_context_provider(|| source(PrintingsFetch::Ready(vec![two_faced()]), asked));
        let open = use_signal(|| true);
        rsx! {
            PrintingSheet { card: two_faced(), open, face: 1 }
        }
    }
    let html = render(app);
    assert!(html.contains(BACK_LARGE), "the back: {html}");
    assert!(
        html.contains(r#"style="--flip-turns: 1""#),
        "turned over to the back: {html}"
    );
}

#[test]
fn a_meld_half_s_sheet_offers_meld() {
    fn app() -> Element {
        let asked = use_signal(Vec::new);
        use_context_provider(|| source(PrintingsFetch::Ready(vec![meld_half()]), asked));
        use_context_provider(|| MeldSource {
            results: Signal::new(HashMap::new()),
            on: Signal::new(HashSet::new()),
            request: Callback::new(|_: Uuid| {}),
        });
        let open = use_signal(|| true);
        rsx! {
            PrintingSheet { card: meld_half(), open }
        }
    }
    let html = render(app);
    let dock = dock(&html);
    assert!(dock.contains(r#"data-action="meld""#), "{dock}");
    assert!(
        !dock.contains("aria-pressed"),
        "a plain action button: {dock}"
    );
    assert!(!dock.contains("action-dock-on"), "unlit: {dock}");
}

#[test]
fn a_melded_row_s_sheet_opens_melded_and_melds_every_printing() {
    fn app() -> Element {
        let half = meld_half();
        let other = meld_half_as(OTHER_PRINTING_ID, OTHER_RESULT_ID);
        let asked = use_signal(Vec::new);
        let printings = vec![half.clone(), other];
        use_context_provider(move || source(PrintingsFetch::Ready(printings.clone()), asked));
        let result = Uuid::parse_str(RESULT_ID).unwrap();
        let mut melds_asked: Signal<Vec<Uuid>> = use_signal(Vec::new);
        let id = half.scryfall_data.id;
        use_context_provider(move || MeldSource {
            results: Signal::new(HashMap::from([(
                result,
                MeldFetch::Ready(Box::new(melded())),
            )])),
            on: Signal::new(HashSet::from([id])),
            request: Callback::new(move |id: Uuid| melds_asked.write().push(id)),
        });
        let open = use_signal(|| true);
        rsx! {
            PrintingSheet { card: half, open }
            p { class: "melds-asked", "{melds_asked.read().len()}:{melds_asked.read().first().copied().unwrap_or_default()}" }
        }
    }
    let html = render(app);
    assert!(
        html.contains("https://cards.example/melded-large.jpg"),
        "the melded card in the opened printing's place: {html}"
    );
    assert!(
        html.contains(&format!(
            r#"<p class="melds-asked">1:{OTHER_RESULT_ID}</p>"#
        )),
        "the other printing's melded card is asked for: {html}"
    );
    let dock = dock(&html);
    assert!(
        !dock.contains("aria-pressed") && !dock.contains("action-dock-on"),
        "Meld is a plain action button and never lights: {dock}"
    );
}

#[test]
fn a_single_faced_card_s_sheet_offers_neither_flip_nor_meld() {
    let html = render(|| open_sheet(true));
    assert!(!html.contains(r#"data-action="flip""#), "{html}");
    assert!(!html.contains(r#"data-action="meld""#), "{html}");
}

#[test]
fn a_sheet_its_host_gives_no_face_opens_on_the_face_its_drawer_handed_it() {
    fn app() -> Element {
        use_context_provider(|| components::PrintingsFace(Signal::new(1)));
        let asked = use_signal(Vec::new);
        use_context_provider(|| source(PrintingsFetch::Ready(vec![two_faced()]), asked));
        let open = use_signal(|| true);
        rsx! {
            PrintingSheet { card: two_faced(), open }
        }
    }
    let html = render(app);
    assert!(html.contains(BACK_LARGE), "the back: {html}");
    assert!(
        html.contains(r#"style="--flip-turns: 1""#),
        "turned over to the back: {html}"
    );
}

#[test]
fn a_face_its_host_gives_wins_over_the_handed_one() {
    fn app() -> Element {
        use_context_provider(|| components::PrintingsFace(Signal::new(1)));
        let asked = use_signal(Vec::new);
        use_context_provider(|| source(PrintingsFetch::Ready(vec![two_faced()]), asked));
        let open = use_signal(|| true);
        rsx! {
            PrintingSheet { card: two_faced(), open, face: 0 }
        }
    }
    let html = render(app);
    assert!(html.contains(FRONT_LARGE), "the row's front: {html}");
}

#[test]
fn each_printing_marks_the_face_it_shows_for_the_crossfade() {
    fn app() -> Element {
        let asked = use_signal(Vec::new);
        use_context_provider(|| source(PrintingsFetch::Ready(vec![two_faced()]), asked));
        let open = use_signal(|| true);
        rsx! {
            PrintingSheet { card: two_faced(), open, face: 1 }
        }
    }
    let html = render(app);
    let id = two_faced().scryfall_data.id;
    assert!(
        html.contains(&format!(r#"data-face="{id}:1""#)),
        "the printing on its back: {html}"
    );
}

#[test]
fn a_melded_printing_marks_its_melded_card() {
    fn app() -> Element {
        let half = meld_half();
        let asked = use_signal(Vec::new);
        let printings = vec![half.clone()];
        use_context_provider(move || source(PrintingsFetch::Ready(printings.clone()), asked));
        let result = Uuid::parse_str(RESULT_ID).unwrap();
        let id = half.scryfall_data.id;
        use_context_provider(move || MeldSource {
            results: Signal::new(HashMap::from([(
                result,
                MeldFetch::Ready(Box::new(melded())),
            )])),
            on: Signal::new(HashSet::from([id])),
            request: Callback::new(|_: Uuid| {}),
        });
        let open = use_signal(|| true);
        rsx! {
            PrintingSheet { card: half, open }
        }
    }
    let html = render(app);
    let id = meld_half().scryfall_data.id;
    assert!(
        html.contains(&format!(r#"data-face="{id}:meld1""#)),
        "the half turned onto its melded card: {html}"
    );
    let back = html
        .split(r#"class="two-sided-face two-sided-back""#)
        .nth(1)
        .unwrap_or_default();
    assert!(
        back.contains("melded-large.jpg"),
        "the melded card's image on the turned face: {html}"
    );
}

/// Another printing of the card, under its own id, with no image URL.
fn imageless_printing() -> Card {
    let mut printing = card();
    printing.scryfall_data.id = Uuid::from_u128(7);
    printing.card_profile.scryfall_data_id = Uuid::from_u128(7);
    printing.scryfall_data.image_uris = None;
    printing.scryfall_data.card_faces = None;
    printing
}

#[test]
fn a_printing_with_no_image_is_left_out_of_the_sheet() {
    let html = render(|| {
        let asked = use_signal(Vec::new);
        use_context_provider(|| {
            source(
                PrintingsFetch::Ready(vec![card(), imageless_printing()]),
                asked,
            )
        });
        let open = use_signal(|| true);
        rsx! {
            PrintingSheet { card: card(), open }
        }
    });
    assert!(
        !html.contains(" of 1<") && !html.contains("Next printing"),
        "one printing left, with no steps and no place: {html}"
    );
}

#[test]
fn the_deck_s_own_imageless_printing_stays_in_the_sheet() {
    let html = render(|| {
        let asked = use_signal(Vec::new);
        use_context_provider(|| {
            source(
                PrintingsFetch::Ready(vec![card(), imageless_printing()]),
                asked,
            )
        });
        let open = use_signal(|| true);
        rsx! {
            PrintingSheet { card: imageless_printing(), open }
        }
    });
    assert!(
        html.contains(">2 of 2<"),
        "it opens on its stock card: {html}"
    );
    let dock = dock(&html);
    let back = find_in(dock, r#"aria-label="Previous printing""#);
    let place = find_in(dock, ">2 of 2<");
    let next = find_in(dock, r#"aria-label="Next printing""#);
    assert!(
        back < place && place < next,
        "the place between the steps: {dock}"
    );
}
