# Changelog Guidelines

New entries go in `zwipe-core/src/content/changelog/upcoming.rs`. People read the changelog on zwipe.net, in the app and in the store notes, and they scan it. An entry says what changed, then stops.

The tests in `changelog/tests.rs` reject a final period, an example, an em dash and a second sentence. What they can't check:

- One clause is the target. A second clause only when the entry means nothing without it: `Clearing a filter works; Apply used to refuse an empty filter`.
- An entry fits on one line of the changelog page, 90 characters at most (`every_upcoming_entry_fits_on_one_line`). Never join a new fix onto an entry that is already there: give it its own line, or leave it out when it is small.
- A new feature gets its name in the app and one clause on what it is: `Playstyle, a new Home screen with your top colors, card roles and suggested commanders`. Its polish before release folds into that entry.
- One entry per change. Don't join two changes with "and" or split one change across two entries.
- Proper nouns and screen names keep their case (Deck tags, Oracle tags). Formats are Title Case; everything else is sentence case.
- Shipped entries are history. Reword them to fit these rules if you touch the file, but never change what they claim.
- A version holds ten entries at most, and a test holds that. Group them by what a user would call one thing, and open another patch when one fills.

The store "What's New" text in `zwipe-context operations/store-submissions/` follows the same rules, compressed to 500 characters. A release is dated the day its build is cut and submitted.
