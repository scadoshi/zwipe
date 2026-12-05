//! Application routing configuration.
//!
//! Defines all client-side routes and maps them to their corresponding screen components.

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

use crate::inbound::components::auth::auth_gate::AuthGate;
use crate::inbound::components::navigation::back_handler::BackHandlerLayout;
use crate::inbound::screens::about::About;
use crate::inbound::screens::account::Account;
use crate::inbound::screens::activity::Activity;
use crate::inbound::screens::auth::forgot_password::ForgotPassword;
use crate::inbound::screens::auth::login::Login;
use crate::inbound::screens::auth::register::Register;
use crate::inbound::screens::card::search::Search;
use crate::inbound::screens::card::{CardNamed, CardPrinting};
use crate::inbound::screens::config::Config;
use crate::inbound::screens::deck::card::add::Add as AddDeckCard;
use crate::inbound::screens::deck::card::remove::Remove as RemoveDeckCard;
use crate::inbound::screens::deck::commander_maybeboard::CommanderMaybeboard;
use crate::inbound::screens::deck::create::CreateDeck;
use crate::inbound::screens::deck::edit::EditDeck;
use crate::inbound::screens::deck::export::ExportDeck;
use crate::inbound::screens::deck::import::ImportDeck;
use crate::inbound::screens::deck::list::DeckList;
use crate::inbound::screens::deck::suggested_commanders::SuggestedCommanders;
use crate::inbound::screens::deck::view::ViewDeck;
use crate::inbound::screens::home::Home;
use crate::inbound::screens::legal::privacy_policy::PrivacyPolicy;
use crate::inbound::screens::sets::{SetCards, Sets};

/// Application routes mapping URLs to screen components.
#[derive(Debug, Clone, Routable, PartialEq)]
#[rustfmt::skip]
#[expect(missing_docs, reason = "each route field is the URL parameter its path names")]
pub enum Router {
    #[redirect("/deck/card/view/:deck_id", |deck_id: Uuid| Router::ViewDeck { deck_id, view: Some(DeckView::Cards) })]
    // Wrap every route so the OS back-intent bridge (edge swipe / hardware
    // back) mounts once inside the router context and persists across routes.
    #[layout(BackHandlerLayout)]

    // == public ==
    // The only screens reachable without a session.
    /// Email + password login form.
    #[route("/login")]
    Login {},
    /// New account registration form.
    #[route("/register")]
    Register {},
    /// Request a password reset email.
    #[route("/forgot-password")]
    ForgotPassword {},
    /// About: version, links, credits and the release history, in the menu
    /// signed in or out.
    #[route("/about")]
    About {},
    /// Privacy policy: shared legal copy, reached from About.
    #[route("/privacy")]
    PrivacyPolicy {},
    // The card pages, the card search's results and the Sets page are open
    // signed out too; Send to on a card page asks for a login.
    /// A card by its name's slug: the card when one playable card has the
    /// name, else every card with it.
    #[route("/card/:slug")]
    CardNamed { slug: String },
    /// One printing of a card.
    #[route("/card/:slug/:id")]
    CardPrinting { slug: String, id: Uuid },
    /// Every card the card search matches for `q`, from Enter with several
    /// matches.
    #[route("/search?:q")]
    Search { q: String },

    /// Every set, newest first by year, from the nav's stacked-cards glyph.
    #[route("/sets")]
    Sets {},

    // == authed ==
    // Everything below requires a valid session (AuthGate redirects to
    // /login otherwise), so screens do not self-gate.
    #[layout(AuthGate)]
    /// One set's cards in collector number order, behind a login since card
    /// search needs a session; with `?swipe=1`, swiped through one at a time.
    #[route("/sets/:code?:swipe")]
    SetCards { code: String, swipe: Option<String> },

    /// Landing screen: greeting, navigation to decks, account and config.
    #[route("/")]
    Home {},

    /// Account: username/email/password edits, log out, delete account.
    #[route("/user")]
    Account {},

    /// Appearance and card settings: theme, app icon, Universes Beyond.
    #[route("/config")]
    Config {},

    /// Activity: how the user picks, from their swipes, reached from the
    /// Home counters.
    #[route("/activity")]
    Activity {},

    /// List all user's decks with name, format, and card count.
    #[route("/deck")]
    DeckList {},
    /// Commander maybeboard: per-user "maybe this commander" list saved by
    /// up-swiping during commander Zwipe-select.
    #[route("/deck/commander-maybeboard")]
    CommanderMaybeboard {},
    /// Playstyle: what the user builds across every deck, over the top
    /// 10 commanders ranked against those decks, with a Swipe overlay going
    /// deeper. The route keeps its suggested commanders path.
    #[route("/deck/suggested-commanders")]
    SuggestedCommanders {},
    /// Create a new deck: name, format, commander selection.
    #[route("/deck/create")]
    CreateDeck,
    /// Edit an existing deck's profile: name, format, commander.
    #[route("/deck/update/:deck_id")]
    EditDeck { deck_id: Uuid },
    /// View deck details: profile, stats, price breakdown, mana curve, type/color distribution.
    /// With `?view=cards`, the deck's cards as a layer over it.
    #[route("/deck/get/:deck_id?:view")]
    ViewDeck { deck_id: Uuid, view: Option<DeckView> },

    /// Import cards from a plain-text decklist into the deck.
    #[route("/deck/card/import/:deck_id")]
    ImportDeck { deck_id: Uuid },
    /// Export the deck as a plain-text decklist for sharing.
    #[route("/deck/card/export/:deck_id")]
    ExportDeck { deck_id: Uuid },

    /// Swipe-based card search: swipe right to add cards to the deck.
    #[route("/deck/card/add/:deck_id")]
    AddDeckCard {
        deck_id: Uuid,
    },
    /// Swipe-based card removal: swipe right to remove cards from the deck.
    #[route("/deck/card/remove/:deck_id")]
    RemoveDeckCard {
        deck_id: Uuid,
     },
}

impl Default for Router {
    fn default() -> Self {
        Router::Home {}
    }
}
