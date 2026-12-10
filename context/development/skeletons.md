# Loading skeletons

While a region isn't usable, everything in it ghosts. A skeleton never shows real text, real chips or working controls, and never a spinner.

- Text becomes a `skeleton-bar` the size of the text; a chip with text becomes a bare `skeleton-chip`.
- A colored chip keeps its color: add `skeleton-tinted` beside the class that sets `--tone` and drop the text.
- Controls ghost too (chip rows, Quick add, export and filter rows). Nothing tappable shows until the data lands.
- Each ghost keeps its element's shape, size and place, so the swap to real content doesn't jump.

The screen header and the action bar stay real: they're how the user leaves a screen that is still loading.

To look at them, run `zcripts/development/hold.py` (it holds every GET for 4 s) and point a build at `BACKEND_URL=http://localhost:3301`.
