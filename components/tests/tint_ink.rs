//! A word or a number on a color thinned to a tint reads at 4.5:1 in every theme: an opened role's
//! tags on the accent's wash, at rest and hovered, and Activity's removed share on its red. The
//! colors and the strengths come from the stylesheets, so a new theme whose text falls short on
//! either, and isn't in the rule that helps such themes, fails here by name.

#![expect(
    clippy::string_slice,
    clippy::indexing_slicing,
    clippy::float_arithmetic,
    clippy::arithmetic_side_effects,
    clippy::expect_used,
    clippy::panic,
    reason = "a test: a bad slice or a missing rule fails it"
)]

#[path = "support/theme_colors.rs"]
mod theme_colors;

use theme_colors::{Block, blocks, contrast, hex, mix, theme_overrides};

const MAGIC: &str = include_str!("../assets/magic.css");
const KIT: &str = components::THEMES_CSS;

/// The contrast text holds.
const TEXT: f64 = 4.5;

const WHITE: [f64; 3] = [1.0; 3];
const BLACK: [f64; 3] = [0.0; 3];

/// The declarations of the first rule in `css` whose selector ends in `selector`.
fn rule<'css>(css: &'css str, selector: &str) -> &'css str {
    let open = format!("{selector} {{");
    let at = css
        .find(&open)
        .unwrap_or_else(|| panic!("no rule {selector}"));
    css[at + open.len()..]
        .split('}')
        .next()
        .expect("a closed rule")
}

/// The first percentage in `text` past `after`, as a share.
fn share(text: &str, after: &str) -> f64 {
    let at = text
        .find(after)
        .unwrap_or_else(|| panic!("no {after} in {text}"));
    let rest = &text[at + after.len()..];
    let end = rest.find('%').expect("a percentage");
    let start = rest[..end]
        .rfind(|c: char| !c.is_ascii_digit())
        .map_or(0, |i| i + 1);
    rest[start..end].parse::<f64>().expect("a number") / 100.0
}

/// The page text of `block`, or the mix of it with black or white that `ink` asks for.
fn inked(text: [f64; 3], ink: &str) -> [f64; 3] {
    let end = if ink.contains("white") { WHITE } else { BLACK };
    mix(text, end, share(ink, "var(--text-primary)"))
}

/// `block`'s color for `var`.
fn color(block: &Block, var: &str) -> [f64; 3] {
    let (name, colors) = block;
    colors
        .iter()
        .find(|(v, _)| v == var)
        .map_or_else(|| panic!("{name} sets --{var}"), |(_, c)| *c)
}

/// The value the stylesheet sets `prop` to for `theme`, if it does.
fn override_for(theme: &str, prop: &str) -> Option<String> {
    theme_overrides(prop)
        .into_iter()
        .find(|(name, _)| name == theme)
        .map(|(_, value)| value)
}

/// `c` as the kit's hover brightens it.
fn brightened(c: [f64; 3], by: f64) -> [f64; 3] {
    c.map(|v| (v * by).min(1.0))
}

/// Every theme whose tags fall under 4.5:1 on their tint, with where and by how much.
fn dim_tags(themes: &[Block]) -> Vec<String> {
    const TAG: &str =
        ".otag-reveal-block > .card-detail-otags:not(.staple-decks) > .chip:not(.selected)";
    let rest_wash = share(rule(MAGIC, TAG), "var(--accent-primary)");
    let hover_wash = share(rule(MAGIC, &format!("{TAG}:hover")), "--tag-wash-hover,");
    let row = share(rule(MAGIC, "\n.card-row"), "var(--text-primary)");
    let brightness: Vec<f64> = KIT
        .split("--control-hover-brightness:")
        .skip(1)
        .filter_map(|part| part.split(';').next()?.trim().parse().ok())
        .collect();
    let [dark, light] = brightness[..] else {
        panic!("the kit sets one hover brightness for dark themes and one for light");
    };
    let mut bad = Vec::new();
    for block in themes {
        let name = block.0.as_str();
        let (text, page, accent) = (
            color(block, "text-primary"),
            color(block, "bg-primary"),
            color(block, "accent-primary"),
        );
        let ink = override_for(name, "--tag-ink").map_or(text, |ink| inked(text, &ink));
        let hovered = override_for(name, "--tag-wash-hover")
            .map_or(hover_wash, |wash| share(&format!(" {wash}"), ""));
        let by = if name.ends_with("-light") {
            light
        } else {
            dark
        };
        for (place, under) in [("the page", page), ("a card row", mix(text, page, row))] {
            let rest = contrast(ink, mix(accent, under, rest_wash));
            let hover = contrast(
                brightened(ink, by),
                brightened(mix(accent, under, hovered), by),
            );
            for (state, ratio) in [("at rest", rest), ("hovered", hover)] {
                if ratio < TEXT {
                    bad.push(format!("{name} on {place} {state}: {ratio:.2}"));
                }
            }
        }
    }
    bad
}

/// Every theme whose removed share falls under 4.5:1 on its fill or its track.
fn dim_removed(themes: &[Block]) -> Vec<String> {
    let track_wash = share(rule(MAGIC, "\n.data-bar"), "var(--data-bar-tone)");
    let fill_wash = share(
        rule(MAGIC, "\n.data-bar-removed > .data-bar-fill"),
        "--removed-wash,",
    );
    let light_ink = rule(
        MAGIC,
        "[class*=\"theme-\"][class*=\"-light\"] .data-bar-value",
    );
    let helped_ink = rule(MAGIC, ") .data-bar-removed > .data-bar-value");
    let mut bad = Vec::new();
    for block in themes {
        let name = block.0.as_str();
        let (text, page, red) = (
            color(block, "text-primary"),
            color(block, "bg-primary"),
            color(block, "color-error"),
        );
        let helped = override_for(name, "--removed-wash");
        let ink = if helped.is_some() {
            inked(text, helped_ink)
        } else if name.ends_with("-light") {
            inked(text, light_ink)
        } else {
            text
        };
        let wash = helped.map_or(fill_wash, |wash| share(&format!(" {wash}"), ""));
        let track = mix(red, page, track_wash);
        for (part, under) in [("track", track), ("fill", mix(red, track, wash))] {
            let ratio = contrast(ink, under);
            if ratio < TEXT {
                bad.push(format!("{name} on the {part}: {ratio:.2}"));
            }
        }
    }
    bad
}

/// Every theme a client can pick, by its class.
fn themes() -> Vec<Block> {
    let themes: Vec<Block> = blocks()
        .into_iter()
        .filter(|(name, _)| name.starts_with(".theme-"))
        .collect();
    assert_eq!(
        themes.len(),
        components::theme_classes().len(),
        "every theme"
    );
    themes
}

/// A theme with dim text on a pale accent, which no rule helps.
fn pale() -> Block {
    let color = |var: &str, value: &str| (var.to_owned(), hex(value).expect("a hex"));
    (
        ".theme-planted-dark".to_owned(),
        vec![
            color("text-primary", "#9aa0a8"),
            color("bg-primary", "#2b2e33"),
            color("accent-primary", "#d8e4f0"),
            color("color-error", "#f4b8b0"),
        ],
    )
}

#[test]
fn a_role_s_tags_read_on_their_tint_in_every_theme() {
    let bad = dim_tags(&themes());
    assert!(
        bad.is_empty(),
        "add the theme to a --tag-ink or --tag-wash-hover rule in magic.css: {bad:#?}"
    );
}

#[test]
fn a_removed_share_reads_on_its_red_in_every_theme() {
    let bad = dim_removed(&themes());
    assert!(
        bad.is_empty(),
        "add the theme to the --removed-wash rule in magic.css: {bad:#?}"
    );
}

#[test]
fn a_pale_theme_no_rule_helps_fails_by_name() {
    for bad in [dim_tags(&[pale()]), dim_removed(&[pale()])] {
        assert!(
            bad.iter()
                .any(|line| line.starts_with(".theme-planted-dark")),
            "{bad:?}"
        );
    }
}
