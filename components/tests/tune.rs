//! Tune's popup rows and the end of Cuts: a row is a button with its kind's icon before its
//! label, only for the kinds with a screen, and the end lists the cards cut as the deck page's
//! own rows. The reason modal asks what the player thought of the cut.

#![expect(
    clippy::unwrap_used,
    reason = "test helpers: a failed parse fails the test"
)]

use components::tune::{
    CIRCLE_BACK, CutsEnd, ReasonBubble, ReasonModal, SCISSORS, THUMBS_DOWN, THUMBS_UP, TunePopup,
    WARNING, kind_icon,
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
    for word in ["Adds", "Skips", "Problems"] {
        assert!(!html.contains(word), "no dead {word} button: {html}");
    }
    assert!(html.contains("3 left today"), "{html}");
}

#[test]
fn each_kind_has_its_own_icon() {
    assert_eq!(kind_icon(Kind::Cuts), SCISSORS);
    assert_eq!(kind_icon(Kind::Adds), icons::PLUS);
    assert_eq!(kind_icon(Kind::Skips), CIRCLE_BACK);
    assert_eq!(kind_icon(Kind::Problems), WARNING);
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
    let title = head.find(">Tune</h2>").unwrap();
    let help = head.find("<button").unwrap();
    let chip = head
        .find(r#"<span class="stat-chip stat-chip-warning">Beta</span>"#)
        .unwrap();
    assert!(
        title < help && help < chip,
        "Tune, the help key, then Beta: {head}"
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
            "Tune is paused for now",
            Some("Back next month"),
            Some(2),
        ),
        (
            "down",
            down,
            "Tune is down right now",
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
        let column = between(screen, r#"div { class: "cuts-top","#, "ReasonBubble");
        assert_eq!(
            column.trim(),
            "if let Some(cut) = cut.clone() {",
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
    let working = draw(Some("Checking 2/6"));
    assert_eq!(
        working,
        r#"<div class="reason-bubble reason-ghost"><p class="reason-status" aria-live="polite">Checking 2/6</p></div>"#
    );
    let idle = draw(None);
    assert!(
        idle.starts_with(
            r#"<div class="reason-bubble reason-ghost"><p class="reason-status" aria-live="polite"></p><span"#
        ),
        "{idle}"
    );
    assert_eq!(idle.matches("reason-ghost-line").count(), 4, "{idle}");

    let own = rule(TUNE_SHEET, ".reason-ghost");
    for size in ["height", "line-height", "font-size"] {
        assert!(
            !own.contains(&format!("\n    {size}:")),
            "the waiting box keeps the reason's box and type: {own}"
        );
    }
}
