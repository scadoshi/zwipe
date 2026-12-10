# Theme Guidelines

Theme CSS lives in orangui's `assets/themes.css`, and its tests check that every theme defines every token. This repo keeps no copy. A new theme also goes in `ALLOWED_THEMES` in `zwipe-core/src/domain/user/models/settings.rs`; the theme-list tests fail until it does.

- Start from the source theme's canonical colors. Don't brighten or darken them just to hit a target.
- Text: `--text-primary` at 7:1 against `--bg-primary` where the canonical palette allows it, `--text-muted` and `--text-subtle` at 4.5:1 or better.
- `--border-secondary` outlines panels and rows, so it needs at least 1.2:1 against the background, on the far side of it (lighter on dark themes, darker on light ones), and it stays weaker than `--border-primary`. Below that the 1px edge vanishes into the page.
- Pick three accents that carry the theme's personality; they only need to read as text.
- Display names come from `display_theme_name`; special cases like "Rosé Pine" go there, not in the slug.
