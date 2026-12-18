use ::components::{ExternalLink, ExternalLinkButton, Feed, FeedSection, icons};
use dioxus::prelude::*;

use crate::components::PageMeta;
use crate::{Footer, Nav, Route};

const URL_SOURCE: &str = "https://github.com/scadoshi/zwipe";
const URL_ORANGUI: &str = "https://github.com/scadoshi/orangui";
const URL_SCRYFALL: &str = "https://scryfall.com/docs/api";
const URL_CARD_ROLE: &str =
    "https://github.com/scadoshi/zwipe/tree/main/zwipe-core/src/domain/card/models/card_role";

/// The workspace's crates, each with its folder in the source and one line on what it is.
const CRATES: [(&str, &str); 8] = [
    ("zwiper", "the phone app"),
    ("zwiper-web", "the web app"),
    ("zite", "this site"),
    ("zerver", "the API"),
    ("zwipe-core", "models and filter logic"),
    ("zwipe-ui", "screen logic"),
    ("components", "the Magic UI"),
    ("zwipe-client", "the typed API client"),
];

#[component]
pub fn About() -> Element {
    rsx! {
        PageMeta {
            title: "About",
            description: "Who makes Zwipe and how it's built: an open-source, full-stack Rust deck builder for phone and web.",
            path: "/about/",
        }
        Nav { title: "Zwipe" }
        main { id: "content", class: "page content-enter", Feed {
            FeedSection {
                h1 { class: "page-title", "Zwipe" }
                p {
                    "Zwipe is a Magic: The Gathering deck builder for phone and web. You swipe through cards to build a deck. It's free with no ads, and nothing that's free today will ever become paid."
                }
                p {
                    "I'm Scotty Fermo. I play Commander and wanted deck building that works well on a phone, so I built it and keep it running."
                }
                div { class: "about-links",
                    ExternalLinkButton { href: URL_SOURCE, "Source" }
                    ExternalLinkButton { href: "https://scottyfermo.com", "Built by Scotty" }
                    Link { to: Route::Changelog {}, class: "link-btn", "Changelog" }
                }
            }

            FeedSection {
                h2 { "How it's built" }
                p { class: "about-lede", "Eight Rust crates in one workspace, front to back, all of it open source." }
                div { class: "about-cards",
                    AboutCard { title: "One codebase, phone and web",
                        li { "Dioxus, compiled to iOS, Android and WebAssembly" }
                        li { "The app, app.zwipe.net and this site share screens, UI and one API client" }
                        li { "Screen logic sits in a pure Rust crate, so any client draws the same screens" }
                    }
                    AboutCard { title: "Hexagonal layout",
                        li { "zwipe-core holds the models and filter logic, with no framework in it" }
                        li { "The same filter runs as SQL on the server and in memory on the device" }
                        li { "Adapters on either side swap without touching the domain" }
                    }
                    AboutCard { title: "The server",
                        li { "Axum on Tokio, PostgreSQL through SQLx" }
                        li { "Queries are checked at compile time, so a bad one fails the build" }
                        li { "Auth built in house: Argon2id, short-lived JWTs, rotating refresh tokens stored hashed" }
                        li { "Rate limits, audit logs, nightly backups to Cloudflare R2" }
                    }
                    AboutCard { title: "Card data and search",
                        li {
                            "120k+ printings synced nightly from "
                            ExternalLink { href: URL_SCRYFALL, "Scryfall" }
                        }
                        li { "Batched upserts that write only the rows that changed" }
                        li { "A materialized view folds them into ~39k unique cards for search" }
                        li {
                            "Card roles are worked out at sync and stored on the row, so a role filter is one indexed column ("
                            ExternalLink { href: URL_CARD_ROLE, "card_role" }
                            ")"
                        }
                    }
                    AboutCard { title: "Checks before anything ships",
                        li { "4,300+ tests, 700+ of them in zwipe-core" }
                        li {
                            code { "unwrap" }
                            ", "
                            code { "panic!" }
                            " and "
                            code { "todo!" }
                            " denied at compile time, pedantic Clippy across the workspace"
                        }
                        li {
                            "Input becomes a validated type ("
                            code { "Username" }
                            ", "
                            code { "DeckName" }
                            ", "
                            code { "Email" }
                            ") before anything trusts it"
                        }
                    }
                    AboutCard { title: "How AI is used",
                        li { "I design the structure, and agents write the code inside it" }
                        li { "Nothing deploys unless the tests and lints pass" }
                        li { "I pick the parts worth learning and go deep on those by hand" }
                    }
                    AboutCard { title: "The UI kit",
                        li {
                            ExternalLink { href: URL_ORANGUI, "orangui" }
                            ", my own Dioxus kit: themes, panels, nav, charts"
                        }
                        li { "Shared with scottyfermo.com and two other apps of mine" }
                    }
                    AboutCard { title: "Open source",
                        for (name, what) in CRATES {
                            li { key: "{name}",
                                a {
                                    class: "crate-name",
                                    href: "{URL_SOURCE}/tree/main/{name}",
                                    target: "_blank",
                                    rel: "noopener noreferrer",
                                    "{name}"
                                    icons::ExternalArrow {}
                                }
                                ", {what}"
                            }
                        }
                        li { "Read it; criticism is welcome" }
                    }
                }
            }
        } }
        Footer {}
    }
}

/// One topic of How it's built: its heading over its facts, one line each.
#[component]
fn AboutCard(title: &'static str, children: Element) -> Element {
    rsx! {
        section { class: "about-card",
            h3 { "{title}" }
            ul { class: "about-bullets", {children} }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::rc::Rc;

    use dioxus::history::{MemoryHistory, provide_history_context};
    use dioxus::prelude::*;

    use crate::Route;

    /// The workspace's members, read from its root `Cargo.toml`, less
    /// `guards`, a crate of source checks that ships nothing.
    fn workspace() -> Vec<&'static str> {
        let manifest = include_str!("../../../Cargo.toml");
        let (_, after) = manifest.split_once("members = [").unwrap();
        let (members, _) = after.split_once(']').unwrap();
        let mut names: Vec<&str> = members
            .split('"')
            .skip(1)
            .step_by(2)
            .filter(|name| *name != "guards")
            .collect();
        names.sort_unstable();
        names
    }

    /// The site's page at `path` as it renders.
    fn page(path: &'static str) -> String {
        #[component]
        fn Site(path: &'static str) -> Element {
            provide_history_context(Rc::new(MemoryHistory::with_initial_path(path)));
            use_context_provider(|| Signal::new(::components::ThemeConfig::default()));
            use_context_provider(|| ::components::Replay(Signal::new(0_u32)));
            rsx! { Router::<Route> {} }
        }
        let mut dom = VirtualDom::new_with_props(Site, SiteProps { path });
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    }

    /// The About page's How it's built section, its summary and cards.
    fn section() -> String {
        let html = page("/about/");
        let (_, after) = html.split_once(">How it").unwrap();
        after.split_once("<footer").unwrap().0.to_owned()
    }

    #[test]
    fn the_crate_list_is_the_workspace_members() {
        let section = section();
        let mut crates: Vec<&str> = section
            .split(r#"class="crate-name""#)
            .skip(1)
            .filter_map(|rest| rest.split_once('>').map(|(_, name)| name))
            .filter_map(|rest| rest.split('<').next())
            .collect();
        crates.sort_unstable();
        assert_eq!(crates, workspace(), "one line per workspace crate");
    }

    #[test]
    fn the_summary_counts_the_crates() {
        let words = [
            "Zero", "One", "Two", "Three", "Four", "Five", "Six", "Seven", "Eight", "Nine", "Ten",
        ];
        let count = words.get(workspace().len()).unwrap();
        assert!(
            section().contains(&format!(
                r#"<p class="about-lede">{count} Rust crates in one workspace"#
            )),
            "the summary says {count}"
        );
    }

    /// The changelog, under About, names itself with one h1, the feed's title.
    #[test]
    fn the_changelog_page_s_title_is_its_h1() {
        let html = page("/about/changelog/");
        assert!(
            html.contains(r#"<h1 class="changelog-title">Changelog</h1>"#),
            "{html}"
        );
        assert_eq!(html.matches("<h1").count(), 1, "one h1: {html}");
    }

    /// The Changelog lives at /about/changelog/, a button beside Source and Built by Scotty in the
    /// About page's intro and nowhere else on it: not the top nav, not the footer. The intro links
    /// no Privacy policy; the footer does.
    #[test]
    fn about_links_changelog_beside_its_outward_buttons_and_nowhere_else() {
        let html = page("/about/");
        let changelog = r#"href="/about/changelog/""#;
        assert_eq!(html.matches(changelog).count(), 1, "one link: {html}");
        let header = html
            .split(r#"<section class="feed-section">"#)
            .nth(1)
            .unwrap();
        let links = header.split(r#"<div class="about-links">"#).nth(1).unwrap();
        let links = links.split("</div>").next().unwrap();
        assert!(
            links.contains(r#"class="link-btn" href="/about/changelog/""#)
                || links.contains(r#"href="/about/changelog/" class="link-btn""#),
            "Changelog is a button in the row: {links}"
        );
        assert!(links.contains("Built by Scotty"), "{links}");
        assert!(!header.contains(r#"href="/privacy/""#), "{header}");
        let (_, footer) = html.split_once("<footer").unwrap();
        for page in ["/privacy/", "/community/", "/contribute/"] {
            assert!(
                footer.contains(&format!(r#"href="{page}""#)),
                "{page} in {footer}"
            );
        }
    }

    #[test]
    fn the_changelog_lives_under_about_and_its_old_address_moves_there() {
        assert_eq!(Route::Changelog {}.to_string(), "/about/changelog/");
        for path in ["/about/changelog/", "/changelog"] {
            let route: Route = path.parse().unwrap();
            assert!(route == Route::Changelog {}, "{path} went to {route}");
        }
    }
}
