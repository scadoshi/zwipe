# Visual Grammar

The app and both sites share one simple visual language, and a one-off style reads as foreign even when it's good. Before building a new element, find the existing instance of everything it needs (component, classes, arrow, chip, skeleton) and reuse the identical markup. Never approximate, and never restyle a chip's or tag's shape for one screen. When a shared component is generalized, its existing consumers must render byte-identically.

- Every rule or divider inside a panel, row, sheet or dialog runs edge to edge, like orangui's `.panel-rule`. An inset rule is a bug.
- Screen actions live in the floating action dock at every width, never a footer bar of buttons. On wide screens a card screen puts the image and its details side by side.
- Dock icons sit together with no divider. A vertical rule only sets off a word or a count, like the deck page's Cards button.
- Anything that isn't a sheet or drawer behaves exactly like a route change: no screen peeking underneath, and content animates in fresh on every entry.
- At narrow widths a drawer layers over the docks, fits its content's height, and a long one runs down to the bottom edge. Never lift the docks over it or reserve room for them under it.
- A card list drawn as one panel stays one column at every width. Lists of separate floating rows (Decks, Sets) may split into columns.
- Anything on the grid tiles sits in a chip, the same one the decks list uses; text never sits bare on the grid.
- Links are the accent color with a slight brighten on hover, never underlined.
- Loading follows `skeletons.md`.
