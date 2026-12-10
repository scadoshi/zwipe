# Comment Guidelines

A comment says what the code does, in the present tense, and only when the code doesn't say it itself. A function with a comment on every line has the wrong names; fix the names.

`guards/tests/comments.rs` rejects doc references, commit hashes, issue numbers and em dashes in comments, and the lints require docs on public items with `# Errors` sections. What's left is judgment.

Don't write:

- History. No "previously", "used to", "now", "no longer". Git has the history.
- The situation or a sermon. No "this prevents the bug where", no "without this, X would happen". If the consequence is the part that isn't obvious, give it one short clause.
- A restatement. `/// Returns the name.` on `fn name()` is noise. When every item in a container explains itself, put `#[expect(missing_docs, reason = "...")]` on the container.
- Advice, unless the reader must follow it: "loopback only, do not widen".

Do write what a caller can rely on (invariants, ordering), the surprise (a reply that looks wrong but is right), and units or ranges the type doesn't carry.

Keep it to one line when it can be. Every module opens with a one-line `//!` header. Section banners are one line: `// == errors ==`. Applied migrations keep their comments as they shipped, since SQLx checksums each file.

```rust
// Bad: history and a sermon.
// Previously we kept the connection open after an error reply, but this caused
// a desync where the next command read a stale error.

// Good: what it does, and the one fact that isn't obvious.
/// Puts `connection` back for the next command, unless the reply is an error.
///
/// A server that rejects a command partway through answers the rest as new
/// commands, and those answers would be taken for the next replies.
```
