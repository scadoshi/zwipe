//! What a shared deck's preview image shows, and the SVG that draws it.
//!
//! The image is 1200x630 and drawn the way the app draws a page: the theme's
//! page color edge to edge, with no backdrop, panel, outline or rule. With
//! command zone art, the art stands on the left as squircle crops. Beside it
//! the deck reads like a row of the app's deck list: the name, then the color
//! pips and the deck's facts as flat read-only chips. Under them sit the deck's
//! at-a-glance stats as the deck Profile draws them: the average mana value
//! over the mana curve, the type chart beside it, and the colors bar. A bottom
//! line holds the art credit and the brand. Every number
//! comes from the same zwipe-core functions the share page uses, so the image
//! never disagrees with the page.

use std::fmt::Write;
use std::mem;

use zwipe_core::domain::card::Card;
use zwipe_core::domain::card::scryfall_data::colors::Color;
use zwipe_core::domain::deck::deck_tag::deck_tag_label;
use zwipe_core::http::contracts::deck::HttpSharedDeck;

use super::palette::{Palette, hex_rgb, mix, rgb_hex};

/// The image's width in pixels, the size every link unfurler shows cleanly.
pub const WIDTH: u32 = 1200;

/// The image's height in pixels.
pub const HEIGHT: u32 = 630;

/// The space between the image's edges and everything drawn on it.
const MARGIN: i64 = 60;

/// The art's width at the image's left, when the deck has command zone art.
const ART_W: i64 = 360;

/// The space between the art and the text beside it.
const ART_GAP: i64 = 56;

/// The space between two stacked crops.
const ART_STACK_GAP: i64 = 12;

/// The art's corner, the card art's squircle.
const ART_R: i64 = 20;

/// The name's size.
const NAME_SIZE: i64 = 44;

/// The space between the name's baselines when it wraps.
const NAME_LEADING: i64 = 54;

/// The space between the name's last baseline and the first row of chips.
const NAME_GAP: i64 = 24;

/// A chip's height, which the pips match.
const CHIP_H: i64 = 36;

/// A chip's corner: the app's squircle token, 14 at 36 tall, scaled to the
/// chip.
const CHIP_R: i64 = CHIP_H * 14 / 36;

/// A chip's text size.
const CHIP_SIZE: i64 = 20;

/// The space between a chip's edge and its text.
const CHIP_PAD: i64 = 14;

/// The space between chips on a row.
const CHIP_GAP: i64 = 10;

/// The space between rows of chips.
const ROW_GAP: i64 = 10;

/// A chip's baseline below its top.
const CHIP_BASELINE: i64 = 25;

/// How much of a tone a chip's fill takes over the page color, the app's
/// read-only chip tint.
const CHIP_TINT: f64 = 0.12;

/// `JetBrains Mono`'s advance width as a share of its size: every character
/// is 600 of the font's 1000 units wide.
const ADVANCE: f64 = 0.6;

/// The text family, embedded from `assets/share_preview`.
const TEXT_FONT: &str = "JetBrains Mono";

/// The pip glyphs' family, embedded from `assets/share_preview`.
const MANA_FONT: &str = "Mana";

/// The most command zone cards drawn as art.
const MAX_ART: usize = 2;

/// How far a squircle corner's handles reach along its edges, as a share of
/// the radius: 0.91 puts the curve's middle where CSS `corner-shape: squircle`
/// draws it, against 0.55 for a circle's arc.
const SQUIRCLE_HANDLE: f64 = 0.91;

/// One command zone card's art.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Art {
    /// The card's art crop on Scryfall's image host.
    pub url: String,
    /// The artist, credited on the bottom line.
    pub artist: Option<String>,
}

/// A chip's color, by the job it does in the app's deck list.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Tone {
    /// A plain fact: the card count, the format, the power level and the deck
    /// tags. Flat gray in the text color.
    Plain,
    /// The command zone's cards, in the command zone's color.
    Command,
    /// The price, in the money color.
    Money,
}

/// One chip: a label drawn as the deck list's read-only chip in a tone.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tag {
    /// The text.
    pub label: String,
    /// The color.
    pub tone: Tone,
}

impl Tag {
    fn new(label: impl Into<String>, tone: Tone) -> Self {
        Self {
            label: label.into(),
            tone,
        }
    }
}

/// What the preview shows, read off a shared deck.
#[derive(Debug, Clone, PartialEq)]
pub struct Preview {
    /// The deck's name.
    pub name: String,
    /// The deck's colors in WUBRG order; empty is colorless.
    pub colors: Vec<Color>,
    /// The chips after the pips: the card count, the format, the power level,
    /// the price, each command zone card and the deck tags. The price is left
    /// out when no card has one.
    pub tags: Vec<Tag>,
    /// Main board cards per mana value, 0 to 5 and 6+, lands left out.
    pub curve: [usize; 7],
    /// The average mana value of the main board's nonland cards, as the deck
    /// Profile shows it; 0 with none.
    pub avg_mana_value: f64,
    /// The type chart's rows, `(label, count)`, the most common first, at
    /// most `MAX_TYPES` of them.
    pub types: Vec<(&'static str, usize)>,
    /// Cards per color in WUBRG order, then the colorless cards, as the
    /// Playstyle colors bar splits them.
    pub color_share: ([usize; 5], usize),
    /// Up to two command zone cards' art: the commander, then its partner,
    /// background or signature spell.
    pub art: Vec<Art>,
}

impl Preview {
    /// The preview of `deck`.
    #[must_use]
    pub fn of(deck: &HttpSharedDeck) -> Self {
        let zone = deck.zone_cards();
        let mut tags = vec![Tag::new(cards_label(deck.card_count()), Tone::Plain)];
        if let Some(format) = deck.format {
            tags.push(Tag::new(format.display_name(), Tone::Plain));
        }
        if let Some(power) = deck.power_level {
            tags.push(Tag::new(power.display_name(), Tone::Plain));
        }
        let price = deck.price();
        if price > 0.0 {
            tags.push(Tag::new(deck.currency().format_amount(price), Tone::Money));
        }
        tags.extend(
            zone.iter()
                .map(|card| Tag::new(card.scryfall_data.name.as_str(), Tone::Command)),
        );
        tags.extend(
            deck.tags
                .iter()
                .map(|slug| Tag::new(deck_tag_label(slug), Tone::Plain)),
        );
        let metrics = deck.metrics();
        let mut types: Vec<(&'static str, usize)> = metrics
            .type_bars()
            .into_iter()
            .map(|(label, count, _)| (label, count))
            .collect();
        types.sort_by_key(|(_, count)| std::cmp::Reverse(*count));
        types.truncate(MAX_TYPES);
        Self {
            name: deck.name.clone(),
            colors: deck.colors(),
            tags,
            curve: metrics.mana_curve_bars().map(|(count, _)| count),
            avg_mana_value: metrics.avg_cmc,
            types,
            color_share: metrics.color_buckets(),
            art: zone.into_iter().filter_map(art).take(MAX_ART).collect(),
        }
    }
}

/// "1 card" or "N cards", as the deck list words its count.
fn cards_label(count: i64) -> String {
    if count == 1 {
        "1 card".to_owned()
    } else {
        format!("{count} cards")
    }
}

/// `card`'s art, when it has an art crop.
fn art(card: &Card) -> Option<Art> {
    let data = &card.scryfall_data;
    let url = data.art_crop_url()?.to_owned();
    let face_artist = data
        .card_faces
        .as_ref()
        .and_then(|faces| faces.first())
        .and_then(|face| face.artist.clone());
    Some(Art {
        url,
        artist: data.artist.clone().or(face_artist),
    })
}

/// The SVG for `preview` in `palette`. `drawn` is the art that loaded, in
/// order; the SVG refers to each by `href="art{i}"`, which the renderer
/// resolves to its bytes. Without art the text takes the full width.
#[must_use]
pub fn svg(preview: &Preview, palette: &Palette, drawn: &[&Art]) -> String {
    let mut out = String::with_capacity(16 * 1024);
    let (w, h) = (i64::from(WIDTH), i64::from(HEIGHT));
    let _ = write!(
        out,
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}" viewBox="0 0 {w} {h}">"#
    );
    let _ = write!(
        out,
        r#"<rect width="{w}" height="{h}" fill="{}"/>"#,
        palette.bg
    );

    let x0 = if drawn.is_empty() {
        MARGIN
    } else {
        draw_art(&mut out, drawn);
        MARGIN.saturating_add(ART_W).saturating_add(ART_GAP)
    };
    let right = w.saturating_sub(MARGIN);
    let text_w = right.saturating_sub(x0);
    let bottom_top = h.saturating_sub(MARGIN).saturating_sub(CHIP_H);

    let mut y = MARGIN;
    for (i, line) in wrap(&preview.name, text_w, NAME_SIZE, 2).iter().enumerate() {
        y = y.saturating_add(if i == 0 { 34 } else { NAME_LEADING });
        text(&mut out, x0, y, NAME_SIZE, 700, &palette.text, line);
    }

    let has_stats = preview.curve.iter().any(|count| *count > 0) || !preview.types.is_empty();
    let colors_top = bottom_top
        .saturating_sub(STATS_GAP)
        .saturating_sub(COLORS_H);
    let charts_base = colors_top.saturating_sub(STATS_GAP);
    let charts_top = charts_base.saturating_sub(CHARTS_H);
    let area = Area {
        left: x0,
        top: y.saturating_add(NAME_GAP),
        right,
        floor: if has_stats {
            charts_top.saturating_sub(CHIPS_GAP)
        } else {
            bottom_top.saturating_sub(STATS_GAP)
        },
    };
    draw_tags(&mut out, palette, &area, &preview.colors, &preview.tags);
    if has_stats {
        let curve_w = draw_curve(
            &mut out,
            palette,
            x0,
            text_w,
            charts_top,
            charts_base,
            preview,
        );
        let types_left = x0.saturating_add(curve_w).saturating_add(CHARTS_GAP);
        draw_types(
            &mut out,
            palette,
            types_left,
            right,
            charts_top,
            &preview.types,
        );
        draw_colors(
            &mut out,
            palette,
            x0,
            text_w,
            colors_top,
            preview.color_share,
        );
    }
    draw_bottom(&mut out, palette, x0, right, bottom_top, drawn);
    out.push_str("</svg>");
    out
}

/// The path of a `width` by `height` box at (`x`, `y`) with squircle corners
/// of `radius`, the shape CSS `corner-shape: squircle` gives the app's
/// controls. The radius is held to half the shorter side.
fn squircle(x: i64, y: i64, width: i64, height: i64, radius: i64) -> String {
    let radius = f64_of(radius.min(width / 2).min(height / 2).max(0));
    let (left, top) = (f64_of(x), f64_of(y));
    let (right, bottom) = (left + f64_of(width), top + f64_of(height));
    let cut = radius * (1.0 - SQUIRCLE_HANDLE);
    format!(
        "M{:.2} {top:.2}H{:.2}C{:.2} {top:.2} {right:.2} {:.2} {right:.2} {:.2}V{:.2}C{right:.2} {:.2} {:.2} {bottom:.2} {:.2} {bottom:.2}H{:.2}C{:.2} {bottom:.2} {left:.2} {:.2} {left:.2} {:.2}V{:.2}C{left:.2} {:.2} {:.2} {top:.2} {:.2} {top:.2}Z",
        left + radius,
        right - radius,
        right - cut,
        top + cut,
        top + radius,
        bottom - radius,
        bottom - cut,
        right - cut,
        right - radius,
        left + radius,
        left + cut,
        bottom - cut,
        bottom - radius,
        top + radius,
        top + cut,
        left + cut,
        left + radius,
    )
}

/// The art on the image's left: one crop, or two stacked with a gap, each
/// cropped to fill its box and clipped to the squircle.
fn draw_art(out: &mut String, drawn: &[&Art]) {
    let count = i64::try_from(drawn.len()).unwrap_or(1).max(1);
    let height = i64::from(HEIGHT).saturating_sub(MARGIN.saturating_mul(2));
    let gaps = ART_STACK_GAP.saturating_mul(count.saturating_sub(1));
    let each = height
        .saturating_sub(gaps)
        .checked_div(count)
        .unwrap_or(height);
    for (i, _) in drawn.iter().enumerate() {
        let step = each.saturating_add(ART_STACK_GAP);
        let top = MARGIN.saturating_add(step.saturating_mul(i64::try_from(i).unwrap_or(0)));
        let _ = write!(
            out,
            r#"<clipPath id="art-clip{i}"><path d="{}"/></clipPath><image href="art{i}" x="{MARGIN}" y="{top}" width="{ART_W}" height="{each}" preserveAspectRatio="xMidYMid slice" clip-path="url(#art-clip{i})"/>"#,
            squircle(MARGIN, top, ART_W, each, ART_R)
        );
    }
}

/// The box the pips and chips flow in: rows start at `left` and `top`, wrap
/// at `right`, and stop above `floor`.
#[derive(Debug, Clone, Copy)]
struct Area {
    left: i64,
    top: i64,
    right: i64,
    floor: i64,
}

/// The pips, then the chips, flowing in rows across `area` like the deck
/// list's chip row. When the rows run out, a "+N" counts the chips left.
fn draw_tags(out: &mut String, palette: &Palette, area: &Area, colors: &[Color], tags: &[Tag]) {
    let mut row = area.top;
    let mut x = draw_pips(out, palette, area.left, row, colors);
    let width = area.right.saturating_sub(area.left);
    let last_row = |row: i64| {
        row.saturating_add(CHIP_H)
            .saturating_add(ROW_GAP)
            .saturating_add(CHIP_H)
            > area.floor
    };
    for (i, tag) in tags.iter().enumerate() {
        let label = fit(&tag.label, width.saturating_sub(CHIP_PAD * 2), CHIP_SIZE);
        let chip_w = text_width(&label, CHIP_SIZE).saturating_add(CHIP_PAD * 2);
        let after = tags.len().saturating_sub(i).saturating_sub(1);
        let more_w = text_width(&format!("+{after}"), CHIP_SIZE).saturating_add(CHIP_GAP);
        let needs = |row: i64| {
            if last_row(row) && after > 0 {
                chip_w.saturating_add(more_w)
            } else {
                chip_w
            }
        };
        if x > area.left && x.saturating_add(needs(row)) > area.right && !last_row(row) {
            row = row.saturating_add(CHIP_H).saturating_add(ROW_GAP);
            x = area.left;
        }
        if x.saturating_add(needs(row)) > area.right {
            let rest = tags.len().saturating_sub(i);
            let baseline = row.saturating_add(CHIP_BASELINE);
            let more = format!("+{rest}");
            text(out, x, baseline, CHIP_SIZE, 400, &palette.ink.muted, &more);
            return;
        }
        chip(out, palette, x, row, &label, tag.tone);
        x = x.saturating_add(chip_w).saturating_add(CHIP_GAP);
    }
}

/// A tone's fill and ink: the tone tinted over the page color, under its ink.
/// A plain chip is the text color's gray tint under the text color.
fn tone_colors(palette: &Palette, tone: Tone) -> (String, &str) {
    let (color, ink) = match tone {
        Tone::Plain => (&palette.text, &palette.text),
        Tone::Command => (&palette.command, &palette.ink.command),
        Tone::Money => (&palette.money, &palette.ink.money),
    };
    let fill = mix(&palette.bg, color, CHIP_TINT).unwrap_or_else(|| palette.bg.clone());
    (fill, ink.as_str())
}

/// One chip as the deck list's read-only chip: its tone's ink on its tint,
/// with no edge and no shadow.
fn chip(out: &mut String, palette: &Palette, x: i64, top: i64, label: &str, tone: Tone) {
    let (fill, ink) = tone_colors(palette, tone);
    let chip_w = text_width(label, CHIP_SIZE).saturating_add(CHIP_PAD * 2);
    let _ = write!(
        out,
        r#"<path d="{}" fill="{fill}"/>"#,
        squircle(x, top, chip_w, CHIP_H, CHIP_R)
    );
    text(
        out,
        x.saturating_add(CHIP_PAD),
        top.saturating_add(CHIP_BASELINE),
        CHIP_SIZE,
        400,
        ink,
        label,
    );
}

/// The space between pips.
const PIP_GAP: i64 = 6;

/// The deck's colors as the app draws its pips, at a chip's height: a
/// squircle in the theme's mana color, its fill alone, the glyph inked with
/// that color darkened. A colorless deck shows the colorless pip. Returns
/// where the next chip starts.
fn draw_pips(out: &mut String, palette: &Palette, x0: i64, top: i64, colors: &[Color]) -> i64 {
    let pips: Vec<(&str, char)> = if colors.is_empty() {
        vec![(COLORLESS_FILL, COLORLESS_GLYPH)]
    } else {
        colors
            .iter()
            .map(|c| {
                let (i, glyph) = mana_glyph(*c);
                (
                    palette.mana.get(i).map_or(COLORLESS_FILL, String::as_str),
                    glyph,
                )
            })
            .collect()
    };
    let mut x = x0;
    for (fill, glyph) in pips {
        let ink = if fill == COLORLESS_FILL {
            COLORLESS_INK.to_owned()
        } else {
            pip_ink(fill)
        };
        let _ = write!(
            out,
            r#"<path d="{}" fill="{fill}"/>"#,
            squircle(x, top, CHIP_H, CHIP_H, CHIP_R)
        );
        let _ = write!(
            out,
            r#"<text x="{}" y="{}" font-family="{MANA_FONT}" font-size="24" fill="{ink}" text-anchor="middle">{glyph}</text>"#,
            x.saturating_add(CHIP_H / 2),
            top.saturating_add(27)
        );
        x = x.saturating_add(CHIP_H).saturating_add(PIP_GAP);
    }
    x.saturating_sub(PIP_GAP).saturating_add(CHIP_GAP)
}

/// `color`'s place in WUBRG order and its pip glyph in the Mana font.
fn mana_glyph(color: Color) -> (usize, char) {
    match color {
        Color::White => (0, '\u{e600}'),
        Color::Blue => (1, '\u{e601}'),
        Color::Black => (2, '\u{e602}'),
        Color::Red => (3, '\u{e603}'),
        Color::Green => (4, '\u{e604}'),
    }
}

/// The colorless pip's glyph in the Mana font.
const COLORLESS_GLYPH: char = '\u{e904}';

/// The colorless pip's fill, mana-font's own.
const COLORLESS_FILL: &str = "#beb9b2";

/// The colorless pip's ink, the app's.
const COLORLESS_INK: &str = "#393835";

/// The Image icon, Lucide's `image` drawn as one path in a 24-unit box: the art credit's mark, as
/// the app's artist chip draws it (`components::IMAGE_ICON`).
const IMAGE_ICON: &str = "M5 3h14a2 2 0 0 1 2 2v14a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2zM9 7a2 2 0 1 0 0 4 2 2 0 1 0 0-4zM21 15l-3.086-3.086a2 2 0 0 0-2.828 0L6 21";

/// The icon's size in the art credit's chip.
const ICON_SIZE: i64 = 22;

/// The space between the icon and the artist's name.
const ICON_GAP: i64 = 8;

/// The art credit as a plain read-only chip holding the Image icon and
/// `names`, cut to fit `room` pixels.
fn artist_chip(out: &mut String, palette: &Palette, x: i64, top: i64, names: &str, room: i64) {
    let lead = ICON_SIZE.saturating_add(ICON_GAP);
    let names = fit(
        names,
        room.saturating_sub(CHIP_PAD * 2).saturating_sub(lead),
        CHIP_SIZE,
    );
    let (fill, ink) = tone_colors(palette, Tone::Plain);
    let chip_w = text_width(&names, CHIP_SIZE)
        .saturating_add(lead)
        .saturating_add(CHIP_PAD * 2);
    let _ = write!(
        out,
        r#"<path d="{}" fill="{fill}"/>"#,
        squircle(x, top, chip_w, CHIP_H, CHIP_R)
    );
    let icon_x = x.saturating_add(CHIP_PAD);
    let icon_y = top.saturating_add(CHIP_H.saturating_sub(ICON_SIZE) / 2);
    let scale = f64_of(ICON_SIZE) / 24.0;
    let _ = write!(
        out,
        r#"<path d="{IMAGE_ICON}" transform="translate({icon_x} {icon_y}) scale({scale:.4})" fill="none" stroke="{ink}" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/>"#
    );
    text(
        out,
        icon_x.saturating_add(lead),
        top.saturating_add(CHIP_BASELINE),
        CHIP_SIZE,
        400,
        ink,
        &names,
    );
}

/// The bottom line, a chip's height starting at `top`: the brand on the right
/// in the logo color (the text color on a dark theme, the accent on a light
/// one), and the art credit chip with the artists of the art drawn from `x0`.
fn draw_bottom(out: &mut String, palette: &Palette, x0: i64, right: i64, top: i64, drawn: &[&Art]) {
    const BRAND: &str = "zwipe.net";
    const BRAND_SIZE: i64 = 28;
    let logo = if palette.light {
        &palette.accent
    } else {
        &palette.text
    };
    let _ = write!(
        out,
        r#"<text x="{right}" y="{}" font-family="{TEXT_FONT}" font-size="{BRAND_SIZE}" font-weight="700" fill="{logo}" text-anchor="end">{BRAND}</text>"#,
        top.saturating_add(CHIP_BASELINE).saturating_add(2),
    );
    let artists: Vec<&str> = drawn.iter().filter_map(|a| a.artist.as_deref()).collect();
    if artists.is_empty() {
        return;
    }
    let brand_w = text_width(BRAND, BRAND_SIZE);
    let room = right
        .saturating_sub(brand_w)
        .saturating_sub(24)
        .saturating_sub(x0);
    artist_chip(out, palette, x0, top, &artists.join(" and "), room);
}

/// The space between the chips and the stats, between the stats' rows, and
/// between the stats and the bottom line.
const STATS_GAP: i64 = 24;

/// The space between the last row of chips and the charts.
const CHIPS_GAP: i64 = 16;

/// The charts' height: the average's line, the curve and its labels, or the
/// type chart's rows.
const CHARTS_H: i64 = TYPE_ROW * 6;

/// The space between the mana curve and the type chart.
const CHARTS_GAP: i64 = 48;

/// The colors bar's height.
const COLORS_H: i64 = 30;

/// The space between the colors bar's segments, the app's 2px at the
/// image's scale.
const COLORS_GAP: i64 = 3;

/// The narrowest a colors bar segment gets, so a small share still shows.
const COLORS_MIN_W: i64 = 6;

/// The curve's and the type chart's small text size.
const STAT_SIZE: i64 = 16;

/// The space between curve bars.
const BAR_GAP: i64 = 10;

/// A curve bar's width when the text has the image's full width.
const BAR_W_WIDE: i64 = 44;

/// A curve bar's width beside art.
const BAR_W: i64 = 30;

/// The space the curve's labels take under the bars.
const CURVE_LABELS_H: i64 = 24;

/// The space the average's line takes over the bars.
const CURVE_AVG_H: i64 = 28;

/// The most type chart rows, the app's long-chart cut.
const MAX_TYPES: usize = 6;

/// One type chart row's height, its bar and the gap under it.
const TYPE_ROW: i64 = 22;

/// A type chart bar's height.
const TYPE_BAR_H: i64 = 12;

/// A type chart bar's corner, the app's `--bar-radius` at the image's
/// scale.
const TYPE_BAR_R: i64 = 4;

/// A type chart label's width: "Planeswalker" and a space.
const TYPE_LABEL_CHARS: i64 = 13;

/// The average mana value over the curve, then seven bars, 0 to 6+, from
/// `left` between `top` and `base`, each as tall as its share of the tallest,
/// standing free with no baseline. Returns the curve's width.
fn draw_curve(
    out: &mut String,
    palette: &Palette,
    left: i64,
    width: i64,
    top: i64,
    base: i64,
    preview: &Preview,
) -> i64 {
    let bar_w = if width >= 900 { BAR_W_WIDE } else { BAR_W };
    let curve_w = bar_w.saturating_mul(7).saturating_add(BAR_GAP * 6);
    let average = format!("Average mana value {:.1}", preview.avg_mana_value);
    text(
        out,
        left,
        top.saturating_add(STAT_SIZE),
        STAT_SIZE,
        400,
        &palette.muted,
        &average,
    );
    let tallest = preview.curve.iter().copied().max().unwrap_or(0);
    let tallest = i64::try_from(tallest).unwrap_or(i64::MAX);
    let floor = base.saturating_sub(CURVE_LABELS_H);
    let max_h = floor.saturating_sub(top).saturating_sub(CURVE_AVG_H);
    let bar_r = bar_w.saturating_mul(14) / 36;
    for (i, count) in preview.curve.iter().enumerate() {
        let i64_i = i64::try_from(i).unwrap_or(0);
        let x = left.saturating_add(i64_i.saturating_mul(bar_w.saturating_add(BAR_GAP)));
        let count = i64::try_from(*count).unwrap_or(i64::MAX);
        let bar = max_h
            .saturating_mul(count)
            .checked_div(tallest)
            .unwrap_or(0)
            .max(if count > 0 { 4 } else { 0 });
        if bar > 0 {
            let _ = write!(
                out,
                r#"<path d="{}" fill="{}"/>"#,
                squircle(x, floor.saturating_sub(bar), bar_w, bar, bar_r),
                palette.accent
            );
        }
        let label = if i == 6 {
            "6+".to_owned()
        } else {
            i.to_string()
        };
        let _ = write!(
            out,
            r#"<text x="{}" y="{base}" font-family="{TEXT_FONT}" font-size="{STAT_SIZE}" fill="{}" text-anchor="middle">{label}</text>"#,
            x.saturating_add(bar_w / 2),
            palette.muted
        );
    }
    curve_w
}

/// The type chart as the deck Profile draws it: per row the type's name, a
/// track with the bar over it as long as the type's share of the most
/// common, and the count, from `left` to `right` starting at `top`.
fn draw_types(
    out: &mut String,
    palette: &Palette,
    left: i64,
    right: i64,
    top: i64,
    types: &[(&'static str, usize)],
) {
    let most = types.iter().map(|(_, count)| *count).max().unwrap_or(0);
    let most = i64::try_from(most).unwrap_or(i64::MAX);
    let count_w = text_width("000", STAT_SIZE);
    let track_left = left.saturating_add(text_width(
        &" ".repeat(usize::try_from(TYPE_LABEL_CHARS).unwrap_or(0)),
        STAT_SIZE,
    ));
    let track_w = right
        .saturating_sub(count_w)
        .saturating_sub(12)
        .saturating_sub(track_left);
    let fill = mix(&palette.bg, &palette.text, 0.65).unwrap_or_else(|| palette.text.clone());
    for (i, (label, count)) in types.iter().enumerate() {
        let row = top.saturating_add(TYPE_ROW.saturating_mul(i64::try_from(i).unwrap_or(0)));
        let baseline = row.saturating_add(STAT_SIZE);
        let bar_top = baseline.saturating_sub(TYPE_BAR_H).saturating_add(1);
        text(out, left, baseline, STAT_SIZE, 400, &palette.text, label);
        let _ = write!(
            out,
            r#"<path d="{}" fill="{}"/>"#,
            squircle(track_left, bar_top, track_w, TYPE_BAR_H, TYPE_BAR_R),
            palette.border_soft
        );
        let count = i64::try_from(*count).unwrap_or(i64::MAX);
        let bar = track_w
            .saturating_mul(count)
            .checked_div(most)
            .unwrap_or(0)
            .max(4);
        let _ = write!(
            out,
            r#"<path d="{}" fill="{fill}"/>"#,
            squircle(track_left, bar_top, bar, TYPE_BAR_H, TYPE_BAR_R)
        );
        let _ = write!(
            out,
            r#"<text x="{right}" y="{baseline}" font-family="{TEXT_FONT}" font-size="{STAT_SIZE}" fill="{}" text-anchor="end">{count}</text>"#,
            palette.muted
        );
    }
}

/// The colors bar as the Playstyle panel draws it: one bar `width` wide at
/// `top`, split by each color's share of the cards in WUBRG order, then
/// colorless, each segment its mana color with the pip's symbol centered in
/// it. Nothing when no card has a color count.
fn draw_colors(
    out: &mut String,
    palette: &Palette,
    left: i64,
    width: i64,
    top: i64,
    (wubrg, colorless): ([usize; 5], usize),
) {
    let colors = [
        Color::White,
        Color::Blue,
        Color::Black,
        Color::Red,
        Color::Green,
    ];
    let mut segments: Vec<(&str, char, i64)> = colors
        .iter()
        .zip(wubrg)
        .filter(|(_, count)| *count > 0)
        .map(|(color, count)| {
            let (i, glyph) = mana_glyph(*color);
            let fill = palette.mana.get(i).map_or(COLORLESS_FILL, String::as_str);
            (fill, glyph, i64::try_from(count).unwrap_or(i64::MAX))
        })
        .collect();
    if colorless > 0 {
        segments.push((
            COLORLESS_FILL,
            COLORLESS_GLYPH,
            i64::try_from(colorless).unwrap_or(i64::MAX),
        ));
    }
    let gaps =
        COLORS_GAP.saturating_mul(i64::try_from(segments.len()).unwrap_or(1).saturating_sub(1));
    let room = width.saturating_sub(gaps);
    let radius = COLORS_H * 14 / 36;
    let counts: Vec<i64> = segments.iter().map(|(_, _, count)| *count).collect();
    let mut x = left;
    for ((fill, glyph, _), seg_w) in segments.into_iter().zip(color_widths(&counts, room)) {
        let ink = if fill == COLORLESS_FILL {
            COLORLESS_INK.to_owned()
        } else {
            pip_ink(fill)
        };
        let _ = write!(
            out,
            r#"<path d="{}" fill="{fill}"/>"#,
            squircle(x, top, seg_w, COLORS_H, radius)
        );
        if seg_w >= COLORS_H {
            let _ = write!(
                out,
                r#"<text x="{}" y="{}" font-family="{MANA_FONT}" font-size="20" fill="{ink}" text-anchor="middle">{glyph}</text>"#,
                x.saturating_add(seg_w / 2),
                top.saturating_add(22)
            );
        }
        x = x.saturating_add(seg_w).saturating_add(COLORS_GAP);
    }
}

/// The colors bar's segment widths, one for each of `counts` and `room` in
/// all: each its share of the cards, the last what the others leave. None is
/// narrower than [`COLORS_MIN_W`]; the widest gives up what the last lacks.
fn color_widths(counts: &[i64], room: i64) -> Vec<i64> {
    let sum = |values: &[i64]| values.iter().fold(0_i64, |sum, v| sum.saturating_add(*v));
    let total = sum(counts);
    let mut widths: Vec<i64> = counts
        .iter()
        .map(|count| {
            room.saturating_mul(*count)
                .checked_div(total)
                .unwrap_or(0)
                .max(COLORS_MIN_W)
        })
        .collect();
    let Some((last, others)) = widths.split_last_mut() else {
        return widths;
    };
    let left_over = room.saturating_sub(sum(others));
    *last = left_over.max(COLORS_MIN_W);
    let short = last.saturating_sub(left_over);
    if let Some(widest) = others.iter_mut().max() {
        *widest = widest.saturating_sub(short);
    }
    widths
}

/// One line of text at (`x`, `y`), its baseline, XML-escaped.
fn text(out: &mut String, x: i64, y: i64, size: i64, weight: u16, fill: &str, content: &str) {
    let _ = write!(
        out,
        r#"<text x="{x}" y="{y}" font-family="{TEXT_FONT}" font-size="{size}" font-weight="{weight}" fill="{fill}">{}</text>"#,
        escape(content)
    );
}

/// `content` with the characters XML reserves escaped.
fn escape(content: &str) -> String {
    let mut out = String::with_capacity(content.len());
    for c in content.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            c => out.push(c),
        }
    }
    out
}

/// How many characters of `size` fit in `width` pixels.
fn chars_fitting(width: i64, size: i64) -> usize {
    let advance = ADVANCE * f64_of(size);
    if advance <= 0.0 {
        return 0;
    }
    let fit = (f64_of(width) / advance).floor();
    usize::try_from(int_of(fit)).unwrap_or(0)
}

/// `content`'s width in pixels at `size`.
fn text_width(content: &str, size: i64) -> i64 {
    let chars = i64::try_from(content.chars().count()).unwrap_or(i64::MAX);
    int_of((ADVANCE * f64_of(size) * f64_of(chars)).ceil())
}

/// `content` cut to fit `width` at `size`, ending in "…" when cut.
fn fit(content: &str, width: i64, size: i64) -> String {
    let max = chars_fitting(width, size);
    if content.chars().count() <= max {
        return content.to_owned();
    }
    let kept: String = content.chars().take(max.saturating_sub(1)).collect();
    format!("{}…", kept.trim_end())
}

/// `content` word-wrapped to lines that fit `width` at `size`, at most
/// `lines` of them, the last ending in "…" when the text runs on. A word
/// longer than a line is split.
fn wrap(content: &str, width: i64, size: i64, lines: usize) -> Vec<String> {
    let max = chars_fitting(width, size).max(1);
    let mut out: Vec<String> = Vec::new();
    let mut line = String::new();
    for word in content.split_whitespace() {
        let mut word = word.to_owned();
        while word.chars().count() > max {
            if !line.is_empty() {
                out.push(mem::take(&mut line));
            }
            let head: String = word.chars().take(max).collect();
            word = word.chars().skip(max).collect();
            out.push(head);
        }
        let joined = if line.is_empty() {
            word.clone()
        } else {
            format!("{line} {word}")
        };
        if joined.chars().count() <= max {
            line = joined;
        } else {
            out.push(mem::replace(&mut line, word));
        }
    }
    if !line.is_empty() {
        out.push(line);
    }
    if out.len() > lines {
        let rest = out.split_off(lines.saturating_sub(1)).join(" ");
        let kept: String = rest.chars().take(max.saturating_sub(1)).collect();
        out.push(format!("{}…", kept.trim_end()));
    }
    out
}

/// The ink of a pip filled with `fill`, as the app's stylesheet derives it:
/// the fill mixed 42% into black in Oklab, or, for a fill darker than Oklab
/// lightness 0.55, a light ink so the glyph keeps its contrast.
fn pip_ink(fill: &str) -> String {
    let Some(rgb) = hex_rgb(fill) else {
        return COLORLESS_INK.to_owned();
    };
    let [l, a, b] = oklab(rgb);
    let dark = l < 0.55;
    let (l2, scale) = if dark {
        (l * 0.42 + (0.7 - l * 0.12), 0.30)
    } else {
        (l * 0.42, 0.42)
    };
    rgb_hex(srgb([l2, a * scale, b * scale]))
}

/// sRGB to Oklab, per Björn Ottosson's reference.
fn oklab([red, green, blue]: [f64; 3]) -> [f64; 3] {
    let linear = |c: f64| {
        if c <= 0.04045 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    };
    let (red, green, blue) = (linear(red), linear(green), linear(blue));
    let long = (0.412_221_470_8 * red + 0.536_332_536_3 * green + 0.051_445_992_9 * blue).cbrt();
    let medium = (0.211_903_498_2 * red + 0.680_699_545_1 * green + 0.107_396_956_6 * blue).cbrt();
    let short = (0.088_302_461_9 * red + 0.281_718_837_6 * green + 0.629_978_700_5 * blue).cbrt();
    [
        0.210_454_255_3 * long + 0.793_617_785_0 * medium - 0.004_072_046_8 * short,
        1.977_998_495_1 * long - 2.428_592_205_0 * medium + 0.450_593_709_9 * short,
        0.025_904_037_1 * long + 0.782_771_766_2 * medium - 0.808_675_766_0 * short,
    ]
}

/// Oklab to sRGB, per Björn Ottosson's reference.
fn srgb([lightness, green_red, blue_yellow]: [f64; 3]) -> [f64; 3] {
    let long = (lightness + 0.396_337_777_4 * green_red + 0.215_803_757_3 * blue_yellow).powi(3);
    let medium = (lightness - 0.105_561_345_8 * green_red - 0.063_854_172_8 * blue_yellow).powi(3);
    let short = (lightness - 0.089_484_177_5 * green_red - 1.291_485_548_0 * blue_yellow).powi(3);
    let gamma = |c: f64| {
        if c <= 0.003_130_8 {
            12.92 * c
        } else {
            1.055 * c.powf(1.0 / 2.4) - 0.055
        }
    };
    [
        gamma(4.076_741_662_1 * long - 3.307_711_591_3 * medium + 0.230_969_929_2 * short),
        gamma(-1.268_438_004_6 * long + 2.609_757_401_1 * medium - 0.341_319_396_5 * short),
        gamma(-0.004_196_086_3 * long - 0.703_418_614_7 * medium + 1.707_614_701_0 * short),
    ]
}

/// `v` as a float. Pixel values here are far inside f64's exact range.
#[expect(
    clippy::cast_precision_loss,
    reason = "pixel sizes and character counts stay far below 2^52"
)]
#[expect(
    clippy::as_conversions,
    reason = "i64 to f64 has no From; the values are small"
)]
fn f64_of(v: i64) -> f64 {
    v as f64
}

/// `v`, already rounded, as an integer; saturates at the ends.
#[expect(
    clippy::cast_possible_truncation,
    reason = "callers round first and the values are small"
)]
#[expect(
    clippy::as_conversions,
    reason = "f64 to i64 has no TryFrom; `as` saturates"
)]
fn int_of(v: f64) -> i64 {
    v as i64
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every `name="..."` attribute's value in `svg`.
    fn attrs<'svg>(svg: &'svg str, name: &str) -> Vec<&'svg str> {
        svg.split(&format!(" {name}=\""))
            .skip(1)
            .filter_map(|rest| rest.split('"').next())
            .collect()
    }

    fn sample() -> Preview {
        Preview {
            name: "Goblins".to_owned(),
            colors: vec![Color::Red],
            tags: vec![
                Tag::new("60 cards", Tone::Plain),
                Tag::new("$12.00", Tone::Money),
                Tag::new("Krenko, Mob Boss", Tone::Command),
            ],
            curve: [0, 4, 8, 6, 3, 1, 1],
            avg_mana_value: 2.6,
            types: vec![("Creature", 30), ("Land", 24), ("Instant", 6)],
            color_share: ([0, 0, 0, 36, 0], 4),
            art: Vec::new(),
        }
    }

    #[test]
    fn the_page_color_is_the_only_background() {
        let palette = Palette::of(&zwipe_core::domain::user::theme::ThemeConfig::default());
        let svg = svg(&sample(), &palette, &[]);
        let rects: Vec<&str> = svg.split("<rect ").skip(1).collect();
        assert_eq!(rects.len(), 1, "one rect, the page: {svg}");
        assert!(
            rects
                .first()
                .is_some_and(|r| r.contains(&format!("fill=\"{}\"", palette.bg))),
            "{svg}"
        );
    }

    #[test]
    fn nothing_is_outlined_but_the_art_credit_s_icon() {
        let palette = Palette::of(&zwipe_core::domain::user::theme::ThemeConfig::default());
        let art = Art {
            url: "art".to_owned(),
            artist: Some("Svetlin Velinov".to_owned()),
        };
        let svg = svg(&sample(), &palette, &[&art]);
        assert_eq!(attrs(&svg, "stroke").len(), 1, "{svg}");
        assert!(!svg.contains(" rx="), "corners are squircle paths: {svg}");
    }

    #[test]
    fn a_squircle_corner_cuts_less_than_a_circle_s() {
        let path = squircle(0, 0, 100, 100, 40);
        assert!(
            path.starts_with("M40.00 0.00H60.00C96.40 0.00 100.00 3.60 100.00 40.00"),
            "{path}"
        );
        assert!(
            squircle(0, 0, 30, 4, 11).starts_with("M2.00 0.00"),
            "held to half the side"
        );
    }

    #[test]
    fn the_stats_show_the_average_the_types_and_the_colors() {
        let palette = Palette::of(&zwipe_core::domain::user::theme::ThemeConfig::default());
        let svg = svg(&sample(), &palette, &[]);
        assert!(svg.contains(">Average mana value 2.6<"), "{svg}");
        for label in [">Creature<", ">Land<", ">Instant<", ">30<"] {
            assert!(svg.contains(label), "{label}: {svg}");
        }
        let red = palette.mana.get(3).unwrap();
        assert!(
            svg.contains(&format!(r#"fill="{red}"/>"#)),
            "a red segment: {svg}"
        );
        assert!(
            svg.contains(&format!(r#"fill="{COLORLESS_FILL}"/>"#)),
            "a colorless segment: {svg}"
        );
    }

    #[test]
    fn every_color_segment_shows_and_the_bar_stays_its_width() {
        assert_eq!(color_widths(&[], 1065), Vec::<i64>::new());
        assert_eq!(color_widths(&[5], 1065), [1065]);
        assert_eq!(color_widths(&[30, 10, 20], 1068), [534, 178, 356]);
        assert_eq!(
            color_widths(&[300, 1, 1, 1, 1, 1], 1065),
            [1035, 6, 6, 6, 6, 6]
        );
        for lead in 1..=2000 {
            let widths = color_widths(&[lead, 1, 1, 1, 1, 1], 1065);
            assert_eq!(widths.iter().sum::<i64>(), 1065, "{lead}: {widths:?}");
            assert!(
                widths.iter().all(|w| *w >= COLORS_MIN_W),
                "{lead}: {widths:?}"
            );
        }
    }

    #[test]
    fn the_brand_takes_the_logo_color() {
        let dark = Palette::of(&zwipe_core::domain::user::theme::ThemeConfig::default());
        let light = Palette::of(&zwipe_core::domain::user::theme::ThemeConfig {
            name: "gruvbox".to_owned(),
            is_dark: false,
        });
        let brand = |palette: &Palette| {
            let svg = svg(&sample(), palette, &[]);
            let (before, _) = svg.rsplit_once(">zwipe.net</text>").unwrap();
            before
                .rsplit_once("fill=\"")
                .unwrap()
                .1
                .split('"')
                .next()
                .unwrap()
                .to_owned()
        };
        assert_eq!(brand(&dark), dark.text);
        assert_eq!(brand(&light), light.accent);
    }

    #[test]
    fn a_long_name_wraps_to_two_lines_and_ends_in_an_ellipsis() {
        let name = "The Extremely Long Deck Name That Will Not Fit On Two Lines Of The Preview Card At All";
        let lines = wrap(name, 584, 60, 2);
        assert_eq!(lines.len(), 2, "{lines:?}");
        assert!(lines[1].ends_with('…'), "{lines:?}");
        for line in &lines {
            assert!(line.chars().count() <= chars_fitting(584, 60), "{line}");
        }
        assert_eq!(wrap("Krenko Tokens", 584, 60, 2), vec!["Krenko Tokens"]);
    }

    #[test]
    fn a_word_longer_than_a_line_is_split() {
        let lines = wrap(&"x".repeat(40), 300, 60, 2);
        assert_eq!(lines.len(), 2);
        assert!(lines[0].chars().count() <= chars_fitting(300, 60));
    }

    #[test]
    fn text_is_escaped_for_xml() {
        assert_eq!(
            escape(r#"<Tom & "Jerry's">"#),
            "&lt;Tom &amp; &quot;Jerry&apos;s&quot;&gt;"
        );
    }

    #[test]
    fn pip_ink_darkens_a_light_fill_and_lightens_a_dark_one() {
        let light = hex_rgb(&pip_ink("#ebdbb2")).unwrap();
        assert!(light.iter().all(|c| *c < 0.5), "{light:?}");
        let dark = hex_rgb(&pip_ink("#282828")).unwrap();
        assert!(dark.iter().all(|c| *c > 0.4), "{dark:?}");
    }

    #[test]
    fn the_art_credit_is_the_artist_chip_with_the_image_icon() {
        let palette = Palette::of(&zwipe_core::domain::user::theme::ThemeConfig::default());
        let art = Art {
            url: "art".to_owned(),
            artist: Some("Svetlin Velinov".to_owned()),
        };
        let preview = Preview {
            name: "Goblins".to_owned(),
            colors: Vec::new(),
            tags: Vec::new(),
            curve: [0; 7],
            avg_mana_value: 0.0,
            types: Vec::new(),
            color_share: ([0; 5], 0),
            art: vec![art.clone()],
        };
        let svg = svg(&preview, &palette, &[&art]);
        let (_, footer) = svg.rsplit_once("zwipe.net</text>").unwrap();
        assert!(
            footer.contains(r#"<path d="M5 3h14a2 2 0 0 1 2 2v14"#),
            "the Image icon leads the credit: {footer}"
        );
        assert!(footer.contains("Svetlin Velinov"), "{footer}");
        assert!(!footer.contains(">Art<"), "no separate Art label: {footer}");
    }

    #[test]
    fn oklab_round_trips() {
        for hex in ["#83a598", "#fb4934", "#ebdbb2", "#000000", "#ffffff"] {
            assert_eq!(rgb_hex(srgb(oklab(hex_rgb(hex).unwrap()))), hex);
        }
    }
}
