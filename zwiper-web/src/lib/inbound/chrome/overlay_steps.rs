//! The browser history entries the open sheets and dialogs own: each overlay that opens adds an
//! entry at the screen's own URL, so the browser's back closes the top overlay by going back over
//! its entry, and a phone's back button, which skips entries a page adds without a tap, still
//! counts each one. An overlay closed another way (its ×, Esc, the backdrop) takes its entry back
//! out, and that move's pop is the page's own, so it changes nothing.
//!
//! A drawer that answers a back with a question stays open under it, so the page goes forward
//! again onto the drawer's own entry. It adds none: a phone's back skips one added with no tap.
//!
//! A page opened from inside an overlay takes that overlay's entry, so one back returns from it.
//!
//! An entry a closed overlay left ahead is no screen of its own. Each one carries a mark, how many
//! overlay entries deep it stands, so a forward onto one is told from a back and undone.
//!
//! This module only counts. [`leave_guard`](super::leave_guard) applies the moves to the browser
//! and asks it what each pop means.

/// The entries the open overlays own, and the pops the page started itself.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct OverlaySteps {
    /// Entries on top of the screen's own, one for each overlay that opened since it showed.
    owned: usize,
    /// Pops the page started itself to take entries back out, still to arrive.
    swallow: usize,
    /// Whether the next pop is the router's own back past every owned entry.
    passing: bool,
    /// Whether the last move was the browser's back closing the top overlay, which an overlay
    /// rising in its place, such as a stack's revealed card under its closed drawer, follows.
    after_pop: bool,
    /// Whether the top overlay is a question about the one under it, which waits for its answer.
    question: bool,
    /// The mark of the screen's own entry: zero, but for a screen shown at an entry an overlay
    /// left behind.
    base: usize,
}

/// What the browser's history does to follow the open overlays.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum StepMove {
    /// Adds this many entries at the screen's URL.
    Push(usize),
    /// Goes back over this many owned entries in one move.
    Back(usize),
    /// Closes this many top overlays: ones that rose as the browser's back closed the one above
    /// them. An entry added then has no tap behind it, which a phone's back skips, so the back
    /// closes them too.
    Close(usize),
}

impl StepMove {
    /// The browser script that makes the move; `None` for [`StepMove::Close`], which the overlay
    /// stack makes.
    pub(crate) fn script(self) -> Option<String> {
        Some(match self {
            // The state is the page's scroll, which the router's history reads, then the mark.
            Self::Push(n) => format!(
                "for (let i = 0; i < {n}; i++) {{ history.pushState(history.state, '', location.href); const s = history.state || []; history.replaceState([s[0] || 0, s[1] || 0, (s[2] || 0) + 1], ''); }}"
            ),
            Self::Back(n) => format!("history.go(-{n});"),
            Self::Close(_) => return None,
        })
    }
}

/// What a pop of the browser's history means.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PopMeaning {
    /// The page's own move taking entries back out: nothing happens.
    Own,
    /// The browser went back over an overlay's entry: the top overlay closes.
    CloseTop,
    /// The browser went back with a question open: the question closes and the page goes forward
    /// again, since the overlay it asked about stays.
    CloseQuestion,
    /// A move between routes, for the router.
    Route,
}

impl OverlaySteps {
    /// How many history entries the open overlays own.
    pub(crate) const fn owned(&self) -> usize {
        self.owned
    }

    /// Follows the stack at `depth` open overlays: an entry for each one that opened, and one
    /// move back over the entries of those that closed some other way.
    pub(crate) fn follow(&mut self, depth: usize) -> Option<StepMove> {
        let after_pop = std::mem::take(&mut self.after_pop);
        if depth > self.owned && after_pop {
            return Some(StepMove::Close(depth.saturating_sub(self.owned)));
        }
        if depth > self.owned {
            let added = depth.saturating_sub(self.owned);
            self.owned = depth;
            return Some(StepMove::Push(added));
        }
        if depth < self.owned {
            let dropped = self.owned.saturating_sub(depth);
            self.owned = depth;
            self.swallow = self.swallow.saturating_add(1);
            return Some(StepMove::Back(dropped));
        }
        None
    }

    /// Marks whether the top overlay is a question about the one under it. Returns whether the
    /// browser's back raised it, so the page goes forward again: the overlay it asks about is
    /// still open, and its entry is the next one.
    pub(crate) fn set_question(&mut self, question: bool) -> bool {
        let raised = question && !self.question && self.after_pop;
        self.question = question;
        if raised {
            self.after_pop = false;
            self.owned = self.owned.saturating_add(1);
            self.swallow = self.swallow.saturating_add(1);
        }
        raised
    }

    /// The mark of the entry the page stands on.
    pub(crate) const fn mark(&self) -> usize {
        self.base.saturating_add(self.owned)
    }

    /// A screen shows at an entry marked `mark`, with no overlay of its own open.
    pub(crate) fn stand_on(&mut self, mark: usize) {
        self.owned = 0;
        self.base = mark;
    }

    /// Reads a pop that landed at the screen's URL on an entry marked `mark`. Returns how many
    /// entries past the open overlays' own it went forward, for the page to go back over.
    pub(crate) fn leftover(&mut self, mark: usize) -> Option<usize> {
        if self.passing || self.swallow > 0 {
            return None;
        }
        let past = mark.checked_sub(self.mark()).filter(|past| *past > 0)?;
        self.swallow = self.swallow.saturating_add(1);
        Some(past)
    }

    /// Reads a pop that landed at the screen's URL on an entry marked `mark`, back from one an
    /// overlay left behind that the page stood on, as after a reload with a drawer open. Returns
    /// how many more entries of the screen's own the page goes back over, to leave it in one back.
    pub(crate) fn under_leftover(&mut self, mark: usize) -> Option<usize> {
        if self.passing || self.swallow > 0 || self.owned > 0 || mark >= self.base {
            return None;
        }
        self.base = mark;
        Some(mark.saturating_add(1))
    }

    /// Reads a pop of the browser's history.
    pub(crate) fn pop(&mut self) -> PopMeaning {
        if self.passing {
            self.passing = false;
            return PopMeaning::Route;
        }
        if self.swallow > 0 {
            self.swallow = self.swallow.saturating_sub(1);
            return PopMeaning::Own;
        }
        if self.question {
            self.swallow = self.swallow.saturating_add(1);
            return PopMeaning::CloseQuestion;
        }
        if self.owned > 0 {
            self.owned = self.owned.saturating_sub(1);
            self.after_pop = true;
            return PopMeaning::CloseTop;
        }
        PopMeaning::Route
    }

    /// The router's back with overlays open: how many owned entries its move goes back over on
    /// top of the route's own, and the pop that move brings is the router's.
    pub(crate) fn leave(&mut self) -> usize {
        let owned = self.owned;
        self.owned = 0;
        if owned > 0 {
            self.passing = true;
        }
        owned
    }

    /// The screen moves to another route from inside its overlays. Returns whether the page stood
    /// on an overlay's entry, which the new route takes, so one back returns from it. Any under
    /// that one keep their marks, and the back goes past them.
    pub(crate) fn route_moved(&mut self) -> bool {
        let takes_entry = self.mark() > 0;
        self.stand_on(0);
        takes_entry
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_opened_overlay_adds_an_entry_and_back_closes_the_top_one() {
        let mut steps = OverlaySteps::default();
        assert_eq!(steps.follow(1), Some(StepMove::Push(1)), "the drawer opens");
        assert_eq!(
            steps.follow(2),
            Some(StepMove::Push(1)),
            "Printings over it"
        );
        assert_eq!(steps.pop(), PopMeaning::CloseTop, "back closes Printings");
        assert_eq!(steps.follow(1), None, "its entry is already gone");
        assert_eq!(steps.pop(), PopMeaning::CloseTop, "back closes the drawer");
        assert_eq!(steps.follow(0), None);
        assert_eq!(
            steps.pop(),
            PopMeaning::Route,
            "then back leaves the screen"
        );
    }

    #[test]
    fn an_overlay_closed_another_way_takes_its_entry_out_and_its_pop_does_nothing() {
        let mut steps = OverlaySteps::default();
        steps.follow(2);
        assert_eq!(
            steps.follow(1),
            Some(StepMove::Back(1)),
            "Esc closes the top one"
        );
        assert_eq!(steps.pop(), PopMeaning::Own, "the page's own move back");
        assert_eq!(
            steps.pop(),
            PopMeaning::CloseTop,
            "back still closes the other"
        );
        assert_eq!(steps.follow(0), None);
    }

    #[test]
    fn overlays_closing_together_go_back_in_one_move() {
        let mut steps = OverlaySteps::default();
        steps.follow(3);
        assert_eq!(steps.follow(0), Some(StepMove::Back(3)));
        assert_eq!(steps.pop(), PopMeaning::Own, "one pop for the one move");
        assert_eq!(steps.pop(), PopMeaning::Route);
    }

    #[test]
    fn a_route_move_leaves_the_entries_behind_without_going_back() {
        let mut steps = OverlaySteps::default();
        steps.follow(1);
        steps.route_moved();
        assert_eq!(
            steps.follow(0),
            None,
            "the closing sheet does not undo the move"
        );
        assert_eq!(steps.pop(), PopMeaning::Route);
    }

    #[test]
    fn a_route_opened_from_an_overlay_takes_its_entry_and_one_back_passes_the_rest() {
        let mut steps = OverlaySteps::default();
        assert!(!steps.route_moved(), "nothing open, an entry of its own");
        steps.follow(2);
        assert!(steps.route_moved(), "a link in a dialog over the menu");
        assert!(!steps.route_moved(), "the next link has nothing to take");

        // Back from the new page lands on the menu's entry, which the page shows at.
        assert_eq!(steps.pop(), PopMeaning::Route);
        steps.stand_on(1);
        assert_eq!(steps.under_leftover(0), Some(1), "one back leaves the page");
        assert_eq!(steps.pop(), PopMeaning::Route);
        steps.stand_on(1);
        assert!(
            steps.route_moved(),
            "a link from the page shown there takes the entry too"
        );
    }

    #[test]
    fn the_routers_back_goes_past_the_owned_entries_and_its_pop_is_the_routers() {
        let mut steps = OverlaySteps::default();
        steps.follow(2);
        assert_eq!(steps.leave(), 2, "two entries on top of the route's");
        assert_eq!(steps.pop(), PopMeaning::Route);
        assert_eq!(
            steps.follow(0),
            None,
            "the overlays closing do not move again"
        );
        assert_eq!(steps.leave(), 0, "nothing owned, a plain back");
        assert_eq!(steps.pop(), PopMeaning::Route);
    }

    #[test]
    fn an_overlay_rising_as_the_back_closes_the_one_above_it_closes_too() {
        let mut steps = OverlaySteps::default();
        steps.follow(1);
        assert_eq!(
            steps.follow(2),
            Some(StepMove::Push(1)),
            "the cards layer, the drawer"
        );
        assert_eq!(steps.follow(3), Some(StepMove::Push(1)), "Printings");
        assert_eq!(steps.pop(), PopMeaning::CloseTop, "back closes Printings");
        assert_eq!(steps.follow(2), None);
        assert_eq!(steps.pop(), PopMeaning::CloseTop, "back closes the drawer");
        assert_eq!(
            steps.follow(2),
            Some(StepMove::Close(1)),
            "the revealed card under it settles with no entry of its own"
        );
        assert_eq!(steps.follow(1), None);
        assert_eq!(
            steps.pop(),
            PopMeaning::CloseTop,
            "back closes the cards layer"
        );
    }

    #[test]
    fn an_overlay_opened_by_a_tap_after_a_back_still_gets_its_entry() {
        let mut steps = OverlaySteps::default();
        steps.follow(1);
        steps.pop();
        assert_eq!(steps.follow(0), None);
        assert_eq!(steps.follow(1), Some(StepMove::Push(1)));
    }

    #[test]
    fn a_question_the_back_raised_stands_on_the_drawers_entry_each_time() {
        let mut steps = OverlaySteps::default();
        steps.follow(1);
        for round in 0..3 {
            assert_eq!(steps.pop(), PopMeaning::CloseTop, "back asks, {round}");
            assert!(steps.set_question(true), "forward again, {round}");
            assert_eq!(steps.follow(1), None, "no entry is added, {round}");
            assert_eq!(steps.pop(), PopMeaning::Own, "the forward's pop, {round}");
            assert_eq!(steps.pop(), PopMeaning::CloseQuestion, "back keeps it");
            assert!(!steps.set_question(false));
            assert_eq!(steps.follow(1), None, "the drawer has its entry, {round}");
            assert_eq!(steps.pop(), PopMeaning::Own, "the forward's pop, {round}");
        }
    }

    #[test]
    fn a_back_over_a_question_escape_raised_leaves_its_entry_to_the_drawer() {
        let mut steps = OverlaySteps::default();
        steps.follow(2);
        assert!(!steps.set_question(true), "no back to undo");
        assert_eq!(steps.follow(2), None, "it stands on the drawer's entry");
        assert_eq!(steps.pop(), PopMeaning::CloseQuestion);
        steps.set_question(false);
        assert_eq!(steps.pop(), PopMeaning::Own, "the forward's pop");
        assert_eq!(steps.follow(2), None, "the drawer is back on it");
        assert_eq!(
            steps.owned(),
            2,
            "the overlay under the drawer keeps its own"
        );
    }

    #[test]
    fn discarding_from_a_question_the_back_raised_takes_the_drawers_entry_out() {
        let mut steps = OverlaySteps::default();
        steps.follow(1);
        steps.pop();
        steps.set_question(true);
        steps.follow(1);
        assert_eq!(steps.pop(), PopMeaning::Own);
        steps.set_question(false);
        assert_eq!(steps.follow(0), Some(StepMove::Back(1)));
        assert_eq!(steps.pop(), PopMeaning::Own);
        assert_eq!(
            steps.pop(),
            PopMeaning::Route,
            "then back leaves the screen"
        );
    }

    #[test]
    fn a_forward_onto_a_closed_overlays_entry_is_undone_and_a_back_is_not() {
        let mut steps = OverlaySteps::default();
        steps.follow(2);
        assert_eq!(steps.leftover(1), None, "a back over the top one");
        assert_eq!(steps.pop(), PopMeaning::CloseTop);
        assert_eq!(steps.follow(1), None);
        assert_eq!(steps.leftover(2), Some(1), "forward, one still open");
        assert_eq!(steps.leftover(1), None, "the page's own move back");
        assert_eq!(steps.pop(), PopMeaning::Own);
        assert_eq!(steps.leftover(0), None);
        assert_eq!(steps.pop(), PopMeaning::CloseTop);
        assert_eq!(steps.leftover(2), Some(2), "forward past both");
        assert_eq!(steps.pop(), PopMeaning::Own);
        assert_eq!(steps.follow(0), None);

        steps.stand_on(2);
        steps.follow(1);
        assert_eq!(steps.leftover(2), None, "a back to a screen left at a mark");
        assert_eq!(steps.pop(), PopMeaning::CloseTop);
    }

    #[test]
    fn a_back_off_an_entry_a_reload_stood_on_goes_past_the_screens_own() {
        let mut steps = OverlaySteps::default();
        steps.stand_on(2);
        assert_eq!(steps.leftover(1), None);
        assert_eq!(steps.under_leftover(1), Some(2), "one drawer under another");
        assert_eq!(steps.pop(), PopMeaning::Route, "then the screen is left");

        steps.stand_on(1);
        steps.follow(1);
        assert_eq!(steps.under_leftover(1), None, "a drawer open over it");
        assert_eq!(steps.pop(), PopMeaning::CloseTop, "closes first");
        assert_eq!(steps.under_leftover(0), Some(1));
    }

    #[test]
    fn the_scripts_add_entries_at_the_same_url_and_go_back_in_one_move() {
        let push = StepMove::Push(2).script().unwrap_or_default();
        assert!(push.contains("history.pushState(history.state, '', location.href)"));
        assert!(push.contains("i < 2"));
        assert_eq!(
            StepMove::Back(3).script().as_deref(),
            Some("history.go(-3);")
        );
        assert_eq!(StepMove::Close(1).script(), None);
    }

    #[test]
    fn an_overlay_that_will_not_close_keeps_its_entry_through_every_back() {
        let mut steps = OverlaySteps::default();
        steps.follow(1);
        assert!(!steps.set_question(true), "Send waits, no back to undo");
        for press in 0..3 {
            assert_eq!(steps.pop(), PopMeaning::CloseQuestion, "back, {press}");
            assert_eq!(steps.follow(1), None, "the box is still open, {press}");
            assert_eq!(steps.pop(), PopMeaning::Own, "the forward's pop, {press}");
        }
        assert!(!steps.set_question(false), "the answer came");
        assert_eq!(steps.pop(), PopMeaning::CloseTop, "back shuts the box");
        assert_eq!(steps.follow(0), None);
        assert_eq!(steps.pop(), PopMeaning::Route, "the next one leaves");
    }
}
