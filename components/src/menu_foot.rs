//! Both apps' menu footer, for the kit `NavBar`'s `trailing` slot: the `!` for Help and
//! feedback, the icons for Home, Account, Settings and About, the host's theme pair, and a
//! small Log out. Signed out it keeps the `!`, About and the theme pair.
//!
//! In the bar it is one row after the links; in the folded nav's drawer it is the drawer's
//! foot, the icons as 36px squares and Log out as plain text to their right.

use dioxus::prelude::*;
use zwipe_core::domain::site::DISCORD_URL;
use zwipe_ui::screens::account::LOG_OUT;
use zwipe_ui::support;

use crate::icons::DockIcon;
use crate::{AlertDialog, DialogAction, MenuSection};

/// The menu's footer row. Each icon calls `on_section` with its section, lit with
/// `aria-current` on the section on view; the host navigates there, or closes the menu
/// on the screen already open. Log out calls `on_log_out`, and the host confirms.
#[component]
pub fn MenuFoot(
    /// The section on view, whose icon lights.
    current: Option<MenuSection>,
    /// Signed in, the Home, Account, Settings and About icons and Log out; signed out,
    /// About alone.
    signed_in: bool,
    /// Opens a section's screen.
    on_section: Callback<MenuSection>,
    /// Opens Help and feedback, the host's [`SupportDialog`], which the host mounts outside
    /// the menu so it outlives the menu closing behind it.
    on_help: Callback<()>,
    /// The theme pair, the host's, since each app saves a theme its own way.
    theme: Element,
    /// Asks to log out.
    on_log_out: Callback<()>,
) -> Element {
    let sections: &[MenuSection] = if signed_in {
        &MenuSection::FOOTER
    } else {
        &[MenuSection::About]
    };
    let icons = sections
        .iter()
        .filter_map(|&section| section.icon().map(|path| (section, path)));
    rsx! {
        div { class: "nav-trailing-row",
            div { class: "nav-trailing-group",
                button {
                    class: "btn-action nav-icon app-nav-support",
                    "aria-label": support::BUTTON_LABEL,
                    onclick: move |_| on_help.call(()),
                    {support::GLYPH}
                }
                for (section, path) in icons {
                    button {
                        key: "{section.label()}",
                        class: if current == Some(section) { "btn-action nav-icon nav-link active" } else { "btn-action nav-icon nav-link" },
                        "aria-label": section.label(),
                        "aria-current": (current == Some(section)).then_some("page"),
                        onclick: move |_| on_section.call(section),
                        DockIcon { path }
                    }
                }
                {theme}
            }
            if signed_in {
                button {
                    class: "app-nav-logout",
                    onclick: move |_| on_log_out.call(()),
                    {LOG_OUT}
                }
            }
        }
    }
}

/// The Help and feedback dialog the menu's `!` opens: Close, the problem report as the one
/// affirmative, then the Discord. `report` sends the problem report email the host's way and
/// should be a non-danger [`DialogAction::Confirm`], so it takes the accent on both apps.
#[component]
pub fn SupportDialog(open: Signal<bool>, report: DialogAction) -> Element {
    rsx! {
        AlertDialog {
            open,
            title: support::TITLE,
            actions: vec![
                DialogAction::Dismiss(support::CLOSE.into()),
                report,
                DialogAction::Link {
                    label: support::DISCORD.into(),
                    href: DISCORD_URL.into(),
                },
            ],
            {support::body()}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn render(current: Option<MenuSection>, signed_in: bool) -> String {
        #[derive(Props, Clone, Copy, PartialEq)]
        struct Shape {
            current: Option<MenuSection>,
            signed_in: bool,
        }
        fn app(shape: Shape) -> Element {
            rsx! {
                MenuFoot {
                    current: shape.current,
                    signed_in: shape.signed_in,
                    on_section: |_| {},
                    on_help: |()| {},
                    theme: rsx! { button { class: "theme-pair" } },
                    on_log_out: |()| {},
                }
            }
        }
        let mut dom = VirtualDom::new_with_props(app, Shape { current, signed_in });
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    }

    #[test]
    fn log_out_is_plain_text_and_the_help_button_an_icon_square() {
        let html = render(None, true);
        assert!(
            html.contains(r#"<button class="app-nav-logout""#),
            "no button class fills Log out: {html}"
        );
        assert!(
            html.contains(r#"class="btn-action nav-icon app-nav-support""#),
            "{html}"
        );
    }

    #[test]
    fn signed_in_the_foot_holds_the_four_icons_the_theme_and_log_out_in_order() {
        let html = render(None, true);
        let at = |needle: &str| {
            html.find(needle)
                .unwrap_or_else(|| panic!("{needle} in {html}"))
        };
        let order = [
            at(support::BUTTON_LABEL),
            at("aria-label=\"Home\""),
            at("aria-label=\"Account\""),
            at("aria-label=\"Settings\""),
            at("aria-label=\"About\""),
            at("theme-pair"),
            at(LOG_OUT),
        ];
        assert!(order.is_sorted(), "{order:?} in {html}");
    }

    #[test]
    fn signed_out_the_foot_keeps_about_and_the_theme_with_no_log_out() {
        let html = render(None, false);
        assert!(
            html.contains("aria-label=\"About\"") && html.contains("theme-pair"),
            "{html}"
        );
        for gone in ["aria-label=\"Home\"", "aria-label=\"Account\"", LOG_OUT] {
            assert!(!html.contains(gone), "{gone} in {html}");
        }
    }

    #[test]
    fn the_section_on_view_alone_is_marked_the_current_page() {
        let html = render(Some(MenuSection::Config), true);
        assert_eq!(html.matches("aria-current=\"page\"").count(), 1, "{html}");
        let settings = html
            .split("<button")
            .find(|b| b.contains("aria-label=\"Settings\""))
            .unwrap_or_default();
        assert!(settings.contains("aria-current=\"page\""), "{html}");
    }
}
