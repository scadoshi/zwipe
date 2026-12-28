//! Hint copy: the `?` topics a user opens beside a row or a field, and the
//! one-time hints a screen shows the first time a user reaches it.
//!
//! The copy is typed spans, not markup, so each client draws it with its own
//! pieces: the app and the web through `HintKey` and `HintColored`. A [`HintContent`] is a title and its
//! [`Block`]s; a block is a line or a bullet of [`Span`]s; a span is plain
//! text, a key chip or an emphasized word, the last two colored by a
//! [`Role`].
//!
//! A key chip names a button the way the button renders: a text button by
//! its words, an icon button by its icon alone, as a [`KeyIcon`] the
//! renderer draws inside the chip. Copy never describes an icon in words.

pub mod browse_swipe;
pub mod card_page;
pub mod guide;
pub mod guide_index;
pub mod one_time;
pub mod search_results;
pub mod set_page;
pub mod shared_deck;
pub mod topics;

pub use self::one_time::SwipeSelectMode;
pub use self::topics::HintTopic;
use crate::deck::type_symbol::TypeSymbol;

/// The theme color an emphasized word takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Role {
    /// The accent: every emphasized word that is not a swipe.
    Primary,
    /// The success color: a swipe that adds or picks.
    Success,
    /// The error color: a swipe that removes.
    Error,
    /// The warning color: something the user has to act on.
    Warning,
    /// The maybe color: a swipe that sets a card aside, to the maybeboard or for later.
    Maybe,
    /// No color, bold in the text color: a swipe that passes over a card or undoes.
    Plain,
}

impl Role {
    /// The CSS variable the app's and the web's themes define for this role,
    /// such as `--accent-primary`.
    #[must_use]
    pub fn css_var(self) -> &'static str {
        match self {
            Self::Primary => "--accent-primary",
            Self::Success => "--color-success",
            Self::Error => "--color-error",
            Self::Warning => "--color-warning",
            Self::Maybe => "--color-maybe",
            Self::Plain => "--text-primary",
        }
    }
}

/// An icon drawn inside a key chip: alone, for an icon button, or before a
/// label and a space. The dock icons are the app's action dock set; each
/// renderer maps them to its own paths.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum KeyIcon {
    /// The add button's plus.
    Plus,
    /// The remove button's minus.
    Minus,
    /// The filter button's funnel.
    Funnel,
    /// The open book that opens the Oracle tags dictionary from the filter.
    Book,
    /// The undo and reset button's arrow turning back.
    Undo,
    /// The swipe dock's down arrow, which undoes.
    ArrowDown,
    /// The swipe dock's left arrow, which passes a card in a browse pile.
    ArrowLeft,
    /// A sheet's reset, wiping the form to its defaults.
    Eraser,
    /// The refresh button's arrow circling round.
    Refresh,
    /// The save and apply button's checkmark.
    Check,
    /// The copy button's two stacked sheets.
    Copy,
    /// The synergy button's lightning bolt.
    Bolt,
    /// The card details button's eye.
    Eye,
    /// The edit button's pencil.
    Edit,
    /// The clone button's two overlapping squares.
    Clone,
    /// The share button's box with an arrow rising out of it.
    Share,
    /// The buy button's cart.
    Cart,
    /// The Image button's picture: a square frame with a sun over a hill.
    Image,
    /// The Flip button's two arrows turning over each other.
    Flip,
    /// The Meld button's two lines merging into one.
    Meld,
    /// The Star toggle's star: an outline, filled while the card is starred.
    Star,
    /// The Flag toggle's flag: an outline, filled while the card is flagged.
    Flag,
    /// The Send to button's paper plane.
    Send,
    /// The Account button's person.
    Person,
    /// The Settings button's cog.
    Cog,
    /// The About button's circled i.
    Info,
    /// The Theme button's palette.
    Palette,
    /// The Home button's house.
    Home,
    /// Light mode's sun.
    Light,
    /// Dark mode's moon.
    Dark,
    /// The card search's magnifying glass, as the header and the nav draw it.
    Search,
    /// The stacked cards that stand for Sets.
    Sets,
    /// A set page's Swipe button: layered sheets.
    Layers,
    /// The Create deck button's person with a plus.
    UserPlus,
    /// The more options button's three dots.
    More,
    /// The Deck button's bar chart, on a deck whose format has no fixed size.
    Chart,
}

impl KeyIcon {
    /// Every icon, in [`KeyIcon::name`] order.
    pub const ALL: [Self; 36] = [
        Self::Plus,
        Self::Minus,
        Self::Funnel,
        Self::Book,
        Self::Undo,
        Self::ArrowDown,
        Self::ArrowLeft,
        Self::Eraser,
        Self::Refresh,
        Self::Check,
        Self::Copy,
        Self::Bolt,
        Self::Eye,
        Self::Edit,
        Self::Clone,
        Self::Share,
        Self::Cart,
        Self::Image,
        Self::Flip,
        Self::Meld,
        Self::Star,
        Self::Flag,
        Self::Send,
        Self::Person,
        Self::Cog,
        Self::Info,
        Self::Palette,
        Self::Home,
        Self::Light,
        Self::Dark,
        Self::Search,
        Self::Sets,
        Self::Layers,
        Self::UserPlus,
        Self::More,
        Self::Chart,
    ];

    /// The icon whose [`KeyIcon::name`] is `name`, or `None` for a name no
    /// icon has.
    #[must_use]
    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|icon| icon.name() == name)
    }

    /// What the icon reads as in the plain-text form of a hint, such as
    /// `plus` or `pencil`.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Plus => "plus",
            Self::Minus => "minus",
            Self::Funnel => "funnel",
            Self::Book => "book",
            Self::Undo => "undo",
            Self::ArrowDown => "arrow-down",
            Self::ArrowLeft => "arrow-left",
            Self::Eraser => "eraser",
            Self::Refresh => "refresh",
            Self::Check => "check",
            Self::Copy => "copy",
            Self::Bolt => "bolt",
            Self::Eye => "eye",
            Self::Edit => "pencil",
            Self::Clone => "clone",
            Self::Share => "share",
            Self::Cart => "cart",
            Self::Image => "image",
            Self::Flip => "flip",
            Self::Meld => "meld",
            Self::Star => "star",
            Self::Flag => "flag",
            Self::Send => "send",
            Self::Person => "person",
            Self::Cog => "cog",
            Self::Info => "info",
            Self::Palette => "palette",
            Self::Home => "home",
            Self::Light => "light",
            Self::Dark => "dark",
            Self::Search => "search",
            Self::Sets => "sets",
            Self::Layers => "layers",
            Self::UserPlus => "user-plus",
            Self::More => "more",
            Self::Chart => "chart",
        }
    }
}

/// One run of hint copy.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Span {
    /// Plain text, drawn as is with its spaces.
    Text(String),
    /// A key chip naming a button or a chip on the screen, such as `Apply`.
    /// An icon button's chip is its icon alone: an empty label with an
    /// icon.
    Key {
        /// The words on the chip; empty for an icon-only chip.
        label: String,
        /// An icon before the label, or the chip's whole content when the
        /// label is empty.
        icon: Option<KeyIcon>,
    },
    /// A card type's symbol, before the word it stands for.
    Symbol(TypeSymbol),
    /// A sample of what the user may type, such as a decklist line, drawn
    /// in a thin outline so it reads apart from the sentence around it.
    Example(String),
    /// A word or phrase drawn bold in a role's color, such as a swipe
    /// direction.
    Emph {
        /// The emphasized words.
        text: String,
        /// Their color.
        role: Role,
    },
}

impl Span {
    /// The words the span reads as, without its styling. An icon-only key
    /// reads as its icon's [`KeyIcon::name`], and a symbol as nothing, its word being beside it.
    #[must_use]
    pub fn text(&self) -> &str {
        match self {
            Self::Text(text) | Self::Example(text) | Self::Emph { text, .. } => text,
            Self::Key {
                label,
                icon: Some(icon),
                ..
            } if label.is_empty() => icon.name(),
            Self::Key { label, .. } => label,
            Self::Symbol(_) => "",
        }
    }
}

/// One block of a hint's body.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Block {
    /// A line of its own.
    Line(Vec<Span>),
    /// A bullet; consecutive bullets form one list.
    Bullet(Vec<Span>),
}

impl Block {
    /// The block's spans, whether a line or a bullet.
    #[must_use]
    pub fn spans(&self) -> &[Span] {
        match self {
            Self::Line(spans) | Self::Bullet(spans) => spans,
        }
    }

    /// The words the block reads as, its spans joined without styling.
    #[must_use]
    pub fn plain(&self) -> String {
        self.spans().iter().map(Span::text).collect()
    }
}

/// What a hint dialog says: its title and its body.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct HintContent {
    /// The dialog's title.
    pub title: String,
    /// The dialog's body, top to bottom.
    pub blocks: Vec<Block>,
}

impl HintContent {
    /// The body as it reads, one block per line, styling dropped.
    #[must_use]
    pub fn plain(&self) -> String {
        self.blocks
            .iter()
            .map(Block::plain)
            .collect::<Vec<_>>()
            .join("\n")
    }
}

/// Plain text.
fn text(text: &str) -> Span {
    Span::Text(text.to_owned())
}

/// A sample of what the user may type.
fn example(text: &str) -> Span {
    Span::Example(text.to_owned())
}

/// A key chip.
fn key(label: &str) -> Span {
    Span::Key {
        label: label.to_owned(),
        icon: None,
    }
}

/// An icon button's key chip, the icon alone.
pub(crate) fn icon_key(icon: KeyIcon) -> Span {
    Span::Key {
        label: String::new(),
        icon: Some(icon),
    }
}

/// Words drawn bold in `role`'s color.
fn emph(text: &str, role: Role) -> Span {
    Span::Emph {
        text: text.to_owned(),
        role,
    }
}

/// A line of its own.
fn line(spans: Vec<Span>) -> Block {
    Block::Line(spans)
}

/// A bullet.
fn bullet(spans: Vec<Span>) -> Block {
    Block::Bullet(spans)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_text_drops_styling_and_keeps_spaces() {
        let block = bullet(vec![
            key("Apply"),
            text(" uses it. "),
            key("Reset"),
            text(" then "),
            emph("Apply", Role::Primary),
        ]);
        assert_eq!(block.plain(), "Apply uses it. Reset then Apply");
    }

    #[test]
    fn an_icon_key_reads_as_its_icon_name() {
        let block = line(vec![
            text("The "),
            icon_key(KeyIcon::Plus),
            text(" adds and the "),
            icon_key(KeyIcon::Undo),
            text(" resets"),
        ]);
        assert_eq!(block.plain(), "The plus adds and the undo resets");
        assert_eq!(
            icon_key(KeyIcon::Edit),
            Span::Key {
                label: String::new(),
                icon: Some(KeyIcon::Edit),
            }
        );
        let labeled = Span::Key {
            label: "light".to_owned(),
            icon: Some(KeyIcon::Light),
        };
        assert_eq!(labeled.text(), "light", "a labeled key keeps its words");
        assert_eq!(KeyIcon::Edit.name(), "pencil");
        assert_eq!(KeyIcon::Clone.name(), "clone");
    }

    #[test]
    fn every_icon_round_trips_through_its_name() {
        for icon in KeyIcon::ALL {
            assert_eq!(KeyIcon::from_name(icon.name()), Some(icon), "{icon:?}");
        }
        assert_eq!(KeyIcon::from_name("pencil"), Some(KeyIcon::Edit));
        assert_eq!(KeyIcon::from_name("funel"), None);
        assert_eq!(
            KeyIcon::from_name("image"),
            Some(KeyIcon::Image),
            "the Image button's icon"
        );
        assert_eq!(KeyIcon::from_name("flip"), Some(KeyIcon::Flip));
        assert_eq!(KeyIcon::from_name("meld"), Some(KeyIcon::Meld));
        assert_eq!(KeyIcon::from_name("star"), Some(KeyIcon::Star));
        assert_eq!(KeyIcon::from_name(""), None);
    }

    #[test]
    fn roles_name_the_css_variables_the_app_uses() {
        assert_eq!(Role::Primary.css_var(), "--accent-primary");
        assert_eq!(Role::Warning.css_var(), "--color-warning");
        assert_eq!(Role::Maybe.css_var(), "--color-maybe");
        assert_eq!(Role::Plain.css_var(), "--text-primary");
    }

    /// Every hint's body: each topic, each one-time hint for a verified and an unverified
    /// address, the first deck hint at both layouts, and the shared deck's.
    fn every_hint() -> Vec<HintContent> {
        let topics = HintTopic::ALL.into_iter().map(|topic| HintContent {
            title: topic.title().to_owned(),
            blocks: topic.blocks(),
        });
        let one_time = zwipe_core::domain::user::hints::OneTimeHint::ALL
            .into_iter()
            .flat_map(|hint| {
                [true, false]
                    .into_iter()
                    .filter_map(move |verified| one_time::content_for_user(hint, verified))
            });
        let decks = [one_time::DeckLayout::Narrow, one_time::DeckLayout::Wide]
            .into_iter()
            .map(one_time::first_deck);
        topics
            .chain(one_time)
            .chain(decks)
            .chain([shared_deck::content(), search_results::content()])
            .collect()
    }

    /// The buttons that carry an icon and no word: a hint names them by the icon.
    const ICON_ONLY: [&str; 3] = ["change", "light", "dark"];

    #[test]
    fn no_hint_names_a_change_light_or_dark_button_by_word() {
        for hint in every_hint() {
            for block in &hint.blocks {
                for span in block.spans() {
                    if let Span::Key { label, .. } = span {
                        assert!(
                            !ICON_ONLY.contains(&label.trim().to_lowercase().as_str()),
                            "{}: the key {label:?} names an icon button by word; draw its icon",
                            hint.title
                        );
                    }
                    let words = span.text().to_lowercase();
                    for phrase in ["change button", "tap change", "light button", "dark button"] {
                        assert!(
                            !words.contains(phrase),
                            "{}: {words:?} names an icon button by word",
                            hint.title
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn the_status_lines_that_send_you_to_the_pencil_draw_it() {
        let expired = crate::account::pending_note(
            chrono::DateTime::UNIX_EPOCH,
            chrono::DateTime::UNIX_EPOCH + chrono::Duration::seconds(1),
        );
        for line in [
            expired.as_str(),
            crate::screens::account::CHANGE_LINK_EXPIRED,
        ] {
            assert!(line.contains("[[pencil]]"), "{line:?}");
            assert!(!line.to_lowercase().contains("tap change"), "{line:?}");
        }
    }
}
