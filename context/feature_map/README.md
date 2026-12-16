# Feature map

Every screen of zwipe, and every control on it, with what it does. Agents use it to find their way around the app, to write repro steps and to plan QA without reading the code first. Cite entries by id: "Deck › `deck.sort.direction`".

It describes what the code does, so when a screen changes its entry changes in the same commit.

## Files

- `shell.md`: the frames, nav and menu, sign-in screens, Home, Account, Settings, Activity, About and Privacy.
- `decks.md`: Decks, the deck page (owner and shared), create and edit, Commanders and Playstyle.
- `cards.md`: Add and Remove swipe screens, Search, Sets, card pages and Guides.

## Entry format

Each screen is a `##` heading with its id in backticks, then routes, purpose, states and a table of controls:

```
## Deck `deck`

Routes: web `/decks/:deck_id?:view`; app `Route::Deck`.
Purpose: one sentence on what the screen is for.
States: loading (what shows), empty (what shows), error (what shows).

| id | control | does | where | flag |
|---|---|---|---|---|
| deck.sort.direction | Sort direction chip | Flips the list between ascending and descending | both | - |
```

- `id`: the screen id, then dot-separated parts, lowercase with hyphens. Unique across all files.
- `where`: `both`, `web`, `app`, `wide` (the screen's wide web layout) or `phone` (its narrow web layout plus the app). Screens split at different widths (the nav at 1240px, the deck page at 1200px, most others at 900px), so the States line names the screen's breakpoint when it isn't 900px.
- `flag`: `-`, or any of `writes` (saves to the server), `destructive` (deletes or can't be undone), `external` (leaves the app or sends something out), `auth` (signs in, out or changes credentials). Testers treat flagged controls with care: seeded accounts only, never production.
- Keys go in the table too, with the key as the control (`Esc`, `g g`).

`guards/tests/feature_map.rs` fails when a route in either router has no screen whose Routes line names its path or its `Route::`/`Router::` variant, and when an id appears twice. Each file ends with what its writer couldn't tell from the code; clear those lines as they're checked.
