//! Every route, at resource paths: a deck lives under `/decks/:deck_id`,
//! and its screens under it.

// Routable's derive builds each `String` field's parse error variant from an
// `Infallible`, and rustc reads that constructor as an unreachable call. The
// derive's items sit beside the enum, so only a module-level expect reaches them.
#![expect(
    unreachable_code,
    reason = "Routable's derive wraps String fields' Infallible parse errors"
)]

use dioxus::prelude::*;
use uuid::Uuid;
use zwipe_ui::deck::view::DeckView;
use zwipe_ui::screens::card_lookup::Ask;

use crate::inbound::screens::about::About;
use crate::inbound::screens::account::Account;
use crate::inbound::screens::activity::Activity;
use crate::inbound::screens::auth::forgot_password::ForgotPassword;
use crate::inbound::screens::auth::login::Login;
use crate::inbound::screens::auth::register::Register;
use crate::inbound::screens::card::{CardNamed, CardPrinting};
use crate::inbound::screens::commanders::Commanders;
use crate::inbound::screens::config::Config;
use crate::inbound::screens::deck::cards::add::AddDeckCard;
use crate::inbound::screens::deck::cards::adds::TuneAdds;
use crate::inbound::screens::deck::cards::cuts::TuneCuts;
use crate::inbound::screens::deck::cards::remove::RemoveDeckCard;
use crate::inbound::screens::deck::form::{CreateDeck, EditDeck};
use crate::inbound::screens::deck::list::DeckList;
use crate::inbound::screens::deck::view::ViewDeck;
use crate::inbound::screens::guides::{GuidePage, Guides};
use crate::inbound::screens::home::Home;
use crate::inbound::screens::not_found::NotFound;
use crate::inbound::screens::playstyle::Playstyle;
use crate::inbound::screens::privacy_policy::PrivacyPolicy;
use crate::inbound::screens::search::Search;
use crate::inbound::screens::sets::{SetCards, Sets};
use crate::inbound::screens::shared_deck::SharedDeck;
use crate::inbound::session::auth_gate::AuthGate;
use crate::inbound::session::signed_out_gate::SignedOutGate;
use crate::inbound::shell::{AuthFrame, OpenFrame};

/// The app's routes. Login, Register and Forgot password sit in
/// [`AuthFrame`], the opening sequence over the public nav; everything else sits in one [`OpenFrame`], so a
/// signed-in user keeps the one top nav
/// [`Shell`](crate::inbound::shell::Shell) from screen to screen, About and
/// Privacy policy included. Privacy policy, About, a shared deck, a card
/// page, the card search's results, the Sets page and the set pages, the guides and Not found are open to everyone, and the rest need a session ([`AuthGate`]). `/changelog`
/// redirects to About, `/config` to Settings and `/maybeboard` to Commanders.
#[derive(Debug, Clone, Routable, PartialEq)]
#[rustfmt::skip]
#[expect(missing_docs, reason = "each route field is the URL parameter its path names")]
#[expect(clippy::duplicated_attributes, reason = "each nested layout closes with its own #[end_layout]")]
pub enum Route {
    #[redirect("/changelog", || Route::About {})]
    #[redirect("/config", || Route::Config {})]
    #[redirect("/maybeboard", || Route::Commanders {})]
    #[redirect("/decks/:deck_id/cards", |deck_id: Uuid| Route::ViewDeck { deck_id, view: Some(DeckView::Cards) })]
    // == public: Home instead, for a load with a live session ==
    #[layout(SignedOutGate)]
    #[layout(AuthFrame)]
        /// Username or email and password.
        #[route("/login")]
        Login {},
        /// A new account.
        #[route("/register")]
        Register {},
        /// Asks for a password reset email.
        #[route("/forgot-password")]
        ForgotPassword {},
    #[end_layout]
    #[end_layout]

    // == the rest: the signed-in nav or the public one, the layout running
    // to the end ==
    #[layout(OpenFrame)]
        /// The privacy policy, from Account, or from About signed out.
        #[route("/privacy")]
        PrivacyPolicy {},
        /// The version, the links, the credits and the release history.
        #[route("/about")]
        About {},
        /// A shared deck at its public link, read only. Only the token names the deck.
        #[route("/:owner/deck/:slug/:token?:view")]
        SharedDeck { owner: String, slug: String, token: String, view: Option<DeckView> },
        /// A card by its name's slug, `?open=send-to` opening Send to once it shows and
        /// `?printing=<id>` showing that printing of it.
        #[route("/card/:slug?:open&:printing")]
        CardNamed { slug: String, open: Option<Ask>, printing: Option<Uuid> },
        /// One printing of a card, `?printing=<id>` showing another printing of it.
        #[route("/card/:slug/:id?:open&:printing")]
        CardPrinting { slug: String, id: Uuid, open: Option<Ask>, printing: Option<Uuid> },
        /// Every card the card search matches for `q`, from Enter with several matches;
        /// `swipe` names the card swipe mode shows, as a set's page does.
        #[route("/search?:q&:swipe")]
        Search { q: String, swipe: Option<String> },
        /// Every set, newest first by year, from the menu's Sets entry.
        #[route("/sets")]
        Sets {},
        /// One set's cards in collector number order; with `?swipe=1`, swiped through one at a time.
        #[route("/sets/:code?:swipe")]
        SetCards { code: String, swipe: Option<String> },
        /// The guides, the pages zwipe.net draws, narrowed to `tag` and the search `q`, so a
        /// reload or a shared link keeps the filter.
        #[route("/guides?:tag&:q")]
        Guides { tag: Option<String>, q: Option<String> },
        /// One guide.
        #[route("/guides/:slug")]
        GuidePage { slug: String },

    // == authed ==
    #[layout(AuthGate)]
        /// The hero, the Decks and Colors panels and the featured flavor card.
        #[route("/")]
        Home {},
        /// Username, email, password, log out, delete account.
        #[route("/account")]
        Account {},
        /// Settings: theme, pips and Universes Beyond. The old `/config`
        /// redirects here.
        #[route("/settings")]
        Config {},
        /// How the user picks, from their swipes.
        #[route("/activity")]
        Activity {},
        /// Every deck the user has.
        #[route("/decks")]
        DeckList {},
        /// Commanders: the maybeboard and the suggested commanders. The old
        /// `/maybeboard` redirects here.
        #[route("/commanders")]
        Commanders {},
        /// What the user builds, with suggested commanders.
        #[route("/playstyle")]
        Playstyle {},
        /// A new deck.
        #[route("/decks/new")]
        CreateDeck {},
        /// A deck's profile.
        #[route("/decks/:deck_id/edit")]
        EditDeck { deck_id: Uuid },
        /// A deck: its cards, profile and stats, `?view=profile` naming the profile below the
        /// page's side column breakpoint.
        #[route("/decks/:deck_id?:view")]
        ViewDeck { deck_id: Uuid, view: Option<DeckView> },
        /// Swipe to add cards.
        #[route("/decks/:deck_id/add")]
        AddDeckCard { deck_id: Uuid },
        /// Swipe to remove cards.
        #[route("/decks/:deck_id/remove")]
        RemoveDeckCard { deck_id: Uuid },
        /// Swipe through the cuts Tune suggests.
        #[route("/decks/:deck_id/cuts")]
        TuneCuts { deck_id: Uuid },
        /// Swipe through the adds Tune suggests.
        #[route("/decks/:deck_id/adds")]
        TuneAdds { deck_id: Uuid },
    #[end_layout]

    // == anything else: zite's dead end ==
        /// Any path no route matches.
        #[route("/:..segments")]
        NotFound { segments: Vec<String> },
}

#[cfg(test)]
mod rendered;

#[cfg(test)]
mod tests {
    use std::str::FromStr;

    use super::rendered::{app, go};
    use super::*;
    use crate::inbound::chrome::leave_guard;
    use crate::test_fixtures;

    // Off the browser, screens start their timers on tokio.
    #[tokio::test]
    async fn a_signed_in_user_keeps_one_leave_dialog_through_about_and_privacy() {
        let mut dom = app(Some(test_fixtures::session()));
        let dialog = leave_guard::mounted_dialog().unwrap();

        for route in [Route::About {}, Route::PrivacyPolicy {}, Route::Account {}] {
            let path = route.to_string();
            go(&mut dom, route);
            assert_eq!(
                leave_guard::mounted_dialog(),
                Some(dialog),
                "{path} draws in the Shell /account drew in"
            );
        }
    }

    #[tokio::test]
    async fn a_signed_out_visit_to_about_has_no_leave_dialog() {
        let mut dom = app(None);
        go(&mut dom, Route::About {});
        assert_eq!(
            leave_guard::mounted_dialog(),
            None,
            "the public frame has no nav dialog"
        );
    }

    fn id() -> Uuid {
        Uuid::from_u128(0x0123_4567_89ab_cdef_0123_4567_89ab_cdef)
    }

    #[test]
    fn every_route_prints_and_parses_at_its_path() {
        let d = "01234567-89ab-cdef-0123-456789abcdef";
        let deck_id = id();
        let routes = [
            (
                Route::Guides {
                    tag: Some("Swiping".to_owned()),
                    q: Some("deck".to_owned()),
                },
                "/guides?tag=Swiping&q=deck".to_string(),
            ),
            (Route::Guides { tag: None, q: None }, "/guides".to_string()),
            (Route::Login {}, "/login".to_string()),
            (Route::Register {}, "/register".to_string()),
            (Route::ForgotPassword {}, "/forgot-password".to_string()),
            (Route::PrivacyPolicy {}, "/privacy".to_string()),
            (Route::About {}, "/about".to_string()),
            (Route::Home {}, "/".to_string()),
            (Route::Account {}, "/account".to_string()),
            (Route::Config {}, "/settings".to_string()),
            (Route::Activity {}, "/activity".to_string()),
            (Route::DeckList {}, "/decks".to_string()),
            (Route::Commanders {}, "/commanders".to_string()),
            (Route::Playstyle {}, "/playstyle".to_string()),
            (Route::CreateDeck {}, "/decks/new".to_string()),
            (
                Route::ViewDeck {
                    deck_id,
                    view: None,
                },
                format!("/decks/{d}"),
            ),
            (
                Route::ViewDeck {
                    deck_id,
                    view: Some(DeckView::Cards),
                },
                format!("/decks/{d}?view=cards"),
            ),
            (
                Route::ViewDeck {
                    deck_id,
                    view: Some(DeckView::Profile),
                },
                format!("/decks/{d}?view=profile"),
            ),
            (Route::EditDeck { deck_id }, format!("/decks/{d}/edit")),
            (Route::AddDeckCard { deck_id }, format!("/decks/{d}/add")),
            (
                Route::RemoveDeckCard { deck_id },
                format!("/decks/{d}/remove"),
            ),
            (Route::TuneCuts { deck_id }, format!("/decks/{d}/cuts")),
            (Route::TuneAdds { deck_id }, format!("/decks/{d}/adds")),
            (
                Route::SharedDeck {
                    owner: "scotty".to_owned(),
                    slug: "elves-go-wide".to_owned(),
                    token: d.to_string(),
                    view: None,
                },
                format!("/scotty/deck/elves-go-wide/{d}"),
            ),
            (
                Route::SharedDeck {
                    owner: "scotty".to_owned(),
                    slug: "elves-go-wide".to_owned(),
                    token: d.to_string(),
                    view: Some(DeckView::Cards),
                },
                format!("/scotty/deck/elves-go-wide/{d}?view=cards"),
            ),
        ];
        for (route, path) in routes {
            // A route whose query holds nothing prints a bare `?`, which the trail history drops.
            let printed = route.to_string();
            assert_eq!(printed.strip_suffix('?').unwrap_or(&printed), path);
            assert_eq!(Route::from_str(&path).ok(), Some(route), "{path}");
        }
    }

    #[test]
    fn the_old_cards_path_and_an_unknown_view_open_the_deck() {
        let deck_id = id();
        assert_eq!(
            Route::from_str(&format!("/decks/{deck_id}/cards")).ok(),
            Some(Route::ViewDeck {
                deck_id,
                view: Some(DeckView::Cards)
            })
        );
        assert_eq!(
            Route::from_str(&format!("/decks/{deck_id}?view=stats")).ok(),
            Some(Route::ViewDeck {
                deck_id,
                view: None
            })
        );
    }

    #[test]
    fn the_old_action_paths_are_not_found() {
        for old in [
            "/user",
            "/deck",
            "/deck/create",
            "/deck/suggested-commanders",
            "/decks/01234567-89ab-cdef-0123-456789abcdef/import",
            "/decks/01234567-89ab-cdef-0123-456789abcdef/export",
            "/scotty/deck/elves/01234567-89ab-cdef-0123-456789abcdef/export",
        ] {
            assert!(
                matches!(Route::from_str(old), Ok(Route::NotFound { .. })),
                "{old}"
            );
        }
    }

    /// The Pages Function that answers an unknown path with a 404.
    const NOT_FOUND_FUNCTION: &str = include_str!("../../../../functions/_middleware.js");

    /// This file, for its redirects' paths.
    const ROUTER_SOURCE: &str = include_str!("mod.rs");

    #[test]
    #[expect(
        clippy::wildcard_enum_match_arm,
        reason = "the Dioxus router's SegmentType is a foreign, non-exhaustive enum"
    )]
    fn the_404_function_lists_every_route_and_redirect() {
        use dioxus::router::routable::SegmentType;

        let mut want: Vec<String> = Route::flatten_site_map()
            .filter(|segments| {
                !segments
                    .iter()
                    .any(|s| matches!(s, SegmentType::CatchAll(_)))
            })
            .map(|segments| {
                let path: String = segments
                    .iter()
                    .filter_map(|segment| match segment {
                        SegmentType::Static("") => None,
                        SegmentType::Static(s) => Some(format!("/{s}")),
                        SegmentType::Dynamic(name) => Some(format!("/:{name}")),
                        _ => None,
                    })
                    .collect();
                if path.is_empty() {
                    "/".to_owned()
                } else {
                    path
                }
            })
            .collect();
        want.extend(
            ROUTER_SOURCE
                .lines()
                .filter_map(|line| line.trim().strip_prefix("#[redirect(\""))
                .filter_map(|rest| rest.split_once('"'))
                .map(|(path, _)| path.to_owned()),
        );
        want.sort();
        want.dedup();
        let listed = NOT_FOUND_FUNCTION
            .split_once("const ROUTES = [")
            .and_then(|(_, rest)| rest.split_once("];"))
            .map(|(list, _)| list)
            .expect("ROUTES in the function");
        let mut got: Vec<String> = listed
            .lines()
            .map(|line| {
                line.trim()
                    .trim_end_matches(',')
                    .trim_matches('"')
                    .to_owned()
            })
            .filter(|line| !line.is_empty())
            .collect();
        got.sort();
        assert_eq!(
            got, want,
            "functions/_middleware.js ROUTES differs from the Route enum"
        );
        assert!(
            want.contains(&"/changelog".to_owned()),
            "the redirects are read: {want:?}"
        );
    }
}
