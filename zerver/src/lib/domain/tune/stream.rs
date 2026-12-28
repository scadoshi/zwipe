//! Reads a model's JSON answer while it is still arriving.
//!
//! Both of a Cuts run's answers are one object holding one array of objects: the candidate cuts,
//! then the verdicts on them. [`ArrayItems`] is fed the answer's text piece by piece and hands
//! back each of those objects the moment its closing brace arrives, so a run can count
//! candidates and show a cut before the answer ends. It only counts braces and brackets, minding
//! strings and escapes, and never judges whether the text is valid JSON: the whole answer is
//! still parsed once the message ends.

/// What the scanner is inside of.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Container {
    /// Between `{` and `}`.
    Object,
    /// Between `[` and `]`.
    Array,
}

/// Finds the objects that sit directly in an array of the answer's root object, as the answer's
/// text streams in.
///
/// Text may be cut anywhere, in the middle of a string or an escape included. Braces and
/// brackets inside strings don't count. An object still open when the text stops is never handed
/// back.
#[derive(Debug, Clone, Default)]
pub struct ArrayItems {
    open: Vec<Container>,
    in_string: bool,
    escaped: bool,
    item: Option<String>,
}

impl ArrayItems {
    /// A scanner at the start of an answer.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Reads the next piece of the answer and returns the text of every item that `text`
    /// completes, in order.
    pub fn feed(&mut self, text: &str) -> Vec<String> {
        let mut completed = Vec::new();
        for character in text.chars() {
            if self.item.is_none() && self.starts_item(character) {
                self.item = Some(String::new());
            }
            if let Some(item) = self.item.as_mut() {
                item.push(character);
            }
            self.step(character);
            if self.open.len() == ITEM_DEPTH
                && !self.in_string
                && let Some(item) = self.item.take()
            {
                completed.push(item);
            }
        }
        completed
    }

    /// Whether `character` opens an item: an object directly in an array of the root object.
    fn starts_item(&self, character: char) -> bool {
        character == '{'
            && !self.in_string
            && matches!(self.open.as_slice(), [Container::Object, Container::Array])
    }

    /// Moves past `character`, tracking strings, escapes and what is open.
    fn step(&mut self, character: char) {
        if self.in_string {
            if self.escaped {
                self.escaped = false;
            } else if character == '\\' {
                self.escaped = true;
            } else if character == '"' {
                self.in_string = false;
            }
            return;
        }
        match character {
            '"' => self.in_string = true,
            '{' => self.open.push(Container::Object),
            '[' => self.open.push(Container::Array),
            '}' | ']' => {
                self.open.pop();
            }
            _ => {}
        }
    }
}

/// How much is open once an item has closed: the root object and its array.
const ITEM_DEPTH: usize = 2;

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::*;

    fn items_of(pieces: &[&str]) -> Vec<Value> {
        let mut scanner = ArrayItems::new();
        pieces
            .iter()
            .flat_map(|piece| scanner.feed(piece))
            .map(|item| serde_json::from_str(&item).unwrap())
            .collect()
    }

    #[test]
    fn each_object_in_the_array_comes_back_when_its_brace_closes() {
        let mut scanner = ArrayItems::new();
        assert_eq!(scanner.feed(r#"{"plan": "Attack.", "cuts": ["#).len(), 0);
        assert_eq!(scanner.feed(r#"{"card": 3, "name": "Sol"#).len(), 0);
        assert_eq!(
            scanner.feed(r#" Ring", "metrics": []}"#),
            [r#"{"card": 3, "name": "Sol Ring", "metrics": []}"#]
        );
        assert_eq!(scanner.feed(r#", {"card": 4"#).len(), 0);
        assert_eq!(scanner.feed("}]}"), [r#"{"card": 4}"#]);
    }

    #[test]
    fn an_answer_cut_at_any_point_gives_the_same_items() {
        let answer = json!({
            "plan": "Go wide with {tokens} and [anthems].",
            "cuts": [
                {"card": 1, "name": "A \"quoted\" name", "reason": "Ends in a backslash \\", "metrics": ["mana_curve", "types"]},
                {"card": 2, "name": "Brace } in a name", "reason": "]} and {[ inside", "metrics": []},
                {"card": 3, "name": "Nested", "extra": {"deep": [{"deeper": true}]}, "metrics": []},
            ],
        });
        let text = serde_json::to_string_pretty(&answer).unwrap();
        let whole = items_of(&[&text]);
        assert_eq!(Value::Array(whole.clone()), answer["cuts"]);
        for (at, _) in text.char_indices() {
            let (head, tail) = text.split_at(at);
            assert_eq!(items_of(&[head, tail]), whole, "cut at byte {at}");
        }
        let singles: Vec<String> = text.chars().map(String::from).collect();
        let singles: Vec<&str> = singles.iter().map(String::as_str).collect();
        assert_eq!(items_of(&singles), whole);
    }

    #[test]
    fn an_object_still_open_and_objects_elsewhere_are_not_items() {
        assert_eq!(
            items_of(&[r#"{"cuts": [{"card": 1}, {"card": 2, "name": "unfinished"#]),
            [json!({"card": 1})]
        );
        assert_eq!(
            items_of(&[r#"{"plan": {"not": "an item"}, "cuts": []}"#]).len(),
            0
        );
        assert_eq!(items_of(&[r#"[{"top": "level array"}]"#]).len(), 0);
        assert_eq!(items_of(&["no json here } ] {"]).len(), 0);
    }

    #[test]
    fn text_after_the_answer_and_stray_closers_do_no_harm() {
        let mut scanner = ArrayItems::new();
        assert_eq!(scanner.feed(r#"{"cuts": [{"a": 1}]}"#).len(), 1);
        assert_eq!(scanner.feed("}}]]").len(), 0);
        assert_eq!(scanner.feed(r#"{"cuts": [{"b": 2}]}"#).len(), 1);
    }
}
