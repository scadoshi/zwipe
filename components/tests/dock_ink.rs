//! A dock button lit by a drag keeps its text readable in every theme: the tint's cap leaves the
//! text ink at 4.5:1 on the lit button wherever the button at rest reads at 4.5:1, and never
//! below the rest button's own contrast where the kit's gray already sits under it. The Remove
//! flash, the one full fill, reads at 4.5:1 with its on-color ink.

#![expect(
    clippy::string_slice,
    clippy::indexing_slicing,
    clippy::float_arithmetic,
    clippy::arithmetic_side_effects,
    clippy::expect_used,
    clippy::panic,
    reason = "a test: a bad slice or a missing rule fails it"
)]

const THEMES: &str = components::THEMES_CSS;
const MAGIC: &str = include_str!("../assets/magic.css");

/// The share of the text color in the dock button's gray, the kit's
/// `color-mix(in srgb, var(--text-primary) 12%, var(--bg-primary))`.
const GRAY: f64 = 0.12;

/// Each theme block's name and its hex colors by variable.
/// A theme block: its selector and its colors by variable.
type Block = (String, Vec<(String, [f64; 3])>);

fn blocks() -> Vec<Block> {
    let mut out = Vec::new();
    let mut rest = THEMES;
    while let Some(open) = rest.find('{') {
        let name = rest[..open]
            .rsplit(['}', '/'])
            .next()
            .unwrap_or("")
            .trim()
            .to_owned();
        let close = open + rest[open..].find('}').expect("a closed block");
        let colors = rest[open + 1..close]
            .split(';')
            .filter_map(|decl| {
                let (var, value) = decl.trim().split_once(':')?;
                Some((
                    var.trim().strip_prefix("--")?.to_owned(),
                    hex(value.trim())?,
                ))
            })
            .collect::<Vec<_>>();
        let themed = colors.iter().any(|(v, _)| v == "bg-primary");
        if themed && (name.starts_with(".theme-") || name == ":root") {
            out.push((name, colors));
        }
        rest = &rest[close + 1..];
    }
    out
}

fn hex(value: &str) -> Option<[f64; 3]> {
    let digits = value.strip_prefix('#').filter(|d| d.len() == 6)?;
    let channel = |at: usize| u8::from_str_radix(&digits[at..at + 2], 16).ok();
    Some([channel(0)?, channel(2)?, channel(4)?].map(|c| f64::from(c) / 255.0))
}

fn mix(a: [f64; 3], b: [f64; 3], share_of_a: f64) -> [f64; 3] {
    [0, 1, 2].map(|i| a[i] * share_of_a + b[i] * (1.0 - share_of_a))
}

fn contrast(a: [f64; 3], b: [f64; 3]) -> f64 {
    let lum = |c: [f64; 3]| {
        let [r, g, b] = c.map(|v| {
            if v <= 0.039_28 {
                v / 12.92
            } else {
                ((v + 0.055) / 1.055).powf(2.4)
            }
        });
        0.2126 * r + 0.7152 * g + 0.0722 * b
    };
    let (x, y) = (lum(a), lum(b));
    (x.max(y) + 0.05) / (x.min(y) + 0.05)
}

/// The tint cap the stylesheet gives a colored action's button, as a share.
fn cap() -> f64 {
    let rule = ".swipe-dock-btn:is([data-tone=\"success\"]";
    let at = MAGIC.find(rule).unwrap_or_else(|| panic!("{rule}"));
    let body = &MAGIC[at..at + MAGIC[at..].find('}').expect("its rule closes")];
    let value = body
        .split("--swipe-cap:")
        .nth(1)
        .and_then(|v| v.split('%').next())
        .unwrap_or_else(|| panic!("{rule} sets --swipe-cap"));
    value.trim().parse::<f64>().expect("a percent") / 100.0
}

#[test]
fn a_lit_button_keeps_its_text_readable_in_every_theme() {
    let tones = [
        ("success", "color-success"),
        ("warning", "color-warning"),
        ("error", "color-error"),
    ];
    let blocks = blocks();
    assert!(blocks.len() > 90, "every theme block: {}", blocks.len());
    let mut bad = Vec::new();
    for (name, colors) in &blocks {
        let color = |var: &str| {
            colors
                .iter()
                .find(|(v, _)| v == var)
                .map_or_else(|| panic!("{name} sets --{var}"), |(_, c)| *c)
        };
        let ink = color("text-primary");
        let rest = mix(ink, color("bg-primary"), GRAY);
        let floor = contrast(ink, rest).min(4.5);
        for (tone, var) in tones {
            // The drag's share in twentieths: the gray gives way as the color comes in.
            for step in 1..=20_u8 {
                let share = f64::from(step) / 20.0;
                let gray = mix(ink, color("bg-primary"), GRAY * (1.0 - share));
                let ratio = contrast(ink, mix(color(var), gray, cap() * share));
                if ratio < floor {
                    bad.push(format!("{name} {tone} at {share}: {ratio:.2}"));
                }
            }
        }
        let flash = contrast(color("on-color-error"), color("color-error"));
        if flash < 4.5 {
            bad.push(format!("{name} Remove flash: {flash:.2}"));
        }
    }
    assert!(bad.is_empty(), "{bad:#?}");
}
