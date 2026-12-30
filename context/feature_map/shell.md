# Shell

The frames every screen sits in, the nav and menu, the sign-in screens, Home, Account, Settings, Activity, About, Privacy policy and the 404. Built from the code on `docs/feature-map`; where the app and the web differ, the `where` column says so.

One breakpoint note before the tables: the web nav folds into the hamburger below 1240px, not 900px (`NAV_FOLD_MAX_PX` in `zwiper-web/src/lib/inbound/chrome/media.rs`). Rows about the nav say "web" and give the width in the `does` column, since `wide` and `phone` mean 900px here.

## Frames `shell`

Routes: web layouts `SignedOutGate` and `AuthFrame` over `/login`, `/register`, `/forgot-password`; `OpenFrame` over every other route; `AuthGate` inside it over `/`, `/account`, `/settings`, `/activity` and the deck routes. App layouts `BackHandlerLayout` over every route and `AuthGate` over the signed-in ones. Web redirects: `/changelog` to About, `/config` to Settings, `/maybeboard` to Commanders, `/decks/:id/cards` to the deck's Cards view. App redirect: `/deck/card/view/:id` to the deck's Cards view. Purpose: decides which nav a screen gets and whether it needs a session, and holds the keys, dialogs and banners every screen shares. States: checking (web `SignedOutGate` draws nothing over the themed background while it refreshes a stored session, then goes Home if the session is live or shows the form if not); signed out on a gated route (`AuthGate` draws nothing and pushes Login; the web saves the route in `sessionStorage` first so sign-in returns there, the app always lands on Home); opening (web auth screens only: the logo decodes alone, cards swoop into a sphere, then the nav, pane and footer fade in; no sphere when the browser asks to save data); signed in (web `Shell` nav on every non-auth route, About and Privacy included); signed out on an open route (web `PublicNav`: card pages, search results, Sets, guides, shared decks, About, Privacy, 404); Update required (a build under the server's floor gets one blocking screen); New version available (web banner after a deploy); loading inside each screen is that screen's own.

| id | control | does | where | flag |
|---|---|---|---|---|
| shell.skip-link | Skip to content link | First Tab stop, shown only while focused; moves focus past the nav to the page's content | web | - |
| shell.footer.privacy | Footer Privacy policy link | Opens `/privacy` | web | - |
| shell.footer.community | Footer Community link | Opens zwipe.net/community in the same tab | web | external |
| shell.footer.contribute | Footer Contribute link | Opens zwipe.net/contribute in the same tab | web | external |
| shell.footer.scryfall | Footer Scryfall link | Opens scryfall.com | web | external |
| shell.footer.fan-content | Footer Fan Content Policy link | Opens Wizards' Fan Content Policy | web | external |
| shell.update-required.reload | Reload (Update required screen) | Reloads the page to fetch the current build | web | - |
| shell.update-required.store | Open App Store / Open Play Store | Opens the store page to update the app | app | external |
| shell.new-build.reload | Reload (New version available banner) | Reloads the page onto the newer build; the next in-app move also reloads in full | web | - |
| shell.leave.stay | Stay (Leave without saving dialog) | Drops the held move and keeps the screen and its edits as they were | both | - |
| shell.leave.leave | Leave (Leave without saving dialog) | Disarms the guard and makes the held move (link, back arrow, browser or OS back) | both | destructive |
| shell.leave.unload | Browser's own leave prompt | Reloading or closing the tab while a screen holds unsaved changes asks through the browser | web | - |
| shell.browser-back | Browser back | Closes the top open sheet or dialog first; with none open, leaves the screen (through the leave guard when armed) | web | - |
| shell.os-back | Edge swipe (iOS) or system back (Android) | Closes the top open overlay first, else goes back in the app's history; on a root screen Android opens the home screen and the app stays in Recents, still running | app | - |
| shell.hint.close | Hint dialog close (x, click outside) | Closes the `?` hint | both | - |
| shell.hint.see-guide | See guide (hint and one-time hint dialogs) | Opens the matching guide: the web app's `/guides/...` page on the web, app.zwipe.net's in the app | both | external |
| shell.hint.shortcuts | Keyboard button in a hint dialog | Opens the shortcuts sheet; not drawn on a touch screen | web | - |
| shell.one-time-hint | One-time hint dialog | Opens by itself the first time an account reaches a screen and records it on the server so it never opens again; the screen's `?` reopens it without recording. A deck's page opens one a visit, the cards' first when it has cards. In the app one never opens over another hint; it waits for the next visit. On the web Escape or a press on the page before its own hint opens sends it away until the next visit | both | writes |
| shell.shortcuts.close | Shortcuts sheet close (Esc, close button) | Closes "Keyboard shortcuts" | web | - |
| shell.key.hint | `?` | Opens the topmost open modal's hint, else the page's own hint | web | - |
| shell.key.shortcuts | `Shift+H` | Opens the shortcuts sheet, listing the page's own keys plus the ones every page has; lowercase `h` does not | web | - |
| shell.key.themes | `t` | Opens the Themes sheet, as the menu's palette does | web | - |
| shell.key.top | `g g` | Scrolls the page to the top | web | - |
| shell.key.bottom | `Shift+G` | Scrolls the page to the bottom | web | - |
| shell.key.step | `j` / `k` | Scrolls down or up a tenth of the window, on screens whose own keys don't claim them | web | - |
| shell.key.search | `/` | Puts focus in the nav's card search box; the browser's quick find never opens outside a text field | web | - |
| shell.key.esc | `Esc` | In a text field, leaves the field (a name field with matches open closes them first); otherwise closes the top sheet, menu or dialog, one per press; with nothing open, goes back on a deck's Add, Remove and Edit and in swipe mode of the search results or a set, and does nothing elsewhere | web | - |
| shell.key.enter | `Enter` | With nothing focused, submits the page's form when it has exactly one and no picker, sheet or modal is open | web | - |

## Nav and menu `nav`

Routes: every screen. Web: `Shell` signed in, `PublicNav` signed out (`zwiper-web/src/lib/inbound/shell/top_nav.rs`). App: `ScreenHeader` on each screen (`zwiper/src/lib/inbound/components/screen_header.rs`), the drawer in `navigation/menu.rs`. Purpose: the way between sections, the card search, help, theme and log out. States: web 1240px and up shows one bar (Z mark, back, search box, the section pills, then the footer icons and Log out), with the screen's title at the top of its content; under 1240px and in the app the bar folds to back arrow, search chip, the section title with its `?` in the middle, and the hamburger; the drawer opens from the hamburger with the sections as rows and the footer row at its foot. The current section's entry is lit, never hidden. The web header hides on scroll down and returns on scroll up below the fold width. The app header slides away point for point as the content scrolls down and returns on scroll up; on content too short to scroll it all the way away it stays shown. Home and the auth screens have no back arrow, nor does a shared deck's Profile on the web: the search chip takes the left corner there in the folded header, and the web's wide bar keeps the back slot empty. A shared deck's Cards view has the arrow below 1200px, where it lies over the page.

| id | control | does | where | flag |
|---|---|---|---|---|
| nav.mark | Z mark | Goes Home (Login through the gate when signed out); shimmers while hovered | web | - |
| nav.back | Back arrow | Goes back in this tab's history, else to the screen's parent: Privacy policy to About, a guide to Guides, Create deck to Decks, Edit to the deck's Profile, Add and Remove to the deck's Cards, a deck to the screen that opened it, the rest Home; while an overlay screen sits under the nav it closes that instead | both | - |
| nav.search | Card search (box, or chip that opens the box across the header) | Looks cards up as you type and opens a card, a printing or the results page; box in the bar at 1240px and up, chip below and in the app (see cards.md for the search itself) | both | - |
| nav.title | Section title in the header | Shows the screen's section title in the folded header, under 1240px on the web and always in the app | both | - |
| nav.title.hint | `?` beside the header title | Opens the screen's hint | both | - |
| nav.hamburger | Hamburger (Toggle navigation menu) | Opens or closes the drawer; under 1240px on the web, always in the app | both | - |
| nav.backdrop | Click outside the drawer | Closes the drawer | both | - |
| nav.link.decks | Decks | Opens Decks (`/decks`; app `/deck`); lit on every deck screen | both | - |
| nav.link.playstyle | Playstyle | Opens Playstyle | both | - |
| nav.link.activity | Activity | Opens Activity | both | - |
| nav.link.commanders | Commanders | Opens Commanders | both | - |
| nav.link.sets | Sets | Opens Sets, signed in or out; lit on a set's page | both | - |
| nav.link.guides | Guides | Opens `/guides`, signed in or out; lit on a guide | web | - |
| nav.link.log-in | Log in (signed out) | Opens Login | both | - |
| nav.link.create-account | Create account (signed out) | Opens Register | app | - |
| nav.link.forgot-password | Forgot password (signed out) | Opens Forgot password | app | - |
| nav.link.current | Tapping the lit entry | Closes the menu and stays put | both | - |
| nav.link.new-tab | Ctrl, Cmd, Shift or Alt click on an entry | Left to the browser: opens the section in a new tab or window | web | - |
| nav.foot.help | `!` (Help and feedback) | Opens "Help & feedback" over the menu, which stays open | both | - |
| nav.foot.home | Home icon (signed in) | Opens Home | both | - |
| nav.foot.account | Account icon (signed in) | Opens Account | both | - |
| nav.foot.settings | Settings icon (signed in) | Opens Settings | both | - |
| nav.foot.about | About icon | Opens About; the only section icon signed out | both | - |
| nav.foot.theme | Palette (Theme) | Folds the menu and opens the Themes sheet | both | - |
| nav.foot.log-out | Log out (signed in) | Opens the Log out dialog | both | - |
| nav.log-out.cancel | Cancel (Log out dialog) | Closes the dialog | both | - |
| nav.log-out.confirm | Log out (Log out dialog) | Tells the server, clears the session and lands on Login; on the web a logout that can't reach the server is sent again at the next start or when back online | both | auth |
| nav.help.close | Close (Help & feedback) | Closes the dialog; the menu stays as it was | both | - |
| nav.help.report | Report an issue | Opens a `mailto:support@zwipe.net` draft with the version and platform filled in | both | external |
| nav.help.discord | Join the Discord | Opens the Discord invite | both | external |
| nav.themes.search | Theme search field | Narrows the theme rows by name or color section; Enter applies the top match; its x empties it | both | - |
| nav.themes.row | Theme row | Previews the theme at once and saves it; signed in it saves to the account, signed out it stays on the device until login (web) | both | writes |
| nav.themes.mode | Light/dark switch in the sheet's header | Flips the current theme between light and dark and saves it; off for a dark-only theme | both | writes |
| nav.themes.close | Sheet close (x, click outside) | Closes the Themes sheet; Enter with no row focused does the same | both | - |
| nav.themes.keys | Arrows, `h` `j` `k` `l`, `g g`, `Shift+G`, `Enter` in the sheet | Move between themes, jump to first or last, pick the focused one | web | writes |

## Log in `auth.login`

Routes: web `/login`; app `Router::Login`. Purpose: sign in with a username or email and a password. States: empty (Log in is off until both fields hold text); sending (button reads "Logging in…"); error (the reason sits under the password, "Enter your username or email and password" for an Enter on an empty form); signed in already (web goes Home with no form). Prefilled with the username after Create account or the email after Forgot password.

| id | control | does | where | flag |
|---|---|---|---|---|
| auth.login.identifier | Username or email field | The account to sign in to | both | - |
| auth.login.password | Password field | The password | both | - |
| auth.login.submit | Log in (or Enter in a field) | Signs in, applies the account's theme and pips, then goes to the screen that asked for the sign-in, or Home; in the app Back never reaches a signed-out form again, and Home is the first screen | both | auth |
| auth.login.create-account | Create account link | Opens Register | both | - |
| auth.login.forgot-password | Forgot password link | Opens Forgot password | both | - |

## Create account `auth.register`

Routes: web `/register`; app `Router::Register`. Purpose: make a new account. States: each field shows its error once it has held text or after a submit; Create account is off until all four hold text and while an error stands; sending (button reads "Creating…"); done (the form gives way to "Check your email": "We sent a link to <masked address> to verify your email."); failure line under Confirm password.

| id | control | does | where | flag |
|---|---|---|---|---|
| auth.register.username | Username field | The new username | both | - |
| auth.register.email | Email field | The account's email | both | - |
| auth.register.password | Password field | The new password | both | - |
| auth.register.password-hint | `?` beside Password | Opens the password rules | both | - |
| auth.register.confirm | Confirm password field | Must match the password | both | - |
| auth.register.submit | Create account (or Enter in a field) | Creates the account and emails a verification link; hands Login the username | both | writes, external, auth |
| auth.register.back | Back to log in link | Goes back, or to Login when the page was opened directly | both | - |
| auth.register.sent-back | Back to log in (Check your email) | Replaces the screen with Login, username filled | both | - |

## Forgot password `auth.forgot`

Routes: web `/forgot-password`; app `Router::ForgotPassword`. Purpose: ask for a password reset email. The reset itself happens on zwipe.net. States: Send reset link off until the email holds text and while an error stands; error under the field; sent ("Check your email": "If <masked address> has an account, we sent it a reset link."), the same whether or not the address has an account.

| id | control | does | where | flag |
|---|---|---|---|---|
| auth.forgot.email | Email field | The address to send the link to | both | - |
| auth.forgot.submit | Send reset link (or Enter) | Asks the server to email a reset link; hands Login the email | both | external |
| auth.forgot.back | Back to log in link | Goes back, or to Login when opened directly | both | - |
| auth.forgot.create-account | Create account link | Opens Register | both | - |
| auth.forgot.sent-back | Back to log in (Check your email) | Replaces the screen with Login, email filled | both | - |

## Reset password `auth.reset`

Routes: zwipe.net `/reset/:token` (zite, `zite/src/pages/reset.rs`), from the emailed link. Not a route in either app. Purpose: set a new password from a reset link. States: form; updating (button reads "Updating…"); error line under the fields; done ("Password reset", every session signed out); dead link ("Link already used or expired").

| id | control | does | where | flag |
|---|---|---|---|---|
| auth.reset.password | New password field | The new password | web | - |
| auth.reset.rules | `?` beside New password | Opens "Password rules" | web | - |
| auth.reset.confirm | Confirm password field | Must match | web | - |
| auth.reset.submit | Reset password | Saves the new password and signs out every session | web | writes, auth |
| auth.reset.log-in | Log in (done or dead link) | Opens the web app's Login | web | - |

## Home `home`

Routes: web `/`; app `Router::Home` (the app's default route). Purpose: the signed-in landing page: counts, playstyle colors, a hand of cards into the rest of the app, recent decks, Explore and the week chart. States: loading (counts, colors, deck rows, hand and week all ghost in their final shapes; a remembered hand ghosts as last visit's places, and Recent decks as many rows as it last had, each in the shape its deck's row had, and the week's key only when this week had a swipe last time); greeting toast "Hello, <username>!" once per page load or launch for a verified email, or "Verify your email!" on every visit while unverified; first visit opens the Welcome one-time hint; decks empty ("No decks yet"); decks failed ("Couldn't load your decks" with Retry, until another place such as Decks or Send to loads the list, which then shows here); a new account (no deck, search or swipe ever) leaves out the counts and the week, and Playstyle until a deck has cards, so the hand comes first; until that is known, by a reply or the last visit's memory, everything under the title stays hidden, and with no deck and nothing remembered it also waits for the commander cards that set the hand's height, five seconds at most, after which the page shows in its loading shapes; counts failed with none held ("Couldn't load your counts", or "Couldn't load the counts" under All, with Retry); colors failed ("Couldn't load your playstyle" with Retry); week failed (one line); hand with no card draws nothing; Explore with no entry draws nothing.

| id | control | does | where | flag |
|---|---|---|---|---|
| home.hint | `?` beside Home | Opens the Welcome hint | both | - |
| home.counts.activity | Activity heading link | Opens Activity | both | - |
| home.counts.scope.you | You chip | Shows your own Decks created, Searches run and Cards swiped; the pick is kept on the device | both | - |
| home.counts.scope.all | All chip | Shows everybody's counts | both | - |
| home.colors.playstyle | Playstyle heading link | Opens Playstyle | both | - |
| home.colors.hint | `?` beside Playstyle | Opens the colors bar hint | both | - |
| home.colors.segment | Color segment hover | A segment under 8% shows its pip and share while the mouse is over it | web | - |
| home.colors.retry | Retry (colors failed) | Fetches the playstyle summary again | both | - |
| home.hand.card | Hand card (tap, click, Enter or Space) | Holds the card: it comes out upright with its long label and a button naming where it goes | both | - |
| home.hand.hover | Hand card hover | In one row, holds the card the mouse is over and leans it toward the pointer; in two rows only raises it | web | - |
| home.hand.inspect | Held hand card (tap, click, Enter or Space) | Lifts the card up close with its label over it and its button under it | both | - |
| home.hand.drag | Drag a hand card | Picks the card up and moves it about the window; letting go springs it back without selecting it | web | - |
| home.hand.away | Press outside the hand | Puts a held card back | both | - |
| home.hand.countdown | Featured card countdown | Counts down to the next featured card and fetches it at zero | both | - |
| home.hand.go.deck | Open deck (Last deck modified, Last card added) | Opens that deck | both | - |
| home.hand.go.commanders | See commanders (Suggested commander) | Opens Commanders | both | - |
| home.hand.go.maybeboard | Open maybeboard (Last commander added to maybeboard) | Opens Commanders | both | - |
| home.hand.go.card | Card details (Featured card) | Opens the card details drawer | both | - |
| home.hand.go.set | View set (Latest set) | Opens the set's page | both | - |
| home.hand.go.playstyle | See playstyle (Your most used card) | Opens Playstyle | both | - |
| home.hand.lift.close | Close the lift (tap outside, Esc) | Sets the lifted card back down; focus returns to its card after a keyboard lift | both | - |
| home.recent.create | Create deck | Opens Create deck | both | - |
| home.recent.deck | Recent deck row | Opens the deck; its back arrow then returns Home | both | - |
| home.recent.retry | Retry (decks failed) | Fetches the decks again | both | - |
| home.explore.guide | Explore: Guide entry | Opens the day's guide | web | - |
| home.explore.whats-new | Explore: What's new entry | Opens About at the newest release | both | - |
| home.week.day | Week chart day (hover or focus) | Shows that day's swipe breakdown in the summary line's place | web | - |
| home.key.move | `←` `→` / `h` `l` | Previous or next card in the hand, held as the keyboard holds it | web | - |
| home.key.rows | `↑` `↓` / `k` `j` | Row above or below; in one row, previous or next | web | - |
| home.key.enter | `Enter` | Lifts the held card | web | - |
| home.key.esc | `Esc` | Puts the keyboard's card back and takes focus out of the hand | web | - |
| home.key.card | `p`, Shift+P, `i`, `v`, `d` | On the held hand card (hovered or reached by the keys), as on every card: Printings (to look), Send to (signed out: Create account, then back to the card's Send to), lift it as Enter does, flip, and its details in the side drawer | web | - |

## Account `account`

Routes: web `/account`; app `Router::Account` (`/user`). Purpose: change username, email and password, verify the email, delete the account. Log out is in the menu. States: each visit fetches the user once so the Verified badge is current (a failure is only logged); first visit opens the Your account one-time hint; Pending row only while an email change waits; Verification row only while the email is unverified.

| id | control | does | where | flag |
|---|---|---|---|---|
| account.hint | `?` beside Account | Reopens the Your account hint | both | - |
| account.username.edit | Pencil (Change username) | Opens the Change username sheet | both | - |
| account.username.new | New username field | The new name; Save stays off while it is empty, unchanged or invalid | both | - |
| account.username.password | Password field (Change username) | Current password to confirm | both | - |
| account.username.save | Save (check button, or Enter) | Saves the new username and closes the sheet | both | writes, auth |
| account.email.hint | `?` beside Email | Explains the email row | both | - |
| account.email.unfold | The address, only while it is cut off with "…" (click, or Enter) | Opens the address to its full length in place, wrapping; again folds it. An address that fits is plain text with no pointer or tab stop | both | - |
| account.email.edit | Pencil (Change email) | Opens the Change email sheet | both | - |
| account.email.new | New email field | The new address | both | - |
| account.email.password | Password field (Change email) | Current password to confirm | both | - |
| account.email.save | Save (check button, or Enter) | Starts the change and emails a link to the new address ("Check <email> for a link to confirm the change"); the address changes once the link is used | both | writes, external, auth |
| account.pending.resend | Resend (Pending row) | Sends the confirmation link again; reads "Sending…", then "Resend in Ns" during its cooldown | both | external |
| account.pending.check | Refresh icon, Check the new email | Fetches the account to see whether the new address was confirmed and toasts the result | both | - |
| account.pending.cancel | Cancel (Pending row) | Opens "Cancel email change?" | both | - |
| account.pending.cancel.confirm | Cancel change | Drops the pending change; the link sent stops working; toasts "Email change cancelled" | both | writes, destructive |
| account.pending.cancel.dismiss | Cancel (dialog) | Closes the dialog, change kept | both | - |
| account.verify.hint | `?` beside Verification | Explains verification | both | - |
| account.verify.resend | Resend (Verification row) | Emails a new verification link; "Verification email sent", or "Wait a moment and try again" when rate limited | both | external |
| account.verify.check | Refresh icon, Check verification | Fetches the account; toasts "Email verified" and flips the badge, or "Not verified yet. Check your inbox" | both | - |
| account.password.edit | Pencil (Change password) | Opens the Change password sheet | both | - |
| account.password.current | Current password field | The current password | both | - |
| account.password.new | New password field | The new password, its error line under it | both | - |
| account.password.rules | `?` beside New password | Opens the password rules | both | - |
| account.password.confirm | Confirm password field | Must match | both | - |
| account.password.save | Save (check button) | Opens "Change password?" warning it logs out every other device | both | - |
| account.password.confirm-dialog | Change password (Change password?) | Changes the password and signs out other devices; toasts "Password changed" | both | writes, auth |
| account.password.cancel-dialog | Cancel (Change password?) | Closes the dialog | both | - |
| account.password.reset-link | Email me a reset link | Emails a reset link to the account's address and closes the sheet ("Reset link sent to <email>") | both | external |
| account.sheet.close | Sheet close (x, outside, Esc) | Closes a change sheet without saving | both | - |
| account.delete | Delete (Danger zone) | Opens "Delete account?" | both | - |
| account.delete.password | Password field (Delete account?) | Current password, required | both | - |
| account.delete.confirm | Delete (counts down "Delete (5)" first) | Deletes the account with every deck and card, signs out and lands on Login | both | writes, destructive, auth |
| account.delete.cancel | Cancel (Delete account?) | Closes the dialog | both | - |

## Settings `settings`

Routes: web `/settings` (old `/config` redirects); app `Router::Config` (`/config`). Purpose: appearance and card preferences. The theme itself is set from the menu's palette. States: loading (every row, heading and chip is a ghost); failed ("Couldn't load your settings" with Retry; Game colors still saves, the account settings are off); first visit opens the Settings one-time hint. A chip saves at once and a failed save puts the old pick back.

| id | control | does | where | flag |
|---|---|---|---|---|
| settings.hint | `?` beside Settings | Reopens the Settings hint | both | - |
| settings.retry | Retry (load failed) | Loads the settings again | web | - |
| settings.game-colors | Game colors: Themed / Classic | How mana pips and rarity chips are colored | both | writes |
| settings.game-colors.hint | `?` beside Game colors | Explains the row | both | - |
| settings.foil | Foil effect: On / Off | Whether a lifted foil card draws as foil | both | writes |
| settings.foil.hint | `?` beside Foil effect | Explains the row | both | - |
| settings.font | Font: JetBrains Mono / Iosevka Aile | The face the app's words use; kept on the device, not the account | both | - |
| settings.font.hint | `?` beside Font | Explains the row | both | - |
| settings.app-icon.mode | Moon/sun on App icon row | Flips the app icon between light and dark; hidden while it matches the theme | app | - |
| settings.app-icon.edit | Pencil (Change app icon) | Opens the App icon drawer | app | - |
| settings.app-icon.row | App icon drawer row (Matches theme, or a theme) | Picks the icon in the drawer | app | - |
| settings.app-icon.save | Save (App icon drawer) | Sets the home screen icon on the device | app | - |
| settings.app-icon.hint | `?` beside App icon | Explains the row | app | - |
| settings.ub | Universes Beyond: Show / Hide | Whether Universes Beyond cards show | both | writes |
| settings.ub.hint | `?` beside Universes Beyond | Explains the row | both | - |
| settings.ub.exceptions | Exceptions: a chip per franchise | Picks or unpicks a franchise whose cards still show while Universes Beyond is hidden; grayed and inert while it shows | both | writes |
| settings.ub.exceptions.retry | Retry ("Couldn't load exceptions", in the chips' place) | Fetches the franchises again | both | - |
| settings.ub.exceptions.hint | `?` beside Exceptions | Opens the Universes Beyond exceptions hint | both | - |

## Activity `activity`

Routes: web `/activity`; app `Router::Activity`. Purpose: how the user picks, from their swipes: counts, totals, rates by card role and oracle tag, most skipped cards and the year's heatmap. States: loading (counts roll, then ghosts of Totals, both tables, ten card rows and the heatmap); failed ("Couldn't load your activity" with Retry); counts failed with none held ("Couldn't load your counts" with Retry in their place, unless the activity failed too: then its heading speaks for both); nothing swiped ("Swipe some cards to see your activity"); per section: no roles ("Swipe more cards"), no tags ("Swipe more cards" or "No tags stand out from other players yet"), no skips ("None yet"); Totals and Last year left out when empty. First visit opens the Activity one-time hint. Card roles and Oracle tags sit side by side on a wide web window.

| id | control | does | where | flag |
|---|---|---|---|---|
| activity.hint | `?` beside Activity | Reopens the Activity hint | both | - |
| activity.retry | Retry (failed load) | Fetches the activity again, and the counts if they failed too | both | - |
| activity.counts.retry | Retry (failed counts) | Fetches your counts again | both | - |
| activity.roles.hint | `?` beside Card roles | Explains the table | both | - |
| activity.roles.chip | Role chip | Eases open the tags swiped under that role, one row at a time | both | - |
| activity.roles.tag | Tag chip under a role | Opens the tag's description with an Examples button | both | - |
| activity.tags.hint | `?` beside Oracle tags | Explains the table | both | - |
| activity.tags.chip | Tag chip | Eases open the tag's description, one row at a time | both | - |
| activity.tags.examples | Examples | Opens the tag's example cards to swipe through | both | - |
| activity.rates.bar | Swipes bar or Removed bar | Floats every percent for the row in a bubble; tapping again, outside or Esc closes it | both | - |
| activity.passes.hint | `?` beside Most skipped | Explains the list | both | - |
| activity.passes.row | Most skipped card row | Expands the card row, showing the commanders it was skipped under (card row controls in cards.md) | both | - |
| activity.year.day | Heatmap day (hover, click) | Hover names the day in a chip; a click swaps in that day's tags under the map for a few seconds | both | - |
| activity.key.move | `↑` `↓` / `j` `k`, `Home` `End` | Moves the cursor through Most skipped, first or last | web | - |
| activity.key.enter | `Enter` | Opens the card under the cursor | web | - |
| activity.key.card | `p`, `Shift+P`, `i`, `v`, `d` | Printings, Send to, image, flip or meld, details for the cursor's card | web | - |

## About `about`

Routes: web `/about` (old `/changelog` redirects); app `Router::About`. Purpose: the running version and the release history; in the app also the website, privacy policy and credits. States: draws the compiled changelog at once and swaps in the server's copy if the visit's fetch brings a different one; a failed fetch keeps the compiled copy. Every release starts open.

| id | control | does | where | flag |
|---|---|---|---|---|
| about.hint | `?` beside About | Opens the version hint (web) or About's hint (app) | both | - |
| about.website | zwipe.net button | Opens zwipe.net | app | external |
| about.website.hint | `?` beside Website | Explains the row | app | - |
| about.privacy | View (Privacy policy row) | Opens Privacy policy | app | - |
| about.credits.links | Scryfall and Fan Content Policy links in Credits | Open those sites | app | external |
| about.changelog.collapse-all | Collapse all | Shuts every release on screen | both | - |
| about.changelog.filter | Latest / year / month / minor chips | Narrow the list as a tree: a year adds its months, a month its minors; tapping the deepest lit chip goes up a level | both | - |
| about.changelog.release | Release header | Opens or shuts that release | both | - |
| about.changelog.more | Show more | Reveals five more releases | both | - |

## Privacy policy `privacy`

Routes: web `/privacy`; app `Router::PrivacyPolicy`. Purpose: the privacy policy, compiled in, the same copy the website shows. States: nothing loads; a "Last updated" chip beside the title.

| id | control | does | where | flag |
|---|---|---|---|---|
| privacy.back | Back arrow | Goes back, else to About (web) | both | - |
| privacy.email | support@zwipe.net link | Opens a mail draft | both | external |
| privacy.discord | Discord link | Opens the Discord invite | both | external |
| privacy.inline-links | Links inside the policy sections | Open whatever the policy copy links to | both | external |

## Not found `not-found`

Routes: web any path no route matches (`/:..segments`), and the old app paths such as `/user` and `/deck`; a missing deck on any deck route shows "Deck not found" the same way. No app equivalent. Purpose: a dead end that says nothing lives at the address, under whichever nav the visitor already has. States: one state: "Page not found" and a line under it. Back arrow present.

| id | control | does | where | flag |
|---|---|---|---|---|
| not-found.back | Back arrow | Goes back, else Home (Login when signed out) | web | - |
| not-found.nav | The nav over it | The only way on; the page adds no button of its own | web | - |

## Couldn't tell from the code

- The web nav folds at 1240px while the README's `wide` and `phone` split at 900px. Nav rows are marked `web` with the width in the text; tell me if a third width value should exist.
- Whether the app's webview fires hover for `home.colors.segment`, `home.week.day` and `activity.year.day` on a tap. I marked the first two web only and the heatmap both.
- `about.hint`: the web opens `HintTopic::Version`; the app opens a hint from its own `hint_open` signal whose topic I didn't trace.
- Which close control the Themes sheet and the change sheets draw (an x, a Back, or click outside only) comes from orangui's `BottomSheet` and `DrawerSheet`; I didn't read those.
- `nav.themes.mode`: web's comment says the menu once held a light and dark pair; the current menu holds the palette alone and the switch sits in the sheet's header. The old QA map still describes the pair.
- The App icon drawer's Save is labeled "Save"; I didn't check whether it toasts on failure only or also on success.
- Whether `PasswordInput` on zwipe.net's reset page has a show/hide toggle.
- Whether the Help dialog's Report an issue in the app falls back to anything when no mail app is set up.
- The shortcuts sheet's own close control comes from orangui's `ShortcutsSheet`; the old QA map says "Got it", which I couldn't confirm here.
