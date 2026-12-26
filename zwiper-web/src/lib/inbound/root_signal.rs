//! Signals owned by the runtime's root scope, for state a root task writes.

use dioxus::prelude::*;

/// A signal owned by [`ScopeId::ROOT`], made once from `init`.
///
/// A task started with `spawn_forever` runs in that scope, so it reads and
/// writes this signal as its owner does. A `use_signal` in `App` belongs to
/// the scope under it, and Dioxus warns on each use from the root task.
pub fn use_root_signal<T: 'static>(init: impl FnOnce() -> T) -> Signal<T> {
    use_hook(|| Signal::new_in_scope(init(), ScopeId::ROOT))
}
