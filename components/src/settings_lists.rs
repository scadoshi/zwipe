//! Settings' two lists, the same on the web and in the app: Appearance and Cards, each a bold
//! heading over its rows, a row's label and `?` on the left and its control on the right. A
//! setting with a few values shows them all as separate chips, the saved one filled; a chip saves
//! its value. Game colors and Foil effect draw what they change under their chips
//! ([`crate::settings_previews`]). Appearance's Font row is the kit's two faces, each named in its own face, kept on
//! the device rather than the account. Cards' Exceptions row shows every Universes Beyond
//! franchise as a chip, the picked ones filled; a chip picks or unpicks its franchise. While the
//! settings load every row is a ghost in its place.

use dioxus::prelude::*;
use orangui::{Font, FontChoice};
use zwipe_core::domain::card::scryfall_data::universe;
use zwipe_core::domain::user::settings::{FoilEffect, GameColors};
use zwipe_ui::hint::HintTopic;
use zwipe_ui::screens::config;
use zwipe_ui::settings::SettingChange;

use crate::hint::HintButton;
use crate::settings_previews::{FoilPreview, GameColorsPreview};
use crate::{ChipGhost, InfoButton, LoadFailed};

/// One Universes Beyond franchise on the Exceptions row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Exception {
    /// The slug the account's settings keep.
    pub slug: String,
    /// The name on its chip.
    pub name: String,
    /// Whether its cards still show while Universes Beyond is hidden.
    pub picked: bool,
}

/// What the lists show: each setting's value, and every franchise with whether it is an exception.
#[derive(Debug, Clone, PartialEq)]
pub struct Shown {
    /// How mana pips and rarity chips are colored.
    pub game_colors: GameColors,
    /// Whether a lifted foil card draws as foil.
    pub foil: FoilEffect,
    /// Whether Universes Beyond cards are hidden.
    pub hide_universes_beyond: bool,
    /// Every franchise the server offers, in its order. Empty until that list arrives, and the
    /// row's chips are ghosts until then.
    pub exceptions: Vec<Exception>,
}

/// Whether the account's settings have arrived.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Loaded {
    /// Not yet: every chip is a ghost.
    Waiting,
    /// The load failed: the game colors still save, the account's own settings are off.
    Failed,
    /// They have: every control works.
    Yes,
}

/// What a row draws under its choices to show what they change.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Preview {
    /// The mana pips and rarity tags, in the colors the page wears.
    GameColors,
    /// The example cards, shining or plain as this value has them.
    Foil(FoilEffect),
}

/// One setting's row: its label and `?`, its values as choices, and what shows under them.
struct Row {
    label: &'static str,
    topic: HintTopic,
    picked: SettingChange,
    options: Vec<(&'static str, SettingChange)>,
    /// Off until the account's settings arrive.
    waits: bool,
    preview: Option<Preview>,
}

/// The choices for one setting: each value with its label.
fn options<T: Copy>(
    values: &[T],
    label: fn(T) -> &'static str,
    change: fn(T) -> SettingChange,
) -> Vec<(&'static str, SettingChange)> {
    values.iter().map(|&v| (label(v), change(v))).collect()
}

/// Appearance's rows, then Cards', over `shown`.
fn rows(shown: &Shown) -> [Vec<Row>; 2] {
    let hide = |hide: bool| if hide { config::HIDE } else { config::SHOW };
    [
        vec![
            Row {
                label: config::GAME_COLORS,
                topic: HintTopic::GameColors,
                picked: SettingChange::GameColors(shown.game_colors),
                options: options(
                    &[GameColors::Themed, GameColors::Classic],
                    config::game_colors_label,
                    SettingChange::GameColors,
                ),
                waits: false,
                preview: Some(Preview::GameColors),
            },
            Row {
                label: config::FOIL_EFFECT,
                topic: HintTopic::FoilEffect,
                picked: SettingChange::FoilEffect(shown.foil),
                options: options(
                    &FoilEffect::ALL,
                    config::foil_effect_label,
                    SettingChange::FoilEffect,
                ),
                waits: true,
                preview: Some(Preview::Foil(shown.foil)),
            },
        ],
        vec![Row {
            label: config::UNIVERSES_BEYOND,
            topic: HintTopic::UniversesBeyond,
            picked: SettingChange::HideUniversesBeyond(shown.hide_universes_beyond),
            options: options(&[false, true], hide, SettingChange::HideUniversesBeyond),
            waits: true,
            preview: None,
        }],
    ]
}

/// Appearance and Cards over `shown`. A chip calls `on_pick` with its change. `font` is the
/// device's face, which its row's buttons change through `on_font`. `app_icon` is the app's App
/// icon row, which sits at the end of Appearance. An exception chip calls `on_exception` with its
/// slug; while Universes Beyond show the chips are all there, grayed, and take no taps. The host
/// gives `on_retry_exceptions` once the franchises failed to load, and the row says so with Retry
/// in the chips' place. While the
/// settings load every row is shapes only: no words, no `?`, no lit chip.
#[component]
pub fn SettingsLists(
    shown: Shown,
    loaded: Loaded,
    on_pick: EventHandler<SettingChange>,
    font: Font,
    on_font: EventHandler<Font>,
    on_exception: EventHandler<String>,
    on_exceptions_hint: EventHandler<()>,
    #[props(default)] on_retry_exceptions: Option<EventHandler<()>>,
    #[props(default)] app_icon: Option<Element>,
) -> Element {
    let ghost = loaded == Loaded::Waiting;
    let off = loaded != Loaded::Yes;
    let hide = shown.hide_universes_beyond;
    let [appearance, cards] = rows(&shown);
    let heading = |title: &'static str| {
        rsx! {
            h2 { GhostText { ghost, {title} } }
        }
    };
    let list = |rows: Vec<Row>| {
        rsx! {
            for row in rows {
                SettingRow { key: "{row.label}", label: row.label, topic: row.topic, ghost,
                    Choices { picked: row.picked, options: row.options, off: off && row.waits, ghost, on_pick }
                    match row.preview {
                        Some(Preview::GameColors) => rsx! { GameColorsPreview { ghost } },
                        Some(Preview::Foil(effect)) => rsx! { FoilPreview { effect, ghost } },
                        None => rsx! {},
                    }
                }
            }
        }
    };
    rsx! {
        div { class: "settings-feed", "aria-hidden": ghost.then_some("true"),
            section {
                {heading(config::APPEARANCE)}
                {list(appearance)}
                SettingRow { label: config::FONT, topic: HintTopic::Font, ghost,
                    if ghost {
                        div { class: "settings-choices",
                            for face in Font::ALL {
                                ChipGhost { key: "{face.label()}", label: face.label() }
                            }
                        }
                    } else {
                        FontChoice { font, on_pick: on_font }
                    }
                }
                if ghost && app_icon.is_some() {
                    // The row's shape with a picked icon: its theme's name, the moon, the pencil.
                    SettingRow { label: config::APP_ICON, topic: HintTopic::AppIcon, ghost,
                        div { class: "settings-row-value",
                            crate::GhostText { chars: APP_ICON_NAME_CHARS }
                            crate::IconButtonGhost {}
                            crate::IconButtonGhost {}
                        }
                    }
                } else {
                    {app_icon}
                }
            }
            section {
                {heading(config::CARDS)}
                {list(cards)}
                div { class: if hide || ghost { "settings-row" } else { "settings-row settings-row-muted" },
                    span { class: "settings-row-label",
                        GhostText { ghost, {config::EXCEPTIONS} }
                        if ghost {
                            span { class: "info-button ghost-box", "?" }
                        } else {
                            InfoButton { onclick: move |_| on_exceptions_hint.call(()) }
                        }
                    }
                    if let Some(on_retry) = on_retry_exceptions.filter(|_| !ghost) {
                        LoadFailed { message: config::EXCEPTIONS_FAILED, on_retry }
                    } else {
                        div { class: "settings-row-chips",
                            if ghost || shown.exceptions.is_empty() {
                                // The server's order, so each ghost sits where its chip lands.
                                for franchise in universe::selectable_franchise_views() {
                                    ChipGhost { key: "{franchise.slug}", label: franchise.name }
                                }
                            } else {
                                // The kit's chip classes on a plain button: a grayed chip keeps its
                                // pick, which the kit's own disabled chip drops.
                                for Exception { slug , name , picked } in shown.exceptions {
                                    button {
                                        key: "{slug}",
                                        r#type: "button",
                                        class: if picked { "chip selected" } else { "chip" },
                                        disabled: off || !hide,
                                        onclick: move |_| on_exception.call(slug.clone()),
                                        {name}
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

/// The App icon row's theme name ghost, in characters: a short theme name such as Gruvbox.
const APP_ICON_NAME_CHARS: u16 = 7;

/// Text that hides behind a ghost box while `ghost`, the rows loading.
#[component]
fn GhostText(ghost: bool, children: Element) -> Element {
    if ghost {
        rsx! {
            span { class: "ghost-box", {children} }
        }
    } else {
        children
    }
}

/// One row: `label` and its `?` on the left, `children` on the right. Where they don't fit on
/// one line the control drops under the label, at the right. With `ghost` the label and its `?`
/// are shapes only, for the rows while the settings load.
#[component]
pub fn SettingRow(
    label: &'static str,
    topic: HintTopic,
    #[props(default)] ghost: bool,
    children: Element,
) -> Element {
    rsx! {
        div { class: "settings-row",
            span { class: "settings-row-label",
                GhostText { ghost, {label} }
                if ghost {
                    span { class: "info-button ghost-box", "?" }
                } else {
                    HintButton { topic }
                }
            }
            {children}
        }
    }
}

/// Every value of one setting as a chip, `picked` filled. A chip that isn't picked calls
/// `on_pick` with its change; `off` grays them all. With `ghost`, the rows loading, they are
/// ghosts, none lit.
#[component]
fn Choices(
    picked: SettingChange,
    options: Vec<(&'static str, SettingChange)>,
    off: bool,
    ghost: bool,
    on_pick: EventHandler<SettingChange>,
) -> Element {
    rsx! {
        div { class: "settings-choices",
            for (label , change) in options {
                if ghost {
                    ChipGhost { key: "{label}", label }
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
            game_colors: GameColors::Classic,
            foil: FoilEffect::On,
            hide_universes_beyond: true,
            exceptions: vec![
                exception("doctor-who", "Doctor Who", true),
                exception("fallout", "Fallout", false),
            ],
        }
    }

    fn exception(slug: &str, name: &str, picked: bool) -> Exception {
        Exception {
            slug: slug.to_owned(),
            name: name.to_owned(),
            picked,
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
                        font: Font::IosevkaAile,
                        on_font: |_| {},
                        on_exception: |_| {},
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
        for picked in ["Classic", "On", "Hide"] {
            assert!(
                html.contains(&format!(r#"class="chip selected">{picked}<"#)),
                "{picked}: {html}"
            );
        }
        for other in ["Themed", "Off", "Show", "Fallout"] {
            assert!(
                html.contains(&format!(r#"class="chip">{other}<"#)),
                "{other}: {html}"
            );
        }
        assert_eq!(html.matches("<h2>").count(), 2, "{html}");
        assert!(
            html.contains(r#"class="chip selected">Doctor Who<"#),
            "a picked exception is lit: {html}"
        );
        assert!(!html.contains("Theme<"), "no theme row: {html}");
        assert!(
            !html.contains("Swipe style"),
            "swipes are always Dynamic: {html}"
        );
        assert!(
            !html.contains("Swipe confirmations"),
            "swipes always show the chip: {html}"
        );
    }

    #[test]
    fn the_font_row_sits_in_appearance_with_the_picked_face_lit() {
        let html = render(Loaded::Yes);
        let font = html.find(">Font<").expect("a Font row");
        let cards = html.find(">Cards<").expect("the Cards heading");
        assert!(font < cards, "Font is in Appearance: {html}");
        let row = html
            .split(r#"<div class="font-choice""#)
            .nth(1)
            .and_then(|rest| rest.split("</div>").next())
            .expect("the kit's font buttons");
        let mono = row.split("<button").nth(1).unwrap_or_default();
        let aile = row.split("<button").nth(2).unwrap_or_default();
        assert!(
            mono.contains(r#"class="chip""#) && mono.contains("JetBrains Mono<"),
            "{row}"
        );
        assert!(
            aile.contains(r#"class="chip selected""#) && aile.contains("Iosevka Aile<"),
            "{row}"
        );
    }

    #[test]
    fn while_loading_every_row_is_shapes_only_and_after_a_failed_load_only_pips_work() {
        let html = render(Loaded::Waiting);
        let franchises = universe::selectable_franchises().count();
        assert_eq!(
            html.matches("chip ghost-box").count(),
            8 + franchises,
            "the settings' chips and one for every franchise: {html}"
        );
        assert!(
            !html.contains("font-choice"),
            "the Font row is shapes too: {html}"
        );
        assert!(!html.contains("selected"), "nothing lit: {html}");
        assert!(!html.contains("<svg"), "no live icon: {html}");
        assert!(
            !html.contains("<button class=\"info-button\""),
            "no live ?: {html}"
        );
        assert!(
            !html.contains(r#"<button type="button" class="chip""#),
            "no live chip: {html}"
        );
        for label in [">Game colors<", ">Appearance<", ">Exceptions<"] {
            assert!(
                html.contains(&format!(r#"<span class="ghost-box"{label}"#)),
                "{label} hidden: {html}"
            );
        }

        let html = render(Loaded::Failed);
        assert_eq!(html.matches("chip disabled").count(), 4, "{html}");
        assert!(html.contains(r#"class="chip selected">Classic<"#), "{html}");
    }

    #[test]
    fn franchises_that_failed_to_load_say_so_with_retry_where_the_chips_go() {
        let html = crate::test_render::render(|| {
            use_context_provider(|| Signal::new(None::<HintTopic>));
            rsx! {
                SettingsLists {
                    shown: Shown { exceptions: Vec::new(), ..shown() },
                    loaded: Loaded::Yes,
                    on_pick: |_| {},
                    font: Font::JetBrainsMono,
                    on_font: |_| {},
                    on_exception: |_| {},
                    on_exceptions_hint: |()| {},
                    on_retry_exceptions: |()| {},
                }
            }
        });
        let row = html.split(">Exceptions<").nth(1).unwrap_or_default();
        assert!(row.contains("load exceptions</span>"), "{html}");
        assert!(row.contains("load-failed-retry"), "{html}");
        assert!(!row.contains("ghost-box"), "{html}");
    }

    #[test]
    fn a_muted_exceptions_row_keeps_every_chip_grayed_while_universes_beyond_show() {
        let mut dom = VirtualDom::new(|| {
            use_context_provider(|| Signal::new(None::<HintTopic>));
            rsx! {
                SettingsLists {
                    shown: Shown { hide_universes_beyond: false, ..shown() },
                    loaded: Loaded::Yes,
                    on_pick: |_| {},
                    font: Font::JetBrainsMono,
                    on_font: |_| {},
                    on_exception: |_| {},
                    on_exceptions_hint: |()| {},
                }
            }
        });
        dom.rebuild_in_place();
        let html = dioxus_ssr::render(&dom);
        assert!(html.contains("settings-row settings-row-muted"), "{html}");
        assert!(
            html.contains(r#"class="chip selected" disabled=true>Doctor Who<"#),
            "a grayed chip keeps its pick and takes no tap: {html}"
        );
        assert!(
            html.contains(r#"class="chip" disabled=true>Fallout<"#),
            "{html}"
        );
        assert!(
            html.contains(r#"<button class="info-button""#),
            "the ? stays live: {html}"
        );
    }
}
