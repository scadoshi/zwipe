//! Magic's icon for a card type, before the type's word where the word is a label, so people know
//! the icon where it stands alone.

use dioxus::prelude::*;
use zwipe_ui::deck::type_symbol::TypeSymbol;

/// `symbol` in the text color of the word after it, hidden from a screen reader, which reads the
/// word. It holds its room before the icon font arrives.
#[component]
pub(crate) fn TypeIcon(symbol: TypeSymbol) -> Element {
    rsx! {
        i { class: "{symbol.class()} type-icon", "aria-hidden": "true" }
    }
}

/// A [`TypeIcon`]'s room while the word after it loads.
#[component]
pub(crate) fn TypeIconGhost() -> Element {
    rsx! {
        span { class: "skeleton-bar type-icon" }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::card_details::KindChips;
    use crate::test_render::render;
    use crate::{DeckBandsGhost, DeckStacksGhost, GroupFold};

    /// The icon's markup for `symbol`.
    fn icon(symbol: TypeSymbol) -> String {
        format!(
            r#"<i class="{} type-icon" aria-hidden="true"></i>"#,
            symbol.class()
        )
    }

    #[test]
    fn a_type_group_s_icon_stands_between_its_caret_and_its_name() {
        let html = render(|| {
            rsx! {
                GroupFold {
                    title: "Sorceries (5)",
                    type_icon: TypeSymbol::of_group("Sorceries", true),
                    open: true,
                    on_toggle: |()| {},
                    "rows"
                }
            }
        });
        let led = format!(
            r#"{}<span class="card-group-label">Sorceries</span>"#,
            icon(TypeSymbol::Sorcery)
        );
        let (before, _) = html.split_once(&led).expect("the icon, then the name");
        assert!(before.contains("deck-fold-toggle"), "{html}");
        assert!(before.contains("card-row-arrow"), "after the caret: {html}");
    }

    #[test]
    fn a_type_chip_leads_with_each_basic_type_s_icon() {
        let html = render(|| {
            rsx! {
                KindChips { type_line: "Legendary Artifact Creature \u{2014} Golem", rarity: "Rare" }
            }
        });
        let led = format!(
            r#"detail-chip-type">{}{}Legendary Artifact Creature — Golem</span>"#,
            icon(TypeSymbol::Artifact),
            icon(TypeSymbol::Creature)
        );
        assert!(html.contains(&led), "{html}");
        let battle = render(|| {
            rsx! {
                KindChips { type_line: "Battle \u{2014} Siege", rarity: "Rare" }
            }
        });
        assert!(!battle.contains("type-icon"), "{battle}");
    }

    #[test]
    fn the_loading_groups_hold_an_icon_s_room_only_while_grouped_by_type() {
        let room = r#"class="skeleton-bar type-icon""#;
        for (by_type, bands, stacks) in [(true, 1, 3), (false, 0, 0)] {
            let html = render(move || rsx! { DeckBandsGhost { by_type } });
            assert_eq!(html.matches(room).count(), bands, "{html}");
            let html = render(move || rsx! { DeckStacksGhost { touch: true, by_type } });
            assert_eq!(html.matches(room).count(), stacks, "{html}");
        }
    }
}
