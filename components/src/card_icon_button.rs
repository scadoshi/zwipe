//! A card's icon buttons: Image, Flip, Meld and the Star toggle wherever a card offers them, its icon never a
//! word, each the height of the text buttons beside it and named for a screen reader and a
//! tooltip.

use dioxus::prelude::*;

use crate::data_action;
use crate::icons::DockIcon;

/// The image icon: a solid square, a sun and a hill cut out of it, after Lucide's `image`
/// (ISC, `components/LICENSE-LUCIDE`).
pub const IMAGE_ICON: &str = "M5 2.2H19Q21.8 2.2 21.8 5V19Q21.8 21.8 19 21.8H5Q3.84 21.8 3.02 20.98Q2.2 20.16 2.2 19V5Q2.2 3.84 3.02 3.02Q3.84 2.2 5 2.2ZM3.97 18.56Q3.95 18.57 3.95 18.6Q3.95 18.65 4 18.65H10L14.81 14.57Q15.9 13.65 16.99 14.57Q17 14.57 17 14.58L20.05 17.29V13Q20.05 12.98 20.03 12.96L16.93 10.56L16.93 10.56Q15.95 9.84 14.97 10.56ZM6.7 8.8C6.7 9.96 7.64 10.9 8.8 10.9C9.96 10.9 10.9 9.96 10.9 8.8C10.9 7.64 9.96 6.7 8.8 6.7C7.64 6.7 6.7 7.64 6.7 8.8Z";

/// The user-plus icon: a solid head and shoulders with a plus beside them, after Lucide's
/// `user-plus` (ISC, `components/LICENSE-LUCIDE`), for Create account.
pub const USER_PLUS: &str = "M9 2C11.76 2 14 4.24 14 7C14 9.76 11.76 12 9 12C6.24 12 4 9.76 4 7C4 4.24 6.24 2 9 2ZM6 14H12C14.76 14 17 16.24 17 19V21Q17 22 16 22H2Q1 22 1 21V19C1 16.24 3.24 14 6 14ZM20.5 7.5V8.6H21.6Q23 8.6 23 10Q23 11.4 21.6 11.4H20.5V12.5Q20.5 13.9 19.1 13.9Q17.7 13.9 17.7 12.5V11.4H16.6Q15.2 11.4 15.2 10Q15.2 8.6 16.6 8.6H17.7V7.5Q17.7 6.1 19.1 6.1Q20.5 6.1 20.5 7.5Z";

/// The meld icon: two lines merging into one that points on, after Lucide's `merge`
/// (ISC, `components/LICENSE-LUCIDE`).
pub const MELD: &str = "M7.01 5.01 10.72 1.3Q10.92 0.82 11.45 0.67Q11.72 0.52 12 0.52Q12.28 0.52 12.55 0.67Q13.08 0.82 13.28 1.3L16.99 5.01Q17.48 5.51 17.48 6Q17.48 6.49 16.99 6.99Q16 7.98 15.01 6.99L13.4 5.38V12.3Q13.4 14.54 11.82 16.12L4.99 22.99Q4.5 23.48 4 23.48Q3.51 23.49 3.01 22.99Q2.02 22.01 3.01 21.01L9.84 14.14Q10.6 13.38 10.6 12.3V5.38L8.99 6.99Q8 7.98 7.01 6.99Q6.02 6 7.01 5.01ZM19.01 22.99 14.01 17.99Q13.02 17 14.01 16.01Q15 15.02 15.99 16.01L20.99 21.01Q21.98 22 20.99 22.99Q20 23.98 19.01 22.99Z";

/// The star icon while the card isn't starred: an outline, closed as a filled shape with a star
/// cut out. Our own drawing, as is Flip's, which is the kit's (orangui `icons::FLIP`).
pub const STAR: &str = "M12.9 2.06 15.56 7.48 21.54 8.31Q22.53 8.45 22.39 9.44Q22.34 9.78 22.1 10.01L17.77 14.25L18.79 20.23Q18.95 21.22 17.97 21.39Q17.63 21.44 17.33 21.28L12 18.43L6.67 21.28Q6.23 21.52 5.89 21.41Q5.55 21.31 5.32 20.87Q5.16 20.57 5.21 20.23L6.23 14.25L1.9 10.01Q1.19 9.32 1.89 8.6Q2.12 8.36 2.46 8.31L8.44 7.48L11.1 2.06Q11.32 1.61 11.66 1.5Q11.99 1.38 12.44 1.6Q12.75 1.75 12.9 2.06ZM12 4.77 10 8.84Q9.76 9.32 9.24 9.39L4.76 10.01L8 13.19Q8.37 13.55 8.29 14.07L7.53 18.56L11.53 16.42Q12 16.17 12.47 16.42L16.47 18.56L15.71 14.07Q15.63 13.55 16 13.19L19.24 10.01L14.76 9.39Q14.24 9.32 14 8.84L12 4.77Z";

/// The solid star of a starred card.
pub const STAR_ON: &str = "M12.9 2.06 15.56 7.48 21.54 8.31Q22.53 8.45 22.39 9.44Q22.34 9.78 22.1 10.01L17.77 14.25L18.79 20.23Q18.95 21.22 17.97 21.39Q17.63 21.44 17.33 21.28L12 18.43L6.67 21.28Q6.23 21.52 5.89 21.41Q5.55 21.31 5.32 20.87Q5.16 20.57 5.21 20.23L6.23 14.25L1.9 10.01Q1.19 9.32 1.89 8.6Q2.12 8.36 2.46 8.31L8.44 7.48L11.1 2.06Q11.32 1.61 11.66 1.5Q11.99 1.38 12.44 1.6Q12.75 1.75 12.9 2.06Z";

/// The flag icon while the card isn't flagged: a pennant on a pole in outline, after Lucide's
/// `flag` (ISC, `components/LICENSE-LUCIDE`).
pub const FLAG: &str = "M3 22V3Q3 2.59 3.29 2.29Q4.59 1 8 1Q9.69 1 12.37 2.07Q14.69 3 16 3Q18.59 3 19.29 2.29Q19.59 2 20 2Q21 2 21 3V15Q21 15.41 20.71 15.71Q19.41 17 16 17Q14.31 17 11.63 15.93Q9.31 15 8 15Q5.85 15 5 15.49V22Q5 23 4 23Q3 23 3 22ZM5 13.36Q6.21 13 8 13Q9.69 13 12.37 14.07Q14.69 15 16 15Q18.15 15 19 14.51V4.64Q17.79 5 16 5Q14.31 5 11.63 3.93Q9.31 3 8 3Q5.85 3 5 3.49V13.36Z";

/// The solid flag of a flagged card.
pub const FLAG_ON: &str = "M3 22V3Q3 2.26 3.55 2.07Q4.9 1 8 1Q9.69 1 12.37 2.07Q14.69 3 16 3Q18.59 3 19.29 2.29Q19.59 2 20 2Q21 2 21 3V15Q21 15.41 20.71 15.71Q19.41 17 16 17Q14.31 17 11.63 15.93Q9.31 15 8 15Q5.85 15 5 15.49V22Q5 23 4 23Q3 23 3 22Z";

/// What the Flag button is called for a screen reader and in its tooltip while the card isn't
/// flagged.
pub const FLAG_LABEL: &str = "Flag";

/// What the Flag button is called while the card is flagged.
pub const UNFLAG_LABEL: &str = "Unflag";

/// What the Image button is called for a screen reader and in its tooltip.
pub const IMAGE_LABEL: &str = "Image";

/// One of a card's icon buttons: a text button's box (`card-action-btn`) holding the icon `path`
/// at the text's size, named `label`, carrying `action` for the page's keys
/// ([`data_action`]). With `pressed` it toggles, drawn selected while on. It keeps its click from
/// the row or panel under it.
#[component]
pub fn CardIconButton(
    label: &'static str,
    path: &'static str,
    action: &'static str,
    #[props(default)] pressed: Option<bool>,
    on_click: EventHandler<()>,
) -> Element {
    let class = if pressed == Some(true) {
        "card-action-btn card-action-icon selected"
    } else {
        "card-action-btn card-action-icon"
    };
    rsx! {
        button {
            r#type: "button",
            class,
            "data-action": action,
            "aria-label": label,
            "aria-pressed": pressed.map(|on| on.to_string()),
            title: label,
            onclick: move |evt| {
                evt.stop_propagation();
                on_click.call(());
            },
            DockIcon { path }
        }
    }
}

/// The button that opens a card's image, the image icon named [`IMAGE_LABEL`].
#[component]
pub fn ImageButton(on_click: EventHandler<()>) -> Element {
    rsx! {
        CardIconButton { label: IMAGE_LABEL, path: IMAGE_ICON, action: data_action::IMAGE, on_click }
    }
}

/// A deck card's MVP toggle: the star, an outline while the card isn't `starred` and filled
/// while it is, named Star or Unstar to match, pressed while starred.
#[component]
pub fn StarButton(starred: bool, on_toggle: EventHandler<()>) -> Element {
    let label: &'static str = if starred { "Unstar" } else { "Star" };
    rsx! {
        CardIconButton {
            label,
            path: if starred { STAR_ON } else { STAR },
            action: data_action::STAR,
            pressed: Some(starred),
            on_click: on_toggle,
        }
    }
}

/// A deck card's Flag toggle: the flag, an outline while the card isn't `flagged` and filled
/// while it is, named [`FLAG_LABEL`] or [`UNFLAG_LABEL`] to match, pressed while flagged.
#[component]
pub fn FlagButton(flagged: bool, on_toggle: EventHandler<()>) -> Element {
    let label: &'static str = if flagged { UNFLAG_LABEL } else { FLAG_LABEL };
    rsx! {
        CardIconButton {
            label,
            path: if flagged { FLAG_ON } else { FLAG },
            action: data_action::FLAG,
            pressed: Some(flagged),
            on_click: on_toggle,
        }
    }
}

/// The flag a flagged card's tile shows, in the text's color.
#[component]
pub fn FlagMark(class: &'static str) -> Element {
    rsx! {
        span { class, "aria-label": "Flagged", role: "img", DockIcon { path: FLAG_ON } }
    }
}

/// The star a starred card's tile shows: the pressed Star button's icon, so it draws at one size
/// whatever fonts the device has.
#[component]
pub fn StarMark(class: &'static str) -> Element {
    rsx! {
        span { class, "aria-label": "Starred", role: "img", DockIcon { path: STAR_ON } }
    }
}
