//! The `?` topics: what a row, a field or a chart is for, opened on demand
//! and never recorded.
//!
//! The copy is the app's, word for word.

use zwipe_core::domain::auth::models::password;
use zwipe_core::domain::deck::MAX_DECK_TAGS;

use super::{Block, HintContent, KeyIcon, Role, bullet, emph, icon_key, key, line, text};

/// A `?` beside a row, a field label or a chart.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum HintTopic {
    /// The password field's rules.
    Password,
    /// The email row.
    Email,
    /// The email verification row.
    Verification,
    /// The theme picker.
    Theme,
    /// How mana pips and rarity chips are colored.
    GameColors,
    /// Whether a lifted foil card draws as foil.
    FoilEffect,
    /// The typeface the app's words are set in.
    Font,
    /// How a swipe stack's top card moves.
    SwipeStyle,
    /// What the swipe screens say after a swipe.
    SwipeConfirmations,
    /// The app icon picker, which only the app has.
    AppIcon,
    /// The Universes Beyond setting.
    UniversesBeyond,
    /// The website link.
    Website,
    /// The version row.
    Version,
    /// A deck's tags, on the deck form and its picker.
    DeckTags,
    /// A deck's tags, on the deck view.
    DeckViewDeckTags,
    /// A deck's oracle tags, on the deck form and its picker.
    OracleTags,
    /// A deck's oracle tags, on the deck view.
    DeckViewOracleTags,
    /// The card filter's Oracle tags pickers: which cards their picks keep
    /// and which they leave out.
    FilterOracleTags,
    /// A deck's name.
    DeckName,
    /// A deck's format.
    Format,
    /// The commander field.
    Commander,
    /// The commander field in a format with a signature spell, which
    /// names it the oathbreaker.
    Oathbreaker,
    /// The partner field.
    Partner,
    /// The background field.
    Background,
    /// The signature spell field.
    SignatureSpell,
    /// The power level field.
    PowerLevel,
    /// The land target field.
    LandTarget,
    /// The price target field.
    PriceTarget,
    /// A deck's other tags.
    OtherTags,
    /// The deck view's Types chart.
    TypeChart,
    /// The deck view's Card roles chart.
    RoleChart,
    /// The deck view's Oracle tags chart.
    OracleTagChart,
    /// The deck view's Colors chart.
    ColorChart,
    /// The deck view's mana curve.
    ManaCurve,
    /// The deck view's mana cost fulfillment.
    ManaFulfillment,
    /// The deck view's draw odds.
    DrawOdds,
    /// Home's Colors bars.
    HomeColors,
    /// Playstyle's Colors bars.
    Colors,
    /// Playstyle's Card roles table.
    SuggestionRoleChart,
    /// The Decks column of Playstyle's role table.
    SuggestionRoleDecks,
    /// The Cards column of Playstyle's role table.
    SuggestionRoleCards,
    /// The Impact column of Playstyle's role table.
    SuggestionRoleImpact,
    /// Playstyle's Oracle tags chart.
    SuggestionTagChart,
    /// The Decks column of Playstyle's tag table.
    SuggestionTagDecks,
    /// The Cards column of Playstyle's tag table.
    SuggestionTagCards,
    /// The Impact column of Playstyle's tag table.
    SuggestionTagImpact,
    /// Playstyle's suggested commanders.
    SuggestionList,
    /// Playstyle's Staples.
    SuggestionStaples,
    /// Activity's heatmap and totals.
    Activity,
    /// Activity's Card roles chart.
    RoleRates,
    /// Activity's Oracle tags chart.
    TagRates,
    /// Activity's Most skipped list.
    HardPasses,
}

impl HintTopic {
    /// Every topic, in the app's order.
    pub const ALL: [Self; 52] = [
        Self::Password,
        Self::Email,
        Self::Verification,
        Self::Theme,
        Self::GameColors,
        Self::FoilEffect,
        Self::Font,
        Self::SwipeStyle,
        Self::SwipeConfirmations,
        Self::AppIcon,
        Self::UniversesBeyond,
        Self::Website,
        Self::Version,
        Self::DeckTags,
        Self::DeckViewDeckTags,
        Self::OracleTags,
        Self::DeckViewOracleTags,
        Self::FilterOracleTags,
        Self::DeckName,
        Self::Format,
        Self::Commander,
        Self::Oathbreaker,
        Self::Partner,
        Self::Background,
        Self::SignatureSpell,
        Self::PowerLevel,
        Self::LandTarget,
        Self::PriceTarget,
        Self::OtherTags,
        Self::TypeChart,
        Self::RoleChart,
        Self::OracleTagChart,
        Self::ColorChart,
        Self::ManaCurve,
        Self::ManaFulfillment,
        Self::DrawOdds,
        Self::HomeColors,
        Self::Colors,
        Self::SuggestionRoleChart,
        Self::SuggestionRoleDecks,
        Self::SuggestionRoleCards,
        Self::SuggestionRoleImpact,
        Self::SuggestionTagChart,
        Self::SuggestionTagDecks,
        Self::SuggestionTagCards,
        Self::SuggestionTagImpact,
        Self::SuggestionList,
        Self::SuggestionStaples,
        Self::Activity,
        Self::RoleRates,
        Self::TagRates,
        Self::HardPasses,
    ];

    /// The dialog's title.
    #[must_use]
    pub fn title(self) -> &'static str {
        match self {
            Self::Password => "Password",
            Self::Email => "Email",
            Self::Verification => "Verification",
            Self::Theme => "Theme",
            Self::GameColors => "Game colors",
            Self::FoilEffect => "Foil effect",
            Self::Font => "Font",
            Self::SwipeStyle => "Swipe style",
            Self::SwipeConfirmations => "Swipe confirmations",
            Self::AppIcon => "App icon",
            Self::UniversesBeyond => "Universes Beyond",
            Self::Website => "Website",
            Self::Version => "Version",
            Self::DeckTags | Self::DeckViewDeckTags => "Deck tags",
            Self::OracleTags
            | Self::DeckViewOracleTags
            | Self::FilterOracleTags
            | Self::OracleTagChart
            | Self::SuggestionTagChart
            | Self::TagRates => "Oracle tags",
            Self::DeckName => "Deck name",
            Self::Format => "Format",
            Self::Commander => "Commander",
            Self::Oathbreaker => "Oathbreaker",
            Self::Partner => "Partner",
            Self::Background => "Background",
            Self::SignatureSpell => "Signature spell",
            Self::PowerLevel => "Power level",
            Self::LandTarget => "Land target",
            Self::PriceTarget => "Price target",
            Self::OtherTags => "Other tags",
            Self::TypeChart => "Types",
            Self::ColorChart | Self::HomeColors | Self::Colors => "Colors",
            Self::ManaCurve => "Mana curve",
            Self::ManaFulfillment => "Mana cost fulfillment",
            Self::DrawOdds => "Draw odds",
            Self::RoleChart | Self::SuggestionRoleChart | Self::RoleRates => "Card roles",
            Self::SuggestionRoleDecks | Self::SuggestionTagDecks => "Decks",
            Self::SuggestionRoleCards | Self::SuggestionTagCards => "Cards",
            Self::SuggestionRoleImpact | Self::SuggestionTagImpact => "Impact",
            Self::SuggestionList => "Suggested commanders",
            Self::SuggestionStaples => "Staples",
            Self::Activity => "Activity",
            Self::HardPasses => "Most skipped",
        }
    }

    /// The dialog's body.
    #[must_use]
    #[expect(clippy::too_many_lines, reason = "a lookup table, one arm per topic")]
    pub fn blocks(self) -> Vec<Block> {
        match self {
            Self::Password => password::requirements()
                .iter()
                .map(|r| bullet(vec![text(r)]))
                .collect(),
            Self::Theme => vec![
                bullet(vec![text(
                    "The app's palette. Each theme previews as you pick it",
                )]),
                bullet(vec![text(
                    "The last group holds the high contrast and color blind themes",
                )]),
                bullet(vec![
                    icon_key(KeyIcon::Light),
                    text(" "),
                    icon_key(KeyIcon::Dark),
                    text(" switches between the theme's two palettes"),
                ]),
            ],
            Self::AppIcon => vec![
                bullet(vec![text(
                    "The icon on your home screen, in any theme's colors",
                )]),
                bullet(vec![
                    key("Match theme"),
                    text(" keeps it in your theme as you change it"),
                ]),
            ],
            Self::DeckTags => vec![
                archetypes(),
                bullet(vec![
                    text("Picking one pre-selects the "),
                    emph("Oracle tags", Role::Primary),
                    text(" that define it"),
                ]),
                bullet(vec![
                    text("Up to "),
                    emph(&MAX_DECK_TAGS.to_string(), Role::Primary),
                ]),
            ],
            Self::DeckViewDeckTags => vec![
                archetypes(),
                bullet(vec![text("Edit the deck to change them")]),
            ],
            Self::Email => vec![line(vec![text(
                "Where password resets and verification go",
            )])],
            Self::Verification => vec![line(vec![
                text("Confirms the email is yours. "),
                key("Resend"),
                text(" if it never came"),
            ])],
            Self::SwipeConfirmations => vec![
                bullet(vec![
                    key("Chip"),
                    text(" shows your last swipe in a small chip at the top left"),
                ]),
                bullet(vec![
                    key("Toasts"),
                    text(" pops up a message for each swipe"),
                ]),
                bullet(vec![key("Off"), text(" says nothing")]),
            ],
            Self::SwipeStyle => vec![
                bullet(vec![
                    key("Dynamic"),
                    text(" lets you carry the card and throw it, turning in your hand"),
                ]),
                bullet(vec![
                    key("Classic"),
                    text(" slides the card along a straight track"),
                ]),
            ],
            Self::FoilEffect => vec![
                bullet(vec![
                    key("On"),
                    text(" adds a sheen to foil and etched copies wherever their image shows"),
                ]),
                bullet(vec![key("Off"), text(" shows every card as a nonfoil")]),
            ],
            Self::Font => vec![
                bullet(vec![
                    key("JetBrains Mono"),
                    text(" gives every letter the same width"),
                ]),
                bullet(vec![
                    key("Iosevka Aile"),
                    text(" is narrower, so more words fit on a line"),
                ]),
                bullet(vec![text("Saved on this device, not your account")]),
            ],
            Self::GameColors => vec![
                bullet(vec![
                    key("Themed"),
                    text(" draws mana pips and rarity chips in your theme's colors"),
                ]),
                bullet(vec![
                    key("Classic"),
                    text(" keeps the printed card colors on every theme"),
                ]),
            ],
            Self::UniversesBeyond => vec![
                bullet(vec![
                    key("Hide"),
                    text(" keeps crossover cards out of searches and commander picks"),
                ]),
                bullet(vec![
                    key("Exceptions"),
                    text(" keeps chosen franchises showing"),
                ]),
            ],
            Self::Website => vec![line(vec![text(
                "Guides, the changelog and news, in your browser",
            )])],
            Self::Version => vec![line(vec![text(
                "The build you are on. What changed in each release is listed below.",
            )])],
            Self::OracleTags => {
                let mut blocks = oracle_tags();
                blocks.push(bullet(vec![
                    text("Your "),
                    emph("deck tags", Role::Primary),
                    text(" pre-pick a starter set from about 4,600. Fine to leave as is"),
                ]));
                blocks
            }
            Self::DeckViewOracleTags => oracle_tags(),
            Self::FilterOracleTags => vec![
                bullet(vec![
                    text("Under "),
                    key("Oracle tags include"),
                    text(", cards with "),
                    emph("any", Role::Success),
                    text(" of your picks stay in. Switch the chip to "),
                    key("All"),
                    text(" to keep only cards with every one"),
                ]),
                bullet(vec![
                    text("Under "),
                    key("Oracle tags exclude"),
                    text(", cards with "),
                    emph("any", Role::Error),
                    text(" of your picks are left out"),
                ]),
                bullet(vec![
                    key("Browse"),
                    text(" lists every tag and what it means"),
                ]),
            ],
            Self::DeckName => vec![line(vec![text(
                "Shown in your deck list. Change it any time",
            )])],
            Self::Format => vec![
                bullet(vec![text("Sets deck size, card pool and the command zone")]),
                bullet(vec![text(
                    "Changing it clears the commander and signature spell",
                )]),
            ],
            Self::Commander => commander("commander"),
            Self::Oathbreaker => commander("oathbreaker"),
            Self::Partner => vec![
                bullet(vec![text("Shows when the commander allows a partner")]),
                works_as("Commander"),
            ],
            Self::Background => vec![
                bullet(vec![text("Shows when the commander can take a background")]),
                works_as("Commander"),
            ],
            Self::SignatureSpell => vec![
                bullet(vec![text(
                    "Oathbreaker only: the instant or sorcery that starts in the command zone",
                )]),
                works_as("Oathbreaker"),
            ],
            Self::PowerLevel => vec![line(vec![text(
                "The Commander bracket the deck aims for, 1 to 5",
            )])],
            Self::LandTarget => vec![
                bullet(vec![text(
                    "How many lands the deck should run. Running fewer warns on the deck",
                )]),
                bullet(vec![text(
                    "Until you pick a number, it uses the format's usual count, marked (default)",
                )]),
            ],
            Self::PriceTarget => vec![line(vec![text(
                "A budget for the mainboard. Going over warns on the deck",
            )])],
            Self::OtherTags => vec![line(vec![text(
                "Labels that do not change suggestions, like Budget or Jank",
            )])],
            Self::TypeChart => vec![line(vec![text("Mainboard cards by type")])],
            Self::RoleChart => vec![line(vec![text(
                "Mainboard cards by role, like ramp or removal. Cards with no role are left out. Select a role to see its tags",
            )])],
            Self::OracleTagChart => vec![line(vec![text(
                "Mainboard cards by Oracle tag, the finer tags under each role. Select a tag for what it means",
            )])],
            Self::ColorChart => vec![line(vec![text(
                "Mainboard cards by color identity; a two-color card counts for both",
            )])],
            Self::ManaCurve => vec![line(vec![text("Nonland mainboard cards by mana value")])],
            Self::ManaFulfillment => vec![
                bullet(vec![text(
                    "The bar is this color's share of your colored sources",
                )]),
                bullet(vec![text("The notch is its share of your colored pips")]),
                bullet(vec![text(
                    "A check means your sources keep up with your spells",
                )]),
                bullet(vec![text(
                    "Whether you have enough lands overall is the land warning's job",
                )]),
            ],
            Self::DrawOdds => vec![
                bullet(vec![
                    text(
                        "Chance of at least one card from each group by a turn; turn 0 is the opening hand. ",
                    ),
                    key("-"),
                    text(" and "),
                    key("+"),
                    text(" step the turn"),
                ]),
                bullet(vec![text(
                    "Random draw only. Mulligans, tutors and card draw are not counted",
                )]),
            ],
            Self::HomeColors => vec![
                bullet(vec![text(
                    "How many cards across your decks are each color, colorless last",
                )]),
                bullet(vec![text(
                    "A card counts once per deck it is in, and a two-color card counts for both colors",
                )]),
                bullet(vec![key("Playstyle"), text(" has the full picture")]),
            ],
            Self::Colors => vec![
                bullet(vec![text(
                    "How many cards across your decks are each color, by color identity, colorless last",
                )]),
                bullet(vec![text(
                    "A card counts once per deck it is in, and a two-color card counts for both colors",
                )]),
            ],
            Self::SuggestionRoleChart => vec![line(vec![text(
                "The roles your decks lean on, most impactful first. Select a role for its tags",
            )])],
            Self::SuggestionRoleDecks => vec![line(vec![text(
                "How many of your decks have a tag in this role. The more decks, the higher its impact",
            )])],
            Self::SuggestionRoleCards => vec![line(vec![text(
                "How many cards carry a tag in this role across those decks. A card with two of its tags counts once per deck",
            )])],
            Self::SuggestionRoleImpact => vec![line(vec![text(
                "The impact of every tag in this role, added up. Your top role scores 100",
            )])],
            Self::SuggestionTagChart => vec![line(vec![text(
                "Your 10 most impactful tags, highest first. Select a tag to see what it means",
            )])],
            Self::SuggestionTagDecks => vec![line(vec![text(
                "How many of your decks have this tag. The more decks, the higher its impact",
            )])],
            Self::SuggestionTagCards => vec![line(vec![text(
                "How many cards carry this tag across those decks. The more cards, the higher its impact",
            )])],
            Self::SuggestionTagImpact => vec![line(vec![text(
                "How much more your decks lean on this tag than Magic cards do overall. Your top tag scores 100",
            )])],
            Self::SuggestionList => vec![
                bullet(vec![text(
                    "Commanders you haven't built, ranked against all your decks, best fit first",
                )]),
                bullet(vec![
                    text("Select a row to see why it fits. "),
                    key("Swipe"),
                    text(" goes further down the same ranking"),
                ]),
            ],
            Self::SuggestionStaples => vec![
                bullet(vec![text(
                    "The cards in the most of your decks, with the share of your decks that run each",
                )]),
                bullet(vec![text(
                    "Basic lands are left out. Select a Type or Color chip to narrow it",
                )]),
            ],
            Self::Activity => vec![
                bullet(vec![text(
                    "Your swipes and searches each day over the last year, a darker square for a busier day",
                )]),
                bullet(vec![text(
                    "A lit square is one of your biggest days. Select a square to see its counts",
                )]),
                bullet(vec![
                    key("Totals"),
                    text(" is what the cards dealt to your decks came to: "),
                    key("Added"),
                    text(" and "),
                    key("Maybeboard"),
                    text(" you kept, "),
                    key("Skipped"),
                    text(" you passed on, and "),
                    key("Removed"),
                    text(" you later took out"),
                ]),
            ],
            Self::RoleRates => vec![
                bullet(vec![
                    text("Your share for each card role. Pick one under "),
                    key("Show"),
                    text(": "),
                    key("Added"),
                    text(", "),
                    key("Skipped"),
                    text(" and "),
                    key("Maybeboard"),
                    text(" are shares of the cards dealt to you, and "),
                    key("Removed"),
                    text(" is the share of added cards you later took out"),
                ]),
                bullet(vec![text(
                    "Select a role to see the tags you swiped under it. A gray role has none yet",
                )]),
                bullet(vec![text("From your decks with a commander")]),
            ],
            Self::TagRates => vec![
                bullet(vec![text(
                    "The tags where your share stands out most from other players', with your own share",
                )]),
                bullet(vec![
                    text("Pick what to show under "),
                    key("Show"),
                    text("; it switches both charts"),
                ]),
                bullet(vec![text(
                    "A tag everyone passes on shows only after a lot of skips. Select a tag to see what it means",
                )]),
                bullet(vec![text(
                    "From your decks with a commander, for tags dealt at least 10 times",
                )]),
            ],
            Self::HardPasses => vec![
                bullet(vec![text(
                    "Cards you skip and never add or save, when other players usually keep them",
                )]),
                bullet(vec![text(
                    "A card everyone passes on shows only after a lot of skips. The tag counts yours, and an open row names the commanders you skipped it under",
                )]),
                bullet(vec![text("From your decks with a commander")]),
            ],
        }
    }

    /// The topic as a dialog's content.
    #[must_use]
    pub fn content(self) -> HintContent {
        HintContent {
            title: self.title().to_owned(),
            blocks: self.blocks(),
        }
    }
}

/// The archetype line the deck tags topics open with.
fn archetypes() -> Block {
    bullet(vec![
        text("The "),
        emph("archetypes", Role::Primary),
        text(" the deck is built around, like Aristocrats or Voltron"),
    ])
}

/// The oracle tags topics' opening lines: what the tags are and what they
/// change.
fn oracle_tags() -> Vec<Block> {
    vec![
        bullet(vec![
            text("The "),
            emph("specific", Role::Primary),
            text(" things the deck does, like spot removal, ramp or reanimation"),
        ]),
        bullet(vec![
            text("They "),
            emph("shape which cards we suggest", Role::Primary),
        ]),
    ]
}

/// The commander field's copy, the card it sets called `noun`.
fn commander(noun: &str) -> Vec<Block> {
    vec![
        bullet(vec![
            text("With "),
            key("Filter"),
            text(&format!(
                " lit, search shows only cards that can lead this format. Turn it off to set any card as the {noun}"
            )),
        ]),
        bullet(vec![key("Swipe"), text(" picks one by swiping")]),
    ]
}

/// The line a command-zone field ends on: its Filter and Swipe chips work
/// as they do on the `field` field.
fn works_as(field: &str) -> Block {
    bullet(vec![
        key("Filter"),
        text(" and "),
        key("Swipe"),
        text(&format!(" work as on {field}")),
    ])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_topic_has_a_title_and_copy() {
        for topic in HintTopic::ALL {
            assert!(!topic.title().is_empty(), "{topic:?}");
            assert!(!topic.blocks().is_empty(), "{topic:?}");
        }
    }

    #[test]
    fn the_password_topic_lists_the_core_requirements() {
        let blocks = HintTopic::Password.blocks();
        assert_eq!(
            blocks.first().map(Block::plain).as_deref(),
            Some("8 to 128 characters")
        );
        assert_eq!(
            blocks.last().map(Block::plain).as_deref(),
            Some("No character more than 3 times in a row")
        );
        assert_eq!(blocks.len(), 8);
        assert!(blocks.iter().all(|b| matches!(b, Block::Bullet(_))));
    }

    #[test]
    fn the_deck_tags_topic_names_the_cap() {
        let last = HintTopic::DeckTags.blocks().pop().unwrap();
        assert_eq!(last.plain(), format!("Up to {MAX_DECK_TAGS}"));
        assert_eq!(
            HintTopic::Version.blocks()[0],
            line(vec![text(
                "The build you are on. What changed in each release is listed below.",
            )])
        );
    }

    #[test]
    fn the_rate_topics_speak_of_shares_as_the_app_does() {
        let roles = HintTopic::RoleRates.content().plain();
        assert!(
            roles.starts_with("Your share for each card role."),
            "{roles}"
        );
        assert!(roles.contains("A gray role has none yet"), "{roles}");
        assert!(!roles.contains("dealt at least 10 times"), "{roles}");
        let tags = HintTopic::TagRates.content().plain();
        assert!(tags.contains("with your own share"), "{tags}");
        assert!(!tags.contains("rate"), "{tags}");
    }

    #[test]
    fn the_theme_topic_draws_its_mode_icons_alone_in_the_chips() {
        let blocks = HintTopic::Theme.blocks();
        let spans = blocks[2].spans();
        assert_eq!(
            spans[0],
            icon_key(KeyIcon::Light),
            "the sun alone, as the toggle shows it"
        );
        assert_eq!(spans[2], icon_key(KeyIcon::Dark), "the moon alone");
        assert_eq!(HintTopic::AppIcon.title(), "App icon");
    }
}
