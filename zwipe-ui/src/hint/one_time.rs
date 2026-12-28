//! The one-time hints: the dialog each [`OneTimeHint`] opens the first
//! time a user reaches its screen, word for word as the app shows it.
//!
//! Whether a user has seen one is the server's to record, under
//! [`OneTimeHint::key`]; this module only holds what the dialogs say.

use zwipe_core::domain::user::hints::OneTimeHint;

use super::{Block, HintContent, KeyIcon, Role, bullet, emph, example, icon_key, key, line, text};
use crate::deck::form::Slot;
use crate::screens::add_cards::Source;
use crate::screens::{deck_form, set_list};

/// Which overlay the Swipe select hint opens over; its copy changes with it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SwipeSelectMode {
    /// Picking a card for a command-zone slot on Create or Edit, named by
    /// [`crate::deck::form::Slot::noun`]: `commander`, `oathbreaker`,
    /// `partner`, `background` or `signature spell`.
    Picking(&'static str),
    /// Swiping through commanders from the Commanders screen, where a pick
    /// starts a new deck with it.
    StartsDeck {
        /// Whether its From chip deals the maybeboard rather than Search.
        from_maybe: bool,
    },
    /// Swiping through Playstyle's suggested commanders.
    Suggested {
        /// Whether the overlay has a filter, which adds a line about it.
        has_filter: bool,
    },
}

impl SwipeSelectMode {
    /// The overlay's title on its screen: the Commanders screen's swipe names the source its
    /// From chip deals (the screen's title for Search, the maybeboard's header for Maybe), the
    /// suggested ranking takes the screen's title too, and a command-zone pick says what it picks.
    #[must_use]
    pub fn title(self) -> &'static str {
        match self {
            Self::Picking(noun) => crate::screens::swipe_select::pick_title(noun),
            Self::StartsDeck { from_maybe: true } => {
                crate::screens::commander_maybeboard::BOARD_TITLE
            }
            Self::StartsDeck { from_maybe: false } => {
                crate::screens::commander_maybeboard::SCREEN_TITLE
            }
            Self::Suggested { .. } => crate::screens::swipe_select::SUGGESTED_TITLE,
        }
    }
}

/// The building-a-deck hint, which Create and Edit share.
fn building_a_deck() -> Vec<Block> {
    vec![
        bullet(vec![
            emph(deck_form::PROFILE, Role::Primary),
            text(" is what the deck is, "),
            emph(deck_form::TAGS, Role::Primary),
            text(" what it does, "),
            emph(deck_form::TARGETS, Role::Primary),
            text(" what to aim for"),
        ]),
        bullet(vec![text(
            "Deck tags and Oracle tags shape which cards we suggest",
        )]),
    ]
}

/// Which layout a hint describes: the deck page's docks, whether Decks draws its title with a
/// Create deck button beside it (wide) or leaves Create to the dock's `+` (narrow), or whether
/// the swipe screens show a card's details beside it (wide) or behind the eye (narrow).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DeckLayout {
    /// The app, and the web below its breakpoint: the dock holds the pencil,
    /// and the `Cards` pill opens the cards.
    Narrow,
    /// The wide web page: the docks hold edit, then add and remove, the
    /// filter and undo.
    Wide,
}

impl DeckLayout {
    /// The layout at a window that is `wide` or not.
    #[must_use]
    pub const fn at(wide: bool) -> Self {
        if wide { Self::Wide } else { Self::Narrow }
    }
}

/// Whether Decks shows its Tags chip, which the hint names.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TagsChip {
    /// A deck has a tag, so the chip shows.
    Shown,
    /// No deck has a tag, or the decks aren't in yet.
    Absent,
}

impl TagsChip {
    /// The chip for `tags`, every distinct tag across the decks.
    #[must_use]
    pub fn for_tags(tags: &[(String, String)]) -> Self {
        if tags.is_empty() {
            Self::Absent
        } else {
            Self::Shown
        }
    }
}

/// The Decks hint for its `layout`: the wide page starts a deck with the Create deck button
/// beside its title, the app and the narrow web with the dock's `+`.
#[must_use]
pub fn deck_list(layout: DeckLayout) -> HintContent {
    deck_list_with(layout, TagsChip::Shown)
}

/// [`deck_list`] for a page whose Tags chip is `tags`: the hint names it only while it shows.
#[must_use]
pub fn deck_list_with(layout: DeckLayout, tags: TagsChip) -> HintContent {
    let narrow = match tags {
        TagsChip::Shown => vec![text("Color chips and "), key("Tags"), text(" narrow it")],
        TagsChip::Absent => vec![text("Color chips narrow it")],
    };
    let create = match layout {
        DeckLayout::Wide => vec![key("Create deck"), text(" starts a new deck")],
        DeckLayout::Narrow => vec![icon_key(KeyIcon::Plus), text(" starts a new deck")],
    };
    content("Your decks", vec![bullet(narrow), bullet(create)])
}

/// The Add swipe hint's line on Synergy.
fn synergy_line() -> Block {
    bullet(vec![
        icon_key(KeyIcon::Bolt),
        text(" Synergy leads with cards that work with your commander. Off shows every legal card"),
    ])
}

/// The Add swipe hint for its `layout`: every dock key it shows. The narrow screen keeps the card's
/// details behind the eye and the deck behind its count; the wide page shows both beside the card.
#[must_use]
pub fn add_deck_cards(layout: DeckLayout) -> HintContent {
    let mut dock = vec![icon_key(KeyIcon::Refresh), text(" runs the search again")];
    if layout == DeckLayout::Narrow {
        dock.extend([
            text(", "),
            icon_key(KeyIcon::Eye),
            text(" shows the card's details, and the deck count opens the deck"),
        ]);
    }
    content(
        "Swipe to build",
        vec![
            bullet(vec![
                text("Swipe "),
                emph("right", Role::Success),
                text(" adds, "),
                emph("left", Role::Plain),
                text(" skips for a week, "),
                emph("up", Role::Maybe),
                text(" sends to the maybeboard, "),
                emph("down", Role::Plain),
                text(" or "),
                icon_key(KeyIcon::ArrowDown),
                text(" undoes"),
            ]),
            synergy_line(),
            bullet(dock),
        ],
    )
}

/// The Add swipe hint while the pile is the deck's maybeboard, for its `layout`: that pile has no
/// up swipe and no Synergy, a skip only cycles, and Refresh reloads it instead of searching.
fn add_from_maybeboard(layout: DeckLayout) -> HintContent {
    let mut blocks = vec![bullet(vec![
        text("Swipe "),
        emph("right", Role::Success),
        text(" adds, "),
        emph("left", Role::Plain),
        text(" skips, "),
        emph("down", Role::Plain),
        text(" or "),
        icon_key(KeyIcon::ArrowDown),
        text(" undoes"),
    ])];
    if layout == DeckLayout::Narrow {
        blocks.push(bullet(vec![
            icon_key(KeyIcon::Eye),
            text(" shows the card's details, and the deck count opens the deck"),
        ]));
    }
    content("Swipe to build", blocks)
}

/// The Add swipe hint for the pile `source` deals, for its `layout`.
#[must_use]
pub fn add_from(source: Source, layout: DeckLayout) -> HintContent {
    match source {
        Source::Search => add_deck_cards(layout),
        Source::Maybeboard => add_from_maybeboard(layout),
    }
}

/// What the narrow Add dock's Deck button shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DeckButton {
    /// The deck's count against its format's fixed size.
    Count,
    /// A bar chart, for a format with no fixed size.
    Chart,
}

/// [`add_from`] for a dock whose Deck button is `deck`: the chart is named by its icon.
#[must_use]
pub fn add_with(source: Source, layout: DeckLayout, deck: DeckButton) -> HintContent {
    let mut hint = add_from(source, layout);
    if deck == DeckButton::Count || layout == DeckLayout::Wide {
        return hint;
    }
    let mut keys = match source {
        Source::Search => vec![icon_key(KeyIcon::Refresh), text(" runs the search again, ")],
        Source::Maybeboard => Vec::new(),
    };
    keys.extend([
        icon_key(KeyIcon::Eye),
        text(" shows the card's details, and "),
        icon_key(KeyIcon::Chart),
        text(" opens the deck"),
    ]);
    hint.blocks.pop();
    hint.blocks.push(bullet(keys));
    hint
}

/// Whether the Add dock has a place for its Synergy button, which the hint explains.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SynergyButton {
    /// The button shows, or its place is held while the deck loads.
    Shown,
    /// The dock has none, as on a deck with no commander.
    Absent,
}

/// [`add_with`] for a dock whose Synergy button is `synergy`: the hint explains it only while it
/// shows.
#[must_use]
pub fn add_for_dock(
    source: Source,
    layout: DeckLayout,
    deck: DeckButton,
    synergy: SynergyButton,
) -> HintContent {
    let mut hint = add_with(source, layout, deck);
    if synergy == SynergyButton::Absent {
        let line = synergy_line();
        hint.blocks.retain(|block| *block != line);
    }
    hint
}

/// The one hint a visit to a deck's page opens once its deck is in: the cards' while the deck
/// `has_cards`, else the page's own welcome, each only if the user hasn't `seen` it. The other
/// waits for the next visit, so two never open at once.
#[must_use]
pub fn deck_page_hint(has_cards: bool, seen: impl Fn(OneTimeHint) -> bool) -> Option<OneTimeHint> {
    let cards = has_cards.then_some(OneTimeHint::DeckCards);
    cards
        .into_iter()
        .chain([OneTimeHint::FirstDeck])
        .find(|hint| !seen(*hint))
}

/// The first-deck hint for the deck page's `layout`.
#[must_use]
pub fn first_deck(layout: DeckLayout) -> HintContent {
    let blocks = if layout == DeckLayout::Wide {
        vec![
            bullet(vec![
                icon_key(KeyIcon::Plus),
                text(" adds cards and "),
                icon_key(KeyIcon::Minus),
                text(" removes them"),
            ]),
            bullet(vec![
                icon_key(KeyIcon::Funnel),
                text(" filters the cards (its "),
                key("\u{d7}"),
                text(" resets the filter), and "),
                icon_key(KeyIcon::Undo),
                text(" undoes"),
            ]),
            bullet(vec![
                icon_key(KeyIcon::Edit),
                text(" changes the name, format, command zone, tags and targets"),
            ]),
        ]
    } else {
        vec![
            bullet(vec![key("Cards"), text(" browses, adds and removes cards")]),
            bullet(vec![
                icon_key(KeyIcon::Edit),
                text(" changes the name, format, command zone, tags and targets"),
            ]),
        ]
    };
    content("Welcome to your deck", blocks)
}

/// A dialog's content from its title and body.
fn content(title: &str, blocks: Vec<Block>) -> HintContent {
    HintContent {
        title: title.to_owned(),
        blocks,
    }
}

/// The dialog `hint` opens, or `None` for [`OneTimeHint::SwipeSelect`],
/// whose copy depends on its overlay: see [`swipe_select`].
#[must_use]
#[expect(clippy::too_many_lines, reason = "a lookup table, one arm per hint")]
pub fn content_for(hint: OneTimeHint) -> Option<HintContent> {
    Some(match hint {
        OneTimeHint::FirstLogin => welcome(/* ask_to_verify */ true),
        OneTimeHint::Profile => content(
            "Your account",
            vec![
                bullet(vec![
                    text("A row's "),
                    key("?"),
                    text(" says what it does and "),
                    icon_key(KeyIcon::Edit),
                    text(" changes it"),
                ]),
                bullet(vec![
                    emph("Danger zone", Role::Primary),
                    text(" at the bottom deletes your account"),
                ]),
            ],
        ),
        OneTimeHint::Config => content(
            "Settings",
            vec![
                bullet(vec![text("Set how Zwipe looks and which cards it shows")]),
                bullet(vec![text("A row's "), key("?"), text(" says what it does")]),
            ],
        ),
        OneTimeHint::UniversesBeyondExceptions => content(
            "Franchise exceptions",
            vec![line(vec![text(
                "Picked franchises still show while the rest is hidden",
            )])],
        ),
        OneTimeHint::DeckList => deck_list(DeckLayout::Narrow),
        OneTimeHint::FirstDeck => first_deck(DeckLayout::Narrow),
        OneTimeHint::DeckCards => content(
            "Browsing your deck",
            vec![bullet(vec![
                icon_key(KeyIcon::Star),
                text(" marks up to three MVPs, and suggestions lean toward their roles"),
            ])],
        ),
        OneTimeHint::AddDeckCards => add_deck_cards(DeckLayout::Narrow),
        OneTimeHint::RemoveDeckCards => content(
            "Swipe to trim",
            vec![
                bullet(vec![
                    text("Swipe "),
                    emph("right", Role::Error),
                    text(" removes the card"),
                ]),
                bullet(vec![
                    text("Swipe "),
                    emph("left", Role::Plain),
                    text(" keeps it"),
                ]),
                bullet(vec![
                    text("Swipe "),
                    emph("up", Role::Maybe),
                    text(" moves it to the maybeboard, or back"),
                ]),
                bullet(vec![
                    text("Swipe "),
                    emph("down", Role::Plain),
                    text(" or "),
                    icon_key(KeyIcon::ArrowDown),
                    text(" undoes"),
                ]),
                line(vec![
                    icon_key(KeyIcon::Refresh),
                    text(" starts the stack over"),
                ]),
            ],
        ),
        OneTimeHint::Filter => content(
            "Filters",
            vec![
                bullet(vec![
                    icon_key(KeyIcon::Eraser),
                    text(" then "),
                    icon_key(KeyIcon::Check),
                    text(" goes back to the default view"),
                ]),
                bullet(vec![text("Each screen keeps its own filter")]),
            ],
        ),
        OneTimeHint::Import => content(
            "Importing cards",
            vec![
                bullet(vec![
                    text("One card per line: "),
                    example("1 Krenko, Mob Boss"),
                    text(", "),
                    example("4x Lightning Bolt"),
                    text(" or just "),
                    example("Sol Ring"),
                ]),
                bullet(vec![
                    text("A set and number picks the printing: "),
                    example("1 Opt (XLN) 65"),
                ]),
                bullet(vec![text(
                    "Lists from Moxfield, Archidekt or Arena paste in as they are",
                )]),
                bullet(vec![
                    text("An Archidekt link looks like "),
                    example("archidekt.com/decks/1234"),
                ]),
                bullet(vec![text("Importing clears the deck's undo history")]),
            ],
        ),
        OneTimeHint::Export => content(
            "Exporting your deck",
            vec![
                bullet(vec![key("Export"), text(" picks which boards to include")]),
                bullet(vec![icon_key(KeyIcon::Copy), text(" copies the decklist")]),
            ],
        ),
        OneTimeHint::OracleTagDictionary => content(
            "Oracle tags",
            vec![bullet(vec![
                key("Use"),
                text(" adds the tag where you came from"),
            ])],
        ),
        OneTimeHint::OtagExamples => content(
            "Example cards",
            vec![
                bullet(vec![
                    text("Swipe "),
                    emph("left", Role::Plain),
                    text(" for the next card"),
                ]),
                bullet(vec![
                    text("Swipe "),
                    emph("down", Role::Plain),
                    text(" to go back one"),
                ]),
            ],
        ),
        OneTimeHint::CommanderMaybeboard => content(
            "Commander maybeboard",
            vec![
                line(vec![text("Commanders you save land here")]),
                bullet(vec![
                    text("Swipe "),
                    emph("up", Role::Maybe),
                    text(" while picking a commander saves it here"),
                ]),
                bullet(vec![
                    key("Swipe"),
                    text(
                        " deals commanders you haven't saved: left skips, up saves, right starts a deck",
                    ),
                ]),
                bullet(vec![key("Quick add"), text(" searches by name")]),
                bullet(vec![
                    key("Create deck"),
                    text(" starts a deck with that commander"),
                ]),
                bullet(vec![key("Remove"), text(" takes it off the list")]),
            ],
        ),
        OneTimeHint::Commanders => commanders_hint(),
        OneTimeHint::SuggestedCommanders => content(
            "Playstyle",
            vec![
                line(vec![text("Counts every deck you own, in any format")]),
                line(vec![
                    text("Suggested commanders are on "),
                    key("Commanders"),
                ]),
            ],
        ),
        OneTimeHint::Activity => content(
            "Activity",
            vec![
                bullet(vec![text("Counts run since you joined")]),
                bullet(vec![
                    key("Removed"),
                    text(" is cards you added, then took out"),
                ]),
                bullet(vec![
                    key("Last year"),
                    text(
                        ": a stronger color is a busier day, and a lit square is one of your biggest",
                    ),
                ]),
            ],
        ),
        OneTimeHint::SetList => content(
            set_list::TITLE,
            vec![
                bullet(vec![
                    emph(set_list::YEARS_TITLE, Role::Primary),
                    text(" picks which years show"),
                ]),
                bullet(vec![
                    emph(set_list::PREVIEWS, Role::Primary),
                    text(" marks a set that isn't fully revealed yet"),
                ]),
            ],
        ),
        OneTimeHint::CreateDeck | OneTimeHint::EditDeck => {
            content("Building a deck", building_a_deck())
        }
        OneTimeHint::SwipeSelect => return None,
    })
}

/// The Swipe select bullet for an up swipe, which saves to the commander maybeboard.
fn up_saves() -> Block {
    bullet(vec![
        text("Swipe "),
        emph("up", Role::Maybe),
        text(" saves it to your commander maybeboard"),
    ])
}

/// The Swipe select hint, which changes with its overlay and, for the suggested deal, with where
/// `layout` puts the card's details.
#[must_use]
pub fn swipe_select(mode: SwipeSelectMode, layout: DeckLayout) -> HintContent {
    let mut blocks = match mode {
        SwipeSelectMode::Suggested { .. } => vec![
            bullet(vec![
                text("Swipe "),
                emph("right", Role::Success),
                text(" starts a deck with that commander"),
            ]),
            bullet(vec![
                text("Swipe "),
                emph("left", Role::Plain),
                text(" skips it for a week"),
            ]),
        ],
        SwipeSelectMode::StartsDeck { .. } => vec![
            bullet(vec![
                text("Swipe "),
                emph("left", Role::Plain),
                text(" skips it"),
            ]),
            up_saves(),
            bullet(vec![
                text("Swipe "),
                emph("right", Role::Success),
                text(" starts a new deck with that commander"),
            ]),
        ],
        SwipeSelectMode::Picking(noun) => vec![
            bullet(vec![
                text("Swipe "),
                emph("right", Role::Success),
                text(&format!(" picks that {noun}")),
            ]),
            bullet(vec![
                text("Swipe "),
                emph("left", Role::Plain),
                text(" skips it"),
            ]),
        ],
    };
    // Up saves only where the pile holds commanders: not for a background
    // or a signature spell. From the maybeboard it already sits between
    // left and right.
    let no_commanders = [Slot::Background, Slot::SignatureSpell].map(|slot| slot.noun(None));
    let up_listed = match mode {
        SwipeSelectMode::Picking(noun) => no_commanders.contains(&noun),
        SwipeSelectMode::StartsDeck { .. } => true,
        SwipeSelectMode::Suggested { .. } => false,
    };
    if !up_listed {
        blocks.push(up_saves());
    }
    blocks.push(bullet(vec![
        text("Swipe "),
        emph("down", Role::Plain),
        text(" or "),
        icon_key(KeyIcon::ArrowDown),
        text(" undoes the last swipe"),
    ]));
    blocks.push(line(vec![
        icon_key(KeyIcon::Refresh),
        text(" starts the stack over"),
    ]));
    let title = match mode {
        SwipeSelectMode::Suggested { has_filter } => {
            let why = match layout {
                DeckLayout::Narrow => vec![
                    text("Best fit first. "),
                    icon_key(KeyIcon::Eye),
                    text(" shows why"),
                ],
                DeckLayout::Wide => vec![text(
                    "Best fit first. Card details show why each one was suggested",
                )],
            };
            blocks.push(line(vec![
                icon_key(KeyIcon::Bolt),
                text(" off shows the most popular first"),
            ]));
            blocks.push(line(why));
            if has_filter {
                blocks.push(line(vec![
                    icon_key(KeyIcon::Funnel),
                    text(" narrows what it deals"),
                ]));
            }
            mode.title()
        }
        SwipeSelectMode::Picking(_) | SwipeSelectMode::StartsDeck { .. } => {
            blocks.push(line(vec![text("Most-played first")]));
            mode.title()
        }
    };
    content(title, blocks)
}

/// The Commanders screen at a glance: its two lists, Show more, and Swipe with its directions.
/// The rest of each row's and list's controls are in the guide.
fn commanders_hint() -> HintContent {
    content(
        "Commanders",
        vec![
            bullet(vec![key("Maybeboard"), text(" holds saved commanders")]),
            bullet(vec![
                key("Suggested"),
                text(" ranks the 10 that fit your decks best, and "),
                key("Show more"),
                text(" adds 10 more, once"),
            ]),
            bullet(vec![key("Swipe"), text(" deals the suggested ones")]),
            bullet(vec![
                emph("right", Role::Success),
                text(" starts a deck, "),
                emph("up", Role::Maybe),
                text(" saves, "),
                emph("left", Role::Plain),
                text(" skips"),
            ]),
        ],
    )
}

/// [`content_for`] for an account whose email is verified (`email_verified`) or not: a verified
/// account's welcome leaves out verifying it. Every other hint reads the same.
#[must_use]
pub fn content_for_user(hint: OneTimeHint, email_verified: bool) -> Option<HintContent> {
    if hint == OneTimeHint::FirstLogin {
        return Some(welcome(!email_verified));
    }
    content_for(hint)
}

/// Home's welcome, with the line that asks to verify the email when `ask_to_verify`.
fn welcome(ask_to_verify: bool) -> HintContent {
    use crate::screens::home;
    let mut blocks = vec![
        bullet(vec![text(
            "Pick a card in the hand to hold it, pick it again for a closer look",
        )]),
        bullet(vec![key(home::NEW_DECK), text(" starts a deck")]),
        bullet(vec![
            icon_key(KeyIcon::Person),
            text(" Account, "),
            icon_key(KeyIcon::Cog),
            text(" Settings, "),
            icon_key(KeyIcon::Palette),
            text(" Theme"),
        ]),
    ];
    if ask_to_verify {
        blocks.push(bullet(vec![
            emph("Verify your email", Role::Warning),
            text(" in Account to lift the deck and card limits"),
        ]));
    }
    content("Welcome to Zwipe", blocks)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::deck::form::Slot;

    #[test]
    fn the_commanders_swipe_is_titled_by_its_from_chip() {
        assert_eq!(
            SwipeSelectMode::StartsDeck { from_maybe: false }.title(),
            "Commanders"
        );
        assert_eq!(
            SwipeSelectMode::StartsDeck { from_maybe: true }.title(),
            "Maybeboard"
        );
        assert_eq!(
            SwipeSelectMode::Picking("partner").title(),
            "Pick a partner"
        );
        assert_eq!(
            SwipeSelectMode::Suggested { has_filter: true }.title(),
            "Commanders"
        );
    }

    #[test]
    fn every_hint_but_swipe_select_has_its_dialog() {
        for hint in OneTimeHint::ALL {
            let content = content_for(hint);
            if hint == OneTimeHint::SwipeSelect {
                assert!(content.is_none(), "built per overlay");
                continue;
            }
            let content = content.unwrap();
            assert!(
                !content.title.is_empty() && !content.blocks.is_empty(),
                "{hint:?}"
            );
        }
    }

    #[test]
    fn create_and_edit_share_their_copy() {
        assert_eq!(
            content_for(OneTimeHint::CreateDeck),
            content_for(OneTimeHint::EditDeck)
        );
    }

    #[test]
    fn a_verified_account_s_welcome_leaves_out_verifying_the_email() {
        let lines = |verified| -> Vec<String> {
            content_for_user(OneTimeHint::FirstLogin, verified)
                .unwrap()
                .blocks
                .iter()
                .map(Block::plain)
                .collect()
        };
        let verify = "Verify your email in Account to lift the deck and card limits".to_owned();
        assert!(
            lines(false).contains(&verify),
            "an unverified account is told"
        );
        assert!(!lines(true).contains(&verify), "a verified one is not");
        assert_eq!(lines(true).len(), 3);
        assert_eq!(
            content_for_user(OneTimeHint::Profile, true),
            content_for(OneTimeHint::Profile),
            "every other hint reads the same"
        );
    }

    #[test]
    fn the_welcome_names_create_deck_as_its_button_does() {
        let all = content_for(OneTimeHint::FirstLogin).unwrap().plain();
        assert!(all.contains(crate::screens::home::NEW_DECK), "{all}");
    }

    #[test]
    fn home_s_hint_is_short_and_plain() {
        let welcome = content_for(OneTimeHint::FirstLogin).unwrap();
        assert_eq!(welcome.title, "Welcome to Zwipe");
        let lines: Vec<String> = welcome.blocks.iter().map(Block::plain).collect();
        assert_eq!(
            lines,
            [
                "Pick a card in the hand to hold it, pick it again for a closer look",
                "Create deck starts a deck",
                "person Account, cog Settings, palette Theme",
                "Verify your email in Account to lift the deck and card limits",
            ]
        );
    }

    #[test]
    fn from_the_maybeboard_left_skips_up_saves_and_right_starts_a_deck() {
        let hint = swipe_select(
            SwipeSelectMode::StartsDeck { from_maybe: true },
            DeckLayout::Narrow,
        );
        assert_eq!(hint.title, "Maybeboard", "the swipe's own title");
        let lines: Vec<String> = hint.blocks.iter().take(4).map(Block::plain).collect();
        assert_eq!(
            lines,
            [
                "Swipe left skips it",
                "Swipe up saves it to your commander maybeboard",
                "Swipe right starts a new deck with that commander",
                "Swipe down or arrow-down undoes the last swipe",
            ],
        );
    }

    #[test]
    fn the_deck_hints_fit_a_small_phone_and_leave_the_rest_to_their_guides() {
        let plain = |c: HintContent| c.blocks.iter().map(Block::plain).collect::<Vec<String>>();
        assert_eq!(
            plain(first_deck(DeckLayout::Narrow)),
            [
                "Cards browses, adds and removes cards",
                "pencil changes the name, format, command zone, tags and targets",
            ]
        );
        assert_eq!(
            plain(content_for(OneTimeHint::DeckCards).unwrap()),
            ["star marks up to three MVPs, and suggestions lean toward their roles",]
        );
        assert_eq!(
            plain(content_for(OneTimeHint::AddDeckCards).unwrap()),
            [
                "Swipe right adds, left skips for a week, up sends to the maybeboard, down or arrow-down undoes",
                "bolt Synergy leads with cards that work with your commander. Off shows every legal card",
                "refresh runs the search again, eye shows the card's details, and the deck count opens the deck",
            ]
        );
        for hint in [
            OneTimeHint::FirstDeck,
            OneTimeHint::DeckCards,
            OneTimeHint::AddDeckCards,
        ] {
            assert!(
                crate::hint::guide::one_time_slug(hint).is_some(),
                "{hint:?}'s See guide carries the rest"
            );
        }
    }

    #[test]
    fn the_wide_add_hint_leaves_out_the_eye_and_deck_count_it_shows_beside_the_card() {
        let last = |layout| add_deck_cards(layout).blocks.last().map(Block::plain);
        assert_eq!(
            last(DeckLayout::Wide).as_deref(),
            Some("refresh runs the search again")
        );
        assert_eq!(
            last(DeckLayout::Narrow).as_deref(),
            Some(
                "refresh runs the search again, eye shows the card's details, and the deck count opens the deck"
            ),
        );
    }

    #[test]
    fn the_maybe_pile_s_add_hint_holds_only_what_is_true_there() {
        assert_eq!(
            add_from(Source::Maybeboard, DeckLayout::Narrow).plain(),
            [
                "Swipe right adds, left skips, down or arrow-down undoes",
                "eye shows the card's details, and the deck count opens the deck",
            ]
            .join("\n")
        );
        assert_eq!(
            add_from(Source::Maybeboard, DeckLayout::Wide).plain(),
            "Swipe right adds, left skips, down or arrow-down undoes"
        );
        for layout in [DeckLayout::Narrow, DeckLayout::Wide] {
            assert_eq!(add_from(Source::Search, layout), add_deck_cards(layout));
        }
    }

    #[test]
    fn the_add_hint_explains_synergy_only_where_its_button_shows() {
        for layout in [DeckLayout::Narrow, DeckLayout::Wide] {
            for deck in [DeckButton::Count, DeckButton::Chart] {
                let with = add_for_dock(Source::Search, layout, deck, SynergyButton::Shown);
                assert_eq!(with, add_with(Source::Search, layout, deck));
                assert_eq!(
                    with.blocks[1].plain(),
                    "bolt Synergy leads with cards that work with your commander. Off shows every legal card"
                );
                let without = add_for_dock(Source::Search, layout, deck, SynergyButton::Absent);
                assert!(!without.plain().contains("Synergy"), "{without:?}");
                assert_eq!(
                    without.blocks,
                    [with.blocks[0].clone(), with.blocks[2].clone()],
                    "only that line goes"
                );
            }
        }
    }

    #[test]
    fn the_decks_hint_names_tags_only_once_a_deck_has_one() {
        let tagged = [("aggro".to_owned(), "Aggro".to_owned())];
        for layout in [DeckLayout::Narrow, DeckLayout::Wide] {
            let with = deck_list_with(layout, TagsChip::for_tags(&tagged));
            assert_eq!(with, deck_list(layout));
            assert_eq!(with.blocks[0].plain(), "Color chips and Tags narrow it");
            let without = deck_list_with(layout, TagsChip::for_tags(&[]));
            assert_eq!(without.blocks[0].plain(), "Color chips narrow it");
            assert_eq!(without.blocks[1..], with.blocks[1..]);
        }
    }

    #[test]
    fn the_add_hint_names_the_chart_on_a_deck_with_no_fixed_size() {
        let last = |source, layout, deck| {
            let hint = add_with(source, layout, deck);
            assert_eq!(hint.blocks.len(), add_from(source, layout).blocks.len());
            hint.blocks.last().map(Block::plain)
        };
        let narrow = |source| last(source, DeckLayout::Narrow, DeckButton::Chart);
        assert_eq!(
            narrow(Source::Search).as_deref(),
            Some(
                "refresh runs the search again, eye shows the card's details, and chart opens the deck"
            )
        );
        assert_eq!(
            narrow(Source::Maybeboard).as_deref(),
            Some("eye shows the card's details, and chart opens the deck")
        );
        for source in [Source::Search, Source::Maybeboard] {
            assert_eq!(
                add_with(source, DeckLayout::Narrow, DeckButton::Count),
                add_from(source, DeckLayout::Narrow)
            );
            assert_eq!(
                add_with(source, DeckLayout::Wide, DeckButton::Chart),
                add_from(source, DeckLayout::Wide),
                "the wide page has no Deck button"
            );
        }
    }

    #[test]
    fn up_saves_only_where_the_pile_holds_commanders() {
        let says_up = |mode| {
            swipe_select(mode, DeckLayout::Narrow)
                .blocks
                .iter()
                .any(|b| b.plain().starts_with("Swipe up"))
        };
        assert!(says_up(SwipeSelectMode::Picking(Slot::Partner.noun(None))));
        assert!(says_up(SwipeSelectMode::Suggested { has_filter: false }));
        assert!(!says_up(SwipeSelectMode::Picking(
            Slot::Background.noun(None)
        )));
        assert!(!says_up(SwipeSelectMode::Picking(
            Slot::SignatureSpell.noun(None)
        )));
    }

    #[test]
    fn the_sets_hint_names_year_and_previews_in_the_accent() {
        let sets = content_for(OneTimeHint::SetList).unwrap();
        assert_eq!(sets.title, "Sets");
        assert_eq!(
            sets.plain(),
            [
                "Year picks which years show",
                "Previews marks a set that isn't fully revealed yet",
            ]
            .join("\n")
        );
        assert!(
            sets.blocks.iter().all(|b| matches!(b, Block::Bullet(_))),
            "two bullets: {sets:?}"
        );
        assert_eq!(sets.blocks[0].spans()[0], emph("Year", Role::Primary));
        assert_eq!(sets.blocks[1].spans()[0], emph("Previews", Role::Primary));
    }

    #[test]
    fn the_hints_name_the_shipped_controls() {
        let welcome = content_for(OneTimeHint::FirstLogin).unwrap();
        assert_eq!(welcome.blocks[1].plain(), "Create deck starts a deck");
        let decks = content_for(OneTimeHint::DeckList).unwrap();
        assert_eq!(
            decks.blocks[0].plain(),
            "Color chips and Tags narrow it",
            "the color row has no label, so the hint names its chips"
        );
        assert_eq!(decks.blocks[1].plain(), "plus starts a new deck");
        assert_eq!(
            decks.blocks[1].spans()[0],
            icon_key(KeyIcon::Plus),
            "the add button is an icon, so its key is the icon alone"
        );
        let wide = deck_list(DeckLayout::Wide);
        assert_eq!(wide.blocks[1].plain(), "Create deck starts a new deck");
        assert_eq!(
            wide.blocks[1].spans()[0],
            key("Create deck"),
            "a text button keeps its word"
        );
        let deck = content_for(OneTimeHint::FirstDeck).unwrap();
        assert_eq!(
            deck.blocks[1].plain(),
            "pencil changes the name, format, command zone, tags and targets"
        );
        let export = content_for(OneTimeHint::Export).unwrap();
        assert_eq!(export.blocks[1].plain(), "copy copies the decklist");
        let account = content_for(OneTimeHint::Profile).unwrap();
        assert_eq!(
            account.blocks[1].plain(),
            "Danger zone at the bottom deletes your account"
        );
    }

    #[test]
    fn the_wide_deck_hint_shows_the_docks_icons_and_no_cards_pill() {
        let wide = first_deck(DeckLayout::Wide);
        assert_eq!(
            wide.blocks[0].plain(),
            "plus adds cards and minus removes them"
        );
        assert_eq!(wide.blocks[0].spans()[0], icon_key(KeyIcon::Plus));
        assert_eq!(wide.blocks[0].spans()[2], icon_key(KeyIcon::Minus));
        assert!(
            wide.blocks
                .iter()
                .all(|b| !b.spans().contains(&key("Cards"))),
            "the wide page has no Cards pill"
        );
        let narrow = first_deck(DeckLayout::Narrow);
        assert_eq!(narrow.blocks[0].spans()[0], key("Cards"));
        assert_eq!(content_for(OneTimeHint::FirstDeck), Some(narrow));
    }

    #[test]
    fn the_suggested_swipe_reads_as_the_deal_does() {
        let suggested = swipe_select(
            SwipeSelectMode::Suggested { has_filter: true },
            DeckLayout::Narrow,
        );
        let lines: Vec<String> = suggested.blocks.iter().map(Block::plain).collect();
        assert!(
            lines
                .iter()
                .all(|l| !l.contains("100 deep") && !l.contains("one color identity")),
            "{lines:?}"
        );
        assert_eq!(
            lines.get(lines.len().saturating_sub(2)).map(String::as_str),
            Some("Best fit first. eye shows why")
        );
        assert_eq!(
            lines.last().map(String::as_str),
            Some("funnel narrows what it deals")
        );
        assert!(
            lines.contains(&"Swipe down or arrow-down undoes the last swipe".to_string())
                && lines.contains(&"refresh starts the stack over".to_string()),
            "names the dock's undo key and refresh: {lines:?}"
        );
        let wide = swipe_select(
            SwipeSelectMode::Suggested { has_filter: true },
            DeckLayout::Wide,
        );
        let wide: Vec<String> = wide.blocks.iter().map(Block::plain).collect();
        assert!(wide.iter().all(|l| !l.contains("eye")), "{wide:?}");
        assert!(
            wide.iter()
                .any(|l| l.ends_with("Card details show why each one was suggested")),
            "{wide:?}"
        );
    }

    #[test]
    fn swipe_select_names_its_slot_or_the_suggested_mode() {
        let picking = swipe_select(
            SwipeSelectMode::Picking(Slot::Partner.noun(None)),
            DeckLayout::Narrow,
        );
        assert_eq!(picking.title, "Pick a partner");
        assert_eq!(picking.blocks[0].plain(), "Swipe right picks that partner");
        let suggested = swipe_select(
            SwipeSelectMode::Suggested { has_filter: true },
            DeckLayout::Narrow,
        );
        assert_eq!(suggested.title, "Commanders");
        assert_eq!(suggested.blocks.len(), 8);
        assert_eq!(suggested.blocks[7].plain(), "funnel narrows what it deals");
        assert_eq!(suggested.blocks[7].spans()[0], icon_key(KeyIcon::Funnel));
        assert_eq!(
            swipe_select(
                SwipeSelectMode::Suggested { has_filter: false },
                DeckLayout::Narrow
            )
            .blocks
            .len(),
            7
        );
        assert_eq!(
            swipe_select(
                SwipeSelectMode::Picking(Slot::SignatureSpell.noun(None)),
                DeckLayout::Narrow
            )
            .blocks[0]
                .plain(),
            "Swipe right picks that signature spell"
        );
    }

    #[test]
    fn the_commanders_hint_keeps_what_a_glance_needs_and_leaves_the_rest_to_the_guide() {
        let commanders = content_for(OneTimeHint::Commanders).unwrap();
        let lines: Vec<String> = commanders.blocks.iter().map(Block::plain).collect();
        assert_eq!(
            lines.len(),
            4,
            "four bullets fit a phone without scrolling: {lines:?}"
        );
        for kept in ["Maybeboard", "Suggested", "Show more", "Swipe", "right"] {
            assert!(
                lines.iter().any(|l| l.contains(kept)),
                "{kept} stays: {lines:?}"
            );
        }
        for dropped in ["Create deck", "Remove", "Quick add", "narrows"] {
            assert!(
                !lines.iter().any(|l| l.contains(dropped)),
                "{dropped} is the guide's: {lines:?}"
            );
        }
        assert!(
            crate::hint::guide::one_time_slug(OneTimeHint::Commanders).is_some(),
            "its See guide carries the rest"
        );
    }

    #[test]
    fn the_welcome_playstyle_and_commanders_hints_send_suggestions_to_commanders() {
        let plain = |c: HintContent| c.blocks.iter().map(Block::plain).collect::<Vec<String>>();
        let welcome = plain(content_for_user(OneTimeHint::FirstLogin, true).unwrap());
        assert!(
            welcome
                .first()
                .is_some_and(|hand| hand.contains("Pick a card in the hand")),
            "{welcome:?}"
        );
        let playstyle = content_for(OneTimeHint::SuggestedCommanders).unwrap();
        assert_eq!(playstyle.title, "Playstyle");
        assert_eq!(
            plain(playstyle).last().map(String::as_str),
            Some("Suggested commanders are on Commanders")
        );
        let commanders = content_for(OneTimeHint::Commanders).unwrap();
        assert_eq!(commanders.title, "Commanders");
        let lines = plain(commanders);
        assert_eq!(
            lines.first().map(String::as_str),
            Some("Maybeboard holds saved commanders")
        );
        assert_eq!(
            lines.get(1).map(String::as_str),
            Some(
                "Suggested ranks the 10 that fit your decks best, and Show more adds 10 more, once"
            )
        );
        let swipe = lines
            .iter()
            .position(|l| l.starts_with("Swipe "))
            .and_then(|i| lines.get(i..i.saturating_add(2)));
        assert_eq!(
            swipe,
            Some(
                &[
                    "Swipe deals the suggested ones".to_owned(),
                    "right starts a deck, up saves, left skips".to_owned(),
                ][..]
            ),
            "Swipe's bullet names what each list deals, then the directions"
        );
    }
}
