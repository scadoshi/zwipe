# Cards

The Add and Remove swipe screens, the card search results, Sets and a set's page, the card pages and the guides, then the card overlays those screens share: card details, Printings, the image lift, Send to, the filter and the Oracle tags dictionary.

Keys every page answers (`?` for the page's hint, Shift+H for the shortcuts sheet, `t` for themes, the top, bottom and step keys) are in `shell.md`. This file lists a screen's own keys, and Esc where it does more than close a sheet. Keys are web only: the app has no keyboard handling on these screens.

There is no Collection route in either router (`zwiper-web/src/lib/inbound/router/mod.rs`, `zwiper/src/lib/inbound/router.rs`), so this file has no `collection.` entries. Deck import and export are drawers on the deck page, in `decks.md`.

## Add cards `add`

Routes: web `/decks/:deck_id/add`; app `/deck/card/add/:deck_id` (`Router::AddDeckCard`). Signed in only. Purpose: swipe through search results or the deck's maybeboard to build one deck, one card at a time. States: loading (the From row, the card, the docks and the details pane as ghosts until the deck and the first pile land; a new pile stays behind the ghost until its top card's image paints), empty (the card ghost says why: "Try a filter to start swiping", "No cards match", the synergy notes "Synergy isn't ready. Showing all cards" or "No synergy picks left. Showing cards like your deck"; past the last card "No cards left. Change the [funnel] filter or [refresh] to refresh." or "No cards left in the Maybeboard."), error ("Couldn't load cards" with Retry; a load that failed offline retries once the connection is back; a deck the server doesn't have shows the deck missing page). The one-time "Swipe to build" hint opens on the first visit. Leaving parks the stack and the filter per deck, so coming back resumes mid-stack.

| id | control | does | where | flag |
|---|---|---|---|---|
| add.back | Header back arrow | Goes back to wherever the user came from | both | - |
| add.hint | `?` hint button | Opens the "Swipe to build" hint again | both | - |
| add.from.search | From row: Search chip | Switches the pile to the deck-aware card search, restoring the filter last used for it | both | - |
| add.from.maybe | From row: Maybe chip | Switches the pile to the deck's maybeboard, restoring its own filter | both | - |
| add.from.said | From row: last swipe's words | Shows what the last swipe did ("Added", "Skipped", "Not added" and so on) at the row's right end; read only | both | - |
| add.swipe.right | Swipe right (drag or flick) | Search: adds one copy to the main deck ("Added to deck"). Maybe: moves the card from the maybeboard to the main deck | both | writes |
| add.swipe.left | Swipe left | Search: skips the card for a week ("Skipped"). Maybe: cycles past the card | both | writes |
| add.swipe.up | Swipe up | Search only: adds the card to the maybeboard ("Added to maybeboard"). The Maybe pile takes no up swipe | both | writes |
| add.swipe.down | Swipe down | Undoes the last swipe: takes back the add, skip, maybeboard add or move ("Undid add", "Undid skip", "Undid maybeboard", "Undid move to mainboard", "Nothing to undo", "Already changed") | both | writes, destructive |
| add.pile-end.pull | Pull down on the end-of-pile ghost | Undoes the last swipe, bringing the last card back | both | writes, destructive |
| add.card.double-tap | Double tap the top card | Lifts it up close in the image lift (`card.lift`) | both | - |
| add.card.flip | Flip or Meld button on the card image | Turns a double-faced card, or toggles a meld half's melded card | both | - |
| add.dock.right | Dock: Add (→) | Plays the right swipe | both | writes |
| add.dock.left | Dock: Skip (←) | Plays the left swipe | both | writes |
| add.dock.up | Dock: Maybeboard (↑) | Plays the up swipe; hidden on the Maybe pile | both | writes |
| add.dock.down | Dock: Undo (↓) | Undoes the last swipe; off while there is nothing to undo | both | writes, destructive |
| add.dock.synergy | Dock: Synergy (bolt) | Limits the Search pile to the commander's synergy pool and sorts within it; lit while on. Shows only on Search for a deck with a commander | both | - |
| add.dock.filter | Dock: Filter (funnel) | Opens the filter sheet (`card.filter`) for the current pile; a dot shows while a filter or sort is on | both | - |
| add.dock.filter-reset | `x` left of Filter in the dock (Reset filter) | Clears the pile's filter and deals it again, keeping the deck's format and colors, Synergy and the price currency. Eases in only while a filter is on; a sort alone doesn't show it | both | - |
| add.dock.refresh | Dock: Refresh | Search: runs the search again from the top ("Filter is empty" warns when the filter can't run). Maybe: reloads the maybeboard ("Maybeboard refreshed") | both | - |
| add.dock.eye | Dock: Card details (eye) | Opens the top card's details drawer (`card.details`); off with no card | phone | - |
| add.dock.deck | Dock: deck count or bar chart | Opens the Deck drawer from the left: the deck's targets, command zone and the Mana curve, Colors, Types and Card roles charts. Stays lit while open | phone, and web under 1280px | - |
| add.deck-column | Deck drawer column | The same Deck drawer standing at the left of the card, no opener | web from 1280px | - |
| add.details-pane | Details pane beside the card | The top card's details (`card.details`) always shown, with its stats folded at the end and Printings on the Search pile | wide | - |
| add.printings.swap | Printings, Save | Search only: swaps the top card to the printing picked, so the next right swipe adds that printing; closes the details drawer. The app toasts "Printing swapped" | both | - |
| add.toast.stack-limit | Stack limit toasts | "Almost at the stack limit. Start a new search" and "Stack limit reached. Start a new search"; read only | both | - |
| add.toast.signals | Land and budget toasts | Info or warning toasts when the deck crosses a land or budget target; read only | both | - |
| add.key.right | `→` or `l` | Add, as the right swipe | web | writes |
| add.key.left | `←` or `h` | Skip, as the left swipe | web | writes |
| add.key.up | `↑` or `k` | Maybeboard, as the up swipe (Search only) | web | writes |
| add.key.down | `↓`, `j`, `u` or Ctrl+Z (Cmd+Z) | Undo; with no card on top it still undoes | web | writes, destructive |
| add.key.p | `p` | Opens Printings for the top card (Search only) | web | - |
| add.key.shift-p | Shift+P | Opens Send to (`card.send-to`) for the top card, on either pile | web | - |
| add.key.d | `d` | Opens or closes the details drawer, as the eye | phone | - |
| add.key.i | `i` | Lifts the top card up close | web | - |
| add.key.v | `v` | Flips the top card, or toggles a meld half's Meld; also works from the open details drawer | web | - |
| add.key.f | `f` | Opens the filter | web | - |
| add.key.slash | `/` | Opens the filter at Name with the name field focused | web | - |
| add.key.r | `r` | Refresh | web | - |
| add.key.s | `s` | Synergy on or off, only where its button shows | web | - |
| add.key.esc | Esc | Closes the open sheet, else goes back | web | - |

## Remove cards `remove`

Routes: web `/decks/:deck_id/remove`; app `/deck/card/remove/:deck_id` (`Router::RemoveDeckCard`). Signed in only. Purpose: swipe through one deck's cards to trim it. States: loading (From row, docks and details as ghosts), empty (the card ghost says "No cards on these boards", "Nothing on this board", "No cards match your filters" or "No cards left"), error (a failed load toasts; a deck the server doesn't have shows the deck missing page). The one-time "Swipe to trim" hint opens on the first visit. Leaving parks the place and filter per deck.

| id | control | does | where | flag |
|---|---|---|---|---|
| remove.back | Header back arrow | Goes back to wherever the user came from | both | - |
| remove.hint | `?` hint button | Opens the "Swipe to trim" hint again | both | - |
| remove.from.main | From row: Main chip | Trims the main board (the pick on entry) | both | - |
| remove.from.maybe | From row: Maybe chip | Trims the maybeboard | both | - |
| remove.from.side | From row: Side chip | Trims the sideboard | both | - |
| remove.from.said | From row: last swipe's words | What the last swipe did ("Kept", "Removed from deck", "Moved to maybeboard", "Not moved", "Not removed"); read only | both | - |
| remove.swipe.right | Swipe right | Removes every copy of the card from the deck ("Removed from deck") | both | writes, destructive |
| remove.swipe.left | Swipe left | Keeps the card; it comes round again later in the cycle ("Kept") | both | - |
| remove.swipe.up | Swipe up | Moves the card to the maybeboard, or from the maybeboard to the main board. A sideboard card goes to the maybeboard. Moving off the main board drops its star | both | writes |
| remove.swipe.down | Swipe down | Undoes the last swipe, restoring a removed card with its board, quantity, star, flag and finish ("Undid keep", "Undid remove", "Undid move", "Nothing to undo", "Already changed") | both | writes |
| remove.card.double-tap | Double tap the top card | Lifts it up close (`card.lift`) | both | - |
| remove.card.flip | Flip or Meld button on the card image | Turns a double-faced card or toggles a meld half's Meld | both | - |
| remove.dock.right | Dock: Remove (→) | Plays the right swipe | both | writes, destructive |
| remove.dock.left | Dock: Keep (←) | Plays the left swipe | both | - |
| remove.dock.up | Dock: Move (↑) | Plays the up swipe | both | writes |
| remove.dock.down | Dock: Undo (↓) | Undoes the last swipe; off with nothing to undo | both | writes |
| remove.dock.filter | Dock: Filter (funnel) | Opens the filter sheet (`card.filter`), its pickers fed from the deck's own cards; dot while on | both | - |
| remove.dock.filter-reset | `x` left of Filter in the dock (Reset filter) | Clears the filter and deals the pile again; shows only while a filter is on | both | - |
| remove.dock.refresh | Dock: Refresh | Rewinds the stack to its first card ("Stack refreshed"), reshuffling a random sort | both | - |
| remove.dock.eye | Dock: Card details (eye) | Opens the top card's details drawer | phone | - |
| remove.dock.deck | Dock: deck count or bar chart | Opens the Deck drawer from the left | phone, and web under 1280px | - |
| remove.deck-column | Deck drawer column | The Deck drawer at the left of the card | web from 1280px | - |
| remove.details-pane | Details pane beside the card | The top card's details with Printings and its stats | wide | - |
| remove.printings | Printings | Opens Printings to look at only; nothing to save | both | - |
| remove.key.right | `→` or `l` | Remove | web | writes, destructive |
| remove.key.left | `←` or `h` | Keep | web | - |
| remove.key.up | `↑` or `k` | Move | web | writes |
| remove.key.down | `↓`, `j`, `u` or Ctrl+Z (Cmd+Z) | Undo | web | writes |
| remove.key.p | `p` | Opens Printings for the top card | web | - |
| remove.key.shift-p | Shift+P | Opens Send to for the top card | web | - |
| remove.key.d | `d` | Opens or closes the details drawer | phone | - |
| remove.key.i | `i` | Lifts the top card | web | - |
| remove.key.v | `v` | Flips the top card or toggles its Meld | web | - |
| remove.key.f | `f` | Opens the filter | web | - |
| remove.key.slash | `/` | Opens the filter at Name, field focused | web | - |
| remove.key.r | `r` | Refresh | web | - |
| remove.key.esc | Esc | Closes the open sheet, else goes back | web | - |

## Cuts `cuts`

Routes: web `/decks/:deck_id/cuts`; app `/deck/tune/cuts/:deck_id`. Signed in only. Opened from the deck page's Workshop button (the hammer and wrench) (shown only where the server says Tune is on) through the Workshop popup, whose `?` says AI is used and the deck's cards are sent to an AI provider, and whose foot says how many runs the day has left, or why none can start (an account with no grant verifies its email first). Purpose: swipe through the few cards a Tune run says the deck would miss least, each with its reason. States: waiting (the reason's box says "Reading cards", "Picking cuts" or "Checking 2/6" over a ghost card, the swipe buttons off, the header's rule drawn as three progress steps), a card (its reason in a box over it, cut at three lines, with a thumbs up and a thumbs down under the words), failed ("Cuts didn't finish" and Retry), no runs left, paused, off and nothing to cut (one line and Back each), end ("3 cut" and Done, undo still on), error (a deck that failed to load offers Retry; a deck the server doesn't have shows the deck missing page on web and goes to the deck list in the app). Leaving with a run under way or cuts undecided comes back to the same run.

| id | control | does | where | flag |
|---|---|---|---|---|
| cuts.swipe.right | Swipe right, right arrow or Cut | Cuts the card from the deck, as Remove's right swipe does | both | - |
| cuts.swipe.left | Swipe left, left arrow or Keep | Keeps the card and shows the next cut | both | - |
| cuts.swipe.down | Swipe down, down arrow or Undo | Undoes the newest decision | both | - |
| cuts.reason.more | See more and See less in the reason's box | Grows the box in place over the card to show a reason cut at three lines and, where the deck column isn't on screen, the Profile charts the reason points at, and shuts it. Grown, the box is headed by the card's name and a close x and the page behind is dimmed; the x, a press outside or Escape shuts it. Shown only when there is one of those to see | both | - |
| cuts.reason.rate | The thumbs in the reason's box | Thumbs up rates the cut good. Thumbs down opens "What was wrong?" with three reasons, a note of up to 280 characters and Send in a panel under the box; Escape or a press outside shuts it and keeps the answers | both | - |
| cuts.details | The eye | Opens the card's details | both | - |
| cuts.deck | The deck count | Opens the Deck drawer on narrow screens | both | - |
| cuts.retry | Retry | Asks for a new run after one failed | both | - |
| cuts.adds | Adds on the end summary | Opens Adds for the deck in place of Cuts | both | - |
| cuts.done | Done or Back | Goes back to the deck: its cards on web, the screen the Workshop button was on in the app | both | - |

## Adds `adds`

Routes: web `/decks/:deck_id/adds`; app `/deck/tune/adds/:deck_id`. Signed in only. Opened from the deck page's Workshop button (the hammer and wrench) through the Workshop popup, and from the Adds button on the end of Cuts. Purpose: swipe through the cards a Tune run suggests for the deck, each with its reason. States: waiting (the reason's box says "Reading cards", "Picking adds" or "Checking 2/6" over a ghost card, the swipe buttons off), a card (its reason in a box over it, with a thumbs up and a thumbs down under the words; a deck at its format's size adds the line "Your deck is at 100 of 100. Each card you add needs a cut."), failed ("Adds didn't finish" and Retry), Tune down ("Tune is down right now", "This didn't use a run. Your deck is unchanged." and Done), no runs left, paused and off (one line and Back each), nothing to add ("Nothing to add here" and Done), end ("3 cards added" or "Nothing added" and Done, undo still on), error (a deck that failed to load offers Retry; a deck the server doesn't have shows the deck missing page on web and goes to the deck list in the app). A suggested card whose fetch fails is left out. Leaving with a run under way or adds undecided comes back to the same run.

| id | control | does | where | flag |
|---|---|---|---|---|
| adds.hint | `?` hint button | Opens the page's hint: the swipes, and that the reasons are written by AI from the deck's cards, which are sent to an AI provider | both | - |
| adds.swipe.right | Swipe right, right arrow or Add | Adds the card to the deck, as Add's right swipe does | both | - |
| adds.swipe.left | Swipe left, left arrow or Skip | Skips the card and shows the next add. Nothing is written to the deck | both | - |
| adds.swipe.down | Swipe down, down arrow or Undo | Undoes the newest decision of this visit | both | - |
| adds.reason.more | See more and See less in the reason's box | Grows the box in place over the card to show all of the reason and, where the deck column isn't on screen, the Profile charts the reason points at, and shuts it, as on Cuts | both | - |
| adds.reason.rate | The thumbs in the reason's box | Thumbs up rates the add good. Thumbs down opens "What was wrong?" with Wrong about the card, Bad in this deck and Reason unclear, a note and Send, as on Cuts | both | - |
| adds.details | The eye | Opens the card's details | both | - |
| adds.deck | The deck count | Opens the Deck drawer on narrow screens | both | - |
| adds.retry | Retry | Asks for a new run after one failed, or loads the deck again after it failed to load | both | - |
| adds.cuts | Cuts on the end summary | Opens Cuts for the deck in place of Adds. Shown only when the deck is at its format's size | both | - |
| adds.done | Done or Back | Goes back to the deck: its cards on web, the screen before in the app | both | - |

## Search `search`

Routes: web `/search?q=<text>&swipe=<card id>`; app `/search?q=<text>&swipe=1` (`Router::Search`). Signed in or out. Reached from the nav's card search (see `shell.md`) with Enter when several cards match; a text only one card matches opens that card's page in place. Purpose: every card the card search matches, as a grid, with a swipe mode to go through them one at a time. States: loading (a ghost grid with a ghost summary line), empty ("Search for a card by name" with no text; "No cards match"), error ("Couldn't search" or "Too many searches, try again in a moment", each with Retry; in swipe mode a failed next page says "Couldn't load more results" with Retry). Swipe mode past the last card shows "No cards left. Swipe down to go back." Back from a card finds the results, every page loaded, scrolled where they were.

| id | control | does | where | flag |
|---|---|---|---|---|
| search.hint | `?` hint button | Opens the page's hint | both | - |
| search.summary | Summary line | Says what the results are; read only | both | - |
| search.grid.card | A card in the grid | Opens swipe mode on that card (web `&swipe=<card id>`, the address following the card shown; app `&swipe=1`) | both | - |
| search.grid.end | Grid end (scrolled to, or End) | Loads the next page of results | both | - |
| search.grid.flip | Flip or Meld button on a grid card | Turns that card's face | both | - |
| search.grid.details | Card details drawer from `d` | The deck page's Stacks drawer for the cursor's or hovered card, following the cursor; Flip, Image, the set chip, Send to and Printings (to look at) in its foot | web | - |
| search.key.move | `↑ ↓ ← →` or `h j k l` | Moves the cursor between cards | web | - |
| search.key.ends | Home, End | First or last card | web | - |
| search.key.enter | Enter | Opens the cursor's card in swipe mode | web | - |
| search.key.p | `p` | Printings for the cursor's card, else the hovered one, else the open one | web | - |
| search.key.shift-p | Shift+P | Send to for that card; signed out it goes to Create account and back to the card's Send to | web | - |
| search.key.d | `d` | Opens or closes its details drawer | web | - |
| search.key.i | `i` | Lifts its image | web | - |
| search.key.v | `v` | Flips it, or toggles a meld half's Meld | web | - |
| search.key.slash | `/` | Puts the cursor in the nav's card search | web | - |
| search.swipe.back | Header back arrow (swipe mode) | Back to the grid with the cursor on the last card seen; from a shared swipe link or a reload the grid takes swipe mode's place | both | - |
| search.swipe.left | Swipe left, dock Next (←), `←` `h` `↑` `k` | Next card | both | - |
| search.swipe.down | Swipe down, dock Back one (↓), `↓` `j` `u` `→` `l` | Back one card; off at the first card. A pull down on the end ghost does the same | both | - |
| search.swipe.send-to | Dock: Send to (paper plane) | Opens Send to for the card shown; hidden signed out | both | - |
| search.swipe.eye | Dock: Card details (eye) | Opens the card's details drawer | phone | - |
| search.swipe.details | Details pane | The card's details and its stats beside it, with Printings and Image | wide | - |
| search.swipe.double-tap | Double tap the card | Lifts it up close | both | - |
| search.swipe.keys | `p`, Shift+P, `d`, `i`, `v`, `/` | Printings, Send to (signed out, Create account and back to the card's Send to), details, lift, flip, card search, as on the grid | web | - |

## Sets `sets`

Routes: web `/sets`; app `/sets` (`Router::Sets`). Signed in or out. From the menu's Sets entry. Purpose: every set, newest first, grouped by release year. States: loading (ghost search, Year button and rows), empty ("No sets yet"; a search that matches nothing says "No sets match" with Clear search), error ("Couldn't load sets" with Retry). The one-time set list hint opens on the first visit. The search and the model are kept for Back.

| id | control | does | where | flag |
|---|---|---|---|---|
| sets.hint | `?` hint button | Opens the set list hint again | both | - |
| sets.search | Search field "Set name or code" | Narrows the sets by name or code as you type | both | - |
| sets.search.clear | Search field clear (×) | Empties the search | both | - |
| sets.no-match.clear | Clear search (under "No sets match") | Empties the search | both | - |
| sets.year.button | Year button (funnel) | Opens or closes the Year popout; lit while open | both | - |
| sets.year.all | Year popout: All years chip | Shows every year | both | - |
| sets.year.chip | Year popout: a year chip | Toggles that year on the page; several can be picked | both | - |
| sets.year.close | Year popout × or a tap outside | Closes the popout | both | - |
| sets.year.picked | A picked year's chip beside the button | Takes that year off; "All years" shows when none is picked | both | - |
| sets.year.fold | A year's header | Folds or unfolds that year's set rows; shows how many sets it holds | both | - |
| sets.row | A set's row | Opens the set's page. Shows the set symbol, name, Previews mark, code, release date and card count | both | - |
| sets.key.move | `↑ ↓ ← →` or `h j k l` | Moves the cursor between sets | web | - |
| sets.key.ends | Home, End | First or last set | web | - |
| sets.key.enter | Enter | Opens the cursor's set | web | - |
| sets.key.f | `f` | Opens the Year popout | web | - |
| sets.key.slash | `/` | Puts the cursor in the nav's card search | web | - |

## Set `set`

Routes: web `/sets/:code?swipe=<card id>`; app `/sets/:code?swipe=1` (`Router::SetCards`). Signed in or out. Purpose: one set's cards in collector number order, as a grid or swiped through one at a time. States: loading (a ghost grid sized to the first page), empty ("No cards in this set yet"; a filter that matches nothing says "No cards match" with Clear filters), error ("Couldn't load this set" with Retry; a failed later page says "Couldn't load the rest of this set" with Retry; an unknown code says "No set with this code" and has no dock). Swipe mode past the last card shows "No cards left. Swipe down to go back." Back to the page finds its cards, filter and place.

| id | control | does | where | flag |
|---|---|---|---|---|
| set.hint | `?` hint button | Opens the set page's hint | both | - |
| set.facts | Fact chips under the title | Previews mark, code, release date and card count (the count under a filter once every page is in); read only | both | - |
| set.grid.card | A card in the grid | Opens swipe mode on that card | both | - |
| set.grid.end | Grid end (scrolled to, or End) | Loads the next page | both | - |
| set.grid.flip | Flip or Meld button on a grid card | Turns that card's face | both | - |
| set.grid.details | Card details drawer from `d` | The Stacks drawer for the cursor's card, as on the search grid | web | - |
| set.no-match.clear | Clear filters | Clears the filter and loads the set again | both | - |
| set.dock.filter | Dock: Filter (funnel) | Opens the filter sheet (`card.filter`); dot while a filter or sort is on | both | - |
| set.dock.filter-reset | `x` left of Filter in the dock (Reset filter) | Clears the filter and loads the set again; shows only while a filter is on | both | - |
| set.key.move | `↑ ↓ ← →` or `h j k l` | Moves the cursor between cards | web | - |
| set.key.ends | Home, End | First or last card | web | - |
| set.key.enter | Enter | Opens the cursor's card in swipe mode | web | - |
| set.key.card | `p`, Shift+P, `d`, `i`, `v` | Printings, Send to (signed out: Create account, then back to the card's Send to), details, lift, flip for the cursor's card, else the hovered or open one | web | - |
| set.key.f | `f` | Opens the filter | web | - |
| set.key.slash | `/` | Opens the filter at Name, field focused | web | - |
| set.swipe.back | Header back arrow (swipe mode) | Back to the grid, cursor on the last card seen | both | - |
| set.swipe.left | Swipe left, dock Next (←), `←` `h` `↑` `k` | Next card | both | - |
| set.swipe.down | Swipe down, dock Back one (↓), `↓` `j` `u` `→` `l` | Back one card; a pull down on the end ghost does the same | both | - |
| set.swipe.send-to | Dock: Send to | Opens Send to for the card shown; hidden signed out, and Shift+P signed out goes to Create account and comes back to the card's Send to | both | - |
| set.swipe.eye | Dock: Card details (eye) | Opens the details drawer | phone | - |
| set.swipe.details | Details pane | The card's details and stats beside it, with Printings and Image | wide | - |
| set.swipe.double-tap | Double tap the card | Lifts it up close | both | - |
| set.swipe.keys | `p`, Shift+P, `d`, `i`, `v`, `/` | As in the search results' swipe mode | web | - |

## Card page `card`

Routes: web `/card/:slug?open=send-to&printing=<id>` and `/card/:slug/:id?open=send-to&printing=<id>`; app `/card/:slug` (`Router::CardNamed`) and `/card/:slug/:id` (`Router::CardPrinting`). Signed in or out. Purpose: one card, its details, stats and printings; or every card that shares a name. States: loading (ghost image, ghost details and stats on wide, ghost dock), several (a name with more than one card shows them as a grid under its own title), empty ("No card by that name"), error ("Couldn't load this card" with Retry). `?open=send-to` opens Send to once the card shows; signed out it goes to Login and comes back with it. `?printing=<id>` shows that printing in the card's place.

| id | control | does | where | flag |
|---|---|---|---|---|
| card.back | Header back arrow | Goes back | app | - |
| card.hint | `?` hint button | Opens the card page's hint about the dock's buttons | both | - |
| card.image | Card image | The card large, with a slight tilt on hover (web) | both | - |
| card.image.flip | Flip or Meld button on the image | Turns a double-faced card or toggles a meld half's Meld | both | - |
| card.meld-from | "Melded from X and Y" links | Open the card page of each meld half | web | - |
| card.several.card | A card in the several-cards grid | Opens that printing's page | both | - |
| card.dock.send-to | Dock: Send to (paper plane) | Opens Send to for the card shown, the picked printing included; signed in only | both | - |
| card.dock.create-account | Dock: Create account | Goes to Register; shows in Send to's place signed out | web | - |
| card.dock.share | Dock: Share | Copies the card's link (with the picked printing) to the clipboard ("Share link copied") | both | - |
| card.dock.eye | Dock: Card details (eye) | Opens the details drawer (`card.details`) | phone | - |
| card.details-pane | Details pane | The card's details always shown, its name as the page heading, Printings in its foot, no Send to (the dock has it) | wide | - |
| card.stats-column | Stats column | The card's Decks, Swipes and As a commander stats, open under plain headings | web from 1280px | - |
| card.stats-folds | Stats at the details' end | The same stats as folds, shut at first; at the pane's end on wide under 1280px, in the drawer on phones | both | - |
| card.printings.save | Printings, Save | Shows the printing picked in the card's place and puts it in the address as `?printing=<id>`; nothing is saved to a deck | both | - |
| card.tag.examples | Oracle tag, Examples | Opens the tag's example cards (`card.oracle-tags`) | both | - |
| card.key.p | `p` | Opens Printings | web | - |
| card.key.shift-p | Shift+P | Opens Send to; signed out it goes to Create account and returns with Send to open | web | - |
| card.key.v | `v` | Turns the card to its next face, or on a meld half toggles its Meld | web | - |
| card.key.i | `i` | Lifts the card up close | web | - |
| card.key.slash | `/` | Puts the cursor in the nav's card search | web | - |

## Guides `guides`

Routes: web `/guides`; none in the app. Signed in or out. The page names its zwipe.net twin as canonical. Purpose: the list of guides, searchable and filtered by tag. States: loading (none; the guides are compiled in), empty ("No guides match that tag.", "No guides match “text”." or "No {tag} guides match “text”." with Clear search), error (none).

| id | control | does | where | flag |
|---|---|---|---|---|
| guides.hint | `?` hint button | Opens the guides hint | web | - |
| guides.search | Search field ("Search guides") | Narrows the list as you type; the address's query follows it | web | - |
| guides.search.clear | Search field clear (×) | Empties the search | web | - |
| guides.tag.all | Tag: All chip | Shows every tag's guides | web | - |
| guides.tag.chip | A tag chip (Getting started, Swiping, Filtering, Cards, Commander, Oracle tags, Deck building, Deck stats and the rest) | Filters to that tag; tapping the picked tag again clears it | web | - |
| guides.no-match.clear | Clear search (under the empty line) | Empties the search | web | - |
| guides.row | A guide's row | Opens that guide in the web app | web | - |

## Guide `guide`

Routes: web `/guides/:slug`; none in the app. Signed in or out. Purpose: one guide's article, its "In the app" screenshots and related guides. States: loading (none), empty (an unknown slug shows "Guide not found" with "All guides"), error (none). Screenshots load from zwipe.net.

| id | control | does | where | flag |
|---|---|---|---|---|
| guide.tag | A tag under the title | Opens the guides index filtered to that tag | web | - |
| guide.gallery.prev | Gallery: Previous screenshot | Steps back, wrapping round; shows only with more than one screenshot | web | - |
| guide.gallery.next | Gallery: Next screenshot | Steps on, wrapping round | web | - |
| guide.gallery.keys | `←` `→` or `h` `l` | Step the gallery while focus is in it or on nothing | web | - |
| guide.related | A related guide link | Opens that guide | web | - |
| guide.missing.back | All guides | Opens the guides index | web | - |

## Card details `card.details`

Routes: none; the drawer from the eye on phones, the pane beside the card on wide, on Add, Remove, the swipe modes and the card page. Purpose: one card's details: kind, rules text, facts, keywords, card roles and Oracle tags, stats. States: loading (a ghost panel), error (stats failing say "Couldn't load the card's stats" with Retry).

| id | control | does | where | flag |
|---|---|---|---|---|
| card.details.close | × in the drawer's title bar, backdrop tap, Esc, back gesture | Closes the drawer | phone | - |
| card.details.flip | Flip | Turns a multi-faced card to its next face, the card image with it | both | - |
| card.details.meld | Meld | Shows a meld half's melded card in its place, or back | both | - |
| card.details.image | Image | Lifts the card up close (`card.lift`); on Add, Remove and the swipe modes | both | - |
| card.details.set | Set chip (symbol and code) | Opens the set's page | both | - |
| card.details.send-to | Send to (paper plane) | Opens Send to for the card; signed in only, and not in the card page's pane | both | - |
| card.details.printings | Printings | Opens the Printings sheet; left out on Add's Maybe pile | both | - |
| card.details.keyword | A keyword chip | Shows or hides its reminder text | both | - |
| card.details.role | A card role chip | Eases open the Oracle tags under that role; "Other tags" holds the rest. A role with no tags is plain | both | - |
| card.details.tag | An Oracle tag chip | Shows its description ("No description yet" without one) | both | - |
| card.details.tag-examples | Examples under a tag's description | Opens that tag's example cards; only where the screen offers them (the card page, the Oracle tags dictionary) | both | - |
| card.details.stats-fold | Decks, Swipes, As a commander fold headers | Open or shut each stats section; the shut set holds for the session | both | - |
| card.details.stats-retry | Retry under the stats | Fetches the stats again | both | - |

## Printings `card.printings`

Routes: none; a sheet from Printings or `p`. Purpose: every printing of a card in a cover flow, to pick one or only to look. States: loading (ghost flow and info), error ("Couldn't load printings"; signed out it offers Retry). Picking toasts "Printing saved" where the host says so; leaving with another printing in view on a picking sheet toasts "Printing unchanged".

| id | control | does | where | flag |
|---|---|---|---|---|
| card.printings.prev | Previous printing | Steps the flow back | both | - |
| card.printings.next | Next printing | Steps the flow on | both | - |
| card.printings.side-card | Tap a side card | Moves it to the middle | both | - |
| card.printings.drag | Drag, swipe or sideways scroll | Moves through the printings | both | - |
| card.printings.middle | Click the middle card | Picks it, where the sheet picks | wide | - |
| card.printings.pick | Save | Picks the printing in view; grayed until it differs. Absent where the sheet only looks (Remove, the swipe modes, grids) | both | - |
| card.printings.image | Image | Lifts the printing in view up close | both | - |
| card.printings.face | Flip or Meld | Turns the printings that have another face | both | - |
| card.printings.close | ×, backdrop tap, drag to the edge, Esc | Closes the sheet | both | - |
| card.printings.key.step | `←` `→` or `h` `l` | Previous or next printing | web | - |
| card.printings.key.enter | Enter | Picks the printing in view, where the sheet picks | web | - |
| card.printings.key.v | `v` | Flip or meld | web | - |
| card.printings.key.i | `i` | Lifts the printing in view | web | - |

## Image lift `card.lift`

Routes: none; over the screen from Image, a double tap on a swipe card, or `i`. Purpose: look at a card large. States: none.

| id | control | does | where | flag |
|---|---|---|---|---|
| card.lift.drag | Drag the card | Carries and turns it in 3D; let go and it springs back; a second finger does nothing meanwhile. Under 600px a sideways drag turns it right over and it stays on the screen. A double-faced card dragged far enough rests on its other face | both | - |
| card.lift.flick | Flick and let go | Throws the card off screen and closes the view | both | - |
| card.lift.tap-out | Tap the dimmed screen | Sets the card back down | both | - |
| card.lift.flip | Flip button | Turns a double-faced card | both | - |
| card.lift.key.set-down | Esc or `i` | Sets the card down | web | - |
| card.lift.key.v | `v` | Turns the card or toggles its Meld | web | - |

## Send to `card.send-to`

Routes: none; a popup from a Send to button or Shift+P. Signed in only. Purpose: add the card to another of the user's decks. States: loading (ghost deck chips sized to the last list), empty ("No other decks yet"), error (a failed send toasts "Already in {deck}" for a duplicate, else the error's own words).

| id | control | does | where | flag |
|---|---|---|---|---|
| card.send-to.close | ×, a tap outside, Esc | Closes the popup | both | - |
| card.send-to.board | Board chips: Main, Maybe, Side | Picks the board the card goes on; the last pick is kept for the session | both | - |
| card.send-to.deck | A deck chip | Adds one copy in the printing's default finish to that deck on the picked board, closes the popup and toasts "Sent to {deck}, {board}". Lists every deck but the one the screen is on, most recently changed first. A send from a deck's own screen goes on that deck's undo | both | writes |

## Filter `card.filter`

Routes: none; the side drawer from a dock's funnel, `f` or `/`, on Add, Remove and a set's page. Purpose: narrow and sort the cards a pile or grid shows. States: loading (catalog lists warn "Filter lists didn't load, trying again" on failure). The first section opened shows the one-time filter hint.

| id | control | does | where | flag |
|---|---|---|---|---|
| card.filter.close | ×, backdrop tap, drag right, Esc | Closes and drops unapplied edits ("Filter unchanged") | both | - |
| card.filter.hint | `?` in the title bar | Opens the filter hint | both | - |
| card.filter.section | Section headers: Text, Types, Format (Add and Remove only), Mana and stats, Roles and tags, Printing, Sort, Config | Open or close each section | both | - |
| card.filter.section-clear | A section's clear button | Unsets everything in that section; shows while it has something set | both | - |
| card.filter.text | Name, Oracle text, Flavor text fields (Includes and Excludes) | Match text in each | both | - |
| card.filter.mode | Mode chips: Any or All, Exact or Range, Include or Exclude | Switch how a row matches, moving its values over | both | - |
| card.filter.chips | Chip rows: basic types, color identity, mana produced, rarity, format, legal in, currency, sort key and order | Toggle each choice. Format rows show on Add and Remove only | both | - |
| card.filter.picker | Typeahead and Browse on picker rows (types, artist, set, card roles, Oracle tags) | Search a list and pick values; picked chips have a × to take them off, and an Includes or Excludes label line has a × that clears its picks | both | - |
| card.filter.oracle-info | Oracle tags info button | Explains Oracle tags | both | - |
| card.filter.dictionary | Oracle tags Browse | Opens the Oracle tags dictionary (`card.oracle-tags`) | both | - |
| card.filter.number | Mana value, power, toughness, price boxes and steppers | Set an exact value or a range. A mana value or price that isn't a number turns its box red over a line that says what to type, until it is fixed | both | - |
| card.filter.config | Config tri-toggles: Is playable, Is digital, Is oversized, Is promo, Has content warning | Each cycles through on, off and either | both | - |
| card.filter.reset | Reset (eraser) | Stages the screen's default filter for Apply; quiet on a set's page; Add's keeps Synergy | both | - |
| card.filter.apply | Apply (check) | Applies the draft to the screen. Add's Search refuses an empty filter | both | - |
| card.filter.key.enter | Enter | Applies | web | - |

## Oracle tags `card.oracle-tags`

Routes: none; the dictionary drawer from the filter or a picker, and the examples over the screen from a tag's Examples. Purpose: look up Oracle tags, use one in the filter, and see example cards for it. States: dictionary loading (ghost rows), error ("Couldn't load Oracle tags. Close this and try again." and a toast); examples loading (a ghost card), empty ("No examples yet"), end ("No cards left. Swipe down to go back."), a failed next page past the last card ("Couldn't load cards" with Retry), "Already at the first card" toast. The examples' one-time hint opens on first use.

| id | control | does | where | flag |
|---|---|---|---|---|
| card.oracle-tags.search | Search field "Search tags or descriptions" | Narrows the tags | both | - |
| card.oracle-tags.letter | Letter rail | Jumps to that letter | both | - |
| card.oracle-tags.examples | A row's Examples | Opens the tag's example cards | both | - |
| card.oracle-tags.use | A row's Use | Puts the tag into the filter or picker that opened the dictionary | both | - |
| card.oracle-tags.close | ×, Esc | Closes the dictionary | both | - |
| card.oracle-tags.key.slash | `/` | Focuses the search | web | - |
| card.oracle-tags.key.letter | A letter key | Jumps to that letter while the search is empty and unfocused | web | - |
| card.oracle-tags.examples.next | Swipe left, Next, `←` `h` | Next example card | both | - |
| card.oracle-tags.examples.back | Swipe down, Back one, `↓` `j` `u` | Previous example card | both | - |
| card.oracle-tags.examples.retry | Retry past the last card | Asks for the failed page again | both | - |
| card.oracle-tags.examples.eye | Card details (eye) | Opens the card's details; beside the card on wide | phone | - |
| card.oracle-tags.examples.keys | `p`, Shift+P, `d`, `v`, `i` | Printings, Send to, details, flip, lift | web | - |
| card.oracle-tags.examples.close | Back, Esc | Closes the examples | both | - |

## Couldn't tell from the code

- Collection page and collection import/export: no route in either router, and no screen named Collection in zwiper-web or zwiper. Memory says it shipped on both on 2026-11-19; either it was removed or it lives under another name I didn't find.
- The Send to popup draws no search field even though `zwipe_ui::send_to` still has `SEARCH_PLACEHOLDER`, `FILTER_PAST` (10) and `NO_MATCH`; the old feature map lists a search field. The code passes an empty filter, so I left the field out.
- Whether the Deck drawer's charts and command zone have their own tap targets (chart tooltips, commander links) on Add and Remove. I listed the drawer as one control.
- The guide page passes no `on_hint` to its frame, though the article draws `ScreenHintButton`; I couldn't tell whether a `?` shows there, so I left it out.
- Which hint dialogs carry a "See guide" link, and whether in the app it leaves the app for app.zwipe.net/guides (which would make it `external`).
- The exact app behavior of the browse swipe mode's dock (labels shown or arrows only) and whether the app grid cards carry the Flip button; I read the web side closely and the app only for routes and the card page.
- Whether a skip on Add should count as `destructive`: it hides the card from Search for a week, and undo deletes it, so I flagged it `writes` only.
- The card page's Image button: neither the wide pane nor the phone drawer passes `on_image`, so on the card page only `i` (web) lifts the card. It may be an oversight rather than a choice.
- The one-time hints on Add, Remove, Sets and the filter record that they were seen on the server when they open; I put them under States rather than as flagged controls.
