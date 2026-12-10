# Newtypes

A primitive gets a newtype when a rule must hold everywhere and breaking it costs something real: a name that breaks the UI, a quantity that corrupts a deck, a secret in a log. Not when the rule is local to one function, or the type would only rename `Uuid`, or every use would have to unwrap it. `Username` is the worked example to copy.

IDs stay bare `Uuid`, on purpose. There is no `UserId` or `DeckId`; the compile-time win never paid for the conversions at every boundary. Don't propose them.

A validating newtype keeps its field private, and its `Deserialize` goes through `new` (or clamps, like `Limit`). A derived `Deserialize` on a one-field struct takes the value straight off the wire and skips validation, so the type compiles and lies. It needs that before it can appear in a contract under `zwipe-core/src/http/contracts/`.

`HashedPassword`'s `Display` is the database write path. Never redact it: every registration would store the literal `REDACTED`. `Password` and `Secret` hand-write `Debug` and `Display` to redact, and their tests fail if someone derives them.
