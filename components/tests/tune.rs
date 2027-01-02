//! Tune's popup rows and the end of Cuts: a row is a button with its kind's icon before its
//! label, only for the kinds with a screen, and the end lists the cards cut as the deck page's
//! own rows. The reason modal asks what the player thought of the cut.

#![expect(
    clippy::unwrap_used,
    reason = "test helpers: a failed parse fails the test"
)]

use components::tune::{
    CutsEnd, ReasonBubble, ReasonModal, SCISSORS, THUMBS_DOWN, THUMBS_UP, TunePopup, kind_icon,
};
use components::{DeckRow, DialogHostView, icons, use_dialog_host, use_overlay_back_stack};
use dioxus::dioxus_core::NoOpMutations;
use dioxus::prelude::*;
use uuid::Uuid;
use zwipe_core::domain::card::Card;
use zwipe_core::domain::card::search_card::card_filter::price_currency::PriceCurrency;
use zwipe_core::domain::deck::Board;
use zwipe_core::http::contracts::tune::{HttpTuneStatus, TuneRatingReason};
use zwipe_ui::deck_cards::keys::{RowInfo, RowKind};
use zwipe_ui::screens::tune_cuts::feedback::{Delivery, Drafts, Feedback};
use zwipe_ui::screens::tune_cuts::{CutRow, Kind, feedback};

/// A real card as the API serves it, shared with zwipe-ui's tests.
const CARD_JSON: &str = include_str!("../../zwipe-ui/src/test_support/card.json");

fn card() -> Card {
    serde_json::from_str(CARD_JSON).unwrap()
}

/// Tune on, with `runs_left` of three runs a day.
fn status(runs_left: u32) -> HttpTuneStatus {
    HttpTuneStatus {
        enabled: true,
        runs_left,
        paused: false,
        down: false,
        runs_used: 3_u32.saturating_sub(runs_left),
        wanted_more: false,
        needs_verified_email: false,
    }
}

/// The popup, open, for an account that stands as `status` says.
fn popup(status: HttpTuneStatus) -> String {
    #[component]
    fn Page(status: HttpTuneStatus) -> Element {
        let stack = use_overlay_back_stack();
        use_context_provider(|| stack);
        let dialogs = use_dialog_host();
        use_context_provider(|| dialogs);
        let open = use_signal(|| true);
        rsx! {
            TunePopup { open, status, on_pick: move |_| {}, on_want_more: move |()| {} }
            DialogHostView {}
        }
    }
    let mut dom = VirtualDom::new_with_props(Page, PageProps { status });
    dom.rebuild_in_place();
    for _ in 0..4 {
        dom.process_events();
        dom.render_immediate(&mut NoOpMutations);
    }
    dioxus_ssr::render(&dom)
}

/// Renders `app` once its effects have run.
fn render(app: fn() -> Element) -> String {
    let mut dom = VirtualDom::new(app);
    dom.rebuild_in_place();
    for _ in 0..4 {
        dom.process_events();
        dom.render_immediate(&mut NoOpMutations);
    }
    dioxus_ssr::render(&dom)
}

/// The end of Cuts with `rows`, `slots` and, when `adds`, the Adds button.
#[component]
fn End(rows: Vec<CutRow>, slots: Option<String>, adds: bool) -> Element {
    rsx! {
        CutsEnd {
            heading: "2 cut",
            rows,
            slots,
            currency: PriceCurrency::Usd,
            on_adds: adds.then(|| EventHandler::new(|()| {})),
            on_done: move |()| {},
        }
    }
}

fn cut_row() -> CutRow {
    CutRow::Card {
        card: Box::new(card()),
        copies: 1,
    }
}

#[test]
fn the_popup_has_one_row_for_each_built_kind_with_its_icon_before_its_label() {
    let html = render(|| {
        let stack = use_overlay_back_stack();
        use_context_provider(|| stack);
        let dialogs = use_dialog_host();
        use_context_provider(|| dialogs);
        let open = use_signal(|| true);
        rsx! {
            TunePopup { open, status: status(3), on_pick: move |_| {}, on_want_more: move |()| {} }
            DialogHostView {}
        }
    });
    assert_eq!(html.matches("btn tune-choice").count(), Kind::BUILT.len());
    let row = html.split("btn tune-choice").nth(1).unwrap_or_default();
    let row = row.split("</button>").next().unwrap_or_default();
    let icon = row.find(&format!(r#"<path d="{SCISSORS}""#));
    let label = row.find("Cuts");
    assert!(
        row.contains(r#"class="action-dock-icon""#)
            && icon.is_some_and(|i| label.is_some_and(|l| i < l)),
        "the scissors, then the word: {row}"
    );
    let adds = html.split("btn tune-choice").nth(2).unwrap_or_default();
    let adds = adds.split("</button>").next().unwrap_or_default();
    let icon = adds.find(&format!(r#"<path d="{}""#, icons::PLUS));
    let label = adds.find("Adds");
    assert!(
        adds.contains(r#"class="action-dock-icon""#)
            && icon.is_some_and(|i| label.is_some_and(|l| i < l)),
        "the plus, then the word: {adds}"
    );
    assert!(!html.contains("disabled"), "both rows are live: {html}");
    assert!(html.contains("3 left today"), "{html}");
}

#[test]
fn each_kind_has_its_own_icon() {
    assert_eq!(kind_icon(Kind::Cuts), SCISSORS);
    assert_eq!(kind_icon(Kind::Adds), icons::PLUS);
}

#[test]
fn the_end_lists_each_cut_card_as_the_deck_pages_own_row() {
    let end = render(|| {
        rsx! {
            End { rows: vec![cut_row(), CutRow::Loading(Uuid::from_u128(4))], slots: Some("2 open slots".to_owned()), adds: false }
        }
    });
    let deck_page = render(|| {
        let selected: Signal<Option<Uuid>> = use_signal(|| None);
        let face = use_signal(|| 0_usize);
        let faces = use_signal(std::collections::HashMap::new);
        let show_art = use_signal(|| true);
        rsx! {
            DeckRow {
                row: RowInfo { card: card(), qty: 1, kind: RowKind::Main { mvp: false } },
                board: Board::Deck,
                currency: PriceCurrency::Usd,
                selected,
                face,
                faces,
                show_art: Some(show_art),
                actions: None,
            }
        }
    });
    assert!(deck_page.contains("web-deck-row"), "{deck_page}");
    // The row's reveal ids are drawn anew for each row, so the rows are compared up to the first.
    let row = deck_page.split("data-reveal").next().unwrap_or_default();
    assert!(
        row.contains("card-row-collapse"),
        "the row and its details: {row}"
    );
    assert!(end.contains(row), "the same row, not a copy: {end}");
    assert_eq!(
        end.matches("card-row-compact").count(),
        2,
        "one row a card: {end}"
    );
    assert!(
        end.contains(r#"<div class="card-row" aria-hidden="true">"#),
        "a ghost row for the card still loading: {end}"
    );
    let heading = end.find("<h2>2 cut</h2>");
    let list = end.find("cuts-end-list");
    let slots = end.find(r#"<p class="cuts-end-slots">2 open slots</p>"#);
    let done = end.find("Done");
    let in_order = [heading, list, slots, done]
        .windows(2)
        .all(|w| w[0].is_some() && w[0] < w[1]);
    assert!(in_order, "heading, list, slots line, Done: {end}");
    assert!(
        !end.contains("Adds"),
        "no Adds button until it is built: {end}"
    );
}

#[test]
fn nothing_cut_is_a_heading_and_done_with_no_list() {
    let html = render(|| {
        rsx! {
            CutsEnd {
                heading: "Nothing cut",
                rows: Vec::new(),
                slots: None,
                currency: PriceCurrency::Usd,
                on_adds: None,
                on_done: move |()| {},
            }
        }
    });
    assert!(html.contains("<h2>Nothing cut</h2>"), "{html}");
    assert!(!html.contains("cuts-end-list"), "no list: {html}");
    assert!(!html.contains("cuts-end-slots"), "no slots line: {html}");
    assert_eq!(html.matches("<button").count(), 1, "Done alone: {html}");
}

#[test]
fn adds_sits_before_done_once_it_is_offered() {
    let html = render(|| {
        rsx! {
            End { rows: vec![cut_row()], slots: Some("1 open slot".to_owned()), adds: true }
        }
    });
    let actions = html.split("cuts-end-actions").nth(1).unwrap_or_default();
    let adds = actions.find("Adds");
    let done = actions.find("Done");
    assert!(
        adds.is_some_and(|a| done.is_some_and(|d| a < d)),
        "{actions}"
    );
    assert!(
        actions.contains(&format!(r#"<path d="{}""#, icons::PLUS)),
        "its plus before the word: {actions}"
    );
}

#[test]
fn the_popup_has_a_beta_chip_after_its_help_key_and_a_die_with_the_runs_on_it() {
    let html = popup(status(2));
    let head = html.split("tune-head").nth(1).unwrap_or_default();
    let head = head.split("tune-list").next().unwrap_or_default();
    let title = head.find(">Workshop</h2>").unwrap();
    let help = head.find("<button").unwrap();
    let chip = head
        .find(r#"<span class="stat-chip stat-chip-warning">Beta</span>"#)
        .unwrap();
    assert!(
        title < help && help < chip,
        "Workshop, the help key, then Beta: {head}"
    );

    let foot = html.split("tune-foot").nth(1).unwrap_or_default();
    assert!(foot.contains(r#"aria-label="2 left today""#), "{foot}");
    assert!(
        foot.contains(">2</text>"),
        "the runs are on the die: {foot}"
    );
    assert!(foot.contains("<span>left today</span>"), "{foot}");
    assert!(!foot.contains("die-dimmed"), "{foot}");
    assert!(
        !html.contains("tune-want"),
        "no Want more while runs are left"
    );
    let row = html.split("btn tune-choice").nth(1).unwrap_or_default();
    let row = row.split('>').next().unwrap_or_default();
    assert!(!row.contains("disabled"), "the row works: {row}");
}

#[test]
fn each_off_state_grays_the_rows_and_says_why_beside_the_die() {
    let spent = status(0);
    let paused = HttpTuneStatus {
        paused: true,
        ..status(2)
    };
    let down = HttpTuneStatus {
        down: true,
        ..status(2)
    };
    for (name, status, line, sub, number) in [
        ("spent", spent, "No runs left today", None, None),
        (
            "paused",
            paused,
            "Workshop is paused for now",
            Some("Back next month"),
            Some(2),
        ),
        (
            "down",
            down,
            "Workshop is down right now",
            Some("Your runs are kept"),
            Some(2),
        ),
    ] {
        let html = popup(status);
        let row = html.split("btn tune-choice").nth(1).unwrap_or_default();
        let row = row.split('>').next().unwrap_or_default();
        assert!(row.contains("disabled"), "{name}: the row is off: {row}");
        let foot = html.split("tune-foot").nth(1).unwrap_or_default();
        assert!(
            foot.contains(&format!("<span>{line}</span>")),
            "{name}: {foot}"
        );
        assert!(foot.contains("die die-dimmed"), "{name}: {foot}");
        if let Some(sub) = sub {
            assert!(
                foot.contains(&format!("<span>{sub}</span>")),
                "{name}: {foot}"
            );
        }
        match number {
            Some(number) => assert!(foot.contains(&format!(">{number}</text>")), "{name}"),
            None => assert!(!foot.contains("<text"), "{name}: the die is blank: {foot}"),
        }
        assert!(!line.contains(','), "{name}: no header carries a comma");
        let wants = html.contains(">Want more</button>");
        assert_eq!(
            wants,
            name == "spent",
            "{name}: Want more only when the runs are used"
        );
    }
}

#[test]
fn want_more_reads_as_noted_once_the_server_has_it() {
    let asked = HttpTuneStatus {
        wanted_more: true,
        ..status(0)
    };
    let html = popup(asked);
    let button = html.split("btn tune-want").nth(1).unwrap_or_default();
    let button = button.split("</button>").next().unwrap_or_default();
    assert!(button.contains("disabled"), "{button}");
    assert!(button.ends_with(">Noted. Thanks"), "{button}");
}

/// The reason modal, open on a cut that is `rated` or not, with one chart's worth of children.
fn modal(rated: bool) -> String {
    modal_after(rated, Drafts::default())
}

/// The reason modal as [`modal`] has it, on a screen that kept `kept` from its earlier openings.
fn modal_after(rated: bool, kept: Drafts) -> String {
    #[component]
    fn Page(rated: bool, kept: Drafts) -> Element {
        let stack = use_overlay_back_stack();
        use_context_provider(|| stack);
        let open = use_signal(|| true);
        let drafts = use_signal(|| kept);
        rsx! {
            ReasonModal {
                open,
                id: "boots",
                title: "Swiftfoot Boots",
                reason: "Boots only guards one creature at a time.",
                rated,
                rating: None,
                drafts,
                on_keep: move |()| {},
                on_cut: move |()| {},
                on_rate: move |_| {},
                div { class: "a-chart" }
            }
        }
    }
    let mut dom = VirtualDom::new_with_props(Page, PageProps { rated, kept });
    dom.rebuild_in_place();
    for _ in 0..4 {
        dom.process_events();
        dom.render_immediate(&mut NoOpMutations);
    }
    dioxus_ssr::render(&dom)
}

/// `html` from the first `from` up to the next `to`.
fn between<'html>(html: &'html str, from: &str, to: &str) -> &'html str {
    let (_, rest) = html.split_once(from).unwrap();
    rest.split_once(to).map_or(rest, |(part, _)| part)
}

#[test]
fn the_reason_modal_asks_about_the_cut_under_its_charts_and_over_keep_and_cut() {
    let html = modal(false);
    let order = [
        "Boots only guards one creature",
        "a-chart",
        feedback::QUESTION,
        THUMBS_UP,
        THUMBS_DOWN,
        "reason-why",
        "reason-send",
        "reason-modal-actions",
    ];
    let places: Vec<usize> = order.iter().map(|part| html.find(part).unwrap()).collect();
    assert!(places.is_sorted(), "{places:?}: {html}");

    let rate = between(&html, r#"class="reason-rate""#, "reason-thanks");
    for label in [feedback::GOOD, feedback::BAD] {
        assert!(rate.contains(&format!(r#"aria-label="{label}""#)), "{rate}");
    }
    assert_eq!(
        rate.matches(r#"class="chip reason-thumb""#).count(),
        2,
        "{rate}"
    );
    assert!(rate.contains(r#"aria-pressed="false""#), "{rate}");
    assert!(!rate.contains("disabled"), "both thumbs are live: {rate}");
    assert!(!rate.contains("inert"), "{rate}");
    assert_eq!(
        html.matches("inert").count(),
        1,
        "only the questions: {html}"
    );
    assert!(
        html.contains(r#"class="reason-thanks reason-gone""#),
        "no thanks before a rating: {html}"
    );
}

#[test]
fn the_questions_wait_folded_away_with_send_off_and_a_labeled_note_of_280_characters() {
    let html = modal(false);
    assert_eq!(
        html.matches("reason-fold reason-fold-shut").count(),
        1,
        "only the questions are folded away: {html}"
    );
    let form = between(
        &html,
        "reason-fold reason-fold-shut",
        "reason-modal-actions",
    );
    assert!(between(form, "", ">").contains("inert"), "{form}");
    for why in [
        "Wrong about the card",
        "Good in this deck",
        "Reason unclear",
    ] {
        assert!(form.contains(why), "{why}: {form}");
    }
    assert_eq!(form.matches(r#"class="chip""#).count(), 3, "{form}");
    assert!(!form.contains("chip selected"), "no reason picked: {form}");
    assert!(
        form.contains(r#"<label class="label" for="reason-note">Note</label>"#),
        "{form}"
    );
    let note = between(form, "<textarea", ">");
    assert!(note.contains(r#"maxlength="280""#), "{note}");
    assert!(!note.contains("placeholder"), "{note}");
    assert!(form.contains(">0/280<"), "{form}");
    let send = between(form, r#"class="btn reason-send""#, "</button>");
    assert!(
        send.contains("disabled") && send.ends_with(">Send"),
        "{send}"
    );
}

#[test]
fn a_cut_rated_before_opens_on_thanks_beside_its_thumbs() {
    let html = modal(true);
    let rate = between(&html, r#"class="reason-rate""#, "reason-thanks");
    assert!(rate.contains(">Thanks<"), "{rate}");
    assert!(!html.contains(feedback::QUESTION), "{html}");
    assert_eq!(
        rate.matches(r#"class="chip reason-thumb""#).count(),
        2,
        "{rate}"
    );
}

/// The questions for the cut the modal opens on, answered and not yet sent.
fn answered() -> Feedback {
    let mut block = Feedback::new(false);
    block.down();
    block.pick(TuneRatingReason::GoodInDeck);
    block.write("Boots is how Namor survives a wipe");
    block
}

/// The line under Send, from its fold's opening tag to the end of the form.
fn send_line(html: &str) -> &str {
    let form = between(html, r#"class="btn reason-send""#, "reason-modal-actions");
    form.split_once("</button>").unwrap().1
}

#[test]
fn the_line_under_send_is_folded_away_until_the_questions_are_refused() {
    let html = modal(false);
    let line = send_line(&html);
    assert!(
        line.contains(r#"class="reason-fold reason-send-fold reason-fold-shut""#),
        "{line}"
    );
    assert!(line.contains(r#"aria-hidden="true""#), "{line}");

    let mut drafts = Drafts::default();
    drafts.keep("boots", &answered());
    let line_after = modal_after(false, drafts);
    assert!(
        send_line(&line_after).contains("reason-fold-shut"),
        "answers that were never sent say nothing: {line_after}"
    );
}

#[test]
fn refused_questions_say_so_in_error_text_right_under_send_with_the_answers_as_they_were() {
    let mut block = answered();
    let _sent = block.offer_send();
    block.settle(Delivery::Failed);
    let mut drafts = Drafts::default();
    drafts.keep("boots", &block);
    let html = modal_after(false, drafts);

    let line = send_line(&html);
    assert!(
        line.starts_with(r#"<div class="reason-fold reason-send-fold">"#),
        "open, and the next thing after Send: {line}"
    );
    assert!(
        line.contains(r#"<p class="reason-send-error" role="alert">Couldn&#39;t send that</p>"#)
            || line.contains(r#"<p class="reason-send-error" role="alert">Couldn't send that</p>"#),
        "{line}"
    );
    assert_eq!(html.matches("send that").count(), 1, "said once: {html}");

    let form = between(&html, r#"class="reason-why""#, "reason-modal-actions");
    assert_eq!(form.matches("chip selected").count(), 1, "{form}");
    assert!(
        between(form, "chip selected", "</button>").ends_with("Good in this deck"),
        "{form}"
    );
    assert!(
        form.contains("Boots is how Namor survives a wipe"),
        "{form}"
    );
    let send = between(form, r#"class="btn reason-send""#, "</button>");
    assert!(
        !send.contains("disabled"),
        "Send can be pressed again: {send}"
    );
    assert!(!html.contains("toast"), "{html}");

    let sheet = rule(TUNE_SHEET, ".reason-send-error");
    assert!(
        sheet.contains("color: var(--ink-color-error, var(--color-error));"),
        "{sheet}"
    );
    assert!(sheet.contains("text-align: left;"), "{sheet}");
}

#[test]
fn a_cut_opens_again_on_the_reason_and_the_note_it_was_closed_with() {
    let mut drafts = Drafts::default();
    drafts.keep("boots", &answered());
    drafts.keep("another card", &Feedback::new(false));
    let html = modal_after(false, drafts);
    assert!(
        html.contains("reason-asking"),
        "the questions are open: {html}"
    );
    let form = between(&html, r#"class="reason-why""#, "reason-modal-actions");
    assert!(
        between(form, "chip selected", "</button>").ends_with("Good in this deck"),
        "{form}"
    );
    assert!(
        form.contains("Boots is how Namor survives a wipe"),
        "{form}"
    );
    assert!(form.contains(">34/280<"), "{form}");
    let send = between(form, r#"class="btn reason-send""#, "</button>");
    assert!(!send.contains("disabled"), "{send}");
}

#[test]
fn a_cut_whose_answers_were_sent_opens_as_rated_with_none_of_them() {
    let mut block = answered();
    let _sent = block.offer_send();
    block.settle(Delivery::Accepted);
    let mut drafts = Drafts::default();
    drafts.keep("boots", &block);
    let html = modal_after(true, drafts);
    let rate = between(&html, r#"class="reason-rate""#, "reason-thanks");
    assert!(rate.contains(">Thanks<"), "{rate}");
    assert!(!html.contains("reason-asking"), "{html}");
    assert!(!html.contains("chip selected"), "{html}");
    assert!(!html.contains("Boots is how Namor"), "{html}");
    assert!(html.contains(">0/280<"), "{html}");
}

#[test]
fn everything_pressable_in_the_reason_modal_is_one_of_the_kits_raised_buttons() {
    let html = modal(false);
    let raised = ["chip", "btn", "sheet-close", "alert-dialog-cancel"];
    let mut buttons = 0;
    for button in html.split("<button").skip(1) {
        let class = between(button, r#"class=""#, r#"""#);
        assert!(
            class.split(' ').any(|name| raised.contains(&name)),
            "a button that is none of {raised:?}: {class}"
        );
        buttons += 1;
    }
    assert_eq!(
        buttons, 9,
        "close, two thumbs, three reasons, Send, Keep and Cut"
    );
}

/// The stylesheet Tune's own rules live in.
const TUNE_SHEET: &str = include_str!("../assets/screens/screens-b.css");

/// The declarations of the rule in `css` whose selector is exactly `selector`.
fn rule<'css>(css: &'css str, selector: &str) -> &'css str {
    let opening = format!("\n{selector} {{\n");
    let (_, rest) = css.split_once(&opening).unwrap();
    rest.split_once('}').unwrap().0
}

#[test]
fn the_reason_bubble_is_a_raised_button_at_the_size_it_had() {
    #[component]
    fn Page() -> Element {
        rsx! {
            ReasonBubble { id: "boots", reason: "Boots only guards one creature.", onclick: move |()| {} }
        }
    }
    let html = render(Page);
    assert!(
        html.starts_with(r#"<button type="button" class="reason-bubble""#),
        "the bubble is a button: {html}"
    );

    let rest = rule(
        TUNE_SHEET,
        ".reason-bubble:where(button):where(:not(:active))",
    );
    assert!(
        rest.contains("box-shadow: var(--shadow-control);"),
        "{rest}"
    );
    let hover = between(
        TUNE_SHEET,
        ".reason-bubble:where(button):where(:not(:active)):hover {",
        "}",
    );
    assert!(
        hover.contains("box-shadow: var(--shadow-control-hover);")
            && hover.contains("filter: brightness(var(--control-hover-brightness));"),
        "{hover}"
    );
    let press = rule(TUNE_SHEET, ".reason-bubble:where(button):active");
    assert!(
        press.contains("filter: brightness(var(--control-press-brightness));"),
        "{press}"
    );
    for rules in [rest, hover, press] {
        for moved in [
            "transform",
            "translate",
            "scale",
            "width",
            "height",
            "padding",
            "margin",
        ] {
            assert!(
                !rules.contains(moved),
                "a raised button never moves or grows: {rules}"
            );
        }
    }

    let own = rule(TUNE_SHEET, ".reason-bubble");
    assert!(own.contains("--reason-lines: 4;"), "{own}");
    assert!(
        own.contains(
            "height: calc(var(--reason-lines) * var(--reason-line) + 2 * var(--space-3));"
        ),
        "{own}"
    );
    let text = rule(TUNE_SHEET, ".reason-text");
    assert!(text.contains("line-clamp: var(--reason-lines);"), "{text}");
}

#[test]
fn a_hint_opened_from_the_reason_modal_is_kept_between_its_edges_on_a_wide_screen() {
    let wide = between(
        TUNE_SHEET,
        "@media (min-width: 30.0625rem) {\n    body:has(.popout.reason-modal.popout-placed) .hint-popover.hint-anchored {",
        "}",
    );
    assert!(
        wide.contains("left: clamp(var(--reason-left, 0px), var(--hint-x), calc(var(--reason-right, 100vw) - min(22.5rem, 100vw - 2rem)));"),
        "{wide}"
    );
    let phone = between(
        TUNE_SHEET,
        "@media (max-width: 30rem) {\n    body:has(.popout.reason-modal.popout-placed) .hint-popover {",
        "}",
    );
    assert!(
        phone.contains("left: var(--space-4);") && phone.contains("right: var(--space-4);"),
        "{phone}"
    );
}

/// The Cuts screen as each client draws it.
const CUTS_SCREENS: [&str; 2] = [
    include_str!("../../zwiper-web/src/lib/inbound/screens/deck/cards/cuts.rs"),
    include_str!("../../zwiper/src/lib/inbound/screens/deck/card/cuts.rs"),
];

#[test]
fn nothing_stands_over_the_reason_in_the_card_column() {
    for screen in CUTS_SCREENS {
        let column = between(screen, r#"div { class: "cuts-top","#, "ReasonBox");
        assert_eq!(
            column.trim(),
            "if let Some(cut) = cut {",
            "the reason is the first thing in the column"
        );
        assert!(!screen.contains("cuts-status"), "no row for the status");
    }
    assert!(!TUNE_SHEET.contains(".cuts-status"), "no rule for one");
    let column = rule(TUNE_SHEET, ".cuts-top");
    for room in ["padding-top", "margin-top", "min-height"] {
        assert!(!column.contains(room), "no room held over it: {column}");
    }
}

#[test]
fn the_waiting_box_says_what_the_run_is_doing_in_the_reasons_place() {
    #[component]
    fn Page(status: Option<String>) -> Element {
        rsx! {
            components::tune::ReasonGhost { status }
        }
    }
    let draw = |status: Option<&str>| {
        let status = status.map(str::to_owned);
        let mut dom = VirtualDom::new_with_props(Page, PageProps { status });
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    };
    let foot = r#"<div class="reason-foot" aria-hidden="true"><span class="reason-thumb-ghost"></span><span class="reason-thumb-ghost"></span></div></div>"#;
    let bar = r#"<span class="skeleton-bar reason-ghost-line" aria-hidden="true"></span>"#;
    let bars = bar.repeat(3);
    let working = draw(Some("Checking 2/6"));
    assert_eq!(
        working,
        format!(
            r#"<div class="reason-box reason-ghost"><div class="reason-box-text reason-ghost-lines"><p class="reason-status" aria-live="polite">Checking 2/6</p>{bars}</div>{foot}"#
        ),
        "the words, then a bar for each of a reason's three lines"
    );
    let idle = draw(None);
    assert_eq!(
        idle,
        format!(
            r#"<div class="reason-box reason-ghost"><div class="reason-box-text reason-ghost-lines"><p class="reason-status" aria-live="polite"></p>{bars}</div>{foot}"#
        )
    );
    let words = rule(TUNE_SHEET, ".reason-status");
    assert!(
        words.contains("height: var(--reason-line);") && words.contains("font-size: 0.75rem;"),
        "a small line one line of the reason tall: {words}"
    );
    let line = rule(TUNE_SHEET, ".reason-ghost-line");
    assert!(
        line.contains("margin: calc((var(--reason-line) - 0.6rem) / 2) 0;"),
        "each bar takes one line of the reason: {line}"
    );

    // The waiting box is the reason's own box: the same type, and the same gap over its row.
    let own = rule(TUNE_SHEET, ".reason-ghost");
    for size in ["height", "line-height", "font-size", "gap", "padding"] {
        assert!(
            !own.contains(&format!("\n    {size}:")),
            "the waiting box keeps the reason's box and type: {own}"
        );
    }
}

#[test]
fn the_box_hugs_its_reason_up_to_three_lines_with_the_row_one_gap_under_it() {
    let text = rule(TUNE_SHEET, ".reason-box-text");
    for held in ["min-height", "\n    height", "padding"] {
        assert!(!text.contains(held), "no lines held open: {text}");
    }
    assert!(
        text.contains("line-clamp: 3;")
            && text.contains("max-height: calc(3 * var(--reason-line));"),
        "a longer reason ends in an ellipsis at the third line: {text}"
    );
    let grown = rule(
        TUNE_SHEET,
        ".reason-float > .reason-box-grown > .reason-box-text",
    );
    assert!(
        grown.contains("line-clamp: unset;")
            && grown.contains("max-height: var(--reason-text-h, 40rem);")
            && grown.contains("280ms cubic-bezier(0.2, 0.8, 0.3, 1)"),
        "grown, the whole reason eases in: {grown}"
    );
    let own = rule(TUNE_SHEET, ".reason-box");
    assert!(own.contains("gap: var(--space-3);"), "{own}");
    let row = rule(TUNE_SHEET, ".reason-foot");
    for apart in ["margin", "padding"] {
        assert!(!row.contains(apart), "{row}");
    }
    assert!(row.contains("flex-wrap: nowrap;"), "one row: {row}");
}

/// The reason's box for a cut that is `rated` or not, on a screen that kept `kept`, with its charts
/// inside when `charted`.
fn reason_box(rated: bool, kept: Drafts, charted: bool) -> String {
    #[component]
    fn Page(rated: bool, kept: Drafts, charted: bool) -> Element {
        let stack = use_overlay_back_stack();
        use_context_provider(|| stack);
        let drafts = use_signal(|| kept);
        rsx! {
            components::tune::ReasonBox {
                id: "boots",
                name: "Swiftfoot Boots",
                reason: "Boots only guards one creature at a time.",
                rated,
                rating: None,
                drafts,
                charted,
                on_more: move |()| {},
                on_rate: move |_| {},
                div { class: "a-chart" }
            }
        }
    }
    let mut dom = VirtualDom::new_with_props(
        Page,
        PageProps {
            rated,
            kept,
            charted,
        },
    );
    dom.rebuild_in_place();
    for _ in 0..4 {
        dom.process_events();
        dom.render_immediate(&mut NoOpMutations);
    }
    dioxus_ssr::render(&dom)
}

/// The box that is seen and pressed, without the hidden copy that holds its place.
fn shown(html: &str) -> &str {
    html.split_once(r#"<div class="reason-float">"#).unwrap().1
}

#[test]
fn the_reason_box_is_no_button_and_holds_the_reason_over_a_row_of_thumbs() {
    let html = reason_box(false, Drafts::default(), false);
    assert!(
        html.starts_with(
            r#"<div class="reason-slot"><div class="reason-box reason-box-sizer" aria-hidden="true"><p class="reason-box-text">Boots only guards one creature at a time.</p><div class="reason-foot"></div></div>"#
        ),
        "{html}"
    );
    assert!(
        shown(&html)
            .starts_with(r#"<div class="reason-box"><div class="reason-grow reason-head-fold"#),
        "a plain box, no button: {html}"
    );
    assert!(
        html.contains(
            r#"</div></div><p id="reason-box-text" class="reason-box-text reason-text-in">Boots only guards one creature at a time.</p><div class="reason-foot"><button"#
        ),
        "{html}"
    );
    let foot = between(shown(&html), r#"<div class="reason-foot">"#, "</div>");
    let order = [THUMBS_UP, THUMBS_DOWN, "reason-box-thanks", ">See more<"];
    let places: Vec<usize> = order.iter().map(|part| foot.find(part).unwrap()).collect();
    assert!(places.is_sorted(), "{places:?}: {foot}");
    for label in [feedback::GOOD, feedback::BAD] {
        assert!(foot.contains(&format!(r#"aria-label="{label}""#)), "{foot}");
    }
    assert_eq!(foot.matches(r#"class="chip reason-thumb""#).count(), 2);
    assert!(!foot.contains("disabled"), "both thumbs are live: {foot}");
    assert!(
        foot.contains(r#"<span class="reason-box-thanks" role="status"></span>"#),
        "no thanks before a rating: {foot}"
    );
    assert!(!foot.contains(feedback::QUESTION), "{foot}");
    for gone in [
        "reason-modal",
        "alert-dialog",
        "aria-haspopup",
        ">Keep<",
        ">Cut<",
        "reason-away",
    ] {
        assert!(!html.contains(gone), "{gone}: {html}");
    }
    assert!(
        !html.contains("a-chart"),
        "no charts where the deck shows them: {html}"
    );
    assert!(!html.contains("reason-charted"), "{html}");
    assert!(
        TUNE_SHEET.contains(
            ".reason-slot:not(.reason-charted):not([data-clamped]) .reason-more-btn {\n    display: none;\n}"
        ),
        "with no charts to bring in and a reason that fits, See more is not shown"
    );
    let own = rule(TUNE_SHEET, ".reason-box");
    for pressable in ["cursor", "box-shadow", "filter"] {
        assert!(!own.contains(pressable), "the box is not pressed: {own}");
    }
    assert!(
        !TUNE_SHEET.contains(".reason-box:hover") && !TUNE_SHEET.contains(".reason-box:active"),
        "no hover and no press"
    );
}

#[test]
fn see_more_sits_at_the_rows_end_with_the_charts_folded_inside_where_the_deck_does_not_show_them() {
    let html = reason_box(false, Drafts::default(), true);
    let seen = shown(&html);
    let order = [
        "Boots only guards one creature",
        r#"class="reason-grow reason-grow-shut""#,
        "a-chart",
        THUMBS_UP,
        THUMBS_DOWN,
        ">See more</button>",
        r#"id="reason-ask""#,
    ];
    let places: Vec<usize> = order.iter().map(|part| seen.find(part).unwrap()).collect();
    assert!(places.is_sorted(), "{places:?}: {seen}");
    let charts = between(seen, r#"id="reason-box-charts""#, ">");
    assert!(
        charts.contains("inert"),
        "shut, they take no press: {charts}"
    );
    let more = between(seen, r#" reason-more-btn""#, "</button>");
    assert!(
        more.contains(r#"aria-expanded="false""#)
            && more.contains(r#"aria-controls="reason-box-text reason-box-charts""#),
        "{more}"
    );
    assert!(!html.contains("See less"), "{html}");
    assert!(
        html.starts_with(r#"<div class="reason-slot reason-charted">"#),
        "{html}"
    );
}

#[test]
fn the_questions_wait_shut_under_the_box_with_the_notes_count_beside_its_label() {
    let html = reason_box(false, Drafts::default(), true);
    let ask = between(&html, r#"<div id="reason-ask""#, "\u{0}");
    let opening = between(ask, "", ">");
    assert!(
        opening.contains(r#"class="reason-ask reason-ask-shut""#) && opening.contains("inert"),
        "{opening}"
    );
    assert_eq!(
        between(ask, ">", "<div class=\"reason-why\""),
        r#"<p class="reason-ask-title">What was wrong?</p>"#,
        "a small line over the reasons says what they ask: {ask}"
    );
    assert!(!ask.contains("<h"), "not a heading: {ask}");
    for why in [
        "Wrong about the card",
        "Good in this deck",
        "Reason unclear",
    ] {
        assert!(ask.contains(why), "{why}: {ask}");
    }
    assert_eq!(ask.matches(r#"class="chip""#).count(), 3, "{ask}");
    assert!(!ask.contains("chip selected"), "no reason picked: {ask}");
    assert!(
        ask.contains(
            r#"<div class="reason-note-head"><label class="label" for="reason-box-note">Note</label><span class="reason-note-limit">0/280</span></div><textarea"#
        ),
        "the count stands beside the label from the start: {ask}"
    );
    let note = between(ask, "<textarea", ">");
    assert!(note.contains(r#"maxlength="280""#), "{note}");
    assert!(!note.contains("placeholder"), "{note}");
    let send = between(ask, r#"class="btn reason-send""#, "</button>");
    assert!(
        send.contains("disabled") && send.ends_with(">Send"),
        "{send}"
    );
    assert!(
        ask.contains(r#"class="reason-fold reason-send-fold reason-fold-shut""#),
        "nothing refused yet: {ask}"
    );
}

#[test]
fn the_card_under_the_shut_questions_still_takes_a_press() {
    let float = rule(TUNE_SHEET, ".reason-float");
    assert!(float.contains("pointer-events: none;"), "{float}");
    let parts = rule(TUNE_SHEET, ".reason-float > *");
    assert!(parts.contains("pointer-events: auto;"), "{parts}");
    let shut = rule(TUNE_SHEET, ".reason-float > .reason-ask-shut");
    assert!(shut.contains("pointer-events: none;"), "{shut}");
}

#[test]
fn see_more_is_a_kit_button_with_a_press_area_44_tall_at_either_size() {
    let own = rule(TUNE_SHEET, ".reason-foot > .reason-more-btn");
    for sized in ["height", "font-size", "padding", "--control-h"] {
        assert!(!own.contains(sized), "the kit's size, not its own: {own}");
    }
    let chip = rule(TUNE_SHEET, ".reason-foot > .reason-more-btn::after");
    assert!(
        chip.contains("inset: -9px 0;"),
        "26px and 9 each way: {chip}"
    );
    let button = rule(TUNE_SHEET, ".reason-foot > .btn.reason-more-btn::after");
    assert!(
        button.contains("inset: -4px 0;"),
        "36px and 4 each way: {button}"
    );
    let html = reason_box(false, Drafts::default(), true);
    let class = between(&html, "</span><button type=\"button\" class=\"", "\"");
    assert!(
        ["chip reason-more-btn", "btn reason-more-btn"].contains(&class),
        "one of the kit's two raised buttons: {class}"
    );
}

#[test]
fn the_grown_boxs_head_waits_folded_with_the_cards_name_and_a_close_x() {
    let html = reason_box(false, Drafts::default(), true);
    let seen = shown(&html);
    let head = between(
        seen,
        r#"<div class="reason-box">"#,
        r#"<p id="reason-box-text""#,
    );
    assert!(
        head.starts_with(
            r#"<div class="reason-grow reason-head-fold reason-grow-shut" inert="true">"#
        ),
        "shut and out of reach until the box grows: {head}"
    );
    assert!(
        head.contains(r#"<h2 class="panel-title">Swiftfoot Boots</h2><button type="button" class="sheet-close" aria-label="Close">"#),
        "the name, then the kit's close x: {head}"
    );
    let shut = rule(TUNE_SHEET, ".reason-head-fold.reason-grow-shut");
    assert!(
        shut.contains("margin-bottom: calc(-1 * var(--space-3));")
            && shut.contains("margin-top: 0;"),
        "shut, it gives back the gap under it: {shut}"
    );
}

#[test]
fn the_box_stays_over_the_card_until_it_has_shrunk() {
    let rest = rule(TUNE_SHEET, ".reason-slot");
    assert!(
        rest.contains("z-index: 0;"),
        "under the card at rest: {rest}"
    );
    assert!(
        rest.contains("transition: z-index 0s linear 180ms;"),
        "closing, it keeps its layer as long as the box shrinks: {rest}"
    );
    let text = rule(TUNE_SHEET, ".reason-float > .reason-box > .reason-box-text");
    assert!(text.contains("max-height 180ms"), "{text}");
    let charts = rule(TUNE_SHEET, ".reason-grow-shut");
    assert!(charts.contains("grid-template-rows 180ms"), "{charts}");
    let open = rule(TUNE_SHEET, ".reason-slot-open");
    assert!(
        open.contains("transition: z-index 0s;"),
        "opening, it is over the card at once: {open}"
    );
}

#[test]
fn the_page_dims_behind_the_box_only_while_it_is_grown() {
    let html = reason_box(false, Drafts::default(), true);
    assert!(
        html.contains(r#"<div class="sheet-backdrop reason-dim"></div>"#),
        "the kit's backdrop, not shown at rest: {html}"
    );
    assert!(!html.contains("reason-dim show"), "{html}");
    assert!(!html.contains("reason-away"), "{html}");
    let dim = rule(TUNE_SHEET, ".reason-slot .reason-dim");
    assert!(dim.contains("z-index: 0;"), "{dim}");
    let float = rule(TUNE_SHEET, ".reason-slot .reason-float");
    assert!(
        float.contains("z-index: 1;"),
        "the box stands over the dim: {float}"
    );
    let source = include_str!("../src/tune/reason_box.rs");
    assert!(
        source.contains(r#"class: if grown { "sheet-backdrop reason-dim show" } else { "sheet-backdrop reason-dim" },
                onclick: move |_| shut.call(()),"#),
        "shown only while grown, and a press on it shuts the box"
    );
    assert!(
        source.contains("use_overlay_back_action(any_open.into(), shut)"),
        "Escape and Back shut it through the page's overlay stack"
    );
}

#[test]
fn the_charts_stand_under_a_small_line_that_names_them() {
    let html = reason_box(false, Drafts::default(), true);
    assert!(
        html.contains(r#"<div class="reason-grow-in"><p class="reason-charts-title">Relevant charts</p><div class="reason-charts"><div class="a-chart">"#),
        "{html}"
    );
    let bare = reason_box(false, Drafts::default(), false);
    assert!(
        !bare.contains("Relevant charts"),
        "no charts, no line: {bare}"
    );
    let line = rule(TUNE_SHEET, ".reason-charts-title");
    assert!(
        line.contains("font-size: 0.75rem;") && line.contains("text-muted"),
        "{line}"
    );
    let sides = rule(TUNE_SHEET, ".reason-charts :is(.chart-block, .chart-rows)");
    assert!(
        sides.contains("padding-left: 0;") && sides.contains("padding-right: 0;"),
        "the charts share the reason's edges: {sides}"
    );
    let charts = rule(TUNE_SHEET, ".reason-grow-in > .reason-charts");
    assert!(
        charts.contains("margin-top: var(--space-3);") && !charts.contains("padding"),
        "one regular gap under the line and none of their own under the charts: {charts}"
    );
}

#[test]
fn a_cut_comes_back_with_its_questions_shut_and_its_answers_kept() {
    let mut drafts = Drafts::default();
    drafts.keep("boots", &answered());
    let html = reason_box(false, drafts, true);
    assert!(
        html.contains(r#"class="reason-ask reason-ask-shut""#),
        "{html}"
    );
    assert!(
        html.starts_with(r#"<div class="reason-slot reason-charted">"#),
        "nothing is open: {html}"
    );
    let ask = between(&html, r#"<div id="reason-ask""#, "\u{0}");
    assert!(
        between(ask, "chip selected", "</button>").ends_with("Good in this deck"),
        "{ask}"
    );
    assert!(ask.contains("Boots is how Namor survives a wipe"), "{ask}");
    assert!(ask.contains(">34/280<"), "{ask}");
}

#[test]
fn a_rated_cut_says_thanks_beside_its_thumbs() {
    let html = reason_box(true, Drafts::default(), false);
    let foot = between(shown(&html), r#"<div class="reason-foot">"#, "</div>");
    assert!(
        foot.contains(
            r#"</button><span class="reason-box-thanks" role="status">Thanks</span><button type="button" class=""#
        ),
        "{foot}"
    );
    assert_eq!(foot.matches(r#"class="chip reason-thumb""#).count(), 2);
}

#[test]
fn everything_pressable_in_the_reason_box_is_one_of_the_kits_raised_buttons() {
    let html = reason_box(false, Drafts::default(), true);
    let raised = ["chip", "btn", "sheet-close"];
    let mut buttons = 0;
    for button in html.split("<button").skip(1) {
        let class = between(button, r#"class=""#, r#"""#);
        assert!(
            class.split(' ').any(|name| raised.contains(&name)),
            "a button that is none of {raised:?}: {class}"
        );
        buttons += 1;
    }
    assert_eq!(
        buttons, 8,
        "the close x, two thumbs, See more, three reasons and Send"
    );
}

#[test]
fn the_box_and_the_questions_ease_on_the_shared_curve_and_hold_still_under_reduced_motion() {
    let curve = "cubic-bezier(0.2, 0.8, 0.3, 1)";
    for (opening, shutting) in [
        (".reason-grow", ".reason-grow-shut"),
        (".reason-ask", ".reason-ask-shut"),
        (
            ".reason-float > .reason-box-grown > .reason-box-text",
            ".reason-float > .reason-box > .reason-box-text",
        ),
    ] {
        let open = rule(TUNE_SHEET, opening);
        assert!(open.contains(&format!("280ms {curve}")), "{open}");
        let shut = rule(TUNE_SHEET, shutting);
        assert!(shut.contains(&format!("180ms {curve}")), "{shut}");
    }
    let ask = rule(TUNE_SHEET, ".reason-ask");
    for moved in ["height", "top", "margin"] {
        assert!(
            !between(ask, "transition:", ";").contains(moved),
            "the questions ease by opacity and transform alone: {ask}"
        );
    }
    let still = between(
        TUNE_SHEET,
        "@media (prefers-reduced-motion: reduce) {\n    .reason-float > .reason-box,",
        "}",
    );
    for part in [
        ".reason-slot,",
        ".reason-float > .reason-box > .reason-box-text,",
        ".reason-float > .reason-box-grown > .reason-box-text,",
        ".reason-grow,",
        ".reason-grow-shut,",
        ".reason-ask,",
        ".reason-ask-shut {",
        "transition: none;",
    ] {
        assert!(still.contains(part), "{part}: {still}");
    }
}

#[test]
fn neither_cuts_screen_draws_the_reason_modal() {
    for screen in CUTS_SCREENS {
        for gone in ["ReasonModal", "ReasonBubble", "reason_open"] {
            assert!(!screen.contains(gone), "{gone}");
        }
        assert!(screen.contains("on_more: move |()| driver.dispatch(Action::More)"));
    }
}

/// The questions for the cut the box is on, answered and sent, with the server's word still to
/// come.
fn sent_answers() -> Drafts {
    let mut block = answered();
    let _sent = block.offer_send();
    let mut drafts = Drafts::default();
    drafts.keep("boots", &block);
    drafts
}

/// The reason's box on a cut whose answers in `kept` are on their way, once the try at sending
/// them `lands`. With nothing landed the try is still sending.
fn reason_box_sent(kept: Drafts, lands: Option<Delivery>) -> String {
    #[component]
    fn Page(kept: Drafts, lands: Option<Delivery>) -> Element {
        let stack = use_overlay_back_stack();
        use_context_provider(|| stack);
        let drafts = use_signal(|| kept);
        let mut rating = use_signal(|| feedback::Attempt {
            number: 1,
            delivery: Delivery::Sending,
        });
        use_effect(move || {
            if let Some(delivery) = lands {
                rating.set(feedback::Attempt {
                    number: 1,
                    delivery,
                });
            }
        });
        rsx! {
            components::tune::ReasonBox {
                id: "boots",
                name: "Swiftfoot Boots",
                reason: "Boots only guards one creature at a time.",
                rated: false,
                rating: Some(rating()),
                drafts,
                charted: true,
                on_more: move |()| {},
                on_rate: move |_| {},
                div { class: "a-chart" }
            }
        }
    }
    let mut dom = VirtualDom::new_with_props(Page, PageProps { kept, lands });
    dom.rebuild_in_place();
    for _ in 0..8 {
        dom.process_events();
        dom.render_immediate(&mut NoOpMutations);
    }
    dioxus_ssr::render(&dom)
}

/// The box's questions, from their panel's opening tag to the end.
fn ask(html: &str) -> &str {
    between(html, r#"<div id="reason-ask""#, "\u{0}")
}

/// What follows Send in the box's questions.
fn under_send(html: &str) -> &str {
    let send = between(ask(html), r#"class="btn reason-send""#, "\u{0}");
    send.split_once("</button>").unwrap().1
}

#[test]
fn the_line_under_send_in_the_box_is_folded_away_until_the_questions_are_refused() {
    let shut = r#"<div class="reason-fold reason-send-fold reason-fold-shut" aria-hidden="true">"#;

    let new = reason_box(false, Drafts::default(), true);
    assert!(under_send(&new).starts_with(shut), "{new}");

    let mut drafts = Drafts::default();
    drafts.keep("boots", &answered());
    let unsent = reason_box(false, drafts, true);
    assert!(
        under_send(&unsent).starts_with(shut),
        "answers that were never sent say nothing: {unsent}"
    );

    let sending = reason_box_sent(sent_answers(), None);
    assert!(
        under_send(&sending).starts_with(shut),
        "nor do answers on their way: {sending}"
    );
    let opening = between(ask(&sending), "", ">");
    assert!(
        opening.contains(r#"class="reason-ask""#) && !opening.contains("inert"),
        "the questions stay open while they are sent: {opening}"
    );
    let send = between(ask(&sending), r#"class="btn reason-send""#, "</button>");
    assert!(
        send.contains("disabled"),
        "Send takes no second press until the server answers: {send}"
    );
}

#[test]
fn refused_questions_say_so_in_error_text_right_under_send_in_the_box_with_the_answers_as_they_were()
 {
    let html = reason_box_sent(sent_answers(), Some(Delivery::Failed));

    let line = under_send(&html);
    assert!(
        line.starts_with(r#"<div class="reason-fold reason-send-fold">"#),
        "open, and the next thing after Send: {line}"
    );
    assert!(
        line.contains(r#"<p class="reason-send-error" role="alert">Couldn&#39;t send that</p>"#)
            || line.contains(r#"<p class="reason-send-error" role="alert">Couldn't send that</p>"#),
        "{line}"
    );
    assert_eq!(html.matches("send that").count(), 1, "said once: {html}");

    let ask = ask(&html);
    let opening = between(ask, "", ">");
    assert!(
        opening.contains(r#"class="reason-ask""#) && !opening.contains("inert"),
        "the questions stay open: {opening}"
    );
    assert!(
        html.starts_with(r#"<div class="reason-slot reason-charted reason-slot-open""#),
        "{html}"
    );
    assert_eq!(ask.matches("chip selected").count(), 1, "{ask}");
    assert!(
        between(ask, "chip selected", "</button>").ends_with("Good in this deck"),
        "{ask}"
    );
    assert!(ask.contains("Boots is how Namor survives a wipe"), "{ask}");
    assert!(ask.contains(">34/280<"), "{ask}");
    let send = between(ask, r#"class="btn reason-send""#, "</button>");
    assert!(
        !send.contains("disabled"),
        "Send can be pressed again: {send}"
    );

    let foot = between(shown(&html), r#"<div class="reason-foot">"#, "</div>");
    assert!(
        foot.contains(r#"class="chip reason-thumb selected""#)
            && foot.contains(r#"aria-pressed="true""#),
        "the thumbs down stays lit: {foot}"
    );
    assert!(
        foot.contains(r#"<span class="reason-box-thanks" role="status"></span>"#),
        "no thanks for a rating that wasn't taken: {foot}"
    );
    assert!(!html.contains("toast"), "{html}");

    let sheet = rule(TUNE_SHEET, ".reason-send-error");
    assert!(
        sheet.contains("color: var(--ink-color-error, var(--color-error));"),
        "{sheet}"
    );
    assert!(sheet.contains("text-align: left;"), "{sheet}");
}

#[test]
fn answers_the_server_took_shut_the_questions_on_thanks_with_none_of_them_left() {
    let html = reason_box_sent(sent_answers(), Some(Delivery::Accepted));
    let foot = between(shown(&html), r#"<div class="reason-foot">"#, "</div>");
    assert!(
        foot.contains(&format!(
            r#"<span class="reason-box-thanks" role="status">{}</span>"#,
            feedback::THANKS_IT_HELPS
        )),
        "{foot}"
    );
    assert_eq!(
        foot.matches(r#"class="chip reason-thumb""#).count(),
        2,
        "both thumbs are back to rate the cut again: {foot}"
    );
    assert!(
        html.contains(r#"class="reason-ask reason-ask-shut""#),
        "{html}"
    );
    assert!(!html.contains("reason-slot-open"), "{html}");
    assert!(!html.contains("chip selected"), "{html}");
    // The note's field is emptied by a script, which this render doesn't run, so its count
    // stands for it.
    assert!(html.contains(">0/280<"), "{html}");
    assert!(
        under_send(&html).starts_with(
            r#"<div class="reason-fold reason-send-fold reason-fold-shut" aria-hidden="true">"#
        ),
        "nothing was refused: {html}"
    );
}

#[test]
fn a_cut_whose_answers_were_sent_comes_back_to_the_box_as_rated_with_none_of_them() {
    let mut block = answered();
    let _sent = block.offer_send();
    block.settle(Delivery::Accepted);
    let mut drafts = Drafts::default();
    drafts.keep("boots", &block);
    let html = reason_box(true, drafts, true);
    let foot = between(shown(&html), r#"<div class="reason-foot">"#, "</div>");
    assert!(
        foot.contains(r#"<span class="reason-box-thanks" role="status">Thanks</span>"#),
        "{foot}"
    );
    assert_eq!(
        foot.matches(r#"class="chip reason-thumb""#).count(),
        2,
        "{foot}"
    );
    assert!(
        html.contains(r#"class="reason-ask reason-ask-shut""#),
        "{html}"
    );
    assert!(!html.contains("chip selected"), "{html}");
    assert!(!html.contains("Boots is how Namor"), "{html}");
    assert!(html.contains(">0/280<"), "{html}");
}

#[test]
fn everything_pressable_in_the_box_with_its_questions_open_is_one_of_the_kits_raised_buttons() {
    let html = reason_box_sent(sent_answers(), Some(Delivery::Failed));
    let raised = ["chip", "btn", "sheet-close"];
    let mut buttons = 0;
    for button in html.split("<button").skip(1) {
        let class = between(button, r#"class=""#, r#"""#);
        assert!(
            class.split(' ').any(|name| raised.contains(&name)),
            "a button that is none of {raised:?}: {class}"
        );
        buttons += 1;
    }
    assert_eq!(
        buttons, 8,
        "the close x, two thumbs, See more, three reasons and Send"
    );
    let foot = between(shown(&html), r#"<div class="reason-foot">"#, "</div>");
    let up = between(foot, "<button", "</button>");
    assert!(
        up.contains(r#"class="chip reason-thumb disabled""#) && up.contains(feedback::GOOD),
        "the thumbs up is off while the questions are open: {up}"
    );
}

#[test]
fn a_hint_opened_from_the_reason_box_is_the_pages_own_with_no_place_of_the_boxs_making() {
    #[component]
    fn Page() -> Element {
        let stack = use_overlay_back_stack();
        use_context_provider(|| stack);
        use_context_provider(|| Signal::new(None::<zwipe_ui::hint::HintTopic>));
        let drafts = use_signal(Drafts::default);
        rsx! {
            components::tune::ReasonBox {
                id: "boots",
                name: "Swiftfoot Boots",
                reason: "Boots only guards one creature at a time.",
                rated: false,
                rating: None,
                drafts,
                charted: true,
                on_more: move |()| {},
                on_rate: move |_| {},
                components::hint::HintButton { topic: zwipe_ui::hint::HintTopic::ManaCurve }
            }
        }
    }
    let html = render(Page);
    let charts = between(&html, r#"<div class="reason-charts">"#, "</div>");
    assert!(
        charts.contains(r#"class="info-button""#),
        "a chart's ? is the kit's, inside the box: {charts}"
    );
    assert!(
        !html.contains("hint-popover"),
        "the hint itself is drawn by the page, not in the box: {html}"
    );

    for selector in TUNE_SHEET
        .lines()
        .filter(|line| line.contains(".hint-popover"))
    {
        assert!(
            selector.contains(".reason-modal"),
            "no rule moves a hint for the box: {selector}"
        );
    }
    let anchored = rule(components::APP_CSS, ".hint-popover.hint-anchored");
    assert!(
        anchored.contains("left: var(--hint-x);"),
        "on a wide screen the kit alone places it, inside the window: {anchored}"
    );
}

#[path = "support/click.rs"]
mod click;

/// The reason's box on a page a test can press: the cut's answers in `kept` were refused, as the
/// newest rating of the visit tells.
struct Pressed {
    dom: VirtualDom,
    /// The thumbs down.
    down: dioxus::dioxus_core::ElementId,
    /// The reasons to pick, in the order they were drawn.
    reasons: Vec<dioxus::dioxus_core::ElementId>,
}

impl Pressed {
    fn open(kept: Drafts) -> Self {
        use dioxus::dioxus_core::{AttributeValue, Mutation, Mutations};

        #[component]
        fn Page(kept: Drafts) -> Element {
            let stack = use_overlay_back_stack();
            use_context_provider(|| stack);
            let drafts = use_signal(|| kept);
            rsx! {
                components::tune::ReasonBox {
                    id: "boots",
                    name: "Swiftfoot Boots",
                    reason: "Boots only guards one creature at a time.",
                    rated: false,
                    rating: Some(feedback::Attempt {
                        number: 1,
                        delivery: Delivery::Failed,
                    }),
                    drafts,
                    charted: true,
                    on_more: move |()| {},
                    on_rate: move |_| {},
                    div { class: "a-chart" }
                }
            }
        }
        let mut dom = VirtualDom::new_with_props(Page, PageProps { kept });
        let mut edits = Mutations::default();
        dom.rebuild(&mut edits);
        let mut clicked = Vec::new();
        let mut toggles = Vec::new();
        let mut down = None;
        for edit in edits.edits {
            if let Mutation::NewEventListener { name, id } = &edit
                && name == "click"
            {
                clicked.push(*id);
            } else if let Mutation::SetAttribute {
                name: "aria-pressed",
                id,
                ..
            } = &edit
            {
                toggles.push(*id);
            } else if let Mutation::SetAttribute {
                name: "aria-label",
                value: AttributeValue::Text(label),
                id,
                ..
            } = &edit
                && label == feedback::BAD
                && down.is_none()
            {
                down = Some(*id);
            }
        }
        let down = down.unwrap();
        assert!(clicked.contains(&down), "the thumbs down takes a press");
        let reasons: Vec<_> = toggles.into_iter().filter(|id| *id != down).collect();
        assert_eq!(reasons.len(), 3, "one toggle for each reason");
        let mut page = Self { dom, down, reasons };
        page.settle();
        page
    }

    fn settle(&mut self) {
        for _ in 0..8 {
            self.dom.process_events();
            self.dom.render_immediate(&mut NoOpMutations);
        }
    }

    fn press(&mut self, target: dioxus::dioxus_core::ElementId) -> String {
        click::click(&mut self.dom, target);
        self.settle();
        dioxus_ssr::render(&self.dom)
    }
}

#[test]
fn a_refusal_is_said_each_time_the_boxs_questions_open_until_an_answer_changes() {
    let open = r#"<div class="reason-fold reason-send-fold">"#;
    let shut = r#"<div class="reason-fold reason-send-fold reason-fold-shut" aria-hidden="true">"#;
    let mut block = answered();
    let _sent = block.offer_send();
    block.settle(Delivery::Failed);
    block.flip();
    let mut drafts = Drafts::default();
    drafts.keep("boots", &block);

    let mut page = Pressed::open(drafts);
    let back = dioxus_ssr::render(&page.dom);
    assert!(
        back.contains(r#"class="reason-ask reason-ask-shut""#),
        "the cut comes back with its questions shut: {back}"
    );
    assert!(under_send(&back).starts_with(shut), "{back}");

    let down = page.down;
    let opened = page.press(down);
    assert!(
        between(ask(&opened), "", ">").contains(r#"class="reason-ask""#),
        "{opened}"
    );
    assert!(
        under_send(&opened).starts_with(open),
        "opened again, the refusal is said right under Send: {opened}"
    );
    assert_eq!(opened.matches("send that").count(), 1, "{opened}");
    assert!(
        between(ask(&opened), "chip selected", "</button>").ends_with("Good in this deck"),
        "{opened}"
    );
    assert!(
        ask(&opened).contains("Boots is how Namor survives a wipe"),
        "{opened}"
    );
    assert!(ask(&opened).contains(">34/280<"), "{opened}");
    let send = between(ask(&opened), r#"class="btn reason-send""#, "</button>");
    assert!(!send.contains("disabled"), "{send}");

    let closed = page.press(down);
    assert!(
        closed.contains(r#"class="reason-ask reason-ask-shut""#),
        "{closed}"
    );
    let again = page.press(down);
    assert!(
        under_send(&again).starts_with(open),
        "shutting the questions and opening them keeps the line: {again}"
    );

    let other = page.reasons[0];
    let changed = page.press(other);
    assert_eq!(ask(&changed).matches("chip selected").count(), 1);
    assert!(
        !between(ask(&changed), "chip selected", "</button>").ends_with("Good in this deck"),
        "another reason is picked: {changed}"
    );
    assert!(
        under_send(&changed).starts_with(shut),
        "a changed answer was never refused: {changed}"
    );
    let shut_again = page.press(down);
    assert!(
        shut_again.contains(r#"class="reason-ask reason-ask-shut""#),
        "{shut_again}"
    );
    let later = page.press(down);
    assert!(
        between(ask(&later), "", ">").contains(r#"class="reason-ask""#),
        "{later}"
    );
    assert!(
        under_send(&later).starts_with(shut),
        "nor is it said when they open after that: {later}"
    );
}

/// The reason's box on a rated cut whose rating the server has as `given`, on a screen that kept
/// `kept`.
fn reason_box_given(given: zwipe_core::http::contracts::tune::TuneVerdict, kept: Drafts) -> String {
    use zwipe_core::http::contracts::tune::TuneVerdict;

    #[component]
    fn Page(given: TuneVerdict, kept: Drafts) -> Element {
        let stack = use_overlay_back_stack();
        use_context_provider(|| stack);
        let drafts = use_signal(|| kept);
        rsx! {
            components::tune::ReasonBox {
                id: "boots",
                name: "Swiftfoot Boots",
                reason: "Boots only guards one creature at a time.",
                rated: true,
                given,
                rating: None,
                drafts,
                charted: true,
                on_more: move |()| {},
                on_rate: move |_| {},
                div { class: "a-chart" }
            }
        }
    }
    let mut dom = VirtualDom::new_with_props(Page, PageProps { given, kept });
    dom.rebuild_in_place();
    for _ in 0..8 {
        dom.process_events();
        dom.render_immediate(&mut NoOpMutations);
    }
    dioxus_ssr::render(&dom)
}

/// The box's two thumbs, up then down, each from its opening tag to its end.
fn thumbs(html: &str) -> [&str; 2] {
    let foot = between(shown(html), r#"<div class="reason-foot">"#, "</div>");
    let mut buttons = foot.split("<button").skip(1);
    let up = buttons.next().unwrap();
    let down = buttons.next().unwrap();
    assert!(up.contains(feedback::GOOD) && down.contains(feedback::BAD));
    [up, down]
}

#[test]
fn the_thumb_a_cut_was_rated_with_stays_lit_beside_thanks_and_the_other_stays_plain() {
    use zwipe_core::http::contracts::tune::TuneVerdict;

    let lit = r#"class="chip reason-thumb selected""#;
    let plain = r#"class="chip reason-thumb""#;
    for given in [TuneVerdict::Up, TuneVerdict::Down] {
        let html = reason_box_given(given, Drafts::default());
        let [up, down] = thumbs(&html);
        let (picked, other) = match given {
            TuneVerdict::Up => (up, down),
            TuneVerdict::Down => (down, up),
        };
        assert!(
            picked.contains(lit) && picked.contains(r#"aria-pressed="true""#),
            "{given:?}: {picked}"
        );
        assert!(
            other.contains(plain) && !other.contains("disabled"),
            "{given:?}: the other thumb changes the rating: {other}"
        );
        assert!(
            !other.contains(r#"aria-pressed="true""#),
            "{given:?}: {other}"
        );
        assert!(
            html.contains(r#"<span class="reason-box-thanks" role="status">Thanks</span>"#),
            "{given:?}: {html}"
        );
        assert!(
            html.contains(r#"class="reason-ask reason-ask-shut""#),
            "{given:?}: a thumbs down given before opens no questions: {html}"
        );
        assert!(!html.contains("reason-slot-open"), "{given:?}: {html}");
    }
}

#[test]
fn a_cut_come_back_to_is_lit_as_it_was_rated_with_its_draft_kept() {
    use zwipe_core::http::contracts::tune::TuneVerdict;

    let mut block = Feedback::new(true);
    block.down();
    block.pick(TuneRatingReason::ReasonUnclear);
    block.flip();
    let mut drafts = Drafts::default();
    drafts.keep("boots", &block);
    let html = reason_box_given(TuneVerdict::Up, drafts);
    let [up, down] = thumbs(&html);
    assert!(up.contains(r#"class="chip reason-thumb selected""#), "{up}");
    assert!(down.contains(r#"class="chip reason-thumb""#), "{down}");
    assert!(
        between(ask(&html), "chip selected", "</button>").ends_with("Reason unclear"),
        "the change of mind begun before is kept: {html}"
    );
}

#[test]
fn a_cut_whose_rating_is_not_known_or_was_refused_lights_no_thumb() {
    let lit = r#"class="chip reason-thumb selected""#;
    let rated = reason_box(true, Drafts::default(), true);
    assert!(
        !shown(&rated).contains(lit),
        "rated, by a server that doesn't tell which way: {rated}"
    );
    let unrated = reason_box(false, Drafts::default(), true);
    assert!(!shown(&unrated).contains(lit), "{unrated}");

    let refused = reason_box_sent(sent_answers(), Some(Delivery::Failed));
    let [up, down] = thumbs(&refused);
    assert!(
        up.contains(r#"class="chip reason-thumb disabled""#) && !up.contains("aria-pressed"),
        "{up}"
    );
    assert!(
        down.contains(lit),
        "lit only as the open questions' thumb: {down}"
    );
    let mut page = Pressed::open(sent_then_refused());
    let down_id = page.down;
    let opened = page.press(down_id);
    assert!(thumbs(&opened)[1].contains(lit), "{opened}");
    let shut = page.press(down_id);
    assert!(
        !shown(&shut).contains(lit),
        "with the questions shut a refused thumbs down is not shown as given: {shut}"
    );
}

/// Answers the server refused, kept with their questions shut.
fn sent_then_refused() -> Drafts {
    let mut block = answered();
    let _sent = block.offer_send();
    block.settle(Delivery::Failed);
    block.flip();
    let mut drafts = Drafts::default();
    drafts.keep("boots", &block);
    drafts
}

#[test]
fn a_thumb_lit_as_given_gives_way_to_the_questions_while_they_are_open() {
    use zwipe_core::http::contracts::tune::TuneVerdict;

    let mut block = Feedback::new(true);
    block.down();
    block.pick(TuneRatingReason::ReasonUnclear);
    let _sent = block.offer_send();
    let mut drafts = Drafts::default();
    drafts.keep("boots", &block);

    #[component]
    fn Page(kept: Drafts) -> Element {
        let stack = use_overlay_back_stack();
        use_context_provider(|| stack);
        let drafts = use_signal(|| kept);
        rsx! {
            components::tune::ReasonBox {
                id: "boots",
                name: "Swiftfoot Boots",
                reason: "Boots only guards one creature at a time.",
                rated: true,
                given: TuneVerdict::Up,
                rating: Some(feedback::Attempt {
                    number: 2,
                    delivery: Delivery::Sending,
                }),
                drafts,
                charted: true,
                on_more: move |()| {},
                on_rate: move |_| {},
                div { class: "a-chart" }
            }
        }
    }
    let mut dom = VirtualDom::new_with_props(Page, PageProps { kept: drafts });
    dom.rebuild_in_place();
    for _ in 0..8 {
        dom.process_events();
        dom.render_immediate(&mut NoOpMutations);
    }
    let html = dioxus_ssr::render(&dom);
    let [up, down] = thumbs(&html);
    assert!(
        up.contains(r#"class="chip reason-thumb disabled""#),
        "while a change to thumbs down is on its way the old thumbs up is off, not lit: {up}"
    );
    assert!(
        down.contains(r#"class="chip reason-thumb selected""#),
        "{down}"
    );
}

#[test]
fn the_apps_cuts_card_is_never_held_to_the_box_the_reason_leaves_it() {
    let card = ".cuts-top + .form-container .swipe-stack-card .flippable-card-wrapper.card-image";
    let image = rule(TUNE_SHEET, &format!("{card} img"));
    assert!(
        image.contains("width: 100%;")
            && image.contains("aspect-ratio: 672 / 936;")
            && image.contains("max-height: none;"),
        "the image keeps the card's size and shape: {image}"
    );
    let boxes = rule(
        TUNE_SHEET,
        &format!(
            "{card} :is(.flip-face, .flip-spin, .two-sided, .two-sided-face, .card-proxy-slot)"
        ),
    );
    assert!(
        boxes.contains("max-height: none;") && boxes.contains("flex-shrink: 0;"),
        "a box held to the stack flattens the image in it: {boxes}"
    );
    let face = rule(TUNE_SHEET, &format!("{card} > .flip-face"));
    assert!(
        face.contains("width: min(100%, 55vh * 672 / 936);"),
        "the card's width is its face's, so the shine and shadow are the image's size: {face}"
    );
}

#[test]
fn no_back_takes_the_questions_away_while_send_waits_and_a_refused_note_stays() {
    #[derive(Clone, Copy)]
    struct Held {
        rating: Signal<Option<feedback::Attempt>>,
        drafts: Signal<Drafts>,
        asking: Signal<bool>,
    }
    fn attempt(delivery: Delivery) -> feedback::Attempt {
        feedback::Attempt {
            number: 1,
            delivery,
        }
    }
    fn page() -> Element {
        let stack = use_overlay_back_stack();
        use_context_provider(|| stack);
        let asking = use_signal(|| false);
        use_context_provider(|| components::DiscardAsking(asking));
        let rating = use_signal(|| Some(attempt(Delivery::Sending)));
        let drafts = use_signal(|| {
            let mut block = answered();
            let _sent = block.offer_send();
            let mut drafts = Drafts::default();
            drafts.keep("boots", &block);
            drafts
        });
        use_context_provider(|| Held {
            rating,
            drafts,
            asking,
        });
        rsx! {
            components::tune::ReasonBox {
                id: "boots",
                name: "Swiftfoot Boots",
                reason: "Boots only guards one creature.",
                rated: false,
                rating: rating(),
                drafts,
                charted: false,
                on_more: move |()| {},
                on_rate: move |_| {},
            }
        }
    }
    fn settle(dom: &mut VirtualDom) {
        for _ in 0..8 {
            dom.process_events();
            dom.render_immediate(&mut NoOpMutations);
        }
    }
    let mut dom = VirtualDom::new(page);
    dom.rebuild_in_place();
    settle(&mut dom);
    let (mut stack, mut held) = dom.in_scope(ScopeId::APP, || {
        (
            consume_context::<components::OverlayBackStack>(),
            consume_context::<Held>(),
        )
    });
    for press in ["first", "second", "third"] {
        assert!(
            dom.in_scope(ScopeId::APP, || stack.close_top()),
            "the {press} Back is the box's"
        );
        settle(&mut dom);
        assert!(
            dom.in_scope(ScopeId::APP, || *held.asking.peek()),
            "a browser's Back goes forward again, {press}"
        );
    }

    dom.in_scope(ScopeId::APP, || {
        held.rating.set(Some(attempt(Delivery::Failed)));
    });
    settle(&mut dom);
    dom.in_scope(ScopeId::APP, || {
        let kept = held
            .drafts
            .peek()
            .reopen("boots", false, Some(Delivery::Failed));
        assert!(kept.asking_why(), "the questions stay open");
        assert_eq!(kept.note(), "Boots is how Namor survives a wipe");
        assert!(!*held.asking.peek(), "Back works as before");
    });
    assert!(
        dom.in_scope(ScopeId::APP, || stack.close_top()),
        "the next Back shuts the box"
    );
    settle(&mut dom);
    assert!(
        !dom.in_scope(ScopeId::APP, || stack.close_top()),
        "and the one after is the page's"
    );
}

#[test]
fn an_unverified_email_is_one_more_stop_with_no_want_more() {
    let html = popup(HttpTuneStatus {
        needs_verified_email: true,
        runs_used: 0,
        ..status(0)
    });
    assert!(
        html.contains("<span>Verify your email in Account to use Workshop</span>"),
        "{html}"
    );
    assert!(!html.contains("No runs left today"), "{html}");
    assert!(!html.contains("tune-want"), "{html}");
    let rows: Vec<&str> = html.split("btn tune-choice").skip(1).collect();
    assert!(!rows.is_empty(), "{html}");
    for row in rows {
        let row = row.split('>').next().unwrap_or_default();
        assert!(row.contains("disabled"), "the row is grayed: {row}");
    }
}
