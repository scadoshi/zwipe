//! Settings' two lists, the same on the web and in the app: Appearance and Cards, each a bold
//! heading over its rows, a row's label and `?` on the left and its control on the right. A
//! setting with a few values shows them all as separate chips, the saved one filled; a chip saves
//! its value. While the settings load the chips are ghosts in their places.

use dioxus::prelude::*;
use zwipe_core::domain::user::settings::{FoilEffect, PipStyle, SwipeConfirmations, SwipeStyle};
use zwipe_ui::hint::HintTopic;
use zwipe_ui::screens::config;
use zwipe_ui::settings::SettingChange;

use crate::hint::HintButton;
use crate::{ChipGhost, IconButton, InfoButton, icons};

/// What the lists show: each setting's value, and the saved exceptions by name.
#[derive(Debug, Clone, PartialEq)]
pub struct Shown {
    /// The pip style.
    pub pips: PipStyle,
    /// Whether a lifted foil card draws as foil.
    pub foil: FoilEffect,
    /// How a swipe stack's top card moves.
    pub swipe_style: SwipeStyle,
    /// How a swipe is confirmed.
    pub confirmations: SwipeConfirmations,
    /// Whether Universes Beyond cards are hidden.
    pub hide_universes_beyond: bool,
    /// The saved exceptions' names, in the order the row shows them.
    pub exceptions: Vec<&'static str>,
}

/// Whether the account's settings have arrived.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Loaded {
    /// Not yet: every chip is a ghost.
    Waiting,
    /// The load failed: the pips still save, the account's own settings are off.
    Failed,
    /// They have: every control works.
    Yes,
}

/// Appearance and Cards over `shown`. A chip calls `on_pick` with its change. `app_icon` is the
/// app's App icon row, which sits at the end of Appearance.
#[component]
pub fn SettingsLists(
    shown: Shown,
    loaded: Loaded,
    on_pick: EventHandler<SettingChange>,
    on_exceptions: EventHandler<()>,
    on_exceptions_hint: EventHandler<()>,
    #[props(default)] app_icon: Option<Element>,
) -> Element {
    let ghost = loaded == Loaded::Waiting;
    let off = loaded != Loaded::Yes;
    let hide = shown.hide_universes_beyond;
    let choices = |picked: SettingChange, options: Vec<(&'static str, SettingChange)>, off| {
        rsx! { Choices { picked, options, ghost, off, on_pick } }
    };
    rsx! {
        div { class: "settings-feed",
            section {
                h2 { {config::APPEARANCE} }
                SettingRow { label: config::PIPS, topic: HintTopic::Pips,
                    {choices(SettingChange::Pips(shown.pips), [PipStyle::Themed, PipStyle::Classic].map(|p| (config::pips_label(p), SettingChange::Pips(p))).to_vec(), false)}
                }
                SettingRow { label: config::FOIL_EFFECT, topic: HintTopic::FoilEffect,
                    {choices(SettingChange::FoilEffect(shown.foil), FoilEffect::ALL.map(|f| (config::foil_effect_label(f), SettingChange::FoilEffect(f))).to_vec(), off)}
                }
                {app_icon}
            }
            section {
                h2 { {config::CARDS} }
                SettingRow { label: config::SWIPE_STYLE, topic: HintTopic::SwipeStyle,
                    {choices(SettingChange::SwipeStyle(shown.swipe_style), SwipeStyle::ALL.map(|s| (config::swipe_style_label(s), SettingChange::SwipeStyle(s))).to_vec(), off)}
                }
                SettingRow { label: config::SWIPE_CONFIRMATIONS, topic: HintTopic::SwipeConfirmations,
                    {choices(SettingChange::SwipeConfirmations(shown.confirmations), SwipeConfirmations::ALL.map(|c| (config::swipe_confirmations_label(c), SettingChange::SwipeConfirmations(c))).to_vec(), off)}
                }
                SettingRow { label: config::UNIVERSES_BEYOND, topic: HintTopic::UniversesBeyond,
                    {choices(SettingChange::HideUniversesBeyond(hide), vec![(config::SHOW, SettingChange::HideUniversesBeyond(false)), (config::HIDE, SettingChange::HideUniversesBeyond(true))], off)}
                }
                div { class: if hide { "settings-row" } else { "settings-row settings-row-muted" },
                    span { class: "settings-row-label",
                        {config::EXCEPTIONS}
                        InfoButton { onclick: move |_| on_exceptions_hint.call(()) }
                    }
                    IconButton {
                        label: config::CHANGE_EXCEPTIONS,
                        path: icons::PENCIL,
                        disabled: off || !hide,
                        onclick: move |_| on_exceptions.call(()),
                    }
                    if !shown.exceptions.is_empty() {
                        div { class: "settings-row-chips",
                            for name in shown.exceptions {
                                span { key: "{name}", class: "stat-chip stat-chip-muted", {name} }
                            }
                        }
                    }
                }
            }
        }
    }
}

/// One row: `label` and its `?` on the left, `children` on the right. Where they don't fit on
/// one line the control drops under the label, at the right.
#[component]
pub fn SettingRow(label: &'static str, topic: HintTopic, children: Element) -> Element {
    rsx! {
        div { class: "settings-row",
            span { class: "settings-row-label",
                {label}
                HintButton { topic }
            }
            {children}
        }
    }
}

/// Every value of one setting as a chip, `picked` filled. A chip that isn't picked calls
/// `on_pick` with its change; `off` grays them all, and `ghost` draws them as ghosts.
#[component]
fn Choices(
    picked: SettingChange,
    options: Vec<(&'static str, SettingChange)>,
    ghost: bool,
    off: bool,
    on_pick: EventHandler<SettingChange>,
) -> Element {
    rsx! {
        div { class: "settings-choices",
            for (label , change) in options {
                if ghost {
                    ChipGhost { key: "{label}", label, selected: change == picked }
                } else {
                    crate::Chip {
                        key: "{label}",
                        selected: change == picked,
                        disabled: off,
                        onclick: {
                            let picked = picked.clone();
                            move |_| {
                                if change != picked {
                                    on_pick.call(change.clone());
                                }
                            }
                        },
                        {label}
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use super::*;

    thread_local! {
        static PICKED: RefCell<Vec<SettingChange>> = const { RefCell::new(Vec::new()) };
    }

    fn shown() -> Shown {
        Shown {
            pips: PipStyle::Classic,
            foil: FoilEffect::On,
            swipe_style: SwipeStyle::Dynamic,
            confirmations: SwipeConfirmations::Toasts,
            hide_universes_beyond: true,
            exceptions: vec!["Doctor Who"],
        }
    }

    fn render(loaded: Loaded) -> String {
        let mut dom = VirtualDom::new_with_props(
            |loaded: Loaded| {
                use_context_provider(|| Signal::new(None::<HintTopic>));
                rsx! {
                    SettingsLists {
                        shown: shown(),
                        loaded,
                        on_pick: |change| PICKED.with(|p| p.borrow_mut().push(change)),
                        on_exceptions: |()| {},
                        on_exceptions_hint: |()| {},
                    }
                }
            },
            loaded,
        );
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    }

    #[test]
    fn every_value_shows_as_a_chip_with_the_saved_one_filled() {
        let html = render(Loaded::Yes);
        for picked in ["Classic", "On", "Dynamic", "Toasts", "Hide"] {
            assert!(
                html.contains(&format!(r#"class="chip selected">{picked}<"#)),
                "{picked}: {html}"
            );
        }
        for other in ["Themed", "Off", "Chip", "Show"] {
            assert!(
                html.contains(&format!(r#"class="chip">{other}<"#)),
                "{other}: {html}"
            );
        }
        assert_eq!(html.matches("<h2>").count(), 2, "{html}");
        assert!(html.contains("Doctor Who"), "{html}");
        assert!(!html.contains("Theme<"), "no theme row: {html}");
    }

    #[test]
    fn while_loading_every_chip_is_a_ghost_and_after_a_failed_load_only_pips_work() {
        let html = render(Loaded::Waiting);
        assert!(!html.contains(r#"class="chip""#), "{html}");
        assert_eq!(html.matches("ghost-box").count(), 11, "{html}");

        let html = render(Loaded::Failed);
        assert_eq!(html.matches("chip disabled").count(), 9, "{html}");
        assert!(html.contains(r#"class="chip selected">Classic<"#), "{html}");
    }

    #[test]
    fn a_muted_exceptions_row_while_universes_beyond_show() {
        let mut dom = VirtualDom::new(|| {
            use_context_provider(|| Signal::new(None::<HintTopic>));
            rsx! {
                SettingsLists {
                    shown: Shown { hide_universes_beyond: false, ..shown() },
                    loaded: Loaded::Yes,
                    on_pick: |_| {},
                    on_exceptions: |()| {},
                    on_exceptions_hint: |()| {},
                }
            }
        });
        dom.rebuild_in_place();
        let html = dioxus_ssr::render(&dom);
        assert!(html.contains("settings-row settings-row-muted"), "{html}");
    }
}
