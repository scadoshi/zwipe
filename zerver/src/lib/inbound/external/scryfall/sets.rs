//! Scryfall's set list (`GET /sets`): every set's code, name, type, release date and symbol.

use std::time::Duration;

use anyhow::Context;
use chrono::NaiveDate;
use reqwest::Client;
use serde::Deserialize;
use uuid::Uuid;

use crate::inbound::external::scryfall::request::{SCRYFALL_API_BASE, ScryfallRequest};

/// The set list's path on Scryfall's API.
const SETS_ENDPOINT: &str = "/sets";

/// The pause before each next page: Scryfall asks for 50 to 100 ms between requests.
const PAGE_PAUSE: Duration = Duration::from_millis(100);

/// The most pages a set list is read over. Scryfall answers in one page today; the cap stops a
/// listing that keeps naming a next page.
const MAX_PAGES: usize = 20;

/// One set as Scryfall's set list describes it.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct ScryfallSet {
    /// Scryfall's id for the set.
    pub id: Uuid,
    /// The set code, lowercase, as a printing's `set` holds it.
    pub code: String,
    /// The set's name, as a printing's `set_name` holds it.
    pub name: String,
    /// The set type (`"expansion"`, `"token"`, `"memorabilia"`, ...).
    pub set_type: String,
    /// The release date, when known.
    #[serde(default)]
    pub released_at: Option<NaiveDate>,
    /// Scryfall's own count of the set's printings, variants included.
    #[serde(default)]
    pub card_count: u32,
    /// The set symbol as an SVG.
    pub icon_svg_uri: String,
    /// The set this one belongs to, when it has one.
    #[serde(default)]
    pub parent_set_code: Option<String>,
    /// Whether the set is digital only.
    #[serde(default)]
    pub digital: bool,
}

/// One page of the set list.
#[derive(Debug, Deserialize)]
struct SetListPage {
    /// The page's sets.
    data: Vec<ScryfallSet>,
    /// Whether another page follows.
    #[serde(default)]
    has_more: bool,
    /// The next page's URL, when one follows.
    #[serde(default)]
    next_page: Option<String>,
}

/// Where the set list comes from: Scryfall in a run, fixed sets in a test.
pub trait SetSource: Sync {
    /// Fetches every set.
    ///
    /// # Errors
    ///
    /// Fails when a page can't be read, is refused or doesn't parse.
    fn fetch_sets(&self) -> impl Future<Output = anyhow::Result<Vec<ScryfallSet>>> + Send;
}

impl SetSource for super::bulk::Scryfall {
    async fn fetch_sets(&self) -> anyhow::Result<Vec<ScryfallSet>> {
        let client = Client::new();
        let mut url = format!("{SCRYFALL_API_BASE}{SETS_ENDPOINT}");
        let mut sets: Vec<ScryfallSet> = Vec::new();
        for page_number in 1..=MAX_PAGES {
            let page: SetListPage = ScryfallRequest::get(&client, &url)
                .send()
                .await
                .with_context(|| format!("failed to get set list page {page_number}"))?
                .error_for_status()
                .with_context(|| format!("Scryfall refused set list page {page_number}"))?
                .json()
                .await
                .with_context(|| format!("failed to parse set list page {page_number}"))?;
            sets.extend(page.data);
            match page.next_page.filter(|_| page.has_more) {
                Some(next) => {
                    url = next;
                    tokio::time::sleep(PAGE_PAUSE).await;
                }
                None => return Ok(sets),
            }
        }
        anyhow::bail!("the set list ran past {MAX_PAGES} pages")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_reads_a_page_of_scryfalls_set_list() {
        let json = r#"{"object":"list","has_more":false,"data":[
            {"object":"set","id":"a4a0db50-8826-4e73-833c-3fd934375f96","code":"aer",
             "mtgo_code":"aer","name":"Aether Revolt","uri":"u","scryfall_uri":"u","search_uri":"u",
             "released_at":"2017-01-20","set_type":"expansion","card_count":194,"digital":false,
             "nonfoil_only":false,"foil_only":false,"block_code":"kld","block":"Kaladesh",
             "icon_svg_uri":"https://svgs.scryfall.io/sets/aer.svg?1"},
            {"object":"set","id":"b4a0db50-8826-4e73-833c-3fd934375f96","code":"taer",
             "name":"Aether Revolt Tokens","set_type":"token","card_count":5,
             "parent_set_code":"aer","icon_svg_uri":"https://svgs.scryfall.io/sets/aer.svg?1"}
        ]}"#;
        let page: SetListPage = serde_json::from_str(json).unwrap();
        assert!(!page.has_more);
        assert_eq!(page.data.len(), 2);
        let aer = &page.data[0];
        assert_eq!(aer.code, "aer");
        assert_eq!(aer.released_at, NaiveDate::from_ymd_opt(2017, 1, 20));
        assert_eq!(aer.parent_set_code, None);
        let taer = &page.data[1];
        assert_eq!(taer.released_at, None, "a set with no date reads as None");
        assert_eq!(taer.parent_set_code.as_deref(), Some("aer"));
        assert!(!taer.digital);
    }
}
