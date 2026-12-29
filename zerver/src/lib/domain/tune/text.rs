//! How the note lines read a card: its rules text without reminder text or its own name, and
//! the parts of its type line.

use std::sync::LazyLock;

use regex::Regex;

/// A pattern compiled on first use. `None` only if the pattern's own text is wrong, which a
/// test in each module that holds one rules out.
pub(crate) type Pattern = LazyLock<Option<Regex>>;

/// Reminder text: anything in parentheses.
static REMINDER: Pattern = LazyLock::new(|| compile(r"\([^)]*\)"));

/// `source` as a pattern, when it is one.
pub(crate) fn compile(source: &str) -> Option<Regex> {
    Regex::new(source).ok()
}

/// Whether `pattern` is found anywhere in `text`.
pub(crate) fn found(pattern: &Pattern, text: &str) -> bool {
    pattern.as_ref().is_some_and(|regex| regex.is_match(text))
}

/// `text` with its reminder text taken out.
pub(crate) fn without_reminders(text: &str) -> String {
    REMINDER.as_ref().map_or_else(
        || text.to_owned(),
        |regex| regex.replace_all(text, "").into_owned(),
    )
}

/// The rules text of the card named `name` without reminder text, and with the card's name
/// written as `~`: the whole name, its front face's, and the part before a comma. The longest
/// goes first.
pub(crate) fn plain(name: &str, text: &str) -> String {
    let mut names = vec![name, front(name), name.split(',').next().unwrap_or(name)];
    names.sort_by_key(|name| std::cmp::Reverse(name.len()));
    names.dedup();
    let mut text = without_reminders(text);
    for name in names.into_iter().filter(|name| !name.is_empty()) {
        text = text.replace(name, "~");
    }
    text
}

/// The front face of a type line or a name: what comes before ` // `.
pub(crate) fn front(line: &str) -> &str {
    line.split(" // ").next().unwrap_or(line)
}

/// The card types of a type line: what comes before its dash.
pub(crate) fn card_types(type_line: &str) -> &str {
    type_line.split('—').next().unwrap_or(type_line)
}

/// Whether a type line is a creature's.
pub(crate) fn is_creature(type_line: &str) -> bool {
    card_types(type_line).contains("Creature")
}

/// Whether a type line is a land's.
pub(crate) fn is_land(type_line: &str) -> bool {
    card_types(type_line).contains("Land")
}

/// The subtypes on a type line: the words after its first dash.
pub(crate) fn subtypes(type_line: &str) -> Vec<&str> {
    type_line
        .split_once('—')
        .map_or_default(|(_, subtypes)| subtypes.split_whitespace().collect())
}

/// Whether `character` can be part of a word or a hyphenated one.
pub(crate) fn joins_a_word(character: char) -> bool {
    character.is_alphanumeric() || character == '_' || character == '-'
}

/// The first sentence of `text`: up to the first space that follows a full stop, a question
/// mark or an exclamation mark.
pub(crate) fn first_sentence(text: &str) -> &str {
    let mut before = ' ';
    for (at, character) in text.char_indices() {
        if character.is_whitespace() && matches!(before, '.' | '!' | '?') {
            return text.get(..at).unwrap_or(text);
        }
        before = character;
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_text_has_no_reminder_text_and_no_name() {
        assert!(REMINDER.is_some());
        assert_eq!(
            plain(
                "Krenko, Mob Boss",
                "Krenko gets big. (Not really.) Krenko, Mob Boss wins."
            ),
            "~ gets big.  ~ wins."
        );
        assert_eq!(
            plain("A // B", "A: flies\n//\nB: swims"),
            "~: flies\n//\nB: swims"
        );
    }

    #[test]
    fn a_type_line_splits_into_its_parts() {
        let line = "Legendary Artifact Creature — Human Soldier // Land";
        assert_eq!(front(line), "Legendary Artifact Creature — Human Soldier");
        assert!(is_creature(line));
        assert!(!is_land(line));
        assert_eq!(subtypes(line), ["Human", "Soldier", "//", "Land"]);
        assert!(is_land("Basic Land — Forest"));
        assert_eq!(subtypes("Instant").len(), 0);
    }

    #[test]
    fn the_first_sentence_ends_at_a_stop_followed_by_a_space() {
        assert_eq!(
            first_sentence("Costs 2.5 mana. Too much."),
            "Costs 2.5 mana."
        );
        assert_eq!(first_sentence("One sentence only"), "One sentence only");
        assert_eq!(first_sentence("Why? Because."), "Why?");
    }
}
