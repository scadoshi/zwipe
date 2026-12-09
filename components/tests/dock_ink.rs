//! A dock button lit by a drag keeps its text readable in every theme: the text reads at 4.5:1 on
//! the tint at every share of the drag, the ring drawn in the text color reads at 3:1 against
//! the tint and the page, and each colored action's flash reads at 4.5:1 with its on-color ink.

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

/// Blocks whose resting button reads under 4.5:1 in this kit pin, fixed in the kit since: drop
/// each once the pin carries its fix, and this test fails until then.
const KNOWN: &[&str] = &[".theme-material-light"];

#[test]
fn a_lit_button_keeps_its_text_and_ring_readable_in_every_theme() {
    let tones = ["success", "warning", "error"];
    let blocks = blocks();
    assert!(blocks.len() > 90, "every theme block: {}", blocks.len());
    let mut bad = Vec::new();
    let mut known = Vec::new();
    for (name, colors) in &blocks {
        let color = |var: &str| {
            colors
                .iter()
                .find(|(v, _)| v == var)
                .map_or_else(|| panic!("{name} sets --{var}"), |(_, c)| *c)
        };
        let ink = color("text-primary");
        let page = color("bg-primary");
        let mut text = Vec::new();
        let rest = mix(ink, page, GRAY);
        for tone in tones {
            let hue = color(&format!("color-{tone}"));
            // The drag's share in twentieths: the gray gives way as the color comes in.
            for step in 0..=20_u8 {
                let share = f64::from(step) / 20.0;
                let gray = mix(ink, page, GRAY * (1.0 - share));
                let tint = mix(hue, gray, cap() * share);
                let ratio = contrast(ink, tint);
                if ratio < 4.5 {
                    text.push(format!("{name} {tone} text at {share}: {ratio:.2}"));
                }
                let ring = contrast(ink, tint).min(contrast(ink, page));
                if ring < 3.0 {
                    bad.push(format!("{name} {tone} ring at {share}: {ring:.2}"));
                }
            }
            let flash = contrast(color(&format!("on-color-{tone}")), hue);
            if flash < 4.5 {
                bad.push(format!("{name} {tone} flash: {flash:.2}"));
            }
        }
        if contrast(ink, rest) < 3.0 {
            bad.push(format!("{name} gray ring: {:.2}", contrast(ink, rest)));
        }
        if KNOWN.contains(&name.as_str()) {
            known.push(name.clone());
        } else {
            bad.extend(text);
        }
    }
    assert!(
        MAGIC.contains(".swipe-dock-btn {\n    --swipe-tone: var(--text-primary);"),
        "a gray action's tint reads a tone, or its lit button draws no fill"
    );
    assert!(bad.is_empty(), "{bad:#?}");
    for name in KNOWN {
        let still = blocks.iter().any(|(n, colors)| {
            n == name && {
                let get = |var: &str| colors.iter().find(|(v, _)| v == var).map(|(_, c)| *c);
                get("text-primary")
                    .zip(get("bg-primary"))
                    .is_some_and(|(ink, page)| contrast(ink, mix(ink, page, GRAY)) < 4.5)
            }
        });
        assert!(still, "{name} reads at 4.5:1 now: drop it from KNOWN");
    }
    assert_eq!(
        known.len(),
        KNOWN.len(),
        "every known block is a theme: {known:?}"
    );
}
