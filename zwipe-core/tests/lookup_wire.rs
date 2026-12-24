//! The JSON a card lookup's name and type words are read from and written to, and the text of
//! every refusal, since the server hands that text to the client.

use serde::de::DeserializeOwned;
use zwipe_core::domain::card::models::lookup::{
    CardTypeWord, LookupName, MAX_LOOKUP_NAME_CHARS, MAX_TYPE_WORD_CHARS,
};
use zwipe_core::domain::card::models::scryfall_data::rarity::Rarity;
use zwipe_core::domain::deck::models::format::Format;
use zwipe_core::http::contracts::card::HttpCardLookup;

/// What reading `json` as a `T` gives: the value written back as JSON, or the refusal's text.
fn read<T: DeserializeOwned + serde::Serialize>(json: &str) -> Result<String, String> {
    serde_json::from_str::<T>(json)
        .and_then(|value| serde_json::to_string(&value))
        .map_err(|error| error.to_string())
}

/// Asserts what each JSON text reads as, whole and through a `serde_json::Value`, whose refusals
/// carry no line and column.
fn assert_reads<T: DeserializeOwned + serde::Serialize>(cases: &[(&str, Result<&str, &str>)]) {
    for (json, want) in cases {
        let want = want.map(str::to_owned).map_err(str::to_owned);
        assert_eq!(read::<T>(json), want, "input {json}");
        let Ok(value) = serde_json::from_str::<serde_json::Value>(json) else {
            continue;
        };
        let got = serde_json::from_value::<T>(value)
            .and_then(|value| serde_json::to_string(&value))
            .map_err(|error| error.to_string());
        let want = want.map_err(|text| match text.split_once(" at line ") {
            Some((said, _)) => said.to_owned(),
            None => text,
        });
        assert_eq!(got, want, "input {json} as a value");
    }
}

#[test]
fn a_lookup_name_reads_from_a_string_and_trims() {
    assert_reads::<LookupName>(&[
        (r#""Lightning Bolt""#, Ok(r#""Lightning Bolt""#)),
        (r#""  Bolt ""#, Ok(r#""Bolt""#)),
        (r#""\tBolt\n""#, Ok(r#""Bolt""#)),
        (r#""""#, Ok(r#""""#)),
        (r#""   ""#, Ok(r#""""#)),
        (r#""Lim-D\u00fbl's Vault""#, Ok(r#""Lim-Dûl's Vault""#)),
        (r#""Fire // Ice""#, Ok(r#""Fire // Ice""#)),
        (r#""a \"b\" \\ c""#, Ok(r#""a \"b\" \\ c""#)),
    ]);
}

#[test]
fn a_refused_lookup_name_says_why() {
    let control = "the name holds a control character";
    assert_reads::<LookupName>(&[
        (r#""Sol\nRing""#, Err(control)),
        (r#""Sol\u0000Ring""#, Err(control)),
        (
            "null",
            Err("invalid type: null, expected a string at line 1 column 4"),
        ),
        (
            "7",
            Err("invalid type: integer `7`, expected a string at line 1 column 1"),
        ),
        (
            "true",
            Err("invalid type: boolean `true`, expected a string at line 1 column 4"),
        ),
        (
            r#"["Bolt"]"#,
            Err("invalid type: sequence, expected a string at line 1 column 0"),
        ),
        (
            r#"{"name":"Bolt"}"#,
            Err("invalid type: map, expected a string at line 1 column 0"),
        ),
    ]);
}

#[test]
fn a_lookup_name_is_capped_in_characters_after_the_trim() {
    let at_cap = "û".repeat(MAX_LOOKUP_NAME_CHARS);
    let quoted = format!("\"{at_cap}\"");
    let padded = format!("\"  {at_cap}  \"");
    let past = format!("\"{at_cap}a\"");
    assert_reads::<LookupName>(&[
        (&quoted, Ok(&quoted)),
        (&padded, Ok(&quoted)),
        (&past, Err("the name is over 200 characters")),
    ]);
}

#[test]
fn a_type_word_reads_from_a_string_and_trims() {
    assert_reads::<CardTypeWord>(&[
        (r#""Creature""#, Ok(r#""Creature""#)),
        (r#"" Goblin ""#, Ok(r#""Goblin""#)),
        (r#""Urza's""#, Ok(r#""Urza's""#)),
        (r#""Power-Plant""#, Ok(r#""Power-Plant""#)),
        (r#""Time Lord""#, Ok(r#""Time Lord""#)),
        (r#""\u00c6ther""#, Ok(r#""Æther""#)),
    ]);
}

#[test]
fn a_refused_type_word_says_why() {
    let at_cap = "é".repeat(MAX_TYPE_WORD_CHARS);
    let quoted = format!("\"{at_cap}\"");
    let past = format!("\"{at_cap}a\"");
    // A word both too long and holding a refused character is refused for the character.
    let past_and_odd = format!("\"{at_cap}%\"");
    assert_reads::<CardTypeWord>(&[
        (&quoted, Ok(&quoted)),
        (&past, Err("a type is over 40 characters")),
        (&past_and_odd, Err("a type holds '%', which no type does")),
        (r#""""#, Err("a type is empty")),
        (r#""  ""#, Err("a type is empty")),
        (r#""Goblin;""#, Err("a type holds ';', which no type does")),
        (r#""a\nb""#, Err(r"a type holds '\n', which no type does")),
        (
            "null",
            Err("invalid type: null, expected a string at line 1 column 4"),
        ),
        (
            "1.5",
            Err("invalid type: floating point `1.5`, expected a string at line 1 column 3"),
        ),
    ]);
}

#[test]
fn a_lookup_body_reads_and_refuses_as_its_fields_do() {
    assert_reads::<HttpCardLookup>(&[
        (
            r#"{"name":" Bolt "}"#,
            Ok(r#"{"name":"Bolt","types":[],"colors":[],"card_roles":[]}"#),
        ),
        (
            r#"{"types":[" Goblin "],"offset":20}"#,
            Ok(r#"{"name":"","types":["Goblin"],"colors":[],"card_roles":[],"offset":20}"#),
        ),
        (
            r#"{"name":"Sol\nRing"}"#,
            Err("the name holds a control character at line 1 column 20"),
        ),
        (
            r#"{"name":"Bolt","types":["Goblin%"]}"#,
            Err("a type holds '%', which no type does at line 1 column 34"),
        ),
        (
            r#"{"name":null}"#,
            Err("invalid type: null, expected a string at line 1 column 12"),
        ),
    ]);
}

#[test]
fn a_rarity_and_a_format_read_in_any_case_and_say_when_they_are_unknown() {
    assert_reads::<Rarity>(&[
        (r#""Mythic Rare""#, Ok(r#""mythic""#)),
        (r#""c""#, Ok(r#""common""#)),
        (r#""shiny""#, Err("invalid rarity")),
        (
            "3",
            Err("invalid type: integer `3`, expected a string at line 1 column 1"),
        ),
    ]);
    assert_reads::<Format>(&[
        (r#""Commander""#, Ok(r#""commander""#)),
        (r#""old_school""#, Ok(r#""oldschool""#)),
        (
            "3",
            Err("invalid type: integer `3`, expected a string at line 1 column 1"),
        ),
    ]);
    let refused = read::<Format>(r#""notaformat""#).unwrap_err();
    assert_eq!(refused, "invalid format");
}
