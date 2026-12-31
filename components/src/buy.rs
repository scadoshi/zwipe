//! Buying: the cart button every buy spot shows, and the one store dialog it opens, with
//! zwipe-ui's [`buy`] links to `TCGplayer` and `Card Kingdom`.

use dioxus::prelude::*;
use zwipe_ui::buy::{self, BuyLink};

use crate::icons::DockIcon;
use crate::{AlertDialog, Button, ButtonVariant, DialogAction};

/// The cart icon: a basket on two wheels.
pub const CART: &str = "M3 2.9H5Q5.88 2.9 6.07 3.76L6.85 7.2H20Q20.8 7.2 20.8 8Q20.8 8.11 20.77 8.21L19.19 14.01Q19.3 14.25 19.3 14.6Q19.3 15.7 18.2 15.7H7.4Q6.52 15.7 6.33 14.84L4.12 5.1H3Q1.9 5.1 1.9 4Q1.9 2.9 3 2.9ZM7.3 19.6C7.3 18.55 8.15 17.7 9.2 17.7C10.25 17.7 11.1 18.55 11.1 19.6C11.1 20.65 10.25 21.5 9.2 21.5C8.15 21.5 7.3 20.65 7.3 19.6ZM15.1 19.6C15.1 18.55 15.95 17.7 17 17.7C18.05 17.7 18.9 18.55 18.9 19.6C18.9 20.65 18.05 21.5 17 21.5C15.95 21.5 15.1 20.65 15.1 19.6Z";

/// The cart button every buy spot shows, icon only, with its name for a screen reader. It keeps
/// its click from the row or header under it.
#[component]
pub fn CartButton(onclick: EventHandler<MouseEvent>) -> Element {
    rsx! {
        Button {
            variant: ButtonVariant::Action,
            class: "btn-icon cart-button",
            onclick: move |evt: MouseEvent| {
                evt.stop_propagation();
                onclick.call(evt);
            },
            DockIcon { path: CART }
            span { class: "sr-only", {buy::CART_LABEL} }
        }
    }
}

/// The store dialog's actions: Close, then a link to each store in `links`.
#[must_use]
pub fn store_actions(links: Vec<BuyLink>) -> Vec<DialogAction> {
    std::iter::once(DialogAction::Dismiss(buy::CLOSE.to_owned()))
        .chain(links.into_iter().map(|link| DialogAction::Link {
            label: link.label.to_owned(),
            href: link.url,
        }))
        .collect()
}

/// The one store dialog, open while `open`: `title`, Close, and each store's link in
/// `links`, which send the cards there.
#[component]
pub fn StoreDialog(open: Signal<bool>, title: String, links: Vec<BuyLink>) -> Element {
    rsx! {
        AlertDialog { open, title, actions: store_actions(links) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_dialog_closes_first_then_offers_each_store() {
        let links = buy::cards_links([(1, "Sol Ring", None)]);
        let actions = store_actions(links.clone());
        let mut expected = vec![DialogAction::Dismiss(buy::CLOSE.to_owned())];
        expected.extend(links.into_iter().map(|link| DialogAction::Link {
            label: link.label.to_owned(),
            href: link.url,
        }));
        assert_eq!(actions, expected);
    }

    #[test]
    fn a_store_link_leaves_its_arrow_to_the_dialog() {
        let labels: Vec<String> = store_actions(buy::cards_links([(1, "Sol Ring", None)]))
            .into_iter()
            .filter_map(|action| {
                if let DialogAction::Link { label, .. } = action {
                    Some(label)
                } else {
                    None
                }
            })
            .collect();
        assert_eq!(
            labels,
            [buy::TCGPLAYER, buy::CARD_KINGDOM],
            "one link per store"
        );
        assert!(
            labels.iter().all(|label| !label.contains('\u{2197}')),
            "{labels:?}"
        );
    }
}
