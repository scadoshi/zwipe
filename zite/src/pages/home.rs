use components::{
    Banner, CardLift, Chip, Decode, Replay, Splash, SplashGate, use_card_lift,
    use_overlay_back_action,
};
use dioxus::prelude::*;
use zwipe_core::domain::card::scryfall_data::ScryfallData;

use crate::components::{FeaturedFlavor, PageMeta, StatsStrip, dismiss_flavor_overlay, sleep_ms};
use crate::{APP_BASE, Footer, Nav, Route, SiteSplash};

const LOGO_ASCII: &str = zwipe_core::domain::logo::ZWIPE;

/// The splash's fade out, the `.splash` opacity transition in `assets/style.css`.
const SPLASH_FADE_MS: u32 = 300;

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

/// A demo commander and the cards served after it, as images the page ships.
struct SampleCard {
    src: Asset,
    alt: &'static str,
    /// The chip under the card: the commander, then each card's rank.
    chip: &'static str,
}

const SYNERGY: [SampleCard; 3] = [
    SampleCard {
        src: asset!("/assets/cards/satya.jpg"),
        alt: "Satya, Aetherflux Genius",
        chip: "Commander",
    },
    SampleCard {
        src: asset!("/assets/cards/isshin328.jpg"),
        alt: "Isshin, Two Heavens as One",
        chip: "1",
    },
    SampleCard {
        src: asset!("/assets/cards/themb-slx.jpg"),
        alt: "Themberchaud",
        chip: "2",
    },
];

/// A role label a card can carry, and what it means in plain words.
const ROLES: [(&str, &str); 3] = [
    ("Sweeper", "removes many creatures at once."),
    ("Finisher", "ends the game once it resolves."),
    ("Evasion", "makes a creature hard or impossible to block."),
];

/// Step 3: pick a commander and the best cards for it come first.
#[component]
fn Synergy() -> Element {
    rsx! {
        section { class: "home-step",
            h2 { "Served in synergy order" }
            p { "Pick a commander and the best cards for it come first." }
            div { class: "step-cards",
                for card in &SYNERGY {
                    figure { key: "{card.alt}", class: "step-card",
                        img { src: "{card.src}", alt: "{card.alt}", loading: "lazy" }
                        figcaption {
                            if card.chip == "Commander" {
                                span { class: "tag tag-p1", "{card.chip}" }
                            } else {
                                span { class: "tag", "{card.chip}" }
                            }
                        }
                    }
                }
            }
        }
    }
}

/// Step 4: every card is labeled by what it does, and a tap on a label shows
/// what it means.
#[component]
fn Roles() -> Element {
    let mut shown = use_signal(|| 0_usize);
    let (name, meaning) = ROLES.get(shown()).copied().unwrap_or_default();
    rsx! {
        section { class: "home-step",
            h2 { "Know what every card does" }
            p { "Every card is labeled by what it does. Tap a label for a plain definition." }
            div { class: "step-roles",
                img {
                    class: "step-role-card",
                    src: "{SYNERGY[2].src}",
                    alt: "{SYNERGY[2].alt}",
                    loading: "lazy",
                }
                div {
                    div { class: "step-chips",
                        for (at , (label , _)) in ROLES.iter().enumerate() {
                            Chip {
                                key: "{label}",
                                selected: at == shown(),
                                onclick: move |_| shown.set(at),
                                "{label}"
                            }
                        }
                    }
                    p { class: "step-meaning",
                        strong { "{name}" }
                        " {meaning}"
                    }
                }
            }
            p { class: "about-note", "Role labels come from Scryfall's community tags." }
        }
    }
}

/// Step 5: what players say, every quote from the App Store. A review that
/// asked for a feature the app has since built carries the version that
/// shipped it.
#[component]
fn Players() -> Element {
    let reviews: [(&str, &str, Option<&str>); 3] = [
        (
            "Why!? Why has there not been a utility to filter cards for decks via relevant flavors/type/effects. This app does it.",
            "Trailmix98",
            None,
        ),
        ("Great app to quickly build a nice deck.", "Audco02", None),
        (
            "I love MTG and this is a great app to deck build or just pass the time. Hoping that new features include saving what cards you've been through between sessions.",
            "Mr.K to you",
            Some("Shipped in 1.3.0"),
        ),
    ];
    rsx! {
        section { class: "home-step",
            h2 { "Players" }
            p {
                a {
                    href: APP_STORE_URL,
                    "aria-label": "4.8 out of 5 stars on the App Store",
                    "4.8 out of 5"
                }
            }
            for (quote , handle , shipped) in reviews {
                figure { key: "{handle}", class: "step-quote",
                    blockquote { "“{quote}”" }
                    figcaption {
                        "{handle}"
                        if let Some(tag) = shipped {
                            span { class: "tag tag-p3", "{tag}" }
                        }
                    }
                }
            }
        }
    }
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

    // The opening. Once it has faded (the gate opens as the fade starts) it is
    // done for this load.
    let mut splash = use_context::<SiteSplash>().0;
    let gate = use_context::<SplashGate>().0;
    use_effect(move || {
        if gate() && splash() {
            spawn(async move {
                sleep_ms(SPLASH_FADE_MS).await;
                splash.set(false);
            });
        }
    });

    rsx! {
        PageMeta {
            title: "Magic: The Gathering Deck Builder for Phone and Web",
            description: "Magic: The Gathering deck builder for phone and web. Swipe right to add, left to skip. Commander-ready, with synergy-ranked cards.",
            path: "/",
        }
        HomeJsonLd {}
        // At the page's top level, outside the `content-enter` tree, so its
        // `position: fixed` covers the viewport (see the flavor overlay).
        if splash() {
            Splash { pace: 67, prerendered: true,
                div { class: "logo", "aria-hidden": "true", Decode { text: LOGO_ASCII } }
            }
        }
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
                div { class: "hero-card",
                    // The mark, then the numbers it stands for, then the sentence
                    // under both.
                    div { class: "hero-head",
                        for run in [use_context::<Replay>().0()] {
                            div { key: "logo{run}", class: "logo", "aria-hidden": "true", Decode { text: LOGO_ASCII } }
                        }
                        StatsStrip {}
                    }
                    hr { class: "hero-rule" }
                    p { class: "tagline",
                        "The "
                        a { href: "https://magic.wizards.com/en", "Magic: The Gathering" }
                        " deck builder for phone and web. Swipe through cards for any format, and pick a commander to get the best synergy first."
                    }
                    div { class: "hero-chips",
                        span { class: "hero-chip chip-value", "Free" }
                        span { class: "hero-chip chip-value", "No ads" }
                        a { class: "panel-action", href: "{APP_BASE}",
                            "Web app"
                            span { class: "ext", "\u{2197}" }
                        }
                        a {
                            class: "panel-action",
                            href: "https://apps.apple.com/us/app/zwipe-tcg/id6761341603",
                            "iOS"
                            span { class: "ext", "\u{2197}" }
                        }
                        a {
                            class: "panel-action",
                            href: "https://play.google.com/store/apps/details?id=com.scadoshi.zwipe",
                            "Android"
                            span { class: "ext", "\u{2197}" }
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
                // The core sells as a feed: swiping, then the synergy order, then the
                // role labels.
                section { class: "home-step",
                    h2 { "Swipe to build" }
                    ul { class: "about-bullets",
                        li { "Right to add a card" }
                        li { "Left to skip it" }
                        li { "Up to save it to your maybeboard" }
                        li { "Down to undo" }
                        li { "Removing cards works the same way, swipe by swipe" }
                        li { "Swipe-pick your commander, partner, background, or signature spell" }
                    }
                }
                Synergy {}
                Roles {}
                FeaturedFlavor { overlay: flavor_overlay }
                Players {}
            }
        }
        Footer {}
    }
}
