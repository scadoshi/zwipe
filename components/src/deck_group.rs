//! A folding group of cards under a header, for the deck page's stacks: a [`GroupFold`] whose
//! folds live in a set of shut keys. The decks list lays out its groups with `DeckGroups`.

use std::collections::HashSet;

use dioxus::prelude::*;
use zwipe_core::domain::card::scryfall_data::colors::Color;
use zwipe_ui::deck::type_symbol::TypeSymbol;

use crate::GroupFold;

/// One group of the list, shut while `collapsed` holds `group_key`. The heading reads `header`
/// and `count`, after `type_icon` for a card type's group, or only the pips and `count` for a color group. `trailing` follows the heading
/// (the stacks put the group's price and cart there). A press folds the group in `collapsed`, or
/// with `on_fold` calls it with the group's key instead, for a host whose folds live elsewhere
/// and come back through `collapsed`.
#[component]
pub fn DeckGroupSection(
    group_key: String,
    header: String,
    pips: Option<Vec<Color>>,
    #[props(default)] type_icon: Option<TypeSymbol>,
    count: Option<usize>,
    mut collapsed: Signal<HashSet<String>>,
    #[props(default)] trailing: Option<Element>,
    #[props(default)] on_fold: Option<EventHandler<String>>,
    children: Element,
) -> Element {
    let expanded = !collapsed().contains(&group_key);
    let colored = pips.as_ref().is_some_and(|p| !p.is_empty());
    let title = if colored && count.is_some() {
        String::new()
    } else {
        header
    };
    rsx! {
        GroupFold {
            title,
            pips,
            type_icon,
            count,
            open: expanded,
            class: "deck-group row-enter",
            accessory: trailing,
            on_toggle: move |()| {
                if let Some(on_fold) = on_fold {
                    on_fold.call(group_key.clone());
                    return;
                }
                let mut set = collapsed.write();
                if !set.remove(&group_key) {
                    set.insert(group_key.clone());
                }
            },
            {children}
        }
    }
}
