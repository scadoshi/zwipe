//! The versions in progress for the next release.

use crate::content::changelog::Release;
use crate::version::Version;

/// Versions in progress for the next release, rendered at the top of the
/// changelog with an "Upcoming" badge instead of "Latest". The minor
/// version holds the big features; each patch over it groups the smaller
/// changes that belong together.
pub const UPCOMING: &[Release] = &[
    // Card targets and the swipe pile's order.
    Release {
        version: Version::new(1, 39, 0),
        date: None,
        entries: &[
            "Card targets, a count to aim for on a deck's lands, ramp, card draw, removal and board wipes, with defaults you can change or turn off and a bar for each on the deck page",
            "A commander deck's swipe pile deals more of what the deck is short on",
            "Kinds of cards you keep adding to a commander deck come up more for the rest of the day, and kinds you keep skipping come up less",
            "The swipe pile no longer ranks a card by how often other players keep it",
            "60-card decks aim for 24 lands by default, up from 17",
            "Settings shows what Game colors and Foil effect change, on mana symbols, rarity tags and two Sol Rings",
            "On Android, copying a deck's share link or its exported list puts it on the clipboard, a copy that fails says so, and in the app after you leave the deck a new link is still copied, an import while the link is being made doesn't replace it, the deck keeps it when you come back, and its clone shows in Decks",
            "Pauper Commander decks find every uncommon creature Commander allows, and Duel Commander decks leave out banned commanders, in the search, Swipe and the suggestions",
            "A deck's Warnings let a card have as many copies as its own text allows, name a commander the format bans or doesn't allow and a copy whose finish has no price, hold a restricted card to one copy in every format, and let a deck land exactly on its budget",
        ],
    },
    // Card type icons and typing.
    Release {
        version: Version::new(1, 38, 12),
        date: None,
        entries: &[
            "Card types show their Magic icon beside the name in deck groups, the filter and card details",
            "In the app, the filter, card search, sign-in and other text boxes keep every letter however fast you type",
            "On a phone, the price target and other boxes near the end of a page stay in view above the keyboard, and a deck form's card matches stay inside the screen and clear of the box you're typing in",
            "A deck's cards slide once to make or close a gap, however you add a card or take one off",
            "Back to Activity or Playstyle finds the card you had open still open, a set's cards or a swipe pile still loading when you left carry on loading, card search and a deck's swipe pile offer Retry when more cards don't load, card search's grid opens where you were after you swipe and open a card's set, in the app card search swipes on from the card you left, a card keeps the printing you picked after Back in the app and after a failed load, and a pile you pick a card from says when no cards are left or it needs an oathbreaker first",
            "Quick add says when the deck already has the card you typed, and Enter no longer adds another with a similar name",
            "Every bar in a deck's charts is the same height, with the same space between them, and the Sideboard and Maybeboard headings count every copy, as the other headings do, and a reversible printing counts under its own card type and mana value",
            "In the app and on the web, Create deck and Edit deck save what their forms show, without a card you cleared and with a commander's partner found during the save, a deck keeps the changes you make right before leaving its page, a Warnings fix, an Undo, Stop sharing and Delete too, or right after opening it and shows a slow save once it lands, Edit deck and Export wait for a save still on its way, Remove's count takes in a slow save once it lands, clearing the commander Maybeboard clears a save still on its way too, Swipe says when a commander couldn't be saved after you left and Undo knows it, and in the app the commander Maybeboard shows its slow saves too and Add keeps the swipes you make right before leaving",
            "On the web, leaving a deck right after changing a card's copies no longer breaks the next page, even if the change is refused, and a clone that lands after you leave its deck no longer opens over the page you're on",
            "On the web, an Oracle tag's examples hold the card's place while it loads, so it no longer moves down",
        ],
    },
    // The deck's charts, Playstyle and compact buttons.
    Release {
        version: Version::new(1, 38, 11),
        date: None,
        entries: &[
            "A deck's Colors is a bar each for its cards, costs and sources, and names a color that's short on sources",
            "Card roles and Draw odds are one list, with each role's count and the odds of drawing one",
            "A deck's Types is one line of symbols with their counts",
            "A deck's Oracle tags are buttons with their counts",
            "A deck's average mana value and average power and toughness sit beside their chart's heading",
            "A deck's bar charts line up with their headings",
            "Playstyle's Colors is one bar with each color's symbol and count, over Card roles and Oracle tags side by side on a wide window, a deck counts its partner's or background's colors too, and a partner you already play isn't suggested",
            "Activity shows what your swipes came to as one bar, with each count in it",
            "Tags opened under a card role are tinted, so they stand apart from the chips around them",
            "An Oracle tag's Examples button, the cart beside a deck group's price and, on the web, Create deck beside the Decks title are smaller, and as easy to press",
        ],
    },
    // Small fixes to cards, tags and Activity.
    Release {
        version: Version::new(1, 38, 10),
        date: None,
        entries: &[
            "A card's row opens the card wherever you press it, right out to its edges",
            "On the web, a card's keys work while its details are open on its page and in an Oracle tag's examples, and Enter on a featured card's Flip or Meld turns it",
            "On the web and zwipe.net, a card's Decks and Swipes headings light up across the whole width you can press",
            "On the web, the Deck tags and Oracle tags boxes on Edit and Create deck lighten under the mouse",
            "On the web, a search counts in Activity even when you close or reload the page right after it",
            "In the app, a deck's name keeps every letter however fast it's typed",
            "A card page's title takes the plain text color",
            "On the web and zwipe.net, a guide's text is a little larger, with room between its paragraphs, and its topics are plain gray chips",
            "In Firefox, the page holds still when a card leaves a deck, and a card page scrolls from the wheel's first turn",
            "Activity's Removed percent rounds to the nearest whole number",
        ],
    },
    // Fewer words and straighter pages.
    Release {
        version: Version::new(1, 38, 9),
        date: None,
        entries: &[
            "Guides, hints, dialogs, notices and empty screens say less, a change that fails says what failed, and a price that isn't a number is marked at its box, in the filter and on a deck's form",
            "A deck's page drops its Profile section, which repeated what's under the deck's name",
            "The deck's menu says Share, Buy, Clone, Import, Export and Delete, without repeating deck or cards",
            "The ? after a long title stays beside its last word instead of dropping to a line of its own",
            "A long deck name keeps its ? and its menu beside its last word",
            "On a phone, Account shows your whole email, a deck's card groups stand further apart, Activity's bars have more room, role names always show whole, and pressing an Oracle tag too long for its row shows its full name",
            "On the web, every page's title starts at the same height, a guide's title comes first, and Settings, Account and the deck form are as wide as About",
            "On the web, a set's and Search's cards start under the title and fill the page's width, and Home's Playstyle lines up with This week",
            "On zwipe.net in a narrow window, a set's cards run three to a row across the page, with no hole between them",
            "Back from a card or Create deck finds Commanders where you left it, with the rows Show more opened still there",
        ],
    },
    // Pages that hold still as they load.
    Release {
        version: Version::new(1, 38, 8),
        date: None,
        entries: &[
            "A new account's Home opens on the cards and Create deck, and the counts, Playstyle and This week join in once there's something to show, with nothing moving as the cards land",
            "Home's Recent decks loads with as many rows as you have decks, each as tall as it was last time, so This week and Explore no longer jump when it lands, and shows your decks once any other page has loaded them",
            "On an iPhone and in Safari, Home and Activity stay where you scrolled them while they load",
            "Opening a deck, what's under its name and commander moves little or not at all as it loads, with no gap left for a commander it doesn't have",
            "A deck's featured cards show just their picture and role, and one with no picture shows its text there, and their places stay gray until the pictures drop in",
            "Activity's loading screen has the same shape as the page that replaces it",
            "A set's page, on zwipe.net too, no longer shows the set's code before its name, shifts its cards as the name loads or moves its Filter button as the cards do",
            "On the web, a link to swipe a set or your search results loads with a gray card in the real card's place, so nothing moves as the first card lands",
            "On zwipe.net, a link to swipe a set opens with its heading and its card's gray shape already in place, which holds still as the card lands, and the logo on the home page no longer slips down as the page loads",
            "On zwipe.net, a link to a card in a set opens without the set's Filter button showing first, and the browser tab says Zwipe until the set's name loads",
        ],
    },
    // Going back, and Android.
    Release {
        version: Version::new(1, 38, 7),
        date: None,
        entries: &[
            "Back from a deck finds Decks scrolled where you left it, with the same groups folded and the same colors and tags picked, and Back finds Home, Activity, Playstyle, a deck, Sets, a set, a search and, on the web, Guides, a guide and a card where you left them too, without gliding to the card you opened",
            "On a phone, Back on Search and on a card opened from it answers the first press, and Back shuts Quick add's matches before it leaves the page",
            "On zwipe.net, Back from a set finds Sets with your search, your years and your place as you left them, and a reload keeps the search and years",
            "Going back from Log in returns to the screen you came from instead of opening Log in again, and in the app, going back after you sign in no longer shows Log in",
            "On the web, one Back leaves a page you opened from the menu, a drawer or a card's details, or reloaded with a drawer open, instead of two",
            "On the web, a guide you open from another guide starts at its top",
            "On Android, pressing Back while the app is still opening no longer crashes it",
            "On Android, pressing Back on the opening screen leaves the app instead of crashing it, and it opens again where you were",
            "On Android, a new wallpaper or system color, bold text, another language, or a keyboard plugged in or out no longer closes the app",
            "On Android, the menu and a card's printings open whole over a swipe screen and close without a flash of what's behind them, and no card there is left half drawn",
        ],
    },
    // Drawers, dialogs and hints.
    Release {
        version: Version::new(1, 38, 6),
        date: None,
        entries: &[
            "A double tap that closes a drawer, a dialog, a menu or a popup never presses what was behind it",
            "A double tap on Send to only opens it, instead of also sending the card to a deck that came up under it",
            "Escape closes a dialog or a hint and leaves the drawer under it open, however long it is held",
            "Dragging beside an open drawer leaves the page behind it still, and dragging the mouse over text in the Themes drawer selects it instead of pulling the drawer",
            "Leaving a screen while one of its dialogs is open closes the dialog instead of crashing the app, and a dialog you closed and opened again stays open when the first try finishes",
            "On the web, the browser's Back asks before a drawer drops tags, a format or targets you haven't saved, instead of doing nothing",
            "Hints opened in a drawer sit beside their ? and stay on the screen, and a page's own first hint opens beside its ? too, or stays away on the web if you press Escape first",
            "Pressing another ? while a hint is open swaps the hint in one press",
            "A deck's page opens one hint at a time, so Back leaves without an extra press",
            "On the web, only a lifted card's own keys work while it covers the page, so Q no longer types in Quick add behind it, and Tab stays on the card there and on zwipe.net",
        ],
    },
    // Themes, buttons, the header and the menu.
    Release {
        version: Version::new(1, 38, 5),
        date: None,
        entries: &[
            "A picked theme fades over the whole page instead of sweeping across it",
            "Every button has the same gray and answers a press the same way, close buttons stay still under the pointer, light and dark sit apart in Themes, and Neovim is with the black and gray ones",
            "On Vantablack, menus, drawers, dialogs and notices have a faint edge",
            "On the web, Themes opened from the menu draws over it, answers the arrow keys and closes first",
            "Help and feedback opens over the menu, which stays open behind it, as Log out does",
            "The menu scrolls on a phone held sideways, and on the narrowest phones it no longer slides sideways or cuts off Log out",
            "Pressing outside an open dots menu only closes the menu, even over a button",
            "On the web and zwipe.net, the header's links show as soon as the header does",
            "On narrow screens, the card search on the web and zwipe.net sits in the header's corner when there is no back arrow",
            "The web's open card search keeps clear of the nav links when the window is resized",
        ],
    },
    // Importing, prices and accounts.
    Release {
        version: Version::new(1, 38, 4),
        date: None,
        entries: &[
            "Typing a format's whole name and pressing Enter picks that format, and importing a list finds the older cards it was missing, picks the real card when a playtest card has the same name and keeps cards with parentheses in their names, and an exported list has no double blank lines",
            "Importing a list reads card names typed with curly quotes or extra spaces, and Replace asks about every board the list will clear",
            "A card marked foil or etched in an imported list lands a printing sold in that finish, and etched cards shine in brushed silver where foils shine in a rainbow, on the swipe piles too, and the shine fades in on older phones as well",
            "Importing a list counts every board toward the deck's card limit, and a card already in the deck counts once",
            "Buy links keep every card in the list when a name has an & in it",
            "In the app, Printings no longer shows or saves another card's printings when you reopen a card or a load fails, and its buttons no longer cover the prices",
            "An open card's prices put a comma in the thousands, Import lists what came in count first, and a deck's average power and toughness reads 2.1/2.2",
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
            "A screen that can't load says so in a bold heading in the middle of the page, with a wide Retry under it that loads everything it's missing",
            "Playstyle, Activity, Home's counts, This week, Send to, swiping commanders from Maybe, swiping a set or a search, the Oracle tag list, a deck's tag pickers, Settings' Exceptions and, in the app, Settings have a Retry when they can't load, with no notice repeating it, as on Decks, Home and Commanders",
            "A deck that can't load, or can't read its commander, offers Retry, from Edit, Remove, Add and Export too, with no notice repeating what the page says, one already on screen stays there and says so when it can't refresh, and in the app one that's gone always says so on the way back to Decks",
            "A tag's example cards offer Retry when they can't load, instead of saying there are none",
            "On the web, Zwipe says so and offers Retry when it can't load, instead of leaving the page blank",
            "On zwipe.net, Sets and the links in emails say so and offer Retry when they can't load, instead of staying gray",
            "On zwipe.net, a link to a set that can't load says so and offers Retry, instead of staying gray",
            "Links from Zwipe emails say when the server is busy instead of calling a working link expired, and on the web a changed username or email stays after a reload",
            "A card or commander goes back in the Quick add results when adding it fails, and Share says copied only when the link was",
            "On the web, Page Down, Page Up and Space scroll the page wherever you are on it, and Home and End go to its top and bottom on pages where they don't already pick the first or last entry",
        ],
    },
    // Add and its filter.
    Release {
        version: Version::new(1, 38, 2),
        date: None,
        entries: &[
            "Every dock's Filter button has an x beside it while a filter is on, which clears it at once, and filtering a deck finds its cards in every language",
            "After you change a deck's format, commander or land target, Add deals by the new one, keeps the rest of your filter and no longer lets Undo bring back cards you skipped before the change, and when you come back to Add, exact colors you picked still find cards and a legality or colors you cleared stay cleared",
            "On Add, you can pick Land as an included type once the deck has the lands it wants",
            "On a deck with no commander, Add waits for you to pick a filter, even once the deck has all its lands",
            "On Add, the ? shows only what works there, over your Maybe cards and on a deck with no commander or no fixed size, and on Decks it names Tags only once a deck has a tag",
            "On Add, Remove and a shared deck, the card count takes the deck page's color, yellow until the deck is the right size",
            "A tag picked for a deck lights up where it is in the list instead of moving to the top, and on a phone its × takes it off again",
            "On the web, Back right after you log in goes to the page you were on before Log in, instead of showing Home again",
            "On the web, Back to a shared deck finds it as you left it, with your place in the List or Stacks, the open card, the grouping, the filter and what's shown",
            "Import finds a card typed without its accents, puts a line that starts with SB: in the sideboard, no longer lists the headings from Magic Arena under Failed, keeps a failed card under its heading when you go back to fix it, whatever From says by then, shows a format or commander it set on the deck right away, and shows its results if you closed it before it finished",
        ],
    },
    // Swiping and Undo.
    Release {
        version: Version::new(1, 38, 1),
        date: None,
        entries: &[
            "Commanders has one Swipe, beside its title, which deals the ones suggested for you, with a bolt to switch to the most popular",
            "With Reduce Motion on, swiping cards works the way it does everywhere else",
            "On the web, undoing several swipes in quick succession brings back every card, and leaving right after you skip a card, or undo a saved commander, no longer freezes the page",
            "In the app, swiping a card away while Undo is still bringing it back no longer slides the next card in too",
            "Skipping or adding a card with a key or the dock while you're dragging it no longer swipes the next card too",
            "On Remove, Undo after switching boards puts cards back, kept ones too, on top of the board they came from, the last one undone first, and leaves the one you're on alone, and a card you undo is still on top after a look at another board",
            "Looking at Search and coming back to Maybe keeps your place there, and Undo still takes back a card you added",
            "A card added from Maybe comes back to the pile when it couldn't be added, and the deck's count goes back too",
            "Adding a card from Maybe says when it reaches your land target or moves you through your budget, as adding one from Search does",
            "On a phone, a page you scroll with the keyboard up stops at its end and stays where you left it, header and all, when the keyboard closes, a set or card you press there opens, and Import's decklist box stays above the keyboard with the line you're typing in view",
        ],
    },
    // Your week, the Home hand and opened cards.
    Release {
        version: Version::new(1, 38, 0),
        date: None,
        entries: &[
            "This week and the Activity heat map count each day in your own time zone, so an evening swipe lands on the day you made it",
            "Commanders you swipe count in This week and in Activity's totals, a pick as added, a pass as skipped and a save as maybe",
            "Two-faced cards in the Home hand flip or meld in place, and the card opens on the side you left showing",
            "A card opened from the Home hand settles back into its own gap when you close it, and clicking another card right away opens that one",
            "A two-faced card and its details turn together while you swipe",
            "On a phone, dragging an opened card sideways turns it right over to its back while it stays on the screen, and a second finger no longer makes it jump",
            "An opened card's Flip or Meld sits beside its page button",
            "Card images have the printed card's own rounded corners, with no light specks at the edges",
            "Playstyle colors on Home show their symbol and percent wherever they fit",
            "Switching Activity between You and All on Home glides what sits beside the counts instead of jerking it sideways, and a count of zero shows as 0",
        ],
    },
];
