# Decks

Decks, the deck page (the owner's and a shared one), Create and Edit deck, Commanders and Playstyle. The keys every page answers (`?`, Shift+H, `t`, `g g`, Shift+G, the card search's `/` where no screen key takes it) are in `shell.md`. The filter sheet, Printings, the image preview, Send to, the Oracle tag dictionary and examples, and the Add and Remove swipe screens are in `cards.md`; entries here say where they open from.

The deck page has its own breakpoint: from 1200px the web lays the cards out beside a side column. Under 1200px, and in the app, the deck opens on a full-screen Cards layer over its Profile. In this file `wide` still means web from 900px; controls that turn on the 1200px line say so.

## Decks `decks`

Routes: web `/decks`; app `Router::DeckList` at `/deck`. Purpose: every deck the user has, grouped, sorted and narrowed by color and tag, with the way into Create deck. States: loading (the control rows as ghosts, ghost deck rows, the Create deck button or the dock's `+` a ghost), empty ("No decks yet", "Start one and swipe cards into it, or import a decklist." and a Create deck button), error ("Couldn't load decks" with Retry), no match ("No decks match" with Clear filters).

| id | control | does | where | flag |
|---|---|---|---|---|
| decks.hint | `?` in the title | Opens the Decks hint, which also opens once on its own the first time the list has decks | both | - |
| decks.group | Group chips: None, Format, Color, Tag | Groups the decks under fold heads; None lists the rows with no heads. A deck with several tags shows under each tag | both | - |
| decks.sort.key | Sort chips: Name, Size, Format, Last changed, Price | Sorts the decks. Last changed and Price show only when the server sends them. The web keeps the sort in browser storage; the app keeps it until it restarts | both | - |
| decks.sort.direction | Ascending and Descending chips | Picks the order; a tap on the lit chip does nothing | both | - |
| decks.show.all | All chip | Clears every color and tag pick | both | - |
| decks.show.color | W, U, B, R, G pip chips | Each toggles decks of that color in the list | both | - |
| decks.show.tags-fold | Tags chip | Opens or shuts the full row of deck tags. Shut, the picked tags stay beside it as lit chips. Shows only when some deck has a tag | both | - |
| decks.show.tag | A tag chip (in the tag row, or a kept pick beside Tags) | Toggles decks with that tag | both | - |
| decks.group.fold | A group's head | Opens or shuts that group; Enter or Space on a focused head does the same | both | - |
| decks.row | A deck row (art, name, pips, format, command zone, count, price) | Opens the deck. The count chip turns to the warning color when the count misses the format's size | both | - |
| decks.empty.create | Create deck button (empty list) | Opens Create deck, or toasts "Verify your email to create more than one deck" for an unverified account that already has a deck | both | - |
| decks.no-match.clear | Clear filters button | Clears the color and tag picks | both | - |
| decks.error.retry | Retry button | Loads the decks again | both | - |
| decks.create | Create deck button after the title's `?`, where the page draws the title (wide web) | Same as `decks.empty.create` | web | - |
| decks.dock.create | `+` in the dock (Create), where the top bar carries the title (phone web, the app); rides above the footer on the web | Same as `decks.empty.create` | both | - |
| decks.key.move | `↑` `↓` `←` `→` and `h` `j` `k` `l` | Move a cursor across the decks as laid out, across groups (two decks to a line on a wide window) | web | - |
| decks.key.ends | `Home`, `End` | First or last deck | web | - |
| decks.key.open | `Enter` | Opens the deck under the cursor | web | - |

## Create deck `deck-new`

Routes: web `/decks/new`; app `Router::CreateDeck` at `/deck/create`. Purpose: a new deck's profile: name, format, command zone, power level, tags, card targets and budget. Edit deck draws the same form, so this table covers both. States: ready at once (no load); a commander handed over from Commanders arrives already in the Commander field with the format set to Commander. A save that fails keeps the form; a name already taken shows "You already have a deck with that name" under the name field until it changes.

| id | control | does | where | flag |
|---|---|---|---|---|
| deck-new.hint | `?` in the title | Opens the Create deck hint, which also opens once on its own | both | - |
| deck-new.back | Back arrow | Leaves the form. With unsaved changes the leave guard asks "Leave without saving?" with Stay and Leave ("This deck won't be created.") | both | - |
| deck-new.field-hint | `?` beside a field's label | Opens that field's hint (Deck name, Format, each command zone slot, Power level, the three tag fields, Card targets, Price target) | both | - |
| deck-new.name | Deck name field | The deck's name, up to 64 characters, with a live error line under it. Required: Save stays off until it holds text | both | - |
| deck-new.format | Format field | Opens the Format picker | both | - |
| deck-new.format.clear | × in the Format field | Clears the format | both | - |
| deck-new.format-picker.search | Format picker's Search field | Narrows the formats. Enter takes the top match, picks it and saves the picker; `/` focuses the field | both | - |
| deck-new.format-picker.choice | A format chip | Picks that format, its details shown in the bar under the chips; tapping the picked one clears it. A change of format clears the command zone picks that no longer fit | both | - |
| deck-new.picker.save | ✓ in the picker's dock (Save) | Keeps the picker's picks and closes it; off until something changed | both | - |
| deck-new.picker.close | × in the picker's title bar, or the backdrop | Closes the picker. With changes it asks: Keep editing, or Discard | both | - |
| deck-new.picker.hint | `?` in the picker's title bar | Opens the picker's hint | both | - |
| deck-new.slot.input | Commander, Partner, Background, Signature spell fields | Type to search cards for that slot; results drop down under the field as chips. Each slot shows only when the format has it. In the app a tap on a filled field clears its card | both | - |
| deck-new.slot.result | A result chip | Fills the slot. A "Partner with" commander also searches for its partner and fills it ("Partner found and selected: name") | both | - |
| deck-new.slot.filter | Filter chip on a slot's label row | Narrows the slot's search to cards that fit the slot | both | - |
| deck-new.slot.swipe | Swipe chip on a slot's label row | Opens Swipe select for that slot; a right swipe fills it (see `commanders.swipe.*` for the swipe controls) | both | - |
| deck-new.slot.clear | × in a slot field | Clears the typed search, or the picked card when there is no search | both | - |
| deck-new.slot.key | `↑` `↓` and `Enter` in a slot field | Move through the result chips (wrapping) and pick the lit one, else the top one | web | - |
| deck-new.power | Power level option buttons | Picks the power level; tapping the picked one clears it | both | - |
| deck-new.power.clear | × on the Power level label row | Clears the power level | both | - |
| deck-new.deck-tags | Deck tags field | Opens the Deck tags picker, which says "Couldn't load deck tags" with Retry when its list can't load; the count shows picks against the cap | both | - |
| deck-new.oracle-tags | Oracle tags field | Opens the Oracle tags picker, which says "Couldn't load Oracle tags" with Retry when its list can't load | both | - |
| deck-new.tags.remove | × on a picked tag chip in a tag field | Removes that tag | both | - |
| deck-new.tags.clear | × on a tag field's label row | Clears all of that field's tags | both | - |
| deck-new.tag-picker.search | Tag picker's Search field | Narrows the tags. Enter adds the top match and keeps the picker open; `/` focuses the field | both | - |
| deck-new.tag-picker.choice | A tag chip in a picker | Toggles the tag; past the cap it toasts "Up to N deck tags" or "Up to N Oracle tags". Closing the Deck tags picker can add Oracle tags its tags imply ("Oracle tags derived from your deck tags") | both | - |
| deck-new.tag-picker.clear | × beside the picker's count | Clears the picker's picks | both | - |
| deck-new.oracle-tags.browse | Browse button in the Oracle tags picker | Opens the Oracle tag dictionary; its Use adopts a tag into the deck ("Tag added to deck", "Tag already added") | both | - |
| deck-new.other-tags | Other tags chips | Toggle each descriptive tag | both | - |
| deck-new.other-tags.clear | × on the Other tags label row | Clears them | both | - |
| deck-new.card-targets | Card targets field | Opens the Card targets drawer. The field shows each target that has a number ("Lands 37", "Ramp 10") | both | - |
| deck-new.card-targets.fewer | `−` on a target in the drawer: Lands, Ramp, Draw, Removal, Wipes | Steps that target down from the format's default or the set value, to 0 at the lowest | both | - |
| deck-new.card-targets.more | `+` on a target in the drawer | Steps it up | both | - |
| deck-new.card-targets.clear | × on a target's label row, there once the user set one | Goes back to the format's default, shown as "N (default)", or "Not set" where the format has none | both | - |
| deck-new.price | Price target field | A decimal budget; empty or 0 is none. Left holding text that isn't a number, it turns red over "Enter a price like 2.50", and Save sends nothing and brings that line into view | both | - |
| deck-new.price.clear | × in the Price target field | Clears it | both | - |
| deck-new.price.currency | USD, EUR, TIX option buttons | Picks the budget's currency, which the deck page's prices start on | both | - |
| deck-new.save | ✓ in the dock (Save, "Saving…" while out) | Creates the deck and opens it | both | writes |
| deck-new.key.enter | `Enter` in any field but a slot search | Submits the form, as Save does | both | writes |
| deck-new.key.esc | `Esc` | Closes an open picker | web | - |

## Edit deck `deck-edit`

Routes: web `/decks/:deck_id/edit`; app `Router::EditDeck` at `/deck/update/:deck_id`. Purpose: change a saved deck's profile, in the same form as Create deck: every `deck-new.*` field, picker and key works the same here. States: loading (the form's skeleton, held until the commander's card loads), error ("Couldn't load deck"), a deck the server doesn't have ("Deck not found" with "There's no deck at this address. It may have been deleted, or the link may be incomplete." on the web; the app goes back to Decks).

| id | control | does | where | flag |
|---|---|---|---|---|
| deck-edit.hint | `?` in the title | Opens the Edit deck hint | both | - |
| deck-edit.back | Back arrow | Goes back to the deck. With unsaved changes the leave guard asks "Leave without saving?" ("Your changes will be lost.") with Stay and Leave | both | - |
| deck-edit.save | ✓ in the dock (Save) | Shows only while something differs from the saved deck; sends only the changed fields, then returns to the deck | both | writes |
| deck-edit.key.enter | `Enter` | Submits the form; with nothing changed it toasts "No changes to save" | both | writes |
| deck-edit.key.esc | `Esc` | Closes the open picker or sheet; with nothing open, goes back as Back does | web | - |

## Deck `deck`

Routes: web `/decks/:deck_id` with `?view=profile` or `?view=cards` (`/decks/:deck_id/cards` redirects to `?view=cards`); app `Router::ViewDeck` at `/deck/get/:deck_id?view` (`/deck/card/view/:deck_id` redirects to the Cards). Purpose: the owner's deck: its head and featured cards, the cards as List or Stacks with every edit, the stats, Warnings with fixes, and the deck's actions (Share, Buy, Clone, Import, Export, Clear skips, Delete). States: loading (the head, featured row, controls, bands or stacks, stat folds and docks as ghosts, following the saved List or Stacks), empty ("No cards found" over the bands on the wide page, "No cards" in the Cards layer), error ("Couldn't load deck" with Retry, which also reruns when the connection comes back), a deck the server doesn't have ("Deck not found" dead end on the web; the app goes back to Decks). A filter restored from Back toasts "Filter is active". Wide is 1200px and up on the web (`DECK_SIDE_PX`); under it the web shows the Cards layer with a Cards/Profile switch.

| id | control | does | where | flag |
|---|---|---|---|---|
| deck.hint | `?` beside the deck's name | Opens the deck's hint, which also opens once on a user's first deck | both | - |
| deck.more | More options button beside the name | Opens the deck's menu: Share, Buy, then Clone, Import, Export, then Clear skips and Delete in the danger color | both | - |
| deck.more.share | Share | Opens the Share dialog; off until the profile loads | both | - |
| deck.more.buy | Buy | Opens the store dialog for the whole deck; off until the store links load | both | - |
| deck.more.clone | Clone | Opens the Clone dialog; off until the profile loads | both | - |
| deck.more.import | Import | Opens the Import drawer | both | - |
| deck.more.export | Export | Opens the Export drawer; off while the deck has no cards | both | - |
| deck.more.clear-skips | Clear skips | Opens the Clear skips dialog | both | - |
| deck.more.delete | Delete | Opens the Delete dialog | both | - |
| deck.head.facts | Head chips (count toward the format's size, format, power level, command zone, tags, price, warnings) | Read only. The count and warnings chips take the warning color; all follow edits with no reload | both | - |
| deck.view-switch | Cards and Profile chips under the head | Moves between the Cards layer and the Profile through the route (`?view=profile`) | phone | - |
| deck.featured | A featured card (commander, MVPs), its role under its picture; one with no picture, or whose picture fails, shows its text, name first | Opens its details as the same card in the list does, else its image. On the web it is a keyboard stop: `↑` or `k` from a column's top card reaches it, Enter opens it. Under 1200px they show as a strip under the switch | both | - |
| deck.featured.flip | Flip or Meld beside a featured card's role | Turns the card to its other face, or shows its meld | both | - |
| deck.quick-add | Quick add field | Searches from two characters after a pause and offers five names, skipped and removed cards included | both | - |
| deck.quick-add.result | A Quick add result | Adds the card's cheapest regular printing to the main board, toasts "Added name" and clears the box | both | writes |
| deck.quick-add.key | `↑` `↓`, `Enter`, `Esc` in Quick add | Move through the results, add the lit one, close the results and leave the box | web | writes |
| deck.view | View chips: List, Stacks | Lists the cards as grouped rows or as one stack per group; remembered | both | - |
| deck.group | Group chips: Type, Mana value, Color, Card role | Regroups the cards | both | - |
| deck.boards | Boards chips: Main, Maybe, Side | Each toggles that board's cards in the list; turning the last one off turns Main back on. Maybe and Side are off while that board is empty | both | - |
| deck.show.tokens | Show: Tokens | Lists the tokens the deck makes; shows only when it makes any | both | - |
| deck.show.zone | Show: Command zone | Lists the command zone; shows only on formats with one | both | - |
| deck.show.art | Show: Art | Shows the rows' art; grayed out in Stacks, which always show art | both | - |
| deck.show.flagged | Show: Flagged | Lists only flagged cards; grayed out with none flagged, and turns off when the last flag goes | both | - |
| deck.fold-all | Fold-all button at the end of Show | Shuts every group, or opens every group once all are shut | both | - |
| deck.group.fold | A group's head ("Creatures (12)", Commander, Lands, Maybeboard, Sideboard, Tokens) | Opens or shuts the group; Enter or Space on a focused head does the same | both | - |
| deck.group.buy | Cart on a group's head | Opens the store dialog for that group's cards | both | external |
| deck.row | A card row (List) | Opens the row's details and actions in place, or shuts them | both | - |
| deck.row.hover | Mouse over a row | Shows the card's image preview in the far corner, one at a time, none while a row is open | web | - |
| deck.stack.card | A card in a stack (Stacks) | With a mouse: hover reveals it, a click opens its details drawer, a click on the open card closes it. On touch: the first tap reveals, the second opens the drawer, a third closes it; a tap off every card closes the reveal | both | - |
| deck.drawer | The Stacks details drawer | The card's details with the same actions as an open row; a side panel from 1200px, a sheet under the Cards below it. ×, the backdrop or `Esc` close it | both | - |
| deck.card.printings | Printings button | Opens Printings for the card; a pick there saves that printing and finish to the deck (command zone cards too) | both | writes |
| deck.card.image | Image button | Opens the card's image preview | both | - |
| deck.card.send-to | Send to button | Opens Send to for the card | both | - |
| deck.card.flip | Flip or Meld button | Turns the card to its other face, or shows its meld | both | - |
| deck.card.star | Star / Unstar button | Stars the card as an MVP (main board only); a fourth toasts "This deck already has 3 MVPs" | both | writes |
| deck.card.flag | Flag / Unflag button | Flags the card; the flag also shows on its row and tile | both | writes |
| deck.card.fewer | `−` on the stepper (One fewer) | One copy fewer; at one copy it removes the card, with no notice | both | writes |
| deck.card.more | `+` on the stepper (One more) | One copy more; off at 99 copies | both | writes |
| deck.card.move | Mainboard, Maybeboard, Sideboard buttons | Move the card to the other board; each row offers the two boards it isn't on | both | writes |
| deck.card.role | A card role chip in the details | Opens that role's Oracle tags under it | both | - |
| deck.card.tag | An Oracle tag chip in the details | Shows the tag's description and an Examples button that opens its example cards | both | - |
| deck.card.stats | Stat folds at the end of the details | Each opens or shuts; fetched when the row opens | both | - |
| deck.dock.edit | Edit (pencil) in the dock | Opens Edit deck | both | - |
| deck.dock.add | `+` in the dock (Add) | Opens the Add swipe screen | both | - |
| deck.dock.remove | `−` in the dock (Remove) | Opens the Remove swipe screen | both | - |
| deck.dock.filter | Filter (funnel) in the dock | Opens the filter sheet, Format section included; a dot shows while a filter or sort is on | both | - |
| deck.dock.filter-reset | `x` left of Filter in the dock (Reset filter) | Clears the filter at once, with no toast; shows only while a filter is on | both | - |
| deck.dock.undo | Undo in the dock | Reverses the deck's last change from this session (edits, fixes, Quick add, swipes); off when there is nothing to undo | both | writes |
| deck.dock.layout | The docks | From 1200px two docks: Edit, then Add, Remove, Filter, Undo. Under 1200px and in the app: the Profile shows Edit alone, the Cards layer shows Edit, Add, Remove, Filter, Undo | both | - |
| deck.layer.back | Back arrow over the Cards layer | Leaves the deck, as the page's own back does | phone | - |
| deck.layer.hint | `?` in the Cards layer's title | Opens the "Browsing your deck" hint | phone | - |
| deck.fold | A stat fold's head: Targets, Mana, Cards, Budget, Tags, Warnings | Opens or shuts the panel; kept when coming back | both | - |
| deck.targets.edit | The pencil beside Targets, on your own deck | Opens the Card targets drawer over the page; its check saves the changed targets and closes it | both | writes |
| deck.stats.hint | `?` beside a chart's label (Mana curve, Colors, Types, Card roles, Oracle tags) | Opens that chart's hint | both | - |
| deck.stats.role | A role chip under Card roles | Opens that role's Oracle tags under its row, one role at a time | both | - |
| deck.stats.tag | An Oracle tag chip with its count, or one under an opened role | Shows the tag's description and Examples, which opens its example cards | both | - |
| deck.stats.see-more | Show more / Show less under Oracle tags | Shows the tags past the first eight, or folds them again | both | - |
| deck.stats.draw-odds | Earlier turn and Later turn buttons over Card roles | Step the turn the odds are for from the opening hand on; `←` and `→` step it while one has focus | both | - |
| deck.budget.currency | USD, EUR, TIX chips on Budget's head | Shows Total price and Average card price in that currency; starts on the deck's budget currency, not saved | both | - |
| deck.warnings.fix-quantity | Fix to N | Sets the card's copies to N ("Quantity set to N"); goes on Undo | both | writes |
| deck.warnings.remove | Remove | Takes the card out of the deck ("Card removed"); goes on Undo | both | writes |
| deck.warnings.clear | Clear | Clears the commander ("Commander cleared") | both | writes |
| deck.warnings.add-cards | Add cards | Opens the Add swipe screen (a deck under its format's minimum) | both | - |
| deck.warnings.import | Import | Opens the Import drawer (a deck under its minimum) | both | - |
| deck.warnings.unpriced | Show / Hide on the Unpriced warning | Shows the cards with no price in the Budget's currency as chips | both | - |
| deck.warnings.unpriced-card | An unpriced card chip | Opens that card's details, where a priced printing can be picked | both | - |
| deck.share.create | Create link (Share dialog, not yet shared) | Makes the share link and copies it ("Share link copied"); the dialog stays open until it lands | both | writes, external |
| deck.share.url | The link in the Share dialog | A tap or Tab selects all of it for copying by hand | both | - |
| deck.share.copy | Copy link (shared) | Copies the link ("Share link copied") | both | external |
| deck.share.stop | Stop sharing (shared) | Disables the link ("Link disabled"); sharing again makes a new one | both | writes, destructive |
| deck.share.close | Close | Closes the Share dialog | both | - |
| deck.buy.store | TCGplayer, Card Kingdom (store dialog) | Opens the deck's or group's cards at that store | both | external |
| deck.buy.close | Close (store dialog) | Closes it | both | - |
| deck.clone.name | New deck name field (Clone dialog) | Prefilled "name (clone)", judged as Create's name; a taken name says so under it | both | - |
| deck.clone.save | Clone ("Cloning…" while out) | Copies the deck under the new name, toasts "Cloned as "name"" and opens the copy; off until the name passes | both | writes |
| deck.clone.cancel | Cancel | Closes the Clone dialog | both | - |
| deck.clear-skips.confirm | Clear skips (Clear skips? dialog) | Brings back every card this deck's Add screen skipped or removed ("Skips cleared"); can't be undone | both | writes, destructive |
| deck.clear-skips.cancel | Cancel | Closes the dialog | both | - |
| deck.delete.confirm | Delete (Delete deck? dialog) | Off for a short countdown after the dialog opens, then deletes the deck and replaces the page with Decks | both | writes, destructive |
| deck.delete.cancel | Cancel | Closes the dialog | both | - |
| deck.import.from | From chips: Text, Archidekt | Picks a pasted decklist or an Archidekt link | both | - |
| deck.import.mode | Mode chips: Add, Replace | Add merges into the board; Replace empties the board first | both | - |
| deck.import.board | Board chips: Main, Maybe, Side | Picks the board the import goes to | both | - |
| deck.import.text | Paste decklist box | The decklist; Enter is a new line | both | - |
| deck.import.url | Paste an Archidekt deck URL field | The link; Enter submits. A link Archidekt can't import shows its error under the field. An Archidekt import also sets the format and command zone on a deck that has none | both | - |
| deck.import.submit | ✓ in the drawer's dock (Import, "Importing…" while out) | Runs the import, then lists Imported, Failed and what it set on the deck; clears the deck's Undo | both | writes |
| deck.import.key | `Ctrl+Enter` or `Cmd+Enter` | Runs the import from anywhere in the drawer | web | writes |
| deck.import.replace | Replace (confirm dialog for Replace mode) | Confirms emptying the board before the import; Cancel goes back | both | writes, destructive |
| deck.import.back | Back (results) | Returns to the form with the failed lines refilled | both | - |
| deck.import.hint | `?` in the drawer's title bar | Opens the Import hint, which also opens once on its own | both | - |
| deck.import.close | × or the backdrop | Closes the Import drawer | both | - |
| deck.export.include | Include chips: Main, Maybe, Side | Picks the boards in the decklist; at least one stays on | both | - |
| deck.export.list | Decklist box | The deck as text, read only | both | - |
| deck.export.copy | Copy in the drawer's dock | Copies the decklist; the button shows Copied with a check for a moment instead of a toast | both | - |
| deck.export.hint | `?` in the drawer's title bar | Opens the Export hint | both | - |
| deck.export.close | × or the backdrop | Closes the Export drawer | both | - |
| deck.key.move | `↑` `↓` `←` `→` and `h` `j` `k` `l` | Move the cursor between cards; `↑` or `k` from a column's top goes up into the featured cards | web | - |
| deck.key.ends | `Home`, `End` | First or last card | web | - |
| deck.key.open | `Enter` | Opens the card under the cursor | web | - |
| deck.key.printings | `p` | Printings for the cursor's card, else the open one | web | - |
| deck.key.send-to | `Shift+P` | Send to for that card | web | - |
| deck.key.image | `i` | Its image preview | web | - |
| deck.key.flip | `v` | Flips it, or toggles its Meld | web | - |
| deck.key.details | `d` | Opens or closes its details | web | - |
| deck.key.maybeboard | `m` | Moves it to the maybeboard | web | writes |
| deck.key.sideboard | `s` | Moves it to the sideboard | web | writes |
| deck.key.star | `Shift+S` | Stars or unstars it | web | writes |
| deck.key.flag | `Shift+F` | Flags or unflags it | web | writes |
| deck.key.fewer | `-` | One copy fewer | web | writes |
| deck.key.more | `+` or `=` | One copy more | web | writes |
| deck.key.undo | `u`, `Ctrl+Z` | Undo, as the dock's Undo | web | writes |
| deck.key.filter | `f` | Opens the filter | web | - |
| deck.key.filter-name | `/` | Opens the filter at its Name field | web | - |
| deck.key.quick-add | `q` | Focuses Quick add | web | - |
| deck.key.add | `a` | Opens the Add swipe screen | web | - |
| deck.key.remove | `r` | Opens the Remove swipe screen | web | - |
| deck.key.edit | `e` | Opens Edit deck | web | - |
| deck.key.esc | `Esc` | Closes the open sheet, drawer, menu or preview; never closes the Cards layer | web | - |

## Shared deck `shared-deck`

Routes: web `/:owner/deck/:slug/:token` with `?view=profile` or `?view=cards`; no app route. Only the token names the deck: a stale owner or slug is rewritten in place to the deck's current one. Purpose: a deck someone shared, read only, open to everyone (signed in or out). It is the deck page with every edit control left out. States: loading (the deck page's ghosts), dead end ("Deck not shared", "The owner may have stopped sharing it, or the link may be incomplete." with a back arrow to the screen before or Home), error ("Couldn't load this deck" with Retry). Wide is 1200px and up on the web (`DECK_SIDE_PX`); under it the web shows the Cards layer with a Cards/Profile switch.

| id | control | does | where | flag |
|---|---|---|---|---|
| shared-deck.hint | `?` beside the name | Opens the shared deck's hint | web | - |
| shared-deck.more | More options button | Opens a menu with Export alone | web | - |
| shared-deck.more.export | Export | Opens the Export drawer (same controls as `deck.export.*`); off while the deck has no cards | web | - |
| shared-deck.head | Head chips with "by owner" | Read only, as `deck.head.facts` | web | - |
| shared-deck.dead-end.back | Back arrow on the dead end | Goes to the screen before, or Home | web | - |
| shared-deck.error.retry | Retry | Loads the deck again | web | - |
| shared-deck.view-switch | Cards and Profile chips | As `deck.view-switch` | phone | - |
| shared-deck.featured | A featured card and its Flip or Meld | As `deck.featured` and `deck.featured.flip` | web | - |
| shared-deck.view | View chips: List, Stacks | As `deck.view` | web | - |
| shared-deck.group | Group chips | As `deck.group` | web | - |
| shared-deck.boards | Boards chips | As `deck.boards` | web | - |
| shared-deck.show | Show chips: Tokens, Command zone, Art, Flagged | As `deck.show.*`; Flagged lists the owner's flags, read only | web | - |
| shared-deck.fold-all | Fold-all button | As `deck.fold-all` | web | - |
| shared-deck.group.fold | A group's head | As `deck.group.fold` | web | - |
| shared-deck.group.buy | Cart on a group's head | Opens the store dialog for the group | web | external |
| shared-deck.row | A card row or stack card | Opens its details, as `deck.row` and `deck.stack.card`, with Image, Printings (to look only), Flip or Meld, role and tag chips and stat folds; no stepper, star, flag or moves | web | - |
| shared-deck.row.hover | Mouse over a row | Image preview, as `deck.row.hover` | web | - |
| shared-deck.dock.filter | Filter (funnel) in the dock | Opens the filter sheet; a dot shows while a filter or sort is on | web | - |
| shared-deck.dock.filter-reset | `x` left of Filter in the dock (Reset filter) | Clears the filter; shows only while a filter is on | web | - |
| shared-deck.dock.buy | Cart in the dock | Opens the store dialog for the deck (from 1200px in the deck dock beside the filter; below it in the Profile's dock) | web | - |
| shared-deck.buy.store | TCGplayer, Card Kingdom | Opens the cards at that store | web | external |
| shared-deck.fold | Stat fold heads and their charts | As `deck.fold`, `deck.stats.*` and `deck.budget.currency`; Warnings read only, no fixes | web | - |
| shared-deck.warnings.unpriced | Show / Hide and the unpriced card chips | As `deck.warnings.unpriced` and `deck.warnings.unpriced-card` | web | - |
| shared-deck.layer.back | Back arrow over the Cards layer | Leaves the deck, to the screen before or Home | phone | - |
| shared-deck.key.move | `↑` `↓` `←` `→`, `h` `j` `k` `l`, `Home`, `End`, `Enter` | Move the cursor, reach the featured cards, open a card, as on the owner's page | web | - |
| shared-deck.key.read | `p`, Shift+P, `i`, `v`, `d` | Printings (to look), Send to (signed out: Create account, then back to the card's Send to), image, flip, details for the cursor's or open card | web | - |
| shared-deck.key.filter | `f`, `/` | Open the filter, or at its Name field | web | - |

## Commanders `commanders`

Routes: web `/commanders` (`/maybeboard` redirects here); app `Router::Commanders` at `/commanders`. Purpose: the commander maybeboard (commanders saved for later) and the suggested commanders, one filter over both. Side by side from 900px on the web, Maybeboard on the left; one after the other below it and in the app. States: loading (each list's head, chips and rows as ghosts), Maybeboard error ("Couldn't load your maybeboard"), Maybeboard empty ("No commanders"), Maybeboard filtered empty ("No commanders match"), Suggested error ("Couldn't load your suggestions" with Retry), Suggested empty ("No suggestions right now", or "No commanders match" under a filter). The Suggested list deals from the server with a POST that only reads.

| id | control | does | where | flag |
|---|---|---|---|---|
| commanders.hint | `?` in the title, not shown under 360px | Opens the Commanders hint, which also opens once on its own | both | - |
| commanders.swipe | Swipe after the title's `?` | Opens Swipe select over the suggestions, starting from the screen's filter; a right swipe starts Create deck with the card | both | - |
| commanders.maybeboard.more | More options button on the Maybeboard head | Opens a menu with Clear maybeboard, off while the list is empty | both | - |
| commanders.maybeboard.clear | Clear maybeboard (Clear maybeboard? dialog) | Off for a short countdown, then empties the maybeboard ("Maybeboard cleared"); Cancel closes | both | writes, destructive |
| commanders.maybeboard.quick-add | Quick add field | Searches commanders by name after a pause; the results drop down as chips | both | - |
| commanders.maybeboard.quick-add.result | A Quick add result chip | Puts that commander on the maybeboard, with no notice; a failure says "Couldn't add name" | both | writes |
| commanders.maybeboard.quick-add.key | `↑` `↓`, `Enter`, `Esc` in Quick add | Move through the results, save the lit one, close the results keeping the text | web | writes |
| commanders.maybeboard.quick-add.clear | × in Quick add | Clears the search | both | - |
| commanders.maybeboard.art | Show: Art chip | Shows or hides the Maybeboard rows' art | both | - |
| commanders.maybeboard.sort | Sort chips: Latest, Name, Mana value, Color | Sorts the saved commanders; the web keeps the sort in browser storage | both | - |
| commanders.maybeboard.sort.direction | Ascending and Descending chips | Picks the order | both | - |
| commanders.maybeboard.row | A saved commander's row | Opens its details and actions in place (Printings, Image, Send to, Flip, role and tag chips), or shuts them | both | - |
| commanders.maybeboard.row.create | Create deck (open row) | Opens Create deck with this commander, or toasts "Verify your email to create more than one deck" | both | - |
| commanders.maybeboard.row.remove | Remove (open row) | Takes it off the maybeboard, with no notice; a failure says "Couldn't remove name" | both | writes |
| commanders.maybeboard.more-rows | Show more under the list | Shows ten more saved commanders | both | - |
| commanders.suggested.hint | `?` on the Suggested head | Opens the suggestion list's hint | both | - |
| commanders.suggested.more | More options button on the Suggested head | Opens a menu with Clear skips | both | - |
| commanders.suggested.clear-skips | Clear skips (Clear skips? dialog) | Brings back every commander skipped for a week ("Skips cleared"); can't be undone. Cancel closes | both | writes, destructive |
| commanders.suggested.art | Show: Art chip | Shows or hides the Suggested rows' art | both | - |
| commanders.suggested.row | A suggestion's row | Opens its details and actions in place, or shuts them | both | - |
| commanders.suggested.row.why | Why this commander? chip | Opens the reasons: shared Oracle tags by card role and shared colors, or the popular line | both | - |
| commanders.suggested.row.tag | A tag chip in the reasons | Shows its description and Examples, which opens its example cards | both | - |
| commanders.suggested.row.create | Create deck (open row) | Opens Create deck with this commander, behind the same email gate | both | - |
| commanders.suggested.row.maybeboard | Maybeboard (open row) | Saves it to the maybeboard ("Added to maybeboard") and drops it from the list | both | writes |
| commanders.suggested.row.remove | Remove (open row) | Skips it for a week ("Skipped for a week") | both | writes |
| commanders.suggested.more-rows | Show more under the list | Deals the next page of suggestions | both | - |
| commanders.suggested.retry | Retry (load failed) | Deals the first page again | both | - |
| commanders.row.hover | Mouse over a row | Image preview in the far corner | web | - |
| commanders.printings.save | Save in Printings, for a saved or suggested commander | Swaps the shown printing on screen only; a Create deck after it starts with that printing | both | - |
| commanders.dock.filter | Filter (funnel) in the dock | Opens the filter sheet over both lists; a dot while a filter or sort is on | both | - |
| commanders.dock.filter-reset | `x` left of Filter in the dock (Reset filter) | Clears the filter over both lists; shows only while a filter is on | both | - |
| commanders.swipe.pick | Swipe right, Pick button, `→` or `l` | Picks the card: on Commanders it starts Create deck with it; in the deck form it fills the slot | both | - |
| commanders.swipe.skip | Swipe left, Skip button, `←` or `h` | Skips the card. Over the suggestions it is a week's dismissal on the server | both | writes |
| commanders.swipe.save | Swipe up, Save button, `↑` or `k` | Saves the card to the commander maybeboard ("Added to maybeboard"); not offered for a background or signature spell | both | writes |
| commanders.swipe.undo | Swipe down, Undo button, `↓`, `j`, `u`, `Ctrl+Z` | Brings back the last card ("Undid skip", "Removed from maybeboard", "Nothing to undo") | both | writes |
| commanders.swipe.filter | Filter in Swipe select's dock, `f`, `/` | Opens the pile's filter, `/` at its Name field | both | - |
| commanders.swipe.filter-reset | `x` left of Filter in the dock (Reset filter) | Clears the pile's filter and deals it again; shows only while a filter is on | both | - |
| commanders.swipe.suggested | Suggested (bolt) in Swipe select's dock over the suggestions, `s` | Lit by default. Off, the same filter deals the most popular first. A toast says once when the suggestions run out | both | - |
| commanders.swipe.refresh | Refresh in Swipe select's dock, `r` | Deals the pile again ("Stack refreshed") | both | - |
| commanders.swipe.card | `p`, `Shift+P`, `d`, `i`, `v` and the details button | Printings, Send to, details, image and flip for the top card | both | - |
| commanders.swipe.close | Back arrow, `Esc` | Closes Swipe select and stays on the screen; reopening keeps the place | both | - |
| commanders.key.move | `↑` `↓` `←` `→` and `h` `j` `k` `l` | Move the cursor through both lists; `h` and `l` cross between them | web | - |
| commanders.key.ends | `Home`, `End` | First or last card | web | - |
| commanders.key.open | `Enter` | Opens the cursor's row | web | - |
| commanders.key.card | `p`, `Shift+P`, `i`, `v`, `d` | Printings, Send to, image, flip, details for the cursor's or open card | web | - |
| commanders.key.filter | `f` | Opens the filter over both lists | web | - |
| commanders.key.filter-name | `/` | Opens the filter at its Name field | web | - |
| commanders.key.quick-add | `q` | Focuses the Maybeboard's Quick add | web | - |

## Playstyle `playstyle`

Routes: web `/playstyle`; app `Router::Playstyle` at `/playstyle`. Purpose: what the user builds, read from every deck they own: Summary, Colors, Card roles, Oracle tags and their Staples. Suggested commanders live on Commanders. States: loading (a skeleton of every section), error ("Couldn't load your playstyle" on the web, "Couldn't load your suggestions" in the app) with Retry, empty with no decks ("No playstyle yet", "Build a deck to see your playstyle." and a Create deck button), Staples filtered empty ("No staples match").

| id | control | does | where | flag |
|---|---|---|---|---|
| playstyle.hint | `?` in the title | Opens the Playstyle hint, which also opens once on its own | both | - |
| playstyle.retry | Retry (failed load) | Loads the profile and decks again | both | - |
| playstyle.empty.create | Create deck button (empty) | Opens Create deck | both | - |
| playstyle.section.hint | `?` beside Colors, Card roles, Oracle tags, Staples | Opens that section's hint | both | - |
| playstyle.summary | Summary (Decks, Top identity, Top color) | Read only; the hero at the top on a wide window | both | - |
| playstyle.roles.role | A role chip in the Card roles table | Opens that role's Oracle tags under its row, one at a time; a role with no tags is a muted chip that takes no tap | both | - |
| playstyle.roles.tag | A tag chip under an open role | Shows its description and Examples | both | - |
| playstyle.tags.tag | A tag chip in the Oracle tags table | Shows its description and Examples under its row, one at a time; a second tap closes it | both | - |
| playstyle.tags.examples | Examples button | Opens the tag's example cards | both | - |
| playstyle.staples.type | Type chips: All and each card type present | Shows staples of that type; one pick at a time, a tap on the lit one goes back to All | both | - |
| playstyle.staples.color | Color chips: All and each color present | Shows staples of that color, the same way | both | - |
| playstyle.staples.row | A staple's row (its share of the user's decks in place of a count) | Opens its details and actions in place (Printings to look, Image, Send to, Flip, role and tag chips), or shuts them | both | - |
| playstyle.staples.decks | The "N of M decks" chip in an open row | Opens one chip per deck that runs it | both | - |
| playstyle.staples.deck | A deck chip under it | Opens that deck | both | - |
| playstyle.row.hover | Mouse over a row | Image preview in the far corner | web | - |
| playstyle.key.move | `↑` `↓`, `j` `k` | Move the cursor through the Staples | web | - |
| playstyle.key.ends | `Home`, `End` | First or last staple | web | - |
| playstyle.key.open | `Enter` | Opens the cursor's row | web | - |
| playstyle.key.card | `p`, `Shift+P`, `i`, `v`, `d` | Printings, Send to, image, flip, details for the cursor's or open card | web | - |

## Couldn't tell from the code

- Whether the app's Commanders and Playstyle answer every control the web's do (Show more, the Art chips, the hover-free row actions) was read from module docs, not traced line by line. The app's Playstyle error copy may be "Couldn't load your suggestions" (`zwipe_ui::screens::playstyle::LOAD_FAILED`) rather than the web's "Couldn't load your playstyle".
- Whether Esc on Create deck goes back once nothing is open. Edit offers the going-back shortcuts list; Create registers none.
- The exact toast text for a board move from the deck page (only "Moved to mainboard" is a named constant) and for each Undo.
- Whether a shared deck's open row shows a Send to button now that the page provides a `SendTo` (Shift+P sends from it since S87).
- Whether an Archidekt import should carry `external`: the user only sends a link to zwipe's server, which fetches Archidekt itself. It is flagged `writes` only.
- The app's deck page reaches Share, Clone, Import, Export, Clear skips and Delete through the same more options menu; whether its Share copies the link or opens the system share sheet was not traced past the shared model's "Share link copied" toast.
- `deck.dock.undo` is flagged `writes` because undoing a change sends the reverse write; undo of a Replace import is cleared, not reversed.
