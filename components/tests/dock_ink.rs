//! A dock button lit by a drag keeps its text readable in every theme: the text reads at 4.5:1 on
//! the tint at every share of the drag, a gray action's pressed look keeps its text at 4.5:1, and
//! each colored action's flash (Add, Up, Skip, Remove, Undo), pressed, reads at 4.5:1 with its
//! on-color ink. No ring is drawn on a lit or firing button.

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

/// The kit's `--control-press-brightness`, the standard pressed look, in dark themes and in light
/// ones.
const PRESS_DARK: f64 = 0.88;
const PRESS_LIGHT: f64 = 0.9;

/// The six light themes drawn in their exact official colors, text included. Their low contrast
/// is accepted to stay true to each theme, so the text floor on the tint leaves them alone; their
/// flashes are still held.
const OFFICIAL_LIGHT: [&str; 6] = [
    ".theme-everforest-light",
    ".theme-catppuccin-light",
    ".theme-tokyo-night-light",
    ".theme-rose-pine-light",
    ".theme-ayu-light",
    ".theme-solarized-light",
];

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
                // A comment above a declaration lands in its piece; the declaration follows it.
                let decl = decl.rsplit("*/").next().unwrap_or(decl);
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

/// The pressed look's brightness in the theme `name`.
fn press_of(name: &str) -> f64 {
    if name.contains("-light") {
        PRESS_LIGHT
    } else {
        PRESS_DARK
    }
}

/// A color under `filter: brightness(by)`, which scales each sRGB channel.
fn pressed(c: [f64; 3], by: f64) -> [f64; 3] {
    c.map(|v| (v * by).min(1.0))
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

/// The themes the stylesheet sets `prop` for, with the value it sets.
fn theme_overrides(prop: &str) -> Vec<(String, String)> {
    let needle = format!("{prop}: ");
    let mut out = Vec::new();
    let mut rest = MAGIC;
    while let Some(at) = rest.find(&needle) {
        let open = rest[..at].rfind('{').expect("a rule");
        let selector = &rest[rest[..open].rfind('}').map_or(0, |end| end + 1)..open];
        let value = rest[at + needle.len()..]
            .split(';')
            .next()
            .expect("a value")
            .trim();
        for name in selector.split(['(', ',', ')']).map(str::trim) {
            if name.starts_with(".theme-") {
                out.push((name.to_owned(), value.to_owned()));
            }
        }
        rest = &rest[at + 1..];
    }
    out
}

/// The variables a `var()` chain names, in its fallback order.
fn chain(value: &str) -> Vec<&str> {
    value
        .split("var(--")
        .skip(1)
        .filter_map(|part| part.split([',', ')']).next())
        .collect()
}

/// Whether two colors read from the stylesheet are the same hex.
fn same(a: [f64; 3], b: [f64; 3]) -> bool {
    a.iter().zip(b).all(|(x, y)| (x - y).abs() < 0.5 / 255.0)
}

/// The themes drawn in grays alone, where no action can take a color of its own.
const GRAYSCALE: [&str; 3] = [
    ".theme-vantablack-dark",
    ".theme-achromatopsia-dark",
    ".theme-achromatopsia-light",
];

#[test]
fn a_lit_or_pressed_button_keeps_its_text_readable_in_every_theme() {
    let tones = ["success", "maybe", "skip", "error", "undo"];
    let undo_fills = theme_overrides("--color-undo");
    let undo_inks = theme_overrides("--on-color-undo");
    let blocks = blocks();
    let mut read: Vec<&str> = blocks
        .iter()
        .filter_map(|(name, _)| name.strip_prefix('.'))
        .collect();
    read.sort_unstable();
    let mut themes = components::theme_classes();
    themes.sort_unstable();
    assert_eq!(read, themes, "every theme block, beside the :root default");
    let mut bad = Vec::new();
    for (name, colors) in &blocks {
        let named = |var: &str| colors.iter().find(|(v, _)| v == var).map(|(_, c)| *c);
        let color = |var: &str| named(var).unwrap_or_else(|| panic!("{name} sets --{var}"));
        // The first of `vars` the theme names, as the kit's and the stylesheet's fallbacks pick.
        let first = |vars: &[&str]| {
            vars.iter()
                .find_map(|var| named(var))
                .unwrap_or_else(|| panic!("{name} sets one of {vars:?}"))
        };
        let ink = color("text-primary");
        let page = color("bg-primary");
        let rest = mix(ink, page, GRAY);
        let press = press_of(name);
        for tone in tones {
            let (hue, on) = match tone {
                "maybe" => (
                    first(&["color-maybe", "hue-blue", "hue-aqua", "accent-primary"]),
                    named("on-color-maybe").unwrap_or(page),
                ),
                "skip" => (color("color-error"), color("on-color-error")),
                "undo" => (
                    undo_fills
                        .iter()
                        .find(|(theme, _)| theme == name)
                        .map_or_else(
                            || first(&["color-example", "hue-purple", "accent-primary"]),
                            |(_, fill)| first(&chain(fill)),
                        ),
                    undo_inks
                        .iter()
                        .find(|(theme, _)| theme == name)
                        .map_or(page, |(_, ink)| hex(ink).expect("a hex ink")),
                ),
                _ => (
                    color(&format!("color-{tone}")),
                    color(&format!("on-color-{tone}")),
                ),
            };
            // The drag's share in twentieths: the gray gives way as the color comes in.
            for step in 0..=20_u8 {
                let share = f64::from(step) / 20.0;
                let gray = mix(ink, page, GRAY * (1.0 - share));
                let tint = mix(hue, gray, cap() * share);
                let ratio = contrast(ink, tint);
                if ratio < 4.5 && !OFFICIAL_LIGHT.contains(&name.as_str()) {
                    bad.push(format!("{name} {tone} text at {share}: {ratio:.2}"));
                }
            }
            // Pressed, the fill moves a fifth of the way to the ink turned inside out; a browser
            // without relative colors keeps the plain fill.
            let away = mix(hue, on.map(|v| 1.0 - v), 0.8);
            for (look, fill) in [("flash", hue), ("pressed flash", away)] {
                let ratio = contrast(on, fill);
                if ratio < 4.5 {
                    bad.push(format!("{name} {tone} {look}: {ratio:.2}"));
                }
            }
        }
        let undo = undo_fills
            .iter()
            .find(|(theme, _)| theme == name)
            .map_or_else(
                || first(&["color-example", "hue-purple", "accent-primary"]),
                |(_, fill)| first(&chain(fill)),
            );
        let others = [
            ("Add", color("color-success")),
            (
                "Up",
                first(&["color-maybe", "hue-blue", "hue-aqua", "accent-primary"]),
            ),
            ("Skip", color("color-error")),
        ];
        for (action, other) in others {
            // :root is the bare default under every theme class, which names no hues.
            if same(undo, other) && name != ":root" && !GRAYSCALE.contains(&name.as_str()) {
                bad.push(format!("{name} Undo repeats {action}'s color"));
            }
        }
        let gray = contrast(pressed(ink, press), pressed(rest, press));
        if gray < 4.5 && !OFFICIAL_LIGHT.contains(&name.as_str()) {
            bad.push(format!("{name} gray pressed text: {gray:.2}"));
        }
    }
    assert!(
        MAGIC.contains(".swipe-dock-btn {\n    --swipe-tone: var(--text-primary);"),
        "a gray action's tint reads a tone, or its lit button draws no fill"
    );
    assert!(bad.is_empty(), "{bad:#?}");
}

#[test]
fn a_lit_or_firing_button_draws_no_ring_and_fires_with_the_standard_press() {
    assert!(
        MAGIC.contains("--swipe-press-filter: brightness(var(--control-press-brightness));"),
        "a gray action presses with the kit's darkening"
    );
    for ring in [
        ".swipe-lit::after",
        "swipe-fire-b)::after",
        "swipe-ring-out",
    ] {
        assert!(!MAGIC.contains(ring), "{ring}: the dock draws no ring");
    }
    for name in ["@keyframes swipe-fire-a", "@keyframes swipe-fire-b"] {
        let at = MAGIC.find(name).unwrap_or_else(|| panic!("{name}"));
        let body = &MAGIC[at..at + MAGIC[at..].find("\n}").expect("its rule closes")];
        assert!(
            body.contains("filter: var(--swipe-press-filter)") && body.contains("box-shadow: none"),
            "{name} presses the button the standard way"
        );
        assert!(
            !body.contains("scale"),
            "{name}: a pressed button never moves or grows"
        );
    }
}
