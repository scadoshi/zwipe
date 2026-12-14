//! The deck's more options menu beside its name, on the deck page of both sites and both of the
//! app's deck screens: Share deck and Buy deck, then Clone deck, Import cards and Export cards,
//! then Clear skips and Delete deck, last and in the danger ink.

use dioxus::prelude::*;
use zwipe_ui::buy;
use zwipe_ui::screens::deck_view::MoreItem;

use crate::more_menu::MoreMenuItem;

/// What each of the deck menu's items runs, and which can run yet.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DeckMoreActions {
    /// Opens the Share dialog.
    pub share: Callback<()>,
    /// Opens the deck's store dialog.
    pub buy: Callback<()>,
    /// Opens the Clone dialog.
    pub clone: Callback<()>,
    /// Opens Import.
    pub import: Callback<()>,
    /// Opens Export.
    pub export: Callback<()>,
    /// Opens the Clear skips dialog.
    pub clear_skips: Callback<()>,
    /// Opens the Delete dialog.
    pub delete: Callback<()>,
    /// Whether the deck's profile is in, which Share's link and Clone's name come from.
    pub profile_ready: bool,
    /// Whether the deck has store links, which it has once it loads with a card.
    pub buy_ready: bool,
    /// Whether the deck has a card to export.
    pub export_ready: bool,
}

impl DeckMoreActions {
    /// The menu's items, top to bottom, in their three groups.
    #[must_use]
    pub fn items(self) -> Vec<MoreMenuItem> {
        vec![
            MoreMenuItem::new(MoreItem::ShareDeck.label(), self.share)
                .disabled(!self.profile_ready),
            MoreMenuItem::new(buy::DECK_TITLE, self.buy).disabled(!self.buy_ready),
            MoreMenuItem::new(MoreItem::CloneDeck.label(), self.clone)
                .disabled(!self.profile_ready)
                .after_break(),
            MoreMenuItem::new(MoreItem::ImportCards.label(), self.import),
            MoreMenuItem::new(MoreItem::ExportCards.label(), self.export)
                .disabled(!self.export_ready),
            MoreMenuItem::danger(MoreItem::ClearSkips.label(), self.clear_skips).after_break(),
            MoreMenuItem::danger(MoreItem::DeleteDeck.label(), self.delete),
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_menu_reads_share_buy_then_clone_import_export_then_clear_and_delete() {
        let mut dom = VirtualDom::new(VNode::empty);
        dom.rebuild_in_place();
        let items = dom.in_scope(ScopeId::ROOT, || {
            let noop = Callback::new(|()| {});
            DeckMoreActions {
                share: noop,
                buy: noop,
                clone: noop,
                import: noop,
                export: noop,
                clear_skips: noop,
                delete: noop,
                profile_ready: true,
                buy_ready: false,
                export_ready: true,
            }
            .items()
        });
        let read: Vec<(&str, bool, bool, bool)> = items
            .iter()
            .map(|i| (i.label, i.danger, i.break_before, i.disabled))
            .collect();
        assert_eq!(
            read,
            [
                ("Share deck", false, false, false),
                ("Buy deck", false, false, true),
                ("Clone deck", false, true, false),
                ("Import cards", false, false, false),
                ("Export cards", false, false, false),
                ("Clear skips", true, true, false),
                ("Delete deck", true, false, false),
            ]
        );
    }
}
