//! The versions in progress for the next release.

use crate::content::changelog::Release;
use crate::version::Version;

/// Versions in progress for the next release, rendered at the top of the
/// changelog with an "Upcoming" badge instead of "Latest". The minor
/// version holds the big features; each patch over it groups the smaller
/// changes that belong together.
pub const UPCOMING: &[Release] = &[
    // Workshop, open to every account.
    Release {
        version: Version::new(1, 40, 0),
        date: None,
        entries: &[
            "Workshop, a new button on your deck that suggests changes, each with its reason",
            "Cuts finds the cards your deck can do without",
            "Adds finds cards your deck is missing",
            "Every account with a verified email gets free Workshop runs each day",
        ],
    },
    // Searching inside one set, and Undo on Add.
    Release {
        version: Version::new(1, 39, 3),
        date: None,
        entries: &[
            "With a Set picked, price, rarity and artist go by the card's printing in that set",
            "With a Set picked, sorting by price puts cards with no price in it last",
            "Card search sorted by price ranks a foil-only card by its foil price",
            "The Oracle text filter reads both faces of a two-faced card",
            "A failed Undo on Add keeps the swipe, so you can undo it again",
        ],
    },
    // The font change, and work that lands after you move on.
    Release {
        version: Version::new(1, 39, 2),
        date: None,
        entries: &[
            "A new font eases in when you pick it in Settings",
            "Icons are filled shapes instead of outlines",
            "An import keeps going if you leave the deck",
            "On the web, a change made while a deck loads again stays on screen",
            "Creatures with a spell printed on them show in every search",
            "Cards already in the deck leave Add's pile",
            "A deck's Profile says when its cards couldn't load and offers Retry",
            "On the web, a deck's Profile updates once a slow save lands",
            "An old setting left over from closing the app no longer replaces a newer one",
            "On Android, a full disk no longer wipes a saved setting",
        ],
    },
    // Undo, share links and account changes that land late.
    Release {
        version: Version::new(1, 39, 1),
        date: None,
        entries: &[
            "Undo on Remove takes back a move that is still saving",
            "In the app, Undo goes off once an import replaces the deck",
            "On the web, a deck that couldn't load again does so once you're back online",
            "A share link you just made no longer disappears from the deck page",
            "An Oracle tag you take off a deck stays off when you add a deck tag",
            "A partner search keeps the keywords picked in Filter",
            "On the web, Cmd or Ctrl click on Home's Activity, Playstyle or Explore opens a new tab",
            "On the web, Change username and Change email say when the new one is the one you have",
            "Cancel change clears an email change that ran out or was already used",
            "An Account drawer you open again while it saves keeps what you typed",
        ],
    },
    // Card targets and the swipe pile's order.
    Release {
        version: Version::new(1, 39, 0),
        date: None,
        entries: &[
            "Card targets, a count to aim for on lands, ramp, card draw, removal and board wipes",
            "A commander deck's swipe pile deals more of what the deck is short on",
            "Kinds of cards you add or skip in a commander deck come up more or less that day",
            "The swipe pile no longer ranks a card by how often other players keep it",
            "60-card decks aim for 24 lands by default, up from 17",
            "Settings shows what Game colors and Foil effect change",
            "On Android, copying a deck's share link or list works, and a copy that fails says so",
            "Etched cards shine in brushed silver, where foils shine in a rainbow",
            "Pauper and Duel Commander decks are offered the commanders those formats allow",
            "Warnings know banned commanders, restricted cards and cards that allow extra copies",
        ],
    },
    // Card type icons and typing.
    Release {
        version: Version::new(1, 38, 12),
        date: None,
        entries: &[
            "Card types show their Magic icon beside the name",
            "In the app, text boxes keep every letter however fast you type",
            "On a phone, the box you're typing in stays in view above the keyboard",
            "A deck's cards slide once to make or close a gap, however you add a card or take one off",
            "Back to Activity or Playstyle finds the card you had open still open",
            "Quick add says when the deck already has the card you typed",
            "Every bar in a deck's charts is the same height, with the same space between them",
            "Changes you make right before leaving a deck are saved",
            "On the web, leaving a deck right after changing a card no longer breaks the next page",
            "On the web, an Oracle tag's examples no longer move down as they load",
        ],
    },
    // The deck's charts, Playstyle and compact buttons.
    Release {
        version: Version::new(1, 38, 11),
        date: None,
        entries: &[
            "A deck's Colors is a bar each for its cards, costs and sources",
            "Card roles and Draw odds are one list",
            "A deck's Types is one line of symbols with their counts",
            "A deck's Oracle tags are buttons with their counts",
            "A deck's average mana value, power and toughness sit beside their chart's heading",
            "A deck's bar charts line up with their headings",
            "Playstyle's Colors is one bar with each color's symbol and count",
            "Activity shows what your swipes came to as one bar",
            "Tags opened under a card role are tinted, so they stand apart from the chips around them",
            "Small buttons beside headings are more compact, and as easy to press",
        ],
    },
    // Small fixes to cards, tags and Activity.
    Release {
        version: Version::new(1, 38, 10),
        date: None,
        entries: &[
            "A card's row opens the card wherever you press it, right out to its edges",
            "On the web, a card's keys work while its details are open",
            "On the web, a card's Decks and Swipes headings light up across their whole width",
            "On the web, the tag boxes on a deck's form lighten under the mouse",
            "On the web, a search counts in Activity even if you close the page right after it",
            "In the app, a deck's name keeps every letter however fast it's typed",
            "A card page's title takes the plain text color",
            "On the web, guides have larger text and more room between paragraphs",
            "In Firefox, the page holds still when a card leaves a deck",
            "Activity's Removed percent rounds to the nearest whole number",
        ],
    },
    // Fewer words and straighter pages.
    Release {
        version: Version::new(1, 38, 9),
        date: None,
        entries: &[
            "Guides, hints, dialogs, notices and empty screens say less",
            "A deck's page drops its Profile section, which repeated what's under the deck's name",
            "The deck's menu says Share, Buy, Clone, Import, Export and Delete",
            "The ? after a long title stays beside its last word",
            "A long deck name keeps its ? and its menu beside its last word",
            "On a phone, Account shows your whole email, and role names always show whole",
            "On the web, every page's title starts at the same height",
            "On the web, a set's and Search's cards fill the page's width",
            "On zwipe.net in a narrow window, a set's cards run three to a row",
            "Back from a card or Create deck finds Commanders where you left it",
        ],
    },
    // Pages that hold still as they load.
    Release {
        version: Version::new(1, 38, 8),
        date: None,
        entries: &[
            "A new account's Home starts with the cards and Create deck",
            "Home's Recent decks no longer makes the page jump as it loads",
            "On an iPhone and in Safari, Home and Activity stay where you scrolled them while they load",
            "A deck's page moves little or not at all as it loads",
            "A deck's featured cards show just their picture and role",
            "Activity's loading screen has the same shape as the page that replaces it",
            "A set's page holds still as it loads",
            "On the web, a link to swipe a set or a search holds still as the first card lands",
            "On zwipe.net, a link to swipe a set holds still as its card lands",
            "On zwipe.net, the browser tab says Zwipe until a set's name loads",
        ],
    },
    // Going back, and Android.
    Release {
        version: Version::new(1, 38, 7),
        date: None,
        entries: &[
            "Back finds Decks, Home, Sets, a search and other pages where you left them",
            "On a phone, Back on Search answers the first press",
            "On zwipe.net, Back from a set finds Sets with your search, years and place",
            "Going back from Log in returns to the screen you came from",
            "On the web, one Back leaves a page you opened from the menu or a drawer, not two",
            "On the web, a guide you open from another guide starts at its top",
            "On Android, pressing Back while the app is still opening no longer crashes it",
            "On Android, Back on the opening screen leaves the app instead of crashing it",
            "On Android, a new wallpaper, text size or keyboard no longer closes the app",
            "On Android, the menu and a card's printings open whole over a swipe screen",
        ],
    },
    // Drawers, dialogs and hints.
    Release {
        version: Version::new(1, 38, 6),
        date: None,
        entries: &[
            "A double tap that closes a drawer or a dialog never presses what was behind it",
            "A double tap on Send to only opens it",
            "Escape closes a dialog or a hint and leaves the drawer under it open",
            "Dragging beside an open drawer leaves the page behind it still",
            "Leaving a screen with a dialog open no longer crashes the app",
            "On the web, Back asks before a drawer drops changes you haven't saved",
            "Hints opened in a drawer sit beside their ? and stay on the screen",
            "Pressing another ? while a hint is open swaps the hint in one press",
            "A deck's page opens one hint at a time, so Back leaves without an extra press",
            "On the web, only a lifted card's own keys work while it covers the page",
        ],
    },
    // Themes, buttons, the header and the menu.
    Release {
        version: Version::new(1, 38, 5),
        date: None,
        entries: &[
            "A picked theme fades over the whole page instead of sweeping across it",
            "Every button has the same gray and answers a press the same way",
            "On Vantablack, menus, drawers, dialogs and notices have a faint edge",
            "On the web, Themes opened from the menu draws over it and answers the arrow keys",
            "Help and feedback opens over the menu, which stays open behind it",
            "The menu scrolls on a phone held sideways",
            "Pressing outside an open dots menu only closes the menu, even over a button",
            "On the web and zwipe.net, the header's links show as soon as the header does",
            "On narrow screens, the web's card search sits in the header's corner",
            "The web's open card search keeps clear of the nav links when the window is resized",
        ],
    },
    // Importing, prices and accounts.
    Release {
        version: Version::new(1, 38, 4),
        date: None,
        entries: &[
            "Importing a list finds the older cards it was missing",
            "Importing a list reads card names typed with curly quotes or extra spaces",
            "A card marked foil or etched in an imported list lands a printing sold in that finish",
            "Importing a list counts every board toward the deck's card limit",
            "Buy links keep every card in the list when a name has an & in it",
            "In the app, Printings no longer shows another card's printings",
            "An open card's prices put a comma in the thousands",
            "A battle's defense shows in its details and on a card with no picture",
            "The links in Zwipe's verify email, password reset and change email messages work again",
            "Forgot password says when what you typed isn't an email address",
        ],
    },
    // Retry wherever something can't load.
    Release {
        version: Version::new(1, 38, 3),
        date: None,
        entries: &[
            "A screen that can't load says so in a bold heading, with Retry under it",
            "Playstyle, Activity, Home, Settings and swiping offer Retry when they can't load",
            "A deck that can't load offers Retry, from Edit, Remove, Add and Export too",
            "A tag's example cards offer Retry when they can't load, instead of saying there are none",
            "On the web, Zwipe offers Retry when it can't load, instead of a blank page",
            "On zwipe.net, Sets and the links in emails offer Retry when they can't load",
            "On zwipe.net, a link to a set that can't load offers Retry",
            "Links from Zwipe emails say when the server is busy",
            "A card goes back in the Quick add results when adding it fails",
            "On the web, Page Down, Page Up and Space scroll the page wherever you are on it",
        ],
    },
    // Add and its filter.
    Release {
        version: Version::new(1, 38, 2),
        date: None,
        entries: &[
            "An x beside every dock's Filter button clears the filter at once",
            "Add follows a change to the deck's format, commander or land target",
            "On Add, you can pick Land as an included type once the deck has the lands it wants",
            "On a deck with no commander, Add waits for you to pick a filter",
            "On Add, the ? shows only what works there",
            "On Add and Remove, the card count is yellow until the deck is the right size",
            "A tag picked for a deck lights up where it is in the list",
            "On the web, Back right after you log in goes to the page you were on before",
            "On the web, Back to a shared deck finds it as you left it",
            "Import finds a card typed without its accents",
        ],
    },
    // Swiping and Undo.
    Release {
        version: Version::new(1, 38, 1),
        date: None,
        entries: &[
            "Commanders has one Swipe, with a bolt to switch to the most popular",
            "With Reduce Motion on, swiping cards works the way it does everywhere else",
            "On the web, undoing several swipes in quick succession brings back every card",
            "In the app, swiping while Undo brings a card back no longer moves the next one too",
            "A key or dock press while you drag a card no longer swipes the next one too",
            "On Remove, Undo after switching boards puts cards back",
            "Looking at Search and coming back to Maybe keeps your place there",
            "A card added from Maybe comes back to the pile when it couldn't be added",
            "Adding a card from Maybe says when it reaches your land target or budget",
            "On a phone, a page you scroll with the keyboard up stays put when it closes",
        ],
    },
    // Your week, the Home hand and opened cards.
    Release {
        version: Version::new(1, 38, 0),
        date: None,
        entries: &[
            "This week and Activity count each day in your own time zone",
            "Commanders you swipe count in This week and in Activity's totals",
            "Two-faced cards in the Home hand flip or meld in place",
            "A card opened from the Home hand settles back into its own gap",
            "A two-faced card and its details turn together while you swipe",
            "On a phone, dragging an opened card sideways turns it over to its back",
            "An opened card's Flip or Meld sits beside its page button",
            "Card images have the printed card's own rounded corners, with no light specks at the edges",
            "Playstyle colors on Home show their symbol and percent wherever they fit",
            "Switching Activity between You and All on Home no longer jerks it sideways",
        ],
    },
];
