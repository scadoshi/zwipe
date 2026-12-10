# UI Text Conventions

`guards/tests/copy.rs` checks the mechanical rules: no middle-dot separators, no icon named in words, American spelling, no bare `font-family: monospace`. The rest:

- Sentence case everywhere: titles, headings, buttons, labels, toasts ("Edit deck", "Send reset link"). Proper nouns keep their case: Magic: The Gathering, Commander, Scryfall, iOS, GitHub, and the app's own screen names. Card names keep Scryfall's casing; format names are Title Case.
- Show text from zwipe-core or the server exactly as it arrives. Never `.to_lowercase()` or re-case it in a client; fix the source instead, since several clients show the same message.
- Join items with words, a comma or a line break, never a dot.
- When copy refers to an icon-only control, show the icon itself in a `HintKey`, as the button renders it. Guides use `[[name]]` tokens. Text buttons keep their word in a key.
- Toasts you write have no trailing period. One that needs a second sentence is too long: shorten it or join the halves with a semicolon.
- Say "Mana value" (or "MV" in a column), never "CMC". Identifiers like `cmc` stay.
- Password requirement hints show only while creating or changing a password, never at sign-in or re-auth.
- Don't set `font-family` inline; body inheritance and the form-element reset carry the font.
