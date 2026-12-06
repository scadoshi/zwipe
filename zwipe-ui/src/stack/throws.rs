//! How many times each card has left a swipe stack. A stack keys its cards by these, so a card
//! that comes round again (Remove's Keep at the end of a pile) draws in a fresh element instead
//! of the one it was thrown in, which still stands where the throw let it go.

use std::collections::HashMap;

use uuid::Uuid;

/// Each card's exits from one stack.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ThrowCounts(HashMap<Uuid, u32>);

impl ThrowCounts {
    /// The card `id` leaves the stack once more.
    pub fn thrown(&mut self, id: Uuid) {
        let count = self.0.entry(id).or_default();
        *count = count.saturating_add(1);
    }

    /// The key the stack draws card `id` under: the same until the card leaves, a new one after.
    #[must_use]
    pub fn key(&self, id: Uuid) -> String {
        format!("{id}-{}", self.0.get(&id).copied().unwrap_or_default())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_thrown_card_comes_back_under_a_new_key() {
        let (card, other) = (Uuid::new_v4(), Uuid::new_v4());
        let mut throws = ThrowCounts::default();
        let (first, untouched) = (throws.key(card), throws.key(other));
        throws.thrown(card);
        assert_ne!(throws.key(card), first);
        assert_eq!(throws.key(other), untouched);
        let second = throws.key(card);
        throws.thrown(card);
        assert_ne!(throws.key(card), second);
    }
}
