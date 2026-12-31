//! The whole app rendered to HTML at a route, with the root's contexts and no server: each screen
//! draws what it draws before its first answer lands, its loading ghost where it has one. The
//! tests here check what the screens render.

use std::cell::Cell;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use components::ThemeConfig;
use dioxus::history::{History, MemoryHistory};
use dioxus::prelude::*;
use reqwest::Url;
use uuid::Uuid;
use zwipe_client::ZwipeClient;
use zwipe_core::domain::auth::models::platform::ClientPlatform;
use zwipe_core::domain::auth::models::session::Session;
use zwipe_core::domain::user::models::settings::GameColors;
use zwipe_core::http::paths;
use zwipe_ui::deck::view::DeckView;
use zwipe_ui::hint::HintTopic;
use zwipe_ui::telemetry::SharedUsageBuffer;

use super::Route;
use crate::config::APP_VERSION;
use crate::inbound::screens::account::OpenChangeDrawers;
use crate::inbound::screens::auth::login::LoginPrefill;
use crate::inbound::shell::{DeckOpener, MenuOpen, use_footer_lift};
use crate::inbound::{caches, card_stores, catalog};
use crate::test_fixtures;

/// The app's root contexts and the router, opening at `/account`, with `session` as the session,
/// and with `drawers` the Account screen's three change drawers open over it.
#[component]
fn Root(session: Option<Session>, drawers: bool) -> Element {
    let history: Rc<dyn History> = Rc::new(MemoryHistory::with_initial_path("/account"));
    use_hook(|| provide_context(history));
    use_context_provider(|| Signal::new(session));
    use_context_provider(|| {
        Signal::new(ZwipeClient::new(Url::parse("http://127.0.0.1:9").unwrap()))
    });
    use_context_provider(|| SharedUsageBuffer::new(ClientPlatform::Web, APP_VERSION));
    use_context_provider(|| Signal::new(ThemeConfig::default()));
    use_context_provider(|| Signal::new(GameColors::default()));
    use_context_provider(|| Signal::new(components::Font::default()));
    caches::use_root_caches();
    catalog::use_catalog_cache();
    card_stores::use_card_stores();
    let overlays = components::use_overlay_back_stack();
    use_context_provider(|| overlays);
    let dialogs = components::use_dialog_host();
    use_context_provider(|| dialogs);
    use_context_provider(|| Signal::new(None::<HintTopic>));
    use_context_provider(|| components::SplashGate(Signal::new(true)));
    use_context_provider(|| MenuOpen(Signal::new(false)));
    use_context_provider(|| LoginPrefill(Signal::new(None)));
    DeckOpener::use_provider();
    use_footer_lift();
    rsx! {
        components::ToastStack { default_duration: components::TOAST_NORMAL,
            Router::<Route> {}
            if drawers {
                OpenChangeDrawers {}
            }
        }
    }
}

/// The app at `/account` with `session`, rendered.
pub(super) fn app(session: Option<Session>) -> VirtualDom {
    let mut dom = VirtualDom::new_with_props(
        Root,
        RootProps {
            session,
            drawers: false,
        },
    );
    dom.rebuild_in_place();
    dom
}

/// Navigates to `route` and renders what it draws.
pub(super) fn go(dom: &mut VirtualDom, route: Route) {
    dom.in_scope(ScopeId::APP, || {
        dioxus::router::root_router().unwrap().push(route);
    });
    // The router repaints once queued events run; this renders the new route now.
    dom.mark_all_dirty();
    dom.render_immediate_to_vec();
}

/// Each route's path and the HTML the app draws there, visited in turn by one app, signed in as a
/// made-up user or signed out. A test thread holds one signed-in app: the leave guard keeps its
/// signals in the thread, so a second signed-in app would read the first one's.
fn pages(signed_in: bool, routes: impl IntoIterator<Item = Route>) -> Vec<(String, String)> {
    let mut dom = app(signed_in.then(test_fixtures::session));
    routes
        .into_iter()
        .map(|route| {
            let path = route.to_string();
            go(&mut dom, route);
            (path, dioxus_ssr::render(&dom))
        })
        .collect()
}

/// The HTML the signed-in app draws at About, which holds no form, with the Account screen's
/// three change drawers open over it. It draws on a thread of its own in the test's runtime, as
/// the leave guard holds one signed-in app per thread.
fn account_drawers() -> (String, String) {
    let runtime = tokio::runtime::Handle::current();
    let html = std::thread::spawn(move || {
        let _runtime = runtime.enter();
        let mut dom = VirtualDom::new_with_props(
            Root,
            RootProps {
                session: Some(test_fixtures::session()),
                drawers: true,
            },
        );
        dom.rebuild_in_place();
        go(&mut dom, Route::About {});
        dioxus_ssr::render(&dom)
    })
    .join()
    .unwrap();
    ("account drawers".to_owned(), html)
}

/// The HTML the app draws at `route`, signed in as a made-up user or signed out.
fn page(signed_in: bool, route: Route) -> String {
    pages(signed_in, [route])
        .pop()
        .map(|(_, html)| html)
        .unwrap()
}

/// A deck id for the deck routes; no deck answers to it, so its screens stay on their ghosts.
fn deck_id() -> Uuid {
    Uuid::from_u128(7)
}

/// The opening tag of the element whose `id` is `id`.
fn tag_with_id<'html>(html: &'html str, id: &str) -> &'html str {
    let at = html
        .find(&format!("id=\"{id}\""))
        .unwrap_or_else(|| panic!("no #{id}"));
    let start = html.get(..at).and_then(|head| head.rfind('<')).unwrap();
    let tail = html.get(start..).unwrap();
    tail.get(..=tail.find('>').unwrap()).unwrap()
}

/// The `<div` depth of the point `to` relative to the point `from`, which comes first: 0 when
/// the two sit at one level, as siblings do.
fn depth_between(html: &str, from: usize, to: usize) -> i64 {
    let span = html.get(from..to).unwrap();
    let opened = i64::try_from(span.matches("<div").count()).unwrap();
    let closed = i64::try_from(span.matches("</div>").count()).unwrap();
    opened.saturating_sub(closed)
}

// Off the browser, screens start their timers on tokio.
#[tokio::test]
async fn every_sign_in_and_account_field_shows_its_label_and_no_placeholder() {
    let signed_out = pages(
        false,
        [
            Route::Login {},
            Route::Register {},
            Route::ForgotPassword {},
        ],
    );
    let drawers = [account_drawers()];
    let fields: [&[&str]; 4] = [
        &["identity", "password"],
        &["username", "email", "password", "confirm_password"],
        &["email"],
        &[
            "new_username",
            "username_password",
            "new_email",
            "email_password",
            "current_password",
            "new_password",
            "confirm_password",
        ],
    ];
    for ((path, html), ids) in signed_out.iter().chain(&drawers).zip(fields) {
        for id in ids {
            assert!(
                html.contains(&format!("<label class=\"label\" for=\"{id}\">")),
                "{path}: #{id} has its label"
            );
            let input = tag_with_id(html, id);
            assert!(
                !input.contains("placeholder"),
                "{path}: #{id} repeats its label as a placeholder: {input}"
            );
        }
    }
}

#[tokio::test]
async fn every_form_leaves_its_checks_to_the_screen_and_submits_on_enter() {
    let signed_out = pages(
        false,
        [
            Route::Login {},
            Route::Register {},
            Route::ForgotPassword {},
        ],
    );
    let signed_in = pages(true, [Route::CreateDeck {}]);
    let drawers = [account_drawers()];
    let mut forms = 0_usize;
    for (path, html) in signed_out.iter().chain(&signed_in).chain(&drawers) {
        let opened: Vec<&str> = html.split("<form ").skip(1).collect();
        assert!(!opened.is_empty(), "{path} draws a form");
        for form in &opened {
            let (tag, body) = form.split_once('>').unwrap();
            assert!(
                tag.contains("novalidate=true"),
                "{path}: the browser's checks would block Enter on an invalid email: <form {tag}>"
            );
            assert!(
                body.starts_with("<button type=\"submit\" hidden=true></button>"),
                "{path}: a form opens with its hidden default button: {body:.200}"
            );
        }
        assert_eq!(
            html.matches("type=\"submit\"").count(),
            opened.len(),
            "{path}: the hidden default button is each form's one submit button"
        );
        forms = forms.saturating_add(opened.len());
    }
    assert_eq!(
        forms, 7,
        "the sign-in screens, the deck form and the three account drawers"
    );
}

/// The kit's sheet keys go to the open sheet that comes last in the document, so Themes, which
/// opens over the menu, has to follow it.
#[tokio::test]
async fn the_menu_s_themes_sheet_comes_after_the_menu_and_the_page_so_the_keys_are_its_own() {
    for signed_in in [true, false] {
        let html = page(signed_in, Route::About {});
        let at = |mark: &str| {
            html.rfind(mark)
                .unwrap_or_else(|| panic!("no {mark}: {html}"))
        };
        let themes = at("class=\"web-theme-sheet\"");
        assert!(
            at("class=\"menu-drawer-body\"") < themes,
            "signed in {signed_in}: the menu's drawer comes first"
        );
        if signed_in {
            assert!(
                at("</main>") < themes,
                "the page's own sheets come first too"
            );
        }
    }
}

/// Sets is one of the header's links, signed in or out, and the header draws no button of its own
/// for it: a render of the shell holds that one link. The menu's entries are pinned in
/// `shell::top_nav`'s tests.
#[tokio::test]
async fn the_header_links_sets_once() {
    for signed_in in [false, true] {
        let html = page(signed_in, Route::About {});
        assert_eq!(
            html.matches("href=\"/sets\"").count(),
            1,
            "the header links Sets once, signed in {signed_in}"
        );
    }
}

#[tokio::test]
async fn a_phone_opens_a_deck_on_its_cards_with_the_switch_and_no_word_in_the_dock() {
    let html = page(
        true,
        Route::ViewDeck {
            deck_id: deck_id(),
            view: None,
        },
    );
    let (_, layer) = html
        .split_once("web-cards-layer")
        .expect("the deck opens on its Cards");
    assert!(layer.contains("deck-page-switch"), "{layer}");
    assert!(
        !html.contains("dock-word"),
        "the dock holds actions alone: {html}"
    );
}

#[tokio::test]
async fn the_cards_layer_ends_its_column_with_the_footer_above_its_dock() {
    let html = page(
        true,
        Route::ViewDeck {
            deck_id: deck_id(),
            view: Some(DeckView::Cards),
        },
    );
    let (_, layer) = html.split_once("web-cards-layer").unwrap();
    let content = layer.find("web-deck-cards-view").unwrap();
    let footer = layer.find("web-site-footer").unwrap();
    let dock = layer.find("action-dock action-dock-right").unwrap();
    assert!(
        content < footer && footer < dock,
        "the layer ends as a screen does, with the site footer, before its dock"
    );
}

#[tokio::test]
async fn about_is_the_changelog_and_the_footer_carries_privacy_and_the_credits() {
    for signed_in in [false, true] {
        let html = page(signed_in, Route::About {});
        let (screen, footer) = html.split_once("web-site-footer").unwrap();
        assert!(
            screen.contains("changelog-screen"),
            "About is the Changelog"
        );
        for footer_only in ["href=\"/privacy\"", "Scryfall", "Fan Content Policy"] {
            assert!(
                !screen.contains(footer_only),
                "About draws no {footer_only}, signed in {signed_in}"
            );
            assert!(
                footer.contains(footer_only),
                "the footer carries {footer_only}, signed in {signed_in}"
            );
        }
    }
}

#[tokio::test]
async fn the_deck_form_and_its_ghost_hold_profile_tags_and_targets_in_one_form() {
    let pages = pages(
        true,
        [Route::CreateDeck {}, Route::EditDeck { deck_id: deck_id() }],
    );
    let (_, create) = &pages[0];
    let heads: Vec<&str> = create
        .split("<section class=\"form-section\"><h2>")
        .skip(1)
        .filter_map(|rest| rest.split_once("</h2>").map(|(head, _)| head))
        .collect();
    assert_eq!(heads, ["Profile", "Tags", "Targets"]);
    assert!(
        create.contains("<form class=\"deck-form\""),
        "Enter finds the one form around every field"
    );
    let (_, ghost) = &pages[1];
    assert_eq!(
        ghost.matches("<section class=\"form-section\">").count(),
        3,
        "Edit's ghost holds the three sections: {ghost}"
    );
    assert!(
        !ghost.contains("<h2>Profile"),
        "the ghost has no words: {ghost}"
    );
}

#[tokio::test]
async fn settings_holds_a_font_row_in_appearance_shapes_only_while_it_loads() {
    let html = page(true, Route::Config {});
    let font = html
        .find(r#"<span class="ghost-box">Font</span>"#)
        .expect("a Font row");
    let cards = html
        .find(r#"<span class="ghost-box">Cards</span>"#)
        .expect("the Cards heading");
    assert!(font < cards, "Font sits in Appearance: {html}");
    let row = html.get(font..cards).unwrap_or_default();
    assert_eq!(
        row.matches("chip ghost-box").count(),
        2,
        "both faces as ghosts: {row}"
    );
    assert!(
        !row.contains("font-choice"),
        "no live buttons while loading: {row}"
    );
}

#[tokio::test]
async fn the_not_found_page_says_where_it_ended_without_a_second_title() {
    let html = page(
        true,
        Route::NotFound {
            segments: vec!["nowhere".to_owned()],
        },
    );
    // A phone's header carries the title, so the page itself holds no h1 beside it.
    assert!(html.matches("<h1").count() <= 1, "{html}");
    assert!(
        html.contains("The link may be old or incomplete."),
        "{html}"
    );
}

#[tokio::test]
async fn a_phone_s_header_carries_a_section_s_title_and_its_page_holds_no_title_row() {
    // Off the browser the window reads as a phone's, so the nav is the folded header.
    let routes = [
        Route::Home {},
        Route::DeckList {},
        Route::Config {},
        Route::Guides { tag: None, q: None },
        Route::Sets {},
        Route::NotFound {
            segments: vec!["nowhere".to_owned()],
        },
    ];
    for (path, html) in pages(true, routes) {
        assert!(
            !html.contains(r#"class="screen-title""#),
            "{path}: the page spends no row on the title: {html}"
        );
        let headings = html.matches("<h1").count();
        let in_header = html.matches(r#"<h1 class="header-title-text">"#).count();
        assert!(
            headings == in_header && in_header <= 1,
            "{path}: the header's title is the page's one h1: {html}"
        );
    }
}

#[tokio::test]
async fn a_phone_s_card_page_spends_no_row_on_its_title() {
    // Off the browser the window reads as a phone's, where the header bar carries the card's name.
    let html = page(
        true,
        Route::CardNamed {
            slug: "sol-ring".to_owned(),
            open: None,
            printing: None,
        },
    );
    assert!(!html.contains(r#"class="screen-title""#), "{html}");
}

#[tokio::test]
async fn a_phone_draws_the_shared_deck_page() {
    // Off the browser the window reads as a phone's.
    let html = page(
        true,
        Route::ViewDeck {
            deck_id: deck_id(),
            view: None,
        },
    );
    assert!(
        html.contains(r#"class="deck-page deck-page-split""#),
        "the phone splits the one shared page: {html}"
    );
    assert!(
        html.contains(r#"data-fold="Profile""#) || html.contains("deck-fold"),
        "{html}"
    );
}

#[tokio::test]
async fn the_profile_dock_holds_edit_alone() {
    // Share, Buy and Clone are in the head's more options menu, not the dock.
    let html = page(
        true,
        Route::ViewDeck {
            deck_id: deck_id(),
            view: Some(DeckView::Profile),
        },
    );
    for label in ["Clone", "Share", "Buy"] {
        assert!(
            !html.contains(&format!("aria-label=\"{label}\"")),
            "{label} is off the dock: {html}"
        );
    }
    assert!(
        html.contains("aria-label=\"Edit\">"),
        "Edit needs nothing the deck sends"
    );
}

#[tokio::test]
async fn the_commanders_ghosts_hold_each_list_s_show_row_and_suggested_s_header_and_show_more() {
    let html = page(true, Route::Commanders {});
    let (maybeboard, suggested) = html.split_once("web-suggested").unwrap();
    let maybeboard = maybeboard.split_once("web-maybeboard").unwrap().1;
    // Show and its one Art chip, selected, as the loaded row holds.
    let show_row = concat!(
        "<span class=\"chip-row-label\">",
        "<span class=\"skeleton-bar ghost-text\" style=\"width: 4ch\"></span></span>",
        "<button type=\"button\" class=\"chip selected ghost-box\" tabindex=\"-1\" ",
        "aria-hidden=\"true\"><span>Art</span></button></div>",
    );
    for (list, ghost) in [("Maybeboard", maybeboard), ("Suggested", suggested)] {
        assert!(ghost.contains(show_row), "{list}'s Show row: {ghost}");
    }

    let (_, header) = suggested.split_once("home-section-head").unwrap();
    let title = header.find("width: 9ch").unwrap();
    let hint = header.find("info-button ghost-box").unwrap();
    let more = header.find("more-menu-button ghost-box").unwrap();
    assert!(
        title < hint && hint < more,
        "the title, its ?, then more options: {header:.600}"
    );

    let panel = html
        .find("<section class=\"deck-fold row-enter maybeboard-list card-list-fold\"")
        .unwrap();
    let more = html.find("<div class=\"card-list-more\">").unwrap();
    assert!(panel < more, "Show more follows the list");
    assert_eq!(
        depth_between(&html, panel, more),
        0,
        "Show more sits under the panel, not as a row in it"
    );
}

#[tokio::test]
async fn a_list_ghost_s_hint_follows_its_title() {
    for (path, html) in pages(true, [Route::Commanders {}]) {
        let hinted: Vec<&str> = html
            .split("home-section-head\">")
            .skip(1)
            .filter_map(|head| head.split_once("</div><span class=\"info-button ghost-box\""))
            .map(|(title, _)| title)
            .filter(|title| !title.contains("<section"))
            .collect();
        assert!(
            !hinted.is_empty(),
            "{path} ghosts a list with its ? right after the title"
        );
        for title in hinted {
            assert!(title.contains("ghost-text"), "{path}: {title:.300}");
        }
    }
}

#[tokio::test]
async fn the_staples_ghost_puts_its_chip_rows_under_the_heading() {
    let html = page(true, Route::Playstyle {});
    let (_, staples) = html
        .split_once("web-playstyle-cell web-playstyle-staples\">")
        .unwrap();
    let head = staples.find("home-section-head").unwrap();
    let chips = staples.find("<div class=\"chip-row\"").unwrap();
    let rows = staples.find("<div class=\"card-row\" aria-hidden").unwrap();
    assert!(
        head < chips && chips < rows,
        "the Type and Color rows sit under the heading, over the rows: {staples:.600}"
    );
}

#[tokio::test]
async fn add_and_remove_show_their_from_row_over_the_card_with_no_visible_title() {
    let routes = [
        Route::AddDeckCard { deck_id: deck_id() },
        Route::RemoveDeckCard { deck_id: deck_id() },
    ];
    for (path, html) in pages(true, routes) {
        let from = html.find("<div class=\"swipe-source-row\">").unwrap();
        let card = html.find("swipe-stack").unwrap();
        assert!(from < card, "{path}: the From row above the card");
        assert!(
            !html.contains("web-screen-title"),
            "{path}: the header names the screen, so no title over the card"
        );
        assert!(
            !html.contains("swipe-bottom-chips"),
            "{path}: no chips by the dock"
        );
    }
}

#[tokio::test]
async fn a_set_s_and_a_search_s_swipe_load_as_a_card_in_the_real_card_s_box() {
    let card = Some(Uuid::nil().to_string());
    let routes = [
        Route::SetCards {
            code: "neo".to_owned(),
            swipe: card.clone(),
        },
        Route::Search {
            q: "goblin".to_owned(),
            swipe: card,
        },
    ];
    for (path, html) in pages(false, routes) {
        assert!(html.contains("card-ghost-stack"), "{path}: {html}");
        assert!(!html.contains("skeleton-image"), "{path}: {html}");
    }
}

/// A server on this machine that answers every request with a 500, and its address. It runs until
/// the test process ends.
fn failing_server() -> Url {
    use std::io::{Read, Write};

    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let mut stream = stream.unwrap();
            let mut request = [0; 4096];
            let _read = stream.read(&mut request);
            let _sent = stream.write_all(
                b"HTTP/1.1 500 Internal Server Error\r\ncontent-length: 0\r\nconnection: close\r\n\r\n",
            );
        }
    });
    Url::parse(&format!("http://{address}")).unwrap()
}

#[tokio::test]
async fn a_failed_activity_load_is_reported_under_the_activity_screen() {
    let mut dom = app(Some(test_fixtures::session()));
    let usage = dom.in_scope(ScopeId::APP, || {
        consume_context::<Signal<ZwipeClient>>().set(ZwipeClient::new(failing_server()));
        consume_context::<SharedUsageBuffer>()
    });
    go(&mut dom, Route::Activity {});
    let mut report = None;
    for _ in 0..100 {
        let _idle =
            tokio::time::timeout(std::time::Duration::from_millis(100), dom.wait_for_work()).await;
        dom.render_immediate_to_vec();
        report = usage
            .snapshot_and_zero()
            .into_iter()
            .flat_map(|batch| batch.client_errors)
            .find(|error| error.action == "load_activity");
        if report.is_some() {
            break;
        }
    }
    assert_eq!(report.unwrap().screen, "activity");
}

/// Runs what the last move queued: the router's repaint, then the gate's effect.
fn settle(dom: &mut VirtualDom) {
    for _ in 0..8 {
        dom.process_events();
        dom.render_immediate_to_vec();
    }
}

#[tokio::test]
async fn back_from_the_login_the_gate_opened_leaves_the_gated_page_behind() {
    let mut dom = app(None);
    settle(&mut dom);
    let history = dom.in_scope(ScopeId::APP, consume_context::<Rc<dyn History>>);
    go(&mut dom, Route::PrivacyPolicy {});
    settle(&mut dom);
    go(&mut dom, Route::Activity {});
    settle(&mut dom);
    assert_eq!(
        history.current_route(),
        "/login",
        "the gate asks for a login"
    );

    dom.in_scope(ScopeId::APP, || {
        dioxus::router::root_router().unwrap().go_back();
    });
    settle(&mut dom);
    assert_eq!(history.current_route(), "/privacy", "one Back leaves Login");
}

/// A server that answers every read of `deck`'s profile with the profile and every other request
/// with a 500, and how many times the profile was read.
fn profile_server(deck: Uuid) -> (Url, Arc<AtomicUsize>) {
    use std::io::{Read, Write};

    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    let reads = Arc::new(AtomicUsize::new(0));
    let counted = Arc::clone(&reads);
    let asked = format!("GET {} ", paths::deck_profile_route(deck));
    let profile = serde_json::json!({
        "id": deck,
        "name": "Test deck",
        "user_id": Uuid::nil(),
        "card_count": 0,
    })
    .to_string();
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let mut stream = stream.unwrap();
            let mut request = [0; 4096];
            let read = stream.read(&mut request).unwrap_or(0);
            let (status, body) = if request[..read].starts_with(asked.as_bytes()) {
                counted.fetch_add(1, Ordering::SeqCst);
                ("200 OK", profile.as_str())
            } else {
                ("500 Internal Server Error", "")
            };
            let _sent = write!(
                stream,
                "HTTP/1.1 {status}\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
                body.len()
            );
        }
    });
    (Url::parse(&format!("http://{address}")).unwrap(), reads)
}

/// Lets the app and its requests run for a moment.
async fn run_for(dom: &mut VirtualDom, moment: Duration) {
    let started = tokio::time::Instant::now();
    while started.elapsed() < moment {
        settle(dom);
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    settle(dom);
}

/// How many times a deck's profile was read by its page, opened while a save to the deck is out:
/// once the page gave up waiting for the save, and once the save has landed. With `leave` the page
/// goes before the save lands.
async fn profile_reads_around_a_slow_save(leave: bool) -> (usize, usize) {
    let deck_id = deck_id();
    let mut dom = app(Some(test_fixtures::session()));
    let (url, reads) = profile_server(deck_id);
    let landed = Rc::new(Cell::new(false));
    let save = Rc::clone(&landed);
    dom.in_scope(ScopeId::APP, || {
        consume_context::<Signal<ZwipeClient>>().set(ZwipeClient::new(url));
        components::spawn_deck_write(deck_id, Uuid::from_u128(8), async move {
            while !save.get() {
                tokio::time::sleep(Duration::from_millis(20)).await;
            }
        });
    });
    go(
        &mut dom,
        Route::ViewDeck {
            deck_id,
            view: None,
        },
    );
    run_for(
        &mut dom,
        components::SETTLE_WAIT.saturating_add(Duration::from_millis(600)),
    )
    .await;
    let early = reads.load(Ordering::SeqCst);
    if leave {
        go(&mut dom, Route::PrivacyPolicy {});
        settle(&mut dom);
    }
    landed.set(true);
    run_for(&mut dom, Duration::from_millis(600)).await;
    (early, reads.load(Ordering::SeqCst))
}

/// QW697: a deck opened again while its Stop sharing was out kept offering the dead link.
#[tokio::test]
async fn a_deck_read_ahead_of_a_slow_save_is_read_again_once_it_lands() {
    assert_eq!(profile_reads_around_a_slow_save(false).await, (1, 2));
}

#[tokio::test]
async fn a_deck_left_before_the_slow_save_lands_is_not_read_again() {
    assert_eq!(profile_reads_around_a_slow_save(true).await, (1, 1));
}
