//! Universes Beyond exceptions drawer: chip picker for the franchises still
//! served while the Universes Beyond setting is on Hide. The Show/Hide
//! toggle itself lives on the Config screen; this drawer edits only
//! the whitelist. The server applies both at serve time.

use components::icons::CHECK;
use components::{Chip, DockAction, DrawerSheet, use_overlay_back_action};
use dioxus::prelude::*;
use zwipe_client::ZwipeClient;
use zwipe_core::domain::user::hints::OneTimeHint;
use zwipe_ui::screens::config::{self as model, Action};
use zwipe_ui::stores::catalog::Kind;

use crate::inbound::components::catalog_cache::CatalogCache;
use crate::inbound::components::hint_dialog::OneTimeHintDialog;

/// The drawer editing the exceptions whitelist. Config's model holds the
/// draft, seeded from the saved list on each open; the sheet draws `draft` and
/// `unchanged` from it and hands every tap on as an
/// [`Action`]. Save sends the draft; Back, the ×, a drag right and the backdrop discard it.
/// `hint_open` is owned by the Config screen so its row-level "?" opens the
/// same explainer as the sheet's own header "?".
#[component]
pub fn UniversesBeyondExceptionsSheet(
    open: Signal<bool>,
    hint_open: Signal<bool>,
    draft: Vec<String>,
    unchanged: bool,
    on: EventHandler<Action>,
) -> Element {
    let client: Signal<ZwipeClient> = use_context();
    let cache: CatalogCache = use_context();

    // Server-driven franchise catalog; no compiled fallback. A failed fetch
    // renders no chips and is reported by the catalog-failure toast, which is
    // the right outcome: the picker writes a setting, so it needs the
    // server regardless of what it could render.
    use_effect(move || cache.ensure(&[Kind::UbFranchises], client));
    let discard = use_callback(move |()| on.call(Action::DiscardExceptions));
    let layer = use_overlay_back_action(open.into(), discard);

    rsx! {
        DrawerSheet {
            layer: layer(),
            open,
            title: model::EXCEPTIONS,
            on_close: move |()| discard.call(()),
            on_hint: move |()| {
                let mut hint_open = hint_open;
                hint_open.set(true);
            },
            every_width: true,
            // Save as the dock's checkmark, at the drawer's bottom right.
            dock: rsx! {
                DockAction {
                    label: model::SAVE,
                    icon: CHECK,
                    disabled: unchanged,
                    onclick: move |()| on.call(Action::SaveExceptions),
                }
            },

            // Clear-all for the draft; like every edit here it only persists
            // through Save. Always mounted inside a collapsible so the count
            // and the clear button ease in and out instead of popping.
            div {
                class: if draft.is_empty() { "collapsible" } else { "collapsible open" },
                div { class: "collapsible-inner",
                    div { class: "label-row",
                        label { class: "label-xs", { model::selected_line(draft.len()) } }
                        button {
                            class: "clear-btn",
                            onclick: move |_| on.call(Action::ClearExceptions),
                            "\u{00d7}"
                        }
                    }
                }
            }

            div { class: "flex flex-wrap gap-1 flex-center",
                {
                    // Served, not compiled: a new crossover release becomes
                    // selectable on a deploy. Already sorted by the server.
                    let franchises = cache.0.read().ub_franchises.ready().cloned().unwrap_or_default();
                    rsx! {
                        for franchise in franchises {
                            {
                                let is_selected = draft.contains(&franchise.slug);
                                let slug = franchise.slug.clone();
                                rsx! {
                                    Chip {
                                        selected: is_selected,
                                        onclick: move |_| on.call(Action::ToggleException(slug.clone())),
                                        { franchise.name }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }

        OneTimeHintDialog { open: hint_open, hint: OneTimeHint::UniversesBeyondExceptions }
    }
}
