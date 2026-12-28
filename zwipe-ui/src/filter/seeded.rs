//! What Add filled into a deck's Search filter by itself, so that coming back to a changed deck swaps only that and keeps what the user set.

use zwipe_core::domain::card::search_card::card_filter::builder::CardQueryBuilder;
use zwipe_core::domain::card::search_card::card_type::CardType;

use super::{AddContext, ensure_lands_excluded};

/// Whose the Land exclude in Add's Search filter is.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum LandExclude {
    /// Add put none in: the deck was short of its land target, or the user had a land choice there already.
    #[default]
    NotOurs,
    /// Add put it in at the land target.
    Ours,
    /// Add put it in and the user took it out.
    TakenOut,
}

/// The deck facts Add last filled its Search filter from. A client parks it beside the remembered filter.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Seeded {
    /// The deck as it was then.
    pub context: AddContext,
    /// Whose the Land exclude was.
    pub lands: LandExclude,
}

impl Seeded {
    /// What Add filled in from `context` on a filter it had filled nothing into before.
    #[must_use]
    pub fn first(context: AddContext) -> Self {
        let lands = if context.lands_at_target {
            LandExclude::Ours
        } else {
            LandExclude::NotOurs
        };
        Self { context, lands }
    }

    /// Takes the legality, commander identity and Land exclude Add filled in back out of `b` where the deck is `now` different, puts today's Land exclude in, and returns what Add has filled in since. Synergy follows only a commander that came or went. A value the user changed stays.
    #[must_use]
    pub fn moved_to(&self, now: AddContext, b: &mut CardQueryBuilder) -> Self {
        let was = &self.context;
        let own_format = was.format.map(|f| f.to_legality_key().to_owned());
        if was.format != now.format
            && b.legalities_contains_any() == own_format.as_ref().map(std::slice::from_ref)
        {
            b.unset_legalities_contains_any();
        }
        if was.colors != now.colors && b.color_identity_within() == was.colors.as_ref() {
            b.unset_color_identity_within();
        }
        if was.has_commander != now.has_commander {
            b.set_synergy(now.has_commander);
        }
        let lands = self.lands_moved_to(now.lands_at_target, b);
        Self {
            context: now,
            lands,
        }
    }

    fn lands_moved_to(&self, at_target: bool, b: &mut CardQueryBuilder) -> LandExclude {
        let excluded = excludes_lands(b);
        match (at_target, excluded, self.lands) {
            (false, true, LandExclude::Ours) => {
                drop_land_exclude(b);
                LandExclude::NotOurs
            }
            (_, false, LandExclude::Ours | LandExclude::TakenOut) => LandExclude::TakenOut,
            (false, ..) => LandExclude::NotOurs,
            (true, true, lands) => match lands {
                LandExclude::Ours => LandExclude::Ours,
                LandExclude::NotOurs | LandExclude::TakenOut => LandExclude::NotOurs,
            },
            (true, false, LandExclude::NotOurs) => {
                if includes_lands(b) {
                    return LandExclude::NotOurs;
                }
                ensure_lands_excluded(b);
                LandExclude::Ours
            }
        }
    }

    /// The deck facts that tell the user's part of `b` from Add's on a deck that is `now` so. Crossing the land target since Add filled `b` in is no change of the user's.
    #[must_use]
    pub fn judging(&self, now: AddContext, b: &CardQueryBuilder) -> AddContext {
        let mut filled_in = now.clone();
        if self.lands != LandExclude::TakenOut {
            filled_in.lands_at_target = self.lands == LandExclude::Ours;
        }
        if filled_in.filter_on(b) {
            now
        } else {
            filled_in
        }
    }

    /// Notes that `next` replaced the filter `prev` on a deck that is `now` so. A Reset at the land target puts the Land exclude in, which makes it Add's. A Reset under it leaves none taken out.
    pub fn applied(&mut self, prev: &CardQueryBuilder, next: &CardQueryBuilder, now: &AddContext) {
        let came_in = excludes_lands(next) && !excludes_lands(prev);
        if now.lands_at_target && came_in && !now.filter_on(next) {
            self.lands = LandExclude::Ours;
        }
        if !now.lands_at_target && now.filter_on(prev) && !now.filter_on(next) {
            self.lands = LandExclude::NotOurs;
        }
    }
}

pub(crate) fn excludes_lands(b: &CardQueryBuilder) -> bool {
    b.card_type_excludes_any()
        .is_some_and(|types| types.contains(&CardType::Land))
}

pub(super) fn includes_lands(b: &CardQueryBuilder) -> bool {
    [b.card_type_contains_any(), b.card_type_contains_all()]
        .into_iter()
        .flatten()
        .any(|types| types.contains(&CardType::Land))
}

pub(super) fn drop_land_exclude(b: &mut CardQueryBuilder) {
    let kept: Vec<CardType> = b
        .card_type_excludes_any()
        .unwrap_or_default()
        .iter()
        .copied()
        .filter(|t| *t != CardType::Land)
        .collect();
    b.set_card_type_excludes_any(kept);
}

#[cfg(test)]
mod tests {
    use zwipe_core::domain::card::scryfall_data::colors::{Color, Colors};
    use zwipe_core::domain::deck::Format;

    use super::*;

    fn modern(lands_at_target: bool) -> AddContext {
        AddContext {
            format: Some(Format::Modern),
            lands_at_target,
            ..AddContext::default()
        }
    }

    /// The filter Add starts a deck like `context` from, and what it filled in.
    fn start(context: &AddContext) -> (CardQueryBuilder, Seeded) {
        (context.fresh_search(), Seeded::first(context.clone()))
    }

    #[test]
    fn a_land_exclude_goes_with_the_target_only_when_add_put_it_in() {
        let (mut ours, seeded) = start(&modern(true));
        ours.set_name_contains("elf");
        let back = seeded.moved_to(modern(false), &mut ours);
        assert!(!excludes_lands(&ours), "{ours:?}");
        assert_eq!(ours.name_contains(), Some("elf"), "the user's part stays");
        let again = back.moved_to(modern(true), &mut ours);
        assert!(excludes_lands(&ours), "{ours:?}");
        assert_eq!(again.lands, LandExclude::Ours);

        let (mut theirs, seeded) = start(&modern(false));
        theirs.set_card_type_excludes_any(vec![CardType::Land, CardType::Creature]);
        let at = seeded.moved_to(modern(true), &mut theirs);
        let _ = at.moved_to(modern(false), &mut theirs);
        assert_eq!(
            theirs.card_type_excludes_any(),
            Some(&[CardType::Land, CardType::Creature][..])
        );
    }

    #[test]
    fn a_user_who_wants_lands_at_the_target_keeps_them() {
        let (mut included, seeded) = start(&modern(false));
        included.set_card_type_contains_any(vec![CardType::Land]);
        let _ = seeded.moved_to(modern(true), &mut included);
        assert!(includes_lands(&included) && !excludes_lands(&included));

        let (mut taken_out, mut seeded) = start(&modern(true));
        drop_land_exclude(&mut taken_out);
        for _ in 0..2 {
            seeded = seeded.moved_to(modern(true), &mut taken_out);
            assert!(!excludes_lands(&taken_out), "{taken_out:?}");
        }
        let reset = modern(true).fresh_search();
        seeded.applied(&taken_out, &reset, &modern(true));
        assert_eq!(seeded.lands, LandExclude::Ours, "Reset gives it back");
    }

    #[test]
    fn a_land_exclude_taken_out_stays_out_across_a_higher_target() {
        for moved_while_at in [false, true] {
            let (mut taken_out, mut seeded) = start(&modern(true));
            drop_land_exclude(&mut taken_out);
            if moved_while_at {
                seeded = seeded.moved_to(modern(true), &mut taken_out);
            }
            let under = seeded.moved_to(modern(false), &mut taken_out);
            let at = under.moved_to(modern(true), &mut taken_out);
            assert!(!excludes_lands(&taken_out), "{taken_out:?}");
            assert_eq!(at.lands, LandExclude::TakenOut);
        }
    }

    #[test]
    fn a_reset_under_the_target_lets_the_land_exclude_back_in() {
        let (mut b, seeded) = start(&modern(true));
        drop_land_exclude(&mut b);
        let mut under = seeded.moved_to(modern(false), &mut b);
        b.set_name_contains("elf");
        let reset = modern(false).fresh_search();
        under.applied(&b, &reset, &modern(false));
        b = reset;
        let _ = under.moved_to(modern(true), &mut b);
        assert!(excludes_lands(&b), "{b:?}");
    }

    #[test]
    fn only_the_deck_s_own_legality_and_colors_come_out() {
        let deck = |format, color| AddContext {
            format: Some(format),
            colors: Some(Colors::from(vec![color])),
            has_commander: true,
            lands_at_target: false,
        };
        let (mut own, seeded) = start(&deck(Format::Commander, Color::Green));
        let mut picked = own.clone();
        picked.set_legalities_contains_any(["commander", "pauper"]);
        picked.set_color_identity_within(Colors::from(vec![Color::Blue]));
        let kept = picked.clone();
        let now = deck(Format::Brawl, Color::Red);
        let _ = seeded.moved_to(now.clone(), &mut own);
        assert_eq!(own.legalities_contains_any(), None);
        assert_eq!(own.color_identity_within(), None);
        let _ = seeded.moved_to(now, &mut picked);
        assert_eq!(picked, kept);
        let _ = seeded.moved_to(modern(false), &mut picked);
        assert!(!picked.synergy(), "Synergy leaves with the commander");
    }
}
