use components::{Decode, LinkButton, Opening, Replay};
use dioxus::prelude::*;

use crate::components::{CountsLine, HomeDemo, PageMeta};
use crate::{APP_BASE, Footer, Nav, STORES};

const LOGO_ASCII: &str = zwipe_core::domain::logo::ZWIPE;

/// App Store listing: canonical download + review source.
const APP_STORE_URL: &str = "https://apps.apple.com/us/app/zwipe-tcg/id6761341603";

/// JSON-LD `MobileApplication` markup emitted into `<head>` on the home page.
/// Drives rich app results in search: name, platforms, free price, and the
/// live App Store rating (4.8 / 4 ratings as of 2026-06-30; bump when it moves).
const JSON_LD: &str = r#"{
  "@context": "https://schema.org",
  "@type": "MobileApplication",
  "name": "Zwipe",
  "operatingSystem": "iOS, Android",
  "applicationCategory": "GameApplication",
  "url": "https://zwipe.net",
  "downloadUrl": "https://apps.apple.com/us/app/zwipe-tcg/id6761341603",
  "description": "A Magic: The Gathering deck builder for phone and web. Swipe to build Commander decks with synergy-ranked cards.",
  "offers": { "@type": "Offer", "price": "0", "priceCurrency": "USD" },
  "aggregateRating": { "@type": "AggregateRating", "ratingValue": "4.8", "ratingCount": "4" }
}"#;

#[component]
fn HomeJsonLd() -> Element {
    rsx! {
        document::Script { r#type: "application/ld+json", "{JSON_LD}" }
    }
}

/// Three public App Store reviews as social proof, cut at a sentence's end. Reviews that asked
/// for a feature the app has since built carry a "Shipped in x.y.z" tag, the receipt that
/// feedback lands.
#[component]
fn Testimonials() -> Element {
    let reviews: [(&str, &str, Option<&str>); 4] = [
        (
            "Really have struggled in the past with deck building apps on mobile but this one definitely takes the cake as best.",
            "Arctic creature",
            None,
        ),
        (
            "App seems super cool and a refreshing take on deck building. Main complaint so far is I wish there was a way to set a desired amount of lands before hand.",
            "Caed_",
            Some("Shipped in 1.1.4"),
        ),
        (
            "I love MTG and this is a great app to deck build or just pass the time. Hoping that new features include saving what cards you've been through between sessions.",
            "Mr.K to you",
            Some("Shipped in 1.3.0"),
        ),
        (
            "The sense of discovery and satisfaction of building a deck without the need for countless hours of experience. I have enjoyed the app thoroughly.",
            "NinthPace",
            Some("Top 1% Zwiper"),
        ),
    ];
    rsx! {
        section { class: "home-players",
            h2 {
                "Deck builder testimonials"
                // A link, so a raised button like the hero's Web app.
                span { class: "rating-link",
                    LinkButton { href: APP_STORE_URL,
                        span { class: "sr-only", "4.8 out of 5 stars on the App Store" }
                        span { class: "rating-stars", "aria-hidden": "true", "★★★★★" }
                        span { class: "rating-score", "aria-hidden": "true", "4.8" }
                    }
                }
            }
            div { class: "home-players-quotes",
                for (quote , handle , shipped) in reviews {
                    figure { key: "{handle}", class: "step-quote",
                        blockquote { "“{quote}”" }
                        figcaption {
                            "{handle}"
                            // A shipped feature keeps the changelog's green; any other note is a
                            // plain read-only chip.
                            if let Some(tag) = shipped {
                                span {
                                    class: if tag.starts_with("Shipped") { "shipped-tag" } else { "stat-chip stat-chip-muted quote-chip" },
                                    "{tag}"
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

/// Scrolls the first screen through to the compact hero when a key moves focus into it while
/// the sphere still covers it: the intro's top padding is the scroll the reveal runs over.
const REVEAL_HERO_JS: &str = r"
const intro = document.querySelector('.home-intro');
const drop = intro ? parseFloat(getComputedStyle(intro).paddingTop) || 0 : 0;
const keyed = document.activeElement && document.activeElement.matches(':focus-visible');
if (keyed && scrollY < drop) scrollTo({ top: drop, behavior: 'instant' });
";

/// The first screen and the hero it turns into. The card sphere animates in behind the ZWIPE
/// mark, larger, in the middle of the screen. One short scroll carries the mark up to its place
/// under the nav, a compact block with the one line that says what Zwipe is, Free and No ads,
/// the ways in and the counts, while the sphere dissipates and the demo comes in right under it.
/// The scroll drives all of it from the stylesheet; with reduced motion, or a browser without
/// scroll-driven animation, the compact hero shows over the sphere at once.
#[component]
fn HomeSplash() -> Element {
    rsx! {
        section { class: "home-intro",
            div { class: "home-intro-stage",
                div { class: "home-intro-sphere", Opening {} }
                div { class: "home-intro-body",
                    // The page heading for crawlers and screen readers; the ASCII logo is the
                    // visual title, so this is visually hidden and the logo is hidden from
                    // screen readers.
                    h1 { class: "sr-only", "Zwipe, the Magic: The Gathering deck builder for phone and web" }
                    // Keyed on the replay count, so the brand link runs the decode again.
                    for run in [use_context::<Replay>().0()] {
                        div { key: "logo{run}", class: "logo home-intro-logo", "aria-hidden": "true",
                            Decode { text: LOGO_ASCII }
                        }
                    }
                    div {
                        class: "home-intro-hero",
                        onfocusin: move |_| {
                            document::eval(REVEAL_HERO_JS);
                        },
                        p { class: "tagline",
                            "The "
                            a { href: "https://magic.wizards.com/en", "Magic: The Gathering" }
                            " deck builder for phone and web"
                        }
                        // Two groups that each stay whole, so a phone breaks the row between the
                        // chips and the buttons.
                        div { class: "hero-chips",
                            div { class: "hero-chip-group",
                                span { class: "hero-chip stat-chip stat-chip-muted", "Free" }
                                span { class: "hero-chip stat-chip stat-chip-muted", "No ads" }
                            }
                            div { class: "hero-chip-group",
                                LinkButton { href: "{APP_BASE}", "Web app" }
                                for store in STORES {
                                    a {
                                        class: "link-btn store-square",
                                        href: store.href,
                                        "aria-label": store.label,
                                        svg { view_box: "0 0 24 24", "aria-hidden": "true",
                                            path { d: store.path, fill: "currentColor" }
                                        }
                                    }
                                }
                            }
                        }
                        CountsLine {}
                    }
                }
            }
        }
    }
}

#[component]
pub fn Home() -> Element {
    rsx! {
        PageMeta {
            title: "Magic: The Gathering Deck Builder for Phone and Web",
            description: "Magic: The Gathering deck builder for phone and web. Swipe right to add, left to skip. Commander-ready, with synergy-ranked cards.",
            path: "/",
        }
        HomeJsonLd {}
        Nav {}
        main { id: "content", class: "site-main",
            HomeSplash {}
            HomeDemo {}
            div { class: "page content-enter", Testimonials {} }
        }
        Footer {}
    }
}
