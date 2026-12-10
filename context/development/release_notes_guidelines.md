# Release Notes Guidelines

A release's one outward text is the store notes in `zwipe-context operations/store-submissions/<version>/whats_new.md`, pasted into both App Store Connect and the Play Console. Write it at cut time from the version's changelog block. It follows the changelog rules and adds:

- Under Play's 500 characters, with a margin. Put the `wc -c` count and the spare on the file's first line.
- Every changelog entry is represented, merged where two say one thing. Drop one only when the cap forces it, and say which.
- In-app terms as the app uses them (command zone, Oracle tags).
- No reasons, history, apologies or promises. No internal names: build numbers, crate names, Scryfall, Cloudflare.
- The file ends with one paragraph on what was compressed, dropped or renamed.

Record each uploaded build in the submission `history.md` files the moment it uploads, whether or not it ships; a number is burned on upload.
