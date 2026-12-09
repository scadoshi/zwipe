use ::components::NavCtaIcon;
use ::components::icons::ExternalArrow;
use dioxus::prelude::*;

use crate::components::PageMeta;
use crate::{Footer, Nav, Route};

/// The GitHub mark, a filled 24-unit icon path.
const GITHUB: &str = "M12 .297c-6.63 0-12 5.373-12 12 0 5.303 3.438 9.8 8.205 11.385.6.113.82-.258.82-.577 0-.285-.01-1.04-.015-2.04-3.338.724-4.042-1.61-4.042-1.61C4.422 18.07 3.633 17.7 3.633 17.7c-1.087-.744.084-.729.084-.729 1.205.084 1.838 1.236 1.838 1.236 1.07 1.835 2.809 1.305 3.495.998.108-.776.417-1.305.76-1.605-2.665-.3-5.466-1.332-5.466-5.93 0-1.31.465-2.38 1.235-3.22-.135-.303-.54-1.523.105-3.176 0 0 1.005-.322 3.3 1.23.96-.267 1.98-.399 3-.405 1.02.006 2.04.138 3 .405 2.28-1.552 3.285-1.23 3.285-1.23.645 1.653.24 2.873.12 3.176.765.84 1.23 1.91 1.23 3.22 0 4.61-2.805 5.625-5.475 5.92.42.36.81 1.096.81 2.22 0 1.606-.015 2.896-.015 3.286 0 .315.21.69.825.57C20.565 22.092 24 17.592 24 12.297c0-6.627-5.373-12-12-12";

// Where each crate and tool is read, for the chips and the bullets that name them.
const URL_ZWIPER: &str = "https://github.com/scadoshi/zwipe/tree/main/zwiper";
const URL_ZWIPER_WEB: &str = "https://github.com/scadoshi/zwipe/tree/main/zwiper-web";
const URL_ZITE: &str = "https://github.com/scadoshi/zwipe/tree/main/zite";
const URL_ZERVER: &str = "https://github.com/scadoshi/zwipe/tree/main/zerver";
const URL_ZWIPE_CORE: &str = "https://github.com/scadoshi/zwipe/tree/main/zwipe-core";
const URL_COMPONENTS: &str = "https://github.com/scadoshi/zwipe/tree/main/components";
const URL_ZWIPE_UI: &str = "https://github.com/scadoshi/zwipe/tree/main/zwipe-ui";
const URL_ZWIPE_CLIENT: &str = "https://github.com/scadoshi/zwipe/tree/main/zwipe-client";
const URL_ORANGUI: &str = "https://github.com/scadoshi/orangui";
const URL_DIOXUS: &str = "https://dioxuslabs.com";
const URL_WASM: &str = "https://webassembly.org";
const URL_AXUM: &str = "https://github.com/tokio-rs/axum";
const URL_TOKIO: &str = "https://tokio.rs";
const URL_SQLX: &str = "https://github.com/launchbadge/sqlx";
const URL_POSTGRES: &str = "https://www.postgresql.org";
const URL_SCRYFALL: &str = "https://scryfall.com/docs/api";
const URL_CARD_ROLE: &str =
    "https://github.com/scadoshi/zwipe/tree/main/zwipe-core/src/domain/card/models/card_role";

const URL_REPO: &str = "https://github.com/scadoshi/zwipe";

/// One crate of the workspace: what it is, what it is built with and what it
/// does.
struct Crate {
    kind: &'static str,
    name: &'static str,
    source: &'static str,
    /// Tech chips: a label and, for a tool, where to read about it.
    tags: &'static [(&'static str, Option<&'static str>)],
    line: &'static str,
    bullets: &'static [Bullet],
}

/// One line under a crate's description.
enum Bullet {
    Text(&'static str),
    /// A line with links in it.
    Rich(fn() -> Element),
    /// "Talks to zerver over HTTPS".
    Talks,
    /// "Imports" and then the crates by name, each a link.
    Imports(&'static [&'static str]),
}

/// The crates a bullet names, with where each is read.
const LINKED: [(&str, &str); 5] = [
    ("zerver", URL_ZERVER),
    ("zwipe-core", URL_ZWIPE_CORE),
    ("zwipe-client", URL_ZWIPE_CLIENT),
    ("zwipe-ui", URL_ZWIPE_UI),
    ("components", URL_COMPONENTS),
];

const CRATES: [Crate; 8] = [
    Crate {
        kind: "Mobile app",
        name: "zwiper",
        source: URL_ZWIPER,
        tags: &[
            ("iOS", None),
            ("Android", None),
            ("Dioxus", Some(URL_DIOXUS)),
            ("WASM", Some(URL_WASM)),
        ],
        line: "Swipe to build, search cards, keep decks in sync",
        bullets: &[
            Bullet::Talks,
            Bullet::Imports(&["zwipe-core", "zwipe-client", "zwipe-ui", "components"]),
        ],
    },
    Crate {
        kind: "Web app",
        name: "zwiper-web",
        source: URL_ZWIPER_WEB,
        tags: &[
            ("web", None),
            ("Dioxus", Some(URL_DIOXUS)),
            ("WASM", Some(URL_WASM)),
        ],
        line: "The app on the web at app.zwipe.net: the same decks and swipes in a browser, and every shared deck's page",
        bullets: &[
            Bullet::Talks,
            Bullet::Imports(&["zwipe-core", "zwipe-client", "zwipe-ui", "components"]),
        ],
    },
    Crate {
        kind: "Website",
        name: "zite",
        source: URL_ZITE,
        tags: &[
            ("web", None),
            ("Dioxus", Some(URL_DIOXUS)),
            ("WASM", Some(URL_WASM)),
        ],
        line: "Landing and guides, the changelog, password reset, email verification and email change confirmation",
        bullets: &[
            Bullet::Talks,
            Bullet::Imports(&["zwipe-core", "zwipe-client", "components"]),
        ],
    },
    Crate {
        kind: "Backend",
        name: "zerver",
        source: URL_ZERVER,
        tags: &[
            ("REST API", None),
            ("Axum", Some(URL_AXUM)),
            ("Tokio", Some(URL_TOKIO)),
            ("SQLx", Some(URL_SQLX)),
        ],
        line: "The REST API behind everything: auth, sessions, decks, cards, and users",
        bullets: &[
            Bullet::Rich(
                || rsx! { "Reads and writes a " a { href: URL_POSTGRES, "PostgreSQL" } " database" },
            ),
            Bullet::Rich(
                || rsx! { "A nightly job pulls the card catalog from " a { href: URL_SCRYFALL, "Scryfall" } },
            ),
            Bullet::Imports(&["zwipe-core"]),
        ],
    },
    Crate {
        kind: "Shared screen logic",
        name: "zwipe-ui",
        source: URL_ZWIPE_UI,
        tags: &[("Pure Rust", None), ("Any client", None)],
        line: "What every screen shows and does, decided once: color bars, the filter draft, the swipe stack, hint copy, timings",
        bullets: &[
            Bullet::Text(
                "No UI crate, so a web, desktop or terminal client draws the same screens as the app",
            ),
            Bullet::Imports(&["zwipe-core"]),
        ],
    },
    Crate {
        kind: "Shared UI",
        name: "components",
        source: URL_COMPONENTS,
        tags: &[("Dioxus", Some(URL_DIOXUS)), ("orangui", Some(URL_ORANGUI))],
        line: "The Magic UI shared across the clients: card row, deck charts, changelog",
        bullets: &[
            Bullet::Text(
                "Built on orangui, the UI kit I wrote for all my apps: themes, panels, nav, charts",
            ),
            Bullet::Text("Reused beyond Zwipe on scottyfermo.com"),
            Bullet::Imports(&["zwipe-core", "zwipe-ui"]),
        ],
    },
    Crate {
        kind: "Shared API client",
        name: "zwipe-client",
        source: URL_ZWIPE_CLIENT,
        tags: &[("HTTP", None), ("Typed", None)],
        line: "Every API call the app, the web app and the site make, described once and sent by one function",
        bullets: &[
            Bullet::Text(
                "Each endpoint declares its method, path and response type, so a client can't call it the wrong way",
            ),
            Bullet::Text(
                "No UI framework and no platform code, so it compiles for phones and the browser alike",
            ),
        ],
    },
    Crate {
        kind: "Shared domain",
        name: "zwipe-core",
        source: URL_ZWIPE_CORE,
        tags: &[("Pure Rust", None)],
        line: "Models, filter logic, and traits, with no server- or client-only dependencies",
        bullets: &[
            Bullet::Text("Imported by every other crate"),
            Bullet::Text(
                "The same domain code runs SQL filtering on the server and in-memory filtering on the device",
            ),
        ],
    },
];

/// A chip in the architecture rows: the crate, a note on where it runs and
/// where it is read.
struct Part {
    name: &'static str,
    note: &'static str,
    url: &'static str,
}

const fn part(name: &'static str, note: &'static str, url: &'static str) -> Part {
    Part { name, note, url }
}

/// The architecture in three rows: who draws screens, what they share, what
/// answers them.
const ROWS: [(&str, &[Part]); 3] = [
    (
        "Clients",
        &[
            part("zwiper", "iOS and Android", URL_ZWIPER),
            part("zwiper-web", "app.zwipe.net", URL_ZWIPER_WEB),
            part("zite", "zwipe.net", URL_ZITE),
        ],
    ),
    (
        "Shared",
        &[
            part("components", "", URL_COMPONENTS),
            part("zwipe-ui", "", URL_ZWIPE_UI),
            part("zwipe-client", "", URL_ZWIPE_CLIENT),
            part("zwipe-core", "", URL_ZWIPE_CORE),
            part("orangui", "", URL_ORANGUI),
        ],
    ),
    ("Server", &[part("zerver", "Axum REST API", URL_ZERVER)]),
];

/// A bullet as the line it reads.
fn bullet(bullet: &Bullet) -> Element {
    match bullet {
        Bullet::Text(text) => rsx! { li { "{text}" } },
        Bullet::Rich(line) => rsx! { li { {line()} } },
        Bullet::Talks => rsx! {
            li { "Talks to " a { href: URL_ZERVER, "zerver" } " over HTTPS" }
        },
        Bullet::Imports(names) => rsx! {
            li {
                "Imports "
                for (at, name) in names.iter().enumerate() {
                    if at > 0 {
                        if at + 1 == names.len() { " and " } else { ", " }
                    }
                    if let Some((_, url)) = LINKED.iter().find(|(linked, _)| linked == name) {
                        a { key: "{name}", href: *url, "{name}" }
                    }
                }
            }
        },
    }
}

/// A crate as a section of the feed.
fn crate_section(item: &Crate) -> Element {
    rsx! {
        section { key: "{item.name}", class: "about-section",
            p { class: "about-kind", "{item.kind}" }
            h3 { class: "crate-name", "{item.name}" }
            div { class: "about-tags",
                for (at, (label, url)) in item.tags.iter().enumerate() {
                    if let Some(url) = url {
                        a { key: "{label}", class: "tag tag-p{at % 4 + 1}", href: *url, "{label}" }
                    } else {
                        span { key: "{label}", class: "tag tag-p{at % 4 + 1}", "{label}" }
                    }
                }
            }
            p { "{item.line}" }
            ul { class: "about-bullets",
                for line in item.bullets {
                    {bullet(line)}
                }
            }
            div { class: "about-links",
                NavCtaIcon { href: item.source, label: "GitHub", path: GITHUB }
            }
        }
    }
}

#[component]
pub fn About() -> Element {
    rsx! {
        PageMeta {
            title: "About",
            description: "How Zwipe is built: an open-source, full-stack Rust app, and the architecture behind it.",
            path: "/about/",
        }
        Nav {}
        main { id: "content", class: "page about-page content-enter",
            section { class: "about-header",
                h1 { "About" }
                p {
                    "Zwipe is built and maintained by Scotty Fermo, a Commander player who
                    wanted deck building to work well on a phone. The rest of this page
                    covers how it's built."
                }
                div { class: "about-links",
                    a { class: "link-btn", href: "https://scottyfermo.com", "Built by Scotty" ExternalArrow {} }
                    NavCtaIcon { href: URL_REPO, label: "GitHub", path: GITHUB }
                }
                p { class: "about-more",
                    Link { to: Route::Privacy {}, "Privacy policy" }
                    Link { to: Route::Changelog {}, "Changelog" }
                }
            }

            section { class: "about-section",
                h2 { "System architecture" }
                p { class: "about-lede", "Eight Rust crates in one workspace, on top of orangui, the UI kit I built and share between this app, this site and two other apps of mine. What each one does, and where it pulls from." }
                for (row, chips) in ROWS {
                    p { key: "{row}", class: "about-kind", "{row}" }
                    div { class: "about-chips",
                        for part in chips {
                            a { key: "{part.name}", class: "tag", href: part.url,
                                "{part.name}"
                                if !part.note.is_empty() { " \u{b7} {part.note}" }
                            }
                        }
                    }
                }
            }

            for item in &CRATES {
                {crate_section(item)}
            }

            section { class: "about-section",
                h2 { "Under the hood" }
                p { class: "about-lede", "The engineering discipline behind it." }
            }

            section { class: "about-section", h3 { "Hexagonal architecture" }
                p {
                    "Ports and adapters, in practice."
                }
                ul { class: "about-bullets",
                    li {
                        a { href: URL_ZWIPE_CORE, "zwipe-core" }
                        ": zero framework dependencies"
                    }
                    li { "Inbound and outbound adapters swap freely" }
                    li { "Same domain code: server SQL and on-device filtering" }
                    li { "One codebase, compiled to iOS, Android, and web" }
                }
            }

            section { class: "about-section", h3 { "Testing and lint discipline" }
                p {
                    "4,300+ tests, 700+ in "
                    a { href: URL_ZWIPE_CORE, "zwipe-core" }
                    "."
                }
                ul { class: "about-bullets",
                    li {
                        code { ".unwrap" }
                        ", "
                        code { "panic!" }
                        ", "
                        code { "todo!" }
                        ", "
                        code { "dbg!" }
                        ", and friends denied at compile time"
                    }
                    li { "29 Clippy rules on top of pedantic, workspace-wide" }
                    li {
                        "Compile-time SQL: "
                        a { href: URL_SQLX, "sqlx" }
                        " "
                        code { "query!" }
                        " fails the build, not runtime"
                    }
                    li { "Nightly Cloudflare R2 backups" }
                }
            }

            section { class: "about-section", h3 { "How AI is used" }
                p {
                    "I design Zwipe's structure, and agents write the code inside it. There's more of it than I could review line by line, so strict checks decide what ships, the same way every time."
                }
                ul { class: "about-bullets",
                    li { "Nothing deploys unless over a thousand tests and strict lints pass" }
                    li { "Queries, types and dependencies are checked before anything runs" }
                    li { "I pick the parts worth learning and go deep on those by hand" }
                    li { "All of it is open source. Read it; criticism is welcome" }
                }
            }

            section { class: "about-section", h3 { "Authentication" }
                p {
                    "Built in-house rather than from an auth service."
                }
                ul { class: "about-bullets",
                    li { "Argon2id, with length, character-class and repetition rules" }
                    li { "Rotating refresh tokens, replay-safe" }
                    li { "Short-lived JWTs; refresh tokens stored hashed" }
                    li {
                        code { "Password" }
                        " newtype "
                        em { "consumed" }
                        " on hash, so plaintext can't leak"
                    }
                    li { "Rate limiting, audit logs, transactional email" }
                }
            }

            section { class: "about-section", h3 { "Type safety" }
                p {
                    "User input becomes a validated type before anything trusts it."
                }
                ul { class: "about-bullets",
                    li {
                        code { "Username" }
                        ", "
                        code { "DeckName" }
                        ", "
                        code { "Email" }
                        ", "
                        code { "Password" }
                        ": real types, not "
                        code { "String" }
                    }
                    li { "Builders enforce required fields at construction" }
                    li { "Formats as enums and traits, not bool flags" }
                    li { "Validate once at the boundary, trust it downstream" }
                }
            }

            section { class: "about-section", h3 { "Card data pipeline" }
                p {
                    "120k+ printings synced nightly from "
                    a { href: URL_SCRYFALL, "Scryfall" }
                    "."
                }
                ul { class: "about-bullets",
                    li { "Five-strategy upsert: batch, then per-row on conflict" }
                    li { "~327 cards per batch under Postgres's 65k-param cap" }
                    li {
                        code { "PartialEq" }
                        " delta detection: only changed rows written"
                    }
                    li { "Materialized view for dedup search (~39k unique)" }
                    li {
                        "Roles derived at sync, stored on the row: filter one indexed column (see "
                        a { href: URL_CARD_ROLE, "card_role" }
                        ")"
                    }
                }
            }
        }
        Footer {}
    }
}

#[cfg(test)]
mod tests {
    use std::rc::Rc;

    use dioxus::history::{MemoryHistory, provide_history_context};
    use dioxus::prelude::*;

    use crate::Route;

    /// The workspace's members, read from its root `Cargo.toml`.
    fn workspace() -> Vec<&'static str> {
        let manifest = include_str!("../../../Cargo.toml");
        let (_, after) = manifest.split_once("members = [").unwrap();
        let (members, _) = after.split_once(']').unwrap();
        let mut names: Vec<&str> = members.split('"').skip(1).step_by(2).collect();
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

    /// The About page's System architecture section: its summary, the diagram, then the crate
    /// cards up to the next section.
    fn section() -> String {
        let html = page("/about/");
        let (_, after) = html.split_once(">System architecture<").unwrap();
        after.split_once(">Under the hood<").unwrap().0.to_owned()
    }

    #[test]
    fn the_crate_cards_are_the_workspace_members() {
        let section = section();
        let mut cards: Vec<&str> = section
            .split(r#"<h3 class="crate-name">"#)
            .skip(1)
            .filter_map(|rest| rest.split('<').next())
            .collect();
        cards.sort_unstable();
        assert_eq!(cards, workspace(), "one card per workspace crate");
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

    /// The changelog, under About, names itself with one h1, the panel's title.
    #[test]
    fn the_changelog_page_s_title_is_its_h1() {
        let html = page("/about/changelog/");
        assert!(
            html.contains(r#"<h1 class="settings-list-title">Changelog</h1>"#),
            "{html}"
        );
        assert_eq!(html.matches("<h1").count(), 1, "one h1: {html}");
    }

    /// The Changelog lives at /about/changelog/, linked from the About page's header beside
    /// Privacy policy and nowhere else on it: not the top nav, not the footer.
    #[test]
    fn about_links_changelog_beside_privacy_policy_and_nowhere_else() {
        let html = page("/about/");
        let changelog = r#"href="/about/changelog/""#;
        assert_eq!(html.matches(changelog).count(), 1, "one link: {html}");
        let (header, _) = html
            .split_once(r#"<section class="about-section">"#)
            .unwrap();
        let privacy = header.find(r#"href="/privacy/""#).unwrap();
        let link = header.find(changelog).unwrap();
        assert!(link > privacy, "Changelog follows Privacy policy: {header}");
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
