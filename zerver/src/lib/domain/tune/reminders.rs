//! Reminder text for keywords a card prints without any, so the model reads the rule and not
//! its memory of it.

use std::sync::LazyLock;

use regex::Regex;

use crate::domain::tune::brief::BriefCard;
use crate::domain::tune::text;

/// Most reminders one card carries.
const MAX_REMINDERS: usize = 3;

/// Keywords found anywhere in a card's text, each with its rule said plainly.
const REMINDERS: [(&str, &str); 24] = [
    (
        r"indestructible",
        "indestructible: damage and \"destroy\" effects do not destroy it; it can still be exiled, sacrificed or returned to hand",
    ),
    (
        r"hexproof",
        "hexproof: opponents cannot target it; its controller still can",
    ),
    (
        r"shroud",
        "shroud: no player can target it, its controller included",
    ),
    (
        r"ward",
        "ward: a spell or ability an opponent controls that targets it is countered unless that opponent pays the ward cost",
    ),
    (
        r"protection from",
        "protection from X: it cannot be damaged, enchanted, equipped, blocked or targeted by anything that is X",
    ),
    (
        r"the monarch",
        "the monarch: the monarch draws a card at their end step; a creature that deals combat damage to the monarch makes its controller the monarch",
    ),
    (
        r"the initiative",
        "the initiative: taking it and each of your upkeeps with it moves you one room into the Undercity; a creature that deals combat damage to its holder takes it",
    ),
    (
        r"goad(?:s|ed)?",
        "goad: a goaded creature attacks each combat if able and attacks a player other than the one who goaded it if able",
    ),
    (
        r"mills?",
        "mill: put that many cards from the top of the library into the graveyard",
    ),
    (
        r"fights?",
        "fight: each of the two creatures deals damage equal to its power to the other",
    ),
    (
        r"scry",
        "scry N: look at the top N cards of your library and put any of them on the bottom",
    ),
    (
        r"surveils?",
        "surveil N: look at the top N cards of your library and put any of them into your graveyard",
    ),
    (
        r"investigates?",
        "investigate: create a Clue token, an artifact with \"{2}, sacrifice it: draw a card\"",
    ),
    (
        r"proliferates?",
        "proliferate: choose any number of permanents and players that have counters and give each one more of each kind it already has",
    ),
    (
        r"regenerates?",
        "regenerate: the next time it would be destroyed this turn, it is tapped and removed from combat instead",
    ),
    (
        r"Treasure tokens?",
        "Treasure: an artifact token with \"{T}, sacrifice it: add one mana of any color\"",
    ),
    (
        r"Food tokens?",
        "Food: an artifact token with \"{2}, {T}, sacrifice it: you gain 3 life\"",
    ),
    (
        r"Clue tokens?",
        "Clue: an artifact token with \"{2}, sacrifice it: draw a card\"",
    ),
    (
        r"connives?",
        "connive: draw a card, then discard a card; if you discarded a nonland card, put a +1/+1 counter on the creature",
    ),
    (
        r"explores?",
        "explore: reveal the top card of your library; a land goes to your hand, otherwise the creature gets a +1/+1 counter and you may put the card into your graveyard",
    ),
    (
        r"phases? out",
        "phase out: it is treated as though it does not exist until its controller's next turn, then comes back as it was",
    ),
    (
        r"populate",
        "populate: create a copy of a creature token you control",
    ),
    (
        r"experience counters?",
        "experience counters: the player keeps them for the whole game, even if the commander leaves",
    ),
    (
        r"shield counters?",
        "shield counter: if the permanent would be dealt damage or destroyed, remove a shield counter from it instead",
    ),
];

/// Keywords that count only at the start of a line, alone or in a comma list, since the words
/// also turn up in ordinary text.
const LINE_REMINDERS: [(&str, &str); 26] = [
    (
        r"cascade",
        "cascade: when you cast it, exile cards from the top of your library until you exile a nonland card that costs less; you may cast that card free",
    ),
    (
        r"storm",
        "storm: when you cast it, copy it for each spell cast before it this turn",
    ),
    (
        r"kicker",
        "kicker: you may pay the extra cost as you cast it for the kicked effect",
    ),
    (
        r"flashback",
        "flashback: you may cast it from your graveyard for its flashback cost, then it is exiled",
    ),
    (
        r"suspend",
        "suspend: rather than cast it, you may pay the suspend cost and exile it with time counters; it is cast free when the last one is removed, one a turn",
    ),
    (
        r"unearth",
        "unearth: pay the cost to return it from your graveyard for one turn with haste; it is exiled at end of turn or if it would leave",
    ),
    (
        r"encore",
        "encore: pay the cost and exile it from your graveyard to make a hasty token copy for each opponent that attacks them this turn; the tokens are sacrificed at end of turn",
    ),
    (
        r"toxic",
        "toxic N: a player dealt combat damage by it also gets N poison counters",
    ),
    (
        r"annihilator",
        "annihilator N: whenever it attacks, the defending player sacrifices N permanents",
    ),
    (
        r"prowess",
        "prowess: it gets +1/+1 until end of turn whenever you cast a noncreature spell",
    ),
    (
        r"skulk",
        "skulk: it cannot be blocked by creatures with greater power",
    ),
    (
        r"shadow",
        "shadow: it can block or be blocked only by creatures with shadow",
    ),
    (
        r"melee",
        "melee: whenever it attacks, it gets +1/+1 until end of turn for each opponent you attacked this combat",
    ),
    (
        r"myriad",
        "myriad: whenever it attacks, make a tapped attacking token copy for each other opponent; exile the tokens at end of combat",
    ),
    (
        r"fabricate",
        "fabricate N: when it enters, put N +1/+1 counters on it or create N 1/1 Servo artifact creature tokens",
    ),
    (
        r"blitz",
        "blitz: cast it for the blitz cost and it has haste and \"when this dies, draw a card\"; sacrifice it at the next end step",
    ),
    (
        r"job select",
        "job select: when it enters, create a 1/1 colorless Hero creature token and attach this to it, at no equip cost",
    ),
    (
        r"living weapon",
        "living weapon: when it enters, create a 0/0 black Germ creature token and attach this to it",
    ),
    (
        r"modular",
        "modular N: it enters with N +1/+1 counters; when it dies, you may move its +1/+1 counters to an artifact creature",
    ),
    (
        r"embalm",
        "embalm: pay the cost and exile it from your graveyard to create a token copy that is a white Zombie",
    ),
    (
        r"rebound",
        "rebound: if cast from hand, exile it as it resolves and cast it again free at your next upkeep",
    ),
    (
        r"vanishing",
        "vanishing N: it enters with N time counters, loses one each upkeep, and is sacrificed when the last is removed",
    ),
    (
        r"partner with",
        "partner with: when it enters, you may search your library for the named partner card and put it into your hand",
    ),
    (
        r"crew",
        "crew N: tap creatures you control with total power N or more to make this Vehicle a creature until end of turn",
    ),
    (
        r"disguise",
        "disguise: cast it face down for {3} as a 2/2 with ward {2}; turn it face up any time for its disguise cost",
    ),
    (
        r"champion",
        "champion: when it enters, exile another permanent of the named kind you control or sacrifice this; the exiled card comes back when this leaves",
    ),
];

/// [`REMINDERS`] compiled, any case.
static ANYWHERE: LazyLock<Vec<(Regex, &str)>> = LazyLock::new(|| {
    REMINDERS
        .into_iter()
        .filter_map(|(keyword, words)| Some((Regex::new(&format!("(?i){keyword}")).ok()?, words)))
        .collect()
});

/// [`LINE_REMINDERS`] compiled: the keyword at the start of a line, alone or in a comma list.
static ON_A_LINE: LazyLock<Vec<(Regex, &str)>> = LazyLock::new(|| {
    LINE_REMINDERS
        .into_iter()
        .filter_map(|(keyword, words)| {
            Some((
                Regex::new(&format!(r"(?mi)^(?:[\w' ]+, )*{keyword}\b")).ok()?,
                words,
            ))
        })
        .collect()
});

/// The keyword reminders for `card`, [`MAX_REMINDERS`] at most: one for each keyword on a line
/// that carries no reminder text of its own. The card's own name is never read as a keyword.
#[must_use]
pub fn reminder_notes(card: &BriefCard) -> Vec<String> {
    let bare: Vec<String> = card
        .text
        .split('\n')
        .filter(|line| !line.contains('('))
        .map(|line| text::plain(&card.name, line))
        .collect();
    let bare = bare.join("\n");
    let anywhere = ANYWHERE
        .iter()
        .filter(|(keyword, _)| stands_alone(keyword, &bare));
    let on_a_line = ON_A_LINE
        .iter()
        .filter(|(keyword, _)| keyword.is_match(&bare));
    anywhere
        .chain(on_a_line)
        .take(MAX_REMINDERS)
        .map(|(_, words)| format!("keyword reminder: {words}"))
        .collect()
}

/// Whether `keyword` is found in `text` with no letter, digit or hyphen on either side of it. A
/// keyword's optional ending is a letter, so a match that fails with the ending fails without
/// it too, and only the longest match at each place is tried.
fn stands_alone(keyword: &Regex, text: &str) -> bool {
    let mut from = 0;
    while let Some(found) = text.get(from..).and_then(|rest| keyword.find(rest)) {
        let (start, end) = (
            from.saturating_add(found.start()),
            from.saturating_add(found.end()),
        );
        let before = text
            .get(..start)
            .and_then(|before| before.chars().next_back());
        let after = text.get(end..).and_then(|after| after.chars().next());
        if !before.is_some_and(text::joins_a_word) && !after.is_some_and(text::joins_a_word) {
            return true;
        }
        from = start.saturating_add(
            text.get(start..)
                .and_then(|rest| rest.chars().next())
                .map_or(1, char::len_utf8),
        );
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::tune::brief::tests::test_card;

    fn reminders(name: &str, text: &str) -> Vec<String> {
        reminder_notes(&test_card(name, "{1}", "Creature — Human", text, &[]))
    }

    #[test]
    fn every_keyword_is_a_pattern() {
        assert_eq!(ANYWHERE.len(), REMINDERS.len());
        assert_eq!(ON_A_LINE.len(), LINE_REMINDERS.len());
    }

    #[test]
    fn a_keyword_without_reminder_text_gets_its_rule() {
        assert_eq!(
            reminders("Guard", "Hexproof, indestructible\nWard {2}"),
            [
                "keyword reminder: indestructible: damage and \"destroy\" effects do not destroy it; it can still be exiled, sacrificed or returned to hand",
                "keyword reminder: hexproof: opponents cannot target it; its controller still can",
                "keyword reminder: ward: a spell or ability an opponent controls that targets it is countered unless that opponent pays the ward cost",
            ]
        );
    }

    #[test]
    fn a_line_with_its_own_reminder_text_a_longer_word_and_the_cards_name_get_nothing() {
        let none = Vec::<String>::new();
        assert_eq!(
            reminders(
                "Guard",
                "Hexproof (This can't be the target of spells your opponents control.)"
            ),
            none
        );
        assert!(
            reminders("Guard", "Creatures you control gain forward momentum.").is_empty(),
            "ward is not in forward"
        );
        assert!(
            reminders("Storm Crow", "Flying").is_empty(),
            "the name is not a keyword"
        );
        assert_eq!(
            reminders("Guard", "Non-hexproof creatures get -1/-1."),
            Vec::<String>::new()
        );
    }

    #[test]
    fn a_line_keyword_counts_only_at_the_start_of_a_line_and_three_is_the_most() {
        assert_eq!(
            reminders("Guard", "Flying, prowess").len(),
            1,
            "in a comma list at the start of a line"
        );
        assert_eq!(
            reminders(
                "Guard",
                "Whenever you cast a spell with storm, draw a card."
            ),
            Vec::<String>::new()
        );
        assert_eq!(
            reminders(
                "Guard",
                "Mill three cards, then scry 2.\nInvestigate.\nProliferate."
            )
            .len(),
            3
        );
        assert_eq!(
            reminders("Guard", "Target creature fights another.\nIt mills two.")[0],
            "keyword reminder: mill: put that many cards from the top of the library into the graveyard"
        );
    }
}
