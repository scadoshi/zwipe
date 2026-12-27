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
        ],
    },
    // Themes, the menu, dialogs, hints, pressed buttons and small fixes.
    Release {
        version: Version::new(1, 38, 1),
        date: None,
        entries: &[
            "A picked theme fades over the whole page instead of sweeping across it",
            "On the web and zwipe.net, the header's links show as soon as the header does",
            "The menu scrolls on a phone held sideways",
            "On the web, Themes opened from the menu draws over it, answers the arrow keys and closes first",
            "Help and feedback opens over the menu, which stays open behind it, as Log out does",
            "Hints opened in a drawer sit beside their ? and stay on the screen",
            "Pressing another ? while a hint is open swaps the hint in one press",
            "Escape closes a dialog or a hint and leaves the drawer under it open",
            "A double tap that closes a drawer, a dialog, a menu or a popup never presses what was behind it",
            "A double tap on Send to only opens it, instead of also sending the card to a deck that came up under it",
            "Dragging beside an open drawer leaves the page behind it still",
            "Every button has the same gray and answers a press the same way, close buttons stay still under the pointer, and light and dark sit apart in Themes",
            "Buy links keep every card in the list when a name has an & in it",
            "The links in Zwipe's verify email, password reset and change email messages work again",
            "Links from Zwipe emails say when the server is busy instead of calling a working link expired, and on the web a changed username or email stays after a reload",
            "In the app, Printings no longer shows another card's printings when you reopen a card, and its buttons no longer cover the prices",
            "A card or commander goes back in the Quick add results when adding it fails, and Share says copied only when the link was",
            "Typing a format's whole name and pressing Enter picks that format, and importing a list finds the older cards it was missing, picks the real card when a playtest card has the same name and keeps cards with parentheses in their names, and an exported list has no double blank lines",
            "Importing a list reads card names typed with curly quotes or extra spaces",
            "A card marked foil or etched in an imported list lands a printing sold in that finish",
            "A battle's defense shows in its details and on a card with no picture",
            "Importing a list counts every board toward the deck's card limit, and a card already in the deck counts once",
            "A tag's example cards offer Retry when they can't load, instead of saying there are none",
            "Forgot password says when what you typed isn't an email address",
            "Going back from Log in returns to the screen you came from instead of opening Log in again",
            "A card's row opens the card wherever you press it, right out to its edges",
            "Back from a deck finds Decks scrolled where you left it, with the same groups folded and the same colors and tags picked",
            "A deck that can't load, or can't read its commander, offers Retry, from Edit, Remove, Add and Export too, with no notice repeating what the page says, one already on screen stays there and says so when it can't refresh, and in the app one that's gone always says so on the way back to Decks",
            "A tag picked for a deck lights up where it is in the list instead of moving to the top, and on a phone its × takes it off again",
            "A new account's Home opens on the cards and Create deck, and the counts, Playstyle and This week join in once there's something to show",
            "Switching Activity between You and All on Home glides what sits beside the counts instead of jerking it sideways, and a count of zero shows as 0",
            "A two-faced card and its details turn together while you swipe",
            "Adding a card from Maybe says when it reaches your land target or moves you through your budget, as adding one from Search does",
            "A card added from Maybe comes back to the pile when it couldn't be added, and the deck's count goes back too",
            "Looking at Search and coming back to Maybe keeps your place there, and Undo still takes back a card you added",
            "On Remove, Undo after switching boards puts cards back, kept ones too, on top of the board they came from, the last one undone first, and leaves the one you're on alone",
            "Add asks for a filter on a deck with no commander once it has the lands it wants, as it does before then",
            "After you change a deck's format, commander or land target, Add deals by the new one, keeps the rest of your filter and no longer lets Undo bring back cards you skipped before the change",
            "On Add, the ? shows only what works there, over your Maybe cards and on a deck with no fixed size",
            "On the web, the browser's Back asks before a drawer drops tags, a format or targets you haven't saved, instead of doing nothing",
            "On the web, one Back leaves a page you reloaded with a drawer open, instead of two",
            "On the web, a deck's page opens one hint at a time, so Back leaves without an extra press",
            "On the web and zwipe.net, a card's Decks and Swipes headings light up across the whole width you can press",
            "On the web, a card's keys work while its details are open on its page and in an Oracle tag's examples",
            "On a phone, Activity's bars have more room, role names always show whole, and pressing an Oracle tag too long for its row shows its full name",
            "On the web, every page's title starts in the same place, a guide's title comes first on zwipe.net too, and Settings, Account and the deck form are as wide as About",
            "A deck's page drops its Profile section, which repeated what's under the deck's name",
            "Guides, hints, dialogs, notices and empty screens say less, and lines that only repeated their title are gone",
        ],
    },
    // The Home hand and card fixes.
    Release {
        version: Version::new(1, 38, 0),
        date: None,
        entries: &[
            "This week and the Activity heat map count each day in your own time zone, so an evening swipe lands on the day you made it",
            "Two-faced cards in the Home hand flip or meld in place, and the card opens on the side you left showing",
            "A card opened from the Home hand settles back into its own gap when you close it, and clicking another card right away opens that one",
            "An opened card's Flip or Meld sits beside its page button",
            "With Reduce Motion on, swiping cards works the way it does everywhere else",
            "On the web, undoing several swipes in quick succession brings back every card",
            "In the app, swiping a card away while Undo is still bringing it back no longer slides the next card in too",
            "Skipping or adding a card with a key or the dock while you're dragging it no longer swipes the next card too",
            "Card images have the printed card's own rounded corners, with no light specks at the edges",
            "Every dock's Filter button has an x beside it while a filter is on, which clears it at once",
            "Playstyle colors on Home show their symbol and percent wherever they fit",
            "On Vantablack, menus, drawers, dialogs and notices have a faint edge",
            "On narrow screens, the card search on the web and zwipe.net sits in the header's corner when there is no back arrow",
            "The web's open card search keeps clear of the nav links when the window is resized",
            "Playstyle, Activity, Home's counts, This week, Send to, swiping commanders from Maybe, swiping a set or a search, the Oracle tag list, a deck's tag pickers and Settings in the app have a Retry when they can't load, with no notice repeating it, as on Decks, Home and Commanders",
            "Leaving a screen while one of its dialogs is open closes the dialog instead of crashing the app",
            "Activity's loading screen has the same shape as the page that replaces it",
            "Opening a deck on a phone, what's under its name and commander moves little or not at all as it loads",
            "A set's page, on zwipe.net too, no longer shows the set's code before its name, shifts its cards as the name loads or moves its Filter button as the cards do",
        ],
    },
];
