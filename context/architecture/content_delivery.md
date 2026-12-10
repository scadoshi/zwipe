# Content Delivery: Compiled vs Fetched

Where a content set lives: compiled into a binary, served by zerver, or both. Ask two questions.

1. What cadence does it change on? Content edited and shipped on deploy may be compiled. Content that changes with the nightly sync, per user, per token or with the clock must be fetched, since a compiled copy is stale the moment it builds.
2. How big and how closed is it? A small, closed vocabulary (keyword reminders, the changelog) compiles cheaply. A large or open set (the oracle tag catalog, about 4,500 tags of prose that change with community tagging) is fetch-only.

Then each surface has its own lean:

- zerver compiles the authored content it serves; a deploy is how that content updates.
- zite rebuilds on every push, so it prefers compiled content and fetches only what varies by token or time.
- The store apps wait on review, so they prefer served content and keep compiled copies only as offline fallbacks where absence would hurt. A served copy overrides the compiled one; a failed fetch falls back to it silently.

Settled calls, not to reopen without new facts:

- The app keeps its compiled fallbacks for keyword reminders and the changelog. They cost about 35 KB of a 24 MB binary.
- Oracle tag descriptions are never compiled into zite. They change nightly, would add about 1 MB to every page, and the share page needs the API anyway.
- Keyword reminders are served, so a definition fix for a new set ships on deploy instead of waiting on a store release.
- Hints, guides and UI copy stay compiled, period. They describe compiled features and are never hot-patched.
