# API Evolution Rules

Store builds linger for weeks, so the server must accept every build still in the wild. `zcripts/wire-diff` replays the shipped clients' requests against the new server and fails CI on any change nobody approved.

## New request fields are additive and defaulted

A new request field gets `#[serde(default)]`, and absent must mean the behavior that shipped before the field existed. For an enum, the old behavior is the `#[default]` variant. Then deploy the server first and ship the client after; an old server ignores unknown fields, so the reverse order fails quietly instead of loudly. Never ship a client ahead of its server.

New response fields and new endpoints are safe. Never remove or retype a response field an old client still reads. A `0.0.0`-style default beats `Option` when "unset" means something the server can act on.

## When additive can't work

A change to what an existing field or flow means needs the propagation wait and the min-version floor. It costs weeks, so use it only when additive truly can't work.

A floor lets the server drop an old value only once a store build at or above it *sends* the new value. Reading the new name isn't enough: clients serialize values back with their own copy of zwipe-core. Raising the floor to a reader-only build broke every live client's settings saves in November 2026.

## Password policy changes

Clients check new passwords against zwipe-core's policy as they're typed, and the server checks again. Login never judges a password, so an old one always signs in. Plan the change before any code moves:

- Stricter: ship it in the apps, let it reach the stores, then enforce it on the server.
- Looser: update the apps first, since old builds keep blocking passwords the server would accept. Raise the floor only if that matters.
