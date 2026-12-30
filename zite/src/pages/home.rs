use components::{
    Decode, ExternalLink, ExternalLinkButton, NavCtaIcon, Opening, Replay, SplashGate,
};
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
                "Testimonials"
                // A link, so a raised button like the hero's store buttons.
                span { class: "rating-link",
                    ExternalLinkButton { href: APP_STORE_URL,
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
                                    class: if tag.starts_with("Shipped") { "stat-chip stat-chip-success quote-chip" } else { "stat-chip stat-chip-muted quote-chip" },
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

/// When the mark starts to decode, in milliseconds after the page mounts: once the sphere's
/// opening is under way.
const LOGO_AT_MS: u32 = 300;

/// When the counts start to roll, as they ease in (the stylesheet's delay for the counts' line).
const COUNTS_AT_MS: u32 = 1200;

/// Holds the entrances in `children` ([`Decode`], [`CountUp`](components::CountUp)) behind a
/// [`SplashGate`] that opens `at_ms` after mount, or at once under reduced motion, so the first
/// screen comes in one piece after another.
#[component]
fn Gated(at_ms: u32, children: Element) -> Element {
    let mut open = use_signal(|| false);
    use_context_provider(|| SplashGate(open));
    use_future(move || async move {
        let mut wait = document::eval(&format!(
            "if (!matchMedia('(prefers-reduced-motion: reduce)').matches) \
             await new Promise((r) => setTimeout(r, {at_ms})); dioxus.send(true);"
        ));
        // A closed channel opens the gate too, so nothing stays hidden.
        let _ = wait.recv::<bool>().await;
        open.set(true);
    });
    children
}

/// Home's first screen: the card sphere animates in behind the ZWIPE mark, which decodes in,
/// then the line that says what Zwipe is, Free and No ads, the ways in and the counts ease in
/// under it, one after another. Scrolling dissolves the screen into the demo. The stylesheet
/// runs the eases once the page marks the intro as entering; with reduced motion all of it
/// shows at once.
#[component]
fn HomeSplash() -> Element {
    // Marked in the browser only, so the eases start with the page's script and the gates.
    let mut entering = use_signal(|| false);
    use_effect(move || entering.set(true));
    rsx! {
        section { class: "home-intro", "data-enter": entering().then_some("true"),
            div { class: "home-intro-stage",
                div { class: "home-intro-sphere", Opening {} }
                div { class: "home-intro-body",
                    // The page heading for crawlers and screen readers; the ASCII logo is the
                    // visual title, so this is visually hidden and the logo is hidden from
                    // screen readers.
                    h1 { class: "sr-only", "Zwipe, the Magic: The Gathering deck builder for phone and web" }
                    Gated { at_ms: LOGO_AT_MS,
                        // Keyed on the replay count, so the brand link runs the decode again.
                        for run in [use_context::<Replay>().0()] {
                            div {
                                key: "logo{run}",
                                class: "logo home-intro-logo",
                                "aria-hidden": "true",
                                // Served blank for the decode; drawn from here without script.
                                "data-art": LOGO_ASCII,
                                Decode { text: LOGO_ASCII }
                            }
                        }
                    }
                    div { class: "home-intro-hero",
                        p { class: "tagline",
                            "The "
                            ExternalLink { href: "https://magic.wizards.com/en", "Magic: The Gathering" }
                            " deck builder for phone and web"
                        }
                        // Two groups that each stay whole, so a phone breaks the row between the
                        // chips and the buttons.
                        div { class: "hero-chips",
                            div { class: "hero-chip-group",
                                span { class: "hero-chip stat-chip stat-chip-muted", "Free" }
                                span { class: "hero-chip stat-chip stat-chip-muted", "No ads" }
                            }
                            // The header's store squares and Log in, in its order: the stores, then a plain link into
                            // the web app, which leaves the site but not Zwipe, so no arrow.
                            div { class: "hero-chip-group",
                                for store in STORES {
                                    NavCtaIcon {
                                        key: "{store.label}",
                                        href: store.href,
                                        label: store.label,
                                        path: store.path,
                                    }
                                }
                                a { class: "nav-cta", href: "{APP_BASE}/login", "Log in" }
                            }
                        }
                        Gated { at_ms: COUNTS_AT_MS, CountsLine {} }
                    }
                }
            }
        }
    }
}

/// Keyboard focus arriving in the demo from outside it scrolls the page to the demo's resting
/// place, its top under the nav: the dissolve has finished there and the whole screen is in view,
/// so the stops inside it don't each scroll the page. A click inside never scrolls.
const DEMO_FOCUS_JS: &str = r"(() => {
    const demo = document.querySelector('.home-demo');
    if (!demo) return;
    demo.addEventListener('focusin', (e) => {
        if (e.relatedTarget && demo.contains(e.relatedTarget)) return;
        if (!(e.target instanceof Element) || !e.target.matches(':focus-visible')) return;
        const nav = document.querySelector('.nav-wrapper');
        const top = demo.getBoundingClientRect().top + window.scrollY - (nav ? nav.offsetHeight : 0);
        if (Math.abs(window.scrollY - top) < 2) return;
        const still = matchMedia('(prefers-reduced-motion: reduce)').matches;
        window.scrollTo({ top, behavior: still ? 'auto' : 'smooth' });
    });
})();";

/// A scroll that comes to rest a little short of the demo's resting place, its top under the nav,
/// is carried the rest of the way there. Only a visitor's own scroll counts, and only one that ended
/// nearer the resting place than it started without crossing it, so a scroll moving away or past it
/// lands where it was aimed and the demo's own layout changes never move the page.
const DEMO_SETTLE_JS: &str = r"(() => {
    const demo = document.querySelector('.home-demo');
    if (!demo || demo.dataset.settle) return;
    demo.dataset.settle = 'on';
    const nav = document.querySelector('.nav-wrapper');
    const point = () => demo.getBoundingClientRect().top + window.scrollY - (nav ? nav.offsetHeight : 0);
    const off = new AbortController();
    const opts = { passive: true, signal: off.signal };
    let rest = window.scrollY;
    let inputAt = -Infinity;
    let touching = false;
    const input = () => { inputAt = performance.now(); };
    for (const t of ['wheel', 'keydown', 'pointerdown']) addEventListener(t, input, opts);
    addEventListener('touchstart', () => { touching = true; input(); }, opts);
    for (const t of ['touchend', 'touchcancel']) addEventListener(t, () => { touching = false; input(); }, opts);
    const settle = () => {
        if (!demo.isConnected) { off.abort(); return; }
        if (touching) return;
        const from = rest - point();
        const to = window.scrollY - point();
        rest = window.scrollY;
        if (performance.now() - inputAt > 3000) return;
        inputAt = -Infinity;
        const near = Math.min(window.innerHeight * 0.3, 240);
        if (Math.abs(to) < 2 || Math.abs(to) > near) return;
        if (Math.sign(from) !== Math.sign(to) || Math.abs(to) >= Math.abs(from)) return;
        const still = matchMedia('(prefers-reduced-motion: reduce)').matches;
        window.scrollTo({ top: point(), behavior: still ? 'auto' : 'smooth' });
    };
    if ('onscrollend' in window) {
        addEventListener('scrollend', settle, opts);
    } else {
        let timer;
        addEventListener('scroll', () => { clearTimeout(timer); timer = setTimeout(settle, 150); }, opts);
    }
})();";

#[component]
pub fn Home() -> Element {
    use_effect(|| {
        document::eval(DEMO_FOCUS_JS);
        document::eval(DEMO_SETTLE_JS);
    });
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
