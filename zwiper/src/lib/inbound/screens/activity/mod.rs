//! The Activity screen: how the user picks, read from their swipes. What
//! their swipes came to, their rates by card role and oracle tag, the cards
//! they keep passing on, and a heatmap of the last year. Reached from the
//! Home counters.
//!
//! What the screen knows and does is `zwipe_ui::screens::activity`; this
//! file draws its state and performs its effects.

/// The screen's sections and hard passes group.
pub(crate) mod sections;

use components::{
    ActivityPassesGhost, ActivityRatesGhost, ActivityTotalsGhost, ActivityYearGhost, MyCounts,
    ScreenLoadFailed, use_kept, use_kept_scroll,
};
use dioxus::prelude::*;
use dioxus::router::Navigator;
use uuid::Uuid;
use zwipe_client::ZwipeClient;
use zwipe_core::domain::auth::models::session::Session;
use zwipe_core::domain::card::Card;
use zwipe_core::domain::card::scryfall_data::ScryfallData;
use zwipe_core::domain::user::hints::OneTimeHint;
use zwipe_ui::screens::activity::{
    self as model, Action, Destination, Effect, Section, State, Status,
};
use zwipe_ui::screens::printing_sheet::PrintingsMode;

use self::sections::{ActivitySections, ActivityYear, HardPassesPanel};
use crate::inbound::components::auth::authed::{Authed, use_authed};
use crate::inbound::components::catalog_cache::CatalogCache;
use crate::inbound::components::hint_dialog;
use crate::inbound::components::hint_dialog::OneTimeHintDialog;
use crate::inbound::components::home_hero::{my_figures, use_my_counts};
use crate::inbound::components::screen_header::ScreenHeader;
use crate::inbound::components::telemetry::vocabulary::{Screen, screen};
use crate::inbound::screens::deck::card::components::card_row::{
    OtagDescribe, OtagExamplesOpen, ShowRowArt,
};
use crate::inbound::screens::deck::card::components::image_preview::ImagePreview;
use crate::inbound::screens::deck::card::components::printing_sheet::PrintingSheet;
use crate::inbound::screens::oracle_tag_examples::OracleTagExamples;
use crate::outbound::count_scope_store::CountScope;

/// What the screen scrolls with, so Back to it finds it where it was.
const ACTIVITY_SCROLLERS: [&str; 1] = [".app-activity"];

/// Activity's model with the handles that perform its effects. Copy, so
/// every handler and task holds its own.
#[derive(Clone, Copy)]
struct Driver {
    model: Signal<State>,
    navigator: Navigator,
    authed: Authed,
    session: Signal<Option<Session>>,
    client: Signal<ZwipeClient>,
    hint_open: Signal<bool>,
}

impl Driver {
    /// Applies `action` to the model and performs what it returns.
    fn dispatch(self, action: Action) {
        let mut model = self.model;
        let effects = model.write().update(action);
        for effect in effects {
            self.perform(effect);
        }
    }

    /// Performs one effect, feeding any reply back through [`Self::dispatch`].
    fn perform(self, effect: Effect) {
        match effect {
            Effect::OfferHint(hint) => {
                hint_dialog::open_and_record_hint(
                    hint.key(),
                    self.session,
                    self.client,
                    self.hint_open,
                );
            }
            Effect::FetchActivity(ticket) => {
                let authed = self.authed;
                spawn(async move {
                    let reply = authed
                        .try_run_load("load_activity", /* shown */ false, |c, s| async move {
                            c.activity(&s).await
                        })
                        .await;
                    self.dispatch(match reply {
                        Ok(found) => Action::Loaded {
                            ticket,
                            activity: Box::new(found),
                        },
                        Err(_) => Action::Failed { ticket },
                    });
                });
            }
            Effect::Navigate(Destination::Previous) => self.navigator.go_back(),
        }
    }
}

/// The screen while its first fetch is out, every section open as it
/// arrives: Totals ([`ActivityTotalsGhost`]), Card roles and Oracle tags
/// ([`ActivityRatesGhost`]), Most skipped ([`ActivityPassesGhost`]), then the
/// year ([`ActivityYearGhost`]).
#[component]
fn ActivitySkeleton() -> Element {
    rsx! {
        div { style: "width:100%;display:flex;flex-direction:column;gap:var(--panel-gap);",
            ActivityTotalsGhost {}
            for section in [Section::Roles, Section::Tags] {
                ActivityRatesGhost { key: "{section.title()}", section }
            }
            ActivityPassesGhost {}
            ActivityYearGhost {}
        }
    }
}

/// How the user picks: Totals with no heading, the Card roles and Oracle
/// tags sections, each always open, their hard passes as card rows, then the
/// year. A
/// failed fetch says so, with Retry; an account with nothing swiped yet gets one
/// line.
#[component]
pub fn Activity() -> Element {
    let driver = Driver {
        model: use_signal(State::new),
        navigator: use_navigator(),
        authed: use_authed(Screen::Activity),
        session: use_context(),
        client: use_context(),
        hint_open: use_signal(|| false),
    };
    let listed = use_memo(move || driver.model.read().status() == Status::Loaded);
    use_kept_scroll("activity scroll", &ACTIVITY_SCROLLERS, listed.into());
    let auth_client = driver.client;
    // The user's counts, from Home's copy where it has them.
    let (counts, retry_counts) = use_my_counts(use_signal(|| CountScope::JustMe), Screen::Activity);
    // The screen's one Retry fetches everything that failed.
    let retry = move |()| {
        driver.dispatch(Action::Load);
        if let Some(retry_counts) = retry_counts {
            retry_counts.call(());
        }
    };
    let mut hint_open = driver.hint_open;
    // Offers the hint and fetches the activity once per mount, while the
    // screen first draws, so the hint opens with the screen.
    use_hook(move || driver.dispatch(Action::Load));
    // Art-crop thumbnails on the hard pass rows, as on Staples.
    let show_row_art = use_signal(|| true);
    use_context_provider(|| ShowRowArt(show_row_art));

    // Oracle-tag descriptions and Examples, wired as on Playstyle.
    let cache: CatalogCache = use_context();
    use_effect(move || {
        cache.ensure_oracle_tags(auth_client);
    });
    let describe_tag = use_callback(move |slug: String| cache.describe(&slug));
    let mut otag_examples_open = components::use_kept("otag-examples open", || false);
    let mut otag_examples_slug = components::use_kept("otag-examples slug", String::new);
    let open_examples = use_callback(move |slug: String| {
        otag_examples_slug.set(slug);
        otag_examples_open.set(true);
    });
    use_context_provider(|| OtagDescribe(describe_tag));
    use_context_provider(|| OtagExamplesOpen(open_examples));

    let expanded_card: Signal<Option<Uuid>> = use_kept("expanded card", || None);
    let preview_card: Signal<Option<(ScryfallData, usize)>> = use_signal(|| None);
    let preview_dismissing = use_signal(|| false);
    let mut printing_card: Signal<Option<Card>> = use_signal(|| None);
    let mut printing_open = use_signal(|| false);

    // Snapshot the model once per render.
    let state = driver.model.read();
    let status = state.status();
    let counts_ready = state.counts_ready();
    let message = state.message();
    let passes = state.passes().to_vec();
    let passes_line = state.passes_line();
    drop(state);

    rsx! {
        div { class: "screen",
            ScreenHeader {
                back: move |()| driver.dispatch(Action::Back),
                title: model::TITLE,
                on_hint: move |()| hint_open.set(true),
            }

            OneTimeHintDialog { open: hint_open, hint: OneTimeHint::Activity }

            div { class: "screen-content",
                // Bounded like Playstyle: screen-content centers its children,
                // so an unbounded column would grow to content width.
                div {
                    class: "flex-col app-activity",
                    style: "max-width: 40rem; width: 100%; padding: 0 var(--space-4); gap: var(--panel-gap);",
                    // The user's lifetime counters head the screen, rolling
                    // until the activity lands so they resolve with the rest
                    // of it; where nothing came at all the failure speaks for
                    // them too.
                    if model::shows_counts(status == Status::Failed, counts.is_some()) {
                        MyCounts {
                            live: counts.is_some(),
                            figures: my_figures(counts.as_ref()),
                            ready: counts_ready,
                            on_retry: retry_counts,
                        }
                    }
                    if status == Status::Loading {
                        ActivitySkeleton {}
                    } else if status == Status::Failed {
                        ScreenLoadFailed { message: model::LOAD_FAILED, on_retry: retry }
                    } else if let Some(message) = message {
                        div { class: "message-empty",
                            span { class: "chip-note", {message} }
                        }
                    } else {
                        div { class: "rows-land", style: "width:100%;display:flex;flex-direction:column;gap:var(--panel-gap);",
                            ActivitySections { model: driver.model }
                            HardPassesPanel {
                                passes,
                                line: passes_line,
                                expanded_card,
                                preview_card,
                                on_printing: move |c: Card| {
                                    printing_card.set(Some(c));
                                    printing_open.set(true);
                                },
                            }
                            ActivityYear { model: driver.model }
                        }
                    }
                }
            }


            // A row's printings, only to look: nothing on Activity keeps a pick.
            if let Some(card) = printing_card() {
                PrintingSheet {
                    card,
                    open: printing_open,
                    host_screen: screen::ACTIVITY,
                    mode: PrintingsMode::View,
                }
            }

            if otag_examples_open() {
                OracleTagExamples { open: otag_examples_open, slug: otag_examples_slug() }
            }

            ImagePreview { card: preview_card, dismissing: preview_dismissing }
        }
    }
}
