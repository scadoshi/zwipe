# Theme Guidelines

Rules for the CSS theme system. Follow these when adding or modifying themes.

---

## Variable System

Every theme defines exactly 19 CSS variables:

| Variable | Purpose |
|----------|---------|
| `--bg-primary` | Main background |
| `--bg-overlay` | Semi-transparent overlay (modals, dialogs) |
| `--text-primary` | Main text |
| `--text-muted` | Secondary/dimmed text |
| `--text-subtle` | Tertiary text (between primary and muted) |
| `--border-primary` | Standard borders (buttons, inputs, chips) |
| `--border-secondary` | Darkest borders (dividers, deep separators) |
| `--border-muted` | Subtle borders (between primary and secondary) |
| `--color-error` | Error/destructive status |
| `--color-success` | Positive/success status |
| `--color-warning` | Warning/caution status |
| `--border-error` | Error border |
| `--border-success` | Success border |
| `--border-warning` | Warning border |
| `--accent-primary` | Primary accent (interactive/selected states) |
| `--accent-secondary` | Secondary accent (contrasting personality color) |
| `--accent-tertiary` | Tertiary accent |
| `--shadow-sm` | Small elevation shadow |
| `--shadow-md` | Medium elevation shadow |

---

## Contrast Ratio Targets

All dark themes must hit these contrast ratios against `--bg-primary`. Ranges are wide enough to accept each theme's canonical foreground while still satisfying WCAG AAA (7.0x) for primary text and AA (4.5x) for muted/subtle. Aspirational target shown for reference.

| Variable | Aspirational | Acceptable Range | Floor |
|----------|--------------|-----------------|-------|
| `--text-primary` | **11.0x** | 7.0 -- 14.0x | WCAG AAA |
| `--text-muted` | **5.2x** | 4.5 -- 5.4x | WCAG AA |
| `--text-subtle` | **7.0x** | 6.0 -- 7.5x | between AA and AAA |
| `--border-primary` | **2.3x** | 2.1 -- 2.5x | aesthetic |
| `--border-secondary` | **1.2x** | 1.1 -- 1.35x | 1.2x, on the far side of the background |
| `--border-muted` | **1.6x** | 1.4 -- 1.8x | aesthetic |

`--border-secondary` outlines the panels, rows and group headers, so its floor is about legibility, not taste: at least 1.2x against `--bg-primary`, and lighter than the background on a dark theme (darker on a light one). A soft border darker than its page, or at 1.1x, leaves a 1px edge that doesn't read even on a whole pixel and vanishes into the page's tile grid. Material dark sits at #333333 on #212121 (1.27x) and Matte Black dark at #252525 on #121212 (1.22x) for that reason. Kanagawa Dragon dark (1.21x) and Gruvbox dark (1.27x) mark the band that reads. Keep it below `--border-primary` so the strong border stays the stronger one.

Accent contrast varies by theme personality (4x -- 13x range across themes). No strict target, but accents should be legible as text.

Light themes invert the relationship (dark text on light background) but follow the same ratio targets. Prefer each theme's canonical foreground when it lands in band; do not brighten or darken beyond canonical just to hit the aspirational midpoint.

### Shadow conventions

- Dark themes: `rgba(0, 0, 0, 0.3)` for sm, `rgba(0, 0, 0, 0.5)` for md
- Light themes: `rgba(0, 0, 0, 0.1)` for sm, `rgba(0, 0, 0, 0.15)` for md

---

## How to Add a New Theme

1. **Pick your base palette** -- start with the source theme's canonical colors (e.g., Catppuccin Mocha bg `#1e1e2e`, text `#cdd6f4`).

2. **Derive text/border values at target ratios.** Use the contrast formula to find colors that match the theme's hue/tone while hitting the targets above. Scale brightness using HSV while preserving hue and saturation.

3. **Choose 3 accents** that express the theme's personality. These have the most creative freedom.

4. **Add both dark and light variants** as `.theme-{name}-dark` and `.theme-{name}-light` classes in orangui's `assets/themes.css` (the [orangui](https://github.com/scadoshi/orangui) repo).

5. **Register in `ALLOWED_THEMES`** in `zwipe-core/src/domain/user/models/settings.rs`.

6. **Verify contrast** by running the calculation script (see below).

### Contrast verification script

```python
def luminance(hex_color):
    hex_color = hex_color.lstrip('#')
    r, g, b = [int(hex_color[i:i+2], 16)/255.0 for i in (0, 2, 4)]
    def linearize(c):
        return c/12.92 if c <= 0.04045 else ((c+0.055)/1.055)**2.4
    return 0.2126*linearize(r) + 0.7152*linearize(g) + 0.0722*linearize(b)

def contrast(c1, c2):
    l1, l2 = luminance(c1), luminance(c2)
    if l1 < l2: l1, l2 = l2, l1
    return (l1 + 0.05) / (l2 + 0.05)

bg = '#YOUR_BG'
pairs = {
    'text-primary': '#YOUR_TP',
    'text-muted': '#YOUR_TM',
    'text-subtle': '#YOUR_TS',
    'border-primary': '#YOUR_BP',
    'border-secondary': '#YOUR_BS',
    'border-muted': '#YOUR_BM',
}
for name, color in pairs.items():
    print(f'{name}: {contrast(bg, color):.2f}x')
```

---

## File Locations

| File | Role |
|------|------|
| `assets/themes.css` in orangui | Single source of truth for all theme CSS variables |
| `src/lib.rs` in orangui | `THEMES_CSS` / `COMPONENTS_CSS`: the CSS files `include_str!`'d as string constants, re-exported by `components` |
| `zwipe-core/src/domain/user/models/theme.rs` | `ThemeConfig` (default theme + css class) |
| `zwipe-core/src/domain/user/models/settings.rs` | `ALLOWED_THEMES` registry + `UserSettings` default |
| `src/theme_picker.rs` in orangui | `ThemePicker`; labels come from `display_theme_name(slug)` in `zwipe-core/src/domain/user/models/settings.rs`, which capitalizes hyphen-split words; special-cases (`rose-pine` → "Rosé Pine", `vscode` → "VS Code", etc.) go there, not in the slug |

**How the CSS reaches the apps:** neither build.rs copies it. `zwiper/build.rs` only bakes `.env` values into the binary, and `zite/build.rs` only writes `public/sitemap.xml`. The crate exports both stylesheets as `&'static str` constants (`include_str!`), and each app inlines them with `document::Style` at the top of its root component: `zwiper/src/bin/zwiper.rs:124` and `zite/src/main.rs:209`. Cascade order matters: `THEMES_CSS` first, then `COMPONENTS_CSS`, then the app's own stylesheet.

Edit orangui's `assets/themes.css` only; this repo carries no copy of it.

`zwiper/src/lib/inbound/screens/config/settings.rs` imports the same `display_theme_name` from zwipe-core, so one override covers every surface.

For text/casing/font rules across the app see `context/development/ui_text_conventions.md`.
