//! The guides zwipe.net and the web app both draw: each one's text, figures and screenshots as
//! data, so the two sites render one copy. Keep articles accurate to the app: labels here mirror
//! the real UI text, `backticks` mark a keyword and `[[name]]` draws an icon button as its icon
//! (a name zwipe-ui's hint `KeyIcon` knows), so no line describes an icon in words. Never
//! describe where synergy data comes from, only what it does for the user.
//!
//! The screenshots are files under `zite/public/guide-images/`, and each site serves its own copy
//! at [`image_path`]: zwipe.net from that folder, the web app from the copy its build script
//! makes. [`image_size`] gives each one's size so a page holds its place while it loads.

use crate::content::Surface;

/// A width and a height in pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Pixels {
    /// Across.
    pub width: u32,
    /// Down.
    pub height: u32,
}

/// The size of a phone capture, which nearly every guide screenshot is.
const PHONE_CAPTURE: Pixels = Pixels {
    width: 860,
    height: 1862,
};

/// A guide screenshot's size, for its frame to hold while it loads. A test where the files live
/// checks every one against it.
#[must_use]
pub fn image_size(file: &str) -> Pixels {
    match file {
        "share-your-deck/02-shared-page-app-2.webp" => Pixels {
            width: 1236,
            height: 1213,
        },
        "keyboard-shortcuts/01-shortcuts-sheet-2.webp" => Pixels {
            width: 1440,
            height: 900,
        },
        _ => PHONE_CAPTURE,
    }
}

/// The path a guide screenshot is served at on whichever site draws the guide, under
/// `/guide-images/`: zwipe.net and the web app each serve their own copy, so a page never loads an
/// image from the other site. A changed screenshot takes a new file name, since the path carries
/// no hash.
#[must_use]
pub fn image_path(file: &str) -> String {
    format!("/guide-images/{file}")
}

/// A guide screenshot's full address on zwipe.net, for a link that leaves the site.
#[must_use]
pub fn image_url(file: &str) -> String {
    format!("{}{}", crate::domain::site::WEB_BASE, image_path(file))
}

/// The files `guide`'s screenshots name, in order, every surface's included: zwipe.net serves
/// the images the web app's guides show too.
#[must_use]
pub fn screenshots(guide: &Guide) -> Vec<&'static str> {
    guide
        .all_blocks()
        .into_iter()
        .filter_map(|block| match block {
            Block::Image { file, .. } => Some(*file),
            Block::Only(..)
            | Block::Lead(_)
            | Block::H2(_)
            | Block::P(_)
            | Block::Steps(_)
            | Block::Bullets(_)
            | Block::Swipe(_)
            | Block::Note(_)
            | Block::Diagram(_) => None,
        })
        .collect()
}

/// The guide whose slug is `slug`.
#[must_use]
pub fn find(slug: &str) -> Option<&'static Guide> {
    GUIDES.iter().find(|guide| guide.slug == slug)
}

/// `blocks` as `surface` reads them, in order: a [`Block::Only`] for `surface` opens into its
/// blocks and one for the other surface drops out.
fn flatten_on(blocks: &'static [Block], surface: Option<Surface>, out: &mut Vec<&'static Block>) {
    for block in blocks {
        match block {
            Block::Only(on, inner) => {
                if surface.is_none_or(|surface| surface == *on) {
                    flatten_on(inner, surface, out);
                }
            }
            Block::Lead(_)
            | Block::H2(_)
            | Block::P(_)
            | Block::Steps(_)
            | Block::Bullets(_)
            | Block::Swipe(_)
            | Block::Note(_)
            | Block::Diagram(_)
            | Block::Image { .. } => out.push(block),
        }
    }
}

impl Guide {
    /// The guide's blocks as `surface` shows them: shared ones, and its own [`Block::Only`]s in
    /// their places. Never a [`Block::Only`] itself.
    #[must_use]
    pub fn blocks_on(&self, surface: Surface) -> Vec<&'static Block> {
        let mut out = Vec::new();
        flatten_on(self.blocks, Some(surface), &mut out);
        out
    }

    /// Every block the guide has on any surface, each surface's own included: what zwipe.net
    /// serves the images for and what checks read. Never a [`Block::Only`] itself.
    #[must_use]
    pub fn all_blocks(&self) -> Vec<&'static Block> {
        let mut out = Vec::new();
        flatten_on(self.blocks, None, &mut out);
        out
    }
}

/// A block of article content, drawn in order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Block {
    /// Emphasized intro paragraph.
    Lead(&'static str),
    /// Section heading.
    H2(&'static str),
    /// Body paragraph.
    P(&'static str),
    /// Numbered steps.
    Steps(&'static [&'static str]),
    /// Bulleted list.
    Bullets(&'static [&'static str]),
    /// Swipe legend: `(direction, meaning)`. Direction is colored to match the app.
    Swipe(&'static [(&'static str, &'static str)]),
    /// Aside callout for a tip or caveat.
    Note(&'static str),
    /// Monospace flow diagram (whitespace preserved), for showing how steps connect.
    Diagram(&'static str),
    /// Blocks that show on one [`Surface`] only, in this place: copy that differs while one client
    /// has a screen the other lacks. Read a guide through [`Guide::blocks_on`], which keeps them
    /// on their surface and drops them elsewhere.
    Only(Surface, &'static [Block]),
    /// Screenshot with alt text and an optional caption. `file` is its path under the guides'
    /// image folder (e.g. `"getting-started/01-create-deck.webp"`), its size [`image_size`].
    Image {
        /// The file, under the guides' image folder.
        file: &'static str,
        /// What the screenshot shows, for a screen reader.
        alt: &'static str,
        /// A line under it, if any.
        caption: Option<&'static str>,
    },
}

/// One guide: its address, title and summary, the subjects it covers, the guides it points on
/// to, and the article.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Guide {
    /// The guide's address on both sites, `/guides/<slug>/`.
    pub slug: &'static str,
    /// Its title, the page's heading.
    pub title: &'static str,
    /// One line under the title and on the index card.
    pub summary: &'static str,
    /// Subjects this guide covers (1-3), used for the index chip filter and the
    /// card chips. The first tag is the primary one (breadcrumb + JSON-LD).
    pub tags: &'static [&'static str],
    /// Slugs of related guides, linked from the detail page's "Related" block.
    pub related: &'static [&'static str],
    /// The article, top to bottom.
    pub blocks: &'static [Block],
}

/// Every guide, in the index's order.
pub static GUIDES: &[Guide] = &[
    Guide {
        slug: "getting-started",
        title: "Getting started with Zwipe",
        summary: "Zwipe builds Magic: The Gathering decks with swipes instead of forms.",
        tags: &["Getting started"],
        related: &[
            "deck-stats",
            "remove-cards",
            "budgeting",
            "land-targets",
            "import-export",
        ],
        blocks: &[
            Block::Lead(
                "Zwipe builds Magic: The Gathering decks by swiping through cards one at a time.",
            ),
            Block::H2("Create a deck"),
            Block::P(
                "Name a deck and pick a format. A commander format adds the command-zone fields: commander, plus partner, background, or signature spell where relevant.",
            ),
            Block::Image {
                file: "getting-started/01-create-deck-2.webp",
                alt: "The Create deck form with the Commander format picked and Krenko, Mob Boss as commander",
                caption: None,
            },
            Block::H2("Build by swiping"),
            Block::P(
                "Open the deck and press the [[plus]] in its dock, then act on the top card with a flick:",
            ),
            Block::Swipe(&[
                ("right", "add the card to your deck"),
                ("left", "skip it"),
                ("up", "send it to your maybeboard"),
                ("down", "undo your last swipe"),
            ]),
            Block::Image {
                file: "getting-started/02-add-cards-2.webp",
                alt: "The Add screen: a Goblin on top of the stack, the From row's Search chip, the bolt lit in the dock",
                caption: None,
            },
            Block::P(
                "Every add saves and syncs across your devices. A skip keeps that card out of this deck for a week, even after you close the app. Each deck keeps your place in the stack.",
            ),
            Block::H2("Shape the stack"),
            Block::P(
                "On a commander deck, Synergy, the [[bolt]] in the dock, starts the stack with cards that fit your commander. The [[funnel]] narrows by color, type, keyword, price, and more. Sorting reorders without changing which cards are eligible.",
            ),
            Block::H2("Review and refine"),
            Block::P(
                "The deck view shows live stats, charts, and warnings with quick fixes. Trim with the remove flow, set a budget or card targets, import or export. Each has its own guide below.",
            ),
            Block::Image {
                file: "getting-started/03-deck-cards-3.webp",
                alt: "A built deck's card list: featured commander and MVP images up top, quick add, and the group and filter rows",
                caption: None,
            },
        ],
    },
    Guide {
        slug: "swipe-to-build",
        title: "Build a deck by swiping",
        summary: "The add-cards flow: right to add, left to skip, up to maybeboard, down to undo, with synergy and filters to shape the stack.",
        tags: &["Swiping", "Deck building"],
        related: &["remove-cards", "swipe-memory", "filtering"],
        blocks: &[
            Block::H2("The four swipes"),
            Block::Swipe(&[
                ("right", "add the card to your deck"),
                ("left", "skip it"),
                ("up", "send it to your maybeboard"),
                ("down", "undo your last swipe"),
            ]),
            Block::Image {
                file: "swipe-to-build/01-swipe-hint-2.webp",
                alt: "The Swipe to build hint: the four colored directions and the Synergy note",
                caption: None,
            },
            Block::P(
                "A skipped card stays out of this deck's pile for a week. See [[guide:swipe-memory]].",
            ),
            Block::P(
                "Undo works until you close the app, change the filter or press the [[refresh]]. At the end of the stack, swipe down on the empty card.",
            ),
            Block::H2("Lift a card up close"),
            Block::P(
                "Press the top card twice, or `i` on the web. Drag to turn it, flick to toss it, and press the dimmed screen to set it down.",
            ),
            Block::Image {
                file: "swipe-to-build/04-card-lift-2.webp",
                alt: "A card lifted to the middle of the screen, the page dimmed behind it",
                caption: None,
            },
            Block::H2("Synergy, filter, and the maybeboard"),
            Block::P(
                "On a commander deck, the [[bolt]] starts the stack with cards that fit your commander, and more of what your deck is short on. See [[guide:synergy]].",
            ),
            Block::P(
                "The [[funnel]] narrows the stack. Maybe, after From, deals your maybeboard instead, and a right swipe there moves a card to the mainboard.",
            ),
            Block::Image {
                file: "swipe-to-build/02-filter-sheet-2.webp",
                alt: "The filter sheet with Types picked and a mana value range set",
                caption: None,
            },
            Block::Image {
                file: "swipe-to-build/03-maybeboard-stack-2.webp",
                alt: "The From row switched to Maybe, its chip lit, dealing saved cards",
                caption: None,
            },
        ],
    },
    Guide {
        slug: "remove-cards",
        title: "Remove cards from a deck",
        summary: "Swipe through the cards already in your deck and trim.",
        tags: &["Swiping", "Deck building"],
        related: &["swipe-to-build", "swipe-memory"],
        blocks: &[
            Block::Lead("The remove flow deals only the cards already in your deck."),
            Block::H2("The four swipes"),
            Block::P("A first-visit hint (\"Swipe to trim\") covers them:"),
            Block::Swipe(&[
                ("right", "remove the card from your deck"),
                ("left", "keep it"),
                (
                    "up",
                    "move it between boards (to the maybeboard, or a maybeboard card up to the mainboard)",
                ),
                ("down", "undo your last swipe"),
            ]),
            Block::H2("Boards, filter, and refresh"),
            Block::P(
                "The board chips at the bottom left pick the pool: Main, Maybe, or Side. The [[funnel]] narrows it. The [[refresh]] restarts the stack and clears your undo history.",
            ),
            Block::Image {
                file: "remove-cards/01-remove-swipe-2.webp",
                alt: "The Remove screen mid-swipe, with the Main board chip picked",
                caption: None,
            },
            Block::Note(
                "A removed card stays out of this deck's add pile for a month (a skip lasts a week). Clear skips brings it back sooner.",
            ),
        ],
    },
    Guide {
        slug: "swipe-memory",
        title: "Swipe memory: how long skips last",
        summary: "A skip keeps a card out of that deck for a week and a removal for a month, even after you close the app. Clear skips starts a deck over.",
        tags: &["Swiping"],
        related: &["swipe-to-build", "remove-cards"],
        blocks: &[
            Block::Lead("Skip a card and it stays out of that deck's swipe pile for a week."),
            Block::H2("A skip lasts a week"),
            Block::P(
                "A left swipe on the add screen keeps the card out of the pile for 7 days, even after you close and reopen the app. Skip it again when it comes back and the 7 days start over. Quick add still finds it by name.",
            ),
            Block::H2("A removal lasts a month"),
            Block::P("Removing a card from a deck keeps it out of the pile for 30 days."),
            Block::H2("When cards come back"),
            Block::P(
                "When a skip or removal runs out, the card comes back at the end of the pile, after every card you haven't seen yet.",
            ),
            Block::H2("It's per deck"),
            Block::P("Skipping a card in one deck never hides it in another."),
            Block::H2("Pick up where you left off"),
            Block::P(
                "While the app is open, each deck keeps its place in the stack and your recent swipes for undo. Restarting the app, or changing the filter, deals a fresh stack.",
            ),
            Block::H2("Changed your mind? Clear skips"),
            Block::P(
                "Open the deck, press the [[more]] beside its name and pick `Clear skips`. Every card you skipped or removed for that deck comes back right away.",
            ),
            Block::Image {
                file: "swipe-memory/01-clear-skips-2.webp",
                alt: "The Danger zone panel with the Clear skips row and its Clear button",
                caption: None,
            },
            Block::Note("Clearing skips can't be undone, and it only affects the one deck."),
        ],
    },
    Guide {
        slug: "filtering",
        title: "Filter the card pool",
        summary: "Stack filters to control which cards you see: color, mana, type, text, keyword, rarity, set, price, and more.",
        tags: &["Filtering", "Cards"],
        related: &["card-roles", "oracle-tags"],
        blocks: &[
            Block::H2("What you can filter on"),
            Block::P(
                "`Text` searches names, rules text and flavor text. `Types` takes any type-line word, like `legendary` or `dragon`. `Roles and tags` has roles like `Ramp` and about 4,600 Oracle tags.",
            ),
            Block::Image {
                file: "swipe-to-build/02-filter-sheet-2.webp",
                alt: "The filter sheet mid-use: Types selected, mana value 2 to 5, red picked",
                caption: None,
            },
            Block::H2("Combining"),
            Block::P(
                "Sections combine with `AND`. Where a section takes several values, `Any` or `All` sets whether a card needs one of them or every one.",
            ),
            Block::Image {
                file: "filtering/02-filter-hint-2.webp",
                alt: "The Filters hint: stack sections and apply with the check in the dock",
                caption: None,
            },
            Block::H2("Sorting and Reset"),
            Block::P(
                "Sorting only reorders. Each screen keeps its own filter and sort for the session.",
            ),
            Block::P(
                "The [[eraser]] goes back to the screen's default. On a commander deck that's your commander's colors and the format's legal cards, and Synergy stays however you set it. Once you hit your land target, lands drop out too.",
            ),
            Block::P("A dot on the [[funnel]] means you've changed something."),
            Block::H2("Card roles"),
            Block::P(
                "A card can hold several roles: `Lightning Bolt` is `Burn` and `Removal`. See [[guide:card-roles]].",
            ),
        ],
    },
    Guide {
        slug: "organize-and-browse",
        title: "Group, filter, and sort your decks",
        summary: "The deck list sorts your decks into sections with Group, narrows them by color and tag, and orders them with Sort.",
        tags: &["Deck building"],
        related: &["deck-card-list", "deck-tags", "filtering"],
        blocks: &[
            Block::H2("Group"),
            Block::P(
                "Group sections your decks by Format, Color, or Tag; a deck with several tags appears under each. None is one collapsible group headed All. Color makes a group per exact color combination, headed by its mana pips.",
            ),
            Block::Image {
                file: "organize-and-browse/01-deck-list-by-tag-2.webp",
                alt: "The deck list grouped by Tag, with the color and tag chips above",
                caption: None,
            },
            Block::H2("Narrow and sort"),
            Block::P(
                "The color chips keep the decks whose identity holds every color you pick, and All clears them. Tags opens a row of your deck tags, and a deck stays if it has any tag you pick.",
            ),
            Block::P(
                "Sort orders the decks by Name, Size, Format, Last changed, or Price. Ascending and Descending set the direction.",
            ),
            Block::H2("Collapse what you're done with"),
            Block::P("Select a group header to fold it. Collapses last for the visit."),
            Block::Note(
                "A deck's own card list has its own controls. See [[guide:deck-card-list]].",
            ),
        ],
    },
    Guide {
        slug: "deck-card-list",
        title: "Work a deck's card list",
        summary: "A deck's cards as a list or stacks: group and narrow them, then open a row to star, flag, count, move, or send a card.",
        tags: &["Deck building", "Cards"],
        related: &[
            "organize-and-browse",
            "deck-mvps",
            "filtering",
            "keyboard-shortcuts",
        ],
        blocks: &[
            Block::H2("The rows above the list"),
            Block::P(
                "Boards picks Main, Maybe and Side. Turn the last one off and Main comes back. Flagged shows only the cards you flagged.",
            ),
            Block::P(
                "Select a group's header to fold it. The last button in the Show row folds them all.",
            ),
            Block::Image {
                file: "organize-and-browse/02-cards-by-type-collapsed-3.webp",
                alt: "A card list grouped by Type with the Creatures section collapsed",
                caption: None,
            },
            Block::P("The [[funnel]] filters the list. See [[guide:filtering]]."),
            Block::H2("A card's row"),
            Block::P("Select a row to open it."),
            Block::Bullets(&[
                "[[send]] sends it to another of your decks.",
                "[[star]] makes it one of the deck's three MVPs. See [[guide:deck-mvps]].",
                "[[flag]] marks it for the Flagged chip.",
                "`Printings` swaps the printing, and picks `Nonfoil`, `Foil` or `Etched` where there's more than one.",
            ]),
            Block::H2("Foil copies"),
            Block::P(
                "Import and export keep a card's finish. Send to adds a nonfoil copy where there is one. `Foil effect` in Settings turns the shine off.",
            ),
            Block::H2("Quick add"),
            Block::P(
                "Quick add puts a card on your mainboard by name. It finds cards you skipped too.",
            ),
            Block::Image {
                file: "organize-and-browse/03-quick-add-results-3.webp",
                alt: "Quick add results floating over the card list",
                caption: None,
            },
        ],
    },
    Guide {
        slug: "card-search",
        title: "Search for a card",
        summary: "Look any card up by name, signed in or out, and open its page: printings, how decks use it, and Send to.",
        tags: &["Cards"],
        related: &["deck-card-list", "sets", "keyboard-shortcuts"],
        blocks: &[
            Block::Lead(
                "Finds any Magic card by name, signed in or out. Press the [[search]] at the top of the screen.",
            ),
            Block::Image {
                file: "card-search/01-search-chips-2.webp",
                alt: "The card search open across a phone's header, its first matches as chips under the box",
                caption: None,
            },
            Block::P(
                "Enter opens the card when only one matches, or a page of every match. `fire ice` finds Fire // Ice.",
            ),
            Block::H2("The card page"),
            Block::P(
                "Decks is how many decks run it or star it as an MVP. Swipes is how often it was dealt, added, skipped, saved or later removed. A card that can lead a deck also shows how often it was picked as commander.",
            ),
            Block::Image {
                file: "card-search/02-card-page-2.webp",
                alt: "A card page on a phone: the card, its details and Printings, and its Decks and Swipes tables",
                caption: None,
            },
            Block::P("The button with the set's name opens the set. See [[guide:sets]]."),
            Block::P(
                "[[send]] adds the card to one of your decks, once you're logged in. [[share]] copies its link.",
            ),
        ],
    },
    Guide {
        slug: "sets",
        title: "Browse Magic sets",
        summary: "Every Magic set, newest first. Open one to see its cards in collector number order, or swipe through them one at a time.",
        tags: &["Cards"],
        related: &["card-search", "swipe-to-build", "filtering"],
        blocks: &[
            Block::Lead(
                "Open Sets from the menu, or at the top of a wide window. You don't need an account.",
            ),
            Block::Image {
                file: "sets/01-sets-page-2.webp",
                alt: "The Sets page on a phone: sets grouped by year, each with its symbol, code, release date, and card count",
                caption: None,
            },
            Block::P(
                "Cards run in collector number order until you sort them with the [[funnel]]. See [[guide:filtering]].",
            ),
            Block::Image {
                file: "sets/02-set-page-2.webp",
                alt: "Star Trek's set page: its cards in a grid, in collector number order",
                caption: None,
            },
            Block::H2("Swipe through a set"),
            Block::P("Select a card to go through the set one at a time from there."),
            Block::Swipe(&[
                ("left", "move to the next card"),
                ("down", "step back one card"),
            ]),
            Block::P(
                "[[send]] adds the card to a deck, once you're logged in. Press the card twice to lift it up close. See [[guide:swipe-to-build]].",
            ),
            Block::Image {
                file: "sets/03-set-swipe-2.webp",
                alt: "Swiping through Star Trek one card at a time, Next and Back one in the dock",
                caption: None,
            },
            Block::P("The button with the set's name on a card opens the set too."),
        ],
    },
    Guide {
        slug: "synergy",
        title: "Synergy-ranked cards",
        summary: "On a commander deck, Synergy deals the cards that work with your commander first, best fits first, then keeps going with cards like your deck.",
        tags: &["Commander", "Cards"],
        related: &["commander-and-formats", "oracle-tags"],
        blocks: &[
            Block::Lead(
                "On a commander deck, Synergy leads with the cards that work with your commander.",
            ),
            Block::H2("Where and how"),
            Block::P(
                "Synergy is the [[bolt]] in the Add screen's dock, there when the source is Search and the deck has a commander. On, the stack starts with fitting cards, best first, 25 at a time, shuffled within each batch per deck per day. Off, you browse everything legal. It's on by default, and toggling it reloads the stack.",
            ),
            Block::Image {
                file: "synergy/01-synergy-on-2.webp",
                alt: "The add screen with the Synergy link lit and a Goblin on top for a Goblin commander",
                caption: None,
            },
            Block::Note(
                "If a commander's synergy isn't ready yet, Zwipe shows all cards and says \"Synergy isn't ready\" once.",
            ),
            Block::H2("What your deck needs"),
            Block::P(
                "Until you pick a sort, the order also leans toward what the deck is short on. Zwipe compares the deck with its card targets for its size so far, so a half-full deck should hold about half of each. See [[guide:land-targets]].",
            ),
            Block::H2("What you're swiping today"),
            Block::P(
                "Your last 50 adds and skips in the deck today nudge the order by card role. Keep adding ramp and a little more ramp comes up. Keep skipping board wipes and you see fewer, unless the deck is short on them. It starts over the next day, and each deck counts only its own swipes.",
            ),
            Block::H2("When the synergy picks run out"),
            Block::P(
                "Each commander has a few hundred synergy picks. After them, the stack continues with cards like your deck, where a rare shared trait counts for more than a common one like ramp. Zwipe says so once. With a sort applied, the stack stops at the last synergy pick.",
            ),
            Block::H2("Synergy vs. sorting"),
            Block::P(
                "Synergy sets which cards appear and their order; Sort only reorders the current set.",
            ),
            Block::H2("Oracle tags sharpen the order"),
            Block::P(
                "Oracle tags selected on the deck shape the order too. See [[guide:oracle-tags]].",
            ),
        ],
    },
    Guide {
        slug: "commander-and-formats",
        title: "Choose a commander and format",
        summary: "Pick a format, then a commander. Zwipe enforces each format's rules and your commander's color identity.",
        tags: &["Commander", "Deck building"],
        related: &["synergy", "commander-maybeboard"],
        blocks: &[
            Block::H2("Pick a format"),
            Block::P(
                "The format sets the deck size, the life total and which cards are legal. Changing it clears your commander.",
            ),
            Block::Image {
                file: "commander-and-formats/01-format-picker-2.webp",
                alt: "The Format picker with Commander selected",
                caption: None,
            },
            Block::H2("Pick a commander"),
            Block::P(
                "Type to search, or press Swipe to go through them, most played first. With `Filter` off, the search finds any card, eligible or not.",
            ),
            Block::Image {
                file: "commander-and-formats/02-swipe-select-2.webp",
                alt: "The Swipe select pile with a legendary creature on top",
                caption: None,
            },
            Block::P(
                "Partner and Background show when your commander allows them. A Partner with commander fills in its partner. Oathbreaker needs a signature spell within the planeswalker's colors.",
            ),
            Block::H2("Color identity"),
            Block::P(
                "The Add screen stays inside the colors of your commander, partner and background. Off-color cards show in Warnings.",
            ),
        ],
    },
    Guide {
        slug: "commander-maybeboard",
        title: "Save commanders for later",
        summary: "One account-wide list of commanders you might build someday: swipe up to save, then start decks straight from it.",
        tags: &["Commander", "Deck building"],
        related: &[
            "commander-and-formats",
            "commander-suggestions",
            "swipe-to-build",
        ],
        blocks: &[
            Block::Lead(
                "Swipe up while picking a commander to save it for later. The list holds 50, and it's separate from a deck's own maybeboard.",
            ),
            Block::Image {
                file: "commander-maybeboard/01-swipe-select-hint-2.webp",
                alt: "The Swipe select hint: right chooses, up saves to your commander maybeboard",
                caption: None,
            },
            Block::Only(
                Surface::App,
                &[
                    Block::H2("The Commanders screen"),
                    Block::P(
                        "Open Commanders from the menu. Maybeboard is the commanders you saved, and Suggested is the ones that fit your decks. The [[funnel]] narrows both.",
                    ),
                ],
            ),
            Block::Only(
                Surface::Web,
                &[
                    Block::H2("The Commanders screen"),
                    Block::P(
                        "Select Commanders in the nav. Maybeboard is the commanders you saved, and Suggested is the ones that fit your decks. The [[funnel]] narrows both.",
                    ),
                ],
            ),
            Block::H2("Maybeboard"),
            Block::P(
                "`Create deck` starts a Commander deck with the one you opened. `Printings` swaps the printing, and your pick carries into the deck.",
            ),
            Block::P(
                "Swipe deals commanders you haven't saved, most played first. From, above the card, switches to the ones you saved.",
            ),
            Block::Note(
                "`Clear maybeboard`, under the [[more]] beside Swipe, empties the list and can't be undone.",
            ),
        ],
    },
    Guide {
        slug: "playstyle",
        title: "Playstyle",
        summary: "What your decks say about how you play: your colors, card roles, Oracle tags and staples.",
        tags: &["Commander"],
        related: &["commander-suggestions", "synergy", "activity"],
        blocks: &[
            Block::Lead(
                "Playstyle reads every deck you have, in any format. Press Playstyle over Home's color bar, or pick it in the menu.",
            ),
            Block::H2("What your decks say"),
            Block::P(
                "Staples are the cards in the most of your decks, basic lands left out. Select a role to see its tags, or a tag to see what it means.",
            ),
            Block::Image {
                file: "playstyle/01-colors-2.webp",
                alt: "Playstyle's Colors panel: a bar per color with its card count, colorless last, over the Show row of color chips",
                caption: None,
            },
            Block::P(
                "Commanders that fit your decks are on the Commanders screen. See [[guide:commander-suggestions]].",
            ),
            Block::H2("How a tag's impact adds up"),
            Block::P(
                "Impact is how much more your decks lean on a tag than Magic cards do overall. Your top tag scores 100, and a tag you use no more than Magic does isn't listed. With two or more decks, a tag has to be in at least 2.",
            ),
            Block::Image {
                file: "playstyle/02-oracle-tag-impact-3.webp",
                alt: "Oracle tags: each tag's Decks, Cards and Impact, the top tag at 100",
                caption: None,
            },
        ],
    },
    Guide {
        slug: "commander-suggestions",
        title: "Suggested commanders",
        summary: "Commanders you haven't built yet, ranked against every deck you have: see why each one fits, then start a deck, save it, or swipe the ranking.",
        tags: &["Commander", "Deck building"],
        related: &["playstyle", "commander-maybeboard", "commander-and-formats"],
        blocks: &[
            Block::Lead("Commanders you haven't built, ranked against every deck you have."),
            Block::Only(
                Surface::App,
                &[Block::P(
                    "Open Commanders from the menu. Suggested is under your Maybeboard. Until you've built a deck, it shows popular commanders.",
                )],
            ),
            Block::Only(
                Surface::Web,
                &[Block::P(
                    "Select Commanders in the nav. Suggested is beside your Maybeboard, or under it on a phone. Until you've built a deck, it shows popular commanders.",
                )],
            ),
            Block::Image {
                file: "commander-suggestions/01-suggested-list-2.webp",
                alt: "Suggested commanders as card rows, best fit first, under the Show row of color identities",
                caption: None,
            },
            Block::P(
                "Expand a row and press Why this commander for the roles and colors it shares with your decks.",
            ),
            Block::Image {
                file: "playstyle/03-why-this-commander-2.webp",
                alt: "An expanded suggestion's Why this commander?: the Oracle tags it shares with your decks and a color you keep building in",
                caption: None,
            },
            Block::H2("Swipe the ranking"),
            Block::P("Swipe deals the same list."),
            Block::Swipe(&[
                ("right", "start a new deck with this commander"),
                ("left", "skip it for a week"),
                ("up", "save it to your commander maybeboard"),
                ("down", "undo your last swipe"),
            ]),
            Block::P(
                "`Remove` on a row hides one for a week too. `Clear skips`, under the [[more]] beside Swipe, brings them all back sooner. For the ones you save, see [[guide:commander-maybeboard]].",
            ),
        ],
    },
    Guide {
        slug: "activity",
        title: "Activity",
        summary: "How you pick, read from your swipes: what your swipes came to, your split for each card role and oracle tag, the cards you keep passing on and a year of activity.",
        tags: &["Swiping"],
        related: &["playstyle", "swipe-memory"],
        blocks: &[
            Block::Lead(
                "Playstyle reads your decks. Activity reads your swipes. On Home, press Activity over the counts, or pick it in the menu.",
            ),
            Block::Image {
                file: "activity/01-heatmap-and-totals-3.webp",
                alt: "The Activity screen: the counters, a year of days as a heatmap, and Totals for Added, Skipped, Maybeboard and Removed",
                caption: None,
            },
            Block::H2("What's on it"),
            Block::P("Removed is cards you added, then took out."),
            Block::P(
                "Card roles, Oracle tags and Most skipped read your decks with a commander. A role or tag shows once it's been dealt 10 times. Oracle tags lists the ones you add, skip, save or remove more than other players do.",
            ),
            Block::Image {
                file: "activity/02-card-roles-3.webp",
                alt: "Card roles with Added picked in the Show row: each role's share of the cards dealt to you",
                caption: None,
            },
            Block::P(
                "Most skipped is cards you skip and never keep. One that most people pass on needs a lot of skips to show up. One they usually keep needs two.",
            ),
            Block::Image {
                file: "activity/03-most-skipped-3.webp",
                alt: "Most skipped: cards you keep passing on, each with its skip count",
                caption: None,
            },
        ],
    },
    Guide {
        slug: "budgeting",
        title: "Set a budget with price targets",
        summary: "Give a deck a price target and Zwipe tracks the running total, warns as you approach it, and offers buy links.",
        tags: &["Deck building"],
        related: &["land-targets", "deck-stats"],
        blocks: &[
            Block::Lead(
                "Give a deck a price target and Zwipe tracks the running total as you build.",
            ),
            Block::H2("Set a budget"),
            Block::P(
                "On the edit form, pick a currency (USD, EUR, or TIX) and an amount under Price target; leave it blank for no budget. It shows in the deck's Budget section.",
            ),
            Block::H2("As it fills up"),
            Block::P(
                "Zwipe alerts you once as the deck crosses 50%, 75%, and 100% of the budget (for example, \"Deck at 82% of your $50.00 budget\"), and a standing warning appears if you go over.",
            ),
            Block::Image {
                file: "budgeting/01-budget-section-2.webp",
                alt: "The Budget section with the currency chips and a total past its price target",
                caption: None,
            },
            Block::Note(
                "Cards with no price in your currency count as zero, so the total is a floor, not an appraisal.",
            ),
            Block::H2("Prices and buying"),
            Block::P(
                "The Budget section shows Total price and Average card price; the currency chip in its header switches USD, EUR, and TIX. Each card lists its prices while you swipe. `Buy deck`, under the [[more]] beside the deck's name, sends the whole deck to TCGplayer or Card Kingdom, and each stack's cart sends that stack's cards.",
            ),
        ],
    },
    Guide {
        slug: "land-targets",
        title: "Set card targets",
        summary: "Tell Zwipe how many lands, ramp, card draw, removal and board wipes you want, and a commander deck's swipe pile deals more of what's missing.",
        tags: &["Deck building"],
        related: &["budgeting", "deck-stats"],
        blocks: &[
            Block::Lead(
                "Card targets are the counts a deck aims for: lands, ramp, card draw, removal and board wipes.",
            ),
            Block::H2("Set the targets"),
            Block::P(
                "Create deck and Edit deck have a Card targets field that shows the deck's numbers. Open it for a stepper per target. Step one to set your own, and × puts the default back.",
            ),
            Block::P(
                "Turn a target off and Zwipe only counts those cards: no warning, and the swipe pile stops leaning toward them. Turn it on again and your number is back.",
            ),
            Block::P(
                "A 100-card deck starts at 37 lands, 10 ramp, 10 card draw, 8 removal and 3 board wipes. A 60-card deck starts at 24 lands and the rest read `Not set`, since those counts vary so much from deck to deck. With no format, nothing is set.",
            ),
            Block::P(
                "Set a target to 0 if the deck doesn't want any. A card with two roles counts toward both.",
            ),
            Block::H2("What they do"),
            Block::P(
                "On a commander deck, cards that fill a gap come up sooner in the swipe pile. See [[guide:synergy]]. Lands also have a warning; the other targets never warn.",
            ),
            Block::H2("Land feedback"),
            Block::P(
                "Cross the target while editing and Zwipe toasts \"Land target reached\" or \"Below land target\" with your target, like \"Land target reached (37)\", and a standing warning shows whenever you're under.",
            ),
            Block::Image {
                file: "land-targets/01-targets-section.webp",
                alt: "The Targets section: a bar each for lands, ramp, draw, removal and wipes, with the count against its target",
                caption: None,
            },
            Block::H2("Lands leave the stack"),
            Block::P(
                "Open the add screen at or past target (yours, or the format default) and lands drop out of the stack: `Land` goes into the `Basic types` exclude filter. Remove that exclude to bring lands back; `Reset` keeps it, since it's the default at target. Reaching the target mid-session takes effect the next time you enter the screen.",
            ),
            Block::Note("With no land target set, warnings use your format's default land count."),
        ],
    },
    Guide {
        slug: "deck-tags",
        title: "Tag decks by archetype",
        summary: "Label a deck's game plan with up to five strategy tags: Aggro, Tokens, Reanimator, and over a hundred more.",
        tags: &["Deck building", "Oracle tags"],
        related: &["tags-roles-and-oracle-tags", "oracle-tags"],
        blocks: &[
            Block::Lead(
                "Tags label a deck's game plan: Aggro, Tokens, Reanimator, Stax, and over a hundred more.",
            ),
            Block::H2("Adding tags"),
            Block::P(
                "Open Tags from the edit form, then select a tag to add or remove it; each tag shows its definition up top. Search by name, and use × to clear them all.",
            ),
            Block::Image {
                file: "deck-tags/01-tag-picker-2.webp",
                alt: "The Deck tags picker at five of five, the selected tag's definition above the list",
                caption: None,
            },
            Block::H2("How many"),
            Block::P(
                "Up to five per deck (shown as N/5), from one alphabetical list. Tags are never renamed, so old ones keep working.",
            ),
            Block::H2("Tags seed Oracle tags"),
            Block::P(
                "Picking a deck tag auto-selects the Oracle tags that define that archetype; Aggro pulls in haste and burn. Those Oracle tags sharpen the cards Zwipe suggests. See [[guide:oracle-tags]].",
            ),
        ],
    },
    Guide {
        slug: "oracle-tags",
        title: "Sharpen suggestions with Oracle tags",
        summary: "Pick the specific things your deck does, spot removal, ramp, reanimation, and Zwipe suggests cards that fit them better.",
        tags: &["Oracle tags", "Cards"],
        related: &[
            "oracle-tag-dictionary",
            "card-roles",
            "tags-roles-and-oracle-tags",
        ],
        blocks: &[
            Block::Lead(
                "Oracle tags say what a card does: `Spot removal`, `Ramp`, `Sacrifice outlet`, and thousands more. Select them on a deck and Zwipe suggests cards that fit.",
            ),
            Block::H2("Where they come from"),
            Block::P(
                "Picking a deck tag (Aggro, Reanimator, Voltron) auto-selects a starter set for that archetype. Open Tags on the edit form to add or remove Oracle tags directly.",
            ),
            Block::H2("Selecting them"),
            Block::P(
                "The Oracle tags field shows a curated set of the most useful tags up front, and search reaches the rest, about 4,600 in all. A deck can hold up to 30.",
            ),
            Block::Image {
                file: "oracle-tags/01-tag-search-2.webp",
                alt: "The Oracle tags picker mid-search, with the selected tags outlined",
                caption: None,
            },
            Block::Note(
                "Press Browse in the picker to look a tag up. See [[guide:oracle-tag-dictionary]].",
            ),
            Block::H2("What they do"),
            Block::P(
                "Selected tags sharpen which cards Zwipe suggests while you swipe, and on a commander deck they shape the synergy order. See [[guide:synergy]].",
            ),
            Block::Image {
                file: "oracle-tags/02-tags-section-2.webp",
                alt: "The deck view's Tags section: deck tags, the Oracle tags they seeded, and other tags below",
                caption: None,
            },
            Block::Note(
                "Deck tags are the quick start, Oracle tags the fine-tune. See [[guide:tags-roles-and-oracle-tags]].",
            ),
        ],
    },
    Guide {
        slug: "oracle-tag-dictionary",
        title: "Browse the Oracle tags dictionary",
        summary: "A reference for every Oracle tag: browse A to Z or search by name and description, see example cards, and use a tag on the spot.",
        tags: &["Oracle tags"],
        related: &["oracle-tags", "card-roles"],
        blocks: &[
            Block::Lead(
                "Every Oracle tag, about 4,600, and what it means. Press Browse in the Oracle tags picker, or beside Oracle tags in the filter.",
            ),
            Block::Image {
                file: "oracle-tag-dictionary/01-by-letter-2.webp",
                alt: "The dictionary on the letter S, each entry with its description and parent tag",
                caption: None,
            },
            Block::P(
                "Examples shows cards with the tag. Use puts it in the deck or filter you came from. See [[guide:oracle-tags]].",
            ),
            Block::Image {
                file: "oracle-tag-dictionary/02-search-2.webp",
                alt: "A dictionary search for burn, listing the tag and its relatives",
                caption: None,
            },
        ],
    },
    Guide {
        slug: "card-roles",
        title: "Read a card at a glance",
        summary: "Every card shows chips for the roles it fills, Removal, Ramp, Card advantage, and so on, drawn straight from its Oracle tags.",
        tags: &["Cards", "Oracle tags"],
        related: &["oracle-tags", "filtering"],
        blocks: &[
            Block::Lead(
                "Card roles sum up a card's Oracle tags in broad labels like Removal, Ramp, or Card advantage.",
            ),
            Block::H2("The chips"),
            Block::P(
                "Expand a card's row for its Card roles chips. Roles are computed from the card's Oracle tags; you never pick them.",
            ),
            Block::H2("Drilling down"),
            Block::P(
                "Select a role chip to see the Oracle tags under it. A trailing \"Other tags\" chip holds tags that fall under no role.",
            ),
            Block::Image {
                file: "card-roles/01-role-chips-3.webp",
                alt: "An expanded card row with its Card roles chips, one opened to its Oracle tags",
                caption: None,
            },
            Block::H2("Roles"),
            Block::P(
                "The deck view's Distributions section has a Card roles chart, the same roles counted across the whole deck. Select a role to see the Oracle tags your cards carry under it.",
            ),
        ],
    },
    Guide {
        slug: "tags-roles-and-oracle-tags",
        title: "Deck tags, card roles, and Oracle tags: how they fit",
        summary: "Deck tags seed Oracle tags, Oracle tags sharpen suggestions, card roles show the read.",
        tags: &["Oracle tags", "Cards"],
        related: &["deck-tags", "card-roles", "oracle-tags"],
        blocks: &[
            Block::Lead(
                "Deck tags seed Oracle tags, Oracle tags sharpen suggestions, and card roles sum up what a card's Oracle tags say.",
            ),
            Block::Image {
                file: "tags-roles-and-oracle-tags/01-deck-and-oracle-tags-2.webp",
                alt: "A deck's Tags section: its deck tags over the Oracle tags they selected",
                caption: None,
            },
            Block::Image {
                file: "tags-roles-and-oracle-tags/02-role-to-oracle-tags-3.webp",
                alt: "A card's row expanded: its card roles, with Ramp selected to show the Oracle tags under it",
                caption: None,
            },
            Block::H2("How it flows"),
            Block::Diagram(
                "You configure\n  Deck tags\n     │ seed\n     ▼\n  Oracle tags  (refine freely)\n     │ match\n     ▼\nZwipe serves\n  cards that fit your deck",
            ),
            Block::Note(
                "See [[guide:deck-tags]], [[guide:oracle-tags]], and [[guide:card-roles]].",
            ),
        ],
    },
    Guide {
        slug: "deck-mvps",
        title: "Star your deck's MVPs",
        summary: "Star up to three cards that define a deck. Stars show at a glance, steer that deck's suggestions, and travel when you clone.",
        tags: &["Deck building", "Cards"],
        related: &["deck-tags", "deck-stats", "share-your-deck"],
        blocks: &[
            Block::Lead(
                "Star up to three cards as a deck's MVPs and Zwipe leans that deck's suggestions toward them.",
            ),
            Block::H2("Star a card"),
            Block::P(
                "In a deck's card list, expand a card's row and press [[star]]. A gold ★ marks the row; pressing [[star]] again frees the slot.",
            ),
            Block::Image {
                file: "deck-mvps/01-featured-strip-3.webp",
                alt: "A deck's featured strip: the commander beside three starred MVPs",
                caption: None,
            },
            Block::H2("Three per deck"),
            Block::P(
                "A fourth star is refused (\"This deck already has 3 MVPs\"); unstar one first.",
            ),
            Block::H2("What a star does"),
            Block::P(
                "MVPs steer this deck's suggestions. Stars are per deck; one deck's MVPs never affect another's.",
            ),
            Block::H2("Removing and cloning"),
            Block::P(
                "Removing a card, or moving it off the mainboard, clears its star. Cloning a deck carries its MVPs along; exported decklists leave stars out.",
            ),
            Block::Note("MVPs also headline your shared deck page, beside the command zone."),
        ],
    },
    Guide {
        slug: "share-your-deck",
        title: "Share a deck with a link",
        summary: "One link makes any deck public: featured cards, stats, and the full list in any browser. No account needed.",
        tags: &["Deck building"],
        related: &["deck-mvps", "deck-stats"],
        blocks: &[
            Block::Lead(
                "Any deck can go public with one link, viewable in a browser with no account or app.",
            ),
            Block::H2("Create the link"),
            Block::Steps(&[
                "Open the deck, press the [[more]] beside its name and pick `Share deck`.",
                "Press Create link.",
                "The link copies to your clipboard.",
            ]),
            Block::Image {
                file: "share-your-deck/01-share-dialog-2.webp",
                alt: "The Share deck dialog before sharing, with its Create link button",
                caption: None,
            },
            Block::P(
                "The link opens at app.zwipe.net until you turn it off. The same dialog has Copy link.",
            ),
            Block::H2("What viewers see"),
            Block::P(
                "The page mirrors your deck view: name, format, and tags up top, your commander and starred MVPs as card images (select one for the full art), and the same collapsible sections as the app: Budget, Tags, Distributions, Mana, and Draw odds.",
            ),
            Block::Image {
                file: "share-your-deck/02-shared-page-app-2.webp",
                alt: "A shared deck in a browser at app.zwipe.net: its commander featured, the View and Group controls, the card list below",
                caption: None,
            },
            Block::P(
                "Below is the full card list with Group and Show, the [[funnel]] in the dock to filter it, expandable rows, collapsible headers, and a section for the tokens your cards make.",
            ),
            Block::Note("The page shows the deck as you last saved it, every time it opens."),
            Block::H2("Stop sharing"),
            Block::P(
                "Same dialog, Stop sharing. The link stops working right away, and sharing again makes a new one.",
            ),
            Block::Image {
                file: "share-your-deck/03-stop-share-3.webp",
                alt: "The dialog once shared, offering Copy link and Stop sharing",
                caption: None,
            },
        ],
    },
    Guide {
        slug: "deck-stats",
        title: "Read your deck stats and charts",
        summary: "Counts, prices, mana curve, color and type breakdowns, and draw odds.",
        tags: &["Deck stats"],
        related: &["budgeting", "land-targets", "import-export"],
        blocks: &[
            Block::Lead(
                "Stats count the mainboard only. Power level is the Commander bracket, from Exhibition (1) to cEDH (5).",
            ),
            Block::H2("Charts"),
            Block::P(
                "The curve leaves lands out. In Mana cost fulfillment, each color's bar is its share of your colored sources and the notch is its share of your colored pips. A ✔ means the sources keep up.",
            ),
            Block::Image {
                file: "deck-stats/01-distributions-2.webp",
                alt: "The Distributions section: average power and toughness, type bars, and roles below",
                caption: None,
            },
            Block::P(
                "Draw odds is the chance of drawing at least one card of a kind by the turn you pick.",
            ),
            Block::Image {
                file: "deck-stats/02-draw-odds-2.webp",
                alt: "The Draw odds section with the turn stepper on the opening hand",
                caption: None,
            },
        ],
    },
    Guide {
        slug: "import-export",
        title: "Import and export decklists",
        summary: "Bring a deck in from an Archidekt link or pasted text, and copy any deck back out as a plain decklist.",
        tags: &["Importing", "Deck building"],
        related: &["deck-stats"],
        blocks: &[
            Block::Lead("Zwipe reads and writes plain decklists."),
            Block::H2("Importing"),
            Block::P(
                "Open the deck, press the [[more]] beside its name and pick `Import cards`, then choose a source (Text, or an Archidekt URL), a Mode (add to or replace the board), and a Board (Main, Maybe, or Side). Text is one card per line, like \"1 Sol Ring.\"",
            ),
            Block::Image {
                file: "import-export/01-import-paste-2.webp",
                alt: "The Import screen with a decklist pasted in and the source, mode, and board chips set",
                caption: None,
            },
            Block::P(
                "After importing, matched cards show under Imported and anything unmatched under Failed, each with a reason.",
            ),
            Block::Image {
                file: "import-export/02-imported-2.webp",
                alt: "A finished import, matched cards listed under Imported with a count",
                caption: None,
            },
            Block::H2("Exporting"),
            Block::P(
                "`Export cards`, under the same [[more]], builds a plain decklist with Commander, Deck, Maybeboard, and Sideboard sections. Toggle which boards to include, then press the [[copy]].",
            ),
            Block::Image {
                file: "import-export/03-export-2.webp",
                alt: "The Export screen: board chips above a decklist split into Commander and Deck",
                caption: None,
            },
            Block::Note("The export pastes straight back into the importer."),
        ],
    },
    Guide {
        slug: "keyboard-shortcuts",
        title: "Keyboard shortcuts",
        summary: "On a computer, app.zwipe.net answers the keyboard: swipe, move between cards, and act on one without the mouse. Shift+H lists every key a page knows.",
        tags: &["Getting started"],
        related: &["swipe-to-build", "deck-card-list", "card-search"],
        blocks: &[
            Block::Lead(
                "On a computer, app.zwipe.net answers the keyboard. Shift+H lists every key the page you're on knows.",
            ),
            Block::Image {
                file: "keyboard-shortcuts/01-shortcuts-sheet-2.webp",
                alt: "The keyboard shortcuts sheet over a deck's cards, its keys grouped under Navigation, Card, and Page",
                caption: None,
            },
            Block::H2("On every page"),
            Block::Bullets(&[
                "`/` goes to the card search. On Add, Remove, a deck's cards and a set's page it opens the filter instead.",
                "`t` opens the themes and `?` opens the page's hint.",
                "`Esc` closes the open sheet, or goes back from a swipe screen.",
                "`gg` and Shift+G jump to the top or the bottom. `j` and `k` scroll, unless the page uses them to move between cards.",
            ]),
            Block::Note(
                "On zwipe.net, the Sets pages and the demo on Home take keys too. The app on a phone doesn't.",
            ),
        ],
    },
];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::site::WEB_BASE;

    #[test]
    fn a_screenshot_is_served_once_by_zwipe_net() {
        assert_eq!(
            image_url("getting-started/01-create-deck.webp"),
            format!("{WEB_BASE}/guide-images/getting-started/01-create-deck.webp")
        );
    }

    #[test]
    fn every_guide_says_what_the_commander_deal_does() {
        for surface in [Surface::App, Surface::Web] {
            for guide in GUIDES {
                for block in guide.blocks_on(surface) {
                    if let Block::P(text) | Block::Note(text) = block {
                        assert!(
                            !text.contains("100 deep") && !text.contains("one color identity"),
                            "{surface:?} {}: {text}",
                            guide.slug
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn the_app_s_guides_send_suggestions_and_saves_to_commanders() {
        let text_of = |slug: &str| -> String {
            let Some(guide) = GUIDES.iter().find(|g| g.slug == slug) else {
                panic!("{slug}");
            };
            guide
                .blocks_on(Surface::App)
                .iter()
                .filter_map(|block| match block {
                    Block::P(text) | Block::Note(text) | Block::Lead(text) => Some(*text),
                    Block::H2(_)
                    | Block::Steps(_)
                    | Block::Bullets(_)
                    | Block::Swipe(_)
                    | Block::Diagram(_)
                    | Block::Only(..)
                    | Block::Image { .. } => None,
                })
                .collect::<Vec<&str>>()
                .join(" ")
        };
        for slug in ["commander-maybeboard", "commander-suggestions"] {
            let text = text_of(slug);
            assert!(
                text.contains("Open Commanders from the menu"),
                "{slug}: {text}"
            );
            assert!(
                !text.contains("Commander maybeboard from the menu"),
                "{slug}"
            );
            assert!(!text.contains("Open Playstyle"), "{slug}");
        }
    }

    #[test]
    fn every_guide_has_a_screenshot() {
        let bare: Vec<&str> = GUIDES
            .iter()
            .filter(|guide| screenshots(guide).is_empty())
            .map(|guide| guide.slug)
            .collect();
        assert!(bare.is_empty(), "guides without a screenshot: {bare:?}");
    }

    #[test]
    fn every_related_guide_exists_and_slugs_are_unique() {
        for guide in GUIDES {
            for related in guide.related {
                assert!(
                    find(related).is_some(),
                    "{}: no guide {related}",
                    guide.slug
                );
            }
            assert_eq!(
                GUIDES.iter().filter(|g| g.slug == guide.slug).count(),
                1,
                "{}",
                guide.slug
            );
            assert!(!guide.tags.is_empty(), "{} has a tag", guide.slug);
        }
    }

    #[test]
    fn a_guide_that_points_to_guides_below_lists_them() {
        for guide in GUIDES {
            let points_below = guide.blocks.iter().any(|block| {
                matches!(block, Block::Lead(text) | Block::P(text) | Block::Note(text) if text.contains("guide below"))
            });
            assert!(
                !points_below || !guide.related.is_empty(),
                "{} says a guide is below but lists none",
                guide.slug
            );
        }
        let started = find("getting-started").map(|g| g.related);
        assert_eq!(
            started,
            Some(
                &[
                    "deck-stats",
                    "remove-cards",
                    "budgeting",
                    "land-targets",
                    "import-export"
                ][..]
            ),
            "the deck view's stats, then each tool its paragraph names, in its order"
        );
    }
}
