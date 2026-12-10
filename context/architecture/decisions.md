# Architecture Decisions

Why things are built the way they are. The rules that a machine can check live in the `guards` crate; this file keeps the reasons and the calls that need judgment.

## Dioxus for every client

One language from database to screen, so zerver and the clients share domain types and error handling. For a solo developer that beats any gain from a native UI stack.

## zwipe-core holds only what both sides need

Clients once imported zerver with `default-features = false`, which pulled in about 17 server crates and made the client depend on the server. zwipe-core replaced that. A type goes there only if a client uses it; anything only the server needs stays in zerver. `guards/tests/architecture.rs` enforces the dependency side.

## ApiError stays in zerver

zerver maps every domain error to `ApiError` with a `From` impl. If `ApiError` moved to zwipe-core, both types would be foreign to zerver and the orphan rule would forbid those impls. Clients never see `ApiError`; `zwipe-client`'s `ClientError` builds the same variants from the status and body.

## Services are concrete; only outside services are faked

`AppState` holds each service as its concrete type, named in `zerver/src/lib/wiring.rs`. Every service and repository has one implementation and the integration tests run against real Postgres, so a `dyn` layer buys nothing. The `XService` and `XRepository` traits stay as the hexagonal seam.

Fake only a true outside service, such as email. A new one gets an object-safe port held as `Arc<dyn Port>`, like `EmailSender`. Never fake the service or repository layer.

## Persistence goes through `Database*` wrappers

Domain types never get `sqlx` impls, even in the adapter layer: the orphan rule forbids them on zwipe-core types, and the domain shouldn't know how it is stored. The adapter reads primitive fields into a `Database*` struct and converts with `TryFrom`. Enums are stored as `TEXT`, structured values as `Json<T>`.

## Serving caches are `TtlSlot`s filled deterministically

A shared, parameterless cached value is one `TtlSlot` field on `AppState`: one value, one deadline, no keys. Whatever fills it must give the same answer for the same time bucket (the featured flavor orders by `md5(id || hour_key)`). Then a restart mid-bucket rebuilds the same value, deploys are invisible, and nothing needs Redis. State per user or per deck uses a keyed map instead; don't stretch the slot.

## The command zone stays flat

`DeckProfile` keeps commander, partner, background and signature spell as separate optional fields. A sum type of legal combinations was rejected: partner plus background isn't forbidden by the rules, it just hasn't been printed. Types encode what is necessarily true, not what Wizards has printed so far. `validate_deck.rs` reports bad combinations as `DeckWarning`s, which a sum type would make impossible to express. If rendering needs grouping, group each slot's id, name and art into one `Option`; don't add the combination enum.

## Handler names and service ports keep their prefixes

HTTP handlers are `get_*`, `create_*`, `patch_*` and `delete_*` after the verb their route answers. Ports stay `XService` in each domain's `ports.rs`. Everywhere else, I/O lookups are `fetch_*` and nothing is `get_*`.
