//! A group header's color identity: the mana symbols on screen, and the
//! identity's name ("Mono-red", "Azorius") for a screen reader in their
//! place.

use dioxus::prelude::*;
use zwipe_core::domain::card::scryfall_data::colors::{Color, identity_name};

/// The `colors` as mana symbols, hidden from a screen reader, which reads the
/// identity's name instead, followed by a space so the header's count reads
/// as its own word.
#[component]
pub fn IdentityPips(colors: Vec<Color>) -> Element {
    let name = identity_name(&colors);
    rsx! {
        span { class: "identity-pips", "aria-hidden": "true",
            for color in colors.iter() {
                i {
                    key: "{color.to_short_name()}",
                    class: "ms ms-{color.to_short_name().to_lowercase()} ms-cost",
                }
            }
        }
        span { class: "sr-only", "{name} " }
    }
}

/// What a pip chip shows: the mana symbol `symbol` (`w` through `g`, `c` for colorless) on
/// screen, hidden from a screen reader, which reads `name` ("Colorless") in its place. The
/// one face the Staples Color row draws for {C}, sized as an identity's pips in the same row, so a pip chip is the same chip
/// wherever it stands.
#[component]
pub fn PipChipFace(symbol: String, name: String) -> Element {
    rsx! {
        span { class: "identity-pips",
            span { class: "sr-only", "{name}" }
            i { class: "ms ms-{symbol} ms-cost", "aria-hidden": "true" }
        }
    }
}
