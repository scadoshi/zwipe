//! The frames screens draw in.

use components::screen_return::{UNDER_LAYER, replay_entrances, use_screen_returns};
use components::{
    ExternalLink, Opening, ScreenTitle, SiteFooter, TitleAction, use_title_in_header,
};
use dioxus::prelude::*;
use zwipe_client::ZwipeClient;
use zwipe_core::domain::auth::models::session::Session;

use crate::inbound::catalog::CatalogCache;
use crate::inbound::chrome::shortcuts_sheet::use_global_keys;
use crate::inbound::router::Route;
use crate::inbound::shell::top_nav::{
    OverlayTitles, PageTitle, PublicNav, Shell, use_screen_hint, use_shown_title,
    use_title_in_header_provider,
};

/// zwipe.net's Community page, which the footer links out to.
const COMMUNITY_URL: &str = "https://zwipe.net/community";

/// zwipe.net's Contribute page, which the footer links out to.
const CONTRIBUTE_URL: &str = "https://zwipe.net/contribute";

/// The layout over the auth routes: [`PublicFrame`] inside the opening sequence, mounted once
/// above them so moving between auth screens keeps the sphere and swaps only the pane.
#[component]
pub fn AuthFrame() -> Element {
    rsx! {
        Opening {
            PublicFrame {}
        }
    }
}

/// The layout over the public routes: the public nav over the screen.
#[component]
pub fn PublicFrame() -> Element {
    // Provided here, over both the nav and the screen, so the nav's back and
    // title and a titled screen's `?` follow the screen and the overlays over
    // it, and the screen knows whether the header carries its title.
    let own = use_context_provider(|| Signal::new(None::<PageTitle>));
    use_context_provider(|| OverlayTitles(Signal::new(Vec::new())));
    let page = use_shown_title(own);
    use_screen_hint(page);
    use_title_in_header_provider();
    rsx! {
        div { class: "web-shell web-public",
            // First in the tab order, shown only while focused: moves the focus past the nav.
            a {
                class: "skip-link btn-action",
                href: "#content",
                onclick: move |e: MouseEvent| {
                    e.prevent_default();
                    document::eval(super::top_nav::SKIP_TO_CONTENT_JS);
                },
                "Skip to content"
            }
            PublicNav {}
            main { class: "web-main", id: "content", tabindex: "-1",
                Outlet::<Route> {}
            }
        }
    }
}

/// The layout over every route but the auth screens: the signed-in nav
/// with a live session, so the one [`Shell`] stays mounted from screen to
/// screen. Without one, a route open to everyone (Privacy policy, About,
/// a shared deck, a card page, the card search's results, the guides, Not
/// found) gets the public nav, and an authed route draws nothing while
/// its gate sends the user to Login.
#[component]
pub fn OpenFrame() -> Element {
    let session: Signal<Option<Session>> = use_context();
    let route: Route = use_route();
    use_set_chips();
    let signed_in = session.read().as_ref().is_some_and(|s| !s.is_expired());
    rsx! {
        if signed_in {
            Shell {}
        } else if is_open(&route) {
            PublicFrame {}
        } else {
            Outlet::<Route> {}
        }
    }
}

/// Provides the set chips to every screen in the frame: the root's catalog for the symbols, and a
/// tap opening the set's page.
fn use_set_chips() {
    let navigator = use_navigator();
    let cache: CatalogCache = use_context();
    let client: Signal<ZwipeClient> = use_context();
    let open = use_callback(move |code: String| {
        navigator.push(Route::SetCards { code, swipe: None });
    });
    use_hook(move || cache.ensure_set_catalog(client));
    use_context_provider(|| components::SetChips {
        catalog: cache.0,
        open,
    });
}

/// Whether `route` is open to everyone, so a signed-out visit draws it. Every route is named,
/// so a new one is decided here before it builds.
fn is_open(route: &Route) -> bool {
    match route {
        Route::PrivacyPolicy {}
        | Route::About {}
        | Route::SharedDeck { .. }
        | Route::CardNamed { .. }
        | Route::CardPrinting { .. }
        | Route::Search { .. }
        | Route::Sets {}
        | Route::SetCards { .. }
        | Route::Guides { .. }
        | Route::GuidePage { .. }
        | Route::NotFound { .. } => true,
        // The auth screens sit in their own frame; the rest need a session.
        Route::Login {}
        | Route::Register {}
        | Route::ForgotPassword {}
        | Route::Home {}
        | Route::Account {}
        | Route::Config {}
        | Route::Activity {}
        | Route::DeckList {}
        | Route::Commanders {}
        | Route::Playstyle {}
        | Route::CreateDeck {}
        | Route::EditDeck { .. }
        | Route::ViewDeck { .. }
        | Route::AddDeckCard { .. }
        | Route::RemoveDeckCard { .. }
        | Route::TuneCuts { .. }
        | Route::TuneAdds { .. } => false,
    }
}

/// A screen under the top nav. `title` is the screen's one h1 with the `?`
/// (`on_hint`) right after it, and names the browser tab. A section's title
/// sits at the top of the content ([`ScreenTitle`]) on a wide window and in
/// the folded header below the nav's breakpoint, where the page spends no row
/// on it ([`TitleInHeader`](components::TitleInHeader)). `named` says the
/// title is a name (a card's, a set's, a deck's), which stays on the page at
/// every width and leaves the header's middle empty. The screen scrolls as one
/// column, and a wide window ends it with zwipe.net's footer; a swipe screen
/// fills the window, so its footer starts below the fold. `titled` says the
/// screen draws its own h1, and puts the `?` after it from the shell's
/// [`ScreenHint`](components::ScreenHint); a section's screen drops its own
/// h1 while the header carries the title. `on_back` gives the screen a back arrow of its own, in
/// place of the one its route has (or the empty slot where the route has
/// none).
/// `title_tail` follows the title on its row where the screen draws it, a fact chip beside it.
/// `title_count` follows the title in the muted color wherever the title is drawn.
/// `title_action` is the title's button, after the `?` wherever the title is drawn.
/// `title_ghost` says the screen is loading: the title shows as a bar its length wherever it is
/// drawn, and names the tab in words.
/// `rows_in` says the screen's list has its rows: the first ones it gets take their ghosts' place
/// without easing in, and later ones, a new search's too, ease in.
/// While `covered`, a screen of its own is over it (a form's picker on a
/// phone): it is not painted, focused or tapped, and when the cover comes
/// off its entrances run again, as a route coming back would.
#[component]
pub fn ScreenFrame(
    title: String,
    #[props(default)] on_hint: Option<Callback<()>>,
    #[props(default)] titled: bool,
    #[props(default)] named: bool,
    #[props(default)] on_back: Option<Callback<()>>,
    #[props(default)] covered: bool,
    #[props(default)] title_tail: Option<Element>,
    #[props(default)] title_action: Option<TitleAction>,
    #[props(default)] title_ghost: bool,
    #[props(default)] title_count: Option<String>,
    #[props(default)] rows_in: bool,
    children: Element,
) -> Element {
    let returns = use_screen_returns(covered);
    let mut landed = use_hook(|| CopyValue::new(false));
    if rows_in && !*landed.peek() {
        landed.set(true);
    }
    use_effect(move || {
        if returns() > 0 {
            replay_entrances(FRAME_ROOT);
        }
    });
    let page = try_use_context::<Signal<Option<PageTitle>>>();
    // `?` opens the same hint the `?` button does.
    use_global_keys(on_hint);
    let in_header = use_title_in_header() && !named;
    let page_title = title.clone();
    let count = title_count.clone();
    use_effect(use_reactive!(|page_title,
                              named,
                              title_ghost,
                              count,
                              on_hint,
                              title_action,
                              on_back| {
        if let Some(mut page) = page {
            page.set(Some(PageTitle {
                title: page_title,
                section: !named,
                ghost: title_ghost,
                count,
                on_hint,
                action: title_action,
                on_back,
            }));
        }
    }));
    use_drop(move || {
        if let Some(mut page) = page {
            page.set(None);
        }
    });
    rsx! {
        document::Title { "{title} | Zwipe" }
        div {
            class: if covered { "screen web-screen web-scroll-screen {UNDER_LAYER}" } else { "screen web-screen web-scroll-screen" },
            class: if *landed.peek() { "rows-land" },
            "inert": covered.then_some(""),
            // A titled screen draws its own h1, with the `?` after it from the
            // shell's ScreenHint; the header draws a section's while it carries it.
            if !titled && !in_header {
                ScreenTitle { title, on_hint, ghost: title_ghost, action: title_action,
                    if let Some(count) = title_count {
                        span { class: "title-count", "{count}" }
                    }
                    {title_tail}
                }
            }
            {children}
            WebFooter {}
        }
    }
}

/// The element a [`ScreenFrame`] draws, as its entrances' replay finds it.
const FRAME_ROOT: &str = ".screen.web-screen";

/// The year this app was built, the earliest its footer shows.
const BUILT_YEAR: i32 = include!(concat!(env!("OUT_DIR"), "/built_year.rs"));

/// zwipe.net's footer at a page's end: Privacy policy on the app's own
/// route, Community and Contribute out to zwipe.net. [`ScreenFrame`] ends
/// every screen with it, and a full-window overlay that scrolls as a screen
/// does (swipe select) ends with it too.
#[component]
pub(crate) fn WebFooter() -> Element {
    rsx! {
        SiteFooter { built: BUILT_YEAR, class: "web-site-footer".to_owned(),
            Link { to: Route::PrivacyPolicy {}, "Privacy policy" }
            ExternalLink { href: COMMUNITY_URL, "Community" }
            ExternalLink { href: CONTRIBUTE_URL, "Contribute" }
        }
    }
}

#[cfg(test)]
mod tests {
    use uuid::Uuid;
    use zwipe_core::domain::card::slug;
    use zwipe_ui::screens::card_search::Destination;

    use super::*;
    use crate::inbound::cards::card_search::route_of;

    #[test]
    fn the_build_knows_its_year() {
        assert!((2027..=components::current_year()).contains(&BUILT_YEAR));
    }

    #[test]
    fn every_page_the_card_search_opens_is_open_signed_out() {
        let destinations = [
            Destination::Card(slug::card_slug("Sol Ring").unwrap()),
            Destination::Printing {
                path: slug::printing_path("_____", Uuid::new_v4()),
            },
            Destination::Results {
                query: "solemn".to_owned(),
            },
        ];
        for destination in destinations {
            let route = route_of(destination.clone()).unwrap();
            assert!(is_open(&route), "{destination:?} opens {route:?}");
        }
    }

    #[test]
    fn the_public_pages_are_open_and_the_rest_need_a_session() {
        let id = Uuid::new_v4();
        let open = [
            Route::PrivacyPolicy {},
            Route::About {},
            Route::SharedDeck {
                owner: "owner".to_owned(),
                slug: "deck".to_owned(),
                token: "token".to_owned(),
                view: None,
            },
            Route::CardNamed {
                slug: "sol-ring".to_owned(),
                open: None,
                printing: None,
            },
            Route::CardPrinting {
                slug: "sol-ring".to_owned(),
                id,
                open: None,
                printing: None,
            },
            Route::Search {
                q: "sol".to_owned(),
                swipe: None,
            },
            Route::Guides { tag: None, q: None },
            Route::GuidePage {
                slug: "first-deck".to_owned(),
            },
            Route::NotFound {
                segments: vec!["nowhere".to_owned()],
            },
        ];
        let gated = [
            Route::Login {},
            Route::Register {},
            Route::ForgotPassword {},
            Route::Home {},
            Route::Account {},
            Route::Config {},
            Route::Activity {},
            Route::DeckList {},
            Route::Commanders {},
            Route::Playstyle {},
            Route::CreateDeck {},
            Route::EditDeck { deck_id: id },
            Route::ViewDeck {
                deck_id: id,
                view: None,
            },
            Route::AddDeckCard { deck_id: id },
            Route::RemoveDeckCard { deck_id: id },
            Route::TuneCuts { deck_id: id },
            Route::TuneAdds { deck_id: id },
        ];
        for route in open {
            assert!(is_open(&route), "{route:?}");
        }
        for route in gated {
            assert!(!is_open(&route), "{route:?}");
        }
    }
}
