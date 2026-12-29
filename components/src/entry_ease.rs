//! A list whose entries grow in and shrink out instead of popping, so what sits under the list
//! slides to its new place: the deck page's Warnings, as a currency switch adds or drops the
//! Unpriced entry or a fix clears a warning, and its Card roles, as a card brings a role.
//!
//! [`use_entries`] keeps an entry that left on the page, marked [`EntryPhase::Leaving`], for
//! [`ENTRY_MS`] while it shrinks out, and marks one that arrived after the first render
//! [`EntryPhase::Entering`] so it grows in. Each entry is drawn inside an [`EntryEase`], whose
//! height eases between nothing and its content's with the grid-rows `0fr` to `1fr` technique.
//! Under `prefers-reduced-motion` the stylesheet drops the transition, so entries come and go at
//! once.

use dioxus::prelude::*;

use crate::sleep::sleep_ms;

/// How long an entry takes to grow in or shrink out, in milliseconds; `.entry-ease`'s transition
/// in the stylesheet takes as long.
pub const ENTRY_MS: u32 = 250;

/// Where an entry of a [`use_entries`] list is in its life on the page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EntryPhase {
    /// On the page since the list's first render: it shows at its full height from the start.
    Settled,
    /// Arrived after the first render: it grows in from nothing.
    Entering,
    /// Gone from the list: it shrinks out and is dropped after [`ENTRY_MS`].
    Leaving,
}

/// One entry of a [`use_entries`] list: its key, its item and its phase.
#[derive(Debug, Clone, PartialEq)]
pub struct Entry<T> {
    /// The entry's key, unique in its list; the same thing keeps the same key across renders.
    pub key: String,
    /// The entry's item, as the list last held it.
    pub item: T,
    /// Where the entry is in its life on the page.
    pub phase: EntryPhase,
    /// The leave this entry shrinks out in, so a later leave's timer never drops it early.
    leave: u64,
}

/// What a [`use_entries`] list keeps between renders.
#[derive(Debug)]
struct Shown<T> {
    entries: Vec<Entry<T>>,
    leaves: u64,
}

/// The entries to draw for `items`, each a key and an item, in order: the items, each marked
/// [`EntryPhase::Entering`] when it arrived after the first render, and the items that left,
/// marked [`EntryPhase::Leaving`] where they sat until [`ENTRY_MS`] has passed. An item that comes
/// back while it shrinks grows back from where it is.
pub fn use_entries<T: Clone + 'static>(items: Vec<(String, T)>) -> Vec<Entry<T>> {
    let mut shown = use_hook(|| {
        let entries = items
            .iter()
            .cloned()
            .map(|(key, item)| Entry {
                key,
                item,
                phase: EntryPhase::Settled,
                leave: 0,
            })
            .collect();
        CopyValue::new(Shown { entries, leaves: 0 })
    });
    // A dropped leaver needs a render; reading it here subscribes this component.
    let mut dropped = use_signal(|| 0_u32);
    let _ = dropped();
    let leave = shown.peek().leaves.saturating_add(1);
    let (next, left) = merge(&shown.peek().entries, items, leave);
    shown.write().entries.clone_from(&next);
    if left {
        shown.write().leaves = leave;
        spawn(async move {
            sleep_ms(ENTRY_MS).await;
            shown
                .write()
                .entries
                .retain(|e| !(e.phase == EntryPhase::Leaving && e.leave == leave));
            let bumped = dropped.peek().wrapping_add(1);
            dropped.set(bumped);
        });
    }
    next
}

/// Keys `items` by their text for [`use_entries`], so an item keeps its key as others come and
/// go; a repeat of a text takes `#2`, `#3` and on after it.
pub fn keyed_by_text<T: ToString>(items: Vec<T>) -> Vec<(String, T)> {
    let mut texts: Vec<String> = Vec::with_capacity(items.len());
    let mut keyed: Vec<(String, T)> = Vec::with_capacity(items.len());
    for item in items {
        let text = item.to_string();
        let seen = texts.iter().filter(|t| **t == text).count();
        let key = if seen == 0 {
            text.clone()
        } else {
            format!("{text}#{}", seen.saturating_add(1))
        };
        texts.push(text);
        keyed.push((key, item));
    }
    keyed
}

/// Whether the items already on the page come in another order than they show in.
fn changed_places<T>(shown: &[Entry<T>], items: &[(String, T)]) -> bool {
    let before = shown
        .iter()
        .map(|entry| &entry.key)
        .filter(|&key| items.iter().any(|(item, _)| item == key));
    let after = items
        .iter()
        .map(|(key, _)| key)
        .filter(|&key| shown.iter().any(|entry| entry.key == *key));
    !before.eq(after)
}

/// Merges the entries on the page with the list's `items`, and says whether an entry started to
/// leave; one that does is tagged with `leave`. Each leaver keeps its place after the entry it
/// followed. An entry that grew in settles once the entries change places, since a node the page
/// moves would grow in again.
fn merge<T: Clone>(
    shown: &[Entry<T>],
    items: Vec<(String, T)>,
    leave: u64,
) -> (Vec<Entry<T>>, bool) {
    let moved = changed_places(shown, &items);
    let mut next: Vec<Entry<T>> = items
        .into_iter()
        .map(|(key, item)| {
            let phase = match shown.iter().find(|e| e.key == key).map(|e| e.phase) {
                None => EntryPhase::Entering,
                Some(EntryPhase::Entering) if !moved => EntryPhase::Entering,
                Some(EntryPhase::Settled | EntryPhase::Entering | EntryPhase::Leaving) => {
                    EntryPhase::Settled
                }
            };
            Entry {
                key,
                item,
                phase,
                leave: 0,
            }
        })
        .collect();
    let mut left = false;
    let mut after: Option<&str> = None;
    for old in shown {
        if next.iter().any(|e| e.key == old.key) {
            after = Some(&old.key);
            continue;
        }
        let at = after
            .and_then(|key| next.iter().position(|e| e.key == key))
            .map_or(0, |p| p.saturating_add(1));
        let entry = match old.phase {
            EntryPhase::Leaving => old.clone(),
            EntryPhase::Settled | EntryPhase::Entering => {
                left = true;
                Entry {
                    phase: EntryPhase::Leaving,
                    leave,
                    ..old.clone()
                }
            }
        };
        next.insert(at, entry);
        after = Some(&old.key);
    }
    (next, left)
}

/// One entry of a [`use_entries`] list, around its `children`: at its content's height once in,
/// growing in while [`EntryPhase::Entering`] has just mounted it, and shrunk to nothing, inert,
/// while [`EntryPhase::Leaving`]. Spacing between entries belongs inside `children`, so it eases
/// with them.
#[component]
pub fn EntryEase(phase: EntryPhase, children: Element) -> Element {
    let leaving = phase == EntryPhase::Leaving;
    rsx! {
        div {
            class: "entry-ease",
            "data-entering": (phase == EntryPhase::Entering).then_some("true"),
            "data-leaving": leaving.then_some("true"),
            inert: leaving.then_some("true"),
            div { class: "entry-ease-inner", {children} }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entries(keys: &[(&str, EntryPhase)]) -> Vec<Entry<()>> {
        keys.iter()
            .map(|(key, phase)| Entry {
                key: (*key).to_owned(),
                item: (),
                phase: *phase,
                leave: 0,
            })
            .collect()
    }

    fn items(keys: &[&str]) -> Vec<(String, ())> {
        keys.iter().map(|key| ((*key).to_owned(), ())).collect()
    }

    fn phases(list: &[Entry<()>]) -> Vec<(String, EntryPhase)> {
        list.iter().map(|e| (e.key.clone(), e.phase)).collect()
    }

    #[test]
    fn a_repeated_text_takes_a_numbered_key() {
        let keys: Vec<String> = keyed_by_text(vec!["a", "b", "a", "a"])
            .into_iter()
            .map(|(key, _)| key)
            .collect();
        assert_eq!(keys, ["a", "b", "a#2", "a#3"]);
    }

    #[test]
    fn a_new_item_enters_and_the_rest_stay_settled() {
        let shown = entries(&[("a", EntryPhase::Settled), ("b", EntryPhase::Settled)]);
        let (next, left) = merge(&shown, items(&["u", "a", "b"]), 1);
        assert!(!left);
        assert_eq!(
            phases(&next),
            [
                ("u".to_owned(), EntryPhase::Entering),
                ("a".to_owned(), EntryPhase::Settled),
                ("b".to_owned(), EntryPhase::Settled),
            ]
        );
    }

    #[test]
    fn a_gone_item_leaves_where_it_sat() {
        let shown = entries(&[
            ("u", EntryPhase::Entering),
            ("a", EntryPhase::Settled),
            ("b", EntryPhase::Settled),
        ]);
        let (next, left) = merge(&shown, items(&["u", "b"]), 3);
        assert!(left);
        assert_eq!(
            phases(&next),
            [
                ("u".to_owned(), EntryPhase::Entering),
                ("a".to_owned(), EntryPhase::Leaving),
                ("b".to_owned(), EntryPhase::Settled),
            ]
        );
        assert_eq!(next.get(1).map(|e| e.leave), Some(3));
    }

    #[test]
    fn a_first_item_that_goes_leaves_at_the_top_and_one_that_returns_settles() {
        let shown = entries(&[("u", EntryPhase::Settled), ("a", EntryPhase::Settled)]);
        let (next, _) = merge(&shown, items(&["a"]), 1);
        assert_eq!(
            phases(&next),
            [
                ("u".to_owned(), EntryPhase::Leaving),
                ("a".to_owned(), EntryPhase::Settled)
            ]
        );
        let (back, left) = merge(&next, items(&["u", "a"]), 2);
        assert!(!left, "a returning entry starts no leave");
        assert_eq!(
            phases(&back),
            [
                ("u".to_owned(), EntryPhase::Settled),
                ("a".to_owned(), EntryPhase::Settled)
            ]
        );
    }

    #[test]
    fn an_entry_that_grew_in_settles_once_the_entries_change_places() {
        let shown = entries(&[("a", EntryPhase::Settled), ("b", EntryPhase::Entering)]);
        let (same, _) = merge(&shown, items(&["a", "b", "c"]), 1);
        assert_eq!(
            phases(&same),
            [
                ("a".to_owned(), EntryPhase::Settled),
                ("b".to_owned(), EntryPhase::Entering),
                ("c".to_owned(), EntryPhase::Entering),
            ],
            "one more at the end moves nothing"
        );
        let (turned, _) = merge(&shown, items(&["b", "a", "c"]), 1);
        assert_eq!(
            phases(&turned),
            [
                ("b".to_owned(), EntryPhase::Settled),
                ("a".to_owned(), EntryPhase::Settled),
                ("c".to_owned(), EntryPhase::Entering),
            ],
            "only the new one grows in"
        );
    }

    #[test]
    fn a_leaver_still_shrinking_keeps_its_leave() {
        let mut shown = entries(&[("u", EntryPhase::Leaving), ("a", EntryPhase::Settled)]);
        if let Some(u) = shown.first_mut() {
            u.leave = 1;
        }
        let (next, left) = merge(&shown, items(&["a"]), 2);
        assert!(!left);
        assert_eq!(next.first().map(|e| e.leave), Some(1));
    }
}
