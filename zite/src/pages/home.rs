use components::{
    Banner, CardLift, Decode, LinkButton, Opening, Replay, SplashGate, use_card_lift, use_opening,
    use_overlay_back_action,
};
use dioxus::prelude::*;
use zwipe_core::domain::card::scryfall_data::ScryfallData;

use crate::components::{FeaturedFlavor, PageMeta, StatsStrip, dismiss_flavor_overlay};
use crate::{APP_BASE, Footer, Nav, Route, STORES};

/// The sphere's still picture, for reduced motion and for images that fail.
const SPHERE_STILL: Asset = asset!("/assets/sphere-still.webp");

const LOGO_ASCII: &str = zwipe_core::domain::logo::ZWIPE;

/// Newest shipped version, for the release banner. Reads `RELEASES`, never
/// `UPCOMING`: an unreleased version must not be announced as shipped. Falls
/// back to the crate version if the list is ever empty.
fn latest_release() -> String {
    zwipe_core::content::changelog::RELEASES
        .first()
        .map_or_else(
            || env!("CARGO_PKG_VERSION").to_owned(),
            |release| release.version.to_string(),
        )
}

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

/// Public App Store reviews surfaced as social proof, every rating included.
/// Reviews that asked for a feature the app has since built carry a
/// "Shipped in x.y.z" tag, the receipt that feedback lands. Quotes are
/// lightly cleaned of transcription typos; the truncated land-amount review
/// ends at its last full clause.
#[component]
fn Testimonials() -> Element {
    let reviews: Vec<(&str, &str, Option<&str>)> = vec![
        (
            "This one defo has some potential. I like that the developer for it (seems like just one guy?) is super welcoming to feedback and adding features. I messaged and asked for budgeting/land count tracking and he added it a day later. And it works perfectly. That's mega.",
            "Spice mayonnaise",
            None,
        ),
        (
            "App seems super cool and a refreshing take on deck building. Main complaint so far is I wish there was a way to set a desired amount of lands before hand, say 40, and when you hit 60 no land cards in the deck it would have a pop up warning that says you only have space for x amount more lands.",
            "Caed_",
            Some("Shipped in 1.1.4"),
        ),
        (
            "Really have struggled in the past with deck building apps on mobile but this one definitely takes the cake as best. Super easy to concept out new deck ideas without a ton of research and planning! For sure my favorite deck building tool.",
            "Arctic creature",
            None,
        ),
        (
            "I love MTG and this is a great app to deck build or just pass the time. Hoping that new features include saving what cards you've been through between sessions.",
            "Mr.K to you",
            Some("Shipped in 1.3.0"),
        ),
        (
            "Why!? Why has there not been a utility to filter cards for decks via relevant flavors/type/effects. This app does it.",
            "Trailmix98",
            None,
        ),
        ("Great app to quickly build a nice deck.", "Audco02", None),
    ];
    rsx! {
        section { class: "home-step",
            h2 {
                "Deck builder testimonials"
                a {
                    class: "rating-tag",
                    href: APP_STORE_URL,
                    "aria-label": "4.8 out of 5 stars on the App Store",
                    span { class: "rating-stars", "★★★★★" }
                    span { class: "rating-score", "4.8" }
                }
            }
            for (quote , handle , shipped) in reviews {
                figure { key: "{handle}", class: "step-quote",
                    blockquote { "“{quote}”" }
                    figcaption {
                        "{handle}"
                        if let Some(tag) = shipped {
                            span { class: "shipped-tag", "{tag}" }
                        }
                    }
                }
            }
        }
    }
}

/// Holds the page's entrances (the logo's decode, the figures' count) until the opening has
/// brought the header in, so they play where they can be seen. Under the opening so its own logo
/// is not held; a page seen before, or an opening that cannot run, opens it at once.
#[component]
fn OpeningGate(children: Element) -> Element {
    let mut gate = use_context_provider(|| SplashGate(Signal::new(false))).0;
    use_effect(move || {
        if use_opening().is_none_or(components::OpeningState::header_shown) {
            gate.set(true);
        }
    });
    rsx! { {children} }
}

#[component]
pub fn Home() -> Element {
    let latest = latest_release();

    // Featured flavor's card, lifted out of its Image button ([`CardLift`]). The lift is rendered
    // HERE, at the page's top level outside the `content-enter` tree. Nested inside the content
    // tree, an animated ancestor's transform becomes the containing block for `position: fixed`
    // and traps it in the page column. The lift's motion is installed up front, so the Image
    // button's press is noted and the card grows out of it.
    use_card_lift();
    let flavor_overlay: Signal<Option<ScryfallData>> = use_signal(|| None);
    let flavor_overlay_dismissing = use_signal(|| false);
    // Esc sets the card down as a tap beside it does: it sits on the root's
    // overlay stack while it shows and isn't already leaving.
    let flavor_overlay_shown =
        use_memo(move || flavor_overlay().is_some() && !flavor_overlay_dismissing());
    use_overlay_back_action(
        flavor_overlay_shown.into(),
        use_callback(move |()| dismiss_flavor_overlay(flavor_overlay, flavor_overlay_dismissing)),
    );

    rsx! {
        PageMeta {
            title: "Magic: The Gathering Deck Builder for Phone and Web",
            description: "Magic: The Gathering deck builder for phone and web. Swipe right to add, left to skip. Commander-ready, with synergy-ranked cards.",
            path: "/",
        }
        HomeJsonLd {}
        Opening { still: SPHERE_STILL.to_string(),
            OpeningGate {
                Nav {}
                main { id: "content", class: "site-main",
                    div { class: "banner-stack",
                        Banner {
                            "{latest} is out. "
                            Link { to: Route::Changelog {}, "See what's new" }
                        }
                    }
                    div { class: "hero",
                        // Semantic page heading for crawlers and screen readers; the ASCII
                        // logo is the visual title, so this is visually hidden and the
                        // logo is hidden from screen readers.
                        h1 { class: "sr-only", "Zwipe, the Magic: The Gathering deck builder for phone and web" }
                        // Keyed on the replay count so the spacing animation runs again
                        // with the decode.
                        div { class: "hero-body",
                            // The mark, then the numbers it stands for, then the sentence
                            // under both.
                            div { class: "hero-head",
                                for run in [use_context::<Replay>().0()] {
                                    div { key: "logo{run}", class: "logo", "aria-hidden": "true", Decode { text: LOGO_ASCII } }
                                }
                                StatsStrip {}
                            }
                            p { class: "tagline",
                                "The "
                                a { href: "https://magic.wizards.com/en", "Magic: The Gathering" }
                                " deck builder for phone and web. Swipe through cards for any format, and pick a commander to get the best synergy first."
                            }
                            div { class: "hero-chips",
                                span { class: "hero-chip chip-value", "Free" }
                                span { class: "hero-chip chip-value", "No ads" }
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
                    }
                    // The featured flavor card, lifted: drag to turn it, flick to toss it, tap beside it
                    // to set it down. Lives at the top level, outside `content-enter`.
                    if let Some(sd) = flavor_overlay() {
                        CardLift {
                            key: "{sd.id}",
                            sd,
                            closing: flavor_overlay_dismissing(),
                            on_close: move |()| dismiss_flavor_overlay(flavor_overlay, flavor_overlay_dismissing),
                        }
                    }
                    div { class: "page content-enter",
                        // The three core sells: swiping, synergy-ordered serving, and tags.
                        // Hosting basics (accounts, sync, import) are assumed service table
                        // stakes, not pitched.
                        section { class: "home-step", h2 { "Swipe to build" }
                            ul { class: "about-bullets",
                                li { "Right to add a card" }
                                li { "Left to skip it" }
                                li { "Up to save it to your maybeboard" }
                                li { "Down to undo" }
                                li { "Removing cards works the same way, swipe by swipe" }
                                li { "Swipe-pick your commander, partner, background, or signature spell" }
                            }
                        }
                        section { class: "home-step", h2 { "Served in synergy order" }
                            ul { class: "about-bullets",
                                li { "Most synergistic cards show first based on your selected commander" }
                                li { "The order learns from swipes: crowd favorites rise as players build" }
                                li { "Only cards legal in your format and colors" }
                            }
                        }
                        section { class: "home-step", h2 { "Know what every card does" }
                            ul { class: "about-bullets",
                                li { "Every card labeled by role: ramp, removal, counterspell, tokens, and more" }
                                li { "Filter your feed by what a card does" }
                                li { "Open any tag for a plain-language definition" }
                                li { "Built on Scryfall's community-maintained tags" }
                            }
                        }
                        FeaturedFlavor { overlay: flavor_overlay }
                        Testimonials {}
                    }
                }
                Footer {}
            }
        }
    }
}
