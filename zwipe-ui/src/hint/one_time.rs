//! The one-time hints: the dialog each [`OneTimeHint`] opens the first
//! time a user reaches its screen, word for word as the app shows it.
//!
//! Whether a user has seen one is the server's to record, under
//! [`OneTimeHint::key`]; this module only holds what the dialogs say.

use zwipe_core::domain::user::hints::OneTimeHint;

use super::{Block, HintContent, KeyIcon, Role, bullet, emph, example, icon_key, key, line, text};
use crate::deck::form::Slot;
use crate::screens::set_list;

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
    /// suggested ranking takes its own, and a command-zone pick says what it picks.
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
            emph("Profile", Role::Primary),
            text(" is what the deck is, "),
            emph("Tags", Role::Primary),
            text(" what it does, "),
            emph("Budget", Role::Primary),
            text(" what it may cost"),
        ]),
        bullet(vec![text(
            "Deck tags and Oracle tags shape which cards we suggest",
        )]),
        bullet(vec![
            text("A field's "),
            key("?"),
            text(" says what it does"),
        ]),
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

/// The Decks hint for its `layout`: the wide page starts a deck with the Create deck button
/// beside its title, the app and the narrow web with the dock's `+`.
#[must_use]
pub fn deck_list(layout: DeckLayout) -> HintContent {
    let create = match layout {
        DeckLayout::Wide => vec![key("Create deck"), text(" starts a new deck")],
        DeckLayout::Narrow => vec![
            text("The "),
            icon_key(KeyIcon::Plus),
            text(" at the bottom right starts a new deck"),
        ],
    };
    content(
        "Your decks",
        vec![
            bullet(vec![text("Pick a deck to open it")]),
            bullet(vec![
                key("Group"),
                text(" groups the list by format, color or tag, and "),
                key("Sort"),
                text(
                    " orders it by name, size, format, last change or price, ascending or descending",
                ),
            ]),
            bullet(vec![
                text("The color chips and "),
                key("Tags"),
                text(" narrow it"),
            ]),
            bullet(create),
        ],
    )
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
            bullet(vec![
                emph("From", Role::Primary),
                text(" picks where the cards come from: Search or the maybeboard"),
            ]),
            bullet(vec![
                icon_key(KeyIcon::Bolt),
                text(
                    " Synergy leads with cards that work with your commander. Off shows every legal card",
                ),
            ]),
            bullet(dock),
        ],
    )
}

/// The first-deck hint for the deck page's `layout`.
#[must_use]
pub fn first_deck(layout: DeckLayout) -> HintContent {
    let mut blocks = if layout == DeckLayout::Wide {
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
                text("In the dock, "),
                icon_key(KeyIcon::Edit),
                text(" changes the name, format, command zone, tags and targets"),
            ]),
        ]
    };
    blocks.extend([
        bullet(vec![
            icon_key(KeyIcon::More),
            text(
                " beside the name shares, buys, clones, imports, exports, clears skips and deletes",
            ),
        ]),
        bullet(vec![text(
            "Warnings flag rule problems, each with a quick fix",
        )]),
    ]);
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
                "Tap a franchise to keep showing its cards while the rest of Universes Beyond is hidden",
            )])],
        ),
        OneTimeHint::DeckList => deck_list(DeckLayout::Narrow),
        OneTimeHint::FirstDeck => first_deck(DeckLayout::Narrow),
        OneTimeHint::DeckCards => content(
            "Browsing your deck",
            vec![
                line(vec![text("Pick a row for details, quantity and printings")]),
                bullet(vec![
                    key("Group"),
                    text(" groups the rows and "),
                    key("Boards"),
                    text(" picks main, maybe or side"),
                ]),
                bullet(vec![
                    text("In the bar, "),
                    icon_key(KeyIcon::Edit),
                    text(" edits the deck, "),
                    icon_key(KeyIcon::Plus),
                    text(" adds, "),
                    icon_key(KeyIcon::Minus),
                    text(" removes, "),
                    icon_key(KeyIcon::Funnel),
                    text(" filters and "),
                    icon_key(KeyIcon::Undo),
                    text(" undoes"),
                ]),
                bullet(vec![
                    icon_key(KeyIcon::Star),
                    text(" marks up to three MVPs, and suggestions lean toward their roles"),
                ]),
            ],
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
                    text(
                        " moves it between mainboard and maybeboard; a sideboard card goes to the maybeboard",
                    ),
                ]),
                bullet(vec![
                    text("Swipe "),
                    emph("down", Role::Plain),
                    text(" or "),
                    icon_key(KeyIcon::ArrowDown),
                    text(" undoes the last swipe, even at the end of the stack"),
                ]),
                line(vec![
                    emph("From", Role::Primary),
                    text(" picks which board you are trimming: Main, Maybe or Side"),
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
                    text("Picks which cards show: the ones dealt to "),
                    emph("swipe", Role::Primary),
                    text(", or the deck's cards in the list"),
                ]),
                bullet(vec![
                    text("Open a section to set name, mana, type, color, "),
                    emph("Oracle tags", Role::Primary),
                    text(" and more. Stack as many as you want"),
                ]),
                bullet(vec![
                    icon_key(KeyIcon::Check),
                    text(" uses it. "),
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
                    text("Paste a decklist, or switch "),
                    key("From"),
                    text(" to an Archidekt deck link, like "),
                    example("archidekt.com/decks/1234"),
                ]),
                bullet(vec![
                    text("A decklist is one card per line, with or without a count: "),
                    example("1 Krenko, Mob Boss"),
                    text(", "),
                    example("4x Lightning Bolt"),
                    text(" or just "),
                    example("Sol Ring"),
                ]),
                bullet(vec![
                    text("A set and number after the name picks that printing: "),
                    example("1 Opt (XLN) 65"),
                ]),
                bullet(vec![text(
                    "Lists copied from Moxfield, Archidekt or Arena paste in as they are",
                )]),
                bullet(vec![
                    key("Archidekt"),
                    text(" also sets the deck's format and commander, if the deck has none yet"),
                ]),
                bullet(vec![
                    key("Add"),
                    text(" keeps your current cards. "),
                    key("Replace"),
                    text(" swaps the board's contents"),
                ]),
                bullet(vec![key("Board"), text(" picks where the cards go")]),
                bullet(vec![text("Importing clears the deck's undo history")]),
            ],
        ),
        OneTimeHint::Export => content(
            "Exporting your deck",
            vec![
                bullet(vec![key("Export"), text(" picks which boards to include")]),
                bullet(vec![
                    text("The "),
                    icon_key(KeyIcon::Copy),
                    text(" at the bottom right puts the decklist on your clipboard"),
                ]),
            ],
        ),
        OneTimeHint::OracleTagDictionary => content(
            "Oracle tags",
            vec![
                bullet(vec![
                    text("Pick a "),
                    key("letter"),
                    text(" to browse, or "),
                    emph("search", Role::Primary),
                    text(" by name or description"),
                ]),
                bullet(vec![
                    key("Examples"),
                    text(" shows real cards with that tag"),
                ]),
                bullet(vec![key("Use"), text(" adds the tag where you came from")]),
                bullet(vec![text("Some tags have no description yet")]),
            ],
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
                line(vec![text(
                    "Your colors, card roles, top Oracle tags and staples from every deck you own in any format",
                )]),
                line(vec![
                    text("Suggested commanders are on "),
                    key("Commanders"),
                ]),
            ],
        ),
        OneTimeHint::Activity => content(
            "Activity",
            vec![
                bullet(vec![text(
                    "The counts at the top are your own decks, searches and swipes since you joined, live once they load",
                )]),
                bullet(vec![
                    text("The bars under them are what the cards dealt to your decks came to: "),
                    key("Added"),
                    text(" and "),
                    key("Maybeboard"),
                    text(" you kept, "),
                    key("Skipped"),
                    text(" you passed on, and "),
                    key("Removed"),
                    text(" you later took out"),
                ]),
                bullet(vec![
                    key("Card roles"),
                    text(" and "),
                    key("Oracle tags"),
                    text(" split each one's dealt cards the same way in one bar, with its "),
                    key("Removed"),
                    text(" share beside it"),
                ]),
                bullet(vec![
                    key("Most skipped"),
                    text(" lists cards you skip that other players usually keep"),
                ]),
                bullet(vec![
                    key("Last year"),
                    text(
                        " is your swipes and searches each day, a stronger color for a busier day",
                    ),
                ]),
                bullet(vec![text(
                    "A lit square is one of your biggest days. Select a square to see its counts",
                )]),
                line(vec![
                    text("Each section's "),
                    key("?"),
                    text(" explains it"),
                ]),
            ],
        ),
        OneTimeHint::SetList => content(
            set_list::TITLE,
            vec![
                bullet(vec![text("Every Magic set, newest first, grouped by year")]),
                bullet(vec![text("Pick a set to swipe through its cards")]),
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
                    text("Best fit first, and it keeps dealing as you swipe. "),
                    icon_key(KeyIcon::Eye),
                    text(" shows why each one was suggested"),
                ],
                DeckLayout::Wide => vec![text(
                    "Best fit first, and it keeps dealing as you swipe. Card details show why each one was suggested",
                )],
            };
            blocks.push(line(why));
            if has_filter {
                blocks.push(line(vec![
                    icon_key(KeyIcon::Funnel),
                    text(" narrows what it deals"),
                ]));
            }
            "Suggested commanders"
        }
        SwipeSelectMode::Picking(_) | SwipeSelectMode::StartsDeck { .. } => {
            blocks.push(line(vec![
                text("Most-played first. "),
                icon_key(KeyIcon::Funnel),
                text(" narrows by color or anything else"),
            ]));
            mode.title()
        }
    };
    content(title, blocks)
}

/// The Commanders screen at a glance: its two lists, Show more, Swipe with its directions and
/// From. The rest of each row's and list's controls are in the guide.
fn commanders_hint() -> HintContent {
    content(
        "Commanders",
        vec![
            bullet(vec![
                key("Maybeboard"),
                text(" holds the commanders you save"),
            ]),
            bullet(vec![
                key("Suggested"),
                text(" ranks the 10 that fit your decks best, and "),
                key("Show more"),
                text(" adds 10 more, once"),
            ]),
            bullet(vec![
                key("Swipe"),
                text(
                    " deals Suggested's ranking, and on Maybeboard deals commanders you haven't saved",
                ),
            ]),
            bullet(vec![
                emph("right", Role::Success),
                text(" starts a deck, "),
                emph("up", Role::Maybe),
                text(" saves, "),
                emph("left", Role::Plain),
                text(" skips"),
            ]),
            bullet(vec![
                key("From"),
                text(" on the Maybeboard's Swipe switches to your saved commanders"),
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
    let latest = format!(" shows your latest {}. ", number_word(home::LATEST_DECKS));
    let mut blocks = vec![
        bullet(vec![text(
            "The hand deals your last deck, a suggested commander, the featured card and more. Pick one to hold it, pick it again for a closer look",
        )]),
        bullet(vec![
            key(home::ACTIVITY),
            text(" counts your swipes and "),
            key(home::PLAYSTYLE),
            text(" shows the colors your decks lean on"),
        ]),
        bullet(vec![
            key(home::RECENT_DECKS),
            text(&latest),
            key(home::NEW_DECK),
            text(" starts one; the "),
            key("Decks"),
            text(" page in the nav has the full list"),
        ]),
        bullet(vec![
            key(home::THIS_WEEK),
            text(" charts your swipes by day, and "),
            key(home::EXPLORE),
            text(" has what's new"),
        ]),
        bullet(vec![
            icon_key(KeyIcon::Person),
            text(" Account has your email and password, "),
            icon_key(KeyIcon::Cog),
            text(" Settings sets which cards show, and "),
            icon_key(KeyIcon::Palette),
            text(" picks your theme"),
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

/// A small count as a word, as copy reads it: "three". Past nine, the digits.
fn number_word(n: usize) -> String {
    const WORDS: [&str; 10] = [
        "zero", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine",
    ];
    WORDS
        .get(n)
        .map_or_else(|| n.to_string(), |word| (*word).to_owned())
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
            "Suggested commanders"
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
        assert_eq!(lines(true).len(), 5);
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
                "The hand deals your last deck, a suggested commander, the featured card and more. Pick one to hold it, pick it again for a closer look",
                "Activity counts your swipes and Playstyle shows the colors your decks lean on",
                "Recent decks shows your latest three. Create deck starts one; the Decks page in the nav has the full list",
                "This week charts your swipes by day, and Explore has what's new",
                "person Account has your email and password, cog Settings sets which cards show, and palette picks your theme",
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
                "In the dock, pencil changes the name, format, command zone, tags and targets",
                "more beside the name shares, buys, clones, imports, exports, clears skips and deletes",
                "Warnings flag rule problems, each with a quick fix",
            ]
        );
        assert_eq!(
            plain(content_for(OneTimeHint::DeckCards).unwrap()),
            [
                "Pick a row for details, quantity and printings",
                "Group groups the rows and Boards picks main, maybe or side",
                "In the bar, pencil edits the deck, plus adds, minus removes, funnel filters and undo undoes",
                "star marks up to three MVPs, and suggestions lean toward their roles",
            ]
        );
        assert_eq!(
            plain(content_for(OneTimeHint::AddDeckCards).unwrap()),
            [
                "Swipe right adds, left skips for a week, up sends to the maybeboard, down or arrow-down undoes",
                "From picks where the cards come from: Search or the maybeboard",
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
                "Every Magic set, newest first, grouped by year",
                "Pick a set to swipe through its cards",
                "Year picks which years show",
                "Previews marks a set that isn't fully revealed yet",
            ]
            .join("\n")
        );
        assert!(
            sets.blocks.iter().all(|b| matches!(b, Block::Bullet(_))),
            "four bullets: {sets:?}"
        );
        assert_eq!(sets.blocks[2].spans()[0], emph("Year", Role::Primary));
        assert_eq!(sets.blocks[3].spans()[0], emph("Previews", Role::Primary));
    }

    #[test]
    fn the_hints_name_the_shipped_controls() {
        let welcome = content_for(OneTimeHint::FirstLogin).unwrap();
        assert_eq!(
            welcome.blocks[1].plain(),
            "Activity counts your swipes and Playstyle shows the colors your decks lean on"
        );
        let decks = content_for(OneTimeHint::DeckList).unwrap();
        assert_eq!(
            decks.blocks[2].plain(),
            "The color chips and Tags narrow it",
            "the color row has no label, so the hint names its chips"
        );
        assert_eq!(
            decks.blocks[3].plain(),
            "The plus at the bottom right starts a new deck"
        );
        assert_eq!(
            decks.blocks[3].spans()[1],
            icon_key(KeyIcon::Plus),
            "the add button is an icon, so its key is the icon alone"
        );
        let wide = deck_list(DeckLayout::Wide);
        assert_eq!(wide.blocks[3].plain(), "Create deck starts a new deck");
        assert_eq!(
            wide.blocks[3].spans()[0],
            key("Create deck"),
            "a text button keeps its word"
        );
        let deck = content_for(OneTimeHint::FirstDeck).unwrap();
        assert_eq!(
            deck.blocks[1].plain(),
            "In the dock, pencil changes the name, format, command zone, tags and targets"
        );
        assert_eq!(
            deck.blocks[2].plain(),
            "more beside the name shares, buys, clones, imports, exports, clears skips and deletes"
        );
        let export = content_for(OneTimeHint::Export).unwrap();
        assert_eq!(
            export.blocks[1].plain(),
            "The copy at the bottom right puts the decklist on your clipboard"
        );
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
            Some(
                "Best fit first, and it keeps dealing as you swipe. eye shows why each one was suggested"
            )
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
        assert_eq!(suggested.title, "Suggested commanders");
        assert_eq!(suggested.blocks.len(), 7);
        assert_eq!(suggested.blocks[6].plain(), "funnel narrows what it deals");
        assert_eq!(suggested.blocks[6].spans()[0], icon_key(KeyIcon::Funnel));
        assert_eq!(
            swipe_select(
                SwipeSelectMode::Suggested { has_filter: false },
                DeckLayout::Narrow
            )
            .blocks
            .len(),
            6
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
            5,
            "five bullets fit a phone without scrolling: {lines:?}"
        );
        for kept in [
            "Maybeboard",
            "Suggested",
            "Show more",
            "Swipe",
            "right",
            "From",
        ] {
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
                .is_some_and(|hand| hand.contains("a suggested commander")),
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
            Some("Maybeboard holds the commanders you save")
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
                    "Swipe deals Suggested's ranking, and on Maybeboard deals commanders you haven't saved".to_owned(),
                    "right starts a deck, up saves, left skips".to_owned(),
                ][..]
            ),
            "Swipe's bullet names what each list deals, then the directions"
        );
        assert!(
            lines.contains(
                &"From on the Maybeboard's Swipe switches to your saved commanders".to_owned()
            ),
            "the hint names From, as the guide does: {lines:?}"
        );
    }
}
