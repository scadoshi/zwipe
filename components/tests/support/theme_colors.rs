//! Every theme's colors and the contrast between two of them, read from the stylesheets as text,
//! for the checks that hold an ink to 4.5:1 in every theme.

const THEMES: &str = components::THEMES_CSS;
const MAGIC: &str = include_str!("../../assets/magic.css");

/// A theme block: its selector and its colors by variable.
pub(crate) type Block = (String, Vec<(String, [f64; 3])>);

/// Every theme's block, and the `:root` default's.
pub(crate) fn blocks() -> Vec<Block> {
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

/// A six-figure hex color, each channel 0 to 1.
pub(crate) fn hex(value: &str) -> Option<[f64; 3]> {
    let digits = value.strip_prefix('#').filter(|d| d.len() == 6)?;
    let channel = |at: usize| u8::from_str_radix(&digits[at..at + 2], 16).ok();
    Some([channel(0)?, channel(2)?, channel(4)?].map(|c| f64::from(c) / 255.0))
}

/// `a` over `b` at `share_of_a`, as `color-mix(in srgb, ..)` mixes them.
pub(crate) fn mix(a: [f64; 3], b: [f64; 3], share_of_a: f64) -> [f64; 3] {
    [0, 1, 2].map(|i| a[i] * share_of_a + b[i] * (1.0 - share_of_a))
}

/// The WCAG contrast of two colors.
pub(crate) fn contrast(a: [f64; 3], b: [f64; 3]) -> f64 {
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

/// The themes the stylesheet sets `prop` for, with the value it sets.
pub(crate) fn theme_overrides(prop: &str) -> Vec<(String, String)> {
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
