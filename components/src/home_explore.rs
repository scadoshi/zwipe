//! Home's Explore: text entries into the rest of zwipe, no art: the day's guide and What's new.
//! Each is a filled row like a deck row. The look is the `.home-explore*` rules in `magic.css`.

use dioxus::prelude::*;
use zwipe_ui::screens::home::{self, Destination, Explore};

use crate::changelog::open_changelog_at;
use crate::pressable::follows_here;

/// Explore for `explore`, each entry a link to its destination: `href` gives its address and
/// `on_go` goes there. With no entry it draws nothing.
#[component]
pub fn HomeExplore(
    explore: Explore,
    href: Callback<Destination, String>,
    on_go: EventHandler<Destination>,
) -> Element {
    let Explore { guide, whats_new } = explore;
    if guide.is_none() && whats_new.is_none() {
        return rsx! {};
    }
    let entries = guide
        .map(|g| {
            (
                Destination::Guide(g.slug),
                home::GUIDE,
                g.title.to_owned(),
                g.summary.to_owned(),
                None,
            )
        })
        .into_iter()
        .chain(whats_new.map(|w| {
            let open_at = Some(w.version.clone());
            (
                Destination::Changelog,
                home::WHATS_NEW,
                w.version,
                w.entry,
                open_at,
            )
        }));
    rsx! {
        section { class: "home-explore",
            div { class: "home-section-head",
                h2 { {home::EXPLORE} }
            }
            div { class: "home-explore-list",
                for (destination, label, title, line, open_at) in entries {
                    a {
                        key: "{label}",
                        class: "card-row home-explore-entry",
                        href: href.call(destination.clone()),
                        onclick: move |e: MouseEvent| {
                            if follows_here(&e) {
                                // What's new opens the changelog at the release it shows.
                                if let Some(version) = open_at.as_deref() {
                                    open_changelog_at(version);
                                }
                                on_go.call(destination.clone());
                            }
                        },
                        span { class: "home-explore-label", {label} }
                        span { class: "home-explore-title", {title} }
                        span { class: "home-explore-line", {line} }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use zwipe_ui::screens::home::{GuideEntry, WhatsNew};

    use super::*;

    fn render(explore: Explore) -> String {
        crate::test_render::render(move || {
            rsx! {
                HomeExplore {
                    explore,
                    href: Callback::new(|d: Destination| format!("{d:?}")),
                    on_go: move |_| {},
                }
            }
        })
    }

    #[test]
    fn each_entry_is_a_text_link_with_no_art() {
        let html = render(Explore {
            guide: Some(GuideEntry {
                slug: "swiping",
                title: "Swiping",
                summary: "How a swipe works.",
            }),
            whats_new: Some(WhatsNew {
                version: "1.36.3".to_owned(),
                entry: "Cards fan out".to_owned(),
            }),
        });
        assert_eq!(html.matches("home-explore-entry").count(), 2, "{html}");
        assert!(html.contains("1.36.3"), "{html}");
        assert!(html.contains(r#"href="Changelog""#), "{html}");
        assert!(!html.contains("<img"), "{html}");
    }

    #[test]
    fn nothing_to_explore_draws_nothing() {
        assert_eq!(
            render(Explore {
                guide: None,
                whats_new: None
            }),
            ""
        );
    }
}
